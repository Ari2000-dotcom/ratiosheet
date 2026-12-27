//! Draws what is around the containers as in Excel: formula bar, sheets as a grid, sheet tabs, function list.
use crate::{
    calc::{Addr, COLS, ROWS, Rng, V, letters, name},
    draw::{Al, Painter, St},
    flow::{Flow, Kind},
    funcs::FUNCS,
    motion::Id,
    sieve::{above, nth},
    state::{Act, Grab, State, inside, refs, suggest},
    view::bar,
};
use gpui::{Hsla, rgb};
use std::ops::Range;

/// Height of the formula bar and of the sheet tabs.
pub const BAR: f32 = 38.;
pub const TABS: f32 = 32.;
const HEAD: f32 = 24.;
pub const TOP: f32 = BAR + HEAD;
pub const LEFT: f32 = 52.;
pub const RH: f32 = 24.;
pub const LIST: usize = 9;
const ITEM: f32 = 26.;
const NAME: f32 = 132.;
const TEXT: f32 = NAME + 50.;
const LINE: f32 = 21.;
/// Space at the right and bottom for the scroll bars.
const EDGE: f32 = 12.;

/// Colours of the cells a formula speaks of, for dark and light ground.
const INK: [[u32; 5]; 2] =
    [[0x7fb2ff, 0xff9d8a, 0xc9a2ff, 0x7fd6a0, 0xf0a8d8], [0x1f55c4, 0xb3341f, 0x7a2fb5, 0x17733a, 0xa62a7e]];

fn ink(excel: bool, i: usize) -> Hsla {
    rgb(INK[usize::from(excel)][i % 5]).into()
}

/// The cells of the formula being typed that lie on the shown sheet, each with its colour.
pub fn marks(st: &State) -> Vec<(Rng, Hsla)> {
    let Some(t) = &st.typing else { return vec![] };
    let mut seen: Vec<Rng> = vec![];
    for (_, r) in refs(&st.book, &t.text, t.at.s) {
        if !seen.contains(&r) {
            seen.push(r);
        }
    }
    seen.into_iter().enumerate().filter(|(_, r)| r.s == st.tab).map(|(i, r)| (r, ink(st.light(), i))).collect()
}
/// A formula cut into pieces with their colours; the same cells have the same colour everywhere.
fn pieces(st: &State, text: &str, home: u16, plain: Hsla) -> Vec<(Range<usize>, Hsla)> {
    let mut seen: Vec<Rng> = vec![];
    let mut out: Vec<(Range<usize>, Hsla)> = vec![];
    let mut at = 0;
    let rest = |out: &mut Vec<(Range<usize>, Hsla)>, from: usize, to: usize| {
        // Short pieces, so that a long formula can go on in the next line.
        let mut a = from;
        for (i, c) in text[from..to].char_indices() {
            let end = from + i + c.len_utf8();
            if " ,()+-*/&=<>".contains(c) || end - a >= 24 {
                out.push((a..end, plain));
                a = end;
            }
        }
        if a < to {
            out.push((a..to, plain));
        }
    };
    for (r, g) in refs(&st.book, text, home) {
        rest(&mut out, at, r.start);
        let i = seen.iter().position(|s| *s == g).unwrap_or_else(|| {
            seen.push(g);
            seen.len() - 1
        });
        at = r.end;
        out.push((r, ink(st.light(), i)));
    }
    rest(&mut out, at, text.len());
    out
}
struct Laid {
    part: Range<usize>,
    line: usize,
    x: f32,
    ink: Hsla,
}
fn lay(p: &Painter, list: Vec<(Range<usize>, Hsla)>, text: &str, size: f32, wide: f32) -> Vec<Laid> {
    let (mut x, mut line) = (0., 0);
    list.into_iter()
        .map(|(part, ink)| {
            let w = p.width(&text[part.clone()], St(size, 500, ink));
            if x > 0. && x + w > wide {
                (x, line) = (0., line + 1);
            }
            x += w;
            Laid { part, line, x: x - w, ink }
        })
        .collect()
}
fn caret(p: &Painter, laid: &[Laid], text: &str, at: usize, size: f32) -> (usize, f32) {
    let l = laid.iter().find(|l| l.part.start < at && at <= l.part.end).or(laid.first());
    l.map_or((0, 0.), |l| {
        let to = at.clamp(l.part.start, l.part.end);
        (l.line, l.x + p.width(&text[l.part.start..to], St(size, 500, l.ink)))
    })
}

/// Name box, function button and formula. Drawn over the sheet, because a long formula needs more lines.
pub fn formula_bar(p: &mut Painter, st: &mut State, w: f32, tall: f32) {
    let t = p.t;
    p.rect(0., 0., w, BAR, t.well);
    p.rect(0., BAR - 1., w, 1., t.line);
    let r = [8., 6., NAME - 12., BAR - 13.];
    let hot = p.hit(r, Act::Goto);
    let going = st.going.clone();
    p.frame(
        r[0],
        r[1],
        r[2],
        r[3],
        4.,
        t.pane,
        if going.is_some() {
            t.focus
        } else if hot {
            t.mid
        } else {
            t.line
        },
    );
    let label = match &going {
        Some(g) => g.clone(),
        None => {
            let a = st.typing.as_ref().map_or(st.sel, |t| t.at);
            let r = st.area();
            match (st.typing.is_none(), r.w(), r.h()) {
                (true, w, h) if st.grab == Some(Grab::Cells) && w * h > 1 => format!("{h}R x {w}C"),
                // A cell of another sheet, as those under the containers.
                _ if a.s != st.tab => format!("{}!{}", st.book.tabs[a.s as usize].name, name(a.c, a.r)),
                _ => name(a.c, a.r),
            }
        }
    };
    let style = St(if label.len() > 12 { 12.5 } else { 13.5 }, 600, t.text);
    let tw = p.width(&label, style).min(r[2] - 14.);
    p.clip(r[0], r[1], r[2], r[3], |p| {
        if going.is_some() {
            p.text(&label, r[0] + r[2] - 8. - (r[2] - 16. - tw).max(0.), r[1], r[3], style, Al::R);
            p.rect(r[0] + 9. + tw, r[1] + 5., 1.5, r[3] - 10., t.focus);
        } else {
            p.text(&label, r[0] + r[2] / 2., r[1], r[3], style, Al::C);
        }
    });
    let fx = [NAME + 6., 6., 34., BAR - 13.];
    if p.hit(fx, Act::Fx) {
        p.round(fx[0], fx[1], fx[2], fx[3], 4., t.raise);
    }
    p.text("fx", fx[0] + 17., fx[1], fx[3], St(15., 700, t.focus), Al::C);

    let wide = w - TEXT - 24.;
    let size = 14.;
    let (text, home, at) = match &st.typing {
        Some(ty) => (ty.text.clone(), ty.at.s, Some(ty.caret)),
        // In a cell filled by another formula: that formula, pale.
        None => {
            let a = st.book.owner(st.sel).unwrap_or(st.sel);
            (st.book.bar(a).replace('\n', " "), a.s, None)
        }
    };
    let pale = at.is_none() && st.book.owner(st.sel).is_some();
    let text = if at.is_none() && text.len() > 4000 { text.chars().take(4000).collect() } else { text };
    let mut laid = lay(p, pieces(st, &text, home, t.text), &text, size, wide);
    if pale {
        laid.iter_mut().for_each(|l| l.ink = t.dim);
    }
    let most = (((tall - 20.) / LINE) as usize).clamp(1, 8);
    let lines = laid.last().map_or(1, |l| l.line + 1);
    let cur = at.map(|c| caret(p, &laid, &text, c, size));
    let first = cur.map_or(0, |c| (c.0 + 1).saturating_sub(most));
    let h = if lines > 1 { lines.min(most) as f32 * LINE + 17. } else { BAR - 1. };
    let r = [TEXT - 6., 5., w - TEXT - 2., h - 10.];
    if lines > 1 {
        p.round(r[0] + 1., r[1] + 3., r[2], r[3], 4., gpui::black().opacity(0.3));
    }
    let hot = p.hit(r, Act::Text);
    p.frame(
        r[0],
        r[1],
        r[2],
        r[3],
        4.,
        t.pane,
        if at.is_some() {
            t.focus
        } else if hot {
            t.mid
        } else {
            t.line
        },
    );
    let y0 = if lines > 1 { 9. } else { (BAR - 1. - LINE) / 2. };
    if let (Some((x, y)), Some(ty)) = (st.poke.take(), &mut st.typing) {
        let line = first + ((y - y0) / LINE).max(0.) as usize;
        let x = x - TEXT;
        let mut best = (f32::MAX, ty.text.len());
        for l in laid.iter().filter(|l| l.line == line.min(lines - 1)) {
            let part = &text[l.part.clone()];
            for i in part.char_indices().map(|c| c.0).chain([part.len()]) {
                let d = (l.x + p.width(&part[..i], St(size, 500, l.ink)) - x).abs();
                if d < best.0 {
                    best = (d, l.part.start + i);
                }
            }
        }
        ty.caret = best.1;
        ty.quick = false;
        ty.put = None;
    }
    let cur = st.typing.as_ref().map(|ty| caret(p, &laid, &text, ty.caret, size)).or(cur);
    for l in laid.iter().filter(|l| (first..first + most).contains(&l.line)) {
        p.text(
            &text[l.part.clone()],
            TEXT + l.x,
            y0 + (l.line - first) as f32 * LINE,
            LINE,
            St(size, 500, l.ink),
            Al::L,
        );
    }
    if let Some((line, x)) = cur {
        p.rect(TEXT + x, y0 + line.saturating_sub(first) as f32 * LINE + 2., 1.5, LINE - 4., t.focus);
    }
}

/// The list of functions under the formula bar, or a reminder of what goes in the brackets.
pub fn functions(p: &mut Painter, st: &mut State, w: f32, h: f32, draw: bool) -> Option<[f32; 4]> {
    let t = p.t;
    let ty = st.typing.as_mut()?;
    let list = suggest(ty);
    let lines = {
        let wide = w - TEXT - 24.;
        (p.width(&ty.text, St(14., 500, t.text)) / wide).ceil().clamp(1., 8.)
    };
    let y = if lines > 1. { lines * LINE + 22. } else { BAR + 2. };
    if list.is_empty() {
        let (n, args, what) = FUNCS[inside(ty)?];
        let head = format!("{n}({args})");
        let (a, b) = (p.width(&head, St(13., 600, t.text)), p.width(what, St(13., 400, t.mid)));
        let r = [TEXT - 6., y, (a + b + 38.).min(w - TEXT), 28.];
        if draw {
            p.frame(r[0], r[1], r[2], r[3], 4., t.raise, t.line);
            p.clip(r[0], r[1], r[2], r[3], |p| {
                p.text(&head, r[0] + 10., y, 28., St(13., 600, t.text), Al::L);
                p.text(what, r[0] + 26. + a, y, 28., St(13., 400, t.mid), Al::L);
            });
        }
        return Some(r);
    }
    ty.sel = ty.sel.min(list.len() - 1);
    ty.top = ty.top.min(list.len().saturating_sub(LIST));
    let rows = list.len().min(LIST).min(((h - y - 20.) / ITEM).max(1.) as usize);
    let r = [TEXT - 6., y, (w - TEXT).min(620.), rows as f32 * ITEM + 8.];
    if !draw {
        return Some(r);
    }
    let (sel, top) = (ty.sel, ty.top);
    let k = st.motion.open(Id::Functions, 0., 0.1);
    p.opening(k, -5., |p| {
        p.round(r[0] + 1., r[1] + 3., r[2], r[3], 6., gpui::black().opacity(0.35));
        p.frame(r[0], r[1], r[2], r[3], 6., t.pane, t.line);
        p.hit(r, Act::None);
        p.clip(r[0], r[1], r[2], r[3], |p| {
            for (n, i) in list.iter().enumerate().skip(top).take(rows) {
                let (f, _, what) = FUNCS[*i];
                let y = r[1] + 4. + (n - top) as f32 * ITEM;
                let row = [r[0] + 4., y, r[2] - 8., ITEM];
                let hot = p.hit(row, Act::Func(n));
                if n == sel || hot {
                    p.round(row[0], y, row[2], ITEM, 4., if n == sel { t.raise } else { t.raise.opacity(0.5) });
                }
                p.text(f, r[0] + 14., y, ITEM, St(13.5, 600, t.text), Al::L);
                p.text(what, r[0] + 170., y, ITEM, St(13., 400, t.mid), Al::L);
            }
        });
        if list.len() > rows {
            let (len, at) = bar(r[3] - 8., list.len() as f32 * ITEM, top as f32 * ITEM);
            p.round(r[0] + r[2] - 6., r[1] + 4. + at, 3., len, 1.5, t.dim);
        }
    });
    Some(r)
}

/// Sheet tabs, and at the right what is selected.
pub fn tabs(p: &mut Painter, st: &mut State, w: f32, y: f32) {
    let t = p.t;
    p.rect(0., y, w, TABS, t.well);
    p.rect(0., y, w, 1., t.line);
    let status = st.status();
    let news = st.note.is_some() || st.say.is_some();
    let bad = st.note.is_some();
    let style = St(
        13.,
        if news { 600 } else { 500 },
        if bad {
            t.bad
        } else if news {
            t.text
        } else {
            t.mid
        },
    );
    let sw = p.width(&status, style);
    // A message goes first; otherwise the tabs keep at least half of the width.
    let room = if news { (w - sw - 40.).max(120.) } else { (w - sw - 40.).max(w * 0.55) };
    p.clip(room, y + 1., w - room, TABS, |p| {
        p.text(&status, w - 14., y, TABS, style, Al::R);
    });
    let names: Vec<(String, f32)> = st
        .book
        .tabs
        .iter()
        .map(|b| {
            let tw = p.width(&b.name, St(13., 600, t.text));
            (b.name.clone(), tw + 28.)
        })
        .collect();
    let full: f32 = names.iter().map(|n| n.1).sum::<f32>() + 34.;
    let arrows = full > room - 8.;
    let left = if arrows { 58. } else { 8. };
    let view = room - left;
    if st.show_tab {
        let from: f32 = names[..st.tab as usize].iter().map(|n| n.1).sum();
        st.slide = st.slide.clamp((from + names[st.tab as usize].1 - view).max(0.), from.max(0.));
        st.show_tab = false;
    }
    st.slide = st.slide.clamp(0., (full - view).max(0.));
    if arrows {
        for (i, x) in [(-1i8, 6.), (1, 30.)] {
            let on = if i < 0 { st.slide > 0. } else { st.slide < full - view - 0.5 };
            let hot = p.hit([x, y + 4., 24., TABS - 8.], Act::Slide(i));
            if hot && on {
                p.round(x, y + 4., 24., TABS - 8., 4., t.raise);
            }
            let (cx, cy, d) = (x + 12., y + TABS / 2., 3. * f32::from(i));
            let c = if on { t.text } else { t.dim.opacity(0.4) };
            p.stroke(
                [(cx - d / 2., cy - 4.), (cx + d / 2. + d / 3., cy), (cx - d / 2., cy + 4.)].into_iter().map(Some),
                1.6,
                c,
            );
        }
    }
    let (slide, tab) = (st.slide, st.tab);
    let from: f32 = names[..tab as usize].iter().map(|n| n.1).sum();
    let mark = [from, names[tab as usize].1];
    let mark = [0, 1].map(|i| st.motion.ease(Id::Mark(i), mark[i as usize], 0.04, 4000.));
    p.clip(left, y, view, TABS, |p| {
        // The active tab: its ground and line slide over from the last one.
        let (mx, mw) = (left - slide + mark[0], mark[1]);
        p.corners(mx + 1., y, mw - 2., TABS - 5., [0., 0., 5., 5.], t.pane);
        p.rect(mx + 10., y + TABS - 8., mw - 20., 2., t.focus);
        let mut x = left - slide;
        for (i, (n, tw)) in names.iter().enumerate() {
            let on = i == tab as usize;
            let hot = p.hit([x, y, *tw, TABS], Act::Tab(i as u16));
            let k = st.motion.ease(Id::Tab(i as u16), f32::from(u8::from(hot && !on)), 0.035, 2.);
            if k > 0. {
                p.corners(x + 1., y + 1., tw - 2., TABS - 6., [0., 0., 5., 5.], t.raise.opacity(0.6 * k));
            }
            let c = if on || hot { t.text } else { t.mid };
            p.text(n, x + tw / 2., y - 1., TABS - 4., St(13., if on { 700 } else { 500 }, c), Al::C);
            x += tw;
        }
        let hot = p.hit([x + 4., y + 3., 26., TABS - 8.], Act::AddTab);
        if hot {
            p.round(x + 4., y + 3., 26., TABS - 8., 4., t.raise);
        }
        let c = if hot { t.text } else { t.mid };
        p.rect(x + 12., y + TABS / 2. - 1.75, 11., 1.5, c);
        p.rect(x + 16.75, y + TABS / 2. - 6.5, 1.5, 11., c);
    });
}

/// The text of the cell being typed, over the cell itself.
pub fn typing(p: &mut Painter, st: &State, r: [f32; 4], max: f32) {
    let t = p.t;
    let Some(ty) = &st.typing else { return };
    let laid = lay(p, pieces(st, &ty.text, ty.at.s, t.text), &ty.text, 13.5, f32::MAX);
    let all = laid.last().map_or(0., |l| l.x + p.width(&ty.text[l.part.clone()], St(13.5, 500, t.text)));
    let w = (all + 16.).max(r[2]).min(max.max(r[2]));
    let (_, cx) = caret(p, &laid, &ty.text, ty.caret, 13.5);
    // Keep the cursor in view when the text is longer than the space.
    let off = (cx + 16. - w).max(0.);
    p.frame(r[0] - 1., r[1] - 1., w + 2., r[3] + 2., 2., t.pane, t.focus);
    p.clip(r[0] + 1., r[1], w - 2., r[3], |p| {
        for l in &laid {
            p.text(&ty.text[l.part.clone()], r[0] + 6. + l.x - off, r[1], r[3], St(13.5, 500, l.ink), Al::L);
        }
        p.rect(r[0] + 6. + cx - off, r[1] + 4., 1.5, r[3] - 8., t.focus);
    });
}

/// The frame of the selection on its way to its place. `by` is how far the content is scrolled.
pub fn gliding(st: &State, s: u16, r: [f32; 4], by: (f32, f32)) -> [f32; 4] {
    // It stays with the mouse while a column is made wider.
    if matches!(st.grab, Some(Grab::Edge(..))) {
        return r;
    }
    let one = |i: u8, v: f32| st.motion.ease(Id::Ring(s, i), v, 0.024, 1600.);
    // The far edges glide on their own, so that a growing selection stretches.
    let (x, y) = (one(0, r[0] + by.0), one(1, r[1] + by.1));
    let (x1, y1) = (one(2, r[0] + by.0 + r[2]), one(3, r[1] + by.1 + r[3]));
    [x - by.0, y - by.1, x1 - x, y1 - y]
}
/// A border as Excel draws round the active cell.
pub fn ring(p: &mut Painter, r: [f32; 4], c: Hsla, thick: f32) {
    let [x, y, w, h] = r;
    p.rect(x - 1., y - 1., w + 1., thick, c);
    p.rect(x - 1., y + h - thick, w + 1., thick, c);
    p.rect(x - 1., y - 1., thick, h + 1., c);
    p.rect(x + w - thick, y - 1., thick, h + 1., c);
}

/// The dashed line round copied cells, only where it can be seen.
fn dashes(p: &mut Painter, r: [f32; 4], seen: [f32; 4], c: Hsla) {
    let [x, y, w, h] = r;
    let (x0, x1) = (x.max(seen[0] - 8.), (x + w).min(seen[0] + seen[2] + 8.));
    let (y0, y1) = (y.max(seen[1] - 8.), (y + h).min(seen[1] + seen[3] + 8.));
    let mut at = x0;
    while at < x1 {
        let l = 5f32.min(x1 - at);
        p.rect(at, y, l, 1.5, c);
        p.rect(at, y + h - 2., l, 1.5, c);
        at += 9.;
    }
    let mut at = y0;
    while at < y1 {
        let l = 5f32.min(y1 - at);
        p.rect(x, at, 1.5, l, c);
        p.rect(x + w - 2., at, 1.5, l, c);
        at += 9.;
    }
}

/// Places of columns and rows, and what is marked, while one sheet is drawn.
struct Plan {
    s: u16,
    xs: Vec<f32>,
    cols: u32,
    rows: u32,
    sel: Option<Rng>,
    fill: Option<Rng>,
    marks: Vec<(Rng, Hsla)>,
    /// Rows hidden by the filter.
    gone: Vec<u32>,
    /// Rows or columns under way, and how much of the way is left.
    flow: Option<Flow>,
    left: f32,
}
impl Plan {
    /// Top edge of a row.
    fn top(&self, r: u32) -> f32 {
        above(&self.gone, r) as f32 * RH
    }
    fn edge(&self, c: u32) -> f32 {
        self.xs[(c as usize).min(self.xs.len() - 1)]
    }
}
/// One of up to four parts of a sheet: with rows or columns kept in view each part scrolls on its own.
struct Pane {
    c: (u32, u32),
    rows: Vec<Row>,
    /// How far its content is scrolled, and its place.
    by: (f32, f32),
    at: [f32; 4],
    /// Kept in view: its columns, its rows.
    still: (bool, bool),
}
/// A row to draw: `y` is its place on the screen under the headings, `dy` how far it still is from there.
struct Row {
    r: u32,
    y: f32,
    dy: f32,
    /// Less than 1 while it comes into view or goes out of it.
    fade: f32,
    /// Hidden already, and only fading out.
    ghost: bool,
}
/// The rows between two places of the content, with those that are on their way through them.
fn rows_in(g: &Plan, rows: (u32, u32), view: (f32, f32), over: f32, still: bool) -> Vec<Row> {
    let mut out = vec![];
    let Some(f) = &g.flow else {
        let mut n = above(&g.gone, rows.0).max((view.0 / RH) as u32);
        loop {
            let r = nth(&g.gone, n);
            let y = n as f32 * RH;
            if r > rows.1 || y >= view.1 {
                return out;
            }
            out.push(Row { r, y: y - over, dy: 0., fade: 1., ghost: false });
            n += 1;
        }
    };
    let tall = view.1 - view.0;
    let c = if let Kind::Sort(a, _) = &f.kind { a.c0 } else { 1 };
    let seen = |y: f32| y + over > view.0 - RH && y + over < view.1;
    for r in rows.0..=rows.1 {
        if g.gone.binary_search(&r).is_ok() {
            if let Some(y) = f.ghost(r, still).filter(|y| seen(*y)) {
                out.push(Row { r, y, dy: 0., fade: g.left, ghost: true });
            }
            continue;
        }
        let top = g.top(r);
        let y = top - over;
        let (dy, fade) = match f.down(c, r, top, still) {
            Some(d) => (d.clamp(-tall, tall) * g.left, 1.),
            None => (0., 1. - g.left),
        };
        if seen(y) || seen(y + dy) {
            out.push(Row { r, y, dy, fade, ghost: false });
        }
    }
    // What fades lies lowest, what moves on top.
    out.sort_by_key(|r| (r.fade == 1., r.dy != 0., r.r));
    out
}

fn pane(p: &mut Painter, st: &mut State, g: &Plan, n: &Pane) {
    let t = p.t;
    let s = g.s;
    let (left, over) = n.by;
    let [ax, ay, aw, ah] = n.at;
    let edge = |c: u32| g.edge(c);
    let place = |c: u32, r: u32| [LEFT + edge(c) - left, TOP + g.top(r) - over, edge(c + 1) - edge(c), RH];
    // How far a column still has to come, and how much of it is to be seen.
    let sides = matches!(&g.flow, Some(f) if matches!(f.kind, Kind::Same | Kind::Cols(_)));
    let side = |c: u32| match &g.flow {
        Some(f) if sides => match f.right(c, edge(c), n.still.0) {
            Some(d) => (d.clamp(-aw, aw) * g.left, 1.),
            None => (0., 1. - g.left),
        },
        _ => (0., 1.),
    };
    let cols: Vec<(u32, f32, f32)> = {
        let mut v: Vec<_> = (n.c.0..=n.c.1).map(|c| (c, side(c))).map(|(c, s)| (c, s.0, s.1)).collect();
        v.sort_by_key(|c| (c.2 == 1., c.1 != 0., c.0));
        v
    };
    let sorted = if let Some(Kind::Sort(a, _)) = g.flow.as_ref().map(|f| &f.kind) { Some(*a) } else { None };
    // A range as drawn; far ends are cut to what is near the view.
    let span = |r: &Rng| {
        let (a, b) = (r.c0.min(g.cols), r.c1.min(g.cols));
        let (y0, y1) = (r.r0.min(g.rows), r.r1.min(g.rows));
        let [x, y, ..] = place(a, y0);
        [x, y, edge(b + 1) - edge(a), g.top(y1 + 1) - g.top(y0)]
    };
    let (c0, c1) = n.c;
    let shown = |r: u32| n.rows.iter().any(|x| x.r == r && !x.ghost);
    p.clip(ax, ay, aw, ah, |p| {
        for c in c0..=c1 {
            p.rect(LEFT + edge(c + 1) - left - 1., ay, 1., ah, t.line.opacity(0.45));
        }
        for r in n.rows.iter().filter(|r| !r.ghost) {
            p.rect(ax, TOP + r.y + RH - 1., aw, 1., t.line.opacity(0.45));
        }
        let mut edges: Vec<([f32; 4], u8)> = vec![];
        let live = g.flow.is_none() && st.book.live.is_some() && st.book.tabs[s as usize].chain;
        let solid = p.fade;
        for row in &n.rows {
            let r = row.r;
            let down = |c: u32| if sorted.is_some_and(|a| !(a.c0..=a.c1).contains(&c)) { 0. } else { row.dy };
            // What moves brings its ground along.
            for (c, dx, _) in cols.iter().filter(|c| c.1 != 0. || down(c.0) != 0.) {
                let (x, y, cw) = (LEFT + edge(*c) - left + dx, TOP + row.y + down(*c), edge(*c + 1) - edge(*c));
                p.rect(x, y, cw, RH, t.pane);
                p.rect(x + cw - 1., y, 1., RH, t.line.opacity(0.45));
                p.rect(x, y + RH - 1., cw, 1., t.line.opacity(0.45));
            }
            // Text runs on over empty cells at its right.
            let mut free = f32::MIN;
            for (c, dx, clear) in cols.iter().copied() {
                let a = Addr { s, c, r };
                let (x, cw, ch) = (LEFT + edge(c) - left, edge(c + 1) - edge(c), RH);
                if cw == 0. {
                    continue;
                }
                if !row.ghost {
                    p.hit([x, TOP + row.y, cw, ch], Act::Cell(s, c, r));
                }
                p.fade = solid * row.fade * clear;
                let (x, y) = (x + dx, TOP + row.y + down(c));
                let look = st.book.style(a);
                let fill = look.as_ref().and_then(|l| l.fill);
                if let Some(f) = fill
                    && x + cw > free
                {
                    p.rect(x, y, cw - 1., ch - 1., t.fill(f));
                }
                if let Some(e) = look.as_ref().map(|l| l.edge).filter(|e| *e > 0 && p.fade == 1.) {
                    edges.push(([x, y, cw, ch], e));
                }
                let link = st.links(a);
                // The mark of a list: on the first row of those that belong together, the chosen one, and under the mouse.
                let list = st.book.pick(a);
                if list {
                    let up = Addr { r: r - 1, ..a };
                    let first = r == 1 || st.book.option(up) != st.book.option(a) || st.book.day(up) != st.book.day(a);
                    if first || st.sel == a || st.hot == Some(Act::Cell(s, c, r)) {
                        crate::tools::arrow(p, x + cw - 11., y + ch / 2., if st.sel == a { t.text } else { t.mid });
                    }
                }
                // The text leaves room for the mark, or for the button of a filter.
                let whole = cw;
                let head = st.book.heading(a);
                if let Some(h) = head {
                    crate::sieve::button(p, st, h, a, [x, y, cw, ch]);
                }
                let cw = if list || head.is_some() { cw - 18. } else { cw };
                let (v, text) = if st.formulas && !st.book.text(a).is_empty() {
                    let f = st.book.text(a).replace(['\r', '\n'], " ");
                    (V::Str(f.as_str().into()), Some(f))
                } else {
                    (st.book.value(a), None)
                };
                if v == V::Blank {
                    continue;
                }
                let ink: Hsla = match (&v, fill, look.as_ref().and_then(|l| l.ink)) {
                    (V::Err(_), None, _) => t.dim,
                    (_, _, None) if link => ink(st.light() || fill.is_some(), 0),
                    (_, Some(_), i) => rgb(i.unwrap_or(0)).into(),
                    (_, None, Some(i)) => readable(i, st.light(), t.text),
                    _ => t.text,
                };
                let style = St(13.5, if look.as_ref().is_some_and(|l| l.bold) { 700 } else { 500 }, ink);
                let side = match (look.as_ref().and_then(|l| l.side), &v) {
                    _ if text.is_some() => Al::L,
                    (Some('l'), _) => Al::L,
                    (Some('c'), _) => Al::C,
                    (Some('r'), _) => Al::R,
                    (_, V::Num(_)) => Al::R,
                    (_, V::Str(_)) => Al::L,
                    _ => Al::C,
                };
                // One line for each cell, also where the text has several.
                let text = text.unwrap_or_else(|| st.book.show(a, 11).replace(['\r', '\n'], " "));
                let tw = p.width(&text, style);
                // A price that has just changed lights up for a moment, as in the containers.
                if live && matches!(v, V::Num(_)) {
                    let new = st.motion.glow(a, &text);
                    if new > 0. {
                        p.rect(x, y, whole - 1., ch - 1., t.text.opacity(0.2 * new));
                    }
                }
                let mut room = cw;
                if tw > cw - 10. {
                    if let V::Num(_) = v {
                        // A number is never cut: fewer decimals, or #### when even that is too wide.
                        let one = (tw / text.len().max(1) as f32).max(5.);
                        let fit = ((cw - 10.) / one).max(1.) as usize;
                        let less = st.book.show(a, fit);
                        let less = if p.width(&less, style) > cw - 6. { "#".repeat(fit) } else { less };
                        p.text(&less, x + cw - 5., y, ch - 1., style, Al::R);
                        continue;
                    }
                    if side == Al::L && !matches!(v, V::Err(_)) {
                        let mut k = c + 1;
                        let empty = |st: &State, a: Addr| st.book.text(a).is_empty() && st.book.owner(a).is_none();
                        while room < tw + 8. && k <= c1 && empty(st, Addr { s, c: k, r }) {
                            room += edge(k + 1) - edge(k);
                            k += 1;
                        }
                        if room > cw {
                            free = x + room;
                            // The grid lines under the text go.
                            p.rect(x, y, room.min(tw + 8.), ch - 1., fill.map_or(t.pane, |f| t.fill(f)));
                        }
                    }
                }
                let at = match side {
                    Al::L => x + 5.,
                    Al::C if tw > cw - 6. => x + 3. + tw / 2.,
                    Al::C => x + cw / 2.,
                    Al::R => x + cw - 6.,
                };
                p.clip(x, y, room - 1., ch, |p| {
                    p.text(&text, at, y, ch - 1., style, side);
                    if link {
                        let from = if side == Al::L {
                            at
                        } else if side == Al::C {
                            at - tw / 2.
                        } else {
                            at - tw
                        };
                        p.rect(from, y + ch - 6., tw, 1., ink.opacity(0.7));
                    }
                });
            }
        }
        p.fade = solid;
        // Borders last, so that no neighbour's colour lies over them.
        for ([x, y, w, h], e) in edges {
            let c = if st.light() { t.text } else { t.mid };
            let (x0, y0) = ((x - 1.).max(ax), (y - 1.).max(ay));
            let (right, low) = (x + w - 1., y + h - 1.);
            let sides = [
                [x0, y0, 1., y + h - y0],
                [x0, y0, x + w - x0, 1.],
                [right, y0, 1., y + h - y0],
                [x0, low, x + w - x0, 1.],
            ];
            for (_, b) in sides.iter().enumerate().filter(|(i, _)| e & (1 << i) != 0) {
                p.rect(b[0], b[1], b[2], b[3], c);
            }
        }
        // Cells filled by one formula belong together.
        let near = st
            .book
            .owners
            .get(&st.sel)
            .copied()
            .or_else(|| st.book.owner(st.sel).and_then(|o| st.book.owners.get(&o).copied()));
        if let Some(r) = near.filter(|r| r.s == s && r.w() * r.h() > 1) {
            ring(p, span(&r), t.focus.opacity(0.6), 1.);
        }
        if let Some(r) = &g.sel {
            let b = gliding(st, s, span(r), (left, over));
            if r.w() * r.h() > 1 {
                p.rect(b[0], b[1], b[2] - 1., b[3] - 1., t.focus.opacity(0.14));
            }
            ring(p, b, t.focus, 2.);
            let here = (c0..=c1).contains(&r.c1) && shown(r.r1);
            if st.typing.is_none() && here && r.w() < COLS as usize && r.h() < ROWS as usize {
                let (x, y) = (b[0] + b[2] - 4., b[1] + b[3] - 4.);
                p.rect(x - 1., y - 1., 8., 8., t.pane);
                p.rect(x, y, 6., 6., t.focus);
                let b = span(r);
                p.hit([b[0] + b[2] - 7., b[1] + b[3] - 7., 11., 11.], Act::Fill);
            }
        }
        if let Some(r) = &g.fill {
            ring(p, span(r), t.mid, 1.);
        }
        if let Some(r) = st.clip.as_ref().map(|c| c.from).filter(|r| r.s == s) {
            dashes(p, span(&r), n.at, t.text);
        }
        for (r, c) in &g.marks {
            let b = span(r);
            p.rect(b[0], b[1], b[2] - 1., b[3] - 1., c.opacity(0.14));
            ring(p, b, *c, 2.);
        }
        if let Some(a) = st.typing.as_ref().map(|ty| ty.at).filter(|a| a.s == s)
            && (c0..=c1).contains(&a.c)
            && shown(a.r)
        {
            let b = place(a.c, a.r);
            typing(p, st, b, ax + aw - b[0]);
        }
    });
}
/// A text colour from the Excel file or the colour list on the sheet's own ground: too dark or too pale becomes plain.
fn readable(ink: u32, excel: bool, plain: Hsla) -> Hsla {
    let c = Hsla::from(rgb(ink));
    let ok = if excel { c.l < 0.93 } else { c.l > 0.42 };
    if ok {
        c
    } else if excel || c.s < 0.2 {
        plain
    } else {
        Hsla { l: 0.68, ..c }
    }
}

/// One sheet with column letters and row numbers.
pub fn sheet(p: &mut Painter, st: &mut State, w: f32, h: f32) {
    let t = p.t;
    let s = st.tab;
    let (vw, vh) = (w - LEFT - EDGE, h - HEAD - EDGE);
    if !st.fit.is_empty() && st.flow.is_none() {
        st.flow = st.flowing(Kind::Same);
    }
    for c in std::mem::take(&mut st.fit) {
        let list = st.book.longest(s, c);
        let wide = |x: &(String, bool)| p.width(&x.0, St(13.5, if x.1 { 700 } else { 500 }, t.text));
        let wide = list.iter().map(wide).fold(0f32, f32::max);
        let tab = &mut st.book.tabs[s as usize];
        tab.widths.insert(c, if wide == 0. { 72. } else { (wide + 14.).clamp(24., 600.).ceil() });
        tab.wider.insert(c);
    }
    let sel = if st.sel.s == s { Some(st.area()) } else { None };
    let (uc, ur) = st.book.extent(s);
    let far = sel.filter(|r| r.w() < 1000 && r.h() < 100_000);
    let (sc, sr) = far.map_or((1, 1), |r| (r.c1, r.r1));
    let cols = (uc + 12).max(sc + 6).clamp(26, COLS);
    let rows = (ur + 40).max(sr + 20).clamp(100, ROWS);
    // Left edge of every column.
    let mut xs = Vec::with_capacity(cols as usize + 2);
    let mut x = 0.;
    xs.push(0.);
    for c in 1..=cols {
        xs.push(x);
        x += st.book.width(s, c);
    }
    xs.push(x);
    let gone = st.book.gone(s).to_vec();
    let full = (x, above(&gone, rows + 1) as f32 * RH);
    let fill = st.fill.filter(|_| matches!(st.grab, Some(Grab::Fill(_))));
    // Rows on their way move a little further with every drawing.
    let mut flow = st.flow.take().filter(|f| f.s == s);
    let left = flow.as_ref().map_or(0., |f| 1. - st.motion.open(Id::Flow(f.id), 0., 0.26));
    if left <= 0. {
        flow = None;
    }
    let mut g = Plan { s, xs, cols, rows, sel, fill, marks: marks(st), gone, flow, left };
    let edge = |c: u32| g.edge(c);
    // Columns and rows kept in view, as long as they leave room to scroll the rest.
    let (mut fc, mut fr) = st.book.tabs[s as usize].frozen;
    fc = if edge(fc.min(cols) + 1) > vw - 120. { 0 } else { fc };
    fr = if g.top(fr + 1) > vh - 72. { 0 } else { fr };
    let (fw, fh) = (edge(fc + 1), g.top(fr + 1));
    if let Some((c, r)) = st.aim.take() {
        (st.left, st.over) = (edge(c.min(cols)) - fw, g.top(r) - fh);
    }
    if std::mem::take(&mut st.follow) && st.sel.s == s {
        let (c, r) =
            if (st.end.0 - st.sel.c.min(st.end.0), st.end.1) != (0, st.sel.r) { st.end } else { (st.sel.c, st.sel.r) };
        let (a, b) = (edge(c.min(cols)), edge(c.min(cols) + 1));
        if c > fc {
            st.left = st.left.min(a - fw).max((b - vw).min(a - fw));
        }
        let y = g.top(r);
        if r > fr {
            st.over = st.over.min(y - fh).max(y + RH - vh);
        }
    }
    st.left = st.left.clamp(0., (full.0 - vw).max(0.)).round();
    st.over = st.over.clamp(0., (full.1 - vh).max(0.)).round();
    (st.sheet_view, st.sheet_full) = ((vw, vh), full);
    let (left, over) = (st.left, st.over);
    let c0 = (fc + 1..=cols).find(|c| edge(c + 1) > left + fw).unwrap_or(fc + 1);
    let c1 = (c0..=cols).take_while(|c| edge(*c) < left + vw).last().unwrap_or(c0);
    if let Some(f) = &mut g.flow {
        f.end.get_or_insert((left, over));
    }
    let g = g;
    let edge = |c: u32| g.edge(c);
    // Columns that are still to be seen on their way out.
    let (c0, c1) = match &g.flow {
        Some(f) => {
            let seen = |c: &u32| {
                f.right(*c, edge(*c), false).is_some_and(|d| {
                    let x = edge(*c) + d * g.left;
                    x < left + vw && x + edge(*c + 1) - edge(*c) > left + fw
                })
            };
            let list = || (fc + 1..=cols).filter(seen);
            (list().next().unwrap_or(c0).min(c0), list().next_back().unwrap_or(c1).max(c1))
        }
        None => (c0, c1),
    };
    let body = || rows_in(&g, (fr + 1, rows), (over + fh, over + vh), over, false);
    let top = || rows_in(&g, (1, fr), (0., fh), 0., true);
    let mut panes = vec![Pane {
        c: (c0, c1),
        rows: body(),
        by: (left, over),
        at: [LEFT + fw, TOP + fh, vw - fw, vh - fh],
        still: (false, false),
    }];
    if fr > 0 {
        panes.push(Pane {
            c: (c0, c1),
            rows: top(),
            by: (left, 0.),
            at: [LEFT + fw, TOP, vw - fw, fh],
            still: (false, true),
        });
    }
    if fc > 0 {
        panes.push(Pane {
            c: (1, fc),
            rows: body(),
            by: (0., over),
            at: [LEFT, TOP + fh, fw, vh - fh],
            still: (true, false),
        });
    }
    if fc > 0 && fr > 0 {
        panes.push(Pane { c: (1, fc), rows: top(), by: (0., 0.), at: [LEFT, TOP, fw, fh], still: (true, true) });
    }
    let list: Vec<Addr> = panes
        .iter()
        .flat_map(|n| n.rows.iter().flat_map(move |r| (n.c.0..=n.c.1).map(move |c| Addr { s, c, r: r.r })))
        .collect();
    st.book.calc(&list);
    p.rect(0., BAR, w, h, t.pane);
    for n in &panes {
        pane(p, st, &g, n);
    }
    if fc > 0 {
        p.rect(LEFT + fw - 1., TOP, 1.5, vh, t.mid);
    }
    if fr > 0 {
        p.rect(LEFT, TOP + fh - 1., vw, 1.5, t.mid);
    }

    // Letters and numbers.
    p.rect(0., BAR, w, HEAD, t.well);
    p.rect(0., TOP, LEFT, h - HEAD, t.well);
    p.rect(0., TOP - 1., w, 1., t.line);
    p.rect(LEFT - 1., BAR, 1., h, t.line);
    let holds = |c: u32| sel.is_some_and(|r| (r.c0..=r.c1).contains(&c));
    for (c0, c1, by, x0) in [(c0, c1, left, fw), (1, fc, 0., 0.)] {
        let end = if x0 == 0. && fc > 0 && c1 == fc { fw } else { vw };
        p.clip(LEFT + x0, BAR, end - x0, HEAD, |p| {
            for c in c0..=c1 {
                let (mut x, cw) = (LEFT + edge(c) - by, edge(c + 1) - edge(c));
                if let Some(f) = g.flow.as_ref().filter(|f| matches!(f.kind, Kind::Same)) {
                    x += f.right(c, edge(c), x0 == 0. && fc > 0).unwrap_or(0.).clamp(-vw, vw) * g.left;
                }
                if cw == 0. {
                    // A thicker line where a column is hidden.
                    p.rect(x - 2., BAR + 3., 3., HEAD - 6., t.mid);
                    continue;
                }
                let hot = p.hit([x, BAR, cw, HEAD], Act::Head(c));
                if holds(c) || hot {
                    p.rect(x, BAR, cw - 1., HEAD - 1., t.raise.opacity(if holds(c) { 1. } else { 0.5 }));
                }
                p.rect(x + cw - 1., BAR + 5., 1., HEAD - 10., t.line);
                let c_ink = if holds(c) { t.text } else { t.mid };
                p.text(&letters(c), x + cw / 2., BAR, HEAD, St(12.5, if holds(c) { 700 } else { 500 }, c_ink), Al::C);
                p.hit([x + cw - 5., BAR, 9., HEAD], Act::Edge(c));
            }
        });
    }
    // Row numbers go along with a filter only: elsewhere they count on from the top.
    let along = g.flow.as_ref().is_some_and(|f| matches!(f.kind, Kind::Same));
    let ruled = st.book.tabs[s as usize].sieve.as_ref().filter(|x| !x.rules.is_empty()).map(|x| x.r0 + 1..=x.r1);
    let solid = p.fade;
    for (list, y0, y1) in [(body(), fh, vh), (top(), 0., fh)] {
        p.clip(0., TOP + y0, LEFT, y1 - y0, |p| {
            for row in list.iter().filter(|r| along || !r.ghost) {
                let r = row.r;
                let y = TOP + row.y + if along { row.dy } else { 0. };
                p.fade = if along { solid * row.fade } else { solid };
                if row.dy != 0. && along {
                    p.rect(0., y, LEFT - 1., RH, t.well);
                }
                let on = sel.is_some_and(|s| (s.r0..=s.r1).contains(&r));
                let hot = p.hit([0., y, LEFT, RH], Act::Side(r));
                if on || hot {
                    p.rect(0., y, LEFT - 1., RH - 1., t.raise.opacity(if on { 1. } else { 0.5 }));
                }
                // Blue in a filtered list, and a mark where rows are hidden, as in Excel.
                let blue = ruled.as_ref().is_some_and(|x| x.contains(&r));
                let c = match (on, blue) {
                    (_, true) => ink(st.light(), 0),
                    (true, _) => t.text,
                    _ => t.mid,
                };
                if !row.ghost && g.gone.binary_search(&(r + 1)).is_ok() {
                    p.rect(LEFT - 12., y + RH - 2., 11., 2., ink(st.light(), 0));
                }
                p.text(&r.to_string(), LEFT - 9., y, RH, St(12.5, if on { 700 } else { 500 }, c), Al::R);
            }
        });
    }
    p.fade = solid;
    st.flow = g.flow;
    // Scroll bars.
    let (x, y) = (w - EDGE, TOP + vh);
    p.rect(x, BAR, EDGE, h, t.well);
    p.rect(0., y, w, EDGE, t.well);
    if full.1 > vh {
        let (len, at) = bar(vh, full.1, over);
        let hot = p.hit([x, TOP, EDGE, vh], Act::Tall) || matches!(st.grab, Some(Grab::Tall(_)));
        let k = st.motion.ease(Id::Slider(3), f32::from(u8::from(hot)), 0.04, 2.);
        p.round(x + 3. - k, TOP + at, 6. + 2. * k, len, 3. + k, t.text.opacity(0.35 + 0.25 * k));
    }
    if full.0 > vw {
        let (len, at) = bar(vw, full.0, left);
        let hot = p.hit([LEFT, y, vw, EDGE], Act::Wide) || matches!(st.grab, Some(Grab::Wide(_)));
        let k = st.motion.ease(Id::Slider(4), f32::from(u8::from(hot)), 0.04, 2.);
        p.round(LEFT + at, y + 3. - k, len, 6. + 2. * k, 3. + k, t.text.opacity(0.35 + 0.25 * k));
    }
}
