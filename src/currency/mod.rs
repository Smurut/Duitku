//! Mata uang yang didukung, satuan terkecil, dan pembulatan.
//!
//! Semua nominal disimpan sebagai bilangan bulat dalam **satuan terkecil** mata uangnya:
//! IDR dan JPY tanpa desimal (1 = Rp1 / ¥1), USD/EUR/GBP/SGD dua desimal (1 = 1 sen).
//! Karena IDR 0 desimal, data lama (rupiah bulat) otomatis benar sebagai IDR.

pub mod fetch;
pub mod rates;
pub mod sync;

use serde::{Deserialize, Serialize};

use crate::i18n::Key;

pub use rates::{Bag, Converter, RateStatus, RateTable, RatesState};

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub enum Currency {
    #[default]
    #[serde(rename = "IDR")]
    Idr,
    #[serde(rename = "USD")]
    Usd,
    #[serde(rename = "EUR")]
    Eur,
    #[serde(rename = "GBP")]
    Gbp,
    #[serde(rename = "JPY")]
    Jpy,
    #[serde(rename = "SGD")]
    Sgd,
}

impl Currency {
    pub const ALL: [Currency; 6] = [
        Currency::Idr,
        Currency::Usd,
        Currency::Eur,
        Currency::Gbp,
        Currency::Jpy,
        Currency::Sgd,
    ];

    /// Posisi tetap untuk `Bag` dan tabel kurs.
    pub const fn index(self) -> usize {
        match self {
            Currency::Idr => 0,
            Currency::Usd => 1,
            Currency::Eur => 2,
            Currency::Gbp => 3,
            Currency::Jpy => 4,
            Currency::Sgd => 5,
        }
    }

    pub const fn code(self) -> &'static str {
        match self {
            Currency::Idr => "IDR",
            Currency::Usd => "USD",
            Currency::Eur => "EUR",
            Currency::Gbp => "GBP",
            Currency::Jpy => "JPY",
            Currency::Sgd => "SGD",
        }
    }

    pub fn from_code(code: &str) -> Option<Currency> {
        Self::ALL
            .into_iter()
            .find(|c| c.code().eq_ignore_ascii_case(code.trim()))
    }

    pub const fn symbol(self) -> &'static str {
        match self {
            Currency::Idr => "Rp",
            Currency::Usd => "$",
            Currency::Eur => "€",
            Currency::Gbp => "£",
            Currency::Jpy => "¥",
            Currency::Sgd => "S$",
        }
    }

    /// Jumlah angka di belakang pemisah desimal.
    pub const fn decimals(self) -> u32 {
        match self {
            Currency::Idr | Currency::Jpy => 0,
            Currency::Usd | Currency::Eur | Currency::Gbp | Currency::Sgd => 2,
        }
    }

    /// Satuan terkecil per 1 satuan utama (1 USD = 100).
    pub const fn minor_per_major(self) -> i64 {
        10i64.pow(self.decimals())
    }

    pub const fn name_key(self) -> Key {
        match self {
            Currency::Idr => Key::CurIdr,
            Currency::Usd => Key::CurUsd,
            Currency::Eur => Key::CurEur,
            Currency::Gbp => Key::CurGbp,
            Currency::Jpy => Key::CurJpy,
            Currency::Sgd => Key::CurSgd,
        }
    }

    /// "USD – US Dollar" untuk pilihan di formulir dan pengaturan.
    pub fn label(self) -> String {
        format!("{} – {}", self.code(), crate::i18n::t(self.name_key()))
    }
}

/// Bagi dua bilangan bulat dan bulatkan setengah menjauhi nol (0,5 -> 1; -0,5 -> -1).
pub fn div_round_half_away(numerator: i128, denominator: i128) -> i128 {
    debug_assert!(denominator > 0);
    if numerator >= 0 {
        (2 * numerator + denominator) / (2 * denominator)
    } else {
        -((2 * -numerator + denominator) / (2 * denominator))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minor_units_follow_the_currency() {
        assert_eq!(Currency::Idr.minor_per_major(), 1);
        assert_eq!(Currency::Jpy.minor_per_major(), 1);
        assert_eq!(Currency::Usd.minor_per_major(), 100);
        assert_eq!(Currency::Eur.decimals(), 2);
        assert_eq!(Currency::Sgd.symbol(), "S$");
    }

    #[test]
    fn codes_round_trip_and_serialize_as_iso() {
        for c in Currency::ALL {
            assert_eq!(Currency::from_code(c.code()), Some(c));
            assert_eq!(
                serde_json::to_string(&c).unwrap(),
                format!("\"{}\"", c.code())
            );
            assert_eq!(
                c.index(),
                Currency::ALL.iter().position(|x| *x == c).unwrap()
            );
        }
        assert_eq!(Currency::from_code(" usd "), Some(Currency::Usd));
        assert_eq!(Currency::from_code("CHF"), None);
        assert_eq!(Currency::default(), Currency::Idr);
        assert!(serde_json::from_str::<Currency>("\"CHF\"").is_err());
    }

    #[test]
    fn rounds_half_away_from_zero() {
        assert_eq!(div_round_half_away(1, 2), 1);
        assert_eq!(div_round_half_away(-1, 2), -1);
        assert_eq!(div_round_half_away(149, 100), 1);
        assert_eq!(div_round_half_away(150, 100), 2);
        assert_eq!(div_round_half_away(-150, 100), -2);
        assert_eq!(div_round_half_away(0, 7), 0);
    }
}
