//! Tes tingkat UI: merender halaman dan dialog tanpa jendela (headless) di kedua bahasa
//! lalu memeriksa teks yang benar-benar digambar.

use std::path::Path;

use chrono::NaiveDate;
use egui::{Context, Pos2, RawInput, Rect, Shape};

use super::dialogs::{
    self, BudgetForm, CategoryForm, Confirm, Confirmed, ContributionForm, Dialog, GoalForm, TxForm,
};
use super::reports::ReportsState;
use super::transactions::TransactionsState;
use super::{Page, PageContext};
use crate::i18n::{self, set_language, Language};
use crate::models::{AppData, PaymentMethod, SavingsGoal, Transaction, TxKind};
use crate::services::{ledger, reports::Period};

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 18).unwrap()
}

/// Data contoh yang membuat semua bagian halaman tampil (bukan hanya empty state).
fn sample() -> AppData {
    let mut data = AppData::default();
    let tx = |id: &str, kind, category: &str, amount, day| Transaction {
        id: id.into(),
        name: format!("Item {id}"),
        amount,
        kind,
        category_id: category.into(),
        date: NaiveDate::from_ymd_opt(2026, 12, day).unwrap(),
        method: PaymentMethod::Qris,
        description: "desc".into(),
        note: "note".into(),
    };
    for t in [
        tx("a", TxKind::Income, "inc-gaji", 5_000_000, 1),
        tx("b", TxKind::Expense, "exp-makanan", 1_300_000, 5),
        tx("c", TxKind::Expense, "exp-hiburan", 200_000, 6),
    ] {
        ledger::upsert_transaction(&mut data, t).unwrap();
    }
    ledger::set_budget(&mut data, "2026-12", "exp-makanan", 1_000_000).unwrap();
    ledger::set_budget(&mut data, "2026-12", "exp-hiburan", 900_000).unwrap();
    ledger::upsert_goal(
        &mut data,
        SavingsGoal {
            id: "g".into(),
            name: "Laptop".into(),
            target: 10_000_000,
            saved: 2_500_000,
            icon: "laptop".into(),
            color: [1, 2, 3],
        },
    )
    .unwrap();
    data
}

fn collect(shape: &Shape, out: &mut String) {
    match shape {
        Shape::Text(text) => {
            out.push_str(text.galley.text());
            out.push('\n');
        }
        Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, out)),
        _ => {}
    }
}

/// Jalankan beberapa frame dan kembalikan seluruh teks dari frame terakhir.
fn render(language: Language, mut frame: impl FnMut(&Context)) -> String {
    set_language(language);
    let ctx = Context::default();
    // Sama seperti saat aplikasi dimulai: font (termasuk keluarga "bold") dan tema.
    super::theme::install_fonts(&ctx);
    super::theme::apply(&ctx, &crate::models::Settings::default());
    let mut texts = String::new();
    for _ in 0..3 {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1280.0, 900.0))),
            ..Default::default()
        };
        let output = ctx.run(input, &mut frame);
        texts.clear();
        output
            .shapes
            .iter()
            .for_each(|clipped| collect(&clipped.shape, &mut texts));
    }
    set_language(Language::Id);
    texts
}

fn render_page(page: Page, language: Language, data: &AppData) -> String {
    let mut transactions = TransactionsState::default();
    let mut reports = ReportsState {
        period: Period::Monthly,
        anchor: today(),
    };
    let mut budget_month = today();
    render(language, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                let mut cx = PageContext {
                    data,
                    today: today(),
                    data_path: Path::new("duitku-data.json"),
                    actions: Vec::new(),
                };
                match page {
                    Page::Dashboard => super::dashboard::show(ui, &mut cx),
                    Page::Transactions => super::transactions::show(ui, &mut cx, &mut transactions),
                    Page::Categories => super::categories::show(ui, &mut cx),
                    Page::Budgets => super::budgets::show(ui, &mut cx, &mut budget_month),
                    Page::Savings => super::savings::show(ui, &mut cx),
                    Page::Reports => super::reports::show(ui, &mut cx, &mut reports),
                    Page::Settings => super::settings::show(ui, &mut cx),
                }
            });
        });
    })
}

/// Kata khas Indonesia yang tidak boleh muncul saat UI berbahasa Inggris.
const INDONESIAN: [&str; 24] = [
    "Pengaturan",
    "Simpan",
    "Hapus",
    "Batal",
    "Transaksi",
    "Anggaran",
    "Laporan",
    "Pemasukan",
    "Pengeluaran",
    "Kategori",
    "Tambah",
    "bulan ini",
    "Belum",
    "Tidak ada",
    "Terpakai",
    "Sisa",
    "Tercapai",
    "Target Tabungan",
    "Tema",
    "Bahasa",
    "Makanan",
    "Hiburan",
    "Gaji",
    "Selamat datang",
];

/// Kata khas English yang tidak boleh muncul saat UI berbahasa Indonesia.
const ENGLISH: [&str; 22] = [
    "Settings",
    "Save",
    "Delete",
    "Cancel",
    "Transactions",
    "Budgets",
    "Reports",
    "Income",
    "Expense",
    "Category",
    "Add ",
    "this month",
    "No ",
    "Spent",
    "Remaining",
    "Reached",
    "Savings Goals",
    "Theme",
    "Language",
    "Food",
    "Entertainment",
    "Welcome",
];

fn assert_clean(texts: &str, forbidden: &[&str], context: &str) {
    // Nama bahasa pada pilihan bahasa sengaja ditulis dalam bahasanya sendiri.
    let texts = &texts.replace("Bahasa Indonesia", "");
    for word in forbidden {
        assert!(
            !texts.contains(word),
            "{context}: teks bahasa lain bocor: {word:?}\n---\n{texts}"
        );
    }
}

#[test]
fn every_page_follows_the_language_with_data() {
    let data = sample();
    for page in Page::ALL {
        let en = render_page(page, Language::En, &data);
        let id = render_page(page, Language::Id, &data);
        assert!(en.len() > 40 && id.len() > 40, "{page:?}: halaman kosong");
        assert_ne!(en, id, "{page:?}: tampilan sama di kedua bahasa");
        assert_clean(&en, &INDONESIAN, &format!("{page:?} (English)"));
        assert_clean(&id, &ENGLISH, &format!("{page:?} (Indonesia)"));
    }
}

#[test]
fn every_page_follows_the_language_when_empty() {
    let data = AppData::default();
    for page in Page::ALL {
        let en = render_page(page, Language::En, &data);
        let id = render_page(page, Language::Id, &data);
        assert_clean(&en, &INDONESIAN, &format!("{page:?} kosong (English)"));
        assert_clean(&id, &ENGLISH, &format!("{page:?} kosong (Indonesia)"));
    }
}

#[test]
fn category_names_and_dates_are_translated_but_money_format_is_not() {
    let data = sample();
    let en = render_page(Page::Dashboard, Language::En, &data);
    assert!(en.contains("Food"), "{en}");
    assert!(en.contains("Friday, December 18, 2026"), "{en}");
    assert!(en.contains("Rp5.000.000"), "{en}");
    let id = render_page(Page::Dashboard, Language::Id, &data);
    assert!(id.contains("Makanan"), "{id}");
    assert!(id.contains("Jumat, 18 Desember 2026"), "{id}");
    assert!(id.contains("Rp5.000.000"), "{id}");
}

#[test]
fn settings_offers_both_languages_by_their_own_name() {
    let data = AppData::default();
    for language in Language::ALL {
        let texts = render_page(Page::Settings, language, &data);
        assert!(
            texts.contains("Bahasa Indonesia") && texts.contains("English"),
            "{texts}"
        );
    }
}

fn dialogs_to_check(data: &AppData) -> Vec<Dialog> {
    vec![
        Dialog::Transaction(TxForm::new(data, TxKind::Expense, today())),
        Dialog::Detail("b".into()),
        Dialog::Category(CategoryForm {
            id: None,
            kind: TxKind::Expense,
            name: String::new(),
            icon: "dots".into(),
            color: [1, 2, 3],
        }),
        Dialog::Budget(BudgetForm {
            month: today(),
            category_id: "exp-makanan".into(),
            limit: String::new(),
            editing: false,
        }),
        Dialog::Goal(GoalForm {
            id: None,
            name: String::new(),
            target: String::new(),
            saved: String::new(),
            icon: "target".into(),
            color: [1, 2, 3],
        }),
        Dialog::Contribution(ContributionForm {
            goal_id: "g".into(),
            amount: String::new(),
            withdraw: false,
        }),
        Dialog::Confirm(Confirm {
            title: i18n::t(i18n::Key::ResetTitle).into(),
            message: i18n::t(i18n::Key::ResetMessage).into(),
            button: i18n::t(i18n::Key::ResetButton),
            type_to_confirm: Some(i18n::t(i18n::Key::ResetWord)),
            typed: String::new(),
            action: Confirmed::Reset,
        }),
    ]
}

fn render_dialog(language: Language, index: usize, data: &AppData) -> String {
    set_language(language);
    let mut dialog = dialogs_to_check(data).remove(index);
    let mut error = None;
    // Error validasi juga harus berbahasa yang sama; picu dengan menyimpan formulir kosong.
    render(language, |ctx| {
        let _ = dialogs::show(ctx, &mut dialog, data, &mut error);
    })
}

#[test]
fn every_dialog_follows_the_language() {
    let data = sample();
    for index in 0..dialogs_to_check(&data).len() {
        let en = render_dialog(Language::En, index, &data);
        let id = render_dialog(Language::Id, index, &data);
        assert!(en.len() > 20, "dialog {index} kosong");
        assert_clean(&en, &INDONESIAN, &format!("dialog {index} (English)"));
        assert_clean(&id, &ENGLISH, &format!("dialog {index} (Indonesia)"));
    }
}

#[test]
fn page_labels_follow_language() {
    set_language(Language::En);
    let en: Vec<_> = Page::ALL.iter().map(|p| p.label()).collect();
    set_language(Language::Id);
    let id: Vec<_> = Page::ALL.iter().map(|p| p.label()).collect();
    assert_eq!(en[1], "Transactions");
    assert_eq!(id[1], "Transaksi");
    assert_eq!(en[6], "Settings");
    assert_eq!(id[6], "Pengaturan");
}
