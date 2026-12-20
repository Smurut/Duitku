# DuitKu

Aplikasi desktop pengelola keuangan pribadi untuk Windows 10/11 (x64), ditulis dengan Rust,
`eframe`/`egui` 0.29. Berjalan 100% offline; data disimpan sebagai file JSON di komputer Anda.

## Fitur

- **Dashboard**: saldo, pemasukan/pengeluaran bulan ini, selisih, grafik 6 bulan, donat per kategori,
  transaksi terbaru, ringkasan anggaran dan target tabungan (semua dihitung dari transaksi asli).
- **Transaksi**: tambah, edit, hapus (dengan konfirmasi), detail, cari nama, filter jenis/kategori/rentang
  tanggal, urut tanggal atau nominal. Validasi: nama wajib, nominal > 0.
- **Kategori**: bawaan + kategori sendiri (ikon dan warna). Kategori yang sedang dipakai tidak bisa dihapus.
- **Anggaran bulanan**: batas per kategori, terpakai, sisa, persentase; bar biru / kuning (mendekati batas,
  default 75%) / merah (lewat batas). Bisa disalin dari bulan lalu.
- **Target tabungan**: nama, target, terkumpul, tambah/tarik dana, persentase, sisa yang dibutuhkan.
  Dana tabungan dicatat terpisah dan tidak mengubah total saldo.
- **Laporan**: harian, mingguan (Senin-Minggu), bulanan, tahunan; total, selisih, kategori terbesar, grafik tren.
- **Ekspor/backup**: CSV transaksi (Excel-friendly, titik koma + BOM UTF-8), JSON backup seluruh data,
  restore dengan konfirmasi.
- **Bahasa**: Bahasa Indonesia (default) dan English; ganti di Pengaturan, berlaku langsung tanpa restart,
  tersimpan di `settings.language` (`"id"` / `"en"`). Format Rupiah tidak berubah.
- **Pengaturan**: tema gelap/terang, bahasa, format Rupiah, skala UI, animasi, baris ringkas, ambang peringatan,
  lokasi data, backup, restore, reset (harus mengetik `HAPUS`).

Pintasan: `Ctrl+N` transaksi baru, `Ctrl+Enter` simpan, `Esc` tutup dialog.

## Persyaratan

- Rust **1.89 atau lebih baru** (<https://rustup.rs>).
- Di Windows: toolchain `stable-x86_64-pc-windows-msvc` dan *Visual Studio Build Tools* (beban kerja
  "Desktop development with C++"), sesuai petunjuk rustup.
- Internet hanya diperlukan **saat kompilasi** untuk mengunduh crate. Aplikasi hasil build tidak memerlukannya.

## Menjalankan

```powershell
cd DuitKu
cargo run --release
```

(`cargo run` tanpa `--release` juga bisa, tetapi lebih lambat.)

## Build rilis

```powershell
cargo build --release
```

Hasilnya `target\release\duitku.exe`, satu file mandiri yang bisa disalin ke mana saja
(jendela konsol disembunyikan pada build rilis).

## Pengujian

```powershell
cargo test
```

Mencakup perhitungan saldo/anggaran/laporan, validasi, filter dan urutan, simpan-muat JSON, file rusak,
backup/restore, ekspor CSV, format Rupiah, sistem terjemahan (kunci lengkap di kedua bahasa, placeholder
sama, tanpa teks ganda, fallback ke Indonesia), penyimpanan bahasa, dan render UI tanpa tampilan (kebocoran
teks bahasa lain pada setiap halaman dan dialog).

## Lokasi data

| Item | Lokasi (Windows) |
| --- | --- |
| Data utama | `%APPDATA%\DuitKu\duitku-data.json` |
| Salinan versi sebelumnya | `%APPDATA%\DuitKu\duitku-data.json.bak` |
| Salinan pengaman sebelum restore/reset | `%APPDATA%\DuitKu\backups\` |
| File rusak yang diamankan | `%APPDATA%\DuitKu\duitku-data.rusak-*.json` |

Lokasi persisnya juga tampil di **Pengaturan → Data** (tombol *Buka folder*).
Untuk memindahkan lokasi, setel variabel lingkungan `DUITKU_DATA_DIR`.

### Keamanan data

- Setiap perubahan langsung disimpan otomatis.
- Penyimpanan atomik: tulis ke file sementara, `fsync`, lalu ganti nama; file lama tidak rusak bila
  aplikasi tertutup mendadak. Versi sebelumnya disimpan sebagai `.bak`.
- Bila file data rusak, DuitKu **tidak menimpanya**; Anda diberi pilihan memulihkan `.bak`, restore dari
  backup, atau mulai kosong (file rusak disalin dulu).
- Restore dan reset selalu membuat salinan pengaman bertanggal lebih dulu.
- Hanya satu jendela DuitKu yang boleh terbuka pada satu folder data (mencegah saling menimpa).
- Semua uang disimpan sebagai rupiah bulat (bilangan bulat), sehingga tidak ada galat pembulatan.

## Struktur proyek

```
src/
  main.rs, lib.rs, app.rs      titik masuk, keadaan aplikasi, dispatcher aksi
  models/                      transaction, category, budget, savings
  services/                    ledger (validasi + perubahan data), reports (semua perhitungan)
  storage/                     json (penyimpanan aman), export (CSV/backup)
  ui/                          dashboard, transactions, categories, budgets, savings,
                               reports, settings, dialogs, charts, widgets, theme, icons
  i18n/                        messages.rs (satu-satunya tabel teks), mod.rs (Language, t(), tf())
  utils/formatting.rs          format & parsing Rupiah, tanggal Indonesia
```

Logika bisnis ada di `services/` tanpa ketergantungan pada UI; halaman UI hanya membaca data dan
mengirim `Action` ke `app.rs`.

## Menambah teks atau bahasa

- Teks baru: tambahkan satu baris `Nama { id: "...", en: "..." }` di `src/i18n/messages.rs`, lalu pakai
  `t(Key::Nama)` atau `tf(Key::Nama, &[("n", &5)])` untuk placeholder `{n}` (plural: `{n:satu|banyak}`).
  `en` kosong berarti memakai teks Indonesia (fallback). Tes memastikan kunci tidak terpakai/duplikat.
- Bahasa baru: tambah varian di `Language` (`src/i18n/mod.rs`) dan kolom teksnya di makro `messages!`.
- Nama kategori bawaan disimpan dalam bahasa Indonesia di file data dan diterjemahkan saat ditampilkan.
- Tanggal memakai nama bulan/hari sesuai bahasa; pemilih tanggal adalah komponen sendiri (`ui/widgets.rs`).
