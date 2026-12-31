//! Makes product keys for Ratio. Double click it, give the machine ID, get the key.
//!
//! The secret stands next to it, encrypted by Windows for this user of this PC. `Ratio key backup.txt` is the same secret
//! as plain text, for a USB stick: lying next to the key maker it is taken in when there is no other.
#[path = "../../src/license.rs"]
mod license;
use license::{Day, body, check, key_text, machine, read_id, seal, show};
use ring::{
    rand::{SecureRandom, SystemRandom},
    signature::{Ed25519KeyPair, KeyPair},
};
use std::{
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

const SECRET: &str = "Secret - never share.dat";
const BACKUP: &str = "Ratio key backup.txt";
const GIVEN: &str = "Keys given.txt";

fn secret(dir: &Path) -> Result<[u8; 32], String> {
    let (file, spare) = (dir.join(SECRET), dir.join(BACKUP));
    if let Ok(b) = std::fs::read(&file) {
        let s = seal(&b, false).and_then(|b| b.try_into().ok());
        return s.ok_or(format!(
            "The secret cannot be read: it belongs to another PC or another Windows user.\nRemove \"{SECRET}\" and put \"{BACKUP}\" here."
        ));
    }
    let new = match std::fs::read_to_string(&spare) {
        Ok(t) => unhex(&t).ok_or(format!("\"{BACKUP}\" is damaged"))?,
        // A new secret would make keys that no Ratio takes, so it is only made where Ratio has none yet.
        Err(_) if license::PUBLIC == [0; 32] => {
            let mut s = [0; 32];
            SystemRandom::new().fill(&mut s).map_err(|_| "Windows gave no random numbers")?;
            s
        }
        Err(_) => return Err(format!("The secret is missing. Put \"{SECRET}\" or \"{BACKUP}\" next to this program.")),
    };
    let shut = seal(&new, true).ok_or("Windows could not encrypt the secret")?;
    std::fs::write(&file, shut).map_err(|e| e.to_string())?;
    Ok(new)
}
fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}
fn unhex(t: &str) -> Option<[u8; 32]> {
    let t = t.lines().map(str::trim).find(|l| l.len() == 64 && l.is_ascii())?;
    let v: Option<Vec<u8>> = (0..32).map(|i| u8::from_str_radix(&t[2 * i..2 * i + 2], 16).ok()).collect();
    v?.try_into().ok()
}

fn ask(what: &str) -> String {
    print!("{what}");
    let _ = std::io::stdout().flush();
    let mut s = String::new();
    // A closed window or an ended input must not go round for ever.
    if std::io::stdin().read_line(&mut s).unwrap_or(0) == 0 {
        std::process::exit(0);
    }
    s.trim().to_string()
}
fn clipboard() -> String {
    let out = Command::new("powershell").args(["-NoProfile", "-Command", "Get-Clipboard -Raw"]).output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}
fn copy(text: &str) -> bool {
    let Ok(mut c) = Command::new("clip").stdin(Stdio::piped()).spawn() else { return false };
    let sent = c.stdin.take().is_some_and(|mut i| i.write_all(text.as_bytes()).is_ok());
    c.wait().is_ok_and(|s| s.success()) && sent
}
/// An ID anywhere in a text, such as a whole message.
fn find(text: &str) -> Option<license::Id> {
    read_id(text).or_else(|| text.split_whitespace().find_map(read_id))
}
fn today() -> i64 {
    let s = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    (s + 19800).div_euclid(86400)
}
/// "31-01-2027"
fn date(day: i64) -> String {
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:02}-{m:02}-{}", doy - (153 * mp + 2) / 5 + 1, yoe + era * 400 + i64::from(m <= 2))
}
/// Days from today, nothing for ever.
fn until(text: &str) -> Option<Day> {
    if text.is_empty() {
        return Some(0);
    }
    let n: i64 = text.parse().ok().filter(|n| (1..=36_500).contains(n))?;
    Day::try_from(today() + n).ok()
}
fn note(dir: &Path, name: &str, id: &str, last: &str) {
    let line = format!("{}\t{id}\t{last}\t{name}\r\n", date(today()));
    let f = std::fs::OpenOptions::new().create(true).append(true).open(dir.join(GIVEN));
    if f.and_then(|mut f| f.write_all(line.as_bytes())).is_err() {
        println!("(It could not be noted in \"{GIVEN}\".)");
    }
}

fn main() {
    let dir: PathBuf = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let pair = secret(&dir).and_then(|s| {
        let p = Ed25519KeyPair::from_seed_unchecked(&s).map_err(|e| e.to_string())?;
        let own = license::PUBLIC == [0; 32] || p.public_key().as_ref() == license::PUBLIC;
        own.then_some((p, s)).ok_or("This secret does not belong to this Ratio.".to_string())
    });
    let (pair, seed) = match pair {
        Ok(p) => p,
        Err(e) => {
            println!("{e}");
            ask("\nPress Enter to close. ");
            std::process::exit(1);
        }
    };
    let make = |id: &license::Id, until: Day| key_text(until, pair.sign(&body(id, until)).as_ref());
    match args.first().map(String::as_str) {
        // For the build: the half that goes into Ratio.
        Some("--public") => return println!("{}", hex(pair.public_key().as_ref())),
        // Opens Ratio on the owner's own PC.
        Some("--this-pc") => {
            let Some(id) = machine() else { return println!("This PC has no ID") };
            match license::keep(&make(&id, 0), today()) {
                Ok(()) => println!("Ratio is open on this PC: {}", show(&id)),
                Err(e) => println!("{e}"),
            }
            return;
        }
        _ => {}
    }

    println!("RATIO KEY MAKER          only for you: never share this program or its folder\n");
    loop {
        let found = find(&clipboard());
        if let Some(id) = found {
            println!("Machine ID you copied:  {}", show(&id));
        }
        let hint = if found.is_some() { "Press Enter to use it, or paste another one" } else { "Paste the machine ID" };
        let t = ask(&format!("{hint} (B = backup): "));
        if t.eq_ignore_ascii_case("b") {
            let to = dir.join(BACKUP);
            let text = format!(
                "The secret of your Ratio keys. Keep it on a USB stick, then delete it here.\r\n{}\r\n",
                hex(&seed)
            );
            match std::fs::write(&to, text) {
                Ok(()) => {
                    println!("Written: {}\nMove it to a USB stick. Whoever has it can make keys.\n", to.display())
                }
                Err(e) => println!("It could not be written: {e}\n"),
            }
            continue;
        }
        let Some(id) = (if t.is_empty() { found } else { find(&t) }) else {
            println!("That is not a machine ID. It looks like ABCD-1234-EFGH-5678.\n");
            continue;
        };
        let name = ask("Name of the person: ");
        let last = loop {
            match until(&ask("For how many days? (Enter = for ever): ")) {
                Some(d) => break d,
                None => println!("Type a number of days, such as 30."),
            }
        };
        let key = make(&id, last);
        if license::PUBLIC != [0; 32] && check(&license::PUBLIC, &key, &id, today()).is_err() {
            println!("Something is wrong: Ratio would not take this key.\n");
            continue;
        }
        let end = if last == 0 { "for ever".to_string() } else { format!("until {}", date(last.into())) };
        note(&dir, &name.replace('\t', " "), &show(&id), &end);
        println!("\nKEY for {}, {end}:\n\n{key}\n", if name.is_empty() { "this PC" } else { &name });
        println!(
            "{}",
            if copy(&key) { "It is copied: paste it into WhatsApp or an e-mail." } else { "Mark it and copy it." }
        );
        ask("\nPress Enter for another key, or close this window. ");
        println!();
    }
}
