//! Embedded fonts (both under the SIL Open Font License, see `assets/fonts/`).
//!
//! - **Inter Tight** Regular: all regular text (menus, labels, buttons, dialogs).
//! - **Martian Mono**: all monospace text – the number fields and the bit matrix.

use eframe::egui::{
    self, FontData, FontFamily,
    epaint::text::{FontInsert, FontPriority, InsertFontFamily},
};

pub const UI_FONT_NAME: &str = "InterTight";
pub const MONO_FONT_NAME: &str = "MartianMono";

static INTER_TIGHT: &[u8] = include_bytes!("../assets/fonts/InterTight-Regular.ttf");
static MARTIAN_MONO: &[u8] = include_bytes!("../assets/fonts/MartianMonoNerdFontMono-Regular.ttf");

/// Registers Inter Tight as the preferred proportional font and Martian Mono as the
/// preferred monospace font. egui's bundled fonts stay as fallbacks (e.g. for
/// emoji). Calling this repeatedly is cheap: egui skips fonts it already knows.
pub fn install(ctx: &egui::Context) {
    for (name, data, family) in [
        (UI_FONT_NAME, INTER_TIGHT, FontFamily::Proportional),
        (MONO_FONT_NAME, MARTIAN_MONO, FontFamily::Monospace),
    ] {
        ctx.add_font(FontInsert::new(
            name,
            FontData::from_static(data),
            vec![InsertFontFamily {
                family,
                priority: FontPriority::Highest,
            }],
        ));
    }
}
