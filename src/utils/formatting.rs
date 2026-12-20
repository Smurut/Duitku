//! Format dan parsing Rupiah serta tanggal berbahasa Indonesia.

use chrono::{Datelike, NaiveDate};

use crate::i18n::{t, tf, Key};
use crate::models::{CurrencyStyle, Settings, MAX_AMOUNT};

/// 1500000 -> "1.500.000"
pub fn group_thousands(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    out
}

pub fn money(amount: i64, settings: &Settings) -> String {
    let prefix = match settings.currency_style {
        CurrencyStyle::Compact => "Rp",
        CurrencyStyle::Spaced => "Rp ",
        CurrencyStyle::Code => "IDR ",
    };
    let sign = if amount < 0 { "-" } else { "" };
    let decimals = if settings.show_decimals { ",00" } else { "" };
    format!(
        "{sign}{prefix}{}{decimals}",
        group_thousands(amount.unsigned_abs())
    )
}

/// Versi ringkas untuk sumbu grafik: 1,5 jt, 250 rb.
pub fn money_short(value: f64) -> String {
    let abs = value.abs();
    let (scaled, unit) = if abs >= 1e12 {
        (value / 1e12, Some(Key::UnitTrillion))
    } else if abs >= 1e9 {
        (value / 1e9, Some(Key::UnitBillion))
    } else if abs >= 1e6 {
        (value / 1e6, Some(Key::UnitMillion))
    } else if abs >= 1e3 {
        (value / 1e3, Some(Key::UnitThousand))
    } else {
        (value, None)
    };
    // Pemisah desimal tetap koma, sama seperti format Rupiah di seluruh aplikasi.
    let text = format!("{scaled:.1}").replace('.', ",");
    let number = text.trim_end_matches(",0");
    match unit {
        Some(unit) => format!("{number} {}", t(unit)),
        None => number.to_owned(),
    }
}

/// Menerima "1500000", "1.500.000", "Rp 1.500.000", "1.500.000,00".
/// Menolak angka negatif, pecahan, dan pemisah ribuan yang janggal ("1.5").
pub fn parse_amount(input: &str) -> Result<i64, String> {
    let mut text: String = input.chars().filter(|c| !c.is_whitespace()).collect();
    let lower = text.to_ascii_lowercase();
    if lower.starts_with("rp") {
        text = text[2..].trim_start_matches('.').to_owned();
    } else if lower.starts_with("idr") {
        text = text[3..].to_owned();
    }
    if text.is_empty() {
        return Err(t(Key::ErrAmountRequired).into());
    }
    if text.starts_with('-') {
        return Err(t(Key::ErrAmountNegative).into());
    }
    let invalid = || t(Key::ErrAmountInvalid).to_owned();

    let integer = match text.split_once(',') {
        Some((int, frac)) => {
            if frac.is_empty() || !frac.chars().all(|c| c == '0') {
                return Err(t(Key::ErrAmountWhole).into());
            }
            int
        }
        None => text.as_str(),
    };

    let groups: Vec<&str> = integer.split('.').collect();
    let digits_only = |g: &str| !g.is_empty() && g.chars().all(|c| c.is_ascii_digit());
    if !groups.iter().all(|g| digits_only(g)) {
        return Err(invalid());
    }
    if groups.len() > 1 && (groups[0].len() > 3 || groups[1..].iter().any(|g| g.len() != 3)) {
        return Err(invalid());
    }
    match groups.concat().parse::<i64>() {
        Ok(v) if v <= MAX_AMOUNT => Ok(v),
        _ => Err(tf(Key::ErrTooLarge, &[("what", &t(Key::FldAmount))])),
    }
}

const MONTHS: [Key; 12] = [
    Key::Month1,
    Key::Month2,
    Key::Month3,
    Key::Month4,
    Key::Month5,
    Key::Month6,
    Key::Month7,
    Key::Month8,
    Key::Month9,
    Key::Month10,
    Key::Month11,
    Key::Month12,
];
const DAYS: [Key; 7] = [
    Key::Weekday1,
    Key::Weekday2,
    Key::Weekday3,
    Key::Weekday4,
    Key::Weekday5,
    Key::Weekday6,
    Key::Weekday7,
];

pub fn month_name(month: u32) -> &'static str {
    t(MONTHS[(month.clamp(1, 12) - 1) as usize])
}

/// Tiga huruf pertama nama bulan: "Des" / "Dec".
pub fn month_abbrev(month: u32) -> String {
    month_name(month).chars().take(3).collect()
}

/// Nama hari, Senin = 0.
pub fn weekday_name(index_from_monday: u32) -> &'static str {
    t(DAYS[(index_from_monday % 7) as usize])
}

/// "17 Des 2026" / "Dec 17, 2026"
pub fn date_short(date: NaiveDate) -> String {
    tf(
        Key::DateShort,
        &[
            ("day", &date.day()),
            ("month", &month_abbrev(date.month())),
            ("year", &date.year()),
        ],
    )
}

/// "Kamis, 17 Desember 2026" / "Thursday, December 17, 2026"
pub fn date_long(date: NaiveDate) -> String {
    tf(
        Key::DateLong,
        &[
            (
                "weekday",
                &weekday_name(date.weekday().num_days_from_monday()),
            ),
            ("day", &date.day()),
            ("month", &month_name(date.month())),
            ("year", &date.year()),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_rupiah() {
        let mut s = Settings::default();
        assert_eq!(money(1_500_000, &s), "Rp1.500.000");
        assert_eq!(money(-25_000, &s), "-Rp25.000");
        assert_eq!(money(0, &s), "Rp0");
        s.currency_style = CurrencyStyle::Code;
        s.show_decimals = true;
        assert_eq!(money(999, &s), "IDR 999,00");
        assert_eq!(money_short(1_500_000.0), "1,5 jt");
        assert_eq!(money_short(250_000.0), "250 rb");
    }

    #[test]
    fn parses_amounts() {
        for ok in [
            "1500000",
            "1.500.000",
            "Rp1.500.000",
            "rp 1.500.000,00",
            "IDR 1500000",
        ] {
            assert_eq!(parse_amount(ok), Ok(1_500_000), "{ok}");
        }
        for bad in [
            "",
            "abc",
            "-5",
            "1.5",
            "15.00.000",
            "1,5",
            "1..000",
            "9999999999999999999",
        ] {
            assert!(parse_amount(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn dates_and_units_follow_language_but_money_does_not() {
        use crate::i18n::{set_language, Language};
        let d = NaiveDate::from_ymd_opt(2026, 12, 17).unwrap();
        let s = Settings::default();
        set_language(Language::En);
        assert_eq!(date_short(d), "Dec 17, 2026");
        assert_eq!(date_long(d), "Thursday, December 17, 2026");
        assert_eq!(month_abbrev(5), "May");
        assert_eq!(money_short(1_500_000.0), "1,5 M");
        assert_eq!(money_short(250_000.0), "250 K");
        assert_eq!(money_short(3e9), "3 B");
        // Format Rupiah dan penguraian angka tidak bergantung bahasa.
        assert_eq!(money(1_500_000, &s), "Rp1.500.000");
        assert_eq!(parse_amount("Rp 1.500.000"), Ok(1_500_000));
        assert!(parse_amount("-5").unwrap_err().contains("negative"));
        set_language(Language::Id);
        assert!(parse_amount("-5").unwrap_err().contains("negatif"));
    }

    #[test]
    fn formats_dates() {
        let d = NaiveDate::from_ymd_opt(2026, 12, 17).unwrap();
        assert_eq!(date_short(d), "17 Des 2026");
        assert_eq!(date_long(d), "Kamis, 17 Desember 2026");
    }
}
