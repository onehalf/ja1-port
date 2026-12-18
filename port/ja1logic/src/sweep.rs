//! Port mod `sweep` (extra X13, Insert #16242 part 6, design #123; default off = 1.13b). At the end of a day that won
//! the sector, the loose items of that sector go to the team store, before the sector is saved (leave.rs, Leave
//! sector step 6 of Leave path). Only what a merc saw and can walk to; no random number, no message.
//! A child module of `ai`.
use super::damage::{get8, put8};
use super::{Ai, Ja1Host, Ja1World};
use std::cell::Cell;

/// The extra id of `sweep` (fanfix::EXTRA_KEYS, X01 first).
pub const SWEEP: u32 = 13;
/// The extra id of `sweep_story` (Insert #16295, a child row of `sweep`): a story item goes to a merc.
pub const SWEEP_STORY: u32 = 14;
/// The story items of docs/story_map.md: entries 2..12 of the retail list 0x92EB2 (purifier, sign, clues 0x7A and 0x5C,
/// flower, antidote, headstone, journal, burned journal, sapling, burned sapling). The rest of that list are keys
/// (0x57, 0x58, 0x59, 0x5A, 0x60..0x6D) and the note pieces (0x73, 0x74, 0x87): they stay on the floor.
pub const STORY: [u8; 11] = [0x79, 0x86, 0x7A, 0x5C, 0x51, 0x5E, 0x77, 0x6E, 0x7C, 0x5F, 0x7B];
/// The places a swept story item may take: the second hand, then the five vest pockets.
const STORY_PLACES: [usize; 6] = [1, 7, 8, 9, 10, 11];
const REC: usize = super::REC;
const STORY_LEN: usize = 35;
const TILES: usize = 3136;
const W: i32 = 56;
const ENTRIES: usize = 200;
const GROUND_LEN: usize = ENTRIES * 12;
const MONEY: u8 = 0x6F;
/// Mines (0x11..0x13), live charges (0x1F, 0x20), and the ground charges and triggers with no item name of their own
/// (usetile.rs, the disarm step; sector.rs, Ground blast).
const DEVICES: [u8; 11] = [0x11, 0x12, 0x13, 0x1F, 0x20, 0x29, 0x2C, 0x3F, 0x70, 0x71, 0x72];

thread_local!(static WON: Cell<bool> = const { Cell::new(false) });

#[inline]
pub fn sweep_on() -> bool {
    crate::fanfix::extra_on(SWEEP)
}

/// The front-end says before Leave path if the day's events hold the gain of this sector (op 89, code 0x4F).
pub fn won_today_set(won: bool) {
    WON.with(|c| c.set(won));
}
pub(super) fn won_today() -> bool {
    WON.with(|c| c.get())
}

#[inline]
pub fn sweep_story_on() -> bool {
    crate::fanfix::extra_on(SWEEP_STORY)
}

/// The place of a vest pocket (7..11) is missing when the merc's vest is too small (inventory.md, Item entry).
pub fn pocket_missing(slot: u8, vest: u8, k: usize) -> bool {
    let need = match k {
        7 | 8 => 0x32,
        9 => 0x33,
        10 => 0x34,
        11 => 0x35,
        _ => return false,
    };
    slot < 8 && vest < need
}

/// May an item entry leave the floor? `stack`: the type's stack class is above 1 (bytes +8.. = conditions of the units
/// after the first). `listed`: the retail list of story items, notes and keys (0x92EB2).
pub fn loose(e: &[u8; 12], stack: bool, listed: impl Fn(u8) -> bool) -> bool {
    let trapped = |b: u8| (b as i8) < 0;
    let units = if stack { (e[1] as usize).clamp(1, 5) } else { 1 };
    e[0] != 0
        && e[6] as i8 > 0
        && !trapped(e[2])
        && !(1..units).any(|j| trapped(e[7 + j]))
        && !(e[3] != 0 && trapped(e[5]))
        && e[0] != MONEY
        && !DEVICES.contains(&e[0])
        && !crate::perks::is_ball(e[0])
        && !listed(e[0])
        && !listed(e[3])
}

/// The tiles that a walk from `starts` reaches with the doors as they are: the step rules of Find path (lib.rs), where
/// a closed door or a window (1500) stops the walk, deep water (3600, 5000) too, and a soldier does not.
pub fn walkable(codes: &[u16], starts: &[usize]) -> Vec<bool> {
    const DOOR: u16 = 25300;
    const OPEN_DOOR: u16 = 25400;
    let mut seen = vec![false; TILES];
    let mut todo: Vec<usize> = starts.iter().copied().filter(|&t| t < TILES).collect();
    for &t in &todo {
        seen[t] = true;
    }
    while let Some(t) = todo.pop() {
        let (x, y, from) = (t as i32 % W, t as i32 / W, codes[t]);
        for (dx, dy) in [(0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1)] {
            let (nx, ny) = (x + dx, y + dy);
            if !(0..W).contains(&nx) || !(0..W).contains(&ny) {
                continue;
            }
            let n = (ny * W + nx) as usize;
            let code = codes[n];
            let door_step = |a: u16, b: u16| a == OPEN_DOOR && !matches!(b, OPEN_DOOR | DOOR);
            if seen[n] || matches!(code, 1500 | 3600 | 5000 | 25500) || door_step(from, code) || door_step(code, from) {
                continue;
            }
            seen[n] = true;
            todo.push(n);
        }
    }
    seen
}

/// The sweep of the current sector.
pub(super) fn sweep(w: *mut Ja1World, h: *const Ja1Host) {
    let Some(a) = Ai::new(w, h, 0) else { return };
    let (ground, codes) = unsafe { ((*w).ground_items, (*w).move_codes as *const u8) };
    if ground.is_null() || codes.is_null() {
        return;
    }
    // The mercs who can walk: in the sector, on duty, at 15 health or more.
    let mercs: Vec<usize> =
        (0..8).filter(|&k| a.rd8_of(k, 0x182) != 0 && a.rd8_of(k, 0x138) != 0 && a.rd8_of(k, 0x183) as i8 >= 15).collect();
    let starts: Vec<usize> = mercs.iter().map(|&k| a.rd16_of(k, 0x114) as usize).collect();
    let quest_on = sweep_story_on();
    let codes: Vec<u16> = (0..TILES as i64)
        .map(|t| u16::from_le_bytes([get8(codes, 2 * TILES, 2 * t), get8(codes, 2 * TILES, 2 * t + 1)]))
        .collect();
    let reach = walkable(&codes, &starts);
    for t in 0..TILES {
        let g = a.tb(t as i32, 6) as usize;
        if g >= ENTRIES || !reach[t] || !a.floor(t as i32) {
            continue;
        }
        let mut e = [0u8; 12];
        for (i, b) in e.iter_mut().enumerate() {
            *b = get8(ground, GROUND_LEN, (12 * g + i) as i64);
        }
        let ty = |t: u8, i: i64| get8(unsafe { (*w).item_types }, crate::perks::item_types_len(), t as i64 * 12 + i);
        // Mod sweep_story: a story item passes the list test, and goes to a merc below.
        let quest = quest_on && STORY.contains(&e[0]);
        if !loose(&e, ty(e[0], 6) > 1, |t| !(quest && t == e[0]) && crate::sector::listed(w, h, t)) {
            continue;
        }
        // The part on a gun needs room of its own (the store tests only the first type).
        if e[3] != 0 && get8(unsafe { (*w).stash_counts }, 136, e[3] as i64) >= 99 {
            continue;
        }
        // Take ground item (keep) does the same to an item that a merc picks up.
        if ty(e[0], 0xA) == 0 && !matches!(e[0], 0x57 | 0x58) {
            e[2] = crate::ammo::picked(e[0], e[2]);
        }
        if quest {
            story_to_merc(w, h, &a, &mercs, t, e);
            continue;
        }
        if super::pay::stash_buf(w, h, &mut e) && e[0] == 0 {
            crate::sector::ja1_take_ground_item(w, h, t as i32, 0);
        }
    }
}

/// Mod sweep_story: the story item `e` of tile `t` goes into the first free place (`STORY_PLACES`, no missing
/// pocket) of the first merc of `mercs`, and counts as a pickup: the story flag of the pickup, with no quote. No free
/// place: it stays on the floor.
fn story_to_merc(w: *mut Ja1World, h: *const Ja1Host, a: &Ai, mercs: &[usize], t: usize, e: [u8; 12]) {
    let so = unsafe { (*w).soldiers };
    let place = mercs.iter().find_map(|&k| {
        let (slot, vest) = (a.rd8_of(k, 0x17A), a.rd8_of(k, 12 * 6));
        STORY_PLACES.iter().find(|&&p| a.rd8_of(k, 12 * p) == 0 && !pocket_missing(slot, vest, p)).map(|&p| k * REC + 12 * p)
    });
    let Some(at) = place else { return };
    for (i, b) in e.iter().enumerate() {
        put8(so, 48 * REC, (at + i) as i64, *b);
    }
    crate::sector::take_ground_story(w, h, t as i32);
    if let Some(&(_, _, flag)) = super::usetile::STORY_PICKUPS.iter().find(|p| p.0 == e[0]) {
        put8(unsafe { (*w).story }, STORY_LEN, flag, 1);
    }
}

impl Ai {
    /// A tile that a soldier can stand on (Standable tile and Can stand at, without the soldier who stands there).
    fn floor(&self, t: i32) -> bool {
        let (t0, t1) = (self.tb(t, 0), self.tb(t, 1));
        let stand = self.t1_class(t1) <= 5 || matches!(t1, 0x3B | 0x41 | 0x5A | 0x60) || self.tb(t, 3) == 0x73;
        stand && (t0 < 0x6C || matches!(t1, 0x1C | 0x1F))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::c_void;

    const DEAD_END: usize = 99;

    struct Host {
        put: Vec<[i32; 3]>,
        saved: usize,
        /// The store takes nothing.
        full: bool,
    }
    unsafe extern "C" fn rnd(_: *mut c_void, _: i32) -> i32 {
        panic!("the sweep draws a random number")
    }
    unsafe extern "C" fn call(ctx: *mut c_void, o: i32, a: *const i32, n: i32, _: *mut u8, _: i32) -> u32 {
        let h = &mut *(ctx as *mut Host);
        let a = std::slice::from_raw_parts(a, if a.is_null() { 0 } else { n as usize });
        match o {
            crate::ai::op::STASH_PUT => {
                h.put.push([a[0], a[1], a[2]]);
                !h.full as u32
            }
            crate::ai::op::SAVE_TMP => {
                h.saved = h.put.len();
                0
            }
            _ => 0,
        }
    }

    struct Field {
        w: Box<Ja1World>,
        sol: Vec<u8>,
        tiles: Vec<u8>,
        ground: Vec<u8>,
        codes: Vec<u16>,
        types: Vec<u8>,
        counts: Vec<u8>,
        sectors: Vec<u8>,
        listed: Vec<u8>,
        class: Vec<u8>,
        story: Vec<u8>,
        /// Mod sweep_story on.
        story_on: bool,
        /// Mod ammo_types on.
        ammo_on: bool,
        host: Host,
    }
    impl Field {
        /// An open field, merc 0 on tile 100, sector 5 held by the player.
        fn new() -> Field {
            let mut f = Field {
                w: Box::new(unsafe { std::mem::zeroed() }),
                sol: vec![0; 0x200 * 48], tiles: vec![0; 8 * TILES], ground: vec![0; GROUND_LEN], codes: vec![1000; TILES],
                types: vec![0; crate::perks::item_types_len()], counts: vec![0; 136], sectors: vec![0; 720],
                listed: vec![0; 32], class: vec![0; 256], story: vec![0; STORY_LEN], story_on: false, ammo_on: false, host: Host { put: vec![], saved: DEAD_END, full: false },
            };
            for t in 0..TILES {
                (f.tiles[8 * t + 5], f.tiles[8 * t + 6]) = (0x7F, 0xFF);
            }
            (f.sol[0x182], f.sol[0x138], f.sol[0x183], f.sol[0x114]) = (1, 1, 60, 100);
            f.sectors[45] = 1;
            f.listed[0] = 0x77;
            for t in 0..136 {
                f.types[12 * t + 0xA] = 1;
            }
            f.class[9] = 9;
            f.w.cur_sector = 5;
            f
        }
        fn item(&mut self, g: usize, tile: usize, e: &[u8]) -> &mut Field {
            self.ground[12 * g..12 * g + e.len()].copy_from_slice(e);
            self.tiles[8 * tile + 6] = g as u8;
            self
        }
        fn leave(&mut self, on: bool, won: bool, flag: i32) -> Vec<[i32; 3]> {
            let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let was = crate::fanfix::extra_mask();
            let mask = if on { was | 1 << (SWEEP - 1) } else { was & !(1 << (SWEEP - 1)) };
            let mask = if self.ammo_on { mask | 1 << (crate::ammo::AMMO_TYPES - 1) } else { mask };
            crate::fanfix::extra_set(if self.story_on { mask | 1 << (SWEEP_STORY - 1) } else { mask & !(1 << (SWEEP_STORY - 1)) });
            let w = &mut *self.w;
            (w.soldiers, w.tiles, w.ground_items) = (self.sol.as_mut_ptr(), self.tiles.as_mut_ptr(), self.ground.as_mut_ptr());
            w.move_codes = self.codes.as_mut_ptr() as *mut _;
            (w.stash_counts, w.sector_state) = (self.counts.as_mut_ptr(), self.sectors.as_mut_ptr());
            (w.item_types, w.listed, w.t1_class) = (self.types.as_ptr(), self.listed.as_ptr(), self.class.as_ptr());
            (w.t0_class, w.story) = (self.class.as_ptr(), self.story.as_mut_ptr());
            let h = Ja1Host { ctx: &mut self.host as *mut Host as *mut c_void, random: Some(rnd), call: Some(call), host_ops: 0 };
            won_today_set(won);
            super::super::leave::leave_sector(&mut *self.w, &h, flag);
            crate::fanfix::extra_set(was);
            std::mem::take(&mut self.host.put)
        }
    }
    const CLIP: [u8; 12] = [0x38, 15, 80, 0, 0, 0, 1, 0, 0, 0, 0, 0];

    #[test]
    fn an_item_goes_to_the_store_once() {
        let mut f = Field::new();
        f.item(3, 110, &CLIP);
        assert_eq!(f.leave(true, true, 1), [[0x38, 15, 80]]);
        assert_eq!(f.host.saved, 1, "the sector is saved after the sweep");
        assert_eq!((f.counts[0x38], f.tiles[8 * 110 + 6], &f.ground[36..43]), (1, 0xFF, &[0u8; 7][..]));
        assert!(f.leave(true, true, 1).is_empty());
    }

    #[test]
    fn only_at_the_end_of_a_day_that_won_the_sector() {
        let go = |on, won, flag, state: [u8; 2]| {
            let mut f = Field::new();
            (f.sectors[45], f.sectors[46]) = (state[0], state[1]);
            f.item(3, 110, &CLIP);
            let n = f.leave(on, won, flag).len();
            assert_eq!(f.tiles[8 * 110 + 6], if n == 0 { 3 } else { 0xFF });
            n
        };
        assert_eq!(go(true, true, 1, [1, 0]), 1);
        assert_eq!(go(false, true, 1, [1, 0]), 0, "mod off");
        assert_eq!(go(true, false, 1, [1, 0]), 0, "won on an older day");
        assert_eq!(go(true, true, 0, [1, 0]), 0, "the squad walks to the next sector");
    }

    /// One item, changed by `f`: does it go?
    fn goes(change: impl FnOnce(&mut Field)) -> bool {
        let mut f = Field::new();
        f.item(3, 110, &CLIP);
        change(&mut f);
        let n = f.leave(true, true, 1).len();
        assert_eq!(f.tiles[8 * 110 + 6] == 0xFF, n > 0);
        n > 0
    }

    #[test]
    fn what_stays_on_the_floor() {
        assert!(goes(|_| ()));
        for b in [0u8, 0xFF] {
            assert!(!goes(|f| f.ground[36 + 6] = b), "not seen, or buried: {b}");
        }
        assert!(goes(|f| f.ground[36 + 2] = 0), "condition 0");
        assert!(!goes(|f| f.ground[36 + 2] = 0xB0), "a trap");
        for ty in DEVICES.into_iter().chain([MONEY, 0x77]) {
            assert!(!goes(|f| f.ground[36] = ty), "type {ty:#x}");
        }
        for ty in [0x1Cu8, 0x21, 0x22, 0x40, 0x4C] {
            assert!(goes(|f| f.ground[36] = ty), "type {ty:#x}");
        }
        assert!(!goes(|f| f.ground[36 + 3] = 0x77), "a story item on it");
        assert!(goes(|f| f.counts[0x38] = 98), "room for one");
        assert!(!goes(|f| f.counts[0x38] = 99), "no room");
        assert!(goes(|f| (f.ground[36 + 3], f.counts[0x42]) = (0x42, 98)));
        assert!(!goes(|f| (f.ground[36 + 3], f.counts[0x42]) = (0x42, 99)), "no room for the scope");
    }

    #[test]
    fn a_stack_keeps_each_condition() {
        let stack = [0x1C, 3, 90, 0, 0, 0, 1, 0, 70, 50, 0, 0];
        let go = |e: &[u8; 12]| {
            let mut f = Field::new();
            f.types[12 * 0x1C + 6] = 5;
            f.item(0, 110, e);
            f.leave(true, true, 1)
        };
        assert_eq!(go(&stack), [[0x1C, 1, 90], [0x1C, 1, 70], [0x1C, 1, 50]]);
        let mut trap = stack;
        trap[9] = 0xCE;
        assert!(go(&trap).is_empty(), "the third grenade is a trap");
    }

    #[test]
    fn an_item_with_no_wear_is_whole() {
        let mut f = Field::new();
        f.types[12 * 0x38 + 0xA] = 0;
        f.item(3, 110, &CLIP);
        assert_eq!(f.leave(true, true, 1), [[0x38, 15, 100]]);
    }

    /// Mod ammo_types: a mixed stack on the floor goes to the store box by box, each with its type.
    #[test]
    fn the_sweep_keeps_the_type_of_a_box() {
        for (on, first, want) in [(true, 11, [11, 12, 100]), (true, 80, [100, 12, 100]), (false, 11, [100, 12, 100])] {
            let mut f = Field::new();
            (f.types[12 * 0x38 + 6], f.types[12 * 0x38 + 0xA], f.ammo_on) = (5, 0, on);
            f.item(3, 110, &[0x38, 3, first, 0, 0, 0, 1, 0, 12, 100, 0, 0]);
            assert_eq!(f.leave(true, true, 1), want.map(|c| [0x38, 1, c]), "{on} {first}");
        }
    }

    #[test]
    fn where_a_merc_can_walk() {
        let col = 12usize; // a wall from the north edge to the south edge, between column 100 % 56 = 44 and column 4
        let wall = |f: &mut Field, gap: u16| {
            for y in 0..56 {
                f.codes[56 * y + col] = 25500;
            }
            f.codes[56 * 20 + col] = gap;
            f.tiles[8 * 110 + 6] = 0xFF;
            f.item(3, 56 * 30 + 4, &CLIP);
        };
        let go = |gap: u16, more: &dyn Fn(&mut Field)| {
            let mut f = Field::new();
            wall(&mut f, gap);
            more(&mut f);
            f.leave(true, true, 1).len() == 1
        };
        assert!(go(1000, &|_| ()), "a gap");
        assert!(go(1201, &|_| ()), "a place only mercs pass");
        for shut in [1500u16, 25500, 3600, 5000] {
            assert!(!go(shut, &|_| ()), "code {shut}");
        }
        assert!(go(3000, &|_| ()), "shallow water");
        // An open door: the door tile and the marked tiles beside it.
        assert!(go(25400, &|f| for x in [col - 1, col + 1] { f.codes[56 * 20 + x] = 25300 }));
        assert!(!go(25400, &|_| ()), "the step onto an open door comes from a door tile only");
        let on_door = |f: &mut Field| {
            f.tiles[8 * (56 * 30 + 4) + 6] = 0xFF;
            f.item(3, 56 * 20 + col, &CLIP);
        };
        assert!(!go(25400, &on_door), "nor does the item on it");
        assert!(go(1000, &on_door));
        // Somebody who stands in the gap is gone in the evening.
        assert!(go(1000, &|f| f.tiles[8 * (56 * 20 + col) + 5] = 0x29));
        // The merc must be able to walk.
        assert!(go(1000, &|f| f.sol[0x183] = 15));
        assert!(!go(1000, &|f| f.sol[0x183] = 14), "unconscious");
        assert!(!go(1000, &|f| f.sol[0x182] = 0), "away");
    }

    #[test]
    fn not_out_of_furniture_or_water() {
        let on = |t0: u8, t1: u8, roof: u8| goes(|f| (f.tiles[880], f.tiles[881], f.tiles[883]) = (t0, t1, roof));
        assert!(on(0, 0, 0));
        assert!(!on(0, 9, 0), "a crate");
        assert!(on(0, 9, 0x73));
        assert!(!on(0x6C, 0, 0), "water");
        assert!(on(0x6C, 0x1C, 0), "a bridge");
    }

    /// One step from an open tile: to each of the 8 tiles around it and no other, and never past the edge of the map.
    #[test]
    fn a_step_goes_to_the_eight_tiles_around() {
        let around = |x: i32, y: i32| -> Vec<usize> {
            let mut codes = vec![1500u16; TILES];
            let near: Vec<usize> = (0..TILES as i32).filter(|t| ((t % W - x).abs()).max((t / W - y).abs()) <= 1).map(|t| t as usize).collect();
            let t = (y * W + x) as usize;
            let mut got = vec![];
            for n in 0..TILES {
                codes[n] = 1000;
                if walkable(&codes, &[t])[n] {
                    got.push(n);
                }
                codes[n] = 1500;
            }
            assert_eq!(got, near, "from ({x}, {y})");
            got
        };
        assert_eq!(around(20, 20).len(), 9);
        assert_eq!(around(0, 0).len(), 4);
        assert_eq!(around(W - 1, W - 1).len(), 4);
        assert!(!walkable(&vec![1000; TILES], &[TILES]).contains(&true), "a start off the map is no start");
    }

    #[test]
    fn marks_that_mean_nothing_do_not_stop_an_item() {
        assert!(goes(|f| f.ground[36 + 5] = 0xB0), "the condition of a part that is not there");
        assert!(!goes(|f| (f.ground[36 + 3], f.ground[36 + 5]) = (0x42, 0xB0)), "a trap on the part");
        assert!(goes(|f| (f.types[12 * 0x38 + 6], f.ground[36 + 8]) = (1, 0xB0)), "a type with 1 unit in a place is no stack");
        assert!(!goes(|f| (f.types[12 * 0x38 + 6], f.ground[36 + 8]) = (2, 0xB0)));
    }

    #[test]
    fn the_last_ground_entry_goes_too() {
        let mut f = Field::new();
        f.item(ENTRIES - 1, 110, &CLIP);
        assert_eq!(f.leave(true, true, 1), [[0x38, 15, 80]]);
    }

    #[test]
    fn a_store_that_refuses_leaves_the_item_on_the_floor() {
        let mut f = Field::new();
        f.host.full = true;
        f.item(3, 110, &CLIP);
        f.leave(true, true, 1);
        assert_eq!((f.tiles[8 * 110 + 6], &f.ground[36..48], f.counts[0x38]), (3, &CLIP[..], 0));
    }

    // ---- mod sweep_story (Insert #16295) ----
    const PURIFIER: [u8; 12] = [0x79, 0, 100, 0, 0, 0, 1, 0, 0, 0, 0, 0];
    /// A field with the retail list's story part, the switch on, and `e` on tile 110.
    fn story_field(e: &[u8]) -> Field {
        let mut f = Field::new();
        f.listed[..13].copy_from_slice(&[0x57, 0x58, 0x79, 0x86, 0x7A, 0x5C, 0x51, 0x5E, 0x77, 0x6E, 0x7C, 0x5F, 0x7B]);
        f.story_on = true;
        f.sol[0x48] = 0x35;
        f.item(3, 110, e);
        f
    }
    fn on_floor(f: &Field) -> bool {
        f.tiles[8 * 110 + 6] == 3 && f.ground[36] != 0
    }

    #[test]
    fn a_story_item_goes_to_a_merc_and_counts_as_a_pickup() {
        let mut f = story_field(&PURIFIER);
        assert!(f.leave(true, true, 1).is_empty(), "not to the store");
        assert_eq!(&f.sol[12..24], &PURIFIER[..], "the second hand");
        assert_eq!((f.tiles[8 * 110 + 6], f.ground[36], f.story[0x1A]), (0xFF, 0, 1));
        assert_eq!(f.story.iter().map(|&b| b as u32).sum::<u32>(), 1, "only the flag of the purifier");
        assert_eq!(f.host.saved, 0, "the sector is saved after the sweep");
    }

    #[test]
    fn the_switch_off_or_the_sweep_off_leaves_it() {
        let mut f = story_field(&PURIFIER);
        f.story_on = false;
        assert!(f.leave(true, true, 1).is_empty());
        assert!(on_floor(&f) && f.sol[12] == 0 && f.story[0x1A] == 0);
        let mut f = story_field(&PURIFIER);
        assert!(f.leave(false, true, 1).is_empty());
        assert!(on_floor(&f) && f.sol[12] == 0 && f.story[0x1A] == 0);
    }

    #[test]
    fn the_other_sweep_rules_still_hold() {
        let mut f = story_field(&PURIFIER);
        f.ground[36 + 6] = 0;
        f.leave(true, true, 1);
        assert!(on_floor(&f) && f.sol[12] == 0, "no merc saw it");
        let mut f = story_field(&[0x79, 0, 0x80, 0, 0, 0, 1]);
        f.leave(true, true, 1);
        assert!(on_floor(&f) && f.sol[12] == 0, "trapped");
        let mut f = story_field(&PURIFIER);
        f.codes[110] = 3600;
        f.leave(true, true, 1);
        assert!(on_floor(&f) && f.sol[12] == 0, "deep water");
    }

    #[test]
    fn keys_and_notes_stay() {
        for ty in [0x57u8, 0x58, 0x60, 0x73] {
            let mut f = story_field(&[ty, 0, 100, 0, 0, 0, 1]);
            f.listed[13] = ty;
            assert!(f.leave(true, true, 1).is_empty());
            assert!(on_floor(&f) && f.sol[12] == 0, "type {ty:#x}");
        }
    }

    #[test]
    fn the_first_free_place_then_the_next_merc() {
        // Hand 2 taken: the first vest pocket.
        let mut f = story_field(&PURIFIER);
        f.sol[12] = 0x38;
        f.leave(true, true, 1);
        assert_eq!((f.sol[84], f.sol[12]), (0x79, 0x38));
        // A small vest: pockets 7..11 are missing, so merc 1 gets it.
        let mut f = story_field(&PURIFIER);
        (f.sol[12], f.sol[0x48]) = (0x38, 0x31);
        let m1 = 0x200;
        (f.sol[m1 + 0x182], f.sol[m1 + 0x138], f.sol[m1 + 0x183], f.sol[m1 + 0x114], f.sol[m1 + 0x17A]) = (1, 1, 60, 101, 1);
        f.leave(true, true, 1);
        assert_eq!((f.sol[84], f.sol[m1 + 12]), (0, 0x79));
        // Both mercs have room: merc 0 (the first of the list) gets it.
        let mut f = story_field(&PURIFIER);
        (f.sol[m1 + 0x182], f.sol[m1 + 0x138], f.sol[m1 + 0x183], f.sol[m1 + 0x114], f.sol[m1 + 0x17A]) = (1, 1, 60, 101, 1);
        f.leave(true, true, 1);
        assert_eq!((f.sol[12], f.sol[m1 + 12]), (0x79, 0));
        // Vest 0x33: pockets 7..9 are there, 10 and 11 are not.
        let mut f = story_field(&PURIFIER);
        f.sol[0x48] = 0x33;
        for p in [1, 7, 8, 9] {
            f.sol[12 * p] = 0x38;
        }
        f.leave(true, true, 1);
        assert!(on_floor(&f) && f.sol[120] == 0 && f.story[0x1A] == 0, "no free place: it stays");
        // Vest 0x35, only pocket 11 free.
        let mut f = story_field(&PURIFIER);
        for p in [1, 7, 8, 9, 10] {
            f.sol[12 * p] = 0x38;
        }
        f.leave(true, true, 1);
        assert_eq!((f.sol[132], f.story[0x1A]), (0x79, 1));
    }

    #[test]
    fn each_story_item_and_its_flag() {
        let flags = [(0x79u8, Some(0x1A)), (0x86, Some(0x1B)), (0x5F, Some(0x1D)), (0x6E, Some(0x1C)), (0x77, None), (0x5E, None)];
        for (ty, flag) in flags {
            let mut f = story_field(&[ty, 0, 100, 0, 0, 0, 1]);
            f.leave(true, true, 1);
            assert_eq!(f.sol[12], ty);
            for (i, &b) in f.story.iter().enumerate() {
                assert_eq!(b, (Some(i) == flag) as u8, "type {ty:#x} flag {i:#x}");
            }
        }
        // A flag already set stays set; the item still goes.
        let mut f = story_field(&PURIFIER);
        f.story[0x1A] = 1;
        f.leave(true, true, 1);
        assert_eq!((f.sol[12], f.story[0x1A]), (0x79, 1));
    }

    #[test]
    fn pockets_by_vest() {
        assert!(!pocket_missing(0, 0, 1));
        assert!(pocket_missing(0, 0x31, 7) && !pocket_missing(0, 0x32, 8));
        assert!(pocket_missing(0, 0x32, 9) && !pocket_missing(0, 0x33, 9));
        assert!(pocket_missing(0, 0x33, 10) && !pocket_missing(0, 0x34, 10));
        assert!(pocket_missing(0, 0x34, 11) && !pocket_missing(0, 0x35, 11));
        assert!(!pocket_missing(8, 0, 11), "not a merc");
    }
}
