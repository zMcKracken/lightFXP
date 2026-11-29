// SPDX-License-Identifier: GPL-3.0-or-later

//! Formatting of values for display.

/// A size in bytes as a short human-readable string, in binary multiples.
#[must_use]
pub fn size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["KB", "MB", "GB", "TB", "PB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    // Precision loss above 2^53 bytes is irrelevant for a three-digit display.
    #[expect(clippy::cast_precision_loss, reason = "display only")]
    let mut value = bytes as f64 / 1024.0;
    let mut unit = "KB";
    for next in UNITS.into_iter().skip(1) {
        if value < 1024.0 {
            break;
        }
        value /= 1024.0;
        unit = next;
    }
    if value >= 100.0 {
        format!("{value:.0} {unit}")
    } else if value >= 10.0 {
        format!("{value:.1} {unit}")
    } else {
        format!("{value:.2} {unit}")
    }
}

/// A transfer speed in bytes per second.
#[must_use]
pub fn speed(bytes_per_second: u64) -> String {
    format!("{}/s", size(bytes_per_second))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes() {
        assert_eq!(size(0), "0 B");
        assert_eq!(size(1023), "1023 B");
        assert_eq!(size(1024), "1.00 KB");
        assert_eq!(size(1536), "1.50 KB");
        assert_eq!(size(15 * 1024), "15.0 KB");
        assert_eq!(size(150 * 1024), "150 KB");
        assert_eq!(size(90 * 1024 * 1024), "90.0 MB");
        assert_eq!(size(1024 * 1024 * 1024), "1.00 GB");
        assert_eq!(size(u64::MAX), "16384 PB");
    }

    #[test]
    fn speeds() {
        assert_eq!(speed(11_500_000), "11.0 MB/s");
    }
}
