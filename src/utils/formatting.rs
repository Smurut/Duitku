//! Format dan parsing nominal (per mata uang, mengikuti bahasa) serta tanggal.
//!
//! Pemisah angka mengikuti bahasa aplikasi:
//! Indonesia `1.500.000,50`, English `1,500,000.50`.

use chrono::{Datelike, NaiveDate};

use crate::currency::Currency;
use crate::i18n::{language, t, tf, Key, Language};
use crate::models::{CurrencyStyle, Settings, MAX_AMOUNT};

/// (pemisah ribuan, pemisah desimal) untuk bahasa saat ini.
pub fn separators() -> (char, char) {
    match language() {
        Language::Id => ('.', ','),
        Language::En => (',', '.'),
    }
}

/// 1500000 -> "1.500.000" (Indonesia) / "1,500,000" (English)
pub fn group_thousands(value: u64) -> String {
    let (thousands, _) = separators();
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(thousands);
        }
        out.push(c);
    }
    out
}

/// Angka saja tanpa simbol, dengan desimal sesuai mata uang: 123456 USD -> "1.234,56".
/// Dipakai juga untuk mengisi kolom nominal saat mengedit.
pub fn plain_amount(amount: i64, currency: Currency) -> String {
    let (_, decimal) = separators();
    let abs = amount.unsigned_abs();
    let per = currency.minor_per_major() as u64;
    let mut out = String::new();
    if amount < 0 {
        out.push('-');
    }
    out.push_str(&group_thousands(abs / per));
    if currency.decimals() > 0 {
        out.push(decimal);
        out.push_str(&format!(
            "{:0width$}",
            abs % per,
            width = currency.decimals() as usize
        ));
    }
    out
}

/// Nominal lengkap dengan simbol: "Rp1.500.000", "$1,234.50", "¥1,500".
pub fn money_in(amount: i64, currency: Currency, settings: &Settings) -> String {
    let prefix = match settings.currency_style {
        CurrencyStyle::Compact => currency.symbol().to_owned(),
        CurrencyStyle::Spaced => format!("{} ", currency.symbol()),
        CurrencyStyle::Code => format!("{} ", currency.code()),
    };
    let body = plain_amount(amount.saturating_abs(), currency);
    let sign = if amount < 0 { "-" } else { "" };
    // "Tampilkan desimal" hanya berlaku bagi mata uang tanpa desimal bawaan Rupiah.
    let extra = if settings.show_decimals && currency == Currency::Idr {
        format!("{}00", separators().1)
    } else {
        String::new()
    };
    format!("{sign}{prefix}{body}{extra}")
}

/// Nominal dalam mata uang utama pengguna.
pub fn money(amount: i64, settings: &Settings) -> String {
    money_in(amount, settings.main_currency, settings)
}

/// Versi ringkas untuk sumbu grafik: 1,5 jt / 1.5M, 250 rb / 250K.
/// `value` dalam satuan utama (rupiah, dolar, ...).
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
    let text = format!("{scaled:.1}").replace('.', &separators().1.to_string());
    let number = text.trim_end_matches(&format!("{}0", separators().1));
    match unit {
        Some(unit) => format!("{number} {}", t(unit)),
        None => number.to_owned(),
    }
}

/// Kurs untuk ditampilkan: 16.800,50 / 0,8473 / 0,006452 (desimal menyesuaikan besarnya).
pub fn rate_text(rate: f64) -> String {
    let decimals = if rate >= 100.0 {
        2
    } else if rate >= 0.01 {
        4
    } else {
        6
    };
    let scaled = (rate * 10f64.powi(decimals)).round() as u64;
    let per = 10u64.pow(decimals as u32);
    format!(
        "{}{}{:0width$}",
        group_thousands(scaled / per),
        separators().1,
        scaled % per,
        width = decimals as usize
    )
}

/// Waktu lokal singkat: "20 Des 2026 10:43" / "Dec 20, 2026 10:43".
pub fn datetime_short(at: chrono::DateTime<chrono::Utc>) -> String {
    let local = at.with_timezone(&chrono::Local);
    format!(
        "{} {}",
        date_short(local.date_naive()),
        local.format("%H:%M")
    )
}

/// Seperti `money_short`, tetapi `minor` dalam satuan terkecil (sen untuk USD).
pub fn money_short_in(minor: f64, currency: Currency) -> String {
    money_short(minor / currency.minor_per_major() as f64)
}

/// Menerima nominal sesuai bahasa dan mata uang, mis. (Indonesia, IDR) "1500000", "1.500.000",
/// "Rp 1.500.000", "1.500.000,00"; (English, USD) "1,234.50", "$1234.5".
/// Hasilnya dalam satuan terkecil. Menolak angka negatif, desimal berlebih, dan pemisah
/// ribuan yang janggal.
pub fn parse_amount(input: &str, currency: Currency) -> Result<i64, String> {
    let (thousands, decimal) = separators();
    let mut text: String = input.chars().filter(|c| !c.is_whitespace()).collect();
    let lower = text.to_lowercase();
    for prefix in [
        currency.code().to_lowercase(),
        currency.symbol().to_lowercase(),
        "rp".to_owned(),
    ] {
        if prefix == "rp" && currency != Currency::Idr {
            continue;
        }
        if lower.starts_with(&prefix) {
            text = text[prefix.len()..].to_owned();
            break;
        }
    }
    if text.is_empty() {
        return Err(t(Key::ErrAmountRequired).into());
    }
    if text.starts_with('-') {
        return Err(t(Key::ErrAmountNegative).into());
    }
    let invalid = || t(Key::ErrAmountInvalid).to_owned();
    let decimals = currency.decimals() as usize;

    let (integer, fraction) = match text.split_once(decimal) {
        Some((int, frac)) => (int, Some(frac)),
        None => (text.as_str(), None),
    };
    let mut minor_fraction = 0i64;
    if let Some(frac) = fraction {
        if frac.is_empty() || !frac.chars().all(|c| c.is_ascii_digit()) {
            return Err(invalid());
        }
        if decimals == 0 {
            if !frac.chars().all(|c| c == '0') {
                return Err(t(Key::ErrAmountWhole).into());
            }
        } else {
            if frac.len() > decimals && !frac[decimals..].chars().all(|c| c == '0') {
                return Err(tf(Key::ErrAmountDecimals, &[("n", &decimals)]));
            }
            let padded = format!(
                "{:0<width$}",
                &frac[..frac.len().min(decimals)],
                width = decimals
            );
            minor_fraction = padded.parse().map_err(|_| invalid())?;
        }
    }

    let groups: Vec<&str> = integer.split(thousands).collect();
    let digits_only = |g: &str| !g.is_empty() && g.chars().all(|c| c.is_ascii_digit());
    if !groups.iter().all(|g| digits_only(g)) {
        return Err(invalid());
    }
    if groups.len() > 1 && (groups[0].len() > 3 || groups[1..].iter().any(|g| g.len() != 3)) {
        return Err(invalid());
    }
    let too_large = || tf(Key::ErrTooLarge, &[("what", &t(Key::FldAmount))]);
    let whole: i64 = groups.concat().parse().map_err(|_| too_large())?;
    let minor = whole
        .checked_mul(currency.minor_per_major())
        .and_then(|v| v.checked_add(minor_fraction))
        .ok_or_else(too_large)?;
    if minor > MAX_AMOUNT {
        return Err(too_large());
    }
    Ok(minor)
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
    use crate::i18n::set_language;

    fn settings() -> Settings {
        Settings::default()
    }

    #[test]
    fn formats_rupiah_in_indonesian() {
        set_language(Language::Id);
        let mut s = settings();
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
    fn number_separators_follow_the_language() {
        let mut s = settings();
        set_language(Language::En);
        assert_eq!(money(1_500_000, &s), "Rp1,500,000");
        s.show_decimals = true;
        assert_eq!(money(999, &s), "Rp999.00");
        assert_eq!(money_short(1_500_000.0), "1.5 M");
        assert_eq!(group_thousands(1_234_567), "1,234,567");
        set_language(Language::Id);
        assert_eq!(group_thousands(1_234_567), "1.234.567");
        assert_eq!(money_short(1_500_000.0), "1,5 jt");
    }

    #[test]
    fn formats_each_currency_with_its_own_decimals() {
        let s = settings();
        set_language(Language::En);
        assert_eq!(money_in(123_456, Currency::Usd, &s), "$1,234.56");
        assert_eq!(money_in(5, Currency::Eur, &s), "€0.05");
        assert_eq!(money_in(-250_000, Currency::Gbp, &s), "-£2,500.00");
        assert_eq!(money_in(1_500, Currency::Jpy, &s), "¥1,500");
        assert_eq!(money_in(99, Currency::Sgd, &s), "S$0.99");
        set_language(Language::Id);
        assert_eq!(money_in(123_456, Currency::Usd, &s), "$1.234,56");
        assert_eq!(money_in(1_500, Currency::Jpy, &s), "¥1.500");
        let mut code = settings();
        code.currency_style = CurrencyStyle::Code;
        assert_eq!(money_in(10_000, Currency::Usd, &code), "USD 100,00");
        code.currency_style = CurrencyStyle::Spaced;
        assert_eq!(money_in(10_000, Currency::Usd, &code), "$ 100,00");
    }

    #[test]
    fn show_decimals_only_affects_rupiah() {
        let mut s = settings();
        s.show_decimals = true;
        set_language(Language::Id);
        assert_eq!(money_in(1_500, Currency::Jpy, &s), "¥1.500");
        assert_eq!(money_in(100, Currency::Usd, &s), "$1,00");
        assert_eq!(money_in(1_500, Currency::Idr, &s), "Rp1.500,00");
    }

    #[test]
    fn main_currency_setting_changes_money() {
        let mut s = settings();
        s.main_currency = Currency::Usd;
        set_language(Language::Id);
        assert_eq!(money(150_050, &s), "$1.500,50");
        assert_eq!(money_short_in(150_000_000.0, Currency::Usd), "1,5 jt");
    }

    #[test]
    fn parses_rupiah_in_indonesian() {
        set_language(Language::Id);
        for ok in [
            "1500000",
            "1.500.000",
            "Rp1.500.000",
            "rp 1.500.000,00",
            "IDR 1500000",
        ] {
            assert_eq!(parse_amount(ok, Currency::Idr), Ok(1_500_000), "{ok}");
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
            assert!(parse_amount(bad, Currency::Idr).is_err(), "{bad}");
        }
    }

    #[test]
    fn parses_amounts_in_english() {
        set_language(Language::En);
        for ok in [
            "1500000",
            "1,500,000",
            "Rp1,500,000",
            "1,500,000.00",
            "IDR 1500000",
        ] {
            assert_eq!(parse_amount(ok, Currency::Idr), Ok(1_500_000), "{ok}");
        }
        assert!(parse_amount("1.5", Currency::Idr).is_err());
        assert!(parse_amount("1.500.000", Currency::Idr).is_err());
        set_language(Language::Id);
    }

    #[test]
    fn parses_decimals_into_minor_units() {
        set_language(Language::En);
        assert_eq!(parse_amount("12.50", Currency::Usd), Ok(1_250));
        assert_eq!(parse_amount("$1,234.5", Currency::Usd), Ok(123_450));
        assert_eq!(parse_amount("usd 7", Currency::Usd), Ok(700));
        assert_eq!(parse_amount("0.05", Currency::Eur), Ok(5));
        assert_eq!(parse_amount("2.500", Currency::Gbp), Ok(250));
        assert_eq!(parse_amount("S$10", Currency::Sgd), Ok(1_000));
        assert_eq!(parse_amount("¥1,500", Currency::Jpy), Ok(1_500));
        assert!(parse_amount("12.345", Currency::Usd).is_err());
        assert!(parse_amount("12.", Currency::Usd).is_err());
        assert!(parse_amount("1.5", Currency::Jpy).is_err());
        assert!(parse_amount("-1.00", Currency::Usd).is_err());
        set_language(Language::Id);
        assert_eq!(parse_amount("12,50", Currency::Usd), Ok(1_250));
        assert_eq!(parse_amount("1.234,56", Currency::Usd), Ok(123_456));
        assert_eq!(parse_amount("1.500,00", Currency::Jpy), Ok(1_500));
        assert!(parse_amount("1.5", Currency::Usd).is_err());
        assert!(parse_amount("12,345", Currency::Usd).is_err());
    }

    #[test]
    fn rejects_amounts_beyond_the_limit_in_minor_units() {
        set_language(Language::En);
        assert!(parse_amount("9,999,999,999,999.99", Currency::Usd).is_ok());
        assert!(parse_amount("10,000,000,000,000", Currency::Usd).is_err());
        assert!(parse_amount("999,999,999,999,999", Currency::Idr).is_ok());
        assert!(parse_amount("1,000,000,000,000,000", Currency::Idr).is_err());
        set_language(Language::Id);
    }

    #[test]
    fn plain_amount_round_trips_through_parse() {
        for lang in [Language::Id, Language::En] {
            set_language(lang);
            for currency in Currency::ALL {
                for amount in [1, 99, 100, 123_456, 98_765_432_101] {
                    let text = plain_amount(amount, currency);
                    assert_eq!(parse_amount(&text, currency), Ok(amount), "{lang:?} {text}");
                }
            }
        }
        set_language(Language::Id);
    }

    #[test]
    fn dates_and_units_follow_language() {
        let d = NaiveDate::from_ymd_opt(2026, 12, 17).unwrap();
        set_language(Language::En);
        assert_eq!(date_short(d), "Dec 17, 2026");
        assert_eq!(date_long(d), "Thursday, December 17, 2026");
        assert_eq!(month_abbrev(5), "May");
        assert_eq!(money_short(250_000.0), "250 K");
        assert_eq!(money_short(3e9), "3 B");
        assert!(parse_amount("-5", Currency::Idr)
            .unwrap_err()
            .contains("negative"));
        set_language(Language::Id);
        assert!(parse_amount("-5", Currency::Idr)
            .unwrap_err()
            .contains("negatif"));
    }

    #[test]
    fn formats_rates_for_display() {
        set_language(Language::Id);
        assert_eq!(rate_text(16_800.5), "16.800,50");
        assert_eq!(rate_text(0.8473), "0,8473");
        assert_eq!(rate_text(0.00006), "0,000060");
        assert_eq!(rate_text(155.2), "155,20");
        assert_eq!(rate_text(1.29), "1,2900");
        set_language(Language::En);
        assert_eq!(rate_text(16_800.5), "16,800.50");
        set_language(Language::Id);
    }

    #[test]
    fn formats_dates() {
        set_language(Language::Id);
        let d = NaiveDate::from_ymd_opt(2026, 12, 17).unwrap();
        assert_eq!(date_short(d), "17 Des 2026");
        assert_eq!(date_long(d), "Kamis, 17 Desember 2026");
    }
}
