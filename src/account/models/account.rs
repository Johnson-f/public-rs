use serde::{Deserialize, Serialize};

use crate::common::open_enum;

open_enum! {
    AccountType {
        Brokerage = "BROKERAGE",
        HighYield = "HIGH_YIELD",
        BondAccount = "BOND_ACCOUNT",
        RiaAsset = "RIA_ASSET",
        Treasury = "TREASURY",
        TraditionalIra = "TRADITIONAL_IRA",
        RothIra = "ROTH_IRA",
        Entity = "ENTITY",
        Joint = "JOINT",
    }
}

open_enum! {
    /// Which option strategies the account may use.
    OptionsLevel {
        None = "NONE",
        Level1 = "LEVEL_1",
        Level2 = "LEVEL_2",
        Level3 = "LEVEL_3",
        Level4 = "LEVEL_4",
    }
}

open_enum! {
    BrokerageAccountType {
        Cash = "CASH",
        Margin = "MARGIN",
    }
}

open_enum! {
    TradePermissions {
        BuyAndSell = "BUY_AND_SELL",
        RestrictedSettledFundsOnly = "RESTRICTED_SETTLED_FUNDS_ONLY",
        RestrictedCloseOnly = "RESTRICTED_CLOSE_ONLY",
        RestrictedNoTrading = "RESTRICTED_NO_TRADING",
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Account {
    pub account_id: String,
    pub account_type: AccountType,
    pub options_level: Option<OptionsLevel>,
    pub brokerage_account_type: Option<BrokerageAccountType>,
    pub trade_permissions: Option<TradePermissions>,
}
