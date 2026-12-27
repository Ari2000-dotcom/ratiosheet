//! The way to Shoonya through the user's VPS, for a Shoonya account that knows only the VPS's IP address. Windows'
//! own `ssh` holds one encrypted line: a door on this PC that leads through the VPS to Shoonya and nowhere else. What
//! goes through it is encrypted a second time up to Shoonya, so the VPS cannot read it.
use crate::{
    env::{self, Details},
    login::Fail,
};
use std::{
    io::{ErrorKind, Read, Write},
    net::{Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs},
    os::windows::{
        io::{AsRawHandle, AsRawSocket},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE},
        Networking::WinSock::{SOCKET, WSAIoctl},
        System::JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, SetInformationJobObject,
        },
    },
    core::PCWSTR,
};

const HIDDEN: u32 = 0x0800_0000;

/// `user@address` or `user@address:port`.
#[derive(Clone, PartialEq, Debug)]
pub struct Vps {
    pub user: String,
    pub host: String,
    pub port: u16,
}
impl Vps {
    pub fn read(s: &str) -> Option<Self> {
        let (user, host) = s.trim().rsplit_once('@')?;
        let (host, port) = match host.rsplit_once(':') {
            Some((h, p)) => (h, p.parse().ok().filter(|p| *p > 0)?),
            None => (host, 22),
        };
        // Nothing that ssh could take for an option or a command.
        let good = |s: &str, more: &str| {
            s.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
                && s.chars().all(|c| c.is_ascii_alphanumeric() || more.contains(c))
        };
        (good(user, "_-.") && good(host, "-.")).then(|| Self { user: user.into(), host: host.into(), port })
    }
}

fn tool(name: &str) -> PathBuf {
    let windows = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    windows.join(r"System32\OpenSSH").join(name)
}
fn own_key(dir: &Path) -> PathBuf {
    dir.join("Ratio-vps-key")
}
/// Makes Ratio's own key if there is none yet, and gives its public half.
pub fn public_key(dir: &Path) -> Result<String, String> {
    let key = own_key(dir);
    if !key.exists() {
        let made = Command::new(tool("ssh-keygen.exe"))
            .args(["-q", "-t", "ed25519", "-N", "", "-C", "ratio", "-f"])
            .arg(&key)
            .creation_flags(HIDDEN)
            .output();
        if !made.is_ok_and(|o| o.status.success()) {
            return Err(
                "Windows' ssh-keygen could not make a key. Is OpenSSH Client on in Windows' optional features?".into(),
            );
        }
        env::lock(&key)?;
    }
    let text = std::fs::read_to_string(key.with_extension("pub")).unwrap_or_default();
    let mut part = text.split_whitespace();
    match (part.next(), part.next()) {
        (Some(kind), Some(body)) => Ok(format!("{kind} {body} ratio")),
        _ => Err("Ratio-vps-key.pub is missing. Delete Ratio-vps-key too and choose Set up the VPS again".into()),
    }
}

/// Every program in it ends with Ratio, however Ratio ends.
struct Job(HANDLE);
impl Job {
    fn new(child: &Child) -> Option<Self> {
        unsafe {
            let job = Self(CreateJobObjectW(None, PCWSTR::null()).ok()?);
            let mut i = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            i.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let size = size_of_val(&i) as u32;
            SetInformationJobObject(job.0, JobObjectExtendedLimitInformation, (&raw const i).cast(), size).ok()?;
            AssignProcessToJobObject(job.0, HANDLE(child.as_raw_handle())).ok()?;
            Some(job)
        }
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Small packets go out at once and are confirmed at once. Windows' ssh would gather them, which costs a trip to the
/// VPS or 40 ms for each price.
pub fn quick(s: &TcpStream) {
    let _ = s.set_nodelay(true);
    // SIO_TCP_SET_ACK_FREQUENCY: confirm every packet. Without it the line only is a little slower.
    let (one, mut n) = (1u32, 0u32);
    let at = Some((&raw const one).cast());
    unsafe { WSAIoctl(SOCKET(s.as_raw_socket() as usize), 0x9800_0017, at, 4, None, 0, &mut n, None, None) };
}
/// The line to the VPS is held by Ratio itself, and ssh talks to it inside this PC. Gives the port for ssh.
fn relay(v: &Vps) -> Result<u16, Fail> {
    let lost = |_| Fail::Net("The VPS address in .env was not found, or the internet is off".into());
    let mut last = why("timed out");
    let mut out = None;
    for a in (v.host.as_str(), v.port).to_socket_addrs().map_err(lost)? {
        match TcpStream::connect_timeout(&a, Duration::from_secs(12)) {
            Ok(s) => {
                out = Some(s);
                break;
            }
            Err(e) if e.kind() == ErrorKind::ConnectionRefused => last = why("refused"),
            Err(_) => {}
        }
    }
    let out = out.ok_or(last)?;
    let here = TcpListener::bind("127.0.0.1:0").map_err(|_| Fail::Net("No free port on this PC".into()))?;
    let port = here.local_addr().map_err(|_| Fail::Net("No free port on this PC".into()))?.port();
    std::thread::spawn(move || {
        // Only ssh comes here, and only once.
        if let Ok((ssh, _)) = here.accept() {
            drop(here);
            join(ssh, out);
        }
    });
    Ok(port)
}
/// Passes on what comes, both ways, until one side ends.
fn join(a: TcpStream, b: TcpStream) {
    quick(&a);
    quick(&b);
    let pass = |mut a: TcpStream, mut b: TcpStream| {
        let mut buf = vec![0; 65536];
        while let Ok(n @ 1..) = a.read(&mut buf) {
            if b.write_all(&buf[..n]).is_err() {
                break;
            }
        }
        // One side is gone, so the other has no use.
        let _ = (a.shutdown(Shutdown::Both), b.shutdown(Shutdown::Both));
    };
    let (Ok(c), Ok(d)) = (b.try_clone(), a.try_clone()) else { return };
    std::thread::spawn(move || pass(c, d));
    pass(a, b);
}
/// The door the app itself uses: it leads to the one of ssh, without the wait ssh adds to each answer.
fn door_before(ssh: SocketAddr) -> std::io::Result<(SocketAddr, Arc<AtomicBool>)> {
    let l = TcpListener::bind("127.0.0.1:0")?;
    let at = l.local_addr()?;
    let shut = Arc::new(AtomicBool::new(false));
    let s = shut.clone();
    std::thread::spawn(move || {
        for a in l.incoming() {
            if s.load(Ordering::Relaxed) {
                return;
            }
            if let Ok(a) = a {
                std::thread::spawn(move || {
                    if let Ok(b) = TcpStream::connect_timeout(&ssh, Duration::from_secs(2)) {
                        join(a, b);
                    }
                });
            }
        }
    });
    Ok((at, shut))
}

pub struct Tunnel {
    child: Child,
    _job: Job,
    /// The door on this PC.
    pub door: SocketAddr,
    shut: Arc<AtomicBool>,
    said: Arc<Mutex<String>>,
}
impl Tunnel {
    /// Opens the line to `to` (address:port) and waits until it stands.
    pub fn open(dir: &Path, d: &Details, to: &str) -> Result<Self, Fail> {
        let bad = |t: &str| Fail::Page(t.into());
        let v = Vps::read(&d.vps).ok_or_else(|| bad("SHOONYA_VPS in .env is not name@address"))?;
        let key = if d.key.is_empty() { own_key(dir) } else { PathBuf::from(&d.key) };
        if !key.is_file() {
            return Err(bad(if d.key.is_empty() {
                "The VPS does not know Ratio yet. Click Shoonya, then Set up the VPS"
            } else {
                "The key file named at SHOONYA_VPS_KEY in .env is not there"
            }));
        }
        // A free door; should another program take it in between, ssh says so and the next try finds another.
        let free = TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr());
        let door = free.map_err(|_| Fail::Net("No free port on this PC".into()))?;
        let port = relay(&v)?;
        let known = dir.join("Ratio-vps-known.txt");
        let mut child = Command::new(tool("ssh.exe"))
            .args(["-N", "-T", "-F", "none", "-p", &port.to_string(), "-L", &format!("{door}:{to}"), "-i"])
            .arg(&key)
            // Never a question, one line only, and a dead line is noticed within half a minute.
            .args(["-o", "BatchMode=yes", "-o", "IdentitiesOnly=yes", "-o", "ExitOnForwardFailure=yes"])
            .args(["-o", "ConnectTimeout=12", "-o", "ServerAliveInterval=10", "-o", "ServerAliveCountMax=3"])
            // The VPS is remembered at the first time; another one at its address is refused later.
            .args(["-o", "StrictHostKeyChecking=accept-new", "-o"])
            .arg(format!("UserKnownHostsFile=\"{}\"", known.display().to_string().replace('\\', "/")))
            // Newer ssh sends small packets only every 20 ms, to hide how one types; older ones do not know the word.
            .args(["-o", "IgnoreUnknown=ObscureKeystrokeTiming", "-o", "ObscureKeystrokeTiming=no"])
            .args(["-o", &format!("HostKeyAlias={}:{}", v.host, v.port), "--"])
            .arg(format!("{}@127.0.0.1", v.user))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .creation_flags(HIDDEN)
            .spawn()
            .map_err(|_| bad("Windows' ssh did not start. Is OpenSSH Client on in Windows' optional features?"))?;
        let Some(job) = Job::new(&child) else {
            let _ = child.kill();
            return Err(bad("The line to the VPS could not be tied to Ratio"));
        };
        let said = Arc::new(Mutex::new(String::new()));
        if let Some(mut e) = child.stderr.take() {
            let said = said.clone();
            std::thread::spawn(move || {
                let mut b = [0; 1024];
                while let Ok(n @ 1..) = e.read(&mut b) {
                    let mut s = said.lock().unwrap_or_else(|e| e.into_inner());
                    // Only the last words matter.
                    if s.len() > 8000 {
                        s.clear();
                    }
                    s.push_str(&String::from_utf8_lossy(&b[..n]));
                }
            });
        }
        let (own, shut) = door_before(door).map_err(|_| Fail::Net("No free port on this PC".into()))?;
        let mut t = Self { child, _job: job, door: own, shut, said };
        let end = Instant::now() + Duration::from_secs(25);
        loop {
            if !t.alive() {
                // Its last words may still be on their way.
                std::thread::sleep(Duration::from_millis(150));
                return Err(why(&t.words()));
            }
            // The door opens only after the VPS has let us in.
            if TcpStream::connect_timeout(&door, Duration::from_millis(300)).is_ok() {
                return Ok(t);
            }
            if Instant::now() > end {
                return Err(Fail::Net("The VPS does not answer. Is it on?".into()));
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    }
    pub fn alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
    #[cfg(test)]
    pub fn cut(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
    fn words(&self) -> String {
        self.said.lock().map(|s| s.clone()).unwrap_or_default()
    }
    /// Whether the VPS let us in but will not pass anything on.
    pub fn refuses(&self) -> Option<Fail> {
        let w = self.words();
        w.contains("prohibited").then(|| why(&w))
    }
}
impl Drop for Tunnel {
    fn drop(&mut self) {
        self.shut.store(true, Ordering::Relaxed);
        // Wakes the door, so that it sees it is shut.
        let _ = TcpStream::connect_timeout(&self.door, Duration::from_millis(300));
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// What ssh says, in the user's terms. `Net` is tried again by itself, `Page` waits for the user.
pub fn why(words: &str) -> Fail {
    let w = words.to_lowercase();
    let has = |t: &str| w.contains(t);
    if has("identification has changed") || has("host key verification failed") {
        Fail::Page(
            "Another computer answers at the VPS's address. If you set the VPS up anew, delete Ratio-vps-known.txt"
                .into(),
        )
    } else if has("unprotected private key") || has("bad permissions") {
        Fail::Page("Other Windows users can read the VPS key file, so ssh does not take it".into())
    } else if has("load key") || has("invalid format") {
        Fail::Page(
            "The VPS key file cannot be used. It must be an OpenSSH or .pem key without a password, not .ppk".into(),
        )
    } else if has("permission denied") || has("too many authentication") {
        Fail::Page(
            "The VPS did not let Ratio in. Click Shoonya, then Set up the VPS, and check the name before the @".into(),
        )
    } else if has("prohibited") {
        Fail::Page("The VPS does not pass the line on. AllowTcpForwarding must be yes in its sshd_config".into())
    } else if has("could not resolve") {
        Fail::Net("The VPS address in .env was not found, or the internet is off".into())
    } else if has("refused") {
        Fail::Net("The VPS is on, but its SSH does not answer. Click Shoonya, then Set up the VPS".into())
    } else if has("timed out") || has("unreachable") {
        Fail::Net("The VPS does not answer. Is it on, and is its SSH port open in the firewall?".into())
    } else {
        Fail::Net("The line to the VPS broke".into())
    }
}

/// The sheet with what to paste on the VPS. It holds only the public half of the key, which is no secret.
pub fn sheet(public: &str) -> String {
    // The key may do one thing: lead to Shoonya. It opens no screen, no files, no other address.
    let line = format!("restrict,port-forwarding,permitopen=\"api.shoonya.com:443\" {public}");
    format!(
        r#"SET UP THE VPS FOR RATIO - once only
====================================
Ratio then reaches Shoonya through your VPS, so Shoonya sees the VPS's IP address.
There is no secret in this sheet.

STEP 1. Do A or B on the VPS, not on this PC.

A) WINDOWS VPS: open PowerShell as Administrator on the VPS and paste all lines between the marks.
----------------------------------------------------------------------
$line = '{line}'
if (-not (Get-Service sshd -ErrorAction SilentlyContinue)) {{
  Add-WindowsCapability -Online -Name OpenSSH.Server~~~~0.0.1.0
  Start-Service sshd; Start-Sleep 3; Stop-Service sshd
  $c = "$env:ProgramData\ssh\sshd_config"
  Set-Content $c (@('PasswordAuthentication no') + (Get-Content $c)) -Encoding ascii
}}
$f = "$env:ProgramData\ssh\administrators_authorized_keys"
Add-Content $f $line -Encoding ascii
icacls $f /inheritance:r /grant '*S-1-5-32-544:F' /grant '*S-1-5-18:F'
if (-not (Get-NetFirewallRule -Name RatioSSH -ErrorAction SilentlyContinue)) {{
  New-NetFirewallRule -Name RatioSSH -DisplayName 'SSH for Ratio' -Direction Inbound -Protocol TCP -LocalPort 22 -Action Allow
}}
Set-Service sshd -StartupType Automatic; Restart-Service sshd
"Name for .env: $env:USERNAME"

----------------------------------------------------------------------

B) LINUX VPS: log in to the VPS and paste this one line.
----------------------------------------------------------------------
mkdir -p ~/.ssh && chmod 700 ~/.ssh && echo '{line}' >> ~/.ssh/authorized_keys && chmod 600 ~/.ssh/authorized_keys && echo "Name for .env: $(whoami)"
----------------------------------------------------------------------

STEP 2. If your VPS company has a firewall page, open TCP port 22 there.

STEP 3. In Ratio click Shoonya, then Login details, and write the name and the VPS's IP address:
SHOONYA_VPS=name@address         for example  SHOONYA_VPS=root@203.0.113.5
Save. Ratio does the rest.
"#
    )
    .replace('\n', "\r\n")
}
/// Makes the key and the sheet, and opens the sheet in Notepad.
pub fn set_up(dir: &Path) -> Result<(), String> {
    let file = dir.join("VPS-setup.txt");
    std::fs::write(&file, sheet(&public_key(dir)?)).map_err(|e| format!("The sheet could not be written: {e}"))?;
    env::notepad(&file)
}
