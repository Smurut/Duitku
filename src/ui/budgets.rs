//! Anggaran bulanan per kategori.

use chrono::{Datelike, NaiveDate};
use egui::{Align, FontId, Layout, RichText, Ui};
use egui_phosphor::regular as ph;

use super::{theme, widgets, Action, PageContext};
use crate::currency::Bag;
use crate::i18n::{t, tf, Key};
use crate::services::ledger::find_category;
use crate::services::reports::{self, BudgetLevel, BudgetStatus, Period};
use crate::utils::formatting::month_name;

pub fn show(ui: &mut Ui, cx: &mut PageContext, month: &mut NaiveDate) {
    let shown = *month;
    widgets::page_header(ui, t(Key::NavBudgets), t(Key::BudSubtitle), |ui| {
        if widgets::primary_button(ui, &format!("{}  {}", ph::PLUS, t(Key::BudSet))).clicked() {
            cx.emit(Action::EditBudget {
                month: shown,
                category_id: None,
            });
        }
        if ui
            .button(format!("{}  {}", ph::COPY, t(Key::BudCopy)))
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

    let list = reports::budget_statuses(cx.data, *month, &cx.conv());
    if list.is_empty() {
        widgets::card(ui, |ui| {
            widgets::empty_state(
                ui,
                ph::CHART_PIE_SLICE,
                t(Key::BudEmptyTitle),
                t(Key::BudEmptyText),
            );
        });
        return;
    }

    // Total semua anggaran dalam mata uang utama (jumlahkan per mata uang, konversi sekali).
    let (mut limit_bag, mut spent_bag) = (Bag::default(), Bag::default());
    for b in &list {
        limit_bag.add(b.currency, b.limit);
        spent_bag.add(b.currency, b.spent);
    }
    let conv = cx.conv();
    let limit = conv.total_main(&limit_bag).0;
    let spent = conv.total_main(&spent_bag).0;
    widgets::card(ui, |ui| {
        widgets::card_title(ui, t(Key::BudTotal));
        let level = reports::budget_level(spent, limit, cx.data.settings.budget_warning_percent);
        let color = widgets::level_color(ui, level);
        let ratio = (spent as f64 / limit.max(1) as f64) as f32;
        ui.horizontal_wrapped(|ui| {
            ui.label(tf(
                Key::BudgetUsedOf,
                &[("used", &cx.money(spent)), ("limit", &cx.money(limit))],
            ));
            ui.label(RichText::new(widgets::percent(ratio)).color(color));
            widgets::muted(
                ui,
                tf(Key::BudRemaining, &[("amount", &cx.money(limit - spent))]),
            );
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
            let name = RichText::new(category.display_name().into_owned())
                .font(FontId::new(15.0, theme::bold()));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::icon_button(ui, ph::TRASH, t(Key::DeleteBudgetTitle)).clicked() {
                    cx.emit(Action::DeleteBudget {
                        month,
                        category_id: b.category_id.clone(),
                    });
                }
                if widgets::icon_button(ui, ph::PENCIL_SIMPLE, t(Key::BudEditTip)).clicked() {
                    cx.emit(Action::EditBudget {
                        month,
                        category_id: Some(b.category_id.clone()),
                    });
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
                BudgetLevel::Normal => format!("{}  {}", ph::CHECK_CIRCLE, t(Key::BudStatusOk)),
                BudgetLevel::Warning => format!("{}  {}", ph::WARNING, t(Key::BudStatusWarn)),
                BudgetLevel::Over => format!("{}  {}", ph::WARNING, t(Key::BudStatusOver)),
            };
            ui.label(RichText::new(status).color(color));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(widgets::percent(b.ratio())).color(color));
            });
        });
        widgets::muted(
            ui,
            tf(
                Key::BudSpentSlash,
                &[
                    ("spent", &cx.money_in(b.spent, b.currency)),
                    ("limit", &cx.money_in(b.limit, b.currency)),
                ],
            ),
        );
        if b.remaining() >= 0 {
            ui.label(tf(
                Key::BudRemaining,
                &[("amount", &cx.money_in(b.remaining(), b.currency))],
            ));
        } else {
            ui.colored_label(
                color,
                tf(
                    Key::BudOverBy,
                    &[("amount", &cx.money_in(-b.remaining(), b.currency))],
                ),
            );
        }
    });
}
