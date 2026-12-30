// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Counting the values an e-invoice states, without reading it.

use quick_xml::Reader;
use quick_xml::events::Event;

use doc2einvoice_model::WHITE_SPACE;

/// How many elements of a document hold a text: about as many values as its
/// draft and the list of what is not in that hold together. It is told in one
/// pass, so that a document too large for a draft is known before it is read.
///
/// | Document                                    | Counted                      |
/// |---------------------------------------------|------------------------------|
/// | `<a>1</a>`                                  | 1                            |
/// | `<a>1 &amp; 2</a>`, `<a>1<![CDATA[2]]></a>` | 1: one text in parts         |
/// | `<a x="1"/>`                                | 0: what an attribute says    |
/// |                                             | belongs to a value           |
/// | `<a> <b>1</b> </a>`                         | 1: white space is none       |
/// | not well-formed                             | those up to the fault; it is |
/// |                                             | refused where it is read     |
#[must_use]
pub fn values(xml: &str) -> usize {
    let mut reader = Reader::from_str(xml);
    let mut count = 0;
    // Whether the text of the element reached is counted already.
    let mut counted = false;
    loop {
        let holds_text = match reader.read_event() {
            Err(_) | Ok(Event::Eof) => return count,
            Ok(Event::Start(_) | Event::End(_)) => {
                counted = false;
                false
            }
            Ok(Event::Text(text)) => !text.trim_matches(WHITE_SPACE).is_empty(),
            Ok(Event::CData(_) | Event::GeneralRef(_)) => true,
            Ok(_) => false,
        };
        if holds_text && !counted {
            counted = true;
            count += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::values;

    // The table of values, row by row.
    #[test]
    fn the_texts_of_a_document_are_counted() {
        for (xml, count) in [
            ("<a>1</a>", 1),
            ("<a>1 &amp; 2</a>", 1),
            ("<a>1<![CDATA[2]]></a>", 1),
            ("<a x=\"1\"/>", 0),
            ("<a>\n <b>1</b>\t<c>2</c> <d/> </a>", 2),
            ("<a><b>1</b><b>2</a>", 2),
            ("", 0),
        ] {
            assert_eq!(values(xml), count, "{xml}");
        }
    }
}
