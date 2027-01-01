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

/// Whether the content of an attached file can be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileContent {
    /// It can.
    Readable,
    /// There is none.
    Empty,
    /// It is no Base64.
    Damaged,
}

/// A file attached to an e-invoice, as that describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachedFile {
    /// Where it stands, as the findings of a check name a place.
    pub place: String,
    /// The place of the supporting document (BG-24) it is attached to; none for
    /// one attached elsewhere, as to a line, a contract or the object invoiced,
    /// for which the standard has no term.
    pub document: Option<String>,
    /// Whether the e-invoice says anything else of that document that a draft
    /// holds: its reference, a description, or where it can be found. Without, a
    /// draft has no such document.
    pub described: bool,
    /// Its name; none where it has none, or one of nothing but white space, of
    /// whatever kind: none can be written so.
    pub name: Option<String>,
    /// Its kind, a MIME type such as `application/pdf`; none as above.
    pub kind: Option<String>,
    /// Whether its content can be read.
    pub content: FileContent,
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

    /// Whether a place is that of the kind of the file.
    #[must_use]
    pub fn states_kind_at(&self, place: &str) -> bool {
        place
            .strip_prefix(self.place.as_str())
            .and_then(|attribute| attribute.strip_prefix("/@"))
            == Some(MIME_CODE)
    }
}

/// The files attached to an e-invoice, in the order of the document. An element
/// for a file that holds nothing and says neither a name nor a kind is none;
/// neither has a document any that is not well-formed, or no invoice.
#[must_use]
pub fn attached_files(xml: &str) -> Vec<AttachedFile> {
    let mut files = Vec::new();
    each_file(xml, |xot, document, node, place| {
        // The writer takes a text for blank by the white space of Unicode.
        let said = |name: &str| attribute(xot, node, name).filter(|value| !value.trim().is_empty());
        let (at, described) = match supporting_document(xot, document, node, place) {
            Some((at, reference)) => (Some(at), is_described(xot, document, reference)),
            None => (None, false),
        };
        files.push(AttachedFile {
            place: place.to_owned(),
            document: at,
            described,
            name: said(FILENAME),
            kind: said(MIME_CODE),
            content: match content(xot, node) {
                None => FileContent::Damaged,
                Some(content) if content.is_empty() => FileContent::Empty,
                Some(_) => FileContent::Readable,
            },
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

/// An attribute of a file, without the white space around it; none where nothing
/// is left.
fn attribute(xot: &Xot, file: Node, name: &str) -> Option<String> {
    xot.attribute_nodes(file)
        .find(|attribute| name_of(xot, *attribute) == (name, ""))
        .and_then(|attribute| trimmed(xot, attribute))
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
        let says = || {
            trimmed(&xot, element).is_some()
                || [FILENAME, MIME_CODE]
                    .iter()
                    .any(|name| attribute(&xot, element, name).is_some())
        };
        if name_of(&xot, element).0 == named && says() {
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

/// The content of a file, none in it included; nothing where it cannot be read.
fn content(xot: &Xot, node: Node) -> Option<Vec<u8>> {
    format::attached(&value_of(xot, node).unwrap_or_default())
}

/// Whether anything a draft holds is said of a supporting document, given by its
/// element: its reference (BT-122), its description (BT-123) or its location
/// (BT-124).
fn is_described(xot: &Xot, document: InvoiceDocument, reference: Node) -> bool {
    let (own, location): (&[&str], &str) = match document {
        InvoiceDocument::Ubl(_) => (
            &[ubl_names::ID, ubl_names::DOCUMENT_DESCRIPTION],
            ubl_names::URI,
        ),
        InvoiceDocument::Cii => (
            &[cii_names::ISSUER_ASSIGNED_ID, cii_names::NAME],
            cii_names::URI_ID,
        ),
    };
    let named = |node: Node, name: &str| {
        xot.is_element(node) && name_of(xot, node).0 == local(name) && trimmed(xot, node).is_some()
    };
    xot.children(reference)
        .any(|child| own.iter().any(|name| named(child, name)))
        || xot.descendants(reference).any(|node| named(node, location))
}

/// The place of the supporting document a file is attached to, and its element.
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
) -> Option<(String, Node)> {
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
    let at = steps.filter(|_| supports)?;
    Some((at.to_owned(), reference))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use doc2einvoice_model::{Origin, bg};

    use super::{AttachedFile, FileContent, attached_files, contents_of_files};
    use crate::read::read;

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
                described: true,
                name: Some("a.csv".to_owned()),
                kind: Some("text/csv".to_owned()),
                content: FileContent::Readable,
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
                .map(|file| (file.called().to_owned(), file.content))
        };
        let told = |name: &str, content: FileContent| Some((name.to_owned(), content));
        let (fine, empty) = (FileContent::Readable, FileContent::Empty);
        assert_eq!(of("filename='a.pdf'", "QQ=="), told("a.pdf", fine));
        assert_eq!(
            of("filename=' ' mimeCode='image/png'", "QQ=="),
            told("image/png", fine)
        );
        // White space XML does not know as such, which no writer takes for a name.
        assert_eq!(
            of("filename='\u{A0}' mimeCode='image/png'", "QQ=="),
            told("image/png", fine)
        );
        assert_eq!(of("", "QQ=="), told("EmbeddedDocumentBinaryObject", fine));
        for damaged in ["Q", "?", "QQ==QQ=="] {
            let damaged_file = told("a", FileContent::Damaged);
            assert_eq!(of("filename='a'", damaged), damaged_file, "{damaged}");
        }
        for nothing in ["", " \n"] {
            assert_eq!(of("filename='a'", nothing), told("a", empty));
            assert_eq!(of("filename=' '", nothing), None);
        }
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

    /// The reader of the draft and that of the files take the same elements for
    /// supporting documents.
    #[test]
    fn the_draft_has_the_documents_the_files_belong_to() {
        let compared = |xml: &str| {
            let Ok(read) = read(xml, Origin::Invoice) else {
                unreachable!("not read")
            };
            let of_draft: BTreeSet<String> = read
                .draft
                .entries
                .iter()
                .filter(|entry| {
                    let around = entry.within.first();
                    around.is_some_and(|around| around.group == bg::SUPPORTING_DOCUMENT)
                })
                .filter_map(|entry| {
                    let (document, _) = entry.stated_at.as_deref()?.rsplit_once('/')?;
                    Some(document.to_owned())
                })
                .collect();
            let of_files: BTreeSet<String> = attached_files(xml)
                .into_iter()
                .filter_map(|file| file.document)
                .collect();
            assert_eq!(of_draft, of_files, "{xml}");
            of_files.len()
        };
        let kinds = ["", "130", "50", "916", "x"];
        let references: Vec<String> = ["AdditionalDocumentReference", "ContractDocumentReference"]
            .into_iter()
            .flat_map(|name| kinds.map(|kind| (name, kind)))
            .map(|(name, kind)| {
                format!(
                    "<cac:{name}><cbc:ID>1</cbc:ID><cbc:DocumentTypeCode>{kind}</cbc:DocumentTypeCode>\
                     <cac:Attachment><cbc:EmbeddedDocumentBinaryObject>QQ==\
                     </cbc:EmbeddedDocumentBinaryObject></cac:Attachment></cac:{name}>"
                )
            })
            .collect();
        let references = references.concat();
        let in_line = format!("<cac:InvoiceLine>{references}</cac:InvoiceLine>");
        assert_eq!(
            compared(&ubl("Invoice", &format!("{references}{in_line}"))),
            4
        );
        assert_eq!(compared(&ubl("CreditNote", &references)), 3);
        let references: Vec<String> =
            ["AdditionalReferencedDocument", "ContractReferencedDocument"]
                .into_iter()
                .flat_map(|name| kinds.map(|kind| (name, kind)))
                .map(|(name, kind)| {
                    format!(
                        "<ram:{name}><ram:IssuerAssignedID>1</ram:IssuerAssignedID>\
                 <ram:TypeCode>{kind}</ram:TypeCode>\
                 <ram:AttachmentBinaryObject>QQ==</ram:AttachmentBinaryObject></ram:{name}>"
                    )
                })
                .collect();
        let references = references.concat();
        assert_eq!(compared(&cii(&references)), 1);
    }
}
