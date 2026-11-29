//! Windows install and uninstall, built into Wristless itself.
//!
//! The release ships one signed program under two names. Started as `Wristless-Setup.exe` it
//! installs itself; as `Wristless-Portable.exe` (or any other name) it is simply the clock. Keeping
//! it a single file means one signature covers the installer, the app and the uninstaller, which
//! Windows' Smart App Control requires of every program it runs.

use std::path::PathBuf;
use std::process::{Command, ExitCode};
use std::time::Duration;

use eframe::egui;

const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Wristless";
/// Left behind by versions up to 0.4, which used an Inno Setup installer.
const OLD_UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{6F3C2B8E-5A1D-4E7B-9C2F-8D4A1B6E3F70}_is1";
const RUN_KEYS: [&str; 2] =
    [r"Software\Microsoft\Windows\CurrentVersion\Run", r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"];

/// Should this start be the installer? Yes when the file is named like an installer, or when an
/// older Wristless's updater starts it with Inno Setup's silent flags.
pub fn wanted(args: &[String]) -> bool {
    let named_setup = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().to_lowercase()))
        .is_some_and(|s| s.contains("setup"));
    named_setup || args.iter().any(|a| a.eq_ignore_ascii_case("/VERYSILENT"))
}

pub fn install_dir() -> Option<PathBuf> {
    Some(dirs::data_local_dir()?.join("Programs").join("Wristless"))
}

pub fn run(args: &[String]) -> ExitCode {
    if args.iter().any(|a| a.eq_ignore_ascii_case("/VERYSILENT") || a.eq_ignore_ascii_case("/SILENT")) {
        return match install(false) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        };
    }
    let (rgba, width, height) = crate::render::icon_rgba(64);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Install Wristless")
            .with_inner_size([460.0, 230.0])
            .with_resizable(false)
            .with_maximize_button(false)
            .with_icon(egui::IconData { rgba, width, height }),
        ..Default::default()
    };
    let updating = install_dir().is_some_and(|d| d.join("Wristless.exe").is_file());
    let app = SetupApp { desktop: false, updating, state: State::Ready };
    let result = eframe::run_native(
        "Install Wristless",
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_theme(egui::ThemePreference::System);
            Ok(Box::new(app))
        }),
    );
    if result.is_ok() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

enum State {
    Ready,
    Installing,
    Failed(String),
}

struct SetupApp {
    desktop: bool,
    updating: bool,
    state: State,
}

impl eframe::App for SetupApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if matches!(self.state, State::Installing) {
            match install(self.desktop) {
                Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                Err(e) => self.state = State::Failed(e),
            }
        }
        egui::CentralPanel::default_margins().show(ui, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 10.0);
            let version = env!("CARGO_PKG_VERSION");
            ui.heading(if self.updating { format!("Update Wristless to {version}") } else { format!("Install Wristless {version}") });
            ui.label(
                "Wristless installs just for you, so no administrator rights are needed. It adds itself to the \
                 Start menu and starts when you log in (you can turn that off in Settings).",
            );
            ui.checkbox(&mut self.desktop, "Create a desktop shortcut");
            if let State::Failed(e) = &self.state {
                ui.colored_label(egui::Color32::from_rgb(220, 70, 70), e);
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let busy = matches!(self.state, State::Installing);
                let label = if busy {
                    "Installing…"
                } else if self.updating {
                    "Update"
                } else {
                    "Install"
                };
                if ui.add_enabled(!busy, egui::Button::new(label)).clicked() {
                    self.state = State::Installing;
                    ctx.request_repaint(); // draw "Installing…" first, then do the work next frame
                }
                if ui.add_enabled(!busy, egui::Button::new("Cancel")).clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });
    }
}

/// Copy this program into place, register it with Windows and start it.
fn install(desktop_shortcut: bool) -> Result<(), String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = install_dir().ok_or("couldn't find your AppData folder")?;
    let target = dir.join("Wristless.exe");
    std::fs::create_dir_all(&dir).map_err(|e| format!("couldn't create {}: {e}", dir.display()))?;

    if me != target {
        // Close the running copy (an update may have started us while it was still exiting).
        stop_running_copies();
        let mut copied = std::fs::copy(&me, &target);
        for _ in 0..25 {
            if copied.is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(200));
            copied = std::fs::copy(&me, &target);
        }
        copied.map_err(|e| format!("couldn't copy Wristless into {}: {e}", dir.display()))?;
    }

    // Remove what the old Inno Setup installer left behind.
    for f in ["unins000.exe", "unins000.dat", "unins000.msg"] {
        let _ = std::fs::remove_file(dir.join(f));
    }
    reg::delete_tree(OLD_UNINSTALL_KEY);

    // "Installed apps" entry.
    let quoted = format!("\"{}\"", target.display());
    let size_kb = std::fs::metadata(&target).map(|m| (m.len() / 1024) as u32).unwrap_or(0);
    reg::set_str(UNINSTALL_KEY, "DisplayName", "Wristless");
    reg::set_str(UNINSTALL_KEY, "DisplayVersion", env!("CARGO_PKG_VERSION"));
    reg::set_str(UNINSTALL_KEY, "Publisher", "Wristless contributors");
    reg::set_str(UNINSTALL_KEY, "DisplayIcon", &format!("{},0", target.display()));
    reg::set_str(UNINSTALL_KEY, "InstallLocation", &dir.display().to_string());
    reg::set_str(UNINSTALL_KEY, "UninstallString", &format!("{quoted} --uninstall"));
    reg::set_str(UNINSTALL_KEY, "QuietUninstallString", &format!("{quoted} --uninstall --quiet"));
    reg::set_str(UNINSTALL_KEY, "URLInfoAbout", "https://urepthor.github.io/wristless/");
    reg::set_str(UNINSTALL_KEY, "HelpLink", "https://github.com/Urepthor/wristless/issues");
    reg::set_dword(UNINSTALL_KEY, "EstimatedSize", size_kb);
    reg::set_dword(UNINSTALL_KEY, "NoModify", 1);
    reg::set_dword(UNINSTALL_KEY, "NoRepair", 1);

    crate::platform::register_app_at(&target);
    if desktop_shortcut && let Some(desktop) = dirs::desktop_dir() {
        let _ = mslnk::ShellLink::new(&target).and_then(|l| l.create_lnk(desktop.join("Wristless.lnk")));
    }

    // Start it. The flag makes it wait for a closing older version to let go of the clock.
    Command::new(&target).env("WRISTLESS_AFTER_UPDATE", "1").spawn().map_err(|e| format!("installed, but couldn't start it: {e}"))?;
    Ok(())
}

/// `Wristless.exe --uninstall [--quiet]`, as run from Windows' "Installed apps".
pub fn uninstall(args: &[String]) -> ExitCode {
    let quiet = args.iter().any(|a| a == "--quiet");
    if !quiet && !confirm("Remove Wristless from this PC?\n\nYour settings and watch faces are kept, in case you come back.") {
        return ExitCode::SUCCESS;
    }
    stop_running_copies();
    for key in RUN_KEYS {
        reg::delete_value(key, "Wristless");
    }
    reg::delete_tree(UNINSTALL_KEY);
    reg::delete_tree(OLD_UNINSTALL_KEY);
    if let Some(data) = dirs::data_dir() {
        let _ = std::fs::remove_file(data.join(r"Microsoft\Windows\Start Menu\Programs\Wristless.lnk"));
    }
    if let Some(desktop) = dirs::desktop_dir() {
        let _ = std::fs::remove_file(desktop.join("Wristless.lnk"));
    }
    // A running program can't delete itself: a hidden command prompt removes the folder once we've exited.
    // Only ever the fixed install folder, never wherever this copy happens to be running from.
    if let Some(dir) = install_dir().filter(|d| d.join("Wristless.exe").is_file()) {
        use std::os::windows::process::CommandExt;
        let _ = Command::new("cmd.exe")
            .raw_arg(format!("/d /c ping -n 3 127.0.0.1 >nul & rmdir /s /q \"{}\"", dir.display()))
            .current_dir(std::env::temp_dir())
            .creation_flags(0x0800_0000 | 0x0000_0008) // CREATE_NO_WINDOW | DETACHED_PROCESS
            .spawn();
    }
    ExitCode::SUCCESS
}

/// Close every other running Wristless.exe (clock and Settings), then wait for the clock to let go.
fn stop_running_copies() {
    use std::os::windows::process::CommandExt;
    let _ = Command::new("taskkill")
        .args(["/f", "/im", "Wristless.exe", "/fi", &format!("PID ne {}", std::process::id())])
        .creation_flags(0x0800_0000)
        .output();
    let lock = crate::config::Paths::get().dir.join(".clock.lock");
    for _ in 0..25 {
        if !lock.exists() || crate::single_instance(&lock).is_some() {
            return;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

fn confirm(text: &str) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{IDYES, MB_ICONQUESTION, MB_YESNO, MessageBoxW};
    let text = wide(text);
    let title = wide("Uninstall Wristless");
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_YESNO | MB_ICONQUESTION) == IDYES }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Per-user registry values (HKEY_CURRENT_USER only: nothing here needs administrator rights).
mod reg {
    use super::wide;
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, REG_DWORD, REG_SZ, RegDeleteKeyValueW, RegDeleteTreeW, RegSetKeyValueW};

    pub fn set_str(key: &str, name: &str, value: &str) {
        let v = wide(value);
        unsafe {
            RegSetKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr(), REG_SZ, v.as_ptr().cast(), (v.len() * 2) as u32);
        }
    }

    pub fn set_dword(key: &str, name: &str, value: u32) {
        unsafe {
            RegSetKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr(), REG_DWORD, (&raw const value).cast(), 4);
        }
    }

    pub fn delete_value(key: &str, name: &str) {
        unsafe {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr());
        }
    }

    pub fn delete_tree(key: &str) {
        unsafe {
            RegDeleteTreeW(HKEY_CURRENT_USER, wide(key).as_ptr());
        }
    }
}
