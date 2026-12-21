//! Grafik batang (egui_plot) dan donat (digambar langsung).

use egui::{pos2, vec2, Color32, FontId, RichText, Sense, Stroke, Ui};
use egui_plot::{Bar, BarChart, GridMark, Plot};

use super::theme;
use crate::i18n::{t, Key};
use crate::models::Settings;
use crate::services::reports::TrendPoint;
use crate::utils::formatting::{money, money_short_in};

/// Batang pemasukan dan pengeluaran berdampingan.
pub fn income_expense(
    ui: &mut Ui,
    id: &str,
    points: &[TrendPoint],
    settings: &Settings,
    height: f32,
) {
    let p = theme::palette(ui);
    let currency = settings.main_currency;
    let series = |name: &str, offset: f64, color: Color32, pick: fn(&TrendPoint) -> i64| {
        let bars = points
            .iter()
            .enumerate()
            .map(|(i, point)| {
                let value = pick(point);
                Bar::new(i as f64 + offset, value as f64)
                    .width(0.36)
                    .name(format!(
                        "{} · {name}\n{}",
                        point.label,
                        money(value, settings)
                    ))
                    .fill(color)
                    .stroke(Stroke::NONE)
            })
            .collect();
        BarChart::new(bars)
            .name(name)
            .color(color)
            .element_formatter(Box::new(|bar, _| bar.name.clone()))
    };
    let income = series(t(Key::Income), -0.19, p.income, |t| t.totals.income);
    let expense = series(t(Key::Expense), 0.19, p.expense, |t| t.totals.expense);

    let labels: Vec<String> = points.iter().map(|t| t.label.clone()).collect();
    let count = labels.len();
    // Lewati sebagian label bila sumbu terlalu padat.
    let every = ((count as f32 * 46.0) / (ui.available_width() - 70.0).max(100.0))
        .ceil()
        .max(1.0) as usize;
    let max = points
        .iter()
        .map(|t| t.totals.income.max(t.totals.expense))
        .max()
        .unwrap_or(0);

    ui.horizontal(|ui| {
        for (name, color) in [(t(Key::Income), p.income), (t(Key::Expense), p.expense)] {
            let (rect, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
            ui.painter().circle_filled(rect.center(), 5.0, color);
            ui.label(RichText::new(name).small().color(p.muted));
        }
    });
    Plot::new(id)
        .height(height)
        .allow_drag(false)
        .allow_zoom(false)
        .allow_scroll(false)
        .allow_boxed_zoom(false)
        .allow_double_click_reset(false)
        .show_x(false)
        .show_y(false)
        .show_background(false)
        .show_grid([false, true])
        .include_x(-0.6)
        .include_x(count as f64 - 0.4)
        .include_y(0.0)
        .include_y((max as f64 * 1.3).max(1000.0))
        .set_margin_fraction(vec2(0.0, 0.0))
        .y_axis_min_width(52.0)
        .x_grid_spacer(move |_| {
            (0..count)
                .step_by(every)
                .map(|i| GridMark {
                    value: i as f64,
                    step_size: 1.0,
                })
                .collect()
        })
        .x_axis_formatter(move |mark, _| {
            labels
                .get(mark.value.round() as usize)
                .cloned()
                .unwrap_or_default()
        })
        .y_axis_formatter(|mark, _| {
            if mark.value < 0.0 {
                String::new()
            } else {
                money_short_in(mark.value, currency)
            }
        })
        .show(ui, |plot| {
            plot.bar_chart(income);
            plot.bar_chart(expense);
        });
}

pub struct Slice {
    pub label: String,
    pub value: i64,
    pub color: [u8; 3],
}

/// Donat pengeluaran per kategori beserta legendanya.
pub fn donut(ui: &mut Ui, slices: &[Slice], settings: &Settings) {
    let total: i64 = slices.iter().fold(0, |a, s| a.saturating_add(s.value));
    if total <= 0 {
        return;
    }
    let side_by_side = ui.available_width() > 400.0;
    let layout = |ui: &mut Ui| {
        ring(ui, slices, total, settings);
        ui.vertical(|ui| legend(ui, slices, total, settings));
    };
    if side_by_side {
        ui.horizontal(layout);
    } else {
        ui.vertical_centered(|ui| ring(ui, slices, total, settings));
        legend(ui, slices, total, settings);
    }
}

fn ring(ui: &mut Ui, slices: &[Slice], total: i64, settings: &Settings) {
    let p = theme::palette(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(170.0, 170.0), Sense::hover());
    let center = rect.center();
    let radius = 68.0;
    let mut start = -std::f32::consts::FRAC_PI_2;
    let gap = if slices.len() > 1 { 0.018 } else { 0.0 };
    for slice in slices {
        let sweep = (slice.value as f64 / total as f64) as f32 * std::f32::consts::TAU;
        let end = start + (sweep - gap).max(0.004);
        let steps = ((end - start) * 24.0).ceil().max(2.0) as usize;
        let points = (0..=steps)
            .map(|i| {
                let a = start + (end - start) * i as f32 / steps as f32;
                pos2(center.x + radius * a.cos(), center.y + radius * a.sin())
            })
            .collect();
        let color = Color32::from_rgb(slice.color[0], slice.color[1], slice.color[2]);
        ui.painter()
            .add(egui::Shape::line(points, Stroke::new(22.0_f32, color)));
        start += sweep;
    }
    let painter = ui.painter();
    painter.text(
        center - vec2(0.0, 10.0),
        egui::Align2::CENTER_CENTER,
        t(Key::Total),
        FontId::proportional(12.0),
        p.muted,
    );
    let text = format!(
        "{}{}",
        match settings.currency_style {
            crate::models::CurrencyStyle::Code => format!("{} ", settings.main_currency.code()),
            _ => settings.main_currency.symbol().to_owned(),
        },
        money_short_in(total as f64, settings.main_currency)
    );
    painter.text(
        center + vec2(0.0, 9.0),
        egui::Align2::CENTER_CENTER,
        text,
        FontId::new(17.0, theme::bold()),
        p.text,
    );
}

fn legend(ui: &mut Ui, slices: &[Slice], total: i64, settings: &Settings) {
    let p = theme::palette(ui);
    for slice in slices {
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
        let color = Color32::from_rgb(slice.color[0], slice.color[1], slice.color[2]);
        ui.painter()
            .circle_filled(pos2(rect.left() + 6.0, rect.center().y), 5.0, color);
        let share = format!("{:.0}%", slice.value as f64 * 100.0 / total as f64);
        super::widgets::paint_text(
            ui,
            pos2(rect.left() + 18.0, rect.center().y),
            rect.width() - 62.0,
            &slice.label,
            FontId::proportional(13.5),
            p.text,
        );
        ui.painter().text(
            pos2(rect.right(), rect.center().y),
            egui::Align2::RIGHT_CENTER,
            share,
            FontId::proportional(13.0),
            p.muted,
        );
        response.on_hover_text(
            RichText::new(format!("{}: {}", slice.label, money(slice.value, settings))).size(13.0),
        );
    }
}
