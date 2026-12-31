//! Checks of the data feed against a pretended hub on this PC, and one against the user's real hub program with made-up
//! prices.
use crate::{
    book::{Book, LEFT, SEEN, TALL, WIDE},
    calc::{Addr, E, V},
    feed::{self, Ask, Contract, News, Place, Quote, Status, heard, spot, wrong},
    sheet::{Sheet, days},
    state::State,
};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    net::{TcpListener, TcpStream},
    path::PathBuf,
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant},
};
use tungstenite::{
    Message,
    handshake::server::{ErrorResponse, Request, Response},
};

fn today() -> i64 {
    days(2026, 12, 27)
}
fn state() -> State {
    let mut nifty = Sheet::starter("NIFTY", true, today());
    nifty.expiry = days(2026, 12, 29);
    let blocks = [Sheet::picture(), nifty, Sheet::starter("BANKNIFTY", false, today())];
    State::new(Book::new(blocks, true), today(), 0, None)
}

#[test]
fn addresses_and_names() {
    let p = |s: &str| Place::read(s).map(|p| (p.safe, p.host, p.port));
    let far = Some((true, "my-feed.duckdns.org".to_string(), 443));
    for s in ["my-feed.duckdns.org", " https://My-Feed.duckdns.org/ ", "wss://my-feed.duckdns.org/ws?x=1"] {
        assert_eq!(p(s), far, "{s}");
    }
    assert_eq!(p("http://127.0.0.1:8080"), Some((false, "127.0.0.1".into(), 8080)));
    assert_eq!(p("localhost:8080"), Some((false, "localhost".into(), 8080)));
    assert_eq!(p("http://203.0.113.5:8080/"), Some((false, "203.0.113.5".into(), 8080)));
    for bad in ["", "myfeed", "http//a.b", "ftp://x.y", "a b.c", "x.y:0", "x.y:z", "-x.y", "a@b.c", "x.y;z"] {
        assert_eq!(p(bad), None, "{bad}");
    }
    // A key never goes open over the internet.
    assert!(wrong("http://203.0.113.5:8080", "k").is_some() && wrong("http://203.0.113.5:8080", "").is_none());
    assert!(wrong("my-feed.duckdns.org", "abc").is_none() && wrong("my-feed.duckdns.org", "a b").is_some());

    let c = Contract { script: "BSX".into(), day: days(2026, 12, 31), strike: 80000, put: true };
    assert_eq!(c.topic(), "quote:bse:sensex:2026-12-31:80000:PE");
    let c = Contract { script: "NIFTY".into(), day: days(2027, 1, 5), strike: 25000, put: false };
    assert_eq!(c.topic(), "quote:nse:nifty:2027-01-05:25000:CE");
    assert_eq!((spot("BKX"), spot("BANKNIFTY")), ("quote:bse:bankex".into(), "quote:nse:banknifty".into()));
}

#[test]
fn messages_of_the_hub() {
    let one = |t: &str| heard(t).pop();
    let t = r#"{"t":"q","topic":"quote:nse:nifty","seq":4,"ltp":25280.4,"v":null,"bid":0.0,"ask":1.5,"replay":true,"ts":7,"src":"x"}"#;
    // Nobody buys: no price, never 0.
    let want = Quote { bid: None, ask: Some(1.5), last: Some(25280.4), at: 7, old: true, ..Default::default() };
    assert!(matches!(one(t), Some(News::Price(n, q)) if n == "quote:nse:nifty" && q == want));
    let e = |w: &str| one(&json!({"t": "err", "topic": "quote:a", "error": w}).to_string());
    assert!(matches!(e("no such strike"), Some(News::Bad(t)) if t == "quote:a"));
    assert!(matches!(e("instrument lists are not available"), Some(News::Later(_))));
    assert!(matches!(e("topic limit reached"), Some(News::Say(_))));
    let u = r#"{"t":"universe","req":"u","results":[{"id":"bse:sensex","expiries":["2026-12-31","2027-01-07"]},{"id":"mcx:crudeoil","expiries":["2027-01-15"]}]}"#;
    let u = heard(u);
    assert!(matches!(&u[..], [News::Days(s, d)] if s == "BSX" && d[..] == [days(2026, 12, 31), days(2027, 1, 7)]));
    assert!(heard("not json").is_empty() && heard("{}").is_empty());
}

/// Prices of the pretended hub: every contract has its own, so a mix-up shows.
fn price(topic: &str) -> (f64, f64) {
    let p: Vec<&str> = topic.split(':').collect();
    match p[..] {
        [_, _, _, _, k, kind] => {
            let k: f64 = k.parse().unwrap();
            let (low, high) = if k > 50000. { (70000., 90000.) } else { (23000., 27000.) };
            let mid = if kind == "PE" { (k - low) / 10. + 5. } else { (high - k) / 10. + 5. };
            let mid = if topic.contains(":2027-") { mid + 3. } else { mid };
            (mid, mid + 0.5)
        }
        _ => (0., 0.),
    }
}
#[derive(Default)]
struct Seen {
    /// What each connection asks for now.
    subs: HashMap<usize, HashSet<String>>,
    most: usize,
    keys: Vec<String>,
}
struct Hub {
    port: u16,
    seen: Arc<Mutex<Seen>>,
    /// While true: every line is cut and none is taken.
    down: Arc<Mutex<bool>>,
}
impl Hub {
    fn start() -> Self {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let hub = Self { port: l.local_addr().unwrap().port(), seen: Arc::default(), down: Arc::default() };
        let (seen, down) = (hub.seen.clone(), hub.down.clone());
        std::thread::spawn(move || {
            for (n, c) in l.incoming().flatten().enumerate() {
                let (seen, down) = (seen.clone(), down.clone());
                if !*down.lock().unwrap() {
                    std::thread::spawn(move || {
                        Self::serve(n, c, &seen, &down);
                        seen.lock().unwrap().subs.remove(&n);
                    });
                }
            }
        });
        hub
    }
    fn serve(n: usize, c: TcpStream, seen: &Mutex<Seen>, down: &Mutex<bool>) -> Option<()> {
        #[allow(clippy::result_large_err)]
        let look = |r: &Request, a: Response| {
            let key = r.headers().get("x-api-key").map_or("", |k| k.to_str().unwrap()).to_string();
            assert_eq!(r.uri().to_string(), "/ws");
            seen.lock().unwrap().keys.push(key.clone());
            if key == "wrong" {
                return Err(ErrorResponse::new(None)).map_err(|mut e: ErrorResponse| {
                    *e.status_mut() = tungstenite::http::StatusCode::UNAUTHORIZED;
                    e
                });
            }
            Ok(a)
        };
        let mut ws = tungstenite::accept_hdr(c, look).ok()?;
        ws.get_ref().set_read_timeout(Some(Duration::from_millis(20))).unwrap();
        while !*down.lock().unwrap() {
            let m = match ws.read() {
                Ok(m) => m,
                Err(tungstenite::Error::Io(_)) => continue,
                Err(_) => return None,
            };
            let Message::Text(t) = m else { continue };
            let v: Value = serde_json::from_str(&t).unwrap();
            let list = v["topics"].as_array().cloned().unwrap_or_default();
            for t in list.iter().map(|t| t.as_str().unwrap().to_string()) {
                if v["op"] == "unsub" {
                    seen.lock().unwrap().subs.entry(n).or_default().remove(&t);
                    continue;
                }
                let index = !t.contains("-12-") && !t.contains("-01-");
                let there = [":nifty:2026-12-29", ":nifty:2027-01-05", ":sensex:2026-12-31", ":sensex:2027-01-07"];
                if !index && !there.iter().any(|x| t.contains(x)) {
                    ws.send(Message::text(json!({"t":"err","topic":t,"error":"no such expiry"}).to_string())).ok()?;
                    continue;
                }
                {
                    let mut s = seen.lock().unwrap();
                    let mine = s.subs.entry(n).or_default();
                    mine.insert(t.clone());
                    let len = mine.len();
                    s.most = s.most.max(len);
                }
                ws.send(Message::text(json!({"t":"subscribed","topic":t}).to_string())).ok()?;
                let (bid, ask) = price(&t);
                let ltp = if index { 25280.4 } else { bid };
                let q = json!({"t":"q","topic":t,"seq":1,"ltp":ltp,"bid":bid,"ask":ask,"ts":1_800_000_000_000i64,
                    "atp":bid + 0.25,"v":1200,"oi":34000});
                ws.send(Message::text(q.to_string())).ok()?;
            }
        }
        Some(())
    }
    fn subs(&self) -> HashSet<String> {
        self.seen.lock().unwrap().subs.values().flatten().cloned().collect()
    }
}

struct Run {
    st: State,
    news: async_channel::Receiver<News>,
    ask: mpsc::Sender<Ask>,
    dir: PathBuf,
}
impl Run {
    fn new(name: &str, address: &str, key: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("ratio-feed-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        feed::set_address(&dir, address).unwrap();
        std::fs::write(dir.join(".env"), format!("DATAFEED_KEY={key}\n")).unwrap();
        let (tell, news) = async_channel::unbounded();
        Self { st: state(), news, ask: feed::start(dir.clone(), tell), dir }
    }
    /// As the window does it, until `done` or the time is up.
    fn until(&mut self, seconds: f32, done: &dyn Fn(&mut State) -> bool) -> bool {
        let end = Instant::now() + Duration::from_secs_f32(seconds);
        while Instant::now() < end {
            let mut all = vec![];
            while let Ok(n) = self.news.try_recv() {
                all.push(n);
            }
            if !all.is_empty() {
                self.st.feed_news(all);
            }
            self.st.feed_wants();
            if let Some(a) = self.st.feed.take() {
                self.ask.send(a).unwrap();
            }
            if done(&mut self.st) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        false
    }
}
impl Drop for Run {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
/// A cell of the second container (NIFTY), by its place in the first.
fn cell(st: &mut State, c: &str, r: u32) -> V {
    let a = Addr { s: st.book.ratio, c: crate::calc::column(c).unwrap() + WIDE, r };
    st.book.get(a)
}
fn synth(st: &mut State, c: u32, r: u32) -> V {
    let a = Addr { s: st.book.synth, c, r: TALL + r };
    st.book.get(a)
}
fn near(v: &V, w: f64) -> bool {
    matches!(v, V::Num(n) if (n - w).abs() < 1e-6)
}

/// Sheet3: every option has its price, and an expiry chosen from the list goes to all rows that belong together.
#[test]
fn sheet3_fills_and_follows_the_expiry() {
    let hub = Hub::start();
    let mut r = Run::new("sheet3", &format!("http://127.0.0.1:{}", hub.port), "");
    let s = r.st.book.tab("Sheet3").unwrap();
    let a = move |c: &str, r: u32| Addr { s, c: crate::calc::column(c).unwrap(), r };
    let day = |st: &State, r: u32| st.book.day(a("E", r)).unwrap();
    let topic = |script: &str, d: &str, k: u32, kind: &str| price(&format!("quote:{script}:{d}:{k}:{kind}"));
    // The two weeks of the file are the next two of today.
    let (near, next) = ([days(2026, 12, 29), days(2026, 12, 31)], [days(2027, 1, 5), days(2027, 1, 7)]);
    for (row, d) in [(4, next[0]), (20, next[1]), (65, next[0]), (81, next[1])] {
        assert_eq!(day(&r.st, row), d, "row {row}");
    }
    for (row, d) in [(88, near[0]), (104, near[1]), (137, near[0]), (153, near[1])] {
        assert_eq!(day(&r.st, row), d, "row {row}");
    }
    assert_eq!(r.st.book.show(a("E", 4), 20), "5-Jan-27");
    let rows: Vec<u32> = (1..200).filter(|r2| r.st.book.option(a("E", *r2)).is_some()).collect();
    assert_eq!((rows.len(), r.st.book.chain().len()), (121, 121));
    let all = rows.clone();
    let full = move |st: &mut State| {
        all.iter().all(|r| ["R", "T", "Z"].iter().all(|c| matches!(st.book.get(a(c, *r)), V::Num(_))))
    };
    assert!(r.until(10., &full), "{:?} {:?}", r.st.feed_status(), r.st.book.get(a("R", 4)));
    let st = &mut r.st;
    let (n, b) = (topic("nse:nifty", "2027-01-05", 25500, "CE"), topic("bse:sensex", "2027-01-07", 82000, "CE"));
    assert!(near_to(st, a("R", 4), n.0) && near_to(st, a("T", 4), n.1) && near_to(st, a("Z", 4), n.0));
    assert!(near_to(st, a("P", 4), n.0 + 0.25) && near_to(st, a("Q", 4), 1200.) && near_to(st, a("AE", 4), 34000.));
    let (au, ay) = ((n.0 * 2. + n.1) / 3., (b.0 * 2. + b.1) / 3.);
    assert!(near_to(st, a("AZ", 4), -(au * 65. - ay * 20.) / 20.));
    assert!(near_to(st, a("BA", 4), (au * 65. + ay * 20.) * 2. * 0.001095 / 20.));

    // A filter covers all blocks under the one line of headings.
    st.visit(a("R", 9));
    st.toggle_sieve().unwrap();
    let x = st.book.tabs[s as usize].sieve.clone().unwrap();
    assert_eq!((x.r0, x.r1, x.c0), (2, 153, 1));
    assert!(st.book.heading(a("R", 2)).is_some() && x.c1 >= crate::calc::column("AE").unwrap());
    st.visit(a("D", 25));
    st.only_this().unwrap();
    assert_eq!(st.book.rows_of(&crate::calc::Rng::new(s, (1, 3), (1, 153))).len(), 61);
    st.book.back(false);
    st.book.back(false);
    assert!(st.book.tabs[s as usize].sieve.is_none());

    // The list under E9 names its rows and ticks the present day; a choice changes those rows and no others.
    st.visit(a("E", 9));
    assert!(st.open_days());
    let m = st.menu.take().unwrap();
    assert!(m.items[0].text == "NIFTY CE, rows 4 to 18" && !m.items[0].on, "{}", m.items[0].text);
    assert!(m.items.iter().filter(|i| i.tick).map(|i| i.text.as_str()).eq(["05-01-27"]));
    assert!(m.items.iter().any(|i| i.text == "29-12-26"));
    st.set_day(near[0]);
    assert!((4..=18).all(|r| day(st, r) == near[0]) && day(st, 20) == next[1] && day(st, 51) == next[0]);
    let n = topic("nse:nifty", "2026-12-29", 25500, "CE");
    assert!(r.until(5., &|st| near_to(st, a("R", 4), n.0)));
    // Only expiries have a list.
    r.st.visit(a("F", 9));
    assert!(!r.st.open_days());
    r.st.visit(a("E", 19));
    assert!(!r.st.open_days());
    // One step back, and the day the sheet has by itself is no change of the user's.
    let st = &mut r.st;
    st.book.back(false);
    assert!((4..=18).all(|r| day(st, r) == next[0]) && st.book.tabs[s as usize].edits.is_empty());
    st.visit(a("E", 4));
    st.set_day(next[0]);
    assert!(st.book.tabs[s as usize].edits.is_empty());
    // After an expiry the sheet goes on by itself; a day the user chose stays.
    st.visit(a("E", 20));
    st.set_day(days(2027, 1, 14));
    st.book.roll(days(2026, 12, 30));
    assert_eq!((day(st, 88), day(st, 4), day(st, 104)), (next[0], days(2027, 1, 12), near[1]));
    assert_eq!((day(st, 20), day(st, 67)), (days(2027, 1, 14), next[1]));
}
fn near_to(st: &mut State, a: Addr, w: f64) -> bool {
    near(&st.book.get(a), w)
}

#[test]
fn market_hours() {
    let at = |d: i64, h: i64, m: i64, s: i64| feed::open(days(2026, 12, d) * 86400 + h * 3600 + m * 60 + s - 19800);
    assert!(!at(28, 9, 14, 59) && at(28, 9, 15, 0) && at(28, 15, 29, 59) && !at(28, 15, 30, 0) && !at(28, 0, 5, 0));
    // Friday is open, Saturday and Sunday are not.
    assert!(at(25, 12, 0, 0) && !at(26, 12, 0, 0) && !at(27, 12, 0, 0));
}

#[test]
fn live_prices_all_the_way() {
    let hub = Hub::start();
    let mut r = Run::new("way", &format!("http://127.0.0.1:{}", hub.port), "");
    // The last strike of the container and all five synthetic ones have their prices.
    let ready = |st: &mut State| {
        st.feed_status() == Status::On
            && matches!(cell(st, "DW", 7), V::Num(_))
            && matches!(cell(st, "DW", 36), V::Num(_))
            && { (5..10).all(|c| matches!(synth(st, c, 8), V::Num(_))) }
    };
    assert!(r.until(8., &ready), "{:?} {:?}", r.st.feed_status(), cell(&mut r.st, "DW", 7));
    let st = &mut r.st;
    assert_eq!(st.feed_status(), Status::On);
    // Row 10 is 24150-24200 PE at 2 to 1: bid of one less twice the ask of the other, and the other way round.
    let q = |k: i32| price(&format!("quote:nse:nifty:2026-12-29:{k}:PE"));
    assert!(near(&cell(st, "DW", 10), q(24200).0 - 2. * q(24150).1));
    assert!(near(&cell(st, "DX", 10), q(24200).1 - 2. * q(24150).0));
    // The index 25280.4 gives 25300 as ATM: strike + call ask - put bid.
    let c = price("quote:nse:nifty:2026-12-29:25300:CE");
    assert!(near(&synth(st, 7, 2), 25300.) && near(&synth(st, 7, 7), 25300. + c.1 - q(25300).0));
    // Straddle: call and put of one strike, each halfway between bid and ask; the lowest of the five beside it.
    let mid = |k: i32, kind: &str| {
        let p = price(&format!("quote:nse:nifty:2026-12-29:{k}:{kind}"));
        (p.0 + p.1) / 2.
    };
    let five: Vec<f64> = (0..5).map(|n| 25200 + 50 * n).map(|k| mid(k, "CE") + mid(k, "PE")).collect();
    for (n, want) in five.iter().enumerate() {
        assert!(near(&synth(st, 5 + n as u32, 9), *want), "{n} {want}");
    }
    assert!(near(&synth(st, 2, 9), five.iter().copied().fold(f64::MAX, f64::min)));
    // India VIX comes with the index prices.
    let vix = st.book.vix();
    assert!(hub.subs().contains(feed::VIX) && near(&st.book.get(vix), 25280.4));
    let n = st.feed_note("NIFTY", days(2026, 12, 29)).unwrap();
    assert!(n.0.starts_with("Live 13:30:00") && !n.1, "{n:?}");
    // After 15:30 the last traded price stands in for both, at once; at 9:15 bid and ask are back.
    let monday = days(2026, 12, 28) * 86400 - 19800;
    assert!(st.clock(monday + 55800) && !st.clock(monday + 60000));
    assert!(near(&cell(st, "DW", 10), q(24200).0 - 2. * q(24150).0));
    assert!(near(&cell(st, "DX", 10), q(24200).0 - 2. * q(24150).0));
    assert!(near(&synth(st, 7, 7), 25300. + c.0 - q(25300).0));
    assert_eq!(st.feed_note("NIFTY", days(2026, 12, 29)).unwrap(), ("Market closed, showing LTP".into(), false));
    assert!(st.clock(monday + 33300));
    assert!(near(&cell(st, "DW", 10), q(24200).0 - 2. * q(24150).1));
    assert!(near(&cell(st, "DX", 10), q(24200).1 - 2. * q(24150).0));
    // The sample prices are gone, and what the hub does not know stays a dash.
    let bank = st.book.blocks[2].clone();
    assert!(matches!(st.book.get(Addr { s: st.book.ratio, c: SEEN + 2 * WIDE + 1, r: 7 }), V::Err(E::Na)));
    assert!(st.feed_note("BANKNIFTY", bank.expiry).unwrap().1);
    // No connection holds more than the hub allows, and an expired container asks for nothing.
    assert!(hub.seen.lock().unwrap().most <= 120 && !hub.subs().iter().any(|t| t.contains(":2026-07-")));

    // Another start: new strikes come, those no longer needed are given back.
    let mut s = r.st.book.blocks[1].clone();
    (s.start, s.end) = (26000, 25000);
    r.st.book.apply(crate::book::Step::Block(1, s));
    let gone = |t: &str| t.ends_with(":24000:PE");
    assert!(hub.subs().iter().any(|t| gone(t)));
    assert!(r.until(5., &|st| matches!(cell(st, "DW", 26), V::Num(_)) && !hub.subs().iter().any(|t| gone(t))));
    assert!(near(&cell(&mut r.st, "DW", 7), q(25050).0 - 2. * q(25000).1));

    // The feed goes away: after a few seconds no old price is left. Back again, all are there by themselves.
    *hub.down.lock().unwrap() = true;
    let from = Instant::now();
    assert!(r.until(15., &|st| matches!(cell(st, "DW", 7), V::Err(E::Na)) && matches!(synth(st, 2, 3), V::Err(E::Na))));
    assert!(from.elapsed() > Duration::from_secs(2), "{:?}", from.elapsed());
    assert!(matches!(r.st.feed_status(), Status::Off(_)) && r.st.feed_note("NIFTY", 0).unwrap().1);
    *hub.down.lock().unwrap() = false;
    assert!(r.until(20., &|st| matches!(cell(st, "DW", 26), V::Num(_)) && st.feed_status() == Status::On));

    // Without an address the sample prices are back.
    feed::set_address(&r.dir, "").unwrap();
    assert!(r.until(5., &|st| st.feed_status() == Status::None));
    assert!(matches!(synth(&mut r.st, 2, 3), V::Num(n) if n == 25280.4) && r.st.book.live.is_none());
}

#[test]
fn a_wrong_key_is_told() {
    let hub = Hub::start();
    let mut r = Run::new("key", &format!("127.0.0.1:{}", hub.port), "wrong");
    assert!(r.until(5., &|st| matches!(st.feed_status(), Status::Off(w) if w.contains("key"))));
    // It does not go on knocking, and no sample price stands in for a live one.
    r.until(2., &|_| false);
    let keys = hub.seen.lock().unwrap().keys.clone();
    assert!((1..=2).contains(&keys.len()) && keys.iter().all(|k| k == "wrong"), "{keys:?}");
    assert!(matches!(synth(&mut r.st, 2, 3), V::Err(E::Na)));
}

/// The user's hub program with made-up prices, at 127.0.0.1:8090.
#[test]
#[ignore]
fn real_hub() {
    let mut r = Run::new("real", "http://127.0.0.1:8090", "");
    for (i, (script, a, b, step)) in
        [("BSX", 86000, 78000, 100), ("NIFTY", 27000, 24000, 50), ("BANKNIFTY", 63000, 57000, 100)]
            .into_iter()
            .enumerate()
    {
        let s = &mut r.st.book.blocks[i];
        (s.script, s.start, s.end, s.step, s.diff) = (script.into(), a, b, step, step);
    }
    // The real expiries come from the hub; the containers then take the nearest.
    r.until(3., &|_| false);
    for i in 0..3 {
        let mut s = r.st.book.blocks[i].clone();
        s.expiry = crate::sheet::expiries(&s.script, today())[if i == 0 { 1 } else { 0 }];
        println!("{} {}", s.script, crate::sheet::date(s.expiry));
        r.st.book.apply(crate::book::Step::Block(i, s));
    }
    // As the app does at its start: the user's own sheets are worked out too.
    r.st.book.warm();
    let from = Instant::now();
    r.until(0.1, &|_| false);
    let full =
        |st: &mut State| st.book.live.as_ref().is_some_and(|l| l.quotes.len() + st.unknown.len() >= st.want.len());
    let all = r.until(20., &full);
    let l = r.st.book.live.as_ref().unwrap();
    println!(
        "{} wanted, {} with a price, {} unknown, {} lines, after {:?}",
        r.st.want.len(),
        l.quotes.len(),
        r.st.unknown.len(),
        r.st.lines.len(),
        from.elapsed()
    );
    println!("unknown: {:?}", r.st.unknown.iter().take(6).collect::<Vec<_>>());
    assert!(all && r.st.feed_status() == Status::On);
    // How long a drawing's worth of prices takes to work out, with all that is in view.
    let seen: Vec<Addr> = (1..46)
        .flat_map(|r| (LEFT..LEFT + 3 * WIDE).map(move |c| (c, r)))
        .map(|(c, y)| Addr { s: r.st.book.ratio, c, r: y })
        .collect();
    let mut took = vec![];
    let end = Instant::now() + Duration::from_secs(8);
    while Instant::now() < end {
        std::thread::sleep(Duration::from_millis(30));
        let mut all = vec![];
        while let Ok(n) = r.news.try_recv() {
            all.push(n);
        }
        let n = all.len();
        let t = Instant::now();
        r.st.feed_news(all);
        let half = t.elapsed();
        r.st.book.calc(&seen);
        if took.len() % 30 == 5 {
            println!(
                "spread {half:.1?}, worked out {:.1?}, all anew: {}",
                t.elapsed() - half,
                r.st.book.has_spill() || r.st.book.reads.odd
            );
        }
        if let Some(a) = r.st.feed.take() {
            r.ask.send(a).unwrap();
        }
        if n > 0 {
            took.push((t.elapsed().as_secs_f64() * 1000., n));
        }
    }
    took.sort_by(|a, b| a.0.total_cmp(&b.0));
    println!(
        "{} drawings: middle {:.1?}, longest {:.1?} (ms, prices)",
        took.len(),
        took[took.len() / 2],
        took[took.len() - 1]
    );
    for i in 0..3 {
        let s = &r.st.book.blocks[i];
        println!("{:?}", r.st.feed_note(&s.script, s.expiry));
    }
}

/// The safe connection, against public websites that have no feed: only the handshake and a refused question.
#[test]
#[ignore]
fn real_websites() {
    for (site, words) in [
        ("example.com", "no data feed at this address"),
        ("expired.badssl.com", "certificate"),
        ("no-such-name.invalid", "not found"),
    ] {
        let mut r = Run::new("site", site, "");
        let ok = r.until(12., &|st| matches!(st.feed_status(), Status::Off(w) if w.contains(words)));
        println!("{site}: {:?}", r.st.feed_status());
        assert!(ok, "{site}");
    }
}

/// No container keeps an expiry that is over: at the start, at 15:30 of its last day, and after an undo.
#[test]
fn an_expiry_that_is_over_gives_way_to_the_next() {
    let mut st = state();
    let at = |y, m, d, h: i64, min: i64| days(y, m, d) * 86400 + h * 3600 + min * 60 - 19800;
    // Saved long ago: the container of 16-07-26 opens with the next one.
    st.clock(at(2026, 12, 28, 10, 0));
    let of = |st: &State| [0, 1, 2].map(|i| st.book.blocks[i].expiry);
    assert_eq!(of(&st), [days(2026, 12, 31), days(2026, 12, 29), days(2026, 12, 29)]);
    // On its last day it trades until 15:30.
    st.clock(at(2026, 12, 29, 15, 29));
    assert_eq!(of(&st)[1], days(2026, 12, 29));
    assert!(st.clock(at(2026, 12, 29, 15, 30)));
    assert_eq!(of(&st), [days(2026, 12, 31), days(2027, 1, 5), days(2027, 1, 25)]);
    let s = st.book.blocks[1].clone();
    let list = s.offer(crate::sheet::Field::Expiry, None, st.today, st.live);
    assert!(list[0].label == "05-01-27" && list[0].hint == "7 days");
    assert!(s.offer(crate::sheet::Field::Expiry, Some("29-12-26"), st.today, st.live).is_empty());
    // The strikes stay, and an undo does not bring the old day back.
    assert_eq!((s.start, s.end), (25500, 24000));
    let mut old = s.clone();
    old.expiry = days(2026, 12, 29);
    st.book.apply(crate::book::Step::Block(1, old));
    st.clock(at(2026, 12, 29, 15, 31));
    assert_eq!(of(&st)[1], days(2027, 1, 5));
    // A later one the user chose stays; a day chosen in Sheet3 goes on when it is over.
    let mut far = s;
    far.expiry = days(2027, 1, 12);
    st.book.apply(crate::book::Step::Block(1, far));
    let a = Addr { s: st.book.tab("Sheet3").unwrap(), c: crate::calc::column("E").unwrap(), r: 20 };
    st.go(a.s);
    st.visit(a);
    st.set_day(days(2027, 1, 1));
    st.clock(at(2027, 1, 1, 9, 0));
    assert_eq!((of(&st)[1], st.book.day(a)), (days(2027, 1, 12), Some(days(2027, 1, 1))));
    st.clock(at(2027, 1, 2, 9, 0));
    assert!(st.book.day(a).unwrap() >= days(2027, 1, 7));
}

/// The change of an index is counted from the close of the trading day before the one its price belongs to.
#[test]
fn change_since_the_day_before() {
    let mut st = state();
    st.book.set_live(true);
    let at = |d: i64, h: i64, min: i64| days(2026, 12, d) * 86400 + h * 3600 + min * 60 - 19800;
    let hist = |d: &str, c: &str| {
        heard(&format!(r#"{{"t":"hist","req":"close nse:nifty","day":"{d}","src":"x","candles":{c}}}"#))
    };
    let candle = |c: f64| format!("[[1,2.0,3.0,1.0,{c},5]]");
    for (d, c) in [("2026-12-24", 25000.), ("2026-12-28", 25200.), ("2026-12-29", 25100.), ("2026-12-30", 25300.)] {
        st.feed_news(hist(d, &candle(c)));
    }
    st.feed_news(hist("2026-12-25", "[]"));
    let by = |st: &State, last: f64| st.change("quote:nse:nifty", last).map(|c| c.0.round());
    // In the session and in the evening from the day before; before 9:00 the prices are still those of the last session.
    for (d, h, m, want) in [(30, 10, 0, 200.), (30, 20, 0, 200.), (31, 8, 0, 200.), (31, 9, 20, 0.)] {
        st.clock(at(d, h, m));
        assert_eq!(by(&st, 25300.), Some(want), "{d} {h}:{m}");
    }
    let c = st.change("quote:nse:nifty", 25553.).unwrap();
    assert!((c.0 - 253.).abs() < 1e-9 && (c.1 - 1.).abs() < 1e-9);
    // Monday counts from Thursday, as Friday the 25th was a holiday; on that evening Thursday's own change stands.
    st.clock(at(28, 11, 0));
    assert_eq!(by(&st, 25200.), Some(200.));
    st.feed_news(hist("2026-12-23", &candle(24900.)));
    st.clock(at(25, 20, 0));
    assert_eq!(by(&st, 25000.), Some(100.));
    // The evening of the 31st: its close is not in the history yet. The price tells whether there was trading.
    st.feed_news(hist("2026-12-31", "[]"));
    st.feed_wants();
    st.clock(at(31, 20, 0));
    for (last, want) in [(25500., 200.), (25305., 205.)] {
        let q = feed::Quote { last: Some(last), at: 1, ..Default::default() };
        st.feed_news(vec![News::Price("quote:nse:nifty".into(), q)]);
        assert_eq!(by(&st, last), Some(want));
    }
    // India VIX, from the last minute that has it; and nothing where no close is known.
    st.feed_news(heard(
        r#"{"t":"straddle_history","req":"vix","date":"2026-12-30","bars":[{"t":1,"vix":13.0},{"t":2,"vix":13.35},{"t":3,"vix":null}]}"#,
    ));
    st.clock(at(31, 11, 0));
    assert!((st.change(feed::VIX, 13.37).unwrap().0 - 0.02).abs() < 1e-9);
    assert!(st.change("quote:bse:sensex", 1.).is_none());
    // Six indices, and three past weekdays for India VIX.
    let ask = feed::closes(days(2026, 12, 28), Some(days(2026, 12, 29)));
    let past: Vec<&str> = ask.iter().filter_map(|a| a["date"].as_str()).collect();
    assert_eq!((ask.len(), past), (9, vec!["2026-12-25", "2026-12-24", "2026-12-23"]));
}

/// The market is open and the line stands, but the hub's broker sends nothing any more; and the morning after.
#[test]
fn an_old_price_is_never_taken_for_a_live_one() {
    let mut st = state();
    // Tuesday, 29 December 2026, 10:00 in India.
    let ten = days(2026, 12, 29) * 86400 + 10 * 3600 - 19800;
    st.clock(ten);
    st.feed_news(vec![News::Set(true), News::Line(0, Ok(()))]);
    let s = st.book.blocks[1].clone();
    let list: Vec<String> = st.want.iter().filter(|t| t.contains(":nifty:")).cloned().collect();
    let prices = |at: i64| -> Vec<News> {
        let q = feed::Quote { bid: Some(10.), ask: Some(12.), last: Some(11.), at: at * 1000, ..Default::default() };
        list.iter().map(|t| News::Price(t.clone(), q)).collect()
    };
    st.feed_news(prices(ten));
    st.clock(ten + 60);
    assert!(st.quiet.is_none() && st.feed_note("NIFTY", s.expiry).unwrap().0.starts_with("Live 10:00"));
    assert!(st.clock(ten + 91), "the window is drawn again");
    let (text, bad) = st.feed_note("NIFTY", s.expiry).unwrap();
    assert!(bad && text.ends_with("since 10:00:00"), "{text}");
    st.feed_news(prices(ten + 100));
    st.clock(ten + 101);
    assert!(st.quiet.is_none());

    // Each of these is written down, once.
    let told = |st: &State| st.log.list.iter().map(|g| g.text.clone()).collect::<Vec<_>>();
    let all = told(&st);
    assert!(all.iter().any(|t| t.starts_with("No new price")) && all.last().unwrap().starts_with("New prices again"));
    let n = all.len();
    st.feed_news(vec![News::Line(0, Err("".into()))]);
    for _ in 0..5 {
        st.feed_news(vec![News::Line(0, Err("The VPS is off".into()))]);
    }
    st.clock(ten + 102);
    st.feed_news(vec![News::Line(0, Ok(()))]);
    assert_eq!(
        told(&st)[n..],
        ["The connection to the feed broke", "The VPS is off", "Feed connected again after 1 second"]
    );

    // Over night: the last price stands in until 9:15. Then yesterday's bid and ask are gone until new ones come.
    let next = ten + 86400 - 2700;
    st.clock(next - 1);
    let day = st.book.blocks[1].expiry;
    st.feed_wants();
    let list: Vec<String> = st.want.iter().filter(|t| t.contains(":nifty:")).cloned().collect();
    let q =
        |at: i64| feed::Quote { bid: Some(10.), ask: Some(12.), last: Some(11.), at: at * 1000, ..Default::default() };
    st.feed_news(list.iter().map(|t| News::Price(t.clone(), q(ten))).collect());
    assert!(day > days(2026, 12, 29) && matches!(cell(&mut st, "DW", 7), V::Num(_)));
    st.clock(next);
    assert!(matches!(cell(&mut st, "DW", 7), V::Err(E::Na)));
    st.feed_news(list.iter().map(|t| News::Price(t.clone(), q(next + 1))).collect());
    assert!(matches!(cell(&mut st, "DW", 7), V::Num(_)));

    // A strike that is listed later is no longer unknown once it has a price.
    st.feed_news(vec![News::Bad(list[0].clone())]);
    assert!(st.unknown.contains(&list[0]));
    st.feed_news(vec![News::Price(list[0].clone(), q(next + 2))]);
    assert!(st.unknown.is_empty());
}

/// The check at the start goes through all steps with a feed, and finds a number that is wrong.
#[test]
fn the_start_loads_and_checks_everything() {
    let hub = Hub::start();
    let mut r = Run::new("start", &format!("127.0.0.1:{}", hub.port), "");
    r.st.home = Some(r.dir.clone());
    r.st.begin_start(false);
    let found = |st: &State| st.start.as_ref().map(|s| s.found.clone()).unwrap_or_default();
    let steps = crate::start::STEPS.len();
    let done = r.until(12., &|st| {
        // What the pretended hub does not tell.
        if st.told {
            st.listed = true;
            let day = st.session - 1;
            st.closes.entry("quote:nse:nifty".into()).or_default().insert(day, Some(25000.));
        }
        // An expired container is another matter.
        st.book.blocks[0].expiry = st.book.blocks[0].expiry.max(st.live);
        st.go_on();
        found(st).len() == steps
    });
    let all = found(&r.st);
    assert!(done, "{all:?}");
    assert!(all.iter().all(|f| matches!(f, crate::start::Found::Good(_))), "{all:?}");
    assert!(r.st.log.list.is_empty());
    let (right, wrong) = r.st.compare();
    assert!(right > 50 && wrong.is_none(), "{right} {wrong:?}");
    // It goes by itself.
    assert!(r.until(5., &|st| {
        st.go_on();
        st.start.is_none()
    }));
    // A price that does not reach the cells is found.
    let s = r.st.book.blocks[1].clone();
    let topic = feed::Contract { script: s.script.clone(), day: s.expiry, strike: s.pairs()[0].0, put: s.put }.topic();
    if let Some(q) = r.st.book.live.as_mut().and_then(|l| l.quotes.get_mut(&topic)) {
        (q.bid, q.ask, q.last) = (Some(1.), Some(2.), Some(3.));
    }
    assert!(r.st.compare().1.is_some_and(|w| w.starts_with("NIFTY")));
}

/// Without a feed that answers the app opens all the same, and says what is missing. And the next morning.
#[test]
fn the_start_never_holds_up() {
    let mut r = Run::new("start-off", "127.0.0.1:9", "");
    r.st.home = Some(r.dir.clone());
    r.st.begin_start(false);
    let from = Instant::now();
    assert!(r.until(35., &|st| {
        st.go_on();
        st.start.is_none()
    }));
    let took = from.elapsed().as_secs();
    assert!((20..30).contains(&took), "{took}");
    assert!(r.st.log.list.iter().any(|g| g.text.contains("Data feed")));
    // Left open over night: at 8:55 it begins again, once.
    let day = r.st.today + 1;
    r.st.clock(day * 86400 + 8 * 3600 - 19800);
    assert!(r.st.start.is_none());
    r.st.clock(day * 86400 + 9 * 3600 - 19800);
    assert!(r.st.start.is_some() && r.st.checked == day);
    r.st.start = None;
    r.st.clock(day * 86400 + 10 * 3600 - 19800);
    assert!(r.st.start.is_none());
}
