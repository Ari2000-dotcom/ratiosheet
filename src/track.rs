//! Remembers which cells each formula has read, so that a change works out again only what hangs on it.
use crate::{
    book::Book,
    calc::{Addr, Rng, parse},
    change::inside_rng,
};
use std::{
    cell::Cell,
    collections::{HashMap, HashSet},
    hash::{BuildHasherDefault, Hasher},
};

/// A quick hash for places and short texts; the keys come from the user's own workbook.
#[derive(Default, Clone)]
pub struct Quick(u64);
impl Quick {
    fn add(&mut self, x: u64) {
        self.0 = (self.0.rotate_left(5) ^ x).wrapping_mul(0xf135_7aea_2e62_a9c5);
    }
}
impl Hasher for Quick {
    fn finish(&self) -> u64 {
        self.0.rotate_left(26)
    }
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes.chunks(8) {
            let mut x = [0; 8];
            x[..b.len()].copy_from_slice(b);
            self.add(u64::from_le_bytes(x) ^ (b.len() as u64) << 56);
        }
    }
    fn write_u8(&mut self, x: u8) {
        self.add(x.into());
    }
    fn write_u16(&mut self, x: u16) {
        self.add(x.into());
    }
    fn write_u32(&mut self, x: u32) {
        self.add(x.into());
    }
    fn write_u64(&mut self, x: u64) {
        self.add(x);
    }
    fn write_usize(&mut self, x: usize) {
        self.add(x as u64);
    }
}
pub type Map<K, V> = HashMap<K, V, BuildHasherDefault<Quick>>;
pub type Set<K> = HashSet<K, BuildHasherDefault<Quick>>;

/// Who has read what. A formula may stand in a list although it no longer reads the cell: it is then worked out
/// once too often, never too seldom.
#[derive(Default)]
pub struct Reads {
    /// The formula at work; it is noted down for every cell it asks for.
    pub reader: Option<Addr>,
    cells: Map<Addr, Vec<Addr>>,
    /// By sheet.
    ranges: Map<u16, Vec<(Rng, Addr)>>,
    /// Lookup tables made for a column, and the formulas that searched in them.
    tables: Map<Rng, Vec<Addr>>,
    /// Formulas whose value can differ at any time, such as NOW and RAND.
    pub loose: Set<Addr>,
    /// Something was worked out whose result depends on where the work began: a circle, or a chain too long.
    pub odd: bool,
    /// Sheets of which whole columns or rows were read: there it matters how far the content goes.
    whole: Cell<u128>,
    noted: usize,
    /// How many notes there were after the last tidying.
    tidy: usize,
}
impl Reads {
    pub fn cell(&mut self, a: Addr) {
        if let Some(f) = self.reader {
            self.cells.entry(a).or_default().push(f);
            self.noted += 1;
        }
    }
    pub fn range(&mut self, r: Rng) {
        if let Some(f) = self.reader {
            self.ranges.entry(r.s).or_default().push((r, f));
        }
    }
    pub fn table(&mut self, r: Rng) {
        if let Some(f) = self.reader {
            self.tables.entry(r).or_default().push(f);
            self.noted += 1;
        }
    }
    pub fn whole(&self, s: u16) {
        self.whole.set(self.whole.get() | 1 << s.min(127));
    }
    pub fn is_whole(&self, s: u16) -> bool {
        self.whole.get() & 1 << s.min(127) != 0
    }
    #[cfg(test)]
    pub fn size(&self) -> usize {
        let lists = self.cells.values().chain(self.tables.values()).map(Vec::len).sum::<usize>();
        lists + self.ranges.values().map(Vec::len).sum::<usize>()
    }
    pub fn clear(&mut self) {
        *self = Self::default();
    }
    /// The same note is written again each time a formula is worked out, so the lists are cleaned now and then.
    fn tidy_up(&mut self) {
        if self.noted < 2 * self.tidy + 100_000 {
            return;
        }
        for l in self.cells.values_mut().chain(self.tables.values_mut()) {
            l.sort_unstable();
            l.dedup();
        }
        self.noted = self.cells.values().chain(self.tables.values()).map(Vec::len).sum();
        self.tidy = self.noted;
    }
}
/// Functions that look at more than the values of cells.
pub fn is_loose(name: &str) -> bool {
    matches!(
        name,
        "NOW"
            | "TODAY"
            | "RAND"
            | "RANDBETWEEN"
            | "RANDARRAY"
            | "CELL"
            | "INFO"
            | "SHEET"
            | "SHEETS"
            | "FORMULATEXT"
            | "ISFORMULA"
    )
}

impl Book {
    /// Forgets the values that hang on these cells, or everything where that is not certain.
    /// `reach` is how far the sheets went before the change.
    pub(crate) fn touched(&mut self, cells: &[Addr], reach: &[(u16, (u32, u32))]) {
        let moved = reach.iter().any(|(s, e)| self.reads.is_whole(*s) && self.extent(*s) != *e);
        // Only what was typed here can fill several cells.
        let several = |b: &Self, a: &Addr| {
            let t = b.tabs.get(a.s as usize).and_then(|t| t.edits.get(&(a.c, a.r))).map_or("", String::as_str);
            t.len() > 1 && t.starts_with('=') && parse(t, b, a.s).is_ok_and(|e| crate::arrays::may(&e))
        };
        if moved || self.reads.odd || self.has_spill() || cells.len() > 5000 || cells.iter().any(|a| several(self, a)) {
            return self.changed();
        }
        self.version += 1;
        let mut todo: Vec<Addr> = cells.to_vec();
        todo.extend(self.reads.loose.drain());
        let mut seen: Set<Addr> = todo.iter().copied().collect();
        let mut looked = 0;
        while let Some(a) = todo.pop() {
            self.forget(a);
            let mut next = self.reads.cells.remove(&a).unwrap_or_default();
            let ranges = self.reads.ranges.get(&a.s).map_or(&[][..], |l| l);
            next.extend(ranges.iter().filter(|r| inside_rng(&r.0, a)).map(|r| r.1));
            looked += ranges.len();
            let gone: Vec<Rng> = self.reads.tables.keys().filter(|r| inside_rng(r, a)).copied().collect();
            for r in gone {
                next.extend(self.reads.tables.remove(&r).unwrap_or_default());
            }
            todo.extend(next.into_iter().filter(|f| seen.insert(*f)));
            // By then, starting anew is quicker.
            if looked > 20_000_000 {
                self.version -= 1;
                return self.changed();
            }
        }
        self.reads.ranges.values_mut().for_each(|l| l.retain(|r| !seen.contains(&r.1)));
        self.reads.tidy_up();
    }
}
