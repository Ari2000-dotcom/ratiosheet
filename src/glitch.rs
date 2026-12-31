//! What went wrong and when: shown under Glitches in the title bar, and kept in `Ratio-glitches.txt` next to the app.
use crate::sheet::civil;
use std::{
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

/// Lines kept in the app, and in the file when it has grown to twice as many.
const KEEP: usize = 300;
const FILE: usize = 1000;
const START: &str = "Ratio started";
const END: &str = "Ratio closed";

#[derive(Clone, PartialEq, Debug)]
pub struct Glitch {
    /// Day and time in India, "2027-01-04 09:20:31".
    pub when: String,
    pub text: String,
}
#[derive(Default)]
pub struct Log {
    /// Newest last.
    pub list: Vec<Glitch>,
    /// How many the user has not looked at.
    pub new: usize,
    pub file: Option<PathBuf>,
}

pub fn place(dir: &Path) -> PathBuf {
    dir.join("Ratio-glitches.txt")
}
pub fn stamp(now: i64) -> String {
    let t = now + 19800;
    let ((y, m, d), s) = (civil(t.div_euclid(86400)), t.rem_euclid(86400));
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}
pub fn clock() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}
/// "35 seconds", "12 minutes", "2 hours 5 minutes".
pub fn long(s: i64) -> String {
    let n = |n: i64, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
    match s {
        ..90 => n(s, "second"),
        90..3600 => n(s / 60, "minute"),
        _ if s / 60 % 60 == 0 => n(s / 3600, "hour"),
        _ => format!("{} {}", n(s / 3600, "hour"), n(s / 60 % 60, "minute")),
    }
}
/// One more line at the end of the file. Its troubles must not make new ones.
pub fn write(file: &Path, now: i64, text: &str) {
    let text = text.replace(['\r', '\n', '\t'], " ");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
        let _ = f.write_all(format!("{}\t{text}\r\n", stamp(now)).as_bytes());
    }
}

impl Log {
    /// Reads what is there from before. Without a closing line the last run did not end as it should.
    pub fn open(dir: &Path, now: i64) -> Self {
        let file = place(dir);
        let text = std::fs::read(&file).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        let all: Vec<&str> = text.lines().collect();
        if all.len() > 2 * FILE {
            let _ = std::fs::write(&file, all[all.len() - FILE..].join("\r\n") + "\r\n");
        }
        let mut log = Self { file: Some(file), ..Self::default() };
        let mut run = false;
        for (when, text) in all.iter().filter_map(|l| l.split_once('\t')) {
            match text {
                START => run = true,
                END => run = false,
                _ => log.list.push(Glitch { when: when.into(), text: text.into() }),
            }
        }
        // What happened in the last moments of a run that broke off was not seen by anybody.
        if run {
            log.new = log.list.last().is_some_and(|g| g.text.starts_with("Crash")) as usize;
            log.add(now, "Last time Ratio was not closed as usual: a crash, a power cut or a restart of the PC");
        }
        log.trim();
        log.mark(now, START);
        log
    }
    fn mark(&self, now: i64, text: &str) {
        if let Some(f) = &self.file {
            write(f, now, text);
        }
    }
    pub fn close(&self, now: i64) {
        self.mark(now, END);
    }
    pub fn add(&mut self, now: i64, text: impl Into<String>) {
        let text = text.into();
        self.mark(now, &text);
        self.list.push(Glitch { when: stamp(now), text });
        self.new += 1;
        self.trim();
    }
    fn trim(&mut self) {
        let over = self.list.len().saturating_sub(KEEP);
        self.list.drain(..over);
        self.new = self.new.min(self.list.len());
    }
    /// Empties the list and the file.
    pub fn clear(&mut self, now: i64) -> Result<(), String> {
        (self.list, self.new) = (vec![], 0);
        if let Some(f) = &self.file {
            std::fs::write(f, "").map_err(|e| format!("The list could not be emptied: {e}"))?;
        }
        self.mark(now, START);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn troubles_are_kept_and_told_once() {
        let dir = std::env::temp_dir().join(format!("ratio-glitch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // 1 January 2027, 10:00 in India.
        let now = 1_798_777_800;
        let mut l = Log::open(&dir, now);
        assert_eq!((l.list.len(), l.new), (0, 0));
        l.add(now, "The line\nbroke");
        assert_eq!(l.list[0], Glitch { when: "2027-01-01 10:00:00".into(), text: "The line\nbroke".into() });
        l.close(now + 5);
        let l = Log::open(&dir, now + 9);
        assert_eq!((l.list.len(), l.new, l.list[0].text.as_str()), (1, 0, "The line broke"));
        // Not closed: a crash or a power cut.
        write(&place(&dir), now + 10, "Crash: here");
        let mut l = Log::open(&dir, now + 20);
        assert!(l.list.len() == 3 && l.new == 2 && l.list[2].text.starts_with("Last time"));
        (0..2500).for_each(|n| l.add(now, format!("{n}")));
        assert!(l.list.len() == KEEP);
        l.close(now);
        Log::open(&dir, now);
        assert!(std::fs::read_to_string(place(&dir)).unwrap().lines().count() <= FILE + 1);
        let mut l = Log::open(&dir, now);
        l.clear(now).unwrap();
        l.close(now);
        assert_eq!(Log::open(&dir, now).list, []);
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn times_in_words() {
        assert_eq!(
            [1, 35, 120, 3600, 7500].map(long),
            ["1 second", "35 seconds", "2 minutes", "1 hour", "2 hours 5 minutes"]
        );
    }
}
