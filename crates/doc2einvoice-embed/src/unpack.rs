// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Unpacking the streams of a PDF within limits.
//!
//! A few kilobytes can unpack to gigabytes, once more in every stage they are
//! packed in, and many objects can refer to one stream. So each stage counts
//! towards what may be unpacked, and so does one that fails; and of a file that
//! is only looked at, no more than its beginning is unpacked.

use std::io::Read;

use flate2::read::ZlibDecoder;
use lopdf::{Dictionary, Document, Object, Stream, dictionary};

use crate::text::{at, dictionary_of, entries};

pub const MEBIBYTE: usize = 1024 * 1024;

const FLATE: &[u8] = b"FlateDecode";
/// The ways to pack data that are unpacked here. Pictures have others, which
/// are left to what draws them.
const WAYS: [&[u8]; 4] = [
    FLATE,
    b"ASCII85Decode",
    b"ASCIIHexDecode",
    b"RunLengthDecode",
];
/// How many times data may be packed: once is the rule.
const MOST_STAGES: usize = 4;
/// The most a byte packed by Flate unpacks to; the other ways stay below.
const LARGEST_RATIO: usize = 1032;
/// A predictor from this one on changes the bytes that were packed.
const FIRST_PREDICTOR: i64 = 2;

/// How much of a file is looked at, and how much of each stage is unpacked for
/// that.
const HEAD_BYTES: usize = 4096;
const HEAD_STAGE_BYTES: usize = 64 * HEAD_BYTES;

/// The ways a stream is packed, the first to undo first. None where they cannot
/// be read, or are more than are undone.
fn ways<'a>(document: &'a Document, stream: &'a Dictionary) -> Option<Vec<&'a [u8]>> {
    let Ok(filters) = stream.get(b"Filter") else {
        return Some(Vec::new());
    };
    let filters = entries(document, filters);
    if filters.len() > MOST_STAGES {
        return None;
    }
    filters
        .into_iter()
        .map(|filter| document.dereference(filter).ok()?.1.as_name().ok())
        .collect()
}

/// What a stage was packed with, such as a predictor.
fn parameters<'a>(
    document: &'a Document,
    stream: &'a Dictionary,
    stage: usize,
) -> Option<&'a Dictionary> {
    let all = entries(document, stream.get(b"DecodeParms").ok()?);
    dictionary_of(document.dereference(all.get(stage)?).ok()?.1)
}

/// The content of a stream, within what is `left` to unpack; that is less by
/// every stage afterwards.
///
/// | The stream                               | Result      | Taken off         |
/// |------------------------------------------|-------------|-------------------|
/// | not packed                               | its content | its size          |
/// | packed once or more                      | its content | every stage, by   |
/// |                                          |             | what is more: its |
/// |                                          |             | data or what they |
/// |                                          |             | unpack to         |
/// | larger than what is left, in any stage   | none        | all               |
/// | packed by Flate and damaged              | what can be | the same          |
/// |                                          | read of it  |                   |
/// | otherwise damaged                        | none        | what it could     |
/// |                                          |             | have unpacked to  |
/// | packed in another way than `WAYS`, or    | none        | nothing           |
/// | more than `MOST_STAGES` times            |             |                   |
pub fn whole(document: &Document, stream: &Stream, left: &mut usize) -> Option<Vec<u8>> {
    let ways = ways(document, &stream.dict)?;
    if ways.iter().any(|way| !WAYS.contains(way)) {
        return None;
    }
    if ways.is_empty() {
        *left = left.checked_sub(stream.content.len())?;
        return Some(stream.content.clone());
    }
    let mut data = stream.content.clone();
    for (stage, way) in ways.into_iter().enumerate() {
        let size = data.len();
        let mut packed = Stream::new(dictionary! { "Filter" => Object::Name(way.to_vec()) }, data);
        if let Some(parameters) = parameters(document, &stream.dict, stage) {
            packed.dict.set("DecodeParms", parameters.clone());
        }
        let Ok(unpacked) = packed.decompressed_content_with_limit(*left) else {
            *left = left.saturating_sub(size.saturating_mul(LARGEST_RATIO));
            return None;
        };
        *left = left.saturating_sub(unpacked.len().max(size));
        data = unpacked;
    }
    Some(data)
}

/// The beginning of a file, each stage unpacked as far as the next one needs.
/// None where nothing can be said of it: it is packed in another way than files
/// are, or damaged from the start.
///
/// | The file                                  | Result                         |
/// |-------------------------------------------|--------------------------------|
/// | not packed, or by Flate up to             | its beginning                  |
/// | `MOST_STAGES` times                       |                                |
/// | empty                                     | nothing of it, but not none    |
/// | that breaks off later                     | what there is                  |
/// | that breaks off before the first byte     | none                           |
/// | packed otherwise, or with a predictor     | none                           |
pub fn head(document: &Document, stream: &Stream) -> Option<Vec<u8>> {
    let ways = ways(document, &stream.dict)?;
    let mut reader: Box<dyn Read + '_> = Box::new(&stream.content[..]);
    for (stage, way) in ways.into_iter().enumerate() {
        let predicted = parameters(document, &stream.dict, stage)
            .and_then(|parameters| at(document, parameters, b"Predictor")?.as_i64().ok())
            .is_some_and(|predictor| predictor >= FIRST_PREDICTOR);
        if way != FLATE || predicted {
            return None;
        }
        reader = Box::new(ZlibDecoder::new(reader.take(HEAD_STAGE_BYTES as u64)));
    }
    let mut data = Vec::new();
    let read = reader.take(HEAD_BYTES as u64).read_to_end(&mut data);
    (read.is_ok() || !data.is_empty()).then_some(data)
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use flate2::{Compression, write::ZlibEncoder};
    use lopdf::{Document, Object, Stream, dictionary};

    use super::{HEAD_BYTES, MEBIBYTE, head, whole};

    fn deflated(data: &[u8]) -> Vec<u8> {
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        encoder
            .write_all(data)
            .and_then(|()| encoder.finish())
            .unwrap_or_default()
    }

    fn packed(ways: &[&str], content: Vec<u8>) -> Stream {
        let filters: Vec<Object> = ways.iter().map(|way| Object::from(*way)).collect();
        Stream::new(dictionary! { "Filter" => filters }, content)
    }

    // The table of whole, row by row.
    #[test]
    fn what_is_unpacked_is_taken_off_what_is_left() {
        let none = Document::new();
        let twice =
            |data: &[u8]| packed(&["FlateDecode", "FlateDecode"], deflated(&deflated(data)));
        let (once, again) = (deflated(b"abc"), deflated(&deflated(b"abc")));
        let rows = [
            (packed(&[], b"abc".to_vec()), 100, Some(3), 97),
            (packed(&[], b"abc".to_vec()), 2, None, 2),
            (
                twice(b"abc"),
                100,
                Some(3),
                100 - once.len().max(again.len()) - once.len(),
            ),
            (
                packed(&["ASCIIHexDecode"], b"616263>".to_vec()),
                100,
                Some(3),
                93,
            ),
            (twice(&vec![0; MEBIBYTE]), 10_000, None, 0),
            (packed(&["FlateDecode"], b"x".to_vec()), 100, Some(0), 99),
            (
                packed(&["ASCIIHexDecode"], b"x".to_vec()),
                2000,
                None,
                2000 - 1032,
            ),
            (packed(&["LZWDecode"], b"x".to_vec()), 100, None, 100),
            (packed(&["FlateDecode"; 5], b"x".to_vec()), 100, None, 100),
        ];
        for (row, (stream, mut left, size, after)) in rows.into_iter().enumerate() {
            let content = whole(&none, &stream, &mut left);
            assert_eq!(content.map(|content| content.len()), size, "row {row}");
            assert_eq!(left, after, "row {row}");
        }
    }

    // The table of head, row by row.
    #[test]
    fn of_a_file_only_the_beginning_is_unpacked() {
        let none = Document::new();
        let large = deflated(&vec![b'a'; MEBIBYTE]);
        let mut short = deflated(b"<a>");
        short.truncate(short.len() - 1);
        let mut predicted = packed(&["FlateDecode"], deflated(b"abc"));
        predicted
            .dict
            .set("DecodeParms", dictionary! { "Predictor" => 12 });
        let rows = [
            (packed(&[], b"abc".to_vec()), Some(3)),
            (packed(&["FlateDecode"], large.clone()), Some(HEAD_BYTES)),
            (
                packed(&["FlateDecode", "FlateDecode"], deflated(&large)),
                Some(HEAD_BYTES),
            ),
            (packed(&["FlateDecode"], deflated(b"")), Some(0)),
            (packed(&["FlateDecode"], short), Some(3)),
            (packed(&["FlateDecode"], b"x".to_vec()), None),
            (packed(&["ASCIIHexDecode"], b"61>".to_vec()), None),
            (predicted, None),
        ];
        for (row, (stream, size)) in rows.into_iter().enumerate() {
            let read = head(&none, &stream).map(|head| head.len());
            assert_eq!(read, size, "row {row}");
        }
    }
}
