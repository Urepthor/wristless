//! Menus as plain data, so the same description drives the right-click menu and the tray menu
//! (and can be sent to the GTK thread on Linux).

use tray_icon::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};

use std::collections::BTreeMap;

use crate::config::{ClockCfg, Config, Hover, Mode};
use crate::face::Library;
use crate::timer::{self, Kind, Phase, Run};
use crate::update::{self, Status};

#[derive(Debug, Clone)]
pub enum Item {
    Action(String, String),
    Check(String, String, bool),
    Sub(String, Vec<Item>),
    Label(String),
    Sep,
}

fn act(id: impl Into<String>, label: impl Into<String>) -> Item {
    Item::Action(id.into(), label.into())
}

fn check(id: impl Into<String>, label: impl Into<String>, on: bool) -> Item {
    Item::Check(id.into(), label.into(), on)
}

pub const SIZES: &[(u32, &str)] = &[(50, "Tiny"), (75, "Small"), (100, "Normal"), (125, "Large"), (150, "Larger"), (200, "Huge")];

/// Update news, shown at the top of the menus (never as a popup). Empty when there's nothing to say.
pub fn update_items(status: &Status) -> Vec<Item> {
    let manual = update::kind() == update::Kind::Manual;
    match status {
        Status::Available(r) => vec![
            act(
                "app:update",
                if manual { format!("⬆ Download Wristless {}…", r.version) } else { format!("⬆ Update to Wristless {}", r.version) },
            ),
            act("app:whatsnew", format!("What's new in {}…", r.version)),
            Item::Sep,
        ],
        Status::Installing(r) => vec![Item::Label(format!("Updating to {}… Wristless will restart", r.version)), Item::Sep],
        Status::Failed(r, err) => {
            let short: String = err.chars().take(70).collect();
            vec![act("app:update", format!("⬆ Update to {} didn't work, try again", r.version)), Item::Label(short), Item::Sep]
        }
        Status::Unknown | Status::UpToDate => vec![],
    }
}

/// The timer submenu for a clock, titled with what's running: "Tea 2:41" in the right-click menu,
/// which is built when it opens; just "Tea" in the tray menu, which would show a stale time.
fn timer_items(id: &str, cfg: &Config, run: Option<&Run>, live: bool) -> Item {
    let a = |what: &str, label: &str| act(format!("clk:{id}:timer:{what}"), label);
    let mut items = Vec::new();
    let title = match run {
        None => "Timer & stopwatch".to_string(),
        Some(r) => {
            let note = match r.phase() {
                Phase::Running => "",
                Phase::Paused => " (paused)",
                Phase::Done => " (time's up)",
            };
            let time = if live { format!(" {}", timer::clock_text(r.secs(timer::now()))) } else { String::new() };
            format!("{}{time}{note}", r.label)
        }
    };
    if let Some(r) = run {
        match r.phase() {
            Phase::Done => items.extend([a("dismiss", "Dismiss"), a("restart", "Start it again")]),
            phase => {
                items.push(if phase == Phase::Running { a("pause", "Pause") } else { a("resume", "Resume") });
                if r.kind == Kind::Timer {
                    items.extend([a("add:1m", "Add 1 minute"), a("add:5m", "Add 5 minutes")]);
                }
                items.push(a("restart", "Start over"));
                items.push(a("reset", if r.kind == Kind::Timer { "Cancel the timer" } else { "Stop the stopwatch" }));
            }
        }
        items.push(Item::Sep);
    }
    items.push(a("stopwatch", "Start a stopwatch"));
    for (i, p) in cfg.timers.iter().enumerate() {
        items.push(act(format!("clk:{id}:timer:start:{i}"), format!("Start {}", p.title())));
    }
    items.extend([Item::Sep, a("edit", "Edit timers, sounds and display…")]);
    Item::Sub(title, items)
}

/// The menu for one clock: right-click on it (with `update` news on top), or its submenu in the tray.
pub fn clock_items(c: &ClockCfg, cfg: &Config, lib: &Library, update: Option<&Status>, run: Option<&Run>) -> Vec<Item> {
    let shortcut = cfg.shortcut.as_str();
    let id = &c.id;
    let faces = lib.faces.iter().map(|f| check(format!("clk:{id}:face:{}", f.id), f.name.clone(), f.id == c.face)).collect();
    let pct = (c.scale * 100.0).round() as u32;
    let sizes = SIZES.iter().map(|(p, n)| check(format!("clk:{id}:size:{p}"), format!("{n} ({p}%)"), *p == pct)).collect();
    let mut items = update.map(update_items).unwrap_or_default();
    items.extend([
        timer_items(id, cfg, run, update.is_some()),
        Item::Sep,
        check(format!("clk:{id}:top"), "Always on top", c.mode == Mode::Floating),
        check(format!("clk:{id}:desk"), "Pin to desktop", c.mode == Mode::Desktop),
        check(format!("clk:{id}:lock"), "Lock position", c.locked),
        check(format!("clk:{id}:through"), "Click-through (undo from the tray icon)", c.click_through),
        Item::Sub(
            "When the mouse is over it".into(),
            vec![
                check(format!("clk:{id}:hover:none"), "Nothing", c.hover == Hover::None),
                check(format!("clk:{id}:hover:fade-out"), "Fade out", c.hover == Hover::FadeOut),
                check(format!("clk:{id}:hover:fade-in"), "Fade in (faded until the mouse is over it)", c.hover == Hover::FadeIn),
                Item::Sep,
                check(
                    format!("clk:{id}:fadethrough"),
                    format!("Clicks go through while faded (hold {} to grab it)", cfg.grab_key.label()),
                    c.faded_click_through,
                ),
            ],
        ),
        check(
            format!("clk:{id}:onlykey"),
            match shortcut.trim() {
                "" => "Only show with the shortcut (set one in Settings first)".to_string(),
                keys => format!("Only show with the shortcut ({keys})"),
            },
            c.only_with_shortcut,
        ),
        Item::Sep,
        Item::Sub("Watch face".into(), faces),
        Item::Sub("Size".into(), sizes),
        check(format!("clk:{id}:secs"), "Show seconds", c.seconds),
        check(format!("clk:{id}:h12"), "12-hour clock", c.hour_format == crate::config::HourFormat::H12),
        Item::Sep,
        act(format!("clk:{id}:center"), "Bring back to center"),
        act(format!("clk:{id}:settings"), "Settings…"),
        act("app:faces", "Open faces folder…"),
        act(format!("clk:{id}:dup"), "Add another clock"),
        act(format!("clk:{id}:remove"), "Remove this clock"),
        Item::Sep,
        act("app:quit", "Quit Wristless"),
    ]);
    items
}

pub fn tray_items(cfg: &Config, lib: &Library, update: &Status, timers: &BTreeMap<String, Run>) -> Vec<Item> {
    let mut items = vec![Item::Label(format!("Wristless {}", env!("CARGO_PKG_VERSION"))), Item::Sep];
    items.extend(update_items(update));
    for (i, c) in cfg.clocks.iter().enumerate() {
        let name = if c.label.is_empty() { format!("Clock {}", i + 1) } else { c.label.clone() };
        items.push(Item::Sub(format!("{name} · {}", lib.get(&c.face).name), clock_items(c, cfg, lib, None, timers.get(&c.id))));
    }
    if !cfg.clocks.is_empty() {
        items.push(act("app:center", "Bring all clocks back to center"));
    }
    if cfg.clocks.iter().any(|c| c.click_through || c.locked) {
        items.push(act("app:unlock", "Unlock all clocks"));
    }
    items.extend([
        act("app:new", "Add a clock"),
        act("app:settings", "Settings…"),
        act("app:faces", "Open faces folder…"),
        check("app:autostart", "Start with system", cfg.start_with_system),
        check("app:burnin", "Burn-in protection (OLED screens)", cfg.burn_in_protection),
        act("app:github", "Help & updates (GitHub)"),
        Item::Sep,
        act("app:quit", "Quit Wristless"),
    ]);
    items
}

pub fn build(items: &[Item]) -> Menu {
    let menu = Menu::new();
    for item in items {
        match make(item) {
            Made::Item(i) => drop(menu.append(i.as_ref())),
            Made::Sub(s) => drop(menu.append(&s)),
        }
    }
    menu
}

enum Made {
    Item(Box<dyn tray_icon::menu::IsMenuItem>),
    Sub(Submenu),
}

fn make(item: &Item) -> Made {
    match item {
        Item::Action(id, label) => Made::Item(Box::new(MenuItem::with_id(id.as_str(), label, true, None))),
        Item::Check(id, label, on) => Made::Item(Box::new(CheckMenuItem::with_id(id.as_str(), label, true, *on, None))),
        Item::Label(label) => Made::Item(Box::new(MenuItem::new(label, false, None))),
        Item::Sep => Made::Item(Box::new(PredefinedMenuItem::separator())),
        Item::Sub(label, children) => {
            let sub = Submenu::new(label, true);
            for child in children {
                match make(child) {
                    Made::Item(i) => drop(sub.append(i.as_ref())),
                    Made::Sub(s) => drop(sub.append(&s)),
                }
            }
            Made::Sub(sub)
        }
    }
}
