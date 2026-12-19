use serde::{Deserialize, Serialize};

use super::TxKind;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Category {
    pub id: String,
    pub name: String,
    pub kind: TxKind,
    /// Kunci ikon (lihat `ui::icons`).
    pub icon: String,
    pub color: [u8; 3],
}

pub fn default_categories() -> Vec<Category> {
    use TxKind::{Expense, Income};
    let make = |id: &str, name: &str, kind, icon: &str, color| Category {
        id: id.to_owned(),
        name: name.to_owned(),
        kind,
        icon: icon.to_owned(),
        color,
    };
    vec![
        make("inc-gaji", "Gaji", Income, "briefcase", [52, 199, 123]),
        make("inc-uang-saku", "Uang saku", Income, "wallet", [45, 190, 190]),
        make("inc-hadiah", "Hadiah", Income, "gift", [236, 112, 172]),
        make("inc-bonus", "Bonus", Income, "star", [240, 180, 41]),
        make("inc-lainnya", "Lainnya", Income, "dots", [140, 150, 170]),
        make("exp-makanan", "Makanan", Expense, "food", [245, 140, 66]),
        make("exp-transportasi", "Transportasi", Expense, "car", [74, 144, 245]),
        make("exp-pendidikan", "Pendidikan", Expense, "education", [142, 108, 240]),
        make("exp-hiburan", "Hiburan", Expense, "game", [222, 92, 214]),
        make("exp-belanja", "Belanja", Expense, "shopping", [236, 90, 120]),
        make("exp-kesehatan", "Kesehatan", Expense, "health", [46, 190, 140]),
        make("exp-tagihan", "Tagihan", Expense, "bill", [232, 184, 48]),
        make("exp-lainnya", "Lainnya", Expense, "dots", [140, 150, 170]),
    ]
}
