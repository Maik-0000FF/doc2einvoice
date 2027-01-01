// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The files attached to an e-invoice: what it says of each, and the content of
//! those asked for.

use std::collections::{BTreeMap, BTreeSet};

use doc2einvoice_model::WHITE_SPACE;
use xot::{Node, Xot};

use crate::cii::names as cii_names;
use crate::format;
use crate::names::{FILENAME, INVOICED_OBJECT_TYPE, MIME_CODE};
use crate::read::{InvoiceDocument, Places, local, name_of, value_of};
use crate::ubl::{UblDocument, names as ubl_names};

/// A file attached to an e-invoice, as that describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachedFile {
    /// Where it stands, as the findings of a check name a place.
    pub place: String,
    /// The place of the supporting document (BG-24) it is attached to; none for
    /// one attached elsewhere, as to a line, a contract or the object invoiced,
    /// for which the standard has no term.
    pub document: Option<String>,
    /// Its name; none where it has none, or a blank one.
    pub name: Option<String>,
    /// Its kind, a MIME type such as `application/pdf`; none as above.
    pub kind: Option<String>,
    /// Whether its content can be read: it is Base64, and not empty.
    pub readable: bool,
}

impl AttachedFile {
    /// What it is called where it is told of: its name, its kind where it has
    /// none, or else the name of its element.
    #[must_use]
    pub fn called(&self) -> &str {
        let element = || {
            let step = self.place.rsplit('/').next().unwrap_or_default();
            step.split('[').next().unwrap_or_default()
        };
        self.name
            .as_deref()
            .or(self.kind.as_deref())
            .unwrap_or_else(element)
    }
}

/// The files attached to an e-invoice, in the order of the document. An element
/// for a file with nothing in it is none; neither has a document any that is not
/// well-formed, or no invoice.
#[must_use]
pub fn attached_files(xml: &str) -> Vec<AttachedFile> {
    let mut files = Vec::new();
    each_file(xml, |xot, document, node, place| {
        let attribute = |name: &str| {
            xot.attribute_nodes(node)
                .find(|attribute| name_of(xot, *attribute) == (name, ""))
                .and_then(|attribute| trimmed(xot, attribute))
        };
        files.push(AttachedFile {
            place: place.to_owned(),
            document: supporting_document(xot, document, node, place),
            name: attribute(FILENAME),
            kind: attribute(MIME_CODE),
            readable: content(xot, node).is_some(),
        });
    });
    files
}

/// The content of the files at the places given, by these; one that cannot be
/// read is left out.
#[must_use]
pub fn contents_of_files(xml: &str, places: &BTreeSet<&str>) -> BTreeMap<String, Vec<u8>> {
    let mut contents = BTreeMap::new();
    each_file(xml, |xot, _, node, place| {
        if places.contains(place)
            && let Some(content) = content(xot, node)
        {
            contents.insert(place.to_owned(), content);
        }
    });
    contents
}

/// Goes through the files of a document, each with its element and its place.
fn each_file(xml: &str, mut file: impl FnMut(&Xot, InvoiceDocument, Node, &str)) {
    let mut xot = Xot::new();
    let top = xot.parse(xml).ok();
    let Some(root) = top.and_then(|top| xot.document_element(top).ok()) else {
        return;
    };
    let (name, namespace) = name_of(&xot, root);
    let Some(document) = InvoiceDocument::of(namespace, name) else {
        return;
    };
    let named = local(document.embedded_file());
    let mut places = Places::default();
    for element in xot.descendants(root).filter(|node| xot.is_element(*node)) {
        places.enter(&xot, element);
        if name_of(&xot, element).0 == named && trimmed(&xot, element).is_some() {
            file(&xot, document, element, &places.place(None));
        }
    }
}

/// The value of an element or attribute without the white space around it; none
/// where nothing is left.
fn trimmed(xot: &Xot, node: Node) -> Option<String> {
    let value = value_of(xot, node)?;
    let value = value.trim_matches(WHITE_SPACE);
    (!value.is_empty()).then(|| value.to_owned())
}

/// The content of a file, where it can be read.
fn content(xot: &Xot, node: Node) -> Option<Vec<u8>> {
    format::attached(&value_of(xot, node)?).filter(|content| !content.is_empty())
}

/// The place of the supporting document a file is attached to.
///
/// | The file is attached to                       | Supporting document |
/// |-----------------------------------------------|---------------------|
/// | UBL: a further document of the invoice        | that one            |
/// | the same, of the kind of an object invoiced   | none (BT-18)        |
/// | the same in a credit note, of that of a       | none (BT-11)        |
/// | project                                       |                     |
/// | CII: a further document of the invoice, of    | that one            |
/// | the kind of a supporting document             |                     |
/// | the same of any other kind, as a tender       | none (BT-17, BT-18) |
/// | a line, a contract, or anything else          | none                |
fn supporting_document(
    xot: &Xot,
    document: InvoiceDocument,
    file: Node,
    place: &str,
) -> Option<String> {
    // From the file up to the document element.
    let (way, kind): (&[&str], &str) = match document {
        InvoiceDocument::Ubl(_) => (
            &[
                ubl_names::ATTACHMENT,
                ubl_names::ADDITIONAL_DOCUMENT_REFERENCE,
            ],
            ubl_names::DOCUMENT_TYPE_CODE,
        ),
        InvoiceDocument::Cii => (
            &[cii_names::ADDITIONAL_REFERENCED_DOCUMENT],
            cii_names::TYPE_CODE,
        ),
    };
    let mut reference = file;
    for name in way {
        reference = xot.parent(reference)?;
        if name_of(xot, reference).0 != local(name) {
            return None;
        }
    }
    let around = xot.parent(reference)?;
    let kind = xot
        .children(reference)
        .find(|child| xot.is_element(*child) && name_of(xot, *child).0 == local(kind))
        .and_then(|child| trimmed(xot, child));
    let kind = kind.as_deref();
    let supports = match document {
        InvoiceDocument::Ubl(written) => {
            let of_invoice = xot.parent(around).is_some_and(|top| !xot.is_element(top));
            of_invoice
                && kind != Some(INVOICED_OBJECT_TYPE)
                && (written == UblDocument::Invoice || kind != Some(ubl_names::PROJECT_TYPE))
        }
        InvoiceDocument::Cii => {
            name_of(xot, around).0 == local(cii_names::APPLICABLE_HEADER_TRADE_AGREEMENT)
                && kind == Some(cii_names::SUPPORTING_DOCUMENT_TYPE)
        }
    };
    // One step of the place for each element of the way.
    let steps = way.iter().try_fold(place, |place, _| {
        place.rsplit_once('/').map(|(around, _)| around)
    });
    steps.filter(|_| supports).map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{AttachedFile, attached_files, contents_of_files};

    fn ubl(root: &str, content: &str) -> String {
        format!(
            "<{root} xmlns='urn:oasis:names:specification:ubl:schema:xsd:{root}-2' \
             xmlns:cac='urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2' \
             xmlns:cbc='urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2'>\
             {content}</{root}>"
        )
    }

    fn cii(content: &str) -> String {
        format!(
            "<rsm:CrossIndustryInvoice \
             xmlns:rsm='urn:un:unece:uncefact:data:standard:CrossIndustryInvoice:100' \
             xmlns:ram='urn:un:unece:uncefact:data:standard:ReusableAggregateBusinessInformationEntity:100'>\
             <rsm:SupplyChainTradeTransaction><ram:ApplicableHeaderTradeAgreement>{content}\
             </ram:ApplicableHeaderTradeAgreement></rsm:SupplyChainTradeTransaction>\
             </rsm:CrossIndustryInvoice>"
        )
    }

    /// The documents each file is attached to, by the last step of their places.
    fn documents(xml: &str) -> Vec<Option<String>> {
        attached_files(xml)
            .into_iter()
            .map(|file| {
                let document = file.document?;
                document.rsplit('/').next().map(str::to_owned)
            })
            .collect()
    }

    #[test]
    fn a_file_is_told_as_the_document_describes_it() {
        let file = "<cac:AdditionalDocumentReference><cbc:ID>1</cbc:ID></cac:AdditionalDocumentReference>\
             <cac:AdditionalDocumentReference><cbc:ID>2</cbc:ID><cac:Attachment>\
             <cbc:EmbeddedDocumentBinaryObject mimeCode=' text/csv ' filename='a.csv'>\n YW\n Jj \
             </cbc:EmbeddedDocumentBinaryObject></cac:Attachment></cac:AdditionalDocumentReference>";
        let xml = ubl("Invoice", file);
        let document = "/Invoice[1]/AdditionalDocumentReference[2]";
        let place = format!("{document}/Attachment[1]/EmbeddedDocumentBinaryObject[1]");
        let files = attached_files(&xml);
        assert_eq!(
            files,
            [AttachedFile {
                place: place.clone(),
                document: Some(document.to_owned()),
                name: Some("a.csv".to_owned()),
                kind: Some("text/csv".to_owned()),
                readable: true,
            }]
        );
        let contents = contents_of_files(&xml, &BTreeSet::from([place.as_str()]));
        assert_eq!(contents.get(&place).map(Vec::as_slice), Some(&b"abc"[..]));
        assert!(contents_of_files(&xml, &BTreeSet::new()).is_empty());
    }

    #[test]
    fn what_cannot_be_read_or_is_not_said_is_told() {
        let of = |attributes: &str, content: &str| {
            let xml = ubl(
                "Invoice",
                &format!(
                    "<cac:AdditionalDocumentReference><cac:Attachment>\
                     <cbc:EmbeddedDocumentBinaryObject {attributes}>{content}\
                     </cbc:EmbeddedDocumentBinaryObject></cac:Attachment>\
                     </cac:AdditionalDocumentReference>"
                ),
            );
            let files = attached_files(&xml);
            files
                .first()
                .map(|file| (file.called().to_owned(), file.readable))
        };
        let told = |name: &str, readable: bool| Some((name.to_owned(), readable));
        assert_eq!(of("filename='a.pdf'", "QQ=="), told("a.pdf", true));
        assert_eq!(
            of("filename=' ' mimeCode='image/png'", "QQ=="),
            told("image/png", true)
        );
        assert_eq!(of("", "QQ=="), told("EmbeddedDocumentBinaryObject", true));
        for damaged in ["Q", "?", "QQ==QQ=="] {
            assert_eq!(of("filename='a'", damaged), told("a", false), "{damaged}");
        }
        assert_eq!(of("filename='a'", " "), None);
        assert!(attached_files("<a>").is_empty());
        assert!(attached_files("<a/>").is_empty());
    }

    // The table of supporting_document, row by row.
    #[test]
    fn a_file_belongs_to_a_supporting_document_or_to_none() {
        let file = "<cac:Attachment><cbc:EmbeddedDocumentBinaryObject>QQ==\
             </cbc:EmbeddedDocumentBinaryObject></cac:Attachment>";
        let of_kind = |kind: &str| {
            format!(
                "<cac:AdditionalDocumentReference><cbc:DocumentTypeCode>{kind}\
                 </cbc:DocumentTypeCode>{file}</cac:AdditionalDocumentReference>"
            )
        };
        let content = [
            format!("<cac:AdditionalDocumentReference>{file}</cac:AdditionalDocumentReference>"),
            of_kind("130"),
            of_kind("50"),
            format!("<cac:ContractDocumentReference>{file}</cac:ContractDocumentReference>"),
            format!(
                "<cac:InvoiceLine><cac:AdditionalDocumentReference>{file}\
                 </cac:AdditionalDocumentReference></cac:InvoiceLine>"
            ),
        ]
        .concat();
        let at = |index: usize| Some(format!("AdditionalDocumentReference[{index}]"));
        let invoice = documents(&ubl("Invoice", &content));
        assert_eq!(invoice, [at(1), None, at(3), None, None]);
        let credit_note = documents(&ubl("CreditNote", &content));
        assert_eq!(credit_note, [at(1), None, None, None, None]);

        let file = "<ram:AttachmentBinaryObject>QQ==</ram:AttachmentBinaryObject>";
        let of_kind = |kind: &str| {
            format!(
                "<ram:AdditionalReferencedDocument><ram:TypeCode>{kind}</ram:TypeCode>{file}{file}\
                 </ram:AdditionalReferencedDocument>"
            )
        };
        let content = [
            of_kind("916"),
            of_kind("50"),
            format!("<ram:ContractReferencedDocument>{file}</ram:ContractReferencedDocument>"),
        ]
        .concat();
        let first = Some("AdditionalReferencedDocument[1]".to_owned());
        assert_eq!(
            documents(&cii(&content)),
            [first.clone(), first, None, None, None]
        );
    }
}
