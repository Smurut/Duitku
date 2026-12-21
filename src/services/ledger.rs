//! Semua perubahan data lewat sini agar selalu tervalidasi.

use std::collections::HashSet;

use chrono::{Datelike, NaiveDate};

use crate::currency::Currency;
use crate::i18n::{t, tf, Key};
use crate::models::{
    AppData, Budget, Category, SavingsGoal, Transaction, TxKind, MAX_AMOUNT, SCHEMA_VERSION,
};

pub type Result<T = ()> = std::result::Result<T, String>;

pub const MAX_NAME: usize = 80;
pub const MAX_TEXT: usize = 500;

pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

fn clean_name(name: &str, what: Key) -> Result<String> {
    let what = t(what);
    let name = name.trim();
    if name.is_empty() {
        return Err(tf(Key::ErrEmpty, &[("what", &what)]));
    }
    if name.chars().count() > MAX_NAME {
        return Err(tf(Key::ErrMaxChars, &[("what", &what), ("max", &MAX_NAME)]));
    }
    Ok(name.to_owned())
}

fn positive(amount: i64, what: Key) -> Result {
    let what = t(what);
    if amount <= 0 {
        Err(tf(Key::ErrPositive, &[("what", &what)]))
    } else if amount > MAX_AMOUNT {
        Err(tf(Key::ErrTooLarge, &[("what", &what)]))
    } else {
        Ok(())
    }
}

fn valid_date(date: NaiveDate) -> Result {
    if (1970..=2200).contains(&date.year()) {
        Ok(())
    } else {
        Err(t(Key::ErrDateRange).into())
    }
}

pub fn find_category<'a>(data: &'a AppData, id: &str) -> Option<&'a Category> {
    data.categories.iter().find(|c| c.id == id)
}

// ---------- Transaksi ----------

/// Tambah transaksi baru, atau ganti yang ber-ID sama.
pub fn upsert_transaction(data: &mut AppData, mut tx: Transaction) -> Result {
    tx.name = clean_name(&tx.name, Key::FldTxName)?;
    positive(tx.amount, Key::FldAmount)?;
    valid_date(tx.date)?;
    tx.description = tx.description.trim().to_owned();
    tx.note = tx.note.trim().to_owned();
    if tx.description.chars().count() > MAX_TEXT || tx.note.chars().count() > MAX_TEXT {
        return Err(tf(Key::ErrTextTooLong, &[("max", &MAX_TEXT)]));
    }
    match find_category(data, &tx.category_id) {
        Some(c) if c.kind == tx.kind => {}
        _ => return Err(t(Key::ErrCategoryMismatch).into()),
    }
    match data.transactions.iter_mut().find(|t| t.id == tx.id) {
        Some(existing) => *existing = tx,
        None => data.transactions.push(tx),
    }
    Ok(())
}

pub fn delete_transaction(data: &mut AppData, id: &str) -> Result {
    let before = data.transactions.len();
    data.transactions.retain(|t| t.id != id);
    if data.transactions.len() == before {
        Err(t(Key::ErrTxNotFound).into())
    } else {
        Ok(())
    }
}

// ---------- Kategori ----------

pub fn upsert_category(data: &mut AppData, mut category: Category) -> Result {
    category.name = clean_name(&category.name, Key::FldCategoryName)?;
    // Kategori bawaan yang hanya dipilih lewat terjemahannya tetap disimpan dengan nama aslinya.
    category.name = Category::canonical_name(&category.id, &category.name);
    let duplicate = data
        .categories
        .iter()
        .any(|c| c.id != category.id && c.kind == category.kind && c.has_name(&category.name));
    if duplicate {
        return Err(tf(
            Key::ErrCategoryExists,
            &[
                ("kind", &category.kind.label().to_lowercase()),
                ("name", &category.name),
            ],
        ));
    }
    match data.categories.iter_mut().find(|c| c.id == category.id) {
        Some(existing) => {
            if existing.kind != category.kind {
                return Err(t(Key::ErrKindChange).into());
            }
            *existing = category;
        }
        None => data.categories.push(category),
    }
    Ok(())
}

pub fn category_usage(data: &AppData, id: &str) -> usize {
    data.transactions
        .iter()
        .filter(|t| t.category_id == id)
        .count()
}

/// Kategori hanya bisa dihapus bila tidak dipakai transaksi.
/// Anggaran untuk kategori itu ikut terhapus.
pub fn delete_category(data: &mut AppData, id: &str) -> Result {
    let kind = find_category(data, id)
        .ok_or(t(Key::ErrCategoryNotFound))?
        .kind;
    let used = category_usage(data, id);
    if used > 0 {
        return Err(tf(Key::ErrCategoryInUse, &[("count", &used)]));
    }
    if data.categories.iter().filter(|c| c.kind == kind).count() <= 1 {
        return Err(t(Key::ErrLastCategory).into());
    }
    data.categories.retain(|c| c.id != id);
    data.budgets.retain(|b| b.category_id != id);
    Ok(())
}

// ---------- Anggaran ----------

pub fn month_key(date: NaiveDate) -> String {
    format!("{:04}-{:02}", date.year(), date.month())
}

fn valid_month_key(key: &str) -> bool {
    NaiveDate::parse_from_str(&format!("{key}-01"), "%Y-%m-%d")
        .map(|d| month_key(d) == key)
        .unwrap_or(false)
}

/// Anggaran baru memakai `currency`; anggaran yang sudah ada hanya diubah nominalnya dan
/// mata uangnya tetap (dikunci saat dibuat).
pub fn set_budget(
    data: &mut AppData,
    month: &str,
    category_id: &str,
    limit: i64,
    currency: Currency,
) -> Result {
    positive(limit, Key::FldBudgetLimit)?;
    if !valid_month_key(month) {
        return Err(t(Key::ErrBudgetMonth).into());
    }
    match find_category(data, category_id) {
        Some(c) if c.kind == TxKind::Expense => {}
        _ => return Err(t(Key::ErrBudgetExpenseOnly).into()),
    }
    match data
        .budgets
        .iter_mut()
        .find(|b| b.month == month && b.category_id == category_id)
    {
        Some(b) if b.currency != currency => return Err(t(Key::CurLocked).into()),
        Some(b) => b.limit = limit,
        None => data.budgets.push(Budget {
            month: month.to_owned(),
            category_id: category_id.to_owned(),
            limit,
            currency,
        }),
    }
    Ok(())
}

pub fn delete_budget(data: &mut AppData, month: &str, category_id: &str) -> Result {
    data.budgets
        .retain(|b| !(b.month == month && b.category_id == category_id));
    Ok(())
}

/// Salin anggaran bulan lain; kategori yang sudah punya anggaran tidak ditimpa.
pub fn copy_budgets(data: &mut AppData, from: &str, to: &str) -> Result<usize> {
    let existing: HashSet<String> = data
        .budgets
        .iter()
        .filter(|b| b.month == to)
        .map(|b| b.category_id.clone())
        .collect();
    let copies: Vec<Budget> = data
        .budgets
        .iter()
        .filter(|b| b.month == from && !existing.contains(&b.category_id))
        .map(|b| Budget {
            month: to.to_owned(),
            ..b.clone()
        })
        .collect();
    if copies.is_empty() {
        return Err(t(Key::ErrNothingToCopy).into());
    }
    let count = copies.len();
    data.budgets.extend(copies);
    Ok(count)
}

// ---------- Target tabungan ----------

pub fn upsert_goal(data: &mut AppData, mut goal: SavingsGoal) -> Result {
    goal.name = clean_name(&goal.name, Key::FldGoalName)?;
    positive(goal.target, Key::FldGoalTarget)?;
    if !(0..=MAX_AMOUNT).contains(&goal.saved) {
        return Err(t(Key::ErrSavedInvalid).into());
    }
    match data.goals.iter_mut().find(|g| g.id == goal.id) {
        Some(existing) => {
            // Mata uang target dikunci saat dibuat.
            goal.currency = existing.currency;
            *existing = goal;
        }
        None => data.goals.push(goal),
    }
    Ok(())
}

/// `delta` positif menambah tabungan, negatif menarik.
pub fn contribute(data: &mut AppData, id: &str, delta: i64) -> Result {
    let goal = data
        .goals
        .iter_mut()
        .find(|g| g.id == id)
        .ok_or(t(Key::ErrGoalNotFound))?;
    if delta == 0 {
        return Err(tf(Key::ErrPositive, &[("what", &t(Key::FldAmount))]));
    }
    let next = goal.saved.saturating_add(delta);
    if next < 0 {
        return Err(t(Key::ErrWithdrawTooMuch).into());
    }
    if next > MAX_AMOUNT {
        return Err(tf(Key::ErrTooLarge, &[("what", &t(Key::FldAmount))]));
    }
    goal.saved = next;
    Ok(())
}

pub fn delete_goal(data: &mut AppData, id: &str) -> Result {
    data.goals.retain(|g| g.id != id);
    Ok(())
}

// ---------- Validasi seluruh data (dipakai saat memuat & restore) ----------

/// Naikkan data hasil baca ke versi terbaru. Tidak mengubah nominal apa pun: field mata
/// uang yang tidak ada di file lama sudah terisi IDR oleh `#[serde(default)]`.
pub fn upgrade(data: &mut AppData) {
    data.schema_version = SCHEMA_VERSION;
}

/// Mata uang yang dipakai oleh transaksi, anggaran, dan target tabungan.
pub fn currencies_in_use(data: &AppData) -> Vec<Currency> {
    let mut used: Vec<Currency> = data
        .transactions
        .iter()
        .map(|t| t.currency)
        .chain(data.budgets.iter().map(|b| b.currency))
        .chain(data.goals.iter().map(|g| g.currency))
        .collect();
    used.sort();
    used.dedup();
    used
}

pub fn validate(data: &AppData) -> Result {
    if data.schema_version > SCHEMA_VERSION {
        return Err(t(Key::ErrNewerVersion).into());
    }
    if data.schema_version == 0 {
        return Err(t(Key::ErrBadSchema).into());
    }
    let mut category_kinds = std::collections::HashMap::new();
    for c in &data.categories {
        clean_name(&c.name, Key::FldCategoryName)?;
        if category_kinds.insert(c.id.as_str(), c.kind).is_some() {
            return Err(tf(Key::ErrDupCategoryId, &[("id", &c.id)]));
        }
    }
    for kind in [TxKind::Income, TxKind::Expense] {
        if !data.categories.iter().any(|c| c.kind == kind) {
            return Err(tf(
                Key::ErrNoCategoryOfKind,
                &[("kind", &kind.label().to_lowercase())],
            ));
        }
    }
    let mut ids = HashSet::new();
    for tx in &data.transactions {
        let context = |e: String| tf(Key::ErrTxContext, &[("name", &tx.name), ("error", &e)]);
        if !ids.insert(tx.id.as_str()) {
            return Err(tf(Key::ErrDupTxId, &[("id", &tx.id)]));
        }
        clean_name(&tx.name, Key::DetailName).map_err(context)?;
        positive(tx.amount, Key::FldAmount).map_err(context)?;
        valid_date(tx.date).map_err(context)?;
        if category_kinds.get(tx.category_id.as_str()) != Some(&tx.kind) {
            return Err(context(t(Key::ErrTxCategoryInvalid).into()));
        }
    }
    let mut budget_keys = HashSet::new();
    for b in &data.budgets {
        positive(b.limit, Key::FldBudgetLimit)?;
        if !valid_month_key(&b.month)
            || category_kinds.get(b.category_id.as_str()) != Some(&TxKind::Expense)
            || !budget_keys.insert((b.month.as_str(), b.category_id.as_str()))
        {
            return Err(t(Key::ErrBudgetDataInvalid).into());
        }
    }
    let mut goal_ids = HashSet::new();
    for g in &data.goals {
        clean_name(&g.name, Key::FldGoalName)?;
        positive(g.target, Key::FldGoalTarget)?;
        if !(0..=MAX_AMOUNT).contains(&g.saved) || !goal_ids.insert(g.id.as_str()) {
            return Err(tf(Key::ErrGoalInvalid, &[("name", &g.name)]));
        }
    }
    Ok(())
}
