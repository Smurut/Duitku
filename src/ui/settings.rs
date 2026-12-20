//! Pengaturan aplikasi dan pengelolaan data.

use egui::{RichText, Ui};
use egui_phosphor::regular as ph;

use super::{theme, widgets, Action, PageContext};
use crate::i18n::{t, tf, Key, Language};
use crate::models::{CurrencyStyle, ThemeChoice};

pub fn show(ui: &mut Ui, cx: &mut PageContext) {
    widgets::page_header(ui, t(Key::NavSettings), t(Key::SetSubtitle), |_| {});
    let mut s = cx.data.settings.clone();

    widgets::card(ui, |ui| {
        widgets::card_title(ui, t(Key::SetTheme));
        ui.horizontal(|ui| {
            ui.selectable_value(
                &mut s.theme,
                ThemeChoice::Dark,
                format!("{}  {}", ph::MOON, t(Key::ThemeDark)),
            );
            ui.selectable_value(
                &mut s.theme,
                ThemeChoice::Light,
                format!("{}  {}", ph::SUN, t(Key::ThemeLight)),
            );
        });
    });

    widgets::card(ui, |ui| {
        widgets::card_title(ui, t(Key::SetLanguage));
        ui.horizontal_wrapped(|ui| {
            for language in Language::ALL {
                ui.selectable_value(&mut s.language, language, language.native_name());
            }
        });
        widgets::muted(ui, t(Key::SetLanguageHelp));
    });

    widgets::card(ui, |ui| {
        widgets::card_title(ui, t(Key::SetCurrency));
        ui.horizontal_wrapped(|ui| {
            ui.radio_value(&mut s.currency_style, CurrencyStyle::Compact, "Rp1.500.000");
            ui.radio_value(&mut s.currency_style, CurrencyStyle::Spaced, "Rp 1.500.000");
            ui.radio_value(&mut s.currency_style, CurrencyStyle::Code, "IDR 1.500.000");
        });
        ui.checkbox(&mut s.show_decimals, t(Key::SetShowDecimals));
        ui.label(tf(
            Key::SetExample,
            &[("example", &crate::utils::formatting::money(1_500_000, &s))],
        ));
    });

    widgets::card(ui, |ui| {
        widgets::card_title(ui, t(Key::SetDisplay));
        ui.horizontal_wrapped(|ui| {
            ui.label(t(Key::SetScale));
            for (value, label) in [(0.9, "90%"), (1.0, "100%"), (1.15, "115%"), (1.3, "130%")] {
                ui.selectable_value(&mut s.ui_scale, value, label);
            }
        });
        ui.checkbox(&mut s.animations, t(Key::SetAnimations));
        ui.checkbox(&mut s.compact_rows, t(Key::SetCompactRows));
        ui.horizontal_wrapped(|ui| {
            ui.label(t(Key::SetWarnFrom));
            for value in [60, 75, 80, 90] {
                ui.selectable_value(&mut s.budget_warning_percent, value, format!("{value}%"));
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(t(Key::SetCsvSeparator));
            ui.selectable_value(&mut s.csv_semicolon, true, t(Key::SetCsvSemicolon));
            ui.selectable_value(&mut s.csv_semicolon, false, t(Key::SetCsvComma));
        });
    });

    if s != cx.data.settings {
        cx.emit(Action::ChangeSettings(s));
    }

    widgets::card(ui, |ui| {
        widgets::card_title(ui, t(Key::SetData));
        widgets::muted(ui, t(Key::SetDataLocation));
        ui.add(
            egui::Label::new(RichText::new(cx.data_path.display().to_string()).monospace())
                .wrap()
                .selectable(true),
        );
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(format!("{}  {}", ph::FOLDER_OPEN, t(Key::SetOpenFolder)))
                .clicked()
            {
                cx.emit(Action::OpenDataFolder);
            }
            if widgets::primary_button(
                ui,
                &format!("{}  {}", ph::DOWNLOAD_SIMPLE, t(Key::SetBackup)),
            )
            .clicked()
            {
                cx.emit(Action::Backup);
            }
            if ui
                .button(format!("{}  {}", ph::UPLOAD_SIMPLE, t(Key::SetRestore)))
                .clicked()
            {
                cx.emit(Action::Restore);
            }
            if ui
                .button(format!("{}  {}", ph::FILE_CSV, t(Key::SetExportAll)))
                .clicked()
            {
                cx.emit(Action::ExportCsv {
                    ids: cx.data.transactions.iter().map(|t| t.id.clone()).collect(),
                    file_name: tf(Key::FileAll, &[("date", &cx.today.format("%Y%m%d"))]),
                });
            }
        });
        ui.separator();
        ui.label(RichText::new(t(Key::SetDanger)).color(theme::palette(ui).expense));
        widgets::muted(ui, t(Key::SetDangerText));
        if widgets::danger_button(ui, &format!("{}  {}", ph::TRASH, t(Key::SetReset))).clicked() {
            cx.emit(Action::Reset);
        }
    });

    widgets::card(ui, |ui| {
        widgets::card_title(ui, t(Key::SetAbout));
        ui.label(tf(
            Key::SetVersion,
            &[("version", &env!("CARGO_PKG_VERSION"))],
        ));
        widgets::muted(ui, t(Key::SetAboutText));
        widgets::muted(ui, t(Key::SetShortcuts));
    });
}
