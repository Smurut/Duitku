//! Halaman daftar transaksi: pencarian, filter, urutan.

use chrono::NaiveDate;
use egui::{pos2, vec2, Align2, FontId, Rect, Sense, Ui};
use egui_phosphor::regular as ph;

use super::{icons, theme, widgets, Action, PageContext};
use crate::currency::Bag;
use crate::i18n::{t, tf, Key};
use crate::models::{Transaction, TxKind};
use crate::services::ledger::find_category;
use crate::services::reports::{self, Filter, SortOrder};
use crate::utils::formatting::date_short;

#[derive(Default)]
pub struct TransactionsState {
    pub filter: Filter,
    use_from: bool,
    use_to: bool,
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
}

pub fn show(ui: &mut Ui, cx: &mut PageContext, state: &mut TransactionsState) {
    widgets::page_header(ui, t(Key::NavTransactions), t(Key::TxSubtitle), |ui| {
        if widgets::primary_button(ui, &format!("{}  {}", ph::PLUS, t(Key::Expense))).clicked() {
            cx.emit(Action::NewTransaction(TxKind::Expense));
        }
        if ui
            .button(format!("{}  {}", ph::PLUS, t(Key::Income)))
            .clicked()
        {
            cx.emit(Action::NewTransaction(TxKind::Income));
        }
    });

    filters(ui, cx, state);
    state.filter.from = state.use_from.then_some(state.from).flatten();
    state.filter.to = state.use_to.then_some(state.to).flatten();

    let list = reports::query(&cx.data.transactions, &state.filter, &cx.conv());
    let range_error = matches!((state.filter.from, state.filter.to), (Some(a), Some(b)) if a > b);

    ui.horizontal_wrapped(|ui| {
        let (mut income_bag, mut expense_bag) = (Bag::default(), Bag::default());
        for t in &list {
            match t.kind {
                TxKind::Income => income_bag.add(t.currency, t.amount),
                TxKind::Expense => expense_bag.add(t.currency, t.amount),
            }
        }
        let conv = cx.conv();
        let income = conv.total_main(&income_bag).0;
        let expense = conv.total_main(&expense_bag).0;
        widgets::muted(
            ui,
            tf(
                Key::TxSummary,
                &[
                    ("count", &list.len()),
                    ("income", &cx.money(income)),
                    ("expense", &cx.money(expense)),
                ],
            ),
        );
        if range_error {
            ui.colored_label(theme::palette(ui).expense, t(Key::TxRangeError));
        }
        if !list.is_empty()
            && ui
                .small_button(format!("{}  {}", ph::DOWNLOAD_SIMPLE, t(Key::ExportCsv)))
                .clicked()
        {
            cx.emit(Action::ExportCsv {
                ids: list.iter().map(|t| t.id.clone()).collect(),
                file_name: tf(
                    Key::FileTransactions,
                    &[("date", &cx.today.format("%Y%m%d"))],
                ),
            });
        }
    });

    widgets::card(ui, |ui| {
        if cx.data.transactions.is_empty() {
            widgets::empty_state(ui, ph::RECEIPT, t(Key::TxEmptyTitle), t(Key::TxEmptyText));
        } else if list.is_empty() {
            widgets::empty_state(
                ui,
                ph::MAGNIFYING_GLASS,
                t(Key::TxNoMatchTitle),
                t(Key::TxNoMatchText),
            );
        } else {
            let height = row_height(cx);
            // Hanya baris yang terlihat yang digambar, ringan untuk ribuan data.
            egui::ScrollArea::vertical()
                .id_salt("tx_list")
                .auto_shrink([false, false])
                .show_rows(ui, height, list.len(), |ui, range| {
                    for t in &list[range] {
                        row(ui, cx, t, true);
                    }
                });
        }
    });
}

fn filters(ui: &mut Ui, cx: &PageContext, state: &mut TransactionsState) {
    let today = cx.today;
    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut state.filter.search)
                .hint_text(format!(
                    "{}  {}",
                    ph::MAGNIFYING_GLASS,
                    t(Key::TxSearchHint)
                ))
                .margin(vec2(10.0, 6.0))
                .desired_width(220.0),
        );
        let kind_label = state
            .filter
            .kind
            .map_or(t(Key::FilterAllKinds), TxKind::label);
        egui::ComboBox::from_id_salt("filter_kind")
            .selected_text(kind_label)
            .width(130.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut state.filter.kind, None, t(Key::FilterAllKinds));
                for k in [TxKind::Income, TxKind::Expense] {
                    ui.selectable_value(&mut state.filter.kind, Some(k), k.label());
                }
            });
        // Kategori yang tidak cocok dengan jenis terpilih (atau sudah dihapus) direset.
        if let Some(id) = &state.filter.category_id {
            let valid = find_category(cx.data, id)
                .is_some_and(|c| state.filter.kind.is_none_or(|k| k == c.kind));
            if !valid {
                state.filter.category_id = None;
            }
        }
        let category_label = state
            .filter
            .category_id
            .as_ref()
            .and_then(|id| find_category(cx.data, id))
            .map_or_else(
                || t(Key::FilterAllCategories).to_owned(),
                |c| c.display_name().into_owned(),
            );
        egui::ComboBox::from_id_salt("filter_category")
            .selected_text(category_label)
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    &mut state.filter.category_id,
                    None,
                    t(Key::FilterAllCategories),
                );
                for c in &cx.data.categories {
                    if state.filter.kind.is_none_or(|k| k == c.kind) {
                        let suffix = if state.filter.kind.is_none() {
                            format!(" ({})", c.kind.label().to_lowercase())
                        } else {
                            String::new()
                        };
                        ui.selectable_value(
                            &mut state.filter.category_id,
                            Some(c.id.clone()),
                            format!("{}  {}{suffix}", icons::glyph(&c.icon), c.display_name()),
                        );
                    }
                }
            });
        egui::ComboBox::from_id_salt("sort")
            .selected_text(state.filter.sort.label())
            .width(150.0)
            .show_ui(ui, |ui| {
                for s in SortOrder::ALL {
                    ui.selectable_value(&mut state.filter.sort, s, s.label());
                }
            });
    });
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut state.use_from, t(Key::FilterFrom));
        if state.use_from {
            let from = state
                .from
                .get_or_insert_with(|| reports::month_range(today).start);
            widgets::date_picker(ui, "filter_from", from);
        }
        ui.checkbox(&mut state.use_to, t(Key::FilterTo));
        if state.use_to {
            widgets::date_picker(ui, "filter_to", state.to.get_or_insert(today));
        }
        let active = !state.filter.search.is_empty()
            || state.filter.kind.is_some()
            || state.filter.category_id.is_some()
            || state.use_from
            || state.use_to;
        if active
            && ui
                .button(format!("{}  {}", ph::X, t(Key::FilterClear)))
                .clicked()
        {
            let sort = state.filter.sort;
            *state = TransactionsState::default();
            state.filter.sort = sort;
        }
    });
}

pub fn row_height(cx: &PageContext) -> f32 {
    if cx.data.settings.compact_rows {
        40.0
    } else {
        54.0
    }
}

/// Satu baris transaksi. Klik untuk detail; tombol edit/hapus bila `editable`.
pub fn row(ui: &mut Ui, cx: &mut PageContext, tx: &Transaction, editable: bool) {
    let p = theme::palette(ui);
    let height = row_height(cx);
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    if !ui.is_rect_visible(rect) {
        return;
    }
    if response.hovered() {
        ui.painter().rect_filled(rect, 8.0, p.raised);
    }
    let category = find_category(cx.data, &tx.category_id);
    let (icon, color, category_name) =
        category.map_or((ph::TAG, [140, 150, 170], "?".to_owned()), |c| {
            (
                icons::glyph(&c.icon),
                c.color,
                c.display_name().into_owned(),
            )
        });
    let mid = rect.center().y;
    let radius = (height * 0.34).min(17.0);
    widgets::paint_badge(
        ui,
        pos2(rect.left() + 8.0 + radius, mid),
        radius,
        icon,
        color,
    );

    let buttons = if editable { 64.0 } else { 0.0 };
    let amount_width = 140.0_f32.min(rect.width() * 0.34);
    let amount_right = rect.right() - buttons - 8.0;
    let text_left = rect.left() + 18.0 + radius * 2.0;
    let available = amount_right - amount_width - text_left - 8.0;
    // Kolom metode pembayaran hanya muncul bila cukup lebar.
    let wide = available > 420.0;
    let name_width = if wide { available - 150.0 } else { available };
    let date = date_short(tx.date);
    let body = FontId::proportional(14.5);
    let small = FontId::proportional(12.0);
    let sub = format!("{category_name} · {date}");
    if cx.data.settings.compact_rows {
        widgets::paint_text(
            ui,
            pos2(text_left, mid),
            name_width * 0.55,
            &tx.name,
            body,
            p.text,
        );
        widgets::paint_text(
            ui,
            pos2(text_left + name_width * 0.58, mid),
            name_width * 0.42,
            &sub,
            small.clone(),
            p.muted,
        );
    } else {
        widgets::paint_text(
            ui,
            pos2(text_left, mid - 9.0),
            name_width,
            &tx.name,
            body,
            p.text,
        );
        widgets::paint_text(
            ui,
            pos2(text_left, mid + 11.0),
            name_width,
            &sub,
            small.clone(),
            p.muted,
        );
    }
    if wide {
        widgets::paint_text(
            ui,
            pos2(text_left + name_width + 12.0, mid),
            130.0,
            tx.method.label(),
            small,
            p.muted,
        );
    }

    let (sign, amount_color) = match tx.kind {
        TxKind::Income => ("+", p.income),
        TxKind::Expense => ("-", p.expense),
    };
    let (shown, hint) = cx.money_with_hint(tx.amount, tx.currency);
    let amount = format!("{sign}{shown}");
    let mut size = 14.5;
    while size > 9.0
        && ui.fonts(|f| {
            f.layout_no_wrap(
                amount.clone(),
                FontId::new(size, theme::bold()),
                amount_color,
            )
            .size()
            .x
        }) > amount_width
    {
        size -= 0.5;
    }
    ui.painter().text(
        pos2(amount_right, mid),
        Align2::RIGHT_CENTER,
        amount,
        FontId::new(size, theme::bold()),
        amount_color,
    );

    // Transaksi dalam mata uang lain: perkiraan di mata uang utama muncul saat disorot.
    let response = match hint {
        Some(hint) => response.on_hover_text(hint),
        None => response,
    };
    let mut handled = false;
    if editable {
        let area = Rect::from_min_size(
            pos2(rect.right() - buttons, mid - 14.0),
            vec2(buttons, 28.0),
        );
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(area)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        child.spacing_mut().item_spacing.x = 4.0;
        if widgets::icon_button(&mut child, ph::PENCIL_SIMPLE, t(Key::Edit)).clicked() {
            cx.emit(Action::EditTransaction(tx.id.clone()));
            handled = true;
        }
        if widgets::icon_button(&mut child, ph::TRASH, t(Key::Delete)).clicked() {
            cx.emit(Action::DeleteTransaction(tx.id.clone()));
            handled = true;
        }
    }
    if !handled
        && response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
    {
        cx.emit(Action::ViewTransaction(tx.id.clone()));
    }
}
