//! Core logic: representation and conversion of fixed-width integers.
//!
//! A value is always stored as a bit pattern (`raw`) in a `u64`, masked to the
//! current bit width. Whether that pattern is interpreted as a signed number
//! (two's complement) or as an unsigned one only matters for decimal output.
//!
//! This module is UI- and language-agnostic; user-facing texts live in
//! [`crate::i18n`].

use serde::{Deserialize, Serialize};

/// Supported bit widths.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum BitWidth {
    #[default]
    W8,
    W16,
    W32,
    W64,
}

impl BitWidth {
    pub const ALL: [BitWidth; 4] = [BitWidth::W8, BitWidth::W16, BitWidth::W32, BitWidth::W64];

    /// Number of bits.
    pub const fn bits(self) -> u32 {
        match self {
            BitWidth::W8 => 8,
            BitWidth::W16 => 16,
            BitWidth::W32 => 32,
            BitWidth::W64 => 64,
        }
    }

    /// Number of bytes.
    pub const fn bytes(self) -> u32 {
        self.bits() / 8
    }

    /// Bit mask with all valid bits set.
    pub const fn mask(self) -> u64 {
        match self {
            BitWidth::W64 => u64::MAX,
            w => (1u64 << w.bits()) - 1,
        }
    }

    /// Label such as `8 Bit` (identical in all supported languages).
    pub fn label(self) -> String {
        format!("{} Bit", self.bits())
    }
}

/// How the bit pattern is interpreted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum Signedness {
    #[default]
    Unsigned,
    Signed,
}

/// Number systems a value can be entered and displayed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Radix {
    Dec,
    Hex,
    Bin,
    Oct,
}

impl Radix {
    pub const ALL: [Radix; 4] = [Radix::Dec, Radix::Hex, Radix::Bin, Radix::Oct];

    pub const fn base(self) -> u32 {
        match self {
            Radix::Dec => 10,
            Radix::Hex => 16,
            Radix::Bin => 2,
            Radix::Oct => 8,
        }
    }

    /// Prefix as used by common programming languages.
    pub const fn prefix(self) -> &'static str {
        match self {
            Radix::Dec => "",
            Radix::Hex => "0x",
            Radix::Bin => "0b",
            Radix::Oct => "0o",
        }
    }

    /// Position in [`Radix::ALL`], handy for indexing arrays.
    pub const fn index(self) -> usize {
        match self {
            Radix::Dec => 0,
            Radix::Hex => 1,
            Radix::Bin => 2,
            Radix::Oct => 3,
        }
    }
}

/// Errors while parsing user input. Localized messages: [`crate::i18n::parse_error`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// Input is empty (not a real error; the UI does not show it).
    Empty,
    /// Character not valid for the selected number system.
    InvalidDigit { ch: char, radix: Radix },
    /// Negative sign while the value is interpreted as unsigned.
    NegativeUnsigned,
    /// Decimal value outside the representable range.
    OutOfRange { min: i128, max: i128 },
    /// Bit pattern needs more bits than available.
    TooManyBits { width: BitWidth },
}

/// Smallest and largest representable decimal value.
pub fn range(width: BitWidth, signedness: Signedness) -> (i128, i128) {
    let bits = width.bits();
    match signedness {
        Signedness::Unsigned => (0, width.mask() as i128),
        Signedness::Signed => (-(1i128 << (bits - 1)), (1i128 << (bits - 1)) - 1),
    }
}

/// A value together with its bit width and signedness.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Value {
    raw: u64,
    width: BitWidth,
    signedness: Signedness,
}

impl Value {
    pub fn new(raw: u64, width: BitWidth, signedness: Signedness) -> Self {
        Self {
            raw: raw & width.mask(),
            width,
            signedness,
        }
    }

    pub fn raw(&self) -> u64 {
        self.raw
    }

    pub fn width(&self) -> BitWidth {
        self.width
    }

    pub fn signedness(&self) -> Signedness {
        self.signedness
    }

    /// Sets the bit pattern (excess bits are cut off).
    pub fn set_raw(&mut self, raw: u64) {
        self.raw = raw & self.width.mask();
    }

    /// Changes the bit width. Shrinking cuts off the upper bits.
    pub fn set_width(&mut self, width: BitWidth) {
        self.width = width;
        self.raw &= width.mask();
    }

    /// Changes only the interpretation; the bit pattern is kept.
    pub fn set_signedness(&mut self, signedness: Signedness) {
        self.signedness = signedness;
    }

    /// Value as a signed number (two's complement, sign-extended).
    pub fn as_signed(&self) -> i64 {
        let shift = 64 - self.width.bits();
        ((self.raw << shift) as i64) >> shift
    }

    /// Decimal value according to the current interpretation.
    pub fn as_decimal(&self) -> i128 {
        match self.signedness {
            Signedness::Unsigned => self.raw as i128,
            Signedness::Signed => self.as_signed() as i128,
        }
    }

    pub fn bit(&self, index: u32) -> bool {
        index < self.width.bits() && (self.raw >> index) & 1 == 1
    }

    /// Flips a single bit. Bits outside the bit width are ignored.
    pub fn toggle_bit(&mut self, index: u32) {
        if index < self.width.bits() {
            self.raw ^= 1 << index;
        }
    }

    /// Number of set bits.
    pub fn count_ones(&self) -> u32 {
        self.raw.count_ones()
    }

    // ---- Operations ------------------------------------------------------------

    /// Bitwise NOT (ones' complement).
    pub fn not(&mut self) {
        self.set_raw(!self.raw);
    }

    /// Two's complement negation (`-x`, wrapping like hardware does).
    pub fn negate(&mut self) {
        self.set_raw(self.raw.wrapping_neg());
    }

    /// Shifts left by one; the topmost bit falls out.
    pub fn shift_left(&mut self) {
        self.set_raw(self.raw << 1);
    }

    /// Shifts right by one: arithmetic (keeps the sign) when signed,
    /// logical otherwise.
    pub fn shift_right(&mut self) {
        let raw = match self.signedness {
            Signedness::Unsigned => self.raw >> 1,
            Signedness::Signed => (self.as_signed() >> 1) as u64,
        };
        self.set_raw(raw);
    }

    /// Reverses the byte order (big endian ⇄ little endian).
    pub fn swap_bytes(&mut self) {
        let shift = 64 - self.width.bits();
        self.set_raw(self.raw.swap_bytes() >> shift);
    }

    // ---- Alternative interpretations --------------------------------------------

    /// Bit pattern as an IEEE 754 floating point number (32 and 64 bit only).
    pub fn as_float_string(&self) -> Option<String> {
        match self.width {
            BitWidth::W32 => Some(format_float(f32::from_bits(self.raw as u32) as f64, true)),
            BitWidth::W64 => Some(format_float(f64::from_bits(self.raw), false)),
            _ => None,
        }
    }

    /// Printable ASCII character (8 bit only).
    pub fn as_char(&self) -> Option<char> {
        if self.width == BitWidth::W8 && (0x20..0x7f).contains(&self.raw) {
            Some(self.raw as u8 as char)
        } else {
            None
        }
    }

    // ---- Input / output ----------------------------------------------------------

    /// Parses input in the given number system and returns the bit pattern.
    ///
    /// Spaces and `_` are allowed as separators, as are the prefixes `0x`,
    /// `0b` and `0o` (case-insensitive). Decimal input may carry a sign;
    /// hex/binary/octal describe the bit pattern directly.
    pub fn parse(&self, radix: Radix, input: &str) -> Result<u64, ParseError> {
        parse(input, radix, self.width, self.signedness)
    }

    /// Compact output without separators (e.g. for the clipboard).
    pub fn format(&self, radix: Radix) -> String {
        match radix {
            Radix::Dec => self.as_decimal().to_string(),
            Radix::Hex => format!("{:0w$X}", self.raw, w = (self.width.bits() / 4) as usize),
            Radix::Bin => format!("{:0w$b}", self.raw, w = self.width.bits() as usize),
            Radix::Oct => format!("{:o}", self.raw),
        }
    }

    /// Readable output: hex in groups of four digits, binary in nibbles.
    pub fn format_grouped(&self, radix: Radix) -> String {
        group_digits(radix, &self.format(radix))
    }
}

/// Groups compact digits for display like [`Value::format_grouped`]: hex
/// and binary in blocks of four, counted from the right.
pub fn group_digits(radix: Radix, digits: &str) -> String {
    match radix {
        Radix::Hex | Radix::Bin => group_from_right(digits, 4),
        Radix::Dec | Radix::Oct => digits.to_string(),
    }
}

fn format_float(v: f64, single: bool) -> String {
    if v.is_nan() {
        "NaN".into()
    } else if v.is_infinite() {
        if v > 0.0 {
            "+∞".into()
        } else {
            "−∞".into()
        }
    } else {
        // Very large/small magnitudes in scientific notation, others plain.
        let abs = v.abs();
        let scientific = abs != 0.0 && !(1e-5..1e16).contains(&abs);
        match (single, scientific) {
            // Print f32 with f32 precision (shortest unambiguous representation).
            (true, true) => format!("{:e}", v as f32),
            (true, false) => format!("{}", v as f32),
            (false, true) => format!("{v:e}"),
            (false, false) => format!("{v}"),
        }
    }
}

/// Inserts a space every `n` characters, counted from the right.
fn group_from_right(s: &str, n: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len() + s.len() / n);
    for (i, c) in chars.iter().enumerate() {
        if i > 0 && (chars.len() - i).is_multiple_of(n) {
            out.push(' ');
        }
        out.push(*c);
    }
    out
}

fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> &'a str {
    // `get` instead of indexing: never slice in the middle of a UTF-8 character.
    match s.get(..prefix.len()) {
        Some(head) if head.eq_ignore_ascii_case(prefix) => &s[prefix.len()..],
        _ => s,
    }
}

/// See [`Value::parse`].
pub fn parse(
    input: &str,
    radix: Radix,
    width: BitWidth,
    signedness: Signedness,
) -> Result<u64, ParseError> {
    let cleaned: String = input
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '_')
        .collect();
    if cleaned.is_empty() {
        return Err(ParseError::Empty);
    }

    match radix {
        Radix::Dec => parse_decimal(&cleaned, width, signedness),
        _ => parse_pattern(&cleaned, radix, width),
    }
}

fn parse_decimal(s: &str, width: BitWidth, signedness: Signedness) -> Result<u64, ParseError> {
    let (negative, digits) = match s.as_bytes()[0] {
        b'-' => (true, &s[1..]),
        b'+' => (false, &s[1..]),
        _ => (false, s),
    };
    if digits.is_empty() {
        return Err(ParseError::Empty);
    }
    if let Some(ch) = digits.chars().find(|c| !c.is_ascii_digit()) {
        return Err(ParseError::InvalidDigit {
            ch,
            radix: Radix::Dec,
        });
    }
    if negative && signedness == Signedness::Unsigned && digits.bytes().any(|b| b != b'0') {
        return Err(ParseError::NegativeUnsigned);
    }

    let (min, max) = range(width, signedness);
    let out_of_range = ParseError::OutOfRange { min, max };
    // Very long digit strings overflow even i128 – that is "out of range" too.
    let magnitude: i128 = digits.parse().map_err(|_| out_of_range.clone())?;
    let value = if negative { -magnitude } else { magnitude };
    if value < min || value > max {
        return Err(out_of_range);
    }
    Ok((value as u64) & width.mask())
}

fn parse_pattern(s: &str, radix: Radix, width: BitWidth) -> Result<u64, ParseError> {
    let digits = strip_prefix_ci(s, radix.prefix());
    if digits.is_empty() {
        return Err(ParseError::Empty);
    }
    if let Some(ch) = digits.chars().find(|c| !c.is_digit(radix.base())) {
        return Err(ParseError::InvalidDigit { ch, radix });
    }
    let too_many = ParseError::TooManyBits { width };
    let value = u128::from_str_radix(digits, radix.base()).map_err(|_| too_many.clone())?;
    if value > width.mask() as u128 {
        return Err(too_many);
    }
    Ok(value as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use BitWidth::*;
    use Signedness::*;

    fn v(raw: u64, w: BitWidth, s: Signedness) -> Value {
        Value::new(raw, w, s)
    }

    // ---- Ranges ----------------------------------------------------------------

    #[test]
    fn ranges_match_rust_integer_types() {
        assert_eq!(range(W8, Unsigned), (0, u8::MAX as i128));
        assert_eq!(range(W16, Unsigned), (0, u16::MAX as i128));
        assert_eq!(range(W32, Unsigned), (0, u32::MAX as i128));
        assert_eq!(range(W64, Unsigned), (0, u64::MAX as i128));
        assert_eq!(range(W8, Signed), (i8::MIN as i128, i8::MAX as i128));
        assert_eq!(range(W16, Signed), (i16::MIN as i128, i16::MAX as i128));
        assert_eq!(range(W32, Signed), (i32::MIN as i128, i32::MAX as i128));
        assert_eq!(range(W64, Signed), (i64::MIN as i128, i64::MAX as i128));
    }

    #[test]
    fn masks() {
        assert_eq!(W8.mask(), 0xFF);
        assert_eq!(W16.mask(), 0xFFFF);
        assert_eq!(W32.mask(), 0xFFFF_FFFF);
        assert_eq!(W64.mask(), u64::MAX);
    }

    #[test]
    fn radix_index_matches_all_order() {
        for (i, r) in Radix::ALL.iter().enumerate() {
            assert_eq!(r.index(), i);
        }
    }

    // ---- Decimal input ---------------------------------------------------------

    #[test]
    fn decimal_boundaries_are_accepted() {
        for w in BitWidth::ALL {
            for s in [Unsigned, Signed] {
                let (min, max) = range(w, s);
                assert!(
                    parse(&min.to_string(), Radix::Dec, w, s).is_ok(),
                    "{w:?} {s:?} min"
                );
                assert!(
                    parse(&max.to_string(), Radix::Dec, w, s).is_ok(),
                    "{w:?} {s:?} max"
                );
            }
        }
    }

    #[test]
    fn decimal_just_outside_boundaries_is_rejected() {
        for w in BitWidth::ALL {
            for s in [Unsigned, Signed] {
                let (min, max) = range(w, s);
                let err = ParseError::OutOfRange { min, max };
                assert_eq!(
                    parse(&(max + 1).to_string(), Radix::Dec, w, s),
                    Err(err.clone())
                );
                if s == Signed {
                    assert_eq!(parse(&(min - 1).to_string(), Radix::Dec, w, s), Err(err));
                }
            }
        }
    }

    #[test]
    fn negative_decimal_is_twos_complement() {
        assert_eq!(parse("-1", Radix::Dec, W8, Signed), Ok(0xFF));
        assert_eq!(parse("-128", Radix::Dec, W8, Signed), Ok(0x80));
        assert_eq!(parse("-1", Radix::Dec, W16, Signed), Ok(0xFFFF));
        assert_eq!(parse("-2", Radix::Dec, W32, Signed), Ok(0xFFFF_FFFE));
        assert_eq!(parse("-1", Radix::Dec, W64, Signed), Ok(u64::MAX));
        assert_eq!(
            parse("-9223372036854775808", Radix::Dec, W64, Signed),
            Ok(0x8000_0000_0000_0000)
        );
    }

    #[test]
    fn negative_decimal_unsigned_is_rejected() {
        assert_eq!(
            parse("-5", Radix::Dec, W8, Unsigned),
            Err(ParseError::NegativeUnsigned)
        );
        // "-0" is harmless
        assert_eq!(parse("-0", Radix::Dec, W8, Unsigned), Ok(0));
    }

    #[test]
    fn decimal_accepts_plus_and_separators() {
        assert_eq!(parse("+42", Radix::Dec, W8, Unsigned), Ok(42));
        assert_eq!(
            parse(" 1_000 000 ", Radix::Dec, W32, Unsigned),
            Ok(1_000_000)
        );
    }

    #[test]
    fn decimal_rejects_invalid_characters() {
        for (input, ch) in [("12a", 'a'), ("1-2", '-'), ("1.5", '.')] {
            assert_eq!(
                parse(input, Radix::Dec, W8, Signed),
                Err(ParseError::InvalidDigit {
                    ch,
                    radix: Radix::Dec
                }),
                "{input}"
            );
        }
    }

    #[test]
    fn huge_decimal_is_out_of_range_not_a_panic() {
        let huge = "9".repeat(100);
        assert!(matches!(
            parse(&huge, Radix::Dec, W64, Unsigned),
            Err(ParseError::OutOfRange { .. })
        ));
    }

    #[test]
    fn empty_input() {
        for r in Radix::ALL {
            assert_eq!(parse("", r, W8, Unsigned), Err(ParseError::Empty));
            assert_eq!(parse("   ", r, W8, Unsigned), Err(ParseError::Empty));
            assert!(parse(r.prefix(), r, W8, Unsigned).is_err());
        }
        assert_eq!(parse("-", Radix::Dec, W8, Signed), Err(ParseError::Empty));
    }

    // ---- Bit pattern input -------------------------------------------------------

    #[test]
    fn hex_with_and_without_prefix_case_insensitive() {
        for input in ["ff", "FF", "0xff", "0XFF", "0x_F_F", "f f"] {
            assert_eq!(parse(input, Radix::Hex, W8, Unsigned), Ok(0xFF), "{input}");
        }
        assert_eq!(
            parse("DEAD BEEF", Radix::Hex, W32, Unsigned),
            Ok(0xDEAD_BEEF)
        );
    }

    #[test]
    fn hex_describes_bit_pattern_even_when_signed() {
        // 0x80 at 8 bit signed = -128
        let raw = parse("80", Radix::Hex, W8, Signed).unwrap();
        assert_eq!(v(raw, W8, Signed).as_decimal(), -128);
    }

    #[test]
    fn pattern_too_wide_is_rejected() {
        let err = Err(ParseError::TooManyBits { width: W8 });
        assert_eq!(parse("100", Radix::Hex, W8, Unsigned), err);
        assert_eq!(parse("1_0000_0000", Radix::Bin, W8, Unsigned), err);
        assert_eq!(parse("400", Radix::Oct, W8, Unsigned), err);
        assert_eq!(
            parse(&"F".repeat(40), Radix::Hex, W64, Unsigned),
            Err(ParseError::TooManyBits { width: W64 })
        );
        // leading zeros are fine
        assert_eq!(parse("000000FF", Radix::Hex, W8, Unsigned), Ok(0xFF));
    }

    #[test]
    fn binary_and_octal() {
        assert_eq!(parse("0b1010_0101", Radix::Bin, W8, Unsigned), Ok(0xA5));
        assert_eq!(parse("0o377", Radix::Oct, W8, Unsigned), Ok(0xFF));
        assert_eq!(parse("777", Radix::Oct, W16, Unsigned), Ok(0o777));
    }

    #[test]
    fn invalid_pattern_digits() {
        for (input, radix, ch) in [
            ("12", Radix::Bin, '2'),
            ("8", Radix::Oct, '8'),
            ("G", Radix::Hex, 'G'),
            ("ä", Radix::Hex, 'ä'),
        ] {
            assert_eq!(
                parse(input, radix, W8, Unsigned),
                Err(ParseError::InvalidDigit { ch, radix }),
                "{input}"
            );
        }
        // a minus sign is not allowed for bit patterns
        assert!(matches!(
            parse("-1", Radix::Hex, W8, Signed),
            Err(ParseError::InvalidDigit { ch: '-', .. })
        ));
    }

    // ---- Output ----------------------------------------------------------------

    #[test]
    fn formatting_pads_to_width() {
        let x = v(0x0A, W16, Unsigned);
        assert_eq!(x.format(Radix::Hex), "000A");
        assert_eq!(x.format(Radix::Bin), "0000000000001010");
        assert_eq!(x.format(Radix::Oct), "12");
        assert_eq!(x.format(Radix::Dec), "10");
    }

    #[test]
    fn grouped_formatting() {
        let x = v(0xDEAD_BEEF, W32, Unsigned);
        assert_eq!(x.format_grouped(Radix::Hex), "DEAD BEEF");
        assert_eq!(
            v(0xA5, W8, Unsigned).format_grouped(Radix::Bin),
            "1010 0101"
        );
        assert_eq!(group_from_right("12345", 4), "1 2345");
        assert_eq!(group_from_right("", 4), "");
    }

    #[test]
    fn signed_decimal_output() {
        assert_eq!(v(0xFF, W8, Signed).format(Radix::Dec), "-1");
        assert_eq!(v(0xFF, W8, Unsigned).format(Radix::Dec), "255");
        assert_eq!(v(0x7F, W8, Signed).format(Radix::Dec), "127");
        assert_eq!(v(u64::MAX, W64, Signed).format(Radix::Dec), "-1");
        assert_eq!(
            v(u64::MAX, W64, Unsigned).format(Radix::Dec),
            u64::MAX.to_string()
        );
    }

    // ---- State changes -----------------------------------------------------------

    #[test]
    fn new_masks_value() {
        assert_eq!(v(0x1FF, W8, Unsigned).raw(), 0xFF);
    }

    #[test]
    fn width_change_truncates_but_widening_keeps_bits() {
        let mut x = v(0xABCD, W16, Unsigned);
        x.set_width(W8);
        assert_eq!(x.raw(), 0xCD);
        x.set_width(W32);
        assert_eq!(x.raw(), 0xCD);
    }

    #[test]
    fn signedness_change_keeps_bit_pattern() {
        let mut x = v(0x80, W8, Unsigned);
        assert_eq!(x.as_decimal(), 128);
        x.set_signedness(Signed);
        assert_eq!(x.raw(), 0x80);
        assert_eq!(x.as_decimal(), -128);
    }

    #[test]
    fn toggling_bits() {
        let mut x = v(0, W8, Unsigned);
        x.toggle_bit(0);
        x.toggle_bit(7);
        assert_eq!(x.raw(), 0x81);
        assert!(x.bit(7));
        x.toggle_bit(7);
        assert_eq!(x.raw(), 0x01);
        // bits outside the width are ignored
        x.toggle_bit(8);
        x.toggle_bit(63);
        assert_eq!(x.raw(), 0x01);
        assert!(!x.bit(8));
        // bit 63 works at 64 bit
        let mut y = v(0, W64, Unsigned);
        y.toggle_bit(63);
        assert_eq!(y.raw(), 1 << 63);
    }

    #[test]
    fn operations() {
        let mut x = v(0x0F, W8, Unsigned);
        x.not();
        assert_eq!(x.raw(), 0xF0);

        let mut x = v(0x81, W8, Unsigned);
        x.shift_left();
        assert_eq!(x.raw(), 0x02, "topmost bit falls out");

        let mut x = v(0x80, W8, Unsigned);
        x.shift_right();
        assert_eq!(x.raw(), 0x40, "logical");

        let mut x = v(0x80, W8, Signed);
        x.shift_right();
        assert_eq!(x.raw(), 0xC0, "arithmetic");

        let mut x = v(1, W8, Signed);
        x.negate();
        assert_eq!(x.as_decimal(), -1);
        let mut x = v(0x80, W8, Signed); // -128
        x.negate();
        assert_eq!(x.as_decimal(), -128, "wraps like hardware");
    }

    #[test]
    fn byte_swap() {
        for (raw, w, expected) in [
            (0x12, W8, 0x12),
            (0x1234, W16, 0x3412),
            (0x1234_5678, W32, 0x7856_3412),
            (0x0102_0304_0506_0708, W64, 0x0807_0605_0403_0201),
        ] {
            let mut x = v(raw, w, Unsigned);
            x.swap_bytes();
            assert_eq!(x.raw(), expected, "{w:?}");
        }
    }

    #[test]
    fn float_interpretation() {
        let f = |raw, w| v(raw, w, Unsigned).as_float_string();
        assert_eq!(f(0x3F80_0000, W32).as_deref(), Some("1"));
        assert_eq!(f(0xC000_0000, W32).as_deref(), Some("-2"));
        assert_eq!(f(0x7FC0_0000, W32).as_deref(), Some("NaN"));
        assert_eq!(f(0x7F80_0000, W32).as_deref(), Some("+∞"));
        assert_eq!(f(0x3FB9_9999_9999_999A, W64).as_deref(), Some("0.1"));
        assert_eq!(f(0x3F80, W16), None);
        // extreme values in scientific notation instead of hundreds of digits
        assert_eq!(
            f(f64::MAX.to_bits(), W64).as_deref(),
            Some("1.7976931348623157e308")
        );
        assert_eq!(f(1, W32).as_deref(), Some("1e-45"));
        assert_eq!(f(0x8000_0000, W32).as_deref(), Some("-0"));
    }

    #[test]
    fn char_interpretation() {
        assert_eq!(v(0x41, W8, Unsigned).as_char(), Some('A'));
        assert_eq!(v(0x0A, W8, Unsigned).as_char(), None);
        assert_eq!(v(0x41, W16, Unsigned).as_char(), None);
    }
}

#[cfg(test)]
mod proptests {
    use super::*;
    use proptest::prelude::*;

    fn width() -> impl Strategy<Value = BitWidth> {
        prop::sample::select(BitWidth::ALL.to_vec())
    }
    fn signedness() -> impl Strategy<Value = Signedness> {
        prop::sample::select(vec![Signedness::Unsigned, Signedness::Signed])
    }
    fn radix() -> impl Strategy<Value = Radix> {
        prop::sample::select(Radix::ALL.to_vec())
    }

    proptest! {
        /// Every output can be parsed back losslessly – in all number systems,
        /// bit widths and interpretations.
        #[test]
        fn format_parse_roundtrip(raw: u64, w in width(), s in signedness(), r in radix()) {
            let x = Value::new(raw, w, s);
            prop_assert_eq!(x.parse(r, &x.format(r)), Ok(x.raw()));
            prop_assert_eq!(x.parse(r, &x.format_grouped(r)), Ok(x.raw()));
            let prefixed = format!("{}{}", r.prefix(), x.format(r));
            prop_assert_eq!(x.parse(r, &prefixed), Ok(x.raw()));
        }

        /// Conversion agrees with Rust's native integer types.
        #[test]
        fn matches_native_types(raw: u64) {
            let d = |w, s| Value::new(raw, w, s).as_decimal();
            prop_assert_eq!(d(BitWidth::W8, Signedness::Signed), (raw as i8) as i128);
            prop_assert_eq!(d(BitWidth::W16, Signedness::Signed), (raw as i16) as i128);
            prop_assert_eq!(d(BitWidth::W32, Signedness::Signed), (raw as i32) as i128);
            prop_assert_eq!(d(BitWidth::W64, Signedness::Signed), (raw as i64) as i128);
            prop_assert_eq!(d(BitWidth::W8, Signedness::Unsigned), (raw as u8) as i128);
            prop_assert_eq!(d(BitWidth::W16, Signedness::Unsigned), (raw as u16) as i128);
            prop_assert_eq!(d(BitWidth::W32, Signedness::Unsigned), (raw as u32) as i128);
            prop_assert_eq!(d(BitWidth::W64, Signedness::Unsigned), raw as i128);
        }

        /// The decimal value is always within the allowed range.
        #[test]
        fn decimal_always_in_range(raw: u64, w in width(), s in signedness()) {
            let (min, max) = range(w, s);
            let d = Value::new(raw, w, s).as_decimal();
            prop_assert!(min <= d && d <= max);
        }

        /// Applying these operations twice yields the original value.
        #[test]
        fn involutions(raw: u64, w in width(), s in signedness(), bit in 0u32..64) {
            let x = Value::new(raw, w, s);
            let mut y = x; y.not(); y.not(); prop_assert_eq!(y, x);
            let mut y = x; y.swap_bytes(); y.swap_bytes(); prop_assert_eq!(y, x);
            let mut y = x; y.negate(); y.negate(); prop_assert_eq!(y, x);
            let mut y = x; y.toggle_bit(bit); y.toggle_bit(bit); prop_assert_eq!(y, x);
        }

        /// The bit pattern never exceeds the mask.
        #[test]
        fn raw_never_exceeds_mask(raw: u64, w in width(), s in signedness()) {
            let mut x = Value::new(raw, w, s);
            prop_assert!(x.raw() <= w.mask());
            x.shift_left(); prop_assert!(x.raw() <= w.mask());
            x.shift_right(); prop_assert!(x.raw() <= w.mask());
            x.not(); prop_assert!(x.raw() <= w.mask());
            x.negate(); prop_assert!(x.raw() <= w.mask());
        }

        /// Arbitrary input never panics.
        #[test]
        fn parse_never_panics(input in ".{0,80}", w in width(), s in signedness(), r in radix()) {
            let _ = parse(&input, r, w, s);
        }
    }
}
