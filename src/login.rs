//! Logs in to Shoonya by itself and stays logged in. A thread of its own does the work, so the sheet never waits.
//! It only logs in, checks the login and logs out: there is no call for orders anywhere in the app.
use crate::{
    env::{self, Details},
    page,
    tunnel::Tunnel,
};
use async_channel::Sender;
use hmac::{Hmac, KeyInit, Mac};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    net::SocketAddr,
    path::PathBuf,
    sync::{Arc, mpsc},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use ureq::{
    config::Config,
    http::Uri,
    unversioned::{
        resolver::{ResolvedSocketAddrs, Resolver},
        transport::{DefaultConnector, NextTimeout},
    },
};
use windows::{
    Win32::{
        Foundation::{HLOCAL, LocalFree},
        Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData},
    },
    core::w,
};

pub const SHOONYA: &str = "https://api.shoonya.com";
/// A token lives 24 hours; a new one is fetched a little before.
const LIFE: u64 = 24 * 3600 - 300;

#[derive(Clone, PartialEq, Debug)]
pub enum Status {
    /// Something in `.env` is missing; the words say what.
    Empty(String),
    Busy,
    /// Logged in as this user.
    On(String),
    Off,
    /// Without internet; it tries again by itself.
    Away(String),
    /// Refused, or it cannot go on without the user.
    Bad(String),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ask {
    Login,
    ByHand,
    Logout,
}
#[derive(Clone, PartialEq, Debug)]
pub enum Fail {
    /// No connection: worth another try.
    Net(String),
    /// Shoonya said no: trying again by itself could lock the account.
    Refused(String),
    /// The page is not as expected.
    Page(String),
    /// The user closed the window.
    Shut,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}
fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

/// The bytes of a key written in A-Z and 2-7.
pub fn base32(s: &str) -> Option<Vec<u8>> {
    let (mut out, mut hold, mut bits) = (vec![], 0u32, 0);
    for c in s.trim_end_matches('=').chars() {
        let v = match c.to_ascii_uppercase() {
            c @ 'A'..='Z' => c as u32 - 'A' as u32,
            c @ '2'..='7' => c as u32 - '2' as u32 + 26,
            _ => return None,
        };
        hold = (hold << 5) | v;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((hold >> bits) as u8);
            hold &= (1 << bits) - 1;
        }
    }
    Some(out)
}
/// The six digits an authenticator app shows for this key in half-minute number `step`.
pub fn digits(key: &[u8], step: u64) -> String {
    let mut m = Hmac::<sha1::Sha1>::new_from_slice(key).expect("any length will do");
    m.update(&step.to_be_bytes());
    let h = m.finalize().into_bytes();
    let at = (h[19] & 15) as usize;
    let n = u32::from_be_bytes([h[at] & 127, h[at + 1], h[at + 2], h[at + 3]]);
    format!("{:06}", n % 1_000_000)
}
/// What Shoonya wants with the one-time code instead of the Secret Code itself.
pub fn checksum(client: &str, secret: &str, code: &str) -> String {
    hex(&Sha256::digest(format!("{client}{secret}{code}")))
}

/// What is kept between two starts, locked by Windows to this user.
#[derive(Clone, Default, PartialEq)]
pub struct Kept {
    pub token: String,
    pub user: String,
    pub client: String,
    pub made: u64,
    /// The mark of details that Shoonya refused: they are not sent again by themselves.
    pub refused: String,
}
impl Kept {
    pub fn load(file: &PathBuf) -> Self {
        let text = std::fs::read(file).ok().and_then(|b| unlock(&b)).unwrap_or_default();
        let v: Value = serde_json::from_slice(&text).unwrap_or(Value::Null);
        let s = |n: &str| v[n].as_str().unwrap_or_default().to_string();
        Self {
            token: s("token"),
            user: s("user"),
            client: s("client"),
            made: v["made"].as_u64().unwrap_or(0),
            refused: s("refused"),
        }
    }
    pub fn save(&self, file: &PathBuf) {
        let v = json!({"token": self.token, "user": self.user, "client": self.client, "made": self.made,
            "refused": self.refused});
        // Without it the app only has to log in again at the next start.
        if let Some(b) = lock(v.to_string().as_bytes()) {
            let _ = std::fs::write(file, b);
        }
    }
    fn live(&self, d: &Details) -> bool {
        let same = self.user == d.user && self.client == d.client;
        same && !self.token.is_empty() && self.made <= now() + 60 && now() < self.made + LIFE
    }
}
/// Only the same Windows user can open what this gives.
fn lock(b: &[u8]) -> Option<Vec<u8>> {
    let from = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr().cast_mut() };
    let mut to = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptProtectData(&from, w!("Ratio"), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to).ok()?;
        Some(taken(to))
    }
}
fn unlock(b: &[u8]) -> Option<Vec<u8>> {
    let from = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr().cast_mut() };
    let mut to = CRYPT_INTEGER_BLOB::default();
    unsafe {
        CryptUnprotectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to).ok()?;
        Some(taken(to))
    }
}
unsafe fn taken(b: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    unsafe {
        let v = std::slice::from_raw_parts(b.pbData, b.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(b.pbData.cast())));
        v
    }
}

/// Leads every call to the door of the line; whom it talks to is still checked by Shoonya's certificate.
#[derive(Debug)]
struct Door(SocketAddr);
impl Resolver for Door {
    fn resolve(&self, _: &Uri, _: &Config, _: NextTimeout) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let mut all = self.empty();
        all.push(self.0);
        Ok(all)
    }
}

/// Shoonya's calls that belong to the login.
pub struct Calls {
    home: String,
    web: ureq::Agent,
}
impl Calls {
    // The library would rather have its bigger set of ciphers, which needs more tools to build.
    #[allow(deprecated)]
    pub fn new(home: &str, door: Option<SocketAddr>) -> Self {
        let tls = ureq::tls::TlsConfig::builder()
            .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .build();
        let web = ureq::Agent::config_builder()
            .tls_config(tls)
            .timeout_global(Some(Duration::from_secs(20)))
            .http_status_as_error(false)
            // The token must not follow to another address.
            .max_redirects(0);
        let web = match door {
            Some(d) => ureq::Agent::with_parts(web.proxy(None).build(), DefaultConnector::default(), Door(d)),
            None => web.build().into(),
        };
        Self { home: home.into(), web }
    }
    fn call(&self, what: &str, token: Option<&str>, data: &Value) -> Result<Value, Fail> {
        let mut r = self.web.post(format!("{}/NorenWClientAPI/{what}", self.home)).header("Content-Type", "text/plain");
        if let Some(t) = token {
            r = r.header("Authorization", format!("Bearer {t}"));
        }
        let away = || Fail::Net("Shoonya cannot be reached. Is the internet on?".into());
        let mut answer = r.send(format!("jData={data}")).map_err(|_| away())?;
        let status = answer.status().as_u16();
        let text = answer.body_mut().read_to_string().map_err(|_| away())?;
        let v: Value = serde_json::from_str(&text)
            .map_err(|_| Fail::Net(format!("Shoonya gave an answer that cannot be read ({status})")))?;
        match v["stat"].as_str() {
            Some("Ok") => Ok(v),
            _ => Err(Fail::Refused(v["emsg"].as_str().unwrap_or("Shoonya refused without a reason").into())),
        }
    }
    /// The one-time code becomes the token.
    pub fn token(&self, d: &Details, code: &str) -> Result<String, Fail> {
        let v =
            self.call("GenAcsTok", None, &json!({"code": code, "checksum": checksum(&d.client, &d.secret, code)}))?;
        // The two pages of the documentation use two names for it.
        let t = ["access_token", "susertoken"].iter().find_map(|n| v[*n].as_str().filter(|t| !t.is_empty()));
        t.map(String::from).ok_or_else(|| Fail::Refused("Shoonya's answer holds no token".into()))
    }
    /// Asks for one price (NIFTY 50) only to see whether the login still counts.
    pub fn check(&self, user: &str, token: &str) -> Result<(), Fail> {
        self.call("GetQuotes", Some(token), &json!({"uid": user, "exch": "NSE", "token": "26000"})).map(drop)
    }
    pub fn logout(&self, user: &str, token: &str) -> Result<(), Fail> {
        self.call("Logout", Some(token), &json!({"uid": user})).map(drop)
    }
}
fn ended(why: &str) -> bool {
    let w = why.to_lowercase();
    w.contains("session") && (w.contains("expired") || w.contains("invalid"))
}
/// Shoonya's words in the user's terms, where they are known.
pub fn plain(why: &str, d: &Details) -> String {
    let low = why.to_lowercase();
    let word = |w: &str| low.split(|c: char| !c.is_alphanumeric()).any(|p| p == w);
    if word("ip") {
        return "Shoonya does not know the IP address of this internet line. Add it on their page API Key Generation"
            .into();
    }
    // The page answers this with a window called Unblock User.
    if low.contains("unblock user") || low.contains("user blocked") {
        return "Shoonya has blocked this account after wrong logins. Unblock it on their website, then choose Log in now"
            .into();
    }
    if low.contains("change password") || low.contains("password expired") {
        return "Shoonya wants a new password. Change it on their website, then write it into .env".into();
    }
    if low.contains("not enabled") && word("api") {
        return "API access is not switched on for this Shoonya account".into();
    }
    if low.contains("otp") {
        return format!("{}. Check the TOTP key and this PC's clock", said(why, d));
    }
    said(why, d)
}
/// Shoonya's own words, short and without any detail of the login.
fn said(why: &str, d: &Details) -> String {
    let mut t: String = why.split_whitespace().collect::<Vec<_>>().join(" ");
    for s in [&d.password, &d.totp, &d.secret] {
        if s.len() >= 3 {
            t = t.replace(s.as_str(), "***");
        }
    }
    format!("Shoonya says: {}", t.chars().take(110).collect::<String>().trim_end_matches('.'))
}

pub struct Worker {
    pub dir: PathBuf,
    pub home: String,
    calls: Calls,
    line: Option<Tunnel>,
    kept: Kept,
    d: Details,
    /// When `.env` was saved last.
    seen: Option<SystemTime>,
    said: Option<Status>,
    tell: Sender<Status>,
    /// The six digits' half minute used last.
    used: u64,
    /// When to log in, and when to look whether the login still counts.
    next: Option<Instant>,
    look: Option<Instant>,
    /// Failed tries without internet in a row.
    fails: u32,
    /// The question whether the login counts gave a wrong answer once.
    blind: bool,
}
impl Worker {
    pub fn new(dir: PathBuf, home: &str, tell: Sender<Status>) -> Self {
        let kept = Kept::load(&dir.join("Ratio-login.dat"));
        let calls = Calls::new(home, None);
        let (seen, d) = (env::saved(&dir), env::load(&dir));
        Self {
            dir,
            home: home.into(),
            calls,
            line: None,
            kept,
            d,
            seen,
            said: None,
            tell,
            used: 0,
            next: None,
            look: None,
            fails: 0,
            blind: false,
        }
    }
    /// Breaks the line, for the tests; true if there was one that stood.
    #[cfg(test)]
    pub fn cut(&mut self) -> bool {
        self.line.as_mut().is_some_and(|l| {
            let stood = l.alive();
            l.cut();
            stood
        })
    }
    fn say(&mut self, s: Status) {
        if self.said.as_ref() != Some(&s) {
            self.said = Some(s.clone());
            let _ = self.tell.send_blocking(s);
        }
    }
    fn empty(&mut self, w: String) {
        let none = self.seen.is_none();
        self.say(Status::Empty(if none {
            "Click Shoonya, then Login details, and fill in the form".into()
        } else {
            w
        }));
    }
    fn keep(&self) {
        self.kept.save(&self.dir.join("Ratio-login.dat"));
    }
    fn mark(&self) -> String {
        let d = &self.d;
        let mut t = [&d.client, &d.secret, &d.user, &d.password, &d.totp].map(String::as_str).join("\n");
        // Another way there may bring another answer.
        if !d.vps.is_empty() {
            t = format!("{t}\n{}", d.vps);
        }
        hex(&Sha256::digest(t))
    }

    /// Makes sure the way to Shoonya stands. With a VPS in `.env` nothing ever goes the straight way.
    fn way(&mut self) -> Result<(), Fail> {
        if self.d.vps.is_empty() {
            if self.line.take().is_some() {
                self.calls = Calls::new(&self.home, None);
            }
            return Ok(());
        }
        if !self.line.as_mut().is_some_and(Tunnel::alive) {
            self.line = None;
            let line = Tunnel::open(&self.dir, &self.d, &page::target(&self.home))?;
            self.calls = Calls::new(&self.home, Some(line.door));
            self.line = Some(line);
        }
        Ok(())
    }
    /// Puts the VPS's own reason in the place of "cannot be reached", if it gave one.
    fn or_line(&self, f: Fail) -> Fail {
        match (&f, self.line.as_ref().and_then(Tunnel::refuses)) {
            (Fail::Net(_), Some(l)) => l,
            _ => f,
        }
    }
    /// At the start: use the kept token if it still counts, else log in.
    pub fn begin(&mut self) {
        if self.rests() {
            return;
        }
        if let Some(w) = self.d.wrong(true) {
            return self.empty(w);
        }
        if self.kept.live(&self.d) {
            self.say(Status::Busy);
            return self.look(false);
        }
        self.by_itself();
    }
    fn on(&mut self) {
        self.fails = 0;
        let left = (self.kept.made + LIFE).saturating_sub(now());
        self.next = Some(Instant::now() + Duration::from_secs(left));
        self.look = Some(Instant::now() + Duration::from_secs(600));
        let by = if self.d.vps.is_empty() { "" } else { " through the VPS" };
        self.say(Status::On(format!("{}{by}", self.kept.user)));
    }
    /// Asks whether the login still counts. `fresh`: it was made just now.
    fn look(&mut self, fresh: bool) {
        let r = self.way().and_then(|()| self.calls.check(&self.kept.user, &self.kept.token));
        match r.map_err(|f| self.or_line(f)) {
            Err(Fail::Page(w)) => {
                (self.next, self.look) = (None, None);
                self.say(Status::Bad(w));
            }
            Err(Fail::Refused(w)) if ended(&w) => {
                // A token made just now cannot be old: then the question is no use, and only the clock counts.
                self.blind |= fresh;
                if self.blind {
                    return self.on();
                }
                self.kept.token.clear();
                self.keep();
                self.by_itself();
            }
            Err(Fail::Refused(w)) if plain(&w, &self.d) != said(&w, &self.d) => {
                (self.next, self.look) = (None, None);
                let w = plain(&w, &self.d);
                self.say(Status::Bad(w));
            }
            Err(Fail::Net(w)) if !fresh => {
                self.look = Some(Instant::now() + Duration::from_secs(30));
                self.say(Status::Away(w));
            }
            _ => self.on(),
        }
    }
    /// Logs in unless these same details were refused before.
    /// With a data feed the prices come from there, and that one is logged in already: Ratio then logs in only when
    /// told to, so that the two do not get in each other's way.
    fn rests(&mut self) -> bool {
        let rest = !crate::feed::address(&self.dir).is_empty();
        if rest {
            (self.next, self.look) = (None, None);
            self.say(Status::Off);
        }
        rest
    }
    fn by_itself(&mut self) {
        if self.rests() {
            return;
        }
        if let Some(w) = self.d.wrong(false) {
            (self.next, self.look) = (None, None);
            return self.empty(w);
        }
        if self.kept.refused == self.mark() {
            (self.next, self.look) = (None, None);
            return self
                .say(Status::Bad("Shoonya refused these details before. Correct .env, or choose Log in now".into()));
        }
        self.login(false);
    }
    pub fn login(&mut self, by_hand: bool) {
        (self.next, self.look) = (None, None);
        if let Some(w) = self.d.wrong(by_hand) {
            return self.empty(w);
        }
        self.say(Status::Busy);
        let key = base32(&self.d.totp).unwrap_or_default();
        let mut used = self.used;
        // Digits that are not used up, with at least 5 seconds to go.
        let mut otp = || {
            while now() / 30 == used || now() % 30 > 24 {
                std::thread::sleep(Duration::from_millis(200));
            }
            used = now() / 30;
            digits(&key, used)
        };
        let way = self.way();
        let door = self.line.as_ref().map(|l| l.door);
        let code = way.and_then(|()| page::code(&self.home, door, &self.d, by_hand, &mut otp));
        self.used = used;
        match code.and_then(|c| self.calls.token(&self.d, &c)).map_err(|f| self.or_line(f)) {
            Ok(token) => {
                self.kept = Kept {
                    token,
                    user: self.d.user.clone(),
                    client: self.d.client.clone(),
                    made: now(),
                    refused: String::new(),
                };
                self.keep();
                self.look(true);
            }
            Err(Fail::Net(w)) => {
                // After half a minute, then less and less often, at least every five minutes.
                self.fails += 1;
                let wait = 30 * 2u64.pow(self.fails.min(5) - 1);
                self.next = Some(Instant::now() + Duration::from_secs(wait.min(300)));
                self.say(Status::Away(w));
            }
            Err(Fail::Refused(w)) => {
                if !by_hand {
                    self.kept.refused = self.mark();
                    self.keep();
                }
                let w = plain(&w, &self.d);
                self.say(Status::Bad(w));
            }
            Err(Fail::Page(w)) => self.say(Status::Bad(w)),
            Err(Fail::Shut) => self.say(Status::Off),
        }
    }
    pub fn logout(&mut self) {
        (self.next, self.look) = (None, None);
        let (user, token) = (self.kept.user.clone(), std::mem::take(&mut self.kept.token));
        self.keep();
        let done = if token.is_empty() { Ok(()) } else { self.way().and_then(|()| self.calls.logout(&user, &token)) };
        self.say(match done {
            Err(Fail::Net(_) | Fail::Page(_)) => Status::Bad("Logged out here, but Shoonya could not be told".into()),
            _ => Status::Off,
        });
    }
    /// What is due: a changed `.env`, a new login, a look whether the login still counts.
    pub fn tick(&mut self) {
        let seen = env::saved(&self.dir);
        if seen != self.seen {
            self.seen = seen;
            let d = env::load(&self.dir);
            if d != self.d || matches!(self.said, Some(Status::Empty(_))) {
                if (&d.vps, &d.key) != (&self.d.vps, &self.d.key) {
                    self.line = None;
                    self.calls = Calls::new(&self.home, None);
                }
                self.d = d;
                self.fails = 0;
                // A running login stays if it is the same user.
                if !(matches!(self.said, Some(Status::On(_))) && self.kept.live(&self.d)) {
                    return self.by_itself();
                }
                // The same login on another way: look whether it still works there.
                self.look = Some(Instant::now());
            }
        }
        // A broken line is made again at once.
        if matches!(self.said, Some(Status::On(_))) && self.line.as_mut().is_some_and(|l| !l.alive()) {
            return self.look(false);
        }
        let now = Instant::now();
        if self.next.is_some_and(|t| t <= now) {
            return self.by_itself();
        }
        if self.look.is_some_and(|t| t <= now) {
            self.look(false);
        }
    }
}

/// Starts the thread. `None` for the address is Shoonya itself.
pub fn start(dir: PathBuf, home: Option<String>, tell: Sender<Status>) -> mpsc::Sender<Ask> {
    let (ask, asked) = mpsc::channel();
    std::thread::spawn(move || {
        let mut w = Worker::new(dir, home.as_deref().unwrap_or(SHOONYA), tell);
        w.begin();
        loop {
            match asked.recv_timeout(Duration::from_secs(2)) {
                Ok(Ask::Login) => w.login(false),
                Ok(Ask::ByHand) => w.login(true),
                Ok(Ask::Logout) => w.logout(),
                Err(mpsc::RecvTimeoutError::Timeout) => w.tick(),
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
        }
    });
    ask
}
