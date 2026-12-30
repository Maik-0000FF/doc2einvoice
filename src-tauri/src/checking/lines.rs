// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The XML of a check, or of the e-invoice a draft was made from, as the
//! interface draws it: the lines of the document (`XmlLines`), long tags and
//! values shortened. An attached file stands in an invoice as one value of
//! megabytes, which nothing could draw; the whole of it is asked for on its own.

use std::fmt;
use std::sync::{Arc, OnceLock};

use doc2einvoice_validation::{Hit, LineKind, LinesError, Place, Position, XmlLines};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How much of a tag and of a value is shown at first, in characters.
const SHOWN_CHARS: usize = 200;

/// The most places of a search that are told, beside how many there are.
const MOST_HITS: usize = 5000;

/// An XML that is shown, cut into lines at the first look and kept so for the
/// next one. A copy of it is the same XML, cut once for all.
#[derive(Clone)]
pub struct ShownXml {
    text: Arc<str>,
    cut: Arc<OnceLock<Result<XmlLines, LinesError>>>,
}

/// Without the content: it takes megabytes.
impl fmt::Debug for ShownXml {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ShownXml")
            .field("text", &self.text.len())
            .field("cut", &self.cut.get().is_some())
            .finish()
    }
}

impl ShownXml {
    /// The XML of a text, without the mark of UTF-8 in front, not cut yet.
    #[must_use]
    pub fn of(text: Arc<str>) -> Self {
        Self {
            text,
            cut: Arc::default(),
        }
    }

    /// Its lines, or why there are none. Cutting a large one takes a while:
    /// whoever holds it behind a lock looks at a copy, outside of that.
    ///
    /// # Errors
    ///
    /// Why it was not cut into lines.
    pub fn lines(&self) -> Result<&XmlLines, &LinesError> {
        self.cut
            .get_or_init(|| XmlLines::of(Arc::clone(&self.text)))
            .as_ref()
    }
}

/// The XML of a document held, or why it is not shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum XmlOutcome {
    /// Its lines.
    Lines {
        /// In their order.
        lines: Vec<XmlLineView>,
    },
    /// It has more lines than are shown.
    TooMany {
        /// The most that are shown.
        most: usize,
    },
    /// The document is not held any more, as its tab was closed, or has no XML.
    Closed,
    /// It could not be cut into lines. What was checked is well-formed, so that
    /// the reason lies in the program; the XML a draft file holds need not be,
    /// where the file was written by another hand.
    Internal,
}

/// A line of the XML: a tag, a value and a tag, each empty where the line has
/// none. Lengths are in units of UTF-16, as the interface counts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct XmlLineView {
    /// What stands on it.
    pub kind: XmlLineKind,
    /// How many elements it stands in.
    pub depth: usize,
    /// The line its element ends on: itself, but for one that is open.
    pub end: usize,
    /// The tag it begins with, as far as it is shown at first. A value in it
    /// may have line breaks.
    pub head: String,
    /// How long that tag is.
    pub head_length: usize,
    /// The value, as far as it is shown at first: at most its first line.
    pub value: String,
    /// How long the value is.
    pub value_length: usize,
    /// The tag it ends with.
    pub tail: String,
}

/// What stands on a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum XmlLineKind {
    /// The start tag of an element that holds others.
    Open,
    /// An element with its text, or without any.
    Whole,
    /// The end tag of an element that holds others.
    Close,
    /// Text beside elements.
    Text,
    /// A comment.
    Comment,
    /// The declaration, or an instruction to a program.
    Instruction,
}

/// Where a finding leads in the XML.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct XmlPlace {
    /// The line of the element.
    pub line: usize,
    /// Whether the element named is there; otherwise it is the one around it.
    pub exact: bool,
}

/// A place in a line: how far into its text, without the indentation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct XmlPosition {
    /// The line.
    pub line: usize,
    /// How far into its text.
    pub offset: usize,
}

/// What a search in the XML found.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct XmlHits {
    /// How often the text stands in it.
    pub count: usize,
    /// Where, the first of them.
    pub hits: Vec<XmlHit>,
}

/// A text found in a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct XmlHit {
    /// The line.
    pub line: usize,
    /// Where it begins in the text of the line.
    pub from: usize,
    /// Where it ends.
    pub to: usize,
}

impl XmlOutcome {
    /// The lines of a document as they are drawn.
    #[must_use]
    pub fn of(cut: Result<&XmlLines, &LinesError>) -> Self {
        match cut {
            Ok(cut) => Self::Lines {
                lines: cut
                    .lines()
                    .iter()
                    .map(|line| {
                        let head = cut.head(line);
                        let value = cut.value(line);
                        XmlLineView {
                            kind: line.kind.into(),
                            depth: line.depth,
                            end: line.end,
                            head_length: units(&head),
                            head: beginning(&head).to_owned(),
                            value_length: units(value),
                            value: shortened(value).to_owned(),
                            tail: cut.tail(line).into_owned(),
                        }
                    })
                    .collect(),
            },
            Err(LinesError::TooMany) => Self::TooMany {
                most: doc2einvoice_validation::MAX_LINES,
            },
            Err(LinesError::Document(_)) => Self::Internal,
        }
    }
}

/// What a search in the lines found.
#[must_use]
pub fn hits(cut: &XmlLines, asked: &str) -> XmlHits {
    let (count, hits) = cut.search(asked, MOST_HITS);
    XmlHits {
        count,
        hits: hits
            .into_iter()
            .map(|Hit { line, from, to }| XmlHit { line, from, to })
            .collect(),
    }
}

impl From<Place> for XmlPlace {
    fn from(Place { line, exact }: Place) -> Self {
        Self { line, exact }
    }
}

impl From<XmlPosition> for Position {
    fn from(XmlPosition { line, offset }: XmlPosition) -> Self {
        Self { line, offset }
    }
}

impl From<LineKind> for XmlLineKind {
    fn from(kind: LineKind) -> Self {
        match kind {
            LineKind::Open => Self::Open,
            LineKind::Whole => Self::Whole,
            LineKind::Close => Self::Close,
            LineKind::Text => Self::Text,
            LineKind::Comment => Self::Comment,
            LineKind::Instruction => Self::Instruction,
        }
    }
}

/// The length of a text as the interface counts it.
fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

/// The first [`SHOWN_CHARS`] of a text, or all of a shorter one.
fn beginning(text: &str) -> &str {
    text.char_indices()
        .nth(SHOWN_CHARS)
        .map_or(text, |(at, _)| &text[..at])
}

/// The beginning of a value: up to its first line break, and to
/// [`SHOWN_CHARS`].
///
/// | Value                                | Shown at first               |
/// |--------------------------------------|------------------------------|
/// | short, on one line                   | all of it                    |
/// | exactly as long as is shown          | all of it                    |
/// | longer                               | its first characters         |
/// | with a line break                    | what stands before it        |
/// | empty                                | nothing                      |
fn shortened(text: &str) -> &str {
    let text = beginning(text);
    text.find(['\n', '\r']).map_or(text, |end| &text[..end])
}

#[cfg(test)]
mod tests {
    use std::io;

    use doc2einvoice_validation::{INDENT, LinesError, XmlLines};

    use super::{SHOWN_CHARS, XmlLineKind, XmlOutcome, shortened};

    /// The file of what the core and the interface both draw by, next to the
    /// bindings: a copied text is indented as the one that is seen.
    const XML_VIEW_FILE: &str = "xml-view.json";

    #[test]
    fn the_indentation_is_written_for_the_interface() -> io::Result<()> {
        let shared = serde_json::json!({ "indent": INDENT });
        let text = serde_json::to_string_pretty(&shared).map_err(io::Error::other)?;
        crate::file::write_beside_bindings(XML_VIEW_FILE, &format!("{text}\n"))
    }

    // The table of shortened, row by row.
    #[test]
    fn a_long_value_is_shown_by_its_beginning() {
        let long = "ä".repeat(SHOWN_CHARS + 1);
        let fits = "ä".repeat(SHOWN_CHARS);
        for (text, expected) in [
            ("", ""),
            ("short", "short"),
            (fits.as_str(), fits.as_str()),
            (long.as_str(), fits.as_str()),
            ("one\r\ntwo", "one"),
            ("\ntwo", ""),
        ] {
            assert_eq!(shortened(text), expected);
        }
    }

    #[test]
    fn a_line_tells_how_long_its_parts_are() {
        let document = format!("<a><b>{}😀</b></a>", "x".repeat(SHOWN_CHARS));
        let cut = XmlLines::of(document);
        let XmlOutcome::Lines { lines } = XmlOutcome::of(cut.as_ref()) else {
            unreachable!("the document is cut into lines")
        };
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].kind, XmlLineKind::Open);
        assert_eq!(lines[0].end, 2);
        assert_eq!(
            (lines[1].head.as_str(), lines[1].tail.as_str()),
            ("<b>", "</b>")
        );
        assert_eq!(lines[1].value.len(), SHOWN_CHARS);
        assert_eq!(lines[1].value_length, SHOWN_CHARS + 2);
        // The tag of an attribute with a break in its value is not cut there.
        let cut = XmlLines::of("<a b=\"1\n2\"/>");
        let XmlOutcome::Lines { lines } = XmlOutcome::of(cut.as_ref()) else {
            unreachable!("the document is cut into lines")
        };
        assert_eq!(lines[0].head, "<a b=\"1\n2\"/>");
        assert!(matches!(
            XmlOutcome::of(Err(&LinesError::TooMany)),
            XmlOutcome::TooMany { .. }
        ));
    }
}
