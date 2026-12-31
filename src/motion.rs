//! Small movements: lists fade in, the frame glides to the next cell, the wheel scrolls smoothly. Only what is drawn
//! moves; clicks and keys always act on the final places at once. While nothing moves no frame is drawn.
use crate::calc::Addr;
use std::{
    cell::{Cell, RefCell},
    time::Instant,
};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Id {
    /// The change to another set of colours: how many there have been.
    Theme(u32),
    /// Buttons of the title bar, tools beside them, sheet tabs, scroll bars, boxes of the containers.
    Button(u8),
    Tool(usize),
    Tab(u16),
    Slider(u8),
    Box(usize, u32, u32),
    /// Buttons of the board: index and ratio.
    Pick(usize, i32),
    /// Left edge and width of the mark on the active tab.
    Mark(u8),
    /// Sheet, and one of the four numbers of the frame round the selection.
    Ring(u16, u8),
    /// Things that open: the last number tells one from the next.
    Menu(u32, u32),
    Ask,
    List(usize, u32),
    Functions,
    Tip,
    /// Rows or columns under way; filter buttons of a sheet; a tick in their list.
    Flow(u32),
    Sieve(u16, u32),
    Check(u32),
}

/// Place a wheel turn is on its way to.
#[derive(Clone, Copy)]
pub struct Glide {
    /// The sheet.
    pub of: u16,
    pub to: (f32, f32),
    at: (f32, f32),
    /// Where it was put last; if it is elsewhere now, something else has scrolled.
    pub last: (f32, f32),
}
impl Glide {
    pub fn new(of: u16, at: (f32, f32), to: (f32, f32)) -> Self {
        Self { of, to, at, last: at }
    }
}

#[derive(Default)]
pub struct Motion {
    pub on: bool,
    last: Cell<Option<Instant>>,
    dt: Cell<f32>,
    busy: Cell<bool>,
    frame: Cell<u64>,
    values: RefCell<crate::track::Map<Id, (f32, u64)>>,
    /// What each cell showed, how strongly its change still glows, and when it was last drawn.
    glow: RefCell<crate::track::Map<Addr, (u64, f32, u64)>>,
}
impl Motion {
    /// Begins a frame.
    pub fn begin(&self) {
        let now = Instant::now();
        let gap = self.last.replace(Some(now)).map_or(1., |t| (now - t).as_secs_f32());
        // After a rest the first step is that of one frame.
        self.dt.set(if self.busy.replace(false) { gap.min(0.05) } else { gap.min(0.012) });
        let f = self.frame.get() + 1;
        self.frame.set(f);
        self.values.borrow_mut().retain(|_, v| v.1 + 1 >= f);
        self.glow.borrow_mut().retain(|_, v| v.2 + 1 >= f);
    }
    /// Must another frame follow?
    pub fn busy(&self) -> bool {
        self.busy.get()
    }
    /// Asks for another frame.
    pub fn stir(&self) {
        self.busy.set(self.on);
    }
    fn part(&self, tau: f32) -> f32 {
        1. - (-self.dt.get() / tau).exp()
    }
    /// A number on its way to `to`: quickly at first, then slower. What is new, or further off than `far`, is there
    /// at once.
    pub fn ease(&self, id: Id, to: f32, tau: f32, far: f32) -> f32 {
        if !self.on {
            return to;
        }
        let f = self.frame.get();
        let mut all = self.values.borrow_mut();
        let v = all.entry(id).or_insert((to, f));
        if v.1 != f {
            v.1 = f;
            v.0 += (to - v.0) * self.part(tau);
        }
        // The smallest step that could still be seen.
        let near = if far > 10. { 0.3 } else { 0.01 };
        if (to - v.0).abs() < near || (to - v.0).abs() > far {
            v.0 = to;
        }
        if v.0 != to {
            self.busy.set(true);
        }
        v.0
    }
    /// 0 to 1 for something that has just opened, after a wait. Times in seconds.
    pub fn open(&self, id: Id, wait: f32, takes: f32) -> f32 {
        if !self.on {
            return 1.;
        }
        let f = self.frame.get();
        let mut all = self.values.borrow_mut();
        let v = all.entry(id).or_insert((0., f));
        if v.1 != f {
            (v.0, v.1) = (v.0 + self.dt.get(), f);
        }
        let k = ((v.0 - wait) / takes).clamp(0., 1.);
        if k < 1. {
            self.busy.set(true);
        }
        1. - (1. - k).powi(3)
    }
    /// Forgets what the cells showed, as other contents stand in them now.
    pub fn settled(&self) {
        self.glow.borrow_mut().clear();
    }
    /// How strongly a cell glows because what it shows has just changed.
    pub fn glow(&self, a: Addr, shows: &str) -> f32 {
        if !self.on {
            return 0.;
        }
        use std::hash::{Hash, Hasher};
        let mut h = crate::track::Quick::default();
        shows.hash(&mut h);
        let (h, f) = (h.finish(), self.frame.get());
        let mut all = self.glow.borrow_mut();
        let v = all.entry(a).or_insert((h, 0., f));
        if v.2 != f {
            v.2 = f;
            v.1 *= 1. - self.part(0.16);
        }
        if v.0 != h {
            (v.0, v.1) = (h, 1.);
        }
        if v.1 < 0.04 {
            v.1 = 0.;
        } else {
            self.busy.set(true);
        }
        v.1
    }
    /// One step of a wheel turn. Returns the new place and whether it has arrived.
    pub fn glide(&self, g: &mut Glide) -> bool {
        let k = self.part(0.045);
        g.at = (g.at.0 + (g.to.0 - g.at.0) * k, g.at.1 + (g.to.1 - g.at.1) * k);
        let done = (g.to.0 - g.at.0).abs() < 0.7 && (g.to.1 - g.at.1).abs() < 0.7;
        if done {
            g.at = g.to;
        } else {
            self.busy.set(true);
        }
        g.last = (g.at.0.round(), g.at.1.round());
        done
    }
}

/// Has the user left animations on in Windows?
pub fn wanted() -> bool {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn SystemParametersInfoW(what: u32, a: u32, out: *mut i32, b: u32) -> i32;
        }
        let mut on = 1;
        // SAFETY: 0x1042 (SPI_GETCLIENTAREAANIMATION) writes one BOOL to `out`, which lives through the call.
        let ok = unsafe { SystemParametersInfoW(0x1042, 0, &mut on, 0) };
        ok == 0 || on != 0
    }
    #[cfg(not(windows))]
    true
}
