//! Functions that give or take whole tables, LET and LAMBDA, database functions, and newer text functions.
use crate::{
    book::Book,
    calc::{Addr, E, Expr, Fun, Grid, OMITTED, Rng, V, Val, letters, quoted},
    fmt,
    funcs::{R, alike, low, n, random, rule, s, total, wild},
};
use std::{cmp::Ordering, sync::Arc};

pub const LIST: &[(&str, &str, &str)] = &[
    ("ANCHORARRAY", "cell", "All cells filled by the formula in a cell, the same as A1#"),
    ("AREAS", "reference", "Number of ranges in a reference"),
    ("ARRAYTOTEXT", "array, [format]", "A whole table as one text"),
    ("BYCOL", "array, lambda", "One result for each column"),
    ("BYROW", "array, lambda", "One result for each row"),
    ("CELL", "info_type, [reference]", "Facts about a cell: address, row, col, contents, type, width"),
    ("CHOOSECOLS", "array, col_num1, ...", "Picks columns of a table"),
    ("CHOOSEROWS", "array, row_num1, ...", "Picks rows of a table"),
    ("DAVERAGE", "database, field, criteria", "Average of the records that fit"),
    ("DCOUNT", "database, field, criteria", "Counts numbers in the records that fit"),
    ("DCOUNTA", "database, field, criteria", "Counts filled cells in the records that fit"),
    ("DGET", "database, field, criteria", "The one record that fits"),
    ("DMAX", "database, field, criteria", "Largest of the records that fit"),
    ("DMIN", "database, field, criteria", "Smallest of the records that fit"),
    ("DPRODUCT", "database, field, criteria", "Multiplies the records that fit"),
    ("DROP", "array, rows, [columns]", "Leaves out rows or columns at an edge"),
    ("DSTDEV", "database, field, criteria", "Standard deviation of the records that fit, sample"),
    ("DSTDEVP", "database, field, criteria", "Standard deviation of the records that fit, all"),
    ("DSUM", "database, field, criteria", "Adds the records that fit"),
    ("DVAR", "database, field, criteria", "Variance of the records that fit, sample"),
    ("DVARP", "database, field, criteria", "Variance of the records that fit, all"),
    ("ENCODEURL", "text", "Text made safe for a web address"),
    ("EXPAND", "array, rows, [columns], [pad_with]", "Makes a table larger"),
    ("FILTER", "array, include, [if_empty]", "Only the rows or columns that fit"),
    ("HSTACK", "array1, [array2], ...", "Puts tables side by side"),
    ("HYPERLINK", "link_location, [friendly_name]", "A link to click: a web page, or #Sheet1!A1"),
    ("INFO", "type_text", "Facts about the program"),
    ("ISOMITTED", "argument", "TRUE when a LAMBDA was not given this value"),
    ("LAMBDA", "[parameter1], ..., calculation", "Makes your own function"),
    ("LET", "name1, value1, ..., calculation", "Gives names to values inside a formula"),
    ("MAKEARRAY", "rows, cols, lambda", "A table worked out cell by cell"),
    ("MAP", "array1, ..., lambda", "Works out each value of a table"),
    ("MDETERM", "array", "Determinant of a square table"),
    ("MINVERSE", "array", "Inverse of a square table"),
    ("MMULT", "array1, array2", "Product of two tables"),
    ("MUNIT", "dimension", "Table with 1 on its diagonal"),
    ("RANDARRAY", "[rows], [columns], [min], [max], [integer]", "Table of random numbers"),
    ("REDUCE", "[initial_value], array, lambda", "Goes through a table to one result"),
    ("REGEXEXTRACT", "text, pattern, [return_mode], [case]", "Takes out what fits a pattern"),
    ("REGEXREPLACE", "text, pattern, replacement, [occurrence], [case]", "Replaces what fits a pattern"),
    ("REGEXTEST", "text, pattern, [case]", "TRUE when a pattern is found"),
    ("SCAN", "[initial_value], array, lambda", "Like REDUCE, showing every step"),
    ("SEQUENCE", "rows, [columns], [start], [step]", "Numbers in a row: 1, 2, 3 ..."),
    ("SHEET", "[value]", "Number of a sheet"),
    ("SHEETS", "[reference]", "How many sheets there are"),
    ("SORT", "array, [sort_index], [sort_order], [by_col]", "A table in order"),
    ("SORTBY", "array, by_array1, [sort_order1], ...", "A table in the order of other values"),
    ("TAKE", "array, rows, [columns]", "Rows or columns at an edge"),
    ("TEXTAFTER", "text, delimiter, [instance], [match_mode], [match_end], [if_not_found]", "Text after a mark"),
    ("TEXTBEFORE", "text, delimiter, [instance], [match_mode], [match_end], [if_not_found]", "Text before a mark"),
    (
        "TEXTSPLIT",
        "text, col_delimiter, [row_delimiter], [ignore_empty], [match_mode], [pad_with]",
        "Cuts text into cells",
    ),
    ("TOCOL", "array, [ignore], [scan_by_column]", "A table as one column"),
    ("TOROW", "array, [ignore], [scan_by_column]", "A table as one row"),
    ("TRANSPOSE", "array", "Turns rows into columns"),
    ("TRIMRANGE", "range, [trim_rows], [trim_cols]", "Leaves out empty edges"),
    ("UNIQUE", "array, [by_col], [exactly_once]", "Every value once"),
    ("VALUETOTEXT", "value, [format]", "Any value as text"),
    ("VSTACK", "array1, [array2], ...", "Puts tables under each other"),
    ("WRAPCOLS", "vector, wrap_count, [pad_with]", "Folds a list into columns"),
    ("WRAPROWS", "vector, wrap_count, [pad_with]", "Folds a list into rows"),
];

/// Largest table a function may give.
const MOST: usize = 2_000_000;
fn table(w: usize, h: usize, f: impl FnMut(usize, usize) -> V) -> R<Val> {
    let mut f = f;
    if w == 0 || h == 0 {
        return Err(E::Calc);
    }
    if w.saturating_mul(h) > MOST {
        return Err(E::Num);
    }
    let mut v = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            v.push(f(x, y));
        }
    }
    Ok(Val::Many(Grid { w, h, v }))
}
/// Rows (or columns) of a table picked by their places.
fn pick(g: &Grid, places: &[usize], cols: bool) -> R<Val> {
    if cols {
        table(places.len(), g.h, |x, y| g.at2(places[x], y))
    } else {
        table(g.w, places.len(), |x, y| g.at2(x, places[y]))
    }
}
impl Grid {
    /// The value at a place, without repeating single rows.
    fn at2(&self, x: usize, y: usize) -> V {
        if x < self.w && y < self.h { self.v[y * self.w + x].clone() } else { V::Err(E::Na) }
    }
}
/// Order for sorting: empty cells and errors stay last, whichever way it goes.
pub fn sorted(a: &V, b: &V, down: bool) -> Ordering {
    let last = |v: &V| u8::from(matches!(v, V::Err(_))) + 2 * u8::from(*v == V::Blank);
    last(a).cmp(&last(b)).then_with(|| if down { b.order(a) } else { a.order(b) })
}
/// A value as it would be typed: text in quotes.
fn strict(v: &V) -> String {
    match v {
        V::Str(t) => format!("\"{}\"", t.replace('"', "\"\"")),
        V::Err(e) => e.text().into(),
        v => v.text().map_or(String::new(), |t| t.to_string()),
    }
}
fn loose(v: &V) -> String {
    match v {
        V::Err(e) => e.text().into(),
        v => v.text().map_or(String::new(), |t| t.to_string()),
    }
}
fn pattern(p: &str, small: bool) -> R<regex::Regex> {
    regex::RegexBuilder::new(p).case_insensitive(small).size_limit(1 << 22).build().map_err(|_| E::Value)
}
/// The rows of numbers of a square or other table.
fn numbers(g: &Grid) -> R<Vec<Vec<f64>>> {
    let one = |v: &V| match v {
        V::Num(x) => Ok(*x),
        V::Err(e) => Err(*e),
        _ => Err(E::Value),
    };
    (0..g.h).map(|y| (0..g.w).map(|x| one(&g.v[y * g.w + x])).collect()).collect()
}
/// Solves by elimination: gives the determinant and turns `b` into the answer.
pub fn eliminate(m: &mut [Vec<f64>], b: &mut [Vec<f64>]) -> f64 {
    let (k, mut det) = (m.len(), 1.);
    for i in 0..k {
        let best = (i..k).max_by(|x, y| m[*x][i].abs().total_cmp(&m[*y][i].abs())).unwrap_or(i);
        if m[best][i].abs() < 1e-300 {
            return 0.;
        }
        if best != i {
            m.swap(best, i);
            b.swap(best, i);
            det = -det;
        }
        det *= m[i][i];
        for y in 0..k {
            if y == i {
                continue;
            }
            let f = m[y][i] / m[i][i];
            if f != 0. {
                for x in i..k {
                    m[y][x] -= f * m[i][x];
                }
                for x in 0..b[y].len() {
                    b[y][x] -= f * b[i][x];
                }
            }
        }
    }
    for i in 0..k {
        let d = m[i][i];
        b[i].iter_mut().for_each(|v| *v /= d);
    }
    det
}

/// Places where one of the marks stands in a text: start and length, in characters.
fn marks(t: &[char], marks: &[Vec<char>], small: bool) -> Vec<(usize, usize)> {
    let same = |a: &char, b: &char| a == b || small && a.to_lowercase().eq(b.to_lowercase());
    let (mut out, mut i) = (vec![], 0);
    while i < t.len() {
        let hit = marks.iter().filter(|m| !m.is_empty() && t[i..].len() >= m.len());
        let hit = hit.filter(|m| m.iter().zip(&t[i..]).all(|(a, b)| same(a, b))).map(|m| m.len()).max();
        match hit {
            Some(k) => {
                out.push((i, k));
                i += k;
            }
            None => i += 1,
        }
    }
    out
}

/// Functions of single values.
pub fn single(name: &str, a: &[V]) -> Option<R<V>> {
    let text = |i: usize| a.get(i).map_or(Err(E::Value), V::text);
    let or = |i: usize, d: f64| a.get(i).map_or(Ok(d), |v| if *v == V::Blank { Ok(d) } else { v.num() });
    Some(match name {
        "ENCODEURL" => text(0).map(|t| {
            let plain = |b: u8| b.is_ascii_alphanumeric() || b"-_.~!*'()".contains(&b);
            s(t.bytes()
                .map(|b| if plain(b) { (b as char).to_string() } else { format!("%{b:02X}") })
                .collect::<String>())
        }),
        "VALUETOTEXT" => or(1, 0.).map(|k| {
            let v = a.first().unwrap_or(&V::Blank);
            s(if k == 0. { loose(v) } else { strict(v) })
        }),
        "HYPERLINK" => match a.get(1).or(a.first()) {
            Some(V::Err(e)) => Err(*e),
            Some(v) => Ok(if *v == V::Blank { V::Num(0.) } else { v.clone() }),
            None => Err(E::Value),
        },
        "REGEXTEST" => (|| Ok(V::Bool(pattern(&text(1)?, or(2, 0.)? != 0.)?.is_match(&text(0)?))))(),
        "REGEXREPLACE" => (|| {
            let (t, r, k) = (text(0)?, pattern(&text(1)?, or(4, 0.)? != 0.)?, or(3, 0.)?.trunc() as i64);
            // $1 must not swallow the letters after it.
            let to = regex::Regex::new(r"\$(\d+)").map_err(|_| E::Value)?.replace_all(&text(2)?, "$${$1}").into_owned();
            if k == 0 {
                return Ok(s(r.replace_all(&t, to.as_str())));
            }
            let all: Vec<_> = r.captures_iter(&t).collect();
            let i = if k > 0 { k - 1 } else { all.len() as i64 + k };
            let Some(c) = usize::try_from(i).ok().and_then(|i| all.get(i)) else { return Ok(V::Str(t)) };
            let m = c.get(0).ok_or(E::Value)?;
            let mut new = String::new();
            c.expand(&to, &mut new);
            Ok(s(format!("{}{new}{}", &t[..m.start()], &t[m.end()..])))
        })(),
        _ => return None,
    })
}

/// Which arguments of a function mean one value each: given a table there, the function works once for each value.
pub fn lifted(name: &str, i: usize) -> bool {
    match name {
        "VLOOKUP" | "HLOOKUP" => i == 0 || i == 2,
        "MATCH" | "XMATCH" | "XLOOKUP" | "LOOKUP" | "RANK" | "RANK.EQ" | "RANK.AVG" | "PERCENTOF" => i == 0,
        "COUNTIF" | "SUMIF" | "AVERAGEIF" | "LARGE" | "SMALL" | "PERCENTILE" | "PERCENTILE.INC" | "PERCENTILE.EXC"
        | "QUARTILE" | "QUARTILE.INC" | "QUARTILE.EXC" | "PERCENTRANK" | "PERCENTRANK.INC" | "PERCENTRANK.EXC"
        | "TRIMMEAN" => i == 1,
        "COUNTIFS" => i % 2 == 1,
        "SUMIFS" | "AVERAGEIFS" | "MAXIFS" | "MINIFS" => i > 0 && i % 2 == 0,
        "INDEX" => i == 1 || i == 2,
        "TEXTBEFORE" | "TEXTAFTER" | "REGEXEXTRACT" | "FORECAST" | "FORECAST.LINEAR" => i == 0,
        _ => false,
    }
}
/// Functions that may give several values even when they are given single ones.
fn gives(name: &str) -> bool {
    LIST.iter().any(|f| f.0 == name && !f.0.starts_with('D') || name == "DROP")
        && !["AREAS", "ARRAYTOTEXT", "CELL", "INFO", "SHEET", "SHEETS", "MDETERM", "ISOMITTED"].contains(&name)
        && single(name, &[]).is_none()
        || ["INDEX", "OFFSET", "INDIRECT", "XLOOKUP", "MODE.MULT", "FREQUENCY", "LINEST", "LOGEST", "TREND", "GROWTH"]
            .contains(&name)
        || name == "CHOOSE"
}
/// Can this formula fill more than one cell? When unsure, yes.
pub fn may(e: &Expr) -> bool {
    match e {
        Expr::Val(_) | Expr::Missing | Expr::At(_) => false,
        Expr::Many(g) => g.v.len() > 1,
        Expr::Ref(r) => r.w() > 1 || r.h() > 1,
        Expr::Neg(a) | Expr::Pct(a) => may(a),
        Expr::Op(_, a, b) => may(a) || may(b),
        Expr::Name(_) | Expr::Span(_) | Expr::Reach(..) | Expr::Cross(..) | Expr::Apply(..) | Expr::Put(_) => true,
        Expr::Call(n, args) => {
            if gives(n) || !crate::funcs::known(n) {
                return true;
            }
            if args.iter().enumerate().any(|(i, a)| lifted(n, i) && may(a)) {
                return true;
            }
            crate::funcs::simple(n) && args.iter().any(may)
        }
    }
}

impl Book {
    fn table_of(&mut self, a: &[Val], i: usize) -> R<Grid> {
        let g = self.grid(a.get(i).ok_or(E::Value)?.clone());
        if g.v.len() == 1
            && let V::Err(e) = g.v[0]
        {
            return Err(e);
        }
        Ok(g)
    }
    /// A number that may be left out, also as an empty place between two commas.
    fn opt(&mut self, args: &[Expr], a: &[Val], i: usize, d: f64, at: Addr) -> R<f64> {
        match (args.get(i), a.get(i)) {
            (Some(Expr::Missing) | None, _) | (_, None) => Ok(d),
            (_, Some(Val::Many(g))) if g.w == 0 => Ok(d),
            (_, Some(v)) => self.one(v.clone(), at).num(),
        }
    }
    fn given(args: &[Expr], a: &[Val], i: usize) -> bool {
        a.get(i).is_some() && !matches!(args.get(i), Some(Expr::Missing) | None)
    }

    /// Functions that do not work out all their arguments beforehand.
    pub fn lazy_more(&mut self, name: &str, args: &[Expr], at: Addr) -> Option<R<Val>> {
        Some(match name {
            "LET" => (|| {
                let (last, pairs) = args.split_last().ok_or(E::Value)?;
                if pairs.is_empty() || pairs.len() % 2 != 0 {
                    return Err(E::Value);
                }
                let depth = self.scope.len();
                let mut bad = false;
                for p in pairs.as_chunks::<2>().0 {
                    let Expr::Name(n) = &p[0] else {
                        bad = true;
                        break;
                    };
                    let v = self.eval(&p[1], at);
                    self.scope.push((n.clone(), v));
                }
                let v = if bad { Err(E::Name) } else { Ok(self.eval(last, at)) };
                self.scope.truncate(depth);
                v
            })(),
            "LAMBDA" => (|| {
                let (body, names) = args.split_last().ok_or(E::Value)?;
                let names = names.iter().map(|n| if let Expr::Name(n) = n { Ok(n.clone()) } else { Err(E::Value) });
                Ok(Val::Fun(Arc::new(Fun::Own(names.collect::<R<_>>()?, body.clone(), self.scope.clone()))))
            })(),
            _ => return None,
        })
    }

    pub fn many_more(&mut self, name: &str, args: &[Expr], a: &[Val], at: Addr) -> Option<R<Val>> {
        let one = |v: R<f64>| Ok(Val::One(V::from(v)));
        Some(match name {
            "FILTER" => (|| {
                let (g, t) = (self.table_of(a, 0)?, self.table_of(a, 1)?);
                let cols = t.h == 1 && t.w == g.w && !(t.w == 1 && g.h == 1);
                if !cols && !(t.w == 1 && t.h == g.h) {
                    return Err(E::Value);
                }
                let mut keep = vec![];
                for (i, v) in t.v.iter().enumerate() {
                    if v.truth()? {
                        keep.push(i);
                    }
                }
                if keep.is_empty() {
                    return if Self::given(args, a, 2) { Ok(a[2].clone()) } else { Err(E::Calc) };
                }
                pick(&g, &keep, cols)
            })(),
            "SORT" => (|| {
                let g = self.table_of(a, 0)?;
                let cols = self.opt(args, a, 3, 0., at)? != 0.;
                let keys = if Self::given(args, a, 1) { self.grid(a[1].clone()).v } else { vec![V::Num(1.)] };
                let ways = if Self::given(args, a, 2) { self.grid(a[2].clone()).v } else { vec![V::Num(1.)] };
                let mut by = vec![];
                for (i, k) in keys.iter().enumerate() {
                    let k = k.num()?.trunc();
                    let way = ways.get(i).or(ways.first().filter(|_| ways.len() == 1)).ok_or(E::Value)?.num()?;
                    if k < 1. || k > if cols { g.h } else { g.w } as f64 || way.abs() != 1. {
                        return Err(E::Value);
                    }
                    by.push((k as usize - 1, way < 0.));
                }
                let mut order: Vec<usize> = (0..if cols { g.w } else { g.h }).collect();
                let v = |i: usize, k: usize| if cols { &g.v[k * g.w + i] } else { &g.v[i * g.w + k] };
                order.sort_by(|x, y| {
                    by.iter().fold(Ordering::Equal, |o, (k, down)| o.then_with(|| sorted(v(*x, *k), v(*y, *k), *down)))
                });
                pick(&g, &order, cols)
            })(),
            "SORTBY" => (|| {
                let g = self.table_of(a, 0)?;
                let mut by = vec![];
                let mut i = 1;
                while i < a.len() {
                    let k = self.grid(a[i].clone());
                    let way = self.opt(args, a, i + 1, 1., at)?;
                    if way.abs() != 1. || k.w != 1 && k.h != 1 {
                        return Err(E::Value);
                    }
                    by.push((k, way < 0.));
                    i += 2;
                }
                let first = &by.first().ok_or(E::Value)?.0;
                let cols = first.h == 1 && first.w == g.w && g.h != 1 || first.h == 1 && g.h == 1 && first.w > 1;
                let len = if cols { g.w } else { g.h };
                if by.iter().any(|k| k.0.v.len() != len) {
                    return Err(E::Value);
                }
                let mut order: Vec<usize> = (0..len).collect();
                order.sort_by(|x, y| {
                    by.iter().fold(Ordering::Equal, |o, (k, down)| o.then_with(|| sorted(&k.v[*x], &k.v[*y], *down)))
                });
                pick(&g, &order, cols)
            })(),
            "UNIQUE" => (|| {
                let g = self.table_of(a, 0)?;
                let cols = self.opt(args, a, 1, 0., at)? != 0.;
                let once = self.opt(args, a, 2, 0., at)? != 0.;
                let (len, wide) = if cols { (g.w, g.h) } else { (g.h, g.w) };
                let mut seen: std::collections::HashMap<String, usize> = Default::default();
                let mut keep: Vec<(usize, u32)> = vec![];
                for i in 0..len {
                    let line = (0..wide).map(|k| if cols { &g.v[k * g.w + i] } else { &g.v[i * g.w + k] });
                    let k: String = line.map(|v| strict(v).to_lowercase() + "\u{1}").collect();
                    let at = *seen.entry(k).or_insert(keep.len());
                    if at == keep.len() { keep.push((i, 1)) } else { keep[at].1 += 1 }
                }
                let keep: Vec<usize> = keep.into_iter().filter(|k| !once || k.1 == 1).map(|k| k.0).collect();
                pick(&g, &keep, cols)
            })(),
            "SEQUENCE" => (|| {
                let (h, w) = (self.opt(args, a, 0, 1., at)?.trunc(), self.opt(args, a, 1, 1., at)?.trunc());
                let (from, by) = (self.opt(args, a, 2, 1., at)?, self.opt(args, a, 3, 1., at)?);
                if h < 0. || w < 0. {
                    return Err(E::Value);
                }
                let w = w as usize;
                table(w, h as usize, |x, y| n(fmt::snap(from + by * (y * w + x) as f64)))
            })(),
            "RANDARRAY" => (|| {
                let (h, w) = (self.opt(args, a, 0, 1., at)?.trunc(), self.opt(args, a, 1, 1., at)?.trunc());
                let (lo, hi) = (self.opt(args, a, 2, 0., at)?, self.opt(args, a, 3, 1., at)?);
                let whole = self.opt(args, a, 4, 0., at)? != 0.;
                if h < 0. || w < 0. || lo > hi || whole && (lo.fract() != 0. || hi.fract() != 0.) {
                    return Err(E::Value);
                }
                table(w as usize, h as usize, |_, _| {
                    n(if whole { lo + (random() * (hi - lo + 1.)).floor() } else { lo + random() * (hi - lo) })
                })
            })(),
            "TRANSPOSE" => (|| {
                let g = self.table_of(a, 0)?;
                table(g.h, g.w, |x, y| g.at2(y, x))
            })(),
            "HSTACK" | "VSTACK" => {
                let mut run = || {
                    let list: Vec<Grid> = a.iter().map(|v| self.grid(v.clone())).filter(|g| !g.v.is_empty()).collect();
                    let (w, h) = if name == "HSTACK" {
                        (list.iter().map(|g| g.w).sum(), list.iter().map(|g| g.h).max().unwrap_or(0))
                    } else {
                        (list.iter().map(|g| g.w).max().unwrap_or(0), list.iter().map(|g| g.h).sum())
                    };
                    table(w, h, |x, y| {
                        let (mut x, mut y) = (x, y);
                        for g in &list {
                            if name == "HSTACK" {
                                if x < g.w {
                                    return g.at2(x, y);
                                }
                                x -= g.w;
                            } else {
                                if y < g.h {
                                    return g.at2(x, y);
                                }
                                y -= g.h;
                            }
                        }
                        V::Err(E::Na)
                    })
                };
                run()
            }
            "TAKE" | "DROP" => (|| {
                let g = self.table_of(a, 0)?;
                let mut part = |i: usize, len: usize| -> R<Vec<usize>> {
                    if !Self::given(args, a, i) {
                        return Ok((0..len).collect());
                    }
                    let k = self.opt(args, a, i, 0., at)?.trunc();
                    let m = (k.abs() as usize).min(len);
                    let r = match (name == "TAKE", k < 0.) {
                        (true, false) => 0..m,
                        (true, true) => len - m..len,
                        (false, false) => m..len,
                        _ => 0..len - m,
                    };
                    if r.is_empty() { Err(E::Calc) } else { Ok(r.collect()) }
                };
                let (rows, cols) = (part(1, g.h)?, part(2, g.w)?);
                table(cols.len(), rows.len(), |x, y| g.at2(cols[x], rows[y]))
            })(),
            "CHOOSEROWS" | "CHOOSECOLS" => (|| {
                let g = self.table_of(a, 0)?;
                let cols = name == "CHOOSECOLS";
                let len = if cols { g.w } else { g.h } as f64;
                let mut keep = vec![];
                for v in a.get(1..).unwrap_or(&[]) {
                    for v in self.grid(v.clone()).v {
                        let k = v.num()?.trunc();
                        if k == 0. || k.abs() > len {
                            return Err(E::Value);
                        }
                        keep.push(if k > 0. { k - 1. } else { len + k } as usize);
                    }
                }
                if keep.is_empty() { Err(E::Value) } else { pick(&g, &keep, cols) }
            })(),
            "EXPAND" => (|| {
                let g = self.table_of(a, 0)?;
                let h = self.opt(args, a, 1, g.h as f64, at)?.trunc();
                let w = self.opt(args, a, 2, g.w as f64, at)?.trunc();
                let pad = if a.len() > 3 { self.one(a[3].clone(), at) } else { V::Err(E::Na) };
                if h < g.h as f64 || w < g.w as f64 {
                    return Err(E::Value);
                }
                table(w as usize, h as usize, |x, y| if x < g.w && y < g.h { g.at2(x, y) } else { pad.clone() })
            })(),
            "TOROW" | "TOCOL" => (|| {
                let g = self.table_of(a, 0)?;
                let (skip, cols) = (self.opt(args, a, 1, 0., at)?, self.opt(args, a, 2, 0., at)? != 0.);
                let list = (0..g.v.len()).map(|i| if cols { g.at2(i / g.h, i % g.h) } else { g.v[i].clone() });
                let keep = |v: &V| match v {
                    V::Blank => skip != 1. && skip != 3.,
                    V::Err(_) => skip != 2. && skip != 3.,
                    _ => true,
                };
                let v: Vec<V> = list.filter(keep).collect();
                let k = v.len();
                let (w, h) = if name == "TOROW" { (k, 1) } else { (1, k) };
                if k == 0 { Err(E::Calc) } else { Ok(Val::Many(Grid { w, h, v })) }
            })(),
            "WRAPROWS" | "WRAPCOLS" => (|| {
                let g = self.table_of(a, 0)?;
                let k = self.opt(args, a, 1, 0., at)?.trunc();
                if g.w != 1 && g.h != 1 {
                    return Err(E::Value);
                }
                if k < 1. {
                    return Err(E::Num);
                }
                let pad = if a.len() > 2 { self.one(a[2].clone(), at) } else { V::Err(E::Na) };
                let k = k.min(MOST as f64) as usize;
                let lines = g.v.len().div_ceil(k);
                let get = |i: usize| g.v.get(i).cloned().unwrap_or(pad.clone());
                if name == "WRAPROWS" {
                    table(k, lines, |x, y| get(y * k + x))
                } else {
                    table(lines, k, |x, y| get(x * k + y))
                }
            })(),
            "TRIMRANGE" => (|| {
                let g = self.table_of(a, 0)?;
                let (ry, rx) = (self.opt(args, a, 1, 3., at)? as u8, self.opt(args, a, 2, 3., at)? as u8);
                let row = |y: usize| (0..g.w).any(|x| g.v[y * g.w + x] != V::Blank);
                let col = |x: usize| (0..g.h).any(|y| g.v[y * g.w + x] != V::Blank);
                let span = |k: u8, len: usize, full: &dyn Fn(usize) -> bool| {
                    let (first, last) = ((0..len).find(|i| full(*i))?, (0..len).rfind(|i| full(*i))?);
                    Some((if k & 1 != 0 { first } else { 0 }, if k & 2 != 0 { last } else { len - 1 }))
                };
                let (Some((y0, y1)), Some((x0, x1))) = (span(ry, g.h, &row), span(rx, g.w, &col)) else {
                    return Err(E::Ref);
                };
                Ok(match &a[0] {
                    Val::Ref(r) => Val::Ref(Rng {
                        s: r.s,
                        c0: r.c0 + x0 as u32,
                        c1: r.c0 + x1 as u32,
                        r0: r.r0 + y0 as u32,
                        r1: r.r0 + y1 as u32,
                    }),
                    _ => table(x1 - x0 + 1, y1 - y0 + 1, |x, y| g.at2(x0 + x, y0 + y))?,
                })
            })(),
            "MAP" => (|| {
                let (f, lists) = a.split_last().ok_or(E::Value)?;
                let g: Vec<Grid> = lists.iter().map(|v| self.grid(v.clone())).collect();
                let (w, h) = g.iter().fold((0, 0), |m, g| (m.0.max(g.w), m.1.max(g.h)));
                table(w, h, |x, y| {
                    let v = g.iter().map(|g| Val::One(g.at2(x, y))).collect();
                    let r = self.apply_fun(f, v, at);
                    single_or_calc(self, r, at)
                })
            })(),
            "BYROW" | "BYCOL" => (|| {
                let g = self.table_of(a, 0)?;
                let f = a.get(1).ok_or(E::Value)?;
                let rows = name == "BYROW";
                let k = if rows { g.h } else { g.w };
                table(if rows { 1 } else { k }, if rows { k } else { 1 }, |x, y| {
                    let part = match (&a[0], rows) {
                        (Val::Ref(r), true) => Val::Ref(Rng { r0: r.r0 + y as u32, r1: r.r0 + y as u32, ..*r }),
                        (Val::Ref(r), _) => Val::Ref(Rng { c0: r.c0 + x as u32, c1: r.c0 + x as u32, ..*r }),
                        (_, true) => Val::Many(Grid { w: g.w, h: 1, v: g.v[y * g.w..(y + 1) * g.w].to_vec() }),
                        _ => Val::Many(Grid { w: 1, h: g.h, v: (0..g.h).map(|i| g.at2(x, i)).collect() }),
                    };
                    let r = self.apply_fun(f, vec![part], at);
                    single_or_calc(self, r, at)
                })
            })(),
            "REDUCE" | "SCAN" => (|| {
                let (list, f) = match a {
                    [_, l, f] => (l, f),
                    _ => return Err(E::Value),
                };
                let g = self.grid(list.clone());
                let mut now = if Self::given(args, a, 0) { a[0].clone() } else { Val::One(V::Blank) };
                let mut steps = vec![];
                for (i, v) in g.v.iter().enumerate() {
                    now = if i == 0 && !Self::given(args, a, 0) {
                        Val::One(v.clone())
                    } else {
                        self.apply_fun(f, vec![now, Val::One(v.clone())], at)
                    };
                    if name == "SCAN" {
                        let v = single_or_calc(self, now, at);
                        steps.push(v.clone());
                        now = Val::One(v);
                    }
                }
                Ok(if name == "SCAN" { Val::Many(Grid { v: steps, ..g }) } else { now })
            })(),
            "MAKEARRAY" => (|| {
                let (h, w) = (self.opt(args, a, 0, 0., at)?.trunc(), self.opt(args, a, 1, 0., at)?.trunc());
                let f = a.get(2).ok_or(E::Value)?;
                if h < 1. || w < 1. {
                    return Err(E::Value);
                }
                table(w as usize, h as usize, |x, y| {
                    let r = self.apply_fun(f, vec![n(y as f64 + 1.).into(), n(x as f64 + 1.).into()], at);
                    single_or_calc(self, r, at)
                })
            })(),
            "ISOMITTED" => {
                Ok(V::Bool(matches!(a.first(), Some(Val::Many(g)) if g.w == OMITTED.w && g.v.is_empty())).into())
            }
            "MMULT" => (|| {
                let (x, y) = (self.table_of(a, 0)?, self.table_of(a, 1)?);
                if x.w != y.h {
                    return Err(E::Value);
                }
                let (p, q) = (numbers(&x)?, numbers(&y)?);
                table(y.w, x.h, |c, r| n((0..x.w).map(|k| p[r][k] * q[k][c]).sum()))
            })(),
            "MDETERM" | "MINVERSE" => (|| {
                let g = self.table_of(a, 0)?;
                let mut m = numbers(&g)?;
                if g.w != g.h {
                    return Err(E::Value);
                }
                let mut b: Vec<Vec<f64>> =
                    (0..g.h).map(|y| (0..g.w).map(|x| f64::from(u8::from(x == y))).collect()).collect();
                let det = eliminate(&mut m, &mut b);
                if name == "MDETERM" {
                    return one(Ok(fmt::snap(det)));
                }
                if det == 0. { Err(E::Num) } else { table(g.w, g.h, |x, y| n(b[y][x])) }
            })(),
            "MUNIT" => (|| {
                let k = self.opt(args, a, 0, 0., at)?.trunc();
                if k < 1. {
                    return Err(E::Value);
                }
                table(k as usize, k as usize, |x, y| n(f64::from(u8::from(x == y))))
            })(),
            "TEXTSPLIT" => (|| {
                let t: Vec<char> = self.one(a.first().ok_or(E::Value)?.clone(), at).text()?.chars().collect();
                let small = self.opt(args, a, 4, 0., at)? != 0.;
                let skip = self.opt(args, a, 3, 0., at)? != 0.;
                let pad = if Self::given(args, a, 5) { self.one(a[5].clone(), at) } else { V::Err(E::Na) };
                let mut list = |i: usize| -> R<Vec<Vec<char>>> {
                    if !Self::given(args, a, i) {
                        return Ok(vec![]);
                    }
                    self.grid(a[i].clone()).v.iter().map(|v| Ok(v.text()?.chars().collect())).collect()
                };
                let (cols, rows) = (list(1)?, list(2)?);
                if cols.iter().chain(&rows).all(Vec::is_empty) {
                    return Err(E::Value);
                }
                let cut = |t: &[char], m: &[Vec<char>]| {
                    let (mut out, mut from) = (vec![], 0);
                    for (i, k) in marks(t, m, small) {
                        out.push(t[from..i].to_vec());
                        from = i + k;
                    }
                    out.push(t[from..].to_vec());
                    out.retain(|p| !(skip && p.is_empty()));
                    out
                };
                let lines: Vec<Vec<Vec<char>>> = cut(&t, &rows).iter().map(|l| cut(l, &cols)).collect();
                let lines: Vec<_> = lines.into_iter().filter(|l| !l.is_empty()).collect();
                table(lines.iter().map(Vec::len).max().unwrap_or(0), lines.len(), |x, y| {
                    lines[y].get(x).map_or(pad.clone(), |c| s(c.iter().collect::<String>()))
                })
            })(),
            "TEXTBEFORE" | "TEXTAFTER" => (|| {
                let t: Vec<char> = self.one(a.first().ok_or(E::Value)?.clone(), at).text()?.chars().collect();
                let m: Vec<Vec<char>> = self
                    .grid(a.get(1).ok_or(E::Value)?.clone())
                    .v
                    .iter()
                    .map(|v| Ok(v.text()?.chars().collect()))
                    .collect::<R<_>>()?;
                let k = self.opt(args, a, 2, 1., at)?.trunc() as i64;
                let small = self.opt(args, a, 3, 0., at)? != 0.;
                let end = self.opt(args, a, 4, 0., at)? != 0.;
                let before = name == "TEXTBEFORE";
                if k == 0 {
                    return Err(E::Value);
                }
                let part = |r: std::ops::Range<usize>| Ok(s(t[r].iter().collect::<String>()).into());
                if m.iter().any(Vec::is_empty) {
                    let i = if k > 0 { 0 } else { t.len() };
                    return if before { part(0..i) } else { part(i..t.len()) };
                }
                let mut hits = marks(&t, &m, small);
                if end {
                    // The end of the text counts as a mark too.
                    if k > 0 { hits.push((t.len(), 0)) } else { hits.insert(0, (0, 0)) }
                }
                let i = if k > 0 { k - 1 } else { hits.len() as i64 + k };
                match usize::try_from(i).ok().and_then(|i| hits.get(i)) {
                    Some((i, len)) => {
                        if before {
                            part(0..*i)
                        } else {
                            part(i + len..t.len())
                        }
                    }
                    None if Self::given(args, a, 5) => Ok(a[5].clone()),
                    None => Err(E::Na),
                }
            })(),
            "REGEXEXTRACT" => (|| {
                let t = self.one(a.first().ok_or(E::Value)?.clone(), at).text()?;
                let p = self.one(a.get(1).ok_or(E::Value)?.clone(), at).text()?;
                let mode = self.opt(args, a, 2, 0., at)?;
                let p = pattern(&p, self.opt(args, a, 3, 0., at)? != 0.)?;
                let c = p.captures(&t).ok_or(E::Na)?;
                let get = |m: Option<regex::Match>| m.map_or(s(""), |m| s(m.as_str()));
                match mode as i64 {
                    0 => Ok(get(c.get(0)).into()),
                    1 => {
                        let v: Vec<V> = p.find_iter(&t).map(|m| s(m.as_str())).collect();
                        table(v.len(), 1, |x, _| v[x].clone())
                    }
                    2 if c.len() > 1 => table(c.len() - 1, 1, |x, _| get(c.get(x + 1))),
                    _ => Err(E::Value),
                }
            })(),
            "ARRAYTOTEXT" => (|| {
                let g = self.grid(a.first().ok_or(E::Value)?.clone());
                Ok(if self.opt(args, a, 1, 0., at)? == 0. {
                    s(g.v.iter().map(loose).collect::<Vec<_>>().join(", "))
                } else {
                    let rows = g.v.chunks(g.w.max(1)).map(|r| r.iter().map(strict).collect::<Vec<_>>().join(","));
                    s(format!("{{{}}}", rows.collect::<Vec<_>>().join(";")))
                }
                .into())
            })(),
            "ANCHORARRAY" => match a.first() {
                Some(Val::Ref(r)) => {
                    self.owners.get(&Addr { s: r.s, c: r.c0, r: r.r0 }).map(|r| Val::Ref(*r)).ok_or(E::Ref)
                }
                _ => Err(E::Ref),
            },
            "AREAS" => one(if a.iter().all(|v| matches!(v, Val::Ref(_))) { Ok(a.len() as f64) } else { Err(E::Value) }),
            "SHEETS" => one(Ok(if a.is_empty() { self.tabs.len() } else { a.len() } as f64)),
            "SHEET" => match a.first() {
                None => one(Ok(f64::from(at.s) + 1.)),
                Some(Val::Ref(r)) => one(Ok(f64::from(r.s) + 1.)),
                Some(v) => {
                    let t = self.one(v.clone(), at).text();
                    one(t.and_then(|t| self.tab(&t).map(|i| f64::from(i) + 1.).ok_or(E::Na)))
                }
            },
            "INFO" => (|| {
                let t = self.one(a.first().ok_or(E::Value)?.clone(), at).text()?.to_lowercase();
                Ok(match t.as_str() {
                    "system" => s("pcdos"),
                    "osversion" => s("Windows (64-bit) NT 10.00"),
                    "release" => s("16.0"),
                    "recalc" => s("Automatic"),
                    "numfile" => n(self.tabs.len() as f64),
                    "origin" => s("$A:$A$1"),
                    _ => return Err(E::Value),
                }
                .into())
            })(),
            "CELL" => (|| {
                let t = self.one(a.first().ok_or(E::Value)?.clone(), at).text()?.to_lowercase();
                let to = match a.get(1) {
                    Some(Val::Ref(r)) => Addr { s: r.s, c: r.c0, r: r.r0 },
                    None => at,
                    _ => return Err(E::Value),
                };
                let sheet = quoted(&self.tabs[to.s as usize].name);
                let own = |t: String| if to.s == at.s { t } else { format!("{sheet}!{t}") };
                Ok(match t.as_str() {
                    "address" => s(own(format!("${}${}", letters(to.c), to.r))),
                    "row" => n(f64::from(to.r)),
                    "col" => n(f64::from(to.c)),
                    "contents" => {
                        let v = self.value(to);
                        if v == V::Blank { V::Num(0.) } else { v }
                    }
                    "type" => s(match self.value(to) {
                        V::Blank => "b",
                        V::Str(_) => "l",
                        _ => "v",
                    }),
                    "width" => n(f64::from((self.width(to.s, to.c) / 9.).round())),
                    "filename" => s(format!("[Ratio]{}", self.tabs[to.s as usize].name)),
                    "color" | "parentheses" => n(0.),
                    "protect" => n(1.),
                    "prefix" => s(if matches!(self.value(to), V::Str(_)) { "'" } else { "" }),
                    "format" => {
                        let c = self.code(to);
                        let d = c.split_once('.').map_or(0, |p| p.1.chars().take_while(|c| *c == '0').count());
                        s(match c.as_str() {
                            _ if c.eq_ignore_ascii_case("general") => "G".into(),
                            _ if fmt::is_date(&c) => "D4".into(),
                            _ if c.contains('%') => format!("P{d}"),
                            _ if c.contains(',') => format!(",{d}"),
                            _ => format!("F{d}"),
                        })
                    }
                    _ => return Err(E::Value),
                }
                .into())
            })(),
            _ if name.starts_with('D') && LIST.iter().any(|f| f.0 == name) => self.records(name, args, a, at),
            _ => return None,
        })
    }

    /// Database functions: a table with a head row, a field, and a table of rules with the same heads.
    fn records(&mut self, name: &str, args: &[Expr], a: &[Val], at: Addr) -> R<Val> {
        let (g, c) = (self.table_of(a, 0)?, self.table_of(a, 2)?);
        let head = |v: &V| (0..g.w).find(|x| alike(&g.v[*x], v));
        let field = if Self::given(args, a, 1) {
            Some(match self.one(a[1].clone(), at) {
                V::Num(k) if k >= 1. && k <= g.w as f64 => k as usize - 1,
                v => head(&v).ok_or(E::Value)?,
            })
        } else {
            None
        };
        // Text alone means "begins with".
        let test = |v: &V, own: &V| match v {
            V::Str(t) if !t.starts_with(['=', '<', '>']) => {
                let mut p = low(t);
                p.push('*');
                own.text().is_ok_and(|o| wild(&p, &low(&o)))
            }
            v => rule(v)(own),
        };
        let mut hits = vec![];
        for y in 1..g.h {
            let fits = (1..c.h).any(|r| {
                (0..c.w).all(|x| {
                    let v = &c.v[r * c.w + x];
                    *v == V::Blank
                        || match head(&c.v[x]) {
                            Some(k) => test(v, &g.v[y * g.w + k]),
                            // Under a head the table does not have stands a condition of its own.
                            None => v.truth().unwrap_or(false),
                        }
                })
            });
            if fits {
                hits.push(field.map_or(V::Num(1.), |k| g.v[y * g.w + k].clone()));
            }
        }
        if let Some(V::Err(e)) = hits.iter().find(|v| matches!(v, V::Err(_))) {
            return Err(*e);
        }
        if name == "DGET" {
            return match &hits[..] {
                [] => Err(E::Value),
                [v] => Ok(v.clone().into()),
                _ => Err(E::Num),
            };
        }
        if name == "DCOUNTA" {
            return Ok(n(hits.iter().filter(|v| **v != V::Blank).count() as f64).into());
        }
        let mut v: Vec<f64> = hits.iter().filter_map(|v| if let V::Num(x) = v { Some(*x) } else { None }).collect();
        let which = match name {
            "DAVERAGE" => 1,
            "DCOUNT" => 2,
            "DMAX" => 4,
            "DMIN" => 5,
            "DPRODUCT" => 6,
            "DSTDEV" => 7,
            "DSTDEVP" => 8,
            "DSUM" => 9,
            "DVAR" => 10,
            _ => 11,
        };
        Ok(V::from(total(which, &mut v)).into())
    }

    /// Runs a function once for each value of the tables given where it wants single values.
    pub fn lift(&mut self, name: &str, a: &[Val], at: Addr) -> Option<Val> {
        let wide = |v: &Val| v.many() && (self.modern || matches!(v, Val::Many(_)));
        let which: Vec<usize> = (0..a.len()).filter(|i| lifted(name, *i) && wide(&a[*i])).collect();
        if which.is_empty() {
            return None;
        }
        let grids: Vec<Grid> = which.iter().map(|i| self.grid(a[*i].clone())).collect();
        let (w, h) = grids.iter().fold((1, 1), |m, g| (m.0.max(g.w), m.1.max(g.h)));
        let put = |v: Val| Expr::Put(v.into());
        let mut args: Vec<Expr> = a.iter().cloned().map(put).collect();
        let r = table(w, h, |x, y| {
            for (i, g) in which.iter().zip(&grids) {
                args[*i] = put(g.at(x, y).into());
            }
            let v = self.call(name, &args, at);
            let v = self.grid(v);
            v.v.into_iter().next().unwrap_or(V::Blank)
        });
        Some(r.unwrap_or_else(|e| V::Err(e).into()))
    }
}
/// A LAMBDA must give one value for each cell.
fn single_or_calc(b: &mut Book, v: Val, at: Addr) -> V {
    if v.many() { V::Err(E::Calc) } else { b.one(v, at) }
}
