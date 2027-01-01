// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The closed code lists of the standard that are too long to stand among
//! the other values, each as the rule of EN 16931 that names it lists its
//! codes, in the order of the rule, and the codes of each that invoices
//! commonly use, which the interface names and offers first.

/// The codes that say which day VAT becomes chargeable on (BT-8, rule BR-CL-06):
/// the part of UNTDID 2005 the standard allows. The CII syntax writes them
/// with codes of UNTDID 2475; a draft holds those of the model.
pub static VAT_POINT_DATE_CODES: [&str; 3] = ["3", "35", "432"];

/// The kinds a file attached to an invoice may be of (BT-125, rule BR-CL-24), as
/// MIME types: PDF, PNG, JPEG, CSV, and the tables of Office Open XML and of
/// `OpenDocument`.
pub static ATTACHED_DOCUMENT_KINDS: [&str; 6] = [
    "application/pdf",
    "image/png",
    "image/jpeg",
    "text/csv",
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    "application/vnd.oasis.opendocument.spreadsheet",
];

/// The codes of the subject of an invoice note (BT-21, rule BR-CL-08):
/// UNTDID 4451.
pub static NOTE_SUBJECT_CODES: [&str; 401] = [
    "AAA", "AAB", "AAC", "AAD", "AAE", "AAF", "AAG", "AAI", "AAJ", "AAK", "AAL", "AAM", "AAN",
    "AAO", "AAP", "AAQ", "AAR", "AAS", "AAT", "AAU", "AAV", "AAW", "AAX", "AAY", "AAZ", "ABA",
    "ABB", "ABC", "ABD", "ABE", "ABF", "ABG", "ABH", "ABI", "ABJ", "ABK", "ABL", "ABM", "ABN",
    "ABO", "ABP", "ABQ", "ABR", "ABS", "ABT", "ABU", "ABV", "ABW", "ABX", "ABZ", "ACA", "ACB",
    "ACC", "ACD", "ACE", "ACF", "ACG", "ACH", "ACI", "ACJ", "ACK", "ACL", "ACM", "ACN", "ACO",
    "ACP", "ACQ", "ACR", "ACS", "ACT", "ACU", "ACV", "ACW", "ACX", "ACY", "ACZ", "ADA", "ADB",
    "ADC", "ADD", "ADE", "ADF", "ADG", "ADH", "ADI", "ADJ", "ADK", "ADL", "ADM", "ADN", "ADO",
    "ADP", "ADQ", "ADR", "ADS", "ADT", "ADU", "ADV", "ADW", "ADX", "ADY", "ADZ", "AEA", "AEB",
    "AEC", "AED", "AEE", "AEF", "AEG", "AEH", "AEI", "AEJ", "AEK", "AEL", "AEM", "AEN", "AEO",
    "AEP", "AEQ", "AER", "AES", "AET", "AEU", "AEV", "AEW", "AEX", "AEY", "AEZ", "AFA", "AFB",
    "AFC", "AFD", "AFE", "AFF", "AFG", "AFH", "AFI", "AFJ", "AFK", "AFL", "AFM", "AFN", "AFO",
    "AFP", "AFQ", "AFR", "AFS", "AFT", "AFU", "AFV", "AFW", "AFX", "AFY", "AFZ", "AGA", "AGB",
    "AGC", "AGD", "AGE", "AGF", "AGG", "AGH", "AGI", "AGJ", "AGK", "AGL", "AGM", "AGN", "AGO",
    "AGP", "AGQ", "AGR", "AGS", "AGT", "AGU", "AGV", "AGW", "AGX", "AGY", "AGZ", "AHA", "AHB",
    "AHC", "AHD", "AHE", "AHF", "AHG", "AHH", "AHI", "AHJ", "AHK", "AHL", "AHM", "AHN", "AHO",
    "AHP", "AHQ", "AHR", "AHS", "AHT", "AHU", "AHV", "AHW", "AHX", "AHY", "AHZ", "AIA", "AIB",
    "AIC", "AID", "AIE", "AIF", "AIG", "AIH", "AII", "AIJ", "AIK", "AIL", "AIM", "AIN", "AIO",
    "AIP", "AIQ", "AIR", "AIS", "AIT", "AIU", "AIV", "AIW", "AIX", "AIY", "AIZ", "AJA", "AJB",
    "ALC", "ALD", "ALE", "ALF", "ALG", "ALH", "ALI", "ALJ", "ALK", "ALL", "ALM", "ALN", "ALO",
    "ALP", "ALQ", "ARR", "ARS", "AUT", "AUU", "AUV", "AUW", "AUX", "AUY", "AUZ", "AVA", "AVB",
    "AVC", "AVD", "AVE", "AVF", "BAG", "BAH", "BAI", "BAJ", "BAK", "BAL", "BAM", "BAN", "BAO",
    "BAP", "BAQ", "BAR", "BAS", "BAT", "BAU", "BAV", "BAW", "BAX", "BAY", "BAZ", "BBA", "BBB",
    "BLC", "BLD", "BLE", "BLF", "BLG", "BLH", "BLI", "BLJ", "BLK", "BLL", "BLM", "BLN", "BLO",
    "BLP", "BLQ", "BLR", "BLS", "BLT", "BLU", "BLV", "BLW", "BLX", "BLY", "BLZ", "BMA", "BMB",
    "BMC", "BMD", "BME", "BMF", "BMG", "BMH", "CCI", "CCJ", "CCK", "CCL", "CCM", "CCN", "CCO",
    "CEX", "CHG", "CIP", "CLP", "CLR", "COI", "CUR", "CUS", "DAR", "DCL", "DEL", "DIN", "DOC",
    "DUT", "EUR", "FBC", "GBL", "GEN", "GS7", "HAN", "HAZ", "ICN", "IIN", "IMI", "IND", "INS",
    "INV", "IRP", "ITR", "ITS", "LAN", "LIN", "LOI", "MCO", "MDH", "MKS", "ORI", "OSI", "PAC",
    "PAI", "PAY", "PKG", "PKT", "PMD", "PMT", "PRD", "PRF", "PRI", "PUR", "QIN", "QQD", "QUT",
    "RAH", "REG", "RET", "REV", "RQR", "SAF", "SIC", "SIN", "SLR", "SPA", "SPG", "SPH", "SPP",
    "SPT", "SRN", "SSR", "SUR", "TCA", "TDT", "TRA", "TRR", "TXD", "WHI", "ZZZ",
];

/// The subjects of notes invoices commonly name.
pub static COMMON_NOTE_SUBJECT_CODES: [&str; 7] = ["AAB", "AAI", "ABL", "PMT", "REG", "SUR", "TXD"];

/// The codes of the means of payment (BT-81, rule BR-CL-16): UNTDID 4461.
pub static PAYMENT_MEANS_CODES: [&str; 84] = [
    "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16", "17",
    "18", "19", "20", "21", "22", "23", "24", "25", "26", "27", "28", "29", "30", "31", "32", "33",
    "34", "35", "36", "37", "38", "39", "40", "41", "42", "43", "44", "45", "46", "47", "48", "49",
    "50", "51", "52", "53", "54", "55", "56", "57", "58", "59", "60", "61", "62", "63", "64", "65",
    "66", "67", "68", "69", "70", "74", "75", "76", "77", "78", "91", "92", "93", "94", "95", "96",
    "97", "98", "ZZZ",
];

/// The means of payment invoices commonly name: cash, card, transfers and
/// direct debits, and a payment agreed or settled otherwise.
pub static COMMON_PAYMENT_MEANS_CODES: [&str; 10] =
    ["1", "10", "30", "42", "48", "49", "57", "58", "59", "97"];

/// The codes of the reason for an allowance (BT-98, BT-140, rule BR-CL-19):
/// the part of UNTDID 5189 the standard allows. The list is short, so the
/// interface names every code.
pub static ALLOWANCE_REASON_CODES: [&str; 19] = [
    "41", "42", "60", "62", "63", "64", "65", "66", "67", "68", "70", "71", "88", "95", "100",
    "102", "103", "104", "105",
];

/// The codes of the reason for a charge (BT-105, BT-145, rule BR-CL-20):
/// UNTDID 7161.
pub static CHARGE_REASON_CODES: [&str; 178] = [
    "AA", "AAA", "AAC", "AAD", "AAE", "AAF", "AAH", "AAI", "AAS", "AAT", "AAV", "AAY", "AAZ",
    "ABA", "ABB", "ABC", "ABD", "ABF", "ABK", "ABL", "ABN", "ABR", "ABS", "ABT", "ABU", "ACF",
    "ACG", "ACH", "ACI", "ACJ", "ACK", "ACL", "ACM", "ACS", "ADC", "ADE", "ADJ", "ADK", "ADL",
    "ADM", "ADN", "ADO", "ADP", "ADQ", "ADR", "ADT", "ADW", "ADY", "ADZ", "AEA", "AEB", "AEC",
    "AED", "AEF", "AEH", "AEI", "AEJ", "AEK", "AEL", "AEM", "AEN", "AEO", "AEP", "AES", "AET",
    "AEU", "AEV", "AEW", "AEX", "AEY", "AEZ", "AJ", "AU", "CA", "CAB", "CAD", "CAE", "CAF", "CAI",
    "CAJ", "CAK", "CAL", "CAM", "CAN", "CAO", "CAP", "CAQ", "CAR", "CAS", "CAT", "CAU", "CAV",
    "CAW", "CAX", "CAY", "CAZ", "CD", "CG", "CS", "CT", "DAB", "DAD", "DAC", "DAF", "DAG", "DAH",
    "DAI", "DAJ", "DAK", "DAL", "DAM", "DAN", "DAO", "DAP", "DAQ", "DL", "EG", "EP", "ER", "FAA",
    "FAB", "FAC", "FC", "FH", "FI", "GAA", "HAA", "HD", "HH", "IAA", "IAB", "ID", "IF", "IR", "IS",
    "KO", "L1", "LA", "LAA", "LAB", "LF", "MAE", "MI", "ML", "NAA", "OA", "PA", "PAA", "PC", "PL",
    "PRV", "RAB", "RAC", "RAD", "RAF", "RE", "RF", "RH", "RV", "SA", "SAA", "SAD", "SAE", "SAI",
    "SG", "SH", "SM", "SU", "TAB", "TAC", "TT", "TV", "V1", "V2", "WH", "XAA", "YY", "ZZZ",
];

/// The reasons for a charge invoices commonly name: freight, packing,
/// shipping, labelling, financing, other services, and one agreed between
/// the parties.
pub static COMMON_CHARGE_REASON_CODES: [&str; 7] = ["ADR", "FC", "FI", "LA", "PC", "SAA", "ZZZ"];

/// The codes of the reason for an exemption from VAT (BT-121, rule
/// BR-CL-22): the VATEX list. The rule compares them without regard to
/// case.
pub static VAT_EXEMPTION_REASON_CODES: [&str; 106] = [
    "VATEX-EU-79-C",
    "VATEX-EU-132",
    "VATEX-EU-132-1A",
    "VATEX-EU-132-1B",
    "VATEX-EU-132-1C",
    "VATEX-EU-132-1D",
    "VATEX-EU-132-1E",
    "VATEX-EU-132-1F",
    "VATEX-EU-132-1G",
    "VATEX-EU-132-1H",
    "VATEX-EU-132-1I",
    "VATEX-EU-132-1J",
    "VATEX-EU-132-1K",
    "VATEX-EU-132-1L",
    "VATEX-EU-132-1M",
    "VATEX-EU-132-1N",
    "VATEX-EU-132-1O",
    "VATEX-EU-132-1P",
    "VATEX-EU-132-1Q",
    "VATEX-EU-135-1",
    "VATEX-EU-143",
    "VATEX-EU-143-1A",
    "VATEX-EU-143-1B",
    "VATEX-EU-143-1C",
    "VATEX-EU-143-1D",
    "VATEX-EU-143-1E",
    "VATEX-EU-143-1F",
    "VATEX-EU-143-1FA",
    "VATEX-EU-143-1G",
    "VATEX-EU-143-1H",
    "VATEX-EU-143-1I",
    "VATEX-EU-143-1J",
    "VATEX-EU-143-1K",
    "VATEX-EU-143-1L",
    "VATEX-EU-144",
    "VATEX-EU-146-1E",
    "VATEX-EU-159",
    "VATEX-EU-309",
    "VATEX-EU-148",
    "VATEX-EU-148-A",
    "VATEX-EU-148-B",
    "VATEX-EU-148-C",
    "VATEX-EU-148-D",
    "VATEX-EU-148-E",
    "VATEX-EU-148-F",
    "VATEX-EU-148-G",
    "VATEX-EU-151",
    "VATEX-EU-151-1A",
    "VATEX-EU-151-1AA",
    "VATEX-EU-151-1B",
    "VATEX-EU-151-1C",
    "VATEX-EU-151-1D",
    "VATEX-EU-151-1E",
    "VATEX-EU-G",
    "VATEX-EU-O",
    "VATEX-EU-IC",
    "VATEX-EU-AE",
    "VATEX-EU-D",
    "VATEX-EU-F",
    "VATEX-EU-I",
    "VATEX-EU-J",
    "VATEX-FR-FRANCHISE",
    "VATEX-FR-CNWVAT",
    "VATEX-EU-153",
    "VATEX-FR-CGI261-1",
    "VATEX-FR-CGI261-2",
    "VATEX-FR-CGI261-3",
    "VATEX-FR-CGI261-4",
    "VATEX-FR-CGI261-5",
    "VATEX-FR-CGI261-7",
    "VATEX-FR-CGI261-8",
    "VATEX-FR-CGI261A",
    "VATEX-FR-CGI261B",
    "VATEX-FR-CGI261C-1",
    "VATEX-FR-CGI261C-2",
    "VATEX-FR-CGI261C-3",
    "VATEX-FR-CGI261D-1",
    "VATEX-FR-CGI261D-1BIS",
    "VATEX-FR-CGI261D-2",
    "VATEX-FR-CGI261D-3",
    "VATEX-FR-CGI261D-4",
    "VATEX-FR-CGI261E-1",
    "VATEX-FR-CGI261E-2",
    "VATEX-FR-CGI277A",
    "VATEX-FR-CGI275",
    "VATEX-FR-298SEXDECIESA",
    "VATEX-FR-CGI295",
    "VATEX-FR-AE",
    "VATEX-ES-N1",
    "VATEX-ES-N2",
    "VATEX-ES-IVA20",
    "VATEX-ES-IVA21",
    "VATEX-ES-IVA22",
    "VATEX-ES-IVA23/24",
    "VATEX-ES-IVA25",
    "VATEX-ES-IVA140BIS",
    "VATEX-ES-OTROS",
    "VATEX-ES-IGIC1TR",
    "VATEX-ES-IGIC11",
    "VATEX-ES-IGIC12",
    "VATEX-ES-IGIC13",
    "VATEX-ES-IGIC25",
    "VATEX-ES-IGIC47",
    "VATEX-ES-IGIC90",
    "VATEX-ES-IPSI7",
    "VATEX-ES-IPSI8",
];

/// The reasons for an exemption invoices commonly name: the articles of
/// the VAT directive on exemptions, export, a supply within the Union,
/// a supply outside the scope of VAT, and the reverse charge.
pub static COMMON_VAT_EXEMPTION_REASON_CODES: [&str; 8] = [
    "VATEX-EU-132",
    "VATEX-EU-143",
    "VATEX-EU-148",
    "VATEX-EU-151",
    "VATEX-EU-G",
    "VATEX-EU-O",
    "VATEX-EU-IC",
    "VATEX-EU-AE",
];

#[cfg(test)]
mod tests {
    use super::{
        CHARGE_REASON_CODES, COMMON_CHARGE_REASON_CODES, COMMON_NOTE_SUBJECT_CODES,
        COMMON_PAYMENT_MEANS_CODES, COMMON_VAT_EXEMPTION_REASON_CODES, NOTE_SUBJECT_CODES,
        PAYMENT_MEANS_CODES, VAT_EXEMPTION_REASON_CODES,
    };

    /// Each common code is a code of its list, once, and stands in the
    /// order of the list.
    #[test]
    fn the_common_codes_are_codes_of_their_list_each_once_in_its_order() {
        let lists: [(&[&str], &[&str]); 4] = [
            (&COMMON_NOTE_SUBJECT_CODES, &NOTE_SUBJECT_CODES),
            (&COMMON_PAYMENT_MEANS_CODES, &PAYMENT_MEANS_CODES),
            (&COMMON_CHARGE_REASON_CODES, &CHARGE_REASON_CODES),
            (
                &COMMON_VAT_EXEMPTION_REASON_CODES,
                &VAT_EXEMPTION_REASON_CODES,
            ),
        ];
        for (common, all) in lists {
            let places: Vec<Option<usize>> = common
                .iter()
                .map(|code| all.iter().position(|listed| listed == code))
                .collect();
            assert!(places.iter().all(Option::is_some), "{common:?}");
            assert!(
                places.windows(2).all(|pair| pair[0] < pair[1]),
                "{common:?}"
            );
        }
    }
}
