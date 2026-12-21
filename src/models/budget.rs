use serde::{Deserialize, Serialize};

use crate::currency::Currency;

/// Batas pengeluaran satu kategori pada satu bulan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Budget {
    /// Format "YYYY-MM".
    pub month: String,
    pub category_id: String,
    /// Dalam satuan terkecil `currency`.
    pub limit: i64,
    /// Dikunci saat anggaran dibuat. File lama dibaca sebagai IDR.
    #[serde(default)]
    pub currency: Currency,
}
