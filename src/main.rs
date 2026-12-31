//! The RATIO workbook as a desktop window: containers for the ratios, all sheets with their formulas.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod arrays;
mod board;
mod book;
mod calc;
mod chain;
mod change;
mod draw;
mod feed;
#[cfg(test)]
mod feed_tests;
mod flow;
mod fmt;
mod funcs;
mod glitch;
mod grid;
mod helper;
mod license;
mod lock;
mod money;
mod motion;
mod shape;
mod sheet;
mod sieve;
mod start;
mod state;
mod stats;
mod tech;
#[cfg(test)]
mod tests;
mod theme;
mod tools;
mod track;
mod view;

use book::Book;
use draw::{Al, Painter, St};
use gpui::{
    AnyWindowHandle, App, AppContext, Bounds, ClipboardItem, Context, CursorStyle, FocusHandle, InteractiveElement,
    IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement, Render, ScrollDelta,
    ScrollEvent, StatefulInteractiveElement, Styled, TaskExt, TitlebarOptions, Window, WindowBounds, WindowControlArea,
    WindowId, WindowOptions, canvas, div, px, size,
};
use motion::Id;
use sheet::Sheet;
use state::{Act, State};
use std::{
    borrow::Cow,
    cell::{Cell, RefCell, RefMut},
    rc::Rc,
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use theme::Theme;

/// The state while one of the two windows has its turn. The second one's own fields are in place only meanwhile.
struct Turn<'a> {
    st: RefMut<'a, State>,
    side: bool,
}
impl std::ops::Deref for Turn<'_> {
    type Target = State;
    fn deref(&self) -> &State {
        &self.st
    }
}
impl std::ops::DerefMut for Turn<'_> {
    fn deref_mut(&mut self) -> &mut State {
        &mut self.st
    }
}
impl Drop for Turn<'_> {
    fn drop(&mut self) {
        if self.side {
            self.st.turn_over();
        }
    }
}
fn turn(st: &RefCell<State>, side: bool) -> Turn<'_> {
    let mut st = st.borrow_mut();
    if side {
        st.turn_over();
    }
    Turn { st, side }
}

/// What the two windows know of each other.
#[derive(Default)]
struct Links {
    first: Cell<Option<AnyWindowHandle>>,
    second: Cell<Option<AnyWindowHandle>>,
    /// The second one is on its way.
    opening: Cell<bool>,
    /// It was asked for by a click, so it comes to the front; at the start of the app it does not.
    front: Cell<bool>,
    /// The first window has closed, and with it the app.
    over: Cell<bool>,
}

struct Screen {
    st: Rc<RefCell<State>>,
    /// In the second window: the screen of the first.
    main: Option<gpui::Entity<Screen>>,
    links: Rc<Links>,
    focus: FocusHandle,
    /// Way to the thread that keeps the data feed.
    feed: Option<std::sync::mpsc::Sender<feed::Ask>>,
    /// Title bar button under the mouse: colours, minimise, maximise, close, sample prices, more ratios.
    bar_hot: Option<u8>,
    /// With --time: when the app began, and every drawing is timed.
    began: Option<Instant>,
}

/// Height of our own title bar.
const BAR: f32 = 34.;
/// And of the one for what went wrong.
const GLITCHES: f32 = 112.;
/// Width of the item for the second window in it.
const MORE: f32 = 124.;
/// And of the one for the prices.
const PRICES: f32 = 150.;

impl Render for Screen {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = {
            let s = self.turn();
            s.motion.begin();
            s.theme()
        };
        let st = self.st.clone();
        let (began, side) = (self.began, self.main.is_some());
        let paint = canvas(
            |_, _, _| {},
            move |b, _, w, cx| {
                let from = Instant::now();
                let mut st = turn(&st, side);
                let st = &mut *st;
                st.bounds = b;
                let mouse = st.mouse.map(|p| st.local(p));
                let mut hits = std::mem::take(&mut st.hits);
                hits.clear();
                let mut p = Painter { w, cx, o: b.origin, t, mouse, hits, fade: 1. };
                let draw = if side { board::draw } else { view::draw };
                draw(&mut p, st, f32::from(b.size.width), f32::from(b.size.height));
                st.hits = p.hits;
                if st.motion.busy() {
                    w.request_animation_frame();
                }
                if let Some(began) = began {
                    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.;
                    eprintln!("drawn {:.0} {:.3}", ms(began), ms(from));
                }
            },
        );
        let hot = self.turn().hot;
        let cursor = match hot {
            Some(Act::Edit(..) | Act::Text | Act::Goto | Act::AskLine(_) | Act::SiftDo(sieve::Do::Find)) => {
                CursorStyle::IBeam
            }
            Some(Act::Edge(_)) => CursorStyle::ResizeLeftRight,
            Some(Act::Fill) => CursorStyle::Crosshair,
            Some(
                Act::Pick(_)
                | Act::Func(_)
                | Act::Tab(_)
                | Act::AddTab
                | Act::Slide(_)
                | Act::Fx
                | Act::Menu(_)
                | Act::AskDo(_)
                | Act::AskEnd
                | Act::Sieve(_)
                | Act::SiftLine(_)
                | Act::SiftDo(_)
                | Act::Open
                | Act::Board(_)
                | Act::Toggle(..)
                | Act::Own(_)
                | Act::DropRatio(..),
            ) => CursorStyle::PointingHand,
            Some(Act::Cell(s, c, r))
                if {
                    let (st, a) = (self.turn(), calc::Addr { s, c, r });
                    st.links(a) || st.book.pick(a)
                } =>
            {
                CursorStyle::PointingHand
            }
            _ => CursorStyle::Arrow,
        };
        let body = div()
            .id("body")
            .absolute()
            .top(px(BAR))
            .left_0()
            .right_0()
            .bottom_0()
            .cursor(cursor)
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                let mut s = this.turn();
                s.mouse = Some(e.position);
                if e.pressed_button != Some(MouseButton::Left) {
                    (s.grab, s.fill) = (None, None);
                }
                s.drag(e.position);
                let hot = s.find(e.position);
                if hot != s.hot || s.grab.is_some() {
                    s.hot = hot;
                    cx.notify();
                }
            }))
            .on_hover(cx.listener(|this, on: &bool, _, cx| {
                if !on {
                    let mut s = this.turn();
                    (s.mouse, s.hot) = (None, None);
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, w, cx| {
                    this.focus.focus(w, cx);
                    let mut s = this.turn();
                    s.click(e.position, e.click_count, e.modifiers.shift);
                    this.finish(&mut s, cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, e: &MouseDownEvent, w, cx| {
                    this.focus.focus(w, cx);
                    let mut s = this.turn();
                    s.right(e.position);
                    this.finish(&mut s, cx);
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    let mut s = this.turn();
                    if s.st.drop() {
                        s.save();
                        cx.notify();
                    }
                }),
            )
            .on_scroll(cx.listener(|this, e: &ScrollEvent, _, cx| {
                let by = e.delta.pixel_delta(px(view::RH));
                let (x, y) = (f32::from(by.x), f32::from(by.y));
                // A touchpad is smooth already.
                let smooth = matches!(e.delta, ScrollDelta::Lines(_));
                // With Shift the wheel goes sideways.
                let (x, y) = if e.modifiers.shift && x == 0. { (y, 0.) } else { (x, y) };
                this.turn().wheel(e.position, x, y, smooth);
                cx.notify();
            }))
            .child(paint.size_full());
        div()
            .id("root")
            .track_focus(&self.focus)
            .size_full()
            .relative()
            .bg(t.bg)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
                let mut s = this.turn();
                let copied = s.key(e, || cx.read_from_clipboard().and_then(|c| c.text()));
                if copied.is_some() {
                    s.copied = copied;
                }
                this.finish(&mut s, cx);
            }))
            .child(self.title_bar(w, cx))
            .child(body)
    }
}

impl Screen {
    fn turn(&self) -> Turn<'_> {
        turn(&self.st, self.main.is_some())
    }
    /// After a click or key: carries out a waiting command, fills the clipboard, opens a link, saves, draws again.
    fn finish(&self, s: &mut State, cx: &mut Context<Self>) {
        if let Some(c) = s.due.take() {
            s.run(c, || cx.read_from_clipboard().and_then(|c| c.text()));
        }
        if let Some(t) = s.copied.take() {
            cx.write_to_clipboard(ClipboardItem::new_string(t));
        }
        if let Some(u) = s.web.take() {
            cx.open_url(&u);
        }
        s.feed_wants();
        if let (Some(a), Some(to)) = (s.feed.take(), &self.feed) {
            let _ = to.send(a);
        }
        s.save();
        cx.notify();
        // The first window shows it too, and the second one follows the first.
        let main = self.main.clone().unwrap_or_else(|| cx.entity());
        cx.defer(move |cx| {
            main.update(cx, |_, cx| cx.notify());
            second_window(&main, cx);
        });
    }
    /// Name, room to drag the window, the colour switch and the three window buttons. Windows is told which area is
    /// which, so double click, snapping to a side and the snap menu work.
    fn title_bar(&self, w: &Window, cx: &Context<Self>) -> gpui::AnyElement {
        // The title bar follows the colours; with those of Excel it stays dark.
        let t = {
            let s = self.turn();
            if s.hue == theme::hue("Excel") { Theme::get(0) } else { s.theme() }
        };
        let (maximised, active) = (w.is_maximized(), w.is_window_active());
        let hover = |i: u8| {
            cx.listener(move |this: &mut Self, on: &bool, _, cx| {
                if *on {
                    this.bar_hot = Some(i);
                } else if this.bar_hot == Some(i) {
                    this.bar_hot = None;
                }
                cx.notify();
            })
        };
        let button = |i: u8, id: &'static str, area: WindowControlArea| {
            let hot = self.bar_hot == Some(i);
            let k = self.turn().motion.ease(Id::Button(i), f32::from(u8::from(hot)), 0.035, 2.);
            let bg = (k > 0.).then(|| if i == 3 { gpui::rgb(0xb5453c).into() } else { t.raise }.opacity(k));
            let ink: gpui::Hsla = match (hot, i) {
                (true, 3) => gpui::rgb(0xffffff).into(),
                _ if hot || active => t.text,
                _ => t.dim,
            };
            let glyph = canvas(
                |_, _, _| {},
                move |b, _, w, cx| {
                    let mut p = Painter { w, cx, o: b.origin, t, mouse: None, hits: Vec::new(), fade: 1. };
                    draw::window_glyph(&mut p, i - 1, maximised, ink);
                },
            );
            let base = div().id(id).w(px(46.)).h_full().window_control_area(area).on_hover(hover(i));
            let base = base.child(glyph.size_full());
            if let Some(c) = bg { base.bg(c) } else { base }
        };
        if self.main.is_some() {
            // The second window has a name, room to drag it, and the buttons.
            let name = canvas(
                |_, _, _| {},
                move |b, _, w, cx| {
                    let mut p = Painter { w, cx, o: b.origin, t, mouse: None, hits: Vec::new(), fade: 1. };
                    sign(&mut p, "Ratio - more ratios", active);
                },
            );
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
                .border_color(t.line);
            return bar
                .child(drag.child(name.size_full()))
                .child(button(1, "minimise", WindowControlArea::Min))
                .child(button(2, "maximise", WindowControlArea::Max))
                .child(button(3, "close", WindowControlArea::Close))
                .into_any_element();
        }
        let (hot, new) = (self.bar_hot == Some(6), self.turn().log.new);
        let glitches = canvas(
            |_, _, _| {},
            move |b, _, w, cx| {
                let mut p = Painter { w, cx, o: b.origin, t, mouse: None, hits: Vec::new(), fade: 1. };
                let c = if hot { t.text } else { t.mid };
                p.text("Glitches", 10., 0., BAR, St(13., 500, c), Al::L);
                // How many are new since the list was looked at.
                let n = if new > 99 { "99+".to_string() } else { new.to_string() };
                let (bg, ink) =
                    if new > 0 { (gpui::rgb(0xe0a040).into(), gpui::rgb(0x201808).into()) } else { (t.raise, t.mid) };
                let nw = (p.width(&n, St(11.5, 700, ink)) + 12.).max(20.);
                // No number says that there is nothing new.
                if new > 0 {
                    p.round(68., BAR / 2. - 9., nw, 18., 4., bg);
                    p.text(&n, 68. + nw / 2., BAR / 2. - 9., 18., St(11.5, 700, ink), Al::C);
                }
            },
        );
        let hot = self.bar_hot == Some(5);
        let more = canvas(
            |_, _, _| {},
            move |b, _, w, cx| {
                let mut p = Painter { w, cx, o: b.origin, t, mouse: None, hits: Vec::new(), fade: 1. };
                // The one filled button of the window.
                let (bg, ink) = (t.focus, t.pane);
                p.round(4., 5., MORE - 8., BAR - 10., 4., bg);
                if hot {
                    p.round(4., 5., MORE - 8., BAR - 10., 4., ink.opacity(0.14));
                }
                // Two windows, one behind the other.
                p.frame(13., 11., 9., 7., 1.5, bg, ink);
                p.frame(16., 14.5, 9., 7., 1.5, bg, ink);
                p.text("More ratios", 32., 0., BAR, St(13., 600, ink), Al::L);
            },
        );
        let full = f32::from(w.viewport_size().width);
        // A narrow window has no room for the colour switch.
        let switch = full >= 660.;
        let right = MORE + GLITCHES + PRICES + if switch { 104. } else { 0. } + 3. * 46.;
        let (light, name) = {
            let c = |v: u32| gpui::Hsla::from(gpui::rgb(v));
            let s = self.turn();
            match s.feed_status() {
                feed::Status::On if s.quiet.is_some() => (c(0xe0a040), "Prices stand still"),
                feed::Status::On => (c(0x57bb6b), "Live prices: on"),
                feed::Status::Busy => (t.focus, "Feed: connecting"),
                feed::Status::Off(_) => (c(0xe0685c), "Feed: problem"),
                feed::Status::None if s.book.sample => (t.dim, "Sample prices: on"),
                feed::Status::None => (t.dim, "Prices: off"),
            }
        };
        let hot = self.bar_hot == Some(4);
        let prices = canvas(
            |_, _, _| {},
            move |b, _, w, cx| {
                let mut p = Painter { w, cx, o: b.origin, t, mouse: None, hits: Vec::new(), fade: 1. };
                let c = if hot { t.text } else { t.mid };
                p.round(8., BAR / 2. - 4., 8., 8., 4., light);
                p.text(name, 23., 0., BAR, St(13., 500, c), Al::L);
            },
        );
        let hot = self.bar_hot == Some(0);
        let colours = canvas(
            |_, _, _| {},
            move |b, _, w, cx| {
                let mut p = Painter { w, cx, o: b.origin, t, mouse: None, hits: Vec::new(), fade: 1. };
                let c = if hot { t.text } else { t.mid };
                p.text("Colours", 46., 0., BAR, St(13., 500, c), Al::C);
                tools::arrow(&mut p, 82., BAR / 2., c);
            },
        );
        let name = canvas(
            |_, _, _| {},
            move |b, _, w, cx| {
                let mut p = Painter { w, cx, o: b.origin, t, mouse: None, hits: Vec::new(), fade: 1. };
                sign(&mut p, "Ratio", active);
            },
        );
        // The tools take what the window has left after the name, some room to drag it, and the buttons.
        let room = full - 86. - 40. - right;
        let (count, wide) = tools::fits(room);
        let st = self.st.clone();
        let strip = canvas(
            |_, _, _| {},
            move |b, _, w, cx| {
                let mut p = Painter { w, cx, o: b.origin, t, mouse: None, hits: Vec::new(), fade: 1. };
                tools::draw(&mut p, &mut st.borrow_mut(), count, BAR);
            },
        );
        let find = |s: &State, at: gpui::Point<gpui::Pixels>| {
            let (x, y) = (f32::from(at.x - s.tool_at.x), f32::from(at.y - s.tool_at.y));
            let hit = |r: &[f32; 4]| x >= r[0] && x < r[0] + r[2] && y >= r[1] && y < r[1] + r[3];
            s.tool_hits.iter().find(|h| hit(&h.0)).map(|h| h.1)
        };
        div()
            .absolute()
            .left_0()
            .top_0()
            .w_full()
            .h(px(BAR))
            .flex()
            .bg(t.well)
            .border_b_1()
            .border_color(t.line)
            .child(
                div()
                    .id("name")
                    .w(px(86.))
                    .h_full()
                    .window_control_area(WindowControlArea::Drag)
                    .child(name.size_full()),
            )
            .child(
                div()
                    .id("tools")
                    .w(px(wide))
                    .h_full()
                    .on_mouse_move(cx.listener(move |this, e: &MouseMoveEvent, _, cx| {
                        let mut s = this.turn();
                        let hot = find(&s, e.position);
                        if hot != s.tool_hot {
                            s.tool_hot = hot;
                            cx.notify();
                        }
                    }))
                    .on_hover(cx.listener(|this, on: &bool, _, cx| {
                        if !on {
                            this.turn().tool_hot = None;
                            cx.notify();
                        }
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, e: &MouseDownEvent, w, cx| {
                            this.focus.focus(w, cx);
                            let mut s = this.turn();
                            if let Some(i) = find(&s, e.position) {
                                s.tool(i);
                            }
                            this.finish(&mut s, cx);
                        }),
                    )
                    .child(strip.size_full()),
            )
            .child(div().id("drag").flex_1().h_full().window_control_area(WindowControlArea::Drag))
            .child(
                div()
                    .id("more")
                    .w(px(MORE))
                    .h_full()
                    .cursor(CursorStyle::PointingHand)
                    .on_hover(hover(5))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            // One that is open already comes to the front.
                            if let Some(w) = this.links.second.get() {
                                cx.defer(move |cx| drop(w.update(cx, |_, w, _| w.activate_window())));
                            }
                            this.links.front.set(true);
                            let mut s = this.turn();
                            s.more = true;
                            this.finish(&mut s, cx);
                        }),
                    )
                    .child(more.size_full()),
            )
            .child(
                div()
                    .id("glitches")
                    .w(px(GLITCHES))
                    .h_full()
                    .cursor(CursorStyle::PointingHand)
                    .on_hover(hover(6))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, w, cx| {
                            this.focus.focus(w, cx);
                            let mut s = this.turn();
                            let open = s.menu.take().is_some_and(|m| m.which == tools::Which::Glitches);
                            (s.note, s.say) = (None, None);
                            if !open && s.settle() {
                                s.open_menu(tools::Which::Glitches, (full - right + MORE, 2.));
                            }
                            this.finish(&mut s, cx);
                        }),
                    )
                    .child(glitches.size_full()),
            )
            .child(
                div()
                    .id("sample")
                    .w(px(PRICES))
                    .h_full()
                    .cursor(CursorStyle::PointingHand)
                    .on_hover(hover(4))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, w, cx| {
                            this.focus.focus(w, cx);
                            let mut s = this.turn();
                            let open = s.menu.take().is_some_and(|m| m.which == tools::Which::Feed);
                            (s.note, s.say) = (None, None);
                            if !open && s.settle() {
                                if let feed::Status::Off(t) = s.feed_status() {
                                    s.note = Some(t);
                                }
                                s.open_menu(tools::Which::Feed, (full - right + MORE + GLITCHES, 2.));
                            }
                            this.finish(&mut s, cx);
                        }),
                    )
                    .child(prices.size_full()),
            )
            .children(switch.then(|| {
                div()
                    .id("colours")
                    .w(px(104.))
                    .h_full()
                    .cursor(CursorStyle::PointingHand)
                    .on_hover(hover(0))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, w, cx| {
                            this.focus.focus(w, cx);
                            let mut s = this.turn();
                            let open = s.menu.take().is_some_and(|m| m.which == tools::Which::Hues);
                            (s.note, s.say) = (None, None);
                            if !open && s.settle() {
                                s.open_menu(tools::Which::Hues, (full - 3. * 46. - 104., 2.));
                            }
                            this.finish(&mut s, cx);
                        }),
                    )
                    .child(colours.size_full())
            }))
            .child(button(1, "minimise", WindowControlArea::Min))
            .child(button(2, "maximise", WindowControlArea::Max))
            .child(button(3, "close", WindowControlArea::Close))
            .into_any_element()
    }
}

/// The app's sign, as in its icon: 2 : 1. And a name beside it.
fn sign(p: &mut Painter, name: &str, active: bool) {
    let t = p.t;
    let c = |v: u32| gpui::rgb(v).into();
    p.round(13., 9., 6., 16., 1.5, c(0x5bb5d6));
    p.round(22., 18., 6., 7., 1.5, c(0x93bb47));
    p.round(24., 9.5, 2., 2., 1., t.focus);
    p.round(24., 13.5, 2., 2., 1., t.focus);
    p.text(name, 38., 0., BAR, St(13., 600, if active { t.text } else { t.dim }), Al::L);
}

fn options(title: &str, bounds: WindowBounds, focus: bool) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(bounds),
        titlebar: Some(TitlebarOptions {
            title: Some(title.to_string().into()),
            appears_transparent: true,
            ..Default::default()
        }),
        focus,
        window_min_size: Some(size(px(520.), px(520.))),
        ..Default::default()
    }
}

/// Opens the second window when it is wanted. With a second monitor it fills that one.
fn second_window(main: &gpui::Entity<Screen>, cx: &mut App) {
    let (st, links, began) = {
        let m = main.read(cx);
        (m.st.clone(), m.links.clone(), m.began)
    };
    if links.over.get() || links.opening.get() || links.second.get().is_some() || !st.borrow().more {
        return;
    }
    links.opening.set(true);
    st.borrow_mut().new_side();
    let at = links.first.get().and_then(|w| w.update(cx, |_, w, cx| w.display(cx).map(|d| d.id())).ok().flatten());
    let other = cx.displays().iter().map(|d| d.id()).find(|d| at.is_some() && Some(*d) != at);
    let bounds = Bounds::centered(other, size(px(1720.), px(900.)), cx);
    let bounds = if other.is_some() { WindowBounds::Maximized(bounds) } else { WindowBounds::Windowed(bounds) };
    let options = WindowOptions { display_id: other, ..options("Ratio - more ratios", bounds, links.front.get()) };
    let (main, know) = (main.clone(), links.clone());
    let task = cx.open_window(options, move |w, cx| {
        know.second.set(Some(w.window_handle()));
        cx.new(|cx| {
            cx.observe_window_activation(w, |_, _, cx| cx.notify()).detach();
            cx.observe(&main, |_, _, cx| cx.notify()).detach();
            let focus = cx.focus_handle();
            focus.focus(w, cx);
            Screen { st, main: Some(main), links: know, focus, feed: None, bar_hot: None, began }
        })
    });
    cx.spawn(async move |_| {
        if let Err(e) = task.await {
            eprintln!("Could not open the second window: {e}");
        }
        links.opening.set(false);
    })
    .detach();
}

/// Closing the first window ends the app. The second one keeps its ratios for the next time.
fn window_closed(main: &gpui::Entity<Screen>, id: WindowId, cx: &mut App) {
    let links = main.read(cx).links.clone();
    if links.second.get().is_none_or(|w| w.window_id() != id) {
        links.over.set(true);
        main.read(cx).st.borrow().log.close(glitch::clock());
        cx.quit();
        return;
    }
    links.second.set(None);
    if !links.over.get() {
        main.update(cx, |m, cx| {
            let mut s = m.st.borrow_mut();
            (s.more, s.side) = (false, None);
            s.save();
            cx.notify();
        });
    }
}

/// The app ends when something in it goes wrong. What it was is written down next to it, so that it can be put right.
fn note_troubles() {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |i| {
        if let Some(dir) = std::env::current_exe().ok().as_ref().and_then(|p| p.parent()) {
            glitch::write(&glitch::place(dir), glitch::clock(), &format!("Crash: {i}"));
        }
        usual(i);
    }));
}

fn load_fonts(cx: &App) {
    let fonts: [&'static [u8]; 4] = [
        include_bytes!("../assets/HankenGrotesk-Regular.ttf"),
        include_bytes!("../assets/HankenGrotesk-Medium.ttf"),
        include_bytes!("../assets/HankenGrotesk-SemiBold.ttf"),
        include_bytes!("../assets/HankenGrotesk-Bold.ttf"),
    ];
    if let Err(e) = cx.text_system().add_fonts(fonts.map(Cow::Borrowed).to_vec()) {
        eprintln!("Could not load the font: {e}");
    }
}

fn main() {
    note_troubles();
    // --size W H, --colours NAME: start with that set, --behind: open without taking the focus,
    // --fresh: neither read nor keep changes, and no feed.
    let began = Instant::now();
    let args: Vec<String> = std::env::args().collect();
    let has = |name: &str| args.iter().any(|a| a == name);
    let number = |n: usize| {
        args.iter().position(|a| a == "--size").and_then(|i| args.get(i + n)).and_then(|v| v.parse::<f32>().ok())
    };
    let want = size(px(number(1).unwrap_or(1600.)), px(number(2).unwrap_or(900.)));
    let began = has("--time").then_some(began);
    // --still: no animations.
    let moves = !has("--still") && motion::wanted();
    let (behind, fresh) = (has("--behind"), has("--fresh"));
    let colours = args.iter().position(|a| a == "--colours").and_then(|i| args.get(i + 1));
    let hue = colours.map_or(0, |n| theme::hue(&n.replace('-', " ")));
    // Changes are kept next to the app.
    let file = std::env::current_exe().ok().filter(|_| !fresh).map(|p| p.with_file_name("Ratio-saved.txt"));
    let home = file.as_ref().and_then(|f| f.parent()).map(std::path::Path::to_path_buf);
    // The date in India.
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let today = (now + 19800).div_euclid(86400);

    // Without a key for this PC nothing is loaded but the lock.
    let id = license::machine();
    let until = match id.ok_or(license::No::None).and_then(|id| license::kept(&id, today)) {
        Ok(d) => d,
        Err(no) => return lock::run(id, today, no, behind),
    };

    let say = move |what: &str| {
        if let Some(b) = began {
            eprintln!("{what} {:.0}", b.elapsed().as_secs_f64() * 1000.);
        }
    };
    // The workbook is read and worked out while Windows makes the window ready.
    let work = std::thread::spawn(move || {
        let blocks =
            [Sheet::picture(), Sheet::starter("NIFTY", true, today), Sheet::starter("BANKNIFTY", false, today)];
        let mut st = State::new(Book::new(blocks, true), today, hue, file);
        st.clock(now);
        st.book.warm();
        say("book");
        st
    });
    gpui_platform::application().run(move |cx: &mut App| {
        say("run");
        load_fonts(cx);
        let options = options("Ratio", WindowBounds::Windowed(Bounds::centered(None, want, cx)), !behind);
        cx.open_window(options, move |w, cx| {
            let links = Rc::new(Links::default());
            links.first.set(Some(w.window_handle()));
            let main = cx.new(|cx| {
                cx.observe_window_activation(w, |_, _, cx| cx.notify()).detach();
                let focus = cx.focus_handle();
                focus.focus(w, cx);
                say("window");
                let mut st = work.join().unwrap_or_else(|e| std::panic::resume_unwind(e));
                st.motion.on = moves;
                say("ready");
                st.home = home;
                st.begin_start(false);
                if let Some(dir) = &st.home {
                    st.log = glitch::Log::open(dir, glitch::clock());
                    if st.healed {
                        let t = "Your settings file was damaged. Those of the last good start were taken";
                        st.log.add(glitch::clock(), t);
                    }
                }
                let feed = st.home.clone().map(|dir| {
                    let (tell, news) = async_channel::unbounded();
                    cx.spawn(async move |this: gpui::WeakEntity<Screen>, cx| {
                        while let Ok(n) = news.recv().await {
                            // Everything that is there already goes into one drawing.
                            let mut all = vec![n];
                            while let Ok(n) = news.try_recv() {
                                all.push(n);
                            }
                            let done = this.update(cx, |this, cx| {
                                let mut s = this.st.borrow_mut();
                                s.feed_news(all);
                                if let (Some(a), Some(to)) = (s.feed.take(), &this.feed) {
                                    let _ = to.send(a);
                                }
                                cx.notify();
                            });
                            if done.is_err() {
                                break;
                            }
                            cx.background_executor().timer(std::time::Duration::from_millis(30)).await;
                        }
                    })
                    .detach();
                    feed::start(dir, tell)
                });
                // Bid and ask give way to the last traded price when the market closes, and come back when it opens.
                cx.spawn(async move |this: gpui::WeakEntity<Screen>, cx| {
                    loop {
                        cx.background_executor().timer(std::time::Duration::from_secs(1)).await;
                        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
                        let done = this.update(cx, |this, cx| {
                            // The last day of the key is over while the app is open.
                            if license::over(until, (now + 19800).div_euclid(86400)) {
                                this.st.borrow().log.close(now);
                                lock::again();
                                return cx.quit();
                            }
                            let mut s = this.st.borrow_mut();
                            if s.clock(now) {
                                cx.notify();
                            }
                            // Another expiry needs other prices.
                            if let (Some(a), Some(to)) = (s.feed.take(), &this.feed) {
                                let _ = to.send(a);
                            }
                        });
                        if done.is_err() {
                            break;
                        }
                    }
                })
                .detach();
                let st = Rc::new(RefCell::new(st));
                Screen { st, main: None, links, feed, focus, bar_hot: None, began }
            });
            let at = main.clone();
            cx.on_window_closed(move |cx, id| window_closed(&at, id, cx)).detach();
            // It may have been open the last time.
            let at = main.clone();
            cx.defer(move |cx| second_window(&at, cx));
            main
        })
        .detach_and_log_err(cx);
        if !behind {
            cx.activate(true);
        }
    });
}
