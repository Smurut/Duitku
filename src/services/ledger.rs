//! Semua perubahan data lewat sini agar selalu tervalidasi.

use std::collections::HashSet;

use chrono::{Datelike, NaiveDate};

use crate::models::{
    AppData, Budget, Category, SavingsGoal, Transaction, TxKind, MAX_AMOUNT, SCHEMA_VERSION,
};

pub type Result<T = ()> = std::result::Result<T, String>;

pub const MAX_NAME: usize = 80;
pub const MAX_TEXT: usize = 500;

pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

fn clean_name(name: &str, what: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(format!("{what} tidak boleh kosong."));
    }
    if name.chars().count() > MAX_NAME {
        return Err(format!("{what} maksimal {MAX_NAME} karakter."));
    }
    Ok(name.to_owned())
}

fn positive(amount: i64, what: &str) -> Result {
    if amount <= 0 {
        Err(format!("{what} harus lebih dari nol."))
    } else if amount > MAX_AMOUNT {
        Err(format!("{what} terlalu besar."))
    } else {
        Ok(())
    }
}

fn valid_date(date: NaiveDate) -> Result {
    if (1970..=2200).contains(&date.year()) {
        Ok(())
    } else {
        Err("Tanggal harus di antara tahun 1970 dan 2200.".into())
    }
}

pub fn find_category<'a>(data: &'a AppData, id: &str) -> Option<&'a Category> {
    data.categories.iter().find(|c| c.id == id)
}

// ---------- Transaksi ----------

/// Tambah transaksi baru, atau ganti yang ber-ID sama.
pub fn upsert_transaction(data: &mut AppData, mut tx: Transaction) -> Result {
    tx.name = clean_name(&tx.name, "Nama transaksi")?;
    positive(tx.amount, "Nominal")?;
    valid_date(tx.date)?;
    tx.description = tx.description.trim().to_owned();
    tx.note = tx.note.trim().to_owned();
    if tx.description.chars().count() > MAX_TEXT || tx.note.chars().count() > MAX_TEXT {
        return Err(format!("Deskripsi dan catatan maksimal {MAX_TEXT} karakter."));
    }
    match find_category(data, &tx.category_id) {
        Some(c) if c.kind == tx.kind => {}
        _ => return Err("Pilih kategori yang sesuai dengan jenis transaksi.".into()),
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
        Err("Transaksi tidak ditemukan.".into())
    } else {
        Ok(())
    }
}

// ---------- Kategori ----------

pub fn upsert_category(data: &mut AppData, mut category: Category) -> Result {
    category.name = clean_name(&category.name, "Nama kategori")?;
    let duplicate = data.categories.iter().any(|c| {
        c.id != category.id
            && c.kind == category.kind
            && c.name.to_lowercase() == category.name.to_lowercase()
    });
    if duplicate {
        return Err(format!(
            "Kategori {} \"{}\" sudah ada.",
            category.kind.label().to_lowercase(),
            category.name
        ));
    }
    match data.categories.iter_mut().find(|c| c.id == category.id) {
        Some(existing) => {
            if existing.kind != category.kind {
                return Err("Jenis kategori tidak dapat diubah.".into());
            }
            *existing = category;
        }
        None => data.categories.push(category),
    }
    Ok(())
}

pub fn category_usage(data: &AppData, id: &str) -> usize {
    data.transactions.iter().filter(|t| t.category_id == id).count()
}

/// Kategori hanya bisa dihapus bila tidak dipakai transaksi.
/// Anggaran untuk kategori itu ikut terhapus.
pub fn delete_category(data: &mut AppData, id: &str) -> Result {
    let kind = find_category(data, id).ok_or("Kategori tidak ditemukan.")?.kind;
    let used = category_usage(data, id);
    if used > 0 {
        return Err(format!("Kategori masih dipakai oleh {used} transaksi."));
    }
    if data.categories.iter().filter(|c| c.kind == kind).count() <= 1 {
        return Err("Minimal harus ada satu kategori untuk tiap jenis.".into());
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

pub fn set_budget(data: &mut AppData, month: &str, category_id: &str, limit: i64) -> Result {
    positive(limit, "Batas anggaran")?;
    if !valid_month_key(month) {
        return Err("Bulan anggaran tidak valid.".into());
    }
    match find_category(data, category_id) {
        Some(c) if c.kind == TxKind::Expense => {}
        _ => return Err("Anggaran hanya untuk kategori pengeluaran.".into()),
    }
    match data
        .budgets
        .iter_mut()
        .find(|b| b.month == month && b.category_id == category_id)
    {
        Some(b) => b.limit = limit,
        None => data.budgets.push(Budget {
            month: month.to_owned(),
            category_id: category_id.to_owned(),
            limit,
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
        .map(|b| Budget { month: to.to_owned(), ..b.clone() })
        .collect();
    if copies.is_empty() {
        return Err("Tidak ada anggaran yang bisa disalin.".into());
    }
    let count = copies.len();
    data.budgets.extend(copies);
    Ok(count)
}

// ---------- Target tabungan ----------

pub fn upsert_goal(data: &mut AppData, mut goal: SavingsGoal) -> Result {
    goal.name = clean_name(&goal.name, "Nama target")?;
    positive(goal.target, "Nominal target")?;
    if !(0..=MAX_AMOUNT).contains(&goal.saved) {
        return Err("Nominal terkumpul tidak valid.".into());
    }
    match data.goals.iter_mut().find(|g| g.id == goal.id) {
        Some(existing) => *existing = goal,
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
        .ok_or("Target tidak ditemukan.")?;
    if delta == 0 {
        return Err("Nominal harus lebih dari nol.".into());
    }
    let next = goal.saved.saturating_add(delta);
    if next < 0 {
        return Err("Penarikan melebihi dana yang terkumpul.".into());
    }
    if next > MAX_AMOUNT {
        return Err("Nominal terlalu besar.".into());
    }
    goal.saved = next;
    Ok(())
}

pub fn delete_goal(data: &mut AppData, id: &str) -> Result {
    data.goals.retain(|g| g.id != id);
    Ok(())
}

// ---------- Validasi seluruh data (dipakai saat memuat & restore) ----------

pub fn validate(data: &AppData) -> Result {
    if data.schema_version > SCHEMA_VERSION {
        return Err("File dibuat oleh versi DuitKu yang lebih baru.".into());
    }
    if data.schema_version == 0 {
        return Err("Versi format data tidak valid.".into());
    }
    let mut category_kinds = std::collections::HashMap::new();
    for c in &data.categories {
        clean_name(&c.name, "Nama kategori")?;
        if category_kinds.insert(c.id.as_str(), c.kind).is_some() {
            return Err(format!("ID kategori ganda: {}", c.id));
        }
    }
    for kind in [TxKind::Income, TxKind::Expense] {
        if !data.categories.iter().any(|c| c.kind == kind) {
            return Err(format!("Tidak ada kategori {}.", kind.label().to_lowercase()));
        }
    }
    let mut ids = HashSet::new();
    for t in &data.transactions {
        let context = |e: String| format!("Transaksi \"{}\": {e}", t.name);
        if !ids.insert(t.id.as_str()) {
            return Err(format!("ID transaksi ganda: {}", t.id));
        }
        clean_name(&t.name, "Nama").map_err(context)?;
        positive(t.amount, "Nominal").map_err(context)?;
        valid_date(t.date).map_err(context)?;
        if category_kinds.get(t.category_id.as_str()) != Some(&t.kind) {
            return Err(context("kategori tidak ditemukan atau tidak sesuai.".into()));
        }
    }
    let mut budget_keys = HashSet::new();
    for b in &data.budgets {
        positive(b.limit, "Batas anggaran")?;
        if !valid_month_key(&b.month)
            || category_kinds.get(b.category_id.as_str()) != Some(&TxKind::Expense)
            || !budget_keys.insert((b.month.as_str(), b.category_id.as_str()))
        {
            return Err("Data anggaran tidak valid.".into());
        }
    }
    let mut goal_ids = HashSet::new();
    for g in &data.goals {
        clean_name(&g.name, "Nama target")?;
        positive(g.target, "Nominal target")?;
        if !(0..=MAX_AMOUNT).contains(&g.saved) || !goal_ids.insert(g.id.as_str()) {
            return Err(format!("Target tabungan \"{}\" tidak valid.", g.name));
        }
    }
    Ok(())
}
