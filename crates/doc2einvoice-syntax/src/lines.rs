// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which lines of an e-invoice are parts of others, told from its XML alone, and
//! what else of it no draft holds but a user has to know.

use quick_xml::Reader;
use quick_xml::escape::resolve_xml_entity;
use quick_xml::events::Event;

use doc2einvoice_model::WHITE_SPACE;

use crate::cii::names;
use crate::names::TRUE;
use crate::read::{TRUE_AS_NUMBER, Untaken};

/// A line that says it is a part of another, which holds its amounts already.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinePart {
    /// The identifier of the line (BT-126).
    pub line: String,
    /// The identifier of the line it is a part of.
    pub whole: String,
}

/// The local part of a name as the writer uses it.
fn local(name: &str) -> &str {
    name.split_once(':').map_or(name, |(_, local)| local)
}

/// Whether a place ends at the first `inner` in the first `outer`, each by its
/// local name: `…/outer[1]/inner[1]`.
fn ends_in(place: &str, outer: &str, inner: &str) -> bool {
    place
        .strip_suffix("[1]")
        .and_then(|place| place.strip_suffix(inner))
        .and_then(|place| place.strip_suffix("[1]/"))
        .and_then(|place| place.strip_suffix(outer))
        .is_some_and(|before| before.ends_with('/'))
}

impl Untaken {
    /// Whether it stands where a document says if it is a test. UBL has no such
    /// place.
    #[must_use]
    pub fn is_test_mark(&self) -> bool {
        ends_in(
            &self.place,
            names::LOCAL_TEST_INDICATOR,
            local(names::INDICATOR),
        )
    }

    /// Whether it says that the document is a test.
    #[must_use]
    pub fn says_test(&self) -> bool {
        self.is_test_mark() && [TRUE, TRUE_AS_NUMBER].contains(&&*self.text)
    }

    /// Whether it names the line a line is a part of ([`parts_of_lines`]).
    #[must_use]
    pub fn names_whole_line(&self) -> bool {
        ends_in(
            &self.place,
            local(names::ASSOCIATED_DOCUMENT_LINE_DOCUMENT),
            names::LOCAL_PARENT_LINE_ID,
        )
    }
}

/// The lines that say they are parts of others, in the order of the document.
/// Only CII with the extensions of ZUGFeRD and Factur-X says so.
///
/// | A line                                     | Told                        |
/// |--------------------------------------------|-----------------------------|
/// | with an identifier, naming another line    | as a part of that           |
/// | naming none, or an empty one               | not                         |
/// | without an identifier, naming another line | not: nothing tells it apart |
/// | of a document that is not well-formed      | as far as it is read        |
#[must_use]
pub fn parts_of_lines(xml: &str) -> Vec<LinePart> {
    let mut reader = Reader::from_str(xml);
    let mut parts = Vec::new();
    // What the line reached says, and the text of the element reached.
    let mut line = String::new();
    let mut whole = String::new();
    let mut text = String::new();
    loop {
        match reader.read_event() {
            Err(_) | Ok(Event::Eof) => return parts,
            Ok(Event::Start(element)) => {
                text.clear();
                if element.local_name().as_ref() == local(names::ASSOCIATED_DOCUMENT_LINE_DOCUMENT)
                {
                    line.clear();
                    whole.clear();
                }
            }
            Ok(Event::End(element)) => {
                let name = element.local_name();
                let said = text.trim_matches(WHITE_SPACE);
                if name.as_ref() == local(names::LINE_ID) {
                    said.clone_into(&mut line);
                } else if name.as_ref() == names::LOCAL_PARENT_LINE_ID {
                    said.clone_into(&mut whole);
                } else if name.as_ref() == local(names::ASSOCIATED_DOCUMENT_LINE_DOCUMENT)
                    && !line.is_empty()
                    && !whole.is_empty()
                {
                    parts.push(LinePart {
                        line: line.clone(),
                        whole: whole.clone(),
                    });
                }
                text.clear();
            }
            Ok(Event::Text(piece)) => text.push_str(&piece),
            Ok(Event::CData(piece)) => text.push_str(&piece),
            Ok(Event::GeneralRef(named)) => match named.resolve_char_ref() {
                Ok(Some(character)) => text.push(character),
                _ => text.push_str(resolve_xml_entity(&named).unwrap_or_default()),
            },
            Ok(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{LinePart, parts_of_lines};
    use crate::read::Untaken;

    #[test]
    fn a_value_left_out_is_known_by_its_place() {
        let at = |place: &str, text: &str| Untaken {
            term: None,
            place: place.to_owned(),
            text: text.to_owned(),
        };
        let mark = "/A[1]/TestIndicator[1]/Indicator[1]";
        for (text, says) in [("true", true), ("1", true), ("false", false), ("", false)] {
            assert_eq!(at(mark, text).says_test(), says, "{text}");
            assert!(at(mark, text).is_test_mark());
        }
        let whole = "/A[1]/Line[3]/AssociatedDocumentLineDocument[1]/ParentLineID[1]";
        assert!(at(whole, "1").names_whole_line());
        for other in [
            "/A[1]/CopyIndicator[1]/Indicator[1]",
            "/A[1]/NoTestIndicator[1]/Indicator[1]",
            "/A[1]/TestIndicator[1]/Indicator[2]",
            "/A[1]/TestIndicator[1]/Indicator[1]/@x",
            "",
        ] {
            assert!(!at(other, "true").is_test_mark(), "{other}");
            assert!(!at(other, "true").names_whole_line(), "{other}");
        }
    }

    // The table of parts_of_lines, row by row.
    #[test]
    fn a_line_names_the_one_it_is_a_part_of() {
        let line = |inner: &str| {
            format!(
                "<r:Line><r:AssociatedDocumentLineDocument>{inner}\
                 </r:AssociatedDocumentLineDocument></r:Line>"
            )
        };
        let content = [
            line("<r:LineID>1</r:LineID>"),
            line("<r:LineID> 1.1\n</r:LineID><r:ParentLineID>1</r:ParentLineID>"),
            line("<r:LineID>a&amp;b&#49;</r:LineID><r:ParentLineID><![CDATA[1]]></r:ParentLineID>"),
            line("<r:LineID>2</r:LineID><r:ParentLineID/>"),
            line("<r:ParentLineID>1</r:ParentLineID>"),
        ]
        .concat();
        let part = |line: &str| LinePart {
            line: line.to_owned(),
            whole: "1".to_owned(),
        };
        let expected = [part("1.1"), part("a&b1")];
        assert_eq!(parts_of_lines(&format!("<a>{content}</a>")), expected);
        assert_eq!(parts_of_lines(&format!("<a>{content}</b>")), expected);
        assert_eq!(parts_of_lines(""), []);
    }
}
