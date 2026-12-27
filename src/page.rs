//! Shoonya's own login page in a window that is not shown, with the web view that is part of Windows. It fills the
//! page's three boxes and waits for the one-time code, as Shoonya's "Python Authentication" page describes. By hand
//! the same window is shown and the user fills it.
use crate::{env::Details, login::Fail};
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    net::SocketAddr,
    path::PathBuf,
    rc::Rc,
    sync::atomic::{AtomicU32, Ordering},
    time::{Duration, Instant},
};
use webview2_com::{
    CoreWebView2EnvironmentOptions, CreateCoreWebView2ControllerCompletedHandler,
    CreateCoreWebView2EnvironmentCompletedHandler, ExecuteScriptCompletedHandler, Microsoft::Web::WebView2::Win32::*,
    NavigationCompletedEventHandler, NavigationStartingEventHandler, NewWindowRequestedEventHandler,
    SourceChangedEventHandler, WebResourceRequestedEventHandler, take_pwstr,
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        System::{
            Com::{COINIT_APARTMENTTHREADED, CoInitializeEx},
            LibraryLoader::GetModuleHandleW,
        },
        UI::WindowsAndMessaging::*,
    },
    core::{HSTRING, Interface, PCWSTR, PWSTR, w},
};

thread_local! {
    /// The user closed the window.
    static SHUT: Cell<bool> = const { Cell::new(false) };
}
unsafe extern "system" fn window_job(h: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    if m == WM_CLOSE {
        SHUT.set(true);
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(h, m, a, b) }
}

type Shared<T> = Rc<RefCell<Option<T>>>;

/// Lets Windows deliver what has arrived until `done` gives something or the time is over.
fn pump<T>(time: Duration, mut done: impl FnMut() -> Option<T>) -> Option<T> {
    let end = Instant::now() + time;
    loop {
        unsafe {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
        if let Some(t) = done() {
            return Some(t);
        }
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return None;
        }
        let ms = left.as_millis().clamp(1, 30) as u32;
        unsafe { MsgWaitForMultipleObjectsEx(None, ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
    }
}

/// The value of `code` in an address, if it has one.
pub fn code_in(url: &str) -> Option<String> {
    let (_, tail) = url.split_once(['?', '#'])?;
    let part = tail.split(['&', '?', '#']).find_map(|p| p.strip_prefix("code="))?;
    let mut out = vec![];
    let b = part.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| part.get(i + 1..i + 3)).flatten().and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8(out).ok().filter(|c| !c.is_empty())
}
/// Scheme, host and port of an address.
fn origin(url: &str) -> &str {
    let from = url.find("://").map_or(0, |i| i + 3);
    url[from..].find(['/', '?', '#']).map_or(url, |i| &url[..from + i])
}

/// Host and port of an address.
pub fn target(home: &str) -> String {
    let host = origin(home).rsplit("//").next().unwrap_or_default();
    if host.contains(':') { host.into() } else { format!("{host}:443") }
}

/// Everything that has to be closed again, whatever happens.
struct Web {
    window: HWND,
    control: Option<ICoreWebView2Controller>,
    folder: PathBuf,
}
impl Drop for Web {
    fn drop(&mut self) {
        unsafe {
            if let Some(c) = self.control.take() {
                let _ = c.Close();
            }
            let _ = DestroyWindow(self.window);
        }
        // The web view lets go of its folder a moment later.
        let folder = self.folder.clone();
        pump(Duration::from_secs(5), || match std::fs::remove_dir_all(&folder) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => None,
            _ => Some(()),
        });
    }
}

struct Page {
    web: ICoreWebView2,
    /// Shoonya's address; nothing is filled in anywhere else.
    home: String,
}
impl Page {
    fn run(&self, script: &str) -> Value {
        let out: Shared<String> = Rc::default();
        let o = out.clone();
        let done = ExecuteScriptCompletedHandler::create(Box::new(move |r, text| {
            *o.borrow_mut() = Some(if r.is_ok() { text } else { String::new() });
            Ok(())
        }));
        if unsafe { self.web.ExecuteScript(&HSTRING::from(script), &done) }.is_err() {
            return Value::Null;
        }
        let text = pump(Duration::from_secs(10), || out.borrow_mut().take()).unwrap_or_default();
        serde_json::from_str(&text).unwrap_or(Value::Null)
    }
    /// Whether the boxes are there, a picture check, and the lines of text that can be seen.
    fn look(&self) -> Value {
        self.run(&format!(
            "(()=>{{{TOOLS}return {{ready:here({})&&!!boxes(),check:check(),lines:lines()}}}})()",
            json!(self.home)
        ))
    }
}
/// Small helpers for the page. Shoonya's boxes have names; should those go, only three boxes with the password in
/// the middle are taken for them.
const TOOLS: &str = r#"
const here=h=>location.origin===h;
const seen=e=>!!e&&e.getClientRects().length>0&&getComputedStyle(e).visibility!=='hidden';
const boxes=()=>{
  let b=['lgnusrid','lgnpwd','lgnotp'].map(i=>document.getElementById(i));
  if(!b.every(seen)){
    b=[...document.querySelectorAll('input:not([type=hidden]):not([type=checkbox]):not([type=radio])')].filter(seen);
    if(b.length!==3||b[1].type!=='password'||b[0].type==='password')return null;
  }
  return b.some(e=>e.disabled||e.readOnly)?null:b;
};
const button=()=>[...document.querySelectorAll('button,input[type=submit]')].find(b=>seen(b)&&!b.disabled&&/^log ?in$/i.test((b.innerText||b.value||'').trim()));
const check=()=>[...document.querySelectorAll('iframe[src*=captcha i],iframe[src*=challenges],[class*=captcha i],[id*=captcha i]')].some(seen);
const lines=()=>(document.body?document.body.innerText:'').split('\n').map(s=>s.trim()).filter(s=>s.length>3).slice(0,80);
const put=(e,v)=>{
  e.focus();
  Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(e,v);
  e.dispatchEvent(new Event('input',{bubbles:true}));
  e.dispatchEvent(new Event('change',{bubbles:true}));
};
"#;

/// Logs in on the page and gives the one-time code. `otp` gives the six digits, never the same ones twice.
/// With a `door` it goes through the line to the VPS.
pub fn code(
    home: &str,
    door: Option<SocketAddr>,
    d: &Details,
    by_hand: bool,
    otp: &mut dyn FnMut() -> String,
) -> Result<String, Fail> {
    let trouble = |e: windows::core::Error| Fail::Page(format!("The login page could not be opened: {}", e.message()));
    let text = |f: &dyn Fn(*mut PWSTR) -> windows::core::Result<()>| {
        let mut p = PWSTR::null();
        f(&mut p).map(|()| take_pwstr(p)).unwrap_or_default()
    };
    SHUT.set(false);
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let name = format!("ratio-login-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed));
    let folder = std::env::temp_dir().join(name);
    let (wide, tall) = (560, 760);
    let window = unsafe {
        // Said once for this thread; again it changes nothing.
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let app = GetModuleHandleW(None).map_err(trouble)?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_job),
            hInstance: app.into(),
            lpszClassName: w!("RatioLogin"),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: LoadIconW(Some(app.into()), PCWSTR(1 as _)).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&class);
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU;
        let mut r = RECT { left: 0, top: 0, right: wide, bottom: tall };
        let _ = AdjustWindowRect(&mut r, style, false);
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let x = (GetSystemMetrics(SM_CXSCREEN) - w) / 2;
        let y = ((GetSystemMetrics(SM_CYSCREEN) - h) / 2).max(0);
        let title = w!("Shoonya login");
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("RatioLogin"),
            title,
            style,
            x,
            y,
            w,
            h,
            None,
            None,
            Some(app.into()),
            None,
        )
        .map_err(trouble)?
    };
    let mut hold = Web { window, control: None, folder };

    let env: Shared<Option<ICoreWebView2Environment>> = Rc::default();
    let e = env.clone();
    let made = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |r, v| {
        *e.borrow_mut() = Some(v.filter(|_| r.is_ok()));
        Ok(())
    }));
    let options = CoreWebView2EnvironmentOptions::default();
    // The page can reach Shoonya and no other address: so the code, which Shoonya sends on to the address the user
    // has registered, stays on this PC. Cancelling that step is not enough, the web view asks for it all the same.
    let to = target(home);
    let host = to.split(':').next().unwrap_or_default();
    let rules = match door {
        Some(door) => format!("MAP {to} {door}, MAP * ~NOTFOUND"),
        None => format!("MAP * ~NOTFOUND, EXCLUDE {host}"),
    };
    unsafe {
        options.set_additional_browser_arguments(format!(
            "--host-resolver-rules=\"{rules}\"{}",
            if door.is_some() { " --no-proxy-server" } else { "" }
        ));
    }
    let options: ICoreWebView2EnvironmentOptions = options.into();
    let place = HSTRING::from(hold.folder.as_os_str());
    let wait = Duration::from_secs(30);
    let started = unsafe { CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &place, &options, &made) };
    let env = started.ok().and_then(|()| pump(wait, || env.borrow_mut().take()).flatten());
    let env = env.ok_or_else(|| Fail::Page("Windows' web view (Microsoft Edge WebView2) did not start".into()))?;

    let control: Shared<Option<ICoreWebView2Controller>> = Rc::default();
    let c = control.clone();
    let made = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |r, v| {
        *c.borrow_mut() = Some(v.filter(|_| r.is_ok()));
        Ok(())
    }));
    // Private: the page's cookies are gone with the window.
    let started = (|| unsafe {
        let env: ICoreWebView2Environment10 = env.cast()?;
        let o = env.CreateCoreWebView2ControllerOptions()?;
        o.SetIsInPrivateModeEnabled(true)?;
        env.CreateCoreWebView2ControllerWithOptions(window, &o, &made)
    })();
    let control = started.ok().and_then(|()| pump(wait, || control.borrow_mut().take()).flatten());
    let control = control.ok_or_else(|| Fail::Page("Windows' web view could not open a page".into()))?;
    hold.control = Some(control.clone());

    let found: Shared<String> = Rc::default();
    let broken: Shared<()> = Rc::default();
    // Before the login is sent no address is taken for the answer.
    let sent = Rc::new(Cell::new(by_hand));
    let web = unsafe { control.CoreWebView2() }.map_err(trouble)?;
    let watch = || {
        let (found, sent) = (found.clone(), sent.clone());
        move |url: &str| {
            let code = code_in(url).filter(|_| sent.get());
            let hit = code.is_some();
            if hit && found.borrow().is_none() {
                *found.borrow_mut() = code;
            }
            hit
        }
    };
    (|| unsafe {
        control.SetBounds(RECT { left: 0, top: 0, right: wide, bottom: tall })?;
        control.SetIsVisible(true)?;
        let set = web.Settings()?;
        set.SetAreDevToolsEnabled(false)?;
        set.SetIsStatusBarEnabled(false)?;
        if let Ok(s) = set.cast::<ICoreWebView2Settings4>() {
            s.SetIsGeneralAutofillEnabled(false)?;
            s.SetIsPasswordAutosaveEnabled(false)?;
        }
        let mut t = 0;
        let seen = watch();
        let go = NavigationStartingEventHandler::create(Box::new(move |_, a| {
            if let Some(a) = a
                && seen(&text(&|p| a.Uri(p)))
            {
                a.SetCancel(true)?;
            }
            Ok(())
        }));
        web.add_NavigationStarting(&go, &mut t)?;
        let seen = watch();
        let new = NewWindowRequestedEventHandler::create(Box::new(move |_, a| {
            if let Some(a) = a {
                seen(&text(&|p| a.Uri(p)));
                a.SetHandled(true)?;
            }
            Ok(())
        }));
        web.add_NewWindowRequested(&new, &mut t)?;
        let seen = watch();
        let moved = SourceChangedEventHandler::create(Box::new(move |w, _| {
            if let Some(w) = w {
                seen(&text(&|p| w.Source(p)));
            }
            Ok(())
        }));
        web.add_SourceChanged(&moved, &mut t)?;
        let seen = watch();
        let asked = WebResourceRequestedEventHandler::create(Box::new(move |_, a| {
            if let Some(a) = a {
                let r = a.Request()?;
                seen(&text(&|p| r.Uri(p)));
            }
            Ok(())
        }));
        web.AddWebResourceRequestedFilter(&HSTRING::from(format!("{home}/*")), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?;
        web.add_WebResourceRequested(&asked, &mut t)?;
        let b = broken.clone();
        let over = NavigationCompletedEventHandler::create(Box::new(move |_, a| {
            if let Some(a) = a {
                let mut ok = Default::default();
                a.IsSuccess(&mut ok)?;
                let mut why = COREWEBVIEW2_WEB_ERROR_STATUS_UNKNOWN;
                a.WebErrorStatus(&mut why)?;
                if !ok.as_bool() && why != COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED {
                    *b.borrow_mut() = Some(());
                }
            }
            Ok(())
        }));
        web.add_NavigationCompleted(&over, &mut t)?;
        let to = format!("{home}/OAuthlogin/investor-entry-level/login?api_key={}&route_to={}", d.client, d.user);
        web.Navigate(&HSTRING::from(to))
    })()
    .map_err(trouble)?;

    let page = Page { web, home: origin(home).to_string() };
    let away = || Fail::Net("Shoonya cannot be reached. Is the internet on?".into());
    let answer = || found.borrow().clone();
    if by_hand {
        unsafe {
            let _ = ShowWindow(window, SW_SHOWNORMAL);
            let _ = SetForegroundWindow(window);
        }
        let end = pump(Duration::from_secs(600), || match answer() {
            Some(c) => Some(Ok(c)),
            None if SHUT.get() => Some(Err(Fail::Shut)),
            None => broken.borrow_mut().take().map(|()| Err(away())),
        });
        return end.unwrap_or(Err(Fail::Shut));
    }

    // Wait for the three boxes.
    let end = Instant::now() + Duration::from_secs(40);
    let before = loop {
        if broken.borrow_mut().take().is_some() {
            return Err(away());
        }
        let now = page.look();
        if now["check"] == true {
            return Err(Fail::Page("Shoonya asks for a picture check. Choose Log in by hand".into()));
        }
        if now["ready"] == true {
            break list(&now);
        }
        if Instant::now() > end {
            let why = list(&now).into_iter().find(|l| l.to_lowercase().contains("restricted"));
            return Err(Fail::Page(match why {
                Some(w) => format!("Shoonya says: {w}. Is the Client ID right?"),
                None => "Shoonya's login page looks different now. Choose Log in by hand".into(),
            }));
        }
        pump(Duration::from_millis(250), || None::<()>);
    };
    pump(Duration::from_millis(500), || None::<()>);

    // A second try only where Shoonya said nothing at all, as their own example does. After a no there is none: a few
    // wrong logins lock the account.
    for last in [false, true] {
        let digits = otp();
        let fill = format!(
            "(()=>{{{TOOLS}if(!here({}))return 'away';const b=boxes();if(!b)return 'boxes';const v={};b.forEach((e,i)=>put(e,v[i]));\
             return b.every((e,i)=>e.value.toUpperCase()===v[i].toUpperCase())?'ok':'kept'}})()",
            json!(page.home),
            json!([d.user, d.password, digits])
        );
        if page.run(&fill) != "ok" {
            return Err(Fail::Page("Shoonya's login page did not take the details. Choose Log in by hand".into()));
        }
        pump(Duration::from_millis(250), || None::<()>);
        sent.set(true);
        if page.run(&format!("(()=>{{{TOOLS}const b=button();if(!b)return 'none';b.click();return 'ok'}})()")) != "ok" {
            return Err(Fail::Page("Shoonya's login page has no Login button now. Choose Log in by hand".into()));
        }
        let end = Instant::now() + Duration::from_secs(35);
        // What the page says after the click, and since when.
        let mut said: Option<(String, Instant)> = None;
        while Instant::now() < end {
            if let Some(c) = pump(Duration::from_millis(300), answer) {
                return Ok(c);
            }
            if broken.borrow_mut().take().is_some() {
                return Err(away());
            }
            if said.is_none() {
                let wait = ["please wait", "loading", "logging", "success"];
                let new = list(&page.look()).into_iter().find(|l| {
                    let low = l.to_lowercase();
                    !before.contains(l) && !wait.iter().any(|w| low.contains(w))
                });
                said = new.map(|l| (l, Instant::now()));
            }
            // Something else may still follow, such as the answer itself.
            if said.as_ref().is_some_and(|s| s.1.elapsed() > Duration::from_secs(4)) {
                break;
            }
        }
        if last || said.is_some() {
            return Err(Fail::Refused(match said {
                Some((s, _)) => s,
                None => "Shoonya did not answer the login".into(),
            }));
        }
    }
    Err(Fail::Shut)
}
fn list(v: &Value) -> Vec<String> {
    v["lines"].as_array().into_iter().flatten().filter_map(|l| l.as_str()).map(String::from).collect()
}
