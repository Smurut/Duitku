//! Sistem multi-bahasa (i18n) terpusat.
//!
//! - [`Language`]: pilihan bahasa yang type-safe, disimpan di `Settings`.
//! - [`Key`]: seluruh teks UI (lihat `messages.rs`, satu-satunya tempat terjemahan).
//! - [`t`] dan [`tf`]: ambil teks dalam bahasa aktif.
//!
//! Bahasa aktif disimpan per thread (`thread_local`). Aplikasi mengaturnya sekali setiap
//! frame dari `Settings.language` di thread UI, sehingga pergantian bahasa langsung
//! berlaku pada seluruh tampilan tanpa restart, dan tes yang berjalan paralel tidak
//! saling mengganggu.

mod messages;

use std::cell::Cell;
use std::fmt::Display;

use serde::{Deserialize, Serialize};

pub use messages::Key;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Language {
    #[serde(rename = "en")]
    En,
    /// Default. Nilai yang tidak dikenal (mis. dari versi aplikasi lebih baru) juga
    /// dibaca sebagai Indonesia, bukan dianggap file rusak.
    #[default]
    #[serde(rename = "id", other)]
    Id,
}

impl Language {
    /// Urutan tampil di pilihan bahasa.
    pub const ALL: [Language; 2] = [Language::Id, Language::En];

    pub fn code(self) -> &'static str {
        match self {
            Language::Id => "id",
            Language::En => "en",
        }
    }

    /// Nama bahasa dalam bahasanya sendiri (tidak diterjemahkan).
    pub fn native_name(self) -> &'static str {
        match self {
            Language::Id => "Bahasa Indonesia",
            Language::En => "English",
        }
    }

    pub fn tr(self, key: Key) -> &'static str {
        key.text(self)
    }
}

/// Pilih teks sesuai bahasa; teks kosong dianggap belum diterjemahkan, pakai Indonesia.
fn pick(id: &'static str, translated: &'static str, language: Language) -> &'static str {
    match language {
        Language::Id => id,
        Language::En if translated.is_empty() => id,
        Language::En => translated,
    }
}

impl Key {
    pub fn text(self, language: Language) -> &'static str {
        match language {
            Language::Id => self.id_text(),
            Language::En => pick(self.id_text(), self.en_text(), language),
        }
    }
}

thread_local! {
    static CURRENT: Cell<Language> = const { Cell::new(Language::Id) };
}

pub fn set_language(language: Language) {
    CURRENT.with(|c| c.set(language));
}

pub fn language() -> Language {
    CURRENT.with(Cell::get)
}

/// Teks dalam bahasa aktif.
pub fn t(key: Key) -> &'static str {
    key.text(language())
}

/// Teks dalam bahasa aktif dengan placeholder `{nama}` dan bentuk jamak `{n:satu|banyak}`.
pub fn tf(key: Key, args: &[(&str, &dyn Display)]) -> String {
    format_message(t(key), args)
}

/// Placeholder yang tidak dikenal dibiarkan apa adanya. Nilai argumen tidak diproses ulang,
/// jadi nama transaksi yang berisi `{x}` aman.
pub fn format_message(template: &str, args: &[(&str, &dyn Display)]) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let Some(end) = after.find('}') else {
            out.push_str(&rest[start..]);
            return out;
        };
        let inner = &after[..end];
        match render_placeholder(inner, args) {
            Some(text) => out.push_str(&text),
            None => {
                out.push('{');
                out.push_str(inner);
                out.push('}');
            }
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

fn render_placeholder(inner: &str, args: &[(&str, &dyn Display)]) -> Option<String> {
    let (name, forms) = match inner.split_once(':') {
        Some((name, forms)) => (name, Some(forms)),
        None => (inner, None),
    };
    let value = args.iter().find(|(key, _)| *key == name)?.1.to_string();
    let Some(forms) = forms else {
        return Some(value);
    };
    let (singular, plural) = forms.split_once('|')?;
    let count: i64 = value.trim().parse().ok()?;
    Some(if count == 1 { singular } else { plural }.to_owned())
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeSet, HashMap};

    use super::*;

    /// Nama placeholder dalam sebuah template, tanpa bentuk jamaknya.
    fn placeholders(template: &str) -> BTreeSet<String> {
        let mut names = BTreeSet::new();
        let mut rest = template;
        while let Some(start) = rest.find('{') {
            let after = &rest[start + 1..];
            let Some(end) = after.find('}') else { break };
            let name = after[..end].split(':').next().unwrap_or_default();
            names.insert(name.to_owned());
            rest = &after[end + 1..];
        }
        names
    }

    #[test]
    fn every_key_has_both_languages() {
        for key in Key::ALL {
            assert!(!key.id_text().is_empty(), "{key:?}: teks Indonesia kosong");
            assert!(
                !key.en_text().is_empty(),
                "{key:?}: terjemahan English kosong"
            );
        }
    }

    #[test]
    fn placeholders_match_between_languages() {
        for key in Key::ALL {
            assert_eq!(
                placeholders(key.id_text()),
                placeholders(key.en_text()),
                "{key:?}: placeholder Indonesia dan English berbeda"
            );
        }
    }

    #[test]
    fn no_duplicate_translations() {
        let mut seen: HashMap<(&str, &str), Key> = HashMap::new();
        for key in Key::ALL {
            let pair = (key.id_text(), key.en_text());
            if let Some(other) = seen.insert(pair, *key) {
                panic!("{key:?} dan {other:?} memiliki terjemahan yang sama; pakai satu key saja");
            }
        }
    }

    #[test]
    fn english_actually_differs_for_ui_text() {
        // Mencegah teks Indonesia yang tersalin ke kolom English.
        // Teks yang memang sama di kedua bahasa.
        const NEUTRAL: [Key; 2] = [Key::SidebarFooter, Key::CurEur];
        let same: Vec<_> = Key::ALL
            .iter()
            .filter(|k| !NEUTRAL.contains(k))
            .filter(|k| k.id_text() == k.en_text())
            .filter(|k| k.id_text().chars().filter(|c| c.is_alphabetic()).count() > 14)
            .collect();
        assert!(
            same.is_empty(),
            "kalimat panjang belum diterjemahkan: {same:?}"
        );
    }

    #[test]
    fn no_unused_keys() {
        // Setiap key harus dipakai di kode; terjemahan yang tidak terpakai hanya membingungkan.
        fn read_all(dir: &std::path::Path, out: &mut String) {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    read_all(&path, out);
                } else if path.extension().is_some_and(|e| e == "rs")
                    && path.file_name().is_some_and(|n| n != "messages.rs")
                {
                    out.push_str(&std::fs::read_to_string(&path).unwrap());
                }
            }
        }
        let mut source = String::new();
        read_all(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut source,
        );
        let unused: Vec<_> = Key::ALL
            .iter()
            .filter(|k| !source.contains(&format!("Key::{k:?}")))
            .collect();
        assert!(unused.is_empty(), "key tidak terpakai: {unused:?}");
    }

    #[test]
    fn falls_back_to_indonesian_when_translation_missing() {
        assert_eq!(pick("Halo", "", Language::En), "Halo");
        assert_eq!(pick("Halo", "Hello", Language::En), "Hello");
        assert_eq!(pick("Halo", "Hello", Language::Id), "Halo");
    }

    #[test]
    fn looks_up_text_per_language() {
        assert_eq!(Language::Id.tr(Key::NavTransactions), "Transaksi");
        assert_eq!(Language::En.tr(Key::NavTransactions), "Transactions");
        assert_eq!(Language::En.tr(Key::Cancel), "Cancel");
    }

    #[test]
    fn current_language_switches_text_immediately() {
        assert_eq!(language(), Language::Id, "default harus Indonesia");
        assert_eq!(t(Key::Save), "Simpan");
        set_language(Language::En);
        assert_eq!(t(Key::Save), "Save");
        set_language(Language::Id);
        assert_eq!(t(Key::Save), "Simpan");
    }

    #[test]
    fn formats_placeholders_and_plurals() {
        let one: &dyn Display = &1;
        let many: &dyn Display = &3;
        let key = Key::CountTransactions;
        assert_eq!(
            format_message(key.id_text(), &[("count", one)]),
            "1 transaksi"
        );
        assert_eq!(
            format_message(key.id_text(), &[("count", many)]),
            "3 transaksi"
        );
        assert_eq!(
            format_message(key.en_text(), &[("count", one)]),
            "1 transaction"
        );
        assert_eq!(
            format_message(key.en_text(), &[("count", many)]),
            "3 transactions"
        );
        let zero: &dyn Display = &0;
        assert_eq!(
            format_message(key.en_text(), &[("count", zero)]),
            "0 transactions"
        );
    }

    #[test]
    fn leaves_unknown_placeholders_and_does_not_reprocess_values() {
        let name: &dyn Display = &"{count}";
        assert_eq!(
            format_message("Halo {name}, {missing}!", &[("name", name)]),
            "Halo {count}, {missing}!"
        );
        assert_eq!(format_message("tanpa penutup {x", &[]), "tanpa penutup {x");
        assert_eq!(
            format_message("tanpa placeholder", &[]),
            "tanpa placeholder"
        );
    }

    #[test]
    fn language_serializes_as_code_and_tolerates_unknown_values() {
        assert_eq!(serde_json::to_string(&Language::En).unwrap(), "\"en\"");
        assert_eq!(serde_json::to_string(&Language::Id).unwrap(), "\"id\"");
        assert_eq!(
            serde_json::from_str::<Language>("\"en\"").unwrap(),
            Language::En
        );
        assert_eq!(
            serde_json::from_str::<Language>("\"id\"").unwrap(),
            Language::Id
        );
        assert_eq!(
            serde_json::from_str::<Language>("\"fr\"").unwrap(),
            Language::Id
        );
        assert_eq!(Language::default(), Language::Id);
        for lang in Language::ALL {
            assert_eq!(
                serde_json::from_str::<Language>(&serde_json::to_string(&lang).unwrap()).unwrap(),
                lang
            );
        }
    }
}
