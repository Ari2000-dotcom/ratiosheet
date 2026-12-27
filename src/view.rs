//! Draws the fixed containers: the Excel block with its boxes, strike pairs and list of choices.
#![allow(clippy::too_many_arguments, clippy::needless_range_loop)]
use crate::{
    book::{SEEN, TALL, WIDE},
    calc::{Addr, V, letters},
    draw::{Al, Painter, St},
    grid,
    motion::Id,
    sheet::{Choice, Field, ROWS, Sheet, date, help, known},
    state::{Act, Grab, State},
    tools,
};
use gpui::Hsla;

pub const GAP: f32 = 6.;
/// A container never gets narrower than this; fewer are shown in a small window.
const MIN_W: f32 = 500.;
const MAX_W: f32 = 640.;
/// Column letters above, row numbers at the left, as in Excel.
const LET: f32 = 16.;
const SIDE: f32 = 26.;
// Heights halfway between the first design and the Excel file (its rows are 21, 21, 23, 27 and 23 for pairs).
const HEAD: f32 = 24.;
const INPUT: f32 = 28.;
const BEST: f32 = 32.;
const RATIO: f32 = 32.;
const TOP: f32 = LET + HEAD + INPUT + BEST + RATIO;
/// Where the strike rows begin, from the top of the window's content.
pub fn rows_top() -> f32 {
    grid::BAR + GAP + TOP
}
pub const RH: f32 = 25.;
const FOOT: f32 = 84.;
pub const ITEM: f32 = 28.;
pub const LIST: usize = 9;
/// Column widths of the Excel file, DV to EB.
const COLS: [f32; 7] = [14.7, 9.3, 9.1, 10.1, 9.1, 9.1, 9.1];
const DASH: &str = "\u{2013}";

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
}

fn containers(p: &mut Painter, st: &mut State, w: f32, low: f32) {
    let t = p.t;
    let n = shown(w);
    let top = grid::BAR + GAP;
    let cw = ((w - GAP * (n + 1) as f32) / n as f32).min(MAX_W);
    let ch = low - top - GAP;
    st.shown = n;
    st.view = ch - TOP - FOOT;
    st.width = cw;

    let mut open = None;
    if let Some(e) = &mut st.edit {
        let sheet = &st.book.blocks[e.at];
        let list = sheet.choices(e.field, e.typed.then_some(e.text.as_str()), st.today);
        let r = cell(e.field, cw);
        let lw = r[2].max(if matches!(e.field, Field::Script) { 232. } else { 150. });
        let rows = list.len().clamp(1, LIST);
        e.top = e.top.min(list.len().saturating_sub(LIST));
        let left = GAP + e.at as f32 * (cw + GAP);
        let x = (left + r[0]).min(left + cw - lw);
        open = Some(([x, top + r[1] + r[3] + 2., lw, rows as f32 * ITEM + 8.], list));
    }
    let mouse = p.mouse;
    if open.as_ref().is_some_and(|(r, _)| p.over(*r)) {
        p.mouse = None;
    }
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
        container(p, st, i, GAP + i as f32 * (cw + GAP), top, cw, ch);
    }
    st.follow = false;
    if full > view {
        let (len, at) = bar(view, full, st.scroll);
        let (x, y) = (GAP + (n - 1) as f32 * (cw + GAP) + edges(cw)[7], top + TOP);
        let hot = p.hit([x - 10., y, 10., view], Act::Bar) || matches!(st.grab, Some(Grab::Bar(_)));
        let k = st.motion.ease(Id::Slider(0), f32::from(u8::from(hot)), 0.04, 2.);
        let wide = 4. + 3. * k;
        p.round(x - wide - 2., y + at, wide, len, wide / 2., t.text.opacity(0.35 + 0.25 * k));
    }
    p.mouse = mouse;
    if let (Some((r, list)), Some(e)) = (open, &st.edit) {
        let (c, y) = place(e.at, e.field);
        let k = st.motion.open(Id::List(e.at, c * 8 + y), 0., 0.12);
        p.opening(k, -6., |p| choices(p, r, &list, e.sel, e.top, e.field, e.typed));
    }
}

fn edges(w: f32) -> [f32; 8] {
    let unit = (w - SIDE) / COLS.iter().sum::<f32>();
    let mut x = [SIDE; 8];
    for i in 0..7 {
        x[i + 1] = (x[i] + COLS[i] * unit).round();
    }
    x[7] = w;
    x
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
fn cell(f: Field, w: f32) -> [f32; 4] {
    let x = edges(w);
    let (k, r) = slot(f);
    let (y, h) = if r == 4 { (LET + HEAD, INPUT) } else { (LET + HEAD + INPUT + BEST, RATIO) };
    [x[k as usize], y, x[k as usize + 1] - x[k as usize], h]
}

fn container(p: &mut Painter, st: &mut State, i: usize, ox: f32, oy: f32, w: f32, h: f32) {
    let t = p.t;
    let s = st.book.blocks[i].clone();
    let x = edges(w).map(|v| v + ox);
    let ratio = st.book.ratio;
    let col = |k: usize| SEEN + i as u32 * WIDE + k as u32;
    let at = |k: usize, r: u32| Addr { s: ratio, c: col(k), r };

    // Rows in view, worked out all together.
    let pairs = s.pairs().len();
    let view = st.view;
    let first = (st.scroll / RH) as usize;
    let last = (first + (view / RH) as usize + 2).min(pairs);
    let by = i as u32 * WIDE;
    let help = |c: &str, r: u32| Addr { s: ratio, c: crate::calc::column(c).unwrap_or(1) + by, r };
    let mut list: Vec<Addr> = (5..=6).flat_map(|r| (0..7).map(move |k| (k, r))).map(|(k, r)| at(k, r)).collect();
    list.extend(["EO", "ER", "FD", "FG"].map(|c| help(c, 6)));
    for r in (first..last).map(|n| 7 + n as u32) {
        list.extend((0..7).map(|k| at(k, r)));
        list.extend(["EO", "EP", "EQ", "ER", "ES", "ET", "FD", "FG"].map(|c| help(c, r)));
    }
    let foot_top = i as u32 * TALL;
    let synth = st.book.synth;
    list.extend((1..=TALL).flat_map(|r| (2..=9).map(move |c| Addr { s: synth, c, r: foot_top + r })));
    st.book.calc(&list);

    p.round(ox, oy, w, h, 8., t.pane);
    p.corners(ox, oy, w, LET, [8., 8., 0., 0.], t.well);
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
    p.rect(x[0], y, x[7] - x[0], HEAD, t.head[0]);
    for (k, name) in ["Symbol", "Expiry", "Type", "Start", "End", "Step", "Diff"].iter().enumerate() {
        p.hit([x[k], y, x[k + 1] - x[k], HEAD], Act::Cell(ratio, col(k), 3));
        p.text(name, (x[k] + x[k + 1]) / 2., y, HEAD, St(12.5, 600, t.head[1]), Al::C);
    }

    // A value, or a dash where there is no price.
    let show = |st: &mut State, a: Addr| match st.book.get(a) {
        V::Err(_) | V::Blank => None,
        _ => Some(st.book.show(a, 9)),
    };
    let y = y + HEAD + INPUT;
    p.rect(x[0], y, x[7] - x[0], BEST, t.best[0]);
    for k in 0..7 {
        let r = [x[k], y, x[k + 1] - x[k], BEST];
        if p.hit(r, Act::Cell(ratio, col(k), 5)) {
            p.rect(r[0], r[1], r[2], r[3], t.focus.opacity(0.1));
        }
        let mid = (x[k] + x[k + 1]) / 2.;
        let name = ["Synthetic", "Best avg", "Best rise", "EXP", "Best avg", "Best rise", "EXP"][k];
        if k % 3 == 0 && k > 0 {
            p.text(name, mid, y, BEST, St(12.5, 500, t.best[1]), Al::C);
            continue;
        }
        p.text(name, mid, y + 1., 14., St(11., 500, t.best[1]), Al::C);
        let v = show(st, at(k, 5)).unwrap_or(DASH.into());
        p.text(&v, mid, y + 14., 17., St(14., 700, t.best[1]), Al::C);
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
        let v = show(st, at(k, 6)).unwrap_or(DASH.into());
        p.text(&v, r[0] + r[2] / 2., y, RATIO, St(14., if k == 0 { 700 } else { 600 }, c[1]), Al::C);
    }
    p.rect(x[0], oy + LET + HEAD, x[7] - x[0], INPUT, t.input[0]);
    for f in crate::sheet::FIELDS {
        input(p, st, i, f, &s, ox, oy, w);
    }
    rows(p, st, i, &x, oy + TOP, first..last, pairs);
    foot(p, st, i, &s, ox, oy + h - FOOT, w);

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

fn input(p: &mut Painter, st: &State, i: usize, f: Field, s: &Sheet, ox: f32, oy: f32, w: f32) {
    let t = p.t;
    let [cx, cy, cw, ch] = cell(f, w);
    let r = [ox + cx, oy + cy, cw, ch];
    let hot = p.hit(r, Act::Edit(i, f));
    let ink = if let Field::Qty(g, _) = f { t.ratio[g as usize][1] } else { t.input[1] };
    let style = St(14., 600, ink);
    let mid = r[0] + cw / 2.;
    if let Some(e) = st.edit.as_ref().filter(|e| e.at == i && e.field == f) {
        let bad = e.typed && !e.text.is_empty() && s.choices(f, Some(&e.text), st.today).is_empty();
        p.frame(r[0] + 1., r[1] + 1., cw - 2., ch - 2., 3., t.well, if bad { t.bad } else { t.focus });
        let style = St(14., 600, t.text);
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
    // A line under each box says it can be changed; under the mouse a frame grows out of it.
    p.rect(r[0] + 8., r[1] + ch - 4., cw - 16., 1., ink.opacity(0.35 * (1. - k)));
    if k > 0. {
        let bg = t.focus.opacity(0.12 * k);
        p.frame(r[0] + 1., r[1] + 1., cw - 2., ch - 2., 3., bg, ink.opacity(0.6 * k));
    }
    let text = s.text(f);
    let size = if p.width(&text, style) > cw - if arrow { 26. } else { 8. } { 12.5 } else { 14. };
    p.text(&text, if arrow { mid - 7. } else { mid }, r[1], ch, St(size, 600, ink), Al::C);
    if arrow {
        let (ax, ay) = (r[0] + cw - 11., r[1] + ch / 2.);
        p.stroke([(ax - 4., ay - 2.), (ax, ay + 2.), (ax + 4., ay - 2.)].into_iter().map(Some), 1.6, ink);
    }
}

fn rows(p: &mut Painter, st: &mut State, i: usize, x: &[f32; 8], y0: f32, seen: std::ops::Range<usize>, pairs: usize) {
    let t = p.t;
    let ratio = st.book.ratio;
    let by = i as u32 * WIDE;
    let (view, scroll) = (st.view, st.scroll);
    // Is a number in one helper column above the mark in row 6, as the Excel file's own rules ask?
    let above = |st: &mut State, c: &str, r: u32| {
        let c = crate::calc::column(c).unwrap_or(1) + by;
        let v = [r, 6].map(|r| st.book.get(Addr { s: ratio, c, r }));
        matches!(v, [V::Num(a), V::Num(b)] if a > b)
    };
    let one = |st: &mut State, c: &str, r: u32| {
        st.book.get(Addr { s: ratio, c: crate::calc::column(c).unwrap_or(1) + by, r }) == V::Num(1.)
    };
    p.clip(x[0] - SIDE, y0, x[7] - x[0] + SIDE, view, |p| {
        // One plain area for each column, then grid lines: as calm as the sheet, and quick to draw.
        let end = (pairs as f32 * RH - scroll).clamp(0., view);
        p.rect(x[0], y0, x[1] - x[0], end, t.pair[0]);
        for g in 0..2 {
            let c = 1 + 3 * g;
            p.rect(x[c], y0, x[c + 3] - x[c], end, t.ratio[g][2]);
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
            for g in 0..2 {
                p.rect(x[1 + 3 * g], y + RH - 1., x[4 + 3 * g] - x[1 + 3 * g], 1., t.ratio[g][4]);
            }
            if p.over([x[0], y, x[7] - x[0], RH]) {
                p.rect(x[0], y, x[7] - x[0], RH, t.focus.opacity(0.08));
            }
            for k in 0..7 {
                let a = Addr { s: ratio, c: SEEN + by + k as u32, r };
                let b = [x[k], y, x[k + 1] - x[k], RH];
                p.hit(b, Act::Cell(ratio, a.c, r));
                if k == 0 {
                    let v = st.book.show(a, 11);
                    p.text(&v, (x[0] + x[1]) / 2., y, RH - 1., St(14., 600, t.pair[1]), Al::C);
                    continue;
                }
                let g = (k - 1) / 3;
                let mut ink = t.ratio[g][3];
                let light = match (k - 1) % 3 {
                    0 => above(st, ["EO", "ER"][g], r).then_some(0),
                    1 if above(st, ["FD", "FG"][g], r) => Some(1),
                    1 => (one(st, ["EP", "ES"][g], r) && one(st, ["EQ", "ET"][g], r)).then_some(2),
                    _ => None,
                };
                let real = !matches!(st.book.get(a), V::Err(_) | V::Blank);
                if let Some(l) = light.filter(|_| real) {
                    p.rect(b[0] + 1., y, b[2] - 1., RH - 1., t.lights[l][0]);
                    ink = t.lights[l][1];
                }
                let v = if real { st.book.show(a, 9) } else { DASH.into() };
                // A new number lights up for a moment.
                let new = st.motion.glow(a, &v);
                if new > 0. && real {
                    p.rect(b[0] + 1., y, b[2] - 1., RH - 1., ink.opacity(0.24 * new));
                }
                let style = St(14., if real { 500 } else { 400 }, if real { ink } else { ink.opacity(0.55) });
                p.text(&v, b[0] + b[2] - 12., y, RH - 1., style, Al::R);
            }
        }
        for g in 0..2 {
            for k in 1 + 3 * g..4 + 3 * g {
                p.rect(x[k], y0, 1., end, t.ratio[g][4]);
            }
        }
    });
}

/// Length and place of the scroll bar.
pub fn bar(view: f32, full: f32, scroll: f32) -> (f32, f32) {
    let len = (view * view / full).max(36.).min(view);
    (len, scroll / (full - view).max(1.) * (view - len))
}

/// Synthetic future at ATM and two strikes either side, with the best price to buy and to sell marked. Every
/// number is a cell of the SYNTHETIC sheet.
fn foot(p: &mut Painter, st: &mut State, i: usize, s: &Sheet, ox: f32, y: f32, w: f32) {
    let t = p.t;
    let synth = st.book.synth;
    let top_row = i as u32 * TALL;
    let at = |c: u32, r: u32| Addr { s: synth, c, r: top_row + r };
    let pairs = s.pairs().len();
    p.rect(ox, y, w, 1., t.line);
    let priced = matches!(st.book.get(at(2, 3)), V::Num(_));
    let (note, bad) = if pairs == 0 {
        ("No pair fits: widen Start to End".to_string(), true)
    } else if s.expiry < st.today {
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
    p.text(&note, ox + 26. + tw, top, 20., St(13., 400, if bad { t.bad } else { t.mid }), Al::L);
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
                p.round(b[0], b[1], b[2], b[3], 4., t.focus);
            } else if hot {
                p.round(b[0], b[1], b[2], b[3], 4., t.focus.opacity(0.14));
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
                p.round(b[0], b[1], b[2], b[3], 4., t.text.opacity(0.2 * new));
            }
            let style = match row {
                0 if n == 2 => St(13., 700, t.text),
                0 => St(13., 500, t.mid),
                _ if mark => St(13.5, 700, t.pane),
                _ if real => St(13.5, 500, t.text),
                _ => St(13.5, 400, t.dim),
            };
            p.text(&text, x, ly, 19., style, Al::C);
            if st.sel == a && st.typing.is_none() {
                grid::ring(p, [b[0], b[1], b[2], b[3]], if mark { t.bad } else { t.focus }, 2.);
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
