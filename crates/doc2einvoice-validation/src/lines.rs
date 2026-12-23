// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! An invoice in XML as lines to read: one for each tag, indented by its
//! depth, an element that holds only text on one line with it.
//!
//! The lines are cut from the document itself, so every name and every value
//! stands in them as the document writes it. Only a line break between the
//! attributes of a tag becomes a space, and the white space between tags gives
//! way to the indentation.
//!
//! A line also knows the place of its element as the findings of a check name
//! it, the rules by local names (`/Invoice[1]/InvoiceLine[2]`), the XML Schema
//! by names as the document writes them (`/Invoice[1]/cac:InvoiceLine[2]`).
//! Both count among the siblings of the same name in the same namespace. So a
//! finding leads to the line it is about ([`XmlLines::place`]), without
//! anything reading the document a second time in a way of its own.

use std::borrow::Cow;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use xmlparser::{ElementEnd, Token, Tokenizer};

use crate::error::ValidationError;
use crate::nesting;

/// The most lines a document is cut into. The largest invoices known have some
/// ten thousand; one beyond this is not meant to be read.
pub const MAX_LINES: usize = 200_000;

/// How many spaces a level of depth is indented by, in a copied text and as
/// the interface draws it.
pub const INDENT: usize = 2;

/// What XML takes as white space. Any other, as a space that does not break,
/// is a part of the text.
const WHITE_SPACE: [char; 4] = [' ', '\t', '\n', '\r'];

/// The prefix of the attributes that declare a namespace, and the one name of
/// the attribute that declares the default one.
const NAMESPACE_PREFIX: &str = "xmlns";

/// The white space that would part a tag into several lines, or tear it apart.
const BREAKS: [char; 3] = ['\n', '\r', '\t'];

const COMMENT_START: &str = "<!--";
const COMMENT_END: &str = "-->";

/// What stands on a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    /// The start tag of an element that holds others; its end tag stands on
    /// the line [`Line::end`].
    Open,
    /// An element with its text, or without any.
    Whole,
    /// The end tag of an element that holds others.
    Close,
    /// Text beside elements.
    Text,
    /// A comment.
    Comment,
    /// The declaration of the document, or an instruction to a program.
    Instruction,
}

/// A line of a document: a tag, a value and a tag, each a part of the
/// document, and any of them empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// What stands on it.
    pub kind: LineKind,
    /// How many elements it stands in.
    pub depth: usize,
    /// The line its element ends on: itself, but for one that is open.
    pub end: usize,
    head: Range<usize>,
    value: Range<usize>,
    tail: Range<usize>,
    step: Option<Step>,
}

/// An element as a place names it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Step {
    /// Its name as the document writes it, with its prefix.
    name: Range<usize>,
    /// The part of it without the prefix.
    local: Range<usize>,
    /// Its position among the siblings of the same name.
    position: usize,
    /// Whether it has such siblings, before it or after it.
    several: bool,
}

/// Why a document is not cut into lines.
#[derive(Debug)]
pub enum LinesError {
    /// It is not read at all.
    Document(ValidationError),
    /// It has more than [`MAX_LINES`].
    TooMany,
}

/// Where a finding leads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    /// The line of the element.
    pub line: usize,
    /// Whether the document has the place named; otherwise it is the element
    /// around it that is there.
    pub exact: bool,
}

/// A place in a line, counted in units of UTF-16 as the interface counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Position {
    /// The line.
    pub line: usize,
    /// How far into its text, without the indentation.
    pub offset: usize,
}

/// A text found in a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hit {
    /// The line.
    pub line: usize,
    /// Where it begins in the text of the line, in units of UTF-16.
    pub from: usize,
    /// Where it ends.
    pub to: usize,
}

/// A document cut into lines. The text is shared with whoever holds the
/// document: an invoice with its attachments takes megabytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmlLines {
    text: Arc<str>,
    lines: Vec<Line>,
}

impl XmlLines {
    /// Cuts a document into lines.
    ///
    /// | In the document                          | Lines                          |
    /// |------------------------------------------|--------------------------------|
    /// | an element with other elements           | its start tag, what it holds   |
    /// |                                          | one deeper, its end tag        |
    /// | an element with text alone, or empty     | one, white space of it kept    |
    /// | `<a/>`                                   | one                            |
    /// | text beside elements, of white space     | none                           |
    /// | any other text beside elements           | one, without the white space   |
    /// |                                          | around it; a space that does   |
    /// |                                          | not break is no white space    |
    /// | CDATA and references such as `&amp;`     | as they are written            |
    /// | a comment, an instruction, the           | one each                       |
    /// | declaration                              |                                |
    ///
    /// # Errors
    ///
    /// Refused where [`crate::specification_identifier`] refuses it as
    /// malformed or nested too deeply, and beyond [`MAX_LINES`].
    pub fn of(document: impl Into<Arc<str>>) -> Result<Self, LinesError> {
        let text = document.into();
        let lines = Self::cut(&text)?;
        Ok(Self { text, lines })
    }

    fn cut(document: &str) -> Result<Vec<Line>, LinesError> {
        nesting::parse(document).map_err(LinesError::Document)?;
        let mut cutter = Cutter::default();
        for token in Tokenizer::from(document) {
            let token = token.map_err(|error| {
                LinesError::Document(ValidationError::Malformed(error.to_string()))
            })?;
            cutter.take(document, &token);
            if cutter.lines.len() > MAX_LINES {
                return Err(LinesError::TooMany);
            }
        }
        Ok(cutter.lines)
    }

    /// The lines, in their order.
    #[must_use]
    pub fn lines(&self) -> &[Line] {
        &self.lines
    }

    /// The tag a line begins with, on one line.
    #[must_use]
    pub fn head(&self, line: &Line) -> Cow<'_, str> {
        on_one_line(&self.text[line.head.clone()])
    }

    /// The value of a line, as the document writes it.
    #[must_use]
    pub fn value(&self, line: &Line) -> &str {
        &self.text[line.value.clone()]
    }

    /// The tag a line ends with, on one line.
    #[must_use]
    pub fn tail(&self, line: &Line) -> Cow<'_, str> {
        on_one_line(&self.text[line.tail.clone()])
    }

    /// Where in the document a line begins, in bytes.
    #[must_use]
    pub fn begins_at(&self, line: &Line) -> usize {
        line.head.start.min(line.value.start).min(line.tail.start)
    }

    /// The whole text of a line, without its indentation.
    fn text_of(&self, line: &Line) -> String {
        [&*self.head(line), self.value(line), &*self.tail(line)].concat()
    }

    /// The line a finding is about, by the place it names.
    ///
    /// | Place                                   | Line                           |
    /// |-----------------------------------------|--------------------------------|
    /// | `/Invoice[1]/ID[1]`                     | of that element                |
    /// | `/Invoice[1]/cbc:ID[1]`                 | the same, where the document   |
    /// |                                         | writes that prefix             |
    /// | `/Invoice[1]/InvoiceLine[2]/@unit`      | of the element with it         |
    /// | `/Invoice[1]/node()[1]`, a text         | of the element with it         |
    /// | `/`, the document as a whole            | of the document element        |
    /// | one the document does not have          | of the last element on the way |
    /// |                                         | that is there, not exact       |
    /// | another document element, or no place   | none                           |
    #[must_use]
    pub fn place(&self, location: &str) -> Option<Place> {
        let root = self.lines.iter().position(|line| line.step.is_some())?;
        let mut steps = location.strip_prefix('/')?.split('/');
        let first = steps.next().unwrap_or_default();
        if first.is_empty() {
            return Some(Place {
                line: root,
                exact: true,
            });
        }
        if !self.is_step(root, first) {
            return None;
        }
        let mut found = root;
        for step in steps {
            // An attribute, or a node without a name, stands on the line of
            // its element.
            if step.starts_with('@') || step.starts_with("node()") {
                break;
            }
            let Some(child) = self.child(found, step) else {
                return Some(Place {
                    line: found,
                    exact: false,
                });
            };
            found = child;
        }
        Some(Place {
            line: found,
            exact: true,
        })
    }

    /// Which elements on the way to the places given are one of several of
    /// their name, each by its place: a finding on the first invoice line needs
    /// its number too, though no other line has one.
    ///
    /// | Element                                 | Told                           |
    /// |-----------------------------------------|--------------------------------|
    /// | the first of several                    | yes                            |
    /// | a further one                           | yes                            |
    /// | one with a sibling of another prefix    | yes                            |
    /// | for the same namespace                  |                                |
    /// | the only one of its name                | no                             |
    /// | one the document does not have, and     | no                             |
    /// | what the place names within it          |                                |
    #[must_use]
    pub fn repeated<'a>(&self, locations: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
        let mut seen: HashMap<&str, Option<usize>> = HashMap::new();
        // The children of each element come to, so that none is looked
        // through once for every finding in it.
        let mut children: HashMap<usize, HashMap<(&str, usize), usize>> = HashMap::new();
        let mut repeated = Vec::new();
        for location in locations {
            let mut around = None;
            let mut end = 0;
            for step in location.split('/').skip(1) {
                end += 1 + step.len();
                let place = &location[..end];
                let line = *seen.entry(place).or_insert_with(|| {
                    let line = match around {
                        None => self.place(place).filter(|found| found.exact)?.line,
                        Some(parent) => *children
                            .entry(parent)
                            .or_insert_with(|| self.children_by_step(parent))
                            .get(&name_and_number(step)?)?,
                    };
                    if self.lines[line].step.as_ref()?.several {
                        repeated.push(place);
                    }
                    Some(line)
                });
                if line.is_none() {
                    break;
                }
                around = line;
            }
        }
        repeated
    }

    /// The lines directly in an element, past all that stands within them.
    fn children(&self, parent: usize) -> impl Iterator<Item = usize> {
        let end = self.lines[parent].end;
        let within = move |line: &usize| *line < end;
        std::iter::successors(Some(parent + 1).filter(within), move |line| {
            Some(self.lines[*line].end + 1).filter(within)
        })
    }

    fn child(&self, parent: usize, step: &str) -> Option<usize> {
        self.children(parent).find(|line| self.is_step(*line, step))
    }

    /// The elements directly in one, by the name and number a step may name
    /// them by, with their prefix or without; the first where two have both.
    fn children_by_step(&self, parent: usize) -> HashMap<(&str, usize), usize> {
        let mut lines = HashMap::new();
        for line in self.children(parent) {
            if let Some(step) = &self.lines[line].step {
                for name in [&step.name, &step.local] {
                    lines
                        .entry((&self.text[name.clone()], step.position))
                        .or_insert(line);
                }
            }
        }
        lines
    }

    /// Whether a line is the element a step names: `InvoiceLine[2]`, or
    /// `cac:InvoiceLine[2]`.
    fn is_step(&self, line: usize, step: &str) -> bool {
        let Some(element) = &self.lines[line].step else {
            return false;
        };
        name_and_number(step).is_some_and(|(name, number)| {
            let written = if name.contains(':') {
                &element.name
            } else {
                &element.local
            };
            name == &self.text[written.clone()] && number == element.position
        })
    }

    /// Where a text stands, whatever the case of its letters: how often, and
    /// the first `most` places. It is looked for in tags and in values, as they
    /// stand on one line.
    ///
    /// | Asked for                               | Found                          |
    /// |-----------------------------------------|--------------------------------|
    /// | nothing                                 | none                           |
    /// | a name, a value, a part of either       | everywhere it stands           |
    /// | a text from a tag into its value        | as it stands on the line       |
    /// | a text over two lines                   | none                           |
    /// | `aa` in `aaa`                           | once: hits do not overlap      |
    #[must_use]
    pub fn search(&self, asked: &str, most: usize) -> (usize, Vec<Hit>) {
        let asked: Vec<char> = asked.chars().map(folded).collect();
        let mut hits = Vec::new();
        let mut count = 0;
        if asked.is_empty() {
            return (count, hits);
        }
        for (index, line) in self.lines.iter().enumerate() {
            let text: Vec<char> = self.text_of(line).chars().map(folded).collect();
            let mut at = 0;
            let (mut counted, mut units) = (0, 0);
            while at + asked.len() <= text.len() {
                if text[at..at + asked.len()] != asked[..] {
                    at += 1;
                    continue;
                }
                count += 1;
                if hits.len() < most {
                    units += width(&text[counted..at]);
                    counted = at;
                    hits.push(Hit {
                        line: index,
                        from: units,
                        to: units + width(&text[at..at + asked.len()]),
                    });
                }
                at += asked.len();
            }
        }
        (count, hits)
    }

    /// The text between two places, whichever comes first: every line between
    /// them whole and indented, whatever the interface shows of it.
    ///
    /// | From, to                                | Text                           |
    /// |-----------------------------------------|--------------------------------|
    /// | within one line                         | that part, not indented        |
    /// | up to the beginning of a line           | the break before it, without   |
    /// |                                         | its indentation                |
    /// | over several lines                      | each on its own; the first     |
    /// |                                         | indented where it is taken     |
    /// |                                         | from its beginning             |
    /// | beyond the end of a line                | up to its end                  |
    /// | beyond the last line                    | up to the end                  |
    #[must_use]
    pub fn copied(&self, from: Position, to: Position) -> String {
        let (from, to) = (from.min(to), from.max(to));
        let Some(last) = self.lines.len().checked_sub(1) else {
            return String::new();
        };
        let part = |line: usize, from: usize, to: usize| {
            between(&self.text_of(&self.lines[line]), from, to).to_owned()
        };
        if from.line > last {
            return String::new();
        }
        if from.line == to.line {
            return part(from.line, from.offset, to.offset);
        }
        let mut text = String::new();
        for line in from.line..=to.line.min(last) {
            if line > from.line {
                text.push('\n');
            }
            // Nothing of the last line is taken where its beginning is the end.
            if line == to.line && to.offset == 0 {
                break;
            }
            if line > from.line || from.offset == 0 {
                text.push_str(&" ".repeat(INDENT * self.lines[line].depth));
            }
            let start = if line == from.line { from.offset } else { 0 };
            let end = if line == to.line {
                to.offset
            } else {
                usize::MAX
            };
            text.push_str(&part(line, start, end));
        }
        text
    }
}

/// The two parts of a step: `cac:InvoiceLine[2]` is `cac:InvoiceLine` and 2.
fn name_and_number(step: &str) -> Option<(&str, usize)> {
    let (name, number) = step.strip_suffix(']')?.split_once('[')?;
    Some((name, number.parse().ok()?))
}

/// A letter as it is compared: in lower case, one for one, so that places in
/// the text stay what they are.
fn folded(letter: char) -> char {
    let mut lower = letter.to_lowercase();
    match (lower.next(), lower.next()) {
        (Some(one), None) if one.len_utf16() == letter.len_utf16() => one,
        _ => letter,
    }
}

fn width(letters: &[char]) -> usize {
    letters.iter().map(|letter| letter.len_utf16()).sum()
}

/// The part of a text between two places in units of UTF-16; one inside a
/// character takes that character.
fn between(text: &str, from: usize, to: usize) -> &str {
    let byte_of = |unit: usize| {
        let mut units = 0;
        text.char_indices()
            .find(|(_, letter)| {
                let here = units >= unit;
                units += letter.len_utf16();
                here
            })
            .map_or(text.len(), |(at, _)| at)
    };
    let (from, to) = (byte_of(from), byte_of(to));
    text.get(from..to).unwrap_or_default()
}

/// A tag on one line: a line break between its attributes, with the white
/// space around it, becomes a space. A value in quotes stays as it is written.
///
/// | Tag                                     | On one line                    |
/// |-----------------------------------------|--------------------------------|
/// | `<a b="1">`, `<a  b="1">`               | as it is written               |
/// | a break or a tab before an attribute,   | one space                      |
/// | with any white space around it          |                                |
/// | several spaces, a break or a tab in a   | as they are written            |
/// | value, in quotes of either kind         |                                |
/// | the other quote in a value              | a part of the value            |
/// | an instruction with a single quote      | as it is written from there on |
fn on_one_line(tag: &str) -> Cow<'_, str> {
    if !tag.contains(BREAKS) {
        return Cow::Borrowed(tag);
    }
    let mut line = String::with_capacity(tag.len());
    let mut quote = None;
    let mut rest = tag;
    while let Some(letter) = rest.chars().next() {
        if quote.is_none() && WHITE_SPACE.contains(&letter) {
            let after = rest.trim_start_matches(WHITE_SPACE);
            let space = &rest[..rest.len() - after.len()];
            line.push_str(if space.contains(BREAKS) { " " } else { space });
            rest = after;
            continue;
        }
        match quote {
            Some(open) if open == letter => quote = None,
            None if matches!(letter, '"' | '\'') => quote = Some(letter),
            _ => {}
        }
        line.push(letter);
        rest = &rest[letter.len_utf8()..];
    }
    Cow::Owned(line)
}

/// An element whose end is not read yet.
struct Opened<'a> {
    line: usize,
    /// How many namespaces were declared before it.
    declared: usize,
    /// How many children of each name it has had, and the line of the first: by
    /// namespace and local name.
    counted: HashMap<(Option<&'a str>, &'a str), (usize, usize)>,
}

/// A start tag being read.
struct Tag<'a> {
    start: usize,
    prefix: &'a str,
    local: Range<usize>,
}

/// Cuts a document into lines, token by token.
#[derive(Default)]
struct Cutter<'a> {
    lines: Vec<Line>,
    opened: Vec<Opened<'a>>,
    tag: Option<Tag<'a>>,
    /// The namespaces in force, by their prefix, the nearest last.
    namespaces: Vec<(&'a str, &'a str)>,
    declared_before: usize,
    /// The text read since the last tag.
    text: Option<Range<usize>>,
}

impl<'a> Cutter<'a> {
    fn take(&mut self, document: &'a str, token: &Token<'a>) {
        match token {
            Token::ElementStart {
                prefix,
                local,
                span,
            } => {
                self.begin_child(document);
                self.declared_before = self.namespaces.len();
                self.tag = Some(Tag {
                    start: span.start(),
                    prefix: prefix.as_str(),
                    local: local.range(),
                });
            }
            Token::Attribute {
                prefix,
                local,
                value,
                ..
            } => match (prefix.as_str(), local.as_str()) {
                (NAMESPACE_PREFIX, name) => self.namespaces.push((name, value.as_str())),
                ("", NAMESPACE_PREFIX) => self.namespaces.push(("", value.as_str())),
                _ => {}
            },
            Token::ElementEnd { end, span } => match end {
                ElementEnd::Open => self.element(document, span.end(), true),
                ElementEnd::Empty => self.element(document, span.end(), false),
                ElementEnd::Close(..) => self.close(document, span.range()),
            },
            Token::Text { text } => self.read_text(text.range()),
            Token::Cdata { span, .. } => self.read_text(span.range()),
            Token::Comment { span, .. } => {
                let span = span.range();
                let value = span.start + COMMENT_START.len()..span.end - COMMENT_END.len();
                self.begin_child(document);
                self.push(
                    LineKind::Comment,
                    span.start..value.start,
                    value.clone(),
                    value.end..span.end,
                );
            }
            Token::Declaration { span, .. } | Token::ProcessingInstruction { span, .. } => {
                let span = span.range();
                self.begin_child(document);
                self.push(
                    LineKind::Instruction,
                    span.clone(),
                    span.end..span.end,
                    span.end..span.end,
                );
            }
            // The parser of the document refuses one with a DTD.
            _ => {}
        }
    }

    /// Texts and CDATA that follow each other are one text.
    fn read_text(&mut self, read: Range<usize>) {
        self.text = Some(match self.text.take() {
            Some(before) => before.start..read.end,
            None => read,
        });
    }

    /// What the element around holds is no text alone: it is open, and text
    /// read before gets a line of its own.
    fn begin_child(&mut self, document: &str) {
        let text = self.text.take();
        if let Some(around) = self.opened.last() {
            self.lines[around.line].kind = LineKind::Open;
        }
        let Some(text) = text else { return };
        let read = &document[text.clone()];
        let start = text.start + (read.len() - read.trim_start_matches(WHITE_SPACE).len());
        let end = start + read.trim_matches(WHITE_SPACE).len();
        if start < end {
            self.push(LineKind::Text, start..start, start..end, end..end);
        }
    }

    fn push(
        &mut self,
        kind: LineKind,
        head: Range<usize>,
        value: Range<usize>,
        tail: Range<usize>,
    ) {
        self.lines.push(Line {
            kind,
            depth: self.opened.len(),
            end: self.lines.len(),
            head,
            value,
            tail,
            step: None,
        });
    }

    /// A start tag read to its end, or an empty element.
    fn element(&mut self, document: &'a str, end: usize, holds: bool) {
        let Some(tag) = self.tag.take() else { return };
        let namespace = self
            .namespaces
            .iter()
            .rev()
            .find(|(prefix, _)| *prefix == tag.prefix)
            .map(|(_, uri)| *uri)
            .filter(|uri| !uri.is_empty());
        let line = self.lines.len();
        let (position, first) = self.opened.last_mut().map_or((1, line), |around| {
            let (count, first) = around
                .counted
                .entry((namespace, &document[tag.local.clone()]))
                .or_insert((0, line));
            *count += 1;
            (*count, *first)
        });
        let several = position > 1;
        if several && let Some(step) = &mut self.lines[first].step {
            step.several = true;
        }
        self.push(LineKind::Whole, tag.start..end, end..end, end..end);
        self.lines[line].step = Some(Step {
            name: tag.start + 1..tag.local.end,
            local: tag.local,
            position,
            several,
        });
        if holds {
            self.opened.push(Opened {
                line,
                declared: self.declared_before,
                counted: HashMap::new(),
            });
        } else {
            self.namespaces.truncate(self.declared_before);
        }
    }

    fn close(&mut self, document: &str, span: Range<usize>) {
        let Some(around) = self.opened.last() else {
            return;
        };
        let line = around.line;
        if self.lines[line].kind == LineKind::Open {
            self.begin_child(document);
        }
        let Some(around) = self.opened.pop() else {
            return;
        };
        self.namespaces.truncate(around.declared);
        if self.lines[line].kind == LineKind::Open {
            self.push(
                LineKind::Close,
                span.start..span.start,
                span.start..span.start,
                span,
            );
            self.lines[line].end = self.lines.len() - 1;
        } else {
            let value = self.text.take().unwrap_or(span.start..span.start);
            self.lines[line].value = value;
            self.lines[line].tail = span;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Hit, LineKind, LinesError, MAX_LINES, Place, Position, XmlLines, on_one_line};

    fn cut(document: &str) -> XmlLines {
        XmlLines::of(document).unwrap_or_else(|error| unreachable!("{error:?}"))
    }

    /// The lines as they are read, each indented by a dot per level.
    fn shown(document: &str) -> Vec<String> {
        let cut = cut(document);
        cut.lines()
            .iter()
            .map(|line| format!("{}{}", ".".repeat(line.depth), cut.text_of(line)))
            .collect()
    }

    // The table of XmlLines::of, row by row.
    #[test]
    fn a_document_is_cut_into_its_tags() {
        for (document, expected) in [
            ("<a/>", vec!["<a/>"]),
            ("<a></a>", vec!["<a></a>"]),
            ("<a> 1 </a>", vec!["<a> 1 </a>"]),
            (
                "<a><b>1</b><c/></a>",
                vec!["<a>", ".<b>1</b>", ".<c/>", "</a>"],
            ),
            (
                "<a>\n  <b>1\n2</b>\n</a>",
                vec!["<a>", ".<b>1\n2</b>", "</a>"],
            ),
            (
                "<a> x <b/>y &amp; z</a>",
                vec!["<a>", ".x", ".<b/>", ".y &amp; z", "</a>"],
            ),
            (
                "<a><![CDATA[<b>]]>&#65;</a>",
                vec!["<a><![CDATA[<b>]]>&#65;</a>"],
            ),
            (
                "<?xml version=\"1.0\"?>\n<!-- hi -->\n<a\n  b=\"1\"\n  c='2'>x</a>",
                vec![
                    "<?xml version=\"1.0\"?>",
                    "<!-- hi -->",
                    "<a b=\"1\" c='2'>x</a>",
                ],
            ),
            (
                "<a>x<!--c--><?p q?></a>",
                vec!["<a>", ".x", ".<!--c-->", ".<?p q?>", "</a>"],
            ),
        ] {
            assert_eq!(shown(document), expected, "{document}");
        }
    }

    // The table of on_one_line, row by row.
    #[test]
    fn a_tag_stands_on_one_line_with_its_values_as_written() {
        for (tag, expected) in [
            ("<a  b=\"1\">", "<a  b=\"1\">"),
            ("<a \r\n\t b=\"1\"\tc='2'\n>", "<a b=\"1\" c='2' >"),
            (
                "<a\n b=\"A  B\tC\nD\"\n c='x  y'>",
                "<a b=\"A  B\tC\nD\" c='x  y'>",
            ),
            ("<a\n b=\"it's\"\n c=\"1\">", "<a b=\"it's\" c=\"1\">"),
            ("<?p it's\n x?>", "<?p it's\n x?>"),
        ] {
            assert_eq!(on_one_line(tag), expected, "{tag:?}");
        }
    }

    #[test]
    fn an_open_element_knows_its_end() {
        let cut = cut("<a><b><c/></b><d>1</d></a>");
        let ends: Vec<_> = cut.lines().iter().map(|line| line.end).collect();
        assert_eq!(ends, [5, 3, 2, 3, 4, 5]);
        assert_eq!(cut.lines()[0].kind, LineKind::Open);
        assert_eq!(cut.lines()[2].kind, LineKind::Whole);
        assert_eq!(cut.lines()[3].kind, LineKind::Close);
    }

    // The table of XmlLines::place, row by row.
    #[test]
    fn a_place_leads_to_the_line_of_its_element() {
        let document = r#"<?xml version="1.0"?>
            <Invoice xmlns="i" xmlns:x="x" xmlns:y="x">
              <ID unit="u">1</ID>
              <x:Line/>text
              <Line><ID>2</ID></Line>
              <y:Line/>
              <Line xmlns="other"/>
              <Line><ID>3</ID></Line>
            </Invoice>"#;
        let cut = cut(document);
        for (location, line, exact) in [
            ("/", 1, true),
            ("/Invoice[1]", 1, true),
            ("/Invoice[1]/ID[1]", 2, true),
            ("/Invoice[1]/ID[1]/@unit", 2, true),
            ("/Invoice[1]/ID[1]/node()[1]", 2, true),
            // Counted within each namespace: the first one of a name is taken
            // where two namespaces have it, and prefixes make no difference.
            ("/Invoice[1]/Line[1]", 3, true),
            ("/Invoice[1]/Line[2]", 8, true),
            ("/Invoice[1]/x:Line[1]", 3, true),
            ("/Invoice[1]/y:Line[2]", 8, true),
            ("/Invoice[1]/x:Line[2]", 1, false),
            ("/Invoice[1]/Total[1]/Amount[1]", 1, false),
            ("/Invoice[1]/ID[2]", 1, false),
        ] {
            assert_eq!(
                cut.place(location),
                Some(Place { line, exact }),
                "{location}"
            );
        }
        for location in [
            "",
            "Invoice[1]",
            "/CreditNote[1]",
            "/Invoice",
            "/Invoice[2]",
        ] {
            assert_eq!(cut.place(location), None, "{location}");
        }
    }

    // The table of XmlLines::repeated, row by row.
    #[test]
    fn an_element_that_is_one_of_several_is_told() {
        let cut = cut("<a><x:l xmlns:x='x'><i/></x:l><x:l xmlns:x='x'/><m><i/><i/></m></a>");
        for (location, expected) in [
            ("/a[1]/x:l[1]/i[1]", vec!["/a[1]/x:l[1]"]),
            ("/a[1]/l[2]", vec!["/a[1]/l[2]"]),
            ("/a[1]/m[1]/i[1]/@b", vec!["/a[1]/m[1]/i[1]"]),
            ("/a[1]/m[1]", vec![]),
            ("/a[1]/l[3]/i[1]", vec![]),
            ("/b[1]/l[1]", vec![]),
            ("/a[1]/l", vec![]),
            ("/", vec![]),
            ("", vec![]),
        ] {
            assert_eq!(cut.repeated([location]), expected, "{location}");
        }
        assert_eq!(
            cut.repeated(["/a[1]/l[1]", "/a[1]/l[1]/i[1]"]),
            ["/a[1]/l[1]"]
        );
    }

    #[test]
    fn siblings_of_one_namespace_are_several_whatever_their_prefix() {
        let cut = cut("<a xmlns:x='n' xmlns:y='n' xmlns:z='o'><x:l/><y:l/><z:l/><z:m/></a>");
        assert_eq!(
            cut.repeated([
                "/a[1]/x:l[1]",
                "/a[1]/y:l[2]",
                "/a[1]/z:l[1]",
                "/a[1]/z:m[1]"
            ]),
            ["/a[1]/x:l[1]", "/a[1]/y:l[2]"]
        );
    }

    #[test]
    fn only_the_white_space_of_xml_gives_way_to_the_indentation() {
        assert_eq!(
            shown("<a>\r\n\t\u{a0}x\u{2003} <b/>\u{a0}</a>"),
            ["<a>", ".\u{a0}x\u{2003}", ".<b/>", ".\u{a0}", "</a>"]
        );
    }

    // The table of XmlLines::search, row by row.
    #[test]
    fn a_text_is_found_in_tags_and_values() {
        let cut = cut("<a><Name>Ärger 😀 aaa</Name><b>\nname</b></a>");
        let hit = |line, from, to| Hit { line, from, to };
        assert_eq!(cut.search("", 10), (0, vec![]));
        assert_eq!(
            cut.search("NAME", 10),
            (3, vec![hit(1, 1, 5), hit(1, 20, 24), hit(2, 4, 8)])
        );
        assert_eq!(cut.search("ärger", 10), (1, vec![hit(1, 6, 11)]));
        // The face takes two units.
        assert_eq!(cut.search("aa", 10), (1, vec![hit(1, 15, 17)]));
        assert_eq!(cut.search("name>ä", 10), (1, vec![hit(1, 1, 7)]));
        assert_eq!(cut.search("name", 1), (3, vec![hit(1, 1, 5)]));
        assert_eq!(cut.search("</Name><b>", 10), (0, vec![]));
    }

    // The table of XmlLines::copied, row by row.
    #[test]
    fn what_is_copied_is_whole_and_indented() {
        let cut = cut("<a><b>1 &lt; 2</b><c><d>\n5</d></c></a>");
        let at = |line, offset| Position { line, offset };
        assert_eq!(cut.copied(at(1, 3), at(1, 11)), "1 &lt; 2");
        assert_eq!(cut.copied(at(1, 11), at(1, 3)), "1 &lt; 2");
        assert_eq!(
            cut.copied(at(0, 0), at(5, 99)),
            "<a>\n  <b>1 &lt; 2</b>\n  <c>\n    <d>\n5</d>\n  </c>\n</a>"
        );
        assert_eq!(cut.copied(at(1, 3), at(2, 2)), "1 &lt; 2</b>\n  <c");
        assert_eq!(cut.copied(at(1, 0), at(2, 0)), "  <b>1 &lt; 2</b>\n");
        assert_eq!(cut.copied(at(5, 0), at(99, 0)), "</a>");
        assert_eq!(cut.copied(at(99, 0), at(100, 0)), "");
    }

    #[test]
    fn what_is_not_read_is_not_cut() {
        assert!(matches!(XmlLines::of("<a>"), Err(LinesError::Document(_))));
        let many = |count: usize| format!("<a>{}</a>", "<b/>".repeat(count));
        assert!(XmlLines::of(many(MAX_LINES - 2)).is_ok());
        assert!(matches!(
            XmlLines::of(many(MAX_LINES - 1)),
            Err(LinesError::TooMany)
        ));
    }
}
