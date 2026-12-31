//! The second window: a board that compares many ratios of an index. It looks and works like the containers of the first
//! window, with the same boxes, rows and lights; only the number of ratios differs. All is cells of the RATIO sheet, right
//! of those of the containers.
use crate::{
    book::{SEEN, WIDE, helpers},
    calc::{Addr, column},
    draw::{Al, Painter, St},
    grid,
    motion::Id,
    sheet::{FIELDS, Field},
    state::{Act, Grab, State},
    tools,
    view::{
        self, BEST, BESTS, COLS, DASH, EDGE, FOOT, GAP, HEAD, HEADS, INPUT, PAD, RATIO, RH, SIDE, STRIP, bar, called,
        lit, shown_text,
    },
};

/// The row that chooses the indices.
const BAR: f32 = 44.;
/// Room for the spot price at the left of a panel.
const SPOT: f32 = 134.;
/// Width the strike pairs and each ratio like to have.
const PAIR: f32 = 112.;
const EACH: f32 = 206.;
/// A panel is at least as wide as its row of buttons needs.
const LEAST: f32 = 560.;
/// Everything may get this much smaller before a panel gives way.
const SMALL: f32 = 0.8;
/// Ratios with a button of their own, 1:2 to this.
const LAST: i32 = 10;

/// Where the strike rows begin, from the top of the window's content.
pub fn rows_top() -> f32 {
    BAR + STRIP + GAP + HEAD + INPUT + BEST + RATIO
}

/// Which of the wanted indices find room in a window of width `w`, each with its left edge and width. `list` has them
/// with the number of their ratios.
fn plan(list: &[(usize, usize)], w: f32) -> Vec<(usize, f32, f32)> {
    let least = |n: usize| (SIDE + PAIR + EACH * n as f32).max(LEAST);
    let mut full = GAP;
    let mut take = vec![];
    for (i, n) in list {
        full += least(*n) * SMALL + GAP;
        if full > w && !take.is_empty() {
            break;
        }
        take.push((*i, least(*n)));
    }
    let all: f32 = take.iter().map(|x| x.1).sum();
    let room = w - GAP * (take.len() + 1) as f32;
    let mut x = GAP;
    take.into_iter()
        .map(|(i, n)| {
            let one = (i, x, room * n / all);
            x += one.2 + GAP;
            one
        })
        .collect()
}

pub fn draw(p: &mut Painter, st: &mut State, w: f32, h: f32) {
    let t = p.t;
    st.move_on();
    p.rect(0., 0., w, h, t.bg);
    let low = h - grid::TABS;
    let all = p.mouse;
    if tools::ask(p, st, w, h, false).is_some_and(|r| p.over(r)) {
        p.mouse = None;
    }
    let list: Vec<(usize, usize)> =
        (0..3).filter(|i| st.boards[*i]).map(|i| (i, st.book.blocks[i].qty.len() - 2)).collect();
    let plan = plan(&list, w);
    let here: Vec<usize> = plan.iter().map(|x| x.0).collect();
    // The box being changed went away with its panel or its ratio.
    if let Some(e) = &st.edit
        && (!here.contains(&e.at)
            || matches!(e.field, Field::Qty(g, _) if g as usize >= st.book.blocks[e.at].qty.len()))
    {
        st.edit = None;
    }

    st.view = (low - rows_top() - FOOT - GAP).max(RH);
    // All panels scroll together.
    let most = here.iter().map(|i| st.book.blocks[*i].pairs().len()).max().unwrap_or(0);
    st.full = most as f32 * RH;
    st.scroll = st.scroll.clamp(0., (st.full - st.view).max(0.));

    // The list of the open box lies over everything; what is under it does not react to the mouse.
    let laid: Vec<Laid> = plan.iter().map(|(i, x, pw)| lay(p, st, *i, *x, *pw)).collect();
    let open = st.edit.as_ref().map(|e| (e.at, e.field)).and_then(|(at, f)| {
        let l = laid.iter().find(|l| l.i == at)?;
        view::offered(st, l.boxed(f)?, l.x[l.x.len() - 1])
    });
    let mouse = p.mouse;
    if open.as_ref().is_some_and(|(r, _)| p.over(*r)) {
        p.mouse = None;
    }
    top(p, st, &here);
    for l in &laid {
        panel(p, st, l, low - GAP);
    }
    if st.full > st.view {
        let (len, at) = bar(st.view, st.full, st.scroll);
        let (x, y) = (w - GAP, rows_top());
        let hot = p.hit([x - 10., y, 10., st.view], Act::Bar) || matches!(st.grab, Some(Grab::Bar(_)));
        let k = st.motion.ease(Id::Slider(0), f32::from(u8::from(hot)), 0.04, 2.);
        let wide = 4. + 3. * k;
        p.round(x - wide - 2., y + at, wide, len, wide / 2., t.text.opacity(0.35 + 0.25 * k));
    }
    foot(p, st, here.first().copied(), w, low);
    p.mouse = mouse;
    view::show_offered(p, st, open);
    p.mouse = all;
    tools::ask(p, st, w, h, true);
}

/// The indices to show.
fn top(p: &mut Painter, st: &State, here: &[usize]) {
    let t = p.t;
    let mut x = GAP;
    for i in 0..3 {
        let name = called(&st.book.blocks[i].script);
        let on = st.boards[i];
        let style = St(13., 600, if on { t.text } else { t.mid });
        let pw = 34. + p.width(name, style) + 12.;
        let hot = p.hit([x, 8., pw, 28.], Act::Board(i));
        p.frame(x, 8., pw, 28., EDGE, if on { t.pane } else { t.bg }, if hot { t.focus } else { t.line });
        // A box with a tick, as this is a choice of several.
        let (bx, by) = (x + 11., 15.);
        p.frame(bx, by, 14., 14., 2., if on { t.focus } else { t.well }, if on { t.focus } else { t.dim });
        if on {
            let tick = [(bx + 3.5, by + 7.), (bx + 6., by + 9.8), (bx + 10.5, by + 4.5)];
            p.stroke(tick.map(Some).into_iter(), 1.8, t.pane);
        }
        p.text(name, x + 34., 8., 28., style, Al::L);
        x += pw + 8.;
        if on && !here.contains(&i) {
            x += p.text("needs a wider window", x, 8., 28., St(12., 500, t.bad), Al::L) + 12.;
        }
    }
}

/// Where everything of one panel stands.
struct Laid {
    i: usize,
    /// The further ratios of the index.
    gs: Vec<usize>,
    /// Columns: the pairs, then three for each ratio; and the end of the last.
    x: Vec<f32>,
    /// The seven boxes of the index. With two ratios they stand right above the columns, as in the first window.
    f: Vec<f32>,
    /// Size of the letters.
    z: f32,
    seen: std::ops::Range<usize>,
}
impl Laid {
    /// Place of a box in the window.
    fn boxed(&self, f: Field) -> Option<[f32; 4]> {
        let y = BAR + STRIP + GAP + HEAD;
        if let Field::Qty(g, l) = f {
            let k = 1 + 3 * self.gs.iter().position(|x| *x == g as usize)? + l as usize;
            return Some([self.x[k], y + INPUT + BEST, self.x[k + 1] - self.x[k], RATIO]);
        }
        let k = FIELDS.iter().position(|x| *x == f)?;
        Some([self.f[k], y, self.f[k + 1] - self.f[k], INPUT])
    }
}
/// Shares out a width by the widths of the Excel file, on whole pixels.
fn share(units: &[f32], from: f32, w: f32) -> Vec<f32> {
    let all: f32 = units.iter().sum();
    let mut at = 0.;
    let mut x = vec![from];
    for u in units {
        at += u;
        x.push((from + w * at / all).round());
    }
    x
}

/// Works out the cells in view, and from their texts the places and the size of the letters.
fn lay(p: &Painter, st: &mut State, i: usize, ox: f32, w: f32) -> Laid {
    let s = st.book.blocks[i].clone();
    let (ratio, by) = (st.book.ratio, i as u32 * WIDE);
    let gs: Vec<usize> = (2..s.qty.len()).collect();
    let first = (st.scroll / RH) as usize;
    let seen = first..(first + (st.view / RH) as usize + 2).min(s.pairs().len());
    let at = |k: usize, r: u32| Addr { s: ratio, c: SEEN + by + k as u32, r };
    let help = |c: &str, r: u32| Addr { s: ratio, c: column(c).unwrap_or(1) + by, r };
    let mut list = vec![at(0, 5), at(0, 6)];
    for g in &gs {
        let h = helpers(*g);
        list.extend((1..=3).flat_map(|k| [at(k + 3 * g, 5), at(k + 3 * g, 6)]));
        list.extend([help(h[0], 6), help(h[3], 6)]);
        for r in seen.clone().map(|n| 7 + n as u32) {
            list.extend((1..=3).map(|k| at(k + 3 * g, r)));
            list.extend(h.map(|c| help(c, r)));
        }
    }
    list.extend(seen.clone().map(|n| at(0, 7 + n as u32)));
    st.book.calc(&list);

    let units: Vec<f32> = COLS[..1].iter().chain(gs.iter().flat_map(|_| &COLS[1..4])).copied().collect();
    let (x, f) = (share(&units, ox + SIDE, w - SIDE), share(&COLS, ox + SIDE, w - SIDE));
    let f = if gs.len() == 2 { x.clone() } else { f };
    // Letters get smaller for all alike when the longest text asks for it.
    let ink = p.t.text;
    let mut z = 1f32;
    let mut need = |text: &str, size: f32, weight: u16, room: f32| {
        z = z.min(room / p.width(text, St(size, weight, ink)).max(1.));
    };
    for (k, field) in FIELDS[..7].iter().enumerate() {
        let text: String = s.text(*field).chars().take(12).collect();
        need(&text, 14., 600, f[k + 1] - f[k] - if k == 0 { 26. } else { 10. });
    }
    if !gs.is_empty() {
        for n in seen.clone() {
            need(&st.book.show(at(0, 7 + n as u32), 11), 14., 600, x[1] - x[0] - 10.);
        }
        for (n, g) in gs.iter().enumerate() {
            for k in 1..=3 {
                let room = x[k + 1 + 3 * n] - x[k + 3 * n];
                for r in seen.clone().map(|n| 7 + n as u32) {
                    if let Some(v) = shown_text(st, at(k + 3 * g, r)) {
                        need(&v, 14., 500, room - PAD - 9.);
                    }
                }
                if let Some(v) = shown_text(st, at(k + 3 * g, 5)).filter(|_| k < 3) {
                    need(&v, 16., 700, room - 8.);
                }
            }
        }
    }
    Laid { i, gs, x, f, z: z.max(0.6), seen }
}

fn panel(p: &mut Painter, st: &mut State, l: &Laid, low: f32) {
    let t = p.t;
    let (i, x, z) = (l.i, &l.x, l.z);
    let s = st.book.blocks[i].clone();
    let (ratio, by) = (st.book.ratio, i as u32 * WIDE);
    let at = |k: usize, r: u32| Addr { s: ratio, c: SEEN + by + k as u32, r };
    let (ox, end) = (x[0] - SIDE, x[x.len() - 1]);
    let w = end - ox;
    let clear = t.line.opacity(0.);

    // Above, as in the first window: the spot price, and beside it a button for each ratio instead of the straddles.
    let y = BAR;
    p.round(ox, y, w, STRIP, EDGE, t.pane);
    let spot = Addr { s: st.book.synth, c: 2, r: i as u32 * crate::book::TALL + 3 };
    view::big(p, st, spot, called(&s.script), &crate::feed::spot(&s.script), [ox, y, SPOT, STRIP], None);
    let left = ox + SPOT;
    p.corners(left, y, w - SPOT, STRIP, [0., EDGE, EDGE, 0.], t.best[0]);
    p.rect(left, y, 1., STRIP, t.line);
    p.frame(ox, y, w, STRIP, EDGE, clear, t.line);
    let ink = t.best[1];
    p.text("Ratios", left + 12., y + 9., 18., St(12., 600, ink), Al::L);
    p.text("Click to add or take away", left + 58., y + 9., 18., St(12., 400, ink.opacity(0.85)), Al::L);
    let (gap, own) = (4., 50.);
    let bw = ((w - SPOT - 24. - own) / (LAST - 1) as f32 - gap).clamp(24., 54.);
    let (mut bx, y) = (left + 12., y + 36.);
    for n in 2..=LAST {
        let on = s.qty[2..].contains(&[n, 1]);
        let hot = p.hit([bx, y, bw, 27.], Act::Toggle(i, n));
        let k = st.motion.ease(Id::Pick(i, n), f32::from(u8::from(hot)), 0.035, 2.);
        p.frame(bx, y, bw, 27., 2., if on { t.low[0] } else { clear }, ink.opacity(0.28 + 0.5 * k));
        let style = St(12.5, if on { 700 } else { 500 }, if on { t.low[1] } else { ink });
        p.text(&format!("1:{n}"), bx + bw / 2., y, 27., style, Al::C);
        bx += bw + gap;
    }
    let hot = p.hit([bx, y, own, 27.], Act::Own(i));
    p.frame(bx, y, own, 27., 2., clear, ink.opacity(if hot { 0.78 } else { 0.28 }));
    p.text("Other", bx + own / 2., y, 27., St(12.5, 500, ink), Al::C);

    // The container itself, row by row the same as in the first window.
    let y = BAR + STRIP + GAP;
    p.round(ox, y, w, low - y, EDGE, t.pane);
    p.corners(ox, y, SIDE, low - y - FOOT, [EDGE, 0., 0., 0.], t.well);
    let mut line = y;
    for (r, h) in [(3, HEAD), (4, INPUT), (5, BEST), (6, RATIO)] {
        p.text(&r.to_string(), ox + SIDE / 2., line, h, St(11., 500, t.dim), Al::C);
        line += h;
    }
    for (k, name) in HEADS.iter().enumerate() {
        p.text(name, (l.f[k] + l.f[k + 1]) / 2., y, HEAD, St(12. * z, 500, t.mid), Al::C);
    }
    let y = y + HEAD;
    p.rect(x[0], y, end - x[0], INPUT, t.input[0]);
    for y in [y, y + INPUT - 1.] {
        p.rect(x[0], y, end - x[0], 1., t.line);
    }

    let y = y + INPUT;
    p.rect(x[0], y, end - x[0], BEST, t.best[0]);
    let soft = t.best[1].opacity(0.85);
    let mut best = |p: &mut Painter, name: &str, a: Addr, from: f32, to: f32| {
        let v = shown_text(st, a).unwrap_or(DASH.into());
        p.text(name, (from + to) / 2., y + 5., 14., St(11.5 * z, 500, soft), Al::C);
        p.text(&v, (from + to) / 2., y + 19., 19., St(16. * z, 700, t.best[1]), Al::C);
    };
    best(p, BESTS[0], at(0, 5), x[0], x[1]);
    for (n, g) in l.gs.iter().enumerate() {
        for k in 1..=2 {
            best(p, BESTS[k], at(k + 3 * g, 5), x[k + 3 * n], x[k + 1 + 3 * n]);
        }
        let (from, to) = (x[3 + 3 * n], x[4 + 3 * n]);
        p.text(BESTS[3], (from + to) / 2., y, BEST, St(12.5 * z, 500, soft), Al::C);
        // Takes this ratio away.
        let b = [to - 19., y + 2., 17., 17.];
        let hot = p.hit(b, Act::DropRatio(i, *g));
        if hot {
            p.round(b[0], b[1], b[2], b[3], 2., t.best[1].opacity(0.2));
        }
        let (mx, my) = (b[0] + 8.5, b[1] + 8.5);
        for d in [1., -1.] {
            let cross = [(mx - 3., my - 3. * d), (mx + 3., my + 3. * d)];
            p.stroke(cross.into_iter().map(Some), 1.4, t.best[1].opacity(if hot { 1. } else { 0.55 }));
        }
    }

    let y = y + BEST;
    p.rect(x[0], y, x[1] - x[0], RATIO, t.date[0]);
    let v = shown_text(st, at(0, 6)).unwrap_or(DASH.into());
    p.text(&v, (x[0] + x[1]) / 2., y, RATIO, St(14. * z, 700, t.date[1]), Al::C);
    for (n, g) in l.gs.iter().enumerate() {
        let shade = t.ratio[g % 2];
        p.rect(x[1 + 3 * n], y, x[4 + 3 * n] - x[1 + 3 * n], RATIO, shade[0]);
        let v = shown_text(st, at(3 + 3 * g, 6)).unwrap_or(DASH.into());
        p.text(&v, (x[3 + 3 * n] + x[4 + 3 * n]) / 2., y, RATIO, St(14. * z, 600, shade[1]), Al::C);
    }
    let more = l.gs.iter().flat_map(|g| [Field::Qty(*g as u8, 0), Field::Qty(*g as u8, 1)]);
    for f in FIELDS[..7].iter().copied().chain(more) {
        if let Some(r) = l.boxed(f) {
            view::input(p, st, i, f, &s, r, z, f == Field::Diff);
        }
    }

    let pairs = s.pairs().len();
    view::rows(p, st, i, &l.gs, x, z, rows_top(), l.seen.clone(), pairs);
    if l.gs.is_empty() {
        let (mid, y) = ((x[1] + end) / 2., rows_top() + 60.);
        p.text("No extra ratio yet", mid, y, 26., St(16., 600, t.text), Al::C);
        p.text("Click a ratio above, such as 1:4 or 1:6", mid, y + 26., 20., St(13., 400, t.mid), Al::C);
    }
    view::foot(p, st, i, &s, ox, low - FOOT, w);
    p.frame(ox, BAR + STRIP + GAP, w, low - BAR - STRIP - GAP, EDGE, clear, t.line);
}

/// What the lights mean, and what there is to say.
fn foot(p: &mut Painter, st: &State, first: Option<usize>, w: f32, low: f32) {
    let t = p.t;
    p.rect(0., low, w, grid::TABS, t.well);
    p.rect(0., low, w, 1., t.line);
    let mut x = 16.;
    for (l, name) in ["Best avg", "Best rise", "Lower than both neighbours"].into_iter().enumerate() {
        // Each name in the colours of its light.
        let [ground, ink] = lit(&t, l);
        let style = St(12., 600, ink);
        let nw = p.width(name, style) + 14.;
        p.round(x, low + grid::TABS / 2. - 9., nw, 18., 2., ground);
        p.text(name, x + 7., low, grid::TABS, style, Al::L);
        x += nw + 10.;
    }
    if let Some(n) = st.note.as_ref().or(st.say.as_ref()) {
        let c = if st.note.is_some() { t.bad } else { t.text };
        p.text(n, w - 16., low, grid::TABS, St(13., 500, c), Al::R);
    } else if let Some((n, bad)) = first.map(|i| &st.book.blocks[i]).and_then(|s| st.feed_note(&s.script, s.expiry)) {
        p.text(&n, w - 16., low, grid::TABS, St(13., 500, if bad { t.bad } else { t.mid }), Al::R);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panels_find_room() {
        let of = |list: &[(usize, usize)], w: f32| {
            let v = plan(list, w);
            // They fill the window and never lie over each other.
            for (n, h) in v.iter().enumerate() {
                let next = v.get(n + 1).map_or(w, |h| h.1);
                assert!((h.1 + h.2 + GAP - next).abs() < 0.01, "{w} {v:?}");
            }
            v.iter().map(|h| h.0).collect::<Vec<_>>()
        };
        // Two indices with four ratios each, in a full screen and in a smaller window.
        assert_eq!((of(&[(0, 4), (1, 4)], 1920.), of(&[(0, 4), (1, 4)], 1660.)), (vec![0, 1], vec![0, 1]));
        assert_eq!(of(&[(0, 2), (1, 2), (2, 2)], 1920.), [0, 1, 2]);
        // One always stays, however small the window.
        assert_eq!(of(&[(1, 4), (2, 4)], 520.), [1]);
        assert!(of(&[], 800.).is_empty());
    }
}
