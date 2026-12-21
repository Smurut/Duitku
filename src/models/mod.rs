pub mod budget;
pub mod category;
pub mod savings;
pub mod transaction;

use serde::{Deserialize, Serialize};

use crate::currency::Currency;
use crate::i18n::Language;

pub use budget::Budget;
pub use category::Category;
pub use savings::SavingsGoal;
pub use transaction::{PaymentMethod, Transaction, TxKind};

/// Versi format file data. Naikkan bila struktur berubah.
/// 2: menambah mata uang (transaksi, anggaran, target) dan pengaturan mata uang utama.
/// File versi 1 tetap bisa dibaca; semua nominalnya dianggap IDR.
pub const SCHEMA_VERSION: u32 = 2;

/// Batas nominal agar penjumlahan tidak pernah meluap (999 triliun).
pub const MAX_AMOUNT: i64 = 999_999_999_999_999;

/// Seluruh isi file data DuitKu. Uang disimpan sebagai bilangan bulat (i64) dalam satuan
/// terkecil mata uangnya; tanpa field mata uang berarti rupiah.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppData {
    pub schema_version: u32,
    pub settings: Settings,
    pub categories: Vec<Category>,
    pub transactions: Vec<Transaction>,
    pub budgets: Vec<Budget>,
    pub goals: Vec<SavingsGoal>,
}

impl Default for AppData {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            settings: Settings::default(),
            categories: category::default_categories(),
            transactions: Vec::new(),
            budgets: Vec::new(),
            goals: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemeChoice {
    #[default]
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CurrencyStyle {
    /// Rp1.500.000
    #[default]
    Compact,
    /// Rp 1.500.000
    Spaced,
    /// IDR 1.500.000
    Code,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: ThemeChoice,
    /// Bahasa antarmuka. File lama tanpa field ini dibaca sebagai Indonesia.
    pub language: Language,
    /// Mata uang utama: semua total, saldo, dan grafik ditampilkan dalam mata uang ini.
    pub main_currency: Currency,
    /// Ambil kurs otomatis dari internet. Bila mati, aplikasi tetap 100% offline.
    pub auto_update_rates: bool,
    pub currency_style: CurrencyStyle,
    /// Tampilkan ",00" di belakang nominal mata uang tanpa desimal (IDR).
    pub show_decimals: bool,
    /// Skala antarmuka (zoom), 0.8 - 1.5.
    pub ui_scale: f32,
    pub animations: bool,
    pub compact_rows: bool,
    /// Persentase mulai dianggap "mendekati batas".
    pub budget_warning_percent: u32,
    /// Pemisah CSV ';' (Excel Indonesia) bila true, ',' bila false.
    pub csv_semicolon: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeChoice::Dark,
            language: Language::Id,
            main_currency: Currency::Idr,
            auto_update_rates: true,
            currency_style: CurrencyStyle::Compact,
            show_decimals: false,
            ui_scale: 1.0,
            animations: true,
            compact_rows: false,
            budget_warning_percent: 75,
            csv_semicolon: true,
        }
    }
}
