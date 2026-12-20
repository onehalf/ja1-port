//! Cracked walls (Insert #16591 part 3, #127; docs/spec/tactical_map.md "Cracked wall rules"). Port only: 1.13b has
//! none. A crack is known by its record (sector + wall tile). The wall object stays the inner wall 0x57, so only a
//! kind 3 blast opens it (the EXPLODE.DAT row of 0x57, class 8, as every inner wall). Two rules come from the record:
//! - Sight: while the tile holds 0x57, the first step of a view ray that goes north into it from the tile south of it
//!   meets object block 0xB (the window rule): a merc next to the crack sees the crack tile and the one tile behind
//!   it. From 2 tiles the crack is a wall (a window would show the tile behind too). Shots do not use this test, so
//!   the wall still stops every shot.
//! - Money: the money item (0x6F) on the tile behind the crack (one row north) is safe from every blast.
//! No crack in the table = 1.13b.
use super::{doors, Ja1World};
use std::cell::RefCell;

/// The inner wall object that a crack picture replaces.
pub const WALL: u8 = 0x57;
/// The money item type.
pub const MONEY: u8 = 0x6F;
/// The window value of object block (soldier_update.md "Merc view" step e).
const WINDOW: u8 = 0xB;
const ROW: i32 = 56;
const GROUND: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Crack {
    /// As `Ja1World::cur_sector`.
    pub sector: u8,
    /// The wall tile.
    pub tile: u16,
}

thread_local! {
    static CRACKS: RefCell<Vec<Crack>> = RefCell::default();
}

/// The cracks of all sectors. The front-end sets them when it reads the game folder.
pub fn set_cracks(c: Vec<Crack>) {
    CRACKS.with(|s| *s.borrow_mut() = c);
}

fn any(w: *mut Ja1World, f: impl Fn(i32) -> bool) -> bool {
    let sector = unsafe { (*w).cur_sector };
    CRACKS.with(|s| s.borrow().iter().any(|c| c.sector == sector && f(c.tile as i32)))
}

/// A view ray steps from tile `from` into tile `t`: Some(0xB) when t is a whole crack and `from` is right south of it.
pub(super) fn window(w: *mut Ja1World, t: i32, from: i32) -> Option<u8> {
    (from == t + ROW && doors::tile_get(w, t, 1) == WALL && any(w, |c| c == t)).then_some(WINDOW)
}

/// The ground item of tile t is the money behind a crack: no blast takes it.
pub(super) fn money_safe(w: *mut Ja1World, t: i32) -> bool {
    if !any(w, |c| c - ROW == t) {
        return false;
    }
    let g = doors::tile_get(w, t, 6) as usize;
    g < GROUND && super::shared::ground_byte(w, 12 * g) == MONEY
}

#[cfg(test)]
mod tests {
    use super::super::{blast, explode, op, Ai, Ja1Host, REC, SLOTS, TILES};
    use super::*;
    use std::os::raw::c_void;

    const SECTOR: u8 = 7;
    /// Row 20, column 20: the crack; the money lies one row north.
    const W: i32 = 20 * 56 + 20;
    const MONEY_AT: i32 = W - 56;
    const MERC: usize = 2;
    const RUBBLE: u8 = 7;

    #[derive(Default)]
    struct Fake {
        seek: i32,
    }
    unsafe extern "C" fn random(_: *mut c_void, _n: i32) -> i32 {
        0
    }
    /// EXPLODE.DAT: every cell of the inner wall's row (0x57) becomes rubble; other rows keep their objects.
    unsafe extern "C" fn call(ctx: *mut c_void, o: i32, a: *const i32, _n: i32, out: *mut u8, size: i32) -> u32 {
        let f = &mut *(ctx as *mut Fake);
        match o {
            op::SEEK => f.seek = *a,
            op::READ if size >= 2 => {
                let hit = f.seek / 36 == WALL as i32 && f.seek % 4 == 0;
                f.seek += 2;
                (out.write(if hit { RUBBLE } else { 0xFF }), out.add(1).write(0));
            }
            _ => {}
        }
        0
    }

    struct Env {
        w: Box<Ja1World>,
        fake: Box<Fake>,
        tiles: Vec<u8>,
        soldiers: Vec<u8>,
        ground: Vec<u8>,
        steps: Vec<u8>,
        rays: Vec<u8>,
        block: Vec<u8>,
        _lock: std::sync::MutexGuard<'static, ()>,
    }
    impl Drop for Env {
        fn drop(&mut self) {
            set_cracks(vec![]);
        }
    }
    impl Env {
        /// An inner wall from column 17 to 23 on row 20 with the crack in the middle, the money behind it; `record` =
        /// the crack has its record.
        fn new(record: bool) -> Env {
            let lock = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let mut e = Env {
                w: Box::new(unsafe { std::mem::zeroed() }),
                fake: Box::default(),
                tiles: [1, 0, 0, 0, 0, 0x40, 0xFF, 0].repeat(TILES),
                soldiers: vec![0; SLOTS * REC],
                ground: vec![0; 200 * 12],
                steps: vec![0; 257 * 2],
                // One ray straight ahead (step index 2 of the five directions); the other rays end at once.
                rays: [vec![2; 9], vec![5; 306 - 9]].concat(),
                block: vec![0; 685],
                _lock: lock,
            };
            for (i, d) in [-56i16, -55, 1, 57, 56, 55, -1, -57].iter().enumerate() {
                e.steps[2 * i + 2..2 * i + 4].copy_from_slice(&d.to_le_bytes());
            }
            // The inner wall blocks every view direction.
            e.block[(WALL as usize - 0x37) * 9..][..9].fill(3);
            (W - 3..=W + 3).for_each(|t| e.tiles[8 * t as usize + 1] = WALL);
            e.ground[..12].copy_from_slice(&[MONEY, 5, 50, 0, 0, 0, 1, 0, 50, 50, 50, 50]);
            e.tiles[8 * MONEY_AT as usize + 6] = 0;
            (0..SLOTS).for_each(|s| e.soldiers[s * REC + 0x17A] = s as u8);
            set_cracks(if record { vec![Crack { sector: SECTOR, tile: W as u16 }, Crack { sector: SECTOR + 1, tile: 9 }] } else { vec![] });
            e.w.cur_sector = SECTOR;
            e.w.combat = 1;
            (e.w.tiles, e.w.soldiers, e.w.ground_items) = (e.tiles.as_mut_ptr(), e.soldiers.as_mut_ptr(), e.ground.as_mut_ptr());
            (e.w.dir_steps, e.w.view_rays, e.w.obj_block) = (e.steps.as_ptr(), e.rays.as_ptr(), e.block.as_ptr());
            e
        }
        fn run<T>(&mut self, f: impl FnOnce(*mut Ja1World, *const Ja1Host) -> T) -> T {
            let h = Ja1Host { ctx: &mut *self.fake as *mut Fake as *mut c_void, random: Some(random), call: Some(call), host_ops: 0 };
            f(&mut *self.w, &h)
        }
        fn t1(&self, t: i32) -> u8 {
            self.tiles[8 * t as usize + 1]
        }
        fn money(&self) -> bool {
            self.tiles[8 * MONEY_AT as usize + 6] == 0 && self.ground[0] == MONEY
        }
        /// The crater step of a blast on t; `big` = kind 3.
        fn crater(&mut self, t: i32, big: bool) {
            self.run(|w, h| explode::explode_dat(w, h, t, big as i32));
        }
        /// The tiles that a merc on tile `at`, facing `f`, sees (row by row along the ray).
        fn sees(&mut self, at: i32, f: u8) -> Vec<i32> {
            self.tiles.chunks_mut(8).for_each(|b| b[4] = 0);
            let r = &mut self.soldiers[MERC * REC..];
            r[0x114..0x116].copy_from_slice(&(at as u16).to_le_bytes());
            self.run(|w, h| Ai::new(w, h, MERC as i32).unwrap().merc_view(f, 7, 0));
            (0..TILES as i32).filter(|&t| self.tiles[8 * t as usize + 4] & 0x80 != 0).collect()
        }
    }

    /// The crater step breaks walls only round a centre tile that holds an object (combat.md "Craters", step 6/7):
    /// a kind 3 blast at the crack opens it; a blast centred on a floor tile of the front room leaves the wall (1.13b).
    #[test]
    fn a_big_blast_at_the_crack_opens_it_and_leaves_the_money() {
        let mut e = Env::new(true);
        e.crater(W, true);
        assert_eq!(e.t1(W), RUBBLE, "a kind 3 blast at the crack opens the wall");
        assert!(e.money(), "the money behind the crack stays");
        drop(e);
        for front in [W + 55, W + 56, W + 57] {
            let mut e = Env::new(true);
            e.crater(front, true);
            assert_eq!(e.t1(W), WALL, "a blast centred on the floor tile {front} does not reach the wall step");
            assert!(e.money(), "the money stays after a blast on {front}");
            drop(e);
        }
    }

    #[test]
    fn a_small_blast_does_not_open_the_crack() {
        let mut e = Env::new(true);
        e.crater(W, false);
        assert_eq!(e.t1(W), WALL, "kind 2 leaves the inner wall");
    }

    #[test]
    fn a_blast_on_the_money_leaves_it_only_behind_a_crack() {
        let mut e = Env::new(true);
        e.crater(MONEY_AT, true);
        assert!(e.money(), "the crater step leaves the money");
        e.run(|w, h| blast::effect_hit_op(w, h, MONEY_AT, 4, 1));
        assert!(e.money(), "a gas blast on the money leaves it");
        drop(e);
        let mut e = Env::new(false);
        e.crater(MONEY_AT, true);
        assert!(!e.money(), "no record: a blast takes the money as in 1.13b");
    }

    #[test]
    fn other_items_behind_the_crack_and_money_elsewhere_stay_1_13b() {
        let mut e = Env::new(true);
        e.ground[0] = 0x11;
        e.crater(MONEY_AT, true);
        assert_eq!(e.tiles[8 * MONEY_AT as usize + 6], 0xFF, "a mine behind the crack goes");
        drop(e);
        let mut e = Env::new(true);
        e.tiles[8 * MONEY_AT as usize + 6] = 0xFF;
        e.tiles[8 * (W + 56) as usize + 6] = 0;
        e.crater(W + 56, true);
        assert_eq!(e.tiles[8 * (W + 56) as usize + 6], 0xFF, "money in the front room goes");
    }

    #[test]
    fn a_merc_next_to_the_crack_sees_the_money_and_no_more() {
        let mut e = Env::new(true);
        assert_eq!(e.sees(W + 56, 1), [MONEY_AT, W], "next to the crack: the crack and the tile behind it");
        assert_eq!(e.sees(W + 112, 1), [W + 56], "2 tiles away: the crack is a wall");
        assert_eq!(e.sees(MONEY_AT, 5), Vec::<i32>::new(), "from the back room the crack is a wall");
        assert_eq!(e.sees(W + 57, 1), Vec::<i32>::new(), "a wall tile beside the crack hides what is behind it");
        // Shots and blasts read the plain object block: the crack stops them as the inner wall does.
        assert_eq!(e.run(|w, h| Ai::new(w, h, MERC as i32).unwrap().u_obj_block(W, 1, Some(1))), 3, "no shot passes the crack");
        e.tiles[8 * W as usize + 1] = RUBBLE;
        assert_eq!(e.sees(W + 56, 1).len(), 7, "an open crack does not stop the ray");
        drop(e);
        let mut e = Env::new(false);
        assert_eq!(e.sees(W + 56, 1), Vec::<i32>::new(), "no record: the inner wall hides the tile");
    }
}
