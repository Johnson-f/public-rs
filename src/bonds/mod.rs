//! Finding bonds.

mod models;

pub use models::*;

use crate::{client::PublicClient, common::required, error::Result, http::Query};

impl PublicClient {
    /// Searches for bonds, one page at a time.
    pub async fn search_bonds(&self, filter: &BondFilter) -> Result<BondPage> {
        let query = Query::default()
            .one("pageNumber", filter.page_number)
            .one("pageSize", filter.page_size)
            .one("sortProperty", filter.sort_property.as_ref())
            .one("sortDirection", filter.sort_direction.as_ref())
            .one("issuer", filter.issuer.as_ref())
            .many("issuerSymbol", &filter.issuer_symbols)
            .many("bondStatus", &filter.statuses)
            .many("bondType", &filter.types)
            .many("treasurySubtype", &filter.treasury_subtypes)
            .many("rating", &filter.ratings)
            .one("ratingCategory", filter.rating_category.as_ref())
            .many("spOutlook", &filter.outlooks)
            .many("spCreditwatch", &filter.creditwatches)
            .many("couponFrequency", &filter.coupon_frequencies)
            .one("minCoupon", filter.min_coupon)
            .one("maxCoupon", filter.max_coupon)
            .one("minMaturityDate", filter.min_maturity_date)
            .one("maxMaturityDate", filter.max_maturity_date)
            .one("minCurrentYield", filter.min_current_yield)
            .one("maxCurrentYield", filter.max_current_yield)
            .one("minParValue", filter.min_par_value)
            .one("maxParValue", filter.max_par_value)
            .one("minLiquidityRating", filter.min_liquidity_rating)
            .one("maxLiquidityRating", filter.max_liquidity_rating)
            .many("liquidityRating", &filter.liquidity_ratings)
            .one("callable", filter.callable)
            .one("perpetual", filter.perpetual)
            .one("partialPar", filter.partial_par);
        let path = ["userapigateway", "trading", "instruments", "bonds"];
        self.get_with(&path, query).await
    }

    /// Gets one bond. Its symbol usually looks like `912810TM0-BOND`.
    pub async fn get_bond_details(&self, symbol: &str) -> Result<Bond> {
        self.get(&[
            "userapigateway",
            "marketdata",
            self.account()?,
            "bond-details",
            required("symbol", symbol)?,
        ])
        .await
    }
}
