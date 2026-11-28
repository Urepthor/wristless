//! Turns "now" plus a clock's settings into the placeholder values faces use.

use std::collections::HashMap;

use jiff::ZonedDateTime as Zoned;

use crate::config::{ClockCfg, HourFormat, Show};

const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const NUM: [&str; 12] = ["twelve", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven"];

/// Every placeholder the clock provides, with a short description (used by docs and `--check-face`).
pub const TOKENS: &[(&str, &str)] = &[
    ("time", "time formatted per the user's settings (12/24h, seconds)"),
    ("date", "date formatted per the user's settings"),
    ("hour", "hour per the user's 12/24h setting (\"07\" or \"7\")"),
    ("HH", "hour 00-23"),
    ("H", "hour 0-23"),
    ("hh", "hour 01-12"),
    ("h", "hour 1-12"),
    ("mm", "minutes 00-59"),
    ("ss", "seconds 00-59"),
    ("ampm", "\"AM\"/\"PM\" in 12h mode, empty in 24h mode"),
    ("AMPM", "always \"AM\" or \"PM\""),
    ("H1", "first digit of {hour}, zero-padded"),
    ("H2", "second digit of {hour}"),
    ("M1", "first digit of minutes"),
    ("M2", "second digit of minutes"),
    ("S1", "first digit of seconds"),
    ("S2", "second digit of seconds"),
    ("weekday", "full day name, e.g. Saturday"),
    ("wd", "short day name, e.g. Sat"),
    ("day", "day of month 1-31"),
    ("dd", "day of month 01-31"),
    ("month", "full month name, e.g. November"),
    ("mon", "short month name, e.g. Nov"),
    ("MM", "month number 01-12"),
    ("yyyy", "year, e.g. 2026"),
    ("yy", "two-digit year"),
    ("week", "ISO week number"),
    ("doy", "day of the year 1-366"),
    ("tz", "time zone abbreviation, e.g. CET"),
    ("label", "the clock's label (set in Settings), e.g. Tokyo"),
    ("hour_deg", "hour hand angle in degrees (0-360, moves smoothly)"),
    ("min_deg", "minute hand angle in degrees"),
    ("sec_deg", "second hand angle in degrees"),
    ("hour_deg_m", "hour hand angle that only moves once a minute"),
    ("min_deg_m", "minute hand angle that jumps once a minute (faces without seconds then redraw once a minute)"),
    ("hour_frac", "0 to 1 over 12 hours"),
    ("min_frac", "0 to 1 over the hour"),
    ("sec_frac", "0 to 1 over the minute"),
    ("day_frac", "0 to 1 over the day"),
    ("words_rel", "fuzzy time phrase, e.g. \"twenty past\" (empty on the hour)"),
    ("words_hour", "fuzzy hour word, e.g. \"four\" or \"four o'clock\""),
    ("blink", "1 on even seconds, 0 on odd seconds"),
    ("bg_opacity", "background opacity chosen by the user (0-1)"),
    ("hour24", "hour 0-23 as a number (handy in conditions)"),
    ("minute", "minute 0-59 as a number"),
    ("second", "second 0-59 as a number"),
    ("wday", "day of the week as a number: 1 = Monday ... 7 = Sunday"),
    ("unix", "seconds since 1970 (Unix time)"),
    ("day_pct", "percent of the day done, 0-100"),
    ("week_frac", "0 to 1 over the week (Monday to Sunday)"),
    ("week_pct", "percent of the week done"),
    ("month_frac", "0 to 1 over the month"),
    ("month_pct", "percent of the month done"),
    ("year_frac", "0 to 1 over the year"),
    ("year_pct", "percent of the year done"),
    ("weekend_in", "\"in 2d 6h 12m\", or \"is here!\" on Saturday and Sunday"),
    ("vibe", "a playful phrase for the time of day, e.g. \"Coffee o'clock\""),
    (
        "mercury_deg",
        "Mercury's position around the Sun in degrees (also venus_deg, earth_deg, mars_deg, jupiter_deg, saturn_deg, uranus_deg, neptune_deg)",
    ),
    ("venus_deg", "Venus's position around the Sun in degrees"),
    ("earth_deg", "Earth's position around the Sun in degrees"),
    ("mars_deg", "Mars's position around the Sun in degrees"),
    ("jupiter_deg", "Jupiter's position around the Sun in degrees"),
    ("saturn_deg", "Saturn's position around the Sun in degrees"),
    ("uranus_deg", "Uranus's position around the Sun in degrees"),
    ("neptune_deg", "Neptune's position around the Sun in degrees"),
    ("moon_deg", "the Moon's position around Earth in degrees"),
    ("moon_phase", "e.g. \"Waxing gibbous\""),
    ("moon_illum", "lit fraction of the Moon, 0 (new) to 1 (full)"),
    ("moon_age", "0 to 1 through the lunar month (0 new, 0.5 full)"),
];

pub fn now_in(tz: &str) -> Zoned {
    let now = Zoned::now();
    if tz.trim().is_empty() {
        return now;
    }
    now.in_tz(tz.trim()).unwrap_or(now)
}

pub fn tokens(z: &Zoned, c: &ClockCfg) -> HashMap<&'static str, String> {
    let (hh24, m, s) = (z.hour() as u32, z.minute() as u32, z.second() as u32);
    let h12 = if hh24 % 12 == 0 { 12 } else { hh24 % 12 };
    let wdi = z.weekday().to_sunday_zero_offset() as usize;
    let mi = z.month() as usize - 1;
    let (day, year) = (z.day(), z.year());
    let is12 = c.hour_format == HourFormat::H12;
    let pm = hh24 >= 12;

    let hour = if is12 { h12.to_string() } else { format!("{hh24:02}") };
    let hour2 = if is12 { format!("{h12:02}") } else { format!("{hh24:02}") };
    let mut time = format!("{hour}:{m:02}");
    if c.seconds {
        time.push_str(&format!(":{s:02}"));
    }
    if is12 {
        time.push_str(if pm { " PM" } else { " AM" });
    }
    let mut date = format_date(z, &c.date_format, wdi, mi);
    match c.show {
        Show::Both => {}
        Show::Time => date.clear(),
        Show::Date => time = std::mem::take(&mut date),
    }

    let (words_rel, words_hour) = words(hh24, m);
    let secs_of_day = (hh24 * 3600 + m * 60 + s) as f64;
    let mm = format!("{m:02}");
    let ss = format!("{s:02}");
    let digit = |s: &str, i: usize| s[i..i + 1].to_string();

    let mut t = HashMap::with_capacity(48);
    t.insert("H1", digit(&hour2, 0));
    t.insert("H2", digit(&hour2, 1));
    t.insert("M1", digit(&mm, 0));
    t.insert("M2", digit(&mm, 1));
    t.insert("S1", digit(&ss, 0));
    t.insert("S2", digit(&ss, 1));
    t.insert("time", time);
    t.insert("date", date);
    t.insert("hour", hour);
    t.insert("HH", format!("{hh24:02}"));
    t.insert("H", hh24.to_string());
    t.insert("hh", format!("{h12:02}"));
    t.insert("h", h12.to_string());
    t.insert("mm", mm);
    t.insert("ss", ss);
    t.insert("ampm", if is12 { if pm { "PM" } else { "AM" } } else { "" }.into());
    t.insert("AMPM", if pm { "PM" } else { "AM" }.into());
    t.insert("weekday", DAYS[wdi].into());
    t.insert("wd", DAYS[wdi][..3].into());
    t.insert("day", day.to_string());
    t.insert("dd", format!("{day:02}"));
    t.insert("month", MONTHS[mi].into());
    t.insert("mon", MONTHS[mi][..3].into());
    t.insert("MM", format!("{:02}", mi + 1));
    t.insert("yyyy", year.to_string());
    t.insert("yy", format!("{:02}", year.rem_euclid(100)));
    t.insert("week", z.date().iso_week_date().week().to_string());
    t.insert("doy", z.day_of_year().to_string());
    t.insert("tz", jiff::fmt::strtime::format("%Z", z).unwrap_or_default());
    t.insert("label", c.label.clone());
    t.insert("hour_deg", fmt((hh24 % 12) as f64 * 30.0 + m as f64 * 0.5 + s as f64 / 120.0));
    t.insert("min_deg", fmt(m as f64 * 6.0 + s as f64 * 0.1));
    t.insert("sec_deg", fmt(s as f64 * 6.0));
    t.insert("hour_deg_m", fmt((hh24 % 12) as f64 * 30.0 + m as f64 * 0.5));
    t.insert("min_deg_m", fmt(m as f64 * 6.0));
    t.insert("hour_frac", fmt((secs_of_day % 43200.0) / 43200.0));
    t.insert("min_frac", fmt((m * 60 + s) as f64 / 3600.0));
    t.insert("sec_frac", fmt(s as f64 / 60.0));
    t.insert("day_frac", fmt(secs_of_day / 86400.0));
    t.insert("words_rel", words_rel);
    t.insert("words_hour", words_hour);
    t.insert("blink", if s % 2 == 0 { "1" } else { "0" }.into());
    t.insert("bg_opacity", fmt(c.background_opacity.clamp(0.0, 1.0) as f64));
    t.insert("hour24", hh24.to_string());
    t.insert("minute", m.to_string());
    t.insert("second", s.to_string());
    t.insert("wday", (z.weekday().to_monday_one_offset()).to_string());
    t.insert("unix", z.timestamp().as_second().to_string());

    // Progress through the day, week, month and year.
    let monday_index = z.weekday().to_monday_zero_offset() as f64;
    let frac = |done: f64, total: f64| (done / total).clamp(0.0, 1.0);
    let week = frac(monday_index * 86400.0 + secs_of_day, 7.0 * 86400.0);
    let month = frac((day as f64 - 1.0) * 86400.0 + secs_of_day, z.days_in_month() as f64 * 86400.0);
    let year = frac((z.day_of_year() as f64 - 1.0) * 86400.0 + secs_of_day, z.days_in_year() as f64 * 86400.0);
    let pct = |f: f64| ((f * 100.0).floor() as u32).to_string();
    t.insert("day_pct", pct(secs_of_day / 86400.0));
    t.insert("week_frac", fmt(week));
    t.insert("week_pct", pct(week));
    t.insert("month_frac", fmt(month));
    t.insert("month_pct", pct(month));
    t.insert("year_frac", fmt(year));
    t.insert("year_pct", pct(year));
    t.insert("weekend_in", weekend_in(monday_index as u32, secs_of_day as u32));
    t.insert("vibe", VIBES[hh24 as usize].into());

    // The planets and the Moon, for the Solar face (rounded so they only change every few minutes).
    let jd = crate::astro::julian_day(z.timestamp().as_second() as f64);
    let planets = crate::astro::planet_longitudes(jd);
    let deg = |v: f64| format!("{v:.1}");
    for (name, lon) in crate::astro::PLANETS.iter().zip(planets) {
        let key: &'static str = match *name {
            "mercury" => "mercury_deg",
            "venus" => "venus_deg",
            "earth" => "earth_deg",
            "mars" => "mars_deg",
            "jupiter" => "jupiter_deg",
            "saturn" => "saturn_deg",
            "uranus" => "uranus_deg",
            _ => "neptune_deg",
        };
        t.insert(key, deg(lon));
    }
    let moon = crate::astro::moon(jd, planets[2]);
    t.insert("moon_deg", deg(moon.longitude));
    t.insert("moon_phase", moon.phase.into());
    t.insert("moon_illum", format!("{:.2}", moon.illumination));
    t.insert("moon_age", format!("{:.2}", moon.age));
    t
}

const VIBES: [&str; 24] = [
    "Shouldn't you be asleep?",
    "Bad decisions o'clock",
    "The internet is closed",
    "Even owls are asleep",
    "Way too early",
    "Way too early",
    "Coffee first. Then talk.",
    "Coffee o'clock",
    "Pretending to work",
    "Second coffee",
    "Productive (allegedly)",
    "Is it lunch yet?",
    "Lunch o'clock",
    "Food coma",
    "Siesta time",
    "Snack o'clock",
    "Is it home time yet?",
    "Home time!",
    "Dinner o'clock",
    "One more episode",
    "Okay, ONE more episode",
    "Pyjama o'clock",
    "Scrolling in bed",
    "Go to sleep.",
];

/// Countdown to Saturday 00:00, e.g. "in 2d 6h 12m"; "is here!" during the weekend.
fn weekend_in(monday_index: u32, secs_of_day: u32) -> String {
    if monday_index >= 5 {
        return "is here!".into();
    }
    let left = (5 - monday_index) * 86400 - secs_of_day;
    let (d, h, m) = (left / 86400, left % 86400 / 3600, left % 3600 / 60);
    match (d, h) {
        (0, 0) => format!("in {m}m"),
        (0, _) => format!("in {h}h {m}m"),
        _ => format!("in {d}d {h}h {m}m"),
    }
}

fn fmt(v: f64) -> String {
    crate::template::fmt_num(v)
}

/// Date presets, or a custom strftime pattern (anything containing `%`).
pub const DATE_PRESETS: &[(&str, &str)] =
    &[("short", "Sat 28 Nov 2026"), ("long", "Saturday, 28 November"), ("dmy", "28/11/2026"), ("mdy", "11/28/2026"), ("iso", "2026-11-28")];

fn format_date(z: &Zoned, fmt: &str, wdi: usize, mi: usize) -> String {
    let (d, y) = (z.day(), z.year());
    match fmt {
        "long" => format!("{}, {d} {}", DAYS[wdi], MONTHS[mi]),
        "dmy" => format!("{d:02}/{:02}/{y}", mi + 1),
        "mdy" => format!("{:02}/{d:02}/{y}", mi + 1),
        "iso" => format!("{y}-{:02}-{d:02}", mi + 1),
        f if f.contains('%') => jiff::fmt::strtime::format(f, z).unwrap_or_else(|_| "bad date format".into()),
        _ => format!("{} {d} {} {y}", &DAYS[wdi][..3], &MONTHS[mi][..3]),
    }
}

/// "twenty past" / "four", rounded to the nearest five minutes.
fn words(h24: u32, m: u32) -> (String, String) {
    let mut r = ((m as f64 / 5.0).round() as u32) * 5;
    let mut h = h24 % 12;
    if r == 60 {
        r = 0;
        h = (h + 1) % 12;
    }
    if r == 0 {
        return (String::new(), format!("{} o'clock", NUM[h as usize]));
    }
    let rel = match r {
        5 => "five past",
        10 => "ten past",
        15 => "quarter past",
        20 => "twenty past",
        25 => "twenty-five past",
        30 => "half past",
        35 => "twenty-five to",
        40 => "twenty to",
        45 => "quarter to",
        50 => "ten to",
        _ => "five to",
    };
    if r > 30 {
        h = (h + 1) % 12;
    }
    (rel.into(), NUM[h as usize].into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuzzy_words() {
        assert_eq!(words(16, 20), ("twenty past".into(), "four".into()));
        assert_eq!(words(16, 44), ("quarter to".into(), "five".into()));
        assert_eq!(words(23, 58), ("".into(), "twelve o'clock".into()));
        assert_eq!(words(0, 1), ("".into(), "twelve o'clock".into()));
    }

    #[test]
    fn time_follows_settings() {
        let z: Zoned = "2026-11-28T16:05:09[UTC]".parse().unwrap();
        let mut c = ClockCfg { hour_format: HourFormat::H24, ..ClockCfg::default() };
        let t = tokens(&z, &c);
        assert_eq!(t["time"], "16:05");
        assert_eq!(t["date"], "Sat 28 Nov 2026");
        assert_eq!(t["ampm"], "");
        c.hour_format = HourFormat::H12;
        c.seconds = true;
        let t = tokens(&z, &c);
        assert_eq!(t["time"], "4:05:09 PM");
        assert_eq!(t["H1"], "0");
        assert_eq!(t["H2"], "4");
        assert_eq!(t["hour_deg"], "122.575");
    }
}
