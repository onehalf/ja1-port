//! Tripwires (Insert #16591 part 4, #127; docs/spec/tactical_map.md "Tripwire rules"). Port only: 1.13b has none.
//! A wire lies over 3 tiles of one row (west, middle, east). Each of the 3 tiles holds a ground entry that is a retail
//! buried mine (item 0x11, armed = condition below 0, hidden = byte 6 0xFF) with two port bytes: byte 8 = `MARK` and
//! byte 9 = the slice (0 west, 1 middle, 2 east). No 1.13b mine has a byte 8 (every XRA mine holds 0 there), so a map
//! without wires keeps the 1.13b results. Find and disarm are the mine rules with the same chance; the picture shows
//! while the middle tile holds the blue flag (newpics kind 6). The changes:
//! - A merc who springs a wire tile (a step on it, or a failed disarm) sets the world byte `alarm`: no blast, no
//!   damage. The click of a sprung mine plays. All 3 tiles of the wire then lose their entry and their blue flag.
//! - Any other soldier springs nothing (the 1.13b mine also does nothing for a soldier that is not a merc, as its
//!   condition is below 0).
//! - A disarmed wire gives the merc no item: all 3 tiles lose their entry and their blue flag. (1.13b gives a
//!   disarmed mine to the merc as an item 0x11 of condition 1..9.)
//! - The sector-start mine clean-up (sector row +0xB0) leaves wires.
use super::{op, Ja1World};

/// Ground entry byte 8 of a wire tile.
pub const MARK: u8 = 0xD1;
/// The mine item.
pub const MINE: u8 = 0x11;
const GROUND: usize = 200;

/// The 12 bytes of the ground entry of wire slice `k` (0 west, 1 middle, 2 east): the most common 1.13b XRA mine
/// (`11 63 a6 00 63 5a ff`, condition -90) with the mark.
pub fn entry(k: u8) -> [u8; 12] {
    [MINE, 0x63, 0xA6, 0, 0x63, 0x5A, 0xFF, 0, MARK, k, 0, 0]
}

/// Ground entry `g` is a wire tile.
pub(crate) fn is_wire(w: *mut Ja1World, g: usize) -> bool {
    let b = |o: usize| super::shared::ground_byte(w, 12 * g + o);
    g < GROUND && b(0) == MINE && b(8) == MARK && b(9) < 3
}

/// The 3 tiles of the wire whose slice `k` lies on `tile`.
fn tiles(tile: i32, k: u8) -> [i32; 3] {
    let west = tile - k as i32;
    [west, west + 1, west + 2]
}

/// Takes the entry and the blue flag of every tile of the wire of ground entry `g` on `tile` (op 109
/// take_ground_item; a tile that holds no wire entry stays).
pub(super) fn take(a: &super::Ai, tile: i32, g: usize) {
    let k = super::shared::ground_byte(a.w, 12 * g + 9);
    for t in tiles(tile, k) {
        if !(0..=0xC40).contains(&t) {
            continue;
        }
        let j = super::doors::tile_get(a.w, t, 6) as usize;
        if is_wire(a.w, j) {
            a.call(op::TAKE_GROUND_ITEM, &[t, 0]);
        }
    }
}

/// Soldier `me` (S[0x17A]) springs wire entry `g`: only a merc (below 8), only while armed (condition below 0).
pub(super) fn armed_by(w: *mut Ja1World, me: u8, g: usize) -> bool {
    me < 8 && (super::shared::ground_byte(w, 12 * g + 2) as i8) < 0
}

/// The wire of entry `g` on `tile` is sprung: the alarm, then the wire goes.
pub(super) fn spring(a: &super::Ai, tile: i32, g: usize) {
    unsafe { (*a.w).alarm = 1 };
    take(a, tile, g);
}

#[cfg(test)]
mod tests {
    use super::super::{blast, usetile, Ja1Host, REC, SLOTS, TILES};
    use super::*;
    use std::os::raw::c_void;

    /// Row 20: the wire from column 19 to 21.
    const MID: i32 = 20 * 56 + 20;
    const MERC: usize = 2;
    const ENEMY: usize = 0x28;
    const FLAG: u8 = 0x86;

    #[derive(Default)]
    struct Fake {
        /// Answer of the disarm prompt (op 345) and the next random draw.
        roll: i32,
        clicks: u32,
        asks: u32,
    }
    unsafe extern "C" fn random(ctx: *mut c_void, _n: i32) -> i32 {
        (*(ctx as *mut Fake)).roll
    }
    unsafe extern "C" fn call(ctx: *mut c_void, o: i32, _a: *const i32, _n: i32, _out: *mut u8, _size: i32) -> u32 {
        let f = &mut *(ctx as *mut Fake);
        match o {
            op::SFX => f.clicks += 1,
            345 => {
                f.asks += 1;
                return 1;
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
        types: Vec<u8>,
        _lock: std::sync::MutexGuard<'static, ()>,
    }
    impl Env {
        /// `wire` = the 3 wire entries (else 3 plain 1.13b mines with the same bytes and no mark); `flag` = the blue
        /// flag on the middle tile.
        fn new(wire: bool, flag: bool) -> Env {
            let lock = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let mut e = Env {
                w: Box::new(unsafe { std::mem::zeroed() }),
                fake: Box::default(),
                tiles: [1, 0, 0, 0, 0, 0x40, 0xFF, 0].repeat(TILES),
                soldiers: vec![0; SLOTS * REC],
                ground: vec![0; 200 * 12],
                types: vec![0; crate::perks::item_types_len()],
                _lock: lock,
            };
            for k in 0..3u8 {
                let mut b = entry(k);
                if !wire {
                    (b[8], b[9]) = (0, 0);
                }
                e.ground[12 * k as usize..][..12].copy_from_slice(&b);
                e.tiles[8 * (MID - 1 + k as i32) as usize + 6] = k;
            }
            if flag {
                e.tiles[8 * MID as usize + 1] = FLAG;
            }
            (0..SLOTS).for_each(|s| e.soldiers[s * REC + 0x17A] = s as u8);
            // The merc: explosives 50, dexterity 50, level 5, wisdom 50 = chance 35 + 10 + 5 - 10 = 40.
            let r = &mut e.soldiers[MERC * REC..];
            (r[0x18F], r[0x18C], r[0x192], r[0x18D]) = (50, 50, 5, 50);
            e.w.cur_sector = 7;
            e.w.combat = 1;
            (e.w.tiles, e.w.soldiers, e.w.ground_items, e.w.item_types) =
                (e.tiles.as_mut_ptr(), e.soldiers.as_mut_ptr(), e.ground.as_mut_ptr(), e.types.as_mut_ptr());
            e
        }
        fn run<T>(&mut self, f: impl FnOnce(*mut Ja1World, *const Ja1Host) -> T) -> T {
            let h = Ja1Host { ctx: &mut *self.fake as *mut Fake as *mut c_void, random: Some(random), call: Some(call), host_ops: 0 };
            f(&mut *self.w, &h)
        }
        /// Soldier `s` springs the ground item of tile t (op 108, as a step on the tile: armed 0).
        fn spring(&mut self, s: usize, t: i32) -> i32 {
            let g = self.tiles[8 * t as usize + 6];
            self.run(|w, h| blast::trigger_item(w, h, s as i32, t, g, 0))
        }
        /// The merc's disarm prompt on tile t (op 248, armed 0, from the menu), with the roll `roll`.
        fn disarm(&mut self, t: i32, roll: i32) -> i32 {
            self.fake.roll = roll;
            let g = self.tiles[8 * t as usize + 6];
            self.run(|w, h| usetile::disarm(w, h, MERC as i32, t, g, 0, 1))
        }
        /// The tiles of the 3 that still hold a ground entry.
        fn left(&self) -> Vec<i32> {
            (MID - 1..=MID + 1).filter(|&t| self.tiles[8 * t as usize + 6] != 0xFF).collect()
        }
        fn flag(&self) -> bool {
            self.tiles[8 * MID as usize + 1] == FLAG
        }
    }

    #[test]
    fn a_merc_walks_into_the_wire() {
        for t in [MID - 1, MID, MID + 1] {
            let mut e = Env::new(true, true);
            e.spring(MERC, t);
            assert_eq!(e.w.alarm, 1, "a step on slice {t} sets the alarm");
            assert_eq!(e.left(), Vec::<i32>::new(), "the whole wire goes");
            assert!(!e.flag(), "the blue flag goes with it");
            assert_eq!(e.fake.clicks, 0, "the click sound needs +0x9C above 0");
            assert!(e.ground[..36].iter().step_by(12).all(|&b| b != 0x40), "no used item stays");
            drop(e);
        }
    }

    #[test]
    fn an_enemy_or_a_native_walks_over_it() {
        for s in [8, 0x20, ENEMY] {
            let mut e = Env::new(true, false);
            e.spring(s, MID);
            assert_eq!(e.w.alarm, 0, "slot {s} sets no alarm");
            assert_eq!(e.left(), vec![MID - 1, MID, MID + 1], "slot {s} leaves the wire");
            drop(e);
        }
    }

    #[test]
    fn a_used_or_unarmed_wire_does_nothing() {
        let mut e = Env::new(true, false);
        e.ground[2] = 5;
        e.spring(MERC, MID - 1);
        assert_eq!((e.w.alarm, e.left().len()), (0, 3));
    }

    #[test]
    fn found_the_flag_stays_until_it_is_sprung() {
        let mut e = Env::new(true, true);
        e.spring(ENEMY, MID);
        assert!(e.flag(), "the found wire keeps its flag (the picture shows)");
    }

    #[test]
    fn a_disarmed_wire_gives_no_item_and_no_alarm() {
        let mut e = Env::new(true, true);
        let r = e.disarm(MID, 0);
        assert_eq!(r, 0, "no pick up follows");
        assert_eq!(e.w.alarm, 0);
        assert_eq!(e.left(), Vec::<i32>::new(), "the whole wire goes");
        assert!(!e.flag());
    }

    #[test]
    fn a_failed_disarm_sets_the_alarm() {
        let mut e = Env::new(true, true);
        e.disarm(MID, 99);
        assert_eq!(e.w.alarm, 1, "a roll at or above the chance springs it");
        assert_eq!(e.left(), Vec::<i32>::new());
    }

    #[test]
    fn an_unflagged_wire_tile_goes_off_at_a_disarm() {
        // The mine rule: a disarm on a tile with no flag and no find is a set off (here: the alarm).
        let mut e = Env::new(true, true);
        assert_eq!(e.disarm(MID + 1, 0), -1);
        assert_eq!((e.w.alarm, e.left().len()), (1, 0));
    }

    #[test]
    fn a_merc_with_no_find_roll_walks_in() {
        // No flag, no blast list entry: the step springs the wire as a 1.13b mine would.
        let mut e = Env::new(true, false);
        e.spring(MERC, MID + 1);
        assert_eq!(e.w.alarm, 1);
    }

    #[test]
    fn no_mark_gives_the_old_results() {
        // A 1.13b mine with the same bytes: a disarm gives the merc a mine (condition 1..9, byte 6 = 1, still on the
        // tile for the pick up), and no alarm.
        let mut e = Env::new(false, true);
        assert_eq!(e.disarm(MID, 0), 1);
        let g = e.tiles[8 * MID as usize + 6] as usize;
        assert_eq!((e.ground[12 * g], e.ground[12 * g + 6]), (MINE, 1));
        assert!((1..=9).contains(&e.ground[12 * g + 2]));
        assert_eq!(e.w.alarm, 0);
    }

    #[test]
    fn the_entry_is_a_retail_mine() {
        let b = entry(1);
        assert_eq!(&b[..8], &[0x11, 0x63, 0xA6, 0, 0x63, 0x5A, 0xFF, 0]);
        assert_eq!((b[8], b[9]), (MARK, 1));
        assert!((b[2] as i8) < 0, "armed");
    }
}
