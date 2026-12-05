//! The package clock: UTC, whole seconds (the PHP twin's `datetime` precision), honouring test
//! time travel.

use laravel::time::{SignedDuration, Timestamp};

/// Now, truncated to the second.
#[must_use]
pub(crate) fn now() -> Timestamp {
    second(laravel::now().timestamp())
}

/// `instant` truncated to the whole second.
#[must_use]
pub(crate) fn second(instant: Timestamp) -> Timestamp {
    Timestamp::from_second(instant.as_second()).unwrap_or(instant)
}

/// `minutes` minutes from now.
#[must_use]
pub(crate) fn minutes_from_now(minutes: i64) -> Timestamp {
    let now = now();
    now.checked_add(SignedDuration::from_secs(minutes.saturating_mul(60)))
        .unwrap_or(now)
}
