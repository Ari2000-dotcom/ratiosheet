//! The sets of colours. All keep the Excel block's colour map, so a column means the same thing in each:
//! olive for pairs, purple for the best values, blue for the first ratio, green for the second.
use gpui::{Hsla, Rgba, rgb};

#[derive(Clone, Copy)]
pub struct Theme {
    pub bg: Hsla,
    pub pane: Hsla,
    pub well: Hsla,
    pub raise: Hsla,
    pub line: Hsla,
    pub text: Hsla,
    pub mid: Hsla,
    pub dim: Hsla,
    pub focus: Hsla,
    pub bad: Hsla,
    /// For a price that has gone up; `bad` is for down.
    pub good: Hsla,
    /// Column names, then the boxes under them.
    pub head: [Hsla; 2],
    pub input: [Hsla; 2],
    /// Best-value row, date box, strike pairs: background and ink.
    pub best: [Hsla; 2],
    pub date: [Hsla; 2],
    pub pair: [Hsla; 2],
    /// Each ratio: strong background, its ink, cell background, cell ink, grid line.
    pub ratio: [[Hsla; 5]; 2],
    /// The lowest straddle, on the ground of the best values.
    pub low: [Hsla; 2],
    /// Lights of the Excel file, background and ink: best value, best step from row to row, a dip between two rows.
    pub lights: [[Hsla; 2]; 3],
    veil: f32,
}

/// One set of colours to choose from.
pub struct Hue {
    pub name: &'static str,
    pub note: &'static str,
    /// Dark writing on a pale ground.
    pub light: bool,
    /// How far the fill colours of the Excel file are toned down.
    veil: f32,
    table: [u32; 36],
}
/// Every set keeps apart what must be read: src/tests.rs measures the contrast. The first two are the oldest; new ones
/// go at the end of their kind. A set is saved by its name.
pub const HUES: [Hue; 9] = [
    // From Quantdesk's charcoal.
    Hue {
        name: "Charcoal",
        note: "the first dark set",
        light: false,
        veil: 0.,
        table: [
            0x0f1010, 0x1a1b1b, 0x121313, 0x343636, 0x373939, 0xe4e4e0, 0xb0b1ad, 0x8b8d89, 0xf4e3a1, 0xe89a90, //
            0x2f2d22, 0xcfc9b0, 0x232322, 0xf3efdf, //
            0x2c2540, 0xd5ccea, 0x4a4632, 0xf3efdf, 0x26251d, 0xe9e4d0, //
            0x1f5361, 0xe0f3f8, 0x172529, 0xcfe6ec, 0x24383e, //
            0x47581f, 0xf0f6dd, 0x20271a, 0xdfe9c9, 0x323c27, //
            0xd99694, 0x000000, 0xc0504d, 0xffffff, 0xfdeada, 0x000000,
        ],
    },
    // The Excel file's own colours.
    Hue {
        name: "Excel",
        note: "as in your file",
        light: true,
        veil: 0.,
        table: [
            0x8d8f8c, 0xffffff, 0xf7f6f0, 0xfff2c4, 0x6d6a55, 0x1b1b18, 0x43443d, 0x5e5f57, 0x1b1b18, 0xa3221a, //
            0x494529, 0xffffff, 0xddd9c4, 0x000000, //
            0x403151, 0xe4dfec, 0xc4bd97, 0x000000, 0x494529, 0xffffff, //
            0x215967, 0xdaeef3, 0xb7dee8, 0x000000, 0x7fa9b5, //
            0x4f6228, 0xebf1de, 0xd8e4bc, 0x000000, 0xa3b57f, //
            0xd99694, 0x000000, 0xc0504d, 0xffffff, 0xfdeada, 0x000000,
        ],
    },
    Hue {
        name: "Midnight blue",
        note: "calm blue",
        light: false,
        veil: 0.22,
        table: [
            0x0e1623, 0x18212e, 0x111a26, 0x343e4c, 0x343e4c, 0xced5e0, 0xa4adbb, 0x88919f, 0x9bcfef, 0xdf9a90, //
            0x372f1f, 0xcec7b5, 0x1f2835, 0xd5dbe4, //
            0x352d4b, 0xccc7df, 0x4e4633, 0xe3decf, 0x2e281c, 0xdad4c4, //
            0x1e525e, 0xdaecf0, 0x172b30, 0xc3d7dc, 0x213a40, //
            0x425430, 0xe2ecda, 0x242a1f, 0xd0dac7, 0x313829, //
            0xc28f8e, 0x1a1414, 0x7a3f3c, 0xf3e4df, 0xd0c3a7, 0x1d1a15,
        ],
    },
    Hue {
        name: "Warm night",
        note: "less blue light, for late hours",
        light: false,
        veil: 0.22,
        table: [
            0x18120d, 0x231d17, 0x1c1611, 0x403933, 0x403933, 0xd2cdc8, 0xb2aba5, 0x968f8a, 0xe0b580, 0xdf9a90, //
            0x332d22, 0xcec7b5, 0x2a241e, 0xd8d3d0, //
            0x392b37, 0xd2c6d0, 0x4b4330, 0xe3decf, 0x2b261c, 0xdad4c4, //
            0x344d4e, 0xd9eced, 0x1c2828, 0xc3d7d8, 0x283636, //
            0x494e27, 0xe7ead7, 0x25271a, 0xd5d8c4, 0x323524, //
            0xc28f8e, 0x1a1414, 0x763c39, 0xf3e4df, 0xd0c3a7, 0x1d1a15,
        ],
    },
    Hue {
        name: "Forest",
        note: "soft green",
        light: false,
        veil: 0.22,
        table: [
            0x0e1712, 0x18221c, 0x111b15, 0x343f39, 0x343f39, 0xcbd3ce, 0xa5afa9, 0x8a948e, 0xa3dbad, 0xdf9a90, //
            0x342e22, 0xcec7b5, 0x1f2923, 0xd3d9d5, //
            0x332d46, 0xcbc7dc, 0x4c4431, 0xe3decf, 0x2c271d, 0xdad4c4, //
            0x265155, 0xd9ecee, 0x182a2c, 0xc3d7d9, 0x23383b, //
            0x42522e, 0xe3ecd9, 0x23291d, 0xd0dac6, 0x303728, //
            0xc28f8e, 0x1a1414, 0x783e3b, 0xf3e4df, 0xd0c3a7, 0x1d1a15,
        ],
    },
    Hue {
        name: "Soft grey",
        note: "low contrast",
        light: false,
        veil: 0.22,
        table: [
            0x212326, 0x2c2e31, 0x242729, 0x494c4f, 0x494c4f, 0xd6d8da, 0xaaadaf, 0x999c9e, 0xe0d0a5, 0xdf9a90, //
            0x423e35, 0xcec7b5, 0x333638, 0xdcdee0, //
            0x433c58, 0xcbc7dd, 0x5d5541, 0xe3decf, 0x3a362e, 0xdad4c4, //
            0x34616c, 0xdaecf0, 0x26393e, 0xc3d7dc, 0x31484e, //
            0x51633f, 0xe2ecda, 0x32382c, 0xd0dac7, 0x3f4737, //
            0xc28f8e, 0x1a1414, 0x8b4e4b, 0xf3e4df, 0xd0c3a7, 0x1d1a15,
        ],
    },
    Hue {
        name: "Cream paper",
        note: "like a book",
        light: true,
        veil: 0.,
        table: [
            0xcec7b8, 0xf2ece0, 0xe9e2d4, 0xdbd0ba, 0xbcb5a7, 0x312d27, 0x514d44, 0x646057, 0x744b27, 0x993a31, //
            0xcbc2ac, 0x3a3529, 0xece6d9, 0x2b2923, //
            0xc7c0d7, 0x393049, 0xc6bca0, 0x2f2b20, 0xdbd4c0, 0x373327, //
            0x94bfce, 0x132d35, 0xcce1e7, 0x1f3137, 0xb1cbd3, //
            0xabc097, 0x222d17, 0xd6e0cd, 0x293121, 0xbecbb4, //
            0xf5c9cd, 0x2b1e1d, 0xe08c82, 0x211513, 0xf4e5bd, 0x322e22,
        ],
    },
    Hue {
        name: "Sage green",
        note: "soft green",
        light: true,
        veil: 0.,
        table: [
            0xbec9be, 0xe4eee4, 0xdae5da, 0xc4d5c3, 0xadb8ac, 0x2a2f2a, 0x494f49, 0x5c635c, 0x2a583c, 0x993a31, //
            0xc9c0aa, 0x3a3529, 0xdee8de, 0x262a26, //
            0xc5bed6, 0x393049, 0xc4ba9e, 0x2f2b20, 0xdad2be, 0x373327, //
            0x93becc, 0x132d35, 0xcadfe6, 0x1f3137, 0xb0c9d2, //
            0xa9be96, 0x222d17, 0xd5dfcc, 0x293121, 0xbdc9b2, //
            0xf5c9cd, 0x2b1e1d, 0xe08c82, 0x211513, 0xf3e4bc, 0x322e22,
        ],
    },
    Hue {
        name: "Mist blue",
        note: "cool and pale",
        light: true,
        veil: 0.,
        table: [
            0xc0cbd2, 0xe7f0f6, 0xdce6ed, 0xc5d5e0, 0xaeb9c0, 0x2a2f32, 0x484e52, 0x5b6166, 0x2a527a, 0x993a31, //
            0xcdc3ad, 0x3a3529, 0xe0e9ef, 0x252a2c, //
            0xc9c1d9, 0x393049, 0xc8bda1, 0x2f2b20, 0xddd5c2, 0x373327, //
            0x96c1cf, 0x132d35, 0xcee2e9, 0x1f3137, 0xb3ccd5, //
            0xacc199, 0x222d17, 0xd8e2cf, 0x293121, 0xc0ccb5, //
            0xf5c9cd, 0x2b1e1d, 0xe08c82, 0x211513, 0xf6e7bf, 0x322e22,
        ],
    },
];
/// Where a set stands in the list; the first one for a name that is not known.
pub fn hue(name: &str) -> usize {
    HUES.iter().position(|h| h.name.eq_ignore_ascii_case(name)).unwrap_or(0)
}

fn mix(a: Hsla, b: Hsla, k: f32) -> Hsla {
    let (a, b) = (Rgba::from(a), Rgba::from(b));
    let m = |a: f32, b: f32| a + (b - a) * k;
    Rgba { r: m(a.r, b.r), g: m(a.g, b.g), b: m(a.b, b.b), a: m(a.a, b.a) }.into()
}

impl Theme {
    /// On the way from one set (0) to another (1).
    pub fn between(a: Self, b: Self, k: f32) -> Self {
        if k <= 0. || k >= 1. {
            return if k <= 0. { a } else { b };
        }
        let mix = |a: Hsla, b: Hsla| mix(a, b, k);
        let two = |a: [Hsla; 2], b: [Hsla; 2]| [mix(a[0], b[0]), mix(a[1], b[1])];
        Self {
            bg: mix(a.bg, b.bg),
            pane: mix(a.pane, b.pane),
            well: mix(a.well, b.well),
            raise: mix(a.raise, b.raise),
            line: mix(a.line, b.line),
            text: mix(a.text, b.text),
            mid: mix(a.mid, b.mid),
            dim: mix(a.dim, b.dim),
            focus: mix(a.focus, b.focus),
            bad: mix(a.bad, b.bad),
            good: mix(a.good, b.good),
            head: two(a.head, b.head),
            input: two(a.input, b.input),
            best: two(a.best, b.best),
            date: two(a.date, b.date),
            pair: two(a.pair, b.pair),
            ratio: std::array::from_fn(|g| std::array::from_fn(|i| mix(a.ratio[g][i], b.ratio[g][i]))),
            lights: std::array::from_fn(|i| two(a.lights[i], b.lights[i])),
            low: two(a.low, b.low),
            veil: a.veil + (b.veil - a.veil) * k,
        }
    }
    /// A fill colour from the Excel file or the colour list, toned down where the set asks for it.
    pub fn fill(&self, c: u32) -> Hsla {
        if self.veil > 0. { mix(rgb(c).into(), self.pane, self.veil) } else { rgb(c).into() }
    }
    pub fn get(n: usize) -> Self {
        let Hue { table: c, veil, light, .. } = &HUES[n.min(HUES.len() - 1)];
        let h = |i: usize| Hsla::from(rgb(c[i]));
        let two = |i| [h(i), h(i + 1)];
        let good = Hsla::from(rgb(if *light { 0x1c6433 } else { 0x86d39a }));
        Self {
            bg: h(0),
            pane: h(1),
            well: h(2),
            raise: h(3),
            line: h(4),
            text: h(5),
            mid: h(6),
            dim: h(7),
            focus: h(8),
            bad: h(9),
            good,
            head: two(10),
            input: two(12),
            best: two(14),
            date: two(16),
            pair: two(18),
            ratio: [std::array::from_fn(|i| h(20 + i)), std::array::from_fn(|i| h(25 + i))],
            lights: [two(30), two(32), two(34)],
            // On a pale set the pointer's colour does not stand out from the ground: there it is turned round.
            low: if *light { [h(15), h(14)] } else { [h(8).opacity(0.14), h(8)] },
            veil: *veil,
        }
    }
}
