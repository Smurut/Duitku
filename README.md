# DuitKu

A personal finance management desktop application for Windows 10/11 (x64), built with Rust and `eframe`/`egui` 0.29.

All data is stored locally on your computer as JSON files. The only internet access is for exchange rate updates (optional and can be disabled in Settings). Otherwise, the application works offline.

## Features

- **Dashboard**: Balance, monthly income and expenses, difference, 6-month chart, category donut chart, recent transactions, budget and savings goal summaries (all calculated from original transactions).
- **Transactions**: Add, edit, delete (with confirmation), view details, search by name, filter by type/category/date range, and sort by date or amount. Validation: name is required and amount must be greater than zero.
- **Categories**: Built-in and custom categories with icons and colors. Categories currently in use cannot be deleted.
- **Monthly Budgets**: Set limits per category, track spending, remaining amounts, and usage percentages. Blue/yellow (approaching the limit, default 75%)/red (over limit) progress bars. Budgets can be copied from the previous month.
- **Savings Goals**: Set goal names and targets, track saved amounts, add or withdraw funds, and monitor progress and remaining amounts. Savings funds are tracked separately and do not affect the total balance.
- **Reports**: Daily, weekly (Monday–Sunday), monthly, and yearly reports with totals, differences, top categories, and trend charts.
- **Export & Backup**: Export transactions to CSV (Excel-friendly, semicolon-delimited with UTF-8 BOM), create full JSON backups, and restore data with confirmation.
- **Multi-Currency**: Supports IDR, USD, EUR, GBP, JPY, and SGD. Choose a primary currency in Settings and record transactions in any supported currency. Totals, balances, and charts are converted into the primary currency using current exchange rates. Original transaction amounts are never modified. Budgets and savings goals have their own currency, locked when created. Legacy data is automatically treated as IDR.
- **Exchange Rates**: Rates are retrieved from [Frankfurter](https://frankfurter.dev) (no API key required; only currency codes are sent). Rates are cached in `duitku-rates.json` and remain available offline or when updates fail. Update status and timestamps are displayed in Settings. Automatic rate updates can be enabled or disabled (enabled by default), with a manual "Update Now" button.
- **Languages**: Indonesian (default) and English. Switch languages in Settings; changes apply immediately without restarting the application. Language preference is saved in `settings.language` (`"id"` / `"en"`). Number formatting follows the selected language: Indonesian `1.500.000,50`, English `1,500,000.50`.
- **Settings**: Dark/light themes, language, Rupiah formatting, UI scaling, animations, compact rows, warning thresholds, data directory, backup, restore, and reset (requires typing `HAPUS`).

**Keyboard Shortcuts:**
- `Ctrl+N` — New transaction
- `Ctrl+Enter` — Save
- `Esc` — Close dialog

## Requirements

- Rust **1.89 or newer** ([rustup.rs](https://rustup.rs)).
- On Windows: `stable-x86_64-pc-windows-msvc` toolchain and *Visual Studio Build Tools* with the "Desktop development with C++" workload, following the rustup instructions.
- Internet is only required **during compilation** to download crates. The compiled application does not require it.

## Running

```powershell
cd DuitKu
cargo run --release
```

(`cargo run` without `--release` also works, but runs more slowly.)

## Building a Release

```powershell
cargo build --release
```

The executable is generated at `target\release\duitku.exe`. It is a standalone executable that can be copied anywhere (the console window is hidden in release builds).

## Testing

```powershell
cargo test
```

Tests cover balance, budget, and report calculations; validation; filtering and sorting; JSON save/load; corrupted files; backup/restore; CSV export; Rupiah formatting; the translation system (complete keys in both languages, matching placeholders, no duplicate text, and Indonesian fallback); language persistence; and headless UI rendering (checking for text leaks from other languages on every page and dialog).

**Latest test result:** 116 passed, 0 failed.

## Data Locations

| Item | Windows Location |
|---|---|
| Main data | `%APPDATA%\DuitKu\duitku-data.json` |
| Previous version copy | `%APPDATA%\DuitKu\duitku-data.json.bak` |
| Safety backups before restore/reset | `%APPDATA%\DuitKu\backups\` |
| Preserved corrupted files | `%APPDATA%\DuitKu\duitku-data.rusak-*.json` |

The exact location is also displayed in **Settings → Data** (Open Folder button).

To change the data directory, set the `DUITKU_DATA_DIR` environment variable.

### Data Safety

- Every change is saved automatically.
- Atomic storage: data is written to a temporary file, `fsync` is performed, and then the file is renamed. The previous file remains safe if the application closes unexpectedly. A previous version is saved as `.bak`.
- If the data file is corrupted, DuitKu **does not overwrite it**. You can restore the `.bak` file, restore from a backup, or start fresh (the corrupted file is copied first).
- Restore and reset operations always create a dated safety backup beforehand.
- Only one DuitKu window can be opened for each data directory to prevent conflicting writes.
- All monetary values are stored as whole smallest currency units using integers, avoiding floating-point rounding errors.

## Project Structure

```text
src/
  main.rs, lib.rs, app.rs       Entry point, application state, action dispatcher
  models/                       transaction, category, budget, savings
  services/                     ledger (validation + data changes), reports (calculations)
  storage/                      json (safe storage), export (CSV/backup)
  ui/                           dashboard, transactions, categories, budgets, savings,
                                reports, settings, dialogs, charts, widgets, theme, icons
  currency/                     Currency, RateTable/Converter (conversion), fetch (HTTP),
                                sync (update scheduling)
  i18n/                          messages.rs (single text table), mod.rs (Language, t(), tf())
  utils/formatting.rs            Rupiah formatting and parsing, Indonesian dates
```

Business logic is located in `services/` without UI dependencies. UI pages only read data and send `Action` messages to `app.rs`.

## Adding Text or Languages

- **New text**: Add one `Name { id: "...", en: "..." }` entry in `src/i18n/messages.rs`, then use `t(Key::Name)` or `tf(Key::Name, &[("n", &5)])` for `{n}` placeholders (plural format: `{n:one|many}`). An empty `en` value falls back to Indonesian. Tests check for unused and duplicate keys.
- **New language**: Add a variant to `Language` in `src/i18n/mod.rs` and a corresponding text column in the `messages!` macro.
- Built-in category names are stored in Indonesian in the data file and translated when displayed.
- Dates use localized month and weekday names. The date picker is a separate component in `ui/widgets.rs`.

## Multi-Currency: Implementation and Data

- **Smallest units**: `amount` is stored as an integer in the smallest unit of each currency (IDR and JPY have no decimal places; USD/EUR/GBP/SGD use cents). Existing IDR data remains valid.
- **New fields** (all optional in older files): `currency` in transactions, budgets, and savings goals (default `IDR`); `settings.main_currency` (default `IDR`); `settings.auto_update_rates` (default `true`). `schema_version` increases from 1 to 2.
- **Non-destructive migration**: Version 1 files are read as-is (all values treated as IDR). Before the first save in version 2, an exact copy of the old file is created once as `duitku-data.v1-backup.json` and is never overwritten. Old backups can still be restored. New version 2 backups are rejected by older application versions with a clear message.
- **Rounding**: Amounts are first summed per original currency (exactly), then converted once per currency and rounded half away from zero to the smallest target currency unit (whole units for JPY and IDR). Calculations use `i128` integers, not `f64`.
- **Missing exchange rates**: If no cached rate is available, transactions in other currencies are excluded from totals and the dashboard displays a warning. Transactions are never modified or silently treated as zero.
- **Current rates, not historical rates**: Historical totals can change when exchange rates change. Locked per-transaction exchange rates are a potential future improvement.
- **API URL**: `DUITKU_RATES_URL` can override the API address (useful for testing with a local server).

## Screenshots

![DuitKu Dashboard](assets/screenshots/dashboard.png)
## About

A lightweight personal finance desktop application built with Rust. Manage transactions, budgets, savings goals, reports, and multiple currencies with secure local data storage.