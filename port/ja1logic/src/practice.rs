//! Stat practice (docs/spec/combat.md "Stat practice", exact steps; C interface in docs/spec/port_api.md):
//! `ja1_stat_practice`, the work of host op 105 stat_practice. A child module of `ai`; it reads the host's Random.
use super::damage::{get16, get8, put16};
use super::{Ja1Host, Ja1World, REC};

const SOLDIERS_LEN: usize = 48 * REC;
const PROGRESS_LEN: usize = 8 * 0x12;
// soldier record offsets (defs/types.toml "soldier")
const SLOT: i64 = 0x17A;
const WISDOM: i64 = 0x18D;
const MODE: i64 = 0x19B;
const STATE: i64 = 0x19C;
/// The stat bytes of stats 1..9.
const FIELDS: [i64; 9] = [0x184, 0x18B, 0x18C, 0x18D, 0x18E, 0x18F, 0x190, 0x191, 0x192];

fn random(h: *const Ja1Host, n: i32) -> i32 {
    unsafe {
        match (*h).random {
            Some(r) => r((*h).ctx, n),
            None => 0,
        }
    }
}

/// C division, cut toward zero; a zero divisor gives 0 (the spec's level 0 case).
fn cdiv(a: i32, b: i32) -> i32 {
    if b == 0 {
        0
    } else {
        a.wrapping_div(b)
    }
}

fn stat_practice(w: *mut Ja1World, h: *const Ja1Host, slot: i32, stat: u8, n: i16, flag: u8) {
    let sol = unsafe { (*w).soldiers };
    let prog = unsafe { (*w).stat_progress };
    let base = slot as i64 * REC as i64;
    let sb = |o: i64| get8(sol, SOLDIERS_LEN, base + o);
    // 1.
    let row = sb(SLOT);
    let mode = sb(MODE);
    if row > 7 || mode == 0 || (flag != 0 && mode == 2) {
        return;
    }
    // 2.
    let mut n = n;
    if flag == 0 && stat != 1 {
        n = n.wrapping_mul(3);
    }
    if !(1..=9).contains(&stat) {
        return;
    }
    // 3.
    let at = |k: i64| row as i64 * 0x12 + 2 * k;
    let v = sb(FIELDS[stat as usize - 1]) as i32;
    let p = get16(prog, PROGRESS_LEN, at(stat as i64 - 1)) as i16 as i32;
    let wp = get16(prog, PROGRESS_LEN, at(3)) as i16 as i32;
    let b = cdiv(wp, 100) + sb(WISDOM) as i8 as i32 - 50;
    let mut delta: i32 = 0;
    // 4.
    for _ in 0..n.max(0) {
        if mode == 1 {
            let c = if stat == 9 { 100 - (cdiv(p, v * 1000) + v) * 10 } else { 100 - (cdiv(p, 100) + v) };
            let mut c = c as i16 as i32;
            if c > 0 {
                c = c.wrapping_add(cdiv(b.wrapping_mul(c), 100)) as i16 as i32;
            }
            if stat == 8 && sb(STATE) == 6 {
                c = cdiv(c, 5);
                // #76 perk_display discover: the poor shot's practice cut ran (claude pick: the rule site; no quote).
                crate::perks::find(sb(0x179), crate::perks::FOUND_RETAIL);
            }
            if c > 99 {
                c = 99;
            }
            if random(h, 100) < c {
                delta += 1;
            }
        } else {
            let c = match stat {
                9 => (cdiv(p, v * 1000) + v - 1) * 10,
                1..=4 => cdiv(p, 100) + v - 1,
                _ => cdiv(p, 100) + v,
            };
            let mut c = c as i16 as i32;
            if c > 0 {
                c = c.wrapping_sub(cdiv(c.wrapping_mul(b), 100)) as i16 as i32;
                if c < 1 {
                    c = 1;
                }
            }
            if random(h, 100) < c {
                delta -= 1;
            }
        }
    }
    // 5.
    // Mod merc_perks (Insert #15515 part 2): Gary's Roachburn Blood, each level point of a gain counts x 2 (stat 9
    // practice and the level share of another stat's practice).
    let lp = crate::perks::roach_points(row, sb(0x179), delta);
    // Mod merc_perks (Insert #15515 part 3): Sam's Old Hand, Mentor: a merc in his sector below his level gets level
    // points x 1.5 (Sam in a team record 0..7, in the sector, alive, not removed).
    let lp = if crate::perks::merc_perks_on() && sb(0x182) != 0 {
        let sam = (0..8i64).map(|j| j * REC as i64).find(|&o| {
            o != base && get8(sol, SOLDIERS_LEN, o + 0x179) == crate::perks::SAM && get8(sol, SOLDIERS_LEN, o + 0x182) != 0
                && get8(sol, SOLDIERS_LEN, o + 0x188) == 0 && get8(sol, SOLDIERS_LEN, o + 0x183) as i8 > 0
        }).map(|o| get8(sol, SOLDIERS_LEN, o + 0x192));
        crate::perks::mentor_points(row, sb(0x179), sb(0x192), sam, lp)
    } else {
        lp
    };
    let k = at(stat as i64 - 1);
    // Mod merc_perks (Insert #15515 part 7): Doc's Improving Shot, a marksmanship gain counts x 2 (the level share stays).
    let own = if stat == 9 { lp } else if stat == 8 { crate::perks::improving_shot(sb(0x179), delta) } else { delta };
    put16(prog, PROGRESS_LEN, k, (get16(prog, PROGRESS_LEN, k) as i32).wrapping_add(own) as u16);
    if stat != 9 && flag == 0 {
        let l = at(8);
        put16(prog, PROGRESS_LEN, l, (get16(prog, PROGRESS_LEN, l) as i32).wrapping_add(lp) as u16);
    }
}

// SPEC GAP: a null world or host, or a slot outside 0..47, does nothing.
#[no_mangle]
pub extern "C" fn ja1_stat_practice(w: *mut Ja1World, h: *const Ja1Host, slot: i32, stat: i32, n: i32, flag: i32) {
    if w.is_null() || h.is_null() || !(0..48).contains(&slot) {
        return;
    }
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        stat_practice(w, h, slot, stat as u8, n as i16, flag as u8)
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::perks;

    /// #76 perk_display discover: a marksmanship practice of a poor shot (+0x19C = 6) sets his retail FOUND bit when
    /// `merc_perks` is on; another stat, another trait or the mod off set nothing.
    #[test]
    fn poor_shot_found() {
        let _g = perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
        let mut sol = vec![0u8; SOLDIERS_LEN];
        let mut prog = vec![0u8; PROGRESS_LEN];
        w.soldiers = sol.as_mut_ptr();
        w.stat_progress = prog.as_mut_ptr();
        let h = Ja1Host { ctx: std::ptr::null_mut(), random: None, call: None, host_ops: 0 };
        let wp: *mut Ja1World = &mut *w;
        let set = |sol: &mut Vec<u8>, state: u8| {
            sol[MODE as usize] = 1;
            sol[STATE as usize] = state;
            sol[0x179] = 9;
            sol[0x191] = 40;
        };
        for (on, state, stat, want) in [(true, 6, 8, perks::FOUND_RETAIL), (true, 6, 7, 0), (true, 2, 8, 0), (false, 6, 8, 0)] {
            perks::merc_perks_set(on);
            perks::found_clear();
            set(&mut sol, state);
            stat_practice(wp, &h, 0, stat, 1, 1);
            assert_eq!(perks::found(9), want, "on {} state {} stat {}", on, state, stat);
        }
        perks::merc_perks_set(false);
        perks::found_clear();
    }

    /// Insert #15515 part 2: Gary's Roachburn Blood, level points x 2. Random = 0 (every roll gains): stat 9 x 5 and
    /// a marksmanship practice of 2 (x 3 = 6 rolls) give Gary 10 level points + 12 from the share = 22, his marksmanship
    /// progress stays 6; Ivan (row 1) and the mod off 5 + 6. A loss (mode 2: 6 marksmanship losses) stays x 1.
    #[test]
    fn roach_points_doubled() {
        let _g = perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
        let mut sol = vec![0u8; SOLDIERS_LEN];
        let mut prog = vec![0u8; PROGRESS_LEN];
        w.soldiers = sol.as_mut_ptr();
        w.stat_progress = prog.as_mut_ptr();
        let h = Ja1Host { ctx: std::ptr::null_mut(), random: None, call: None, host_ops: 0 };
        let wp: *mut Ja1World = &mut *w;
        let g = |prog: &Vec<u8>, row: usize, k: usize| i16::from_le_bytes([prog[row * 0x12 + 2 * k], prog[row * 0x12 + 2 * k + 1]]);
        for (on, mode, want) in [(true, 1, [(22, 6), (11, 6)]), (false, 1, [(11, 6), (11, 6)]),
                                 (true, 2, [(-6, -6), (-6, -6)])] {
            perks::merc_perks_set(on);
            prog.fill(0);
            for (k, p) in [(0usize, perks::GARY), (1, perks::IVAN)] {
                let b = k * REC;
                (sol[b + SLOT as usize], sol[b + MODE as usize], sol[b + 0x179]) = (k as u8, mode, p);
                (sol[b + 0x191], sol[b + 0x192], sol[b + WISDOM as usize]) = (50, 1, 50);
            }
            for k in 0..2 {
                stat_practice(wp, &h, k, 9, 5, 1);
                stat_practice(wp, &h, k, 8, 2, 0);
            }
            let got: Vec<_> = (0..2).map(|r| (g(&prog, r, 8), g(&prog, r, 7))).collect();
            assert_eq!(got, want, "on {} mode {}", on, mode);
        }
        perks::merc_perks_set(false);
        perks::found_clear();
    }

    /// Insert #15515 part 3: Sam's Old Hand, Mentor x 1.5. Random = 0: stat 9 x 5 then a marksmanship practice of 2
    /// = 5 + 6 = 11 level points 1.13b. Sam (row 2, level 4, in the sector): Ivan at level 1 gets 7 (rest 1/2) + 9 = 16;
    /// Gary at level 1 gets x 2 then x 1.5 = 15 + 18 = 33; a merc at Sam's level, one out of the sector, Sam himself,
    /// Sam dead and the mod off: 11.
    #[test]
    fn mentor_points_x_1_5() {
        let _g = perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
        let mut sol = vec![0u8; SOLDIERS_LEN];
        let mut prog = vec![0u8; PROGRESS_LEN];
        w.soldiers = sol.as_mut_ptr();
        w.stat_progress = prog.as_mut_ptr();
        let h = Ja1Host { ctx: std::ptr::null_mut(), random: None, call: None, host_ops: 0 };
        let wp: *mut Ja1World = &mut *w;
        let g = |prog: &Vec<u8>, row: usize| i16::from_le_bytes([prog[row * 0x12 + 16], prog[row * 0x12 + 17]]);
        // rows: 0 Ivan L1, 1 Gary L1, 2 Sam L4, 3 Ivan L4, 4 Ivan L1 out of the sector
        let team = [(perks::IVAN, 1, 1), (perks::GARY, 1, 1), (perks::SAM, 4, 1), (perks::IVAN, 4, 1), (perks::IVAN, 1, 0)];
        for (on, sam_hp, want) in [(true, 50, [16, 33, 11, 11, 11]), (true, 0, [11, 22, 11, 11, 11]),
                                   (false, 50, [11, 11, 11, 11, 11])] {
            perks::merc_perks_set(on);
            perks::mentor_clear();
            prog.fill(0);
            for (k, &(p, lv, here)) in team.iter().enumerate() {
                let b = k * REC;
                (sol[b + SLOT as usize], sol[b + MODE as usize], sol[b + 0x179], sol[b + 0x182]) = (k as u8, 1, p, here);
                (sol[b + 0x191], sol[b + 0x192], sol[b + WISDOM as usize], sol[b + 0x183]) = (50, lv, 50, 50);
            }
            sol[2 * REC + 0x183] = sam_hp;
            for k in 0..5 {
                stat_practice(wp, &h, k, 9, 5, 1);
                stat_practice(wp, &h, k, 8, 2, 0);
            }
            let got: Vec<_> = (0..5).map(|r| g(&prog, r)).collect();
            assert_eq!(got, want, "on {} sam hp {}", on, sam_hp);
        }
        perks::merc_perks_set(false);
        perks::mentor_clear();
        perks::found_clear();
    }
}
