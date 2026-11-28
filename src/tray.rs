//! The tray / menu-bar icon. Same code on every platform (Linux uses the GTK-free KSNI backend).

use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use crate::menu::{Item, build};

pub struct Tray(Option<TrayIcon>);

impl Tray {
    pub fn new() -> Tray {
        Tray(None)
    }

    /// Create the icon (must happen after the event loop has started) or replace its menu.
    pub fn set_menu(&mut self, items: Vec<Item>) {
        let menu = Box::new(build(&items));
        match &self.0 {
            Some(tray) => tray.set_menu(Some(menu)),
            None => {
                let mut b = TrayIconBuilder::new().with_tooltip("Wristless").with_menu(menu);
                let (rgba, w, h) = crate::render::icon_rgba(32);
                if let Ok(icon) = Icon::from_rgba(rgba, w, h) {
                    b = b.with_icon(icon);
                }
                self.0 = b.build().ok();
            }
        }
    }
}
