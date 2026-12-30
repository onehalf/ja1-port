//! Player campaign recorder (#69 step 1, Insert #13144): with `JA1_RECORD_DIR=DIR` the front-end keeps
//! - `DIR/events.log`: the fight and day event lines of events.rs (the `JA1_EVENTS` lines; stderr gets them only
//!   with `JA1_EVENTS=1`),
//! - `DIR/day<N>.SAV`: a copy of each day save DAY.SAV at the day start (N = game day; an existing file is never
//!   overwritten: the copy gets a suffix `-2`, `-3`, ...),
//! - `DIR/meta.txt`: port commit, JA.EXE sha256, start time, and one `start` line per game start (new game,
//!   continue, quick continue, save).
//!
//! Insert #15332 part 2: with the event log mod on (eventlog::on) and no `JA1_RECORD_DIR`, the recorder writes
//! only `events.log`, into the game folder of the play (`set_game_dir`: the save folder, `saves/<GAME>/`); no day
//! save copies, no meta.txt. Lines are only appended. `JA1_RECORD_DIR` set wins, as before.
//!
//! The recorder only reads the world: it draws no random number and writes nothing into the world, so play with
//! and without it is the same (validate/record_diff.py). Off by default. An error: one stderr line, play goes on.

use crate::logout::LogFile;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// The port commit, from .git at build time (build.rs); "unknown" outside a git tree.
pub const COMMIT: &str = env!("JA1_COMMIT");

/// Insert #16426 part 3: `ev session <unix seconds> port <commit> mods <hex> extras <hex> portfix <hex> ver <version> fmt <n>`, the first
/// line each time the game opens events.log. mods = `fanfix::mask()` (bit n-1 = fix Fnn), extras =
/// `fanfix::extra_mask()` (bit n-1 = Xnn, keys `fanfix::EXTRA_KEYS`), portfix = `fanfix::port_mask()` (the port
/// fixes of `fixes = all`). It goes to the file only: the clock would break the stderr compare of record_diff.
/// The switches are set once at the program start (main.rs), so no `ev mods` line exists.
/// fmt = `FMT`.
pub fn session_line() -> String {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    session_text(t)
}

fn session_text(t: u64) -> String {
    use ja1logic::fanfix;
    format!("ev session {t} port {COMMIT} mods {:x} extras {:x} portfix {:x} ver {} fmt {FMT}", fanfix::mask(), fanfix::extra_mask(), fanfix::port_mask(),
            env!("CARGO_PKG_VERSION"))
}

/// The format of the lines (docs/events.md "Format number"): one more at each change that an old reader gets wrong. A
/// session line without it = 1.
pub const FMT: u32 = 2;

struct Rec {
    dir: PathBuf,
    events: Option<Arc<LogFile>>,
    started: bool,
}

static REC: Mutex<Option<Rec>> = Mutex::new(None);
static INIT: std::sync::Once = std::sync::Once::new();

fn with<R>(f: impl FnOnce(&mut Rec) -> R) -> Option<R> {
    INIT.call_once(|| {
        if let Some(d) = std::env::var_os("JA1_RECORD_DIR").filter(|d| !d.is_empty()) {
            let dir = PathBuf::from(d);
            if let Err(e) = std::fs::create_dir_all(&dir) {
                crate::elog!("record: {}: {}", dir.display(), e);
                return;
            }
            let p = dir.join("events.log");
            let events = match std::fs::OpenOptions::new().create(true).append(true).open(&p) {
                Ok(f) => {
                    let f = LogFile::new(f, p.display().to_string());
                    f.line(&session_line());
                    Some(f)
                }
                Err(e) => {
                    crate::elog!("record: {}: {}", p.display(), e);
                    None
                }
            };
            *REC.lock().unwrap() = Some(Rec { dir, events, started: false });
        }
    });
    REC.lock().ok()?.as_mut().map(f)
}

/// True when `JA1_RECORD_DIR` names a folder.
pub fn on() -> bool {
    with(|_| ()).is_some()
}

/// One event line into events.log: the recorder's folder with `JA1_RECORD_DIR`, else the game folder while the
/// event log mod is on (part 2).
pub fn event(line: &str) {
    let full = with(|r| {
        if let Some(f) = &r.events {
            f.line(line);
        }
    });
    if full.is_none() && crate::eventlog::on() {
        if let Ok(mut g) = LOG.lock() {
            if let Some(l) = g.as_mut() {
                l.write(line);
            }
        }
    }
}

/// The events.log of the game folder (event log mod on, no `JA1_RECORD_DIR`). The file opens at its first line
/// (append); an error: one stderr line, no more tries in this folder.
struct GameLog {
    dir: PathBuf,
    file: Option<Arc<LogFile>>,
    failed: bool,
}

impl GameLog {
    fn write(&mut self, line: &str) {
        if self.failed {
            return;
        }
        if self.file.is_none() {
            let p = self.dir.join("events.log");
            match std::fs::OpenOptions::new().create(true).append(true).open(&p) {
                Ok(f) => {
                    let f = LogFile::new(f, p.display().to_string());
                    // Insert #16426 part 3: the first line each time the game opens the file (file only, not stderr).
                    f.line(&session_line());
                    self.file = Some(f)
                }
                Err(e) => {
                    crate::elog!("record: {}: {}", p.display(), e);
                    self.failed = true;
                    return;
                }
            }
        }
        if let Some(f) = &self.file {
            f.line(line);
        }
    }
}

static LOG: Mutex<Option<GameLog>> = Mutex::new(None);

/// The events.log that `event` writes now (`JA1_RECORD_DIR`, else the game folder while the event log mod is on);
/// the log window reads its span back from it (Insert #15332 part 4), so the lines that wait go out first.
pub fn events_path() -> Option<PathBuf> {
    crate::logout::flush();
    if let Some(p) = with(|r| r.dir.join("events.log")) {
        return Some(p);
    }
    if !crate::eventlog::on() {
        return None;
    }
    LOG.lock().ok()?.as_ref().map(|l| l.dir.join("events.log"))
}

/// The game folder of the play (the save folder; `None` = no folder, as a script without `JA1_SAVE_DIR`): where
/// events.log goes while the event log mod is on and `JA1_RECORD_DIR` is not set.
pub fn set_game_dir(dir: Option<&Path>) {
    if let Ok(mut g) = LOG.lock() {
        if g.as_ref().map(|l| l.dir.as_path()) != dir {
            *g = dir.map(|d| GameLog { dir: d.to_path_buf(), file: None, failed: false });
        }
    }
}

/// A game start: the first one writes the meta.txt head (commit, JA.EXE sha256, start time); each one appends
/// `start <unix seconds> <mode>`.
pub fn start(exe: &str, mode: &str) {
    with(|r| {
        let mut text = String::new();
        if !r.started {
            r.started = true;
            let sha = std::fs::read(exe).map(|b| hex(&sha256(&b))).unwrap_or_else(|e| format!("unreadable ({})", e));
            text += &format!("port_commit {}\nexe {}\nexe_sha256 {}\nprogram_start {}\n", COMMIT, exe, sha, now());
        }
        text += &format!("start {} {}\n", now(), mode);
        let p = r.dir.join("meta.txt");
        let res = std::fs::OpenOptions::new().create(true).append(true).open(&p).and_then(|mut f| f.write_all(text.as_bytes()));
        if let Err(e) = res {
            crate::elog!("record: {}: {}", p.display(), e);
        }
    });
}

/// The copy of a day save: `day<N>.SAV`, or the first free `day<N>-<k>.SAV`.
pub fn day_save(day: i32, bytes: &[u8]) {
    with(|r| {
        let p = free_name(&r.dir, day);
        if let Err(e) = std::fs::write(&p, bytes) {
            crate::elog!("record: {}: {}", p.display(), e);
        }
    });
}

fn free_name(dir: &Path, day: i32) -> PathBuf {
    let p = dir.join(format!("day{}.SAV", day));
    if !p.exists() {
        return p;
    }
    (2..).map(|k| dir.join(format!("day{}-{}.SAV", day, k))).find(|p| !p.exists()).unwrap()
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{:02x}", x)).collect()
}

/// SHA-256 (FIPS 180-4), for the JA.EXE line of meta.txt.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98,
        0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786,
        0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8,
        0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
        0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819,
        0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a,
        0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut m = data.to_vec();
    m.push(0x80);
    while m.len() % 64 != 56 {
        m.push(0);
    }
    m.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for c in m.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([c[4 * i], c[4 * i + 1], c[4 * i + 2], c[4 * i + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [t1.wrapping_add(t2), v[0], v[1], v[2], v[3].wrapping_add(t1), v[4], v[5], v[6]];
        }
        for i in 0..8 {
            h[i] = h[i].wrapping_add(v[i]);
        }
    }
    let mut o = [0u8; 32];
    for i in 0..8 {
        o[4 * i..4 * i + 4].copy_from_slice(&h[i].to_be_bytes());
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_known_values() {
        assert_eq!(hex(&sha256(b"")), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(hex(&sha256(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let two = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
        assert_eq!(hex(&sha256(two)), "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1");
    }

    #[test]
    fn a_day_copy_never_overwrites() {
        let d = std::env::temp_dir().join(format!("ja1rec_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(free_name(&d, 3), d.join("day3.SAV"));
        std::fs::write(d.join("day3.SAV"), b"x").unwrap();
        assert_eq!(free_name(&d, 3), d.join("day3-2.SAV"));
        std::fs::write(d.join("day3-2.SAV"), b"x").unwrap();
        assert_eq!(free_name(&d, 3), d.join("day3-3.SAV"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// Insert #15332 part 2: the game folder's events.log only gets lines appended (an old file keeps its lines); a
    /// missing folder gives one error and no more tries.
    /// Insert #16426 part 3: the session line names the clock, the commit and the three switch masks in hex.
    #[test]
    fn session_line_names_the_switches() {
        let _lock = crate::sound::TEST_FIX_MASK.lock().unwrap_or_else(|e| e.into_inner());
        use ja1logic::fanfix;
        let (f, x, p) = (fanfix::mask(), fanfix::extra_mask(), fanfix::port_mask());
        fanfix::set(1 << 6 | 1 << 69);
        fanfix::extra_set(1 << 19);
        fanfix::port_set(0b101);
        let t = session_text(1_800_000_000);
        fanfix::set(f);
        fanfix::extra_set(x);
        fanfix::port_set(p);
        assert_eq!(t, format!("ev session 1800000000 port {COMMIT} mods 200000000000000040 extras 80000 portfix 5 ver {} fmt 2", env!("CARGO_PKG_VERSION")));
        assert!(session_line().split(' ').nth(2).unwrap().parse::<u64>().unwrap() > 1_700_000_000);
    }

    #[test]
    fn game_log_appends_and_keeps_old_lines() {
        let d = std::env::temp_dir().join(format!("ja1reclog_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("events.log"), "ev day 1\n").unwrap();
        let mut l = GameLog { dir: d.clone(), file: None, failed: false };
        l.write("ev load quick day 1");
        l.write("ev day 2");
        drop(l);
        let mut l = GameLog { dir: d.clone(), file: None, failed: false };
        l.write("ev load day day 2");
        crate::logout::flush();
        let text = std::fs::read_to_string(d.join("events.log")).unwrap();
        // Insert #16426 part 3: each open writes one `ev session` line first (left out of the compare).
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.iter().filter(|x| x.starts_with("ev session ")).count(), 2, "{text}");
        assert!(lines[1].starts_with("ev session ") && lines[4].starts_with("ev session "), "{text}");
        let kept: Vec<&str> = lines.into_iter().filter(|x| !x.starts_with("ev session ")).collect();
        assert_eq!(kept, ["ev day 1", "ev load quick day 1", "ev day 2", "ev load day day 2"]);
        let mut bad = GameLog { dir: d.join("no_such_folder"), file: None, failed: false };
        bad.write("ev day 3");
        assert!(bad.failed && bad.file.is_none());
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// Insert #17281 part 5: with JA1_RECORD_DIR the log window reads the events.log of that folder.
    #[test]
    fn events_path_is_in_the_record_folder() {
        crate::sidesave::run_alone("record::tests::events_path_is_in_the_record_folder", || {
            let d = std::env::temp_dir().join(format!("ja1recpath_{}", std::process::id()));
            std::env::set_var("JA1_RECORD_DIR", &d);
            assert_eq!(events_path(), Some(d.join("events.log")));
            std::fs::remove_dir_all(&d).unwrap();
        });
    }
}
