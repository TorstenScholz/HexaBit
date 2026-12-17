//! Scales the whole user interface with the window size.
//!
//! The layout is designed for [`BASE_SIZE`] (in logical points). The zoom
//! factor is derived from the *physical* window size and the display's
//! native scale factor, so it reacts both to resizing the window and to
//! changing the display resolution/scaling – without feedback loops, because
//! the physical size does not change when the zoom changes.

use eframe::egui::{self, Vec2, vec2};

/// Window size the layout is designed for (also the default window size).
pub const BASE_SIZE: Vec2 = vec2(960.0, 440.0);
pub const MIN_ZOOM: f32 = 0.5;
pub const MAX_ZOOM: f32 = 4.0;

/// Zoom factor at which [`BASE_SIZE`] just fits into the window.
pub fn zoom_for(physical_size: Vec2, native_pixels_per_point: f32) -> f32 {
    if physical_size.x <= 0.0 || physical_size.y <= 0.0 || native_pixels_per_point <= 0.0 {
        return 1.0;
    }
    let logical = physical_size / native_pixels_per_point;
    (logical.x / BASE_SIZE.x)
        .min(logical.y / BASE_SIZE.y)
        .clamp(MIN_ZOOM, MAX_ZOOM)
}

/// Adjusts the zoom factor of `ctx` to the current window size.
pub fn apply(ctx: &egui::Context) {
    let native = ctx.native_pixels_per_point().unwrap_or(1.0);
    let physical = ctx.content_rect().size() * ctx.pixels_per_point();
    let zoom = zoom_for(physical, native);
    // Small threshold against jitter caused by rounding to whole pixels.
    if (ctx.zoom_factor() - zoom).abs() > 0.005 {
        ctx.set_zoom_factor(zoom);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_size_gives_zoom_one() {
        assert_eq!(zoom_for(BASE_SIZE, 1.0), 1.0);
        // Same window on a 150 % display: physical pixels are 1.5× larger.
        assert_eq!(zoom_for(BASE_SIZE * 1.5, 1.5), 1.0);
    }

    #[test]
    fn larger_window_zooms_in_limited_by_smaller_side() {
        assert_eq!(zoom_for(BASE_SIZE * 2.0, 1.0), 2.0);
        // Twice as wide but same height: the height limits the zoom.
        assert_eq!(zoom_for(vec2(BASE_SIZE.x * 2.0, BASE_SIZE.y), 1.0), 1.0);
    }

    #[test]
    fn display_scale_change_keeps_relative_size() {
        // Moving the same physical window to a 200 % display halves the logical size.
        assert_eq!(zoom_for(BASE_SIZE * 2.0, 2.0), 1.0);
        assert_eq!(zoom_for(BASE_SIZE, 2.0), MIN_ZOOM);
    }

    #[test]
    fn zoom_is_clamped_and_robust() {
        assert_eq!(zoom_for(BASE_SIZE * 100.0, 1.0), MAX_ZOOM);
        assert_eq!(zoom_for(vec2(1.0, 1.0), 1.0), MIN_ZOOM);
        assert_eq!(zoom_for(Vec2::ZERO, 1.0), 1.0);
        assert_eq!(zoom_for(BASE_SIZE, 0.0), 1.0);
    }
}
