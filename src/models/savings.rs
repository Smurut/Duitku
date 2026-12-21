use serde::{Deserialize, Serialize};

use crate::currency::Currency;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavingsGoal {
    pub id: String,
    pub name: String,
    pub target: i64,
    pub saved: i64,
    /// Target dan terkumpul dalam satuan terkecil `currency`, dikunci saat target dibuat.
    /// File lama dibaca sebagai IDR.
    #[serde(default)]
    pub currency: Currency,
    pub icon: String,
    pub color: [u8; 3],
}

impl SavingsGoal {
    /// Rasio tercapai; bisa lebih dari 1.0 bila melampaui target.
    pub fn progress(&self) -> f32 {
        if self.target <= 0 {
            0.0
        } else {
            (self.saved as f64 / self.target as f64) as f32
        }
    }

    pub fn remaining(&self) -> i64 {
        (self.target - self.saved).max(0)
    }
}
