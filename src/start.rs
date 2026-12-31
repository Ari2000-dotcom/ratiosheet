//! The check at every start, and each morning when the app stayed open over night: it loads everything step by step,
//! looks whether it is right, and only then gives way to the containers. What is not right goes to the glitches.
use crate::{
    book::{SEEN, WIDE},
    calc::{Addr, V},
    draw::{Al, Painter, St},
    feed::{Status, spot},
    glitch,
    sheet::date,
    state::{Act, State},
};
use std::time::{Duration, Instant};

/// After so long the app opens with what is there.
const LONGEST: Duration = Duration::from_secs(20);
/// Prices that have not come after such a rest will not come: nobody trades that strike yet.
const REST: Duration = Duration::from_secs(3);
/// The list stays in view for a moment when all is done.
const DONE: Duration = Duration::from_millis(1500);
/// When the app stayed open over night: 8:55 in India, in seconds of the day.
const MORNING: i64 = 8 * 3600 + 55 * 60;

pub const STEPS: [&str; 7] = [
    "Sheets and formulas",
    "Your settings",
    "Data feed",
    "Expiries",
    "Prices of all strikes",
    "Closing prices of the day before",
    "Numbers checked against the prices",
];

#[derive(Clone, PartialEq, Debug)]
pub enum Found {
    Good(String),
    Bad(String),
}
use Found::*;

pub struct Start {
    from: Instant,
    pub found: Vec<Found>,
    /// How many prices there were, and since when no more came.
    count: (usize, Instant),
    done: Option<Instant>,
}

impl State {
    /// Begins the check. On a morning after a night the prices are fetched anew as well.
    pub fn begin_start(&mut self, anew: bool) {
        let now = Instant::now();
        self.checked = self.today;
        self.start = Some(Start { from: now, found: vec![], count: (0, now), done: None });
        self.told = false;
        self.book.changed();
        if anew {
            // Nothing of yesterday is left standing.
            self.lines.clear();
            self.feed = Some(crate::feed::Ask::Again);
        }
    }
    /// Is it the morning of a new day, and nobody in the middle of typing?
    pub fn morning(&self) -> bool {
        let second = (self.now + 19800).rem_euclid(86400);
        self.checked != 0
            && self.checked < self.today
            && second >= MORNING
            && self.start.is_none()
            && self.typing.is_none()
            && self.edit.is_none()
            && self.ask.is_none()
    }
    /// Goes on with the check as far as it can. True while it is in view.
    pub fn go_on(&mut self) -> bool {
        let Some(mut s) = self.start.take() else { return false };
        if s.done.is_none() {
            let late = s.from.elapsed() > LONGEST;
            // One after the other: each step needs what the one before has brought.
            while s.found.len() < STEPS.len() {
                match self.look(s.found.len(), &mut s.count, late) {
                    Some(f) => s.found.push(f),
                    None => break,
                }
            }
            if s.found.len() == STEPS.len() {
                s.done = Some(Instant::now());
                let bad: Vec<String> =
                    (s.found.iter().zip(STEPS))
                        .filter_map(|(f, name)| {
                            if let Bad(t) = f { Some(format!("Check at the start: {name}: {t}")) } else { None }
                        })
                        .collect();
                if bad.is_empty() {
                    self.say = Some("Checked: everything is loaded and right".into());
                    self.keep_good();
                } else {
                    self.say = Some("Checked: see Glitches for what is not right yet".into());
                }
                bad.into_iter().for_each(|t| self.log.add(self.now, t));
            }
        }
        let wait = if s.found.iter().any(|f| matches!(f, Bad(_))) { DONE * 3 } else { DONE };
        if s.done.is_some_and(|d| d.elapsed() > wait) {
            return true;
        }
        self.start = Some(s);
        true
    }
    /// What a step has found, or nothing while it still waits. `late`: the time is up.
    fn look(&mut self, n: usize, count: &mut (usize, Instant), late: bool) -> Option<Found> {
        let feed = self.book.live.is_some();
        let sample = || Some(Good("no feed set: sample prices".into()));
        match n {
            0 => {
                // A known sum by the same way as every cell, and the strikes of each container.
                let ratio = self.book.ratio;
                let right = (0..3).all(|i| {
                    let s = self.book.blocks[i].clone();
                    let first = self.book.get(Addr { s: ratio, c: SEEN + i as u32 * WIDE, r: 7 });
                    s.pairs().first().is_none_or(|p| first == V::Str(format!("{}-{}", p.0, p.1).into()))
                        || self.changed_by_hand(i)
                });
                let n = self.book.tabs.len();
                Some(if right { Good(format!("{n} sheets")) } else { Bad("the strikes do not come out right".into()) })
            }
            1 => Some(match self.try_file() {
                Ok(t) => Good(t),
                Err(e) => Bad(e),
            }),
            // Whether there is a feed at all is told by its thread at once.
            2 if self.home.as_ref().is_none_or(|d| crate::feed::address(d).is_empty()) => sample(),
            2 => match self.feed_status() {
                Status::On if self.told => Some(Good("connected".into())),
                Status::Off(w) if late => Some(Bad(w)),
                _ if late => Some(Bad("no answer yet; Ratio keeps trying".into())),
                _ => None,
            },
            _ if !feed => sample(),
            3 => {
                if !self.listed && !late {
                    return None;
                }
                let old = self.book.blocks.iter().find(|b| b.expiry < self.live);
                Some(match old {
                    Some(b) => Bad(format!("{} {} is over", crate::view::called(&b.script), date(b.expiry))),
                    None if !self.listed => Bad("the feed did not tell its expiries".into()),
                    None => {
                        let all: Vec<String> = self.book.blocks.iter().map(|b| date(b.expiry)).collect();
                        Good(all.join(", "))
                    }
                })
            }
            4 => {
                let quotes = self.book.live.as_ref().map_or(0, |l| l.quotes.len());
                let none = self.want.iter().filter(|t| self.unknown.contains(*t)).count();
                let have = quotes + none;
                if have != count.0 {
                    *count = (have, Instant::now());
                }
                let all = self.want.len();
                let rest = quotes > 0 && count.1.elapsed() > REST;
                if have < all && !rest && !late {
                    return None;
                }
                let mut t = format!("{quotes} of {all}");
                if none > 0 {
                    t += &format!(", {none} not listed by the exchange");
                }
                let missing = all.saturating_sub(have);
                if missing > 0 {
                    t += &format!(", {missing} without a price");
                }
                Some(if quotes == 0 { Bad("none has come".into()) } else { Good(t) })
            }
            5 => {
                let closes = self.closes.get(&spot("NIFTY"));
                let last = closes.and_then(|l| l.range(..self.session).rev().find_map(|(d, c)| c.map(|_| *d)));
                match last {
                    Some(d) => Some(Good(date(d))),
                    None if late => Some(Bad("not there yet; they are asked for again".into())),
                    None => None,
                }
            }
            _ => {
                let (right, wrong) = self.compare();
                Some(match wrong {
                    Some(w) => Bad(w),
                    None if right == 0 && !self.book.closed => Good("no bid and ask yet".into()),
                    None => Good(format!("{right} right")),
                })
            }
        }
    }
    /// Works out bid and ask of every ratio straight from the feed's prices, and compares them with the cells. Gives how
    /// many are right, and the first that is not.
    pub fn compare(&mut self) -> (usize, Option<String>) {
        let mut right = 0;
        for i in 0..3 {
            let s = self.book.blocks[i].clone();
            if self.changed_by_hand(i) {
                continue;
            }
            for (n, (first, second)) in s.pairs().into_iter().enumerate() {
                let price = |strike: i32| {
                    let c = crate::feed::Contract { script: s.script.clone(), day: s.expiry, strike, put: s.put };
                    let q = self.book.live.as_ref()?.quotes.get(&c.topic())?;
                    let (b, a) = self.book.sides(q);
                    Some((b?, a?))
                };
                let (Some(one), Some(two)) = (price(first), price(second)) else { continue };
                for (g, q) in s.qty.iter().enumerate() {
                    let [sold, bought] = q.map(f64::from);
                    let want = [two.0 * bought - one.1 * sold, two.1 * bought - one.0 * sold];
                    for (k, want) in want.into_iter().enumerate() {
                        let c = SEEN + i as u32 * WIDE + 1 + 3 * g as u32 + k as u32;
                        let has = self.book.get(Addr { s: self.book.ratio, c, r: 7 + n as u32 });
                        if matches!(has, V::Num(v) if (v - want).abs() < 1e-6) {
                            right += 1;
                        } else {
                            let name = crate::view::called(&s.script);
                            return (
                                right,
                                Some(format!("{name} {first}-{second} at {}: should be {want:.2}", s.ratio(g))),
                            );
                        }
                    }
                }
            }
        }
        (right, None)
    }
    /// Has the user put own formulas into this container? Then its numbers are the user's own.
    fn changed_by_hand(&self, i: usize) -> bool {
        let from = crate::calc::column("DE").unwrap_or(1) + i as u32 * WIDE;
        let tab = &self.book.tabs[self.book.ratio as usize];
        tab.edits.keys().any(|k| (from..from + WIDE).contains(&k.0))
    }
    /// The place of the copy of the settings that was good last.
    fn spare(file: &std::path::Path) -> std::path::PathBuf {
        file.with_file_name("Ratio-saved-copy.txt")
    }
    fn try_file(&mut self) -> Result<String, String> {
        let Some(f) = self.file.clone() else { return Ok("not kept".into()) };
        if !f.exists() {
            return Ok("nothing changed yet".into());
        }
        let text = std::fs::read_to_string(&f).map_err(|e| format!("they cannot be read: {e}"))?;
        if !text.starts_with("Ratio ") {
            return Err("the file is damaged".into());
        }
        // Can it be written? Without changing anything in it.
        std::fs::OpenOptions::new().append(true).open(&f).map_err(|e| format!("they cannot be saved: {e}"))?;
        Ok("read".into())
    }
    /// After a good check the settings are copied, for a day on which their file is damaged.
    fn keep_good(&self) {
        if let Some(f) = &self.file
            && std::fs::read_to_string(f).is_ok_and(|t| t.starts_with("Ratio "))
        {
            let _ = std::fs::copy(f, Self::spare(f));
        }
    }
    /// The settings; when their file is damaged, those of the last good check. True when it was so.
    pub fn read_file(f: &std::path::Path) -> Option<(String, bool)> {
        let good = |f: &std::path::Path| std::fs::read_to_string(f).ok().filter(|t| t.starts_with("Ratio "));
        match std::fs::read(f) {
            Ok(b) => match good(f) {
                Some(t) => Some((t, false)),
                // What can still be read is better than nothing.
                None => good(&Self::spare(f))
                    .map(|t| (t, true))
                    .or_else(|| Some((String::from_utf8_lossy(&b).into_owned(), false))),
            },
            Err(_) => None,
        }
    }
}

/// The list over the window, each step with its tick.
pub fn draw(p: &mut Painter, st: &State, w: f32, h: f32) {
    let t = p.t;
    let Some(s) = &st.start else { return };
    st.motion.stir();
    p.rect(0., 0., w, h, t.bg.opacity(0.88));
    p.hit([0., 0., w, h], Act::None);
    let (cw, ch) = (560f32.min(w - 20.), 96. + STEPS.len() as f32 * 34. + 62.);
    let (x, y) = ((w - cw) / 2., ((h - ch) / 2.).max(8.));
    p.round(x + 2., y + 6., cw, ch, 12., gpui::black().opacity(0.35));
    p.frame(x, y, cw, ch, 12., t.pane, t.line);
    let ist = glitch::stamp(st.now);
    let hour = ist.get(11..13).and_then(|h| h.parse().ok()).unwrap_or(9);
    let hello = match hour {
        4..12 => "Good morning",
        12..17 => "Good afternoon",
        _ => "Good evening",
    };
    let bad = s.found.iter().any(|f| matches!(f, Bad(_)));
    p.text(hello, x + 28., y + 18., 28., St(20., 700, t.text), Al::L);
    let line = match (s.done.is_some(), bad) {
        (true, false) => "Everything is loaded and right.",
        (true, true) => "Ready. What is marked red is listed under Glitches.",
        _ => "Ratio loads everything and checks itself...",
    };
    p.text(line, x + 28., y + 46., 20., St(13.5, 500, t.mid), Al::L);
    p.text(&date(st.today), x + cw - 28., y + 18., 28., St(13.5, 600, t.mid), Al::R);

    // How far it is.
    let part = st.motion.ease(crate::motion::Id::Slider(9), s.found.len() as f32 / STEPS.len() as f32, 0.12, 2.);
    p.round(x + 28., y + 76., cw - 56., 5., 2.5, t.well);
    p.round(x + 28., y + 76., ((cw - 56.) * part).max(5.), 5., 2.5, if bad { t.bad } else { t.focus });

    for (n, name) in STEPS.iter().enumerate() {
        let ly = y + 94. + n as f32 * 34.;
        let (mx, my) = (x + 38., ly + 17.);
        let found = s.found.get(n);
        let next = n == s.found.len();
        let ink = if found.is_some() || next { t.text } else { t.dim };
        match found {
            Some(Good(_)) => {
                p.round(mx - 9., my - 9., 18., 18., 9., t.good.opacity(0.2));
                p.stroke([(mx - 4., my), (mx - 1., my + 3.5), (mx + 4.5, my - 3.5)].into_iter().map(Some), 1.8, t.good);
            }
            Some(Bad(_)) => {
                p.round(mx - 9., my - 9., 18., 18., 9., t.bad.opacity(0.2));
                for d in [1., -1.] {
                    p.stroke([(mx - 3.5, my - 3.5 * d), (mx + 3.5, my + 3.5 * d)].into_iter().map(Some), 1.8, t.bad);
                }
            }
            None if next => {
                // Three dots that take turns.
                let at = (s.from.elapsed().as_millis() / 220 % 3) as usize;
                for k in 0..3 {
                    let c = t.focus.opacity(if k == at { 1. } else { 0.3 });
                    p.round(mx - 8. + k as f32 * 6., my - 2., 4., 4., 2., c);
                }
            }
            None => p.round(mx - 2.5, my - 2.5, 5., 5., 2.5, t.dim.opacity(0.6)),
        }
        let nw = p.text(name, x + 60., ly, 34., St(14., 600, ink), Al::L);
        if let Some(Good(what) | Bad(what)) = found {
            let c = if matches!(found, Some(Bad(_))) { t.bad } else { t.mid };
            let room = cw - 60. - nw - 16. - 28.;
            let mut style = St(12.5, 500, c);
            style.0 *= (room / p.width(what, style).max(1.)).clamp(0.75, 1.);
            p.clip(x + 60. + nw + 16., ly, room, 34., |p| {
                p.text(what, x + cw - 28., ly, 34., style, Al::R);
            });
        }
    }
    let b = [x + cw - 28. - 104., y + ch - 46., 104., 30.];
    let hot = p.hit(b, Act::Open);
    p.frame(b[0], b[1], b[2], b[3], 7., if hot { t.raise } else { t.well }, if hot { t.focus } else { t.line });
    p.text("Open now", b[0] + 52., b[1], 30., St(13., 600, t.text), Al::C);
}
