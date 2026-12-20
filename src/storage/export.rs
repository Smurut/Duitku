//! Ekspor CSV (transaksi) dan JSON (backup seluruh data).

use std::path::Path;

use std::borrow::Cow;

use super::json::{to_json, write_atomic};
use crate::i18n::{t, tf, Key};
use crate::models::{AppData, Transaction};
use crate::services::ledger::find_category;

/// Cegah teks dianggap rumus oleh Excel.
fn safe_cell(text: &str) -> String {
    if text.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{text}")
    } else {
        text.to_owned()
    }
}

pub fn transactions_csv(data: &AppData, txs: &[&Transaction]) -> Result<Vec<u8>, String> {
    let delimiter = if data.settings.csv_semicolon {
        b';'
    } else {
        b','
    };
    // BOM UTF-8 supaya Excel membaca huruf non-ASCII dengan benar.
    let mut writer = csv::WriterBuilder::new()
        .delimiter(delimiter)
        .terminator(csv::Terminator::CRLF)
        .from_writer(b"\xEF\xBB\xBF".to_vec());
    let err = |e: csv::Error| e.to_string();
    writer
        .write_record([
            t(Key::DetailId),
            t(Key::FieldDate),
            t(Key::DetailKind),
            t(Key::DetailName),
            t(Key::FieldCategory),
            t(Key::FldAmount),
            t(Key::CsvMethod),
            t(Key::FieldDescription),
            t(Key::DetailNote),
        ])
        .map_err(err)?;
    for tx in txs {
        let category =
            find_category(data, &tx.category_id).map_or(Cow::Borrowed("?"), |c| c.display_name());
        writer
            .write_record([
                tx.id.as_str(),
                &tx.date.format("%Y-%m-%d").to_string(),
                tx.kind.label(),
                &safe_cell(&tx.name),
                &safe_cell(&category),
                &tx.amount.to_string(),
                tx.method.label(),
                &safe_cell(&tx.description),
                &safe_cell(&tx.note),
            ])
            .map_err(err)?;
    }
    writer.into_inner().map_err(|e| e.to_string())
}

pub fn export_csv(path: &Path, data: &AppData, txs: &[&Transaction]) -> Result<(), String> {
    write_atomic(path, &transactions_csv(data, txs)?)
        .map_err(|e| tf(Key::ErrWriteCsv, &[("error", &e)]))
}

pub fn export_backup(path: &Path, data: &AppData) -> Result<(), String> {
    write_atomic(path, &to_json(data)?).map_err(|e| tf(Key::ErrWriteBackup, &[("error", &e)]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{PaymentMethod, TxKind};
    use crate::storage::json::read_data;

    fn data() -> AppData {
        let mut data = AppData::default();
        data.transactions.push(Transaction {
            id: "1".into(),
            name: "=HYPERLINK(1); \"kopi\", susu".into(),
            amount: 18_000,
            kind: TxKind::Expense,
            category_id: "exp-makanan".into(),
            date: chrono::NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
            method: PaymentMethod::EWallet,
            description: "baris\nbaru".into(),
            note: String::new(),
        });
        data
    }

    #[test]
    fn csv_round_trips_special_characters() {
        for semicolon in [true, false] {
            let mut d = data();
            d.settings.csv_semicolon = semicolon;
            let refs: Vec<&Transaction> = d.transactions.iter().collect();
            let bytes = transactions_csv(&d, &refs).unwrap();
            assert!(bytes.starts_with(b"\xEF\xBB\xBF"));
            let mut reader = csv::ReaderBuilder::new()
                .delimiter(if semicolon { b';' } else { b',' })
                .from_reader(&bytes[3..]);
            let row = reader.records().next().unwrap().unwrap();
            assert_eq!(&row[3], "'=HYPERLINK(1); \"kopi\", susu");
            assert_eq!(&row[5], "18000");
            assert_eq!(&row[7], "baris\nbaru");
        }
    }

    #[test]
    fn csv_headers_and_labels_follow_language() {
        use crate::i18n::{set_language, Language};
        let d = data();
        let refs: Vec<&Transaction> = d.transactions.iter().collect();
        set_language(Language::En);
        let bytes = transactions_csv(&d, &refs).unwrap();
        set_language(Language::Id);
        let mut reader = csv::ReaderBuilder::new()
            .delimiter(b';')
            .from_reader(&bytes[3..]);
        let headers: Vec<String> = reader
            .headers()
            .unwrap()
            .iter()
            .map(str::to_owned)
            .collect();
        assert_eq!(
            headers,
            [
                "ID",
                "Date",
                "Type",
                "Name",
                "Category",
                "Amount",
                "Payment Method",
                "Description",
                "Note"
            ]
        );
        let row = reader.records().next().unwrap().unwrap();
        assert_eq!((&row[2], &row[4], &row[6]), ("Expense", "Food", "E-Wallet"));
        // Data aslinya tidak berubah; hanya tampilannya.
        assert_eq!(d.transactions[0].category_id, "exp-makanan");
    }

    #[test]
    fn csv_is_indonesian_by_default() {
        let d = data();
        let refs: Vec<&Transaction> = d.transactions.iter().collect();
        let bytes = transactions_csv(&d, &refs).unwrap();
        let mut reader = csv::ReaderBuilder::new()
            .delimiter(b';')
            .from_reader(&bytes[3..]);
        let headers: Vec<String> = reader
            .headers()
            .unwrap()
            .iter()
            .map(str::to_owned)
            .collect();
        assert_eq!(headers[1], "Tanggal");
        assert_eq!(headers[6], "Metode Pembayaran");
        let row = reader.records().next().unwrap().unwrap();
        assert_eq!((&row[2], &row[4]), ("Pengeluaran", "Makanan"));
    }

    #[test]
    fn backup_restores_identically() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("backup.json");
        export_backup(&path, &data()).unwrap();
        assert_eq!(read_data(&path).unwrap(), data());
    }
}
