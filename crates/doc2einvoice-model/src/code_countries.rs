// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The countries codes of a list belong to, where a code belongs to some:
//! the schemes of identifiers and electronic addresses a country issues,
//! and the reasons for an exemption from VAT the law of one country names.
//! The interface offers the codes of the country at hand first and all
//! others after them; it hides none.
//!
//! These countries are derived, not taken from a list: the lists name the
//! country of a scheme only in its name, if at all. A scheme is given a
//! country only where its name names that country or a place in it, as
//! "France Telecom" or "Auckland", or names a registry, an authority or a
//! number of that country alone, such as "SIRENE" or "Leitweg-ID"; where
//! the name leaves the country open, as "ICO" for the Czech and the Slovak
//! number, the registration of the scheme decides. Every other scheme, such
//! as a network, a company named without a country, or one used across
//! borders as the GLN, belongs to no country, and is then offered after
//! those of the country at hand.

/// The countries the schemes of the lists of electronic addresses (CEF EAS)
/// and of identifiers (ISO/IEC 6523 ICD) belong to, by their code, each with
/// its English name as the list gives it, against which the country was
/// read. The two lists give a code they share the same scheme. Every code of
/// both lists stands here once, a scheme of no country with none.
pub static SCHEME_COUNTRIES: [(&str, &[&str]); 293] = [
    // System Information et Repertoire des Entreprises et des Etablissements: SIRENE
    ("0002", &["FR"]),
    // Codification Numerique des Etablissements Financiers En Belgique
    ("0003", &["BE"]),
    // NBS/OSI NETWORK
    ("0004", &[]),
    // USA FED GOV OSI NETWORK
    ("0005", &["US"]),
    // USA DOD OSI NETWORK
    ("0006", &["US"]),
    // Organisationsnummer
    ("0007", &["SE"]),
    // LE NUMERO NATIONAL
    ("0008", &[]),
    // SIRET-CODE
    ("0009", &["FR"]),
    // Organizational Identifiers for Structured Names under ISO 9541 Part 2
    ("0010", &[]),
    // International Code Designator for the Identification of OSI-based, Amateur Radio
    // Organizations, Network Objects and Application Services.
    ("0011", &[]),
    // European Computer Manufacturers Association: ECMA
    ("0012", &[]),
    // VSA FTP CODE (FTP = File Transfer Protocol)
    ("0013", &[]),
    // NIST/OSI Implementors' Workshop
    ("0014", &[]),
    // Electronic Data Interchange: EDI
    ("0015", &[]),
    // EWOS Object Identifiers
    ("0016", &[]),
    // COMMON LANGUAGE
    ("0017", &[]),
    // SNA/OSI Network
    ("0018", &[]),
    // Air Transport Industry Services Communications Network
    ("0019", &[]),
    // European Laboratory for Particle Physics: CERN
    ("0020", &[]),
    // SOCIETY FOR WORLDWIDE INTERBANK FINANCIAL, TELECOMMUNICATION S.W.I.F.T.
    ("0021", &[]),
    // OSF Distributed Computing Object Identification
    ("0022", &[]),
    // Nordic University and Research Network: NORDUnet
    ("0023", &[]),
    // Digital Equipment Corporation: DEC
    ("0024", &[]),
    // OSI ASIA-OCEANIA WORKSHOP
    ("0025", &[]),
    // NATO ISO 6523 ICDE coding scheme
    ("0026", &[]),
    // Aeronautical Telecommunications Network (ATN)
    ("0027", &[]),
    // International Standard ISO 6523
    ("0028", &[]),
    // The All-Union Classifier of Enterprises and Organisations
    ("0029", &[]),
    // AT&T/OSI Network
    ("0030", &[]),
    // EDI Partner Identification Code
    ("0031", &[]),
    // Telecom Australia
    ("0032", &["AU"]),
    // S G W OSI Internetwork
    ("0033", &[]),
    // Reuter Open Address Standard
    ("0034", &[]),
    // ISO 6523 - ICD
    ("0035", &[]),
    // TeleTrust Object Identifiers
    ("0036", &[]),
    // LY-tunnus
    ("0037", &["FI"]),
    // The Australian GOSIP Network
    ("0038", &["AU"]),
    // The OZ DOD OSI Network
    ("0039", &["AU"]),
    // Unilever Group Companies
    ("0040", &[]),
    // Citicorp Global Information Network
    ("0041", &[]),
    // DBP Telekom Object Identifiers
    ("0042", &[]),
    // HydroNETT
    ("0043", &[]),
    // Thai Industrial Standards Institute (TISI)
    ("0044", &["TH"]),
    // ICI Company Identification System
    ("0045", &[]),
    // FUNLOC
    ("0046", &[]),
    // BULL ODI/DSA/UNIX Network
    ("0047", &[]),
    // OSINZ
    ("0048", &[]),
    // Auckland Area Health
    ("0049", &["NZ"]),
    // Firmenich
    ("0050", &[]),
    // AGFA-DIS
    ("0051", &[]),
    // Society of Motion Picture and Television Engineers (SMPTE)
    ("0052", &[]),
    // Migros_Network M_NETOPZ
    ("0053", &[]),
    // ISO6523 - ICDPCR
    ("0054", &[]),
    // Energy Net
    ("0055", &[]),
    // Nokia Object Identifiers (NOI)
    ("0056", &[]),
    // Saint Gobain
    ("0057", &[]),
    // Siemens Corporate Network
    ("0058", &[]),
    // DANZNET
    ("0059", &[]),
    // Data Universal Numbering System (D-U-N-S Number)
    ("0060", &[]),
    // SOFFEX OSI
    ("0061", &[]),
    // KPN OVN
    ("0062", &[]),
    // ascomOSINet
    ("0063", &[]),
    // UTC: Uniforme Transport Code
    ("0064", &[]),
    // SOLVAY OSI CODING
    ("0065", &[]),
    // Roche Corporate Network
    ("0066", &[]),
    // ZellwegerOSINet
    ("0067", &[]),
    // Intel Corporation OSI
    ("0068", &[]),
    // SITA Object Identifier Tree
    ("0069", &[]),
    // DaimlerChrysler Corporate Network
    ("0070", &[]),
    // LEGO /OSI NETWORK
    ("0071", &[]),
    // NAVISTAR/OSI Network
    ("0072", &[]),
    // ICD Formatted ATM address
    ("0073", &[]),
    // ARINC
    ("0074", &[]),
    // Alcanet/Alcatel-Alsthom Corporate Network
    ("0075", &[]),
    // Sistema Italiano di Identificazione di oggetti gestito da UNINFO
    ("0076", &["IT"]),
    // Sistema Italiano di Indirizzamento di Reti OSI Gestito da UNINFO
    ("0077", &["IT"]),
    // Mitel terminal or switching equipment
    ("0078", &[]),
    // ATM Forum
    ("0079", &[]),
    // UK National Health Service Scheme, (EDIRA compliant)
    ("0080", &["GB"]),
    // International NSAP
    ("0081", &[]),
    // Norwegian Telecommunications Authority's, NTA'S, EDI, identifier scheme (EDIRA compliant)
    ("0082", &["NO"]),
    // Advanced Telecommunications Modules Limited, Corporate Network
    ("0083", &[]),
    // Athens Chamber of Commerce & Industry Scheme (EDIRA compliant)
    ("0084", &["GR"]),
    // Swiss Chambers of Commerce Scheme (EDIRA) compliant
    ("0085", &["CH"]),
    // United States Council for International Business (USCIB) Scheme, (EDIRA compliant)
    ("0086", &["US"]),
    // National Federation of Chambers of Commerce & Industry of Belgium, Scheme (EDIRA compliant)
    ("0087", &["BE"]),
    // EAN Location Code
    ("0088", &[]),
    // The Association of British Chambers of Commerce Ltd. Scheme, (EDIRA compliant)
    ("0089", &["GB"]),
    // Internet IP addressing - ISO 6523 ICD encoding
    ("0090", &[]),
    // Cisco Systems / OSI Network
    ("0091", &[]),
    // Revenue Canada Business Number Registration (EDIRA compliant)
    ("0093", &["CA"]),
    // DEUTSCHER INDUSTRIE- UND HANDELSTAG (DIHT) Scheme (EDIRA compliant)
    ("0094", &["DE"]),
    // Hewlett - Packard Company Internal AM Network
    ("0095", &[]),
    // The Danish Business Authority - P-number (DK:P)
    ("0096", &["DK"]),
    // FTI - Ediforum Italia, (EDIRA compliant)
    ("0097", &["IT"]),
    // CHAMBER OF COMMERCE TEL AVIV-JAFFA Scheme (EDIRA compliant)
    ("0098", &["IL"]),
    // Siemens Supervisory Systems Network
    ("0099", &[]),
    // PNG_ICD Scheme
    ("0100", &[]),
    // South African Code Allocation
    ("0101", &["ZA"]),
    // HEAG
    ("0102", &[]),
    // BT - ICD Coding System
    ("0104", &[]),
    // Portuguese Chamber of Commerce and Industry Scheme (EDIRA compliant)
    ("0105", &["PT"]),
    // Vereniging van Kamers van Koophandel en Fabrieken in Nederland (Association of Chambers of
    // Commerce and Industry in the Netherlands), Scheme (EDIRA compliant)
    ("0106", &["NL"]),
    // Association of Swedish Chambers of Commerce and Industry Scheme (EDIRA compliant)
    ("0107", &["SE"]),
    // Australian Chambers of Commerce and Industry Scheme (EDIRA compliant)
    ("0108", &["AU"]),
    // BellSouth ICD AESA (ATM End System Address)
    ("0109", &[]),
    // Bell Atlantic
    ("0110", &[]),
    // Object Identifiers
    ("0111", &[]),
    // ISO register for Standards producing Organizations
    ("0112", &[]),
    // OriginNet
    ("0113", &[]),
    // Check Point Software Technologies
    ("0114", &[]),
    // Pacific Bell Data Communications Network
    ("0115", &[]),
    // PSS Object Identifiers
    ("0116", &[]),
    // STENTOR-ICD CODING SYSTEM
    ("0117", &[]),
    // ATM-Network ZN'96
    ("0118", &[]),
    // MCI / OSI Network
    ("0119", &[]),
    // Advantis
    ("0120", &[]),
    // Affable Software Data Interchange Codes
    ("0121", &[]),
    // BB-DATA GmbH
    ("0122", &[]),
    // BASF Company ATM-Network
    ("0123", &[]),
    // IOTA Identifiers for Organizations for Telecommunications Addressing using the ICD system
    // format defined in ISO/IEC 8348
    ("0124", &[]),
    // Henkel Corporate Network (H-Net)
    ("0125", &[]),
    // GTE/OSI Network
    ("0126", &[]),
    // Dresdner Bank Corporate Network
    ("0127", &[]),
    // BCNR (Swiss Clearing Bank Number)
    ("0128", &["CH"]),
    // BPI (Swiss Business Partner Identification) code
    ("0129", &["CH"]),
    // Directorates of the European Commission
    ("0130", &[]),
    // Code for the Identification of National Organizations
    ("0131", &[]),
    // Certicom Object Identifiers
    ("0132", &[]),
    // TC68 OID
    ("0133", &[]),
    // Infonet Services Corporation
    ("0134", &[]),
    // SIA Object Identifiers
    ("0135", &[]),
    // Cable & Wireless Global ATM End-System Address Plan
    ("0136", &[]),
    // Global AESA scheme
    ("0137", &[]),
    // France Telecom ATM End System Address Plan
    ("0138", &["FR"]),
    // Savvis Communications AESA:.
    ("0139", &[]),
    // Toshiba Organizations, Partners, And Suppliers' (TOPAS) Code
    ("0140", &[]),
    // NATO Commercial and Government Entity system
    ("0141", &[]),
    // SECETI Object Identifiers
    ("0142", &[]),
    // EINESTEINet AG
    ("0143", &[]),
    // DoDAAC (Department of Defense Activity Address Code)
    ("0144", &["US"]),
    // DGCP (Direction Générale de la Comptabilité Publique) administrative accounting
    // identification scheme
    ("0145", &["FR"]),
    // DGI (Direction Générale des Impots) code
    ("0146", &["FR"]),
    // Standard Company Code
    ("0147", &[]),
    // ITU (International Telecommunications Union) Data Network Identification Codes (DNIC)
    ("0148", &[]),
    // Global Business Identifier
    ("0149", &[]),
    // Madge Networks Ltd- ICD ATM Addressing Scheme
    ("0150", &[]),
    // Australian Business Number (ABN) Scheme
    ("0151", &["AU"]),
    // Edira Scheme Identifier Code
    ("0152", &[]),
    // Concert Global Network Services ICD AESA
    ("0153", &[]),
    // Identification number of economic subjects: (ICO)
    ("0154", &["CZ"]),
    // Global Crossing AESA (ATM End System Address)
    ("0155", &[]),
    // AUNA
    ("0156", &[]),
    // ATM interconnection with the Dutch KPN Telecom
    ("0157", &["NL"]),
    // Identification number of economic subject (ICO) Act on State Statistics of 29 November 2001,
    // § 27
    ("0158", &["SK"]),
    // ACTALIS Object Identifiers
    ("0159", &[]),
    // GTIN - Global Trade Item Number
    ("0160", &[]),
    // ECCMA Open Technical Directory
    ("0161", &[]),
    // CEN/ISSS Object Identifier Scheme
    ("0162", &[]),
    // US-EPA Facility Identifier
    ("0163", &["US"]),
    // TELUS Corporation
    ("0164", &[]),
    // FIEIE Object identifiers
    ("0165", &[]),
    // Swissguide Identifier Scheme
    ("0166", &["CH"]),
    // Priority Telecom ATM End System Address Plan
    ("0167", &[]),
    // Vodafone Ireland OSI Addressing
    ("0168", &["IE"]),
    // Swiss Federal Business Identification Number. Central Business names Index (zefix)
    // Identification Number
    ("0169", &["CH"]),
    // Teikoku Company Code
    ("0170", &[]),
    // Luxembourg CP & CPS (Certification Policy and Certification Practice Statement) Index
    ("0171", &["LU"]),
    // Project Group “Lists of Properties” (PROLIST®)
    ("0172", &[]),
    // eCI@ss
    ("0173", &[]),
    // StepNexus
    ("0174", &[]),
    // Siemens AG
    ("0175", &[]),
    // Paradine GmbH
    ("0176", &[]),
    // Odette International Limited
    ("0177", &[]),
    // Route1 MobiNET
    ("0178", &[]),
    // Penango Object Identifiers
    ("0179", &[]),
    // Lithuanian military PKI
    ("0180", &["LT"]),
    // Numéro d'identification suisse des entreprises (IDE), Swiss Unique Business Identification
    // Number (UIDB)
    ("0183", &["CH"]),
    // DIGSTORG
    ("0184", &["DK"]),
    // Perceval Object Code
    ("0185", &[]),
    // TrustPoint Object Identifiers
    ("0186", &[]),
    // Amazon Unique Identification Scheme
    ("0187", &[]),
    // Corporate Number of The Social Security and Tax Number System
    ("0188", &["JP"]),
    // European Business Identifier (EBID)
    ("0189", &[]),
    // Dutch Originator's Identification Number
    ("0190", &["NL"]),
    // Centre of Registers and Information Systems of the Ministry of Justice
    ("0191", &["EE"]),
    // Enhetsregisteret ved Bronnoysundregisterne
    ("0192", &["NO"]),
    // UBL.BE party identifier
    ("0193", &["BE"]),
    // KOIOS Open Technical Dictionary
    ("0194", &[]),
    // Singapore UEN identifier
    ("0195", &["SG"]),
    // Kennitala - Iceland legal id for individuals and legal entities
    ("0196", &["IS"]),
    // APPLiA Pl Standard
    ("0197", &[]),
    // ERSTORG
    ("0198", &["DK"]),
    // Global legal entity identifier (GLEIF)
    ("0199", &[]),
    // Legal entity code (Lithuania)
    ("0200", &["LT"]),
    // Codice Univoco Unità Organizzativa iPA
    ("0201", &["IT"]),
    // Indirizzo di Posta Elettronica Certificata
    ("0202", &["IT"]),
    // eDelivery Network Participant identifier
    ("0203", &[]),
    // Leitweg-ID
    ("0204", &["DE"]),
    // CODDEST
    ("0205", &["IT"]),
    // Registre du Commerce et de l’Industrie : RCI
    ("0206", &[]),
    // PiLog Ontology Codification Identifier (POCI)
    ("0207", &[]),
    // Numero d'entreprise / ondernemingsnummer / Unternehmensnummer
    ("0208", &["BE"]),
    // GS1 identification keys
    ("0209", &[]),
    // CODICE FISCALE
    ("0210", &["IT"]),
    // PARTITA IVA
    ("0211", &["IT"]),
    // Finnish Organization Identifier
    ("0212", &["FI"]),
    // Finnish Organization Value Add Tax Identifier
    ("0213", &["FI"]),
    // Tradeplace TradePI Standard
    ("0214", &[]),
    // Net service ID
    ("0215", &[]),
    // OVTcode
    ("0216", &["FI"]),
    // The Netherlands Chamber of Commerce and Industry establishment number
    ("0217", &["NL"]),
    // Unified registration number (Latvia)
    ("0218", &["LV"]),
    // Taxpayer registration code (Latvia)
    ("0219", &["LV"]),
    // The Register of Natural Persons (Latvia)
    ("0220", &["LV"]),
    // The registered number of the qualified invoice issuer
    ("0221", &[]),
    // Metadata Registry Support
    ("0222", &[]),
    // EU based company
    ("0223", &[]),
    // FTCTC CODE ROUTAGE
    ("0224", &["FR"]),
    // FRCTC ELECTRONIC ADDRESS
    ("0225", &["FR"]),
    // FRCTC Particulier
    ("0226", &["FR"]),
    // NON - EU based company
    ("0227", &[]),
    // Répertoire des Entreprises et des Etablissements (RIDET)
    ("0228", &[]),
    // T.A.H.I.T.I (traitement automatique hiérarchisé des institutions de Tahiti et des îles)
    ("0229", &["PF"]),
    // National e-Invoicing Framework
    ("0230", &[]),
    // Single taxable company (France)
    ("0231", &["FR"]),
    // NOBB product number
    ("0232", &[]),
    // Elnummer
    ("0233", &[]),
    // Toimitusosoite ID
    ("0234", &["FI"]),
    // UAE Tax Identification Number (TIN)
    ("0235", &["AE"]),
    // ToimipaikkaID
    ("0236", &["FI"]),
    // CPR (Danish person civil registration number)
    ("0237", &["DK"]),
    // Plateforme.s agréée.s à la facturation électronique (PPF/PDP)
    ("0238", &["FR"]),
    // EAEU
    ("0239", &[]),
    // Register of legal persons (in French : Répertoire des personnes morales)
    ("0240", &[]),
    // Hitachi Rail
    ("0241", &[]),
    // OpenPeppol Service Provider Identification Scheme (SPIS)
    ("0242", &[]),
    // Business Partner Number (Catena-X)
    ("0243", &[]),
    // Tax Identification (Tax ID), Nigeria
    ("0244", &["NG"]),
    // Tax identification number (DIČ, Slovakia)
    ("0245", &["SK"]),
    // German Electronic Business Address
    ("0246", &["DE"]),
    // Name unknown
    ("0247", &[]),
    // Oman Value Added Tax Identification Number (VATIN)
    ("0248", &["OM"]),
    // The Chamber of Commerce & Industry St. Eustatius & Saba establishment number
    ("0249", &["BQ"]),
    // SECD - Siemens Energy Classification Dictionary
    ("0250", &[]),
    // The Bonaire Chamber of Commerce and Industry establishment number.
    ("0251", &["BQ"]),
    // Hungary VAT number
    ("9910", &["HU"]),
    // Business Registers Network
    ("9913", &[]),
    // Österreichische Umsatzsteuer-Identifikationsnummer
    ("9914", &["AT"]),
    // Österreichisches Verwaltungs- bzw. Organisationskennzeichen
    ("9915", &["AT"]),
    // SOCIETY FOR WORLDWIDE INTERBANK FINANCIAL, TELECOMMUNICATION S.W.I.F.T
    ("9918", &[]),
    // Kennziffer des Unternehmensregisters
    ("9919", &["AT"]),
    // Agencia Española de Administración Tributaria
    ("9920", &["ES"]),
    // Andorra VAT number
    ("9922", &["AD"]),
    // Albania VAT number
    ("9923", &["AL"]),
    // Bosnia and Herzegovina VAT number
    ("9924", &["BA"]),
    // Belgium VAT number
    ("9925", &["BE"]),
    // Bulgaria VAT number
    ("9926", &["BG"]),
    // Switzerland VAT number
    ("9927", &["CH"]),
    // Cyprus VAT number
    ("9928", &["CY"]),
    // Czech Republic VAT number
    ("9929", &["CZ"]),
    // Germany VAT number
    ("9930", &["DE"]),
    // Estonia VAT number
    ("9931", &["EE"]),
    // United Kingdom VAT number
    ("9932", &["GB"]),
    // Greece VAT number
    ("9933", &["GR"]),
    // Croatia VAT number
    ("9934", &["HR"]),
    // Ireland VAT number
    ("9935", &["IE"]),
    // Liechtenstein VAT number
    ("9936", &["LI"]),
    // Lithuania VAT number
    ("9937", &["LT"]),
    // Luxembourg VAT number
    ("9938", &["LU"]),
    // Latvia VAT number
    ("9939", &["LV"]),
    // Monaco VAT number
    ("9940", &["MC"]),
    // Montenegro VAT number
    ("9941", &["ME"]),
    // Macedonia, the former Yugoslav Republic of VAT number
    ("9942", &["MK"]),
    // Malta VAT number
    ("9943", &["MT"]),
    // Netherlands VAT number
    ("9944", &["NL"]),
    // Poland VAT number
    ("9945", &["PL"]),
    // Portugal VAT number
    ("9946", &["PT"]),
    // Romania VAT number
    ("9947", &["RO"]),
    // Serbia VAT number
    ("9948", &["RS"]),
    // Slovenia VAT number
    ("9949", &["SI"]),
    // Slovakia VAT number
    ("9950", &["SK"]),
    // San Marino VAT number
    ("9951", &["SM"]),
    // Turkey VAT number
    ("9952", &["TR"]),
    // Holy See (Vatican City State) VAT number
    ("9953", &["VA"]),
    // French VAT number
    ("9957", &["FR"]),
    // Employer Identification Number (EIN, USA)
    ("9959", &["US"]),
    // Taiwan Unified Business Number (UBN)
    ("9960", &["TW"]),
    // O.F.T.P. (ODETTE File Transfer Protocol)
    ("AN", &[]),
    // X.400 address for mail text
    ("AQ", &[]),
    // AS2 exchange
    ("AS", &[]),
    // File Transfer Protocol
    ("AU", &[]),
    // Electronic mail (SMTP)
    ("EM", &[]),
];

/// What the code of a reason for an exemption from VAT (CEF VATEX) begins
/// with, before the code of the country whose law it names, or `EU` for
/// the VAT Directive: `VATEX-FR-FRANCHISE` is a reason of French law.
const VAT_EXEMPTION_PREFIX: &str = "VATEX-";

/// What stands after that prefix in a reason of the VAT Directive, which
/// belongs to no single country.
const VAT_EXEMPTION_UNION: &str = "EU";

/// What separates the parts of the code of a reason for an exemption.
const VAT_EXEMPTION_SEPARATOR: char = '-';

/// The countries a scheme belongs to, by its code; none for a scheme of no
/// country and for a code neither list knows.
#[must_use]
pub fn scheme_countries(code: &str) -> &'static [&'static str] {
    SCHEME_COUNTRIES
        .iter()
        .find(|(scheme, _)| *scheme == code)
        .map_or(&[], |(_, countries)| *countries)
}

/// The country whose law a reason for an exemption from VAT names, as its
/// code names it.
///
/// | Code                 | Country                      |
/// | -------------------- | ---------------------------- |
/// | `VATEX-FR-FRANCHISE` | `FR`                         |
/// | `VATEX-ES-N1`        | `ES`                         |
/// | `VATEX-EU-79-C`      | none: the VAT Directive      |
/// | `VATEX-EU-G`         | none                         |
/// | `VATEX-FR`           | none: no reason after it     |
/// | `S`, `` (empty)      | none: no code of the list    |
#[must_use]
pub fn vat_exemption_country(code: &str) -> Option<&str> {
    let (country, reason) = code
        .strip_prefix(VAT_EXEMPTION_PREFIX)?
        .split_once(VAT_EXEMPTION_SEPARATOR)?;
    (country != VAT_EXEMPTION_UNION && !reason.is_empty()).then_some(country)
}

#[cfg(test)]
mod tests {
    use super::{SCHEME_COUNTRIES, scheme_countries, vat_exemption_country};
    use crate::{COUNTRY_CODES, EAS_CODES, ICD_CODES, VAT_EXEMPTION_REASON_CODES};

    #[test]
    fn every_scheme_of_both_lists_stands_once_and_no_other() {
        for code in EAS_CODES.iter().chain(&ICD_CODES) {
            let count = SCHEME_COUNTRIES
                .iter()
                .filter(|(scheme, _)| scheme == code)
                .count();
            assert_eq!(count, 1, "{code}");
        }
        for (scheme, _) in SCHEME_COUNTRIES {
            assert!(
                EAS_CODES.contains(&scheme) || ICD_CODES.contains(&scheme),
                "{scheme} is in neither list"
            );
        }
    }

    #[test]
    fn the_countries_of_the_schemes_are_countries_of_the_standard() {
        for (scheme, countries) in SCHEME_COUNTRIES {
            for country in countries {
                assert!(COUNTRY_CODES.contains(country), "{scheme}: {country}");
            }
        }
    }

    #[test]
    fn a_scheme_names_its_countries() {
        assert_eq!(scheme_countries("0204"), ["DE"]);
        assert_eq!(scheme_countries("9957"), ["FR"]);
        assert!(scheme_countries("0088").is_empty());
        assert!(scheme_countries("EM").is_empty());
        assert!(scheme_countries("XXXX").is_empty());
    }

    #[test]
    fn a_reason_for_an_exemption_follows_its_table() {
        let table = [
            ("VATEX-FR-FRANCHISE", Some("FR")),
            ("VATEX-ES-N1", Some("ES")),
            ("VATEX-EU-79-C", None),
            ("VATEX-EU-G", None),
            ("VATEX-FR", None),
            ("VATEX-FR-", None),
            ("S", None),
            ("", None),
        ];
        for (code, country) in table {
            assert_eq!(vat_exemption_country(code), country, "{code}");
        }
    }

    #[test]
    fn the_countries_of_the_reasons_are_countries_of_the_standard() {
        for code in VAT_EXEMPTION_REASON_CODES {
            if let Some(country) = vat_exemption_country(code) {
                assert!(COUNTRY_CODES.contains(&country), "{code}: {country}");
            }
        }
    }
}
