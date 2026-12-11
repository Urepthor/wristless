//! Settings (`settings.toml`, user-editable) and window positions (`state.toml`, written by the widget).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Always on top of other windows.
    #[default]
    Floating,
    /// Pinned to the desktop, behind other windows.
    Desktop,
}

/// What a clock does when the mouse is over it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum Hover {
    #[default]
    None,
    /// Fades out while the mouse is over it, to show what's behind it.
    FadeOut,
    /// Stays faded until the mouse is over it.
    FadeIn,
}

/// The key that makes a faded, click-through clock solid again so it can be dragged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum GrabKey {
    #[default]
    Ctrl,
    Shift,
    /// Option on a Mac.
    Alt,
}

impl GrabKey {
    pub fn label(self) -> &'static str {
        match self {
            GrabKey::Ctrl => "Ctrl",
            GrabKey::Shift => "Shift",
            GrabKey::Alt if cfg!(target_os = "macos") => "Option",
            GrabKey::Alt => "Alt",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Show {
    #[default]
    Both,
    Time,
    Date,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum HourFormat {
    #[default]
    #[serde(rename = "24h")]
    H24,
    #[serde(rename = "12h")]
    H12,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClockCfg {
    pub id: String,
    pub face: String,
    pub mode: Mode,
    pub show: Show,
    pub hour_format: HourFormat,
    pub seconds: bool,
    /// `short`, `long`, `dmy`, `mdy`, `iso`, or a strftime pattern such as `%A %e %B`.
    pub date_format: String,
    /// Empty for the system time zone, otherwise an IANA name such as `Asia/Tokyo`.
    pub timezone: String,
    pub label: String,
    pub scale: f32,
    pub background_opacity: f32,
    pub locked: bool,
    pub click_through: bool,
    pub hover: Hover,
    /// How opaque the clock is while faded (0-1).
    pub faded_opacity: f32,
    /// While faded, clicks go to whatever is underneath (hold `grab_key` to grab the clock).
    pub faded_click_through: bool,
    /// Fade smoothly instead of switching at once.
    pub fade_animation: bool,
    /// Keep this clock hidden until the "show over everything" shortcut is pressed.
    pub only_with_shortcut: bool,
    /// Overrides for the face's `[vars]`, e.g. `accent = "#ff6a3d"`.
    pub vars: BTreeMap<String, String>,
}

impl Default for ClockCfg {
    fn default() -> Self {
        ClockCfg {
            id: "c1".into(),
            face: "pill".into(),
            mode: Mode::Floating,
            show: Show::Both,
            hour_format: default_hour_format(),
            seconds: false,
            date_format: "short".into(),
            timezone: String::new(),
            label: String::new(),
            scale: 1.0,
            background_opacity: 0.8,
            locked: false,
            click_through: false,
            hover: Hover::None,
            faded_opacity: 0.2,
            faded_click_through: false,
            fade_animation: true,
            only_with_shortcut: false,
            vars: BTreeMap::new(),
        }
    }
}

/// Guess 12h vs 24h from the system locale environment (best effort; users can change it).
fn default_hour_format() -> HourFormat {
    let lang = std::env::var("LANG").or_else(|_| std::env::var("LC_TIME")).unwrap_or_default();
    if ["en_US", "en_CA", "en_AU", "en_PH", "en_IN"].iter().any(|l| lang.starts_with(l)) { HourFormat::H12 } else { HourFormat::H24 }
}

/// What the "show over everything" shortcut does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ShortcutMode {
    /// A quick press switches it on or off; holding the keys shows the clocks until you let go.
    #[default]
    TapOrHold,
    /// Every press switches it on or off.
    Toggle,
    /// Clocks show only while the keys are held down.
    Hold,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub start_with_system: bool,
    pub hide_when_fullscreen: bool,
    /// Burn-in protection for OLED and plasma screens: every clock drifts a pixel each minute.
    pub burn_in_protection: bool,
    /// Ask GitHub about once a day whether a newer version exists (shown only in the menus).
    pub check_for_updates: bool,
    /// Keyboard shortcut that shows every clock on top of everything, even fullscreen games,
    /// e.g. `Ctrl+Alt+W` or `F9`. Empty turns it off.
    pub shortcut: String,
    pub shortcut_mode: ShortcutMode,
    /// Hold this key to grab a faded clock that lets clicks through.
    pub grab_key: GrabKey,
    #[serde(rename = "clock")]
    pub clocks: Vec<ClockCfg>,
}

pub const DEFAULT_SHORTCUT: &str = "Ctrl+Alt+W";

impl Default for Config {
    fn default() -> Self {
        Config {
            start_with_system: true,
            hide_when_fullscreen: true,
            burn_in_protection: false,
            check_for_updates: true,
            shortcut: DEFAULT_SHORTCUT.into(),
            shortcut_mode: ShortcutMode::TapOrHold,
            grab_key: GrabKey::Ctrl,
            clocks: vec![ClockCfg::default()],
        }
    }
}

impl Config {
    pub fn clock(&self, id: &str) -> Option<&ClockCfg> {
        self.clocks.iter().find(|c| c.id == id)
    }

    pub fn clock_mut(&mut self, id: &str) -> Option<&mut ClockCfg> {
        self.clocks.iter_mut().find(|c| c.id == id)
    }

    /// Add a new clock (a copy of `template` if given) and return its id.
    pub fn add_clock(&mut self, template: Option<&ClockCfg>) -> String {
        let n = (1..).find(|n| self.clock(&format!("c{n}")).is_none()).unwrap();
        let mut c = template.cloned().unwrap_or_default();
        c.id = format!("c{n}");
        c.click_through = false;
        c.locked = false;
        let id = c.id.clone();
        self.clocks.push(c);
        id
    }

    pub fn load(path: &Path) -> Result<Config, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => {
                let mut cfg: Config = toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
                // Make sure every clock has a unique id.
                let mut seen = std::collections::HashSet::new();
                for i in 0..cfg.clocks.len() {
                    if cfg.clocks[i].id.is_empty() || !seen.insert(cfg.clocks[i].id.clone()) {
                        let n = (1..).find(|n| !seen.contains(&format!("c{n}"))).unwrap();
                        cfg.clocks[i].id = format!("c{n}");
                        seen.insert(cfg.clocks[i].id.clone());
                    }
                }
                Ok(cfg)
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let body = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        let text = format!(
            "# Wristless settings. Change them in the Settings window, or edit this file by hand.\n\
             # Reference: https://github.com/Urepthor/wristless#settings-file\n\n{body}"
        );
        write_atomic(path, &text)
    }
}

/// Window positions, kept apart from settings so dragging a clock never races with the Settings window.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub positions: BTreeMap<String, [i32; 2]>,
    /// The most recently removed clock, reused when a clock is added again.
    pub last_removed: Option<ClockCfg>,
}

impl State {
    pub fn load(path: &Path) -> State {
        std::fs::read_to_string(path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        write_atomic(path, &toml::to_string(self).map_err(std::io::Error::other)?)
    }
}

fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)
}

pub struct Paths {
    pub dir: PathBuf,
    pub settings: PathBuf,
    pub state: PathBuf,
    pub faces: PathBuf,
    /// Dropped by Settings or `--bring-back`; the running clock moves every clock to the center and deletes it.
    pub bring_back: PathBuf,
    /// Dropped by Settings ("Update now"); the running clock checks for and installs the update.
    pub update_request: PathBuf,
}

impl Paths {
    pub fn get() -> Paths {
        let name = if cfg!(any(windows, target_os = "macos")) { "Wristless" } else { "wristless" };
        // WRISTLESS_CONFIG_DIR lets you keep settings elsewhere (portable installs, testing).
        let dir = std::env::var_os("WRISTLESS_CONFIG_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join(name));
        Paths {
            settings: dir.join("settings.toml"),
            state: dir.join("state.toml"),
            faces: dir.join("faces"),
            bring_back: dir.join("bring-back.request"),
            update_request: dir.join("update.request"),
            dir,
        }
    }
}

pub fn mtime(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_defaults() {
        let cfg = Config::default();
        let text = toml::to_string_pretty(&cfg).unwrap();
        assert!(text.contains("[[clock]]"));
        assert_eq!(toml::from_str::<Config>(&text).unwrap(), cfg);
        // A minimal hand-written file fills in defaults.
        let c: Config = toml::from_str("[[clock]]\nface = \"classic\"\nmode = \"desktop\"\n").unwrap();
        assert_eq!(c.clocks[0].face, "classic");
        assert_eq!(c.clocks[0].mode, Mode::Desktop);
        assert!(c.start_with_system);
    }
}
