//! AIM rate complaints (docs/spec/strategic.md "AIM rate complaints"; C interface in docs/spec/port_api.md):
//! `ja1_complain_pick`, `ja1_complain`. A child module of `ai`; host ops 288..290 and the host random go through `Ai`.
use super::damage::{get8, put8};
use super::{Ai, Ja1Host, Ja1World, REC};

const SOLDIERS_LEN: usize = 48 * REC;
fn profiles_len() -> usize {
    crate::profile_table() * 0x5A
}
const ACCOUNTS_LEN: usize = 0xA8;
const CP_BEGIN: i32 = 288;
const CP_QUOTE: i32 = 289;
const CP_END: i32 = 290;
const HATE_QUOTE: i32 = 291;
/// Guard for the random redraw loop (a host that never returns a free index).
const DRAW_CAP: u32 = 1_000_000;

const SLOT: usize = 0x17A;
const PROFILE_ID: usize = 0x179;
const IN_CUR_SECTOR: usize = 0x182;
const HP: usize = 0x183;
const LEVEL: usize = 0x192;
const FLAG_19C: usize = 0x19C;

struct Ctx {
    w: *mut Ja1World,
    ai: Ai,
}

impl Ctx {
    fn s(&self, k: i32, off: usize) -> u8 {
        let p = unsafe { (*self.w).soldiers };
        get8(p, SOLDIERS_LEN, k as i64 * REC as i64 + off as i64)
    }
    fn prof(&self, p: i32, off: usize) -> u8 {
        let b = unsafe { (*self.w).profiles };
        get8(b, profiles_len(), p as i64 * 0x5A + off as i64)
    }
    fn acc(&self, off: usize) -> i32 {
        let b = unsafe { (*self.w).accounts };
        get8(b, ACCOUNTS_LEN, off as i64) as i32
    }

    /// AIM rate with one more (kind 0 fatality, 1 turnover, 2 non-payment).
    fn rate(&self, kind: i32) -> i32 {
        let d = (self.acc(0x04) + 1) & 255;
        let o = if kind == 0 { d } else { self.acc(0x9D) };
        let mut t = (d / 2 + o) & 255;
        if t == 0 {
            return 0;
        }
        if t < 10 {
            t = 10;
        }
        let n = match kind {
            0 => self.acc(0x00),
            1 => (self.acc(0xA0) + self.acc(0x9C)) & 255,
            _ => self.acc(0xA1),
        };
        if n == 0 {
            return 0;
        }
        let n = (n + 1) & 255;
        let r = ((n * 100) / t) & 255;
        if r > 100 {
            100
        } else {
            r
        }
    }

    /// Returns whether Reuban gave the retail ultimatum (Insert #15349: then no Murderer roll this morning).
    fn hated(&self) -> bool {
        let mut reuban = false;
        for k in 0..8 {
            if self.s(k, IN_CUR_SECTOR) == 0 {
                break;
            }
            let p = self.s(k, PROFILE_ID) as i32;
            if self.s(k, HP) == 0 || !crate::is_aim_merc(p) {
                continue;
            }
            let d = self.prof(p, 0x3A);
            // Mod merc_perks (Insert #15515 part 2): Sibling Rivalry, two Roachburn kids give no ultimatum.
            if crate::perks::sibling_pair(p as u8, d) {
                continue;
            }
            let n = (0..8)
                .filter(|&j| self.s(j, IN_CUR_SECTOR) != 0 && self.s(j, PROFILE_ID) == d)
                .count();
            if n != 0 {
                let b = unsafe { (*self.w).profiles };
                put8(b, profiles_len(), p as i64 * 0x5A + 0x3C, d);
                self.ai.call(HATE_QUOTE, &[k, d as i32]);
                reuban |= p == crate::perks::REUBAN as i32;
            }
        }
        reuban
    }

    /// Mod merc_perks, Murderer (Insert #15349 part 2 rules 1..3), after the retail hated check: Reuban (in the
    /// sector, alive, no victim picked) rolls murder_chance on the game random; on a hit he picks one merc of
    /// murder_victim_ok at random and says the warning (host op 291 with the victim: the front-end shows "I fix NICK
    /// tonight!", the retail voice only for Ivan). No such merc: no pick.
    fn murder_morning(&self) {
        use crate::perks as pk;
        if !pk::merc_perks_on() || pk::murder_pick().is_some() {
            return;
        }
        let team: Vec<i32> = (0..8).take_while(|&k| self.s(k, IN_CUR_SECTOR) != 0).collect();
        let Some(&k) = team.iter().find(|&&k| self.s(k, PROFILE_ID) == pk::REUBAN && self.s(k, HP) != 0) else {
            return;
        };
        if self.ai.random(100) >= pk::murder_chance(pk::murder_kills()) {
            return;
        }
        let own = self.s(k, LEVEL);
        let rank = pk::rank_of(pk::REUBAN, own);
        let v: Vec<i32> = team.iter().copied()
            .filter(|&j| pk::murder_victim_ok(self.s(j, PROFILE_ID), self.s(j, LEVEL), self.s(j, HP) != 0, own, rank))
            .collect();
        if v.is_empty() {
            return;
        }
        let j = v[(self.ai.random(v.len() as i32).max(0) as usize).min(v.len() - 1)];
        let m = self.s(j, PROFILE_ID);
        pk::murder_pick_set(Some(m));
        self.ai.call(HATE_QUOTE, &[k, m as i32]);
    }

    /// Mod merc_perks, Papa Roach (Insert #17197 part 4): the first morning with Leon and the three kids on the team, he
    /// says PST 6 about them (host op 291, as the retail ultimatum). A joke: no hate byte is set, he does not leave.
    fn papa_morning(&self) {
        if let Some(k) = crate::perks::papa_says(|k, o| self.s(k as i32, o)) {
            self.ai.call(HATE_QUOTE, &[k as i32, crate::perks::GARY as i32]);
        }
    }

    /// Returns whether a complaint was told (the informer spoke).
    fn complain(&self, slot: i32) -> bool {
        let sp = slot & 255;
        self.ai.call(CP_BEGIN, &[sp]);
        let mut said = 0;
        let fat = self.rate(0);
        let turn = self.rate(1);
        let nonpay = self.rate(2);
        let bad = self.acc(0x9B);
        for k in 0..8 {
            if self.s(k, IN_CUR_SECTOR) == 0 || self.s(k, HP) == 0 {
                break;
            }
            let p = self.s(k, PROFILE_ID) as i32;
            if self.s(k, SLOT) as i32 == sp || !crate::is_aim_merc(p) {
                continue;
            }
            let quote = |q: i32, said: &mut i32| {
                self.ai.call(CP_QUOTE, &[sp, q, p, 1 - *said]);
                *said = 1;
            };
            if fat >= self.prof(p, 0x36) as i32 {
                quote(8, &mut said);
            }
            if turn >= self.prof(p, 0x37) as i32 {
                quote(9, &mut said);
            }
            if nonpay >= self.prof(p, 0x39) as i32 {
                quote(11, &mut said);
            }
            if bad != 0 && bad + 1 >= self.prof(p, 0x38) as i32 {
                quote(10, &mut said);
            }
        }
        if said == 1 {
            self.ai.call(CP_END, &[]);
        }
        said == 1
    }

    fn pick(&self) {
        let mut picked = [false; 8];
        let mut draws = 0u32;
        for _ in 0..8 {
            let r = loop {
                if draws >= DRAW_CAP {
                    return;
                }
                draws += 1;
                let r = self.ai.random(8);
                if (0..8).contains(&r) && !picked[r as usize] {
                    break r;
                }
            };
            picked[r as usize] = true;
            if self.s(r, IN_CUR_SECTOR) != 0
                && self.s(r, HP) != 0
                && self.s(r, FLAG_19C) == 1
                && crate::is_aim_merc(self.s(r, PROFILE_ID) as i32)
            {
                // #76 perk_display discover: the informer told the player a complaint (PST 7 + 8..11).
                if self.complain(self.s(r, SLOT) as i32) {
                    crate::perks::find(self.s(r, PROFILE_ID), crate::perks::FOUND_RETAIL);
                }
                return;
            }
        }
    }
}

fn ctx(w: *mut Ja1World, h: *const Ja1Host) -> Option<Ctx> {
    if w.is_null() {
        return None;
    }
    unsafe {
        if (*w).soldiers.is_null() || (*w).profiles.is_null() || (*w).accounts.is_null() {
            return None;
        }
    }
    Ai::new(w, h, 0).map(|ai| Ctx { w, ai })
}

#[no_mangle]
pub extern "C" fn ja1_complain_pick(w: *mut Ja1World, h: *const Ja1Host) {
    if let Some(c) = ctx(w, h) {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| c.pick()));
    }
}

#[no_mangle]
pub extern "C" fn ja1_complain(w: *mut Ja1World, h: *const Ja1Host, slot: i32) {
    if let Some(c) = ctx(w, h) {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| c.complain(slot)));
    }
}

#[no_mangle]
pub extern "C" fn ja1_hated_check(w: *mut Ja1World, h: *const Ja1Host) {
    if w.is_null() {
        return;
    }
    unsafe {
        if (*w).soldiers.is_null() || (*w).profiles.is_null() {
            return;
        }
    }
    if let Some(ai) = Ai::new(w, h, 0) {
        let c = Ctx { w, ai };
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if !c.hated() {
                c.murder_morning();
            }
            c.papa_morning();
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::perks;

    extern "C" fn rnd(_c: *mut std::ffi::c_void, _n: i32) -> i32 {
        0
    }
    extern "C" fn call(_c: *mut std::ffi::c_void, _o: i32, _a: *const i32, _n: i32, _out: *mut u8, _sz: i32) -> u32 {
        0
    }

    /// #76 perk_display discover: the informer (soldier 0, +0x19C = 1) that tells a complaint gets his retail FOUND
    /// bit (mod on); no other merc to complain (none told) or the mod off: no bit.
    #[test]
    fn informer_found() {
        let _g = perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
        let mut sol = vec![0u8; SOLDIERS_LEN];
        let mut prof = vec![0u8; profiles_len()];
        let mut acc = vec![0u8; ACCOUNTS_LEN];
        w.soldiers = sol.as_mut_ptr();
        w.profiles = prof.as_mut_ptr();
        w.accounts = acc.as_mut_ptr();
        let h = Ja1Host { ctx: std::ptr::null_mut(), random: Some(rnd), call: Some(call), host_ops: u64::MAX };
        let wp: *mut Ja1World = &mut *w;
        let team = |sol: &mut Vec<u8>, n: usize| {
            sol.fill(0);
            for k in 0..n {
                let b = k * REC;
                (sol[b + IN_CUR_SECTOR], sol[b + HP], sol[b + SLOT], sol[b + PROFILE_ID]) = (1, 50, k as u8, 3 + k as u8);
            }
            sol[FLAG_19C] = 1;
        };
        for (on, n, want) in [(true, 2, perks::FOUND_RETAIL), (true, 1, 0), (false, 2, 0)] {
            perks::merc_perks_set(on);
            perks::found_clear();
            team(&mut sol, n);
            ja1_complain_pick(wp, &h);
            assert_eq!(perks::found(3), want, "on {} team {}", on, n);
        }
        perks::merc_perks_set(false);
        perks::found_clear();
    }

    static RND: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
    static OPS: std::sync::Mutex<Vec<(i32, Vec<i32>)>> = std::sync::Mutex::new(Vec::new());
    extern "C" fn rnd_set(_c: *mut std::ffi::c_void, n: i32) -> i32 {
        RND.load(std::sync::atomic::Ordering::Relaxed).min(n - 1)
    }
    extern "C" fn call_log(_c: *mut std::ffi::c_void, o: i32, a: *const i32, n: i32, _out: *mut u8, _sz: i32) -> u32 {
        let a = if a.is_null() || n <= 0 { vec![] } else { unsafe { std::slice::from_raw_parts(a, n as usize) }.to_vec() };
        OPS.lock().unwrap().push((o, a));
        0
    }

    /// Insert #15349 part 2 rules 1..3: the Murderer morning roll after the hated check (chance by kills on the game
    /// random), the victim set (level <= his, not he, no native guide, alive), the warning op 291 with the victim; no
    /// roll with a pick, with the mod off, with Reuban dead, or after his retail ultimatum.
    #[test]
    fn murder_morning_pick() {
        let _g = perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
        let mut sol = vec![0u8; SOLDIERS_LEN];
        let mut prof = vec![99u8; profiles_len()];
        w.soldiers = sol.as_mut_ptr();
        w.profiles = prof.as_mut_ptr();
        let h = Ja1Host { ctx: std::ptr::null_mut(), random: Some(rnd_set), call: Some(call_log), host_ops: u64::MAX };
        let wp: *mut Ja1World = &mut *w;
        // Reuban L2, Ivan L2, a level-4 merc, a native guide L1, a dead merc L1
        let team = [(perks::REUBAN, 2, 50), (perks::IVAN, 2, 40), (5, 4, 40), (60, 1, 40), (7, 1, 0)];
        for (k, &(p, l, hp)) in team.iter().enumerate() {
            let b = k * REC;
            (sol[b + IN_CUR_SECTOR], sol[b + HP], sol[b + SLOT], sol[b + PROFILE_ID], sol[b + LEVEL]) = (1, hp, k as u8, p, l);
        }
        let run = |rnd: i32| -> (Option<u8>, Vec<(i32, Vec<i32>)>) {
            OPS.lock().unwrap().clear();
            RND.store(rnd, std::sync::atomic::Ordering::Relaxed);
            ja1_hated_check(wp, &h);
            (perks::murder_pick(), std::mem::take(&mut *OPS.lock().unwrap()))
        };
        perks::merc_perks_set(true);
        perks::joke_traits_set(false);
        perks::murder_set(&[]);
        let hit = run(4);
        perks::murder_set(&[]);
        let miss = run(5);
        perks::murder_set(&[1]);
        let hit1 = run(9);
        perks::murder_set(&[0, 7]);
        let kept = run(0);
        // Reuban dead
        perks::murder_set(&[]);
        sol[HP] = 0;
        let dead = run(0);
        sol[HP] = 50;
        // Reuban not in the team (away / fired): no roll
        sol[IN_CUR_SECTOR] = 0;
        let away = run(0);
        sol[IN_CUR_SECTOR] = 1;
        // the retail ultimatum (hates = Ivan, Ivan in the team) comes first: no roll
        prof[perks::REUBAN as usize * 0x5A + 0x3A] = perks::IVAN;
        let ultimatum = run(0);
        prof[perks::REUBAN as usize * 0x5A + 0x3A] = 99;
        perks::merc_perks_set(false);
        let off = run(0);
        perks::murder_set(&[]);
        assert_eq!(hit, (Some(perks::IVAN), vec![(HATE_QUOTE, vec![0, perks::IVAN as i32])]), "4 < 5: Ivan, the only one");
        assert_eq!(miss, (None, vec![]), "5 >= 5");
        assert_eq!(hit1.0, Some(perks::IVAN), "1 kill: 9 < 10");
        assert_eq!(kept, (Some(7), vec![]), "a pick: no roll");
        assert_eq!(dead, (None, vec![]));
        assert_eq!(away, (None, vec![]), "Reuban not in the team");
        assert_eq!(ultimatum, (None, vec![(HATE_QUOTE, vec![0, perks::IVAN as i32])]), "retail quote only");
        assert_eq!(off, (None, vec![]), "mod off");
    }
}
