//! Tes multi-currency: konversi dalam laporan, kunci mata uang anggaran/target,
//! kurs hilang, dan kompatibilitas data lama (semua dianggap IDR).

use chrono::NaiveDate;

use super::{ledger, reports};
use crate::currency::rates::testing::sample_table;
use crate::currency::{Converter, Currency, RateTable};
use crate::models::{AppData, PaymentMethod, SavingsGoal, Transaction, TxKind};

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

fn tx(id: &str, kind: TxKind, cat: &str, amount: i64, currency: Currency) -> Transaction {
    Transaction {
        id: id.into(),
        name: format!("Tx {id}"),
        amount,
        currency,
        kind,
        category_id: cat.into(),
        date: date(2026, 12, 10),
        method: PaymentMethod::Cash,
        description: String::new(),
        note: String::new(),
    }
}

/// IDR 5.000.000 pemasukan; pengeluaran Rp800.000 + 100,00 USD + ¥15.000 (kurs sampel
/// 1 USD = Rp16.000 = ¥150, jadi USD 100 = Rp1.600.000 dan ¥15.000 = Rp1.600.000).
fn mixed() -> AppData {
    let mut data = AppData::default();
    for t in [
        tx("a", TxKind::Income, "inc-gaji", 5_000_000, Currency::Idr),
        tx("b", TxKind::Expense, "exp-makanan", 800_000, Currency::Idr),
        tx("c", TxKind::Expense, "exp-makanan", 10_000, Currency::Usd),
        tx("d", TxKind::Expense, "exp-hiburan", 15_000, Currency::Jpy),
    ] {
        ledger::upsert_transaction(&mut data, t).unwrap();
    }
    data
}

fn today() -> NaiveDate {
    date(2026, 12, 20)
}

fn month() -> reports::Range {
    reports::month_range(today())
}

// ---------- Konversi di laporan ----------

#[test]
fn totals_balance_and_categories_convert_with_current_rates() {
    let data = mixed();
    let table = sample_table();
    let idr = Converter::new(Currency::Idr, Some(&table));
    let t = reports::totals(&data.transactions, month(), &idr);
    // 800.000 + 100 USD (1.600.000) + ¥15.000 (1.600.000) = 4.000.000
    assert_eq!((t.income, t.expense, t.count), (5_000_000, 4_000_000, 4));
    assert_eq!(t.net(), 1_000_000);
    assert!(!t.incomplete);
    assert_eq!(
        reports::balance(&data.transactions, today(), &idr),
        1_000_000
    );

    let usd = Converter::new(Currency::Usd, Some(&table));
    let t = reports::totals(&data.transactions, month(), &usd);
    // Rp5.000.000 = 312,50 USD; pengeluaran: 50,00 + 100,00 + 100,00 = 250,00 USD.
    assert_eq!((t.income, t.expense), (31_250, 20_000 + 5_000));
    assert_eq!(reports::balance(&data.transactions, today(), &usd), 6_250);

    let jpy = Converter::new(Currency::Jpy, Some(&table));
    let t = reports::totals(&data.transactions, month(), &jpy);
    // Rp800.000 = ¥7.500, 100 USD = ¥15.000, ¥15.000
    assert_eq!(t.expense, 7_500 + 15_000 + 15_000);
}

#[test]
fn every_view_of_the_same_data_agrees() {
    let data = mixed();
    let table = sample_table();
    for main in Currency::ALL {
        let conv = Converter::new(main, Some(&table));
        let totals = reports::totals(&data.transactions, month(), &conv);
        let by_category: i64 =
            reports::by_category(&data.transactions, month(), TxKind::Expense, &conv)
                .iter()
                .map(|(_, v)| v)
                .sum();
        // Kurs sampel membagi habis, jadi pembulatan tidak memisahkan angka-angkanya.
        assert!(
            (by_category - totals.expense).abs() <= 1,
            "{main:?}: kategori {by_category} vs total {}",
            totals.expense
        );
        let points = reports::monthly_trend(&data.transactions, today(), 1, &conv);
        assert_eq!(points[0].totals, totals, "{main:?}");
        assert_eq!(
            reports::balance(&data.transactions, today(), &conv),
            totals.net(),
            "{main:?}"
        );
    }
}

#[test]
fn switching_the_main_currency_never_changes_stored_values() {
    let data = mixed();
    let before = serde_json::to_string(&data).unwrap();
    let table = sample_table();
    for main in Currency::ALL {
        let conv = Converter::new(main, Some(&table));
        let _ = reports::totals(&data.transactions, month(), &conv);
        let _ = reports::budget_statuses(&data, today(), &conv);
        let _ = reports::query(&data.transactions, &reports::Filter::default(), &conv);
    }
    assert_eq!(serde_json::to_string(&data).unwrap(), before);
    let amounts: Vec<(i64, Currency)> = data
        .transactions
        .iter()
        .map(|t| (t.amount, t.currency))
        .collect();
    assert_eq!(
        amounts,
        [
            (5_000_000, Currency::Idr),
            (800_000, Currency::Idr),
            (10_000, Currency::Usd),
            (15_000, Currency::Jpy)
        ]
    );
}

#[test]
fn small_amounts_are_summed_before_converting() {
    // 100 transaksi Rp80 = Rp8.000 = 0,50 USD. Dikonversi satu per satu akan menjadi 100 sen.
    let mut data = AppData::default();
    for i in 0..100 {
        ledger::upsert_transaction(
            &mut data,
            tx(
                &i.to_string(),
                TxKind::Expense,
                "exp-makanan",
                80,
                Currency::Idr,
            ),
        )
        .unwrap();
    }
    let table = sample_table();
    let usd = Converter::new(Currency::Usd, Some(&table));
    assert_eq!(
        reports::totals(&data.transactions, month(), &usd).expense,
        50
    );
}

#[test]
fn jpy_and_idr_results_are_whole_numbers_rounded_half_away() {
    let table = sample_table();
    // ¥1 = Rp106,67 -> Rp107; Rp1.000 = ¥9,375 -> ¥9; Rp1.200 = ¥11,25 -> ¥11; Rp1.280 = ¥12 tepat.
    assert_eq!(table.convert(1, Currency::Jpy, Currency::Idr), Some(107));
    assert_eq!(table.convert(1_000, Currency::Idr, Currency::Jpy), Some(9));
    assert_eq!(table.convert(1_200, Currency::Idr, Currency::Jpy), Some(11));
    assert_eq!(table.convert(1_280, Currency::Idr, Currency::Jpy), Some(12));
    // 0,5 yen tidak ada; 1 sen = ¥1,5 -> ¥2 (menjauhi nol), pengeluaran negatif simetris.
    assert_eq!(table.convert(1, Currency::Usd, Currency::Jpy), Some(2));
    assert_eq!(table.convert(-1, Currency::Usd, Currency::Jpy), Some(-2));
}

// ---------- Kurs tidak tersedia ----------

#[test]
fn missing_rates_are_reported_and_never_silently_zeroed() {
    let mut data = mixed();
    ledger::set_budget(
        &mut data,
        "2026-12",
        "exp-makanan",
        2_000_000,
        Currency::Idr,
    )
    .unwrap();
    let none = Converter::new(Currency::Idr, None);
    let t = reports::totals(&data.transactions, month(), &none);
    // Hanya yang IDR yang dihitung; sisanya ditandai belum lengkap.
    assert_eq!((t.income, t.expense), (5_000_000, 800_000));
    assert!(t.incomplete);
    assert_eq!(reports::unconverted_count(&data.transactions, &none), 2);
    let status = &reports::budget_statuses(&data, today(), &none)[0];
    assert!(status.incomplete);
    assert_eq!(status.spent, 800_000);

    let table = sample_table();
    let with = Converter::new(Currency::Idr, Some(&table));
    assert_eq!(reports::unconverted_count(&data.transactions, &with), 0);
    assert!(!reports::budget_statuses(&data, today(), &with)[0].incomplete);
}

#[test]
fn idr_only_data_needs_no_rates_at_all() {
    let mut data = AppData::default();
    ledger::upsert_transaction(
        &mut data,
        tx("a", TxKind::Income, "inc-gaji", 1_000_000, Currency::Idr),
    )
    .unwrap();
    let none = Converter::new(Currency::Idr, None);
    let t = reports::totals(&data.transactions, month(), &none);
    assert_eq!(t.income, 1_000_000);
    assert!(!t.incomplete);
    assert_eq!(reports::unconverted_count(&data.transactions, &none), 0);
}

// ---------- Urutan ----------

#[test]
fn sorting_by_amount_compares_converted_values() {
    let mut data = AppData::default();
    for t in [
        tx(
            "idr",
            TxKind::Expense,
            "exp-makanan",
            150_000,
            Currency::Idr,
        ),
        tx("usd", TxKind::Expense, "exp-makanan", 1_000, Currency::Usd), // Rp160.000
        tx("jpy", TxKind::Expense, "exp-makanan", 1_000, Currency::Jpy), // Rp106.667
    ] {
        ledger::upsert_transaction(&mut data, t).unwrap();
    }
    let table = sample_table();
    let conv = Converter::new(Currency::Idr, Some(&table));
    let ids = |sort| {
        let f = reports::Filter {
            sort,
            ..Default::default()
        };
        reports::query(&data.transactions, &f, &conv)
            .iter()
            .map(|t| t.id.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(reports::SortOrder::Largest), ["usd", "idr", "jpy"]);
    assert_eq!(ids(reports::SortOrder::Smallest), ["jpy", "idr", "usd"]);
}

// ---------- Anggaran dan target tabungan ----------

#[test]
fn budget_progress_uses_the_budget_currency_not_the_main_currency() {
    let mut data = AppData::default();
    ledger::set_budget(&mut data, "2026-12", "exp-makanan", 10_000, Currency::Usd).unwrap(); // 100,00 USD
    ledger::upsert_transaction(
        &mut data,
        tx("a", TxKind::Expense, "exp-makanan", 800_000, Currency::Idr), // 50,00 USD
    )
    .unwrap();
    let table = sample_table();
    let mut seen = Vec::new();
    for main in Currency::ALL {
        let conv = Converter::new(main, Some(&table));
        let s = reports::budget_statuses(&data, today(), &conv).remove(0);
        assert_eq!(s.currency, Currency::Usd);
        seen.push((s.limit, s.spent, s.level));
    }
    assert!(seen
        .iter()
        .all(|x| *x == (10_000, 5_000, reports::BudgetLevel::Normal)));
}

#[test]
fn budget_currency_is_locked_once_created() {
    let mut data = AppData::default();
    ledger::set_budget(&mut data, "2026-12", "exp-makanan", 100_000, Currency::Idr).unwrap();
    // Nominal boleh diubah dalam mata uang yang sama...
    ledger::set_budget(&mut data, "2026-12", "exp-makanan", 200_000, Currency::Idr).unwrap();
    assert_eq!(data.budgets[0].limit, 200_000);
    // ...tetapi mata uangnya tidak boleh diganti (nominal akan salah tafsir).
    assert!(ledger::set_budget(&mut data, "2026-12", "exp-makanan", 5_000, Currency::Usd).is_err());
    assert_eq!(
        (data.budgets[0].limit, data.budgets[0].currency),
        (200_000, Currency::Idr)
    );
    // Bulan lain bebas memilih.
    ledger::set_budget(&mut data, "2027-01", "exp-makanan", 5_000, Currency::Usd).unwrap();
    // Salin dari bulan sebelumnya membawa mata uangnya.
    ledger::copy_budgets(&mut data, "2027-01", "2027-02").unwrap();
    let copied = data.budgets.iter().find(|b| b.month == "2027-02").unwrap();
    assert_eq!((copied.limit, copied.currency), (5_000, Currency::Usd));
}

#[test]
fn goal_currency_is_locked_once_created() {
    let mut data = AppData::default();
    let goal = |currency, target, saved| SavingsGoal {
        id: "g".into(),
        name: "Liburan".into(),
        target,
        saved,
        currency,
        icon: "target".into(),
        color: [1, 2, 3],
    };
    ledger::upsert_goal(&mut data, goal(Currency::Eur, 200_000, 0)).unwrap();
    ledger::contribute(&mut data, "g", 12_550).unwrap();
    assert_eq!(data.goals[0].saved, 12_550); // 125,50 EUR
                                             // Mengedit dengan mata uang lain tidak mengubah mata uang target yang tersimpan.
    ledger::upsert_goal(&mut data, goal(Currency::Idr, 300_000, 12_550)).unwrap();
    assert_eq!(data.goals[0].currency, Currency::Eur);
    assert_eq!(data.goals[0].target, 300_000);
    assert!((data.goals[0].progress() - 12_550.0 / 300_000.0).abs() < 1e-6);
}

#[test]
fn limits_apply_to_minor_units() {
    let mut data = AppData::default();
    let too_big = tx(
        "x",
        TxKind::Expense,
        "exp-makanan",
        crate::models::MAX_AMOUNT + 1,
        Currency::Usd,
    );
    assert!(ledger::upsert_transaction(&mut data, too_big).is_err());
    let max = tx(
        "y",
        TxKind::Expense,
        "exp-makanan",
        crate::models::MAX_AMOUNT,
        Currency::Usd,
    );
    assert!(ledger::upsert_transaction(&mut data, max).is_ok());
    let table = sample_table();
    // Total sangat besar tidak membuat program panik; hasil yang meluap = tidak lengkap.
    let usd_to_idr = Converter::new(Currency::Idr, Some(&table));
    let t = reports::totals(&data.transactions, month(), &usd_to_idr);
    assert!(t.incomplete || t.expense > 0);
}

#[test]
fn currencies_in_use_lists_each_currency_once() {
    let mut data = mixed();
    assert_eq!(
        ledger::currencies_in_use(&data),
        [Currency::Idr, Currency::Usd, Currency::Jpy]
    );
    ledger::set_budget(&mut data, "2026-12", "exp-makanan", 5, Currency::Sgd).unwrap();
    assert!(ledger::currencies_in_use(&data).contains(&Currency::Sgd));
    assert_eq!(
        ledger::currencies_in_use(&AppData::default()),
        Vec::<Currency>::new()
    );
}

// ---------- Data lama ----------

/// Bentuk file versi 1: sama dengan v2 tanpa field mata uang dan pengaturan barunya.
pub(crate) fn as_v1_json(data: &AppData) -> String {
    let mut value = serde_json::to_value(data).unwrap();
    value["schema_version"] = 1.into();
    let object = value.as_object_mut().unwrap();
    for key in ["transactions", "budgets", "goals"] {
        for item in object.get_mut(key).unwrap().as_array_mut().unwrap() {
            item.as_object_mut().unwrap().remove("currency");
        }
    }
    let settings = object.get_mut("settings").unwrap().as_object_mut().unwrap();
    settings.remove("main_currency");
    settings.remove("auto_update_rates");
    serde_json::to_string_pretty(&value).unwrap()
}

fn legacy_data() -> AppData {
    let mut data = AppData::default();
    for t in [
        tx("a", TxKind::Income, "inc-gaji", 5_000_000, Currency::Idr),
        tx(
            "b",
            TxKind::Expense,
            "exp-makanan",
            1_250_000,
            Currency::Idr,
        ),
    ] {
        ledger::upsert_transaction(&mut data, t).unwrap();
    }
    ledger::set_budget(
        &mut data,
        "2026-12",
        "exp-makanan",
        2_000_000,
        Currency::Idr,
    )
    .unwrap();
    ledger::upsert_goal(
        &mut data,
        SavingsGoal {
            id: "g".into(),
            name: "Laptop".into(),
            target: 10_000_000,
            saved: 2_500_000,
            currency: Currency::Idr,
            icon: "laptop".into(),
            color: [1, 2, 3],
        },
    )
    .unwrap();
    data
}

#[test]
fn version_1_files_load_as_idr_with_identical_amounts() {
    let original = legacy_data();
    let json = as_v1_json(&original);
    for field in ["\"currency\"", "main_currency", "auto_update_rates"] {
        assert!(!json.contains(field), "file lama seharusnya tanpa {field}");
    }
    assert!(json.contains("\"schema_version\": 1"));

    let mut loaded: AppData = serde_json::from_str(&json).unwrap();
    ledger::validate(&loaded).unwrap();
    assert_eq!(loaded.schema_version, 1);
    assert!(loaded
        .transactions
        .iter()
        .all(|t| t.currency == Currency::Idr));
    assert!(loaded.budgets.iter().all(|b| b.currency == Currency::Idr));
    assert!(loaded.goals.iter().all(|g| g.currency == Currency::Idr));
    assert_eq!(loaded.settings.main_currency, Currency::Idr);
    assert!(loaded.settings.auto_update_rates);

    ledger::upgrade(&mut loaded);
    assert_eq!(loaded.schema_version, crate::models::SCHEMA_VERSION);
    // Setelah dinaikkan, isinya sama persis dengan data aslinya.
    assert_eq!(loaded, original);
}

#[test]
fn legacy_data_produces_the_same_numbers_without_any_rates() {
    let data = legacy_data();
    let loaded: AppData = serde_json::from_str(&as_v1_json(&data)).unwrap();
    let none = Converter::new(Currency::Idr, None);
    let t = reports::totals(&loaded.transactions, month(), &none);
    assert_eq!(
        (t.income, t.expense, t.incomplete),
        (5_000_000, 1_250_000, false)
    );
    let s = &reports::budget_statuses(&loaded, today(), &none)[0];
    assert_eq!(
        (s.limit, s.spent, s.incomplete),
        (2_000_000, 1_250_000, false)
    );
    assert_eq!(loaded.goals[0].remaining(), 7_500_000);
}

#[test]
fn files_from_a_newer_version_are_still_refused() {
    let mut data = legacy_data();
    data.schema_version = crate::models::SCHEMA_VERSION + 1;
    assert!(ledger::validate(&data).is_err());
}

#[test]
fn unknown_currency_code_is_a_data_error_not_silently_idr() {
    let json = serde_json::to_string(&legacy_data()).unwrap().replacen(
        "\"currency\":\"IDR\"",
        "\"currency\":\"CHF\"",
        1,
    );
    assert!(serde_json::from_str::<AppData>(&json).is_err());
}

#[test]
fn rate_table_sample_is_valid() {
    let t: RateTable = sample_table();
    assert!(t.validate().is_ok());
}
