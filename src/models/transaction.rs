use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use crate::currency::Currency;

use crate::i18n::{t, Key};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TxKind {
    Income,
    Expense,
}

impl TxKind {
    pub fn label(self) -> &'static str {
        match self {
            TxKind::Income => t(Key::Income),
            TxKind::Expense => t(Key::Expense),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PaymentMethod {
    #[default]
    Cash,
    BankTransfer,
    DebitCard,
    CreditCard,
    EWallet,
    Qris,
    Other,
}

impl PaymentMethod {
    pub const ALL: [PaymentMethod; 7] = [
        Self::Cash,
        Self::BankTransfer,
        Self::DebitCard,
        Self::CreditCard,
        Self::EWallet,
        Self::Qris,
        Self::Other,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Cash => t(Key::PayCash),
            Self::BankTransfer => t(Key::PayBank),
            Self::DebitCard => t(Key::PayDebit),
            Self::CreditCard => t(Key::PayCredit),
            Self::EWallet => t(Key::PayEWallet),
            Self::Qris => t(Key::PayQris),
            Self::Other => t(Key::Other),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Transaction {
    pub id: String,
    pub name: String,
    /// Satuan terkecil `currency` (IDR: rupiah, USD: sen). Tidak pernah diubah oleh konversi.
    pub amount: i64,
    /// File lama tanpa field ini dibaca sebagai IDR.
    #[serde(default)]
    pub currency: Currency,
    pub kind: TxKind,
    pub category_id: String,
    pub date: NaiveDate,
    pub method: PaymentMethod,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub note: String,
}
