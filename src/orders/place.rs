use reqwest::Method;
use serde::Deserialize;
use sonic_rs::{Value, json};

use crate::{
    client::{PublicClient, unconfirmed},
    common::{required, time_text},
    error::{Error, Result},
    http::decode,
    orders::{MultiLegOrder, Order, OrderFilter, OrderRequest, PlacedOrder, ReplaceRequest},
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OrderIdResponse {
    order_id: String,
}

#[derive(Deserialize)]
struct OrdersResponse {
    orders: Vec<Order>,
}

impl PublicClient {
    /// Places a **real** order.
    ///
    /// Success means Public received it, not that it filled. Follow it with the
    /// returned [`PlacedOrder`]. If you get [`Error::Unconfirmed`], the order
    /// may exist: look it up by its ID before doing anything else. The same
    /// goes if you stop waiting for this function before it finishes.
    pub async fn place_order(&self, order: &OrderRequest) -> Result<PlacedOrder> {
        let account = self.account()?;
        order.check()?;
        self.submit(
            Method::POST,
            &["userapigateway", "trading", account, "order"],
            order.order_json(),
            &order.id().to_string(),
        )
        .await
    }

    /// Places a **real** order with several parts. See
    /// [`place_order`](Self::place_order).
    pub async fn place_multileg_order(&self, order: &MultiLegOrder) -> Result<PlacedOrder> {
        let account = self.account()?;
        order.check_for_placing()?;
        self.submit(
            Method::POST,
            &["userapigateway", "trading", account, "order", "multileg"],
            order.order_json(),
            &order.id().to_string(),
        )
        .await
    }

    /// Asks Public to swap an open order for a new one, and returns the new one.
    ///
    /// After [`Error::Unconfirmed`], look up the original order to see whether
    /// it was replaced.
    pub async fn replace_order(&self, request: &ReplaceRequest) -> Result<PlacedOrder> {
        let account = self.account()?;
        request.check()?;
        self.submit(
            Method::PUT,
            &["userapigateway", "trading", account, "order"],
            request.json(),
            &request.id().to_string(),
        )
        .await
    }

    async fn submit(
        &self,
        method: Method,
        path: &[&str],
        body: Value,
        id: &str,
    ) -> Result<PlacedOrder> {
        let answer = self.change(method, path, Some(body), id).await?;
        let response: OrderIdResponse =
            decode(&answer).map_err(|error: Error| unconfirmed(id, error))?;
        Ok(self.track_order(response.order_id))
    }

    /// Asks Public to cancel an order. Success means it was asked, not that the
    /// order is cancelled; check with [`get_order`](Self::get_order).
    pub async fn cancel_order(&self, order_id: &str) -> Result<()> {
        let account = self.account()?;
        let id = required("order ID", order_id)?;
        let path = ["userapigateway", "trading", account, "order", id];
        self.change(Method::DELETE, &path, None, id).await?;
        Ok(())
    }

    /// Gets an order from the last 30 days. A new order can be
    /// [`Error::NotFound`] for a few seconds.
    pub async fn get_order(&self, order_id: &str) -> Result<Order> {
        let id = required("order ID", order_id)?;
        self.get(&["userapigateway", "trading", self.account()?, "order", id])
            .await
    }

    /// Finds up to 500 orders from the last 30 days.
    pub async fn search_orders(&self, filter: &OrderFilter) -> Result<Vec<Order>> {
        let path = [
            "userapigateway",
            "trading",
            self.account()?,
            "order",
            "search",
        ];
        let response: OrdersResponse = self.post_lookup(&path, filter_json(filter)).await?;
        Ok(response.orders)
    }

    /// Follows an order you already have the ID of. Sends nothing by itself.
    pub fn track_order(&self, order_id: impl Into<String>) -> PlacedOrder {
        PlacedOrder::new(self.clone(), order_id.into())
    }
}

fn filter_json(filter: &OrderFilter) -> Value {
    let fields = [
        ("status", filter.status.as_ref().map(|v| json!(v))),
        (
            "createdAfter",
            filter.created_after.map(|v| json!(time_text(v))),
        ),
        (
            "createdBefore",
            filter.created_before.map(|v| json!(time_text(v))),
        ),
        (
            "instruments",
            (!filter.instruments.is_empty()).then(|| json!(filter.instruments)),
        ),
        ("side", filter.side.as_ref().map(|v| json!(v))),
        (
            "openCloseIndicator",
            filter.open_close_indicator.as_ref().map(|v| json!(v)),
        ),
        (
            "securityType",
            filter.security_type.as_ref().map(|v| json!(v)),
        ),
    ];
    let mut body = json!({});
    for (name, value) in fields {
        if let Some(value) = value {
            body[name] = value;
        }
    }
    body
}
