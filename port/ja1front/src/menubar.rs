//! #97 mod `menu_bar` (Insert #14949 look B, mocks B1 / B2 on #97; port mod, not in the original, default off): the top
//! strip keeps DONE (x 49) and INV (now x 86) and puts one MENU face at x 234 (the ABORT place). MENU opens a list of
//! faces under it: MAP, TRAV, OPT, HELP, MODS, a seam, ABORT. Builder of the mock: ~/scratch/ja1-menumock/build.py.
//!
//! The 1.13b strip drawing (strips::draw_strips, invdraw step 4, strips::button_face) and its six-button tables stay as
//! they are (strips_diff, stripbuttons_diff and mappanel_diff read them). With the mod on, `strip_overlay` paints over
//! their result on each frame that shows rows 0..13: it moves the INV face (with its pressed or grey look) to x 86,
//! fills x 123..233 with the strip stone and turns the ABORT face into MENU. The hit test `button_at` gives only the
//! three faces, so the old TRAV / MAP / OPT / ABORT places take no click.
//!
//! The list is a blocking popup (as the TRAV popup): no game tick runs while it shows. Items act on the release inside
//! their face; a press outside the list, a right press, Esc, another key or a press on MENU closes it with no action.

use crate::invdraw::InvData;
use crate::panel::{archive_member, pcx, Painter};

/// The `menu_bar` setting (JA1_MENU_BAR = 1, ja1.cfg menu_bar; default off; not live: the setup screen sets it).
pub fn on() -> bool {
    // Insert #15947 part 3: the cached value index (one atomic load; was an environment read per call)
    crate::config::val(crate::config::MENU_BAR) == 1
}

/// The faces of the strip with the mod: (x, 1.13b button index). DONE keeps its place, INV moves to the TRAV place,
/// MENU takes the ABORT place (so 1.13b index 5 = MENU).
pub const FACES: [(i32, usize); 3] = [(49, 0), (86, 2), (234, 5)];
/// The 1.13b button index that MENU uses (the ABORT place).
pub const MENU: usize = 5;
/// Face size (element 0x78) and the old INV place.
const FACE_W: i32 = 37;
const OLD_INV: i32 = 123;
/// The stone part of the strip with the mod (old INV, MAP and OPT places).
const STONE_X: (i32, i32) = (123, 233);
/// TSTRIP.PCC columns of clean stone (x 272..284, between the last face and the time meter box).
const STONE_SRC: i32 = 272;
const STONE_W: i32 = 13;
/// The stone tiles start at x 49 (the mock), every second tile mirrored (a plain repeat shows a seam).
const STONE_X0: i32 = 49;

/// The face under screen pixel (x, y) with the mod: its 1.13b button index (0 DONE, 2 INV, 5 MENU), mouse area
/// x .. x + 36, y 1..12 as strips::button_at.
pub fn button_at(x: i32, y: i32) -> Option<usize> {
    FACES.iter().find(|&&(fx, _)| fx <= x && x <= fx + FACE_W - 1 && (1..=12).contains(&y)).map(|&(_, i)| i)
}

/// The strip button under (x, y) for the window: the mod's three faces when it is on, else the six 1.13b buttons.
pub fn strip_button_at(x: i32, y: i32) -> Option<usize> {
    if on() { button_at(x, y) } else { crate::strips::button_at(x, y) }
}

/// The 13 x 14 stone columns of TSTRIP.PCC (row-major); empty when the picture is missing.
fn stone(d: &InvData) -> Vec<u8> {
    let Ok(m) = archive_member(&d.main, "TSTRIP.PCC") else { return vec![] };
    let Ok((w, h, px)) = pcx(&m) else { return vec![] };
    if w < (STONE_SRC + STONE_W) as usize || h < 14 {
        return vec![];
    }
    (0..14).flat_map(|y| (0..STONE_W).map(move |x| (y, x))).map(|(y, x)| px[y * w + (STONE_SRC + x) as usize]).collect()
}

/// The stone column for screen x: the tile column, every second tile mirrored.
fn stone_col(x: i32) -> i32 {
    let k = (x - STONE_X0).rem_euclid(2 * STONE_W);
    if k < STONE_W { k } else { 2 * STONE_W - 1 - k }
}

/// The stone at screen (x, y) of the strip (rows 0..13), or of a plate (`plate`: only the mottled rows 2..12, so
/// the strip's light row 0 and dark row 13 do not repeat; y counted from `y0`).
fn stone_px(st: &[u8], x: i32, y: i32, y0: i32, plate: bool) -> u8 {
    if st.len() < (14 * STONE_W) as usize {
        return 11;
    }
    let sy = if plate { 2 + (y - y0).rem_euclid(11) } else { y.rem_euclid(14) };
    st[(sy * STONE_W + stone_col(x)) as usize]
}

/// Face 0x78 (or pressed 0x79) at (x, y) with `label` (font 1; pressed: one pixel left and up, fg 0x2B, shadow 2;
/// `lit`: white 0xFF with shadow 8 as the TRAV popup's lit word).
fn face(p: &mut Painter, x: i32, y: i32, label: &[u8], pressed: bool, lit: bool) {
    let d = pressed as i32;
    p.element(if pressed { 0x79 } else { 0x78 }, x, y, None);
    let (fg, sh) = if lit { (0xFF, 8) } else { (0x2A + d as u8, 3 - d as u8) };
    p.text(label, x + 19 - d, y + 3 - d, true, fg, sh, 1);
}

/// The strip with the mod over the 1.13b strip already in `p.buf` (rows 0..13): INV face (as drawn: up, pressed or
/// grey) to x 86, stone at x 123..233, MENU at x 234 (pressed while held or while its list is open; grey with the
/// enemy-turn shade, the one shade that reaches the ABORT place).
pub fn strip_overlay(p: &mut Painter, d: &InvData, menu_grey: bool, menu_pressed: bool) {
    let inv: Vec<u8> = (0..14).flat_map(|y| (0..FACE_W).map(move |c| (y, c)))
        .map(|(y, c)| p.get(OLD_INV + c, y).unwrap_or(0)).collect();
    for y in 0..14 {
        for c in 0..FACE_W {
            p.put(FACES[1].0 + c, y, inv[(y * FACE_W + c) as usize]);
        }
    }
    let shadow: Vec<u8> = (SHADOW_Y.0..=SHADOW_Y.1).map(|y| p.get(MENU_SHADOW_X, y).unwrap_or(0)).collect();
    let st = stone(d);
    for y in 0..14 {
        for x in STONE_X.0..=STONE_X.1 {
            p.put(x, y, stone_px(&st, x, y, 0, false));
        }
    }
    // Insert #15187 item 1: INV gets MENU's right shadow (the 1.13b strip column x 271, rows 2..12) at x 123.
    for (k, y) in (SHADOW_Y.0..=SHADOW_Y.1).enumerate() {
        p.put(OLD_INV, y, shadow[k]);
    }
    well(p);
    face(p, FACES[2].0, 1, b"menu", menu_pressed, false);
    if menu_grey {
        crate::invdraw::button_shade(p, MENU);
    }
}

/// MENU's shadow column (the 1.13b strip at x 271, rows 2..12), copied to the right of INV (Insert #15187).
const MENU_SHADOW_X: i32 = 271;
const SHADOW_Y: (i32, i32) = (2, 12);
/// Insert #15187 item 2 (mock B on #97 c15184): the recessed well between INV and MENU, x 125..232, y 1..12.
pub const WELL: (i32, i32, i32, i32) = (125, 1, 232, 12);
/// The well's dark edge (top row, left column, top-right corner): palette entry 2 = (36, 12, 0) in TILE0.PAL, the
/// face element's dark edge; its light edge (bottom row, right column): entry 41 = (215, 186, 150). Same entries in
/// every TILE?.PAL (the colours differ a little per tileset).
const WELL_DARK: u8 = 2;
const WELL_LIGHT: u8 = 41;
/// The floor: each stone entry one shade darker (TILE0.PAL: 45 (134,109,73) -> 46 (121,97,69), 46 -> 47 (93,73,40),
/// 182 (146,117,77) -> 46); other entries stay.
pub fn well_shade(c: u8) -> u8 {
    match c {
        45 | 182 => 46,
        46 => 47,
        c => c,
    }
}

/// The well over the stone (drawn every frame with `menu_bar` on, also with `enemy_row` off).
fn well(p: &mut Painter) {
    let (x0, y0, x1, y1) = WELL;
    for y in y0 + 1..y1 {
        for x in x0 + 1..x1 {
            let c = p.get(x, y).unwrap_or(0);
            p.put(x, y, well_shade(c));
        }
    }
    for x in x0..=x1 {
        p.put(x, y1, WELL_LIGHT);
    }
    for y in y0..=y1 {
        p.put(x1, y, WELL_LIGHT);
    }
    for x in x0..=x1 {
        p.put(x, y0, WELL_DARK);
    }
    for y in y0..=y1 {
        p.put(x0, y, WELL_DARK);
    }
}

/// The list items, top down (`None` = the 3-pixel seam before ABORT).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Map,
    Trav,
    Opt,
    Help,
    Mods,
    Abort,
}

pub const ITEMS: [Item; 6] = [Item::Map, Item::Trav, Item::Opt, Item::Help, Item::Mods, Item::Abort];

impl Item {
    pub fn label(self) -> &'static [u8] {
        match self {
            Item::Map => b"map",
            Item::Trav => b"trav",
            Item::Opt => b"opt",
            Item::Help => b"help",
            Item::Mods => b"mods",
            Item::Abort => b"abort",
        }
    }
    pub fn name(self) -> &'static str {
        std::str::from_utf8(self.label()).unwrap_or("?")
    }
}

/// The plate: (x, y, w, h). The mock puts the faces at MENU's x less the part past the map view's right edge (x 271).
pub const PLATE: (i32, i32, i32, i32) = (FACE_X - 3, 13, FACE_W + 6, 5 * 12 + 3 + 12 + 5);
/// The x of the list faces: MENU x 234, moved left so the plate (face x - 3 .. face x + 39) ends at x 271.
pub const FACE_X: i32 = 234 - ((234 - 3 + FACE_W + 6) - 272);
/// Plate outline (palette 1 = (12, 12, 12), the retail checker colour).
const OUTLINE: u8 = 1;

/// The y of item k's face.
pub fn item_y(k: usize) -> i32 {
    PLATE.1 + 2 + 12 * k as i32 + if k >= 5 { 3 } else { 0 }
}

/// The item whose face holds (x, y).
pub fn item_at(x: i32, y: i32) -> Option<usize> {
    if !(FACE_X..FACE_X + FACE_W).contains(&x) {
        return None;
    }
    (0..ITEMS.len()).find(|&k| (item_y(k)..item_y(k) + 12).contains(&y))
}

/// True when (x, y) is on the plate.
pub fn on_plate(x: i32, y: i32) -> bool {
    (PLATE.0..PLATE.0 + PLATE.2).contains(&x) && (PLATE.1..PLATE.1 + PLATE.3).contains(&y)
}

/// The list over the frame in `p.buf` (the strip with MENU pressed is the caller's): the plate (stone, outline,
/// light / dark bevel from face 0x78's own top-left and bottom-right pixels), the faces, `lit` white, `grey` items
/// with the strip's shade.
pub fn draw_list(p: &mut Painter, d: &InvData, lit: Option<usize>, grey: &[bool; 6]) {
    let st = stone(d);
    let (px, py, pw, ph) = PLATE;
    let (sx, sy, ew, eh) = crate::panel::element(0x78);
    let (light, dark) = (p.sheet(sx, sy), p.sheet(sx + ew - 1, sy + eh - 1));
    for y in py..py + ph {
        for x in px..px + pw {
            let edge = x == px || x == px + pw - 1 || y == py || y == py + ph - 1;
            let v = if edge {
                OUTLINE
            } else if y == py + 1 || x == px + 1 {
                if x == px + pw - 2 || y == py + ph - 2 { dark } else { light }
            } else if y == py + ph - 2 || x == px + pw - 2 {
                dark
            } else {
                stone_px(&st, x, y, py, true)
            };
            p.put(x, y, v);
        }
    }
    for (k, it) in ITEMS.iter().enumerate() {
        let y = item_y(k);
        face(p, FACE_X, y, it.label(), false, lit == Some(k) && !grey[k]);
        if grey[k] {
            crate::invdraw::shade_at(p, FACE_X, y);
        }
    }
}

/// One poll's result of the list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Step {
    pub lit: Option<usize>,
    pub redraw: bool,
    pub done: bool,
    pub pick: Option<Item>,
}

/// The list's loop state: `grey` items take no click and do not light.
#[derive(Clone, Debug)]
pub struct List {
    pub grey: [bool; 6],
    lit: Option<usize>,
    /// The item pressed (left button down on its face), None = no press in the list.
    down: Option<usize>,
    /// The left button state of the last poll (the press that opened the list ended before the list opens).
    left: bool,
    first: bool,
}

/// Key codes the list reads (SDL key codes: lower-case ASCII, Esc 27, F10 0x40000043).
pub const KEY_ESC: i32 = 27;
pub const KEY_F10: i32 = 0x4000_0043;

impl List {
    pub fn new(grey: [bool; 6]) -> List {
        List { grey, lit: None, down: None, left: false, first: true }
    }

    /// One poll: mouse (mx, my), buttons (bit 0 left, bit 1 right), at most one key.
    pub fn poll(&mut self, mx: i32, my: i32, buttons: u8, key: Option<i32>) -> Step {
        let mut s = Step { redraw: self.first, ..Step::default() };
        self.first = false;
        let over = item_at(mx, my).filter(|&k| !self.grey[k]);
        if over != self.lit {
            self.lit = over;
            s.redraw = true;
        }
        s.lit = self.lit;
        if let Some(k) = key {
            s.done = true;
            let want = match k {
                0x6D => Some(Item::Map),
                0x74 => Some(Item::Trav),
                KEY_F10 => Some(Item::Opt),
                0x68 => Some(Item::Help),
                0x61 => Some(Item::Abort),
                _ => None,
            };
            s.pick = want.filter(|it| !self.grey[ITEMS.iter().position(|x| x == it).unwrap_or(0)]);
            return s;
        }
        let left = buttons & 1 != 0;
        if buttons & 2 != 0 {
            s.done = true;
            return s;
        }
        if left && !self.left {
            // A press: on a live face = held; on the plate (seam, grey face, edge) = nothing; elsewhere (MENU too) = close.
            if let Some(k) = over {
                self.down = Some(k);
            } else if !on_plate(mx, my) {
                s.done = true;
            }
        } else if !left && self.left {
            if let (Some(k), true) = (self.down.take(), over.is_some()) {
                if over == Some(k) {
                    s.done = true;
                    s.pick = Some(ITEMS[k]);
                }
            }
        }
        self.left = left;
        s
    }
}

/// The corner of the TRAV popup picked from the list: centred under MENU, inside the map view (right edge x 271), at
/// the y of the 1.13b TRAV button's popup.
pub fn trav_corner() -> (i32, i32) {
    let w = crate::panel::element(0x28).2;
    let (_, y0) = crate::strips::trav_button_corner();
    ((FACES[2].0 + FACE_W / 2 - w / 2).min(272 - w), y0)
}

/// The grey items of the list: TRAV when the TRAV button would not react (no selected merc in play, 1.13b
/// strips::button_action) or under the squad-lost shade (it greys TRAV in 1.13b); HELP and MODS when the help card is
/// off; Insert #15806 part 3: MODS stays live with the help card off while `helpcard::mods_alone` (the MODS page alone).
pub fn grey_items(trav_live: bool, lost_shade: bool, help_card: bool, mods_alone: bool) -> [bool; 6] {
    [false, !trav_live || lost_shade, false, !help_card, !help_card && !mods_alone, false]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Insert #14949 todo 3: the mod's hit test gives DONE, INV and MENU at their new x only; each old TRAV / INV /
    /// MAP / OPT rectangle (and the old ABORT label part) is dead or is the new face that sits there.
    #[test]
    fn hit_test_has_three_faces() {
        assert_eq!([button_at(49, 1), button_at(85, 12), button_at(86, 6), button_at(122, 6), button_at(234, 6), button_at(270, 12)],
                   [Some(0), Some(0), Some(2), Some(2), Some(5), Some(5)]);
        // old INV (123..159), MAP (160..196), OPT (197..233): dead
        for x in [123, 140, 159, 160, 180, 196, 197, 215, 233] {
            for y in [1, 6, 12] {
                assert_eq!(button_at(x, y), None, "old place {x},{y}");
            }
        }
        // rows 0 and 13, and past the last face
        assert_eq!([button_at(100, 0), button_at(100, 13), button_at(271, 6), button_at(48, 6)], [None; 4]);
        // the 1.13b table is unchanged: six buttons
        assert_eq!([crate::strips::button_at(140, 6), crate::strips::button_at(180, 6), crate::strips::button_at(215, 6)],
                   [Some(2), Some(3), Some(4)]);
    }

    #[test]
    fn plate_stays_in_the_map_view() {
        assert_eq!(FACE_X, 232);
        assert_eq!(PLATE.0 + PLATE.2 - 1, 271);
        assert_eq!((item_y(0), item_y(4), item_y(5)), (15, 63, 78));
        assert_eq!(PLATE.1 + PLATE.3 - 1, item_y(5) + 12 + 2);
        assert_eq!([item_at(232, 15), item_at(268, 26), item_at(250, 75), item_at(250, 78), item_at(231, 20), item_at(269, 20)],
                   [Some(0), Some(0), None, Some(5), None, None]);
    }

    /// Plate edges (the press rule: a press on the plate keeps the list), the first poll's redraw, the TRAV popup corner
    /// (element 0x28 is 57 wide: centred under MENU it would reach x 280, so it stops at the map view edge x 271).
    #[test]
    fn plate_edges_first_redraw_and_trav_corner() {
        assert_eq!([on_plate(229, 20), on_plate(271, 20), on_plate(272, 20), on_plate(228, 20)], [true, true, false, false]);
        assert_eq!([on_plate(250, 13), on_plate(250, 92), on_plate(250, 93), on_plate(250, 12)], [true, true, false, false]);
        let mut l = List::new([false; 6]);
        assert!(l.poll(100, 100, 0, None).redraw, "the first poll draws the list");
        let s = l.poll(100, 100, 0, None);
        assert!(!s.redraw && !s.done, "no change, no redraw; the mouse off the plate with no press keeps the list");
        // a held press on MAP picks nothing until the release
        let y = item_y(0) + 5;
        let mut l = List::new([false; 6]);
        for _ in 0..3 {
            let s = l.poll(250, y, 1, None);
            assert!(!s.done && s.pick.is_none(), "a held press picks nothing");
        }
        assert_eq!(l.poll(250, y, 0, None).pick, Some(Item::Map));
        assert_eq!(crate::panel::element(0x28).2, 57);
        assert_eq!(trav_corner(), (272 - 57, crate::strips::trav_button_corner().1));
        assert!(FACES[2].0 + FACE_W / 2 - 57 / 2 > 272 - 57, "the clamp is the rule that applies");
    }

    #[test]
    fn inv_shadow_and_well() {
        // Insert #15187: INV's shadow = the strip column x 271 (rows 2..12); the well's edges; the floor one shade down.
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe) = (root.join("rom/JA1.gog"), root.join("build/game113b/JA.EXE"));
        if !iso.exists() || !exe.exists() {
            return;
        }
        let (iso, exe) = (iso.to_str().unwrap(), exe.to_str().unwrap());
        let d = crate::panel::panel_data(iso, exe).unwrap();
        let id = crate::invdraw::inv_data(iso, exe).unwrap();
        let c = crate::common(iso).unwrap();
        let mut t0 = [0u8; 256];
        let mut buf = vec![0u8; 320 * 200];
        for y in 0..14 {
            buf[y * 320 + 271] = 100 + y as u8;
        }
        let mut p = Painter { d: &d, buf: &mut buf, table0: &mut t0, table29: crate::panel::table29(&c) };
        strip_overlay(&mut p, &id, false, false);
        let at = |x: usize, y: usize| buf[y * 320 + x];
        for y in 2..=12 {
            assert_eq!(at(123, y), 100 + y as u8, "INV shadow row {y}");
        }
        assert_eq!((at(123, 1), at(123, 13)), (stone_px(&stone(&id), 123, 1, 0, false), stone_px(&stone(&id), 123, 13, 0, false)));
        assert_eq!([at(125, 6), at(180, 1), at(232, 1), at(125, 1)], [WELL_DARK; 4], "dark edge");
        assert_eq!([at(180, 12), at(232, 6), at(232, 12)], [WELL_LIGHT; 3], "light edge");
        let st = stone(&id);
        for (x, y) in [(126, 2), (150, 6), (231, 11)] {
            assert_eq!(at(x, y), well_shade(stone_px(&st, x as i32, y as i32, 0, false)), "floor ({x},{y})");
        }
        assert!((126..232).any(|x| (2..12).any(|y| at(x, y) != stone_px(&st, x as i32, y as i32, 0, false))), "floor not darker");
        // x 124 and x 233 stay plain stone (the gaps to the INV shadow and to MENU).
        assert_eq!(at(124, 6), stone_px(&st, 124, 6, 0, false));
        assert_eq!(at(233, 6), stone_px(&st, 233, 6, 0, false));
        assert_eq!((well_shade(45), well_shade(46), well_shade(182), well_shade(47), well_shade(9)), (46, 47, 46, 47, 9));
    }

    #[test]
    fn stone_tiles_mirror() {
        assert_eq!([stone_col(49), stone_col(61), stone_col(62), stone_col(74), stone_col(75)], [0, 12, 12, 0, 0]);
    }

    fn run(l: &mut List, polls: &[(i32, i32, u8, Option<i32>)]) -> Step {
        let mut s = Step::default();
        for &(x, y, b, k) in polls {
            s = l.poll(x, y, b, k);
            if s.done {
                return s;
            }
        }
        s
    }

    /// Insert #14949 todo 5: release inside the pressed face picks; outside press, right press, MENU press, Esc,
    /// other keys (Escape, Enter, Space too) close with no pick; keys M T F10 H A pick; grey items take no click and no key.
    #[test]
    fn list_picks_and_closes() {
        let g = [false; 6];
        let at = |k: usize| (250, item_y(k) + 5);
        let (mx, my) = at(0);
        let s = run(&mut List::new(g), &[(mx, my, 0, None), (mx, my, 1, None), (mx, my, 0, None)]);
        assert_eq!((s.done, s.pick, s.lit), (true, Some(Item::Map), Some(0)));
        let (ax, ay) = at(5);
        assert_eq!(run(&mut List::new(g), &[(ax, ay, 1, None), (ax, ay, 0, None)]).pick, Some(Item::Abort));
        // press on MAP, release on OPT: nothing, still open
        let s = run(&mut List::new(g), &[(mx, my, 1, None), (at(2).0, at(2).1, 0, None)]);
        assert!(!s.done && s.pick.is_none());
        // press on the seam: nothing; outside: close
        assert!(!run(&mut List::new(g), &[(250, 76, 1, None), (250, 76, 0, None)]).done);
        let s = run(&mut List::new(g), &[(100, 100, 1, None)]);
        assert_eq!((s.done, s.pick), (true, None));
        let s = run(&mut List::new(g), &[(250, 6, 1, None)]);
        assert_eq!((s.done, s.pick), (true, None), "a press on MENU closes");
        assert_eq!(run(&mut List::new(g), &[(mx, my, 2, None)]).pick, None);
        for (k, want) in [(0x6D, Some(Item::Map)), (0x74, Some(Item::Trav)), (KEY_F10, Some(Item::Opt)), (0x68, Some(Item::Help)),
                          (0x61, Some(Item::Abort)), (KEY_ESC, None), (0x7A, None),
                          (0x0D, None), (0x20, None)] {
            let s = run(&mut List::new(g), &[(100, 100, 0, Some(k))]);
            assert_eq!((s.done, s.pick), (true, want), "key {k:#x}");
        }
        // grey TRAV: no light, no click, no key
        let gt = grey_items(false, false, true, false);
        let (tx, ty) = at(1);
        let s = run(&mut List::new(gt), &[(tx, ty, 0, None), (tx, ty, 1, None), (tx, ty, 0, None)]);
        assert_eq!((s.done, s.lit), (false, None));
        assert_eq!(run(&mut List::new(gt), &[(0, 0, 0, Some(0x74))]).pick, None);
        assert_eq!(grey_items(true, true, true, false), [false, true, false, false, false, false]);
        assert_eq!(grey_items(true, false, false, false), [false, false, false, true, true, false]);
        // Insert #15806 part 3: help card off, a MODS-only parent on: MODS live, HELP grey
        assert_eq!(grey_items(true, false, false, true), [false, false, false, true, false, false]);
    }
}
