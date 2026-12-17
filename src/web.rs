//! Browser glue for the web version (PWA). Only compiled for `wasm32`.
//!
//! The service worker itself and its registration live in `web/sw.js` and
//! `index.html`; the page tells the app about a waiting update through the
//! global `hexabitUpdateReady` and offers `hexabitApplyUpdate()` to switch to it.

use eframe::wasm_bindgen::{JsCast as _, JsValue};

fn window() -> Option<web_sys::Window> {
    web_sys::window()
}

/// Language of the browser, e.g. `de-DE`.
pub fn browser_language() -> Option<String> {
    window()?.navigator().language()
}

/// `true` if the main pointing device is a finger (phones, tablets).
pub fn coarse_pointer() -> bool {
    window()
        .and_then(|w| w.match_media("(pointer: coarse)").ok().flatten())
        .is_some_and(|m| m.matches())
}

fn global(name: &str) -> Option<JsValue> {
    let window = window()?;
    js_sys::Reflect::get(&window, &JsValue::from_str(name)).ok()
}

/// `true` once a new version has been downloaded and waits to be activated.
pub fn update_ready() -> bool {
    global("hexabitUpdateReady").is_some_and(|v| v.is_truthy())
}

/// Activates the waiting version; the page reloads itself afterwards.
pub fn apply_update() {
    if let Some(function) =
        global("hexabitApplyUpdate").and_then(|f| f.dyn_into::<js_sys::Function>().ok())
    {
        let _ = function.call0(&JsValue::NULL);
    }
}

/// Colours the page behind the canvas (the safe areas around notch and home
/// indicator) like the app, also when the theme differs from the system's.
pub fn set_page_background(css_color: &str) {
    if let Some(body) = window().and_then(|w| w.document()).and_then(|d| d.body()) {
        let _ = body.style().set_property("background-color", css_color);
    }
}

/// Removes the loading text once the app runs (or shows why it could not start).
pub fn finish_loading(error: Option<&str>) {
    let Some(element) = window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id("loading"))
    else {
        return;
    };
    match error {
        None => element.remove(),
        Some(message) => element.set_text_content(Some(message)),
    }
}
