//! What Ratio shows on a PC without a key: the ID of the PC, and a field for the key. Nothing else of the app is loaded.
use crate::{
    BAR,
    draw::{self, Al, Painter, St},
    license::{self, Id, No},
    sheet::date,
    theme::Theme,
};
use gpui::{
    App, AppContext, Bounds, ClipboardItem, Context, CursorStyle, FocusHandle, InteractiveElement, IntoElement,
    KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement, Pixels, Point, Render,
    StatefulInteractiveElement, Styled, TaskExt, Window, WindowBounds, WindowControlArea, canvas, div, px, size,
};
use std::{cell::RefCell, rc::Rc};

#[derive(Clone, Copy, PartialEq)]
enum Do {
    Copy,
    Paste,
    Open,
}
struct Lock {
    id: Option<Id>,
    today: i64,
    key: String,
    /// What to say, and whether it is bad news.
    note: (String, bool),
    focus: FocusHandle,
    hot: Option<Do>,
    /// Window button under the mouse.
    bar: Option<u8>,
    hits: Rc<RefCell<Vec<([f32; 4], Do)>>>,
}

pub fn why(no: No) -> (String, bool) {
    match no {
        No::None => (String::new(), false),
        No::Short => ("This key is not complete. Copy the whole key and paste it again.".into(), true),
        No::Wrong => ("This key is not for this PC. Ask for a key for the machine ID above.".into(), true),
        No::Over(d) => (format!("The key for this PC ended on {}. Ask for a new one.", date(d.into())), true),
    }
}

impl Lock {
    fn enter(&mut self, text: String) {
        // More than any key has, such as a whole chat, is of no use.
        self.key = text.trim().chars().take(400).collect();
        self.note = (String::new(), false);
        if !self.key.is_empty() {
            self.note = self.test().map_or_else(why, |_| ("The key is right. Click Open Ratio.".into(), false));
        }
    }
    fn test(&self) -> Result<u16, No> {
        let id = self.id.ok_or(No::Wrong)?;
        license::check(&license::PUBLIC, &self.key, &id, self.today)
    }
    fn act(&mut self, d: Do, cx: &mut Context<Self>) {
        match d {
            Do::Copy => {
                if let Some(id) = &self.id {
                    cx.write_to_clipboard(ClipboardItem::new_string(license::show(id)));
                    self.note = ("The machine ID is copied. Send it to the person who gave you Ratio.".into(), false);
                }
            }
            Do::Paste => match cx.read_from_clipboard().and_then(|c| c.text()) {
                Some(t) => self.enter(t),
                None => self.note = ("There is no text to paste. Copy the key first.".into(), true),
            },
            Do::Open if self.key.is_empty() => self.note = ("Paste your product key first.".into(), true),
            Do::Open => match self.test() {
                Err(no) => self.note = why(no),
                Ok(_) => match license::keep(&self.key, self.today) {
                    Err(e) => self.note = (format!("The key is right, but could not be kept: {e}"), true),
                    // A new start loads everything as on any other day.
                    Ok(()) if again() => cx.quit(),
                    Ok(()) => self.note = ("The key is right. Close Ratio and open it again.".into(), false),
                },
            },
        }
        cx.notify();
    }
    fn at(&self, p: Point<Pixels>) -> Option<Do> {
        let (x, y) = (f32::from(p.x), f32::from(p.y) - BAR);
        let hits = self.hits.borrow();
        hits.iter().find(|(r, _)| x >= r[0] && x < r[0] + r[2] && y >= r[1] && y < r[1] + r[3]).map(|h| h.1)
    }
}
/// Starts the app once more, with what it was started with.
pub fn again() -> bool {
    std::env::current_exe()
        .and_then(|p| std::process::Command::new(p).args(std::env::args_os().skip(1)).spawn())
        .is_ok()
}

fn paint(p: &mut Painter, s: &Look, w: f32, h: f32) -> Vec<([f32; 4], Do)> {
    let t = p.t;
    let mut hits = vec![];
    p.rect(0., 0., w, h, t.bg);
    let (cw, ch) = (600f32.min(w - 24.), 392.);
    let (x, y) = (((w - cw) / 2.).round(), ((h - ch) / 2.).max(8.).round());
    p.frame(x, y, cw, ch, 4., t.pane, t.line);
    let (l, wide) = (x + 32., cw - 64.);
    p.text("Ratio is locked", l, y + 26., 30., St(21., 700, t.text), Al::L);
    p.text("It opens only on a PC that has its own product key.", l, y + 56., 20., St(13.5, 400, t.mid), Al::L);

    let mut button = |p: &mut Painter, r: [f32; 4], text: &str, d: Do, main: bool| {
        let hot = s.hot == Some(d);
        if main {
            p.round(r[0], r[1], r[2], r[3], 4., t.focus);
            p.round(r[0], r[1], r[2], r[3], 4., t.pane.opacity(if hot { 0.14 } else { 0. }));
        } else {
            p.frame(r[0], r[1], r[2], r[3], 4., if hot { t.raise } else { t.pane }, if hot { t.focus } else { t.line });
        }
        let ink = if main { t.pane } else { t.text };
        p.text(text, r[0] + r[2] / 2., r[1], r[3], St(13.5, 600, ink), Al::C);
        hits.push((r, d));
    };
    p.text("1.  Your machine ID", l, y + 98., 18., St(13., 600, t.text), Al::L);
    p.frame(l, y + 122., wide - 100., 40., 4., t.well, t.line);
    let id = s.id.as_ref().map_or("This PC has no ID".into(), license::show);
    p.text(&id, l + 14., y + 122., 40., St(18., 700, t.text), Al::L);
    button(p, [l + wide - 92., y + 122., 92., 40.], "Copy", Do::Copy, false);
    p.text("Send this ID to the person who gave you Ratio.", l, y + 167., 18., St(12.5, 400, t.mid), Al::L);

    p.text("2.  Product key", l, y + 204., 18., St(13., 600, t.text), Al::L);
    let edge = if s.note.1 && !s.key.is_empty() { t.bad } else { t.focus };
    p.frame(l, y + 228., wide - 100., 40., 4., t.well, edge);
    // The key itself is not shown: only its beginning, so that one sees which it is.
    let begin: String = s.key.chars().take(6).collect();
    let (text, style) = if s.key.is_empty() {
        ("Paste the key you were given".to_string(), St(13.5, 400, t.dim))
    } else {
        (
            format!("{begin}{}", " \u{2022}".repeat(s.key.chars().count().saturating_sub(6).min(28))),
            St(14., 600, t.text),
        )
    };
    p.clip(l + 12., y + 228., wide - 124., 40., |p| {
        p.text(&text, l + 14., y + 228., 40., style, Al::L);
    });
    button(p, [l + wide - 92., y + 228., 92., 40.], "Paste", Do::Paste, false);
    let mut style = St(13., 500, if s.note.1 { t.bad } else { t.good });
    style.0 *= (wide / p.width(&s.note.0, style).max(1.)).min(1.);
    p.text(&s.note.0, l, y + 275., 20., style, Al::L);

    button(p, [l + wide - 140., y + ch - 66., 140., 38.], "Open Ratio", Do::Open, true);
    let small = St(12., 400, t.dim);
    p.text("The key is kept encrypted and works only here.", l, y + ch - 66., 38., small, Al::L);
    hits
}
/// What the drawing needs to know.
struct Look {
    id: Option<Id>,
    key: String,
    note: (String, bool),
    hot: Option<Do>,
}

fn painter<'a>(w: &'a mut Window, cx: &'a mut App, o: Point<Pixels>, t: Theme) -> Painter<'a> {
    Painter { w, cx, o, t, mouse: None, hits: Vec::new(), fade: 1. }
}

impl Render for Lock {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Theme::get(0);
        let (maximised, active) = (w.is_maximized(), w.is_window_active());
        let look = Look { id: self.id, key: self.key.clone(), note: self.note.clone(), hot: self.hot };
        let hits = self.hits.clone();
        let page = canvas(
            |_, _, _| {},
            move |b, _, w, cx| {
                let size = (f32::from(b.size.width), f32::from(b.size.height));
                *hits.borrow_mut() = paint(&mut painter(w, cx, b.origin, t), &look, size.0, size.1);
            },
        );
        let button = |i: u8, id: &'static str, area: WindowControlArea| {
            let hot = self.bar == Some(i);
            let glyph = canvas(
                |_, _, _| {},
                move |b, _, w, cx| {
                    let ink = if hot || active { t.text } else { t.dim };
                    draw::window_glyph(&mut painter(w, cx, b.origin, t), i, maximised, ink);
                },
            );
            let hover = cx.listener(move |this: &mut Self, on: &bool, _, cx| {
                this.bar = on.then_some(i);
                cx.notify();
            });
            let ground: gpui::Hsla = if i == 2 { gpui::rgb(0xb5453c).into() } else { t.raise };
            let base = div().id(id).w(px(46.)).h_full().window_control_area(area).on_hover(hover);
            if hot { base.bg(ground) } else { base }.child(glyph.size_full())
        };
        let name =
            canvas(|_, _, _| {}, move |b, _, w, cx| crate::sign(&mut painter(w, cx, b.origin, t), "Ratio", active));
        let drag = div().id("name").flex_1().h_full().window_control_area(WindowControlArea::Drag);
        let bar = div()
            .absolute()
            .left_0()
            .top_0()
            .w_full()
            .h(px(BAR))
            .flex()
            .bg(t.well)
            .border_b_1()
            .border_color(t.line)
            .child(drag.child(name.size_full()))
            .child(button(0, "minimise", WindowControlArea::Min))
            .child(button(1, "maximise", WindowControlArea::Max))
            .child(button(2, "close", WindowControlArea::Close));
        let body = div()
            .id("body")
            .absolute()
            .top(px(BAR))
            .left_0()
            .right_0()
            .bottom_0()
            .cursor(if self.hot.is_some() { CursorStyle::PointingHand } else { CursorStyle::Arrow })
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                let hot = this.at(e.position);
                if hot != this.hot {
                    this.hot = hot;
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, w, cx| {
                    this.focus.focus(w, cx);
                    if let Some(d) = this.at(e.position) {
                        this.act(d, cx);
                    }
                }),
            )
            .child(page.size_full());
        div()
            .id("root")
            .track_focus(&self.focus)
            .size_full()
            .relative()
            .bg(t.bg)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
                let k = &e.keystroke;
                match k.key.as_str() {
                    "v" if k.modifiers.control => this.act(Do::Paste, cx),
                    "insert" if k.modifiers.shift => this.act(Do::Paste, cx),
                    "c" if k.modifiers.control => this.act(Do::Copy, cx),
                    "enter" => this.act(Do::Open, cx),
                    "backspace" | "delete" | "escape" => {
                        this.enter(String::new());
                        cx.notify();
                    }
                    _ => {}
                }
            }))
            .child(bar)
            .child(body)
    }
}

/// The app with nothing but the lock.
pub fn run(id: Option<Id>, today: i64, no: No, behind: bool) {
    gpui_platform::application().run(move |cx: &mut App| {
        crate::load_fonts(cx);
        let bounds = Bounds::centered(None, size(px(760.), px(560.)), cx);
        let options = crate::options("Ratio", WindowBounds::Windowed(bounds), !behind);
        cx.open_window(options, move |w, cx| {
            cx.new(|cx| {
                cx.observe_window_activation(w, |_, _, cx| cx.notify()).detach();
                let focus = cx.focus_handle();
                focus.focus(w, cx);
                let hits = Rc::default();
                Lock { id, today, key: String::new(), note: why(no), focus, hot: None, bar: None, hits }
            })
        })
        .detach_and_log_err(cx);
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        if !behind {
            cx.activate(true);
        }
    });
}
