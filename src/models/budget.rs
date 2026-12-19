use serde::{Deserialize, Serialize};

/// Batas pengeluaran satu kategori pada satu bulan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Budget {
    /// Format "YYYY-MM".
    pub month: String,
    pub category_id: String,
    pub limit: i64,
}
