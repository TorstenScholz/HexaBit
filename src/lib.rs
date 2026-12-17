//! HexaBit – converts between decimal, hexadecimal, binary and octal.
//!
//! The pure core logic ([`convert`]) is kept separate from the user interface
//! ([`app`]) so both can be tested independently.

pub mod app;
pub mod convert;
pub mod fonts;
pub mod i18n;
pub mod install;
pub mod keypad;
pub mod layout;
pub mod scaling;
pub mod update;
#[cfg(target_arch = "wasm32")]
pub mod web;
pub mod window_aspect;
