// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the new file says of itself: that it is a PDF/A-3 with an e-invoice,
//! how its colours are meant, and what the old one said, such as its title.

use chrono::{NaiveDate, NaiveDateTime, TimeDelta};
use lopdf::{Dictionary, Document, Object, Stream, dictionary};
use quick_xml::escape::escape;

use crate::obstacles::{output_intents, profile_of_file};
use crate::text::{at, decoded, xmp_date};
use crate::xmp::Xmp;
use crate::{Change, Level, Mark, srgb_intent};

/// The program that made the file, as the metadata name it.
const PRODUCER: &str = concat!("doc2einvoice ", env!("CARGO_PKG_VERSION"));

const PDFA_INTENT: &[u8] = b"GTS_PDFA1";

/// The schema the metadata of an e-invoice follow. A PDF/A carries the
/// description of every schema that is not its own.
const SCHEMA: &str = "urn:factur-x:pdfa:CrossIndustryDocument:invoice:1p0#";
const SCHEMA_DESCRIPTION: [(&str, &str); 4] = [
    ("DocumentFileName", "The name of the embedded XML document"),
    (
        "DocumentType",
        "The type of the hybrid document in capital letters, e.g. INVOICE or ORDER",
    ),
    (
        "Version",
        "The actual version of the standard applying to the embedded XML document",
    ),
    (
        "ConformanceLevel",
        "The conformance level of the embedded XML document",
    ),
];
const DOCUMENT_TYPE: &str = "INVOICE";

/// Writes what the file says of itself, with what the old one `said`. None where
/// the PDF has no catalog.
pub fn describe(
    document: &mut Document,
    said: &Said,
    level: Level,
    now: NaiveDateTime,
) -> Option<()> {
    let mut stream = Stream::new(
        dictionary! { "Type" => "Metadata", "Subtype" => "XML" },
        said.xmp(level, now).into_bytes(),
    );
    // To be found by programs that do not read PDF.
    stream.allows_compression = false;
    let metadata = document.add_object(stream);
    // All of it stands in the metadata now; two places could contradict.
    document.trailer.remove(b"Info");

    let intents = intents(document);
    let catalog = document.catalog_mut().ok()?;
    catalog.set("Metadata", metadata);
    catalog.set("OutputIntents", intents);
    // The version stands at the head of the file.
    catalog.remove(b"Version");
    Some(())
}

/// The output intents of the new file.
///
/// | The file has                          | Gets                              |
/// |---------------------------------------|-----------------------------------|
/// | one of PDF/A with its profile         | nothing: it stays                 |
/// | another with a profile, as of a press | one of PDF/A with the same: two   |
/// |                                       | profiles would contradict         |
/// | none with a profile                   | one of PDF/A, for a screen        |
fn intents(document: &mut Document) -> Vec<Object> {
    let mut intents: Vec<Object> = output_intents(document)
        .into_iter()
        .map(|intent| Object::Dictionary(intent.clone()))
        .collect();
    let has_pdfa = output_intents(document).into_iter().any(|intent| {
        intent.has(b"DestOutputProfile")
            && at(document, intent, b"S")
                .and_then(|kind| kind.as_name().ok())
                .is_some_and(|kind| kind == PDFA_INTENT)
    });
    if has_pdfa {
        return intents;
    }
    let profile = profile_of_file(document).cloned();
    let mut intent = srgb_intent_or(document, profile);
    if let Object::Dictionary(intent) = &mut intent {
        intent.set("S", Object::Name(PDFA_INTENT.to_vec()));
    }
    intents.push(intent);
    intents
}

fn srgb_intent_or(document: &mut Document, profile: Option<Object>) -> Object {
    let Some(profile) = profile else {
        return srgb_intent(document);
    };
    let condition = output_intents(document)
        .into_iter()
        .find(|intent| intent.has(b"DestOutputProfile"))
        .and_then(|intent| at(document, intent, b"OutputConditionIdentifier"))
        .cloned()
        .unwrap_or_else(|| Object::string_literal("Custom"));
    Object::Dictionary(dictionary! {
        "Type" => "OutputIntent",
        "OutputConditionIdentifier" => condition.clone(),
        "Info" => condition,
        "DestOutputProfile" => profile,
    })
}

/// What the old file said of itself: in its list of such things (`Info`), and
/// where that says nothing, in its metadata. The files made here have the
/// metadata alone.
#[derive(Default)]
pub struct Said {
    title: Option<String>,
    authors: Vec<String>,
    subject: Option<String>,
    keywords: Option<String>,
    creator: Option<String>,
    created: Option<NaiveDateTime>,
    marks: Vec<Mark>,
}

/// The most of the metadata that is read, unpacked.
const LARGEST_METADATA: usize = 16 * 1024 * 1024;

impl Said {
    pub fn of(document: &Document) -> Self {
        let info = document
            .trailer
            .get_deref(b"Info", document)
            .ok()
            .and_then(|info| info.as_dict().ok());
        let text = |key: &[u8]| text_at(document, info?, key);
        let metadata = document
            .catalog()
            .ok()
            .and_then(|catalog| at(document, catalog, b"Metadata")?.as_stream().ok())
            .and_then(|metadata| {
                if metadata.dict.has(b"Filter") {
                    metadata
                        .decompressed_content_with_limit(LARGEST_METADATA)
                        .ok()
                } else {
                    Some(metadata.content.clone())
                }
            })
            .filter(|metadata| metadata.len() <= LARGEST_METADATA)
            .map(|metadata| Xmp::read(&metadata))
            .unwrap_or_default();
        let marks = [
            (metadata.pdf_ua, Mark::PdfUa),
            (metadata.level_a, Mark::PdfALevelA),
        ];
        Self {
            title: text(b"Title").or(metadata.title),
            authors: text(b"Author").map_or(metadata.authors, |author| vec![author]),
            subject: text(b"Subject").or(metadata.subject),
            keywords: text(b"Keywords").or(metadata.keywords),
            creator: text(b"Creator").or(metadata.creator),
            created: text(b"CreationDate")
                .and_then(|date| moment(&date))
                .or(metadata.created),
            marks: marks
                .into_iter()
                .filter_map(|(has, mark)| has.then_some(mark))
                .collect(),
        }
    }

    /// The marks the file had and the new one does not.
    pub fn marks(&self) -> impl Iterator<Item = Change> {
        self.marks.iter().copied().map(Change::MarkLeftOut)
    }

    fn xmp(&self, level: Level, now: NaiveDateTime) -> String {
        let alternative = |tag: &str, text: &Option<String>| {
            listed(tag, "Alt", r#" xml:lang="x-default""#, text.as_slice())
        };
        let plain = |tag: &str, text: Option<&str>| {
            text.map_or_else(String::new, |text| {
                format!("   <{tag}>{}</{tag}>\n", escape(text))
            })
        };
        let created = self.created.unwrap_or(now);
        let (begin, end) = (
            "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>",
            "<?xpacket end=\"w\"?>",
        );
        [
            format!("{begin}\n<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n"),
            " <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n".to_owned(),
            described(
                "xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\"",
                &[
                    plain("pdfaid:part", Some("3")),
                    plain("pdfaid:conformance", Some("B")),
                ],
            ),
            described(
                "xmlns:dc=\"http://purl.org/dc/elements/1.1/\"",
                &[
                    plain("dc:format", Some("application/pdf")),
                    alternative("dc:title", &self.title),
                    listed("dc:creator", "Seq", "", &self.authors),
                    alternative("dc:description", &self.subject),
                ],
            ),
            described(
                "xmlns:pdf=\"http://ns.adobe.com/pdf/1.3/\"",
                &[
                    plain("pdf:Producer", Some(PRODUCER)),
                    plain("pdf:Keywords", self.keywords.as_deref()),
                ],
            ),
            described(
                "xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\"",
                &[
                    plain("xmp:CreatorTool", self.creator.as_deref()),
                    plain("xmp:CreateDate", Some(&xmp_date(created))),
                    plain("xmp:ModifyDate", Some(&xmp_date(now))),
                ],
            ),
            schema(),
            described(
                &format!("xmlns:fx=\"{SCHEMA}\""),
                &[
                    plain("fx:DocumentType", Some(DOCUMENT_TYPE)),
                    plain("fx:DocumentFileName", Some(level.file_name())),
                    plain("fx:Version", Some(level.version())),
                    plain("fx:ConformanceLevel", Some(level.name())),
                ],
            ),
            format!(" </rdf:RDF>\n</x:xmpmeta>\n{end}"),
        ]
        .concat()
    }
}

fn described(namespace: &str, lines: &[String]) -> String {
    format!(
        "  <rdf:Description rdf:about=\"\" {namespace}>\n{}  </rdf:Description>\n",
        lines.concat()
    )
}

/// Texts in a list of their own, as the schema of some asks for.
fn listed(tag: &str, list: &str, attribute: &str, texts: &[String]) -> String {
    if texts.is_empty() {
        return String::new();
    }
    let entries: Vec<String> = texts
        .iter()
        .map(|text| format!("<rdf:li{attribute}>{}</rdf:li>", escape(text.as_str())))
        .collect();
    let entries = entries.concat();
    format!("   <{tag}><rdf:{list}>{entries}</rdf:{list}></{tag}>\n")
}

fn schema() -> String {
    let properties = SCHEMA_DESCRIPTION.map(|(name, description)| {
        format!(
            "       <rdf:li rdf:parseType=\"Resource\">\
             <pdfaProperty:name>{name}</pdfaProperty:name>\
             <pdfaProperty:valueType>Text</pdfaProperty:valueType>\
             <pdfaProperty:category>external</pdfaProperty:category>\
             <pdfaProperty:description>{description}</pdfaProperty:description></rdf:li>\n"
        )
    });
    described(
        "xmlns:pdfaExtension=\"http://www.aiim.org/pdfa/ns/extension/\" \
         xmlns:pdfaSchema=\"http://www.aiim.org/pdfa/ns/schema#\" \
         xmlns:pdfaProperty=\"http://www.aiim.org/pdfa/ns/property#\"",
        &[
            "   <pdfaExtension:schemas><rdf:Bag><rdf:li rdf:parseType=\"Resource\">\n".to_owned(),
            "     <pdfaSchema:schema>Factur-X PDFA Extension Schema</pdfaSchema:schema>\n"
                .to_owned(),
            format!("     <pdfaSchema:namespaceURI>{SCHEMA}</pdfaSchema:namespaceURI>\n"),
            "     <pdfaSchema:prefix>fx</pdfaSchema:prefix>\n".to_owned(),
            "     <pdfaSchema:property><rdf:Seq>\n".to_owned(),
            properties.concat(),
            "     </rdf:Seq></pdfaSchema:property>\n".to_owned(),
            "   </rdf:li></rdf:Bag></pdfaExtension:schemas>\n".to_owned(),
        ],
    )
}

fn text_at(document: &Document, info: &Dictionary, key: &[u8]) -> Option<String> {
    let text = decoded(at(document, info, key)?.as_str().ok()?);
    (!text.is_empty()).then_some(text)
}

/// A moment as a PDF writes it, in UTC.
///
/// | Date                       | Moment                            |
/// |----------------------------|-----------------------------------|
/// | `D:20260916103000+02'00'`  | 2026-09-16 08:30:00               |
/// | `D:20260916103000Z`        | 2026-09-16 10:30:00               |
/// | `D:20260916103000`         | the same: no zone is known        |
/// | `20260916`, `D:202609`     | the day, the first of the month   |
/// | `D:20261332`, `gestern`, `` | none                             |
fn moment(date: &str) -> Option<NaiveDateTime> {
    const PARTS: [(usize, u32); 5] = [(4, 1), (6, 1), (8, 0), (10, 0), (12, 0)];
    let date = date.strip_prefix("D:").unwrap_or(date);
    let digits = date
        .find(|sign: char| !sign.is_ascii_digit())
        .unwrap_or(date.len());
    let (digits, zone) = date.split_at(digits);
    let year: i32 = digits.get(..4)?.parse().ok()?;
    let [month, day, hour, minute, second] = PARTS.map(|(from, missing)| {
        digits
            .get(from..from + 2)
            .and_then(|part| part.parse().ok())
            .unwrap_or(missing)
    });
    let local = NaiveDate::from_ymd_opt(year, month, day)?.and_hms_opt(hour, minute, second)?;
    let mut offset = zone
        .get(1..)
        .unwrap_or_default()
        .split('\'')
        .map(|part| part.parse::<i64>().unwrap_or(0));
    let minutes = offset.next().unwrap_or(0) * 60 + offset.next().unwrap_or(0);
    let offset = TimeDelta::try_minutes(minutes)?;
    match zone.chars().next() {
        Some('+') => local.checked_sub_signed(offset),
        Some('-') => local.checked_add_signed(offset),
        _ => Some(local),
    }
}

#[cfg(test)]
mod tests {
    use super::moment;
    use crate::text::xmp_date;

    // The table of moment, row by row.
    #[test]
    fn dates_are_read_as_their_table_says() {
        for (date, expected) in [
            ("D:20260916103000+02'00'", Some("2026-09-16T08:30:00Z")),
            ("D:20260916103000-01'30'", Some("2026-09-16T12:00:00Z")),
            ("D:20260916103000Z", Some("2026-09-16T10:30:00Z")),
            ("D:20260916103000", Some("2026-09-16T10:30:00Z")),
            ("20260916", Some("2026-09-16T00:00:00Z")),
            ("D:202609", Some("2026-09-01T00:00:00Z")),
            ("D:20261332", None),
            ("gestern", None),
            ("", None),
            ("D:2026é", Some("2026-01-01T00:00:00Z")),
            ("D:20260916103000+é", Some("2026-09-16T10:30:00Z")),
        ] {
            assert_eq!(moment(date).map(xmp_date).as_deref(), expected, "{date}");
        }
    }
}
