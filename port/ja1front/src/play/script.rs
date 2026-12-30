use crate::invscreen::InvPoll;
use crate::soldier::REC;
use crate::world::World;
use ja1logic::ffi::ja1_clock_steps;
use super::host::*;
use super::runtime::{popup_of, soldier_tile, Input, Play};
use super::session::Session;

/// The x of an office poll that is the test line `latch N`: it sets `invextra::latch` to N (y) when the polls run.
pub const LATCH_POLL: i32 = i32::MIN;
/// x of an office poll that is the test line `wheel N` (Insert #14709 part 3): one wheel notch on the A.I.M. screen,
/// N = 1 down / -1 up.
pub const WHEEL_POLL: i32 = i32::MIN + 1;
/// x of an office poll that is the test line `profpoke ID OFF VAL` (Insert #14891 grab): profile ID's byte OFF = VAL
/// when the polls run (y = ID * 256 + OFF, b = VAL), e.g. the level +0x44 that sets the trait rank on the A.I.M. page.
pub const PROF_POLL: i32 = i32::MIN + 2;

/// One command of a play script (section 8 "Play script").
#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    /// N passes with no input.
    Wait(u32),
    /// A message box stays open MS ms (panel.md "Other users of Lock"): MS / 10 locked timer ticks.
    BoxWait(u32),
    /// Key S (panel.md "Key S: all stat popups"): the stat popups show MS ms, then a key ends them (MS / 10 locked
    /// timer ticks with clock switch 1).
    StatKey(u32),
    /// `switch K I.. [open]`: panel.md "The switch view" of slot K, presses on switches I.., then closed (or left
    /// open with `open`).
    Switch(u8, Vec<usize>, bool),
    /// One pass with this input.
    Do(Input),
    /// Key I: the inventory screen with these polls (the `inv` lines after it), then one pass.
    Inventory(Vec<InvPoll>),
    /// `pay X Y B A`: one poll of the morning's "Not enough funds" dialog (world_load.md section 9 step 1): mouse
    /// (X, Y), buttons B, A = the answer (0 / 1) to the question that this poll asks; the polls run at the next `day`.
    Pay(i32, i32, i32, bool, i32),
    /// (x = LATCH_POLL: the test line `latch N`.)
    Office(i32, i32, i32, Vec<u8>),
    /// A test line: the old debt of profile P (+0x3E, as a fire on the hire day leaves it, dismiss.rs `fire_yes`).
    AimDebt(usize, u16),
    /// `menu X Y B [K,K,...]`: a poll of the main menu screens (world_load.md section 12).
    Menu(i32, i32, i32, Vec<u8>),
    /// `eod N`: the end-of-day screen answers 1 at its poll number N (no pass of its own).
    Eod(u32),
    /// world_load.md section 9 step 3: the sunrise screen skips at poll N.
    Sunrise(u32),
    /// `day`: the day loop's steps 1..3 (section 9).
    Day,
    /// `map S MODE B`: a click on the day loop's island map.
    Map(i32, i32, i32),
    /// `amap X Y B`: the window's island map screen at game pixel (X, Y): B = 0 the mouse moves there, 1 a left
    /// press and release, 2 a right press and release; `amap key C` (C = a byte: 13 Enter, 27 Escape, 69 E ...);
    /// `amap wheel N`: one notch of the mouse wheel, N = 1 down / -1 up (x = -4, Insert #14709 part 3).
    Amap(i32, i32, i32),
    /// `gmap X Y B` / `gmap key C` / `gmap open`: the guard screen (tactical key M) as `amap` (B 0 move, 1 left,
    /// 2 right press and release); Ctrl is the `ctrl` line's state. Only while the sector is not left.
    Gmap(i32, i32, i32),
    /// `start A`: Enter on the day loop's map; op 303 answers A.
    /// `start A [B]`: the answer A of op 303; B = 1: the start button (strategic.md "Start the day"), else Enter.
    Start(i32, i32),
    /// `clock`: the line `clock H:MM hours D minutes M` (no pass of its own).
    Clock,
    /// `practice`: per merc slot k 0..7 the line `practice k` + its nine practice counters (no pass of its own).
    Practice,
    /// sound.md "Output": a line `sound N1 N2 ...` with the samples started since the last one.
    Sound,
    /// music.md "Output and script line".
    Music,
    /// `blast T K`: check aid (no game input): the library's explosion (op 90) of kind K at map tile T, thrower 0,
    /// hit 1, as a set explosive that goes off there (no pass of its own).
    Blast(i32, i32),
    /// `mine TILE COND` (test setup): a set mine on TILE.
    Mine(i32, i32),
    /// Test line `gas TILE TURNS RADIUS`: gas cloud 0 (g_gasClouds 0x22A44E: u16 tile, i16 turns, i16 radius).
    Gas(i32, i32, i32),
    /// Test line `hp SLOT VALUE`: sets the health byte of a soldier.
    Hp(i32, i32),
    /// Test line `poke SLOT OFFSET VALUE`: sets one byte of a soldier record (Insert #14269: a jammed gun, +0x01 = -1).
    /// SLOT 48 = the sector_state row (9 bytes) of the current sector (Insert #17212: an owned bit cleared in play).
    Poke(i32, i32, i32),
    /// #79 merc marks key: `key B` (false, cycle the place) / `key Shift+B` (true, show / hide).
    Marks(bool),
    /// Key R: the 1.13b key's mark clear, then the #81 item_ping start (mod on).
    Ping,
    /// Test line `stop SLOT`: the writes of StopAnim (S, 0) 0x196F8, the stop of a new sighting in a walk (task kept).
    Stop(i32),
    /// Test only: `tile SLOT TILE` puts a soldier on a tile (enemies are not in a day save). The tile map moves with it.
    Tile(i32, i32),
    /// Test line `hit K HEIGHT DAMAGE`: HitLocationDamage on soldier K.
    Hit(i32, i32, i32),
    /// `seed N`: the random seed becomes N (validate/replay_week.py writes the same seed into the original).
    Seed(u32),
    ClockSeed(u32),
    FrameFree,
    SetupSeed(u32),
    CompressDay,
    /// `opt X Y [L]` / `opt esc`: one pass of the Control Panel (panel.md), the mouse at game pixel (X, Y), L = a
    /// left click; the first line opens it (no pass of the game meanwhile).
    Opt(i32, i32, bool, bool),
    Quick(bool),
    /// `item TILE TYPE COND [B6 [B8]]` (test setup): a found item (count 1, byte 6 = B6, default 1 as the hand search leaves
    /// it; 0 = not seen yet; byte 8 = the mark of a gun of the mods) on TILE.
    Item(i32, i32, i32, i32, u8),
    /// `corpse Y|N`: the answer to the next op 292 corpse_ask question; no pass of its own.
    Corpse(bool),
    /// `disarm Y|N`: the answer to the next op 345 disarm_ask question; no pass of its own.
    Disarm(bool),
    /// `raise up|down|ok|no ...`: the presses in the next op 297 salary box (0 NO, 1 OK, 2 down, 3 up); no pass of
    /// its own.
    /// `micky WORD ...`: presses on the gun dealer's panel.
    Micky(Vec<crate::mickyui::Key>),
    Raise(Vec<usize>),
    /// `abort R`: key A answered Y, then R (true = restart) for "RESTART this day?", in one pass.
    Abort(bool),
    /// `trav N|E|S|W`: key T and the popup's pick (soldier_update.md "Traverse to a neighbour sector"), in one
    /// pass; with result 1 the move runs. Writes `trav D sector S tile T` or `trav D refused`.
    Trav(i32),
    /// `hover T`: the mouse over map tile T (-1 = off the map); no pass of its own.
    Hover(i32),
    /// `keyflags N`: the keyboard flags 0x22A46C from now on (a window key hold; 4 = left Ctrl).
    KeyFlags(u16),
    /// `pointer X Y`: the mouse at screen point (X, Y) (panel.md "Mouse-edge scroll"; X = -1: the mouse leaves the
    /// window); no pass of its own.
    Pointer(i32, i32),
    /// `dragto T DX DY`: a left press on T at screen point (160, 100), then the mouse at (160 + DX, 100 + DY) with
    /// the button still held (cursor.md "Drag to an edge"); writes `dragto dir D cursor V` (V = the drag cursor,
    /// 0 = the press value); no pass of its own. `dragto up` releases it and runs one pass with the release.
    DragTo(i32, i32, i32),
    DragUp,
    /// `dragto right`: the right button pressed and released while the left one is held (cursor.md "ALL-move");
    /// writes `allmove on` or `allmove refused`; no pass of its own.
    DragRight,
    /// `view T`: the window's arrows put the view's top left tile at T (view_x / view_y); no pass of its own.
    View(i32),
}

/// Parses a play script: one command per line (`wait N`, `click T`, `key K` with K = D or 1..8); a line that
/// starts with `#` (after blanks) is a comment; empty lines are skipped.
pub fn parse_script(text: &str) -> Result<Vec<Cmd>, String> {
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let bad = || format!("script line {}: {:?}", n + 1, line);
        let mut it = l.split_whitespace();
        let cmd = it.next().ok_or_else(bad)?;
        if cmd == "framefree" {
            out.push(Cmd::FrameFree);
            continue;
        }
        if cmd == "compressday" || cmd == "day" || cmd == "clock" || cmd == "practice" || cmd == "sound" || cmd == "music" {
            if it.next().is_some() {
                return Err(bad());
            }
            out.push(match cmd { "compressday" => Cmd::CompressDay, "day" => Cmd::Day, "clock" => Cmd::Clock, "sound" => Cmd::Sound, "music" => Cmd::Music, _ => Cmd::Practice });
            continue;
        }
        let arg = it.next().ok_or_else(bad)?;
        if cmd == "item" {
            let num = |v: Option<&str>| -> Result<i32, String> { v.ok_or_else(bad)?.parse().map_err(|_| bad()) };
            let (t, ty, c) = (num(Some(arg))?, num(it.next())?, num(it.next())?);
            let b6 = match it.next() {
                None => 1,
                v => num(v)?,
            };
            // byte +8 of the entry: the mark of a gun of the mods (guns::mark_of)
            let b8 = it.next().map_or(Ok(0), |v| v.parse().map_err(|_| bad()))?;
            if it.next().is_some() {
                return Err(bad());
            }
            out.push(Cmd::Item(t, ty, c, b6, b8));
            continue;
        }
        if cmd == "seed" {
            out.push(Cmd::Seed(arg.parse().map_err(|_| bad())?));
            continue;
        }
        if cmd == "clockseed" {
            out.push(Cmd::ClockSeed(arg.parse().map_err(|_| bad())?));
            continue;
        }
        if cmd == "stop" {
            out.push(Cmd::Stop(arg.parse().map_err(|_| bad())?));
            continue;
        }
        if cmd == "setupseed" {
            out.push(Cmd::SetupSeed(arg.parse().map_err(|_| bad())?));
            continue;
        }
        if cmd == "hit" || cmd == "gas" || cmd == "poke" {
            let num = |v: Option<&str>| -> Result<i32, String> { v.ok_or_else(bad)?.parse().map_err(|_| bad()) };
            let (k, h, d) = (num(Some(arg))?, num(it.next())?, num(it.next())?);
            if it.next().is_some() {
                return Err(bad());
            }
            if cmd == "poke" && !((0..48).contains(&k) && (0..512).contains(&h) || k == 48 && (0..9).contains(&h)) {
                return Err(bad());
            }
            out.push(match cmd { "hit" => Cmd::Hit(k, h, d), "poke" => Cmd::Poke(k, h, d), _ => Cmd::Gas(k, h, d) });
            continue;
        }
        if cmd == "blast" || cmd == "mine" || cmd == "hp" || cmd == "tile" {
            let num = |v: Option<&str>| -> Result<i32, String> { v.ok_or_else(bad)?.parse().map_err(|_| bad()) };
            let (t, k) = (num(Some(arg))?, num(it.next())?);
            if it.next().is_some() {
                return Err(bad());
            }
            out.push(match cmd {
                "mine" => Cmd::Mine(t, k),
                "hp" => Cmd::Hp(t, k),
                "tile" => Cmd::Tile(t, k),
                _ => Cmd::Blast(t, k),
            });
            continue;
        }
        if cmd == "start" {
            let a = arg.parse().map_err(|_| bad())?;
            let b = match it.next() {
                None => 0,
                Some(v) => v.parse().map_err(|_| bad())?,
            };
            if it.next().is_some() {
                return Err(bad());
            }
            out.push(Cmd::Start(a, b));
            continue;
        }
        if cmd == "map" {
            let num = |v: Option<&str>| -> Result<i32, String> { v.ok_or_else(bad)?.parse().map_err(|_| bad()) };
            let (sec, mode, b) = (num(Some(arg))?, num(it.next())?, num(it.next())?);
            if it.next().is_some() {
                return Err(bad());
            }
            out.push(Cmd::Map(sec, mode, b));
            continue;
        }
        if cmd == "amap" {
            let num = |v: Option<&str>| -> Result<i32, String> { v.ok_or_else(bad)?.parse().map_err(|_| bad()) };
            // `amap latch N`: the test line `latch N` in order with the map polls (x = -2).
            // `amap ctrl N`: the Ctrl key is held (1) or not (0) for the next map presses, as `map.keys` in the window.
            let c = if arg == "key" {
                (-1, num(it.next())?, 0)
            } else if arg == "ctrl" {
                (-3, num(it.next())?, 0)
            } else if arg == "latch" {
                (-2, num(it.next())?.clamp(0, 3), 0)
            } else if arg == "wheel" {
                (-4, num(it.next())?.signum(), 0)
            } else {
                (num(Some(arg))?, num(it.next())?, num(it.next())?)
            };
            if it.next().is_some() || !(0..=2).contains(&(c.2 & !48)) {
                return Err(bad());
            }
            out.push(Cmd::Amap(c.0, c.1, c.2));
            continue;
        }
        if cmd == "gmap" {
            let num = |v: Option<&str>| -> Result<i32, String> { v.ok_or_else(bad)?.parse().map_err(|_| bad()) };
            let c = match arg {
                "open" => (-2, 0, 0),
                "key" => (-1, num(it.next())?, 0),
                _ => (num(Some(arg))?, num(it.next())?, num(it.next())?),
            };
            if it.next().is_some() || !(0..=2).contains(&c.2) {
                return Err(bad());
            }
            out.push(Cmd::Gmap(c.0, c.1, c.2));
            continue;
        }
        if cmd == "pay" {
            let num = |v: Option<&str>| -> Result<i32, String> { v.ok_or_else(bad)?.parse().map_err(|_| bad()) };
            let (x, y, b, a) = (num(Some(arg))?, num(it.next())?, num(it.next())?, num(it.next())?);
            let ms = match it.next() {
                Some(v) => num(Some(v))?,
                None => 0,
            };
            if it.next().is_some() || !(0..=1).contains(&a) {
                return Err(bad());
            }
            out.push(Cmd::Pay(x, y, b, a == 1, ms));
            continue;
        }
        if cmd == "office" || cmd == "slots" || cmd == "menu" || cmd == "aim" {
            let num = |v: Option<&str>| -> Result<i32, String> { v.ok_or_else(bad)?.parse().map_err(|_| bad()) };
            let (x, y, b) = (num(Some(arg))?, num(it.next())?, num(it.next())?);
            let keys = match it.next() {
                None => vec![],
                Some(k) => k.split(',').map(|v| v.parse::<u8>().map_err(|_| bad())).collect::<Result<Vec<u8>, String>>()?,
            };
            if it.next().is_some() {
                return Err(bad());
            }
            out.push(if cmd == "menu" { Cmd::Menu(x, y, b, keys) } else { Cmd::Office(x, y, b, keys) });
            continue;
        }
        if cmd == "latch" {
            // A test line: the button start flags 0x284F1A / 0x284F1C (bit 0 left, bit 1 right) as a box that a key
            // ended under a held button leaves them; it acts in order with the office / A.I.M. polls.
            let v = arg.parse::<u8>().map_err(|_| bad())?;
            if v > 3 || it.next().is_some() {
                return Err(bad());
            }
            out.push(Cmd::Office(LATCH_POLL, v as i32, 0, vec![]));
            continue;
        }
        if cmd == "wheel" {
            let v = arg.parse::<i32>().map_err(|_| bad())?;
            if v == 0 || it.next().is_some() {
                return Err(bad());
            }
            out.push(Cmd::Office(WHEEL_POLL, v.signum(), 0, vec![]));
            continue;
        }
        if cmd == "profpoke" {
            let n: Vec<i32> = std::iter::once(arg).chain(it.by_ref()).map(|v| v.parse::<i32>().map_err(|_| bad())).collect::<Result<_, _>>()?;
            if n.len() != 3 || !(0..77).contains(&n[0]) || !(0..crate::aim::PROFILE as i32).contains(&n[1]) || !(0..256).contains(&n[2]) {
                return Err(bad());
            }
            out.push(Cmd::Office(PROF_POLL, n[0] * 256 + n[1], n[2], vec![]));
            continue;
        }
        if cmd == "aimdebt" {
            let p = arg.parse::<usize>().map_err(|_| bad())?;
            let n = it.next().ok_or_else(bad)?.parse::<u16>().map_err(|_| bad())?;
            out.push(Cmd::AimDebt(p, n));
            continue;
        }
        if cmd == "inv" {
            let num = |v: Option<&str>| -> Result<i32, String> { v.ok_or_else(bad)?.parse().map_err(|_| bad()) };
            let (x, y, b) = (num(Some(arg))?, num(it.next())?, num(it.next())?);
            let keys = match it.next() {
                None => vec![],
                Some("Esc") => vec![0x1B],
                Some("Enter") => vec![0x0D],
                Some(k) if k.len() == 1 => vec![k.as_bytes()[0].to_ascii_uppercase()],
                Some(_) => return Err(bad()),
            };
            if it.next().is_some() {
                return Err(bad());
            }
            // inv lines with no screen open are ignored.
            if let Some(Cmd::Inventory(polls)) = out.last_mut() {
                polls.push(InvPoll { x, y, buttons: b as u8, flags: 0, keys });
            }
            continue;
        }
        if cmd == "opt" {
            if arg == "esc" {
                if it.next().is_some() {
                    return Err(bad());
                }
                out.push(Cmd::Opt(0, 0, false, true));
                continue;
            }
            let x = arg.parse().map_err(|_| bad())?;
            let y = it.next().ok_or_else(bad)?.parse().map_err(|_| bad())?;
            let left = match (it.next(), it.next()) {
                (None, None) => false,
                (Some("L"), None) => true,
                _ => return Err(bad()),
            };
            out.push(Cmd::Opt(x, y, left, false));
            continue;
        }
        // `drag T N|E|S|W`: a left press on T dragged toward that sector edge, then released (cursor.md "Drag to an
        // edge"); writes `drag D result R` and, when the squad leaves, `trav D sector S tile T` as `trav`.
        if cmd == "drag" {
            let tile = arg.parse().map_err(|_| bad())?;
            let dir = match it.next() {
                Some("N") => 10,
                Some("E") => 11,
                Some("S") => 12,
                Some("W") => 13,
                _ => return Err(bad()),
            };
            out.push(Cmd::Do(Input::Drag { tile, dir, shift: false, alt: false }));
            continue;
        }
        // `rturn T` / `rlook T`: the right button held on T with a left press / a drag down by 11 pixels
        // (cursor.md "Clicks", right step 3), then released.
        if cmd == "rturn" || cmd == "rlook" {
            let tile = arg.parse().map_err(|_| bad())?;
            let (left, y) = if cmd == "rturn" { (true, 100) } else { (false, 111) };
            out.push(Cmd::Do(Input::RHold { tile, shift: false, alt: false, y: 100 }));
            out.push(Cmd::Do(Input::Poll { left, right: true, y }));
            out.push(Cmd::Do(Input::Poll { left: false, right: false, y }));
            continue;
        }
        // `rright T`: #80 mod hold_actions: the right button held on T, moved right past the line, then released.
        // `rup T`: #80 mod hold_actions: the right button held on T, moved up past the line, then released.
        if cmd == "rup" {
            let tile = arg.parse().map_err(|_| bad())?;
            out.push(Cmd::Do(Input::RHold { tile, shift: false, alt: false, y: 100 }));
            out.push(Cmd::Do(Input::Poll { left: false, right: true, y: 100 }));
            out.push(Cmd::Do(Input::HoldUp { y: 100 }));
            continue;
        }
        if cmd == "rright" {
            let tile = arg.parse().map_err(|_| bad())?;
            out.push(Cmd::Do(Input::RHold { tile, shift: false, alt: false, y: 100 }));
            out.push(Cmd::Do(Input::Poll { left: false, right: true, y: 100 }));
            out.push(Cmd::Do(Input::HoldRight { y: 100 }));
            continue;
        }
        if cmd == "dragto" {
            if arg == "up" {
                out.push(Cmd::DragUp);
            } else if arg == "right" {
                out.push(Cmd::DragRight);
            } else {
                let mut n = || it.next().and_then(|v| v.parse().ok()).ok_or_else(bad);
                let (dx, dy) = (n()?, n()?);
                out.push(Cmd::DragTo(arg.parse().map_err(|_| bad())?, dx, dy));
            }
            continue;
        }
        // `micky WORD ...`: presses on the panel of the gun dealer on a morning that he comes (mickyui.rs key_of).
        if cmd == "micky" {
            let v: Option<Vec<_>> = std::iter::once(arg).chain(it.by_ref()).map(crate::mickyui::key_of).collect();
            out.push(Cmd::Micky(v.ok_or_else(bad)?));
            continue;
        }
        // `raise up|down|ok|no ...`: the presses of the next op 297 salary box.
        if cmd == "raise" {
            let mut v = Vec::new();
            for a in std::iter::once(arg).chain(it.by_ref()) {
                v.push(match a {
                    "no" => 0,
                    "ok" => 1,
                    "down" => 2,
                    "up" => 3,
                    _ => return Err(bad()),
                });
            }
            out.push(Cmd::Raise(v));
            continue;
        }
        // `switch K I.. [open]`: the switch view of slot K (panel.md), presses on switches I (0..2).
        if cmd == "switch" {
            let k = arg.parse().map_err(|_| bad())?;
            let (mut is, mut open) = (Vec::new(), false);
            for t in it.by_ref() {
                match t {
                    "open" => open = true,
                    _ => is.push(t.parse::<usize>().ok().filter(|&i| i < 3).ok_or_else(bad)?),
                }
            }
            out.push(Cmd::Switch(k, is, open));
            continue;
        }
        // `strip X L|R|C [Y]`: a left / right / Ctrl-left press on the bottom strip at x X, row Y (190) (panel.md).
        if cmd == "strip" {
            let x = arg.parse().map_err(|_| bad())?;
            let (right, ctrl) = match it.next() {
                Some("L") => (false, false),
                Some("R") => (true, false),
                Some("C") => (false, true),
                _ => return Err(bad()),
            };
            let y = it.next().map_or(Ok(190), |y| y.parse().map_err(|_| bad()))?;
            if it.next().is_some() {
                return Err(bad());
            }
            out.push(Cmd::Do(Input::Strip { x, y, right, ctrl }));
            continue;
        }
        // `pointer X Y` / `pointer -1` (panel.md "Mouse-edge scroll").
        if cmd == "pointer" {
            let x: i32 = arg.parse().map_err(|_| bad())?;
            let y = if x < 0 { 0 } else { it.next().and_then(|v| v.parse().ok()).ok_or_else(bad)? };
            if it.next().is_some() {
                return Err(bad());
            }
            out.push(Cmd::Pointer(x, y));
            continue;
        }
        if it.next().is_some() {
            return Err(bad());
        }
        out.push(match cmd {
            "eod" => Cmd::Eod(arg.parse().map_err(|_| bad())?),
            "sunrise" => Cmd::Sunrise(arg.parse().map_err(|_| bad())?),
            "hover" => Cmd::Hover(arg.parse().map_err(|_| bad())?),
            "keyflags" => Cmd::KeyFlags(arg.parse().map_err(|_| bad())?),
            "view" => Cmd::View(arg.parse().map_err(|_| bad())?),
            "corpse" => match arg {
                "Y" | "y" => Cmd::Corpse(true),
                "N" | "n" => Cmd::Corpse(false),
                _ => return Err(bad()),
            },
            "disarm" => match arg {
                "Y" | "y" => Cmd::Disarm(true),
                "N" | "n" => Cmd::Disarm(false),
                _ => return Err(bad()),
            },
            "quick" => match arg {
                "Y" | "y" => Cmd::Quick(true),
                "N" | "n" => Cmd::Quick(false),
                _ => return Err(bad()),
            },
            "abort" => match arg {
                "0" => Cmd::Abort(false),
                "1" => Cmd::Abort(true),
                _ => return Err(bad()),
            },
            "trav" => Cmd::Trav(match arg {
                "N" | "n" => 10,
                "E" | "e" => 11,
                "S" | "s" => 12,
                "W" | "w" => 13,
                _ => return Err(bad()),
            }),
            "wait" => Cmd::Wait(arg.parse().map_err(|_| bad())?),
            "boxwait" => Cmd::BoxWait(arg.parse().map_err(|_| bad())?),
            "statkey" => Cmd::StatKey(arg.parse().map_err(|_| bad())?),
            "click" => Cmd::Do(Input::Click { tile: arg.parse().map_err(|_| bad())?, shift: false, alt: false }),
            // cursor.md "Clicks": a left click with Alt held.
            "altclick" => Cmd::Do(Input::Click { tile: arg.parse().map_err(|_| bad())?, shift: false, alt: true }),
            // cursor.md "Debug keys (level 4)": a left click with Shift held.
            "shiftclick" => Cmd::Do(Input::Click { tile: arg.parse().map_err(|_| bad())?, shift: true, alt: false }),
            // A left click on the face of slot K (0..7): SlotMouse ("cont" or choose the merc).
            // The mouse over the face of slot K (0..7; any other number: off the faces).
            "face" => Cmd::Do(Input::Face(arg.parse().map_err(|_| bad())?)),
            // #83 enemy_row: a socket click (the view centres on tile N).
            "viewto" => Cmd::Do(Input::ViewTo(arg.parse().map_err(|_| bad())?)),
            "portrait" => Cmd::Do(Input::Portrait(arg.parse().ok().filter(|&k: &u8| k < 8).ok_or_else(bad)?, false)),
            "rclick" => Cmd::Do(Input::RClick { tile: arg.parse().map_err(|_| bad())?, shift: false, alt: false }),
            "key" => match arg {
                "D" | "d" => Cmd::Do(Input::EndTurn),
                "I" | "i" => Cmd::Inventory(Vec::new()),
                "C" | "c" => Cmd::Do(Input::Compress),
                "F9" => Cmd::Do(Input::SeesLine),
                "Escape" => Cmd::Do(Input::Escape),
                "PgUp" => Cmd::Do(Input::View(1)),
                "PgDn" => Cmd::Do(Input::View(2)),
                "Insert" => Cmd::Do(Input::View(3)),
                "Tab" => Cmd::Do(Input::View(4)),
                "P" | "p" => Cmd::Do(Input::Pause),
                "Z" | "z" => Cmd::Do(Input::Popup),
                "L" | "l" => Cmd::Do(Input::SayAgain),
                "Space" => Cmd::Do(Input::NextMerc),
                "Enter" => Cmd::Do(Input::NextEnemy),
                "X" | "x" => Cmd::Do(Input::Swap),
                "V" | "v" => Cmd::Do(Input::Version),
                "Up" => Cmd::Do(Input::Arrow(0x48)),
                "Left" => Cmd::Do(Input::Arrow(0x4B)),
                "Right" => Cmd::Do(Input::Arrow(0x4D)),
                "Down" => Cmd::Do(Input::Arrow(0x50)),
                "+" | "-" | "." | "," => Cmd::Do(Input::Volume(arg.as_bytes()[0])),
                "Ctrl+F" => Cmd::Do(Input::ForceTurn),
                "B" | "b" if ja1logic::guns::bursts_on() => Cmd::Do(Input::Burst),
                "B" | "b" => Cmd::Marks(false),
                "R" | "r" => Cmd::Ping,
                "Shift+B" => Cmd::Marks(true),
                k if crate::debugkeys::parse(k).is_some() => Cmd::Do(Input::Debug(crate::debugkeys::parse(k).unwrap())),
                k if k.len() == 1 && ("1"..="8").contains(&k) => Cmd::Do(Input::Merc(k.as_bytes()[0] - b'1', false)),
                // Alt + 1..8: SelectMerc with force = 1 (selects a merc off the view at once).
                k if k.len() == 5 && k.starts_with("Alt+") && ("1"..="8").contains(&&k[4..]) => {
                    Cmd::Do(Input::Merc(k.as_bytes()[4] - b'1', true))
                }
                _ => return Err(bad()),
            },
            _ => return Err(bad()),
        });
    }
    Ok(out)
}

/// Runs a play script, one tick per pass. After the sector was left only the day lines run (section 9; the
/// others are ignored until the sector is entered again). `inv` runs the inventory screen of a `key I` line with
/// its polls. The day lines' stdout lines go to `play.day.lines`; a failed sector entry ends the script (Err).
pub fn run_script(w: &mut World, play: &mut Play, cmds: &[Cmd], inv: &mut dyn FnMut(&mut World, &mut Play, &[InvPoll]))
                  -> Result<(), String> {
    run_script_part(w, play, cmds, inv).map(|_| ())
}

/// As `run_script`, but it stops after the line whose office ended with Leave (world_load.md section 12) and
/// returns the number of lines it ran (all of them when it did not stop). `menu` lines do nothing here.
pub fn run_script_part(w: &mut World, play: &mut Play, cmds: &[Cmd], inv: &mut dyn FnMut(&mut World, &mut Play, &[InvPoll]))
                       -> Result<usize, String> {
    for (i, c) in cmds.iter().enumerate() {
        if play.day.to_menu {
            return Ok(i);
        }
        // A pick-up opened the inventory screen (op 344): the next `key I` line with its `inv` lines is that screen;
        // any other line closes it at once (no polls).
        if play.host.pick_inv.is_some() && !matches!(c, Cmd::Inventory(_)) {
            inv(w, play, &[]);
        }
        play.leave_late(w);
        if let Cmd::Menu(..) = c {
            continue;
        }
        // SPEC GAP: `clock` runs before and after the sector was left (it only prints).
        if *c == Cmd::Clock {
            let k = &w.clock;
            play.day.lines.push(format!("clock {} hours {} minutes {}", clock_text(w), k.hours, k.minutes));
            continue;
        }
        if *c == Cmd::Music {
            play.day.lines.push(crate::music::with(|m| m.line()));
            continue;
        }
        if *c == Cmd::Sound {
            let l = play.host.sound.line();
            play.day.lines.push(l);
            continue;
        }
        if *c == Cmd::Practice {
            for k in 0..8 {
                let row = &w.stat_progress[0x12 * k..0x12 * k + 0x12];
                let v: Vec<String> = row.chunks(2).map(|b| i16::from_le_bytes([b[0], b[1]]).to_string()).collect();
                play.day.lines.push(format!("practice {} {}", k, v.join(" ")));
            }
            continue;
        }
        if let Cmd::Pay(x, y, b, a, ms) = *c {
            play.host.pay_polls.push_back((x, y, b, a, ms));
            continue;
        }
        // The answers to op 345 disarm_ask and op 292 corpse_ask, before and after the sector was left.
        if let Cmd::Disarm(y) = *c {
            play.host.disarm_answers.push_back(y);
            continue;
        }
        if let Cmd::Corpse(y) = *c {
            play.host.corpse_answers.push_back(y);
            continue;
        }
        if let Cmd::Raise(v) = c {
            play.host.raise_presses.push_back(v.clone());
            continue;
        }
        if let Cmd::Office(x, y, b, keys) = c {
            play.host.office_polls.push_back((*x, *y, *b, keys.clone()));
            continue;
        }
        if let Cmd::AimDebt(p, n) = *c {
            play.host.aim_debt = Some((p, n));
            continue;
        }
        // A written seed also counts behind the sector end: the day-end screens draw before the first clock step.
        if let Cmd::Seed(n) = c {
            play.host.rng.seed = *n;
            if play.host.rng_log {
                crate::elog!("seedset {:08x}", *n);
            }
            continue;
        }
        let day_line = matches!(c, Cmd::Day | Cmd::Map(..) | Cmd::Amap(..) | Cmd::Micky(..) | Cmd::Start(..));
        // SPEC GAP: a day line while the sector was not left is ignored, and so are `map` / `start` before `day`.
        // After a game end (world_load.md section 9 step 0) no line does anything.
        if play.day.game_over.is_some() {
            continue;
        }
        if play.left != day_line || (matches!(c, Cmd::Map(..) | Cmd::Amap(..) | Cmd::Micky(..) | Cmd::Start(..)) && !play.day.map_open) {
            continue;
        }
        // `dragto up`: the release's input runs as a `Do` line.
        let up;
        let c = if let Cmd::DragUp = c {
            let (x, y) = play.drag.map_or((160, 100), |d| d.at);
            up = play.drag_step(w, x, y, 0).map(Cmd::Do);
            match &up {
                Some(c) => c,
                None => continue,
            }
        } else {
            c
        };
        // The popups of key S go away with the next line.
        play.stat_shown = None;
        match c {
            Cmd::Day => {
                let (m, d) = play.day_steps(w);
                play.script_guide(crate::ctlpanel::sub_byte(w.update.opt_step_text));
                if play.day.to_menu {
                    // Section 12: the office ended with Leave; no sunrise, no map.
                    play.day.lines.extend(play.host.office_lines.iter().cloned());
                    continue;
                }
                if let Some(r) = play.day.verdict {
                    let word = play.day.rating.map(|r| crate::dayloop::rating_word(r)).unwrap_or("-");
                    play.day.lines.push(format!("verdict {} rating {}", r, word));
                }
                if let Some(r) = play.day.game_over {
                    play.day.lines.push(format!("game over {}", r));
                    let (iso, exe) = play.files.clone().ok_or("game end: no CD image / JA.EXE")?;
                    play.game_end(w, &iso, &exe)?;
                    continue;
                }
                // SPEC GAP: after an abort the morning does not run; its result shows as `-`.
                play.day.lines.push(format!("day morning {} day {}", m.map(|m| m.to_string()).unwrap_or("-".into()), d));
                crate::dgvoice::reroll(); // #43 dg_voices: new picks for the new day (after the morning's quotes)
                for p in play.host.gone.clone() {
                    play.day.lines.push(format!("gone {}", p));
                }
                for &n in &play.host.pay_msgs {
                    play.day.lines.push(format!("pay message {}", n));
                }
                for &(k, f, a) in &play.host.pay_asks {
                    play.day.lines.push(format!("pay ask {} {} {}", k, f, a as u8));
                }
                for &(k, x, p) in &play.host.pay_said {
                    play.day.lines.push(format!("pay balloon {} {} {}", k, x, p));
                }
                for s in &play.host.merc_said {
                    play.day.lines.push(format!("merc say {} {} {} {} {} {}", s.k, s.x0, s.p, s.m, s.q, s.first as u8));
                }
                if play.host.pay_view.end {
                    let v = &play.host.pay_view;
                    play.day.lines.push(format!("pay end frames {:?}", v.frames));
                }
                play.day.lines.extend(play.host.office_lines.iter().cloned());
            }
            Cmd::Map(sec, mode, b) => {
                let n = play.day_map_click(w, *sec, *mode, *b);
                play.day.lines.push(format!("map {} msg {}", sec, n));
            }
            Cmd::Amap(-2, v, _) => crate::invextra::set_latch(*v as u8),
            Cmd::Amap(x, y, b) => {
                let line = play.amap_line(w, *x, *y, *b)?;
                play.day.lines.push(line);
            }
            Cmd::Gmap(x, y, b) => {
                play.gmap_line(w, *x, *y, *b)?;
            }
            Cmd::Micky(keys) => {
                let (iso, exe) = play.files.clone().ok_or("micky: no CD image / JA.EXE")?;
                let shop = crate::mickyui::Art::load(&iso, &exe).and_then(|a| Some((crate::mickyui::Shop::open(w)?, a)));
                let Some((mut s, art)) = shop else {
                    play.day.lines.push("micky -".into());
                    continue;
                };
                let end = keys.iter().any(|&k| s.press(w, art.item_types(), k));
                let rows: String = s.goods(w).iter().map(|g| format!(" {}:{}:{}:{}", g.t, g.n, g.cond, g.price) + &if g.kind != 0 { format!(":{}", g.kind) } else { String::new() }).collect();
                let held: i32 = w.stash_counts.iter().map(|&c| c as i32).sum();
                play.day.lines.push(format!("micky deals {} open {} ok {} store {} {} rows{}", s.deals, !end as u8, s.ok(w) as u8, w.stash_records.len(), held, rows));
                play.micky_last = Some(s);
            }
            Cmd::Start(a, b) => {
                play.amap = None;
                let a = *a as u32;
                let (m, r) = play.day_map_start(w, *b, Box::new(move |_| a));
                if let Some(v) = play.host.day_ask_args {
                    play.day.lines.push(format!("ask kind {} wait {} go {} number {}", v[0], v[1], v[2], v[3]));
                }
                play.day.lines.push(format!("start {} {}", m, r.map(|r| r.to_string()).unwrap_or("-".into())));
                if r == Some(1) {
                    let (iso, exe) = play.files.clone().ok_or("start: no CD image / JA.EXE for the sector entry")?;
                    // StrategicScreen 0x43E9E: the window also shows the 24 step fade and stops the music here.
                    crate::music::with(|m| m.set_volume(0, 1200));
                    play.day_enter(w, &iso, &exe)?;
                }
            }
            Cmd::BoxWait(ms) => {
                play.locked_ticks(w, false, (*ms / 10) as u64, true);
                play.day.lines.push(format!("boxwait {}", ms));
            }
            Cmd::Switch(k, is, open) => {
                if !crate::screen::switch_can_open(w, *k) {
                    play.day.lines.push(format!("switch {} refused", k));
                    continue;
                }
                // panel.md "The switch view": SlotMouse 0x11714 adds 1 to the view byte, then SetSlotView 0x332E4
                // keeps 0 or 1 (a 2 is the close, 0).
                let vb = *k as usize * REC + 0x17F;
                let _ = crate::slotmouse::view_step(&mut w.soldiers[vb - 0x17F..vb - 0x17F + REC]);
                for &i in is {
                    play.switch_press(w, *k, i);
                    play.switch_release(w, *k, i);
                }
                if !*open {
                    let _ = crate::slotmouse::view_step(&mut w.soldiers[vb - 0x17F..vb - 0x17F + REC]);
                }
                let r = &w.soldiers[*k as usize * REC..];
                play.day.lines.push(format!("switch {} flags {} {} {} reserved {} view {}", k, r[0x16A], r[0x16B], r[0x16C],
                                            r[0xEF], r[0x17F]));
            }
            Cmd::StatKey(ms) => {
                let ks = crate::screen::key_s(&w.soldiers, &mut play.cursor.over_map);
                play.day.lines.push(format!("stat popups {:?}", ks));
                play.stat_shown = Some(ks);
                play.locked_ticks(w, true, (*ms / 10) as u64, false);
            }
            Cmd::Wait(n) => {
                for _ in 0..*n {
                    play.pass(w, &[], 1);
                    play.slide_ticks(w, &crate::focus::take_slides());
                    play.script_box(crate::ctlpanel::sub_byte(w.update.opt_step_text));
                }
            }
            Cmd::Do(i) => {
                play.pass(w, &[*i], 1);
                play.slide_ticks(w, &crate::focus::take_slides());
                play.script_box(crate::ctlpanel::sub_byte(w.update.opt_step_text));
                // cursor.md "Tile popups": `popup item T pic P count C`, `popup sign T sector N` or `popup none T`;
                // the popup passes no game time.
                if let Some((t, _)) = play.popup.take() {
                    let p = popup_of(w, t);
                    play.day.lines.push(match p {
                        Some(crate::tilepopup::Popup::Item { pic, count, .. }) => format!("popup item {} pic {} count {}", t, pic, count.unwrap_or(0)),
                        Some(crate::tilepopup::Popup::Sign { sector, .. }) => format!("popup sign {} sector {}", t, sector),
                        None => format!("popup none {}", t),
                    });
                    play.last_popup = p;
                }
                if let (Input::Drag { dir, .. }, Some(out)) = (*i, play.traversed.take()) {
                    play.traverse_move(w, out)?;
                    play.traverse_theme(w);
                    let k = (w.selected as usize).min(7);
                    let t = i16::from_le_bytes([w.soldiers[k * 512 + 0x114], w.soldiers[k * 512 + 0x115]]);
                    play.day.lines.push(format!("trav {} sector {} tile {}", ["N", "E", "S", "W"][(dir - 10) as usize], w.cur_sector, t));
                }
                // `key K` with a debug key writes `debug K level L msg M|M` (cursor.md "Debug keys (level 4)").
                if let Input::Debug(code) = *i {
                    play.day.lines.push(format!("debug {} level {} msg {}", code, crate::debugkeys::level(),
                                                std::mem::take(&mut play.debug_msgs).join("|")));
                }
                // panel.md "Say it again (key L)": `again K cat C row R quote Q text T` or `again none K`.
                if std::mem::take(&mut play.again) {
                    let q = &w.last_quote;
                    let (row, quote) = (i16::from_le_bytes([q[2], q[3]]), i16::from_le_bytes([q[4], q[5]]));
                    play.day.lines.push(if q[0] <= 0x42 && (q[1] as usize) < crate::sound::CATS.len() {
                        format!("again {} cat {} row {} quote {}", q[0], q[1], row, quote)
                    } else {
                        format!("again none {}", q[0])
                    });
                    play.last_again = true;
                }
                // The debug pages (Ctrl+P, Shift+left click): `pages S p1 V,V,..  p2 .. p4 ..` (the 17 row values
                // of each page); a script waits for no key between the pages.
                if let Some(k) = play.host.debug_pages.take() {
                    let mut t = format!("pages {}", k);
                    for (n, p) in crate::debugpage::pages_of(w, k).iter().enumerate() {
                        t += &format!(" p{} {}", n + 1, p.rows.iter().map(|r| r.1.to_string()).collect::<Vec<_>>().join(","));
                    }
                    play.day.lines.push(t);
                    play.last_pages = Some(k);
                }
                // `strip X B` writes `strip X B hand T box T cursor T drop F` (types of entry 0, the box's entry,
                // the cursor item; F = cursor_drop) for the selected merc.
                if let Input::Strip { x, right, ctrl, .. } = *i {
                    let k = (w.selected as usize).min(47) * 512;
                    let e = [0usize, 7, 8, 9, 10, 11, 1][(0..7).rev().find(|&b| x >= [0, 49, 94, 139, 184, 229, 272][b] - 1).unwrap_or(0)];
                    let ty = |e: usize| w.soldiers[k + 0x0C * e];
                    let b = if right { "R" } else if ctrl { "C" } else { "L" };
                    play.day.lines.push(format!("strip {} {} hand {} box {} cursor {} drop {}", x, b, ty(0), ty(e), w.held[0], w.inv.cursor_drop));
                }
            }
            &Cmd::Opt(x, y, left, esc) => {
                // panel.md "The Control Panel": the line `opt X Y hover H switch K value V close R` (K = -1: no
                // switch changed; R = -2: still open; `opt closed` when the panel cannot open).
                if play.ctl.is_none() {
                    if play.left || w.update.screen_drawn == 0 {
                        play.day.lines.push("opt closed".into());
                        continue;
                    }
                    // When it opens: key F10 puts the cursor item back first (the line `opt back`).
                    if Session::new(w, &mut play.host).cursor_back() {
                        play.day.lines.push("opt back".into());
                    }
                    let restore = crate::restorelist::can_restore(play.day.save_dir.as_deref());
                    let quick = w.base.get(21285).is_some_and(|&b| b != 0);
                    play.ctl = Some(crate::ctlpanel::Panel::open(w, quick, restore, w.sound_setup.sound_driver, w.sound_setup.music_driver));
                }
                let cp = play.ctl.as_mut().unwrap();
                let o = cp.pass(w, x, y, left, esc);
                for _ in 0..o.clicks {
                    play.host.sound.sfx(0, 0x2B11, 20, 1);
                }
                play.host.sound.fx_off = crate::ctlpanel::fx_off(w);
                let fx_off = play.host.sound.fx_off;
                crate::sound::screen(|s| s.fx_off = fx_off);
                if let Some(on) = o.music {
                    crate::music::with(|m| m.switch(on));
                }
                let (hover, k) = (cp.hover, o.toggled.map(|k| k as i32).unwrap_or(-1));
                play.ctl_log = Some(cp.log.clone());
                if o.hide_marks {
                    let n = show_paths_off(w, &mut play.host);
                    play.day.lines.push(format!("opt marks {} -> {}", n, w.update.marks_n));
                }
                let v = if k >= 0 { crate::ctlpanel::get(w, k as usize) as i32 } else { -1 };
                play.day.lines.push(format!("opt {} {} hover {} switch {} value {} close {}", x, y, hover, k, v, o.close.unwrap_or(-2)));
                if let Some(r) = o.close {
                    play.ctl = None;
                    // The panel was a Lock user (clock switch 0); script passes take no time.
                    play.locked_ticks(w, false, 0, false);
                    if let Some(save) = crate::ctlpanel::after_close(r) {
                        play.quick = Some(if save { crate::ctlpanel::QUICK_SAVE } else { crate::ctlpanel::QUICK_RESTORE });
                    }
                }
            }
            // `quick Y|N` answers the question box after Quick Save / Quick Restore: `quick save B` (B bytes written),
            // `quick restore day D sector S selected K theme T tileset N`, `quick no` (No) or `quick none` (no question open).
            &Cmd::Quick(yes) => {
                let line = match (play.quick.take(), yes) {
                    (None, _) => "quick none".to_string(),
                    (Some(_), false) => "quick no".to_string(),
                    (Some(r), true) if r == crate::ctlpanel::QUICK_SAVE => format!("quick save {}", play.quick_save(w)?),
                    (Some(_), true) => {
                        let t = play.quick_restore(w)?;
                        format!("quick restore day {} sector {} selected {} theme {} tileset {}", w.day, w.cur_sector, w.selected, t, play.day.tileset)
                    }
                };
                play.day.lines.push(line);
            }
            Cmd::Abort(r) => {
                // `events B -> A`: the day replay's event count before and after (strategic.md "The day replay").
                let before = play.host.replay_events.len();
                play.pass(w, &[Input::Abort { restart: *r }], 1);
                if let Some(restart) = play.aborted.take() {
                    play.abort_day(w, restart)?;
                }
                play.day.lines.push(format!("abort {} day {} sector {} events {} -> {}", *r as u8, w.day, w.cur_sector,
                    before, play.host.replay_events.len()));
            }
            Cmd::Trav(d) => {
                let name = ["N", "E", "S", "W"][(*d - 10) as usize];
                play.host.status = None;
                play.pass(w, &[Input::Traverse(*d)], 1);
                if let Some(out) = play.traversed.take() {
                    play.traverse_move(w, out)?;
                    play.traverse_theme(w);
                    let k = (w.selected as usize).min(7);
                    let t = i16::from_le_bytes([w.soldiers[k * 512 + 0x114], w.soldiers[k * 512 + 0x115]]);
                    play.day.lines.push(format!("trav {} sector {} tile {}", name, w.cur_sector, t));
                } else {
                    play.day.lines.push(format!("trav {} refused {}", name, play.host.status.clone().unwrap_or_default()));
                }
            }
            Cmd::Clock | Cmd::Practice | Cmd::Sound | Cmd::Music | Cmd::Pay(..) | Cmd::Office(..) | Cmd::AimDebt(..) | Cmd::Menu(..) => {}
            Cmd::Blast(t, k) => Session::new(w, &mut play.host).explode(0, *t, *k, 1),
            Cmd::Mine(t, c) => Session::new(w, &mut play.host).put_mine(*t, *c),
            Cmd::Gas(t, n, r) => {
                for (o, v) in [(0, *t), (2, *n), (4, *r)] {
                    w.gas_clouds[o..o + 2].copy_from_slice(&(v as i16).to_le_bytes());
                }
            }
            Cmd::Hp(k, v) => w.soldiers[*k as usize * 512 + 0x183] = *v as u8,
            Cmd::Poke(48, o, v) => {
                let row = w.cur_sector as usize * 9;
                w.sector_state[row + *o as usize] = *v as u8;
            }
            Cmd::Poke(k, o, v) => w.soldiers[*k as usize * 512 + *o as usize] = *v as u8,
            Cmd::Marks(shift) => crate::elog!("{}", crate::panel::marks_key(*shift)),
            Cmd::Ping => {
                // TacticalKeyHandler: any key in the normal view clears the spotted and view tile marks; plain R has
                // no arm (jump table 0x13328 entry 0x1346C = the tail 0x1409B).
                if crate::tactkeys::clears_marks(w.opt_onscreen) {
                    (w.update.spotted, w.update.view_tile) = (0x40, 0xC41);
                }
                let on = crate::cursor::ping_key(w, true);
                crate::cursor::ping_key(w, false);
                crate::elog!("{}", if on { crate::cursor::ping_report(w) } else { "item ping off".into() });
            }
            Cmd::Stop(k) => {
                let b = *k as usize * 512;
                let so = &mut w.soldiers;
                so[b + 0x12A..b + 0x12C].copy_from_slice(&0xC41u16.to_le_bytes());
                so[b + 0x1F6] = 0;
                so.copy_within(b + 0x114..b + 0x116, b + 0x124);
                if so[b + 0x1A6] != 0 {
                    so[b + 0x95] = so[b + 0x1A6];
                    so.copy_within(b + 0x134..b + 0x136, b + 0x96);
                }
            }
            Cmd::Hit(k, h, d) => {
                Session::new(w, &mut play.host).hit_location(*k, *h, *d);
            }
            Cmd::Tile(k, t) => {
                let o = *k as usize * 512 + 0x114;
                let old = u16::from_le_bytes([w.soldiers[o], w.soldiers[o + 1]]) as usize;
                if old < 3136 {
                    w.tiles[old * 8 + 5] = (w.tiles[old * 8 + 5] & 0x80) | 0x40;
                }
                w.soldiers[o..o + 2].copy_from_slice(&(*t as u16).to_le_bytes());
                // TileToX / TileToY: the sight line starts and ends at these places.
                let (x, y) = ((*t % 56 * 16 + 5) as u16, (*t / 56 * 14 + 5) as u16);
                for (f, v) in [(0x116, x), (0x118, y), (0x126, x), (0x128, y)] {
                    let p = *k as usize * 512 + f;
                    w.soldiers[p..p + 2].copy_from_slice(&v.to_le_bytes());
                }
                w.tiles[*t as usize * 8 + 5] = (w.tiles[*t as usize * 8 + 5] & 0x80) | *k as u8;
                Session::new(w, &mut play.host).ground_under(*k as usize, *t as usize);
            }
            Cmd::Seed(_) => {}
            Cmd::ClockSeed(n) => play.host.clock_seed = Some((*n, ja1_clock_steps())),
            Cmd::SetupSeed(n) => play.host.setup_seed = Some(*n),
            Cmd::FrameFree => play.host.frame_free = Some(1),
            Cmd::CompressDay => {
                // Test only (validate/replay_week.py): key C again each time an event ends the compressed time, until
                // the squad leaves the sector. The other side is press_until_stopped in the original.
                for _ in 0..20000 {
                    if play.left {
                        break;
                    }
                    let on = Session::new(w, &mut play.host).compressing();
                    let keys = [Input::Compress];
                    play.pass(w, if on { &[] } else { &keys }, 1);
                    play.slide_ticks(w, &crate::focus::take_slides());
                    play.script_box(crate::ctlpanel::sub_byte(w.update.opt_step_text));
                }
            }
            Cmd::Item(t, ty, c, b6, b8) => {
                Session::new(w, &mut play.host).put_ground(*t, *ty, *c, *b6);
                let g = w.tiles[8 * *t as usize + 6] as usize;
                if *b8 != 0 && g < 200 {
                    w.ground_items[12 * g + 8] = *b8;
                }
            }
            Cmd::Disarm(_) | Cmd::Corpse(_) | Cmd::Raise(_) => {}
            Cmd::Hover(t) => play.set_mouse(if *t < 0 { None } else { Some(*t) }),
            Cmd::KeyFlags(f) => {
                // As the window (main.rs): the held Shift / Alt also go to the hover steps.
                play.key_flags = *f;
                play.shift_alt = (*f & 3 != 0, *f & 8 != 0);
            }
            Cmd::Pointer(x, y) => {
                play.mouse_out = *x < 0;
                if *x >= 0 {
                    play.mouse_px = (*x, *y).into();
                }
            }
            Cmd::DragTo(t, dx, dy) => {
                if play.drag.is_none_or(|d| d.loop_.tile != *t) {
                    // As the window: only a press that reaches the loop starts it; another one acts at the press.
                    if !play.press_walks(w, *t, false, false) {
                        play.day.lines.push(format!("dragto press {}", t));
                        play.pass(w, &[Input::Click { tile: *t, shift: false, alt: false }], 1);
                        continue;
                    }
                    let (value, ct) = (play.cursor.value, play.cursor.tile);
                    play.drag_press(*t, (160, 100), false, false, value, ct);
                }
                // The original reads the buttons as levels: the script's left stays down.
                let _ = play.drag_step(w, 160 + dx, 100 + dy, 1);
                let dir = play.drag.map_or(0, |d| if d.loop_.active { d.loop_.value as i32 } else { 0 });
                play.day.lines.push(format!("dragto dir {} cursor {}", dir, play.drag_value.unwrap_or(0)));
            }
            Cmd::DragUp => {}
            Cmd::DragRight => {
                if let Some((x, y)) = play.drag.map(|d| d.at) {
                    let _ = play.drag_step(w, x, y, 3);
                    let _ = play.drag_step(w, x, y, 1);
                }
            }
            Cmd::View(t) => {
                // As the window's arrows: the view's top left tile, kept on the map (14 x 12 tiles).
                w.view_x = (t.rem_euclid(56)).min(56 - 14) * 16;
                w.view_y = (t.div_euclid(56)).clamp(0, 56 - 12) * 14;
            }
            Cmd::Eod(n) => {
                if let Some(e) = play.host.eod.as_mut() {
                    e.poll_at = Some(*n);
                }
            }
            Cmd::Sunrise(n) => {
                if let Some(e) = play.host.sunrise.as_mut() {
                    e.poll_at = Some(*n);
                }
            }
            // While time compression is on, key I only turns it off (turns.md "Time compression").
            Cmd::Inventory(_) if w.update.time_compress != 0 && play.host.pick_inv.is_none() => {
                play.pass(w, &[Input::Other], 1)
            }
            Cmd::Inventory(polls) => {
                inv(w, play, polls);
                play.pass(w, &[], 1);
            }
        }
    }
    // A pick-up in the last line: its screen closes at once, and a leave that waited for it runs.
    if play.leave_held {
        if play.host.pick_inv.is_some() {
            inv(w, play, &[]);
        }
        play.leave_late(w);
    }
    Ok(cmds.len())
}

/// The script's stdout lines: `slot K tile T hp H ap A` per soldier with +0x182 != 0, `dayclock M day D` (day_minutes since
/// 7:00, the day), then `passes P left L`. With merc_perks: `concussed K days N` after the slot lines.
pub fn script_report(w: &World, play: &Play) -> String {
    use crate::soldier::REC;
    let mut s = String::new();
    for k in 0..48 {
        let r = &w.soldiers[k * REC..(k + 1) * REC];
        if r[0x182] == 0 {
            continue;
        }
        s += &format!("slot {} tile {} hp {} ap {}\n", k, soldier_tile(w, k), r[0x183] as i8, r[0x1A5] as i8);
    }
    // Mod merc_perks, Concussed (Insert #14780): `concussed K days N` per merc slot with a concussion today.
    for k in 0..8 {
        if let Some(n) = ja1logic::perks::concussion_days(w.soldiers[k * REC + 0x179], w.day) {
            s += &format!("concussed {} days {}\n", k, n);
        }
    }
    // Mod merc_perks, Lazarus (Insert #15515 part 1): `dying K ticks N` per merc slot that lies dying.
    for k in 0..8 {
        match ja1logic::perks::lazarus_dying(w.soldiers[k * REC + 0x179]) {
            0 => {}
            n if w.soldiers[k * REC + 0x188] == 0 => s += &format!("dying {} ticks {}\n", k, n),
            _ => {}
        }
    }
    for c in w.gas_clouds.chunks_exact(6) {
        let v = |o: usize| i16::from_le_bytes([c[o], c[o + 1]]);
        if v(0) as u16 != 0xC41 {
            s += &format!("cloud tile {} turns {} radius {}\n", v(0), v(2), v(4));
        }
    }
    if play.mouse.is_some() {
        let c = &play.cursor;
        let label = String::from_utf8_lossy(&c.label[..c.label.iter().position(|&b| b == 0).unwrap_or(16)]).into_owned();
        s += &format!("cursor tile {} value {} mode {} ap {} over {} label {:?}\n", c.tile, c.value, c.mode, c.ap, c.over_map, label);
        if let (true, Some((t, roll, path))) = (crate::cursor::aim_chance_on(), crate::cursor::aim_label_report()) {
            let shown = crate::cursor::aim_label_text((roll << 8) | path, crate::cursor::burst_label(), crate::cursor::pellet_label()).map(|x| String::from_utf8_lossy(&x.0).into_owned());
            s += &format!("aim chance tile {} roll {} path {} shown {}\n", t, roll, path, shown.unwrap_or_default());
        }
        s += &format!("marks shown {} spotted {} view {} phase {}\n", w.update.shown_slot, w.update.spotted,
                      w.update.view_tile, c.mark_phase);
    }
    let wait = match &play.wait {
        None => "none",
        Some(crate::cursor::ClickWait::Aim { .. }) => "aim",
        Some(crate::cursor::ClickWait::Confirm { .. }) => "confirm",
        Some(crate::cursor::ClickWait::Walk { .. }) => "walk",
        Some(crate::cursor::ClickWait::Hold(_)) => "hold",
        Some(crate::cursor::ClickWait::Posture(_)) => "posture",
    };
    s += &format!("dayclock {} day {}\n", w.clock.minutes, w.day);
    s += &format!("wait {}\n", wait);
    s += &format!("passes {} left {}\n", play.passes, play.left as u8);
    s
}
