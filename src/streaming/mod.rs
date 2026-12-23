//! Live updates: Public tells you when an order or trade changes, so you don't
//! have to keep asking.
//!
//! Public closes every connection within 2 hours and never resends what you
//! missed. The connection is made again for you, and each time you get
//! [`LiveUpdate::Connected`]: that is the moment to reload your orders with
//! `get_portfolio` or `search_orders`.

mod backoff;
mod connection;
mod frames;
mod models;

pub use models::*;

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use chrono::{DateTime, Utc};
use tokio::{
    runtime::Handle,
    sync::{mpsc, watch},
    task::JoinHandle,
};

use crate::{
    client::PublicClient,
    error::{Error, Result},
};

const ALL_ACCOUNTS: &str = "*";
const CLOSE_TIMEOUT: Duration = Duration::from_secs(5);

/// Settings for [`PublicClient::stream`]. The defaults suit most programs.
///
/// ```
/// use public_rs::streaming::StreamOptions;
///
/// let options = StreamOptions {
///     max_reconnects: Some(20),
///     ..StreamOptions::all_accounts()
/// };
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct StreamOptions {
    /// Account numbers, or `*` for all. Empty means the client's account, or
    /// all accounts if it has none.
    pub accounts: Vec<String>,
    pub channels: Vec<StreamChannel>,
    /// How often to say "still here". Public hangs up after 10 silent minutes.
    pub ping_interval: Duration,
    /// Give up after this many failed connections in a row. `None` never does.
    pub max_reconnects: Option<u32>,
    /// The wait before the first reconnection; it doubles each time.
    pub min_reconnect_delay: Duration,
    pub max_reconnect_delay: Duration,
    /// Skip updates that were already delivered.
    pub skip_repeats: bool,
    pub connect_timeout: Duration,
}

impl Default for StreamOptions {
    fn default() -> Self {
        Self {
            accounts: Vec::new(),
            channels: vec![StreamChannel::Order, StreamChannel::Trade],
            ping_interval: Duration::from_secs(60),
            max_reconnects: None,
            min_reconnect_delay: Duration::from_secs(1),
            max_reconnect_delay: Duration::from_secs(30),
            skip_repeats: true,
            connect_timeout: Duration::from_secs(10),
        }
    }
}

impl StreamOptions {
    pub fn all_accounts() -> Self {
        Self {
            accounts: vec![ALL_ACCOUNTS.to_owned()],
            ..Self::default()
        }
    }

    fn check(&self) -> Result<()> {
        let problem = if self.ping_interval.is_zero() {
            "ping_interval must be above zero"
        } else if self.min_reconnect_delay > self.max_reconnect_delay {
            "min_reconnect_delay can't be longer than max_reconnect_delay"
        } else {
            return Ok(());
        };
        Err(Error::InvalidInput(problem.to_owned()))
    }

    fn account_names(&self, client_account: Option<&str>) -> Result<Vec<String>> {
        if self.accounts.is_empty() {
            return Ok(vec![client_account.unwrap_or(ALL_ACCOUNTS).to_owned()]);
        }
        let names = clean(self.accounts.iter().map(String::as_str));
        if names.is_empty() {
            return Err(Error::InvalidInput(
                "every account number is blank".to_owned(),
            ));
        }
        if names.len() > 1 && names.iter().any(|name| name == ALL_ACCOUNTS) {
            return Err(Error::InvalidInput(
                "* already means all accounts; don't add account numbers".to_owned(),
            ));
        }
        Ok(names)
    }

    fn channel_names(&self) -> Result<Vec<String>> {
        let names = clean(self.channels.iter().map(StreamChannel::as_str));
        if names.is_empty() {
            return Err(Error::InvalidInput(
                "choose at least one channel".to_owned(),
            ));
        }
        Ok(names)
    }
}

fn clean<'a>(names: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut result: Vec<String> = Vec::new();
    for name in names.map(str::trim).filter(|name| !name.is_empty()) {
        if !result.iter().any(|existing| existing == name) {
            result.push(name.to_owned());
        }
    }
    result
}

#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum LiveUpdate {
    /// Always first, and again after every reconnection. Reload your orders
    /// now: anything that happened in between was missed.
    Connected {
        accounts: Vec<String>,
        channels: Vec<String>,
        is_reconnect: bool,
        at: DateTime<Utc>,
    },
    /// Normal from time to time.
    Disconnected {
        reason: String,
        /// The code given when an open connection was closed.
        close_code: Option<u16>,
        /// The status given when a connection was refused.
        status: Option<u16>,
        /// `None` if there won't be another try.
        reconnect_in: Option<Duration>,
    },
    Order {
        order: Box<LiveOrder>,
        /// When the message was sent, not when the order changed.
        sent_at: Option<DateTime<Utc>>,
    },
    Trade {
        trade: Box<LiveTrade>,
        /// When the message was sent, not when the trade happened.
        sent_at: Option<DateTime<Utc>>,
    },
    /// An order or trade changed, but the message couldn't be read. Reload your
    /// orders to be sure you have everything.
    Unreadable { reason: String },
}

/// An open connection for live updates. Made by [`PublicClient::stream`].
/// Dropping it closes the connection.
#[derive(Debug)]
pub struct LiveUpdates {
    updates: mpsc::UnboundedReceiver<Result<LiveUpdate>>,
    is_connected: Arc<AtomicBool>,
    keep_open: watch::Sender<()>,
    task: JoinHandle<()>,
}

impl PublicClient {
    /// Connects for live updates about orders and trades. Must be called from
    /// inside a Tokio program.
    ///
    /// ```no_run
    /// use public_rs::{PublicClient, streaming::{LiveUpdate, StreamOptions}};
    ///
    /// # async fn run(client: PublicClient) -> public_rs::Result<()> {
    /// let mut updates = client.stream(StreamOptions::default())?;
    /// while let Some(update) = updates.next().await {
    ///     match update? {
    ///         LiveUpdate::Order { order, .. } => println!("{} {}", order.order_id, order.status),
    ///         other => println!("{other:?}"),
    ///     }
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn stream(&self, options: StreamOptions) -> Result<LiveUpdates> {
        options.check()?;
        let accounts = options.account_names(self.account_if_set())?;
        let channels = options.channel_names()?;
        let runtime = Handle::try_current().map_err(|_| {
            Error::InvalidInput("live updates need a running Tokio program".to_owned())
        })?;
        let (sender, updates) = mpsc::unbounded_channel();
        let (keep_open, closing) = watch::channel(());
        let is_connected = Arc::new(AtomicBool::new(false));
        let connection = connection::Connection::new(
            self.clone(),
            options,
            accounts,
            channels,
            sender,
            Arc::clone(&is_connected),
        )?;
        Ok(LiveUpdates {
            updates,
            is_connected,
            keep_open,
            task: runtime.spawn(connection.run(closing)),
        })
    }
}

impl LiveUpdates {
    /// Waits for the next update. An error is always the last thing before
    /// `None`: it means no more connections will be tried.
    pub async fn next(&mut self) -> Option<Result<LiveUpdate>> {
        self.updates.recv().await
    }

    pub fn is_connected(&self) -> bool {
        self.is_connected.load(Ordering::Relaxed)
    }

    /// Whether it is connected or still trying to be.
    pub fn is_running(&self) -> bool {
        !self.task.is_finished()
    }

    /// Closes the connection and waits until that's done. Dropping also closes
    /// it, without waiting.
    pub async fn close(self) {
        drop(self.keep_open);
        let mut task = self.task;
        if tokio::time::timeout(CLOSE_TIMEOUT * 2, &mut task)
            .await
            .is_err()
        {
            task.abort();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accounts_and_channels_are_checked() {
        let names = |accounts: &[&str], own| {
            StreamOptions {
                accounts: accounts.iter().map(|&a| a.to_owned()).collect(),
                ..StreamOptions::default()
            }
            .account_names(own)
        };
        assert_eq!(names(&[], Some("A")).unwrap(), ["A"]);
        assert_eq!(names(&[], None).unwrap(), ["*"]);
        assert_eq!(names(&["B", " C ", "B"], Some("A")).unwrap(), ["B", "C"]);
        assert!(names(&["*", "B"], None).is_err());
        assert!(names(&[" "], Some("A")).is_err());

        let none = StreamOptions {
            channels: vec![],
            ..StreamOptions::default()
        };
        assert!(none.channel_names().is_err());
    }
}
