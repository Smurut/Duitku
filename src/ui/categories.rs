//! Kelola kategori pemasukan dan pengeluaran.

use egui::{pos2, vec2, FontId, Sense, Ui};
use egui_phosphor::regular as ph;

use super::{icons, theme, widgets, Action, PageContext};
use crate::i18n::{t, tf, Key};
use crate::models::TxKind;
use crate::services::ledger::category_usage;

pub fn show(ui: &mut Ui, cx: &mut PageContext) {
    widgets::page_header(ui, t(Key::NavCategories), t(Key::CatSubtitle), |_| {});
    if ui.available_width() >= 700.0 {
        ui.columns(2, |cols| {
            column(&mut cols[0], cx, TxKind::Expense);
            column(&mut cols[1], cx, TxKind::Income);
        });
    } else {
        column(ui, cx, TxKind::Expense);
        column(ui, cx, TxKind::Income);
    }
}

fn column(ui: &mut Ui, cx: &mut PageContext, kind: TxKind) {
    widgets::card(ui, |ui| {
        ui.horizontal(|ui| {
            widgets::card_title(ui, kind.label());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .button(format!("{}  {}", ph::PLUS, t(Key::Add)))
                    .clicked()
                {
                    cx.emit(Action::NewCategory(kind));
                }
            });
        });
        let data = cx.data;
        for c in data.categories.iter().filter(|c| c.kind == kind) {
            let p = theme::palette(ui);
            let used = category_usage(data, &c.id);
            ui.horizontal(|ui| {
                let width = (ui.available_width() - 80.0).max(80.0);
                let (rect, _) = ui.allocate_exact_size(vec2(width, 44.0), Sense::hover());
                let mid = rect.center().y;
                widgets::paint_badge(
                    ui,
                    pos2(rect.left() + 17.0, mid),
                    17.0,
                    icons::glyph(&c.icon),
                    c.color,
                );
                let left = rect.left() + 44.0;
                let text_width = rect.right() - left;
                widgets::paint_text(
                    ui,
                    pos2(left, mid - 8.0),
                    text_width,
                    &c.display_name(),
                    FontId::proportional(14.5),
                    p.text,
                );
                let usage = if used == 0 {
                    t(Key::CatNotUsed).to_owned()
                } else {
                    tf(Key::CountTransactions, &[("count", &used)])
                };
                widgets::paint_text(
                    ui,
                    pos2(left, mid + 10.0),
                    text_width,
                    &usage,
                    FontId::proportional(12.0),
                    p.muted,
                );
                if widgets::icon_button(ui, ph::PENCIL_SIMPLE, t(Key::Edit)).clicked() {
                    cx.emit(Action::EditCategory(c.id.clone()));
                }
                ui.add_enabled_ui(used == 0, |ui| {
                    if widgets::icon_button(ui, ph::TRASH, t(Key::Delete))
                        .on_disabled_hover_text(t(Key::CatDeleteBlocked))
                        .clicked()
                    {
                        cx.emit(Action::DeleteCategory(c.id.clone()));
                    }
                });
            });
        }
    });
}
