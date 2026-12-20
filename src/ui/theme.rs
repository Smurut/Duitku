//! Warna, tipografi, dan gaya untuk tema gelap dan terang.

use egui::{Color32, FontData, FontDefinitions, FontFamily, FontId, Rounding, Stroke, TextStyle};

use crate::models::{Settings, ThemeChoice};

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub background: Color32,
    pub sidebar: Color32,
    pub card: Color32,
    pub raised: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub income: Color32,
    pub expense: Color32,
    pub warning: Color32,
}

const DARK: Palette = Palette {
    dark: true,
    background: Color32::from_rgb(14, 18, 27),
    sidebar: Color32::from_rgb(18, 23, 36),
    card: Color32::from_rgb(24, 31, 47),
    raised: Color32::from_rgb(33, 42, 62),
    border: Color32::from_rgb(40, 50, 73),
    text: Color32::from_rgb(230, 234, 242),
    muted: Color32::from_rgb(143, 154, 178),
    accent: Color32::from_rgb(59, 130, 246),
    income: Color32::from_rgb(52, 199, 123),
    expense: Color32::from_rgb(242, 100, 100),
    warning: Color32::from_rgb(240, 176, 48),
};

const LIGHT: Palette = Palette {
    dark: false,
    background: Color32::from_rgb(243, 245, 250),
    sidebar: Color32::from_rgb(255, 255, 255),
    card: Color32::from_rgb(255, 255, 255),
    raised: Color32::from_rgb(235, 239, 247),
    border: Color32::from_rgb(220, 226, 237),
    text: Color32::from_rgb(27, 34, 51),
    muted: Color32::from_rgb(94, 104, 126),
    accent: Color32::from_rgb(37, 99, 235),
    income: Color32::from_rgb(18, 140, 82),
    expense: Color32::from_rgb(207, 52, 52),
    warning: Color32::from_rgb(183, 121, 0),
};

pub fn palette(ui: &egui::Ui) -> Palette {
    if ui.visuals().dark_mode {
        DARK
    } else {
        LIGHT
    }
}

pub fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

/// Pasang ikon Phosphor; di Windows gunakan Segoe UI bila tersedia.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);

    let windows_fonts =
        std::env::var_os("WINDIR").map(|w| std::path::PathBuf::from(w).join("Fonts"));
    let mut load = |name: &str, file: &str| -> bool {
        let Some(bytes) = windows_fonts
            .as_ref()
            .and_then(|dir| std::fs::read(dir.join(file)).ok())
        else {
            return false;
        };
        fonts
            .font_data
            .insert(name.to_owned(), FontData::from_owned(bytes));
        true
    };
    let regular = load("segoe", "segoeui.ttf");
    let semibold = load("segoe-semibold", "seguisb.ttf");

    let proportional = fonts.families.entry(FontFamily::Proportional).or_default();
    if regular {
        proportional.insert(0, "segoe".to_owned());
    }
    let mut heavy = proportional.clone();
    if semibold {
        heavy.insert(0, "segoe-semibold".to_owned());
    }
    fonts.families.insert(bold(), heavy);
    ctx.set_fonts(fonts);
}

pub fn apply(ctx: &egui::Context, settings: &Settings) {
    let (theme, p) = match settings.theme {
        ThemeChoice::Dark => (egui::Theme::Dark, DARK),
        ThemeChoice::Light => (egui::Theme::Light, LIGHT),
    };
    ctx.set_theme(theme);
    ctx.set_zoom_factor(settings.ui_scale.clamp(0.8, 1.5));

    let mut style = (*ctx.style()).clone();
    let mut v = if p.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.panel_fill = p.background;
    v.window_fill = p.card;
    v.window_stroke = Stroke::new(1.0_f32, p.border);
    v.window_rounding = Rounding::same(14.0);
    v.menu_rounding = Rounding::same(10.0);
    v.extreme_bg_color = if p.dark {
        p.background
    } else {
        Color32::from_rgb(248, 249, 252)
    };
    v.faint_bg_color = p.raised;
    v.hyperlink_color = p.accent;
    v.selection.bg_fill = p.accent.gamma_multiply(if p.dark { 0.55 } else { 0.28 });
    v.selection.stroke = Stroke::new(1.0_f32, if p.dark { Color32::WHITE } else { p.accent });
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
    for (state, fill, line) in [
        (&mut v.widgets.inactive, p.raised, p.border),
        (&mut v.widgets.hovered, p.raised, p.accent),
        (&mut v.widgets.active, p.border, p.accent),
        (&mut v.widgets.open, p.raised, p.accent),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::new(1.0_f32, line);
        state.fg_stroke = Stroke::new(1.0_f32, p.text);
        state.rounding = Rounding::same(8.0);
        state.expansion = 0.0;
    }
    style.visuals = v;

    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    style.spacing.interact_size.y = 30.0;
    style.spacing.combo_width = 160.0;
    style.spacing.scroll = egui::style::ScrollStyle::thin();
    style.animation_time = if settings.animations { 0.12 } else { 0.0 };
    style.interaction.selectable_labels = false;
    style.text_styles = [
        (
            TextStyle::Small,
            FontId::new(12.0, FontFamily::Proportional),
        ),
        (TextStyle::Body, FontId::new(14.5, FontFamily::Proportional)),
        (
            TextStyle::Button,
            FontId::new(14.5, FontFamily::Proportional),
        ),
        (
            TextStyle::Monospace,
            FontId::new(13.0, FontFamily::Monospace),
        ),
        (TextStyle::Heading, FontId::new(24.0, bold())),
    ]
    .into();
    ctx.set_style(style);
}
