use std::collections::{HashMap, HashSet};

use serde::de::DeserializeOwned;
use sonic_rs::{JsonValueTrait, Value};

use crate::{
    http::json_problem,
    streaming::{LiveOrder, LiveTrade, LiveUpdate, TradeStatus},
};

/// Reads messages and drops repeats. Kept across reconnections, because Public
/// can send old messages again.
pub(super) struct Reader {
    skip_repeats: bool,
    order_versions: HashMap<String, i64>,
    trade_statuses: HashSet<(String, TradeStatus)>,
}

impl Reader {
    pub fn new(skip_repeats: bool) -> Self {
        Self {
            skip_repeats,
            order_versions: HashMap::new(),
            trade_statuses: HashSet::new(),
        }
    }

    /// Returns `None` for repeats and for messages that aren't about an order
    /// or a trade.
    pub fn read(&mut self, message: &[u8]) -> Option<LiveUpdate> {
        let message: Value = sonic_rs::from_slice(message).ok()?;
        let word = |name: &str| message.get(name).and_then(Value::as_str);
        let is_order = match (word("channel"), word("type")) {
            (Some("order"), Some("ORDER_UPDATE")) => true,
            (Some("trade"), Some("TRADE")) => false,
            _ => return None,
        };
        let sent_at = message
            .get("timestamp")
            .and_then(|time| sonic_rs::from_value(time).ok());
        let content = content(&message, is_order);
        if is_order {
            let order: Box<LiveOrder> = match read_as(content, "order") {
                Ok(order) => order,
                Err(update) => return Some(update),
            };
            self.is_new_order(&order)
                .then_some(LiveUpdate::Order { order, sent_at })
        } else {
            let trade: Box<LiveTrade> = match read_as(content, "trade") {
                Ok(trade) => trade,
                Err(update) => return Some(update),
            };
            self.is_new_trade(&trade)
                .then_some(LiveUpdate::Trade { trade, sent_at })
        }
    }

    fn is_new_order(&mut self, order: &LiveOrder) -> bool {
        if !self.skip_repeats {
            return true;
        }
        let last = self.order_versions.get(&order.order_id);
        if last.is_some_and(|last| order.version <= *last) {
            return false;
        }
        self.order_versions
            .insert(order.order_id.clone(), order.version);
        true
    }

    fn is_new_trade(&mut self, trade: &LiveTrade) -> bool {
        !self.skip_repeats
            || self
                .trade_statuses
                .insert((trade.trade_id.clone(), trade.status.clone()))
    }
}

/// Since 15 November 2026 the content is in `data`. Before that it was in
/// `payload`, with orders one level deeper.
fn content(message: &Value, is_order: bool) -> Option<&Value> {
    if let Some(data) = message.get("data").filter(|data| data.is_object()) {
        return Some(data);
    }
    let payload = message.get("payload")?;
    if is_order {
        payload.get("order")
    } else {
        Some(payload)
    }
}

fn read_as<T: DeserializeOwned>(content: Option<&Value>, what: &str) -> Result<Box<T>, LiveUpdate> {
    let unreadable = |problem: String| LiveUpdate::Unreadable {
        reason: format!("{what}: {problem}"),
    };
    let content = content.ok_or_else(|| unreadable("empty".to_owned()))?;
    sonic_rs::from_value(content)
        .map(Box::new)
        .map_err(|error| unreadable(json_problem(&error)))
}
