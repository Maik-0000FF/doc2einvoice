// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! Every place a finding names leads to the line of that very element, for the
//! rules and for the XML Schema, on the documents of the corpus. The element is
//! looked up a second time by another parser, which counts for itself.

mod support;

use doc2einvoice_validation::{RuleSet, Syntax, XmlLines, XmlSchemaInfo};
use support::{Expected, Fault, Located};

/// Where in the document the element a location names begins.
/// A step with a prefix names it as the document writes it.
fn beginning(document: &roxmltree::Document<'_>, location: &str) -> Option<usize> {
    let mut node = document.root();
    for step in location.split('/').skip(1) {
        if step.is_empty() || step.starts_with('@') || step.starts_with("node()") {
            break;
        }
        let (name, rest) = step.split_once('[')?;
        let number: usize = rest.trim_end_matches(']').parse().ok()?;
        node = node
            .children()
            .filter(roxmltree::Node::is_element)
            .find(|child| {
                let written = &document.input_text()[child.range().start + 1..];
                let named = if name.contains(':') {
                    written.starts_with(name)
                } else {
                    child.tag_name().name() == name
                };
                named
                    && child
                        .prev_siblings()
                        .filter(|other| other.is_element() && other.tag_name() == child.tag_name())
                        .count()
                        == number
            })?;
    }
    if node.is_root() {
        node = document.root_element();
    }
    Some(node.range().start)
}

/// Follows every location to its line, and answers how many there were.
fn follow<'a>(xml: &str, locations: impl Iterator<Item = &'a str>, name: &str) -> usize {
    let mut locations = locations.peekable();
    if locations.peek().is_none() {
        return 0;
    }
    let Ok(document) = roxmltree::Document::parse(xml) else {
        unreachable!("{name} is well-formed")
    };
    let Ok(lines) = XmlLines::of(xml) else {
        unreachable!("{name} is cut into lines")
    };
    let mut followed = 0;
    for location in locations {
        let place = lines.place(location);
        assert!(place.is_some_and(|place| place.exact), "{name} {location}");
        assert_eq!(
            place.map(|place| lines.begins_at(&lines.lines()[place.line])),
            beginning(&document, location),
            "{name} {location}"
        );
        followed += 1;
    }
    followed
}

#[test]
fn every_finding_of_the_rules_leads_to_its_line() -> Result<(), Fault> {
    let mut followed = 0;
    for rule_set in RuleSet::ALL {
        let info = rule_set.info();
        let expected = support::expected_results(info.key)?;
        for case in support::cases(info.syntax)? {
            if let Some(Expected::Reference(found)) = expected.get(&case.name) {
                let locations = found.iter().map(|Located(_, location)| location.as_str());
                followed += follow(&case.xml, locations, &case.name);
            }
        }
    }
    assert!(followed > 0);
    Ok(())
}

#[test]
fn every_finding_of_the_schema_leads_to_its_line() -> Result<(), Fault> {
    let mut followed = 0;
    for syntax in Syntax::ALL {
        let schema = XmlSchemaInfo::of(syntax).compile()?;
        for case in support::schema_cases(syntax)? {
            let found = schema.validate(&case.xml)?;
            let locations = found.iter().map(|finding| finding.location.as_str());
            followed += follow(&case.xml, locations, &case.name);
        }
    }
    assert!(followed > 0);
    Ok(())
}
