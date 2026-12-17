// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rules that read a business term next to its labels.
//!
//! A value is looked for after its label in the same line, then to its
//! right on the same baseline. For the terms of the header, it is then
//! looked for at the start of the next line of the block, if the label
//! closes a line with text before it as a sentence that wraps, and then in
//! the line below. A value beside its label counts more than one below it:
//! below a label stand the values of a column too, which is why a total is
//! never looked for there, nor where a table heading ends with its label.
//!
//! A label that names its term counts more than a general one: "Datum" is
//! the issue date only where no "Rechnungsdatum" gives one. Labels that do
//! not count where they stand, as "vom" away from the invoice number, are
//! ordinary words and do not end the value of the label before them.
//!
//! A label in the line of the invoice number, as "vom" in "Rechnung Nr. 17
//! vom 16.09.2026", counts more than a label elsewhere. For the header, the
//! words after a label in its line are its value or nothing: only a label
//! with nothing after it looks further.
//!
//! Of several values found, the header takes the first, as the invoice
//! number is printed before any reference to it; a total takes the last, as
//! the totals of an invoice close it.

use doc2einvoice_model::{Draft, Entry, Occurrence, Origin, bg, bt};
use doc2einvoice_pdf::{PageLayout, Word};

use crate::address::{self, Address};
use crate::breakdown::{self, Breakdown};
use crate::kinds;
use crate::labels::{
    self, BUYER_ADDRESS_LINES, Found, Names, Party, PartyField, SELLER_ADDRESS_LINES, Scope,
    Section, Weight,
};
use crate::lines::{self, Line as InvoiceLine};
use crate::page::{self, Line, Span};
use crate::table::{Part, Stated};
use crate::values::{self, Read};

/// Which of several values found counts.
#[derive(Clone, Copy)]
enum Choice {
    First,
    Last,
}

/// A word that only separates a label from its value, as the colon in
/// "Währung | : EUR".
const SEPARATING_WORD: &str = ":";

/// The kinds of terms, which differ in where their values stand. The
/// columns are the methods below: a total is not looked for below its
/// label, where a column stands, nor where a table heading ends with it.
///
/// | Kind   | Below | Wrapped line | Whole cell | Past words | Of several |
/// |--------|-------|--------------|------------|------------|------------|
/// | header | yes   | yes          | no         | no         | first      |
/// | name   | yes   | no           | yes        | no         | first      |
/// | total  | no    | no           | no         | yes        | last       |
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Header,
    Name,
    Total,
}

impl Kind {
    /// Whether the value may stand below its label.
    fn below(self) -> bool {
        self != Self::Total
    }

    /// Whether the value may start the next line where the sentence that
    /// ends with its label wraps.
    fn wraps(self) -> bool {
        self == Self::Header
    }

    /// Whether the value beside its label in another block is that whole
    /// block, as a name set over two lines in its cell.
    fn cell(self) -> bool {
        self == Self::Name
    }

    /// Whether the value is looked for beside the label in another block
    /// when the words after the label in its line are not one.
    fn past_words(self) -> bool {
        self == Self::Total
    }

    /// Which of several values found counts.
    fn choice(self) -> Choice {
        if self == Self::Total {
            Choice::Last
        } else {
            Choice::First
        }
    }
}

/// How a business term is read.
struct Rule {
    term: u16,
    read: fn(&[&str]) -> Option<Read>,
    kind: Kind,
    /// The repeated group the term stands in, read as its first occurrence:
    /// the first credit transfer for its account.
    group: Option<u16>,
}

/// The terms read, the invoice number first: the issue date may follow it.
const RULES: [Rule; 22] = [
    header(bt::INVOICE_NUMBER, values::identifier),
    header(bt::INVOICE_ISSUE_DATE, values::date),
    header(bt::INVOICE_CURRENCY_CODE, values::currency),
    header(bt::PAYMENT_DUE_DATE, values::date),
    header(bt::ACTUAL_DELIVERY_DATE, values::date),
    header(bt::PURCHASE_ORDER_REFERENCE, values::identifier),
    name(bt::SELLER_NAME),
    name(bt::BUYER_NAME),
    header(bt::SELLER_VAT_IDENTIFIER, values::vat_identifier),
    header(bt::BUYER_VAT_IDENTIFIER, values::vat_identifier),
    header_in(
        bt::PAYMENT_ACCOUNT_IDENTIFIER,
        values::iban,
        bg::CREDIT_TRANSFER,
    ),
    account_name_in(bt::PAYMENT_ACCOUNT_NAME, bg::CREDIT_TRANSFER),
    header_in(
        bt::PAYMENT_SERVICE_PROVIDER_IDENTIFIER,
        values::bic,
        bg::CREDIT_TRANSFER,
    ),
    header(bt::SELLER_TAX_REGISTRATION_IDENTIFIER, values::tax_number),
    total(bt::SUM_OF_INVOICE_LINE_NET_AMOUNT),
    total(bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL),
    total(bt::SUM_OF_CHARGES_ON_DOCUMENT_LEVEL),
    total(bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT),
    total(bt::INVOICE_TOTAL_VAT_AMOUNT),
    total(bt::INVOICE_TOTAL_AMOUNT_WITH_VAT),
    total(bt::PAID_AMOUNT),
    total(bt::AMOUNT_DUE_FOR_PAYMENT),
];

const fn header(term: u16, read: fn(&[&str]) -> Option<Read>) -> Rule {
    Rule {
        term,
        read,
        kind: Kind::Header,
        group: None,
    }
}

/// A header term that stands in the repeated group `group`.
const fn header_in(term: u16, read: fn(&[&str]) -> Option<Read>, group: u16) -> Rule {
    Rule {
        group: Some(group),
        ..header(term, read)
    }
}

/// A name of a party: a text, which may fill its cell over several lines.
const fn name(term: u16) -> Rule {
    Rule {
        term,
        read: values::text,
        kind: Kind::Name,
        group: None,
    }
}

/// The name of an account, which stands in the repeated group `group`.
const fn account_name_in(term: u16, group: u16) -> Rule {
    Rule {
        term,
        read: values::account_name,
        kind: Kind::Name,
        group: Some(group),
    }
}

const fn total(term: u16) -> Rule {
    Rule {
        term,
        read: values::total,
        kind: Kind::Total,
        group: None,
    }
}

/// Where the label of a value stands: in the line of the invoice number,
/// or elsewhere.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Standing {
    InNumberLine,
    Elsewhere,
}

/// How near a value stands to its label: beside it, at the start of the
/// next line where its sentence wraps, or below it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Nearness {
    Beside,
    Wrapped,
    Below,
}

/// A value found for a term.
struct Candidate {
    standing: Standing,
    nearness: Nearness,
    /// The line of the label.
    line: usize,
    /// The word after the value, if it stands in the line of its label.
    end_in_line: Option<usize>,
    entry: Entry,
}

/// The labels of one line.
struct Labelled<'a> {
    line: usize,
    found: Vec<Found>,
    words: Vec<&'a str>,
    /// The section the line stands in: which one of the document, counted
    /// from its heading, and whose.
    section: Option<(usize, Party)>,
}

/// The values the rules find on `pages`.
pub fn draft(pages: &[PageLayout]) -> Draft {
    let lines = page::lines(pages);
    let mut labelled = labelled(&lines);
    give_seller_its_identifier(&lines, &mut labelled);
    let mut draft = Draft::default();
    let mut number: Option<(usize, usize)> = None;
    let mut number_line: Option<usize> = None;
    for rule in &RULES {
        let chosen = chosen(rule, &lines, &labelled, number);
        if let Some(candidate) = chosen {
            if rule.term == bt::INVOICE_NUMBER {
                number = candidate.end_in_line.map(|end| (candidate.line, end));
                number_line = Some(candidate.line);
            }
            draft.entries.push(candidate.entry);
        } else if rule.term == bt::INVOICE_CURRENCY_CODE
            && let Some(entry) = marked_currency(&lines)
        {
            draft.entries.push(entry);
        }
    }
    if let Some(entry) = invoice_type(&lines, &labelled, number_line) {
        draft.entries.push(entry);
    }
    // Each party takes its address from the first place that has one: an
    // address made of the parts of two is no address.
    let mut addressed: Vec<Party> = Vec::new();
    for (party, found) in addresses(&lines, &labelled) {
        if !addressed.contains(&party) {
            add_address(&mut draft, party, &found);
            addressed.push(party);
        }
    }
    let rows = page::rows(&lines);
    let breakdown = breakdown::borne_out(
        breakdown::read(&rows),
        draft.values_of(bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT).next(),
        draft.values_of(bt::INVOICE_TOTAL_VAT_AMOUNT).next(),
    );
    for (index, row) in breakdown.iter().enumerate() {
        add_breakdown(&mut draft, index, row);
    }
    let invoice_lines = lines::read(
        &rows,
        &lines,
        [
            draft.values_of(bt::SUM_OF_INVOICE_LINE_NET_AMOUNT).next(),
            draft.values_of(bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT).next(),
        ],
    );
    for (index, line) in invoice_lines.iter().enumerate() {
        add_line(&mut draft, index, line);
    }
    draft
}

/// The kind of invoice: the code printed in brackets in a line of an
/// invoice number, as in "Handelsrechnung (380) Nr. 471102", the first such
/// line; or else the commercial invoice the plain title tells of the line
/// `number_line`, the one the invoice number was read from, marked as worked
/// out. A plain title in another line names another invoice, as the one a
/// credit note refers to.
///
/// | Lines, the number read from the first        | Kind                |
/// |----------------------------------------------|---------------------|
/// | `Handelsrechnung` `(380)` `Nr.` `471102`     | `380`, read         |
/// | `Rechnungskorrektur` `(384)` `Nr.` `RK21012345` | `384`, read      |
/// | `Rechnung` `Nr.` `471102`                    | `380`, worked out   |
/// | `Rechnung` `Nr.` `1`, further down `Gutschrift` `(381)` `Nr.` `2` | `381`, read |
/// | `Gutschrift` `Nr.` `2`, further down `Rechnung` `Nr.` `1` | none (the title of the invoice referred to) |
/// | `Rechnungskorrektur` `Nr.` `RK1`, further down `Rechnung` `471102` | none |
/// | `Gutschrift` `Nr.` `471102`                  | none                |
/// | `phone` `(555)` `123456`                     | none (no invoice number, no code of a kind) |
/// | `Bau` `(877)` beside no number               | none (no invoice number in the line) |
fn invoice_type(
    lines: &[Line],
    labelled: &[Labelled],
    number_line: Option<usize>,
) -> Option<Entry> {
    let entry = |word: &Word, page: usize, code: &str, origin: Origin| {
        Entry::new(bt::INVOICE_TYPE_CODE, code, origin).found_at(
            Span {
                page,
                words: vec![word],
            }
            .location(0, 1),
        )
    };
    let printed = labelled
        .iter()
        .filter(|line| {
            line.found
                .iter()
                .any(|found| found.names == Names::Term(bt::INVOICE_NUMBER))
        })
        .find_map(|line| {
            let printed = lines.get(line.line)?;
            printed.words.iter().find_map(|word| {
                kinds::printed(&word.text).map(|code| entry(word, printed.page, code, Origin::Rule))
            })
        });
    printed.or_else(|| {
        let line = labelled
            .iter()
            .find(|line| Some(line.line) == number_line)?;
        let printed = lines.get(line.line)?;
        let code = kinds::told_by_title(&line.words)?;
        Some(entry(
            printed.words.first()?,
            printed.page,
            code,
            Origin::Derived,
        ))
    })
}

/// The values of `row` as the entries of the row of the VAT breakdown at
/// `index`: the amount the tax is charged on, the tax, the category and the
/// rate, each where the row has it.
fn add_breakdown(draft: &mut Draft, index: usize, row: &Breakdown) {
    let parts = [
        (
            bt::VAT_CATEGORY_TAXABLE_AMOUNT,
            row.base.as_ref().map(Part::stated),
        ),
        (bt::VAT_CATEGORY_TAX_AMOUNT, Some(row.tax.stated())),
        (bt::VAT_CATEGORY_CODE, row.category.clone()),
        (bt::VAT_CATEGORY_RATE, Some(row.rate.stated())),
    ];
    add_occurrence(draft, bg::VAT_BREAKDOWN, index, parts);
}

/// The values of `line` as the entries of the invoice line at `index`: its
/// number, its quantity with its unit and its amount, and the net or gross
/// price, VAT category, VAT rate and name of its item, each where the line
/// has it.
fn add_line(draft: &mut Draft, index: usize, line: &InvoiceLine) {
    let parts = [
        (
            bt::INVOICE_LINE_IDENTIFIER,
            line.identifier.as_ref().map(Part::stated),
        ),
        (bt::INVOICED_QUANTITY, Some(line.quantity.stated())),
        (
            bt::INVOICED_QUANTITY_UNIT_OF_MEASURE_CODE,
            line.unit.clone(),
        ),
        (bt::INVOICE_LINE_NET_AMOUNT, Some(line.net.stated())),
        (bt::ITEM_NET_PRICE, line.price.as_ref().map(Part::stated)),
        (
            bt::ITEM_GROSS_PRICE,
            line.gross_price.as_ref().map(Part::stated),
        ),
        (
            bt::ITEM_PRICE_BASE_QUANTITY,
            line.price_base.as_ref().map(Part::stated),
        ),
        (
            bt::ITEM_PRICE_BASE_QUANTITY_UNIT_OF_MEASURE_CODE,
            line.price_base_unit.clone(),
        ),
        (bt::INVOICED_ITEM_VAT_CATEGORY_CODE, line.category.clone()),
        (
            bt::INVOICED_ITEM_VAT_RATE,
            line.rate.as_ref().map(Part::stated),
        ),
        (bt::ITEM_NAME, line.name.clone()),
    ];
    add_occurrence(draft, bg::LINE, index, parts);
}

/// The values of `parts` that are there, as the entries of their terms in
/// the occurrence of the repeated group `group` at `index`, each marked as
/// read or as worked out.
fn add_occurrence(
    draft: &mut Draft,
    group: u16,
    index: usize,
    parts: impl IntoIterator<Item = (u16, Option<Stated>)>,
) {
    for (term, part) in parts {
        let Some(stated) = part else {
            continue;
        };
        draft.entries.push(
            Entry::new(term, stated.text, stated.origin)
                .in_occurrences(vec![Occurrence { group, index }])
                .found_at(stated.location),
        );
    }
}

/// The terms of the parts of the address of a party whose address is read:
/// its name, its three address lines, its place and its postal code.
///
/// | Party  | Name  | Lines                 | Place | Postal code | Country |
/// |--------|-------|-----------------------|-------|-------------|---------|
/// | seller | BT-27 | BT-35, BT-36, BT-162  | BT-37 | BT-38       | BT-40   |
/// | buyer  | BT-44 | BT-50, BT-51, BT-163  | BT-52 | BT-53       | BT-55   |
struct AddressTerms {
    name: u16,
    lines: [u16; 3],
    place: u16,
    postcode: u16,
    country: u16,
}

const SELLER_ADDRESS: AddressTerms = AddressTerms {
    name: bt::SELLER_NAME,
    lines: SELLER_ADDRESS_LINES,
    place: bt::SELLER_CITY,
    postcode: bt::SELLER_POST_CODE,
    country: bt::SELLER_COUNTRY_CODE,
};

const BUYER_ADDRESS: AddressTerms = AddressTerms {
    name: bt::BUYER_NAME,
    lines: BUYER_ADDRESS_LINES,
    place: bt::BUYER_CITY,
    postcode: bt::BUYER_POST_CODE,
    country: bt::BUYER_COUNTRY_CODE,
};

fn address_terms(party: Party) -> Option<&'static AddressTerms> {
    match party {
        Party::Seller => Some(&SELLER_ADDRESS),
        Party::Buyer => Some(&BUYER_ADDRESS),
        Party::DeliverTo | Party::Payee | Party::TaxRepresentative | Party::Debited => None,
    }
}

/// The addresses printed without labels and whose they are: the first in
/// the section of each party, the one in the address window as the buyer's,
/// and the return address as the seller's; then an address in one line of
/// the letterhead as the seller's, and an address that stands beside the
/// one delivered to, in a column of its own and under the same name, as the
/// buyer's. The last two have no heading and no window to name them and
/// count only with a place the table of places confirms. Each party takes
/// the first address found for it.
///
/// | In the section of a party                                  | Whose                         |
/// |------------------------------------------------------------|-------------------------------|
/// | one address                                                | that party's                  |
/// | the address delivered to under its heading, beside it one of the same name | the delivery's; the other the buyer's, if the table of places confirms its postal code and place |
/// | the same, beside it one of another name, as of a bank      | the delivery's; the other no one's |
/// | the address of the seller under its heading, one beside it | the seller's; the other no one's: nothing says whose it is |
/// | one under the heading, beside it `Auftrag` above `2026 Lieferung` | the party's; the other no one's |
/// | two beside each other, neither or both under the heading   | the first, that party's       |
/// | three or more                                              | the one under the heading, that party's; the others no one's |
fn addresses<'a>(lines: &[Line<'a>], labelled: &[Labelled]) -> Vec<(Party, Address<'a>)> {
    let mut found = Vec::new();
    let mut beside: Vec<Address<'a>> = Vec::new();
    let mut sections: Vec<(usize, Party, Vec<usize>)> = Vec::new();
    for line in labelled {
        let Some((section, party)) = line.section else {
            continue;
        };
        match sections.last_mut() {
            Some((open, _, region)) if *open == section => region.push(line.line),
            _ => sections.push((section, party, vec![line.line])),
        }
    }
    for (_, party, region) in sections {
        let head_of = |index: usize| lines.get(index).and_then(|line| line.words.first());
        let heading = region.first().and_then(|index| head_of(*index));
        let blocks = address::blocks(lines, &region);
        let under_heading = |block: &Vec<usize>| {
            block
                .first()
                .and_then(|index| head_of(*index))
                .zip(heading)
                .is_some_and(|(word, heading)| address::same_column(word, heading))
        };
        let own: Vec<&Vec<usize>> = blocks.iter().filter(|block| under_heading(block)).collect();
        let in_column = |block: &Vec<usize>| {
            let across = block.first().and_then(|index| head_of(*index))?;
            address::in_region(
                lines,
                block,
                &address::column_of(across),
                address::ADDRESS_PITCH,
            )
        };
        if let ([own], true) = (own.as_slice(), blocks.len() > 1) {
            let own = in_column(own);
            let others: Vec<&Vec<usize>> = blocks
                .iter()
                .filter(|block| !under_heading(block))
                .collect();
            // Beside where a party is delivered to stands where it is
            // invoiced, under the same name: that party is the buyer.
            if let ([other], Party::DeliverTo, Some(own)) = (others.as_slice(), party, &own) {
                beside.extend(
                    in_column(other).filter(|other| {
                        address::confirmed(other) && address::same_name(own, other)
                    }),
                );
            }
            found.extend(own.map(|address| (party, address)));
        } else if let Some(address) =
            address::in_region(lines, &region, &address::WHOLE_PAGE, address::ADDRESS_PITCH)
        {
            found.push((party, address));
        }
    }
    let window = address::window(lines);
    if let Some(address) = address::in_region(
        lines,
        &window,
        &address::window_across(),
        address::WINDOW_PITCH,
    ) {
        found.push((Party::Buyer, address));
    }
    if let Some(address) = address::return_address(lines) {
        found.push((Party::Seller, address));
    }
    if let Some(address) = address::letterhead(lines, &letterhead(lines, labelled)) {
        found.push((Party::Seller, address));
    }
    found.extend(beside.into_iter().map(|address| (Party::Buyer, address)));
    found
}

/// The lines of the letterhead: those of the first page that stand above
/// its first line that is labelled or stands in a section. A page on which
/// nothing is labelled has no letterhead: nothing says where it ends, and a
/// footer is not read. A word that is a label only after the invoice
/// number, as "du" in the name of a street, is an ordinary word here.
///
/// | First page, from the top                                  | Letterhead        |
/// |-----------------------------------------------------------|-------------------|
/// | sender line, phone line, `Rechnung Nr. 17`, the rest      | the first two     |
/// | `Rechnung Nr. 17` at the top, a line of the sender in the footer | none      |
/// | a line of the sender alone, nothing labelled              | none              |
/// | a sender line on the second page                          | none              |
/// | `1 rue du Stade - 75001 Paris`, `Facture FA-17`           | the first line    |
fn letterhead(lines: &[Line], labelled: &[Labelled]) -> Vec<usize> {
    let on_first_page = |index: usize| lines.get(index).filter(|line| line.page == 0);
    let below = labelled
        .iter()
        .filter(|line| {
            let labelled = line
                .found
                .iter()
                .any(|found| found.label.scope != Scope::AfterNumber);
            labelled || line.section.is_some()
        })
        .filter_map(|line| on_first_page(line.line)?.words.first())
        .min_by(|a, b| a.baseline.total_cmp(&b.baseline));
    let Some(below) = below else {
        return Vec::new();
    };
    (0..lines.len())
        .filter(|index| {
            on_first_page(*index)
                .and_then(|line| line.words.first())
                .is_some_and(|head| page::lies_below(below, head))
        })
        .collect()
}

/// The parts of `found` as the entries of `party`, each where the draft has
/// no value for its term yet.
///
/// Which of the lines above the postal code and place is the name and which
/// are the lines of the address is told by their number. With more than two
/// it is open: a name set over two lines, a contact person and a second line
/// of the address all stand between a name and its street. Those lines are
/// then left to the user; the place and postal code are read all the same.
///
/// | Lines above the place               | Read                                   |
/// |-------------------------------------|----------------------------------------|
/// | name, street                        | name; first line                       |
/// | name                                | name                                   |
/// | name, street, more                  | none of them                           |
/// | street, more, with a labelled name  | first, second, third line              |
fn add_address(draft: &mut Draft, party: Party, found: &Address) {
    let Some(terms) = address_terms(party) else {
        return;
    };
    let labelled_name = draft.values_of(terms.name).next().is_some();
    let mut above: Vec<&Span> = found.name.iter().chain(&found.lines).collect();
    let mut entries: Vec<(u16, &Span, String)> = Vec::new();
    if !labelled_name {
        if above.len() > UNAMBIGUOUS_LINES {
            above.clear();
        }
        if let Some(name) = (!above.is_empty()).then(|| above.remove(0)) {
            entries.push((terms.name, name, name.texts().join(" ")));
        }
    }
    for (term, line) in terms.lines.iter().zip(above) {
        entries.push((*term, line, line.texts().join(" ")));
    }
    entries.push((terms.place, &found.place, found.place.texts().join(" ")));
    entries.push((
        terms.postcode,
        &found.postcode,
        found.postcode_digits.clone(),
    ));
    for (term, span, text) in entries {
        if draft.values_of(term).next().is_some() || span.words.is_empty() {
            continue;
        }
        draft.entries.push(
            Entry::new(term, text, Origin::Rule).found_at(span.location(0, span.words.len())),
        );
    }
    // The code of the country is read where it is written itself; an older
    // mark of the country, as the "D" of "D-80333", stands for the code,
    // which is then worked out and marked so.
    if let Some(country) = &found.country
        && draft.values_of(terms.country).next().is_none()
    {
        draft.entries.push(
            Entry::new(
                terms.country,
                country.code.to_owned(),
                if country.as_code {
                    Origin::Rule
                } else {
                    Origin::Derived
                },
            )
            .found_at(country.word.location(0, country.word.words.len())),
        );
    }
    // An address that writes no country lies in the one the table of places
    // has its postal code and place in: worked out and marked so, at the
    // place of the postal code that tells it.
    if let Some(code) = address::country_by_place(found)
        && draft.values_of(terms.country).next().is_none()
    {
        draft.entries.push(
            Entry::new(terms.country, code.to_owned(), Origin::Derived)
                .found_at(found.postcode.location(0, found.postcode.words.len())),
        );
    }
}

/// How many lines above the postal code and place tell without doubt which
/// is the name and which the street: two, the name above the street.
const UNAMBIGUOUS_LINES: usize = 2;

/// The labels of every line. A field of a party, as "Name", takes the term
/// of the party whose section it stands in, or the term it has outside any
/// section. A section opens with the heading of a party, or with a line that
/// says the amount is taken by direct debit. It ends with the heading of
/// another section, a line above its heading, a line further below it than
/// the gap between two sections, or the end of its page.
fn labelled<'a>(lines: &[Line<'a>]) -> Vec<Labelled<'a>> {
    let mut section: Option<OpenSection> = None;
    let mut opened = 0;
    let mut labelled = Vec::with_capacity(lines.len());
    for (line, printed) in lines.iter().enumerate() {
        let words = printed.texts();
        section = section.filter(|open| open.holds(printed));
        match labels::heading(&words) {
            Some(Section::Party(party)) => {
                opened += 1;
                section = OpenSection::at(printed, party);
            }
            Some(Section::Other) => section = None,
            None if labels::says_direct_debit(&words) => {
                opened += 1;
                section = OpenSection::at(printed, Party::Debited);
            }
            None => {}
        }
        if let Some(open) = section.as_mut() {
            open.extend(printed);
        }
        let party = section.as_ref().map(|open| open.party);
        let mut found = labels::find(&words);
        for label in &mut found {
            if let Names::PartyField(field) = label.names {
                let term = party.map_or_else(
                    || labels::unsectioned_term(field),
                    |party| labels::party_term(field, party),
                );
                if let Some(term) = term {
                    label.names = Names::Term(term);
                }
            }
        }
        labelled.push(Labelled {
            line,
            found,
            words,
            section: party.map(|party| (opened, party)),
        });
    }
    labelled
}

/// The terms whose labels outside any section tell of the seller: the
/// account to transfer to with its name and its bank, and the tax number.
const SELLERS_OWN: [u16; 4] = [
    bt::PAYMENT_ACCOUNT_IDENTIFIER,
    bt::PAYMENT_ACCOUNT_NAME,
    bt::PAYMENT_SERVICE_PROVIDER_IDENTIFIER,
    bt::SELLER_TAX_REGISTRATION_IDENTIFIER,
];

/// How a VAT identifier is read, whosever it is.
const VAT_IDENTIFIER: Rule = header(bt::SELLER_VAT_IDENTIFIER, values::vat_identifier);

/// Takes the VAT identifier printed outside any section for the seller's
/// where its place says so: near a value of the seller's own, as a footer
/// prints it beside the account. It is the seller's only where nothing
/// speaks against it. A VAT identifier that could be the buyer's is left to
/// the user: none is the lesser fault. That holds for one in the letterhead
/// too, which nothing but its place tells from one among the references of
/// the invoice; that is decided, not left open.
///
/// | VAT identifiers labelled outside any section                 | The seller's |
/// |--------------------------------------------------------------|--------------|
/// | one, in the line above `IBAN` …                              | yes          |
/// | one, beside `St.-Nr.` … in another block at the same height  | yes          |
/// | one, below the name of the sender at the top, no account near | no          |
/// | the same one in the footer of each page                      | yes          |
/// | one, among the references of the invoice, far from the account | no         |
/// | two that differ, both near the account                       | no           |
/// | one near the account, one elsewhere                          | no           |
/// | one near the account, the same labelled as the buyer's       | no           |
/// | one near the account, another under the heading of the seller | no (that one is read) |
/// | a label without an identifier after it, anywhere             | not counted  |
/// | one near the account of a direct debit                       | no (no value of the seller) |
fn give_seller_its_identifier(lines: &[Line], labelled: &mut [Labelled]) {
    let names = |line: &Labelled, term: u16| {
        line.found
            .iter()
            .any(|found| found.names == Names::Term(term))
    };
    if labelled
        .iter()
        .any(|line| names(line, bt::SELLER_VAT_IDENTIFIER))
    {
        return;
    }
    let unsettled = |found: &Found| found.names == Names::PartyField(PartyField::VatIdentifier);
    let read = |line: &Labelled, index: usize| {
        let found = line.found.get(index)?;
        let end = line
            .found
            .get(index + 1)
            .map_or(line.words.len(), |next| next.first);
        candidate(&VAT_IDENTIFIER, lines, line.line, found, end).map(|read| read.entry.text)
    };
    let own: Vec<&Line> = labelled
        .iter()
        .filter(|line| line.section.is_none() && SELLERS_OWN.iter().any(|term| names(line, *term)))
        .filter_map(|line| lines.get(line.line))
        .collect();
    let near_own = |printed: &Line| {
        printed.words.first().is_some_and(|head| {
            own.iter().any(|other| {
                other.page == printed.page
                    && other.words.first().is_some_and(|own| {
                        (own.baseline - head.baseline).abs() <= head.font_size * SECTION_GAP
                    })
            })
        })
    };
    let mut identifiers: Vec<String> = Vec::new();
    let mut places: Vec<(usize, usize)> = Vec::new();
    for (at, line) in labelled.iter().enumerate() {
        for (index, found) in line.found.iter().enumerate() {
            if line.section.is_some() || !unsettled(found) {
                continue;
            }
            let Some(identifier) = read(line, index) else {
                continue;
            };
            if !lines.get(line.line).is_some_and(&near_own) {
                return;
            }
            identifiers.push(identifier);
            places.push((at, index));
        }
    }
    let Some(identifier) = identifiers.first() else {
        return;
    };
    let buyers = labelled.iter().any(|line| {
        line.found.iter().enumerate().any(|(index, found)| {
            found.names == Names::Term(bt::BUYER_VAT_IDENTIFIER)
                && read(line, index).as_ref() == Some(identifier)
        })
    });
    if buyers || identifiers.iter().any(|other| other != identifier) {
        return;
    }
    for (at, index) in places {
        labelled[at].found[index].names = Names::Term(bt::SELLER_VAT_IDENTIFIER);
    }
}

/// How far below the lowest line of a section the next line may start and
/// still belong to it, as a multiple of its font size: the lines of a
/// section follow at the distance of a line, sections stand further apart.
const SECTION_GAP: f64 = 3.0;

/// The section of a party as far as it has been read.
struct OpenSection {
    party: Party,
    page: usize,
    /// The first word of its heading.
    heading: Word,
    /// The lowest baseline of its lines so far.
    bottom: f64,
}

impl OpenSection {
    fn at(heading: &Line, party: Party) -> Option<Self> {
        let head = heading.words.first()?;
        Some(Self {
            party,
            page: heading.page,
            heading: head.clone(),
            bottom: head.baseline,
        })
    }

    /// Whether `line` still belongs to the section: on its page, not above
    /// its heading, and not further below it than a gap between sections.
    fn holds(&self, line: &Line) -> bool {
        line.words.first().is_some_and(|head| {
            line.page == self.page
                && !page::lies_below(&self.heading, head)
                && head.baseline <= self.bottom + head.font_size * SECTION_GAP
        })
    }

    fn extend(&mut self, line: &Line) {
        if let Some(head) = line.words.first() {
            self.bottom = self.bottom.max(head.baseline);
        }
    }
}

/// The value that counts for `rule`, if one is found. `number` is the line
/// of the invoice number and the word after it.
fn chosen(
    rule: &Rule,
    lines: &[Line],
    labelled: &[Labelled],
    number: Option<(usize, usize)>,
) -> Option<Candidate> {
    let mut candidates: Vec<(Weight, Candidate)> = Vec::new();
    for line in labelled {
        let valid: Vec<&Found> = line
            .found
            .iter()
            .filter(|found| in_scope(found, line.line, number))
            .collect();
        for (index, found) in valid.iter().enumerate() {
            if found.names != Names::Term(rule.term) {
                continue;
            }
            let end = valid
                .get(index + 1)
                .map_or(line.words.len(), |next| next.first);
            if let Some(mut candidate) = candidate(rule, lines, line.line, found, end) {
                if found.label.scope == Scope::AfterNumber {
                    candidate.standing = Standing::InNumberLine;
                }
                candidates.push((found.label.weight, candidate));
            }
        }
    }
    let rank = |(weight, candidate): &(Weight, Candidate)| {
        (candidate.standing, *weight, candidate.nearness)
    };
    let best = candidates.iter().map(rank).min()?;
    let mut nearest = candidates
        .into_iter()
        .filter(|candidate| rank(candidate) == best)
        .map(|(_, candidate)| candidate);
    match rule.kind.choice() {
        Choice::First => nearest.next(),
        Choice::Last => nearest.next_back(),
    }
}

/// Whether a label found in `line` counts where it stands.
fn in_scope(found: &Found, line: usize, number: Option<(usize, usize)>) -> bool {
    match found.label.scope {
        Scope::Anywhere | Scope::LineStart => true,
        Scope::AfterNumber => {
            number.is_some_and(|(number_line, after)| number_line == line && found.first >= after)
        }
    }
}

/// The value next to one label, if `rule` reads one there.
fn candidate(
    rule: &Rule,
    lines: &[Line],
    line: usize,
    found: &Found,
    end: usize,
) -> Option<Candidate> {
    let printed = &lines[line];
    let first = printed.words.get(found.first)?;
    let last = printed.words.get(found.end.checked_sub(1)?)?;
    let after = page::after(printed, found.end, end);
    if let Some(read) = read_after_separators(rule, &after) {
        let end_in_line = found.end + read.skipped + read.used;
        return entry(rule, &after, &read).map(|entry| Candidate {
            standing: Standing::Elsewhere,
            nearness: Nearness::Beside,
            line,
            end_in_line: Some(end_in_line),
            entry,
        });
    }
    let only_separators = after.texts().iter().all(|text| *text == SEPARATING_WORD);
    if !only_separators && !rule.kind.past_words() {
        return None;
    }
    // Only a label that closes a line with text before it ends a sentence
    // that may wrap: a label alone in its line heads a column.
    let closes_sentence = rule.kind.wraps() && found.first > 0 && end == printed.words.len();
    let places = [
        (
            Nearness::Beside,
            Some(if rule.kind.cell() {
                page::cell_right_of(lines, line, last)
            } else {
                page::right_of(lines, line, last)
            }),
        ),
        (
            Nearness::Wrapped,
            closes_sentence
                .then(|| page::wrapped(lines, line))
                .flatten(),
        ),
        (
            Nearness::Below,
            rule.kind
                .below()
                .then(|| page::below(lines, line, first, last)),
        ),
    ];
    places.into_iter().find_map(|(nearness, span)| {
        let span = span?;
        let read = read_after_separators(rule, &span)?;
        entry(rule, &span, &read).map(|entry| Candidate {
            standing: Standing::Elsewhere,
            nearness,
            line,
            end_in_line: None,
            entry,
        })
    })
}

/// The value `rule` reads from `span`, after any words that only separate
/// it from its label.
fn read_after_separators(rule: &Rule, span: &Span) -> Option<Read> {
    let texts = span.texts();
    let separators = texts
        .iter()
        .take_while(|text| **text == SEPARATING_WORD)
        .count();
    let mut read = (rule.read)(&texts[separators..])?;
    read.skipped += separators;
    Some(read)
}

/// The entry of a value read. Where a part of it was worked out, the whole
/// value is: it does not stand on the page as the draft holds it.
fn entry(rule: &Rule, span: &Span, read: &Read) -> Option<Entry> {
    let origin = if read.worked_out {
        Origin::Derived
    } else {
        Origin::Rule
    };
    Some(
        Entry::new(rule.term, read.text.clone(), origin)
            .in_occurrences(
                rule.group
                    .map(|group| Occurrence { group, index: 0 })
                    .into_iter()
                    .collect(),
            )
            .found_at(Some(span.location_without(
                read.skipped,
                read.used,
                read.left_out,
            )?)),
    )
}

/// The currency the amounts of the invoice are marked with, if they are all
/// marked with the same one: a mark directly before or after an amount with
/// decimals, or a symbol joined to it.
///
/// | Printed                                   | Currency |
/// |-------------------------------------------|----------|
/// | `571,04` `€` … `75,04` `€`                | `EUR`    |
/// | `EUR` `1.234,50`                          | `EUR`    |
/// | `€571.04`                                 | `EUR`    |
/// | `571,04` `€` … `CHF` `12,00`              | none (two currencies) |
/// | `HRB` `372876` (no decimals)              | none     |
/// | `EUR` alone                               | none     |
fn marked_currency(lines: &[Line]) -> Option<Entry> {
    let mut seen: Vec<(String, Span)> = Vec::new();
    for line in lines {
        let texts = line.texts();
        for (index, word) in texts.iter().enumerate() {
            let beside = |offset: isize| {
                index
                    .checked_add_signed(offset)
                    .and_then(|other| texts.get(other))
                    .is_some_and(|other| values::has_decimals(other))
            };
            let code = values::currency_mark(word)
                .filter(|_| beside(-1) || beside(1))
                .or_else(|| values::joined_symbol(word));
            if let Some(code) = code {
                let span = Span {
                    page: line.page,
                    words: vec![&line.words[index]],
                };
                seen.push((code, span));
            }
        }
    }
    let (code, span) = seen.first()?;
    let left_out = values::trailing(&span.words.first()?.text);
    if seen.iter().any(|(other, _)| other != code) {
        return None;
    }
    Some(
        Entry::new(bt::INVOICE_CURRENCY_CODE, code.clone(), Origin::Rule)
            .found_at(span.location_without(0, 1, left_out)),
    )
}

#[cfg(test)]
mod tests {
    use doc2einvoice_model::{Origin, bg, bt};
    use doc2einvoice_pdf::{Block, Line, PageLayout, Word};

    use super::draft;
    use crate::labels::{BUYER_ADDRESS_LINES, SELLER_ADDRESS_LINES};

    /// The font size of every word, and the width of one character.
    const FONT: f64 = 10.0;
    const CHARACTER: f64 = 5.0;
    /// The gap between two words of a line.
    const GAP: f64 = 3.0;
    /// The distance of two baselines in a block.
    const LINE_PITCH: f64 = 12.0;

    /// A line of `texts` from `left` on `baseline`, as one block.
    fn block(left: f64, baseline: f64, texts: &[&str]) -> Block {
        let mut words = Vec::new();
        let mut at = left;
        for text in texts {
            let ends: Vec<f64> = text
                .chars()
                .scan(at, |end, _| {
                    *end += CHARACTER;
                    Some(*end)
                })
                .collect();
            let right = ends.last().copied().unwrap_or(at);
            words.push(Word {
                text: (*text).to_owned(),
                left: at,
                right,
                ends,
                baseline,
                font_size: FONT,
                extent: None,
            });
            at = right + GAP;
        }
        Block {
            lines: vec![Line { words }],
        }
    }

    fn page(blocks: Vec<Block>) -> PageLayout {
        PageLayout {
            blocks,
            off_axis_glyphs: 0,
            copied_glyphs: 0,
        }
    }

    fn value(pages: &[PageLayout], term: u16) -> Option<String> {
        let found = draft(pages);
        let mut values = found.values_of(term).map(|entry| entry.text.clone());
        let first = values.next();
        assert!(values.next().is_none(), "one value for BT-{term}");
        first
    }

    #[test]
    fn a_value_after_its_label_is_read_with_its_place() {
        let pages = [page(vec![block(
            50.0,
            100.0,
            &["Rechnungsnummer:", "RE-17"],
        )])];
        assert_eq!(value(&pages, bt::INVOICE_NUMBER).as_deref(), Some("RE-17"));
        let found = draft(&pages);
        let location = found
            .values_of(bt::INVOICE_NUMBER)
            .next()
            .and_then(|entry| entry.location);
        let place = location.map(|at| (at.page, at.top, at.bottom));
        assert_eq!(place, Some((0, 100.0 - FONT, 100.0)));
    }

    /// The values of `term` with the row of the VAT breakdown each stands in.
    fn breakdown_values(pages: &[PageLayout], term: u16) -> Vec<(usize, String)> {
        draft(pages)
            .values_of(term)
            .map(|entry| {
                let row = entry.within.first().map(|occurrence| {
                    assert_eq!(occurrence.group, bg::VAT_BREAKDOWN);
                    occurrence.index
                });
                (row.unwrap_or(usize::MAX), entry.text.clone())
            })
            .collect()
    }

    fn numbered(values: &[&str]) -> Vec<(usize, String)> {
        values
            .iter()
            .enumerate()
            .map(|(index, value)| (index, (*value).to_owned()))
            .collect()
    }

    #[test]
    fn the_rows_of_a_breakdown_table_are_read_with_their_place() {
        let pages = [page(vec![
            block(50.0, 100.0, &["VAT"]),
            block(150.0, 100.0, &["Net", "amount"]),
            block(250.0, 100.0, &["VAT", "amount"]),
            block(50.0, 112.0, &["7%"]),
            block(150.0, 112.0, &["160,00", "€"]),
            block(250.0, 112.0, &["11,20", "€"]),
            block(50.0, 124.0, &["19%"]),
            block(150.0, 124.0, &["336,00", "€"]),
            block(250.0, 124.0, &["63,84", "€"]),
        ])];
        assert_eq!(
            breakdown_values(&pages, bt::VAT_CATEGORY_TAXABLE_AMOUNT),
            numbered(&["160", "336"])
        );
        assert_eq!(
            breakdown_values(&pages, bt::VAT_CATEGORY_TAX_AMOUNT),
            numbered(&["11.2", "63.84"])
        );
        assert_eq!(
            breakdown_values(&pages, bt::VAT_CATEGORY_RATE),
            numbered(&["7", "19"])
        );
        assert_eq!(
            breakdown_values(&pages, bt::VAT_CATEGORY_CODE),
            numbered(&["S", "S"])
        );
        let found = draft(&pages);
        let place = found
            .values_of(bt::VAT_CATEGORY_TAX_AMOUNT)
            .next()
            .and_then(|entry| entry.location)
            .map(|at| (at.page, at.left, at.bottom));
        assert_eq!(place, Some((0, 250.0, 112.0)));
    }

    /// The values of `term` with whether each was read or worked out.
    fn origins(pages: &[PageLayout], term: u16) -> Vec<(String, Origin)> {
        draft(pages)
            .values_of(term)
            .map(|entry| (entry.text.clone(), entry.origin))
            .collect()
    }

    #[test]
    fn what_a_row_with_the_tax_alone_does_not_print_is_marked_as_worked_out() {
        let pages = [page(vec![
            block(50.0, 100.0, &["Summe", "netto"]),
            block(300.0, 100.0, &["87,39", "€"]),
            block(50.0, 112.0, &["USt.", "(19", "%)"]),
            block(300.0, 112.0, &["16,61", "€"]),
            block(50.0, 124.0, &["Rechnungsbetrag"]),
            block(300.0, 124.0, &["104,00", "€"]),
        ])];
        let read = |text: &str| vec![(text.to_owned(), Origin::Rule)];
        let worked_out = |text: &str| vec![(text.to_owned(), Origin::Derived)];
        assert_eq!(origins(&pages, bt::VAT_CATEGORY_TAX_AMOUNT), read("16.61"));
        assert_eq!(origins(&pages, bt::VAT_CATEGORY_RATE), read("19"));
        assert_eq!(
            origins(&pages, bt::VAT_CATEGORY_TAXABLE_AMOUNT),
            worked_out("87.39")
        );
        assert_eq!(origins(&pages, bt::VAT_CATEGORY_CODE), worked_out("S"));
        assert_eq!(
            origins(&pages, bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT),
            read("87.39")
        );
        let unconfirmed = [page(vec![
            block(50.0, 112.0, &["USt.", "(19", "%)"]),
            block(300.0, 112.0, &["16,61", "€"]),
        ])];
        assert_eq!(breakdown_values(&unconfirmed, bt::VAT_CATEGORY_RATE), []);
    }

    /// The values of `term` with the invoice line each stands in.
    fn line_values(pages: &[PageLayout], term: u16) -> Vec<(usize, String)> {
        draft(pages)
            .values_of(term)
            .map(|entry| {
                let line = entry.within.first().map(|occurrence| {
                    assert_eq!(occurrence.group, bg::LINE);
                    occurrence.index
                });
                (line.unwrap_or(usize::MAX), entry.text.clone())
            })
            .collect()
    }

    /// The rows of a table of lines, whose heading names a column of numbers
    /// if `headed`, with the number `numbers` gives each row in that column,
    /// if any.
    fn table_of_lines(headed: bool, numbers: [Option<&str>; 2]) -> [PageLayout; 1] {
        let mut blocks = vec![
            block(90.0, 100.0, &["Beschreibung"]),
            block(300.0, 100.0, &["Menge"]),
            block(380.0, 100.0, &["Preis"]),
            block(460.0, 100.0, &["Betrag"]),
            block(90.0, 112.0, &["Miete"]),
            block(300.0, 112.0, &["2"]),
            block(380.0, 112.0, &["100,00", "€"]),
            block(460.0, 112.0, &["200,00", "€"]),
            block(90.0, 124.0, &["Strom"]),
            block(300.0, 124.0, &["1"]),
            block(380.0, 124.0, &["35,50", "€"]),
            block(460.0, 124.0, &["35,50", "€"]),
            block(300.0, 160.0, &["Summe", "netto"]),
            block(460.0, 160.0, &["235,50", "€"]),
        ];
        if headed {
            blocks.push(block(50.0, 100.0, &["Pos"]));
        }
        for (number, baseline) in numbers.into_iter().zip([112.0, 124.0]) {
            if let Some(number) = number {
                blocks.push(block(50.0, baseline, &[number]));
            }
        }
        [page(blocks)]
    }

    #[test]
    fn lines_without_a_number_are_counted_as_their_table_says() {
        let numbers = |pages: &[PageLayout]| origins(pages, bt::INVOICE_LINE_IDENTIFIER);
        let of = |texts: &[&str], origin: Origin| -> Vec<(String, Origin)> {
            texts
                .iter()
                .map(|text| ((*text).to_owned(), origin))
                .collect()
        };
        let unnumbered = table_of_lines(false, [None, None]);
        assert_eq!(numbers(&unnumbered), of(&["1", "2"], Origin::Derived));
        // A number counted stands where the quantity of its line does.
        let found = draft(&unnumbered);
        let place = |term: u16| {
            found
                .values_of(term)
                .next()
                .and_then(|entry| entry.location)
        };
        assert!(place(bt::INVOICE_LINE_IDENTIFIER).is_some());
        assert_eq!(
            place(bt::INVOICE_LINE_IDENTIFIER),
            place(bt::INVOICED_QUANTITY)
        );
        let printed = table_of_lines(true, [Some("10"), Some("20")]);
        assert_eq!(numbers(&printed), of(&["10", "20"], Origin::Rule));
        let in_part = table_of_lines(true, [Some("2"), None]);
        assert_eq!(numbers(&in_part), of(&["2"], Origin::Rule));
        // A column of numbers none of which is read: the page prints numbers.
        let unread = table_of_lines(true, [None, None]);
        assert_eq!(numbers(&unread), []);
    }

    /// A footer with the account to transfer to, and a VAT identifier at
    /// `baseline` on the left or in another block at `left`.
    fn footer_with(identifier: Block) -> Vec<Block> {
        vec![
            block(50.0, 100.0, &["Rechnung", "Nr.", "17"]),
            block(50.0, 712.0, &["IBAN", "DE02120300000000202051"]),
            identifier,
        ]
    }

    #[test]
    fn the_identifier_of_the_seller_follows_its_table() {
        let sellers = |blocks: Vec<Block>| value(&[page(blocks)], bt::SELLER_VAT_IDENTIFIER);
        let own = Some("DE136695976".to_owned());
        let labelled =
            |left: f64, baseline: f64| block(left, baseline, &["USt-ID:", "DE136695976"]);

        assert_eq!(sellers(footer_with(labelled(50.0, 700.0))), own);
        let beside = vec![
            block(50.0, 100.0, &["Rechnung", "Nr.", "17"]),
            block(50.0, 700.0, &["St.-Nr.", "201/113/40209"]),
            block(300.0, 700.0, &["USt-ID", "DE136695976"]),
        ];
        assert_eq!(sellers(beside), own);
        let letterhead = vec![
            block(50.0, 50.0, &["Muster", "GmbH"]),
            block(50.0, 62.0, &["USt-IdNr.", "DE136695976"]),
            block(50.0, 200.0, &["Rechnung", "Nr.", "17"]),
        ];
        assert_eq!(sellers(letterhead), None);
        let mut on_each_page = footer_with(labelled(50.0, 700.0));
        on_each_page.push(labelled(300.0, 700.0));
        assert_eq!(sellers(on_each_page), own);

        assert_eq!(sellers(footer_with(labelled(50.0, 200.0))), None);
        let mut differing = footer_with(labelled(50.0, 700.0));
        differing.push(block(300.0, 700.0, &["USt-ID:", "DE811907980"]));
        assert_eq!(sellers(differing), None);
        let mut elsewhere = footer_with(labelled(50.0, 700.0));
        elsewhere.push(block(50.0, 200.0, &["USt-ID:", "DE811907980"]));
        assert_eq!(sellers(elsewhere), None);
        let mut buyers = footer_with(labelled(50.0, 700.0));
        buyers.push(block(50.0, 200.0, &["Ihre", "USt-IdNr.", "DE136695976"]));
        assert_eq!(sellers(buyers), None);
        let mut unread = footer_with(labelled(50.0, 700.0));
        unread.push(block(50.0, 200.0, &["USt-ID:", "folgt"]));
        assert_eq!(sellers(unread), own);
        let debited = vec![
            block(50.0, 100.0, &["Rechnung", "Nr.", "17"]),
            block(50.0, 688.0, &["Der", "Betrag", "wird", "abgebucht", "von:"]),
            block(50.0, 700.0, &["IBAN", "DE02120300000000202051"]),
            block(50.0, 712.0, &["USt-ID:", "DE136695976"]),
        ];
        assert_eq!(sellers(debited), None);
    }

    #[test]
    fn a_seller_under_its_heading_keeps_its_identifier() {
        let mut blocks = footer_with(block(50.0, 700.0, &["USt-ID:", "DE811907980"]));
        blocks.push(block(50.0, 200.0, &["Verkäufer"]));
        blocks.push(block(50.0, 212.0, &["USt-IdNr.:", "DE136695976"]));
        assert_eq!(
            value(&[page(blocks)], bt::SELLER_VAT_IDENTIFIER).as_deref(),
            Some("DE136695976")
        );
    }

    #[test]
    fn the_lines_of_an_invoice_are_read_with_their_place() {
        let pages = [page(vec![
            block(50.0, 100.0, &["Pos"]),
            block(90.0, 100.0, &["Beschreibung"]),
            block(300.0, 100.0, &["Menge"]),
            block(380.0, 100.0, &["Preis"]),
            block(460.0, 100.0, &["Betrag"]),
            block(50.0, 112.0, &["1"]),
            block(90.0, 112.0, &["Miete", "Halle"]),
            block(300.0, 112.0, &["2", "Monate"]),
            block(380.0, 112.0, &["100,00", "€"]),
            block(460.0, 112.0, &["200,00", "€"]),
            block(90.0, 124.0, &["Januar", "und", "Februar"]),
            block(50.0, 136.0, &["2"]),
            block(90.0, 136.0, &["Strom"]),
            block(300.0, 136.0, &["1"]),
            block(380.0, 136.0, &["35,50", "€"]),
            block(460.0, 136.0, &["35,50", "€"]),
            block(300.0, 160.0, &["Summe", "netto"]),
            block(460.0, 160.0, &["235,50", "€"]),
        ])];
        assert_eq!(
            line_values(&pages, bt::INVOICE_LINE_IDENTIFIER),
            numbered(&["1", "2"])
        );
        assert_eq!(
            line_values(&pages, bt::ITEM_NAME),
            numbered(&["Miete Halle", "Strom"])
        );
        assert_eq!(
            line_values(&pages, bt::INVOICED_QUANTITY),
            numbered(&["2", "1"])
        );
        // "Monate" after the quantity of the first line is its unit, looked
        // up and marked; the second line prints none.
        assert_eq!(
            origins(&pages, bt::INVOICED_QUANTITY_UNIT_OF_MEASURE_CODE),
            [("MON".to_owned(), Origin::Derived)]
        );
        assert_eq!(
            line_values(&pages, bt::ITEM_NET_PRICE),
            numbered(&["100", "35.5"])
        );
        assert_eq!(
            line_values(&pages, bt::INVOICE_LINE_NET_AMOUNT),
            numbered(&["200", "35.5"])
        );
        assert_eq!(line_values(&pages, bt::INVOICED_ITEM_VAT_RATE), []);
        assert_eq!(
            value(&pages, bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT).as_deref(),
            Some("235.5")
        );
        let found = draft(&pages);
        let place = found
            .values_of(bt::ITEM_NAME)
            .next()
            .and_then(|entry| entry.location)
            .map(|at| (at.page, at.left, at.bottom));
        assert_eq!(place, Some((0, 90.0, 112.0)));
    }

    #[test]
    fn a_price_for_a_hundred_is_marked_as_worked_out_in_the_draft() {
        let pages = [page(vec![
            block(50.0, 100.0, &["Pos"]),
            block(90.0, 100.0, &["Beschreibung"]),
            block(300.0, 100.0, &["Preis"]),
            block(380.0, 100.0, &["Menge"]),
            block(460.0, 100.0, &["Betrag"]),
            block(50.0, 112.0, &["1"]),
            block(90.0, 112.0, &["Schraube"]),
            block(300.0, 112.0, &["32,76"]),
            block(380.0, 112.0, &["400", "Stk"]),
            block(460.0, 112.0, &["131,04"]),
            block(300.0, 136.0, &["Summe", "netto"]),
            block(460.0, 136.0, &["131,04"]),
        ])];
        let read = |text: &str| vec![(text.to_owned(), Origin::Rule)];
        assert_eq!(
            origins(&pages, bt::ITEM_PRICE_BASE_QUANTITY),
            [("100".to_owned(), Origin::Derived)]
        );
        assert_eq!(
            origins(&pages, bt::ITEM_PRICE_BASE_QUANTITY_UNIT_OF_MEASURE_CODE),
            [("H87".to_owned(), Origin::Derived)]
        );
        assert_eq!(
            origins(&pages, bt::INVOICED_QUANTITY_UNIT_OF_MEASURE_CODE),
            [("H87".to_owned(), Origin::Derived)]
        );
        assert_eq!(origins(&pages, bt::ITEM_NET_PRICE), read("32.76"));
        assert_eq!(origins(&pages, bt::INVOICED_QUANTITY), read("400"));
        assert_eq!(origins(&pages, bt::INVOICE_LINE_NET_AMOUNT), read("131.04"));
    }

    #[test]
    fn the_sums_of_lines_allowances_and_charges_and_what_is_paid_are_read() {
        let pages = [page(vec![
            block(50.0, 100.0, &["Positionssumme"]),
            block(300.0, 100.0, &["220,00"]),
            block(50.0, 112.0, &["Gesamtbetrag", "der", "Zuschläge"]),
            block(300.0, 112.0, &["5,80"]),
            block(50.0, 124.0, &["Gesamtbetrag", "der", "Abschläge"]),
            block(300.0, 124.0, &["-14,73"]),
            block(50.0, 136.0, &["Bereits", "gezahlt"]),
            block(300.0, 136.0, &["50,00"]),
        ])];
        assert_eq!(
            values(
                &pages,
                &[
                    bt::SUM_OF_INVOICE_LINE_NET_AMOUNT,
                    bt::SUM_OF_CHARGES_ON_DOCUMENT_LEVEL,
                    bt::SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL,
                    bt::PAID_AMOUNT
                ]
            ),
            [
                Some("220".to_owned()),
                Some("5.8".to_owned()),
                Some("-14.73".to_owned()),
                Some("50".to_owned()),
            ]
        );
    }

    #[test]
    fn a_value_in_another_block_on_the_baseline_is_read() {
        let pages = [page(vec![
            block(50.0, 100.0, &["Währung:"]),
            block(300.0, 100.5, &["EUR"]),
            block(50.0, 120.0, &["Rechnungssumme", "ohne", "USt."]),
            block(400.0, 120.0, &["1.234,50"]),
        ])];
        assert_eq!(
            value(&pages, bt::INVOICE_CURRENCY_CODE).as_deref(),
            Some("EUR")
        );
        assert_eq!(
            value(&pages, bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT).as_deref(),
            Some("1234.5")
        );
    }

    /// Lines below each other as one block, each from `left`, the first on
    /// `top`, the others a line pitch below the one before.
    fn wrapped_block(left: f64, top: f64, rows: &[&[&str]]) -> Block {
        let mut lines = Vec::new();
        let mut baseline = top;
        for texts in rows {
            lines.extend(block(left, baseline, texts).lines);
            baseline += LINE_PITCH;
        }
        Block { lines }
    }

    #[test]
    fn a_value_after_a_label_that_closes_a_wrapped_line_is_read() {
        let pages = [page(vec![wrapped_block(
            50.0,
            100.0,
            &[
                &[
                    "Gutschrift",
                    "(Selbst",
                    "ausgestellte",
                    "Rechnung)",
                    "Nr.",
                    "471102",
                    "vom",
                ],
                &["05.03.2018"],
            ],
        )])];
        assert_eq!(value(&pages, bt::INVOICE_NUMBER).as_deref(), Some("471102"));
        assert_eq!(
            value(&pages, bt::INVOICE_ISSUE_DATE).as_deref(),
            Some("2018-03-05")
        );
    }

    #[test]
    fn a_table_heading_that_ends_with_a_total_label_does_not_wrap() {
        let pages = [page(vec![wrapped_block(
            50.0,
            100.0,
            &[&["Pos", "Menge", "Gesamtbetrag"], &["1", "10", "5,00"]],
        )])];
        assert_eq!(value(&pages, bt::INVOICE_TOTAL_AMOUNT_WITH_VAT), None);
    }

    #[test]
    fn a_line_of_another_block_does_not_continue_a_sentence() {
        let pages = [page(vec![
            block(50.0, 100.0, &["Rechnung", "Nr.", "17", "vom"]),
            block(50.0, 100.0 + LINE_PITCH, &["05.03.2018"]),
        ])];
        assert_eq!(value(&pages, bt::INVOICE_NUMBER).as_deref(), Some("17"));
        assert_eq!(value(&pages, bt::INVOICE_ISSUE_DATE), None);
    }

    #[test]
    fn a_label_alone_in_its_line_does_not_wrap() {
        let pages = [page(vec![wrapped_block(
            300.0,
            100.0,
            &[&["Gesamtbetrag"], &["160,00"]],
        )])];
        assert_eq!(value(&pages, bt::INVOICE_TOTAL_AMOUNT_WITH_VAT), None);
    }

    #[test]
    fn a_name_takes_the_party_of_its_section_and_its_whole_cell() {
        let pages = [page(vec![
            block(50.0, 80.0, &["Name:", "Niemand"]),
            block(50.0, 100.0, &["Verkäufer"]),
            wrapped_block(
                300.0,
                120.0 - LINE_PITCH,
                &[&["MVM", "Musterhafter"], &["Versicherungsverein", "a.G."]],
            ),
            block(50.0, 120.0, &["Name:"]),
            block(50.0, 160.0, &["Abweichender", "Warenempfänger"]),
            block(50.0, 180.0, &["Name:", "Lager", "Nord"]),
            block(50.0, 200.0, &["Käufer/Leistungsempfänger:"]),
            block(50.0, 220.0, &["Name:", "Kunden", "AG"]),
        ])];
        assert_eq!(
            value(&pages, bt::SELLER_NAME).as_deref(),
            Some("MVM Musterhafter Versicherungsverein a.G.")
        );
        assert_eq!(value(&pages, bt::BUYER_NAME).as_deref(), Some("Kunden AG"));
    }

    #[test]
    fn the_name_of_the_party_delivered_to_is_not_the_buyer() {
        let pages = [page(vec![
            block(50.0, 100.0, &["Käufer:"]),
            block(50.0, 120.0, &["Abweichender", "Warenempfänger"]),
            block(50.0, 140.0, &["Name:", "Lager", "Nord"]),
        ])];
        assert_eq!(value(&pages, bt::BUYER_NAME), None);
    }

    #[test]
    fn the_heading_of_another_section_ends_that_of_a_party() {
        let pages = [page(vec![
            block(50.0, 100.0, &["Verkäufer"]),
            block(50.0, 120.0, &["Bankverbindung"]),
            block(50.0, 140.0, &["Name:", "Sparkasse", "Musterstadt"]),
        ])];
        assert_eq!(value(&pages, bt::SELLER_NAME), None);
    }

    #[test]
    fn a_name_beside_its_label_leaves_out_the_address_beside_other_labels() {
        let labels = wrapped_block(50.0, 120.0, &[&["Name:"], &["Straße:"], &["Ort:"]]);
        let values = wrapped_block(
            300.0,
            120.0,
            &[
                &["Muster", "GmbH"],
                &["Hauptstr.", "1"],
                &["12345", "Stadt"],
            ],
        );
        let pages = [page(vec![
            block(50.0, 100.0, &["Verkäufer"]),
            labels,
            values,
        ])];
        assert_eq!(
            value(&pages, bt::SELLER_NAME).as_deref(),
            Some("Muster GmbH")
        );
    }

    #[test]
    fn a_section_ends_at_a_gap_wider_than_between_its_lines() {
        let pages = [page(vec![
            block(50.0, 100.0, &["Käufer:"]),
            block(50.0, 100.0 + LINE_PITCH, &["Kunden", "AG"]),
            block(50.0, 200.0, &["USt-IdNr:", "DE136695976"]),
        ])];
        assert_eq!(value(&pages, bt::BUYER_VAT_IDENTIFIER), None);
        let close = [page(vec![
            block(50.0, 100.0, &["Käufer:"]),
            block(50.0, 100.0 + LINE_PITCH, &["USt-IdNr:", "DE136695976"]),
        ])];
        assert_eq!(
            value(&close, bt::BUYER_VAT_IDENTIFIER).as_deref(),
            Some("DE136695976")
        );
    }

    #[test]
    fn references_and_the_account_are_read() {
        let pages = [page(vec![
            block(
                50.0,
                100.0,
                &["Rechnung", "gemäß", "Bestellung", "Nr.", "2018-471331"],
            ),
            block(
                50.0,
                120.0,
                &["IBAN", ":", "DE02", "1203", "0000", "0000", "2020", "51"],
            ),
            block(50.0, 140.0, &["N°", "TVA", "client", "FR19787878784"]),
        ])];
        assert_eq!(
            value(&pages, bt::PURCHASE_ORDER_REFERENCE).as_deref(),
            Some("2018-471331")
        );
        assert_eq!(
            value(&pages, bt::BUYER_VAT_IDENTIFIER).as_deref(),
            Some("FR19787878784")
        );
        let found = draft(&pages);
        let account = found.values_of(bt::PAYMENT_ACCOUNT_IDENTIFIER).next();
        assert_eq!(
            account.map(|entry| entry.text.as_str()),
            Some("DE02120300000000202051")
        );
        let within = account.map(|entry| entry.within.clone());
        assert_eq!(
            within,
            Some(vec![doc2einvoice_model::Occurrence {
                group: bg::CREDIT_TRANSFER,
                index: 0
            }])
        );
    }

    /// The values of the account to transfer to and the tax number of the
    /// seller, as a footer prints them:
    ///
    /// | Printed                                         | Read                  |
    /// |-------------------------------------------------|-----------------------|
    /// | `Kontoinhaber:` `Max` `Mustermann` `BIC` `COBADEFFXXX` | BT-85, and BT-86 without a colon |
    /// | `St.-Nr.` `201/113/40209`                       | BT-32                 |
    /// | `Kontoname` `:` above a line `IBAN` `:` …       | no BT-85 (the line below is no name) |
    /// | `BIC` `COBADEFFXX` (ten characters)             | no BT-86              |
    /// | a BIC after a line that says the amount is debited | no BT-86 (the bank of the buyer) |
    #[test]
    fn the_values_of_a_footer_follow_their_table() {
        let footer = [page(vec![
            block(
                50.0,
                700.0,
                &["Kontoinhaber:", "Max", "Mustermann", "BIC", "COBADEFFXXX"],
            ),
            block(50.0, 720.0, &["St.-Nr.", "201/113/40209"]),
        ])];
        assert_eq!(
            value(&footer, bt::PAYMENT_ACCOUNT_NAME).as_deref(),
            Some("Max Mustermann")
        );
        assert_eq!(
            value(&footer, bt::PAYMENT_SERVICE_PROVIDER_IDENTIFIER).as_deref(),
            Some("COBADEFFXXX")
        );
        assert_eq!(
            value(&footer, bt::SELLER_TAX_REGISTRATION_IDENTIFIER).as_deref(),
            Some("201/113/40209")
        );
        let found = draft(&footer);
        for term in [
            bt::PAYMENT_ACCOUNT_NAME,
            bt::PAYMENT_SERVICE_PROVIDER_IDENTIFIER,
        ] {
            let within = found
                .values_of(term)
                .next()
                .map(|entry| entry.within.clone());
            assert_eq!(
                within,
                Some(vec![doc2einvoice_model::Occurrence {
                    group: bg::CREDIT_TRANSFER,
                    index: 0
                }]),
                "BT-{term}"
            );
        }

        let unnamed = [page(vec![
            block(50.0, 700.0, &["Kontoname", ":"]),
            block(50.0, 712.0, &["IBAN", ":", "DE02120300000000202051"]),
            block(50.0, 724.0, &["BIC", "COBADEFFXX"]),
        ])];
        assert_eq!(value(&unnamed, bt::PAYMENT_ACCOUNT_NAME), None);
        assert_eq!(
            value(&unnamed, bt::PAYMENT_SERVICE_PROVIDER_IDENTIFIER),
            None
        );

        let debited = [page(vec![
            block(50.0, 700.0, &["Der", "Betrag", "wird", "abgebucht", "von:"]),
            block(50.0, 712.0, &["BIC", "COBADEFFXXX"]),
        ])];
        assert_eq!(
            value(&debited, bt::PAYMENT_SERVICE_PROVIDER_IDENTIFIER),
            None
        );
    }

    #[test]
    fn a_line_above_the_heading_ends_its_section() {
        let pages = [page(vec![
            block(50.0, 300.0, &["Verkäufer"]),
            block(300.0, 100.0, &["USt-IdNr.:", "DE136695976"]),
        ])];
        assert_eq!(value(&pages, bt::SELLER_VAT_IDENTIFIER), None);
    }

    #[test]
    fn the_account_of_a_direct_debit_is_not_the_one_to_transfer_to() {
        let debit = [page(vec![
            block(50.0, 100.0, &["Der", "Betrag", "wird", "abgebucht", "von:"]),
            block(
                50.0,
                100.0 + LINE_PITCH,
                &["IBAN:", "DE02120300000000202051"],
            ),
        ])];
        assert_eq!(value(&debit, bt::PAYMENT_ACCOUNT_IDENTIFIER), None);
        // A statement that denies the debit leaves the account after it the
        // one to transfer to.
        let denied = [page(vec![
            block(
                50.0,
                100.0,
                &["Der", "Betrag", "wird", "nicht", "abgebucht."],
            ),
            block(
                50.0,
                100.0 + LINE_PITCH,
                &["IBAN:", "DE02120300000000202051"],
            ),
        ])];
        assert_eq!(
            value(&denied, bt::PAYMENT_ACCOUNT_IDENTIFIER).as_deref(),
            Some("DE02120300000000202051")
        );
        // A mandate mentioned above an account hides it, whoever's it is:
        // nothing tells the seller's from the one debited there.
        let mandate = [page(vec![
            block(50.0, 100.0, &["Mandatsreferenz:", "M-17"]),
            block(
                50.0,
                100.0 + LINE_PITCH,
                &["IBAN:", "DE02120300000000202051"],
            ),
        ])];
        assert_eq!(value(&mandate, bt::PAYMENT_ACCOUNT_IDENTIFIER), None);
        let buyer = [page(vec![
            block(50.0, 100.0, &["Käufer"]),
            block(
                50.0,
                100.0 + LINE_PITCH,
                &["IBAN:", "DE02120300000000202051"],
            ),
        ])];
        assert_eq!(value(&buyer, bt::PAYMENT_ACCOUNT_IDENTIFIER), None);
        let footer = [page(vec![block(
            50.0,
            100.0,
            &["IBAN:", "DE02120300000000202051"],
        )])];
        assert_eq!(
            value(&footer, bt::PAYMENT_ACCOUNT_IDENTIFIER).as_deref(),
            Some("DE02120300000000202051")
        );
    }

    #[test]
    fn a_direct_debit_only_offered_leaves_the_account_to_transfer_to() {
        for offer in [
            &["Zahlbar", "per", "Überweisung", "oder", "SEPA-Lastschrift"][..],
            &["Eine", "Lastschrift", "ist", "nicht", "möglich."],
        ] {
            let pages = [page(vec![
                block(50.0, 100.0, offer),
                block(
                    50.0,
                    100.0 + LINE_PITCH,
                    &["IBAN:", "DE02120300000000202051"],
                ),
            ])];
            assert_eq!(
                value(&pages, bt::PAYMENT_ACCOUNT_IDENTIFIER).as_deref(),
                Some("DE02120300000000202051"),
                "{offer:?}"
            );
        }
    }

    /// Millimetres as points, for places on a page given as DIN 5008 gives
    /// them.
    fn mm(millimetres: f64) -> f64 {
        millimetres * crate::address::POINTS_PER_MM
    }

    fn values(pages: &[PageLayout], terms: &[u16]) -> Vec<Option<String>> {
        terms.iter().map(|term| value(pages, *term)).collect()
    }

    #[test]
    fn an_address_in_the_section_of_a_party_is_read_without_its_labelled_lines() {
        let pages = [page(vec![wrapped_block(
            50.0,
            100.0,
            &[
                &["Verkäufer:"],
                &["Globale", "Nummer:", "4000001123452"],
                &["Lieferant", "GmbH"],
                &["Lieferantenstraße", "20"],
                &["DE", "99199", "Musterhausen"],
            ],
        )])];
        assert_eq!(
            values(
                &pages,
                &[
                    bt::SELLER_NAME,
                    SELLER_ADDRESS_LINES[0],
                    bt::SELLER_CITY,
                    bt::SELLER_POST_CODE
                ]
            ),
            [
                Some("Lieferant GmbH".to_owned()),
                Some("Lieferantenstraße 20".to_owned()),
                Some("Musterhausen".to_owned()),
                Some("99199".to_owned()),
            ]
        );
    }

    /// The seller of a section, the last line of whose address is `place`.
    fn seller_in(place: &[&str]) -> [PageLayout; 1] {
        [page(vec![wrapped_block(
            50.0,
            100.0,
            &[
                &["Verkäufer:"],
                &["Lieferant", "GmbH"],
                &["Lieferantenstraße", "20"],
                place,
            ],
        )])]
    }

    /// The country of an address that writes none, as the table of places
    /// tells it:
    ///
    /// | Last line of the address   | Country                               |
    /// |----------------------------|---------------------------------------|
    /// | `80333` `München`          | `DE`, worked out, at the postal code  |
    /// | `75001` `Paris`            | `FR`, worked out                      |
    /// | `FR` `75001` `Paris`       | `FR`, read (the address writes it)    |
    /// | `99199` `Musterhausen`     | none (the table does not hold it)     |
    #[test]
    fn the_country_of_a_place_the_table_holds_is_worked_out() {
        let country = |place: &[&str]| origins(&seller_in(place), bt::SELLER_COUNTRY_CODE);
        let worked_out = |text: &str| vec![(text.to_owned(), Origin::Derived)];
        assert_eq!(country(&["80333", "München"]), worked_out("DE"));
        assert_eq!(country(&["75001", "Paris"]), worked_out("FR"));
        assert_eq!(
            country(&["FR", "75001", "Paris"]),
            [("FR".to_owned(), Origin::Rule)]
        );
        assert_eq!(country(&["99199", "Musterhausen"]), []);
        let found = draft(&seller_in(&["80333", "München"]));
        let place = |term: u16| {
            found
                .values_of(term)
                .next()
                .and_then(|entry| entry.location)
        };
        assert!(place(bt::SELLER_COUNTRY_CODE).is_some());
        assert_eq!(place(bt::SELLER_COUNTRY_CODE), place(bt::SELLER_POST_CODE));
    }

    #[test]
    fn the_place_of_a_value_ends_where_the_value_does() {
        let width = |text: &str| text.chars().fold(0.0, |end, _| end + CHARACTER);
        for (printed, value) in [
            ("29.10.2015", "29.10.2015"),
            ("29.10.2015.", "29.10.2015"),
            ("29.10.2015,", "29.10.2015"),
        ] {
            let sentence = ["Bitte", "überweisen", "Sie", "bis", "zum", printed];
            let found = draft(&[page(vec![block(50.0, 100.0, &sentence)])]);
            let entry = found.values_of(bt::PAYMENT_DUE_DATE).next();
            assert_eq!(
                entry.map(|entry| entry.text.as_str()),
                Some("2015-10-29"),
                "{printed}"
            );
            let marked = entry
                .and_then(|entry| entry.location)
                .map(|at| at.right - at.left);
            assert_eq!(marked, Some(width(value)), "{printed}");
        }
    }

    #[test]
    fn the_country_before_a_postal_code_is_read_and_an_older_mark_of_it_worked_out() {
        let read = |text: &str| vec![(text.to_owned(), Origin::Rule)];
        let worked_out = |text: &str| vec![(text.to_owned(), Origin::Derived)];
        let as_code = seller_in(&["DE", "99199", "Musterhausen"]);
        assert_eq!(origins(&as_code, bt::SELLER_COUNTRY_CODE), read("DE"));
        assert_eq!(origins(&as_code, bt::SELLER_POST_CODE), read("99199"));
        let place = draft(&as_code)
            .values_of(bt::SELLER_COUNTRY_CODE)
            .next()
            .and_then(|entry| entry.location)
            .map(|at| (at.left, at.right));
        assert_eq!(place, Some((50.0, 50.0 + 2.0 * CHARACTER)));
        let joined = seller_in(&["DE-99199", "Musterhausen"]);
        assert_eq!(origins(&joined, bt::SELLER_COUNTRY_CODE), read("DE"));
        let older_mark = seller_in(&["D-99199", "Musterhausen"]);
        assert_eq!(
            origins(&older_mark, bt::SELLER_COUNTRY_CODE),
            worked_out("DE")
        );
        assert_eq!(origins(&older_mark, bt::SELLER_POST_CODE), read("99199"));
        let none = seller_in(&["99199", "Musterhausen"]);
        assert_eq!(origins(&none, bt::SELLER_COUNTRY_CODE), []);
        assert_eq!(origins(&none, bt::BUYER_COUNTRY_CODE), []);
        // The name of the country on the line below the place stands for
        // its code; written before the postal code, the code itself counts.
        let named = |place: &[&str], below: &[&str]| {
            [page(vec![wrapped_block(
                50.0,
                100.0,
                &[
                    &["Verkäufer:"],
                    &["Lieferant", "GmbH"],
                    &["Lieferantenstraße", "20"],
                    place,
                    below,
                ],
            )])]
        };
        let written_out = named(&["99199", "Musterhausen"], &["Deutschland"]);
        assert_eq!(
            origins(&written_out, bt::SELLER_COUNTRY_CODE),
            worked_out("DE")
        );
        assert_eq!(origins(&written_out, bt::SELLER_CITY), read("Musterhausen"));
        let both = named(&["FR", "75001", "Paris"], &["Deutschland"]);
        assert_eq!(origins(&both, bt::SELLER_COUNTRY_CODE), read("FR"));
        let no_country = named(&["99199", "Musterhausen"], &["Bayern"]);
        assert_eq!(origins(&no_country, bt::SELLER_COUNTRY_CODE), []);
    }

    #[test]
    fn the_kind_of_invoice_is_read_where_its_code_is_printed() {
        let kind = |title: &[&str]| {
            let pages = [page(vec![
                block(50.0, 80.0, &["phone", "(555)", "123456"]),
                block(50.0, 100.0, title),
            ])];
            origins(&pages, bt::INVOICE_TYPE_CODE)
        };
        let read = |text: &str| vec![(text.to_owned(), Origin::Rule)];
        assert_eq!(
            kind(&["Handelsrechnung", "(380)", "Nr.", "471102"]),
            read("380")
        );
        assert_eq!(
            kind(&["Rechnungskorrektur", "(384)", "Nr.", "RK21012345"]),
            read("384")
        );
        let worked_out = |text: &str| vec![(text.to_owned(), Origin::Derived)];
        assert_eq!(kind(&["Rechnung", "Nr.", "471102"]), worked_out("380"));
        assert_eq!(kind(&["Invoice", "FA-2017-0010"]), worked_out("380"));
        assert_eq!(kind(&["Gutschrift", "Nr.", "471102"]), []);
        assert_eq!(
            kind(&["Rechnung", "des", "Versicherers", "Nr.", "4711"]),
            []
        );
        // A plain title in another line than that of the number read is the
        // title of the invoice referred to.
        let referred = |title: &[&str], reference: &[&str]| {
            let pages = [page(vec![
                block(50.0, 100.0, title),
                block(50.0, 120.0, reference),
            ])];
            (
                value(&pages, bt::INVOICE_NUMBER),
                origins(&pages, bt::INVOICE_TYPE_CODE),
            )
        };
        assert_eq!(
            referred(&["Gutschrift", "Nr.", "2"], &["Rechnung", "Nr.", "1"]),
            (Some("2".to_owned()), Vec::new())
        );
        assert_eq!(
            referred(
                &["Stornorechnung", "Nr.", "5"],
                &["Rechnung", "Nr.", "4", "vom", "01.02.2026"]
            ),
            (Some("5".to_owned()), Vec::new())
        );
        assert_eq!(
            referred(
                &["Rechnungskorrektur", "Nr.", "RK1"],
                &["Rechnung", "471102"]
            ),
            (Some("RK1".to_owned()), Vec::new())
        );
        let printed_later = [page(vec![
            block(50.0, 100.0, &["Rechnung", "Nr.", "1"]),
            block(50.0, 120.0, &["Gutschrift", "(381)", "Nr.", "2"]),
        ])];
        assert_eq!(origins(&printed_later, bt::INVOICE_TYPE_CODE), read("381"));
        assert_eq!(kind(&["Bau", "(877)"]), []);
        let number = [page(vec![block(
            50.0,
            100.0,
            &["Handelsrechnung", "(380)", "Nr.", "471102"],
        )])];
        assert_eq!(
            value(&number, bt::INVOICE_NUMBER).as_deref(),
            Some("471102")
        );
    }

    #[test]
    fn more_than_two_lines_above_the_place_leave_name_and_lines_open() {
        let pages = [page(vec![wrapped_block(
            50.0,
            100.0,
            &[
                &["Käufer:"],
                &["Taxi-Gast", "AG"],
                &["Hans", "Mustermann"],
                &["Kundenstraße", "15"],
                &["69876", "Frankfurt"],
            ],
        )])];
        assert_eq!(
            values(&pages, &[bt::BUYER_NAME, BUYER_ADDRESS_LINES[0]]),
            [None, None]
        );
        assert_eq!(value(&pages, bt::BUYER_POST_CODE).as_deref(), Some("69876"));
    }

    /// An address whose lines leave lines empty between them, as older
    /// letters do above the postal code:
    ///
    /// | Where                         | Name and first line                 |
    /// |-------------------------------|-------------------------------------|
    /// | in the letter window          | both read                           |
    /// | under the heading of a party  | neither, nor the place below them: the gap ends the section |
    /// | in the window, below a line of the sender with a place of its own | both read (that line ends the address) |
    /// | in the window, below a line of the sender with a place the table does not hold | neither (too many lines for a name to be told) |
    /// | a name with a year, as `TSV 1860 München e.V.`, in the window or under a heading | both read |
    #[test]
    fn an_address_in_the_window_may_leave_lines_empty() {
        let spaced = |left: f64, top: f64| {
            vec![
                block(left, top, &["Theodor", "Est"]),
                block(left, top + 2.7 * FONT, &["Bahnstr.", "42"]),
                block(left, top + 6.3 * FONT, &["80333", "München"]),
            ]
        };
        let terms = [bt::BUYER_NAME, BUYER_ADDRESS_LINES[0], bt::BUYER_POST_CODE];
        let window = [page(spaced(mm(25.0), mm(60.0)))];
        assert_eq!(
            values(&window, &terms),
            [
                Some("Theodor Est".to_owned()),
                Some("Bahnstr. 42".to_owned()),
                Some("80333".to_owned()),
            ]
        );
        let mut headed = vec![block(300.0, 500.0, &["Käufer"])];
        headed.extend(spaced(300.0, 500.0 + 1.2 * FONT));
        assert_eq!(values(&[page(headed)], &terms), [None, None, None]);
        // A line of the sender above the address, without the separators
        // of a return address, is told by its own postal code and place.
        let mut below_sender = spaced(mm(25.0), mm(60.0));
        below_sender.push(block(
            mm(25.0),
            mm(60.0) - 2.7 * FONT,
            &["Muster", "GmbH,", "Hauptstr.", "1,", "80333", "München"],
        ));
        assert_eq!(
            values(&[page(below_sender)], &terms),
            [
                Some("Theodor Est".to_owned()),
                Some("Bahnstr. 42".to_owned()),
                Some("80333".to_owned()),
            ]
        );
        // The place of the sender is one the table does not hold: its line
        // counts with the address, which then has too many lines for a name
        // to be told. None is read; none is passed off as another.
        let mut below_unknown = spaced(mm(25.0), mm(60.0));
        below_unknown.push(block(
            mm(25.0),
            mm(60.0) - 2.7 * FONT,
            &["Muster", "GmbH,", "Hauptstr.", "1,", "12345", "Stadthausen"],
        ));
        assert_eq!(
            values(&[page(below_unknown)], &terms),
            [None, None, Some("80333".to_owned())]
        );
        // A year in a name is no postal code: the name stays the name, in
        // the window and under a heading.
        let club = |left: f64, top: f64| {
            vec![
                block(left, top, &["TSV", "1860", "München", "e.V."]),
                block(left, top + 1.2 * FONT, &["Bahnstr.", "42"]),
                block(left, top + 2.4 * FONT, &["88802", "Spielkreis"]),
            ]
        };
        let named = [
            Some("TSV 1860 München e.V.".to_owned()),
            Some("Bahnstr. 42".to_owned()),
            Some("88802".to_owned()),
        ];
        assert_eq!(values(&[page(club(mm(25.0), mm(60.0)))], &terms), named);
        let mut headed_club = vec![block(300.0, 500.0, &["Käufer"])];
        headed_club.extend(club(300.0, 500.0 + 1.2 * FONT));
        assert_eq!(values(&[page(headed_club)], &terms), named);
    }

    #[test]
    fn the_address_window_holds_the_buyer_and_the_return_address_the_seller() {
        let window = |top: f64, rows: &[&[&str]]| wrapped_block(mm(25.0), mm(top), rows);
        let pages = [page(vec![
            block(
                mm(25.0),
                mm(55.0),
                &[
                    "Muster",
                    "GmbH",
                    "·",
                    "Hauptstr.",
                    "1",
                    "·",
                    "80333",
                    "München",
                ],
            ),
            window(
                60.0,
                &[
                    &["Kunden", "AG"],
                    &["Bahnstr.", "42"],
                    &["88802", "Spielkreis"],
                ],
            ),
        ])];
        assert_eq!(
            values(
                &pages,
                &[
                    bt::BUYER_NAME,
                    BUYER_ADDRESS_LINES[0],
                    bt::BUYER_CITY,
                    bt::BUYER_POST_CODE
                ]
            ),
            [
                Some("Kunden AG".to_owned()),
                Some("Bahnstr. 42".to_owned()),
                Some("Spielkreis".to_owned()),
                Some("88802".to_owned()),
            ]
        );
        assert_eq!(
            values(
                &pages,
                &[
                    bt::SELLER_NAME,
                    SELLER_ADDRESS_LINES[0],
                    bt::SELLER_CITY,
                    bt::SELLER_POST_CODE
                ]
            ),
            [
                Some("Muster GmbH".to_owned()),
                Some("Hauptstr. 1".to_owned()),
                Some("München".to_owned()),
                Some("80333".to_owned()),
            ]
        );
    }

    #[test]
    fn a_return_address_needs_a_place_geonames_knows() {
        let pages = [page(vec![block(
            mm(25.0),
            mm(50.0),
            &[
                "Muster",
                "GmbH",
                "·",
                "Ecke",
                "12",
                "·",
                "12345",
                "Stadthausen",
            ],
        )])];
        assert_eq!(value(&pages, bt::SELLER_NAME), None);
    }

    #[test]
    fn a_labelled_name_makes_the_lines_above_the_place_lines_of_the_address() {
        let pages = [page(vec![
            block(50.0, 100.0, &["Verkäufer"]),
            block(50.0, 100.0 + LINE_PITCH, &["Name:"]),
            block(300.0, 100.0 + LINE_PITCH, &["MUSTERLIEFERANT", "GMBH"]),
            block(50.0, 100.0 + 2.0 * LINE_PITCH, &["Anschrift:"]),
            block(300.0, 100.0 + 2.0 * LINE_PITCH, &["BAHNHOFSTRASSE", "99"]),
            block(300.0, 100.0 + 3.0 * LINE_PITCH, &["Hof", "3"]),
            block(
                300.0,
                100.0 + 4.0 * LINE_PITCH,
                &["DE", "99199", "MUSTERHAUSEN"],
            ),
        ])];
        assert_eq!(
            values(
                &pages,
                &[
                    bt::SELLER_NAME,
                    SELLER_ADDRESS_LINES[0],
                    SELLER_ADDRESS_LINES[1]
                ]
            ),
            [
                Some("MUSTERLIEFERANT GMBH".to_owned()),
                Some("BAHNHOFSTRASSE 99".to_owned()),
                Some("Hof 3".to_owned()),
            ]
        );
    }

    /// A window address of a letter: a name, a street and a place, from the
    /// top at `top` millimetres.
    fn window_address(top: f64) -> Block {
        wrapped_block(
            mm(25.0),
            mm(top),
            &[
                &["Kunden", "AG"],
                &["Bahnstr.", "42"],
                &["88802", "Spielkreis"],
            ],
        )
    }

    #[test]
    fn the_information_block_beside_the_window_leaves_its_address_whole() {
        let pages = [page(vec![
            window_address(60.0),
            block(mm(130.0), mm(60.0), &["Kundennummer:", "4711"]),
        ])];
        assert_eq!(value(&pages, bt::BUYER_NAME).as_deref(), Some("Kunden AG"));
        assert_eq!(
            value(&pages, BUYER_ADDRESS_LINES[0]).as_deref(),
            Some("Bahnstr. 42")
        );
    }

    #[test]
    fn a_letterhead_above_the_address_zone_is_not_the_buyer() {
        let letterhead = wrapped_block(
            mm(25.0),
            mm(20.0),
            &[
                &["Muster", "GmbH"],
                &["Hauptstr.", "1"],
                &["80333", "München"],
            ],
        );
        let pages = [page(vec![letterhead, window_address(60.0)])];
        assert_eq!(value(&pages, bt::BUYER_NAME).as_deref(), Some("Kunden AG"));
    }

    #[test]
    fn a_return_address_ends_where_the_window_ends() {
        let pages = [page(vec![
            block(
                mm(25.0),
                mm(55.0),
                &["Muster", "GmbH", "·", "80333", "München"],
            ),
            block(mm(140.0), mm(55.0), &["Datum:", "21.11.2026"]),
        ])];
        assert_eq!(value(&pages, bt::SELLER_CITY).as_deref(), Some("München"));
    }

    /// A line of a sender, parted by hyphens, from `left` on `baseline`.
    fn sender_line(left: f64, baseline: f64, place: &[&str]) -> Block {
        let mut texts = vec!["Au", "bon", "moulin", "-", "1", "rue", "du", "Stade", "-"];
        texts.extend(place);
        block(left, baseline, &texts)
    }

    const SELLER_ADDRESS: [u16; 5] = [
        bt::SELLER_NAME,
        SELLER_ADDRESS_LINES[0],
        bt::SELLER_POST_CODE,
        bt::SELLER_CITY,
        bt::SELLER_COUNTRY_CODE,
    ];

    #[test]
    fn a_line_of_the_letterhead_parted_by_hyphens_is_the_address_of_the_seller() {
        let title = || block(50.0, mm(40.0), &["Facture", "FA-2017-0010"]);
        let letterhead = [page(vec![
            sender_line(mm(40.0), mm(13.0), &["75001", "Paris", "-", "France"]),
            block(
                mm(40.0),
                mm(17.0),
                &["+33", "4", "50", "44", "-", "www.example.org"],
            ),
            title(),
        ])];
        assert_eq!(
            values(&letterhead, &SELLER_ADDRESS),
            [
                Some("Au bon moulin".to_owned()),
                Some("1 rue du Stade".to_owned()),
                Some("75001".to_owned()),
                Some("Paris".to_owned()),
                Some("FR".to_owned()),
            ]
        );
        assert_eq!(
            origins(&letterhead, bt::SELLER_COUNTRY_CODE),
            [("FR".to_owned(), Origin::Derived)]
        );
        // A place the table of places does not know makes no address.
        let unknown = [page(vec![
            sender_line(mm(40.0), mm(13.0), &["12345", "Stadthausen"]),
            title(),
        ])];
        assert_eq!(value(&unknown, bt::SELLER_NAME), None);
        // Below the first labelled line the line stands in no letterhead.
        let footer = [page(vec![
            title(),
            sender_line(mm(40.0), mm(280.0), &["75001", "Paris"]),
        ])];
        assert_eq!(value(&footer, bt::SELLER_NAME), None);
        // A line that starts with the place has no name before it: it ends
        // an address set below each other, as that of the recipient.
        let place_first = [page(vec![
            block(mm(40.0), mm(13.0), &["75001", "Paris", "-", "France"]),
            title(),
        ])];
        assert_eq!(
            values(&place_first, &SELLER_ADDRESS),
            [None, None, None, None, None]
        );
        // Nor on a page on which nothing is labelled.
        let alone = [page(vec![sender_line(
            mm(40.0),
            mm(13.0),
            &["75001", "Paris"],
        )])];
        assert_eq!(value(&alone, bt::SELLER_NAME), None);
    }

    #[test]
    fn an_address_beside_that_of_a_section_in_its_own_column_is_the_buyer() {
        let delivery = wrapped_block(
            mm(13.0),
            mm(47.0),
            &[
                &["Adresse", "de", "livraison"],
                &["Ma", "jolie", "boutique"],
                &["35", "rue", "de", "la", "République"],
                &["69001", "Lyon"],
            ],
        );
        // The lines of the address beside stand between those of the section.
        let beside = |rows: &[&[&str]]| wrapped_block(mm(115.0), mm(47.0) + LINE_PITCH / 2.0, rows);
        let pages = [page(vec![
            delivery.clone(),
            beside(&[
                &["Ma", "jolie", "boutique"],
                &["35", "rue", "de", "la", "République"],
                &["69001", "Lyon"],
                &["France"],
            ]),
        ])];
        assert_eq!(
            values(
                &pages,
                &[
                    bt::BUYER_NAME,
                    BUYER_ADDRESS_LINES[0],
                    bt::BUYER_POST_CODE,
                    bt::BUYER_CITY,
                    bt::BUYER_COUNTRY_CODE
                ]
            ),
            [
                Some("Ma jolie boutique".to_owned()),
                Some("35 rue de la République".to_owned()),
                Some("69001".to_owned()),
                Some("Lyon".to_owned()),
                Some("FR".to_owned()),
            ]
        );
        let place = draft(&pages)
            .values_of(bt::BUYER_CITY)
            .next()
            .and_then(|entry| entry.location)
            .map(|at| at.left);
        assert_eq!(place, Some(mm(115.0) + CHARACTER * 5.0 + GAP));
        // What only looks like a postal code and a place beside a section is
        // no address: the table of places does not know it.
        let no_address = [page(vec![
            delivery.clone(),
            beside(&[&["Auftrag"], &["2026", "Lieferung"]]),
        ])];
        assert_eq!(
            values(
                &no_address,
                &[bt::BUYER_NAME, bt::BUYER_POST_CODE, bt::BUYER_CITY]
            ),
            [None, None, None]
        );
        let abroad = [page(vec![
            delivery.clone(),
            beside(&[&["Me", "gusta", "olive"], &["41700", "Dos", "Hermanas"]]),
        ])];
        assert_eq!(value(&abroad, bt::BUYER_CITY), None);
        // Under another name the address beside is not that of the party
        // delivered to, and nothing says whose it is.
        let another = [page(vec![
            delivery.clone(),
            beside(&[
                &["Banque", "du", "Sud"],
                &["1", "rue", "du", "Stade"],
                &["75001", "Paris"],
            ]),
        ])];
        assert_eq!(value(&another, bt::BUYER_CITY), None);
        // Nor beside the address of another party than the one delivered to.
        let seller = [page(vec![
            wrapped_block(
                mm(13.0),
                mm(47.0),
                &[
                    &["Verkäufer:"],
                    &["Ma", "jolie", "boutique"],
                    &["35", "rue", "de", "la", "République"],
                    &["69001", "Lyon"],
                ],
            ),
            beside(&[
                &["Ma", "jolie", "boutique"],
                &["35", "rue", "de", "la", "République"],
                &["69001", "Lyon"],
            ]),
        ])];
        assert_eq!(value(&seller, bt::BUYER_CITY), None);
        assert_eq!(value(&seller, bt::SELLER_CITY).as_deref(), Some("Lyon"));
        // The address under the heading alone is that of the delivery, not
        // of the buyer.
        let alone = [page(vec![delivery])];
        assert_eq!(value(&alone, bt::BUYER_CITY), None);
    }

    #[test]
    fn separators_in_the_footer_are_no_return_address() {
        let pages = [page(vec![block(
            mm(25.0),
            mm(280.0),
            &[
                "Muster",
                "GmbH",
                "·",
                "Hauptstr.",
                "1",
                "·",
                "80333",
                "München",
            ],
        )])];
        assert_eq!(value(&pages, bt::SELLER_NAME), None);
    }

    #[test]
    fn a_note_above_the_window_address_is_not_part_of_it() {
        let pages = [page(vec![
            block(mm(25.0), mm(58.0), &["Persönlich"]),
            window_address(58.0 + LINE_PITCH / crate::address::POINTS_PER_MM),
        ])];
        assert_eq!(value(&pages, bt::BUYER_NAME).as_deref(), Some("Kunden AG"));
        assert_eq!(
            value(&pages, BUYER_ADDRESS_LINES[0]).as_deref(),
            Some("Bahnstr. 42")
        );
    }

    #[test]
    fn a_firm_whose_name_begins_like_a_note_is_the_name() {
        let pages = [page(vec![wrapped_block(
            mm(25.0),
            mm(60.0),
            &[
                &["Personal", "Partner", "GmbH"],
                &["Bahnstr.", "42"],
                &["88802", "Spielkreis"],
            ],
        )])];
        assert_eq!(
            value(&pages, bt::BUYER_NAME).as_deref(),
            Some("Personal Partner GmbH")
        );
        assert_eq!(
            value(&pages, BUYER_ADDRESS_LINES[0]).as_deref(),
            Some("Bahnstr. 42")
        );
    }

    #[test]
    fn a_heading_without_a_colon_is_not_the_name() {
        let pages = [page(vec![wrapped_block(
            50.0,
            100.0,
            &[
                &["Verkäufer"],
                &["Lieferant", "GmbH"],
                &["Hauptstr.", "1"],
                &["80333", "München"],
            ],
        )])];
        assert_eq!(
            value(&pages, bt::SELLER_NAME).as_deref(),
            Some("Lieferant GmbH")
        );
    }

    #[test]
    fn a_party_takes_its_address_from_one_place_only() {
        let section = wrapped_block(
            50.0,
            mm(150.0),
            &[&["Käufer"], &["Kunden", "AG"], &["80333", "München"]],
        );
        let pages = [page(vec![window_address(60.0), section])];
        assert_eq!(value(&pages, bt::BUYER_NAME).as_deref(), Some("Kunden AG"));
        assert_eq!(value(&pages, bt::BUYER_CITY).as_deref(), Some("München"));
        assert_eq!(value(&pages, BUYER_ADDRESS_LINES[0]), None);
    }

    #[test]
    fn a_section_ends_with_its_page() {
        let pages = [
            page(vec![block(50.0, 100.0, &["Verkäufer"])]),
            page(vec![block(50.0, 100.0, &["Name:", "Kunden", "AG"])]),
        ];
        assert_eq!(value(&pages, bt::SELLER_NAME), None);
    }

    #[test]
    fn the_due_date_is_read_and_a_discount_date_is_not() {
        let pages = [page(vec![
            block(
                50.0,
                100.0,
                &["Zahlbar", "mit", "2%", "Skonto", "bis", "14.12.2025"],
            ),
            block(
                50.0,
                120.0,
                &["Zahlbar", "ohne", "Abschlag", "bis", "31.12.2025"],
            ),
            block(
                50.0,
                140.0,
                &["Liefer-", "und", "Leistungsdatum:", "05.08.2026"],
            ),
        ])];
        assert_eq!(
            value(&pages, bt::PAYMENT_DUE_DATE).as_deref(),
            Some("2025-12-31")
        );
        assert_eq!(
            value(&pages, bt::ACTUAL_DELIVERY_DATE).as_deref(),
            Some("2026-08-05")
        );
        let column = [page(vec![
            block(226.0, 100.0, &["Fälligkeit"]),
            block(226.0, 100.0 + LINE_PITCH, &["04.04.2026"]),
        ])];
        assert_eq!(
            value(&column, bt::PAYMENT_DUE_DATE).as_deref(),
            Some("2026-04-04")
        );
    }

    #[test]
    fn a_colon_standing_alone_is_passed_over() {
        let pages = [page(vec![
            block(50.0, 100.0, &["Währung"]),
            block(300.0, 100.0, &[":", "EUR"]),
            block(50.0, 120.0, &["Rechnungsnummer", ":", "RE-17"]),
        ])];
        assert_eq!(
            value(&pages, bt::INVOICE_CURRENCY_CODE).as_deref(),
            Some("EUR")
        );
        assert_eq!(value(&pages, bt::INVOICE_NUMBER).as_deref(), Some("RE-17"));
    }

    #[test]
    fn a_header_value_may_stand_below_its_label_but_a_total_not() {
        let pages = [page(vec![
            block(50.0, 100.0, &["Rechnungsdatum"]),
            block(52.0, 112.0, &["16.09.2026"]),
            block(300.0, 100.0, &["Steuerbetrag"]),
            block(300.0, 112.0, &["11,20"]),
        ])];
        assert_eq!(
            value(&pages, bt::INVOICE_ISSUE_DATE).as_deref(),
            Some("2026-09-16")
        );
        assert_eq!(value(&pages, bt::INVOICE_TOTAL_VAT_AMOUNT), None);
    }

    #[test]
    fn the_date_in_the_line_of_the_number_counts_first() {
        let pages = [page(vec![
            block(50.0, 50.0, &["Version", "2.7", "vom", "06.05.2026"]),
            block(50.0, 80.0, &["Datum:", "01.01.2026"]),
            block(
                50.0,
                100.0,
                &[
                    "Handelsrechnung",
                    "(380)",
                    "Nr.",
                    "471102",
                    "vom",
                    "16.09.2026",
                ],
            ),
        ])];
        assert_eq!(value(&pages, bt::INVOICE_NUMBER).as_deref(), Some("471102"));
        assert_eq!(
            value(&pages, bt::INVOICE_ISSUE_DATE).as_deref(),
            Some("2026-09-16")
        );
    }

    #[test]
    fn a_header_label_with_other_words_after_it_does_not_look_further() {
        let pages = [page(vec![
            block(50.0, 100.0, &["Rechnung", "gemäß", "Bestellung"]),
            block(300.0, 100.0, &["4.284,00"]),
        ])];
        assert_eq!(value(&pages, bt::INVOICE_NUMBER), None);
    }

    #[test]
    fn the_last_total_counts_and_longer_labels_keep_their_words() {
        let pages = [page(vec![
            block(50.0, 100.0, &["Gesamtbetrag", "der", "Zuschläge:", "5,00"]),
            block(50.0, 120.0, &["Gesamtbetrag:", "100,00"]),
            block(50.0, 140.0, &["Gesamtbetrag:", "571,04", "€"]),
            block(50.0, 160.0, &["Zahlbetrag", "EUR", "571,04"]),
        ])];
        assert_eq!(
            value(&pages, bt::INVOICE_TOTAL_AMOUNT_WITH_VAT).as_deref(),
            Some("571.04")
        );
        assert_eq!(
            value(&pages, bt::AMOUNT_DUE_FOR_PAYMENT).as_deref(),
            Some("571.04")
        );
    }

    #[test]
    fn a_label_that_does_not_count_where_it_stands_is_an_ordinary_word() {
        let pages = [page(vec![block(
            50.0,
            100.0,
            &["Facture", "du", "16/11/2017", "N°", "FA-2017-1"],
        )])];
        assert_eq!(
            value(&pages, bt::INVOICE_NUMBER).as_deref(),
            Some("FA-2017-1")
        );
    }

    #[test]
    fn a_number_named_for_another_term_is_not_the_invoice_number() {
        let pages = [page(vec![block(
            50.0,
            100.0,
            &["Rechnung", "Kunden", "Nr.", "4711"],
        )])];
        assert_eq!(value(&pages, bt::INVOICE_NUMBER), None);
    }

    #[test]
    fn a_specific_date_label_counts_before_a_general_one() {
        let ordered = [page(vec![
            block(50.0, 100.0, &["Order", "Date:", "01.01.2026"]),
            block(50.0, 120.0, &["Invoice", "Date:", "02.01.2026"]),
        ])];
        assert_eq!(
            value(&ordered, bt::INVOICE_ISSUE_DATE).as_deref(),
            Some("2026-01-02")
        );
        let general_first = [page(vec![
            block(50.0, 100.0, &["Datum:", "01.01.2026"]),
            block(50.0, 120.0, &["Rechnungsdatum:", "02.01.2026"]),
        ])];
        assert_eq!(
            value(&general_first, bt::INVOICE_ISSUE_DATE).as_deref(),
            Some("2026-01-02")
        );
        let only_general = [page(vec![block(50.0, 100.0, &["Datum:", "01.01.2026"])])];
        assert_eq!(
            value(&only_general, bt::INVOICE_ISSUE_DATE).as_deref(),
            Some("2026-01-01")
        );
    }

    #[test]
    fn a_total_has_at_most_two_decimal_places() {
        let pages = [page(vec![block(
            50.0,
            100.0,
            &["Gesamtbetrag:", "1234,567"],
        )])];
        assert_eq!(value(&pages, bt::INVOICE_TOTAL_AMOUNT_WITH_VAT), None);
    }

    #[test]
    fn a_rate_before_a_total_is_passed_over() {
        let pages = [page(vec![block(
            50.0,
            100.0,
            &["Steuerbetrag", "19", "%", "11,20"],
        )])];
        assert_eq!(
            value(&pages, bt::INVOICE_TOTAL_VAT_AMOUNT).as_deref(),
            Some("11.2")
        );
    }

    #[test]
    fn an_unlabelled_currency_is_taken_from_the_marks_of_amounts_if_they_agree() {
        let euro = [page(vec![block(50.0, 100.0, &["Summe", "571,04", "€"])])];
        assert_eq!(
            value(&euro, bt::INVOICE_CURRENCY_CODE).as_deref(),
            Some("EUR")
        );
        let joined = [page(vec![block(50.0, 100.0, &["Summe", "€571,04,"])])];
        let width = draft(&joined)
            .values_of(bt::INVOICE_CURRENCY_CODE)
            .next()
            .and_then(|entry| entry.location)
            .map(|at| at.right - at.left);
        assert_eq!(width, Some(7.0 * CHARACTER), "without the comma");
        let mixed = [page(vec![
            block(50.0, 100.0, &["571,04", "€"]),
            block(50.0, 120.0, &["CHF", "12,00"]),
        ])];
        assert_eq!(value(&mixed, bt::INVOICE_CURRENCY_CODE), None);
        let register = [page(vec![block(50.0, 100.0, &["HRB", "372876"])])];
        assert_eq!(value(&register, bt::INVOICE_CURRENCY_CODE), None);
        let no_currency = [page(vec![block(50.0, 100.0, &["VAT", "19,00"])])];
        assert_eq!(value(&no_currency, bt::INVOICE_CURRENCY_CODE), None);
    }
}
