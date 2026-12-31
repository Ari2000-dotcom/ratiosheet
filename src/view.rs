//! Draws the fixed containers: the Excel block with its boxes, strike pairs and list of choices.
#![allow(clippy::too_many_arguments, clippy::needless_range_loop)]
use crate::{
    book::{SEEN, TALL, WIDE, helpers},
    calc::{Addr, V, letters},
    draw::{Al, Painter, St},
    grid,
    motion::Id,
    sheet::{Choice, Field, ROWS, Sheet, date, help, known},
    state::{Act, Grab, State},
    tools,
};
use gpui::Hsla;

pub const GAP: f32 = 8.;
/// How round the corners of the areas are.
pub const EDGE: f32 = 4.;
/// A container never gets narrower than this; fewer are shown in a small window.
const MIN_W: f32 = 500.;
/// Column letters above, row numbers at the left, as in Excel.
const LET: f32 = 16.;
pub const SIDE: f32 = 26.;
// Heights halfway between the first design and the Excel file (its rows are 21, 21, 23, 27 and 23 for pairs).
pub const HEAD: f32 = 24.;
pub const INPUT: f32 = 28.;
pub const BEST: f32 = 42.;
pub const RATIO: f32 = 32.;
const TOP: f32 = LET + HEAD + INPUT + BEST + RATIO;
/// Where the strike rows begin, from the top of the window's content.
pub fn rows_top() -> f32 {
    grid::BAR + GAP + STRIP + GAP + TOP
}
pub const RH: f32 = 25.;
pub const FOOT: f32 = 84.;
/// The strip above the containers: spot prices, straddles and India VIX.
pub const STRIP: f32 = 76.;
const VIX_W: f32 = 124.;
pub const ITEM: f32 = 28.;
pub const LIST: usize = 9;
/// Column widths of the Excel file, DV to EB.
pub const COLS: [f32; 7] = [14.7, 9.3, 9.1, 10.1, 9.1, 9.1, 9.1];
pub const DASH: &str = "\u{2013}";

pub fn shown(w: f32) -> usize {
    (((w - GAP) / (MIN_W + GAP)) as usize).clamp(1, 3)
}

pub fn draw(p: &mut Painter, st: &mut State, w: f32, h: f32) {
    let t = p.t;
    st.move_on();
    p.rect(0., 0., w, h, t.bg);
    let low = h - grid::TABS;
    // What lies under an open list must not react to the mouse.
    let mouse = p.mouse;
    let menu = tools::menu(p, st, w, h, false).is_some_and(|r| p.over(r));
    let ask = tools::ask(p, st, w, h, false).is_some_and(|r| p.over(r));
    let sift = crate::sieve::panel(p, st, w, h, false).is_some_and(|r| p.over(r));
    let all = if menu || ask || sift { None } else { mouse };
    p.mouse = all;
    let over = grid::functions(p, st, w, low, false).is_some_and(|r| p.over(r));
    if over || p.over([0., 0., w, grid::BAR]) {
        p.mouse = None;
    }
    p.clip(0., grid::BAR, w, low - grid::BAR, |p| {
        if st.tab == st.book.ratio {
            containers(p, st, w, low);
        } else {
            grid::sheet(p, st, w, low - grid::BAR);
        }
    });
    p.mouse = all;
    grid::tabs(p, st, w, low);
    grid::formula_bar(p, st, w, low);
    grid::functions(p, st, w, low, true);
    p.mouse = if menu || sift { None } else { mouse };
    tools::ask(p, st, w, h, true);
    p.mouse = mouse;
    crate::sieve::panel(p, st, w, h, true);
    tools::menu(p, st, w, h, true);
    tools::tip(p, st, w);
    crate::start::draw(p, st, w, h);
}

fn containers(p: &mut Painter, st: &mut State, w: f32, low: f32) {
    let t = p.t;
    let n = shown(w);
    let top = grid::BAR + GAP + STRIP + GAP;
    let cw = (w - GAP * (n + 1) as f32) / n as f32;
    let ch = low - top - GAP;
    st.shown = n;
    st.view = ch - TOP - FOOT;
    st.width = cw;

    // All containers scroll as one sheet, so a row stands at the same height in each.
    let pairs = (0..n).map(|i| st.book.blocks[i].pairs().len()).max().unwrap_or(0);
    let (view, full) = (st.view, pairs as f32 * RH);
    st.full = full;
    if st.follow && st.sel.s == st.book.ratio && st.sel.r >= 7 {
        let y = (st.sel.r - 7) as f32 * RH;
        st.scroll = st.scroll.min(y).max(y + RH - view);
    }
    st.scroll = st.scroll.clamp(0., (full - view).max(0.));
    for i in 0..n {
        measure(p, st, i, cw);
    }

    let open = st.edit.as_ref().map(|e| (e.at, cell(e.field, &st.cols[e.at].x))).and_then(|(at, r)| {
        let left = GAP + at as f32 * (cw + GAP);
        offered(st, [left + r[0], top + r[1], r[2], r[3]], left + cw)
    });
    let mouse = p.mouse;
    if open.as_ref().is_some_and(|(r, _)| p.over(*r)) {
        p.mouse = None;
    }
    strip(p, st, n, w);
    for i in 0..n {
        container(p, st, i, GAP + i as f32 * (cw + GAP), top, cw, ch);
    }
    st.follow = false;
    if full > view {
        let (len, at) = bar(view, full, st.scroll);
        let (x, y) = (GAP + (n - 1) as f32 * (cw + GAP) + cw, top + TOP);
        let hot = p.hit([x - 10., y, 10., view], Act::Bar) || matches!(st.grab, Some(Grab::Bar(_)));
        let k = st.motion.ease(Id::Slider(0), f32::from(u8::from(hot)), 0.04, 2.);
        let wide = 4. + 3. * k;
        p.round(x - wide - 2., y + at, wide, len, wide / 2., t.text.opacity(0.35 + 0.25 * k));
    }
    p.mouse = mouse;
    show_offered(p, st, open);
}
type Offered = Option<([f32; 4], Vec<Choice>)>;
/// The list of the open box, and its place under it: `r` is the box, `end` the right edge it must keep inside.
pub fn offered(st: &mut State, r: [f32; 4], end: f32) -> Offered {
    let e = st.edit.as_mut()?;
    let list = st.book.blocks[e.at].offer(e.field, e.typed.then_some(e.text.as_str()), st.today, st.live);
    let w = r[2].max(if matches!(e.field, Field::Script) { 232. } else { 150. });
    let rows = list.len().clamp(1, LIST);
    e.top = e.top.min(list.len().saturating_sub(LIST));
    Some(([r[0].min(end - w), r[1] + r[3] + 2., w, rows as f32 * ITEM + 8.], list))
}
pub fn show_offered(p: &mut Painter, st: &State, open: Offered) {
    if let (Some((r, list)), Some(e)) = (open, &st.edit) {
        let (c, y) = place(e.at, e.field);
        let k = st.motion.open(Id::List(e.at, c * 8 + y), 0., 0.12);
        p.opening(k, -6., |p| choices(p, r, &list, e.sel, e.top, e.field, e.typed));
    }
}

/// Columns of one container, made to fit what stands in them.
#[derive(Clone, Default)]
pub struct Cols {
    /// The container and the width they were measured for.
    of: Option<(Sheet, f32)>,
    /// Room each column needs with letters of full size. It only grows until the container or the window changes,
    /// so the columns do not shake with every price.
    need: [f32; 7],
    /// Where the columns begin, and where the last one ends.
    x: [f32; 8],
    /// Size of the letters: 1, or less when even the best widths are too narrow for full size.
    k: f32,
}

/// Shares out the width `w` as in the Excel file. A column that needs more takes it from those with room to spare;
/// when there is not enough of that, all letters get smaller by the same measure. So nothing ever overlaps.
fn fit(need: &[f32; 7], w: f32) -> ([f32; 8], f32) {
    let room = w - SIDE;
    let unit = room / COLS.iter().sum::<f32>();
    let base = COLS.map(|c| c * unit);
    let lack: f32 = (0..7).map(|i| (need[i] - base[i]).max(0.)).sum();
    let spare: f32 = (0..7).map(|i| (base[i] - need[i]).max(0.)).sum();
    let all: f32 = need.iter().sum();
    let k = if lack > spare { room / all } else { 1. };
    let give = if lack > 0. { lack / spare.max(0.001) } else { 0. };
    let (mut x, mut at) = ([SIDE; 8], SIDE);
    for i in 0..7 {
        at += match need[i] {
            n if k < 1. => n * k,
            n if n > base[i] => n,
            n => base[i] - (base[i] - n) * give,
        };
        x[i + 1] = at.round();
    }
    x[7] = w;
    (x, k)
}

/// Works out the cells of container `i` that are in view, and from their texts the widths of its columns.
fn measure(p: &mut Painter, st: &mut State, i: usize, w: f32) {
    let s = st.book.blocks[i].clone();
    let ratio = st.book.ratio;
    let by = i as u32 * WIDE;
    let at = |k: usize, r: u32| Addr { s: ratio, c: SEEN + by + k as u32, r };
    // Rows in view, worked out all together.
    let seen = seen(st, s.pairs().len());
    let help = |c: &str, r: u32| Addr { s: ratio, c: crate::calc::column(c).unwrap_or(1) + by, r };
    let mut list: Vec<Addr> = (5..=6).flat_map(|r| (0..7).map(move |k| (k, r))).map(|(k, r)| at(k, r)).collect();
    list.extend(["EO", "ER", "FD", "FG"].map(|c| help(c, 6)));
    for r in seen.clone().map(|n| 7 + n as u32) {
        list.extend((0..7).map(|k| at(k, r)));
        list.extend(["EO", "EP", "EQ", "ER", "ES", "ET", "FD", "FG"].map(|c| help(c, r)));
    }
    let foot_top = i as u32 * TALL;
    let synth = st.book.synth;
    list.extend((1..=TALL).flat_map(|r| (2..=9).map(move |c| Addr { s: synth, c, r: foot_top + r })));
    st.book.calc(&list);

    let mut cols = std::mem::take(&mut st.cols[i]);
    if cols.of.as_ref().is_none_or(|(o, ow)| *o != s || *ow != w) {
        cols = Cols { of: Some((s.clone(), w)), ..Cols::default() };
    }
    let ink = p.t.text;
    let mut need = |k: usize, text: &str, size: f32, weight: u16, more: f32| {
        cols.need[k] = cols.need[k].max(p.width(text, St(size, weight, ink)) + more);
    };
    for k in 0..7 {
        need(k, HEADS[k], 12.5, 600, 8.);
        need(k, BESTS[k], if k % 3 == 0 && k > 0 { 12.5 } else { 11.5 }, 500, 8.);
        if let Some(v) = shown_text(st, at(k, 5)).filter(|_| k % 3 != 0 || k == 0) {
            need(k, &v, 16., 700, 8.);
        }
        if let Some(v) = shown_text(st, at(k, 6)).filter(|_| k % 3 == 0) {
            need(k, &v, 14., 700, 8.);
        }
        for r in seen.clone().map(|n| 7 + n as u32) {
            match shown_text(st, at(k, r)) {
                Some(v) if k == 0 => need(k, &v, 14., 600, 10.),
                Some(v) => need(k, &v, 14., 500, PAD + 9.),
                None => {}
            }
        }
    }
    for f in crate::sheet::FIELDS {
        // A very long script name gets smaller letters instead of all the room.
        let text: String = s.text(f).chars().take(12).collect();
        need(slot(f).0 as usize, &text, 14., 600, if f == Field::Script { ARROW } else { 10. });
    }
    (cols.x, cols.k) = fit(&cols.need, w);
    st.cols[i] = cols;
}
/// Free room at the right of a number, and beside the script name for its arrow.
pub const PAD: f32 = 12.;
const ARROW: f32 = 26.;
pub const HEADS: [&str; 7] = ["Symbol", "Expiry", "Type", "Start", "End", "Step", "Diff"];
pub const BESTS: [&str; 7] = ["Synthetic", "Best avg", "Best rise", "EXP", "Best avg", "Best rise", "EXP"];

/// Strike rows in view.
fn seen(st: &State, pairs: usize) -> std::ops::Range<usize> {
    let first = (st.scroll / RH) as usize;
    first..(first + (st.view / RH) as usize + 2).min(pairs)
}
/// The text of a cell, or nothing where there is no price.
pub fn shown_text(st: &mut State, a: Addr) -> Option<String> {
    match st.book.get(a) {
        V::Err(_) | V::Blank => None,
        _ => Some(st.book.show(a, if a.r >= 7 && (a.c - SEEN) % WIDE == 0 { 11 } else { 9 })),
    }
}

fn slot(f: Field) -> (u32, u32) {
    match f {
        Field::Script => (0, 4),
        Field::Expiry => (1, 4),
        Field::Kind => (2, 4),
        Field::Start => (3, 4),
        Field::End => (4, 4),
        Field::Step => (5, 4),
        Field::Diff => (6, 4),
        Field::Qty(g, l) => (1 + 3 * u32::from(g) + u32::from(l), 6),
    }
}
/// Column and row of a box on the RATIO sheet.
pub fn place(i: usize, f: Field) -> (u32, u32) {
    let (k, r) = slot(f);
    (SEEN + i as u32 * WIDE + k, r)
}
/// Place of a box inside its container.
fn cell(f: Field, x: &[f32; 8]) -> [f32; 4] {
    let (k, r) = slot(f);
    let (y, h) = if r == 4 { (LET + HEAD, INPUT) } else { (LET + HEAD + INPUT + BEST, RATIO) };
    [x[k as usize], y, x[k as usize + 1] - x[k as usize], h]
}

fn container(p: &mut Painter, st: &mut State, i: usize, ox: f32, oy: f32, w: f32, h: f32) {
    let t = p.t;
    let s = st.book.blocks[i].clone();
    let (x, z) = (st.cols[i].x.map(|v| v + ox), st.cols[i].k);
    let ratio = st.book.ratio;
    let col = |k: usize| SEEN + i as u32 * WIDE + k as u32;
    let at = |k: usize, r: u32| Addr { s: ratio, c: col(k), r };

    let pairs = s.pairs().len();
    let view = st.view;

    p.round(ox, oy, w, h, EDGE, t.pane);
    p.corners(ox, oy, w, LET, [EDGE, EDGE, 0., 0.], t.well);
    p.rect(ox, oy + LET, SIDE, h - LET - FOOT, t.well);
    let near = |k: usize| st.sel.s == ratio && st.area().c0 <= col(k) && col(k) <= st.area().c1;
    for k in 0..7 {
        let c = if near(k) { t.text } else { t.dim };
        p.text(&letters(col(k)), (x[k] + x[k + 1]) / 2., oy, LET, St(11., if near(k) { 700 } else { 500 }, c), Al::C);
    }
    let mut y = oy + LET;
    let area = st.area();
    for (r, h) in [(3, HEAD), (4, INPUT), (5, BEST), (6, RATIO)] {
        let on = st.sel.s == ratio && near_block(st.sel.c, i) && area.r0 <= r && r <= area.r1;
        p.text(
            &r.to_string(),
            ox + SIDE / 2.,
            y,
            h,
            St(11., if on { 700 } else { 500 }, if on { t.text } else { t.dim }),
            Al::C,
        );
        y += h;
    }

    let y = oy + LET;
    p.rect(x[0], y, x[7] - x[0], HEAD, t.pane);
    for (k, name) in HEADS.iter().enumerate() {
        p.hit([x[k], y, x[k + 1] - x[k], HEAD], Act::Cell(ratio, col(k), 3));
        p.text(name, (x[k] + x[k + 1]) / 2., y, HEAD, St(12. * z, 500, t.mid), Al::C);
    }

    let y = y + HEAD + INPUT;
    p.rect(x[0], y, x[7] - x[0], BEST, t.best[0]);
    for k in 0..7 {
        let r = [x[k], y, x[k + 1] - x[k], BEST];
        if p.hit(r, Act::Cell(ratio, col(k), 5)) {
            p.rect(r[0], r[1], r[2], r[3], t.focus.opacity(0.1));
        }
        let mid = (x[k] + x[k + 1]) / 2.;
        let name = BESTS[k];
        if k % 3 == 0 && k > 0 {
            p.text(name, mid, y, BEST, St(12.5 * z, 500, t.best[1].opacity(0.85)), Al::C);
            continue;
        }
        p.text(name, mid, y + 5., 14., St(11.5 * z, 500, t.best[1].opacity(0.85)), Al::C);
        let v = shown_text(st, at(k, 5)).unwrap_or(DASH.into());
        p.text(&v, mid, y + 19., 19., St(16. * z, 700, t.best[1]), Al::C);
    }

    let y = y + BEST;
    for k in [0usize, 3, 6] {
        let r = [x[k], y, x[k + 1] - x[k], RATIO];
        let c = if k == 0 { t.date } else { [t.ratio[k / 3 - 1][0], t.ratio[k / 3 - 1][1]] };
        if k > 0 {
            p.rect(x[k - 2], y, x[k + 1] - x[k - 2], RATIO, c[0]);
        } else {
            p.rect(r[0], r[1], r[2], r[3], c[0]);
        }
        if p.hit(r, Act::Cell(ratio, col(k), 6)) {
            p.rect(r[0], r[1], r[2], r[3], t.focus.opacity(0.1));
        }
        let v = shown_text(st, at(k, 6)).unwrap_or(DASH.into());
        p.text(&v, r[0] + r[2] / 2., y, RATIO, St(14. * z, if k == 0 { 700 } else { 600 }, c[1]), Al::C);
    }
    p.rect(x[0], oy + LET + HEAD, x[7] - x[0], INPUT, t.input[0]);
    for y in [oy + LET + HEAD, oy + LET + HEAD + INPUT - 1.] {
        p.rect(x[0], y, x[7] - x[0], 1., t.line);
    }
    for f in crate::sheet::FIELDS {
        let [cx, cy, cw, ch] = cell(f, &st.cols[i].x);
        input(p, st, i, f, &s, [ox + cx, oy + cy, cw, ch], z, slot(f).0 == 6);
    }
    rows(p, st, i, &[0, 1], &x, z, oy + TOP, seen(st, pairs), pairs);
    foot(p, st, i, &s, ox, oy + h - FOOT, w);
    p.frame(ox, oy, w, h, EDGE, t.line.opacity(0.), t.line);

    // Selection, and the cells of a formula being typed.
    let place = |c: u32, r: u32| -> Option<[f32; 4]> {
        let k = c.checked_sub(col(0)).filter(|k| *k < 7)? as usize;
        let (y, h) = match r {
            3 => (LET, HEAD),
            4 => (LET + HEAD, INPUT),
            5 => (LET + HEAD + INPUT, BEST),
            6 => (LET + HEAD + INPUT + BEST, RATIO),
            _ => (TOP + (r.max(7) - 7) as f32 * RH - st.scroll, RH),
        };
        Some([x[k], oy + y, x[k + 1] - x[k], h])
    };
    let st = &*st;
    let ring = |p: &mut Painter, r: crate::calc::Rng, c: Hsla, wash: f32, own: bool| {
        let (a, b) = (r.c0.max(col(0)), r.c1.min(col(6)));
        let (top, end) = (r.r0.max(3), r.r1.min(6 + pairs.max(1) as u32));
        if r.s != ratio || a > b || top > end {
            return;
        }
        let (Some(a), Some(b)) = (place(a, top), place(b, end)) else { return };
        let clip = if top >= 7 { oy + TOP } else { oy };
        p.clip(ox, clip, w, oy + TOP + view - clip, |p| {
            let r = [a[0] + 1., a[1] + 1., b[0] + b[2] - a[0] - 1., b[1] + b[3] - a[1] - 1.];
            // Scrolling carries the frame along; only a move to another cell is eased.
            let by = if top >= 7 { st.scroll } else { 0. };
            let r = if own { grid::gliding(st, ratio, r, (0., by)) } else { r };
            if wash > 0. {
                p.rect(r[0], r[1], r[2] - 1., r[3] - 1., c.opacity(wash));
            }
            grid::ring(p, r, c, 2.);
        });
    };
    if st.edit.is_none() && st.sel.s == ratio && st.tab == ratio {
        ring(p, area, t.focus, if area.w() * area.h() > 1 { 0.16 } else { 0. }, true);
    }
    for (r, c) in grid::marks(st) {
        ring(p, r, c, 0.16, false);
    }
    if let Some(ty) = &st.typing
        && ty.at.s == ratio
        && ty.at.r >= 3
        && let Some(r) = place(ty.at.c, ty.at.r)
        && (ty.at.r < 7 || r[1] >= oy + TOP - 1. && r[1] + r[3] <= oy + TOP + view + 1.)
    {
        grid::typing(p, st, r, ox + w - r[0]);
    }
}
fn near_block(c: u32, i: usize) -> bool {
    (SEEN + i as u32 * WIDE..SEEN + i as u32 * WIDE + 7).contains(&c)
}

/// One box: `r` is its place, `z` the size of the letters, `last` whether nothing follows at its right.
pub fn input(p: &mut Painter, st: &State, i: usize, f: Field, s: &Sheet, r: [f32; 4], z: f32, last: bool) {
    let t = p.t;
    let [_, _, cw, ch] = r;
    let hot = p.hit(r, Act::Edit(i, f));
    let ink = if let Field::Qty(g, _) = f { t.ratio[g as usize % 2][1] } else { t.input[1] };
    let style = St(14. * z, 600, ink);
    let mid = r[0] + cw / 2.;
    if let Some(e) = st.edit.as_ref().filter(|e| e.at == i && e.field == f) {
        let bad = e.typed && !e.text.is_empty() && s.offer(f, Some(&e.text), st.today, st.live).is_empty();
        p.frame(r[0], r[1], cw, ch, 0., t.pane, if bad { t.bad } else { t.focus });
        let style = St(14. * z, 600, t.text);
        let tw = p.width(&e.text, style);
        // A long name keeps its end in view.
        let left = if tw > cw - 14. { r[0] + cw - 7. - tw } else { mid - tw / 2. };
        let show = e.text.clone();
        p.clip(r[0] + 4., r[1], cw - 8., ch, |p| {
            if !e.typed {
                p.rect(left - 2., r[1] + 5., tw + 4., ch - 10., t.raise);
            }
            p.text(&show, left, r[1], ch, style, Al::L);
        });
        if e.typed {
            p.rect((left + tw + 1.).min(r[0] + cw - 5.), r[1] + 6., 1.5, ch - 12., t.focus);
        }
        return;
    }
    let arrow = f == Field::Script;
    let (c, y) = slot(f);
    let k = st.motion.ease(Id::Box(i, c, y), f32::from(u8::from(hot)), 0.035, 2.);
    // One flat row of fields, parted by thin lines. The one under the mouse lights up, with a line below it.
    if !last {
        let part = if y == 4 { t.line } else { ink.opacity(0.18) };
        p.rect(r[0] + cw - 1., r[1], 1., ch, part);
    }
    if k > 0. {
        let wide = if last { cw } else { cw - 1. };
        p.rect(r[0], r[1], wide, ch, t.focus.opacity(0.12 * k));
        p.rect(r[0], r[1] + ch - 2., wide, 2., t.focus.opacity(k));
    }
    let text = s.text(f);
    let free = cw - if arrow { ARROW - 4. } else { 6. } * z;
    let size = style.0 * (free / p.width(&text, style).max(1.)).min(1.);
    p.text(&text, if arrow { mid - 7. * z } else { mid }, r[1], ch, St(size, 600, ink), Al::C);
    if arrow {
        let (ax, ay) = (r[0] + cw - 11. * z, r[1] + ch / 2.);
        p.stroke([(ax - 4., ay - 2.), (ax, ay + 2.), (ax + 4., ay - 2.)].into_iter().map(Some), 1.6, ink);
    }
}

/// What the rules of the Excel file say about a price of ratio `g`: `k` is 0 for bid, 1 for ask and 2 for EXP. The answer is
/// one of the lights: 0 the best average, 1 the best rise, 2 a dip between two rows.
pub fn light(st: &mut State, i: usize, g: usize, k: usize, r: u32) -> Option<usize> {
    let [avg, under, over, rise] = helpers(g);
    let s = st.book.ratio;
    let mut num = |c: &str, r: u32| {
        let a = Addr { s, c: crate::calc::column(c).unwrap_or(1) + i as u32 * WIDE, r };
        if let V::Num(n) = st.book.get(a) { Some(n) } else { None }
    };
    // Is it above the mark in row 6? A rise of nothing is none: with the market closed bid and ask are the same, and every
    // row would light up.
    match k {
        0 => matches!((num(avg, r), num(avg, 6)), (Some(a), Some(b)) if a > b).then_some(0),
        1 if matches!((num(rise, r), num(rise, 6)), (Some(a), Some(b)) if a > b && a != 0.) => Some(1),
        1 => (num(under, r) == Some(1.) && num(over, r) == Some(1.)).then_some(2),
        _ => None,
    }
}
/// Ground and ink of a light. A dip is common, so on dark grounds it stays softer than the best value.
pub fn lit(t: &crate::theme::Theme, l: usize) -> [Hsla; 2] {
    let [ground, ink] = t.lights[l];
    if l == 2 && t.pane.l < 0.5 { [ground.opacity(0.17), ground] } else { [ground, ink] }
}

/// The strike rows of index `i` with its ratios `gs`; `x` has the left edge of each column and the end of the last.
pub fn rows(
    p: &mut Painter,
    st: &mut State,
    i: usize,
    gs: &[usize],
    x: &[f32],
    z: f32,
    y0: f32,
    seen: std::ops::Range<usize>,
    pairs: usize,
) {
    let t = p.t;
    let ratio = st.book.ratio;
    let by = i as u32 * WIDE;
    let (view, scroll) = (st.view, st.scroll);
    let right = x[3 * gs.len() + 1];
    // Column on the sheet of the column `k` here.
    let col = |k: usize| SEEN + by + if k == 0 { 0 } else { (1 + 3 * gs[(k - 1) / 3] + (k - 1) % 3) as u32 };
    p.clip(x[0] - SIDE, y0, right - x[0] + SIDE, view, |p| {
        // One plain area for each column, then grid lines: as calm as the sheet, and quick to draw.
        let end = (pairs as f32 * RH - scroll).clamp(0., view);
        p.rect(x[0], y0, x[1] - x[0], end, t.pair[0]);
        for (n, g) in gs.iter().enumerate() {
            p.rect(x[1 + 3 * n], y0, x[4 + 3 * n] - x[1 + 3 * n], end, t.ratio[g % 2][2]);
        }
        // A shorter container keeps counting its rows beside the longer ones.
        let first = (scroll / RH) as usize;
        let all = (st.full / RH) as usize;
        for n in first..(first + (view / RH) as usize + 2).min(all) {
            let y = y0 + n as f32 * RH - scroll;
            let r = 7 + n as u32;
            let on = st.sel.s == ratio && near_block(st.sel.c, i) && (st.area().r0..=st.area().r1).contains(&r);
            p.text(
                &r.to_string(),
                x[0] - SIDE / 2.,
                y,
                RH - 1.,
                St(11., if on { 700 } else { 500 }, if on { t.text } else { t.dim }),
                Al::C,
            );
            if !seen.contains(&n) {
                continue;
            }
            p.rect(x[0], y + RH - 1., x[1] - x[0], 1., t.pair[1].opacity(0.14));
            for (n, g) in gs.iter().enumerate() {
                p.rect(x[1 + 3 * n], y + RH - 1., x[4 + 3 * n] - x[1 + 3 * n], 1., t.ratio[g % 2][4]);
            }
            if p.over([x[0], y, right - x[0], RH]) {
                p.rect(x[0], y, right - x[0], RH, t.focus.opacity(0.08));
            }
            for k in 0..=3 * gs.len() {
                let a = Addr { s: ratio, c: col(k), r };
                let b = [x[k], y, x[k + 1] - x[k], RH];
                p.hit(b, Act::Cell(ratio, a.c, r));
                if k == 0 {
                    let v = st.book.show(a, 11);
                    p.text(&v, (x[0] + x[1]) / 2., y, RH - 1., St(14. * z, 600, t.pair[1]), Al::C);
                    continue;
                }
                let g = gs[(k - 1) / 3];
                let mut ink = t.ratio[g % 2][3];
                let real = !matches!(st.book.get(a), V::Err(_) | V::Blank);
                if real && let Some(l) = light(st, i, g, (k - 1) % 3, r) {
                    let [ground, own] = lit(&t, l);
                    p.round(b[0] + 3., y + 1., b[2] - 6., RH - 3., 2., ground);
                    ink = own;
                }
                let v = if real { st.book.show(a, 9) } else { DASH.into() };
                // A new number lights up for a moment.
                let new = st.motion.glow(a, &v);
                if new > 0. && real {
                    p.round(b[0] + 3., y + 1., b[2] - 6., RH - 3., 2., ink.opacity(0.2 * new));
                }
                let style = St(14. * z, if real { 500 } else { 400 }, if real { ink } else { ink.opacity(0.55) });
                p.text(&v, b[0] + b[2] - PAD * z, y, RH - 1., style, Al::R);
            }
        }
        for n in 0..gs.len() {
            p.rect(x[1 + 3 * n], y0, 1., end, t.line);
        }
    });
}

/// Above the containers: for each its spot price and the straddles from ATM -2 to ATM +2 with the lowest marked, and at
/// the end India VIX. The numbers are cells of the SYNTHETIC sheet and of the index prices in MarketWatch.
fn strip(p: &mut Painter, st: &mut State, n: usize, w: f32) {
    let t = p.t;
    let y = grid::BAR + GAP;
    let synth = st.book.synth;
    // Names and spot at the left, then the names of the lines, then the five strikes.
    let name_w = 56.;
    let cw = (w - VIX_W - GAP * (n + 2) as f32) / n as f32;
    let spot_w = if cw < 430. { 112. } else { 134. };
    for i in 0..n {
        let ox = GAP + i as f32 * (cw + GAP);
        let at = |c: u32, r: u32| Addr { s: synth, c, r: i as u32 * TALL + r };
        p.round(ox, y, cw, STRIP, EDGE, t.pane);
        let script = st.book.blocks[i].script.clone();
        let name = called(&script);
        big(
            p,
            st,
            at(2, 3),
            name,
            &crate::feed::spot(&script),
            [ox, y, spot_w, STRIP],
            Some(Act::Cell(synth, 2, at(2, 3).r)),
        );

        let left = ox + spot_w;
        p.corners(left, y, cw - spot_w, STRIP, [0., EDGE, EDGE, 0.], t.best[0]);
        p.rect(left, y, 1., STRIP, t.line);
        p.frame(ox, y, cw, STRIP, EDGE, t.line.opacity(0.), t.line);
        let (soft, ink) = (t.best[1].opacity(0.85), t.best[1]);
        p.text("Strike", left + 10., y + 26., 18., St(12., 400, soft), Al::L);
        p.text("Straddle", left + 10., y + 46., 21., St(12., 600, ink), Al::L);
        let from = left + name_w + 6.;
        let col = (ox + cw - 4. - from) / 5.;
        let low = st.book.get(at(2, 9));
        // From ATM outwards, so that equal prices favour the strike nearest to ATM.
        let best =
            [2u32, 1, 3, 0, 4].into_iter().find(|k| matches!(low, V::Num(_)) && st.book.get(at(5 + k, 9)) == low);
        for k in 0..5u32 {
            let x = from + (k as f32 + 0.5) * col;
            let atm = k == 2;
            let place = ["\u{2212}2", "\u{2212}1", "ATM", "+1", "+2"][k as usize];
            p.text(place, x, y + 9., 16., St(11., if atm { 700 } else { 500 }, if atm { ink } else { soft }), Al::C);
            for (r, ly, h) in [(2, y + 26., 18.), (9, y + 46., 21.)] {
                let a = at(5 + k, r);
                let b = [x - col / 2. + 1.5, ly, col - 3., h];
                let hot = p.hit(b, Act::Cell(synth, a.c, a.r));
                let real = matches!(st.book.get(a), V::Num(_));
                let text = if real { st.book.show(a, 9) } else { DASH.into() };
                let mark = r == 9 && best == Some(k);
                if mark {
                    p.round(b[0], b[1], b[2], b[3], 2., t.low[0]);
                } else if hot {
                    p.round(b[0], b[1], b[2], b[3], 2., t.focus.opacity(0.14));
                }
                let new = if r == 2 || mark || !real { 0. } else { st.motion.glow(a, &text) };
                if new > 0. {
                    p.round(b[0], b[1], b[2], b[3], 2., ink.opacity(0.2 * new));
                }
                let mut style = match r {
                    2 => St(12.5, if atm { 700 } else { 500 }, if atm { ink } else { soft }),
                    _ if mark => St(13.5, 700, t.low[1]),
                    _ => St(13.5, 600, ink),
                };
                style.0 *= ((col - 11.) / p.width(&text, style).max(1.)).min(1.);
                p.text(&text, x, ly, h, style, Al::C);
                if st.sel == a && st.typing.is_none() {
                    grid::ring(p, b, t.focus, 2.);
                }
            }
        }
    }
    let ox = w - GAP - VIX_W;
    p.frame(ox, y, VIX_W, STRIP, EDGE, t.pane, t.line);
    big(p, st, st.book.vix(), "India VIX", crate::feed::VIX, [ox, y, VIX_W, STRIP], None);
}
pub fn called(script: &str) -> &str {
    match script {
        "BSX" => "SENSEX",
        "BKX" => "BANKEX",
        s => s,
    }
}
/// A name, its price in large letters, and how far that is above or below the close of the day before.
pub fn big(p: &mut Painter, st: &mut State, a: Addr, name: &str, topic: &str, r: [f32; 4], act: Option<Act>) {
    let t = p.t;
    let left = r[0] + 14.;
    let hot = act.is_some_and(|act| p.hit(r, act));
    let last = if let V::Num(n) = st.book.get(a) { Some(n) } else { None };
    let text = if last.is_some() { st.book.show(a, 9) } else { DASH.into() };
    let new = if last.is_some() { st.motion.glow(a, &text) } else { 0. };
    let wash = (0.2 * new).max(if hot { 0.12 } else { 0. });
    if wash > 0. {
        p.round(r[0] + 3., r[1] + 3., r[2] - 6., r[3] - 6., 5., t.focus.opacity(wash));
    }
    let change = last.and_then(|n| st.change(topic, n));
    // Without a close to compare with, the two lines stand in the middle.
    let down = if change.is_some() { 0. } else { 9. };
    let price = St(21., 700, if last.is_some() { t.text } else { t.dim });
    for (text, y, h, mut style) in [(name, 7., 15., St(12., 500, t.mid)), (text.as_str(), 22., 26., price)] {
        style.0 *= ((r[2] - 24.) / p.width(text, style).max(1.)).min(1.);
        p.text(text, left, r[1] + y + down, h, style, Al::L);
    }
    if let Some((by, part)) = change {
        let (text, ink) = match moved(by, part) {
            (text, 1) => (text, t.good),
            (text, -1) => (text, t.bad),
            (text, _) => (text, t.mid),
        };
        let mut style = St(11.5, 600, ink);
        style.0 *= ((r[2] - 28.) / p.width(&text, style).max(1.)).min(1.);
        let w = p.width(&text, style) + 10.;
        p.round(left - 2., r[1] + 51., w, 17., 2., ink.opacity(0.12));
        p.text(&text, left + 3., r[1] + 51., 17., style, Al::L);
    }
    if st.sel == a && st.typing.is_none() {
        grid::ring(p, [r[0] + 2., r[1] + 2., r[2] - 4., r[3] - 4.], t.focus, 2.);
    }
}
/// "+103.25 (+0.41%)", and whether that is up (1), down (-1) or neither.
pub fn moved(by: f64, part: f64) -> (String, i32) {
    let way = if by.abs() < 0.005 { 0 } else { by.signum() as i32 };
    let sign = ["-", "", "+"][(way + 1) as usize];
    (format!("{sign}{:.2} ({sign}{:.2}%)", by.abs(), part.abs()), way)
}

/// Length and place of the scroll bar.
pub fn bar(view: f32, full: f32, scroll: f32) -> (f32, f32) {
    let len = (view * view / full).max(36.).min(view);
    (len, scroll / (full - view).max(1.) * (view - len))
}

/// Synthetic future at ATM and two strikes either side, with the best price to buy and to sell marked. Every
/// number is a cell of the SYNTHETIC sheet.
pub fn foot(p: &mut Painter, st: &mut State, i: usize, s: &Sheet, ox: f32, y: f32, w: f32) {
    let t = p.t;
    let synth = st.book.synth;
    let top_row = i as u32 * TALL;
    let at = |c: u32, r: u32| Addr { s: synth, c, r: top_row + r };
    let pairs = s.pairs().len();
    p.rect(ox, y, w, 1., t.line);
    let priced = matches!(st.book.get(at(2, 3)), V::Num(_));
    let (note, bad) = if pairs == 0 {
        ("No pair fits: widen Start to End".to_string(), true)
    } else if s.expiry < st.live {
        (format!("{} has expired", date(s.expiry)), true)
    } else if pairs == ROWS {
        (format!("First {ROWS} pairs only"), true)
    } else if !known(&s.script) {
        (format!("{}: set strikes yourself", s.script), false)
    } else if let Some(n) = st.feed_note(&s.script, s.expiry) {
        n
    } else if priced && matches!(st.book.get(at(2, 6)), V::Num(_)) {
        ("Sample prices from 24 Dec".into(), false)
    } else {
        ("No prices yet".into(), false)
    };
    let top = y + 5.;
    let tw = p.text("Synthetic future", ox + 14., top, 20., St(13., 600, t.text), Al::L);
    let style = St(11.5, 500, if bad { t.bad } else { t.mid });
    let nw = p.width(&note, style);
    p.round(ox + 24. + tw, top + 1.5, nw + 12., 17., 2., style.2.opacity(0.1));
    p.text(&note, ox + 30. + tw, top + 1.5, 17., style, Al::L);
    let count = format!("{pairs} pair{}", if pairs == 1 { "" } else { "s" });
    p.text(&count, ox + w - 14., top, 20., St(13., 400, t.mid), Al::R);

    let line = |n: f32| top + 20. + 19. * n;
    for (n, name) in ["Strike", "Buy", "Sell"].iter().enumerate() {
        p.text(name, ox + 14., line(n as f32), 19., St(13., 400, t.mid), Al::L);
    }
    let col = (w - 62. - 8.) / 5.;
    // From ATM outwards, so that equal prices favour the strike nearest to ATM.
    let best = [(7, 7), (8, 8)].map(|(r, b)| {
        let b = st.book.get(at(2, b));
        [2u32, 1, 3, 0, 4].into_iter().find(|n| matches!(b, V::Num(_)) && st.book.get(at(5 + n, r)) == b)
    });
    for n in 0..5u32 {
        let x = ox + 62. + (n as f32 + 0.5) * col;
        for (row, r) in [2, 7, 8].into_iter().enumerate() {
            let a = at(5 + n, r);
            let ly = line(row as f32);
            let b = [x - col / 2. + 3., ly + 0.5, col - 6., 18.];
            let hot = p.hit([b[0], ly, b[2], 19.], Act::Cell(synth, a.c, a.r));
            let v = st.book.get(a);
            let real = matches!(v, V::Num(_));
            let mark = row > 0 && best[row - 1] == Some(n);
            if mark {
                p.round(b[0], b[1], b[2], b[3], 2., t.focus.opacity(0.14));
            } else if hot {
                p.round(b[0], b[1], b[2], b[3], 2., t.focus.opacity(0.14));
            }
            let place = ["ATM \u{2212}2", "ATM \u{2212}1", "ATM", "ATM +1", "ATM +2"][n as usize];
            let text = match (real, row) {
                (true, 0) if n == 2 => format!("{} ATM", st.book.show(a, 9)),
                (true, _) => st.book.show(a, 9),
                (false, 0) => place.into(),
                _ => DASH.into(),
            };
            let new = if mark || !real { 0. } else { st.motion.glow(a, &text) };
            if new > 0. {
                p.round(b[0], b[1], b[2], b[3], 2., t.text.opacity(0.2 * new));
            }
            let style = match row {
                0 if n == 2 => St(13., 700, t.text),
                0 => St(13., 500, t.mid),
                _ if mark => St(13.5, 700, t.focus),
                _ if real => St(13.5, 500, t.text),
                _ => St(13.5, 400, t.dim),
            };
            p.text(&text, x, ly, 19., style, Al::C);
            if st.sel == a && st.typing.is_none() {
                grid::ring(p, [b[0], b[1], b[2], b[3]], t.focus, 2.);
            }
        }
    }
}

fn choices(p: &mut Painter, r: [f32; 4], list: &[Choice], sel: usize, top: usize, f: Field, typed: bool) {
    let t = p.t;
    let [x, y, w, h] = r;
    p.round(x + 1., y + 3., w, h, 6., gpui::black().opacity(0.35));
    p.frame(x, y, w, h, 6., t.pane, t.line);
    p.hit(r, Act::None);
    if list.is_empty() {
        p.text(help(f), x + 10., y + 4., ITEM, St(13., 500, t.bad), Al::L);
        return;
    }
    for (n, c) in list.iter().enumerate().skip(top).take(LIST) {
        let iy = y + 4. + (n - top) as f32 * ITEM;
        let row = [x + 4., iy, w - 8., ITEM];
        let hot = p.hit(row, Act::Pick(n));
        if n == sel || hot {
            p.round(row[0], iy, row[2], ITEM, 4., if n == sel { t.raise } else { t.raise.opacity(0.5) });
        }
        let lw = p.text(&c.label, x + 12., iy, ITEM, St(14., if n == sel { 600 } else { 500 }, t.text), Al::L);
        let hint = if n == sel && typed && c.hint.is_empty() { "Enter" } else { c.hint.as_str() };
        if lw + p.width(hint, St(12.5, 400, t.dim)) + 34. < w {
            p.text(hint, x + w - 14., iy, ITEM, St(12.5, 400, t.dim), Al::R);
        }
    }
    if list.len() > LIST {
        let (len, at) = bar(h - 8., list.len() as f32 * ITEM, top as f32 * ITEM);
        p.round(x + w - 5., y + 4. + at, 3., len, 1.5, t.dim);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn up_and_down_in_words() {
        assert_eq!(moved(103.25, 0.4111), ("+103.25 (+0.41%)".into(), 1));
        assert_eq!(moved(-0.5, -3.6), ("-0.50 (-3.60%)".into(), -1));
        assert_eq!(moved(-0.0001, -0.0), ("0.00 (0.00%)".into(), 0));
    }

    /// At every window width each column has the room its text needs, and all of them fill the container.
    #[test]
    fn columns_never_overlap() {
        let long = [98., 79., 79., 62., 79., 79., 62.];
        for need in [long, [40.; 7], [150., 40., 40., 40., 40., 40., 40.], [98., 90., 90., 90., 90., 90., 90.]] {
            for w in 500..2600 {
                let (x, k) = fit(&need, w as f32);
                assert!(x[0] == SIDE && x[7] == w as f32 && k > 0.5 && k <= 1., "{w} {k}");
                for i in 0..7 {
                    // Edges stand on whole pixels.
                    assert!(x[i + 1] - x[i] >= need[i] * k - 1.01, "{w} {i} {x:?} {k}");
                }
            }
        }
        // With room to spare the widths are those of the Excel file and the letters have full size.
        let (x, k) = fit(&[40.; 7], 640.);
        assert!(k == 1. && ((x[1] - x[0]) / (x[2] - x[1]) - COLS[0] / COLS[1]).abs() < 0.03);
        assert_eq!(fit(&long, 632.).1, 1.);
    }
}
