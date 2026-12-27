//! Filters as in Excel: a button on each heading, a list to tick, a condition such as >100. Rows that do not fit are
//! hidden, and stay out of reach of whatever is done to the rows around them.
use crate::{
    book::{Book, Step},
    calc::{Addr, Rng, V, letters},
    chain,
    draw::{Al, Painter, St},
    flow::Kind,
    fmt, grid,
    motion::Id,
    state::{Act, State},
    view::bar,
};
use std::{
    cell::Cell,
    collections::{BTreeMap, BTreeSet, HashSet},
};

#[derive(Clone, Debug, PartialEq)]
pub enum Rule {
    /// What the cells may show; an empty text stands for empty cells.
    Only(BTreeSet<String>),
    Test(&'static str, f64),
}
impl Rule {
    /// A condition as it is typed: >100, <=25, <>0, =5.
    pub fn read(t: &str) -> Option<Rule> {
        let t = t.trim();
        let sign = [">=", "<=", "<>", ">", "<", "="].into_iter().find(|s| t.starts_with(s))?;
        match fmt::read(t[sign.len()..].trim()).0 {
            V::Num(n) => Some(Rule::Test(sign, n)),
            _ => None,
        }
    }
    fn fits(&self, n: Option<f64>, text: &str) -> bool {
        match (self, n) {
            (Rule::Only(l), _) => l.contains(text),
            (Rule::Test(..), None) => false,
            (Rule::Test(s, w), Some(n)) => match *s {
                ">=" => n >= *w,
                "<=" => n <= *w,
                "<>" => n != *w,
                ">" => n > *w,
                "<" => n < *w,
                _ => n == *w,
            },
        }
    }
}
/// The filter of a sheet. `r0` is the row of the headings.
#[derive(Clone, Debug, PartialEq)]
pub struct Sieve {
    pub c0: u32,
    pub r0: u32,
    pub c1: u32,
    pub r1: u32,
    pub rules: BTreeMap<u32, Rule>,
    /// Hidden rows, in order. They change only when the filter is applied, not with every price.
    pub gone: Vec<u32>,
}

/// How many rows stand above `r` when those in `gone` are hidden.
pub fn above(gone: &[u32], r: u32) -> u32 {
    r.saturating_sub(1) - gone.partition_point(|g| *g < r) as u32
}
/// The row with `n` shown rows above it.
pub fn nth(gone: &[u32], n: u32) -> u32 {
    let (mut lo, mut hi) = (0, gone.len());
    while lo < hi {
        let m = (lo + hi) / 2;
        if gone[m] - 1 - m as u32 <= n {
            lo = m + 1;
        } else {
            hi = m;
        }
    }
    n + 1 + lo as u32
}

impl Book {
    pub fn gone(&self, s: u16) -> &[u32] {
        self.tabs.get(s as usize).and_then(|t| t.sieve.as_ref()).map_or(&[], |x| &x.gone)
    }
    pub fn shows(&self, a: Addr) -> bool {
        self.gone(a.s).binary_search(&a.r).is_err()
    }
    /// The rows of a range that are not hidden.
    pub fn rows_of(&self, r: &Rng) -> Vec<u32> {
        (r.r0..=r.r1).filter(|y| self.shows(Addr { s: r.s, c: 1, r: *y })).collect()
    }
    /// What a cell shows, for the list of a filter, and its number.
    fn shown(&mut self, a: Addr) -> (V, String) {
        let v = self.get(a);
        let t = if v == V::Blank { String::new() } else { self.show(a, 20) };
        (v, t)
    }
    /// Finds the rows that do not fit.
    pub fn sift(&mut self, s: u16, x: &mut Sieve) {
        let h = self.extent(s).1;
        // Rows written right under the list belong to it.
        while x.r1 < h && (x.c0..=x.c1).any(|c| !self.text(Addr { s, c, r: x.r1 + 1 }).is_empty()) {
            x.r1 += 1;
        }
        let mut gone = BTreeSet::new();
        for (c, rule) in &x.rules {
            let list: Vec<Addr> = (x.r0 + 1..=x.r1).map(|r| Addr { s, c: *c, r }).collect();
            self.calc(&list);
            for a in list {
                let (v, t) = self.shown(a);
                let n = if let V::Num(n) = v { Some(n) } else { None };
                if !rule.fits(n, &t) {
                    gone.insert(a.r);
                }
            }
        }
        x.gone = gone.into_iter().collect();
    }
    /// The list a new filter is for: the chosen cells, or the block round a single one. The headings are its first
    /// line of text.
    pub fn list_at(&mut self, r: Rng) -> Result<Sieve, String> {
        let t = &self.tabs[r.s as usize];
        if t.built {
            return Err("The sheets made by the app have no filters; the other sheets do".into());
        }
        let s = r.s;
        let new = |c0, r0, c1, r1| Sieve { c0, r0, c1, r1, rules: BTreeMap::new(), gone: vec![] };
        let filled = |b: &Self, c: u32, y: u32| !b.text(Addr { s, c, r: y }).is_empty();
        if t.chain && r.w() * r.h() == 1 {
            // Sheet3 has several blocks under one line of headings.
            let (w, h) = self.extent(s);
            let has = |b: &Self, y: u32| b.option(Addr { s, c: chain::DAY, r: y }).is_some();
            let rows: Vec<u32> = (1..=h.min(1000)).filter(|y| has(self, *y)).collect();
            if let (Some(a), Some(b)) = (rows.first(), rows.last())
                && let Some(head) = (1..*a).rev().find(|y| (4..=7).all(|c| filled(self, c, *y)))
            {
                let cols: Vec<u32> = (1..=w).filter(|c| filled(self, *c, head)).collect();
                return Ok(new(cols[0], head, cols[cols.len() - 1], *b));
            }
        }
        let r = if r.w() * r.h() == 1 { self.region(Addr { s, c: r.c0, r: r.r0 }) } else { self.used(r) };
        let (rows, cols) = (r.r0..=r.r1.min(r.r0 + 4), r.c0..=r.c1);
        let head = rows.clone().find(|y| {
            let list: Vec<V> =
                cols.clone().map(|c| self.get(Addr { s, c, r: *y })).filter(|v| *v != V::Blank).collect();
            list.len() * 2 >= r.w() && list.iter().all(|v| matches!(v, V::Str(_)))
        });
        let head = head.unwrap_or(r.r0);
        if r.r1 <= head {
            return Err("Click a cell inside a list with headings first".into());
        }
        Ok(new(r.c0, head, r.c1, r.r1))
    }
    /// Is this a heading with a filter button?
    pub fn heading(&self, a: Addr) -> Option<&Sieve> {
        let x = self.tabs.get(a.s as usize)?.sieve.as_ref()?;
        (a.r == x.r0 && (x.c0..=x.c1).contains(&a.c)).then_some(x)
    }
    /// Lines of the saved file.
    pub(crate) fn sieve_lines(&self, safe: impl Fn(&str) -> String) -> String {
        let mut out = String::new();
        for t in &self.tabs {
            let Some(x) = &t.sieve else { continue };
            let n = safe(&t.name);
            out += &format!("sieve\t{n}\t{}\t{}\t{}\t{}\n", x.c0, x.r0, x.c1, x.r1);
            for (c, r) in &x.rules {
                match r {
                    Rule::Test(s, v) => out += &format!("rule\t{n}\t{c}\t{s}{v}\n"),
                    Rule::Only(l) => {
                        let l: Vec<String> = l.iter().map(|v| safe(v)).collect();
                        out += &format!("only\t{n}\t{c}\t{}\n", l.join("\t"));
                    }
                }
            }
            if !x.gone.is_empty() {
                let l: Vec<String> = x.gone.iter().map(u32::to_string).collect();
                out += &format!("gone\t{n}\t{}\n", l.join(" "));
            }
        }
        out
    }
}

/// One line of the list under a button.
pub struct Line {
    pub text: String,
    num: Option<f64>,
    pub on: bool,
}
/// The open list of a filter button.
pub struct Sift {
    pub s: u16,
    pub c: u32,
    at: (f32, f32),
    pub lines: Vec<Line>,
    /// Text or condition typed in the search box, and the lines that fit it.
    pub find: String,
    pub seen: Vec<usize>,
    ruled: bool,
    /// Line under the keys: 0 is the one for all.
    sel: Option<usize>,
    top: usize,
    fits: Cell<usize>,
}
impl Sift {
    fn look(&mut self) {
        let f = self.find.trim().to_lowercase();
        let rule = Rule::read(&f);
        let fits = |l: &Line| match &rule {
            Some(r) => r.fits(l.num, &l.text),
            None => f.is_empty() || l.text.to_lowercase().contains(&f),
        };
        self.seen = (0..self.lines.len()).filter(|i| fits(&self.lines[*i])).collect();
        (self.top, self.sel) = (0, None);
    }
    fn search(&mut self) {
        self.look();
        for (i, l) in self.lines.iter_mut().enumerate() {
            l.on = self.seen.binary_search(&i).is_ok();
        }
    }
    fn all(&self) -> bool {
        !self.seen.is_empty() && self.seen.iter().all(|i| self.lines[*i].on)
    }
    fn any(&self) -> bool {
        self.seen.iter().any(|i| self.lines[*i].on)
    }
    fn tick(&mut self, n: usize) {
        if n == 0 {
            let on = !self.all();
            for i in &self.seen {
                self.lines[*i].on = on;
            }
        } else if let Some(l) = self.seen.get(n - 1).and_then(|i| self.lines.get_mut(*i)) {
            l.on = !l.on;
        }
    }
    pub fn wheel(&mut self, down: bool) {
        let end = (self.seen.len() + 1).saturating_sub(self.fits.get());
        self.top = if down { (self.top + 2).min(end) } else { self.top.saturating_sub(2) };
    }
}

/// What can be clicked in the list, besides its lines.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Do {
    Up,
    Down,
    Clear,
    Find,
    Ok,
    Cancel,
}

impl State {
    fn sieve(&self) -> Option<&Sieve> {
        self.book.tabs.get(self.tab as usize)?.sieve.as_ref()
    }
    /// Puts a filter in place, takes it away or changes it, with the rows gliding to their new places.
    fn set_sieve(&mut self, x: Option<Sieve>) {
        let flow = self.flowing(Kind::Same);
        self.book.apply(Step::Sieve(self.tab, x));
        self.flow = flow;
        (self.stats, self.fill) = (None, None);
        // A hidden row cannot stay chosen.
        if !self.book.shows(self.sel) && self.sel.s == self.tab {
            let head = self.sieve().map_or(1, |x| x.r0);
            self.select(Addr { r: head, ..self.sel });
        }
    }
    fn tell(&mut self) {
        self.say = self.sieve().map(|x| {
            let all = (x.r1 - x.r0) as usize;
            format!("{} of {all} rows shown", all - x.gone.len())
        });
    }
    /// Ctrl+Shift+L: filter buttons on the headings, or none.
    pub fn toggle_sieve(&mut self) -> Result<(), String> {
        if self.sieve().is_some() {
            self.set_sieve(None);
            self.say = Some("Filter off, all rows shown".into());
            return Ok(());
        }
        let x = self.book.list_at(Rng { s: self.tab, ..self.area() })?;
        self.say = Some(format!("Filter on: click the arrow on a heading in row {}", x.r0));
        self.set_sieve(Some(x));
        Ok(())
    }
    /// Changes the rules and applies them all anew.
    fn rule(&mut self, f: impl FnOnce(&mut BTreeMap<u32, Rule>)) -> Result<(), String> {
        let Some(mut x) = self.sieve().cloned() else {
            return Err("There is no filter on this sheet yet: Data, Filter".into());
        };
        f(&mut x.rules);
        self.book.sift(self.tab, &mut x);
        self.set_sieve(Some(x));
        self.tell();
        Ok(())
    }
    pub fn clear_rules(&mut self) -> Result<(), String> {
        self.rule(BTreeMap::clear)
    }
    pub fn sift_again(&mut self) -> Result<(), String> {
        self.rule(|_| {})
    }
    /// Shows only the rows with the value of the chosen cell in its column.
    pub fn only_this(&mut self) -> Result<(), String> {
        let a = self.sel;
        let inside = |x: &Sieve| a.r > x.r0 && a.r <= x.r1 && (x.c0..=x.c1).contains(&a.c);
        let x = match self.sieve() {
            Some(x) => x.clone(),
            None => self.book.list_at(Rng::new(self.tab, (a.c, a.r), (a.c, a.r)))?,
        };
        if !inside(&x) {
            return Err("Choose a cell in the list, under its headings".into());
        }
        let t = self.book.shown(a).1;
        let mut x = x;
        x.rules.insert(a.c, Rule::Only([t].into()));
        self.book.sift(self.tab, &mut x);
        self.set_sieve(Some(x));
        self.tell();
        Ok(())
    }
    /// Lower left corner of a cell in the window.
    pub fn under(&self, c: u32, r: u32) -> (f32, f32) {
        let wide = |n: std::ops::Range<u32>| n.map(|c| self.book.width(self.tab, c)).sum::<f32>();
        let (fc, fr) = self.book.tabs[self.tab as usize].frozen;
        let x = wide(1..c) - if fc >= c { 0. } else { self.left };
        let y = (above(self.book.gone(self.tab), r) + 1) as f32 * grid::RH - if fr >= r { 0. } else { self.over };
        (grid::LEFT + x, grid::TOP + y)
    }
    /// Opens the list of a heading. False when the cell has no button.
    pub fn open_sift(&mut self, c: u32) -> bool {
        let s = self.tab;
        let Some(x) = self.sieve().filter(|x| (x.c0..=x.c1).contains(&c)).cloned() else { return false };
        // Only what the other columns let through is offered.
        let rule = x.rules.get(&c).cloned();
        let mut other = x.clone();
        other.rules.remove(&c);
        self.book.sift(s, &mut other);
        let list: Vec<Addr> = (other.r0 + 1..=other.r1)
            .filter(|r| other.gone.binary_search(r).is_err())
            .map(|r| Addr { s, c, r })
            .collect();
        self.book.calc(&list);
        let mut had = HashSet::new();
        let mut v: Vec<(V, String)> = vec![];
        for a in list {
            let one = self.book.shown(a);
            if v.len() < 10_000 && had.insert(one.1.clone()) {
                v.push(one);
            }
        }
        // Numbers, texts, errors, and empty cells last.
        let rank = |v: &(V, String)| if v.1.is_empty() { 2 } else { u8::from(matches!(v.0, V::Err(_))) };
        v.sort_by(|a, b| rank(a).cmp(&rank(b)).then_with(|| a.0.order(&b.0)));
        let lines = v
            .into_iter()
            .map(|(v, text)| {
                let num = if let V::Num(n) = v { Some(n) } else { None };
                Line { on: rule.as_ref().is_none_or(|r| r.fits(num, &text)), text, num }
            })
            .collect();
        let find = if let Some(Rule::Test(s, n)) = &rule { format!("{s}{n}") } else { String::new() };
        let at = self.under(c, x.r0);
        let mut l =
            Sift { s, c, at, lines, find, seen: vec![], ruled: rule.is_some(), sel: None, top: 0, fits: Cell::new(1) };
        l.look();
        (self.menu, self.sift) = (None, Some(l));
        true
    }
    pub fn sift_line(&mut self, n: usize) {
        if let Some(l) = &mut self.sift {
            l.tick(n);
            l.sel = Some(n);
        }
    }
    pub fn sift_do(&mut self, d: Do) {
        let Some(l) = &self.sift else { return };
        let c = l.c;
        let done = match d {
            Do::Find => return,
            Do::Cancel => Ok(()),
            Do::Clear if !l.ruled => return,
            Do::Clear => self.rule(|r| {
                r.remove(&c);
            }),
            Do::Up | Do::Down => self.sort_list(c, d == Do::Down),
            Do::Ok => {
                if !l.any() {
                    self.note = Some("Tick at least one value".into());
                    return;
                }
                let new = match Rule::read(&l.find) {
                    Some(r) if l.all() => Some(r),
                    _ if l.find.trim().is_empty() && l.all() => None,
                    _ => Some(Rule::Only(
                        l.seen.iter().map(|i| &l.lines[*i]).filter(|l| l.on).map(|l| l.text.clone()).collect(),
                    )),
                };
                self.rule(|r| {
                    match new {
                        Some(x) => r.insert(c, x),
                        None => r.remove(&c),
                    };
                })
            }
        };
        self.sift = None;
        if let Err(e) = done {
            self.note = Some(e);
        }
    }
    /// Sorts the list under the headings; hidden rows stay hidden wherever they come to stand.
    fn sort_list(&mut self, c: u32, down: bool) -> Result<(), String> {
        let Some(x) = self.sieve() else { return Ok(()) };
        let r = Rng::new(self.tab, (x.c0, x.r0 + 1), (x.c1, x.r1));
        self.sort(r, c, down, false)
    }
    pub fn sort(&mut self, r: Rng, by: u32, down: bool, head: bool) -> Result<(), String> {
        let flow = self.flowing(Kind::Same);
        let d = self.book.sort_rows(r, by, down, head)?;
        self.flow = flow.map(|mut f| {
            f.kind = Kind::Sort(d, self.book.order.iter().copied().collect());
            f
        });
        self.say = Some(format!("Rows {} to {} sorted by column {}", d.r0, d.r1, letters(by)));
        Ok(())
    }
    pub fn key_sift(&mut self, key: &str, typed: Option<String>) {
        let Some(l) = &mut self.sift else { return };
        let n = l.seen.len() + 1;
        match key {
            "escape" => self.sift = None,
            "enter" => self.sift_do(Do::Ok),
            "up" | "down" => {
                let to = match (l.sel, key) {
                    (None, "down") => 0,
                    (None, _) => n - 1,
                    (Some(s), "down") => (s + 1) % n,
                    (Some(s), _) => (s + n - 1) % n,
                };
                l.sel = Some(to);
                l.top = l.top.min(to).max((to + 1).saturating_sub(l.fits.get()));
            }
            "space" if l.sel.is_some() => {
                let s = l.sel.unwrap_or(0);
                l.tick(s);
            }
            "backspace" => {
                if l.find.pop().is_some() {
                    l.search();
                }
            }
            _ => {
                if let Some(t) = typed.filter(|t| l.find.len() + t.len() < 60) {
                    l.find += &t;
                    l.search();
                }
            }
        }
    }
}

/// The button on a heading: an arrow, or a funnel while its column filters.
pub fn button(p: &mut Painter, st: &State, x: &Sieve, a: Addr, r: [f32; 4]) {
    let t = p.t;
    let k = st.motion.open(Id::Sieve(a.s, x.r0), 0.02 * (a.c - x.c0).min(12) as f32, 0.16);
    let b = [r[0] + r[2] - 20., r[1] + 3., 17., 17.];
    p.opening(k, -5., |p| {
        let open = st.sift.as_ref().is_some_and(|l| (l.s, l.c) == (a.s, a.c));
        let hot = p.hit(b, Act::Sieve(a.c)) || open;
        let on = x.rules.contains_key(&a.c);
        p.frame(b[0], b[1], b[2], b[3], 3., if hot { t.raise } else { t.pane }, if on { t.focus } else { t.line });
        let (cx, cy) = (b[0] + b[2] / 2., b[1] + b[3] / 2.);
        if on {
            let f = [(-4.5, -4.), (4.5, -4.), (1., 0.5), (1., 4.), (-1., 4.), (-1., 0.5), (-4.5, -4.)];
            p.stroke(f.into_iter().map(|(x, y)| Some((cx + x, cy + y))), 1.4, t.focus);
        } else {
            crate::tools::arrow(p, cx, cy, t.text);
        }
    });
}

const WIDE: f32 = 264.;
const LINE: f32 = 25.;
const ROW: f32 = 26.;

/// The open list. Without `paint` only its place is given.
pub fn panel(p: &mut Painter, st: &State, w: f32, h: f32, paint: bool) -> Option<[f32; 4]> {
    let t = p.t;
    let l = st.sift.as_ref()?;
    let rest = 6. + 3. * ROW + 9. + 32. + 6. + 46.;
    let fits = (l.lines.len() + 1).clamp(3, 11).min((((h - rest - 12.) / LINE) as usize).max(2));
    l.fits.set(fits);
    let tall = rest + fits as f32 * LINE;
    let r = [l.at.0.min(w - WIDE - 6.).max(4.), l.at.1.min(h - tall - 6.).max(2.), WIDE, tall];
    if !paint {
        return Some(r);
    }
    let k = st.motion.open(Id::Menu(l.at.0.to_bits(), l.c), 0., 0.14);
    p.opening(k, -8., |p| {
        p.round(r[0] + 1., r[1] + 4., r[2], r[3], 7., gpui::black().opacity(0.35));
        p.frame(r[0], r[1], r[2], r[3], 7., t.pane, t.line);
        p.hit(r, Act::None);
        let mut y = r[1] + 6.;
        for (name, d, on) in [
            ("Sort: lowest first", Do::Up, true),
            ("Sort: highest first", Do::Down, true),
            ("Clear this filter", Do::Clear, l.ruled),
        ] {
            let b = [r[0] + 4., y, r[2] - 8., ROW];
            if p.hit(b, Act::SiftDo(d)) && on {
                p.round(b[0], b[1], b[2], b[3], 4., t.raise);
            }
            let c = if on { t.text } else { t.dim.opacity(0.6) };
            p.text(name, b[0] + 12., y, ROW, St(13.5, 500, c), Al::L);
            y += ROW;
        }
        p.rect(r[0] + 10., y + 3., r[2] - 20., 1., t.line);
        y += 9.;
        // Search, or a condition.
        let b = [r[0] + 10., y, r[2] - 20., 28.];
        p.hit(b, Act::SiftDo(Do::Find));
        p.frame(b[0], b[1], b[2], b[3], 4., t.well, t.focus);
        p.clip(b[0] + 2., y, b[2] - 4., 28., |p| {
            let style = St(13.5, 500, t.text);
            let tw = p.width(&l.find, style);
            let off = (tw + 20. - b[2]).max(0.);
            if l.find.is_empty() {
                p.text("Search, or >100", b[0] + 10., y, 28., St(13.5, 400, t.dim), Al::L);
            }
            p.text(&l.find, b[0] + 8. - off, y, 28., style, Al::L);
            p.rect(b[0] + 8. + tw - off, y + 6., 1.5, 16., t.focus);
        });
        y += 32. + 4.;
        let end = y + fits as f32 * LINE;
        p.clip(r[0], y, r[2], end - y, |p| {
            for n in l.top..(l.top + fits).min(l.seen.len() + 1) {
                let b = [r[0] + 6., y + (n - l.top) as f32 * LINE, r[2] - 16., LINE];
                let hot = p.hit(b, Act::SiftLine(n));
                if hot || l.sel == Some(n) {
                    p.round(b[0], b[1], b[2], b[3], 4., t.raise);
                }
                let line = n.checked_sub(1).map(|i| &l.lines[l.seen[i]]);
                let on = line.map_or(l.all(), |l| l.on);
                let id = n.checked_sub(1).map_or(u32::MAX, |i| l.seen[i] as u32);
                let k = st.motion.ease(Id::Check(id), f32::from(u8::from(on)), 0.03, 2.);
                let (x, m) = (b[0] + 8., b[1] + LINE / 2.);
                p.frame(x, m - 7., 14., 14., 3., t.well, if on { t.focus } else { t.mid });
                if k > 0. {
                    // The colour grows from the middle.
                    let s = 14. * (0.5 + 0.5 * k);
                    p.round(x + 7. - s / 2., m - s / 2., s, s, 3., t.focus.opacity(k));
                    let tick = [(3., 0.), (6., 3.), (11., -3.5)].map(|(a, b)| Some((x + a, m + b)));
                    p.stroke(tick.into_iter(), 1.7, t.pane.opacity(k));
                } else if n == 0 && l.any() {
                    p.rect(x + 4., m - 1., 6., 2., t.focus);
                }
                let text = match line {
                    None if l.find.trim().is_empty() => "(Select all)".to_string(),
                    None => format!("(Select all {} found)", l.seen.len()),
                    Some(l) if l.text.is_empty() => "(Blanks)".into(),
                    Some(l) => l.text.replace(['\r', '\n'], " "),
                };
                p.clip(b[0], b[1], b[2] - 4., LINE, |p| {
                    p.text(&text, x + 22., b[1], LINE, St(13.5, 500, t.text), Al::L);
                });
            }
        });
        if l.seen.len() + 1 > fits {
            let (len, at) = bar(fits as f32 * LINE, (l.seen.len() + 1) as f32 * LINE, l.top as f32 * LINE);
            p.round(r[0] + r[2] - 7., y + at, 3., len, 1.5, t.dim);
        }
        let y = r[1] + r[3] - 38.;
        let mut x = r[0] + r[2] - 10.;
        for (name, d) in [("Cancel", Do::Cancel), ("OK", Do::Ok)] {
            let bw = p.width(name, St(13., 600, t.text)) + 28.;
            x -= bw;
            let hot = p.hit([x, y, bw, 28.], Act::SiftDo(d));
            let (bg, ink) = match (d, l.any()) {
                (Do::Ok, true) => (t.focus.opacity(if hot { 1. } else { 0.88 }), t.pane),
                (Do::Ok, false) => (t.raise, t.dim),
                _ => (if hot { t.raise } else { t.pane }, t.text),
            };
            p.frame(x, y, bw, 28., 4., bg, if d == Do::Ok { bg } else { t.line });
            p.text(name, x + bw / 2., y, 28., St(13., 600, ink), Al::C);
            x -= 8.;
        }
    });
    Some(r)
}
