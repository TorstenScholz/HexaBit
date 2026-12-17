//! Screen-dependent layout of the web version (pure functions, no egui state).
//!
//! The layout is chosen by the available size in points, never by the device:
//! iPadOS often reports itself as a Mac, so the user agent is unreliable.
//! The desktop app does not use this module, its layout is fixed (see `app`).

/// Below this width (points) the narrow layout is used (phones in portrait).
pub const NARROW_BELOW: f32 = 600.0;
/// Landscape screens lower than this (points) show "please rotate" instead of
/// the app (phones in landscape).
pub const ROTATE_BELOW_HEIGHT: f32 = 500.0;
/// On touch screens the content is at most this wide and centred.
pub const MAX_TOUCH_CONTENT_WIDTH: f32 = 860.0;
/// Minimum distance between two bits on touch screens, so a finger hits them.
pub const TOUCH_MIN_PITCH: f32 = 40.0;
/// Beyond this the bits would only get bigger, not easier to hit.
pub const TOUCH_MAX_PITCH: f32 = 48.0;

/// Basic form of the user interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// Labels left of the fields, like on the desktop (tablets, browsers).
    Wide,
    /// Everything stacked, compact menu (phones in portrait).
    Narrow,
    /// Too little height: only a hint to rotate the device.
    RotateDevice,
}

/// Form for a screen of `width` × `height` points.
pub fn form(width: f32, height: f32) -> Form {
    if height < width && height < ROTATE_BELOW_HEIGHT {
        Form::RotateDevice
    } else if width < NARROW_BELOW {
        Form::Narrow
    } else {
        Form::Wide
    }
}

/// The keypad is a flat bar (2 rows) when there is little height (landscape).
pub fn flat_keypad(width: f32, height: f32) -> bool {
    width > height
}

/// Sizes of the bit matrix in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MatrixGeometry {
    /// Byte boxes side by side: 4 (desktop), 2 or 1.
    pub bytes_per_row: u32,
    pub cell_width: f32,
    pub cell_height: f32,
    /// Free space between two neighbouring bits.
    pub cell_gap: f32,
    /// Extra space between the two nibbles of a byte.
    pub nibble_gap: f32,
    /// Space between two byte boxes.
    pub group_gap: f32,
    /// Inner margin of a byte box.
    pub group_margin: f32,
    pub index_font_size: f32,
    pub bit_font_size: f32,
}

/// Width of the frame line around a byte box (one point on each side).
const GROUP_STROKE: f32 = 1.0;

impl MatrixGeometry {
    /// The desktop matrix: 2 rows × 4 bytes, small cells for the mouse.
    pub const DESKTOP: Self = Self {
        bytes_per_row: 4,
        cell_width: 20.0,
        cell_height: 22.0,
        cell_gap: 5.0,
        nibble_gap: 12.0,
        group_gap: 8.0,
        group_margin: 6.0,
        index_font_size: 9.0,
        bit_font_size: 14.0,
    };

    /// Width available for the cells inside a byte box.
    pub fn group_inner_width(&self) -> f32 {
        8.0 * (self.cell_width + self.cell_gap) + self.nibble_gap
    }

    /// Outer width of one byte box including margin and frame.
    pub fn group_width(&self) -> f32 {
        self.group_inner_width() + 2.0 * (self.group_margin + GROUP_STROKE)
    }

    /// Width of one row of byte boxes.
    pub fn width(&self) -> f32 {
        let n = self.bytes_per_row as f32;
        n * self.group_width() + (n - 1.0) * self.group_gap
    }

    /// Distance from one bit to the next.
    pub fn pitch(&self) -> f32 {
        self.cell_width + self.cell_gap
    }

    /// Geometry with `bytes_per_row` boxes filling `width` – `None` if the
    /// bits would then be closer together than `min_pitch`.
    fn fitted(
        base: Self,
        bytes_per_row: u32,
        width: f32,
        min_pitch: f32,
        max_pitch: f32,
    ) -> Option<Self> {
        let n = bytes_per_row as f32;
        let group = (width - (n - 1.0) * base.group_gap) / n;
        let inner = group - 2.0 * (base.group_margin + GROUP_STROKE);
        let pitch = ((inner - base.nibble_gap) / 8.0).min(max_pitch);
        (pitch >= min_pitch).then(|| {
            let cell_width = pitch - base.cell_gap;
            Self {
                bytes_per_row,
                cell_width,
                ..base
            }
        })
    }
}

/// Bit matrix for a touch screen whose content is `width` points wide: as
/// many bytes per row as possible while every bit is at least
/// [`TOUCH_MIN_PITCH`] wide; the cells grow with the space up to [`TOUCH_MAX_PITCH`].
pub fn touch_geometry(width: f32) -> MatrixGeometry {
    let base = MatrixGeometry {
        bytes_per_row: 1,
        cell_width: TOUCH_MIN_PITCH - 6.0,
        cell_height: 0.0,
        cell_gap: 6.0,
        nibble_gap: 14.0,
        group_gap: 8.0,
        group_margin: 8.0,
        index_font_size: 11.0,
        bit_font_size: 0.0,
    };
    let fitted = [4, 2]
        .into_iter()
        .find_map(|n| MatrixGeometry::fitted(base, n, width, TOUCH_MIN_PITCH, TOUCH_MAX_PITCH))
        // One byte per row is the minimum, even if the bits get a bit smaller.
        .or_else(|| MatrixGeometry::fitted(base, 1, width, 1.0, TOUCH_MAX_PITCH))
        .unwrap_or(base);
    MatrixGeometry {
        cell_height: fitted.cell_width,
        bit_font_size: (fitted.cell_width * 0.55).round(),
        ..fitted
    }
}

/// Bit matrix for mouse and keyboard (desktop browsers): the desktop cells,
/// with fewer bytes per row if the window is too narrow for four.
pub fn mouse_geometry(width: f32) -> MatrixGeometry {
    let desktop = MatrixGeometry::DESKTOP;
    let bytes_per_row = [4, 2]
        .into_iter()
        .find(|&n| {
            MatrixGeometry {
                bytes_per_row: n,
                ..desktop
            }
            .width()
                <= width
        })
        .unwrap_or(1);
    MatrixGeometry {
        bytes_per_row,
        ..desktop
    }
}

/// Bytes shown in the matrix, highest first, split into rows: all eight
/// (those above the bit width are greyed out), or – with `hide_unused` –
/// only the bytes within `bits`.
pub fn byte_rows(bits: u32, bytes_per_row: u32, hide_unused: bool) -> Vec<Vec<u32>> {
    let count = if hide_unused { bits.div_ceil(8) } else { 8 };
    let bytes: Vec<u32> = (0..count).rev().collect();
    bytes
        .chunks(bytes_per_row.max(1) as usize)
        .map(<[u32]>::to_vec)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn form_switches_by_size_not_device() {
        // iPhone portrait, iPad portrait and landscape
        assert_eq!(form(393.0, 852.0), Form::Narrow);
        assert_eq!(form(820.0, 1180.0), Form::Wide);
        assert_eq!(form(1180.0, 820.0), Form::Wide);
        // iPhone landscape: rotate
        assert_eq!(form(852.0, 393.0), Form::RotateDevice);
        // threshold
        assert_eq!(form(NARROW_BELOW - 1.0, 900.0), Form::Narrow);
        assert_eq!(form(NARROW_BELOW, 900.0), Form::Wide);
        // a low but even narrower window is not "landscape"
        assert_eq!(form(300.0, 400.0), Form::Narrow);
    }

    #[test]
    fn flat_keypad_only_in_landscape() {
        assert!(flat_keypad(1180.0, 820.0));
        assert!(!flat_keypad(820.0, 1180.0));
        assert!(!flat_keypad(393.0, 852.0));
    }

    #[test]
    fn desktop_geometry_matches_the_desktop_matrix() {
        let g = MatrixGeometry::DESKTOP;
        assert_eq!(g.group_inner_width(), 8.0 * 20.0 + 8.0 * 5.0 + 12.0);
        assert_eq!(g.bytes_per_row, 4);
    }

    #[test]
    fn touch_bits_are_big_enough_to_tap() {
        // iPhone (393 pt minus margins): one byte per row
        let phone = touch_geometry(369.0);
        assert_eq!(phone.bytes_per_row, 1);
        // iPad portrait and landscape (content limited to 860 pt): two bytes
        let portrait = touch_geometry(796.0);
        assert_eq!(portrait.bytes_per_row, 2);
        let landscape = touch_geometry(MAX_TOUCH_CONTENT_WIDTH);
        assert_eq!(landscape.bytes_per_row, 2);
        for g in [phone, portrait, landscape] {
            assert!(g.pitch() >= TOUCH_MIN_PITCH, "{g:?}");
            assert!(g.pitch() <= TOUCH_MAX_PITCH + 0.01, "{g:?}");
        }
        // very wide: four bytes
        assert_eq!(touch_geometry(1500.0).bytes_per_row, 4);
    }

    #[test]
    fn touch_matrix_fits_the_width() {
        for width in [320.0, 369.0, 500.0, 600.0, 796.0, 860.0, 1500.0] {
            let g = touch_geometry(width);
            assert!(g.width() <= width + 0.01, "{width}: {g:?}");
            // bits are square
            assert_eq!(g.cell_width, g.cell_height);
        }
    }

    #[test]
    fn tiny_screens_still_get_one_byte_per_row() {
        let g = touch_geometry(300.0);
        assert_eq!(g.bytes_per_row, 1);
        assert!(g.width() <= 300.0);
    }

    #[test]
    fn mouse_geometry_keeps_desktop_cells() {
        let full = MatrixGeometry::DESKTOP.width();
        assert_eq!(mouse_geometry(full).bytes_per_row, 4);
        assert_eq!(mouse_geometry(full - 1.0).bytes_per_row, 2);
        assert_eq!(mouse_geometry(300.0).bytes_per_row, 1);
        assert_eq!(
            mouse_geometry(300.0).cell_width,
            MatrixGeometry::DESKTOP.cell_width
        );
    }

    #[test]
    fn byte_rows_hide_or_show_unused_bytes() {
        // desktop: all bytes, 2 × 4
        assert_eq!(
            byte_rows(32, 4, false),
            vec![vec![7, 6, 5, 4], vec![3, 2, 1, 0]]
        );
        // iPad: greyed out bytes stay
        assert_eq!(byte_rows(8, 2, false).len(), 4);
        // iPhone: only the bytes within the bit width
        assert_eq!(
            byte_rows(32, 1, true),
            vec![vec![3], vec![2], vec![1], vec![0]]
        );
        assert_eq!(byte_rows(8, 1, true), vec![vec![0]]);
        assert_eq!(byte_rows(64, 1, true).len(), 8);
    }
}
