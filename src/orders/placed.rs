use std::{fmt, time::Duration};

use rust_decimal::Decimal;
use tokio::time::Instant;

use crate::{
    client::PublicClient,
    common::Wait,
    error::{Error, Result},
    orders::{Order, OrderStatus},
};

const USUAL_CHECK: Duration = Duration::from_secs(1);
/// A new order can be "not found" for a moment. After this long, it isn't new.
const LONGEST_UNLISTED: Duration = Duration::from_secs(60);

/// An order that was sent, for following and cancelling it.
#[derive(Clone)]
pub struct PlacedOrder {
    client: PublicClient,
    id: String,
}

impl PlacedOrder {
    pub(crate) fn new(client: PublicClient, id: String) -> Self {
        Self { client, id }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    /// Gets the order as it is now.
    pub async fn details(&self) -> Result<Order> {
        self.client.get_order(&self.id).await
    }

    pub async fn status(&self) -> Result<OrderStatus> {
        Ok(self.details().await?.status)
    }

    /// Asks Public to cancel the order. Use
    /// [`wait_until_final`](Self::wait_until_final) to see how it ended; it may
    /// fill first.
    pub async fn cancel(&self) -> Result<()> {
        self.client.cancel_order(&self.id).await
    }

    /// Waits until the order is completely filled.
    ///
    /// Returns [`Error::OrderEnded`] if it ends any other way, and
    /// [`Error::TimedOut`] if time runs out. A timeout doesn't cancel the order.
    /// An ID that can't be found for a minute is [`Error::NotFound`].
    pub async fn wait_for_fill(&self, wait: Wait) -> Result<Order> {
        self.wait_for_status(&[OrderStatus::Filled], wait).await
    }

    /// Waits until the order is over, however it ended.
    pub async fn wait_until_final(&self, wait: Wait) -> Result<Order> {
        self.wait_until(wait, |order| order.status.is_final()).await
    }

    /// Waits for any of these statuses. Checks every second unless you say
    /// otherwise.
    pub async fn wait_for_status(&self, statuses: &[OrderStatus], wait: Wait) -> Result<Order> {
        self.wait_until(wait, |order| statuses.contains(&order.status))
            .await
    }

    async fn wait_until(&self, wait: Wait, is_done: impl Fn(&Order) -> bool) -> Result<Order> {
        let ticker = wait.start(USUAL_CHECK);
        let started = Instant::now();
        let mut last_order = None;
        loop {
            match ticker.check(self.details_if_listed(started)).await {
                Some(Ok(Some(order))) if is_done(&order) => return Ok(order),
                Some(Ok(Some(order))) if order.status.is_final() => {
                    return Err(Error::OrderEnded {
                        order: Box::new(order),
                    });
                }
                Some(Ok(Some(order))) => last_order = Some(Box::new(order)),
                Some(Ok(None)) => {}
                Some(Err(error)) => return Err(error),
                None => return Err(Error::TimedOut { last_order }),
            }
            if ticker.pause().await.is_none() {
                return Err(Error::TimedOut { last_order });
            }
        }
    }

    async fn details_if_listed(&self, waiting_since: Instant) -> Result<Option<Order>> {
        match self.details().await {
            Ok(order) => Ok(Some(order)),
            Err(Error::NotFound(_)) if waiting_since.elapsed() < LONGEST_UNLISTED => Ok(None),
            Err(error) => Err(error),
        }
    }

    /// Reports each change until the order is over, checking every `interval`.
    ///
    /// ```no_run
    /// # async fn run(order: public_rs::orders::PlacedOrder) {
    /// let mut watch = order.watch(std::time::Duration::from_secs(1));
    /// while let Some(update) = watch.next().await {
    ///     match update {
    ///         Ok(update) => println!("now {}", update.order.status),
    ///         Err(error) => println!("couldn't check: {error}"),
    ///     }
    /// }
    /// # }
    /// ```
    pub fn watch(&self, interval: Duration) -> OrderWatch {
        OrderWatch {
            order: self.clone(),
            interval,
            last_seen: None,
            started: Instant::now(),
            last_check: None,
        }
    }
}

impl fmt::Debug for PlacedOrder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PlacedOrder")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

/// A change in an order.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct OrderUpdate {
    /// `None` the first time.
    pub old_status: Option<OrderStatus>,
    pub order: Order,
}

/// Changes in one order. Made by [`PlacedOrder::watch`].
#[derive(Debug)]
pub struct OrderWatch {
    order: PlacedOrder,
    interval: Duration,
    last_seen: Option<(OrderStatus, Option<Decimal>)>,
    started: Instant,
    last_check: Option<Instant>,
}

impl OrderWatch {
    /// Waits for the next change in status or filled quantity. Returns `None`
    /// once the order is over. After an error, call it again to keep watching.
    pub async fn next(&mut self) -> Option<Result<OrderUpdate>> {
        loop {
            if self
                .last_seen
                .as_ref()
                .is_some_and(|(status, _)| status.is_final())
            {
                return None;
            }
            if let Some(last_check) = self.last_check {
                tokio::time::sleep_until(last_check + self.interval).await;
            }
            let result = self.order.details_if_listed(self.started).await;
            self.last_check = Some(Instant::now());
            let order = match result {
                Ok(Some(order)) => order,
                Ok(None) => continue,
                Err(error) => return Some(Err(error)),
            };
            let seen = (order.status.clone(), order.filled_quantity);
            if self.last_seen.as_ref() != Some(&seen) {
                let old_status = self.last_seen.replace(seen).map(|(status, _)| status);
                return Some(Ok(OrderUpdate { old_status, order }));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wiremock::{Mock, MockServer, ResponseTemplate, matchers::method};

    use super::*;

    #[tokio::test]
    async fn not_found_is_an_error_only_after_a_minute() {
        let server = MockServer::start().await;
        for (verb, status) in [("POST", 200), ("GET", 404)] {
            let body = json!({ "accessToken": "t" });
            Mock::given(method(verb))
                .respond_with(ResponseTemplate::new(status).set_body_json(body))
                .mount(&server)
                .await;
        }
        let client = PublicClient::builder("secret")
            .account_id("ACC1")
            .base_url(server.uri())
            .build()
            .unwrap();
        let order = client.track_order("order-1");
        let since = |seconds| {
            Instant::now()
                .checked_sub(Duration::from_secs(seconds))
                .unwrap()
        };
        assert_eq!(order.details_if_listed(since(58)).await.unwrap(), None);
        let late = order.details_if_listed(since(61)).await;
        assert!(matches!(late, Err(Error::NotFound(_))), "{late:?}");
    }
}
