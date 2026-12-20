// Sembunyikan jendela konsol pada build release di Windows.
#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("DuitKu")
            .with_app_id("DuitKu")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([820.0, 560.0])
            .with_icon(duitku::app_icon()),
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        "DuitKu",
        options,
        Box::new(|cc| Ok(Box::new(duitku::app::DuitKuApp::new(cc)))),
    )
}
