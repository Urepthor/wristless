//! The only platform-specific code: how pixels reach the screen, plus a few optional extras.
//! Each module exposes the same small API:
//! `create_window`, `Surface::{present, after_window_change, redraw, resized}`, `set_pinned`,
//! `fullscreen_app_running`, `show_context_menu`, `attach_console`.

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

#[cfg(not(windows))]
mod gl;
#[cfg(not(windows))]
pub use gl::*;
