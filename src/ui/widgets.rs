//! Komponen yang dipakai bersama oleh banyak halaman.

use chrono::NaiveDate;
use egui::{
    pos2, vec2, Align, Align2, Color32, FontId, Layout, Rect, Response, RichText, Rounding, Sense,
    Stroke, Ui,
};
use egui_phosphor::regular as ph;

use super::{icons, theme};
use crate::i18n::{t, Key};
use crate::services::reports::BudgetLevel;

/// Kartu selebar ruang yang tersedia.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = theme::palette(ui);
    egui::Frame::none()
        .fill(p.card)
        .stroke(Stroke::new(1.0_f32, p.border))
        .rounding(Rounding::same(14.0))
        .inner_margin(16.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

pub fn card_title(ui: &mut Ui, title: &str) {
    ui.label(RichText::new(title).font(FontId::new(16.0, theme::bold())));
    ui.add_space(4.0);
}

pub fn muted(ui: &mut Ui, text: impl Into<String>) -> Response {
    let color = theme::palette(ui).muted;
    ui.label(RichText::new(text).color(color))
}

pub fn page_header(ui: &mut Ui, title: &str, subtitle: &str, actions: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.heading(title);
            muted(ui, subtitle);
        });
        // Tombol pindah ke baris sendiri bila jendela sempit.
        if ui.available_width() >= 330.0 {
            ui.with_layout(Layout::right_to_left(Align::Center), actions);
        } else {
            ui.vertical(|ui| ui.horizontal_wrapped(actions));
        }
    });
    ui.add_space(10.0);
}

pub fn primary_button(ui: &mut Ui, text: &str) -> Response {
    let p = theme::palette(ui);
    ui.add(egui::Button::new(RichText::new(text).color(Color32::WHITE)).fill(p.accent))
}

pub fn danger_button(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).color(Color32::WHITE))
            .fill(Color32::from_rgb(200, 55, 60)),
    )
}

pub fn icon_button(ui: &mut Ui, icon: &str, tooltip: &str) -> Response {
    ui.add(
        egui::Button::new(icon)
            .frame(false)
            .min_size(vec2(28.0, 28.0)),
    )
    .on_hover_text(tooltip)
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Lingkaran berwarna berisi ikon.
pub fn paint_badge(ui: &Ui, center: egui::Pos2, radius: f32, icon: &str, color: [u8; 3]) {
    let c = Color32::from_rgb(color[0], color[1], color[2]);
    ui.painter()
        .circle_filled(center, radius, c.gamma_multiply(0.18));
    ui.painter().text(
        center,
        Align2::CENTER_CENTER,
        icon,
        FontId::proportional(radius * 1.15),
        c,
    );
}

pub fn badge(ui: &mut Ui, size: f32, icon_key: &str, color: [u8; 3]) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    paint_badge(ui, rect.center(), size / 2.0, icons::glyph(icon_key), color);
}

/// Teks satu baris yang dipotong dengan "…" bila melebihi `width`.
pub fn paint_text(
    ui: &Ui,
    left_center: egui::Pos2,
    width: f32,
    text: &str,
    font: FontId,
    color: Color32,
) {
    let mut job = egui::text::LayoutJob::single_section(
        text.replace('\n', " "),
        egui::TextFormat::simple(font, color),
    );
    job.wrap.max_width = width.max(0.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = ui.fonts(|f| f.layout_job(job));
    let pos = pos2(left_center.x, left_center.y - galley.size().y / 2.0);
    ui.painter().galley(pos, galley, color);
}

/// Angka besar yang mengecil otomatis agar selalu muat.
pub fn big_number(ui: &mut Ui, text: &str, color: Color32) {
    let width = ui.available_width();
    let mut size = 26.0;
    loop {
        let font = FontId::new(size, theme::bold());
        let w = ui.fonts(|f| {
            f.layout_no_wrap(text.to_owned(), font.clone(), color)
                .size()
                .x
        });
        if w <= width || size <= 14.0 {
            ui.label(RichText::new(text).font(font).color(color));
            return;
        }
        size -= 1.0;
    }
}

pub fn stat_card(ui: &mut Ui, icon: &str, title: &str, value: &str, color: Color32, hint: &str) {
    card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(icon).size(18.0).color(color));
            ui.add(
                egui::Label::new(RichText::new(title).color(theme::palette(ui).muted)).truncate(),
            );
        });
        let text_color = theme::palette(ui).text;
        big_number(ui, value, text_color);
        ui.add(
            egui::Label::new(RichText::new(hint).small().color(theme::palette(ui).muted))
                .truncate(),
        );
    });
}

pub fn level_color(ui: &Ui, level: BudgetLevel) -> Color32 {
    let p = theme::palette(ui);
    match level {
        BudgetLevel::Normal => p.accent,
        BudgetLevel::Warning => p.warning,
        BudgetLevel::Over => p.expense,
    }
}

/// Progress bar membulat; terisi dengan animasi ringan.
pub fn progress(ui: &mut Ui, id: impl std::hash::Hash, ratio: f32, color: Color32) {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
    let p = theme::palette(ui);
    ui.painter().rect_filled(rect, 4.5, p.raised);
    let time = ui.style().animation_time * 3.0;
    let shown =
        ui.ctx()
            .animate_value_with_time(ui.make_persistent_id(id), ratio.clamp(0.0, 1.0), time);
    if shown > 0.0 {
        let width = (rect.width() * shown).max(rect.height());
        let fill = Rect::from_min_size(rect.min, vec2(width, rect.height()));
        ui.painter().rect_filled(fill, 4.5, color);
    }
    response.on_hover_text(format!("{:.0}%", ratio * 100.0));
}

pub fn percent(ratio: f32) -> String {
    // Dibulatkan ke bawah agar 99,9% tidak tampil sebagai 100%.
    format!("{:.0}%", (ratio * 100.0 + 0.001).floor())
}

pub fn empty_state(ui: &mut Ui, icon: &str, title: &str, message: &str) {
    let p = theme::palette(ui);
    ui.vertical_centered(|ui| {
        ui.add_space(18.0);
        let (rect, _) = ui.allocate_exact_size(vec2(72.0, 72.0), Sense::hover());
        ui.painter()
            .circle_filled(rect.center(), 36.0, p.accent.gamma_multiply(0.14));
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            icon,
            FontId::proportional(34.0),
            p.accent,
        );
        ui.add_space(6.0);
        ui.label(RichText::new(title).font(FontId::new(17.0, theme::bold())));
        ui.label(RichText::new(message).color(p.muted));
        ui.add_space(12.0);
    });
}

/// Pemilih periode: tombol mundur, judul, tombol maju. Mengembalikan -1, 0, atau 1.
pub fn stepper(ui: &mut Ui, title: &str) -> i32 {
    let mut step = 0;
    ui.horizontal(|ui| {
        if ui
            .button(ph::CARET_LEFT)
            .on_hover_text(t(Key::Previous))
            .clicked()
        {
            step = -1;
        }
        let width = 220.0_f32.min(ui.available_width() - 60.0);
        ui.allocate_ui_with_layout(
            vec2(width, 30.0),
            Layout::centered_and_justified(egui::Direction::LeftToRight),
            |ui| ui.label(RichText::new(title).font(FontId::new(15.0, theme::bold()))),
        );
        if ui
            .button(ph::CARET_RIGHT)
            .on_hover_text(t(Key::Next))
            .clicked()
        {
            step = 1;
        }
    });
    step
}

/// Pemilih tanggal buatan sendiri (tombol + popup kalender). Dipakai menggantikan
/// `egui_extras::DatePickerButton` karena teks bawaannya tertanam dalam bahasa Inggris.
pub fn date_picker(ui: &mut Ui, id: &str, date: &mut NaiveDate) {
    use chrono::Datelike;

    use crate::services::reports::{month_range, Period};
    use crate::utils::formatting::{month_name, weekday_name};

    let popup_id = ui.make_persistent_id(("date_picker", id));
    let shown_id = popup_id.with("shown_month");
    let first_of_month = |d: NaiveDate| d.with_day(1).unwrap_or(d);

    let button = ui.button(format!(
        "{}  {}",
        date.format("%d-%m-%Y"),
        ph::CALENDAR_BLANK
    ));
    if button.clicked() {
        ui.data_mut(|d| d.insert_temp(shown_id, first_of_month(*date)));
        ui.memory_mut(|m| m.toggle_popup(popup_id));
    }
    egui::popup_below_widget(
        ui,
        popup_id,
        &button,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            ui.set_min_width(252.0);
            let p = theme::palette(ui);
            let today = chrono::Local::now().date_naive();
            let mut shown: NaiveDate = ui
                .data(|d| d.get_temp(shown_id))
                .unwrap_or_else(|| first_of_month(*date));

            ui.horizontal(|ui| {
                if ui
                    .button(ph::CARET_LEFT)
                    .on_hover_text(t(Key::Previous))
                    .clicked()
                {
                    shown = first_of_month(Period::Monthly.shift(shown, -1));
                }
                let width = (ui.available_width() - 40.0).max(80.0);
                ui.allocate_ui_with_layout(
                    vec2(width, 28.0),
                    Layout::centered_and_justified(egui::Direction::LeftToRight),
                    |ui| {
                        let title = format!("{} {}", month_name(shown.month()), shown.year());
                        ui.label(RichText::new(title).font(FontId::new(15.0, theme::bold())))
                    },
                );
                if ui
                    .button(ph::CARET_RIGHT)
                    .on_hover_text(t(Key::Next))
                    .clicked()
                {
                    shown = first_of_month(Period::Monthly.shift(shown, 1));
                }
            });
            ui.add_space(4.0);

            let offset = shown.weekday().num_days_from_monday() as usize;
            let days_in_month = month_range(shown).end.day() as usize;
            egui::Grid::new(popup_id.with("grid"))
                .spacing(vec2(2.0, 2.0))
                .show(ui, |ui| {
                    for weekday in 0..7 {
                        let name: String = weekday_name(weekday).chars().take(3).collect();
                        ui.add_sized(
                            [32.0, 20.0],
                            egui::Label::new(RichText::new(name).small().color(p.muted)),
                        );
                    }
                    ui.end_row();
                    for cell in 0..42usize {
                        let day = (cell + 1)
                            .checked_sub(offset)
                            .filter(|d| (1..=days_in_month).contains(d));
                        match day {
                            Some(day) => {
                                let value = shown.with_day(day as u32).unwrap_or(shown);
                                let mut text = RichText::new(day.to_string());
                                if value == today {
                                    text =
                                        text.color(p.accent).font(FontId::new(14.5, theme::bold()));
                                }
                                let cell_button = egui::SelectableLabel::new(value == *date, text);
                                if ui.add_sized([32.0, 26.0], cell_button).clicked() {
                                    *date = value;
                                    ui.memory_mut(|m| m.close_popup());
                                }
                            }
                            None => {
                                ui.allocate_space(vec2(32.0, 26.0));
                            }
                        }
                        if cell % 7 == 6 {
                            ui.end_row();
                            if cell + 1 - offset >= days_in_month {
                                break;
                            }
                        }
                    }
                });
            ui.add_space(4.0);
            if ui.button(t(Key::Today)).clicked() {
                *date = today;
                ui.memory_mut(|m| m.close_popup());
            }
            ui.data_mut(|d| d.insert_temp(shown_id, shown));
        },
    );
}

pub fn color_picker(ui: &mut Ui, selected: &mut [u8; 3]) {
    let p = theme::palette(ui);
    ui.horizontal_wrapped(|ui| {
        for color in icons::COLORS {
            let (rect, response) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
            let c = Color32::from_rgb(color[0], color[1], color[2]);
            ui.painter().circle_filled(rect.center(), 9.0, c);
            if *selected == color {
                ui.painter()
                    .circle_stroke(rect.center(), 11.5, Stroke::new(2.0_f32, p.text));
            }
            if response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                *selected = color;
            }
        }
    });
}

pub fn icon_picker(ui: &mut Ui, selected: &mut String) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        for (key, glyph) in icons::CHOICES {
            let button =
                egui::SelectableLabel::new(selected == key, RichText::new(glyph).size(18.0));
            if ui.add_sized([32.0, 32.0], button).clicked() {
                *selected = key.to_owned();
            }
        }
    });
}

/// Bagi item ke dalam kolom sesuai lebar; `min_width` = lebar minimum per kolom.
pub fn grid<T>(
    ui: &mut Ui,
    items: &[T],
    min_width: f32,
    max_columns: usize,
    mut add: impl FnMut(&mut Ui, &T),
) {
    let columns = ((ui.available_width() / min_width) as usize).clamp(1, max_columns);
    for row in items.chunks(columns) {
        ui.columns(columns, |cols| {
            for (col, item) in cols.iter_mut().zip(row) {
                add(col, item);
            }
        });
        ui.add_space(2.0);
    }
}
