//! The workbook: the user's Excel sheets, the RATIO blocks, everything typed since, undo and saving.
use crate::shape::Look;
use crate::{
    calc::{Addr, COLS, E, Expr, ROWS, Rng, V, Val, cell, moved, name, parse, parts, shift},
    feed::{Contract, Quote},
    fmt::{self, EPOCH, general, read, snap},
    sheet::{Sheet, scripts},
    track::{Map, Reads, Set},
};
use std::{
    borrow::Cow,
    collections::{BTreeMap, HashMap, HashSet},
};

/// Number format, background, ink, bold, side and borders of a cell.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Style {
    pub code: String,
    pub fill: Option<u32>,
    pub ink: Option<u32>,
    pub bold: bool,
    pub side: Option<char>,
    pub edge: u8,
}

#[derive(Default, Clone)]
pub struct Tab {
    pub name: String,
    /// RATIO and SYNTHETIC: made by the app. Clearing a cell there brings its own formula back.
    pub built: bool,
    /// Format given on top of what was typed or the Excel file: (column, 0) a whole column, (0, row) a whole row.
    pub looks: Map<(u32, u32), Look>,
    /// Columns the user made wider or narrower.
    pub wider: HashSet<u32>,
    /// Columns and rows kept still at the top left while scrolling.
    pub frozen: (u32, u32),
    /// Rows of the Excel file: column, style, content.
    pub(crate) file: Vec<Vec<(u16, u8, Cow<'static, str>)>>,
    /// Cells made by the app: blocks and sample prices.
    pub(crate) cells: Map<(u32, u32), (String, u8)>,
    /// What the user typed.
    pub edits: Map<(u32, u32), String>,
    /// Column widths that differ from the usual; 0 is hidden.
    pub widths: HashMap<u32, f32>,
    pub sieve: Option<crate::sieve::Sieve>,
    pub added: bool,
    /// One option in each row, as Sheet3 has them.
    pub chain: bool,
    /// Cell at the top left when the Excel file was last saved.
    pub start: Option<(u32, u32)>,
    pub(crate) used: (u32, u32),
}

#[derive(PartialEq, Eq, Hash)]
enum Key {
    Num(u64),
    Str(String),
    Bool(bool),
}
fn key(v: &V) -> Option<Key> {
    Some(match v {
        V::Num(n) => Key::Num((snap(*n) + 0.).to_bits()),
        V::Str(s) => Key::Str(s.to_lowercase()),
        V::Bool(b) => Key::Bool(*b),
        _ => return None,
    })
}

pub enum Step {
    /// Cells with what the user had typed there before.
    Cells(Vec<(Addr, Option<String>)>),
    Block(usize, Sheet),
    /// Formats of a sheet before a change, by place.
    Looks(u16, Vec<((u32, u32), Option<crate::shape::Look>)>),
    /// Everything about the sheets, before a sheet was added, renamed, deleted, moved, or had lines cut in or out.
    Shape(Box<Snapshot>),
    Names(BTreeMap<String, (String, String)>),
    /// The filter of a sheet.
    Sieve(u16, Option<crate::sieve::Sieve>),
    /// Several steps that belong together, undone as one.
    Many(Vec<Step>),
}
/// Enough to put the whole shape of the workbook back.
#[derive(Clone)]
pub struct Snapshot {
    tabs: Vec<Tab>,
    names: BTreeMap<String, (String, String)>,
    ops: Vec<crate::shape::Op>,
    ratio: u16,
    synth: u16,
    market: u16,
}

/// What the data feed brings: each contract keeps its row of MarketWatch while it is needed.
#[derive(Default)]
pub struct Live {
    pub rows: HashMap<Contract, u32>,
    /// From the name in the feed to the row of a contract or of an index.
    at: HashMap<String, (u32, bool)>,
    pub quotes: HashMap<String, Quote>,
}

pub struct Book {
    pub tabs: Vec<Tab>,
    pub styles: Vec<Style>,
    /// Name in capitals to how it was typed, and what it stands for.
    pub(crate) names: BTreeMap<String, (String, String)>,
    /// Every sheet added, renamed, deleted, moved or cut and pasted lines in or out of, in order.
    pub(crate) ops: Vec<crate::shape::Op>,
    pub blocks: [Sheet; 3],
    /// Script and expiry the app itself went on to.
    pub(crate) guess: [Option<(String, i64)>; 3],
    pub sample: bool,
    /// Prices of the data feed; with one, no sample price is shown.
    pub live: Option<Live>,
    /// Today, in days from 1970; 0 when it was not told.
    pub day: i64,
    /// Outside market hours nobody bids or asks: the last traded price stands in for both.
    pub closed: bool,
    /// After a sort: each row that moved, and the one it came from.
    pub order: Vec<(u32, u32)>,
    pub(crate) weeks: crate::chain::Weeks,
    pub ratio: u16,
    pub synth: u16,
    pub market: u16,
    cache: Map<Addr, V>,
    busy: Set<Addr>,
    pub(crate) reads: Reads,
    /// Values given by formulas that fill several cells, and the cells each of those formulas fills.
    spill: Map<Addr, V>,
    pub owners: Map<Addr, Rng>,
    unsettled: bool,
    /// Names given by LET and LAMBDA while a formula runs, and how deep names lead into each other.
    pub scope: Vec<(String, Val)>,
    pub nested: usize,
    /// Working on something typed here: ranges give all their values. Formulas of the old Excel file take one.
    pub modern: bool,
    index: Map<Rng, Map<Key, u32>>,
    deep: usize,
    /// Set when a formula was found to lead back to itself.
    pub looped: bool,
    /// Goes up with every change.
    pub version: u64,
    undo: Vec<Step>,
    redo: Vec<Step>,
}

/// First column of the BSX block in the Excel file (DE), of its visible part (DV), and columns from one block to
/// the next.
pub const LEFT: u32 = 109;
pub const SEEN: u32 = 126;
pub const WIDE: u32 = 64;
/// Rows of the SYNTHETIC sheet for each container.
pub const TALL: u32 = 12;
/// First free row under the contracts of the Excel file; its lookups reach row 4938.
const FREE: u32 = 4738;
/// Rows for the contracts of the data feed. The Excel file has only empty formulas from here on, and its lookups end
/// at the last one.
const FEED: std::ops::RangeInclusive<u32> = 3820..=4938;

/// Columns of a row in the block, as in RATIO!DE8:FP8.
const ROW: &[(&str, &str)] = &[
    ("DE", "=DE$4"),
    ("DF", "=DF$4"),
    ("DG", "=DG$4"),
    ("DH", "=DH7+DJ$4"),
    ("DI", "=DE$4"),
    ("DJ", "=DF$4"),
    ("DK", "=DG$4"),
    ("DL", "=DH8+DK$4"),
    ("DO", "=VLOOKUP($DE8&$DH8&$DF8&$DG8,MarketWatch!$AP$16:$AT$4938,2,FALSE)"),
    ("DP", "=VLOOKUP($DE8&$DH8&$DF8&$DG8,MarketWatch!$AP$16:$AT$4938,3,FALSE)"),
    ("DQ", "=VLOOKUP($DI8&$DL8&$DJ8&$DK8,MarketWatch!$AP$16:$AT$4938,2,FALSE)"),
    ("DR", "=VLOOKUP($DI8&$DL8&$DJ8&$DK8,MarketWatch!$AP$16:$AT$4938,3,FALSE)"),
    ("DV", "=DH8&\"-\"&DL8"),
    ("DW", "=($DQ8*DX$6-$DP8*DW$6)"),
    ("DX", "=$DR8*DX$6-$DO8*DW$6"),
    ("DY", "=(($DO8+$DP8)*DW$6+($DQ8+$DR8)*DX$6)*0.0010225"),
    ("DZ", "=($DQ8*EA$6-$DP8*DZ$6)"),
    ("EA", "=$DR8*EA$6-$DO8*DZ$6"),
    ("EB", "=(($DO8+$DP8)*DZ$6+($DQ8+$DR8)*EA$6)*0.0010225"),
    ("EO", "=IF((DW8+DX8)/2=0,-1000,(DW8+DX8)/2)"),
    ("EP", "=IF(EO8<EO7,1,0)"),
    ("EQ", "=IF(EO8<EO9,1,0)"),
    ("ER", "=IF((DZ8+EA8)/2=0,-1000,(DZ8+EA8)/2)"),
    ("ES", "=IF(ER8<ER7,1,0)"),
    ("ET", "=IF(ER8<ER9,1,0)"),
    ("FD", "=IF((DX8-DW8)>200,0,IF((DX8-DW8)=0,0,(EO8-EO7)))"),
    ("FG", "=IF((EA8-DZ8)>200,0,IF((EA8-DZ8)=0,0,(ER8-ER7)))"),
];
/// Rows 3 to 6 of the block. LAST is the last row with a pair.
const TOP: &[(&str, &str)] = &[
    ("DE4", "=DV4"),
    ("DF4", "=DX4"),
    ("DG4", "=DW4"),
    ("DH4", "=IF(LEFT(DX4,1)=\"C\",MAX(DY4:DZ4),MIN(DY4:DZ4))"),
    ("DI4", "=IF(LEFT(DX4,1)=\"C\",MIN(DY4:DZ4),MAX(DY4:DZ4))"),
    ("DJ4", "=IF(LEFT(DX4,1)=\"C\",EA4*-1,EA4)"),
    ("DK4", "=IF(LEFT(DX4,1)=\"C\",EB4*-1,EB4)"),
    ("DW5", "=EO6"),
    ("DX5", "=FD6"),
    ("DY5", "'EXP"),
    ("DZ5", "=ER6"),
    ("EA5", "=FG6"),
    ("EB5", "'EXP"),
    ("DV6", "=DW4"),
    ("DY6", "=DW6/DX6"),
    ("EB6", "=DZ6/EA6"),
    ("EO6", "=AGGREGATE(14,6,EO7:EO$LAST,1)-0.02"),
    ("ER6", "=AGGREGATE(14,6,ER7:ER$LAST,1)-0.02"),
    ("FD6", "=AGGREGATE(14,6,FD8:FD$LAST,1)-0.02"),
    ("FG6", "=AGGREGATE(14,6,FG8:FG$LAST,1)-0.02"),
];
/// Helper columns of a ratio: its average, whether that dips under the row before and the row after, and its rise.
/// Those from the third on stand in columns the Excel file leaves empty.
pub fn helpers(g: usize) -> [&'static str; 4] {
    [
        ["EO", "EP", "EQ", "FD"],
        ["ER", "ES", "ET", "FG"],
        ["EU", "EV", "EW", "EX"],
        ["EY", "EZ", "FA", "FB"],
        ["FC", "FE", "FF", "FH"],
        ["FI", "FJ", "FK", "FL"],
    ][g]
}
/// The formulas of a further ratio, the same as those of the first two: for a row (that of row 8), and above the rows.
type Lines = Vec<(String, String)>;
fn further(g: usize) -> (Lines, Lines) {
    let [a, b, c] = [1, 2, 3].map(|k| crate::calc::letters(SEEN + 3 * g as u32 + k));
    let [avg, under, over, rise] = helpers(g);
    let own = |t: &str| {
        t.replace("{a}", &a)
            .replace("{b}", &b)
            .replace("{c}", &c)
            .replace("{avg}", avg)
            .replace("{under}", under)
            .replace("{over}", over)
            .replace("{rise}", rise)
    };
    let all = |l: &[(&str, &str)]| l.iter().map(|(c, f)| (own(c), own(f))).collect();
    let rows = [
        ("{a}", "=($DQ8*{b}$6-$DP8*{a}$6)"),
        ("{b}", "=$DR8*{b}$6-$DO8*{a}$6"),
        ("{c}", "=(($DO8+$DP8)*{a}$6+($DQ8+$DR8)*{b}$6)*0.0010225"),
        ("{avg}", "=IF(({a}8+{b}8)/2=0,-1000,({a}8+{b}8)/2)"),
        ("{under}", "=IF({avg}8<{avg}7,1,0)"),
        ("{over}", "=IF({avg}8<{avg}9,1,0)"),
        ("{rise}", "=IF(({b}8-{a}8)>200,0,IF(({b}8-{a}8)=0,0,({avg}8-{avg}7)))"),
    ];
    let top = [
        ("{a}5", "={avg}6"),
        ("{b}5", "={rise}6"),
        ("{c}5", "'EXP"),
        ("{c}6", "={a}6/{b}6"),
        ("{avg}6", "=AGGREGATE(14,6,{avg}7:{avg}$LAST,1)-0.02"),
        ("{rise}6", "=AGGREGATE(14,6,{rise}8:{rise}$LAST,1)-0.02"),
    ];
    (all(&rows), all(&top))
}
/// Bid and ask of a price: with the market closed the last traded price for both. Those of an earlier day are no prices to
/// trade at: until the first one of today there is none.
fn both(closed: bool, day: i64, q: &Quote) -> (Option<f64>, Option<f64>) {
    let old = q.at > 0 && (q.at / 1000 + 19800).div_euclid(86400) < day;
    match (closed, old) {
        (true, _) => (q.last, q.last),
        (false, true) => (None, None),
        _ => (q.bid, q.ask),
    }
}
const HEADS: [&str; 7] = ["SYMBOL", "EXPIRY", "OP TYPE", "START", "END", "STEP", "DIFF"];

impl Book {
    pub fn new(blocks: [Sheet; 3], sample: bool) -> Self {
        let mut b = Self {
            tabs: vec![],
            styles: vec![],
            names: BTreeMap::new(),
            ops: vec![],
            blocks,
            guess: Default::default(),
            sample,
            live: None,
            closed: false,
            day: 0,
            order: vec![],
            weeks: Default::default(),
            ratio: 0,
            synth: 0,
            market: 0,
            cache: Map::default(),
            busy: Set::default(),
            reads: Reads::default(),
            spill: Map::default(),
            owners: Map::default(),
            unsettled: true,
            scope: vec![],
            nested: 0,
            modern: false,
            index: Map::default(),
            deep: 0,
            looped: false,
            version: 0,
            undo: vec![],
            redo: vec![],
        };
        b.read_file(include_str!("../assets/book.txt"));
        let at = b.tab("MarketWatch").map_or(0, |i| i as usize + 1);
        for (i, n) in ["RATIO", "SYNTHETIC"].into_iter().enumerate() {
            b.tabs.insert(at + i, Tab { name: n.into(), built: true, ..Default::default() });
        }
        (b.market, b.ratio, b.synth) = (at.saturating_sub(1) as u16, at as u16, at as u16 + 1);
        for (code, bold, side) in [("0.00", false, None), ("dd-mm-yy", true, Some('c')), ("General", true, None)] {
            b.styles.push(Style { code: code.into(), bold, side, ..Default::default() });
        }
        b.tabs[at + 1].widths.extend([(1, 108.), (2, 92.), (4, 84.), (5, 84.), (6, 84.), (7, 84.), (8, 84.), (9, 84.)]);
        for i in 0..3 {
            b.block(i);
        }
        b.chain_formulas();
        b.prices();
        b
    }
    fn read_file(&mut self, text: &'static str) {
        for line in text.lines() {
            let mut p = line.splitn(3, '\t');
            let (a, x, t) = (p.next().unwrap_or(""), p.next().unwrap_or(""), p.next().unwrap_or(""));
            match a {
                "F" => {
                    let f: Vec<&str> = t.split('\t').collect();
                    let colour = |i: usize| f.get(i).and_then(|c| u32::from_str_radix(c, 16).ok());
                    self.styles.push(Style {
                        code: x.into(),
                        fill: colour(0),
                        ink: colour(1),
                        bold: f.get(2) == Some(&"1"),
                        side: f.get(3).and_then(|s| s.chars().next()),
                        edge: 0,
                    });
                }
                "N" => {
                    self.names.insert(x.to_uppercase(), (x.into(), t.into()));
                }
                "S" => self.tabs.push(Tab { name: x.into(), start: cell(t), ..Default::default() }),
                "W" => {
                    let Some(tab) = self.tabs.last_mut() else { continue };
                    for w in x.split(',').filter_map(|w| w.split_once(':')) {
                        if let (Some(c), Ok(w)) = (crate::calc::column(w.0), w.1.parse()) {
                            tab.widths.insert(c, w);
                        }
                    }
                }
                _ => {
                    let (Some(tab), Some((c, r))) = (self.tabs.last_mut(), cell(a)) else { continue };
                    let style = x.parse().unwrap_or(0);
                    if tab.file.len() <= r as usize {
                        tab.file.resize(r as usize + 1, vec![]);
                    }
                    if t.starts_with('\'') && t.contains('\\') {
                        let t = t.replace("\\n", "\n").replace("\\\\", "\\");
                        tab.cells.insert((c, r), (t, style));
                    } else {
                        tab.file[r as usize].push((c as u16, style, Cow::Borrowed(t)));
                    }
                    if !t.is_empty() {
                        tab.used = (tab.used.0.max(c), tab.used.1.max(r));
                    }
                }
            }
        }
    }
    fn style_id(&self, code: &str) -> u8 {
        self.styles.iter().rposition(|s| s.code == code).unwrap_or(0) as u8
    }

    /// Writes the formulas of a container into RATIO and SYNTHETIC.
    pub(crate) fn block(&mut self, i: usize) {
        let s = self.blocks[i].clone();
        let by = i as u32 * WIDE;
        let (two, day, bold) = (self.style_id("0.00"), self.style_id("dd-mm-yy"), self.styles.len() as u8 - 1);
        let plain =
            self.styles.iter().position(|s| s.code == "General" && s.fill.is_none() && !s.bold).unwrap_or(0) as u8;
        let last = 6 + s.pairs().len().max(1) as u32;
        let tab = &mut self.tabs[self.ratio as usize];
        let mut old: Vec<_> = tab.cells.extract_if(|k, _| (LEFT + by..LEFT + by + WIDE).contains(&k.0)).collect();
        let first = old.len();
        let mut put = |c: u32, r: u32, t: String, f: u8| {
            tab.cells.insert((c, r), (t, f));
        };
        for (k, h) in HEADS.iter().enumerate() {
            put(SEEN + by + k as u32, 3, format!("'{h}"), bold);
        }
        let input = [
            format!("'{}", s.script),
            (s.expiry + EPOCH).to_string(),
            if s.put { "'PE" } else { "'CE" }.into(),
            s.start.to_string(),
            s.end.to_string(),
            s.step.to_string(),
            s.diff.to_string(),
        ];
        for (k, t) in input.into_iter().enumerate() {
            put(SEEN + by + k as u32, 4, t, if k == 1 { day } else { plain });
        }
        put(SEEN + by, 5, format!("=SYNTHETIC!B{}", i as u32 * TALL + 6), two);
        for (g, q) in s.qty.iter().enumerate() {
            let c = SEEN + by + 3 * g as u32;
            put(c + 1, 6, q[0].to_string(), plain);
            put(c + 2, 6, q[1].to_string(), plain);
            if g < 2 {
                continue;
            }
            put(c + 1, 3, format!("'{}", s.ratio(g)), bold);
            let (rows, top) = further(g);
            for (at, f) in top {
                let Some((c, r)) = cell(&at) else { continue };
                put(c + by, r, shift(&f.replace("LAST", &last.to_string()), by as i64, 0, true), two);
            }
            let [_, under, over, rise] = helpers(g);
            for n in 0..s.pairs().len() as u32 {
                for (c, f) in &rows {
                    if n == 0 && (c == under || c == rise) {
                        continue;
                    }
                    let style = if c == under || c == over { plain } else { two };
                    let f = shift(f, by as i64, n as i64 - 1, true);
                    put(crate::calc::column(c).unwrap_or(1) + by, 7 + n, f, style);
                }
            }
        }
        for (at, f) in TOP {
            let Some((c, r)) = cell(at) else { continue };
            let f = shift(&f.replace("LAST", &last.to_string()), by as i64, 0, true);
            let style = match *at {
                "DV6" | "DG4" => day,
                _ if r >= 5 => two,
                _ => plain,
            };
            put(c + by, r, f, style);
        }
        for n in 0..s.pairs().len() as u32 {
            for (c, f) in ROW {
                let f = match (*c, n) {
                    ("DH", 0) => "=DH$4",
                    ("EP" | "ES" | "FD" | "FG", 0) => continue,
                    _ => f,
                };
                let f = shift(f, by as i64, if f == "=DH$4" { 0 } else { n as i64 - 1 }, true);
                let style = match *c {
                    "DG" | "DK" => day,
                    "DE" | "DF" | "DH" | "DI" | "DJ" | "DL" | "DV" | "EP" | "EQ" | "ES" | "ET" => plain,
                    _ => two,
                };
                put(crate::calc::column(c).unwrap_or(1) + by, 7 + n, f, style);
            }
        }

        // SYNTHETIC: strike + call - put, at ATM and two strikes either side.
        let top = i as u32 * TALL;
        let tab = &mut self.tabs[self.synth as usize];
        old.extend(tab.cells.extract_if(|k, _| (top + 1..=top + TALL).contains(&k.1)));
        let mut put = |c: u32, r: u32, t: String, f: u8| {
            tab.cells.insert((c, top + r), (t, f));
        };
        let from = |k: u32| name(SEEN + by + k, 4);
        let r = |n: u32| top + n;
        let left = [
            ("Script", format!("=RATIO!{}", from(0)), plain),
            ("Expiry", format!("=RATIO!{}", from(1)), day),
            ("Spot", format!("=VLOOKUP(B{},MarketWatch!$AV$3:$AW$8,2,FALSE)", r(1)), two),
            (
                "Strike gap",
                format!("=IF(OR(B{0}=\"NIFTY\",B{0}=\"FINNIFTY\"),50,IF(B{0}=\"MIDCPNIFTY\",25,100))", r(1)),
                plain,
            ),
            ("ATM", format!("=MROUND(B{},B{})", r(3), r(4)), plain),
            ("Synthetic rate", format!("=(G{}+G{})/2-(G{}+G{})/2+G{}", r(3), r(4), r(5), r(6), r(2)), two),
            ("Best buy", format!("=AGGREGATE(15,6,E{0}:I{0},1)", r(7)), two),
            ("Best sell", format!("=AGGREGATE(14,6,E{0}:I{0},1)", r(8)), two),
            ("Lowest straddle", format!("=AGGREGATE(15,6,E{0}:I{0},1)", r(9)), two),
        ];
        for (k, (a, f, style)) in left.into_iter().enumerate() {
            put(1, k as u32 + 1, format!("'{a}"), bold);
            put(2, k as u32 + 1, f, style);
        }
        for (k, a) in
            ["", "Strike", "CE bid", "CE ask", "PE bid", "PE ask", "Buy", "Sell", "Straddle"].iter().enumerate().skip(1)
        {
            put(4, k as u32 + 1, format!("'{a}"), bold);
        }
        for k in 0..5u32 {
            let c = 5 + k;
            let l = crate::calc::letters(c);
            let step = k as i32 - 2;
            put(c, 1, format!("'ATM{}", if step == 0 { String::new() } else { format!(" {step:+}") }), bold);
            put(
                c,
                2,
                format!("=$B${}{}", r(5), if step == 0 { String::new() } else { format!("{step:+}*$B${}", r(4)) }),
                plain,
            );
            for (row, kind, col) in [(3, "CE", 2), (4, "CE", 3), (5, "PE", 2), (6, "PE", 3)] {
                let f = format!(
                    "=VLOOKUP($B${}&{l}${}&\"{kind}\"&$B${},MarketWatch!$AP$16:$AT$4938,{col},FALSE)",
                    r(1),
                    r(2),
                    r(2)
                );
                put(c, row, f, two);
            }
            put(c, 7, format!("={l}{}+{l}{}-{l}{}", r(2), r(4), r(5)), two);
            put(c, 8, format!("={l}{}+{l}{}-{l}{}", r(2), r(3), r(6)), two);
            // One call and one put of the same strike, each halfway between bid and ask.
            put(c, 9, format!("=({l}{}+{l}{})/2+({l}{}+{l}{})/2", r(3), r(4), r(5), r(6)), two);
        }
        self.tabs[self.synth as usize].used = (9, 3 * TALL);
        self.tabs[self.ratio as usize].used = (LEFT + 3 * WIDE, 6 + crate::sheet::ROWS as u32);
        // Only what differs from before is worked out again.
        let mut was: Map<Addr, String> = Map::default();
        for (n, ((c, r), (t, _))) in old.into_iter().enumerate() {
            was.insert(Addr { s: if n < first { self.ratio } else { self.synth }, c, r }, t);
        }
        let mut dirty = vec![];
        for (s, columns, rows) in
            [(self.ratio, LEFT + by..LEFT + by + WIDE, 0..ROWS), (self.synth, 0..COLS, top + 1..top + TALL + 1)]
        {
            for ((c, r), (t, _)) in &self.tabs[s as usize].cells {
                let a = Addr { s, c: *c, r: *r };
                if columns.contains(c) && rows.contains(r) && was.remove(&a).as_ref() != Some(t) {
                    dirty.push(a);
                }
            }
        }
        dirty.extend(was.into_keys());
        self.touched(&dirty, &[]);
    }

    /// The cell of India VIX, under the index prices.
    pub fn vix(&self) -> Addr {
        Addr { s: self.market, c: crate::calc::column("AW").unwrap_or(1), r: 3 + scripts().count() as u32 }
    }
    /// Index prices beside the contracts, and the sample contracts under them.
    fn prices(&mut self) {
        let Some(tab) = self.tabs.get(self.market as usize) else { return };
        // Formats of the first contract line.
        let like: HashMap<u32, u8> = tab.file.get(16).into_iter().flatten().map(|c| (c.0 as u32, c.1)).collect();
        let (two, bold) = (self.style_id("0.00"), self.styles.len() as u8 - 1);
        let mut out: Vec<((u32, u32), (String, u8))> = vec![];
        let mut text = include_str!("../assets/sample.csv").lines();
        let head: Vec<&str> = text.next().unwrap_or("").split(',').collect();
        let [script, day, spot] = head[..] else { return };
        let at = |c: &str| crate::calc::column(c).unwrap_or(1);
        out.push(((at("AV"), 2), ("'INDEX".into(), bold)));
        out.push(((at("AW"), 2), ("'SPOT".into(), bold)));
        for (i, s) in scripts().enumerate() {
            let r = 3 + i as u32;
            out.push(((at("AV"), r), (format!("'{s}"), bold)));
            let v = if self.sample && self.live.is_none() && s == script { spot } else { "#N/A" };
            out.push(((at("AW"), r), (v.into(), two)));
        }
        let vix = self.vix();
        out.push(((vix.c - 1, vix.r), ("'INDIA VIX".into(), bold)));
        out.push(((vix.c, vix.r), ("#N/A".into(), two)));
        if self.sample && self.live.is_none() {
            let day: i64 = day.parse().unwrap_or(0);
            let day = crate::sheet::days(day / 10000, day / 100 % 100, day % 100) + EPOCH;
            let mut r = FREE;
            for l in text {
                let p: Vec<&str> = l.split(',').collect();
                let [k, cb, ca, pb, pa] = p[..] else { continue };
                for (kind, bid, ask) in [("CE", cb, ca), ("PE", pb, pa)] {
                    let real = |v: &str| if v.is_empty() { "#N/A".to_string() } else { v.into() };
                    let line = [
                        ("B", "'NSE".into()),
                        ("C", "'OPTIDX".into()),
                        ("D", format!("'{script}")),
                        ("E", day.to_string()),
                        ("F", k.into()),
                        ("G", format!("'{kind}")),
                        ("R", real(bid)),
                        ("T", real(ask)),
                        ("AO", format!("=D{r}&F{r}&G{r}")),
                        ("AP", format!("=AO{r}&E{r}")),
                        ("AQ", format!("=R{r}")),
                        ("AR", format!("=T{r}")),
                    ];
                    for (c, t) in line {
                        let c = at(c);
                        out.push(((c, r), (t, like.get(&c).copied().unwrap_or(0))));
                    }
                    r += 1;
                }
            }
        }
        let tab = &mut self.tabs[self.market as usize];
        tab.cells.retain(|k, _| k.1 < *FEED.start() && k.0 < at("AV"));
        for (k, v) in out {
            tab.used = (tab.used.0.max(k.0), tab.used.1.max(k.1));
            tab.cells.insert(k, v);
        }
        self.changed();
    }
    pub fn set_sample(&mut self, on: bool) {
        self.sample = on;
        self.prices();
        // The rows of the feed went with the old layout.
        if let Some(l) = self.live.take() {
            self.live = Some(Live { quotes: l.quotes, ..Live::default() });
            self.wanted(l.rows.into_keys().collect());
        }
    }
    /// Begins or ends the time with a data feed.
    pub fn set_live(&mut self, on: bool) {
        self.live = on.then(Live::default);
        self.prices();
    }
    /// The market opened or closed: the prices that are here are shown the other way.
    pub fn set_closed(&mut self, on: bool) {
        if self.closed != on {
            self.closed = on;
            let all = self.live.iter().flat_map(|l| &l.quotes).map(|(k, q)| (k.clone(), Some(*q))).collect();
            self.quotes(all);
        }
    }
    /// Gives each contract the sheet needs a row in MarketWatch, and frees those of the others.
    pub fn wanted(&mut self, list: Vec<Contract>) {
        let (two, day, m) = (self.style_id("0.00"), self.style_id("dd-mm-yy"), self.market);
        let vix = self.vix().r;
        let Some(l) = &mut self.live else { return };
        let Some(tab) = self.tabs.get_mut(m as usize) else { return };
        let col = |c: &str| crate::calc::column(c).unwrap_or(1);
        let mut dirty = vec![];
        let want: HashSet<&Contract> = list.iter().collect();
        let gone: HashSet<u32> = l.rows.extract_if(|c, _| !want.contains(c)).map(|x| x.1).collect();
        if !gone.is_empty() {
            dirty.extend(tab.cells.extract_if(|k, _| gone.contains(&k.1)).map(|x| Addr { s: m, c: x.0.0, r: x.0.1 }));
        }
        l.at = scripts().enumerate().map(|(i, s)| (crate::feed::spot(s), (3 + i as u32, true))).collect();
        l.at.insert(crate::feed::VIX.into(), (vix, true));
        let used: HashSet<u32> = l.rows.values().copied().collect();
        let mut free = FEED.filter(|r| !used.contains(r));
        for c in &list {
            if l.rows.contains_key(c) {
                continue;
            }
            let Some(r) = free.next() else { break };
            l.rows.insert(c.clone(), r);
            let bse = matches!(c.script.as_str(), "BSX" | "BKX");
            let line = [
                ("B", if bse { "'BSE" } else { "'NSE" }.into()),
                ("C", "'OPTIDX".into()),
                ("D", format!("'{}", c.script)),
                ("E", (c.day + EPOCH).to_string()),
                ("F", c.strike.to_string()),
                ("G", if c.put { "'PE" } else { "'CE" }.into()),
                ("P", "#N/A".into()),
                ("Q", "#N/A".into()),
                ("R", "#N/A".into()),
                ("T", "#N/A".into()),
                ("Z", "#N/A".into()),
                ("AE", "#N/A".into()),
                ("AO", format!("=D{r}&F{r}&G{r}")),
                ("AP", format!("=AO{r}&E{r}")),
                ("AQ", format!("=R{r}")),
                ("AR", format!("=T{r}")),
                ("AS", format!("=Z{r}")),
            ];
            for (k, t) in line {
                tab.cells.insert((col(k), r), (t, if k == "E" { day } else { two }));
                dirty.push(Addr { s: m, c: col(k), r });
            }
            tab.used.1 = tab.used.1.max(r);
        }
        l.at.extend(l.rows.iter().map(|(c, r)| (c.topic(), (*r, false))));
        l.quotes.retain(|k, _| l.at.contains_key(k));
        let all: Vec<(String, Option<Quote>)> = l.quotes.iter().map(|(k, q)| (k.clone(), Some(*q))).collect();
        if !dirty.is_empty() {
            self.touched(&dirty, &[]);
        }
        self.quotes(all);
    }
    /// Bid and ask as the cells show them.
    pub fn sides(&self, q: &Quote) -> (Option<f64>, Option<f64>) {
        both(self.closed, self.day, q)
    }
    /// New prices, or none any more. Only what hangs on a changed one is worked out again.
    pub fn quotes(&mut self, list: Vec<(String, Option<Quote>)>) {
        let m = self.market;
        let (Some(l), Some(tab)) = (&mut self.live, self.tabs.get_mut(m as usize)) else { return };
        let col = |c: &str| crate::calc::column(c).unwrap_or(1);
        let (bid, ask, last, spot) = (col("R"), col("T"), col("Z"), col("AW"));
        let (mean, volume, interest) = (col("P"), col("Q"), col("AE"));
        let mut dirty = vec![];
        for (k, q) in list {
            let Some((r, index)) = l.at.get(&k).copied() else { continue };
            match q {
                Some(q) => l.quotes.insert(k, q),
                None => l.quotes.remove(&k),
            };
            let q = q.unwrap_or_default();
            let (b, a) = both(self.closed, self.day, &q);
            let cells =
                [(bid, b), (ask, a), (last, q.last), (mean, q.mean), (volume, q.volume), (interest, q.interest)];
            let cells = if index { &[(spot, q.last)][..] } else { &cells[..] };
            for (c, v) in cells {
                let v = v.map_or("#N/A".into(), |v| v.to_string());
                if let Some(cell) = tab.cells.get_mut(&(*c, r))
                    && cell.0 != v
                {
                    cell.0 = v;
                    dirty.push(Addr { s: m, c: *c, r });
                }
            }
        }
        if !dirty.is_empty() {
            self.touched(&dirty, &[]);
        }
    }

    pub fn tab(&self, name: &str) -> Option<u16> {
        let same =
            |t: &str| t.eq_ignore_ascii_case(name) || !name.is_ascii() && t.to_lowercase() == name.to_lowercase();
        self.tabs.iter().position(|t| same(&t.name)).map(|i| i as u16)
    }
    pub fn named(&self, n: &str) -> Option<String> {
        self.names.get(n).map(|x| x.1.clone())
    }
    /// Every defined name as the user typed it, with what it stands for.
    pub fn names(&self) -> impl Iterator<Item = (&str, &str)> {
        self.names.values().map(|(a, b)| (a.as_str(), b.as_str()))
    }
    /// Last column and row with content.
    pub fn extent(&self, s: u16) -> (u32, u32) {
        let Some(t) = self.tabs.get(s as usize) else { return (1, 1) };
        t.edits
            .iter()
            .filter(|e| !e.1.is_empty())
            .map(|e| *e.0)
            .chain(self.owners.values().filter(|r| r.s == s).map(|r| (r.c1, r.r1)))
            .fold((t.used.0.max(1), t.used.1.max(1)), |m, k| (m.0.max(k.0), m.1.max(k.1)))
    }
    pub fn width(&self, s: u16, c: u32) -> f32 {
        self.tabs.get(s as usize).and_then(|t| t.widths.get(&c)).copied().unwrap_or(72.)
    }

    pub(crate) fn own(&self, a: Addr) -> Option<(Cow<'_, str>, u8)> {
        let t = self.tabs.get(a.s as usize)?;
        if let Some((s, f)) = t.cells.get(&(a.c, a.r)) {
            return Some((s.as_str().into(), *f));
        }
        let row = t.file.get(a.r as usize)?;
        let i = row.binary_search_by_key(&a.c, |c| c.0 as u32).ok()?;
        Some((row[i].2.clone(), row[i].1))
    }
    /// The content of a cell: a formula, a number, or text.
    pub fn text(&self, a: Addr) -> Cow<'_, str> {
        match self.tabs.get(a.s as usize).and_then(|t| t.edits.get(&(a.c, a.r))) {
            Some(e) => e.as_str().into(),
            None => self.own(a).map_or("".into(), |x| x.0),
        }
    }
    pub fn style(&self, a: Addr) -> Option<Style> {
        let base = self.own(a).and_then(|x| self.styles.get(x.1 as usize)).cloned();
        let looks = &self.tabs.get(a.s as usize)?.looks;
        if looks.is_empty() {
            return base;
        }
        // The whole column first, then the row, then the cell itself.
        [(a.c, 0), (0, a.r), (a.c, a.r)].iter().filter_map(|k| looks.get(k)).fold(base, |b, l| {
            let plain = Style { code: "General".into(), ..Default::default() };
            Some(l.onto(&b.unwrap_or(plain)))
        })
    }
    /// Number format. A cell without one takes it from what was typed, as Excel does.
    pub fn code(&self, a: Addr) -> String {
        let mut a = a;
        if let Some(l) = self.tabs.get(a.s as usize).map(|t| &t.looks).filter(|l| !l.is_empty()) {
            // A format the user chose counts as it is, General too.
            let own = [(a.c, a.r), (0, a.r), (a.c, 0)].iter().find_map(|k| l.get(k)?.code.clone());
            if let Some(c) = own {
                return c;
            }
        }
        for _ in 0..20 {
            if let Some(s) = self.style(a)
                && s.code != "General"
            {
                return s.code;
            }
            let t = self.text(a).into_owned();
            let Some(f) = t.strip_prefix('=') else {
                return read(&t).1.unwrap_or("General").into();
            };
            let Ok(p) = parts(f) else { break };
            match p.first() {
                Some((crate::calc::Tok::Name(n, true), _)) if p.len() < 40 => {
                    return match n.as_str() {
                        "TODAY" | "DATE" | "EDATE" | "EOMONTH" | "WORKDAY" => "dd-mm-yy",
                        "NOW" => "dd-mm-yy hh:mm",
                        "TIME" => "hh:mm",
                        _ => "General",
                    }
                    .into();
                }
                // A plain link, or a link plus or minus something, looks like the cell it points at.
                Some((crate::calc::Tok::Ref(s, c), _))
                    if p.get(1).is_none_or(|t| matches!(t.0, crate::calc::Tok::Op("+" | "-"))) && p.len() <= 3 =>
                {
                    let (Some(c), Some(r)) = (c.c, c.r) else { break };
                    // The difference of two cells is a plain number.
                    if matches!(p.get(2), Some((crate::calc::Tok::Ref(..), _))) {
                        break;
                    }
                    let s = s.as_ref().map_or(Some(a.s), |n| self.tab(n));
                    a = Addr { s: s.unwrap_or(a.s), c: c.0, r: r.0 };
                }
                _ => break,
            }
        }
        "General".into()
    }
    /// What the formula bar shows.
    pub fn bar(&self, a: Addr) -> String {
        let t = self.text(a);
        if let Some(s) = t.strip_prefix('\'')
            && matches!(read(s).0, V::Str(_))
        {
            return s.into();
        }
        if !t.starts_with('=')
            && let (V::Num(n), code) = (read(&t).0, self.code(a))
            && fmt::is_date(&code)
            && t.parse::<f64>().is_ok()
        {
            let f = if n < 1. {
                "hh:mm:ss"
            } else if n.fract() == 0. {
                "dd-mm-yyyy"
            } else {
                "dd-mm-yyyy hh:mm:ss"
            };
            return fmt::show(f, &V::Num(n)).unwrap_or_default();
        }
        t.into_owned()
    }

    pub fn value(&mut self, a: Addr) -> V {
        self.reads.cell(a);
        if let Some(v) = self.cache.get(&a) {
            return v.clone();
        }
        let t = self.text(a);
        if t.is_empty() {
            return self.spill.get(&a).cloned().unwrap_or(V::Blank);
        }
        if let Some(v) = self.spill.get(&a) {
            return v.clone();
        }
        if !(t.len() > 1 && t.starts_with('=')) {
            let v = read(&t).0;
            self.cache.insert(a, v.clone());
            return v;
        }
        let t = t.into_owned();
        // Excel shows 0 for a formula that leads back to itself. The user's Sheet1 does this on purpose.
        if !self.busy.insert(a) {
            (self.looped, self.reads.odd) = (true, true);
            return V::Num(0.);
        }
        self.deep += 1;
        // Another cell knows nothing of the names of the formula that asks for it.
        let typed = self.tabs[a.s as usize].edits.contains_key(&(a.c, a.r));
        let old = (std::mem::take(&mut self.scope), std::mem::replace(&mut self.modern, typed), self.nested);
        self.nested = 0;
        let reader = self.reads.reader.replace(a);
        let v = if self.deep > DEEP {
            self.reads.odd = true;
            V::Err(E::Num)
        } else {
            self.work(&t, a)
        };
        self.reads.reader = reader;
        (self.scope, self.modern, self.nested) = old;
        self.deep -= 1;
        self.busy.remove(&a);
        self.cache.insert(a, v.clone());
        v
    }
    /// Row of `want` in one column, by a table made once for the whole column.
    pub fn index(&mut self, r: Rng, want: &V) -> Option<u32> {
        self.reads.table(r);
        if !self.index.contains_key(&r) {
            let reader = self.reads.reader.take();
            let mut m = Map::default();
            for y in r.r0..=r.r1 {
                if let Some(k) = key(&self.value(Addr { s: r.s, c: r.c0, r: y })) {
                    m.entry(k).or_insert(y);
                }
            }
            self.index.insert(r, m);
            self.reads.reader = reader;
        }
        self.index.get(&r)?.get(&key(want)?).copied()
    }
    /// Works out cells on the helper thread, which has the stack for long chains of cells.
    pub fn calc(&mut self, list: &[Addr]) {
        let todo: Vec<Addr> =
            list.iter().filter(|a| !self.cache.contains_key(a) && !self.text(**a).is_empty()).copied().collect();
        if todo.is_empty() && !self.unsettled {
            return;
        }
        crate::helper::run(|| {
            self.settle();
            for a in todo {
                self.value(a);
            }
        });
    }
    /// Works out what is seen first: the containers, and the top left of the other sheets.
    pub fn warm(&mut self) {
        let mut list: Vec<Addr> = vec![];
        for s in std::iter::once(self.ratio).chain(0..self.tabs.len() as u16) {
            let (w, h) = self.extent(s);
            let c0 = if s == self.ratio { LEFT } else { 1 };
            let (c1, r1) = (w.min(c0 + 3 * WIDE), h.min(45));
            list.extend((1..=r1).flat_map(|r| (c0..=c1).map(move |c| Addr { s, c, r })));
        }
        self.calc(&list);
    }
    pub fn get(&mut self, a: Addr) -> V {
        self.calc(&[a]);
        self.value(a)
    }
    /// The value as the cell shows it, in at most `room` characters.
    pub fn show(&mut self, a: Addr, room: usize) -> String {
        let v = self.get(a);
        let code =
            if matches!(v, V::Num(_)) { self.code(a) } else { self.style(a).map_or("General".into(), |s| s.code) };
        match &v {
            V::Num(n) if code.eq_ignore_ascii_case("general") => general(*n, room),
            v => fmt::show(&code, v).unwrap_or_else(|| "#".repeat(room.max(1))),
        }
    }

    pub(crate) fn clear_spill(&mut self) {
        self.spill.clear();
        self.owners.clear();
    }
    pub(crate) fn has_spill(&self) -> bool {
        self.unsettled || !self.spill.is_empty() || !self.owners.is_empty()
    }
    /// Forgets one worked-out value, and the lookup tables made from it.
    pub(crate) fn forget(&mut self, a: Addr) {
        self.cache.remove(&a);
        self.index.retain(|r, _| !crate::change::inside_rng(r, a));
    }
    /// How many things are remembered about worked-out cells.
    #[cfg(test)]
    pub fn memory(&self) -> usize {
        self.cache.len() + self.index.len() + self.reads.size()
    }
    /// Forgets every worked-out value.
    pub fn changed(&mut self) {
        self.cache.clear();
        self.index.clear();
        self.reads.clear();
        self.unsettled = true;
        self.version += 1;
    }
    /// Works out the formulas that fill several cells. As they may lead to each other, it goes round until nothing
    /// changes any more.
    fn settle(&mut self) {
        if !std::mem::take(&mut self.unsettled) {
            return;
        }
        let mut list: Vec<(Addr, Expr)> = vec![];
        for (s, t) in self.tabs.iter().enumerate() {
            for ((c, r), f) in t.edits.iter().filter(|e| e.1.len() > 1 && e.1.starts_with('=')) {
                if let Ok(e) = parse(f, self, s as u16)
                    && crate::arrays::may(&e)
                {
                    list.push((Addr { s: s as u16, c: *c, r: *r }, e));
                }
            }
        }
        list.sort_by_key(|l| (l.0.s, l.0.r, l.0.c));
        let rounds = if list.is_empty() { 0 } else { 10 };
        if rounds == 0 {
            self.spill.clear();
            self.owners.clear();
        }
        for _ in 0..rounds {
            let (mut spill, mut owners): (Map<Addr, V>, Map<Addr, Rng>) = Default::default();
            for (a, e) in &list {
                self.busy.insert(*a);
                self.modern = true;
                let g = self.wide(e, *a);
                self.modern = false;
                self.scope.clear();
                self.nested = 0;
                self.busy.remove(a);
                let first = g.v[0].clone();
                if g.v.len() == 1 {
                    spill.insert(*a, first);
                    continue;
                }
                let (c1, r1) = (a.c as usize + g.w - 1, a.r as usize + g.h - 1);
                let places =
                    || (0..g.v.len()).map(|i| Addr { s: a.s, c: a.c + (i % g.w) as u32, r: a.r + (i / g.w) as u32 });
                let free = c1 <= COLS as usize
                    && r1 <= ROWS as usize
                    && places().skip(1).all(|p| !spill.contains_key(&p) && self.text(p).is_empty());
                if !free {
                    spill.insert(*a, V::Err(E::Spill));
                    continue;
                }
                owners.insert(*a, Rng::new(a.s, (a.c, a.r), (c1 as u32, r1 as u32)));
                spill.extend(places().zip(g.v.iter().cloned()));
            }
            let same = spill == self.spill && owners == self.owners;
            (self.spill, self.owners) = (spill, owners);
            self.cache.clear();
            self.index.clear();
            self.reads.clear();
            if same {
                break;
            }
        }
    }
    /// The cell whose formula fills this one.
    pub fn owner(&self, a: Addr) -> Option<Addr> {
        if !self.spill.contains_key(&a) || !self.text(a).is_empty() {
            return None;
        }
        let inside = |r: &Rng| r.s == a.s && (r.c0..=r.c1).contains(&a.c) && (r.r0..=r.r1).contains(&a.r);
        self.owners.iter().find(|o| inside(o.1)).map(|o| *o.0)
    }
    pub(crate) fn snapshot(&self) -> Snapshot {
        Snapshot {
            tabs: self.tabs.clone(),
            names: self.names.clone(),
            ops: self.ops.clone(),
            ratio: self.ratio,
            synth: self.synth,
            market: self.market,
        }
    }
    pub(crate) fn restore_snapshot(&mut self, s: Snapshot) {
        self.tabs = s.tabs;
        self.names = s.names;
        self.ops = s.ops;
        (self.ratio, self.synth, self.market) = (s.ratio, s.synth, s.market);
        // Values of formulas that fill several cells are kept by sheet number.
        self.spill.clear();
        self.owners.clear();
        // The market prices are not part of the shape, so they follow whether samples are shown right now.
        let on = self.sample;
        self.set_sample(on);
        self.changed();
    }
    pub(crate) fn push_shape(&mut self, before: Snapshot) {
        self.undo.push(Step::Shape(Box::new(before)));
        // A whole workbook takes much room, so only the last ten are kept, and nothing older than them.
        let shapes: Vec<usize> =
            self.undo.iter().enumerate().filter(|s| matches!(s.1, Step::Shape(_))).map(|s| s.0).collect();
        if shapes.len() > 10 {
            self.undo.drain(..=shapes[shapes.len() - 11]);
        }
        self.redo.clear();
    }
    pub(crate) fn swap(&mut self, step: Step) -> Step {
        match step {
            Step::Shape(s) => {
                let old = self.snapshot();
                self.restore_snapshot(*s);
                Step::Shape(Box::new(old))
            }
            Step::Many(list) => {
                // Taken back in the opposite order.
                let mut old = list.into_iter().map(|s| self.swap(s)).collect::<Vec<_>>();
                old.reverse();
                Step::Many(old)
            }
            Step::Names(n) => {
                let old = std::mem::replace(&mut self.names, n);
                self.changed();
                Step::Names(old)
            }
            Step::Sieve(s, x) => {
                let Some(t) = self.tabs.get_mut(s as usize) else { return Step::Sieve(s, None) };
                let old = std::mem::replace(&mut t.sieve, x);
                // SUBTOTAL leaves hidden rows out.
                let totals = |t: &String| t.contains("SUBTOTAL(") || t.contains("AGGREGATE(");
                if self.tabs.iter().any(|t| t.edits.values().any(totals)) {
                    self.changed();
                } else {
                    self.version += 1;
                }
                Step::Sieve(s, old)
            }
            Step::Looks(s, list) => {
                let Some(t) = self.tabs.get_mut(s as usize) else { return Step::Looks(s, vec![]) };
                let old = list
                    .into_iter()
                    .map(|(k, v)| {
                        (
                            k,
                            match v {
                                Some(v) => t.looks.insert(k, v),
                                None => t.looks.remove(&k),
                            },
                        )
                    })
                    .collect();
                self.version += 1;
                Step::Looks(s, old)
            }
            Step::Cells(list) => {
                let cells: Vec<Addr> = list.iter().map(|x| x.0).collect();
                let mut reach: Vec<u16> = cells.iter().map(|a| a.s).collect();
                reach.sort_unstable();
                reach.dedup();
                let reach: Vec<_> = reach.into_iter().map(|s| (s, self.extent(s))).collect();
                let old = list
                    .into_iter()
                    .filter_map(|(a, t)| {
                        let e = &mut self.tabs.get_mut(a.s as usize)?.edits;
                        Some((
                            a,
                            match t {
                                Some(t) => e.insert((a.c, a.r), t),
                                None => e.remove(&(a.c, a.r)),
                            },
                        ))
                    })
                    .collect();
                self.touched(&cells, &reach);
                // Taken back in the opposite order, in case a cell comes twice.
                let mut old: Vec<_> = old;
                old.reverse();
                Step::Cells(old)
            }
            Step::Block(i, s) => {
                let old = std::mem::replace(&mut self.blocks[i], s);
                self.block(i);
                Step::Block(i, old)
            }
        }
    }
    /// Makes a change that can be undone.
    pub fn apply(&mut self, step: Step) {
        let old = self.swap(step);
        self.undo.push(old);
        if self.undo.len() > 200 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }
    /// Undoes or redoes one step. Returns the place it changed, and whether that was a container's box.
    pub fn back(&mut self, redo: bool) -> Option<(Addr, bool)> {
        let step = if redo { self.redo.pop() } else { self.undo.pop() }?;
        let first = match &step {
            Step::Many(l) => l.iter().find(|s| matches!(s, Step::Cells(_))).or(l.first()).unwrap_or(&step),
            s => s,
        };
        let at = match first {
            Step::Cells(l) => l.last().map(|x| (x.0, false)),
            Step::Block(i, _) => Some((Addr { s: self.ratio, c: SEEN + *i as u32 * WIDE, r: 4 }, true)),
            Step::Looks(s, l) => l.last().map(|(k, _)| (Addr { s: *s, c: k.0.max(1), r: k.1.max(1) }, false)),
            // The whole workbook changed shape; there is no single cell to go to.
            Step::Shape(_) | Step::Many(_) | Step::Names(_) | Step::Sieve(..) => None,
        };
        let old = self.swap(step);
        if redo {
            self.undo.push(old)
        } else {
            self.redo.push(old)
        }
        at
    }
    /// Text to store so that a cell becomes empty, or gets its own formula back.
    pub fn cleared(&self, a: Addr) -> Option<String> {
        let built = self.tabs.get(a.s as usize).is_some_and(|t| t.built);
        (!built && self.own(a).is_some_and(|o| !o.0.is_empty())).then(String::new)
    }
    /// True for the boxes at the top of a container; they have their own lists.
    pub fn input(&self, a: Addr) -> Option<(usize, crate::sheet::Field)> {
        use crate::sheet::Field::*;
        if a.s != self.ratio || a.c < SEEN {
            return None;
        }
        let (i, k) = ((a.c - SEEN) / WIDE, (a.c - SEEN) % WIDE);
        let f = match (a.r, k) {
            (4, 0) => Script,
            (4, 1) => Expiry,
            (4, 2) => Kind,
            (4, 3) => Start,
            (4, 4) => End,
            (4, 5) => Step,
            (4, 6) => Diff,
            (6, 1..) if (k - 1) % 3 < 2 && ((k - 1) / 3) < self.blocks.get(i as usize)?.qty.len() as u32 => {
                Qty(((k - 1) / 3) as u8, ((k - 1) % 3) as u8)
            }
            _ => return None,
        };
        (i < 3).then_some((i as usize, f))
    }
    /// The next free sheet name, counted as Excel does.
    pub fn new_name(&self) -> String {
        (1..).map(|n| format!("Sheet{n}")).find(|n| self.tab(n).is_none()).unwrap_or("Sheet".into())
    }
    /// Is there a step to undo, or to redo?
    pub fn can_go(&self, redo: bool) -> bool {
        !(if redo { &self.redo } else { &self.undo }).is_empty()
    }
    pub fn add_tab(&mut self) -> u16 {
        let name = self.new_name();
        let _ = self.reshape(crate::shape::Op::Add { name: name.clone(), before: None });
        self.tab(&name).unwrap_or(self.tabs.len() as u16 - 1)
    }

    /// Everything the user changed, as text.
    pub fn saved(&self) -> String {
        let mut out = String::from("Ratio 1\n");
        let safe = |t: &str| t.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "").replace('\t', "\\t");
        for (i, s) in self.blocks.iter().enumerate() {
            out += &format!(
                "block\t{i}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                safe(&s.script),
                s.expiry,
                s.put,
                s.start,
                s.end,
                s.step,
                s.diff
            );
            s.qty.iter().flatten().for_each(|n| out += &format!("\t{n}"));
            out.push('\n');
        }
        out += &format!("sample\t{}\n", self.sample);
        out += &self.ops_lines();
        for t in &self.tabs {
            let mut e: Vec<_> = t.edits.iter().collect();
            e.sort();
            if t.added && !e.is_empty() {
                out += &format!("sheet\t{}\n", safe(&t.name));
            }
            for ((c, r), v) in e {
                out += &format!("cell\t{}\t{}\t{}\n", safe(&t.name), name(*c, *r), safe(v));
            }
        }
        for t in &self.tabs {
            for ((c, r), l) in &t.looks {
                let mut line = format!("look\t{}\t{c}\t{r}", safe(&t.name));
                if let Some(v) = &l.code {
                    line += &format!("\tcode={}", safe(v));
                }
                if let Some(v) = l.fill {
                    line += &format!("\tfill={}", v.map_or(String::new(), |v| format!("{v:06X}")));
                }
                if let Some(v) = l.ink {
                    line += &format!("\tink={}", v.map_or(String::new(), |v| format!("{v:06X}")));
                }
                if let Some(v) = l.bold {
                    line += &format!("\tbold={}", u8::from(v));
                }
                if let Some(v) = l.side {
                    line += &format!("\tside={}", v.map_or(String::new(), |c| c.to_string()));
                }
                if let Some(v) = l.edge {
                    line += &format!("\tedge={v}");
                }
                out += &line;
                out.push('\n');
            }
            if t.frozen != (0, 0) {
                out += &format!("freeze\t{}\t{}\t{}\n", safe(&t.name), t.frozen.0, t.frozen.1);
            }
        }
        out += &self.sieve_lines(safe);
        out += "names\t1\n";
        for (k, (shown, formula)) in &self.names {
            out += &format!("name\t{}\t{}\t{}\n", safe(k), safe(shown), safe(formula));
        }
        out
    }
    /// Takes over a saved text. Lines that make no sense are passed over.
    pub fn restore(&mut self, text: &str) {
        for l in text.lines() {
            let p: Vec<&str> = l.split('\t').collect();
            match p[..] {
                ["block", i, script, day, put, ref n @ ..] => {
                    let v: Vec<i32> =
                        n.iter().filter_map(|n| n.parse().ok()).filter(|n| (1..=500_000).contains(n)).collect();
                    let ([a, b, c, d, q @ ..], Ok(i @ 0..3), Ok(day)) =
                        (&v[..], i.parse::<usize>(), day.parse::<i64>())
                    else {
                        continue;
                    };
                    let two = q.len() % 2 == 0
                        && (2..=crate::sheet::RATIOS).contains(&(q.len() / 2))
                        && q.len() + 4 == n.len();
                    if !(0..100_000).contains(&day) || script.is_empty() || !two {
                        continue;
                    }
                    self.blocks[i] = Sheet {
                        script: plain(script),
                        expiry: day,
                        put: put == "true",
                        start: *a,
                        end: *b,
                        step: *c,
                        diff: *d,
                        qty: q.chunks(2).map(|q| [q[0], q[1]]).collect(),
                    };
                    self.block(i);
                }
                ["sample", on] => self.set_sample(on == "true"),
                ["sheet", n] => {
                    let name = plain(n);
                    if self.tab(&name).is_none() {
                        self.replay(crate::shape::Op::Add { name, before: None });
                    }
                }
                ["op", ref rest @ ..] => {
                    if let Some(op) = crate::shape::Op::parse(rest) {
                        self.replay(op);
                    }
                }
                ["names", "1"] => self.names.clear(),
                ["name", key, shown, formula] => {
                    self.names.insert(plain(key), (plain(shown), plain(formula)));
                }
                ["look", s, c, r, ref rest @ ..] => {
                    if let (Some(s), Ok(c), Ok(r)) = (self.tab(&plain(s)), c.parse(), r.parse()) {
                        let mut look = crate::shape::Look::default();
                        for f in rest {
                            if let Some((k, v)) = f.split_once('=') {
                                match k {
                                    "code" => look.code = Some(plain(v)),
                                    "fill" => look.fill = Some(u32::from_str_radix(v, 16).ok()),
                                    "ink" => look.ink = Some(u32::from_str_radix(v, 16).ok()),
                                    "bold" => look.bold = Some(v == "1"),
                                    "side" => look.side = Some(v.chars().next()),
                                    "edge" => look.edge = v.parse().ok(),
                                    _ => {}
                                }
                            }
                        }
                        self.tabs[s as usize].looks.insert((c, r), look);
                    }
                }
                ["freeze", s, c, r] => {
                    if let (Some(s), Ok(c), Ok(r)) = (self.tab(&plain(s)), c.parse(), r.parse()) {
                        self.tabs[s as usize].frozen = (c, r);
                    }
                }
                ["sieve", s, ref n @ ..] => {
                    let n: Vec<u32> = n.iter().filter_map(|n| n.parse().ok()).collect();
                    if let (Some(s), &[c0, r0, c1, r1]) = (self.tab(&plain(s)), &n[..])
                        && (1..=c1).contains(&c0)
                        && (1..r1).contains(&r0)
                        && (c1, r1) <= (COLS, ROWS)
                        && r1 <= ROWS
                    {
                        let x = crate::sieve::Sieve { c0, r0, c1, r1, rules: BTreeMap::new(), gone: vec![] };
                        self.tabs[s as usize].sieve = Some(x);
                    }
                }
                [kind @ ("rule" | "only"), s, c, ref v @ ..] => {
                    use crate::sieve::Rule;
                    let rule = match (kind, v) {
                        ("rule", [t]) => Rule::read(t),
                        ("only", l) => Some(Rule::Only(l.iter().map(|t| plain(t)).collect())),
                        _ => None,
                    };
                    if let (Some(s), Ok(c), Some(rule)) = (self.tab(&plain(s)), c.parse::<u32>(), rule)
                        && let Some(x) = &mut self.tabs[s as usize].sieve
                        && (x.c0..=x.c1).contains(&c)
                    {
                        x.rules.insert(c, rule);
                    }
                }
                ["gone", s, l] => {
                    if let Some(s) = self.tab(&plain(s))
                        && let Some(x) = &mut self.tabs[s as usize].sieve
                    {
                        let l: std::collections::BTreeSet<u32> = l.split(' ').filter_map(|r| r.parse().ok()).collect();
                        x.gone = l.into_iter().filter(|r| *r > x.r0 && *r <= x.r1).collect();
                    }
                }
                ["cell", s, a, t] => {
                    if let (Some(s), Some(a)) = (self.tab(&plain(s)), cell(a)) {
                        self.tabs[s as usize].edits.insert(a, plain(t));
                    }
                }
                _ => {}
            }
        }
        self.changed();
    }

    /// The contents of a range, for copying.
    pub fn copy(&self, r: Rng) -> Vec<Vec<String>> {
        let r = self.used(r);
        (r.r0..=r.r1)
            .map(|y| {
                let one = |c: u32| {
                    let a = Addr { s: r.s, c, r: y };
                    match self.spill.get(&a) {
                        Some(v) if self.text(a).is_empty() => plain_value(v),
                        _ => self.text(a).into_owned(),
                    }
                };
                (r.c0..=r.c1).map(one).collect()
            })
            .collect()
    }
    /// Puts copied contents down at `to`, over a larger range more than once. Formulas follow their new place.
    pub fn paste(&mut self, from: Option<(u32, &[u32])>, what: &[Vec<String>], to: Rng) {
        self.paste_all(from, Some(what), &[], to);
    }
    /// Drags the contents of `from` on over `to`, which contains it: formulas follow, number series go on.
    pub fn fill(&mut self, from: Rng, to: Rng) {
        let down = to.r1 > from.r1 || to.r0 < from.r0;
        let mut list = vec![];
        let (lines, len) = if down {
            (from.c0..=from.c1, self.rows_of(&from).len() as i64)
        } else {
            (from.r0..=from.r1, from.w() as i64)
        };
        // Hidden rows are passed over: rows count by those that are shown.
        let gone = self.gone(from.s).to_vec();
        let place = |r: u32| i64::from(crate::sieve::above(&gone, r));
        let (first, end) = (place(from.r0), place(to.r1 + 1) - 1);
        if len == 0 {
            return;
        }
        let row = |i: i64| crate::sieve::nth(&gone, (first + i).max(0) as u32);
        let lines = lines.filter(|l| down || gone.binary_search(l).is_err());
        for line in lines {
            let at = |i: i64| {
                if down {
                    Addr { s: from.s, c: line, r: row(i) }
                } else {
                    Addr { s: from.s, c: (from.c0 as i64 + i) as u32, r: line }
                }
            };
            let src: Vec<String> = (0..len).map(|i| self.text(at(i)).into_owned()).collect();
            let number = |t: &String| match read(t).0 {
                V::Num(n) if !t.starts_with('=') => Some(n),
                _ => None,
            };
            let nums: Vec<f64> = src.iter().filter_map(number).collect();
            let dates = fmt::is_date(&self.code(at(0)));
            let step = match (nums.len() as i64 == len, len) {
                (true, 1) => dates.then_some(1.),
                (true, _) => {
                    let d = nums[1] - nums[0];
                    nums.windows(2).all(|w| (w[1] - w[0] - d).abs() < 1e-9).then_some(d)
                }
                _ => None,
            };
            let (lo, hi) = if down {
                (place(to.r0) - first, end - first)
            } else {
                (to.c0 as i64 - from.c0 as i64, to.c1 as i64 - from.c0 as i64)
            };
            for i in (lo..=hi).filter(|i| !(0..len).contains(i)) {
                let a = at(i);
                if self.input(a).is_some() {
                    continue;
                }
                let k = i.rem_euclid(len);
                let t = match step {
                    Some(d) => {
                        let v = V::Num(snap(nums[0] + d * i as f64));
                        let f = if dates { "dd-mm-yyyy" } else { "General" };
                        fmt::show(f, &v).unwrap_or_default()
                    }
                    None if down => moved(&src[k as usize], 0, i64::from(a.r) - i64::from(at(k).r)),
                    None => moved(&src[k as usize], i - k, 0),
                };
                list.push((a, if t.is_empty() { self.cleared(a) } else { Some(t) }));
            }
        }
        if !list.is_empty() {
            self.fill_looks(from, list);
        }
    }
}
/// A text from the saved file: tabs and new lines are written as \\t and \\n there.
pub(crate) fn plain(t: &str) -> String {
    let (mut out, mut c) = (String::new(), t.chars());
    while let Some(x) = c.next() {
        out.push(match (x, x == '\\') {
            (_, true) => match c.next() {
                Some('n') => '\n',
                Some('t') => '\t',
                _ => '\\',
            },
            (x, _) => x,
        });
    }
    out
}
/// A value as it would have to be typed.
pub(crate) fn plain_value(v: &V) -> String {
    match v {
        V::Str(t) if !matches!(read(t).0, V::Str(_)) || t.starts_with(['=', '\'']) => format!("'{t}"),
        V::Err(e) => e.text().into(),
        v => v.text().map_or(String::new(), |t| t.to_string()),
    }
}
/// How many cells may hang on each other in one chain, and the stack that needs.
const DEEP: usize = 20_000;
