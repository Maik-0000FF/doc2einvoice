// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The semantic data types of EN 16931: what a single value of a business term
//! is. Text, dates and document references need no type of their own; amounts,
//! codes and identifiers carry rules that their types keep.
//!
//! A type keeps a rule only where the rule is about the form of one value.
//! Rules about content, such as a net price that must not be negative
//! (BR-27), are left to the validation rules, which check them against the
//! whole invoice; a type here would only check them a second time.

use rust_decimal::Decimal;

/// A written text; it may span several lines and has no length limit.
pub type Text = String;

/// The characters below the space that XML 1.0 allows: tab, line feed and
/// carriage return.
const ALLOWED_CONTROLS: [char; 3] = ['\t', '\n', '\r'];

/// The white space of XML, which around a value is none of it. Any other, as a
/// no-break space, is part of the value.
pub const WHITE_SPACE: [char; 4] = [' ', '\t', '\r', '\n'];

/// The first character XML 1.0 allows that is no control character.
const FIRST_PLAIN: char = ' ';

/// The two characters at the end of the first plane that XML 1.0 does not
/// allow, though they are no control characters.
const NONCHARACTERS: [char; 2] = ['\u{FFFE}', '\u{FFFF}'];

/// The first character of a text that no e-invoice can hold: both syntaxes
/// are XML 1.0, which allows it in no form, not even escaped.
///
/// | Text                                   | Result                    |
/// |----------------------------------------|---------------------------|
/// | letters, digits, `<`, `&`, any script  | none                      |
/// | tab, line feed, carriage return        | none                      |
/// | any other character below the space, as a form feed or a null | that character |
/// | `U+FFFE`, `U+FFFF`                     | that character            |
/// | `U+007F`, `U+0085`, a private-use or an unassigned character | none: the standard allows them |
/// | empty                                  | none                      |
#[must_use]
pub fn forbidden_character(text: &str) -> Option<char> {
    text.chars().find(|character| {
        (*character < FIRST_PLAIN && !ALLOWED_CONTROLS.contains(character))
            || NONCHARACTERS.contains(character)
    })
}

/// A calendar day, without time of day.
pub type Date = chrono::NaiveDate;

/// The first and the last year a day of an invoice lies in: the years
/// written in four digits, as a draft and both syntaxes write them. The type
/// of a day also holds the year 0, years before it and years of five digits,
/// which are no year of an invoice.
pub const FIRST_YEAR: i32 = 1;
/// See [`FIRST_YEAR`].
pub const LAST_YEAR: i32 = 9999;

/// A reference that identifies a document or a line of one.
pub type DocumentReference = String;

/// Monetary amounts are stated with at most this many decimal places.
pub const AMOUNT_DECIMAL_PLACES: u32 = 2;

/// Number of letters of an ISO 4217 alphabetic currency code.
const CURRENCY_CODE_LENGTH: usize = 3;

/// A value that does not have the form its data type demands.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ValueError {
    /// An amount has more decimal places than an amount may have.
    #[error("an amount has at most {AMOUNT_DECIMAL_PLACES} decimal places, {0} has more")]
    AmountPrecision(Decimal),
    /// A code is not written in the letters its code list uses.
    #[error("\"{code}\" is not a code of {length} capital letters")]
    CodeForm {
        /// The code as it was given.
        code: String,
        /// The number of letters a code of this list has.
        length: usize,
    },
    /// A code is none of the codes of its list.
    #[error("\"{0}\" is not a VAT category code")]
    UnknownVatCategory(String),
    /// A currency code is none of the codes the standard allows.
    #[error("\"{0}\" is not a currency code the standard allows")]
    UnknownCurrency(String),
    /// A country code is none of the codes the standard allows.
    #[error("\"{0}\" is not a country code the standard allows")]
    UnknownCountry(String),
}

/// A monetary amount, in the currency the invoice names, or in the VAT
/// accounting currency for the VAT total in that currency.
///
/// The amount is kept without trailing zeros: the validation rules count the
/// decimal places as written, so 10.250 must not reach the XML as written.
///
/// | Given   | Kept    | Why                                        |
/// |---------|---------|--------------------------------------------|
/// | 10.25   | 10.25   |                                            |
/// | 10      | 10      |                                            |
/// | -3.10   | -3.1    | negative amounts exist, such as an amount due after overpayment |
/// | 10.250  | 10.25   | trailing zeros are dropped                 |
/// | 10.00   | 10      | trailing zeros are dropped                 |
/// | 10.255  | error   | three significant decimal places           |
/// | 0.001   | error   |                                            |
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Amount(Decimal);

impl Amount {
    /// Takes an amount that has no more than two significant decimal places,
    /// and keeps it without trailing zeros.
    ///
    /// # Errors
    ///
    /// [`ValueError::AmountPrecision`] if a third or further decimal place is
    /// not zero.
    pub fn new(value: Decimal) -> Result<Self, ValueError> {
        let normalized = value.normalize();
        if normalized.scale() > AMOUNT_DECIMAL_PLACES {
            return Err(ValueError::AmountPrecision(value));
        }
        Ok(Self(normalized))
    }

    /// The amount as a number.
    #[must_use]
    pub fn value(self) -> Decimal {
        self.0
    }
}

/// The price of one unit of an item, with as many decimal places as needed.
/// Any number is a valid form; see the module documentation for the rules on
/// content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnitPriceAmount(pub Decimal);

/// A number of units, with as many decimal places as needed; its unit of
/// measure is a business term of its own. Any number is a valid form, a
/// negative one included, as on a line that is credited.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quantity(pub Decimal);

/// A percentage, as a part of a hundred: 34.78 is 34.78 %. Any number is a
/// valid form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Percentage(pub Decimal);

/// Whether `code` consists of exactly `length` capital letters A to Z.
///
/// | Given   | Length | Result              |
/// |---------|--------|---------------------|
/// | EUR     | 3      | yes                 |
/// | eur     | 3      | no, small letters   |
/// | EU      | 3      | no, too short       |
/// | EURO    | 3      | no, too long        |
/// | EÜR     | 3      | no, a letter outside A to Z |
/// | E1R     | 3      | no, a digit         |
/// | (empty) | 3      | no                  |
fn is_capital_letters(code: &str, length: usize) -> bool {
    code.len() == length && code.bytes().all(|byte| byte.is_ascii_uppercase())
}

/// A code of `N` capital letters A to Z, as the ISO list of currencies uses
/// them. Only the form is checked here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LetterCode<const N: usize>(String);

impl<const N: usize> LetterCode<N> {
    /// Takes a code of `N` capital letters.
    ///
    /// # Errors
    ///
    /// [`ValueError::CodeForm`] for anything else.
    pub fn new(code: &str) -> Result<Self, ValueError> {
        if !is_capital_letters(code, N) {
            return Err(ValueError::CodeForm {
                code: code.to_owned(),
                length: N,
            });
        }
        Ok(Self(code.to_owned()))
    }

    /// The code as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The codes a kind of invoice or of credit note may have (rule BR-CL-01):
/// the part of UNTDID 1001 the standard allows, in the order of the rule as
/// the CII syntax lists it. The UBL syntax lists the same codes in two
/// parts, those of invoices and those of credit notes.
pub const INVOICE_TYPE_CODES: [&str; 62] = [
    "71", "80", "81", "82", "83", "84", "102", "130", "202", "203", "204", "211", "218", "219",
    "261", "262", "295", "296", "308", "325", "326", "331", "380", "381", "382", "383", "384",
    "385", "386", "387", "388", "389", "390", "393", "394", "395", "396", "420", "456", "457",
    "458", "471", "472", "473", "500", "501", "502", "503", "527", "532", "553", "575", "623",
    "633", "751", "780", "817", "870", "875", "876", "877", "935",
];

/// The codes of [`INVOICE_TYPE_CODES`] that are kinds of credit note: those
/// rule BR-CL-01 allows for the type code of a `CreditNote` in the UBL
/// syntax, in the order of the rule. The standard writes a document of one of
/// these kinds with positive amounts; the kind says that they are credited.
pub const CREDIT_NOTE_TYPE_CODES: [&str; 13] = [
    "81", "83", "261", "262", "296", "308", "381", "396", "420", "458", "502", "503", "532",
];

/// The schemes of an electronic address the standard allows (rule BR-CL-25):
/// the codes of the CEF EAS list, such as `EM` for an email address and
/// `0204` for the Leitweg-ID, in the order of the rule.
pub const EAS_CODES: [&str; 103] = [
    "0002", "0007", "0009", "0037", "0060", "0088", "0096", "0097", "0106", "0130", "0135", "0142",
    "0147", "0151", "0154", "0158", "0170", "0177", "0183", "0184", "0188", "0190", "0191", "0192",
    "0193", "0194", "0195", "0196", "0198", "0199", "0200", "0201", "0202", "0203", "0204", "0205",
    "0208", "0209", "0210", "0211", "0212", "0213", "0215", "0216", "0217", "0218", "0221", "0225",
    "0230", "0235", "0240", "0244", "0242", "0245", "0246", "0248", "9910", "9913", "9914", "9915",
    "9918", "9919", "9920", "9922", "9923", "9924", "9925", "9926", "9927", "9928", "9929", "9930",
    "9931", "9932", "9933", "9934", "9935", "9936", "9937", "9938", "9939", "9940", "9941", "9942",
    "9943", "9944", "9945", "9946", "9947", "9948", "9949", "9950", "9951", "9952", "9953", "9957",
    "9959", "9960", "AN", "AQ", "AS", "AU", "EM",
];

/// The schemes of an identifier or a registration identifier the standard
/// allows (rules BR-CL-10 and BR-CL-11, which list the same codes): those of
/// ISO 6523 ICD, such as `0088` for a GLN, in the order of the rules.
pub const ICD_CODES: [&str; 246] = [
    "0002", "0003", "0004", "0005", "0006", "0007", "0008", "0009", "0010", "0011", "0012", "0013",
    "0014", "0015", "0016", "0017", "0018", "0019", "0020", "0021", "0022", "0023", "0024", "0025",
    "0026", "0027", "0028", "0029", "0030", "0031", "0032", "0033", "0034", "0035", "0036", "0037",
    "0038", "0039", "0040", "0041", "0042", "0043", "0044", "0045", "0046", "0047", "0048", "0049",
    "0050", "0051", "0052", "0053", "0054", "0055", "0056", "0057", "0058", "0059", "0060", "0061",
    "0062", "0063", "0064", "0065", "0066", "0067", "0068", "0069", "0070", "0071", "0072", "0073",
    "0074", "0075", "0076", "0077", "0078", "0079", "0080", "0081", "0082", "0083", "0084", "0085",
    "0086", "0087", "0088", "0089", "0090", "0091", "0093", "0094", "0095", "0096", "0097", "0098",
    "0099", "0100", "0101", "0102", "0104", "0105", "0106", "0107", "0108", "0109", "0110", "0111",
    "0112", "0113", "0114", "0115", "0116", "0117", "0118", "0119", "0120", "0121", "0122", "0123",
    "0124", "0125", "0126", "0127", "0128", "0129", "0130", "0131", "0132", "0133", "0134", "0135",
    "0136", "0137", "0138", "0139", "0140", "0141", "0142", "0143", "0144", "0145", "0146", "0147",
    "0148", "0149", "0150", "0151", "0152", "0153", "0154", "0155", "0156", "0157", "0158", "0159",
    "0160", "0161", "0162", "0163", "0164", "0165", "0166", "0167", "0168", "0169", "0170", "0171",
    "0172", "0173", "0174", "0175", "0176", "0177", "0178", "0179", "0180", "0183", "0184", "0185",
    "0186", "0187", "0188", "0189", "0190", "0191", "0192", "0193", "0194", "0195", "0196", "0197",
    "0198", "0199", "0200", "0201", "0202", "0203", "0204", "0205", "0206", "0207", "0208", "0209",
    "0210", "0211", "0212", "0213", "0214", "0215", "0216", "0217", "0218", "0219", "0220", "0221",
    "0222", "0223", "0224", "0225", "0226", "0227", "0228", "0229", "0230", "0231", "0232", "0233",
    "0234", "0235", "0236", "0237", "0238", "0239", "0240", "0241", "0242", "0243", "0244", "0245",
    "0246", "0247", "0248", "0249", "0250", "0251",
];

/// The country codes the standard allows (rule BR-CL-14): those of ISO 3166-1
/// with two characters, `1A` for Kosovo among them, in the order of the rule.
pub const COUNTRY_CODES: [&str; 251] = [
    "1A", "AD", "AE", "AF", "AG", "AI", "AL", "AM", "AO", "AQ", "AR", "AS", "AT", "AU", "AW", "AX",
    "AZ", "BA", "BB", "BD", "BE", "BF", "BG", "BH", "BI", "BL", "BJ", "BM", "BN", "BO", "BQ", "BR",
    "BS", "BT", "BV", "BW", "BY", "BZ", "CA", "CC", "CD", "CF", "CG", "CH", "CI", "CK", "CL", "CM",
    "CN", "CO", "CR", "CU", "CV", "CW", "CX", "CY", "CZ", "DE", "DJ", "DK", "DM", "DO", "DZ", "EC",
    "EE", "EG", "EH", "ER", "ES", "ET", "FI", "FJ", "FK", "FM", "FO", "FR", "GA", "GB", "GD", "GE",
    "GF", "GG", "GH", "GI", "GL", "GM", "GN", "GP", "GQ", "GR", "GS", "GT", "GU", "GW", "GY", "HK",
    "HM", "HN", "HR", "HT", "HU", "ID", "IE", "IL", "IM", "IN", "IO", "IQ", "IR", "IS", "IT", "JE",
    "JM", "JO", "JP", "KE", "KG", "KH", "KI", "KM", "KN", "KP", "KR", "KW", "KY", "KZ", "LA", "LB",
    "LC", "LI", "LK", "LR", "LS", "LT", "LU", "LV", "LY", "MA", "MC", "MD", "ME", "MF", "MG", "MH",
    "MK", "ML", "MM", "MN", "MO", "MP", "MQ", "MR", "MS", "MT", "MU", "MV", "MW", "MX", "MY", "MZ",
    "NA", "NC", "NE", "NF", "NG", "NI", "NL", "NO", "NP", "NR", "NU", "NZ", "OM", "PA", "PE", "PF",
    "PG", "PH", "PK", "PL", "PM", "PN", "PR", "PS", "PT", "PW", "PY", "QA", "RE", "RO", "RS", "RU",
    "RW", "SA", "SB", "SC", "SD", "SE", "SG", "SH", "SI", "SJ", "SK", "SL", "SM", "SN", "SO", "SR",
    "SS", "ST", "SV", "SX", "SY", "SZ", "TC", "TD", "TF", "TG", "TH", "TJ", "TK", "TL", "TM", "TN",
    "TO", "TR", "TT", "TV", "TW", "TZ", "UA", "UG", "UM", "US", "UY", "UZ", "VA", "VC", "VE", "VG",
    "VI", "VN", "VU", "WF", "WS", "XI", "YE", "YT", "ZA", "ZM", "ZW",
];

/// The member states of the European Union, by their codes of ISO 3166-1,
/// in the order of their codes. The help of a country field lists them
/// first, as most invoices of this program name one of them. Greece is
/// `GR` here, as in ISO 3166-1; only its VAT identifiers begin with `EL`.
pub const EU_COUNTRY_CODES: [&str; 27] = [
    "AT", "BE", "BG", "CY", "CZ", "DE", "DK", "EE", "ES", "FI", "FR", "GR", "HR", "HU", "IE", "IT",
    "LT", "LU", "LV", "MT", "NL", "PL", "PT", "RO", "SE", "SI", "SK",
];

/// The countries whose postal codes and places the program holds a table of,
/// in the order of their codes. An address is confirmed and its country
/// worked out only for these, and the tax law of a country is checked only
/// where the country is one of them.
pub const PLACE_TABLE_COUNTRIES: [&str; 4] = ["AT", "CH", "DE", "FR"];

/// The currencies the help of a currency field lists: the ten most traded
/// in the Triennial Central Bank Survey of the Bank for International
/// Settlements of April 2025 (table 25.2, turnover by currency), the euro
/// first, the others by their turnover there. Every other code of
/// [`CURRENCY_CODES`] is valid as well; a currency is added here with its
/// reason in the plan.
pub const COMMON_CURRENCY_CODES: [&str; 10] = [
    "EUR", "USD", "JPY", "GBP", "CNY", "CHF", "AUD", "CAD", "HKD", "SGD",
];

/// The currency codes the standard allows (rule BR-CL-04): the alphabetic
/// codes of ISO 4217, in the order of the rule.
pub const CURRENCY_CODES: [&str; 178] = [
    "AED", "AFN", "ALL", "AMD", "AOA", "ARS", "AUD", "AWG", "AZN", "BAM", "BBD", "BDT", "BHD",
    "BIF", "BMD", "BND", "BOB", "BOV", "BRL", "BSD", "BTN", "BWP", "BYN", "BZD", "CAD", "CDF",
    "CHE", "CHF", "CHW", "CLF", "CLP", "CNH", "CNY", "COP", "COU", "CRC", "CUP", "CVE", "CZK",
    "DJF", "DKK", "DOP", "DZD", "EGP", "ERN", "ETB", "EUR", "FJD", "FKP", "GBP", "GEL", "GHS",
    "GIP", "GMD", "GNF", "GTQ", "GYD", "HKD", "HNL", "HTG", "HUF", "IDR", "ILS", "INR", "IQD",
    "IRR", "ISK", "JMD", "JOD", "JPY", "KES", "KGS", "KHR", "KMF", "KPW", "KRW", "KWD", "KYD",
    "KZT", "LAK", "LBP", "LKR", "LRD", "LSL", "LYD", "MAD", "MDL", "MGA", "MKD", "MMK", "MNT",
    "MOP", "MRU", "MUR", "MVR", "MWK", "MXN", "MXV", "MYR", "MZN", "NAD", "NGN", "NIO", "NOK",
    "NPR", "NZD", "OMR", "PAB", "PEN", "PGK", "PHP", "PKR", "PLN", "PYG", "QAR", "RON", "RSD",
    "RUB", "RWF", "SAR", "SBD", "SCR", "SDG", "SEK", "SGD", "SHP", "SLE", "SOS", "SRD", "SSP",
    "STN", "SVC", "SYP", "SZL", "THB", "TJS", "TMT", "TND", "TOP", "TRY", "TTD", "TWD", "TZS",
    "UAH", "UGX", "USD", "USN", "UYI", "UYU", "UYW", "UZS", "VES", "VED", "VND", "VUV", "WST",
    "XAF", "XAG", "XAU", "XBA", "XBB", "XBC", "XBD", "XCD", "XCG", "XDR", "XOF", "XPD", "XPF",
    "XPT", "XSU", "XTS", "XUA", "XXX", "YER", "ZAR", "ZMW", "ZWG",
];

/// A currency, as an alphabetic code of ISO 4217 that the standard allows
/// (EUR, USD).
///
/// | Given | Result                              |
/// |-------|-------------------------------------|
/// | EUR   | the code                            |
/// | CHF   | the code                            |
/// | eur   | error, not three capital letters    |
/// | EURO  | error, not three capital letters    |
/// | VAT   | error, three capitals but no currency |
/// | DEM   | error, no longer a currency of ISO 4217 |
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrencyCode(LetterCode<CURRENCY_CODE_LENGTH>);

impl CurrencyCode {
    /// Takes a currency code the standard allows.
    ///
    /// # Errors
    ///
    /// [`ValueError::CodeForm`] for anything but three capital letters,
    /// [`ValueError::UnknownCurrency`] for a code outside the list.
    pub fn new(code: &str) -> Result<Self, ValueError> {
        let form = LetterCode::new(code)?;
        if !CURRENCY_CODES.contains(&code) {
            return Err(ValueError::UnknownCurrency(code.to_owned()));
        }
        Ok(Self(form))
    }

    /// The code as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

/// A country, as a code of [`COUNTRY_CODES`]: an alpha-2 code of ISO 3166-1
/// (DE, FR) or one of the few codes the standard allows beside them.
///
/// | Given   | Result                                   |
/// |---------|------------------------------------------|
/// | DE      | the code                                 |
/// | 1A      | the code: Kosovo, which has none of ISO  |
/// | XI      | the code: Northern Ireland               |
/// | ZZ      | error, two capitals but no country       |
/// | de      | error, the list writes capitals          |
/// | DEU     | error, the code of three letters         |
/// | (empty) | error                                    |
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountryCode(String);

impl CountryCode {
    /// Takes a country code the standard allows.
    ///
    /// # Errors
    ///
    /// [`ValueError::UnknownCountry`] for a code outside the list.
    pub fn new(code: &str) -> Result<Self, ValueError> {
        if !COUNTRY_CODES.contains(&code) {
            return Err(ValueError::UnknownCountry(code.to_owned()));
        }
        Ok(Self(code.to_owned()))
    }

    /// The code as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A code from a code list the model names but does not hold, such as the
/// invoice type (UNTDID 1001) or the unit of measure (UN/ECE Recommendation
/// 20). Any text is a valid form; the validation rules check it against its
/// list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Code(pub String);

/// The VAT category of an amount, from the part of UNTDID 5305 that EN 16931
/// allows (BR-CL-18).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VatCategory {
    /// S: standard or reduced rate.
    StandardRate,
    /// Z: zero rated goods.
    ZeroRated,
    /// E: exempt from VAT.
    Exempt,
    /// AE: VAT reverse charge.
    ReverseCharge,
    /// K: VAT exempt for an intra-community supply of goods and services.
    IntraCommunitySupply,
    /// G: free export item, VAT not charged.
    Export,
    /// O: services outside the scope of VAT.
    NotSubjectToVat,
    /// L: Canary Islands general indirect tax (IGIC).
    CanaryIslands,
    /// M: tax for production, services and importation in Ceuta and Melilla
    /// (IPSI).
    CeutaAndMelilla,
    /// B: transferred VAT, the split payment of Italy.
    TransferredVat,
}

impl VatCategory {
    /// Every category, in the order of the code list.
    pub const ALL: [Self; 10] = [
        Self::StandardRate,
        Self::ZeroRated,
        Self::Exempt,
        Self::ReverseCharge,
        Self::IntraCommunitySupply,
        Self::Export,
        Self::NotSubjectToVat,
        Self::CanaryIslands,
        Self::CeutaAndMelilla,
        Self::TransferredVat,
    ];

    /// The code of the category in UNTDID 5305.
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::StandardRate => "S",
            Self::ZeroRated => "Z",
            Self::Exempt => "E",
            Self::ReverseCharge => "AE",
            Self::IntraCommunitySupply => "K",
            Self::Export => "G",
            Self::NotSubjectToVat => "O",
            Self::CanaryIslands => "L",
            Self::CeutaAndMelilla => "M",
            Self::TransferredVat => "B",
        }
    }

    /// The category a code stands for; the comparison is exact, as in the
    /// code list.
    ///
    /// # Errors
    ///
    /// [`ValueError::UnknownVatCategory`] for a code that is none of the ten.
    pub fn from_code(code: &str) -> Result<Self, ValueError> {
        Self::ALL
            .into_iter()
            .find(|category| category.code() == code)
            .ok_or_else(|| ValueError::UnknownVatCategory(code.to_owned()))
    }
}

/// An identifier the standard gives no scheme, such as the invoice number or
/// a VAT identifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identifier(pub String);

/// An identifier that may name the scheme it is formed after, such as a
/// register number with the code of its register.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionalSchemeIdentifier {
    /// The identifier itself.
    pub content: String,
    /// The scheme it is formed after.
    pub scheme: Option<String>,
}

/// An identifier that must name the scheme it is formed after: the electronic
/// addresses and the item standard identifier (BR-62, BR-63, BR-64).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequiredSchemeIdentifier {
    /// The identifier itself.
    pub content: String,
    /// The scheme it is formed after.
    pub scheme: String,
}

/// A classification of an item: a code, the scheme it is taken from, and
/// optionally the version of that scheme (BR-65).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemClassification {
    /// The code.
    pub content: String,
    /// The scheme, from UNTDID 7143.
    pub scheme: String,
    /// The version of the scheme.
    pub scheme_version: Option<String>,
}

/// A file attached to the invoice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BinaryObject {
    /// The content of the file.
    pub content: Vec<u8>,
    /// The MIME type of the file, such as application/pdf.
    pub mime_code: String,
    /// The name of the file, unique within the invoice.
    pub filename: String,
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use rust_decimal::Decimal;

    use super::{
        Amount, COMMON_CURRENCY_CODES, COUNTRY_CODES, CURRENCY_CODE_LENGTH, CURRENCY_CODES,
        CountryCode, CurrencyCode, EU_COUNTRY_CODES, ValueError, VatCategory, is_capital_letters,
    };

    #[test]
    fn the_common_currencies_are_currencies_the_standard_allows() {
        for code in COMMON_CURRENCY_CODES {
            assert!(CURRENCY_CODES.contains(&code), "{code}");
        }
    }

    #[test]
    fn the_member_states_are_country_codes_in_order_each_once() {
        for code in EU_COUNTRY_CODES {
            assert!(COUNTRY_CODES.contains(&code), "{code}");
            assert!(CountryCode::new(code).is_ok(), "{code}");
        }
        assert!(EU_COUNTRY_CODES.is_sorted_by(|before, after| before < after));
    }

    fn decimal(text: &str) -> Decimal {
        Decimal::from_str(text).unwrap_or_else(|error| unreachable!("{text}: {error}"))
    }

    #[test]
    fn amounts_follow_their_table() {
        for (given, kept) in [
            ("10.25", Some("10.25")),
            ("10", Some("10")),
            ("-3.10", Some("-3.1")),
            ("10.250", Some("10.25")),
            ("10.00", Some("10")),
            ("10.255", None),
            ("0.001", None),
        ] {
            let amount = Amount::new(decimal(given)).ok();
            assert_eq!(
                amount.map(|amount| amount.value().to_string()),
                kept.map(str::to_owned),
                "{given}"
            );
        }
    }

    #[test]
    fn capital_letters_follow_their_table() {
        for (given, accepted) in [
            ("EUR", true),
            ("eur", false),
            ("EU", false),
            ("EURO", false),
            ("EÜR", false),
            ("E1R", false),
            ("", false),
        ] {
            assert_eq!(
                is_capital_letters(given, CURRENCY_CODE_LENGTH),
                accepted,
                "{given}"
            );
        }
    }

    #[test]
    fn codes_are_checked_for_their_length() {
        assert!(CurrencyCode::new("EUR").is_ok());
        assert!(CurrencyCode::new("CHF").is_ok());
        for code in ["eur", "EURO"] {
            assert!(
                matches!(CurrencyCode::new(code), Err(ValueError::CodeForm { .. })),
                "{code}"
            );
        }
        for code in ["VAT", "DEM"] {
            assert!(
                matches!(CurrencyCode::new(code), Err(ValueError::UnknownCurrency(_))),
                "{code}"
            );
        }
        assert!(CurrencyCode::new("DE").is_err());
    }

    #[test]
    fn a_country_code_is_one_of_the_list_of_the_standard() {
        for code in COUNTRY_CODES {
            assert_eq!(
                CountryCode::new(code).map(|c| c.as_str().to_owned()),
                Ok(code.to_owned())
            );
        }
        for code in ["ZZ", "de", "DEU", "", "D", " DE", "1a"] {
            assert_eq!(
                CountryCode::new(code),
                Err(ValueError::UnknownCountry(code.to_owned())),
                "{code}"
            );
        }
    }

    #[test]
    fn every_vat_category_reads_back_from_its_code() {
        for category in VatCategory::ALL {
            assert_eq!(VatCategory::from_code(category.code()), Ok(category));
        }
    }

    #[test]
    fn the_vat_categories_are_those_of_the_code_list() {
        let codes: Vec<&str> = VatCategory::ALL
            .iter()
            .map(|category| category.code())
            .collect();
        assert_eq!(codes, ["S", "Z", "E", "AE", "K", "G", "O", "L", "M", "B"]);
    }

    #[test]
    fn unknown_or_differently_written_vat_codes_are_refused() {
        for code in ["s", "X", "", "AE ", "VAT"] {
            assert!(VatCategory::from_code(code).is_err(), "{code:?}");
        }
    }
}
