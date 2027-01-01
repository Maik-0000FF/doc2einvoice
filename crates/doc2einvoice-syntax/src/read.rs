// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading an e-invoice into a draft: the values of a UBL invoice, a UBL
//! credit note or a Cross Industry Invoice, each at its business term.
//!
//! Where a value stands is told by the [`bindings`](crate::bindings), the same
//! table the written documents are held to. A value is taken as the document
//! writes it, without the white space around it but for one line break of the
//! payment terms ([`shared::asks_for_break`]): a sum that is wrong or a day
//! that does not exist is for the user to see, not for the reader to mend. Only
//! the form changes where a draft writes the same value otherwise ([`day`],
//! [`number`], and the code for the VAT point of CII).
//!
//! Every element and attribute with a value is accounted for: it is taken into
//! the draft, or it is named in [`ReadInvoice::untaken`], but for what says
//! nothing of its own:
//!
//! - a word the syntax fixes beside a value that is taken ([`Fixed`]),
//! - the currency of an amount where it is the one the term is in,
//! - where the schema of the document lies (`xsi:schemaLocation`).
//!
//! So nothing is lost without a word.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use chrono::NaiveDate;
use doc2einvoice_model::{
    DATE_FORMAT, Draft, Entry, Occurrence, Origin, Scheme, Term, ValueForm, WHITE_SPACE, bg, bt,
    group_number, repeatable_groups, term_by_id,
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
    CURRENCY_ID, FALSE, FILENAME, INVOICED_OBJECT_TYPE, LIST_ID, LIST_VERSION_ID, MIME_CODE,
    SCHEME_ID, TRUE, UNIT_CODE, VAT,
};
use crate::namespaces::{CII_INVOICE, UBL_CREDIT_NOTE, UBL_INVOICE};
use crate::shared;
use crate::ubl::{self, UblDocument, names as ubl_names};

/// The namespace of the attributes that tell a program where a schema lies.
const SCHEMA_INSTANCE: &str = "http://www.w3.org/2001/XMLSchema-instance";

/// The other words of XML for a truth value.
pub(crate) const TRUE_AS_NUMBER: &str = "1";
const FALSE_AS_NUMBER: &str = "0";

/// The ends of the names of the elements in CII that state a tax.
const CII_TAX: &str = "TradeTax";

/// What parts the prefix of a name from the local name.
const PREFIX_END: char = ':';

/// The local name of one written with its prefix, as the writers have them.
pub(crate) fn local(name: &str) -> &str {
    name.rsplit(PREFIX_END).next().unwrap_or(name)
}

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
    pub(crate) fn of(namespace: &str, name: &str) -> Option<Self> {
        [
            (
                UBL_INVOICE,
                ubl_names::INVOICE,
                Self::Ubl(UblDocument::Invoice),
            ),
            (
                UBL_CREDIT_NOTE,
                ubl_names::CREDIT_NOTE,
                Self::Ubl(UblDocument::CreditNote),
            ),
            (CII_INVOICE, cii_names::CROSS_INDUSTRY_INVOICE, Self::Cii),
        ]
        .into_iter()
        .find(|(of, written, _)| *of == namespace && local(written) == name)
        .map(|(_, _, document)| document)
    }

    const fn path(self, binding: &Binding) -> &'static str {
        match self {
            Self::Ubl(UblDocument::Invoice) => binding.ubl,
            Self::Ubl(UblDocument::CreditNote) => binding.ubl_credit_note,
            Self::Cii => binding.cii,
        }
    }

    /// The occurrences of a group, where the table holds more than those.
    ///
    /// | Group                      | Not one                               |
    /// |----------------------------|---------------------------------------|
    /// | a supporting document      | another reference in the same         |
    /// | (BG-24)                    | element, told apart by a code         |
    /// | the VAT breakdown (BG-23)  | a row of the total in the accounting  |
    /// | of UBL                     | currency, which the standard states   |
    /// |                            | without a breakdown                   |
    fn occurrences(self, group: u16, path: &str) -> String {
        match (group, self) {
            (bg::SUPPORTING_DOCUMENT, Self::Ubl(_)) => {
                format!("({path})[not(cbc:DocumentTypeCode = '{INVOICED_OBJECT_TYPE}')]")
            }
            (bg::SUPPORTING_DOCUMENT, Self::Cii) => format!(
                "({path})[ram:TypeCode = '{}']",
                cii_names::SUPPORTING_DOCUMENT_TYPE
            ),
            (bg::VAT_BREAKDOWN, Self::Ubl(_)) => format!(
                "({path})[not(../cbc:TaxAmount/@{CURRENCY_ID} = /*/cbc:TaxCurrencyCode) \
                 or ../cbc:TaxAmount/@{CURRENCY_ID} = /*/cbc:DocumentCurrencyCode]"
            ),
            _ => path.to_owned(),
        }
    }

    /// The element that holds a file packed into a text, wherever it stands.
    pub(crate) const fn embedded_file(self) -> &'static str {
        match self {
            Self::Ubl(_) => ubl_names::EMBEDDED_DOCUMENT_BINARY_OBJECT,
            Self::Cii => cii_names::ATTACHMENT_BINARY_OBJECT,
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
/// value is, and say nothing of the invoice themselves. Where that value is not
/// taken, the word is named with it: an amount alone does not say whether it is
/// an allowance or a charge.
#[derive(Clone, Copy)]
struct Fixed {
    /// The end of the place, by local names; the first that fits counts.
    place: &'static str,
    /// How many steps up from there the element stands that holds the value
    /// they tell of.
    up: usize,
    /// The words.
    words: &'static [&'static str],
}

const fn fixed(place: &'static str, up: usize, words: &'static [&'static str]) -> Fixed {
    Fixed { place, up, words }
}

const UBL_FIXED: [Fixed; 8] = [
    // The other registration of the seller (BT-32): written by this word, and
    // by another one a value of its own.
    fixed(
        "AccountingSupplierParty/Party/PartyTaxScheme/TaxScheme/ID",
        2,
        &[VAT, ubl_names::LOCAL_TAX_SCHEME],
    ),
    fixed("TaxScheme/ID", 2, &[VAT]),
    // Of a price only a discount is known to the standard, no charge.
    fixed("Price/AllowanceCharge/ChargeIndicator", 1, &[FALSE]),
    fixed("AllowanceCharge/ChargeIndicator", 1, &[TRUE, FALSE]),
    fixed(
        "AdditionalDocumentReference/DocumentTypeCode",
        1,
        &[INVOICED_OBJECT_TYPE],
    ),
    fixed(
        "InvoiceLine/DocumentReference/DocumentTypeCode",
        1,
        &[INVOICED_OBJECT_TYPE],
    ),
    fixed(
        "CreditNoteLine/DocumentReference/DocumentTypeCode",
        1,
        &[INVOICED_OBJECT_TYPE],
    ),
    fixed(
        "PartyIdentification/ID/@schemeID",
        1,
        &[ubl_names::SEPA_SCHEME],
    ),
];

const UBL_CREDIT_NOTE_FIXED: [Fixed; 9] = {
    let [a, b, c, d, e, f, g, h] = UBL_FIXED;
    [
        // A credit note has no element for a project (BT-11).
        fixed(
            "AdditionalDocumentReference/DocumentTypeCode",
            1,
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
    fixed("ApplicableTradeTax/TypeCode", 1, &[VAT]),
    fixed("CategoryTradeTax/TypeCode", 1, &[VAT]),
    fixed(
        "AppliedTradeAllowanceCharge/ChargeIndicator/Indicator",
        2,
        &[FALSE],
    ),
    fixed(
        "SpecifiedTradeAllowanceCharge/ChargeIndicator/Indicator",
        2,
        &[TRUE, FALSE],
    ),
    fixed(
        "AdditionalReferencedDocument/TypeCode",
        1,
        &[
            cii_names::TENDER_TYPE,
            INVOICED_OBJECT_TYPE,
            cii_names::SUPPORTING_DOCUMENT_TYPE,
        ],
    ),
    fixed(
        "SpecifiedProcuringProject/Name",
        1,
        &[cii_names::PROJECT_NAME],
    ),
    fixed(
        "SpecifiedTaxRegistration/ID/@schemeID",
        1,
        &[
            cii_names::VAT_REGISTRATION,
            cii_names::LOCAL_TAX_REGISTRATION,
            VAT,
        ],
    ),
    fixed("DateTimeString/@format", 1, &[CII_DATE_FORMAT]),
    fixed("DateString/@format", 1, &[CII_DATE_FORMAT]),
];

/// The words of a document as it writes them, where they are read as another.
type Rewritten = HashMap<Node, String>;

/// Brings the document into the form the table compares it in, and gives back
/// each word that was written otherwise.
///
/// | Written                                  | Read as                         |
/// |------------------------------------------|---------------------------------|
/// | white space around a value or an         | none                            |
/// | attribute                                |                                 |
/// | a line break behind a last line as       | the line break                  |
/// | `#SKONTO#TAGE=14#PROZENT=2.00#` in the   |                                 |
/// | payment terms (BT-20)                    |                                 |
/// | `sepa` as the scheme of an identifier of | `SEPA`: the rules tell the two  |
/// | the seller or the payee in UBL           | apart in some places and not in |
/// |                                          | others, and no other scheme has |
/// |                                          | that name                       |
/// | `vat`, `Vat` as the scheme or type of a  | `VAT`: the rules do not tell    |
/// | tax                                      | them apart                      |
/// | `1`, `0` as a charge indicator           | `true`, `false`: the same value |
fn made_comparable(xot: &mut Xot, root: Node) -> Rewritten {
    let mut rewritten = Rewritten::new();
    let elements: Vec<Node> = xot
        .descendants(root)
        .filter(|node| xot.is_element(*node))
        .collect();
    for element in elements {
        let attributes: Vec<Node> = xot.attribute_nodes(element).collect();
        for node in attributes {
            if let Some(attribute) = xot.attribute_node_mut(node) {
                let value = attribute.value().trim_matches(WHITE_SPACE).to_owned();
                attribute.set_value(value);
            }
            let Some(written) = value_of(xot, node) else {
                continue;
            };
            if name_of(xot, node).0 == SCHEME_ID
                && may_be_a_creditor(xot, element)
                && written != ubl_names::SEPA_SCHEME
                && written.eq_ignore_ascii_case(ubl_names::SEPA_SCHEME)
                && let Some(attribute) = xot.attribute_node_mut(node)
            {
                attribute.set_value(ubl_names::SEPA_SCHEME);
                rewritten.insert(node, written);
            }
        }
        let texts: Vec<Node> = xot
            .children(element)
            .filter(|child| xot.text_str(*child).is_some())
            .collect();
        let Some((first, others)) = texts.split_first() else {
            continue;
        };
        let written: String = texts
            .iter()
            .filter_map(|text| xot.text_str(*text))
            .collect();
        let value = written.trim_matches(WHITE_SPACE);
        let read = read_as(xot, element, value);
        if let Some(read) = read {
            rewritten.insert(element, value.to_owned());
            set_text(xot, *first, read);
        } else if is_payment_terms(xot, element)
            && shared::asks_for_break(value)
            && shared::ends_with_break(&written)
        {
            set_text(xot, *first, &format!("{value}{}", shared::TERMS_BREAK));
        } else {
            set_text(xot, *first, value);
        }
        for other in others {
            set_text(xot, *other, "");
        }
    }
    rewritten
}

/// The local name of the element around one.
fn name_around(xot: &Xot, element: Node) -> &str {
    xot.parent(element)
        .map_or("", |around| name_of(xot, around).0)
}

/// Whether an element of UBL is an identifier of the seller or of the payee: of
/// one of the two is the identifier of a creditor (BT-90).
fn may_be_a_creditor(xot: &Xot, element: Node) -> bool {
    let mut around = xot
        .ancestors(element)
        .skip(1)
        .map(|around| name_of(xot, around).0);
    around.next() == Some(local(ubl_names::PARTY_IDENTIFICATION))
        && around.take(2).any(|name| {
            [ubl_names::ACCOUNTING_SUPPLIER_PARTY, ubl_names::PAYEE_PARTY]
                .map(local)
                .contains(&name)
        })
}

/// Whether an element holds the terms of the payment (BT-20). The one around it
/// holds other values too in CII, as the reference of a mandate (BT-89).
fn is_payment_terms(xot: &Xot, element: Node) -> bool {
    [
        (ubl_names::PAYMENT_TERMS, ubl_names::NOTE),
        (
            cii_names::SPECIFIED_TRADE_PAYMENT_TERMS,
            cii_names::DESCRIPTION,
        ),
    ]
    .map(|(around, name)| (local(around), local(name)))
    .contains(&(name_around(xot, element), name_of(xot, element).0))
}

fn set_text(xot: &mut Xot, node: Node, text: &str) {
    if let Some(node) = xot.text_mut(node) {
        node.set(text);
    }
}

/// The word one is read as, where it is another; see `made_comparable`.
fn read_as(xot: &Xot, element: Node, written: &str) -> Option<&'static str> {
    let name = name_of(xot, element).0;
    let around = name_around(xot, element);
    let charge = local(ubl_names::CHARGE_INDICATOR);
    let of_tax = (name == local(ubl_names::ID) && around == local(ubl_names::TAX_SCHEME))
        || (name == local(cii_names::TYPE_CODE) && around.ends_with(CII_TAX));
    let of_charge = name == charge || around == charge;
    let read = if of_tax && written.eq_ignore_ascii_case(VAT) {
        VAT
    } else if of_charge && written == TRUE_AS_NUMBER {
        TRUE
    } else if of_charge && written == FALSE_AS_NUMBER {
        FALSE
    } else {
        return None;
    };
    (read != written).then_some(read)
}

/// A value of the document that is not in the draft.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Untaken {
    /// The number of the business term it is of, where it is of one: an
    /// attached file (BT-125), which does not fit into the text of a draft. A
    /// file attached to a line, for which the standard has no term, counts as
    /// one as well.
    pub term: Option<u16>,
    /// Where it stands, by local names, as the findings of a check name a
    /// place: `/Invoice[1]/InvoiceLine[2]/Item[1]/@x`.
    pub place: String,
    /// The value, without the white space around it. Of an attached file its
    /// name, its kind where it has none, or else the name of its element.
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

/// Reads an e-invoice; each value of its draft gets the `origin` given, and
/// the place the document states it at: of one stated more than once the first,
/// but of the quantity of a price that at the net price. A place is named by local
/// names, so that it does not tell two elements of one name apart that stand
/// beside each other in different namespaces. The schemas allow that within the
/// extensions of UBL alone, where no value of a draft stands.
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
/// | an amount in another currency than the  | the amount, its currency untaken |
/// | term is in                              |                                  |
/// | an attached file (BT-125)               | untaken, by its name             |
/// | a gross price (BT-148) of CII that is   | untaken, with its discount and   |
/// | for another quantity than the net price | its quantity: a draft holds one  |
/// | (BT-149)                                | quantity, that of the net price, |
/// |                                         | which makes the amount of a line |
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

    let rewritten = made_comparable(documents.xot_mut(), root);
    let set_apart = prices_for_another_quantity(documents.xot(), root);
    let selected = Selected::of(&mut documents, top, document);
    let xot = documents.xot();
    let mut reader = Reader {
        xot,
        document,
        occurrences: Occurrences::of(xot, selected.groups),
        rewritten,
        claimed: HashSet::new(),
        holding: HashSet::new(),
        found: Vec::new(),
        placed: HashMap::new(),
        attached: HashMap::new(),
        specification: None,
    };
    for (term, nodes) in selected.terms {
        for node in nodes {
            let within_one = |around| set_apart.contains(&around);
            if !reader.xot.ancestors(node).any(within_one) {
                reader.take(term, node);
            }
        }
    }
    reader.attach_others(root);
    let (stated, untaken) = reader.accounted_for(root);
    Ok(ReadInvoice {
        document,
        draft: Draft {
            entries: reader.occurrences.entries(reader.found, &stated, origin),
        },
        specification: reader.specification,
        untaken,
    })
}

/// The gross prices of CII that are stated for another quantity than the net
/// price beside them, or for as many of another unit.
///
/// | Quantity of the gross price | Of the net price | Set apart |
/// |-----------------------------|------------------|-----------|
/// | `1`                         | `1`, `1.00`      | no        |
/// | `1.1`                       | `1`              | yes       |
/// | `1` of `DZN`                | `1` of `C62`     | yes       |
/// | `1` of `DZN`                | `1` of no unit   | no        |
/// | none, or one alone          | any, or none     | no        |
fn prices_for_another_quantity(xot: &Xot, root: Node) -> HashSet<Node> {
    let child = |element: Node, name: &str| {
        xot.children(element)
            .find(|child| xot.is_element(*child) && name_of(xot, *child).0 == local(name))
    };
    let quantity = |price: Node| {
        let quantity = child(price, cii_names::BASIS_QUANTITY)?;
        let unit = xot
            .attribute_nodes(quantity)
            .find(|attribute| name_of(xot, *attribute).0 == UNIT_CODE)
            .and_then(|attribute| value_of(xot, attribute));
        Some((number(&value_of(xot, quantity)?), unit))
    };
    xot.descendants(root)
        .filter(|element| {
            xot.is_element(*element)
                && name_of(xot, *element).0 == local(cii_names::SPECIFIED_LINE_TRADE_AGREEMENT)
        })
        .filter_map(|agreement| {
            let gross = child(agreement, cii_names::GROSS_PRICE_PRODUCT_TRADE_PRICE)?;
            let net = child(agreement, cii_names::NET_PRICE_PRODUCT_TRADE_PRICE)?;
            let ((of_gross, unit), (of_net, net_unit)) = (quantity(gross)?, quantity(net)?);
            let of_one_unit = unit.is_none() || net_unit.is_none() || unit == net_unit;
            let same = same_value(ValueForm::BaseQuantity, &of_gross, &of_net) && of_one_unit;
            (!same).then_some(gross)
        })
        .collect()
}

/// Whether a value is stated of the gross price of CII.
fn of_gross_price(xot: &Xot, node: Node) -> bool {
    xot.ancestors(node)
        .any(|around| name_of(xot, around).0 == local(cii_names::GROSS_PRICE_PRODUCT_TRADE_PRICE))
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
        // Every path of the table is one, which a test sees to. Should one not
        // be evaluated on a document all the same, it selects nothing, and
        // what stands there is named as untaken.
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

/// The places of the values found, by the element or attribute that holds each.
type Stated = HashMap<Node, Arc<str>>;

/// A value found, with the elements of the repeatable groups it stands in,
/// outermost first.
struct Found {
    /// The element or attribute that holds it.
    node: Node,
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
    /// counted without a gap, each within the one around it. `stated` holds the
    /// place of each in the document.
    fn entries(&self, found: Vec<Found>, stated: &Stated, origin: Origin) -> Vec<Entry> {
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
                let entry = Entry::new(value.term.number, value.text, origin)
                    .in_occurrences(within)
                    .stated_at(stated.get(&value.node).cloned());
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
    rewritten: Rewritten,
    /// The elements and attributes whose value was taken, or told something of
    /// one that was.
    claimed: HashSet<Node>,
    /// Those whose value was taken, and every element around one.
    holding: HashSet<Node>,
    found: Vec<Found>,
    /// Which of those stand at a place: a term in its innermost occurrence.
    placed: HashMap<(u16, Option<Node>), Vec<usize>>,
    /// The attached files (BT-125, and those of a line), each by what names it.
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
                    self.took(node);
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
        // One value is of one term, but for a note of UBL, which holds its
        // subject too: a total in a currency that is both that of the invoice
        // and that of the accounting is the total of the invoice.
        if self.claimed.contains(&node) && term.number != bt::INVOICE_NOTE {
            return;
        }
        let Some(text) = self.text(term, written) else {
            return;
        };
        let scheme = self.scheme(term, node);
        if let Some((attribute, currency)) = self.attribute(node, CURRENCY_ID)
            && self.currency_of(term) == Some(&currency)
        {
            self.claimed.insert(attribute);
        }
        self.took(node);
        let here = self
            .placed
            .entry((term.number, within.last().copied()))
            .or_default();
        let known = here.iter().copied().find(|at| {
            let before = &self.found[*at];
            before.scheme == scheme && same_value(term.form, &before.text, &text)
        });
        if let Some(at) = known {
            // The quantity of a price is that of the net price, which stands
            // behind the gross price.
            if of_gross_price(self.xot, self.found[at].node) && !of_gross_price(self.xot, node) {
                self.found[at].node = node;
                self.found[at].text = text;
            }
        } else {
            here.push(self.found.len());
            self.found.push(Found {
                node,
                term,
                within,
                text,
                scheme,
            });
        }
    }

    /// Notes that the value of an element or attribute was taken.
    fn took(&mut self, node: Node) {
        self.claimed.insert(node);
        self.holding.extend(self.xot.ancestors(node));
    }

    /// The currency an amount of a term is in: that of the invoice, or for the
    /// VAT total in the accounting currency (BT-111) that one.
    fn currency_of(&self, term: &Term) -> Option<&String> {
        let currency = if term.number == bt::INVOICE_TOTAL_VAT_AMOUNT_IN_ACCOUNTING_CURRENCY {
            bt::VAT_ACCOUNTING_CURRENCY_CODE
        } else {
            bt::INVOICE_CURRENCY_CODE
        };
        let at = self.placed.get(&(currency, None))?.first()?;
        self.found.get(*at).map(|found| &found.text)
    }

    /// Notes the files attached where the standard has no term for one, as at a
    /// line, and those that are named but empty, so that they are named as the
    /// others are.
    fn attach_others(&mut self, root: Node) {
        let named = self.document.embedded_file();
        let local = named.split_once(':').map(|(_, local)| local);
        let files: Vec<Node> = self
            .xot
            .descendants(root)
            .filter(|node| self.xot.is_element(*node))
            .filter(|node| local == Some(name_of(self.xot, *node).0))
            .filter(|node| !self.attached.contains_key(node) && !self.claimed.contains(node))
            .filter(|node| {
                let said = |name| self.attribute(*node, name).is_some();
                value_of(self.xot, *node).is_some() || said(FILENAME) || said(MIME_CODE)
            })
            .collect();
        for file in files {
            self.attach(file);
        }
    }

    /// Notes an attached file by its name, its kind where it has none, or else
    /// the name of its element.
    fn attach(&mut self, node: Node) {
        let named = self
            .attribute(node, FILENAME)
            .or_else(|| self.attribute(node, MIME_CODE))
            .map_or_else(
                || name_of(self.xot, node).0.to_owned(),
                |(attribute, value)| {
                    self.claimed.insert(attribute);
                    value
                },
            );
        self.attached.insert(node, named);
    }

    /// The text of a term in the form of a draft; none where what is written
    /// is of another term alone.
    ///
    /// | Term, document         | Written           | Text                      |
    /// |------------------------|-------------------|---------------------------|
    /// | BT-21, UBL             | `#AAI#Text`       | `AAI`                     |
    /// | BT-22, UBL             | `#AAI#Text`       | `Text`                    |
    /// | BT-21, UBL             | `#1 of 2, #3`     | none: a text              |
    /// | BT-22, UBL             | `#1 of 2, #3`     | `#1 of 2, #3`             |
    /// | BT-8, CII              | `29`              | `35`                      |
    /// | a day                  | see `day`         |                           |
    /// | a number               | see `number`      |                           |
    /// | any other              | any               | as written                |
    fn text(&self, term: &Term, written: String) -> Option<String> {
        if term.form == ValueForm::Date {
            return Some(day(&written, self.document.syntax()));
        }
        if is_number(term.form) {
            return Some(number(&written));
        }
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
            self.xot.is_element(*child)
                && name_of(self.xot, *child).0 == local(cii_names::REFERENCE_TYPE_CODE)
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

    /// Where each value of the draft stands, and every value that is neither in
    /// it nor fixed by the syntax.
    fn accounted_for(&self, root: Node) -> (Stated, Vec<Untaken>) {
        let found: HashSet<Node> = self.found.iter().map(|found| found.node).collect();
        let mut stated = Stated::with_capacity(found.len());
        // The currency of an amount that is not taken goes without saying where
        // it is that of the invoice.
        let currency = self
            .placed
            .get(&(bt::INVOICE_CURRENCY_CODE, None))
            .and_then(|at| at.first())
            .map(|at| self.found[*at].text.as_str());
        let mut untaken = Vec::new();
        let mut places = Places::default();
        for element in self.xot.descendants(root) {
            if !self.xot.is_element(element) {
                continue;
            }
            places.enter(self.xot, element);
            for node in self.xot.attribute_nodes(element).chain([element]) {
                let attribute = (node != element).then(|| name_of(self.xot, node).0);
                if found.contains(&node) {
                    stated.insert(node, places.place(attribute).into());
                }
                if self.claimed.contains(&node) {
                    continue;
                }
                // A file that is empty is told by its name all the same.
                let value = value_of(self.xot, node);
                let Some(value) = value.or_else(|| self.attached.get(&node).cloned()) else {
                    continue;
                };
                let (name, namespace) = name_of(self.xot, node);
                if attribute.is_some()
                    && (namespace == SCHEMA_INSTANCE
                        || (name == CURRENCY_ID && currency == Some(value.as_str())))
                {
                    continue;
                }
                if self.is_fixed(node, &places.names(attribute), &value) {
                    continue;
                }
                let attached = self.attached.get(&node);
                untaken.push(Untaken {
                    term: attached.map(|_| bt::ATTACHED_DOCUMENT),
                    place: places.place(attribute),
                    text: attached
                        .or_else(|| self.rewritten.get(&node))
                        .cloned()
                        .unwrap_or(value),
                });
            }
        }
        (stated, untaken)
    }

    /// Whether a value is a word the syntax fixes for its place, given by the
    /// local names on the way to it, beside a value that was taken.
    fn is_fixed(&self, node: Node, names: &str, value: &str) -> bool {
        self.document
            .fixed()
            .iter()
            .find(|fixed| {
                names
                    .strip_suffix(fixed.place)
                    .is_some_and(|before| before.ends_with('/'))
            })
            .is_some_and(|fixed| {
                fixed.words.contains(&value)
                    && self
                        .xot
                        .ancestors(node)
                        .nth(fixed.up)
                        .is_some_and(|holder| self.holding.contains(&holder))
            })
    }
}

/// The way to the element reached while a document is gone through in its
/// order.
#[derive(Default)]
pub(crate) struct Places {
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
    pub(crate) fn enter(&mut self, xot: &Xot, element: Node) {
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

    /// The place of the element reached, or of an attribute of it.
    pub(crate) fn place(&self, attribute: Option<&str>) -> String {
        with_attribute(&self.path, attribute)
    }

    /// The same by its names alone.
    fn names(&self, attribute: Option<&str>) -> String {
        with_attribute(&self.names, attribute)
    }
}

/// The way to an element, or on to an attribute of it.
fn with_attribute(way: &str, attribute: Option<&str>) -> String {
    attribute.map_or_else(|| way.to_owned(), |attribute| format!("{way}/@{attribute}"))
}

/// The local name of an element or attribute, and its namespace.
pub(crate) fn name_of(xot: &Xot, node: Node) -> (&str, &str) {
    xot.node_name(node)
        .map_or(("", ""), |name| xot.name_ns_str(name))
}

/// The value of an attribute, or the text directly in an element; none where
/// it is empty.
pub(crate) fn value_of(xot: &Xot, node: Node) -> Option<String> {
    let value: String = match xot.attribute_node(node) {
        Some(attribute) => attribute.value().to_owned(),
        None => xot
            .children(node)
            .filter_map(|child| xot.text_str(child))
            .collect(),
    };
    (!value.is_empty()).then_some(value)
}

/// A day as a draft writes it; what is no day stays as it is.
///
/// | Written              | Read as                                          |
/// |----------------------|--------------------------------------------------|
/// | `20261121` in CII    | `2026-11-21`                                     |
/// | `20261121` in UBL    | as it is: no day there                           |
/// | `2026-11-21Z`,       | `2026-11-21`: the standard knows a day without a |
/// | `2026-11-21+01:00`   | time zone                                        |
/// | `2026-11-21`         | as it is                                         |
/// | `20261399`           | as it is: no such day                            |
/// | `2026-11-21x`,       | as it is: no time zone                           |
/// | `2026-11-21+99:99`   |                                                  |
fn day(written: &str, syntax: Syntax) -> String {
    let in_form = |text: &str, form: &str| {
        NaiveDate::parse_from_str(text, form)
            .ok()
            .filter(|day| day.format(form).to_string() == text)
    };
    let without_zone = || {
        let (day, zone) = written.split_at_checked(DAY_LENGTH)?;
        is_time_zone(zone).then_some(day)
    };
    (syntax == Syntax::Cii)
        .then(|| in_form(written, CII_DATE_PATTERN))
        .flatten()
        .or_else(|| in_form(without_zone()?, DATE_FORMAT))
        .map_or_else(
            || written.to_owned(),
            |day| day.format(DATE_FORMAT).to_string(),
        )
}

/// How long a day is as a draft writes it.
const DAY_LENGTH: usize = "2026-11-21".len();

/// The furthest a time zone is off, and the minutes of an hour.
const ZONE_HOURS: u32 = 14;
const MINUTES: u32 = 60;

/// Whether a text is a time zone as XML writes one after a day.
///
/// | Text               | A time zone                |
/// |--------------------|----------------------------|
/// | `Z`                | yes                        |
/// | `+01:00`, `-05:30` | yes                        |
/// | `+14:00`           | yes, the furthest          |
/// | `+14:01`, `+15:00` | no                         |
/// | `+01:60`           | no                         |
/// | `+1:00`, `01:00`   | no                         |
/// | `z`, empty         | no                         |
fn is_time_zone(text: &str) -> bool {
    text == "Z"
        || text
            .strip_prefix(['+', '-'])
            .and_then(|zone| zone.split_once(':'))
            .and_then(|(hours, minutes)| two_digits(hours).zip(two_digits(minutes)))
            .is_some_and(|(hours, minutes)| {
                minutes < MINUTES && (hours, minutes) <= (ZONE_HOURS, 0)
            })
}

fn two_digits(text: &str) -> Option<u32> {
    (text.len() == 2 && text.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| text.parse().ok())
        .flatten()
}

/// A number as a draft writes it, digit for digit; what XML does not take as a
/// number either stays as it is.
///
/// | Written   | Read as                          |
/// |-----------|----------------------------------|
/// | `+0.10`   | `0.10`                           |
/// | `64.`     | `64`                             |
/// | `-.5`     | `-0.5`                           |
/// | `1.50`    | as it is                         |
/// | `1.234,5` | as it is: no number              |
/// | `1e3`     | as it is                         |
/// | `.`, `+`  | as it is                         |
fn number(written: &str) -> String {
    let (sign, unsigned) = match written.strip_prefix('-') {
        Some(unsigned) => ("-", unsigned),
        None => ("", written.strip_prefix('+').unwrap_or(written)),
    };
    let (whole, decimals) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    let digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    if !digits(whole) || !digits(decimals) || (whole.is_empty() && decimals.is_empty()) {
        return written.to_owned();
    }
    let whole = if whole.is_empty() { "0" } else { whole };
    let point = if decimals.is_empty() { "" } else { "." };
    format!("{sign}{whole}{point}{decimals}")
}

/// Whether the values of a form are numbers.
const fn is_number(form: ValueForm) -> bool {
    matches!(
        form,
        ValueForm::Amount
            | ValueForm::Percentage
            | ValueForm::Quantity
            | ValueForm::Price
            | ValueForm::BaseQuantity
    )
}

/// Whether two texts of a term are the same value: a number is, however many
/// zeros it is written with.
fn same_value(form: ValueForm, one: &str, other: &str) -> bool {
    let number = |text: &str| Decimal::from_str_exact(text).ok();
    one == other || is_number(form) && number(one).is_some_and(|value| number(other) == Some(value))
}

#[cfg(test)]
mod tests {
    use doc2einvoice_model::{ValueForm, group_number};
    use xee_xpath::Queries;
    use xee_xpath::context::StaticContextBuilder;

    use super::{InvoiceDocument, day, is_time_zone, number, same_value};
    use crate::bindings::{PREFIXES, bindings};
    use crate::error::Syntax;
    use crate::ubl::UblDocument;

    #[test]
    fn a_day_is_written_as_in_a_draft() {
        for (written, expected) in [
            ("20261121", "2026-11-21"),
            ("20261399", "20261399"),
            ("2026-11-21", "2026-11-21"),
            ("2026-11-21Z", "2026-11-21"),
            ("2026-11-21+01:00", "2026-11-21"),
            ("2026-11-21x", "2026-11-21x"),
            ("2026-11-21+1:00", "2026-11-21+1:00"),
            ("2026-13-21Z", "2026-13-21Z"),
            ("261121", "261121"),
            ("+20261121", "+20261121"),
            ("ä", "ä"),
        ] {
            assert_eq!(day(written, Syntax::Cii), expected);
        }
        // UBL has no day without its marks.
        assert_eq!(day("20261121", Syntax::Ubl), "20261121");
        assert_eq!(day("2026-11-21Z", Syntax::Ubl), "2026-11-21");
    }

    // The table of is_time_zone, row by row.
    #[test]
    fn a_time_zone_is_one_there_is() {
        for zone in ["Z", "+01:00", "-05:30", "+14:00"] {
            assert!(is_time_zone(zone), "{zone}");
        }
        for text in [
            "+14:01", "+15:00", "+99:99", "+01:60", "+1:00", "01:00", "+aa:00", "z", "",
        ] {
            assert!(!is_time_zone(text), "{text}");
        }
    }

    /// Each place of the table is a path, in every document.
    #[test]
    fn every_place_is_a_path() {
        let mut context = StaticContextBuilder::default();
        context.namespaces(PREFIXES);
        let queries = Queries::new(context);
        for document in [
            InvoiceDocument::Ubl(UblDocument::Invoice),
            InvoiceDocument::Ubl(UblDocument::CreditNote),
            InvoiceDocument::Cii,
        ] {
            for binding in bindings() {
                let path = document.path(&binding);
                let path = group_number(binding.id).map_or_else(
                    || path.to_owned(),
                    |group| document.occurrences(group, path),
                );
                assert!(queries.sequence(&path).is_ok(), "{}: {path}", binding.id);
            }
        }
    }

    #[test]
    fn a_number_is_written_as_in_a_draft() {
        for (written, expected) in [
            ("+0.10", "0.10"),
            ("64.", "64"),
            ("-.5", "-0.5"),
            ("1.50", "1.50"),
            ("007", "007"),
            ("1.234,5", "1.234,5"),
            ("1.2.3", "1.2.3"),
            ("1e3", "1e3"),
            (".", "."),
            ("+", "+"),
            ("+-5", "+-5"),
        ] {
            assert_eq!(number(written), expected);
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
