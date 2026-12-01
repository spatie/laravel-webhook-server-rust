use std::{
    fmt::Debug,
    time::{Duration, SystemTime},
};

/// Computes the delay after a failed attempt (numbered from one).
pub trait BackoffStrategy: Debug + Send + Sync {
    /// Delay before another attempt, excluding jitter and Retry-After.
    fn wait_after_attempt(&self, attempt: u32) -> Duration;
}

/// Delays of 10, 100, 1,000, 10,000 and then 100,000 seconds.
#[derive(Debug, Default)]
pub struct ExponentialBackoffStrategy;

impl BackoffStrategy for ExponentialBackoffStrategy {
    fn wait_after_attempt(&self, attempt: u32) -> Duration {
        Duration::from_secs(10_u64.pow(attempt.min(5)))
    }
}

pub(crate) fn retry_after(value: &str, now: SystemTime) -> Option<Duration> {
    let value = value.trim();
    if !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()) {
        let seconds = value.parse::<u64>().ok()?;
        now.checked_add(Duration::from_secs(seconds))?;
        return Some(Duration::from_secs(seconds));
    }
    Some(
        httpdate::parse_http_date(value)
            .ok()?
            .duration_since(now)
            .unwrap_or_default(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retry_after_parses_dates_and_seconds_without_shortening_or_overflowing() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(784111770);
        for value in [
            "Sun, 06 Nov 1994 08:49:37 GMT",
            "Sunday, 06-Nov-94 08:49:37 GMT",
            "Sun Nov  6 08:49:37 1994",
            " 7 ",
        ] {
            assert_eq!(
                retry_after(value, now),
                Some(Duration::from_secs(7)),
                "{value}"
            );
        }
        assert_eq!(
            retry_after("Sun, 06 Nov 1994 08:49:29 GMT", now),
            Some(Duration::ZERO)
        );
        for value in ["-1", "1.5", "invalid", "18446744073709551615", ""] {
            assert_eq!(retry_after(value, now), None, "{value}");
        }
    }

    #[test]
    fn exponential_backoff_grows_and_caps_after_the_fifth_attempt() {
        let strategy = ExponentialBackoffStrategy;
        assert_eq!(
            [1, 2, 3, 4, 5, 6, u32::MAX]
                .map(|attempt| strategy.wait_after_attempt(attempt).as_secs()),
            [10, 100, 1000, 10000, 100000, 100000, 100000]
        );
    }
}
