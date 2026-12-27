//! Checks of the login against a pretended Shoonya on this PC. Nothing here reaches the real one, and all details are
//! made up.
use crate::{
    env::{self, Details},
    login::{Kept, Status, Worker, base32, checksum, digits, plain},
    page::code_in,
    tunnel::{self, Vps},
};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const KEY: &str = "JBSWY3DPEHPK3PXPJBSWY3DPEHPK3PXP";
const PASSWORD: &str = "Made#up \"1\\' é";
const SECRET: &str = "made-up-secret";

/// What the pretended Shoonya has seen and still allows.
#[derive(Default)]
struct Seen {
    logins: Vec<String>,
    codes: Vec<String>,
    tokens: Vec<String>,
    paths: Vec<String>,
    /// Every token is called old.
    strict: bool,
}
struct Fake {
    home: String,
    seen: Arc<Mutex<Seen>>,
}
impl Fake {
    fn start(port: u16) -> Self {
        let l = TcpListener::bind(("127.0.0.1", port)).unwrap();
        let home = format!("http://{}", l.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Seen::default()));
        let s = seen.clone();
        std::thread::spawn(move || {
            for c in l.incoming().flatten() {
                let s = s.clone();
                std::thread::spawn(move || drop(answer(c, &s)));
            }
        });
        Self { home, seen }
    }
    fn count(&self) -> usize {
        self.seen.lock().unwrap().logins.len()
    }
}
/// The page: its boxes keep what the `input` event brings, as the real ones do, and the user ID turns to capitals.
const PAGE: &str = r#"<!doctype html><meta charset=utf-8><title>Login</title><body><div id=app>Please wait</div><script>
const user=new URLSearchParams(location.search).get('route_to')||'';
setTimeout(()=>{
  if(user==='NEWPAGE'){app.innerHTML='<p>Welcome to our new page</p>';return}
  app.innerHTML='<p>USER ID *</p><input id=lgnusrid><p>PASSWORD *</p><input id=lgnpwd type=password><p>OTP/TOTP *</p><input id=lgnotp type=password maxlength=10><button class=lgnBtnClss>LOGIN</button><p>Forgot Password?</p><p id=say></p>'
    +(user==='PICTURE'?'<div class=g-captcha>I am no robot</div>':'');
  const m={};
  for(const i of ['lgnusrid','lgnpwd','lgnotp']){const e=document.getElementById(i);
    e.addEventListener('input',()=>{if(i==='lgnusrid')e.value=e.value.toUpperCase();m[i]=e.value})}
  document.querySelector('button').onclick=async()=>{
    say.textContent='';
    const r=await(await fetch('/try',{method:'POST',body:JSON.stringify(m)})).json();
    if(!r.code){say.textContent=r.emsg;return}
    if(user==='FETCH1')await fetch('/OAuthlogin/done?x=1&code='+encodeURIComponent(r.code));
    else location.href=(user==='HOME1'?'':'http://localhost:'+location.port)+'/back?code='+encodeURIComponent(r.code)+'&state=1';
  };
},400);
</script>"#;

fn answer(mut c: TcpStream, seen: &Mutex<Seen>) -> std::io::Result<()> {
    let mut b = vec![];
    let mut part = [0; 4096];
    let (head, body) = loop {
        let n = c.read(&mut part)?;
        b.extend_from_slice(&part[..n]);
        if let Some(i) = b.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&b[..i]).to_string();
            let line = |n: &str| {
                head.lines()
                    .find_map(|l| l.split_once(": ").filter(|l| l.0.eq_ignore_ascii_case(n)).map(|l| l.1.to_string()))
            };
            let long: usize = line("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
            if b.len() >= i + 4 + long {
                let bearer = line("authorization").unwrap_or_default();
                break (
                    (head.lines().next().unwrap_or_default().to_string(), bearer),
                    String::from_utf8_lossy(&b[i + 4..]).to_string(),
                );
            }
        }
        if n == 0 {
            return Ok(());
        }
    };
    let path = head.0.split(' ').nth(1).unwrap_or_default().to_string();
    let data: Value = serde_json::from_str(body.strip_prefix("jData=").unwrap_or(&body)).unwrap_or(Value::Null);
    let mut s = seen.lock().unwrap();
    s.paths.push(path.clone());
    let no = |t: &str| json!({"stat": "Not_Ok", "emsg": t});
    let live = head.1.strip_prefix("Bearer ").is_some_and(|t| s.tokens.iter().any(|k| k == t)) && !s.strict;
    let out = match path.split('?').next().unwrap_or_default() {
        "/OAuthlogin/investor-entry-level/login" => PAGE.to_string(),
        "/try" => {
            let user = data["lgnusrid"].as_str().unwrap_or_default().to_string();
            s.logins.push(user.clone());
            let step = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() / 30;
            let otp = data["lgnotp"].as_str().unwrap_or_default();
            let good = [step, step - 1].iter().any(|t| digits(&base32(KEY).unwrap(), *t) == otp);
            if data["lgnpwd"] != PASSWORD {
                no("Invalid Input : Wrong user id or password")
            } else if user == "SILENT" && s.logins.len() == 1 {
                no("")
            } else if user == "BLOCKED" {
                no("Unblock User")
            } else if user == "EXPIRED" {
                no("Change Password")
            } else if !good || user == "BADCODE" {
                no("Invalid Input : Invalid OTP")
            } else {
                let code = format!("c/{} +{}", user, s.logins.len());
                s.codes.push(code.clone());
                json!({"code": code})
            }
            .to_string()
        }
        "/NorenWClientAPI/GenAcsTok" => {
            let code = data["code"].as_str().unwrap_or_default().to_string();
            let known = s.codes.iter().position(|c| *c == code);
            let user = code.trim_start_matches("c/").split(' ').next().unwrap_or_default().to_string();
            let right = data["checksum"] == checksum(&format!("{user}_U"), SECRET, &code);
            match known.filter(|_| right) {
                None => no("Invalid Input : Invalid checksum"),
                Some(i) => {
                    s.codes.remove(i);
                    let t = format!("token-{}", s.logins.len());
                    s.tokens.push(t.clone());
                    json!({"stat": "Ok", "susertoken": t, "uid": user, "actid": user})
                }
            }
            .to_string()
        }
        "/NorenWClientAPI/GetQuotes" if data["uid"] == "NOIP" => no("Invalid IP address").to_string(),
        "/NorenWClientAPI/GetQuotes" if live => json!({"stat": "Ok", "lp": "26000.00"}).to_string(),
        "/NorenWClientAPI/Logout" if live => {
            s.tokens.clear();
            json!({"stat": "Ok"}).to_string()
        }
        p if p.starts_with("/NorenWClientAPI/") => no("Session Expired :  Invalid Session Key").to_string(),
        _ => "nothing".into(),
    };
    drop(s);
    let kind = if out.starts_with('{') { "application/json" } else { "text/html" };
    write!(
        c,
        "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}",
        out.len()
    )
}

/// A folder of its own for each test, gone afterwards.
struct Dir(PathBuf);
impl Dir {
    fn new(name: &str) -> Self {
        let d = std::env::temp_dir().join(format!("ratio-test-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        Self(d)
    }
    fn write(&self, user: &str, password: &str) {
        let t = format!(
            "\u{feff}# made up\r\nSHOONYA_CLIENT_ID={user}_U\r\nSHOONYA_API_SECRET = {SECRET}\r\n\r\nSHOONYA_USER_ID={}\r\n\
             SHOONYA_PASSWORD={password}\r\nSHOONYA_TOTP_SECRET=\"jbsw y3dp ehpk 3pxp jbsw y3dp ehpk 3pxp\"\r\n",
            user.to_lowercase()
        );
        std::fs::write(env::place(&self.0), t).unwrap();
        // Two savings within one tick of the clock would look the same.
        std::thread::sleep(Duration::from_millis(30));
    }
    fn worker(&self, home: &str) -> (Worker, async_channel::Receiver<Status>) {
        let (tell, news) = async_channel::unbounded();
        (Worker::new(self.0.clone(), home, tell), news)
    }
    fn kept(&self) -> Kept {
        Kept::load(&self.0.join("Ratio-login.dat"))
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn all(news: &async_channel::Receiver<Status>) -> Vec<Status> {
    std::iter::from_fn(|| news.try_recv().ok()).collect()
}
fn on(user: &str) -> Vec<Status> {
    vec![Status::Busy, Status::On(user.into())]
}

#[test]
fn login_numbers() {
    // The examples of RFC 6238 and RFC 4648.
    let key = b"12345678901234567890";
    for (t, want) in [
        (59, "287082"),
        (1111111109, "081804"),
        (1111111111, "050471"),
        (1234567890, "005924"),
        (20000000000, "353130"),
    ] {
        assert_eq!(digits(key, t / 30), want);
    }
    assert_eq!(base32("MZXW6YTBOI======").unwrap(), b"foobar");
    assert_eq!(base32("mzxw6").unwrap(), b"foo");
    assert_eq!(base32("12345"), None);
    assert_eq!(checksum("a", "b", "c"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    let c = |u: &str| code_in(u);
    assert_eq!(c("https://a.b/x?code=1%2F2%20z&d=3").as_deref(), Some("1/2 z"));
    assert_eq!(c("https://a.b/#/back?code=77").as_deref(), Some("77"));
    assert_eq!(c("https://a.b/login?api_key=code&zip_code=5"), None);
    assert_eq!(c("https://a.b/x?code="), None);
}
#[test]
fn login_details() {
    let d = Details::read(
        "\u{feff}#SHOONYA_USER_ID=NO\nexport SHOONYA_USER_ID= ab12 \nSHOONYA_PASSWORD='a=b#c'\nSHOONYA_CLIENT_ID=\"AB12_U\"\r\nOTHER=1\nSHOONYA_API_SECRET=x\"y\n",
    );
    assert!(
        d.user == "AB12" && d.password == "a=b#c" && d.client == "AB12_U" && d.secret == "x\"y" && d.totp.is_empty()
    );
    assert_eq!(d.wrong(false).unwrap(), "Still empty in .env: TOTP key");
    assert_eq!(d.wrong(true), None);
    let six = Details { totp: "123456".into(), ..d.clone() };
    assert!(six.wrong(false).unwrap().contains("not a 6-digit code"));
    let odd = Details { client: "a&b=c".into(), ..d.clone() };
    assert!(odd.wrong(true).unwrap().contains("only letters"));
    let d = Details { password: "geheim".into(), ..d };
    assert_eq!(plain("Bad:  geheim\nword.", &d), "Shoonya says: Bad: *** word");
    assert!(plain("Invalid IP", &d).contains("IP address"));
    assert!(!plain("Zip and tips", &d).contains("IP address"));
    assert!(plain("User Not enabled on : API", &d).contains("API access"));
}
#[test]
fn vps_words() {
    let v = |s: &str| Vps::read(s).map(|v| (v.user, v.host, v.port));
    assert_eq!(v(" root@203.0.113.5 "), Some(("root".into(), "203.0.113.5".into(), 22)));
    assert_eq!(v("Admin.x@my-vps.example:2222"), Some(("Admin.x".into(), "my-vps.example".into(), 2222)));
    for bad in ["203.0.113.5", "a@", "@b", "-oX=1@h", "a@-h", "a b@h", "a@h:0", "a@h:x", "a@h;b", "a@h/x", "a@$(x)"] {
        assert_eq!(v(bad), None, "{bad}");
    }
    let d = Details {
        client: "A".into(),
        secret: "B".into(),
        user: "C".into(),
        vps: "1.2.3.4".into(),
        ..Details::default()
    };
    assert!(d.wrong(true).unwrap().contains("name@address"));
    // The user's file keeps every letter, and gets the lines for the VPS once.
    let dir = Dir::new("lines");
    let old = "SHOONYA_USER_ID=x\r\nSHOONYA_PASSWORD=a=b #c";
    std::fs::write(env::place(&dir.0), old).unwrap();
    env::make(&dir.0).unwrap();
    env::make(&dir.0).unwrap();
    let new = std::fs::read_to_string(env::place(&dir.0)).unwrap();
    assert!(new.starts_with(&format!("{old}\r\n")) && new.matches("SHOONYA_VPS=").count() == 1);
    assert!(env::load(&dir.0).password == "a=b #c" && env::load(&dir.0).vps.is_empty());
    // The key is made once; the sheet holds its public half only.
    let k = tunnel::public_key(&dir.0).unwrap();
    assert!(k.starts_with("ssh-ed25519 AAAA") && tunnel::public_key(&dir.0).unwrap() == k);
    let sheet = tunnel::sheet(&k);
    assert!(sheet.matches(&k).count() == 2 && !sheet.contains("PRIVATE"));
    assert_eq!(sheet.matches("restrict,port-forwarding,permitopen=\"api.shoonya.com:443\"").count(), 2);
}
/// These need the pretended VPS (a small SSH server) at port 47622.
#[test]
#[ignore]
fn vps_all_the_way() {
    let (f, dir) = (Fake::start(0), Dir::new("the way"));
    let to = |user: &str, port: u16| {
        dir.write("GOOD1", PASSWORD);
        let mut t = std::fs::read_to_string(env::place(&dir.0)).unwrap();
        t += &format!("SHOONYA_VPS={user}@127.0.0.1:{port}\r\n");
        std::fs::write(env::place(&dir.0), t).unwrap();
        std::thread::sleep(Duration::from_millis(30));
    };
    let on = || vec![Status::Busy, Status::On("GOOD1 through the VPS".into())];
    to("ratio", 47622);
    let (mut w, news) = dir.worker(&f.home);
    w.begin();
    assert!(matches!(&all(&news)[..], [Status::Busy, Status::Bad(t)] if t.contains("Set up the VPS")));
    tunnel::public_key(&dir.0).unwrap();
    // A name the VPS does not know, one it passes nothing on for, and a VPS that is off: Shoonya hears nothing.
    for (user, port, words) in [("denied", 47622, "did not let"), ("nopass", 47622, "does not pass"), ("ratio", 9, "")]
    {
        to(user, port);
        w.tick();
        let said = all(&news);
        assert!(
            matches!(said.last(), Some(Status::Bad(t) | Status::Away(t)) if t.contains(words) && t.contains("VPS")),
            "{said:?}"
        );
    }
    assert!(f.seen.lock().unwrap().paths.is_empty());
    to("ratio", 47622);
    w.tick();
    assert_eq!((all(&news), f.count()), (on(), 1));
    // A broken line is made again without a new login.
    w.cut();
    w.tick();
    assert_eq!((all(&news), f.count(), w.cut()), (vec![], 1, true));
    w.logout();
    assert_eq!(all(&news), [Status::Off]);
}
/// Shoonya's real address through the pretended VPS: a refused call, and the page as far as its boxes. Nothing is sent.
#[test]
#[ignore]
fn vps_real_address() {
    let dir = Dir::new("real way");
    tunnel::public_key(&dir.0).unwrap();
    let d = Details {
        client: "AB1234_U".into(),
        user: "AB1234".into(),
        vps: "ratio@127.0.0.1:47622".into(),
        ..Details::default()
    };
    let line = tunnel::Tunnel::open(&dir.0, &d, "api.shoonya.com:443").map_err(|_| "no line").unwrap();
    let time = |c: &crate::login::Calls| {
        let mut t: Vec<f64> = (0..9)
            .map(|_| {
                let from = Instant::now();
                assert!(matches!(c.check("AB1234", "none"), Err(crate::login::Fail::Refused(_))));
                from.elapsed().as_secs_f64() * 1000.
            })
            .collect();
        t.sort_by(f64::total_cmp);
        t[4]
    };
    let (a, b) = (
        crate::login::Calls::new(crate::login::SHOONYA, None),
        crate::login::Calls::new(crate::login::SHOONYA, Some(line.door)),
    );
    println!("one call: straight {:.1} ms, through the line {:.1} ms", time(&a), time(&b));
    let found = std::cell::Cell::new(false);
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        crate::page::code(crate::login::SHOONYA, Some(line.door), &d, false, &mut || {
            found.set(true);
            std::panic::resume_unwind(Box::new(()))
        })
    }));
    assert!(found.get(), "{:?}", r.ok());
}
#[test]
fn login_file_is_for_one_user() {
    let dir = Dir::new("lock");
    dir.write("GOOD1", PASSWORD);
    let file = env::place(&dir.0);
    env::lock(&file).unwrap();
    let o = std::process::Command::new("icacls").arg(&file).output().unwrap();
    let text = String::from_utf8_lossy(&o.stdout).to_string();
    let rights = text.lines().filter(|l| l.contains(":(")).count();
    assert_eq!(rights, 2, "{text}");
    assert!(!text.contains("Users:") && !text.contains("Everyone"), "{text}");
    // A file that is there is not written over.
    env::make(&dir.0).unwrap();
    // The app and Notepad can still read and write it.
    assert!(env::load(&dir.0).password == PASSWORD);
    dir.write("GOOD1", "other");
    assert!(env::load(&dir.0).password == "other");
}

#[test]
fn login_all_the_way() {
    let (f, dir) = (Fake::start(0), Dir::new("way"));
    let (mut w, news) = dir.worker(&f.home);
    w.begin();
    assert!(matches!(&all(&news)[..], [Status::Empty(t)] if t.contains("fill in the form")));
    // The empty form says what is missing.
    env::make(&dir.0).unwrap();
    w.tick();
    assert!(
        matches!(&all(&news)[..], [Status::Empty(t)] if t.ends_with("Client ID, Secret Code, User ID, Password, TOTP key"))
    );
    // Saving the file is enough.
    dir.write("GOOD1", PASSWORD);
    w.tick();
    assert_eq!(all(&news), on("GOOD1"));
    assert_eq!(f.count(), 1);
    // The code stayed in the app: the other address it was sent to was never asked for it.
    assert!(!f.seen.lock().unwrap().paths.iter().any(|p| p.starts_with("/back")));
    // The kept token cannot be read from the file.
    assert_eq!(dir.kept().token, "token-1");
    let raw = std::fs::read(dir.0.join("Ratio-login.dat")).unwrap();
    assert!(!raw.windows(7).any(|w| w == b"token-1") && !raw.windows(5).any(|w| w == b"GOOD1"));

    // The next start needs no new login.
    let (mut w, news) = dir.worker(&f.home);
    w.begin();
    assert_eq!((all(&news), f.count()), (on("GOOD1"), 1));
    // After 24 hours, or when Shoonya has ended it, it does.
    let mut old = dir.kept();
    old.made -= 24 * 3600;
    old.save(&dir.0.join("Ratio-login.dat"));
    let (mut w, news) = dir.worker(&f.home);
    w.begin();
    assert_eq!((all(&news), f.count()), (on("GOOD1"), 2));
    f.seen.lock().unwrap().tokens.clear();
    let (mut w, news) = dir.worker(&f.home);
    w.begin();
    assert_eq!((all(&news), f.count()), (on("GOOD1"), 3));
    // Logging out ends it at Shoonya and here, and it stays out.
    w.logout();
    w.tick();
    assert_eq!((all(&news), f.count()), (vec![Status::Off], 3));
    assert!(f.seen.lock().unwrap().tokens.is_empty() && dir.kept().token.is_empty());
}
#[test]
fn login_refused_only_once() {
    let (f, dir) = (Fake::start(0), Dir::new("no"));
    dir.write("GOOD1", "wrong one");
    let (mut w, news) = dir.worker(&f.home);
    w.begin();
    let said = all(&news);
    assert!(matches!(&said[..], [Status::Busy, Status::Bad(t)] if t.contains("Wrong user id or password")), "{said:?}");
    w.tick();
    // Not at the next start either, as that could lock the account.
    let (mut w, news) = dir.worker(&f.home);
    w.begin();
    w.tick();
    assert!(matches!(&all(&news)[..], [Status::Bad(t)] if t.contains("before")));
    assert_eq!(f.count(), 1);
    // A corrected file is tried at once.
    dir.write("GOOD1", PASSWORD);
    w.tick();
    assert_eq!((all(&news), f.count()), (on("GOOD1"), 2));
}
#[test]
fn login_without_an_answer() {
    // Silence is the one case for a second try.
    let (f, dir) = (Fake::start(0), Dir::new("late"));
    dir.write("SILENT", PASSWORD);
    let (mut w, news) = dir.worker(&f.home);
    w.begin();
    assert_eq!((all(&news), f.count()), (on("SILENT"), 2));
}
#[test]
fn login_never_adds_to_a_block() {
    for (user, words) in
        [("BADCODE", "this PC's clock"), ("BLOCKED", "blocked this account"), ("EXPIRED", "new password")]
    {
        let (f, dir) = (Fake::start(0), Dir::new(user));
        dir.write(user, PASSWORD);
        let (mut w, news) = dir.worker(&f.home);
        w.begin();
        w.tick();
        let said = all(&news);
        assert!(matches!(&said[..], [Status::Busy, Status::Bad(t)] if t.contains(words)), "{said:?}");
        assert_eq!(f.count(), 1);
    }
}
#[test]
fn login_other_ways() {
    // The answer as a call of the page instead of a new address.
    let (f, dir) = (Fake::start(0), Dir::new("fetch"));
    dir.write("FETCH1", PASSWORD);
    let (mut w, news) = dir.worker(&f.home);
    w.begin();
    assert_eq!((all(&news), f.count()), (on("FETCH1"), 1));
    // The answer at Shoonya's own address.
    dir.write("HOME1", PASSWORD);
    let (mut w, news) = dir.worker(&f.home);
    w.begin();
    assert_eq!((all(&news), f.count()), (on("HOME1"), 2));
    // Every token is called old, even a new one: no endless logins.
    f.seen.lock().unwrap().strict = true;
    let (mut w, news) = dir.worker(&f.home);
    w.begin();
    assert_eq!((all(&news), f.count()), (on("HOME1"), 3));
    // A picture check is left to the user.
    dir.write("PICTURE", PASSWORD);
    let (mut w, news) = dir.worker(&f.home);
    w.begin();
    assert!(matches!(&all(&news)[..], [Status::Busy, Status::Bad(t)] if t.contains("picture check")));
    // The internet line is not registered.
    dir.write("NOIP", PASSWORD);
    let (mut w, news) = dir.worker(&f.home);
    w.begin();
    assert!(matches!(&all(&news)[..], [Status::Busy, Status::Bad(t)] if t.contains("IP address")));
}
#[test]
fn login_new_page_or_none() {
    let (f, dir) = (Fake::start(0), Dir::new("page"));
    // No one answers at this address.
    dir.write("GOOD1", PASSWORD);
    let (mut w, news) = dir.worker("http://127.0.0.1:9");
    w.begin();
    let said = all(&news);
    assert!(matches!(&said[..], [Status::Busy, Status::Away(_)]), "{said:?}");
    dir.write("NEWPAGE", PASSWORD);
    let (mut w, news) = dir.worker(&f.home);
    w.begin();
    assert!(matches!(&all(&news)[..], [Status::Busy, Status::Bad(t)] if t.contains("by hand")));
    assert_eq!(f.count(), 0);
}
/// For a look at the app itself: stays for RATIO_FAKE seconds at port 47611.
#[test]
#[ignore]
fn fake_shoonya_stays() {
    let _f = Fake::start(47611);
    let long = std::env::var("RATIO_FAKE").ok().and_then(|v| v.parse().ok()).unwrap_or(60);
    let end = Instant::now() + Duration::from_secs(long);
    while Instant::now() < end {
        std::thread::sleep(Duration::from_millis(200));
    }
}
/// Opens Shoonya's real page as far as its three boxes, with the example ID of their documentation. Nothing is typed
/// or sent. To be run when the login stops working: it tells whether their page has changed.
#[test]
#[ignore]
fn real_page_is_as_before() {
    let d = Details { client: "AB1234_U".into(), user: "AB1234".into(), ..Details::default() };
    let found = std::cell::Cell::new(false);
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        crate::page::code(crate::login::SHOONYA, None, &d, false, &mut || {
            found.set(true);
            // Stops before anything is filled in.
            std::panic::resume_unwind(Box::new(()))
        })
    }));
    assert!(found.get(), "{:?}", r.ok());
}
/// One call to the real address without a login: it must be refused, not unreachable.
#[test]
#[ignore]
fn real_address_answers() {
    let r = crate::login::Calls::new(crate::login::SHOONYA, None).check("AB1234", "none");
    println!("{r:?}");
    assert!(matches!(r, Err(crate::login::Fail::Refused(_))), "{r:?}");
}
/// How long small messages take through the line alone: an answer to a question, and a stream like that of live prices.
#[test]
#[ignore]
fn vps_line_speed() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let to = l.local_addr().unwrap();
    let zero = Instant::now();
    std::thread::spawn(move || {
        for mut c in l.incoming().flatten() {
            std::thread::spawn(move || {
                let _ = c.set_nodelay(true);
                let mut b = [0; 300];
                while c.read_exact(&mut b).is_ok() {
                    if b[0] == 1 {
                        // A price every 3 ms, each with the time it left.
                        for _ in 0..500 {
                            b[..8].copy_from_slice(&(zero.elapsed().as_micros() as u64).to_be_bytes());
                            let _ = c.write_all(&b);
                            std::thread::sleep(Duration::from_millis(3));
                        }
                    } else {
                        let _ = c.write_all(&b);
                    }
                }
            });
        }
    });
    let dir = Dir::new("speed");
    tunnel::public_key(&dir.0).unwrap();
    let d = Details { vps: "ratio@127.0.0.1:47622".into(), ..Details::default() };
    let line = tunnel::Tunnel::open(&dir.0, &d, &to.to_string()).map_err(|_| "no line").unwrap();
    for (name, at) in [("straight", to), ("through the line", line.door)] {
        let mut c = TcpStream::connect(at).unwrap();
        tunnel::quick(&c);
        let mut b = [0; 300];
        let sorted = |mut t: Vec<f64>| {
            t.sort_by(f64::total_cmp);
            (t[t.len() / 2], t[t.len() * 95 / 100])
        };
        let ask = |c: &mut TcpStream, b: &mut [u8; 300], parts: bool| {
            let from = Instant::now();
            if parts {
                c.write_all(&b[..200]).unwrap();
                c.write_all(&b[200..]).unwrap();
            } else {
                c.write_all(&b[..]).unwrap();
            }
            c.read_exact(b).unwrap();
            from.elapsed().as_secs_f64() * 1000.
        };
        let one = sorted((0..60).map(|_| ask(&mut c, &mut b, false)).collect());
        let two = sorted((0..60).map(|_| ask(&mut c, &mut b, true)).collect());
        b[0] = 1;
        c.write_all(&b).unwrap();
        let lag = (0..500).map(|_| {
            c.read_exact(&mut b).unwrap();
            (zero.elapsed().as_micros() as f64 - u64::from_be_bytes(b[..8].try_into().unwrap()) as f64) / 1000.
        });
        println!(
            "{name}: answer {one:.2?}, asked in two parts {two:.2?}, prices {:.2?} ms (middle, 95 of 100)",
            sorted(lag.collect())
        );
    }
}
