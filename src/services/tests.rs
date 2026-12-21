use chrono::NaiveDate;

use super::{ledger, reports};
use crate::currency::{Converter, Currency};
use crate::models::{AppData, Category, PaymentMethod, SavingsGoal, Transaction, TxKind};

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

/// Pengguna lama: semua IDR, tanpa kurs. Hasilnya harus sama persis dengan sebelum multi-currency.
fn idr() -> Converter<'static> {
    Converter::new(Currency::Idr, None)
}

fn tx(id: &str, kind: TxKind, category: &str, amount: i64, on: NaiveDate) -> Transaction {
    Transaction {
        id: id.into(),
        name: format!("Transaksi {id}"),
        amount,
        kind,
        category_id: category.into(),
        date: on,
        method: PaymentMethod::Cash,
        currency: Default::default(),
        description: String::new(),
        note: String::new(),
    }
}

fn sample() -> AppData {
    use TxKind::{Expense, Income};
    let mut data = AppData::default();
    for t in [
        tx("a", Income, "inc-gaji", 5_000_000, date(2026, 11, 25)),
        tx("b", Expense, "exp-makanan", 300_000, date(2026, 11, 30)),
        tx("c", Expense, "exp-makanan", 450_000, date(2026, 12, 1)),
        tx("d", Expense, "exp-tagihan", 1_200_000, date(2026, 12, 17)),
        tx("e", Income, "inc-bonus", 1_000_000, date(2026, 12, 31)),
    ] {
        ledger::upsert_transaction(&mut data, t).unwrap();
    }
    data
}

#[test]
fn balance_and_month_totals() {
    let data = sample();
    let today = date(2026, 12, 17);
    // Bonus 31 Desember belum terjadi.
    assert_eq!(
        reports::balance(&data.transactions, today, &idr()),
        3_050_000
    );
    assert_eq!(reports::future_count(&data.transactions, today), 1);
    let dec = reports::totals(&data.transactions, reports::month_range(today), &idr());
    assert_eq!(
        (dec.income, dec.expense, dec.net()),
        (1_000_000, 1_650_000, -650_000)
    );
}

#[test]
fn rejects_invalid_transactions() {
    let mut data = AppData::default();
    let today = date(2026, 12, 17);
    let good = tx("x", TxKind::Expense, "exp-makanan", 10, today);
    let cases = [
        Transaction {
            amount: 0,
            ..good.clone()
        },
        Transaction {
            amount: -5,
            ..good.clone()
        },
        Transaction {
            name: "   ".into(),
            ..good.clone()
        },
        Transaction {
            category_id: "inc-gaji".into(),
            ..good.clone()
        },
        Transaction {
            category_id: "tidak-ada".into(),
            ..good.clone()
        },
        Transaction {
            date: date(1900, 1, 1),
            ..good.clone()
        },
    ];
    for bad in cases {
        assert!(ledger::upsert_transaction(&mut data, bad).is_err());
    }
    assert!(data.transactions.is_empty());
}

#[test]
fn edit_and_delete_update_totals() {
    let mut data = sample();
    let today = date(2026, 12, 17);
    let mut changed = data.transactions[3].clone();
    changed.amount = 200_000;
    ledger::upsert_transaction(&mut data, changed).unwrap();
    assert_eq!(data.transactions.len(), 5);
    assert_eq!(
        reports::balance(&data.transactions, today, &idr()),
        4_050_000
    );
    ledger::delete_transaction(&mut data, "d").unwrap();
    assert_eq!(
        reports::balance(&data.transactions, today, &idr()),
        4_250_000
    );
    assert!(ledger::delete_transaction(&mut data, "d").is_err());
}

#[test]
fn budgets_follow_transactions() {
    use reports::BudgetLevel::{Normal, Over, Warning};
    let mut data = sample();
    let today = date(2026, 12, 17);
    ledger::set_budget(
        &mut data,
        "2026-12",
        "exp-makanan",
        1_000_000,
        Currency::Idr,
    )
    .unwrap();
    ledger::set_budget(
        &mut data,
        "2026-12",
        "exp-tagihan",
        1_000_000,
        Currency::Idr,
    )
    .unwrap();
    let s = reports::budget_statuses(&data, today, &idr());
    assert_eq!(
        (s[0].spent, s[0].level, s[0].remaining()),
        (1_200_000, Over, -200_000)
    );
    assert_eq!((s[1].spent, s[1].level), (450_000, Normal));

    ledger::upsert_transaction(
        &mut data,
        tx("f", TxKind::Expense, "exp-makanan", 300_000, today),
    )
    .unwrap();
    assert_eq!(
        reports::budget_statuses(&data, today, &idr())[1].level,
        Warning
    );
    assert_eq!(reports::budget_level(100, 100, 75), Warning);
    assert!(ledger::set_budget(&mut data, "2026-12", "inc-gaji", 5, Currency::Idr).is_err());
    assert!(ledger::set_budget(&mut data, "2026-13", "exp-makanan", 5, Currency::Idr).is_err());

    assert_eq!(ledger::copy_budgets(&mut data, "2026-12", "2027-01"), Ok(2));
    assert!(ledger::copy_budgets(&mut data, "2026-12", "2027-01").is_err());
    ledger::validate(&data).unwrap();
}

#[test]
fn category_rules() {
    let mut data = sample();
    assert!(ledger::delete_category(&mut data, "exp-makanan").is_err());
    let custom = Category {
        id: "kopi".into(),
        name: "Kopi".into(),
        kind: TxKind::Expense,
        icon: "coffee".into(),
        color: [1, 2, 3],
    };
    ledger::upsert_category(&mut data, custom.clone()).unwrap();
    let duplicate = Category {
        id: "kopi2".into(),
        name: " kopi ".into(),
        ..custom
    };
    assert!(ledger::upsert_category(&mut data, duplicate).is_err());
    ledger::set_budget(&mut data, "2026-12", "kopi", 50_000, Currency::Idr).unwrap();
    ledger::delete_category(&mut data, "kopi").unwrap();
    assert!(data.budgets.is_empty());
}

#[test]
fn savings_contributions() {
    let mut data = AppData::default();
    let goal = SavingsGoal {
        id: "g".into(),
        name: "Laptop".into(),
        target: 10_000_000,
        saved: 0,
        icon: "laptop".into(),
        color: [1, 2, 3],
        currency: Default::default(),
    };
    ledger::upsert_goal(&mut data, goal).unwrap();
    ledger::contribute(&mut data, "g", 2_500_000).unwrap();
    assert!(ledger::contribute(&mut data, "g", -3_000_000).is_err());
    assert_eq!(data.goals[0].remaining(), 7_500_000);
    assert!((data.goals[0].progress() - 0.25).abs() < f32::EPSILON);
}

#[test]
fn periods_and_trends() {
    use reports::Period::{Daily, Monthly, Weekly, Yearly};
    let today = date(2026, 12, 17); // Kamis
    let week = Weekly.range(today);
    assert_eq!(
        (week.start, week.end),
        (date(2026, 12, 14), date(2026, 12, 20))
    );
    assert_eq!(Monthly.range(date(2028, 2, 10)).end, date(2028, 2, 29));
    assert_eq!(Monthly.shift(date(2026, 1, 31), 1), date(2026, 2, 28));
    assert_eq!(Yearly.shift(today, -1), date(2025, 12, 17));

    let data = sample();
    assert_eq!(
        reports::trend(&data.transactions, Daily, today, &idr()).len(),
        14
    );
    assert_eq!(
        reports::trend(&data.transactions, Weekly, today, &idr()).len(),
        7
    );
    assert_eq!(
        reports::trend(&data.transactions, Monthly, today, &idr()).len(),
        31
    );
    let year = reports::trend(&data.transactions, Yearly, today, &idr());
    assert_eq!(year[10].totals.expense, 300_000);
    assert_eq!(year[11].totals.expense, 1_650_000);
    let six = reports::monthly_trend(&data.transactions, today, 6, &idr());
    assert_eq!(
        (six.len(), six[0].label.as_str(), six[5].label.as_str()),
        (6, "Jul", "Des")
    );
}

#[test]
fn search_filter_sort() {
    use reports::{query, Filter, SortOrder};
    let data = sample();
    let by = |f: Filter| -> Vec<String> {
        query(&data.transactions, &f, &idr())
            .iter()
            .map(|t| t.id.clone())
            .collect()
    };
    assert_eq!(by(Filter::default()), ["e", "d", "c", "b", "a"]);
    assert_eq!(
        by(Filter {
            sort: SortOrder::Oldest,
            ..Default::default()
        })[0],
        "a"
    );
    assert_eq!(
        by(Filter {
            sort: SortOrder::Largest,
            ..Default::default()
        })[0],
        "a"
    );
    assert_eq!(
        by(Filter {
            search: "SAKSI C".into(),
            ..Default::default()
        }),
        ["c"]
    );
    let f = Filter {
        kind: Some(TxKind::Expense),
        category_id: Some("exp-makanan".into()),
        from: Some(date(2026, 12, 1)),
        to: Some(date(2026, 12, 31)),
        ..Default::default()
    };
    assert_eq!(by(f), ["c"]);
}
