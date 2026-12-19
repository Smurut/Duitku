use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TxKind {
    Income,
    Expense,
}

impl TxKind {
    pub fn label(self) -> &'static str {
        match self {
            TxKind::Income => "Pemasukan",
            TxKind::Expense => "Pengeluaran",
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
            Self::Cash => "Tunai",
            Self::BankTransfer => "Transfer Bank",
            Self::DebitCard => "Kartu Debit",
            Self::CreditCard => "Kartu Kredit",
            Self::EWallet => "E-Wallet",
            Self::Qris => "QRIS",
            Self::Other => "Lainnya",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Transaction {
    pub id: String,
    pub name: String,
    pub amount: i64,
    pub kind: TxKind,
    pub category_id: String,
    pub date: NaiveDate,
    pub method: PaymentMethod,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub note: String,
}
