//! Laporan harian, mingguan, bulanan, dan tahunan.

use chrono::NaiveDate;
use egui::{Align, Layout, Ui};
use egui_phosphor::regular as ph;

use super::{charts, dashboard, theme, transactions, widgets, Action, PageContext};
use crate::i18n::{t, tf, Key};
use crate::services::reports::{self, Filter, Period};

pub struct ReportsState {
    pub period: Period,
    pub anchor: NaiveDate,
}

pub fn show(ui: &mut Ui, cx: &mut PageContext, state: &mut ReportsState) {
    let range = state.period.range(state.anchor);
    let data = cx.data;
    let filter = Filter {
        from: Some(range.start),
        to: Some(range.end),
        ..Default::default()
    };
    let list = reports::query(&data.transactions, &filter, &cx.conv());

    widgets::page_header(ui, t(Key::NavReports), t(Key::RepSubtitle), |ui| {
        if widgets::primary_button(
            ui,
            &format!("{}  {}", ph::FLOPPY_DISK, t(Key::RepBackupJson)),
        )
        .clicked()
        {
            cx.emit(Action::Backup);
        }
        ui.add_enabled_ui(!list.is_empty(), |ui| {
            if ui
                .button(format!("{}  {}", ph::DOWNLOAD_SIMPLE, t(Key::RepCsvPeriod)))
                .clicked()
            {
                cx.emit(Action::ExportCsv {
                    ids: list.iter().map(|t| t.id.clone()).collect(),
                    file_name: tf(
                        Key::FileReport,
                        &[
                            ("from", &range.start.format("%Y%m%d")),
                            ("to", &range.end.format("%Y%m%d")),
                        ],
                    ),
                });
            }
        });
    });

    ui.horizontal_wrapped(|ui| {
        for period in Period::ALL {
            ui.selectable_value(&mut state.period, period, period.label());
        }
        ui.separator();
        widgets::date_picker(ui, "report_anchor", &mut state.anchor);
        if ui.button(t(Key::Today)).clicked() {
            state.anchor = cx.today;
        }
    });
    let step = widgets::stepper(ui, &state.period.title(state.anchor));
    if step != 0 {
        state.anchor = state.period.shift(state.anchor, step);
    }

    let totals = reports::totals(&data.transactions, range, &cx.conv());
    let p = theme::palette(ui);
    let slices = dashboard::expense_slices(cx, range);
    let (top_name, top_hint) = match slices.first() {
        Some(s) => (s.label.clone(), cx.money(s.value)),
        None => ("-".to_owned(), t(Key::RepNoExpense).to_owned()),
    };
    let cards = [
        (
            ph::ARROW_DOWN_LEFT,
            t(Key::RepTotalIncome),
            cx.money(totals.income),
            p.income,
            tf(Key::CountTransactions, &[("count", &totals.count)]),
        ),
        (
            ph::ARROW_UP_RIGHT,
            t(Key::RepTotalExpense),
            cx.money(totals.expense),
            p.expense,
            state.period.label().to_owned(),
        ),
        (
            ph::SCALES,
            t(Key::RepNet),
            cx.money(totals.net()),
            if totals.net() < 0 {
                p.expense
            } else {
                p.income
            },
            (if totals.net() < 0 {
                t(Key::Deficit)
            } else {
                t(Key::Surplus)
            })
            .to_owned(),
        ),
        (
            ph::TAG,
            t(Key::RepTopExpense),
            top_name,
            p.warning,
            top_hint,
        ),
    ];
    let columns = if ui.available_width() >= 900.0 { 4 } else { 2 };
    widgets::grid(
        ui,
        &cards,
        180.0,
        columns,
        |ui, (icon, title, value, color, hint)| {
            widgets::stat_card(ui, icon, title, value, *color, hint);
        },
    );

    widgets::card(ui, |ui| {
        widgets::card_title(
            ui,
            if state.period == Period::Daily {
                t(Key::RepTrend14)
            } else {
                t(Key::RepTrend)
            },
        );
        let points = reports::trend(&data.transactions, state.period, state.anchor, &cx.conv());
        // ID berbeda per periode agar batas sumbu tidak terbawa.
        let id = format!("report_trend_{}", state.period.label());
        charts::income_expense(ui, &id, &points, &data.settings, 220.0);
    });

    if !slices.is_empty() {
        widgets::card(ui, |ui| {
            widgets::card_title(ui, t(Key::RepBreakdown));
            charts::donut(ui, &slices, &data.settings);
        });
    }

    widgets::card(ui, |ui| {
        ui.horizontal(|ui| {
            widgets::card_title(ui, t(Key::RepPeriodTx));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                widgets::muted(ui, format!("{}", list.len()));
            });
        });
        if list.is_empty() {
            widgets::empty_state(ui, ph::TRAY, t(Key::RepEmptyTitle), t(Key::RepEmptyText));
        } else {
            for t in list.iter().take(100) {
                transactions::row(ui, cx, t, false);
            }
            if list.len() > 100 {
                widgets::muted(ui, t(Key::RepShowing100));
            }
        }
    });
}
