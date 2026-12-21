//! DuitKu: pengelola keuangan pribadi (data lokal; internet hanya untuk kurs, opsional).
//!
//! - `i18n`     : bahasa dan seluruh teks UI
//! - `models`   : bentuk data yang disimpan
//! - `services` : logika bisnis (validasi, perhitungan) tanpa UI
//! - `storage`  : baca/tulis JSON, backup, ekspor CSV
//! - `ui`       : tampilan egui

pub mod app;
pub mod currency;
pub mod i18n;
pub mod models;
pub mod services;
pub mod storage;
pub mod ui;
pub mod utils;

/// Ikon jendela 64x64 yang digambar lewat kode (tanpa file gambar).
pub fn app_icon() -> egui::IconData {
    const N: u32 = 64;
    let mut rgba = Vec::with_capacity((N * N * 4) as usize);
    for y in 0..N {
        for x in 0..N {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            // Persegi membulat.
            let dx = ((fx - 32.0).abs() - 16.0).max(0.0);
            let dy = ((fy - 32.0).abs() - 16.0).max(0.0);
            let inside = (dx * dx + dy * dy).sqrt() <= 14.0;
            // Tiga batang grafik.
            let bar = [(16.0, 34.0), (28.0, 25.0), (40.0, 16.0)]
                .iter()
                .any(|&(left, top)| fx >= left && fx < left + 8.0 && fy >= top && fy < 48.0);
            let pixel: [u8; 4] = match (inside, bar) {
                (false, _) => [0, 0, 0, 0],
                (true, true) => [255, 255, 255, 255],
                (true, false) => [47, 107, 235, 255],
            };
            rgba.extend_from_slice(&pixel);
        }
    }
    egui::IconData {
        rgba,
        width: N,
        height: N,
    }
}
