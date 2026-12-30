//! #107 mod `event_log` (Insert #15255 slice 1 + addendum #15261): an in-game log of the events of the sector.
//!
//! Read only, like events.rs and record.rs: every `ev` line that events.rs writes (`ev_out!`) also goes into a ring of
//! the last `RING` lines here; this module turns a ring line into the words the log window shows. No random number, no
//! world write, no game buffer (the quote text is decoded from the file bytes, not through the game's shared text
//! buffer).
//!
//! Words: the merc names (soldier record +0x16E), the quote text (DAYQUOTE.EDT, the balloon's text), and the game's own
//! strings for the turn and interrupt lines (JA.EXE 0x9AB2D "OPPONENTS' TURN...", 0x9AC99 "INTERRUPT!").

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// The ring holds the last 200 lines.
pub const RING: usize = 200;

/// Colours (the helpcard.rs bytes): YEL = names of speakers, hits; WORD = the words; GREY = misses and debug lines;
/// DARK = the turn head line; SHAD = the text shadow.
pub const YEL: u8 = 237;
pub const WORD: u8 = 41;
pub const GREY: u8 = 181;
pub const DARK: u8 = 7;
pub const SHAD: u8 = 8;

/// Base screen window (mock 1): x 48, y 118, 224 x 64, 7 lines.
pub const BASE: (i32, i32, i32, i32) = (48, 118, 224, 64);
/// Line height and glyph width (font 0 caps, as the H card).
pub const LINE_H: i32 = 8;
pub const CHAR_W: i32 = 4;

static PUSH: AtomicBool = AtomicBool::new(false);
static LINES: Mutex<(VecDeque<String>, u64)> = Mutex::new((VecDeque::new(), 0));
/// The team line in force before the ring's first line (its own line left the ring).
static BASE_TEAM: Mutex<Option<String>> = Mutex::new(None);

/// Whether the mod is on (live: the H card MODS page flips it).
pub fn on() -> bool {
    crate::config::on(crate::config::EVENT_LOG)
}

/// Whether the window shows (mod on and key J / the LOG WINDOW switch on).
pub fn shown() -> bool {
    on() && crate::config::on(crate::config::LOG_WINDOW)
}

/// Key J: show / hide the window; the stderr line for the log.
pub fn toggle_key() -> String {
    let now = !shown();
    let r = crate::config::live::set("log_window", now);
    format!("event log window {}{}", now as u8, if r.is_err() { " (config not written)" } else { "" })
}

/// events.rs: start (or stop) keeping lines.
pub fn keep(on: bool) {
    PUSH.store(on, Ordering::Relaxed);
}

static ROLLS_PUSHED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The roll lines pushed in this run (mods_diff run c: random lines push them out of the ring).
pub fn rolls_pushed() -> u64 {
    ROLLS_PUSHED.load(Ordering::Relaxed)
}

/// events.rs `out`: one more line. Insert #15332 part 1: the message box texts (`ev msg TEXT`) and the numbers of a
/// shot (`ev roll ...`) are `ev` lines like the others, so the recorder gets them too. The ring keeps an `ev roll` line
/// only with ROLLS on. (The `ev rnd` draw lines and the RANDOM switch went out 2026-12-05.)
pub fn push(line: &str) {
    if !PUSH.load(Ordering::Relaxed) {
        return;
    }
    let click = || std::env::var_os("JA1_CLICK_LOG").is_some();
    if let Some(t) = line.strip_prefix("ev msg ") {
        if click() {
            crate::elog!("event log msg {}", t);
        }
    } else if let Some(t) = line.strip_prefix("ev roll ") {
        if !filter().rolls {
            return;
        }
        ROLLS_PUSHED.fetch_add(1, Ordering::Relaxed);
        if click() {
            crate::elog!("event log roll {}", t);
        }
    }
    let mut g = LINES.lock().unwrap_or_else(|e| e.into_inner());
    if g.0.len() == RING {
        if let Some(l) = g.0.pop_front().filter(|l| scope(l) || is_team(l)) {
            *BASE_TEAM.lock().unwrap_or_else(|e| e.into_inner()) = is_team(&l).then_some(l);
        }
    }
    g.0.push_back(line.to_string());
    g.1 += 1;
}

/// The ring now (oldest first) and the count of lines ever pushed.
pub fn lines() -> (Vec<String>, u64) {
    let g = LINES.lock().unwrap_or_else(|e| e.into_inner());
    (g.0.iter().cloned().collect(), g.1)
}

/// Tests: empty the ring.
pub fn clear() {
    let mut g = LINES.lock().unwrap_or_else(|e| e.into_inner());
    g.0.clear();
    g.1 = 0;
    *BASE_TEAM.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// A scope line: after it the `ev team` line comes again before the first line that names a merc (events.rs
/// team_first). So the search for the team of a line ends here, and a line with no team before it is from an old log.
pub fn scope(line: &str) -> bool {
    ["ev enter ", "ev day ", "ev load ", "ev new ", "ev session "].iter().any(|p| line.starts_with(p))
}

fn is_team(line: &str) -> bool {
    line.starts_with("ev team ")
}

/// Whether `line` names a merc slot (`ev msg` holds free text).
pub fn names_merc(line: &str) -> bool {
    !line.starts_with("ev msg ")
        && line.match_indices(" merc ").any(|(i, m)| line.as_bytes().get(i + m.len()).is_some_and(|b| (b'0'..=b'7').contains(b)))
}

/// The mercs of an `ev team` line: (profile, name) per slot.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Team([Option<(u8, String)>; 8]);

impl Team {
    fn of(line: &str) -> Team {
        let mut t = Team::default();
        for f in line.split_whitespace().skip(2) {
            let mut p = f.splitn(3, ':');
            if let (Some(Ok(k)), Some(Ok(pr)), Some(n)) = (p.next().map(str::parse::<usize>), p.next().map(str::parse::<u8>), p.next()) {
                if let Some(s) = t.0.get_mut(k) {
                    *s = Some((pr, n.replace('_', " ")));
                }
            }
        }
        t
    }

    fn names(&self) -> impl Iterator<Item = String> + '_ {
        self.0.iter().flatten().map(|m| m.1.clone())
    }
}

/// The search back for the team of line `i`.
enum Before {
    Team(usize),
    /// A scope line came first: an old log, or no merc line yet.
    Nobody,
    /// The start of `lines` came first.
    Unknown,
}

/// The team line in force at `lines[i]` (that line itself counts).
fn team_at(lines: &[String], i: usize) -> Before {
    for j in (0..lines.len().min(i + 1)).rev() {
        if is_team(&lines[j]) {
            return Before::Team(j);
        }
        if scope(&lines[j]) {
            return Before::Nobody;
        }
    }
    Before::Unknown
}

/// `lines` from line `i` on, with the team line in force there as the first one (`base` = the one before `lines`).
fn cut_from(lines: &[String], i: usize, base: Option<String>) -> Vec<String> {
    let first = match team_at(lines, i) {
        Before::Team(j) if j < i => Some(lines[j].clone()),
        Before::Unknown if i < lines.len() => base,
        _ => None,
    };
    first.into_iter().chain(lines[i..].iter().cloned()).collect()
}

fn base_team() -> Option<String> {
    BASE_TEAM.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The words of a line whose `ev team` line is `team` (None = an old log: the mercs of now).
struct TeamWords<'a> {
    base: &'a dyn Words,
    team: Option<&'a Team>,
}

impl Words for TeamWords<'_> {
    fn name(&self, slot: usize) -> String {
        match self.team {
            Some(t) if slot < 8 => t.0[slot].as_ref().map_or_else(|| format!("MERC {}", slot), |m| m.1.clone()),
            _ => self.base.name(slot),
        }
    }
    fn quote(&self, slot: usize, q: i32) -> Option<String> {
        match self.team {
            Some(t) if slot < 8 => t.0[slot].as_ref().and_then(|m| self.base.quote_of(m.0, q)),
            _ => self.base.quote(slot, q),
        }
    }
    fn quote_of(&self, p: u8, q: i32) -> Option<String> {
        self.base.quote_of(p, q)
    }
    fn item(&self, t: usize) -> String {
        self.base.item(t)
    }
}

/// The kind of a ring line (the H card LOG tab filters by it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Fight,
    Shots,
    Speech,
    /// Slice 2: the message box texts (`ev msg` lines).
    Messages,
    /// Slice 2: the numbers of a shot (`ev roll` lines), under its shot line.
    Rolls,
    Walk,
    Sight,
    Ap,
    Hp,
    Items,
    /// Slice 3 part 3: the day, sector entry and load dividers; no LOG switch hides them.
    Divider,
}

impl Kind {
    pub fn debug(self) -> bool {
        !matches!(self, Kind::Fight | Kind::Shots | Kind::Rolls | Kind::Speech | Kind::Messages | Kind::Divider)
    }
}

/// The LOG tab switches (the defaults of the Insert; AI has no lines yet).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Filter {
    pub fight: bool,
    pub shots: bool,
    pub rolls: bool,
    pub speech: bool,
    pub messages: bool,
    pub debug: bool,
    pub walk: bool,
    pub sight: bool,
    pub ap: bool,
    pub hp: bool,
    pub items: bool,
    pub ai: bool,
}

impl Default for Filter {
    fn default() -> Filter {
        Filter { fight: true, shots: true, rolls: false, speech: true, messages: true, debug: false, walk: true,
                 sight: true, ap: true, hp: true, items: true, ai: true }
    }
}

/// The LOG tab switch names, in the order of `Filter::get` (the ja1.cfg `log_filter` words).
pub const SWITCHES: [&str; 12] = ["fight", "shots", "rolls", "speech", "messages", "debug", "walk", "sight", "ap", "hp",
    "items", "ai"];

impl Filter {
    /// Switch i of `SWITCHES`.
    pub fn get(&self, i: usize) -> bool {
        [self.fight, self.shots, self.rolls, self.speech, self.messages, self.debug, self.walk, self.sight, self.ap,
         self.hp, self.items, self.ai].get(i).copied().unwrap_or(false)
    }

    /// Sets switch i of `SWITCHES` (an index past the end does nothing).
    pub fn set(&mut self, i: usize, on: bool) {
        let f = match i {
            0 => &mut self.fight,
            1 => &mut self.shots,
            2 => &mut self.rolls,
            3 => &mut self.speech,
            4 => &mut self.messages,
            5 => &mut self.debug,
            6 => &mut self.walk,
            7 => &mut self.sight,
            8 => &mut self.ap,
            9 => &mut self.hp,
            10 => &mut self.items,
            11 => &mut self.ai,
            _ => return,
        };
        *f = on;
    }

    /// The ja1.cfg words: the names of the switches that are on, comma list ("none" for no switch on).
    pub fn to_words(&self) -> String {
        let on: Vec<&str> = (0..SWITCHES.len()).filter(|&i| self.get(i)).map(|i| SWITCHES[i]).collect();
        if on.is_empty() { "none".into() } else { on.join(",") }
    }

    /// The filter of ja1.cfg words `w` (each named switch on, the others off; an unknown word is skipped).
    pub fn from_words(w: &str) -> Filter {
        let mut f = Filter { fight: false, shots: false, rolls: false, speech: false, messages: false, debug: false,
                             walk: false, sight: false, ap: false, hp: false, items: false, ai: false };
        for word in w.split(',').map(|x| x.trim().to_ascii_lowercase()) {
            if let Some(i) = SWITCHES.iter().position(|s| *s == word) {
                f.set(i, true);
            }
        }
        f
    }

    pub fn passes(&self, k: Kind) -> bool {
        match k {
            Kind::Fight => self.fight,
            Kind::Shots => self.shots,
            Kind::Speech => self.speech,
            Kind::Messages => self.messages,
            Kind::Rolls => self.rolls,
            Kind::Divider => true,
            _ if !self.debug => false,
            Kind::Walk => self.walk,
            Kind::Sight => self.sight,
            Kind::Ap => self.ap,
            Kind::Hp => self.hp,
            Kind::Items => self.items,
        }
    }
}

/// One shown line: a section head (the turn) or coloured words.
#[derive(Clone, Debug, PartialEq)]
pub enum Shown {
    Head(String),
    /// Slice 3 part 3: a grey section head (the load divider).
    GreyHead(String),
    Runs(Vec<(String, u8)>),
}

/// The names and the quote text that a line needs (from the world at draw time).
pub trait Words {
    /// The name of soldier slot k (a merc's name; ENEMY / NATIVE for the others).
    fn name(&self, slot: usize) -> String;
    /// The text of quote q of soldier slot k (None: unknown).
    fn quote(&self, slot: usize, q: i32) -> Option<String>;
    /// The text of quote q of profile p.
    fn quote_of(&self, p: u8, q: i32) -> Option<String>;
    /// The short name of item row `t`.
    fn item(&self, t: usize) -> String;
}

/// "merc 2" / "native 12" / "enemy 41" at word i of `w` -> the slot.
fn slot_at(w: &[&str], i: usize) -> Option<usize> {
    match (w.get(i)?, w.get(i + 1)?.parse::<usize>().ok()?) {
        (&"merc", k @ 0..=7) | (&"native", k @ 8..=39) | (&"enemy", k @ 40..=47) => Some(k),
        _ => None,
    }
}

/// "a->b" -> (a, b).
fn arrow(s: &str) -> Option<(&str, &str)> {
    s.split_once("->")
}

/// The words of a roll line (indented two blanks under the shot line, as mock 2 of #107).
fn roll_line(t: &str) -> Option<String> {
    let w: Vec<&str> = t.split(' ').collect();
    let n = |i: usize| w.get(i).and_then(|v| v.parse::<i32>().ok());
    // hit_location: the part, the armour, the head x1.5 (no helmet took damage) or the legs half, the result.
    let loc = |i: usize| -> Option<String> {
        let (part, din, arm, out) = (n(i)?, n(i + 1)?, n(i + 2)?, n(i + 3)?);
        let mut s = match part {
            1 => "HEAD".to_string(),
            2 => "TORSO".to_string(),
            _ => "LEGS".to_string(),
        };
        if arm != 0 {
            s += &format!(", ARMOR -{}", arm);
        }
        if part == 1 && arm == 0 {
            s += " X1.5";
        } else if part == 3 {
            s += " /2";
        }
        if out != din || arm != 0 || part != 2 {
            s += &format!(" = {}", out);
        }
        Some(s)
    };
    match *w.first()? {
        "hit" => Some(format!("  TO HIT {}, ROLL {}", n(1)?, n(2)?)),
        "dmg" => {
            let mut s = format!("  DMG {} X {}/100 = {}", n(1)?, n(2)?, n(3)?);
            if w.len() >= 8 {
                s += &format!(", {}", loc(4)?);
            }
            Some(s)
        }
        "loc" => Some(format!("  {}", loc(1)?)),
        _ => None,
    }
}

/// The log word of a thrown item type (item_types kind 0x95; 136 = the baseball of merc_perks).
fn thrown_name(item: i32) -> String {
    match item {
        20 => "SMOKE BOMB".into(),
        22 => "TEAR GAS".into(),
        24 => "STUN GRENADE".into(),
        26 => "MUSTARD GAS".into(),
        28 => "GRENADE".into(),
        29 => "MOLOTOV".into(),
        93 => "ROCK".into(),
        136 => "BASEBALL".into(),
        _ => format!("ITEM {}", item),
    }
}

/// The log word of a blast kind (aim.rs blast_kind: 4, 5 tear gas, 6, 7 stun, 8, 9 mustard gas).
fn blast_name(kind: &str) -> &'static str {
    match kind {
        "4" | "5" => "TEAR GAS",
        "6" | "7" => "STUN BLAST",
        "8" | "9" => "MUSTARD GAS",
        _ => "EXPLOSION",
    }
}

/// The kind and the shown lines of ring line `line` (an empty list: the line has no log words).
pub fn render(line: &str, words: &dyn Words) -> Vec<(Kind, Shown)> {
    // Slice 2 MESSAGES: a message box text, as the box shows it (font 0 has capitals only).
    if let Some(t) = line.strip_prefix("ev msg ") {
        return vec![(Kind::Messages, Shown::Runs(vec![(t.to_uppercase(), YEL)]))];
    }
    // An `ev rnd` line of an old events.log (the RANDOM kind went out 2026-12-05): nothing.
    if line.starts_with("ev rnd ") {
        return vec![];
    }
    // Slice 2 ROLLS: `ev roll hit CH R` / `ev roll dmg B F D [PART IN ARMOUR OUT]` / `ev roll loc PART IN ARMOUR OUT`.
    if let Some(t) = line.strip_prefix("ev roll ") {
        return roll_line(t).map(|t| vec![(Kind::Rolls, Shown::Runs(vec![(t, GREY)]))]).unwrap_or_default();
    }
    let w: Vec<&str> = line.split_whitespace().collect();
    if w.first() != Some(&"ev") || w.len() < 2 {
        return vec![];
    }
    let name = |i: usize| slot_at(&w, i).map(|k| words.name(k));
    let runs = |v: Vec<(String, u8)>| Shown::Runs(v);
    let tag = |t: &str| (format!("{:<6} ", t), GREY);
    let mut out = vec![];
    match w[1] {
        "turn" => {
            if w.get(4) == Some(&"merc") {
                out.push((Kind::Fight, Shown::Head(format!("TURN {}", w.get(2).unwrap_or(&"")))));
            } else {
                out.push((Kind::Fight, Shown::Head("OPPONENTS' TURN".into())));
            }
        }
        // Slice 3 part 3 dividers. The game names a sector by its number + 1 ("SUNRISE. ... ON DUTY IN SECTOR 50.",
        // "ENEMY ATTACKING SECTOR 50!"), so the dividers do too.
        "day" => {
            // At sunrise the squad is in no sector yet (255): the divider names none.
            let s = (w.get(3) == Some(&"sector")).then(|| w.get(4).and_then(|s| s.parse::<i32>().ok())).flatten().filter(|s| (0..60).contains(s));
            let t = format!("DAY {}", w.get(2).unwrap_or(&""));
            out.push((Kind::Divider, Shown::Head(s.map_or(t.clone(), |s| format!("{}  SECTOR {}", t, s + 1)))));
        }
        "enter" => {
            if let Some(s) = w.get(3).and_then(|s| s.parse::<i32>().ok()).filter(|s| (0..60).contains(s)) {
                out.push((Kind::Divider, Shown::Head(format!("SECTOR {}", s + 1))));
            }
        }
        "load" => out.push((Kind::Divider, Shown::GreyHead("LOAD".into()))),
        "new" => out.push((Kind::Divider, Shown::Head("NEW GAME".into()))),
        "combat" => {
            let t = if w.get(2) == Some(&"on") { "FIGHT STARTS" } else { "FIGHT ENDS" };
            out.push((Kind::Fight, runs(vec![(t.into(), WORD)])));
        }
        "interrupt" => {
            if let Some(a) = name(2) {
                out.push((Kind::Fight, runs(vec![("INTERRUPT! ".into(), YEL), (a, WORD)])));
            }
        }
        "kill" => {
            if let Some(v) = name(2) {
                let mut r = vec![(v, WORD), (" DEAD".into(), YEL)];
                if w.get(4) == Some(&"by") {
                    if let Some(a) = name(5) {
                        r.push((format!(", BY {}", a), WORD));
                    }
                }
                out.push((Kind::Fight, runs(r)));
            }
        }
        "shot" => {
            // (more than one bullet: ` n N`, a hit also ` dmg D+D`, after the AP) ev shot A -> B hit N hp x->y ap a->b | ev shot A -> B miss ap .. | ev shot A -> tile T miss ap ..
            let Some(a) = name(2) else { return out };
            // (#143 part 4: ` id N` can stand after the word `throw`)
            let verb = match (w.contains(&"throw"), name(5).is_some()) {
                (false, _) => "SHOOTS",
                (true, true) => "THROWS AT",
                (true, false) => "THROWS",
            };
            let mut r = vec![(format!("{} {}", a, verb), WORD)];
            match (name(5), w.iter().position(|s| *s == "hit")) {
                (Some(b), Some(i)) => {
                    r[0].0 += &format!(" {}: ", b);
                    // Insert #15712: a hit that armour stopped whole: `hit 0 ... armor`.
                    let armor = if w.contains(&"armor") { " (ARMOR)" } else { "" };
                    let after = |k: &str| w.iter().position(|s| *s == k).and_then(|i| w.get(i + 1));
                    r.push((match (after("n"), after("dmg")) {
                        (Some(n), Some(d)) => format!("{} OF {} HIT, {}{}", d.split('+').count(), n, d.replace('+', " + "), armor),
                        _ => format!("HIT {}{}", w.get(i + 1).unwrap_or(&""), armor),
                    }, YEL));
                }
                (Some(b), None) => {
                    r[0].0 += &format!(" {}: ", b);
                    r.push(("MISS".into(), GREY));
                }
                (None, _) => {
                    r[0].0 += ": ";
                    r.push(("MISS".into(), GREY));
                }
            }
            out.push((Kind::Shots, runs(r)));
            if let Some((p, n)) = w.iter().position(|s| *s == "ap").and_then(|i| arrow(w.get(i + 1)?)) {
                out.push((Kind::Ap, runs(vec![tag("AP"), (format!("{} {} TO {}", a, p, n), GREY)])));
            }
        }
        "melee" => {
            // ev melee A -> B hit|miss chance C roll R ap P->Q | ev melee A -> tile T miss ap P->Q
            let Some(a) = name(2) else { return out };
            let mut r = vec![(name(5).map_or(format!("{} STRIKES: ", a), |b| format!("{} STRIKES {}: ", a, b)), WORD)];
            r.push(if w.contains(&"hit") { ("HIT".into(), YEL) } else { ("MISS".into(), GREY) });
            out.push((Kind::Shots, runs(r)));
            let after = |k: &str| w.iter().position(|s| *s == k).and_then(|i| w.get(i + 1));
            if let (Some(c), Some(n)) = (after("chance"), after("roll")) {
                out.push((Kind::Rolls, runs(vec![(format!("  TO HIT {}, ROLL {}", c, n), GREY)])));
            }
            if let Some((p, n)) = after("ap").and_then(|v| arrow(v)) {
                out.push((Kind::Ap, runs(vec![tag("AP"), (format!("{} {} TO {}", a, p, n), GREY)])));
            }
        }
        "say" => {
            let (Some(k), Some(q)) = (slot_at(&w, 2), w.get(5).and_then(|q| q.parse::<i32>().ok())) else { return out };
            let text = words.quote(k, q).unwrap_or_else(|| format!("QUOTE {}", q));
            out.push((Kind::Speech, runs(vec![(format!("{}: ", words.name(k)), YEL), (text, WORD)])));
        }
        "line" => {
            // ev line merc K dg Q TEXT (mod dg_lines, sound.rs dg_line_step)
            if let Some(k) = slot_at(&w, 2).filter(|_| w.get(6).is_some_and(|t| !t.is_empty())) {
                out.push((Kind::Speech, runs(vec![(format!("{}: ", words.name(k)), YEL), (w[6..].join(" "), WORD)])));
            }
        }
        "walk" => {
            // ev walk A f -> t [water]
            if let (Some(a), Some(f), Some(t)) = (name(2), w.get(4), w.get(6)) {
                out.push((Kind::Walk, runs(vec![tag("WALK"), (format!("{} {} TO {}", a, f, t), GREY)])));
            }
        }
        "sees" | "loses" => {
            if let (Some(a), Some(b)) = (name(2), name(4)) {
                out.push((Kind::Sight, runs(vec![tag(&w[1].to_uppercase()), (format!("{}: {}", a, b), GREY)])));
            }
        }
        "health" => {
            // ev health A hp max wounds
            if let (Some(a), Some(h), Some(m)) = (name(2), w.get(4), w.get(5)) {
                out.push((Kind::Hp, runs(vec![tag("HP"), (format!("{} {} OF {}", a, h, m), GREY)])));
            }
        }
        "hit" if w.contains(&"armor") => {
            // Insert #15712: ev hit A by B hp x->x armor (a shot whose victim did not match; armour took it whole).
            if let (Some(a), Some(b)) = (name(2), name(5)) {
                out.push((Kind::Shots, runs(vec![(format!("{} SHOOTS {}: ", b, a), WORD), ("HIT 0 (ARMOR)".into(), YEL)])));
            }
        }
        "hurt" | "hit" => {
            // ev hurt A hp x->y [tile T] | ev hit A by B hp x->y
            let i = w.iter().position(|s| *s == "hp");
            if let (Some(a), Some((x, y))) = (name(2), i.and_then(|i| arrow(w.get(i + 1)?))) {
                out.push((Kind::Hp, runs(vec![tag("HP"), (format!("{} {} TO {}", a, x, y), GREY)])));
            }
        }
        "pickup" | "drop" => {
            if let (Some(a), Some(it)) = (name(2), w.get(5)) {
                out.push((Kind::Items, runs(vec![tag(&w[1].to_uppercase()), (format!("{} ITEM {}", a, it), GREY)])));
            }
        }
        "throw" | "dud" => {
            // ev throw A item I tile T | ev dud A item I tile T (it did not go off)
            if let (Some(a), Some(i)) = (name(2), w.get(5).and_then(|i| i.parse::<i32>().ok())) {
                let r = if w[1] == "throw" {
                    vec![(format!("{} THROWS: ", a), WORD), (thrown_name(i), YEL)]
                } else {
                    vec![(format!("{}: ", thrown_name(i)), WORD), ("DUD".into(), GREY)]
                };
                out.push((Kind::Fight, runs(r)));
            }
        }
        "blast" => {
            // ev blast tile T kind K [by A]
            let Some(k) = w.get(5) else { return out };
            let mut r = vec![(blast_name(k).to_string(), YEL)];
            if let Some(a) = (w.get(6) == Some(&"by")).then(|| name(7)).flatten() {
                r.push((format!(", BY {}", a), WORD));
            }
            out.push((Kind::Fight, runs(r)));
        }
        "blasted" => {
            // ev blasted B kind K dmg D stun S [item I cond X->Y]
            if let (Some(b), Some(k)) = (name(2), w.get(5)) {
                out.push((Kind::Fight, runs(vec![(format!("{} HITS ", blast_name(k)), WORD), (b.clone(), YEL)])));
                if let Some((x, y)) = w.get(13).and_then(|v| arrow(v)).filter(|(x, y)| x != y) {
                    out.push((Kind::Items, runs(vec![tag("WEAR"), (format!("{} {} TO {}", b, x, y), GREY)])));
                }
            }
        }
        "jam" => {
            if let Some(a) = name(2) {
                out.push((Kind::Fight, runs(vec![(format!("{}: ", a), WORD), ("GUN JAMMED".into(), YEL)])));
            }
        }
        "unjam" => {
            if let Some(a) = name(2) {
                let t = if w.last() == Some(&"ok") { ("JAM CLEARED".into(), YEL) } else { ("JAM NOT CLEARED".into(), GREY) };
                out.push((Kind::Fight, runs(vec![(format!("{}: ", a), WORD), t])));
            }
        }
        "found" | "plant" | "disarm" => {
            // ev found A [item I] tile T | ev plant A item I tile T | ev disarm A item I tile T chance C roll R ok|fail|safe
            let Some(a) = name(2) else { return out };
            let what = match w.get(5).filter(|_| w.get(4) == Some(&"item")).and_then(|i| i.parse::<i32>().ok()) {
                Some(17) => "MINE".to_string(),
                Some(i) if matches!(i, 20 | 22 | 24 | 26 | 28 | 29) => thrown_name(i),
                _ => "EXPLOSIVE".to_string(),
            };
            let r = match (w[1], w.last()) {
                ("found", _) => vec![(format!("{} FINDS: ", a), WORD), (what, YEL)],
                ("plant", _) => vec![(format!("{} PLANTS: ", a), WORD), (what, YEL)],
                (_, Some(&"ok")) => vec![(format!("{}: ", a), WORD), (format!("{} DISARMED", what), YEL)],
                _ => vec![(format!("{}: ", a), WORD), (format!("{} NOT DISARMED", what), GREY)],
            };
            out.push((Kind::Fight, runs(r)));
            if let (Some(c), Some(n), "disarm") = (w.get(9), w.get(11), w[1]) {
                out.push((Kind::Rolls, runs(vec![(format!("  CHANCE {}, ROLL {}", c, n), GREY)])));
            }
        }
        "lockpick" => {
            // ev lockpick A door|safe tile T skill S need N kit X->Y ok|fail
            if let Some(a) = name(2) {
                let t = if w.last() == Some(&"ok") { ("LOCK PICKED".into(), YEL) } else { ("LOCK NOT PICKED".into(), GREY) };
                out.push((Kind::Fight, runs(vec![(format!("{}: ", a), WORD), t])));
                if let (Some(s), Some(n)) = (w.get(8), w.get(10)) {
                    out.push((Kind::Rolls, runs(vec![(format!("  SKILL {}, LOCK {}", s, n), GREY)])));
                }
            }
        }
        "repair" | "gunkit" => {
            // ev repair A for B item I cond X->Y points N [unjam] | ev gunkit A item I cond X->Y [unjam]
            let after = |k: &str| w.iter().position(|s| *s == k).and_then(|i| w.get(i + 1));
            if let (Some(a), Some(i), Some((x, y))) = (name(2), after("item").and_then(|i| i.parse().ok()), after("cond").and_then(|v| arrow(v))) {
                let jam = if w.contains(&"unjam") { ", JAM CLEARED" } else { "" };
                let cond = if x == y { String::new() } else { format!(", {} TO {}", x, y) };
                out.push((Kind::Fight, runs(vec![(format!("{} REPAIRS: ", a), WORD), (format!("{}{}{}", words.item(i), cond, jam), YEL)])));
            }
        }
        "reload" => {
            if let (Some(a), Some(n)) = (name(2), w.get(5)) {
                out.push((Kind::Items, runs(vec![tag("RELOAD"), (format!("{} ROUNDS {}", a, n), GREY)])));
            }
        }
        "ammo" => {
            if let Some(a) = name(2) {
                out.push((Kind::Items, runs(vec![tag("AMMO"), (format!("{} OUT", a), GREY)])));
            }
        }
        _ => {}
    }
    out
}

/// Words of `runs` cut into lines of at most `chars` characters (a long quote goes on in the next lines, indented by
/// 2).
pub fn wrap(runs: &[(String, u8)], chars: usize) -> Vec<Vec<(String, u8)>> {
    let mut lines = vec![vec![]];
    let w = crate::glyphs::text_w;
    let (max, indent) = (chars as i32 * CHAR_W, 2 * CHAR_W);
    let mut col = 0;
    for (s, c) in runs {
        let mut first = true;
        for word in s.split(' ') {
            let piece = if first { word.to_string() } else { format!(" {}", word) };
            first = false;
            if col + w(&piece) > max && col > indent {
                lines.push(vec![("  ".to_string(), *c)]);
                col = indent;
                let p = piece.trim_start().to_string();
                col += w(&p);
                lines.last_mut().unwrap().push((p, *c));
                continue;
            }
            col += w(&piece);
            lines.last_mut().unwrap().push((piece, *c));
        }
    }
    lines
        .into_iter()
        .map(|l| {
            let mut out: Vec<(String, u8)> = vec![];
            for (s, c) in l {
                match out.last_mut() {
                    Some(p) if p.1 == c => p.0 += &s,
                    _ => out.push((s, c)),
                }
            }
            out
        })
        .collect()
}

/// Insert #15332 part 4: how far back the window reads (H card LOG tab SPAN, ja1.cfg `log_span`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Span {
    /// This turn and the 2 turns before (out of a fight = SECTOR).
    Turn,
    /// From the last sector entry.
    Sector,
    /// From the last day start.
    Day,
    /// From the start of events.log.
    All,
}

impl Span {
    pub const EACH: [Span; 4] = [Span::Turn, Span::Sector, Span::Day, Span::All];

    /// The ja1.cfg word.
    pub fn word(self) -> &'static str {
        match self {
            Span::Turn => "turn",
            Span::Sector => "sector",
            Span::Day => "day",
            Span::All => "all",
        }
    }

    /// The span of a ja1.cfg word; another word = SECTOR (the default).
    pub fn from_word(w: &str) -> Span {
        Span::EACH.iter().copied().find(|s| s.word().eq_ignore_ascii_case(w.trim())).unwrap_or(Span::Sector)
    }
}

/// The index of the newest `ev combat on` line when `lines` end inside a fight; Some(None) = not in a fight (an
/// `ev combat off` or a sector entry comes first, back from the end); None = `lines` do not tell.
fn fight_start(lines: &[String]) -> Option<Option<usize>> {
    for (i, l) in lines.iter().enumerate().rev() {
        if l.starts_with("ev combat on ") {
            return Some(Some(i));
        }
        // (a load into a fight writes `ev combat on` after it)
        if ["ev combat off ", "ev enter ", "ev load ", "ev new "].iter().any(|p| l.starts_with(p)) {
            return Some(None);
        }
    }
    None
}

/// The number after the word `key` in `line`.
fn num(line: &str, key: &str) -> Option<i32> {
    let mut w = line.split(' ').skip_while(|w| *w != key);
    w.nth(1)?.parse().ok()
}

/// The start of the DAY or SECTOR span: the newest `ev day` / `ev enter` line, or a new game. A load into another day
/// or sector than the lines before it starts the span too (such a load gives no `ev day` line, and `ev enter` only when
/// the sector loads again).
fn last_start(lines: &[String], s: Span) -> Option<usize> {
    let (head, key) = if s == Span::Day { ("ev day ", "day") } else { ("ev enter ", "sector") };
    // The oldest load of a row of loads with the same day / sector, and that number.
    let mut load: Option<(usize, i32)> = None;
    for (i, l) in lines.iter().enumerate().rev() {
        let new = l.starts_with("ev new ");
        let at_load = l.starts_with("ev load ");
        if !(new || at_load || l.starts_with(head) || s == Span::Day && l.starts_with("ev save ")) {
            continue;
        }
        let n = num(l, key);
        if let (Some((j, m)), Some(n)) = (load, n) {
            if m != n {
                return Some(j);
            }
        }
        if new || l.starts_with(head) {
            return Some(i);
        }
        if let (true, Some(n)) = (at_load, n) {
            load = Some((i, n));
        }
    }
    None
}

/// The index of the first line of span `s` in `lines` (oldest first). `whole` = `lines` are all of events.log: a
/// start that is not there is the file start. Else None = the start is not in `lines` (read events.log).
/// TURN: the third newest merc turn line of the fight (this turn + the 2 before), else the fight start.
pub fn span_start(lines: &[String], s: Span, whole: bool) -> Option<usize> {
    let r = match s {
        Span::Turn => match fight_start(lines) {
            Some(Some(c)) => {
                let turns: Vec<usize> = (c + 1..lines.len()).rev()
                    .filter(|&i| lines[i].starts_with("ev turn ") && lines[i].ends_with(" side merc")).take(3).collect();
                Some(if turns.len() == 3 { turns[2] } else { c })
            }
            Some(None) => return span_start(lines, Span::Sector, whole),
            None if whole => return span_start(lines, Span::Sector, whole),
            None => None,
        },
        Span::Sector | Span::Day => last_start(lines, s),
        Span::All => None,
    };
    r.or(whole.then_some(0))
}

/// The lines of span `s`: from the ring when it holds the span start, else from `file` (all of events.log; None =
/// no file: the whole ring).
pub fn span_lines(ring: &[String], s: Span, file: impl FnOnce() -> Option<Vec<String>>) -> Vec<String> {
    if let Some(i) = span_start(ring, s, false) {
        return cut_from(ring, i, base_team());
    }
    match file() {
        Some(f) => cut_from(&f, span_start(&f, s, true).unwrap_or(0), None),
        None => cut_from(ring, 0, base_team()),
    }
}

/// The window lines of `ring` (oldest first) under `f`, wrapped to `chars`; `back` ring lines at the end are left out
/// (scrolled back). Newest line last.
pub fn view(ring: &[String], f: &Filter, words: &dyn Words, chars: usize, back: usize) -> Vec<Shown> {
    let end = ring.len().saturating_sub(back);
    let mut out = vec![];
    let mut team = None;
    for l in &ring[..end] {
        next_team(&mut team, l);
        out.extend(view_line(l, f, &TeamWords { base: words, team: team.as_ref() }, chars));
    }
    out
}

/// The team after line `l`, from the one before it.
fn next_team(team: &mut Option<Team>, l: &str) {
    if is_team(l) {
        *team = Some(Team::of(l));
    } else if scope(l) {
        *team = None;
    }
}

/// The window lines of one ring line.
fn view_line(l: &str, f: &Filter, words: &dyn Words, chars: usize) -> Vec<Shown> {
    let mut out = vec![];
    for (_, s) in render(l, words).into_iter().filter(|x| f.passes(x.0)) {
        match s {
            Shown::Runs(r) => out.extend(wrap(&r, chars).into_iter().map(Shown::Runs)),
            h => out.push(h),
        }
    }
    out
}

/// The window's scroll place: `back` = ring lines left out at the end; `seen` = the push count at the last draw (a new
/// line while scrolled back does not move the view).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scroll {
    pub back: usize,
    pub seen: u64,
    /// Insert #15332 part 5: the lines that came while scrolled back (the yellow `N NEW` line); 0 at the end.
    pub new: u64,
}

impl Scroll {
    /// A draw with push count `count`: scrolled back, the new lines add to `back` (the view stays).
    pub fn follow(&mut self, count: u64, ring_len: usize) {
        if self.back > 0 {
            let d = count.saturating_sub(self.seen);
            self.back += d as usize;
            self.new += d;
        }
        self.back = self.back.min(ring_len.saturating_sub(1));
        if self.back == 0 {
            self.new = 0;
        }
        self.seen = count;
    }

    /// The mouse wheel over the window: up = one line back, down = one line on.
    pub fn wheel(&mut self, down: bool, ring_len: usize) {
        self.back = if down { self.back.saturating_sub(1) } else { (self.back + 1).min(ring_len.saturating_sub(1)) };
    }
}

thread_local! {
    static SCROLL: std::cell::Cell<Scroll> = const { std::cell::Cell::new(Scroll { back: 0, seen: 0, new: 0 }) };
    static QUOTES: std::cell::RefCell<Option<Vec<u8>>> = const { std::cell::RefCell::new(None) };
    /// The window's place on the screen in the last tactical frame (None: not drawn): the pointer hole.
    static HOLE: std::cell::Cell<Option<(i32, i32, i32, i32)>> = const { std::cell::Cell::new(None) };
}

static FILTER: Mutex<Option<Filter>> = Mutex::new(None);

/// The LOG tab switches now (the first read takes the ja1.cfg `log_filter` line, else the defaults).
pub fn filter() -> Filter {
    let mut g = FILTER.lock().unwrap_or_else(|e| e.into_inner());
    *g.get_or_insert_with(|| crate::config::log_filter().map_or_else(Filter::default, |w| Filter::from_words(&w)))
}

/// The LOG tab flips switch i of `SWITCHES`: the new value, and the ja1.cfg line is written (Err: not written, the
/// flip holds for this run).
pub fn flip(i: usize) -> (bool, std::io::Result<()>) {
    let mut f = filter();
    let now = !f.get(i);
    f.set(i, now);
    *FILTER.lock().unwrap_or_else(|e| e.into_inner()) = Some(f);
    if SWITCHES.get(i) == Some(&"debug") {
        // Read the span again at the next draw, from events.log.
        SRC.with(|c| *c.borrow_mut() = None);
        FILE_NEXT.with(|x| x.set(true));
    }
    (now, crate::config::set_log_filter_in_file(&f.to_words()))
}

/// The mouse wheel over the window.
pub fn wheel(down: bool) {
    // Part 4: the scroll runs over the span's lines (the window's source), else the ring.
    let src = SRC.with(|c| c.borrow().as_ref().map(|s| s.lines.len()));
    SCROLL.with(|s| {
        let mut v = s.get();
        match src {
            // Bug 12-04: one wheel step = one shown line; no step up when nothing more shows above the top row.
            Some(n) => {
                let (up, dn) = STEP.with(|x| x.get());
                v.back = if down { v.back.saturating_sub(dn) } else { (v.back + up).min(n.saturating_sub(1)) };
            }
            None => v.wheel(down, lines().0.len()),
        }
        s.set(v);
    });
}

/// Insert #15332 part 5: a left press on the scroll bar at `dy` px inside a window `h` high: above the thumb = one
/// page back, below it = one page on (a page = the shown source lines). (old `back`, new `back`, page), or None (on
/// the thumb).
pub fn bar_press(dy: i32, h: i32) -> Option<(usize, usize, usize)> {
    let (len, at) = BAR.with(|b| b.get());
    let (top, tl) = thumb(len, at, h - 8);
    let page = (at.1 - at.0).max(1);
    let up = dy - 4 < top;
    if !up && dy - 4 < top + tl {
        return None;
    }
    // Bug 12-04: no page up when nothing more shows above the top row.
    let more = STEP.with(|x| x.get()).0 > 0;
    SCROLL.with(|s| {
        let mut v = s.get();
        let old = v.back;
        v.back = if up && more { (v.back + page).min(len.saturating_sub(1)) } else if up { v.back } else { v.back.saturating_sub(page) };
        s.set(v);
        Some((old, v.back, page))
    })
}

thread_local! {
    /// Part 5: the merc filter (his name: his slot changes when a merc leaves), None = all lines (this run only).
    static MERC: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
    /// The text runs of the last draw: (y, x0, x1, text) inside the window (the name clicks).
    static HITS: std::cell::RefCell<Vec<(i32, i32, i32, String)>> = const { std::cell::RefCell::new(Vec::new()) };
    /// The first merc name run printed for JA1_LOG_SRC (y x0 x1 NAME).
    static LAST_NAME: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
    /// The merc names at the last window_lines: slots 0..7 now, then the teams of the shown lines.
    static NAMES: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The lines of the merc `name`: each line that names him (shooter, target, speaker, ...), the roll lines under his
/// shots, the turn heads and dividers, and the team lines (the view needs them). `take` reads only the new lines of the
/// source: a long ALL span is not read again at each draw.
struct Mine {
    name: String,
    lines: Vec<String>,
    /// The source lines read.
    read: usize,
    team: Option<Team>,
    rolls: bool,
}

impl Mine {
    fn new(name: &str) -> Mine {
        Mine { name: name.into(), lines: vec![], read: 0, team: None, rolls: false }
    }

    fn take(&mut self, src: &[String], words: &dyn Words) {
        for l in &src[self.read.min(src.len())..] {
            next_team(&mut self.team, l);
            if l.starts_with("ev roll ") {
                if self.rolls {
                    self.lines.push(l.clone());
                }
                continue;
            }
            let w: Vec<&str> = l.split(' ').collect();
            let who = TeamWords { base: words, team: self.team.as_ref() };
            let his = names_merc(l) && (0..w.len()).any(|i| slot_at(&w, i).is_some_and(|k| k < 8 && who.name(k) == self.name));
            self.rolls = his && l.starts_with("ev shot ");
            if his || is_team(l) || scope(l) || l.starts_with("ev turn ") {
                self.lines.push(l.clone());
            }
        }
        self.read = src.len();
    }
}

/// Whether `t` is a merc name of the last draw: its place in `NAMES`.
fn name_place(t: &str) -> Option<usize> {
    NAMES.with(|n| n.borrow().iter().position(|x| !x.is_empty() && !x.starts_with("MERC ") && x == t))
}

/// The header line of the merc filter: the name (yellow) and X.
pub fn merc_head(name: &str) -> Shown {
    Shown::Runs(vec![(name.to_string(), YEL), ("  X".to_string(), WORD)])
}

/// Part 5: a left press at (dx, dy) inside the window on a text run: a merc name = only his lines; the X of the header
/// = all lines again. The stderr words, or None (no name there).
pub fn name_press(dx: i32, dy: i32) -> Option<String> {
    let t = HITS.with(|h| h.borrow().iter().find(|r| (r.0 - 1..r.0 + LINE_H - 1).contains(&dy) && (r.1..r.2).contains(&dx))
        .map(|r| r.3.clone()))?;
    let set = |m: Option<String>| {
        MERC.with(|c| *c.borrow_mut() = m);
        SCROLL.with(|s| s.set(Scroll { back: 0, seen: s.get().seen, new: 0 }));
    };
    if t.trim() == "X" && merc_filter().is_some() {
        set(None);
        return Some("off".to_string());
    }
    let name = t.trim().trim_end_matches(':').trim();
    let k = name_place(name)?;
    set(Some(name.to_string()));
    Some(format!("{} {}", k, name))
}

/// Part 5: the name of the merc filter (None = all lines).
pub fn merc_filter() -> Option<String> {
    MERC.with(|m| m.borrow().clone())
}

/// Part 5: Esc while the filter is on = all lines again (scroll to the end). True when a filter was on.
pub fn clear_merc() -> bool {
    if merc_filter().is_none() {
        return false;
    }
    MERC.with(|c| *c.borrow_mut() = None);
    SCROLL.with(|s| s.set(Scroll { back: 0, seen: s.get().seen, new: 0 }));
    true
}

/// The merc name runs of the last draw (y, x0, x1, NAME) inside the window: JA1_LOG_SRC prints them for the smoke.
pub fn name_runs() -> Vec<(i32, i32, i32, String)> {
    HITS.with(|h| h.borrow().iter().filter(|r| name_place(r.3.trim().trim_end_matches(':').trim()).is_some()).cloned().collect())
}

/// The `N NEW` line (yellow) for `n` new lines.
pub fn new_line(n: u64) -> Shown {
    Shown::Runs(vec![(format!("{} NEW", n), YEL)])
}

/// Part 5: a left press at `dy` px inside a window `h` high (not on the bar): on the `N NEW` line (the bottom row,
/// while new lines wait) the view goes to the newest line. The count of new lines it showed, or None.
pub fn new_press(dy: i32, h: i32) -> Option<u64> {
    let rows = (h - 8) / LINE_H;
    if !(5 + (rows - 1) * LINE_H..5 + rows * LINE_H).contains(&dy) {
        return None;
    }
    to_end()
}

/// The view goes to the newest line (the `N NEW` line or the End key): the new-line count it cleared, or None (no
/// `N NEW` line).
pub fn to_end() -> Option<u64> {
    SCROLL.with(|s| {
        let mut v = s.get();
        let n = v.new;
        if n == 0 {
            return None;
        }
        (v.back, v.new) = (0, 0);
        s.set(v);
        Some(n)
    })
}

/// The pointer hole: the window rect of the last frame (frame pixels on the base screen).
pub fn set_hole(r: Option<(i32, i32, i32, i32)>) {
    HOLE.with(|h| h.set(r));
}

pub fn hole() -> Option<(i32, i32, i32, i32)> {
    HOLE.with(|h| h.get())
}

/// Whether pixel (x, y) lies in the hole.
pub fn in_hole(x: i32, y: i32) -> bool {
    hole().is_some_and(|(hx, hy, w, h)| (hx..hx + w).contains(&x) && (hy..hy + h).contains(&y))
}

/// The words of the world `soldiers` (48 records of 0x200 bytes); `quotes` = DAYQUOTE.EDT.
pub struct WorldWords<'a> {
    pub soldiers: &'a [u8],
    pub quotes: &'a [u8],
    /// The short names of the item rows, 15 bytes each (invdraw.rs `item_names`).
    pub items: &'a [u8],
}

impl Words for WorldWords<'_> {
    fn name(&self, slot: usize) -> String {
        match slot {
            0..=7 => {
                let r = self.soldiers.get(slot * 0x200 + 0x16E..slot * 0x200 + 0x16E + 9).unwrap_or(&[]);
                let n: String = r.iter().take_while(|&&b| b != 0).map(|&b| (b as char).to_ascii_uppercase()).collect();
                if n.is_empty() { format!("MERC {}", slot) } else { n }
            }
            8..=39 => "NATIVE".into(),
            _ => "ENEMY".into(),
        }
    }

    fn quote(&self, slot: usize, q: i32) -> Option<String> {
        self.quote_of(*self.soldiers.get(slot * 0x200 + 0x179)?, q)
    }

    fn quote_of(&self, p: u8, q: i32) -> Option<String> {
        let at = (33 * p as usize + q.clamp(0, 32) as usize) * 200;
        quote_words(p, self.quotes.get(at..at + 200)?)
    }

    fn item(&self, t: usize) -> String {
        let r = self.items.get(15 * t..15 * t + 15).unwrap_or(&[]);
        let n: String = r.iter().take_while(|&&b| b != 0).map(|&b| (b as char).to_ascii_uppercase()).collect();
        if n.trim().is_empty() { format!("ITEM {}", t) } else { n.trim().into() }
    }
}

/// The log words of a 200-byte quote record of profile `p` (None: no text).
pub fn quote_words(p: u8, rec: &[u8]) -> Option<String> {
    let t = crate::aim::decode(rec);
    // Ivan (profile 18) speaks Russian: some letters stand in the bytes of ASCII signs, some above 0x7E.
    if p == 18 {
        let s = crate::spellfix::letters(&t).split_whitespace().collect::<Vec<_>>().join(" ");
        return (!s.is_empty()).then_some(s);
    }
    let s: String = t.iter().filter(|&&b| (0x20..0x7F).contains(&b)).map(|&b| (b as char).to_ascii_uppercase()).collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    (!s.is_empty()).then_some(s)
}

/// DAYQUOTE.EDT (read once).
pub fn quotes(iso: &str, exe: &str) -> Vec<u8> {
    QUOTES.with(|q| q.borrow_mut().get_or_insert_with(|| crate::aim::edt(iso, exe, "DAYQUOTE.EDT")).clone())
}

/// The window lines for a window of `rows` lines and `chars` characters, now (the scroll follows the ring).
pub fn window_lines(words: &dyn Words, rows: usize, chars: usize) -> Vec<Shown> {
    let (ring, count) = lines();
    let span = span();
    SRC.with(|c| {
        let mut c = c.borrow_mut();
        let now = crate::dostime::Instant::now();
        let fresh = c.as_mut().and_then(|s| s.go_on(span, &ring, count, now)).is_some();
        if !fresh {
            let file = || crate::record::events_path().and_then(|p| file_tail(&p, span));
            // After a DEBUG flip: from events.log, not the ring (no file: the ring).
            let lines = if FILE_NEXT.with(|x| x.replace(false)) {
                match file() {
                    Some(f) => cut_from(&f, span_start(&f, span, true).unwrap_or(0), None),
                    None => span_lines(&ring, span, || None),
                }
            } else {
                span_lines(&ring, span, file)
            };
            // The clock after the read: a slow read (events.log over sshfs) must not start the next draw with a read
            // again (bug 12-04: J froze the game, then it stuttered while the window showed).
            *c = Some(Src { span, lines, count, drawn: crate::dostime::Instant::now(), mine: None });
            if std::env::var_os("JA1_LOG_SRC").is_some() {
                // Part 4b test (validate/smoke_play window_event_log): each source line is one events.log line, in order.
                let l = &c.as_ref().unwrap().lines;
                crate::elog!("event log src {} lines {}", span.word(), l.len());
                for x in l {
                    crate::elog!("event log srcline {}", x);
                }
            }
        }
        let src = c.as_mut().unwrap();
        let (back, new) = SCROLL.with(|s| {
            let mut v = s.get();
            v.follow(count, src.lines.len());
            s.set(v);
            (v.back, v.new)
        });
        // Part 5: the merc filter: that merc's lines under a `NAME X` header line.
        let merc = merc_filter();
        let lines: &[String] = match &merc {
            Some(n) => {
                if src.mine.as_ref().is_none_or(|m| m.name != *n) {
                    src.mine = Some(Mine::new(n));
                }
                let m = src.mine.as_mut().unwrap();
                m.take(&src.lines, words);
                &m.lines
            }
            None => &src.lines,
        };
        // Part 5: scrolled back with new lines: the bottom row is the yellow `N NEW` line.
        let rows = rows.saturating_sub(merc.is_some() as usize);
        let f = filter();
        let shown_rows = rows - (new > 0) as usize;
        let (mut v, at, cut) = view_tail_cut(lines, &f, words, chars, back, shown_rows);
        NAMES.with(|n| {
            let mut n = n.borrow_mut();
            *n = (0..8).map(|k| words.name(k)).collect();
            let first = match team_at(lines, at.0) {
                Before::Team(j) => Some(j),
                _ => None,
            };
            for j in first.into_iter().chain((at.0..at.1).filter(|&j| is_team(&lines[j]))) {
                n.extend(Team::of(&lines[j]).names());
            }
        });
        // Bug 12-04: the wheel steps (a hidden line, e.g. under a LOG switch, is no step). The scan above the top row
        // runs again only when the shown part, the source or the filter changes.
        let shows = |l: &str| !view_line(l, &f, words, chars).is_empty();
        let key = (lines.len(), at, f.to_words(), merc.clone(), chars, shown_rows);
        let above = ABOVE.with(|c| {
            let mut c = c.borrow_mut();
            if let Some((_, a)) = c.as_ref().filter(|(k, _)| *k == key) {
                return *a;
            }
            let a = lines[..at.0].iter().rev().any(|l| shows(l));
            *c = Some((key, a));
            a
        });
        STEP.with(|x| x.set(scroll_steps(lines, at, back, cut || above, shows)));
        if new > 0 {
            v.push(new_line(new));
        }
        if let Some(n) = merc {
            v.insert(0, merc_head(&n));
        }
        BAR.with(|b| b.set((lines.len(), at)));
        v
    })
}

/// The events.log lines from the start of span `s` (bug 12-04, a 16 MB events.log): read from the end, the last
/// 64 KiB, then 4 times more, until the span start shows (or the whole file for ALL or no start). The `ev rnd` lines
/// of an old file (before 2026-12-05 they were 99% of it) stay out.
fn file_tail(p: &std::path::Path, s: Span) -> Option<Vec<String>> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(p).ok()?;
    let len = f.metadata().ok()?.len();
    // ALL needs the whole file: one read.
    let mut chunk = if s == Span::All { len } else { 64 * 1024 };
    loop {
        let from = len.saturating_sub(chunk);
        f.seek(SeekFrom::Start(from)).ok()?;
        let mut buf = Vec::new();
        (&mut f).take(len - from).read_to_end(&mut buf).ok()?;
        // A last line with no line end is still in the write: leave it out.
        buf.truncate(buf.iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1));
        let text = String::from_utf8_lossy(&buf);
        let mut it = text.lines();
        if from > 0 {
            // A part line (or a whole one: then the next chunk finds a start that was in it).
            it.next();
        }
        let lines: Vec<String> = it.filter(|l| !l.starts_with("ev rnd ")).map(str::to_string).collect();
        if from == 0 {
            return Some(lines);
        }
        // (the team line of the span's first line can be in the next chunk)
        if let Some(i) = span_start(&lines, s, false).filter(|&i| !matches!(team_at(&lines, i), Before::Unknown)) {
            return Some(cut_from(&lines, i, None));
        }
        chunk *= 4;
    }
}

/// The window's source lines (Insert #15332 part 4): the span read at a window open or a span change (ring or
/// events.log), then the ring's new lines added at each draw.
struct Src {
    span: Span,
    lines: Vec<String>,
    /// The ring push count at the last draw.
    count: u64,
    drawn: crate::dostime::Instant,
    /// The lines of the merc filter.
    mine: Option<Mine>,
}

impl Src {
    /// A draw at `now`: the new ring lines added (Some), or None = read again (a span change, a window open = no draw
    /// for half a second, or more new lines than the ring holds).
    fn go_on(&mut self, span: Span, ring: &[String], count: u64, now: crate::dostime::Instant) -> Option<()> {
        let new = count.checked_sub(self.count)? as usize;
        if span != self.span || new > ring.len() || now.duration_since(self.drawn) > std::time::Duration::from_millis(500) {
            return None;
        }
        let add = &ring[ring.len() - new..];
        // TURN: a fight start or end or a sector entry changes what TURN means (SECTOR out of a fight): read again.
        if span == Span::Turn && add.iter().any(|l| l.starts_with("ev combat ") || l.starts_with("ev enter ")) {
            return None;
        }
        self.drawn = now;
        if new > 0 {
            self.lines.extend(add.iter().cloned());
            self.count = count;
            // TURN slides with the merc turns; SECTOR and DAY start again at a new entry or day.
            let start = match span {
                Span::Turn => (0..self.lines.len()).rev()
                    .filter(|&i| self.lines[i].starts_with("ev turn ") && self.lines[i].ends_with(" side merc")).nth(2),
                Span::All => None,
                s => span_start(&self.lines, s, false),
            };
            if let Some(i) = start.filter(|&i| i > 0) {
                self.lines = cut_from(&self.lines, i, None);
                self.mine = None;
            }
        }
        Some(())
    }
}

/// `view` of the newest `rows` window lines only (rendered from the end back: an ALL span holds many lines).
pub fn view_tail(src: &[String], f: &Filter, words: &dyn Words, chars: usize, back: usize, rows: usize) -> Vec<Shown> {
    view_tail_at(src, f, words, chars, back, rows).0
}

/// `view_tail`, and the source lines it shows: (first, end) = src[first..end] (part 5 scroll bar).
pub fn view_tail_at(src: &[String], f: &Filter, words: &dyn Words, chars: usize, back: usize, rows: usize)
                    -> (Vec<Shown>, (usize, usize)) {
    let (v, at, _) = view_tail_cut(src, f, words, chars, back, rows);
    (v, at)
}

/// `view_tail_at`, and whether the top shown source line has rows above the window's top row (a long wrapped line).
fn view_tail_cut(src: &[String], f: &Filter, words: &dyn Words, chars: usize, back: usize, rows: usize)
                 -> (Vec<Shown>, (usize, usize), bool) {
    let end = src.len().saturating_sub(back);
    let mut out: Vec<Shown> = vec![];
    let mut first = end;
    // The team of the lines from `from` on (`from` = its line, or the scope line that ends the search).
    let (mut team, mut from): (Option<Team>, usize) = (None, end);
    for (i, l) in src[..end].iter().enumerate().rev() {
        if out.len() >= rows {
            break;
        }
        if i < from {
            (team, from) = match team_at(src, i) {
                Before::Team(j) => (Some(Team::of(&src[j])), j),
                Before::Nobody => (None, src[..=i].iter().rposition(|l| scope(l)).unwrap_or(0)),
                Before::Unknown => (None, 0),
            };
        }
        let v = view_line(l, f, &TeamWords { base: words, team: team.as_ref() }, chars);
        out.splice(0..0, v);
        first = i;
    }
    (out[out.len().saturating_sub(rows)..].to_vec(), (first, end), out.len() > rows)
}

/// Insert #15332 part 5: the scroll bar thumb in a track `track` px high for the source lines first..end of `len`:
/// (top offset, height); at least 3 px high; the whole track when all lines show (or none).
pub fn thumb(len: usize, (first, end): (usize, usize), track: i32) -> (i32, i32) {
    if len == 0 || (first == 0 && end >= len) {
        return (0, track);
    }
    let t = track as i64;
    let (l, f, e) = (len as i64, first.min(len) as i64, end.min(len) as i64);
    let top = f * t / l;
    let h = ((e - f) * t / l).max(3).min(t);
    ((top.min(t - h)) as i32, h as i32)
}

thread_local! {
    static SRC: std::cell::RefCell<Option<Src>> = const { std::cell::RefCell::new(None) };
    /// A DEBUG flip: the next source read comes from events.log.
    static FILE_NEXT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The last window_lines: source length, shown source lines (first, end) (the scroll bar).
    static BAR: std::cell::Cell<(usize, (usize, usize))> = const { std::cell::Cell::new((0, (0, 0))) };
    /// Bug 12-04: the wheel steps of the last window_lines (source lines for one shown line up, down).
    static STEP: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
    /// Bug 12-04: (key of the shown part, a shown line above the top row) of the last scan.
    static ABOVE: std::cell::RefCell<Option<((usize, (usize, usize), String, Option<String>, usize, usize), bool)>> =
        const { std::cell::RefCell::new(None) };
}

/// Bug 12-04 (the maintainer: the wheel up on a near-empty log moved the bar, with nothing to scroll): the wheel steps for the
/// shown source lines `at` = (first, end) of `src`, `back` lines left out at the end. Up = the source lines to leave
/// out so that the bottom shown line goes (0 when `more` is false: nothing more shows above the top row). Down = the
/// source lines to take back so that one more line shows (all of `back` when no line after `end` shows).
pub fn scroll_steps(src: &[String], (_, end): (usize, usize), back: usize, more: bool, shows: impl Fn(&str) -> bool)
                    -> (usize, usize) {
    let end = end.min(src.len());
    let up = if more { src[..end].iter().rposition(|l| shows(l)).map_or(0, |j| end - j) } else { 0 };
    let down = src[end..].iter().position(|l| shows(l)).map_or(back, |j| j + 1).min(back);
    (up, down)
}

static SPAN: Mutex<Option<Span>> = Mutex::new(None);

/// The span now (the first read takes the ja1.cfg `log_span` line, else SECTOR).
pub fn span() -> Span {
    let mut g = SPAN.lock().unwrap_or_else(|e| e.into_inner());
    *g.get_or_insert_with(|| crate::config::log_span().map_or(Span::Sector, |w| Span::from_word(&w)))
}

/// The LOG tab sets the span: the ja1.cfg line is written (Err: not written, the span holds for this run).
pub fn set_span(s: Span) -> std::io::Result<()> {
    *SPAN.lock().unwrap_or_else(|e| e.into_inner()) = Some(s);
    crate::config::set_log_span_in_file(s.word())
}

/// The window over `p` at rect (x, y, w, h): H card leather, the lines from the top (newest at the bottom).
pub fn draw(p: &mut crate::panel::Painter, (x, y, w, h): (i32, i32, i32, i32), lines: &[Shown]) {
    crate::panel::leather(p, x, y, w, h);
    HITS.with(|h| h.borrow_mut().clear());
    let rows = ((h - 8) / LINE_H) as usize;
    let mut yy = y + 5 + (rows.saturating_sub(lines.len()) as i32) * LINE_H;
    for l in lines.iter().rev().take(rows).collect::<Vec<_>>().into_iter().rev() {
        match l {
            Shown::Head(t) | Shown::GreyHead(t) => {
                let c = if matches!(l, Shown::GreyHead(_)) { GREY } else { DARK };
                for xx in x + 5..x + 8 {
                    p.put(xx, yy + 2, c);
                }
                let e = crate::helpcard::mod_text(p, t, x + 11, yy, c, 0);
                for xx in e + 3..x + w - 6 {
                    p.put(xx, yy + 2, c);
                }
            }
            Shown::Runs(r) => {
                let mut xx = x + 6;
                for (s, c) in r {
                    let x0 = xx;
                    xx = crate::helpcard::mod_text(p, s, xx, yy, *c, SHAD);
                    HITS.with(|h| h.borrow_mut().push((yy - y, x0 - x, xx - x, s.clone())));
                }
            }
        }
        yy += LINE_H;
    }
    // Part 5: the scroll bar at the right edge (2 px), its thumb = the shown part of the span.
    let (len, at) = BAR.with(|b| b.get());
    let (ty, th) = (y + 4, h - 8);
    let (top, tl) = thumb(len, at, th);
    for yy in ty..ty + th {
        let c = if (ty + top..ty + top + tl).contains(&yy) { WORD } else { DARK };
        p.put(x + w - 5, yy, c);
        p.put(x + w - 4, yy, c);
    }
    if std::env::var_os("JA1_CLICK_LOG").is_some() {
        let last = LAST_BAR.with(|b| b.replace((len, top, tl)));
        if last != (len, top, tl) {
            crate::elog!("event log bar lines {} thumb {} {} of {}", len, top, tl, th);
        }
    }
    if std::env::var_os("JA1_LOG_SRC").is_some() {
        // Part 5 smoke: where the merc names stand (window pixels), printed when they change.
        let runs = name_runs();
        let x = HITS.with(|h| h.borrow().iter().find(|r| r.3.trim() == "X").map(|r| format!(" X {} {} {}", r.0, r.1, r.2)));
        let first = runs.first().map(|r| format!("{} {} {} {}{}", r.0, r.1, r.2, r.3.trim(), x.unwrap_or_default()));
        if LAST_NAME.with(|l| l.replace(first.clone())) != first {
            if let Some(f) = first {
                crate::elog!("event log name at {}", f);
            }
        }
    }
}

thread_local! {
    static LAST_BAR: std::cell::Cell<(usize, i32, i32)> = const { std::cell::Cell::new((usize::MAX, 0, 0)) };
}

/// The number of characters of a line in a window `w` wide.
pub fn chars(w: i32) -> usize {
    ((w - 12) / CHAR_W) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    struct T;
    impl Words for T {
        fn name(&self, slot: usize) -> String {
            match slot {
                0 => "GRUNTY".into(),
                1 => "HECTOR".into(),
                8..=39 => "NATIVE".into(),
                40..=47 => "ENEMY".into(),
                _ => format!("MERC {}", slot),
            }
        }
        fn item(&self, t: usize) -> String {
            if t == 3 { "BERETTA".into() } else { format!("ITEM {}", t) }
        }
        fn quote(&self, slot: usize, q: i32) -> Option<String> {
            (slot == 0 && q == 1).then(|| "I'M DRAWING ENEMY FIRE!".into())
        }
        fn quote_of(&self, p: u8, q: i32) -> Option<String> {
            Some(format!("LINE {} OF {}", q, p))
        }
    }

    fn flat(s: &Shown) -> String {
        match s {
            Shown::Head(t) => format!("-- {}", t),
            Shown::GreyHead(t) => format!("-. {}", t),
            Shown::Runs(r) => r.iter().map(|x| x.0.as_str()).collect(),
        }
    }

    fn one(line: &str) -> Vec<(Kind, String)> {
        render(line, &T).iter().map(|(k, s)| (*k, flat(s))).collect()
    }

    /// Insert #16326 part 12: each letter of Ivan's 33 lines shows in the log (font 0 has no Russian letters: they left
    /// holes), with Fixes on and off, and a wrapped line stays inside the window.
    #[test]
    fn ivans_russian_lines_have_no_holes() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
        let (iso, exe) = (format!("{}/rom/JA1.gog", root), format!("{}/build/game113b/JA.EXE", root));
        let Ok(raw) = std::fs::read(format!("{}/rom/EDT/DAYQUOTE.EDT", root)) else { return };
        let d = crate::panel::panel_data(&iso, &exe).expect("panel data");
        let c = crate::common(&iso).expect("common");
        let table29 = crate::panel::table29(&c);
        let mut soldiers = vec![0u8; 48 * 0x200];
        soldiers[0x179] = 18;
        let mut fixed = raw.clone();
        crate::spellfix::apply("DAYQUOTE.EDT", &mut fixed, true);
        for quotes in [&raw, &fixed] {
            let words = WorldWords { soldiers: &soldiers, quotes, items: &[] };
            for q in 0..33 {
                let t = words.quote(0, q).unwrap();
                let rec = crate::aim::decode(&quotes[(33 * 18 + q as usize) * 200..][..200]);
                let want = rec.split(|&b| b == b' ').filter(|w| !w.is_empty()).map(|w| w.len()).collect::<Vec<_>>();
                assert_eq!(t.split(' ').map(|w| w.chars().count()).collect::<Vec<_>>(), want, "a letter is lost: {t}");
                // the quotation mark has an empty cell in font 0, for every merc
                for ch in t.chars().filter(|&c| c != ' ' && c != '"') {
                    let (mut buf, mut table0) = (vec![0u8; 64000], [0u8; 256]);
                    let mut p = crate::panel::Painter { d: &d, buf: &mut buf, table0: &mut table0, table29 };
                    let x = crate::helpcard::mod_text(&mut p, &ch.to_string(), 10, 10, WORD, SHAD);
                    let right = (0..64000).filter(|&i| buf[i] == WORD).map(|i| (i % 320) as i32).max();
                    assert!(right.is_some_and(|r| r < x), "a hole for {ch:?} in {t}");
                }
                for l in wrap(&[("IVAN: ".into(), YEL), (t, WORD)], 53) {
                    assert!(l.iter().map(|r| crate::glyphs::text_w(&r.0)).sum::<i32>() <= 53 * CHAR_W, "{l:?}");
                }
            }
        }
        let words = WorldWords { soldiers: &soldiers, quotes: &fixed, items: &[] };
        assert_eq!(words.quote(0, 24).unwrap(), "\"BRENDA ЖИBA.\"");
        assert_eq!(crate::glyphs::text_w("ШИ A"), 6 + 5 + 4 + 4);
        let all: Vec<u8> = b"@*[]{|}~".iter().copied().chain(0x7F..=0x8B).collect();
        for ch in crate::spellfix::letters(&all).chars() {
            assert!(crate::glyphs::russian_w(ch).is_some(), "no drawing for {ch:?}");
        }
    }

    #[test]
    fn every_kind_of_line() {
        assert_eq!(one("ev turn 9 side merc"), [(Kind::Fight, "-- TURN 9".into())]);
        assert_eq!(one("ev turn 9 side enemy"), [(Kind::Fight, "-- OPPONENTS' TURN".into())]);
        assert_eq!(one("ev combat on sector 48"), [(Kind::Fight, "FIGHT STARTS".into())]);
        assert_eq!(one("ev combat off sector 48"), [(Kind::Fight, "FIGHT ENDS".into())]);
        assert_eq!(one("ev interrupt enemy 41 during merc 0 tile 900"), [(Kind::Fight, "INTERRUPT! ENEMY".into())]);
        assert_eq!(one("ev kill enemy 41 by merc 1 tile 900"), [(Kind::Fight, "ENEMY DEAD, BY HECTOR".into())]);
        assert_eq!(one("ev kill native 12 tile 900"), [(Kind::Fight, "NATIVE DEAD".into())]);
        assert_eq!(one("ev shot merc 0 -> enemy 41 hit 21 hp 30->9 ap 9->2"),
                   [(Kind::Shots, "GRUNTY SHOOTS ENEMY: HIT 21".into()), (Kind::Ap, "AP     GRUNTY 9 TO 2".into())]);
        // Insert #15712: a hit that armour stopped whole, a hit for damage, a miss; the `ev hit` form with armour.
        assert_eq!(one("ev shot enemy 41 -> merc 0 hit 0 hp 30->30 armor ap 9->2")[0], (Kind::Shots, "ENEMY SHOOTS GRUNTY: HIT 0 (ARMOR)".into()));
        assert_eq!(one("ev shot enemy 41 -> merc 0 hit 5 hp 30->25 ap 9->2")[0], (Kind::Shots, "ENEMY SHOOTS GRUNTY: HIT 5".into()));
        assert_eq!(one("ev shot enemy 41 -> merc 0 miss ap 9->2")[0], (Kind::Shots, "ENEMY SHOOTS GRUNTY: MISS".into()));
        assert_eq!(one("ev hit merc 0 by enemy 41 hp 30->30 armor"), [(Kind::Shots, "ENEMY SHOOTS GRUNTY: HIT 0 (ARMOR)".into())]);
        assert_eq!(one("ev hit merc 0 by enemy 41 hp 30->25"), [(Kind::Hp, "HP     GRUNTY 30 TO 25".into())]);
        // Pellets and bursts: one line per attack.
        assert_eq!(one("ev shot merc 0 -> enemy 41 hit 75 hp 75->0 ap 22->6 n 4 dmg 36+45"),
                   [(Kind::Shots, "GRUNTY SHOOTS ENEMY: 2 OF 4 HIT, 36 + 45".into()), (Kind::Ap, "AP     GRUNTY 22 TO 6".into())]);
        assert_eq!(one("ev shot merc 0 -> enemy 41 hit 0 hp 75->75 armor ap 22->6 n 3 dmg 0")[0], (Kind::Shots, "GRUNTY SHOOTS ENEMY: 1 OF 3 HIT, 0 (ARMOR)".into()));
        assert_eq!(one("ev shot merc 0 -> enemy 41 miss ap 22->6 n 4")[0], (Kind::Shots, "GRUNTY SHOOTS ENEMY: MISS".into()));
        assert_eq!(one("ev shot merc 1 -> enemy 41 miss ap 9->2")[0], (Kind::Shots, "HECTOR SHOOTS ENEMY: MISS".into()));
        assert_eq!(one("ev shot enemy 41 -> tile 1200 miss ap 9->2")[0], (Kind::Shots, "ENEMY SHOOTS: MISS".into()));
        assert_eq!(one("ev say merc 0 quote 1 tile 1371 turn 3"), [(Kind::Speech, "GRUNTY: I'M DRAWING ENEMY FIRE!".into())]);
        assert_eq!(one("ev say merc 1 quote 5 tile 1371 turn 3"), [(Kind::Speech, "HECTOR: QUOTE 5".into())]);
        assert_eq!(one("ev line merc 1 dg 40 \"ANOTHER ONE DOWN!\""), [(Kind::Speech, "HECTOR: \"ANOTHER ONE DOWN!\"".into())]);
        assert!(one("ev line merc 1 dg 40 ").is_empty(), "a line with no text");
        assert_eq!(one("ev walk merc 0 2042 -> 1877"), [(Kind::Walk, "WALK   GRUNTY 2042 TO 1877".into())]);
        assert_eq!(one("ev sees merc 2 enemy 40"), [(Kind::Sight, "SEES   MERC 2: ENEMY".into())]);
        assert_eq!(one("ev loses merc 2 enemy 40"), [(Kind::Sight, "LOSES  MERC 2: ENEMY".into())]);
        assert_eq!(one("ev health merc 0 48 84 0"), [(Kind::Hp, "HP     GRUNTY 48 OF 84".into())]);
        assert_eq!(one("ev hurt merc 0 hp 84->48"), [(Kind::Hp, "HP     GRUNTY 84 TO 48".into())]);
        assert_eq!(one("ev hit merc 0 by enemy 41 hp 84->48"), [(Kind::Hp, "HP     GRUNTY 84 TO 48".into())]);
        assert_eq!(one("ev pickup merc 0 item 12 tile 900"), [(Kind::Items, "PICKUP GRUNTY ITEM 12".into())]);
        assert_eq!(one("ev drop merc 0 item 12 tile 900"), [(Kind::Items, "DROP   GRUNTY ITEM 12".into())]);
        assert_eq!(one("ev reload merc 0 rounds 7"), [(Kind::Items, "RELOAD GRUNTY ROUNDS 7".into())]);
        assert_eq!(one("ev throw merc 0 item 28 tile 9"), [(Kind::Fight, "GRUNTY THROWS: GRENADE".into())]);
        assert_eq!(one("ev throw enemy 41 item 77 tile 9"), [(Kind::Fight, "ENEMY THROWS: ITEM 77".into())]);
        assert_eq!(one("ev dud merc 0 item 22 tile 9"), [(Kind::Fight, "TEAR GAS: DUD".into())]);
        assert_eq!(one("ev blast tile 9 kind 2 by enemy 41"), [(Kind::Fight, "EXPLOSION, BY ENEMY".into())]);
        assert_eq!(one("ev blast tile 9 kind 8"), [(Kind::Fight, "MUSTARD GAS".into())]);
        assert_eq!(one("ev blasted merc 0 kind 2 dmg 12 stun 0 item 3 cond 82->75"),
                   [(Kind::Fight, "EXPLOSION HITS GRUNTY".into()), (Kind::Items, "WEAR   GRUNTY 82 TO 75".into())]);
        assert_eq!(one("ev blasted merc 0 kind 6 dmg 0 stun 900 item 3 cond 82->82"), [(Kind::Fight, "STUN BLAST HITS GRUNTY".into())]);
        assert_eq!(one("ev blasted enemy 41 kind 3 dmg 12 stun 0"), [(Kind::Fight, "EXPLOSION HITS ENEMY".into())]);
        assert_eq!(one("ev shot merc 0 -> enemy 41 hit 21 hp 30->9 ap 9->2 throw")[0], (Kind::Shots, "GRUNTY THROWS AT ENEMY: HIT 21".into()));
        assert_eq!(one("ev shot merc 0 -> tile 9 miss ap 9->2 throw")[0], (Kind::Shots, "GRUNTY THROWS: MISS".into()));
        // #143 part 5: a blow.
        let blow = one("ev melee merc 0 -> enemy 41 hit chance 60 roll 59 ap 20->13");
        assert_eq!(blow, [(Kind::Shots, "GRUNTY STRIKES ENEMY: HIT".into()), (Kind::Rolls, "  TO HIT 60, ROLL 59".into()), (Kind::Ap, "AP     GRUNTY 20 TO 13".into())]);
        assert_eq!(one("ev melee enemy 41 -> merc 0 miss chance 60 roll 60 ap 20->13")[0], (Kind::Shots, "ENEMY STRIKES GRUNTY: MISS".into()));
        assert_eq!(one("ev melee merc 0 -> tile 9 miss ap 20->13"), [(Kind::Shots, "GRUNTY STRIKES: MISS".into()), (Kind::Ap, "AP     GRUNTY 20 TO 13".into())]);
        // #143 part 4: the attack ID at the end changes no line of the window.
        for l in ["ev shot merc 0 -> enemy 41 hit 21 hp 30->9 ap 9->2 throw", "ev shot merc 0 -> enemy 41 hit 75 hp 75->0 ap 22->6 n 4 dmg 36+45",
                  "ev shot merc 0 -> tile 9 miss ap 9->2", "ev hit merc 0 by enemy 41 hp 30->30 armor", "ev hurt merc 0 hp 9->0 tile 5 by enemy 41",
                  "ev kill enemy 41 by merc 1 tile 900", "ev throw merc 0 item 28 tile 9", "ev dud merc 0 item 22 tile 9", "ev blast tile 9 kind 2 by enemy 41",
                  "ev blasted merc 0 kind 2 dmg 12 stun 0 item 3 cond 82->75", "ev melee merc 0 -> enemy 41 hit chance 60 roll 59 ap 20->13"] {
            assert_eq!(one(&format!("{l} id 12")), one(l), "{l}");
        }
        assert_eq!(one("ev jam merc 0 gun 139 cond 75"), [(Kind::Fight, "GRUNTY: GUN JAMMED".into())]);
        assert_eq!(one("ev found merc 0 item 17 tile 9"), [(Kind::Fight, "GRUNTY FINDS: MINE".into())]);
        assert_eq!(one("ev found merc 0 tile 9"), [(Kind::Fight, "GRUNTY FINDS: EXPLOSIVE".into())]);
        assert_eq!(one("ev plant merc 0 item 28 tile 9"), [(Kind::Fight, "GRUNTY PLANTS: GRENADE".into())]);
        assert_eq!(one("ev disarm merc 0 item 17 tile 9 chance 57 roll 12 ok"),
                   [(Kind::Fight, "GRUNTY: MINE DISARMED".into()), (Kind::Rolls, "  CHANCE 57, ROLL 12".into())]);
        for t in ["fail", "safe"] {
            assert_eq!(one(&format!("ev disarm merc 0 item 19 tile 9 chance 57 roll 60 {t}")),
                       [(Kind::Fight, "GRUNTY: EXPLOSIVE NOT DISARMED".into()), (Kind::Rolls, "  CHANCE 57, ROLL 60".into())]);
        }
        assert_eq!(one("ev lockpick merc 0 door tile 9 skill 52 need 40 kit 80->80 ok"),
                   [(Kind::Fight, "GRUNTY: LOCK PICKED".into()), (Kind::Rolls, "  SKILL 52, LOCK 40".into())]);
        assert_eq!(one("ev lockpick merc 0 safe tile 9 skill 30 need 90 kit 80->77 fail"),
                   [(Kind::Fight, "GRUNTY: LOCK NOT PICKED".into()), (Kind::Rolls, "  SKILL 30, LOCK 90".into())]);
        assert_eq!(one("ev repair merc 0 for merc 0 item 3 cond 10->44 points 34"), [(Kind::Fight, "GRUNTY REPAIRS: BERETTA, 10 TO 44".into())]);
        assert_eq!(one("ev repair merc 0 for merc 1 item 3 cond 100->100 points 2 unjam"), [(Kind::Fight, "GRUNTY REPAIRS: BERETTA, JAM CLEARED".into())]);
        assert_eq!(one("ev gunkit merc 0 item 3 cond 40->75 unjam"), [(Kind::Fight, "GRUNTY REPAIRS: BERETTA, 40 TO 75, JAM CLEARED".into())]);
        let names = |t: usize| WorldWords { soldiers: &[], quotes: &[], items: b"Nothing\0xxxxxxx.38 Pistol\0\0\0\0\0" }.item(t);
        assert_eq!([names(1), names(2)], [".38 PISTOL", "ITEM 2"]);
        assert_eq!(one("ev unjam merc 0 gun 139 cond 75 ok"), [(Kind::Fight, "GRUNTY: JAM CLEARED".into())]);
        assert_eq!(one("ev unjam merc 0 gun 139 cond 75 fail"), [(Kind::Fight, "GRUNTY: JAM NOT CLEARED".into())]);
        assert_eq!(one("ev ammo merc 0 out item 3"), [(Kind::Items, "AMMO   GRUNTY OUT".into())]);
        for l in ["ev clock 7:00", "ev wage 900", "ev door tile 9 open", "ev stance merc 0 posture 2", "say x", ""] {
            assert!(one(l).is_empty(), "{l}");
        }
    }

    /// Insert #16426: the lines for analysis (`ev save` ...) are not in the log window.
    #[test]
    fn analysis_lines_are_not_shown() {
        assert!(render("ev save quick day 3", &T).is_empty());
        assert!(render("ev save continue day 12", &T).is_empty());
        // Insert #16426 part 2: the attack and the wound lines are for analysis only.
        let fire = "ev fire merc 1 gun 143 round 0 mode burst n 3 aim 0 chance 85 from 1822 at 1539 enemy 41 dist 9 ap 18 cost 9 rounds 12 cond 87";
        assert!(render(fire, &T).is_empty());
        assert!(render("ev wound enemy 41 by merc 1 part 2 in 23 armor 0 out 23", &T).is_empty());
        assert!(render("ev wound merc 3 part 1 in 9 armor 9 out 0", &T).is_empty());
        // Part 3: the session line (first line of each open of the file).
        // Part 4: the tiles of a sighting.
        assert!(render("ev see merc 2 tile 1644 enemy 40 tile 1598 dist 10", &T).is_empty());
        assert!(render("ev session 1800000000 port b514ac6e mods 40 extras 80000 portfix 5", &T).is_empty());
    }

    #[test]
    fn hit_words_are_yellow_miss_grey() {
        let r = render("ev shot merc 0 -> enemy 41 hit 21 hp 30->9 ap 9->2", &T);
        assert_eq!(r[0].1, Shown::Runs(vec![("GRUNTY SHOOTS ENEMY: ".into(), WORD), ("HIT 21".into(), YEL)]));
        let r = render("ev shot merc 0 -> enemy 41 miss ap 9->2", &T);
        assert_eq!(r[0].1, Shown::Runs(vec![("GRUNTY SHOOTS ENEMY: ".into(), WORD), ("MISS".into(), GREY)]));
    }

    #[test]
    fn filter_per_switch() {
        let f = Filter::default();
        assert!(f.passes(Kind::Fight) && f.passes(Kind::Shots) && f.passes(Kind::Speech));
        for k in [Kind::Walk, Kind::Sight, Kind::Ap, Kind::Hp, Kind::Items] {
            assert!(!f.passes(k), "debug off hides {k:?}");
            assert!(Filter { debug: true, ..f }.passes(k), "debug on shows {k:?}");
        }
        assert!(!Filter { debug: true, walk: false, ..f }.passes(Kind::Walk));
        assert!(!Filter { shots: false, ..f }.passes(Kind::Shots));
        assert!(!Filter { speech: false, ..f }.passes(Kind::Speech));
        assert!(!Filter { fight: false, ..f }.passes(Kind::Fight));
        let ring = vec!["ev shot merc 0 -> enemy 41 hit 21 hp 30->9 ap 9->2".to_string()];
        assert_eq!(view(&ring, &f, &T, 53, 0).len(), 1, "AP line hidden with DEBUG off");
        assert_eq!(view(&ring, &Filter { debug: true, ..f }, &T, 53, 0).len(), 2);
    }

    #[test]
    fn roll_lines() {
        // Slice 2 ROLLS: grey, indented two blanks, kind Rolls (not a debug kind), ROLLS switch (default off).
        let one = |l: &str| match render(l, &T).as_slice() {
            [(Kind::Rolls, Shown::Runs(r))] if r.len() == 1 && r[0].1 == GREY => r[0].0.clone(),
            x => panic!("{l}: {x:?}"),
        };
        assert_eq!(one("ev roll hit 58 31"), "  TO HIT 58, ROLL 31");
        assert_eq!(one("ev roll dmg 36 87 31"), "  DMG 36 X 87/100 = 31");
        assert_eq!(one("ev roll dmg 36 87 31 2 31 10 21"), "  DMG 36 X 87/100 = 31, TORSO, ARMOR -10 = 21");
        assert_eq!(one("ev roll dmg 36 87 31 2 31 0 31"), "  DMG 36 X 87/100 = 31, TORSO");
        assert_eq!(one("ev roll dmg 20 100 20 1 20 0 30"), "  DMG 20 X 100/100 = 20, HEAD X1.5 = 30");
        assert_eq!(one("ev roll dmg 20 100 20 1 20 8 12"), "  DMG 20 X 100/100 = 20, HEAD, ARMOR -8 = 12");
        assert_eq!(one("ev roll loc 3 21 0 11"), "  LEGS /2 = 11");
        // The result shows when it differs, with armour, or off the torso (each alone; mutants || -> &&).
        assert_eq!(one("ev roll loc 2 31 0 30"), "  TORSO = 30");
        assert_eq!(one("ev roll loc 3 1 0 1"), "  LEGS /2 = 1");
        assert_eq!(one("ev roll loc 2 31 4 31"), "  TORSO, ARMOR -4 = 31");
        assert!(render("ev roll hit 58", &T).is_empty() && render("ev roll xx 1 2", &T).is_empty());
        assert!(render("ev roll dmg 36 87 31 2 31 10", &T).len() == 1, "a short location: the damage words only");
        let f = Filter::default();
        assert!(!f.rolls, "ROLLS off by default (Insert #15255)");
        let ring = vec!["ev roll hit 58 31".to_string()];
        assert!(view(&ring, &f, &T, 53, 0).is_empty());
        assert_eq!(view(&ring, &Filter { rolls: true, ..f }, &T, 53, 0).len(), 1);
        assert!(Filter { rolls: true, fight: false, shots: false, speech: false, messages: false, ..f }.passes(Kind::Rolls));
    }

    #[test]
    fn messages_lines() {
        // Slice 2 MESSAGES: a message box text in YEL capitals, kind Messages (not a debug kind), MESSAGES switch.
        assert_eq!(render("ev msg Hector is all bandaged!", &T),
                   vec![(Kind::Messages, Shown::Runs(vec![("HECTOR IS ALL BANDAGED!".into(), YEL)]))]);
        assert!(render("ev msgx", &T).is_empty() && render("msg Hi", &T).is_empty());
        assert!(!Kind::Messages.debug());
        let f = Filter::default();
        let ring = vec!["ev msg Can't move there!".to_string()];
        assert_eq!(view(&ring, &f, &T, 53, 0).len(), 1);
        assert_eq!(view(&ring, &Filter { debug: true, ..f }, &T, 53, 0).len(), 1);
        assert!(view(&ring, &Filter { messages: false, ..f }, &T, 53, 0).is_empty());
        assert!(!Filter { messages: false, debug: true, ..f }.passes(Kind::Messages));
        assert!(Filter { fight: false, shots: false, speech: false, ..f }.passes(Kind::Messages));
    }

    #[test]
    fn old_random_lines_show_nothing() {
        // The RANDOM kind went out 2026-12-05: an `ev rnd` line of an old events.log shows nothing, and an old
        // ja1.cfg `random` word is skipped.
        assert!(render("ev rnd 51 19", &T).is_empty());
        assert!(render("ev rnd 51", &T).is_empty());
        assert_eq!(Filter::from_words("fight,random,ai").to_words(), "fight,ai");
    }

    #[test]
    fn short_and_foreign_lines() {
        assert!(render("ev", &T).is_empty() && render("", &T).is_empty());
        assert!(render("xx turn 1 side merc", &T).is_empty(), "only ev lines");
        assert_eq!(render("ev combat", &T).len(), 1, "a two-word ev line has words");
    }

    /// Slice 3 part 3: one divider per day start, sector entry and load; every LOG switch off keeps them.
    #[test]
    fn dividers() {
        assert_eq!(one("ev day 4 sector 49"), [(Kind::Divider, "-- DAY 4  SECTOR 50".into())]);
        assert_eq!(one("ev day 4"), [(Kind::Divider, "-- DAY 4".into())]);
        assert_eq!(one("ev day 2 sector 255"), [(Kind::Divider, "-- DAY 2".into())]);
        assert_eq!(one("ev enter sector 60"), []);
        assert_eq!(one("ev enter sector 0"), [(Kind::Divider, "-- SECTOR 1".into())]);
        assert_eq!(one("ev enter sector x"), []);
        assert_eq!(one("ev load quick day 2"), [(Kind::Divider, "-. LOAD".into())]);
        let mut f = Filter::default();
        for i in 0..32 {
            f.set(i, false);
        }
        let ring: Vec<String> = ["ev day 2 sector 9", "ev enter sector 9", "ev load day day 2", "ev turn 1 side merc"]
            .iter().map(|s| s.to_string()).collect();
        let v: Vec<String> = view(&ring, &f, &T, 40, 0).iter().map(flat).collect();
        assert_eq!(v, ["-- DAY 2  SECTOR 10", "-- SECTOR 10", "-. LOAD"]);
    }

    fn ls(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    /// A slot is no merc for ever: old lines keep the name and the quote of the merc who had the slot then, in each
    /// way to read them; a log with no `ev team` line shows the mercs of now.
    #[test]
    fn old_lines_keep_their_merc() {
        let l = ls(&["ev say merc 0 quote 4 tile 9 turn 1", "ev enter sector 3", "ev team 0:12:FOX 1:7:DR._Q",
                     "ev kill enemy 41 by merc 1 tile 9", "ev say merc 0 quote 4 tile 9 turn 1", "ev team 0:7:DR._Q",
                     "ev shot merc 0 -> enemy 41 miss ap 9->2", "ev roll hit 20 90", "ev door tile 9 open",
                     "ev walk merc 1 5 -> 6"]);
        let f = Filter { debug: true, rolls: true, ..Default::default() };
        let all: Vec<String> = view(&l, &f, &T, 90, 0).iter().map(flat).collect();
        assert_eq!(all, ["GRUNTY: QUOTE 4", "-- SECTOR 4", "ENEMY DEAD, BY DR. Q", "FOX: LINE 4 OF 12", "DR. Q SHOOTS ENEMY: MISS",
                         "AP     DR. Q 9 TO 2", "  TO HIT 20, ROLL 90", "WALK   MERC 1 5 TO 6"].map(String::from));
        for rows in 1..9 {
            for back in 0..l.len() {
                let v = view(&l, &f, &T, 90, back);
                assert_eq!(view_tail(&l, &f, &T, 90, back, rows), v[v.len().saturating_sub(rows)..], "{rows} {back}");
            }
        }
        // The filter follows the name, not the slot, also when the lines come in parts.
        for part in 0..l.len() {
            let mut m = Mine::new("DR. Q");
            m.take(&l[..part], &T);
            m.take(&l, &T);
            let v: Vec<String> = view(&m.lines, &f, &T, 90, 0).iter().map(flat).collect();
            assert_eq!(v, ["-- SECTOR 4", "ENEMY DEAD, BY DR. Q", "DR. Q SHOOTS ENEMY: MISS", "AP     DR. Q 9 TO 2", "  TO HIT 20, ROLL 90"].map(String::from));
        }
        // A cut keeps the team in force; at a scope line it needs none; before the first line `base` counts.
        assert_eq!(cut_from(&l, 4, None)[..2], [l[2].clone(), l[4].clone()]);
        assert_eq!(cut_from(&l, 1, None), l[1..]);
        assert_eq!(cut_from(&l, 5, None), l[5..]);
        assert_eq!(cut_from(&l[6..], 1, Some(l[5].clone()))[..2], [l[5].clone(), l[7].clone()]);
        assert_eq!(cut_from(&[], 0, Some(l[5].clone())), Vec::<String>::new());
        assert!(names_merc("ev hurt merc 7 hp 9->0") && !names_merc("ev msg SEE merc 1") && !names_merc("ev turn 1 side merc"));
        assert!(!names_merc("ev merc 8"));
    }

    /// The TURN span of a long file: the team line stands before the first chunk.
    #[test]
    fn file_tail_finds_the_team() {
        let p = std::env::temp_dir().join(format!("ja1_team_tail_{}", std::process::id()));
        let mut t = "ev msg MORE THAN ONE CHUNK\n".repeat(9000) + "ev enter sector 3\nev team 0:12:FOX\nev combat on sector 3\n";
        for i in 0..9000 {
            t += &format!("ev turn {i} side merc\n");
        }
        std::fs::write(&p, &t).unwrap();
        assert_eq!(file_tail(&p, Span::Turn).unwrap(), ls(&["ev team 0:12:FOX", "ev turn 8997 side merc", "ev turn 8998 side merc", "ev turn 8999 side merc"]));
        std::fs::remove_file(&p).unwrap();
    }

    /// A load into another day or sector, and a new game, start the DAY and SECTOR spans.
    #[test]
    fn loads_start_the_span() {
        let l = ls(&["ev day 1 sector 255", "ev enter sector 3", "ev save quick day 1 hash 1", "ev day 2 sector 255", "ev enter sector 5",
                     "ev msg A", "ev load quick day 1 sector 3 hash 1", "ev msg B", "ev load quick day 1 sector 3 hash 1", "ev msg C"]);
        for s in [Span::Day, Span::Sector, Span::Turn] {
            assert_eq!(span_start(&l, s, true), Some(6), "{s:?}");
            assert_eq!(span_start(&l[6..], s, false), None, "{s:?}: the lines before the load tell");
        }
        // The same day and sector: the start stays.
        let same = ls(&["ev day 2 sector 255", "ev enter sector 5", "ev save quick day 2", "ev load quick day 2 sector 5"]);
        assert_eq!((span_start(&same, Span::Day, true), span_start(&same, Span::Sector, true)), (Some(0), Some(1)));
        // An old load line has no sector.
        assert_eq!(span_start(&ls(&["ev enter sector 5", "ev msg A", "ev load quick day 2"]), Span::Sector, true), Some(0));
        let new = ls(&["ev day 9 sector 255", "ev enter sector 5", "ev combat on sector 5", "ev new day 0 sector 255", "ev msg A"]);
        for s in [Span::Day, Span::Sector, Span::Turn] {
            assert_eq!(span_start(&new, s, true), Some(3), "{s:?}");
        }
        assert_eq!(one("ev new day 0 sector 255"), [(Kind::Divider, "-- NEW GAME".into())]);
    }

    /// Part 4: the start of each span in a ring, and in all of events.log (`whole`).
    #[test]
    fn span_starts() {
        let l = ls(&["ev day 2 sector 255", "ev enter sector 9", "ev msg A", "ev combat on sector 9", "ev turn 1 side merc",
                     "ev turn 1 side enemy", "ev turn 2 side merc", "ev turn 2 side enemy", "ev turn 3 side merc", "ev msg B",
                     "ev turn 4 side merc", "ev msg C"]);
        assert_eq!(span_start(&l, Span::Turn, false), Some(6));
        assert_eq!(span_start(&l, Span::Sector, false), Some(1));
        assert_eq!(span_start(&l, Span::Day, false), Some(0));
        assert_eq!((span_start(&l, Span::All, false), span_start(&l, Span::All, true)), (None, Some(0)));
        // Fewer than 3 merc turns: from the fight start. Out of the fight: SECTOR.
        assert_eq!(span_start(&l[..7], Span::Turn, false), Some(3));
        // A merc turn line before the fight start does not count (turns after `ev combat on` only).
        let old = ls(&["ev turn 9 side merc", "ev combat on sector 9", "ev turn 1 side merc", "ev turn 2 side merc"]);
        assert_eq!(span_start(&old, Span::Turn, false), Some(1));
        let mut off = l.clone();
        off.push("ev combat off sector 9".into());
        assert_eq!(span_start(&off, Span::Turn, false), Some(1));
        // A ring that does not hold the start: None (read the file); the whole file: its start.
        let tail = ls(&["ev msg A", "ev turn 7 side merc"]);
        for s in Span::EACH {
            assert_eq!(span_start(&tail, s, false), None, "{s:?}");
            assert_eq!(span_start(&tail, s, true), Some(0), "{s:?}");
        }
        assert_eq!(span_lines(&tail, Span::Sector, || Some(l.clone())), l[1..].to_vec());
        assert_eq!(span_lines(&tail, Span::Sector, || None), tail);
        assert_eq!(span_lines(&l, Span::Sector, || panic!("the ring holds the start")), l[1..].to_vec());
        assert_eq!(Span::EACH.map(|s| Span::from_word(s.word())), Span::EACH);
        assert_eq!(Span::from_word("x"), Span::Sector);
    }

    /// Part 4: the cached source takes the ring's new lines, slides TURN, and reads again on a span change, a
    /// lost line or a window open.
    #[test]
    fn source_goes_on() {
        let t0 = crate::dostime::Instant::now();
        let ring = ls(&["ev enter sector 3", "ev combat on sector 3", "ev turn 1 side merc", "ev turn 2 side merc",
                        "ev turn 3 side merc"]);
        let mut s = Src { span: Span::Turn, lines: ring[..2].to_vec(), count: 2, drawn: t0, mine: None };
        assert_eq!(s.go_on(Span::Turn, &ring, 5, t0), Some(()));
        assert_eq!(s.lines, ring[2..].to_vec());
        let mut r2 = ring.clone();
        r2.push("ev turn 4 side merc".into());
        assert_eq!(s.go_on(Span::Turn, &r2, 6, t0), Some(()));
        assert_eq!(s.lines, r2[3..].to_vec());
        assert_eq!(s.go_on(Span::Day, &r2, 6, t0), None);
        assert_eq!(s.go_on(Span::Turn, &r2[..1], 8, t0), None);
        assert_eq!(s.go_on(Span::Turn, &r2, 6, t0 + std::time::Duration::from_secs(1)), None);
    }

    /// Part 4: view_tail = the last rows of view, also scrolled back.
    #[test]
    fn scroll_thumb() {
        // all shown / nothing: the whole track
        assert_eq!(thumb(0, (0, 0), 56), (0, 56));
        assert_eq!(thumb(10, (0, 10), 56), (0, 56));
        // the newest 7 of 70: the bottom tenth
        assert_eq!(thumb(70, (63, 70), 56), (50, 5));
        // scrolled back to the top
        assert_eq!(thumb(70, (0, 7), 56), (0, 5));
        // a long span: at least 3 px, kept inside the track
        assert_eq!(thumb(10000, (9993, 10000), 56), (53, 3));
        assert_eq!(thumb(10000, (5000, 5007), 56), (28, 3));
        assert_eq!(thumb(0, (3, 5), 56), (0, 56), "no lines: the whole track");
    }

    /// Src::go_on: which draws add the new ring lines (Some) and which read the span again (None).
    #[test]
    fn source_goes_on_or_reads_again() {
        use std::time::Duration;
        let t0 = crate::dostime::Instant::now();
        let src = |span: Span, lines: &[&str], count: u64| Src { span, lines: ls(lines), count, drawn: t0, mine: None };
        let ring = ls(&["ev msg A", "ev msg B", "ev enter sector 9", "ev msg C"]);
        // New lines = the whole ring: added; one more than the ring holds: read again.
        let mut s = src(Span::Sector, &["ev enter sector 3"], 10);
        assert_eq!(s.go_on(Span::Sector, &ring, 14, t0), Some(()));
        assert_eq!(s.lines, ls(&["ev enter sector 9", "ev msg C"]), "SECTOR starts again at the new entry");
        assert_eq!(src(Span::Sector, &[], 10).go_on(Span::Sector, &ring, 15, t0), None);
        // Half a second without a draw: still on; more: a window open, read again. A span change: read again.
        assert_eq!(src(Span::Sector, &[], 14).go_on(Span::Sector, &ring, 14, t0 + Duration::from_millis(500)), Some(()));
        assert_eq!(src(Span::Sector, &[], 14).go_on(Span::Sector, &ring, 14, t0 + Duration::from_millis(501)), None);
        assert_eq!(src(Span::Sector, &[], 14).go_on(Span::Day, &ring, 14, t0), None);
        // TURN: a fight start (alone) or an entry in the new lines: read again; DAY keeps going over an entry.
        let fight = ls(&["ev msg A", "ev combat on sector 9"]);
        assert_eq!(src(Span::Turn, &[], 0).go_on(Span::Turn, &fight, 1, t0), None);
        assert_eq!(src(Span::Day, &["ev day 2"], 0).go_on(Span::Day, &ring, 2, t0), Some(()));
        // TURN slides: the third newest MERC turn line (enemy turn lines do not count); no new line: no slide.
        let turns = ["ev combat on sector 9", "ev turn 1 side merc", "ev turn 1 side enemy", "ev turn 2 side merc",
                     "ev turn 2 side enemy", "ev turn 3 side merc"];
        let mut s = src(Span::Turn, &turns, 6);
        assert_eq!(s.go_on(Span::Turn, &ls(&turns), 6, t0), Some(()));
        assert_eq!(s.lines.len(), 6, "no new line: the lines stay");
        let more = ls(&[turns.as_slice(), &["ev turn 3 side enemy"]].concat());
        assert_eq!(s.go_on(Span::Turn, &more, 7, t0), Some(()));
        assert_eq!(s.lines[0], "ev turn 1 side merc", "{:?}", s.lines);
    }

    #[test]
    fn scroll_steps_skip_hidden_lines() {
        // "h" lines show nothing (a LOG switch off), "s" lines show.
        let src = ls(&["s0", "h1", "s2", "h3", "h4", "s5", "h6"]);
        let shows = |l: &str| l.starts_with('s');
        // Bug 12-04: all lines fit (nothing more above): no step up, at the end no step down.
        assert_eq!(scroll_steps(&src, (0, 7), 0, false, shows), (0, 0));
        // More above: up leaves out h6 and s5 (the bottom shown line goes).
        assert_eq!(scroll_steps(&src, (3, 7), 0, true, shows), (2, 0));
        // Scrolled back 4 (end 3): up leaves out s2; down takes back h3, h4, s5.
        assert_eq!(scroll_steps(&src, (0, 3), 4, true, shows), (1, 3));
        // Scrolled back 1 (only h6 left out): down takes it back.
        assert_eq!(scroll_steps(&src, (2, 6), 1, true, shows), (1, 1));
        // A near-empty log: one shown line, the rest hidden.
        let src = ls(&["h0", "h1", "s2", "h3"]);
        assert_eq!(scroll_steps(&src, (0, 4), 0, false, shows), (0, 0));
    }

    #[test]
    fn bar_press_pages() {
        // 70 lines, the newest 7 shown: thumb (50, 5) in a 56 px track of a 64 px window
        BAR.with(|b| b.set((70, (63, 70))));
        SCROLL.with(|s| s.set(Scroll { back: 0, seen: 0, new: 0 }));
        STEP.with(|x| x.set((1, 0)));
        assert_eq!(bar_press(4 + 52, 64), None, "on the thumb");
        assert_eq!(bar_press(4 + 50, 64), None, "on the thumb's top pixel");
        assert_eq!(bar_press(4 + 55, 64), Some((0, 0, 7)), "below the thumb at the end: stays");
        assert_eq!(bar_press(10, 64), Some((0, 7, 7)), "above: one page back");
        BAR.with(|b| b.set((70, (56, 63))));
        assert_eq!(bar_press(62, 64), Some((7, 0, 7)), "below: one page on");
        BAR.with(|b| b.set((70, (3, 10))));
        SCROLL.with(|s| s.set(Scroll { back: 65, seen: 0, new: 0 }));
        assert_eq!(bar_press(5, 64), Some((65, 69, 7)), "back stops at the oldest line");
        // Bug 12-04: nothing more shows above the top row: a press above the thumb stays.
        STEP.with(|x| x.set((0, 0)));
        SCROLL.with(|s| s.set(Scroll { back: 0, seen: 0, new: 0 }));
        BAR.with(|b| b.set((70, (63, 70))));
        assert_eq!(bar_press(10, 64), Some((0, 0, 7)), "nothing above: stays");
    }

    #[test]
    fn merc_filter_lines_and_press() {
        let l: Vec<String> = ["ev day 3 sector 50", "ev turn 1 side merc", "ev shot merc 2 -> enemy 41 hit 7",
            "ev roll hit 70 12", "ev shot merc 3 -> enemy 41 miss", "ev roll hit 50 80", "ev say merc 3 quote 4 tile 9 turn 1",
            "ev hurt merc 2 hp 30->20", "ev shot enemy 41 -> merc 2 hit 10", "ev roll hit 40 3", "ev rnd 40 12",
            "ev say merc 12 quote 1 tile 9 turn 1"].map(String::from).to_vec();
        let mut m = Mine::new("MERC 2");
        m.take(&l[..3], &T);
        m.take(&l, &T);
        let ml = m.lines;
        let m: Vec<&str> = ml.iter().map(|s| s.as_str()).collect();
        assert_eq!(m, ["ev day 3 sector 50", "ev turn 1 side merc", "ev shot merc 2 -> enemy 41 hit 7", "ev roll hit 70 12",
                       "ev hurt merc 2 hp 30->20", "ev shot enemy 41 -> merc 2 hit 10", "ev roll hit 40 3"],
                   "his shots with rolls, shots at him, his wounds; not merc 3, not merc 12 (2 is no prefix match)");
        assert_eq!(merc_head("IVAN"), Shown::Runs(vec![("IVAN".to_string(), YEL), ("  X".to_string(), WORD)]));
        // a press on a name run, then on the X
        NAMES.with(|n| *n.borrow_mut() = (0..8).map(|k| if k == 2 { "IVAN".to_string() } else { format!("MERC {k}") }).collect());
        HITS.with(|h| *h.borrow_mut() = vec![(5, 6, 26, "IVAN".to_string()), (13, 6, 26, "ENEMY:".to_string())]);
        clear_merc();
        assert_eq!(name_press(10, 14), None, "ENEMY is no merc");
        assert_eq!(name_press(30, 5), None, "right of the name");
        assert_eq!(name_press(10, 5), Some("2 IVAN".to_string()));
        assert_eq!(merc_filter(), Some("IVAN".into()));
        // The run of y 5 takes dy 4..=11 (one px above the text, LINE_H rows).
        clear_merc();
        assert_eq!((name_press(10, 3), name_press(10, 12)), (None, None), "above and below the name line");
        assert_eq!(name_press(10, 4), Some("2 IVAN".to_string()), "top row");
        assert_eq!(name_press(10, 11), Some("2 IVAN".to_string()), "bottom row");
        HITS.with(|h| *h.borrow_mut() = vec![(5, 6, 22, "IVAN".to_string()), (5, 22, 34, "  X".to_string())]);
        clear_merc();
        assert_eq!(name_press(30, 6), None, "the X with no filter: no merc name");
        MERC.with(|c| *c.borrow_mut() = Some("IVAN".into()));
        assert_eq!(name_press(30, 6), Some("off".to_string()));
        assert_eq!(merc_filter(), None);
        // Esc: clears an active filter only; the name runs list only merc names (the X run comes apart).
        assert!(!clear_merc(), "no filter: Esc is not taken");
        assert_eq!(name_press(10, 5), Some("2 IVAN".to_string()));
        assert_eq!(merc_filter(), Some("IVAN".into()));
        assert!(clear_merc() && merc_filter().is_none());
        assert_eq!(name_runs(), vec![(5, 6, 22, "IVAN".to_string())]);
    }

    #[test]
    fn new_lines_while_back() {
        let mut v = Scroll::default();
        v.follow(10, 100);
        assert_eq!((v.back, v.new), (0, 0), "at the end: no N NEW");
        v.back = 5;
        v.follow(13, 100);
        assert_eq!((v.back, v.new), (8, 3), "3 new lines while back");
        v.follow(14, 100);
        assert_eq!(v.new, 4);
        v.back = 0;
        v.follow(20, 100);
        assert_eq!((v.back, v.new), (0, 0), "back at the end: the count goes");
        assert_eq!(new_line(4), Shown::Runs(vec![("4 NEW".to_string(), YEL)]));
        // the press: the bottom row of a 64 px window (7 rows: y 53..61) only
        SCROLL.with(|s| s.set(Scroll { back: 9, seen: 0, new: 4 }));
        assert_eq!(new_press(52, 64), None);
        assert_eq!(new_press(61, 64), None);
        assert_eq!(new_press(53, 64), Some(4));
        assert_eq!(SCROLL.with(|s| s.get()), Scroll { back: 0, seen: 0, new: 0 });
        assert_eq!(to_end(), None, "no N NEW line: nothing");
    }

    #[test]
    fn view_tail_is_view_end() {
        let l = ls(&["ev turn 1 side merc", "ev msg A", "ev msg BBBB CCCC DDDD EEEE", "ev msg D", "ev enter sector 2"]);
        let f = Filter::default();
        for back in 0..4 {
            for rows in 1..6 {
                let v = view(&l, &f, &T, 10, back);
                assert_eq!(view_tail(&l, &f, &T, 10, back, rows), v[v.len().saturating_sub(rows)..].to_vec(), "{back} {rows}");
            }
        }
    }

    #[test]
    fn debug_kinds() {
        for k in [Kind::Fight, Kind::Shots, Kind::Rolls, Kind::Speech, Kind::Messages, Kind::Divider] {
            assert!(!k.debug(), "{k:?}");
        }
        for k in [Kind::Walk, Kind::Sight, Kind::Ap, Kind::Hp, Kind::Items] {
            assert!(k.debug(), "{k:?}");
        }
    }

    #[test]
    fn ring_keeps_200() {
        clear();
        keep(false);
        push("ev day 1");
        assert_eq!(lines().1, 0, "off: nothing kept");
        keep(true);
        for i in 0..250 {
            push(&format!("ev day {i}"));
        }
        keep(false);
        let (r, n) = lines();
        assert_eq!((r.len(), n), (RING, 250));
        assert_eq!((r[0].as_str(), r[199].as_str()), ("ev day 50", "ev day 249"));
        clear();
        // Insert #15332 part 1: msg / roll lines are `ev` lines; the ring keeps roll only with ROLLS (the switches
        // change only what the ring keeps and the window shows).
        let old = *FILTER.lock().unwrap_or_else(|e| e.into_inner());
        let f = Filter { rolls: false, debug: false, ..Filter::default() };
        *FILTER.lock().unwrap_or_else(|e| e.into_inner()) = Some(f);
        keep(true);
        for l in ["ev msg Hi", "ev roll hit 58 31"] {
            push(l);
        }
        assert_eq!(lines().0, vec!["ev msg Hi".to_string()]);
        *FILTER.lock().unwrap_or_else(|e| e.into_inner()) = Some(Filter { rolls: true, debug: true, ..f });
        push("ev roll hit 58 31");
        keep(false);
        *FILTER.lock().unwrap_or_else(|e| e.into_inner()) = old;
        assert_eq!(lines().0, ["ev msg Hi", "ev roll hit 58 31"].map(String::from).to_vec());
        clear();
        // window_lines (here: it reads the shared ring): at the end, `rows` lines and no NEW line; scrolled back while
        // 3 lines come, the bottom row is `3 NEW` and the rows stay `rows`.
        keep(true);
        push("ev enter sector 9");
        for i in 0..30 {
            push(&format!("ev msg LINE {i}"));
        }
        SCROLL.with(|s| s.set(Scroll::default()));
        let v = window_lines(&T, 6, 53);
        assert_eq!(v.len(), 6, "{v:?}");
        assert!(v.iter().all(|x| *x != new_line(0)) && !v.contains(&new_line(3)));
        SCROLL.with(|s| s.set(Scroll { back: 5, seen: lines().1, new: 0 }));
        for i in 0..3 {
            push(&format!("ev msg MORE {i}"));
        }
        keep(false);
        let v = window_lines(&T, 6, 53);
        assert_eq!((v.len(), v.last()), (6, Some(&new_line(3))), "{v:?}");
        SCROLL.with(|s| s.set(Scroll::default()));
        clear();
    }

    /// Insert #15332 part 1: the recorder is the one source. Only events::out pushes ring lines, so no line reaches
    /// the window without the events.log line (a ring-only push call outside events.rs: red).
    #[test]
    fn only_events_out_pushes() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut seen = 0;
        for e in std::fs::read_dir(&dir).unwrap() {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "rs") {
                let t = std::fs::read_to_string(&p).unwrap();
                let name = p.file_name().unwrap().to_string_lossy().to_string();
                let calls = t.matches(&["eventlog::push", "("].concat()).count();
                assert_eq!(calls, (name == "events.rs") as usize, "{name}: ring push calls");
                assert!(!t.contains(&["eventlog::push", "_"].concat()), "{name}: a ring-only push");
                if name == "eventlog.rs" {
                    assert!(!t.contains(&["pub fn push", "_"].concat()), "eventlog.rs: a ring-only push function");
                }
                seen += 1;
            }
        }
        assert!(seen > 50, "{seen} files");
    }

    #[test]
    fn long_quote_wraps() {
        let r = vec![("HECTOR: ".to_string(), YEL), ("SOMETIMES I GET IT RIGHT AND SOMETIMES I DO NOT GET IT RIGHT AT ALL.".to_string(), WORD)];
        let w = wrap(&r, 40);
        assert!(w.len() == 3 && w.iter().all(|l| l.iter().map(|x| x.0.len()).sum::<usize>() <= 40), "{w:?}");
        assert_eq!(w[1][0].0.get(..2), Some("  "));
        assert_eq!(wrap(&[("A B".into(), WORD)], 40), vec![vec![("A B".to_string(), WORD)]]);
        // A line of exactly `chars` characters stays one line (mutant > -> >=).
        assert_eq!(wrap(&[("AAAA BBBB".into(), WORD)], 9).len(), 1);
        assert_eq!(wrap(&[("AAAA BBBBB".into(), WORD)], 9).len(), 2);
        // The column after a cut = 2 + the word (mutant += -> *=); a run of another colour stays its own part.
        assert_eq!(wrap(&[("AAAAAAA CCC D".into(), WORD)], 7).len(), 2);
        assert_eq!(wrap(&[("A".into(), YEL), ("B".into(), WORD)], 40), vec![vec![("A".to_string(), YEL), ("B".to_string(), WORD)]]);
        // A cut at an empty word (two blanks) leaves column 2: a long word there stays on that line (col > 2).
        assert_eq!(wrap(&[("AAAAA  BBBBBB".into(), WORD)], 5).len(), 2);
        assert_eq!(chars(BASE.2), 53);
    }

    #[test]
    fn scroll_back_stays_on_new_lines() {
        let mut s = Scroll::default();
        s.follow(10, 10);
        assert_eq!(s.back, 0);
        s.wheel(false, 10);
        s.wheel(false, 10);
        assert_eq!(s.back, 2);
        s.follow(13, 13);
        assert_eq!(s.back, 5, "3 new lines: the view stays");
        s.wheel(true, 13);
        assert_eq!(s.back, 4);
        for _ in 0..9 {
            s.wheel(true, 13);
        }
        assert_eq!(s.back, 0);
        s.follow(20, 20);
        assert_eq!(s.back, 0, "at the bottom: new lines show");
        for _ in 0..50 {
            s.wheel(false, 20);
        }
        assert_eq!(s.back, 19, "at most to the oldest line");
    }

    #[test]
    fn hole_holds_its_rect() {
        set_hole(Some(BASE));
        assert!(in_hole(48, 118) && in_hole(271, 181) && !in_hole(47, 118) && !in_hole(272, 150) && !in_hole(100, 117));
        assert!(!in_hole(100, BASE.1 + BASE.3), "the row under the window");
        set_hole(None);
        assert!(!in_hole(100, 150));
    }

    /// #107 LOG tab: the ja1.cfg words of a filter and back; the defaults of the Insert (SHOW all on but ROLLS,
    /// DEBUG off).
    #[test]
    fn filter_words_round_trip() {
        let d = Filter::default();
        assert_eq!(d.to_words(), "fight,shots,speech,messages,walk,sight,ap,hp,items,ai");
        assert_eq!(Filter::from_words(&d.to_words()), d);
        assert_eq!(Filter::from_words("none").to_words(), "none");
        assert_eq!(Filter::from_words(" Fight , debug,bogus"), {
            let mut f = Filter::from_words("none");
            f.set(0, true);
            f.set(5, true);
            f
        });
        for i in 0..SWITCHES.len() {
            let mut f = d;
            f.set(i, !d.get(i));
            assert_ne!(f, d, "switch {i}");
            assert_eq!(f.get(i), !d.get(i));
            assert_eq!(Filter::from_words(&f.to_words()), f);
        }
        assert!(!d.get(99));
    }

    /// Bug 12-04 (J froze a play with a 16 MB events.log): `file_tail` reads from the end until the span start shows,
    /// leaves out the `ev rnd` lines of an old file, and gives the whole file for ALL.
    #[test]
    fn file_tail_reads_from_the_end() {
        let dir = std::env::temp_dir().join(format!("ja1_file_tail_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("events.log");
        let mut t = String::from("ev enter 1 A1\nev day 1\n");
        for i in 0..40000 {
            t.push_str(&format!("ev rnd 100 {}\n", i % 100));
        }
        t.push_str("ev enter 2 B2\nev walk merc 0 1->2\nev rnd 6 3\n");
        std::fs::write(&p, &t).unwrap();
        let s = file_tail(&p, Span::Sector).unwrap();
        assert_eq!(s, vec!["ev enter 2 B2".to_string(), "ev walk merc 0 1->2".to_string()]);
        // DAY: the start is 40000 lines back (past the first chunks); here the whole file comes and span_lines cuts it.
        let d = span_lines(&[], Span::Day, || file_tail(&p, Span::Day));
        assert_eq!(d, vec!["ev day 1".to_string(), "ev enter 2 B2".to_string(), "ev walk merc 0 1->2".to_string()]);
        let a = file_tail(&p, Span::All).unwrap();
        assert_eq!(a.len(), 4);
        assert_eq!(span_lines(&[], Span::Sector, || file_tail(&p, Span::Sector))[0], "ev enter 2 B2");
        // Agy review: a last line with no line end (a write in progress) stays out.
        std::fs::write(&p, format!("{t}ev turn 3 side")).unwrap();
        assert_eq!(file_tail(&p, Span::Sector).unwrap().len(), 2);
        assert_eq!(file_tail(&p, Span::All).unwrap().len(), 4);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
