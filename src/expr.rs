//! A tiny, safe expression language for watch faces: numbers, strings, variables, arithmetic,
//! comparisons, `and`/`or`/`not`, `cond ? a : b`, and a fixed set of functions. No loops, no
//! assignments, no access to anything outside the values Wristless provides.

use jiff::ZonedDateTime as Zoned;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Num(f64),
    Str(String),
}

impl Value {
    /// Text values that look like numbers ("07", "0.5") become numbers, so `hour < 12` just works.
    pub fn from_text(s: &str) -> Value {
        let t = s.trim();
        let numeric = t.starts_with(|c: char| c.is_ascii_digit() || c == '-' || c == '.') && !t.contains(|c: char| c.is_alphabetic());
        match t.parse::<f64>() {
            Ok(n) if numeric => Value::Num(n),
            _ => Value::Str(s.to_string()),
        }
    }

    pub fn truthy(&self) -> bool {
        match self {
            Value::Num(n) => *n != 0.0 && !n.is_nan(),
            Value::Str(s) => !s.is_empty() && s != "false",
        }
    }

    fn num(&self, what: &str) -> Result<f64, String> {
        match self {
            Value::Num(n) => Ok(*n),
            Value::Str(s) => Err(format!("{what} needs a number, got \"{s}\"")),
        }
    }

    pub fn to_text(&self) -> String {
        match self {
            Value::Num(n) => {
                let s = format!("{n:.6}");
                let s = s.trim_end_matches('0').trim_end_matches('.');
                if s == "-0" { "0".into() } else { s.to_string() }
            }
            Value::Str(s) => s.clone(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Expr {
    Num(f64),
    Str(String),
    Var(String),
    Not(Box<Expr>),
    Neg(Box<Expr>),
    Bin(Op, Box<Expr>, Box<Expr>),
    Cond(Box<Expr>, Box<Expr>, Box<Expr>),
    Call(String, Vec<Expr>),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Op {
    Or,
    And,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Add,
    Sub,
    Mul,
    Div,
    Rem,
}

pub const FUNCTIONS: &[(&str, &str)] = &[
    ("min(a, b, ...)", "smallest number"),
    ("max(a, b, ...)", "largest number"),
    ("abs(x)", "absolute value"),
    ("floor(x) / ceil(x)", "round down / up"),
    ("round(x) / round(x, decimals)", "round to the nearest"),
    ("clamp(x, lo, hi)", "keep x between lo and hi"),
    ("sqrt(x) / pow(x, y)", "square root / power"),
    ("sin(deg) / cos(deg)", "trigonometry, in degrees"),
    ("between(x, lo, hi)", "1 if lo <= x < hi, else 0"),
    ("mix(a, b, t)", "blend from a (t=0) to b (t=1); works for numbers and #rrggbb colors"),
    ("pick(i, a, b, c, ...)", "the i-th item (counting from 0, wraps around), e.g. pick(doy, ...) changes daily"),
    ("pad(x, width)", "zero-pad a number: pad(7, 2) = \"07\""),
    ("fixed(x, decimals)", "number as text with exactly that many decimals"),
    ("upper(s) / lower(s)", "change case"),
    ("until(when)", "seconds until a moment: \"2026-12-25\", \"2026-12-25 18:30\", or the next \"12-25\", \"18:00\", \"fri 17:00\""),
    ("since(date)", "seconds since a date: \"2019-06-01\" or \"2019-06-01 14:00\""),
    ("duration(seconds)", "\"2d 6h 12m\""),
    ("duration_long(seconds)", "\"2 days 6 hours\""),
];

// ---------------------------------------------------------------- parsing

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Str(String),
    Ident(String),
    Sym(&'static str),
}

fn lex(src: &str) -> Result<Vec<Tok>, String> {
    let mut out = Vec::new();
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() || (c == '.' && chars.get(i + 1).is_some_and(|d| d.is_ascii_digit())) {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            let s: String = chars[start..i].iter().collect();
            out.push(Tok::Num(s.parse().map_err(|_| format!("bad number \"{s}\""))?));
        } else if c == '"' || c == '\'' {
            let mut s = String::new();
            i += 1;
            loop {
                match chars.get(i) {
                    None => return Err("text in quotes is missing its closing quote".into()),
                    Some(&q) if q == c => break,
                    Some('\\') => {
                        i += 1;
                        match chars.get(i) {
                            Some('n') => s.push('\n'),
                            Some(&e) => s.push(e),
                            None => return Err("text ends with a backslash".into()),
                        }
                    }
                    Some(&ch) => s.push(ch),
                }
                i += 1;
            }
            i += 1;
            out.push(Tok::Str(s));
        } else if c.is_alphabetic() || c == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            out.push(match word.as_str() {
                "and" => Tok::Sym("&&"),
                "or" => Tok::Sym("||"),
                "not" => Tok::Sym("!"),
                "true" => Tok::Num(1.0),
                "false" => Tok::Num(0.0),
                _ => Tok::Ident(word),
            });
        } else {
            let two: String = chars[i..(i + 2).min(chars.len())].iter().collect();
            let sym = ["&&", "||", "==", "!=", "<=", ">="].into_iter().find(|s| *s == two);
            match sym {
                Some(s) => {
                    out.push(Tok::Sym(s));
                    i += 2;
                }
                None => {
                    let s = match c {
                        '+' => "+",
                        '-' => "-",
                        '*' => "*",
                        '/' => "/",
                        '%' => "%",
                        '<' => "<",
                        '>' => ">",
                        '!' => "!",
                        '?' => "?",
                        ':' => ":",
                        '(' => "(",
                        ')' => ")",
                        ',' => ",",
                        '=' => return Err("use == to compare (a single = isn't allowed)".into()),
                        other => return Err(format!("unexpected character '{other}'")),
                    };
                    out.push(Tok::Sym(s));
                    i += 1;
                }
            }
        }
    }
    Ok(out)
}

struct Parser {
    toks: Vec<Tok>,
    pos: usize,
    depth: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn eat(&mut self, sym: &str) -> bool {
        if self.peek()
            == Some(&Tok::Sym(match sym {
                "?" => "?",
                ":" => ":",
                ")" => ")",
                "," => ",",
                _ => return false,
            }))
        {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expr(&mut self) -> Result<Expr, String> {
        self.depth += 1;
        if self.depth > 64 {
            return Err("expression is nested too deeply".into());
        }
        let cond = self.binary(0)?;
        let result = if self.eat("?") {
            let a = self.expr()?;
            if !self.eat(":") {
                return Err("expected ':' in 'condition ? a : b'".into());
            }
            let b = self.expr()?;
            Expr::Cond(Box::new(cond), Box::new(a), Box::new(b))
        } else {
            cond
        };
        self.depth -= 1;
        Ok(result)
    }

    fn binary(&mut self, min_prec: u8) -> Result<Expr, String> {
        let mut lhs = self.unary()?;
        loop {
            let (op, prec) = match self.peek() {
                Some(Tok::Sym("||")) => (Op::Or, 1),
                Some(Tok::Sym("&&")) => (Op::And, 2),
                Some(Tok::Sym("==")) => (Op::Eq, 3),
                Some(Tok::Sym("!=")) => (Op::Ne, 3),
                Some(Tok::Sym("<")) => (Op::Lt, 4),
                Some(Tok::Sym("<=")) => (Op::Le, 4),
                Some(Tok::Sym(">")) => (Op::Gt, 4),
                Some(Tok::Sym(">=")) => (Op::Ge, 4),
                Some(Tok::Sym("+")) => (Op::Add, 5),
                Some(Tok::Sym("-")) => (Op::Sub, 5),
                Some(Tok::Sym("*")) => (Op::Mul, 6),
                Some(Tok::Sym("/")) => (Op::Div, 6),
                Some(Tok::Sym("%")) => (Op::Rem, 6),
                _ => break,
            };
            if prec < min_prec {
                break;
            }
            self.pos += 1;
            let rhs = self.binary(prec + 1)?;
            lhs = Expr::Bin(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn unary(&mut self) -> Result<Expr, String> {
        match self.peek().cloned() {
            Some(Tok::Sym("!")) => {
                self.pos += 1;
                Ok(Expr::Not(Box::new(self.unary()?)))
            }
            Some(Tok::Sym("-")) => {
                self.pos += 1;
                Ok(Expr::Neg(Box::new(self.unary()?)))
            }
            Some(Tok::Sym("+")) => {
                self.pos += 1;
                self.unary()
            }
            _ => self.atom(),
        }
    }

    fn atom(&mut self) -> Result<Expr, String> {
        let tok = self.peek().cloned().ok_or("the expression ends too early")?;
        self.pos += 1;
        match tok {
            Tok::Num(n) => Ok(Expr::Num(n)),
            Tok::Str(s) => Ok(Expr::Str(s)),
            Tok::Ident(name) => {
                if self.peek() == Some(&Tok::Sym("(")) {
                    self.pos += 1;
                    let mut args = Vec::new();
                    if !self.eat(")") {
                        loop {
                            args.push(self.expr()?);
                            if self.eat(")") {
                                break;
                            }
                            if !self.eat(",") {
                                return Err(format!("expected ',' or ')' in {name}(...)"));
                            }
                        }
                    }
                    Ok(Expr::Call(name, args))
                } else {
                    Ok(Expr::Var(name))
                }
            }
            Tok::Sym("(") => {
                let e = self.expr()?;
                if !self.eat(")") {
                    return Err("missing ')'".into());
                }
                Ok(e)
            }
            Tok::Sym(s) => Err(format!("unexpected '{s}'")),
        }
    }
}

impl Expr {
    pub fn parse(src: &str) -> Result<Expr, String> {
        let mut p = Parser { toks: lex(src)?, pos: 0, depth: 0 };
        if p.toks.is_empty() {
            return Err("empty expression".into());
        }
        let e = p.expr()?;
        match p.peek() {
            None => Ok(e),
            Some(t) => Err(format!("unexpected {} after the end of the expression", describe(t))),
        }
    }

    /// Every variable name this expression reads.
    pub fn idents<'a>(&'a self, out: &mut Vec<&'a str>) {
        match self {
            Expr::Var(n) => out.push(n),
            Expr::Not(e) | Expr::Neg(e) => e.idents(out),
            Expr::Bin(_, a, b) => {
                a.idents(out);
                b.idents(out);
            }
            Expr::Cond(c, a, b) => {
                c.idents(out);
                a.idents(out);
                b.idents(out);
            }
            Expr::Call(_, args) => args.iter().for_each(|a| a.idents(out)),
            Expr::Num(_) | Expr::Str(_) => {}
        }
    }

    pub fn eval(&self, vars: &dyn Fn(&str) -> Option<String>, now: &Zoned) -> Result<Value, String> {
        Ok(match self {
            Expr::Num(n) => Value::Num(*n),
            Expr::Str(s) => Value::Str(s.clone()),
            Expr::Var(name) => Value::from_text(&vars(name).ok_or_else(|| format!("unknown name \"{name}\""))?),
            Expr::Not(e) => Value::Num(!e.eval(vars, now)?.truthy() as u8 as f64),
            Expr::Neg(e) => Value::Num(-e.eval(vars, now)?.num("'-'")?),
            Expr::Cond(c, a, b) => {
                if c.eval(vars, now)?.truthy() {
                    a.eval(vars, now)?
                } else {
                    b.eval(vars, now)?
                }
            }
            Expr::Bin(Op::And, a, b) => Value::Num((a.eval(vars, now)?.truthy() && b.eval(vars, now)?.truthy()) as u8 as f64),
            Expr::Bin(Op::Or, a, b) => Value::Num((a.eval(vars, now)?.truthy() || b.eval(vars, now)?.truthy()) as u8 as f64),
            Expr::Bin(op, a, b) => binary(*op, a.eval(vars, now)?, b.eval(vars, now)?)?,
            Expr::Call(name, args) => {
                let vals = args.iter().map(|a| a.eval(vars, now)).collect::<Result<Vec<_>, _>>()?;
                call(name, &vals, now)?
            }
        })
    }
}

fn describe(t: &Tok) -> String {
    match t {
        Tok::Num(n) => format!("number {n}"),
        Tok::Str(s) => format!("text \"{s}\""),
        Tok::Ident(s) => format!("\"{s}\""),
        Tok::Sym(s) => format!("'{s}'"),
    }
}

// ---------------------------------------------------------------- evaluation

fn binary(op: Op, a: Value, b: Value) -> Result<Value, String> {
    use Value::{Num, Str};
    let cmp = |a: &Value, b: &Value| -> std::cmp::Ordering {
        match (a, b) {
            (Num(x), Num(y)) => x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal),
            _ => a.to_text().cmp(&b.to_text()),
        }
    };
    let bool_ = |v: bool| Num(v as u8 as f64);
    Ok(match op {
        Op::Eq => bool_(cmp(&a, &b).is_eq()),
        Op::Ne => bool_(!cmp(&a, &b).is_eq()),
        Op::Lt => bool_(cmp(&a, &b).is_lt()),
        Op::Le => bool_(cmp(&a, &b).is_le()),
        Op::Gt => bool_(cmp(&a, &b).is_gt()),
        Op::Ge => bool_(cmp(&a, &b).is_ge()),
        Op::Add => match (&a, &b) {
            (Num(x), Num(y)) => Num(x + y),
            _ => Str(a.to_text() + &b.to_text()), // "+" joins text
        },
        Op::Sub => Num(a.num("'-'")? - b.num("'-'")?),
        Op::Mul => Num(a.num("'*'")? * b.num("'*'")?),
        Op::Div => {
            let d = b.num("'/'")?;
            Num(if d == 0.0 { 0.0 } else { a.num("'/'")? / d })
        }
        Op::Rem => {
            let d = b.num("'%'")?;
            Num(if d == 0.0 { 0.0 } else { a.num("'%'")?.rem_euclid(d) })
        }
        Op::And | Op::Or => unreachable!("handled with short-circuiting"),
    })
}

fn call(name: &str, args: &[Value], now: &Zoned) -> Result<Value, String> {
    use Value::{Num, Str};
    let n = |i: usize| -> Result<f64, String> { args.get(i).ok_or(format!("{name}() needs more arguments"))?.num(&format!("{name}()")) };
    let s = |i: usize| -> Result<String, String> { Ok(args.get(i).ok_or(format!("{name}() needs more arguments"))?.to_text()) };
    let want = |count: usize| if args.len() < count { Err(format!("{name}() needs {count} argument(s)")) } else { Ok(()) };
    Ok(match name {
        "min" | "max" => {
            want(1)?;
            let mut v = n(0)?;
            for i in 1..args.len() {
                v = if name == "min" { v.min(n(i)?) } else { v.max(n(i)?) };
            }
            Num(v)
        }
        "abs" => Num(n(0)?.abs()),
        "floor" => Num(n(0)?.floor()),
        "ceil" => Num(n(0)?.ceil()),
        "round" => {
            let f = 10f64.powi(if args.len() > 1 { n(1)?.clamp(0.0, 9.0) as i32 } else { 0 });
            Num((n(0)? * f).round() / f)
        }
        "clamp" => Num(n(0)?.max(n(1)?).min(n(2)?)),
        "sqrt" => Num(n(0)?.max(0.0).sqrt()),
        "pow" => Num(n(0)?.powf(n(1)?)),
        "sin" => Num(n(0)?.to_radians().sin()),
        "cos" => Num(n(0)?.to_radians().cos()),
        "between" => Num((n(0)? >= n(1)? && n(0)? < n(2)?) as u8 as f64),
        "mix" => {
            want(3)?;
            let t = n(2)?.clamp(0.0, 1.0);
            match (&args[0], &args[1]) {
                (Num(a), Num(b)) => Num(a + (b - a) * t),
                (a, b) => {
                    let (ca, cb) = (color(&a.to_text())?, color(&b.to_text())?);
                    let c: Vec<u8> = (0..3).map(|i| (ca[i] as f64 + (cb[i] as f64 - ca[i] as f64) * t).round() as u8).collect();
                    Str(format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]))
                }
            }
        }
        "pick" => {
            want(2)?;
            let i = (n(0)?.floor() as i64).rem_euclid(args.len() as i64 - 1) as usize;
            args[i + 1].clone()
        }
        "pad" => Str(format!("{:0width$}", n(0)?.round() as i64, width = n(1)?.clamp(0.0, 20.0) as usize)),
        "fixed" => Str(format!("{:.*}", n(1)?.clamp(0.0, 9.0) as usize, n(0)?)),
        "upper" => Str(s(0)?.to_uppercase()),
        "lower" => Str(s(0)?.to_lowercase()),
        "until" => Num(until(&s(0)?, now)?),
        "since" => Num(-absolute(&s(0)?, now)
            .ok_or_else(|| format!("since() needs a full date like \"2019-06-01\", got \"{}\"", s(0).unwrap_or_default()))??),
        "duration" => Str(duration(n(0)?, false)),
        "duration_long" => Str(duration(n(0)?, true)),
        other => return Err(format!("unknown function \"{other}()\"")),
    })
}

fn color(s: &str) -> Result<[u8; 3], String> {
    let h = s.trim().trim_start_matches('#');
    let p = |i: usize, len: usize| u8::from_str_radix(&h[i..i + len], 16).map(|v| if len == 1 { v * 17 } else { v });
    let rgb = match h.len() {
        3 => (p(0, 1), p(1, 1), p(2, 1)),
        6 | 8 => (p(0, 2), p(2, 2), p(4, 2)),
        _ => return Err(format!("mix() needs numbers or #rrggbb colors, got \"{s}\"")),
    };
    match rgb {
        (Ok(r), Ok(g), Ok(b)) => Ok([r, g, b]),
        _ => Err(format!("\"{s}\" isn't a #rrggbb color")),
    }
}

/// "2d 6h 12m" or "2 days 6 hours". Negative values count as zero.
pub fn duration(secs: f64, long: bool) -> String {
    let s = secs.max(0.0).floor() as u64;
    let parts = [(s / 86400, "d", "day"), (s % 86400 / 3600, "h", "hour"), (s % 3600 / 60, "m", "minute"), (s % 60, "s", "second")];
    let first = parts.iter().position(|p| p.0 > 0).unwrap_or(3);
    if long {
        parts[first..]
            .iter()
            .take(2)
            .filter(|p| p.0 > 0 || first == 3)
            .map(|(v, _, w)| format!("{v} {w}{}", if *v == 1 { "" } else { "s" }))
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        // Show seconds only when less than a minute is left.
        let end = if first == 3 { 4 } else { 3 };
        parts[first..end].iter().map(|(v, u, _)| format!("{v}{u}")).collect::<Vec<_>>().join(" ")
    }
}

/// Seconds from now until a full date/time, if `spec` is one.
fn absolute(spec: &str, now: &Zoned) -> Option<Result<f64, String>> {
    let spec = spec.trim();
    let dt = spec
        .parse::<jiff::civil::DateTime>()
        .ok()
        .or_else(|| spec.replacen(' ', "T", 1).parse::<jiff::civil::DateTime>().ok())
        .or_else(|| spec.parse::<jiff::civil::Date>().ok().map(|d| d.at(0, 0, 0, 0)))?;
    Some(
        dt.to_zoned_datetime(now.time_zone().clone())
            .map(|t| (t.timestamp().as_second() - now.timestamp().as_second()) as f64)
            .map_err(|e| e.to_string()),
    )
}

/// Seconds until `spec`: a full date ("2026-12-25", "2026-12-25 18:30"), or the next yearly ("12-25"),
/// daily ("18:00") or weekly ("fri", "fri 17:00") occurrence.
pub fn until(spec: &str, now: &Zoned) -> Result<f64, String> {
    if let Some(r) = absolute(spec, now) {
        return r;
    }
    let spec = spec.trim().to_lowercase();
    let secs = |t: &Zoned| (t.timestamp().as_second() - now.timestamp().as_second()) as f64;
    let at = |d: jiff::civil::Date, time: jiff::civil::Time| {
        d.to_datetime(time).to_zoned_datetime(now.time_zone().clone()).map_err(|e| e.to_string())
    };
    let today = now.date();
    let mut words = spec.split_whitespace();
    let first = words.next().ok_or("until() needs a date or time")?;
    let parse_time = |s: &str| -> Result<jiff::civil::Time, String> {
        let s = if s.matches(':').count() == 1 { format!("{s}:00") } else { s.to_string() };
        s.parse::<jiff::civil::Time>().map_err(|_| format!("\"{s}\" isn't a time like 17:00"))
    };
    // Weekly: "fri" or "fri 17:00".
    let days = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];
    if let Some(wd) = days.iter().position(|d| first.starts_with(d) && first.len() >= 3) {
        let time = match words.next() {
            Some(t) => parse_time(t)?,
            None => jiff::civil::Time::midnight(),
        };
        let now_wd = now.weekday().to_monday_zero_offset() as i64;
        for add in 0..=7 {
            let d = today.checked_add(jiff::Span::new().days((wd as i64 - now_wd).rem_euclid(7) + add)).map_err(|e| e.to_string())?;
            let t = at(d, time)?;
            if secs(&t) > 0.0 {
                return Ok(secs(&t));
            }
        }
    }
    // Daily: "18:00".
    if first.contains(':') {
        let time = parse_time(first)?;
        for add in 0..2 {
            let t = at(today.checked_add(jiff::Span::new().days(add)).map_err(|e| e.to_string())?, time)?;
            if secs(&t) > 0.0 {
                return Ok(secs(&t));
            }
        }
    }
    // Yearly: "12-25".
    if let Some((m, d)) = first.split_once('-')
        && let (Ok(m), Ok(d)) = (m.parse::<i8>(), d.parse::<i8>())
    {
        for y in today.year()..today.year() + 8 {
            if let Ok(date) = jiff::civil::Date::new(y, m, d) {
                let t = at(date, jiff::civil::Time::midnight())?;
                if secs(&t) > 0.0 {
                    return Ok(secs(&t));
                }
            }
        }
    }
    Err(format!("until() doesn't understand \"{spec}\" (try \"2026-12-25\", \"12-25\", \"18:00\" or \"fri 17:00\")"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now() -> Zoned {
        "2026-11-25T17:48:00[UTC]".parse().unwrap() // a Wednesday
    }

    fn ev(src: &str) -> String {
        let vars = |n: &str| match n {
            "hour" => Some("07".to_string()),
            "name" => Some("Ada".to_string()),
            _ => None,
        };
        Expr::parse(src).and_then(|e| e.eval(&vars, &now())).map(|v| v.to_text()).unwrap_or_else(|e| format!("ERR {e}"))
    }

    #[test]
    fn arithmetic_logic_and_text() {
        assert_eq!(ev("1 + 2 * 3"), "7");
        assert_eq!(ev("(1 + 2) * 3"), "9");
        assert_eq!(ev("hour < 12 ? 'morning' : 'afternoon'"), "morning");
        assert_eq!(ev("hour >= 6 and hour < 18"), "1");
        assert_eq!(ev("not (hour == 7)"), "0");
        assert_eq!(ev("'Hi ' + name + '!'"), "Hi Ada!");
        assert_eq!(ev("hour < 6 ? 'a' : hour < 9 ? 'b' : 'c'"), "b");
        assert_eq!(ev("-hour % 5"), "3");
        assert_eq!(ev("10 / 0"), "0");
    }

    #[test]
    fn functions() {
        assert_eq!(ev("mix('#000000', '#ffffff', 0.5)"), "#808080");
        assert_eq!(ev("mix(10, 20, 0.25)"), "12.5");
        assert_eq!(ev("pick(4, 'a', 'b', 'c')"), "b");
        assert_eq!(ev("pad(7, 2) + ':' + fixed(3.14159, 2)"), "07:3.14");
        assert_eq!(ev("round(2.567, 1) + clamp(15, 0, 10) + max(1, 4, 2)"), "16.6");
        assert_eq!(ev("between(hour, 6, 18)"), "1");
        assert_eq!(ev("round(sin(90) + cos(0))"), "2");
    }

    #[test]
    fn countdowns() {
        assert_eq!(ev("duration(until('sat'))"), "2d 6h 12m");
        assert_eq!(ev("duration(until('fri 17:00'))"), "1d 23h 12m");
        assert_eq!(ev("duration(until('18:00'))"), "12m");
        assert_eq!(ev("duration(until('17:00'))"), "23h 12m");
        assert_eq!(ev("duration_long(until('12-25'))"), "29 days 6 hours");
        assert_eq!(ev("duration(until('2026-11-25 17:48:30'))"), "30s");
        assert_eq!(ev("floor(since('2026-11-20') / 86400)"), "5");
        assert_eq!(ev("duration(until('2020-01-01'))"), "0s");
    }

    #[test]
    fn helpful_errors() {
        assert_eq!(ev("nope + 1"), "ERR unknown name \"nope\"");
        assert_eq!(ev("hour = 7"), "ERR use == to compare (a single = isn't allowed)");
        assert_eq!(ev("frobnicate(1)"), "ERR unknown function \"frobnicate()\"");
        assert!(ev("(1 + 2").starts_with("ERR missing ')'"));
        assert!(ev("until('someday')").starts_with("ERR until() doesn't understand"));
    }
}
