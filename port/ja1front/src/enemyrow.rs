//! #83 mod `enemy_row` (Insert #14253; port mod, not in the original, default off): a row of 9 x 9 sockets at the
//! top-left of the map view, one per enemy that the player side saw in this sector and did not see die. Seen now =
//! red bust, out of sight = grey bust. The bust rows filled from the bottom = health level + 1 (cursor.md "Name":
//! level = hp / 15, 0 DYING .. 6 EXCELLENT); a grey bust shows the last health the side saw.
//!
//! Draw-only front-end state: it reads the soldier records and the side knowledge, never writes a world byte, and
//! is not in the save. `JA1_ENEMY_ROW` unset or 0 = no change.
//!
//! Facts: the player side's knowledge of enemy e (slots 0x28..0x2F) = knowledge[e] (types.toml +0x13A note: 1 seen
//! now, 2..4 seen before, < 0 heard only); +0x138 inPlay (0 = dead), +0x182 inCurSector, +0x183 hp.

use crate::panel::{self, Painter};
use crate::soldier::REC;

/// The enemy slots (the side has 8 records, so the row never needs the "+N" count socket of Insert #14253 item 3:
/// 8 sockets fit in the 14 places).
pub const FIRST: usize = 0x28;
pub const COUNT: usize = 8;
/// Socket place: x = left of the view + 3 + 11 i, y = 17 (the mock on #83 c14248: x 51 in view mode 0 / 1).
pub const DX: i32 = 3;
pub const STEP: i32 = 11;
pub const Y: i32 = 17;

/// Bust colours (tileset 3 palette entries nearest the mock colours of build.py: RED, RED_D, GREY, GREY_D).
pub const RED: u8 = panel::SPOT_RED;
pub const RED_D: u8 = 121;
pub const GREY: u8 = panel::SPOT_GREY;
pub const GREY_D: u8 = 109;
/// The 7 x 7 bust of the mock.
pub const BUST: [&[u8]; 7] = [b"0001000", b"0011100", b"0011100", b"0001000", b"0111110", b"1111111", b"1111111"];

/// The `enemy_row` setting (JA1_ENEMY_ROW = 1, ja1.cfg enemy_row; default off).
pub fn on() -> bool {
    // Insert #15947 part 3: the cached value index (one atomic load; was an environment read per call)
    crate::config::val(crate::config::ENEMY_ROW) == 1
}

/// One socket of the row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Soldier record slot (0x28..0x2F).
    pub slot: usize,
    /// The side sees it now (red); else out of sight (grey).
    pub seen: bool,
    /// The hp the bust shows: current hp when seen, else the last hp the side saw.
    pub hp: u8,
    /// Mercs' turns that started since the side last saw it (0 when seen now).
    pub ago: u16,
}

/// The per-enemy memory of the row (Insert #14253 item 2): reset at a sector start or a load.
#[derive(Clone, Debug)]
pub struct Track {
    /// The day and sector of the memory (sector 0xFF = not started): a new day (also in the same sector) starts it
    /// again.
    day: u16,
    sector: u8,
    /// The side saw the enemy in this sector.
    known: [bool; COUNT],
    /// The side saw it die (or it left the sector): no socket again in this sector.
    gone: [bool; COUNT],
    /// The side saw it at the last update.
    seen: [bool; COUNT],
    /// The last hp the side saw.
    hp: [u8; COUNT],
    /// The mercs' turns counted in this memory, and the count at the last sight of each enemy.
    turns: u16,
    seen_turn: [u16; COUNT],
    /// The mercs had the turn at the last update (`mercs_turn`).
    mercs: bool,
}

impl Default for Track {
    fn default() -> Self {
        Track {
            day: 0,
            sector: 0xFF,
            known: [false; COUNT],
            gone: [false; COUNT],
            seen: [false; COUNT],
            hp: [0; COUNT],
            turns: 0,
            seen_turn: [0; COUNT],
            mercs: false,
        }
    }
}

fn rec(soldiers: &[u8], e: usize) -> Option<&[u8]> {
    soldiers.get((FIRST + e) * REC..(FIRST + e + 1) * REC)
}

/// The mercs have the turn: no enemies' turn runs (interrupt_turn = 0: Enemies' turn sets it 1, New turn step 8
/// sets it 0 when the round goes back to the mercs; turns.md) and the selected soldier is a merc. A merc's interrupt
/// in the enemies' turn keeps interrupt_turn = 1, so it is not a new turn. Out of combat the mercs keep the turn, so
/// no turn is counted there (the 20 s clock turns are not turns a player sees).
pub fn mercs_turn(selected: u8, interrupt_turn: u8) -> bool {
    interrupt_turn == 0 && selected < 8
}

fn hp_of(r: &[u8]) -> u8 {
    (r[0x183] as i8).max(0) as u8
}

impl Track {
    /// Forget everything (a load): the next update starts the memory again.
    pub fn reset(&mut self) {
        *self = Track::default();
    }

    /// Follow the side's sight once per drawn frame. A new sector (or the first update after a reset) starts the
    /// memory: known = the side saw it (knowledge 1..4), hp = the current hp, last sight = now. `mercs` =
    /// `mercs_turn` now: each start of a mercs' turn counts one turn (Insert #14253 item 2).
    pub fn update(&mut self, soldiers: &[u8], knowledge: &[u8], day: u16, sector: u8, mercs: bool) {
        if sector != self.sector || day != self.day {
            *self = Track::default();
            (self.day, self.sector) = (day, sector);
            self.mercs = mercs;
            for e in 0..COUNT {
                let Some(r) = rec(soldiers, e) else { break };
                let k = knowledge.get(FIRST + e).copied().unwrap_or(0) as i8;
                self.known[e] = (1..=4).contains(&k) && r[0x138] != 0 && r[0x182] != 0;
                self.hp[e] = hp_of(r);
            }
        }
        if mercs && !self.mercs {
            self.turns = self.turns.saturating_add(1);
        }
        self.mercs = mercs;
        for e in 0..COUNT {
            let Some(r) = rec(soldiers, e) else { break };
            let k = knowledge.get(FIRST + e).copied().unwrap_or(0) as i8;
            if r[0x182] == 0 {
                // Left the sector (or not in it): no socket.
                self.gone[e] = self.known[e] || self.gone[e];
                self.seen[e] = false;
                continue;
            }
            if r[0x138] == 0 {
                // Dead: a death the side saw (seen at the last update or now) ends the socket; a death out of sight
                // keeps the grey bust. SPEC GAP (first cut): a merc that later sees the body does not end it.
                if self.seen[e] || k == 1 {
                    self.gone[e] = true;
                }
                self.seen[e] = false;
                continue;
            }
            let now = k == 1;
            if now {
                self.known[e] = true;
                self.hp[e] = hp_of(r);
                self.seen_turn[e] = self.turns;
            }
            self.seen[e] = now;
        }
    }

    /// The row: seen enemies first, then the out-of-sight ones, each group by slot.
    pub fn entries(&self, soldiers: &[u8]) -> Vec<Entry> {
        let mut v: Vec<Entry> = (0..COUNT)
            .filter(|&e| self.known[e] && !self.gone[e])
            .filter_map(|e| {
                let r = rec(soldiers, e)?;
                let seen = self.seen[e];
                let ago = if seen { 0 } else { self.turns - self.seen_turn[e] };
                Some(Entry { slot: FIRST + e, seen, hp: if seen { hp_of(r) } else { self.hp[e] }, ago })
            })
            .collect();
        v.sort_by_key(|x| (!x.seen, x.slot));
        v
    }
}

/// The bust rows filled from the bottom: health level (hp / 15, at most 6) + 1.
pub fn fill_rows(hp: u8) -> usize {
    (hp as usize / 15).min(6) + 1
}

/// The 9 x 9 socket of an entry: the merc-marks socket with the bust, filled rows red / grey, the rest dark.
pub fn socket(e: &Entry) -> [[u8; 9]; 9] {
    let mut g = panel::socket(&[b"0".as_slice()], 0);
    let fill = fill_rows(e.hp);
    let (full, empty) = if e.seen { (RED, RED_D) } else { (GREY, GREY_D) };
    for (j, row) in BUST.iter().enumerate() {
        for (i, &c) in row.iter().enumerate() {
            if c == b'1' {
                g[1 + j][1 + i] = if j >= 7 - fill { full } else { empty };
            }
        }
    }
    g
}

/// #97 Insert #14949 item 6 + Insert #14955: with `menu_bar` on too, the row stands in the top strip (socket i at
/// (130 + 11 i, 2), in the well between INV and MENU, at most STRIP_MAX sockets: Insert #15187) and takes the mouse: a click goes to the enemy, a 500 ms hover
/// opens its card under the strip.
pub fn in_strip() -> bool {
    on() && crate::menubar::on()
}

/// Insert #14253 item 4 (back with Insert #14955, strip row only): real time on one socket before its card opens.
pub const CARD_MS: u128 = 500;

/// Where the row stands: the first socket's corner (x, y) and whether it is the strip row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub x: i32,
    pub y: i32,
    pub strip: bool,
}

impl Place {
    /// The strip row of Insert #14955.
    pub const STRIP: Place = Place { x: 130, y: 2, strip: true };

    /// The map-corner row of a view whose left edge is `left` (Insert #14253).
    pub fn corner(left: i32) -> Place {
        Place { x: left + DX, y: Y, strip: false }
    }

    /// The row's place now: the strip with `menu_bar` on, else the map corner.
    pub fn now(left: i32) -> Place {
        if in_strip() { Place::STRIP } else { Place::corner(left) }
    }

    /// The most sockets the row shows: STRIP_MAX in the strip (socket 10 would reach MENU), all at the map corner.
    pub fn limit(self) -> usize {
        if self.strip { STRIP_MAX } else { usize::MAX }
    }

    /// The x of socket i.
    pub fn socket_x(self, i: usize) -> i32 {
        self.x + STEP * i as i32
    }
}

/// Insert #15187: the strip row shows the first 9 entries (seen enemies first, `entries`), sockets x 130..226 in the
/// well x 125..232; Enter still cycles every enemy, one past 9 gets the view move but no frame.
pub const STRIP_MAX: usize = 9;

/// The socket under screen pixel (x, y), if any.
pub fn socket_at(entries: &[Entry], pl: Place, x: i32, y: i32) -> Option<Entry> {
    if !(pl.y..pl.y + 9).contains(&y) {
        return None;
    }
    entries.iter().take(pl.limit()).enumerate().find(|(i, _)| (pl.socket_x(*i)..pl.socket_x(*i) + 9).contains(&x)).map(|(_, e)| *e)
}

/// The tile a socket click goes to: the enemy's tile (+0x114) in sight, its last known tile (+0x108 knownTile, set
/// when the side shares a sighting: ai.md "Share sightings") out of sight.
pub fn target_tile(e: &Entry, soldiers: &[u8]) -> i32 {
    let r = &soldiers[e.slot * REC..(e.slot + 1) * REC];
    let off = if e.seen { 0x114 } else { 0x108 };
    i16::from_le_bytes([r[off], r[off + 1]]) as i32
}

/// Insert #14410 todo 2: real time that the Enter / Shift+Enter card and frame stay on screen.
pub const SHOW_MS: u128 = 2000;

/// Insert #14410 todo 2: the enemy slot that Enter gives the view focus, read from the world before the key runs (no
/// write): the choice of NextEnemy 0x3F7C8 (ja1logic select.rs `ja1_next_enemy`, diff-tested there). From the enemy
/// after focus_last (wrapping 0x28..0x2F, 8 tries) the first in play and in the sector that the side sees (+0x9C > 0
/// or follow_all) and that merc `rec_slot` sees (sees_slot = its slot: sight byte +0x112 + k = 1; sees_slot 0x40: any).
/// None = "No enemies visible!".
pub fn enter_pick(soldiers: &[u8], selected: u8, focus_last: u8, follow_all: u8, sees_slot: u8) -> Option<usize> {
    let me = soldiers.get(selected as usize * REC..(selected as usize + 1) * REC)?;
    let mut k: usize = if focus_last == 0x2F { 0x28 } else { focus_last as usize + 1 };
    for _ in 0..8 {
        if k >= 0x30 {
            k = 0x28;
        }
        let r = soldiers.get(k * REC..(k + 1) * REC)?;
        if r[0x182] != 0 && r[0x138] != 0 && (r[0x9C] as i8 > 0 || follow_all != 0) {
            let mine = me[0x17A];
            if (mine == sees_slot && me[0x112 + k] == 1) || (mine != sees_slot && sees_slot == 0x40) {
                return Some(r[0x17A] as usize);
            }
        }
        k += 1;
    }
    None
}

/// Insert #14410 todo 2: Shift+Enter, the place in the row of the next grey (out of sight) socket after the enemy
/// `after` (row order, wrapping); None = no grey socket.
pub fn next_grey(entries: &[Entry], after: Option<usize>) -> Option<usize> {
    let n = entries.len();
    let start = after.and_then(|s| entries.iter().position(|e| e.slot == s)).map_or(0, |i| i + 1);
    (0..n).map(|j| (start + j) % n).find(|&i| !entries[i].seen)
}
const CARD_YELLOW: u8 = 237;
const CARD_TAN: u8 = 41;
const CARD_SHADOW: u8 = 8;
const CARD_HOVER: u8 = 0x27;

/// The card rows of socket entry `e` (colour, text): in or out of sight, the health word (cursor.md "Name": the
/// word of hp / 15; the last seen health for a grey bust), for a grey bust "LAST SEEN n TURNS" (n = the mercs'
/// turns started since the last sight; "THIS TURN" for 0, "1 TURN" for 1). Data only: no row names a key or a
/// click (Insert #15176; the click and Enter rows went).
pub fn card_rows(e: &Entry) -> Vec<(u8, String)> {
    let word = String::from_utf8_lossy(crate::cursor::health_word(e.hp as usize / 15)).into_owned();
    if e.seen {
        vec![(RED, "IN SIGHT".into()), (CARD_TAN, format!("HEALTH: {}", word))]
    } else {
        let seen = match e.ago {
            0 => "LAST SEEN THIS TURN".to_string(),
            1 => "LAST SEEN 1 TURN".to_string(),
            n => format!("LAST SEEN {} TURNS", n),
        };
        vec![(GREY, "OUT OF SIGHT".into()), (CARD_TAN, seen), (CARD_TAN, format!("LAST HEALTH: {}", word))]
    }
}

/// Insert #15169: the gold of the 1.13b selected-merc face frame (panel `face_light`, sheet 0xF0), measured on a
/// fight grab (build/smoke/01_fixed_perks.png, rows 14..19 round merc 1's face): palette entry 19 = (215, 170, 4),
/// the most common frame colour.
pub const SHOW_GOLD: u8 = 19;

/// Insert #15169: after Enter / Shift+Enter, the 1 px SHOW_GOLD frame round socket i (the place of the hover frame),
/// in place of the card. Nothing else is drawn.
/// Insert #15263 part 2b: socket `e` with the gold frame of `draw_show_frame` round it, 11 x 11 pixels (rows of 11),
/// for the ui_revamp canvas.
pub fn show_frame_px(e: &Entry) -> Vec<u8> {
    let g = socket(e);
    let mut px = vec![SHOW_GOLD; 11 * 11];
    for (y, row) in g.iter().enumerate() {
        px[(y + 1) * 11 + 1..(y + 1) * 11 + 10].copy_from_slice(row);
    }
    px
}

pub fn draw_show_frame(p: &mut Painter, i: usize, pl: Place) {
    if i >= pl.limit() {
        return;
    }
    let (sx, sy) = (pl.socket_x(i), pl.y);
    for k in -1..10 {
        p.put(sx + k, sy - 1, SHOW_GOLD);
        p.put(sx + k, sy + 9, SHOW_GOLD);
        p.put(sx - 1, sy + k, SHOW_GOLD);
        p.put(sx + 9, sy + k, SHOW_GOLD);
    }
}

/// The card rectangle (x, y, w, h) of socket i with `rows` rows whose longest has `longest` letters (the mock on #83:
/// x = socket x - 1, y 29, w = 10 + 4 x longest, h = 15 + 10 x rows). The strip row (Insert #14955): top at y 15,
/// x moved left so the card ends at or left of x 271 (the map view's right edge).
pub fn card_rect(pl: Place, i: usize, rows: usize, longest: usize) -> (i32, i32, i32, i32) {
    let (w, h) = (10 + 4 * longest as i32, 15 + 10 * rows as i32);
    if pl.strip {
        ((pl.socket_x(i) - 1).min(272 - w), 15, w, h)
    } else {
        (pl.socket_x(i) - 1, 29, w, h)
    }
}

/// The card rect of socket i (entry `e`) in the 320 x 200 frame (`card_rect` of its rows), None past the row's limit.
pub fn card_box(e: &Entry, i: usize, pl: Place) -> Option<(i32, i32, i32, i32)> {
    if i >= pl.limit() {
        return None;
    }
    let rows = card_rows(e);
    let longest = rows.iter().map(|r| r.1.len()).max().unwrap_or(0).max(format!("ENEMY {}", i + 1).len());
    Some(card_rect(pl, i, rows.len(), longest))
}

/// The long-hover card of socket i (entry `e`): the hover frame round the socket, the POPINV leather card under the
/// row with "ENEMY n" (n = the socket's place in the row, 1..) and `card_rows`.
pub fn draw_card(p: &mut Painter, e: &Entry, i: usize, pl: Place) {
    if i >= pl.limit() {
        return;
    }
    let (sx, sy) = (pl.socket_x(i), pl.y);
    for k in -1..10 {
        p.put(sx + k, sy - 1, CARD_HOVER);
        p.put(sx + k, sy + 9, CARD_HOVER);
        p.put(sx - 1, sy + k, CARD_HOVER);
        p.put(sx + 9, sy + k, CARD_HOVER);
    }
    let rows = card_rows(e);
    let title = format!("ENEMY {}", i + 1);
    let (x, y, w, h) = card_box(e, i, pl).unwrap_or_default();
    panel::leather(p, x, y, w, h);
    p.text(title.as_bytes(), x + 4, y + 5, false, CARD_YELLOW, CARD_SHADOW, 0);
    for (j, (c, t)) in rows.iter().enumerate() {
        p.text(t.as_bytes(), x + 4, y + 15 + 10 * j as i32, false, *c, CARD_SHADOW, 0);
    }
}

/// The `enemy_marks` setting (JA1_ENEMY_MARKS = 1, ja1.cfg enemy_marks; default off; acts only with `on`).
pub fn marks_on() -> bool {
    // Insert #14531 item 7: a live option (H card MODS page)
    crate::config::live::get("enemy_marks", || crate::config::read::enemy_marks(std::env::var("JA1_ENEMY_MARKS").ok().as_deref()))
}

/// Colour of the 1 px outline round a map mark (the mock's `ghost`: palette entry 1).
pub const MARK_EDGE: u8 = 1;

/// The map mark of a grey entry (Insert #14253 item 5, the mock's `ghost`): the 7 x 7 bust, filled rows GREY and the
/// rest GREY_D as the socket, and a 1 px MARK_EDGE outline on every cell next to the bust (8 neighbours) that is not
/// a bust cell. Pixels (dx, dy, colour) from the bust's top-left; the outline reaches -1 .. 7.
pub fn mark_pixels(hp: u8) -> Vec<(i32, i32, u8)> {
    let cell = |x: i32, y: i32| (0..7).contains(&x) && (0..7).contains(&y) && BUST[y as usize][x as usize] == b'1';
    let mut v = Vec::new();
    for y in -1..8 {
        for x in -1..8 {
            if cell(x, y) {
                continue;
            }
            if (-1..=1).any(|dy| (-1..=1).any(|dx| cell(x + dx, y + dy))) {
                v.push((x, y, MARK_EDGE));
            }
        }
    }
    let filled = fill_rows(hp);
    for y in 0..7 {
        for x in 0..7 {
            if cell(x, y) {
                v.push((x, y, if y as usize >= 7 - filled { GREY } else { GREY_D }));
            }
        }
    }
    v
}

/// The screen place of the map mark of a grey entry on `tile` (the bust's top-left), or None when the 9 x 9 mark with
/// its outline is not wholly in the view: the tile cell of 16 x 14 pixels at (left + 16 col - view_x, top + 14 row -
/// view_y), 3 px up and left on a raised tile (tile byte 1, as the item ping), the bust centred in the cell (+4, +3).
pub fn mark_at(tile: i32, tiles: &[u8], view: (i32, i32, i32, i32), left: i32, top: i32) -> Option<(i32, i32)> {
    let (vx, vy, vw, vh) = view;
    if !(0..3136).contains(&tile) {
        return None;
    }
    let (mut x, mut y) = (16 * (tile % 56) - vx, 14 * (tile / 56) - vy);
    if tiles.get(tile as usize * 8 + 1).is_some_and(|&b| b != 0) {
        x -= 3;
        y -= 3;
    }
    let (bx, by) = (x + 4, y + 3);
    (bx >= 1 && by >= 1 && bx + 8 <= vw && by + 8 <= vh).then_some((left + bx, top + by))
}

/// Draw the map marks of the grey entries (the caller checks both switches and the view mode).
pub fn draw_marks(p: &mut Painter, entries: &[Entry], soldiers: &[u8], tiles: &[u8], view: (i32, i32, i32, i32),
                  left: i32, top: i32) {
    for e in entries.iter().filter(|e| !e.seen) {
        if let Some((x, y)) = mark_at(target_tile(e, soldiers), tiles, view, left, top) {
            for (dx, dy, c) in mark_pixels(e.hp) {
                p.put(x + dx, y + dy, c);
            }
        }
    }
}

/// Plan D part 3 (Insert #15658): the map marks of the grey entries on a picture of its own (the ui_revamp shown
/// view, `pw` x `ph` pixels, its first pixel at map pixel `org`), with the same place rule as `draw_marks` (the
/// whole 9 x 9 mark inside the picture). The caller checks both switches and the view mode. -> each mark's bust
/// top-left in picture pixels.
pub fn draw_marks_in(img: &mut [u8], pw: i32, ph: i32, entries: &[Entry], soldiers: &[u8], tiles: &[u8], org: (i32, i32)) -> Vec<(i32, i32)> {
    let mut n = Vec::new();
    for e in entries.iter().filter(|e| !e.seen) {
        if let Some((x, y)) = mark_at(target_tile(e, soldiers), tiles, (org.0, org.1, pw, ph), 0, 0) {
            n.push((x, y));
            for (dx, dy, c) in mark_pixels(e.hp) {
                let (px, py) = (x + dx, y + dy);
                if (0..pw).contains(&px) && (0..ph).contains(&py) {
                    if let Some(v) = img.get_mut((py * pw + px) as usize) {
                        *v = c;
                    }
                }
            }
        }
    }
    n
}

/// Draw the row (the caller checks the switch and the view mode).
pub fn draw(p: &mut Painter, entries: &[Entry], pl: Place) {
    for (i, e) in entries.iter().take(pl.limit()).enumerate() {
        let g = socket(e);
        let x0 = pl.socket_x(i);
        for (y, row) in g.iter().enumerate() {
            for (x, &c) in row.iter().enumerate() {
                p.put(x0 + x as i32, pl.y + y as i32, c);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> (Vec<u8>, Vec<u8>) {
        let mut s = vec![0u8; 0x30 * REC];
        for e in 0..COUNT {
            let r = (FIRST + e) * REC;
            s[r + 0x138] = 1;
            s[r + 0x182] = 1;
            s[r + 0x183] = 90;
        }
        (s, vec![0u8; 64])
    }
    fn set_hp(s: &mut [u8], e: usize, hp: u8) {
        s[(FIRST + e) * REC + 0x183] = hp;
    }

    #[test]
    fn list_seen_grey_and_dead() {
        let (mut s, mut k) = world();
        let mut t = Track::default();
        // Start of the sector: nobody seen -> no sockets.
        t.update(&s, &k, 1, 5, true);
        assert!(t.entries(&s).is_empty());
        // Enemies 1 and 4 seen now, 6 heard only.
        k[FIRST + 1] = 1;
        k[FIRST + 4] = 1;
        k[FIRST + 6] = 0xFF;
        set_hp(&mut s, 4, 40);
        t.update(&s, &k, 1, 5, true);
        let e = t.entries(&s);
        assert_eq!(e.iter().map(|x| (x.slot, x.seen, x.hp)).collect::<Vec<_>>(),
                   [(FIRST + 1, true, 90), (FIRST + 4, true, 40)]);
        // Enemy 1 leaves sight (knowledge 2) and is hurt out of sight: grey, last hp 90 kept; seen first.
        k[FIRST + 1] = 2;
        set_hp(&mut s, 1, 20);
        t.update(&s, &k, 1, 5, true);
        let e = t.entries(&s);
        assert_eq!(e.iter().map(|x| (x.slot, x.seen, x.hp)).collect::<Vec<_>>(),
                   [(FIRST + 4, true, 40), (FIRST + 1, false, 90)]);
        // Enemy 1 dies out of sight: the grey socket stays.
        s[(FIRST + 1) * REC + 0x138] = 0;
        t.update(&s, &k, 1, 5, true);
        assert!(t.entries(&s).iter().any(|x| x.slot == FIRST + 1 && !x.seen));
        // Enemy 4 dies in sight: its socket goes, also when the knowledge byte stays 1 later.
        s[(FIRST + 4) * REC + 0x138] = 0;
        t.update(&s, &k, 1, 5, true);
        k[FIRST + 4] = 2;
        t.update(&s, &k, 1, 5, true);
        assert_eq!(t.entries(&s).iter().map(|x| x.slot).collect::<Vec<_>>(), [FIRST + 1]);
        // A new sector starts again: dead enemies have no socket, a live seen-before enemy starts grey at its hp.
        k[FIRST + 2] = 3;
        set_hp(&mut s, 2, 33);
        t.update(&s, &k, 1, 6, true);
        assert_eq!(t.entries(&s), [Entry { slot: FIRST + 2, seen: false, hp: 33, ago: 0 }]);
        // An enemy out of the current sector has no socket.
        s[(FIRST + 2) * REC + 0x182] = 0;
        t.update(&s, &k, 1, 6, true);
        assert!(t.entries(&s).is_empty());
        // A new day in the same sector (or a reset at a load) starts again from the knowledge bytes: enemy 3 seen
        // before (4) gets a grey socket at its current hp, the dead enemy 1 none.
        k[FIRST + 3] = 4;
        t.update(&s, &k, 1, 6, true);
        assert!(t.entries(&s).is_empty());
        t.update(&s, &k, 2, 6, true);
        assert_eq!(t.entries(&s), [Entry { slot: FIRST + 3, seen: false, hp: 90, ago: 0 }]);
        t.reset();
        k[FIRST + 3] = 0xFE;
        t.update(&s, &k, 2, 6, true);
        assert!(t.entries(&s).is_empty(), "heard only: no socket");
    }

    /// Mutant hardening (2026-11-30): a grey enemy that dies at the update where the side sees it again (knowledge 1)
    /// loses its socket; the mercs' turn needs a merc (slot 0..7) selected.
    #[test]
    fn death_seen_now_ends_a_grey_socket() {
        let (mut s, mut k) = world();
        let mut t = Track::default();
        k[FIRST + 5] = 1;
        t.update(&s, &k, 1, 5, true);
        k[FIRST + 5] = 2;
        t.update(&s, &k, 1, 5, true);
        assert_eq!(t.entries(&s).iter().map(|x| (x.slot, x.seen)).collect::<Vec<_>>(), [(FIRST + 5, false)]);
        k[FIRST + 5] = 1;
        s[(FIRST + 5) * REC + 0x138] = 0;
        t.update(&s, &k, 1, 5, true);
        assert!(t.entries(&s).is_empty(), "a death seen now ends the grey socket");
        assert_eq!((mercs_turn(7, 0), mercs_turn(8, 0), mercs_turn(0, 1)), (true, false, false));
    }

    #[test]
    fn turns_since_last_sight() {
        let (s, mut k) = world();
        let mut t = Track::default();
        let ago = |t: &Track| t.entries(&s).iter().map(|x| (x.slot, x.seen, x.ago)).collect::<Vec<_>>();
        // Sector start in the mercs' turn: no turn counted at the start itself.
        k[FIRST + 2] = 1;
        t.update(&s, &k, 1, 5, mercs_turn(0, 0));
        assert_eq!(ago(&t), [(FIRST + 2, true, 0)]);
        // Out of sight in the same turn: 0 turns.
        k[FIRST + 2] = 2;
        t.update(&s, &k, 1, 5, mercs_turn(0, 0));
        assert_eq!(ago(&t), [(FIRST + 2, false, 0)]);
        // Enemies' turn, a merc's interrupt in it (interrupt_turn stays 1), then the mercs' turn: 1 turn.
        t.update(&s, &k, 1, 5, mercs_turn(8, 1));
        t.update(&s, &k, 1, 5, mercs_turn(3, 1));
        t.update(&s, &k, 1, 5, mercs_turn(0x29, 1));
        assert_eq!(ago(&t), [(FIRST + 2, false, 0)]);
        t.update(&s, &k, 1, 5, mercs_turn(1, 0));
        t.update(&s, &k, 1, 5, mercs_turn(2, 0));
        assert_eq!(ago(&t), [(FIRST + 2, false, 1)]);
        // Two more rounds: 3 turns; seen again: 0, and the next round counts from there.
        for _ in 0..2 {
            t.update(&s, &k, 1, 5, mercs_turn(9, 1));
            t.update(&s, &k, 1, 5, mercs_turn(0, 0));
        }
        assert_eq!(ago(&t), [(FIRST + 2, false, 3)]);
        k[FIRST + 2] = 1;
        t.update(&s, &k, 1, 5, mercs_turn(0, 0));
        k[FIRST + 2] = 2;
        t.update(&s, &k, 1, 5, mercs_turn(9, 1));
        t.update(&s, &k, 1, 5, mercs_turn(0, 0));
        assert_eq!(ago(&t), [(FIRST + 2, false, 1)]);
        // A reset (load) starts the count again: last sight = now.
        t.reset();
        t.update(&s, &k, 1, 5, mercs_turn(0, 0));
        assert_eq!(ago(&t), [(FIRST + 2, false, 0)]);
    }

    #[test]
    fn map_mark_pixels_and_place() {
        let px = mark_pixels(50);
        let at = |x: i32, y: i32| px.iter().find(|p| (p.0, p.1) == (x, y)).map(|p| p.2);
        // hp 50 -> level 3 -> 4 rows filled: bust rows 3..6 GREY, 0..2 GREY_D.
        assert_eq!((0..7).map(|y| at(3, y)).collect::<Vec<_>>(),
                   [Some(GREY_D), Some(GREY_D), Some(GREY_D), Some(GREY), Some(GREY), Some(GREY), Some(GREY)]);
        // Outline on the cells next to the bust only: above the head, beside the neck, under the base; not in a far corner.
        assert_eq!((at(3, -1), at(2, 0), at(0, 7), at(-1, 5)), (Some(MARK_EDGE), Some(MARK_EDGE), Some(MARK_EDGE), Some(MARK_EDGE)));
        assert_eq!((at(0, 0), at(-1, -1), at(7, 0)), (None, None, None));
        assert_eq!(px.len(), 27 + px.iter().filter(|p| p.2 == MARK_EDGE).count(), "27 bust cells");
        // Tile 1537 (col 25, row 27) in a view at (320, 266), 224 x 168 at (48, 14): cell (80, 112) -> bust (132, 129).
        let mut tiles = vec![0u8; 3136 * 8];
        assert_eq!(mark_at(1537, &tiles, (320, 266, 224, 168), 48, 14), Some((132, 129)));
        tiles[1537 * 8 + 1] = 1;
        assert_eq!(mark_at(1537, &tiles, (320, 266, 224, 168), 48, 14), Some((129, 126)), "raised tile: 3 px up and left");
        // Off the view (also partly) or off the map: no mark.
        assert_eq!(mark_at(1537, &tiles, (410, 266, 224, 168), 48, 14), None);
        assert_eq!(mark_at(1537 - 9, &tiles, (320, 266, 224, 168), 48, 14), None, "left of the view");
        assert_eq!(mark_at(-1, &tiles, (0, 0, 224, 168), 48, 14), None);
        // the right and the bottom edge: the 9 x 9 mark ends on the last pixel of the view, one more = None
        assert_eq!((mark_at(70, &tiles, (12, 0, 224, 168), 48, 14), mark_at(70, &tiles, (11, 0, 224, 168), 48, 14)),
                   (Some((48 + 216, 14 + 17)), None));
        assert_eq!((mark_at(673, &tiles, (0, 11, 224, 168), 48, 14), mark_at(673, &tiles, (0, 10, 224, 168), 48, 14)),
                   (Some((48 + 20, 14 + 160)), None));
    }

    #[test]
    fn wide_marks_match_the_frame_marks() {
        // Plan D part 3: the same enemy on tile 1537 drawn by draw_marks into a 320 x 200 frame (view at 320, 266 at
        // 48, 14) and by draw_marks_in into a shown view picture from map pixel (192, 210): the same 9 x 9 pixels at
        // the same map place; a seen enemy draws no mark; a mark cut by the picture edge draws nothing.
        let mut s = vec![0u8; 0x30 * REC];
        let r = (FIRST + 3) * REC;
        s[r + 0x108..r + 0x10A].copy_from_slice(&1537i16.to_le_bytes());
        let tiles = vec![0u8; 3136 * 8];
        let grey = [Entry { slot: FIRST + 3, seen: false, hp: 40, ago: 2 }];
        // the frame mark: draw_marks's place (mark_at at 48, 14) and pixels (mark_pixels)
        let (fx, fy) = mark_at(1537, &tiles, (320, 266, 224, 168), 48, 14).unwrap();
        let mut frame = vec![0u8; 320 * 200];
        for (dx, dy, c) in mark_pixels(40) {
            frame[((fy + dy) * 320 + fx + dx) as usize] = c;
        }
        let (pw, ph, org) = (480, 336, (192, 210));
        let mut img = vec![0u8; (pw * ph) as usize];
        assert_eq!(draw_marks_in(&mut img, pw, ph, &grey, &s, &tiles, org), [(404 - 192, 381 - 210)]);
        for my in 370..400 {
            for mx in 400..430 {
                let f = frame[((my - 266 + 14) * 320 + mx - 320 + 48) as usize];
                assert_eq!(img[((my - org.1) * pw + mx - org.0) as usize], f, "map pixel {mx},{my}");
            }
        }
        assert!(img.iter().filter(|&&v| v != 0).count() >= 27);
        let seen = [Entry { seen: true, ..grey[0] }];
        let mut img2 = vec![0u8; (pw * ph) as usize];
        assert!(draw_marks_in(&mut img2, pw, ph, &seen, &s, &tiles, org).is_empty() && img2.iter().all(|&v| v == 0));
        assert!(draw_marks_in(&mut img2, pw, ph, &grey, &s, &tiles, (404, 210)).is_empty()
                && img2.iter().all(|&v| v == 0), "bust x 404: a picture from x 404 cuts its outline");
    }

    #[test]
    fn card_rows_and_rect() {
        let red = card_rows(&Entry { slot: FIRST, seen: true, hp: 67, ago: 0 });
        assert_eq!(red.iter().map(|r| r.1.as_str()).collect::<Vec<_>>(), ["IN SIGHT", "HEALTH: HEALTHY"]);
        assert_eq!(red[0].0, RED);
        let grey = card_rows(&Entry { slot: FIRST, seen: false, hp: 50, ago: 3 });
        assert_eq!(grey.iter().map(|r| r.1.as_str()).collect::<Vec<_>>(), ["OUT OF SIGHT", "LAST SEEN 3 TURNS", "LAST HEALTH: POOR"]);
        assert_eq!(card_rows(&Entry { slot: FIRST, seen: false, hp: 50, ago: 0 })[1].1, "LAST SEEN THIS TURN");
        assert_eq!(card_rows(&Entry { slot: FIRST, seen: false, hp: 50, ago: 1 })[1].1, "LAST SEEN 1 TURN");
        assert_eq!(grey[0].0, GREY);
        // The mock: socket 4 in view mode 1 -> x 94, y 29; 17 letters, 4 rows -> 78 x 55.
        assert_eq!(card_rect(Place::corner(48), 4, 4, 17), (94, 29, 78, 55));
        // Insert #14955: the strip row's card under the strip (y 15); socket 7 at x 207 -> card moved left to end at 271.
        assert_eq!(card_rect(Place::STRIP, 0, 3, 15), (129, 15, 70, 45));
        assert_eq!(card_rect(Place::STRIP, 7, 4, 17), (272 - 78, 15, 78, 55));
        // Insert #15176: the rows carry data only; no row names a key or a click.
        for e in [Entry { slot: FIRST, seen: true, hp: 67, ago: 0 }, Entry { slot: FIRST, seen: false, hp: 50, ago: 3 }] {
            for (_, t) in card_rows(&e) {
                assert!(!["CLICK", "ENTER", "KEY", "PRESS", "SHIFT"].iter().any(|w| t.contains(w)), "hint row {t}");
            }
        }
        // The grey card (4 rows with the title) still ends at or left of x 271 on the strip row (socket 7).
        let (x, _, w, _) = card_rect(Place::STRIP, 7, 3, "LAST HEALTH: POOR".len());
        assert!(x + w <= 272, "card past x 271");
        // Insert #15187: the card of the last strip socket (8) stays inside the map view too.
        let (x, _, w, _) = card_rect(Place::STRIP, STRIP_MAX - 1, 3, "LAST HEALTH: POOR".len());
        assert!(x >= 0 && x + w <= 272, "socket 9 card off the view");
    }

    /// Insert #15187: 12 entries -> 9 sockets in the strip (x 130..226), nothing at x >= 227 or on MENU; socket_at
    /// finds no entry past 9; the Enter frame and the card of entry 10 draw nothing; the map-corner row shows all 12.
    #[test]
    fn strip_row_limit() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe) = (root.join("rom/JA1.gog"), root.join("build/game113b/JA.EXE"));
        if !iso.exists() || !exe.exists() {
            return;
        }
        let (iso, exe) = (iso.to_str().unwrap(), exe.to_str().unwrap());
        let d = crate::panel::panel_data(iso, exe).unwrap();
        let c = crate::common(iso).unwrap();
        let mut t0 = [0u8; 256];
        macro_rules! painter {
            ($b:expr) => { Painter { d: &d, buf: $b, table0: &mut t0, table29: crate::panel::table29(&c) } };
        }
        let mk = |k: usize| Entry { slot: FIRST + k, seen: k % 2 == 0, hp: 50, ago: 0 };
        let v: Vec<Entry> = (0..12).map(mk).collect();
        let (w, h) = (320usize, 200usize);
        let mut buf = vec![0u8; w * h];
        let mut p = painter!(&mut buf);
        draw(&mut p, &v, Place::STRIP);
        let lit = |b: &[u8], x0: usize, x1: usize| (2..11).any(|y| (x0..x1).any(|x| b[y * w + x] != 0));
        assert!(lit(&buf, 218, 227), "socket 9 not drawn");
        assert!(!lit(&buf, 227, 320), "a socket past 9 drawn");
        assert_eq!(Place::STRIP.socket_x(STRIP_MAX - 1) + 8, 226);
        assert_eq!(socket_at(&v, Place::STRIP, Place::STRIP.socket_x(8), 5), Some(v[8]));
        assert_eq!(socket_at(&v, Place::STRIP, Place::STRIP.socket_x(9), 5), None);
        assert_eq!(socket_at(&v, Place::STRIP, Place::STRIP.socket_x(10), 5), None);
        let mut buf2 = vec![0u8; w * h];
        let mut p2 = painter!(&mut buf2);
        draw_show_frame(&mut p2, 9, Place::STRIP);
        draw_card(&mut p2, &v[9], 9, Place::STRIP);
        assert!(buf2.iter().all(|&c| c == 0), "frame or card for a socket past 9");
        let mut buf3 = vec![0u8; w * h];
        let mut p3 = painter!(&mut buf3);
        draw(&mut p3, &v, Place::corner(48));
        let x11 = Place::corner(48).socket_x(11) as usize;
        assert!((17..26).any(|y| (x11..x11 + 9).any(|x| buf3[y * w + x] != 0)), "corner row lost socket 12");
    }

    #[test]
    fn socket_hit_and_target_tile() {
        let (mut s, _) = world();
        let r = |e: usize| (FIRST + e) * REC;
        s[r(2) + 0x114..r(2) + 0x116].copy_from_slice(&1537i16.to_le_bytes());
        s[r(2) + 0x108..r(2) + 0x10A].copy_from_slice(&700i16.to_le_bytes());
        s[r(5) + 0x114..r(5) + 0x116].copy_from_slice(&60i16.to_le_bytes());
        s[r(5) + 0x108..r(5) + 0x10A].copy_from_slice(&1200i16.to_le_bytes());
        let v = [Entry { slot: FIRST + 2, seen: true, hp: 90, ago: 0 }, Entry { slot: FIRST + 5, seen: false, hp: 50, ago: 0 }];
        // Mode 1 view left 48: sockets at x 51..59 and 62..70, y 17..25; the 2 pixel gap and other rows hit nothing.
        assert_eq!(socket_at(&v, Place::corner(48), 51, 17), Some(v[0]));
        assert_eq!(socket_at(&v, Place::corner(48), 59, 25), Some(v[0]));
        assert_eq!(socket_at(&v, Place::corner(48), 60, 20), None);
        assert_eq!(socket_at(&v, Place::corner(48), 62, 20), Some(v[1]));
        assert_eq!(socket_at(&v, Place::corner(48), 70, 20), Some(v[1]));
        assert_eq!(socket_at(&v, Place::corner(48), 73, 20), None);
        assert_eq!(socket_at(&v, Place::corner(48), 55, 16), None);
        assert_eq!(socket_at(&v, Place::corner(48), 55, 26), None);
        assert_eq!(socket_at(&v, Place::corner(0), 3, 17), Some(v[0]));
        // Insert #14955 + #15187: the strip row, sockets at x 130..138 and 141..149, y 2..10.
        assert_eq!(socket_at(&v, Place::STRIP, 130, 2), Some(v[0]));
        assert_eq!(socket_at(&v, Place::STRIP, 125, 2), None);
        assert_eq!(socket_at(&v, Place::STRIP, 138, 10), Some(v[0]));
        assert_eq!(socket_at(&v, Place::STRIP, 139, 5), None);
        assert_eq!(socket_at(&v, Place::STRIP, 141, 5), Some(v[1]));
        assert_eq!(socket_at(&v, Place::STRIP, 135, 11), None);
        assert_eq!(socket_at(&v, Place::STRIP, 135, 1), None);
        assert_eq!(socket_at(&v, Place::STRIP, 51, 17), None);
        // Red: where it is now; grey: the last known tile.
        assert_eq!((target_tile(&v[0], &s), target_tile(&v[1], &s)), (1537, 1200));
    }

    #[test]
    fn fill_rows_per_hp_and_grey_uses_last_hp() {
        assert_eq!([0, 14, 15, 44, 45, 89, 90, 100, 127].map(fill_rows), [1, 1, 2, 3, 4, 6, 7, 7, 7]);
        // Bust bottom row always filled, top row (head) only at level 6.
        let g = socket(&Entry { slot: FIRST, seen: true, hp: 0, ago: 0 });
        assert_eq!(g[7][1], RED);
        assert_eq!(g[1][4], RED_D);
        let g = socket(&Entry { slot: FIRST, seen: false, hp: 95, ago: 0 });
        assert_eq!((g[1][4], g[7][1]), (GREY, GREY));
        // The grey socket shows the last hp seen, not the current one.
        let (mut s, mut k) = world();
        let mut t = Track::default();
        k[FIRST] = 1;
        t.update(&s, &k, 1, 1, true);
        k[FIRST] = 2;
        set_hp(&mut s, 0, 10);
        t.update(&s, &k, 1, 1, true);
        let e = t.entries(&s)[0];
        assert_eq!((e.seen, e.hp, fill_rows(e.hp)), (false, 90, 7));
        // Frame and fill = the merc-marks socket.
        let g = socket(&e);
        assert_eq!((g[0][0], g[8][8], g[1][1]), (2, 42, 84));
    }

    /// Insert #14410 todo 2: Enter's enemy = NextEnemy's choice (from the one after focus_last, wrapping; in play, in
    /// the sector, seen by the side and by the selected merc when sees_slot is that merc; sees_slot 0x40: any).
    #[test]
    fn enter_pick_follows_next_enemy() {
        let (mut s, _) = world();
        for e in 0..COUNT {
            s[(FIRST + e) * REC + 0x17A] = (FIRST + e) as u8;
        }
        s[2 * REC + 0x17A] = 2;
        for k in [0x29usize, 0x2C] {
            s[k * REC + 0x9C] = 1;
            s[2 * REC + 0x112 + k] = 1;
        }
        assert_eq!(enter_pick(&s, 2, 0x28, 0, 2), Some(0x29));
        assert_eq!(enter_pick(&s, 2, 0x29, 0, 2), Some(0x2C));
        assert_eq!(enter_pick(&s, 2, 0x2C, 0, 2), Some(0x29), "wraps past 0x2F");
        assert_eq!(enter_pick(&s, 2, 0x2F, 0, 2), Some(0x29));
        s[2 * REC + 0x112 + 0x29] = 0;
        assert_eq!(enter_pick(&s, 2, 0x2C, 0, 2), Some(0x2C), "only 0x2C is seen by the merc");
        assert_eq!(enter_pick(&s, 2, 0x2C, 0, 0x40), Some(0x29), "sees_slot 0x40: any merc");
        assert_eq!(enter_pick(&s, 2, 0x2C, 0, 5), None, "sees_slot another merc");
        s[0x2C * REC + 0x138] = 0;
        assert_eq!(enter_pick(&s, 2, 0x28, 0, 2), None, "No enemies visible!");
        s[0x2D * REC + 0x9C] = 0;
        s[2 * REC + 0x112 + 0x2D] = 1;
        assert_eq!(enter_pick(&s, 2, 0x28, 1, 2), Some(0x2D), "follow_all counts an unseen enemy");
    }

    #[test]
    fn next_grey_steps_through_grey_sockets() {
        let e = |slot, seen| Entry { slot, seen, hp: 50, ago: 0 };
        let rows = [e(0x29, true), e(0x2A, false), e(0x2C, false), e(0x2E, false)];
        assert_eq!(next_grey(&rows, None), Some(1));
        assert_eq!(next_grey(&rows, Some(0x2A)), Some(2));
        assert_eq!(next_grey(&rows, Some(0x2E)), Some(1), "wraps");
        assert_eq!(next_grey(&rows, Some(0x2B)), Some(1), "an enemy no longer in the row: from the start");
        assert_eq!(next_grey(&rows[..1], None), None, "no grey socket");
        assert_eq!(next_grey(&[], Some(0x29)), None);
    }
}
