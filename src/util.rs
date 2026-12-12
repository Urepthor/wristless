//! Small helpers: opening folders/links, launching Settings, start-with-system.

use std::process::Command;

/// Open a folder or URL with the system's default handler.
pub fn open_path(target: &str) {
    let result = if cfg!(windows) {
        Command::new("explorer").arg(target).spawn()
    } else if cfg!(target_os = "macos") {
        Command::new("open").arg(target).spawn()
    } else {
        Command::new("xdg-open").arg(target).spawn()
    };
    if let Err(e) = result {
        eprintln!("could not open {target}: {e}");
    }
}

/// Open the Settings window (a separate process, so the clock itself stays tiny).
pub fn open_settings(clock_id: Option<&str>) {
    open_settings_at(clock_id, "");
}

/// Open Settings on a tab ("timers", "appearance"…).
pub fn open_settings_at(clock_id: Option<&str>, tab: &str) {
    let Ok(exe) = std::env::current_exe() else { return };
    let mut cmd = Command::new(exe);
    cmd.arg("--settings");
    if let Some(id) = clock_id {
        cmd.arg(id);
        if !tab.is_empty() {
            cmd.arg(tab);
        }
    }
    let _ = cmd.spawn();
}

pub fn apply_autostart(enabled: bool) {
    let Ok(exe) = std::env::current_exe() else { return };
    // Inside a macOS .app bundle, register the bundle rather than the inner binary.
    let path = exe.to_string_lossy().to_string();
    let path = match path.find(".app/Contents/MacOS/") {
        Some(i) if cfg!(target_os = "macos") => path[..i + 4].to_string(),
        _ => path,
    };
    // AppImages run from a temporary mount; the stable path is in $APPIMAGE.
    let path = std::env::var("APPIMAGE").unwrap_or(path);
    let mut builder = auto_launch::AutoLaunchBuilder::new();
    // Only for this user, also when run as administrator (the default would then start it for every user).
    builder.set_app_name("Wristless").set_app_path(&path).set_windows_enable_mode(auto_launch::WindowsEnableMode::CurrentUser);
    let Ok(al) = builder.build() else { return };
    if enabled {
        let _ = al.enable(); // re-register every start, in case the app was moved
    } else if al.is_enabled().unwrap_or(false) {
        let _ = al.disable();
    }
}

/// The running clock's single-instance lock (see main.rs).
pub static CLOCK_LOCK: std::sync::Mutex<Option<std::fs::File>> = std::sync::Mutex::new(None);

/// Let go of the single-instance lock, so a freshly installed version can start while this one exits.
pub fn release_clock_lock() {
    if let Ok(mut lock) = CLOCK_LOCK.lock() {
        lock.take();
    }
}
