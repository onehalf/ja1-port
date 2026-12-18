//! A merc joins the team (docs/spec/strategic.md "A merc joins the team"; C interface `ja1_merc_join`). A child
//! module of `ai`: the host random goes through `Ai`, the item reset is that of `sector` (sector_start.md).
use super::damage::{get16, get8, put16, put8};
use super::{Ai, Ja1Host, Ja1World, REC};

const SOLDIERS_LEN: usize = 48 * REC;
const PROFILE: i64 = 0x5A;
use crate::perks::{BALL_PLACES, BALL_VEST_NEED};

fn profiles_len() -> usize {
    crate::profile_table() * 0x5A
}
const PROGRESS_LEN: usize = 8 * 0x12;

const IN_CUR_SECTOR: usize = 0x182;
const HP_MAX: usize = 0x184;
const LEVEL: usize = 0x192;
const STATUS: usize = 0x19B;

/// Profile byte -> soldier byte (step 5).
const COPIES: [(usize, usize); 13] = [
    (0x18A, 0x2B), (0x18B, 0x2C), (0x18C, 0x42), (0x18D, 0x2E), (0x18E, 0x40), (0x18F, 0x43), (0x190, 0x41),
    (0x191, 0x2D), (0x192, 0x44), (0x19B, 0x4A), (0x19C, 0x2F), (0x17C, 0x49), (0x17B, 0x48),
];
/// The stat fields of the practice start (step 7).
const STATS: [usize; 8] = [HP_MAX, 0x18B, 0x18C, 0x18D, 0x18E, 0x18F, 0x190, 0x191];

struct Join {
    w: *mut Ja1World,
    h: *const Ja1Host,
    a: Ai,
    k: i64,
}

impl Join {
    fn sb(&self, off: usize) -> u8 {
        get8(unsafe { (*self.w).soldiers }, SOLDIERS_LEN, self.k * REC as i64 + off as i64)
    }
    fn sb_put(&self, off: usize, v: u8) {
        put8(unsafe { (*self.w).soldiers }, SOLDIERS_LEN, self.k * REC as i64 + off as i64, v)
    }
    fn prog(&self, i: i64) -> u16 {
        get16(unsafe { (*self.w).stat_progress }, PROGRESS_LEN, self.k * 0x12 + 2 * i)
    }
    fn prog_put(&self, i: i64, v: u16) {
        put16(unsafe { (*self.w).stat_progress }, PROGRESS_LEN, self.k * 0x12 + 2 * i, v)
    }
    fn item_type(&self, t: u8, off: i64) -> u8 {
        get8(unsafe { (*self.w).item_types }, crate::perks::item_types_len(), t as i64 * 12 + off)
    }

    fn practice_start(&self) {
        self.prog_put(8, 0);
        for (i, &f) in STATS.iter().enumerate() {
            let i = i as i64;
            match self.sb(STATUS) {
                0 => self.prog_put(i, 0),
                1 => {
                    if self.sb(f) >= 100 {
                        self.prog_put(i, 0);
                    } else {
                        let r = self.a.random(100) as u16;
                        self.prog_put(i, r);
                        if (self.sb(LEVEL) as i8) < 10 {
                            self.prog_put(8, self.prog(8).wrapping_add(r));
                        }
                    }
                }
                2 => {
                    if self.sb(f) == 0 {
                        self.prog_put(i, 0);
                    } else {
                        let r = self.a.random(100) as u16;
                        self.prog_put(i, r.wrapping_neg());
                        if (self.sb(LEVEL) as i8) > 1 {
                            self.prog_put(8, self.prog(8).wrapping_sub(r));
                        }
                    }
                }
                _ => return,
            }
        }
    }

    fn join(&self, p: i32) {
        let pr = unsafe { (*self.w).profiles };
        let pb = |off: usize| get8(pr, profiles_len(), p as i64 * PROFILE + off as i64);
        for j in 0..0x5A {
            let c = pb(j);
            self.sb_put(0x16E + j, c);
            if c == 0 {
                break;
            }
        }
        self.sb_put(0x17A, self.k as u8);
        self.sb_put(0x179, p as u8);
        for o in [0x16A, 0x16B, 0x16C, 0x194] {
            self.sb_put(o, 0);
        }
        self.sb_put(IN_CUR_SECTOR, 1);
        let salary = get16(pr, profiles_len(), p as i64 * PROFILE + 0x28);
        let s = unsafe { (*self.w).soldiers };
        put16(s, SOLDIERS_LEN, self.k * REC as i64 + 0x112, salary);
        put16(s, SOLDIERS_LEN, self.k * REC as i64 + 0x110, salary);
        self.sb_put(0x183, pb(0x2A));
        self.sb_put(HP_MAX, self.sb(0x183));
        for (so, po) in COPIES {
            self.sb_put(so, pb(po));
        }
        self.sb_put(0x1DA, 0x40);
        for o in [0x1D9, 0x1B1, 0x17E, 0x185, 0x188, 0x19A] {
            self.sb_put(o, 0);
        }
        put16(s, SOLDIERS_LEN, self.k * REC as i64 + 0x10C, 0);
        self.sb_put(0x18A, 100);
        self.practice_start();
        for i in 0..12usize {
            let e = 12 * i;
            let t = if i < 10 { pb(0x50 + i) } else { 0 };
            self.sb_put(e, t);
            if t == 0 {
                self.sb_put(e + 1, 0);
                self.sb_put(e + 2, 0);
            } else {
                let qty = if self.item_type(t, 6) == 1 { self.item_type(t, 5) } else { 1 };
                self.sb_put(e + 1, qty);
                self.sb_put(e + 2, if t == 0x6F { 20 } else { 100 });
            }
            if crate::guns::stale_mark(self.sb(e + 8)) {
                self.sb_put(e + 8, 0); // Insert #16242 part 3: no mark of the Uzi of a merc who left
            }
            if let Some(b) = crate::ammo::cleared([9, 10, 11].map(|o| self.sb(e + o))) {
                (0..3).for_each(|o| self.sb_put(e + 9 + o, b[o])); // and not the rounds of his gun
            }
            let item = unsafe { s.add(self.k as usize * REC + e) };
            crate::sector::ja1_item_init(self.w, self.h, item, 0, 0);
        }
        // Insert #16302 (mod more_guns), Insert #16326 part 12
        let mut marks = crate::guns::kit_marks(p, &std::array::from_fn(|i| self.sb(12 * i)));
        // Mod ammo_types: the rounds that are stored with the guns that he took along.
        let mut rounds: [Option<[u8; 3]>; 10] =
            std::array::from_fn(|i| crate::ammo::take_back([0, p as u8, i as u8]).filter(|_| (1..=14).contains(&self.sb(12 * i))));
        if self.sb(0) == 0 && self.sb(12) != 0 {
            for o in 0..6 {
                self.sb_put(o, self.sb(12 + o));
                self.sb_put(12 + o, 0);
            }
            marks.swap(0, 1); // the move copies only 6 bytes of the entry
            rounds.swap(0, 1);
        }
        for (i, b) in rounds.iter().enumerate().filter_map(|(i, b)| Some((i, (*b)?))) {
            (0..3).for_each(|o| self.sb_put(12 * i + 9 + o, b[o]));
        }
        for (i, &b8) in marks.iter().enumerate().filter(|m| *m.1 != 0) {
            // Mod ammo_types: the byte of an ammo box is its type (condition), not a mark.
            let t = self.sb(12 * i);
            if !crate::ammo::is_box(t) || crate::ammo::kind(t, b8) != 0 {
                self.sb_put(12 * i + crate::ammo::left_byte(t), b8);
            }
        }
        self.give_ball(p);
    }

    /// Mod merc_perks baseball (Insert #14788): Wink joins with one baseball (count 1, condition 100) in the first
    /// empty place of BALL_PLACES (a vest pocket only when his vest has it, inventory.md "missing"); no empty place =
    /// no ball. Mod off or another merc: nothing (the retail join).
    fn give_ball(&self, p: i32) {
        if !crate::perks::merc_perks_on() || p != crate::perks::WINK as i32 {
            return;
        }
        let free = |e: usize| self.sb(12 * e) == 0 && (e < 7 || self.sb(0x48) >= BALL_VEST_NEED[e - 7]);
        if let Some(e) = BALL_PLACES.iter().copied().find(|&e| free(e)) {
            self.sb_put(12 * e, crate::perks::BALL);
            self.sb_put(12 * e + 1, 1);
            self.sb_put(12 * e + 2, 100);
        }
    }
}

/// The entry point: returns the team slot k of the new merc, or −1 (a full team, a profile with no record (0..63, mod
/// `dg_mercs`: also 67..76; lib.rs has_profile), missing
/// buffers: nothing changes).
#[no_mangle]
pub extern "C" fn ja1_merc_join(w: *mut Ja1World, h: *const Ja1Host, profile: i32) -> i32 {
    // SPEC GAP: a null world or a null soldier, profile, stat progress or item type buffer does nothing.
    if w.is_null() || !crate::has_profile(profile) {
        return -1;
    }
    unsafe {
        if (*w).soldiers.is_null() || (*w).profiles.is_null() || (*w).stat_progress.is_null() || (*w).item_types.is_null()
        {
            return -1;
        }
    }
    let s = unsafe { (*w).soldiers };
    let k = (0..8).take_while(|&k| get8(s, SOLDIERS_LEN, k * REC as i64 + IN_CUR_SECTOR as i64) != 0).count() as i64;
    if k >= 8 {
        return -1;
    }
    let Some(a) = Ai::new(w, h, 0) else { return -1 };
    crate::perks::slot_join(k as usize); // mod merc_perks: clean per-slot port state for the new merc
    let j = Join { w, h, a, k };
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| j.join(profile))) {
        Ok(()) => k as i32,
        Err(_) => -1,
    }
}

#[cfg(test)]
mod ball_tests {
    use super::*;

    unsafe extern "C" fn no_ops(_c: *mut std::os::raw::c_void, _op: i32, _a: *const i32, _n: i32, _o: *mut u8,
                                _os: i32) -> u32 {
        0
    }

    /// The 12 entry types of the merc that joins as profile `p` with kit `kit` (places 0..9) and vest `vest`.
    fn joined(p: usize, kit: [u8; 10]) -> [u8; 12] {
        let sol = joined_sol(p, kit);
        std::array::from_fn(|e| sol[12 * e])
    }

    fn joined_sol(p: usize, kit: [u8; 10]) -> Vec<u8> {
        joined_over(p, kit, 0)
    }

    /// As `joined_sol`; byte +8 of the hand place holds `b8` before the merc joins.
    fn joined_over(p: usize, kit: [u8; 10], b8: u8) -> Vec<u8> {
        let mut sol = vec![0u8; SOLDIERS_LEN];
        sol[8] = b8;
        let mut prof = vec![0u8; 77 * PROFILE as usize];
        prof[p * PROFILE as usize] = b'W';
        prof[p * PROFILE as usize + 0x50..p * PROFILE as usize + 0x5A].copy_from_slice(&kit);
        let mut prog = vec![0u8; 0x400];
        let mut it = vec![0u8; 137 * 12];
        it[12 * 0x88..12 * 0x88 + 12].copy_from_slice(&[0, 0, 0x95, 1, 0x88, 4, 4, 0, 0, 0, 0, 8]);
        let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
        w.soldiers = sol.as_mut_ptr();
        w.profiles = prof.as_mut_ptr();
        w.stat_progress = prog.as_mut_ptr() as _;
        w.item_types = it.as_ptr();
        let h = Ja1Host { ctx: std::ptr::null_mut(), random: None, call: Some(no_ops), host_ops: !0 };
        assert_eq!(ja1_merc_join(&mut *w, &h, p as i32), 0);
        sol
    }

    /// Insert #14910 Part B edge "hired mid-day": the merc who joins slot 0 starts with alone count 0 and Dug In
    /// "stepped", not the state of the merc who held slot 0 before; mod off: no change.
    #[test]
    fn join_starts_clean_perk_slot_state() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut got = vec![];
        for on in [true, false] {
            crate::perks::merc_perks_set(true);
            crate::perks::alone_set(&[2, 1]);
            crate::perks::dug_set(&[0, 0]);
            crate::perks::merc_perks_set(on);
            joined(crate::perks::TURTLE as usize, [0; 10]);
            got.push((crate::perks::alone_bytes()[..2].to_vec(), crate::perks::dug_bytes()[..2].to_vec()));
        }
        crate::perks::merc_perks_set(true);
        crate::perks::alone_set(&[]);
        crate::perks::dug_set(&[]);
        crate::perks::merc_perks_set(false);
        assert_eq!(got, vec![(vec![0, 1], vec![3, 0]), (vec![2, 1], vec![0, 0])]);
    }

    /// Insert #16242 part 3: the Beretta of a new merc is no Uzi when the place held one before; another byte stays.
    #[test]
    fn join_leaves_no_uzi_mark() {
        let kit = [3, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old = crate::fanfix::extra_mask();
        let m = crate::guns::UZI_MARK;
        for (on, b8, after) in [(true, m, 0), (true, 55, 55), (false, m, m)] {
            crate::fanfix::extra_set(if on { 1 << (crate::guns::BURST - 1) } else { 0 });
            let s = joined_over(8, kit, b8);
            assert_eq!((s[0], s[8]), (3, after), "on {on}, byte {b8}");
        }
        crate::fanfix::extra_set(old);
    }

    /// Insert #16302: each of the 13 mercs of `guns::KITS` joins with his new gun, the kit gun in place 0 or 1; the type,
    /// the rounds and the condition are those of the retail kit. Off = the retail record. Mike's Uzi needs `burst` too.
    #[test]
    fn start_kits_hold_the_new_guns() {
        use crate::guns::*;
        let want = [(22, 10, "Remington 700"), (31, 3, "Uzi 9mm"), (9, 3, "MP5"), (30, 3, "MP5"),
                    (39, 2, "Thompson"), (38, 2, "Thompson"), (11, 4, "Python"), (51, 4, "Python"),
                    (18, 1, "Winchester 66"), (34, 1, "Winchester 66"), (33, 1, "Sharps"), (10, 1, "Sharps"),
                    (48, 1, "Sharps")];
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old = crate::fanfix::extra_mask();
        let bit = |x: u32| 1u64 << (x - 1);
        let all = bit(GUN_ROLES) | bit(BURST) | bit(MORE_GUNS);
        let mut changed = vec![];
        for p in 0..64usize {
            for base in 1..=14u8 {
                for place in [0, 1] {
                    let mut kit = [0, 0, 0, 0, 42, 0, 0x32, 56, 0, 0];
                    kit[place] = base;
                    crate::fanfix::extra_set(0);
                    let off = joined_sol(p, kit);
                    assert_eq!(off[8], 0);
                    for mask in [bit(GUN_ROLES) | bit(BURST), bit(BURST) | bit(MORE_GUNS)] {
                        crate::fanfix::extra_set(mask);
                        assert_eq!(joined_sol(p, kit), off, "profile {p}: a new gun without its switches");
                    }
                    crate::fanfix::extra_set(all);
                    let on = joined_sol(p, kit);
                    let w = want.iter().find(|w| (w.0, w.1) == (p, base as i32));
                    assert_eq!(of(on[0], on[8]).map(|g| g.name), w.map(|w| w.2), "profile {p}, gun {base}");
                    assert!(!burst_set(on[0], on[8]) && !is_modified(on[0], on[8]));
                    let mut rest = on.clone();
                    rest[8] = 0;
                    assert_eq!(rest, off, "profile {p}: more than the mark changed");
                    if w.is_some() && place == 0 {
                        changed.push(p);
                    }
                }
            }
        }
        assert_eq!(changed.len(), want.len());
        // the Deadly Games mercs keep their kits
        assert!((64..77).all(|p| (1..15).all(|b| kit_gun(p, &[b; 10]).is_none())));
        // Mike: the M14 in the second hand stays; with no Uzi he keeps the Beretta. A second .38 stays retail.
        let mike = [3, 10, 0, 0, 42, 0, 0, 0, 0, 0];
        let s = joined_sol(31, mike);
        assert_eq!((s[0], of(s[0], s[8]).map(|g| g.name), s[12], s[20]), (3, Some("Uzi 9mm"), 10, 0));
        let s = joined_sol(18, [74, 1, 0, 0, 42, 0, 0, 1, 0, 0]);
        assert_eq!((s[8], of(s[12], s[20]).map(|g| g.name), s[92]), (0, Some("Winchester 66"), 0));
        crate::fanfix::extra_set(bit(GUN_ROLES) | bit(MORE_GUNS));
        assert_eq!(joined_sol(31, mike)[8], 0);
        crate::fanfix::extra_set(old);
    }

    /// Insert #16326 part 12: a merc who leaves with guns of ours and is hired again brings the same guns; his start gun
    /// does not replace another gun. A merc who never left gets his start kit. No game from the front-end = retail.
    #[test]
    fn a_merc_hired_again_brings_his_guns() {
        use crate::guns::*;
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old = crate::fanfix::extra_mask();
        let all = [GUN_ROLES, BURST, MORE_GUNS].iter().fold(0u64, |m, &x| m | 1 << (x - 1));
        // merc `p` leaves with `bag` (place, type, byte +8) and joins again: the types and bytes +8 of places 0..4
        let again = |p: usize, bag: &[(usize, u8, u8)], leave: u64, join: u64| {
            let mut sol = vec![0u8; SOLDIERS_LEN];
            let mut prof = vec![0u8; 77 * PROFILE as usize];
            let mut prog = vec![0u8; 0x400];
            let it = vec![0u8; 137 * 12];
            prof[p * PROFILE as usize] = b'D';
            sol[0x179] = p as u8;
            sol[IN_CUR_SECTOR] = 1;
            for &(i, t, b8) in bag {
                (sol[12 * i], sol[12 * i + 1], sol[12 * i + 2], sol[12 * i + 8]) = (t, 3, 50, b8);
            }
            let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
            w.soldiers = sol.as_mut_ptr();
            w.profiles = prof.as_mut_ptr();
            w.stat_progress = prog.as_mut_ptr() as _;
            w.item_types = it.as_ptr();
            let h = Ja1Host { ctx: std::ptr::null_mut(), random: None, call: Some(no_ops), host_ops: !0 };
            crate::fanfix::extra_set(leave);
            crate::ai::pay::ja1_merc_leaves(&mut *w, &h, 0, 1);
            for e in 0..12 {
                sol[12 * e + 8] = 0; // another merc had the slot
            }
            crate::fanfix::extra_set(join);
            assert_eq!(ja1_merc_join(&mut *w, &h, p as i32), 0);
            std::array::from_fn::<_, 4, _>(|e| (sol[12 * e], sol[12 * e + 8]))
        };
        let (lever, modified) = (mark_of(2, false), mark_of(6, true));
        let r = (0, 0);
        left_set(vec![]);
        for (leave, join) in [(all, all), (0, all), (all, 0)] {
            // Ivan (start gun: the Winchester 66, base .38) leaves with a .38, a Modified MP5, an Uzi set to burst, an M14
            assert_eq!(again(18, &[(0, 1, 0), (1, 3, modified), (2, 3, BURST_MARK), (3, 10, 0)], leave, join),
                       [(1, 0), (3, modified), (3, UZI_MARK), (10, 0)], "{leave:x} {join:x}");
            // the hand is empty: the gun of place 1 goes to it with its mark; his Winchester 66 stays in place 2
            assert_eq!(again(18, &[(1, 3, UZI_MARK), (2, 1, lever)], leave, join), [(3, UZI_MARK), r, (1, lever), r]);
            // Ice too; his entry is his own
            assert_eq!(again(34, &[(0, 1, lever), (1, 1, 0)], leave, join), [(1, lever), (1, 0), r, r]);
        }
        assert_eq!(left().iter().map(|e| e.0).collect::<Vec<_>>(), [18, 34]);
        // Mod ammo_types: the box that he takes along keeps its type (the first box; the kit holds one). The second box of
        // a stack does not count. Switch off = a normal box, and the table keeps the type for a later run.
        let (nums, rounds) = (std::cell::Cell::new([0u8; 2]), std::cell::Cell::new([0u8; 3]));
        let mut weapons = vec![0u8; 256 * 6];
        weapons[6 * 3 + 1] = 0x38;
        let ammo = |leave: u64, join: u64, first: u8, second: u8| {
            let mut sol = vec![0u8; SOLDIERS_LEN];
            let mut prof = vec![0u8; 77 * PROFILE as usize];
            let mut prog = vec![0u8; 0x400];
            let mut it = vec![0u8; 137 * 12];
            it[12 * 0x38 + 6] = 5;
            (sol[0x179], sol[IN_CUR_SECTOR]) = (9, 1);
            prof[9 * PROFILE as usize] = b'D';
            (sol[12], sol[13], sol[14], sol[20]) = (3, 3, 50, 0);
            (sol[24], sol[25], sol[26], sol[32]) = (0x38, 2, first, second);
            sol[21] = crate::ammo::IN_GUN + crate::ammo::AP; // the gun
            (sol[22], sol[23]) = (nums.get()[0], nums.get()[1]);
            let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
            (w.soldiers, w.profiles, w.stat_progress, w.item_types, w.weapons) = (sol.as_mut_ptr(), prof.as_mut_ptr(), prog.as_mut_ptr() as _, it.as_ptr(), weapons.as_ptr());
            let h = Ja1Host { ctx: std::ptr::null_mut(), random: None, call: Some(no_ops), host_ops: !0 };
            crate::fanfix::extra_set(leave);
            crate::ai::pay::ja1_merc_leaves(&mut *w, &h, 0, 1);
            sol[32] = 0;
            crate::fanfix::extra_set(join);
            assert_eq!(ja1_merc_join(&mut *w, &h, 9), 0);
            assert_eq!((1..12).all(|e| (9..12).all(|o| sol[12 * e + o] == 0)), join != 0, "the rounds in a gun of the merc before (all 3 bytes)");
            rounds.set([sol[9], sol[10], sol[11]]); // (the gun goes into his hand)
            (sol[24], sol[25], sol[26], sol[32])
        };
        crate::ammo::table_set(Default::default());
        let types = 1u64 << (crate::ammo::AMMO_TYPES - 1);
        let was = left();
        for (leave, join, first, second, want) in
            [(types, types, 11, 80, 11), (types, types, 12, 11, 12), (types, types, 90, 11, 100), (0, types, 12, 0, 12), (types, 0, 11, 11, 100), (0, 0, 11, 12, 100)] {
            assert_eq!(ammo(leave, join, first, second), (0x38, 1, want, 0), "{leave:x} {join:x} {first} {second}");
        }
        // His gun had 3 armour piercing rounds and 4 stored hollow point ones: it comes back full of normal rounds, and both
        // are stored with it. A run with the switch off in between loses nothing, and the table keeps the row until he is back.
        let row = |kind, n| crate::ammo::Stored { num: 2, ammo: 0x38, kind, n };
        for leave in [types, 0] {
            nums.set([201, 2]);
            crate::ammo::table_set(crate::ammo::Kept { stored: vec![row(12, 4)], away: vec![] });
            ammo(leave, types, 100, 0);
            assert_eq!(rounds.get(), [0, 201, 2]);
            assert_eq!(crate::ammo::table(), crate::ammo::Kept { stored: vec![row(12, 4), row(11, 3)], away: vec![] });
        }
        crate::ammo::table_set(Default::default());
        left_set(was);
        // a byte that is no mark, a mark of another gun and a trapped item give nothing
        assert_eq!(again(18, &[(0, 1, 55), (1, 10, lever), (2, 1, 200), (3, 1, 0x66)], all, all), [(1, 0), (10, 0), (1, 0), (1, 0)], "0x66 = the Snub of old saves");
        left_set(vec![(18, [0; 10])]);
        crate::fanfix::extra_set(all);
        assert_eq!(joined_sol(34, [1, 0, 0, 0, 0, 0, 0, 0, 0, 0])[8], lever, "Ice never left");
        *left_lock() = None;
        assert_eq!(again(8, &[(0, 3, UZI_MARK)], 0, 0)[0], (3, 0), "the rules alone = 1.13b");
        assert!(left().is_empty());
        crate::fanfix::extra_set(old);
    }

    /// Insert #14788 + #14895: Wink (kit of 1.13b: gun in place 1, ear item 0x2A in place 4, vest 0x32) joins with the
    /// baseball in the second hand (place 1, empty after the gun moves to hand 0); with both hands full it goes to vest
    /// pocket 7; another merc or mod off gets none. Never the eyes place 3 or the ear place 4.
    #[test]
    fn wink_joins_with_a_baseball() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let wink = crate::perks::WINK as usize;
        let kit = [0, 1, 0, 0, 42, 0, 0x32, 0, 0, 0];
        crate::perks::merc_perks_set(true);
        let (on, hands, other) = (joined(wink, kit), joined(wink, [5, 1, 0, 0, 42, 0, 0x32, 0, 0, 0]), joined(8, kit));
        crate::perks::merc_perks_set(false);
        let off = joined(wink, kit);
        assert_eq!(on, [1, 0x88, 0, 0, 42, 0, 0x32, 0, 0, 0, 0, 0]);
        assert_eq!(hands, [5, 1, 0, 0, 42, 0, 0x32, 0x88, 0, 0, 0, 0]);
        assert_eq!(other, [1, 0, 0, 0, 42, 0, 0x32, 0, 0, 0, 0, 0]);
        assert_eq!(off, other);
        // count 1, condition 100; hands full + no vest = no pocket = no ball; vest 0x32 has pockets 7 + 8 only
        // (place 9 needs 0x33)
        crate::perks::merc_perks_set(true);
        let s = joined_sol(wink, kit);
        let bare = joined(wink, [5, 1, 0, 0, 42, 0, 0, 0, 0, 0]);
        let small = joined(wink, [5, 1, 0, 0, 42, 0, 0x32, 9, 9, 0]);
        crate::perks::merc_perks_set(false);
        assert_eq!(s[12..15], [0x88, 1, 100]);
        assert!(bare.iter().chain(&small).all(|&i| i != 0x88), "no free place: no ball {bare:?} {small:?}");
        assert!(!BALL_PLACES.iter().any(|&e| (2..7).contains(&e)), "head/eyes/ear/body/vest places take no ball");
    }
}
