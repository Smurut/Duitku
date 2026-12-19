//! Laporan harian, mingguan, bulanan, dan tahunan.

use chrono::NaiveDate;
use egui::{Align, Layout, Ui};
use egui_phosphor::regular as ph;

use super::{charts, dashboard, theme, transactions, widgets, Action, PageContext};
use crate::services::reports::{self, Filter, Period};

pub struct ReportsState {
    pub period: Period,
    pub anchor: NaiveDate,
}

pub fn show(ui: &mut Ui, cx: &mut PageContext, state: &mut ReportsState) {
    let range = state.period.range(state.anchor);
    let data = cx.data;
    let filter = Filter { from: Some(range.start), to: Some(range.end), ..Default::default() };
    let list = reports::query(&data.transactions, &filter);

    widgets::page_header(ui, "Laporan", "Dihitung langsung dari transaksimu", |ui| {
        if widgets::primary_button(ui, &format!("{}  Backup JSON", ph::FLOPPY_DISK)).clicked() {
            cx.emit(Action::Backup);
        }
        ui.add_enabled_ui(!list.is_empty(), |ui| {
            if ui.button(format!("{}  CSV periode ini", ph::DOWNLOAD_SIMPLE)).clicked() {
                cx.emit(Action::ExportCsv {
                    ids: list.iter().map(|t| t.id.clone()).collect(),
                    file_name: format!(
                        "duitku-laporan-{}_{}.csv",
                        range.start.format("%Y%m%d"),
                        range.end.format("%Y%m%d")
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
        if ui.button("Hari ini").clicked() {
            state.anchor = cx.today;
        }
    });
    let step = widgets::stepper(ui, &state.period.title(state.anchor));
    if step != 0 {
        state.anchor = state.period.shift(state.anchor, step);
    }

    let totals = reports::totals(&data.transactions, range);
    let p = theme::palette(ui);
    let slices = dashboard::expense_slices(cx, range);
    let (top_name, top_hint) = match slices.first() {
        Some(s) => (s.label.clone(), cx.money(s.value)),
        None => ("-".to_owned(), "Tidak ada pengeluaran".to_owned()),
    };
    let cards = [
        (ph::ARROW_DOWN_LEFT, "Total pemasukan", cx.money(totals.income), p.income, format!("{} transaksi", totals.count)),
        (ph::ARROW_UP_RIGHT, "Total pengeluaran", cx.money(totals.expense), p.expense, state.period.label().to_owned()),
        (
            ph::SCALES,
            "Selisih",
            cx.money(totals.net()),
            if totals.net() < 0 { p.expense } else { p.income },
            if totals.net() < 0 { "Defisit".to_owned() } else { "Surplus".to_owned() },
        ),
        (ph::TAG, "Pengeluaran terbesar", top_name, p.warning, top_hint),
    ];
    let columns = if ui.available_width() >= 900.0 { 4 } else { 2 };
    widgets::grid(ui, &cards, 180.0, columns, |ui, (icon, title, value, color, hint)| {
        widgets::stat_card(ui, icon, title, value, *color, hint);
    });

    widgets::card(ui, |ui| {
        widgets::card_title(
            ui,
            if state.period == Period::Daily { "Tren 14 hari terakhir" } else { "Tren keuangan" },
        );
        let points = reports::trend(&data.transactions, state.period, state.anchor);
        // ID berbeda per periode agar batas sumbu tidak terbawa.
        let id = format!("report_trend_{}", state.period.label());
        charts::income_expense(ui, &id, &points, &data.settings, 220.0);
    });

    if !slices.is_empty() {
        widgets::card(ui, |ui| {
            widgets::card_title(ui, "Rincian pengeluaran per kategori");
            charts::donut(ui, &slices, &data.settings);
        });
    }

    widgets::card(ui, |ui| {
        ui.horizontal(|ui| {
            widgets::card_title(ui, "Transaksi pada periode ini");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                widgets::muted(ui, format!("{}", list.len()));
            });
        });
        if list.is_empty() {
            widgets::empty_state(ui, ph::TRAY, "Kosong", "Tidak ada transaksi pada periode ini.");
        } else {
            for t in list.iter().take(100) {
                transactions::row(ui, cx, t, false);
            }
            if list.len() > 100 {
                widgets::muted(ui, "Menampilkan 100 pertama. Ekspor CSV untuk melihat semuanya.");
            }
        }
    });
}
