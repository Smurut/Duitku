//! Target tabungan.

use egui::{Align, Color32, FontId, Layout, RichText, Ui};
use egui_phosphor::regular as ph;

use super::{theme, widgets, Action, PageContext};
use crate::i18n::{t, tf, Key};
use crate::models::SavingsGoal;

pub fn show(ui: &mut Ui, cx: &mut PageContext) {
    widgets::page_header(ui, t(Key::NavSavings), t(Key::SavSubtitle), |ui| {
        if widgets::primary_button(ui, &format!("{}  {}", ph::PLUS, t(Key::SavNew))).clicked() {
            cx.emit(Action::NewGoal);
        }
    });
    widgets::muted(ui, format!("{}  {}", ph::INFO, t(Key::SavNote)));
    let data = cx.data;
    if data.goals.is_empty() {
        widgets::card(ui, |ui| {
            widgets::empty_state(ui, ph::TARGET, t(Key::SavEmptyTitle), t(Key::SavEmptyText));
        });
        return;
    }
    widgets::grid(ui, &data.goals, 330.0, 3, |ui, g| goal_card(ui, cx, g));
}

fn goal_card(ui: &mut Ui, cx: &mut PageContext, g: &SavingsGoal) {
    widgets::card(ui, |ui| {
        ui.horizontal(|ui| {
            widgets::badge(ui, 38.0, &g.icon, g.color);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if widgets::icon_button(ui, ph::TRASH, t(Key::DeleteGoalTitle)).clicked() {
                    cx.emit(Action::DeleteGoal(g.id.clone()));
                }
                if widgets::icon_button(ui, ph::PENCIL_SIMPLE, t(Key::GoalFormEdit)).clicked() {
                    cx.emit(Action::EditGoal(g.id.clone()));
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let name = RichText::new(&g.name).font(FontId::new(16.0, theme::bold()));
                    ui.add(egui::Label::new(name).truncate());
                });
            });
        });
        let color = Color32::from_rgb(g.color[0], g.color[1], g.color[2]);
        let text = theme::palette(ui).text;
        widgets::big_number(ui, &cx.money_in(g.saved, g.currency), text);
        widgets::muted(
            ui,
            tf(
                Key::SavOf,
                &[("amount", &cx.money_in(g.target, g.currency))],
            ),
        );
        widgets::progress(ui, ("goal", &g.id), g.progress(), color);
        ui.horizontal(|ui| {
            ui.label(RichText::new(widgets::percent(g.progress())).color(color));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if g.remaining() == 0 {
                    ui.colored_label(
                        theme::palette(ui).income,
                        format!("{}  {}", ph::CHECK_CIRCLE, t(Key::SavReached)),
                    );
                } else {
                    widgets::muted(
                        ui,
                        tf(
                            Key::SavShort,
                            &[("amount", &cx.money_in(g.remaining(), g.currency))],
                        ),
                    );
                }
            });
        });
        if ui
            .button(format!("{}  {}", ph::COINS, t(Key::SavContribute)))
            .clicked()
        {
            cx.emit(Action::ContributeGoal(g.id.clone()));
        }
    });
}
