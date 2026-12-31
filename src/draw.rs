//! Thin layer over GPUI painting: local coordinates, plain text calls and clickable areas.
use crate::{Act, theme::Theme};
use gpui::{
    App, Bounds, ContentMask, Corners, Font, FontFallbacks, FontFeatures, FontStyle, FontWeight, Hsla, PathBuilder,
    Pixels, Point, ShapedLine, SharedString, TextAlign, TextRun, Window, fill, point, px, size,
};

pub const FONT: &str = "Hanken Grotesk";

#[derive(Clone, Copy, PartialEq)]
pub enum Al {
    L,
    C,
    R,
}

/// One text style: size, weight, colour.
#[derive(Clone, Copy)]
pub struct St(pub f32, pub u16, pub Hsla);

pub struct Painter<'a> {
    pub w: &'a mut Window,
    pub cx: &'a mut App,
    pub o: Point<Pixels>,
    pub t: Theme,
    pub mouse: Option<(f32, f32)>,
    pub hits: Vec<([f32; 4], Act)>,
    /// 1 for solid; less while something fades in.
    pub fade: f32,
}

pub fn font(weight: u16) -> Font {
    thread_local!(static FALLBACK: FontFallbacks = FontFallbacks::from_fonts(vec!["Segoe UI".into()]));
    Font {
        family: SharedString::new_static(FONT),
        features: FontFeatures::default(),
        fallbacks: Some(FALLBACK.with(|f| f.clone())),
        weight: FontWeight(weight as f32),
        style: FontStyle::Normal,
    }
}

impl Painter<'_> {
    pub fn b(&self, x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds { origin: point(self.o.x + px(x), self.o.y + px(y)), size: size(px(w.max(0.)), px(h.max(0.))) }
    }
    fn ink(&self, c: Hsla) -> Hsla {
        if self.fade < 1. { c.opacity(self.fade) } else { c }
    }
    /// Draws something that opens: `k` goes from 0 to 1, and it comes up from `from` below its place.
    pub fn opening(&mut self, k: f32, from: f32, f: impl FnOnce(&mut Painter)) {
        let (o, fade) = (self.o, self.fade);
        self.fade *= k;
        self.o.y += px((from * (1. - k)).round());
        f(self);
        (self.o, self.fade) = (o, fade);
    }
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Hsla) {
        let q = fill(self.b(x, y, w, h), self.ink(c));
        self.w.paint_quad(q);
    }
    pub fn round(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Hsla) {
        self.corners(x, y, w, h, [r; 4], c);
    }
    /// Radii are top left, top right, bottom right, bottom left.
    #[allow(clippy::too_many_arguments)]
    pub fn corners(&mut self, x: f32, y: f32, w: f32, h: f32, r: [f32; 4], c: Hsla) {
        let q = fill(self.b(x, y, w, h), self.ink(c)).corner_radii(Corners {
            top_left: px(r[0]),
            top_right: px(r[1]),
            bottom_right: px(r[2]),
            bottom_left: px(r[3]),
        });
        self.w.paint_quad(q);
    }
    #[allow(clippy::too_many_arguments)]
    pub fn frame(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, bg: Hsla, line: Hsla) {
        let q = fill(self.b(x, y, w, h), self.ink(bg))
            .corner_radii(px(r))
            .border_widths(px(1.))
            .border_color(self.ink(line));
        self.w.paint_quad(q);
    }

    fn shape(&self, s: &str, st: St) -> ShapedLine {
        let run = TextRun {
            len: s.len(),
            font: font(st.1),
            color: self.ink(st.2),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        // Letters of every size that was ever drawn stay in memory. Sizes made to fit a number would be new ones all day,
        // so there are only steps of a quarter.
        let size = (st.0 * 4. + 0.01).floor() / 4.;
        self.w.text_system().shape_line(SharedString::new(s), px(size), &[run], None)
    }
    pub fn width(&self, s: &str, st: St) -> f32 {
        f32::from(self.shape(s, st).width())
    }
    /// Draws `s` in a line box of height `h` at `y`; `x` is its left, centre or right. Returns the width.
    pub fn text(&mut self, s: &str, x: f32, y: f32, h: f32, st: St, al: Al) -> f32 {
        if s.is_empty() {
            return 0.;
        }
        let line = self.shape(s, st);
        let w = f32::from(line.width());
        let left = match al {
            Al::L => x,
            Al::C => x - w / 2.,
            Al::R => x - w,
        };
        let at = point(self.o.x + px(left), self.o.y + px(y));
        line.paint(at, px(h), TextAlign::Left, None, self.w, self.cx).ok();
        w
    }
    pub fn over(&self, r: [f32; 4]) -> bool {
        self.mouse.is_some_and(|(x, y)| x >= r[0] && x < r[0] + r[2] && y >= r[1] && y < r[1] + r[3])
    }
    pub fn hit(&mut self, r: [f32; 4], act: Act) -> bool {
        self.hits.push((r, act));
        self.over(r)
    }
    pub fn stroke(&mut self, pts: impl Iterator<Item = Option<(f32, f32)>>, width: f32, c: Hsla) {
        let mut b = PathBuilder::stroke(px(width));
        let (mut pen, mut any) = (false, false);
        for p in pts {
            let Some((x, y)) = p else {
                pen = false;
                continue;
            };
            let at = point(self.o.x + px(x), self.o.y + px(y));
            if pen {
                b.line_to(at);
                any = true;
            } else {
                b.move_to(at);
            }
            pen = true;
        }
        if any && let Ok(path) = b.build() {
            let c = self.ink(c);
            self.w.paint_path(path, c);
        }
    }

    pub fn clip(&mut self, x: f32, y: f32, w: f32, h: f32, f: impl FnOnce(&mut Painter)) {
        let mask = ContentMask { bounds: self.b(x, y, w, h) };
        let Painter { w: win, cx, o, t, mouse, hits, fade } = self;
        // Only the part inside the clip can be pointed at.
        let mouse = mouse.filter(|m| m.0 >= x && m.0 < x + w && m.1 >= y && m.1 < y + h);
        win.with_content_mask(Some(mask), |win| {
            let mut p = Painter { w: win, cx, o: *o, t: *t, mouse, hits: Vec::new(), fade: *fade };
            f(&mut p);
            hits.extend(p.hits.into_iter().filter_map(|(r, a)| {
                let (top, end) = (r[1].max(y), (r[1] + r[3]).min(y + h));
                let (left, right) = (r[0].max(x), (r[0] + r[2]).min(x + w));
                (end > top && right > left).then_some(([left, top, right - left, end - top], a))
            }));
        });
    }
}

/// 0 minimise, 1 maximise or restore, 2 close; drawn in a 46px wide button.
pub fn window_glyph(p: &mut Painter, which: u8, maximised: bool, ink: gpui::Hsla) {
    let (x, y) = (18., 12.);
    let clear = ink.opacity(0.);
    match which {
        0 => p.rect(x, y + 5., 10., 1., ink),
        1 if maximised => {
            p.frame(x, y + 2., 8., 8., 1., clear, ink);
            p.rect(x + 2., y, 8., 1., ink);
            p.rect(x + 9., y, 1., 8., ink);
        }
        1 => p.frame(x, y, 10., 10., 1., clear, ink),
        _ => {
            p.stroke([(x, y), (x + 10., y + 10.)].into_iter().map(Some), 1.2, ink);
            p.stroke([(x + 10., y), (x, y + 10.)].into_iter().map(Some), 1.2, ink);
        }
    }
}
