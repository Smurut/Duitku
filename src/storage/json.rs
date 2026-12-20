//! Penyimpanan JSON yang aman:
//! tulis ke file sementara, paksa ke disk, simpan salinan `.bak`, lalu ganti nama.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use chrono::Local;

use crate::i18n::{t, tf, Key, Language};
use crate::models::AppData;
use crate::services::ledger;

const DATA_FILE: &str = "duitku-data.json";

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
    let data: AppData =
        serde_json::from_slice(bytes).map_err(|e| LoadError::Invalid(e.to_string()))?;
    ledger::validate(&data).map_err(LoadError::Invalid)?;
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

    /// File belum ada = data awal kosong. File rusak = error, tidak disentuh.
    pub fn load(&self) -> Result<AppData, LoadError> {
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
}
