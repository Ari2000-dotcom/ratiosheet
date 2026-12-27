//! Rows and columns on their way: after a filter, a sort, or lines put in or taken out, each glides from where it was.
//! Only the drawing moves; clicks and keys act on the new places at once.
use crate::{book::Tab, calc::Rng, grid::RH, sieve::above, state::State};
use std::collections::HashMap;

pub enum Kind {
    /// Rows or columns were hidden or shown.
    Same,
    /// Lines put in (above 0) or taken out before a place, one after the other.
    Rows(Vec<(u32, i32)>),
    Cols(Vec<(u32, i32)>),
    /// Rows of a range in another order: from the new row to the old one.
    Sort(Rng, HashMap<u32, u32>),
}
pub struct Flow {
    pub s: u16,
    pub id: u32,
    pub kind: Kind,
    gone: Vec<u32>,
    /// Left edge of each column.
    xs: Vec<f32>,
    /// How far the sheet was scrolled before, and after.
    at: (f32, f32),
    pub end: Option<(f32, f32)>,
}

/// Where a line stood before `ops`; `None` when it is new.
fn before(mut v: u32, ops: &[(u32, i32)]) -> Option<u32> {
    for (at, n) in ops.iter().rev() {
        let k = n.unsigned_abs();
        v = match *n > 0 {
            _ if v < *at => v,
            true if v < at + k => return None,
            true => v - k,
            false => v + k,
        };
    }
    Some(v)
}

impl Flow {
    /// How far row `r`, now at `y`, has to come in column `c`; `None` when it was not to be seen.
    pub fn down(&self, c: u32, r: u32, y: f32, still: bool) -> Option<f32> {
        let old = match &self.kind {
            Kind::Rows(ops) => before(r, ops)?,
            Kind::Sort(a, m) if (a.c0..=a.c1).contains(&c) => m.get(&r).copied().unwrap_or(r),
            _ => r,
        };
        if self.gone.binary_search(&old).is_ok() {
            return None;
        }
        let by = if still { 0. } else { self.end.map_or(0., |e| e.1) - self.at.1 };
        Some(above(&self.gone, old) as f32 * RH - y + by)
    }
    pub fn right(&self, c: u32, x: f32, still: bool) -> Option<f32> {
        let old = if let Kind::Cols(ops) = &self.kind { before(c, ops)? } else { c } as usize;
        let (Some(a), Some(b)) = (self.xs.get(old), self.xs.get(old + 1)) else { return Some(0.) };
        if a == b {
            return None;
        }
        Some(a - x + if still { 0. } else { self.end.map_or(0., |e| e.0) - self.at.0 })
    }
    /// Where a row that is hidden now stood on the screen, when it was to be seen before.
    pub fn ghost(&self, r: u32, still: bool) -> Option<f32> {
        if !matches!(self.kind, Kind::Same) || self.gone.binary_search(&r).is_ok() {
            return None;
        }
        Some(above(&self.gone, r) as f32 * RH - if still { 0. } else { self.at.1 })
    }
    /// Were these rows hidden as they are now?
    pub fn same_rows(&self, gone: &[u32]) -> bool {
        self.gone == gone
    }
}

impl State {
    /// Remembers how the sheet in view stands, to be kept in `flow` once it has changed.
    pub fn flowing(&mut self, kind: Kind) -> Option<Flow> {
        if !self.motion.on || self.tab == self.book.ratio {
            return None;
        }
        self.flows = self.flows.wrapping_add(1);
        let mut x = 0.;
        let mut xs = vec![0.];
        for c in 1..=self.book.extent(self.tab).0 + 60 {
            xs.push(x);
            x += self.book.width(self.tab, c);
        }
        xs.push(x);
        // What stands elsewhere now has not changed.
        self.motion.settled();
        let gone = self.book.gone(self.tab).to_vec();
        Some(Flow { s: self.tab, id: self.flows, kind, gone, xs, at: (self.left, self.over), end: None })
    }
    /// The movement that belongs to a step undone or redone; `ops` are the changes of shape before it.
    pub fn flow_back(&self, old: Option<Flow>, ops: &[crate::shape::Op]) -> Option<Flow> {
        use crate::shape::Op;
        let mut old = old.filter(|f| f.s == self.tab)?;
        let new = &self.book.ops;
        let tab: &Tab = &self.book.tabs[self.tab as usize];
        let list: Vec<(&Op, i32)> = if new.len() < ops.len() {
            ops[new.len()..].iter().rev().map(|o| (o, -1)).collect()
        } else {
            new[ops.len()..].iter().map(|o| (o, 1)).collect()
        };
        if list.is_empty() {
            return (!old.same_rows(self.book.gone(self.tab))).then_some(old);
        }
        let mine = |n: &str| n.eq_ignore_ascii_case(&tab.name);
        let rows = |o: &(&Op, i32)| match o.0 {
            Op::Rows { name, at, n } if mine(name) => Some((*at, n * o.1)),
            _ => None,
        };
        let cols = |o: &(&Op, i32)| match o.0 {
            Op::Cols { name, at, n } if mine(name) => Some((*at, n * o.1)),
            _ => None,
        };
        old.kind = match list.iter().map(rows).collect::<Option<Vec<_>>>() {
            Some(l) => Kind::Rows(l),
            None => Kind::Cols(list.iter().map(cols).collect::<Option<Vec<_>>>()?),
        };
        Some(old)
    }
}
