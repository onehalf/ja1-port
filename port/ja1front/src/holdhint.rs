//! #80 mods `hold_hint` / `hold_actions` (Insert #14193 + addendum #14198; port mods, not in the original, default
//! off). The pure parts: the direction rule of a right hold's release, the hint box rows, its place inside the
//! current map view and its draw. The window (main.rs) owns the timing and the input.
//!
//! The hold itself is 1.13b's right hold (cursor.md "Right button" step 3, cursor.rs `hold_poll`): the game stays
//! stopped, the box and the choice cost no game time and no random numbers.

use crate::panel::{self, Painter};

/// The hint box shows after the right button is down for this many ms of real time (a quick right click = the
/// 1.13b mode switch shows nothing).
pub const HINT_MS: u128 = 250;
/// A move counts past this many pixels (the 1.13b look line: y - press y > 10).
pub const LINE: i32 = 10;

/// The `hold_hint` setting (JA1_HOLD_HINT = 1), read once.
pub fn hint_on() -> bool {
    // Insert #14397 todo 5: back in the wishlist; off for players (no setup row, no ja1.cfg key, no MODS row)
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| crate::config::read::hold_hint(std::env::var("JA1_HOLD_HINT").ok().as_deref()))
}

/// The `hold_actions` setting (JA1_HOLD_ACTIONS = 1), read once.
pub fn actions_on() -> bool {
    // Insert #14531 item 5: back in the wishlist with the hold menu; off for players (no setup row, no ja1.cfg key, no
    // MODS or KEYS row)
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| crate::config::read::hold_actions(std::env::var("JA1_HOLD_ACTIONS").ok().as_deref()))
}

/// The direction of a release (Insert #14193 todo 2). Down is not here: the 1.13b look latches in the poll and wins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    /// Left or no move: 1.13b step 4 as now.
    None,
    /// The tile's context action.
    Up,
    /// The posture yes path.
    Right,
}

/// The release direction from the mouse motion since the press (dx, dy = the sum of the relative motion, so a press
/// at a view edge still moves): Up when -dy > 10 and -dy >= |dx|; else Right when dx > 10 and dx > -dy; else None.
pub fn hold_dir(dx: i32, dy: i32) -> Dir {
    if -dy > LINE && -dy >= dx.abs() {
        Dir::Up
    } else if dx > LINE && dx > -dy {
        Dir::Right
    } else {
        Dir::None
    }
}

/// The release direction of a window hold: `rel` = the summed relative motion in window pixels, scaled to game
/// pixels by the size (fw, fh) of the game frame in the window (frame.rs frame_rect).
pub fn rel_dir(rel: (i32, i32), (fw, fh): (u32, u32)) -> Dir {
    if fw == 0 || fh == 0 {
        return Dir::None;
    }
    hold_dir((rel.0 as i64 * 320 / fw as i64) as i32, (rel.1 as i64 * 200 / fh as i64) as i32)
}

/// How a row shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shade {
    Normal,
    /// The choice that the release takes now.
    Lit,
    /// Cannot run.
    Grey,
}

/// One row of the box: the mouse / button part, the result word, its shade.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub key: &'static str,
    pub word: String,
    pub shade: Shade,
}

/// What the rows depend on (the window reads them from the world and the hold).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HoldState {
    /// The 1.13b look is on (y - press y > 10 latched in the poll).
    pub look: bool,
    /// The left button turn is on (lit).
    pub turn: bool,
    /// The selected merc's hp (the turn needs 15).
    pub hp: i32,
    /// Step 4 would switch the mode at the release: Some(new mode) (1 = walk, 2 = weapon).
    pub switch_to: Option<u8>,
    /// The press tile is on the map (0..3136).
    pub on_map: bool,
    /// With `hold_actions`: the word of the Up action on the press tile (cursor::UpAction::word; "" = none).
    pub up: &'static str,
}

/// The 1.13b rows (Insert #14193 todo 1): "Down Automap" (lit with the look), "Left click Turn" (grey when hp < 15;
/// the panel font has no arrow and no "+" glyph, so the keys are words),
/// "Release Walk / Weapon" (only when step 4 would switch; lit while no other choice is on).
pub fn rows(s: &HoldState) -> Vec<Row> {
    let mut out = vec![Row { key: "Down", word: "Automap".into(), shade: if s.look { Shade::Lit } else { Shade::Normal } }];
    out.push(Row { key: "Left click", word: "Turn".into(), shade: if s.hp < 15 { Shade::Grey } else if s.turn { Shade::Lit } else { Shade::Normal } });
    if let Some(m) = s.switch_to {
        let word = if m == 2 { "Weapon" } else { "Walk" };
        out.push(Row { key: "Release", word: word.into(), shade: if s.look || s.turn { Shade::Normal } else { Shade::Lit } });
    }
    out
}

/// With `hold_actions` on: the Up row ("Up <action>") and the Right row ("Right Posture"), each lit while the mouse
/// is past its line and no look or turn is on. The Release row is not lit then (the release takes the action). A
/// press off the map shows only the 1.13b rows (Insert #14198 todo 8).
pub fn action_rows(rows: &mut Vec<Row>, s: &HoldState, dir: Dir) {
    if !s.on_map {
        return;
    }
    let free = !s.look && !s.turn;
    if free && dir != Dir::None {
        for r in rows.iter_mut().filter(|r| r.key == "Release") {
            r.shade = Shade::Normal;
        }
    }
    if !s.up.is_empty() {
        rows.push(Row { key: "Up", word: s.up.into(), shade: if free && dir == Dir::Up { Shade::Lit } else { Shade::Normal } });
    }
    rows.push(Row { key: "Right", word: "Posture".into(), shade: if free && dir == Dir::Right { Shade::Lit } else { Shade::Normal } });
}

/// The view rectangle (x, y, w, h) of view mode `mode` (viewmode::window: mode 1 = 48..271 x 14..181, mode 2 the
/// wide view, mode 3 the full view, 13 rows while its small panel shows).
pub fn view_rect(mode: u8, small: bool) -> (i32, i32, i32, i32) {
    let (cols, rows, left, top) = crate::viewmode::window(mode, small);
    (left, top, cols * 16, rows * 14)
}

/// Row height, inner edge and the gap between the key and the word columns.
const ROW_H: i32 = 9;
const EDGE: i32 = 4;
const GAP: i32 = 6;
/// The box starts this far from the press point (right / below; flipped left / above).
const OFF: (i32, i32) = (8, 6);
/// Text colours (the mark card's: tan, yellow for lit) and the grey of a heard mark; the shadow.
const TAN: u8 = 41;
const LIT: u8 = 237;
const GREY: u8 = panel::SPOT_GREY;
const SHADOW: u8 = 8;

/// The key column width and the box size (w, h) of `rows` in font 0 with widths `tw`.
pub fn box_size(rows: &[Row], tw: &dyn Fn(&str) -> i32) -> (i32, i32, i32) {
    let kw = rows.iter().map(|r| tw(r.key)).max().unwrap_or(0);
    let ww = rows.iter().map(|r| tw(&r.word)).max().unwrap_or(0);
    (kw, EDGE + kw + GAP + ww + EDGE, EDGE + ROW_H * rows.len() as i32 + EDGE - 1)
}

/// Insert #14198 todo 5: the box place for a press at (px, py): right / below first, flipped to the left / above when
/// it would cross the view's edge, then held inside the view. A box larger than the view starts at the view's corner
/// (the draw clips it).
pub fn box_rect(press: (i32, i32), size: (i32, i32), view: (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    let ((px, py), (w, h), (vx, vy, vw, vh)) = (press, size, view);
    let mut x = px + OFF.0;
    if x + w > vx + vw {
        x = px - OFF.0 - w;
    }
    let mut y = py + OFF.1;
    if y + h > vy + vh {
        y = py - OFF.1 - h;
    }
    let x = x.min(vx + vw - w).max(vx);
    let y = y.min(vy + vh - h).max(vy);
    (x, y, w, h)
}

/// The rect of the box for `rows` at a press at `press` in view `view` (font 0 widths of the panel data).
pub fn rect_of(p: &Painter, rows: &[Row], press: (i32, i32), view: (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    let tw = |s: &str| panel::text_width(&p.d.fonts, 0, s.as_bytes());
    let (_, w, h) = box_size(rows, &tw);
    box_rect(press, (w, h), view)
}

/// Draws the box of `rows` for a press at `press` over the frame in `p`; no pixel outside `view` changes.
pub fn draw(p: &mut Painter, rows: &[Row], press: (i32, i32), view: (i32, i32, i32, i32)) {
    if rows.is_empty() {
        return;
    }
    let tw = |s: &str| panel::text_width(&p.d.fonts, 0, s.as_bytes());
    let (kw, w, h) = box_size(rows, &tw);
    let (x, y, w, h) = box_rect(press, (w, h), view);
    let keep = p.buf.to_vec();
    panel::leather(p, x, y, w, h);
    for (i, r) in rows.iter().enumerate() {
        let ry = y + EDGE + ROW_H * i as i32;
        let col = match r.shade {
            Shade::Normal => TAN,
            Shade::Lit => LIT,
            Shade::Grey => GREY,
        };
        p.text(r.key.as_bytes(), x + EDGE, ry, false, col, SHADOW, 0);
        p.text(r.word.as_bytes(), x + EDGE + kw + GAP, ry, false, col, SHADOW, 0);
    }
    // Clip to the view: every pixel outside it comes back.
    let (vx, vy, vw, vh) = view;
    for (i, v) in p.buf.iter_mut().enumerate() {
        let (cx, cy) = ((i % 320) as i32, (i / 320) as i32);
        if cx < vx || cx >= vx + vw || cy < vy || cy >= vy + vh {
            *v = keep[i];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Insert #14193 proof: the direction table (Up / Right / none); Down is the poll's latch, not here.
    #[test]
    fn direction_rule_table() {
        let cases = [
            ((0, 0), Dir::None),
            ((0, -10), Dir::None),
            ((0, -11), Dir::Up),
            ((11, -11), Dir::Up),   // -dy >= |dx|: Up wins the tie
            ((-11, -11), Dir::Up),
            ((12, -11), Dir::Right),
            ((11, 0), Dir::Right),
            ((10, 0), Dir::None),
            ((11, 5), Dir::Right),  // a little down still Right (the look latches only past 10)
            ((-30, 0), Dir::None),  // Left = 1.13b step 4
            ((-30, -20), Dir::None),
            ((5, -40), Dir::Up),
        ];
        for ((dx, dy), want) in cases {
            assert_eq!(hold_dir(dx, dy), want, "dx {dx} dy {dy}");
        }
    }

    /// Insert #14198 proof: for press points at each corner and each edge of each view mode the box is inside the
    /// view; right / below first, flipped when there is no room.
    #[test]
    fn box_inside_every_view() {
        for (mode, small) in [(1, false), (2, false), (3, false), (3, true)] {
            let v @ (vx, vy, vw, vh) = view_rect(mode, small);
            let xs = [vx, vx + 1, vx + vw / 2, vx + vw - 2, vx + vw - 1];
            let ys = [vy, vy + 1, vy + vh / 2, vy + vh - 2, vy + vh - 1];
            for size in [(70, 30), (110, 48)] {
                for &px in &xs {
                    for &py in &ys {
                        let (x, y, w, h) = box_rect((px, py), size, v);
                        assert!(x >= vx && y >= vy && x + w <= vx + vw && y + h <= vy + vh,
                                "mode {mode} small {small} press ({px},{py}) box ({x},{y},{w},{h}) view {v:?}");
                    }
                }
            }
        }
        // Room: right / below. No room on the right: left of the press. No room below: above.
        let v = view_rect(1, false);
        assert_eq!(box_rect((100, 50), (70, 30), v), (108, 56, 70, 30));
        assert_eq!(box_rect((260, 50), (70, 30), v), (182, 56, 70, 30));
        assert_eq!(box_rect((100, 170), (70, 30), v), (108, 134, 70, 30));
        // Too big: the view's corner (clipped by the draw).
        assert_eq!(box_rect((100, 50), (300, 300), v).0, 48);
        // Mutant hardening 2026-11-30: a box that ends on the view's last column / row stays right / below; one pixel
        // more flips it.
        let (vx, vy, vw, vh) = v;
        let (px, py) = (vx + vw - 8 - 70, vy + vh - 6 - 30);
        assert_eq!(box_rect((px, py), (70, 30), v), (px + 8, py + 6, 70, 30));
        assert_eq!(box_rect((px + 1, py + 1), (70, 30), v), (px + 1 - 8 - 70, py + 1 - 6 - 30, 70, 30));
        // the size: 4 + key column + 6 + word column + 4 wide; 4 + 9 per row + 4 - 1 high
        let rows = [Row { key: "Left click", word: "Turn".into(), shade: Shade::Normal },
                    Row { key: "Down", word: "Automap".into(), shade: Shade::Lit }];
        assert_eq!(box_size(&rows, &|t: &str| 3 * t.len() as i32), (30, 4 + 30 + 6 + 21 + 4, 4 + 18 + 4 - 1));
        assert_eq!(box_size(&[], &|t: &str| t.len() as i32), (0, 14, 7));
    }

    #[test]
    fn rows_follow_the_hold() {
        let s = HoldState { look: false, turn: false, hp: 30, switch_to: Some(2), on_map: true, up: "" };
        let r = rows(&s);
        assert_eq!(r.iter().map(|r| r.key).collect::<Vec<_>>(), ["Down", "Left click", "Release"]);
        assert_eq!((r[0].shade, r[1].shade, r[2].shade, r[2].word.as_str()), (Shade::Normal, Shade::Normal, Shade::Lit, "Weapon"));
        let r = rows(&HoldState { look: true, turn: false, hp: 10, switch_to: None, on_map: true, up: "" });
        assert_eq!(r.len(), 2);
        assert_eq!((r[0].shade, r[1].shade), (Shade::Lit, Shade::Grey));
        // mutant hardening 2026-11-30: 15 hp turns; the look or the turn alone unlights the release row
        let r = rows(&HoldState { look: true, turn: false, hp: 15, switch_to: Some(1), on_map: true, up: "" });
        assert_eq!((r[1].shade, r[2].shade, r[2].word.as_str()), (Shade::Normal, Shade::Normal, "Walk"));
        let r = rows(&HoldState { look: false, turn: true, hp: 15, switch_to: Some(1), on_map: true, up: "" });
        assert_eq!((r[1].shade, r[2].shade), (Shade::Lit, Shade::Normal));
        assert_eq!((rel_dir((40, 0), (0, 200)), rel_dir((40, 0), (320, 0)), rel_dir((40, 0), (640, 400))), (Dir::None, Dir::None, Dir::Right));
    }

    #[test]
    fn right_row_lights_only_past_the_line() {
        let s = HoldState { look: false, turn: false, hp: 30, switch_to: Some(1), on_map: true, up: "" };
        let mut r = rows(&s);
        action_rows(&mut r, &s, Dir::Right);
        assert_eq!((r[2].shade, r[3].key, r[3].shade), (Shade::Normal, "Right", Shade::Lit));
        let mut r = rows(&s);
        action_rows(&mut r, &s, Dir::None);
        assert_eq!((r[2].shade, r[3].shade), (Shade::Lit, Shade::Normal));
        let s = HoldState { look: true, ..s };
        let mut r = rows(&s);
        action_rows(&mut r, &s, Dir::Right);
        assert_eq!(r[3].shade, Shade::Normal);
        // The frame scale: 640 x 400 frame, 22 window pixels right = 11 game pixels.
        assert_eq!(rel_dir((22, 0), (640, 400)), Dir::Right);
        assert_eq!(rel_dir((20, 0), (640, 400)), Dir::None);
    }

    #[test]
    fn up_row_shows_the_action_and_lights_past_the_line() {
        let s = HoldState { look: false, turn: false, hp: 30, switch_to: Some(1), on_map: true, up: "Pick up" };
        let mut r = rows(&s);
        action_rows(&mut r, &s, Dir::Up);
        let keys: Vec<_> = r.iter().map(|r| (r.key, r.word.as_str(), r.shade)).collect();
        assert_eq!(&keys[2..], [("Release", "Walk", Shade::Normal), ("Up", "Pick up", Shade::Lit), ("Right", "Posture", Shade::Normal)]);
        // The 1.13b look wins: nothing lit but the overview row.
        let l = HoldState { look: true, ..s };
        let mut r = rows(&l);
        action_rows(&mut r, &l, Dir::Up);
        assert_eq!(r[3].shade, Shade::Normal);
        // Off the map (Insert #14198 todo 8): only the 1.13b rows.
        let o = HoldState { on_map: false, ..s };
        let mut r = rows(&o);
        action_rows(&mut r, &o, Dir::Up);
        assert_eq!(r.len(), 3);
        // 20 window pixels up in a 640 x 400 frame = 10 game pixels: not past the line; 22 = 11: Up.
        assert_eq!(rel_dir((0, -20), (640, 400)), Dir::None);
        assert_eq!(rel_dir((0, -22), (640, 400)), Dir::Up);
    }

    /// The draw changes no pixel outside the view (mode 1, a press at the bottom right corner) and draws inside it.
    #[test]
    fn draw_stays_in_the_view() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe) = (root.join("rom/JA1.gog"), root.join("build/game113b/JA.EXE"));
        if !iso.exists() || !exe.exists() {
            return;
        }
        let (iso, exe) = (iso.to_str().unwrap(), exe.to_str().unwrap());
        let (c, pd) = (crate::common(iso).unwrap(), panel::panel_data(iso, exe).unwrap());
        let s = HoldState { look: true, turn: false, hp: 30, switch_to: Some(1), on_map: true, up: "" };
        for (mode, small) in [(1, false), (3, true)] {
            let v @ (vx, vy, vw, vh) = view_rect(mode, small);
            for press in [(vx, vy), (vx + vw - 1, vy + vh - 1), (vx + vw - 1, vy), (vx, vy + vh - 1)] {
                let mut buf = vec![0x55u8; 64000];
                let mut table0 = c.remap[0];
                let mut p = Painter { d: &pd, buf: &mut buf, table0: &mut table0, table29: panel::table29(&c) };
                draw(&mut p, &rows(&s), press, v);
                let mut inside = 0;
                for (i, &b) in buf.iter().enumerate() {
                    let (x, y) = ((i % 320) as i32, (i / 320) as i32);
                    let inv = x >= vx && x < vx + vw && y >= vy && y < vy + vh;
                    if !inv {
                        assert_eq!(b, 0x55, "pixel ({x},{y}) outside view {v:?} changed");
                    } else if b != 0x55 {
                        inside += 1;
                    }
                }
                assert!(inside > 500, "box drawn: {inside} pixels");
            }
        }
    }
}
