//! Ringkasan keuangan.

use egui::{Align, Layout, RichText, Ui};
use egui_phosphor::regular as ph;

use super::{charts, theme, transactions, widgets, Action, Page, PageContext};
use crate::currency::Bag;
use crate::i18n::{t, tf, Key};
use crate::models::TxKind;
use crate::services::ledger::find_category;
use crate::services::reports::{self, Filter};
use crate::utils::formatting::{date_long, month_name};
use chrono::Datelike;

pub fn show(ui: &mut Ui, cx: &mut PageContext) {
    let today = cx.today;
    widgets::page_header(ui, t(Key::NavDashboard), &date_long(today), |ui| {
        if widgets::primary_button(ui, &format!("{}  {}", ph::PLUS, t(Key::DashAddTransaction)))
            .clicked()
        {
            cx.emit(Action::NewTransaction(TxKind::Expense));
        }
    });

    let data = cx.data;
    let range = reports::month_range(today);
    let (month, balance) = {
        let conv = cx.conv();
        (
            reports::totals(&data.transactions, range, &conv),
            reports::balance(&data.transactions, today, &conv),
        )
    };
    let future = reports::future_count(&data.transactions, today);
    let month_label = format!("{} {}", month_name(today.month()), today.year());
    let p = theme::palette(ui);

    let balance_hint = if future > 0 {
        tf(Key::DashBalanceFuture, &[("count", &future)])
    } else {
        t(Key::DashBalanceHint).to_owned()
    };
    rates_banner(ui, cx);
    let cards = [
        (
            ph::WALLET,
            t(Key::DashTotalBalance),
            cx.money(balance),
            p.accent,
            balance_hint,
        ),
        (
            ph::ARROW_DOWN_LEFT,
            t(Key::DashIncomeMonth),
            cx.money(month.income),
            p.income,
            month_label.clone(),
        ),
        (
            ph::ARROW_UP_RIGHT,
            t(Key::DashExpenseMonth),
            cx.money(month.expense),
            p.expense,
            month_label.clone(),
        ),
        (
            ph::SCALES,
            t(Key::DashNetMonth),
            cx.money(month.net()),
            if month.net() < 0 { p.expense } else { p.income },
            (if month.net() < 0 {
                t(Key::Deficit)
            } else {
                t(Key::Surplus)
            })
            .to_owned(),
        ),
    ];
    let columns = if ui.available_width() >= 900.0 { 4 } else { 2 };
    widgets::grid(
        ui,
        &cards,
        180.0,
        columns,
        |ui, (icon, title, value, color, hint)| {
            widgets::stat_card(ui, icon, title, value, *color, hint);
        },
    );

    if data.transactions.is_empty() {
        widgets::card(ui, |ui| {
            widgets::empty_state(
                ui,
                ph::PIGGY_BANK,
                t(Key::WelcomeTitle),
                t(Key::WelcomeText),
            );
            ui.vertical_centered(|ui| {
                if widgets::primary_button(ui, &format!("{}  {}", ph::PLUS, t(Key::WelcomeButton)))
                    .clicked()
                {
                    cx.emit(Action::NewTransaction(TxKind::Income));
                }
            });
            ui.add_space(12.0);
        });
    }

    let two = ui.available_width() >= 820.0;
    if !data.transactions.is_empty() {
        pair(ui, two, cx, trend_card, category_card);
    }
    pair(ui, two, cx, budget_card, goals_card);

    if !data.transactions.is_empty() {
        let recent: Vec<_> = reports::query(&data.transactions, &Filter::default(), &cx.conv())
            .into_iter()
            .take(6)
            .collect();
        widgets::card(ui, |ui| {
            section_title(ui, cx, t(Key::DashRecent), Page::Transactions);
            for t in recent {
                transactions::row(ui, cx, t, false);
            }
        });
    }
}

/// Dua kartu berdampingan, atau bertumpuk bila sempit.
fn pair(
    ui: &mut Ui,
    two: bool,
    cx: &mut PageContext,
    left: fn(&mut Ui, &mut PageContext),
    right: fn(&mut Ui, &mut PageContext),
) {
    if two {
        ui.columns(2, |cols| {
            left(&mut cols[0], cx);
            right(&mut cols[1], cx);
        });
    } else {
        left(ui, cx);
        right(ui, cx);
    }
}

fn section_title(ui: &mut Ui, cx: &mut PageContext, title: &str, page: Page) {
    ui.horizontal(|ui| {
        widgets::card_title(ui, title);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .link(format!("{} {}", t(Key::SeeAll), ph::CARET_RIGHT))
                .clicked()
            {
                cx.emit(Action::Goto(page));
            }
        });
    });
}

/// Peringatan bila ada transaksi dalam mata uang lain yang belum bisa dikonversi.
fn rates_banner(ui: &mut Ui, cx: &PageContext) {
    let missing = reports::unconverted_count(&cx.data.transactions, &cx.conv());
    if missing > 0 {
        ui.colored_label(
            theme::palette(ui).warning,
            format!(
                "{}  {}",
                ph::WARNING,
                tf(Key::RatesMissingBanner, &[("n", &missing)])
            ),
        );
        ui.add_space(6.0);
    }
}

fn trend_card(ui: &mut Ui, cx: &mut PageContext) {
    widgets::card(ui, |ui| {
        widgets::card_title(ui, t(Key::DashTrendTitle));
        let points = reports::monthly_trend(&cx.data.transactions, cx.today, 6, &cx.conv());
        charts::income_expense(ui, "dash_trend", &points, &cx.data.settings, 190.0);
    });
}

pub fn expense_slices(cx: &PageContext, range: reports::Range) -> Vec<charts::Slice> {
    reports::by_category(&cx.data.transactions, range, TxKind::Expense, &cx.conv())
        .into_iter()
        .map(|(id, value)| {
            let c = find_category(cx.data, &id);
            charts::Slice {
                label: c.map_or_else(|| "?".into(), |c| c.display_name().into_owned()),
                value,
                color: c.map_or([140, 150, 170], |c| c.color),
            }
        })
        .collect()
}

fn category_card(ui: &mut Ui, cx: &mut PageContext) {
    widgets::card(ui, |ui| {
        widgets::card_title(ui, t(Key::DashCategoryTitle));
        let slices = expense_slices(cx, reports::month_range(cx.today));
        if slices.is_empty() {
            widgets::empty_state(
                ui,
                ph::CHART_PIE_SLICE,
                t(Key::DashNoExpenseTitle),
                t(Key::DashNoExpenseText),
            );
        } else {
            charts::donut(ui, &slices, &cx.data.settings);
        }
    });
}

fn budget_card(ui: &mut Ui, cx: &mut PageContext) {
    widgets::card(ui, |ui| {
        section_title(ui, cx, t(Key::DashBudgetTitle), Page::Budgets);
        let list = reports::budget_statuses(cx.data, cx.today, &cx.conv());
        if list.is_empty() {
            widgets::empty_state(
                ui,
                ph::CHART_PIE_SLICE,
                t(Key::DashNoBudgetTitle),
                t(Key::DashNoBudgetText),
            );
            return;
        }
        // Anggaran bisa berbeda mata uang: jumlahkan per mata uang, lalu ke mata uang utama.
        let (mut limit_bag, mut spent_bag) = (Bag::default(), Bag::default());
        for b in &list {
            limit_bag.add(b.currency, b.limit);
            spent_bag.add(b.currency, b.spent);
        }
        let conv = cx.conv();
        let limit = conv.total_main(&limit_bag).0;
        let spent = conv.total_main(&spent_bag).0;
        let over = list
            .iter()
            .filter(|b| b.level == reports::BudgetLevel::Over)
            .count();
        widgets::muted(
            ui,
            tf(
                Key::BudgetUsedOf,
                &[("used", &cx.money(spent)), ("limit", &cx.money(limit))],
            ),
        );
        if over > 0 {
            ui.colored_label(
                theme::palette(ui).expense,
                format!(
                    "{}  {}",
                    ph::WARNING,
                    tf(Key::BudgetOverCount, &[("count", &over)])
                ),
            );
        }
        for b in list.iter().take(4) {
            let name = find_category(cx.data, &b.category_id)
                .map_or_else(|| "?".into(), |c| c.display_name().into_owned());
            let color = widgets::level_color(ui, b.level);
            ui.horizontal(|ui| {
                ui.label(name);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(widgets::percent(b.ratio())).color(color));
                });
            });
            widgets::progress(ui, ("dash_budget", &b.category_id), b.ratio(), color);
        }
    });
}

fn goals_card(ui: &mut Ui, cx: &mut PageContext) {
    widgets::card(ui, |ui| {
        section_title(ui, cx, t(Key::DashGoalsTitle), Page::Savings);
        if cx.data.goals.is_empty() {
            widgets::empty_state(
                ui,
                ph::TARGET,
                t(Key::DashNoGoalTitle),
                t(Key::DashNoGoalText),
            );
            return;
        }
        for g in cx.data.goals.iter().take(4) {
            let color = egui::Color32::from_rgb(g.color[0], g.color[1], g.color[2]);
            ui.horizontal(|ui| {
                widgets::badge(ui, 22.0, &g.icon, g.color);
                ui.add(egui::Label::new(&g.name).truncate());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    widgets::muted(ui, widgets::percent(g.progress()));
                });
            });
            widgets::progress(ui, ("dash_goal", &g.id), g.progress(), color);
        }
    });
}
