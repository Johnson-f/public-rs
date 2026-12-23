use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

use crate::{
    common::{InstrumentType, open_enum},
    orders::OrderSide,
};

open_enum! {
    TransactionType {
        Trade = "TRADE",
        MoneyMovement = "MONEY_MOVEMENT",
        PositionAdjustment = "POSITION_ADJUSTMENT",
    }
}

open_enum! {
    TransactionSubType {
        Deposit = "DEPOSIT",
        Withdrawal = "WITHDRAWAL",
        DepositReturned = "DEPOSIT_RETURNED",
        WithdrawalReturned = "WITHDRAWAL_RETURNED",
        Dividend = "DIVIDEND",
        Fee = "FEE",
        Reward = "REWARD",
        TreasuryBillTransfer = "TREASURY_BILL_TRANSFER",
        Interest = "INTEREST",
        Trade = "TRADE",
        Transfer = "TRANSFER",
        Misc = "MISC",
    }
}

open_enum! {
    TransactionDirection {
        Incoming = "INCOMING",
        Outgoing = "OUTGOING",
    }
}

/// One page of account history.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct HistoryPage {
    pub transactions: Vec<Transaction>,
    /// Put this in [`HistoryFilter::next_token`] to get the next page.
    pub next_token: Option<String>,
    pub start: Option<DateTime<Utc>>,
    pub end: Option<DateTime<Utc>>,
    pub page_size: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[non_exhaustive]
pub struct Transaction {
    pub id: String,
    pub timestamp: DateTime<Utc>,
    #[serde(rename = "type")]
    pub transaction_type: TransactionType,
    pub sub_type: Option<TransactionSubType>,
    pub account_number: Option<String>,
    pub symbol: Option<String>,
    pub security_type: Option<InstrumentType>,
    pub side: Option<OrderSide>,
    pub description: Option<String>,
    pub net_amount: Option<Decimal>,
    pub principal_amount: Option<Decimal>,
    pub quantity: Option<Decimal>,
    pub direction: Option<TransactionDirection>,
    pub fees: Option<Decimal>,
}

/// Which history to get. Leave fields empty for no limit.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HistoryFilter {
    pub start: Option<DateTime<Utc>>,
    pub end: Option<DateTime<Utc>>,
    pub page_size: Option<u32>,
    pub next_token: Option<String>,
}
