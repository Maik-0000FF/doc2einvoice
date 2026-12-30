// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a draft was made from, kept whole with it, so that it is saved with
//! the draft and shown beside it: the printed pages of a PDF, or an e-invoice.

use std::sync::Arc;

use doc2einvoice_model::{DraftSource, bt};
use doc2einvoice_syntax::{LinePart, Untaken, parts_of_lines};
use doc2einvoice_validation::Profile;

/// What a draft was made from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// The printed pages of a PDF, as it was read.
    Pages(Arc<Vec<u8>>),
    /// An e-invoice.
    Invoice(Arc<InvoiceSource>),
}

/// The e-invoice a draft was made from. It is never changed: the draft is
/// saved as a file of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvoiceSource {
    /// The XML, as the file held it.
    pub xml: Vec<u8>,
    /// The PDF it was embedded in, as it was read.
    pub pdf: Option<Arc<Vec<u8>>>,
    /// The specification it says it follows (BT-24). The draft holds none:
    /// the profile it is written for gives it.
    pub specification: Option<String>,
    /// Every value of the XML that is not in the draft.
    pub untaken: Vec<Untaken>,
    /// The lines that are parts of others, found once in the XML.
    parts: Vec<LinePart>,
}

/// How the places end at which a CII document says that it is a test, and at
/// which a line names the one it is a part of. UBL says neither.
const TEST_PLACE: &str = "/TestIndicator[1]/Indicator[1]";
const PARENT_LINE_PLACE: &str = "/AssociatedDocumentLineDocument[1]/ParentLineID[1]";

/// How a document writes that something is so.
const TRUE_TEXTS: [&str; 2] = ["true", "1"];

impl InvoiceSource {
    /// The e-invoice as it was read, or as a draft file kept it.
    #[must_use]
    pub fn new(
        xml: Vec<u8>,
        pdf: Option<Arc<Vec<u8>>>,
        specification: Option<String>,
        untaken: Vec<Untaken>,
    ) -> Self {
        // Looked for only where a line names another: few e-invoices do.
        let any = untaken
            .iter()
            .any(|each| each.place.ends_with(PARENT_LINE_PLACE));
        let text = str::from_utf8(&xml).ok().filter(|_| any);
        let parts = text.map(parts_of_lines).unwrap_or_default();
        Self {
            xml,
            pdf,
            specification,
            untaken,
            parts,
        }
    }

    /// The files attached to the e-invoice, each by its name.
    #[must_use]
    pub fn attachments(&self) -> Vec<String> {
        self.untaken
            .iter()
            .filter(|each| each.term == Some(bt::ATTACHED_DOCUMENT))
            .map(|each| each.text.clone())
            .collect()
    }

    /// How many values are not in the draft beside those told by themselves: the
    /// attached files and what is said of these, such as their kind, that it is
    /// a test, and which line a line is a part of.
    #[must_use]
    pub fn others_untaken(&self) -> usize {
        let of_files: Vec<String> = self
            .untaken
            .iter()
            .filter(|each| each.term == Some(bt::ATTACHED_DOCUMENT))
            .map(|each| format!("{}/@", each.place))
            .collect();
        self.untaken
            .iter()
            .filter(|each| each.term != Some(bt::ATTACHED_DOCUMENT))
            .filter(|each| !each.place.ends_with(TEST_PLACE))
            .filter(|each| !each.place.ends_with(PARENT_LINE_PLACE))
            .filter(|each| !of_files.iter().any(|file| each.place.starts_with(file)))
            .count()
    }

    /// Whether the e-invoice says it is a test.
    #[must_use]
    pub fn is_test(&self) -> bool {
        self.untaken
            .iter()
            .any(|each| each.place.ends_with(TEST_PLACE) && TRUE_TEXTS.contains(&&*each.text))
    }

    /// The lines that say they are parts of others, in the order of the document.
    #[must_use]
    pub fn parts(&self) -> &[LinePart] {
        &self.parts
    }

    /// The specification the e-invoice names, where an invoice written for
    /// `profile` names another.
    ///
    /// | The e-invoice names                       | Written for | Told      |
    /// |-------------------------------------------|-------------|-----------|
    /// | that of the profile                       | the profile | nothing   |
    /// | an older version of XRechnung, or one     | XRechnung   | that one  |
    /// | with an extension                         |             |           |
    /// | EXTENDED, or any other                    | EN 16931    | that one  |
    /// | EN 16931                                  | XRechnung   | that one  |
    /// | none                                      | any         | nothing   |
    #[must_use]
    pub fn specification_replaced(&self, profile: Profile) -> Option<&str> {
        self.specification
            .as_deref()
            .filter(|named| *named != profile.specification_identifier())
    }
}

impl Source {
    /// How the values of the draft are meant.
    #[must_use]
    pub const fn kind(&self) -> DraftSource {
        match self {
            Self::Pages(_) => DraftSource::Pages,
            Self::Invoice(_) => DraftSource::Invoice,
        }
    }

    /// The PDF whose pages are shown beside the draft, if there is one.
    #[must_use]
    pub fn pdf(&self) -> Option<&Arc<Vec<u8>>> {
        match self {
            Self::Pages(pdf) => Some(pdf),
            Self::Invoice(invoice) => invoice.pdf.as_ref(),
        }
    }

    /// The e-invoice, of a draft made from one.
    #[must_use]
    pub fn invoice(&self) -> Option<&InvoiceSource> {
        match self {
            Self::Pages(_) => None,
            Self::Invoice(invoice) => Some(invoice),
        }
    }
}

#[cfg(test)]
mod tests {
    use doc2einvoice_model::{Origin, bt};
    use doc2einvoice_syntax::{Untaken, read_invoice};
    use doc2einvoice_validation::Profile;

    use super::InvoiceSource;

    #[test]
    fn what_the_draft_does_not_say_is_told_of_the_e_invoice() -> Result<(), String> {
        let line = |id: &str, parent: &str| {
            let parent = if parent.is_empty() {
                String::new()
            } else {
                format!("<ram:ParentLineID>{parent}</ram:ParentLineID>")
            };
            format!(
                "<ram:IncludedSupplyChainTradeLineItem><ram:AssociatedDocumentLineDocument>\
                 <ram:LineID>{id}</ram:LineID>{parent}\
                 </ram:AssociatedDocumentLineDocument></ram:IncludedSupplyChainTradeLineItem>"
            )
        };
        let of = |test: &str| -> Result<InvoiceSource, String> {
            let lines = [
                ("1", ""),
                ("1.1", "1"),
                ("1.2", "1"),
                ("2", ""),
                ("2.1", "2"),
            ];
            let lines: String = lines.map(|(id, parent)| line(id, parent)).concat();
            let xml = format!(
                "<rsm:CrossIndustryInvoice \
                 xmlns:rsm=\"urn:un:unece:uncefact:data:standard:CrossIndustryInvoice:100\" \
                 xmlns:ram=\"urn:un:unece:uncefact:data:standard:\
                 ReusableAggregateBusinessInformationEntity:100\" \
                 xmlns:udt=\"urn:un:unece:uncefact:data:standard:UnqualifiedDataType:100\">\
                 <rsm:ExchangedDocumentContext><ram:TestIndicator>\
                 <udt:Indicator>{test}</udt:Indicator></ram:TestIndicator>\
                 </rsm:ExchangedDocumentContext><rsm:SupplyChainTradeTransaction>{lines}\
                 </rsm:SupplyChainTradeTransaction></rsm:CrossIndustryInvoice>"
            );
            let read = read_invoice(&xml, Origin::Invoice).map_err(|error| format!("{error:?}"))?;
            Ok(InvoiceSource::new(
                xml.into_bytes(),
                None,
                None,
                read.untaken,
            ))
        };
        let told = of("true")?;
        assert!(told.is_test());
        let parts = told.parts().iter();
        let parts: Vec<_> = parts.map(|part| (&*part.line, &*part.whole)).collect();
        assert_eq!(parts, [("1.1", "1"), ("1.2", "1"), ("2.1", "2")]);
        assert_eq!(told.others_untaken(), 0);
        assert!(told.attachments().is_empty());
        assert!(!of("false")?.is_test());

        let mut attached = told;
        attached.untaken.push(Untaken {
            term: Some(bt::ATTACHED_DOCUMENT),
            place: "/x".to_owned(),
            text: "hours.pdf".to_owned(),
        });
        assert_eq!(attached.attachments(), ["hours.pdf"]);
        Ok(())
    }

    #[test]
    fn a_specification_the_invoice_will_not_name_is_told() {
        let en16931 = Profile::En16931.specification_identifier();
        let xrechnung = Profile::XRechnung.specification_identifier();
        let older = "urn:cen.eu:en16931:2017#compliant#urn:xoev-de:kosit:standard:xrechnung_2.3";
        let extended = "urn:cen.eu:en16931:2017#conformant#urn:factur-x.eu:1p0:extended";
        for (named, profile, told) in [
            (Some(en16931), Profile::En16931, None),
            (Some(xrechnung), Profile::XRechnung, None),
            (Some(older), Profile::XRechnung, Some(older)),
            (Some(extended), Profile::En16931, Some(extended)),
            (Some(en16931), Profile::XRechnung, Some(en16931)),
            (None, Profile::En16931, None),
        ] {
            let source = InvoiceSource::new(Vec::new(), None, named.map(str::to_owned), Vec::new());
            assert_eq!(source.specification_replaced(profile), told, "{named:?}");
        }
    }
}
