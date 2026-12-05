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
            let item = unsafe { s.add(self.k as usize * REC + e) };
            crate::sector::ja1_item_init(self.w, self.h, item, 0, 0);
        }
        if self.sb(0) == 0 && self.sb(12) != 0 {
            for o in 0..6 {
                self.sb_put(o, self.sb(12 + o));
                self.sb_put(12 + o, 0);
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
        let mut sol = vec![0u8; SOLDIERS_LEN];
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
