// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The values an e-invoice holds for each business term, as the reader of the
//! program takes them into a draft, each in the occurrence of the repeated
//! group it stands in.
//!
//! Only the outermost repeated group counts: a discount of the second line
//! stands in the second line, whichever discount of that line it is. The
//! values within one occurrence are compared as one set. A value the invoice
//! states twice for a term that stands there once, as the base quantity of both
//! prices, is one; an attached file (BT-125) is none.

use std::collections::BTreeMap;

use doc2einvoice_model::{Occurrence, bt};
use doc2einvoice_syntax::ReadInvoice;

/// Where a value stands: its business term, and the occurrence of the
/// outermost repeated group it stands in, if it stands in one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    pub term: u16,
    pub occurrence: Option<Occurrence>,
}

/// The values at each place that has any, a run of white space as one space:
/// how a text is broken into lines is not compared. The specification (BT-24)
/// is one of them, though a draft does not hold it.
pub fn values(read: &ReadInvoice) -> BTreeMap<Place, Vec<String>> {
    let specification = read
        .specification
        .iter()
        .map(|text| (bt::SPECIFICATION_IDENTIFIER, None, text));
    let entries = read
        .draft
        .entries
        .iter()
        .map(|entry| (entry.term, entry.within.first().copied(), &entry.text));
    let mut values: BTreeMap<Place, Vec<String>> = BTreeMap::new();
    for (term, occurrence, text) in specification.chain(entries) {
        values
            .entry(Place { term, occurrence })
            .or_default()
            .push(text.split_whitespace().collect::<Vec<_>>().join(" "));
    }
    values
}

#[cfg(test)]
mod tests {
    use doc2einvoice_model::{Occurrence, Origin, bg, bt};
    use doc2einvoice_syntax::read_invoice;

    use super::{Place, values};

    const INVOICE: &str = r#"<rsm:CrossIndustryInvoice
        xmlns:rsm="urn:un:unece:uncefact:data:standard:CrossIndustryInvoice:100"
        xmlns:ram="urn:un:unece:uncefact:data:standard:ReusableAggregateBusinessInformationEntity:100">
      <rsm:ExchangedDocumentContext><ram:GuidelineSpecifiedDocumentContextParameter>
        <ram:ID>urn:cen.eu:en16931:2017</ram:ID>
      </ram:GuidelineSpecifiedDocumentContextParameter></rsm:ExchangedDocumentContext>
      <rsm:SupplyChainTradeTransaction>
        <ram:IncludedSupplyChainTradeLineItem><ram:SpecifiedTradeProduct>
          <ram:Name>Apfel,
            rot</ram:Name>
        </ram:SpecifiedTradeProduct></ram:IncludedSupplyChainTradeLineItem>
        <ram:IncludedSupplyChainTradeLineItem><ram:SpecifiedTradeProduct>
          <ram:ApplicableProductCharacteristic><ram:Description>Farbe</ram:Description>
          </ram:ApplicableProductCharacteristic>
          <ram:ApplicableProductCharacteristic><ram:Description>Größe</ram:Description>
          </ram:ApplicableProductCharacteristic>
        </ram:SpecifiedTradeProduct></ram:IncludedSupplyChainTradeLineItem>
      </rsm:SupplyChainTradeTransaction>
    </rsm:CrossIndustryInvoice>"#;

    #[test]
    fn values_stand_in_their_outermost_group() {
        let read =
            read_invoice(INVOICE, Origin::Rule).unwrap_or_else(|error| unreachable!("{error}"));
        let values = values(&read);
        let at = |term, line: Option<usize>| {
            let occurrence = line.map(|index| Occurrence {
                group: bg::LINE,
                index,
            });
            values.get(&Place { term, occurrence }).cloned()
        };
        let texts = |texts: &[&str]| Some(texts.iter().map(|text| (*text).to_owned()).collect());
        assert_eq!(
            at(bt::SPECIFICATION_IDENTIFIER, None),
            texts(&["urn:cen.eu:en16931:2017"])
        );
        assert_eq!(at(bt::ITEM_NAME, Some(0)), texts(&["Apfel, rot"]));
        assert_eq!(
            at(bt::ITEM_ATTRIBUTE_NAME, Some(1)),
            texts(&["Farbe", "Größe"])
        );
        assert_eq!(values.len(), 3);
    }
}
