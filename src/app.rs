//! User interface (egui).

use std::path::PathBuf;
use std::sync::{Arc, mpsc};

use eframe::egui::{
    self, Align, Button, FontId, Frame, Id, LayerId, Layout, Margin, Modal, OpenUrl, Rect,
    RichText, Role, Stroke, StrokeKind, TextEdit, ThemePreference, Ui, UiBuilder, Vec2,
    ViewportCommand, WidgetInfo, vec2,
};
use eframe::emath::TSTransform;
use serde::{Deserialize, Serialize};

use crate::convert::{BitWidth, ParseError, Radix, Signedness, Value, range};
use crate::i18n::{self, Language, Texts, fill};
use crate::install::{self, Removal};
use crate::layout::{self, Form, MatrixGeometry};
use crate::update::{self, UpdateError, UpdateResult, UpdateStatus};
use crate::{fonts, scaling, window_aspect};

mod web_layout;

pub const APP_NAME: &str = "HexaBit";
const STORAGE_KEY: &str = "settings";

// Bit matrix geometry (logical points): see `MatrixGeometry::DESKTOP`. All
// groups get exactly the same size so that the frames line up in both rows.
/// Free space between two neighbouring bits – also between two set bits.
pub const CELL_GAP: f32 = MatrixGeometry::DESKTOP.cell_gap;
/// Horizontal space between label, field and copy button.
const FIELD_SPACING: f32 = 8.0;

/// Space around the content: left, right, below the menu bar and at the bottom.
pub const CONTENT_MARGIN: f32 = 12.0;
/// Time without size changes after which the window is fitted to the content.
const RESIZE_SETTLE_SECONDS: f64 = 0.4;
/// Tolerance (points) for "window already fits the content".
const FIT_TOLERANCE: f32 = 2.0;
/// Time without size changes after which a live-scaled frame is replaced by
/// a crisp one at the real zoom (see [`HexaBitApp::live_scale`]).
const LIVE_SCALE_SETTLE_SECONDS: f64 = 0.15;

/// Everything that is remembered between sessions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub value: Value,
    pub language: Language,
    pub theme: ThemePreference,
    /// Last window size in logical points (`None`: fit to the content).
    pub window_size: Option<[f32; 2]>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            value: Value::default(),
            language: Language::detect(),
            theme: ThemePreference::System,
            window_size: None,
        }
    }
}

impl Settings {
    /// Loads the settings from eframe's storage (defaults if missing/invalid).
    pub fn load(storage: Option<&dyn eframe::Storage>) -> Self {
        storage
            .and_then(|s| eframe::get_value(s, STORAGE_KEY))
            .unwrap_or_default()
    }

    pub fn store(&self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, STORAGE_KEY, self);
    }
}

type UpdateChecker = Arc<dyn Fn() -> UpdateResult + Send + Sync>;

/// State of one input field.
#[derive(Debug, Default, Clone)]
struct Field {
    text: String,
    error: Option<ParseError>,
}

/// Keeps the window size in line with the content (same margin on all sides).
#[derive(Debug, Default)]
struct WindowFit {
    fitted_once: bool,
    /// Frames rendered at zoom 1 while waiting for the first fit.
    zoom_one_frames: u8,
    /// Minimum window size last sent to eframe (physical pixels).
    min_size_px: Vec2,
    last_size: Vec2,
    last_change: f64,
    /// Physical window size of the last frame and when it last changed.
    last_physical: Vec2,
    last_physical_change: f64,
}

/// The on-screen keypad of the web version (touch screens only).
#[derive(Debug, Clone, Copy)]
struct KeypadState {
    /// Field the keys type into.
    radix: Radix,
    /// Just opened: the first digit replaces the value.
    fresh: bool,
    /// The content still has to be scrolled so the field stays visible.
    scroll_pending: bool,
    scroll_frames: u32,
}

/// State of the responsive web layout (unused by the desktop app).
#[derive(Debug)]
struct WebState {
    /// Fields are display-only and edited with the keypad.
    touch: bool,
    /// Touch sizes have been applied to the style.
    touch_style: bool,
    keypad: Option<KeypadState>,
    /// Field shown in the keypad header (kept while it slides out).
    keypad_radix: Radix,
    /// Screen rectangles of the last frame (tap outside closes the keypad).
    keypad_rect: Rect,
    field_rects: [Rect; 4],
    /// A tap started outside the keypad: close it when the finger is lifted.
    close_on_release: bool,
    form: Form,
    bytes_per_row: u32,
    /// The service worker has downloaded a new version.
    update_ready: bool,
    /// Colour last given to the page behind the canvas.
    #[cfg(target_arch = "wasm32")]
    page_background: Option<egui::Color32>,
}

impl Default for WebState {
    fn default() -> Self {
        Self {
            touch: false,
            touch_style: false,
            keypad: None,
            keypad_radix: Radix::Dec,
            keypad_rect: Rect::NOTHING,
            field_rects: [Rect::NOTHING; 4],
            close_on_release: false,
            form: Form::Wide,
            bytes_per_row: MatrixGeometry::DESKTOP.bytes_per_row,
            update_ready: false,
            #[cfg(target_arch = "wasm32")]
            page_background: None,
        }
    }
}

enum UpdateState {
    Idle,
    // The web version never checks online (see `start_update_check`).
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    Checking(mpsc::Receiver<UpdateResult>),
    Done(UpdateResult),
}

pub struct HexaBitApp {
    settings: Settings,
    fields: [Field; 4],
    /// The stored theme is pushed to egui once, afterwards egui is the source of truth.
    theme_applied: bool,
    auto_scale: bool,
    /// Width of the bit matrix (measured) – the fields end flush with it.
    matrix_width: Option<f32>,
    /// Size the window needs at the current zoom: content plus equal margins.
    design_size: Option<Vec2>,
    /// Screen rectangle of the content (without margins) of the last frame.
    content_rect: Rect,
    window_fit: WindowFit,
    /// While the window is being resized the zoom stays fixed and the finished
    /// frame is only scaled by this factor: no re-layout and no re-rendering of
    /// the fonts per frame, so resizing stays smooth. Once the size settles,
    /// the real zoom is applied and the frame is crisp again.
    live_scale: f32,
    show_about: bool,
    show_update: bool,
    update_state: UpdateState,
    update_checker: UpdateChecker,
    /// Menu entry handling: target paths and the executable to copy.
    installer: Option<(install::Layout, PathBuf)>,
    install_dialog: Option<InstallDialog>,
    /// Asking whether to really remove the application menu entry.
    confirm_remove: bool,
    /// Responsive layout of the web version instead of the fixed desktop
    /// window (`None` on the desktop).
    web: Option<WebState>,
}

/// Result of adding to / removing from the application menu.
struct InstallDialog {
    message: String,
    detail: Option<String>,
    error: bool,
}

impl Default for HexaBitApp {
    fn default() -> Self {
        Self::from_settings(Settings::default())
    }
}

impl HexaBitApp {
    /// Creates the app and restores the settings of the last session.
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let app = Self::from_settings(Settings::load(cc.storage));
        #[cfg(not(target_arch = "wasm32"))]
        let app = match (install::Layout::current(), std::env::current_exe()) {
            (Some(layout), Ok(exe)) => app.with_installer(layout, exe),
            _ => app,
        };
        // The browser decides the size: no zoom, no window fitting.
        #[cfg(target_arch = "wasm32")]
        let app = app
            .with_auto_scale(false)
            .with_web_layout(true)
            .with_touch(crate::web::coarse_pointer());
        app
    }

    pub fn from_settings(settings: Settings) -> Self {
        let mut app = Self {
            settings,
            fields: Default::default(),
            theme_applied: false,
            auto_scale: true,
            live_scale: 1.0,
            matrix_width: None,
            design_size: None,
            content_rect: Rect::NOTHING,
            window_fit: WindowFit::default(),
            show_about: false,
            show_update: false,
            update_state: UpdateState::Idle,
            update_checker: Arc::new(default_update_checker),
            installer: None,
            install_dialog: None,
            confirm_remove: false,
            web: None,
        };
        app.refresh_fields(None);
        app
    }

    /// Replaces the online check (e.g. in tests).
    pub fn with_update_checker(
        mut self,
        checker: impl Fn() -> UpdateResult + Send + Sync + 'static,
    ) -> Self {
        self.update_checker = Arc::new(checker);
        self
    }

    /// Enables the "Add to start menu" entry: `layout` says where the program
    /// and its menu entry go, `program` is the executable to copy.
    pub fn with_installer(mut self, layout: install::Layout, program: PathBuf) -> Self {
        self.installer = Some((layout, program));
        self
    }

    /// Uses the responsive layout of the web version (default in the browser;
    /// tests use it to check the phone and tablet layouts).
    pub fn with_web_layout(mut self, enabled: bool) -> Self {
        self.web = enabled.then(WebState::default);
        self
    }

    /// Web layout: treat the screen as a touch screen from the start (it is
    /// switched on anyway at the first touch).
    pub fn with_touch(mut self, touch: bool) -> Self {
        if let Some(web) = &mut self.web {
            web.touch = touch;
        }
        self
    }

    /// Web layout: a new version waits to be activated (normally reported by
    /// the service worker).
    pub fn set_update_ready(&mut self, ready: bool) {
        if let Some(web) = &mut self.web {
            web.update_ready = ready;
        }
    }

    /// Web layout: form chosen for the current screen size.
    pub fn form(&self) -> Option<Form> {
        self.web.as_ref().map(|w| w.form)
    }

    /// Web layout: byte boxes per row of the bit matrix.
    pub fn bytes_per_row(&self) -> u32 {
        self.web
            .as_ref()
            .map_or(MatrixGeometry::DESKTOP.bytes_per_row, |w| w.bytes_per_row)
    }

    /// Web layout: the field the keypad types into, if it is open.
    pub fn keypad_target(&self) -> Option<Radix> {
        self.web.as_ref()?.keypad.map(|k| k.radix)
    }

    /// Web layout: screen rectangle of the keypad (last frame).
    pub fn keypad_rect(&self) -> Rect {
        self.web.as_ref().map_or(Rect::NOTHING, |w| w.keypad_rect)
    }

    /// Web layout: screen rectangle of a field (last frame).
    pub fn field_rect(&self, radix: Radix) -> Rect {
        self.web
            .as_ref()
            .map_or(Rect::NOTHING, |w| w.field_rects[radix.index()])
    }

    pub fn is_install_dialog_open(&self) -> bool {
        self.install_dialog.is_some()
    }

    pub fn is_remove_confirmation_open(&self) -> bool {
        self.confirm_remove
    }

    /// Window size needed to show the content with [`CONTENT_MARGIN`] on all
    /// sides (in points). Known after the first frame.
    pub fn design_size(&self) -> Option<Vec2> {
        self.design_size
    }

    /// Screen rectangle of the content (without margins) of the last frame.
    pub fn content_rect(&self) -> Rect {
        self.content_rect
    }

    /// Enables/disables scaling the UI with the window size and fitting the
    /// window to the content (on by default).
    pub fn with_auto_scale(mut self, enabled: bool) -> Self {
        self.auto_scale = enabled;
        self
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn value(&self) -> Value {
        self.settings.value
    }

    pub fn language(&self) -> Language {
        self.settings.language
    }

    fn t(&self) -> &'static Texts {
        self.settings.language.texts()
    }

    /// Text currently shown in an input field.
    pub fn field_text(&self, radix: Radix) -> &str {
        &self.fields[radix.index()].text
    }

    /// Localized error message of an input field.
    pub fn field_error(&self, radix: Radix) -> Option<String> {
        self.fields[radix.index()]
            .error
            .as_ref()
            .map(|e| i18n::parse_error(self.language(), e))
    }

    pub fn is_update_dialog_open(&self) -> bool {
        self.show_update
    }

    pub fn is_about_dialog_open(&self) -> bool {
        self.show_about
    }

    /// Reformats all fields – except the one the user is typing in.
    fn refresh_fields(&mut self, except: Option<Radix>) {
        for radix in Radix::ALL {
            if Some(radix) == except {
                continue;
            }
            let field = &mut self.fields[radix.index()];
            field.text = self.settings.value.format_grouped(radix);
            field.error = None;
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn start_update_check(&mut self, _ctx: &egui::Context) {
        // Not offered in the browser: the service worker updates the app.
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn start_update_check(&mut self, ctx: &egui::Context) {
        let (tx, rx) = mpsc::channel();
        let checker = Arc::clone(&self.update_checker);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(checker());
            ctx.request_repaint();
        });
        self.update_state = UpdateState::Checking(rx);
        self.show_update = true;
    }

    fn poll_update_check(&mut self) {
        if let UpdateState::Checking(rx) = &self.update_state {
            match rx.try_recv() {
                Ok(result) => self.update_state = UpdateState::Done(result),
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.update_state = UpdateState::Done(Err(UpdateError::Aborted));
                }
            }
        }
    }

    /// Fonts, theme and zoom – things that have to happen before drawing.
    fn prepare_context(&mut self, ctx: &egui::Context) {
        fonts::install(ctx);

        if self.theme_applied {
            // The theme may also be changed via egui's own buttons.
            self.settings.theme = ctx.options(|o| o.theme_preference);
        } else {
            ctx.set_theme(self.settings.theme);
            self.theme_applied = true;
        }

        if self.auto_scale {
            // Ctrl +/- would be overridden immediately, so switch it off.
            ctx.options_mut(|o| o.zoom_with_keyboard = false);
            if self.window_fit.fitted_once {
                self.update_zoom(ctx);
            } else {
                // Start at zoom 1, ignoring a zoom egui restored from the last
                // session; the window is fitted to the content first.
                ctx.set_zoom_factor(1.0);
            }
        }
    }

    /// Follows the window size with the zoom – live-scaled while resizing,
    /// with the real zoom once the size has settled.
    fn update_zoom(&mut self, ctx: &egui::Context) {
        let design = self.design_size.unwrap_or(scaling::BASE_SIZE);
        let (now, physical) =
            ctx.input(|i| (i.time, i.content_rect().size() * i.pixels_per_point()));
        let fit = &mut self.window_fit;
        if (physical - fit.last_physical).abs().max_elem() > 0.5 {
            fit.last_physical = physical;
            fit.last_physical_change = now;
        }
        let resizing = now - fit.last_physical_change < LIVE_SCALE_SETTLE_SECONDS;
        if resizing {
            self.live_scale = scaling::target_zoom(ctx, design) / ctx.zoom_factor();
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(
                LIVE_SCALE_SETTLE_SECONDS,
            ));
        } else {
            self.live_scale = 1.0;
            scaling::apply(ctx, design);
        }
    }

    /// Scales everything drawn this frame by [`Self::live_scale`].
    fn apply_live_scale(&self, ctx: &egui::Context) {
        if (self.live_scale - 1.0).abs() < 0.001 {
            return;
        }
        let transform = TSTransform::from_scaling(self.live_scale);
        let mut layers: Vec<LayerId> = ctx.memory(|m| m.layer_ids().collect());
        layers.push(LayerId::background());
        layers.dedup();
        for layer in layers {
            ctx.transform_layer_shapes(layer, transform);
        }
    }

    /// Fits the window to the content so that there is the same margin on
    /// all sides: right at start, and again once the user has stopped
    /// resizing (the zoom then follows the window, the window snaps to the
    /// content's aspect ratio).
    fn fit_window(&mut self, ctx: &egui::Context) {
        let Some(design) = self.design_size else {
            return;
        };
        let (now, size, maximized, fullscreen, monitor) = ctx.input(|i| {
            let vp = i.viewport();
            (
                i.time,
                i.content_rect().size(),
                vp.maximized.unwrap_or(false),
                vp.fullscreen.unwrap_or(false),
                vp.monitor_size,
            )
        });
        let fit = &mut self.window_fit;

        // Never smaller than the content at zoom 1, and keep the aspect
        // ratio while dragging (live on Windows, see `window_aspect`).
        let native = ctx.native_pixels_per_point().unwrap_or(1.0);
        let min_px = design * native;
        window_aspect::set_constraints(design.x / design.y, min_px.x, min_px.y);
        if (min_px - fit.min_size_px).abs().max_elem() > 0.5 {
            // `MinInnerSize` is converted with the current pixels per point.
            let min_points = min_px / ctx.pixels_per_point();
            ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(min_points));
            fit.min_size_px = min_px;
        }

        if (size - fit.last_size).length() > 0.5 {
            fit.last_size = size;
            fit.last_change = now;
        }
        if !fit.fitted_once {
            // At start: wait until zoom 1 is really active (a zoom change only
            // takes effect in the next frame), then fit the window once.
            let native = ctx.native_pixels_per_point().unwrap_or(1.0);
            if (ctx.pixels_per_point() - native).abs() > 0.001 {
                fit.zoom_one_frames = 0;
                ctx.request_repaint();
                return;
            }
            // eframe converts the monitor size *before* each frame with the
            // zoom of the previous one, so it is only correct one frame later.
            if fit.zoom_one_frames < 1 {
                fit.zoom_one_frames += 1;
                ctx.request_repaint();
                return;
            }
            // Restore the size of the last session, or fit to the content.
            // At zoom 1, points are logical points – the unit we store.
            let saved = self.settings.window_size.map(Vec2::from);
            let target = scaling::startup_window_size(saved, design, monitor);
            if !(maximized || fullscreen) && (size - target).abs().max_elem() > FIT_TOLERANCE {
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(target));
            }
            fit.fitted_once = true;
            fit.last_change = now;
            return;
        }
        if !(maximized || fullscreen) {
            // Remember the logical window size for the next start.
            self.settings.window_size = Some((size * ctx.zoom_factor()).into());
        }
        let fits = (size - design).abs().max_elem() <= FIT_TOLERANCE;
        if fits || maximized || fullscreen {
            return;
        }
        if now - fit.last_change >= RESIZE_SETTLE_SECONDS {
            // After resizing: keep the zoom, snap to the content's aspect ratio.
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(design));
            fit.last_change = now;
        } else {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(RESIZE_SETTLE_SECONDS));
        }
    }

    // ---- User interface -----------------------------------------------------------

    /// Draws the whole user interface (also used by the UI tests).
    pub fn show(&mut self, ui: &mut Ui) {
        if self.web.is_some() {
            self.show_web(ui);
            return;
        }
        let ctx = ui.ctx().clone();
        self.prepare_context(&ctx);
        self.poll_update_check();

        let menu = if (self.live_scale - 1.0).abs() < 0.001 {
            self.panels(ui)
        } else {
            // Lay out on the area that fills the window once scaled, so that
            // nothing is cut off or scrolls while the window shrinks.
            let full = ui.max_rect();
            let rect = Rect::from_min_size(full.min, full.size() / self.live_scale);
            ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
                ui.set_clip_rect(rect);
                self.panels(ui)
            })
            .inner
        };

        // The matrix defines the width, the stacked rows the height.
        if let Some(width) = self.matrix_width {
            self.design_size = Some(vec2(
                width + 2.0 * CONTENT_MARGIN,
                menu.height() + self.content_rect.height() + 2.0 * CONTENT_MARGIN,
            ));
        }
        if self.auto_scale {
            self.fit_window(&ctx);
        }

        self.about_dialog(&ctx);
        self.update_dialog(&ctx);
        self.confirm_remove_dialog(&ctx);
        self.install_dialog(&ctx);
        if self.auto_scale {
            self.apply_live_scale(&ctx);
        }
    }

    /// Menu bar and content; returns the rectangle of the menu bar.
    fn panels(&mut self, ui: &mut Ui) -> Rect {
        let menu = egui::Panel::top("menu")
            .show(ui, |ui| self.menu_bar(ui))
            .response
            .rect;
        let frame =
            Frame::central_panel(ui.style()).inner_margin(Margin::same(CONTENT_MARGIN as i8));
        egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                self.settings_row(ui);
                ui.add_space(8.0);
                self.bit_matrix(ui, &MatrixGeometry::DESKTOP, false);
                ui.add_space(8.0);
                self.value_fields(ui);
                ui.add_space(8.0);
                self.operations(ui, false);
                ui.add_space(8.0);
                self.info(ui, false);
                self.content_rect = ui.min_rect();
            });
        });
        menu
    }

    fn menu_bar(&mut self, ui: &mut Ui) {
        let t = self.t();
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button(t.menu_file, |ui| self.file_menu(ui));
            ui.menu_button(t.menu_view, |ui| self.view_menu(ui));
            ui.menu_button(t.menu_help, |ui| self.help_menu(ui));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                self.theme_toggle(ui);
                ui.weak(format!("v{}", update::CURRENT_VERSION));
            });
        });
    }

    /// Whether the File menu has entries (in the browser it has none).
    fn has_file_menu(&self) -> bool {
        self.web.is_none() || self.installer.is_some()
    }

    fn file_menu(&mut self, ui: &mut Ui) {
        let t = self.t();
        if let Some((layout, _)) = &self.installer {
            let place = t.place(layout.platform);
            if layout.is_installed() {
                if ui.button(fill(t.menu_remove_from, &[&place])).clicked() {
                    self.confirm_remove = true;
                }
            } else {
                let hint = fill(t.menu_add_hint, &[&layout.program.display(), &place]);
                if ui
                    .button(fill(t.menu_add_to, &[&place]))
                    .on_hover_text(hint)
                    .clicked()
                {
                    self.add_to_app_menu();
                }
            }
            ui.separator();
        }
        // A browser tab is closed by the browser.
        if self.web.is_none() && ui.button(t.menu_quit).clicked() {
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
    }

    fn view_menu(&mut self, ui: &mut Ui) {
        let t = self.t();
        ui.label(RichText::new(t.menu_language).strong());
        for lang in Language::ALL {
            if ui
                .radio(self.settings.language == lang, lang.native_name())
                .clicked()
            {
                self.settings.language = lang;
            }
        }
        ui.separator();
        ui.label(RichText::new(t.menu_theme).strong());
        for (theme, label) in [
            (ThemePreference::System, t.theme_system),
            (ThemePreference::Light, t.theme_light),
            (ThemePreference::Dark, t.theme_dark),
        ] {
            if ui.radio(self.settings.theme == theme, label).clicked() {
                self.settings.theme = theme;
                ui.ctx().set_theme(theme);
            }
        }
    }

    fn help_menu(&mut self, ui: &mut Ui) {
        let t = self.t();
        if ui.button(t.menu_github).clicked() {
            ui.ctx().open_url(OpenUrl::new_tab(update::REPOSITORY_URL));
        }
        // The web version is updated by its service worker.
        if self.web.is_none() && ui.button(t.menu_check_updates).clicked() {
            let ctx = ui.ctx().clone();
            self.start_update_check(&ctx);
        }
        ui.separator();
        if ui.button(t.menu_about).clicked() {
            self.show_about = true;
        }
    }

    /// One button that cycles through follow system → light → dark.
    fn theme_toggle(&mut self, ui: &mut Ui) {
        let t = self.t();
        let (icon, name, next) = match self.settings.theme {
            ThemePreference::System => ("💻", t.theme_system, ThemePreference::Light),
            ThemePreference::Light => ("☀", t.theme_light, ThemePreference::Dark),
            ThemePreference::Dark => ("🌙", t.theme_dark, ThemePreference::System),
        };
        let response = ui
            .add(Button::new(RichText::new(icon).size(16.0)).frame(false))
            .on_hover_text(fill(t.theme_toggle_hint, &[&name]));
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, t.theme_toggle));
        if response.clicked() {
            self.settings.theme = next;
            ui.ctx().set_theme(next);
        }
    }

    fn settings_row(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            self.bit_width_choice(ui);
            ui.add_space(24.0);
            self.sign_choice(ui);
        });
    }

    fn bit_width_choice(&mut self, ui: &mut Ui) {
        let t = self.t();
        ui.label(t.bit_width);
        let mut width = self.settings.value.width();
        for w in BitWidth::ALL {
            ui.selectable_value(&mut width, w, w.label());
        }
        if width != self.settings.value.width() {
            self.settings.value.set_width(width);
            self.refresh_fields(None);
        }
    }

    fn sign_choice(&mut self, ui: &mut Ui) {
        let t = self.t();
        ui.label(t.signedness);
        let mut signedness = self.settings.value.signedness();
        ui.radio_value(&mut signedness, Signedness::Unsigned, t.unsigned);
        ui.radio_value(&mut signedness, Signedness::Signed, t.signed);
        if signedness != self.settings.value.signedness() {
            self.settings.value.set_signedness(signedness);
            self.refresh_fields(None);
        }
    }

    /// Byte groups in rows (desktop: 2 rows × 4). Every group and every cell
    /// has a fixed size, so all frames line up regardless of label widths.
    /// `hide_unused`: leave out the bytes above the bit width instead of
    /// greying them out.
    fn bit_matrix(&mut self, ui: &mut Ui, g: &MatrixGeometry, hide_unused: bool) {
        let mut toggled = None;
        let mut width: f32 = 0.0;
        let bits = self.settings.value.width().bits();
        for row in layout::byte_rows(bits, g.bytes_per_row, hide_unused) {
            let row_rect = ui
                .horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = g.group_gap;
                    for byte in row {
                        if let Some(bit) = self.bit_group(ui, byte * 8, g) {
                            toggled = Some(bit);
                        }
                    }
                })
                .response
                .rect;
            width = width.max(row_rect.width());
        }
        self.matrix_width = Some(width);
        if let Some(bit) = toggled {
            self.settings.value.toggle_bit(bit);
            self.refresh_fields(None);
        }
    }

    /// One byte (bits `low+7` … `low`). Returns the clicked bit, if any.
    fn bit_group(&self, ui: &mut Ui, low: u32, g: &MatrixGeometry) -> Option<u32> {
        let high = low + 7;
        let mut clicked = None;
        Frame::group(ui.style())
            .inner_margin(Margin::same(g.group_margin as i8))
            .show(ui, |ui| {
                ui.set_width(g.group_inner_width());
                ui.vertical(|ui| {
                    ui.label(RichText::new(format!("Bit {high} – {low}")).small());
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = g.cell_gap;
                        for bit in (low..=high).rev() {
                            if self.bit_cell(ui, bit, g) {
                                clicked = Some(bit);
                            }
                            if bit == low + 4 {
                                ui.add_space(g.nibble_gap);
                            }
                        }
                    });
                });
            });
        clicked
    }

    /// A single bit: its index on top, below a toggle showing 0/1.
    fn bit_cell(&self, ui: &mut Ui, bit: u32, g: &MatrixGeometry) -> bool {
        let enabled = bit < self.settings.value.width().bits();
        let on = self.settings.value.bit(bit);
        let hint = fill(self.t().bit_hint, &[&bit]);
        ui.vertical(|ui| {
            // Exact sizes for label and button (no padding), otherwise the
            // button would be wider than its cell and the rows would drift apart.
            ui.spacing_mut().button_padding = Vec2::ZERO;
            ui.spacing_mut().item_spacing.y = 2.0;
            let index = RichText::new(bit.to_string())
                .font(FontId::monospace(g.index_font_size))
                .weak();
            ui.add_sized(
                vec2(g.cell_width, g.index_font_size + 3.0),
                egui::Label::new(index),
            );
            let text =
                RichText::new(if on { "1" } else { "0" }).font(FontId::monospace(g.bit_font_size));
            let response = ui
                .add_enabled_ui(enabled, |ui| {
                    ui.add_sized(
                        vec2(g.cell_width, g.cell_height),
                        Button::selectable(on, text),
                    )
                })
                .inner
                .on_hover_text(hint);
            response.widget_info(|| {
                WidgetInfo::selected(Role::CheckBox, enabled, on, format!("Bit {bit}"))
            });
            response.clicked()
        })
        .inner
    }

    /// Width of the input fields: the copy buttons end flush with the right
    /// edge of the bit matrix, so the matrix alone defines the content width.
    fn field_width(&self, ui: &Ui) -> f32 {
        let t = self.t();
        let text_width = |text: String, style: egui::TextStyle| {
            let font = style.resolve(ui.style());
            ui.painter()
                .layout_no_wrap(text, font, egui::Color32::WHITE)
                .size()
                .x
        };
        let label = Radix::ALL
            .iter()
            .map(|r| text_width(t.radix_label(*r), egui::TextStyle::Body))
            .fold(0.0, f32::max);
        let copy = text_width(t.copy.to_string(), egui::TextStyle::Button)
            + 2.0 * ui.spacing().button_padding.x;
        let total = self.matrix_width.unwrap_or_else(|| ui.available_width());
        (total - label - copy - 2.0 * FIELD_SPACING).max(120.0)
    }

    fn value_fields(&mut self, ui: &mut Ui) {
        let t = self.t();
        let mut changed_value = None;
        let mut reformat = false;

        let field_size = vec2(self.field_width(ui), 22.0);

        egui::Grid::new("values")
            .num_columns(3)
            .spacing([FIELD_SPACING, 6.0])
            .show(ui, |ui| {
                for radix in Radix::ALL {
                    let label = ui.label(t.radix_label(radix));
                    let field = &mut self.fields[radix.index()];
                    let response = ui
                        .add_sized(
                            field_size,
                            TextEdit::singleline(&mut field.text)
                                .font(egui::TextStyle::Monospace)
                                .id_salt(radix.prefix().to_owned() + "field"),
                        )
                        .labelled_by(label.id);
                    if field.error.is_some() {
                        ui.painter().rect_stroke(
                            response.rect,
                            ui.visuals().widgets.inactive.corner_radius,
                            Stroke::new(1.5, ui.visuals().error_fg_color),
                            StrokeKind::Outside,
                        );
                    }

                    if response.changed() {
                        match self.settings.value.parse(radix, &field.text) {
                            Ok(raw) => {
                                field.error = None;
                                changed_value = Some((radix, raw));
                            }
                            Err(ParseError::Empty) => field.error = None,
                            Err(e) => field.error = Some(e),
                        }
                    }
                    if response.lost_focus() {
                        // On leaving: discard invalid input, normalize the format.
                        reformat = true;
                    }

                    let copy = ui
                        .button(t.copy)
                        .on_hover_text(fill(t.copy_hint, &[&t.radix(radix)]));
                    if copy.clicked() {
                        let text =
                            format!("{}{}", radix.prefix(), self.settings.value.format(radix));
                        ui.ctx().copy_text(text);
                    }
                    ui.end_row();
                }
            });

        if let Some((radix, raw)) = changed_value {
            self.settings.value.set_raw(raw);
            self.refresh_fields(Some(radix));
        }
        if reformat {
            self.refresh_fields(None);
        }
    }

    /// Operation buttons; `wrap`: continue on the next line if too narrow.
    fn operations(&mut self, ui: &mut Ui, wrap: bool) {
        let t = self.t();
        let value = &mut self.settings.value;
        let mut changed = true;
        wrapped_row(ui, wrap, |ui| {
            ui.label(t.operations);
            if ui.button("NOT").on_hover_text(t.op_not_hint).clicked() {
                value.not();
            } else if ui.button("−x").on_hover_text(t.op_negate_hint).clicked() {
                value.negate();
            } else if ui.button("<< 1").on_hover_text(t.op_shl_hint).clicked() {
                value.shift_left();
            } else if ui.button(">> 1").on_hover_text(t.op_shr_hint).clicked() {
                value.shift_right();
            } else if ui
                .add_enabled(value.width() != BitWidth::W8, Button::new(t.op_swap_bytes))
                .on_hover_text(t.op_swap_bytes_hint)
                .clicked()
            {
                value.swap_bytes();
            } else if ui
                .button(t.op_clear)
                .on_hover_text(t.op_clear_hint)
                .clicked()
            {
                value.set_raw(0);
            } else {
                changed = false;
            }
        });
        if changed {
            self.refresh_fields(None);
        }
    }

    /// Status line: the error of the field being edited (at most one field
    /// can have an error, since leaving a field discards invalid input),
    /// otherwise range, set bits and alternative interpretations.
    /// Always exactly one line, so the content height never changes.
    fn info(&self, ui: &mut Ui, wrap: bool) {
        let t = self.t();
        let error = Radix::ALL
            .iter()
            .find_map(|r| self.field_error(*r).map(|e| (*r, e)));
        wrapped_row(ui, wrap, |ui| {
            if let Some((radix, message)) = error {
                ui.colored_label(
                    ui.visuals().error_fg_color,
                    format!("⚠ {}: {message}", t.radix(radix)),
                );
                return;
            }
            let value = self.settings.value;
            let (min, max) = range(value.width(), value.signedness());
            ui.weak(fill(t.info_range, &[&min, &max]));
            ui.separator();
            ui.weak(fill(t.info_set_bits, &[&value.count_ones()]));
            if let Some(f) = value.as_float_string() {
                ui.separator();
                let kind = if value.width() == BitWidth::W32 {
                    "f32"
                } else {
                    "f64"
                };
                ui.weak(format!("IEEE 754 ({kind}): {f}"));
            }
            if let Some(c) = value.as_char() {
                ui.separator();
                ui.weak(fill(t.info_ascii, &[&c]));
            }
        });
    }

    fn add_to_app_menu(&mut self) {
        let Some((layout, program)) = &self.installer else {
            return;
        };
        let t = self.t();
        let place = t.place(layout.platform);
        self.install_dialog = Some(match install::add(layout, program) {
            Ok(()) => InstallDialog {
                message: fill(t.install_added, &[&place]),
                detail: Some(fill(t.install_location, &[&layout.program.display()])),
                error: false,
            },
            Err(e) => InstallDialog {
                message: fill(t.install_add_failed, &[&place, &e]),
                detail: None,
                error: true,
            },
        });
    }

    fn remove_from_app_menu(&mut self) {
        let Some((layout, program)) = &self.installer else {
            return;
        };
        let t = self.t();
        let place = t.place(layout.platform);
        let running = std::env::current_exe().unwrap_or_else(|_| program.clone());
        let (message, error) = match install::remove(layout, &running) {
            Ok(Removal::Done) => (fill(t.install_removed, &[&place]), false),
            Ok(Removal::ProgramDeletedOnExit) => {
                (fill(t.install_removed_on_exit, &[&place]), false)
            }
            Ok(Removal::NotOurs) => (fill(t.install_not_ours, &[&place]), true),
            Err(e) => (fill(t.install_remove_failed, &[&place, &e]), true),
        };
        self.install_dialog = Some(InstallDialog {
            message,
            detail: None,
            error,
        });
    }

    /// Asks before removing the application menu entry (Remove / Cancel).
    fn confirm_remove_dialog(&mut self, ctx: &egui::Context) {
        if !self.confirm_remove {
            return;
        }
        let Some((layout, _)) = &self.installer else {
            self.confirm_remove = false;
            return;
        };
        let t = self.t();
        let place = t.place(layout.platform);
        let mut remove = false;
        let modal = Modal::new(Id::unique("confirm_remove")).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.heading(APP_NAME);
            ui.add_space(4.0);
            ui.label(fill(t.install_remove_confirm, &[&place]));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(t.install_remove_button).clicked() {
                    remove = true;
                    ui.close();
                }
                if ui.button(t.cancel).clicked() {
                    ui.close();
                }
            });
        });
        if modal.should_close() {
            self.confirm_remove = false;
        }
        if remove {
            self.remove_from_app_menu();
        }
    }

    fn install_dialog(&mut self, ctx: &egui::Context) {
        let Some(dialog) = &self.install_dialog else {
            return;
        };
        let t = self.t();
        let modal = Modal::new(Id::unique("install")).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.heading(APP_NAME);
            ui.add_space(4.0);
            if dialog.error {
                ui.colored_label(ui.visuals().error_fg_color, &dialog.message);
            } else {
                ui.label(&dialog.message);
            }
            if let Some(detail) = &dialog.detail {
                ui.add_space(4.0);
                ui.weak(detail);
            }
            ui.add_space(8.0);
            ui.vertical_centered(|ui| {
                if ui.button(t.ok).clicked() {
                    ui.close();
                }
            });
        });
        if modal.should_close() {
            self.install_dialog = None;
        }
    }

    fn about_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_about {
            return;
        }
        let t = self.t();
        let modal = Modal::new(Id::unique("about")).show(ctx, |ui| {
            ui.set_width(400.0);
            ui.heading(APP_NAME);
            ui.label(fill(t.about_version, &[&update::CURRENT_VERSION]));
            ui.add_space(4.0);
            ui.label(t.about_description);
            ui.add_space(8.0);
            ui.hyperlink_to(t.about_docs, update::readme_url());
            ui.hyperlink_to(t.about_project_page, update::REPOSITORY_URL);
            ui.separator();
            ui.label(RichText::new(t.about_inspiration_title).strong());
            ui.label(t.about_inspiration_text);
            ui.add_space(8.0);
            ui.vertical_centered(|ui| {
                if ui.button(t.ok).clicked() {
                    ui.close();
                }
            });
        });
        if modal.should_close() {
            self.show_about = false;
        }
    }

    fn update_dialog(&mut self, ctx: &egui::Context) {
        if !self.show_update {
            return;
        }
        let t = self.t();
        let lang = self.language();
        let mut check_again = false;
        let modal = Modal::new(Id::unique("update")).show(ctx, |ui| {
            ui.set_width(400.0);
            ui.heading(t.update_title);
            ui.label(fill(t.installed_version, &[&update::CURRENT_VERSION]));
            ui.add_space(8.0);
            match &self.update_state {
                UpdateState::Idle | UpdateState::Checking(_) => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(t.update_checking);
                    });
                }
                UpdateState::Done(Ok(UpdateStatus::UpToDate { latest })) => {
                    ui.label(fill(t.update_up_to_date, &[latest]));
                }
                UpdateState::Done(Ok(UpdateStatus::Available { latest, url })) => {
                    ui.label(RichText::new(fill(t.update_available, &[latest])).strong());
                    ui.hyperlink_to(t.update_download, url);
                }
                UpdateState::Done(Ok(UpdateStatus::NoReleases)) => {
                    ui.label(t.update_no_releases);
                }
                UpdateState::Done(Err(e)) => {
                    let message = i18n::update_error(lang, e);
                    ui.colored_label(
                        ui.visuals().error_fg_color,
                        fill(t.update_failed, &[&message]),
                    );
                    ui.hyperlink_to(t.update_view_releases, update::releases_url());
                }
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let busy = matches!(self.update_state, UpdateState::Checking(_));
                if ui
                    .add_enabled(!busy, Button::new(t.update_check_again))
                    .clicked()
                {
                    check_again = true;
                }
                if ui.button(t.close).clicked() {
                    ui.close();
                }
            });
        });
        if check_again {
            self.start_update_check(ctx);
        }
        if modal.should_close() {
            self.show_update = false;
        }
    }
}

impl eframe::App for HexaBitApp {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        if self.auto_scale && self.web.is_none() {
            window_aspect::install(frame);
        }
        self.show(ui);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.settings.store(storage);
    }

    /// The panel colour: while shrinking the window, the live-scaled frame
    /// briefly leaves a strip uncovered, which then matches the theme.
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        visuals.panel_fill.to_normalized_gamma_f32()
    }
}

/// A row of widgets, continued on the next line if `wrap` and too narrow.
fn wrapped_row(ui: &mut Ui, wrap: bool, add_contents: impl FnOnce(&mut Ui)) {
    if wrap {
        ui.horizontal_wrapped(add_contents);
    } else {
        ui.horizontal(add_contents);
    }
}

/// The online check of the desktop app; the web version has none.
fn default_update_checker() -> UpdateResult {
    #[cfg(not(target_arch = "wasm32"))]
    return update::check_for_updates();
    #[cfg(target_arch = "wasm32")]
    return Err(UpdateError::Aborted);
}

/// Initial window size and minimum size (refined once the content is measured).
pub fn window_sizes() -> (Vec2, Vec2) {
    (scaling::BASE_SIZE, scaling::BASE_SIZE)
}
