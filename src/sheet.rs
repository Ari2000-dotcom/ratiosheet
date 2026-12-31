//! What one container holds: the chosen script, strikes and ratios, the strike pairs they give,
//! and the choices offered for each box. No prices here yet.

use std::{collections::BTreeMap, sync::RwLock};

/// Most rows in one container.
pub const ROWS: usize = 1000;

/// Name in the sheet, other names people type, start, end, step, expiry weekday (0 = Monday), weekly or monthly.
/// The strikes are only a starting point when a script is picked.
type Script = (&'static str, &'static str, i32, i32, i32, i64, bool);
const SCRIPTS: [Script; 6] = [
    ("NIFTY", "NIFTY 50", 25500, 24000, 50, 1, true),
    ("BANKNIFTY", "NIFTY BANK", 63000, 60000, 100, 1, false),
    ("FINNIFTY", "FIN SERVICE", 28000, 26500, 50, 1, false),
    ("MIDCPNIFTY", "MIDCAP SELECT", 14000, 12400, 100, 1, false),
    ("BSX", "SENSEX", 80000, 73000, 500, 3, true),
    ("BKX", "BANKEX", 70000, 67000, 100, 3, false),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Field {
    Script,
    Expiry,
    Kind,
    Start,
    End,
    Step,
    Diff,
    /// Quantity: ratio group, then leg.
    Qty(u8, u8),
}
use Field::*;
/// The boxes of a container. Ratios from the third on stand on the board and have none.
pub const FIELDS: [Field; 11] =
    [Script, Expiry, Kind, Start, End, Step, Diff, Qty(0, 0), Qty(0, 1), Qty(1, 0), Qty(1, 1)];
/// Most ratios side by side in one container, as the block in the sheet has room for so many.
pub const RATIOS: usize = 6;

#[derive(Clone, PartialEq, Debug)]
pub enum Val {
    Name(String),
    Day(i64),
    Put(bool),
    Num(i32),
}

#[derive(Clone, PartialEq, Debug)]
pub struct Choice {
    pub label: String,
    pub hint: String,
    pub val: Val,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Sheet {
    pub script: String,
    /// Days from 1970.
    pub expiry: i64,
    pub put: bool,
    pub start: i32,
    pub end: i32,
    pub step: i32,
    pub diff: i32,
    /// For each ratio how many of the first strike are sold and of the second bought: 1:4 is [4, 1].
    pub qty: Vec<[i32; 2]>,
}

impl Sheet {
    /// The block in the user's picture.
    pub fn picture() -> Self {
        Self {
            script: "BSX".into(),
            expiry: days(2026, 7, 16),
            put: true,
            start: 80000,
            end: 73000,
            step: 500,
            diff: 500,
            qty: vec![[2, 1], [3, 1]],
        }
    }
    pub fn starter(script: &str, put: bool, today: i64) -> Self {
        let mut s = Self { put, ..Self::picture() };
        s.set(Script, Val::Name(script.into()), today);
        s
    }

    /// Strikes of the two legs in each row, from Start to End: puts go up from the lower of the two, calls go
    /// down from the higher, as in Excel. Both legs stay inside the range; Excel ignores its far end and always
    /// lists 80 rows.
    pub fn pairs(&self) -> Vec<(i32, i32)> {
        let (low, high) = (self.start.min(self.end), self.start.max(self.end));
        let (from, way) = if self.put { (low, 1) } else { (high, -1) };
        (0..ROWS as i32)
            .map(|i| from + way * i * self.step)
            .map(|k| (k, k + way * self.diff))
            .take_while(|(_, b)| (low..=high).contains(b))
            .collect()
    }

    /// 0 for a ratio that is no longer there.
    fn leg(&self, g: u8, l: u8) -> i32 {
        self.qty.get(g as usize).map_or(0, |q| q[l as usize])
    }
    /// "1:4": one bought against four sold.
    pub fn ratio(&self, g: usize) -> String {
        format!("{}:{}", self.leg(g as u8, 1), self.leg(g as u8, 0))
    }
    pub fn text(&self, f: Field) -> String {
        match f {
            Script => self.script.clone(),
            Expiry => date(self.expiry),
            Kind => if self.put { "PE" } else { "CE" }.into(),
            Start => self.start.to_string(),
            End => self.end.to_string(),
            Step => self.step.to_string(),
            Diff => self.diff.to_string(),
            Qty(g, l) => self.leg(g, l).to_string(),
        }
    }

    pub fn set(&mut self, f: Field, v: Val, today: i64) {
        match (f, v) {
            (Script, Val::Name(n)) => {
                if n == self.script {
                    return;
                }
                if let Some(s) = SCRIPTS.iter().find(|s| s.0 == n) {
                    (self.start, self.end, self.step, self.diff) = (s.2, s.3, s.4, s.4);
                }
                self.script = n;
                self.expiry = expiries(&self.script, today)[0];
            }
            (Expiry, Val::Day(d)) => self.expiry = d,
            (Kind, Val::Put(p)) => self.put = p,
            (Start, Val::Num(n)) => self.start = n,
            (End, Val::Num(n)) => self.end = n,
            (Step, Val::Num(n)) => self.step = n,
            (Diff, Val::Num(n)) => self.diff = n,
            (Qty(g, l), Val::Num(n)) => {
                if let Some(q) = self.qty.get_mut(g as usize) {
                    q[l as usize] = n;
                }
            }
            _ => {}
        }
    }

    /// Every choice for a box, before anything is typed.
    fn all(&self, f: Field, today: i64) -> Vec<Choice> {
        let nums = |v: Vec<i32>| {
            v.into_iter().map(|n| Choice { label: n.to_string(), hint: String::new(), val: Val::Num(n) }).collect()
        };
        match f {
            Script => SCRIPTS
                .iter()
                .map(|s| Choice { label: s.0.into(), hint: s.1.into(), val: Val::Name(s.0.into()) })
                .collect(),
            Expiry => expiries(&self.script, today)
                .into_iter()
                .map(|d| Choice { label: date(d), hint: until(d, today), val: Val::Day(d) })
                .collect(),
            Kind => [("PE", "Put", true), ("CE", "Call", false)]
                .map(|(a, b, p)| Choice { label: a.into(), hint: b.into(), val: Val::Put(p) })
                .into(),
            Start | End => {
                let now = if f == Start { self.start } else { self.end };
                nums((-20..=20).map(|i| now + i * self.step).filter(|n| *n > 0).collect())
            }
            Step | Diff => {
                let mut v = vec![25, 50, 100, 200, 250, 300, 500, 1000, 1500, 2000];
                let now = if f == Step { self.step } else { self.diff };
                if !v.contains(&now) {
                    v.push(now);
                    v.sort();
                }
                nums(v)
            }
            Qty(g, l) => {
                let now = self.leg(g, l);
                let mut v: Vec<i32> = (1..=10).collect();
                if now > 10 {
                    v.push(now);
                }
                nums(v)
            }
        }
    }

    /// Choices for what is typed so far, best first; `None` means nothing was typed. What the user typed is
    /// always offered when it makes sense, so a value need not be in the list.
    pub fn choices(&self, f: Field, typed: Option<&str>, today: i64) -> Vec<Choice> {
        let all = self.all(f, today);
        let Some(q) = typed.map(|q| q.trim().to_uppercase()) else { return all };
        if q.is_empty() {
            return all;
        }
        match f {
            Script => {
                let rank = |c: &Choice| {
                    [c.label == q || c.hint == q, c.label.starts_with(&q), c.hint.starts_with(&q)]
                        .iter()
                        .position(|x| *x)
                        .or((c.label.contains(&q) || c.hint.contains(&q)).then_some(3))
                };
                let mut hit: Vec<_> = all.into_iter().filter_map(|c| rank(&c).map(|r| (r, c))).collect();
                hit.sort_by_key(|x| x.0);
                let exact = hit.first().is_some_and(|x| x.0 == 0);
                let mut out: Vec<Choice> = hit.into_iter().map(|x| x.1).collect();
                let name = q.len() >= 2 && q.chars().all(|c| c.is_ascii_alphanumeric() || "&- ".contains(c));
                if !exact && name {
                    out.push(Choice { label: q.clone(), hint: "Use as typed".into(), val: Val::Name(q) });
                }
                out
            }
            Expiry => {
                let own = parse(&q, today);
                let mut out: Vec<Choice> = own
                    .map(|d| Choice { label: date(d), hint: until(d, today), val: Val::Day(d) })
                    .into_iter()
                    .collect();
                out.extend(all.into_iter().filter(|c| c.label.starts_with(&q) && c.val != Val::Day(own.unwrap_or(-1))));
                out
            }
            Kind => {
                all.into_iter().filter(|c| c.label.starts_with(&q) || c.hint.to_uppercase().starts_with(&q)).collect()
            }
            _ => {
                let top = if matches!(f, Qty(..)) { 9999 } else { 500_000 };
                let Some(n) = q.replace(',', "").parse::<i32>().ok().filter(|n| (1..=top).contains(n)) else {
                    return vec![];
                };
                let mut out = vec![Choice { label: n.to_string(), hint: String::new(), val: Val::Num(n) }];
                out.extend(all.into_iter().filter(|c| c.val != Val::Num(n) && c.label.starts_with(&n.to_string())));
                out
            }
        }
    }

    /// The same without expiries that are over: `live` is the first day that still trades.
    pub fn offer(&self, f: Field, typed: Option<&str>, today: i64, live: i64) -> Vec<Choice> {
        let mut v = self.choices(f, typed, today);
        v.retain(|c| !matches!(c.val, Val::Day(d) if d < live));
        v
    }

    /// The value when the typed text is complete by itself; used when the user clicks away.
    pub fn complete(&self, f: Field, typed: &str, today: i64) -> Option<Val> {
        let q = typed.trim().to_uppercase();
        if q.is_empty() {
            return None;
        }
        let c = self.choices(f, Some(&q), today).into_iter().next()?;
        (matches!(f, Start | End | Step | Diff | Qty(..))
            || c.label == q
            || c.hint.to_uppercase() == q
            || f == Expiry && parse(&q, today).is_some())
        .then_some(c.val)
    }
}

/// Expiries the exchange really has, as the data feed tells them. Without it they are worked out from the weekday.
static LISTED: RwLock<BTreeMap<String, Vec<i64>>> = RwLock::new(BTreeMap::new());
pub fn list(script: String, mut days: Vec<i64>) {
    days.sort_unstable();
    if let Ok(mut l) = LISTED.write() {
        l.insert(script, days);
    }
}

/// Script names in the list, for the table of index prices.
pub fn scripts() -> impl Iterator<Item = &'static str> {
    SCRIPTS.iter().map(|s| s.0)
}

/// True for the scripts in the list, whose strikes and expiry day are known.
pub fn known(script: &str) -> bool {
    SCRIPTS.iter().any(|s| s.0 == script)
}

/// A typed ratio: 1:4, 4:1, 1/4 or only 4 all mean one bought against four sold; the larger number is the one sold.
pub fn ratio(t: &str) -> Option<[i32; 2]> {
    let v: Option<Vec<i32>> = t
        .split([':', '/', '-', ' '])
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| p.parse().ok().filter(|n| (1..=9999).contains(n)))
        .collect();
    match v?[..] {
        [n] => Some([n, 1]),
        [a, b] => Some([a.max(b), a.min(b)]),
        _ => None,
    }
}

/// What to tell the user when nothing fits.
pub fn help(f: Field) -> &'static str {
    match f {
        Script => "Type at least 2 letters",
        Expiry => "Type a date to come, as 29-12-26",
        Kind => "Type PE or CE",
        Qty(..) => "Type 1 to 9999",
        _ => "Type a number above 0",
    }
}

pub fn days(y: i64, m: i64, d: i64) -> i64 {
    let (y, m) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * m + 2) / 5 + d - 1;
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}
pub fn civil(n: i64) -> (i64, i64, i64) {
    let z = n + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, doy - (153 * mp + 2) / 5 + 1)
}
pub fn weekend(n: i64) -> bool {
    weekday(n) > 4
}
/// 0 = Monday.
fn weekday(n: i64) -> i64 {
    (n + 3).rem_euclid(7)
}
pub fn date(n: i64) -> String {
    let (y, m, d) = civil(n);
    format!("{d:02}-{m:02}-{:02}", y % 100)
}
pub fn until(d: i64, today: i64) -> String {
    match d - today {
        ..0 => "Expired".into(),
        0 => "Today".into(),
        1 => "Tomorrow".into(),
        n => format!("{n} days"),
    }
}

const MONTHS: [&str; 12] = ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"];

/// 29-12-26, 29/12/2026, 291226, 29 DEC 26, 29DEC; without a year, the next such date.
fn parse(q: &str, today: i64) -> Option<i64> {
    let mut part: Vec<String> = vec![];
    for c in q.chars() {
        let kind = |c: char| if c.is_ascii_digit() { 1 } else { i32::from(c.is_ascii_alphabetic()) * 2 };
        let same = part.last().and_then(|p| p.chars().last()).is_some_and(|l| kind(l) == kind(c) && kind(c) != 0);
        match (kind(c), same) {
            (0, _) => part.push(String::new()),
            (_, true) => part.last_mut()?.push(c),
            _ => part.push(c.into()),
        }
    }
    part.retain(|p| !p.is_empty());
    if let [one] = &part[..]
        && one.len() == 6
        && one.chars().all(|c| c.is_ascii_digit())
    {
        part = [&one[..2], &one[2..4], &one[4..]].map(String::from).into();
    }
    let (d, m) = (part.first()?.parse::<i64>().ok()?, part.get(1)?);
    let m =
        m.parse::<i64>().ok().or(MONTHS.iter().position(|x| m.len() >= 3 && m.starts_with(x)).map(|i| i as i64 + 1))?;
    let make = |y: i64| {
        let n = (1..=12).contains(&m).then(|| days(y, m, d))?;
        (civil(n) == (y, m, d)).then_some(n)
    };
    match part.get(2) {
        Some(y) => {
            let n = y.parse::<i64>().ok()?;
            match y.len() {
                2 => make(2000 + n),
                4 if (2000..2100).contains(&n) => make(n),
                _ => None,
            }
        }
        None if part[1].chars().all(|c| c.is_ascii_digit()) && part[1].len() < 2 => None,
        None => {
            let y = civil(today).0;
            make(y).filter(|n| *n >= today).or_else(|| make(y + 1))
        }
    }
}

/// Next expiries by weekday; one day earlier on fixed national holidays. Other holidays are not known here, so
/// the broker's contract list must replace this when it is connected.
pub fn expiries(script: &str, today: i64) -> Vec<i64> {
    let real = LISTED.read().ok().and_then(|l| l.get(script).cloned()).unwrap_or_default();
    let real: Vec<i64> = real.into_iter().filter(|d| *d >= today).collect();
    if !real.is_empty() {
        return real;
    }
    let (wd, weekly) = SCRIPTS.iter().find(|s| s.0 == script).map_or((1, false), |s| (s.5, s.6));
    let shift = |n: i64| {
        let (_, m, d) = civil(n);
        n - i64::from([(1, 26), (5, 1), (8, 15), (10, 2), (12, 25)].contains(&(m, d)))
    };
    let mut out: Vec<i64> = vec![];
    if weekly {
        let first = today + (wd - weekday(today)).rem_euclid(7);
        out.extend((0..6).map(|i| shift(first + 7 * i)));
    }
    let (y, m, _) = civil(today);
    for i in 0..5 {
        let (ny, nm) = (y + (m + i) / 12, (m + i) % 12 + 1);
        let last = days(ny, nm, 1) - 1;
        out.push(shift(last - (weekday(last) - wd).rem_euclid(7)));
    }
    out.retain(|d| *d >= today);
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    const TODAY: (i64, i64, i64) = (2026, 12, 26);
    fn today() -> i64 {
        days(TODAY.0, TODAY.1, TODAY.2)
    }
    fn first(f: Field, q: &str) -> Option<Val> {
        Sheet::picture().choices(f, Some(q), today()).into_iter().next().map(|c| c.val)
    }

    #[test]
    fn pairs_match_the_excel_file() {
        // RATIO!DV7 and DV8, then DV20, the last row inside 73000 to 80000.
        let p = Sheet::picture().pairs();
        assert_eq!((p.len(), p[0], p[1], p[13]), (14, (73000, 73500), (73500, 74000), (79500, 80000)));
        // RATIO!DV86, reached when the range is wide enough for all of Excel's 80 rows.
        let p = Sheet { start: 113000, ..Sheet::picture() }.pairs();
        assert_eq!((p.len(), p[78], p[79]), (80, (112000, 112500), (112500, 113000)));
    }
    #[test]
    fn every_box_changes_the_rows() {
        let rows = |start, end, step, diff, put| {
            let p = Sheet { start, end, step, diff, put, ..Sheet::picture() }.pairs();
            (p.len(), p.first().copied(), p.last().copied())
        };
        let is = |n, a, b| (n, Some(a), Some(b));
        assert_eq!(rows(80000, 73000, 500, 500, true), is(14, (73000, 73500), (79500, 80000)));
        assert_eq!(rows(78000, 73000, 500, 500, true), is(10, (73000, 73500), (77500, 78000)));
        assert_eq!(rows(80000, 75000, 500, 500, true), is(10, (75000, 75500), (79500, 80000)));
        assert_eq!(rows(80000, 73000, 250, 500, true), is(27, (73000, 73500), (79500, 80000)));
        assert_eq!(rows(80000, 73000, 500, 1000, true), is(13, (73000, 74000), (79000, 80000)));
        // Calls, and Start and End the other way round.
        assert_eq!(rows(80000, 73000, 500, 500, false), is(14, (80000, 79500), (73500, 73000)));
        assert_eq!(rows(73000, 80000, 500, 500, true), rows(80000, 73000, 500, 500, true));
        // Nothing fits; and never more than the limit.
        assert_eq!(rows(73000, 73000, 500, 500, true), (0, None, None));
        assert_eq!(rows(1, 500_000, 1, 1, true).0, ROWS);
    }
    #[test]
    fn calls_go_down_from_the_higher_strike() {
        let s = Sheet { put: false, ..Sheet::picture() };
        assert_eq!(s.pairs()[..2], [(80000, 79500), (79500, 79000)]);
        let s = Sheet { put: false, start: 1000, end: 500, step: 300, diff: 100, ..Sheet::picture() };
        assert_eq!(s.pairs(), [(1000, 900), (700, 600)]);
    }
    #[test]
    fn names_can_be_typed_or_picked() {
        let name = |s: &str| Some(Val::Name(s.into()));
        assert_eq!(first(Script, "mid"), name("MIDCPNIFTY"));
        assert_eq!(first(Script, "nifty"), name("NIFTY"));
        assert_eq!(first(Script, "sensex"), name("BSX"));
        assert_eq!(first(Script, "bank"), name("BANKNIFTY"));
        assert_eq!(first(Script, "reliance"), name("RELIANCE"));
        assert_eq!(first(Script, "x!"), None);
        assert_eq!(Sheet::picture().choices(Script, None, today()).len(), 6);
        // Clicking away keeps only a complete name.
        let s = Sheet::picture();
        assert_eq!((s.complete(Script, "mid", today()), s.complete(Script, "SENSEX", today())), (None, name("BSX")));
    }
    #[test]
    fn dates_in_many_forms() {
        let want = Some(Val::Day(days(2026, 12, 29)));
        for q in ["29-12-26", "29/12/2026", "291226", "29 dec 26", "29DEC26", "29dec", "29-12"] {
            assert_eq!(first(Expiry, q), want, "{q}");
        }
        assert_eq!(first(Expiry, "31-02-27"), None);
        assert_eq!(first(Expiry, "5 jan"), Some(Val::Day(days(2027, 1, 5))));
    }
    #[test]
    fn ratios_in_many_forms() {
        for t in ["1:4", "4:1", "4", " 1 : 4 ", "1/4", "1-4", "1 4"] {
            assert_eq!(ratio(t), Some([4, 1]), "{t}");
        }
        assert_eq!((ratio("2:3"), ratio("1:225")), (Some([3, 2]), Some([225, 1])));
        for t in ["", ":", "0", "1:0", "a", "1:2:3", "1:10000", "1.5"] {
            assert_eq!(ratio(t), None, "{t}");
        }
        assert_eq!(Sheet::picture().ratio(1), "1:3");
    }
    #[test]
    fn numbers_and_limits() {
        assert_eq!(first(Start, "73,250"), Some(Val::Num(73250)));
        assert_eq!((first(Step, "0"), first(Step, "-5"), first(Qty(0, 0), "10000")), (None, None, None));
        assert_eq!(first(Qty(0, 0), "225"), Some(Val::Num(225)));
        assert_eq!((first(Kind, "c"), first(Kind, "put")), (Some(Val::Put(false)), Some(Val::Put(true))));
    }
    #[test]
    fn expiries_match_the_saved_nifty_list() {
        // The dates Quantdesk saved on 24 Dec 2026, up to the first quarterly one.
        let want = [
            (2026, 12, 29),
            (2027, 1, 5),
            (2027, 1, 12),
            (2027, 1, 19),
            (2027, 1, 25),
            (2027, 2, 2),
            (2027, 2, 23),
            (2027, 3, 30),
        ]
        .map(|(y, m, d)| days(y, m, d));
        assert_eq!(expiries("NIFTY", today())[..8], want);
        assert_eq!(expiries("BSX", today())[0], days(2026, 12, 31));
        for d in (0..20000).chain(today()..today() + 800) {
            let (y, m, dd) = civil(d);
            assert_eq!(days(y, m, dd), d);
            for s in ["NIFTY", "BKX", "RELIANCE"] {
                assert!(expiries(s, d).first().is_some_and(|e| *e >= d));
            }
        }
    }
    #[test]
    fn changing_script_brings_its_own_strikes() {
        let mut s = Sheet::picture();
        s.set(Script, Val::Name("NIFTY".into()), today());
        assert_eq!((s.start, s.end, s.step, s.diff, s.expiry), (25500, 24000, 50, 50, days(2026, 12, 29)));
        assert_eq!(s.qty, [[2, 1], [3, 1]]);
    }
}
