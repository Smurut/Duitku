//! Tabel kurs, konversi, dan status pembaruan kurs.
//!
//! Kurs hanya dipakai untuk **tampilan dan penjumlahan**. Nominal asli transaksi, anggaran,
//! dan target tabungan tidak pernah diubah oleh konversi.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::{div_round_half_away, fetch::FetchError, Currency};

/// Kurs disimpan sebagai pecahan f64 di JSON, tetapi dihitung dengan bilangan bulat
/// berskala agar hasilnya deterministik.
const SCALE: f64 = 1e12;
const MIN_RATE: f64 = 1e-6;
const MAX_RATE: f64 = 1e7;

/// Kurs terakhir yang berhasil diambil. `rates[X]` = berapa X untuk 1 `base`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RateTable {
    pub base: Currency,
    pub rates: BTreeMap<Currency, f64>,
    /// Tanggal kurs menurut penyedia, mis. "2026-12-19".
    #[serde(default)]
    pub rate_date: String,
    /// Waktu aplikasi berhasil mengambil kurs ini.
    pub fetched_at: DateTime<Utc>,
    #[serde(default)]
    pub source: String,
}

impl RateTable {
    /// Membuat tabel dan memastikan isinya masuk akal.
    pub fn new(
        base: Currency,
        rates: BTreeMap<Currency, f64>,
        rate_date: String,
        fetched_at: DateTime<Utc>,
        source: String,
    ) -> Result<Self, String> {
        let table = Self {
            base,
            rates,
            rate_date,
            fetched_at,
            source,
        };
        table.validate()?;
        Ok(table)
    }

    /// Semua mata uang harus ada, positif, berhingga, dan dalam rentang wajar.
    pub fn validate(&self) -> Result<(), String> {
        for c in Currency::ALL {
            let rate = self
                .rates
                .get(&c)
                .copied()
                .ok_or_else(|| format!("missing rate for {}", c.code()))?;
            if !rate.is_finite() || !(MIN_RATE..=MAX_RATE).contains(&rate) {
                return Err(format!("rate for {} out of range: {rate}", c.code()));
            }
        }
        if self.rates[&self.base] != 1.0 {
            return Err("base rate must be 1".into());
        }
        Ok(())
    }

    fn scaled(&self, c: Currency) -> Option<i128> {
        let rate = *self.rates.get(&c)?;
        (rate.is_finite() && rate > 0.0).then(|| (rate * SCALE).round() as i128)
    }

    /// Kurs 1 `from` = berapa `to`, untuk ditampilkan.
    pub fn rate_between(&self, from: Currency, to: Currency) -> Option<f64> {
        Some(self.rates.get(&to)? / self.rates.get(&from)?)
    }

    /// Konversi satuan terkecil `from` ke satuan terkecil `to`, dibulatkan setengah
    /// menjauhi nol ke satuan terkecil tujuan (JPY dan IDR menjadi bilangan bulat).
    /// `None` bila kurs tidak ada atau hasilnya terlalu besar.
    pub fn convert(&self, amount: i64, from: Currency, to: Currency) -> Option<i64> {
        if from == to {
            return Some(amount);
        }
        let numerator = (amount as i128)
            .checked_mul(self.scaled(to)?)?
            .checked_mul(to.minor_per_major() as i128)?;
        let denominator = self
            .scaled(from)?
            .checked_mul(from.minor_per_major() as i128)?;
        i64::try_from(div_round_half_away(numerator, denominator)).ok()
    }
}

/// Jumlah per mata uang. Penjumlahan dilakukan dalam mata uang asli (tepat), baru
/// dikonversi satu kali per mata uang sehingga pembulatan tidak menumpuk.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Bag {
    sums: [i64; 6],
}

impl Bag {
    pub fn add(&mut self, currency: Currency, amount: i64) {
        let slot = &mut self.sums[currency.index()];
        *slot = slot.saturating_add(amount);
    }

    pub fn get(&self, currency: Currency) -> i64 {
        self.sums[currency.index()]
    }
}

/// Alat konversi ke mata uang tertentu dengan kurs yang sedang dipakai (bisa tidak ada).
#[derive(Debug, Clone, Copy)]
pub struct Converter<'a> {
    pub main: Currency,
    rates: Option<&'a RateTable>,
}

impl<'a> Converter<'a> {
    pub fn new(main: Currency, rates: Option<&'a RateTable>) -> Self {
        Self { main, rates }
    }

    /// Mata uang sama tidak butuh kurs; selain itu tergantung tabel kurs.
    pub fn convert(&self, amount: i64, from: Currency, to: Currency) -> Option<i64> {
        if from == to {
            return Some(amount);
        }
        self.rates?.convert(amount, from, to)
    }

    pub fn to_main(&self, amount: i64, from: Currency) -> Option<i64> {
        self.convert(amount, from, self.main)
    }

    pub fn has_rates(&self) -> bool {
        self.rates.is_some()
    }

    /// Jumlahkan seluruh isi `bag` dalam mata uang `to`. Bagian yang tidak bisa dikonversi
    /// dilewati dan ditandai lewat nilai kedua (`true` = hasil tidak lengkap).
    pub fn total(&self, bag: &Bag, to: Currency) -> (i64, bool) {
        let mut sum = 0i64;
        let mut incomplete = false;
        for from in Currency::ALL {
            let amount = bag.get(from);
            if amount == 0 {
                continue;
            }
            match self.convert(amount, from, to) {
                Some(v) => sum = sum.saturating_add(v),
                None => incomplete = true,
            }
        }
        (sum, incomplete)
    }

    pub fn total_main(&self, bag: &Bag) -> (i64, bool) {
        self.total(bag, self.main)
    }

    /// Bisakah semua mata uang di `used` ditampilkan dalam `target`?
    pub fn can_show_in(&self, used: &[Currency], target: Currency) -> bool {
        used.iter().all(|c| {
            *c == target
                || self
                    .rates
                    .is_some_and(|r| r.convert(1, *c, target).is_some())
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RateStatus {
    /// Belum ada percobaan pada sesi ini.
    Idle,
    Updating,
    /// Percobaan terakhir berhasil.
    Updated,
    /// Percobaan terakhir gagal; kurs tersimpan (bila ada) tetap dipakai.
    Failed(FetchError),
}

/// Kurs yang dipegang aplikasi: tabel tersimpan + status percobaan terakhir.
#[derive(Debug, Clone, PartialEq)]
pub struct RatesState {
    pub table: Option<RateTable>,
    pub status: RateStatus,
    pub last_attempt: Option<DateTime<Utc>>,
}

impl RatesState {
    pub fn new(table: Option<RateTable>) -> Self {
        Self {
            table,
            status: RateStatus::Idle,
            last_attempt: None,
        }
    }

    pub fn converter(&self, main: Currency) -> Converter<'_> {
        Converter::new(main, self.table.as_ref())
    }
}

#[cfg(test)]
pub(crate) mod testing {
    use super::*;

    /// Kurs contoh per 1 USD (sengaja bulat supaya hitungan mudah diperiksa).
    pub fn sample_table() -> RateTable {
        let rates = BTreeMap::from([
            (Currency::Usd, 1.0),
            (Currency::Idr, 16_000.0),
            (Currency::Eur, 0.8),
            (Currency::Gbp, 0.5),
            (Currency::Jpy, 150.0),
            (Currency::Sgd, 1.25),
        ]);
        RateTable::new(
            Currency::Usd,
            rates,
            "2026-12-19".into(),
            "2026-12-20T03:00:00Z".parse().unwrap(),
            "test".into(),
        )
        .unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::testing::sample_table;
    use super::*;

    #[test]
    fn converts_between_currencies_with_the_right_minor_units() {
        let r = sample_table();
        // 10,00 USD -> Rp160.000
        assert_eq!(
            r.convert(1_000, Currency::Usd, Currency::Idr),
            Some(160_000)
        );
        // Rp160.000 -> 10,00 USD (1000 sen)
        assert_eq!(
            r.convert(160_000, Currency::Idr, Currency::Usd),
            Some(1_000)
        );
        // 10,00 USD -> ¥1.500 (JPY tanpa desimal)
        assert_eq!(r.convert(1_000, Currency::Usd, Currency::Jpy), Some(1_500));
        // Kurs silang EUR -> JPY: 8,00 EUR = 10 USD = ¥1.500
        assert_eq!(r.convert(800, Currency::Eur, Currency::Jpy), Some(1_500));
        assert_eq!(r.convert(1_000, Currency::Usd, Currency::Gbp), Some(500));
        assert_eq!(r.convert(1_000, Currency::Usd, Currency::Sgd), Some(1_250));
        assert_eq!(r.convert(5, Currency::Idr, Currency::Idr), Some(5));
    }

    #[test]
    fn rounds_to_the_target_minor_unit() {
        let r = sample_table();
        // Rp1 = 0,0000625 USD -> 0,00625 sen -> 0 sen
        assert_eq!(r.convert(1, Currency::Idr, Currency::Usd), Some(0));
        // Rp80 = 0,5 sen -> dibulatkan menjauhi nol = 1 sen
        assert_eq!(r.convert(80, Currency::Idr, Currency::Usd), Some(1));
        assert_eq!(r.convert(-80, Currency::Idr, Currency::Usd), Some(-1));
        assert_eq!(r.convert(79, Currency::Idr, Currency::Usd), Some(0));
        // 1 sen = 1,5 yen -> ¥2; 0,99 sen tidak ada, jadi uji 3 sen = ¥4,5 -> ¥5
        assert_eq!(r.convert(1, Currency::Usd, Currency::Jpy), Some(2));
        assert_eq!(r.convert(3, Currency::Usd, Currency::Jpy), Some(5));
        assert_eq!(r.convert(-3, Currency::Usd, Currency::Jpy), Some(-5));
        // JPY -> IDR: ¥1 = Rp106,666... -> Rp107
        assert_eq!(r.convert(1, Currency::Jpy, Currency::Idr), Some(107));
        assert_eq!(r.convert(0, Currency::Jpy, Currency::Idr), Some(0));
    }

    #[test]
    fn round_trip_stays_within_one_minor_unit_of_the_coarser_currency() {
        let r = sample_table();
        for amount in [1, 7, 999, 15_000, 123_456, 9_876_543] {
            let usd = r.convert(amount, Currency::Idr, Currency::Usd).unwrap();
            let back = r.convert(usd, Currency::Usd, Currency::Idr).unwrap();
            // 1 sen = Rp160, jadi selisih maksimal setengah sen = Rp80.
            assert!((back - amount).abs() <= 80, "{amount} -> {usd} -> {back}");
        }
    }

    #[test]
    fn huge_amounts_do_not_overflow() {
        let r = sample_table();
        assert!(r.convert(i64::MAX, Currency::Idr, Currency::Usd).is_some());
        assert_eq!(r.convert(i64::MAX, Currency::Usd, Currency::Idr), None);
    }

    #[test]
    fn same_currency_needs_no_rates_but_others_do() {
        let none = Converter::new(Currency::Idr, None);
        assert_eq!(none.to_main(1_500_000, Currency::Idr), Some(1_500_000));
        assert_eq!(none.to_main(1_000, Currency::Usd), None);
        assert!(!none.has_rates());
        let table = sample_table();
        let with = Converter::new(Currency::Idr, Some(&table));
        assert_eq!(with.to_main(1_000, Currency::Usd), Some(160_000));
    }

    #[test]
    fn bag_sums_exactly_then_converts_once() {
        let table = sample_table();
        let conv = Converter::new(Currency::Usd, Some(&table));
        let mut bag = Bag::default();
        // 100 transaksi Rp80: dikonversi satu per satu menjadi 100 sen (salah);
        // dijumlahkan dulu Rp8.000 = 0,50 USD = 50 sen (benar).
        for _ in 0..100 {
            bag.add(Currency::Idr, 80);
        }
        bag.add(Currency::Usd, 250);
        assert_eq!(bag.get(Currency::Idr), 8_000);
        assert_eq!(conv.total_main(&bag), (300, false));
    }

    #[test]
    fn bag_reports_incomplete_when_rates_are_missing() {
        let conv = Converter::new(Currency::Idr, None);
        let mut bag = Bag::default();
        bag.add(Currency::Idr, 5_000);
        bag.add(Currency::Usd, 1_000);
        assert_eq!(conv.total_main(&bag), (5_000, true));
        assert_eq!(conv.total(&Bag::default(), Currency::Usd), (0, false));
    }

    #[test]
    fn can_show_in_depends_on_rates_only_for_foreign_currencies() {
        let none = Converter::new(Currency::Idr, None);
        assert!(none.can_show_in(&[], Currency::Usd));
        assert!(none.can_show_in(&[Currency::Usd], Currency::Usd));
        assert!(!none.can_show_in(&[Currency::Idr], Currency::Usd));
        let table = sample_table();
        let with = Converter::new(Currency::Idr, Some(&table));
        assert!(with.can_show_in(&[Currency::Idr, Currency::Jpy], Currency::Eur));
    }

    #[test]
    fn rejects_incomplete_or_absurd_tables() {
        let good = sample_table();
        let mut missing = good.clone();
        missing.rates.remove(&Currency::Jpy);
        assert!(missing.validate().is_err());
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY, 1e12] {
            let mut t = good.clone();
            t.rates.insert(Currency::Eur, bad);
            assert!(t.validate().is_err(), "{bad}");
        }
        let mut base = good.clone();
        base.rates.insert(Currency::Usd, 2.0);
        assert!(base.validate().is_err());
        assert!(good.validate().is_ok());
    }

    #[test]
    fn table_survives_a_json_round_trip() {
        let table = sample_table();
        let json = serde_json::to_string(&table).unwrap();
        assert!(json.contains("\"IDR\":16000.0"));
        let back: RateTable = serde_json::from_str(&json).unwrap();
        assert_eq!(back, table);
        assert!(
            (table.rate_between(Currency::Usd, Currency::Idr).unwrap() - 16_000.0).abs() < 1e-9
        );
    }
}
