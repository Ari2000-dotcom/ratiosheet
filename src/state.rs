//! What is selected, what is being typed, and what each click and key does.
use crate::{
    book::{Book, SEEN, Step, Style, WIDE, plain_value},
    calc::{Addr, COLS, Expr, ROWS, Rng, Tok, V, name, parse, parts, quoted},
    fmt,
    funcs::{FUNCS, range},
    grid,
    motion::{Glide, Motion},
    sheet::{FIELDS, Field, RATIOS, Val},
    sieve::{above, nth},
    theme::HUES,
    tools::{Ask, Cmd, Kind, Kinds, Menu, Which},
    view,
};
use gpui::{Bounds, KeyDownEvent, Pixels, Point};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    ops::Range,
    path::PathBuf,
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    None,
    /// Container and box.
    Edit(usize, Field),
    /// A line of the open list.
    Pick(usize),
    Bar,
    /// Sheet, column, row.
    Cell(u16, u32, u32),
    /// Column letter, row number, right edge of a column letter.
    Head(u32),
    Side(u32),
    Edge(u32),
    Fill,
    Tall,
    Wide,
    Tab(u16),
    AddTab,
    /// Moves the sheet tabs.
    Slide(i8),
    Fx,
    Text,
    Goto,
    /// A line of the function list.
    Func(usize),
    /// A line of the open menu.
    Menu(usize),
    /// Line, button and cross of the question box.
    AskLine(usize),
    AskDo(usize),
    AskEnd,
    /// Filter button of a column; a line, and anything else, in its list.
    Sieve(u32),
    SiftLine(usize),
    SiftDo(crate::sieve::Do),
    /// Ends the check at the start.
    Open,
    /// On the board of the second window: an index to show or not, a ratio 1:n to put there or take away, one to be
    /// typed, and the cross of a card.
    Board(usize),
    Toggle(usize, i32),
    Own(usize),
    DropRatio(usize, usize),
}

/// What each of the two windows has for itself. The one whose turn it is not waits here.
macro_rules! side {
    ($($f:ident: $t:ty),* $(,)?) => {
        #[derive(Default)]
        pub struct Side { $($f: $t),* }
        impl State {
            /// Gives the turn to the other window. Everything else, prices above all, is the same for both.
            pub fn turn_over(&mut self) {
                let Some(mut s) = self.side.take() else { return };
                $(std::mem::swap(&mut self.$f, &mut s.$f);)*
                self.side = Some(s);
                self.aside = !self.aside;
            }
        }
    };
}
side! {
    note: Option<String>, say: Option<String>, grab: Option<Grab>, menu: Option<Menu>,
    sift: Option<crate::sieve::Sift>, ask: Option<Ask>, motion: Motion, glide: Option<Glide>, scroll: f32, view: f32,
    full: f32, hot: Option<Act>, mouse: Option<Point<Pixels>>, bounds: Bounds<Pixels>, hits: Vec<([f32; 4], Act)>,
    edit: Option<Edit>,
}

/// The box being changed.
pub struct Edit {
    pub at: usize,
    pub field: Field,
    pub text: String,
    /// False until the first key: that key replaces the old value.
    pub typed: bool,
    pub sel: usize,
    /// First line shown in the list.
    pub top: usize,
}

/// A cell being typed in.
pub struct Typing {
    pub at: Addr,
    pub text: String,
    /// Place of the cursor in the text.
    pub caret: usize,
    /// Started by simply typing: arrow keys then finish it, as in Excel.
    pub quick: bool,
    /// The reference last put in by clicking; the next click replaces it.
    pub put: Option<Range<usize>>,
    pub from: (u32, u32),
    /// Function list: open by the fx button, chosen line, first line, closed by Esc.
    pub all: bool,
    pub sel: usize,
    pub top: usize,
    pub shut: bool,
}

/// What the mouse holds.
#[derive(Clone, Copy, PartialEq)]
pub enum Grab {
    Cells,
    /// Pointing at cells for a formula.
    Refs,
    Fill(Rng),
    /// Column, mouse place and width at the start.
    Edge(u32, f32, f32),
    Bar(f32),
    Tall(f32),
    Wide(f32),
}

pub struct Clip {
    text: String,
    pub from: Rng,
    pub cut: bool,
    /// The rows copied: all of `from` but for hidden ones.
    rows: Vec<u32>,
    cells: Vec<Vec<String>>,
    values: Vec<Vec<String>>,
    looks: Vec<Vec<Style>>,
    /// A cut only counts while nothing has changed since.
    version: u64,
}

pub struct State {
    pub book: Book,
    pub tab: u16,
    /// Active cell, and the opposite corner of the selection.
    pub sel: Addr,
    pub end: (u32, u32),
    pub typing: Option<Typing>,
    pub going: Option<String>,
    pub note: Option<String>,
    pub grab: Option<Grab>,
    pub fill: Option<Rng>,
    /// Scroll place and selection of each sheet.
    pub places: HashMap<String, (f32, f32, Addr, (u32, u32))>,
    pub left: f32,
    pub over: f32,
    /// Bring the active cell into view with the next drawing.
    pub follow: bool,
    /// Cell to put at the top left with the next drawing.
    pub aim: Option<(u32, u32)>,
    pub slide: f32,
    /// Bring the active tab into view.
    pub show_tab: bool,
    /// A click in the formula text, to be turned into a cursor place while drawing.
    pub poke: Option<(f32, f32)>,
    /// Average, count and sum of the selection, kept until something changes.
    pub stats: Option<(Rng, u64, [f64; 3])>,
    pub clip: Option<Clip>,
    /// Good news for the bottom line, where `note` is for what went wrong.
    pub say: Option<String>,
    pub menu: Option<Menu>,
    /// Open list of a filter button.
    pub sift: Option<crate::sieve::Sift>,
    /// Rows or columns gliding to new places, and how many times that has happened.
    pub flow: Option<crate::flow::Flow>,
    pub flows: u32,
    pub ask: Option<Ask>,
    /// Place of the last menu.
    pub at: (f32, f32),
    /// A command to carry out now that the clipboard can be read; then text to copy and a web address to open.
    pub due: Option<Cmd>,
    pub copied: Option<String>,
    pub web: Option<String>,
    /// The folder of the app.
    pub home: Option<PathBuf>,
    /// The data feed: its connections, what was asked of it last, names it does not know, and a wish for its thread.
    pub lines: BTreeMap<usize, Result<(), String>>,
    pub want: HashSet<String>,
    pub unknown: HashSet<String>,
    pub feed: Option<crate::feed::Ask>,
    /// Show formulas instead of their values.
    pub formulas: bool,
    /// Columns to make as wide as what they hold, with the next drawing.
    pub fit: Vec<u32>,
    /// Toolbar in the title bar: where it is, its tools, and the one under the mouse.
    pub tool_at: Point<Pixels>,
    pub tool_hits: Vec<([f32; 4], usize)>,
    pub tool_hot: Option<usize>,

    pub motion: Motion,
    pub glide: Option<Glide>,
    /// How far the containers are scrolled, all together.
    pub scroll: f32,
    pub edit: Option<Edit>,
    pub today: i64,
    /// First day whose expiry still trades: today, and from 15:30 on tomorrow.
    pub live: i64,
    /// Closing prices of the indices by the feed's name and day, and the day the present prices belong to.
    pub closes: HashMap<String, BTreeMap<i64, Option<f64>>>,
    pub session: i64,
    /// The feed stands still since then.
    pub quiet: Option<i64>,
    /// What went wrong; the time now, in seconds from 1970; and since when the line to the feed is broken.
    pub log: crate::glitch::Log,
    pub now: i64,
    pub broken: Option<i64>,
    /// The check at the start while it is in view, and the day of the last one. Since it began: whether the feed's thread
    /// has told if there is a feed, and whether the expiries came. And whether the settings came from their copy.
    pub start: Option<crate::start::Start>,
    pub checked: i64,
    pub told: bool,
    pub listed: bool,
    pub healed: bool,
    /// Columns of the containers.
    pub cols: [view::Cols; 3],
    pub hot: Option<Act>,
    pub shown: usize,
    /// The second window: whether it is open, the indices on its board, what it has for itself, and whether it is its
    /// turn now.
    pub more: bool,
    pub boards: [bool; 3],
    pub side: Option<Box<Side>>,
    pub aside: bool,
    pub width: f32,
    /// Height of the rows in view, and of all rows; for a sheet also the widths.
    pub view: f32,
    pub full: f32,
    pub sheet_view: (f32, f32),
    pub sheet_full: (f32, f32),
    /// Set of colours, the colours it is changing from, and how many times it has changed.
    pub hue: usize,
    pub was: crate::theme::Theme,
    pub hues: u32,
    pub mouse: Option<Point<Pixels>>,
    pub bounds: Bounds<Pixels>,
    pub hits: Vec<([f32; 4], Act)>,
    /// Where changes are kept; `None` keeps nothing.
    pub file: Option<PathBuf>,
    stored: String,
}

/// The function name being typed at the cursor.
pub fn word(text: &str, caret: usize) -> Range<usize> {
    let head = &text[..caret];
    let from = head.rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '.')).map_or(0, |i| i + 1);
    let ok = text.starts_with('=')
        && head[from..].starts_with(|c: char| c.is_ascii_alphabetic())
        && !head[..from].ends_with(['!', '$', '"', '\''])
        && head.matches('"').count() % 2 == 0;
    if ok { from..caret } else { caret..caret }
}
/// Functions that fit what is typed: those starting with it first.
pub fn suggest(t: &Typing) -> Vec<usize> {
    if t.shut {
        return vec![];
    }
    let w = t.text[word(&t.text, t.caret)].to_uppercase();
    if w.is_empty() {
        return if t.all { (0..FUNCS.len()).collect() } else { vec![] };
    }
    if t.text[t.caret..].starts_with('(') {
        return vec![];
    }
    let mut out: Vec<usize> = (0..FUNCS.len()).filter(|i| FUNCS[*i].0.starts_with(&w)).collect();
    if w.len() >= 3 {
        out.extend((0..FUNCS.len()).filter(|i| !FUNCS[*i].0.starts_with(&w) && FUNCS[*i].0.contains(&w)));
    }
    out
}
/// The function whose brackets the cursor stands in.
pub fn inside(t: &Typing) -> Option<usize> {
    let body = t.text.get(1..t.caret).filter(|_| t.text.starts_with('='))?;
    let mut open: Vec<Option<String>> = vec![];
    let mut last = None;
    // An unfinished text at the cursor is left out.
    let ps = parts(body).or_else(|i| parts(&body[..i])).ok()?;
    for (tok, _) in ps {
        match &tok {
            Tok::Op("(") => open.push(last.take()),
            Tok::Op(")") => drop(open.pop()),
            _ => {}
        }
        last = if let Tok::Name(n, true) = tok { Some(n) } else { None };
    }
    let n = open.into_iter().rev().flatten().next()?;
    FUNCS.iter().position(|f| f.0 == n)
}
/// Cells a formula speaks of, with their place in the text.
pub fn refs(book: &Book, text: &str, home: u16) -> Vec<(Range<usize>, Rng)> {
    let Some(body) = text.strip_prefix('=') else { return vec![] };
    let Ok(ps) = parts(body).or_else(|i| parts(&body[..i])) else { return vec![] };
    let mut out = vec![];
    let mut i = 0;
    while i < ps.len() {
        if let Tok::Ref(..) = ps[i].0 {
            let two =
                matches!(ps.get(i + 1), Some((Tok::Op(":"), _))) && matches!(ps.get(i + 2), Some((Tok::Ref(..), _)));
            let r = ps[i].1.start..ps[i + if two { 2 } else { 0 }].1.end;
            if let Ok(Expr::Ref(g)) = parse(&body[r.clone()], book, home) {
                out.push((r.start + 1..r.end + 1, g));
            }
            i += if two { 2 } else { 0 };
        }
        i += 1;
    }
    out
}
/// Capital letters for functions and cells, and the closing brackets that are missing at the end.
fn tidy(text: &str) -> String {
    let Some(body) = text.strip_prefix('=') else { return text.into() };
    let Ok(ps) = parts(body) else { return text.into() };
    let (mut out, mut at, mut open) = (String::from("="), 0, 0i32);
    for (t, r) in ps {
        out += &body[at..r.start];
        let s = &body[r.clone()];
        match &t {
            // Names keep their letters; functions, TRUE and FALSE get capitals.
            Tok::Name(n, call) if *call || ["TRUE", "FALSE"].contains(&n.as_str()) => out += n,
            Tok::Ref(None, _) => out += &s.to_uppercase(),
            Tok::Ref(Some(_), _) => {
                let i = s.rfind('!').unwrap_or(0);
                out += &s[..i];
                out += &s[i..].to_uppercase();
            }
            _ => out += s,
        }
        open += i32::from(t == Tok::Op("(")) - i32::from(t == Tok::Op(")"));
        at = r.end;
    }
    out += body[at..].trim_end();
    out + &")".repeat(open.max(0) as usize)
}

/// Text from the clipboard as cells: tabs and lines, and cells in quotes that hold several lines.
fn table(t: &str) -> Vec<Vec<String>> {
    let t = t.trim_end_matches(['\r', '\n']);
    let (mut out, mut line, mut cell) = (vec![], vec![], String::new());
    let mut c = t.chars().peekable();
    let mut start = true;
    while let Some(x) = c.next() {
        match x {
            '"' if start && t.matches('"').count() % 2 == 0 => {
                let mut inner = String::new();
                while let Some(x) = c.next() {
                    if x == '"' && c.next_if_eq(&'"').is_none() {
                        break;
                    }
                    inner.push(x);
                }
                // Quotes that do not hold a tab or a new line are the user's own.
                if inner.contains(['\t', '\n']) {
                    cell += &inner
                } else {
                    cell += &format!("\"{inner}\"")
                }
                start = false;
            }
            '\t' | '\n' => {
                line.push(std::mem::take(&mut cell));
                if x == '\n' {
                    out.push(std::mem::take(&mut line));
                }
                start = true;
            }
            '\r' if c.peek() == Some(&'\n') => {}
            x => {
                cell.push(x);
                start = false;
            }
        }
    }
    line.push(cell);
    out.push(line);
    out
}

impl State {
    pub fn new(book: Book, today: i64, hue: usize, file: Option<PathBuf>) -> Self {
        let tab = book.ratio;
        let mut st = Self {
            sel: Addr { s: tab, c: SEEN, r: 7 },
            end: (SEEN, 7),
            tab,
            book,
            typing: None,
            going: None,
            note: None,
            grab: None,
            fill: None,
            places: HashMap::new(),
            left: 0.,
            over: 0.,
            follow: false,
            aim: None,
            slide: 0.,
            show_tab: true,
            poke: None,
            stats: None,
            clip: None,
            say: None,
            menu: None,
            sift: None,
            flow: None,
            flows: 0,
            ask: None,
            at: (0., 0.),
            due: None,
            copied: None,
            web: None,
            home: None,
            lines: BTreeMap::new(),
            want: HashSet::new(),
            unknown: HashSet::new(),
            feed: None,
            formulas: false,
            fit: vec![],
            tool_at: Point::default(),
            tool_hits: vec![],
            tool_hot: None,
            motion: Motion::default(),
            glide: None,
            scroll: 0.,
            edit: None,
            today,
            live: today,
            closes: HashMap::new(),
            session: today,
            quiet: None,
            log: Default::default(),
            now: 0,
            broken: None,
            start: None,
            checked: 0,
            told: false,
            listed: false,
            healed: false,
            cols: Default::default(),
            hot: None,
            shown: 3,
            more: false,
            boards: [true, true, false],
            side: None,
            aside: false,
            width: 0.,
            view: 0.,
            full: 0.,
            sheet_view: (0., 0.),
            sheet_full: (0., 0.),
            hue,
            was: crate::theme::Theme::get(hue),
            hues: 0,
            mouse: None,
            bounds: Bounds::default(),
            hits: Vec::new(),
            file,
            stored: String::new(),
        };
        st.book.roll(today);
        if let Some((t, healed)) = st.file.as_ref().and_then(|f| Self::read_file(f)) {
            st.healed = healed;
            st.book.restore(&t);
            // Older files only tell whether the colours were those of Excel.
            let old = if t.lines().any(|l| l == "excel\ttrue") { "Excel" } else { "" };
            st.hue = crate::theme::hue(t.lines().find_map(|l| l.strip_prefix("colours\t")).unwrap_or(old));
            st.was = crate::theme::Theme::get(st.hue);
            if let Some(l) = t.lines().find_map(|l| l.strip_prefix("more ratios\t")) {
                st.more = l.starts_with("open");
                st.boards = [0, 1, 2].map(|i: usize| l.split('\t').skip(1).any(|n| n == i.to_string()));
            }
            for w in t.lines().filter_map(|l| l.strip_prefix("width\t")) {
                let p: Vec<&str> = w.split('\t').collect();
                if let [n, c, w] = p[..]
                    && let (Some(s), Ok(c), Ok(w)) = (st.book.tab(n), c.parse(), w.parse::<f32>())
                {
                    st.book.tabs[s as usize].widths.insert(c, if w == 0. { 0. } else { w.clamp(20., 900.) });
                    st.book.tabs[s as usize].wider.insert(c);
                }
            }
        }
        if st.healed {
            st.save();
        } else {
            st.stored = st.all_saved();
        }
        st
    }
    fn all_saved(&self) -> String {
        let mut t = self.book.saved();
        t += &format!("colours\t{}\n", HUES[self.hue].name);
        if self.more || self.boards != [true, true, false] {
            t += if self.more { "more ratios\topen" } else { "more ratios\tshut" };
            (0..3).filter(|i| self.boards[*i]).for_each(|i| t += &format!("\t{i}"));
            t.push('\n');
        }
        for (i, tab) in self.book.tabs.iter().enumerate() {
            for c in &tab.wider {
                t += &format!("width\t{}\t{c}\t{}\n", tab.name, self.book.width(i as u16, *c).round());
            }
        }
        t
    }
    /// Keeps the changes in a file next to the app. Written beside the old one first, so a stop halfway loses nothing.
    pub fn save(&mut self) {
        let Some(f) = self.file.clone() else { return };
        let t = self.all_saved();
        if t == self.stored {
            return;
        }
        let new = f.with_extension("new");
        match std::fs::write(&new, &t).and_then(|()| std::fs::rename(&new, &f)) {
            Ok(()) => self.stored = t,
            Err(e) => {
                let t = format!("Your changes could not be saved: {e}");
                // It is tried again with every change, but told once.
                if self.log.list.last().is_none_or(|g| g.text != t) {
                    self.log.add(self.now, &t);
                }
                self.note = Some(t);
            }
        }
    }

    /// Are the colours dark on a pale ground?
    pub fn light(&self) -> bool {
        HUES[self.hue].light
    }
    /// The colours of this moment: a new set comes in slowly.
    pub fn theme(&self) -> crate::theme::Theme {
        let new = crate::theme::Theme::get(self.hue);
        if self.hues == 0 {
            return new;
        }
        crate::theme::Theme::between(self.was, new, self.motion.open(crate::motion::Id::Theme(self.hues), 0., 0.35))
    }
    pub fn set_hue(&mut self, n: usize) {
        if n != self.hue && n < HUES.len() {
            self.was = self.theme();
            (self.hue, self.hues) = (n, self.hues + 1);
        }
    }

    pub fn local(&self, at: Point<Pixels>) -> (f32, f32) {
        (f32::from(at.x - self.bounds.origin.x), f32::from(at.y - self.bounds.origin.y))
    }
    pub fn find(&self, at: Point<Pixels>) -> Option<Act> {
        let (x, y) = self.local(at);
        let inside = |r: &[f32; 4]| x >= r[0] && x < r[0] + r[2] && y >= r[1] && y < r[1] + r[3];
        self.hits.iter().rev().find(|h| inside(&h.0)).map(|h| h.1)
    }
    pub fn area(&self) -> Rng {
        Rng::new(self.sel.s, (self.sel.c, self.sel.r), self.end)
    }

    // Ratios of the second window. The first two of each index stand in its container.

    /// A fresh second window.
    pub fn new_side(&mut self) {
        let mut s = Side::default();
        s.motion.on = self.motion.on;
        self.side = Some(Box::new(s));
    }
    pub fn add_ratio(&mut self, i: usize, q: [i32; 2]) -> Result<(), String> {
        let mut s = self.book.blocks[i].clone();
        let name = view::called(&s.script).to_string();
        if s.qty[2..].contains(&q) {
            return Err(format!("{name} has {}:{} already", q[1], q[0]));
        }
        if s.qty.len() >= RATIOS {
            return Err(format!("{} ratios are the most for {name}. Take one away first", RATIOS - 2));
        }
        s.qty.push(q);
        self.say = Some(format!("{}:{} added to {name}", q[1], q[0]));
        self.book.apply(Step::Block(i, s));
        Ok(())
    }
    pub fn drop_ratio(&mut self, i: usize, g: usize) {
        let mut s = self.book.blocks[i].clone();
        if g >= 2 && g < s.qty.len() {
            self.say = Some(format!("{} taken away. Ctrl+Z brings it back", s.ratio(g)));
            s.qty.remove(g);
            self.book.apply(Step::Block(i, s));
        }
    }
    /// A click on the board.
    fn click_board(&mut self, act: Act) {
        (self.note, self.say, self.ask) = (None, None, None);
        match act {
            Act::Board(i) => {
                self.boards[i] = !self.boards[i];
                // One at least stays.
                if self.boards == [false; 3] {
                    self.boards[i] = true;
                }
            }
            Act::Toggle(i, n) => match self.book.blocks[i].qty.iter().skip(2).position(|q| *q == [n, 1]) {
                Some(g) => self.drop_ratio(i, g + 2),
                None => self.note = self.add_ratio(i, [n, 1]).err(),
            },
            Act::Own(i) => self.due = Some(Cmd::AskRatio(i)),
            Act::DropRatio(i, g) => self.drop_ratio(i, g),
            Act::Edit(i, f) => self.open(i, f),
            _ => {}
        }
    }
    /// Keys of the board: they scroll, undo and redo.
    fn key_board(&mut self, key: &str, control: bool, shift: bool) {
        let page = (self.view - view::RH).max(view::RH);
        let by = match key {
            "z" | "y" if control => {
                self.due = Some(if key == "y" || shift { Cmd::Redo } else { Cmd::Undo });
                return;
            }
            "up" => -view::RH,
            "down" => view::RH,
            "pageup" => -page,
            "pagedown" | "space" => page,
            "home" => -self.full,
            "end" => self.full,
            _ => return,
        };
        self.turn(0., -by, self.motion.on);
    }
    /// Where the rows of this window begin.
    fn rows_top(&self) -> f32 {
        if self.aside { crate::board::rows_top() } else { view::rows_top() }
    }

    // Boxes of the containers.

    fn open(&mut self, at: usize, field: Field) {
        let s = &self.book.blocks[at];
        let text = s.text(field);
        let sel = s.offer(field, None, self.today, self.live).iter().position(|c| c.label == text).unwrap_or(0);
        let top = sel.saturating_sub(view::LIST / 2);
        self.edit = Some(Edit { at, field, text, typed: false, sel, top });
        // The second window leaves the selection of the first alone.
        if !self.aside {
            let (c, r) = view::place(at, field);
            self.select(Addr { s: self.book.ratio, c, r });
        }
    }
    /// The container whose box is being changed, in this window or the other.
    pub fn editing(&self) -> Option<usize> {
        self.edit.as_ref().or(self.side.as_ref().and_then(|s| s.edit.as_ref())).map(|e| e.at)
    }
    fn set(&mut self, at: usize, field: Field, v: Val) {
        let mut s = self.book.blocks[at].clone();
        s.set(field, v, self.live);
        if s == self.book.blocks[at] {
            return;
        }
        if s.pairs() != self.book.blocks[at].pairs() {
            self.scroll = 0.;
        }
        self.book.apply(Step::Block(at, s));
    }
    /// Takes line `n` of the open list. Returns false when there is nothing to take.
    fn pick(&mut self, n: usize) -> bool {
        let Some(e) = &self.edit else { return false };
        let s = &self.book.blocks[e.at];
        if !e.typed && n == e.sel && s.text(e.field) == e.text {
            // Nothing was changed; the present value may not be in the list.
            self.edit = None;
            return true;
        }
        let list = s.offer(e.field, e.typed.then_some(e.text.as_str()), self.today, self.live);
        let Some(c) = list.into_iter().nth(n) else { return false };
        let (at, field) = (e.at, e.field);
        self.edit = None;
        self.set(at, field, c.val);
        true
    }
    /// The user went elsewhere: keep what was typed only when it is complete.
    fn leave(&mut self) {
        let Some(e) = self.edit.take() else { return };
        if e.typed
            && let Some(v) = self.book.blocks[e.at].complete(e.field, &e.text, self.today)
            && !matches!(v, Val::Day(d) if d < self.live)
        {
            self.set(e.at, e.field, v);
        }
    }

    // Selecting.

    pub fn select(&mut self, a: Addr) {
        self.sel = a;
        self.end = (a.c, a.r);
        self.follow = true;
        self.fill = None;
    }
    pub fn go(&mut self, tab: u16) {
        if tab == self.tab || tab as usize >= self.book.tabs.len() {
            return;
        }
        let pointing = self.typing.is_some();
        if !pointing {
            self.keep_place();
        }
        self.tab = tab;
        self.show_tab = true;
        (self.flow, self.sift) = (None, None);
        self.fill = None;
        self.take_place(!pointing);
    }
    fn keep_place(&mut self) {
        let name = self.book.tabs[self.tab as usize].name.clone();
        self.places.insert(name, (self.left, self.over, self.sel, self.end));
    }
    /// Where this sheet was left, or its beginning.
    fn take_place(&mut self, select: bool) {
        let tab = self.tab;
        let t = &self.book.tabs[tab as usize];
        let first = match t.start {
            _ if tab == self.book.ratio => (SEEN, 7),
            Some(a) => a,
            None => (1, 1),
        };
        let kept = self.places.get(&t.name).copied();
        self.aim = kept.is_none().then_some(first);
        let p = kept.unwrap_or((0., 0., Addr { s: tab, c: first.0, r: first.1 }, first));
        (self.left, self.over) = (p.0, p.1);
        if select {
            (self.sel, self.end) = (Addr { s: if tab == self.book.ratio { p.2.s } else { tab }, ..p.2 }, p.3);
            if self.sel.s != tab && self.sel.s != self.book.synth {
                self.sel.s = tab;
            }
        }
    }
    /// Does something that may move sheets about, and stays on the sheet in view. `renamed` is its old and new name.
    pub fn keep_view<T>(&mut self, f: impl FnOnce(&mut Self) -> T, renamed: Option<(String, String)>) -> T {
        self.keep_place();
        let name = |s: &Self, i: u16| s.book.tabs[i as usize].name.clone();
        let (view, sel) = (name(self, self.tab), name(self, self.sel.s));
        let clip = self.clip.as_ref().map(|c| (name(self, c.from.s), c.version == self.book.version));
        let out = f(self);
        // Copied cells stay copied when only the sheets around them change.
        if let (Some(c), Some((n, fresh))) = (&mut self.clip, clip) {
            let n = renamed.as_ref().filter(|r| r.0 == n).map_or(n, |r| r.1.clone());
            match self.book.tab(&n) {
                Some(s) => c.from.s = s,
                None => self.clip = None,
            }
            if let Some(c) = self.clip.as_mut().filter(|_| fresh) {
                c.version = self.book.version;
            }
        }
        if let Some((a, b)) = renamed
            && self.book.tab(&a).is_none()
            && let Some(p) = self.places.remove(&a)
        {
            self.places.insert(b, p);
        }
        (self.stats, self.fill, self.grab) = (None, None, None);
        match (self.book.tab(&view), self.book.tab(&sel)) {
            (Some(v), Some(s)) => (self.tab, self.sel.s) = (v, s),
            (v, _) => {
                self.tab = v.unwrap_or(self.tab).min(self.book.tabs.len() as u16 - 1);
                self.show_tab = true;
                self.take_place(true);
            }
        }
        out
    }
    /// Ends whatever is being typed, so that a command can start. False when a formula cannot be read yet.
    pub fn settle(&mut self) -> bool {
        self.leave();
        self.going = None;
        self.sift = None;
        self.commit()
    }
    /// Shows a cell on whatever sheet it stands.
    pub fn visit(&mut self, a: Addr) {
        self.go(a.s);
        self.select(a);
    }
    /// The last row of a container.
    fn last(&self, i: usize) -> u32 {
        6 + self.book.blocks[i].pairs().len() as u32
    }
    /// A cell `dc` columns and `dr` rows on; in RATIO from container to container.
    fn beside(&self, (c, r): (u32, u32), dc: i64, dr: i64) -> (u32, u32) {
        if self.sel.s == self.book.ratio {
            let k = c.saturating_sub(SEEN);
            if c < SEEN || k % WIDE > 6 || k / WIDE > 2 {
                return (c, (r as i64 + dr).clamp(1, ROWS as i64) as u32);
            }
            let n = (k / WIDE * 7 + k % WIDE) as i64 + dc;
            let n = n.clamp(0, self.shown.min(3) as i64 * 7 - 1) as u32;
            let r = (r as i64 + dr).clamp(4, self.last((n / 7) as usize).max(6) as i64);
            return (SEEN + n / 7 * WIDE + n % 7, r as u32);
        }
        let mut c = c as i64;
        for _ in 0..dc.abs() {
            let mut to = c + dc.signum();
            // Hidden columns are stepped over.
            while (1..=COLS as i64).contains(&to) && self.book.width(self.sel.s, to as u32) == 0. {
                to += dc.signum();
            }
            if (1..=COLS as i64).contains(&to) {
                c = to;
            }
        }
        if dr == 0 {
            return (c as u32, r);
        }
        // Hidden rows as well.
        let gone = self.book.gone(self.sel.s);
        let from = if dr > 0 && gone.binary_search(&r).is_ok() { dr - 1 } else { dr };
        let n = i64::from(above(gone, r)) + from;
        (c as u32, nth(gone, n.clamp(0, i64::from(ROWS)) as u32).min(ROWS))
    }
    fn step(&mut self, dc: i64, dr: i64, more: bool) {
        if more {
            self.end = self.beside(self.end, dc, dr);
            self.follow = true;
        } else {
            let (c, r) = self.beside((self.sel.c, self.sel.r), dc, dr);
            self.select(Addr { c, r, ..self.sel });
        }
    }
    /// To the edge of the filled cells, as Ctrl and an arrow.
    fn jump(&mut self, dc: i64, dr: i64, more: bool) {
        let from = if more { self.end } else { (self.sel.c, self.sel.r) };
        let s = self.sel.s;
        let full = |st: &Self, p: (u32, u32)| !st.book.text(Addr { s, c: p.0, r: p.1 }).is_empty();
        let mut p = self.beside(from, dc, dr);
        let run = full(self, from) && full(self, p);
        let (w, h) = self.book.extent(s);
        for _ in 0..w.max(h) + 1 {
            let q = self.beside(p, dc, dr);
            let stop = if run { !full(self, q) } else { full(self, p) };
            if stop || q == p {
                break;
            }
            if q.0 > w + 1 || q.1 > h + 1 {
                break;
            }
            p = q;
        }
        if more {
            self.end = p;
            self.follow = true;
        } else {
            self.select(Addr { s, c: p.0, r: p.1 });
        }
    }

    // Typing in cells.

    pub fn begin(&mut self, first: Option<&str>, quick: bool) {
        if let Some((i, f)) = self.book.input(self.sel) {
            self.open(i, f);
            if let (Some(t), Some(e)) = (first, &mut self.edit) {
                (e.text, e.typed, e.sel, e.top) = (t.to_uppercase(), true, 0, 0);
            }
            return;
        }
        let text = first.map_or_else(|| self.book.bar(self.sel), String::from);
        self.note = None;
        self.end = (self.sel.c, self.sel.r);
        self.typing = Some(Typing {
            at: self.sel,
            caret: text.len(),
            text,
            quick,
            put: None,
            from: (0, 0),
            all: false,
            sel: 0,
            top: 0,
            shut: false,
        });
    }
    /// Stores what was typed. False when it is a formula that cannot be read; then typing goes on.
    pub fn commit(&mut self) -> bool {
        let Some(t) = &self.typing else { return true };
        let at = t.at;
        let text = if t.text.len() > 1 { tidy(&t.text) } else { t.text.clone() };
        let text = self.book.as_text(at, &text);
        if text.len() > 1
            && text.starts_with('=')
            && let Err(e) = parse(&text, &self.book, at.s)
        {
            self.note = Some(e);
            return false;
        }
        let same = text == self.book.bar(at);
        self.typing = None;
        self.note = None;
        if self.tab != at.s {
            self.tab = at.s;
            if let Some(p) = self.places.get(&self.book.tabs[at.s as usize].name) {
                (self.left, self.over) = (p.0, p.1);
            }
            self.show_tab = true;
        }
        if same {
            return true;
        }
        let new = if text.is_empty() { self.book.cleared(at) } else { Some(text.clone()) };
        self.book.apply(Step::Cells(vec![(at, new)]));
        self.book.looped = false;
        self.book.get(at);
        if text.starts_with('=') && self.book.looped {
            self.note = Some(format!("{} leads back to itself (circular reference), so it shows 0", name(at.c, at.r)));
        }
        true
    }
    fn cancel(&mut self) {
        if let Some(t) = self.typing.take() {
            self.tab = t.at.s;
            self.show_tab = true;
        }
        self.note = None;
    }
    /// True where a click on a cell should put its name into the formula.
    fn pointing(&self) -> bool {
        self.typing.as_ref().is_some_and(|t| {
            t.text.starts_with('=')
                && (t.put.as_ref().is_some_and(|p| p.end == t.caret)
                    || t.text[..t.caret]
                        .trim_end()
                        .ends_with(['=', '(', ',', '+', '-', '*', '/', '^', '&', '<', '>', ':', ';']))
        })
    }
    /// Writes a reference to the cells between `a` and `b` of the shown sheet into the formula.
    fn point_at(&mut self, a: (u32, u32), b: (u32, u32)) {
        let tab = self.tab;
        let sheet = quoted(&self.book.tabs[tab as usize].name);
        let Some(t) = &mut self.typing else { return };
        let r = Rng::new(tab, a, b);
        let mut s = if tab == t.at.s { String::new() } else { format!("{sheet}!") };
        s += &if r.w() == COLS as usize {
            format!("{}:{}", r.r0, r.r1)
        } else if r.h() == ROWS as usize {
            format!("{}:{}", crate::calc::letters(r.c0), crate::calc::letters(r.c1))
        } else if a == b {
            name(r.c0, r.r0)
        } else {
            format!("{}:{}", name(r.c0, r.r0), name(r.c1, r.r1))
        };
        let old = t.put.clone().filter(|p| p.end == t.caret).unwrap_or(t.caret..t.caret);
        t.text.replace_range(old.clone(), &s);
        t.caret = old.start + s.len();
        t.put = Some(old.start..t.caret);
        t.from = a;
        t.quick = false;
    }
    /// Puts a function from the list into the formula.
    fn take(&mut self, n: usize) {
        let Some(t) = &mut self.typing else { return };
        let Some(i) = suggest(t).get(n).copied() else { return };
        let f = FUNCS[i].0;
        let w = word(&t.text, t.caret);
        let s = if FUNCS[i].1.is_empty() { format!("{f}()") } else { format!("{f}(") };
        t.text.replace_range(w.clone(), &s);
        t.caret = w.start + s.len();
        (t.all, t.sel, t.top, t.put, t.quick) = (false, 0, 0, None, false);
    }

    // Mouse.

    pub fn click(&mut self, at: Point<Pixels>, count: usize, shift: bool) {
        let act = self.find(at);
        if self.start.is_some() && !self.aside {
            if act == Some(Act::Open) {
                self.start = None;
            }
            return;
        }
        (self.note, self.say) = (None, None);
        if self.menu.is_some() {
            match act {
                Some(Act::Menu(n)) => self.choose(n),
                Some(Act::None) => {}
                _ => self.menu = None,
            }
            return;
        }
        if self.sift.is_some() {
            match act {
                Some(Act::SiftLine(n)) => self.sift_line(n),
                Some(Act::SiftDo(d)) => self.sift_do(d),
                Some(Act::None) => {}
                _ => self.sift = None,
            }
            return;
        }
        match act {
            Some(Act::None) => return,
            Some(Act::AskLine(n)) => {
                if let Some(a) = &mut self.ask {
                    let end = a.lines[n].text.len();
                    (a.lines[n].caret, a.all) = (end, a.at != n || !a.on);
                    (a.at, a.on) = (n, true);
                }
                return;
            }
            Some(Act::AskDo(n)) => return self.answer(n),
            Some(Act::AskEnd) => {
                self.ask = None;
                return;
            }
            _ => {}
        }
        // Finding goes on beside the sheet; other questions end with a click elsewhere.
        match &mut self.ask {
            Some(a) if matches!(a.kind, Kinds::Find | Kinds::Replace) => a.on = false,
            _ => self.ask = None,
        }
        if let Some(Act::Pick(n)) = act {
            if let Some(e) = &mut self.edit {
                // A click always means this line, also when it equals the present value.
                e.sel = usize::MAX;
            }
            self.pick(n);
            return;
        }
        if let Some(Act::Func(n)) = act {
            self.take(n);
            return;
        }
        if self.edit.as_ref().is_some_and(|e| act == Some(Act::Edit(e.at, e.field))) {
            return;
        }
        if self.aside && act != Some(Act::Bar) {
            self.leave();
            return self.click_board(act.unwrap_or(Act::None));
        }
        if !self.aside {
            self.leave();
            self.going = None;
        }
        let (x, y) = self.local(at);
        if self.typing.is_some() && !self.aside {
            let cell = match act {
                Some(Act::Cell(s, c, r)) if s == self.tab => Some(((c, r), (c, r))),
                Some(Act::Edit(i, f)) => Some((view::place(i, f), view::place(i, f))),
                Some(Act::Head(c)) => Some(((c, 1), (c, ROWS))),
                Some(Act::Side(r)) => Some(((1, r), (COLS, r))),
                _ => None,
            };
            match (act, cell) {
                (Some(Act::Cell(s, c, r)), _) if self.typing.as_ref().is_some_and(|t| t.at == Addr { s, c, r }) => {
                    return;
                }
                (_, Some((a, b))) if self.pointing() => {
                    let from = self.typing.as_ref().map(|t| t.from).filter(|_| shift).unwrap_or(a);
                    self.point_at(from, b);
                    self.grab = Some(Grab::Refs);
                    return;
                }
                (Some(Act::Tab(t)), _) if self.typing.as_ref().is_some_and(|t| t.text.starts_with('=')) => {
                    self.keep_place();
                    self.go(t);
                    return;
                }
                (Some(Act::Text), _) => {
                    self.poke = Some((x, y));
                    return;
                }
                (Some(Act::Tall | Act::Wide | Act::Slide(_) | Act::Bar), _) => {}
                (Some(Act::Fx), _) => {
                    if let Some(t) = &mut self.typing {
                        (t.all, t.shut) = (!t.all, false);
                    }
                    return;
                }
                _ => {
                    if !self.commit() {
                        return;
                    }
                }
            }
        }
        match act {
            Some(Act::Edit(i, f)) => self.open(i, f),
            Some(Act::Cell(s, c, r)) => {
                let a = Addr { s, c, r };
                if shift && s == self.sel.s {
                    self.end = (c, r);
                } else {
                    self.select(a);
                }
                self.follow = false;
                if count == 2 {
                    self.begin(None, false);
                } else {
                    self.grab = Some(Grab::Cells);
                    if !shift && self.links(a) {
                        self.due = Some(Cmd::Follow);
                    }
                }
            }
            Some(Act::Sieve(c)) => {
                self.open_sift(c);
            }
            Some(Act::Head(c)) => {
                let from = if shift { self.sel.c } else { c };
                (self.sel, self.end) = (Addr { s: self.tab, c: from, r: 1 }, (c, ROWS));
            }
            Some(Act::Side(r)) => {
                let from = if shift { self.sel.r } else { r };
                (self.sel, self.end) = (Addr { s: self.tab, c: 1, r: from }, (COLS, r));
            }
            Some(Act::Edge(c)) if count == 2 => {
                let r = self.area();
                let many = r.h() == ROWS as usize && (r.c0..=r.c1).contains(&c);
                self.fit = if many { (r.c0..=r.c1.min(self.book.extent(self.tab).0)).collect() } else { vec![c] };
            }
            Some(Act::Edge(c)) => self.grab = Some(Grab::Edge(c, x, self.book.width(self.tab, c))),
            Some(Act::Fill) => self.grab = Some(Grab::Fill(self.area())),
            Some(Act::Tab(t)) if count == 2 && t == self.tab && !self.book.kept(t) => {
                self.at = (x, y);
                self.due = Some(Cmd::Rename(t));
            }
            Some(Act::Tab(t)) => self.go(t),
            Some(Act::AddTab) => {
                let t = self.keep_view(|s| s.book.add_tab(), None);
                self.go(t);
            }
            Some(Act::Slide(d)) => self.slide += f32::from(d) * 160.,
            Some(Act::Fx) => self.fx(),
            Some(Act::Text) => {
                self.begin(None, false);
                self.poke = Some((x, y));
            }
            Some(Act::Goto) => self.going = Some(String::new()),
            Some(Act::Bar) => {
                let y = y - self.rows_top();
                let (len, from) = view::bar(self.view, self.full, self.scroll);
                let hold = if (from..from + len).contains(&y) { y - from } else { len / 2. };
                self.grab = Some(Grab::Bar(hold));
                self.drag(at);
            }
            Some(Act::Tall) => {
                let y = y - grid::TOP;
                let (len, from) = view::bar(self.sheet_view.1, self.sheet_full.1, self.over);
                self.grab = Some(Grab::Tall(if (from..from + len).contains(&y) { y - from } else { len / 2. }));
                self.drag(at);
            }
            Some(Act::Wide) => {
                let x = x - grid::LEFT;
                let (len, from) = view::bar(self.sheet_view.0, self.sheet_full.0, self.left);
                self.grab = Some(Grab::Wide(if (from..from + len).contains(&x) { x - from } else { len / 2. }));
                self.drag(at);
            }
            _ => {}
        }
    }
    /// The mouse moved with its button held.
    pub fn drag(&mut self, at: Point<Pixels>) {
        let (x, y) = self.local(at);
        let under = match self.find(at) {
            Some(Act::Cell(s, c, r)) if s == self.tab => Some((c, r)),
            Some(Act::Edit(i, f)) if self.tab == self.book.ratio => Some(view::place(i, f)),
            Some(Act::Fill) => Some(self.end),
            _ => None,
        };
        let to = |hold: f32, at: f32, view: f32, full: f32| {
            let (len, _) = view::bar(view, full, 0.);
            (at - hold) / (view - len).max(1.) * (full - view)
        };
        match self.grab {
            Some(Grab::Cells) => {
                if let Some(p) = under {
                    self.end = p;
                }
            }
            Some(Grab::Refs) => {
                if let (Some(p), Some(from)) = (under, self.typing.as_ref().map(|t| t.from)) {
                    self.point_at(from, p);
                }
            }
            Some(Grab::Fill(r)) => {
                let Some((c, y)) = under else { return };
                let far = |v: u32, a: u32, b: u32| {
                    if v > b {
                        (v - b) as i64
                    } else if v < a {
                        v as i64 - a as i64
                    } else {
                        0
                    }
                };
                let (dc, dr) = (far(c, r.c0, r.c1), far(y, r.r0, r.r1));
                self.fill = match (dc, dr) {
                    (0, 0) => None,
                    _ if dr.abs() >= dc.abs() => Some(Rng { r0: r.r0.min(y), r1: r.r1.max(y), ..r }),
                    _ => Some(Rng { c0: r.c0.min(c), c1: r.c1.max(c), ..r }),
                };
            }
            Some(Grab::Edge(c, from, w)) => {
                let w = (w + x - from).clamp(20., 900.).round();
                self.book.tabs[self.tab as usize].widths.insert(c, w);
                self.book.tabs[self.tab as usize].wider.insert(c);
            }
            Some(Grab::Bar(hold)) => self.scroll = to(hold, y - self.rows_top(), self.view, self.full),
            Some(Grab::Tall(hold)) => self.over = to(hold, y - grid::TOP, self.sheet_view.1, self.sheet_full.1),
            Some(Grab::Wide(hold)) => self.left = to(hold, x - grid::LEFT, self.sheet_view.0, self.sheet_full.0),
            None => {}
        }
    }
    /// The mouse button was let go. True when something was held.
    pub fn drop(&mut self) -> bool {
        let held = self.grab.take();
        if let (Some(Grab::Fill(from)), Some(to)) = (held, self.fill.take()) {
            self.book.fill(from, to);
            self.sel = Addr { s: from.s, c: to.c0, r: to.r0 };
            self.end = (to.c1, to.r1);
        }
        // A click on an expiry of Sheet3 shows its list.
        if matches!(held, Some(Grab::Cells)) && self.end == (self.sel.c, self.sel.r) && self.due.is_none() {
            self.open_days();
        }
        held.is_some()
    }
    /// Where the sheet, or all containers, are scrolled to.
    fn scrolled(&mut self, of: u16) -> Option<(&mut f32, &mut f32)> {
        if of != self.tab {
            return None;
        }
        // Containers do not go sideways, so `left` of the sheets rests while they are shown.
        Some((&mut self.left, if self.tab == self.book.ratio { &mut self.scroll } else { &mut self.over }))
    }
    /// Scrolls by a turn of the wheel, on the way for a few frames when `smooth`.
    fn turn(&mut self, dx: f32, dy: f32, smooth: bool) {
        let of = if self.aside { self.book.ratio } else { self.tab };
        let ratio = of == self.book.ratio;
        let end = if ratio {
            (0., self.full - self.view)
        } else {
            (self.sheet_full.0 - self.sheet_view.0, self.sheet_full.1 - self.sheet_view.1)
        };
        let old = self.glide.filter(|g| g.of == of);
        let Some((x, y)) = self.scrolled(of) else { return };
        let at = (*x, *y);
        // Turns while it is still on its way add up.
        let from = old.filter(|g| g.last == at).map_or(at, |g| g.to);
        let to = (
            if ratio { at.0 } else { (from.0 - dx).clamp(0., end.0.max(0.)).round() },
            (from.1 - dy).clamp(0., end.1.max(0.)).round(),
        );
        if smooth {
            self.glide = Some(match old.filter(|g| g.last == at) {
                Some(mut g) => {
                    g.to = to;
                    g
                }
                None => Glide::new(of, at, to),
            });
        } else {
            (*x, *y) = to;
            self.glide = None;
        }
    }
    /// Moves on what the wheel has started; called once for each drawing.
    pub fn move_on(&mut self) {
        let Some(mut g) = self.glide.take() else { return };
        let Some((x, y)) = self.scrolled(g.of) else { return };
        if (*x, *y) != g.last {
            return;
        }
        let done = self.motion.glide(&mut g);
        if let Some((x, y)) = self.scrolled(g.of) {
            (*x, *y) = g.last;
        }
        self.glide = (!done).then_some(g);
    }
    pub fn wheel(&mut self, at: Point<Pixels>, dx: f32, dy: f32, smooth: bool) {
        let smooth = smooth && self.motion.on;
        let act = self.find(at);
        let by = if dy > 0. { -2 } else { 2 };
        if let Some(m) = &mut self.menu {
            if by < 0 || m.seen.get().1 > 0 {
                m.top = m.top.saturating_add_signed(by).min(m.items.len() - 1);
            }
            return;
        }
        if let Some(l) = &mut self.sift {
            l.wheel(by > 0);
            return;
        }
        match (act, &mut self.edit, &mut self.typing) {
            (Some(Act::None | Act::Pick(_)), Some(e), _) => {
                e.top = e.top.saturating_add_signed(by);
                return;
            }
            (Some(Act::None | Act::Func(_)), _, Some(t)) => {
                t.top = t.top.saturating_add_signed(by);
                return;
            }
            _ => {}
        }
        if matches!(act, Some(Act::Tab(_) | Act::AddTab | Act::Slide(_))) {
            self.slide -= dy + dx;
        } else {
            self.turn(dx, dy, smooth);
        }
    }

    // Keys.

    /// Next or previous box, going on into the next container.
    fn next_box(&mut self, at: usize, field: Field, back: bool) {
        if self.aside {
            // Those of one panel: the seven of the index, then two for each of its further ratios.
            let more = (2..self.book.blocks[at].qty.len() as u8).flat_map(|g| [Field::Qty(g, 0), Field::Qty(g, 1)]);
            let list: Vec<Field> = FIELDS[..7].iter().copied().chain(more).collect();
            let now = list.iter().position(|f| *f == field).unwrap_or(0);
            return self.open(at, list[(now + if back { list.len() - 1 } else { 1 }) % list.len()]);
        }
        let n = self.shown * FIELDS.len();
        let now = at * FIELDS.len() + FIELDS.iter().position(|f| *f == field).unwrap_or(0);
        let to = (now + if back { n - 1 } else { 1 }) % n;
        self.open(to / FIELDS.len(), FIELDS[to % FIELDS.len()]);
    }

    pub fn key(&mut self, e: &KeyDownEvent, paste: impl FnOnce() -> Option<String>) -> Option<String> {
        let k = &e.keystroke;
        if self.start.is_some() && !self.aside {
            if matches!(k.key.as_str(), "escape" | "enter") {
                self.start = None;
            }
            return None;
        }
        let m = &k.modifiers;
        let typed = if m.control || m.alt || m.platform {
            None
        } else {
            k.key_char
                .clone()
                .or((k.key == "space").then(|| " ".into()))
                .filter(|t| !t.is_empty() && !t.chars().any(char::is_control))
        };
        // The list of expiries gives way to any other key, so that a day can also be typed.
        let list = ["up", "down", "enter", "escape", "space"].contains(&k.key.as_str());
        if !list && !m.shift || typed.as_ref().is_some_and(|t| t != " ") {
            self.menu.take_if(|m| m.which == Which::Days);
        }
        if self.menu.is_some() {
            self.key_menu(&k.key);
            return None;
        }
        if self.sift.is_some() {
            self.key_sift(&k.key, typed);
            return None;
        }
        let shift_only = m.shift && !m.control && !m.alt;
        // With Shift the key may come as the sign it types.
        let key = match k.key.as_str() {
            "!" => "1",
            "@" => "2",
            "#" => "3",
            "$" => "4",
            "%" => "5",
            "^" => "6",
            "&" => "7",
            "~" => "`",
            "+" => "=",
            ":" => ";",
            "_" => "-",
            k => k,
        };
        // Windows then reports the sign without the Shift that made it.
        let shift = m.shift || key != k.key && key != "=";
        if self.ask.as_ref().is_some_and(|a| a.on) && !(m.control && matches!(key, "f" | "h" | "z" | "y")) {
            let typed =
                if m.control && key == "v" { paste().map(|t| t.replace(['\r', '\n', '\t'], " ")) } else { typed };
            self.key_ask(key, m.shift, m.control, typed);
            return None;
        }
        if self.aside {
            if self.edit.is_some() {
                self.key_box(&k.key, m.shift, if m.control && k.key == "v" { paste() } else { typed });
                return None;
            }
            (self.note, self.say) = (None, None);
            self.key_board(key, m.control, shift);
            return None;
        }
        if self.going.is_some() {
            self.key_goto(&k.key, typed);
            return None;
        }
        if self.edit.is_some() {
            self.key_box(&k.key, m.shift, if m.control && k.key == "v" { paste() } else { typed });
            return None;
        }
        if self.typing.is_some() {
            let typed =
                if m.control && k.key == "v" { paste().map(|t| t.replace(['\r', '\n', '\t'], " ")) } else { typed };
            self.key_cell(&k.key, m.shift, typed);
            return None;
        }
        (self.note, self.say) = (None, None);
        let cmd = match (key, m.control, m.alt, shift) {
            ("z", true, _, false) => Some(Cmd::Undo),
            ("y", true, ..) | ("z", true, _, true) => Some(Cmd::Redo),
            ("b", true, ..) => Some(Cmd::Bold),
            ("x", true, ..) => Some(Cmd::Cut),
            ("c" | "insert", true, ..) => Some(Cmd::Copy),
            ("v", true, _, shift) => Some(Cmd::Paste(if shift { Kind::Values } else { Kind::All })),
            ("insert", false, _, true) => Some(Cmd::Paste(Kind::All)),
            ("l", true, false, true) => Some(Cmd::Sieve),
            ("l", true, true, _) => Some(Cmd::Resift),
            ("f", true, ..) => Some(Cmd::Find),
            ("h", true, ..) => Some(Cmd::Replace),
            ("k", true, ..) => Some(Cmd::Link),
            ("`", true, _, false) => Some(Cmd::Formulas),
            ("`", true, _, true) => Some(Cmd::Code("General")),
            (n @ ("1" | "2" | "3" | "4" | "5" | "6"), true, _, true) => {
                let key = format!("Ctrl+Shift+{n}");
                crate::tools::CODES.iter().find(|c| c.2 == key).map(|c| Cmd::Code(c.1))
            }
            ("7", true, _, true) => Some(Cmd::Edge(crate::change::Frame::Out)),
            ("0", true, _, false) => Some(Cmd::Hide),
            ("=", _, true, _) => Some(Cmd::Sum("SUM")),
            ("f3", true, ..) => Some(Cmd::Names),
            ("f3", false, _, true) => Some(Cmd::Fx),
            ("f11", _, _, true) => Some(Cmd::NewTab),
            ("[", true, ..) => Some(Cmd::Sources),
            ("]", true, ..) => Some(Cmd::Users),
            ("=" | "-", true, ..) => {
                let r = self.area();
                match (r.h() == ROWS as usize, r.w() == COLS as usize) {
                    (true, false) => Some(Cmd::Cols(key == "=")),
                    (false, true) => Some(Cmd::Rows(key == "=")),
                    _ => {
                        self.note = Some("Choose whole rows or columns first: Shift+Space or Ctrl+Space".into());
                        return None;
                    }
                }
            }
            _ => None,
        };
        if let Some(c) = cmd {
            self.at = (self.sheet_view.0 * 0.4, grid::TOP);
            self.run(c, paste);
            return self.copied.take();
        }
        let page =
            (if self.tab == self.book.ratio { self.view / view::RH } else { self.sheet_view.1 / grid::RH }) as i64 - 1;
        match (k.key.as_str(), m.control) {
            ("escape", _) => (self.clip, self.ask) = (None, None),
            ("space", true) if self.tab != self.book.ratio => {
                let r = self.area();
                (self.sel, self.end) = (Addr { c: r.c0, r: 1, ..self.sel }, (r.c1, ROWS));
            }
            ("space", false) if shift_only && self.tab != self.book.ratio => {
                let r = self.area();
                (self.sel, self.end) = (Addr { c: 1, r: r.r0, ..self.sel }, (COLS, r.r1));
            }
            (";" | ":", true) => {
                // Today, or with Shift the time in India.
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
                let now = now.map_or(0, |d| d.as_secs() as i64) + 19800;
                let day = (now as f64) / 86400. + fmt::EPOCH as f64;
                let f = if shift { "hh:mm" } else { "dd-mm-yyyy" };
                let t = fmt::show(f, &V::Num(day)).unwrap_or_default();
                self.begin(Some(&t), true);
            }
            ("g", true) | ("f5", _) => self.going = Some(String::new()),
            ("s", true) => self.say = Some("Everything is saved as you go".into()),
            ("f10", _) if m.shift => {
                self.at = (self.sheet_view.0 * 0.4, grid::TOP);
                self.open_menu(Which::Cell, self.at);
            }
            ("left", true) => self.jump(-1, 0, m.shift),
            ("right", true) => self.jump(1, 0, m.shift),
            ("up", true) => self.jump(0, -1, m.shift),
            ("down", true) => self.jump(0, 1, m.shift),
            ("left", _) => self.step(-1, 0, m.shift),
            ("right", _) => self.step(1, 0, m.shift),
            ("up", _) => self.step(0, -1, m.shift),
            ("down", _) if m.alt && self.book.heading(self.sel).is_some() => {
                self.open_sift(self.sel.c);
            }
            ("down", _) if m.alt && self.open_days() => {}
            ("down", _) => self.step(0, 1, m.shift),
            ("pageup" | "pagedown", true) => {
                let n = self.book.tabs.len() as u16;
                self.go((self.tab + if k.key == "pageup" { n - 1 } else { 1 }) % n);
            }
            ("pageup", _) => self.step(0, -page.max(1), m.shift),
            ("pagedown", _) => self.step(0, page.max(1), m.shift),
            ("home", ctrl) if self.tab != self.book.ratio => {
                self.select(Addr { c: 1, r: if ctrl { 1 } else { self.sel.r }, ..self.sel });
            }
            ("end", true) if self.tab != self.book.ratio => {
                let (c, r) = self.book.extent(self.tab);
                self.select(Addr { c, r, ..self.sel });
            }
            ("tab", _) => self.step(if m.shift { -1 } else { 1 }, 0, false),
            ("enter", _) => self.step(0, if m.shift { -1 } else { 1 }, false),
            ("f2", _) => self.begin(None, false),
            ("f9", _) => self.book.changed(),
            ("delete" | "backspace", _) => self.clear(),
            ("d" | "r", true) => {
                let r = self.area();
                let from = if k.key == "d" { Rng { r1: r.r0, ..r } } else { Rng { c1: r.c0, ..r } };
                if from != r {
                    // Ctrl+D copies; it does not go on with a series.
                    let (cells, looks) = (self.book.copy(from), self.book.styles_of(self.book.used(from)));
                    let rows: Vec<u32> = (from.r0..=from.r1).collect();
                    self.book.paste_all(Some((from.c0, &rows)), Some(&cells), &looks, r);
                }
            }
            ("a", true) => {
                if self.tab != self.book.ratio {
                    let (c, r) = self.book.extent(self.tab);
                    (self.sel, self.end) = (Addr { s: self.tab, c: 1, r: 1 }, (c, r));
                }
            }
            _ => {
                if let Some(t) = typed {
                    self.begin(Some(&t), true);
                }
            }
        }
        None
    }

    /// Is this a cell made with HYPERLINK?
    pub fn links(&self, a: Addr) -> bool {
        self.book.text(a).get(..11).is_some_and(|t| t.eq_ignore_ascii_case("=HYPERLINK("))
    }
    /// Starts a formula with the list of all functions open.
    pub fn fx(&mut self) {
        if self.book.input(self.sel).is_some() {
            return;
        }
        let old = self.book.bar(self.sel);
        self.begin(if old.starts_with('=') { None } else { Some("=") }, false);
        if let Some(t) = &mut self.typing {
            t.all = true;
        }
    }
    /// Empties the chosen cells; those of the containers get their own formulas back.
    pub fn clear(&mut self) {
        let r = self.book.used(self.area());
        let mut list = vec![];
        for y in self.book.rows_of(&r) {
            for c in r.c0..=r.c1 {
                let a = Addr { s: r.s, c, r: y };
                let has = self.book.tabs[r.s as usize].edits.contains_key(&(c, y));
                if self.book.input(a).is_none() && (has || self.book.cleared(a).is_some()) {
                    list.push((a, self.book.cleared(a)));
                }
            }
        }
        if !list.is_empty() {
            self.book.apply(Step::Cells(list));
        }
    }
    /// Copies the chosen cells. What was cut stays until it is pasted, as in Excel.
    pub fn copy(&mut self, cut: bool) {
        let r = self.book.used(self.area());
        let line = |s: &mut Self, y: u32, f: fn(&mut Self, Addr) -> String| -> Vec<String> {
            (r.c0..=r.c1).map(|c| f(s, Addr { s: r.s, c, r: y })).collect()
        };
        let mut text = String::new();
        let mut values = vec![];
        // What is cut moves with its hidden rows; a copy is of what can be seen.
        let rows = if cut { (r.r0..=r.r1).collect() } else { self.book.rows_of(&r) };
        for y in rows.iter().copied() {
            let shown = line(self, y, |s, a| {
                let t = s.book.show(a, 30);
                // Text with tabs or several lines goes in quotes, as Excel writes and reads it.
                if t.contains(['\t', '\n']) { format!("\"{}\"", t.replace('"', "\"\"")) } else { t }
            });
            text += &shown.join("\t");
            text += "\r\n";
            values.push(line(self, y, |s, a| plain_value(&s.book.get(a))));
        }
        let text = text.trim_end_matches("\r\n").to_string();
        let whole = rows.len() == r.h();
        let parts: Vec<Rng> = if whole { vec![r] } else { rows.iter().map(|y| Rng { r0: *y, r1: *y, ..r }).collect() };
        self.clip = Some(Clip {
            text: text.clone(),
            from: r,
            cut,
            cells: parts.iter().flat_map(|r| self.book.copy(*r)).collect(),
            values,
            looks: parts.iter().flat_map(|r| self.book.styles_of(*r)).collect(),
            rows,
            version: self.book.version,
        });
        self.copied = Some(text);
    }
    pub fn paste(&mut self, kind: Kind, text: Option<String>) -> Result<(), String> {
        let to = self.area();
        let same = |t: &str| t.trim_end_matches(['\r', '\n']).replace("\r\n", "\n");
        // Copied here: bring the formulas, not only what they showed.
        let ours = self.clip.as_ref().filter(|c| text.as_ref().is_some_and(|t| same(t) == same(&c.text)));
        let (h, w) = match ours {
            None => {
                if matches!(kind, Kind::Links | Kind::Looks) {
                    return Err("Copy cells in this window first".into());
                }
                let Some(t) = text else { return Ok(()) };
                let cells = table(&t);
                self.book.paste(None, &cells, to);
                (cells.len(), cells.iter().map(Vec::len).max().unwrap_or(1))
            }
            Some(c) => {
                let from = c.from;
                let corner = Some((from.c0, &c.rows[..]));
                let lines = c.rows.len();
                match kind {
                    Kind::All if c.cut && c.version == self.book.version => {
                        let gone = |s| !self.book.gone(s).is_empty();
                        if gone(from.s) || gone(to.s) {
                            return Err("Clear the filter first: cut cells move together with hidden rows".into());
                        }
                        self.book.relocate(from, Addr { s: to.s, c: to.c0, r: to.r0 })?;
                        self.clip = None;
                    }
                    Kind::All => self.book.paste_all(corner, Some(&c.cells), &c.looks, to),
                    Kind::Values => self.book.paste_all(None, Some(&c.values), &[], to),
                    Kind::Looks => self.book.paste_all(None, None, &c.looks, to),
                    Kind::Links => {
                        let one = from.w() * from.h() == 1;
                        let link = |c: u32, r: u32| {
                            let cell = Rng::new(from.s, (c, r), (c, r));
                            format!("={}", self.book.written(cell, Some(to.s), one))
                        };
                        let cells: Vec<Vec<String>> =
                            c.rows.iter().map(|r| (from.c0..=from.c1).map(|c| link(c, *r)).collect()).collect();
                        self.book.paste_all(None, Some(&cells), &[], to);
                    }
                }
                (lines, from.w())
            }
        };
        self.sel = Addr { s: to.s, c: to.c0, r: to.r0 };
        let gone = self.book.gone(to.s);
        let last = nth(gone, above(gone, to.r0) + h.max(1) as u32 - 1);
        self.end = (to.c1.max(to.c0 + w.max(1) as u32 - 1).min(COLS), to.r1.max(last).min(ROWS));
        Ok(())
    }

    /// Goes to a cell, a range, a sheet or a name. With `make`, a new name is given to the chosen cells.
    pub fn go_to(&mut self, t: &str, make: bool) {
        let t = t.trim();
        if t.is_empty() {
            return;
        }
        let (tab, rest) =
            t.rsplit_once('!').map_or((None, t), |(s, r)| (self.book.tab(&s.trim_matches('\'').replace("''", "'")), r));
        if let Some(r) = self.book.named_range(t, self.tab) {
            self.visit(Addr { s: r.s, c: r.c0, r: r.r0 });
            self.end = (r.c1, r.r1);
        } else if let Some((a, b)) = range(rest).filter(|_| tab.is_some() || !t.contains('!')) {
            self.visit(Addr { s: tab.unwrap_or(self.tab), c: a.0, r: a.1 });
            self.end = b;
        } else if let Some(s) = self.book.tab(t) {
            self.go(s);
        } else if make && !t.contains('!') {
            let body = self.book.written(self.area(), None, true);
            match self.book.define(t, &body, self.sel.s) {
                Ok(()) => self.say = Some(format!("{t} now stands for {}", body.replace('$', ""))),
                Err(_) => self.note = Some(format!("There is no cell, sheet or name called {t}")),
            }
        } else {
            self.note = Some(format!("There is no cell or sheet called {t}"));
        }
    }

    /// The name box: a cell, a range, a sheet or a defined name to go to, or a new name.
    fn key_goto(&mut self, key: &str, typed: Option<String>) {
        let Some(t) = &mut self.going else { return };
        match key {
            "escape" => self.going = None,
            "backspace" => drop(t.pop()),
            "enter" | "tab" => {
                let t = self.going.take().unwrap_or_default();
                self.go_to(&t, true);
            }
            _ => t.extend(typed.unwrap_or_default().chars().take(40)),
        }
    }

    fn key_cell(&mut self, key: &str, shift: bool, typed: Option<String>) {
        let Some(t) = &mut self.typing else { return };
        let list = suggest(t).len();
        let left = |t: &Typing| t.text[..t.caret].chars().next_back().map_or(0, char::len_utf8);
        let right = |t: &Typing| t.text[t.caret..].chars().next().map_or(0, char::len_utf8);
        match key {
            "escape" if list > 0 => (t.shut, t.all) = (true, false),
            "escape" => self.cancel(),
            "up" | "down" if list > 0 => {
                t.sel = if key == "up" { t.sel.saturating_sub(1) } else { (t.sel + 1).min(list - 1) };
                t.top = t.top.clamp((t.sel + 1).saturating_sub(grid::LIST), t.sel);
            }
            "tab" if list > 0 => {
                let n = t.sel;
                self.take(n);
            }
            "enter" if t.all && list > 0 => {
                let n = t.sel;
                self.take(n);
            }
            "enter" | "tab" => {
                if self.commit() {
                    let d = if shift { -1 } else { 1 };
                    if key == "tab" { self.step(d, 0, false) } else { self.step(0, d, false) }
                }
            }
            "left" | "right" | "up" | "down" if t.quick && !t.text.starts_with('=') => {
                if self.commit() {
                    match key {
                        "left" => self.step(-1, 0, false),
                        "right" => self.step(1, 0, false),
                        "up" => self.step(0, -1, false),
                        _ => self.step(0, 1, false),
                    }
                }
            }
            "left" => t.caret -= left(t),
            "right" => t.caret += right(t),
            "home" | "up" => t.caret = 0,
            "end" | "down" => t.caret = t.text.len(),
            "backspace" => {
                let n = left(t);
                t.text.replace_range(t.caret - n..t.caret, "");
                t.caret -= n;
                (t.sel, t.top, t.shut, t.put) = (0, 0, false, None);
            }
            "delete" => {
                let n = right(t);
                t.text.replace_range(t.caret..t.caret + n, "");
                t.put = None;
            }
            "f4" => {
                // $ signs of the reference at the cursor: A1, $A$1, A$1, $A1.
                let (caret, home) = (t.caret, t.at.s);
                let at = refs(&self.book, &t.text, home)
                    .into_iter()
                    .map(|r| r.0)
                    .find(|r| (r.start..=r.end).contains(&caret));
                let Some(r) = at else { return };
                let old = t.text[r.clone()].to_string();
                let (sheet, cells) = old.rfind('!').map_or(("", old.as_str()), |i| old.split_at(i + 1));
                let new: Vec<String> = cells
                    .split(':')
                    .map(|c| {
                        let bare = c.replace('$', "").to_uppercase();
                        let n = bare.find(|c: char| c.is_ascii_digit()).unwrap_or(bare.len());
                        let (a, b) = bare.split_at(n);
                        match (c.starts_with('$'), c.get(1..).is_some_and(|c| c.contains('$'))) {
                            (false, false) => format!("${a}${b}"),
                            (true, true) => format!("{a}${b}"),
                            (false, true) => format!("${a}{b}"),
                            _ => bare.clone(),
                        }
                    })
                    .collect();
                let new = format!("{sheet}{}", new.join(":"));
                t.text.replace_range(r.clone(), &new);
                t.caret = r.start + new.len();
                t.put = None;
            }
            _ => {
                let Some(s) = typed else { return };
                if t.text.len() + s.len() > 8192 {
                    return;
                }
                t.text.insert_str(t.caret, &s);
                t.caret += s.len();
                (t.sel, t.top, t.shut, t.put, t.all) = (0, 0, false, None, false);
                self.note = None;
            }
        }
    }

    fn key_box(&mut self, key: &str, shift: bool, more: Option<String>) {
        let Some(ed) = &mut self.edit else { return };
        match key {
            "escape" => self.edit = None,
            "enter" => {
                let n = ed.sel;
                self.pick(n);
            }
            "tab" => {
                let (at, field, n) = (ed.at, ed.field, ed.sel);
                if self.pick(n) {
                    self.next_box(at, field, shift);
                }
            }
            "up" | "down" => {
                let typed = ed.typed.then_some(ed.text.as_str());
                let s = &self.book.blocks[ed.at];
                let len = s.offer(ed.field, typed, self.today, self.live).len();
                if len == 0 {
                    return;
                }
                ed.sel = if key == "up" { ed.sel.saturating_sub(1) } else { (ed.sel + 1).min(len - 1) };
                ed.top = ed.top.clamp((ed.sel + 1).saturating_sub(view::LIST), ed.sel);
                if !ed.typed {
                    // Show the line reached, so Enter takes what is seen.
                    ed.text = s.offer(ed.field, None, self.today, self.live)[ed.sel].label.clone();
                }
            }
            "backspace" | "delete" => {
                if ed.typed && key == "backspace" {
                    ed.text.pop();
                } else {
                    ed.text.clear();
                }
                (ed.typed, ed.sel, ed.top) = (true, 0, 0);
            }
            _ => {
                let Some(more) = more else { return };
                if !ed.typed {
                    ed.text.clear();
                }
                ed.text.extend(more.chars().filter(|c| !c.is_control()).flat_map(char::to_uppercase));
                ed.text = ed.text.chars().take(24).collect();
                (ed.typed, ed.sel, ed.top) = (true, 0, 0);
            }
        }
    }

    /// Text at the bottom right: what is selected.
    pub fn status(&mut self) -> String {
        if let Some(n) = self.note.as_ref().or(self.say.as_ref()) {
            return n.clone();
        }
        let r = self.area();
        if r.w() * r.h() == 1 {
            let v = self.book.show(self.sel, 40);
            let v: String = v.chars().take(40).collect();
            let v = if v.is_empty() { v } else { format!("{} = {v}", name(self.sel.c, self.sel.r)) };
            return match self.row_note() {
                Some(n) if v.is_empty() => n,
                Some(n) => format!("{n}    {v}"),
                None => v,
            };
        }
        if self.stats.is_none_or(|s| (s.0, s.1) != (r, self.book.version)) {
            let u = self.book.used(r);
            let list: Vec<Addr> = self
                .book
                .rows_of(&u)
                .into_iter()
                .flat_map(|y| (u.c0..=u.c1).map(move |c| Addr { s: u.s, c, r: y }))
                .take(400_000)
                .collect();
            self.book.calc(&list);
            let (mut n, mut all, mut sum) = (0., 0., 0.);
            for a in list {
                match self.book.value(a) {
                    V::Num(x) => (n, all, sum) = (n + 1., all + 1., sum + x),
                    V::Blank => {}
                    _ => all += 1.,
                }
            }
            self.stats = Some((r, self.book.version, [n, all, sum]));
        }
        let Some((_, _, [n, all, sum])) = self.stats else { return String::new() };
        if all == 0. {
            return String::new();
        }
        let f = |v: f64| fmt::general(fmt::round(v, 4), 14);
        if n == 0. {
            return format!("Count: {}", f(all));
        }
        format!("Average: {}    Count: {}    Sum: {}", f(sum / n), f(all), f(sum))
    }
}
