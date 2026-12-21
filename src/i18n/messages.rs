//! Satu-satunya tabel teks UI. Setiap key menyimpan teks Indonesia (`id`, bahasa
//! default dan fallback) dan English (`en`) berdampingan.
//!
//! Aturan:
//! - Placeholder ditulis `{nama}`; bentuk jamak ditulis `{n:tunggal|jamak}`.
//! - `en: ""` berarti belum diterjemahkan, aplikasi memakai teks Indonesia.
//!   Tes `every_key_has_both_languages` memastikan tidak ada yang kosong.
//! - Pakai ulang key yang sudah ada; tes `no_duplicate_translations` menolak duplikat.

macro_rules! messages {
    ($($key:ident { id: $id:expr, en: $en:expr $(,)? }),+ $(,)?) => {
        /// Key teks UI. Jenisnya terkunci oleh compiler, jadi salah ketik gagal dikompilasi.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Key {
            $($key),+
        }

        impl Key {
            /// Seluruh key, dipakai oleh tes kelengkapan.
            pub const ALL: &'static [Key] = &[$(Key::$key),+];

            pub const fn id_text(self) -> &'static str {
                match self {
                    $(Key::$key => $id),+
                }
            }

            pub const fn en_text(self) -> &'static str {
                match self {
                    $(Key::$key => $en),+
                }
            }
        }
    };
}

messages! {
    // ----- Umum -----
    Cancel { id: "Batal", en: "Cancel" },
    Save { id: "Simpan", en: "Save" },
    Edit { id: "Edit", en: "Edit" },
    Delete { id: "Hapus", en: "Delete" },
    Close { id: "Tutup", en: "Close" },
    Add { id: "Tambah", en: "Add" },
    Exit { id: "Keluar", en: "Exit" },
    Previous { id: "Sebelumnya", en: "Previous" },
    Next { id: "Berikutnya", en: "Next" },
    Today { id: "Hari ini", en: "Today" },
    Surplus { id: "Surplus", en: "Surplus" },
    Deficit { id: "Defisit", en: "Deficit" },
    Total { id: "Total", en: "Total" },
    Other { id: "Lainnya", en: "Other" },
    SeeAll { id: "Lihat semua", en: "See all" },
    Income { id: "Pemasukan", en: "Income" },
    Expense { id: "Pengeluaran", en: "Expense" },
    CountTransactions {
        id: "{count} transaksi",
        en: "{count} {count:transaction|transactions}",
    },

    // ----- Navigasi -----
    NavDashboard { id: "Dashboard", en: "Dashboard" },
    NavTransactions { id: "Transaksi", en: "Transactions" },
    NavCategories { id: "Kategori", en: "Categories" },
    NavBudgets { id: "Anggaran", en: "Budgets" },
    NavSavings { id: "Target Tabungan", en: "Savings Goals" },
    NavReports { id: "Laporan", en: "Reports" },
    NavSettings { id: "Pengaturan", en: "Settings" },
    SidebarFooter { id: "v{version}", en: "v{version}" },

    // ----- Metode pembayaran -----
    PayCash { id: "Tunai", en: "Cash" },
    PayBank { id: "Transfer Bank", en: "Bank Transfer" },
    PayDebit { id: "Kartu Debit", en: "Debit Card" },
    PayCredit { id: "Kartu Kredit", en: "Credit Card" },
    PayEWallet { id: "E-Wallet", en: "E-Wallet" },
    PayQris { id: "QRIS", en: "QRIS" },

    // ----- Periode dan urutan -----
    PeriodDaily { id: "Harian", en: "Daily" },
    PeriodWeekly { id: "Mingguan", en: "Weekly" },
    PeriodMonthly { id: "Bulanan", en: "Monthly" },
    PeriodYearly { id: "Tahunan", en: "Yearly" },
    PeriodYearTitle { id: "Tahun {year}", en: "Year {year}" },
    SortNewest { id: "Terbaru", en: "Newest" },
    SortOldest { id: "Terlama", en: "Oldest" },
    SortLargest { id: "Nominal terbesar", en: "Largest amount" },
    SortSmallest { id: "Nominal terkecil", en: "Smallest amount" },

    // ----- Tanggal dan angka -----
    Month1 { id: "Januari", en: "January" },
    Month2 { id: "Februari", en: "February" },
    Month3 { id: "Maret", en: "March" },
    Month4 { id: "April", en: "April" },
    Month5 { id: "Mei", en: "May" },
    Month6 { id: "Juni", en: "June" },
    Month7 { id: "Juli", en: "July" },
    Month8 { id: "Agustus", en: "August" },
    Month9 { id: "September", en: "September" },
    Month10 { id: "Oktober", en: "October" },
    Month11 { id: "November", en: "November" },
    Month12 { id: "Desember", en: "December" },
    Weekday1 { id: "Senin", en: "Monday" },
    Weekday2 { id: "Selasa", en: "Tuesday" },
    Weekday3 { id: "Rabu", en: "Wednesday" },
    Weekday4 { id: "Kamis", en: "Thursday" },
    Weekday5 { id: "Jumat", en: "Friday" },
    Weekday6 { id: "Sabtu", en: "Saturday" },
    Weekday7 { id: "Minggu", en: "Sunday" },
    DateShort { id: "{day} {month} {year}", en: "{month} {day}, {year}" },
    DateLong {
        id: "{weekday}, {day} {month} {year}",
        en: "{weekday}, {month} {day}, {year}",
    },
    UnitThousand { id: "rb", en: "K" },
    UnitMillion { id: "jt", en: "M" },
    UnitBillion { id: "M", en: "B" },
    UnitTrillion { id: "T", en: "T" },

    // ----- Kategori bawaan -----
    CatIncSalary { id: "Gaji", en: "Salary" },
    CatIncAllowance { id: "Uang saku", en: "Allowance" },
    CatIncGift { id: "Hadiah", en: "Gift" },
    CatIncBonus { id: "Bonus", en: "Bonus" },
    CatExpFood { id: "Makanan", en: "Food" },
    CatExpTransport { id: "Transportasi", en: "Transport" },
    CatExpEducation { id: "Pendidikan", en: "Education" },
    CatExpEntertainment { id: "Hiburan", en: "Entertainment" },
    CatExpShopping { id: "Belanja", en: "Shopping" },
    CatExpHealth { id: "Kesehatan", en: "Health" },
    CatExpBills { id: "Tagihan", en: "Bills" },

    // ----- Dashboard -----
    DashAddTransaction { id: "Tambah transaksi", en: "Add transaction" },
    DashTotalBalance { id: "Total saldo", en: "Total balance" },
    DashBalanceHint {
        id: "Semua pemasukan dikurangi pengeluaran",
        en: "All income minus expenses",
    },
    DashBalanceFuture {
        id: "{count} transaksi mendatang belum dihitung",
        en: "{count} upcoming {count:transaction|transactions} not counted yet",
    },
    DashIncomeMonth { id: "Pemasukan bulan ini", en: "Income this month" },
    DashExpenseMonth { id: "Pengeluaran bulan ini", en: "Expenses this month" },
    DashNetMonth { id: "Selisih bulan ini", en: "Net this month" },
    WelcomeTitle { id: "Selamat datang di DuitKu", en: "Welcome to DuitKu" },
    WelcomeText {
        id: "Catat transaksi pertamamu, lalu grafik dan ringkasan muncul otomatis di sini.",
        en: "Record your first transaction and charts and summaries will appear here automatically.",
    },
    WelcomeButton { id: "Catat pemasukan pertama", en: "Record your first income" },
    DashRecent { id: "Transaksi terbaru", en: "Recent transactions" },
    DashTrendTitle {
        id: "Pemasukan vs pengeluaran (6 bulan)",
        en: "Income vs expenses (6 months)",
    },
    DashCategoryTitle {
        id: "Pengeluaran per kategori (bulan ini)",
        en: "Expenses by category (this month)",
    },
    DashNoExpenseTitle { id: "Belum ada pengeluaran", en: "No expenses yet" },
    DashNoExpenseText { id: "Bulan ini masih bersih.", en: "This month is still clean." },
    DashBudgetTitle { id: "Anggaran bulan ini", en: "Budget this month" },
    DashNoBudgetTitle { id: "Belum ada anggaran", en: "No budgets yet" },
    DashNoBudgetText {
        id: "Atur batas belanja tiap kategori.",
        en: "Set a spending limit for each category.",
    },
    BudgetUsedOf { id: "Terpakai {used} dari {limit}", en: "Spent {used} of {limit}" },
    BudgetOverCount {
        id: "{count} kategori melewati batas",
        en: "{count} {count:category|categories} over the limit",
    },
    DashGoalsTitle { id: "Target tabungan", en: "Savings goals" },
    DashNoGoalTitle { id: "Belum ada target", en: "No goals yet" },
    DashNoGoalText {
        id: "Misalnya: laptop atau dana darurat.",
        en: "For example: a laptop or an emergency fund.",
    },

    // ----- Halaman transaksi -----
    TxSubtitle {
        id: "Catat, cari, dan kelola arus uangmu",
        en: "Record, search, and manage your cash flow",
    },
    TxSummary {
        id: "{count} transaksi  ·  Masuk {income}  ·  Keluar {expense}",
        en: "{count} {count:transaction|transactions}  ·  In {income}  ·  Out {expense}",
    },
    TxRangeError {
        id: "Tanggal awal melewati tanggal akhir.",
        en: "The start date is after the end date.",
    },
    ExportCsv { id: "Ekspor CSV", en: "Export CSV" },
    TxEmptyTitle { id: "Belum ada transaksi", en: "No transactions yet" },
    TxEmptyText {
        id: "Tambahkan pemasukan atau pengeluaran pertamamu lewat tombol di atas.",
        en: "Add your first income or expense using the buttons above.",
    },
    TxNoMatchTitle { id: "Tidak ada yang cocok", en: "No matches" },
    TxNoMatchText {
        id: "Coba ubah kata kunci atau filter.",
        en: "Try changing the search keyword or filters.",
    },
    TxSearchHint { id: "Cari nama transaksi", en: "Search transaction name" },
    FilterAllKinds { id: "Semua jenis", en: "All types" },
    FilterAllCategories { id: "Semua kategori", en: "All categories" },
    FilterFrom { id: "Dari", en: "From" },
    FilterTo { id: "Sampai", en: "To" },
    FilterClear { id: "Hapus filter", en: "Clear filters" },
    FileTransactions {
        id: "duitku-transaksi-{date}.csv",
        en: "duitku-transactions-{date}.csv",
    },
    FileAll { id: "duitku-semua-{date}.csv", en: "duitku-all-{date}.csv" },
    FileReport {
        id: "duitku-laporan-{from}_{to}.csv",
        en: "duitku-report-{from}_{to}.csv",
    },

    // ----- Halaman kategori -----
    CatSubtitle {
        id: "Atur ikon dan warna sesuai kebiasaanmu",
        en: "Customize icons and colors your way",
    },
    CatNotUsed { id: "Belum dipakai", en: "Not used yet" },
    CatDeleteBlocked {
        id: "Masih dipakai transaksi, tidak bisa dihapus",
        en: "Still used by transactions, cannot be deleted",
    },

    // ----- Halaman anggaran -----
    BudSubtitle {
        id: "Batasi pengeluaran tiap kategori per bulan",
        en: "Limit spending per category each month",
    },
    BudSet { id: "Atur anggaran", en: "Set budget" },
    BudCopy { id: "Salin bulan lalu", en: "Copy last month" },
    BudEmptyTitle {
        id: "Belum ada anggaran untuk bulan ini",
        en: "No budgets for this month yet",
    },
    BudEmptyText {
        id: "Tekan \"Atur anggaran\" atau salin dari bulan sebelumnya.",
        en: "Press \"Set budget\" or copy from the previous month.",
    },
    BudTotal { id: "Total anggaran", en: "Total budget" },
    BudRemaining { id: "Sisa {amount}", en: "{amount} remaining" },
    BudEditTip { id: "Ubah batas", en: "Change limit" },
    BudStatusOk { id: "Aman", en: "On track" },
    BudStatusWarn { id: "Mendekati batas", en: "Near the limit" },
    BudStatusOver { id: "Melewati batas", en: "Over the limit" },
    BudSpentSlash { id: "Terpakai {spent} / {limit}", en: "Spent {spent} / {limit}" },
    BudOverBy { id: "Lebih {amount}", en: "Over by {amount}" },

    // ----- Halaman target tabungan -----
    SavSubtitle {
        id: "Pantau impianmu sedikit demi sedikit",
        en: "Track your dreams bit by bit",
    },
    SavNew { id: "Target baru", en: "New goal" },
    SavNote {
        id: "Dana tabungan dicatat terpisah dan tidak mengubah total saldo.",
        en: "Savings are tracked separately and do not change your total balance.",
    },
    SavEmptyTitle { id: "Belum ada target tabungan", en: "No savings goals yet" },
    SavEmptyText {
        id: "Contoh: membeli laptop, membeli monitor, atau dana darurat.",
        en: "Examples: buying a laptop, buying a monitor, or an emergency fund.",
    },
    SavOf { id: "dari {amount}", en: "of {amount}" },
    SavReached { id: "Tercapai!", en: "Reached!" },
    SavShort { id: "Kurang {amount}", en: "{amount} to go" },
    SavContribute { id: "Tambah / tarik dana", en: "Add / withdraw funds" },

    // ----- Halaman laporan -----
    RepSubtitle {
        id: "Dihitung langsung dari transaksimu",
        en: "Calculated directly from your transactions",
    },
    RepBackupJson { id: "Backup JSON", en: "Backup JSON" },
    RepCsvPeriod { id: "CSV periode ini", en: "CSV for this period" },
    RepNoExpense { id: "Tidak ada pengeluaran", en: "No expenses" },
    RepTotalIncome { id: "Total pemasukan", en: "Total income" },
    RepTotalExpense { id: "Total pengeluaran", en: "Total expenses" },
    RepNet { id: "Selisih", en: "Net" },
    RepTopExpense { id: "Pengeluaran terbesar", en: "Top expense" },
    RepTrend14 { id: "Tren 14 hari terakhir", en: "Trend, last 14 days" },
    RepTrend { id: "Tren keuangan", en: "Financial trend" },
    RepBreakdown {
        id: "Rincian pengeluaran per kategori",
        en: "Expense breakdown by category",
    },
    RepPeriodTx { id: "Transaksi pada periode ini", en: "Transactions in this period" },
    RepEmptyTitle { id: "Kosong", en: "Empty" },
    RepEmptyText {
        id: "Tidak ada transaksi pada periode ini.",
        en: "There are no transactions in this period.",
    },
    RepShowing100 {
        id: "Menampilkan 100 pertama. Ekspor CSV untuk melihat semuanya.",
        en: "Showing the first 100. Export CSV to see them all.",
    },

    // ----- Halaman pengaturan -----
    SetSubtitle { id: "Perubahan tersimpan otomatis", en: "Changes are saved automatically" },
    SetTheme { id: "Tema", en: "Theme" },
    ThemeDark { id: "Mode Gelap", en: "Dark Mode" },
    ThemeLight { id: "Mode Terang", en: "Light Mode" },
    SetLanguage { id: "Bahasa", en: "Language" },
    SetLanguageHelp {
        id: "Berlaku langsung tanpa memulai ulang aplikasi.",
        en: "Applies immediately, no restart needed.",
    },
    SetCurrency { id: "Format mata uang", en: "Currency format" },
    SetShowDecimals { id: "Tampilkan desimal pada Rupiah", en: "Show decimals on Rupiah" },
    SetExample { id: "Contoh: {example}", en: "Example: {example}" },
    SetDisplay { id: "Preferensi tampilan", en: "Display preferences" },
    SetScale { id: "Skala antarmuka", en: "Interface scale" },
    SetAnimations { id: "Animasi transisi ringan", en: "Light transition animations" },
    SetCompactRows { id: "Baris transaksi ringkas", en: "Compact transaction rows" },
    SetWarnFrom { id: "Peringatan anggaran mulai", en: "Budget warning starts at" },
    SetCsvSeparator { id: "Pemisah kolom CSV", en: "CSV column separator" },
    SetCsvSemicolon {
        id: "Titik koma (Excel Indonesia)",
        en: "Semicolon (Indonesian Excel)",
    },
    SetCsvComma { id: "Koma", en: "Comma" },
    SetData { id: "Data", en: "Data" },
    SetDataLocation { id: "Lokasi penyimpanan:", en: "Storage location:" },
    SetOpenFolder { id: "Buka folder", en: "Open folder" },
    SetBackup { id: "Backup data", en: "Back up data" },
    SetRestore { id: "Restore dari file", en: "Restore from file" },
    SetExportAll { id: "Ekspor semua ke CSV", en: "Export everything to CSV" },
    SetDanger { id: "Zona berbahaya", en: "Danger zone" },
    SetDangerText {
        id: "Reset menghapus semua transaksi, kategori buatan, anggaran, dan target.",
        en: "Reset deletes all transactions, custom categories, budgets, and goals.",
    },
    SetReset { id: "Reset data", en: "Reset data" },
    SetAbout { id: "Tentang", en: "About" },
    SetVersion { id: "DuitKu versi {version}", en: "DuitKu version {version}" },
    SetAboutText {
        id: "Pengelola keuangan pribadi. Data hanya di komputermu; satu-satunya akses internet adalah pembaruan kurs, yang bisa dimatikan.",
        en: "Personal finance manager. Your data stays on your computer; the only internet access is the exchange-rate update, which you can turn off.",
    },
    SetShortcuts {
        id: "Pintasan: Ctrl+N transaksi baru, Ctrl+Enter simpan, Esc tutup dialog.",
        en: "Shortcuts: Ctrl+N new transaction, Ctrl+Enter save, Esc close dialog.",
    },

    // ----- Formulir dan dialog -----
    FormTxEdit { id: "Edit transaksi", en: "Edit transaction" },
    FormTxNew { id: "Transaksi baru", en: "New transaction" },
    FieldTxName { id: "Nama transaksi *", en: "Transaction name *" },
    FieldTxNameHint { id: "contoh: Makan siang", en: "e.g. Lunch" },
    FieldAmountReq { id: "Nominal *", en: "Amount *" },
    FieldAmountHint { id: "contoh: {example}", en: "e.g. {example}" },
    FieldCategory { id: "Kategori", en: "Category" },
    FieldMethod { id: "Metode pembayaran", en: "Payment method" },
    FieldDate { id: "Tanggal", en: "Date" },
    FieldDescription { id: "Deskripsi", en: "Description" },
    FieldDescriptionHint { id: "Keterangan singkat", en: "Short description" },
    FieldNote { id: "Catatan (opsional)", en: "Note (optional)" },
    DetailTitle { id: "Detail transaksi", en: "Transaction details" },
    DetailName { id: "Nama", en: "Name" },
    DetailKind { id: "Jenis", en: "Type" },
    DetailMethod { id: "Metode", en: "Method" },
    DetailNote { id: "Catatan", en: "Note" },
    DetailId { id: "ID", en: "ID" },
    CatFormEdit { id: "Edit kategori", en: "Edit category" },
    CatFormNew { id: "Kategori baru", en: "New category" },
    FieldIcon { id: "Ikon", en: "Icon" },
    FieldColor { id: "Warna", en: "Color" },
    BudFormTitle { id: "Anggaran {month} {year}", en: "Budget for {month} {year}" },
    FieldBudgetCategory { id: "Kategori pengeluaran", en: "Expense category" },
    BudFormExisting {
        id: "Kategori ini sudah punya anggaran; menyimpan akan menggantinya.",
        en: "This category already has a budget; saving will replace it.",
    },
    FieldBudgetLimit { id: "Batas pengeluaran", en: "Spending limit" },
    GoalFormEdit { id: "Edit target", en: "Edit goal" },
    GoalFormNew { id: "Target tabungan baru", en: "New savings goal" },
    FieldGoalName { id: "Nama target *", en: "Goal name *" },
    FieldGoalNameHint { id: "contoh: Membeli laptop", en: "e.g. Buy a laptop" },
    FieldGoalTarget { id: "Nominal target *", en: "Target amount *" },
    FieldGoalSaved { id: "Sudah terkumpul", en: "Already saved" },
    ContribSaved { id: "Terkumpul saat ini: {amount}", en: "Saved so far: {amount}" },
    ContribAdd { id: "Tambah dana", en: "Add funds" },
    ContribWithdraw { id: "Tarik dana", en: "Withdraw funds" },
    ConfirmTypePrompt { id: "Ketik {word} untuk melanjutkan:", en: "Type {word} to continue:" },

    // ----- Konfirmasi -----
    DeleteTxTitle { id: "Hapus transaksi", en: "Delete transaction" },
    DeleteTxMessage {
        id: "Hapus \"{name}\" sebesar {amount}? Tindakan ini tidak bisa dibatalkan.",
        en: "Delete \"{name}\" for {amount}? This cannot be undone.",
    },
    DeleteCatTitle { id: "Hapus kategori", en: "Delete category" },
    DeleteCatMessage {
        id: "Hapus kategori \"{name}\"? Anggaran kategori ini juga akan dihapus.",
        en: "Delete category \"{name}\"? Its budgets will be deleted too.",
    },
    DeleteBudgetTitle { id: "Hapus anggaran", en: "Delete budget" },
    DeleteBudgetMessage {
        id: "Hapus anggaran \"{name}\" untuk {month}?",
        en: "Delete the \"{name}\" budget for {month}?",
    },
    DeleteGoalTitle { id: "Hapus target", en: "Delete goal" },
    DeleteGoalMessage {
        id: "Hapus target \"{name}\" beserta catatan dananya?",
        en: "Delete goal \"{name}\" and its saved-funds record?",
    },
    ResetTitle { id: "Reset semua data", en: "Reset all data" },
    ResetMessage {
        id: "Semua transaksi, anggaran, target, dan kategori buatan akan dihapus. Salinan pengaman disimpan otomatis di folder backups.",
        en: "All transactions, budgets, goals, and custom categories will be deleted. A safety copy is saved automatically in the backups folder.",
    },
    ResetButton { id: "Reset sekarang", en: "Reset now" },
    ResetWord { id: "HAPUS", en: "DELETE" },
    RestoreTitle { id: "Restore data", en: "Restore data" },
    RestoreMessage {
        id: "File berisi {transactions} transaksi, {categories} kategori, {budgets} anggaran, dan {goals} target.\nData saat ini akan DIGANTI. Salinan pengaman dibuat otomatis.",
        en: "The file contains {transactions} {transactions:transaction|transactions}, {categories} {categories:category|categories}, {budgets} {budgets:budget|budgets}, and {goals} {goals:goal|goals}.\nCurrent data will be REPLACED. A safety copy is created automatically.",
    },
    RestoreButton { id: "Ganti data", en: "Replace data" },

    // ----- Notifikasi -----
    ToastTxSaved { id: "Transaksi disimpan.", en: "Transaction saved." },
    ToastCatSaved { id: "Kategori disimpan.", en: "Category saved." },
    ToastBudgetSaved { id: "Anggaran disimpan.", en: "Budget saved." },
    ToastGoalSaved { id: "Target disimpan.", en: "Goal saved." },
    ToastSavingsUpdated { id: "Tabungan diperbarui.", en: "Savings updated." },
    ToastTxDeleted { id: "Transaksi dihapus.", en: "Transaction deleted." },
    ToastCatDeleted { id: "Kategori dihapus.", en: "Category deleted." },
    ToastBudgetDeleted { id: "Anggaran dihapus.", en: "Budget deleted." },
    ToastGoalDeleted { id: "Target dihapus.", en: "Goal deleted." },
    ToastRestoreDone {
        id: "Restore berhasil. Data lama: {path}",
        en: "Restore complete. Previous data: {path}",
    },
    ToastResetDone {
        id: "Data direset. Salinan lama: {path}",
        en: "Data has been reset. Previous copy: {path}",
    },
    ToastBudgetsCopied {
        id: "{count} anggaran disalin.",
        en: "{count} {count:budget|budgets} copied.",
    },
    ToastCsvExported {
        id: "{count} transaksi diekspor ke {path}",
        en: "{count} {count:transaction|transactions} exported to {path}",
    },
    ToastBackupSaved { id: "Backup disimpan di {path}", en: "Backup saved to {path}" },
    ToastFolderOpened { id: "Folder dibuka.", en: "Folder opened." },
    ToastDataRecovered { id: "Data berhasil dipulihkan.", en: "Data restored successfully." },
    ErrBackupSameFile {
        id: "Pilih lokasi lain; itu adalah file data utama.",
        en: "Choose a different location; that is the main data file.",
    },
    ErrOpenFolder { id: "Tidak bisa membuka folder: {error}", en: "Could not open folder: {error}" },

    // ----- Layar pemulihan -----
    FatalTitle { id: "DuitKu tidak bisa dibuka", en: "DuitKu cannot start" },
    RecTitle { id: "File data bermasalah", en: "Data file problem" },
    RecText {
        id: "Tidak ada yang dihapus atau ditimpa. Pilih cara melanjutkan.",
        en: "Nothing has been deleted or overwritten. Choose how to continue.",
    },
    RecUseBak {
        id: "Pulihkan salinan otomatis (.bak)",
        en: "Restore the automatic copy (.bak)",
    },
    RecRestoreFile { id: "Restore dari file backup…", en: "Restore from a backup file…" },
    RecFresh { id: "Mulai dengan data kosong", en: "Start with empty data" },
    RecOpenFolder { id: "Buka folder data", en: "Open data folder" },
    RecNote {
        id: "File yang rusak akan disalin dengan nama duitku-data.rusak-….json.",
        en: "The damaged file will be copied as duitku-data.rusak-….json.",
    },
    SaveRetry { id: "Coba simpan lagi", en: "Try saving again" },
    SaveBackupElsewhere { id: "Backup ke lokasi lain", en: "Back up to another location" },

    // ----- Bidang untuk pesan validasi -----
    FldTxName { id: "Nama transaksi", en: "Transaction name" },
    FldAmount { id: "Nominal", en: "Amount" },
    FldCategoryName { id: "Nama kategori", en: "Category name" },
    FldBudgetLimit { id: "Batas anggaran", en: "Budget limit" },
    FldGoalName { id: "Nama target", en: "Goal name" },
    FldGoalTarget { id: "Nominal target", en: "Target amount" },

    // ----- Pesan validasi dan error -----
    ErrEmpty { id: "{what} tidak boleh kosong.", en: "{what} cannot be empty." },
    ErrMaxChars {
        id: "{what} maksimal {max} karakter.",
        en: "{what} must be at most {max} characters.",
    },
    ErrPositive { id: "{what} harus lebih dari nol.", en: "{what} must be greater than zero." },
    ErrTooLarge { id: "{what} terlalu besar.", en: "{what} is too large." },
    ErrDateRange {
        id: "Tanggal harus di antara tahun 1970 dan 2200.",
        en: "The date must be between the years 1970 and 2200.",
    },
    ErrTextTooLong {
        id: "Deskripsi dan catatan maksimal {max} karakter.",
        en: "Description and note must be at most {max} characters.",
    },
    ErrCategoryMismatch {
        id: "Pilih kategori yang sesuai dengan jenis transaksi.",
        en: "Choose a category that matches the transaction type.",
    },
    ErrTxNotFound { id: "Transaksi tidak ditemukan.", en: "Transaction not found." },
    ErrCategoryExists {
        id: "Kategori {kind} \"{name}\" sudah ada.",
        en: "A {kind} category named \"{name}\" already exists.",
    },
    ErrKindChange {
        id: "Jenis kategori tidak dapat diubah.",
        en: "A category's type cannot be changed.",
    },
    ErrCategoryNotFound { id: "Kategori tidak ditemukan.", en: "Category not found." },
    ErrCategoryInUse {
        id: "Kategori masih dipakai oleh {count} transaksi.",
        en: "The category is still used by {count} {count:transaction|transactions}.",
    },
    ErrLastCategory {
        id: "Minimal harus ada satu kategori untuk tiap jenis.",
        en: "There must be at least one category for each type.",
    },
    ErrBudgetMonth { id: "Bulan anggaran tidak valid.", en: "Invalid budget month." },
    ErrBudgetExpenseOnly {
        id: "Anggaran hanya untuk kategori pengeluaran.",
        en: "Budgets are only for expense categories.",
    },
    ErrNothingToCopy {
        id: "Tidak ada anggaran yang bisa disalin.",
        en: "There are no budgets to copy.",
    },
    ErrSavedInvalid { id: "Nominal terkumpul tidak valid.", en: "The saved amount is not valid." },
    ErrGoalNotFound { id: "Target tidak ditemukan.", en: "Goal not found." },
    ErrWithdrawTooMuch {
        id: "Penarikan melebihi dana yang terkumpul.",
        en: "The withdrawal exceeds the funds saved.",
    },
    ErrNewerVersion {
        id: "File dibuat oleh versi DuitKu yang lebih baru.",
        en: "This file was created by a newer version of DuitKu.",
    },
    ErrBadSchema { id: "Versi format data tidak valid.", en: "Invalid data format version." },
    ErrDupCategoryId { id: "ID kategori ganda: {id}", en: "Duplicate category ID: {id}" },
    ErrNoCategoryOfKind { id: "Tidak ada kategori {kind}.", en: "There is no {kind} category." },
    ErrTxContext { id: "Transaksi \"{name}\": {error}", en: "Transaction \"{name}\": {error}" },
    ErrDupTxId { id: "ID transaksi ganda: {id}", en: "Duplicate transaction ID: {id}" },
    ErrTxCategoryInvalid {
        id: "kategori tidak ditemukan atau tidak sesuai.",
        en: "category not found or does not match.",
    },
    ErrBudgetDataInvalid { id: "Data anggaran tidak valid.", en: "Invalid budget data." },
    ErrGoalInvalid {
        id: "Target tabungan \"{name}\" tidak valid.",
        en: "Savings goal \"{name}\" is not valid.",
    },
    ErrAmountRequired { id: "Nominal wajib diisi.", en: "Amount is required." },
    ErrAmountNegative { id: "Nominal tidak boleh negatif.", en: "Amount cannot be negative." },
    ErrAmountInvalid {
        id: "Nominal tidak valid. Contoh yang benar: 1500000 atau 1.500.000",
        en: "Invalid amount. Valid examples: 1500000 or 1.500.000",
    },
    ErrAmountWhole {
        id: "Mata uang ini harus bilangan bulat (tanpa desimal).",
        en: "This currency must be a whole number (no decimals).",
    },

    // ----- Penyimpanan dan ekspor -----
    ErrFileRead { id: "File tidak bisa dibaca: {error}", en: "The file could not be read: {error}" },
    ErrFileInvalid {
        id: "Isi file rusak atau tidak valid: {error}",
        en: "The file is damaged or invalid: {error}",
    },
    ErrNoDataDir {
        id: "Folder data aplikasi tidak ditemukan.",
        en: "The application data folder was not found.",
    },
    ErrCreateDir {
        id: "Tidak bisa membuat folder {path}: {error}",
        en: "Could not create folder {path}: {error}",
    },
    ErrLockFile {
        id: "Tidak bisa membuat file kunci: {error}",
        en: "Could not create the lock file: {error}",
    },
    ErrAlreadyOpen {
        id: "DuitKu sudah terbuka di jendela lain. Tutup jendela tersebut lalu coba lagi.",
        en: "DuitKu is already open in another window. Close that window and try again.",
    },
    ErrMainMissing {
        id: "File data utama hilang, tetapi salinan otomatis masih ada.",
        en: "The main data file is missing, but an automatic copy still exists.",
    },
    ErrSave { id: "Gagal menyimpan ke {path}: {error}", en: "Failed to save to {path}: {error}" },
    ErrSafetyBackup {
        id: "Gagal membuat salinan pengaman: {error}",
        en: "Failed to create a safety copy: {error}",
    },
    ErrQuarantine {
        id: "Gagal mengamankan file rusak: {error}",
        en: "Failed to set the damaged file aside: {error}",
    },
    ErrWriteCsv { id: "Gagal menulis CSV: {error}", en: "Failed to write CSV: {error}" },
    ErrWriteBackup { id: "Gagal menulis backup: {error}", en: "Failed to write backup: {error}" },
    CsvMethod { id: "Metode Pembayaran", en: "Payment Method" },
    // ----- Multi-currency -----
    CurIdr { id: "Rupiah Indonesia", en: "Indonesian Rupiah" },
    CurUsd { id: "Dolar Amerika Serikat", en: "US Dollar" },
    CurEur { id: "Euro", en: "Euro" },
    CurGbp { id: "Poundsterling Inggris", en: "British Pound" },
    CurJpy { id: "Yen Jepang", en: "Japanese Yen" },
    CurSgd { id: "Dolar Singapura", en: "Singapore Dollar" },
    FldCurrency { id: "Mata uang", en: "Currency" },
    CurLocked {
        id: "Mata uang dikunci setelah dibuat.",
        en: "The currency is locked once created.",
    },
    ErrAmountDecimals {
        id: "Nominal maksimal {n} angka desimal.",
        en: "Amount can have at most {n} decimal places.",
    },
    SetMainCurrency { id: "Mata uang utama", en: "Main currency" },
    SetMainCurrencyHelp {
        id: "Semua total, saldo, dan grafik ditampilkan dalam mata uang ini. Nominal asli setiap transaksi tidak berubah.",
        en: "All totals, balances, and charts are shown in this currency. The original amount of every transaction stays unchanged.",
    },
    SetMainCurrencyNeedRates {
        id: "Perbarui kurs dulu untuk memilih mata uang lain sebagai mata uang utama.",
        en: "Update the exchange rates first to choose another main currency.",
    },
    SetRates { id: "Kurs mata uang", en: "Exchange rates" },
    SetAutoRates { id: "Perbarui kurs otomatis", en: "Update exchange rates automatically" },
    SetAutoRatesHelp {
        id: "Mengambil kurs dari internet (Frankfurter, tanpa kunci API). Yang dikirim hanya kode mata uang. Matikan agar aplikasi tetap 100% offline.",
        en: "Fetches rates from the internet (Frankfurter, no API key). Only currency codes are sent. Turn it off to keep the app fully offline.",
    },
    RatesUpdateNow { id: "Perbarui sekarang", en: "Update now" },
    RatesUpdating { id: "Memperbarui kurs…", en: "Updating rates…" },
    RatesUpdated { id: "Kurs berhasil diperbarui.", en: "Exchange rates updated." },
    RatesFailedNetwork {
        id: "Gagal memperbarui kurs: tidak ada koneksi internet.",
        en: "Could not update rates: no internet connection.",
    },
    RatesFailedBad {
        id: "Gagal memperbarui kurs: jawaban server tidak valid.",
        en: "Could not update rates: the server's answer was not valid.",
    },
    RatesNone {
        id: "Belum ada kurs tersimpan. Transaksi dalam mata uang lain belum bisa dijumlahkan.",
        en: "No exchange rates saved yet. Transactions in other currencies cannot be added up yet.",
    },
    RatesLastUpdate { id: "Terakhir diperbarui: {time}", en: "Last updated: {time}" },
    RatesUsingStored {
        id: "Memakai kurs tersimpan dari {time}.",
        en: "Using the saved rates from {time}.",
    },
    RatesDetails {
        id: "Tanggal kurs {date} · sumber {source}",
        en: "Rate date {date} · source {source}",
    },
    RatesMissingBanner {
        id: "Kurs belum tersedia: {n} transaksi dalam mata uang lain belum ikut dihitung. Perbarui kurs di Pengaturan.",
        en: "Rates are not available, so transactions in other currencies ({n}) are not included yet. Update the rates in Settings.",
    },
    TxConvertedHint { id: "setara {amount}", en: "about {amount}" },
}
