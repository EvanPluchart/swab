//! Sizes and ages as people read them.

use std::time::{Duration, SystemTime};

/// Decimal units, as Finder shows them: `1.2 GB`.
pub fn bytes(n: u64) -> String {
    const UNITS: [&str; 5] = ["KB", "MB", "GB", "TB", "PB"];
    if n < 1000 {
        return format!("{n} bytes");
    }
    let mut value = n as f64 / 1000.0;
    let mut unit = 0;
    while value >= 999.95 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    if value < 10.0 {
        format!("{value:.1} {}", UNITS[unit])
    } else {
        format!("{value:.0} {}", UNITS[unit])
    }
}

/// How long ago `then` was: `today`, `3 days ago`, `5 months ago`.
pub fn age(then: SystemTime, now: SystemTime) -> String {
    let days = now.duration_since(then).unwrap_or(Duration::ZERO).as_secs() / 86_400;
    let plural = |n: u64, unit: &str| format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" });
    match days {
        0 => "today".into(),
        1..=30 => plural(days, "day"),
        31..=364 => plural(days / 30, "month"),
        _ => plural(days / 365, "year"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes() {
        assert_eq!(bytes(0), "0 bytes");
        assert_eq!(bytes(999), "999 bytes");
        assert_eq!(bytes(1_000), "1.0 KB");
        assert_eq!(bytes(1_234_567), "1.2 MB");
        assert_eq!(bytes(45_600_000_000), "46 GB");
        assert_eq!(bytes(999_999_999), "1.0 GB");
    }

    #[test]
    fn ages() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000 * 86_400);
        let ago = |days: u64| age(now - Duration::from_secs(days * 86_400), now);
        assert_eq!(ago(0), "today");
        assert_eq!(ago(1), "1 day ago");
        assert_eq!(ago(12), "12 days ago");
        assert_eq!(ago(90), "3 months ago");
        assert_eq!(ago(800), "2 years ago");
        assert_eq!(age(now + Duration::from_secs(60), now), "today");
    }
}
