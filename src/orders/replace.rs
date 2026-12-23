use chrono::Utc;
use sonic_rs::{Value, json};
use uuid::Uuid;

use crate::{
    common::invalid,
    error::Result,
    orders::{
        amounts::{add_kind, add_size, check_expiry, check_kind, check_size, expiry_json},
        request::{Expiry, OrderKind, OrderSize},
    },
};

/// Swaps an open order for a new one in a single step. Works for stocks,
/// options and coin quantities.
///
/// The automatic exits of an order accept new prices only; repeat everything
/// else unchanged. The first order of a bracket can't be replaced.
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub struct ReplaceRequest {
    id: Uuid,
    order_id: String,
    kind: OrderKind,
    expiry: Expiry,
    size: Option<OrderSize>,
}

impl ReplaceRequest {
    pub fn new(order_id: impl Into<String>, kind: OrderKind) -> Self {
        Self {
            id: Uuid::new_v4(),
            order_id: order_id.into(),
            kind,
            expiry: Expiry::Day,
            size: None,
        }
    }

    /// The ID of this request, not of either order. Repeating it is harmless.
    pub fn id(&self) -> Uuid {
        self.id
    }

    pub fn with_id(mut self, id: Uuid) -> Self {
        self.id = id;
        self
    }

    pub fn expiry(mut self, expiry: Expiry) -> Self {
        self.expiry = expiry;
        self
    }

    pub fn size(mut self, size: OrderSize) -> Self {
        self.size = Some(size);
        self
    }

    pub(crate) fn check(&self) -> Result<()> {
        if self.order_id.trim().is_empty() {
            return invalid("the order ID is blank");
        }
        if let Some(size) = self.size {
            check_size(size)?;
        }
        check_kind(self.kind)?;
        check_expiry(self.expiry, Utc::now())
    }

    pub(crate) fn json(&self) -> Value {
        let mut body = json!({
            "orderId": self.order_id,
            "requestId": self.id,
            "expiration": expiry_json(self.expiry),
        });
        add_kind(&mut body, self.kind);
        if let Some(size) = self.size {
            add_size(&mut body, size, None);
        }
        body
    }
}
