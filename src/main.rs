#![cfg_attr(not(test), windows_subsystem = "windows")]
//! Wristless: a tiny desktop clock with AI-friendly watch faces.

mod astro;
mod clock;
mod config;
mod expr;
mod face;
mod host;
mod menu;
mod platform;
mod render;
mod settings_ui;
#[cfg(windows)]
mod setup;
mod shortcut;
mod sound;
mod template;
mod timer;
mod tray;
mod update;
mod util;

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use config::{ClockCfg, Paths};
use face::{Face, Library};

const HELP: &str = "\
Wristless - a tiny desktop clock with custom watch faces

Usage:
  wristless                          Start the clock (or open Settings if it is already running)
  wristless --settings [CLOCK [TAB]] Open Settings (TAB: clock, appearance, face, behaviour, timers, about)
  wristless --timer start <25m|4:30|NAME> [--label TEXT] [--clock ID]
                                     Start a timer: a duration, or the name of one from Settings
  wristless --timer stopwatch [--label TEXT] [--clock ID]
  wristless --timer pause|resume|toggle|reset|dismiss [--clock ID]
  wristless --timer add <5m> [--clock ID]
                                     Control the running clock's timers (for hotkeys, scripts, stream decks)
  wristless --timer status           Print every timer as JSON (also kept in timers.json)
  wristless --check-face <FACE>      Check a watch face for problems
  wristless --render-face <FACE> <OUT.png> [--time HH:MM:SS] [--date YYYY-MM-DD] [--scale N]
                                     Render a face to a PNG image (great for AI previews)
  wristless --bring-back             Move all clocks to the center of the main display
  wristless --check-update           Check whether a newer version of Wristless is available
  wristless --reference              List every placeholder and function faces can use
  wristless --faces-dir              Print the folder where your watch faces live
  wristless --version

<FACE> is a folder containing face.svg (and face.toml), or the name of an installed face.
Guide to making faces: see FACES.md in the faces folder, or
https://github.com/Urepthor/wristless/blob/main/assets/FACES.md
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    #[cfg(windows)]
    {
        if args.first().is_some_and(|a| a == "--uninstall") {
            return setup::uninstall(&args);
        }
        if setup::wanted(&args) {
            return setup::run(&args);
        }
    }
    let cli = !args.is_empty() && !matches!(args[0].as_str(), "--settings");
    if cli {
        platform::attach_console();
    }
    match args.first().map(String::as_str) {
        None => run_clock(std::env::var_os("WRISTLESS_AFTER_UPDATE").is_some()),
        Some("--check-update") => {
            println!("This is Wristless {}.", update::current_version());
            match update::check() {
                Ok(update::Status::Available(r)) => println!("Wristless {} is available: {}", r.version, r.page),
                Ok(_) => println!("You have the latest version."),
                Err(e) => println!("Couldn't check for updates: {e}"),
            }
            ExitCode::SUCCESS
        }
        Some("--settings") => {
            let paths = Paths::get();
            let Some(_lock) = single_instance(&paths.dir.join(".settings.lock")) else { return ExitCode::SUCCESS };
            settings_ui::run(paths, args.get(1).cloned(), args.get(2).cloned())
        }
        Some("--check-face") => check_face(args.get(1)),
        Some("--timer") => timer_cli(&args[1..]),
        Some("--render-face") => render_face(&args[1..]),
        Some("--bring-back") => {
            let paths = Paths::get();
            let _ = std::fs::create_dir_all(&paths.dir);
            match std::fs::write(&paths.bring_back, "") {
                Ok(()) => println!("Asked Wristless to move all clocks to the center of the main display."),
                Err(e) => eprintln!("could not reach Wristless: {e}"),
            }
            ExitCode::SUCCESS
        }
        Some("--faces-dir") => {
            println!("{}", Paths::get().faces.display());
            ExitCode::SUCCESS
        }
        Some("--reference") => {
            println!("Placeholders (use as {{name}}, or by name inside {{= ...}}, {{if ...}} and [computed]):\n");
            for (name, what) in clock::TOKENS {
                println!("  {name:<14} {what}");
            }
            println!("\nTimers and stopwatches (draw them inside {{if timer_state != 'off'}} ... {{end}}):\n");
            for (name, what) in timer::TOKENS {
                println!("  {name:<16} {what}");
            }
            println!("\nFunctions (inside {{= ...}}, {{if ...}} and [computed]):\n");
            for (name, what) in expr::FUNCTIONS {
                println!("  {name:<30} {what}");
            }
            println!("\nFull guide: FACES.md in the faces folder ({})", Paths::get().faces.display());
            ExitCode::SUCCESS
        }
        Some("--version" | "-V") => {
            println!("wristless {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Some("--export-icons") => export_icons(args.get(1)),
        Some("--help" | "-h") => {
            print!("{HELP}");
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("unknown option {other}\n\n{HELP}");
            ExitCode::FAILURE
        }
    }
}

/// `wristless --timer …`: hand a request to the running clock, which picks it up within a second.
fn timer_cli(args: &[String]) -> ExitCode {
    let paths = Paths::get();
    let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned().unwrap_or_default();
    let cmd = args.first().map(String::as_str).unwrap_or("status");
    let what = args.get(1).filter(|a| !a.starts_with("--")).cloned().unwrap_or_default();
    match cmd {
        "status" => {
            let json = std::fs::read_to_string(&paths.timers_json).unwrap_or_else(|_| "{ \"timers\": [] }".into());
            println!("{}", json.trim());
            return ExitCode::SUCCESS;
        }
        "start" => {
            let cfg = config::Config::load(&paths.settings).unwrap_or_default();
            let named = cfg.timers.iter().any(|p| p.name.trim().eq_ignore_ascii_case(what.trim()) && !what.trim().is_empty());
            if !named && timer::parse_duration(&what).is_none() {
                let names: Vec<&str> = cfg.timers.iter().map(|p| p.name.as_str()).collect();
                eprintln!("start what? Give a duration (25m, 1h30m, 90s, 4:30) or a timer from Settings: {}", names.join(", "));
                return ExitCode::FAILURE;
            }
        }
        "add" if timer::parse_duration(&what).is_none() => {
            eprintln!("add how much? For example: wristless --timer add 5m");
            return ExitCode::FAILURE;
        }
        "add" | "stopwatch" | "pause" | "resume" | "toggle" | "reset" | "dismiss" => {}
        other => {
            eprintln!("unknown timer command \"{other}\"\n\n{HELP}");
            return ExitCode::FAILURE;
        }
    }
    // Nobody to hand it to? Then don't leave a request lying around for the next start.
    if single_instance(&paths.dir.join(".clock.lock")).is_some() {
        eprintln!("Wristless isn't running. Start it first.");
        return ExitCode::FAILURE;
    }
    let req = timer::Request { cmd: cmd.into(), what, label: opt("--label"), clock: opt("--clock") };
    match timer::send(&paths.timer_request, &req) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("could not reach Wristless: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run_clock(after_update: bool) -> ExitCode {
    let paths = Paths::get();
    let lock_path = paths.dir.join(".clock.lock");
    let mut lock = single_instance(&lock_path);
    // Right after an update the previous version may still be closing: give it a few seconds.
    for _ in 0..50 {
        if lock.is_some() || !after_update {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
        lock = single_instance(&lock_path);
    }
    match lock {
        Some(file) => {
            // Kept in a global so an update can hand it over to the new version before exiting.
            *util::CLOCK_LOCK.lock().unwrap_or_else(|e| e.into_inner()) = Some(file);
            host::run()
        }
        // Already running: opening the app again shows Settings instead of a second clock.
        None => util::open_settings(None),
    }
    ExitCode::SUCCESS
}

/// Hold an exclusive lock on `path` for the life of the process. `None` if another process has it.
fn single_instance(path: &Path) -> Option<File> {
    let _ = std::fs::create_dir_all(path.parent()?);
    let file = File::options().create(true).truncate(false).write(true).open(path).ok()?;
    file.try_lock().ok()?;
    Some(file)
}

fn find_face(arg: &str) -> Result<Face, String> {
    let path = PathBuf::from(arg);
    let path = if path.is_file() { path.parent().map(Path::to_path_buf).unwrap_or(path) } else { path };
    if path.join("face.svg").is_file() {
        return Face::load_dir(&path);
    }
    let lib = Library::load(&Paths::get().faces);
    if let Some((_, e)) = lib.errors.iter().find(|(n, _)| n == arg) {
        return Err(e.clone());
    }
    lib.faces.into_iter().find(|f| f.id == arg).ok_or_else(|| format!("no face folder or installed face named \"{arg}\""))
}

fn check_face(arg: Option<&String>) -> ExitCode {
    let Some(arg) = arg else {
        eprintln!("usage: wristless --check-face <FACE>");
        return ExitCode::FAILURE;
    };
    let face = match find_face(arg) {
        Ok(f) => f,
        Err(e) => {
            println!("ERROR: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut problems = Vec::new();
    let known = |name: &str| {
        clock::TOKENS.iter().chain(timer::TOKENS).any(|(t, _)| *t == name)
            || face.vars.iter().any(|v| v.key == name)
            || face.computed.iter().any(|(k, _)| k == name)
    };
    for name in face.template.names() {
        if !known(name) {
            problems.push(format!("face.svg uses unknown name \"{name}\" (not a built-in value, and not in [vars] or [computed])"));
        }
    }
    for (key, expr) in &face.computed {
        let mut used = Vec::new();
        expr.idents(&mut used);
        for name in used.into_iter().filter(|n| !known(n)) {
            problems.push(format!("[computed] {key} uses unknown name \"{name}\""));
        }
    }
    for v in &face.vars {
        if v.kind == face::VarKind::Color && !is_color(&v.default) {
            problems.push(format!("[vars] {}: default \"{}\" is not a #rrggbb color", v.key, v.default));
        }
    }
    // Try the face at many moments (every 2 hours on a weekday and on a weekend day, 12h and 24h),
    // so mistakes hiding in a branch that isn't active right now are caught too.
    let mut renderer = render::Renderer::new();
    let mut seen = std::collections::HashSet::new();
    'moments: for date in ["2026-11-25", "2026-11-28"] {
        for hour in (0..24).step_by(2) {
            for (seconds, h12) in [(false, false), (true, true)] {
                let c = ClockCfg {
                    seconds,
                    hour_format: if h12 { config::HourFormat::H12 } else { config::HourFormat::H24 },
                    ..ClockCfg::default()
                };
                let when = format!("{date}T{hour:02}:17:42");
                let now = when
                    .parse::<jiff::civil::DateTime>()
                    .ok()
                    .and_then(|dt| dt.to_zoned_datetime(jiff::tz::TimeZone::UTC).ok())
                    .expect("valid sample time");
                let tokens = clock::tokens(&now, &c);
                let mut svg = String::new();
                let result =
                    render::Renderer::fill(&face, &c, &tokens, &now, &mut svg).and_then(|()| renderer.render(&face, &svg, 1.0).map(|_| ()));
                if let Err(e) = result
                    && seen.insert(e.clone())
                {
                    problems.push(format!("{e} (at {hour:02}:17 on {date})"));
                    if problems.len() > 5 {
                        break 'moments;
                    }
                }
            }
        }
    }
    println!("Face \"{}\" ({})", face.name, face.id);
    if problems.is_empty() {
        println!("OK: no problems found.");
        ExitCode::SUCCESS
    } else {
        problems.iter().for_each(|p| println!("PROBLEM: {p}"));
        ExitCode::FAILURE
    }
}

fn is_color(s: &str) -> bool {
    let h = s.strip_prefix('#').unwrap_or("");
    matches!(h.len(), 3 | 6 | 8) && h.chars().all(|c| c.is_ascii_hexdigit())
}

fn render_face(args: &[String]) -> ExitCode {
    let (Some(face_arg), Some(out)) = (args.first(), args.get(1)) else {
        eprintln!(
            "usage: wristless --render-face <FACE> <OUT.png> [--time HH:MM:SS] [--date YYYY-MM-DD] [--scale N] [--set NAME=VALUE]..."
        );
        return ExitCode::FAILURE;
    };
    let opt = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1));
    let face = match find_face(face_arg) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("ERROR: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut now = clock::now_in("");
    if let Some(d) = opt("--date") {
        match d.parse::<jiff::civil::Date>() {
            Ok(date) => now = now.with().date(date).build().unwrap_or(now),
            Err(e) => {
                eprintln!("ERROR: --date {d}: {e}");
                return ExitCode::FAILURE;
            }
        }
    }
    if let Some(t) = opt("--time") {
        match t.parse::<jiff::civil::Time>() {
            Ok(time) => now = now.with().time(time).build().unwrap_or(now),
            Err(e) => {
                eprintln!("ERROR: --time {t}: {e}");
                return ExitCode::FAILURE;
            }
        }
    }
    let scale = opt("--scale").and_then(|s| s.parse::<f32>().ok()).unwrap_or(2.0);
    let c = ClockCfg { seconds: true, ..ClockCfg::default() };
    let mut tokens = clock::tokens(&now, &c);
    // Try a face with any placeholder value, e.g. --set time=04:59 (a one-shot command: leaking is fine).
    for pair in args.windows(2).filter(|w| w[0] == "--set").filter_map(|w| w[1].split_once('=')) {
        tokens.insert(Box::leak(pair.0.to_string().into_boxed_str()), pair.1.to_string());
    }
    let mut svg = String::new();
    if let Err(e) = render::Renderer::fill(&face, &c, &tokens, &now, &mut svg) {
        eprintln!("ERROR: {e}");
        return ExitCode::FAILURE;
    }
    let mut renderer = render::Renderer::new();
    match renderer.render_with_buttons(&face, &svg, scale).map(|(p, buttons)| (p.save_png(out), buttons)) {
        Ok((Ok(()), buttons)) => {
            println!("Saved {out}");
            for b in buttons {
                let r = b.rect.map(|v| v / scale);
                println!("Button \"{}\" at x {:.0}-{:.0}, y {:.0}-{:.0}", b.action, r[0], r[2], r[1], r[3]);
            }
            ExitCode::SUCCESS
        }
        Ok((Err(e), _)) => {
            eprintln!("ERROR: could not write {out}: {e}");
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("ERROR: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Developer helper: write the app icon as .ico and PNGs (used for installers and bundles).
fn export_icons(dir: Option<&String>) -> ExitCode {
    let dir = PathBuf::from(dir.map(String::as_str).unwrap_or("assets/icons"));
    let _ = std::fs::create_dir_all(&dir);
    let mut entries = Vec::new();
    for px in [16u32, 24, 32, 48, 64, 128, 256, 512, 1024] {
        let png = render::render_static(render::ICON_SVG, px).encode_png().expect("png");
        let _ = std::fs::write(dir.join(format!("icon-{px}.png")), &png);
        if px <= 256 {
            entries.push((px, png));
        }
    }
    // ICO files can hold PNG images directly.
    let mut ico = vec![0, 0, 1, 0, entries.len() as u8, 0];
    let mut offset = 6 + 16 * entries.len() as u32;
    for (px, png) in &entries {
        let b = if *px >= 256 { 0 } else { *px as u8 };
        ico.extend_from_slice(&[b, b, 0, 0, 1, 0, 32, 0]);
        ico.extend_from_slice(&(png.len() as u32).to_le_bytes());
        ico.extend_from_slice(&offset.to_le_bytes());
        offset += png.len() as u32;
    }
    entries.iter().for_each(|(_, png)| ico.extend_from_slice(png));
    let _ = std::fs::write(dir.join("icon.ico"), ico);
    println!("Wrote icons to {}", dir.display());
    ExitCode::SUCCESS
}
