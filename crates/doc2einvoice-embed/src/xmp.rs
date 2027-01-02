// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading what a PDF says of itself in its metadata (XMP): the files made here
//! say it there alone.

use chrono::{DateTime, NaiveDate, NaiveDateTime};
use quick_xml::escape::resolve_xml_entity;
use quick_xml::events::{BytesStart, Event};
use quick_xml::name::{Namespace, QName, ResolveResult};
use quick_xml::{NsReader, XmlVersion};

const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
const DUBLIN_CORE: &str = "http://purl.org/dc/elements/1.1/";
const PDF: &str = "http://ns.adobe.com/pdf/1.3/";
const XMP: &str = "http://ns.adobe.com/xap/1.0/";
const PDF_A: &str = "http://www.aiim.org/pdfa/ns/id/";
const PDF_UA: &str = "http://www.aiim.org/pdfua/ns/id/";

/// The level of PDF/A that promises a file anyone can have read out.
const ACCESSIBLE: &str = "A";

/// What the metadata say, as far as it is taken over or told.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Xmp {
    pub title: Option<String>,
    pub authors: Vec<String>,
    pub subject: Option<String>,
    pub keywords: Option<String>,
    pub creator: Option<String>,
    pub created: Option<NaiveDateTime>,
    /// Whether the file is said to be a PDF/UA.
    pub pdf_ua: bool,
    /// Whether it is said to be a PDF/A of the level A.
    pub level_a: bool,
}

/// What of the metadata is looked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    Title,
    Author,
    Subject,
    Keywords,
    Creator,
    Created,
    PdfUa,
    Level,
}

impl Field {
    fn of(namespace: &ResolveResult<'_>, name: &str) -> Option<Self> {
        let ResolveResult::Bound(Namespace(namespace)) = namespace else {
            return None;
        };

        [
            (DUBLIN_CORE, "title", Self::Title),
            (DUBLIN_CORE, "creator", Self::Author),
            (DUBLIN_CORE, "description", Self::Subject),
            (PDF, "Keywords", Self::Keywords),
            (XMP, "CreatorTool", Self::Creator),
            (XMP, "CreateDate", Self::Created),
            (PDF_UA, "part", Self::PdfUa),
            (PDF_A, "conformance", Self::Level),
        ]
        .into_iter()
        .find(|(of, called, _)| of == namespace && *called == name)
        .map(|(_, _, field)| field)
    }
}

impl Xmp {
    /// What metadata say. Those that cannot be read say what was read until then.
    ///
    /// | Written                                | Read                          |
    /// |----------------------------------------|-------------------------------|
    /// | as an element, or as an attribute of   | the same                      |
    /// | the description                        |                               |
    /// | a title in several languages           | the first                     |
    /// | several authors                        | each                          |
    /// | with other prefixes than usual         | by what those stand for       |
    /// | empty, or white space alone            | nothing                       |
    /// | not in UTF-8, or no XML                | nothing                       |
    pub fn read(data: &[u8]) -> Self {
        let mut said = Self::default();
        let Ok(text) = std::str::from_utf8(data) else {
            return said;
        };
        let mut reader = NsReader::from_str(text.trim_start_matches('\u{feff}'));
        // The field whose element is open, how many stand open within it, and
        // the text read of it.
        let mut open: Option<(Field, usize, String)> = None;
        while let Ok((namespace, event)) = reader.read_resolved_event() {
            let started = match &event {
                Event::Start(start) | Event::Empty(start) => {
                    Field::of(&namespace, start.local_name().as_ref())
                }
                _ => None,
            };
            match event {
                Event::Start(start) => {
                    said.attributes(&reader, &start);
                    match &mut open {
                        Some((_, depth, text)) => {
                            *depth += 1;
                            text.clear();
                        }
                        None => open = started.map(|field| (field, 0, String::new())),
                    }
                }
                Event::Empty(empty) => said.attributes(&reader, &empty),
                Event::Text(part) => {
                    if let Some((_, _, text)) = &mut open {
                        text.push_str(&part);
                    }
                }
                Event::CData(part) => {
                    if let Some((_, _, text)) = &mut open {
                        text.push_str(&part);
                    }
                }
                Event::GeneralRef(reference) => {
                    if let Some((_, _, text)) = &mut open {
                        match reference.resolve_char_ref() {
                            Ok(Some(character)) => text.push(character),
                            _ => text.push_str(resolve_xml_entity(&reference).unwrap_or_default()),
                        }
                    }
                }
                Event::End(_) => {
                    if let Some((field, depth, text)) = &mut open {
                        // The text stands in the innermost element.
                        said.take(*field, text);
                        text.clear();
                        if *depth == 0 {
                            open = None;
                        } else {
                            *depth -= 1;
                        }
                    }
                }
                Event::Eof => break,
                _ => {}
            }
        }
        said
    }

    fn attributes(&mut self, reader: &NsReader<&[u8]>, element: &BytesStart<'_>) {
        for attribute in element.attributes().flatten() {
            let (namespace, name) = reader
                .resolver()
                .resolve_attribute(QName(attribute.key.as_ref()));
            let is_rdf = matches!(&namespace, ResolveResult::Bound(Namespace(of)) if *of == RDF);
            if is_rdf {
                continue;
            }
            if let Some(field) = Field::of(&namespace, name.as_ref())
                && let Ok(text) = attribute.normalized_value(XmlVersion::Implicit1_0)
            {
                self.take(field, &text);
            }
        }
    }

    /// Takes a text of a field: the first counts, but each of the authors.
    fn take(&mut self, field: Field, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        let place = match field {
            Field::Title => &mut self.title,
            Field::Subject => &mut self.subject,
            Field::Keywords => &mut self.keywords,
            Field::Creator => &mut self.creator,
            Field::Author => {
                self.authors.push(text.to_owned());
                return;
            }
            Field::Created => {
                self.created = self.created.or_else(|| moment(text));
                return;
            }
            Field::PdfUa => {
                self.pdf_ua = true;
                return;
            }
            Field::Level => {
                self.level_a |= text == ACCESSIBLE;
                return;
            }
        };
        place.get_or_insert_with(|| text.to_owned());
    }
}

/// A moment as XMP writes it, in UTC; one without a zone as it stands.
fn moment(text: &str) -> Option<NaiveDateTime> {
    if let Ok(moment) = DateTime::parse_from_rfc3339(text) {
        return Some(moment.naive_utc());
    }
    ["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%dT%H:%M"]
        .iter()
        .find_map(|form| NaiveDateTime::parse_from_str(text, form).ok())
        .or_else(|| {
            NaiveDate::parse_from_str(text, "%Y-%m-%d")
                .ok()?
                .and_hms_opt(0, 0, 0)
        })
}

#[cfg(test)]
mod tests {
    use super::{Xmp, moment};
    use crate::text::xmp_date;

    fn read(description: &str) -> Xmp {
        Xmp::read(
            format!(
                "<?xpacket begin=\"\u{feff}\"?><x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\
                 <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
                 <rdf:Description xmlns:dc=\"http://purl.org/dc/elements/1.1/\" \
                 xmlns:a=\"http://ns.adobe.com/xap/1.0/\" \
                 xmlns:pdf=\"http://ns.adobe.com/pdf/1.3/\" \
                 xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\" \
                 xmlns:ua=\"http://www.aiim.org/pdfua/ns/id/\" {description}\
                 </rdf:RDF></x:xmpmeta>"
            )
            .as_bytes(),
        )
    }

    // The table of read, row by row.
    #[test]
    fn metadata_are_read_as_their_table_says() {
        let by_elements = read(
            "><dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">M&#xFC;ller &amp; Co</rdf:li>\
             <rdf:li xml:lang=\"en\">Other</rdf:li></rdf:Alt></dc:title>\
             <dc:creator><rdf:Seq><rdf:li>A</rdf:li><rdf:li> B </rdf:li></rdf:Seq></dc:creator>\
             <dc:description><rdf:Alt><rdf:li> </rdf:li></rdf:Alt></dc:description>\
             <a:CreatorTool>Tool</a:CreatorTool>\
             <a:CreateDate>2026-09-16T10:30:00+02:00</a:CreateDate>\
             <pdfaid:conformance>A</pdfaid:conformance><ua:part>1</ua:part></rdf:Description>",
        );
        assert_eq!(by_elements.title.as_deref(), Some("Müller & Co"));
        assert_eq!(by_elements.authors, ["A", "B"]);
        assert_eq!(by_elements.subject, None);
        assert_eq!(by_elements.creator.as_deref(), Some("Tool"));
        assert_eq!(
            by_elements.created.map(xmp_date).as_deref(),
            Some("2026-09-16T08:30:00Z")
        );
        assert!(by_elements.pdf_ua && by_elements.level_a);

        let by_attributes =
            read("a:CreatorTool=\"T &lt;1&gt;\" pdf:Keywords=\"k\" pdfaid:conformance=\"B\"/>");
        assert_eq!(by_attributes.creator.as_deref(), Some("T <1>"));
        assert_eq!(by_attributes.keywords.as_deref(), Some("k"));
        assert!(!by_attributes.level_a && !by_attributes.pdf_ua);

        for nothing in [&b""[..], b"no XML", b"<a", b"\xFF\xFE<\x00"] {
            assert_eq!(Xmp::read(nothing), Xmp::default());
        }
    }

    #[test]
    fn moments_are_read_with_their_zone_or_without() {
        for (text, expected) in [
            ("2026-09-16T10:30:00+02:00", Some("2026-09-16T08:30:00Z")),
            ("2026-09-16T10:30:00Z", Some("2026-09-16T10:30:00Z")),
            ("2026-09-16T10:30:00", Some("2026-09-16T10:30:00Z")),
            ("2026-09-16", Some("2026-09-16T00:00:00Z")),
            ("gestern", None),
        ] {
            assert_eq!(moment(text).map(xmp_date).as_deref(), expected, "{text}");
        }
    }
}
