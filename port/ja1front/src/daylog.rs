//! #103 `ui_revamp` map desk rule 10 (Insert #15075): the DAY LOG. Display only: lines with day + time for events
//! the game already shows, and per day the net (balance change from one sunrise to the next) and the tree price at
//! that day's sunrise (rule 7 LAST 3 DAYS, rule 9 the last 3 prices). No save of the original has room for it, so it
//! goes into `<save name>.DLG` beside the save (the save keeps the 1.13b layout and loads with the mod off), bound to
//! the save bytes it was written with (FNV-1a, as the .FND file of perksave.rs): a stale side file or no side file =
//! an empty log. A new game clears the log. Mod off: no side file is written or read and no line is logged.
//!
//! #98 Insert #15732 B26: version 2 adds the map zoom of the game (u8 after the lines; 0 = none: the ja1.cfg pick).
//! It goes with each save as the log does (day saves, quick saves, save slots); a version-1 file loads with zoom 0.
//!
//! File: `JA1DLG`, version u16 LE (2; 1 is read too), FNV-1a u64 LE of the save bytes, the sunrise mark (day u16,
//! balance i32, price i32; day 0 = none), the day count u8 then per day (day u16, net i32, price i32), the line count
//! u8 then per line (day u16, minute of the day u16, length u8, the ASCII text), then (version 2) the map zoom u8.
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const MAGIC: &[u8; 6] = b"JA1DLG";
const VERSION: u16 = 2;
const HEAD: usize = 6 + 2 + 8;
/// Lines kept (the well shows the 6 newest).
pub const LINES: usize = 32;
/// Days kept (the desk shows the 3 newest).
pub const DAYS: usize = 8;

/// One log line: day, minute of the day 0..1439, text (upper case ASCII, at most 255 bytes).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub day: u16,
    pub minute: u16,
    pub text: String,
}

/// One closed day: its net and the tree price at its sunrise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Day {
    pub day: u16,
    pub net: i32,
    pub price: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Log {
    /// The last sunrise: (day, balance, price).
    pub mark: Option<(u16, i32, i32)>,
    pub days: Vec<Day>,
    pub lines: Vec<Line>,
    /// Insert #15732 B26: the map zoom of the game (0 = none yet: the ja1.cfg pick).
    pub zoom: u8,
}

impl Log {
    /// Adds a line (the oldest goes when LINES are kept).
    pub fn push(&mut self, day: i32, minute: i32, text: &str) {
        let t: String = text.chars().filter(char::is_ascii).take(255).collect::<String>().to_ascii_uppercase();
        self.lines.push(Line { day: day.clamp(0, 0xFFFF) as u16, minute: minute.clamp(0, 1439) as u16, text: t });
        if self.lines.len() > LINES {
            self.lines.remove(0);
        }
    }

    /// The sunrise of `day` with `balance` and tree `price`: the day before closes with net = balance - its sunrise
    /// balance (only when its mark is the day before; a gap or a repeat of the same day closes nothing).
    pub fn sunrise(&mut self, day: i32, balance: i32, price: i32) {
        let d = day.clamp(0, 0xFFFF) as u16;
        if let Some((md, mb, mp)) = self.mark {
            if md == d {
                return;
            }
            if md.wrapping_add(1) == d {
                self.days.push(Day { day: md, net: balance.wrapping_sub(mb), price: mp });
                if self.days.len() > DAYS {
                    self.days.remove(0);
                }
            }
        }
        self.mark = Some((d, balance, price));
    }

    /// Rule 6 ENEMY: (day, minute, soldiers) of the newest enemy sighting in sector `s` (0..59) in the log.
    pub fn enemy_seen(&self, s: i32) -> Option<(u16, u16, i32)> {
        let head = format!("ENEMY SEEN IN SECTOR {} (", s + 1);
        self.lines.iter().rev().find_map(|l| {
            let n = l.text.strip_prefix(&head)?.split(' ').next()?.parse().ok()?;
            Some((l.day, l.minute, n))
        })
    }

    /// The `n` newest lines, newest first.
    pub fn newest(&self, n: usize) -> Vec<Line> {
        self.lines.iter().rev().take(n).cloned().collect()
    }

    /// The `n` newest closed days, oldest first.
    pub fn last_days(&self, n: usize) -> &[Day] {
        &self.days[self.days.len().saturating_sub(n)..]
    }

    pub fn bytes(&self, save: &[u8]) -> Vec<u8> {
        let mut v = MAGIC.to_vec();
        v.extend(VERSION.to_le_bytes());
        v.extend(crate::dayloop::fnv(save).to_le_bytes());
        let (d, b, p) = self.mark.unwrap_or((0, 0, 0));
        v.extend(d.to_le_bytes());
        v.extend(b.to_le_bytes());
        v.extend(p.to_le_bytes());
        v.push(self.days.len().min(DAYS) as u8);
        for x in self.last_days(DAYS) {
            v.extend(x.day.to_le_bytes());
            v.extend(x.net.to_le_bytes());
            v.extend(x.price.to_le_bytes());
        }
        let lines = &self.lines[self.lines.len().saturating_sub(LINES)..];
        v.push(lines.len() as u8);
        for l in lines {
            v.extend(l.day.to_le_bytes());
            v.extend(l.minute.to_le_bytes());
            v.push(l.text.len() as u8);
            v.extend(l.text.as_bytes());
        }
        v.push(self.zoom);
        v
    }

    /// The log of side file bytes `b`; None when `b` is no side file of the save bytes `save` (or cut short).
    pub fn parse(save: &[u8], b: &[u8]) -> Option<Log> {
        if b.len() < HEAD || &b[..6] != MAGIC || b[8..16] != crate::dayloop::fnv(save).to_le_bytes() {
            return None;
        }
        let version = u16::from_le_bytes([b[6], b[7]]);
        if !(1..=VERSION).contains(&version) {
            return None;
        }
        let mut at = HEAD;
        let mut take = |n: usize| -> Option<&[u8]> {
            let s = b.get(at..at + n)?;
            at += n;
            Some(s)
        };
        let u16_ = |s: &[u8]| u16::from_le_bytes([s[0], s[1]]);
        let i32_ = |s: &[u8]| i32::from_le_bytes([s[0], s[1], s[2], s[3]]);
        let m = take(10)?;
        let mut log = Log { mark: (u16_(m) != 0).then(|| (u16_(m), i32_(&m[2..]), i32_(&m[6..]))), ..Log::default() };
        let nd = take(1)?[0] as usize;
        for _ in 0..nd {
            let s = take(10)?;
            log.days.push(Day { day: u16_(s), net: i32_(&s[2..]), price: i32_(&s[6..]) });
        }
        let nl = take(1)?[0] as usize;
        for _ in 0..nl {
            let s = take(5)?;
            let (day, minute, len) = (u16_(s), u16_(&s[2..]), s[4] as usize);
            let t = take(len)?;
            log.lines.push(Line { day, minute, text: String::from_utf8_lossy(t).into_owned() });
        }
        if version >= 2 {
            log.zoom = take(1)?[0];
        }
        (at == b.len()).then_some(log)
    }
}

static LOG: Mutex<Option<Log>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut Log) -> R) -> R {
    let mut g = LOG.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(Log::default))
}

/// A copy of this run's log.
pub fn get() -> Log {
    with(|l| l.clone())
}

/// Insert #15732 B26: the map zoom of this game (None: no zoom step yet, or a save with none: the ja1.cfg pick).
pub fn zoom() -> Option<u32> {
    Some(with(|l| l.zoom) as u32).filter(|&z| z != 0)
}

/// Insert #15732 B26: a zoom step: the next save keeps zoom `z` (1..255).
pub fn set_zoom(z: u32) {
    with(|l| l.zoom = z.clamp(0, 255) as u8);
}

/// A new game: an empty log.
pub fn clear() {
    with(|l| *l = Log::default());
    watch_reset();
    // A new game starts with no squad: the first hires get their JOINS lines.
    *TEAM.lock().unwrap_or_else(|e| e.into_inner()) = Some(Vec::new());
}

/// Mod on: logs `text` at `day` / `minute`.
pub fn log(day: i32, minute: i32, text: &str) {
    if crate::uirevamp::on() {
        let t = with(|l| {
            l.push(day, minute, text);
            l.lines.last().map(|x| x.text.clone()).unwrap_or_default()
        });
        crate::elog!("daylog {} {:02}:{:02} {}", day, minute / 60, minute % 60, t);
    }
}

/// Mod on: the sunrise of `day` (Log::sunrise).
pub fn sunrise(day: i32, balance: i32, price: i32) {
    watch_reset();
    if crate::uirevamp::on() {
        with(|l| l.sunrise(day, balance, price));
    }
}

/// What the tactical watch compares from one pass to the next: owned sectors (bit 0 of sector_state byte 0), guards
/// per sector (byte 4), the squad's sector and the enemies the squad sees now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snap {
    pub owned: u64,
    pub guards: [u8; 60],
    pub cur: u8,
    pub seen: u8,
}

const REC: usize = 0x200;

/// The enemies the squad sees now: enemy slots 0x28..0x4F in play with hp > 0 that a merc (slot 0..7, in play, hp >
/// 0) sees now (knowledge byte +0x13A + (slot - 0x28) = 1; types.toml `sees`; events.rs "ev sees").
pub fn seen_now(soldiers: &[u8]) -> u8 {
    let rec = |k: usize| soldiers.get(k * REC..(k + 1) * REC);
    let up = |r: &[u8]| r[0x138] != 0 && r[0x183] > 0;
    let mercs: Vec<&[u8]> = (0..8).filter_map(rec).filter(|r| up(r)).collect();
    (0..40).filter(|&i| rec(0x28 + i).is_some_and(up) && mercs.iter().any(|m| m[0x13A + i] == 1)).count() as u8
}

impl Snap {
    /// The snap of `sector_state` (60 x 9 bytes used) and `cur_sector`.
    pub fn of(sector_state: &[u8], cur_sector: u8, soldiers: &[u8]) -> Snap {
        let b = |s: usize, i: usize| sector_state.get(s * 9 + i).copied().unwrap_or(0);
        let mut g = [0u8; 60];
        for (s, v) in g.iter_mut().enumerate() {
            *v = b(s, 4);
        }
        Snap { owned: (0..60).filter(|&s| b(s, 0) & 1 != 0).fold(0, |m, s| m | 1 << s), guards: g, cur: cur_sector, seen: seen_now(soldiers) }
    }
}

/// The log lines of the changes from `old` to `new` (sectors named 1..60 as the map names them): the squad's move,
/// sectors taken and lost, guards that arrive, enemies seen (the squad saw none in the pass before; the count it
/// sees now).
pub fn changes(old: &Snap, new: &Snap) -> Vec<String> {
    let mut v = Vec::new();
    if old.cur != new.cur && old.cur < 60 && new.cur < 60 {
        v.push(format!("SQUAD MOVES FROM SECTOR {} TO {}.", old.cur as i32 + 1, new.cur as i32 + 1));
    }
    for s in 0..60 {
        let (was, is) = (old.owned >> s & 1 != 0, new.owned >> s & 1 != 0);
        if !was && is {
            v.push(format!("SECTOR {} TAKEN.", s + 1));
        } else if was && !is {
            v.push(format!("SECTOR {} LOST.", s + 1));
        }
    }
    if old.seen == 0 && new.seen > 0 && new.cur < 60 {
        let n = new.seen;
        v.push(format!("ENEMY SEEN IN SECTOR {} ({} {}).", new.cur as i32 + 1, n, if n == 1 { "SOLDIER" } else { "SOLDIERS" }));
    }
    for s in 0..60 {
        let n = new.guards[s].saturating_sub(old.guards[s]);
        if n > 0 {
            v.push(format!("{} {} IN SECTOR {}.", n, if n == 1 { "GUARD ARRIVES" } else { "GUARDS ARRIVE" }, s + 1));
        }
    }
    v
}

/// The squad of `soldiers`: per team slot (the slots before the first with +0x182 = 0, office::team_size) the
/// profile id (+0x179) and whether the merc lives (hp +0x183 > 0).
pub fn team_of(soldiers: &[u8]) -> Vec<(u8, bool)> {
    (0..8)
        .map_while(|k| soldiers.get(k * REC..(k + 1) * REC).filter(|r| r[0x182] != 0))
        .map(|r| (r[0x179], r[0x183] > 0))
        .collect()
}

/// The log lines of the squad change from `old` to `new` (`name` = the nickname of a profile id): a profile that
/// comes = "NAME JOINS THE SQUAD."; a profile that goes while it lived = "NAME LEAVES THE SQUAD." (a dead merc that
/// the day end takes from the team: no line).
pub fn team_changes(old: &[(u8, bool)], new: &[(u8, bool)], name: &dyn Fn(u8) -> String) -> Vec<String> {
    let mut v = Vec::new();
    for &(p, alive) in old {
        if alive && !new.iter().any(|&(q, _)| q == p) {
            v.push(format!("{} LEAVES THE SQUAD.", name(p)));
        }
    }
    for &(p, _) in new {
        if !old.iter().any(|&(q, _)| q == p) {
            v.push(format!("{} JOINS THE SQUAD.", name(p)));
        }
    }
    v
}

/// A 32-bit little-endian value of the Day accounts (0 past the end).
fn acc32(acc: &[u8], off: usize) -> i32 {
    acc.get(off..off + 4).map_or(0, |b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// #103 rule 10: the pay line of the day end, after Pay the day (strategic.md "The day-end accounts" step 2): the
/// day's income g_dayIncome (+0x20), the mercs' pay g_teamPay (+0x38) and the natives' wages g_nativesCost (+0x60).
/// These are the figures that left or entered the balance (g_dayNet = income - wages - pay).
pub fn pay_line(acc: &[u8]) -> String {
    let m = |v: i32| crate::mapdesk::money(v, false);
    format!("INCOME {}. MERC PAY {}. NATIVE WAGES {}.", m(acc32(acc, 0x20)), m(acc32(acc, 0x38)), m(acc32(acc, 0x60)))
}

/// #103 rule 10: the line of host op 261 natives_quit_msg (`kind` 0 / 1 = guards, 2 / 3 = tappers; `g` = its
/// number argument). The op comes inside Natives quit, after Territory and before All accounts (strategic.md "Worker
/// pool and natives who quit"): g_tappers (+0x40) still holds the tappers before the quit, so the tappers who quit =
/// g_tappers - the tappers of the owned sectors now. The game's tapper message shows the guard count (issue #2 row
/// 13); the log gives the real count. None when no one quit.
pub fn quit_line(kind: i32, g: i32, acc: &[u8], sector_state: &[u8]) -> Option<String> {
    let (n, what) = if kind <= 1 {
        (g, "GUARD")
    } else {
        let now: i32 = (0..60).filter_map(|s| sector_state.get(9 * s..9 * s + 9)).filter(|t| t[0] & 1 != 0).map(|t| t[3] as i32).sum();
        (acc32(acc, 0x40).wrapping_sub(now), "TAPPER")
    };
    match n {
        n if n <= 0 => None,
        1 => Some(format!("1 {} QUITS.", what)),
        n => Some(format!("{} {}S QUIT.", n, what)),
    }
}

/// Mod on: host op 261 (`args` = number, kind) in the world `w` logs who quit.
pub fn quit_op(day: i32, minute: i32, args: &[i32], acc: &[u8], sector_state: &[u8]) {
    if let [g, kind, ..] = *args {
        if let Some(t) = quit_line(kind, g, acc, sector_state) {
            log(day, minute, &t);
        }
    }
}

static TEAM: Mutex<Option<Vec<(u8, bool)>>> = Mutex::new(None);

/// Mod on: logs the squad changes since the last team watch (the first after a load or a new game: none). Runs at
/// each pass end, after the sunrise (the office's hires and fires) and when the day starts (fires from the map).
pub fn team_watch(day: i32, minute: i32, soldiers: &[u8], profiles: &[u8]) {
    if !crate::uirevamp::on() {
        return;
    }
    let new = team_of(soldiers);
    let old = TEAM.lock().unwrap_or_else(|e| e.into_inner()).replace(new.clone());
    if let Some(old) = old {
        let name = |p: u8| -> String {
            let b = profiles.get(p as usize * 0x5A..).unwrap_or(&[]);
            b.iter().take(15).take_while(|&&c| c != 0).map(|&c| c as char).collect()
        };
        for t in team_changes(&old, &new, &name) {
            log(day, minute, &t);
        }
    }
}

/// Mod merc_perks Probation (Insert #15515 part 5): the day log line of a fine A.I.M. takes from Smoke's pay.
pub fn probation_line(fine: i32) -> String {
    format!("A.I.M. FINES SMOKE ${fine}: PROBATION")
}

/// Probation: takes the fines of this pass from ja1logic, prints each (`probation fine profile P amount N balance B`,
/// B = the balance after the pass, `acc` = the accounts) and logs it.
pub fn probation_watch(day: i32, minute: i32, acc: &[u8]) {
    for (p, f) in ja1logic::perks::probation_take() {
        crate::elog!("probation fine profile {p} amount {f} balance {}", acc32(acc, 0x24));
        log(day, minute, &probation_line(f));
    }
}

/// Mod joke_traits Prankster (Insert #15515 part 5): the morning's mark (`prank mark profile P`) and its day log line.
pub fn prank_watch(day: i32, minute: i32, profiles: &[u8]) {
    if let Some(p) = ja1logic::perks::prank_take_new() {
        crate::elog!("prank mark profile {p}");
        let b = profiles.get(p as usize * 0x5A..).unwrap_or(&[]);
        let name: String = b.iter().take(15).take_while(|&&c| c != 0).map(|&c| c as char).collect();
        log(day, minute, &prank_line(&name));
    }
}

/// Prankster: the day log line that names the marked teammate.
pub fn prank_line(name: &str) -> String {
    format!("SMOKE PLAYED A PRANK ON {name}: SHORT FUSE TODAY")
}

static SNAP: Mutex<Option<Snap>> = Mutex::new(None);

/// A sunrise or a load: the next watch takes a new start snap (no line for what changed before).
pub fn watch_reset() {
    *SNAP.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// Mod on, at the end of each tactical pass: logs the changes since the last pass (`changes`).
pub fn watch(day: i32, minute: i32, sector_state: &[u8], cur_sector: u8, soldiers: &[u8]) {
    if !crate::uirevamp::on() {
        return;
    }
    let new = Snap::of(sector_state, cur_sector, soldiers);
    let old = SNAP.lock().unwrap_or_else(|e| e.into_inner()).replace(new.clone());
    if let Some(old) = old {
        for t in changes(&old, &new) {
            log(day, minute, &t);
        }
    }
}

/// The side file of the save at `save`: the same name with the extension DLG (DAY.SAV -> DAY.DLG).
pub fn side_path(save: &Path) -> PathBuf {
    save.with_extension("DLG")
}

/// After a save `save` was written to `path`: with `ui_revamp` on, write its side file.
pub fn after_write(path: &Path, save: &[u8]) {
    after_write_rule(path, save, crate::uirevamp::on())
}

fn after_write_rule(path: &Path, save: &[u8], on: bool) {
    if on {
        crate::savewrite::write_side(&side_path(path), &get().bytes(save));
    }
}

/// After the save bytes `save` from `path` went into the world: with `ui_revamp` on, the log of its side file (none,
/// stale or cut short: an empty log).
pub fn after_load(path: &Path, save: &[u8], soldiers: &[u8]) {
    after_load_rule(path, save, crate::uirevamp::on());
    // The loaded squad is the start of the team watch (a hire after the load gets its line).
    *TEAM.lock().unwrap_or_else(|e| e.into_inner()) = Some(team_of(soldiers));
}

/// Insert #16326 part 5: the log `l` of a copy of the world (sidesave::State) is the log again, with its squad `soldiers`.
pub fn put_back(l: &Log, soldiers: &[u8]) {
    if crate::uirevamp::on() {
        with(|g| *g = l.clone());
        watch_reset();
    }
    *TEAM.lock().unwrap_or_else(|e| e.into_inner()) = Some(team_of(soldiers));
}

fn after_load_rule(path: &Path, save: &[u8], on: bool) {
    if !on {
        return;
    }
    let l = std::fs::read(crate::iso::any_case(&side_path(path))).ok().and_then(|b| Log::parse(save, &b)).unwrap_or_default();
    with(|g| *g = l);
    watch_reset();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Log {
        let mut l = Log::default();
        l.sunrise(1, 20000, 300);
        l.push(1, 360, "Sunrise. 4 mercs on duty.");
        l.sunrise(2, 19500, 300);
        l.push(1, 1260, "Day end. Balance $19500.");
        l.sunrise(3, 19810, 320);
        l.sunrise(3, 1, 1); // a repeat of the same day: no change
        l
    }

    #[test]
    fn sunrise_closes_the_day_before() {
        let l = sample();
        assert_eq!(l.days, vec![Day { day: 1, net: -500, price: 300 }, Day { day: 2, net: 310, price: 300 }]);
        assert_eq!(l.mark, Some((3, 19810, 320)));
        // A gap (a day with no sunrise mark) closes nothing.
        let mut g = l.clone();
        g.sunrise(5, 0, 0);
        assert_eq!(g.days.len(), 2);
        assert_eq!(l.last_days(3).len(), 2);
        assert_eq!(l.last_days(1), &[Day { day: 2, net: 310, price: 300 }]);
    }

    #[test]
    fn newest_lines_first_and_upper_case() {
        let l = sample();
        let n = l.newest(6);
        assert_eq!(n[0].text, "DAY END. BALANCE $19500.");
        assert_eq!((n[1].day, n[1].minute), (1, 360));
        let mut m = Log::default();
        for k in 0..(LINES + 5) {
            m.push(1, k as i32, "x");
        }
        assert_eq!(m.lines.len(), LINES);
        assert_eq!(m.lines[0].minute, 5);
        assert_eq!(m.newest(6).len(), 6);
    }

    #[test]
    fn side_file_round_trip_and_stale() {
        let save = b"some save bytes".to_vec();
        let l = sample();
        let b = l.bytes(&save);
        assert_eq!(Log::parse(&save, &b), Some(l.clone()));
        // A side file of other save bytes, a cut-short file, extra bytes or another magic: no log.
        assert_eq!(Log::parse(b"other", &b), None);
        assert_eq!(Log::parse(&save, &b[..b.len() - 1]), None);
        assert_eq!(Log::parse(&save, &b[..10]), None, "shorter than the head");
        let mut x = b.clone();
        x.push(0);
        assert_eq!(Log::parse(&save, &x), None);
        let mut m = b.clone();
        m[0] = b'X';
        assert_eq!(Log::parse(&save, &m), None);
        // An empty log round-trips (no mark).
        assert_eq!(Log::parse(&save, &Log::default().bytes(&save)), Some(Log::default()));
        // Insert #15732 B26: the zoom round-trips; a version-1 file (no zoom byte) loads with zoom 0; version 3: none.
        let z = Log { zoom: 3, ..sample() };
        let zb = z.bytes(&save);
        assert_eq!((zb.len(), Log::parse(&save, &zb).map(|l| l.zoom)), (b.len(), Some(3)));
        let mut v1 = zb[..zb.len() - 1].to_vec();
        v1[6..8].copy_from_slice(&1u16.to_le_bytes());
        assert_eq!(Log::parse(&save, &v1), Some(sample()));
        let mut v3 = zb.clone();
        v3[6..8].copy_from_slice(&3u16.to_le_bytes());
        assert_eq!(Log::parse(&save, &v3), None);
    }


    #[test]
    fn watch_changes_name_moves_sectors_and_guards() {
        let mut st = vec![0u8; 80 * 9];
        st[47 * 9] = 1;
        st[59 * 9] = 1;
        st[59 * 9 + 4] = 2;
        let a = Snap::of(&st, 59, &[]);
        assert_eq!(a.owned, 1 << 47 | 1 << 59);
        assert!(changes(&a, &a).is_empty());
        st[48 * 9] = 1; // 49 taken
        st[47 * 9] = 0; // 48 lost
        st[59 * 9 + 4] = 5; // 3 guards arrive in 60
        st[48 * 9 + 4] = 1; // 1 guard in 49
        let b = Snap::of(&st, 48, &[]);
        assert_eq!(changes(&a, &b), ["SQUAD MOVES FROM SECTOR 60 TO 49.", "SECTOR 48 LOST.", "SECTOR 49 TAKEN.",
                                     "1 GUARD ARRIVES IN SECTOR 49.", "3 GUARDS ARRIVE IN SECTOR 60."]);
        // Guards that go (killed, sent away) and a squad with no sector: no line.
        assert!(changes(&b, &a).iter().all(|t| !t.contains("GUARD")));
        assert!(changes(&Snap::of(&st, 0xFF, &[]), &b).iter().all(|t| !t.starts_with("SQUAD")));
    }

    #[test]
    fn enemies_seen_now_and_contact_line() {
        let mut sol = vec![0u8; 0x50 * REC];
        let set = |sol: &mut Vec<u8>, k: usize, hp: u8| {
            sol[k * REC + 0x138] = 1;
            sol[k * REC + 0x183] = hp;
        };
        set(&mut sol, 0, 30);
        set(&mut sol, 1, 30);
        for k in [0x28, 0x29, 0x2A] {
            set(&mut sol, k, 20);
        }
        assert_eq!(seen_now(&sol), 0);
        sol[0x13A] = 1; // merc 0 sees enemy 0x28 now
        sol[REC + 0x13A + 1] = 1; // merc 1 sees enemy 0x29
        sol[REC + 0x13A] = 1; // and 0x28 (counted once)
        sol[0x13A + 2] = 2; // enemy 0x2A: seen before, not now
        assert_eq!(seen_now(&sol), 2);
        sol[0x29 * REC + 0x183] = 0; // a dead enemy is not counted
        assert_eq!(seen_now(&sol), 1);
        sol[0x183] = 0; // nor what a dead merc sees
        sol[REC + 0x13A] = 0;
        assert_eq!(seen_now(&sol), 0);
        let st = vec![0u8; 80 * 9];
        let a = Snap::of(&st, 47, &[]);
        let b = Snap { seen: 3, ..a.clone() };
        assert_eq!(changes(&a, &b), ["ENEMY SEEN IN SECTOR 48 (3 SOLDIERS)."]);
        assert!(changes(&b, &Snap { seen: 4, ..a.clone() }).is_empty()); // still in contact: no line
        assert_eq!(changes(&a, &Snap { seen: 1, ..a.clone() }), ["ENEMY SEEN IN SECTOR 48 (1 SOLDIER)."]);
    }

    /// Rule 6 ENEMY: the newest "ENEMY SEEN IN SECTOR n " line of the log.
    #[test]
    fn enemy_last_seen() {
        let mut l = Log::default();
        assert_eq!(l.enemy_seen(47), None);
        l.push(2, 1185, "ENEMY SEEN IN SECTOR 48 (4 SOLDIERS).");
        l.push(2, 1200, "ENEMY SEEN IN SECTOR 4 (1 SOLDIER).");
        l.push(3, 500, "ENEMY SEEN IN SECTOR 48 (2 SOLDIERS).");
        assert_eq!(l.enemy_seen(47), Some((3, 500, 2)));
        assert_eq!(l.enemy_seen(3), Some((2, 1200, 1)));
        assert_eq!(l.enemy_seen(5), None);
    }

    #[test]
    fn squad_joins_and_leaves() {
        let mut sol = vec![0u8; 8 * REC];
        for (k, (p, hp)) in [(5u8, 30u8), (9, 0), (12, 20)].iter().enumerate() {
            sol[k * REC + 0x182] = 1;
            sol[k * REC + 0x179] = *p;
            sol[k * REC + 0x183] = *hp;
        }
        sol[4 * REC + 0x182] = 1; // after an empty slot: not in the team
        let t = team_of(&sol);
        assert_eq!(t, [(5, true), (9, false), (12, true)]);
        let name = |p: u8| format!("M{}", p);
        assert!(team_changes(&t, &t, &name).is_empty());
        // 9 (dead) and 12 go, 30 comes: no line for the dead merc.
        assert_eq!(team_changes(&t, &[(5, true), (30, true)], &name), ["M12 LEAVES THE SQUAD.", "M30 JOINS THE SQUAD."]);
        // A slot move (team shift) is no change.
        assert!(team_changes(&[(5, true), (12, true)], &[(12, true), (5, true)], &name).is_empty());
    }

    #[test]
    fn side_file_name() {
        assert_eq!(side_path(Path::new("x/DAY.SAV")), Path::new("x/DAY.DLG"));
    }

    #[test]
    fn missing_side_file_loads_an_empty_log() {
        crate::sidesave::run_alone("daylog::tests::missing_side_file_loads_an_empty_log", empty_log_case);
    }

    fn empty_log_case() {
        let dir = std::env::temp_dir().join(format!("ja1_daylog_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("DAY.SAV");
        let save = b"save".to_vec();
        // Mod off: no side file is written, a load leaves the log as it is.
        with(|g| *g = sample());
        after_write_rule(&p, &save, false);
        assert!(!side_path(&p).exists());
        after_write_rule(&p, &save, true);
        clear();
        after_load_rule(&p, &save, false);
        assert_eq!(get(), Log::default());
        after_load_rule(&p, &save, true);
        assert_eq!(get(), sample());
        std::fs::remove_file(side_path(&p)).unwrap();
        after_load_rule(&p, &save, true);
        assert_eq!(get(), Log::default());
        // Insert #15732 B26 (in this test: the run's log is shared, a second test would race it): a zoom step goes
        // into the next side file; a new game clears it; the load brings it back.
        assert_eq!(zoom(), None);
        set_zoom(4);
        assert_eq!(zoom(), Some(4));
        after_write_rule(&p, &save, true);
        clear();
        assert_eq!(zoom(), None);
        after_load_rule(&p, &save, true);
        assert_eq!(zoom(), Some(4));
        std::fs::remove_file(side_path(&p)).unwrap();
        after_load_rule(&p, &save, true);
        assert_eq!(zoom(), None);
        std::fs::remove_dir_all(&dir).ok();
    }

    fn acc_with(vals: &[(usize, i32)]) -> Vec<u8> {
        let mut a = vec![0u8; 0xA8];
        for &(o, v) in vals {
            a[o..o + 4].copy_from_slice(&v.to_le_bytes());
        }
        a
    }

    #[test]
    fn pay_line_reads_the_day_figures() {
        let a = acc_with(&[(0x20, 1200), (0x38, 850), (0x60, 300), (0x2C, 50)]);
        assert_eq!(pay_line(&a), "INCOME $1200. MERC PAY $850. NATIVE WAGES $300.");
        assert_eq!(pay_line(&[]), "INCOME $0. MERC PAY $0. NATIVE WAGES $0.");
    }

    #[test]
    fn quit_line_counts_guards_and_real_tappers() {
        // Sector 0 owned with 6 tappers now, sector 1 owned with 3, sector 2 NOT owned with 9 (not counted).
        let mut st = vec![0u8; 60 * 9];
        st[0] = 1;
        st[3] = 6;
        st[9] = 1;
        st[9 + 3] = 3;
        st[18 + 3] = 9;
        // g_tappers before the quit = 15: 6 tappers quit; the game's message number (g = 2) is not used.
        let a = acc_with(&[(0x40, 15)]);
        assert_eq!(quit_line(3, 2, &a, &st), Some("6 TAPPERS QUIT.".into()));
        assert_eq!(quit_line(2, 0, &acc_with(&[(0x40, 10)]), &st), Some("1 TAPPER QUITS.".into()));
        // No tapper gone: no line.
        assert_eq!(quit_line(2, 1, &acc_with(&[(0x40, 9)]), &st), None);
        // Guards: kind 0 = one guard, kind 1 = more.
        assert_eq!(quit_line(0, 1, &a, &st), Some("1 GUARD QUITS.".into()));
        assert_eq!(quit_line(1, 4, &a, &st), Some("4 GUARDS QUIT.".into()));
        assert_eq!(quit_line(1, 0, &a, &st), None);
    }
}
