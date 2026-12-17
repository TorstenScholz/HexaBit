//! User interface (egui).

use std::sync::{Arc, mpsc};

use eframe::egui::{
    self, Align, Button, FontId, Frame, Id, Layout, Margin, Modal, OpenUrl, RichText, Role,
    TextEdit, ThemePreference, Ui, Vec2, ViewportCommand, WidgetInfo, vec2,
};
use serde::{Deserialize, Serialize};

use crate::convert::{BitWidth, ParseError, Radix, Signedness, Value, range};
use crate::i18n::{self, Language, Texts, fill};
use crate::update::{self, UpdateError, UpdateResult, UpdateStatus};
use crate::{fonts, scaling};

pub const APP_NAME: &str = "HexBinCalc";
const STORAGE_KEY: &str = "settings";

// Bit matrix geometry (logical points). All groups get exactly the same size
// so that the frames line up in both rows.
const CELL_WIDTH: f32 = 22.0;
const CELL_GAP: f32 = 2.0;
const NIBBLE_GAP: f32 = 6.0;
const GROUP_GAP: f32 = 8.0;
const GROUP_MARGIN: i8 = 6;
const GROUP_INNER_WIDTH: f32 = 8.0 * CELL_WIDTH + 8.0 * CELL_GAP + NIBBLE_GAP;

/// Everything that is remembered between sessions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub value: Value,
    pub language: Language,
    pub theme: ThemePreference,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            value: Value::default(),
            language: Language::detect(),
            theme: ThemePreference::System,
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

enum UpdateState {
    Idle,
    Checking(mpsc::Receiver<UpdateResult>),
    Done(UpdateResult),
}

pub struct HexBinApp {
    settings: Settings,
    fields: [Field; 4],
    /// The stored theme is pushed to egui once, afterwards egui is the source of truth.
    theme_applied: bool,
    auto_scale: bool,
    show_about: bool,
    show_update: bool,
    update_state: UpdateState,
    update_checker: UpdateChecker,
}

impl Default for HexBinApp {
    fn default() -> Self {
        Self::from_settings(Settings::default())
    }
}

impl HexBinApp {
    /// Creates the app and restores the settings of the last session.
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::from_settings(Settings::load(cc.storage))
    }

    pub fn from_settings(settings: Settings) -> Self {
        let mut app = Self {
            settings,
            fields: Default::default(),
            theme_applied: false,
            auto_scale: true,
            show_about: false,
            show_update: false,
            update_state: UpdateState::Idle,
            update_checker: Arc::new(update::check_for_updates),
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

    /// Enables/disables scaling the UI with the window size (on by default).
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
            scaling::apply(ctx);
        }
    }

    // ---- User interface -----------------------------------------------------------

    /// Draws the whole user interface (also used by the UI tests).
    pub fn show(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.prepare_context(&ctx);
        self.poll_update_check();

        egui::Panel::top("menu").show(ui, |ui| self.menu_bar(ui));
        egui::CentralPanel::default_margins().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                self.settings_row(ui);
                ui.add_space(8.0);
                self.bit_matrix(ui);
                ui.add_space(8.0);
                self.value_fields(ui);
                ui.add_space(8.0);
                self.operations(ui);
                ui.add_space(8.0);
                self.info(ui);
            });
        });

        self.about_dialog(&ctx);
        self.update_dialog(&ctx);
    }

    fn menu_bar(&mut self, ui: &mut Ui) {
        let t = self.t();
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button(t.menu_file, |ui| {
                if ui.button(t.menu_quit).clicked() {
                    ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                }
            });

            ui.menu_button(t.menu_view, |ui| {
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
            });

            ui.menu_button(t.menu_help, |ui| {
                if ui.button(t.menu_docs).clicked() {
                    ui.ctx().open_url(OpenUrl::new_tab(update::readme_url()));
                }
                if ui.button(t.menu_check_updates).clicked() {
                    let ctx = ui.ctx().clone();
                    self.start_update_check(&ctx);
                }
                ui.separator();
                if ui.button(t.menu_about).clicked() {
                    self.show_about = true;
                }
                ui.separator();
                ui.weak(fill(t.installed_version, &[&update::CURRENT_VERSION]));
            });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                egui::widgets::global_theme_preference_buttons(ui);
                ui.weak(format!("v{}", update::CURRENT_VERSION));
            });
        });
    }

    fn settings_row(&mut self, ui: &mut Ui) {
        let t = self.t();
        ui.horizontal(|ui| {
            ui.label(t.bit_width);
            let mut width = self.settings.value.width();
            for w in BitWidth::ALL {
                ui.selectable_value(&mut width, w, w.label());
            }
            if width != self.settings.value.width() {
                self.settings.value.set_width(width);
                self.refresh_fields(None);
            }

            ui.add_space(24.0);
            ui.label(t.signedness);
            let mut signedness = self.settings.value.signedness();
            ui.radio_value(&mut signedness, Signedness::Unsigned, t.unsigned);
            ui.radio_value(&mut signedness, Signedness::Signed, t.signed);
            if signedness != self.settings.value.signedness() {
                self.settings.value.set_signedness(signedness);
                self.refresh_fields(None);
            }
        });
    }

    /// 2 rows × 4 byte groups. Every group and every cell has a fixed size, so
    /// all frames line up regardless of label widths.
    fn bit_matrix(&mut self, ui: &mut Ui) {
        let mut toggled = None;
        for row in [1u32, 0] {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = GROUP_GAP;
                for byte in (0..4).rev() {
                    let low = (row * 4 + byte) * 8;
                    if let Some(bit) = self.bit_group(ui, low) {
                        toggled = Some(bit);
                    }
                }
            });
        }
        if let Some(bit) = toggled {
            self.settings.value.toggle_bit(bit);
            self.refresh_fields(None);
        }
    }

    /// One byte (bits `low+7` … `low`). Returns the clicked bit, if any.
    fn bit_group(&self, ui: &mut Ui, low: u32) -> Option<u32> {
        let high = low + 7;
        let mut clicked = None;
        Frame::group(ui.style())
            .inner_margin(Margin::same(GROUP_MARGIN))
            .show(ui, |ui| {
                ui.set_width(GROUP_INNER_WIDTH);
                ui.vertical(|ui| {
                    ui.label(RichText::new(format!("Bit {high} – {low}")).small());
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = CELL_GAP;
                        for bit in (low..=high).rev() {
                            if self.bit_cell(ui, bit) {
                                clicked = Some(bit);
                            }
                            if bit == low + 4 {
                                ui.add_space(NIBBLE_GAP);
                            }
                        }
                    });
                });
            });
        clicked
    }

    /// A single bit: its index on top, below a toggle showing 0/1.
    fn bit_cell(&self, ui: &mut Ui, bit: u32) -> bool {
        let enabled = bit < self.settings.value.width().bits();
        let on = self.settings.value.bit(bit);
        let hint = fill(self.t().bit_hint, &[&bit]);
        ui.vertical(|ui| {
            // Exact sizes for label and button (no padding), otherwise the
            // button would be wider than its cell and the rows would drift apart.
            ui.spacing_mut().button_padding = Vec2::ZERO;
            ui.spacing_mut().item_spacing.y = 2.0;
            let index = RichText::new(bit.to_string())
                .font(FontId::monospace(9.0))
                .weak();
            ui.add_sized(vec2(CELL_WIDTH, 12.0), egui::Label::new(index));
            let text = RichText::new(if on { "1" } else { "0" }).font(FontId::monospace(14.0));
            let response = ui
                .add_enabled_ui(enabled, |ui| {
                    ui.add_sized(vec2(CELL_WIDTH, 22.0), Button::selectable(on, text))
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

    /// Width of the input fields: wide enough for 64 bit binary including the
    /// nibble separators, but never wider than the space next to the labels
    /// and copy buttons (so nothing gets cut off at the right edge).
    fn field_width(&self, ui: &Ui) -> f32 {
        let t = self.t();
        let text_width = |text: String, style: egui::TextStyle| {
            let font = style.resolve(ui.style());
            ui.painter()
                .layout_no_wrap(text, font, egui::Color32::WHITE)
                .size()
                .x
        };
        let needed = text_width("0".repeat(64 + 15), egui::TextStyle::Monospace) + 16.0;
        let label = Radix::ALL
            .iter()
            .map(|r| text_width(t.radix_label(*r), egui::TextStyle::Body))
            .fold(0.0, f32::max);
        let copy = text_width(t.copy.to_string(), egui::TextStyle::Button)
            + 2.0 * ui.spacing().button_padding.x;
        let available = ui.available_width() - label - copy - 2.0 * 8.0 - 4.0;
        needed.min(available).max(120.0)
    }

    fn value_fields(&mut self, ui: &mut Ui) {
        let t = self.t();
        let mut changed_value = None;
        let mut reformat = false;

        let field_size = vec2(self.field_width(ui), 22.0);

        egui::Grid::new("values")
            .num_columns(3)
            .spacing([8.0, 6.0])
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

                    if let Some(error) = self.field_error(radix) {
                        ui.label("");
                        ui.colored_label(ui.visuals().error_fg_color, format!("⚠ {error}"));
                        ui.end_row();
                    }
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

    fn operations(&mut self, ui: &mut Ui) {
        let t = self.t();
        let value = &mut self.settings.value;
        let mut changed = true;
        ui.horizontal(|ui| {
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

    fn info(&self, ui: &mut Ui) {
        let t = self.t();
        let value = self.settings.value;
        let (min, max) = range(value.width(), value.signedness());
        ui.horizontal_wrapped(|ui| {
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
            ui.hyperlink_to("www.raeppel.de", update::INSPIRATION_URL);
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

impl eframe::App for HexBinApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.settings.store(storage);
    }
}

/// Default window size and minimum size (half the design size).
pub fn window_sizes() -> (Vec2, Vec2) {
    (scaling::BASE_SIZE, scaling::BASE_SIZE * 0.5)
}
