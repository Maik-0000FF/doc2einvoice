// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The table of `xml_attachments`, row by row, on files made here.

mod support;

use std::io::{self, Write};

use doc2einvoice_pdf::{Attachment, AttachmentFault, AttachmentLimits, PdfError, xml_attachments};
use flate2::Compression;
use flate2::write::ZlibEncoder;

use support::{embedding, packed_stream, pdf_embedding};

const XML: &[u8] = b"<?xml version=\"1.0\"?><Invoice/>";
const SMALL: AttachmentLimits = AttachmentLimits {
    pdf_bytes: 1 << 20,
    each: 1000,
    together: 1500,
    files: 3,
};

fn deflated(data: &[u8]) -> io::Result<Vec<u8>> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::best());
    encoder.write_all(data)?;
    encoder.finish()
}

/// XML of exactly `size` bytes.
fn xml_of(size: usize) -> Vec<u8> {
    let mut xml = b"<a>".to_vec();
    xml.resize(size, b'x');
    xml
}

fn read(pdf: &[u8]) -> Vec<Attachment> {
    xml_attachments(pdf, SMALL).unwrap_or_else(|error| unreachable!("{error}"))
}

fn named(name: &str, content: &[u8]) -> Attachment {
    Attachment {
        name: name.to_owned(),
        named_xml: true,
        content: Ok(content.to_vec()),
    }
}

fn faults(found: &[Attachment]) -> Vec<Option<AttachmentFault>> {
    found
        .iter()
        .map(|each| each.content.as_ref().err().copied())
        .collect()
}

#[test]
fn a_file_without_attachments_has_none() {
    assert_eq!(read(&support::pdf("")), []);
}

#[test]
fn xml_is_found_packed_or_not_and_whatever_it_is_called() -> io::Result<()> {
    let once = deflated(XML)?;
    let twice = deflated(&once)?;
    for (stream, stages) in [(XML, 0), (&once, 1), (&twice, 2)] {
        let pdf = pdf_embedding(&[embedding("Factur-X.XML", &packed_stream(stream, stages))]);
        assert_eq!(read(&pdf), [named("Factur-X.XML", XML)], "{stages}");
        let pdf = pdf_embedding(&[embedding("invoice.dat", &packed_stream(stream, stages))]);
        let other = Attachment {
            named_xml: false,
            ..named("invoice.dat", XML)
        };
        assert_eq!(read(&pdf), [other], "{stages}");
    }
    Ok(())
}

#[test]
fn other_files_are_left_out_and_xml_by_name_comes_first() {
    let pdf = pdf_embedding(&[
        embedding("photo.png", &packed_stream(b"\x89PNG", 0)),
        embedding("other.bin", &packed_stream(b" \n<b/>", 0)),
        embedding("a.xml", &packed_stream(XML, 0)),
    ]);
    let names: Vec<String> = read(&pdf).into_iter().map(|each| each.name).collect();
    assert_eq!(names, ["a.xml", "other.bin"]);
}

#[test]
fn a_file_associated_with_the_document_alone_is_found_and_one_named_twice_is_one() {
    let file = embedding("a.xml", &packed_stream(XML, 0));
    for pdf in [
        support::pdf_associating(std::slice::from_ref(&file), false),
        support::pdf_associating(&[file], true),
    ] {
        assert_eq!(read(&pdf), [named("a.xml", XML)]);
    }
}

#[test]
fn a_tree_that_leads_back_into_itself_ends() {
    let pdf = support::pdf_with_looping_names(&embedding("a.xml", &packed_stream(XML, 0)));
    assert_eq!(read(&pdf), [named("a.xml", XML)]);
}

#[test]
fn what_cannot_be_unpacked_is_named_where_it_is_called_xml() {
    let broken = packed_stream(b"no zlib", 1);
    let otherwise = b"<< /Length 4 /Filter /LZWDecode >>\nstream\nabcd\nendstream".to_vec();
    let predicted =
        b"<< /Length 4 /Filter /FlateDecode /DecodeParms << /Predictor 12 >> >>\nstream\nabcd\nendstream"
            .to_vec();
    // Said to be packed so often that following it would never end well.
    let endless = packed_stream(XML, 10_000);
    for stream in [broken, otherwise, predicted, endless] {
        assert_eq!(
            faults(&read(&pdf_embedding(&[embedding("a.xml", &stream)]))),
            [Some(AttachmentFault::Unreadable)]
        );
        assert_eq!(read(&pdf_embedding(&[embedding("a.dat", &stream)])), []);
    }
}

#[test]
fn every_limit_holds() -> io::Result<()> {
    let too_large = Some(AttachmentFault::TooLarge { limit: SMALL.each });
    for stages in [0, 1] {
        let stream = |size: usize| -> io::Result<Vec<u8>> {
            let xml = xml_of(size);
            Ok(if stages == 0 {
                packed_stream(&xml, 0)
            } else {
                packed_stream(&deflated(&xml)?, 1)
            })
        };
        let of = |sizes: &[usize]| -> io::Result<Vec<Option<AttachmentFault>>> {
            let files = sizes
                .iter()
                .enumerate()
                .map(|(index, size)| Ok(embedding(&format!("{index}.xml"), &stream(*size)?)))
                .collect::<io::Result<Vec<_>>>()?;
            Ok(faults(&read(&pdf_embedding(&files))))
        };
        assert_eq!(of(&[SMALL.each])?, [None]);
        assert_eq!(of(&[SMALL.each + 1])?, [too_large]);
        // Together: the second one is beyond what the first one left.
        assert_eq!(
            of(&[SMALL.each, SMALL.together - SMALL.each])?,
            [None, None]
        );
        assert_eq!(
            of(&[SMALL.each, SMALL.together - SMALL.each + 1])?,
            [None, too_large]
        );
        // No more files than allowed.
        assert_eq!(of(&[10, 10, 10, 10])?.len(), SMALL.files);
    }
    Ok(())
}

/// A stage on the way that is too large ends the unpacking there, though the
/// file itself would be small. What it did not use is left: the file after it is
/// still read, up to what is unpacked of all together.
#[test]
fn a_stage_on_the_way_is_held_to_the_limit() -> io::Result<()> {
    // Zlib data followed by much that does not belong to it: a small file,
    // but a large stage.
    let mut inner = deflated(XML)?;
    inner.resize(SMALL.each * 100, 0);
    let bomb = deflated(&inner)?;
    let pdf = pdf_embedding(&[
        embedding("a.xml", &packed_stream(&bomb, 2)),
        embedding("b.xml", &packed_stream(XML, 0)),
    ]);
    let too_large = Some(AttachmentFault::TooLarge { limit: SMALL.each });
    assert_eq!(faults(&read(&pdf)), [too_large, None]);

    let two = pdf_embedding(&[
        embedding("a.xml", &packed_stream(&bomb, 2)),
        embedding("b.xml", &packed_stream(&bomb, 2)),
        embedding("c.xml", &packed_stream(XML, 0)),
    ]);
    assert_eq!(faults(&read(&two)), [too_large, too_large, too_large]);
    Ok(())
}

#[test]
fn what_is_no_pdf_or_too_large_is_refused() {
    assert_eq!(xml_attachments(b"<a/>", SMALL), Err(PdfError::Invalid));
    let large = vec![0; SMALL.pdf_bytes + 1];
    assert_eq!(
        xml_attachments(&large, SMALL),
        Err(PdfError::TooLarge {
            limit: SMALL.pdf_bytes
        })
    );
}
