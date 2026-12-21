//! Keadaan aplikasi: memuat data, menjalankan perubahan, dan menyimpan otomatis.

use std::path::PathBuf;

use std::sync::Arc;

use chrono::{Local, NaiveDate, Utc};
use egui::{Align, Align2, Color32, Context, FontId, Id, Layout, RichText, Sense, Ui};
use egui_phosphor::regular as ph;

use crate::currency::fetch::HttpSource;
use crate::currency::sync::RateSync;
use crate::currency::RatesState;
use crate::i18n::{self, t, tf, Key};
use crate::models::{AppData, TxKind};
use crate::services::ledger::{self, find_category};
use crate::storage::{export, json, LoadError, Storage};
use crate::ui::dialogs::{
    self, BudgetForm, CategoryForm, Confirm, Confirmed, ContributionForm, Dialog, GoalForm,
    Outcome, Submit, TxForm,
};
use crate::ui::reports::ReportsState;
use crate::ui::transactions::TransactionsState;
use crate::ui::{self, icons, theme, widgets, Action, Page, PageContext};
use crate::utils::formatting::{money_in, month_name, plain_amount};

enum Mode {
    /// Folder data tidak bisa dipakai (mis. aplikasi sudah terbuka).
    Fatal(String),
    /// File data rusak: jangan ditimpa sebelum pengguna memutuskan.
    Recovery(Storage, String),
    Ready(Box<Session>),
}

struct Session {
    storage: Storage,
    data: AppData,
    /// Terisi bila penyimpanan terakhir gagal.
    save_error: Option<String>,
    /// Kurs tersimpan dan status pembaruan terakhir.
    rates: RatesState,
    sync: RateSync,
}

impl Session {
    fn new(storage: Storage, data: AppData) -> Self {
        let rates = RatesState::new(storage.load_rates());
        Self {
            storage,
            data,
            save_error: None,
            rates,
            sync: RateSync::new(Arc::new(HttpSource::from_env())),
        }
    }

    fn save(&mut self) {
        self.save_error = self.storage.save(&self.data).err();
    }

    /// Terapkan perubahan pada salinan; hanya dipakai bila berhasil, lalu simpan.
    fn commit<T>(
        &mut self,
        change: impl FnOnce(&mut AppData) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut next = self.data.clone();
        let result = change(&mut next)?;
        self.data = next;
        self.save();
        Ok(result)
    }
}

struct Toast {
    text: String,
    error: bool,
    until: f64,
}

struct View {
    page: Page,
    page_since: f64,
    today: NaiveDate,
    transactions: TransactionsState,
    reports: ReportsState,
    budget_month: NaiveDate,
    dialog: Option<Dialog>,
    dialog_error: Option<String>,
    toast: Option<Toast>,
    apply_theme: bool,
}

impl View {
    fn toast(&mut self, ctx: &Context, result: Result<String, String>) {
        let now = ctx.input(|i| i.time);
        let (text, error) = match result {
            Ok(t) => (t, false),
            Err(t) => (t, true),
        };
        let seconds = if error { 8.0 } else { 3.5 };
        self.toast = Some(Toast {
            text,
            error,
            until: now + seconds,
        });
    }

    fn open(&mut self, dialog: Dialog) {
        self.dialog = Some(dialog);
        self.dialog_error = None;
    }
}

pub struct DuitKuApp {
    mode: Mode,
    view: View,
}

fn start() -> Mode {
    let dir = match json::default_dir() {
        Ok(dir) => dir,
        Err(e) => return Mode::Fatal(e),
    };
    // Bahasa dibaca lebih dulu agar pesan error saat start pun sesuai pilihan pengguna.
    i18n::set_language(json::peek_language(&dir));
    let storage = match Storage::open(dir) {
        Ok(s) => s,
        Err(e) => return Mode::Fatal(e),
    };
    match storage.load() {
        Ok(data) => Mode::Ready(Box::new(Session::new(storage, data))),
        Err(e) => Mode::Recovery(storage, e.to_string()),
    }
}

impl DuitKuApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        let today = Local::now().date_naive();
        Self {
            mode: start(),
            view: View {
                page: Page::Dashboard,
                page_since: 0.0,
                today,
                transactions: TransactionsState::default(),
                reports: ReportsState {
                    period: crate::services::reports::Period::Monthly,
                    anchor: today,
                },
                budget_month: today,
                dialog: None,
                dialog_error: None,
                toast: None,
                apply_theme: true,
            },
        }
    }
}

impl eframe::App for DuitKuApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.view.today = Local::now().date_naive();
        // Bahasa aktif mengikuti pengaturan pada setiap frame, jadi pergantian langsung berlaku.
        if let Mode::Ready(session) = &self.mode {
            i18n::set_language(session.data.settings.language);
        }
        // Perbarui tanggal walau aplikasi dibiarkan terbuka melewati tengah malam.
        ctx.request_repaint_after(std::time::Duration::from_secs(60));

        if self.view.apply_theme {
            let settings = match &self.mode {
                Mode::Ready(s) => s.data.settings.clone(),
                _ => Default::default(),
            };
            theme::apply(ctx, &settings);
            self.view.apply_theme = false;
        }

        match &mut self.mode {
            Mode::Fatal(message) => fatal_screen(ctx, message),
            Mode::Recovery(..) => self.recovery_screen(ctx),
            Mode::Ready(session) => run(ctx, session, &mut self.view),
        }
        show_toast(ctx, &mut self.view);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Coba sekali lagi bila penyimpanan sebelumnya gagal.
        if let Mode::Ready(session) = &mut self.mode {
            if session.save_error.is_some() {
                session.save();
            }
        }
    }
}

// ---------- Layar khusus ----------

fn fatal_screen(ctx: &Context, message: &str) {
    egui::CentralPanel::default().show(ctx, |ui| {
        widgets::empty_state(ui, ph::WARNING, t(Key::FatalTitle), message);
        ui.vertical_centered(|ui| {
            if ui.button(t(Key::Close)).clicked() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
    });
}

enum Recover {
    Previous,
    File(PathBuf),
    Fresh,
}

impl DuitKuApp {
    fn recovery_screen(&mut self, ctx: &Context) {
        let Mode::Recovery(storage, message) = &self.mode else {
            return;
        };
        let mut choice = None;
        let mut open_folder = false;
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                widgets::empty_state(ui, ph::WARNING, t(Key::RecTitle), t(Key::RecText));
                widgets::card(ui, |ui| {
                    ui.add(
                        egui::Label::new(RichText::new(message).color(theme::palette(ui).expense))
                            .wrap(),
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(storage.data_path().display().to_string()).monospace(),
                        )
                        .wrap(),
                    );
                    ui.add_space(8.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.add_enabled_ui(storage.previous_path().exists(), |ui| {
                            if widgets::primary_button(ui, t(Key::RecUseBak)).clicked() {
                                choice = Some(Recover::Previous);
                            }
                        });
                        if ui.button(t(Key::RecRestoreFile)).clicked() {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("JSON", &["json"])
                                .pick_file()
                            {
                                choice = Some(Recover::File(path));
                            }
                        }
                        if ui.button(t(Key::RecFresh)).clicked() {
                            choice = Some(Recover::Fresh);
                        }
                        open_folder = ui.button(t(Key::RecOpenFolder)).clicked();
                        if ui.button(t(Key::Exit)).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                    widgets::muted(ui, t(Key::RecNote));
                });
            });
        });
        if open_folder {
            let result =
                open_in_explorer(storage.dir()).map(|()| t(Key::ToastFolderOpened).to_owned());
            self.view.toast(ctx, result);
        }
        let Some(choice) = choice else {
            return;
        };
        let source: Result<AppData, LoadError> = match choice {
            Recover::Previous => json::read_data(&storage.previous_path()),
            Recover::File(path) => json::read_data(&path),
            Recover::Fresh => {
                // Data baru, tetapi pilihan bahasa tetap dipertahankan.
                let mut data = AppData::default();
                data.settings.language = i18n::language();
                Ok(data)
            }
        };
        let result = source
            .map_err(|e| e.to_string())
            .and_then(|data| storage.quarantine().map(|_| data))
            .and_then(|data| storage.save(&data).map(|()| data));
        match result {
            Ok(data) => {
                let Mode::Recovery(storage, _) =
                    std::mem::replace(&mut self.mode, Mode::Fatal(String::new()))
                else {
                    return;
                };
                self.mode = Mode::Ready(Box::new(Session::new(storage, data)));
                self.view.apply_theme = true;
                self.view.toast(ctx, Ok(t(Key::ToastDataRecovered).into()));
            }
            Err(e) => self.view.toast(ctx, Err(e)),
        }
    }
}

// ---------- Layar utama ----------

/// Ambil hasil pembaruan kurs yang selesai, dan mulai pembaruan otomatis bila sudah waktunya.
fn rates_tick(ctx: &Context, session: &mut Session, view: &mut View) {
    if let Some(result) = session.sync.poll(&mut session.rates) {
        let manual = std::mem::take(&mut session.sync.manual);
        match result {
            Ok(()) => {
                let saved = match &session.rates.table {
                    Some(table) => session.storage.save_rates(table),
                    None => Ok(()),
                };
                match saved {
                    Err(e) => view.toast(ctx, Err(e)),
                    Ok(()) if manual => view.toast(ctx, Ok(t(Key::RatesUpdated).into())),
                    Ok(()) => {}
                }
            }
            Err(e) if manual => view.toast(ctx, Err(ui::rate_failure_text(&e).into())),
            Err(_) => {}
        }
    }
    let now = Utc::now();
    if session
        .sync
        .due(session.data.settings.auto_update_rates, &session.rates, now)
    {
        session.sync.start(ctx, &mut session.rates, false, now);
    }
}

fn run(ctx: &Context, session: &mut Session, view: &mut View) {
    rates_tick(ctx, session, view);
    let modal_open = view.dialog.is_some();
    if !modal_open && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::N)) {
        let form = TxForm::new(&session.data, TxKind::Expense, view.today);
        view.open(Dialog::Transaction(form));
    }

    sidebar(ctx, view, modal_open);

    if let Some(error) = session.save_error.clone() {
        egui::TopBottomPanel::top("save_error").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    theme::palette(ui).expense,
                    format!("{}  {error}", ph::WARNING),
                );
                if ui.button(t(Key::SaveRetry)).clicked() {
                    session.save();
                }
                if ui.button(t(Key::SaveBackupElsewhere)).clicked() {
                    backup(ctx, session, view);
                }
            });
        });
    }

    let mut actions = Vec::new();
    let data_path = session.storage.data_path();
    let now = ctx.input(|i| i.time);
    let frame = egui::Frame::central_panel(&ctx.style()).inner_margin(20.0);
    egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
        if view.dialog.is_some() {
            ui.disable();
        }
        // Transisi halaman: memudar masuk selama 0,18 detik.
        if session.data.settings.animations {
            let t = ((now - view.page_since) / 0.18).clamp(0.0, 1.0) as f32;
            if t < 1.0 {
                ui.set_opacity(0.25 + 0.75 * t);
                ctx.request_repaint();
            }
        }
        let mut cx = PageContext {
            data: &session.data,
            today: view.today,
            data_path: &data_path,
            rates: &session.rates,
            actions: Vec::new(),
        };
        if view.page == Page::Transactions {
            // Halaman transaksi punya daftar bergulir sendiri.
            ui::transactions::show(ui, &mut cx, &mut view.transactions);
        } else {
            egui::ScrollArea::vertical()
                .id_salt(view.page.label())
                .auto_shrink([false, false])
                .show(ui, |ui| match view.page {
                    Page::Dashboard => ui::dashboard::show(ui, &mut cx),
                    Page::Categories => ui::categories::show(ui, &mut cx),
                    Page::Budgets => ui::budgets::show(ui, &mut cx, &mut view.budget_month),
                    Page::Savings => ui::savings::show(ui, &mut cx),
                    Page::Reports => ui::reports::show(ui, &mut cx, &mut view.reports),
                    Page::Settings => ui::settings::show(ui, &mut cx),
                    Page::Transactions => {}
                });
        }
        actions = cx.actions;
    });

    for action in actions {
        handle(ctx, session, view, action);
    }
    dialog(ctx, session, view);
}

fn sidebar(ctx: &Context, view: &mut View, disabled: bool) {
    // Jendela sempit: sidebar hanya menampilkan ikon.
    let narrow = ctx.screen_rect().width() < 980.0;
    let width = if narrow { 62.0 } else { 210.0 };
    let dark = ctx.style().visuals.dark_mode;
    let fill = if dark {
        Color32::from_rgb(18, 23, 36)
    } else {
        Color32::WHITE
    };
    let frame = egui::Frame::none()
        .fill(fill)
        .inner_margin(egui::Margin::symmetric(10.0, 16.0));
    egui::SidePanel::left("sidebar")
        .resizable(false)
        .exact_width(width)
        .frame(frame)
        .show(ctx, |ui| {
            if disabled {
                ui.disable();
            }
            let p = theme::palette(ui);
            ui.horizontal(|ui| {
                ui.add_space(6.0);
                ui.label(RichText::new(ph::WALLET).size(28.0).color(p.accent));
                if !narrow {
                    ui.label(RichText::new("DuitKu").font(FontId::new(22.0, theme::bold())));
                }
            });
            ui.add_space(18.0);
            egui::ScrollArea::vertical().show(ui, |ui| {
                for page in Page::ALL {
                    if nav_item(ui, page, view.page == page, narrow) && view.page != page {
                        view.page = page;
                        view.page_since = ui.input(|i| i.time);
                    }
                }
                if !narrow {
                    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                        widgets::muted(
                            ui,
                            tf(
                                Key::SidebarFooter,
                                &[("version", &env!("CARGO_PKG_VERSION"))],
                            ),
                        );
                    });
                }
            });
        });
}

fn nav_item(ui: &mut Ui, page: Page, selected: bool, narrow: bool) -> bool {
    let p = theme::palette(ui);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 42.0), Sense::click());
    let hover = ui.ctx().animate_bool_with_time(
        Id::new(("nav", page.label())),
        response.hovered() || selected,
        ui.style().animation_time,
    );
    if hover > 0.0 {
        let base = if selected {
            p.accent.gamma_multiply(0.2)
        } else {
            p.raised
        };
        ui.painter()
            .rect_filled(rect, 10.0, base.gamma_multiply(hover));
    }
    let color = if selected { p.accent } else { p.muted };
    let icon_x = if narrow {
        rect.center().x
    } else {
        rect.left() + 20.0
    };
    ui.painter().text(
        egui::pos2(icon_x, rect.center().y),
        Align2::CENTER_CENTER,
        page.icon(),
        FontId::proportional(19.0),
        color,
    );
    if !narrow {
        ui.painter().text(
            egui::pos2(rect.left() + 40.0, rect.center().y),
            Align2::LEFT_CENTER,
            page.label(),
            FontId::proportional(14.5),
            if selected { p.text } else { p.muted },
        );
    }
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if narrow {
        response.on_hover_text(page.label()).clicked()
    } else {
        response.clicked()
    }
}

fn confirm(title: &str, message: String, button: &'static str, action: Confirmed) -> Dialog {
    Dialog::Confirm(Confirm {
        title: title.to_owned(),
        message,
        button,
        type_to_confirm: None,
        typed: String::new(),
        action,
    })
}

fn handle(ctx: &Context, session: &mut Session, view: &mut View, action: Action) {
    let data = &session.data;
    match action {
        Action::Goto(page) => {
            view.page = page;
            view.page_since = ctx.input(|i| i.time);
        }
        Action::NewTransaction(kind) => {
            let form = TxForm::new(data, kind, view.today);
            view.open(Dialog::Transaction(form));
        }
        Action::EditTransaction(id) => {
            if let Some(tx) = data.transactions.iter().find(|tx| tx.id == id) {
                view.open(Dialog::Transaction(TxForm::edit(tx)));
            }
        }
        Action::ViewTransaction(id) => view.open(Dialog::Detail(id)),
        Action::DeleteTransaction(id) => {
            if let Some(tx) = data.transactions.iter().find(|tx| tx.id == id) {
                let message = tf(
                    Key::DeleteTxMessage,
                    &[
                        ("name", &tx.name),
                        ("amount", &money_in(tx.amount, tx.currency, &data.settings)),
                    ],
                );
                view.open(confirm(
                    t(Key::DeleteTxTitle),
                    message,
                    t(Key::Delete),
                    Confirmed::DeleteTransaction(id),
                ));
            }
        }
        Action::NewCategory(kind) => view.open(Dialog::Category(CategoryForm {
            id: None,
            kind,
            name: String::new(),
            icon: "dots".into(),
            color: icons::COLORS[0],
        })),
        Action::EditCategory(id) => {
            if let Some(c) = find_category(data, &id) {
                view.open(Dialog::Category(CategoryForm {
                    id: Some(c.id.clone()),
                    kind: c.kind,
                    name: c.display_name().into_owned(),
                    icon: c.icon.clone(),
                    color: c.color,
                }));
            }
        }
        Action::DeleteCategory(id) => {
            if let Some(c) = find_category(data, &id) {
                let message = tf(Key::DeleteCatMessage, &[("name", &c.display_name())]);
                view.open(confirm(
                    t(Key::DeleteCatTitle),
                    message,
                    t(Key::Delete),
                    Confirmed::DeleteCategory(id),
                ));
            }
        }
        Action::EditBudget { month, category_id } => {
            let key = ledger::month_key(month);
            let existing = category_id.as_ref().and_then(|id| {
                data.budgets
                    .iter()
                    .find(|b| b.month == key && &b.category_id == id)
            });
            let limit = existing
                .map(|b| plain_amount(b.limit, b.currency))
                .unwrap_or_default();
            // Anggaran baru memakai mata uang utama; yang sudah ada tetap pada mata uangnya.
            let currency = existing.map_or(data.settings.main_currency, |b| b.currency);
            let editing = category_id.is_some();
            // Untuk anggaran baru, pilih kategori yang belum punya anggaran.
            let category_id = category_id.unwrap_or_else(|| {
                data.categories
                    .iter()
                    .filter(|c| c.kind == TxKind::Expense)
                    .find(|c| {
                        !data
                            .budgets
                            .iter()
                            .any(|b| b.month == key && b.category_id == c.id)
                    })
                    .or_else(|| data.categories.iter().find(|c| c.kind == TxKind::Expense))
                    .map(|c| c.id.clone())
                    .unwrap_or_default()
            });
            view.open(Dialog::Budget(BudgetForm {
                month,
                category_id,
                limit,
                currency,
                editing,
            }));
        }
        Action::DeleteBudget { month, category_id } => {
            let name = find_category(data, &category_id)
                .map_or_else(|| "?".to_owned(), |c| c.display_name().into_owned());
            let message = tf(
                Key::DeleteBudgetMessage,
                &[
                    ("name", &name),
                    ("month", &month_name(chrono::Datelike::month(&month))),
                ],
            );
            let month = ledger::month_key(month);
            view.open(confirm(
                t(Key::DeleteBudgetTitle),
                message,
                t(Key::Delete),
                Confirmed::DeleteBudget { month, category_id },
            ));
        }
        Action::CopyBudgets(month) => {
            let previous = crate::services::reports::Period::Monthly.shift(month, -1);
            let result = session.commit(|d| {
                ledger::copy_budgets(d, &ledger::month_key(previous), &ledger::month_key(month))
            });
            view.toast(
                ctx,
                result.map(|n| tf(Key::ToastBudgetsCopied, &[("count", &n)])),
            );
        }
        Action::NewGoal => view.open(Dialog::Goal(GoalForm {
            id: None,
            name: String::new(),
            target: String::new(),
            saved: String::new(),
            currency: data.settings.main_currency,
            icon: "target".into(),
            color: icons::COLORS[0],
        })),
        Action::EditGoal(id) => {
            if let Some(g) = data.goals.iter().find(|g| g.id == id) {
                view.open(Dialog::Goal(GoalForm {
                    id: Some(g.id.clone()),
                    name: g.name.clone(),
                    target: plain_amount(g.target, g.currency),
                    saved: plain_amount(g.saved, g.currency),
                    currency: g.currency,
                    icon: g.icon.clone(),
                    color: g.color,
                }));
            }
        }
        Action::ContributeGoal(goal_id) => view.open(Dialog::Contribution(ContributionForm {
            goal_id,
            amount: String::new(),
            withdraw: false,
        })),
        Action::DeleteGoal(id) => {
            if let Some(g) = data.goals.iter().find(|g| g.id == id) {
                let message = tf(Key::DeleteGoalMessage, &[("name", &g.name)]);
                view.open(confirm(
                    t(Key::DeleteGoalTitle),
                    message,
                    t(Key::Delete),
                    Confirmed::DeleteGoal(id),
                ));
            }
        }
        Action::RefreshRates => {
            session
                .sync
                .start(ctx, &mut session.rates, true, Utc::now());
        }
        Action::ExportCsv { ids, file_name } => export_csv(ctx, session, view, &ids, &file_name),
        Action::Backup => backup(ctx, session, view),
        Action::Restore => pick_restore(ctx, view),
        Action::OpenDataFolder => {
            let result =
                open_in_explorer(session.storage.dir()).map(|()| t(Key::ToastFolderOpened).into());
            view.toast(ctx, result);
        }
        Action::ChangeSettings(settings) => {
            session.data.settings = settings;
            session.save();
            view.apply_theme = true;
            ctx.request_repaint();
        }
        Action::Reset => view.open(Dialog::Confirm(Confirm {
            title: t(Key::ResetTitle).into(),
            message: t(Key::ResetMessage).into(),
            button: t(Key::ResetButton),
            type_to_confirm: Some(t(Key::ResetWord)),
            typed: String::new(),
            action: Confirmed::Reset,
        })),
    }
}

fn dialog(ctx: &Context, session: &mut Session, view: &mut View) {
    let Some(mut current) = view.dialog.take() else {
        return;
    };
    match dialogs::show(ctx, &mut current, &session.data, &mut view.dialog_error) {
        Outcome::Keep => view.dialog = Some(current),
        Outcome::Close => view.dialog_error = None,
        Outcome::Submit(submit) => {
            let result: Result<&str, String> = match submit {
                Submit::Transaction(tx) => session
                    .commit(|d| ledger::upsert_transaction(d, tx))
                    .map(|()| t(Key::ToastTxSaved)),
                Submit::Category(c) => session
                    .commit(|d| ledger::upsert_category(d, c))
                    .map(|()| t(Key::ToastCatSaved)),
                Submit::Budget {
                    month,
                    category_id,
                    limit,
                    currency,
                } => session
                    .commit(|d| ledger::set_budget(d, &month, &category_id, limit, currency))
                    .map(|()| t(Key::ToastBudgetSaved)),
                Submit::Goal(g) => session
                    .commit(|d| ledger::upsert_goal(d, g))
                    .map(|()| t(Key::ToastGoalSaved)),
                Submit::Contribution { goal_id, delta } => session
                    .commit(|d| ledger::contribute(d, &goal_id, delta))
                    .map(|()| t(Key::ToastSavingsUpdated)),
                Submit::Confirmed => {
                    if let Dialog::Confirm(c) = current {
                        apply_confirmed(ctx, session, view, c.action);
                    }
                    return;
                }
                Submit::EditTransaction(id) => {
                    handle(ctx, session, view, Action::EditTransaction(id));
                    return;
                }
                Submit::DeleteTransaction(id) => {
                    handle(ctx, session, view, Action::DeleteTransaction(id));
                    return;
                }
            };
            match result {
                Ok(message) => {
                    view.dialog_error = None;
                    if session.save_error.is_none() {
                        view.toast(ctx, Ok(message.into()));
                    }
                }
                Err(e) => {
                    view.dialog = Some(current);
                    view.dialog_error = Some(e);
                }
            }
        }
    }
    // Gambar ulang agar halaman langsung memakai data terbaru.
    if view.dialog.is_none() {
        ctx.request_repaint();
    }
}

fn apply_confirmed(ctx: &Context, session: &mut Session, view: &mut View, action: Confirmed) {
    let result: Result<String, String> = match action {
        Confirmed::DeleteTransaction(id) => session
            .commit(|d| ledger::delete_transaction(d, &id))
            .map(|()| t(Key::ToastTxDeleted).into()),
        Confirmed::DeleteCategory(id) => session
            .commit(|d| ledger::delete_category(d, &id))
            .map(|()| t(Key::ToastCatDeleted).into()),
        Confirmed::DeleteBudget { month, category_id } => session
            .commit(|d| ledger::delete_budget(d, &month, &category_id))
            .map(|()| t(Key::ToastBudgetDeleted).into()),
        Confirmed::DeleteGoal(id) => session
            .commit(|d| ledger::delete_goal(d, &id))
            .map(|()| t(Key::ToastGoalDeleted).into()),
        Confirmed::Restore(data) => replace_data(session, view, *data, "sebelum-restore")
            .map(|p| tf(Key::ToastRestoreDone, &[("path", &p.display())])),
        Confirmed::Reset => {
            let fresh = AppData {
                settings: session.data.settings.clone(),
                ..AppData::default()
            };
            replace_data(session, view, fresh, "sebelum-reset")
                .map(|p| tf(Key::ToastResetDone, &[("path", &p.display())]))
        }
    };
    view.dialog_error = None;
    if session.save_error.is_none() || result.is_err() {
        view.toast(ctx, result);
    }
    ctx.request_repaint();
}

/// Ganti seluruh data, hanya setelah salinan pengaman berhasil dibuat.
fn replace_data(
    session: &mut Session,
    view: &mut View,
    data: AppData,
    reason: &str,
) -> Result<PathBuf, String> {
    let copy = session.storage.safety_backup(&session.data, reason)?;
    session.data = data;
    session.save();
    view.apply_theme = true;
    view.transactions = TransactionsState::default();
    Ok(copy)
}

fn export_csv(ctx: &Context, session: &Session, view: &mut View, ids: &[String], file_name: &str) {
    let Some(path) = rfd::FileDialog::new()
        .add_filter("CSV", &["csv"])
        .set_file_name(file_name)
        .save_file()
    else {
        return;
    };
    let by_id: std::collections::HashMap<&str, _> = session
        .data
        .transactions
        .iter()
        .map(|t| (t.id.as_str(), t))
        .collect();
    let list: Vec<_> = ids
        .iter()
        .filter_map(|id| by_id.get(id.as_str()).copied())
        .collect();
    let result = export::export_csv(&path, &session.data, &list).map(|()| {
        tf(
            Key::ToastCsvExported,
            &[("count", &list.len()), ("path", &path.display())],
        )
    });
    view.toast(ctx, result);
}

fn backup(ctx: &Context, session: &Session, view: &mut View) {
    let Some(path) = rfd::FileDialog::new()
        .add_filter("JSON", &["json"])
        .set_file_name(format!(
            "duitku-backup-{}.json",
            view.today.format("%Y%m%d")
        ))
        .save_file()
    else {
        return;
    };
    let result = if path == session.storage.data_path() {
        Err(t(Key::ErrBackupSameFile).to_owned())
    } else {
        export::export_backup(&path, &session.data)
            .map(|()| tf(Key::ToastBackupSaved, &[("path", &path.display())]))
    };
    view.toast(ctx, result);
}

fn pick_restore(ctx: &Context, view: &mut View) {
    let Some(path) = rfd::FileDialog::new()
        .add_filter("JSON", &["json"])
        .pick_file()
    else {
        return;
    };
    match json::read_data(&path) {
        Ok(data) => {
            let message = tf(
                Key::RestoreMessage,
                &[
                    ("transactions", &data.transactions.len()),
                    ("categories", &data.categories.len()),
                    ("budgets", &data.budgets.len()),
                    ("goals", &data.goals.len()),
                ],
            );
            view.open(confirm(
                t(Key::RestoreTitle),
                message,
                t(Key::RestoreButton),
                Confirmed::Restore(Box::new(data)),
            ));
        }
        Err(e) => view.toast(ctx, Err(e.to_string())),
    }
}

fn open_in_explorer(dir: &std::path::Path) -> Result<(), String> {
    let program = if cfg!(target_os = "windows") {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(program)
        .arg(dir)
        .spawn()
        .map(|_| ())
        .map_err(|e| tf(Key::ErrOpenFolder, &[("error", &e)]))
}

fn show_toast(ctx: &Context, view: &mut View) {
    let Some(toast) = &view.toast else {
        return;
    };
    let remaining = toast.until - ctx.input(|i| i.time);
    if remaining <= 0.0 {
        view.toast = None;
        return;
    }
    ctx.request_repaint_after(std::time::Duration::from_secs_f64(remaining));
    let mut close = false;
    egui::Area::new(Id::new("toast"))
        .order(egui::Order::Foreground)
        .anchor(Align2::RIGHT_BOTTOM, egui::vec2(-16.0, -16.0))
        .show(ctx, |ui| {
            let p = theme::palette(ui);
            egui::Frame::popup(ui.style())
                .inner_margin(12.0)
                .show(ui, |ui| {
                    ui.set_max_width(380.0);
                    ui.horizontal(|ui| {
                        let (icon, color) = if toast.error {
                            (ph::WARNING, p.expense)
                        } else {
                            (ph::CHECK_CIRCLE, p.income)
                        };
                        ui.label(RichText::new(icon).size(18.0).color(color));
                        ui.add(egui::Label::new(&toast.text).wrap());
                        close = widgets::icon_button(ui, ph::X, t(Key::Close)).clicked();
                    });
                });
        });
    if close {
        view.toast = None;
    }
}
