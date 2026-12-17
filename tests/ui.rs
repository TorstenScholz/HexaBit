//! UI tests: drive the real user interface through its accessibility tree
//! (no window, no GPU needed).

use std::collections::HashMap;

use eframe::egui::{Key, Modifiers, ThemePreference};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use hexabit::app::{CELL_GAP, CONTENT_MARGIN, HexaBitApp, Settings};
use hexabit::convert::{BitWidth, Radix, Signedness, Value};
use hexabit::i18n::{DE, EN, Language, Texts, fill};
use hexabit::update::{CURRENT_VERSION, UpdateError, UpdateResult, UpdateStatus};

// ---- Helpers ---------------------------------------------------------------------

fn settings(raw: u64, width: BitWidth, signedness: Signedness, language: Language) -> Settings {
    Settings {
        value: Value::new(raw, width, signedness),
        language,
        theme: ThemePreference::Light,
        window_size: None,
    }
}

fn app(settings: Settings) -> HexaBitApp {
    // Tests must never go online – the update check is replaced.
    // Auto-scaling is off so the layout does not depend on the harness size.
    HexaBitApp::from_settings(settings)
        .with_update_checker(|| Err(UpdateError::Connection("offline (test)".into())))
        .with_auto_scale(false)
}

fn harness_with(app: HexaBitApp) -> Harness<'static, HexaBitApp> {
    let mut h = Harness::builder()
        .with_size([1000.0, 700.0])
        .build_eframe(move |_cc| app);
    h.run(); // first frames: install fonts, apply theme
    h
}

/// English UI with the given value.
fn harness(raw: u64, width: BitWidth, signedness: Signedness) -> Harness<'static, HexaBitApp> {
    harness_with(app(settings(raw, width, signedness, Language::English)))
}

fn t(h: &Harness<'_, HexaBitApp>) -> &'static Texts {
    h.state().language().texts()
}

/// Clicks into an input field, selects everything and types the new text.
fn enter(h: &mut Harness<'_, HexaBitApp>, radix: Radix, text: &str) {
    let label = t(h).radix_label(radix);
    h.get_by_label(&label).click();
    h.run();
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run();
    h.get_by_label(&label).type_text(text);
    h.run();
}

fn click(h: &mut Harness<'_, HexaBitApp>, label: &str) {
    h.get_by_label(label).click();
    h.run();
}

fn open_menu(h: &mut Harness<'_, HexaBitApp>, menu: &str) {
    click(h, menu);
}

fn is_toggled(h: &Harness<'_, HexaBitApp>, bit: u32) -> bool {
    h.get_by_label(&format!("Bit {bit}"))
        .accesskit_node()
        .toggled()
        .is_some_and(|t| t == eframe::egui::accesskit::Toggled::True)
}

fn is_disabled(h: &Harness<'_, HexaBitApp>, label: &str) -> bool {
    h.get_by_label(label).accesskit_node().is_disabled()
}

/// Minimal in-memory implementation of eframe's storage.
#[derive(Default)]
struct MemoryStorage(HashMap<String, String>);

impl eframe::Storage for MemoryStorage {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }
    fn set_string(&mut self, key: &str, value: String) {
        self.0.insert(key.to_string(), value);
    }
    fn remove_string(&mut self, key: &str) {
        self.0.remove(key);
    }
    fn flush(&mut self) {}
}

// ---- Input -----------------------------------------------------------------------

#[test]
fn typing_decimal_updates_all_other_fields() {
    let mut h = harness(0, BitWidth::W8, Signedness::Unsigned);
    enter(&mut h, Radix::Dec, "255");

    let app = h.state();
    assert_eq!(app.value().raw(), 0xFF);
    assert_eq!(app.field_text(Radix::Hex), "FF");
    assert_eq!(app.field_text(Radix::Bin), "1111 1111");
    assert_eq!(app.field_text(Radix::Oct), "377");
    assert!(is_toggled(&h, 7));
    assert!(is_toggled(&h, 0));
}

#[test]
fn typing_hex_updates_decimal() {
    let mut h = harness(0, BitWidth::W16, Signedness::Unsigned);
    enter(&mut h, Radix::Hex, "0xBEEF");
    assert_eq!(h.state().field_text(Radix::Dec), "48879");
    // The field being edited is not reformatted while typing …
    assert_eq!(h.state().field_text(Radix::Hex), "0xBEEF");
    // … only when leaving it.
    h.key_press(Key::Enter);
    h.run();
    assert_eq!(h.state().field_text(Radix::Hex), "BEEF");
}

#[test]
fn typing_binary_with_separators() {
    let mut h = harness(0, BitWidth::W8, Signedness::Signed);
    enter(&mut h, Radix::Bin, "1000 0000");
    assert_eq!(h.state().field_text(Radix::Dec), "-128");
}

#[test]
fn negative_decimal_in_signed_mode() {
    let mut h = harness(0, BitWidth::W32, Signedness::Signed);
    enter(&mut h, Radix::Dec, "-1");
    assert_eq!(h.state().field_text(Radix::Hex), "FFFF FFFF");
}

#[test]
fn invalid_input_shows_error_and_keeps_value() {
    let mut h = harness(42, BitWidth::W8, Signedness::Unsigned);
    enter(&mut h, Radix::Dec, "300");

    assert_eq!(h.state().value().raw(), 42, "value stays unchanged");
    assert_eq!(h.state().field_text(Radix::Hex), "2A");
    let error = h.state().field_error(Radix::Dec).expect("error expected");
    assert_eq!(error, "Value out of range 0 … 255");
    // The message is visible as well.
    h.get_by_label_contains("Value out of range 0 … 255");
}

#[test]
fn leaving_an_invalid_field_restores_the_value() {
    let mut h = harness(0x2A, BitWidth::W8, Signedness::Unsigned);
    enter(&mut h, Radix::Hex, "xyz");
    assert!(h.state().field_error(Radix::Hex).is_some());

    h.key_press(Key::Enter);
    h.run();
    assert_eq!(h.state().field_text(Radix::Hex), "2A");
    assert_eq!(h.state().field_error(Radix::Hex), None);
    assert!(h.query_by_label_contains("Invalid character").is_none());
}

#[test]
fn empty_field_is_not_an_error() {
    let mut h = harness(5, BitWidth::W8, Signedness::Unsigned);
    enter(&mut h, Radix::Dec, "");
    h.key_press(Key::Backspace);
    h.run();
    assert_eq!(h.state().field_error(Radix::Dec), None);
    assert_eq!(h.state().value().raw(), 5);
}

// ---- Bit matrix ------------------------------------------------------------------

#[test]
fn clicking_bits_updates_fields() {
    let mut h = harness(0, BitWidth::W8, Signedness::Unsigned);
    click(&mut h, "Bit 3");
    assert_eq!(h.state().field_text(Radix::Dec), "8");
    assert!(is_toggled(&h, 3));

    click(&mut h, "Bit 3");
    assert_eq!(h.state().field_text(Radix::Dec), "0");
    assert!(!is_toggled(&h, 3));
}

#[test]
fn bits_above_width_are_disabled() {
    let mut h = harness(0, BitWidth::W8, Signedness::Unsigned);
    assert!(!is_disabled(&h, "Bit 7"));
    assert!(is_disabled(&h, "Bit 8"));
    assert!(is_disabled(&h, "Bit 63"));

    click(&mut h, "64 Bit");
    assert!(!is_disabled(&h, "Bit 8"));
    assert!(!is_disabled(&h, "Bit 63"));
}

#[test]
fn highest_bit_of_64_bit_signed_is_minimum() {
    let mut h = harness(0, BitWidth::W64, Signedness::Signed);
    click(&mut h, "Bit 63");
    assert_eq!(h.state().field_text(Radix::Dec), i64::MIN.to_string());
}

/// All bit cells have the same size, and both rows line up column by column
/// (bit 63 exactly above bit 31, bit 32 above bit 0, …).
#[test]
fn bit_matrix_is_aligned() {
    let h = harness(0, BitWidth::W64, Signedness::Unsigned);
    let rect = |bit: u32| h.get_by_label(&format!("Bit {bit}")).rect();

    let reference = rect(0).size();
    for bit in 0..64 {
        let r = rect(bit);
        assert!(
            (r.width() - reference.x).abs() < 0.01 && (r.height() - reference.y).abs() < 0.01,
            "bit {bit} has size {:?}, expected {reference:?}",
            r.size()
        );
    }
    for bit in 0..32 {
        let (upper, lower) = (rect(bit + 32), rect(bit));
        assert!(
            (upper.left() - lower.left()).abs() < 0.01,
            "bit {} (x={}) is not above bit {bit} (x={})",
            bit + 32,
            upper.left(),
            lower.left()
        );
        assert!(upper.top() < lower.top());
    }
    // Same distance between equivalent bits of neighbouring bytes.
    let byte_step = rect(8).left() - rect(0).left();
    for byte in 1..3 {
        let step = rect((byte + 1) * 8).left() - rect(byte * 8).left();
        assert!(
            (step - byte_step).abs() < 0.01,
            "byte {byte}: {step} vs {byte_step}"
        );
    }
}

/// Neighbouring bits never touch: there is always a visible gap, even
/// between two set bits.
#[test]
fn bits_keep_a_minimum_gap() {
    let h = harness(u64::MAX, BitWidth::W64, Signedness::Unsigned);
    for bit in 1..64 {
        if bit % 8 == 0 {
            continue; // different byte group, wider gap anyway
        }
        let left = h.get_by_label(&format!("Bit {bit}")).rect();
        let right = h.get_by_label(&format!("Bit {}", bit - 1)).rect();
        let gap = right.left() - left.right();
        assert!(
            gap >= CELL_GAP - 0.01,
            "gap between bit {bit} and {} is only {gap}",
            bit - 1
        );
    }
}

// ---- Window layout ---------------------------------------------------------------

/// With the window at its design size, the content has the same margin on
/// all four sides (left/top are the reference).
#[test]
fn content_has_equal_margins_at_design_size() {
    for lang in Language::ALL {
        let mut h = harness_with(app(settings(0, BitWidth::W64, Signedness::Signed, lang)));
        let design = h
            .state()
            .design_size()
            .expect("design size after first frame");
        h.set_size(design);
        h.run();

        let content = h.state().content_rect();
        let menu_bottom = content.top() - CONTENT_MARGIN;
        let margins = [
            ("left", content.left()),
            ("right", design.x - content.right()),
            ("top", content.top() - menu_bottom),
            ("bottom", design.y - content.bottom()),
        ];
        for (side, margin) in margins {
            assert!(
                (margin - CONTENT_MARGIN).abs() < 1.0,
                "{lang:?}: {side} margin is {margin}, expected {CONTENT_MARGIN} ({margins:?})"
            );
        }
        // The rightmost element (bit 0 / copy buttons) ends at the right margin.
        let bit0 = h.get_by_label("Bit 0").rect();
        assert!(bit0.right() <= content.right() + 0.5);
        let copy = h.get_all_by_label(lang.texts().copy).next().unwrap().rect();
        assert!(
            (copy.right() - content.right()).abs() < 1.0,
            "{lang:?}: copy button ends at {}, content at {}",
            copy.right(),
            content.right()
        );
    }
}

/// An error must not change the content height (otherwise the bottom margin
/// would shrink): it is shown in the status line instead of an extra row.
#[test]
fn errors_do_not_change_the_layout_height() {
    let mut h = harness(0, BitWidth::W8, Signedness::Unsigned);
    let before = h.state().design_size().unwrap();
    enter(&mut h, Radix::Dec, "300");
    h.get_by_label_contains("⚠ Decimal: Value out of range 0 … 255");
    assert_eq!(h.state().design_size().unwrap(), before);
}

// ---- Settings row ----------------------------------------------------------------

#[test]
fn switching_to_signed_reinterprets_bits() {
    let mut h = harness(0xFF, BitWidth::W8, Signedness::Unsigned);
    assert_eq!(h.state().field_text(Radix::Dec), "255");
    click(&mut h, "signed");
    assert_eq!(h.state().field_text(Radix::Dec), "-1");
    assert_eq!(h.state().field_text(Radix::Hex), "FF");
}

#[test]
fn reducing_width_truncates() {
    let mut h = harness(0x1234, BitWidth::W16, Signedness::Unsigned);
    click(&mut h, "8 Bit");
    assert_eq!(h.state().field_text(Radix::Hex), "34");
    assert_eq!(h.state().value().width(), BitWidth::W8);
}

// ---- Operations ------------------------------------------------------------------

#[test]
fn operation_buttons() {
    let mut h = harness(0, BitWidth::W8, Signedness::Unsigned);
    click(&mut h, "NOT");
    assert_eq!(h.state().field_text(Radix::Hex), "FF");
    click(&mut h, "<< 1");
    assert_eq!(h.state().field_text(Radix::Hex), "FE");
    click(&mut h, ">> 1");
    assert_eq!(h.state().field_text(Radix::Hex), "7F");
    click(&mut h, "−x");
    assert_eq!(h.state().field_text(Radix::Hex), "81");
    click(&mut h, EN.op_clear);
    assert_eq!(h.state().field_text(Radix::Hex), "00");
}

#[test]
fn byte_swap_only_for_multibyte_widths() {
    let mut h = harness(0x1234, BitWidth::W16, Signedness::Unsigned);
    click(&mut h, EN.op_swap_bytes);
    assert_eq!(h.state().field_text(Radix::Hex), "3412");

    click(&mut h, "8 Bit");
    assert!(is_disabled(&h, EN.op_swap_bytes));
}

#[test]
fn info_line_shows_range_and_float() {
    let h = harness(0x3F80_0000, BitWidth::W32, Signedness::Signed);
    h.get_by_label("Range: -2147483648 … 2147483647");
    h.get_by_label("IEEE 754 (f32): 1");
}

// ---- Language --------------------------------------------------------------------

#[test]
fn switching_language_translates_the_ui() {
    let mut h = harness(0, BitWidth::W8, Signedness::Unsigned);
    h.get_by_label(&EN.radix_label(Radix::Dec));

    open_menu(&mut h, EN.menu_view);
    click(&mut h, "Deutsch");
    assert_eq!(h.state().language(), Language::German);

    // Labels, menus, buttons and error messages are now German.
    h.get_by_label(&DE.radix_label(Radix::Dec));
    h.get_by_label(DE.menu_help);
    h.get_by_label(DE.op_clear);
    assert!(h.query_by_label(&EN.radix_label(Radix::Dec)).is_none());
    enter(&mut h, Radix::Dec, "300");
    h.get_by_label_contains("Wert außerhalb des Bereichs 0 … 255");

    open_menu(&mut h, DE.menu_view);
    click(&mut h, "English");
    assert_eq!(h.state().language(), Language::English);
    h.get_by_label(EN.menu_help);
}

#[test]
fn german_ui_works_end_to_end() {
    let mut h = harness_with(app(settings(
        0,
        BitWidth::W8,
        Signedness::Unsigned,
        Language::German,
    )));
    enter(&mut h, Radix::Hex, "G");
    h.get_by_label_contains("Ungültiges Zeichen 'G' für Hexadezimal");
    click(&mut h, DE.op_clear);
}

// ---- Theme -----------------------------------------------------------------------

#[test]
fn theme_from_settings_is_applied_and_changes_are_tracked() {
    let mut h = harness(0, BitWidth::W8, Signedness::Unsigned);
    assert_eq!(
        h.ctx.options(|o| o.theme_preference),
        ThemePreference::Light
    );

    open_menu(&mut h, EN.menu_view);
    click(&mut h, EN.theme_dark);
    assert_eq!(h.state().settings().theme, ThemePreference::Dark);
    assert_eq!(h.ctx.options(|o| o.theme_preference), ThemePreference::Dark);

    // Changes made elsewhere (egui's own theme buttons) are picked up too.
    h.ctx.set_theme(ThemePreference::System);
    h.run();
    assert_eq!(h.state().settings().theme, ThemePreference::System);
}

#[test]
fn theme_toggle_cycles_through_all_modes() {
    let mut h = harness(0, BitWidth::W8, Signedness::Unsigned);
    let mut seen = vec![h.state().settings().theme];
    for _ in 0..3 {
        click(&mut h, EN.theme_toggle);
        let theme = h.state().settings().theme;
        assert_eq!(h.ctx.options(|o| o.theme_preference), theme);
        seen.push(theme);
    }
    assert_eq!(
        seen,
        [
            ThemePreference::Light,
            ThemePreference::Dark,
            ThemePreference::System,
            ThemePreference::Light,
        ]
    );
}

// ---- Persistence -----------------------------------------------------------------

#[test]
fn settings_survive_save_and_load() {
    let mut h = harness(0, BitWidth::W8, Signedness::Unsigned);
    click(&mut h, "16 Bit");
    click(&mut h, "signed");
    enter(&mut h, Radix::Dec, "-2");
    open_menu(&mut h, EN.menu_view);
    click(&mut h, "Deutsch");
    open_menu(&mut h, DE.menu_view);
    click(&mut h, DE.theme_dark);

    let mut storage = MemoryStorage::default();
    let mut settings = h.state().settings().clone();
    settings.window_size = Some([1234.0, 567.0]);
    let mut h = harness_with(app(settings));
    eframe::App::save(h.state_mut(), &mut storage);

    let restored = Settings::load(Some(&storage));
    assert_eq!(
        restored.value,
        Value::new(0xFFFE, BitWidth::W16, Signedness::Signed)
    );
    assert_eq!(restored.language, Language::German);
    assert_eq!(restored.theme, ThemePreference::Dark);
    assert_eq!(restored.window_size, Some([1234.0, 567.0]));

    // A fresh app shows the restored state.
    let h = harness_with(app(restored));
    assert_eq!(h.state().field_text(Radix::Dec), "-2");
    h.get_by_label(DE.menu_help);
}

#[test]
fn missing_or_corrupt_settings_fall_back_to_defaults() {
    assert_eq!(Settings::load(None).value, Value::default());

    let mut storage = MemoryStorage::default();
    eframe::Storage::set_string(&mut storage, "settings", "this is not RON".into());
    assert_eq!(Settings::load(Some(&storage)).value, Value::default());
}

// ---- Menu & dialogs --------------------------------------------------------------

#[test]
fn help_menu_shows_links_without_version_entry() {
    for lang in Language::ALL {
        let mut h = harness_with(app(settings(0, BitWidth::W8, Signedness::Unsigned, lang)));
        let t = lang.texts();
        open_menu(&mut h, t.menu_help);
        assert!(
            h.query_by_label(&fill(t.installed_version, &[&CURRENT_VERSION]))
                .is_none(),
            "the version is shown in the menu bar, not in the help menu"
        );
        h.get_by_label(t.menu_github);
        h.get_by_label(t.menu_check_updates);
        h.get_by_label(t.menu_about);
        // plain text entries, no icons
        for text in [t.menu_github, t.menu_check_updates, t.menu_about] {
            assert!(
                text.chars()
                    .all(|c| c.is_alphanumeric() || " ()…-.".contains(c) || c.is_whitespace()),
                "{text}"
            );
        }
    }
}

#[test]
fn about_dialog_shows_version_and_credits_original_author() {
    let mut h = harness(0, BitWidth::W8, Signedness::Unsigned);
    open_menu(&mut h, EN.menu_help);
    click(&mut h, EN.menu_about);
    assert!(h.state().is_about_dialog_open());
    h.get_by_label(&fill(EN.about_version, &[&CURRENT_VERSION]));
    h.get_by_label(EN.about_inspiration_text);
    assert!(EN.about_inspiration_text.contains("André Räppel"));
    // No link to the original's website (it is no longer reachable).
    assert!(h.query_by_label_contains("raeppel.de").is_none());

    click(&mut h, EN.ok);
    assert!(!h.state().is_about_dialog_open());
}

/// Opens the update dialog and waits until the (fake) check is done.
fn run_update_check(result: UpdateResult, expected_text: &str) {
    let app = app(settings(
        0,
        BitWidth::W8,
        Signedness::Unsigned,
        Language::English,
    ))
    .with_update_checker(move || result.clone());
    let mut h = harness_with(app);
    open_menu(&mut h, EN.menu_help);
    h.get_by_label(EN.menu_check_updates).click();

    // The check runs in a background thread and the spinner keeps requesting
    // frames, so step manually instead of `run()`.
    for _ in 0..200 {
        h.step();
        if h.query_by_label_contains(expected_text).is_some() {
            assert!(h.state().is_update_dialog_open());
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("text “{expected_text}” did not appear");
}

#[test]
fn update_check_reports_new_version() {
    run_update_check(
        Ok(UpdateStatus::Available {
            latest: "9.9.9".into(),
            url: "https://example.org".into(),
        }),
        "New version 9.9.9 available!",
    );
}

#[test]
fn update_check_reports_up_to_date() {
    run_update_check(
        Ok(UpdateStatus::UpToDate {
            latest: CURRENT_VERSION.into(),
        }),
        "latest version",
    );
}

#[test]
fn update_check_reports_errors() {
    run_update_check(Err(UpdateError::Status(503)), "status 503");
}

// ---- Application menu entry -----------------------------------------------------

#[test]
fn file_menu_adds_to_and_removes_from_the_application_menu() {
    use hexabit::install::{Layout, Platform};

    // Linux layout inside a scratch directory: plain files, works on every OS.
    let home = std::env::temp_dir().join(format!("hexabit-ui-install-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let download = home.join("Downloads").join("hexabit");
    std::fs::create_dir_all(download.parent().unwrap()).unwrap();
    std::fs::write(&download, b"program").unwrap();
    let layout = Layout::for_platform(Platform::Linux, &home, |_| None).unwrap();

    for lang in Language::ALL {
        let t = lang.texts();
        let place = t.place(Platform::Linux);
        let app = app(settings(0, BitWidth::W8, Signedness::Unsigned, lang))
            .with_installer(layout.clone(), download.clone());
        let mut h = harness_with(app);

        open_menu(&mut h, t.menu_file);
        click(&mut h, &fill(t.menu_add_to, &[&place]));
        assert!(h.state().is_install_dialog_open());
        h.get_by_label(&fill(t.install_added, &[&place]));
        assert!(layout.is_installed());
        assert_eq!(std::fs::read(&layout.program).unwrap(), b"program");
        click(&mut h, t.ok);
        assert!(!h.state().is_install_dialog_open());

        // now the menu offers removal instead
        open_menu(&mut h, t.menu_file);
        assert!(h.query_by_label(&fill(t.menu_add_to, &[&place])).is_none());
        click(&mut h, &fill(t.menu_remove_from, &[&place]));

        // removal asks first – Cancel keeps everything as it is
        assert!(h.state().is_remove_confirmation_open());
        h.get_by_label(&fill(t.install_remove_confirm, &[&place]));
        click(&mut h, t.cancel);
        assert!(!h.state().is_remove_confirmation_open());
        assert!(!h.state().is_install_dialog_open());
        assert!(layout.is_installed());

        // confirming removes the entry
        open_menu(&mut h, t.menu_file);
        click(&mut h, &fill(t.menu_remove_from, &[&place]));
        click(&mut h, t.install_remove_button);
        assert!(!h.state().is_remove_confirmation_open());
        h.get_by_label(&fill(t.install_removed, &[&place]));
        assert!(!layout.is_installed());
        assert!(!layout.program.exists());
        assert!(download.exists(), "the downloaded file stays");
    }
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn file_menu_has_no_entry_without_installer() {
    let mut h = harness(0, BitWidth::W8, Signedness::Unsigned);
    open_menu(&mut h, EN.menu_file);
    assert!(
        h.query_by_label(&fill(EN.menu_add_to, &[&EN.place_windows]))
            .is_none()
    );
    h.get_by_label(EN.menu_quit);
}
