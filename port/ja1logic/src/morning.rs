//! Back on duty and profile sync (docs/spec/strategic.md "Back on duty", "Profiles take the team's stats";
//! C interface in docs/spec/port_api.md): `ja1_duty_wake`, `ja1_profile_sync`. No host ops.
use super::damage::{get16, get8, put16, put8};
use super::{Ja1Host, Ja1World, REC};

const SOLDIERS_LEN: usize = 48 * REC;
const PROFILE: usize = 0x5A;
fn profiles_len() -> usize {
    crate::profile_table() * PROFILE
}

const SALARY: usize = 0x110;
const SALARY2: usize = 0x112;
const PROFILE_ID: usize = 0x179;
const DUTY: usize = 0x17E;
const IN_CUR_SECTOR: usize = 0x182;
const HP: usize = 0x183;
const HP_MAX: usize = 0x184;
const WOUNDS: usize = 0x185;
const LEVEL: usize = 0x192;

fn base(k: i64) -> i64 {
    k * REC as i64
}

/// (soldier offset, profile offset) of the copied stats.
const COPY: [(usize, usize); 9] = [
    (LEVEL, 0x44),
    (HP_MAX, 0x2A),
    (0x18B, 0x2C),
    (0x18C, 0x42),
    (0x18D, 0x2E),
    (0x18E, 0x40),
    (0x190, 0x41),
    (0x191, 0x2D),
    (0x18F, 0x43),
];

fn duty_wake(w: *mut Ja1World) {
    let sol = unsafe { (*w).soldiers };
    let g = unsafe { (*w).duty7_merc };
    if g < 0x40 && get8(sol, SOLDIERS_LEN, base(g as i64) + DUTY as i64) == 7 && (g as usize) < 48 {
        put8(sol, SOLDIERS_LEN, base(g as i64) + DUTY as i64, 0);
        unsafe { (*w).duty7_merc = 0x40 };
    }
    // Healed: signed hpMax - signed hp equals the signed wounds byte (integers, no wrap).
    let healed = |k: i64| {
        let g = |o: usize| get8(sol, SOLDIERS_LEN, base(k) + o as i64) as i8 as i32;
        g(HP_MAX) - g(HP) == g(WOUNDS)
    };
    let duty = |k: i64| get8(sol, SOLDIERS_LEN, base(k) + DUTY as i64);
    for k in 0..8i64 {
        if duty(k) == 4 && healed(k) {
            let s = get16(sol, SOLDIERS_LEN, base(k) + SALARY as i64);
            put16(sol, SOLDIERS_LEN, base(k) + SALARY2 as i64, s);
            unsafe { (*w).team_on_duty = (*w).team_on_duty.wrapping_add(1) };
            put8(sol, SOLDIERS_LEN, base(k) + DUTY as i64, 0);
        }
    }
    if (0..8i64).any(|k| duty(k) == 4) {
        return;
    }
    for k in 0..8i64 {
        if duty(k) == 3 && healed(k) {
            unsafe { (*w).team_on_duty = (*w).team_on_duty.wrapping_add(1) };
            put8(sol, SOLDIERS_LEN, base(k) + DUTY as i64, 0);
        }
    }
}

fn profile_sync(w: *mut Ja1World) {
    let sol = unsafe { (*w).soldiers };
    let prof = unsafe { (*w).profiles };
    for k in 0..8i64 {
        let b = base(k);
        if get8(sol, SOLDIERS_LEN, b + IN_CUR_SECTOR as i64) == 0 {
            continue;
        }
        let p = get8(sol, SOLDIERS_LEN, b + PROFILE_ID as i64) as i64;
        if p >= 64 {
            continue;
        }
        let pb = p * PROFILE as i64;
        put16(prof, profiles_len(), pb + 0x28, get16(sol, SOLDIERS_LEN, b + SALARY as i64));
        for (so, po) in COPY {
            put8(prof, profiles_len(), pb + po as i64, get8(sol, SOLDIERS_LEN, b + so as i64));
        }
    }
}

/// Mod merc_perks, Lab Rat (perks.rs lab_roll): `apply` = false: the start of the morning takes yesterday's dose
/// (day - 1: the sunrise comes after the morning) off Larry's stat; the record lost what a critical hit took since, so
/// record - dose keeps that loss. A record equal to its profile byte holds no dose (Larry was away from the sector at
/// the last profile sync, or hired since). `apply` = true: after the profile sync Larry (in the sector, so his profile
/// holds his base) gets today's dose.
pub(crate) fn lab_rat(w: *mut Ja1World, apply: bool) {
    if !crate::perks::merc_perks_on() {
        return;
    }
    let sol = unsafe { (*w).soldiers };
    let prof = unsafe { (*w).profiles };
    if sol.is_null() || prof.is_null() {
        return;
    }
    let day = unsafe { (*w).day };
    if !apply {
        crate::perks::lab_line_set(None);
    }
    let motel = crate::perks::motel_rank(|k, o| get8(sol, SOLDIERS_LEN, base(k as i64) + o as i64));
    for k in 0..8i64 {
        let b = base(k);
        if get8(sol, SOLDIERS_LEN, b + PROFILE_ID as i64) != crate::perks::LARRY {
            continue;
        }
        // Insert #14891: the bonus share follows Larry's rank; Insert #17197 part 3: Roach Motel raises it. The share
        // that gave the dose is kept (lab_given), so the dose comes off as it came on.
        let rank = crate::perks::rank_of(crate::perks::LARRY, get8(sol, SOLDIERS_LEN, b + 0x192));
        let share = crate::perks::lab_share(rank, motel > 0);
        if apply {
            crate::perks::lab_given_set(day, share);
        }
        let Some((i, amount, bonus)) = crate::perks::lab_given(if apply { day } else { day.wrapping_sub(1) }, rank) else {
            return;
        };
        let (so, po) = crate::perks::LAB_STATS[i];
        let p = get8(prof, profiles_len(), crate::perks::LARRY as i64 * PROFILE as i64 + po as i64) as i32;
        let r = get8(sol, SOLDIERS_LEN, b + so as i64) as i32;
        let d = crate::perks::lab_delta(p, amount, bonus);
        let v = if apply {
            if get8(sol, SOLDIERS_LEN, b + IN_CUR_SECTOR as i64) == 0 || r != p {
                crate::perks::lab_given_set(day, 0);
                continue;
            }
            if d != 0 {
                let q = if bonus { crate::perks::LAB_LINE_BONUS } else { crate::perks::LAB_LINE_MALUS };
                crate::perks::lab_line_set(Some((k as u8, q)));
            }
            p + d
        } else if r != p {
            (r - d).clamp(0, 255)
        } else {
            continue;
        };
        put8(sol, SOLDIERS_LEN, b + so as i64, v as u8);
    }
}

#[no_mangle]
pub extern "C" fn ja1_duty_wake(w: *mut Ja1World, _h: *const Ja1Host) {
    if w.is_null() || unsafe { (*w).soldiers.is_null() } {
        return;
    }
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| duty_wake(w)));
}

#[no_mangle]
pub extern "C" fn ja1_profile_sync(w: *mut Ja1World, _h: *const Ja1Host) {
    if w.is_null() || unsafe { (*w).soldiers.is_null() || (*w).profiles.is_null() } {
        return;
    }
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| profile_sync(w)));
}

#[cfg(test)]
mod lab_rat_tests {
    use super::*;

    /// Slice 9a: Larry (slot 2, in the sector) gets the dose of a dose day after the morning and loses it at the next
    /// morning; a critical-hit loss of the same stat in between stays; another profile and the mod off: no change.
    #[test]
    fn lab_rat_dose_and_reset() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut sol = vec![0u8; 48 * REC];
        let mut prof = vec![0u8; 77 * PROFILE];
        let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
        w.soldiers = sol.as_mut_ptr();
        w.profiles = prof.as_mut_ptr();
        let day = (1..100).find(|&d| crate::perks::lab_roll(d).is_some_and(|r| r.2)).unwrap();
        let (i, amount, _) = crate::perks::lab_roll(day).unwrap();
        let (so, po) = crate::perks::LAB_STATS[i];
        let at = |k: usize| 2 * REC + k;
        sol[at(PROFILE_ID)] = crate::perks::LARRY;
        sol[at(IN_CUR_SECTOR)] = 1;
        sol[at(so)] = 60;
        prof[12 * PROFILE + po] = 60;
        sol[3 * REC + PROFILE_ID] = 13;
        sol[3 * REC + so] = 60;
        w.day = day;
        let wp: *mut Ja1World = &mut *w;
        lab_rat(wp, true);
        assert_eq!(sol[at(so)], 60, "mod off");
        crate::perks::merc_perks_set(true);
        lab_rat(wp, true);
        let dosed = sol[at(so)];
        assert_eq!((dosed, sol[3 * REC + so]), (60 + amount as u8, 60), "dose day {day}");
        sol[at(so)] -= 3; // a critical hit
        unsafe { (*wp).day = day + 1 };
        lab_rat(wp, false);
        let back = sol[at(so)];
        crate::perks::family_set(&[]);
        crate::perks::merc_perks_set(false);
        assert_eq!(back, 57, "reset keeps the hit");
    }

    /// Insert #14910 Part B edge: Larry out of the sector on a dose day gets no dose and no message line, and the next
    /// morning takes nothing off (record = profile); a Larry below 15 health in the sector still gets it (the dose
    /// comes from the lab, not from an action).
    #[test]
    fn lab_rat_away_gets_no_dose() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let day = (1..100).find(|&d| crate::perks::lab_roll(d).is_some_and(|r| r.2 && r.1 != 0)).unwrap();
        let (i, amount, _) = crate::perks::lab_roll(day).unwrap();
        let (so, po) = crate::perks::LAB_STATS[i];
        let mut got = vec![];
        crate::perks::merc_perks_set(true);
        for (inside, hp) in [(0u8, 50u8), (1, 10)] {
            let mut sol = vec![0u8; 48 * REC];
            let mut prof = vec![0u8; 77 * PROFILE];
            let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
            w.soldiers = sol.as_mut_ptr();
            w.profiles = prof.as_mut_ptr();
            sol[PROFILE_ID] = crate::perks::LARRY;
            sol[IN_CUR_SECTOR] = inside;
            sol[0x183] = hp;
            sol[so] = 60;
            prof[12 * PROFILE + po] = 60;
            w.day = day;
            let wp: *mut Ja1World = &mut *w;
            crate::perks::lab_line_set(None);
            lab_rat(wp, true);
            let dosed = (sol[so], crate::perks::lab_line_take(0).is_some());
            unsafe { (*wp).day = day + 1 };
            lab_rat(wp, false);
            got.push((dosed, sol[so]));
        }
        crate::perks::family_set(&[]);
        crate::perks::merc_perks_set(false);
        assert_eq!(got, vec![((60, false), 60), ((60 + amount as u8, true), 60)]);
    }

    /// Insert #14891: Lab Rat ranks: a dose day whose roll is a malus at Rank I (60 %) is a bonus at Rank III (80 %)
    /// and comes off with the same rank the next morning; Rank II = 70 %. Level 3 over start 3 / 1 = Rank I / III.
    #[test]
    fn lab_rat_bonus_by_rank() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::perks::merc_perks_set(true);
        let flip = |r: u8| (1..400).find(|&d| {
            crate::perks::lab_roll_rank(d, 1).is_some_and(|x| !x.2) && crate::perks::lab_roll_rank(d, r).is_some_and(|x| x.2)
        });
        let share = |r: u8| {
            let n: Vec<_> = (1..=3000).filter_map(|d| crate::perks::lab_roll_rank(d, r)).collect();
            n.iter().filter(|x| x.2).count() * 100 / n.len()
        };
        let shares = [1u8, 2, 3].map(share);
        let day = flip(3).unwrap();
        let (i, amount, _) = crate::perks::lab_roll(day).unwrap();
        let (so, po) = crate::perks::LAB_STATS[i];
        let mut got = vec![];
        for start in [3u8, 1] {
            let mut edt = vec![0u8; 64 * 0x5A];
            edt[crate::perks::LARRY as usize * 0x5A + 0x44] = start;
            crate::perks::start_levels_set(&edt);
            let mut sol = vec![0u8; 48 * REC];
            let mut prof = vec![0u8; 77 * PROFILE];
            let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
            w.soldiers = sol.as_mut_ptr();
            w.profiles = prof.as_mut_ptr();
            sol[PROFILE_ID] = crate::perks::LARRY;
            sol[IN_CUR_SECTOR] = 1;
            sol[0x192] = 3;
            sol[so] = 60;
            prof[12 * PROFILE + po] = 60;
            w.day = day;
            let wp: *mut Ja1World = &mut *w;
            lab_rat(wp, true);
            let dosed = sol[so] as i32;
            unsafe { (*wp).day = day + 1 };
            lab_rat(wp, false);
            got.push((dosed, sol[so] as i32));
        }
        crate::perks::start_levels_set(&[]);
        crate::perks::family_set(&[]);
        crate::perks::merc_perks_set(false);
        let malus = crate::perks::lab_delta(60, amount, false);
        assert_eq!(got, vec![(60 + malus, 60), (60 + amount, 60)], "day {day}: Rank I malus, Rank III bonus, both come off");
        assert!(flip(2).is_some(), "Rank II turns some maluses into bonuses");
        assert!(shares[0] < shares[1] && shares[1] < shares[2] && (55..=65).contains(&shares[0]) && (75..=85).contains(&shares[2]),
                "bonus shares {shares:?}");
    }
}
