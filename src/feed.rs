//! Live prices from the user's own data feed: a hub that is always on and logged in to the broker. Ratio only asks it
//! for prices, over one or more WebSockets, and can send it nothing else.
use crate::{
    book::TALL,
    calc::{Addr, V},
    env,
    sheet::{self, civil, days},
    state::State,
    tools::Which,
    tunnel::quick,
};
use async_channel::Sender;
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned, pki_types::ServerName};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    io::{self, Read, Write},
    net::{TcpStream, ToSocketAddrs},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};
use tungstenite::{Error, Message, WebSocket, client::IntoClientRequest, handshake::HandshakeError, http::HeaderValue};

/// Prices the hub gives over one connection to a guest, and most connections made. The hub allows a visitor 20.
const EACH: usize = 120;
const LINES: usize = 10;
/// Asked for at once. The hub drops answers when more than 256 wait, and each price asked for brings up to two.
const CHUNK: usize = 50;
/// Without a word from the hub for so long, the line is dead. It is asked for one every few seconds.
const SILENT: Duration = Duration::from_secs(12);
const ASK: Duration = Duration::from_secs(4);
/// Prices older than a break of this length are taken out of the sheet.
const STALE: Duration = Duration::from_secs(4);

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Contract {
    pub script: String,
    /// Days from 1970.
    pub day: i64,
    pub strike: i32,
    pub put: bool,
}
impl Contract {
    pub fn topic(&self) -> String {
        let ((y, m, d), kind) = (civil(self.day), if self.put { "PE" } else { "CE" });
        format!("{}:{y:04}-{m:02}-{d:02}:{}:{kind}", spot(&self.script), self.strike)
    }
}
/// The hub's name for the index or share itself.
pub fn spot(script: &str) -> String {
    match script {
        "BSX" => "quote:bse:sensex".into(),
        "BKX" => "quote:bse:bankex".into(),
        s => format!("quote:nse:{}", s.to_lowercase()),
    }
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Quote {
    pub bid: Option<f64>,
    pub ask: Option<f64>,
    pub last: Option<f64>,
    /// Average price and number traded today, and open interest.
    pub mean: Option<f64>,
    pub volume: Option<f64>,
    pub interest: Option<f64>,
    /// Milliseconds from 1970.
    pub at: i64,
    /// The last known price, not a new one: the market is closed.
    pub old: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Status {
    /// No address was given.
    None,
    Busy,
    On,
    Off(String),
}

pub enum News {
    /// The whole feed: an address was given, changed or taken away. Prices from before are void.
    Set(bool),
    /// One of the connections, and why it does not stand; no reason while it is being made again.
    Line(usize, Result<(), String>),
    /// A connection that is no longer needed.
    Shut(usize),
    Price(String, Quote),
    /// The hub knows no such thing.
    Bad(String),
    /// It could not look: asked again a little later.
    Later(String),
    /// Too long without the hub: these prices may be wrong by now.
    Lost(Vec<String>),
    /// Real expiries of a script.
    Days(String, Vec<i64>),
    Say(String),
}

/// Where the hub is.
#[derive(Clone, PartialEq, Debug)]
pub struct Place {
    pub safe: bool,
    pub host: String,
    pub port: u16,
}
impl Place {
    /// `name.duckdns.org`, `https://name/`, `wss://name/ws`, `http://127.0.0.1:8080`.
    pub fn read(s: &str) -> Option<Self> {
        let s = s.trim();
        let (safe, rest) = match s.split_once("://") {
            Some((h, r)) if ["https", "wss"].contains(&h.to_lowercase().as_str()) => (Some(true), r),
            Some((h, r)) if ["http", "ws"].contains(&h.to_lowercase().as_str()) => (Some(false), r),
            Some(_) => return None,
            None => (None, s),
        };
        let name = rest.split(['/', '?', '#']).next()?;
        let (host, port) = match name.rsplit_once(':') {
            Some((h, p)) => (h, Some(p.parse().ok().filter(|p| *p > 0)?)),
            None => (name, None),
        };
        let good = (host.contains('.') || home(host))
            && host.starts_with(|c: char| c.is_ascii_alphanumeric())
            && host.chars().all(|c| c.is_ascii_alphanumeric() || "-.".contains(c));
        let safe = safe.unwrap_or(!home(host));
        good.then(|| Self { safe, host: host.to_lowercase(), port: port.unwrap_or(if safe { 443 } else { 80 }) })
    }
}
fn home(host: &str) -> bool {
    host.eq_ignore_ascii_case("localhost") || host == "127.0.0.1"
}
/// The address is kept next to the app in a file of its own, as it is no secret. The key, if there is one, is in `.env`.
fn file(dir: &Path) -> PathBuf {
    dir.join("Ratio-feed.txt")
}
pub fn address(dir: &Path) -> String {
    std::fs::read_to_string(file(dir)).map(|t| t.trim_start_matches('\u{feff}').trim().into()).unwrap_or_default()
}
/// Nothing takes the feed away.
pub fn set_address(dir: &Path, to: &str) -> Result<(), String> {
    let to = to.trim();
    if !to.is_empty() && Place::read(to).is_none() {
        return Err("Type your feed's website, such as myfeed.duckdns.org".into());
    }
    std::fs::write(file(dir), to).map_err(|e| format!("The address could not be saved: {e}"))
}
/// What is wrong with the address or the key.
pub fn wrong(address: &str, key: &str) -> Option<String> {
    let Some(p) = Place::read(address) else {
        return Some("The feed's address must be a website, such as myfeed.duckdns.org".into());
    };
    if key.chars().any(|c| !c.is_ascii_graphic()) {
        return Some("DATAFEED_KEY in .env has a letter or a space that no key has".into());
    }
    // A key must not travel open over the internet.
    (!p.safe && !home(&p.host) && !key.is_empty())
        .then(|| "With a DATAFEED_KEY the address must begin with https://".into())
}

/// Encrypted, or open inside this PC.
enum Line {
    Open(TcpStream),
    Safe(Box<StreamOwned<ClientConnection, TcpStream>>),
}
impl Read for Line {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Open(s) => s.read(b),
            Self::Safe(s) => s.read(b),
        }
    }
}
impl Write for Line {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        match self {
            Self::Open(s) => s.write(b),
            Self::Safe(s) => s.write(b),
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        match self {
            Self::Open(s) => s.flush(),
            Self::Safe(s) => s.flush(),
        }
    }
}

/// Why there is no connection, and whether trying again soon makes sense.
struct No(String, bool);

// As for the login: the bigger set of ciphers needs more tools to build.
#[allow(deprecated)]
fn connect(p: &Place, key: &str) -> Result<WebSocket<Line>, No> {
    let soon = |t: &str| No(t.into(), true);
    let all = (p.host.as_str(), p.port).to_socket_addrs();
    let all = all.map_err(|_| soon("The feed's address was not found, or the internet is off"))?;
    let tcp = all.into_iter().find_map(|a| TcpStream::connect_timeout(&a, Duration::from_secs(6)).ok());
    let tcp = tcp.ok_or_else(|| soon("The data feed does not answer. Is the VPS on?"))?;
    quick(&tcp);
    let _ = (tcp.set_read_timeout(Some(Duration::from_secs(8))), tcp.set_write_timeout(Some(Duration::from_secs(8))));
    let line = if p.safe {
        let roots = RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
        let c = ClientConfig::builder_with_provider(rustls::crypto::ring::default_provider().into())
            .with_safe_default_protocol_versions()
            .map_err(|_| soon("No safe connection could be made"))?
            .with_root_certificates(roots)
            .with_no_client_auth();
        let name =
            ServerName::try_from(p.host.clone()).map_err(|_| No("The feed's address is no website".into(), false))?;
        let c = ClientConnection::new(c.into(), name).map_err(|_| soon("No safe connection could be made"))?;
        Line::Safe(StreamOwned::new(c, tcp).into())
    } else {
        Line::Open(tcp)
    };
    let to = format!("{}://{}:{}/ws", if p.safe { "wss" } else { "ws" }, p.host, p.port);
    let mut ask = to.into_client_request().map_err(|_| No("The feed's address is no website".into(), false))?;
    // In a header, as addresses end up in the notes servers keep.
    if !key.is_empty() {
        let v = HeaderValue::from_str(key).map_err(|_| No("DATAFEED_KEY in .env cannot be a key".into(), false))?;
        ask.headers_mut().insert("X-API-Key", v);
    }
    let ws = match tungstenite::client::client(ask, line) {
        Ok((ws, _)) => ws,
        Err(HandshakeError::Failure(Error::Http(r))) => {
            return Err(match r.status().as_u16() {
                401 | 403 => No("The data feed refused the key. Check DATAFEED_KEY in .env".into(), false),
                429 => No("The data feed has too many connections from here".into(), false),
                404 => No("There is a website, but no data feed at this address".into(), false),
                502..=504 => soon("The VPS answers, but the data feed on it is not running"),
                n => No(format!("The data feed answered with {n}"), true),
            });
        }
        Err(HandshakeError::Failure(Error::Io(e))) if e.to_string().contains("certificate") => {
            return Err(No("The feed's website has no valid certificate for this name".into(), false));
        }
        Err(_) => return Err(soon("The data feed did not take the connection")),
    };
    let tcp = match ws.get_ref() {
        Line::Open(s) => s,
        Line::Safe(s) => &s.sock,
    };
    // So a new wish is seen soon although no price comes.
    let _ = tcp.set_read_timeout(Some(Duration::from_millis(50)));
    Ok(ws)
}

/// What a message of the hub means.
pub fn heard(text: &str) -> Vec<News> {
    let Ok(v) = serde_json::from_str::<Value>(text) else { return vec![] };
    let word = |k: &str| v[k].as_str().unwrap_or_default().to_string();
    match v["t"].as_str() {
        Some("q") => {
            // 0 is how brokers say that nobody buys or sells.
            let n = |k: &str| v[k].as_f64().filter(|n| *n > 0. && n.is_finite());
            let q = Quote {
                bid: n("bid"),
                ask: n("ask"),
                last: n("ltp"),
                mean: n("atp"),
                volume: n("v"),
                interest: n("oi"),
                at: v["ts"].as_i64().unwrap_or(0),
                old: v["replay"].as_bool().unwrap_or(false),
            };
            vec![News::Price(word("topic"), q)]
        }
        Some("err") if v["error"] == "topic limit reached" => {
            vec![News::Say("The data feed allows this key fewer prices than the sheet needs".into())]
        }
        Some("err") if v["topic"].is_string() => {
            let why = word("error");
            let later = why.contains("not available") || why.contains("try again");
            vec![if later { News::Later(word("topic")) } else { News::Bad(word("topic")) }]
        }
        Some("universe") => {
            let day = |d: &Value| {
                let mut p = d.as_str()?.splitn(3, '-').map(|x| x.parse::<i64>().ok());
                Some(days(p.next()??, p.next()??, p.next()??))
            };
            let list = v["results"].as_array().into_iter().flatten();
            list.filter_map(|r| {
                let script = match r["id"].as_str()? {
                    "bse:sensex" => "BSX".into(),
                    "bse:bankex" => "BKX".into(),
                    s => s.strip_prefix("nse:")?.to_uppercase(),
                };
                let days: Vec<i64> = r["expiries"].as_array()?.iter().filter_map(day).collect();
                (!days.is_empty()).then_some(News::Days(script, days))
            })
            .collect()
        }
        _ => vec![],
    }
}

type Wish = Arc<Mutex<HashSet<String>>>;
/// One connection, kept up by its own thread until dropped.
struct Shard {
    wish: Wish,
    stop: Arc<AtomicBool>,
}
impl Drop for Shard {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
impl Shard {
    fn new(n: usize, p: Place, key: String, tell: Sender<News>) -> Self {
        let me = Self { wish: Wish::default(), stop: Arc::default() };
        let (wish, stop) = (me.wish.clone(), me.stop.clone());
        std::thread::spawn(move || {
            let on = || !stop.load(Ordering::Relaxed);
            let mut fails = 0u32;
            while on() {
                let why = match connect(&p, &key) {
                    Ok(mut ws) => {
                        let from = Instant::now();
                        let _ = tell.send_blocking(News::Line(n, Ok(())));
                        listen(&mut ws, n == 0, &wish, &on, &tell);
                        let _ = ws.close(None);
                        let _ = ws.flush();
                        if from.elapsed() > Duration::from_secs(20) {
                            fails = 0;
                        }
                        No(String::new(), true)
                    }
                    Err(e) => e,
                };
                if !on() {
                    break;
                }
                let _ = tell.send_blocking(News::Line(n, Err(why.0)));
                // At once, then after 1, 2, 4 seconds up to half a minute; a refusal is not asked again so soon.
                let wait = if why.1 { [0, 1, 2, 4, 8, 15, 30][fails.min(6) as usize] } else { 60 };
                fails += 1;
                let (from, mut told) = (Instant::now(), false);
                while on() && from.elapsed() < Duration::from_secs(wait) {
                    if !told && from.elapsed() > STALE {
                        told = true;
                        lose(&wish, &tell);
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                // Short tries that fail one after another add up.
                if !told && fails > 2 {
                    lose(&wish, &tell);
                }
            }
        });
        me
    }
}
fn lose(wish: &Wish, tell: &Sender<News>) {
    let all = wish.lock().map(|w| w.iter().cloned().collect()).unwrap_or_default();
    let _ = tell.send_blocking(News::Lost(all));
}
/// Keeps what is asked for in step with what is wished, and passes on what the hub says, until the line breaks.
fn listen(ws: &mut WebSocket<Line>, first: bool, wish: &Wish, on: &dyn Fn() -> bool, tell: &Sender<News>) {
    let mut have: HashSet<String> = HashSet::new();
    let (mut open, mut since) = (0usize, Instant::now());
    let mut later: Vec<(Instant, String)> = vec![];
    let (mut word, mut asked) = (Instant::now(), Instant::now());
    if first && ws.send(Message::text(json!({"op": "universe", "req": "u"}).to_string())).is_err() {
        return;
    }
    while on() {
        later.retain(|(t, name)| {
            let wait = t.elapsed() < Duration::from_secs(10);
            if !wait {
                have.remove(name);
            }
            wait
        });
        // The next part waits until the last one was answered.
        if open == 0 || since.elapsed() > Duration::from_secs(3) {
            let (add, gone) = {
                let w = wish.lock().unwrap_or_else(|e| e.into_inner());
                let add: Vec<String> = w.difference(&have).take(CHUNK).cloned().collect();
                (add, have.difference(&w).cloned().collect::<Vec<String>>())
            };
            for (op, list) in [("unsub", &gone), ("sub", &add)] {
                if !list.is_empty() && ws.send(Message::text(json!({"op": op, "topics": list}).to_string())).is_err() {
                    return;
                }
            }
            have.retain(|t| !gone.contains(t));
            (open, since) = (add.len(), Instant::now());
            have.extend(add);
        }
        if asked.elapsed() > ASK {
            asked = Instant::now();
            if ws.send(Message::Ping(Default::default())).is_err() {
                return;
            }
        }
        match ws.read() {
            Ok(m) => {
                word = Instant::now();
                let Message::Text(t) = m else { continue };
                // Answers to what was asked for, a yes or a no for each.
                if t.starts_with("{\"t\":\"subscribed\"") || t.contains("\"t\":\"subscribed\"") {
                    open = open.saturating_sub(1);
                    continue;
                }
                for n in heard(&t) {
                    if matches!(n, News::Bad(_) | News::Say(_) | News::Later(_)) {
                        open = open.saturating_sub(1);
                    }
                    if let News::Later(t) = n {
                        later.push((Instant::now(), t));
                        continue;
                    }
                    if tell.send_blocking(n).is_err() {
                        return;
                    }
                }
            }
            Err(Error::Io(e)) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => {}
            Err(_) => return,
        }
        if word.elapsed() > SILENT {
            return;
        }
    }
}

/// Shares out what the sheet needs over the connections. What has a place keeps it.
#[derive(Default)]
struct Lines {
    all: Vec<Shard>,
    at: HashMap<String, usize>,
}
impl Lines {
    fn share(&mut self, want: &HashSet<String>, p: &Place, key: &str, tell: &Sender<News>) {
        self.at.retain(|t, _| want.contains(t));
        let mut full = [0usize; LINES];
        self.at.values().for_each(|n| full[*n] += 1);
        let mut new: Vec<&String> = want.iter().filter(|t| !self.at.contains_key(*t)).collect();
        new.sort();
        for t in new {
            let Some(n) = full.iter().position(|f| *f < EACH) else {
                let _ = tell.send_blocking(News::Say(format!("Only the first {} prices are live", LINES * EACH)));
                break;
            };
            full[n] += 1;
            self.at.insert(t.clone(), n);
        }
        // The first one always stands: it shows whether the feed is there.
        let need = full.iter().rposition(|f| *f > 0).map_or(1, |n| n + 1);
        while self.all.len() > need {
            self.all.pop();
            let _ = tell.send_blocking(News::Shut(self.all.len()));
        }
        while self.all.len() < need {
            self.all.push(Shard::new(self.all.len(), p.clone(), key.into(), tell.clone()));
        }
        for (n, s) in self.all.iter().enumerate() {
            let mine = self.at.iter().filter(|a| *a.1 == n).map(|a| a.0.clone()).collect();
            *s.wish.lock().unwrap_or_else(|e| e.into_inner()) = mine;
        }
    }
}

pub enum Ask {
    /// Every price the sheet needs now.
    Want(HashSet<String>),
    /// Connect anew.
    Again,
}
/// Starts the thread that reads the address and keeps the connections.
pub fn start(dir: PathBuf, tell: Sender<News>) -> mpsc::Sender<Ask> {
    let (ask, asked) = mpsc::channel();
    std::thread::spawn(move || {
        let (mut seen, mut now) = ((None, None), (String::new(), String::new()));
        let (mut place, mut want, mut lines) = (None, HashSet::new(), Lines::default());
        let mut first = true;
        loop {
            let saved = (env::saved(&dir), std::fs::metadata(file(&dir)).and_then(|m| m.modified()).ok());
            if first || saved != seen {
                (first, seen) = (false, saved);
                let next = (address(&dir), env::load(&dir).feed_key);
                if next != now {
                    now = next;
                    lines = Lines::default();
                    let set = !now.0.is_empty();
                    let bad = set.then(|| wrong(&now.0, &now.1)).flatten();
                    place = if bad.is_none() { Place::read(&now.0) } else { None };
                    let _ = tell.send_blocking(News::Set(set));
                    if let Some(w) = bad {
                        let _ = tell.send_blocking(News::Line(0, Err(w)));
                    }
                    if let Some(p) = &place {
                        lines.share(&want, p, &now.1, &tell);
                    }
                }
            }
            match asked.recv_timeout(Duration::from_secs(2)) {
                Ok(a) => {
                    match a {
                        Ask::Want(w) => want = w,
                        Ask::Again => {
                            lines = Lines::default();
                            first = true;
                            now = Default::default();
                            continue;
                        }
                    }
                    if let Some(p) = &place {
                        lines.share(&want, p, &now.1, &tell);
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
        }
    });
    ask
}

/// NSE and BSE trade from 9:15 to 15:30 in India, Monday to Friday. `now` is in seconds from 1970.
/// Holidays are not known here: on one there is no bid or ask, and the cells keep their dashes.
pub fn open(now: i64) -> bool {
    let t = now + 19800;
    // Day 0 was a Thursday.
    let (day, second) = ((t.div_euclid(86400) + 3).rem_euclid(7), t.rem_euclid(86400));
    day < 5 && (33300..55800).contains(&second)
}

impl State {
    /// Bid and ask in market hours, the last traded price outside them. True when that changed.
    pub fn clock(&mut self, now: i64) -> bool {
        let before = self.book.closed;
        self.book.set_closed(!open(now));
        before != self.book.closed
    }
    pub fn feed_status(&self) -> Status {
        if self.book.live.is_none() {
            return Status::None;
        }
        // The first reason that has words; without one, a line is on its way.
        match self.lines.values().filter_map(|l| l.as_ref().err()).max_by_key(|w| !w.is_empty()) {
            Some(w) if !w.is_empty() => Status::Off(w.clone()),
            None if !self.lines.is_empty() => Status::On,
            _ => Status::Busy,
        }
    }
    /// News from the feed, all that came since the last drawing.
    pub fn feed_news(&mut self, list: Vec<News>) {
        let mut new: HashMap<String, Option<Quote>> = HashMap::new();
        for n in list {
            match n {
                News::Set(on) => {
                    new.clear();
                    self.lines.clear();
                    self.unknown.clear();
                    self.want.clear();
                    if on || self.book.live.is_some() {
                        self.book.set_live(on);
                    }
                }
                News::Line(n, r) => {
                    let before = self.feed_status();
                    self.lines.insert(n, r);
                    match self.feed_status() {
                        Status::Off(w) if before != Status::Off(w.clone()) => self.note = Some(w),
                        Status::On if before != Status::On => {
                            self.note = None;
                            self.say = Some("Connected to your data feed".into());
                        }
                        _ => {}
                    }
                }
                News::Shut(n) => {
                    self.lines.remove(&n);
                }
                News::Price(t, q) => {
                    new.insert(t, Some(q));
                }
                News::Lost(l) => new.extend(l.into_iter().map(|t| (t, None))),
                News::Bad(t) => {
                    self.unknown.insert(t);
                }
                News::Later(_) => {}
                News::Days(s, d) => {
                    sheet::list(s, d);
                    self.book.roll(self.today);
                }
                News::Say(t) => self.note = Some(t),
            }
        }
        if !new.is_empty() {
            self.book.quotes(new.into_iter().collect());
        }
        self.feed_wants();
        if let Some(m) = self.menu.take_if(|m| m.which == Which::Feed) {
            self.open_menu(Which::Feed, m.at);
        }
    }
    /// Works out which prices the containers need now, and asks for them if they are others than before.
    pub fn feed_wants(&mut self) {
        if self.book.live.is_none() {
            return;
        }
        let mut topics = HashSet::new();
        let mut list: Vec<Contract> = vec![];
        for i in 0..self.book.blocks.len() {
            let s = self.book.blocks[i].clone();
            topics.insert(spot(&s.script));
            if s.expiry < self.today {
                continue;
            }
            let mut add = |strike: i32, put: bool| {
                let c = Contract { script: s.script.clone(), day: s.expiry, strike, put };
                if list.len() < 1000 && topics.insert(c.topic()) {
                    list.push(c);
                }
            };
            for (a, b) in s.pairs() {
                add(a, s.put);
                add(b, s.put);
            }
            // The five strikes of the synthetic future, which follow the index.
            for n in 0..5 {
                let a = Addr { s: self.book.synth, c: 5 + n, r: i as u32 * TALL + 2 };
                if let V::Num(k) = self.book.get(a) {
                    add(k.round() as i32, false);
                    add(k.round() as i32, true);
                }
            }
        }
        // The options of Sheet3.
        for c in self.book.chain() {
            if c.day >= self.today && list.len() < 1000 && topics.insert(c.topic()) {
                list.push(c);
            }
        }
        if topics != self.want {
            self.unknown.retain(|t| topics.contains(t));
            self.want = topics.clone();
            self.feed = Some(Ask::Want(topics));
            self.book.wanted(list);
        }
    }
    /// What to tell under a container about its prices.
    pub fn feed_note(&self, script: &str, day: i64) -> Option<(String, bool)> {
        let l = self.book.live.as_ref()?;
        if let Status::Off(_) = self.feed_status() {
            return Some(("Data feed is off".into(), true));
        }
        let (mut all, mut bad, mut at, mut new) = (0, 0, 0, false);
        for c in l.rows.keys().filter(|c| c.script == script && c.day == day) {
            let t = c.topic();
            all += 1;
            bad += usize::from(self.unknown.contains(&t));
            if let Some(q) = l.quotes.get(&t) {
                at = at.max(q.at);
                new |= !q.old;
            }
        }
        Some(if all > 0 && bad == all {
            ("This expiry is not in the market".into(), true)
        } else if at == 0 {
            ("Waiting for prices".into(), false)
        } else if self.book.closed {
            ("Market closed, showing LTP".into(), false)
        } else if new {
            let s = (at / 1000 + 19800).rem_euclid(86400);
            (format!("Live {:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60), false)
        } else {
            ("Last prices, market closed".into(), false)
        })
    }
}
