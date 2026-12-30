// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a draft was made from, kept whole with it, so that it is saved with
//! the draft and shown beside it: the printed pages of a PDF, or an e-invoice.

use std::sync::Arc;

use doc2einvoice_model::DraftSource;
use doc2einvoice_syntax::Untaken;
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
}

impl InvoiceSource {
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
    use doc2einvoice_validation::Profile;

    use super::InvoiceSource;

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
            let source = InvoiceSource {
                xml: Vec::new(),
                pdf: None,
                specification: named.map(str::to_owned),
                untaken: Vec::new(),
            };
            assert_eq!(source.specification_replaced(profile), told, "{named:?}");
        }
    }
}
