//! Changing the workbook's shape: sheets, rows and columns, formats and names. Every formula that speaks of a
//! moved cell follows it, as Excel does.
use crate::track::Map;
use crate::{
    book::{Book, Style},
    calc::{Addr, COLS, Corner, ROWS, Rng, rewrite},
};
use std::collections::HashSet;

/// Format given to a cell, a whole column or a whole row. Only the parts set here change what was there before.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Look {
    pub code: Option<String>,
    pub fill: Option<Option<u32>>,
    pub ink: Option<Option<u32>>,
    pub bold: Option<bool>,
    pub side: Option<Option<char>>,
    /// Which edges are drawn: 1 left, 2 top, 4 right, 8 bottom.
    pub edge: Option<u8>,
}
impl Look {
    pub fn onto(&self, base: &Style) -> Style {
        Style {
            code: self.code.clone().unwrap_or_else(|| base.code.clone()),
            fill: self.fill.unwrap_or(base.fill),
            ink: self.ink.unwrap_or(base.ink),
            bold: self.bold.unwrap_or(base.bold),
            side: self.side.unwrap_or(base.side),
            edge: self.edge.unwrap_or(base.edge),
        }
    }
    /// This format, and what it leaves open from the other.
    pub fn over(&self, other: &Look) -> Look {
        Look {
            code: self.code.clone().or_else(|| other.code.clone()),
            fill: self.fill.or(other.fill),
            ink: self.ink.or(other.ink),
            bold: self.bold.or(other.bold),
            side: self.side.or(other.side),
            edge: self.edge.or(other.edge),
        }
    }
}
impl From<&Style> for Look {
    fn from(s: &Style) -> Self {
        Look {
            code: Some(s.code.clone()),
            fill: Some(s.fill),
            ink: Some(s.ink),
            bold: Some(s.bold),
            side: Some(s.side),
            edge: Some(s.edge),
        }
    }
}

/// One change to the shape of the workbook, by name so that replaying it later does not depend on order.
#[derive(Clone, PartialEq, Debug)]
pub enum Op {
    Add {
        name: String,
        before: Option<String>,
    },
    Rename {
        from: String,
        to: String,
    },
    Delete {
        name: String,
    },
    Copy {
        from: String,
        name: String,
        before: Option<String>,
    },
    Move {
        name: String,
        before: Option<String>,
    },
    /// `at` counts from 1; `n` above 0 inserts that many before it, below 0 deletes from there.
    Rows {
        name: String,
        at: u32,
        n: i32,
    },
    Cols {
        name: String,
        at: u32,
        n: i32,
    },
}
impl Op {
    pub fn line(&self) -> String {
        let safe = |t: &str| t.replace('\\', "\\\\").replace('\n', "\\n").replace('\t', "\\t");
        let opt = |o: &Option<String>| o.as_deref().map_or(String::new(), safe);
        match self {
            Op::Add { name, before } => format!("op\tadd\t{}\t{}\n", safe(name), opt(before)),
            Op::Rename { from, to } => format!("op\trename\t{}\t{}\n", safe(from), safe(to)),
            Op::Delete { name } => format!("op\tdelete\t{}\n", safe(name)),
            Op::Copy { from, name, before } => format!("op\tcopy\t{}\t{}\t{}\n", safe(from), safe(name), opt(before)),
            Op::Move { name, before } => format!("op\tmove\t{}\t{}\n", safe(name), opt(before)),
            Op::Rows { name, at, n } => format!("op\trows\t{}\t{at}\t{n}\n", safe(name)),
            Op::Cols { name, at, n } => format!("op\tcols\t{}\t{at}\t{n}\n", safe(name)),
        }
    }
    pub fn parse(p: &[&str]) -> Option<Op> {
        let plain = crate::book::plain;
        let opt = |t: &str| if t.is_empty() { None } else { Some(plain(t)) };
        Some(match *p.first()? {
            "add" => Op::Add { name: plain(p.get(1)?), before: opt(p.get(2).unwrap_or(&"")) },
            "rename" => Op::Rename { from: plain(p.get(1)?), to: plain(p.get(2)?) },
            "delete" => Op::Delete { name: plain(p.get(1)?) },
            "copy" => Op::Copy { from: plain(p.get(1)?), name: plain(p.get(2)?), before: opt(p.get(3).unwrap_or(&"")) },
            "move" => Op::Move { name: plain(p.get(1)?), before: opt(p.get(2).unwrap_or(&"")) },
            "rows" => Op::Rows { name: plain(p.get(1)?), at: p.get(2)?.parse().ok()?, n: p.get(3)?.parse().ok()? },
            "cols" => Op::Cols { name: plain(p.get(1)?), at: p.get(2)?.parse().ok()?, n: p.get(3)?.parse().ok()? },
            _ => return None,
        })
    }
}

/// Sheets the app keeps for itself; their own shape does not change, so nothing the containers rely on breaks.
const KEPT: [&str; 3] = ["RATIO", "SYNTHETIC", "MarketWatch"];

/// A place on one axis after rows or columns were put in or taken out; `None` once it is gone.
fn slide(v: u32, at: u32, n: i32) -> Option<u32> {
    if n >= 0 {
        Some(if v >= at { v + n as u32 } else { v })
    } else {
        let end = at + (-n) as u32 - 1;
        if v > end {
            Some(v - (-n) as u32)
        } else if v >= at {
            None
        } else {
            Some(v)
        }
    }
}
/// A range after the same change; a range that lay wholly in what was deleted disappears.
fn slide_range(a: Corner, b: Corner, at: u32, n: i32, row: bool) -> Option<(Corner, Corner)> {
    let get = |c: Corner| if row { c.r } else { c.c };
    let (Some((x, _)), Some((y, _))) = (get(a), get(b)) else { return Some((a, b)) };
    let (lo, hi) = (x.min(y), x.max(y));
    // Where an end was deleted, the range closes up to what is left.
    let gone = at.saturating_add(n.unsigned_abs());
    let max = if row { ROWS } else { COLS };
    let lo2 = slide(lo, at, n).unwrap_or(at);
    let hi2 = if n < 0 && (at..gone).contains(&hi) { at - 1 } else { slide(hi, at, n)?.min(max) };
    if lo2 > hi2 {
        return None;
    }
    let put = |mut c: Corner, v: u32| {
        let to = if v == lo { lo2 } else { hi2 };
        let side = if row { &mut c.r } else { &mut c.c };
        *side = side.map(|s| (to, s.1));
        c
    };
    Some((put(a, x), put(b, y)))
}
impl Book {
    /// The name everywhere RATIO, SYNTHETIC and MarketWatch are used to in the containers' own formulas.
    fn protected(name: &str) -> bool {
        KEPT.iter().any(|k| k.eq_ignore_ascii_case(name))
    }
    /// A sheet whose name, rows and columns stay as they are.
    pub fn kept(&self, s: u16) -> bool {
        self.tabs.get(s as usize).is_some_and(|t| Self::protected(&t.name))
    }
    fn sheet_ok(name: &str) -> Result<(), String> {
        if name.is_empty() || name.len() > 31 {
            return Err("A sheet name needs 1 to 31 characters".into());
        }
        if name.starts_with('\'') || name.ends_with('\'') || name.contains(['\\', '/', '?', '*', '[', ']', ':']) {
            return Err("A sheet name cannot have \\ / ? * [ ] : or start or end with '".into());
        }
        Ok(())
    }

    /// Carries out one change, but does not log it (the caller decides whether to).
    fn carry(&mut self, op: &Op) -> Result<(), String> {
        match op {
            Op::Add { name, before } => {
                if self.tab(name).is_some() {
                    return Err(format!("There is already a sheet called {name}"));
                }
                Self::sheet_ok(name)?;
                let at = before.as_deref().and_then(|n| self.tab(n)).unwrap_or(self.tabs.len() as u16);
                self.insert_tab(at, name.clone());
            }
            Op::Rename { from, to } => {
                let i = self.tab(from).ok_or("That sheet does not exist any more")?;
                if Self::protected(from) {
                    return Err(format!("{from} is used by the containers and keeps its name"));
                }
                Self::sheet_ok(to)?;
                if self.tab(to).is_some_and(|j| j != i) {
                    return Err(format!("There is already a sheet called {to}"));
                }
                let old = self.tabs[i as usize].name.clone();
                self.tabs[i as usize].name = to.clone();
                self.rename_in_formulas(&old, to);
            }
            Op::Delete { name } => {
                let i = self.tab(name).ok_or("That sheet does not exist any more")?;
                if Self::protected(name) {
                    return Err(format!("{name} is used by the containers and cannot be deleted"));
                }
                if self.tabs.len() <= 1 {
                    return Err("A workbook needs at least one sheet".into());
                }
                self.delete_in_formulas(name);
                self.remove_tab(i);
            }
            Op::Copy { from, name, before } => {
                let i = self.tab(from).ok_or("That sheet does not exist any more")?;
                if self.tab(name).is_some() {
                    return Err(format!("There is already a sheet called {name}"));
                }
                Self::sheet_ok(name)?;
                let at = before.as_deref().and_then(|n| self.tab(n)).unwrap_or(self.tabs.len() as u16);
                self.copy_tab(i, at, name.clone());
            }
            Op::Move { name, before } => {
                let i = self.tab(name).ok_or("That sheet does not exist any more")?;
                let to = before.as_deref().and_then(|n| self.tab(n)).unwrap_or(self.tabs.len() as u16);
                self.move_tab(i, to);
            }
            Op::Rows { name, at, n } => {
                let i = self.tab(name).ok_or("That sheet does not exist any more")?;
                if Self::protected(name) {
                    return Err(format!("Rows of {name} are used by the containers and cannot be moved"));
                }
                self.lines(i, *at, *n, true)?;
            }
            Op::Cols { name, at, n } => {
                let i = self.tab(name).ok_or("That sheet does not exist any more")?;
                if Self::protected(name) {
                    return Err(format!("Columns of {name} are used by the containers and cannot be moved"));
                }
                self.lines(i, *at, *n, false)?;
            }
        }
        Ok(())
    }
    /// Carries out a change and keeps it for undo and saving. Returns what went wrong, if anything did.
    pub fn reshape(&mut self, op: Op) -> Result<(), String> {
        self.reshape_all(vec![op])
    }
    /// Several changes, undone as one.
    pub fn reshape_all(&mut self, ops: Vec<Op>) -> Result<(), String> {
        let before = self.snapshot();
        match ops.iter().try_for_each(|op| self.carry(op)) {
            Ok(()) => {
                self.ops.extend(ops);
                self.push_shape(before);
                self.after_shape();
                Ok(())
            }
            Err(e) => {
                self.restore_snapshot(before);
                Err(e)
            }
        }
    }
    /// Plays a saved change back while loading a file; mistakes are passed over so the rest still loads.
    pub fn replay(&mut self, op: Op) {
        let _ = self.carry(&op);
        // What was typed in a copied sheet is saved with the sheet itself.
        if let Op::Copy { name, .. } = &op
            && let Some(i) = self.tab(name)
        {
            let t = &mut self.tabs[i as usize];
            (t.edits, t.looks) = Default::default();
        }
        self.ops.push(op);
    }
    pub fn ops_lines(&self) -> String {
        self.ops.iter().map(Op::line).collect()
    }

    fn insert_tab(&mut self, at: u16, name: String) {
        self.tabs.insert(at as usize, crate::book::Tab { name, added: true, ..Default::default() });
        self.fix_fixed(at, 1);
    }
    fn remove_tab(&mut self, i: u16) {
        self.tabs.remove(i as usize);
        self.fix_fixed(i, -1);
    }
    /// Keeps `ratio`, `synth` and `market` pointing at the right sheet after one was put in or taken out before them.
    fn fix_fixed(&mut self, at: u16, by: i32) {
        for v in [&mut self.ratio, &mut self.synth, &mut self.market] {
            if *v >= at {
                *v = v.wrapping_add_signed(by as i16);
            }
        }
    }
    fn copy_tab(&mut self, from: u16, at: u16, name: String) {
        let mut t = self.tabs[from as usize].clone();
        if t.built {
            // The containers write into their own sheet only, so the copy holds plain cells.
            let used = t.used;
            let mut n = crate::book::Tab { widths: t.widths.clone(), used, ..Default::default() };
            n.edits = t.cells.iter().map(|(k, v)| (*k, v.0.clone())).chain(t.edits.clone()).collect();
            n.looks = t.cells.iter().map(|(k, v)| (*k, Look::from(&self.styles[v.1 as usize]))).collect();
            t = n;
        }
        t.name = name;
        t.added = true;
        self.tabs.insert(at as usize, t);
        self.fix_fixed(at, 1);
    }
    fn move_tab(&mut self, from: u16, to: u16) {
        let to = if to > from { to - 1 } else { to };
        let t = self.tabs.remove(from as usize);
        let to = to.min(self.tabs.len() as u16);
        self.tabs.insert(to as usize, t);
        // The simplest way to fix the three special indexes is by name.
        for v in [&mut self.ratio, &mut self.synth, &mut self.market] {
            *v = 0;
        }
        self.ratio = self.tab("RATIO").unwrap_or(self.ratio);
        self.synth = self.tab("SYNTHETIC").unwrap_or(self.synth);
        self.market = self.tab("MarketWatch").unwrap_or(self.market);
    }
    fn after_shape(&mut self) {
        self.clear_spill();
        self.changed();
    }

    /// Rewrites every formula in the book so that references to `old` become `new`.
    fn rename_in_formulas(&mut self, old: &str, new: &str) {
        self.follow(None, |sheet, a, b| {
            if !sheet.split(':').any(|p| p.eq_ignore_ascii_case(old)) {
                return None;
            }
            let part = |p: &str| if p.eq_ignore_ascii_case(old) { new.to_string() } else { p.to_string() };
            Some(Some((Some(sheet.split(':').map(part).collect::<Vec<_>>().join(":")), a, b)))
        });
    }
    /// References to a sheet about to be deleted become #REF!; one that is the end of several sheets gives way to
    /// its neighbour.
    fn delete_in_formulas(&mut self, gone: &str) {
        let order: Vec<String> = self.tabs.iter().map(|t| t.name.clone()).collect();
        let place = |n: &str| order.iter().position(|o| o.eq_ignore_ascii_case(n));
        self.follow(None, |sheet, a, b| {
            if !sheet.split(':').any(|p| p.eq_ignore_ascii_case(gone)) {
                return None;
            }
            let ends = sheet.split_once(':').and_then(|(x, y)| Some((place(x)?, place(y)?, place(gone)?)));
            Some(match ends {
                Some((x, y, g)) if x != y => {
                    let near = |v: usize, o: usize| {
                        if v != g {
                            v
                        } else if o > v {
                            v + 1
                        } else {
                            v - 1
                        }
                    };
                    let (x, y) = (near(x, y), near(y, x));
                    Some((Some(if x == y { order[x].clone() } else { format!("{}:{}", order[x], order[y]) }), a, b))
                }
                _ => None,
            })
        });
    }

    /// Inserts or deletes rows (or columns) of a sheet: its own content moves, and every formula in the book follows.
    fn lines(&mut self, s: u16, at: u32, n: i32, row: bool) -> Result<(), String> {
        let max = if row { ROWS } else { COLS };
        if n > 0 {
            let (used_c, used_r) = self.extent(s);
            let last = if row { used_r } else { used_c };
            if u64::from(last) + n as u64 > u64::from(max) {
                return Err(format!("There is no room for {n} more {}", if row { "rows" } else { "columns" }));
            }
        }
        let name = self.tabs[s as usize].name.clone();
        self.move_own(s, at, n, row);
        // Every other formula in the book that points into this sheet follows; its own were done with its content.
        // One that speaks of several sheets at once (Sheet1:Sheet3!A1) stays, as in Excel.
        self.follow(Some(s), |sheet, a, b| {
            sheet.eq_ignore_ascii_case(&name).then(|| slide_range(a, b, at, n, row).map(|(a, b)| (None, a, b)))
        });
        Ok(())
    }
    /// Moves a sheet's own typed cells, looks, widths and frozen lines, and lets its own formulas that point within
    /// itself follow (handled by `for_formulas` skipping this sheet's *content*, so its *text* is rewritten here).
    fn move_own(&mut self, s: u16, at: u32, n: i32, row: bool) {
        let name = self.tabs[s as usize].name.clone();
        let t = &mut self.tabs[s as usize];
        let key = |(c, r): (u32, u32)| -> Option<(u32, u32)> {
            let v = if row { r } else { c };
            slide(v, at, n).map(|v| if row { (c, v) } else { (v, r) })
        };
        // Within the sheet its name is usually left out.
        let rewrite_own = |text: &str| -> Option<String> {
            rewrite(text, |sheet, a, b| {
                sheet
                    .is_none_or(|x| x.eq_ignore_ascii_case(&name))
                    .then(|| slide_range(a, b, at, n, row).map(|(a, b)| (None, a, b)))
            })
        };
        // The sheet's own content from the Excel file, and its multi-line text cells.
        let cells: Map<(u32, u32), (String, u8)> =
            t.cells.drain().filter_map(|(k, v)| key(k).map(|k| (k, v))).collect();
        t.cells = cells;
        if row {
            let old = std::mem::take(&mut t.file);
            let mut new: Vec<Vec<(u16, u8, std::borrow::Cow<'static, str>)>> = Vec::with_capacity(old.len());
            for (y, line) in old.into_iter().enumerate() {
                let y = y as u32;
                match slide(y, at, n) {
                    None => {}
                    Some(y2) => {
                        if new.len() <= y2 as usize {
                            new.resize(y2 as usize + 1, vec![]);
                        }
                        new[y2 as usize] = line;
                    }
                }
            }
            t.file = new;
        } else {
            for line in &mut t.file {
                let mut out = Vec::with_capacity(line.len());
                for (c, f, v) in line.drain(..) {
                    if let Some(c) = slide(c as u32, at, n) {
                        out.push((c as u16, f, v));
                    }
                }
                *line = out;
            }
        }
        for line in &mut t.file {
            for v in line.iter_mut() {
                if v.2.starts_with('=')
                    && let Some(x) = rewrite_own(&v.2)
                {
                    v.2 = std::borrow::Cow::Owned(x);
                }
            }
        }
        t.used = if row {
            (t.used.0, slide(t.used.1.max(1), at, n).unwrap_or(at.saturating_sub(1)))
        } else {
            (slide(t.used.0.max(1), at, n).unwrap_or(at.saturating_sub(1)), t.used.1)
        };
        let mut edits: Map<(u32, u32), String> = Map::with_capacity_and_hasher(t.edits.len(), Default::default());
        for (k, v) in t.edits.drain() {
            if let Some(k) = key(k) {
                let v = if v.starts_with('=') { rewrite_own(&v).unwrap_or(v) } else { v };
                edits.insert(k, v);
            }
        }
        t.edits = edits;
        let mut looks: Map<(u32, u32), Look> = Map::with_capacity_and_hasher(t.looks.len(), Default::default());
        for (k, v) in t.looks.drain() {
            // (c,0) stands for a whole column and (0,r) for a whole row: only the line along the other axis moves.
            let k = match (k.0, k.1, row) {
                (0, r, true) => slide(r, at, n).map(|r| (0, r)),
                (0, r, false) => Some((0, r)),
                (c, 0, false) => slide(c, at, n).map(|c| (c, 0)),
                (c, 0, true) => Some((c, 0)),
                k => key((k.0, k.1)),
            };
            if let Some(k) = k {
                looks.insert(k, v);
            }
        }
        t.looks = looks;
        t.sieve = t.sieve.take().and_then(|mut x| {
            let one = |v: u32| slide(v, at, n);
            // An end that was deleted closes up to what is left.
            let last = |v: u32| one(v).unwrap_or(at.saturating_sub(1));
            if row {
                x.r0 = one(x.r0)?;
                x.r1 = last(x.r1).min(ROWS);
                x.gone = x.gone.into_iter().filter_map(one).collect();
            } else {
                (x.c0, x.c1) = (one(x.c0).unwrap_or(at), last(x.c1).min(COLS));
                x.rules = x.rules.into_iter().filter_map(|(c, r)| Some((one(c)?, r))).collect();
            }
            (x.r1 > x.r0 && x.c1 >= x.c0).then_some(x)
        });
        let mut wider = HashSet::new();
        if !row {
            for &c in &t.wider {
                if let Some(c) = slide(c, at, n) {
                    wider.insert(c);
                }
            }
            t.wider = wider;
            let widths = std::mem::take(&mut t.widths);
            t.widths = widths.into_iter().filter_map(|(c, w)| slide(c, at, n).map(|c| (c, w))).collect();
        }
        // New lines look like the one before them, as in Excel.
        if n > 0 && at > 1 {
            let new = at..at + n as u32;
            if row {
                let like: Vec<_> =
                    t.file.get(at as usize - 1).into_iter().flatten().map(|c| (c.0, c.1, "".into())).collect();
                if !like.is_empty() {
                    let end = t.file.len().min(new.end as usize);
                    t.file[(at as usize).min(end)..end].fill(like);
                }
            } else {
                for line in &mut t.file {
                    let Some(i) = line.iter().position(|c| u32::from(c.0) == at - 1) else { continue };
                    let f = line[i].1;
                    line.splice(i + 1..i + 1, new.clone().map(|c| (c as u16, f, "".into())));
                }
                if let Some(w) = t.widths.get(&(at - 1)).copied().filter(|w| *w > 0.) {
                    t.widths.extend(new.clone().map(|c| (c, w)));
                    if t.wider.contains(&(at - 1)) {
                        t.wider.extend(new.clone());
                    }
                }
            }
            let near: Vec<_> = t
                .looks
                .iter()
                .filter(|l| if row { l.0.1 } else { l.0.0 } == at - 1)
                .map(|(k, l)| (*k, l.clone()))
                .collect();
            for (k, l) in near {
                t.looks.extend(new.clone().map(|v| (if row { (k.0, v) } else { (v, k.1) }, l.clone())));
            }
        }
    }

    /// Runs `f` over every reference to a named sheet in the formulas of the book, leaving out sheet `skip`, and in
    /// the defined names. A reference without a sheet name speaks of its own sheet, which `f` never needs to know.
    fn follow(
        &mut self,
        skip: Option<u16>,
        mut f: impl FnMut(&str, Corner, Corner) -> Option<Option<(Option<String>, Corner, Corner)>>,
    ) {
        let mut go = |t: &str| rewrite(t, |sheet, a, b| sheet.and_then(|s| f(s, a, b)));
        for (_, t) in self.tabs.iter_mut().enumerate().filter(|(i, _)| skip != Some(*i as u16)) {
            for v in t.file.iter_mut().flatten().filter(|v| v.2.starts_with('=') && v.2.contains('!')) {
                if let Some(n) = go(&v.2) {
                    v.2 = n.into();
                }
            }
            for v in t.edits.values_mut().filter(|v| v.starts_with('=') && v.contains('!')) {
                if let Some(n) = go(v) {
                    *v = n;
                }
            }
        }
        for v in self.names.values_mut() {
            if let Some(n) = go(&format!("={}", v.1)) {
                v.1 = n[1..].to_string();
            }
        }
    }

    /// The step that gives cells, whole columns or whole rows a format. Only the parts set in `look` change.
    pub fn format(&mut self, r: Rng, look: &Look) {
        let looks = &self.tabs[r.s as usize].looks;
        let (all_c, all_r) = (r.w() == COLS as usize, r.h() == ROWS as usize);
        let mut keys: HashSet<(u32, u32)> = HashSet::new();
        if all_r {
            keys.extend((r.c0..=r.c1).map(|c| (c, 0)));
            // Cells and rows with a format of their own take the new one too.
            keys.extend(looks.keys().filter(|k| k.1 > 0 && (r.c0..=r.c1).contains(&k.0)));
            for y in looks.keys().filter(|k| k.0 == 0).map(|k| k.1) {
                keys.extend((r.c0..=r.c1.min(r.c0 + 999)).map(|c| (c, y)));
            }
        } else if all_c {
            keys.extend(self.rows_of(&r).into_iter().map(|y| (0, y)));
            keys.extend(looks.keys().filter(|k| k.0 > 0 && (r.r0..=r.r1).contains(&k.1)));
        } else {
            keys.extend(self.rows_of(&r).into_iter().flat_map(|y| (r.c0..=r.c1).map(move |c| (c, y))));
        }
        let list =
            keys.into_iter().map(|k| (k, Some(look.over(&looks.get(&k).cloned().unwrap_or_default())))).collect();
        self.apply(crate::book::Step::Looks(r.s, list));
    }
    /// Takes away the formats given here; those of the Excel file stay.
    pub fn clear_format(&mut self, r: Rng) {
        let inside = |k: &(u32, u32)| {
            (k.0 == 0 && r.w() == COLS as usize || (r.c0..=r.c1).contains(&k.0))
                && (k.1 == 0 && r.h() == ROWS as usize || (r.r0..=r.r1).contains(&k.1))
                && self.shows(Addr { s: r.s, c: 1, r: k.1 })
        };
        let list: Vec<_> = self.tabs[r.s as usize].looks.keys().filter(|k| inside(k)).map(|k| (*k, None)).collect();
        if !list.is_empty() {
            self.apply(crate::book::Step::Looks(r.s, list));
        }
    }
}
