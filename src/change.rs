//! Changes to many cells at once: moving, sorting, replacing, and carrying formats along; names and links.
use crate::{
    book::{Book, Step, Style},
    calc::{Addr, COLS, Corner, Expr, ROWS, Rng, Tok, V, cell, moved, name, parse, parts, quoted, rewrite},
    fmt::{read, show},
    shape::Look,
};
use std::collections::{HashMap, HashSet};

/// Where borders go around the chosen cells.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Frame {
    All,
    Out,
    Top,
    Bottom,
    None,
}

/// Most cells one command may touch.
const MOST: usize = 400_000;

/// A number format with more or fewer decimals.
pub fn decimals(code: &str, shown: &str, by: i32) -> String {
    if code.eq_ignore_ascii_case("general") || code == "@" {
        let have = shown.split_once('.').map_or(0, |p| p.1.chars().take_while(char::is_ascii_digit).count());
        let n = (have as i32 + by).clamp(0, 15) as usize;
        return if n == 0 { "0".into() } else { format!("0.{}", "0".repeat(n)) };
    }
    if crate::fmt::is_date(code) {
        return code.into();
    }
    let one = |p: &str| {
        let Some(last) = p.rfind(['0', '#', '?']) else { return p.to_string() };
        // The places before an exponent count, not the exponent itself.
        let last = match p.find("E+").or(p.find("E-")) {
            Some(e) => p[..e].rfind(['0', '#', '?']).unwrap_or(last),
            None => last,
        };
        let dot = p[..=last].rfind('.');
        match (dot, by > 0) {
            (Some(_), true) => format!("{}0{}", &p[..=last], &p[last + 1..]),
            (None, true) => format!("{}.0{}", &p[..=last], &p[last + 1..]),
            (Some(d), false) if d + 1 == last => format!("{}{}", &p[..d], &p[last + 1..]),
            (Some(_), false) => format!("{}{}", &p[..last], &p[last + 1..]),
            (None, false) => p.to_string(),
        }
    };
    code.split(';').map(one).collect::<Vec<_>>().join(";")
}

impl Book {
    fn plain_style(&self, a: Addr) -> Style {
        self.style(a).unwrap_or(Style { code: "General".into(), ..Default::default() })
    }
    /// Formats of a range, for copying.
    pub fn styles_of(&self, r: Rng) -> Vec<Vec<Style>> {
        if r.w() * r.h() > MOST {
            return vec![];
        }
        (r.r0..=r.r1).map(|y| (r.c0..=r.c1).map(|c| self.plain_style(Addr { s: r.s, c, r: y })).collect()).collect()
    }
    /// What must be set so that cell `to` looks like `from`; `None` when it does already.
    fn like(&self, from: &Style, to: Addr) -> Option<((u32, u32), Option<Look>)> {
        let have = self.plain_style(to);
        // The containers have their own colours; only number formats go there.
        if *from == have || to.s == self.ratio {
            return None;
        }
        let set = Look {
            code: (from.code != have.code).then(|| from.code.clone()),
            fill: (from.fill != have.fill).then_some(from.fill),
            ink: (from.ink != have.ink).then_some(from.ink),
            bold: (from.bold != have.bold).then_some(from.bold),
            side: (from.side != have.side).then_some(from.side),
            edge: (from.edge != have.edge).then_some(from.edge),
        };
        let old = self.tabs[to.s as usize].looks.get(&(to.c, to.r)).cloned().unwrap_or_default();
        Some(((to.c, to.r), Some(set.over(&old))))
    }
    /// Contents and formats together, undone as one.
    fn both_steps(&mut self, cells: Vec<(Addr, Option<String>)>, looks: Vec<(u16, (u32, u32), Option<Look>)>) {
        self.steps(cells, looks, None);
    }
    fn steps(
        &mut self,
        cells: Vec<(Addr, Option<String>)>,
        looks: Vec<(u16, (u32, u32), Option<Look>)>,
        more: Option<Step>,
    ) {
        let mut steps = Vec::from_iter(more);
        let sheets: HashSet<u16> = looks.iter().map(|l| l.0).collect();
        for s in sheets {
            steps.push(Step::Looks(s, looks.iter().filter(|l| l.0 == s).map(|l| (l.1, l.2.clone())).collect()));
        }
        if !cells.is_empty() {
            steps.push(Step::Cells(cells));
        }
        match steps.len() {
            0 => {}
            1 => self.apply(steps.swap_remove(0)),
            _ => self.apply(Step::Many(steps)),
        }
    }
    /// Pastes contents (unless `None`) and formats; both are repeated over a larger range. `from` is the first column
    /// and the rows they came from. Hidden rows are passed over.
    pub fn paste_all(
        &mut self,
        from: Option<(u32, &[u32])>,
        what: Option<&[Vec<String>]>,
        styles: &[Vec<Style>],
        to: Rng,
    ) {
        let size = |h: usize, w: usize| (h as u32, w as u32);
        let (h, w) = match what {
            Some(t) => size(t.len(), t.iter().map(Vec::len).max().unwrap_or(0)),
            None => size(styles.len(), styles.first().map_or(0, Vec::len)),
        };
        if h == 0 || w == 0 {
            return;
        }
        let fit = |have: u32, one: u32| if have.is_multiple_of(one) && have <= 20000 { have } else { one };
        let gone = self.gone(to.s).to_vec();
        let have = crate::sieve::above(&gone, to.r1 + 1) - crate::sieve::above(&gone, to.r0);
        let (th, tw) = (fit(have.max(1), h), fit(to.w() as u32, w));
        let first = crate::sieve::above(&gone, to.r0);
        let (mut cells, mut looks) = (vec![], vec![]);
        for y in 0..th {
            for x in 0..tw {
                let a = Addr { s: to.s, c: to.c0 + x, r: crate::sieve::nth(&gone, first + y) };
                if a.c > COLS || a.r > ROWS || self.input(a).is_some() {
                    continue;
                }
                let (i, j) = ((y % h) as usize, (x % w) as usize);
                if let Some(t) = what {
                    let t = t[i].get(j).map_or("", String::as_str);
                    let t = match from {
                        Some((c, r)) => {
                            let r = r.get(i).copied().unwrap_or(a.r);
                            moved(t, i64::from(a.c) - i64::from(c + x % w), i64::from(a.r) - i64::from(r))
                        }
                        None => t.to_string(),
                    };
                    cells.push((a, if t.is_empty() { self.cleared(a) } else { Some(t) }));
                }
                if let Some(l) = styles.get(i).and_then(|s| s.get(j)).and_then(|s| self.like(s, a)) {
                    looks.push((a.s, l.0, l.1));
                }
            }
        }
        self.both_steps(cells, looks);
    }

    /// Puts down filled cells, each with the format of the cell of `from` it continues.
    pub fn fill_looks(&mut self, from: Rng, list: Vec<(Addr, Option<String>)>) {
        let mut looks = vec![];
        for (a, _) in &list {
            let c = from.c0 + (i64::from(a.c) - i64::from(from.c0)).rem_euclid(from.w() as i64) as u32;
            let r = from.r0 + (i64::from(a.r) - i64::from(from.r0)).rem_euclid(from.h() as i64) as u32;
            if let Some((k, l)) = self.like(&self.plain_style(Addr { s: from.s, c, r }), *a) {
                looks.push((a.s, k, l));
            }
        }
        self.both_steps(list, looks);
    }

    /// Draws borders: around every cell, around all together, above, below, or none.
    pub fn frame(&mut self, r: Rng, f: Frame) {
        let whole = |v: u8| Look { edge: Some(v), ..Default::default() };
        match f {
            Frame::All => return self.format(r, &whole(15)),
            Frame::None => return self.format(r, &whole(0)),
            _ => {}
        }
        let r = if r.w() * r.h() > MOST { self.used(r) } else { r };
        let mut list = vec![];
        for y in r.r0..=r.r1 {
            for c in r.c0..=r.c1 {
                let out = u8::from(c == r.c0) | u8::from(c == r.c1) << 2;
                let bits = match f {
                    Frame::Top => u8::from(y == r.r0) << 1,
                    Frame::Bottom => u8::from(y == r.r1) << 3,
                    _ => out | u8::from(y == r.r0) << 1 | u8::from(y == r.r1) << 3,
                };
                if bits == 0 {
                    continue;
                }
                let a = Addr { s: r.s, c, r: y };
                let have = self.style(a).map_or(0, |s| s.edge);
                let old = self.tabs[r.s as usize].looks.get(&(c, y)).cloned().unwrap_or_default();
                list.push(((c, y), Some(whole(have | bits).over(&old))));
            }
        }
        self.apply(Step::Looks(r.s, list));
    }

    /// Every formula of the book with its place, but for those the app makes itself.
    fn formulas(&self) -> Vec<(Addr, String)> {
        let mut out = vec![];
        for (s, t) in self.tabs.iter().enumerate() {
            let s = s as u16;
            let at = |c: u32, r: u32| Addr { s, c, r };
            out.extend(t.edits.iter().filter(|e| e.1.starts_with('=')).map(|(k, v)| (at(k.0, k.1), v.clone())));
            for (r, line) in t.file.iter().enumerate() {
                for c in line.iter().filter(|c| c.2.starts_with('=')) {
                    let k = (u32::from(c.0), r as u32);
                    if !t.edits.contains_key(&k) && !t.cells.contains_key(&k) {
                        out.push((at(k.0, k.1), c.2.to_string()));
                    }
                }
            }
        }
        out
    }
    /// Cut and paste: the cells go to a new place, and every formula that spoke of them follows.
    pub fn relocate(&mut self, from: Rng, to: Addr) -> Result<(), String> {
        let (dc, dr) = (i64::from(to.c) - i64::from(from.c0), i64::from(to.r) - i64::from(from.r0));
        if to.c + from.w() as u32 - 1 > COLS || to.r + from.h() as u32 - 1 > ROWS {
            return Err("There is no room for the cells there".into());
        }
        if from.w() * from.h() > MOST {
            return Err("That is too much to move at once".into());
        }
        if from.s == to.s && (dc, dr) == (0, 0) {
            return Ok(());
        }
        let names: Vec<String> = self.tabs.iter().map(|t| t.name.clone()).collect();
        let is = |n: &str, s: u16| n.eq_ignore_ascii_case(&names[s as usize]);
        let inside = |a: Corner, b: Corner| {
            let (Some(c0), Some(r0), Some(c1), Some(r1)) = (a.c, a.r, b.c, b.r) else { return false };
            [c0.0, c1.0].iter().all(|c| (from.c0..=from.c1).contains(c))
                && [r0.0, r1.0].iter().all(|r| (from.r0..=from.r1).contains(r))
        };
        let go = |c: Corner| Corner {
            c: c.c.map(|(v, k)| ((i64::from(v) + dc) as u32, k)),
            r: c.r.map(|(v, k)| ((i64::from(v) + dr) as u32, k)),
        };
        let mut cells: HashMap<Addr, Option<String>> = HashMap::new();
        let mut looks: HashMap<(u16, (u32, u32)), Option<Look>> = HashMap::new();
        let every = || (from.r0..=from.r1).flat_map(|r| (from.c0..=from.c1).map(move |c| Addr { s: from.s, c, r }));
        for a in every().filter(|a| self.input(*a).is_none()) {
            cells.insert(a, self.cleared(a));
            if self.tabs[a.s as usize].looks.contains_key(&(a.c, a.r)) {
                looks.insert((a.s, (a.c, a.r)), None);
            }
        }
        // Formulas elsewhere that speak of the moved cells.
        for (a, t) in self.formulas() {
            let in_from = a.s == from.s && inside_rng(&from, a);
            if in_from || a.s != from.s && !t.contains('!') {
                continue;
            }
            let new = rewrite(&t, |s, x, y| {
                let ours = s.map_or(a.s == from.s, |s| is(s, from.s));
                (ours && inside(x, y)).then(|| {
                    let sheet = if a.s == to.s && s.is_none() { None } else { Some(names[to.s as usize].clone()) };
                    Some((sheet, go(x), go(y)))
                })
            });
            if let Some(n) = new {
                cells.insert(a, Some(n));
            }
        }
        for a in every().filter(|a| self.input(*a).is_none()) {
            let b = Addr { s: to.s, c: (i64::from(a.c) + dc) as u32, r: (i64::from(a.r) + dr) as u32 };
            if self.input(b).is_some() {
                continue;
            }
            let t = self.text(a).into_owned();
            let new = rewrite(&t, |s, x, y| {
                let ours = s.is_none_or(|s| is(s, from.s));
                if ours && inside(x, y) {
                    let sheet = s.map(|_| names[to.s as usize].clone());
                    return Some(Some((sheet, go(x), go(y))));
                }
                // On another sheet the cells left behind need their sheet's name.
                (s.is_none() && to.s != from.s).then(|| Some((Some(names[from.s as usize].clone()), x, y)))
            });
            let t = new.unwrap_or(t);
            cells.insert(b, if t.is_empty() { self.cleared(b) } else { Some(t) });
            if let Some((k, l)) = self.like(&self.plain_style(a), b) {
                looks.insert((b.s, k), l);
            }
        }
        let looks = looks.into_iter().map(|((s, k), l)| (s, k, l)).collect();
        // Undo shows the first cell of the list, redo the last one: where the cells came from, and where they went.
        let goal = Rng::new(to.s, (to.c, to.r), (to.c + from.w() as u32 - 1, to.r + from.h() as u32 - 1));
        let mut cells: Vec<_> = cells.into_iter().collect();
        cells.sort_by_key(|(a, _)| {
            let part = if inside_rng(&from, *a) { 0 } else { 1 + u8::from(inside_rng(&goal, *a)) };
            (part, a.s, a.r, a.c)
        });
        self.both_steps(cells, looks);
        Ok(())
    }

    /// The filled block around a cell, up to the empty rows and columns that border it.
    pub fn region(&mut self, a: Addr) -> Rng {
        let (w, h) = self.extent(a.s);
        let mut r = Rng::new(a.s, (a.c, a.r), (a.c, a.r));
        let full = |b: &Self, c: u32, y: u32| {
            let a = Addr { s: a.s, c, r: y };
            !b.text(a).is_empty() || b.owner(a).is_some()
        };
        loop {
            let old = r;
            let (c0, c1) = (r.c0.saturating_sub(1).max(1), (r.c1 + 1).min(w.max(r.c1)));
            let (r0, r1) = (r.r0.saturating_sub(1).max(1), (r.r1 + 1).min(h.max(r.r1)));
            if c0 < r.c0 && (r0..=r1).any(|y| full(self, c0, y)) {
                r.c0 = c0;
            }
            if c1 > r.c1 && (r0..=r1).any(|y| full(self, c1, y)) {
                r.c1 = c1;
            }
            if r0 < r.r0 && (r.c0..=r.c1).any(|c| full(self, c, r0)) {
                r.r0 = r0;
            }
            if r1 > r.r1 && (r.c0..=r.c1).any(|c| full(self, c, r1)) {
                r.r1 = r1;
            }
            if r == old {
                return r;
            }
        }
    }
    /// Puts the rows of a block in the order of one column. A line of headings on top stays. Returns the rows sorted.
    /// With `head` a first line of headings is looked for.
    pub fn sort_rows(&mut self, r: Rng, by: u32, down: bool, head: bool) -> Result<Rng, String> {
        if self.tabs[r.s as usize].built {
            return Err("The sheets made by the app keep their order".into());
        }
        let mut r = self.used(r);
        if r.w() * r.h() > MOST {
            return Err("That is too much to sort at once".into());
        }
        let col: Vec<V> = (r.r0..=r.r1).map(|y| self.get(Addr { s: r.s, c: by, r: y })).collect();
        // Text over numbers, or a bold first line over plain ones, is a heading.
        let text = |v: &V| matches!(v, V::Str(_));
        let bold = |b: &Self, y: u32| b.style(Addr { s: r.s, c: by, r: y }).is_some_and(|s| s.bold);
        if head
            && col.len() > 1
            && text(&col[0])
            && (!text(&col[1]) && col[1] != V::Blank || bold(self, r.r0) && !bold(self, r.r0 + 1))
        {
            r.r0 += 1;
        }
        let first = col.len() - r.h();
        let col = &col[first..];
        let mut order: Vec<usize> = (0..col.len()).collect();
        let rank = |v: &V| match v {
            V::Blank => 2,
            V::Err(_) if !down => 1,
            _ => 0,
        };
        order.sort_by(|a, b| {
            let (a, b) = (&col[*a], &col[*b]);
            // Empty cells always come last.
            rank(a).cmp(&rank(b)).then_with(|| if down { b.order(a) } else { a.order(b) })
        });
        let (mut cells, mut looks) = (vec![], vec![]);
        for (to, from) in order.iter().enumerate().filter(|(a, b)| a != *b) {
            for c in r.c0..=r.c1 {
                let (a, b) = (Addr { s: r.s, c, r: r.r0 + *from as u32 }, Addr { s: r.s, c, r: r.r0 + to as u32 });
                let t = moved(&self.text(a), 0, to as i64 - *from as i64);
                if t != self.text(b) {
                    cells.push((b, if t.is_empty() { self.cleared(b) } else { Some(t) }));
                }
                if let Some((k, l)) = self.like(&self.plain_style(a), b) {
                    looks.push((b.s, k, l));
                }
            }
        }
        self.order = order.iter().enumerate().map(|(to, from)| (r.r0 + to as u32, r.r0 + *from as u32)).collect();
        // Hidden rows stay hidden where they stand now.
        let mut sieve = self.tabs[r.s as usize].sieve.clone();
        if let Some(x) = &mut sieve {
            let was = std::mem::take(&mut x.gone);
            let out = was.iter().filter(|y| !(r.r0..=r.r1).contains(y)).copied();
            let list = self.order.iter().filter(|o| was.binary_search(&o.1).is_ok()).map(|o| o.0);
            x.gone = out.chain(list).collect();
            x.gone.sort_unstable();
        }
        let sieve = (sieve != self.tabs[r.s as usize].sieve).then(|| Step::Sieve(r.s, sieve));
        self.steps(cells, looks, sieve);
        Ok(r)
    }

    /// Filled cells of a sheet, row by row.
    fn filled(&self, s: u16) -> Vec<(u32, u32)> {
        let t = &self.tabs[s as usize];
        let mut out: crate::track::Set<(u32, u32)> = Default::default();
        for (r, line) in t.file.iter().enumerate() {
            out.extend(line.iter().filter(|c| !c.2.is_empty()).map(|c| (r as u32, u32::from(c.0))));
        }
        out.extend(t.cells.keys().chain(t.edits.keys()).map(|k| (k.1, k.0)));
        let mut out: Vec<_> = out.into_iter().filter(|k| !self.text(Addr { s, c: k.1, r: k.0 }).is_empty()).collect();
        out.sort_unstable();
        out
    }
    /// The next cell with `what` in its content or in what it shows, going round at the end.
    pub fn find(&mut self, what: &str, from: Addr, back: bool, seen: impl Fn(&Addr) -> bool) -> Option<Addr> {
        let what = what.to_lowercase();
        if what.is_empty() {
            return None;
        }
        let mut list = self.filled(from.s);
        list.retain(|k| {
            let a = Addr { s: from.s, c: k.1, r: k.0 };
            self.shows(a) && seen(&a)
        });
        let at = list.partition_point(|k| if back { *k < (from.r, from.c) } else { *k <= (from.r, from.c) });
        list.rotate_left(at);
        if back {
            list.reverse();
        }
        let has = |t: &str| {
            if t.is_ascii() && what.is_ascii() {
                let (t, w) = (t.as_bytes(), what.as_bytes());
                t.len() >= w.len() && t.windows(w.len()).any(|p| p.eq_ignore_ascii_case(w))
            } else {
                t.to_lowercase().contains(&what)
            }
        };
        let list: Vec<Addr> = list.into_iter().map(|(r, c)| Addr { s: from.s, c, r }).collect();
        // Worked out many at a time, more and more: the place sought is often near.
        let (mut i, mut n) = (0, 200);
        while i < list.len() {
            let part = &list[i..(i + n).min(list.len())];
            self.calc(part);
            let hit = part.iter().find(|a| {
                has(&self.text(**a))
                    || match self.value(**a) {
                        V::Err(e) => has(e.text()),
                        _ => has(&self.show(**a, 30)),
                    }
            });
            if hit.is_some() {
                return hit.copied();
            }
            (i, n) = (i + n, (n * 4).min(20_000));
        }
        None
    }
    /// Replaces text in the contents of one cell or many. Returns how many cells changed.
    pub fn replace(&mut self, what: &str, with: &str, list: Option<Vec<Addr>>, s: u16) -> usize {
        if what.is_empty() {
            return 0;
        }
        let list = list.unwrap_or_else(|| self.filled(s).into_iter().map(|(r, c)| Addr { s, c, r }).collect());
        let Ok(find) = regex::RegexBuilder::new(&regex::escape(what)).case_insensitive(true).build() else { return 0 };
        let mut out = vec![];
        for a in list.into_iter().filter(|a| self.input(*a).is_none() && self.shows(*a)) {
            let t = self.text(a);
            let n = find.replace_all(&t, regex::NoExpand(with)).into_owned();
            // A formula that could no longer be read stays as it is.
            if n != *t && (!n.starts_with('=') || parse(&n, self, a.s).is_ok()) {
                out.push((a, if n.is_empty() { self.cleared(a) } else { Some(n) }));
            }
        }
        let n = out.len();
        if n > 0 {
            self.apply(Step::Cells(out));
        }
        n
    }

    /// Gives a name to a cell, a range, a value or a formula.
    pub fn define(&mut self, new: &str, body: &str, home: u16) -> Result<(), String> {
        let new = new.trim();
        let good = new.starts_with(|c: char| c.is_alphabetic() || c == '_')
            && new.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.')
            && new.chars().count() <= 255;
        let up = new.to_uppercase();
        if !good {
            return Err("A name starts with a letter and has letters, digits, _ or . only".into());
        }
        if cell(new).is_some() || ["R", "C", "TRUE", "FALSE"].contains(&&*up) {
            return Err(format!("{new} already means something else"));
        }
        let body = body.trim();
        let f = body.strip_prefix('=').unwrap_or(body);
        parse(f, self, home)?;
        // Cells written without a sheet belong to the one in view.
        let own = self.tabs[home as usize].name.clone();
        let f = rewrite(&format!("={f}"), |s, a, b| s.is_none().then(|| Some((Some(own.clone()), a, b))))
            .map_or(f.to_string(), |t| t[1..].to_string());
        let mut all = self.names.clone();
        all.insert(up, (new.into(), f));
        self.apply(Step::Names(all));
        Ok(())
    }
    pub fn forget_name(&mut self, n: &str) {
        let mut all = self.names.clone();
        if all.remove(&n.to_uppercase()).is_some() {
            self.apply(Step::Names(all));
        }
    }
    /// The cells a name stands for.
    pub fn named_range(&self, n: &str, home: u16) -> Option<Rng> {
        match parse(&self.named(&n.to_uppercase())?, self, home) {
            Ok(Expr::Ref(r)) => Some(r),
            _ => None,
        }
    }
    /// A range as it stands in a formula, with $ signs or without.
    pub fn written(&self, r: Rng, home: Option<u16>, fixed: bool) -> String {
        let d = if fixed { "$" } else { "" };
        let one = |c: u32, y: u32| format!("{d}{}{d}{y}", crate::calc::letters(c));
        let cells = if r.h() == ROWS as usize {
            format!("{d}{}:{d}{}", crate::calc::letters(r.c0), crate::calc::letters(r.c1))
        } else if r.w() == COLS as usize {
            format!("{d}{}:{d}{}", r.r0, r.r1)
        } else if r.w() * r.h() == 1 {
            one(r.c0, r.r0)
        } else {
            format!("{}:{}", one(r.c0, r.r0), one(r.c1, r.r1))
        };
        if home == Some(r.s) { cells } else { format!("{}!{cells}", quoted(&self.tabs[r.s as usize].name)) }
    }

    /// Where a cell made with HYPERLINK leads.
    pub fn link(&mut self, a: Addr) -> Option<String> {
        let t = self.text(a).into_owned();
        if !t.to_uppercase().starts_with("=HYPERLINK(") {
            return None;
        }
        let Ok(Expr::Call(_, args)) = parse(&t, self, a.s) else { return None };
        let v = self.eval(args.first()?, a);
        self.one(v, a).text().ok().map(|t| t.to_string())
    }
    /// The cells a formula speaks of, in its order.
    pub fn sources(&self, a: Addr) -> Vec<Rng> {
        crate::state::refs(self, &self.text(a), a.s).into_iter().map(|r| r.1).collect()
    }
    /// The cells whose formulas speak of this one directly.
    pub fn users(&self, a: Addr) -> Vec<Addr> {
        let own = &self.tabs[a.s as usize].name;
        let mut out: Vec<Addr> = self
            .formulas()
            .into_iter()
            .filter(|(b, t)| {
                let Ok(ps) = parts(&t[1..]) else { return false };
                // Only formulas that name the sheet, or stand on it, are looked at closely.
                let near = ps.iter().any(|p| match &p.0 {
                    Tok::Ref(None, _) => b.s == a.s,
                    Tok::Ref(Some(s), _) => s.eq_ignore_ascii_case(own),
                    _ => false,
                });
                near && crate::state::refs(self, t, b.s).iter().any(|r| r.1.s == a.s && inside_rng(&r.1, a))
            })
            .map(|x| x.0)
            .collect();
        out.sort_unstable_by_key(|b| (b.s != a.s, b.s, b.r, b.c));
        out
    }

    /// The range AutoSum would take for a cell: the numbers above it, or else those at its left.
    pub fn numbers_near(&mut self, a: Addr) -> Option<Rng> {
        let mut run = |dc: u32, dr: u32| {
            let (mut n, mut gap) = (0, true);
            loop {
                let k = n + 1;
                let (Some(c), Some(r)) = (a.c.checked_sub(dc * k), a.r.checked_sub(dr * k)) else { break };
                if c == 0 || r == 0 {
                    break;
                }
                match self.get(Addr { s: a.s, c, r }) {
                    V::Num(_) => gap = false,
                    V::Blank if gap && k < 2 => {}
                    _ => break,
                }
                n = k;
            }
            (!gap).then(|| Rng::new(a.s, (a.c - dc * n, a.r - dr * n), (a.c - dc, a.r - dr)))
        };
        run(0, 1).or_else(|| run(1, 0))
    }
    /// How wide a column must be for what it holds; `measure` gives the width of a text.
    pub fn longest(&mut self, s: u16, c: u32) -> Vec<(String, bool)> {
        let (_, h) = self.extent(s);
        let list: Vec<Addr> = (1..=h)
            .map(|r| Addr { s, c, r })
            .filter(|a| !self.text(*a).is_empty() || self.owner(*a).is_some())
            .collect();
        self.calc(&list);
        let mut out: Vec<(String, bool)> = list
            .into_iter()
            .map(|a| (self.show(a, 11).replace(['\r', '\n'], " "), self.style(a).is_some_and(|s| s.bold)))
            .collect();
        out.sort_by_key(|t| std::cmp::Reverse(t.0.chars().count()));
        out.truncate(40);
        out
    }
    /// What a typed text becomes in a cell set to text.
    pub fn as_text(&self, a: Addr, t: &str) -> String {
        let is = self.style(a).is_some_and(|s| s.code == "@");
        if is && !t.starts_with(['=', '\'']) && !matches!(read(t).0, V::Str(_)) { format!("'{t}") } else { t.into() }
    }
    /// A number as it would look in a format, for the format list.
    pub fn sample_of(&mut self, a: Addr, code: &str) -> String {
        let v = match self.get(a) {
            V::Num(n) => V::Num(n),
            _ => V::Num(if crate::fmt::is_date(code) { 46380.604 } else { 1234567.891 }),
        };
        if code == "General" {
            return v.text().map_or(String::new(), |t| t.to_string());
        }
        show(code, &v).unwrap_or_else(|| "####".into())
    }
}
pub fn inside_rng(r: &Rng, a: Addr) -> bool {
    r.s == a.s && (r.c0..=r.c1).contains(&a.c) && (r.r0..=r.r1).contains(&a.r)
}
/// A cell or range as the user reads it, such as Sheet1!B4.
pub fn label(b: &Book, a: Addr) -> String {
    format!("{}!{}", quoted(&b.tabs[a.s as usize].name), name(a.c, a.r))
}
