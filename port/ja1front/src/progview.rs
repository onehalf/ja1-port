//! #95 mod `stat_progress` (Insert #14934 + addendum #14940; port mod, not in the original, default off): a left
//! click on the inventory stat box with an empty cursor flips the 8 stat numbers and a "progress view": per stat a
//! sunken well 25 x 5 with a bar toward the next point (mock ~/scratch/ja1-progmock build_e.py S2 / build_f.py).
//!
//! The view reads only the switch, the soldier record and `stat_progress` (no save data, no random number, no world
//! byte). It is drawn on the inventory frame (InvScreen::compose), over the picture that the 1.13b drawing left, so
//! every redraw of the stat box gets it.
//!
//! 1.13b and the click (docs/spec/inventory.md "The loop" step 5): a left press at x 48..271 that is not on the mouth,
//! body or face rect is an Item click; with no place hit (left-click rects x - 4..x + 45, y - 4..y + 19) it only waits
//! for the release. HIT below meets none of these rects (unit `hit_area_is_no_1_13b_target`), so the loop does the
//! same with the mod on; the front-end flips the view at the press.

use crate::panel::{stone_at, Painter};

/// The click area: the stat box (x 172..266) down to row 48 (row 49 and lower is place 6's left-click rect, the vest).
pub const HIT: (i32, i32, i32, i32) = (172, 18, 266, 48);
/// The text area that the view clears to the box stone (mock: x 176..261, y 21..48).
const CLEAR: (i32, i32, i32, i32) = (176, 21, 261, 48);
/// Label colour + shadow as the stat box picture's own engraved words (Insert #15143 part 2a: letter 181 one pixel
/// right of the column x, shadow 8 at the column x, the same row).
const LABEL: u8 = 181;
const LABEL_SHADOW: u8 = 8;
/// The well: top row + left column 6, bottom row + right column 13 (top-right pixel 6), inside 9.
const WELL_DARK: u8 = 6;
const WELL_LIGHT: u8 = 13;
const EMPTY: u8 = 9;
/// Bar rows light -> dark: gold (gain) and red (loss, the merc bar's health red).
const GOLD: [u8; 3] = [239, 241, 243];
const RED: [u8; 3] = [116, 119, 122];
/// Insert #15149: today's gain, light -> dark, the blues next to panel::STAT_BLUE 160 (the card's "today" blue).
const BLUE: [u8; 3] = [160, 161, 162];
/// The inside width of a well.
pub const BAR_W: i32 = 23;
/// Per column: label x, well x0, well x1.
const COLS: [(i32, i32, i32); 2] = [(177, 192, 216), (221, 236, 260)];
/// The labels (3 letters, the stat box's own words cut) and the stat number of each row (1..9 as stat_practice:
/// 2 agility .. 9 level).
const ROWS: [[(&[u8], usize); 4]; 2] = [
    [(b"AGI", 2), (b"DEX", 3), (b"WIS", 4), (b"MED", 5)],
    [(b"EXP", 6), (b"MEC", 7), (b"MRK", 8), (b"LVL", 9)],
];
/// The stat bytes of stats 1..9 (ja1logic practice.rs FIELDS).
const FIELDS: [usize; 9] = [0x184, 0x18B, 0x18C, 0x18D, 0x18E, 0x18F, 0x190, 0x191, 0x192];

/// The `stat_progress` switch (live: the MODS page flips it).
pub fn on() -> bool {
    crate::config::live::get("stat_progress", || {
        crate::config::read::stat_progress(std::env::var("JA1_STAT_PROGRESS").ok().as_deref())
    })
}

/// True when screen pixel (x, y) is in the click area.
pub fn hit(x: i32, y: i32) -> bool {
    (HIT.0..=HIT.2).contains(&x) && (HIT.1..=HIT.3).contains(&y)
}

/// What a well shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bar {
    /// No bar (profile status 0: the merc never practises; or no level).
    Empty,
    /// Gold from the left, n of BAR_W pixels, then blue m pixels (Insert #15149: the part of the progress that came
    /// today, after the day-start value; 0 when no day-start value is known).
    Gain(i32, i32),
    /// Red from the left, n of BAR_W pixels: full at 0, shrinks as the progress goes down.
    Loss(i32),
}

/// The bar of one stat. `mode` = soldier +0x19B (1 gain, 2 loss, else none); `progress` = its stat_progress entry;
/// `unit` = the progress of one point (100; level: level x 1000, ja1logic stats.rs level_steps).
pub fn bar(mode: u8, progress: i32, unit: i32) -> Bar {
    bar_day(mode, progress, unit, None)
}

/// `bar` with `base` = the entry at the start of the day (Insert #15149): a gain bar is gold up to the base, blue
/// from there to the progress now (both cut at the full well; a base past full = all gold). A loss bar has no blue.
pub fn bar_day(mode: u8, progress: i32, unit: i32, base: Option<i32>) -> Bar {
    if unit <= 0 {
        return Bar::Empty;
    }
    let width = |v: i32| BAR_W * v.clamp(0, unit) / unit;
    match mode {
        1 => {
            let n = width(progress);
            match base {
                Some(b) if b < progress => {
                    let g = width(b);
                    Bar::Gain(g, n - g)
                }
                _ => Bar::Gain(n, 0),
            }
        }
        2 => Bar::Loss(BAR_W * (unit + progress).clamp(0, unit) / unit),
        _ => Bar::Empty,
    }
}

/// The progress of one point for view stat `stat` (1..9) of record `r`.
fn unit_of(r: &[u8], stat: usize) -> i32 {
    if stat == 9 { r[FIELDS[8]] as i32 * 1000 } else { 100 }
}

/// The bars of the 8 rows (column 0 top down, then column 1) of record `r`, with `prog` = its 9 stat_progress
/// entries (stats 1..9).
pub fn bars(r: &[u8], prog: &[i16; 9]) -> [Bar; 8] {
    bars_day(r, prog, None)
}

/// `bars` with `base` = the 9 entries at the start of the day (`day_base`).
pub fn bars_day(r: &[u8], prog: &[i16; 9], base: Option<&[i16; 9]>) -> [Bar; 8] {
    let mode = r[0x19B];
    let mut out = [Bar::Empty; 8];
    for (c, col) in ROWS.iter().enumerate() {
        for (i, &(_, stat)) in col.iter().enumerate() {
            out[4 * c + i] = bar_day(mode, prog[stat - 1] as i32, unit_of(r, stat), base.map(|b| b[stat - 1] as i32));
        }
    }
    out
}

/// Insert #15143 part 2c: one slot row's start-of-day value: the merc's name (+0x16E, 9 bytes) and its 9
/// stat_progress entries; None = not known (no blue, no "+N").
pub type DayRow = Option<([u8; 9], [i16; 9])>;

thread_local! {
    /// The start-of-day progress per slot row (strategic.md "Morning stat changes": StatPractice 0x62A68 adds to
    /// the counter at once, the morning turns each full point and keeps the rest). Taken after the morning stat
    /// changes (training practice comes in the night step before them, so it is not today's gain), at each world
    /// load, for a new hire after merc_join's random seed, and from QUICK.STS at a quick restore. Port only.
    static DAY_ROWS: std::cell::Cell<[DayRow; 8]> = const { std::cell::Cell::new([None; 8]) };
}

/// The day row of record `r` now (None for a slot row past 7 or a short progress table).
pub fn day_row_of(r: &[u8], table: &[u8]) -> DayRow {
    let mut name = [0u8; 9];
    name.copy_from_slice(r.get(0x16E..0x16E + 9)?);
    Some((name, progress_of(r, table)?))
}

/// The day rows of soldier records 0..7 (`soldiers`, 512 bytes each) and the progress table now: row = slot +0x17A
/// of each record that holds a merc (+0x182 != 0).
pub fn day_rows_of(soldiers: &[u8], table: &[u8]) -> [DayRow; 8] {
    let mut out = [None; 8];
    for k in 0..8usize {
        let Some(r) = soldiers.get(k * 512..(k + 1) * 512) else { break };
        let row = r[0x17A] as usize;
        if r[0x182] != 0 && row < 8 {
            out[row] = day_row_of(r, table);
        }
    }
    out
}

/// Replace all day rows (morning, world load, quick restore).
pub fn set_day_rows(rows: [DayRow; 8]) {
    DAY_ROWS.with(|c| c.set(rows));
}

/// The day rows now.
pub fn day_rows() -> [DayRow; 8] {
    DAY_ROWS.with(|c| c.get())
}

/// A merc joined (strategic.md "A merc joins the team", after step 7 seeds each counter with random(0..99)): its
/// row = the counters now, so the seed is no gain of today.
pub fn note_join(r: &[u8], table: &[u8]) {
    let row = r.get(0x17A).copied().unwrap_or(0xFF) as usize;
    if row < 8 {
        DAY_ROWS.with(|c| {
            let mut v = c.get();
            v[row] = day_row_of(r, table);
            c.set(v);
        });
    }
}

/// The start-of-day entries of record `r` from `rows`: its slot row, when that row names the same merc.
pub fn day_base(rows: &[DayRow; 8], r: &[u8]) -> Option<[i16; 9]> {
    let (name, prog) = (*rows.get(*r.get(0x17A)? as usize)?)?;
    (r.get(0x16E..0x16E + 9)? == name).then_some(prog)
}

/// The day rows as QUICK.STS bytes: per row a flag (1 = known), the name (9), the 9 entries (i16 little-endian).
pub fn day_rows_bytes(rows: &[DayRow; 8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(8 * DAY_ROW_BYTES);
    for row in rows {
        match row {
            Some((name, prog)) => {
                v.push(1);
                v.extend_from_slice(name);
                prog.iter().for_each(|p| v.extend_from_slice(&p.to_le_bytes()));
            }
            None => v.extend_from_slice(&[0; DAY_ROW_BYTES]),
        }
    }
    v
}

/// The bytes of one day row in QUICK.STS.
pub const DAY_ROW_BYTES: usize = 1 + 9 + 18;

/// The day rows from `day_rows_bytes` bytes (None when the length is not 8 rows).
pub fn day_rows_from(b: &[u8]) -> Option<[DayRow; 8]> {
    if b.len() != 8 * DAY_ROW_BYTES {
        return None;
    }
    let mut out = [None; 8];
    for (k, e) in out.iter_mut().enumerate() {
        let o = k * DAY_ROW_BYTES;
        if b[o] == 1 {
            let mut name = [0u8; 9];
            name.copy_from_slice(&b[o + 1..o + 10]);
            *e = Some((name, std::array::from_fn(|i| i16::from_le_bytes([b[o + 10 + 2 * i], b[o + 11 + 2 * i]]))));
        }
    }
    Some(out)
}

/// The bars as one log word each: g<n> gold, r<n> red, e empty.
pub fn bars_line(b: &[Bar; 8]) -> String {
    b.iter().map(|b| match b {
        Bar::Gain(n, 0) => format!("g{n}"),
        Bar::Gain(n, m) => format!("g{n}b{m}"),
        Bar::Loss(n) => format!("r{n}"),
        Bar::Empty => "e".to_string(),
    }).collect::<Vec<_>>().join(" ")
}

/// The 9 stat_progress entries of record `r` from the table (8 rows of 9 i16; row = the merc's slot +0x17A).
pub fn progress_of(r: &[u8], table: &[u8]) -> Option<[i16; 9]> {
    let row = r[0x17A] as usize;
    if row > 7 || table.len() < 8 * 0x12 {
        return None;
    }
    let mut p = [0i16; 9];
    for (k, v) in p.iter_mut().enumerate() {
        let o = row * 0x12 + 2 * k;
        *v = i16::from_le_bytes([table[o], table[o + 1]]);
    }
    Some(p)
}

/// Insert #15143 part 2a: the stat box picture's own ground at screen (x, y) (INVAMB.PCC, `PanelData::stat_ground`):
/// its engraved word pixels (letter 181, shadow 8) take the last ground pixel left of them in the row (`last`), so
/// the cleared area keeps the picture's texture and a label drawn on it has the same pixels as the word in the
/// numbers view. None outside the crop.
fn box_ground(g: &[u8], x: i32, y: i32, last: &mut Option<u8>) -> Option<u8> {
    let (x0, y0, w, h) = crate::panel::STAT_GROUND;
    let (u, v) = (x - x0, y - y0);
    if !(0..w).contains(&u) || !(0..h).contains(&v) {
        return None;
    }
    let c = *g.get((v * w + u) as usize)?;
    if c == LABEL || c == LABEL_SHADOW {
        return Some(last.unwrap_or(c));
    }
    *last = Some(c);
    Some(c)
}

/// The view on `p.buf` (a 320-wide screen picture): the text area to stone, then per row the label and its well.
pub fn draw(p: &mut Painter, bars: &[Bar; 8]) {
    for y in CLEAR.1..=CLEAR.3 {
        let mut last = None;
        for x in CLEAR.0..=CLEAR.2 {
            let c = box_ground(&p.d.stat_ground, x, y, &mut last).unwrap_or_else(|| stone_at(&p.d.stone, x, y));
            p.put(x, y, c);
        }
    }
    for (c, &(lx, x0, x1)) in COLS.iter().enumerate() {
        for (i, &(label, _)) in ROWS[c].iter().enumerate() {
            let y = 22 + 7 * i as i32;
            p.text(label, lx, y, false, LABEL_SHADOW, 0, 0);
            p.text(label, lx + 1, y, false, LABEL, 0, 0);
            for x in x0..=x1 {
                p.put(x, y, WELL_DARK);
                p.put(x, y + 4, WELL_LIGHT);
            }
            for yy in y..y + 5 {
                p.put(x0, yy, WELL_DARK);
                p.put(x1, yy, WELL_LIGHT);
            }
            p.put(x1, y, WELL_DARK);
            let (n, m, rows) = match bars[4 * c + i] {
                Bar::Gain(n, m) => (n, m, GOLD),
                Bar::Loss(n) => (n, 0, RED),
                Bar::Empty => (0, 0, [EMPTY; 3]),
            };
            for (k, yy) in (y + 1..y + 4).enumerate() {
                for x in x0 + 1..x1 {
                    let c = if x < x0 + 1 + n {
                        rows[k]
                    } else if x < x0 + 1 + n + m {
                        BLUE[k]
                    } else {
                        EMPTY
                    };
                    p.put(x, yy, c);
                }
            }
        }
    }
}

/// The 3-letter label of view row `i` (column 0 top down, then column 1) and its stat number (1..9).
pub fn row_label(i: usize) -> (&'static [u8], usize) {
    ROWS[i / 4][i % 4]
}

/// The view row (0..8) under screen pixel (x, y): column by the half of the text area (x 176..218 | 219..261),
/// row by the 7-pixel line from y 21 (a label at y 22 + 7 r and its well); None outside the text area.
pub fn row_at(x: i32, y: i32) -> Option<usize> {
    if !(CLEAR.0..=CLEAR.2).contains(&x) || !(CLEAR.1..=CLEAR.3).contains(&y) {
        return None;
    }
    let c = if x < COLS[1].0 - 2 { 0 } else { 1 };
    Some(4 * c + ((y - CLEAR.1) / 7).min(3) as usize)
}

/// Value colours of the tip rows: the card's yellow (237) for progress toward a point, the #73 red for a loss, the
/// second number colour (41) for the click row and a stat that never moves.
const TIP_GAIN: u8 = 237;
const TIP_HINT: u8 = 41;

/// Insert #15143 part 2b: how each view row's stat grows (rows as `ROWS`), one tip line. The spec places (stat
/// numbers as stat_practice: 2 agility .. 9 level); TRAIN = the night's training duty (strategic.md "Morning
/// duties", op 281 practice with flag 1), which can train any of the seven skills:
/// - AGI: an enemy shot at the merc (combat.md:393, shooting.md "Projectile impact" 4b), a melee blow taken
///   (combat.md:813, shooting.md "Melee hit"), sneak practice while it sees an enemy that does not see it
///   (soldier_update.md "Active frame" step 2), the get-up with a knife after a snake attack (combat.md:791).
/// - DEX: throws (combat.md:349), melee blows (combat.md:804, 810), first aid (combat.md:1013), reloads (combat.md
///   "Reload", inventory.md "Reload"), locks (combat.md "The door effect").
/// - WIS: spotted items and traps (soldier_update.md "Merc view", "Tile triggers"), disarms (combat.md:1331), locks
///   (combat.md:1437, "The door effect"); its progress also speeds every other stat (combat.md:965).
/// - MED: first aid (combat.md:1061) and doctor duty (strategic.md "Doctor").
/// - EXP: throws and blasts (combat.md:349, 853), disarms, buried mines, mines found (combat.md:1331, 1468;
///   soldier_update.md "Merc view" mine search).
/// - MEC: repair duty (strategic.md "Repair"), a jammed gun freed (click.md "Reach tile" step 3), locks (combat.md
///   1437, "The door effect"), merges (inventory.md "Merge kinds").
/// - MRK: shots and hits (combat.md:351, 388, 397).
/// - LVL: hits and kills (shooting.md "Take damage", "Hit alert", "Shot alert"), enemy sightings (ai.md:465), and a
///   share of every other stat's practice (combat.md:969); no training.
pub const GROWS: [&str; 8] = [
    "ENEMY FIRE, BLOWS, SNEAKING, TRAIN",
    "THROWS, BLOWS, AID, RELOADS, LOCKS, TRAIN",
    "FINDS, DISARMS, LOCKS, TRAIN; SPEEDS ALL",
    "FIRST AID, DOCTOR, TRAIN",
    "THROWS, BLASTS, DISARMS, MINES, TRAIN",
    "REPAIR, JAMS, LOCKS, MERGES, TRAIN",
    "SHOTS AND HITS, TRAIN",
    "HITS, KILLS, SIGHTINGS, ALL PRACTICE",
];

/// Insert #14934 todo 4 (with `stat_tips` on): the rows this mod adds to the inventory hover tip, first in the tip (Insert #15177: the CLICK row with PROGRESS VIEW / NUMBERS is gone; the words below stay for the record).
/// `view` = the progress view is shown; `hover` = the view row under the mouse (row_at); `base` = the start-of-day
/// entries (`day_base`). Words (naming rule): CLICK (JA.EXE 0x9ACCD "click", manual p. 10 "click to view
/// inventory"), PROGRESS + VIEW (JA.EXE "Continue last day in progress?", manual "sector view"), NUMBERS (manual
/// "the numbers into place"), LOSING (JA.EXE 0x9AA29 "injury, losing"), NONE (the card's own word for no cut).
/// The hovered row (Insert #15143 part 2c): its 3-letter label, the progress toward the next point "85/100"
/// (level: "2500/5000"), and " +14" for today's gain (progress now - base, only when > 0 and a base is known); a
/// loss merc (+0x19B = 2) "30/100 LOSING" (the bar = what is left) and " -N" for today's loss; a merc that never
/// practises "NONE". Then (part 2b) a FROM row: how the stat grows (`GROWS`).
pub fn tip_rows(r: &[u8], prog: &[i16; 9], base: Option<&[i16; 9]>, view: bool, hover: Option<usize>)
                -> Vec<(&'static str, String, u8)> {
    let mut out = Vec::new();
    if let (true, Some(i)) = (view, hover) {
        let (label, stat) = row_label(i);
        let unit = unit_of(r, stat);
        let v = prog[stat - 1] as i32;
        let today = base.map(|b| v - b[stat - 1] as i32);
        let lab: &'static str = match label {
            b"AGI" => "AGI:", b"DEX" => "DEX:", b"WIS" => "WIS:", b"MED" => "MED:",
            b"EXP" => "EXP:", b"MEC" => "MEC:", b"MRK" => "MRK:", _ => "LVL:",
        };
        let mode = r[0x19B];
        out.push(match (mode, unit > 0) {
            (1, true) => {
                let plus = match today { Some(t) if t > 0 => format!(" +{t}"), _ => String::new() };
                (lab, format!("{}/{}{}", v.max(0), unit, plus), TIP_GAIN)
            }
            (2, true) => {
                let minus = match today { Some(t) if t < 0 => format!(" -{}", -t), _ => String::new() };
                (lab, format!("{}/{} LOSING{}", (-v).max(0), unit, minus), crate::panel::STAT_RED)
            }
            _ => (lab, "NONE".to_string(), TIP_HINT),
        });
        if matches!((mode, unit > 0), (1 | 2, true)) {
            out.push(("FROM:", GROWS[i].to_string(), TIP_HINT));
        }
    }
    // Insert #15177: no click row (the click still switches the view).
    let _ = view;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Insert #14934 todo 5: the fill for progress 0, 50, 99, 100, 250 (gain), -1, -30, -99 (loss) and level rows.
    #[test]
    fn fill_widths() {
        let g = |p| bar(1, p, 100);
        assert_eq!([g(0), g(50), g(99), g(100), g(250), g(-5)],
                   [Bar::Gain(0, 0), Bar::Gain(11, 0), Bar::Gain(22, 0), Bar::Gain(23, 0), Bar::Gain(23, 0), Bar::Gain(0, 0)]);
        let l = |p| bar(2, p, 100);
        assert_eq!([l(0), l(-1), l(-30), l(-99), l(-100), l(-250), l(40)],
                   [Bar::Loss(23), Bar::Loss(22), Bar::Loss(16), Bar::Loss(0), Bar::Loss(0), Bar::Loss(0), Bar::Loss(23)]);
        // level 1 = 1000 per point, level 5 = 5000
        assert_eq!([bar(1, 500, 1000), bar(1, 999, 1000), bar(1, 2500, 5000), bar(1, 5000, 5000)],
                   [Bar::Gain(11, 0), Bar::Gain(22, 0), Bar::Gain(11, 0), Bar::Gain(23, 0)]);
        assert_eq!([bar(2, -500, 1000), bar(2, -2500, 5000)], [Bar::Loss(11), Bar::Loss(11)]);
        // status 0 (never practises), other modes, no level: empty wells
        assert_eq!([bar(0, 80, 100), bar(3, 80, 100), bar(1, 80, 0)], [Bar::Empty; 3]);
    }

    #[test]
    fn rows_read_their_stat_and_the_level_unit() {
        let mut r = vec![0u8; crate::soldier::REC];
        r[0x19B] = 1;
        r[0x192] = 2; // level 2: 2000 per point
        let prog = [7, 10, 20, 30, 40, 50, 60, 70, 1000];
        let b = bars(&r, &prog);
        let want: Vec<Bar> = [10, 20, 30, 40, 50, 60, 70].iter().map(|&p| Bar::Gain(23 * p / 100, 0))
            .chain([Bar::Gain(11, 0)]).collect();
        assert_eq!(b.to_vec(), want);
        r[0x19B] = 0;
        assert_eq!(bars(&r, &prog), [Bar::Empty; 8]);
    }

    #[test]
    fn progress_row_is_the_slot() {
        let mut t = vec![0u8; 8 * 0x12];
        t[3 * 0x12 + 2 * 8] = 0x34;
        t[3 * 0x12 + 2 * 8 + 1] = 0x12;
        t[3 * 0x12] = 0xFF;
        t[3 * 0x12 + 1] = 0xFF;
        let mut r = vec![0u8; crate::soldier::REC];
        r[0x17A] = 3;
        let p = progress_of(&r, &t).unwrap();
        assert_eq!((p[0], p[8]), (-1, 0x1234));
        r[0x17A] = 8;
        assert_eq!(progress_of(&r, &t), None);
        // row 7 = the last slot row; a table one byte short reads nothing
        r[0x17A] = 7;
        t[7 * 0x12 + 2 * 8] = 9;
        assert_eq!(progress_of(&r, &t).map(|p| p[8]), Some(9));
        assert_eq!(progress_of(&r, &t[..8 * 0x12 - 1]), None);
        assert_eq!(progress_of(&r, &t[..2 * 0x12]), None);
    }

    /// The click area hits no target of the 1.13b inventory loop: no left-click item rect (places 0..13), not the
    /// mouth, body or face rect, no merc slot (x < 48 or x > 271) (docs/spec/inventory.md "Data").
    #[test]
    fn hit_area_is_no_1_13b_target() {
        const RECTS: [(i32, i32); 14] = [(59, 108), (154, 124), (112, 43), (59, 66), (151, 63), (59, 87), (208, 53),
            (208, 72), (208, 91), (208, 110), (208, 129), (208, 148), (59, 128), (110, 150)];
        let meets = |a: (i32, i32, i32, i32)| !(a.2 < HIT.0 || a.0 > HIT.2 || a.3 < HIT.1 || a.1 > HIT.3);
        for &(x, y) in &RECTS {
            assert!(!meets((x - 4, y - 4, x + 45, y + 19)), "item rect {x},{y}");
        }
        for r in [(108, 62, 156, 86), (112, 82, 150, 118), (70, 28, 102, 56)] {
            assert!(!meets(r), "{r:?}");
        }
        assert!(HIT.0 >= 48 && HIT.2 <= 271);
        assert!(hit(172, 18) && hit(266, 48) && !hit(266, 49) && !hit(171, 30));
    }

    /// Insert #14934 todo 4: the click row in both views, the hovered stat by status, the level unit.
    #[test]
    fn tip_rows_by_view_and_status() {
        let mut r = vec![0u8; crate::soldier::REC];
        r[0x192] = 5;
        let prog = [0, 85, 20, 30, 40, 50, 60, 70, 2500];
        r[0x19B] = 1;
        let t = |p: &[i16; 9], b: Option<&[i16; 9]>, v, h| tip_rows(&r, p, b, v, h);
        // Insert #15177: no click row in either view.
        assert_eq!(t(&prog, None, false, Some(0)), vec![]);
        assert_eq!(t(&prog, None, true, None), vec![]);
        let a = t(&prog, None, true, Some(0));
        assert_eq!(a[0], ("AGI:", "85/100".to_string(), 237));
        assert_eq!(a[1], ("FROM:", GROWS[0].to_string(), 41));
        assert_eq!(a.len(), 2, "a row after FROM");
        assert_eq!(t(&prog, None, true, Some(7))[0], ("LVL:", "2500/5000".to_string(), 237));
        // Insert #15143 part 2c: today's gain after the number, only when > 0 and a base is known
        let base = [0, 71, 20, 30, 40, 50, 60, 70, 2000];
        assert_eq!(t(&prog, Some(&base), true, Some(0))[0].1, "85/100 +14");
        assert_eq!(t(&prog, Some(&base), true, Some(1))[0].1, "20/100");
        assert_eq!(t(&prog, Some(&base), true, Some(7))[0].1, "2500/5000 +500");
        assert_eq!(t(&prog, Some(&base), true, Some(5))[0].0, "MEC:");
        let neg = [0, -30, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(t(&neg, None, true, Some(0))[0].1, "0/100");
        r[0x19B] = 2;
        let t = |p: &[i16; 9], b: Option<&[i16; 9]>, v, h| tip_rows(&r, p, b, v, h);
        assert_eq!(t(&neg, None, true, Some(0))[0], ("AGI:", "30/100 LOSING".to_string(), crate::panel::STAT_RED));
        let nb = [0, -10, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(t(&neg, Some(&nb), true, Some(0))[0].1, "30/100 LOSING -20");
        assert_eq!(t(&prog, None, true, Some(0))[0].1, "0/100 LOSING");
        r[0x19B] = 0;
        let w = tip_rows(&r, &prog, None, true, Some(2));
        assert_eq!(w[0], ("WIS:", "NONE".to_string(), 41));
        assert_eq!(w.len(), 1, "a merc that never practises gets no FROM row");
        // every row's label; level 0 (unit 0) shows NONE also for a gain merc
        r[0x19B] = 1;
        let labs: Vec<&str> = (0..8).map(|i| tip_rows(&r, &prog, None, true, Some(i))[0].0).collect();
        assert_eq!(labs, ["AGI:", "DEX:", "WIS:", "MED:", "EXP:", "MEC:", "MRK:", "LVL:"]);
        r[0x192] = 0;
        assert_eq!(tip_rows(&r, &prog, None, true, Some(7))[0], ("LVL:", "NONE".to_string(), 41));
    }

    /// Insert #15149: the blue part = today's gain, edge cases (no base, past full, base past full, loss).
    #[test]
    fn day_bar_blue_part() {
        assert_eq!(bar_day(1, 85, 100, Some(71)), Bar::Gain(16, 19 - 16));
        assert_eq!(bar_day(1, 85, 100, None), Bar::Gain(19, 0));
        assert_eq!(bar_day(1, 85, 100, Some(85)), Bar::Gain(19, 0));
        assert_eq!(bar_day(1, 115, 100, Some(85)), Bar::Gain(19, 23 - 19));
        assert_eq!(bar_day(1, 130, 100, Some(110)), Bar::Gain(23, 0));
        assert_eq!(bar_day(1, 3000, 5000, Some(2500)), Bar::Gain(11, 13 - 11));
        assert_eq!(bar_day(2, -30, 100, Some(-10)), Bar::Loss(16));
        let mut r = vec![0u8; crate::soldier::REC];
        r[0x19B] = 1;
        r[0x192] = 1;
        let prog = [0, 85, 20, 0, 0, 0, 0, 0, 0];
        let base = [0, 71, 20, 0, 0, 0, 0, 0, 0];
        let b = bars_day(&r, &prog, Some(&base));
        assert_eq!((b[0], b[1]), (Bar::Gain(16, 3), Bar::Gain(4, 0)));
        assert_eq!(bars_line(&b).split(' ').next(), Some("g16b3"));
    }

    /// Insert #15143 part 2c: the day rows keyed by slot row + name; a new merc in the row has no base; the
    /// QUICK.STS bytes round-trip.
    #[test]
    fn day_rows_match_the_merc() {
        let mut so = vec![0u8; 8 * 512];
        let mut t = vec![0u8; 8 * 0x12];
        so[2 * 512 + 0x182] = 1;
        so[2 * 512 + 0x17A] = 2;
        so[2 * 512 + 0x16E..2 * 512 + 0x16E + 4].copy_from_slice(b"TEX\0");
        t[2 * 0x12 + 2] = 40;
        let rows = day_rows_of(&so, &t);
        assert!(rows[2].is_some() && rows.iter().filter(|r| r.is_some()).count() == 1);
        let r = so[2 * 512..3 * 512].to_vec();
        assert_eq!(day_base(&rows, &r).map(|b| b[1]), Some(40));
        let mut other = r.clone();
        other[0x16E] = b'X';
        assert_eq!(day_base(&rows, &other), None);
        assert_eq!(day_rows_from(&day_rows_bytes(&rows)), Some(rows));
        assert_eq!(day_rows_from(&day_rows_bytes(&rows)[1..]), None);
        // a join today: the seeded counters are the base
        set_day_rows([None; 8]);
        t[2 * 0x12 + 2] = 77;
        note_join(&r, &t);
        assert_eq!(day_base(&day_rows(), &r).map(|b| b[1]), Some(77));
        // #15151 trap 1: the hire's seed is no blue; a practice later today is
        let mut rr = r.clone();
        rr[0x19B] = 1;
        let p = progress_of(&rr, &t).unwrap();
        assert!(bars_line(&bars_day(&rr, &p, day_base(&day_rows(), &rr).as_ref())).split(' ').all(|b| !b.contains('b')));
        t[2 * 0x12 + 2] = 99;
        let p = progress_of(&rr, &t).unwrap();
        assert!(bars_line(&bars_day(&rr, &p, day_base(&day_rows(), &rr).as_ref())).starts_with("g17b5"));
        // a hire into the row of a merc fired today replaces its row
        let mut tex = rr.clone();
        tex[0x16E..0x16E + 4].copy_from_slice(b"IVAN");
        note_join(&tex, &t);
        assert_eq!(day_base(&day_rows(), &rr), None);
        assert_eq!(day_base(&day_rows(), &tex).map(|b| b[1]), Some(99));
    }

    #[test]
    fn grows_rows_fit_three_tip_lines() {
        // Insert #15143 part 2b: each FROM row wraps to at most 3 tip lines (the AGI row took 4)
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe) = (root.join("rom/JA1.gog"), root.join("build/game113b/JA.EXE"));
        if !iso.exists() || !exe.exists() {
            return;
        }
        let d = crate::panel::panel_data(iso.to_str().unwrap(), exe.to_str().unwrap()).unwrap();
        let n: Vec<usize> = GROWS.iter().map(|g| {
            crate::panel::stat_lines(&d.fonts, &[("FROM:", g.to_string(), TIP_HINT)], crate::panel::STAT_RIGHT_TIP).len()
        }).collect();
        crate::elog!("grows lines {n:?}");
        assert!(n.iter().all(|&k| k <= 3), "{n:?}");
    }

    #[test]
    fn row_at_matches_the_drawn_rows() {
        // label y 22 + 7 r, well 5 rows at the same y; column 1 labels at x 221
        assert_eq!([row_at(177, 22), row_at(216, 26), row_at(200, 29), row_at(177, 48)], [Some(0), Some(0), Some(1), Some(3)]);
        assert_eq!([row_at(221, 22), row_at(260, 43), row_at(219, 36)], [Some(4), Some(7), Some(6)]);
        assert_eq!([row_at(175, 30), row_at(262, 30), row_at(200, 20), row_at(200, 49)], [None; 4]);
        for i in 0..8 {
            let (x, y) = (COLS[i / 4].1 + 3, 22 + 7 * (i % 4) as i32 + 2);
            assert_eq!(row_at(x, y), Some(i), "well of row {i}");
            assert_eq!(row_at(COLS[i / 4].0, 22 + 7 * (i % 4) as i32), Some(i), "label of row {i}");
        }
    }
}
