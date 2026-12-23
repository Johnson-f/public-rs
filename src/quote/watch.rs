use std::{
    collections::{HashMap, VecDeque},
    time::Duration,
};

use tokio::{sync::watch, time::Instant};

use crate::{
    client::PublicClient,
    common::Instrument,
    error::{Error, Result},
    quote::Quote,
};

const FASTEST: Duration = Duration::from_millis(100);
const SLOWEST: Duration = Duration::from_secs(60);
const USUAL_FAILURES_BEFORE_NOTICE: u32 = 10;

/// What [`PriceWatch::next`] reports.
#[derive(Debug)]
#[non_exhaustive]
pub enum PriceEvent {
    Changed(Box<PriceChange>),
    /// Several checks in a row failed, or Public refused the request. Checking
    /// goes on; you may want to stop if the reason won't go away by itself.
    Struggling(Error),
    /// A check worked again after `Struggling`.
    Recovered,
}

#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct PriceChange {
    pub old: Quote,
    pub new: Quote,
    pub changed: Vec<PriceField>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PriceField {
    Last,
    Bid,
    Ask,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Settings {
    interval: Duration,
    paused: bool,
    stopped: bool,
}

/// Pauses, resumes, stops or speeds up a [`PriceWatch`] from anywhere.
#[derive(Debug, Clone)]
pub struct PriceWatchControl(watch::Sender<Settings>);

impl PriceWatchControl {
    pub fn pause(&self) {
        self.0.send_modify(|settings| settings.paused = true);
    }

    pub fn resume(&self) {
        self.0.send_modify(|settings| settings.paused = false);
    }

    /// Makes [`PriceWatch::next`] return `None` from now on.
    pub fn stop(&self) {
        self.0.send_modify(|settings| settings.stopped = true);
    }

    /// Changes how often to check, from 0.1 to 60 seconds.
    pub fn set_interval(&self, interval: Duration) -> Result<()> {
        check_interval(interval)?;
        self.0.send_modify(|settings| settings.interval = interval);
        Ok(())
    }

    pub fn interval(&self) -> Duration {
        self.0.borrow().interval
    }

    pub fn is_paused(&self) -> bool {
        self.0.borrow().paused
    }

    pub fn is_stopped(&self) -> bool {
        self.0.borrow().stopped
    }
}

/// Price changes, found by asking for prices again and again. Made by
/// [`PublicClient::watch_prices`].
///
/// Checks only happen while [`next`](Self::next) is being awaited.
#[derive(Debug)]
pub struct PriceWatch {
    client: PublicClient,
    instruments: Vec<Instrument>,
    control: PriceWatchControl,
    settings: watch::Receiver<Settings>,
    failures_before_notice: u32,
    failures: u32,
    is_struggling: bool,
    last_check: Option<Instant>,
    last_quotes: HashMap<Instrument, Quote>,
    queue: VecDeque<PriceEvent>,
}

impl PublicClient {
    /// Reports when the last price, bid or ask changes, checking every
    /// `interval`, from 0.1 to 60 seconds. The first prices aren't reported,
    /// because there is nothing to compare them with.
    ///
    /// ```no_run
    /// use std::time::Duration;
    /// use public_rs::{Instrument, PublicClient, quote::PriceEvent};
    ///
    /// # async fn run(client: PublicClient) -> public_rs::Result<()> {
    /// let mut prices = client.watch_prices(&[Instrument::equity("AAPL")], Duration::from_secs(2))?;
    /// while let Some(event) = prices.next().await {
    ///     if let PriceEvent::Changed(change) = event {
    ///         println!("{:?} -> {:?}", change.old.last, change.new.last);
    ///     }
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn watch_prices(
        &self,
        instruments: &[Instrument],
        interval: Duration,
    ) -> Result<PriceWatch> {
        self.account()?;
        check_interval(interval)?;
        if instruments.is_empty() {
            return Err(Error::InvalidInput(
                "watch at least one instrument".to_owned(),
            ));
        }
        let (sender, settings) = watch::channel(Settings {
            interval,
            paused: false,
            stopped: false,
        });
        Ok(PriceWatch {
            client: self.clone(),
            instruments: instruments.to_vec(),
            control: PriceWatchControl(sender),
            settings,
            failures_before_notice: USUAL_FAILURES_BEFORE_NOTICE,
            failures: 0,
            is_struggling: false,
            last_check: None,
            last_quotes: HashMap::new(),
            queue: VecDeque::new(),
        })
    }
}

impl PriceWatch {
    /// How many checks in a row must fail before [`PriceEvent::Struggling`].
    /// Default: 10. A refusal that repeating won't fix is reported at once.
    #[must_use]
    pub fn failures_before_notice(mut self, failures: u32) -> Self {
        self.failures_before_notice = failures.max(1);
        self
    }

    /// A handle for pausing, resuming, stopping or changing the speed.
    pub fn control(&self) -> PriceWatchControl {
        self.control.clone()
    }

    pub fn instruments(&self) -> &[Instrument] {
        &self.instruments
    }

    /// Waits for the next event. Returns `None` once stopped.
    pub async fn next(&mut self) -> Option<PriceEvent> {
        loop {
            let settings = *self.settings.borrow_and_update();
            if settings.stopped {
                return None;
            }
            if let Some(event) = self.queue.pop_front() {
                return Some(event);
            }
            if settings.paused {
                self.settings.changed().await.ok()?;
                continue;
            }
            if let Some(last_check) = self.last_check {
                tokio::select! {
                    () = tokio::time::sleep_until(last_check + settings.interval) => {}
                    _ = self.settings.changed() => continue,
                }
            }
            let result = self.client.get_quotes(&self.instruments).await;
            self.last_check = Some(Instant::now());
            match result {
                Ok(quotes) => self.compare(quotes),
                Err(error) => self.count_failure(error),
            }
        }
    }

    fn compare(&mut self, quotes: Vec<Quote>) {
        self.failures = 0;
        if std::mem::take(&mut self.is_struggling) {
            self.queue.push_back(PriceEvent::Recovered);
        }
        for new in quotes {
            let old = self.last_quotes.insert(new.instrument.clone(), new.clone());
            let Some(old) = old else { continue };
            let changed = changed_fields(&old, &new);
            if !changed.is_empty() {
                self.queue
                    .push_back(PriceEvent::Changed(Box::new(PriceChange {
                        old,
                        new,
                        changed,
                    })));
            }
        }
    }

    fn count_failure(&mut self, error: Error) {
        self.failures = self.failures.saturating_add(1);
        let is_serious = self.failures >= self.failures_before_notice || !error.is_temporary();
        if is_serious && !self.is_struggling {
            self.is_struggling = true;
            self.queue.push_back(PriceEvent::Struggling(error));
        }
    }
}

fn changed_fields(old: &Quote, new: &Quote) -> Vec<PriceField> {
    [
        (PriceField::Last, old.last != new.last),
        (PriceField::Bid, old.bid != new.bid),
        (PriceField::Ask, old.ask != new.ask),
    ]
    .into_iter()
    .filter_map(|(field, changed)| changed.then_some(field))
    .collect()
}

fn check_interval(interval: Duration) -> Result<()> {
    if (FASTEST..=SLOWEST).contains(&interval) {
        return Ok(());
    }
    Err(Error::InvalidInput(
        "check prices every 0.1 to 60 seconds".to_owned(),
    ))
}
