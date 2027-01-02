// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Embedding an e-invoice in small PDFs, one for each thing that matters.

use chrono::NaiveDateTime;
use doc2einvoice_embed::{
    Change, EInvoice, EmbedError, Feature, Hybrid, Level, Mark, Obstacle, embed,
};
use doc2einvoice_pdf::{AttachmentLimits, PdfError, xml_attachments};
use lopdf::{Document, Object, dictionary};

#[path = "../../doc2einvoice-pdf/tests/support/mod.rs"]
mod support;

use support::{
    FIRST_EXTRA_OBJECT, embedding, packed_stream, pdf, pdf_associating, pdf_embedding,
    pdf_with_catalog, pdf_with_font, pdf_with_page, stream, text_at,
};

const XML: &[u8] = b"<rsm:CrossIndustryInvoice>new</rsm:CrossIndustryInvoice>";
/// A page that shows a red square and no text.
const SQUARE: &str = "1 0 0 rg 72 72 100 100 re f\n";

const INVOICE: EInvoice<'_> = EInvoice {
    xml: XML,
    level: Level::En16931,
};

fn embedded(pdf: &[u8]) -> Result<Hybrid, EmbedError> {
    embed(pdf, INVOICE, NaiveDateTime::default())
}

fn made(pdf: &[u8]) -> Hybrid {
    embedded(pdf).unwrap_or_else(|error| unreachable!("{error:?}"))
}

fn obstacles(pdf: &[u8]) -> Vec<Obstacle> {
    match embedded(pdf) {
        Err(EmbedError::Unfit(found)) => found,
        Ok(_) => Vec::new(),
        Err(error) => unreachable!("{error:?}"),
    }
}

/// The names of the XML files in a PDF, with what they hold.
fn files(pdf: &[u8]) -> Vec<(String, Vec<u8>)> {
    xml_attachments(pdf, AttachmentLimits::DEFAULT)
        .unwrap_or_else(|error| unreachable!("{error}"))
        .into_iter()
        .map(|file| (file.name, file.content.unwrap_or_default()))
        .collect()
}

fn opened(pdf: &[u8]) -> Document {
    Document::load_mem(pdf).unwrap_or_else(|error| unreachable!("{error}"))
}

fn metadata(pdf: &[u8]) -> String {
    let document = opened(pdf);
    let metadata = document
        .catalog()
        .and_then(|catalog| catalog.get_deref(b"Metadata", &document))
        .and_then(Object::as_stream)
        .map(|stream| stream.content.clone())
        .unwrap_or_default();
    String::from_utf8_lossy(&metadata).into_owned()
}

#[test]
fn an_ordinary_pdf_gets_its_e_invoice() {
    let hybrid = made(&pdf(SQUARE));
    assert_eq!(hybrid.changes, []);
    assert_eq!(
        files(&hybrid.bytes),
        [("factur-x.xml".to_owned(), XML.to_vec())]
    );
    assert!(hybrid.bytes.starts_with(b"%PDF-1.7"));
    let document = opened(&hybrid.bytes);
    assert!(document.trailer.has(b"ID"));
    let catalog = document
        .catalog()
        .unwrap_or_else(|error| unreachable!("{error}"));
    let associated = catalog
        .get(b"AF")
        .and_then(Object::as_array)
        .and_then(|files| document.get_dictionary(files[0].as_reference()?))
        .unwrap_or_else(|error| unreachable!("{error}"));
    let relation = associated.get(b"AFRelationship").and_then(Object::as_name);
    assert!(relation.is_ok_and(|relation| relation == b"Alternative"));
    // The same again gives the same.
    assert_eq!(made(&pdf(SQUARE)), hybrid);
}

#[test]
fn the_metadata_say_what_the_file_is() {
    let said = metadata(&made(&pdf(SQUARE)).bytes);
    for line in [
        "<pdfaid:part>3</pdfaid:part>",
        "<pdfaid:conformance>B</pdfaid:conformance>",
        "<fx:DocumentType>INVOICE</fx:DocumentType>",
        "<fx:DocumentFileName>factur-x.xml</fx:DocumentFileName>",
        "<fx:Version>1.0</fx:Version>",
        "<fx:ConformanceLevel>EN 16931</fx:ConformanceLevel>",
    ] {
        assert!(said.contains(line), "{line}");
    }
    let invoice = EInvoice {
        xml: XML,
        level: Level::XRechnung { version: "3.0" },
    };
    let hybrid = embed(&pdf(SQUARE), invoice, NaiveDateTime::default())
        .unwrap_or_else(|error| unreachable!("{error:?}"));
    assert_eq!(files(&hybrid.bytes)[0].0, "xrechnung.xml");
    let said = metadata(&hybrid.bytes);
    for line in [
        "<fx:DocumentFileName>xrechnung.xml</fx:DocumentFileName>",
        "<fx:Version>3.0</fx:Version>",
        "<fx:ConformanceLevel>XRECHNUNG</fx:ConformanceLevel>",
    ] {
        assert!(said.contains(line), "{line}");
    }
}

/// What the file said of itself stands in the metadata, and there alone.
#[test]
fn the_title_of_a_pdf_stays() {
    let mut document = opened(&pdf(SQUARE));
    let info = document.add_object(dictionary! {
        "Title" => Object::String(b"M\xFCller & S\xF6hne <1>".to_vec(), lopdf::StringFormat::Literal),
        "Author" => Object::string_literal("A"),
        "CreationDate" => Object::string_literal("D:20260916103000+02'00'"),
    });
    document.trailer.set("Info", info);
    let mut bytes = Vec::new();
    assert!(document.save_to(&mut bytes).is_ok());
    let hybrid = made(&bytes);
    let said = metadata(&hybrid.bytes);
    for text in [
        "Müller &amp; Söhne &lt;1&gt;",
        "<rdf:Seq><rdf:li>A</rdf:li></rdf:Seq>",
        "<xmp:CreateDate>2026-09-16T08:30:00Z</xmp:CreateDate>",
        "<xmp:ModifyDate>1970-01-01T00:00:00Z</xmp:ModifyDate>",
    ] {
        assert!(said.contains(text), "{text} in {said}");
    }
    assert!(!opened(&hybrid.bytes).trailer.has(b"Info"));
}

/// A file made here, given another e-invoice, still says what it said.
#[test]
fn what_a_pdf_says_of_itself_outlasts_a_second_time() {
    let mut document = opened(&pdf(SQUARE));
    let info = document.add_object(dictionary! {
        "Title" => Object::string_literal("T"),
        "Author" => Object::string_literal("A"),
        "Subject" => Object::string_literal("S"),
        "Keywords" => Object::string_literal("K"),
        "Creator" => Object::string_literal("C"),
        "CreationDate" => Object::string_literal("D:20260916103000Z"),
    });
    document.trailer.set("Info", info);
    let mut bytes = Vec::new();
    assert!(document.save_to(&mut bytes).is_ok());
    let first = made(&bytes);
    let second = made(&first.bytes);
    assert_eq!(metadata(&first.bytes), metadata(&second.bytes));
    assert!(metadata(&second.bytes).contains("<rdf:li xml:lang=\"x-default\">T</rdf:li>"));
}

/// What the new file cannot promise any more is told.
#[test]
fn a_mark_that_is_lost_is_told() {
    let marked = |mark: &str| {
        let xmp = format!(
            "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" \
             xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\" \
             xmlns:pdfuaid=\"http://www.aiim.org/pdfua/ns/id/\">\
             <rdf:Description {mark}/></rdf:RDF>"
        );
        let entry = format!("/Metadata {FIRST_EXTRA_OBJECT} 0 R");
        made(&pdf_with_catalog(
            SQUARE,
            &entry,
            vec![stream(&xmp).into_bytes()],
        ))
        .changes
    };
    assert_eq!(
        marked("pdfuaid:part=\"1\""),
        [Change::MarkLeftOut(Mark::PdfUa)]
    );
    assert_eq!(
        marked("pdfaid:part=\"3\" pdfaid:conformance=\"A\""),
        [Change::MarkLeftOut(Mark::PdfALevelA)]
    );
    assert_eq!(marked("pdfaid:part=\"3\" pdfaid:conformance=\"U\""), []);
}

/// Whatever it is called, the e-invoice a PDF has is gone from the new file, its
/// content included.
#[test]
fn an_e_invoice_in_the_pdf_is_replaced() {
    let old = b"<?xml version=\"1.0\"?><rsm:CrossIndustryInvoice>old</rsm:CrossIndustryInvoice>";
    for name in [
        "factur-x.xml",
        "ZUGFeRD-invoice.xml",
        "anything.xml",
        "data.bin",
    ] {
        let file = embedding(name, stream(&String::from_utf8_lossy(old)).as_bytes());
        for pdf in [
            pdf_embedding(std::slice::from_ref(&file)),
            pdf_associating(std::slice::from_ref(&file), true),
            pdf_associating(std::slice::from_ref(&file), false),
        ] {
            let hybrid = made(&pdf);
            assert_eq!(hybrid.changes, [Change::EInvoiceReplaced(name.to_owned())]);
            assert_eq!(
                files(&hybrid.bytes),
                [("factur-x.xml".to_owned(), XML.to_vec())]
            );
            let holds_old = opened(&hybrid.bytes).objects.values().any(|object| {
                object
                    .as_stream()
                    .ok()
                    .and_then(|stream| stream.get_plain_content().ok())
                    .is_some_and(|content| content == old)
            });
            assert!(!holds_old, "{name} is still in the file");
        }
    }
}

#[test]
fn other_files_stay_where_their_kind_is_allowed() {
    let content = packed_stream(b"a;b", 0);
    let hybrid = made(&pdf_embedding(&[
        embedding("Ma\\337e.csv", &content),
        embedding("photo.PNG", &content),
    ]));
    let document = opened(&hybrid.bytes);
    let specifications: Vec<_> = document
        .objects
        .values()
        .filter_map(|object| object.as_dict().ok())
        .filter(|dictionary| dictionary.has_type(b"Filespec"))
        .collect();
    assert_eq!(specifications.len(), 3);
    assert!(
        specifications
            .iter()
            .all(|file| file.has(b"AFRelationship"))
    );
    for name in ["tool.exe", "note", "more.docx"] {
        let pdf = pdf_embedding(&[embedding(name, &content)]);
        assert_eq!(obstacles(&pdf), [Obstacle::Attachment(name.to_owned())]);
    }
}

/// A file with what it shows, and the obstacles it has.
type Row = (&'static str, Vec<u8>, Vec<Obstacle>);

fn all_follow(rows: Vec<Row>) {
    for (name, pdf, expected) in rows {
        assert_eq!(obstacles(&pdf), expected, "{name}");
    }
}

fn with_catalog(entries: &str) -> Vec<u8> {
    pdf_with_catalog(SQUARE, entries, Vec::new())
}

/// The square with an object of its own beside it, which its page refers to.
fn with_object(content: &str) -> Vec<u8> {
    let kept = format!("/Kept {FIRST_EXTRA_OBJECT} 0 R");
    pdf_with_page(SQUARE, &kept, &[content.to_owned()])
}

#[test]
fn fonts_and_colours_in_the_way_are_named() {
    let text = text_at(72.0, 700.0, "Rechnung");
    let unseen = text.replace(" Td", " Td 3 Tr");
    let helvetica = || Obstacle::Font("Helvetica".to_owned());
    all_follow(vec![
        ("nothing", pdf(SQUARE), vec![]),
        ("a font not carried", pdf(&text), vec![helvetica()]),
        ("the same, its text unseen", pdf(&unseen), vec![]),
        ("the same, no text shown", pdf("BT /F1 12 Tf ET"), vec![]),
        (
            "inks of a press",
            pdf("1 0 0 0 k 0 0 9 9 re f"),
            vec![Obstacle::Colour],
        ),
        (
            "the same by name",
            pdf("/DeviceCMYK cs 1 0 0 0 sc 0 0 9 9 re f"),
            vec![Obstacle::Colour],
        ),
        ("grey", pdf("0.5 g 0 0 9 9 re f"), vec![]),
        (
            "two at once",
            pdf_with_catalog(&text, "/AA << >>", Vec::new()),
            vec![Obstacle::Active, helvetica()],
        ),
    ]);
}

#[test]
fn scripts_forms_and_signatures_in_the_way_are_named() {
    all_follow(vec![
        (
            "a script",
            with_catalog("/OpenAction << /S /JavaScript /JS (x) >>"),
            vec![Obstacle::Active],
        ),
        (
            "scripts by name",
            with_catalog("/Names << /JavaScript << /Names [] >> >>"),
            vec![Obstacle::Active],
        ),
        (
            "a page to open at",
            with_catalog("/OpenAction << /S /GoTo /D [4 0 R /Fit] >>"),
            vec![],
        ),
        (
            "something done as it closes",
            with_catalog("/AA << >>"),
            vec![Obstacle::Active],
        ),
        (
            "a form",
            with_catalog("/AcroForm << /Fields [4 0 R] >>"),
            vec![Obstacle::Form],
        ),
        (
            "a form without fields",
            with_catalog("/AcroForm << /Fields [] >>"),
            vec![],
        ),
        (
            "a signature",
            with_catalog("/AcroForm << /Fields [4 0 R] /SigFlags 3 >>"),
            vec![Obstacle::Signed],
        ),
        (
            "another signature",
            with_object("<< /Type /Sig /ByteRange [0 1 2 3] /Contents <00> >>"),
            vec![Obstacle::Signed],
        ),
    ]);
}

#[test]
fn notes_in_the_way_are_named() {
    let note = |entries: &str| {
        let note = format!("/Annots [<< /Type /Annot /Rect [0 0 9 9] {entries} >>]");
        pdf_with_page(SQUARE, &note, &[])
    };
    all_follow(vec![
        (
            "a link to an address",
            note("/Subtype /Link /F 4 /A << /S /URI /URI (https://example.com) >>"),
            vec![],
        ),
        (
            "a link that starts a program",
            note("/Subtype /Link /F 4 /A << /S /Launch >>"),
            vec![Obstacle::Active],
        ),
        (
            "a framed link not said to be printed",
            note("/Subtype /Link"),
            vec![Obstacle::Annotation],
        ),
        (
            "a hidden link",
            note("/Subtype /Link /F 6"),
            vec![Obstacle::Annotation],
        ),
        (
            "a note without a look",
            note("/Subtype /Text /F 4"),
            vec![Obstacle::Annotation],
        ),
        (
            "a film",
            note("/Subtype /Movie /F 4 /AP << >>"),
            vec![Obstacle::Annotation],
        ),
    ]);
}

#[test]
fn layers_in_the_way_are_named() {
    let layers = |ways: &str| {
        let layer = "<< /Type /OCG /Name (A) >>".to_owned().into_bytes();
        let (one, other) = (FIRST_EXTRA_OBJECT, FIRST_EXTRA_OBJECT + 1);
        let entries = format!("/OCProperties << /OCGs [{one} 0 R {other} 0 R] {ways} >>");
        pdf_with_catalog(SQUARE, &entries, vec![layer.clone(), layer])
    };
    let unfit = || vec![Obstacle::Feature(Feature::Layers)];
    all_follow(vec![
        ("layers", layers("/D << /Name (D) >>"), vec![]),
        (
            "all of them listed",
            layers("/D << /Name (D) /Order [6 0 R [7 0 R]] >>"),
            vec![],
        ),
        (
            "one not listed",
            layers("/D << /Name (D) /Order [6 0 R] >>"),
            unfit(),
        ),
        ("without a name", layers("/D << >>"), unfit()),
        (
            "two ways of one name",
            layers("/D << /Name (D) >> /Configs [<< /Name (D) >>]"),
            unfit(),
        ),
        (
            "changing by themselves",
            layers("/D << /Name (D) /AS [<< /Event /Print >>] >>"),
            unfit(),
        ),
    ]);
}

#[test]
fn instructions_and_profiles_in_the_way_are_named() {
    let feature = |feature| vec![Obstacle::Feature(feature)];
    let by_profile = |profile: Vec<u8>| {
        let intent = format!(
            "/OutputIntents [<< /S /GTS_PDFA1 /DestOutputProfile {FIRST_EXTRA_OBJECT} 0 R >>]"
        );
        pdf_with_catalog(SQUARE, &intent, vec![profile])
    };
    let note = "/Annots [<< /Type /Annot /Subtype /Stamp /Rect [0 0 9 9] /F 4 \
                /AP << /N 6 0 R /D 6 0 R >> >>]";
    let look = "<< /Subtype /Form /BBox [0 0 9 9] /Length 0 >>\nstream\n\nendstream";
    all_follow(vec![
        (
            "an unknown instruction",
            pdf("0 0 9 9 xyz"),
            feature(Feature::Instruction),
        ),
        ("a part for later readers", pdf("BX 0 0 9 9 re EX"), vec![]),
        (
            "an unknown one within such a part",
            pdf("BX 0 0 9 9 xyz EX"),
            feature(Feature::Instruction),
        ),
        (
            "an unknown way to bring colours to a device",
            pdf("/Best ri"),
            feature(Feature::Instruction),
        ),
        ("a known one", pdf("/Perceptual ri"), vec![]),
        (
            "an unknown way to mix colours",
            with_object("<< /Type /ExtGState /BM /Glow >>"),
            feature(Feature::Instruction),
        ),
        (
            "a known one of mixing",
            with_object("<< /Type /ExtGState /BM [/Multiply] >>"),
            vec![],
        ),
        (
            "a damaged profile",
            by_profile(b"<< /N 3 /Length 1 >>\nstream\nx\nendstream".to_vec()),
            feature(Feature::Profile),
        ),
        (
            "printed as it opens",
            with_catalog("/OpenAction << /S /Named /N /Print >>"),
            vec![Obstacle::Active],
        ),
        (
            "opened at its end",
            with_catalog("/OpenAction << /S /Named /N /LastPage >>"),
            vec![],
        ),
        (
            "a note of two looks",
            pdf_with_page(SQUARE, note, &[look.to_owned()]),
            vec![Obstacle::Annotation],
        ),
        (
            "made while it is shown",
            with_catalog("/NeedsRendering true"),
            feature(Feature::Reader),
        ),
        (
            "asking for more of a reader",
            with_catalog("/Requirements [<< /S /EnableJavaScripts >>]"),
            feature(Feature::Reader),
        ),
        (
            "a page shown in steps",
            pdf_with_page(SQUARE, "/PresSteps << >>", &[]),
            feature(Feature::Reader),
        ),
    ]);
}

#[test]
fn what_else_is_not_allowed_is_named() {
    let with_stream =
        |entries: &str| with_object(&format!("<< {entries} /Length 0 >>\nstream\n\nendstream"));
    let feature = |feature| vec![Obstacle::Feature(feature)];
    all_follow(vec![
        (
            "a picture smoothed",
            with_stream("/Subtype /Image /Interpolate true"),
            feature(Feature::Picture),
        ),
        (
            "packed otherwise",
            with_stream("/Filter /LZWDecode"),
            feature(Feature::Packing),
        ),
        (
            "content elsewhere",
            with_stream("/F (other.bin)"),
            feature(Feature::External),
        ),
        (
            "instructions in PostScript",
            with_stream("/Subtype /PS"),
            feature(Feature::PostScript),
        ),
        (
            "colours changed",
            with_object("<< /Type /ExtGState /TR 4 0 R >>"),
            feature(Feature::Transfer),
        ),
    ]);
}

/// Two files of one name are both kept, under their name.
#[test]
fn files_of_one_name_are_all_kept() {
    let hybrid = made(&pdf_embedding(&[
        embedding("a.csv", &packed_stream(b"one", 0)),
        embedding("a.csv", &packed_stream(b"two", 0)),
        embedding("a.csv", &packed_stream(b"three", 0)),
    ]));
    let document = opened(&hybrid.bytes);
    let held = |wanted: &[u8]| {
        let mut objects = document.objects.values();
        objects.any(|object| {
            object
                .as_stream()
                .is_ok_and(|stream| stream.content == wanted)
        })
    };
    assert!(held(b"one") && held(b"two") && held(b"three"));
    let list = document
        .catalog()
        .and_then(|catalog| catalog.get(b"AF"))
        .and_then(Object::as_array)
        .map(Vec::len);
    assert_eq!(list.ok(), Some(4));
}

/// As many files as are looked at when a PDF is read, the e-invoice included; a
/// file made with that many takes another e-invoice.
#[test]
fn no_more_files_are_embedded_than_are_read() {
    let most = AttachmentLimits::DEFAULT.files;
    let many = |count| pdf_embedding(&vec![embedding("a.csv", &packed_stream(b"1", 0)); count]);
    let full = made(&many(most - 1));
    assert_eq!(
        made(&full.bytes).changes,
        [Change::EInvoiceReplaced("factur-x.xml".to_owned())]
    );
    for count in [most, most + 1] {
        assert_eq!(obstacles(&many(count)), [Obstacle::TooManyAttachments]);
    }
}

/// An old e-invoice goes in whatever encoding of XML it is written.
#[test]
fn an_e_invoice_in_utf_16_is_found() {
    let text = "\u{feff}<rsm:CrossIndustryInvoice>old</rsm:CrossIndustryInvoice>";
    for unit in [u16::to_be_bytes, u16::to_le_bytes] {
        let old: Vec<u8> = text.encode_utf16().flat_map(unit).collect();
        assert_eq!(
            made(&pdf_embedding(&[embedding(
                "old.xml",
                &packed_stream(&old, 0)
            )]))
            .changes,
            [Change::EInvoiceReplaced("old.xml".to_owned())]
        );
    }
}

/// A file whose beginning cannot be looked at could be an e-invoice.
#[test]
fn a_file_that_cannot_be_looked_at_is_named() {
    for content in [
        packed_stream(b"no Flate", 1),
        b"<< /Filter /ASCIIHexDecode /Length 3 >>\nstream\n61>\nendstream".to_vec(),
    ] {
        assert_eq!(
            obstacles(&pdf_embedding(&[embedding("a.xml", &content)])),
            [Obstacle::Attachment("a.xml".to_owned())]
        );
    }
}

/// Of a name no file system takes, only the beginning is told.
#[test]
fn a_file_of_an_overlong_name_is_named_by_its_beginning() {
    let longest = 1024;
    let file = |length: usize| {
        let name = format!("{}.csv", "a".repeat(length - ".csv".len()));
        pdf_embedding(&[embedding(&name, &packed_stream(b"1", 0))])
    };
    assert_eq!(made(&file(longest)).changes, []);
    let found = obstacles(&file(longest + 1));
    assert!(matches!(&found[..], [Obstacle::Attachment(name)] if name.len() == longest));
}

/// An e-invoice that is not in the list of the document goes as well, and one a
/// note shows is named: without it, the note would stand for nothing.
#[test]
fn an_e_invoice_is_found_wherever_it_is() {
    let old = "<rsm:CrossIndustryInvoice>old</rsm:CrossIndustryInvoice>";
    let file = FIRST_EXTRA_OBJECT;
    let specification = format!(
        "<< /Type /Filespec /F (old.xml) /EF << /F {} 0 R >> >>",
        file + 1
    );
    let extra = [specification.clone(), stream(old)];
    let referred = pdf_with_page(SQUARE, &format!("/AF [{file} 0 R]"), &extra);
    let within = pdf_with_page(SQUARE, &format!("/AF [{specification}]"), &extra);
    for pdf in [referred, within] {
        let hybrid = made(&pdf);
        assert_eq!(
            hybrid.changes,
            [Change::EInvoiceReplaced("old.xml".to_owned())]
        );
        let held = opened(&hybrid.bytes).objects.values().any(|object| {
            object
                .as_stream()
                .is_ok_and(|stream| stream.content == old.as_bytes())
        });
        assert!(!held);
    }
    for shown in [format!("{file} 0 R"), specification] {
        let note = format!(
            "/Annots [<< /Type /Annot /Subtype /FileAttachment /Rect [0 0 9 9] /F 4 \
             /AP << /N {} 0 R >> /FS {shown} >>]",
            file + 2
        );
        let look = "<< /Subtype /Form /BBox [0 0 9 9] /Length 0 >>\nstream\n\nendstream";
        let extra = [extra[0].clone(), extra[1].clone(), look.to_owned()];
        assert_eq!(
            obstacles(&pdf_with_page(SQUARE, &note, &extra)),
            [Obstacle::Attachment("old.xml".to_owned())]
        );
    }
}

/// A link is said to be printed where that changes nothing of the print.
#[test]
fn a_link_that_draws_nothing_is_completed() {
    let with = |entries: &str, extra: &[String]| {
        pdf_with_page(SQUARE, &format!("/Annots [{entries}]"), extra)
    };
    let link =
        |entries: &str| format!("<< /Type /Annot /Subtype /Link /Rect [0 0 99 99] {entries} >>");
    let referred = [link("/Border [0 0 0]")];
    for pdf in [
        with(&link("/Border [0 0 0]"), &[]),
        with(&link("/BS << /W 0 >> /F 0"), &[]),
        with(&format!("{FIRST_EXTRA_OBJECT} 0 R"), &referred),
    ] {
        let hybrid = made(&pdf);
        assert_eq!(hybrid.changes, [Change::LinksCompleted]);
        // Said once, it is not said again.
        let again = made(&hybrid.bytes);
        assert_eq!(
            again.changes,
            [Change::EInvoiceReplaced("factur-x.xml".to_owned())]
        );
    }
    for framed in [
        "",
        "/Border [0 0 1]",
        "/BS << /W 2 >>",
        "/Border [0 0 0] /AP << >>",
    ] {
        assert_eq!(
            obstacles(&with(&link(framed), &[])),
            [Obstacle::Annotation],
            "{framed}"
        );
    }
}

/// A profile of a press describes its inks, and no more the colours of a
/// screen.
#[test]
fn colours_are_held_against_the_profile_of_the_file() {
    let intent = format!(
        "/OutputIntents [<< /Type /OutputIntent /S /GTS_PDFX /OutputConditionIdentifier (Press) \
         /DestOutputProfile {FIRST_EXTRA_OBJECT} 0 R >>]"
    );
    // The head of a profile of a press, as far as it is looked at.
    let mut head = vec![b' '; 128];
    for (at, part) in [(0, [0, 0, 0, 128]), (8, [2, 0, 0, 0]), (12, *b"prtr")] {
        head[at..at + 4].copy_from_slice(&part);
    }
    head[16..20].copy_from_slice(b"CMYK");
    head[36..40].copy_from_slice(b"acsp");
    let mut profile = b"<< /N 4 /Length 128 >>\nstream\n".to_vec();
    profile.extend(head);
    profile.extend(b"\nendstream");
    let drawn = |content: &str| pdf_with_catalog(content, &intent, vec![profile.clone()]);
    let hybrid = made(&drawn("1 0 0 0 k 0 0 9 9 re f"));
    let document = opened(&hybrid.bytes);
    let intents = document
        .catalog()
        .and_then(|catalog| catalog.get(b"OutputIntents"))
        .and_then(Object::as_array)
        .map(Vec::len);
    // Its own, and one of PDF/A with the same profile.
    assert_eq!(intents.ok(), Some(2));
    assert_eq!(obstacles(&drawn(SQUARE)), [Obstacle::Colour]);
}

/// Text in a font drawn by instructions is carried, and its colours count.
#[test]
fn a_font_drawn_by_instructions_is_looked_into() {
    let font = |drawn: &str| {
        pdf_with_font(
            &text_at(72.0, 700.0, "a"),
            &format!(
                "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1000 1000] \
                 /FontMatrix [0.001 0 0 0.001 0 0] /FirstChar 97 /LastChar 97 /Widths [1000] \
                 /Encoding << /Differences [97 /a] >> \
                 /CharProcs << /a {FIRST_EXTRA_OBJECT} 0 R >> >>"
            ),
            &[stream(drawn)],
        )
    };
    assert_eq!(obstacles(&font("1000 0 d0 0 0 500 500 re f")), []);
    assert_eq!(
        obstacles(&font("1000 0 d0 1 0 0 0 k 0 0 500 500 re f")),
        [Obstacle::Colour]
    );
}

#[test]
fn what_is_no_pdf_is_refused() {
    assert_eq!(embedded(b"no PDF"), Err(EmbedError::Pdf(PdfError::Invalid)));
}
