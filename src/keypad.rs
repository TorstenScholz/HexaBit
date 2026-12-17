//! On-screen keypad of the web version on touch screens (pure logic).
//!
//! The fields are display-only there, so the system keyboard never appears.
//! A tap on a field opens the keypad for it; the keys edit the field's text,
//! which is then checked with the same rules as typed input
//! ([`crate::convert::Value::parse`]).

use crate::convert::{Radix, Signedness, group_digits};

/// One key of the keypad.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// Digit 0–15 (0–9, A–F).
    Digit(u8),
    /// Changes the sign (signed decimal only).
    Sign,
    /// Deletes the last digit.
    Backspace,
}

impl Key {
    /// Text on the key.
    pub fn label(self) -> String {
        match self {
            Key::Digit(d) => char::from_digit(u32::from(d), 16)
                .unwrap_or('?')
                .to_ascii_uppercase()
                .to_string(),
            Key::Sign => "±".into(),
            Key::Backspace => "⌫".into(),
        }
    }

    /// Whether the key makes sense for the field being edited: only digits
    /// of its number system, the sign only for signed decimal values.
    pub fn is_enabled(self, radix: Radix, signedness: Signedness) -> bool {
        match self {
            Key::Digit(d) => u32::from(d) < radix.base(),
            Key::Sign => radix == Radix::Dec && signedness == Signedness::Signed,
            Key::Backspace => true,
        }
    }
}

/// A key and how many columns it spans.
pub type Slot = (Key, u8);

const fn d(digit: u8) -> Slot {
    (Key::Digit(digit), 1)
}

/// Portrait: 4 rows × 5 columns, the 0 spans three columns.
pub const PORTRAIT: [&[Slot]; 4] = [
    &[d(7), d(8), d(9), d(10), d(11)],
    &[d(4), d(5), d(6), d(12), d(13)],
    &[d(1), d(2), d(3), d(14), d(15)],
    &[(Key::Sign, 1), (Key::Digit(0), 3), (Key::Backspace, 1)],
];

/// Landscape (little height): a flat bar of 2 rows × 9 columns.
pub const FLAT: [&[Slot]; 2] = [
    &[
        d(0),
        d(1),
        d(2),
        d(3),
        d(4),
        d(5),
        d(6),
        d(7),
        (Key::Sign, 1),
    ],
    &[
        d(8),
        d(9),
        d(10),
        d(11),
        d(12),
        d(13),
        d(14),
        d(15),
        (Key::Backspace, 1),
    ],
];

/// Key rows for the portrait or the flat keypad.
pub fn rows(flat: bool) -> &'static [&'static [Slot]] {
    if flat { &FLAT } else { &PORTRAIT }
}

/// Columns of a key row layout.
pub fn columns(rows: &[&[Slot]]) -> u8 {
    rows.first()
        .map(|r| r.iter().map(|(_, span)| span).sum())
        .unwrap_or(1)
}

/// The field's text after pressing `key`.
///
/// `fresh` means the field has just been tapped: like a selected text field,
/// the first digit then replaces the value. Backspace and the sign always
/// work on the shown value. The result is grouped like the other fields
/// and never empty (deleting the last digit leaves `0`).
pub fn press(text: &str, key: Key, fresh: bool, radix: Radix) -> String {
    let cleaned: String = text
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '_')
        .collect();
    let (mut negative, mut digits) = match cleaned.strip_prefix(['-', '−']) {
        Some(rest) => (true, rest.to_string()),
        None => (false, cleaned),
    };
    match key {
        Key::Digit(_) => {
            if fresh {
                negative = false;
                digits.clear();
            }
            if digits == "0" {
                digits.clear();
            }
            digits.push_str(&key.label());
        }
        Key::Sign => negative = !negative,
        Key::Backspace => {
            digits.pop();
        }
    }
    if digits.is_empty() {
        digits.push('0');
        if key == Key::Backspace {
            negative = false;
        }
    }
    let sign = if negative { "-" } else { "" };
    format!("{sign}{}", group_digits(radix, &digits))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::convert::{BitWidth, ParseError, Value};

    fn digit(c: char) -> Key {
        Key::Digit(c.to_digit(16).expect("hex digit") as u8)
    }

    /// Presses the keys one after the other, starting from a just tapped field.
    fn type_keys(start: &str, keys: &[Key], radix: Radix) -> String {
        keys.iter()
            .enumerate()
            .fold(start.to_string(), |text, (i, &key)| {
                press(&text, key, i == 0, radix)
            })
    }

    fn typed(start: &str, digits: &str, radix: Radix) -> String {
        let keys: Vec<Key> = digits.chars().map(digit).collect();
        type_keys(start, &keys, radix)
    }

    #[test]
    fn layouts_have_all_sixteen_digits() {
        for flat in [false, true] {
            let mut found: Vec<u8> = rows(flat)
                .iter()
                .flat_map(|r| r.iter())
                .filter_map(|(k, _)| match k {
                    Key::Digit(d) => Some(*d),
                    _ => None,
                })
                .collect();
            found.sort_unstable();
            assert_eq!(found, (0..16).collect::<Vec<u8>>());
            // every row has the same number of columns
            let cols = columns(rows(flat));
            for row in rows(flat) {
                assert_eq!(row.iter().map(|(_, s)| s).sum::<u8>(), cols);
            }
        }
        assert_eq!(columns(&PORTRAIT), 5);
        assert_eq!(columns(&FLAT), 9);
    }

    #[test]
    fn labels() {
        assert_eq!(Key::Digit(0).label(), "0");
        assert_eq!(Key::Digit(9).label(), "9");
        assert_eq!(Key::Digit(10).label(), "A");
        assert_eq!(Key::Digit(15).label(), "F");
        assert_eq!(Key::Sign.label(), "±");
        assert_eq!(Key::Backspace.label(), "⌫");
    }

    #[test]
    fn only_digits_of_the_number_system_are_enabled() {
        let u = Signedness::Unsigned;
        let enabled = |radix| {
            (0..16)
                .filter(|&d| Key::Digit(d).is_enabled(radix, u))
                .count()
        };
        assert_eq!(enabled(Radix::Bin), 2);
        assert_eq!(enabled(Radix::Oct), 8);
        assert_eq!(enabled(Radix::Dec), 10);
        assert_eq!(enabled(Radix::Hex), 16);
        assert!(!Key::Digit(2).is_enabled(Radix::Bin, u));
        assert!(!Key::Digit(8).is_enabled(Radix::Oct, u));
        assert!(!Key::Digit(10).is_enabled(Radix::Dec, u));
        for radix in Radix::ALL {
            assert!(Key::Backspace.is_enabled(radix, u));
        }
    }

    #[test]
    fn sign_only_for_signed_decimal() {
        assert!(Key::Sign.is_enabled(Radix::Dec, Signedness::Signed));
        assert!(!Key::Sign.is_enabled(Radix::Dec, Signedness::Unsigned));
        for radix in [Radix::Hex, Radix::Bin, Radix::Oct] {
            assert!(!Key::Sign.is_enabled(radix, Signedness::Signed));
        }
    }

    #[test]
    fn first_digit_replaces_the_value() {
        assert_eq!(typed("4711", "12", Radix::Dec), "12");
        assert_eq!(typed("-5", "3", Radix::Dec), "3");
        assert_eq!(typed("FFFF FF85", "A", Radix::Hex), "A");
    }

    #[test]
    fn digits_are_appended_and_grouped() {
        assert_eq!(typed("0", "DEADBEEF", Radix::Hex), "DEAD BEEF");
        assert_eq!(typed("0", "101010", Radix::Bin), "10 1010");
        assert_eq!(typed("0", "12345", Radix::Dec), "12345");
        // leading zero is replaced, not kept
        assert_eq!(press("0", digit('7'), false, Radix::Oct), "7");
        assert_eq!(press("-0", digit('7'), false, Radix::Dec), "-7");
    }

    #[test]
    fn backspace_deletes_the_last_digit() {
        assert_eq!(
            press("DEAD BEEF", Key::Backspace, false, Radix::Hex),
            "DEA DBEE"
        );
        assert_eq!(press("123", Key::Backspace, true, Radix::Dec), "12");
        // the last digit leaves 0, also for negative numbers
        assert_eq!(press("7", Key::Backspace, false, Radix::Dec), "0");
        assert_eq!(press("-7", Key::Backspace, false, Radix::Dec), "0");
        assert_eq!(press("0", Key::Backspace, false, Radix::Dec), "0");
    }

    #[test]
    fn sign_toggles_and_keeps_the_digits() {
        assert_eq!(press("123", Key::Sign, true, Radix::Dec), "-123");
        assert_eq!(press("-123", Key::Sign, false, Radix::Dec), "123");
        // sign first, then digits
        assert_eq!(type_keys("0", &[Key::Sign, digit('5')], Radix::Dec), "-5");
    }

    #[test]
    fn results_are_checked_like_typed_input() {
        let value = Value::new(0, BitWidth::W8, Signedness::Unsigned);
        assert_eq!(
            value.parse(Radix::Dec, &typed("0", "255", Radix::Dec)),
            Ok(255)
        );
        assert_eq!(
            value.parse(Radix::Dec, &typed("0", "256", Radix::Dec)),
            Err(ParseError::OutOfRange { min: 0, max: 255 })
        );
        assert_eq!(
            value.parse(Radix::Hex, &typed("0", "1FF", Radix::Hex)),
            Err(ParseError::TooManyBits {
                width: BitWidth::W8
            })
        );
        let signed = Value::new(0, BitWidth::W8, Signedness::Signed);
        let text = type_keys(
            "0",
            &[digit('1'), digit('2'), digit('8'), Key::Sign],
            Radix::Dec,
        );
        assert_eq!(text, "-128");
        assert_eq!(signed.parse(Radix::Dec, &text), Ok(0x80));
    }
}
