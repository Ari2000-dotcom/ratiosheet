//! Product keys: Ratio opens only on a PC that has a key of its own.
//!
//! A key is a signature over the ID of one PC and a last day. Only the owner's key maker (`keymaker/`) has the secret that
//! signs; here stands only the public half, which can check keys but not make them. So a key cannot be guessed, changed or
//! used on another PC. Once accepted it is kept encrypted by Windows for this user of this PC.
//!
//! This file is also part of the key maker.
#![allow(dead_code)]
use ring::{digest, signature};
use std::path::PathBuf;
use windows::{
    Win32::{
        Foundation::{HLOCAL, LocalFree},
        Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData},
        System::{
            Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RRF_SUBKEY_WOW6464KEY, RegGetValueW},
            SystemInformation::{GetSystemFirmwareTable, RSMB},
        },
    },
    core::w,
};

/// The public half of the owner's secret.
pub const PUBLIC: [u8; 32] = [
    0xfb, 0x21, 0xb2, 0x72, 0x8d, 0x95, 0x64, 0x56, 0xcc, 0x36, 0xb5, 0xec, 0x94, 0x5a, 0x4b, 0xae, 0x4a, 0x7c, 0x3e,
    0xad, 0x22, 0x26, 0x98, 0x41, 0x3d, 0xbf, 0xf4, 0x1d, 0x8f, 0x45, 0x23, 0xb1,
];

/// Nine bytes that stand for the PC, and one that finds typing mistakes.
pub type Id = [u8; 10];
/// The last day a key is good for, counted from 1970; 0 for ever.
pub type Day = u16;
const LEN: usize = 67;
const FORM: u8 = 1;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum No {
    /// Nothing was entered on this PC yet.
    None,
    Short,
    /// For another PC, or not a key at all.
    Wrong,
    Over(Day),
}

fn hash(parts: &[&[u8]]) -> [u8; 32] {
    let mut c = digest::Context::new(&digest::SHA256);
    parts.iter().for_each(|p| c.update(p));
    let mut out = [0; 32];
    out.copy_from_slice(c.finish().as_ref());
    out
}

/// The ID of this PC, from the number of its mainboard and that of its Windows. It tells neither of them.
pub fn machine() -> Option<Id> {
    let windows = windows_number()?;
    Some(id_of(windows.trim().to_ascii_lowercase().as_bytes(), &board_number().unwrap_or_default()))
}
fn id_of(windows: &[u8], board: &[u8]) -> Id {
    let mut id = [0; 10];
    id[..9].copy_from_slice(&hash(&[b"Ratio machine 1|", windows, b"|", board])[..9]);
    id[9] = hash(&[b"Ratio check|", &id[..9]])[0];
    id
}
fn windows_number() -> Option<String> {
    let mut b = [0u16; 128];
    let mut n = std::mem::size_of_val(&b) as u32;
    let kind = RRF_RT_REG_SZ | RRF_SUBKEY_WOW6464KEY;
    let (path, name) = (w!("SOFTWARE\\Microsoft\\Cryptography"), w!("MachineGuid"));
    let to = Some(b.as_mut_ptr().cast());
    // SAFETY: Windows writes at most `n` bytes into the buffer.
    unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, path, name, kind, None, to, Some(&mut n)) }.ok().ok()?;
    let text = String::from_utf16_lossy(&b);
    text.split('\0').next().filter(|t| !t.is_empty()).map(str::to_string)
}
fn board_number() -> Option<[u8; 16]> {
    // SAFETY: the first call only asks for the size, the second one writes into a buffer of that size.
    let table = unsafe {
        let n = GetSystemFirmwareTable(RSMB, 0, None);
        let mut b = vec![0; n as usize];
        let got = GetSystemFirmwareTable(RSMB, 0, Some(&mut b));
        b.truncate(got as usize);
        b
    };
    board_in(table.get(8..)?)
}
/// Entries follow each other: kind, length, handle, data, then texts that end with two zeros. Kind 1 is the system.
fn board_in(mut t: &[u8]) -> Option<[u8; 16]> {
    loop {
        let (kind, len) = (*t.first()?, *t.get(1)? as usize);
        if kind == 1 {
            return t.get(..len)?.get(8..24)?.try_into().ok();
        }
        let texts = t.get(len.max(4)..)?;
        t = &texts[texts.windows(2).position(|w| w == [0, 0])? + 2..];
    }
}

// No I, L, O and U: they are taken for others.
const LETTERS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
fn write(b: &[u8], group: usize) -> String {
    let mut out = String::new();
    let (mut bits, mut n, mut count) = (0u32, 0, 0);
    let mut put = |v: u32| {
        if count > 0 && count % group == 0 {
            out.push('-');
        }
        out.push(LETTERS[(v & 31) as usize] as char);
        count += 1;
    };
    for b in b {
        (bits, n) = (bits << 8 | u32::from(*b), n + 8);
        while n >= 5 {
            n -= 5;
            put(bits >> n);
        }
        bits &= (1 << n) - 1;
    }
    if n > 0 {
        put(bits << (5 - n));
    }
    out
}
/// Spaces, dashes, new lines and small letters do not matter.
fn read(text: &str) -> Option<Vec<u8>> {
    let (mut bits, mut n, mut out) = (0u32, 0, vec![]);
    for c in text.chars().filter(|c| c.is_ascii_alphanumeric()) {
        let c = match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            c => c,
        };
        let v = LETTERS.iter().position(|l| *l as char == c)? as u32;
        (bits, n) = (bits << 5 | v, n + 5);
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
            bits &= (1 << n) - 1;
        }
    }
    Some(out)
}
pub fn show(id: &Id) -> String {
    write(id, 4)
}
pub fn read_id(text: &str) -> Option<Id> {
    let id: Id = read(text)?.try_into().ok()?;
    (id[9] == hash(&[b"Ratio check|", &id[..9]])[0]).then_some(id)
}

/// What a key signs.
pub fn body(id: &Id, until: Day) -> Vec<u8> {
    [b"Ratio product key 1|".as_slice(), id, &until.to_be_bytes()].concat()
}
pub fn key_text(until: Day, sign: &[u8]) -> String {
    write(&[&[FORM], until.to_be_bytes().as_slice(), sign].concat(), 6)
}
/// Is this key good for the PC `id` on `today`? Gives its last day.
pub fn check(public: &[u8; 32], text: &str, id: &Id, today: i64) -> Result<Day, No> {
    let k = read(text).ok_or(No::Wrong)?;
    if k.len() != LEN {
        return Err(if k.len() < LEN { No::Short } else { No::Wrong });
    }
    let until = Day::from_be_bytes([k[1], k[2]]);
    let public = signature::UnparsedPublicKey::new(&signature::ED25519, public);
    if k[0] != FORM || public.verify(&body(id, until), &k[3..]).is_err() {
        return Err(No::Wrong);
    }
    if over(until, today) { Err(No::Over(until)) } else { Ok(until) }
}
pub fn over(until: Day, today: i64) -> bool {
    until != 0 && today > i64::from(until)
}

/// Encrypts for this user of this PC, or decrypts.
pub fn seal(data: &[u8], shut: bool) -> Option<Vec<u8>> {
    let blob = |b: &[u8]| CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr().cast_mut() };
    let (from, salt, mut to) = (blob(data), blob(b"Ratio product key"), CRYPT_INTEGER_BLOB::default());
    let quiet = CRYPTPROTECT_UI_FORBIDDEN;
    // SAFETY: Windows only reads the two blobs, and gives back one of its own, which is copied and freed.
    unsafe {
        if shut {
            CryptProtectData(&from, None, Some(&salt), None, None, quiet, &mut to).ok()?;
        } else {
            CryptUnprotectData(&from, None, Some(&salt), None, None, quiet, &mut to).ok()?;
        }
        let out = std::slice::from_raw_parts(to.pbData, to.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(to.pbData.cast())));
        Some(out)
    }
}
/// Not next to the app: so it is not handed on together with it by mistake.
fn file() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Ratio").join("key.dat"))
}
/// The key of this PC. The latest day it was used on stands with it, so that turning back the clock does not help.
pub fn kept(id: &Id, today: i64) -> Result<Day, No> {
    let text = file().and_then(|f| std::fs::read(f).ok()).ok_or(No::None)?;
    let text = seal(&text, false).and_then(|t| String::from_utf8(t).ok()).ok_or(No::None)?;
    let (day, key) = text.split_once('\n').ok_or(No::None)?;
    let last = day.parse().unwrap_or(today);
    let until = check(&PUBLIC, key, id, today.max(last))?;
    if today > last {
        let _ = keep(key, today);
    }
    Ok(until)
}
pub fn keep(key: &str, today: i64) -> Result<(), String> {
    let data = seal(format!("{today}\n{key}").as_bytes(), true).ok_or("Windows could not encrypt the key")?;
    let f = file().ok_or("There is no folder to keep the key in")?;
    f.parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(&f, data))
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{Ed25519KeyPair, KeyPair};

    #[test]
    fn a_key_opens_one_pc_only() {
        let pair = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
        let public: [u8; 32] = pair.public_key().as_ref().try_into().unwrap();
        let (mine, other) = (id_of(b"windows a", &[1; 16]), id_of(b"windows b", &[1; 16]));
        let make = |id: &Id, until| key_text(until, pair.sign(&body(id, until)).as_ref());
        let key = make(&mine, 0);
        assert_eq!(check(&public, &key, &mine, 20_000), Ok(0));
        assert_eq!(check(&public, &key, &other, 20_000), Err(No::Wrong));
        // As it comes out of a chat.
        let chat = format!("  {}\r\n", key.to_lowercase().replace('-', " - \n"));
        assert_eq!(check(&public, &chat, &mine, 20_000), Ok(0));
        // With a last day; that day cannot be changed.
        let month = make(&mine, 20_030);
        assert_eq!(check(&public, &month, &mine, 20_030), Ok(20_030));
        assert_eq!(check(&public, &month, &mine, 20_031), Err(No::Over(20_030)));
        let mut b = read(&month).unwrap();
        (b[1], b[2]) = (0, 0);
        assert_eq!(check(&public, &write(&b, 6), &mine, 20_031), Err(No::Wrong));
        // Every single letter counts.
        for i in (0..key.len()).filter(|i| key.as_bytes()[*i] != b'-') {
            let c = if key.as_bytes()[i] == b'7' { "8" } else { "7" };
            // The last letter has one bit that says nothing.
            if i + 1 < key.len() {
                let bad = format!("{}{c}{}", &key[..i], &key[i + 1..]);
                assert_eq!(check(&public, &bad, &mine, 20_000), Err(No::Wrong), "{i}");
            }
        }
        assert_eq!(check(&public, &key[..60], &mine, 20_000), Err(No::Short));
        assert_eq!(check(&public, "", &mine, 20_000), Err(No::Short));
        assert_eq!(check(&public, "hello you", &mine, 20_000), Err(No::Wrong));
        // The key of somebody else's key maker.
        assert_eq!(check(&PUBLIC, &key, &mine, 20_000), Err(No::Wrong));
    }
    #[test]
    fn the_id_is_the_same_each_time() {
        let id = machine().unwrap();
        assert_eq!((machine(), read_id(&show(&id)), show(&id).len()), (Some(id), Some(id), 19));
        assert_eq!(read_id(&show(&id).to_lowercase().replace('-', "")), Some(id));
        // A typing mistake is found.
        let text = show(&id);
        let wrong = format!("{}{}", if text.starts_with('A') { "B" } else { "A" }, &text[1..]);
        assert_eq!(read_id(&wrong), None);
    }
    #[test]
    fn the_board_is_found_behind_other_entries() {
        let mut t = vec![0, 6, 0, 0, 9, 9];
        t.extend(b"Maker\0Two\0\0");
        t.extend([5, 4, 0, 0, 0, 0, 1, 27, 1, 0, 1, 2, 3, 4]);
        t.extend((1..=16).chain([0, 0, 0]));
        assert_eq!(board_in(&t), Some(std::array::from_fn(|i| i as u8 + 1)));
        assert_eq!(board_in(&t[..20]), None);
        assert_eq!(board_in(&[]), None);
    }
    #[test]
    fn what_is_kept_cannot_be_read() {
        let shut = seal(b"a secret key", true).unwrap();
        assert!(!shut.windows(6).any(|w| w == b"secret"));
        assert_eq!(seal(&shut, false).unwrap(), b"a secret key");
        let mut bad = shut.clone();
        let n = bad.len() - 5;
        bad[n] ^= 1;
        assert_eq!(seal(&bad, false), None);
    }
}
