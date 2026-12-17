//! Generates the README screenshots in `docs/screenshots/`.
//!
//! Needs a wgpu-capable graphics driver (or software renderer) and therefore
//! does not run by default. Usage:
//!
//! ```sh
//! cargo test --test screenshots -- --ignored
//! ```

use std::path::PathBuf;

use eframe::egui::{self, ThemePreference};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use hexbincalc::app::{HexBinApp, Settings};
use hexbincalc::convert::{BitWidth, Radix, Signedness, Value};
use hexbincalc::i18n::{EN, Language};
use hexbincalc::scaling::BASE_SIZE;
use hexbincalc::update::UpdateError;

fn out_dir() -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/screenshots");
    std::fs::create_dir_all(&dir).expect("create screenshot directory");
    dir
}

fn harness(
    raw: u64,
    width: BitWidth,
    signedness: Signedness,
    language: Language,
    theme: ThemePreference,
) -> Harness<'static, HexBinApp> {
    let settings = Settings {
        value: Value::new(raw, width, signedness),
        language,
        theme,
        window_size: None,
    };
    let app = HexBinApp::from_settings(settings)
        .with_update_checker(|| Err(UpdateError::Connection("offline".into())))
        .with_auto_scale(false);
    let mut h = Harness::builder()
        .with_size(BASE_SIZE)
        .with_pixels_per_point(1.5)
        .with_render_cursor(false)
        .wgpu()
        .build_eframe(move |_cc| app);
    h.run();
    // Same size the real app fits its window to: content plus equal margins.
    let design = h.state().design_size().expect("design size");
    println!("design size: {design:?}");
    h.set_size(design);
    h.run();
    h
}

fn save(h: &mut Harness<'_, HexBinApp>, name: &str) {
    h.run();
    let image = h.render().expect("rendering failed");
    let path = out_dir().join(format!("{name}.png"));
    image.save(&path).expect("save PNG");
    println!("saved: {}", path.display());
}

const EN_: Language = Language::English;
const LIGHT: ThemePreference = ThemePreference::Light;

#[test]
#[ignore = "generates README screenshots, needs a GPU or software renderer"]
fn generate_screenshots() {
    use BitWidth::*;
    use Signedness::*;

    // Main window, light: 32 bit signed with a negative value
    save(
        &mut harness(0xFFFF_FF85, W32, Signed, EN_, LIGHT),
        "main_light",
    );

    // Main window, dark: 64 bit
    save(
        &mut harness(
            0xDEAD_BEEF_CAFE_F00D,
            W64,
            Unsigned,
            EN_,
            ThemePreference::Dark,
        ),
        "main_dark",
    );

    // German user interface
    save(
        &mut harness(0x2A, W16, Unsigned, Language::German, LIGHT),
        "main_de",
    );

    // Error message for invalid input
    let mut h = harness(200, W8, Unsigned, EN_, LIGHT);
    let label = EN.radix_label(Radix::Dec);
    h.get_by_label(&label).click();
    h.run();
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.get_by_label(&label).type_text("300");
    save(&mut h, "error");

    // Help menu with version, documentation and update check
    let mut h = harness(0x2A, W8, Unsigned, EN_, LIGHT);
    h.get_by_label(EN.menu_help).click();
    save(&mut h, "menu");

    // View menu with language and theme
    let mut h = harness(0x2A, W8, Unsigned, EN_, LIGHT);
    h.get_by_label(EN.menu_view).click();
    save(&mut h, "view_menu");

    // About dialog with credits
    let mut h = harness(0x2A, W8, Unsigned, EN_, LIGHT);
    h.get_by_label(EN.menu_help).click();
    h.run();
    h.get_by_label(EN.menu_about).click();
    save(&mut h, "about");
}
