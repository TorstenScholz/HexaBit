// Release builds on Windows: do not open a console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use hexbincalc::app::{APP_NAME, HexBinApp, window_sizes};
use hexbincalc::update::CURRENT_VERSION;

fn main() -> eframe::Result {
    let (size, min_size) = window_sizes();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(format!("{APP_NAME} {CURRENT_VERSION}"))
            .with_inner_size(size)
            .with_min_inner_size(min_size),
        // OpenGL needs far less memory than wgpu for an app this small.
        renderer: eframe::Renderer::Glow,
        // Always start with the window fitted to the content (equal margins)
        // instead of restoring an older, arbitrary window size.
        persist_window: false,
        ..Default::default()
    };
    eframe::run_native(
        APP_NAME,
        options,
        Box::new(|cc| Ok(Box::new(HexBinApp::new(cc)))),
    )
}
