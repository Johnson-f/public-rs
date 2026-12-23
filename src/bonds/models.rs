use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::common::open_enum;

open_enum! {
    SortDirection {
        Ascending = "ASC",
        Descending = "DESC",
    }
}

open_enum! {
    BondStatus {
        Liquidated = "LIQUIDATED",
        Converted = "CONVERTED",
        Funged = "FUNGED",
        Repaid = "REPAID",
        Restructured = "RESTRUCTURED",
        Called = "CALLED",
        Defaulted = "DEFAULTED",
        Matured = "MATURED",
        Outstanding = "OUTSTANDING",
        Put = "PUT",
        Tendered = "TENDERED",
        Repurchased = "REPURCHASED",
        PreIssuance = "PRE_ISSUANCE",
        Unknown = "UNKNOWN",
    }
}

open_enum! {
    BondType {
        Agency = "AGENCY",
        Cd = "CD",
        Corporate = "CORPORATE",
        Government = "GOVERNMENT",
        Municipal = "MUNICIPAL",
        Treasury = "TREASURY",
    }
}

open_enum! {
    TreasurySubtype {
        Bond = "BOND",
        Bill = "BILL",
        Note = "NOTE",
        Strips = "STRIPS",
        Tips = "TIPS",
        Floating = "FLOATING",
    }
}

open_enum! {
    /// How likely a bond is to be repaid; `AAA` is the safest.
    BondRating {
        Aaa = "AAA",
        AaPlus = "AA+",
        Aa = "AA",
        AaMinus = "AA-",
        Sp1Plus = "SP-1+",
        A1Plus = "A-1+",
        APlus = "A+",
        A = "A",
        A1 = "A-1",
        AMinus = "A-",
        Sp1 = "SP-1",
        BbbPlus = "BBB+",
        A2 = "A-2",
        Bbb = "BBB",
        BbbMinus = "BBB-",
        A3 = "A-3",
        BbPlus = "BB+",
        Bb = "BB",
        BbMinus = "BB-",
        BPlus = "B+",
        B = "B",
        BMinus = "B-",
        CccPlus = "CCC+",
        Ccc = "CCC",
        CccMinus = "CCC-",
        Cc = "CC",
        C = "C",
        D = "D",
        NotRated = "NR",
    }
}

open_enum! {
    RatingCategory {
        InvestmentGrade = "INVESTMENT_GRADE",
        SpeculativeGrade = "SPECULATIVE_GRADE",
    }
}

open_enum! {
    BondOutlook {
        Positive = "POSITIVE",
        Negative = "NEGATIVE",
        Developing = "DEVELOPING",
        Stable = "STABLE",
        NotRated = "NOT_RATED",
        NotMeaningful = "NOT_MEANINGFUL",
    }
}

open_enum! {
    BondCreditwatch {
        Positive = "POSITIVE",
        Negative = "NEGATIVE",
        Developing = "DEVELOPING",
        NotMeaningful = "NOT_MEANINGFUL",
    }
}

open_enum! {
    /// How often a bond pays interest.
    CouponFrequency {
        AtMaturity = "AT_MATURITY",
        Zero = "ZERO",
        Monthly = "MONTHLY",
        Quarterly = "QUARTERLY",
        SemiAnnual = "SEMI_ANNUAL",
        Annual = "ANNUAL",
    }
}

/// One page of bonds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct BondPage {
    #[serde(default)]
    pub content: Vec<Bond>,
    pub total_elements: Option<i64>,
    pub total_pages: Option<i64>,
    pub size: Option<i64>,
    /// This page's number. The first page is 0.
    pub number: Option<i64>,
    pub number_of_elements: Option<i64>,
    pub sort: Option<PageSort>,
    pub pageable: Option<PageInfo>,
    pub first: Option<bool>,
    pub last: Option<bool>,
    pub empty: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct PageSort {
    pub empty: Option<bool>,
    pub unsorted: Option<bool>,
    pub sorted: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct PageInfo {
    pub offset: Option<i64>,
    pub paged: Option<bool>,
    pub page_size: Option<i64>,
    pub sort: Option<PageSort>,
    pub page_number: Option<i64>,
    pub unpaged: Option<bool>,
}

/// A bond. Prices and rates are text, exactly as Public sends them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Bond {
    pub cusip: Option<String>,
    pub issuer: Option<String>,
    pub issuer_symbol: Option<String>,
    pub symbol: Option<String>,
    pub description: Option<String>,
    pub description_short: Option<String>,
    pub bond_type: Option<BondType>,
    pub treasury_subtype: Option<TreasurySubtype>,
    pub treasury_duration: Option<String>,
    pub bond_status: Option<BondStatus>,
    pub issue_date: Option<NaiveDate>,
    pub issue_price: Option<String>,
    pub issue_size: Option<String>,
    pub maturity_date: Option<NaiveDate>,
    pub rating: Option<BondRating>,
    pub rating_category: Option<RatingCategory>,
    pub coupon: Option<String>,
    pub coupon_frequency: Option<CouponFrequency>,
    pub next_coupon_date: Option<NaiveDate>,
    pub par_value: Option<String>,
    pub accrued_interest: Option<String>,
    pub callable: Option<bool>,
    pub next_call_date: Option<NaiveDate>,
    pub next_call_price: Option<String>,
    pub current_yield: Option<String>,
    pub current_price: Option<String>,
    pub sp_outlook: Option<BondOutlook>,
    pub sp_outlook_date: Option<NaiveDate>,
    pub sp_creditwatch: Option<BondCreditwatch>,
    pub sp_creditwatch_date: Option<NaiveDate>,
    pub perpetual: Option<bool>,
    pub country_issue: Option<String>,
    pub country_domicile: Option<String>,
    pub days_until_maturity: Option<i64>,
    pub liquidity_rating: Option<String>,
    pub seniority: Option<String>,
    pub partial_par: Option<bool>,
    pub minimum_order_size: Option<String>,
    pub minimum_order_increment: Option<String>,
}

/// Which bonds to search for. Empty fields mean no limit.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BondFilter {
    pub page_number: Option<u32>,
    pub page_size: Option<u32>,
    pub sort_property: Option<String>,
    pub sort_direction: Option<SortDirection>,
    pub issuer: Option<String>,
    pub issuer_symbols: Vec<String>,
    pub statuses: Vec<BondStatus>,
    pub types: Vec<BondType>,
    pub treasury_subtypes: Vec<TreasurySubtype>,
    pub ratings: Vec<BondRating>,
    pub rating_category: Option<RatingCategory>,
    pub outlooks: Vec<BondOutlook>,
    pub creditwatches: Vec<BondCreditwatch>,
    pub coupon_frequencies: Vec<CouponFrequency>,
    pub min_coupon: Option<Decimal>,
    pub max_coupon: Option<Decimal>,
    pub min_maturity_date: Option<NaiveDate>,
    pub max_maturity_date: Option<NaiveDate>,
    pub min_current_yield: Option<Decimal>,
    pub max_current_yield: Option<Decimal>,
    pub min_par_value: Option<Decimal>,
    pub max_par_value: Option<Decimal>,
    pub min_liquidity_rating: Option<Decimal>,
    pub max_liquidity_rating: Option<Decimal>,
    pub liquidity_ratings: Vec<Decimal>,
    pub callable: Option<bool>,
    pub perpetual: Option<bool>,
    pub partial_par: Option<bool>,
}
