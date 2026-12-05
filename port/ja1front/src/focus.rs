//! Host op 99 focus (slot, flag): the view goes to a soldier (world_load.md section 8 "Focus").
use crate::host::Ja1World;
use std::cell::RefCell;

/// One view slide of step 3 (world_load.md section 8 "Focus", "The slide in time"): the view went from `from` toward
/// `target` in `steps` steps (it ends on the target only when 16 / 14 pixel steps reach it). The window shows the
/// steps after the pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slide {
    pub from: (i32, i32),
    pub target: (i32, i32),
    pub steps: u32,
    /// The tile that the slide brings into the view (-1: none known). Plan D part 4 (#98 Insert #15658, B15): the
    /// ui_revamp canvas centres the shown view on it in the same slide.
    pub tile: i32,
}

// One list per thread: only the game thread makes and takes slides (each unit test has its own list).
std::thread_local! {
    static SLIDES: RefCell<Vec<Slide>> = const { RefCell::new(Vec::new()) };
}

/// The number of slides that wait for the window.
pub fn slide_count() -> usize {
    SLIDES.with(|l| l.borrow().len())
}

/// The last waiting slide, when the list is longer than `n`.
pub fn last_slide(n: usize) -> Option<Slide> {
    SLIDES.with(|l| {
        let l = l.borrow();
        if l.len() > n { l.last().copied() } else { None }
    })
}

/// Puts a held slide back in the list.
pub fn push_slide(s: Slide) {
    SLIDES.with(|l| l.borrow_mut().push(s));
}

/// Takes out one waiting slide that a balloon holds.
pub fn hold_slide(s: &Slide) {
    SLIDES.with(|l| {
        let mut l = l.borrow_mut();
        if let Some(i) = l.iter().position(|o| o == s) {
            l.remove(i);
        }
    });
}

/// The slides since the last call, in their order.
pub fn take_slides() -> Vec<Slide> {
    SLIDES.with(|l| std::mem::take(&mut *l.borrow_mut()))
}

impl Slide {
    /// Timer ticks that the slide takes: ripple_timer = 20 before the slide, each step waits until ripple_timer
    /// ≤ 0 and then sets it to 50 (10 per tick): 2 ticks for the first step, 5 for each later one.
    pub fn ticks(&self) -> u32 {
        2 + 5 * self.steps.saturating_sub(1)
    }

    /// The view after step i (1 ..= steps).
    pub fn at(&self, i: u32) -> (i32, i32) {
        let (mut x, mut y) = self.from;
        for _ in 0..i {
            if (x, y) == self.target {
                break;
            }
            x += 16 * (self.target.0 - x).signum();
            y += 14 * (self.target.1 - y).signum();
        }
        (x, y)
    }
}

/// The world values that the focus reads and writes.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct View {
    pub view_x: i32,
    pub view_y: i32,
    pub view_w: i32,
    pub view_h: i32,
    pub opt_onscreen: i32,
    pub follow_all: i32,
    pub focus_slot: i32,
    pub shown_slot: i32,
    pub show_timer: i32,
}

/// Step 2: the new view for tile pixel point (x, y).
fn target(v: &View, x: i32, y: i32) -> (i32, i32) {
    target_in(v, x, y, crate::uirevamp::logic_wide())
}

/// `target` with the mod's logic view on (`wide`, Insert #15017 rule 5) or off (1.13b).
fn target_in(v: &View, x: i32, y: i32, wide: bool) -> (i32, i32) {
    let half = crate::uirevamp::centre_half(v.opt_onscreen, v.view_w, wide);
    let nx = x.wrapping_sub(half - 16);
    let mut ny = y.wrapping_sub(v.view_h / 2 - 14);
    while ny % 14 != 0 {
        ny -= 1;
    }
    let mx = 0x380i32.wrapping_sub(v.view_w);
    let my = 0x310i32.wrapping_sub(v.view_h);
    let nx = if nx < 0 { 0 } else if nx > mx { mx } else { nx };
    let ny = if ny < 0 { 0 } else if ny > my { my } else { ny };
    (nx, ny)
}

/// SlideViewToTile? 0x3F578 on tile `t`: with the view mode on (opt_onscreen != 0) and the tile's pixel point on or
/// past a view edge, the view goes to the target in 16 / 14 pixel steps (at most 51). Result: the steps (0: no slide)
/// and the target.
fn slide(v: &mut View, t: i32) -> (u32, (i32, i32)) {
    let mut steps = 0;
    let mut goal = (0, 0);
    let (x, y) = ((t % 56) * 16, (t / 56) * 14);
    let (vx, vy, r, b) = (v.view_x, v.view_y, v.view_x.wrapping_add(v.view_w), v.view_y.wrapping_add(v.view_h));
    if v.opt_onscreen as u8 != 0 && (x <= vx || x >= r || y <= vy || y >= b) {
        let (nx, ny) = target(v, x, y);
        goal = (nx, ny);
        // The library moves the view at once; the window shows the steps after the pass (Slide).
        for _ in 0..51 {
            if (v.view_x, v.view_y) == (nx, ny) {
                break;
            }
            steps += 1;
            if nx > v.view_x {
                v.view_x += 16;
            } else if nx < v.view_x {
                v.view_x -= 16;
            }
            if ny > v.view_y {
                v.view_y += 14;
            } else if ny < v.view_y {
                v.view_y -= 14;
            }
        }
    }
    (steps, goal)
}

/// Steps 1..4 on record `rec` (512 bytes) of soldier `slot`. Result: the number of slide steps (0: no slide) and
/// the slide's target.
pub fn focus(v: &mut View, rec: &[u8], slot: u8, flag: i32) -> (u32, (i32, i32)) {
    let mut steps = 0;
    let mut goal = (0, 0);
    let fs = v.focus_slot as u8;
    if rec[0x182] == 0 || rec[0x183] == 0 || rec[0x138] == 0 || (rec[0x9C] as i8 <= 0 && v.follow_all as u8 == 0) {
        if slot == fs {
            v.focus_slot = 0x40;
        }
        return (0, goal);
    }
    let t = i16::from_le_bytes([rec[0x114], rec[0x115]]) as i32;
    let (x, y) = ((t % 56) * 16, (t / 56) * 14);
    let on = v.opt_onscreen as u8;
    let (vx, vy, r, b) = (v.view_x, v.view_y, v.view_x.wrapping_add(v.view_w), v.view_y.wrapping_add(v.view_h));
    if slot == fs && on != 0 {
        (steps, goal) = slide(v, t);
    } else if on != 0 && (x < vx || x >= r || y < vy || y >= b) {
        (v.view_x, v.view_y) = target(v, x, y);
    }
    v.focus_slot = 0x40;
    if flag == 0 {
        v.shown_slot = slot as i32;
        v.show_timer = 5000;
    }
    (steps, goal)
}

/// Insert #14170 (qol_keys, not in 1.13b): a middle click on a portrait centres the view on the merc (step 2's
/// target), also when the merc is on the view. Nothing for a merc out of play or with the view mode off.
pub fn centre(v: &mut View, rec: &[u8]) -> bool {
    if rec[0x182] == 0 || rec[0x183] == 0 || rec[0x138] == 0 || v.opt_onscreen as u8 == 0 {
        return false;
    }
    let t = i16::from_le_bytes([rec[0x114], rec[0x115]]) as i32;
    (v.view_x, v.view_y) = target(v, (t % 56) * 16, (t / 56) * 14);
    true
}

/// #83 mod enemy_row (Insert #14253 item 4, not in 1.13b): centre the view on tile `t` (step 2's target, as `centre`).
/// Nothing for a tile off the 56 x 56 map or with the view mode off.
pub fn centre_tile(v: &mut View, t: i32) -> bool {
    if !(0..56 * 56).contains(&t) || v.opt_onscreen as u8 == 0 {
        return false;
    }
    (v.view_x, v.view_y) = target(v, (t % 56) * 16, (t / 56) * 14);
    true
}

/// `centre_tile` on the library world.
///
/// # Safety
/// As `focus_world`.
pub unsafe fn centre_tile_world(w: *mut Ja1World, t: i32) -> bool {
    if w.is_null() {
        return false;
    }
    let w = &mut *w;
    let mut v = View { view_x: w.view_x, view_y: w.view_y, view_w: w.view_w, view_h: w.view_h,
                       opt_onscreen: w.opt_onscreen as i32, follow_all: w.follow_all as i32,
                       focus_slot: w.focus_slot as i32, shown_slot: w.shown_slot, show_timer: w.show_timer };
    let done = centre_tile(&mut v, t);
    (w.view_x, w.view_y) = (v.view_x, v.view_y);
    done
}

/// `centre` on the library world for soldier `slot` (< 8).
///
/// # Safety
/// As `focus_world`.
pub unsafe fn centre_world(w: *mut Ja1World, slot: i32) -> bool {
    if w.is_null() || (*w).soldiers.is_null() || !(0..8).contains(&slot) {
        return false;
    }
    let rec = std::slice::from_raw_parts((*w).soldiers.add(slot as usize * 512), 512);
    let w = &mut *w;
    let mut v = View { view_x: w.view_x, view_y: w.view_y, view_w: w.view_w, view_h: w.view_h,
                       opt_onscreen: w.opt_onscreen as i32, follow_all: w.follow_all as i32,
                       focus_slot: w.focus_slot as i32, shown_slot: w.shown_slot, show_timer: w.show_timer };
    let done = centre(&mut v, rec);
    (w.view_x, w.view_y) = (v.view_x, v.view_y);
    done
}

/// Op 99 on the library world: reads the record of `slot` (< 48) and writes the view values back.
///
/// # Safety
/// `w` is a valid world whose soldier buffer (when not null) holds 48 records.
pub unsafe fn focus_world(w: *mut Ja1World, slot: i32, flag: i32) {
    let k = slot as u8;
    if w.is_null() || (*w).soldiers.is_null() || k as usize >= 48 {
        return;
    }
    let rec = std::slice::from_raw_parts((*w).soldiers.add(k as usize * 512), 512);
    let w = &mut *w;
    let mut v = View {
        view_x: w.view_x,
        view_y: w.view_y,
        view_w: w.view_w,
        view_h: w.view_h,
        opt_onscreen: w.opt_onscreen as i32,
        follow_all: w.follow_all as i32,
        focus_slot: w.focus_slot as i32,
        shown_slot: w.shown_slot,
        show_timer: w.show_timer,
    };
    let from = (w.view_x, w.view_y);
    let (steps, target) = focus(&mut v, rec, k, flag);
    if steps > 0 {
        let s = Slide { from, target, steps, tile: i16::from_le_bytes([rec[0x114], rec[0x115]]) as i32 };
        // SlideViewToTile? 0x3F688 saves the place at this point of the pass: a turn change behind it restores this place.
        crate::pointer::mouse_save(crate::pointer::game_place());
        push_slide(s);
    }
    w.view_x = v.view_x;
    w.view_y = v.view_y;
    w.focus_slot = v.focus_slot as u8;
    w.shown_slot = v.shown_slot;
    w.show_timer = v.show_timer;
}

/// Host op 357 slide_view (tile; only fan fix F15, EnemiesTurn? step 6): SlideViewToTile? 0x3F578 on the library world.
///
/// # Safety
/// `w` is a valid world.
pub unsafe fn slide_world(w: *mut Ja1World, tile: i32) {
    if w.is_null() {
        return;
    }
    let w = &mut *w;
    let mut v = View { view_x: w.view_x, view_y: w.view_y, view_w: w.view_w, view_h: w.view_h, opt_onscreen: w.opt_onscreen as i32, ..View::default() };
    let from = (w.view_x, w.view_y);
    let (steps, target) = slide(&mut v, tile);
    if steps > 0 {
        crate::pointer::mouse_save(crate::pointer::game_place());
        push_slide(Slide { from, target, steps, tile });
    }
    w.view_x = v.view_x;
    w.view_y = v.view_y;
}

/// SlideViewToTile? 0x3F578 on a view (x, y, w, h) with `opt_onscreen`: the new view corner and the slide (None: no
/// slide). For the window's check aid (JA1_SLIDE_TEST with a tile, Plan D part 4 B15).
pub fn slide_view(view: (i32, i32, i32, i32), opt_onscreen: i32, tile: i32) -> ((i32, i32), Option<Slide>) {
    let mut v = View { view_x: view.0, view_y: view.1, view_w: view.2, view_h: view.3, opt_onscreen, ..View::default() };
    let (steps, target) = slide(&mut v, tile);
    ((v.view_x, v.view_y), (steps > 0).then_some(Slide { from: (view.0, view.1), target, steps, tile }))
}

/// Test entry for validate/diff/focus_diff.py: `view` = the 9 values of `View` (in / out), `rec` = 512 bytes;
/// `ripple` (unused: the slide sets ripple_timer = 20 first). `slide` (out, 2 + 2 x 51 values): the slide's steps and timer ticks, then
/// the view after each step (x, y).
///
/// # Safety
/// `view` points to 9 int32 values, `rec` to 512 bytes, `slide` to 104 int32 values.
#[no_mangle]
pub unsafe extern "C" fn ja1f_focus(view: *mut View, rec: *const u8, slot: i32, flag: i32, _ripple: i32, slide: *mut i32) {
    if view.is_null() || rec.is_null() || slide.is_null() {
        return;
    }
    let from = ((*view).view_x, (*view).view_y);
    let (steps, target) = focus(&mut *view, std::slice::from_raw_parts(rec, 512), slot as u8, flag);
    let out = std::slice::from_raw_parts_mut(slide, 104);
    out.fill(0);
    if steps > 0 {
        let s = Slide { from, target, steps, tile: -1 };
        out[0] = steps as i32;
        out[1] = s.ticks() as i32;
        for i in 1..=steps.min(51) {
            let (x, y) = s.at(i);
            out[2 * i as usize] = x;
            out[2 * i as usize + 1] = y;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slide_steps_and_ticks() {
        let s = Slide { from: (672, 630), target: (272, 154), steps: 34, tile: -1 };
        assert_eq!(s.at(1), (656, 616));
        assert_eq!(s.at(25), (272, 280));
        assert_eq!(s.at(34), (272, 154));
        assert_eq!(s.ticks(), 2 + 5 * 33);
        // Only x differs: y stays.
        let s = Slide { from: (0, 0), target: (32, 0), steps: 2, tile: -1 };
        assert_eq!(s.at(2), (32, 0));
        assert_eq!(s.at(5), (32, 0));
    }

    fn view(x: i32, y: i32) -> View {
        View { view_x: x, view_y: y, view_w: 320, view_h: 168, opt_onscreen: 1, follow_all: 0, focus_slot: 3,
               shown_slot: 9, show_timer: 7 }
    }

    /// Tile 1705 = column 25, row 30: pixel point (400, 420).
    const T: i32 = 30 * 56 + 25;

    fn rec(tile: i32) -> Vec<u8> {
        let mut r = vec![0u8; 512];
        r[0x182] = 1;
        r[0x183] = 1;
        r[0x138] = 1;
        r[0x9C] = 1;
        r[0x114..0x116].copy_from_slice(&(tile as i16).to_le_bytes());
        r
    }

    /// World_load.md "Focus" step 2: nx = x - (half - 16), half 0x70 (opt_onscreen < 2) or 0xA0; ny = y - (view_h / 2
    /// - 14), down to a multiple of 14 (truncating remainder); clamped to 0 .. 0x380 - view_w / 0x310 - view_h.
    #[test]
    fn focus_target() {
        let mut v = view(0, 0);
        assert_eq!(target(&v, 400, 420), (304, 350));
        assert_eq!(target(&v, 400, 421), (304, 350));
        assert_eq!(target(&v, 400, 433), (304, 350));
        assert_eq!(target(&v, 400, 434), (304, 364));
        assert_eq!(target(&v, 10, 10), (0, 0));
        assert_eq!(target(&v, 880, 770), (576, 616));
        assert_eq!(target(&v, 96, 70), (0, 0));
        v.opt_onscreen = 2;
        assert_eq!(target(&v, 400, 420), (256, 350));
        v.view_w = 300;
        v.view_h = 140;
        assert_eq!(target(&v, 400, 420), (256, 364));
        assert_eq!(target(&v, 880, 770), (596, 644));
    }

    /// Insert #15017 rule 5 step 2: with the mod's logic view, a centre puts the point in the middle of the whole view
    /// (half = view_w / 2), still clamped in the sector; the 1.13b margins stay 0x70 / 0xA0 whatever view_w holds.
    #[test]
    fn centre_half_wide_logic_view() {
        use crate::uirevamp::centre_half;
        assert_eq!(centre_half(1, 224, false), 0x70);
        assert_eq!(centre_half(0, 448, false), 0x70);
        assert_eq!(centre_half(2, 300, false), 0xA0);
        assert_eq!(centre_half(1, 448, true), 224);
        assert_eq!(centre_half(1, 896, true), 448);
        // The 1.13b view of 224 pixels: the same margin both ways.
        assert_eq!(centre_half(1, 224, true), 0x70);
        // A 28 x 24 tile logic view (448 x 336): the point (400, 420) lands at its centre column.
        let mut v = view(0, 0);
        (v.view_w, v.view_h) = (448, 336);
        assert_eq!(target_in(&v, 400, 420, true), (400 - 224 + 16, 266));
        assert_eq!(target_in(&v, 400, 420, false), (400 - 0x70 + 16, 266));
        // Clamped in the sector: 0x380 - 448 = 448 at the right edge.
        assert_eq!(target_in(&v, 880, 770, true), (448, 448));
    }

    /// Step 3, the slide: only with the point on or past a view edge; 16 / 14 pixel steps, at most 51.
    #[test]
    fn focus_slide() {
        let mut v = view(0, 0);
        assert_eq!(slide(&mut v, T), (25, (304, 350)));
        assert_eq!((v.view_x, v.view_y), (304, 350));
        let mut v = view(300, 340); // the point inside
        assert_eq!(slide(&mut v, T), (0, (0, 0)));
        assert_eq!((v.view_x, v.view_y), (300, 340));
        let mut v = view(400, 340); // on the left edge: y swings around 350 for all 51 steps
        assert_eq!(slide(&mut v, T), (51, (304, 350)));
        assert_eq!((v.view_x, v.view_y), (304, 354));
        let mut v = view(208, 420); // on the top edge
        assert_eq!(slide(&mut v, T).0, 6);
        let mut v = view(80, 252); // x on the right edge, y on the bottom edge
        assert_eq!(slide(&mut v, T).0, 14);
        let mut v = view(0, 0);
        v.opt_onscreen = 256; // low byte 0: the view mode is off
        assert_eq!(slide(&mut v, T), (0, (0, 0)));
    }

    /// Steps 1..4 of op 99.
    #[test]
    fn focus_steps() {
        // Step 1: out of play; only the focus slot is cleared, and only for that slot.
        for (off, val) in [(0x182, 0), (0x183, 0), (0x138, 0), (0x9C, 0), (0x9C, 0x80)] {
            let mut r = rec(T);
            r[off] = val;
            let mut v = view(0, 0);
            assert_eq!(focus(&mut v, &r, 3, 0), (0, (0, 0)));
            assert_eq!(v, View { focus_slot: 0x40, ..view(0, 0) });
            let mut v = view(0, 0);
            focus(&mut v, &r, 4, 0);
            assert_eq!(v, view(0, 0));
        }
        // follow_all lets a soldier with +0x9C <= 0 through.
        let mut r = rec(T);
        r[0x9C] = 0;
        let mut v = view(0, 0);
        v.follow_all = 1;
        assert_eq!(focus(&mut v, &r, 3, 1), (25, (304, 350)));
        // The focus slot slides; flag 0 shows the soldier.
        let r = rec(T);
        let mut v = view(0, 0);
        assert_eq!(focus(&mut v, &r, 3, 0), (25, (304, 350)));
        assert_eq!((v.focus_slot, v.shown_slot, v.show_timer), (0x40, 3, 5000));
        // Another slot jumps when outside; flag != 0 keeps the shown slot.
        let mut v = view(0, 0);
        assert_eq!(focus(&mut v, &r, 5, 1), (0, (0, 0)));
        assert_eq!((v.view_x, v.view_y, v.focus_slot, v.shown_slot, v.show_timer), (304, 350, 0x40, 9, 7));
        // The left / top edge is inside for the jump (not for the slide).
        let mut v = view(400, 420);
        focus(&mut v, &r, 5, 1);
        assert_eq!((v.view_x, v.view_y), (400, 420));
        for (x, y) in [(401, 300), (100, 421), (80, 300), (100, 252)] {
            let mut v = view(x, y);
            focus(&mut v, &r, 5, 1);
            assert_eq!((v.view_x, v.view_y), (304, 350), "view {x},{y}");
        }
        let mut v = view(0, 0);
        v.opt_onscreen = 0;
        focus(&mut v, &r, 5, 1);
        focus(&mut v, &r, 3, 1);
        assert_eq!((v.view_x, v.view_y), (0, 0));
    }

    #[test]
    fn centre_and_jump() {
        let r = rec(T);
        let mut v = view(300, 340); // inside: centre moves anyway
        assert!(centre(&mut v, &r));
        assert_eq!((v.view_x, v.view_y), (304, 350));
        for off in [0x182, 0x183, 0x138] {
            let mut q = r.clone();
            q[off] = 0;
            assert!(!centre(&mut view(0, 0), &q));
        }
        let mut v = view(0, 0);
        v.opt_onscreen = 0;
        assert!(!centre(&mut v, &r));
        assert!(!centre_tile(&mut v, T));
        let mut v = view(0, 0);
        assert!(!centre_tile(&mut v, -1));
        assert!(!centre_tile(&mut v, 56 * 56));
        assert!(centre_tile(&mut v, T));
        assert_eq!((v.view_x, v.view_y), (304, 350));
        assert!(centre_tile(&mut v, 56 * 56 - 1));
        // jump_tile: inside and flag 0 = no move; flag != 0 or outside = the target.
        let mut v = view(300, 340);
        jump_tile(&mut v, T, 0);
        assert_eq!((v.view_x, v.view_y), (300, 340));
        jump_tile(&mut v, T, 1);
        assert_eq!((v.view_x, v.view_y), (304, 350));
        for (x, y) in [(400, 420), (401, 300), (100, 421), (80, 300), (100, 252)] {
            let mut v = view(x, y);
            jump_tile(&mut v, T, 0);
            let moved = (x, y) != (400, 420);
            assert_eq!((v.view_x, v.view_y) != (x, y), moved, "view {x},{y}");
        }
        let mut v = view(0, 0);
        v.opt_onscreen = 0;
        jump_tile(&mut v, T, 1);
        assert_eq!((v.view_x, v.view_y), (0, 0));
    }
}

/// soldier_update.md "Merc sighting", Focus step for how = 3: the view jumps to `tile` (world_load.md "Focus" step
/// 2) when opt_onscreen ≠ 0 and the tile's pixel point is outside the view (flag ≠ 0: always).
pub fn jump_tile(v: &mut View, tile: i32, flag: i32) {
    if v.opt_onscreen as u8 == 0 {
        return;
    }
    let (x, y) = ((tile % 56) * 16, (tile / 56) * 14);
    let inside = x >= v.view_x && x < v.view_x.wrapping_add(v.view_w) && y >= v.view_y && y < v.view_y.wrapping_add(v.view_h);
    if flag == 0 && inside {
        return;
    }
    (v.view_x, v.view_y) = target(v, x, y);
}
