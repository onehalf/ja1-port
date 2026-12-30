//! Strategic screen opening (docs/spec/strategic.md "Strategic screen opening"; C interface in
//! docs/spec/port_api.md): `ja1_strategic_open`. A child module of `ai`; host ops 302 guide_say, 305 merc_gone,
//! 306 map_show and random go through `Ai`; step 1 is `storyday` (host ops 307, 308), step 7 `guide` (host ops 302, 307, 317..320). Workable trees, All accounts and Worker pool are those of `ledger`,
//! Connected to home that of `home`, Merc leaves, Close up the team and Collect the cash those of `pay`.
use super::damage::{get8, put8};
use super::home::connected_home;
use super::ledger::{add, calc_ledger_all, workable, worker_pool};
use super::pay::{collect_cash, merc_leaves, team_compact};
use super::guide::guide_advice_step;
use super::storyday::story_day_step;
use super::{op, Ai, Ja1Host, Ja1World, REC};

const SOLDIERS_LEN: usize = 48 * REC;
const PROFILE: i64 = 0x5A;
fn profiles_len() -> usize {
    crate::profile_table() * PROFILE as usize
}
const SECTOR_STATE_LEN: usize = 80 * 9;
const ACCOUNTS_LEN: usize = 0xA8;
const KILLED: i64 = 0x00;
const RESIGNATIONS: i64 = 0xA0;
const FLAGS: i64 = 0;
const TAPPERS: i64 = 3;
const TREES: i64 = 6;
const UNHEALTHY: i64 = 8;
const PROFILE_ID: i64 = 0x179;
const IN_CUR_SECTOR: i64 = 0x182;
const HP: i64 = 0x183;
const HP_MAX: i64 = 0x184;
const LEVEL: i64 = 0x192;
/// Murderer: the 8 stats in perks::murder_absorb order (health = hpMax, agility, dexterity, wisdom, medical,
/// explosives, mechanical, marksmanship) in the soldier record and in the profile (defs/types.toml).
const MURDER_SOL: [i64; 8] = [HP_MAX, 0x18B, 0x18C, 0x18D, 0x18E, 0x18F, 0x190, 0x191];
const MURDER_PROF: [i64; 8] = [0x2A, 0x2C, 0x42, 0x2E, 0x40, 0x43, 0x41, 0x2D];
const P_B2F: i64 = 0x2F;
const P_DISLIKES: i64 = 0x3A;
const P_B3C: i64 = 0x3C;
const P_TEAM_STATUS: i64 = 0x4B;
const CANTEEN: u8 = 0x41;
const NONE: u8 = 99;
/// Guard for the random redraw loop (a host that never returns a free index).
const DRAW_CAP: u32 = 1_000_000;

fn sol(w: *mut Ja1World, k: i32, off: i64) -> u8 {
    get8(unsafe { (*w).soldiers }, SOLDIERS_LEN, k as i64 * REC as i64 + off)
}
fn sol_put(w: *mut Ja1World, k: i32, off: i64, v: u8) {
    put8(unsafe { (*w).soldiers }, SOLDIERS_LEN, k as i64 * REC as i64 + off, v)
}
fn prof(w: *mut Ja1World, p: u8, off: i64) -> u8 {
    get8(unsafe { (*w).profiles }, profiles_len(), p as i64 * PROFILE + off)
}
fn prof_put(w: *mut Ja1World, p: u8, off: i64, v: u8) {
    put8(unsafe { (*w).profiles }, profiles_len(), p as i64 * PROFILE + off, v)
}
fn sec(w: *mut Ja1World, s: i32, i: i64) -> u8 {
    get8(unsafe { (*w).sector_state }, SECTOR_STATE_LEN, s as i64 * 9 + i)
}

/// Step 2: Tapper limit.
fn tapper_limit(w: *mut Ja1World) {
    for s in 0..60 {
        if sec(w, s, FLAGS) & 1 == 0 || connected_home(w, s) == 0 {
            continue;
        }
        let wk = workable(w, s as u8);
        let mut a = sec(w, s, TREES).wrapping_sub(sec(w, s, UNHEALTHY));
        if a >= wk {
            a = wk;
        }
        let t = sec(w, s, TAPPERS);
        let lim = 3 * a as u32;
        let v = if t as u32 > lim { lim as u8 } else { t - t % 3 };
        put8(unsafe { (*w).sector_state }, SECTOR_STATE_LEN, s as i64 * 9 + TAPPERS, v);
    }
}

/// Step 3: Canteens refilled.
fn canteens(w: *mut Ja1World) {
    for k in 0..8 {
        if sol(w, k, IN_CUR_SECTOR) == 0 {
            continue;
        }
        for i in 0..12i64 {
            let b = i * 12;
            if sol(w, k, b) != CANTEEN {
                continue;
            }
            sol_put(w, k, b + 2, 100);
            let c = sol(w, k, b + 1) as i8 as i64;
            if c > 1 {
                for j in 8..=c + 6 {
                    sol_put(w, k, b + j, 100);
                }
            }
        }
    }
}

/// n(x): soldiers 0..7 in the sector with profile x.
fn count(w: *mut Ja1World, x: u8) -> usize {
    (0..8).filter(|&j| sol(w, j, IN_CUR_SECTOR) != 0 && sol(w, j, PROFILE_ID) == x).count()
}

/// Mod merc_perks, Murderer (Insert #15349 part 2 rule 5): after Reuban (team slot `k`) kills team slot `j` (the
/// retail Ivan kill too), he takes part of each of the 8 stats where the victim is better (perks::murder_absorb) into
/// his record and his profile, hp rises by the health gain (joke: hp = hpMax), his level progress (stat progress 9)
/// rises by murder_progress(victim level), and the kill counts. Call it before the victim's record is cleared.
fn murder_absorb_kill(w: *mut Ja1World, k: i32, j: i32) {
    use crate::perks as pk;
    if !pk::merc_perks_on() || sol(w, k, PROFILE_ID) != pk::REUBAN {
        return;
    }
    let own: [i32; 8] = std::array::from_fn(|i| sol(w, k, MURDER_SOL[i]) as i32);
    let victim: [i32; 8] = std::array::from_fn(|i| sol(w, j, MURDER_SOL[i]) as i32);
    let new = pk::murder_absorb(own, victim, pk::rank_of(pk::REUBAN, sol(w, k, LEVEL)));
    for i in 0..8 {
        sol_put(w, k, MURDER_SOL[i], new[i] as u8);
        prof_put(w, pk::REUBAN, MURDER_PROF[i], new[i] as u8);
    }
    let hp = if pk::joke_traits_on() { new[0] } else { (sol(w, k, HP) as i32 + new[0] - own[0]).min(new[0]) };
    sol_put(w, k, HP, hp as u8);
    let sp = unsafe { (*w).stat_progress };
    let i = k as i64 * 0x12 + 8 * 2;
    let p = get8(sp, 8 * 0x12, i) as i32 | (get8(sp, 8 * 0x12, i + 1) as i32) << 8;
    let p = (p as i16 as i32 + pk::murder_progress(sol(w, j, LEVEL))).min(i16::MAX as i32);
    put8(sp, 8 * 0x12, i, p as u8);
    put8(sp, 8 * 0x12, i + 1, (p >> 8) as u8);
    pk::murder_kill_count();
    pk::find(pk::REUBAN, pk::FOUND_MOD);
}

/// Step 4: Overnight departures.
pub(super) fn departures(w: *mut Ja1World, h: *const Ja1Host, ai: &Ai) {
    for p in 0..60u8 {
        let t = prof(w, p, P_TEAM_STATUS) as i8;
        if (1..=49).contains(&t) {
            prof_put(w, p, P_TEAM_STATUS, (t - 1) as u8);
        }
    }
    let mut gone = [0x40u8; 8];
    let mut picked = [false; 8];
    let mut left = false;
    let mut murdered: Vec<u8> = Vec::new();
    for _ in 0..8 {
        let mut k = -1i32;
        for _ in 0..DRAW_CAP {
            let r = ai.random(8);
            if (0..8).contains(&r) && !picked[r as usize] {
                k = r;
                break;
            }
        }
        if k < 0 {
            // SPEC GAP: a host that never answers a free index ends the draws.
            break;
        }
        picked[k as usize] = true;
        if sol(w, k, IN_CUR_SECTOR) == 0 {
            continue;
        }
        let p = sol(w, k, PROFILE_ID);
        let d = prof(w, p, P_DISLIKES);
        let wv = prof(w, p, P_B3C);
        let mut leave = false;
        if d == NONE {
            // Mod merc_perks (Insert #15515 part 2): Sibling Rivalry, no grudge between two Roachburn kids.
            if wv != NONE && count(w, wv) != 0 && !crate::perks::sibling_pair(p, wv) {
                prof_put(w, p, P_DISLIKES, wv);
            }
        } else if d == wv && count(w, d) != 0 && !crate::perks::sibling_pair(p, d) {
            if prof(w, p, P_B2F) == 3 {
                for j in 0..8 {
                    if sol(w, j, IN_CUR_SECTOR) == 0 || sol(w, j, PROFILE_ID) != d {
                        continue;
                    }
                    gone[k as usize] = d;
                    left = true;
                    murder_absorb_kill(w, k, j);
                    ai.kid_dies(j as usize);
                    sol_put(w, j, HP_MAX, 0);
                    merc_leaves(w, h, j, 0);
                    sol_put(w, j, IN_CUR_SECTOR, 0);
                    add(w, KILLED, 1);
                    sol_put(w, j, PROFILE_ID, NONE);
                }
            } else {
                leave = true;
            }
        }
        // Mod merc_perks, Murderer (Insert #15349 part 2 rule 4): Reuban, alive, kills this morning's victim if it is
        // still in the team, by the retail kill above (same counts, same "disappeared" line).
        if p == crate::perks::REUBAN && crate::perks::merc_perks_on() && sol(w, k, HP) != 0 && sol(w, k, IN_CUR_SECTOR) != 0 {
            if let Some(v) = crate::perks::murder_pick() {
                for j in 0..8 {
                    // a victim dead in the day: no kill (rule 4)
                    if j == k || sol(w, j, IN_CUR_SECTOR) == 0 || sol(w, j, PROFILE_ID) != v || sol(w, j, HP) == 0 {
                        continue;
                    }
                    murdered.push(v);
                    left = true;
                    murder_absorb_kill(w, k, j);
                    ai.kid_dies(j as usize);
                    sol_put(w, j, HP_MAX, 0);
                    merc_leaves(w, h, j, 0);
                    sol_put(w, j, IN_CUR_SECTOR, 0);
                    add(w, KILLED, 1);
                    sol_put(w, j, PROFILE_ID, NONE);
                }
            }
        }
        if leave {
            gone[k as usize] = sol(w, k, PROFILE_ID);
            left = true;
            merc_leaves(w, h, k, 0);
            sol_put(w, k, IN_CUR_SECTOR, 0);
            let acc = unsafe { (*w).accounts };
            put8(acc, ACCOUNTS_LEN, RESIGNATIONS, get8(acc, ACCOUNTS_LEN, RESIGNATIONS).wrapping_add(1));
            sol_put(w, k, PROFILE_ID, NONE);
        }
    }
    for _ in 0..8 {
        team_compact(w, h, 0);
    }
    calc_ledger_all(w);
    ai.call(op::MAP_SHOW, &[]);
    if left {
        ai.call(op::GUIDE_SAY, &[0x98, 3]);
        for g in gone {
            if g < 0x40 {
                ai.call(op::MERC_GONE, &[g as i32]);
            }
        }
        for &g in &murdered {
            ai.call(op::MERC_GONE, &[g as i32]);
        }
    }
    // Murderer: a pick lasts one night (victim gone in the day, Reuban gone or dead: no kill).
    crate::perks::murder_pick_set(None);
}

fn strategic_open(w: *mut Ja1World, h: *const Ja1Host) {
    let ai = Ai { w, h, s: 0 };
    story_day_step(w, h);
    tapper_limit(w);
    canteens(w);
    departures(w, h, &ai);
    collect_cash(w);
    worker_pool(w, h);
    guide_advice_step(w, h);
}

// SPEC GAP: a null world or null host does nothing (no host call, nothing changed).
#[no_mangle]
pub extern "C" fn ja1_strategic_open(w: *mut Ja1World, h: *const Ja1Host) {
    if w.is_null() || h.is_null() {
        return;
    }
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| strategic_open(w, h)));
}

#[cfg(test)]
mod murder_tests {
    use super::*;
    use crate::perks as pk;

    static NEXT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
    static GONE: std::sync::Mutex<Vec<i32>> = std::sync::Mutex::new(Vec::new());
    extern "C" fn rnd(_c: *mut std::ffi::c_void, n: i32) -> i32 {
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) % n.max(1)
    }
    extern "C" fn call(_c: *mut std::ffi::c_void, o: i32, a: *const i32, n: i32, _out: *mut u8, _sz: i32) -> u32 {
        if o == op::MERC_GONE && !a.is_null() && n > 0 {
            GONE.lock().unwrap().push(unsafe { *a });
        }
        0
    }

    /// Insert #15349 part 2 rules 4 + 5: the night kill of the picked victim (retail counts, "disappeared" op), the
    /// absorb into record + profile (fair 1/4 with the NEWPROF numbers of #76 c15348), hp, level progress, the kill
    /// count; a victim gone in the day or the mod off: no kill; the pick clears after the night.
    #[test]
    fn murder_night_kill() {
        let _g = pk::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
        let mut sol = vec![0u8; SOLDIERS_LEN];
        let mut prof = vec![99u8; profiles_len()];
        let mut acc = vec![0u8; ACCOUNTS_LEN];
        let mut sp = vec![0u8; 8 * 0x12];
        w.soldiers = sol.as_mut_ptr();
        w.profiles = prof.as_mut_ptr();
        w.accounts = acc.as_mut_ptr();
        w.stat_progress = sp.as_mut_ptr();
        let h = Ja1Host { ctx: std::ptr::null_mut(), random: Some(rnd), call: Some(call), host_ops: u64::MAX };
        let wp: *mut Ja1World = &mut *w;
        // health (hpMax), agility, dexterity, wisdom, medical, explosives, mechanical, marksmanship (#76 c15348)
        let reuban = [57u8, 45, 39, 28, 0, 1, 0, 32];
        let ivan = [94u8, 90, 95, 83, 5, 40, 10, 91];
        let setup = |sol: &mut Vec<u8>, prof: &mut Vec<u8>, sp: &mut Vec<u8>| {
            sol.fill(0);
            sp.fill(0);
            for (k, (p, st, lvl)) in [(pk::REUBAN, reuban, 1u8), (pk::IVAN, ivan, 2), (5, ivan, 1)].into_iter().enumerate() {
                let b = k * REC;
                (sol[b + IN_CUR_SECTOR as usize], sol[b + PROFILE_ID as usize], sol[b + LEVEL as usize]) = (1, p, lvl);
                sol[b + 0x17A] = k as u8;
                for i in 0..8 {
                    sol[b + MURDER_SOL[i] as usize] = st[i];
                }
                sol[b + HP as usize] = st[0] - 10;
                prof[p as usize * 0x5A + 0x4B] = 100;
            }
            prof[pk::REUBAN as usize * 0x5A + 0x2F] = 3;
        };
        let run = |pick: Option<u8>| {
            GONE.lock().unwrap().clear();
            pk::murder_pick_set(pick);
            departures(wp, &h, &Ai { w: wp, h: &h, s: 0 });
            std::mem::take(&mut *GONE.lock().unwrap())
        };
        let team = |sol: &Vec<u8>| -> Vec<u8> {
            (0..8).filter(|&k| sol[k * REC + IN_CUR_SECTOR as usize] != 0).map(|k| sol[k * REC + PROFILE_ID as usize]).collect()
        };
        pk::merc_perks_set(true);
        pk::joke_traits_set(false);
        pk::murder_set(&[]);
        setup(&mut sol, &mut prof, &mut sp);
        let gone = run(Some(pk::IVAN));
        let after = (team(&sol), pk::murder_bytes(), acc[KILLED as usize]);
        let r = 0;
        let rec: Vec<u8> = MURDER_SOL.iter().map(|&o| sol[r * REC + o as usize]).collect();
        let pr: Vec<u8> = MURDER_PROF.iter().map(|&o| prof[pk::REUBAN as usize * 0x5A + o as usize]).collect();
        let hp = sol[HP as usize];
        let lp = sp[16] as i32 | (sp[17] as i32) << 8;
        // the victim left in the day: no kill, the pick clears
        setup(&mut sol, &mut prof, &mut sp);
        acc.fill(0);
        let gone_none = run(Some(40));
        let none = (team(&sol), pk::murder_bytes(), acc[KILLED as usize]);
        // TEST PASS edge cases: Reuban dead, Reuban not in the team, the victim dead in the day: no kill, no count,
        // the pick clears
        let mut edge = vec![];
        for case in 0..3 {
            setup(&mut sol, &mut prof, &mut sp);
            acc.fill(0);
            match case {
                0 => sol[HP as usize] = 0,
                1 => sol[IN_CUR_SECTOR as usize] = 0,
                _ => sol[REC + HP as usize] = 0,
            }
            let g = run(Some(pk::IVAN));
            edge.push((g, pk::murder_bytes(), acc[KILLED as usize], team(&sol).contains(&pk::IVAN)));
        }
        // mod off: the pick does nothing
        pk::merc_perks_set(false);
        setup(&mut sol, &mut prof, &mut sp);
        let gone_off = run(Some(pk::IVAN));
        let off = team(&sol).len();
        pk::murder_set(&[]);
        assert_eq!(gone, vec![pk::IVAN as i32], "one disappeared line");
        assert_eq!(after, (vec![pk::REUBAN, 5], [1, pk::MURDER_NONE], 1));
        assert_eq!(rec, vec![66, 56, 53, 42, 1, 11, 3, 47], "fair rank I = 1/4, half up");
        assert_eq!(pr, rec, "profile = record");
        assert_eq!(hp, 47 + 9, "hp + the health gain");
        assert_eq!(lp, 2 * 500, "level progress + victim level x 500");
        assert_eq!((gone_none, none), (vec![], (vec![pk::REUBAN, pk::IVAN, 5], [1, pk::MURDER_NONE], 0)));
        assert_eq!((gone_off, off), (vec![], 3));
        for (i, e) in edge.iter().enumerate() {
            assert_eq!(e, &(vec![], [1, pk::MURDER_NONE], 0, true), "edge case {i}: no kill, Ivan stays");
        }
    }
}
