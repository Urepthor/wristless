//! The watch-face template language.
//!
//! - `{name}`: a value, optionally with a modifier (`|upper`, `|lower`, `|seg_a`..`|seg_g`,
//!   `|bit0`..`|bit3`) and/or `*number` (multiplies, after the modifier).
//! - `{= expression}`: the result of an expression (see `expr.rs`).
//! - `{if expression}` ... `{elif expression}` ... `{else}` ... `{end}`: conditional blocks, nestable.
//!
//! Anything else in braces (CSS rules, unknown names) is left untouched.

use std::collections::BTreeSet;

use jiff::ZonedDateTime as Zoned;

use crate::expr::Expr;

#[derive(Debug, Clone)]
enum Node {
    Lit(String),
    Tok { name: String, case: Case, mul: Option<f64>, raw: String },
    Expr(Expr),
    If { branches: Vec<(Expr, Vec<Node>)>, otherwise: Vec<Node> },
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
    nodes: Vec<Node>,
}

/// An `{if}` block still being parsed.
struct Open {
    branches: Vec<(Expr, Vec<Node>)>,
    cond: Option<Expr>, // None once we're in the {else} part
    body: Vec<Node>,
    line: usize,
}

fn line_of(src: &str, byte: usize) -> usize {
    src[..byte].matches('\n').count() + 1
}

/// Find the `}` that closes a control tag starting at `from`, skipping over quoted text.
fn closing_brace(s: &str, from: usize) -> Option<usize> {
    let mut quote = None;
    for (i, c) in s[from..].char_indices() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '}') => return Some(from + i),
            _ => {}
        }
    }
    None
}

impl Template {
    pub fn parse(src: &str) -> Result<Self, String> {
        let mut root: Vec<Node> = Vec::new();
        let mut stack: Vec<Open> = Vec::new();
        let mut lit = String::new();
        let mut pos = 0;

        macro_rules! current {
            () => {
                match stack.last_mut() {
                    Some(o) => &mut o.body,
                    None => &mut root,
                }
            };
        }
        macro_rules! flush {
            () => {
                if !lit.is_empty() {
                    let text = std::mem::take(&mut lit);
                    current!().push(Node::Lit(text));
                }
            };
        }

        while let Some(rel) = src[pos..].find('{') {
            let open = pos + rel;
            lit.push_str(&src[pos..open]);
            let rest = &src[open + 1..];
            let line = line_of(src, open);
            let keyword = ["if ", "elif ", "else}", "end}", "="].into_iter().find(|k| rest.starts_with(k));
            if let Some(kw) = keyword {
                let close = closing_brace(src, open + 1)
                    .ok_or(format!("line {line}: '{{{}' is never closed with '}}'", kw.trim_end_matches('}')))?;
                let inner = src[open + 1 + kw.len().min(close - open - 1)..close].trim();
                let parse = |what: &str| Expr::parse(inner).map_err(|e| format!("line {line}: in {{{what} …}}: {e}"));
                flush!();
                match kw {
                    "=" => {
                        let e = parse("=")?;
                        current!().push(Node::Expr(e));
                    }
                    "if " => {
                        let cond = parse("if")?;
                        stack.push(Open { branches: Vec::new(), cond: Some(cond), body: Vec::new(), line });
                    }
                    "elif " => {
                        let cond = parse("elif")?;
                        let o = stack.last_mut().ok_or(format!("line {line}: {{elif}} without an {{if}}"))?;
                        let prev = o.cond.take().ok_or(format!("line {line}: {{elif}} after {{else}}"))?;
                        o.branches.push((prev, std::mem::take(&mut o.body)));
                        o.cond = Some(cond);
                    }
                    "else}" => {
                        let o = stack.last_mut().ok_or(format!("line {line}: {{else}} without an {{if}}"))?;
                        let prev = o.cond.take().ok_or(format!("line {line}: two {{else}}s in one {{if}}"))?;
                        o.branches.push((prev, std::mem::take(&mut o.body)));
                    }
                    _ => {
                        let mut o = stack.pop().ok_or(format!("line {line}: {{end}} without an {{if}}"))?;
                        let otherwise = match o.cond.take() {
                            Some(cond) => {
                                o.branches.push((cond, std::mem::take(&mut o.body)));
                                Vec::new()
                            }
                            None => std::mem::take(&mut o.body),
                        };
                        current!().push(Node::If { branches: o.branches, otherwise });
                    }
                }
                pos = close + 1;
                continue;
            }
            match rest.find('}').filter(|&c| c <= 64).and_then(|c| parse_token(&rest[..c]).map(|t| (c, t))) {
                Some((close, (name, case, mul))) => {
                    flush!();
                    current!().push(Node::Tok { name, case, mul, raw: src[open..open + close + 2].to_string() });
                    pos = open + close + 2;
                }
                None => {
                    lit.push('{');
                    pos = open + 1;
                }
            }
        }
        lit.push_str(&src[pos..]);
        flush!();
        if let Some(o) = stack.last() {
            return Err(format!("line {}: this {{if}} has no matching {{end}}", o.line));
        }
        Ok(Template { nodes: root })
    }

    /// All names this template reads: placeholders, and variables used in expressions.
    pub fn names(&self) -> BTreeSet<&str> {
        fn walk<'a>(nodes: &'a [Node], out: &mut Vec<&'a str>) {
            for n in nodes {
                match n {
                    Node::Tok { name, .. } => out.push(name),
                    Node::Expr(e) => e.idents(out),
                    Node::If { branches, otherwise } => {
                        for (c, body) in branches {
                            c.idents(out);
                            walk(body, out);
                        }
                        walk(otherwise, out);
                    }
                    Node::Lit(_) => {}
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.nodes, &mut out);
        out.into_iter().collect()
    }

    pub fn uses(&self, name: &str) -> bool {
        self.names().contains(name)
    }

    /// Fill in the template. Unknown `{name}` placeholders are kept verbatim; unknown names inside
    /// expressions are errors. Values are XML-escaped so they can never break the SVG.
    pub fn render(&self, lookup: &dyn Fn(&str) -> Option<String>, now: &Zoned, out: &mut String) -> Result<(), String> {
        out.clear();
        render_nodes(&self.nodes, lookup, now, out)
    }
}

fn render_nodes(nodes: &[Node], lookup: &dyn Fn(&str) -> Option<String>, now: &Zoned, out: &mut String) -> Result<(), String> {
    for node in nodes {
        match node {
            Node::Lit(s) => out.push_str(s),
            Node::Expr(e) => escape_into(&e.eval(lookup, now)?.to_text(), out),
            Node::If { branches, otherwise } => {
                let mut chosen = otherwise;
                for (cond, body) in branches {
                    if cond.eval(lookup, now)?.truthy() {
                        chosen = body;
                        break;
                    }
                }
                render_nodes(chosen, lookup, now, out)?;
            }
            Node::Tok { name, case, mul, raw } => match lookup(name) {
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
    Ok(())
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

    fn vars(n: &str) -> Option<String> {
        match n {
            "a" => Some("Sat".into()),
            "f" => Some("0.5".into()),
            "x" => Some("<&>".into()),
            "hour" => Some("14".into()),
            "d" => Some("7".into()),
            "n" => Some("5".into()),
            _ => None,
        }
    }

    fn run(src: &str) -> String {
        let now: Zoned = "2026-11-25T14:00:00[UTC]".parse().unwrap();
        let mut out = String::new();
        match Template::parse(src).and_then(|t| t.render(&vars, &now, &mut out)) {
            Ok(()) => out,
            Err(e) => format!("ERR {e}"),
        }
    }

    #[test]
    fn substitutes_and_modifies() {
        assert_eq!(run("{a} {a|upper} {a|lower}"), "Sat SAT sat");
        assert_eq!(run("{f*100}"), "50");
        assert_eq!(run("{f*603.2}"), "301.6");
    }

    #[test]
    fn leaves_unknown_and_css_alone() {
        assert_eq!(run("{nope} .c{fill:red} {} {a|weird} @media{x{y:1}}"), "{nope} .c{fill:red} {} {a|weird} @media{x{y:1}}");
    }

    #[test]
    fn segments_and_bits() {
        assert_eq!(
            run("{d|seg_a}{d|seg_b}{d|seg_c}{d|seg_d}{d|seg_e}{d|seg_f}{d|seg_g} {n|bit0}{n|bit1}{n|bit2}{n|bit3} {d|seg_g*0.5}"),
            "1110000 1010 0"
        );
        assert!(Template::parse("{d|seg_z}").unwrap().names().is_empty());
    }

    #[test]
    fn escapes_values() {
        assert_eq!(run("<t>{x}</t>"), "<t>&lt;&amp;&gt;</t>");
        assert_eq!(run("<t>{= x + '\"'}</t>"), "<t>&lt;&amp;&gt;&quot;</t>");
    }

    #[test]
    fn conditionals_and_expressions() {
        assert_eq!(run("{if hour < 12}AM{else}PM{end}"), "PM");
        assert_eq!(run("{if hour < 6}night{elif hour < 18}day{else}evening{end}"), "day");
        assert_eq!(run("{if hour > 20}late{end}!"), "!");
        assert_eq!(run("{if hour > 6}{if a == 'Sat'}weekend day{end}{end}"), "weekend day");
        assert_eq!(run("<circle cx=\"{= 20 + f * 100}\" fill=\"{= hour >= 18 ? '#000' : '#fff'}\"/>"), "<circle cx=\"70\" fill=\"#fff\"/>");
        assert_eq!(run("{= 'curly } brace'}"), "curly } brace");
    }

    #[test]
    fn helpful_errors() {
        assert_eq!(run("a\n{if hour < 12}x"), "ERR line 2: this {if} has no matching {end}");
        assert_eq!(run("{end}"), "ERR line 1: {end} without an {if}");
        assert_eq!(run("{if hour < 1}a{else}b{else}c{end}"), "ERR line 1: two {else}s in one {if}");
        assert_eq!(run("{= nope * 2}"), "ERR unknown name \"nope\"");
        assert!(run("{if hour = 3}x{end}").starts_with("ERR line 1: in {if …}: use =="));
    }
}
