//! How values are typed and shown, as Excel does it: numbers, dates, percentages and number formats.
use crate::{
    calc::{E, V},
    sheet::{civil, days},
};

/// Excel counts days from 30-12-1899.
pub const EPOCH: i64 = 25569;

/// Date and time in India, as an Excel number.
pub fn now() -> f64 {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0., |d| d.as_secs_f64());
    (t + 19800.) / 86400. + EPOCH as f64
}

/// 15 significant digits, as Excel keeps them.
pub fn snap(v: f64) -> f64 {
    if v == 0. || !v.is_finite() { v } else { format!("{v:.14e}").parse().unwrap_or(v) }
}
/// Reads a number; like Excel, digits after the 15th become 0.
pub fn digits15(t: &str) -> Option<f64> {
    let (mut n, mut power) = (0, false);
    let cut = |c: char| {
        power |= c.eq_ignore_ascii_case(&'e');
        if power || !c.is_ascii_digit() || n == 0 && c == '0' {
            return c;
        }
        n += 1;
        if n > 15 { '0' } else { c }
    };
    t.chars().map(cut).collect::<String>().parse().ok()
}
/// Rounds half away from zero at `n` decimals.
pub fn round(v: f64, n: i32) -> f64 {
    let p = 10f64.powi(n.abs().min(300));
    let r = snap(if n < 0 { v / p } else { v * p });
    if !r.is_finite() {
        return v;
    }
    snap(if n < 0 { r.round() * p } else { r.round() / p })
}

fn trim(s: &str) -> &str {
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.') } else { s }
}
/// A number as text with at most `sig` digits.
fn short(v: f64, sig: usize) -> String {
    if v == 0. {
        return "0".into();
    }
    let e = format!("{v:.*e}", sig - 1);
    let (m, x) = e.split_once('e').unwrap_or((&e, "0"));
    let x: i32 = x.parse().unwrap_or(0);
    if x >= sig.max(20 * usize::from(sig > 11)) as i32 || x < -9 && sig <= 11 || x < -19 {
        return format!("{}E{}{:02}", trim(m), if x < 0 { '-' } else { '+' }, x.abs());
    }
    if x >= sig as i32 {
        // Beyond the digits kept, zeros.
        let m = m.replace('.', "");
        let sign = usize::from(v < 0.);
        return format!("{m:0<w$}", w = x as usize + 1 + sign);
    }
    let dec = (sig as i32 - 1 - x).max(0) as usize;
    trim(&format!("{:.dec$}", snap(v))).to_string()
}
/// The number as `&` and text functions see it.
pub fn plain(v: f64) -> String {
    short(v, 15)
}
/// The number as a General cell shows it, in at most `room` characters.
pub fn general(v: f64, room: usize) -> String {
    let s = plain(v);
    if s.len() <= room.min(11) + usize::from(v < 0.) {
        return s;
    }
    let whole = format!("{:.0}", v.abs().trunc()).len();
    if v != 0. && v.abs() >= 1e-4 && whole <= room.min(11) {
        let dec = room.min(11).saturating_sub(whole + 1 + usize::from(v < 0.));
        return trim(&format!("{:.*}", dec, round(v, dec as i32))).to_string();
    }
    short(v, room.min(11).saturating_sub(5).clamp(1, 6))
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

/// Year, month and day of an Excel date. Excel's own error is kept: 1900 has a 29 February.
pub fn ymd(serial: f64) -> (i64, i64, i64) {
    let n = serial.floor() as i64;
    match n {
        0 => (1900, 1, 0),
        60 => (1900, 2, 29),
        1..60 => civil(n + 1 - EPOCH),
        _ => civil(n - EPOCH),
    }
}
pub fn serial(y: i64, m: i64, d: i64) -> f64 {
    let (y, m) = (y + (m - 1).div_euclid(12), (m - 1).rem_euclid(12) + 1);
    let n = days(y, m, 1) + d - 1 + EPOCH;
    (if n < 61 { n - 1 } else { n }) as f64
}
/// Hour, minute, second.
pub fn hms(serial: f64) -> (i64, i64, i64) {
    let s = ((serial - serial.floor()) * 86400. + 1e-4).round() as i64 % 86400;
    (s / 3600, s / 60 % 60, s % 60)
}

/// What a typed text means, and the number format it brings along.
pub fn read(s: &str) -> (V, Option<&'static str>) {
    if let Some(t) = s.strip_prefix('\'') {
        return (V::Str(t.into()), None);
    }
    let t = s.trim();
    if t.is_empty() {
        return (if s.is_empty() { V::Blank } else { V::Str(s.into()) }, None);
    }
    match t.to_uppercase().as_str() {
        "TRUE" => return (V::Bool(true), None),
        "FALSE" => return (V::Bool(false), None),
        u if u.starts_with('#') => {
            if let Some(e) = E::ALL.iter().find(|e| e.text() == u) {
                return (V::Err(*e), None);
            }
        }
        _ => {}
    }
    if let Some((n, f)) = number(t) {
        return (V::Num(n), f);
    }
    (V::Str(s.into()), None)
}
pub fn number(t: &str) -> Option<(f64, Option<&'static str>)> {
    let t = t.trim();
    let plain = |t: &str| {
        let ok = t.starts_with(|c: char| c.is_ascii_digit() || "+-.".contains(c))
            && t.chars().all(|c| c.is_ascii_digit() || "+-.eE".contains(c));
        ok.then(|| digits15(t)).flatten().filter(|n| n.is_finite())
    };
    if let Some(n) = plain(t) {
        return Some((n, None));
    }
    if let Some(p) = t.strip_suffix('%') {
        let p = p.trim();
        return plain(&p.replace(',', ""))
            .map(|n| (snap(n / 100.), Some(if p.contains('.') { "0.00%" } else { "0%" })));
    }
    if let Some(p) = t.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
        return plain(p).filter(|n| *n >= 0.).map(|n| (-n, None));
    }
    // Thousands: a comma never starts the number or follows the point.
    if t.contains(',') && !t.starts_with(',') && !t.split('.').skip(1).any(|p| p.contains(',')) {
        let last = t.split('.').next().and_then(|w| w.rsplit(',').next()).map_or(0, str::len);
        if last == 3 {
            return plain(&t.replace(',', "")).map(|n| (n, Some(if t.contains('.') { "#,##0.00" } else { "#,##0" })));
        }
    }
    when(t)
}

/// A date (day first), a time, or both.
fn when(t: &str) -> Option<(f64, Option<&'static str>)> {
    let up = t.to_uppercase();
    let (body, half) = match up.strip_suffix("AM").or(up.strip_suffix("PM")) {
        Some(b) => (b.trim_end(), Some(up.ends_with("PM"))),
        None => (up.as_str(), None),
    };
    let clock = |s: &str| {
        let p: Vec<&str> = s.split(':').collect();
        if !(2..=3).contains(&p.len()) || p.iter().any(|x| x.is_empty() || !x.bytes().all(|c| c.is_ascii_digit())) {
            return None;
        }
        let n: Vec<f64> = p.iter().filter_map(|x| x.parse().ok()).collect();
        let (mut h, m, s) = (*n.first()?, *n.get(1)?, n.get(2).copied().unwrap_or(0.));
        if m > 59. || s > 59. || half.is_some() && !(1. ..=12.).contains(&h) || h > 9999. {
            return None;
        }
        if let Some(pm) = half {
            h = h % 12. + if pm { 12. } else { 0. };
        }
        Some((h * 3600. + m * 60. + s) / 86400.)
    };
    if let Some(c) = clock(body) {
        return Some((c, Some(if body.matches(':').count() == 2 { "hh:mm:ss" } else { "hh:mm" })));
    }
    if let Some((d, c)) = body.rsplit_once(' ')
        && let Some(c) = clock(c)
    {
        return Some((calendar(d.trim())?.0 + c, Some("dd-mm-yy hh:mm")));
    }
    if half.is_some() {
        return None;
    }
    calendar(body)
}
fn calendar(t: &str) -> Option<(f64, Option<&'static str>)> {
    let p: Vec<&str> = t.split(['-', '/', ' ']).collect();
    if !(2..=3).contains(&p.len()) || p.iter().any(|x| x.is_empty()) {
        return None;
    }
    let int =
        |s: &str| (s.len() <= 4 && s.bytes().all(|c| c.is_ascii_digit())).then(|| s.parse::<i64>().ok()).flatten();
    let named = p[1].chars().all(|c| c.is_ascii_alphabetic());
    let month = if named {
        (p[1].len() >= 3).then(|| MONTHS.iter().position(|m| m.to_uppercase().starts_with(p[1])))?? as i64 + 1
    } else {
        int(p[1])?
    };
    // 2026-12-29 is read year first.
    if p.len() == 2 && !named {
        return None;
    }
    let (mut y, d) = match p.get(2) {
        Some(d) if p[0].len() == 4 => (int(p[0])?, int(d)?),
        Some(y) => (int(y)?, int(p[0])?),
        None => (ymd(now()).0, int(p[0])?),
    };
    if y < 100 {
        y += if y < 30 { 2000 } else { 1900 };
    }
    if !(1900..=9999).contains(&y) || !(1..=12).contains(&month) {
        return None;
    }
    (civil(days(y, month, d)) == (y, month, d)).then(|| (serial(y, month, d), Some("dd-mm-yy")))
}

pub fn is_date(code: &str) -> bool {
    let mut quote = false;
    let mut square = false;
    if code.eq_ignore_ascii_case("general") {
        return false;
    }
    code.chars().any(|c| {
        match c {
            '"' => quote = !quote,
            '[' => square = true,
            ']' => square = false,
            _ => {}
        }
        !quote && !square && "dmyhsDMYHS".contains(c)
    })
}

/// Shows `v` by an Excel number format such as 0.00, #,##0, 0% or dd-mm-yy. `None` where Excel shows ####.
pub fn show(code: &str, v: &V) -> Option<String> {
    let n = match v {
        V::Blank => return Some(String::new()),
        V::Bool(b) => return Some(if *b { "TRUE" } else { "FALSE" }.into()),
        V::Err(e) => return Some(e.text().into()),
        V::Str(s) => {
            let part = split(code);
            return Some(match part.get(3) {
                Some(p) => p.replace('@', s).replace('"', ""),
                None if code.contains('@') && part.len() == 1 => code.replace('@', s).replace('"', ""),
                None => s.to_string(),
            });
        }
        V::Num(n) => *n,
    };
    let part = split(code);
    let (p, n) = match part.len() {
        0 | 1 => (code, n),
        _ if n < 0. => (part[1], -n),
        2 => (part[0], n),
        _ if n == 0. => (part[2], n),
        _ => (part[0], n),
    };
    // A section such as ;@ is for text only.
    let p = if part.len() == 2 && part[1] == "@" { part[0] } else { p };
    let n = if part.len() == 2 && part[1] == "@" { n.abs() * if n < 0. { 1. } else { n.signum() } } else { n };
    if p.is_empty() {
        return Some(String::new());
    }
    if is_date(p) {
        return (0. ..2958466.).contains(&n).then(|| dated(p, n));
    }
    if p.to_lowercase().contains("general") {
        return Some(plain(n));
    }
    Some(digits(p, n))
}
fn split(code: &str) -> Vec<&str> {
    let (mut out, mut from, mut quote) = (vec![], 0, false);
    for (i, c) in code.char_indices() {
        match c {
            '"' => quote = !quote,
            ';' if !quote => {
                out.push(&code[from..i]);
                from = i + 1;
            }
            _ => {}
        }
    }
    out.push(&code[from..]);
    out
}

fn dated(code: &str, n: f64) -> String {
    let low = code.to_lowercase();
    let half = low.contains("am/pm") || low.contains("a/p");
    // Seconds are rounded first, so 59.9999 s does not show as 60.
    let n = match (low.contains('s'), low.contains('h')) {
        (true, _) => (n * 86400.).round() / 86400. + 1e-9,
        (_, true) => (n * 86400. + 1e-4).floor() / 86400. + 1e-9,
        _ => n,
    };
    let ((y, m, d), (h, mi, s)) = (ymd(n), hms(n));
    let c: Vec<char> = code.chars().collect();
    let (mut out, mut i, mut hour) = (String::new(), 0, false);
    while i < c.len() {
        let l = c[i].to_ascii_lowercase();
        let run = c[i..].iter().take_while(|x| x.to_ascii_lowercase() == l).count();
        let two = |v: i64| if run >= 2 { format!("{v:02}") } else { v.to_string() };
        match l {
            'y' => out += &if run > 2 { format!("{y:04}") } else { format!("{:02}", y % 100) },
            'd' => {
                let w = DAYS[(n.floor() as i64 - 1).rem_euclid(7) as usize];
                out += &match run {
                    3 => w[..3].to_string(),
                    4.. => w.to_string(),
                    _ => two(d),
                };
            }
            'h' => {
                hour = true;
                out += &two(if half { (h + 11) % 12 + 1 } else { h });
            }
            's' => {
                out += &two(s);
                hour = false;
            }
            'm' => {
                // After an hour or before seconds, m means minutes.
                let next = c[i + run..].iter().find(|x| x.is_ascii_alphabetic());
                if hour || next.is_some_and(|x| x.eq_ignore_ascii_case(&'s')) {
                    out += &two(mi);
                    hour = false;
                } else {
                    let name = MONTHS[(m - 1).clamp(0, 11) as usize];
                    out += &match run {
                        3 => name[..3].to_string(),
                        4 => name.to_string(),
                        5.. => name[..1].to_string(),
                        _ => two(m),
                    };
                }
            }
            'a' if low.get(i..).is_some_and(|r| r.starts_with("am/pm")) => {
                out += if h < 12 { "AM" } else { "PM" };
                i += 5;
                continue;
            }
            '[' => {
                i += c[i..].iter().position(|x| *x == ']').unwrap_or(c.len() - i - 1) + 1;
                continue;
            }
            '"' => {
                let end = c[i + 1..].iter().position(|x| *x == '"').unwrap_or(c.len() - i - 1);
                out.extend(&c[i + 1..(i + 1 + end).min(c.len())]);
                i += end + 2;
                continue;
            }
            '\\' => {
                out.extend(c.get(i + 1));
                i += 2;
                continue;
            }
            '@' => {}
            _ => {
                out.push(c[i]);
                i += 1;
                continue;
            }
        }
        i += run;
    }
    out
}

fn digits(code: &str, n: f64) -> String {
    // Text before the first digit place, the places, and text after.
    let (mut pre, mut post, mut places) = (String::new(), String::new(), String::new());
    let c: Vec<char> = code.chars().collect();
    let (mut i, mut pct) = (0, 0);
    while i < c.len() {
        let done = !post.is_empty();
        let out = if places.is_empty() { &mut pre } else { &mut post };
        match c[i] {
            '0' | '#' | '?' | '.' => {
                if !done {
                    places.push(c[i]);
                }
            }
            ',' if !places.is_empty() && !done => places.push(','),
            'E' | 'e' if !places.is_empty() && matches!(c.get(i + 1), Some('+' | '-')) => {
                places.push('E');
                i += 1;
            }
            '%' => {
                pct += 1;
                out.push('%');
            }
            '"' => {
                let end = c[i + 1..].iter().position(|x| *x == '"').unwrap_or(c.len() - i - 1);
                out.extend(&c[i + 1..(i + 1 + end).min(c.len())]);
                i += end + 1;
            }
            '[' => i += c[i..].iter().position(|x| *x == ']').unwrap_or(c.len() - i - 1),
            '_' => {
                out.push(' ');
                i += 1;
            }
            '*' => i += 1,
            '\\' => {
                out.extend(c.get(i + 1));
                i += 1;
            }
            '@' => {}
            x => out.push(x),
        }
        i += 1;
    }
    let mut n = snap(n * 100f64.powi(pct));
    let zeros = |s: &str| s.chars().filter(|c| *c == '0').count();
    if let Some((m, x)) = places.split_once('E') {
        let dec = m.split_once('.').map_or(0, |p| p.1.len());
        let e = format!("{:.*e}", dec, n.abs());
        let (a, b) = e.split_once('e').unwrap_or((&e, "0"));
        let b: i32 = b.parse().unwrap_or(0);
        let sign = if n < 0. { "-" } else { "" };
        return format!("{sign}{pre}{a}E{}{:0w$}{post}", if b < 0 { '-' } else { '+' }, b.abs(), w = zeros(x).max(1));
    }
    let (whole, dec) = places.split_once('.').unwrap_or((places.as_str(), ""));
    // Commas at the end divide by a thousand each.
    let end = whole.len() - whole.trim_end_matches(',').len();
    n /= 1000f64.powi(end as i32);
    let group = whole.trim_end_matches(',').contains(',');
    let max = dec.len().min(30);
    let r = round(n.abs(), max as i32);
    let s = format!("{r:.max$}");
    let (mut a, mut b) = s.split_once('.').map_or((s.clone(), String::new()), |p| (p.0.into(), p.1.into()));
    let keep = dec.rfind(['0', '?']).map_or(0, |i| i + 1);
    while b.len() > keep && b.ends_with('0') {
        b.pop();
    }
    let min = zeros(whole);
    if min == 0 && a == "0" {
        a.clear();
    }
    while a.len() < min {
        a.insert(0, '0');
    }
    if group {
        let mut g = String::new();
        for (i, c) in a.chars().enumerate() {
            if i > 0 && (a.len() - i) % 3 == 0 {
                g.push(',');
            }
            g.push(c);
        }
        a = g;
    }
    let sign = if n < 0. && r != 0. { "-" } else { "" };
    let dot = if places.contains('.') { "." } else { "" };
    if places.is_empty() { format!("{sign}{pre}{post}") } else { format!("{sign}{pre}{a}{dot}{b}{post}") }
}
