// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an invoice has to contain under each profile, rule by rule: which
//! business term or group a rule of the bundled rule sets demands, and when.
//!
//! The table is written from the rule sets and held to them by its tests,
//! in both directions and in both syntaxes: every rule it names stands in
//! the rule sets of its profile and names what the table says it demands,
//! and every rule of the families it covers (EN 16931 `BR-n`, XRechnung
//! `BR-DE-n`, and the Peppol rules XRechnung applies) is either in it or
//! named in [`NOT_DUTIES`] with the reason it demands nothing. A rule set
//! that is updated therefore cannot leave the table behind unnoticed.

use doc2einvoice_model::bt;

use crate::profile::Profile;

/// A business term or a business group, by its number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Subject {
    /// A business term, 27 for BT-27.
    Term(u16),
    /// A business group, 25 for BG-25.
    Group(u16),
}

/// When a rule demands its subject.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need {
    /// In every invoice.
    Always,
    /// In every occurrence of the business group of this number, wherever
    /// the invoice has one.
    InGroup(u16),
    /// Only under a condition the rule states; the interface says it in its
    /// own words, by the identifier of the rule.
    When,
}

/// One demand of a rule: its subject, when it is demanded, and under which
/// profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Duty {
    /// The identifier of the rule, such as `BR-02`.
    pub rule: &'static str,
    /// The profile whose rule sets hold the rule. A rule of EN 16931 holds
    /// under XRechnung as well, since XRechnung applies EN 16931 first.
    pub profile: Profile,
    /// What the rule demands.
    pub subject: Subject,
    /// When it demands it.
    pub need: Need,
    /// What may stand instead: the rule is met by the subject or by any of
    /// these. Empty where the subject alone meets it.
    pub or: &'static [Subject],
}

const fn duty(rule: &'static str, profile: Profile, subject: Subject, need: Need) -> Duty {
    Duty {
        rule,
        profile,
        subject,
        need,
        or: &[],
    }
}

const fn either(
    rule: &'static str,
    profile: Profile,
    subject: Subject,
    need: Need,
    or: &'static [Subject],
) -> Duty {
    Duty {
        rule,
        profile,
        subject,
        need,
        or,
    }
}

use Need::{Always, InGroup, When};
use Profile::{En16931 as EN, XRechnung as XR};
use Subject::{Group as BG, Term as BT};

/// Every demand of the covered rules, in the order of the rules.
pub static DUTIES: &[Duty] = &[
    duty("BR-01", EN, BT(24), Always),
    duty("BR-02", EN, BT(1), Always),
    duty("BR-03", EN, BT(2), Always),
    duty("BR-04", EN, BT(3), Always),
    duty("BR-05", EN, BT(5), Always),
    duty("BR-06", EN, BT(27), Always),
    duty("BR-07", EN, BT(44), Always),
    duty("BR-08", EN, BG(5), Always),
    duty("BR-09", EN, BT(40), InGroup(5)),
    duty("BR-10", EN, BG(8), Always),
    duty("BR-11", EN, BT(55), InGroup(8)),
    duty("BR-12", EN, BT(106), Always),
    duty("BR-13", EN, BT(109), Always),
    duty("BR-14", EN, BT(112), Always),
    duty("BR-15", EN, BT(115), Always),
    duty("BR-16", EN, BG(25), Always),
    duty("BR-17", EN, BT(59), InGroup(10)),
    duty("BR-18", EN, BT(62), InGroup(11)),
    duty("BR-19", EN, BG(12), InGroup(11)),
    duty("BR-20", EN, BT(69), InGroup(11)),
    duty("BR-21", EN, BT(126), InGroup(25)),
    duty("BR-22", EN, BT(129), InGroup(25)),
    duty("BR-23", EN, BT(130), InGroup(25)),
    duty("BR-24", EN, BT(131), InGroup(25)),
    duty("BR-25", EN, BT(153), InGroup(25)),
    duty("BR-26", EN, BT(146), InGroup(25)),
    duty("BR-31", EN, BT(92), InGroup(20)),
    duty("BR-32", EN, BT(95), InGroup(20)),
    either("BR-33", EN, BT(97), InGroup(20), &[BT(98)]),
    either("BR-33", EN, BT(98), InGroup(20), &[BT(97)]),
    duty("BR-36", EN, BT(99), InGroup(21)),
    duty("BR-37", EN, BT(102), InGroup(21)),
    either("BR-38", EN, BT(104), InGroup(21), &[BT(105)]),
    either("BR-38", EN, BT(105), InGroup(21), &[BT(104)]),
    duty("BR-41", EN, BT(136), InGroup(27)),
    either("BR-42", EN, BT(139), InGroup(27), &[BT(140)]),
    either("BR-42", EN, BT(140), InGroup(27), &[BT(139)]),
    duty("BR-43", EN, BT(141), InGroup(28)),
    either("BR-44", EN, BT(144), InGroup(28), &[BT(145)]),
    either("BR-44", EN, BT(145), InGroup(28), &[BT(144)]),
    duty("BR-45", EN, BT(116), InGroup(23)),
    duty("BR-46", EN, BT(117), InGroup(23)),
    duty("BR-47", EN, BT(118), InGroup(23)),
    duty("BR-48", EN, BT(119), When),
    duty("BR-49", EN, BT(81), InGroup(16)),
    duty("BR-50", EN, BT(84), InGroup(17)),
    duty("BR-52", EN, BT(122), InGroup(24)),
    duty("BR-53", EN, BT(111), When),
    duty("BR-54", EN, BT(160), InGroup(32)),
    duty("BR-54", EN, BT(161), InGroup(32)),
    duty("BR-55", EN, BT(25), InGroup(3)),
    duty("BR-56", EN, BT(63), InGroup(11)),
    duty("BR-57", EN, BT(80), InGroup(15)),
    duty("BR-61", EN, BT(84), When),
    duty("BR-CO-04", EN, BT(151), InGroup(25)),
    duty("BR-CO-15", EN, BT(110), When),
    duty("BR-CO-18", EN, BG(23), Always),
    either("BR-CO-19", EN, BT(73), InGroup(14), &[BT(74)]),
    either("BR-CO-19", EN, BT(74), InGroup(14), &[BT(73)]),
    either("BR-CO-20", EN, BT(134), InGroup(26), &[BT(135)]),
    either("BR-CO-20", EN, BT(135), InGroup(26), &[BT(134)]),
    either("BR-CO-21", EN, BT(97), InGroup(20), &[BT(98)]),
    either("BR-CO-21", EN, BT(98), InGroup(20), &[BT(97)]),
    either("BR-CO-22", EN, BT(104), InGroup(21), &[BT(105)]),
    either("BR-CO-22", EN, BT(105), InGroup(21), &[BT(104)]),
    either("BR-CO-23", EN, BT(139), InGroup(27), &[BT(140)]),
    either("BR-CO-23", EN, BT(140), InGroup(27), &[BT(139)]),
    either("BR-CO-24", EN, BT(144), InGroup(28), &[BT(145)]),
    either("BR-CO-24", EN, BT(145), InGroup(28), &[BT(144)]),
    either("BR-CO-26", EN, BT(29), Always, &[BT(30), BT(31)]),
    either("BR-CO-26", EN, BT(30), Always, &[BT(29), BT(31)]),
    either("BR-CO-26", EN, BT(31), Always, &[BT(29), BT(30)]),
    duty("BR-S-01", EN, BG(23), When),
    either("BR-S-02", EN, BT(31), When, &[BT(32), BT(63)]),
    either("BR-S-02", EN, BT(32), When, &[BT(31), BT(63)]),
    either("BR-S-02", EN, BT(63), When, &[BT(31), BT(32)]),
    either("BR-S-03", EN, BT(31), When, &[BT(32), BT(63)]),
    either("BR-S-03", EN, BT(32), When, &[BT(31), BT(63)]),
    either("BR-S-03", EN, BT(63), When, &[BT(31), BT(32)]),
    either("BR-S-04", EN, BT(31), When, &[BT(32), BT(63)]),
    either("BR-S-04", EN, BT(32), When, &[BT(31), BT(63)]),
    either("BR-S-04", EN, BT(63), When, &[BT(31), BT(32)]),
    duty("BR-S-05", EN, BT(152), When),
    duty("BR-S-06", EN, BT(96), When),
    duty("BR-S-07", EN, BT(103), When),
    duty("BR-Z-01", EN, BG(23), When),
    either("BR-Z-02", EN, BT(31), When, &[BT(32), BT(63)]),
    either("BR-Z-02", EN, BT(32), When, &[BT(31), BT(63)]),
    either("BR-Z-02", EN, BT(63), When, &[BT(31), BT(32)]),
    either("BR-Z-03", EN, BT(31), When, &[BT(32), BT(63)]),
    either("BR-Z-03", EN, BT(32), When, &[BT(31), BT(63)]),
    either("BR-Z-03", EN, BT(63), When, &[BT(31), BT(32)]),
    either("BR-Z-04", EN, BT(31), When, &[BT(32), BT(63)]),
    either("BR-Z-04", EN, BT(32), When, &[BT(31), BT(63)]),
    either("BR-Z-04", EN, BT(63), When, &[BT(31), BT(32)]),
    duty("BR-Z-05", EN, BT(152), When),
    duty("BR-Z-06", EN, BT(96), When),
    duty("BR-Z-07", EN, BT(103), When),
    duty("BR-E-01", EN, BG(23), When),
    either("BR-E-02", EN, BT(31), When, &[BT(32), BT(63)]),
    either("BR-E-02", EN, BT(32), When, &[BT(31), BT(63)]),
    either("BR-E-02", EN, BT(63), When, &[BT(31), BT(32)]),
    either("BR-E-03", EN, BT(31), When, &[BT(32), BT(63)]),
    either("BR-E-03", EN, BT(32), When, &[BT(31), BT(63)]),
    either("BR-E-03", EN, BT(63), When, &[BT(31), BT(32)]),
    either("BR-E-04", EN, BT(31), When, &[BT(32), BT(63)]),
    either("BR-E-04", EN, BT(32), When, &[BT(31), BT(63)]),
    either("BR-E-04", EN, BT(63), When, &[BT(31), BT(32)]),
    duty("BR-E-05", EN, BT(152), When),
    duty("BR-E-06", EN, BT(96), When),
    duty("BR-E-07", EN, BT(103), When),
    either("BR-E-10", EN, BT(121), When, &[BT(120)]),
    either("BR-E-10", EN, BT(120), When, &[BT(121)]),
    duty("BR-AE-01", EN, BG(23), When),
    either("BR-AE-02", EN, BT(31), When, &[BT(32), BT(63)]),
    either("BR-AE-02", EN, BT(32), When, &[BT(31), BT(63)]),
    either("BR-AE-02", EN, BT(63), When, &[BT(31), BT(32)]),
    either("BR-AE-02", EN, BT(48), When, &[BT(47)]),
    either("BR-AE-02", EN, BT(47), When, &[BT(48)]),
    either("BR-AE-03", EN, BT(31), When, &[BT(32), BT(63)]),
    either("BR-AE-03", EN, BT(32), When, &[BT(31), BT(63)]),
    either("BR-AE-03", EN, BT(63), When, &[BT(31), BT(32)]),
    either("BR-AE-03", EN, BT(48), When, &[BT(47)]),
    either("BR-AE-03", EN, BT(47), When, &[BT(48)]),
    either("BR-AE-04", EN, BT(31), When, &[BT(32), BT(63)]),
    either("BR-AE-04", EN, BT(32), When, &[BT(31), BT(63)]),
    either("BR-AE-04", EN, BT(63), When, &[BT(31), BT(32)]),
    either("BR-AE-04", EN, BT(48), When, &[BT(47)]),
    either("BR-AE-04", EN, BT(47), When, &[BT(48)]),
    duty("BR-AE-05", EN, BT(152), When),
    duty("BR-AE-06", EN, BT(96), When),
    duty("BR-AE-07", EN, BT(103), When),
    either("BR-AE-10", EN, BT(121), When, &[BT(120)]),
    either("BR-AE-10", EN, BT(120), When, &[BT(121)]),
    duty("BR-IC-01", EN, BG(23), When),
    either("BR-IC-02", EN, BT(31), When, &[BT(63)]),
    either("BR-IC-02", EN, BT(63), When, &[BT(31)]),
    duty("BR-IC-02", EN, BT(48), When),
    either("BR-IC-03", EN, BT(31), When, &[BT(63)]),
    either("BR-IC-03", EN, BT(63), When, &[BT(31)]),
    duty("BR-IC-03", EN, BT(48), When),
    either("BR-IC-04", EN, BT(31), When, &[BT(63)]),
    either("BR-IC-04", EN, BT(63), When, &[BT(31)]),
    duty("BR-IC-04", EN, BT(48), When),
    duty("BR-IC-05", EN, BT(152), When),
    duty("BR-IC-06", EN, BT(96), When),
    duty("BR-IC-07", EN, BT(103), When),
    either("BR-IC-10", EN, BT(121), When, &[BT(120)]),
    either("BR-IC-10", EN, BT(120), When, &[BT(121)]),
    either("BR-IC-11", EN, BT(72), When, &[BG(14)]),
    either("BR-IC-11", EN, BG(14), When, &[BT(72)]),
    duty("BR-IC-12", EN, BT(80), When),
    duty("BR-G-01", EN, BG(23), When),
    either("BR-G-02", EN, BT(31), When, &[BT(63)]),
    either("BR-G-02", EN, BT(63), When, &[BT(31)]),
    either("BR-G-03", EN, BT(31), When, &[BT(63)]),
    either("BR-G-03", EN, BT(63), When, &[BT(31)]),
    either("BR-G-04", EN, BT(31), When, &[BT(63)]),
    either("BR-G-04", EN, BT(63), When, &[BT(31)]),
    duty("BR-G-05", EN, BT(152), When),
    duty("BR-G-06", EN, BT(96), When),
    duty("BR-G-07", EN, BT(103), When),
    either("BR-G-10", EN, BT(121), When, &[BT(120)]),
    either("BR-G-10", EN, BT(120), When, &[BT(121)]),
    duty("BR-O-01", EN, BG(23), When),
    either("BR-O-10", EN, BT(121), When, &[BT(120)]),
    either("BR-O-10", EN, BT(120), When, &[BT(121)]),
    duty("BR-IG-01", EN, BG(23), When),
    either("BR-IG-02", EN, BT(31), When, &[BT(32), BT(63)]),
    either("BR-IG-02", EN, BT(32), When, &[BT(31), BT(63)]),
    either("BR-IG-02", EN, BT(63), When, &[BT(31), BT(32)]),
    either("BR-IG-03", EN, BT(31), When, &[BT(32), BT(63)]),
    either("BR-IG-03", EN, BT(32), When, &[BT(31), BT(63)]),
    either("BR-IG-03", EN, BT(63), When, &[BT(31), BT(32)]),
    either("BR-IG-04", EN, BT(31), When, &[BT(32), BT(63)]),
    either("BR-IG-04", EN, BT(32), When, &[BT(31), BT(63)]),
    either("BR-IG-04", EN, BT(63), When, &[BT(31), BT(32)]),
    duty("BR-IG-05", EN, BT(152), When),
    duty("BR-IG-06", EN, BT(96), When),
    duty("BR-IG-07", EN, BT(103), When),
    duty("BR-IP-01", EN, BG(23), When),
    either("BR-IP-02", EN, BT(31), When, &[BT(32), BT(63)]),
    either("BR-IP-02", EN, BT(32), When, &[BT(31), BT(63)]),
    either("BR-IP-02", EN, BT(63), When, &[BT(31), BT(32)]),
    either("BR-IP-03", EN, BT(31), When, &[BT(32), BT(63)]),
    either("BR-IP-03", EN, BT(32), When, &[BT(31), BT(63)]),
    either("BR-IP-03", EN, BT(63), When, &[BT(31), BT(32)]),
    either("BR-IP-04", EN, BT(31), When, &[BT(32), BT(63)]),
    either("BR-IP-04", EN, BT(32), When, &[BT(31), BT(63)]),
    either("BR-IP-04", EN, BT(63), When, &[BT(31), BT(32)]),
    duty("BR-IP-05", EN, BT(152), When),
    duty("BR-IP-06", EN, BT(96), When),
    duty("BR-IP-07", EN, BT(103), When),
    duty("BR-DE-1", XR, BG(16), Always),
    duty("BR-DE-2", XR, BG(6), Always),
    duty("BR-DE-3", XR, BT(37), Always),
    duty("BR-DE-4", XR, BT(38), Always),
    duty("BR-DE-5", XR, BT(41), Always),
    duty("BR-DE-6", XR, BT(42), Always),
    duty("BR-DE-7", XR, BT(43), Always),
    duty("BR-DE-8", XR, BT(52), Always),
    duty("BR-DE-9", XR, BT(53), Always),
    duty("BR-DE-10", XR, BT(77), InGroup(15)),
    duty("BR-DE-11", XR, BT(78), InGroup(15)),
    duty("BR-DE-14", XR, BT(119), InGroup(23)),
    duty("BR-DE-15", XR, BT(10), Always),
    either("BR-DE-16", XR, BT(31), When, &[BT(32), BG(11)]),
    either("BR-DE-16", XR, BT(32), When, &[BT(31), BG(11)]),
    either("BR-DE-16", XR, BG(11), When, &[BT(31), BT(32)]),
    duty("BR-DE-23-a", XR, BG(17), When),
    duty("BR-DE-24-a", XR, BG(18), When),
    duty("BR-DE-25-a", XR, BG(19), When),
    duty("BR-DE-30", XR, BT(90), InGroup(19)),
    duty("BR-DE-31", XR, BT(91), InGroup(19)),
    duty("PEPPOL-EN16931-R001", XR, BT(23), Always),
    duty("PEPPOL-EN16931-R010", XR, BT(49), Always),
    duty("PEPPOL-EN16931-R020", XR, BT(34), Always),
    duty("PEPPOL-EN16931-R041", XR, BT(93), When),
    duty("PEPPOL-EN16931-R041", XR, BT(100), When),
    duty("PEPPOL-EN16931-R041", XR, BT(137), When),
    duty("PEPPOL-EN16931-R041", XR, BT(142), When),
    duty("PEPPOL-EN16931-R042", XR, BT(94), When),
    duty("PEPPOL-EN16931-R042", XR, BT(101), When),
    duty("PEPPOL-EN16931-R042", XR, BT(138), When),
    duty("PEPPOL-EN16931-R042", XR, BT(143), When),
    duty("PEPPOL-EN16931-R061", XR, BT(89), When),
];

/// Why the rules on clean vehicles demand nothing here: they hold only for an
/// invoice that states the extension for clean vehicles as its specification
/// (BT-24), and this program writes none.
const CLEAN_VEHICLES: &str =
    "only for the extension for clean vehicles, which this program does not write";

/// The rules of the covered families that demand no business term or group
/// to be there, each with the reason. Together with [`DUTIES`] they are
/// every rule of those families in the bundled rule sets.
pub static NOT_DUTIES: &[(&str, &str)] = &[
    ("BR-27", "a sign: the net price is not negative"),
    ("BR-28", "a sign: the gross price is not negative"),
    ("BR-29", "an order of dates within the invoicing period"),
    ("BR-30", "an order of dates within the line period"),
    ("BR-51", "a warning against a full card number"),
    (
        "BR-62",
        "the scheme of an address that is there, not the address",
    ),
    (
        "BR-63",
        "the scheme of an address that is there, not the address",
    ),
    (
        "BR-64",
        "the scheme of an identifier that is there, not the identifier",
    ),
    (
        "BR-65",
        "the scheme of an identifier that is there, not the identifier",
    ),
    ("BR-AE-08", "a sum of the category"),
    ("BR-AE-09", "the tax amount of the category"),
    ("BR-B-01", "only an Italian invoice may use the category"),
    ("BR-B-02", "categories that must not stand together"),
    ("BR-CO-03", "two terms that exclude each other"),
    ("BR-CO-05", "a code and a text that must agree"),
    ("BR-CO-06", "a code and a text that must agree"),
    ("BR-CO-07", "a code and a text that must agree"),
    ("BR-CO-08", "a code and a text that must agree"),
    ("BR-CO-09", "the form of a VAT identifier"),
    ("BR-CO-10", "a sum of amounts"),
    ("BR-CO-11", "a sum of amounts"),
    ("BR-CO-12", "a sum of amounts"),
    ("BR-CO-13", "a sum of amounts"),
    ("BR-CO-14", "a sum of amounts"),
    ("BR-CO-16", "a sum of amounts"),
    ("BR-CO-17", "a sum of amounts"),
    ("BR-E-08", "a sum of the category"),
    ("BR-E-09", "the tax amount of the category"),
    ("BR-G-08", "a sum of the category"),
    ("BR-G-09", "the tax amount of the category"),
    ("BR-IC-08", "a sum of the category"),
    ("BR-IC-09", "the tax amount of the category"),
    ("BR-IG-08", "a sum of the category"),
    ("BR-IG-09", "the tax amount of the category"),
    ("BR-IG-10", "an exemption reason that must not be there"),
    ("BR-IP-08", "a sum of the category"),
    ("BR-IP-09", "the tax amount of the category"),
    ("BR-IP-10", "an exemption reason that must not be there"),
    ("BR-O-02", "terms or groups that must not be there"),
    ("BR-O-03", "terms or groups that must not be there"),
    ("BR-O-04", "terms or groups that must not be there"),
    ("BR-O-05", "terms or groups that must not be there"),
    ("BR-O-06", "terms or groups that must not be there"),
    ("BR-O-07", "terms or groups that must not be there"),
    ("BR-O-08", "a sum of the category"),
    ("BR-O-09", "the tax amount of the category"),
    ("BR-O-11", "terms or groups that must not be there"),
    ("BR-O-12", "terms or groups that must not be there"),
    ("BR-O-13", "terms or groups that must not be there"),
    ("BR-O-14", "terms or groups that must not be there"),
    ("BR-S-08", "a sum of the category"),
    ("BR-S-09", "the tax amount of the category"),
    ("BR-S-10", "an exemption reason that must not be there"),
    ("BR-Z-08", "a sum of the category"),
    ("BR-Z-09", "the tax amount of the category"),
    ("BR-Z-10", "an exemption reason that must not be there"),
    ("BR-DE-17", "a warning on which invoice type codes to use"),
    (
        "BR-DE-18",
        "the form of the discount lines in the payment terms",
    ),
    ("BR-DE-19", "a warning on the form of an IBAN"),
    ("BR-DE-20", "a warning on the form of an IBAN"),
    (
        "BR-DE-21",
        "a warning on the form of the specification identifier",
    ),
    ("BR-DE-22", "unique names of attached files"),
    ("BR-DE-23-b", "groups that must not be there"),
    ("BR-DE-24-b", "groups that must not be there"),
    ("BR-DE-25-b", "groups that must not be there"),
    (
        "BR-DE-26",
        "a warning: a corrected invoice should refer to the one it corrects",
    ),
    ("BR-DE-27", "a warning on the form of a telephone number"),
    ("BR-DE-28", "a warning on the form of an email address"),
    ("BR-DE-CVD-01", CLEAN_VEHICLES),
    ("BR-DE-CVD-02", CLEAN_VEHICLES),
    ("BR-DE-CVD-03", CLEAN_VEHICLES),
    ("BR-DE-CVD-04", CLEAN_VEHICLES),
    ("BR-DE-CVD-05", CLEAN_VEHICLES),
    ("BR-DE-CVD-06-a", CLEAN_VEHICLES),
    ("BR-DE-CVD-06-b", CLEAN_VEHICLES),
    ("BR-DE-TMP-32", "a recommendation on the date of delivery"),
    ("PEPPOL-EN16931-R005", "two currencies that must differ"),
    ("PEPPOL-EN16931-R008", "no empty elements"),
    ("PEPPOL-EN16931-R040", "a sum of amounts"),
    (
        "PEPPOL-EN16931-R043",
        "the form of an indicator of the syntax",
    ),
    (
        "PEPPOL-EN16931-R043-1",
        "the form of an indicator of the syntax",
    ),
    (
        "PEPPOL-EN16931-R043-2",
        "the form of an indicator of the syntax",
    ),
    (
        "PEPPOL-EN16931-R044",
        "a charge on the price that must not be there",
    ),
    ("PEPPOL-EN16931-R046", "a sum of prices"),
    ("PEPPOL-EN16931-R053", "how many tax totals there are"),
    ("PEPPOL-EN16931-R054", "how many tax totals there are"),
    ("PEPPOL-EN16931-R055", "a sign shared by two amounts"),
    (
        "PEPPOL-EN16931-R101",
        "where a document reference may stand",
    ),
    ("PEPPOL-EN16931-R110", "a date within the invoicing period"),
    ("PEPPOL-EN16931-R111", "a date within the invoicing period"),
    ("PEPPOL-EN16931-R120", "a sum of the line"),
    ("PEPPOL-EN16931-R121", "a quantity above zero"),
    (
        "PEPPOL-EN16931-R130",
        "two unit codes that must be the same",
    ),
];

/// The invoice type codes (BT-3) XRechnung recommends, in the order of its
/// rule BR-DE-17. The rule is a warning: other codes the standard allows
/// stay valid, an XRechnung only should not use them.
pub const XRECHNUNG_INVOICE_TYPE_CODES: [&str; 8] =
    ["326", "380", "384", "389", "381", "875", "876", "877"];

/// The VAT category (UNTDID 5305) the rules of each family are about, by the
/// beginning of their identifiers: the rules of `BR-IC` are those of the
/// intra-community supply, `K`; of `BR-IG`, IGIC, `L`; of `BR-IP`, IPSI, `M`, as
/// the UBL rules test them (the CII rules swap the two, a slip their tests
/// hold as such).
pub static CATEGORY_FAMILIES: [(&str, &str); 10] = [
    ("BR-S-", "S"),
    ("BR-Z-", "Z"),
    ("BR-E-", "E"),
    ("BR-AE-", "AE"),
    ("BR-IC-", "K"),
    ("BR-G-", "G"),
    ("BR-O-", "O"),
    ("BR-IG-", "L"),
    ("BR-IP-", "M"),
    ("BR-B-", "B"),
];

/// The VAT category a rule is about, if it is a rule of a VAT category.
#[must_use]
pub fn category_of(rule: &str) -> Option<&'static str> {
    CATEGORY_FAMILIES
        .iter()
        .find(|(family, _)| rule.starts_with(family))
        .map(|(_, category)| *category)
}

/// What a draft has to show for a demand under a condition to hold, and so
/// where it holds: at each occurrence a value it names stands in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Condition {
    /// A value of one of `terms` states one of `codes`.
    Coded {
        /// The terms whose values are looked at.
        terms: &'static [u16],
        /// The codes that meet the condition.
        codes: &'static [&'static str],
    },
    /// A value of `term` states a code other than `codes`.
    CodedOther {
        /// The term whose values are looked at.
        term: u16,
        /// The codes that do not meet the condition.
        codes: &'static [&'static str],
    },
    /// A value of the term is given.
    Given(u16),
    /// Both terms are given as amounts, and the two differ.
    Differ(u16, u16),
    /// A code of the first term is given, and the second does not state the
    /// same one.
    CodedApart(u16, u16),
}

/// Where the rules of a VAT category look for it, by the number their
/// identifiers end in: 02 and 05 a line (BT-151), 03 and 06 an allowance on
/// the document (BT-95), 04 and 07 a charge on the document (BT-102), 10 to
/// 12 a VAT breakdown (BT-118). The rules ending in 02 to 04 demand an
/// identifier of the seller, those ending in 05 to 07 the VAT rate of the
/// line, the allowance or the charge. A rule ending in 01 demands a VAT
/// breakdown, a group that repeats, and has none.
pub static CATEGORY_SCOPES: [(&str, u16); 9] = [
    ("02", bt::INVOICED_ITEM_VAT_CATEGORY_CODE),
    ("03", bt::DOCUMENT_LEVEL_ALLOWANCE_VAT_CATEGORY_CODE),
    ("04", bt::DOCUMENT_LEVEL_CHARGE_VAT_CATEGORY_CODE),
    ("05", bt::INVOICED_ITEM_VAT_CATEGORY_CODE),
    ("06", bt::DOCUMENT_LEVEL_ALLOWANCE_VAT_CATEGORY_CODE),
    ("07", bt::DOCUMENT_LEVEL_CHARGE_VAT_CATEGORY_CODE),
    ("10", bt::VAT_CATEGORY_CODE),
    ("11", bt::VAT_CATEGORY_CODE),
    ("12", bt::VAT_CATEGORY_CODE),
];

/// The payment means (BT-81) of a credit transfer (rules BR-61, BR-DE-23-a).
const CREDIT_TRANSFER_MEANS: &[&str] = &["30", "58"];
/// The payment means of a card payment (rule BR-DE-24-a).
const CARD_MEANS: &[&str] = &["48", "54", "55"];
/// The payment means of a direct debit under XRechnung (rule BR-DE-25-a).
const DIRECT_DEBIT_MEANS: &[&str] = &["59"];
/// The payment means of a direct debit that needs a mandate (rule
/// PEPPOL-EN16931-R061).
const MANDATE_MEANS: &[&str] = &["49", "59"];
/// The VAT categories under which the seller states a VAT identifier, a tax
/// number or a tax representative (rule BR-DE-16).
const STATED_CATEGORIES: &[&str] = &["S", "Z", "E", "AE", "K", "G", "L", "M"];
/// The VAT category of an invoice not subject to VAT (rule BR-48).
const NOT_SUBJECT_TO_VAT: &[&str] = &["O"];
/// The terms that give the VAT category of a line, an allowance and a charge
/// on the document (rule BR-DE-16).
const ITEM_CATEGORIES: &[u16] = &[
    bt::INVOICED_ITEM_VAT_CATEGORY_CODE,
    bt::DOCUMENT_LEVEL_ALLOWANCE_VAT_CATEGORY_CODE,
    bt::DOCUMENT_LEVEL_CHARGE_VAT_CATEGORY_CODE,
];
/// The base amounts of an allowance or a charge, of the document and of a
/// line, each with the percentage taken of it: given one, the other is
/// demanded (rules PEPPOL-EN16931-R041, R042).
const BASE_AND_PERCENTAGE: [(u16, u16); 4] = [
    (
        bt::DOCUMENT_LEVEL_ALLOWANCE_BASE_AMOUNT,
        bt::DOCUMENT_LEVEL_ALLOWANCE_PERCENTAGE,
    ),
    (
        bt::DOCUMENT_LEVEL_CHARGE_BASE_AMOUNT,
        bt::DOCUMENT_LEVEL_CHARGE_PERCENTAGE,
    ),
    (
        bt::INVOICE_LINE_ALLOWANCE_BASE_AMOUNT,
        bt::INVOICE_LINE_ALLOWANCE_PERCENTAGE,
    ),
    (
        bt::INVOICE_LINE_CHARGE_BASE_AMOUNT,
        bt::INVOICE_LINE_CHARGE_PERCENTAGE,
    ),
];

/// The condition of a demand under one, as its rule states it; none for a
/// demand without one, or one that demands a group that repeats.
///
/// | Demand                                   | Condition                          |
/// |------------------------------------------|------------------------------------|
/// | a rule of a VAT category ending in 02 to | its category at the line,          |
/// | 07, 10, 11 or 12                         | allowance, charge or breakdown     |
/// |                                          | (`CATEGORY_SCOPES`)                |
/// | a rule of a VAT category ending in 01    | none: it demands a VAT breakdown   |
/// | BR-48                                    | a breakdown of a category but O    |
/// | BR-53                                    | an accounting currency (BT-6) that |
/// |                                          | is not that of the invoice (BT-5): |
/// |                                          | the same one is written once       |
/// | BR-CO-15                                 | the totals without VAT (BT-109)    |
/// |                                          | and with it (BT-112) differ: equal |
/// |                                          | ones add up without a VAT total    |
/// | BR-61, BR-DE-23-a                        | payment means 30 or 58             |
/// | BR-DE-24-a                               | payment means 48, 54 or 55         |
/// | BR-DE-25-a                               | payment means 59                   |
/// | PEPPOL-EN16931-R061                      | payment means 49 or 59             |
/// | BR-DE-16                                 | a line, allowance or charge of S,  |
/// |                                          | Z, E, AE, K, G, L or M             |
/// | PEPPOL-EN16931-R041 (a base amount)      | its percentage given               |
/// | PEPPOL-EN16931-R042 (a percentage)       | its base amount given              |
/// | a demand without a condition             | none                               |
#[must_use]
pub fn condition_of(duty: &Duty) -> Option<Condition> {
    if duty.need != Need::When {
        return None;
    }
    if let Some(category) = category_of(duty.rule) {
        let scope = duty.rule.rsplit('-').next()?;
        let (_, term) = CATEGORY_SCOPES.iter().find(|(each, _)| *each == scope)?;
        let codes = CATEGORY_FAMILIES
            .iter()
            .find(|(_, each)| *each == category)
            .map(|(_, each)| core::slice::from_ref(each))?;
        return Some(Condition::Coded {
            terms: core::slice::from_ref(term),
            codes,
        });
    }
    let means = |codes| Condition::Coded {
        terms: &[bt::PAYMENT_MEANS_TYPE_CODE],
        codes,
    };
    match duty.rule {
        "BR-48" => Some(Condition::CodedOther {
            term: bt::VAT_CATEGORY_CODE,
            codes: NOT_SUBJECT_TO_VAT,
        }),
        "BR-53" => Some(Condition::CodedApart(
            bt::VAT_ACCOUNTING_CURRENCY_CODE,
            bt::INVOICE_CURRENCY_CODE,
        )),
        "BR-CO-15" => Some(Condition::Differ(
            bt::INVOICE_TOTAL_AMOUNT_WITHOUT_VAT,
            bt::INVOICE_TOTAL_AMOUNT_WITH_VAT,
        )),
        "BR-61" | "BR-DE-23-a" => Some(means(CREDIT_TRANSFER_MEANS)),
        "BR-DE-24-a" => Some(means(CARD_MEANS)),
        "BR-DE-25-a" => Some(means(DIRECT_DEBIT_MEANS)),
        "PEPPOL-EN16931-R061" => Some(means(MANDATE_MEANS)),
        "BR-DE-16" => Some(Condition::Coded {
            terms: ITEM_CATEGORIES,
            codes: STATED_CATEGORIES,
        }),
        "PEPPOL-EN16931-R041" | "PEPPOL-EN16931-R042" => {
            let Subject::Term(subject) = duty.subject else {
                return None;
            };
            BASE_AND_PERCENTAGE
                .iter()
                .find_map(|(base, percentage)| {
                    if subject == *base {
                        Some(*percentage)
                    } else if subject == *percentage {
                        Some(*base)
                    } else {
                        None
                    }
                })
                .map(Condition::Given)
        }
        _ => None,
    }
}

/// The demands that hold under a profile: those of its own rule sets and,
/// under XRechnung, those of EN 16931 as well.
pub fn duties_under(profile: Profile) -> impl Iterator<Item = &'static Duty> {
    DUTIES
        .iter()
        .filter(move |duty| duty.profile == profile || duty.profile == Profile::En16931)
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use super::{
        CATEGORY_FAMILIES, Condition, DUTIES, Duty, NOT_DUTIES, Need, Subject,
        XRECHNUNG_INVOICE_TYPE_CODES, category_of, condition_of, duties_under,
    };
    use crate::{Profile, RuleSet, Syntax};
    use doc2einvoice_model::bt;

    /// The number a rule of a VAT category ends in where it demands a VAT
    /// breakdown, a group that repeats: it has no condition of its own.
    const BREAKDOWN_SCOPE: &str = "01";

    /// Every demand under a condition has one, so that the form shows the
    /// field it demands once the draft meets it; only a rule that demands a
    /// VAT breakdown has none. A demand added later without one fails here.
    #[test]
    fn every_demand_under_a_condition_has_one() {
        for duty in DUTIES {
            let condition = condition_of(duty);
            match duty.need {
                Need::When => {
                    let breakdown = category_of(duty.rule).is_some()
                        && duty.rule.ends_with(&format!("-{BREAKDOWN_SCOPE}"));
                    assert_eq!(
                        condition.is_some(),
                        !breakdown,
                        "{} {:?}",
                        duty.rule,
                        duty.subject
                    );
                }
                Need::Always | Need::InGroup(_) => {
                    assert_eq!(condition, None, "{}", duty.rule);
                }
            }
        }
    }

    #[test]
    fn a_rule_of_a_vat_category_looks_for_it_where_its_number_says() {
        let of = |rule: &'static str| {
            DUTIES
                .iter()
                .find(|duty| duty.rule == rule)
                .and_then(condition_of)
        };
        assert_eq!(
            of("BR-S-02"),
            Some(Condition::Coded {
                terms: &[bt::INVOICED_ITEM_VAT_CATEGORY_CODE],
                codes: &["S"]
            })
        );
        assert_eq!(
            of("BR-IC-10"),
            Some(Condition::Coded {
                terms: &[bt::VAT_CATEGORY_CODE],
                codes: &["K"]
            })
        );
        assert_eq!(of("BR-S-01"), None);
        // The VAT rate of a line, an allowance and a charge, by its category.
        let coded = |rule: &'static str| match of(rule) {
            Some(Condition::Coded { terms, codes }) => Some((terms.to_vec(), codes.to_vec())),
            _ => None,
        };
        for (rule, term, code) in [
            ("BR-S-05", bt::INVOICED_ITEM_VAT_CATEGORY_CODE, "S"),
            (
                "BR-Z-06",
                bt::DOCUMENT_LEVEL_ALLOWANCE_VAT_CATEGORY_CODE,
                "Z",
            ),
            ("BR-IP-07", bt::DOCUMENT_LEVEL_CHARGE_VAT_CATEGORY_CODE, "M"),
        ] {
            assert_eq!(coded(rule), Some((vec![term], vec![code])), "{rule}");
        }
    }

    const ASSERTION: &str = "assert";
    const REPORT: &str = "report";

    /// The family of EN 16931 beyond `BR-n` that is no VAT category: the
    /// conditions between terms. The families of the categories are those of
    /// [`CATEGORY_FAMILIES`]. The rules of code lists (`BR-CL`) and of
    /// decimals (`BR-DEC`) demand no term and stay out.
    const CONDITIONS_FAMILY: &str = "BR-CO-";

    /// Whether a rule belongs to the families the table covers: `BR-n`, the
    /// conditions between terms and the rules of each VAT category of
    /// EN 16931, `BR-DE-…` of XRechnung, and the Peppol rules XRechnung
    /// applies.
    fn covered(rule: &str) -> bool {
        rule.starts_with("BR-DE-")
            || rule.starts_with("PEPPOL-EN16931-R")
            || rule.starts_with(CONDITIONS_FAMILY)
            || CATEGORY_FAMILIES
                .iter()
                .any(|(family, _)| rule.starts_with(family))
            || rule
                .strip_prefix("BR-")
                .is_some_and(|rest| !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()))
    }

    /// The rules of a rule set by their identifiers, each with the text of
    /// its message, read from the embedded files with an XML parser.
    fn rules_of(set: RuleSet) -> BTreeMap<String, String> {
        let mut rules = BTreeMap::new();
        for file in set.info().files() {
            let document = roxmltree::Document::parse(file.text)
                .unwrap_or_else(|error| unreachable!("{}: {error}", file.name));
            for node in document.descendants().filter(|node| {
                node.is_element() && [ASSERTION, REPORT].contains(&node.tag_name().name())
            }) {
                if let Some(id) = node.attribute("id") {
                    // A message may be broken over lines; its words count, not
                    // how they are spaced.
                    let text: String = node
                        .descendants()
                        .filter(roxmltree::Node::is_text)
                        .filter_map(|inner| inner.text())
                        .collect::<String>()
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ");
                    rules.entry(id.to_owned()).or_insert(text);
                }
            }
        }
        rules
    }

    /// The rule sets of a profile's own, in a syntax: EN 16931 for EN 16931,
    /// the additional rules for XRechnung.
    fn own_sets(profile: Profile, syntax: Syntax) -> RuleSet {
        match (profile, syntax) {
            (Profile::En16931, Syntax::Ubl) => RuleSet::En16931Ubl,
            (Profile::En16931, Syntax::Cii) => RuleSet::En16931Cii,
            (Profile::XRechnung, Syntax::Ubl) => RuleSet::XRechnungUbl,
            (Profile::XRechnung, Syntax::Cii) => RuleSet::XRechnungCii,
        }
    }

    const SYNTAXES: [Syntax; 2] = [Syntax::Ubl, Syntax::Cii];

    /// The identifiers of business terms or groups a text names, such as
    /// `BT-27`, whole, so that `BT-1` is not found in `BT-10`.
    fn named(text: &str, prefix: &str) -> BTreeSet<u16> {
        text.match_indices(prefix)
            .filter_map(|(at, _)| {
                let digits: String = text[at + prefix.len()..]
                    .chars()
                    .take_while(char::is_ascii_digit)
                    .collect();
                digits.parse().ok()
            })
            .collect()
    }

    const TERM: &str = "BT-";
    const GROUP: &str = "BG-";

    fn names_subject(text: &str, subject: Subject) -> bool {
        match subject {
            Subject::Term(number) => named(text, TERM).contains(&number),
            Subject::Group(number) => named(text, GROUP).contains(&number),
        }
    }

    /// The words by which a rule whose message names no identifier names
    /// what it demands, so that the table is held to it all the same.
    const WORDINGS: [(&str, &str); 8] = [
        ("BR-08", "Seller postal address"),
        ("BR-44", "Invoice line charge reason"),
        ("PEPPOL-EN16931-R001", "Business process"),
        ("PEPPOL-EN16931-R010", "Buyer electronic address"),
        ("PEPPOL-EN16931-R020", "Seller electronic address"),
        ("PEPPOL-EN16931-R041", "base amount"),
        ("PEPPOL-EN16931-R042", "percentage"),
        ("PEPPOL-EN16931-R061", "Mandate reference"),
    ];

    /// Groups a message names for another, by a slip of its publisher: the
    /// UBL message of BR-50 names payment instructions (BG-16) where the
    /// rule, and the CII message, mean the credit transfer (BG-17).
    const SLIPS: [(&str, u16); 1] = [("BR-50", 16)];

    fn check(duty: &Duty, text: &str) {
        let terms = named(text, TERM);
        let groups = named(text, GROUP);
        if terms.is_empty() && groups.is_empty() {
            let wording = WORDINGS
                .iter()
                .find(|(rule, _)| *rule == duty.rule)
                .map_or_else(
                    || unreachable!("{} names nothing and has no wording", duty.rule),
                    |(_, words)| *words,
                );
            assert!(text.contains(wording), "{}: {text}", duty.rule);
            return;
        }
        for subject in std::iter::once(duty.subject).chain(duty.or.iter().copied()) {
            assert!(
                names_subject(text, subject),
                "{} does not name {subject:?}: {text}",
                duty.rule
            );
        }
        if let Need::InGroup(group) = duty.need
            && !groups.is_empty()
        {
            let slip = SLIPS
                .iter()
                .any(|(rule, named)| *rule == duty.rule && groups.contains(named));
            assert!(
                groups.contains(&group) || slip,
                "{} does not name BG-{group}: {text}",
                duty.rule
            );
        }
    }

    #[test]
    fn every_duty_is_a_rule_of_its_profile_that_names_what_it_demands() {
        for syntax in SYNTAXES {
            for profile in Profile::ALL {
                let rules = rules_of(own_sets(profile, syntax));
                for duty in DUTIES.iter().filter(|duty| duty.profile == profile) {
                    let text = rules.get(duty.rule).unwrap_or_else(|| {
                        unreachable!("{} is no rule of {profile:?} in {syntax:?}", duty.rule)
                    });
                    check(duty, text);
                }
            }
        }
    }

    #[test]
    fn every_covered_rule_is_a_duty_or_named_as_none() {
        let duties: BTreeSet<&str> = DUTIES.iter().map(|duty| duty.rule).collect();
        let none: BTreeSet<&str> = NOT_DUTIES.iter().map(|(rule, _)| *rule).collect();
        let mut seen = BTreeSet::new();
        for set in RuleSet::ALL {
            for rule in rules_of(set).into_keys().filter(|rule| covered(rule)) {
                assert!(
                    duties.contains(rule.as_str()) || none.contains(rule.as_str()),
                    "{rule} of {set:?} is neither a duty nor named as none"
                );
                seen.insert(rule);
            }
        }
        for rule in none {
            assert!(
                seen.contains(rule),
                "{rule} is named as none but is no rule"
            );
            assert!(
                !duties.contains(rule),
                "{rule} is both a duty and named as none"
            );
        }
    }

    #[test]
    fn every_rule_named_as_none_is_named_once_with_a_reason() {
        let mut rules = BTreeSet::new();
        for (rule, reason) in NOT_DUTIES {
            assert!(rules.insert(rule), "{rule} stands twice");
            assert!(!reason.trim().is_empty(), "{rule} has no reason");
        }
    }

    /// The quoted values of an expression, such as `'326'`, in their order.
    fn quoted(expression: &str) -> Vec<String> {
        expression
            .split('\'')
            .skip(1)
            .step_by(2)
            .map(str::to_owned)
            .collect()
    }

    /// The codes BR-DE-17 compares the invoice type code with, in both
    /// syntaxes: quoted in its test, or in the variable its test names, as
    /// the UBL rules keep them.
    #[test]
    fn the_recommended_invoice_types_are_those_of_br_de_17() {
        for set in [RuleSet::XRechnungUbl, RuleSet::XRechnungCii] {
            let mut test = None;
            let mut variables = BTreeMap::new();
            for file in set.info().files() {
                let document = roxmltree::Document::parse(file.text)
                    .unwrap_or_else(|error| unreachable!("{}: {error}", file.name));
                for node in document.descendants().filter(roxmltree::Node::is_element) {
                    if node.attribute("id") == Some("BR-DE-17") {
                        test = node.attribute("test").map(str::to_owned);
                    }
                    if node.tag_name().name() == "let"
                        && let (Some(name), Some(value)) =
                            (node.attribute("name"), node.attribute("value"))
                    {
                        variables.insert(name.to_owned(), value.to_owned());
                    }
                }
            }
            let test = test.unwrap_or_else(|| unreachable!("no BR-DE-17 in {set:?}"));
            let mut codes = quoted(&test);
            if codes.is_empty() {
                let named = variables
                    .iter()
                    .find(|(name, _)| test.contains(&format!("${name}")))
                    .unwrap_or_else(|| unreachable!("{set:?} names no codes: {test}"));
                codes = quoted(named.1);
            }
            assert_eq!(codes, XRECHNUNG_INVOICE_TYPE_CODES, "{set:?}: {test}");
        }
    }

    /// The families the CII rules swap the category of, by a slip of their
    /// publisher: there `BR-IG` tests IPSI (`M`) and `BR-IP` IGIC (`L`).
    const SWAPPED_IN_CII: [(&str, &str); 2] = [("BR-IG-", "M"), ("BR-IP-", "L")];

    /// Every demand of a rule of a VAT category names that category's code
    /// in its test or in the context of its rule, in both syntaxes.
    #[test]
    fn every_rule_of_a_category_is_about_that_category() {
        for set in [RuleSet::En16931Ubl, RuleSet::En16931Cii] {
            for file in set.info().files() {
                let document = roxmltree::Document::parse(file.text)
                    .unwrap_or_else(|error| unreachable!("{}: {error}", file.name));
                for duty in DUTIES {
                    let Some(category) = category_of(duty.rule) else {
                        continue;
                    };
                    let swapped = SWAPPED_IN_CII
                        .iter()
                        .find(|(family, _)| {
                            set == RuleSet::En16931Cii && duty.rule.starts_with(family)
                        })
                        .map(|(_, code)| *code);
                    let quoted = format!("'{}'", swapped.unwrap_or(category));
                    let node = document
                        .descendants()
                        .find(|node| node.attribute("id") == Some(duty.rule))
                        .unwrap_or_else(|| unreachable!("no {} in {set:?}", duty.rule));
                    let context = node.parent().and_then(|rule| rule.attribute("context"));
                    let said = [node.attribute("test"), context]
                        .into_iter()
                        .flatten()
                        .any(|text| text.contains(&quoted));
                    assert!(said, "{} does not name {quoted} in {set:?}", duty.rule);
                }
            }
        }
    }

    #[test]
    fn a_profile_holds_its_own_duties_and_those_of_en16931() {
        assert!(duties_under(Profile::En16931).all(|duty| duty.profile == Profile::En16931));
        assert!(duties_under(Profile::XRechnung).any(|duty| duty.rule == "BR-02"));
        assert!(duties_under(Profile::XRechnung).any(|duty| duty.rule == "BR-DE-15"));
        assert!(!duties_under(Profile::En16931).any(|duty| duty.rule == "BR-DE-15"));
    }
}
