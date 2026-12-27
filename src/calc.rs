//! Reads Excel formulas and works them out.
use crate::{
    book::Book,
    fmt::{digits15, number, plain, read, snap},
};
use std::{ops::Range, sync::Arc};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum E {
    Null,
    Div,
    Value,
    Ref,
    Name,
    Num,
    Na,
    /// No room for all values of a formula, and nothing to show.
    Spill,
    Calc,
}
impl E {
    pub const ALL: [E; 9] = [E::Null, E::Div, E::Value, E::Ref, E::Name, E::Num, E::Na, E::Spill, E::Calc];
    pub fn text(self) -> &'static str {
        ["#NULL!", "#DIV/0!", "#VALUE!", "#REF!", "#NAME?", "#NUM!", "#N/A", "#SPILL!", "#CALC!"][self as usize]
    }
}

/// What a cell holds.
#[derive(Clone, PartialEq, Debug)]
pub enum V {
    Blank,
    Num(f64),
    Str(Arc<str>),
    Bool(bool),
    Err(E),
}
impl V {
    pub fn num(&self) -> Result<f64, E> {
        match self {
            V::Blank => Ok(0.),
            V::Num(n) => Ok(*n),
            V::Bool(b) => Ok(f64::from(u8::from(*b))),
            V::Str(s) => number(s).map(|n| n.0).ok_or(E::Value),
            V::Err(e) => Err(*e),
        }
    }
    pub fn text(&self) -> Result<Arc<str>, E> {
        Ok(match self {
            V::Blank => "".into(),
            V::Num(n) => plain(*n).into(),
            V::Bool(b) => if *b { "TRUE" } else { "FALSE" }.into(),
            V::Str(s) => s.clone(),
            V::Err(e) => return Err(*e),
        })
    }
    pub fn truth(&self) -> Result<bool, E> {
        match self {
            V::Str(s) if s.eq_ignore_ascii_case("true") => Ok(true),
            V::Str(s) if s.eq_ignore_ascii_case("false") => Ok(false),
            V::Str(_) => Err(E::Value),
            v => v.num().map(|n| n != 0.),
        }
    }
    /// Excel's order: numbers, then text, then FALSE and TRUE. Capitals do not matter.
    pub fn order(&self, o: &V) -> std::cmp::Ordering {
        let rank = |v: &V| match v {
            V::Blank | V::Num(_) => 0,
            V::Str(_) => 1,
            V::Bool(_) => 2,
            V::Err(_) => 3,
        };
        match (self, o) {
            (V::Blank, V::Str(s)) => "".cmp(s),
            (V::Str(s), V::Blank) => (**s).cmp(""),
            (V::Blank, V::Bool(b)) => false.cmp(b),
            (V::Bool(b), V::Blank) => b.cmp(&false),
            (V::Str(a), V::Str(b)) => a.to_lowercase().cmp(&b.to_lowercase()),
            (V::Bool(a), V::Bool(b)) => a.cmp(b),
            _ if rank(self) == 0 && rank(o) == 0 => {
                let (a, b) = (self.num().unwrap_or(0.), o.num().unwrap_or(0.));
                if a == b || snap(a) == snap(b) { std::cmp::Ordering::Equal } else { a.total_cmp(&b) }
            }
            _ => rank(self).cmp(&rank(o)),
        }
    }
}
impl From<Result<f64, E>> for V {
    fn from(r: Result<f64, E>) -> V {
        match r {
            Ok(n) if n.is_finite() => V::Num(n),
            Ok(_) => V::Err(E::Num),
            Err(e) => V::Err(e),
        }
    }
}

/// Column and row count from 1.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Addr {
    pub s: u16,
    pub c: u32,
    pub r: u32,
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Rng {
    pub s: u16,
    pub c0: u32,
    pub r0: u32,
    pub c1: u32,
    pub r1: u32,
}
impl Rng {
    pub fn new(s: u16, a: (u32, u32), b: (u32, u32)) -> Self {
        Self { s, c0: a.0.min(b.0), r0: a.1.min(b.1), c1: a.0.max(b.0), r1: a.1.max(b.1) }
    }
    pub fn w(&self) -> usize {
        (self.c1 - self.c0 + 1) as usize
    }
    pub fn h(&self) -> usize {
        (self.r1 - self.r0 + 1) as usize
    }
}
pub const COLS: u32 = 16384;
pub const ROWS: u32 = 1048576;

#[derive(Clone, Debug)]
pub struct Grid {
    pub w: usize,
    pub h: usize,
    pub v: Vec<V>,
}
impl Grid {
    pub fn at(&self, x: usize, y: usize) -> V {
        // One row, one column or one value is repeated to fill the other side.
        let x = if self.w == 1 { 0 } else { x };
        let y = if self.h == 1 { 0 } else { y };
        if x < self.w && y < self.h { self.v.get(y * self.w + x).cloned().unwrap_or(V::Blank) } else { V::Err(E::Na) }
    }
}
#[derive(Clone, Debug)]
pub enum Val {
    One(V),
    Many(Grid),
    Ref(Rng),
    Fun(Arc<Fun>),
}
/// A LAMBDA with the names known where it was written, or a function given by its name.
#[derive(Debug)]
pub enum Fun {
    Own(Vec<String>, Expr, Vec<(String, Val)>),
    Built(String),
}
impl Val {
    /// More than one value.
    pub fn many(&self) -> bool {
        match self {
            Val::Many(g) => g.v.len() > 1,
            Val::Ref(r) => r.w() > 1 || r.h() > 1,
            _ => false,
        }
    }
}
/// Stands for an argument that was left out.
pub const OMITTED: Grid = Grid { w: 0, h: 0, v: vec![] };
impl From<V> for Val {
    fn from(v: V) -> Val {
        Val::One(v)
    }
}

pub fn letters(mut c: u32) -> String {
    let mut s = String::new();
    while c > 0 {
        s.insert(0, (b'A' + ((c - 1) % 26) as u8) as char);
        c = (c - 1) / 26;
    }
    s
}
pub fn column(s: &str) -> Option<u32> {
    if s.is_empty() || s.len() > 3 {
        return None;
    }
    let n =
        s.bytes().try_fold(0, |n, b| b.is_ascii_alphabetic().then(|| n * 26 + (b.to_ascii_uppercase() - 64) as u32))?;
    (n <= COLS).then_some(n)
}
pub fn name(c: u32, r: u32) -> String {
    format!("{}{r}", letters(c))
}
/// A1 or $A$1.
pub fn cell(s: &str) -> Option<(u32, u32)> {
    let c = corner(s)?;
    Some((c.c?.0, c.r?.0))
}

/// One corner of a reference: column and row, each with its $ sign. A whole column has no row.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Corner {
    pub c: Option<(u32, bool)>,
    pub r: Option<(u32, bool)>,
}
impl Corner {
    fn text(&self) -> String {
        let d = |b: bool| if b { "$" } else { "" };
        let c = self.c.map_or(String::new(), |(c, a)| format!("{}{}", d(a), letters(c)));
        c + &self.r.map_or(String::new(), |(r, a)| format!("{}{r}", d(a)))
    }
    fn moved(self, dc: i64, dr: i64) -> Option<Corner> {
        let go = |v: Option<(u32, bool)>, by: i64, max: u32| match v {
            Some((n, false)) => {
                let n = n as i64 + by;
                (1..=max as i64).contains(&n).then_some(Some((n as u32, false)))
            }
            v => Some(v),
        };
        Some(Corner { c: go(self.c, dc, COLS)?, r: go(self.r, dr, ROWS)? })
    }
}
fn corner(s: &str) -> Option<Corner> {
    let (a, s) = s.strip_prefix('$').map_or((false, s), |s| (true, s));
    let n = s.bytes().take_while(u8::is_ascii_alphabetic).count();
    let c = if n > 0 { Some((column(&s[..n])?, a)) } else { None };
    let s = &s[n..];
    if s.is_empty() {
        return c.map(|c| Corner { c: Some(c), r: None });
    }
    let (b, s) = if c.is_some() { s.strip_prefix('$').map_or((false, s), |s| (true, s)) } else { (a, s) };
    if s.is_empty() || s.len() > 7 || !s.bytes().all(|x| x.is_ascii_digit()) {
        return None;
    }
    let r = s.parse().ok().filter(|r| (1..=ROWS).contains(r))?;
    Some(Corner { c, r: Some((r, b)) })
}

#[derive(Clone, PartialEq, Debug)]
pub enum Tok {
    Num(f64),
    Str(String),
    Err(E),
    Ref(Option<String>, Corner),
    /// A name; true when a bracket follows, so it is a function.
    Name(String, bool),
    Op(&'static str),
}

/// Splits a formula (without its =) into parts, each with its place in the text.
pub fn parts(s: &str) -> Result<Vec<(Tok, Range<usize>)>, usize> {
    const OPS: [&str; 22] = [
        "<>", "<=", ">=", "<", ">", "=", "+", "-", "*", "/", "^", "&", "%", "(", ")", ",", ";", "{", "}", ":", "@", "#",
    ];
    let b = s.as_bytes();
    let mut out: Vec<(Tok, Range<usize>)> = vec![];
    let mut i = 0;
    let word =
        |i: usize| i + s[i..].find(|c: char| !(c.is_alphanumeric() || "_.$\\?".contains(c))).unwrap_or(s.len() - i);
    while i < b.len() {
        let from = i;
        if b[i].is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b[i] == b'"' {
            let mut t = String::new();
            loop {
                let end = s[i + 1..].find('"').ok_or(from)? + i + 1;
                t += &s[i + 1..end];
                i = end + 1;
                if b.get(i) != Some(&b'"') {
                    break;
                }
                t.push('"');
            }
            out.push((Tok::Str(t), from..i));
            continue;
        }
        // A1# means all cells the formula in A1 fills.
        let filled = matches!(out.last(), Some((Tok::Ref(..), r)) if r.end == i);
        if b[i] == b'#' && !filled {
            let e =
                E::ALL.iter().find(|e| s[i..].get(..e.text().len()).is_some_and(|x| x.eq_ignore_ascii_case(e.text())));
            let e = e.ok_or(from)?;
            i += e.text().len();
            out.push((Tok::Err(*e), from..i));
            continue;
        }
        // [name] is a value a LAMBDA can do without.
        if b[i] == b'[' {
            let end = i + s[i..].find(']').ok_or(from)?;
            let w = &s[i + 1..end];
            if w.is_empty() || word(i + 1) != end || corner(w).is_some_and(|c| c.c.is_some() && c.r.is_some()) {
                return Err(from);
            }
            i = end + 1;
            out.push((Tok::Name(w.to_uppercase(), false), from..i));
            continue;
        }
        // Sheet name, plain or in quotes.
        let mut sheet = None;
        if b[i] == b'\'' {
            let mut t = String::new();
            loop {
                let end = s[i + 1..].find('\'').ok_or(from)? + i + 1;
                t += &s[i + 1..end];
                i = end + 1;
                if b.get(i) != Some(&b'\'') {
                    break;
                }
                t.push('\'');
            }
            if b.get(i) != Some(&b'!') {
                return Err(from);
            }
            i += 1;
            sheet = Some(t);
        } else {
            let end = word(i);
            if end > i && b.get(end) == Some(&b'!') {
                sheet = Some(s[i..end].to_string());
                i = end + 1;
            } else if end > i && b.get(end) == Some(&b':') {
                // Sheet1:Sheet3!A1, the same cell on several sheets.
                let last = word(end + 1);
                if last > end + 1 && b.get(last) == Some(&b'!') {
                    sheet = Some(s[i..last].to_string());
                    i = last + 1;
                }
            }
        }
        if sheet.is_some() {
            if s[i..].starts_with("#REF!") {
                i += 5;
                out.push((Tok::Err(E::Ref), from..i));
                continue;
            }
            let end = word(i);
            let c = corner(&s[i..end]).ok_or(from)?;
            i = end;
            out.push((Tok::Ref(sheet, c), from..i));
            continue;
        }
        let digit = b[i].is_ascii_digit() || b[i] == b'.' && b.get(i + 1).is_some_and(u8::is_ascii_digit);
        if digit {
            let mut j = i;
            while j < b.len() && (b[j].is_ascii_digit() || b[j] == b'.') {
                j += 1;
            }
            // 1:3 means whole rows.
            let near =
                |k: usize| b.get(k) == Some(&b':') && b.get(k + 1).is_some_and(|c| c.is_ascii_digit() || *c == b'$');
            let after = matches!(out.last(), Some((Tok::Op(":"), _)));
            if (near(j) || after)
                && let Some(c) = corner(&s[i..j])
            {
                i = j;
                out.push((Tok::Ref(None, c), from..i));
                continue;
            }
            if j < b.len() && b[j].eq_ignore_ascii_case(&b'e') {
                let k = j + 1 + usize::from(matches!(b.get(j + 1), Some(b'+' | b'-')));
                if b.get(k).is_some_and(u8::is_ascii_digit) {
                    j = k;
                    while j < b.len() && b[j].is_ascii_digit() {
                        j += 1;
                    }
                }
            }
            i = j;
            out.push((Tok::Num(digits15(&s[from..j]).ok_or(from)?), from..j));
            continue;
        }
        let end = word(i);
        if end > i {
            let w = &s[i..end];
            let func = s[end..].starts_with('(');
            i = end;
            let whole = b.get(end) == Some(&b':') || matches!(out.last(), Some((Tok::Op(":"), _)));
            let t = match corner(w) {
                Some(c) if !func && (whole || c.c.is_some() && c.r.is_some()) => Tok::Ref(None, c),
                _ if w.contains('$') => return Err(from),
                _ => Tok::Name(w.to_uppercase(), func),
            };
            out.push((t, from..i));
            continue;
        }
        let op = OPS.iter().find(|o| s[i..].starts_with(**o)).ok_or(from)?;
        i += op.len();
        out.push((Tok::Op(op), from..i));
    }
    Ok(out)
}

/// Rewrites the cells a formula speaks of. `f` gets the sheet's name, if written, and the two corners (the same
/// twice for one cell); it gives new ones, `Some(None)` where the cells are gone, or `None` to leave them.
pub fn rewrite(
    text: &str,
    mut f: impl FnMut(Option<&str>, Corner, Corner) -> Option<Option<(Option<String>, Corner, Corner)>>,
) -> Option<String> {
    let body = text.strip_prefix('=')?;
    let ps = parts(body).ok()?;
    let (mut out, mut at, mut i, mut any) = ("=".to_string(), 0, 0, false);
    while i < ps.len() {
        let (Tok::Ref(sheet, a), r) = &ps[i] else {
            i += 1;
            continue;
        };
        let two = match (ps.get(i + 1), ps.get(i + 2)) {
            (Some((Tok::Op(":"), _)), Some((Tok::Ref(_, b), r))) => Some((*b, r.end)),
            _ => None,
        };
        let (b, end) = two.unwrap_or((*a, r.end));
        i += if two.is_some() { 3 } else { 1 };
        let Some(new) = f(sheet.as_deref(), *a, b) else { continue };
        any = true;
        out += &body[at..r.start];
        at = end;
        match new {
            None => out += "#REF!",
            Some((s, a, b)) => {
                if let Some(s) = s.as_deref().or(sheet.as_deref()) {
                    out += &quoted(s);
                    out.push('!');
                }
                out += &a.text();
                if two.is_some() {
                    out.push(':');
                    out += &b.text();
                }
            }
        }
    }
    any.then(|| out + &body[at..])
}
/// A sheet name as it stands in a formula, in quotes where needed.
pub fn quoted(s: &str) -> String {
    let plain = s.chars().all(|c| c.is_alphanumeric() || "_.:".contains(c))
        && !s.starts_with(|c: char| c.is_ascii_digit())
        && cell(s).is_none();
    if plain { s.into() } else { format!("'{}'", s.replace('\'', "''")) }
}

/// The formula as it reads after being copied `dc` columns right and `dr` rows down.
pub fn moved(f: &str, dc: i64, dr: i64) -> String {
    shift(f, dc, dr, false)
}
/// As `moved`; with `all`, columns of the same sheet move even when they carry a $.
pub fn shift(f: &str, dc: i64, dr: i64, all: bool) -> String {
    let Some(body) = f.strip_prefix('=') else { return f.into() };
    let Ok(ps) = parts(body) else { return f.into() };
    let (mut out, mut at) = ("=".to_string(), 0);
    // The second corner of Sheet!A1:B2 belongs to that sheet too.
    let (mut other, mut colon) = (false, false);
    for (t, r) in ps {
        let second = std::mem::replace(&mut colon, t == Tok::Op(":"));
        if let Tok::Ref(sheet, mut c) = t {
            other = sheet.is_some() || second && other;
            if all && let Some(x) = &mut c.c {
                let to = if other { x.0 as i64 } else { x.0 as i64 + dc };
                *x = (to as u32, true);
            }
            let old = &body[r.clone()];
            let head = old.rfind('!').map_or(0, |i| i + 1);
            out += &body[at..r.start + head];
            let keep = old[head..].starts_with('$');
            out += &c.moved(dc, dr).map_or("#REF!".into(), |mut c| {
                if all && let Some(x) = &mut c.c {
                    x.1 = keep;
                }
                c.text()
            });
            at = r.end;
        }
    }
    out + &body[at..]
}

#[derive(Clone, Debug)]
pub enum Expr {
    Val(V),
    Missing,
    Many(Grid),
    Ref(Rng),
    /// Names worked out while running: a defined name, or one given by LET or LAMBDA.
    Name(String),
    /// Several ranges: the same cells on several sheets, or a list in brackets.
    Span(Vec<Expr>),
    /// From one cell to another where one of them is worked out, as in A1:INDEX(A:A,5).
    Reach(Box<Expr>, Box<Expr>),
    /// The cells two ranges share: a space between them.
    Cross(Box<Expr>, Box<Expr>),
    /// @: one value only.
    At(Box<Expr>),
    Apply(Box<Expr>, Vec<Expr>),
    /// A value already worked out.
    Put(Box<Val>),
    Neg(Box<Expr>),
    Pct(Box<Expr>),
    Op(&'static str, Box<Expr>, Box<Expr>),
    Call(String, Vec<Expr>),
}

pub struct Parser<'a> {
    t: Vec<(Tok, Range<usize>)>,
    i: usize,
    book: &'a Book,
    home: u16,
    deep: usize,
}
/// Reads a formula with or without its =. The error says what is wrong, for the user.
pub fn parse(f: &str, book: &Book, home: u16) -> Result<Expr, String> {
    let f = f.strip_prefix('=').unwrap_or(f);
    let t = parts(f).map_err(|i| {
        format!("Cannot read the formula from \u{201c}{}\u{201d}", f[i..].chars().take(12).collect::<String>())
    })?;
    let mut p = Parser { t, i: 0, book, home, deep: 0 };
    let e = p.expr(0)?;
    match p.t.get(p.i) {
        None => Ok(e),
        Some((_, r)) => Err(format!("\u{201c}{}\u{201d} is not expected here", &f[r.clone()])),
    }
}
/// The cells between two corners; a missing column or row means all of them.
fn whole(s: u16, a: Corner, b: Corner) -> Rng {
    let or = |x: Option<(u32, bool)>, d: u32| x.map_or(d, |x| x.0);
    Rng::new(s, (or(a.c, 1), or(a.r, 1)), (or(b.c, COLS), or(b.r, ROWS)))
}
impl Parser<'_> {
    /// What stands in the brackets of a function, up to and with the closing one.
    fn args(&mut self, name: &str) -> Result<Vec<Expr>, String> {
        let mut args = vec![];
        if self.eat(")") {
            return Ok(args);
        }
        loop {
            if matches!(self.op(), Some("," | ")")) {
                args.push(Expr::Missing);
            } else {
                args.push(self.expr(0)?);
            }
            if self.eat(")") {
                return Ok(args);
            }
            if !self.eat(",") {
                return Err(if self.i >= self.t.len() {
                    "The formula is not finished".into()
                } else {
                    format!("{name} needs a comma or )")
                });
            }
        }
    }
    fn op(&self) -> Option<&'static str> {
        match self.t.get(self.i) {
            Some((Tok::Op(o), _)) => Some(o),
            _ => None,
        }
    }
    fn eat(&mut self, o: &str) -> bool {
        let yes = self.op() == Some(o);
        self.i += usize::from(yes);
        yes
    }
    fn expr(&mut self, min: u8) -> Result<Expr, String> {
        self.deep += 1;
        if self.deep > 200 {
            return Err("The formula has too many levels".into());
        }
        let mut a = self.unary()?;
        while let Some(o) = self.op() {
            let p = match o {
                "=" | "<>" | "<" | ">" | "<=" | ">=" => 1,
                "&" => 2,
                "+" | "-" => 3,
                "*" | "/" => 4,
                "^" => 5,
                _ => break,
            };
            if p <= min {
                break;
            }
            self.i += 1;
            let b = self.expr(p)?;
            a = Expr::Op(o, a.into(), b.into());
        }
        self.deep -= 1;
        Ok(a)
    }
    fn unary(&mut self) -> Result<Expr, String> {
        // A sign binds closer than ^, so -2^2 is 4.
        let (mut neg, mut single) = (0, false);
        while let Some(o @ ("-" | "+" | "@")) = self.op() {
            neg += usize::from(o == "-");
            single |= o == "@";
            self.i += 1;
        }
        let mut a = self.atom()?;
        loop {
            if self.op() == Some("(") {
                self.i += 1;
                a = Expr::Apply(a.into(), self.args("The function")?);
            } else if self.eat(":") {
                a = Expr::Reach(a.into(), self.atom()?.into());
            } else if self.eat("#") {
                a = Expr::Call("ANCHORARRAY".into(), vec![a]);
            } else if matches!(a, Expr::Ref(_) | Expr::Name(_) | Expr::Cross(..) | Expr::Reach(..))
                && matches!(self.t.get(self.i), Some((Tok::Ref(..) | Tok::Name(_, false), _)))
            {
                a = Expr::Cross(a.into(), self.atom()?.into());
            } else {
                break;
            }
        }
        if single {
            a = Expr::At(a.into());
        }
        // Two signs cancel out but still make a number of TRUE, so one pair is kept.
        for _ in 0..if neg == 0 { 0 } else { 2 - neg % 2 } {
            a = Expr::Neg(a.into());
        }
        while self.eat("%") {
            a = Expr::Pct(a.into());
        }
        Ok(a)
    }
    fn atom(&mut self) -> Result<Expr, String> {
        let end = || "The formula is not finished".to_string();
        let (t, _) = self.t.get(self.i).cloned().ok_or_else(end)?;
        self.i += 1;
        Ok(match t {
            Tok::Num(n) => Expr::Val(V::Num(n)),
            Tok::Str(s) => Expr::Val(V::Str(s.into())),
            Tok::Err(e) => Expr::Val(V::Err(e)),
            Tok::Ref(sheet, a) => {
                if let Some((x, y)) = sheet.as_ref().and_then(|n| n.split_once(':')) {
                    let (Some(x), Some(y)) = (self.book.tab(x), self.book.tab(y)) else {
                        return Err(format!("There are no sheets {x} to {y}"));
                    };
                    let mut b = a;
                    if self.op() == Some(":")
                        && let Some((Tok::Ref(None, c), _)) = self.t.get(self.i + 1)
                    {
                        b = *c;
                        self.i += 2;
                    }
                    return Ok(Expr::Span((x.min(y)..=x.max(y)).map(|s| Expr::Ref(whole(s, a, b))).collect()));
                }
                let s = match &sheet {
                    Some(n) => match self.book.tab(n) {
                        Some(s) => s,
                        None => return Err(format!("There is no sheet called {n}")),
                    },
                    None => self.home,
                };
                let mut b = a;
                if self.op() == Some(":")
                    && let Some((Tok::Ref(_, c), _)) = self.t.get(self.i + 1)
                {
                    b = *c;
                    self.i += 2;
                }
                Expr::Ref(whole(s, a, b))
            }
            Tok::Name(n, false) => match n.as_str() {
                "TRUE" => Expr::Val(V::Bool(true)),
                "FALSE" => Expr::Val(V::Bool(false)),
                _ => Expr::Name(n),
            },
            Tok::Name(n, true) => {
                self.i += 1;
                let n = n.strip_prefix("_XLFN.").unwrap_or(&n);
                let n = n.strip_prefix("_XLWS.").unwrap_or(n).to_string();
                let args = self.args(&n)?;
                Expr::Call(n, args)
            }
            Tok::Op("(") => {
                let mut e = vec![self.expr(0)?];
                while self.eat(",") {
                    e.push(self.expr(0)?);
                }
                if !self.eat(")") {
                    return Err("A ) is missing".into());
                }
                if e.len() == 1 { e.swap_remove(0) } else { Expr::Span(e) }
            }
            Tok::Op("{") => {
                let (mut v, mut w, mut n) = (vec![], 0, 0);
                loop {
                    let neg = self.eat("-");
                    let (t, _) = self.t.get(self.i).cloned().ok_or_else(end)?;
                    self.i += 1;
                    v.push(match t {
                        Tok::Num(x) => V::Num(if neg { -x } else { x }),
                        Tok::Str(s) => V::Str(s.into()),
                        Tok::Err(e) => V::Err(e),
                        Tok::Name(n, _) if n == "TRUE" || n == "FALSE" => V::Bool(n == "TRUE"),
                        _ => return Err("Only values can stand inside { }".into()),
                    });
                    n += 1;
                    if self.eat(",") {
                        continue;
                    }
                    if w != 0 && w != n {
                        return Err("Rows inside { } must be equally long".into());
                    }
                    (w, n) = (n, 0);
                    if self.eat("}") {
                        break;
                    }
                    if !self.eat(";") {
                        return Err(end());
                    }
                }
                Expr::Many(Grid { w, h: v.len() / w.max(1), v })
            }
            Tok::Op(o) => return Err(format!("\u{201c}{o}\u{201d} is not expected here")),
        })
    }
}

pub fn operate(o: &str, a: &V, b: &V) -> V {
    let (a, b) = match (a, b) {
        (V::Err(e), _) | (_, V::Err(e)) => return V::Err(*e),
        x => x,
    };
    if o == "&" {
        return match (a.text(), b.text()) {
            (Ok(a), Ok(b)) => V::Str(format!("{a}{b}").into()),
            _ => V::Err(E::Value),
        };
    }
    use std::cmp::Ordering::*;
    let order = |f: fn(std::cmp::Ordering) -> bool| V::Bool(f(a.order(b)));
    match o {
        "=" => return order(|o| o == Equal),
        "<>" => return order(|o| o != Equal),
        "<" => return order(|o| o == Less),
        ">" => return order(|o| o == Greater),
        "<=" => return order(|o| o != Greater),
        ">=" => return order(|o| o != Less),
        _ => {}
    }
    let (x, y) = match (a.num(), b.num()) {
        (Ok(x), Ok(y)) => (x, y),
        (Err(e), _) | (_, Err(e)) => return V::Err(e),
    };
    // 0.1 + 0.2 - 0.3 must be 0, not 0.00000000000000005.
    let clean = |r: f64| if r.abs() < x.abs().max(y.abs()) * 1e-15 { 0. } else { r };
    V::from(match o {
        "+" => Ok(clean(x + y)),
        "-" => Ok(clean(x - y)),
        "*" => Ok(x * y),
        "/" if y == 0. => Err(E::Div),
        "/" => Ok(x / y),
        "^" => power(x, y),
        _ => Err(E::Value),
    })
}
pub fn power(x: f64, y: f64) -> Result<f64, E> {
    match (x == 0., y) {
        (true, 0.) => Err(E::Num),
        (true, y) if y < 0. => Err(E::Div),
        _ => Ok(x.powf(y)),
    }
}

impl Book {
    /// Works out a formula standing in cell `at`.
    pub fn run(&mut self, f: &str, at: Addr) -> V {
        match parse(f, self, at.s) {
            Ok(e) => {
                let v = self.eval(&e, at);
                match self.one(v, at) {
                    // A formula that points at an empty cell shows 0.
                    V::Blank => V::Num(0.),
                    v => v,
                }
            }
            Err(_) => V::Err(E::Name),
        }
    }
    /// All values of a formula; more than one fill the cells beside and below it.
    pub fn wide(&mut self, e: &Expr, at: Addr) -> Grid {
        let v = self.eval(e, at);
        let mut g = self.grid(v);
        if g.v.is_empty() {
            g = Grid { w: 1, h: 1, v: vec![V::Err(E::Calc)] };
        }
        g.v.iter_mut().filter(|v| **v == V::Blank).for_each(|v| *v = V::Num(0.));
        g
    }
    /// The single value a cell can show.
    pub fn one(&mut self, v: Val, at: Addr) -> V {
        match v {
            Val::One(v) => v,
            Val::Many(g) => g.v.into_iter().next().unwrap_or(V::Blank),
            Val::Ref(r) if r.w() == 1 && r.h() == 1 => self.value(Addr { s: r.s, c: r.c0, r: r.r0 }),
            // A whole range where one value is needed: the cell in the same row or column.
            Val::Ref(r) if r.w() == 1 && (r.r0..=r.r1).contains(&at.r) => self.value(Addr { s: r.s, c: r.c0, r: at.r }),
            Val::Ref(r) if r.h() == 1 && (r.c0..=r.c1).contains(&at.c) => self.value(Addr { s: r.s, c: at.c, r: r.r0 }),
            Val::Ref(_) => V::Err(E::Value),
            Val::Fun(_) => V::Err(E::Calc),
        }
    }
    /// All values as a table. Whole columns and rows stop where the sheet's content ends.
    pub fn grid(&mut self, v: Val) -> Grid {
        match v {
            Val::One(v) => Grid { w: 1, h: 1, v: vec![v] },
            Val::Many(g) => g,
            Val::Fun(_) => Grid { w: 1, h: 1, v: vec![V::Err(E::Calc)] },
            Val::Ref(r) => {
                let r = self.used(r);
                let mut v = Vec::with_capacity(r.w() * r.h());
                // Many cells are noted down as one range.
                let reader = self.reads.reader;
                if r.w() * r.h() > 12 {
                    self.reads.range(r);
                    self.reads.reader = None;
                }
                for y in r.r0..=r.r1 {
                    for c in r.c0..=r.c1 {
                        v.push(self.value(Addr { s: r.s, c, r: y }));
                    }
                }
                self.reads.reader = reader;
                Grid { w: r.w(), h: r.h(), v }
            }
        }
    }
    pub fn used(&self, r: Rng) -> Rng {
        if r.w() <= 512 && r.h() <= 20000 {
            return r;
        }
        self.reads.whole(r.s);
        let (c, y) = self.extent(r.s);
        let c1 = if r.w() > 512 { r.c1.min(c.max(r.c0)) } else { r.c1 };
        let r1 = if r.h() > 20000 { r.r1.min(y.max(r.r0)) } else { r.r1 };
        Rng { c1, r1, ..r }
    }
    /// Does `f` for each pair of values, repeating single ones.
    pub fn both(&mut self, a: Val, b: Val, f: impl Fn(&V, &V) -> V) -> Val {
        let one = !a.many() && !b.many();
        let (a, b) = (self.grid(a), self.grid(b));
        if one {
            return Val::One(f(&a.at(0, 0), &b.at(0, 0)));
        }
        let (w, h) = (a.w.max(b.w), a.h.max(b.h));
        let v = (0..w * h).map(|i| f(&a.at(i % w, i / w), &b.at(i % w, i / w))).collect();
        Val::Many(Grid { w, h, v })
    }
    /// What a name stands for: one given by LET or LAMBDA, a defined name, or a function to be handed on.
    pub fn meaning(&mut self, n: &str, at: Addr) -> Option<Val> {
        if let Some((_, v)) = self.scope.iter().rev().find(|s| s.0 == n) {
            return Some(v.clone());
        }
        if let Some(f) = self.named(n) {
            if self.nested > 60 {
                return Some(V::Err(E::Num).into());
            }
            self.nested += 1;
            let scope = std::mem::take(&mut self.scope);
            let v = match parse(&f, self, at.s) {
                Ok(e) => self.eval(&e, at),
                Err(_) => V::Err(E::Name).into(),
            };
            self.scope = scope;
            self.nested -= 1;
            return Some(v);
        }
        crate::funcs::known(n).then(|| Val::Fun(Arc::new(Fun::Built(n.into()))))
    }
    /// Runs a LAMBDA, or a function handed on by name.
    pub fn apply_fun(&mut self, f: &Val, args: Vec<Val>, at: Addr) -> Val {
        let Val::Fun(f) = f else { return V::Err(E::Value).into() };
        match &**f {
            Fun::Built(n) => {
                let args: Vec<Expr> = args.into_iter().map(|a| Expr::Put(a.into())).collect();
                self.call(n, &args, at)
            }
            Fun::Own(names, body, known) => {
                if args.len() > names.len() || self.nested > 150 {
                    return V::Err(if args.len() > names.len() { E::Value } else { E::Num }).into();
                }
                self.nested += 1;
                let mut scope = known.clone();
                let mut args = args.into_iter();
                // One left out counts as empty; ISOMITTED asks for it.
                scope.extend(names.iter().map(|n| (n.clone(), args.next().unwrap_or(Val::Many(OMITTED)))));
                let old = std::mem::replace(&mut self.scope, scope);
                let v = self.eval(body, at);
                self.scope = old;
                self.nested -= 1;
                v
            }
        }
    }
    pub fn eval(&mut self, e: &Expr, at: Addr) -> Val {
        match e {
            Expr::Val(v) => Val::One(v.clone()),
            Expr::Missing => Val::One(V::Blank),
            Expr::Many(g) => Val::Many(g.clone()),
            Expr::Ref(r) => Val::Ref(*r),
            Expr::Name(n) => self.meaning(n, at).unwrap_or(V::Err(E::Name).into()),
            Expr::Put(v) => (**v).clone(),
            Expr::Span(l) => match l.first() {
                Some(e) => self.eval(e, at),
                None => V::Err(E::Ref).into(),
            },
            Expr::Reach(a, b) => match (self.eval(a, at), self.eval(b, at)) {
                (Val::Ref(a), Val::Ref(b)) if a.s == b.s => Val::Ref(Rng {
                    s: a.s,
                    c0: a.c0.min(b.c0),
                    r0: a.r0.min(b.r0),
                    c1: a.c1.max(b.c1),
                    r1: a.r1.max(b.r1),
                }),
                _ => V::Err(E::Ref).into(),
            },
            Expr::Cross(a, b) => match (self.eval(a, at), self.eval(b, at)) {
                (Val::Ref(a), Val::Ref(b)) => {
                    let r =
                        Rng { s: a.s, c0: a.c0.max(b.c0), r0: a.r0.max(b.r0), c1: a.c1.min(b.c1), r1: a.r1.min(b.r1) };
                    if a.s == b.s && r.c0 <= r.c1 && r.r0 <= r.r1 { Val::Ref(r) } else { V::Err(E::Null).into() }
                }
                (Val::One(V::Err(e)), _) | (_, Val::One(V::Err(e))) => V::Err(e).into(),
                _ => V::Err(E::Value).into(),
            },
            Expr::At(a) => {
                let v = self.eval(a, at);
                self.one(v, at).into()
            }
            Expr::Apply(f, args) => {
                let f = self.eval(f, at);
                let args = args.iter().map(|a| self.eval(a, at)).collect();
                self.apply_fun(&f, args, at)
            }
            Expr::Neg(a) => {
                let a = self.eval(a, at);
                self.both(a, V::Blank.into(), |a, _| V::from(a.num().map(|n| if n == 0. { 0. } else { -n })))
            }
            Expr::Pct(a) => {
                let a = self.eval(a, at);
                self.both(a, V::Blank.into(), |a, _| V::from(a.num().map(|n| n / 100.)))
            }
            Expr::Op(o, a, b) => {
                let (a, b) = (self.eval(a, at), self.eval(b, at));
                self.both(a, b, |a, b| operate(o, a, b))
            }
            Expr::Call(n, args) => self.call(n, args, at),
        }
    }
    /// The content of a cell worked out: a formula or a typed value.
    pub fn work(&mut self, text: &str, at: Addr) -> V {
        if text.len() > 1 && text.starts_with('=') { self.run(text, at) } else { read(text).0 }
    }
}
