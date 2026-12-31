//! Checks of the whole app: the functions against the real Excel, the workbook, the RATIO formulas, keys and clicks.
use crate::{
    book::{Book, SEEN, Step, WIDE},
    calc::{Addr, E, Rng, V, cell, moved},
    fmt,
    funcs::FUNCS,
    sheet::{Field, Sheet, Val, days},
    state::{State, inside, suggest},
};
use gpui::{KeyDownEvent, Keystroke};

fn today() -> i64 {
    days(2026, 12, 26)
}
fn book() -> Book {
    Book::new(
        [Sheet::picture(), Sheet::starter("NIFTY", true, today()), Sheet::starter("BANKNIFTY", false, today())],
        true,
    )
}
fn at(b: &Book, tab: &str, a: &str) -> Addr {
    let (c, r) = cell(a).unwrap();
    Addr { s: b.tab(tab).unwrap(), c, r }
}
fn put(b: &mut Book, a: Addr, t: &str) {
    b.apply(Step::Cells(vec![(a, Some(t.into()))]));
}
fn num(b: &mut Book, tab: &str, a: &str) -> f64 {
    let a = at(b, tab, a);
    match b.get(a) {
        V::Num(n) => n,
        v => panic!("{a:?} is {v:?}: {}", b.text(a)),
    }
}
fn near(a: f64, b: f64) -> bool {
    a == b || (a - b).abs() <= 1e-9 * a.abs().max(b.abs()) || (a - b).abs() < 1e-13
}
fn near_loose(a: f64, b: f64) -> bool {
    a == b || (a - b).abs() <= 1e-5 * a.abs().max(b.abs())
}
/// Compares with what Excel gave: N number, S text, B logical, E error, Z nothing.
fn same(v: &V, want: &str) -> bool {
    let (k, w) = want.split_at(1);
    match (v, k) {
        (V::Num(n), "N") => near(*n, w.parse().unwrap()),
        (V::Str(s), "S") if w.starts_with('{') => {
            // A table as text: number by number, as the 15th digit may differ.
            let cut = |t: &str| t.split([',', ';', '{', '}']).map(String::from).collect::<Vec<_>>();
            let (a, b) = (cut(s), cut(w));
            let marks = |t: &str| t.chars().filter(|c| ",;{}".contains(*c)).collect::<String>();
            let one = |a: &String, b: &String| match (a.parse::<f64>(), b.parse::<f64>()) {
                (Ok(a), Ok(b)) => (a - b).abs() <= 1e-9 * a.abs().max(1e-5),
                _ => a == b,
            };
            marks(s) == marks(w) && a.len() == b.len() && a.iter().zip(&b).all(|(a, b)| one(a, b))
        }
        (V::Str(s), "S") => **s == *w,
        (V::Bool(b), "B") => w == if *b { "True" } else { "False" },
        (V::Err(e), "E") => e.text() == w,
        _ => false,
    }
}

#[test]
fn functions_match_the_real_excel() {
    let mut b = book();
    let s = b.add_tab();
    let data: [[&str; 6]; 7] = [
        ["10", "'NIFTY", "25200", "145.35", "46385", "TRUE"],
        ["20", "'BANKNIFTY", "25250", "117.45", "46386", "FALSE"],
        ["30", "'nifty", "25300", "93.45", "46392", "TRUE"],
        ["-5", "'BSX", "25350", "72.8", "46399", ""],
        ["0", "'MIDCPNIFTY", "25400", "55.25", "46406", "'x"],
        ["7.5", "'NIFTY 50", "25450", "41.1", "45000", "''12"],
        ["", "'a*b", "25500", "", "1", ""],
    ];
    for (y, l) in data.iter().enumerate() {
        for (x, t) in l.iter().enumerate().filter(|t| !t.1.is_empty()) {
            // Text that looks like a number.
            let t = if *t == "''12" { "'12" } else { t };
            put(&mut b, Addr { s, c: x as u32 + 1, r: y as u32 + 1 }, t);
        }
    }
    let (mut bad, mut all) = (vec![], 0);
    for l in include_str!("../assets/excel_check.tsv").lines().chain(include_str!("../assets/excel_check2.tsv").lines())
    {
        let (f, want) = l.split_once('\t').unwrap();
        let a = Addr { s, c: 26, r: 50 };
        put(&mut b, a, &format!("={f}"));
        let v = b.get(a);
        all += 1;
        let loose = f.starts_with("BESSEL") || f.starts_with("XIRR");
        if !(same(&v, want)
            || loose && matches!((&v, want.split_at(1)), (V::Num(n), ("N", w)) if near_loose(*n, w.parse().unwrap())))
        {
            bad.push(format!("{f}: Excel {want}, here {v:?}"));
        }
    }
    assert!(all > 400);
    assert!(bad.is_empty(), "{} of {all} differ:\n{}", bad.len(), bad.join("\n"));
}

/// Every formula of the user's sheets against the value Excel had saved. The list is large, so it stays outside
/// the project: set RATIO_CHECK to its place.
#[test]
fn workbook_matches_the_saved_values() {
    let Ok(f) = std::env::var("RATIO_CHECK") else { return };
    let mut b = book();
    b.set_sample(false);
    // Some formulas of Sheet1 act on the time of day, so the clock stands at the time of saving.
    let clock = at(&b, "Sheet1", "FR3");
    put(&mut b, clock, "46382.53307071759");
    let list: Vec<(Addr, String)> = std::fs::read_to_string(f)
        .unwrap()
        .lines()
        .map(|l| {
            let p: Vec<&str> = l.splitn(3, '\t').collect();
            (at(&b, p[0], p[1]), p[2].to_string())
        })
        .collect();
    let time = std::time::Instant::now();
    b.calc(&list.iter().map(|l| l.0).collect::<Vec<_>>());
    println!("{} formulas in {:?}", list.len(), time.elapsed());
    let mut bad = vec![];
    for (a, want) in &list {
        let v = b.get(*a);
        let ok = match (&v, fmt::read(want).0) {
            (V::Num(x), V::Num(y)) => near(*x, y),
            (V::Str(x), V::Blank) => x.is_empty(),
            (x, y) => *x == y,
        };
        if !ok {
            bad.push(format!(
                "{}!{} {}: saved {want}, here {v:?}",
                b.tabs[a.s as usize].name,
                crate::calc::name(a.c, a.r),
                b.text(*a)
            ));
        }
    }
    println!("{} differ\n{}", bad.len(), bad.iter().take(40).cloned().collect::<Vec<_>>().join("\n"));
    assert!(bad.is_empty(), "see the list above");
}

#[test]
fn ratio_keeps_the_excel_formulas_and_places() {
    let b = book();
    let t = |a: &str| b.text(at(&b, "RATIO", a)).into_owned();
    assert_eq!(t("DW7"), "=($DQ7*DX$6-$DP7*DW$6)");
    assert_eq!(t("DX8"), "=$DR8*DX$6-$DO8*DW$6");
    assert_eq!(t("DY9"), "=(($DO9+$DP9)*DW$6+($DQ9+$DR9)*DX$6)*0.0010225");
    assert_eq!((t("DV7"), t("DH8"), t("DW5")), ("=DH7&\"-\"&DL7".into(), "=DH7+DJ$4".into(), "=EO6".into()));
    assert_eq!(t("EO6"), "=AGGREGATE(14,6,EO7:EO$20,1)-0.02");
    assert_eq!(t("DV21"), "");
    // The next container is the same block 64 columns on.
    assert_eq!(t("GI7"), "=($GC7*GJ$6-$GB7*GI$6)");
    // The charge is that of the Excel block, whatever the script is.
    assert_eq!(t("GK7"), "=(($GA7+$GB7)*GI$6+($GC7+$GD7)*GJ$6)*0.0010225");
    assert_eq!(t("IZ7"), "=(($IM7+$IN7)*IX$6+($IO7+$IP7)*IY$6)*0.0010225");
    assert!(t("GA7").contains("MarketWatch!$AP$16:$AT$4938"));
}

/// EXP is (bid + ask) of both strikes, each by its quantity, by the charge of the Excel block, for every script.
#[test]
fn exp_is_the_same_for_every_script() {
    let mut b = book();
    let (mut rows, mut priced) = (0, 0);
    for script in crate::sheet::scripts() {
        for i in 0..3u32 {
            b.apply(crate::book::Step::Block(i as usize, Sheet::starter(script, i == 1, today())));
            let pairs = b.blocks[i as usize].pairs().len() as u32;
            assert!(pairs > 5, "{script}");
            for r in 7..7 + pairs {
                let place =
                    |c: &str| Addr { s: b.ratio, c: crate::calc::column(c).unwrap() + i * crate::book::WIDE, r };
                let legs = ["DO", "DP", "DQ", "DR"].map(place);
                let exps = [(place("DY"), 2.), (place("EB"), 3.)];
                let v = legs.map(|a| if let V::Num(n) = b.get(a) { Some(n) } else { None });
                for (a, q) in exps {
                    let f = b.text(a).into_owned();
                    assert!(f.starts_with("=((") && f.ends_with(")*0.0010225"), "{script} {i} {r} {f}");
                    rows += 1;
                    if let [Some(w), Some(x), Some(y), Some(z)] = v {
                        let V::Num(e) = b.get(a) else { panic!("{script} {i} {r}") };
                        assert!((e - ((w + x) * q + y + z) * 0.0010225).abs() < 1e-9, "{script} {i} {r} {e}");
                        priced += 1;
                    }
                }
            }
        }
    }
    println!("{rows} EXP cells, {priced} with prices");
    assert!(priced > 100);
}

#[test]
fn ratio_values_from_the_sample_prices() {
    let mut b = book();
    // NIFTY container, 25200-25250 PE: bid and ask 72.55 73.75 and 94.15 95.35, ratio 2:1.
    let r = 7 + (25200 - 24000) / 50;
    let v = |b: &mut Book, c: &str, r: i32| num(b, "RATIO", &format!("{c}{r}"));
    assert!(near(v(&mut b, "GI", r), 94.15 - 2. * 73.75));
    assert!(near(v(&mut b, "GJ", r), 95.35 - 2. * 72.55));
    assert!(near(v(&mut b, "GK", r), ((72.55 + 73.75) * 2. + 94.15 + 95.35) * 0.0010225));
    assert!(near(v(&mut b, "GL", r), 94.15 - 3. * 73.75));
    // The best is the largest middle of BP and SP, less 0.02 as in the Excel file.
    let mut best = f64::MIN;
    for r in 7..37 {
        let a = at(&b, "RATIO", &format!("GI{r}"));
        if let V::Num(x) = b.get(a) {
            best = best.max((x + v(&mut b, "GJ", r)) / 2.);
        }
    }
    assert!(near(v(&mut b, "GI", 5), best - 0.02));
    // No price: an error inside, never a number that could look best.
    for a in ["DW7", "DW5", "DX5", "DV5"] {
        let a = at(&b, "RATIO", a);
        assert!(matches!(b.get(a), V::Err(_)), "{a:?}");
    }
    // Every shown value of the block is a number or a missing price, never a broken formula.
    for a in (3..60).flat_map(|r| (109..300).map(move |c| (c, r))) {
        let a = Addr { s: b.ratio, c: a.0, r: a.1 };
        assert!(!matches!(b.get(a), V::Err(E::Name | E::Ref | E::Value | E::Div)), "{a:?} {}", b.text(a));
    }
}

#[test]
fn synthetic_from_the_sample_prices() {
    let mut b = book();
    let v = |b: &mut Book, a: &str| num(b, "SYNTHETIC", a);
    assert_eq!((v(&mut b, "B15"), v(&mut b, "B17")), (25280.4, 25300.));
    let want = [(25276.4, 25271.6), (25274.9, 25272.1), (25273.8, 25272.45), (25274.55, 25272.05), (25275.1, 25270.8)];
    for (c, w) in "EFGHI".chars().zip(want) {
        assert!(near(v(&mut b, &format!("{c}19")), w.0) && near(v(&mut b, &format!("{c}20")), w.1), "{c}");
    }
    // Quantdesk shows 25273.10 for the same prices.
    assert!((num(&mut b, "RATIO", "GH5") - 25273.100190328038).abs() < 0.05);
    assert!(near(v(&mut b, "B19"), 25273.8) && near(v(&mut b, "B20"), 25272.45));
    b.set_sample(false);
    let a = at(&b, "SYNTHETIC", "B18");
    assert_eq!(b.get(a), V::Err(E::Na));
}

#[test]
fn formulas_follow_when_copied() {
    assert_eq!(moved("=A1+$A1+A$1+$A$1&\"A1\"+Sheet1!B2", 1, 2), "=B3+$A3+B$1+$A$1&\"A1\"+Sheet1!C4");
    assert_eq!(moved("=SUM(A1:B2,C:C,3:4)", 1, 1), "=SUM(B2:C3,D:D,4:5)");
    assert_eq!(moved("=A1", 0, -1), "=#REF!");
    let mut b = book();
    let s = b.add_tab();
    let a = |c, r| Addr { s, c, r };
    for (i, t) in ["1", "3", "=A1*2"].iter().enumerate() {
        put(&mut b, a(if i == 2 { 2 } else { 1 }, if i == 1 { 2 } else { 1 }), t);
    }
    b.fill(Rng::new(s, (1, 1), (1, 2)), Rng::new(s, (1, 1), (1, 5)));
    b.fill(Rng::new(s, (2, 1), (2, 1)), Rng::new(s, (2, 1), (2, 5)));
    assert_eq!(
        (b.get(a(1, 5)), b.get(a(2, 5)), b.text(a(2, 5)).into_owned()),
        (V::Num(9.), V::Num(18.), "=A5*2".into())
    );
    b.back(false);
    assert_eq!((b.get(a(1, 5)), b.get(a(2, 5))), (V::Num(9.), V::Blank));
    b.back(true);
    assert_eq!(b.get(a(2, 5)), V::Num(18.));
    // Dates go on day by day.
    put(&mut b, a(4, 1), "29-12-26");
    b.fill(Rng::new(s, (4, 1), (4, 1)), Rng::new(s, (4, 1), (4, 5)));
    assert_eq!((b.show(a(4, 5), 11), b.bar(a(4, 5))), ("02-01-27".into(), "02-01-2027".into()));
}

#[test]
fn long_chains_and_circles() {
    let mut b = book();
    let s = b.add_tab();
    b.tabs[s as usize].edits.insert((1, 1), "1".into());
    for r in 2..=15000 {
        b.tabs[s as usize].edits.insert((1, r), format!("=A{}+1", r - 1));
    }
    b.changed();
    assert_eq!(b.get(Addr { s, c: 1, r: 15000 }), V::Num(15000.));
    put(&mut b, Addr { s, c: 2, r: 1 }, "=C1+1");
    put(&mut b, Addr { s, c: 3, r: 1 }, "=B1+1");
    b.looped = false;
    assert!(matches!(b.get(Addr { s, c: 2, r: 1 }), V::Num(_)) && b.looped);
}

#[test]
fn every_listed_function_works_and_nothing_crashes() {
    println!("{} functions", FUNCS.len());
    let mut b = book();
    let s = b.add_tab();
    let a = Addr { s, c: 5, r: 5 };
    // These two need names as their arguments, so plain numbers are rightly refused as names.
    for f in FUNCS.iter().filter(|f| f.0 != "LET" && f.0 != "LAMBDA") {
        assert_ne!(b.run(&format!("={}()", f.0), a), V::Err(E::Name), "{}", f.0);
        assert_ne!(b.run(&format!("={}(1,1,1,1,1)", f.0), a), V::Err(E::Name), "{}", f.0);
    }
    assert_eq!(b.run("=NOSUCH(1)", a), V::Err(E::Name));
    // Odd values in odd places: an answer or an error, never a crash.
    let odd = [
        "1",
        "0",
        "-1",
        "1E+300",
        "-1E+300",
        "0.5",
        "\"\"",
        "\"abc\"",
        "\"*?~\"",
        "\"\u{20b9}\u{e9}\"",
        "TRUE",
        "A1:B3",
        "{1,2;3,\"x\"}",
        "NA()",
        "A:A",
        "1:1",
        "",
        "E5",
        "32767",
        "\"dd-mm-yy hh:mm\"",
        "2958465",
        "XFD1048576",
    ];
    let mut seed = 7u64;
    let mut next = |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    for (r, t) in ["5", "'NIFTY", "=1/0"].iter().enumerate() {
        put(&mut b, Addr { s, c: 1, r: r as u32 + 1 }, t);
    }
    for f in FUNCS.iter() {
        for _ in 0..150 {
            let n = next(6);
            let args: Vec<&str> = (0..n).map(|_| odd[next(odd.len())]).collect();
            b.run(&format!("={}({})", f.0, args.join(",")), a);
        }
    }
    for f in [
        "=",
        "=(",
        "=1+",
        "=A1:",
        "={1,2",
        "=\"a",
        "='x",
        "=Sheet9!A1",
        "=1 2",
        "=)",
        "=,",
        "=#",
        "=$",
        "=SUM(",
        "=A1048577",
        "=\u{e9}",
        "=!A1",
    ] {
        b.run(f, a);
        crate::state::refs(&b, f, s);
        moved(f, 1, 1);
    }
    for code in ["", "0", ";;;", "[", "\"", "\\", "0.00E", "#,", "dd[", "am/pm", "\u{20b9}0.00", "_", "*"] {
        for v in [0., -1.5, 1e300, 46385.5, f64::MIN_POSITIVE] {
            fmt::show(code, &V::Num(v));
        }
    }
}

fn state() -> State {
    State::new(book(), today(), 0, None)
}
fn press(st: &mut State, keys: &'static str) {
    for k in keys.split(' ') {
        let e = KeyDownEvent { keystroke: Keystroke::parse(k).unwrap(), is_held: false, prefer_character_input: false };
        st.key(&e, || None);
    }
}
fn write(st: &mut State, t: &str) {
    for c in t.chars() {
        let mut k = Keystroke::parse("a").unwrap();
        (k.key, k.key_char) = (c.to_string(), Some(c.to_string()));
        st.key(&KeyDownEvent { keystroke: k, is_held: false, prefer_character_input: false }, || None);
    }
}

#[test]
fn typing_formulas_with_keys() {
    let mut st = state();
    let s = st.book.add_tab();
    st.go(s);
    let a = |c, r| Addr { s, c, r };
    write(&mut st, "10");
    press(&mut st, "enter");
    write(&mut st, "20");
    press(&mut st, "down");
    // Small letters and a missing bracket are put right.
    write(&mut st, "=sum(a1:a2");
    assert_eq!(inside(st.typing.as_ref().unwrap()).map(|i| FUNCS[i].0), Some("SUM"));
    press(&mut st, "enter");
    assert_eq!((st.book.text(a(1, 3)).into_owned(), st.book.get(a(1, 3))), ("=SUM(A1:A2)".into(), V::Num(30.)));
    assert_eq!((st.sel.c, st.sel.r), (1, 4));
    // The list of functions: Tab takes the chosen one.
    write(&mut st, "=vl");
    assert_eq!(suggest(st.typing.as_ref().unwrap()).first().map(|i| FUNCS[*i].0), Some("VLOOKUP"));
    press(&mut st, "tab");
    assert_eq!(st.typing.as_ref().unwrap().text, "=VLOOKUP(");
    press(&mut st, "escape");
    assert!(st.typing.is_none() && st.book.text(a(1, 4)).is_empty());
    // A formula that cannot be read is not lost.
    write(&mut st, "=1+");
    press(&mut st, "enter");
    assert!(st.typing.is_some() && st.note.is_some());
    press(&mut st, "escape");
    // $ signs with F4.
    write(&mut st, "=a1");
    press(&mut st, "f4");
    assert_eq!(st.typing.as_ref().unwrap().text, "=$A$1");
    press(&mut st, "f4 f4 enter");
    assert_eq!(st.book.text(a(1, 4)), "=$A1");
    press(&mut st, "ctrl-z");
    assert!(st.book.text(a(1, 4)).is_empty());
    press(&mut st, "ctrl-y up up up delete");
    assert_eq!((st.book.get(a(1, 1)), st.book.get(a(1, 3))), (V::Blank, V::Num(20.)));
    // Copy and paste brings the formula, moved along.
    press(&mut st, "down down");
    let e =
        KeyDownEvent { keystroke: Keystroke::parse("ctrl-c").unwrap(), is_held: false, prefer_character_input: false };
    let text = st.key(&e, || None).unwrap();
    assert_eq!(text, "20");
    press(&mut st, "right");
    let e =
        KeyDownEvent { keystroke: Keystroke::parse("ctrl-v").unwrap(), is_held: false, prefer_character_input: false };
    st.key(&e, || Some(text.clone()));
    assert_eq!(st.book.text(a(2, 3)), "=SUM(B1:B2)");
    // Text from elsewhere, with tabs and lines.
    st.key(&e, || Some("1\t2\r\n3\t=B3+C3\r\n".into()));
    assert_eq!((st.book.get(a(3, 4)), st.end), (V::Num(3.), (3, 4)));
}

#[test]
fn ratio_formulas_can_be_changed_and_come_back() {
    let mut st = state();
    let a = Addr { s: st.book.ratio, c: SEEN + 1, r: 7 };
    press(&mut st, "right");
    assert_eq!(st.sel, a);
    write(&mut st, "=1+1");
    press(&mut st, "enter up");
    assert_eq!(st.book.get(a), V::Num(2.));
    press(&mut st, "delete");
    assert_eq!(st.book.text(a), "=($DQ7*DX$6-$DP7*DW$6)");
    // Typing on a box opens its own list.
    press(&mut st, "up up up right right");
    assert_eq!((st.sel.c, st.sel.r), (SEEN + 3, 4));
    write(&mut st, "78000");
    press(&mut st, "enter");
    assert_eq!((st.book.blocks[0].start, st.book.blocks[0].pairs().len()), (78000, 10));
    press(&mut st, "ctrl-z");
    assert_eq!(st.book.blocks[0].start, 80000);
    // From the last column of a container into the next one.
    press(&mut st, "right right right right");
    assert_eq!((st.sel.c, st.sel.r), (SEEN + WIDE, 4));
}

#[test]
fn further_ratios_work_like_the_first() {
    for i in 0..3 {
        let (mut st, mut own) = (state(), state());
        for q in [[4, 1], [6, 1], [5, 2], [10, 1]] {
            st.add_ratio(i, q).unwrap();
        }
        // At most six, and none twice.
        assert!(st.add_ratio(i, [7, 1]).is_err());
        let all = st.book.blocks[i].qty.clone();
        assert_eq!(all.len(), 6);
        let last = 6 + st.book.blocks[i].pairs().len() as u32;
        let s = st.book.ratio;
        let c0 = SEEN + i as u32 * WIDE;
        // Prices of every strike: bid and ask of both legs, going up and down.
        for r in 7..=last {
            for k in 0..4 {
                let n = 40. + f64::from((r * 37 + k * 11) % 23) + f64::from(k) * 0.35;
                for b in [&mut st.book, &mut own.book] {
                    put(b, Addr { s, c: c0 - 7 + k, r }, &n.to_string());
                }
            }
        }
        let mut numbers = 0;
        for (g, q) in all.iter().enumerate() {
            // The same ratio in the first place, whose formulas are those of the Excel file.
            let mut b = own.book.blocks[i].clone();
            b.qty[0] = *q;
            own.book.apply(Step::Block(i, b));
            for r in 5..=last {
                for k in 0..3 {
                    let (a, b) = (c0 + 1 + k, c0 + 1 + 3 * g as u32 + k);
                    let (a, b) = (own.book.get(Addr { s, c: a, r }), st.book.get(Addr { s, c: b, r }));
                    assert_eq!(a, b, "container {i}, ratio {g}, row {r}, column {k}");
                    numbers += usize::from(matches!(a, V::Num(_)));
                }
            }
        }
        assert!(numbers > 250, "container {i}: {numbers}");
        // Nothing of one container reaches into the next.
        for j in (0..3).filter(|j| *j != i) {
            let c = SEEN + j as u32 * WIDE;
            for (c, r) in (c..c + 7).flat_map(|c| (4..12).map(move |r| (c, r))) {
                let a = Addr { s, c, r };
                assert_eq!(st.book.get(a), own.book.get(a));
            }
        }
    }
}

#[test]
fn ratios_come_and_go() {
    let dir = std::env::temp_dir().join(format!("ratio-test-more-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("Ratio-saved.txt");
    let mut st = State::new(book(), today(), 0, Some(f.clone()));
    let two = st.book.blocks[1].qty.clone();
    for q in [[4, 1], [5, 2], [6, 1]] {
        st.add_ratio(1, q).unwrap();
    }
    assert!(st.add_ratio(1, [4, 1]).is_err(), "none stands there twice");
    (st.more, st.boards) = (true, [false, true, true]);
    st.save();
    let mut st = State::new(book(), today(), 0, Some(f));
    assert_eq!(st.book.blocks[1].qty[2..], [[4, 1], [5, 2], [6, 1]]);
    assert!(st.more && st.boards == [false, true, true]);
    // One is taken away: the others move up. The two of the container always stay.
    let a = Addr { s: st.book.ratio, c: SEEN + WIDE + 13, r: 7 };
    assert!(!st.book.text(a).is_empty());
    let has = st.book.blocks[1].qty.clone();
    (0..3).for_each(|g| st.drop_ratio(1, g));
    assert_eq!(st.book.blocks[1].qty, [two[0], two[1], [5, 2], [6, 1]]);
    assert!(st.book.text(a).is_empty(), "nothing is left where the last one stood");
    press(&mut st, "ctrl-z");
    assert_eq!(st.book.blocks[1].qty, has);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A power cut while Windows writes may leave a file of zeros: the copy of the last good start stands in.
#[test]
fn damaged_settings_are_healed() {
    let dir = std::env::temp_dir().join(format!("ratio-test-heal-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("Ratio-saved.txt");
    let mut st = State::new(book(), today(), 0, Some(f.clone()));
    st.add_ratio(0, [4, 1]).unwrap();
    st.save();
    std::fs::copy(&f, dir.join("Ratio-saved-copy.txt")).unwrap();
    std::fs::write(&f, [0u8; 500]).unwrap();
    let mut st = State::new(book(), today(), 0, Some(f.clone()));
    assert!(st.healed && st.book.blocks[0].qty.len() == 3);
    st.save();
    assert!(std::fs::read_to_string(&f).unwrap().starts_with("Ratio "));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_second_window_has_its_own_place() {
    let mut st = state();
    (st.scroll, st.view, st.full) = (30., 500., 2000.);
    let sel = st.sel;
    st.new_side();
    st.turn_over();
    assert!(st.aside && st.scroll == 0.);
    (st.view, st.full) = (100., 1000.);
    st.motion.on = false;
    press(&mut st, "down down");
    assert_eq!(st.scroll, 50.);
    press(&mut st, "end x delete");
    st.add_ratio(0, [4, 1]).unwrap();
    st.turn_over();
    // Its keys neither move nor change anything in the first window. What it added is there for both.
    assert!(!st.aside && st.scroll == 30. && st.sel == sel && st.typing.is_none());
    assert_eq!(st.book.blocks[0].qty.len(), 3);
    st.turn_over();
    assert_eq!(st.scroll, 900.);
    st.turn_over();
}

/// The boxes of the second window change the same settings as those of the first, and leave its selection alone.
#[test]
fn the_second_window_has_the_same_boxes() {
    use crate::{sheet::Field, state::Act};
    let mut st = state();
    st.add_ratio(0, [4, 1]).unwrap();
    st.new_side();
    let sel = st.sel;
    st.turn_over();
    let step = st.book.blocks[0].step;
    st.hits =
        vec![([0., 0., 10., 10.], Act::Edit(0, Field::Diff)), ([20., 0., 10., 10.], Act::Edit(0, Field::Qty(2, 0)))];
    let click = |st: &mut State, x: f32| st.click(gpui::point(gpui::px(x), gpui::px(5.)), 1, false);
    click(&mut st, 5.);
    assert!(st.edit.is_some() && st.editing() == Some(0));
    write(&mut st, "700");
    press(&mut st, "enter");
    assert_eq!((st.book.blocks[0].diff, st.book.blocks[0].step, st.sel), (700, step, sel));
    // Tab goes on to the ratio, and from its last box round to the first.
    click(&mut st, 5.);
    press(&mut st, "tab");
    assert_eq!(st.edit.as_ref().unwrap().field, Field::Qty(2, 0));
    write(&mut st, "8");
    press(&mut st, "tab tab");
    assert_eq!((st.book.blocks[0].qty[2], st.edit.as_ref().unwrap().field), ([8, 1], Field::Script));
    // A click elsewhere keeps what is complete; the first window never saw the box.
    click(&mut st, 25.);
    write(&mut st, "9");
    st.turn_over();
    assert!(st.edit.is_none() && st.editing() == Some(0));
    st.turn_over();
    click(&mut st, 500.);
    assert_eq!((st.book.blocks[0].qty[2], st.edit.is_none()), ([9, 1], true));
    st.turn_over();
}

/// Hours of prices: what is kept in memory must not grow, and the numbers stay right.
#[test]
fn many_hours_of_prices() {
    let mut st = state();
    st.add_ratio(1, [4, 1]).unwrap();
    st.feed_news(vec![crate::feed::News::Set(true), crate::feed::News::Line(0, Ok(()))]);
    let topics: Vec<String> = st.want.iter().filter(|t| t.contains(":nifty:")).cloned().collect();
    assert!(topics.len() > 30);
    let s = st.book.ratio;
    let mut sizes = vec![];
    for n in 0..9_000usize {
        let price = |k: usize| crate::feed::Quote {
            bid: Some(100. + ((n * 7 + k * 13) % 400) as f64 * 0.05),
            ask: Some(121. + ((n * 5 + k * 11) % 400) as f64 * 0.05),
            last: Some(110.),
            at: 1_800_000_000_000,
            ..Default::default()
        };
        let list = (0..3).map(|k| (n * 3 + k) % topics.len());
        st.feed_news(list.map(|k| crate::feed::News::Price(topics[k].clone(), price(k))).collect());
        for (c, r) in (1..10).flat_map(|c| (5..20).map(move |r| (c, r))) {
            st.book.get(Addr { s, c: SEEN + WIDE + c, r });
        }
        if n % 3_000 == 2_999 {
            sizes.push(st.book.memory());
        }
    }
    assert!(sizes[2] < sizes[0] * 2 + 1000, "{sizes:?}");
    let shown: Vec<V> = (7..20).map(|r| st.book.get(Addr { s, c: SEEN + WIDE + 7, r })).collect();
    st.book.changed();
    let anew: Vec<V> = (7..20).map(|r| st.book.get(Addr { s, c: SEEN + WIDE + 7, r })).collect();
    assert_eq!(shown, anew);
    assert!(shown.iter().any(|v| matches!(v, V::Num(_))));
}

#[test]
fn changes_are_kept() {
    let dir = std::env::temp_dir().join(format!("ratio-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("Ratio-saved.txt");
    let mut st = State::new(book(), today(), 0, Some(f.clone()));
    st.save();
    assert!(!f.exists(), "nothing was changed yet");
    let s = st.book.add_tab();
    put(&mut st.book, Addr { s, c: 2, r: 2 }, "=\"a\\b\"&1");
    let mut own = st.book.blocks[1].clone();
    own.set(Field::Start, Val::Num(26000), today());
    st.book.apply(Step::Block(1, own));
    st.hue = 1;
    st.save();
    let mut st = State::new(book(), today(), 0, Some(f.clone()));
    let a = Addr { s: st.book.tab("Sheet6").unwrap(), c: 2, r: 2 };
    assert_eq!((st.book.get(a), st.book.blocks[1].start, st.hue), (V::Str("a\\b1".into()), 26000, 1));
    // A damaged file is passed over, not a reason to stop.
    std::fs::write(&f, "block\t9\tx\nblock\t0\tBSX\tno\ncell\tSheet1\nwidth\tHelp\t1\tx\n\u{0}\u{0}").unwrap();
    assert_eq!(State::new(book(), today(), 0, Some(f)).book.blocks[0], Sheet::picture());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn sheets_link_and_follow_renames_inserts_and_deletes() {
    let mut b = book();
    let one = b.add_tab();
    let two = b.add_tab();
    put(&mut b, Addr { s: one, c: 1, r: 1 }, "10");
    put(&mut b, Addr { s: one, c: 1, r: 2 }, "20");
    let name1 = b.tabs[one as usize].name.clone();
    put(&mut b, Addr { s: two, c: 1, r: 1 }, &format!("={name1}!A1+{name1}!A2"));
    assert_eq!(b.get(Addr { s: two, c: 1, r: 1 }), V::Num(30.));
    // Renaming the sheet a formula points at: the formula follows and still reads the same.
    b.reshape(crate::shape::Op::Rename { from: name1.clone(), to: "Prices".into() }).unwrap();
    assert_eq!(b.text(Addr { s: two, c: 1, r: 1 }).into_owned(), "=Prices!A1+Prices!A2");
    assert_eq!(b.get(Addr { s: two, c: 1, r: 1 }), V::Num(30.));
    // Inserting a row above both cells: the formula's rows move down with them.
    b.reshape(crate::shape::Op::Rows { name: "Prices".into(), at: 1, n: 1 }).unwrap();
    assert_eq!(b.text(Addr { s: two, c: 1, r: 1 }).into_owned(), "=Prices!A2+Prices!A3");
    assert_eq!(b.get(Addr { s: two, c: 1, r: 1 }), V::Num(30.));
    let one = b.tab("Prices").unwrap();
    assert_eq!(b.text(Addr { s: one, c: 1, r: 2 }).into_owned(), "10");
    // Deleting a row one of the two depended on turns only that part into #REF!.
    b.reshape(crate::shape::Op::Rows { name: "Prices".into(), at: 2, n: -1 }).unwrap();
    assert_eq!(b.text(Addr { s: two, c: 1, r: 1 }).into_owned(), "=#REF!+Prices!A2");
    assert_eq!(b.get(Addr { s: two, c: 1, r: 1 }), V::Err(E::Ref));
    // Undo gives back exactly what was there.
    b.back(false);
    b.back(false);
    let one = b.tab("Prices").unwrap();
    assert_eq!(b.text(Addr { s: one, c: 1, r: 1 }).into_owned(), "10");
    assert_eq!(b.text(Addr { s: two, c: 1, r: 1 }).into_owned(), "=Prices!A1+Prices!A2");
    // Deleting the linked sheet turns the reference to it into #REF!, but other sheets are untouched.
    let name2 = b.tabs[two as usize].name.clone();
    put(&mut b, Addr { s: two, c: 2, r: 1 }, "=SUM(Prices!A1:A10)");
    b.reshape(crate::shape::Op::Rows { name: "Prices".into(), at: 10, n: -1 }).unwrap();
    assert_eq!(b.text(Addr { s: two, c: 2, r: 1 }), "=SUM(Prices!A1:A9)");
    b.reshape(crate::shape::Op::Rows { name: "Prices".into(), at: 1, n: -1 }).unwrap();
    assert_eq!(b.text(Addr { s: two, c: 2, r: 1 }), "=SUM(Prices!A1:A8)");
    b.reshape(crate::shape::Op::Rows { name: "Prices".into(), at: 1, n: -20 }).unwrap();
    assert_eq!(b.text(Addr { s: two, c: 2, r: 1 }), "=SUM(#REF!)");
    (0..3).for_each(|_| {
        b.back(false);
    });
    b.reshape(crate::shape::Op::Delete { name: "Prices".into() }).unwrap();
    // The sheets after a deleted one move up.
    let two = b.tab(&name2).unwrap();
    assert_eq!(b.get(Addr { s: two, c: 1, r: 1 }), V::Err(E::Ref));
    assert!(b.reshape(crate::shape::Op::Rename { from: "RATIO".into(), to: "x".into() }).is_err());
}

#[test]
fn renamed_and_reshaped_sheets_survive_saving() {
    let dir = std::env::temp_dir().join(format!("ratio-shape-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("Ratio-saved.txt");
    let mut st = State::new(book(), today(), 0, Some(f.clone()));
    let one = st.book.add_tab();
    let name1 = st.book.tabs[one as usize].name.clone();
    put(&mut st.book, Addr { s: one, c: 1, r: 1 }, "7");
    st.book.reshape(crate::shape::Op::Rename { from: name1, to: "Kept".into() }).unwrap();
    st.book.reshape(crate::shape::Op::Cols { name: "Kept".into(), at: 1, n: 1 }).unwrap();
    st.save();
    let mut st = State::new(book(), today(), 0, Some(f));
    let s = st.book.tab("Kept").unwrap();
    assert_eq!(st.book.get(Addr { s, c: 2, r: 1 }), V::Num(7.));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Inserts, deletes and renames against what the real Excel made of the same formulas.
#[test]
fn formulas_follow_like_the_real_excel() {
    use crate::shape::Op;
    let lines: Vec<Vec<&str>> =
        include_str!("../assets/shape_check.tsv").lines().map(|l| l.split('\t').collect()).collect();
    let mut bad = vec![];
    let re = |t: &str| regex::Regex::new(t).unwrap();
    let gone = re(r"(One!)?#REF!\$?[A-Z]*\$?[0-9]*(:\$?[A-Z]*\$?[0-9]*)?");
    let two = re(r"!([A-Z]+)(\d+):([A-Z]+)(\d+)");
    // Excel keeps the sheet or the cell beside #REF!, and puts corners in order when typed.
    let plain = |t: &str| {
        let t = gone.replace_all(t, "#REF!").into_owned();
        two.replace_all(&t, |c: &regex::Captures| {
            let (a, b) = ((&c[1], &c[2]), (&c[3], &c[4]));
            let (a, b) = if a.0 > b.0 { (b, a) } else { (a, b) };
            format!("!{}{}:{}{}", a.0, a.1, b.0, b.1)
        })
        .into_owned()
    };
    for part in lines.chunk_by(|a, b| a[0] == b[0]) {
        let mut b = book();
        for n in ["One", "Two", "Three"] {
            b.reshape(Op::Add { name: n.into(), before: None }).unwrap();
        }
        for (i, p) in part.iter().enumerate() {
            let s = b.tab(if p[1] == "O" { "One" } else { "Three" }).unwrap();
            put(&mut b, Addr { s, c: 30, r: 100 + i as u32 }, p[2]);
        }
        let w: Vec<&str> = part[0][0].split(' ').collect();
        let n = |i: usize| w.get(i).map_or(0, |w| w.parse::<i32>().unwrap());
        let name = "One".to_string();
        b.reshape(match w[0] {
            "rows" => Op::Rows { name, at: n(1) as u32, n: n(2) },
            "cols" => Op::Cols { name, at: n(1) as u32, n: n(2) },
            "rename" => Op::Rename { from: name, to: "My One".into() },
            _ => Op::Delete { name },
        })
        .unwrap();
        for (i, p) in part.iter().enumerate() {
            let own = p[1] == "O";
            let s = b
                .tab(if !own {
                    "Three"
                } else if w[0] == "rename" {
                    "My One"
                } else {
                    "One"
                })
                .unwrap();
            let by = |k: &str| if own && w[0] == k { n(2) } else { 0 };
            let a = Addr {
                s,
                c: 30u32.saturating_add_signed(by("cols")),
                r: (100 + i as u32).saturating_add_signed(by("rows")),
            };
            let (got, want) = (plain(&b.text(a)), plain(p[3]));
            if got != want {
                bad.push(format!("{} {}: Excel {want}, here {got}", p[0], p[2]));
            }
        }
    }
    assert!(lines.len() > 200 && bad.is_empty(), "{} of {} differ:\n{}", bad.len(), lines.len(), bad.join("\n"));
}

#[test]
fn cells_move_sort_and_carry_formats() {
    use crate::{change::decimals, shape::Look};
    let mut b = book();
    let (one, two) = (b.add_tab(), b.add_tab());
    let (n1, n2) = (b.tabs[one as usize].name.clone(), b.tabs[two as usize].name.clone());
    let a = |s, c, r| Addr { s, c, r };
    for (r, t) in ["3", "1", "", "2"].iter().enumerate().filter(|t| !t.1.is_empty()) {
        put(&mut b, a(one, 1, r as u32 + 1), t);
        put(&mut b, a(one, 2, r as u32 + 1), &format!("=A{}*10", r + 1));
    }
    put(&mut b, a(two, 1, 1), &format!("=SUM({n1}!A1:A2)+{n1}!B1"));
    // Cut A1:B2 and put it on the other sheet at D4: what spoke of the cells follows.
    b.relocate(Rng::new(one, (1, 1), (2, 2)), a(two, 4, 4)).unwrap();
    assert_eq!(b.text(a(two, 1, 1)), format!("=SUM({n2}!D4:D5)+{n2}!E4"));
    assert_eq!(b.text(a(two, 5, 4)), "=D4*10");
    assert_eq!(b.get(a(two, 1, 1)), V::Num(34.));
    assert_eq!(b.get(a(one, 1, 1)), V::Blank);
    b.back(false);
    assert_eq!((b.get(a(one, 1, 1)), b.get(a(two, 1, 1))), (V::Num(3.), V::Num(34.)));
    // Sorting: empty lines last, formulas and formats go with their row.
    b.format(
        Rng::new(one, (1, 1), (1, 1)),
        &Look { bold: Some(true), code: Some("0.00".into()), ..Default::default() },
    );
    b.sort_rows(Rng::new(one, (1, 1), (2, 4)), 1, false, true).unwrap();
    let col: Vec<V> = (1..=4).map(|r| b.get(a(one, 2, r))).collect();
    assert_eq!(col, [V::Num(10.), V::Num(20.), V::Num(30.), V::Blank]);
    assert!(b.style(a(one, 1, 3)).unwrap().bold && !b.style(a(one, 1, 1)).unwrap().bold);
    assert_eq!(b.show(a(one, 1, 3), 11), "3.00");
    b.back(false);
    assert_eq!((b.get(a(one, 1, 1)), b.style(a(one, 1, 1)).unwrap().bold), (V::Num(3.), true));
    // Names, find and replace, and who uses a cell.
    b.define("Lot_size", "A1", one).unwrap();
    put(&mut b, a(two, 7, 7), "=lot_size*2");
    assert_eq!(b.get(a(two, 7, 7)), V::Num(6.));
    assert!(b.define("AB12", "A1", one).is_err() && b.define("x y", "1", one).is_err());
    assert_eq!(b.replace("a1:a2", "A1:A4", None, two), 1);
    assert_eq!(b.get(a(two, 1, 1)), V::Num(36.));
    assert_eq!(b.find("lot", a(two, 1, 1), false, |_| true), Some(a(two, 7, 7)));
    assert_eq!(b.users(a(one, 1, 1)), [a(one, 2, 1), a(two, 1, 1)]);
    // A whole column and a cell in it each give their part of the format.
    b.format(Rng::new(two, (3, 1), (3, crate::calc::ROWS)), &Look { fill: Some(Some(0xffff00)), ..Default::default() });
    b.format(Rng::new(two, (3, 9), (3, 9)), &Look { bold: Some(true), ..Default::default() });
    let s = b.style(a(two, 3, 9)).unwrap();
    assert_eq!((s.fill, s.bold), (Some(0xffff00), true));
    for (code, by, want) in
        [("General", 1, "0.0"), ("0.00", -1, "0.0"), ("0.0", -1, "0"), ("#,##0", 1, "#,##0.0"), ("0%", 1, "0.0%")]
    {
        assert_eq!(decimals(code, "12", by), want);
    }
    assert_eq!(b.numbers_near(a(one, 2, 5)), Some(Rng::new(one, (2, 4), (2, 4))));
}

#[test]
fn formulas_fill_several_cells() {
    let mut b = book();
    let s = b.add_tab();
    let a = |c, r| Addr { s, c, r };
    for (r, t) in ["30", "10", "20"].iter().enumerate() {
        put(&mut b, a(1, r as u32 + 1), t);
    }
    put(&mut b, a(3, 1), "=SORT(A1:A3)");
    put(&mut b, a(5, 1), "=SUM(C1#)&\"/\"&C3");
    assert_eq!((b.get(a(3, 2)), b.get(a(5, 1))), (V::Num(20.), V::Str("60/30".into())));
    assert_eq!((b.owner(a(3, 3)), b.owner(a(3, 1))), (Some(a(3, 1)), None));
    put(&mut b, a(1, 2), "40");
    assert_eq!(b.get(a(3, 3)), V::Num(40.));
    // Something in the way, and out of it again.
    put(&mut b, a(3, 2), "x");
    assert_eq!((b.get(a(3, 1)), b.get(a(3, 3))), (V::Err(E::Spill), V::Blank));
    b.back(false);
    assert_eq!(b.get(a(3, 3)), V::Num(40.));
    // One that depends on another that fills cells.
    put(&mut b, a(7, 1), "=C1#*2");
    assert_eq!((b.get(a(7, 3)), b.extent(s)), (V::Num(80.), (7, 3)));
}

#[test]
fn commands_of_the_toolbar_and_menus() {
    use crate::tools::{Cmd, Kind, Which};
    let mut st = state();
    st.run(Cmd::NewTab, || None);
    let s = st.tab;
    assert_eq!((st.book.tabs[s as usize].name.as_str(), st.sel.s, s), ("Sheet6", s, st.book.ratio + 1));
    let a = |c, r| Addr { s, c, r };
    let copy = |st: &mut State, key: &'static str| {
        let e =
            KeyDownEvent { keystroke: Keystroke::parse(key).unwrap(), is_held: false, prefer_character_input: false };
        st.key(&e, || None).unwrap()
    };
    for t in ["10", "20", "30"] {
        write(&mut st, t);
        press(&mut st, "enter");
    }
    // AutoSum with its key, then bold and a format with theirs.
    press(&mut st, "alt-=");
    assert_eq!(st.typing.as_ref().unwrap().text, "=SUM(A1:A3)");
    // Windows gives Ctrl+Shift+1 as Ctrl and "!".
    press(&mut st, "enter up ctrl-b ctrl-!");
    assert_eq!((st.book.get(a(1, 4)), st.book.show(a(1, 4), 11)), (V::Num(60.), "60.00".into()));
    assert!(st.book.style(a(1, 4)).unwrap().bold);
    // Copied and pasted as a link, as values, with its format.
    let t = copy(&mut st, "ctrl-c");
    st.select(a(3, 1));
    st.run(Cmd::Paste(Kind::Links), || Some(t.clone()));
    assert_eq!((st.book.text(a(3, 1)).into_owned(), st.book.get(a(3, 1))), ("=$A$4".into(), V::Num(60.)));
    st.select(a(3, 2));
    st.run(Cmd::Paste(Kind::Values), || Some(t.clone()));
    assert_eq!(
        (st.book.text(a(3, 2)).into_owned(), st.book.style(a(3, 2)).is_some_and(|s| s.bold)),
        ("60".into(), false)
    );
    st.run(Cmd::Paste(Kind::Looks), || Some(t.clone()));
    assert!(st.book.style(a(3, 2)).unwrap().bold);
    // On another sheet the link names this one; cut and paste moves the cell and its link follows.
    st.run(Cmd::NewTab, || None);
    let two = st.tab;
    st.run(Cmd::Paste(Kind::Links), || Some(t.clone()));
    assert_eq!(st.book.text(Addr { s: two, c: 1, r: 1 }), "=Sheet6!$A$4");
    write(&mut st, "=Sheet6!A4");
    press(&mut st, "enter");
    st.go(s);
    st.select(a(1, 4));
    let t = copy(&mut st, "ctrl-x");
    assert_eq!(st.book.get(a(1, 4)), V::Num(60.));
    st.select(a(5, 9));
    st.run(Cmd::Paste(Kind::All), || Some(t.clone()));
    assert_eq!((st.book.get(a(1, 4)), st.book.get(a(5, 9))), (V::Blank, V::Num(60.)));
    assert_eq!(st.book.text(Addr { s: two, c: 1, r: 1 }), "=Sheet6!E9");
    // Rows go in above the chosen ones; the view stays; undo brings all back.
    st.select(a(1, 1));
    st.run(Cmd::Rows(true), || None);
    assert_eq!(
        (st.tab, st.book.get(a(1, 2)), st.book.text(a(5, 10)).into_owned()),
        (s, V::Num(10.), "=SUM(A2:A4)".into())
    );
    press(&mut st, "ctrl-z ctrl-z");
    assert_eq!((st.tab, st.book.get(a(1, 4))), (s, V::Num(60.)));
    // Names: the name box makes one, then goes to it.
    (st.sel, st.end) = (a(1, 1), (1, 3));
    st.go_to("Prices", true);
    st.select(a(6, 1));
    write(&mut st, "=sum(prices)");
    press(&mut st, "enter");
    assert_eq!(st.book.get(a(6, 1)), V::Num(60.));
    st.go_to("prices", true);
    assert_eq!((st.sel, st.end), (a(1, 1), (1, 3)));
    // Find, sheets by menu, and a sheet that must stay.
    st.run(Cmd::Find, || None);
    write(&mut st, "prices");
    press(&mut st, "enter");
    assert_eq!(st.sel, a(6, 1));
    press(&mut st, "escape");
    st.run(Cmd::CopyTab(s), || None);
    assert_eq!(st.book.tabs[st.tab as usize].name, "Sheet6 (2)");
    st.run(Cmd::DropTab(st.tab), || None);
    assert_eq!(st.book.tab("Sheet6 (2)"), None);
    st.run(Cmd::DropTab(st.book.ratio), || None);
    assert!(st.note.is_some());
    // Links go to places here, or give an address to open.
    st.go(s);
    st.select(a(7, 1));
    write(&mut st, "=HYPERLINK(\"#RATIO!DV7\",\"go\")");
    press(&mut st, "enter up");
    assert_eq!(st.book.get(a(7, 1)), V::Str("go".into()));
    st.run(Cmd::Follow, || None);
    assert_eq!((st.tab, st.sel.r), (st.book.ratio, 7));
    // Every menu can be made, and its lines carried out without trouble.
    for tab in [st.book.ratio, st.book.synth, st.book.market, s] {
        use Which::*;
        for which in [Fill, Ink, Edge, Code, Sum, Insert, Data, Cell, Col, Row, Tab(tab), Names, Forgets] {
            st.go(tab);
            st.open_menu(which, (9., 9.));
            let n = st.menu.take().map_or(0, |m| m.items.len());
            for i in 0..n {
                st.go(tab.min(st.book.tabs.len() as u16 - 1));
                st.open_menu(which, (9., 9.));
                st.choose(i);
                st.menu = None;
                if let Some(c) = st.due.take() {
                    st.run(c, || Some("1\t2".into()));
                }
                (st.typing, st.ask, st.menu, st.edit) = (None, None, None, None);
                if st.book.can_go(false) {
                    press(&mut st, "ctrl-z");
                }
            }
        }
    }
}

/// After each change only some cells are worked out again; everything must be as if all of them were.
#[test]
fn a_change_reaches_every_cell_that_hangs_on_it() {
    // Without circles and formulas that fill several cells, then with them.
    let run = [(0x4d59_5df4_d0f3_3173, false), (88_172_645_463_325_252, false), (0x9e37_79b9_7f4a_7c15, true)]
        .map(|(seed, wild)| std::thread::spawn(move || random_changes(seed, wild)));
    let full = run.map(|t| t.join().unwrap());
    assert!(full[0] < 60 && full[1] < 60, "{full:?} of 140 worked out everything");
}
fn random_changes(mut x: u64, wild: bool) -> usize {
    // The second book works out everything each time.
    let (mut b, mut all) = (book(), book());
    let (s, two) = (b.add_tab(), b.add_tab());
    all.add_tab();
    all.add_tab();
    let mut dice = move |n: u32| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 33) as u32 % n
    };
    let ratio = b.ratio;
    let mut full = 0;
    for step in 0..140 {
        let cell = |d: &mut dyn FnMut(u32) -> u32| crate::calc::name(1 + d(5), 1 + d(8));
        let a = Addr { s: if dice(3) == 0 { two } else { s }, c: 1 + dice(5), r: 1 + dice(8) };
        let above = |d: &mut dyn FnMut(u32) -> u32| crate::calc::name(1 + d(5), 1 + d(a.r - 1));
        let (p, q) = match a.r {
            _ if wild => (cell(&mut dice), cell(&mut dice)),
            1 => ("$H$1".into(), "$H$2".into()),
            _ => (above(&mut dice), above(&mut dice)),
        };
        let far = match (a.s == s, wild) {
            (true, true) => "Sheet7",
            (_, true) => "Sheet6",
            _ => "RATIO",
        };
        let n = dice(1000);
        let t = match dice(18) {
            0..=4 => n.to_string(),
            5 => format!("={p}+{q}"),
            6 => format!("=SUM({p}:{q})"),
            7 => format!("={far}!{p}*2"),
            8 if wild => format!("=IFERROR(VLOOKUP({},A1:C8,2,FALSE),{q})", n % 9),
            8 => format!("=IFERROR(VLOOKUP({},{far}!A1:C8,2,FALSE),{q})", n % 9),
            9 => format!("=IF({p}>{n},{q},SUM({far}!A1:{p}))"),
            10 => format!("=IFERROR(MATCH({p},{far}!B1:B8,0),-1)"),
            11 => format!("=RATIO!{}+MarketWatch!R{}", crate::calc::name(SEEN + n % 7, 7 + n % 20), 4738 + n % 30),
            12 if wild => format!("=COUNTIF({p}:{q},\">{n}\")&FORMULATEXT({p})"),
            13 if wild => format!("=INDIRECT(\"{p}\")+OFFSET({q},0,5)"),
            14 if wild => "=SUM(A:A)".into(),
            14 => "=SUM(Sheet1!A:A)".into(),
            15 if wild && step % 7 == 0 => "=SEQUENCE(2)".into(),
            _ => String::new(),
        };
        let (kind, i, diff, other) = (dice(12), dice(3) as usize, [25, 50, 100, 200][dice(4) as usize], dice(2) == 0);
        for b in [&mut b, &mut all] {
            match kind {
                0 | 1 => {
                    b.back(kind == 1);
                }
                2 => {
                    let mut c = b.blocks[i].clone();
                    c.diff = diff;
                    c.put ^= other;
                    b.apply(Step::Block(i, c));
                }
                // A price in the market, as the broker will send them.
                3 => put(b, Addr { s: b.market, c: 18 + 2 * (n % 2), r: 4738 + n % 60 }, &n.to_string()),
                4 => put(
                    b,
                    Addr { s: ratio, c: SEEN + 1 + n % 6, r: 7 + n % 20 },
                    if wild { &t } else { "=Sheet7!A1+Sheet7!B2" },
                ),
                _ => put(b, a, &t),
            }
        }
        let mut list: Vec<Addr> = [s, two]
            .iter()
            .flat_map(|s| (1..=5).flat_map(move |c| (1..=9).map(move |r| Addr { s: *s, c, r })))
            .collect();
        list.extend(
            (0..3u32)
                .flat_map(|i| (0..60).flat_map(move |c| (4..30).map(move |r| (109 + 64 * i + c, r))))
                .map(|(c, r)| Addr { s: ratio, c, r }),
        );
        list.extend((1..=36).flat_map(|r| (1..=9).map(move |c| Addr { s: b.synth, c, r })));
        full += usize::from(b.has_spill());
        b.calc(&list);
        all.changed();
        all.calc(&list);
        for a in &list {
            assert_eq!(b.get(*a), all.get(*a), "step {step}: {a:?} {}", b.text(*a));
        }
    }
    full
}

/// Movements arrive where they should, soon, and then rest.
#[test]
fn movements_come_to_rest() {
    use crate::motion::{Id, Motion};
    let mut m = Motion::default();
    m.on = true;
    let rest = |m: &Motion, f: &mut dyn FnMut()| {
        let from = std::time::Instant::now();
        loop {
            m.begin();
            f();
            if !m.busy() {
                return from.elapsed().as_millis();
            }
            std::thread::sleep(std::time::Duration::from_millis(4));
        }
    };
    let a = Addr { s: 1, c: 1, r: 1 };
    let mut seen = vec![];
    // New things are at their place at once; then they move, without going too far.
    rest(&m, &mut || assert_eq!((m.ease(Id::Mark(0), 5., 0.03, 900.), m.glow(a, "1")), (5., 0.)));
    let took = rest(&m, &mut || {
        seen.push(m.ease(Id::Mark(0), 300., 0.03, 900.));
        assert!((0. ..=1.).contains(&m.glow(a, "2")));
    });
    assert!(seen.len() > 5 && seen.is_sorted() && seen.last() == Some(&300.) && took < 1500, "{seen:?} {took}");
    let took = rest(&m, &mut || assert!((0. ..=1.).contains(&m.open(Id::Ask, 0.02, 0.1))));
    assert!(took >= 100, "{took}");
    // Switched off, everything is in place at once.
    m.on = false;
    m.begin();
    assert_eq!((m.ease(Id::Mark(0), 9., 0.03, 900.), m.open(Id::Tip, 1., 1.), m.glow(a, "3")), (9., 1., 0.));
    // The wheel: turns add up, stop at the ends, and give way when something else scrolls.
    let mut st = state();
    st.go(5);
    (st.sheet_view, st.sheet_full) = ((800., 500.), (2000., 2000.));
    let at = gpui::point(gpui::px(300.), gpui::px(300.));
    st.wheel(at, 0., -100., true);
    assert_eq!((st.over, st.glide.is_none()), (100., true));
    st.motion.on = true;
    st.wheel(at, 0., -100., true);
    st.wheel(at, 0., -100., true);
    let run = |st: &mut State| {
        for _ in 0..400 {
            st.motion.begin();
            st.move_on();
            if st.glide.is_none() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
    };
    run(&mut st);
    assert_eq!((st.over, st.glide.is_none()), (300., true));
    st.wheel(at, 0., 9999., true);
    run(&mut st);
    assert_eq!(st.over, 0.);
    st.wheel(at, 0., -400., true);
    st.motion.begin();
    st.move_on();
    st.over = 77.;
    run(&mut st);
    assert_eq!((st.over, st.glide.is_none()), (77., true));
}

/// Times of the things that happen all the time; run with --ignored --nocapture.
#[test]
#[ignore = "only measures"]
fn how_long_things_take() {
    use std::time::Instant;
    fn go(name: &str, times: usize, mut f: impl FnMut(usize)) {
        let mut v: Vec<f64> = (0..times)
            .map(|i| {
                let t = Instant::now();
                f(i);
                t.elapsed().as_secs_f64() * 1000.
            })
            .collect();
        v.sort_by(f64::total_cmp);
        println!("{name:34} middle {:8.3} ms  worst {:8.3} ms", v[v.len() / 2], v[v.len() - 1]);
    }
    go("make the book", 5, |_| drop(book()));
    let mut st = state();
    // What the RATIO view asks for with every drawing.
    let r = st.book.ratio;
    let seen: Vec<Addr> = (4..36)
        .flat_map(|y| (0..3).flat_map(move |i| (0..60).map(move |c| Addr { s: r, c: 109 + 64 * i + c, r: y })))
        .collect();
    st.book.calc(&seen);
    go("RATIO again after one change", 15, |i| {
        put(&mut st.book, Addr { s: 5, c: 300, r: 3 + i as u32 }, "5");
        st.book.calc(&seen);
    });
    go("a new diff in a container", 15, |i| {
        let mut s = st.book.blocks[1].clone();
        s.set(crate::sheet::Field::Diff, crate::sheet::Val::Num(if i % 2 == 0 { 100 } else { 50 }), today());
        st.book.apply(Step::Block(1, s));
        st.book.calc(&seen);
    });
    let n = st.book.tabs.len() as u16;
    for s in 0..n {
        let (w, h) = st.book.extent(s);
        let list: Vec<Addr> = (1..=h.min(40)).flat_map(|r| (1..=w.min(200)).map(move |c| Addr { s, c, r })).collect();
        go(&format!("first look at {}", st.book.tabs[s as usize].name), 5, |_| {
            st.book.changed();
            st.book.calc(&list);
        });
    }
    let name = st.book.tabs[5].name.clone();
    go("insert a row", 5, |_| {
        st.book.reshape(crate::shape::Op::Rows { name: name.clone(), at: 5, n: 1 }).unwrap();
    });
    go("undo it", 5, |_| {
        st.book.back(false);
    });
    go("text to save", 9, |_| drop(st.book.saved()));
    go("find", 5, |i| {
        if i == 0 {
            st.book.changed();
        }
        assert!(st.book.find("zzz", Addr { s: st.book.market, c: 1, r: 1 }, false, |_| true).is_none());
    });
}

/// A sheet with headings in row 2 and six rows under them.
fn list() -> (State, u16) {
    let mut st = state();
    st.motion.on = true;
    let s = st.book.add_tab();
    st.go(s);
    let rows = ["'Name,'Price,'Kind", "'a,10,'CE", "'b,200,'PE", "'c,30,'CE", "'d,400,'PE", "'e,50,'CE", "'f,,'PE"];
    for (y, l) in rows.iter().enumerate() {
        for (x, t) in l.split(',').enumerate().filter(|t| !t.1.is_empty()) {
            put(&mut st.book, Addr { s, c: x as u32 + 1, r: y as u32 + 2 }, t);
        }
    }
    st.select(Addr { s, c: 2, r: 4 });
    (st, s)
}

#[test]
fn filters_hide_rows_and_leave_them_alone() {
    use crate::{
        sieve::{Do, Rule, above, nth},
        tools::{Cmd, Kind},
    };
    let gone = [2, 3, 7];
    let shown: Vec<u32> = (0..6).map(|n| nth(&gone, n)).collect();
    assert_eq!(shown, [1, 4, 5, 6, 8, 9]);
    assert!(shown.iter().enumerate().all(|(n, r)| above(&gone, *r) == n as u32));
    assert_eq!(Rule::read(" >= 1,000"), Some(Rule::Test(">=", 1000.)));
    assert!(Rule::read("abc").is_none() && Rule::read(">x").is_none());

    let (mut st, s) = list();
    let a = |c, r| Addr { s, c, r };
    let texts = |st: &State, c: u32| (3..=8).map(|r| st.book.text(a(c, r)).into_owned()).collect::<Vec<_>>();
    // The headings are found, and each gets its button.
    press(&mut st, "ctrl-shift-l");
    let x = st.book.tabs[s as usize].sieve.clone().unwrap();
    assert_eq!((x.c0, x.r0, x.c1, x.r1, x.gone.len()), (1, 2, 3, 8, 0));
    // The list: numbers in order, empty cells last.
    assert!(st.open_sift(2) && !st.open_sift(9));
    let l: Vec<&str> = st.sift.as_ref().unwrap().lines.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(l, ["10", "30", "50", "200", "400", ""]);
    // One value less, then a condition that is typed.
    st.sift_line(1);
    st.sift_do(Do::Ok);
    assert_eq!((st.book.gone(s), st.say.as_deref()), (&[3u32][..], Some("5 of 6 rows shown")));
    assert!(st.flow.is_some() && st.sift.is_none());
    assert!(st.open_sift(2));
    press(&mut st, "backspace");
    write(&mut st, "<100");
    press(&mut st, "enter");
    assert_eq!(st.book.gone(s), [4, 6, 8]);
    // Another column offers only what is left, and both hold.
    st.open_sift(3);
    assert_eq!(st.sift.as_ref().unwrap().lines.len(), 1);
    press(&mut st, "escape");
    assert!(st.sift.is_none());

    // Arrows step over hidden rows.
    st.select(a(2, 3));
    press(&mut st, "down");
    assert_eq!(st.sel.r, 5);
    press(&mut st, "down up");
    assert_eq!(st.sel.r, 5);
    // Totals of what can be seen.
    put(&mut st.book, a(6, 1), "=SUBTOTAL(9,B3:B8)");
    put(&mut st.book, a(7, 1), "=SUM(B3:B8)");
    assert_eq!((st.book.get(a(6, 1)), st.book.get(a(7, 1))), (V::Num(90.), V::Num(690.)));
    // Delete, fill, format, copy and paste pass hidden rows over.
    (st.sel, st.end) = (a(3, 3), (3, 8));
    assert_eq!(st.status(), "Count: 3");
    st.clear();
    assert_eq!(texts(&st, 3), ["", "'PE", "", "'PE", "", "'PE"]);
    st.run(Cmd::Undo, || None);
    assert_eq!(st.sel.s, s);
    st.book.fill(Rng::new(s, (1, 3), (1, 3)), Rng::new(s, (1, 3), (1, 7)));
    assert_eq!(texts(&st, 1), ["'a", "'b", "'a", "'d", "'a", "'f"]);
    st.book.back(false);
    (st.sel, st.end) = (a(2, 3), (2, 8));
    st.run(Cmd::Bold, || None);
    let bold = |st: &State, r| st.book.style(a(2, r)).is_some_and(|s| s.bold);
    assert!(bold(&st, 3) && !bold(&st, 4) && bold(&st, 5) && !bold(&st, 6));
    st.book.back(false);
    (st.sel, st.end) = (a(1, 3), (1, 7));
    st.copy(false);
    let t = st.copied.take().unwrap();
    assert_eq!(t, "a\r\nc\r\ne");
    st.select(a(5, 3));
    st.paste(Kind::All, Some(t.clone())).unwrap();
    assert_eq!((texts(&st, 5), st.end), (["'a", "", "'c", "", "'e", ""].map(String::from).to_vec(), (5, 7)));
    st.book.back(false);
    // Formulas that were copied from rows with gaps still point where they should.
    for r in 3..=8 {
        put(&mut st.book, a(4, r), &format!("=B{r}*2"));
    }
    (st.sel, st.end) = (a(4, 3), (4, 7));
    st.copy(false);
    let t = st.copied.take().unwrap();
    st.select(a(5, 12));
    st.paste(Kind::All, Some(t)).unwrap();
    assert_eq!([12, 13, 14].map(|r| st.book.text(a(5, r)).into_owned()), ["=C12*2", "=C13*2", "=C14*2"]);
    st.book.back(false);
    // Deleting rows takes only those that can be seen, in one step.
    (st.sel, st.end) = (a(1, 3), (16384, 7));
    st.run(Cmd::Rows(false), || None);
    assert_eq!([3, 4, 5].map(|r| st.book.text(a(1, r)).into_owned()), ["'b", "'d", "'f"]);
    assert_eq!(st.book.gone(s), [3, 4, 5]);
    st.run(Cmd::Undo, || None);
    assert_eq!(
        (texts(&st, 1), st.book.gone(s)),
        (["'a", "'b", "'c", "'d", "'e", "'f"].map(String::from).to_vec(), &[4u32, 6, 8][..])
    );
    // Rows put in above move the filter along.
    (st.sel, st.end) = (a(1, 1), (16384, 1));
    st.run(Cmd::Rows(true), || None);
    let x = st.book.tabs[s as usize].sieve.clone().unwrap();
    assert_eq!((x.r0, x.r1, &x.gone[..]), (3, 9, &[5u32, 7, 9][..]));
    st.run(Cmd::Undo, || None);

    // Sorting carries hidden rows along, and one undo puts all back.
    st.open_sift(2);
    st.sift_do(Do::Down);
    let seen: Vec<String> =
        st.book.rows_of(&Rng::new(s, (1, 3), (1, 8))).iter().map(|r| st.book.text(a(1, *r)).into_owned()).collect();
    assert_eq!((seen.join(""), st.book.gone(s).len()), ("'e'c'a".into(), 3));
    st.run(Cmd::Undo, || None);
    assert_eq!((texts(&st, 2).join(","), st.book.gone(s)), ("10,200,30,400,50,".into(), &[4u32, 6, 8][..]));

    // Kept in the file.
    let saved = st.book.saved();
    let mut b = book();
    b.restore(&saved);
    assert_eq!(b.tabs[s as usize].sieve, st.book.tabs[s as usize].sieve);
    assert_eq!(b.saved(), saved);
    // Clear, undo, only this value, and off.
    st.run(Cmd::Unsift, || None);
    assert!(st.book.gone(s).is_empty());
    st.run(Cmd::Undo, || None);
    assert_eq!(st.book.gone(s), [4, 6, 8]);
    st.run(Cmd::Unsift, || None);
    st.select(a(3, 4));
    st.run(Cmd::Only, || None);
    assert_eq!(st.book.gone(s), [3, 5, 7]);
    press(&mut st, "ctrl-shift-l");
    assert!(st.book.tabs[s as usize].sieve.is_none() && st.book.shows(a(1, 3)));
    // Not on the containers.
    st.go(st.book.ratio);
    st.run(Cmd::Sieve, || None);
    assert!(st.note.is_some());
}

/// Every row starts from where it was: after a filter, a sort, and lines put in or taken out.
#[test]
fn rows_glide_from_where_they_were() {
    use crate::{flow::Kind, tools::Cmd};
    let (mut st, s) = list();
    let a = |c, r| Addr { s, c, r };
    st.select(a(3, 3));
    st.run(Cmd::Only, || None);
    // Rows 5 and 7 stay with 3: they come up by one and by two rows. Row 4 fades where it stood.
    let f = st.flow.take().unwrap();
    let y = |st: &State, r: u32| crate::sieve::above(st.book.gone(s), r) as f32 * 24.;
    assert_eq!([3, 5, 7].map(|r| f.down(1, r, y(&st, r), false)), [Some(0.), Some(24.), Some(48.)]);
    assert_eq!((f.ghost(4, false), f.ghost(5, false).is_some()), (Some(72.), true));
    st.run(Cmd::Undo, || None);
    let f = st.flow.take().unwrap();
    assert_eq!([3, 4, 5].map(|r| f.down(1, r, y(&st, r), false)), [Some(0.), None, Some(-24.)]);
    st.run(Cmd::Undo, || None);

    st.run(Cmd::Undo, || None);
    st.run(Cmd::Redo, || None);
    st.select(a(1, 4));
    st.run(Cmd::Rows(true), || None);
    let f = st.flow.take().unwrap();
    assert_eq!([3, 4, 5].map(|r| f.down(1, r, y(&st, r), false)), [Some(0.), None, Some(-24.)]);
    st.run(Cmd::Undo, || None);
    let f = st.flow.take().unwrap();
    assert!(matches!(f.kind, Kind::Rows(_)));
    assert_eq!([3, 4].map(|r| f.down(1, r, y(&st, r), false)), [Some(0.), Some(24.)]);
    st.run(Cmd::Cols(true), || None);
    let f = st.flow.take().unwrap();
    assert_eq!([1, 2].map(|c| f.right(c, (c - 1) as f32 * 72., false)), [None, Some(-72.)]);
    st.run(Cmd::Undo, || None);
    st.select(a(2, 3));
    st.run(Cmd::Sort(true), || None);
    // 400 of row 6 stands in row 3 now; column 9 does not move.
    let f = st.flow.take().unwrap();
    assert_eq!((f.down(2, 3, y(&st, 3), false), f.down(9, 3, y(&st, 3), false)), (Some(72.), Some(0.)));
    // Without animations nothing is kept.
    st.motion.on = false;
    st.run(Cmd::Undo, || None);
    assert!(st.flow.is_none());
}

/// The containers scroll as one sheet: a turn of the wheel anywhere moves the rows of all three.
#[test]
fn containers_scroll_together() {
    let mut st = state();
    (st.view, st.full) = (500., 2000.);
    for x in [100., 900., 1500.] {
        let old = st.scroll;
        st.wheel(gpui::point(gpui::px(x), gpui::px(300.)), 0., -75., false);
        assert_eq!(st.scroll, old + 75.);
    }
    st.wheel(gpui::point(gpui::px(100.), gpui::px(300.)), 0., -9000., false);
    assert_eq!(st.scroll, 1500.);
}

/// Every set of colours can be read easily, changes smoothly, and is kept.
#[test]
fn colours_can_be_read_and_are_kept() {
    use crate::{
        theme::{HUES, Theme, hue},
        tools::{Cmd, Which},
    };
    let lum = |c: gpui::Hsla| {
        let c = gpui::Rgba::from(c);
        let f = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
        0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b)
    };
    let contrast = |a, b| {
        let (a, b) = (lum(a), lum(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    };
    for (n, h) in HUES.iter().enumerate() {
        let t = Theme::get(n);
        let mut list = vec![(t.text, t.pane, 7.), (t.mid, t.well, 4.5), (t.dim, t.pane, 4.5), (t.focus, t.pane, 4.5)];
        list.extend([t.head, t.input, t.best, t.date, t.pair].map(|c| (c[0], c[1], 4.5)));
        list.extend(t.ratio.iter().flat_map(|r| [(r[0], r[1], 4.5), (r[2], r[3], 7.)]));
        list.extend(t.lights.map(|l| (l[0], l[1], 4.5)));
        list.extend([(t.good, t.pane, 4.5), (t.bad, t.pane, 4.5)]);
        // Soft marks, as they look on their ground; names of the best values are a little paler than the values.
        let on = |c: gpui::Hsla, ground: gpui::Hsla| gpui::Hsla::from(gpui::Rgba::from(ground).blend(c.into()));
        list.extend([0, 1].map(|g| {
            let l = crate::view::lit(&t, 2);
            (on(l[0], t.ratio[g][2]), l[1], 4.5)
        }));
        let l = crate::view::lit(&t, 2);
        list.push((on(l[0], t.well), l[1], 4.5));
        list.push((on(t.low[0], t.best[0]), t.low[1], 4.5));
        list.push((on(t.focus.opacity(0.14), t.pane), t.focus, 4.5));
        list.push((on(t.best[1].opacity(0.85), t.best[0]), t.best[0], 4.5));
        for (i, (a, b, want)) in list.into_iter().enumerate() {
            assert!(contrast(a, b) >= want, "{} {i}: {}", h.name, contrast(a, b));
        }
        assert_eq!((hue(h.name), t.text.l < t.pane.l), (n, h.light));
    }
    let file = std::env::temp_dir().join(format!("ratio-colours-{}.txt", std::process::id()));
    std::fs::write(&file, "excel\ttrue\n").unwrap();
    let open = || State::new(book(), today(), 0, Some(file.clone()));
    let mut st = open();
    assert_eq!(HUES[st.hue].name, "Excel");
    // Chosen in the list, which stays open to try another.
    st.open_menu(Which::Hues, (0., 0.));
    let n = st.menu.as_ref().unwrap().items.iter().position(|i| i.text == "Warm night").unwrap();
    st.choose(n);
    assert!(st.menu.as_ref().unwrap().items[n].tick);
    assert_eq!(st.due, Some(Cmd::Hue(hue("warm night"))));
    st.run(Cmd::Hue(hue("Warm night")), || None);
    assert!(!st.light() && st.theme().pane == Theme::get(st.hue).pane);
    st.save();
    assert_eq!(HUES[open().hue].name, "Warm night");
    std::fs::remove_file(&file).unwrap();
}
