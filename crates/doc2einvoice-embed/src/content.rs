// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the pages of a PDF are drawn with: the fonts their text is seen in and
//! the colours they use. Nothing of it is changed.
//!
//! The instructions of each page are followed into all they draw: forms,
//! patterns, soft masks, the characters of fonts drawn by instructions, and the
//! appearance of notes. Each is looked at once.

use std::collections::BTreeSet;

use lopdf::content::Content;
use lopdf::{Dictionary, Document, Object, ObjectId, Stream};

use crate::obstacles::{Feature, INTENTS, Obstacle, is_packed_otherwise};
use crate::profile;
use crate::text::{at, decoded, dictionary_at, dictionary_of, entries, resolved};
use crate::unpack::{self, MEBIBYTE};

/// The most instructions looked at, unpacked, of all pages together.
const MOST_INSTRUCTIONS: usize = 256 * MEBIBYTE;
/// How deep what is drawn may stand in something drawn.
const DEEPEST: usize = 32;

/// The way text is drawn that leaves nothing to be seen.
const INVISIBLE: i64 = 3;

/// The instructions that decide nothing here; any not named is unknown to PDF.
/// Between `BX` and `EX` a reader passes over unknown ones, but PDF/A allows
/// them there no more than elsewhere.
const OTHER_INSTRUCTIONS: [&str; 60] = [
    "b", "B", "b*", "B*", "BDC", "BMC", "BT", "c", "cm", "d", "d0", "d1", "DP", "EMC", "ET", "f",
    "F", "f*", "G", "g", "h", "i", "j", "J", "l", "m", "M", "MP", "n", "re", "ri", "s", "S", "sc",
    "SC", "T*", "Tc", "Td", "TD", "Tj", "TJ", "TL", "Tm", "Ts", "Tw", "Tz", "v", "w", "W", "W*",
    "y", "'", "\"", "BI", "ID", "EI", "q", "Q", "BX", "EX",
];

/// How many colours a screen and a press have.
const SCREEN: i64 = 3;
const PRESS: i64 = 4;

/// The length of what marks a font as a part of it: `ABCDEF+`.
const SUBSET_MARK: usize = 7;
/// What a font without a name is called.
const NAMELESS: &str = "?";

/// Obstacles in what the pages are drawn with. `intent` is how many colours the
/// profile has that device colours are meant by.
pub fn obstacles(document: &Document, intent: i64) -> BTreeSet<Obstacle> {
    let mut scan = Scan {
        document,
        intent,
        seen: BTreeSet::new(),
        left: MOST_INSTRUCTIONS,
        profiles: profile::TOGETHER,
        found: BTreeSet::new(),
    };
    for id in document.get_pages().into_values() {
        scan.page(id);
    }
    scan.found
}

struct Scan<'a> {
    document: &'a Document,
    intent: i64,
    seen: BTreeSet<ObjectId>,
    left: usize,
    /// What may still be unpacked of the descriptions of colours.
    profiles: usize,
    found: BTreeSet<Obstacle>,
}

/// What text is drawn with at a place in the instructions.
#[derive(Clone, Copy, Default)]
struct TextState<'a> {
    font: Option<&'a Object>,
    invisible: bool,
}

impl<'a> Scan<'a> {
    fn page(&mut self, id: ObjectId) {
        let Ok(page) = self.document.get_dictionary(id) else {
            self.found.insert(Obstacle::Unreadable);
            return;
        };
        let resources = self.inherited(page, b"Resources");
        self.group(page, resources);
        let mut instructions = Vec::new();
        if let Ok(contents) = page.get(b"Contents") {
            for part in entries(self.document, contents) {
                match resolved(self.document, part).1 {
                    Some(Object::Stream(stream)) => {
                        let Some(part) = self.unpacked(stream) else {
                            return;
                        };
                        instructions.extend(part);
                        // Two parts never make one word.
                        instructions.push(b'\n');
                    }
                    Some(Object::Null) | None => {}
                    Some(_) => {
                        self.found.insert(Obstacle::Unreadable);
                    }
                }
            }
        }
        self.instructions(&instructions, resources, TextState::default(), 0);
        if let Ok(notes) = page.get(b"Annots") {
            for note in entries(self.document, notes) {
                let looks = resolved(self.document, note)
                    .1
                    .and_then(dictionary_of)
                    .and_then(|note| dictionary_at(self.document, note, b"AP"));
                if let Some(looks) = looks {
                    self.looks_of_a_note(looks);
                }
            }
        }
    }

    /// Each appearance of a note, one for each of its states where it has any.
    fn looks_of_a_note(&mut self, looks: &'a Dictionary) {
        for (_, look) in looks {
            match resolved(self.document, look).1 {
                Some(Object::Dictionary(states)) => {
                    for (_, state) in states {
                        self.drawn(state, None, TextState::default(), 0);
                    }
                }
                Some(_) => self.drawn(look, None, TextState::default(), 0),
                None => {}
            }
        }
    }

    /// A value a page has itself or from the part of the document it stands in.
    fn inherited(&self, page: &'a Dictionary, key: &[u8]) -> Option<&'a Dictionary> {
        let mut at_hand = page;
        for _ in 0..DEEPEST {
            if let Some(value) = dictionary_at(self.document, at_hand, key) {
                return Some(value);
            }
            at_hand = dictionary_at(self.document, at_hand, b"Parent")?;
        }
        None
    }

    /// The content of a stream, within what is left of all together.
    fn unpacked(&mut self, stream: &Stream) -> Option<Vec<u8>> {
        let content = unpack::whole(self.document, stream, &mut self.left);
        if content.is_none() {
            self.found.insert(Obstacle::Unreadable);
        }
        content
    }

    /// Something a page draws: a form with its own instructions, or a picture.
    fn drawn(
        &mut self,
        object: &'a Object,
        around: Option<&'a Dictionary>,
        text: TextState<'a>,
        depth: usize,
    ) {
        let (id, object) = resolved(self.document, object);
        let Some(Object::Stream(stream)) = object else {
            return;
        };
        if id.is_some_and(|id| !self.seen.insert(id)) {
            return;
        }
        let resources = dictionary_at(self.document, &stream.dict, b"Resources").or(around);
        let is_picture = at(self.document, &stream.dict, b"Subtype")
            .and_then(|kind| kind.as_name().ok())
            .is_some_and(|kind| kind == b"Image");
        if is_picture {
            self.picture(&stream.dict, resources);
            return;
        }
        self.group(&stream.dict, resources);
        if let Some(instructions) = self.unpacked(stream) {
            self.instructions(&instructions, resources, text, depth + 1);
        }
    }

    fn picture(&mut self, picture: &'a Dictionary, resources: Option<&'a Dictionary>) {
        for key in [&b"ColorSpace"[..], b"CS"] {
            if let Ok(space) = picture.get(key) {
                self.space(space, resources, 0);
            }
        }
    }

    /// The colours a group of a page or a form is mixed in.
    fn group(&mut self, of: &'a Dictionary, resources: Option<&'a Dictionary>) {
        if let Some(space) =
            dictionary_at(self.document, of, b"Group").and_then(|group| group.get(b"CS").ok())
        {
            self.space(space, resources, 0);
        }
    }

    fn instructions(
        &mut self,
        data: &[u8],
        resources: Option<&'a Dictionary>,
        text: TextState<'a>,
        depth: usize,
    ) {
        if depth > DEEPEST {
            self.found.insert(Obstacle::Unreadable);
            return;
        }
        let Ok(content) = Content::decode(data) else {
            self.found.insert(Obstacle::Unreadable);
            return;
        };
        let mut now = text;
        let mut kept = Vec::new();
        for operation in &content.operations {
            let operands = &operation.operands;
            let name = operands.last().and_then(|last| last.as_name().ok());
            match operation.operator.as_str() {
                "q" => kept.push(now),
                "Q" => now = kept.pop().unwrap_or(now),
                "k" | "K" => self.device(PRESS, resources),
                "rg" | "RG" => self.device(SCREEN, resources),
                "cs" | "CS" => {
                    if let Some(name) = name {
                        self.named_space(name, resources, 0);
                    }
                }
                "scn" | "SCN" => {
                    if let Some(pattern) = self.resource(resources, b"Pattern", name) {
                        self.pattern(pattern, resources, depth);
                    }
                }
                "sh" => {
                    let shading = self.resource(resources, b"Shading", name);
                    if let Some(shading) = shading.and_then(|it| self.dictionary(it)) {
                        self.shading(shading, resources);
                    }
                }
                "gs" => {
                    let state = self.resource(resources, b"ExtGState", name);
                    if let Some(state) = state.and_then(|it| self.dictionary(it)) {
                        self.state(state, &mut now, resources, depth);
                    }
                }
                "Do" => {
                    if let Some(object) = self.resource(resources, b"XObject", name) {
                        self.drawn(object, resources, now, depth);
                    }
                }
                "BI" => {
                    if let Some(Object::Stream(picture)) = operands.first() {
                        self.inline_picture(&picture.dict, resources);
                    }
                }
                "Tf" => {
                    let name = operands.first().and_then(|name| name.as_name().ok());
                    now.font = self.resource(resources, b"Font", name);
                }
                "Tr" => {
                    now.invisible = operands
                        .first()
                        .and_then(|mode| mode.as_i64().ok())
                        .is_some_and(|mode| mode == INVISIBLE);
                }
                "ri" if name.is_none_or(|name| !INTENTS.contains(&name)) => {
                    self.found.insert(Obstacle::Feature(Feature::Instruction));
                }
                "Tj" | "TJ" | "'" | "\"" if !now.invisible => {
                    if let Some(font) = now.font {
                        self.font(font, resources, depth);
                    }
                }
                other if !OTHER_INSTRUCTIONS.contains(&other) => {
                    self.found.insert(Obstacle::Feature(Feature::Instruction));
                }
                _ => {}
            }
        }
    }

    fn dictionary(&self, object: &'a Object) -> Option<&'a Dictionary> {
        resolved(self.document, object).1.and_then(dictionary_of)
    }

    /// What the resources call by a name.
    fn resource(
        &self,
        resources: Option<&'a Dictionary>,
        kind: &[u8],
        name: Option<&[u8]>,
    ) -> Option<&'a Object> {
        dictionary_at(self.document, resources?, kind)?
            .get(name?)
            .ok()
    }

    fn state(
        &mut self,
        state: &'a Dictionary,
        now: &mut TextState<'a>,
        resources: Option<&'a Dictionary>,
        depth: usize,
    ) {
        if let Some(Object::Array(font)) = at(self.document, state, b"Font") {
            now.font = font.first();
        }
        if let Some(mask) = dictionary_at(self.document, state, b"SMask")
            && let Ok(drawn) = mask.get(b"G")
        {
            self.drawn(drawn, resources, TextState::default(), depth);
        }
    }

    fn pattern(&mut self, pattern: &'a Object, resources: Option<&'a Dictionary>, depth: usize) {
        let shading = self
            .dictionary(pattern)
            .and_then(|pattern| dictionary_at(self.document, pattern, b"Shading"));
        match shading {
            Some(shading) => self.shading(shading, resources),
            None => self.drawn(pattern, resources, TextState::default(), depth),
        }
    }

    fn shading(&mut self, shading: &'a Dictionary, resources: Option<&'a Dictionary>) {
        if let Ok(space) = shading.get(b"ColorSpace") {
            self.space(space, resources, 0);
        }
    }

    /// A picture that stands in the instructions themselves, its keys and names
    /// written short.
    fn inline_picture(&mut self, picture: &Dictionary, resources: Option<&'a Dictionary>) {
        for key in [&b"CS"[..], b"ColorSpace"] {
            if let Ok(Object::Name(name)) = picture.get(key) {
                self.named_space(name, resources, 0);
            }
        }
        for key in [&b"F"[..], b"Filter"] {
            if picture
                .get(key)
                .is_ok_and(|filters| is_packed_otherwise(self.document, filters))
            {
                self.found.insert(Obstacle::Feature(Feature::Packing));
            }
        }
        for key in [&b"I"[..], b"Interpolate"] {
            if matches!(picture.get(key), Ok(Object::Boolean(true))) {
                self.found.insert(Obstacle::Feature(Feature::Picture));
            }
        }
    }

    /// Colours of a device, described by the resources or by the profile of the
    /// file, or by nothing.
    fn device(&mut self, colours: i64, resources: Option<&'a Dictionary>) {
        let described: &[u8] = if colours == PRESS {
            b"DefaultCMYK"
        } else {
            b"DefaultRGB"
        };
        let is_described = resources
            .and_then(|resources| dictionary_at(self.document, resources, b"ColorSpace"))
            .is_some_and(|spaces| spaces.has(described));
        if colours != self.intent && !is_described {
            self.found.insert(Obstacle::Colour);
        }
    }

    fn named_space(&mut self, name: &[u8], resources: Option<&'a Dictionary>, depth: usize) {
        match name {
            b"DeviceCMYK" | b"CMYK" => self.device(PRESS, resources),
            b"DeviceRGB" | b"RGB" => self.device(SCREEN, resources),
            b"DeviceGray" | b"G" | b"Pattern" => {}
            name => {
                if let Some(space) = self.resource(resources, b"ColorSpace", Some(name)) {
                    self.space(space, resources, depth + 1);
                }
            }
        }
    }

    /// A description of colours, looked at once.
    fn profile(&mut self, profile: Option<&Object>) {
        let seen = profile
            .and_then(|profile| profile.as_reference().ok())
            .is_some_and(|id| !self.seen.insert(id));
        let fits = seen
            || profile
                .is_some_and(|profile| profile::fits(self.document, profile, &mut self.profiles));
        if !fits {
            self.found.insert(Obstacle::Feature(Feature::Profile));
        }
    }

    /// The colours a space comes down to.
    ///
    /// | Space                                 | Looked at                     |
    /// |---------------------------------------|-------------------------------|
    /// | of a device                           | whether a profile describes it |
    /// | by a profile                          | whether that is one           |
    /// | by a light of its own                 | nothing: it is described      |
    /// | a list of colours, or a pattern       | the space they are in         |
    /// | named inks                            | the space they are shown in   |
    /// |                                       | without them                  |
    fn space(&mut self, space: &'a Object, resources: Option<&'a Dictionary>, depth: usize) {
        if depth > DEEPEST {
            self.found.insert(Obstacle::Unreadable);
            return;
        }
        match resolved(self.document, space).1 {
            Some(Object::Name(name)) => self.named_space(name, resources, depth),
            Some(Object::Array(parts)) => {
                let kind = parts.first().and_then(|kind| kind.as_name().ok());
                let under = match kind {
                    Some(b"Indexed" | b"I" | b"Pattern") => parts.get(1),
                    Some(b"Separation" | b"DeviceN") => parts.get(2),
                    Some(b"DeviceCMYK" | b"DeviceRGB") => parts.first(),
                    Some(b"ICCBased") => {
                        self.profile(parts.get(1));
                        None
                    }
                    _ => None,
                };
                if let Some(under) = under {
                    self.space(under, resources, depth + 1);
                }
            }
            _ => {}
        }
    }

    /// A font text is seen in: it has to be in the file, or be drawn by
    /// instructions, which are looked at.
    fn font(&mut self, font: &'a Object, resources: Option<&'a Dictionary>, depth: usize) {
        let (id, object) = resolved(self.document, font);
        if id.is_some_and(|id| !self.seen.insert(id)) {
            return;
        }
        let Some(font) = object.and_then(dictionary_of) else {
            self.found.insert(Obstacle::Unreadable);
            return;
        };
        let kind = at(self.document, font, b"Subtype").and_then(|kind| kind.as_name().ok());
        let carried = match kind {
            Some(b"Type3") => {
                let own = dictionary_at(self.document, font, b"Resources").or(resources);
                if let Some(characters) = dictionary_at(self.document, font, b"CharProcs") {
                    for (_, character) in characters {
                        self.drawn(character, own, TextState::default(), depth);
                    }
                }
                true
            }
            Some(b"Type0") => font
                .get(b"DescendantFonts")
                .ok()
                .and_then(|below| entries(self.document, below).first().copied())
                .and_then(|below| self.dictionary(below))
                .is_some_and(|below| {
                    let carried = self.is_carried(below);
                    let by_shape = at(self.document, below, b"Subtype")
                        .and_then(|kind| kind.as_name().ok())
                        .is_some_and(|kind| kind == b"CIDFontType2");
                    if carried && by_shape && !below.has(b"CIDToGIDMap") {
                        self.found.insert(Obstacle::Feature(Feature::FontMap));
                    }
                    carried
                }),
            _ => self.is_carried(font),
        };
        if !carried {
            let name = at(self.document, font, b"BaseFont")
                .and_then(|name| name.as_name().ok())
                .map(decoded)
                .filter(|name| !name.is_empty());
            let name = name.as_deref().unwrap_or(NAMELESS);
            self.found
                .insert(Obstacle::Font(without_subset_mark(name).to_owned()));
        }
    }

    fn is_carried(&self, font: &Dictionary) -> bool {
        dictionary_at(self.document, font, b"FontDescriptor").is_some_and(|descriptor| {
            [&b"FontFile"[..], b"FontFile2", b"FontFile3"]
                .iter()
                .any(|key| {
                    at(self.document, descriptor, key)
                        .is_some_and(|program| matches!(program, Object::Stream(_)))
                })
        })
    }
}

/// The name of a font without what marks it as a part of it.
///
/// | Name               | Font        |
/// |--------------------|-------------|
/// | `ABCDEF+Arial`     | `Arial`     |
/// | `Helvetica`        | `Helvetica` |
/// | `Abc+Sans`         | the same    |
fn without_subset_mark(name: &str) -> &str {
    match name.split_at_checked(SUBSET_MARK) {
        Some((mark, rest))
            if mark.ends_with('+')
                && mark.trim_end_matches('+').len() == SUBSET_MARK - 1
                && mark
                    .chars()
                    .take(SUBSET_MARK - 1)
                    .all(|sign| sign.is_ascii_uppercase()) =>
        {
            rest
        }
        _ => name,
    }
}

#[cfg(test)]
mod tests {
    use super::without_subset_mark;

    #[test]
    fn a_font_is_called_without_the_mark_of_a_part() {
        for (name, font) in [
            ("ABCDEF+Arial", "Arial"),
            ("Helvetica", "Helvetica"),
            ("Abc+Sans", "Abc+Sans"),
            ("ABCDEFGH", "ABCDEFGH"),
            ("", ""),
        ] {
            assert_eq!(without_subset_mark(name), font);
        }
    }
}
