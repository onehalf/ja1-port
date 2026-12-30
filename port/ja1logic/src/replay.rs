//! The day replay (docs/spec/strategic.md "The day replay"; C interface in docs/spec/port_api.md): `ja1_day_replay`.
//! A child module of `ai`; the day's events come from host ops 353 replay_count / 354 replay_record, the pictures
//! and sounds go to host ops 355 replay_anim / 356 replay_draw, random through `Ai`. Set owned is that of `battle`,
//! Workable trees that of `ledger`, both run on `sector_replay` (the pointer stands in for `sector_state`).
use super::battle::set_owned;
use super::damage::{get8, put8};
use super::ledger::workable;
use super::{op, Ai, Ja1Host, Ja1World};

const REPLAY_LEN: usize = 60 * 9;

struct Replay {
    ai: Ai,
    show: bool,
}

impl Replay {
    fn r(&self, s: u8, o: i64) -> u8 {
        get8(unsafe { (*self.ai.w).sector_replay }, REPLAY_LEN, s as i64 * 9 + o)
    }
    fn put(&self, s: u8, o: i64, v: u8) {
        put8(unsafe { (*self.ai.w).sector_replay }, REPLAY_LEN, s as i64 * 9 + o, v)
    }
    fn dec(&self, s: u8, o: i64) {
        let v = self.r(s, o);
        if v != 0 {
            self.put(s, o, v - 1);
        }
    }
    fn owned(&self, s: u8) -> bool {
        self.r(s, 0) & 1 != 0
    }
    fn carry(&self) -> u8 {
        unsafe { (*self.ai.w).replay_carry }
    }
    fn set_carry(&self, v: u8) {
        unsafe { (*self.ai.w).replay_carry = v };
    }
    /// Host op 355 replay_anim, only while show = 1; an answer with bit 0 set ends the show.
    fn anim(&mut self, args: &[i32]) {
        if self.show && self.ai.call(op::REPLAY_ANIM, args) & 1 != 0 {
            self.show = false;
        }
    }
    fn draw(&self, k: i32, a: i32) {
        if self.show {
            self.ai.call(op::REPLAY_DRAW, &[k, a]);
        }
    }
    fn workable_all(&self) {
        for s in 0..60u8 {
            workable(self.ai.w, s);
        }
    }
    /// The battle show in sector f.
    fn battle(&mut self, f: u8) {
        let (mut z, mut m, mut x, mut y) = ([0i32; 3], [99i32; 3], [0i32; 3], [0i32; 3]);
        for j in 0..100 {
            if !self.show {
                return;
            }
            let r = 99 - j;
            for k in 0..3 {
                let l = if z[k] == 0 { 3 } else { 8 };
                if m[k] < l {
                    m[k] += 1;
                } else {
                    x[k] = self.ai.random(25) + 3;
                    y[k] = self.ai.random(18) + 3;
                    z[k] = (self.ai.random(10) > 4) as i32;
                    let l = if z[k] == 0 { 3 } else { 8 };
                    if r <= l {
                        z[k] = 2;
                        m[k] = 99;
                    } else {
                        m[k] = 0;
                    }
                }
            }
            let p = |k: usize| z[k] | m[k] << 8 | x[k] << 16 | y[k] << 24;
            self.anim(&[2, f as i32, j, p(0), p(1), p(2)]);
        }
    }

    fn event(&mut self, f: u8, t: u8, c: u8) {
        let s0 = self.show;
        let (fi, ti) = (f as i32, t as i8 as i32);
        if f >= 60 || (matches!(c, b'J' | b'K' | b'L') && t >= 60) {
            return; // SPEC GAP: the original reads and writes past its table
        }
        match c {
            b'J' => {
                // Port fix P29: the enemies of t show their flag before the squad marches in, not after it.
                let p29 = crate::fanfix::port_on(29);
                if p29 && self.r(t, 1) != 0 {
                    self.anim(&[0, ti, 2, 1]);
                }
                if s0 {
                    self.anim(&[1, fi, ti, 1]);
                }
                // ReplayMarchAnim 0x64D20 moves the mercs byte itself (at step c, or at Escape; done byte 0x963BD), so the
                // two flag shows below already see the squad in t.
                // It does nothing when f = t (no event has that): the move is then the last step.
                if f != t {
                    self.put(t, 2, self.r(f, 2));
                    self.put(f, 2, 0);
                }
                if if p29 { self.r(f, 1) != 0 } else { !self.owned(f) } {
                    self.anim(&[0, fi, 2, 0]);
                }
                if !p29 && !self.owned(t) {
                    self.anim(&[0, ti, 2, 1]);
                }
                if f == t {
                    self.put(f, 2, 0);
                }
            }
            b'K' | b'L' => {
                if c == b'L' && s0 {
                    self.anim(&[0, fi, 2, 1]);
                    self.anim(&[1, fi, ti, 2]);
                }
                let k = self.carry();
                self.put(t, 1, self.r(t, 1).wrapping_add(k));
                self.put(f, 1, self.r(f, 1).wrapping_sub(k));
                self.set_carry(0);
            }
            b'M' => {
                if s0 {
                    self.battle(f);
                }
            }
            b'N' => {
                set_owned(self.ai.w, f, false);
                self.put(f, 4, 0);
                self.put(f, 3, 0);
                self.put(f, 2, 0);
                self.workable_all();
                self.draw(1, 1);
                self.draw(2, fi);
                self.anim(&[0, fi, 2, 0]);
            }
            b'O' | b'P' => {
                if s0 {
                    self.anim(&[3, fi, 2, 0]);
                }
                set_owned(self.ai.w, f, true);
                self.put(f, 1, 0);
                self.workable_all();
                self.draw(1, 1);
                self.draw(2, fi);
            }
            b'Q' => {
                if s0 {
                    self.anim(&[4, fi, 0, 0]);
                }
            }
            b'R' | b'S' | b'Z' | b'U' | b'V' => {
                match c {
                    b'R' => self.dec(f, 4),
                    b'S' => self.dec(f, 3),
                    b'Z' => self.dec(f, 2),
                    _ => {
                        self.dec(f, 6);
                        if c == b'V' {
                            self.dec(f, 8);
                        }
                        workable(self.ai.w, f);
                    }
                }
                self.draw(3, fi);
            }
            b'T' => {
                let last = self.r(f, 1) == 1;
                self.dec(f, 1);
                // Port fix P29: the squad beats the attackers of a sector it owns. No event tells it (O comes only for a new
                // sector), so the original leaves the red flag beside the squad's: it burns here.
                if last && crate::fanfix::port_on(29) && self.owned(f) && self.r(f, 2) != 0 {
                    self.anim(&[3, fi, 2, 0]);
                }
            }
            b'W' => {
                self.put(f, 1, self.r(f, 1).wrapping_add(self.carry()));
                self.set_carry(0);
            }
            b'X' => {
                if s0 {
                    self.anim(&[0, fi, 1, 1]);
                }
            }
            b'Y' => {
                if s0 {
                    self.anim(&[0, fi, 1, 0]);
                }
                self.put(f, 2, 0);
                if if crate::fanfix::port_on(29) { self.r(f, 1) != 0 } else { !self.owned(f) } {
                    self.anim(&[0, fi, 2, 0]);
                }
            }
            b'[' => {
                let v = self.r(f, 4);
                self.put(f, 4, if (v as i32) - ti < 0 { 0 } else { v.wrapping_sub(t) });
                self.draw(3, fi);
            }
            b'\\' => {
                let v = self.r(f, 5).wrapping_add(t);
                self.put(f, 5, v);
                let b4 = self.r(f, 4);
                if b4 as u32 + v as u32 > 8 {
                    self.put(f, 5, 8u8.wrapping_sub(b4));
                }
                self.draw(3, fi);
            }
            b']' => {
                let v = self.r(f, 4).wrapping_add(t);
                self.put(f, 4, v.min(8));
                let b5 = self.r(f, 5);
                self.put(f, 5, if (b5 as i32) - ti < 0 { 0 } else { b5.wrapping_sub(t) });
                self.draw(3, fi);
            }
            0..=0x3F => {
                if s0 {
                    self.anim(&[5, c as i32, fi, ti]);
                }
                let v = self.r(f, 2);
                if v != 0 {
                    self.put(f, 2, v - 1);
                    if v == 1 {
                        self.anim(&[3, fi, 1, 0]);
                    }
                }
                self.draw(1, 1);
            }
            101..=0x7F => self.set_carry(c - 100),
            _ => {}
        }
    }
}

fn day_replay(w: *mut Ja1World, h: *const Ja1Host) {
    let ai = Ai { w, h, s: 0 };
    let n = ai.call(op::REPLAY_COUNT, &[]) as i16;
    if n == 0 {
        return;
    }
    let real = unsafe { (*w).sector_state };
    unsafe { (*w).sector_state = (*w).sector_replay };
    let show = unsafe { (*w).opt_replays } != 0;
    let mut rp = Replay { ai, show };
    rp.ai.call(op::REPLAY_DRAW, &[0, 0]);
    for i in 0..n as i32 {
        let e = rp.ai.call(op::REPLAY_RECORD, &[i]);
        if e >> 24 & 1 != 0 {
            rp.show = false;
        }
        rp.event(e as u8, (e >> 8) as u8, (e >> 16) as u8);
    }
    if !rp.show {
        rp.workable_all();
        rp.ai.call(op::REPLAY_DRAW, &[0, 0]);
    }
    unsafe { (*w).sector_state = real };
}

#[no_mangle]
pub extern "C" fn ja1_day_replay(w: *mut Ja1World, h: *const Ja1Host) {
    if w.is_null() || h.is_null() || unsafe { (*w).sector_replay.is_null() } {
        return;
    }
    let real = unsafe { (*w).sector_state };
    if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| day_replay(w, h))).is_err() {
        unsafe { (*w).sector_state = real };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::c_void;

    struct Day {
        events: Vec<[u8; 3]>,
        anims: Vec<[i32; 4]>,
    }

    unsafe extern "C" fn random(_: *mut c_void, _: i32) -> i32 {
        0
    }

    unsafe extern "C" fn call(ctx: *mut c_void, o: i32, a: *const i32, n: i32, _: *mut u8, _: i32) -> u32 {
        let d = &mut *(ctx as *mut Day);
        let a = if n > 0 { std::slice::from_raw_parts(a, n as usize) } else { &[] };
        match o {
            op::REPLAY_COUNT => d.events.len() as u32,
            op::REPLAY_RECORD => {
                let e = d.events[a[0] as usize];
                e[0] as u32 | (e[1] as u32) << 8 | (e[2] as u32) << 16
            }
            op::REPLAY_ANIM => {
                if a[0] != 2 {
                    d.anims.push([a[0], a[1], a[2], a.get(3).copied().unwrap_or(0)]);
                }
                0
            }
            _ => 0,
        }
    }

    /// The animations (k, a1, a2, a3) of a day with fixes `mask`; `r` = (sector, owned, enemies, mercs).
    fn day(mask: u64, r: &[(usize, u8, u8, u8)], events: &[(u8, u8, u8)]) -> Vec<[i32; 4]> {
        let _lock = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old = crate::fanfix::port_mask();
        crate::fanfix::port_set(mask);
        let mut t = vec![0u8; REPLAY_LEN];
        for &(s, own, en, me) in r {
            t[9 * s..9 * s + 3].copy_from_slice(&[own, en, me]);
        }
        let mut d = Day { events: events.iter().map(|e| [e.0, e.1, e.2]).collect(), anims: vec![] };
        let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
        w.sector_replay = t.as_mut_ptr();
        w.sector_state = t.as_mut_ptr();
        w.opt_replays = 1;
        let h = Ja1Host { ctx: &mut d as *mut Day as *mut c_void, random: Some(random), call: Some(call), host_ops: 0 };
        ja1_day_replay(&mut *w, &h);
        crate::fanfix::port_set(old);
        d.anims
    }

    const P29: u64 = 1 << 28;

    /// An attack: the march, then the enemy flag rises (1.13b); with P29 the enemy flag first, then the march.
    #[test]
    fn flags_of_a_march() {
        let r = [(59, 1, 0, 2), (58, 0, 4, 0)];
        assert_eq!(day(0, &r, &[(59, 58, b'J')]), [[1, 59, 58, 1], [0, 58, 2, 1]]);
        assert_eq!(day(P29, &r, &[(59, 58, b'J')]), [[0, 58, 2, 1], [1, 59, 58, 1]]);
        // A sector with no enemy that the squad does not own: no flag with P29, at the arrival, the way out and the day end.
        let r = [(59, 1, 0, 2)];
        let ev = [(59, 58, b'J'), (58, 57, b'J'), (57, 57, b'Y')];
        assert_eq!(day(0, &r, &ev).iter().filter(|a| a[0] == 0 && a[2] == 2).count(), 4);
        assert_eq!(day(P29, &r, &ev), [[1, 59, 58, 1], [1, 58, 57, 1], [0, 57, 1, 0]]);
        // The squad leaves living enemies behind: their flag goes down.
        assert_eq!(day(P29, &[(58, 0, 4, 2)], &[(58, 59, b'J')]), [[1, 58, 59, 1], [0, 58, 2, 0]]);
    }

    /// The last attacker dies in the squad's own sector: his flag burns with P29 (1.13b leaves it), once.
    #[test]
    fn beaten_attackers_flag_burns() {
        let ev = [(48, 48, b'T'), (48, 48, b'T'), (48, 48, b'T')];
        assert!(day(0, &[(48, 1, 2, 3)], &ev).is_empty());
        assert_eq!(day(P29, &[(48, 1, 2, 3)], &ev), [[3, 48, 2, 0]]);
        assert!(day(P29, &[(48, 0, 2, 3)], &ev).is_empty(), "not owned: event O burns it");
        assert!(day(P29, &[(48, 1, 2, 0)], &ev).is_empty(), "no squad: event P burns it");
    }
}
