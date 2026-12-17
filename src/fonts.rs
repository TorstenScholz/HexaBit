//! Embedded fonts.
//!
//! Martian Mono (SIL Open Font License, see `assets/fonts/OFL.txt`) is used
//! for all monospace text: the number fields and the bit matrix.

use eframe::egui::{
    self, FontData, FontFamily,
    epaint::text::{FontInsert, FontPriority, InsertFontFamily},
};

pub const MONO_FONT_NAME: &str = "MartianMono";

static MARTIAN_MONO: &[u8] = include_bytes!("../assets/fonts/MartianMonoNerdFontMono-Regular.ttf");

/// Registers Martian Mono as the preferred monospace font.
/// Calling this repeatedly is cheap: egui skips fonts it already knows.
pub fn install(ctx: &egui::Context) {
    ctx.add_font(FontInsert::new(
        MONO_FONT_NAME,
        FontData::from_static(MARTIAN_MONO),
        vec![InsertFontFamily {
            family: FontFamily::Monospace,
            priority: FontPriority::Highest,
        }],
    ));
}
