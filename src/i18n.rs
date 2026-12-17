//! User interface texts in German and English.
//!
//! Texts are plain `&'static str`. Templates use numbered placeholders
//! (`{0}`, `{1}`, …) that are filled in with [`fill`]; a unit test makes sure
//! both languages use exactly the same placeholders.

use std::fmt::Display;

use serde::{Deserialize, Serialize};

use crate::convert::{ParseError, Radix};
use crate::update::UpdateError;

/// Supported user interface languages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum Language {
    #[default]
    English,
    German,
}

impl Language {
    pub const ALL: [Language; 2] = [Language::English, Language::German];

    /// Name of the language in that language (for the language menu).
    pub const fn native_name(self) -> &'static str {
        match self {
            Language::English => "English",
            Language::German => "Deutsch",
        }
    }

    /// Picks the language from a locale such as `de-DE`, `de_AT.UTF-8` or `en-US`.
    pub fn from_locale(locale: &str) -> Self {
        let lang = locale.trim().get(..2).unwrap_or_default();
        if lang.eq_ignore_ascii_case("de") {
            Language::German
        } else {
            Language::English
        }
    }

    /// Language of the operating system, in the web version that of the
    /// browser (English if it cannot be determined).
    pub fn detect() -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        let locale = sys_locale::get_locale();
        #[cfg(target_arch = "wasm32")]
        let locale = crate::web::browser_language();
        locale.map(|l| Self::from_locale(&l)).unwrap_or_default()
    }

    pub fn texts(self) -> &'static Texts {
        match self {
            Language::English => &EN,
            Language::German => &DE,
        }
    }
}

/// Replaces `{0}`, `{1}`, … in `template` with the given arguments.
pub fn fill(template: &str, args: &[&dyn Display]) -> String {
    let mut out = template.to_string();
    for (i, arg) in args.iter().enumerate() {
        out = out.replace(&format!("{{{i}}}"), &arg.to_string());
    }
    out
}

macro_rules! texts {
    ($($name:ident),* $(,)?) => {
        /// All user interface texts of one language.
        #[derive(Debug)]
        pub struct Texts {
            $(pub $name: &'static str,)*
        }

        impl Texts {
            /// All entries as `(name, text)` – used by the tests.
            pub fn entries(&self) -> Vec<(&'static str, &'static str)> {
                vec![$((stringify!($name), self.$name),)*]
            }
        }
    };
}

texts! {
    // menu
    menu_file, menu_quit, menu_view, menu_help,
    menu_language, menu_theme, theme_system, theme_light, theme_dark,
    theme_toggle, theme_toggle_hint,
    menu_github, menu_check_updates, menu_about, installed_version,
    // application menu entry (start menu / applications)
    menu_add_to, menu_add_hint, menu_remove_from,
    place_windows, place_linux, place_macos,
    install_added, install_location, install_removed, install_removed_on_exit,
    install_add_failed, install_remove_failed,
    install_remove_confirm, install_remove_button, install_not_ours, cancel,
    // main window
    bit_width, signedness, unsigned, signed,
    dec, hex, bin, oct,
    copy, copy_hint, bit_hint,
    operations, op_not_hint, op_negate_hint, op_shl_hint, op_shr_hint,
    op_swap_bytes, op_swap_bytes_hint, op_clear, op_clear_hint,
    info_range, info_set_bits, info_ascii,
    // about dialog
    about_description, about_version, about_docs, about_project_page,
    about_inspiration_title, about_inspiration_text, ok,
    // update dialog
    update_title, update_checking, update_up_to_date, update_available,
    update_download, update_no_releases, update_failed, update_view_releases,
    update_check_again, close,
    // parse errors
    err_invalid_digit, err_negative_unsigned, err_out_of_range, err_too_many_bits,
    // update errors
    upd_err_no_repository, upd_err_connection, upd_err_status, upd_err_response,
    upd_err_version_format, upd_err_aborted,
    // web version (PWA)
    menu_main, keypad_hint, keypad_input, keypad_close, keypad_key, keypad_sign,
    keypad_backspace, rotate_hint, update_ready,
}

impl Texts {
    /// Name of the application menu of `platform`, e.g. "Start menu".
    pub fn place(&self, platform: crate::install::Platform) -> &'static str {
        use crate::install::Platform;
        match platform {
            Platform::Windows => self.place_windows,
            Platform::Linux => self.place_linux,
            Platform::MacOs => self.place_macos,
        }
    }

    pub fn radix(&self, radix: Radix) -> &'static str {
        match radix {
            Radix::Dec => self.dec,
            Radix::Hex => self.hex,
            Radix::Bin => self.bin,
            Radix::Oct => self.oct,
        }
    }

    /// Label of an input field, e.g. `Decimal:` – also used by the UI tests.
    pub fn radix_label(&self, radix: Radix) -> String {
        format!("{}:", self.radix(radix))
    }
}

pub static EN: Texts = Texts {
    menu_file: "File",
    menu_quit: "Quit",
    menu_view: "View",
    menu_help: "Help",
    menu_language: "Language",
    menu_theme: "Theme",
    theme_system: "System",
    theme_light: "Light",
    theme_dark: "Dark",
    theme_toggle: "Switch theme",
    theme_toggle_hint: "Theme: {0} – click to switch",
    menu_github: "On GitHub",
    menu_check_updates: "Check for updates",
    menu_about: "About HexaBit",
    installed_version: "Installed version: {0}",
    menu_add_to: "Add to {0}",
    menu_add_hint: "Copies the program to {0} and adds it to the {1}",
    menu_remove_from: "Remove from {0}",
    place_windows: "Start menu",
    place_linux: "application menu",
    place_macos: "Applications folder",
    install_added: "HexaBit has been added to the {0}. From now on you can start it from there – the downloaded file is no longer needed.",
    install_location: "Program location: {0}",
    install_removed: "HexaBit has been removed from the {0}.",
    install_removed_on_exit: "HexaBit has been removed from the {0}. The program file will be deleted when you close HexaBit.",
    install_add_failed: "⚠ HexaBit could not be added to the {0}: {1}",
    install_remove_failed: "⚠ HexaBit could not be removed from the {0}: {1}",
    install_remove_confirm: "Do you really want to remove HexaBit from the {0}?",
    install_remove_button: "Remove",
    install_not_ours: "⚠ The existing entry in the {0} was not created by HexaBit, so nothing was removed.",
    cancel: "Cancel",

    bit_width: "Bit width:",
    signedness: "Sign:",
    unsigned: "unsigned",
    signed: "signed",
    dec: "Decimal",
    hex: "Hexadecimal",
    bin: "Binary",
    oct: "Octal",
    copy: "Copy",
    copy_hint: "Copy {0} value with prefix to the clipboard",
    bit_hint: "Bit {0} (weight 2^{0})",
    operations: "Operations:",
    op_not_hint: "Invert all bits",
    op_negate_hint: "Two's complement negation",
    op_shl_hint: "Shift left by one",
    op_shr_hint: "Shift right by one (arithmetic when signed)",
    op_swap_bytes: "Swap bytes",
    op_swap_bytes_hint: "Reverse byte order (big ⇄ little endian)",
    op_clear: "Clear",
    op_clear_hint: "Set value to 0",
    info_range: "Range: {0} … {1}",
    info_set_bits: "Set bits: {0}",
    info_ascii: "ASCII: '{0}'",

    about_description: "Converts between decimal, hexadecimal, binary and octal – signed and unsigned, 8 to 64 bit.",
    about_version: "Version {0}",
    about_docs: "Documentation (README)",
    about_project_page: "Project page",
    about_inspiration_title: "Inspiration",
    about_inspiration_text: "HexaBit is a modern reinterpretation of “HEX-DEZ-BIN” (2008) by André Räppel, rebuilt from the ground up in Rust. With sincere thanks for the idea and the original.",
    ok: "OK",

    update_title: "Check for updates",
    update_checking: "Looking for a new version …",
    update_up_to_date: "✔ You are using the latest version ({0}).",
    update_available: "New version {0} available!",
    update_download: "Go to download",
    update_no_releases: "No version has been published yet.",
    update_failed: "⚠ Check failed: {0}",
    update_view_releases: "View releases in the browser",
    update_check_again: "Check again",
    close: "Close",

    err_invalid_digit: "Invalid character '{0}' for {1}",
    err_negative_unsigned: "Negative values require “signed”",
    err_out_of_range: "Value out of range {0} … {1}",
    err_too_many_bits: "Value does not fit into {0} bit",

    upd_err_no_repository: "No GitHub repository URL configured ({0})",
    upd_err_connection: "Connection failed: {0}",
    upd_err_status: "Server responded with status {0}",
    upd_err_response: "Invalid response: {0}",
    upd_err_version_format: "Unknown version format: {0}",
    upd_err_aborted: "Check ended unexpectedly",
    menu_main: "Menu",
    keypad_hint: "Tap a field to open the keypad",
    keypad_input: "Input: {0}",
    keypad_close: "× close",
    keypad_key: "Key {0}",
    keypad_sign: "Change sign",
    keypad_backspace: "Delete last digit",
    rotate_hint: "Please turn your device upright",
    update_ready: "New version available – update",
};

pub static DE: Texts = Texts {
    menu_file: "Datei",
    menu_quit: "Beenden",
    menu_view: "Ansicht",
    menu_help: "Hilfe",
    menu_language: "Sprache",
    menu_theme: "Design",
    theme_system: "System",
    theme_light: "Hell",
    theme_dark: "Dunkel",
    theme_toggle: "Design wechseln",
    theme_toggle_hint: "Design: {0} – zum Wechseln klicken",
    menu_github: "Auf GitHub",
    menu_check_updates: "Auf Updates prüfen",
    menu_about: "Über HexaBit",
    installed_version: "Installierte Version: {0}",
    menu_add_to: "Zum {0} hinzufügen",
    menu_add_hint: "Kopiert das Programm nach {0} und fügt es dem {1} hinzu",
    menu_remove_from: "Aus dem {0} entfernen",
    place_windows: "Startmenü",
    place_linux: "Anwendungsmenü",
    place_macos: "Programme-Ordner",
    install_added: "HexaBit wurde zum {0} hinzugefügt. Sie können die App ab sofort von dort starten – die heruntergeladene Datei wird nicht mehr benötigt.",
    install_location: "Speicherort: {0}",
    install_removed: "HexaBit wurde aus dem {0} entfernt.",
    install_removed_on_exit: "HexaBit wurde aus dem {0} entfernt. Die Programmdatei wird gelöscht, sobald Sie HexaBit beenden.",
    install_add_failed: "⚠ HexaBit konnte nicht zum {0} hinzugefügt werden: {1}",
    install_remove_failed: "⚠ HexaBit konnte nicht aus dem {0} entfernt werden: {1}",
    install_remove_confirm: "Möchten Sie HexaBit wirklich aus dem {0} entfernen?",
    install_remove_button: "Entfernen",
    install_not_ours: "⚠ Der vorhandene Eintrag im {0} stammt nicht von HexaBit – es wurde nichts entfernt.",
    cancel: "Abbrechen",

    bit_width: "Anzahl Bits:",
    signedness: "Vorzeichen:",
    unsigned: "unsigned",
    signed: "signed",
    dec: "Dezimal",
    hex: "Hexadezimal",
    bin: "Binär",
    oct: "Oktal",
    copy: "Kopieren",
    copy_hint: "{0}-Wert mit Präfix in die Zwischenablage kopieren",
    bit_hint: "Bit {0} (Wertigkeit 2^{0})",
    operations: "Operationen:",
    op_not_hint: "Alle Bits invertieren",
    op_negate_hint: "Zweierkomplement-Negation",
    op_shl_hint: "Eine Stelle nach links schieben",
    op_shr_hint: "Eine Stelle nach rechts schieben (signed: arithmetisch)",
    op_swap_bytes: "Bytes tauschen",
    op_swap_bytes_hint: "Byte-Reihenfolge umkehren (Big ⇄ Little Endian)",
    op_clear: "Löschen",
    op_clear_hint: "Wert auf 0 setzen",
    info_range: "Bereich: {0} … {1}",
    info_set_bits: "Gesetzte Bits: {0}",
    info_ascii: "ASCII: '{0}'",

    about_description: "Umrechnung zwischen Dezimal, Hexadezimal, Binär und Oktal – signed und unsigned, 8 bis 64 Bit.",
    about_version: "Version {0}",
    about_docs: "Dokumentation (README)",
    about_project_page: "Projektseite",
    about_inspiration_title: "Inspiration",
    about_inspiration_text: "HexaBit ist eine moderne Neuinterpretation von „HEX-DEZ-BIN“ (2008) von André Räppel – von Grund auf neu in Rust geschrieben. Herzlichen Dank für die Idee und das Original.",
    ok: "OK",

    update_title: "Auf Updates prüfen",
    update_checking: "Suche nach neuer Version …",
    update_up_to_date: "✔ Sie verwenden die aktuelle Version ({0}).",
    update_available: "Neue Version {0} verfügbar!",
    update_download: "Zum Download",
    update_no_releases: "Es wurde noch keine Version veröffentlicht.",
    update_failed: "⚠ Prüfung fehlgeschlagen: {0}",
    update_view_releases: "Versionen im Browser ansehen",
    update_check_again: "Erneut prüfen",
    close: "Schließen",

    err_invalid_digit: "Ungültiges Zeichen '{0}' für {1}",
    err_negative_unsigned: "Negative Werte sind nur bei „signed“ möglich",
    err_out_of_range: "Wert außerhalb des Bereichs {0} … {1}",
    err_too_many_bits: "Wert passt nicht in {0} Bit",

    upd_err_no_repository: "Keine GitHub-Repository-URL hinterlegt ({0})",
    upd_err_connection: "Verbindung fehlgeschlagen: {0}",
    upd_err_status: "Server antwortete mit Status {0}",
    upd_err_response: "Ungültige Antwort: {0}",
    upd_err_version_format: "Unbekanntes Versionsformat: {0}",
    upd_err_aborted: "Prüfung wurde unerwartet beendet",
    menu_main: "Menü",
    keypad_hint: "Feld antippen für Ziffernfeld",
    keypad_input: "Eingabe: {0}",
    keypad_close: "× schließen",
    keypad_key: "Taste {0}",
    keypad_sign: "Vorzeichen wechseln",
    keypad_backspace: "Letzte Ziffer löschen",
    rotate_hint: "Bitte Gerät hochkant drehen",
    update_ready: "Neue Version verfügbar – aktualisieren",
};

/// Localized message for a parse error.
pub fn parse_error(lang: Language, error: &ParseError) -> String {
    let t = lang.texts();
    match error {
        ParseError::Empty => String::new(),
        ParseError::InvalidDigit { ch, radix } => {
            fill(t.err_invalid_digit, &[ch, &t.radix(*radix)])
        }
        ParseError::NegativeUnsigned => t.err_negative_unsigned.to_string(),
        ParseError::OutOfRange { min, max } => fill(t.err_out_of_range, &[min, max]),
        ParseError::TooManyBits { width } => fill(t.err_too_many_bits, &[&width.bits()]),
    }
}

/// Localized message for an update check error.
pub fn update_error(lang: Language, error: &UpdateError) -> String {
    let t = lang.texts();
    match error {
        UpdateError::NoRepository(url) => fill(t.upd_err_no_repository, &[url]),
        UpdateError::Connection(e) => fill(t.upd_err_connection, &[e]),
        UpdateError::Status(code) => fill(t.upd_err_status, &[code]),
        UpdateError::InvalidResponse(e) => fill(t.upd_err_response, &[e]),
        UpdateError::VersionFormat(tag) => fill(t.upd_err_version_format, &[tag]),
        UpdateError::Aborted => t.upd_err_aborted.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::convert::BitWidth;

    /// Extracts the sorted, de-duplicated placeholders of a template.
    fn placeholders(s: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut rest = s;
        while let Some(start) = rest.find('{') {
            match rest[start..].find('}') {
                Some(end) => {
                    out.push(rest[start..start + end + 1].to_string());
                    rest = &rest[start + end + 1..];
                }
                None => break,
            }
        }
        out.sort();
        out.dedup();
        out
    }

    #[test]
    fn all_texts_present_with_matching_placeholders() {
        let en = EN.entries();
        let de = DE.entries();
        assert_eq!(en.len(), de.len());
        for ((name, en_text), (_, de_text)) in en.iter().zip(&de) {
            assert!(!en_text.trim().is_empty(), "EN.{name} is empty");
            assert!(!de_text.trim().is_empty(), "DE.{name} is empty");
            assert_eq!(
                placeholders(en_text),
                placeholders(de_text),
                "placeholders of `{name}` differ"
            );
        }
    }

    #[test]
    fn fill_replaces_numbered_placeholders() {
        assert_eq!(fill("{0} … {1}", &[&-128, &127]), "-128 … 127");
        assert_eq!(fill("Bit {0} (2^{0})", &[&5]), "Bit 5 (2^5)");
        assert_eq!(fill("no placeholder", &[&1]), "no placeholder");
    }

    #[test]
    fn locale_detection() {
        assert_eq!(Language::from_locale("de-DE"), Language::German);
        assert_eq!(Language::from_locale("de_AT.UTF-8"), Language::German);
        assert_eq!(Language::from_locale("DE"), Language::German);
        assert_eq!(Language::from_locale("en-US"), Language::English);
        assert_eq!(Language::from_locale("fr-FR"), Language::English);
        assert_eq!(Language::from_locale(""), Language::English);
        assert_eq!(Language::from_locale("ü"), Language::English);
    }

    #[test]
    fn parse_errors_are_localized() {
        let err = ParseError::OutOfRange {
            min: -128,
            max: 127,
        };
        assert_eq!(
            parse_error(Language::English, &err),
            "Value out of range -128 … 127"
        );
        assert_eq!(
            parse_error(Language::German, &err),
            "Wert außerhalb des Bereichs -128 … 127"
        );
        let err = ParseError::InvalidDigit {
            ch: 'G',
            radix: Radix::Hex,
        };
        assert_eq!(
            parse_error(Language::German, &err),
            "Ungültiges Zeichen 'G' für Hexadezimal"
        );
        let err = ParseError::TooManyBits {
            width: BitWidth::W8,
        };
        assert_eq!(
            parse_error(Language::English, &err),
            "Value does not fit into 8 bit"
        );
        assert_eq!(parse_error(Language::German, &ParseError::Empty), "");
    }

    #[test]
    fn update_errors_are_localized() {
        assert_eq!(
            update_error(Language::English, &UpdateError::Status(500)),
            "Server responded with status 500"
        );
        assert_eq!(
            update_error(Language::German, &UpdateError::Status(500)),
            "Server antwortete mit Status 500"
        );
    }

    #[test]
    fn credits_mention_original_author_in_both_languages() {
        for lang in Language::ALL {
            let text = lang.texts().about_inspiration_text;
            assert!(text.contains("André Räppel"), "{lang:?}");
            assert!(text.contains("HEX-DEZ-BIN"), "{lang:?}");
        }
    }
}
