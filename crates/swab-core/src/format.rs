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

/// [`bytes`] with one decimal from a gigabyte up (`42.6 GB`): when whole units would show two
/// different sizes as one.
pub fn bytes_precise(n: u64) -> String {
    if n < 1_000_000_000 {
        return bytes(n);
    }
    let gb = n as f64 / 1e9;
    if gb < 1000. {
        format!("{gb:.1} GB")
    } else {
        format!("{:.1} TB", gb / 1000.)
    }
}

/// How long ago `then` was, in words: `just now`, `5 min ago`, `3 hours ago`, `yesterday`,
/// `12 days ago`, `5 months ago`.
pub fn age(then: SystemTime, now: SystemTime) -> String {
    let secs = now.duration_since(then).unwrap_or(Duration::ZERO).as_secs();
    let plural = |n: u64, unit: &str| format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" });
    match secs {
        0..60 => "just now".into(),
        60..3_600 => format!("{} min ago", secs / 60),
        3_600..86_400 => plural(secs / 3_600, "hour"),
        86_400..172_800 => "yesterday".into(),
        _ => match secs / 86_400 {
            days @ 2..=30 => plural(days, "day"),
            days @ 31..=364 => plural(days / 30, "month"),
            days => plural(days / 365, "year"),
        },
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
        // Where whole units would read the same, one decimal tells them apart.
        assert_eq!(bytes(42_100_000_000), bytes(42_400_000_000));
        assert_eq!(bytes_precise(42_100_000_000), "42.1 GB");
        assert_eq!(bytes_precise(42_400_000_000), "42.4 GB");
        assert_eq!(bytes_precise(3_200_000_000_000), "3.2 TB");
        assert_eq!(bytes_precise(552_000_000), "552 MB");
    }

    #[test]
    fn ages() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000 * 86_400);
        let ago = |secs: u64| age(now - Duration::from_secs(secs), now);
        let day = 86_400;
        assert_eq!(ago(10), "just now");
        assert_eq!(ago(17 * 60), "17 min ago");
        assert_eq!(ago(3_600), "1 hour ago");
        assert_eq!(ago(5 * 3_600), "5 hours ago");
        assert_eq!(ago(day + 60), "yesterday");
        assert_eq!(ago(12 * day), "12 days ago");
        assert_eq!(ago(90 * day), "3 months ago");
        assert_eq!(ago(800 * day), "2 years ago");
        assert_eq!(age(now + Duration::from_secs(60), now), "just now");
    }
}
