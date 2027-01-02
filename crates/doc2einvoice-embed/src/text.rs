// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The texts and dates of a PDF outside its pages.

use chrono::NaiveDateTime;
use lopdf::{Dictionary, Document, Object, ObjectId, StringFormat};

const UTF16_MARK: [u8; 2] = [0xFE, 0xFF];
const UTF8_MARK: [u8; 3] = [0xEF, 0xBB, 0xBF];

/// Where the encoding of PDF texts differs from Latin-1: what stands from the
/// first of these bytes on.
const FIRST_SPECIAL: u8 = 0x80;
const SPECIAL: [char; 31] = [
    '•', '†', '‡', '…', '—', '–', 'ƒ', '⁄', '‹', '›', '−', '‰', '„', '“', '”', '‘', '’', '‚', '™',
    'ﬁ', 'ﬂ', 'Ł', 'Œ', 'Š', 'Ÿ', 'Ž', 'ı', 'ł', 'œ', 'š', 'ž',
];
const EURO: u8 = 0xA0;

/// The text a string of a PDF stands for.
///
/// | String                            | Text                             |
/// |-----------------------------------|----------------------------------|
/// | begins with the mark of UTF-16    | read as that                     |
/// | begins with the mark of UTF-8     | read as that                     |
/// | any other                         | by the encoding of PDF texts     |
/// | with characters that are none     | those replaced                   |
/// | with control characters           | without them: XML has no place   |
/// |                                   | for them                         |
pub fn decoded(string: &[u8]) -> String {
    let text = if let Some(utf16) = string.strip_prefix(&UTF16_MARK) {
        let units = utf16
            .chunks_exact(2)
            .map(|pair| u16::from_be_bytes([pair[0], pair[1]]));
        char::decode_utf16(units)
            .map(|character| character.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect()
    } else if let Some(utf8) = string.strip_prefix(&UTF8_MARK) {
        String::from_utf8_lossy(utf8).into_owned()
    } else {
        string.iter().map(|byte| of_byte(*byte)).collect()
    };
    text.chars()
        .filter(|character| !character.is_control())
        .collect::<String>()
        .trim()
        .to_owned()
}

fn of_byte(byte: u8) -> char {
    if byte == EURO {
        return '€';
    }
    byte.checked_sub(FIRST_SPECIAL)
        .and_then(|at| SPECIAL.get(usize::from(at)))
        .copied()
        .unwrap_or(char::from(byte))
}

/// A text as a string of a PDF.
pub fn encoded(text: &str) -> Object {
    if text.is_ascii() {
        return Object::string_literal(text);
    }
    let units = text.encode_utf16().flat_map(u16::to_be_bytes);
    let bytes = UTF16_MARK.into_iter().chain(units).collect();
    Object::String(bytes, StringFormat::Hexadecimal)
}

/// A moment in UTC as a PDF writes it.
pub fn pdf_date(moment: NaiveDateTime) -> Object {
    Object::string_literal(moment.format("D:%Y%m%d%H%M%SZ").to_string())
}

/// A moment in UTC as XMP writes it.
pub fn xmp_date(moment: NaiveDateTime) -> String {
    moment.format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// The value of a key, a reference to it followed.
pub fn at<'a>(
    document: &'a Document,
    dictionary: &'a Dictionary,
    key: &[u8],
) -> Option<&'a Object> {
    dictionary.get_deref(key, document).ok()
}

/// The same for a dictionary, also that of a stream.
pub fn dictionary_at<'a>(
    document: &'a Document,
    dictionary: &'a Dictionary,
    key: &[u8],
) -> Option<&'a Dictionary> {
    at(document, dictionary, key).and_then(dictionary_of)
}

pub fn dictionary_of(object: &Object) -> Option<&Dictionary> {
    match object {
        Object::Dictionary(dictionary) => Some(dictionary),
        Object::Stream(stream) => Some(&stream.dict),
        _ => None,
    }
}

/// An object, or what a reference to one leads to, with the number it has.
pub fn resolved<'a>(
    document: &'a Document,
    object: &'a Object,
) -> (Option<ObjectId>, Option<&'a Object>) {
    document
        .dereference(object)
        .map_or((None, None), |(id, object)| (id, Some(object)))
}

/// The entries of an array, each led to, or of a single object in its place.
pub fn entries<'a>(document: &'a Document, object: &'a Object) -> Vec<&'a Object> {
    match resolved(document, object).1 {
        Some(Object::Array(entries)) => entries.iter().collect(),
        Some(_) => vec![object],
        None => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use lopdf::Object;

    use super::{decoded, encoded};

    // The table of decoded, row by row.
    #[test]
    fn texts_are_read_as_their_table_says() {
        let rows: [(&[u8], &str); 8] = [
            (b"Rechnung", "Rechnung"),
            (b"\xFE\xFF\x00\xDC\x20\xAC", "Ü€"),
            (b"\xEF\xBB\xBF\xC3\x9C", "Ü"),
            (b"\xDCber \x84 \xA0 \x8C", "Über — € „"),
            (b"\xFE\xFF\xD8\x00", "\u{FFFD}"),
            (b"a\x00b\nc", "abc"),
            (b"  x ", "x"),
            (b"", ""),
        ];
        for (string, text) in rows {
            assert_eq!(decoded(string), text, "{string:?}");
        }
    }

    #[test]
    fn a_text_written_is_read_as_it_was() {
        for text in ["factur-x.xml", "Maße – Größe €.xlsx"] {
            let Object::String(bytes, _) = encoded(text) else {
                unreachable!("no string")
            };
            assert_eq!(decoded(&bytes), text);
        }
    }
}
