// Release builds on Windows: do not open a console window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use hexabit::app::{APP_NAME, HexaBitApp, window_sizes};

/// The app was called "HexBinCalc" up to 1.0.1: take over its settings once.
fn migrate_old_settings() {
    let (Some(old), Some(new)) = (
        eframe::storage_dir("HexBinCalc"),
        eframe::storage_dir(APP_NAME),
    ) else {
        return;
    };
    let (old_file, new_file) = (old.join("app.ron"), new.join("app.ron"));
    if old_file.exists() && !new_file.exists() && std::fs::create_dir_all(&new).is_ok() {
        let _ = std::fs::copy(old_file, new_file);
    }
}

fn main() -> eframe::Result {
    migrate_old_settings();
    let (size, min_size) = window_sizes();
    let viewport = egui::ViewportBuilder::default()
        // Just the name: the version is shown at the right of the menu bar.
        .with_title(APP_NAME)
        .with_inner_size(size)
        .with_min_inner_size(min_size)
        .with_icon(
            eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon/hexabit-256.png"))
                .expect("embedded icon is a valid PNG"),
        );
    // Linux: lets the desktop match the window to its menu entry
    // (`StartupWMClass` in the .desktop file written by `install`).
    #[cfg(target_os = "linux")]
    let viewport = viewport.with_app_id(hexabit::install::BINARY_NAME);
    let options = eframe::NativeOptions {
        viewport,
        // OpenGL needs far less memory than wgpu for an app this small.
        renderer: eframe::Renderer::Glow,
        // Restore the last window position (eframe also moves the window back
        // onto a monitor if that one is gone). The size is checked by the app
        // itself at start, see `scaling::startup_window_size`.
        persist_window: true,
        ..Default::default()
    };
    eframe::run_native(
        APP_NAME,
        options,
        Box::new(|cc| Ok(Box::new(HexaBitApp::new(cc)))),
    )
}
