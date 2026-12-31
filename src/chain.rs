//! Sheet3 of the Excel file: one option in each row. Its prices come from MarketWatch as in the containers, and a click
//! on an expiry shows the days the exchange has.
use crate::{
    book::{Book, Step},
    calc::{Addr, V, column},
    feed::Contract,
    fmt::{EPOCH, read},
    sheet::{expiries, known},
    state::State,
    tools::{Cmd, Item, Which, item},
};
use std::collections::BTreeMap;

/// Script, expiry, strike and CE or PE.
const SCRIPT: u32 = 4;
pub const DAY: u32 = 5;
const STRIKE: u32 = 6;
const KIND: u32 = 7;
/// Rows looked at; the Excel file has 153.
const MOST: u32 = 1000;

/// What the feed knows of an option, by column. The Excel file had the RTD of another program here.
fn formula(c: &str, r: u32) -> String {
    let key = format!("$D{r}&$F{r}&$G{r}&$E{r}");
    match c {
        "R" => format!("=VLOOKUP({key},MarketWatch!$AP$16:$AT$4938,2,FALSE)"),
        "T" => format!("=VLOOKUP({key},MarketWatch!$AP$16:$AT$4938,3,FALSE)"),
        "Z" => format!("=VLOOKUP({key},MarketWatch!$AP$16:$AT$4938,4,FALSE)"),
        c => format!("=INDEX(MarketWatch!${c}$16:${c}$4938,MATCH({key},MarketWatch!$AP$16:$AP$4938,0))"),
    }
}

/// The nearest expiry of each script in the sheet and the one after it, as they stand in its rows now.
pub type Weeks = BTreeMap<String, [i64; 2]>;

impl Book {
    /// Gives the rows of Sheet3 the prices of MarketWatch. Done once, before the user's changes are read.
    pub(crate) fn chain_formulas(&mut self) {
        let Some(s) = self.tab("Sheet3") else { return };
        let mut days: BTreeMap<String, Vec<i64>> = BTreeMap::new();
        let mut new = vec![];
        for r in 1..=self.extent(s).1.min(MOST) {
            let a = Addr { s, c: DAY, r };
            let (Some((script, _)), Some(day)) = (self.option(a), self.day(a)) else { continue };
            days.entry(script).or_default().push(day);
            for c in ["P", "Q", "R", "T", "Z", "AE"] {
                let c1 = column(c).unwrap_or(1);
                new.push(((c1, r), (formula(c, r), self.own(Addr { s, c: c1, r }).map_or(0, |o| o.1))));
            }
        }
        for (script, mut d) in days {
            d.sort_unstable();
            d.dedup();
            self.weeks.insert(script, [d[0], d.get(1).copied().unwrap_or(d[0])]);
        }
        let tab = &mut self.tabs[s as usize];
        tab.chain = true;
        // Opens with its headings in view.
        tab.start = None;
        tab.cells.extend(new);
        tab.widths.insert(DAY, 96.);
    }
    /// The file has the two weeks that were next when it was saved. They become the two that are next now.
    /// A day the user chose stays.
    pub fn roll(&mut self, today: i64) {
        let mut turn: BTreeMap<String, [[i64; 2]; 2]> = BTreeMap::new();
        for (script, old) in &mut self.weeks {
            let list = expiries(script, today);
            let Some(&a) = list.first() else { continue };
            let new = [a, list.get(1).copied().unwrap_or(a)];
            if *old != new {
                turn.insert(script.clone(), [*old, new]);
                *old = new;
            }
        }
        if turn.is_empty() {
            return;
        }
        let mut dirty = vec![];
        for s in 0..self.tabs.len() as u16 {
            if !self.tabs[s as usize].chain {
                continue;
            }
            for r in 1..=self.extent(s).1.min(MOST) {
                let a = Addr { s, c: DAY, r };
                let Some((script, _)) = self.option(a) else { continue };
                let (Some([old, new]), Some((t, style))) = (turn.get(&script), self.own(a)) else { continue };
                let Some(i) = old.iter().position(|d| t == (d + EPOCH).to_string()) else { continue };
                self.tabs[s as usize].cells.insert((DAY, r), ((new[i] + EPOCH).to_string(), style));
                dirty.push(a);
            }
        }
        if !dirty.is_empty() {
            self.touched(&dirty, &[]);
        }
    }
    /// Containers whose expiry is over go on to the next one, and so do days the user chose in Sheet3. Not a step to
    /// undo. `hold` is a container whose box is open. True when anything changed.
    pub fn renew(&mut self, live: i64, hold: Option<usize>) -> bool {
        let mut any = false;
        for i in (0..self.blocks.len()).filter(|i| Some(*i) != hold) {
            let s = &self.blocks[i];
            // A day worked out from the weekday gives way to the exchange's own list as soon as that is there.
            let guess = self.guess[i].as_ref().is_some_and(|g| *g == (s.script.clone(), s.expiry));
            if s.expiry >= live && !guess {
                continue;
            }
            let list = expiries(&s.script, live);
            let Some(&first) = list.first().filter(|_| s.expiry < live || !list.contains(&s.expiry)) else { continue };
            self.guess[i] = Some((s.script.clone(), first));
            self.blocks[i].expiry = first;
            self.block(i);
            any = true;
        }
        let mut old = vec![];
        for (s, t) in self.tabs.iter().enumerate().filter(|(_, t)| t.chain) {
            for (c, r) in t.edits.keys().filter(|k| k.0 == DAY) {
                let a = Addr { s: s as u16, c: *c, r: *r };
                if self.option(a).is_some() && self.day(a).is_some_and(|d| d < live) {
                    old.push((a, None));
                }
            }
        }
        if !old.is_empty() {
            self.swap(Step::Cells(old));
            any = true;
        }
        any
    }
    /// Script and whether it is a put, when this row of Sheet3 holds an option.
    pub fn option(&self, a: Addr) -> Option<(String, bool)> {
        let word = |c| self.text(Addr { c, ..a }).trim_start_matches('\'').trim().to_uppercase();
        let kind = word(KIND);
        if kind != "CE" && kind != "PE" {
            return None;
        }
        Some(word(SCRIPT)).filter(|s| known(s)).map(|s| (s, kind == "PE"))
    }
    /// The expiry in the row of `a`, in days from 1970.
    pub fn day(&self, a: Addr) -> Option<i64> {
        match read(&self.text(Addr { c: DAY, ..a })).0 {
            V::Num(n) if (EPOCH as f64..200_000.).contains(&n) => Some(n as i64 - EPOCH),
            _ => None,
        }
    }
    /// Every option of Sheet3, for the feed.
    pub fn chain(&self) -> Vec<Contract> {
        let mut out = vec![];
        for s in (0..self.tabs.len() as u16).filter(|s| self.tabs[*s as usize].chain) {
            for r in 1..=self.extent(s).1.min(MOST) {
                let a = Addr { s, c: DAY, r };
                if let Some((script, put)) = self.option(a)
                    && let Some(day) = self.day(a)
                    && let V::Num(k) = read(&self.text(Addr { c: STRIKE, ..a })).0
                    && (1. ..1e6).contains(&k)
                    && k.fract() == 0.
                {
                    out.push(Contract { script, day, strike: k as i32, put });
                }
            }
        }
        out
    }
    /// The rows around `a` with the same script, kind and expiry.
    pub fn together(&self, a: Addr) -> (u32, u32) {
        let of = |r| (self.option(Addr { r, ..a }), self.day(Addr { r, ..a }));
        let me = of(a.r);
        let from = (1..a.r).rev().take_while(|r| of(*r) == me).last().unwrap_or(a.r);
        let to = (a.r + 1..=self.extent(a.s).1).take_while(|r| of(*r) == me).last().unwrap_or(a.r);
        (from, to)
    }
    /// True for an expiry in Sheet3, which has a list.
    pub fn pick(&self, a: Addr) -> bool {
        a.c == DAY && self.tabs.get(a.s as usize).is_some_and(|t| t.chain) && self.option(a).is_some()
    }
}

impl State {
    /// Opens the list of expiries under the chosen cell, when it is one of Sheet3.
    pub fn open_days(&mut self) -> bool {
        if !self.book.pick(self.sel) || self.tab != self.sel.s {
            return false;
        }
        let at = self.under(DAY, self.sel.r);
        self.open_menu(Which::Days, at);
        true
    }
    pub(crate) fn day_items(&self) -> Vec<Item> {
        let a = self.sel;
        let Some((script, put)) = self.book.option(a) else { return vec![] };
        let (from, to) = self.book.together(a);
        let kind = if put { "PE" } else { "CE" };
        let head = match from == to {
            true => format!("{script} {kind}, row {from}"),
            false => format!("{script} {kind}, rows {from} to {to}"),
        };
        let now = self.book.day(a);
        let mut v = vec![item(head, "", Cmd::Nothing).on(false)];
        v.extend(expiries(&script, self.live).into_iter().enumerate().map(|(i, d)| {
            let i1 = item(crate::sheet::date(d), &crate::sheet::until(d, self.today), Cmd::Day(d)).tick(now == Some(d));
            if i == 0 { i1.line() } else { i1 }
        }));
        v
    }
    /// Puts an expiry into all rows that belong together, as one step to undo.
    pub fn set_day(&mut self, day: i64) {
        let a = self.sel;
        if !self.book.pick(a) {
            return;
        }
        if self.book.day(a) == Some(day) {
            return;
        }
        let (from, to) = self.book.together(a);
        let t = (day + EPOCH).to_string();
        let list = (from..=to).map(|r| Addr { r, ..a }).map(|a| {
            // The day the sheet has by itself is not kept as a change, so it goes on to the next week by itself.
            let own = self.book.own(a).is_some_and(|o| o.0 == t);
            (a, (!own).then(|| t.clone()))
        });
        self.book.apply(Step::Cells(list.collect()));
    }
    /// What the bottom line says of the prices in the chosen row of Sheet3.
    pub fn row_note(&self) -> Option<String> {
        let a = self.sel;
        if self.book.live.is_none() || !self.book.tabs.get(a.s as usize)?.chain {
            return None;
        }
        let ((script, _), day) = (self.book.option(a)?, self.book.day(a)?);
        if day < self.live {
            return Some("This expiry has passed: click it to choose another".into());
        }
        self.feed_note(&script, day).map(|n| n.0)
    }
}
