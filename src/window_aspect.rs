//! Keeps the window's aspect ratio while it is resized with the mouse and
//! prevents it from becoming smaller than the content.
//!
//! winit has no API for aspect-ratio constraints, so this is done natively:
//!
//! - **Windows:** the window procedure is subclassed and `WM_SIZING` – sent
//!   continuously while the user drags a border – is corrected in place.
//!   The window therefore keeps its aspect ratio *during* the drag.
//! - **Other platforms:** no live constraint; the app falls back to snapping
//!   the window to the aspect ratio after resizing (see `app.rs`). The minimum
//!   size is enforced everywhere via eframe.
//!
//! The geometry itself ([`constrain`]) is plain math and unit-tested on all
//! platforms.

use std::sync::atomic::{AtomicU32, Ordering};

/// `true` if the platform keeps the aspect ratio live while dragging.
pub const LIVE_ASPECT_SUPPORTED: bool = cfg!(windows);

/// Which border or corner is being dragged (mirrors Windows' `WMSZ_*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Edge {
    fn moves_left(self) -> bool {
        matches!(self, Edge::Left | Edge::TopLeft | Edge::BottomLeft)
    }
    fn moves_top(self) -> bool {
        matches!(self, Edge::Top | Edge::TopLeft | Edge::TopRight)
    }
}

/// A window rectangle in physical pixels (outer frame, like Win32 `RECT`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Constraints for the client area (inside the window frame), in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Constraints {
    /// Width / height of the client area to keep.
    pub aspect: f32,
    pub min_width: f32,
    pub min_height: f32,
    /// Size of the window frame: outer size minus client size.
    pub frame_width: i32,
    pub frame_height: i32,
}

/// Adjusts the rectangle proposed while dragging `edge` so that the client
/// area keeps `aspect` and is not smaller than the minimum. The side opposite
/// to the dragged edge stays where it is.
pub fn constrain(rect: PixelRect, edge: Edge, c: &Constraints) -> PixelRect {
    if !(c.aspect.is_finite() && c.aspect > 0.0) {
        return rect;
    }
    let mut width = (rect.right - rect.left - c.frame_width) as f32;
    let mut height = (rect.bottom - rect.top - c.frame_height) as f32;

    match edge {
        // Dragging a side: that side decides, the other dimension follows.
        Edge::Left | Edge::Right => height = width / c.aspect,
        Edge::Top | Edge::Bottom => width = height * c.aspect,
        // Dragging a corner: follow the dimension that grew relatively more.
        _ => {
            if width / height.max(1.0) > c.aspect {
                height = width / c.aspect;
            } else {
                width = height * c.aspect;
            }
        }
    }
    if width < c.min_width {
        width = c.min_width;
        height = width / c.aspect;
    }
    if height < c.min_height {
        height = c.min_height;
        width = height * c.aspect;
    }

    let outer_width = width.round() as i32 + c.frame_width;
    let outer_height = height.round() as i32 + c.frame_height;
    let mut out = rect;
    if edge.moves_left() {
        out.left = rect.right - outer_width;
    } else {
        out.right = rect.left + outer_width;
    }
    if edge.moves_top() {
        out.top = rect.bottom - outer_height;
    } else {
        out.bottom = rect.top + outer_height;
    }
    out
}

// The window procedure runs on the UI thread but outside of egui, so the
// current constraints are shared through atomics (f32 bit patterns).
static ASPECT: AtomicU32 = AtomicU32::new(0);
static MIN_WIDTH: AtomicU32 = AtomicU32::new(0);
static MIN_HEIGHT: AtomicU32 = AtomicU32::new(0);

/// Updates the constraints: client aspect ratio and minimum client size in
/// physical pixels.
pub fn set_constraints(aspect: f32, min_width_px: f32, min_height_px: f32) {
    ASPECT.store(aspect.to_bits(), Ordering::Relaxed);
    MIN_WIDTH.store(min_width_px.to_bits(), Ordering::Relaxed);
    MIN_HEIGHT.store(min_height_px.to_bits(), Ordering::Relaxed);
}

/// Reads a constraint (only the Windows window procedure needs it).
#[cfg(windows)]
fn load(a: &AtomicU32) -> f32 {
    f32::from_bits(a.load(Ordering::Relaxed))
}

/// Hooks into the native window (once). Does nothing on unsupported platforms.
pub fn install(frame: &eframe::Frame) {
    #[cfg(windows)]
    windows::install(frame);
    #[cfg(not(windows))]
    let _ = frame;
}

#[cfg(windows)]
mod windows {
    use std::sync::atomic::{AtomicBool, Ordering};

    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetClientRect, GetWindowRect, WM_NCDESTROY, WM_SIZING, WMSZ_BOTTOM, WMSZ_BOTTOMLEFT,
        WMSZ_BOTTOMRIGHT, WMSZ_LEFT, WMSZ_RIGHT, WMSZ_TOP, WMSZ_TOPLEFT, WMSZ_TOPRIGHT,
    };

    use super::{ASPECT, Constraints, Edge, MIN_HEIGHT, MIN_WIDTH, PixelRect, constrain, load};

    const SUBCLASS_ID: usize = 0x4842_4331; // "HBC1"
    static INSTALLED: AtomicBool = AtomicBool::new(false);

    pub fn install(frame: &eframe::Frame) {
        if INSTALLED.load(Ordering::Relaxed) {
            return;
        }
        let Ok(handle) = frame.window_handle() else {
            return;
        };
        let RawWindowHandle::Win32(win32) = handle.as_raw() else {
            return;
        };
        let hwnd = win32.hwnd.get() as HWND;
        // SAFETY: `hwnd` is the live main window of this process; the
        // subclass is removed again on WM_NCDESTROY.
        if unsafe { SetWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID, 0) } != 0 {
            INSTALLED.store(true, Ordering::Relaxed);
        }
    }

    fn edge(wparam: WPARAM) -> Option<Edge> {
        Some(match wparam as u32 {
            WMSZ_LEFT => Edge::Left,
            WMSZ_RIGHT => Edge::Right,
            WMSZ_TOP => Edge::Top,
            WMSZ_BOTTOM => Edge::Bottom,
            WMSZ_TOPLEFT => Edge::TopLeft,
            WMSZ_TOPRIGHT => Edge::TopRight,
            WMSZ_BOTTOMLEFT => Edge::BottomLeft,
            WMSZ_BOTTOMRIGHT => Edge::BottomRight,
            _ => return None,
        })
    }

    unsafe extern "system" fn subclass_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _id: usize,
        _data: usize,
    ) -> LRESULT {
        if msg == WM_SIZING && lparam != 0 {
            if let Some(edge) = edge(wparam) {
                // SAFETY: for WM_SIZING, lparam points to the proposed RECT.
                unsafe { adjust(hwnd, edge, &mut *(lparam as *mut RECT)) };
            }
        } else if msg == WM_NCDESTROY {
            // SAFETY: removing our own subclass from the window being destroyed.
            unsafe { RemoveWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID) };
            INSTALLED.store(false, Ordering::Relaxed);
        }
        // SAFETY: forwards to the next window procedure (winit's).
        unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
    }

    unsafe fn adjust(hwnd: HWND, edge: Edge, rect: &mut RECT) {
        let aspect = load(&ASPECT);
        if aspect <= 0.0 {
            return; // not configured yet
        }
        let mut outer = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        let mut client = outer;
        // SAFETY: valid window handle and out-pointers.
        let ok = unsafe {
            GetWindowRect(hwnd, &mut outer) != 0 && GetClientRect(hwnd, &mut client) != 0
        };
        if !ok {
            return;
        }
        let constraints = Constraints {
            aspect,
            min_width: load(&MIN_WIDTH),
            min_height: load(&MIN_HEIGHT),
            frame_width: (outer.right - outer.left) - (client.right - client.left),
            frame_height: (outer.bottom - outer.top) - (client.bottom - client.top),
        };
        let proposed = PixelRect {
            left: rect.left,
            top: rect.top,
            right: rect.right,
            bottom: rect.bottom,
        };
        let r = constrain(proposed, edge, &constraints);
        *rect = RECT {
            left: r.left,
            top: r.top,
            right: r.right,
            bottom: r.bottom,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Client 400×200 (aspect 2), frame 16×40 → outer 416×240 at (100, 100).
    fn start() -> PixelRect {
        PixelRect {
            left: 100,
            top: 100,
            right: 516,
            bottom: 340,
        }
    }

    fn constraints() -> Constraints {
        Constraints {
            aspect: 2.0,
            min_width: 300.0,
            min_height: 150.0,
            frame_width: 16,
            frame_height: 40,
        }
    }

    fn client(r: PixelRect) -> (i32, i32) {
        (r.right - r.left - 16, r.bottom - r.top - 40)
    }

    #[test]
    fn dragging_right_edge_adjusts_height() {
        let mut r = start();
        r.right += 200; // client width 600
        let out = constrain(r, Edge::Right, &constraints());
        assert_eq!(client(out), (600, 300));
        assert_eq!((out.left, out.top), (100, 100), "left/top stay");
    }

    #[test]
    fn dragging_bottom_edge_adjusts_width() {
        let mut r = start();
        r.bottom += 100; // client height 300
        let out = constrain(r, Edge::Bottom, &constraints());
        assert_eq!(client(out), (600, 300));
        assert_eq!((out.left, out.top), (100, 100));
    }

    #[test]
    fn dragging_left_or_top_keeps_opposite_side() {
        let mut r = start();
        r.left -= 200;
        let out = constrain(r, Edge::Left, &constraints());
        assert_eq!(client(out), (600, 300));
        assert_eq!(out.right, 516, "right side stays");

        let mut r = start();
        r.top -= 100;
        let out = constrain(r, Edge::TopLeft, &constraints());
        assert_eq!(client(out), (600, 300));
        assert_eq!(
            (out.right, out.bottom),
            (516, 340),
            "bottom-right corner stays"
        );
    }

    #[test]
    fn corner_follows_the_larger_change() {
        let mut r = start();
        r.right += 400; // width ×2
        r.bottom += 20; // height barely changed
        let out = constrain(r, Edge::BottomRight, &constraints());
        assert_eq!(client(out), (800, 400));

        let mut r = start();
        r.right += 10;
        r.bottom += 200; // height ×2
        let out = constrain(r, Edge::BottomRight, &constraints());
        assert_eq!(client(out), (800, 400));
    }

    #[test]
    fn never_smaller_than_the_minimum() {
        let mut r = start();
        r.right -= 300; // client width 100
        let out = constrain(r, Edge::Right, &constraints());
        assert_eq!(client(out), (300, 150));

        let mut r = start();
        r.top += 150; // client height 50, dragged from the top
        let out = constrain(r, Edge::Top, &constraints());
        assert_eq!(client(out), (300, 150));
        assert_eq!(out.bottom, 340, "bottom stays when dragging the top");
    }

    #[test]
    fn invalid_aspect_leaves_rect_untouched() {
        let mut c = constraints();
        c.aspect = 0.0;
        assert_eq!(constrain(start(), Edge::Right, &c), start());
        c.aspect = f32::NAN;
        assert_eq!(constrain(start(), Edge::Right, &c), start());
    }
}
