//! Toolbar, menus and the small question box, and what each of their commands does.
use crate::motion::Id;
use crate::{
    book::{SEEN, Step, WIDE},
    calc::{Addr, COLS, ROWS, Rng, V},
    change::{Frame, decimals, label},
    draw::{Al, Painter, St},
    flow::Kind as Way,
    fmt, grid,
    login::{self, Status},
    shape::{Look, Op},
    state::{Act, State},
    theme::HUES,
    view::bar,
};
use gpui::{Hsla, rgb};
use std::cell::Cell;

#[derive(Clone, PartialEq, Debug)]
pub enum Cmd {
    Undo,
    Redo,
    Bold,
    Side(char),
    Fill(Option<u32>),
    Ink(Option<u32>),
    Edge(Frame),
    Code(&'static str),
    AskCode,
    Dec(i32),
    Sum(&'static str),
    Fx,
    Cut,
    Copy,
    Paste(Kind),
    /// True inserts, false deletes.
    Rows(bool),
    Cols(bool),
    Empty,
    Plain,
    Sort(bool),
    /// Filter buttons on or off, all rows shown again, the filter applied anew, only the value of the chosen cell.
    Sieve,
    Unsift,
    Resift,
    Only,
    Find,
    Replace,
    /// Names: the list, the list to delete from, a new one, one deleted.
    Names,
    Forgets,
    Define,
    Forget(String),
    Go(Rng),
    Freeze(bool, bool),
    FreezeHere,
    Formulas,
    Hide,
    Unhide,
    Fit,
    Link,
    Follow,
    Rename(u16),
    DropTab(u16),
    CopyTab(u16),
    /// Sheet, and true for one place to the right.
    MoveTab(u16, bool),
    NewTab,
    Sources,
    Users,
    Shoonya(login::Ask),
    Details,
    Vps,
    /// The data feed: its address, connect anew; and the sample prices.
    Feed,
    Again,
    Sample,
    /// An expiry chosen in Sheet3, in days from 1970.
    Day(i64),
    /// A set of colours.
    Hue(usize),
    /// A line that only tells something.
    Nothing,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    All,
    Values,
    Links,
    Looks,
}

pub struct Item {
    pub text: String,
    pub hint: String,
    pub cmd: Cmd,
    pub on: bool,
    /// A line above it.
    pub line: bool,
    pub tick: bool,
    /// Drawn as a square of this colour.
    pub swatch: Option<u32>,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Which {
    Fill,
    Ink,
    Edge,
    Code,
    Sum,
    Insert,
    Data,
    Cell,
    Col,
    Row,
    Tab(u16),
    Names,
    Forgets,
    Places,
    Login,
    Feed,
    /// Expiries for a cell of Sheet3.
    Days,
    /// Sets of colours.
    Hues,
}
pub struct Menu {
    pub which: Which,
    pub at: (f32, f32),
    pub items: Vec<Item>,
    pub sel: Option<usize>,
    pub top: usize,
    /// Lines shown, and lines below them that did not fit; found while drawing.
    pub seen: Cell<(usize, usize)>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kinds {
    Find,
    Replace,
    Rename(u16),
    Define,
    Code,
    Link,
    Feed,
}
pub struct Line {
    pub name: &'static str,
    pub text: String,
    pub caret: usize,
}
pub struct Ask {
    pub kind: Kinds,
    pub lines: Vec<Line>,
    pub at: usize,
    /// The whole text is marked: the next key replaces it.
    pub all: bool,
    pub note: String,
    pub x: Option<f32>,
    /// Keys go to the box; after a click in the sheet they go there again.
    pub on: bool,
}
impl Ask {
    fn buttons(&self) -> &'static [&'static str] {
        match self.kind {
            Kinds::Find => &["Find next", "Find previous"],
            Kinds::Replace => &["Find next", "Replace", "Replace all"],
            Kinds::Rename(_) => &["Rename"],
            Kinds::Define => &["Save name"],
            Kinds::Code => &["Use format"],
            Kinds::Link => &["Add link"],
            Kinds::Feed => &["Connect"],
        }
    }
    fn title(&self) -> &'static str {
        match self.kind {
            Kinds::Find => "Find",
            Kinds::Replace => "Find and replace",
            Kinds::Rename(_) => "Rename sheet",
            Kinds::Define => "Name for cells",
            Kinds::Code => "Own number format",
            Kinds::Link => "Link",
            Kinds::Feed => "Data feed",
        }
    }
}

/// Number formats of the list: name, format, key.
pub const CODES: [(&str, &str, &str); 11] = [
    ("General", "General", "Ctrl+Shift+~"),
    ("Number", "0.00", ""),
    ("Thousands", "#,##0.00", "Ctrl+Shift+1"),
    ("Rupees", "\"\u{20b9} \"#,##0.00", "Ctrl+Shift+4"),
    ("Percent", "0.00%", "Ctrl+Shift+5"),
    ("Date", "dd-mmm-yy", "Ctrl+Shift+3"),
    ("Long date", "dddd, d mmmm yyyy", ""),
    ("Time", "hh:mm:ss AM/PM", "Ctrl+Shift+2"),
    ("Date and time", "dd-mm-yy hh:mm", ""),
    ("Scientific", "0.00E+00", "Ctrl+Shift+6"),
    ("Text", "@", ""),
];
/// Colours of the two colour lists: pale, clear and dark rows, then greys.
const PALE: [u32; 8] = [0xfff2cc, 0xfce4d6, 0xf8cbd0, 0xe4dfec, 0xdaeef3, 0xd9ead3, 0xebf1de, 0xf2f2f2];
const CLEAR: [u32; 8] = [0xffff00, 0xffc000, 0xff5050, 0xb18cd9, 0x5bb5d6, 0x57bb6b, 0xc4d79b, 0xbfbfbf];
const DARK: [u32; 8] = [0x7f6000, 0xc55a11, 0xb3341f, 0x403151, 0x1f55c4, 0x17733a, 0x4f6228, 0x595959];
const LAST: [u32; 8] = [0x000000, 0x262626, 0x7f7f7f, 0xa6a6a6, 0xd9d9d9, 0xffffff, 0xddd9c4, 0x215967];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tool {
    Undo,
    Redo,
    Bold,
    Fill,
    Ink,
    Edge,
    Side(char),
    Code,
    Less,
    More,
    Sum,
    Insert,
    Data,
}
/// Tools in their order with their width and what they are; a group ends where the last field is true.
const TOOLS: [(Tool, f32, &str, bool); 15] = [
    (Tool::Undo, 28., "Undo  Ctrl+Z", false),
    (Tool::Redo, 28., "Redo  Ctrl+Y", true),
    (Tool::Bold, 28., "Bold  Ctrl+B", false),
    (Tool::Fill, 38., "Cell colour", false),
    (Tool::Ink, 38., "Text colour", false),
    (Tool::Edge, 38., "Borders", true),
    (Tool::Side('l'), 28., "Align left", false),
    (Tool::Side('c'), 28., "Align centre", false),
    (Tool::Side('r'), 28., "Align right", true),
    (Tool::Code, 104., "Number format", false),
    (Tool::Less, 30., "Fewer decimals", false),
    (Tool::More, 34., "More decimals", true),
    (Tool::Sum, 40., "Sum and other totals  Alt+=", false),
    (Tool::Insert, 64., "Insert or delete rows, columns, sheets, links", false),
    (Tool::Data, 58., "Sort, find, names, freeze", false),
];
const GAP: f32 = 11.;
/// Tools that fit in `room`, whole groups only, and the width they take.
pub fn fits(room: f32) -> (usize, f32) {
    let (mut x, mut best) = (0., (0, 0.));
    for (i, t) in TOOLS.iter().enumerate() {
        x += t.1;
        let end = i + 1 == TOOLS.len();
        if (t.3 || end) && x <= room {
            best = (i + 1, x);
        }
        x += if t.3 { GAP } else { 0. };
    }
    best
}

pub(crate) fn arrow(p: &mut Painter, x: f32, y: f32, c: Hsla) {
    p.stroke([(x - 3., y - 1.5), (x, y + 1.5), (x + 3., y - 1.5)].into_iter().map(Some), 1.3, c);
}
/// Draws the first `n` tools into their strip of the title bar.
pub fn draw(p: &mut Painter, st: &mut State, n: usize, h: f32) {
    let t = p.t;
    st.tool_hits.clear();
    st.tool_at = p.o;
    let look = st.book.style(st.sel).unwrap_or_default();
    let code = st.book.code(st.sel);
    let open = st.menu.as_ref().map(|m| m.which);
    let mut x = 0.;
    for (i, (tool, w, _, end)) in TOOLS.iter().enumerate().take(n) {
        let r = [x, 4., *w, h - 8.];
        st.tool_hits.push((r, i));
        let live = match tool {
            Tool::Undo => st.book.can_go(false),
            Tool::Redo => st.book.can_go(true),
            _ => true,
        };
        let pressed = match tool {
            Tool::Bold => look.bold,
            Tool::Side(c) => look.side == Some(*c),
            _ => which(*tool).is_some_and(|m| open == Some(m)),
        };
        let k = if pressed {
            1.
        } else if st.tool_hot == Some(i) && live {
            0.7
        } else {
            0.
        };
        let k = st.motion.ease(Id::Tool(i), k, 0.035, 2.);
        if k > 0. {
            p.round(r[0], r[1], r[2], r[3], 4., t.raise.opacity(k));
        }
        let c = if live { t.text } else { t.dim.opacity(0.5) };
        let (m, y) = (x + w / 2., h / 2.);
        match tool {
            Tool::Undo | Tool::Redo => {
                let d = if *tool == Tool::Undo { 1. } else { -1. };
                let at = |a: f32, b: f32| Some((m + d * a, y + b));
                p.stroke([at(-3., -6.), at(-6.5, -2.5), at(-3., 1.)].into_iter(), 1.5, c);
                let bend = (0..=8).map(|k| (k as f32 / 8. - 0.5) * std::f32::consts::PI);
                let curve = bend.map(|a| at(2.5 + 3.8 * a.cos(), 1.3 + 3.8 * a.sin()));
                p.stroke([at(-6., -2.5)].into_iter().chain(curve).chain([at(-2., 5.1)]), 1.5, c);
            }
            Tool::Bold => drop(p.text("B", m, 0., h, St(15., 700, c), Al::C)),
            Tool::Fill => {
                let f = look.fill.map(|f| Hsla::from(rgb(f)));
                p.frame(x + 8., y - 7., 14., 14., 3., f.unwrap_or(t.well), t.mid);
                arrow(p, x + 29., y, t.mid);
            }
            Tool::Ink => {
                p.text("A", x + 15., -2., h, St(14.5, 700, c), Al::C);
                let i = look.ink.map_or(t.text, |f| Hsla::from(rgb(f)));
                p.round(x + 8., y + 6., 14., 3., 1., i);
                arrow(p, x + 29., y, t.mid);
            }
            Tool::Edge => {
                p.frame(x + 8., y - 7., 14., 14., 1., t.well, c);
                p.rect(x + 14.5, y - 7., 1., 14., t.dim);
                p.rect(x + 8., y - 0.5, 14., 1., t.dim);
                arrow(p, x + 29., y, t.mid);
            }
            Tool::Side(s) => {
                for (k, l) in [14f32, 9., 14., 9.].into_iter().enumerate() {
                    let left = match s {
                        'l' => m - 7.,
                        'c' => m - l / 2.,
                        _ => m + 7. - l,
                    };
                    p.rect(left.round(), (y - 6.5 + 4. * k as f32).round(), l, 1.5, c);
                }
            }
            Tool::Code => {
                let n = CODES.iter().find(|k| k.1.eq_ignore_ascii_case(&code)).map_or("Own format", |k| k.0);
                let n = if n == "Own format" && fmt::is_date(&code) { "Date" } else { n };
                p.text(n, x + 9., 0., h, St(13., 500, c), Al::L);
                arrow(p, x + w - 10., y, t.mid);
            }
            Tool::Less => drop(p.text(".0", m, 0., h, St(13., 600, c), Al::C)),
            Tool::More => drop(p.text(".00", m, 0., h, St(13., 600, c), Al::C)),
            Tool::Sum => {
                p.text("\u{3a3}", x + 15., 0., h, St(15., 600, c), Al::C);
                arrow(p, x + 30., y, t.mid);
            }
            Tool::Insert | Tool::Data => {
                let n = if *tool == Tool::Insert { "Insert" } else { "Data" };
                p.text(n, x + 9., 0., h, St(13., 500, c), Al::L);
                arrow(p, x + w - 10., y, t.mid);
            }
        }
        x += w;
        if *end {
            if i + 1 < n {
                p.rect(x + 5., 10., 1., h - 20., t.line);
            }
            x += GAP;
        }
    }
}
fn which(t: Tool) -> Option<Which> {
    Some(match t {
        Tool::Fill => Which::Fill,
        Tool::Ink => Which::Ink,
        Tool::Edge => Which::Edge,
        Tool::Code => Which::Code,
        Tool::Sum => Which::Sum,
        Tool::Insert => Which::Insert,
        Tool::Data => Which::Data,
        _ => return None,
    })
}
/// What the tool under the mouse is for, drawn under it.
pub fn tip(p: &mut Painter, st: &State, w: f32) {
    let t = p.t;
    let Some(i) = st.tool_hot.filter(|_| st.menu.is_none()) else { return };
    let Some((r, _)) = st.tool_hits.iter().find(|h| h.1 == i) else { return };
    let x = f32::from(st.tool_at.x - p.o.x) + r[0];
    let text = TOOLS[i].2;
    let tw = p.width(text, St(12.5, 500, t.text)) + 18.;
    let x = x.min(w - tw - 6.).max(4.);
    // It waits a moment, but goes along at once from tool to tool.
    let k = st.motion.open(Id::Tip, 0.25, 0.1);
    p.opening(k, -4., |p| {
        p.round(x + 1., 5., tw, 25., 4., gpui::black().opacity(0.3));
        p.frame(x, 3., tw, 25., 4., t.raise, t.line);
        p.text(text, x + 9., 3., 25., St(12.5, 500, t.text), Al::L);
    });
}

const ITEM: f32 = 26.;
const SWATCH: f32 = 25.;
/// Room for the sample of a set of colours.
const CHIPS: f32 = 72.;

struct Laid {
    all: [f32; 4],
    rows: Vec<(usize, [f32; 4])>,
    /// Lines that did not fit.
    more: usize,
}
fn lay(p: &Painter, m: &Menu, w: f32, h: f32) -> Laid {
    let t = p.t;
    let one = |i: &Item| {
        let hint = p.width(&i.hint, St(12.5, 400, t.dim));
        let more = if matches!(i.cmd, Cmd::Hue(_)) { CHIPS } else { 0. };
        p.width(&i.text, St(13.5, 500, t.text)) + more + if hint > 0. { hint + 28. } else { 0. }
    };
    let wide = m.items.iter().filter(|i| i.swatch.is_none()).map(one).fold(0f32, f32::max) + 44.;
    let wide = wide.max(if m.items.iter().any(|i| i.swatch.is_some()) { 8. * SWATCH + 16. } else { 150. }).min(w - 12.);
    let (mut y, mut x, mut rows, mut more) = (5., 0., vec![], 0);
    for (n, i) in m.items.iter().enumerate().skip(m.top) {
        if i.swatch.is_some() {
            if x == 0. {
                x = 8.;
                y += 4.;
            }
            rows.push((n, [x, y, SWATCH, SWATCH]));
            x += SWATCH;
            if x > 8. * SWATCH {
                (x, y) = (0., y + SWATCH - 4.);
            }
            continue;
        }
        if x > 0. {
            (x, y) = (0., y + SWATCH);
        }
        y += if i.line && n > m.top { 9. } else { 0. };
        if y + ITEM > h - 14. {
            more = m.items.len() - n;
            break;
        }
        rows.push((n, [4., y, wide - 8., ITEM]));
        y += ITEM;
    }
    let tall = y
        + if x > 0. { SWATCH + 6. } else { 5. }
        + if m.items.last().is_some_and(|i| i.swatch.is_some()) { 7. } else { 0. };
    let x = m.at.0.min(w - wide - 6.).max(4.);
    let y = m.at.1.min(h - tall - 6.).max(2.);
    rows.iter_mut().for_each(|r| (r.1[0], r.1[1]) = (r.1[0] + x, r.1[1] + y));
    Laid { all: [x, y, wide, tall], rows, more }
}
/// The open menu. Without `paint` only its place is given.
pub fn menu(p: &mut Painter, st: &State, w: f32, h: f32, paint: bool) -> Option<[f32; 4]> {
    let t = p.t;
    let m = st.menu.as_ref()?;
    let l = lay(p, m, w, h);
    m.seen.set((l.rows.len(), l.more));
    let r = l.all;
    if !paint {
        return Some(r);
    }
    let k = st.motion.open(Id::Menu(m.at.0.to_bits(), m.at.1.to_bits()), 0., 0.12);
    p.opening(k, -6., |p| {
        p.round(r[0] + 1., r[1] + 4., r[2], r[3], 7., gpui::black().opacity(0.35));
        p.frame(r[0], r[1], r[2], r[3], 7., t.pane, t.line);
        p.hit(r, Act::None);
        for (n, b) in &l.rows {
            let i = &m.items[*n];
            let hot = p.hit(*b, Act::Menu(*n)) && i.on;
            if let Some(c) = i.swatch {
                let on = hot || m.sel == Some(*n);
                p.frame(b[0] + 3., b[1] + 3., 19., 19., 3., rgb(c).into(), if on || i.tick { t.focus } else { t.line });
                if on || i.tick {
                    p.frame(b[0] + 1., b[1] + 1., 23., 23., 5., t.pane.opacity(0.), t.focus);
                }
                continue;
            }
            if i.line && *n > m.top {
                p.rect(b[0] + 6., b[1] - 5., b[2] - 12., 1., t.line);
            }
            if hot || m.sel == Some(*n) {
                p.round(b[0], b[1], b[2], b[3], 4., t.raise);
            }
            let c = match i.cmd {
                _ if i.on => t.text,
                // A heading, or a line that tells something.
                Cmd::Nothing => t.mid,
                _ => t.dim.opacity(0.6),
            };
            if i.tick {
                let (x, y) = (b[0] + 8., b[1] + ITEM / 2.);
                p.stroke([(x, y), (x + 3., y + 3.), (x + 8., y - 4.)].into_iter().map(Some), 1.6, t.focus);
            }
            // A set of colours shows some of its own: ground, first and second ratio, best value.
            let mut right = b[0] + b[2] - 10.;
            if let Cmd::Hue(h) = i.cmd {
                let own = crate::theme::Theme::get(h);
                right -= CHIPS;
                let four = [own.pane, own.ratio[0][0], own.ratio[1][0], own.lights[0][0]];
                p.round(right + 12., b[1] + 5., CHIPS - 12., ITEM - 10., 4., t.line);
                for (k, c) in four.into_iter().enumerate() {
                    p.rect(right + 14. + k as f32 * 14., b[1] + 7., 14., ITEM - 14., c);
                }
            }
            let hint = p.width(&i.hint, St(12.5, 400, t.dim)) + b[0] + b[2] - 10. - right;
            p.text(&i.hint, right, b[1], ITEM, St(12.5, 400, t.dim), Al::R);
            p.clip(b[0], b[1], b[2] - hint - 14., ITEM, |p| {
                p.text(&i.text, b[0] + 22., b[1], ITEM, St(13.5, 500, c), Al::L);
            });
        }
        if l.more > 0 || m.top > 0 {
            let (len, at) = bar(r[3] - 8., m.items.len() as f32 * ITEM, m.top as f32 * ITEM);
            p.round(r[0] + r[2] - 5., r[1] + 4. + at, 3., len, 1.5, t.dim);
        }
    });
    Some(r)
}

/// The question box. Without `paint` only its place is given.
pub fn ask(p: &mut Painter, st: &State, w: f32, h: f32, paint: bool) -> Option<[f32; 4]> {
    let t = p.t;
    let a = st.ask.as_ref()?;
    let wide = 372f32.min(w - 16.);
    let tall = 34. + a.lines.len() as f32 * 36. + 44.;
    let r = match a.x {
        Some(x) => [x.min(w - wide - 8.).max(8.), h - grid::TABS - tall - 6., wide, tall],
        None => [w - wide - 20., grid::BAR + 6., wide, tall],
    };
    if !paint {
        return Some(r);
    }
    let k = st.motion.open(Id::Ask, 0., 0.14);
    p.opening(k, if a.x.is_some() { 8. } else { -8. }, |p| {
        p.round(r[0] + 1., r[1] + 4., r[2], r[3], 8., gpui::black().opacity(0.35));
        p.frame(r[0], r[1], r[2], r[3], 8., t.pane, t.line);
        p.hit(r, Act::None);
        p.text(a.title(), r[0] + 14., r[1] + 4., 28., St(13.5, 700, t.text), Al::L);
        let x = [r[0] + r[2] - 34., r[1] + 5., 28., 26.];
        if p.hit(x, Act::AskEnd) {
            p.round(x[0], x[1], x[2], x[3], 4., t.raise);
        }
        let (cx, cy) = (x[0] + 14., x[1] + 13.);
        p.stroke([(cx - 4., cy - 4.), (cx + 4., cy + 4.)].into_iter().map(Some), 1.4, t.mid);
        p.stroke([(cx + 4., cy - 4.), (cx - 4., cy + 4.)].into_iter().map(Some), 1.4, t.mid);
        let left = 98.;
        for (n, l) in a.lines.iter().enumerate() {
            let y = r[1] + 34. + n as f32 * 36.;
            let on = a.on && a.at == n;
            p.text(l.name, r[0] + 14., y, 30., St(13., 500, t.mid), Al::L);
            let b = [r[0] + left, y, r[2] - left - 14., 30.];
            let hot = p.hit(b, Act::AskLine(n));
            p.frame(
                b[0],
                b[1],
                b[2],
                b[3],
                4.,
                t.well,
                if on {
                    t.focus
                } else if hot {
                    t.mid
                } else {
                    t.line
                },
            );
            let style = St(13.5, 500, t.text);
            let to = p.width(&l.text[..l.caret], style);
            let off = (to + 18. - b[2]).max(0.);
            p.clip(b[0] + 2., b[1], b[2] - 4., b[3], |p| {
                if on && a.all && !l.text.is_empty() {
                    let tw = p.width(&l.text, style);
                    p.rect(b[0] + 7. - off, b[1] + 6., tw + 2., 18., t.raise);
                }
                p.text(&l.text, b[0] + 8. - off, b[1], b[3], style, Al::L);
                if on {
                    p.rect(b[0] + 8. + to - off, b[1] + 7., 1.5, 16., t.focus);
                }
            });
        }
        let y = r[1] + r[3] - 40.;
        let mut x = r[0] + r[2] - 14.;
        for (n, name) in a.buttons().iter().enumerate().rev() {
            let bw = p.width(name, St(13., 600, t.text)) + 24.;
            x -= bw;
            let b = [x, y, bw, 28.];
            let hot = p.hit(b, Act::AskDo(n));
            let (bg, ink) = if n == 0 {
                (t.focus.opacity(if hot { 1. } else { 0.88 }), t.pane)
            } else {
                (if hot { t.raise } else { t.pane }, t.text)
            };
            p.frame(b[0], b[1], b[2], b[3], 4., bg, if n == 0 { bg } else { t.line });
            p.text(name, x + bw / 2., y, 28., St(13., 600, ink), Al::C);
            x -= 8.;
        }
        p.clip(r[0] + 14., y, x - r[0] - 14., 28., |p| {
            p.text(&a.note, r[0] + 14., y, 28., St(12.5, 500, t.mid), Al::L);
        });
    });
    Some(r)
}

pub(crate) fn item(text: impl Into<String>, hint: &str, cmd: Cmd) -> Item {
    Item { text: text.into(), hint: hint.into(), cmd, on: true, line: false, tick: false, swatch: None }
}
impl Item {
    pub(crate) fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }
    pub(crate) fn line(mut self) -> Self {
        self.line = true;
        self
    }
    pub(crate) fn tick(mut self, tick: bool) -> Self {
        self.tick = tick;
        self
    }
}
fn many(n: usize, one: &str) -> String {
    if n == 1 { one.into() } else { format!("{n} {one}s") }
}

impl State {
    /// A click on a tool: some act at once, others open their list under them.
    pub fn tool(&mut self, i: usize) {
        self.note = None;
        self.say = None;
        let old = self.menu.take().map(|m| m.which);
        let Some((tool, ..)) = TOOLS.get(i) else { return };
        if !self.settle() {
            return;
        }
        if let Some(m) = which(*tool) {
            if old != Some(m) {
                let x = self.tool_hits.iter().find(|h| h.1 == i).map_or(0., |h| h.0[0]);
                self.open_menu(m, (x + f32::from(self.tool_at.x - self.bounds.origin.x), 2.));
            }
            return;
        }
        self.due = Some(match tool {
            Tool::Undo => Cmd::Undo,
            Tool::Redo => Cmd::Redo,
            Tool::Bold => Cmd::Bold,
            Tool::Side(c) => Cmd::Side(*c),
            Tool::Less => Cmd::Dec(-1),
            _ => Cmd::Dec(1),
        });
    }
    /// The right button: a menu for what is under the mouse.
    pub fn right(&mut self, at: gpui::Point<gpui::Pixels>) {
        let act = self.find(at);
        let p = self.local(at);
        self.menu = None;
        self.note = None;
        self.say = None;
        if matches!(act, Some(Act::None | Act::AskLine(_) | Act::AskDo(_) | Act::AskEnd)) || !self.settle() {
            return;
        }
        let area = self.area();
        let which = match act {
            Some(Act::Cell(s, c, r)) => {
                if !crate::change::inside_rng(&area, Addr { s, c, r }) {
                    self.select(Addr { s, c, r });
                    self.follow = false;
                }
                Which::Cell
            }
            Some(Act::Edit(i, f)) => {
                let (c, r) = crate::view::place(i, f);
                self.select(Addr { s: self.book.ratio, c, r });
                Which::Cell
            }
            Some(Act::Fill) => Which::Cell,
            Some(Act::Head(c)) => {
                if area.h() != ROWS as usize || !(area.c0..=area.c1).contains(&c) {
                    (self.sel, self.end) = (Addr { s: self.tab, c, r: 1 }, (c, ROWS));
                }
                Which::Col
            }
            Some(Act::Side(r)) => {
                if area.w() != COLS as usize || !(area.r0..=area.r1).contains(&r) {
                    (self.sel, self.end) = (Addr { s: self.tab, c: 1, r }, (COLS, r));
                }
                Which::Row
            }
            Some(Act::Tab(t)) => {
                self.go(t);
                Which::Tab(t)
            }
            _ => return,
        };
        self.open_menu(which, p);
    }
    pub fn open_menu(&mut self, which: Which, at: (f32, f32)) {
        let items = self.items(which);
        if !items.is_empty() {
            self.menu = Some(Menu { which, at, items, sel: None, top: 0, seen: Cell::default() });
            self.sift = None;
        }
    }
    fn items(&mut self, which: Which) -> Vec<Item> {
        let r = self.area();
        let kept = self.book.kept(r.s);
        let look = self.book.style(self.sel).unwrap_or_default();
        let grid = self.tab != self.book.ratio;
        let has = self.clip.is_some();
        let (rows, cols) = (r.h(), r.w());
        let (all_rows, all_cols) = (rows == ROWS as usize, cols == COLS as usize);
        let edit = |s: &Self| {
            vec![
                item("Cut", "Ctrl+X", Cmd::Cut),
                item("Copy", "Ctrl+C", Cmd::Copy),
                item("Paste", "Ctrl+V", Cmd::Paste(Kind::All)),
                item("Paste values only", "Ctrl+Shift+V", Cmd::Paste(Kind::Values)).on(has),
                item("Paste as link", "", Cmd::Paste(Kind::Links)).on(has),
                item("Paste formats only", "", Cmd::Paste(Kind::Looks)).on(has && s.tab != s.book.ratio),
            ]
        };
        let row_items = || {
            [
                item(format!("Insert {} above", many(rows, "row")), "", Cmd::Rows(true)).on(!kept && !all_rows),
                item(format!("Delete {}", many(rows, "row")), "", Cmd::Rows(false)).on(!kept && !all_rows),
            ]
        };
        let col_items = || {
            [
                item(format!("Insert {} at the left", many(cols, "column")), "", Cmd::Cols(true))
                    .on(!kept && !all_cols),
                item(format!("Delete {}", many(cols, "column")), "", Cmd::Cols(false)).on(!kept && !all_cols),
            ]
        };
        let sort = !self.book.tabs[r.s as usize].built;
        match which {
            Which::Fill | Which::Ink => {
                let fill = which == Which::Fill;
                let now = if fill { look.fill } else { look.ink };
                let make = |c: Option<u32>| if fill { Cmd::Fill(c) } else { Cmd::Ink(c) };
                let mut v =
                    vec![item(if fill { "No colour" } else { "Automatic" }, "", make(None)).tick(now.is_none())];
                for c in PALE.iter().chain(&CLEAR).chain(&DARK).chain(&LAST) {
                    let mut i = item("", "", make(Some(*c))).tick(now == Some(*c));
                    i.swatch = Some(*c);
                    v.push(i);
                }
                v
            }
            Which::Edge => vec![
                item("All borders", "", Cmd::Edge(Frame::All)),
                item("Outside border", "Ctrl+Shift+7", Cmd::Edge(Frame::Out)),
                item("Top border", "", Cmd::Edge(Frame::Top)),
                item("Bottom border", "", Cmd::Edge(Frame::Bottom)),
                item("No border", "", Cmd::Edge(Frame::None)).line(),
            ],
            Which::Code => {
                let now = self.book.code(self.sel);
                let sel = self.sel;
                let mut v: Vec<Item> = CODES
                    .iter()
                    .map(|c| {
                        let sample = if c.1 == "@" { String::new() } else { self.book.sample_of(sel, c.1) };
                        item(c.0, &sample, Cmd::Code(c.1)).tick(now.eq_ignore_ascii_case(c.1))
                    })
                    .collect();
                let own = !v.iter().any(|i| i.tick);
                v.push(item("Own format...", if own { &now } else { "" }, Cmd::AskCode).line().tick(own));
                v
            }
            Which::Sum => {
                let mut v: Vec<Item> = [
                    ("Sum", "Alt+=", "SUM"),
                    ("Average", "", "AVERAGE"),
                    ("Count numbers", "", "COUNT"),
                    ("Highest", "", "MAX"),
                    ("Lowest", "", "MIN"),
                ]
                .map(|(n, k, f)| item(n, k, Cmd::Sum(f)))
                .into();
                v.push(item("All functions...", "Shift+F3", Cmd::Fx).line());
                v
            }
            Which::Insert => {
                let mut v: Vec<Item> = row_items().into();
                let [a, b] = col_items();
                v.extend([a.line(), b]);
                v.push(item("New sheet", "Shift+F11", Cmd::NewTab).line());
                v.push(item("Link...", "Ctrl+K", Cmd::Link));
                v
            }
            Which::Data => {
                let f = self.book.tabs[self.tab as usize].frozen;
                // Is there a filter, and does it hide by some rule?
                let sieve = self.book.tabs[self.tab as usize].sieve.as_ref().map(|x| !x.rules.is_empty());
                vec![
                    item("Sort: lowest first", "", Cmd::Sort(false)).on(sort),
                    item("Sort: highest first", "", Cmd::Sort(true)).on(sort),
                    item("Filter", "Ctrl+Shift+L", Cmd::Sieve).line().on(sort).tick(sieve.is_some()),
                    item("Clear filter, show all rows", "", Cmd::Unsift).on(sieve == Some(true)),
                    item("Apply filter again", "Ctrl+Alt+L", Cmd::Resift).on(sieve == Some(true)),
                    item("Find...", "Ctrl+F", Cmd::Find).line(),
                    item("Find and replace...", "Ctrl+H", Cmd::Replace),
                    item("Names...", "Ctrl+F3", Cmd::Names),
                    item("Keep rows above and columns left in view", "", Cmd::FreezeHere).line().on(grid),
                    item("Keep the top row in view", "", Cmd::Freeze(false, true)).on(grid).tick(f == (0, 1)),
                    item("Keep the first column in view", "", Cmd::Freeze(true, false)).on(grid).tick(f == (1, 0)),
                    item("Scroll everything again", "", Cmd::Freeze(false, false)).on(grid && f != (0, 0)),
                    item("Show formulas in cells", "Ctrl+`", Cmd::Formulas).line().on(grid).tick(self.formulas),
                ]
            }
            Which::Cell => {
                let mut v = edit(self);
                if grid {
                    let [a, b] = row_items();
                    v.extend([a.line(), b]);
                    v.extend(col_items());
                }
                v.push(item("Clear contents", "Delete", Cmd::Empty).line());
                v.push(item("Clear formats", "", Cmd::Plain));
                if grid {
                    v.push(item("Sort: lowest first", "", Cmd::Sort(false)).line().on(sort));
                    v.push(item("Sort: highest first", "", Cmd::Sort(true)).on(sort));
                    v.push(item("Filter: only this value", "", Cmd::Only).on(sort));
                }
                v.push(item("Give these cells a name...", "", Cmd::Define).line());
                v.push(item("Link...", "Ctrl+K", Cmd::Link).on(self.book.input(self.sel).is_none()));
                let f = self.book.text(self.sel).starts_with('=');
                v.push(item("Cells this formula uses", "Ctrl+[", Cmd::Sources).line().on(f));
                v.push(item("Cells that use this one", "Ctrl+]", Cmd::Users));
                v
            }
            Which::Col => {
                let mut v = edit(self);
                let [a, b] = col_items();
                v.extend([a.line(), b]);
                v.push(item("Clear contents", "Delete", Cmd::Empty));
                v.push(item("Width to fit", "", Cmd::Fit).line());
                v.push(item("Hide", "Ctrl+0", Cmd::Hide));
                v.push(item("Show hidden columns", "", Cmd::Unhide));
                v
            }
            Which::Row => {
                let mut v = edit(self);
                let [a, b] = row_items();
                v.extend([a.line(), b]);
                v.push(item("Clear contents", "Delete", Cmd::Empty));
                v
            }
            Which::Tab(i) => {
                let kept = self.book.kept(i);
                vec![
                    item("Rename...", "", Cmd::Rename(i)).on(!kept),
                    item("Make a copy", "", Cmd::CopyTab(i)),
                    item("Delete", "", Cmd::DropTab(i)).on(!kept),
                    item("Move left", "", Cmd::MoveTab(i, false)).line().on(i > 0),
                    item("Move right", "", Cmd::MoveTab(i, true)).on(i as usize + 1 < self.book.tabs.len()),
                    item("New sheet", "Shift+F11", Cmd::NewTab).line(),
                ]
            }
            Which::Names => {
                let mut v = vec![item("New name for these cells...", "", Cmd::Define)];
                let list: Vec<(String, String)> = self.book.names().map(|n| (n.0.into(), n.1.into())).collect();
                if !list.is_empty() {
                    v.push(item("Delete a name...", "", Cmd::Forgets));
                }
                for (i, (n, f)) in list.into_iter().enumerate() {
                    let to = self.book.named_range(&n, self.tab);
                    let short: String = f.chars().take(40).collect();
                    let mut it = item(n, &short, to.map_or(Cmd::Names, Cmd::Go)).on(to.is_some());
                    it.line = i == 0;
                    v.push(it);
                }
                v
            }
            Which::Forgets => self
                .book
                .names()
                .map(|n| {
                    item(format!("Delete {}", n.0), &n.1.chars().take(40).collect::<String>(), Cmd::Forget(n.0.into()))
                })
                .collect(),
            Which::Places => vec![],
            Which::Days => self.day_items(),
            Which::Hues => {
                let now = self.hue;
                let mut v = vec![];
                for (light, head) in [(false, "Dark: for evening or a dim room"), (true, "Light: for a bright room")] {
                    let first = item(head, "", Cmd::Nothing).on(false);
                    v.push(if light { first.line() } else { first });
                    let list = HUES.iter().enumerate().filter(|h| h.1.light == light);
                    v.extend(list.map(|(n, h)| item(h.name, h.note, Cmd::Hue(n)).tick(n == now)));
                }
                v
            }
            Which::Feed => {
                use crate::feed::Status::*;
                let s = self.feed_status();
                let now = match &s {
                    None => "No data feed yet",
                    Busy => "Connecting to your data feed...",
                    On => "Connected to your data feed",
                    Off(_) => "Data feed: not connected",
                };
                vec![
                    item(now, "", Cmd::Nothing).on(false),
                    item("Address of your data feed...", "", Cmd::Feed).line(),
                    item("Connect again", "", Cmd::Again).on(s != None),
                    item("Sample prices", "", Cmd::Sample).tick(self.book.sample && s == None).on(s == None).line(),
                ]
            }
            Which::Login => {
                let own = |a| Cmd::Shoonya(a);
                let mut v = match &self.login {
                    Status::On(user) => vec![
                        item(format!("Logged in as {user}"), "", Cmd::Nothing).on(false),
                        item("Log out", "", own(login::Ask::Logout)).line(),
                    ],
                    Status::Busy => vec![item("Logging in...", "", Cmd::Nothing).on(false)],
                    s => {
                        let can = !matches!(s, Status::Empty(_));
                        vec![
                            item("Log in now", "", own(login::Ask::Login)).on(can),
                            item("Log in by hand on Shoonya's page", "", own(login::Ask::ByHand)).on(can),
                        ]
                    }
                };
                v.push(item("Login details (.env)", "Notepad", Cmd::Details).line());
                v.push(item("Set up the VPS", "Notepad", Cmd::Vps));
                v
            }
        }
    }
    /// News from the login. What the user has to know goes to the bottom line.
    pub fn login_news(&mut self, s: Status) {
        match &s {
            Status::Bad(w) | Status::Away(w) => self.note = Some(w.clone()),
            Status::On(_) if self.login != s => {
                self.note = None;
                self.say = Some("Logged in to Shoonya".into());
            }
            _ => {}
        }
        self.login = s;
        if let Some(m) = self.menu.take_if(|m| m.which == Which::Login) {
            self.open_menu(Which::Login, m.at);
        }
    }
    /// A line of the open menu was chosen.
    pub fn choose(&mut self, n: usize) {
        let Some(m) = &self.menu else { return };
        let Some(i) = m.items.get(n).filter(|i| i.on) else { return };
        self.due = Some(i.cmd.clone());
        self.at = m.at;
        // The list of colours stays open, to try one after the other.
        if let Cmd::Hue(h) = i.cmd {
            if let Some(m) = &mut self.menu {
                m.items.iter_mut().for_each(|i| i.tick = i.cmd == Cmd::Hue(h));
            }
            return;
        }
        self.menu = None;
    }
    pub fn key_menu(&mut self, key: &str) {
        let Some(m) = &mut self.menu else { return };
        let n = m.items.len() as i64;
        let now = m.sel;
        let swatch = |i: usize| m.items[i].swatch.is_some();
        let by = match key {
            "escape" => return self.menu = None,
            "enter" | "space" => {
                if let Some(s) = now {
                    self.choose(s);
                }
                return;
            }
            "left" if now.is_some_and(swatch) => -1,
            "right" if now.is_some_and(swatch) => 1,
            "up" => {
                if now.is_some_and(|s| s > 8 && swatch(s)) {
                    -8
                } else {
                    -1
                }
            }
            "down" => {
                if now.is_some_and(|s| swatch(s) && s + 8 < n as usize) {
                    8
                } else {
                    1
                }
            }
            _ => return,
        };
        let mut to = now.map_or(if by < 0 { n } else { -1 }, |s| s as i64);
        for _ in 0..n {
            to = (to + by).rem_euclid(n);
            if m.items[to as usize].on {
                break;
            }
        }
        m.sel = Some(to as usize);
        if !m.items.iter().any(|i| i.swatch.is_some()) {
            m.top = m.top.min(to as usize).max((to as usize + 1).saturating_sub(m.seen.get().0.max(1)));
        }
    }

    fn open_ask(&mut self, kind: Kinds, lines: Vec<(&'static str, String)>, x: Option<f32>) {
        let lines = lines.into_iter().map(|(name, text)| Line { name, caret: text.len(), text }).collect::<Vec<_>>();
        self.ask = Some(Ask { kind, lines, at: 0, all: true, note: String::new(), x, on: true });
    }
    pub fn key_ask(&mut self, key: &str, shift: bool, ctrl: bool, typed: Option<String>) {
        let Some(a) = &mut self.ask else { return };
        let count = a.lines.len();
        let l = &mut a.lines[a.at];
        let left = l.text[..l.caret].chars().next_back().map_or(0, char::len_utf8);
        let right = l.text[l.caret..].chars().next().map_or(0, char::len_utf8);
        let all = std::mem::take(&mut a.all);
        match key {
            "escape" => self.ask = None,
            "enter" => {
                let back = shift && a.kind == Kinds::Find;
                self.answer(usize::from(back));
            }
            "tab" => {
                a.at = (a.at + if shift { count - 1 } else { 1 }) % count;
                let l = &mut a.lines[a.at];
                (l.caret, a.all) = (l.text.len(), true);
            }
            "a" if ctrl => (l.caret, a.all) = (l.text.len(), true),
            "left" => l.caret -= left,
            "right" => l.caret += right,
            "home" => l.caret = 0,
            "end" => l.caret = l.text.len(),
            "backspace" | "delete" if all => (l.text, l.caret) = (String::new(), 0),
            "backspace" => {
                l.text.replace_range(l.caret - left..l.caret, "");
                l.caret -= left;
            }
            "delete" => l.text.replace_range(l.caret..l.caret + right, ""),
            _ => {
                let Some(t) = typed else {
                    a.all = all;
                    return;
                };
                if all {
                    (l.text, l.caret) = (String::new(), 0);
                }
                if l.text.len() + t.len() < 4000 {
                    l.text.insert_str(l.caret, &t);
                    l.caret += t.len();
                }
                a.note.clear();
            }
        }
    }
    /// A button of the question box.
    pub fn answer(&mut self, button: usize) {
        let Some(a) = &self.ask else { return };
        let kind = a.kind;
        let t: Vec<String> = a.lines.iter().map(|l| l.text.clone()).collect();
        let done = match kind {
            Kinds::Find => {
                self.find_next(&t[0], button == 1);
                return;
            }
            Kinds::Replace => {
                let (sel, r) = (self.sel, self.area());
                match button {
                    1 => {
                        let n = self.book.replace(&t[0], &t[1], Some(vec![sel]), sel.s);
                        self.find_next(&t[0], false);
                        if let Some(a) = self.ask.as_mut().filter(|_| n == 1) {
                            a.note = "Replaced".into();
                        }
                    }
                    2 => {
                        let list = (r.w() * r.h() > 1).then(|| {
                            let u = self.book.used(r);
                            (u.r0..=u.r1).flat_map(|y| (u.c0..=u.c1).map(move |c| Addr { s: u.s, c, r: y })).collect()
                        });
                        let n = self.book.replace(&t[0], &t[1], list, sel.s);
                        if let Some(a) = &mut self.ask {
                            a.note = if n == 0 {
                                "Nothing to replace".into()
                            } else {
                                format!("{n} cell{} changed", if n == 1 { "" } else { "s" })
                            };
                        }
                    }
                    _ => self.find_next(&t[0], false),
                }
                return;
            }
            Kinds::Rename(i) => {
                let Some(from) = self.book.tabs.get(i as usize).map(|t| t.name.clone()) else { return };
                let to = t[0].trim().to_string();
                if from == to { Ok(()) } else { self.shape(Op::Rename { from, to }) }
            }
            Kinds::Define => self.book.define(&t[0], &t[1], self.sel.s).map(|()| {
                self.say = Some(format!("{} can be used in formulas now", t[0].trim()));
            }),
            Kinds::Code => {
                let c = t[0].trim();
                if !c.is_empty() {
                    self.put_look(Look { code: Some(c.into()), ..Default::default() });
                }
                Ok(())
            }
            Kinds::Feed => match &self.home {
                Some(dir) => crate::feed::set_address(dir, &t[0]).map(|()| {
                    self.feed = Some(crate::feed::Ask::Again);
                    self.say = Some(
                        if t[0].trim().is_empty() { "No data feed" } else { "Connecting to your data feed" }.into(),
                    );
                }),
                None => Err("The data feed is off with --fresh".into()),
            },
            Kinds::Link => {
                let (to, text) = (t[0].trim(), t[1].trim());
                let q = |t: &str| t.replace('"', "\"\"");
                if to.is_empty() {
                    Err("Type an address, or a place such as #Sheet1!A1".into())
                } else {
                    let f = if text.is_empty() || text == to {
                        format!("=HYPERLINK(\"{}\")", q(to))
                    } else {
                        format!("=HYPERLINK(\"{}\",\"{}\")", q(to), q(text))
                    };
                    self.book.apply(Step::Cells(vec![(self.sel, Some(f))]));
                    Ok(())
                }
            }
        };
        match done {
            Ok(()) => self.ask = None,
            Err(e) => self.note = Some(e),
        }
    }
    fn find_next(&mut self, what: &str, back: bool) {
        let (ratio, shown) = (self.book.ratio, self.shown as u32);
        // In RATIO only what the containers show.
        let seen = |a: &Addr| {
            let k = a.c.wrapping_sub(SEEN);
            a.s != ratio || a.c >= SEEN && k % WIDE < 7 && k / WIDE < shown && a.r >= 3
        };
        let from = Addr { s: self.tab, ..self.sel };
        let hit = self.book.find(what, from, back, seen);
        if let Some(a) = hit {
            self.select(a);
        }
        if let Some(a) = &mut self.ask {
            a.note = if hit.is_some() || what.is_empty() { String::new() } else { "Not found".into() };
        }
    }
    /// Formats the selection. The containers take number formats only.
    fn put_look(&mut self, look: Look) {
        let r = self.area();
        if r.s == self.book.ratio {
            let Some(code) = look.code else {
                self.note = Some("The containers keep their own colours; only number formats change here".into());
                return;
            };
            self.book.format(r, &Look { code: Some(code), ..Default::default() });
        } else if r.w() * r.h() > 400_000 && r.w() < COLS as usize && r.h() < ROWS as usize {
            self.note = Some("That is too many cells at once; choose whole columns or rows".into());
        } else {
            self.book.format(r, &look);
        }
    }
    /// Changes sheets, rows or columns, and keeps the view on the sheet it was on.
    pub fn shape(&mut self, op: Op) -> Result<(), String> {
        self.shape_all(vec![op])
    }
    fn shape_all(&mut self, ops: Vec<Op>) -> Result<(), String> {
        let Some(op) = ops.first() else { return Ok(()) };
        let to = match op {
            Op::Add { name, .. } | Op::Copy { name, .. } => Some(name.clone()),
            _ => None,
        };
        let renamed = match op {
            Op::Rename { from, to } => Some((from.clone(), to.clone())),
            _ => None,
        };
        let lines = matches!(op, Op::Rows { .. } | Op::Cols { .. });
        self.keep_view(|s| s.book.reshape_all(ops), renamed)?;
        if lines {
            // Copied cells may have moved.
            self.clip = None;
        }
        if let Some(t) = to.and_then(|t| self.book.tab(&t)) {
            self.go(t);
        }
        self.show_tab = true;
        Ok(())
    }
    fn tab_name(&self, i: u16) -> String {
        self.book.tabs.get(i as usize).map_or(String::new(), |t| t.name.clone())
    }

    /// Carries out a command. `paste` gives the text of the clipboard; text to copy is left in `copied`.
    pub fn run(&mut self, c: Cmd, paste: impl FnOnce() -> Option<String>) {
        let r = self.area();
        let tab = self.tab_name(r.s);
        let look = |f: fn(&mut Look, Option<u32>), v| {
            let mut l = Look::default();
            f(&mut l, v);
            l
        };
        let mut done = Ok(());
        match c {
            Cmd::Undo | Cmd::Redo => {
                self.clip = None;
                let (flow, ops) = (self.flowing(Way::Same), self.book.ops.clone());
                let at = self.keep_view(|s| s.book.back(c == Cmd::Redo), None);
                self.flow = self.flow_back(flow, &ops);
                if let Some((a, boxed)) = at
                    && !(boxed && self.sel.s == a.s)
                    && (a.s as usize) < self.book.tabs.len()
                {
                    self.visit(a);
                }
            }
            Cmd::Bold => {
                let on = self.book.style(self.sel).is_some_and(|s| s.bold);
                self.put_look(Look { bold: Some(!on), ..Default::default() });
            }
            Cmd::Side(c) => {
                let on = self.book.style(self.sel).is_some_and(|s| s.side == Some(c));
                self.put_look(Look { side: Some((!on).then_some(c)), ..Default::default() });
            }
            Cmd::Fill(v) => self.put_look(look(|l, v| l.fill = Some(v), v)),
            Cmd::Ink(v) => self.put_look(look(|l, v| l.ink = Some(v), v)),
            Cmd::Edge(f) => {
                if r.s == self.book.ratio {
                    self.put_look(Look::default());
                } else {
                    self.book.frame(r, f);
                }
            }
            Cmd::Code(c) => self.put_look(Look { code: Some(c.into()), ..Default::default() }),
            Cmd::Dec(by) => {
                let shown = self.book.show(self.sel, 20);
                let code = decimals(&self.book.code(self.sel), &shown, by);
                self.put_look(Look { code: Some(code), ..Default::default() });
            }
            Cmd::AskCode => {
                let now = self.book.code(self.sel);
                self.open_ask(Kinds::Code, vec![("Format", now)], None);
            }
            Cmd::Sum(f) => self.sum(f),
            Cmd::Fx => self.fx(),
            Cmd::Cut => self.copy(true),
            Cmd::Copy => self.copy(false),
            Cmd::Paste(k) => done = self.paste(k, paste()),
            Cmd::Rows(on) => {
                let n = r.h() as i32;
                // Hidden rows are never deleted: only the shown ones, from the lowest up.
                let mut runs: Vec<(u32, i32)> = vec![];
                for y in if on { vec![] } else { self.book.rows_of(&r) } {
                    match runs.last_mut() {
                        Some((at, k)) if *at + k.unsigned_abs() == y => *k -= 1,
                        _ => runs.push((y, -1)),
                    }
                }
                runs.reverse();
                if on {
                    runs = vec![(r.r0, n)];
                }
                let flow = self.flowing(Way::Rows(runs.clone()));
                done = self.shape_all(runs.into_iter().map(|(at, n)| Op::Rows { name: tab.clone(), at, n }).collect());
                self.flow = flow.filter(|_| done.is_ok());
            }
            Cmd::Cols(on) => {
                let n = r.w() as i32;
                let n = if on { n } else { -n };
                let flow = self.flowing(Way::Cols(vec![(r.c0, n)]));
                done = self.shape(Op::Cols { name: tab, at: r.c0, n });
                self.flow = flow.filter(|_| done.is_ok());
            }
            Cmd::Empty => self.clear(),
            Cmd::Plain => self.book.clear_format(r),
            Cmd::Sort(down) => {
                let by = self.sel.c;
                let block = if r.w() * r.h() == 1 { self.book.region(self.sel) } else { r };
                let list = self.book.tabs[self.tab as usize]
                    .sieve
                    .as_ref()
                    .filter(|x| r.w() * r.h() == 1 && (x.r0..=x.r1).contains(&r.r0) && (x.c0..=x.c1).contains(&by));
                // Within a filter its whole list is sorted, and the headings are known.
                done = match list.map(|x| Rng::new(r.s, (x.c0, x.r0 + 1), (x.c1, x.r1))) {
                    Some(l) => self.sort(l, by, down, false),
                    None => self.sort(block, by, down, true),
                };
            }
            Cmd::Sieve => done = self.toggle_sieve(),
            Cmd::Unsift => done = self.clear_rules(),
            Cmd::Resift => done = self.sift_again(),
            Cmd::Only => done = self.only_this(),
            Cmd::Find | Cmd::Replace => {
                let old = self.ask.take().filter(|a| matches!(a.kind, Kinds::Find | Kinds::Replace));
                let first = old.map_or(String::new(), |a| a.lines[0].text.clone());
                if c == Cmd::Find {
                    self.open_ask(Kinds::Find, vec![("Find", first)], None);
                } else {
                    self.open_ask(Kinds::Replace, vec![("Find", first), ("Replace with", String::new())], None);
                }
            }
            Cmd::Day(d) => self.set_day(d),
            Cmd::Names => self.open_menu(Which::Names, self.at),
            Cmd::Forgets => self.open_menu(Which::Forgets, self.at),
            Cmd::Define => {
                let body = format!("={}", self.book.written(r, None, true));
                self.open_ask(Kinds::Define, vec![("Name", String::new()), ("Stands for", body)], None);
            }
            Cmd::Forget(n) => {
                self.book.forget_name(&n);
                self.say = Some(format!("{n} deleted; Ctrl+Z brings it back"));
            }
            Cmd::Go(r) => self.visit_range(r),
            Cmd::Freeze(col, row) => {
                self.book.tabs[self.tab as usize].frozen = (u32::from(col), u32::from(row));
                (self.left, self.over) = (0., 0.);
            }
            Cmd::FreezeHere => {
                let (c, r) = (self.sel.c - 1, self.sel.r - 1);
                if (c, r) == (0, 0) || self.sel.s != self.tab {
                    done = Err("Choose the first cell that should still scroll, for example B2".into());
                } else {
                    self.book.tabs[self.tab as usize].frozen = (c, r);
                }
            }
            Cmd::Formulas => self.formulas = !self.formulas,
            Cmd::Hide | Cmd::Unhide if self.tab != self.book.ratio => {
                self.flow = self.flowing(Way::Same);
                let t = &mut self.book.tabs[r.s as usize];
                if c == Cmd::Hide {
                    for c in r.c0..=r.c1.min(r.c0 + 2000) {
                        t.widths.insert(c, 0.);
                        t.wider.insert(c);
                    }
                } else {
                    for c in r.c0.saturating_sub(1).max(1)..=(r.c1 + 1).min(COLS) {
                        if t.widths.get(&c) == Some(&0.) {
                            t.widths.insert(c, 72.);
                            t.wider.insert(c);
                        }
                    }
                }
            }
            Cmd::Hide | Cmd::Unhide => {}
            Cmd::Fit => {
                if self.tab == r.s {
                    let end = r.c1.min(self.book.extent(r.s).0);
                    self.fit = (r.c0..=end).collect();
                }
            }
            Cmd::Link => {
                let shown = self.book.show(self.sel, 60);
                self.open_ask(Kinds::Link, vec![("Address", String::new()), ("Text", shown)], None);
            }
            Cmd::Follow => done = self.follow_link(),
            Cmd::Rename(i) => {
                let n = self.tab_name(i);
                let x = self.at.0;
                self.open_ask(Kinds::Rename(i), vec![("Name", n)], Some(x));
            }
            Cmd::DropTab(i) => {
                let name = self.tab_name(i);
                done = self.shape(Op::Delete { name: name.clone() });
                if done.is_ok() {
                    self.say = Some(format!("{name} deleted; Ctrl+Z brings it back"));
                }
            }
            Cmd::CopyTab(i) => {
                let from = self.tab_name(i);
                let base: String = from.chars().take(24).collect();
                let name = (2..).map(|n| format!("{base} ({n})")).find(|n| self.book.tab(n).is_none());
                let before = self.book.tabs.get(i as usize + 1).map(|t| t.name.clone());
                done = self.shape(Op::Copy { from, name: name.unwrap_or(base), before });
            }
            Cmd::MoveTab(i, right) => {
                let name = self.tab_name(i);
                let to = if right { i as usize + 2 } else { (i as usize).saturating_sub(1) };
                let before = self.book.tabs.get(to).map(|t| t.name.clone());
                done = self.shape(Op::Move { name, before });
            }
            Cmd::NewTab => {
                let name = self.book.new_name();
                let before = self.book.tabs.get(self.tab as usize + 1).map(|t| t.name.clone());
                done = self.shape(Op::Add { name, before });
            }
            Cmd::Sources => {
                let list = self.book.sources(self.sel);
                match list[..] {
                    [] => done = Err("This cell has no formula that uses other cells".into()),
                    [one] => self.visit_range(one),
                    _ => self.places_menu(list),
                }
            }
            Cmd::Users => {
                let list = self.book.users(self.sel);
                let one = |a: &Addr| Rng::new(a.s, (a.c, a.r), (a.c, a.r));
                match list[..] {
                    [] => self.say = Some(format!("No formula uses {} directly", label(&self.book, self.sel))),
                    [a] => self.visit_range(one(&a)),
                    _ => self.places_menu(list.iter().take(500).map(one).collect()),
                }
            }
            Cmd::Shoonya(_) if self.home.is_none() => done = Err("The login is off with --fresh".into()),
            Cmd::Shoonya(a) => self.call = Some(a),
            Cmd::Details => match &self.home {
                Some(dir) => {
                    done = crate::env::open(dir);
                    // A reason why the login failed stays in view while the details are corrected.
                    if let Status::Bad(w) | Status::Away(w) = &self.login {
                        self.note = Some(w.clone());
                    } else if done.is_ok() {
                        self.say = Some("Fill in .env and save it: Ratio then logs in by itself".into());
                    }
                }
                None => done = Err("The login is off with --fresh".into()),
            },
            Cmd::Vps => match &self.home {
                Some(dir) => {
                    done = crate::tunnel::set_up(dir);
                    if done.is_ok() {
                        self.say = Some("Follow the three steps in Notepad".into());
                    }
                }
                None => done = Err("The login is off with --fresh".into()),
            },
            Cmd::Feed => {
                let now = self.home.as_ref().map(|d| crate::feed::address(d)).unwrap_or_default();
                self.open_ask(Kinds::Feed, vec![("Website", now)], None);
            }
            Cmd::Again => self.feed = Some(crate::feed::Ask::Again),
            Cmd::Sample => {
                let on = !self.book.sample;
                self.book.set_sample(on);
            }
            Cmd::Hue(n) => self.set_hue(n),
            Cmd::Nothing => {}
        }
        if let Err(e) = done {
            self.note = Some(e);
        }
    }
    fn visit_range(&mut self, r: Rng) {
        self.visit(Addr { s: r.s, c: r.c0, r: r.r0 });
        self.end = (r.c1, r.r1);
    }
    /// A menu of cells to go to, each with its content.
    fn places_menu(&mut self, list: Vec<Rng>) {
        let items: Vec<Item> = list
            .into_iter()
            .map(|r| {
                let text: String = self.book.text(Addr { s: r.s, c: r.c0, r: r.r0 }).chars().take(44).collect();
                item(self.book.written(r, None, false), &text, Cmd::Go(r))
            })
            .collect();
        let at = self.at;
        self.menu = Some(Menu { which: Which::Places, at, items, sel: Some(0), top: 0, seen: Cell::default() });
    }
    /// Puts a total under or beside numbers: typed for one cell, at once for several.
    fn sum(&mut self, f: &str) {
        let r = self.area();
        if self.book.input(self.sel).is_some() {
            return;
        }
        if r.w() * r.h() == 1 {
            let near =
                self.book.numbers_near(self.sel).map_or(String::new(), |n| self.book.written(n, Some(r.s), false));
            self.begin(Some(&format!("={f}({near})")), false);
            if let Some(t) = &mut self.typing {
                t.caret = t.text.len() - 1;
                t.put = (!near.is_empty()).then(|| t.caret - near.len()..t.caret);
                t.from = (r.c0, r.r0);
            }
            return;
        }
        let u = self.book.used(r);
        let mut list = vec![];
        // One line goes across; a block gets a total under every column.
        let across = u.h() == 1 && r.h() == 1;
        let lines = if across { u.r0..=u.r0 } else { u.c0..=u.c1 };
        for l in lines.take(2000) {
            let at = |v: u32| if across { Addr { s: u.s, c: v, r: l } } else { Addr { s: u.s, c: l, r: v } };
            let (lo, hi) = if across { (r.c0, r.c1.min(u.c1 + 1)) } else { (r.r0, r.r1.min(u.r1 + 1)) };
            // An empty last cell takes the total; otherwise the next one after it.
            let empty = hi > lo && self.book.get(at(hi)) == V::Blank;
            let (end, to) = if empty { (hi - 1, hi) } else { (hi, hi + 1) };
            let (a, b) = (at(lo), at(end));
            let n = self.book.written(Rng::new(u.s, (a.c, a.r), (b.c, b.r)), Some(u.s), false);
            let any = (lo..=end).any(|v| matches!(self.book.get(at(v)), V::Num(_)));
            let to = at(to);
            if any && to.c <= COLS && to.r <= ROWS && self.book.input(to).is_none() {
                list.push((to, Some(format!("={f}({n})"))));
            }
        }
        if list.is_empty() {
            self.note = Some("There are no numbers in the chosen cells".into());
        } else {
            self.book.apply(Step::Cells(list));
        }
    }
    fn follow_link(&mut self) -> Result<(), String> {
        let to = self.book.link(self.sel).ok_or("This cell has no link")?;
        let to = to.trim();
        let low = to.to_lowercase();
        if let Some(place) = to.strip_prefix('#') {
            self.go_to(place, false);
        } else if low.starts_with("https://") || low.starts_with("http://") || low.starts_with("mailto:") {
            self.web = Some(to.into());
        } else if low.starts_with("www.") {
            self.web = Some(format!("https://{to}"));
        } else {
            return Err("Links open web pages, mail addresses, and places here such as #Sheet1!A1".into());
        }
        Ok(())
    }
}
