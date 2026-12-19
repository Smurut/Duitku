//! Pengaturan aplikasi dan pengelolaan data.

use egui::{Ui, RichText};
use egui_phosphor::regular as ph;

use super::{theme, widgets, Action, PageContext};
use crate::models::{CurrencyStyle, ThemeChoice};

pub fn show(ui: &mut Ui, cx: &mut PageContext) {
    widgets::page_header(ui, "Pengaturan", "Perubahan tersimpan otomatis", |_| {});
    let mut s = cx.data.settings.clone();

    widgets::card(ui, |ui| {
        widgets::card_title(ui, "Tema");
        ui.horizontal(|ui| {
            ui.selectable_value(&mut s.theme, ThemeChoice::Dark, format!("{}  Dark Mode", ph::MOON));
            ui.selectable_value(&mut s.theme, ThemeChoice::Light, format!("{}  Light Mode", ph::SUN));
        });
    });

    widgets::card(ui, |ui| {
        widgets::card_title(ui, "Format mata uang");
        ui.horizontal_wrapped(|ui| {
            ui.radio_value(&mut s.currency_style, CurrencyStyle::Compact, "Rp1.500.000");
            ui.radio_value(&mut s.currency_style, CurrencyStyle::Spaced, "Rp 1.500.000");
            ui.radio_value(&mut s.currency_style, CurrencyStyle::Code, "IDR 1.500.000");
        });
        ui.checkbox(&mut s.show_decimals, "Tampilkan desimal (,00)");
        ui.label(format!("Contoh: {}", crate::utils::formatting::money(1_500_000, &s)));
    });

    widgets::card(ui, |ui| {
        widgets::card_title(ui, "Preferensi tampilan");
        ui.horizontal_wrapped(|ui| {
            ui.label("Skala antarmuka");
            for (value, label) in [(0.9, "90%"), (1.0, "100%"), (1.15, "115%"), (1.3, "130%")] {
                ui.selectable_value(&mut s.ui_scale, value, label);
            }
        });
        ui.checkbox(&mut s.animations, "Animasi transisi ringan");
        ui.checkbox(&mut s.compact_rows, "Baris transaksi ringkas");
        ui.horizontal_wrapped(|ui| {
            ui.label("Peringatan anggaran mulai");
            for value in [60, 75, 80, 90] {
                ui.selectable_value(&mut s.budget_warning_percent, value, format!("{value}%"));
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Pemisah kolom CSV");
            ui.selectable_value(&mut s.csv_semicolon, true, "Titik koma (Excel Indonesia)");
            ui.selectable_value(&mut s.csv_semicolon, false, "Koma");
        });
    });

    if s != cx.data.settings {
        cx.emit(Action::ChangeSettings(s));
    }

    widgets::card(ui, |ui| {
        widgets::card_title(ui, "Data");
        widgets::muted(ui, "Lokasi penyimpanan:");
        ui.add(
            egui::Label::new(RichText::new(cx.data_path.display().to_string()).monospace())
                .wrap()
                .selectable(true),
        );
        ui.horizontal_wrapped(|ui| {
            if ui.button(format!("{}  Buka folder", ph::FOLDER_OPEN)).clicked() {
                cx.emit(Action::OpenDataFolder);
            }
            if widgets::primary_button(ui, &format!("{}  Backup data", ph::DOWNLOAD_SIMPLE)).clicked() {
                cx.emit(Action::Backup);
            }
            if ui.button(format!("{}  Restore dari file", ph::UPLOAD_SIMPLE)).clicked() {
                cx.emit(Action::Restore);
            }
            if ui.button(format!("{}  Ekspor semua ke CSV", ph::FILE_CSV)).clicked() {
                cx.emit(Action::ExportCsv {
                    ids: cx.data.transactions.iter().map(|t| t.id.clone()).collect(),
                    file_name: format!("duitku-semua-{}.csv", cx.today.format("%Y%m%d")),
                });
            }
        });
        ui.separator();
        ui.label(RichText::new("Zona berbahaya").color(theme::palette(ui).expense));
        widgets::muted(ui, "Reset menghapus semua transaksi, kategori buatan, anggaran, dan target.");
        if widgets::danger_button(ui, &format!("{}  Reset data", ph::TRASH)).clicked() {
            cx.emit(Action::Reset);
        }
    });

    widgets::card(ui, |ui| {
        widgets::card_title(ui, "Tentang");
        ui.label(format!("DuitKu versi {}", env!("CARGO_PKG_VERSION")));
        widgets::muted(ui, "Pengelola keuangan pribadi. Offline sepenuhnya, data hanya di komputermu.");
        widgets::muted(ui, "Pintasan: Ctrl+N transaksi baru, Ctrl+Enter simpan, Esc tutup dialog.");
    });
}
