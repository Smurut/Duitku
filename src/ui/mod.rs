//! Lapisan tampilan. Halaman hanya membaca data dan mengembalikan `Action`;
//! perubahan data dijalankan oleh `app.rs` lewat `services`.

pub mod budgets;
pub mod categories;
pub mod charts;
pub mod dashboard;
pub mod dialogs;
pub mod icons;
pub mod reports;
pub mod savings;
pub mod settings;
pub mod theme;
pub mod transactions;
pub mod widgets;

#[cfg(test)]
mod tests;

use std::path::Path;

use chrono::NaiveDate;

use crate::currency::fetch::{FailKind, FetchError};
use crate::currency::{Converter, Currency, RatesState};
use crate::i18n::{t, tf, Key};

use crate::models::{AppData, Settings, TxKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Dashboard,
    Transactions,
    Categories,
    Budgets,
    Savings,
    Reports,
    Settings,
}

impl Page {
    pub const ALL: [Page; 7] = [
        Self::Dashboard,
        Self::Transactions,
        Self::Categories,
        Self::Budgets,
        Self::Savings,
        Self::Reports,
        Self::Settings,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Dashboard => t(Key::NavDashboard),
            Self::Transactions => t(Key::NavTransactions),
            Self::Categories => t(Key::NavCategories),
            Self::Budgets => t(Key::NavBudgets),
            Self::Savings => t(Key::NavSavings),
            Self::Reports => t(Key::NavReports),
            Self::Settings => t(Key::NavSettings),
        }
    }

    pub fn icon(self) -> &'static str {
        use egui_phosphor::regular as ph;
        match self {
            Self::Dashboard => ph::SQUARES_FOUR,
            Self::Transactions => ph::ARROWS_LEFT_RIGHT,
            Self::Categories => ph::TAG,
            Self::Budgets => ph::CHART_PIE_SLICE,
            Self::Savings => ph::PIGGY_BANK,
            Self::Reports => ph::CHART_BAR,
            Self::Settings => ph::GEAR,
        }
    }
}

/// Permintaan dari sebuah halaman kepada aplikasi.
#[derive(Debug, Clone)]
pub enum Action {
    Goto(Page),
    NewTransaction(TxKind),
    EditTransaction(String),
    ViewTransaction(String),
    DeleteTransaction(String),
    NewCategory(TxKind),
    EditCategory(String),
    DeleteCategory(String),
    /// `category_id` = None berarti anggaran baru.
    EditBudget {
        month: NaiveDate,
        category_id: Option<String>,
    },
    DeleteBudget {
        month: NaiveDate,
        category_id: String,
    },
    CopyBudgets(NaiveDate),
    NewGoal,
    EditGoal(String),
    ContributeGoal(String),
    DeleteGoal(String),
    ExportCsv {
        ids: Vec<String>,
        file_name: String,
    },
    Backup,
    Restore,
    OpenDataFolder,
    ChangeSettings(Settings),
    /// Ambil kurs terbaru sekarang (walau pembaruan otomatis dimatikan).
    RefreshRates,
    Reset,
}

/// Konteks baca-saja untuk menggambar halaman.
pub struct PageContext<'a> {
    pub data: &'a AppData,
    pub today: NaiveDate,
    pub data_path: &'a Path,
    pub rates: &'a RatesState,
    pub actions: Vec<Action>,
}

/// Teks kegagalan pembaruan kurs untuk pengguna (detail teknis tidak ditampilkan).
pub fn rate_failure_text(error: &FetchError) -> &'static str {
    match error.kind {
        FailKind::Network => t(Key::RatesFailedNetwork),
        FailKind::BadResponse => t(Key::RatesFailedBad),
    }
}

impl PageContext<'_> {
    /// Konverter ke mata uang utama dengan kurs yang sedang dipakai.
    pub fn conv(&self) -> Converter<'_> {
        self.rates.converter(self.data.settings.main_currency)
    }

    /// Nominal dalam mata uang utama.
    pub fn money(&self, amount: i64) -> String {
        crate::utils::formatting::money(amount, &self.data.settings)
    }

    /// Nominal dalam mata uang tertentu (transaksi, anggaran, target tabungan).
    pub fn money_in(&self, amount: i64, currency: Currency) -> String {
        crate::utils::formatting::money_in(amount, currency, &self.data.settings)
    }

    /// Nominal asli, ditambah perkiraan dalam mata uang utama bila berbeda dan kurs ada.
    pub fn money_with_hint(&self, amount: i64, currency: Currency) -> (String, Option<String>) {
        let main = self.data.settings.main_currency;
        let hint = (currency != main)
            .then(|| self.conv().to_main(amount, currency))
            .flatten()
            .map(|v| tf(Key::TxConvertedHint, &[("amount", &self.money(v))]));
        (self.money_in(amount, currency), hint)
    }

    pub fn emit(&mut self, action: Action) {
        self.actions.push(action);
    }
}
