//! Format tampilan berbahasa Indonesia (ukuran & tanggal).

use chrono::{DateTime, Datelike, Local, TimeZone, Timelike};

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "Mei", "Jun", "Jul", "Agu", "Sep", "Okt", "Nov", "Des",
];

/// `1_234_000_000` → `"1,2 GB"` (satuan SI, koma desimal).
pub fn format_size(bytes: u64) -> String {
    let b = bytes as f64;
    if bytes >= 100_000_000 {
        format!("{:.1} GB", b / 1e9).replace('.', ",")
    } else if bytes >= 1_000_000 {
        format!("{:.0} MB", b / 1e6)
    } else if bytes >= 1_000 {
        format!("{:.0} KB", b / 1e3)
    } else {
        format!("{bytes} B")
    }
}

/// `14 Des 2026, 08:42`
pub fn format_datetime<Tz: TimeZone>(dt: &DateTime<Tz>) -> String {
    format!(
        "{} {} {}, {:02}:{:02}",
        dt.day(),
        MONTHS[dt.month0() as usize],
        dt.year(),
        dt.hour(),
        dt.minute()
    )
}

/// Format dari unix timestamp dalam zona waktu lokal.
pub fn format_timestamp(ts: i64) -> String {
    match Local.timestamp_opt(ts, 0).single() {
        Some(dt) => format_datetime(&dt),
        None => "—".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    #[test]
    fn sizes() {
        assert_eq!(format_size(1_200_000_000), "1,2 GB");
        assert_eq!(format_size(5_000_000_000), "5,0 GB");
        assert_eq!(format_size(800_000_000), "0,8 GB");
        assert_eq!(format_size(52_000_000), "52 MB");
        assert_eq!(format_size(4_000), "4 KB");
        assert_eq!(format_size(12), "12 B");
    }

    #[test]
    fn dates() {
        let dt = Utc.with_ymd_and_hms(2026, 12, 14, 8, 42, 0).unwrap();
        assert_eq!(format_datetime(&dt), "14 Des 2026, 08:42");
        let dt = Utc.with_ymd_and_hms(2026, 5, 6, 7, 30, 0).unwrap();
        assert_eq!(format_datetime(&dt), "6 Mei 2026, 07:30");
    }
}
