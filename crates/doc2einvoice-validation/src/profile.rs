// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a document is validated as.

use crate::rule_set::RuleSet;
use crate::syntax::Syntax;

/// The specification a document is validated against.
///
/// A profile decides which rule sets apply. Supporting a further specification
/// means adding a variant here and its rule sets in [`Profile::rule_sets`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Profile {
    /// The European standard EN 16931 on its own.
    En16931,
    /// The German XRechnung: EN 16931 and the additional XRechnung rules.
    XRechnung,
}

impl Profile {
    /// Every profile, the one place they are listed.
    pub const ALL: [Self; 2] = [Self::En16931, Self::XRechnung];

    /// The rule sets a document of the given syntax must satisfy, in the order
    /// they are applied.
    #[must_use]
    pub fn rule_sets(self, syntax: Syntax) -> &'static [RuleSet] {
        match (self, syntax) {
            (Self::En16931, Syntax::Ubl) => &[RuleSet::En16931Ubl],
            (Self::En16931, Syntax::Cii) => &[RuleSet::En16931Cii],
            (Self::XRechnung, Syntax::Ubl) => &[RuleSet::En16931Ubl, RuleSet::XRechnungUbl],
            (Self::XRechnung, Syntax::Cii) => &[RuleSet::En16931Cii, RuleSet::XRechnungCii],
        }
    }
}

/// The specification identifier (BT-24) of EN 16931 itself, without anything
/// added.
pub const EN16931_IDENTIFIER: &str = "urn:cen.eu:en16931:2017";

/// The specification identifier (BT-24) of the XRechnung whose rules are
/// bundled: `XR-CIUS-ID` of its rule sets, for the version they name. Rule
/// BR-DE-21 asks an XRechnung for it.
pub const XRECHNUNG_IDENTIFIER: &str =
    "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0";

/// The business process (BT-23) of a plain invoice in the Peppol network.
/// The XRechnung rules ask that an invoice name a business process
/// (PEPPOL-EN16931-R001) and set none; this is the one the program gives.
pub const PEPPOL_BILLING_PROCESS: &str = "urn:fdc:peppol.eu:2017:poacc:billing:01:1.0";

impl Profile {
    /// The specification identifier (BT-24) an invoice written for this
    /// profile states.
    #[must_use]
    pub const fn specification_identifier(self) -> &'static str {
        match self {
            Self::En16931 => EN16931_IDENTIFIER,
            Self::XRechnung => XRECHNUNG_IDENTIFIER,
        }
    }

    /// The business process (BT-23) an invoice written for this profile
    /// states, where the profile gives one. Without one, the business process
    /// is a value of the invoice like any other.
    #[must_use]
    pub const fn business_process(self) -> Option<&'static str> {
        match self {
            Self::En16931 => None,
            Self::XRechnung => Some(PEPPOL_BILLING_PROCESS),
        }
    }

    /// Whether validating as this profile applies every rule set that
    /// validating as the other one would, in every syntax.
    #[must_use]
    pub fn applies_the_rules_of(self, other: Self) -> bool {
        Syntax::ALL.into_iter().all(|syntax| {
            other
                .rule_sets(syntax)
                .iter()
                .all(|rule_set| self.rule_sets(syntax).contains(rule_set))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{EN16931_IDENTIFIER, PEPPOL_BILLING_PROCESS, Profile, XRECHNUNG_IDENTIFIER};
    use crate::rule_set::XRECHNUNG_COMMON_FILE;
    use crate::syntax::Syntax;

    #[test]
    fn xrechnung_applies_the_rules_of_the_standard_and_not_the_other_way_round() {
        assert!(Profile::XRechnung.applies_the_rules_of(Profile::En16931));
        assert!(!Profile::En16931.applies_the_rules_of(Profile::XRechnung));
        for profile in Profile::ALL {
            assert!(profile.applies_the_rules_of(profile));
        }
    }

    #[test]
    fn every_rule_set_of_a_profile_validates_the_syntax_of_the_document() {
        for profile in Profile::ALL {
            for syntax in Syntax::ALL {
                for rule_set in profile.rule_sets(syntax) {
                    assert_eq!(rule_set.info().syntax, syntax, "{profile:?} {rule_set:?}");
                }
            }
        }
    }

    #[test]
    fn xrechnung_includes_the_rules_of_the_standard() {
        for syntax in Syntax::ALL {
            let standard = Profile::En16931.rule_sets(syntax);

            assert!(Profile::XRechnung.rule_sets(syntax).starts_with(standard));
        }
    }

    #[test]
    fn the_identifier_of_xrechnung_is_the_one_its_bundled_rules_ask_for() {
        // `common.sch` builds `XR-CIUS-ID` from this head and its version.
        const HEAD: &str = "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_";
        let rules = XRECHNUNG_COMMON_FILE.text;
        let version = rules
            .split_once(r#"<let name="XR-MAJOR-MINOR-VERSION" value="'"#)
            .and_then(|(_, rest)| rest.split_once('\''))
            .map(|(version, _)| version);

        assert!(rules.contains(&format!("concat('{HEAD}', $XR-MAJOR-MINOR-VERSION )")));
        assert_eq!(
            version.map(|version| format!("{HEAD}{version}")).as_deref(),
            Some(XRECHNUNG_IDENTIFIER)
        );
        assert!(XRECHNUNG_IDENTIFIER.starts_with(EN16931_IDENTIFIER));
    }

    #[test]
    fn each_profile_is_suggested_by_its_own_identifier() {
        for profile in Profile::ALL {
            assert_eq!(
                Profile::suggested_for(Some(profile.specification_identifier())),
                profile
            );
        }
    }

    #[test]
    fn only_xrechnung_gives_the_business_process() {
        assert_eq!(Profile::En16931.business_process(), None);
        assert_eq!(
            Profile::XRechnung.business_process(),
            Some(PEPPOL_BILLING_PROCESS)
        );
    }
}
