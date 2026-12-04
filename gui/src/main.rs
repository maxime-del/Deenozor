// Hide the console window in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio;
mod ui;
mod web_player;
mod webview;

use app::DeenozorApp;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Deenozor")
            .with_inner_size([1120.0, 720.0])
            .with_min_inner_size([820.0, 520.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Deenozor",
        options,
        Box::new(|cc| Ok(Box::new(DeenozorApp::new(cc)))),
    )
}
