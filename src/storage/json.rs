//! Penyimpanan JSON yang aman:
//! tulis ke file sementara, paksa ke disk, simpan salinan `.bak`, lalu ganti nama.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use chrono::Local;

use crate::currency::RateTable;
use crate::i18n::{t, tf, Key, Language};
use crate::models::AppData;
use crate::services::ledger;

const DATA_FILE: &str = "duitku-data.json";
const RATES_FILE: &str = "duitku-rates.json";
/// Salinan file data versi 1 yang dibuat sekali sebelum data ditingkatkan ke versi 2.
const V1_COPY: &str = "duitku-data.v1-backup.json";

#[derive(Debug)]
pub enum LoadError {
    Io(io::Error),
    Invalid(String),
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => f.write_str(&tf(Key::ErrFileRead, &[("error", e)])),
            Self::Invalid(e) => f.write_str(&tf(Key::ErrFileInvalid, &[("error", e)])),
        }
    }
}

/// Lokasi data: `%APPDATA%\DuitKu` di Windows.
/// Variabel lingkungan `DUITKU_DATA_DIR` dapat menggantinya.
pub fn default_dir() -> Result<PathBuf, String> {
    if let Some(dir) = std::env::var_os("DUITKU_DATA_DIR").filter(|d| !d.is_empty()) {
        return Ok(PathBuf::from(dir));
    }
    dirs::data_dir()
        .map(|d| d.join("DuitKu"))
        .ok_or_else(|| t(Key::ErrNoDataDir).to_owned())
}

/// Baca dan validasi file data (dipakai untuk memuat maupun restore).
pub fn read_data(path: &Path) -> Result<AppData, LoadError> {
    let bytes = fs::read(path).map_err(LoadError::Io)?;
    // Notepad kadang menambahkan BOM.
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    let mut data: AppData =
        serde_json::from_slice(bytes).map_err(|e| LoadError::Invalid(e.to_string()))?;
    ledger::validate(&data).map_err(LoadError::Invalid)?;
    // Hanya menaikkan nomor versi di memori; nominal dan mata uang (IDR) tidak berubah.
    ledger::upgrade(&mut data);
    Ok(data)
}

/// Bahasa pilihan pengguna, dibaca tanpa validasi penuh dari file data (atau salinan `.bak`
/// bila file utama rusak) agar layar error saat start pun memakai bahasa yang benar.
pub fn peek_language(dir: &Path) -> Language {
    for name in [DATA_FILE.to_owned(), format!("{DATA_FILE}.bak")] {
        let Ok(bytes) = fs::read(dir.join(name)) else {
            continue;
        };
        let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
        let Ok(value) = serde_json::from_slice::<serde_json::Value>(bytes) else {
            continue;
        };
        return value
            .pointer("/settings/language")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();
    }
    Language::default()
}

/// Tulis file secara atomik: file lama tetap utuh bila proses terputus.
pub fn write_atomic(path: &Path, contents: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    let mut tmp_name = path.as_os_str().to_owned();
    tmp_name.push(".tmp");
    let tmp = PathBuf::from(tmp_name);
    let result = File::create(&tmp)
        .and_then(|mut f| {
            f.write_all(contents)?;
            f.sync_all()
        })
        .and_then(|()| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

pub fn to_json(data: &AppData) -> Result<Vec<u8>, String> {
    serde_json::to_vec_pretty(data).map_err(|e| e.to_string())
}

#[derive(Debug)]
pub struct Storage {
    dir: PathBuf,
    /// Kunci agar dua jendela DuitKu tidak saling menimpa data.
    _lock: File,
}

impl Storage {
    pub fn open(dir: PathBuf) -> Result<Self, String> {
        fs::create_dir_all(&dir).map_err(|e| {
            tf(
                Key::ErrCreateDir,
                &[("path", &dir.display()), ("error", &e)],
            )
        })?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(dir.join("duitku.lock"))
            .map_err(|e| tf(Key::ErrLockFile, &[("error", &e)]))?;
        lock.try_lock()
            .map_err(|_| t(Key::ErrAlreadyOpen).to_owned())?;
        Ok(Self { dir, _lock: lock })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn data_path(&self) -> PathBuf {
        self.dir.join(DATA_FILE)
    }

    pub fn previous_path(&self) -> PathBuf {
        self.dir.join(format!("{DATA_FILE}.bak"))
    }

    pub fn rates_path(&self) -> PathBuf {
        self.dir.join(RATES_FILE)
    }

    /// Kurs tersimpan. File hilang, rusak, atau tidak masuk akal = tidak ada kurs
    /// (tidak pernah menggagalkan pemuatan data).
    pub fn load_rates(&self) -> Option<RateTable> {
        let bytes = fs::read(self.rates_path()).ok()?;
        let table: RateTable = serde_json::from_slice(&bytes).ok()?;
        table.validate().ok()?;
        Some(table)
    }

    pub fn save_rates(&self, table: &RateTable) -> Result<(), String> {
        let path = self.rates_path();
        let json = serde_json::to_vec_pretty(table).map_err(|e| e.to_string())?;
        write_atomic(&path, &json)
            .map_err(|e| tf(Key::ErrSave, &[("path", &path.display()), ("error", &e)]))
    }

    /// Bila file di disk masih versi 1, simpan salinannya sekali (tidak pernah ditimpa)
    /// sebelum aplikasi menulis versi 2.
    fn keep_v1_copy(&self) {
        let path = self.data_path();
        let copy = self.dir.join(V1_COPY);
        if copy.exists() {
            return;
        }
        let Ok(bytes) = fs::read(&path) else { return };
        let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
        let version = serde_json::from_slice::<serde_json::Value>(bytes)
            .ok()
            .and_then(|v| v.get("schema_version").and_then(|n| n.as_u64()));
        if version == Some(1) {
            let _ = write_atomic(&copy, bytes);
        }
    }

    /// File belum ada = data awal kosong. File rusak = error, tidak disentuh.
    pub fn load(&self) -> Result<AppData, LoadError> {
        self.keep_v1_copy();
        match read_data(&self.data_path()) {
            Err(LoadError::Io(e)) if e.kind() == io::ErrorKind::NotFound => {
                // File utama hilang tetapi salinan ada: jangan diam-diam mulai kosong.
                if self.previous_path().exists() {
                    Err(LoadError::Invalid(t(Key::ErrMainMissing).into()))
                } else {
                    Ok(AppData::default())
                }
            }
            other => other,
        }
    }

    pub fn save(&self, data: &AppData) -> Result<(), String> {
        let json = to_json(data)?;
        let path = self.data_path();
        let fail = |e: io::Error| tf(Key::ErrSave, &[("path", &path.display()), ("error", &e)]);
        // Salin versi lama yang masih sehat sebelum diganti.
        if read_data(&path).is_ok() {
            let old = fs::read(&path).map_err(fail)?;
            write_atomic(&self.previous_path(), &old).map_err(fail)?;
        }
        write_atomic(&path, &json).map_err(fail)
    }

    /// Simpan salinan pengaman bertanggal (sebelum restore/reset).
    pub fn safety_backup(&self, data: &AppData, reason: &str) -> Result<PathBuf, String> {
        let name = format!("{reason}-{}.json", Local::now().format("%Y%m%d-%H%M%S-%3f"));
        let path = self.dir.join("backups").join(name);
        write_atomic(&path, &to_json(data)?)
            .map_err(|e| tf(Key::ErrSafetyBackup, &[("error", &e)]))?;
        Ok(path)
    }

    /// Amankan file rusak dengan nama lain agar isinya tidak hilang.
    pub fn quarantine(&self) -> Result<Option<PathBuf>, String> {
        let path = self.data_path();
        if !path.exists() {
            return Ok(None);
        }
        let target = self.dir.join(format!(
            "duitku-data.rusak-{}.json",
            Local::now().format("%Y%m%d-%H%M%S-%3f")
        ));
        fs::copy(&path, &target).map_err(|e| tf(Key::ErrQuarantine, &[("error", &e)]))?;
        Ok(Some(target))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::currency::Currency;
    use crate::models::{PaymentMethod, Transaction, TxKind};

    fn with_one_transaction() -> AppData {
        let mut data = AppData::default();
        data.transactions.push(Transaction {
            id: "1".into(),
            name: "Makan siang".into(),
            amount: 25_000,
            kind: TxKind::Expense,
            category_id: "exp-makanan".into(),
            date: chrono::NaiveDate::from_ymd_opt(2026, 12, 17).unwrap(),
            method: PaymentMethod::Qris,
            currency: Default::default(),
            description: String::new(),
            note: "enak".into(),
        });
        data
    }

    #[test]
    fn missing_file_gives_empty_data_and_round_trips() {
        let tmp = tempfile::tempdir().unwrap();
        let storage = Storage::open(tmp.path().to_owned()).unwrap();
        assert_eq!(storage.load().unwrap(), AppData::default());
        let data = with_one_transaction();
        storage.save(&data).unwrap();
        drop(storage);
        // Buka lagi seperti aplikasi dijalankan ulang.
        let storage = Storage::open(tmp.path().to_owned()).unwrap();
        assert_eq!(storage.load().unwrap(), data);
    }

    #[test]
    fn keeps_previous_version() {
        let tmp = tempfile::tempdir().unwrap();
        let storage = Storage::open(tmp.path().to_owned()).unwrap();
        storage.save(&AppData::default()).unwrap();
        storage.save(&with_one_transaction()).unwrap();
        assert_eq!(
            read_data(&storage.previous_path()).unwrap(),
            AppData::default()
        );
    }

    #[test]
    fn corrupt_file_is_reported_and_preserved() {
        let tmp = tempfile::tempdir().unwrap();
        let storage = Storage::open(tmp.path().to_owned()).unwrap();
        storage.save(&with_one_transaction()).unwrap();
        storage.save(&with_one_transaction()).unwrap();
        fs::write(storage.data_path(), b"{ rusak").unwrap();
        assert!(matches!(storage.load(), Err(LoadError::Invalid(_))));
        assert_eq!(fs::read(storage.data_path()).unwrap(), b"{ rusak");
        let copy = storage.quarantine().unwrap().unwrap();
        assert_eq!(fs::read(copy).unwrap(), b"{ rusak");
        // Menyimpan setelahnya tidak boleh menimpa .bak sehat dengan isi rusak.
        storage.save(&AppData::default()).unwrap();
        assert_eq!(
            read_data(&storage.previous_path()).unwrap(),
            with_one_transaction()
        );
    }

    #[test]
    fn missing_main_file_with_bak_is_an_error() {
        let tmp = tempfile::tempdir().unwrap();
        let storage = Storage::open(tmp.path().to_owned()).unwrap();
        storage.save(&AppData::default()).unwrap();
        storage.save(&AppData::default()).unwrap();
        fs::remove_file(storage.data_path()).unwrap();
        assert!(storage.load().is_err());
    }

    #[test]
    fn invalid_content_is_rejected() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("x.json");
        let mut data = with_one_transaction();
        data.transactions[0].amount = -1;
        fs::write(&path, to_json(&data).unwrap()).unwrap();
        assert!(matches!(read_data(&path), Err(LoadError::Invalid(_))));
        fs::write(&path, b"{}").unwrap();
        assert!(read_data(&path).is_err());
    }

    #[test]
    fn language_choice_persists_across_restarts() {
        let tmp = tempfile::tempdir().unwrap();
        let storage = Storage::open(tmp.path().to_owned()).unwrap();
        let mut data = with_one_transaction();
        assert_eq!(data.settings.language, Language::Id);
        data.settings.language = Language::En;
        storage.save(&data).unwrap();
        drop(storage);
        // Aplikasi dibuka kembali.
        assert_eq!(peek_language(tmp.path()), Language::En);
        let storage = Storage::open(tmp.path().to_owned()).unwrap();
        assert_eq!(storage.load().unwrap().settings.language, Language::En);
        let json = String::from_utf8(fs::read(storage.data_path()).unwrap()).unwrap();
        assert!(json.contains("\"language\": \"en\""));
    }

    #[test]
    fn files_saved_before_language_existed_still_load_as_indonesian() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("old.json");
        let mut value: serde_json::Value =
            serde_json::from_slice(&to_json(&with_one_transaction()).unwrap()).unwrap();
        value["settings"]
            .as_object_mut()
            .unwrap()
            .remove("language");
        fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        let data = read_data(&path).unwrap();
        assert_eq!(data.settings.language, Language::Id);
        assert_eq!(data.transactions.len(), 1);
        assert_eq!(peek_language(tmp.path()), Language::Id);
    }

    #[test]
    fn unknown_language_in_a_file_is_not_treated_as_corruption() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("future.json");
        let mut value: serde_json::Value =
            serde_json::from_slice(&to_json(&AppData::default()).unwrap()).unwrap();
        value["settings"]["language"] = "fr".into();
        fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        assert_eq!(read_data(&path).unwrap().settings.language, Language::Id);
    }

    #[test]
    fn language_is_read_from_backup_when_main_file_is_corrupt() {
        let tmp = tempfile::tempdir().unwrap();
        let storage = Storage::open(tmp.path().to_owned()).unwrap();
        let mut data = AppData::default();
        data.settings.language = Language::En;
        storage.save(&data).unwrap();
        storage.save(&data).unwrap();
        fs::write(storage.data_path(), b"{ rusak").unwrap();
        assert_eq!(peek_language(tmp.path()), Language::En);
        assert_eq!(peek_language(&tmp.path().join("kosong")), Language::Id);
    }

    #[test]
    fn storage_errors_follow_language() {
        use crate::i18n::set_language;
        let tmp = tempfile::tempdir().unwrap();
        let _first = Storage::open(tmp.path().to_owned()).unwrap();
        assert!(Storage::open(tmp.path().to_owned())
            .unwrap_err()
            .contains("sudah terbuka"));
        set_language(Language::En);
        assert!(Storage::open(tmp.path().to_owned())
            .unwrap_err()
            .contains("already open"));
        set_language(Language::Id);
    }

    #[test]
    fn only_one_instance() {
        let tmp = tempfile::tempdir().unwrap();
        let _first = Storage::open(tmp.path().to_owned()).unwrap();
        assert!(Storage::open(tmp.path().to_owned()).is_err());
    }

    // ---------- Multi-currency: data lama dan kurs ----------

    fn v1_file(dir: &Path) -> (PathBuf, AppData) {
        let data = with_one_transaction();
        let path = dir.join(DATA_FILE);
        fs::write(
            &path,
            crate::services::multi_currency_tests::as_v1_json(&data),
        )
        .unwrap();
        (path, data)
    }

    #[test]
    fn version_1_file_is_loaded_as_idr_and_kept_untouched_until_saved() {
        let tmp = tempfile::tempdir().unwrap();
        let (path, original) = v1_file(tmp.path());
        let v1_bytes = fs::read(&path).unwrap();
        let storage = Storage::open(tmp.path().to_owned()).unwrap();

        let loaded = storage.load().unwrap();
        assert_eq!(
            loaded, original,
            "nominal dan mata uang (IDR) tidak berubah"
        );
        assert_eq!(loaded.schema_version, crate::models::SCHEMA_VERSION);
        // Membuka saja tidak menulis apa pun ke file utama.
        assert_eq!(fs::read(&path).unwrap(), v1_bytes);
        // Salinan versi 1 dibuat persis sama dengan aslinya.
        assert_eq!(fs::read(tmp.path().join(V1_COPY)).unwrap(), v1_bytes);

        storage.save(&loaded).unwrap();
        let saved = String::from_utf8(fs::read(&path).unwrap()).unwrap();
        assert!(saved.contains("\"schema_version\": 2"));
        assert!(saved.contains("\"currency\": \"IDR\""));
        // Salinan v1 tidak ditimpa oleh penyimpanan versi 2, begitu juga saat dibuka lagi.
        assert_eq!(fs::read(tmp.path().join(V1_COPY)).unwrap(), v1_bytes);
        storage.load().unwrap();
        assert_eq!(fs::read(tmp.path().join(V1_COPY)).unwrap(), v1_bytes);
    }

    #[test]
    fn version_2_files_do_not_create_a_v1_copy() {
        let tmp = tempfile::tempdir().unwrap();
        let storage = Storage::open(tmp.path().to_owned()).unwrap();
        storage.save(&with_one_transaction()).unwrap();
        storage.load().unwrap();
        assert!(!tmp.path().join(V1_COPY).exists());
    }

    #[test]
    fn restoring_an_old_backup_file_gives_idr_data() {
        let tmp = tempfile::tempdir().unwrap();
        let (path, original) = v1_file(tmp.path());
        let restored = read_data(&path).unwrap();
        assert_eq!(restored, original);
        assert!(restored
            .transactions
            .iter()
            .all(|t| t.currency == Currency::Idr));
    }

    #[test]
    fn new_backups_keep_currencies_and_round_trip() {
        let tmp = tempfile::tempdir().unwrap();
        let mut data = with_one_transaction();
        data.transactions[0].currency = Currency::Usd;
        data.transactions[0].amount = 1_250;
        data.settings.main_currency = Currency::Eur;
        data.settings.auto_update_rates = false;
        let path = tmp.path().join("backup.json");
        crate::storage::export::export_backup(&path, &data).unwrap();
        assert_eq!(read_data(&path).unwrap(), data);
    }

    #[test]
    fn saved_rates_survive_a_restart() {
        let tmp = tempfile::tempdir().unwrap();
        let table = crate::currency::rates::testing::sample_table();
        let storage = Storage::open(tmp.path().to_owned()).unwrap();
        assert_eq!(storage.load_rates(), None);
        storage.save_rates(&table).unwrap();
        drop(storage);
        let storage = Storage::open(tmp.path().to_owned()).unwrap();
        assert_eq!(storage.load_rates(), Some(table));
    }

    #[test]
    fn broken_or_implausible_rates_are_ignored_without_hurting_the_data() {
        let tmp = tempfile::tempdir().unwrap();
        let storage = Storage::open(tmp.path().to_owned()).unwrap();
        storage.save(&with_one_transaction()).unwrap();
        for junk in ["", "not json", "{}", "[1,2,3]"] {
            fs::write(storage.rates_path(), junk).unwrap();
            assert_eq!(storage.load_rates(), None, "{junk:?}");
            assert!(storage.load().is_ok());
        }
        // Tabel utuh tetapi kurs tidak masuk akal.
        let mut table = crate::currency::rates::testing::sample_table();
        table.rates.insert(Currency::Jpy, 0.0);
        fs::write(storage.rates_path(), serde_json::to_vec(&table).unwrap()).unwrap();
        assert_eq!(storage.load_rates(), None);
    }

    #[test]
    fn rates_live_in_their_own_file_and_not_in_backups() {
        let tmp = tempfile::tempdir().unwrap();
        let storage = Storage::open(tmp.path().to_owned()).unwrap();
        storage
            .save_rates(&crate::currency::rates::testing::sample_table())
            .unwrap();
        storage.save(&with_one_transaction()).unwrap();
        let data = fs::read_to_string(storage.data_path()).unwrap();
        assert!(!data.contains("fetched_at") && !data.contains("16000"));
        assert!(storage.rates_path().ends_with("duitku-rates.json"));
    }
}
