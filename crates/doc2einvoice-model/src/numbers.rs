// SPDX-FileCopyrightText: Maik-0000FF
// SPDX-License-Identifier: GPL-3.0-or-later

//! The numbers of the business terms and groups of EN 16931, each under a
//! name. Whatever names a term or a group in code takes its number from
//! here, so that a number stands in one place and reads as what it means.

/// The edition of EN 16931-1 whose business terms and groups these numbers
/// and the model follow.
pub const STANDARD_EDITION: &str = "EN 16931-1:2017+A1:2019";

/// The highest number of a business term in [`STANDARD_EDITION`].
pub const LAST_TERM: u16 = bt::DELIVER_TO_ADDRESS_LINE_3;

/// The numbers up to [`LAST_TERM`] the standard assigns no term: BT-4.
pub const UNASSIGNED_TERMS: [u16; 1] = [4];

/// The business groups are numbered from 1 to this.
pub const LAST_GROUP: u16 = bg::ITEM_ATTRIBUTE;

/// The numbers of the business terms, each under the name the standard gives
/// the term: 27 for BT-27, the name of the seller.
pub mod bt {
    /// BT-1, "Invoice number".
    pub const INVOICE_NUMBER: u16 = 1;
    /// BT-2, "Invoice issue date".
    pub const INVOICE_ISSUE_DATE: u16 = 2;
    /// BT-3, "Invoice type code".
    pub const INVOICE_TYPE_CODE: u16 = 3;
    /// BT-5, "Invoice currency code".
    pub const INVOICE_CURRENCY_CODE: u16 = 5;
    /// BT-6, "VAT accounting currency code".
    pub const VAT_ACCOUNTING_CURRENCY_CODE: u16 = 6;
    /// BT-7, "Value added tax point date".
    pub const VALUE_ADDED_TAX_POINT_DATE: u16 = 7;
    /// BT-8, "Value added tax point date code".
    pub const VALUE_ADDED_TAX_POINT_DATE_CODE: u16 = 8;
    /// BT-9, "Payment due date".
    pub const PAYMENT_DUE_DATE: u16 = 9;
    /// BT-10, "Buyer reference".
    pub const BUYER_REFERENCE: u16 = 10;
    /// BT-11, "Project reference".
    pub const PROJECT_REFERENCE: u16 = 11;
    /// BT-12, "Contract reference".
    pub const CONTRACT_REFERENCE: u16 = 12;
    /// BT-13, "Purchase order reference".
    pub const PURCHASE_ORDER_REFERENCE: u16 = 13;
    /// BT-14, "Sales order reference".
    pub const SALES_ORDER_REFERENCE: u16 = 14;
    /// BT-15, "Receiving advice reference".
    pub const RECEIVING_ADVICE_REFERENCE: u16 = 15;
    /// BT-16, "Despatch advice reference".
    pub const DESPATCH_ADVICE_REFERENCE: u16 = 16;
    /// BT-17, "Tender or lot reference".
    pub const TENDER_OR_LOT_REFERENCE: u16 = 17;
    /// BT-18, "Invoiced object identifier".
    pub const INVOICED_OBJECT_IDENTIFIER: u16 = 18;
    /// BT-19, "Buyer accounting reference".
    pub const BUYER_ACCOUNTING_REFERENCE: u16 = 19;
    /// BT-20, "Payment terms".
    pub const PAYMENT_TERMS: u16 = 20;
    /// BT-21, "Invoice note subject code".
    pub const INVOICE_NOTE_SUBJECT_CODE: u16 = 21;
    /// BT-22, "Invoice note".
    pub const INVOICE_NOTE: u16 = 22;
    /// BT-23, "Business process type".
    pub const BUSINESS_PROCESS_TYPE: u16 = 23;
    /// BT-24, "Specification identifier".
    pub const SPECIFICATION_IDENTIFIER: u16 = 24;
    /// BT-25, "Preceding Invoice reference".
    pub const PRECEDING_INVOICE_REFERENCE: u16 = 25;
    /// BT-26, "Preceding Invoice issue date".
    pub const PRECEDING_INVOICE_ISSUE_DATE: u16 = 26;
    /// BT-27, "Seller name".
    pub const SELLER_NAME: u16 = 27;
    /// BT-28, "Seller trading name".
    pub const SELLER_TRADING_NAME: u16 = 28;
    /// BT-29, "Seller identifier".
    pub const SELLER_IDENTIFIER: u16 = 29;
    /// BT-30, "Seller legal registration identifier".
    pub const SELLER_LEGAL_REGISTRATION_IDENTIFIER: u16 = 30;
    /// BT-31, "Seller VAT identifier".
    pub const SELLER_VAT_IDENTIFIER: u16 = 31;
    /// BT-32, "Seller tax registration identifier".
    pub const SELLER_TAX_REGISTRATION_IDENTIFIER: u16 = 32;
    /// BT-33, "Seller additional legal information".
    pub const SELLER_ADDITIONAL_LEGAL_INFORMATION: u16 = 33;
    /// BT-34, "Seller electronic address".
    pub const SELLER_ELECTRONIC_ADDRESS: u16 = 34;
    /// BT-35, "Seller address line 1".
    pub const SELLER_ADDRESS_LINE_1: u16 = 35;
    /// BT-36, "Seller address line 2".
    pub const SELLER_ADDRESS_LINE_2: u16 = 36;
    /// BT-37, "Seller city".
    pub const SELLER_CITY: u16 = 37;
    /// BT-38, "Seller post code".
    pub const SELLER_POST_CODE: u16 = 38;
    /// BT-39, "Seller country subdivision".
    pub const SELLER_COUNTRY_SUBDIVISION: u16 = 39;
    /// BT-40, "Seller country code".
    pub const SELLER_COUNTRY_CODE: u16 = 40;
    /// BT-41, "Seller contact point".
    pub const SELLER_CONTACT_POINT: u16 = 41;
    /// BT-42, "Seller contact telephone number".
    pub const SELLER_CONTACT_TELEPHONE_NUMBER: u16 = 42;
    /// BT-43, "Seller contact email address".
    pub const SELLER_CONTACT_EMAIL_ADDRESS: u16 = 43;
    /// BT-44, "Buyer name".
    pub const BUYER_NAME: u16 = 44;
    /// BT-45, "Buyer trading name".
    pub const BUYER_TRADING_NAME: u16 = 45;
    /// BT-46, "Buyer identifier".
    pub const BUYER_IDENTIFIER: u16 = 46;
    /// BT-47, "Buyer legal registration identifier".
    pub const BUYER_LEGAL_REGISTRATION_IDENTIFIER: u16 = 47;
    /// BT-48, "Buyer VAT identifier".
    pub const BUYER_VAT_IDENTIFIER: u16 = 48;
    /// BT-49, "Buyer electronic address".
    pub const BUYER_ELECTRONIC_ADDRESS: u16 = 49;
    /// BT-50, "Buyer address line 1".
    pub const BUYER_ADDRESS_LINE_1: u16 = 50;
    /// BT-51, "Buyer address line 2".
    pub const BUYER_ADDRESS_LINE_2: u16 = 51;
    /// BT-52, "Buyer city".
    pub const BUYER_CITY: u16 = 52;
    /// BT-53, "Buyer post code".
    pub const BUYER_POST_CODE: u16 = 53;
    /// BT-54, "Buyer country subdivision".
    pub const BUYER_COUNTRY_SUBDIVISION: u16 = 54;
    /// BT-55, "Buyer country code".
    pub const BUYER_COUNTRY_CODE: u16 = 55;
    /// BT-56, "Buyer contact point".
    pub const BUYER_CONTACT_POINT: u16 = 56;
    /// BT-57, "Buyer contact telephone number".
    pub const BUYER_CONTACT_TELEPHONE_NUMBER: u16 = 57;
    /// BT-58, "Buyer contact email address".
    pub const BUYER_CONTACT_EMAIL_ADDRESS: u16 = 58;
    /// BT-59, "Payee name".
    pub const PAYEE_NAME: u16 = 59;
    /// BT-60, "Payee identifier".
    pub const PAYEE_IDENTIFIER: u16 = 60;
    /// BT-61, "Payee legal registration identifier".
    pub const PAYEE_LEGAL_REGISTRATION_IDENTIFIER: u16 = 61;
    /// BT-62, "Seller tax representative name".
    pub const SELLER_TAX_REPRESENTATIVE_NAME: u16 = 62;
    /// BT-63, "Seller tax representative VAT identifier".
    pub const SELLER_TAX_REPRESENTATIVE_VAT_IDENTIFIER: u16 = 63;
    /// BT-64, "Tax representative address line 1".
    pub const TAX_REPRESENTATIVE_ADDRESS_LINE_1: u16 = 64;
    /// BT-65, "Tax representative address line 2".
    pub const TAX_REPRESENTATIVE_ADDRESS_LINE_2: u16 = 65;
    /// BT-66, "Tax representative city".
    pub const TAX_REPRESENTATIVE_CITY: u16 = 66;
    /// BT-67, "Tax representative post code".
    pub const TAX_REPRESENTATIVE_POST_CODE: u16 = 67;
    /// BT-68, "Tax representative country subdivision".
    pub const TAX_REPRESENTATIVE_COUNTRY_SUBDIVISION: u16 = 68;
    /// BT-69, "Tax representative country code".
    pub const TAX_REPRESENTATIVE_COUNTRY_CODE: u16 = 69;
    /// BT-70, "Deliver to party name".
    pub const DELIVER_TO_PARTY_NAME: u16 = 70;
    /// BT-71, "Deliver to location identifier".
    pub const DELIVER_TO_LOCATION_IDENTIFIER: u16 = 71;
    /// BT-72, "Actual delivery date".
    pub const ACTUAL_DELIVERY_DATE: u16 = 72;
    /// BT-73, "Invoicing period start date".
    pub const INVOICING_PERIOD_START_DATE: u16 = 73;
    /// BT-74, "Invoicing period end date".
    pub const INVOICING_PERIOD_END_DATE: u16 = 74;
    /// BT-75, "Deliver to address line 1".
    pub const DELIVER_TO_ADDRESS_LINE_1: u16 = 75;
    /// BT-76, "Deliver to address line 2".
    pub const DELIVER_TO_ADDRESS_LINE_2: u16 = 76;
    /// BT-77, "Deliver to city".
    pub const DELIVER_TO_CITY: u16 = 77;
    /// BT-78, "Deliver to post code".
    pub const DELIVER_TO_POST_CODE: u16 = 78;
    /// BT-79, "Deliver to country subdivision".
    pub const DELIVER_TO_COUNTRY_SUBDIVISION: u16 = 79;
    /// BT-80, "Deliver to country code".
    pub const DELIVER_TO_COUNTRY_CODE: u16 = 80;
    /// BT-81, "Payment means type code".
    pub const PAYMENT_MEANS_TYPE_CODE: u16 = 81;
    /// BT-82, "Payment means text".
    pub const PAYMENT_MEANS_TEXT: u16 = 82;
    /// BT-83, "Remittance information".
    pub const REMITTANCE_INFORMATION: u16 = 83;
    /// BT-84, "Payment account identifier".
    pub const PAYMENT_ACCOUNT_IDENTIFIER: u16 = 84;
    /// BT-85, "Payment account name".
    pub const PAYMENT_ACCOUNT_NAME: u16 = 85;
    /// BT-86, "Payment service provider identifier".
    pub const PAYMENT_SERVICE_PROVIDER_IDENTIFIER: u16 = 86;
    /// BT-87, "Payment card primary account number".
    pub const PAYMENT_CARD_PRIMARY_ACCOUNT_NUMBER: u16 = 87;
    /// BT-88, "Payment card holder name".
    pub const PAYMENT_CARD_HOLDER_NAME: u16 = 88;
    /// BT-89, "Mandate reference identifier".
    pub const MANDATE_REFERENCE_IDENTIFIER: u16 = 89;
    /// BT-90, "Bank assigned creditor identifier".
    pub const BANK_ASSIGNED_CREDITOR_IDENTIFIER: u16 = 90;
    /// BT-91, "Debited account identifier".
    pub const DEBITED_ACCOUNT_IDENTIFIER: u16 = 91;
    /// BT-92, "Document level allowance amount".
    pub const DOCUMENT_LEVEL_ALLOWANCE_AMOUNT: u16 = 92;
    /// BT-93, "Document level allowance base amount".
    pub const DOCUMENT_LEVEL_ALLOWANCE_BASE_AMOUNT: u16 = 93;
    /// BT-94, "Document level allowance percentage".
    pub const DOCUMENT_LEVEL_ALLOWANCE_PERCENTAGE: u16 = 94;
    /// BT-95, "Document level allowance VAT category code".
    pub const DOCUMENT_LEVEL_ALLOWANCE_VAT_CATEGORY_CODE: u16 = 95;
    /// BT-96, "Document level allowance VAT rate".
    pub const DOCUMENT_LEVEL_ALLOWANCE_VAT_RATE: u16 = 96;
    /// BT-97, "Document level allowance reason".
    pub const DOCUMENT_LEVEL_ALLOWANCE_REASON: u16 = 97;
    /// BT-98, "Document level allowance reason code".
    pub const DOCUMENT_LEVEL_ALLOWANCE_REASON_CODE: u16 = 98;
    /// BT-99, "Document level charge amount".
    pub const DOCUMENT_LEVEL_CHARGE_AMOUNT: u16 = 99;
    /// BT-100, "Document level charge base amount".
    pub const DOCUMENT_LEVEL_CHARGE_BASE_AMOUNT: u16 = 100;
    /// BT-101, "Document level charge percentage".
    pub const DOCUMENT_LEVEL_CHARGE_PERCENTAGE: u16 = 101;
    /// BT-102, "Document level charge VAT category code".
    pub const DOCUMENT_LEVEL_CHARGE_VAT_CATEGORY_CODE: u16 = 102;
    /// BT-103, "Document level charge VAT rate".
    pub const DOCUMENT_LEVEL_CHARGE_VAT_RATE: u16 = 103;
    /// BT-104, "Document level charge reason".
    pub const DOCUMENT_LEVEL_CHARGE_REASON: u16 = 104;
    /// BT-105, "Document level charge reason code".
    pub const DOCUMENT_LEVEL_CHARGE_REASON_CODE: u16 = 105;
    /// BT-106, "Sum of Invoice line net amount".
    pub const SUM_OF_INVOICE_LINE_NET_AMOUNT: u16 = 106;
    /// BT-107, "Sum of allowances on document level".
    pub const SUM_OF_ALLOWANCES_ON_DOCUMENT_LEVEL: u16 = 107;
    /// BT-108, "Sum of charges on document level".
    pub const SUM_OF_CHARGES_ON_DOCUMENT_LEVEL: u16 = 108;
    /// BT-109, "Invoice total amount without VAT".
    pub const INVOICE_TOTAL_AMOUNT_WITHOUT_VAT: u16 = 109;
    /// BT-110, "Invoice total VAT amount".
    pub const INVOICE_TOTAL_VAT_AMOUNT: u16 = 110;
    /// BT-111, "Invoice total VAT amount in accounting currency".
    pub const INVOICE_TOTAL_VAT_AMOUNT_IN_ACCOUNTING_CURRENCY: u16 = 111;
    /// BT-112, "Invoice total amount with VAT".
    pub const INVOICE_TOTAL_AMOUNT_WITH_VAT: u16 = 112;
    /// BT-113, "Paid amount".
    pub const PAID_AMOUNT: u16 = 113;
    /// BT-114, "Rounding amount".
    pub const ROUNDING_AMOUNT: u16 = 114;
    /// BT-115, "Amount due for payment".
    pub const AMOUNT_DUE_FOR_PAYMENT: u16 = 115;
    /// BT-116, "VAT category taxable amount".
    pub const VAT_CATEGORY_TAXABLE_AMOUNT: u16 = 116;
    /// BT-117, "VAT category tax amount".
    pub const VAT_CATEGORY_TAX_AMOUNT: u16 = 117;
    /// BT-118, "VAT category code".
    pub const VAT_CATEGORY_CODE: u16 = 118;
    /// BT-119, "VAT category rate".
    pub const VAT_CATEGORY_RATE: u16 = 119;
    /// BT-120, "VAT exemption reason text".
    pub const VAT_EXEMPTION_REASON_TEXT: u16 = 120;
    /// BT-121, "VAT exemption reason code".
    pub const VAT_EXEMPTION_REASON_CODE: u16 = 121;
    /// BT-122, "Supporting document reference".
    pub const SUPPORTING_DOCUMENT_REFERENCE: u16 = 122;
    /// BT-123, "Supporting document description".
    pub const SUPPORTING_DOCUMENT_DESCRIPTION: u16 = 123;
    /// BT-124, "External document location".
    pub const EXTERNAL_DOCUMENT_LOCATION: u16 = 124;
    /// BT-125, "Attached document".
    pub const ATTACHED_DOCUMENT: u16 = 125;
    /// BT-126, "Invoice line identifier".
    pub const INVOICE_LINE_IDENTIFIER: u16 = 126;
    /// BT-127, "Invoice line note".
    pub const INVOICE_LINE_NOTE: u16 = 127;
    /// BT-128, "Invoice line object identifier".
    pub const INVOICE_LINE_OBJECT_IDENTIFIER: u16 = 128;
    /// BT-129, "Invoiced quantity".
    pub const INVOICED_QUANTITY: u16 = 129;
    /// BT-130, "Invoiced quantity unit of measure code".
    pub const INVOICED_QUANTITY_UNIT_OF_MEASURE_CODE: u16 = 130;
    /// BT-131, "Invoice line net amount".
    pub const INVOICE_LINE_NET_AMOUNT: u16 = 131;
    /// BT-132, "Referenced purchase order line reference".
    pub const REFERENCED_PURCHASE_ORDER_LINE_REFERENCE: u16 = 132;
    /// BT-133, "Invoice line Buyer accounting reference".
    pub const INVOICE_LINE_BUYER_ACCOUNTING_REFERENCE: u16 = 133;
    /// BT-134, "Invoice line period start date".
    pub const INVOICE_LINE_PERIOD_START_DATE: u16 = 134;
    /// BT-135, "Invoice line period end date".
    pub const INVOICE_LINE_PERIOD_END_DATE: u16 = 135;
    /// BT-136, "Invoice line allowance amount".
    pub const INVOICE_LINE_ALLOWANCE_AMOUNT: u16 = 136;
    /// BT-137, "Invoice line allowance base amount".
    pub const INVOICE_LINE_ALLOWANCE_BASE_AMOUNT: u16 = 137;
    /// BT-138, "Invoice line allowance percentage".
    pub const INVOICE_LINE_ALLOWANCE_PERCENTAGE: u16 = 138;
    /// BT-139, "Invoice line allowance reason".
    pub const INVOICE_LINE_ALLOWANCE_REASON: u16 = 139;
    /// BT-140, "Invoice line allowance reason code".
    pub const INVOICE_LINE_ALLOWANCE_REASON_CODE: u16 = 140;
    /// BT-141, "Invoice line charge amount".
    pub const INVOICE_LINE_CHARGE_AMOUNT: u16 = 141;
    /// BT-142, "Invoice line charge base amount".
    pub const INVOICE_LINE_CHARGE_BASE_AMOUNT: u16 = 142;
    /// BT-143, "Invoice line charge percentage".
    pub const INVOICE_LINE_CHARGE_PERCENTAGE: u16 = 143;
    /// BT-144, "Invoice line charge reason".
    pub const INVOICE_LINE_CHARGE_REASON: u16 = 144;
    /// BT-145, "Invoice line charge reason code".
    pub const INVOICE_LINE_CHARGE_REASON_CODE: u16 = 145;
    /// BT-146, "Item net price".
    pub const ITEM_NET_PRICE: u16 = 146;
    /// BT-147, "Item price discount".
    pub const ITEM_PRICE_DISCOUNT: u16 = 147;
    /// BT-148, "Item gross price".
    pub const ITEM_GROSS_PRICE: u16 = 148;
    /// BT-149, "Item price base quantity".
    pub const ITEM_PRICE_BASE_QUANTITY: u16 = 149;
    /// BT-150, "Item price base quantity unit of measure code".
    pub const ITEM_PRICE_BASE_QUANTITY_UNIT_OF_MEASURE_CODE: u16 = 150;
    /// BT-151, "Invoiced item VAT category code".
    pub const INVOICED_ITEM_VAT_CATEGORY_CODE: u16 = 151;
    /// BT-152, "Invoiced item VAT rate".
    pub const INVOICED_ITEM_VAT_RATE: u16 = 152;
    /// BT-153, "Item name".
    pub const ITEM_NAME: u16 = 153;
    /// BT-154, "Item description".
    pub const ITEM_DESCRIPTION: u16 = 154;
    /// BT-155, "Item Sellers identifier".
    pub const ITEM_SELLERS_IDENTIFIER: u16 = 155;
    /// BT-156, "Item Buyers identifier".
    pub const ITEM_BUYERS_IDENTIFIER: u16 = 156;
    /// BT-157, "Item standard identifier".
    pub const ITEM_STANDARD_IDENTIFIER: u16 = 157;
    /// BT-158, "Item classification identifier".
    pub const ITEM_CLASSIFICATION_IDENTIFIER: u16 = 158;
    /// BT-159, "Item country of origin".
    pub const ITEM_COUNTRY_OF_ORIGIN: u16 = 159;
    /// BT-160, "Item attribute name".
    pub const ITEM_ATTRIBUTE_NAME: u16 = 160;
    /// BT-161, "Item attribute value".
    pub const ITEM_ATTRIBUTE_VALUE: u16 = 161;
    /// BT-162, "Seller address line 3".
    pub const SELLER_ADDRESS_LINE_3: u16 = 162;
    /// BT-163, "Buyer address line 3".
    pub const BUYER_ADDRESS_LINE_3: u16 = 163;
    /// BT-164, "Tax representative address line 3".
    pub const TAX_REPRESENTATIVE_ADDRESS_LINE_3: u16 = 164;
    /// BT-165, "Deliver to address line 3".
    pub const DELIVER_TO_ADDRESS_LINE_3: u16 = 165;
}

/// The numbers of the business groups: 25 for BG-25, an invoice line.
pub mod bg {
    /// BG-1, a note on the invoice.
    pub const NOTE: u16 = 1;
    /// BG-2, the business process and the specification.
    pub const PROCESS_CONTROL: u16 = 2;
    /// BG-3, an earlier invoice the invoice refers to.
    pub const PRECEDING_INVOICE: u16 = 3;
    /// BG-4, the seller.
    pub const SELLER: u16 = 4;
    /// BG-5, the postal address of the seller.
    pub const SELLER_ADDRESS: u16 = 5;
    /// BG-6, the contact of the seller.
    pub const SELLER_CONTACT: u16 = 6;
    /// BG-7, the buyer.
    pub const BUYER: u16 = 7;
    /// BG-8, the postal address of the buyer.
    pub const BUYER_ADDRESS: u16 = 8;
    /// BG-9, the contact of the buyer.
    pub const BUYER_CONTACT: u16 = 9;
    /// BG-10, the payee.
    pub const PAYEE: u16 = 10;
    /// BG-11, the tax representative of the seller.
    pub const TAX_REPRESENTATIVE: u16 = 11;
    /// BG-12, the postal address of the tax representative.
    pub const TAX_REPRESENTATIVE_ADDRESS: u16 = 12;
    /// BG-13, where and when the delivery took place.
    pub const DELIVERY: u16 = 13;
    /// BG-14, the period the invoice covers.
    pub const INVOICING_PERIOD: u16 = 14;
    /// BG-15, the address delivered to.
    pub const DELIVERY_ADDRESS: u16 = 15;
    /// BG-16, how the invoice is to be paid.
    pub const PAYMENT: u16 = 16;
    /// BG-17, an account to transfer to.
    pub const CREDIT_TRANSFER: u16 = 17;
    /// BG-18, the card used for the payment.
    pub const PAYMENT_CARD: u16 = 18;
    /// BG-19, a direct debit.
    pub const DIRECT_DEBIT: u16 = 19;
    /// BG-20, an allowance on the invoice as a whole.
    pub const ALLOWANCE: u16 = 20;
    /// BG-21, a charge on the invoice as a whole.
    pub const CHARGE: u16 = 21;
    /// BG-22, the totals.
    pub const TOTALS: u16 = 22;
    /// BG-23, a row of the VAT breakdown.
    pub const VAT_BREAKDOWN: u16 = 23;
    /// BG-24, a document that supports the invoice.
    pub const SUPPORTING_DOCUMENT: u16 = 24;
    /// BG-25, an invoice line.
    pub const LINE: u16 = 25;
    /// BG-26, the period an invoice line covers.
    pub const LINE_PERIOD: u16 = 26;
    /// BG-27, an allowance on an invoice line.
    pub const LINE_ALLOWANCE: u16 = 27;
    /// BG-28, a charge on an invoice line.
    pub const LINE_CHARGE: u16 = 28;
    /// BG-29, the price of an invoice line.
    pub const PRICE: u16 = 29;
    /// BG-30, the VAT of an invoice line.
    pub const LINE_VAT: u16 = 30;
    /// BG-31, the item of an invoice line.
    pub const ITEM: u16 = 31;
    /// BG-32, an attribute of an item.
    pub const ITEM_ATTRIBUTE: u16 = 32;
}
