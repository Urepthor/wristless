//! Menus as plain data, so the same description drives the right-click menu and the tray menu
//! (and can be sent to the GTK thread on Linux).

use tray_icon::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};

use crate::config::{ClockCfg, Config, Mode};
use crate::face::Library;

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

/// The menu for one clock (right-click on it, or its submenu in the tray).
pub fn clock_items(c: &ClockCfg, lib: &Library) -> Vec<Item> {
    let id = &c.id;
    let faces = lib.faces.iter().map(|f| check(format!("clk:{id}:face:{}", f.id), f.name.clone(), f.id == c.face)).collect();
    let pct = (c.scale * 100.0).round() as u32;
    let sizes = SIZES.iter().map(|(p, n)| check(format!("clk:{id}:size:{p}"), format!("{n} ({p}%)"), *p == pct)).collect();
    vec![
        check(format!("clk:{id}:top"), "Always on top", c.mode == Mode::Floating),
        check(format!("clk:{id}:desk"), "Pin to desktop", c.mode == Mode::Desktop),
        check(format!("clk:{id}:lock"), "Lock position", c.locked),
        check(format!("clk:{id}:through"), "Click-through (undo from the tray icon)", c.click_through),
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
    ]
}

pub fn tray_items(cfg: &Config, lib: &Library) -> Vec<Item> {
    let mut items = vec![Item::Label(format!("Wristless {}", env!("CARGO_PKG_VERSION"))), Item::Sep];
    for (i, c) in cfg.clocks.iter().enumerate() {
        let name = if c.label.is_empty() { format!("Clock {}", i + 1) } else { c.label.clone() };
        items.push(Item::Sub(format!("{name} · {}", lib.get(&c.face).name), clock_items(c, lib)));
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
