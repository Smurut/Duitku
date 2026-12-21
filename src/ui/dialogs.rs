//! Formulir dan konfirmasi dalam bentuk dialog modal.

use chrono::NaiveDate;
use egui::{Align, Context, Id, Layout, Order, RichText, Sense, Ui};

use super::{icons, theme, widgets};
use crate::currency::Currency;
use crate::i18n::{t, tf, Key};
use crate::models::{AppData, Category, PaymentMethod, SavingsGoal, Transaction, TxKind};
use crate::services::ledger::{self, find_category};
use crate::utils::formatting::{date_long, money_in, month_name, parse_amount, plain_amount};

pub struct TxForm {
    /// None = transaksi baru.
    pub id: Option<String>,
    pub kind: TxKind,
    pub name: String,
    pub amount: String,
    pub currency: Currency,
    pub category_id: String,
    pub date: NaiveDate,
    pub method: PaymentMethod,
    pub description: String,
    pub note: String,
}

impl TxForm {
    pub fn new(data: &AppData, kind: TxKind, today: NaiveDate) -> Self {
        Self {
            id: None,
            kind,
            name: String::new(),
            amount: String::new(),
            currency: data.settings.main_currency,
            category_id: first_category(data, kind),
            date: today,
            method: PaymentMethod::default(),
            description: String::new(),
            note: String::new(),
        }
    }

    pub fn edit(t: &Transaction) -> Self {
        Self {
            id: Some(t.id.clone()),
            kind: t.kind,
            name: t.name.clone(),
            amount: plain_amount(t.amount, t.currency),
            currency: t.currency,
            category_id: t.category_id.clone(),
            date: t.date,
            method: t.method,
            description: t.description.clone(),
            note: t.note.clone(),
        }
    }

    fn build(&self) -> Result<Transaction, String> {
        if self.name.trim().is_empty() {
            return Err(tf(Key::ErrEmpty, &[("what", &t(Key::FldTxName))]));
        }
        Ok(Transaction {
            id: self.id.clone().unwrap_or_else(ledger::new_id),
            name: self.name.clone(),
            amount: parse_amount(&self.amount, self.currency)?,
            currency: self.currency,
            kind: self.kind,
            category_id: self.category_id.clone(),
            date: self.date,
            method: self.method,
            description: self.description.clone(),
            note: self.note.clone(),
        })
    }
}

fn first_category(data: &AppData, kind: TxKind) -> String {
    data.categories
        .iter()
        .find(|c| c.kind == kind)
        .map(|c| c.id.clone())
        .unwrap_or_default()
}

pub struct CategoryForm {
    pub id: Option<String>,
    pub kind: TxKind,
    pub name: String,
    pub icon: String,
    pub color: [u8; 3],
}

pub struct BudgetForm {
    pub month: NaiveDate,
    pub category_id: String,
    pub limit: String,
    /// Mata uang anggaran; dikunci setelah anggaran dibuat.
    pub currency: Currency,
    pub editing: bool,
}

pub struct GoalForm {
    pub id: Option<String>,
    pub name: String,
    pub target: String,
    pub saved: String,
    /// Mata uang target; dikunci setelah target dibuat.
    pub currency: Currency,
    pub icon: String,
    pub color: [u8; 3],
}

pub struct ContributionForm {
    pub goal_id: String,
    pub amount: String,
    pub withdraw: bool,
}

/// Tindakan yang perlu dikonfirmasi dulu.
pub enum Confirmed {
    DeleteTransaction(String),
    DeleteCategory(String),
    DeleteBudget { month: String, category_id: String },
    DeleteGoal(String),
    Restore(Box<AppData>),
    Reset,
}

pub struct Confirm {
    pub title: String,
    pub message: String,
    pub button: &'static str,
    /// Bila diisi, pengguna harus mengetik kata ini.
    pub type_to_confirm: Option<&'static str>,
    pub typed: String,
    pub action: Confirmed,
}

pub enum Dialog {
    Transaction(TxForm),
    Detail(String),
    Category(CategoryForm),
    Budget(BudgetForm),
    Goal(GoalForm),
    Contribution(ContributionForm),
    Confirm(Confirm),
}

/// Perubahan data hasil formulir; dijalankan oleh aplikasi.
pub enum Submit {
    Transaction(Transaction),
    Category(Category),
    Budget {
        month: String,
        category_id: String,
        limit: i64,
        currency: Currency,
    },
    Goal(SavingsGoal),
    Contribution {
        goal_id: String,
        delta: i64,
    },
    Confirmed,
    EditTransaction(String),
    DeleteTransaction(String),
}

pub enum Outcome {
    Keep,
    Close,
    Submit(Submit),
}

/// Latar gelap + kotak dialog di tengah.
fn modal<R>(ctx: &Context, width: f32, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    let screen = ctx.screen_rect();
    egui::Area::new(Id::new("modal_dim"))
        .order(Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            ui.allocate_response(screen.size(), Sense::click_and_drag());
            ui.painter()
                .rect_filled(screen, 0.0, egui::Color32::from_black_alpha(140));
        });
    // Posisi dihitung dari tinggi dialog pada frame sebelumnya agar terpusat
    // tanpa membatasi tinggi yang tersedia bagi isi dialog.
    let width = width.min(screen.width() - 60.0);
    let height_id = Id::new("modal_height");
    let last_height: f32 = ctx.data(|d| d.get_temp(height_id)).unwrap_or(0.0);
    let pos = egui::pos2(
        screen.center().x - (width + 40.0) / 2.0,
        ((screen.height() - last_height) / 2.0).max(20.0),
    );
    let shown = egui::Area::new(Id::new("modal_box"))
        .order(Order::Middle)
        .fixed_pos(pos)
        .constrain(false)
        .show(ctx, |ui| {
            egui::Frame::window(ui.style())
                .inner_margin(20.0)
                .show(ui, |ui| {
                    ui.set_width(width);
                    // Tinggi pasti = tinggi isi pada frame lalu (dibatasi tinggi layar).
                    let limit = (screen.height() - 100.0).max(200.0);
                    let content_id = Id::new("modal_content_height");
                    let wanted: f32 = ctx
                        .data(|d| d.get_temp(content_id))
                        .unwrap_or(limit)
                        .clamp(60.0, limit);
                    let out = egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .min_scrolled_height(wanted)
                        .max_height(wanted)
                        .show(ui, add);
                    let measured = out.content_size.y.min(limit);
                    if (measured - wanted).abs() > 1.0 {
                        ctx.data_mut(|d| d.insert_temp(content_id, measured));
                        ctx.request_repaint();
                    }
                    out.inner
                })
                .inner
        });
    let height = shown.response.rect.height();
    if (height - last_height).abs() > 1.0 {
        ctx.data_mut(|d| d.insert_temp(height_id, height));
        ctx.request_repaint();
    }
    ctx.move_to_top(shown.response.layer_id);
    Some(shown.inner)
}

fn title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(egui::FontId::new(19.0, theme::bold())));
    ui.add_space(6.0);
}

fn field(ui: &mut Ui, label: &str) {
    widgets::muted(ui, label);
}

fn text_input(ui: &mut Ui, value: &mut String, hint: &str, limit: usize) -> egui::Response {
    ui.add(
        egui::TextEdit::singleline(value)
            .hint_text(hint)
            .char_limit(limit)
            .margin(egui::vec2(10.0, 7.0))
            .desired_width(f32::INFINITY),
    )
}

/// Label kolom nominal dengan kode mata uangnya: "Nominal * (USD)".
fn amount_label(label: &str, currency: Currency) -> String {
    format!("{label} ({})", currency.code())
}

/// Pilihan mata uang. `locked` = ditampilkan saja (dikunci setelah dibuat).
fn currency_picker(ui: &mut Ui, id: &str, value: &mut Currency, locked: bool) {
    field(ui, t(Key::FldCurrency));
    ui.add_enabled_ui(!locked, |ui| {
        egui::ComboBox::from_id_salt(id)
            .selected_text(value.label())
            .width(260.0)
            .show_ui(ui, |ui| {
                for c in Currency::ALL {
                    ui.selectable_value(value, c, c.label());
                }
            });
    });
    if locked {
        widgets::muted(ui, t(Key::CurLocked));
    }
}

fn amount_input(ui: &mut Ui, value: &mut String, currency: Currency, data: &AppData) {
    let example = plain_amount(
        if currency.decimals() > 0 {
            2_550
        } else {
            150_000
        },
        currency,
    );
    text_input(
        ui,
        value,
        &tf(Key::FieldAmountHint, &[("example", &example)]),
        30,
    );
    // Pratinjau langsung agar jumlah nol tidak salah ketik.
    if !value.trim().is_empty() {
        match parse_amount(value, currency) {
            Ok(v) => widgets::muted(ui, money_in(v, currency, &data.settings)),
            Err(e) => ui.colored_label(theme::palette(ui).expense, e),
        };
    }
}

/// Tombol Batal/Simpan. Mengembalikan (simpan, batal).
fn buttons(ui: &mut Ui, error: &Option<String>, confirm: &str) -> (bool, bool) {
    let mut save = ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter));
    let mut cancel = false;
    if let Some(e) = error {
        ui.add(egui::Label::new(RichText::new(e).color(theme::palette(ui).expense)).wrap());
    }
    ui.add_space(8.0);
    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
        save |= widgets::primary_button(ui, confirm).clicked();
        cancel = ui.button(t(Key::Cancel)).clicked();
    });
    (save, cancel)
}

fn finish(
    save: bool,
    cancel: bool,
    error: &mut Option<String>,
    build: impl FnOnce() -> Result<Submit, String>,
) -> Outcome {
    if cancel {
        return Outcome::Close;
    }
    if save {
        match build() {
            Ok(s) => return Outcome::Submit(s),
            Err(e) => *error = Some(e),
        }
    }
    Outcome::Keep
}

pub fn show(
    ctx: &Context,
    dialog: &mut Dialog,
    data: &AppData,
    error: &mut Option<String>,
) -> Outcome {
    // Esc menutup popup (kalender/pilihan) lebih dulu, baru dialognya.
    let popup_open = ctx.memory(|m| m.any_popup_open());
    let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !popup_open;
    let outcome = modal(ctx, 430.0, |ui| match dialog {
        Dialog::Transaction(f) => transaction_form(ui, f, data, error),
        Dialog::Detail(id) => detail(ui, id, data),
        Dialog::Category(f) => category_form(ui, f, error),
        Dialog::Budget(f) => budget_form(ui, f, data, error),
        Dialog::Goal(f) => goal_form(ui, f, data, error),
        Dialog::Contribution(f) => contribution_form(ui, f, data, error),
        Dialog::Confirm(c) => confirm(ui, c, error),
    })
    .unwrap_or(Outcome::Keep);
    if escape {
        Outcome::Close
    } else {
        outcome
    }
}

fn transaction_form(
    ui: &mut Ui,
    f: &mut TxForm,
    data: &AppData,
    error: &mut Option<String>,
) -> Outcome {
    title(
        ui,
        t(if f.id.is_some() {
            Key::FormTxEdit
        } else {
            Key::FormTxNew
        }),
    );
    ui.horizontal(|ui| {
        for kind in [TxKind::Expense, TxKind::Income] {
            if ui.selectable_label(f.kind == kind, kind.label()).clicked() && f.kind != kind {
                f.kind = kind;
                f.category_id = first_category(data, kind);
            }
        }
    });
    field(ui, t(Key::FieldTxName));
    text_input(ui, &mut f.name, t(Key::FieldTxNameHint), ledger::MAX_NAME);
    currency_picker(ui, "form_currency", &mut f.currency, false);
    field(ui, &amount_label(t(Key::FieldAmountReq), f.currency));
    amount_input(ui, &mut f.amount, f.currency, data);

    ui.columns(2, |cols| {
        field(&mut cols[0], t(Key::FieldCategory));
        let selected = find_category(data, &f.category_id).map_or_else(String::new, |c| {
            format!("{}  {}", icons::glyph(&c.icon), c.display_name())
        });
        egui::ComboBox::from_id_salt("form_category")
            .selected_text(selected)
            .width(cols[0].available_width() - 8.0)
            .truncate()
            .show_ui(&mut cols[0], |ui| {
                for c in data.categories.iter().filter(|c| c.kind == f.kind) {
                    let text = format!("{}  {}", icons::glyph(&c.icon), c.display_name());
                    ui.selectable_value(&mut f.category_id, c.id.clone(), text);
                }
            });
        field(&mut cols[1], t(Key::FieldMethod));
        egui::ComboBox::from_id_salt("form_method")
            .selected_text(f.method.label())
            .width(cols[1].available_width() - 8.0)
            .show_ui(&mut cols[1], |ui| {
                for m in PaymentMethod::ALL {
                    ui.selectable_value(&mut f.method, m, m.label());
                }
            });
    });

    field(ui, t(Key::FieldDate));
    widgets::date_picker(ui, "form_date", &mut f.date);
    field(ui, t(Key::FieldDescription));
    text_input(
        ui,
        &mut f.description,
        t(Key::FieldDescriptionHint),
        ledger::MAX_TEXT,
    );
    field(ui, t(Key::FieldNote));
    ui.add(
        egui::TextEdit::multiline(&mut f.note)
            .desired_rows(2)
            .char_limit(ledger::MAX_TEXT)
            .desired_width(f32::INFINITY),
    );
    let (save, cancel) = buttons(ui, error, t(Key::Save));
    finish(save, cancel, error, || f.build().map(Submit::Transaction))
}

fn detail(ui: &mut Ui, id: &str, data: &AppData) -> Outcome {
    let Some(tx) = data.transactions.iter().find(|tx| tx.id == id) else {
        return Outcome::Close;
    };
    title(ui, t(Key::DetailTitle));
    let category = find_category(data, &tx.category_id)
        .map_or_else(|| "?".to_owned(), |c| c.display_name().into_owned());
    let p = theme::palette(ui);
    let color = if tx.kind == TxKind::Income {
        p.income
    } else {
        p.expense
    };
    widgets::big_number(ui, &money_in(tx.amount, tx.currency, &data.settings), color);
    let date = date_long(tx.date);
    for (label, value) in [
        (t(Key::DetailName), tx.name.as_str()),
        (t(Key::DetailKind), tx.kind.label()),
        (t(Key::FieldCategory), category.as_str()),
        (t(Key::FieldDate), date.as_str()),
        (t(Key::DetailMethod), tx.method.label()),
        (t(Key::FieldDescription), tx.description.as_str()),
        (t(Key::DetailNote), tx.note.as_str()),
        (t(Key::DetailId), tx.id.as_str()),
    ] {
        field(ui, label);
        let shown = if value.is_empty() { "-" } else { value };
        ui.add(egui::Label::new(shown).wrap().selectable(true));
    }
    ui.add_space(8.0);
    let mut outcome = Outcome::Keep;
    ui.horizontal(|ui| {
        if widgets::primary_button(ui, t(Key::Edit)).clicked() {
            outcome = Outcome::Submit(Submit::EditTransaction(tx.id.clone()));
        }
        if widgets::danger_button(ui, t(Key::Delete)).clicked() {
            outcome = Outcome::Submit(Submit::DeleteTransaction(tx.id.clone()));
        }
        if ui.button(t(Key::Close)).clicked() {
            outcome = Outcome::Close;
        }
    });
    outcome
}

fn category_form(ui: &mut Ui, f: &mut CategoryForm, error: &mut Option<String>) -> Outcome {
    let what = t(if f.id.is_some() {
        Key::CatFormEdit
    } else {
        Key::CatFormNew
    });
    title(ui, &format!("{what} ({})", f.kind.label().to_lowercase()));
    ui.horizontal(|ui| {
        widgets::badge(ui, 36.0, &f.icon, f.color);
        text_input(ui, &mut f.name, t(Key::FldCategoryName), ledger::MAX_NAME);
    });
    field(ui, t(Key::FieldIcon));
    widgets::icon_picker(ui, &mut f.icon);
    field(ui, t(Key::FieldColor));
    widgets::color_picker(ui, &mut f.color);
    let (save, cancel) = buttons(ui, error, t(Key::Save));
    finish(save, cancel, error, || {
        Ok(Submit::Category(Category {
            id: f.id.clone().unwrap_or_else(ledger::new_id),
            name: f.name.clone(),
            kind: f.kind,
            icon: f.icon.clone(),
            color: f.color,
        }))
    })
}

fn budget_form(
    ui: &mut Ui,
    f: &mut BudgetForm,
    data: &AppData,
    error: &mut Option<String>,
) -> Outcome {
    use chrono::Datelike;
    title(
        ui,
        &tf(
            Key::BudFormTitle,
            &[
                ("month", &month_name(f.month.month())),
                ("year", &f.month.year()),
            ],
        ),
    );
    field(ui, t(Key::FieldBudgetCategory));
    let selected = find_category(data, &f.category_id).map_or_else(String::new, |c| {
        format!("{}  {}", icons::glyph(&c.icon), c.display_name())
    });
    ui.add_enabled_ui(!f.editing, |ui| {
        egui::ComboBox::from_id_salt("budget_category")
            .selected_text(selected)
            .width(260.0)
            .show_ui(ui, |ui| {
                for c in data.categories.iter().filter(|c| c.kind == TxKind::Expense) {
                    let text = format!("{}  {}", icons::glyph(&c.icon), c.display_name());
                    ui.selectable_value(&mut f.category_id, c.id.clone(), text);
                }
            });
    });
    let month = ledger::month_key(f.month);
    let existing = data
        .budgets
        .iter()
        .find(|b| b.month == month && b.category_id == f.category_id);
    if !f.editing && existing.is_some() {
        widgets::muted(ui, t(Key::BudFormExisting));
    }
    // Anggaran yang sudah ada tetap memakai mata uangnya.
    if let Some(b) = existing {
        f.currency = b.currency;
    }
    currency_picker(ui, "budget_currency", &mut f.currency, existing.is_some());
    field(ui, &amount_label(t(Key::FieldBudgetLimit), f.currency));
    amount_input(ui, &mut f.limit, f.currency, data);
    let (save, cancel) = buttons(ui, error, t(Key::Save));
    finish(save, cancel, error, || {
        Ok(Submit::Budget {
            month,
            category_id: f.category_id.clone(),
            limit: parse_amount(&f.limit, f.currency)?,
            currency: f.currency,
        })
    })
}

fn goal_form(ui: &mut Ui, f: &mut GoalForm, data: &AppData, error: &mut Option<String>) -> Outcome {
    title(
        ui,
        t(if f.id.is_some() {
            Key::GoalFormEdit
        } else {
            Key::GoalFormNew
        }),
    );
    field(ui, t(Key::FieldGoalName));
    text_input(ui, &mut f.name, t(Key::FieldGoalNameHint), ledger::MAX_NAME);
    currency_picker(ui, "goal_currency", &mut f.currency, f.id.is_some());
    field(ui, &amount_label(t(Key::FieldGoalTarget), f.currency));
    ui.push_id("target", |ui| {
        amount_input(ui, &mut f.target, f.currency, data)
    });
    field(ui, &amount_label(t(Key::FieldGoalSaved), f.currency));
    ui.push_id("saved", |ui| {
        amount_input(ui, &mut f.saved, f.currency, data)
    });
    field(ui, t(Key::FieldIcon));
    widgets::icon_picker(ui, &mut f.icon);
    field(ui, t(Key::FieldColor));
    widgets::color_picker(ui, &mut f.color);
    let (save, cancel) = buttons(ui, error, t(Key::Save));
    finish(save, cancel, error, || {
        if f.name.trim().is_empty() {
            return Err(tf(Key::ErrEmpty, &[("what", &t(Key::FldGoalName))]));
        }
        let saved = if f.saved.trim().is_empty() {
            0
        } else {
            parse_amount(&f.saved, f.currency)?
        };
        Ok(Submit::Goal(SavingsGoal {
            id: f.id.clone().unwrap_or_else(ledger::new_id),
            name: f.name.clone(),
            target: parse_amount(&f.target, f.currency)?,
            saved,
            currency: f.currency,
            icon: f.icon.clone(),
            color: f.color,
        }))
    })
}

fn contribution_form(
    ui: &mut Ui,
    f: &mut ContributionForm,
    data: &AppData,
    error: &mut Option<String>,
) -> Outcome {
    let Some(goal) = data.goals.iter().find(|g| g.id == f.goal_id) else {
        return Outcome::Close;
    };
    title(ui, &goal.name);
    widgets::muted(
        ui,
        tf(
            Key::ContribSaved,
            &[(
                "amount",
                &money_in(goal.saved, goal.currency, &data.settings),
            )],
        ),
    );
    ui.horizontal(|ui| {
        ui.selectable_value(&mut f.withdraw, false, t(Key::ContribAdd));
        ui.selectable_value(&mut f.withdraw, true, t(Key::ContribWithdraw));
    });
    field(ui, &amount_label(t(Key::FldAmount), goal.currency));
    amount_input(ui, &mut f.amount, goal.currency, data);
    let (save, cancel) = buttons(ui, error, t(Key::Save));
    finish(save, cancel, error, || {
        let amount = parse_amount(&f.amount, goal.currency)?;
        Ok(Submit::Contribution {
            goal_id: f.goal_id.clone(),
            delta: if f.withdraw { -amount } else { amount },
        })
    })
}

fn confirm(ui: &mut Ui, c: &mut Confirm, error: &Option<String>) -> Outcome {
    title(ui, &c.title);
    ui.add(egui::Label::new(&c.message).wrap());
    let mut allowed = true;
    if let Some(word) = c.type_to_confirm {
        field(ui, &tf(Key::ConfirmTypePrompt, &[("word", &word)]));
        text_input(ui, &mut c.typed, word, 20);
        allowed = c.typed.trim() == word;
    }
    if let Some(e) = error {
        ui.colored_label(theme::palette(ui).expense, e);
    }
    ui.add_space(8.0);
    let mut outcome = Outcome::Keep;
    ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
        ui.add_enabled_ui(allowed, |ui| {
            if widgets::danger_button(ui, c.button).clicked() {
                outcome = Outcome::Submit(Submit::Confirmed);
            }
        });
        if ui.button(t(Key::Cancel)).clicked() {
            outcome = Outcome::Close;
        }
    });
    outcome
}
