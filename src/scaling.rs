//! Scales the whole user interface with the window size.
//!
//! The window is designed for a given size in points (the content plus its
//! margins, measured by the app; [`BASE_SIZE`] is only the initial guess). The zoom
//! factor is derived from the *physical* window size and the display's
//! native scale factor, so it reacts both to resizing the window and to
//! changing the display resolution/scaling – without feedback loops, because
//! the physical size does not change when the zoom changes.

use eframe::egui::{self, Vec2, vec2};

/// Initial guess of the design size, used before the first measurement
/// (and as the window size at start, so the first fit is barely visible).
pub const BASE_SIZE: Vec2 = vec2(952.0, 396.0);
pub const MIN_ZOOM: f32 = 0.5;
pub const MAX_ZOOM: f32 = 4.0;

/// Zoom factor at which `design` (points) just fits into the window.
pub fn zoom_for(physical_size: Vec2, native_pixels_per_point: f32, design: Vec2) -> f32 {
    if physical_size.x <= 0.0
        || physical_size.y <= 0.0
        || native_pixels_per_point <= 0.0
        || design.x <= 0.0
        || design.y <= 0.0
    {
        return 1.0;
    }
    let logical = physical_size / native_pixels_per_point;
    (logical.x / design.x)
        .min(logical.y / design.y)
        .clamp(MIN_ZOOM, MAX_ZOOM)
}

/// Window size (logical points) to use at start: the size saved in the last
/// session if it is plausible – at least the design size (the window may not
/// be smaller than the content), at most the monitor – otherwise the design
/// size itself.
pub fn startup_window_size(saved: Option<Vec2>, design: Vec2, monitor: Option<Vec2>) -> Vec2 {
    let Some(saved) = saved.filter(|s| s.is_finite()) else {
        return design;
    };
    let mut size = saved.max(design);
    if let Some(monitor) = monitor.filter(|m| m.is_finite() && m.min_elem() > 0.0) {
        size = size.min(monitor);
    }
    size
}

/// Zoom factor at which `design` fits the current window of `ctx`.
pub fn target_zoom(ctx: &egui::Context, design: Vec2) -> f32 {
    let native = ctx.native_pixels_per_point().unwrap_or(1.0);
    let physical = ctx.content_rect().size() * ctx.pixels_per_point();
    zoom_for(physical, native, design)
}

/// Adjusts the zoom factor of `ctx` so that `design` fits the window.
pub fn apply(ctx: &egui::Context, design: Vec2) {
    let zoom = target_zoom(ctx, design);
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
        assert_eq!(zoom_for(BASE_SIZE, 1.0, BASE_SIZE), 1.0);
        // Same window on a 150 % display: physical pixels are 1.5× larger.
        assert_eq!(zoom_for(BASE_SIZE * 1.5, 1.5, BASE_SIZE), 1.0);
    }

    #[test]
    fn larger_window_zooms_in_limited_by_smaller_side() {
        assert_eq!(zoom_for(BASE_SIZE * 2.0, 1.0, BASE_SIZE), 2.0);
        // Twice as wide but same height: the height limits the zoom.
        assert_eq!(
            zoom_for(vec2(BASE_SIZE.x * 2.0, BASE_SIZE.y), 1.0, BASE_SIZE),
            1.0
        );
    }

    #[test]
    fn display_scale_change_keeps_relative_size() {
        // Moving the same physical window to a 200 % display halves the logical size.
        assert_eq!(zoom_for(BASE_SIZE * 2.0, 2.0, BASE_SIZE), 1.0);
        assert_eq!(zoom_for(BASE_SIZE, 2.0, BASE_SIZE), MIN_ZOOM);
    }

    #[test]
    fn uses_the_given_design_size() {
        let design = vec2(400.0, 200.0);
        assert_eq!(zoom_for(design * 3.0, 1.0, design), 3.0);
        assert_eq!(zoom_for(design, 1.0, Vec2::ZERO), 1.0);
    }

    #[test]
    fn startup_size_restores_plausible_saved_size() {
        let design = vec2(900.0, 400.0);
        let monitor = Some(vec2(2560.0, 1440.0));
        // nothing saved → fit to content
        assert_eq!(startup_window_size(None, design, monitor), design);
        // saved size is restored
        let saved = vec2(1350.0, 600.0);
        assert_eq!(startup_window_size(Some(saved), design, monitor), saved);
        // too small → at least the content size
        assert_eq!(
            startup_window_size(Some(vec2(10.0, 10.0)), design, monitor),
            design
        );
        // larger than the monitor (e.g. monitor changed) → limited
        assert_eq!(
            startup_window_size(Some(vec2(5000.0, 3000.0)), design, monitor),
            vec2(2560.0, 1440.0)
        );
        // unknown monitor or garbage values
        assert_eq!(startup_window_size(Some(saved), design, None), saved);
        assert_eq!(
            startup_window_size(Some(vec2(f32::NAN, 1.0)), design, monitor),
            design
        );
    }

    #[test]
    fn zoom_is_clamped_and_robust() {
        assert_eq!(zoom_for(BASE_SIZE * 100.0, 1.0, BASE_SIZE), MAX_ZOOM);
        assert_eq!(zoom_for(vec2(1.0, 1.0), 1.0, BASE_SIZE), MIN_ZOOM);
        assert_eq!(zoom_for(Vec2::ZERO, 1.0, BASE_SIZE), 1.0);
        assert_eq!(zoom_for(BASE_SIZE, 0.0, BASE_SIZE), 1.0);
    }
}
