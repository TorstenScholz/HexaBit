//! Responsive layout of the web version: wide (tablets, browsers) and narrow
//! (phones), touch operation with the on-screen keypad, rotate hint.
//!
//! The layout follows the available size, see [`crate::layout`]. Everything
//! else (value, fields, menus, dialogs) is shared with the desktop app.

use eframe::egui::{
    self, Align, Button, Frame, Id, Label, Layout, Margin, Rect, Response, RichText, Role, Sense,
    Stroke, StrokeKind, TextEdit, TextStyle, Ui, UiBuilder, Vec2, WidgetInfo, vec2,
};

use super::{CONTENT_MARGIN, FIELD_SPACING, HexaBitApp, KeypadState, WebState};
use crate::convert::{ParseError, Radix};
use crate::i18n::fill;
use crate::keypad::{self, Key};
use crate::layout::{self, Form};
use crate::update;

/// Key height of the portrait and the flat keypad.
const KEY_HEIGHT: f32 = 48.0;
const FLAT_KEY_HEIGHT: f32 = 42.0;
const KEY_GAP: f32 = 8.0;
/// Widest keypad in portrait (tablets): wider keys are only harder to hit.
const MAX_KEYPAD_WIDTH: f32 = 560.0;
/// Frames to bring the target field into view after opening the keypad.
const MAX_SCROLL_FRAMES: u32 = 60;
/// Inner margin and frame of the display-only fields.
const FIELD_PADDING: f32 = 10.0;
const FIELD_STROKE: f32 = 2.0;
/// Size of the copy icon button in the narrow layout.
const COPY_ICON_SIZE: f32 = 40.0;

impl HexaBitApp {
    fn web_state(&mut self) -> &mut WebState {
        self.web.get_or_insert_with(WebState::default)
    }

    /// Draws the web version (also used by the UI tests).
    pub(super) fn show_web(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.prepare_context(&ctx);
        self.poll_browser(&ctx);
        // The first touch switches to touch operation for good.
        if ctx.input(|i| i.has_touch_screen()) {
            self.web_state().touch = true;
        }
        if self.web_state().touch && !self.web_state().touch_style {
            apply_touch_style(&ctx);
            self.web_state().touch_style = true;
        }

        let size = ui.max_rect().size();
        let form = layout::form(size.x, size.y);
        self.web_state().form = form;
        if form == Form::RotateDevice {
            self.rotate_hint(ui);
        } else {
            self.web_panels(ui, form == Form::Narrow, size);
        }

        self.about_dialog(&ctx);
        self.update_dialog(&ctx);
    }

    /// Reads the browser state: waiting update, page colour (wasm only).
    fn poll_browser(&mut self, ctx: &egui::Context) {
        #[cfg(target_arch = "wasm32")]
        {
            let ready = crate::web::update_ready();
            let background = ctx.global_style().visuals.panel_fill;
            let web = self.web_state();
            web.update_ready = ready;
            if web.page_background != Some(background) {
                let [r, g, b, _] = background.to_array();
                crate::web::set_page_background(&format!("rgb({r},{g},{b})"));
                web.page_background = Some(background);
            }
            if !ready {
                // The service worker cannot wake egui up; look again now and then.
                ctx.request_repaint_after(std::time::Duration::from_secs(5));
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = ctx;
    }

    /// Phones in landscape: too little height for the app.
    fn rotate_hint(&mut self, ui: &mut Ui) {
        let t = self.t();
        egui::CentralPanel::default().show(ui, |ui| {
            ui.with_layout(
                Layout::centered_and_justified(egui::Direction::TopDown),
                |ui| {
                    ui.label(RichText::new(format!("⟲\n{}", t.rotate_hint)).heading());
                },
            );
        });
    }

    fn web_panels(&mut self, ui: &mut Ui, narrow: bool, screen: Vec2) {
        let (pressed, released) = ui.ctx().input(|i| {
            let pressed = i
                .pointer
                .any_pressed()
                .then(|| i.pointer.press_origin())
                .flatten();
            (pressed, i.pointer.any_released())
        });
        let keypad_was_open = self.web_state().keypad.is_some();
        let touch = self.web_state().touch;

        egui::Panel::top("menu").show(ui, |ui| self.web_menu_bar(ui, narrow));
        if self.web_state().update_ready {
            self.update_banner(ui);
        }
        if touch {
            self.keypad_panel(ui, narrow, screen);
        }

        let margin = Margin::symmetric(CONTENT_MARGIN as i8, (CONTENT_MARGIN / 2.0) as i8);
        if narrow {
            // Settings and fields stay in place, so the value is always visible.
            let frame = Frame::central_panel(ui.style()).inner_margin(margin);
            egui::Panel::top("values").frame(frame).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| self.bit_width_choice(ui));
                ui.horizontal_wrapped(|ui| self.sign_choice(ui));
                ui.add_space(4.0);
                self.narrow_fields(ui);
            });
        }

        let frame =
            Frame::central_panel(ui.style()).inner_margin(Margin::same(CONTENT_MARGIN as i8));
        egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                let available = ui.available_width();
                let content = if touch && !narrow {
                    available.min(layout::MAX_TOUCH_CONTENT_WIDTH)
                } else {
                    available
                };
                let geometry = if touch {
                    layout::touch_geometry(content)
                } else {
                    layout::mouse_geometry(content)
                };
                self.web_state().bytes_per_row = geometry.bytes_per_row;
                let column = geometry.width().min(available);
                let indent = if narrow {
                    0.0
                } else {
                    (available - column) / 2.0
                };

                ui.horizontal_top(|ui| {
                    if indent > 0.0 {
                        ui.add_space(indent);
                    }
                    ui.vertical(|ui| {
                        ui.set_max_width(column);
                        if !narrow {
                            ui.horizontal_wrapped(|ui| {
                                self.bit_width_choice(ui);
                                ui.add_space(24.0);
                                self.sign_choice(ui);
                            });
                            ui.add_space(8.0);
                        }
                        self.bit_matrix(ui, &geometry, narrow);
                        ui.add_space(8.0);
                        if !narrow {
                            self.wide_fields(ui);
                            ui.add_space(8.0);
                        }
                        self.operations(ui, true);
                        ui.add_space(8.0);
                        self.info(ui, true);
                    });
                });
            });
        });

        // A tap outside the keypad and the fields closes the keypad – once
        // the finger is lifted, so the tap itself still hits what was under
        // it before the layout changes.
        let web = self.web_state();
        if keypad_was_open
            && web.keypad.is_some()
            && let Some(pos) = pressed
            && !web.keypad_rect.contains(pos)
            && !web.field_rects.iter().any(|r| r.contains(pos))
        {
            web.close_on_release = true;
        }
        if released && std::mem::take(&mut self.web_state().close_on_release) {
            self.close_keypad();
        }
    }

    fn web_menu_bar(&mut self, ui: &mut Ui, narrow: bool) {
        let t = self.t();
        egui::MenuBar::new().ui(ui, |ui| {
            if narrow {
                let menu = ui.menu_button(RichText::new("☰").size(18.0), |ui| {
                    self.view_menu(ui);
                    ui.separator();
                    self.help_menu(ui);
                });
                menu.response
                    .widget_info(|| WidgetInfo::labeled(Role::Button, true, t.menu_main));
                ui.label(RichText::new(super::APP_NAME).strong());
            } else {
                if self.has_file_menu() {
                    ui.menu_button(t.menu_file, |ui| self.file_menu(ui));
                }
                ui.menu_button(t.menu_view, |ui| self.view_menu(ui));
                ui.menu_button(t.menu_help, |ui| self.help_menu(ui));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                self.theme_toggle(ui);
                ui.weak(format!("v{}", update::CURRENT_VERSION));
            });
        });
    }

    /// "New version available – update" below the menu bar.
    fn update_banner(&mut self, ui: &mut Ui) {
        let t = self.t();
        egui::Panel::top("update").show(ui, |ui| {
            ui.vertical_centered(|ui| {
                let button = Button::new(RichText::new(t.update_ready).strong())
                    .fill(ui.visuals().selection.bg_fill);
                if ui.add(button).clicked() {
                    #[cfg(target_arch = "wasm32")]
                    crate::web::apply_update();
                }
            });
        });
    }

    // ---- Fields -------------------------------------------------------------------

    /// Phones: label above the field, copy icon next to it.
    fn narrow_fields(&mut self, ui: &mut Ui) {
        let t = self.t();
        // Same width in every row, so the copy buttons line up. With the
        // mouse the button is as high as the (single-line) text field.
        let copy_size = if self.web_state().touch {
            Vec2::splat(COPY_ICON_SIZE)
        } else {
            vec2(COPY_ICON_SIZE, 22.0)
        };
        let width = ui.available_width() - copy_size.x - FIELD_SPACING;
        for radix in Radix::ALL {
            ui.label(RichText::new(t.radix(radix)).small().weak());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = FIELD_SPACING;
                self.field(ui, radix, width, None);
                let copy = Button::new(RichText::new("🗐").size(copy_size.y.min(18.0)));
                let response = ui
                    .add_sized(copy_size, copy)
                    .on_hover_text(fill(t.copy_hint, &[&t.radix(radix)]));
                response.widget_info(|| {
                    WidgetInfo::labeled(Role::Button, true, fill(t.copy_hint, &[&t.radix(radix)]))
                });
                if response.clicked() {
                    self.copy_value(ui, radix);
                }
            });
        }
    }

    /// Tablets and browsers: label left of the field, like on the desktop.
    fn wide_fields(&mut self, ui: &mut Ui) {
        let t = self.t();
        let width = self.field_width(ui);
        egui::Grid::new("values")
            .num_columns(3)
            .spacing([FIELD_SPACING, 6.0])
            .show(ui, |ui| {
                for radix in Radix::ALL {
                    let label = ui.label(t.radix_label(radix));
                    self.field(ui, radix, width, Some(label.id));
                    if ui
                        .button(t.copy)
                        .on_hover_text(fill(t.copy_hint, &[&t.radix(radix)]))
                        .clicked()
                    {
                        self.copy_value(ui, radix);
                    }
                    ui.end_row();
                }
            });
    }

    fn copy_value(&self, ui: &Ui, radix: Radix) {
        let text = format!("{}{}", radix.prefix(), self.settings.value.format(radix));
        ui.ctx().copy_text(text);
    }

    /// One value field: display-only on touch screens (a tap opens the
    /// keypad), a normal text field with mouse and keyboard.
    /// `label`: the visible label naming the field (otherwise the field
    /// carries its name itself, for screen readers and the UI tests).
    fn field(&mut self, ui: &mut Ui, radix: Radix, width: f32, label: Option<Id>) {
        let response = if self.web_state().touch {
            self.display_field(ui, radix, width)
        } else {
            self.text_field(ui, radix, width)
        };
        let name = self.t().radix_label(radix);
        let response = match label {
            Some(id) => response.labelled_by(id),
            None => {
                response.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, &name));
                response
            }
        };
        let error = self.fields[radix.index()].error.is_some();
        if error {
            ui.painter().rect_stroke(
                response.rect,
                ui.visuals().widgets.inactive.corner_radius,
                Stroke::new(1.5, ui.visuals().error_fg_color),
                StrokeKind::Outside,
            );
        }
        // Keep the field visible above the keypad that has just opened.
        let web = self.web_state();
        web.field_rects[radix.index()] = response.rect;
        if let Some(keypad) = &mut web.keypad
            && keypad.radix == radix
            && keypad.scroll_pending
        {
            // Until the keypad is fully open and the field lies inside the
            // visible part (at most a few frames, then give up).
            // The keypad is drawn from the frame after the tap on.
            let opening =
                ui.ctx().animate_bool(keypad_id(), true) < 1.0 || keypad.scroll_frames < 2;
            let visible = ui.clip_rect().contains_rect(response.rect);
            if opening || !visible {
                response.scroll_to_me(None);
            }
            keypad.scroll_frames += 1;
            keypad.scroll_pending =
                (opening || !visible) && keypad.scroll_frames < MAX_SCROLL_FRAMES;
            if keypad.scroll_pending {
                ui.ctx().request_repaint();
            }
        }
    }

    fn display_field(&mut self, ui: &mut Ui, radix: Radix, width: f32) -> Response {
        let target = self.web_state().keypad.is_some_and(|k| k.radix == radix);
        let visuals = ui.visuals().clone();
        // Always the same line width, so the field keeps its size when selected.
        let stroke = if target {
            Stroke::new(FIELD_STROKE, visuals.selection.bg_fill)
        } else {
            Stroke::new(FIELD_STROKE, visuals.extreme_bg_color)
        };
        let text = RichText::new(&self.fields[radix.index()].text).text_style(TextStyle::Monospace);
        let frame = Frame::new()
            .fill(visuals.extreme_bg_color)
            .stroke(stroke)
            .corner_radius(visuals.widgets.inactive.corner_radius)
            .inner_margin(Margin::symmetric(FIELD_PADDING as i8, 8));
        let inner = frame
            .show(ui, |ui| {
                ui.set_width(width - 2.0 * (FIELD_PADDING + FIELD_STROKE));
                // Binary breaks between nibbles, never inside one.
                ui.add(Label::new(text).wrap());
            })
            .response;
        let response = ui.interact(
            inner.rect,
            Id::unique(("display_field", radix.index())),
            Sense::click(),
        );
        response.widget_info(|| WidgetInfo::new(Role::TextInput));
        if response.clicked() {
            self.open_keypad(radix);
        }
        response
    }

    /// Mouse and keyboard: the same rules as on the desktop.
    fn text_field(&mut self, ui: &mut Ui, radix: Radix, width: f32) -> Response {
        let field = &mut self.fields[radix.index()];
        let response = ui.add_sized(
            vec2(width, 22.0),
            TextEdit::singleline(&mut field.text)
                .font(TextStyle::Monospace)
                .id_salt(radix.prefix().to_owned() + "field"),
        );
        if response.changed() {
            match self.settings.value.parse(radix, &field.text) {
                Ok(raw) => {
                    field.error = None;
                    self.settings.value.set_raw(raw);
                    self.refresh_fields(Some(radix));
                }
                Err(ParseError::Empty) => field.error = None,
                Err(e) => field.error = Some(e),
            }
        }
        if response.lost_focus() {
            // On leaving: discard invalid input, normalize the format.
            self.refresh_fields(None);
        }
        response
    }

    // ---- Keypad -------------------------------------------------------------------

    fn open_keypad(&mut self, radix: Radix) {
        if self.web_state().keypad.is_some_and(|k| k.radix != radix) {
            // Switching fields: discard invalid input like leaving a text field.
            self.refresh_fields(None);
        }
        let web = self.web_state();
        web.keypad = Some(KeypadState {
            radix,
            fresh: true,
            scroll_pending: true,
            scroll_frames: 0,
        });
        web.keypad_radix = radix;
    }

    fn close_keypad(&mut self) {
        self.web_state().keypad = None;
        self.refresh_fields(None);
    }

    /// Applies a key to the field being edited, with the rules of typed
    /// input: out-of-range values are shown with a red frame and the error
    /// in the status line, the value itself stays unchanged.
    fn press_key(&mut self, key: Key) {
        let Some(keypad) = &mut self.web_state().keypad else {
            return;
        };
        let (radix, fresh) = (keypad.radix, keypad.fresh);
        keypad.fresh = false;
        let field = &mut self.fields[radix.index()];
        field.text = keypad::press(&field.text, key, fresh, radix);
        match self.settings.value.parse(radix, &field.text) {
            Ok(raw) => {
                field.error = None;
                self.settings.value.set_raw(raw);
                self.refresh_fields(Some(radix));
            }
            Err(ParseError::Empty) => field.error = None,
            Err(e) => field.error = Some(e),
        }
    }

    /// The keypad slides in from the bottom over the whole width; while it
    /// is closed, a short hint says how to open it.
    fn keypad_panel(&mut self, ui: &mut Ui, narrow: bool, screen: Vec2) {
        let t = self.t();
        let mut open = self.web_state().keypad.is_some();
        if !open {
            egui::Panel::bottom("keypad_hint").show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space(4.0);
                    ui.weak(t.keypad_hint);
                    ui.add_space(4.0);
                });
            });
        }
        let flat = layout::flat_keypad(screen.x, screen.y);
        let radix = self.web_state().keypad_radix;
        let signedness = self.settings.value.signedness();
        let mut pressed = None;
        let mut close = false;
        let frame =
            Frame::side_top_panel(ui.style()).inner_margin(Margin::same(CONTENT_MARGIN as i8));
        // Same animation as the panel, used to keep the field in view.
        ui.ctx().animate_bool(keypad_id(), open);
        let panel = egui::Panel::bottom("keypad")
            .resizable(false)
            .frame(frame)
            .show_collapsible(ui, &mut open, |ui| {
                let rows = keypad::rows(flat);
                let columns = f32::from(keypad::columns(rows));
                let max = if narrow {
                    f32::INFINITY
                } else if flat {
                    layout::MAX_TOUCH_CONTENT_WIDTH
                } else {
                    MAX_KEYPAD_WIDTH
                };
                // Centred column of the keypad's width; header and keys align.
                let available = ui.available_rect_before_wrap();
                let width = available.width().min(max);
                let left = available.left() + (available.width() - width) / 2.0;
                let column = Rect::from_x_y_ranges(left..=left + width, available.y_range());
                let key_width = (width - (columns - 1.0) * KEY_GAP) / columns;
                let key_height = if flat { FLAT_KEY_HEIGHT } else { KEY_HEIGHT };

                ui.scope_builder(UiBuilder::new().max_rect(column), |ui| {
                    ui.horizontal(|ui| {
                        ui.weak(fill(t.keypad_input, &[&t.radix(radix)]));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.add(Button::new(t.keypad_close).frame(false)).clicked() {
                                close = true;
                            }
                        });
                    });
                    ui.add_space(4.0);
                    for row in rows {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = KEY_GAP;
                            for &(key, span) in *row {
                                let span = f32::from(span);
                                let size =
                                    vec2(key_width * span + KEY_GAP * (span - 1.0), key_height);
                                let enabled = key.is_enabled(radix, signedness);
                                let text = RichText::new(key.label()).size(22.0);
                                let response = ui.add_enabled_ui(enabled, |ui| {
                                    ui.add_sized(size, Button::new(text))
                                });
                                let name = match key {
                                    Key::Digit(_) => fill(t.keypad_key, &[&key.label()]),
                                    Key::Sign => t.keypad_sign.to_string(),
                                    Key::Backspace => t.keypad_backspace.to_string(),
                                };
                                response.inner.widget_info(|| {
                                    WidgetInfo::labeled(Role::Button, enabled, &name)
                                });
                                if response.inner.clicked() {
                                    pressed = Some(key);
                                }
                            }
                        });
                        ui.add_space(KEY_GAP - ui.spacing().item_spacing.y);
                    }
                });
            });
        self.web_state().keypad_rect = panel.map_or(Rect::NOTHING, |p| p.response.rect);
        if let Some(key) = pressed {
            self.press_key(key);
        }
        if close {
            self.close_keypad();
        }
    }
}

fn keypad_id() -> Id {
    Id::unique("keypad_slide")
}

/// Bigger text and touch targets for fingers.
fn apply_touch_style(ctx: &egui::Context) {
    ctx.all_styles_mut(|style| {
        use egui::FontFamily::{Monospace, Proportional};
        for (text_style, size, family) in [
            (TextStyle::Small, 13.0, Proportional),
            (TextStyle::Body, 17.0, Proportional),
            (TextStyle::Button, 17.0, Proportional),
            (TextStyle::Monospace, 18.0, Monospace),
            (TextStyle::Heading, 22.0, Proportional),
        ] {
            style
                .text_styles
                .insert(text_style, egui::FontId::new(size, family));
        }
        style.spacing.interact_size = vec2(40.0, 36.0);
        style.spacing.button_padding = vec2(12.0, 6.0);
        style.spacing.item_spacing = vec2(8.0, 8.0);
        style.spacing.icon_width = 20.0;
    });
}
