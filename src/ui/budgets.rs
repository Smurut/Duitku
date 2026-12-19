//! Anggaran bulanan per kategori.

use chrono::{Datelike, NaiveDate};
use egui::{Align, FontId, Layout, RichText, Ui};
use egui_phosphor::regular as ph;

use super::{theme, widgets, Action, PageContext};
use crate::services::ledger::find_category;
use crate::services::reports::{self, BudgetLevel, BudgetStatus, Period};
use crate::utils::formatting::month_name;

pub fn show(ui: &mut Ui, cx: &mut PageContext, month: &mut NaiveDate) {
    let shown = *month;
    widgets::page_header(ui, "Anggaran", "Batasi pengeluaran tiap kategori per bulan", |ui| {
        if widgets::primary_button(ui, &format!("{}  Atur anggaran", ph::PLUS)).clicked() {
            cx.emit(Action::EditBudget { month: shown, category_id: None });
        }
        if ui
            .button(format!("{}  Salin bulan lalu", ph::COPY))
            .clicked()
        {
            cx.emit(Action::CopyBudgets(shown));
        }
    });
    let title = format!("{} {}", month_name(month.month()), month.year());
    let step = widgets::stepper(ui, &title);
    if step != 0 {
        *month = Period::Monthly.shift(*month, step);
    }

    let list = reports::budget_statuses(cx.data, *month);
    if list.is_empty() {
        widgets::card(ui, |ui| {
            widgets::empty_state(
                ui,
                ph::CHART_PIE_SLICE,
                "Belum ada anggaran untuk bulan ini",
                "Tekan \"Atur anggaran\" atau salin dari bulan sebelumnya.",
            );
        });
        return;
    }

    let limit = list.iter().fold(0i64, |a, b| a.saturating_add(b.limit));
    let spent = list.iter().fold(0i64, |a, b| a.saturating_add(b.spent));
    widgets::card(ui, |ui| {
        widgets::card_title(ui, "Total anggaran");
        let level = reports::budget_level(spent, limit, cx.data.settings.budget_warning_percent);
        let color = widgets::level_color(ui, level);
        let ratio = (spent as f64 / limit.max(1) as f64) as f32;
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("Terpakai {} dari {}", cx.money(spent), cx.money(limit)));
            ui.label(RichText::new(widgets::percent(ratio)).color(color));
            widgets::muted(ui, format!("Sisa {}", cx.money(limit - spent)));
        });
        widgets::progress(ui, "budget_total", ratio, color);
    });

    widgets::grid(ui, &list, 330.0, 3, |ui, b| budget_card(ui, cx, b, shown));
}

fn budget_card(ui: &mut Ui, cx: &mut PageContext, b: &BudgetStatus, month: NaiveDate) {
    let data = cx.data;
    let Some(category) = find_category(data, &b.category_id) else {
        return;
    };
    widgets::card(ui, |ui| {
        ui.horizontal(|ui| {
            widgets::badge(ui, 34.0, &category.icon, category.color);
            let name = RichText::new(&category.name).font(FontId::new(15.0, theme::bold()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::icon_button(ui, ph::TRASH, "Hapus anggaran").clicked() {
                    cx.emit(Action::DeleteBudget { month, category_id: b.category_id.clone() });
                }
                if widgets::icon_button(ui, ph::PENCIL_SIMPLE, "Ubah batas").clicked() {
                    cx.emit(Action::EditBudget { month, category_id: Some(b.category_id.clone()) });
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(egui::Label::new(name).truncate());
                });
            });
        });
        let color = widgets::level_color(ui, b.level);
        widgets::progress(ui, ("budget", &b.category_id), b.ratio(), color);
        ui.horizontal(|ui| {
            let status = match b.level {
                BudgetLevel::Normal => format!("{}  Aman", ph::CHECK_CIRCLE),
                BudgetLevel::Warning => format!("{}  Mendekati batas", ph::WARNING),
                BudgetLevel::Over => format!("{}  Melewati batas", ph::WARNING),
            };
            ui.label(RichText::new(status).color(color));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(widgets::percent(b.ratio())).color(color));
            });
        });
        widgets::muted(ui, format!("Terpakai {} / {}", cx.money(b.spent), cx.money(b.limit)));
        if b.remaining() >= 0 {
            ui.label(format!("Sisa {}", cx.money(b.remaining())));
        } else {
            ui.colored_label(color, format!("Lebih {}", cx.money(-b.remaining())));
        }
    });
}
