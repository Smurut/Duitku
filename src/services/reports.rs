//! Seluruh angka di dashboard, anggaran, dan laporan dihitung di sini.

use std::collections::HashMap;

use chrono::{Datelike, Days, Months, NaiveDate};

use crate::currency::{Bag, Converter, Currency};
use crate::i18n::{t, tf, Key};
use crate::models::{AppData, Transaction, TxKind};
use crate::services::ledger::month_key;
use crate::utils::formatting::{date_long, date_short, month_abbrev, month_name};

/// Total dalam mata uang utama (sudah dikonversi dengan kurs terkini).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Totals {
    pub income: i64,
    pub expense: i64,
    pub count: usize,
    /// `true` bila ada transaksi yang belum bisa dikonversi (kurs belum tersedia).
    pub incomplete: bool,
}

impl Totals {
    pub fn net(&self) -> i64 {
        self.income.saturating_sub(self.expense)
    }
}

/// Rentang tanggal inklusif.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    pub start: NaiveDate,
    pub end: NaiveDate,
}

impl Range {
    pub fn contains(&self, date: NaiveDate) -> bool {
        date >= self.start && date <= self.end
    }
}

/// Jumlahkan per mata uang asli lebih dulu (tepat), lalu konversi satu kali per mata uang.
pub fn totals(txs: &[Transaction], range: Range, conv: &Converter) -> Totals {
    let (mut income, mut expense) = (Bag::default(), Bag::default());
    let mut count = 0;
    for tx in txs.iter().filter(|x| range.contains(x.date)) {
        match tx.kind {
            TxKind::Income => income.add(tx.currency, tx.amount),
            TxKind::Expense => expense.add(tx.currency, tx.amount),
        }
        count += 1;
    }
    let (income, a) = conv.total_main(&income);
    let (expense, b) = conv.total_main(&expense);
    Totals {
        income,
        expense,
        count,
        incomplete: a || b,
    }
}

/// Saldo (mata uang utama) sampai dengan hari ini; transaksi bertanggal mendatang belum dihitung.
pub fn balance(txs: &[Transaction], today: NaiveDate, conv: &Converter) -> i64 {
    totals(
        txs,
        Range {
            start: NaiveDate::MIN,
            end: today,
        },
        conv,
    )
    .net()
}

/// Jumlah transaksi dalam mata uang lain yang belum bisa dikonversi ke mata uang utama.
pub fn unconverted_count(txs: &[Transaction], conv: &Converter) -> usize {
    txs.iter()
        .filter(|x| x.currency != conv.main && conv.to_main(x.amount, x.currency).is_none())
        .count()
}

pub fn future_count(txs: &[Transaction], today: NaiveDate) -> usize {
    txs.iter().filter(|t| t.date > today).count()
}

pub fn month_range(date: NaiveDate) -> Range {
    let start = date.with_day(1).unwrap_or(date);
    let end = start
        .checked_add_months(Months::new(1))
        .and_then(|d| d.pred_opt())
        .unwrap_or(date);
    Range { start, end }
}

/// Jumlah per kategori untuk satu jenis, per mata uang asli.
fn category_bags(txs: &[Transaction], range: Range, kind: TxKind) -> HashMap<&str, Bag> {
    let mut map: HashMap<&str, Bag> = HashMap::new();
    for tx in txs
        .iter()
        .filter(|x| x.kind == kind && range.contains(x.date))
    {
        map.entry(&tx.category_id)
            .or_default()
            .add(tx.currency, tx.amount);
    }
    map
}

/// Nominal per kategori (mata uang utama) untuk satu jenis, urut dari yang terbesar.
pub fn by_category(
    txs: &[Transaction],
    range: Range,
    kind: TxKind,
    conv: &Converter,
) -> Vec<(String, i64)> {
    let mut list: Vec<(String, i64)> = category_bags(txs, range, kind)
        .into_iter()
        .map(|(k, bag)| (k.to_owned(), conv.total_main(&bag).0))
        .collect();
    list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    list
}

// ---------- Anggaran ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudgetLevel {
    Normal,
    Warning,
    Over,
}

pub fn budget_level(spent: i64, limit: i64, warning_percent: u32) -> BudgetLevel {
    if spent > limit {
        BudgetLevel::Over
    } else if (spent as i128) * 100 >= (limit as i128) * warning_percent as i128 {
        BudgetLevel::Warning
    } else {
        BudgetLevel::Normal
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BudgetStatus {
    pub category_id: String,
    /// `limit` dan `spent` dalam satuan terkecil `currency` (mata uang anggaran).
    pub currency: Currency,
    pub limit: i64,
    pub spent: i64,
    pub level: BudgetLevel,
    /// Ada pengeluaran yang belum bisa dikonversi ke mata uang anggaran.
    pub incomplete: bool,
}

impl BudgetStatus {
    pub fn remaining(&self) -> i64 {
        self.limit - self.spent
    }

    pub fn ratio(&self) -> f32 {
        (self.spent as f64 / self.limit.max(1) as f64) as f32
    }
}

/// Status anggaran satu bulan, yang paling terpakai di atas. Pengeluaran dihitung dalam
/// mata uang masing-masing anggaran, jadi persentasenya tidak bergantung mata uang utama.
pub fn budget_statuses(data: &AppData, month: NaiveDate, conv: &Converter) -> Vec<BudgetStatus> {
    let key = month_key(month);
    let bags = category_bags(&data.transactions, month_range(month), TxKind::Expense);
    let mut list: Vec<BudgetStatus> = data
        .budgets
        .iter()
        .filter(|b| b.month == key)
        .map(|b| {
            let bag = bags
                .get(b.category_id.as_str())
                .copied()
                .unwrap_or_default();
            let (spent, incomplete) = conv.total(&bag, b.currency);
            BudgetStatus {
                category_id: b.category_id.clone(),
                currency: b.currency,
                limit: b.limit,
                spent,
                level: budget_level(spent, b.limit, data.settings.budget_warning_percent),
                incomplete,
            }
        })
        .collect();
    list.sort_by(|a, b| b.ratio().total_cmp(&a.ratio()));
    list
}

// ---------- Laporan periodik ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Period {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

impl Period {
    pub const ALL: [Period; 4] = [Self::Daily, Self::Weekly, Self::Monthly, Self::Yearly];

    pub fn label(self) -> &'static str {
        match self {
            Self::Daily => t(Key::PeriodDaily),
            Self::Weekly => t(Key::PeriodWeekly),
            Self::Monthly => t(Key::PeriodMonthly),
            Self::Yearly => t(Key::PeriodYearly),
        }
    }

    /// Rentang yang memuat `anchor`. Minggu dimulai hari Senin.
    pub fn range(self, anchor: NaiveDate) -> Range {
        match self {
            Self::Daily => Range {
                start: anchor,
                end: anchor,
            },
            Self::Weekly => {
                let start = anchor - Days::new(anchor.weekday().num_days_from_monday() as u64);
                Range {
                    start,
                    end: start + Days::new(6),
                }
            }
            Self::Monthly => month_range(anchor),
            Self::Yearly => Range {
                start: NaiveDate::from_ymd_opt(anchor.year(), 1, 1).unwrap_or(anchor),
                end: NaiveDate::from_ymd_opt(anchor.year(), 12, 31).unwrap_or(anchor),
            },
        }
    }

    /// Geser satu periode maju (`1`) atau mundur (`-1`).
    pub fn shift(self, anchor: NaiveDate, direction: i32) -> NaiveDate {
        let forward = direction > 0;
        let moved = match self {
            Self::Daily | Self::Weekly => {
                let days = Days::new(if self == Self::Daily { 1 } else { 7 });
                if forward {
                    anchor.checked_add_days(days)
                } else {
                    anchor.checked_sub_days(days)
                }
            }
            Self::Monthly | Self::Yearly => {
                let months = Months::new(if self == Self::Monthly { 1 } else { 12 });
                if forward {
                    anchor.checked_add_months(months)
                } else {
                    anchor.checked_sub_months(months)
                }
            }
        };
        moved
            .filter(|d| (1970..=2200).contains(&d.year()))
            .unwrap_or(anchor)
    }

    pub fn title(self, anchor: NaiveDate) -> String {
        let r = self.range(anchor);
        match self {
            Self::Daily => date_long(anchor),
            Self::Weekly => format!("{} - {}", date_short(r.start), date_short(r.end)),
            Self::Monthly => format!("{} {}", month_name(anchor.month()), anchor.year()),
            Self::Yearly => tf(Key::PeriodYearTitle, &[("year", &anchor.year())]),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrendPoint {
    pub label: String,
    pub totals: Totals,
}

/// Jumlahkan transaksi ke dalam deretan rentang berurutan.
fn bucketed(
    txs: &[Transaction],
    buckets: Vec<(String, Range)>,
    conv: &Converter,
) -> Vec<TrendPoint> {
    buckets
        .into_iter()
        .map(|(label, range)| TrendPoint {
            label,
            totals: totals(txs, range, conv),
        })
        .collect()
}

/// `count` bulan terakhir sampai bulan `today`.
pub fn monthly_trend(
    txs: &[Transaction],
    today: NaiveDate,
    count: u32,
    conv: &Converter,
) -> Vec<TrendPoint> {
    let first = today.with_day(1).unwrap_or(today);
    let buckets = (0..count)
        .rev()
        .filter_map(|back| first.checked_sub_months(Months::new(back)))
        .map(|m| (month_abbrev(m.month()), month_range(m)))
        .collect();
    bucketed(txs, buckets, conv)
}

/// Titik grafik tren untuk halaman laporan.
/// Harian: 14 hari terakhir. Mingguan: per hari. Bulanan: per tanggal. Tahunan: per bulan.
pub fn trend(
    txs: &[Transaction],
    period: Period,
    anchor: NaiveDate,
    conv: &Converter,
) -> Vec<TrendPoint> {
    let range = period.range(anchor);
    let day = |d: NaiveDate, label: String| (label, Range { start: d, end: d });
    let buckets: Vec<(String, Range)> = match period {
        Period::Daily => (0..14u64)
            .rev()
            .filter_map(|back| anchor.checked_sub_days(Days::new(back)))
            .map(|d| day(d, format!("{}/{}", d.day(), d.month())))
            .collect(),
        Period::Weekly | Period::Monthly => range
            .start
            .iter_days()
            .take_while(|d| *d <= range.end)
            .map(|d| day(d, format!("{}/{}", d.day(), d.month())))
            .collect(),
        Period::Yearly => (1..=12)
            .filter_map(|m| NaiveDate::from_ymd_opt(anchor.year(), m, 1))
            .map(|d| (month_abbrev(d.month()), month_range(d)))
            .collect(),
    };
    bucketed(txs, buckets, conv)
}

// ---------- Pencarian, filter, urutan ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortOrder {
    #[default]
    Newest,
    Oldest,
    Largest,
    Smallest,
}

impl SortOrder {
    pub const ALL: [SortOrder; 4] = [Self::Newest, Self::Oldest, Self::Largest, Self::Smallest];

    pub fn label(self) -> &'static str {
        match self {
            Self::Newest => t(Key::SortNewest),
            Self::Oldest => t(Key::SortOldest),
            Self::Largest => t(Key::SortLargest),
            Self::Smallest => t(Key::SortSmallest),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Filter {
    pub search: String,
    pub kind: Option<TxKind>,
    pub category_id: Option<String>,
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
    pub sort: SortOrder,
}

/// Urutan terbesar/terkecil memakai nilai dalam mata uang utama; transaksi yang belum bisa
/// dikonversi dianggap paling kecil.
pub fn query<'a>(txs: &'a [Transaction], f: &Filter, conv: &Converter) -> Vec<&'a Transaction> {
    let value = |x: &Transaction| conv.to_main(x.amount, x.currency);
    let needle = f.search.trim().to_lowercase();
    // Transaksi yang dibuat belakangan tampil lebih dulu bila tanggalnya sama.
    let mut list: Vec<&Transaction> = txs
        .iter()
        .rev()
        .filter(|t| needle.is_empty() || t.name.to_lowercase().contains(&needle))
        .filter(|t| f.kind.is_none_or(|k| t.kind == k))
        .filter(|t| f.category_id.as_ref().is_none_or(|c| &t.category_id == c))
        .filter(|t| f.from.is_none_or(|d| t.date >= d))
        .filter(|t| f.to.is_none_or(|d| t.date <= d))
        .collect();
    match f.sort {
        SortOrder::Newest => list.sort_by(|a, b| b.date.cmp(&a.date)),
        SortOrder::Oldest => {
            list.reverse();
            list.sort_by(|a, b| a.date.cmp(&b.date));
        }
        SortOrder::Largest => list.sort_by(|a, b| value(b).cmp(&value(a))),
        SortOrder::Smallest => list.sort_by(|a, b| value(a).cmp(&value(b))),
    }
    list
}
