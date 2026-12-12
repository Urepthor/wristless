//! The "show over everything" keyboard shortcut: it brings every clock to the front, above all
//! windows and fullscreen (exclusive or borderless) games, without taking focus from them.

use std::str::FromStr;
use std::time::{Duration, Instant};

use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyManager, HotKeyState};

use crate::config::ShortcutMode;

/// Holding the keys at least this long counts as press-and-hold rather than a tap.
const HOLD: Duration = Duration::from_millis(350);

pub fn parse(text: &str) -> Result<HotKey, String> {
    HotKey::from_str(text.trim()).map_err(|e| format!("\"{text}\" isn't a shortcut Wristless understands ({e})"))
}

/// Can `text` be used, or does another program already own it? (Used by Settings before saving.)
pub fn check_available(text: &str) -> Result<(), String> {
    let hotkey = parse(text)?;
    let manager = GlobalHotKeyManager::new().map_err(|e| format!("keyboard shortcuts aren't available here ({e})"))?;
    match manager.register(hotkey) {
        Ok(()) => {
            let _ = manager.unregister(hotkey);
            Ok(())
        }
        Err(global_hotkey::Error::AlreadyRegistered(_)) => Err(format!("Another program already uses {text}. Pick a different one.")),
        Err(e) => Err(format!("{text} can't be used: {e}")),
    }
}

/// Whether the shortcut is currently showing the clocks, driven by key presses and releases.
#[derive(Default)]
pub struct Peek {
    pub active: bool,
    pressed_at: Option<Instant>,
}

impl Peek {
    /// Returns true when `active` changed.
    pub fn on(&mut self, state: HotKeyState, mode: ShortcutMode, now: Instant) -> bool {
        let before = self.active;
        match (state, mode) {
            (HotKeyState::Pressed, ShortcutMode::Toggle) => self.active = !self.active,
            (HotKeyState::Pressed, ShortcutMode::Hold) => self.active = true,
            (HotKeyState::Pressed, ShortcutMode::TapOrHold) => {
                self.active = !self.active;
                self.pressed_at = self.active.then_some(now);
            }
            (HotKeyState::Released, ShortcutMode::Hold) => self.active = false,
            (HotKeyState::Released, ShortcutMode::TapOrHold) => {
                // A long press was a hold: hide again. A quick tap leaves the clocks showing.
                if self.pressed_at.take().is_some_and(|t| now.duration_since(t) >= HOLD) {
                    self.active = false;
                }
            }
            (HotKeyState::Released, ShortcutMode::Toggle) => {}
        }
        self.active != before
    }
}

/// The registered system-wide shortcuts: "show over everything", and the timer shortcuts.
pub struct Shortcut {
    manager: Option<GlobalHotKeyManager>,
    registered: Option<HotKey>,
    text: String,
    /// Timer shortcuts: (hotkey, its position in the settings list).
    timer_keys: Vec<(HotKey, usize)>,
    timer_texts: Vec<String>,
}

impl Shortcut {
    pub fn new() -> Self {
        let manager = GlobalHotKeyManager::new().map_err(|e| eprintln!("keyboard shortcuts are unavailable: {e}")).ok();
        Shortcut { manager, registered: None, text: String::new(), timer_keys: Vec::new(), timer_texts: Vec::new() }
    }

    /// Register `text` (empty for none) in place of the previous shortcut.
    pub fn set(&mut self, text: &str) {
        if text == self.text {
            return;
        }
        self.text = text.to_string();
        let Some(manager) = &self.manager else { return };
        if let Some(old) = self.registered.take() {
            let _ = manager.unregister(old);
        }
        if text.trim().is_empty() {
            return;
        }
        match parse(text).and_then(|hk| manager.register(hk).map(|()| hk).map_err(|e| e.to_string())) {
            Ok(hk) => self.registered = Some(hk),
            Err(e) => eprintln!("shortcut {text}: {e}"),
        }
    }

    pub fn is(&self, id: u32) -> bool {
        self.registered.is_some_and(|hk| hk.id() == id)
    }

    /// Register the timer shortcuts (`keys` per entry, empty for none). Keys already taken, by the
    /// other shortcut, an earlier entry or another program, are skipped.
    pub fn set_timer_keys(&mut self, keys: &[String]) {
        if keys == self.timer_texts.as_slice() {
            return;
        }
        self.timer_texts = keys.to_vec();
        let Some(manager) = &self.manager else { return };
        for (hk, _) in self.timer_keys.drain(..) {
            let _ = manager.unregister(hk);
        }
        for (i, text) in keys.iter().enumerate() {
            let Ok(hk) = parse(text) else { continue };
            let taken = self.registered.is_some_and(|r| r.id() == hk.id()) || self.timer_keys.iter().any(|(k, _)| k.id() == hk.id());
            if text.trim().is_empty() || taken {
                continue;
            }
            match manager.register(hk) {
                Ok(()) => self.timer_keys.push((hk, i)),
                Err(e) => eprintln!("timer shortcut {text}: {e}"),
            }
        }
    }

    /// Which timer shortcut (its position in the settings list) a key press belongs to.
    pub fn timer_key(&self, id: u32) -> Option<usize> {
        self.timer_keys.iter().find(|(hk, _)| hk.id() == id).map(|(_, i)| *i)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use HotKeyState::{Pressed, Released};

    #[test]
    fn modes() {
        let t0 = Instant::now();
        let quick = t0 + Duration::from_millis(100);
        let long = t0 + Duration::from_millis(800);

        let mut p = Peek::default();
        // Tap or hold: a tap switches on, the next press switches off; a hold shows only while held.
        assert!(p.on(Pressed, ShortcutMode::TapOrHold, t0) && p.active);
        assert!(!p.on(Released, ShortcutMode::TapOrHold, quick) && p.active);
        assert!(p.on(Pressed, ShortcutMode::TapOrHold, t0) && !p.active);
        assert!(!p.on(Released, ShortcutMode::TapOrHold, quick) && !p.active);
        p.on(Pressed, ShortcutMode::TapOrHold, t0);
        assert!(p.on(Released, ShortcutMode::TapOrHold, long) && !p.active);

        let mut p = Peek::default();
        p.on(Pressed, ShortcutMode::Toggle, t0);
        p.on(Released, ShortcutMode::Toggle, long);
        assert!(p.active);
        p.on(Pressed, ShortcutMode::Toggle, t0);
        assert!(!p.active);

        let mut p = Peek::default();
        p.on(Pressed, ShortcutMode::Hold, t0);
        assert!(p.active);
        p.on(Released, ShortcutMode::Hold, quick);
        assert!(!p.active);
    }

    #[test]
    fn parses_settings_text() {
        assert!(parse("Ctrl+Alt+W").is_ok());
        assert!(parse("F9").is_ok());
        assert!(parse("Ctrl+Shift+Backquote").is_ok());
        assert!(parse("Ctrl+Nope").is_err());
    }
}
