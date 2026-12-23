use std::time::Duration;

use uuid::Uuid;

use crate::streaming::StreamOptions;

const STABLE_AFTER: Duration = Duration::from_secs(60);

/// Decides how long to wait before connecting again.
pub(super) struct Backoff {
    min_delay: Duration,
    max_delay: Duration,
    max_attempts: Option<u32>,
    attempts: u32,
}

impl Backoff {
    pub fn new(options: &StreamOptions) -> Self {
        Self {
            min_delay: options.min_reconnect_delay,
            max_delay: options.max_reconnect_delay,
            max_attempts: options.max_reconnects,
            attempts: 0,
        }
    }

    pub fn connection_lasted(&mut self, duration: Duration) {
        if duration >= STABLE_AFTER {
            self.attempts = 0;
        }
    }

    /// `None` means give up.
    pub fn next_delay(&mut self) -> Option<Duration> {
        if self.max_attempts.is_some_and(|most| self.attempts >= most) {
            return None;
        }
        let delay = self
            .min_delay
            .saturating_mul(2_u32.saturating_pow(self.attempts))
            .min(self.max_delay);
        self.attempts = self.attempts.saturating_add(1);
        Some(delay.mul_f64(random_between_half_and_one()))
    }
}

/// Spreads reconnections out, so that programs cut off together don't all
/// return at the same moment.
fn random_between_half_and_one() -> f64 {
    let [first, second, ..] = *Uuid::new_v4().as_bytes();
    0.5 + f64::from(u16::from_be_bytes([first, second])) / f64::from(u16::MAX) / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seconds(backoff: &mut Backoff) -> f64 {
        backoff.next_delay().unwrap().as_secs_f64()
    }

    #[test]
    fn waits_double_up_to_the_limit_and_restart_after_a_stable_connection() {
        let mut backoff = Backoff::new(&StreamOptions::default());
        for full in [1.0, 2.0, 4.0, 8.0, 16.0, 30.0, 30.0] {
            let wait = seconds(&mut backoff);
            assert!((full / 2.0..=full).contains(&wait), "{wait} of {full}");
        }
        backoff.connection_lasted(Duration::from_secs(59));
        assert!(seconds(&mut backoff) >= 15.0);
        backoff.connection_lasted(Duration::from_secs(60));
        assert!(seconds(&mut backoff) <= 1.0);
    }

    #[test]
    fn gives_up_after_the_chosen_number_of_attempts() {
        let mut backoff = Backoff::new(&StreamOptions {
            max_reconnects: Some(2),
            ..StreamOptions::default()
        });
        assert!(backoff.next_delay().is_some());
        assert!(backoff.next_delay().is_some());
        assert!(backoff.next_delay().is_none());
    }
}
