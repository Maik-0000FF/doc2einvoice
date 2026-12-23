// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading an e-invoice into a draft: the values of a UBL invoice, a UBL
//! credit note or a Cross Industry Invoice, each at its business term.
//!
//! Where a value stands is told by the [`bindings`](crate::bindings), the same
//! table the written documents are held to. A value is taken as the document
//! writes it, without the white space around it: a sum that is wrong or a day
//! that does not exist is for the user to see, not for the reader to mend. Only
//! the form changes where the two differ for the same value: a day of a CII
//! document, `20261121`, is `2026-11-21` in a draft, and the code for the VAT
//! point is one of the list the standard names.
//!
//! Every element and attribute with a value is accounted for: it is taken into
//! the draft, or it is a word the syntax fixes and says nothing of its own
//! ([`Fixed`]), or it is named in [`ReadInvoice::untaken`]. So nothing is lost
//! without a word.

use std::collections::{HashMap, HashSet};

use chrono::NaiveDate;
use doc2einvoice_model::{
    DATE_FORMAT, Draft, Entry, Occurrence, Origin, Scheme, Term, ValueForm, bg, bt, group_number,
    repeatable_groups, term_by_id,
};
use rust_decimal::Decimal;
use thiserror::Error;
use xee_xpath::context::StaticContextBuilder;
use xee_xpath::{Documents, Item, Queries, Query};
use xot::{Node, Xot};

use crate::bindings::{Binding, PREFIXES, bindings};
use crate::cii::{self, names as cii_names};
use crate::error::Syntax;
use crate::format::{CII_DATE_FORMAT, CII_DATE_PATTERN};
use crate::names::{
    FALSE, FILENAME, INVOICED_OBJECT_TYPE, LIST_ID, LIST_VERSION_ID, MIME_CODE, SCHEME_ID, TRUE,
    VAT,
};
use crate::namespaces::{CII_INVOICE, UBL_CREDIT_NOTE, UBL_INVOICE};
use crate::ubl::{self, UblDocument, names as ubl_names};

/// The white space of XML, which around a value is none of it.
const WHITE_SPACE: [char; 4] = [' ', '\t', '\r', '\n'];

/// The namespace of the attributes that tell a program where a schema lies.
const SCHEMA_INSTANCE: &str = "http://www.w3.org/2001/XMLSchema-instance";

/// The attribute that names the currency of an amount.
const CURRENCY_ID: &str = crate::names::CURRENCY_ID;

/// The element beside a reference in CII that names its scheme, where UBL has
/// an attribute.
const CII_REFERENCE_SCHEME: &str = "ReferenceTypeCode";

/// Why a document is not read.
#[derive(Debug, Error)]
pub enum ReadError {
    /// It is no well-formed XML.
    #[error("the document is not read: {0}")]
    Malformed(String),
    /// Its document element is no invoice in UBL or CII.
    #[error("the document element `{0}` is no invoice in UBL or CII")]
    NotAnInvoice(String),
}

/// The document an invoice was read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvoiceDocument {
    /// UBL 2.1.
    Ubl(UblDocument),
    /// A Cross Industry Invoice.
    Cii,
}

impl InvoiceDocument {
    /// The syntax it is written in.
    #[must_use]
    pub const fn syntax(self) -> Syntax {
        match self {
            Self::Ubl(_) => Syntax::Ubl,
            Self::Cii => Syntax::Cii,
        }
    }

    /// The document of a document element, by its namespace and local name.
    fn of(namespace: &str, name: &str) -> Option<Self> {
        match (namespace, name) {
            (UBL_INVOICE, "Invoice") => Some(Self::Ubl(UblDocument::Invoice)),
            (UBL_CREDIT_NOTE, "CreditNote") => Some(Self::Ubl(UblDocument::CreditNote)),
            (CII_INVOICE, "CrossIndustryInvoice") => Some(Self::Cii),
            _ => None,
        }
    }

    const fn path(self, binding: &Binding) -> &'static str {
        match self {
            Self::Ubl(UblDocument::Invoice) => binding.ubl,
            Self::Ubl(UblDocument::CreditNote) => binding.ubl_credit_note,
            Self::Cii => binding.cii,
        }
    }

    /// The occurrences of a group, where the table holds more than those: UBL
    /// and CII write other references into the element of a supporting document
    /// (BG-24), told apart by a code.
    fn occurrences(self, group: u16, path: &str) -> String {
        match self {
            _ if group != bg::SUPPORTING_DOCUMENT => path.to_owned(),
            Self::Ubl(_) => {
                format!("({path})[not(cbc:DocumentTypeCode = '{INVOICED_OBJECT_TYPE}')]")
            }
            Self::Cii => format!(
                "({path})[ram:TypeCode = '{}']",
                cii_names::SUPPORTING_DOCUMENT_TYPE
            ),
        }
    }

    const fn fixed(self) -> &'static [Fixed] {
        match self {
            Self::Ubl(UblDocument::Invoice) => &UBL_FIXED,
            Self::Ubl(UblDocument::CreditNote) => &UBL_CREDIT_NOTE_FIXED,
            Self::Cii => &CII_FIXED,
        }
    }
}

/// Words a syntax fixes for the place they stand at: they tell what another
/// value is, and say nothing of the invoice themselves.
#[derive(Clone, Copy)]
struct Fixed {
    /// The end of the place, by local names; the first that fits counts.
    place: &'static str,
    /// The words; none for any.
    words: &'static [&'static str],
}

const fn fixed(place: &'static str, words: &'static [&'static str]) -> Fixed {
    Fixed { place, words }
}

const UBL_FIXED: [Fixed; 8] = [
    // The other registration of the seller (BT-32) is one of any scheme but
    // that of VAT.
    fixed(
        "AccountingSupplierParty/Party/PartyTaxScheme/TaxScheme/ID",
        &[],
    ),
    fixed("TaxScheme/ID", &[VAT]),
    // Of a price only a discount is known to the standard, no charge.
    fixed("Price/AllowanceCharge/ChargeIndicator", &[FALSE]),
    fixed("AllowanceCharge/ChargeIndicator", &[TRUE, FALSE]),
    fixed(
        "AdditionalDocumentReference/DocumentTypeCode",
        &[INVOICED_OBJECT_TYPE],
    ),
    fixed(
        "InvoiceLine/DocumentReference/DocumentTypeCode",
        &[INVOICED_OBJECT_TYPE],
    ),
    fixed(
        "CreditNoteLine/DocumentReference/DocumentTypeCode",
        &[INVOICED_OBJECT_TYPE],
    ),
    fixed(
        "PartyIdentification/ID/@schemeID",
        &[ubl_names::SEPA_SCHEME],
    ),
];

const UBL_CREDIT_NOTE_FIXED: [Fixed; 9] = {
    let [a, b, c, d, e, f, g, h] = UBL_FIXED;
    [
        // A credit note has no element for a project (BT-11).
        fixed(
            "AdditionalDocumentReference/DocumentTypeCode",
            &[INVOICED_OBJECT_TYPE, ubl_names::PROJECT_TYPE],
        ),
        a,
        b,
        c,
        d,
        e,
        f,
        g,
        h,
    ]
};

const CII_FIXED: [Fixed; 9] = [
    fixed("ApplicableTradeTax/TypeCode", &[VAT]),
    fixed("CategoryTradeTax/TypeCode", &[VAT]),
    fixed(
        "AppliedTradeAllowanceCharge/ChargeIndicator/Indicator",
        &[FALSE],
    ),
    fixed(
        "SpecifiedTradeAllowanceCharge/ChargeIndicator/Indicator",
        &[TRUE, FALSE],
    ),
    fixed(
        "AdditionalReferencedDocument/TypeCode",
        &[
            cii_names::TENDER_TYPE,
            INVOICED_OBJECT_TYPE,
            cii_names::SUPPORTING_DOCUMENT_TYPE,
        ],
    ),
    fixed("SpecifiedProcuringProject/Name", &[cii_names::PROJECT_NAME]),
    fixed(
        "SpecifiedTaxRegistration/ID/@schemeID",
        &[
            cii_names::VAT_REGISTRATION,
            cii_names::LOCAL_TAX_REGISTRATION,
            VAT,
        ],
    ),
    fixed("DateTimeString/@format", &[CII_DATE_FORMAT]),
    fixed("DateString/@format", &[CII_DATE_FORMAT]),
];

/// A value of the document that is not in the draft.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Untaken {
    /// The number of the business term it is of, where it is of one: an
    /// attached file (BT-125), which does not fit into the text of a draft.
    pub term: Option<u16>,
    /// Where it stands, by local names, as the findings of a check name a
    /// place: `/Invoice[1]/InvoiceLine[2]/Item[1]/@x`.
    pub place: String,
    /// The value, without the white space around it. Of an attached file its
    /// name, or its kind where it has none.
    pub text: String,
}

/// What was read of an e-invoice.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadInvoice {
    /// The document it was read from.
    pub document: InvoiceDocument,
    /// The specification it says it follows (BT-24). A draft does not hold
    /// it: the profile it is written for gives it.
    pub specification: Option<String>,
    /// Its values.
    pub draft: Draft,
    /// Every value that is not in the draft, in the order of the document.
    pub untaken: Vec<Untaken>,
}

/// Reads an e-invoice; each value of its draft gets the `origin` given.
///
/// | In the document                         | Read as                          |
/// |-----------------------------------------|----------------------------------|
/// | a value at the place of a term          | an entry of that term            |
/// | the same value again for a term that    | one entry                        |
/// | stands there once, as in each payment   |                                  |
/// | another value for such a term           | an entry beside the first: the   |
/// |                                         | draft shows both                 |
/// | an occurrence of a group without any    | not counted: the occurrences of  |
/// | value                                   | a draft have no gap              |
/// | a value that is not of the form of its  | the value as it is written       |
/// | term                                    |                                  |
/// | an attached file (BT-125)               | untaken, by its name             |
/// | a value at no place of the table        | untaken                          |
/// | an empty element or attribute           | nothing                          |
///
/// A document is given that passed the reading of a check, which refuses one
/// nested too deeply: how deep one may be is not looked at again.
///
/// # Errors
///
/// Refused where it is not well-formed, or no invoice in UBL or CII.
pub fn read(xml: &str, origin: Origin) -> Result<ReadInvoice, ReadError> {
    let mut documents = Documents::new();
    let malformed = |error: &dyn std::fmt::Display| ReadError::Malformed(error.to_string());
    let handle = documents
        .add_string_without_uri(xml)
        .map_err(|error| malformed(&error))?;
    let top = documents
        .document_node(handle)
        .ok_or_else(|| malformed(&"it is empty"))?;
    let root = documents
        .xot()
        .document_element(top)
        .map_err(|error| malformed(&error))?;
    let (name, namespace) = name_of(documents.xot(), root);
    let document = InvoiceDocument::of(namespace, name)
        .ok_or_else(|| ReadError::NotAnInvoice(name.to_owned()))?;

    let selected = Selected::of(&mut documents, top, document);
    let xot = documents.xot();
    let mut reader = Reader {
        xot,
        document,
        occurrences: Occurrences::of(xot, selected.groups),
        claimed: HashSet::new(),
        found: Vec::new(),
        placed: HashMap::new(),
        attached: HashMap::new(),
        specification: None,
    };
    for (term, nodes) in selected.terms {
        for node in nodes {
            reader.take(term, node);
        }
    }
    let untaken = reader.untaken(root);
    Ok(ReadInvoice {
        document,
        draft: Draft {
            entries: reader.occurrences.entries(reader.found, origin),
        },
        specification: reader.specification,
        untaken,
    })
}

/// The nodes at the places of the table.
struct Selected {
    terms: Vec<(&'static Term, Vec<Node>)>,
    /// The occurrences of each repeatable group.
    groups: Vec<(u16, Vec<Node>)>,
}

impl Selected {
    fn of(documents: &mut Documents, top: Node, document: InvoiceDocument) -> Self {
        let mut context = StaticContextBuilder::default();
        context.namespaces(PREFIXES);
        let queries = Queries::new(context);
        let item = Item::Node(top);
        // A path that cannot be evaluated on this document, as one that
        // compares a code that is no number with one, selects nothing: what
        // stands there is then named as untaken.
        let mut nodes = |path: &str| -> Vec<Node> {
            queries
                .sequence(path)
                .and_then(|query| query.execute(documents, &item))
                .map(|sequence| sequence.nodes().filter_map(Result::ok).collect())
                .unwrap_or_default()
        };
        let mut selected = Self {
            terms: Vec::new(),
            groups: Vec::new(),
        };
        for binding in bindings() {
            let path = document.path(&binding);
            if let Some(term) = term_by_id(binding.id) {
                selected.terms.push((term, nodes(path)));
            } else if let Some(group) = group_number(binding.id)
                && repeatable_groups(Some(group)).last() == Some(&group)
            {
                let occurrences = nodes(&document.occurrences(group, path));
                selected.groups.push((group, occurrences));
            }
        }
        selected
    }
}

/// A value found, with the elements of the repeatable groups it stands in,
/// outermost first.
struct Found {
    term: &'static Term,
    within: Vec<Node>,
    text: String,
    scheme: Option<Scheme>,
}

/// The elements that are occurrences of repeatable groups.
struct Occurrences {
    /// For each group, the element of the occurrence an element belongs to.
    elements: HashMap<u16, HashMap<Node, Node>>,
    /// The occurrences of all groups, in the order of the document.
    order: Vec<(u16, Node)>,
}

impl Occurrences {
    fn of(xot: &Xot, groups: Vec<(u16, Vec<Node>)>) -> Self {
        let mut elements: HashMap<u16, HashMap<Node, Node>> = HashMap::new();
        let mut order = Vec::new();
        for (group, nodes) in groups {
            let of_group = elements.entry(group).or_default();
            for node in nodes {
                of_group.insert(node, node);
                // A bank (BT-86) stands beside its account in CII, in the
                // payment means that holds the two.
                if group == bg::CREDIT_TRANSFER
                    && let Some(means) = xot.parent(node)
                {
                    of_group.insert(means, node);
                }
                order.push((group, node));
            }
        }
        Self { elements, order }
    }

    /// The occurrences a value stands in; none where one of its groups is not
    /// around it.
    fn around(&self, xot: &Xot, term: &Term, node: Node) -> Option<Vec<Node>> {
        repeatable_groups(term.group)
            .iter()
            .map(|group| {
                let elements = self.elements.get(group)?;
                xot.ancestors(node)
                    .find_map(|around| elements.get(&around).copied())
            })
            .collect()
    }

    /// The values as entries of a draft: the occurrences that hold any are
    /// counted without a gap, each within the one around it.
    fn entries(&self, found: Vec<Found>, origin: Origin) -> Vec<Entry> {
        // The occurrence around each one that is used.
        let mut around: HashMap<Node, Option<Node>> = HashMap::new();
        for value in &found {
            let mut outer = None;
            for node in &value.within {
                around.insert(*node, outer);
                outer = Some(*node);
            }
        }
        let mut counts: HashMap<(u16, Option<Node>), usize> = HashMap::new();
        let mut places: HashMap<Node, Occurrence> = HashMap::new();
        for (group, node) in &self.order {
            if let Some(outer) = around.get(node) {
                let count = counts.entry((*group, *outer)).or_default();
                places.insert(
                    *node,
                    Occurrence {
                        group: *group,
                        index: *count,
                    },
                );
                *count += 1;
            }
        }
        found
            .into_iter()
            .map(|value| {
                let within = value
                    .within
                    .iter()
                    .filter_map(|node| places.get(node).copied())
                    .collect();
                let entry =
                    Entry::new(value.term.number, value.text, origin).in_occurrences(within);
                match value.scheme {
                    Some(scheme) => entry.formed_after(scheme),
                    None => entry,
                }
            })
            .collect()
    }
}

struct Reader<'a> {
    xot: &'a Xot,
    document: InvoiceDocument,
    occurrences: Occurrences,
    /// The elements and attributes whose value was taken, or told something of
    /// one that was.
    claimed: HashSet<Node>,
    found: Vec<Found>,
    /// Which of those stand at a place: a term in its innermost occurrence.
    placed: HashMap<(u16, Option<Node>), Vec<usize>>,
    /// The attached files (BT-125), each by what names it.
    attached: HashMap<Node, String>,
    specification: Option<String>,
}

impl Reader<'_> {
    /// Takes the value of a term from an element or attribute, if it has one.
    fn take(&mut self, term: &'static Term, node: Node) {
        let Some(written) = value_of(self.xot, node) else {
            return;
        };
        match term.form {
            ValueForm::GivenByProfile => {
                let same = |before: &String| *before == written;
                if self.specification.as_ref().is_none_or(same) {
                    self.specification = Some(written);
                    self.claimed.insert(node);
                }
                return;
            }
            // Named by its file wherever it stands: its content is not for a
            // list.
            ValueForm::NotSupported => {
                self.attach(node);
                return;
            }
            _ => {}
        }
        let Some(within) = self.occurrences.around(self.xot, term, node) else {
            return;
        };
        let Some(text) = self.text(term, written) else {
            return;
        };
        let scheme = self.scheme(term, node);
        self.claimed.insert(node);
        let here = self
            .placed
            .entry((term.number, within.last().copied()))
            .or_default();
        let known = here.iter().any(|at| {
            let before = &self.found[*at];
            before.scheme == scheme && same_value(term.form, &before.text, &text)
        });
        if !known {
            here.push(self.found.len());
            self.found.push(Found {
                term,
                within,
                text,
                scheme,
            });
        }
    }

    /// Notes an attached file by its name, or its kind where it has none.
    fn attach(&mut self, node: Node) {
        let [kind, name] = [MIME_CODE, FILENAME].map(|name| self.attribute(node, name));
        for (attribute, _) in [&kind, &name].into_iter().flatten() {
            self.claimed.insert(*attribute);
        }
        let named = name.or(kind).map(|(_, value)| value).unwrap_or_default();
        self.attached.insert(node, named);
    }

    /// The text of a term in the form of a draft; none where what is written
    /// is of another term alone.
    ///
    /// | Term, document         | Written           | Text                      |
    /// |------------------------|-------------------|---------------------------|
    /// | BT-21, UBL             | `#AAI#Text`       | `AAI`                     |
    /// | BT-22, UBL             | `#AAI#Text`       | `Text`                    |
    /// | BT-21, UBL             | `#1 of 2`         | none: a text              |
    /// | BT-22, UBL             | `#1 of 2`         | `#1 of 2`                 |
    /// | BT-8, CII              | `29`              | `35`                      |
    /// | a day, CII             | `20261121`        | `2026-11-21`              |
    /// | a day, CII             | `20261399`        | `20261399`: no such day   |
    /// | any other              | any               | as written                |
    fn text(&self, term: &Term, written: String) -> Option<String> {
        match self.document {
            InvoiceDocument::Ubl(_) => match (term.number, ubl::subject_and_text(&written)) {
                (bt::INVOICE_NOTE_SUBJECT_CODE, subject) => {
                    subject.map(|(subject, _)| subject.to_owned())
                }
                (bt::INVOICE_NOTE, Some((_, text))) => {
                    let text = text.trim_matches(WHITE_SPACE);
                    (!text.is_empty()).then(|| text.to_owned())
                }
                _ => Some(written),
            },
            InvoiceDocument::Cii if term.form == ValueForm::Date => Some(day(&written)),
            InvoiceDocument::Cii if term.number == bt::VALUE_ADDED_TAX_POINT_DATE_CODE => {
                Some(cii::standard_vat_point_code(&written).to_owned())
            }
            InvoiceDocument::Cii => Some(written),
        }
    }

    /// The scheme beside the value of a term that takes one, which is claimed
    /// with it.
    fn scheme(&mut self, term: &Term, node: Node) -> Option<Scheme> {
        let (scheme, version) = match term.form {
            ValueForm::OptionalScheme | ValueForm::RequiredScheme => (
                self.attribute(node, SCHEME_ID)
                    .or_else(|| self.reference_scheme(node)),
                None,
            ),
            ValueForm::Classification => (
                self.attribute(node, LIST_ID),
                self.attribute(node, LIST_VERSION_ID),
            ),
            _ => return None,
        };
        // A version alone is none of a scheme, and stays untaken.
        let (attribute, identifier) = scheme?;
        self.claimed.insert(attribute);
        let version = version.map(|(attribute, version)| {
            self.claimed.insert(attribute);
            version
        });
        Some(Scheme {
            identifier,
            version,
        })
    }

    /// The scheme CII writes beside a reference (BT-18, BT-128).
    fn reference_scheme(&self, node: Node) -> Option<(Node, String)> {
        if self.document != InvoiceDocument::Cii {
            return None;
        }
        let around = self.xot.parent(node)?;
        let element = self.xot.children(around).find(|child| {
            self.xot.is_element(*child) && name_of(self.xot, *child).0 == CII_REFERENCE_SCHEME
        })?;
        Some((element, value_of(self.xot, element)?))
    }

    fn attribute(&self, element: Node, name: &str) -> Option<(Node, String)> {
        let attribute = self
            .xot
            .attribute_nodes(element)
            .find(|attribute| name_of(self.xot, *attribute) == (name, ""))?;
        Some((attribute, value_of(self.xot, attribute)?))
    }

    /// Every value that is neither in the draft nor fixed by the syntax.
    fn untaken(&self, root: Node) -> Vec<Untaken> {
        let currencies: Vec<&str> = self
            .found
            .iter()
            .filter(|value| {
                [bt::INVOICE_CURRENCY_CODE, bt::VAT_ACCOUNTING_CURRENCY_CODE]
                    .contains(&value.term.number)
            })
            .map(|value| value.text.as_str())
            .collect();
        let mut untaken = Vec::new();
        let mut places = Places::default();
        for element in self.xot.descendants(root) {
            if !self.xot.is_element(element) {
                continue;
            }
            places.enter(self.xot, element);
            for node in self.xot.attribute_nodes(element).chain([element]) {
                if self.claimed.contains(&node) {
                    continue;
                }
                let Some(value) = value_of(self.xot, node) else {
                    continue;
                };
                let (name, namespace) = name_of(self.xot, node);
                let is_attribute = node != element;
                if is_attribute
                    && (namespace == SCHEMA_INSTANCE
                        || (name == CURRENCY_ID && currencies.contains(&value.as_str())))
                {
                    continue;
                }
                let place = if is_attribute {
                    format!("{}/@{name}", places.path())
                } else {
                    places.path().to_owned()
                };
                if self.is_fixed(&places.names(is_attribute.then_some(name)), &value) {
                    continue;
                }
                let attached = self.attached.get(&node);
                untaken.push(Untaken {
                    term: attached.map(|_| bt::ATTACHED_DOCUMENT),
                    place,
                    text: attached.cloned().unwrap_or(value),
                });
            }
        }
        untaken
    }

    /// Whether a value is a word the syntax fixes for its place, given by the
    /// local names on the way to it.
    fn is_fixed(&self, names: &str, value: &str) -> bool {
        self.document
            .fixed()
            .iter()
            .find(|fixed| {
                names
                    .strip_suffix(fixed.place)
                    .is_some_and(|before| before.ends_with('/'))
            })
            .is_some_and(|fixed| fixed.words.is_empty() || fixed.words.contains(&value))
    }
}

/// The way to the element reached while a document is gone through in its
/// order.
#[derive(Default)]
struct Places {
    /// The elements on the way: each with the length of the path and of the
    /// names up to it, and how many children of each name it has had.
    way: Vec<Step>,
    path: String,
    names: String,
}

struct Step {
    element: Node,
    path: usize,
    names: usize,
    counted: HashMap<xot::NameId, usize>,
}

impl Places {
    /// Goes on to the next element of the document.
    fn enter(&mut self, xot: &Xot, element: Node) {
        let parent = xot.parent(element);
        while self
            .way
            .last()
            .is_some_and(|step| Some(step.element) != parent)
        {
            self.way.pop();
        }
        let (path, names) = self
            .way
            .last()
            .map_or((0, 0), |step| (step.path, step.names));
        self.path.truncate(path);
        self.names.truncate(names);
        let position = match (self.way.last_mut(), xot.node_name(element)) {
            (Some(step), Some(name)) => {
                let count = step.counted.entry(name).or_default();
                *count += 1;
                *count
            }
            _ => 1,
        };
        let name = name_of(xot, element).0;
        self.path
            .extend(["/", name, "[", &position.to_string(), "]"]);
        self.names.extend(["/", name]);
        self.way.push(Step {
            element,
            path: self.path.len(),
            names: self.names.len(),
            counted: HashMap::new(),
        });
    }

    fn path(&self) -> &str {
        &self.path
    }

    fn names(&self, attribute: Option<&str>) -> String {
        attribute.map_or_else(
            || self.names.clone(),
            |attribute| format!("{}/@{attribute}", self.names),
        )
    }
}

/// The local name of an element or attribute, and its namespace.
fn name_of(xot: &Xot, node: Node) -> (&str, &str) {
    xot.node_name(node)
        .map_or(("", ""), |name| xot.name_ns_str(name))
}

/// The value of an attribute, or the text directly in an element, without the
/// white space around it; none where nothing is left.
fn value_of(xot: &Xot, node: Node) -> Option<String> {
    let written = match xot.attribute_node(node) {
        Some(attribute) => attribute.value().to_owned(),
        None => xot
            .children(node)
            .filter_map(|child| xot.text_str(child))
            .collect(),
    };
    let value = written.trim_matches(WHITE_SPACE);
    (!value.is_empty()).then(|| value.to_owned())
}

/// A day of a CII document as a draft writes it; what is no day stays as it is.
fn day(written: &str) -> String {
    NaiveDate::parse_from_str(written, CII_DATE_PATTERN)
        .ok()
        .filter(|day| day.format(CII_DATE_PATTERN).to_string() == written)
        .map_or_else(
            || written.to_owned(),
            |day| day.format(DATE_FORMAT).to_string(),
        )
}

/// Whether two texts of a term are the same value: a number is, however many
/// zeros it is written with.
fn same_value(form: ValueForm, one: &str, other: &str) -> bool {
    let number = |text: &str| Decimal::from_str_exact(text).ok();
    one == other
        || matches!(
            form,
            ValueForm::Amount
                | ValueForm::Percentage
                | ValueForm::Quantity
                | ValueForm::Price
                | ValueForm::BaseQuantity
        ) && number(one).is_some_and(|value| number(other) == Some(value))
}

#[cfg(test)]
mod tests {
    use doc2einvoice_model::ValueForm;

    use super::{day, same_value};

    #[test]
    fn a_day_of_cii_is_written_as_in_a_draft() {
        for (written, expected) in [
            ("20261121", "2026-11-21"),
            ("20261399", "20261399"),
            ("2026-11-21", "2026-11-21"),
            ("261121", "261121"),
            ("+20261121", "+20261121"),
        ] {
            assert_eq!(day(written), expected);
        }
    }

    #[test]
    fn a_number_is_the_same_with_more_zeros() {
        assert!(same_value(ValueForm::BaseQuantity, "1", "1.0000"));
        assert!(!same_value(ValueForm::BaseQuantity, "1", "1.5"));
        assert!(!same_value(ValueForm::Identifier, "1", "1.0"));
        assert!(!same_value(ValueForm::Amount, "x", "y"));
    }
}
