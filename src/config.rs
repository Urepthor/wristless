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

/// How a clock shows a running timer or stopwatch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum TimerDisplay {
    /// Drawn by the watch face itself; faces without a timer design get the badge.
    #[default]
    Face,
    /// A small badge under the clock.
    Badge,
    /// A small badge above the clock.
    BadgeAbove,
    /// Not shown (it still rings when it runs out).
    Off,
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
    /// How a running timer or stopwatch is shown on this clock.
    pub timer_display: TimerDisplay,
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
            timer_display: TimerDisplay::Face,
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

/// A ready-made timer, started from the clock's menu, Settings or `wristless --timer start NAME`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Preset {
    pub name: String,
    /// "25m", "1h30m", "90s", "4:30"…
    pub duration: String,
    /// Alarm sound for this timer; empty uses the one under [alarm].
    pub sound: String,
    /// Start again by itself when it runs out (it still rings).
    pub repeat: bool,
}

impl Preset {
    fn new(name: &str, duration: &str) -> Preset {
        Preset { name: name.into(), duration: duration.into(), ..Preset::default() }
    }

    /// "Tea (3 min)"
    pub fn title(&self) -> String {
        match crate::timer::parse_duration(&self.duration) {
            Some(s) if self.name.trim().is_empty() => crate::timer::format_duration(s),
            Some(s) => format!("{} ({})", self.name.trim(), crate::timer::format_duration(s)),
            None => format!("{} (duration?)", self.name.trim()),
        }
    }
}

/// A keyboard shortcut for timers and stopwatches. It works anywhere, even in fullscreen games,
/// without taking focus.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct TimerKey {
    /// e.g. "Ctrl+Alt+T"; empty = not set yet.
    pub keys: String,
    /// toggle (pause/resume, or start a stopwatch), stopwatch, start, add, restart, reset or dismiss.
    pub action: String,
    /// For start: one of your timers or a duration ("Tea", "25m"). For add: how much ("1m").
    pub what: String,
    /// Which clock; empty = the clock with a timer (or the first clock).
    pub clock: String,
}

impl TimerKey {
    fn new(action: &str, what: &str) -> TimerKey {
        TimerKey { action: action.into(), what: what.into(), ..TimerKey::default() }
    }
}

/// What the timer shortcuts can do, for Settings: (action, label).
pub const TIMER_KEY_ACTIONS: &[(&str, &str)] = &[
    ("toggle", "Pause / resume"),
    ("stopwatch", "Start a stopwatch"),
    ("start", "Start a timer"),
    ("add", "Add time"),
    ("restart", "Start over"),
    ("reset", "Stop"),
    ("dismiss", "Dismiss a ringing timer"),
];

/// Shortcuts ready to be given keys (none are set by default: they could clash with other programs).
pub fn default_timer_keys() -> Vec<TimerKey> {
    vec![TimerKey::new("toggle", ""), TimerKey::new("start", "Focus"), TimerKey::new("add", "1m"), TimerKey::new("reset", "")]
}

/// What happens when a timer runs out.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alarm {
    /// A built-in sound (chime, bell, digital, marimba, soft), a file in the sounds folder, a full
    /// path to an audio file, or "none".
    pub sound: String,
    /// 0-100.
    pub volume: u32,
    /// How many times the sound plays; 0 keeps playing until the timer is dismissed.
    pub plays: u32,
    /// Seconds from one play to the next.
    pub every: u32,
    /// Seconds the clock keeps flashing before the timer clears itself; 0 waits for a click.
    pub flash_for: u32,
    /// Show clocks that only appear with the shortcut while their timer rings (never over games).
    pub show_hidden_clocks: bool,
}

impl Default for Alarm {
    fn default() -> Self {
        Alarm { sound: crate::sound::DEFAULT.into(), volume: 80, plays: 3, every: 4, flash_for: 600, show_hidden_clocks: true }
    }
}

pub fn default_presets() -> Vec<Preset> {
    vec![
        Preset::new("Tea", "3m"),
        Preset::new("Break", "5m"),
        Preset::new("Pasta", "10m"),
        Preset::new("Focus", "25m"),
        Preset::new("Hour", "1h"),
    ]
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
    /// A command run whenever a timer or stopwatch starts, pauses, resumes, rings or stops, with
    /// the details in WRISTLESS_* environment variables. Empty runs nothing.
    pub timer_command: String,
    pub alarm: Alarm,
    #[serde(rename = "timer")]
    pub timers: Vec<Preset>,
    #[serde(rename = "timer_key")]
    pub timer_keys: Vec<TimerKey>,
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
            timer_command: String::new(),
            alarm: Alarm::default(),
            timers: default_presets(),
            timer_keys: default_timer_keys(),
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
    /// Running, paused or ringing timers and stopwatches, per clock.
    pub timers: BTreeMap<String, crate::timer::Run>,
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
    /// Your own alarm sounds.
    pub sounds: PathBuf,
    /// Timer requests from `wristless --timer …` and Settings, one JSON object per line.
    pub timer_request: PathBuf,
    /// Every running timer, rewritten whenever one changes, for other programs to read.
    pub timers_json: PathBuf,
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
            sounds: dir.join("sounds"),
            timer_request: dir.join("timer.request"),
            timers_json: dir.join("timers.json"),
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
