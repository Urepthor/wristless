//! The tiny `{placeholder}` language used by watch faces.
//!
//! Syntax: `{name}`, optionally followed by a modifier (`|upper`, `|lower`, `|seg_a`..`|seg_g`,
//! `|bit0`..`|bit3`) and/or `*number` (multiplies a numeric value, after the modifier). Anything that doesn't match is left untouched,
//! so CSS blocks and other braces in an SVG are safe.

use std::collections::BTreeSet;

#[derive(Debug, Clone)]
enum Seg {
    Lit(String),
    Tok { name: String, case: Case, mul: Option<f64>, raw: String },
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Case {
    Keep,
    Upper,
    Lower,
    /// 1 if this 7-segment segment (0 = a .. 6 = g) is lit for the digit, else 0.
    Seg(u8),
    /// Bit n (0 = least significant) of the number.
    Bit(u8),
}

#[derive(Debug, Clone)]
pub struct Template {
    segs: Vec<Seg>,
}

impl Template {
    pub fn parse(src: &str) -> Self {
        let mut segs = Vec::new();
        let mut lit = String::new();
        let mut rest = src;
        while let Some(open) = rest.find('{') {
            lit.push_str(&rest[..open]);
            let after = &rest[open + 1..];
            match after.find('}').filter(|&close| close <= 64).and_then(|close| parse_token(&after[..close]).map(|t| (close, t))) {
                Some((close, (name, case, mul))) => {
                    if !lit.is_empty() {
                        segs.push(Seg::Lit(std::mem::take(&mut lit)));
                    }
                    segs.push(Seg::Tok { name, case, mul, raw: rest[open..open + close + 2].to_string() });
                    rest = &after[close + 1..];
                }
                None => {
                    lit.push('{');
                    rest = after;
                }
            }
        }
        lit.push_str(rest);
        if !lit.is_empty() {
            segs.push(Seg::Lit(lit));
        }
        Template { segs }
    }

    /// All placeholder names used by this template.
    pub fn names(&self) -> BTreeSet<&str> {
        self.segs.iter().filter_map(|s| if let Seg::Tok { name, .. } = s { Some(name.as_str()) } else { None }).collect()
    }

    pub fn uses(&self, name: &str) -> bool {
        self.segs.iter().any(|s| matches!(s, Seg::Tok { name: n, .. } if n == name))
    }

    /// Fill in the template. Unknown placeholders are kept verbatim.
    /// Values are XML-escaped so they can never break the SVG.
    pub fn render(&self, lookup: impl Fn(&str) -> Option<String>, out: &mut String) {
        out.clear();
        for seg in &self.segs {
            match seg {
                Seg::Lit(s) => out.push_str(s),
                Seg::Tok { name, case, mul, raw } => match lookup(name) {
                    None => out.push_str(raw),
                    Some(mut v) => {
                        match case {
                            Case::Upper => v = v.to_uppercase(),
                            Case::Lower => v = v.to_lowercase(),
                            Case::Seg(s) => v = segment_lit(&v, *s).to_string(),
                            Case::Bit(b) => v = (v.trim().parse::<u64>().unwrap_or(0) >> b & 1).to_string(),
                            Case::Keep => {}
                        }
                        if let Some(m) = mul {
                            v = fmt_num(v.trim().parse::<f64>().unwrap_or(0.0) * m);
                        }
                        escape_into(&v, out);
                    }
                },
            }
        }
    }
}

fn parse_token(s: &str) -> Option<(String, Case, Option<f64>)> {
    let (s, mul) = match s.split_once('*') {
        Some((a, b)) => (a, Some(b.parse::<f64>().ok().filter(|v| v.is_finite())?)),
        None => (s, None),
    };
    let (name, case) = match s.split_once('|') {
        Some((n, "upper")) => (n, Case::Upper),
        Some((n, "lower")) => (n, Case::Lower),
        Some((n, m)) => match (m.strip_prefix("seg_"), m.strip_prefix("bit")) {
            (Some(s), _) if s.len() == 1 && ("a"..="g").contains(&s) => (n, Case::Seg(s.as_bytes()[0] - b'a')),
            (_, Some(b)) => (n, Case::Bit(b.parse::<u8>().ok().filter(|b| *b < 32)?)),
            _ => return None,
        },
        None => (s, Case::Keep),
    };
    let valid = !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    valid.then(|| (name.to_string(), case, mul))
}

/// Classic 7-segment layout: a = top, b = top right, c = bottom right, d = bottom, e = bottom left,
/// f = top left, g = middle. Anything that isn't a digit is blank.
fn segment_lit(v: &str, segment: u8) -> u8 {
    const DIGITS: [u8; 10] = [0x3f, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 0x07, 0x7f, 0x6f];
    match v.trim().chars().next().and_then(|c| c.to_digit(10)) {
        Some(d) => DIGITS[d as usize] >> segment & 1,
        None => 0,
    }
}

pub fn fmt_num(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.to_string() }
}

fn escape_into(v: &str, out: &mut String) {
    for c in v.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(src: &str) -> String {
        let t = Template::parse(src);
        let mut out = String::new();
        t.render(
            |n| match n {
                "a" => Some("Sat".into()),
                "f" => Some("0.5".into()),
                "x" => Some("<&>".into()),
                _ => None,
            },
            &mut out,
        );
        out
    }

    #[test]
    fn substitutes_and_modifies() {
        assert_eq!(run("{a} {a|upper} {a|lower}"), "Sat SAT sat");
        assert_eq!(run("{f*100}"), "50");
        assert_eq!(run("{f*603.2}"), "301.6");
    }

    #[test]
    fn leaves_unknown_and_css_alone() {
        assert_eq!(run("{nope} .c{fill:red} {} {a|weird}"), "{nope} .c{fill:red} {} {a|weird}");
    }

    #[test]
    fn segments_and_bits() {
        let t = Template::parse(
            "{d|seg_a}{d|seg_b}{d|seg_c}{d|seg_d}{d|seg_e}{d|seg_f}{d|seg_g} {n|bit0}{n|bit1}{n|bit2}{n|bit3} {d|seg_g*0.5}",
        );
        let mut out = String::new();
        t.render(
            |k| match k {
                "d" => Some("7".into()),
                "n" => Some("5".into()),
                _ => None,
            },
            &mut out,
        );
        assert_eq!(out, "1110000 1010 0");
        t.render(
            |k| match k {
                "d" => Some("8".into()),
                "n" => Some("10".into()),
                _ => None,
            },
            &mut out,
        );
        assert_eq!(out, "1111111 0101 0.5");
        assert!(Template::parse("{d|seg_z}").names().is_empty());
    }

    #[test]
    fn escapes_values() {
        assert_eq!(run("<t>{x}</t>"), "<t>&lt;&amp;&gt;</t>");
    }
}
