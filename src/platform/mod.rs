//! The only platform-specific code: how pixels reach the screen, plus a few optional extras.
//! Each module exposes the same small API:
//! `create_window`, `Surface::{present, after_window_change, redraw, resized}`, `set_level`, `set_click_through`, `set_hidden`,
//! `maintain`, `cursor_over`, `key_held`, `fullscreen_monitor`, `work_areas`, `sync_theme`, `register_app`, `show_context_menu`, `attach_console`.

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

#[cfg(not(windows))]
mod gl;
#[cfg(not(windows))]
pub use gl::*;
