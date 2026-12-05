//! Morning stat changes (docs/spec/strategic.md "Morning stat changes"; C interface in docs/spec/port_api.md):
//! `ja1_stat_changes`. A child module of `ai`; host ops 282..287 go through `Ai`.
use super::damage::{get16, get8, put8};
use super::{Ai, Ja1World, Ja1Host, REC};

const SOLDIERS_LEN: usize = 48 * REC;
const PROGRESS_LEN: usize = 8 * 0x12;
const XP_BEGIN: i32 = 282;
const XP_COUNT: i32 = 283;
const XP_HEALTH_BAR: i32 = 284;
const XP_SALARY_MSG: i32 = 285;
const XP_END_STAT: i32 = 286;
const XP_END: i32 = 287;
/// Guard for the loops of the level steps (they end after at most 32,769 rounds, strategic.md "Level steps").
const LOOP_CAP: u32 = 1_000_000;

// soldier record offsets (defs/types.toml "soldier").
const SALARY: usize = 0x110;
const SALARY2: usize = 0x112;
const PROFILE_ID: usize = 0x179;
const DUTY: usize = 0x17E;
const IN_CUR_SECTOR: usize = 0x182;
const HP: usize = 0x183;
const HP_MAX: usize = 0x184;
const LEVEL: usize = 0x192;
const HEALED: usize = 0x19A;

/// Field offset and lowest value of stats 1..9.
fn field(stat: i32) -> (usize, i32) {
    match stat {
        1 => (HP, 15),
        2 => (0x18B, 1),
        3 => (0x18C, 1),
        4 => (0x18D, 1),
        5 => (0x18E, 0),
        6 => (0x18F, 0),
        7 => (0x190, 0),
        8 => (0x191, 0),
        _ => (LEVEL, 1),
    }
}

struct Ctx {
    w: *mut Ja1World,
    ai: Option<Ai>,
}

impl Ctx {
    fn sol(&self) -> *mut u8 {
        unsafe { (*self.w).soldiers }
    }
    fn s(&self, k: i32, off: usize) -> u8 {
        get8(self.sol(), SOLDIERS_LEN, k as i64 * REC as i64 + off as i64)
    }
    fn si(&self, k: i32, off: usize) -> i32 {
        self.s(k, off) as i8 as i32
    }
    fn s16(&self, k: i32, off: usize) -> i32 {
        get16(self.sol(), SOLDIERS_LEN, k as i64 * REC as i64 + off as i64) as i32
    }
    fn sput(&self, k: i32, off: usize, v: u8) {
        put8(self.sol(), SOLDIERS_LEN, k as i64 * REC as i64 + off as i64, v)
    }
    fn sput16(&self, k: i32, off: usize, v: i32) {
        self.sput(k, off, v as u8);
        self.sput(k, off + 1, (v >> 8) as u8);
    }
    fn op(&self, op: i32, args: &[i32]) {
        if let Some(a) = &self.ai {
            a.call(op, args);
        }
    }
    fn progress(&self, k: i32, stat: i32) -> i32 {
        let p = unsafe { (*self.w).stat_progress };
        get16(p, PROGRESS_LEN, k as i64 * 0x12 + (stat as i64 - 1) * 2) as i16 as i32
    }
    fn set_progress(&self, k: i32, stat: i32, v: i32) {
        let p = unsafe { (*self.w).stat_progress };
        let i = k as i64 * 0x12 + (stat as i64 - 1) * 2;
        put8(p, PROGRESS_LEN, i, v as u8);
        put8(p, PROGRESS_LEN, i + 1, (v >> 8) as u8);
    }
    fn mark(&self, k: i32, stat: i32) {
        let i = self.s(k, PROFILE_ID) as i64 * 10 + stat as i64;
        put8(unsafe { (*self.w).stat_changed }, crate::stat_changed_len(), i, 1);
    }

    /// Count (k, stat, d): stat 0 = salary2 (u16), else the field as a signed byte.
    fn count(&self, k: i32, stat: i32, d: i32) {
        let d = d as i16 as i32;
        if stat == 0 {
            let value = self.s16(k, SALARY2);
            self.op(XP_COUNT, &[k, 0, value, d]);
            self.sput16(k, SALARY2, value.wrapping_add(d));
        } else {
            let off = field(stat).0;
            let value = self.si(k, off);
            self.op(XP_COUNT, &[k, stat, value, d]);
            self.sput(k, off, value.wrapping_add(d) as u8);
        }
    }

    /// Level steps: returns (d, p).
    fn level_steps(v: i32, p: i32, top: i32) -> (i32, i32) {
        let mut d = 0i32;
        let mut p = p;
        let mut n = 0;
        if p < 0 {
            while (v + d) * -1000 >= p && n < LOOP_CAP {
                n += 1;
                let s = v + d;
                d = (d - 1) as i16 as i32;
                p = (p + s * 1000) as i16 as i32;
            }
        } else {
            while p >= (v + d) * 1000 && n < LOOP_CAP {
                n += 1;
                let s = v + d;
                d = (d + 1) as i16 as i32;
                p = (p - s * 1000) as i16 as i32;
            }
        }
        if v + d > top {
            d = top - v;
            p = 0;
        } else if v + d < 1 {
            d = 1 - v;
            p = 0;
        }
        (d as i16 as i32, p)
    }

    /// `rise` = the factor of a step up (1.13b 1.5; Gary's Roachburn Blood perks::roach_salary).
    fn salary_step(salary: i32, up: bool, rise: f64) -> i32 {
        let f = salary as f64;
        let x = if up { f * rise } else { f * 0.66666666666666663 } as i64;
        let u = x & 0xFFFF;
        let g = if u <= 500 {
            5
        } else if u <= 1000 {
            10
        } else if u <= 1500 {
            25
        } else if u <= 2500 {
            50
        } else if u <= 5000 {
            100
        } else if u <= 10000 {
            500
        } else {
            1000
        };
        let r = u % g;
        (((x - r).rem_euclid(65536) + (2 * r / g) * g) & 0xFFFF) as i32
    }

    /// Brown Noser (Insert #15515 part 9): the level of a live Bud in the team (the morning team: records 0..7 up to
    /// the first one not in the sector, as this loop), None = no Bud.
    fn bud_level(&self) -> Option<u8> {
        (0..8).take_while(|&j| self.s(j, IN_CUR_SECTOR) != 0)
            .find(|&j| self.s(j, PROFILE_ID) == crate::perks::BUD && self.s(j, HP) != 0)
            .map(|j| self.s(j, LEVEL))
    }

    fn stat_changes(&self) {
        for k in 0..8 {
            if self.s(k, IN_CUR_SECTOR) == 0 {
                break;
            }
            if self.s(k, HP) == 0 {
                continue;
            }
            // Insert #15349 part 3: Reuban (Murderer, joke preset) stops at 127 / level 20 (perks::murder_top), every
            // other merc and the fair preset at the retail 100 / 10.
            let (top, ltop) = if self.s(k, PROFILE_ID) == crate::perks::REUBAN && crate::perks::merc_perks_on() {
                crate::perks::murder_top()
            } else {
                (100, 10)
            };
            // Mod merc_perks (Insert #15515 part 2): Gary's Roachburn Blood, the levels he gains this morning (the
            // stat 9 Level steps below, run once more here because stats 1..8 come first) train 4 stats.
            let gary_up = match crate::perks::roach_train(self.s(k, PROFILE_ID), 8) {
                0 => 0,
                _ => Self::level_steps(self.si(k, LEVEL), self.progress(k, 9), ltop).0.max(0),
            };
            for stat in 1..=9 {
                self.op(XP_BEGIN, &[]);
                let mut p = self.progress(k, stat);
                let (off, lowest) = field(stat);
                // Fan fix F03 (#70 row 13, #2 row 15; changelog 1.15z "In case a merc finish a day in incapacitated
                // state (<15 HP), bug caused a wrong calculation of MaxHP", found by DarzaR). 1.13b clamps the
                // health step against the current health (+0x183): a merc below 15 gains maximum health and loses
                // his health progress. 1.15m (0x45C3D: +0x183 -> +0x184) clamps against the maximum health.
                let f03 = stat == 1 && crate::fanfix::on(3);
                let v = if f03 { self.si(k, HP_MAX) } else { self.si(k, off) };
                let mut d;
                if stat == 9 {
                    let (dd, pp) = Self::level_steps(v, p, ltop);
                    d = dd;
                    p = pp;
                } else {
                    d = p / 100;
                    p -= 100 * d;
                    if v + d > top {
                        d = top - v;
                        p = 0;
                    } else if v + d < lowest {
                        d = lowest - v;
                        p = 0;
                    }
                    // Mod merc_perks (Insert #15515 part 11): Ears' Master of None, practice stops at 75 (a stat
                    // already above keeps its value); health: the maximum health counts.
                    let at = if stat == 1 { self.si(k, HP_MAX).max(v) } else { v };
                    if let Some(cap) = crate::perks::none_top(self.s(k, PROFILE_ID), at) {
                        if at + d > cap {
                            d = cap - at;
                            p = 0;
                        }
                    }
                    d = d as i16 as i32;
                    let t = crate::perks::roach_train(self.s(k, PROFILE_ID), stat as u8) * gary_up;
                    if t > 0 {
                        // health: the top holds for the maximum health (the step adds d to both)
                        let at = if stat == 1 { self.si(k, HP_MAX).max(v) } else { v };
                        d += t.min(top - at - d).max(0);
                    }
                }
                self.set_progress(k, stat, p);
                if f03 {
                    // 1.15m 0x45F27..0x45F50 (signed bytes): floor = 15 - health; the count adds
                    // max(max(healed, floor) + step, floor) to the health, so it ends at 15 or more.
                    let floor = (lowest as u8).wrapping_sub(self.s(k, HP)) as i8;
                    self.sput(k, HP_MAX, (self.si(k, HP_MAX) + d) as u8);
                    let mut c = (self.s(k, HEALED) as i8).max(floor);
                    self.sput(k, HEALED, 0);
                    c = c.wrapping_add(d as u8 as i8).max(floor);
                    d = c as i32;
                } else if stat == 1 {
                    self.sput(k, HP_MAX, (self.si(k, HP_MAX) + d) as u8);
                    d = (d + self.s(k, HEALED) as i32) as i16 as i32;
                    self.sput(k, HEALED, 0);
                }
                if d != 0 {
                    self.mark(k, stat);
                }
                self.count(k, stat, d);
                // Mod merc_perks (#76 Insert #14893 part 2 item 4): after Wink's level step, a rank up swaps the balls
                // in his hands and vest pockets (worn at Rank II, spiked at Rank III; the condition stays).
                if stat == 9 && d > 0 && self.s(k, PROFILE_ID) == crate::perks::WINK {
                    let p = self.s(k, PROFILE_ID);
                    let (old, new) = (crate::perks::rank_of(p, v as u8), crate::perks::rank_of(p, self.s(k, LEVEL)));
                    for e in crate::perks::BALL_SWAP_PLACES {
                        let t = self.s(k, 12 * e);
                        self.sput(k, 12 * e, crate::perks::ball_swap(t, old, new));
                    }
                }
                if stat == 1 {
                    self.op(XP_HEALTH_BAR, &[k]);
                }
                if stat == 9 && d != 0 {
                    let up = d > 0;
                    for _ in 0..d.abs() {
                        // Mod merc_perks: Gary's Roachburn Blood (part 2), Bud's Loyal Pay + Teacher's Pets (part 9).
                        let rise = crate::perks::level_rise(self.s(k, PROFILE_ID), self.s(k, 0x19C), self.bud_level());
                        let sal = Self::salary_step(self.s16(k, SALARY), up, rise);
                        self.sput16(k, SALARY, sal);
                    }
                    let sal = self.s16(k, SALARY);
                    self.op(XP_SALARY_MSG, &[k, up as i32, self.si(k, LEVEL), sal]);
                    let salary = self.s16(k, SALARY);
                    let duty = self.s(k, DUTY);
                    let base = if duty == 1 || duty == 4 { (salary + 1) / 2 } else { salary };
                    let e = (base - self.s16(k, SALARY2)) as i16 as i32;
                    if e != 0 {
                        self.mark(k, 0);
                    }
                    self.count(k, 0, e);
                }
                self.op(XP_END_STAT, &[]);
            }
        }
        self.op(XP_END, &[]);
    }
}

#[no_mangle]
pub extern "C" fn ja1_stat_changes(w: *mut Ja1World, h: *const Ja1Host) {
    if w.is_null() || unsafe { (*w).soldiers.is_null() } {
        return;
    }
    let c = Ctx { w, ai: Ai::new(w, h, 0) };
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| c.stat_changes()));
}

#[cfg(test)]
mod roach_tests {
    use super::*;
    use crate::perks as pk;

    /// Insert #15515 part 2: Gary's Roachburn Blood in the morning step. Slot 0 Gary, slot 1 Ivan, both level 1 with
    /// level progress for `lv` new levels: Gary gains 2 health, 3 agility, 3 dexterity, 5 marksmanship per level (the
    /// top 100 holds, health max too) and his pay steps x 1.75; Ivan and the mod off: 1.13b. A level loss: no bonus.
    #[test]
    fn roach_morning() {
        let _g = pk::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
        let mut sol = vec![0u8; SOLDIERS_LEN];
        let mut sp = vec![0u8; PROGRESS_LEN];
        let mut chg = vec![0u8; crate::stat_changed_len()];
        w.soldiers = sol.as_mut_ptr();
        w.stat_progress = sp.as_mut_ptr();
        w.stat_changed = chg.as_mut_ptr();
        let wp: *mut Ja1World = &mut *w;
        // (hp, hp max, agility, dexterity, marksmanship, level, salary)
        let mut run = |on: bool, lv_prog: i16, mrk: u8, hpm: u8| -> Vec<(u8, u8, u8, u8, u8, u8, u16)> {
            pk::merc_perks_set(on);
            sp.fill(0);
            sol.fill(0);
            for (k, p) in [pk::GARY, pk::IVAN].into_iter().enumerate() {
                let b = k * REC;
                (sol[b + IN_CUR_SECTOR], sol[b + HP], sol[b + HP_MAX], sol[b + PROFILE_ID]) = (1, 80, hpm, p);
                (sol[b + 0x18B], sol[b + 0x18C], sol[b + 0x191], sol[b + LEVEL]) = (60, 59, mrk, 1);
                (sol[b + SALARY], sol[b + SALARY + 1]) = (315u16.to_le_bytes()[0], 315u16.to_le_bytes()[1]);
                (sp[k * 0x12 + 16], sp[k * 0x12 + 17]) = (lv_prog.to_le_bytes()[0], lv_prog.to_le_bytes()[1]);
            }
            ja1_stat_changes(wp, std::ptr::null());
            pk::merc_perks_set(false);
            (0..2).map(|k| {
                let b = k * REC;
                (sol[b + HP], sol[b + HP_MAX], sol[b + 0x18B], sol[b + 0x18C], sol[b + 0x191], sol[b + LEVEL],
                 u16::from_le_bytes([sol[b + SALARY], sol[b + SALARY + 1]]))
            }).collect()
        };
        let one = run(true, 1000, 67, 80);
        assert_eq!(one[0], (82, 82, 63, 62, 72, 2, 550), "Gary 1 level: 315 x 1.75 = 551 -> 550");
        assert_eq!(one[1], (80, 80, 60, 59, 67, 2, 470), "Ivan: 1.13b");
        assert_eq!(run(false, 1000, 67, 80)[0], (80, 80, 60, 59, 67, 2, 470), "mod off: 1.13b");
        let two = run(true, 3000, 98, 99);
        assert_eq!((two[0].1, two[0].2, two[0].4, two[0].5), (100, 66, 100, 3), "2 levels; tops 100 hold");
        assert_eq!(run(true, -1, 67, 80)[0].2, 60, "a level loss: no training");
    }
}

#[cfg(test)]
mod murder_cap_tests {
    use super::*;
    use crate::perks as pk;

    /// Insert #15349 part 3: the morning step keeps Reuban (joke preset) up to 127 / level 20, every other merc and the
    /// fair preset at 100 / 10. Marksmanship (stat 8, 0x191) and level (stat 9) with progress past the tops.
    #[test]
    fn murder_morning_caps() {
        let _g = pk::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
        let mut sol = vec![0u8; SOLDIERS_LEN];
        let mut sp = vec![0u8; PROGRESS_LEN];
        w.soldiers = sol.as_mut_ptr();
        w.stat_progress = sp.as_mut_ptr();
        let wp: *mut Ja1World = &mut *w;
        let mut run = |joke: bool| -> Vec<(u8, u8)> {
            pk::merc_perks_set(true);
            pk::joke_traits_set(joke);
            sp.fill(0);
            for (k, p) in [pk::REUBAN, pk::IVAN].into_iter().enumerate() {
                let b = k * REC;
                (sol[b + IN_CUR_SECTOR], sol[b + HP], sol[b + HP_MAX], sol[b + PROFILE_ID]) = (1, 50, 50, p);
                (sol[b + 0x191], sol[b + LEVEL]) = (98, 9);
                // marksmanship + 40, level progress 30000
                (sp[k * 0x12 + 14], sp[k * 0x12 + 15]) = (0xA0, 0x0F);
                (sp[k * 0x12 + 16], sp[k * 0x12 + 17]) = (0x30, 0x75);
            }
            ja1_stat_changes(wp, std::ptr::null());
            let got = (0..2).map(|k| (sol[k * REC + 0x191], sol[k * REC + LEVEL])).collect();
            pk::joke_traits_set(false);
            pk::merc_perks_set(false);
            got
        };
        assert_eq!(run(true), vec![(127, 12), (100, 10)], "joke: Reuban 98 + 40 -> 127; level 9 + 30000 (9000 + 10000 + 11000) -> 12; Ivan 100 / 10");
        assert_eq!(run(false), vec![(100, 10), (100, 10)], "fair: retail tops");
    }
}
