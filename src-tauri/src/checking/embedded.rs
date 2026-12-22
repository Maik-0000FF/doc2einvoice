// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Finding the e-invoice embedded in a PDF, as ZUGFeRD and Factur-X do.
//!
//! An invoice is told by what it holds, its document element and the
//! specification it names, never by the name it is embedded under: that only
//! says whether a file that cannot be read was meant to be XML.

use doc2einvoice_pdf::{AttachmentFault, AttachmentLimits, PdfError, xml_attachments};
use doc2einvoice_validation::{PartialProfile, specification_identifier};
use serde::Serialize;
use ts_rs::TS;

use super::document::text_of;
use super::outcome::{PartialProfileKind, Refusal};

/// How much of what a PDF embeds is read.
const LIMITS: AttachmentLimits = AttachmentLimits::DEFAULT;

/// How far into a file the mark of a PDF may stand, as readers of PDFs
/// tolerate it.
pub const PDF_MARK_WITHIN: usize = 1024;
const PDF_MARK: &[u8] = b"%PDF-";

/// Whether a file is a PDF, by what it begins with.
#[must_use]
pub fn is_pdf(bytes: &[u8]) -> bool {
    bytes[..bytes.len().min(PDF_MARK_WITHIN)]
        .windows(PDF_MARK.len())
        .any(|window| window == PDF_MARK)
}

/// What a PDF embeds in the way of an invoice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Embedded {
    /// No invoice.
    Nothing,
    /// One invoice in UBL or CII: its text.
    Invoice(String),
    /// Something of an invoice that is not checked, or more than one.
    Unfit(EmbeddedNote),
}

/// Why what a PDF embeds is not checked, though it is there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum EmbeddedNote {
    /// It is of a profile that holds less than an invoice of EN 16931.
    LessThanInvoice {
        /// That profile.
        profile: PartialProfileKind,
    },
    /// It is an invoice in ZUGFeRD 1.0, older than EN 16931.
    #[serde(rename = "zugferd1")]
    Zugferd1,
    /// There are several invoices that differ, and nothing says which one
    /// counts.
    Several,
    /// It is damaged, or written or packed in a way that is not read.
    Damaged,
    /// It is larger than what is unpacked.
    #[serde(rename_all = "camelCase")]
    TooLarge {
        /// The largest size that is unpacked, in bytes.
        #[ts(type = "number")]
        limit_bytes: u64,
    },
}

impl From<EmbeddedNote> for Refusal {
    fn from(note: EmbeddedNote) -> Self {
        match note {
            EmbeddedNote::LessThanInvoice { profile } => Self::LessThanInvoice { profile },
            EmbeddedNote::Zugferd1 => Self::Zugferd1,
            EmbeddedNote::Several => Self::SeveralInvoices,
            EmbeddedNote::Damaged => Self::EmbeddedDamaged,
            EmbeddedNote::TooLarge { limit_bytes } => Self::EmbeddedTooLarge { limit_bytes },
        }
    }
}

/// The invoice embedded in a PDF.
///
/// | Embedded in the PDF                              | Found                    |
/// |--------------------------------------------------|--------------------------|
/// | nothing, or no XML                               | nothing                  |
/// | XML that is no invoice, as a delivery note       | nothing                  |
/// | an invoice in UBL or CII, whatever its name      | the invoice              |
/// | one of the profile EXTENDED, or of any other     | the invoice: the check   |
/// | beyond EN 16931                                  | names what it left out   |
/// | an invoice beside anything below                 | the invoice              |
/// | the same invoice more than once                  | that invoice             |
/// | several invoices that differ                     | unfit: several           |
/// | the profile MINIMUM or BASIC WL                  | unfit: less than an      |
/// |                                                  | invoice                  |
/// | ZUGFeRD 1.0                                      | unfit: ZUGFeRD 1.0       |
/// | a file named `….xml` larger than the limit       | unfit: too large         |
/// | one that cannot be unpacked, is not in UTF-8,    | unfit: damaged           |
/// | not well-formed or nested too deeply             |                          |
/// | the same, not named as XML, as a web page        | nothing                  |
///
/// Of several unfit ones the first in the order of the table is named.
///
/// # Errors
///
/// Returns the [`PdfError`] of a PDF that is not read.
pub fn find(bytes: &[u8]) -> Result<Embedded, PdfError> {
    let mut invoices = Vec::new();
    let mut unfit: Vec<EmbeddedNote> = Vec::new();
    for attachment in xml_attachments(bytes, LIMITS)? {
        let note = match attachment.content {
            Err(AttachmentFault::TooLarge { limit }) => EmbeddedNote::TooLarge {
                limit_bytes: limit as u64,
            },
            Err(AttachmentFault::Unreadable) => EmbeddedNote::Damaged,
            Ok(content) => match judged(content) {
                Judged::Invoice(text) => {
                    if !invoices.contains(&text) {
                        invoices.push(text);
                    }
                    continue;
                }
                Judged::Other => continue,
                Judged::Unfit(note) => note,
            },
        };
        let broken = matches!(note, EmbeddedNote::Damaged | EmbeddedNote::TooLarge { .. });
        if attachment.named_xml || !broken {
            unfit.push(note);
        }
    }
    if invoices.len() > 1 {
        return Ok(Embedded::Unfit(EmbeddedNote::Several));
    }
    if let Some(invoice) = invoices.pop() {
        return Ok(Embedded::Invoice(invoice));
    }
    unfit.sort_by_key(rank);
    Ok(unfit
        .into_iter()
        .next()
        .map_or(Embedded::Nothing, Embedded::Unfit))
}

/// The place of a note in the order of the table of [`find`].
const fn rank(note: &EmbeddedNote) -> u8 {
    match note {
        EmbeddedNote::Several => 0,
        EmbeddedNote::LessThanInvoice { .. } => 1,
        EmbeddedNote::Zugferd1 => 2,
        EmbeddedNote::TooLarge { .. } => 3,
        EmbeddedNote::Damaged => 4,
    }
}

enum Judged {
    Invoice(String),
    Unfit(EmbeddedNote),
    /// Well-formed XML that is no invoice.
    Other,
}

fn judged(content: Vec<u8>) -> Judged {
    let Ok(text) = text_of(content) else {
        return Judged::Unfit(EmbeddedNote::Damaged);
    };
    match specification_identifier(&text).map_err(Refusal::from) {
        Ok(identifier) => match PartialProfile::of(identifier.as_deref()) {
            Some(profile) => Judged::Unfit(EmbeddedNote::LessThanInvoice {
                profile: profile.into(),
            }),
            None => Judged::Invoice(text),
        },
        Err(Refusal::Zugferd1) => Judged::Unfit(EmbeddedNote::Zugferd1),
        Err(Refusal::UnsupportedDocument { .. }) => Judged::Other,
        Err(_) => Judged::Unfit(EmbeddedNote::Damaged),
    }
}

/// PDFs with embedded files, for the tests of every module that opens one.
#[cfg(test)]
pub(crate) mod testing {
    use crate::drafting::test_files::{
        embedding, invoice_page, packed_stream, pdf_embedding_beside,
    };

    /// An invoice in CII that names a specification and nothing else.
    pub fn cii(specification: &str) -> String {
        format!(
            r#"<rsm:CrossIndustryInvoice xmlns:rsm="urn:un:unece:uncefact:data:standard:CrossIndustryInvoice:100" xmlns:ram="urn:un:unece:uncefact:data:standard:ReusableAggregateBusinessInformationEntity:100"><rsm:ExchangedDocumentContext><ram:GuidelineSpecifiedDocumentContextParameter><ram:ID>{specification}</ram:ID></ram:GuidelineSpecifiedDocumentContextParameter></rsm:ExchangedDocumentContext></rsm:CrossIndustryInvoice>"#
        )
    }

    pub const EN16931: &str = "urn:cen.eu:en16931:2017";
    pub const EXTENDED: &str = "urn:cen.eu:en16931:2017#conformant#urn:factur-x.eu:1p0:extended";
    pub const MINIMUM: &str = "urn:factur-x.eu:1p0:minimum";
    pub const ZUGFERD_1: &str =
        r#"<rsm:CrossIndustryDocument xmlns:rsm="urn:ferd:CrossIndustryDocument:invoice:1p0"/>"#;
    pub const NAME: &str = "factur-x.xml";

    /// A PDF with a page that shows an invoice number, embedding the files.
    pub fn pdf_with(files: &[(&str, &[u8])]) -> Vec<u8> {
        pdf_showing(&invoice_page("RE-1"), files)
    }

    /// The same, its page drawn by `page`: nothing for a scan.
    pub fn pdf_showing(page: &str, files: &[(&str, &[u8])]) -> Vec<u8> {
        let files: Vec<_> = files
            .iter()
            .map(|(name, content)| embedding(name, &packed_stream(content, 0)))
            .collect();
        pdf_embedding_beside(page, &files)
    }
}

#[cfg(test)]
mod tests {
    use doc2einvoice_pdf::PdfError;

    use super::testing::{EN16931, EXTENDED, MINIMUM, NAME, ZUGFERD_1, cii, pdf_with};
    use super::{Embedded, EmbeddedNote, LIMITS, find, is_pdf};
    use crate::checking::outcome::PartialProfileKind;

    /// A row of the table: its name, the files the PDF embeds, and what is found.
    type Row<'a> = (&'a str, Vec<(&'a str, &'a [u8])>, Embedded);

    // The table of find, row by row.
    #[test]
    fn an_invoice_is_told_by_what_it_holds() {
        let invoice = cii(EN16931);
        let extended = cii(EXTENDED);
        let minimum = cii(MINIMUM);
        let basic_wl = cii("urn:factur-x.eu:1p0:basicwl");
        let ubl = r#"<Invoice xmlns="urn:oasis:names:specification:ubl:schema:xsd:Invoice-2"/>"#;
        let marked = format!("\u{FEFF}{invoice}");
        let deep = format!("{}{}", "<a>".repeat(10_000), "</a>".repeat(10_000));
        let less = |profile| Embedded::Unfit(EmbeddedNote::LessThanInvoice { profile });
        let found = |text: &str| Embedded::Invoice(text.to_owned());
        let damaged = Embedded::Unfit(EmbeddedNote::Damaged);
        let large = vec![b'<'; LIMITS.each + 1];
        let rows: Vec<Row<'_>> = vec![
            ("nothing", vec![], Embedded::Nothing),
            ("a picture", vec![("a.png", b"\x89PNG")], Embedded::Nothing),
            ("other XML", vec![("a.xml", b"<note/>")], Embedded::Nothing),
            ("CII", vec![(NAME, invoice.as_bytes())], found(&invoice)),
            ("UBL", vec![("xrechnung.xml", ubl.as_bytes())], found(ubl)),
            (
                "another name",
                vec![("factur-y.xml", invoice.as_bytes())],
                found(&invoice),
            ),
            (
                "no name of XML",
                vec![("data", invoice.as_bytes())],
                found(&invoice),
            ),
            (
                "a byte order mark",
                vec![(NAME, marked.as_bytes())],
                found(&invoice),
            ),
            (
                "EXTENDED",
                vec![(NAME, extended.as_bytes())],
                found(&extended),
            ),
            (
                "beside others",
                vec![
                    ("a.xml", b"<a"),
                    ("b.xml", minimum.as_bytes()),
                    (NAME, invoice.as_bytes()),
                ],
                found(&invoice),
            ),
            (
                "the same twice",
                vec![(NAME, invoice.as_bytes()), ("copy.xml", marked.as_bytes())],
                found(&invoice),
            ),
            (
                "several",
                vec![(NAME, invoice.as_bytes()), ("b.xml", ubl.as_bytes())],
                Embedded::Unfit(EmbeddedNote::Several),
            ),
            (
                "MINIMUM",
                vec![(NAME, minimum.as_bytes())],
                less(PartialProfileKind::Minimum),
            ),
            (
                "BASIC WL",
                vec![(NAME, basic_wl.as_bytes())],
                less(PartialProfileKind::BasicWl),
            ),
            (
                "ZUGFeRD 1.0",
                vec![("ZUGFeRD-invoice.xml", ZUGFERD_1.as_bytes())],
                Embedded::Unfit(EmbeddedNote::Zugferd1),
            ),
            (
                "too large",
                vec![(NAME, &large)],
                Embedded::Unfit(EmbeddedNote::TooLarge {
                    limit_bytes: LIMITS.each as u64,
                }),
            ),
            ("not well-formed", vec![(NAME, b"<a>")], damaged.clone()),
            ("not UTF-8", vec![(NAME, b"<a>\xE4</a>")], damaged.clone()),
            (
                "nested too deeply",
                vec![(NAME, deep.as_bytes())],
                damaged.clone(),
            ),
            ("a web page", vec![("a.html", b"<p>")], Embedded::Nothing),
            (
                "the first of the order",
                vec![("a.xml", b"<a"), (NAME, minimum.as_bytes())],
                less(PartialProfileKind::Minimum),
            ),
        ];
        for (name, files, expected) in rows {
            assert_eq!(find(&pdf_with(&files)), Ok(expected), "{name}");
        }
        assert_eq!(find(b"<a/>"), Err(PdfError::Invalid));
    }

    #[test]
    fn a_pdf_is_told_by_its_mark() {
        assert!(is_pdf(&pdf_with(&[])));
        assert!(is_pdf(b"\n\n%PDF-1.7"));
        assert!(!is_pdf(b""));
        assert!(!is_pdf(b"%PD"));
        assert!(!is_pdf(b"<Invoice/>"));
        let mut late = vec![b' '; 2000];
        late.extend_from_slice(b"%PDF-1.7");
        assert!(!is_pdf(&late));
    }
}
