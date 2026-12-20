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

use crate::i18n::{t, Key};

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
    Reset,
}

/// Konteks baca-saja untuk menggambar halaman.
pub struct PageContext<'a> {
    pub data: &'a AppData,
    pub today: NaiveDate,
    pub data_path: &'a Path,
    pub actions: Vec<Action>,
}

impl PageContext<'_> {
    pub fn money(&self, amount: i64) -> String {
        crate::utils::formatting::money(amount, &self.data.settings)
    }

    pub fn emit(&mut self, action: Action) {
        self.actions.push(action);
    }
}
