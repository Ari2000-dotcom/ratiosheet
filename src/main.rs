//! The RATIO workbook as a desktop window: containers for the ratios, all sheets with their formulas.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod arrays;
mod book;
mod calc;
mod chain;
mod change;
mod draw;
mod env;
mod feed;
#[cfg(test)]
mod feed_tests;
mod flow;
mod fmt;
mod funcs;
mod grid;
mod login;
#[cfg(test)]
mod login_tests;
mod money;
mod motion;
mod page;
mod shape;
mod sheet;
mod sieve;
mod state;
mod stats;
mod tech;
#[cfg(test)]
mod tests;
mod theme;
mod tools;
mod track;
mod tunnel;
mod view;

use book::Book;
use draw::{Al, Painter, St};
use gpui::{
    App, AppContext, Bounds, ClipboardItem, Context, CursorStyle, FocusHandle, InteractiveElement, IntoElement,
    KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement, Render, ScrollDelta, ScrollEvent,
    StatefulInteractiveElement, Styled, TaskExt, TitlebarOptions, Window, WindowBounds, WindowControlArea,
    WindowOptions, canvas, div, px, size,
};
use motion::Id;
use sheet::Sheet;
use state::{Act, State};
use std::{
    borrow::Cow,
    cell::RefCell,
    rc::Rc,
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use theme::Theme;

struct Screen {
    st: Rc<RefCell<State>>,
    focus: FocusHandle,
    /// Way to the thread that logs in to Shoonya.
    ask: Option<std::sync::mpsc::Sender<login::Ask>>,
    /// And to the one that keeps the data feed.
    feed: Option<std::sync::mpsc::Sender<feed::Ask>>,
    /// Title bar button under the mouse: colours, minimise, maximise, close, sample prices, Shoonya.
    bar_hot: Option<u8>,
    /// With --time: when the app began, and every drawing is timed.
    began: Option<Instant>,
}

/// Height of our own title bar.
const BAR: f32 = 34.;
/// Width of the Shoonya item in it.
const SHOONYA: f32 = 162.;
/// And of the one for the prices.
const PRICES: f32 = 150.;

impl Render for Screen {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = {
            let s = self.st.borrow();
            s.motion.begin();
            s.theme()
        };
        let st = self.st.clone();
        let began = self.began;
        let paint = canvas(
            |_, _, _| {},
            move |b, _, w, cx| {
                let from = Instant::now();
                let st = &mut *st.borrow_mut();
                st.bounds = b;
                let mouse = st.mouse.map(|p| st.local(p));
                let mut hits = std::mem::take(&mut st.hits);
                hits.clear();
                let mut p = Painter { w, cx, o: b.origin, t, mouse, hits, fade: 1. };
                view::draw(&mut p, st, f32::from(b.size.width), f32::from(b.size.height));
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
        let cursor = match self.st.borrow().hot {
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
                | Act::SiftDo(_),
            ) => CursorStyle::PointingHand,
            Some(Act::Cell(s, c, r))
                if {
                    let (st, a) = (self.st.borrow(), calc::Addr { s, c, r });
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
                let mut s = this.st.borrow_mut();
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
                    let mut s = this.st.borrow_mut();
                    (s.mouse, s.hot) = (None, None);
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, w, cx| {
                    this.focus.focus(w, cx);
                    let mut s = this.st.borrow_mut();
                    s.click(e.position, e.click_count, e.modifiers.shift);
                    this.finish(&mut s, cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, e: &MouseDownEvent, w, cx| {
                    this.focus.focus(w, cx);
                    let mut s = this.st.borrow_mut();
                    s.right(e.position);
                    this.finish(&mut s, cx);
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    let mut s = this.st.borrow_mut();
                    if s.drop() {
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
                this.st.borrow_mut().wheel(e.position, x, y, smooth);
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
                let mut s = this.st.borrow_mut();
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
        if let (Some(a), Some(to)) = (s.call.take(), &self.ask) {
            let _ = to.send(a);
        }
        s.feed_wants();
        if let (Some(a), Some(to)) = (s.feed.take(), &self.feed) {
            let _ = to.send(a);
        }
        s.save();
        cx.notify();
    }
    /// Name, room to drag the window, the colour switch and the three window buttons. Windows is told which area is
    /// which, so double click, snapping to a side and the snap menu work.
    fn title_bar(&self, w: &Window, cx: &Context<Self>) -> gpui::AnyElement {
        // The title bar follows the colours; with those of Excel it stays dark.
        let t = {
            let s = self.st.borrow();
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
            let k = self.st.borrow().motion.ease(Id::Button(i), f32::from(u8::from(hot)), 0.035, 2.);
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
        // Shoonya: a dot with the colour of the state, and a word.
        let full = f32::from(w.viewport_size().width);
        let (dot, word) = {
            use login::Status::*;
            let c = |v: u32| gpui::Hsla::from(gpui::rgb(v));
            match &self.st.borrow().login {
                On(_) => (c(0x57bb6b), "Shoonya: on"),
                Busy => (t.focus, "Shoonya: logging in"),
                Empty(_) => (t.dim, "Shoonya: set up"),
                Off => (t.dim, "Shoonya: off"),
                Away(_) => (c(0xe0a040), "Shoonya: no internet"),
                Bad(_) => (c(0xe0685c), "Shoonya: problem"),
            }
        };
        let hot = self.bar_hot == Some(5);
        let shoonya = canvas(
            |_, _, _| {},
            move |b, _, w, cx| {
                let mut p = Painter { w, cx, o: b.origin, t, mouse: None, hits: Vec::new(), fade: 1. };
                p.round(8., BAR / 2. - 4., 8., 8., 4., dot);
                p.text(word, 23., 0., BAR, St(13., 500, if hot { t.text } else { t.mid }), Al::L);
            },
        );
        // A narrow window has no room for the colour switch.
        let switch = full >= 660.;
        let right = SHOONYA + PRICES + if switch { 104. } else { 0. } + 3. * 46.;
        let (light, name) = {
            let c = |v: u32| gpui::Hsla::from(gpui::rgb(v));
            let s = self.st.borrow();
            match s.feed_status() {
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
                // The app's sign, as in its icon: 2 : 1.
                let c = |v: u32| gpui::rgb(v).into();
                p.round(13., 9., 6., 16., 1.5, c(0x5bb5d6));
                p.round(22., 18., 6., 7., 1.5, c(0x93bb47));
                p.round(24., 9.5, 2., 2., 1., t.focus);
                p.round(24., 13.5, 2., 2., 1., t.focus);
                p.text("Ratio", 38., 0., BAR, St(13., 600, if active { t.text } else { t.dim }), Al::L);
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
                        let mut s = this.st.borrow_mut();
                        let hot = find(&s, e.position);
                        if hot != s.tool_hot {
                            s.tool_hot = hot;
                            cx.notify();
                        }
                    }))
                    .on_hover(cx.listener(|this, on: &bool, _, cx| {
                        if !on {
                            this.st.borrow_mut().tool_hot = None;
                            cx.notify();
                        }
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, e: &MouseDownEvent, w, cx| {
                            this.focus.focus(w, cx);
                            let mut s = this.st.borrow_mut();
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
                    .id("shoonya")
                    .w(px(SHOONYA))
                    .h_full()
                    .cursor(CursorStyle::PointingHand)
                    .on_hover(hover(5))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, w, cx| {
                            this.focus.focus(w, cx);
                            let mut s = this.st.borrow_mut();
                            let open = s.menu.take().is_some_and(|m| m.which == tools::Which::Login);
                            (s.note, s.say) = (None, None);
                            if !open && s.settle() {
                                // The words that go with the state stand in the bottom line meanwhile.
                                if let login::Status::Empty(t) | login::Status::Bad(t) | login::Status::Away(t) =
                                    &s.login
                                {
                                    s.note = Some(t.clone());
                                }
                                s.open_menu(tools::Which::Login, (full - right, 2.));
                            }
                            this.finish(&mut s, cx);
                        }),
                    )
                    .child(shoonya.size_full()),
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
                            let mut s = this.st.borrow_mut();
                            let open = s.menu.take().is_some_and(|m| m.which == tools::Which::Feed);
                            (s.note, s.say) = (None, None);
                            if !open && s.settle() {
                                if let feed::Status::Off(t) = s.feed_status() {
                                    s.note = Some(t);
                                }
                                s.open_menu(tools::Which::Feed, (full - right + SHOONYA, 2.));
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
                            let mut s = this.st.borrow_mut();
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

fn main() {
    // --size W H, --colours NAME: start with that set, --behind: open without taking the focus,
    // --fresh: neither read nor keep changes, and no login. --login-test FOLDER ADDRESS: login with that folder's .env
    // at a pretended Shoonya on this PC.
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
    let try_out = args.iter().position(|a| a == "--login-test").map(|i| (args.get(i + 1), args.get(i + 2)));
    let shoonya = match try_out {
        // Never anywhere but this PC.
        Some((Some(dir), Some(to))) if to.starts_with("http://127.0.0.1:") => Some((dir.into(), Some(to.clone()))),
        Some(_) => None,
        None => file.as_ref().and_then(|f| f.parent()).map(|d| (d.to_path_buf(), None)),
    };
    // The date in India.
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let today = (now + 19800).div_euclid(86400);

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
        let fonts: [&'static [u8]; 4] = [
            include_bytes!("../assets/HankenGrotesk-Regular.ttf"),
            include_bytes!("../assets/HankenGrotesk-Medium.ttf"),
            include_bytes!("../assets/HankenGrotesk-SemiBold.ttf"),
            include_bytes!("../assets/HankenGrotesk-Bold.ttf"),
        ];
        if let Err(e) = cx.text_system().add_fonts(fonts.map(Cow::Borrowed).to_vec()) {
            eprintln!("Could not load the font: {e}");
        }
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, want, cx))),
            titlebar: Some(TitlebarOptions {
                title: Some("Ratio".into()),
                appears_transparent: true,
                ..Default::default()
            }),
            focus: !behind,
            window_min_size: Some(size(px(520.), px(520.))),
            ..Default::default()
        };
        cx.open_window(options, move |w, cx| {
            cx.new(|cx| {
                cx.observe_window_activation(w, |_, _, cx| cx.notify()).detach();
                let focus = cx.focus_handle();
                focus.focus(w, cx);
                say("window");
                let mut st = work.join().unwrap_or_else(|e| std::panic::resume_unwind(e));
                st.motion.on = moves;
                say("ready");
                let ask = shoonya.map(|(dir, to): (std::path::PathBuf, _)| {
                    st.home = Some(dir.clone());
                    let (tell, news) = async_channel::unbounded();
                    cx.spawn(async move |this: gpui::WeakEntity<Screen>, cx| {
                        while let Ok(s) = news.recv().await {
                            let done = this.update(cx, |this, cx| {
                                this.st.borrow_mut().login_news(s);
                                cx.notify();
                            });
                            if done.is_err() {
                                break;
                            }
                        }
                    })
                    .detach();
                    login::start(dir, to, tell)
                });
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
                            if this.st.borrow_mut().clock(now) {
                                cx.notify();
                            }
                        });
                        if done.is_err() {
                            break;
                        }
                    }
                })
                .detach();
                Screen { st: Rc::new(RefCell::new(st)), ask, feed, focus, bar_hot: None, began }
            })
        })
        .detach_and_log_err(cx);
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        if !behind {
            cx.activate(true);
        }
    });
}
