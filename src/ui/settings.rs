//! Pengaturan aplikasi dan pengelolaan data.

use egui::{RichText, Ui};
use egui_phosphor::regular as ph;

use super::{theme, widgets, Action, PageContext};
use crate::currency::{Currency, RateStatus};
use crate::i18n::{t, tf, Key, Language};
use crate::models::{CurrencyStyle, Settings, ThemeChoice};
use crate::services::ledger::currencies_in_use;
use crate::utils::formatting::{datetime_short, money_in, rate_text};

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

    currency_cards(ui, cx, &mut s);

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

/// Kartu mata uang utama, format tampilan, dan kurs.
fn currency_cards(ui: &mut Ui, cx: &mut PageContext, s: &mut Settings) {
    let used = currencies_in_use(cx.data);
    let conv = cx.conv();

    widgets::card(ui, |ui| {
        widgets::card_title(ui, t(Key::SetMainCurrency));
        let mut blocked = false;
        ui.horizontal_wrapped(|ui| {
            for c in Currency::ALL {
                let allowed = conv.can_show_in(&used, c);
                blocked |= !allowed;
                ui.add_enabled_ui(allowed, |ui| {
                    ui.selectable_value(
                        &mut s.main_currency,
                        c,
                        format!("{} {}", c.code(), c.symbol()),
                    )
                    .on_hover_text(c.label());
                });
            }
        });
        widgets::muted(ui, t(Key::SetMainCurrencyHelp));
        if blocked {
            ui.colored_label(
                theme::palette(ui).warning,
                format!("{}  {}", ph::WARNING, t(Key::SetMainCurrencyNeedRates)),
            );
        }
    });

    widgets::card(ui, |ui| {
        widgets::card_title(ui, t(Key::SetCurrency));
        // Contoh tampilan memakai mata uang utama yang dipilih.
        let sample = 1_500_000 * s.main_currency.minor_per_major();
        fn example(base: &Settings, style: CurrencyStyle, sample: i64) -> String {
            let shown = Settings {
                currency_style: style,
                ..base.clone()
            };
            money_in(sample, shown.main_currency, &shown)
        }
        ui.horizontal_wrapped(|ui| {
            for style in [
                CurrencyStyle::Compact,
                CurrencyStyle::Spaced,
                CurrencyStyle::Code,
            ] {
                let label = example(s, style, sample);
                ui.radio_value(&mut s.currency_style, style, label);
            }
        });
        ui.checkbox(&mut s.show_decimals, t(Key::SetShowDecimals));
        ui.label(tf(
            Key::SetExample,
            &[("example", &example(s, s.currency_style, sample))],
        ));
    });

    widgets::card(ui, |ui| {
        widgets::card_title(ui, t(Key::SetRates));
        ui.checkbox(&mut s.auto_update_rates, t(Key::SetAutoRates));
        widgets::muted(ui, t(Key::SetAutoRatesHelp));
        ui.add_space(4.0);

        let updating = cx.rates.status == RateStatus::Updating;
        match &cx.rates.table {
            Some(table) => {
                let time = datetime_short(table.fetched_at);
                ui.label(tf(Key::RatesLastUpdate, &[("time", &time)]));
                widgets::muted(
                    ui,
                    tf(
                        Key::RatesDetails,
                        &[("date", &table.rate_date), ("source", &table.source)],
                    ),
                );
                for c in Currency::ALL.into_iter().filter(|c| *c != s.main_currency) {
                    if let Some(rate) = table.rate_between(s.main_currency, c) {
                        widgets::muted(
                            ui,
                            format!(
                                "1 {} = {} {}",
                                s.main_currency.code(),
                                rate_text(rate),
                                c.code()
                            ),
                        );
                    }
                }
            }
            None => {
                ui.label(t(Key::RatesNone));
            }
        }
        match &cx.rates.status {
            RateStatus::Updating => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(t(Key::RatesUpdating));
                });
            }
            RateStatus::Failed(error) => {
                ui.colored_label(
                    theme::palette(ui).warning,
                    format!("{}  {}", ph::WARNING, super::rate_failure_text(error)),
                );
                if let Some(table) = &cx.rates.table {
                    ui.label(tf(
                        Key::RatesUsingStored,
                        &[("time", &datetime_short(table.fetched_at))],
                    ));
                }
            }
            RateStatus::Updated => {
                widgets::muted(ui, t(Key::RatesUpdated));
            }
            RateStatus::Idle => {}
        }
        ui.add_enabled_ui(!updating, |ui| {
            if ui
                .button(format!(
                    "{}  {}",
                    ph::ARROWS_CLOCKWISE,
                    t(Key::RatesUpdateNow)
                ))
                .clicked()
            {
                cx.emit(Action::RefreshRates);
            }
        });
    });
}
