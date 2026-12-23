use std::time::Duration;

use tokio::time::Instant;

/// How long to wait for something, and how often to check.
///
/// ```
/// use std::time::Duration;
/// use public_rs::Wait;
///
/// let a_minute = Wait::up_to(Duration::from_secs(60));
/// let often = Wait::forever().every(Duration::from_millis(500));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wait {
    timeout: Option<Duration>,
    interval: Option<Duration>,
}

impl Wait {
    /// Gives up after this long.
    pub fn up_to(timeout: Duration) -> Self {
        Self {
            timeout: Some(timeout),
            interval: None,
        }
    }

    /// Never gives up.
    pub fn forever() -> Self {
        Self {
            timeout: None,
            interval: None,
        }
    }

    /// Changes how often to check. Each wait has its own usual pace.
    #[must_use]
    pub fn every(mut self, interval: Duration) -> Self {
        self.interval = Some(interval);
        self
    }

    pub(crate) fn start(self, usual_interval: Duration) -> Ticker {
        Ticker {
            deadline: self
                .timeout
                .and_then(|timeout| Instant::now().checked_add(timeout)),
            interval: self
                .interval
                .unwrap_or(usual_interval)
                .max(Duration::from_millis(1)),
        }
    }
}

pub(crate) struct Ticker {
    deadline: Option<Instant>,
    interval: Duration,
}

impl Ticker {
    /// Runs one check, or returns `None` if time runs out first.
    pub async fn check<T>(&self, check: impl Future<Output = T>) -> Option<T> {
        match self.deadline {
            Some(deadline) => tokio::time::timeout_at(deadline, check).await.ok(),
            None => Some(check.await),
        }
    }

    /// Waits until the next check is due, or returns `None` if time runs out.
    pub async fn pause(&self) -> Option<()> {
        self.check(tokio::time::sleep(self.interval)).await
    }
}
