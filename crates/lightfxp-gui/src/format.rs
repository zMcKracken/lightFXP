// SPDX-License-Identifier: GPL-3.0-or-later

//! Formatting of values for display.

use lightfxp_config::choices::{SizeFormat, SpeedFormat};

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

/// How sizes and speeds are written, as FlashFXP's "Display: Size Format"
/// and "Display: Speed format" say.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Display {
    /// How sizes are written.
    pub size: SizeFormat,
    /// How speeds are written.
    pub speed: SpeedFormat,
}

/// A whole number with its thousands apart: `1 234 567`.
fn grouped(number: u64) -> String {
    let digits = number.to_string();
    let mut text = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(' ');
        }
        text.push(digit);
    }
    text
}

impl Display {
    /// A size in bytes.
    #[must_use]
    pub fn size(self, bytes: u64) -> String {
        match self.size {
            SizeFormat::Auto => size(bytes),
            SizeFormat::Kilobytes => format!("{} KB", grouped(bytes.div_ceil(1024))),
            SizeFormat::Bytes => grouped(bytes),
        }
    }

    /// A speed in bytes per second.
    #[must_use]
    pub fn speed(self, bytes_per_second: u64) -> String {
        match self.speed {
            SpeedFormat::Auto => speed(bytes_per_second),
            SpeedFormat::KilobytesPerSecond => {
                format!("{} KB/s", grouped(bytes_per_second / 1024))
            }
            SpeedFormat::KilobitsPerSecond => {
                format!(
                    "{} kbit/s",
                    grouped(bytes_per_second.saturating_mul(8) / 1000)
                )
            }
        }
    }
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
    fn sizes_and_speeds_as_the_preferences_say() {
        let auto = Display::default();
        assert_eq!(auto.size(1536), "1.50 KB");
        assert_eq!(auto.speed(11_500_000), "11.0 MB/s");

        let kilobytes = Display {
            size: SizeFormat::Kilobytes,
            speed: SpeedFormat::KilobytesPerSecond,
        };
        assert_eq!(kilobytes.size(0), "0 KB");
        assert_eq!(
            kilobytes.size(1),
            "1 KB",
            "a file that is there is not shown as nothing"
        );
        assert_eq!(kilobytes.size(1024), "1 KB");
        assert_eq!(kilobytes.size(1025), "2 KB");
        assert_eq!(kilobytes.size(94_371_840), "92 160 KB");
        assert_eq!(kilobytes.speed(11_500_000), "11 230 KB/s");

        let exact = Display {
            size: SizeFormat::Bytes,
            speed: SpeedFormat::KilobitsPerSecond,
        };
        assert_eq!(exact.size(0), "0");
        assert_eq!(exact.size(999), "999");
        assert_eq!(exact.size(1000), "1 000");
        assert_eq!(exact.size(94_371_840), "94 371 840");
        assert_eq!(exact.size(u64::MAX), "18 446 744 073 709 551 615");
        assert_eq!(exact.speed(125_000), "1 000 kbit/s");
        assert_eq!(exact.speed(u64::MAX), "18 446 744 073 709 551 kbit/s");
    }

    #[test]
    fn speeds() {
        assert_eq!(speed(11_500_000), "11.0 MB/s");
    }
}
