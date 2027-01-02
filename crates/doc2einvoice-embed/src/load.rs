// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Loading the objects of a PDF within limits.
//!
//! Most objects of a file stand packed in streams of objects, and the library
//! unpacks those as it loads the file. It bounds each of them, not all of them
//! together: a file of many small streams could unpack to any size. So the
//! streams that could be such are counted first, and share one bound.

use doc2einvoice_pdf::PdfError;
use lopdf::{Document, LoadOptions};

const MEBIBYTE: usize = 1024 * 1024;

/// The most that is unpacked of all streams of objects together, and of one.
const TOGETHER: usize = 512 * MEBIBYTE;
const EACH: usize = 64 * MEBIBYTE;

/// What begins an object and a stream in the file.
const OBJECT: &[u8] = b"obj";
const STREAM: &[u8] = b"stream";
/// What ends with that word as well, and begins no stream.
const END: &[u8] = b"end";
/// A key every stream of objects has, and what a name is written with that
/// hides its letters.
const KEY: &[u8] = b"First";
const ESCAPE: u8 = b'#';

/// The objects of a PDF.
///
/// | Data                                         | Result            |
/// |----------------------------------------------|-------------------|
/// | a PDF                                        | its objects       |
/// | no PDF, or damaged beyond reading            | invalid           |
/// | one that needs a password                    | encrypted         |
/// | one encrypted without                        | its objects; that |
/// |                                              | it was is told    |
/// |                                              | as an obstacle    |
pub fn load(pdf: &[u8]) -> Result<Document, PdfError> {
    let each = (TOGETHER / streams_of_objects(pdf).max(1)).min(EACH);
    let document =
        Document::load_mem_with_options(pdf, LoadOptions::with_max_decompressed_size(each))
            .map_err(|error| match error {
                lopdf::Error::InvalidPassword => PdfError::Encrypted,
                _ => PdfError::Invalid,
            })?;
    if document.is_encrypted() {
        return Err(PdfError::Encrypted);
    }
    Ok(document)
}

/// How many streams of a file could be streams of objects, by what stands
/// between the beginning of the object and the stream: never fewer than there
/// are.
fn streams_of_objects(pdf: &[u8]) -> usize {
    let mut count = 0;
    let mut object = 0;
    let mut at = 0;
    while at < pdf.len() {
        let rest = &pdf[at..];
        if rest.starts_with(OBJECT) {
            at += OBJECT.len();
            object = at;
        } else if rest.starts_with(STREAM) {
            let head = &pdf[object..at];
            let could_be =
                head.windows(KEY.len()).any(|part| part == KEY) || head.contains(&ESCAPE);
            if could_be && !head.ends_with(END) {
                count += 1;
            }
            at += STREAM.len();
            object = at;
        } else {
            at += 1;
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::streams_of_objects;

    #[test]
    fn streams_that_could_hold_objects_are_counted() {
        let rows: [(&[u8], usize); 6] = [
            (b"", 0),
            (b"1 0 obj << /Length 3 >> stream\nabc\nendstream endobj", 0),
            (b"1 0 obj << /Type /ObjStm /N 1 /First 4 >> stream\nabc\nendstream", 1),
            (b"1 0 obj << /N 1 /#46irst 4 >> stream\nabc\nendstream", 1),
            (
                b"1 0 obj << /First 4 >> stream\na\nendstream endobj 2 0 obj << /First 4 >> stream\nb\nendstream",
                2,
            ),
            (b"1 0 obj << /First 4 >> endobj 2 0 obj << >> stream\nb\nendstream", 0),
        ];
        for (data, count) in rows {
            assert_eq!(
                streams_of_objects(data),
                count,
                "{}",
                String::from_utf8_lossy(data)
            );
        }
    }
}
