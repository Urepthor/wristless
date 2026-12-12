//! Timers and stopwatches: what runs on a clock, the `{timer…}` placeholders faces draw it with,
//! durations like "25m" or "1:30", and the ways other programs can follow or drive them:
//! a command run on every event, a `timers.json` file rewritten on every change, and
//! `wristless --timer …` requests.
//!
//! Everything works in whole wall-clock seconds (start times are rounded to the nearest second), so
//! a timer ends exactly when the clock ticks and a stopwatch ticks with it: a running timer costs one
//! redraw per second, like a clock that shows seconds. A clock without a timer does no timer work.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Timer,
    Stopwatch,
}

/// A timer or stopwatch on one clock. Kept in `state.toml`, so it survives restarts and updates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Run {
    pub kind: Kind,
    pub label: String,
    /// A timer's length in seconds (0 for a stopwatch).
    pub total: u64,
    /// Alarm sound for this timer; empty uses the one from settings.
    pub sound: String,
    /// Start again by itself when it runs out.
    pub repeat: bool,
    /// Unix time: when a running timer ends, or when a running stopwatch started.
    pub anchor: i64,
    /// While paused: seconds left (timer) or seconds counted (stopwatch).
    pub paused: Option<u64>,
    /// Unix time a timer ran out; it rings and flashes until dismissed.
    pub done_at: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Running,
    Paused,
    Done,
}

pub fn now() -> f64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_secs_f64()
}

impl Run {
    pub fn timer(label: &str, total: u64, sound: &str, repeat: bool, now: f64) -> Run {
        let label = if label.trim().is_empty() { format_duration(total) } else { label.trim().to_string() };
        Run { kind: Kind::Timer, label, total, sound: sound.into(), repeat, anchor: now.round() as i64 + total as i64, ..Run::default() }
    }

    pub fn stopwatch(label: &str, now: f64) -> Run {
        let label = if label.trim().is_empty() { "Stopwatch".to_string() } else { label.trim().to_string() };
        Run { kind: Kind::Stopwatch, label, anchor: now.round() as i64, ..Run::default() }
    }

    pub fn phase(&self) -> Phase {
        match (self.done_at, self.paused) {
            (Some(_), _) => Phase::Done,
            (None, Some(_)) => Phase::Paused,
            (None, None) => Phase::Running,
        }
    }

    /// The seconds shown: left on a timer, counted on a stopwatch.
    pub fn secs(&self, now: f64) -> u64 {
        if self.done_at.is_some() {
            return 0;
        }
        if let Some(p) = self.paused {
            return p;
        }
        match self.kind {
            // Counts down like a kitchen timer: shows 1 during the last second, never more than its length.
            Kind::Timer => ((self.anchor as f64 - now).max(0.0).ceil() as u64).min(self.total),
            Kind::Stopwatch => (now - self.anchor as f64).max(0.0).floor() as u64,
        }
    }

    /// A running timer that just reached zero.
    pub fn ran_out(&self, now: f64) -> bool {
        self.kind == Kind::Timer && self.phase() == Phase::Running && now >= self.anchor as f64
    }

    pub fn pause(&mut self, now: f64) {
        if self.phase() == Phase::Running {
            self.paused = Some(self.secs(now));
        }
    }

    pub fn resume(&mut self, now: f64) {
        if let (Some(p), None) = (self.paused.take(), self.done_at) {
            self.anchor = match self.kind {
                Kind::Timer => now.round() as i64 + p as i64,
                Kind::Stopwatch => now.round() as i64 - p as i64,
            };
        }
    }

    /// Run the timer again from its full length (after it ran out, or to repeat).
    pub fn restart(&mut self, now: f64) {
        self.done_at = None;
        self.paused = None;
        self.anchor = match self.kind {
            Kind::Timer => now.round() as i64 + self.total as i64,
            Kind::Stopwatch => now.round() as i64,
        };
    }

    /// Add time to a timer (it also makes the timer that much longer).
    pub fn add(&mut self, secs: u64) {
        if self.kind != Kind::Timer || self.done_at.is_some() {
            return;
        }
        self.total += secs;
        match &mut self.paused {
            Some(p) => *p += secs,
            None => self.anchor += secs as i64,
        }
    }

    /// 0 to 1: how much of a timer has gone by; for a stopwatch, how far through the current minute.
    pub fn frac(&self, now: f64) -> f64 {
        let s = self.secs(now);
        match self.kind {
            Kind::Timer if self.done_at.is_some() => 1.0,
            Kind::Timer if self.total == 0 => 1.0,
            Kind::Timer => (1.0 - s as f64 / self.total as f64).clamp(0.0, 1.0),
            Kind::Stopwatch => (s % 60) as f64 / 60.0,
        }
    }
}

/// Every placeholder timers give faces, with a short description (docs and `--check-face`).
pub const TOKENS: &[(&str, &str)] = &[
    ("timer", "the timer or stopwatch as text: \"4:59\", or \"1:02:03\" from an hour up (empty when none runs)"),
    ("timer_state", "\"off\", \"running\", \"paused\" or \"done\" (a timer that ran out and rings until dismissed)"),
    ("timer_kind", "\"timer\" or \"stopwatch\" (empty when none runs)"),
    ("timer_label", "the timer's name, e.g. \"Tea\" or \"Focus\""),
    ("timer_secs", "seconds left on a timer, or counted on a stopwatch"),
    ("timer_total", "a timer's full length in seconds (0 for a stopwatch)"),
    ("timer_frac", "0 to 1: how much of the timer has gone by (a stopwatch: through the current minute)"),
    ("timer_left_frac", "1 minus timer_frac: how much is left"),
    ("timer_D1", "first digit of the timer as MM:SS (HH:MM from an hour up)"),
    ("timer_D2", "second digit"),
    ("timer_D3", "third digit"),
    ("timer_D4", "fourth digit"),
    ("timer_words", "in words: \"eighteen minutes\", \"thirty seconds\", \"time's up\""),
    ("timer_opacity", "1 while running, 0.5 while paused, flashing between 1 and 0.25 when done, 0 when off"),
];

/// Fill in the timer placeholders for a clock with a timer or stopwatch.
pub fn tokens(run: &Run, now: f64, blink: bool, t: &mut HashMap<&'static str, String>) {
    let secs = run.secs(now);
    let phase = run.phase();
    let text = clock_text(secs);
    let (a, b) = if secs >= 3600 { (secs / 3600, secs / 60 % 60) } else { (secs / 60 % 100, secs % 60) };
    let digits = format!("{a:02}{b:02}");
    let frac = run.frac(now);
    t.insert("timer", text);
    t.insert(
        "timer_state",
        match phase {
            Phase::Running => "running",
            Phase::Paused => "paused",
            Phase::Done => "done",
        }
        .into(),
    );
    t.insert("timer_kind", if run.kind == Kind::Timer { "timer" } else { "stopwatch" }.into());
    t.insert("timer_label", run.label.clone());
    t.insert("timer_secs", secs.to_string());
    t.insert("timer_total", run.total.to_string());
    t.insert("timer_frac", crate::template::fmt_num(frac));
    t.insert("timer_left_frac", crate::template::fmt_num(1.0 - frac));
    for (i, name) in ["timer_D1", "timer_D2", "timer_D3", "timer_D4"].into_iter().enumerate() {
        t.insert(name, digits[i..i + 1].to_string());
    }
    t.insert("timer_words", if phase == Phase::Done { "time's up".into() } else { words(secs, run.kind) });
    t.insert(
        "timer_opacity",
        match phase {
            Phase::Running => "1",
            Phase::Paused => "0.5",
            Phase::Done if blink => "1",
            Phase::Done => "0.25",
        }
        .into(),
    );
}

/// What the timer placeholders say when no timer runs (looked up only by faces that use them).
pub fn idle(name: &str) -> Option<String> {
    let v = match name {
        "timer_state" => "off",
        "timer" | "timer_kind" | "timer_label" | "timer_words" => "",
        "timer_secs" | "timer_total" | "timer_frac" | "timer_opacity" => "0",
        "timer_left_frac" => "1",
        "timer_D1" | "timer_D2" | "timer_D3" | "timer_D4" => "0",
        _ => return None,
    };
    Some(v.to_string())
}

/// "4:59", "18:24", "1:02:03".
pub fn clock_text(secs: u64) -> String {
    if secs >= 3600 { format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60) } else { format!("{}:{:02}", secs / 60, secs % 60) }
}

/// "3 min", "1 h 30 min", "45 s": for menus and labels.
pub fn format_duration(secs: u64) -> String {
    let (h, m, s) = (secs / 3600, secs / 60 % 60, secs % 60);
    let mut parts = Vec::new();
    if h > 0 {
        parts.push(format!("{h} h"));
    }
    if m > 0 {
        parts.push(format!("{m} min"));
    }
    if s > 0 || parts.is_empty() {
        parts.push(format!("{s} s"));
    }
    parts.join(" ")
}

/// "25m", "1h30m", "90s", "1:30" (minutes:seconds), "1:30:00", "1.5h", or a plain number of minutes.
pub fn parse_duration(text: &str) -> Option<u64> {
    let t = text.trim().to_lowercase();
    if t.is_empty() {
        return None;
    }
    if t.contains(':') {
        let parts: Vec<u64> = t.split(':').map(|p| p.trim().parse().ok()).collect::<Option<_>>()?;
        return match parts.as_slice() {
            [m, s] => Some(m * 60 + s),
            [h, m, s] => Some(h * 3600 + m * 60 + s),
            _ => None,
        }
        .filter(|&s| s > 0);
    }
    if let Ok(minutes) = t.parse::<f64>() {
        return (minutes > 0.0).then(|| (minutes * 60.0).round() as u64);
    }
    let mut total = 0.0;
    let mut rest = t.as_str();
    while !rest.is_empty() {
        rest = rest.trim_start();
        let n = rest.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(rest.len());
        let value: f64 = rest[..n].parse().ok()?;
        rest = rest[n..].trim_start();
        let u = rest.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(rest.len());
        let unit = match &rest[..u] {
            "h" | "hr" | "hrs" | "hour" | "hours" => 3600.0,
            "m" | "min" | "mins" | "minute" | "minutes" => 60.0,
            "s" | "sec" | "secs" | "second" | "seconds" => 1.0,
            _ => return None,
        };
        total += value * unit;
        rest = &rest[u..];
    }
    (total >= 1.0).then(|| total.round() as u64)
}

/// "eighteen minutes", "one minute", "thirty seconds", "an hour and five minutes".
fn words(secs: u64, kind: Kind) -> String {
    // A timer rounds up (4:10 left is "five minutes"), a stopwatch down.
    let minutes = if kind == Kind::Timer { secs.div_ceil(60) } else { secs / 60 };
    let plural = |n: u64, one: &str, many: &str| if n == 1 { one.to_string() } else { format!("{} {many}", number(n)) };
    if secs < 60 {
        return plural(secs, "one second", "seconds");
    }
    if minutes < 60 {
        return plural(minutes, "one minute", "minutes");
    }
    let (h, m) = (minutes / 60, minutes % 60);
    let hours = if h == 1 { "an hour".to_string() } else { format!("{} hours", number(h)) };
    if m == 0 { hours } else { format!("{hours} and {}", plural(m, "one minute", "minutes")) }
}

fn number(n: u64) -> String {
    const ONES: [&str; 20] = [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    const TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
    match n {
        0..20 => ONES[n as usize].into(),
        20..100 if n.is_multiple_of(10) => TENS[n as usize / 10].into(),
        20..100 => format!("{}-{}", TENS[n as usize / 10], ONES[n as usize % 10]),
        _ => n.to_string(),
    }
}

// ---- Other programs: events, state file, requests ----

/// Run the user's `timer_command` for an event, without waiting for it. The details go in
/// environment variables, so nothing from a timer's name ever ends up inside the command itself.
pub fn run_hook(command: &str, event: &str, clock: &str, run: &Run, now: f64, state_file: &Path) {
    let command = command.trim();
    if command.is_empty() {
        return;
    }
    #[cfg(windows)]
    let mut cmd = {
        use std::os::windows::process::CommandExt;
        let mut c = std::process::Command::new("cmd.exe");
        // /S with outer quotes: cmd keeps every quote inside the command exactly as written.
        c.raw_arg(format!("/D /S /C \"{command}\""));
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        c
    };
    #[cfg(not(windows))]
    let mut cmd = {
        let mut c = std::process::Command::new("sh");
        c.arg("-c").arg(command);
        c
    };
    cmd.env("WRISTLESS_EVENT", event)
        .env("WRISTLESS_CLOCK", clock)
        .env("WRISTLESS_KIND", if run.kind == Kind::Timer { "timer" } else { "stopwatch" })
        .env("WRISTLESS_LABEL", &run.label)
        .env("WRISTLESS_SECONDS", run.secs(now).to_string())
        .env("WRISTLESS_TOTAL", run.total.to_string())
        .env("WRISTLESS_STATE_FILE", state_file)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    if let Ok(mut child) = cmd.spawn() {
        // Reap it in the background so it never lingers as a zombie.
        std::thread::spawn(move || drop(child.wait()));
    }
}

/// `timers.json`: every clock's timer, for status bars, scripts and stream decks. Running timers
/// carry `ends_at` (and stopwatches `started_at`) as Unix times, so readers can count down on their
/// own; the file only changes when a timer starts, pauses, rings or stops.
pub fn state_json(runs: &BTreeMap<String, Run>, now: f64) -> String {
    let clocks: Vec<serde_json::Value> = runs
        .iter()
        .map(|(clock, r)| {
            let mut v = serde_json::json!({
                "clock": clock,
                "kind": if r.kind == Kind::Timer { "timer" } else { "stopwatch" },
                "label": r.label,
                "state": match r.phase() { Phase::Running => "running", Phase::Paused => "paused", Phase::Done => "done" },
                "seconds": r.secs(now),
                "total": r.total,
            });
            if r.phase() == Phase::Running {
                let key = if r.kind == Kind::Timer { "ends_at" } else { "started_at" };
                v[key] = r.anchor.into();
            }
            if let Some(t) = r.done_at {
                v["done_at"] = t.into();
            }
            v
        })
        .collect();
    serde_json::to_string_pretty(&serde_json::json!({ "updated": now.floor() as i64, "timers": clocks })).unwrap_or_default()
}

/// A request from `wristless --timer …` or the Settings window, picked up by the running clock.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Request {
    /// start, stopwatch, pause, resume, toggle, reset, dismiss, add
    pub cmd: String,
    /// For start: a duration ("25m") or the name of a timer from settings. For add: a duration.
    pub what: String,
    pub label: String,
    /// Which clock; empty means the first clock (or, for pause and the like, the one with a timer).
    pub clock: String,
}

/// Queue a request for the running clock (one JSON object per line, appended).
pub fn send(file: &Path, req: &Request) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(file)?;
    writeln!(f, "{}", serde_json::to_string(req).map_err(std::io::Error::other)?)
}

/// Take the queued requests (the clock checks once a second: one file-exists check when idle).
pub fn take(file: &Path) -> Vec<Request> {
    if !file.exists() {
        return vec![];
    }
    let work = file.with_extension("taken");
    if std::fs::rename(file, &work).is_err() {
        return vec![];
    }
    let text = std::fs::read_to_string(&work).unwrap_or_default();
    let _ = std::fs::remove_file(&work);
    text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations() {
        assert_eq!(parse_duration("25"), Some(1500));
        assert_eq!(parse_duration("25m"), Some(1500));
        assert_eq!(parse_duration("1h30m"), Some(5400));
        assert_eq!(parse_duration("1 h 30 min 10 s"), Some(5410));
        assert_eq!(parse_duration("90s"), Some(90));
        assert_eq!(parse_duration("1.5h"), Some(5400));
        assert_eq!(parse_duration("4:30"), Some(270));
        assert_eq!(parse_duration("1:00:00"), Some(3600));
        assert_eq!(parse_duration("0"), None);
        assert_eq!(parse_duration("soon"), None);
        assert_eq!(parse_duration("5 parsecs"), None);
        assert_eq!(format_duration(5400), "1 h 30 min");
        assert_eq!(format_duration(180), "3 min");
        assert_eq!(format_duration(45), "45 s");
        assert_eq!(clock_text(299), "4:59");
        assert_eq!(clock_text(3723), "1:02:03");
    }

    #[test]
    fn timer_runs_pauses_and_rings_on_whole_seconds() {
        let mut t = Run::timer("Tea", 180, "", false, 1000.4);
        assert_eq!(t.anchor, 1180); // ends on a second boundary, within half a second of 3 minutes
        assert_eq!(t.secs(1000.4), 180);
        assert_eq!(t.secs(1001.003), 179); // counts down as the clock ticks
        assert_eq!(t.secs(1179.003), 1);
        assert!(!t.ran_out(1179.9));
        assert!(t.ran_out(1180.003));
        assert_eq!(Run::timer("", 180, "", false, 1000.6).secs(1000.6), 180); // never shows 3:01
        t.pause(1100.5);
        assert_eq!(t.phase(), Phase::Paused);
        assert_eq!(t.secs(5000.0), 80);
        t.resume(2000.2);
        assert_eq!(t.anchor, 2080);
        t.done_at = Some(2080);
        assert_eq!((t.secs(2090.0), t.frac(2090.0)), (0, 1.0));
        t.restart(3000.5);
        assert_eq!((t.phase(), t.anchor), (Phase::Running, 3181));
    }

    #[test]
    fn stopwatch_counts_up() {
        let mut s = Run::stopwatch("", 500.3);
        assert_eq!(s.label, "Stopwatch");
        assert_eq!(s.secs(500.3), 0);
        assert_eq!(s.secs(501.003), 1);
        assert_eq!(s.secs(575.0), 75);
        assert!((s.frac(575.0) - 0.25).abs() < 1e-9);
        assert!(!s.ran_out(1e9));
        s.pause(575.0);
        s.resume(600.2);
        assert_eq!(s.secs(600.2), 75);
    }

    #[test]
    fn placeholders() {
        let mut t = HashMap::new();
        let run = Run::timer("Focus", 1500, "", false, 0.0);
        tokens(&run, 396.0, true, &mut t);
        assert_eq!(t["timer"], "18:24");
        assert_eq!((t["timer_D1"].as_str(), t["timer_D2"].as_str(), t["timer_D3"].as_str(), t["timer_D4"].as_str()), ("1", "8", "2", "4"));
        assert_eq!(t["timer_state"], "running");
        assert_eq!(t["timer_words"], "nineteen minutes");
        assert_eq!(t["timer_frac"], "0.264");
        for (name, _) in TOKENS {
            assert!(t.contains_key(name) && idle(name).is_some(), "{name}");
        }
        let long = Run::timer("", 2 * 3600 + 5 * 60, "", false, 0.0);
        tokens(&long, 0.0, true, &mut t);
        assert_eq!((t["timer"].as_str(), t["timer_D1"].as_str(), t["timer_D4"].as_str()), ("2:05:00", "0", "5"));
        assert_eq!(t["timer_words"], "two hours and five minutes");
        assert_eq!(t["timer_label"], "2 h 5 min");
    }

    #[test]
    fn hook_gets_the_details() {
        let dir = std::env::temp_dir().join(format!("wristless-hook-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let out = dir.join("events out.txt");
        let cmd = if cfg!(windows) {
            format!("echo %WRISTLESS_EVENT% \"%WRISTLESS_LABEL%\" %WRISTLESS_SECONDS%>> \"{}\"", out.display())
        } else {
            format!("echo \"$WRISTLESS_EVENT\" \"$WRISTLESS_LABEL\" \"$WRISTLESS_SECONDS\" >> \"{}\"", out.display())
        };
        let run = Run::timer("Tea & \"biscuits\"", 180, "", false, 0.0);
        run_hook(&cmd, "done", "c1", &run, 60.0, &dir.join("timers.json"));
        let mut text = String::new();
        for _ in 0..50 {
            text = std::fs::read_to_string(&out).unwrap_or_default();
            if !text.is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let _ = std::fs::remove_dir_all(&dir);
        // cmd keeps the quotes written around %WRISTLESS_LABEL%; sh removes them, as shells do.
        let expected = if cfg!(windows) { "done \"Tea & \"biscuits\"\" 120" } else { "done Tea & \"biscuits\" 120" };
        assert!(text.starts_with(expected), "{text:?}");
    }

    #[test]
    fn requests_round_trip() {
        let file = std::env::temp_dir().join(format!("wristless-timer-req-{}.jsonl", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let a = Request { cmd: "start".into(), what: "25m".into(), label: "Focus \"deep\"".into(), ..Request::default() };
        send(&file, &a).unwrap();
        send(&file, &Request { cmd: "pause".into(), ..Request::default() }).unwrap();
        let got = take(&file);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0], a);
        assert!(take(&file).is_empty());
    }
}
