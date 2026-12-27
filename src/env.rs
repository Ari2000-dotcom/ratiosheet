//! The login details in `.env`, next to the app. Only the user fills it in; the app reads it and never shows it.
use std::{
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
    time::SystemTime,
};

const TEMPLATE: &str = "\
# Shoonya login for Ratio. This file stays on this PC.
# Write each value after its = sign, then save. Ratio logs in by itself.
# Do not send this file or a picture of it to anybody.

# Client ID and Secret Code: Shoonya website, your profile, API Key Generation.
# The IP address of your internet line must be registered there too.
SHOONYA_CLIENT_ID=
SHOONYA_API_SECRET=

# Your normal Shoonya login.
SHOONYA_USER_ID=
SHOONYA_PASSWORD=

# The long key shown once at Profile, Security, TOTP Setup. Not the 6-digit code.
SHOONYA_TOTP_SECRET=
";

const VPS: &str = "
# Only if Shoonya knows the IP address of your VPS and not of this PC:
# name@address of the VPS, such as root@203.0.113.5. First click Shoonya, then Set up the VPS.
SHOONYA_VPS=
# Only if you already have a key file for the VPS, its full place. Else leave it empty.
SHOONYA_VPS_KEY=
# Only if your data feed asks for a key.
DATAFEED_KEY=
";

/// No `Debug`, so the details cannot slip into a message.
#[derive(Clone, Default, PartialEq)]
pub struct Details {
    pub client: String,
    pub secret: String,
    pub user: String,
    pub password: String,
    pub totp: String,
    /// The VPS on the way to Shoonya, `user@address`; empty for the straight way. And a key file of the user's own.
    pub vps: String,
    pub key: String,
    /// Key for the user's data feed, if it asks for one.
    pub feed_key: String,
}
impl Details {
    pub fn read(text: &str) -> Self {
        let mut d = Self::default();
        for line in text.trim_start_matches('\u{feff}').lines() {
            let line = line.trim();
            let line = line.strip_prefix("export ").unwrap_or(line);
            if line.starts_with('#') {
                continue;
            }
            let Some((name, value)) = line.split_once('=') else { continue };
            let value = value.trim();
            // Quotes round the whole value do not belong to it. A # does, as a password may hold one.
            let bare = ['"', '\''].iter().find_map(|q| value.strip_prefix(*q)?.strip_suffix(*q));
            let value = bare.unwrap_or(value).to_string();
            match name.trim() {
                "SHOONYA_CLIENT_ID" => d.client = value,
                "SHOONYA_API_SECRET" => d.secret = value,
                "SHOONYA_USER_ID" => d.user = value.to_uppercase(),
                "SHOONYA_PASSWORD" => d.password = value,
                "SHOONYA_TOTP_SECRET" => d.totp = value.replace([' ', '-'], ""),
                "SHOONYA_VPS" => d.vps = value,
                "SHOONYA_VPS_KEY" => d.key = value,
                "DATAFEED_KEY" => d.feed_key = value,
                _ => {}
            }
        }
        d
    }
    /// What is missing or cannot be right, in words. By hand, password and code are typed on Shoonya's page.
    pub fn wrong(&self, by_hand: bool) -> Option<String> {
        let mut all = vec![("Client ID", &self.client), ("Secret Code", &self.secret), ("User ID", &self.user)];
        if !by_hand {
            all.extend([("Password", &self.password), ("TOTP key", &self.totp)]);
        }
        let empty: Vec<&str> = all.iter().filter(|a| a.1.is_empty()).map(|a| a.0).collect();
        if !empty.is_empty() {
            return Some(format!("Still empty in .env: {}", empty.join(", ")));
        }
        let plain = |s: &str| s.chars().all(|c| c.is_ascii_alphanumeric() || "_-".contains(c));
        if !plain(&self.client) || !plain(&self.user) {
            return Some("Client ID and User ID in .env may hold only letters, digits, _ and -".into());
        }
        if !self.vps.is_empty() && crate::tunnel::Vps::read(&self.vps).is_none() {
            return Some("SHOONYA_VPS in .env must look like name@address, such as root@203.0.113.5".into());
        }
        if !by_hand && crate::login::base32(&self.totp).is_none_or(|k| k.len() < 10) {
            return Some(
                "The TOTP key in .env is the long key of letters and digits 2 to 7, not a 6-digit code".into(),
            );
        }
        None
    }
}

pub fn place(dir: &Path) -> PathBuf {
    dir.join(".env")
}
/// When the file was saved last; `None` if there is none.
pub fn saved(dir: &Path) -> Option<SystemTime> {
    std::fs::metadata(place(dir)).and_then(|m| m.modified()).ok()
}
pub fn load(dir: &Path) -> Details {
    std::fs::read_to_string(place(dir)).map(|t| Details::read(&t)).unwrap_or_default()
}

/// Makes an empty form if there is no file yet. One that exists keeps every letter; only lines for the VPS are added at
/// its end if it has none. Then only this user can read it.
pub fn make(dir: &Path) -> Result<PathBuf, String> {
    use std::io::{ErrorKind, Write};
    let file = place(dir);
    let bad = |e: std::io::Error| format!("No .env could be made: {e}");
    let lines = |t: &str| t.replace('\n', "\r\n");
    match std::fs::OpenOptions::new().write(true).create_new(true).open(&file) {
        Ok(mut f) => f.write_all(lines(&format!("{TEMPLATE}{VPS}")).as_bytes()).map_err(bad)?,
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {
            let old = std::fs::read_to_string(&file).map_err(bad)?;
            if !old.contains("SHOONYA_VPS=") {
                let mut f = std::fs::OpenOptions::new().append(true).open(&file).map_err(bad)?;
                let gap = if old.ends_with('\n') { "" } else { "\n" };
                f.write_all(lines(&format!("{gap}{VPS}")).as_bytes()).map_err(bad)?;
            }
        }
        Err(e) => return Err(bad(e)),
    }
    lock(&file)?;
    Ok(file)
}
/// Opens the login details.
pub fn open(dir: &Path) -> Result<(), String> {
    notepad(&make(dir)?)
}
pub fn notepad(file: &Path) -> Result<(), String> {
    let windows = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    let note = Command::new(windows.join(r"System32\notepad.exe")).arg(file).spawn();
    note.map(drop).map_err(|e| format!("Notepad could not be opened: {e}"))
}

/// Lets only this Windows user, and Windows itself, read the file.
pub fn lock(file: &Path) -> Result<(), String> {
    let me = || Some(format!("{}\\{}:F", std::env::var("USERDOMAIN").ok()?, std::env::var("USERNAME").ok()?));
    let me = me().ok_or("Windows did not tell the name of its user")?;
    let windows = std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
    let done = Command::new(windows.join(r"System32\icacls.exe"))
        .arg(file)
        .args(["/inheritance:r", "/grant:r", &me, "*S-1-5-18:F"])
        // Without a black window.
        .creation_flags(0x0800_0000)
        .output();
    match done {
        Ok(o) if o.status.success() => Ok(()),
        _ => Err("The .env could not be locked to your Windows user".into()),
    }
}
