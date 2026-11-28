//! Where the planets and the Moon are right now, for the Solar face. Computed locally from JPL's
//! "Keplerian elements for approximate positions of the major planets" (E. M. Standish), valid
//! 1800-2050 to within about a degree: plenty for a clock, no internet needed.

/// Heliocentric ecliptic longitude of each planet in degrees (0 = vernal equinox, counter-clockwise
/// seen from the north), in order Mercury..Neptune.
pub const PLANETS: [&str; 8] = ["mercury", "venus", "earth", "mars", "jupiter", "saturn", "uranus", "neptune"];

/// (e, e/century, L, L/century, long. of perihelion, its rate/century), JPL table 1.
const ELEMENTS: [[f64; 6]; 8] = [
    [0.20563593, 0.00001906, 252.25032350, 149472.67411175, 77.45779628, 0.16047689],
    [0.00677672, -0.00004107, 181.97909950, 58517.81538729, 131.60246718, 0.00268329],
    [0.01671123, -0.00004392, 100.46457166, 35999.37244981, 102.93768193, 0.32327364],
    [0.09339410, 0.00007882, -4.55343205, 19140.30268499, -23.94362959, 0.44441088],
    [0.04838624, -0.00013253, 34.39644051, 3034.74612775, 14.72847983, 0.21252668],
    [0.05386179, -0.00050991, 49.95424423, 1222.49362201, 92.59887831, -0.41897216],
    [0.04725744, -0.00004397, 313.23810451, 428.48202785, 170.95427630, 0.40805281],
    [0.00859048, 0.00005105, -55.12002969, 218.45945325, 44.96476227, -0.32241464],
];

/// Julian day from a Unix timestamp in seconds.
pub fn julian_day(unix_seconds: f64) -> f64 {
    unix_seconds / 86400.0 + 2440587.5
}

fn norm(deg: f64) -> f64 {
    deg.rem_euclid(360.0)
}

/// Heliocentric longitudes (degrees) of the eight planets.
pub fn planet_longitudes(jd: f64) -> [f64; 8] {
    let t = (jd - 2451545.0) / 36525.0;
    ELEMENTS.map(|[e0, e1, l0, l1, w0, w1]| {
        let (e, l, w) = (e0 + e1 * t, l0 + l1 * t, w0 + w1 * t);
        let m = norm(l - w).to_radians();
        // Kepler's equation, M = E - e sin E, by Newton's method.
        let mut ea = m + e * m.sin();
        for _ in 0..8 {
            ea -= (ea - e * ea.sin() - m) / (1.0 - e * ea.cos());
        }
        let nu = 2.0 * ((1.0 + e).sqrt() * (ea / 2.0).sin()).atan2((1.0 - e).sqrt() * (ea / 2.0).cos());
        norm(nu.to_degrees() + w)
    })
}

pub struct Moon {
    /// Geocentric ecliptic longitude, degrees.
    pub longitude: f64,
    /// Lit fraction of the disc, 0 (new) to 1 (full).
    pub illumination: f64,
    /// 0 = new, 0.25 = first quarter, 0.5 = full, 0.75 = last quarter.
    pub age: f64,
    pub phase: &'static str,
}

pub fn moon(jd: f64, earth_longitude: f64) -> Moon {
    let d = jd - 2451545.0;
    let mean_lon = 218.316 + 13.176396 * d;
    let mean_anomaly = (134.963 + 13.064993 * d).to_radians();
    let longitude = norm(mean_lon + 6.289 * mean_anomaly.sin());
    let sun = norm(earth_longitude + 180.0); // the Sun as seen from Earth
    let elongation = norm(longitude - sun);
    let phase = match elongation {
        e if !(22.5..337.5).contains(&e) => "New moon",
        e if e < 67.5 => "Waxing crescent",
        e if e < 112.5 => "First quarter",
        e if e < 157.5 => "Waxing gibbous",
        e if e < 202.5 => "Full moon",
        e if e < 247.5 => "Waning gibbous",
        e if e < 292.5 => "Last quarter",
        _ => "Waning crescent",
    };
    Moon { longitude, illumination: (1.0 - elongation.to_radians().cos()) / 2.0, age: elongation / 360.0, phase }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jd_of(s: &str) -> f64 {
        let ts: jiff::Timestamp = s.parse().unwrap();
        julian_day(ts.as_second() as f64)
    }

    #[test]
    fn earth_matches_the_seasons() {
        // At the March equinox the Sun is at 0°, so Earth (seen from the Sun) is at 180°.
        let l = planet_longitudes(jd_of("2026-03-20T14:46:00Z"))[2];
        assert!((l - 180.0).abs() < 1.0, "earth at March equinox: {l}");
        // June solstice: Sun at 90°, Earth at 270°.
        let l = planet_longitudes(jd_of("2026-06-21T08:24:00Z"))[2];
        assert!((l - 270.0).abs() < 1.0, "earth at June solstice: {l}");
    }

    #[test]
    fn moon_phases_match_known_dates() {
        // Full moon 2026-03-03 11:38 UTC (total lunar eclipse); new moon 2026-03-19 01:23 UTC.
        let jd = jd_of("2026-03-03T11:38:00Z");
        let m = moon(jd, planet_longitudes(jd)[2]);
        assert_eq!(m.phase, "Full moon");
        assert!(m.illumination > 0.97, "{}", m.illumination);
        let jd = jd_of("2026-03-19T01:23:00Z");
        let m = moon(jd, planet_longitudes(jd)[2]);
        assert_eq!(m.phase, "New moon");
        assert!(m.illumination < 0.03, "{}", m.illumination);
    }
}
