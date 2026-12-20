use std::borrow::Cow;

use serde::{Deserialize, Serialize};

use super::TxKind;
use crate::i18n::{t, Key, Language};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Category {
    pub id: String,
    pub name: String,
    pub kind: TxKind,
    /// Kunci ikon (lihat `ui::icons`).
    pub icon: String,
    pub color: [u8; 3],
}

/// Kategori bawaan: (id, key terjemahan). Nama yang disimpan di file selalu teks
/// Indonesia dari key ini; yang tampil di layar mengikuti bahasa aktif.
const BUILTIN: [(&str, TxKind, &str, [u8; 3], Key); 13] = [
    (
        "inc-gaji",
        TxKind::Income,
        "briefcase",
        [52, 199, 123],
        Key::CatIncSalary,
    ),
    (
        "inc-uang-saku",
        TxKind::Income,
        "wallet",
        [45, 190, 190],
        Key::CatIncAllowance,
    ),
    (
        "inc-hadiah",
        TxKind::Income,
        "gift",
        [236, 112, 172],
        Key::CatIncGift,
    ),
    (
        "inc-bonus",
        TxKind::Income,
        "star",
        [240, 180, 41],
        Key::CatIncBonus,
    ),
    (
        "inc-lainnya",
        TxKind::Income,
        "dots",
        [140, 150, 170],
        Key::Other,
    ),
    (
        "exp-makanan",
        TxKind::Expense,
        "food",
        [245, 140, 66],
        Key::CatExpFood,
    ),
    (
        "exp-transportasi",
        TxKind::Expense,
        "car",
        [74, 144, 245],
        Key::CatExpTransport,
    ),
    (
        "exp-pendidikan",
        TxKind::Expense,
        "education",
        [142, 108, 240],
        Key::CatExpEducation,
    ),
    (
        "exp-hiburan",
        TxKind::Expense,
        "game",
        [222, 92, 214],
        Key::CatExpEntertainment,
    ),
    (
        "exp-belanja",
        TxKind::Expense,
        "shopping",
        [236, 90, 120],
        Key::CatExpShopping,
    ),
    (
        "exp-kesehatan",
        TxKind::Expense,
        "health",
        [46, 190, 140],
        Key::CatExpHealth,
    ),
    (
        "exp-tagihan",
        TxKind::Expense,
        "bill",
        [232, 184, 48],
        Key::CatExpBills,
    ),
    (
        "exp-lainnya",
        TxKind::Expense,
        "dots",
        [140, 150, 170],
        Key::Other,
    ),
];

pub fn default_categories() -> Vec<Category> {
    BUILTIN
        .iter()
        .map(|&(id, kind, icon, color, key)| Category {
            id: id.to_owned(),
            name: key.text(Language::Id).to_owned(),
            kind,
            icon: icon.to_owned(),
            color,
        })
        .collect()
}

fn builtin_key(id: &str) -> Option<Key> {
    BUILTIN.iter().find(|b| b.0 == id).map(|b| b.4)
}

impl Category {
    /// Key terjemahan bila ini kategori bawaan yang namanya belum diubah pengguna.
    fn untouched_builtin(&self) -> Option<Key> {
        builtin_key(&self.id).filter(|key| self.name == key.text(Language::Id))
    }

    /// Nama untuk ditampilkan: kategori bawaan mengikuti bahasa aktif,
    /// kategori buatan (atau yang sudah diganti namanya) tampil apa adanya.
    pub fn display_name(&self) -> Cow<'_, str> {
        match self.untouched_builtin() {
            Some(key) => Cow::Borrowed(t(key)),
            None => Cow::Borrowed(&self.name),
        }
    }

    /// Apakah `candidate` sama dengan nama kategori ini, termasuk terjemahannya
    /// di semua bahasa untuk kategori bawaan.
    pub fn has_name(&self, candidate: &str) -> bool {
        let candidate = candidate.trim().to_lowercase();
        if self.name.to_lowercase() == candidate {
            return true;
        }
        self.untouched_builtin().is_some_and(|key| {
            Language::ALL
                .iter()
                .any(|lang| key.text(*lang).to_lowercase() == candidate)
        })
    }

    /// Nama yang akan disimpan: bila pengguna tidak mengubah nama kategori bawaan
    /// (hanya memakai terjemahannya), simpan kembali nama Indonesia aslinya.
    pub fn canonical_name(id: &str, name: &str) -> String {
        let name = name.trim();
        if let Some(key) = builtin_key(id) {
            let matches_builtin = Language::ALL
                .iter()
                .any(|lang| key.text(*lang).to_lowercase() == name.to_lowercase());
            if matches_builtin {
                return key.text(Language::Id).to_owned();
            }
        }
        name.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::set_language;

    #[test]
    fn defaults_are_stored_in_indonesian() {
        let names: Vec<_> = default_categories().into_iter().map(|c| c.name).collect();
        assert_eq!(names[0], "Gaji");
        assert_eq!(names[5], "Makanan");
        assert_eq!(names.len(), 13);
    }

    #[test]
    fn builtin_names_follow_language_but_stored_name_does_not() {
        let food = default_categories()
            .into_iter()
            .find(|c| c.id == "exp-makanan")
            .unwrap();
        assert_eq!(food.display_name(), "Makanan");
        set_language(Language::En);
        assert_eq!(food.display_name(), "Food");
        assert_eq!(food.name, "Makanan");
        set_language(Language::Id);
    }

    #[test]
    fn renamed_and_custom_categories_are_shown_as_typed() {
        let mut food = default_categories()
            .into_iter()
            .find(|c| c.id == "exp-makanan")
            .unwrap();
        food.name = "Jajan".into();
        let custom = Category {
            id: "x".into(),
            name: "Food".into(),
            ..food.clone()
        };
        set_language(Language::En);
        assert_eq!(food.display_name(), "Jajan");
        assert_eq!(custom.display_name(), "Food");
        set_language(Language::Id);
    }

    #[test]
    fn name_matching_covers_all_languages_for_builtins() {
        let food = default_categories()
            .into_iter()
            .find(|c| c.id == "exp-makanan")
            .unwrap();
        assert!(food.has_name("makanan"));
        assert!(food.has_name(" FOOD "));
        assert!(!food.has_name("Drinks"));
    }

    #[test]
    fn canonical_name_restores_indonesian_for_untouched_builtin() {
        assert_eq!(Category::canonical_name("exp-makanan", "Food"), "Makanan");
        assert_eq!(
            Category::canonical_name("exp-makanan", "  makanan "),
            "Makanan"
        );
        assert_eq!(Category::canonical_name("exp-makanan", "Jajan"), "Jajan");
        assert_eq!(Category::canonical_name("custom", "Food"), "Food");
    }
}
