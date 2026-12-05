//! Insert #15423 part 2: input by frame. `JA1_INPUT=PATH` (needs `JA1_TEST_CLOCK=1`) gives the window its input from
//! a file, one action per line, each at a frame of the test clock (frame = 10 ms of game time, one game tick):
//!
//! ```text
//! F key K          key K down and up (SDL key name: F10, Y, Escape, Return; mods: alt+x, ctrl+s, shift+a;
//!                  `_` = a space in the name: Keypad_-)
//! F down X Y [B]   button B down at game pixel X Y (B: 1 left, 2 right, 4 middle; default 1)
//! F up X Y [B]     button B up (`down . . [B]`, `up . . [B]`: at the place the mouse is now, no move)
//! F move X Y       the mouse to game pixel X Y
//! F wmove X Y      the mouse to window pixel X Y (ui_revamp band / stone, Insert #15513)
//! F wdown X Y [B]  `down` at window pixel X Y (also `wup`)
//! F wheel N [M]    mouse wheel N steps (up > 0), with mod M held (ctrl, shift, alt)
//! F kdown NAME     key NAME goes down and stays down (ctrl / shift / alt = the left mod key, held in the mod state)
//! F kup NAME       key NAME goes up (a held mod key lets go)
//! F grab NAME      PNG of the game picture shown last, to NAME
//! F where          stderr line `input where at frame F: window X Y game X Y` (the scripted mouse, after warps)
//! F wgrab NAME     RGB PNG of the whole window at the next present (also `wsize W H`: the window size)
//! F slide T        the JA1_SLIDE_TEST check aid with tile T (one view slide to the tile, window_ui_revamp_slide)
//! F quit           the program ends (exit 0)
//! ```
//! Empty lines and lines that start with `#` are left out. The window (frame.rs) turns each line into the same SDL
//! events a real keyboard and mouse send.

/// X and Y of `down . .` / `up . .`: the button acts where the mouse is, as a real button does after a game warp.
pub const HERE: i32 = i32::MIN;

/// The frame of a test clock reading in ms.
pub fn frame_of(ms: u64) -> u64 {
    ms / 10
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    /// Key name, mods (1 shift, 2 ctrl, 4 alt).
    Key(String, u8),
    Down(i32, i32, u8),
    Up(i32, i32, u8),
    Move(i32, i32),
    /// A move to a window pixel (`wmove X Y`; Insert #15513 part 1: the ui_revamp band and stone have no frame pixel).
    WinMove(i32, i32),
    /// A move to a map point of the ui_revamp canvas (`vmove VX VY`, the pixel from the 1.13b view's first pixel;
    /// it may lie outside the 1.13b view). Plan D part 4 (a): no frame pixel stands for such a point.
    MapMove(i32, i32),
    /// Steps (up > 0) and mods held (1 shift, 2 ctrl, 4 alt; Insert #15468: `wheel N ctrl` = Ctrl + wheel).
    Wheel(i32, u8),
    /// `kdown NAME` / `kup NAME`: one key goes down (or up) alone, so it can stay held over frames (#15423 part 3:
    /// window_hand_picture holds Ctrl). `ctrl`, `shift`, `alt` are the left mod keys and set the mod state.
    KeyDown(String),
    KeyUp(String),
    Grab(String),
    /// `wgrab NAME`: the whole window as an RGB PNG at the next present (#15423 part 3: the ui_revamp canvas tests
    /// read window pixels of the wide canvas, which the 320 x 200 `grab` does not hold).
    WinGrab(String),
    /// `wsize W H`: the window takes this size (#15423 part 3: window_ui_revamp_corner_row resized it by xdotool).
    WinSize(u32, u32),
    /// The place of the scripted mouse as a stderr line (a game warp moves it, as it moves a real pointer).
    Where,
    /// `slide T`: the check aid of window_ui_revamp_slide (JA1_SLIDE_TEST with tile T in the file) at this frame
    /// (#15423 part 3: the file was written by the test at a wall-clock time).
    Slide(i32),
    Quit,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub frame: u64,
    pub act: Act,
}

fn key_of(k: &str) -> (String, u8) {
    let mut mods = 0;
    let mut rest = k;
    loop {
        let low = rest.to_ascii_lowercase();
        let (m, n) = if low.starts_with("shift+") {
            (1, 6)
        } else if low.starts_with("ctrl+") {
            (2, 5)
        } else if low.starts_with("alt+") {
            (4, 4)
        } else {
            break;
        };
        if rest.len() == n {
            break;
        }
        mods |= m;
        rest = &rest[n..];
    }
    // An SDL key name with a space (`Keypad -`) is written with `_` (`Keypad_-`); `_` alone is the key `_`.
    let name = if rest.chars().count() > 1 { rest.replace('_', " ") } else { rest.to_string() };
    (name, mods)
}

/// The lines of an input file, in frame order (lines of one frame keep their file order).
pub fn parse(text: &str) -> Result<Vec<Line>, String> {
    let mut out = vec![];
    for (i, raw) in text.lines().enumerate() {
        let l = raw.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        let bad = || format!("JA1_INPUT line {}: {:?}", i + 1, raw);
        let w: Vec<&str> = l.split_whitespace().collect();
        let frame: u64 = w[0].parse().map_err(|_| bad())?;
        let num = |k: usize| -> Result<i32, String> { w.get(k).ok_or_else(bad)?.parse().map_err(|_| bad()) };
        // `down . . [B]` / `up . . [B]`: the button at the place the mouse is now (after a game warp), no move
        let here = |k: usize| -> Result<i32, String> {
            if w.get(k) == Some(&".") && w.get(k ^ 1) == Some(&".") { Ok(HERE) } else { num(k) }
        };
        let button = |k: usize| -> Result<u8, String> {
            match w.get(k) {
                None => Ok(1),
                Some(s) => match s.parse() {
                    Ok(b @ (1 | 2 | 4)) => Ok(b),
                    _ => Err(bad()),
                },
            }
        };
        let (act, n) = match *w.get(1).ok_or_else(bad)? {
            "key" => {
                let (k, m) = key_of(w.get(2).ok_or_else(bad)?);
                (Act::Key(k, m), 3)
            }
            "down" => (Act::Down(here(2)?, here(3)?, button(4)?), if w.len() > 4 { 5 } else { 4 }),
            "up" => (Act::Up(here(2)?, here(3)?, button(4)?), if w.len() > 4 { 5 } else { 4 }),
            "move" => (Act::Move(num(2)?, num(3)?), 4),
            "wmove" => (Act::WinMove(num(2)?, num(3)?), 4),
            "vmove" => (Act::MapMove(num(2)?, num(3)?), 4),
            // A press at a window pixel: x goes in as -1 - x (frame.rs input_act reads a negative x as a window x).
            "wdown" => (Act::Down(-1 - num(2)?, num(3)?, button(4)?), if w.len() > 4 { 5 } else { 4 }),
            "wup" => (Act::Up(-1 - num(2)?, num(3)?, button(4)?), if w.len() > 4 { 5 } else { 4 }),
            "wheel" => match w.get(3) {
                None => (Act::Wheel(num(2)?, 0), 3),
                Some(m) => {
                    let (k, mods) = key_of(&format!("{m}+x"));
                    if k != "x" || mods == 0 {
                        return Err(bad());
                    }
                    (Act::Wheel(num(2)?, mods), 4)
                }
            },
            "kdown" => (Act::KeyDown(w.get(2).ok_or_else(bad)?.to_string()), 3),
            "kup" => (Act::KeyUp(w.get(2).ok_or_else(bad)?.to_string()), 3),
            "grab" => (Act::Grab(w.get(2).ok_or_else(bad)?.to_string()), 3),
            "wsize" => (Act::WinSize(num(2)? as u32, num(3)? as u32), 4),
            "wgrab" => (Act::WinGrab(w.get(2).ok_or_else(bad)?.to_string()), 3),
            "where" => (Act::Where, 2),
            "slide" => (Act::Slide(num(2)?), 3),
            "quit" => (Act::Quit, 2),
            _ => return Err(bad()),
        };
        if w.len() != n {
            return Err(bad());
        }
        out.push(Line { frame, act });
    }
    out.sort_by_key(|l| l.frame);
    Ok(out)
}

/// The lines due at frame `now`: every line from `next` with a frame <= `now`. Returns the new `next`.
pub fn due(lines: &[Line], next: usize, now: u64) -> usize {
    let mut k = next;
    while k < lines.len() && lines[k].frame <= now {
        k += 1;
    }
    k
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_kind_parses() {
        let t = "# a comment\n\n10 key F10\n12 key alt+x\n13 key ctrl+shift+s\n20 down 60 165\n21 up 60 165 2\n\
                 22 move 300 100\n22 wmove 1900 1000\n22 vmove -40 170\n22 wdown 7 8 2\n23 wheel -2\n24 wheel 1 ctrl\n30 grab a.png\n31 wgrab b.png\n32 wsize 1280 720\n35 where\n36 slide 1234\n40 quit\n";
        let l = parse(t).unwrap();
        let acts: Vec<Act> = l.iter().map(|l| l.act.clone()).collect();
        assert_eq!(acts, vec![
            Act::Key("F10".into(), 0), Act::Key("x".into(), 4), Act::Key("s".into(), 3), Act::Down(60, 165, 1),
            Act::Up(60, 165, 2), Act::Move(300, 100), Act::WinMove(1900, 1000), Act::MapMove(-40, 170), Act::Down(-8, 8, 2), Act::Wheel(-2, 0), Act::Wheel(1, 2), Act::Grab("a.png".into()), Act::WinGrab("b.png".into()), Act::WinSize(1280, 720), Act::Where, Act::Slide(1234), Act::Quit,
        ]);
        assert_eq!(l.iter().map(|l| l.frame).collect::<Vec<_>>(), vec![10, 12, 13, 20, 21, 22, 22, 22, 22, 23, 24, 30, 31, 32, 35, 36, 40]);
        // a lone "+" key or "alt+" is a key name, not a mod
        assert_eq!(parse("1 key +").unwrap()[0].act, Act::Key("+".into(), 0));
        assert_eq!(parse("1 key alt+").unwrap()[0].act, Act::Key("alt+".into(), 0));
        // `_` = a space in a key name; `_` alone is the key `_`
        assert_eq!(parse("1 key Keypad_-").unwrap()[0].act, Act::Key("Keypad -".into(), 0));
        assert_eq!(parse("1 key shift+_").unwrap()[0].act, Act::Key("_".into(), 1));
        // `.` = the place the mouse is now
        assert_eq!(parse("1 down . . 2").unwrap()[0].act, Act::Down(HERE, HERE, 2));
        assert_eq!(parse("1 up . .").unwrap()[0].act, Act::Up(HERE, HERE, 1));
        // a held key: down and up as two lines
        let l = parse("5 kdown ctrl\n9 kup ctrl").unwrap();
        assert_eq!(l.iter().map(|l| (l.frame, l.act.clone())).collect::<Vec<_>>(),
                   vec![(5, Act::KeyDown("ctrl".into())), (9, Act::KeyUp("ctrl".into()))]);
        assert!(parse("5 kdown").is_err() && parse("5 kup ctrl x").is_err());
    }

    #[test]
    fn bad_lines_are_refused() {
        for t in ["x key a", "1 jump", "1 down 5", "1 down 5 6 3", "1 key", "1 quit now", "1 move 1 2 3", "1 wheel", "1 where 5", "1 down . 5", "1 up 5 .", "1 move . ."] {
            assert!(parse(t).is_err(), "{t}");
        }
    }

    #[test]
    fn lines_go_in_frame_order_and_at_their_frame() {
        let l = parse("30 key b\n10 key a\n30 key c\n").unwrap();
        assert_eq!(l.iter().map(|l| l.act.clone()).collect::<Vec<_>>(),
                   vec![Act::Key("a".into(), 0), Act::Key("b".into(), 0), Act::Key("c".into(), 0)]);
        assert_eq!(due(&l, 0, 9), 0);
        assert_eq!(due(&l, 0, 10), 1);
        assert_eq!(due(&l, 1, 29), 1);
        assert_eq!(due(&l, 1, 30), 3);
        assert_eq!(due(&l, 3, 99), 3);
        assert_eq!(frame_of(0), 0);
        assert_eq!(frame_of(99), 9);
        assert_eq!(frame_of(100), 10);
    }
}
