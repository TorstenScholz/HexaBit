//! UI tests of the web version's responsive layout (phone, tablet, desktop
//! browser), driven through the accessibility tree like `tests/ui.rs`.
//! The layout is chosen by size, so these run natively without a browser.

use eframe::egui::ThemePreference;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use hexabit::app::{HexaBitApp, Settings};
use hexabit::convert::{BitWidth, Radix, Signedness, Value};
use hexabit::i18n::{EN, Language, fill};
use hexabit::layout::{Form, NARROW_BELOW};
use hexabit::update::UpdateError;

const IPHONE: [f32; 2] = [393.0, 852.0];
const IPHONE_LANDSCAPE: [f32; 2] = [852.0, 393.0];
const IPAD_PORTRAIT: [f32; 2] = [820.0, 1180.0];
const IPAD_LANDSCAPE: [f32; 2] = [1180.0, 820.0];

fn app(raw: u64, width: BitWidth, signedness: Signedness, touch: bool) -> HexaBitApp {
    let settings = Settings {
        value: Value::new(raw, width, signedness),
        language: Language::English,
        theme: ThemePreference::Light,
        window_size: None,
    };
    HexaBitApp::from_settings(settings)
        .with_update_checker(|| Err(UpdateError::Connection("offline (test)".into())))
        .with_auto_scale(false)
        .with_web_layout(true)
        .with_touch(touch)
}

fn harness_with(app: HexaBitApp, size: [f32; 2]) -> Harness<'static, HexaBitApp> {
    // Opening the keypad scrolls for a few frames.
    let mut h = Harness::builder()
        .with_size(size)
        .with_max_steps(20)
        .build_eframe(move |_cc| app);
    h.run();
    h
}

/// Touch screen of the given size.
fn touch(
    size: [f32; 2],
    raw: u64,
    width: BitWidth,
    signedness: Signedness,
) -> Harness<'static, HexaBitApp> {
    harness_with(app(raw, width, signedness, true), size)
}

fn click(h: &mut Harness<'_, HexaBitApp>, label: &str) {
    h.get_by_label(label).click();
    h.run();
}

fn field(radix: Radix) -> String {
    EN.radix_label(radix)
}

fn key(label: &str) -> String {
    fill(EN.keypad_key, &[&label])
}

fn press_keys(h: &mut Harness<'_, HexaBitApp>, keys: &str) {
    for c in keys.chars() {
        click(h, &key(&c.to_string()));
    }
}

fn is_disabled(h: &Harness<'_, HexaBitApp>, label: &str) -> bool {
    h.get_by_label(label).accesskit_node().is_disabled()
}

fn is_toggled(h: &Harness<'_, HexaBitApp>, bit: u32) -> bool {
    h.get_by_label(&format!("Bit {bit}"))
        .accesskit_node()
        .toggled()
        .is_some_and(|t| t == eframe::egui::accesskit::Toggled::True)
}

// ---- Layout ----------------------------------------------------------------------

#[test]
fn layout_switches_at_the_width_threshold() {
    let h = touch(
        [NARROW_BELOW - 1.0, 900.0],
        0,
        BitWidth::W32,
        Signedness::Unsigned,
    );
    assert_eq!(h.state().form(), Some(Form::Narrow));
    // compact menu instead of View/Help
    assert!(h.query_by_label(EN.menu_main).is_some());
    assert!(h.query_by_label(EN.menu_view).is_none());

    let h = touch(
        [NARROW_BELOW, 900.0],
        0,
        BitWidth::W32,
        Signedness::Unsigned,
    );
    assert_eq!(h.state().form(), Some(Form::Wide));
    assert!(h.query_by_label(EN.menu_view).is_some());
    assert!(h.query_by_label(EN.menu_main).is_none());
}

#[test]
fn bytes_per_row_follow_the_screen() {
    for (size, form, bytes) in [
        (IPHONE, Form::Narrow, 1),
        (IPAD_PORTRAIT, Form::Wide, 2),
        (IPAD_LANDSCAPE, Form::Wide, 2),
    ] {
        let h = touch(size, 0, BitWidth::W64, Signedness::Unsigned);
        assert_eq!(h.state().form(), Some(form), "{size:?}");
        assert_eq!(h.state().bytes_per_row(), bytes, "{size:?}");
    }
    // desktop browser (mouse): the four bytes of the desktop
    let h = harness_with(
        app(0, BitWidth::W64, Signedness::Unsigned, false),
        [1200.0, 800.0],
    );
    assert_eq!(h.state().bytes_per_row(), 4);
}

#[test]
fn bytes_above_the_bit_width_are_hidden_on_phones_and_greyed_on_tablets() {
    let h = touch(IPHONE, 0, BitWidth::W32, Signedness::Unsigned);
    assert!(h.query_by_label("Bit 31").is_some());
    assert!(h.query_by_label("Bit 32").is_none());
    assert!(h.query_by_label("Bit 63").is_none());

    let h = touch(IPAD_PORTRAIT, 0, BitWidth::W32, Signedness::Unsigned);
    assert!(!is_disabled(&h, "Bit 31"));
    assert!(is_disabled(&h, "Bit 32"));
    assert!(is_disabled(&h, "Bit 63"));
}

#[test]
fn phone_in_landscape_shows_the_rotate_hint() {
    let h = touch(IPHONE_LANDSCAPE, 0, BitWidth::W32, Signedness::Unsigned);
    assert_eq!(h.state().form(), Some(Form::RotateDevice));
    assert!(h.query_by_label_contains(EN.rotate_hint).is_some());
    assert!(h.query_by_label("Bit 0").is_none());
    // a tablet in landscape is high enough
    let h = touch(IPAD_LANDSCAPE, 0, BitWidth::W32, Signedness::Unsigned);
    assert!(h.query_by_label_contains(EN.rotate_hint).is_none());
}

#[test]
fn web_menus_have_no_quit_and_no_online_check() {
    let mut h = touch(IPAD_PORTRAIT, 0, BitWidth::W8, Signedness::Unsigned);
    assert!(h.query_by_label(EN.menu_file).is_none());
    click(&mut h, EN.menu_help);
    assert!(h.query_by_label(EN.menu_about).is_some());
    assert!(h.query_by_label(EN.menu_check_updates).is_none());
}

#[test]
fn update_banner_appears_when_a_new_version_waits() {
    let mut h = touch(IPHONE, 0, BitWidth::W8, Signedness::Unsigned);
    assert!(h.query_by_label(EN.update_ready).is_none());
    h.state_mut().set_update_ready(true);
    h.run();
    assert!(h.query_by_label(EN.update_ready).is_some());
}

// ---- Touch operation -------------------------------------------------------------

#[test]
fn tapping_a_bit_toggles_it() {
    let mut h = touch(IPHONE, 0, BitWidth::W8, Signedness::Unsigned);
    click(&mut h, "Bit 3");
    assert!(is_toggled(&h, 3));
    assert_eq!(h.state().value().raw(), 8);
    assert_eq!(h.state().field_text(Radix::Hex), "08");
}

#[test]
fn keypad_opens_on_field_tap_and_closes_again() {
    let mut h = touch(IPHONE, 0, BitWidth::W32, Signedness::Signed);
    assert!(h.query_by_label(EN.keypad_hint).is_some());
    assert!(h.query_by_label(&key("7")).is_none());

    click(&mut h, &field(Radix::Hex));
    assert_eq!(h.state().keypad_target(), Some(Radix::Hex));
    assert!(h.query_by_label(&key("7")).is_some());
    assert!(h.query_by_label(EN.keypad_hint).is_none());
    assert!(
        h.query_by_label(&fill(EN.keypad_input, &[&EN.hex]))
            .is_some()
    );

    // another field becomes the target
    click(&mut h, &field(Radix::Bin));
    assert_eq!(h.state().keypad_target(), Some(Radix::Bin));

    click(&mut h, EN.keypad_close);
    assert_eq!(h.state().keypad_target(), None);
    assert!(h.query_by_label(&key("7")).is_none());
}

#[test]
fn tapping_outside_closes_the_keypad() {
    let mut h = touch(IPAD_PORTRAIT, 0, BitWidth::W8, Signedness::Unsigned);
    click(&mut h, &field(Radix::Dec));
    assert!(h.state().keypad_target().is_some());
    // the tap still does what it does: the bit is set
    click(&mut h, "Bit 0");
    assert_eq!(h.state().keypad_target(), None);
    assert_eq!(h.state().value().raw(), 1);
}

#[test]
fn opened_field_stays_visible_above_the_keypad() {
    // Tablet in landscape, 64 bit: the octal field is the lowest one and
    // would be covered by the keypad.
    let mut h = touch(
        IPAD_LANDSCAPE,
        u64::MAX,
        BitWidth::W64,
        Signedness::Unsigned,
    );
    click(&mut h, &field(Radix::Oct));
    assert_eq!(h.state().keypad_target(), Some(Radix::Oct));
    let keypad = h.state().keypad_rect();
    let octal = h.state().field_rect(Radix::Oct);
    assert!(keypad.is_positive(), "keypad shown");
    assert!(
        octal.bottom() <= keypad.top(),
        "field {octal:?} hidden by keypad {keypad:?}"
    );
    assert!(octal.top() >= 0.0);
}

#[test]
fn flat_keypad_in_landscape() {
    let mut h = touch(IPAD_LANDSCAPE, 0, BitWidth::W32, Signedness::Unsigned);
    click(&mut h, &field(Radix::Dec));
    let landscape = h.state().keypad_rect().height();
    let mut h = touch(IPAD_PORTRAIT, 0, BitWidth::W32, Signedness::Unsigned);
    click(&mut h, &field(Radix::Dec));
    let portrait = h.state().keypad_rect().height();
    // 2 rows instead of 4
    assert!(landscape < portrait * 0.7, "{landscape} vs {portrait}");
}

#[test]
fn typing_with_the_keypad_updates_all_fields() {
    let mut h = touch(IPHONE, 4711, BitWidth::W32, Signedness::Signed);
    click(&mut h, &field(Radix::Dec));
    // the first digit replaces the value
    press_keys(&mut h, "123");
    click(&mut h, EN.keypad_sign);
    assert_eq!(h.state().field_text(Radix::Dec), "-123");
    assert_eq!(h.state().field_text(Radix::Hex), "FFFF FF85");
    assert_eq!(h.state().field_text(Radix::Oct), "37777777605");

    click(&mut h, EN.keypad_backspace);
    assert_eq!(h.state().field_text(Radix::Dec), "-12");
    assert_eq!(h.state().value().as_decimal(), -12);
}

#[test]
fn only_digits_of_the_field_are_enabled() {
    let mut h = touch(IPHONE, 0, BitWidth::W32, Signedness::Signed);
    for (radix, enabled, disabled) in [
        (Radix::Bin, "1", "2"),
        (Radix::Oct, "7", "8"),
        (Radix::Dec, "9", "A"),
        (Radix::Hex, "F", ""),
    ] {
        click(&mut h, &field(radix));
        assert!(!is_disabled(&h, &key(enabled)), "{radix:?}: {enabled}");
        if !disabled.is_empty() {
            assert!(is_disabled(&h, &key(disabled)), "{radix:?}: {disabled}");
        }
        // the sign only for signed decimal values
        assert_eq!(
            is_disabled(&h, EN.keypad_sign),
            radix != Radix::Dec,
            "{radix:?}"
        );
    }
    let mut h = touch(IPHONE, 0, BitWidth::W32, Signedness::Unsigned);
    click(&mut h, &field(Radix::Dec));
    assert!(is_disabled(&h, EN.keypad_sign));
}

#[test]
fn out_of_range_input_is_rejected_like_typed_input() {
    let mut h = touch(IPHONE, 7, BitWidth::W8, Signedness::Unsigned);
    click(&mut h, &field(Radix::Dec));
    press_keys(&mut h, "256");
    // red frame + status line, the value stays the last valid one
    assert!(h.state().field_error(Radix::Dec).is_some());
    assert_eq!(h.state().value().raw(), 25);
    let error = h.state().field_error(Radix::Dec).expect("error");
    assert!(h.query_by_label_contains(&error).is_some());

    // deleting the digit makes it valid again
    click(&mut h, EN.keypad_backspace);
    assert!(h.state().field_error(Radix::Dec).is_none());
    assert_eq!(h.state().value().raw(), 25);

    // closing with an invalid value discards it
    press_keys(&mut h, "9");
    assert!(h.state().field_error(Radix::Dec).is_some());
    click(&mut h, EN.keypad_close);
    assert!(h.state().field_error(Radix::Dec).is_none());
    assert_eq!(h.state().field_text(Radix::Dec), "25");
}

#[test]
fn hex_keypad_too_many_bits() {
    let mut h = touch(IPAD_PORTRAIT, 0, BitWidth::W8, Signedness::Unsigned);
    click(&mut h, &field(Radix::Hex));
    press_keys(&mut h, "FF");
    assert_eq!(h.state().value().raw(), 0xFF);
    press_keys(&mut h, "A");
    assert!(h.state().field_error(Radix::Hex).is_some());
    assert_eq!(h.state().value().raw(), 0xFF);
}

// ---- Desktop browser ---------------------------------------------------------------

#[test]
fn mouse_and_keyboard_keep_editable_fields() {
    let mut h = harness_with(
        app(0, BitWidth::W16, Signedness::Unsigned, false),
        [1000.0, 700.0],
    );
    // no keypad and no hint without a touch screen
    assert!(h.query_by_label(EN.keypad_hint).is_none());
    let label = field(Radix::Hex);
    h.get_by_label(&label).click();
    h.run();
    h.get_by_label(&label).type_text("1F");
    h.run();
    assert_eq!(h.state().keypad_target(), None);
    assert_eq!(h.state().value().raw(), 0x1F);
}
