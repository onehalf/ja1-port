//! Port mod `dg_lines` (extra X21, #137 c17363; default off = 1.13b): three Deadly Games lines for events that JA1 has no
//! line for. The rules here only find the event and tell the front-end (host op 360 dg_line: slot, DG DAY line); it
//! picks, limits and plays (ja1front dgvoice.rs, sound.rs). No world field and no random number of the game changes.

use std::cell::Cell;

/// The extra id of `dg_lines` (fanfix::EXTRA_KEYS, X01 first).
pub const DG_LINES: u32 = 21;
/// The Deadly Games DAY lines: the merc killed an enemy, his wound bleeds, a shot went past him.
pub const KILL: i32 = 40;
pub const BLEED: i32 = 28;
pub const NEAR_MISS: i32 = 18;
/// In place of a line: the merc was hit, so a line of his that waits does not play.
pub const CANCEL: i32 = 0;

#[inline]
pub fn on() -> bool {
    crate::fanfix::extra_on(DG_LINES)
}

thread_local!(static HIT_BY: Cell<[u32; 8]> = const { Cell::new([0; 8]) });

/// Attack `id` (trace::attack, 0 = none known) hit merc `slot`.
pub(crate) fn hit(slot: usize, id: u32) {
    let mut v = HIT_BY.get();
    if let Some(x) = v.get_mut(slot) {
        *x = id;
    }
    HIT_BY.set(v);
}

/// An earlier bullet of attack `id` hit merc `slot`: a later one that goes past him is no near miss.
pub(crate) fn was_hit(slot: usize, id: u32) -> bool {
    id != 0 && HIT_BY.get().get(slot) == Some(&id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hit_counts_for_its_own_attack_only() {
        hit(3, 7);
        assert!(was_hit(3, 7) && !was_hit(3, 8) && !was_hit(2, 7) && !was_hit(9, 7));
        hit(3, 0);
        assert!(!was_hit(3, 0) && !was_hit(3, 7));
        hit(9, 7);
        assert_eq!(crate::fanfix::EXTRA_KEYS[DG_LINES as usize - 1], "dg_lines");
    }

    use crate::ffi::{ja1_bleed, ja1_kill, ja1_shot_alert, ja1_take_damage};
    use crate::ffi::{Ja1Host, Ja1World};
    use std::ffi::c_void;

    /// The dg_line calls (slot, line) of one library call. `set` writes the soldier records; `sees` = the answer of the
    /// sight line; `known` = the knowledge byte of slot 40.
    fn lines(on: bool, known: u8, sees: u32, set: &dyn Fn(&mut [u8]), go: &dyn Fn(*mut Ja1World, *const Ja1Host)) -> Vec<(i32, i32)> {
        struct Ctx(Vec<(i32, i32)>, u32);
        unsafe extern "C" fn rnd(_: *mut c_void, _: i32) -> i32 {
            0
        }
        unsafe extern "C" fn call(ctx: *mut c_void, op: i32, a: *const i32, _: i32, _: *mut u8, _: i32) -> u32 {
            let c = &mut *(ctx as *mut Ctx);
            match op {
                crate::ai::op::DG_LINE => c.0.push((*a, *a.add(1))),
                crate::ai::op::SIGHT_LINE => return c.1,
                _ => {}
            }
            0
        }
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old = crate::fanfix::extra_mask();
        crate::fanfix::extra_set(if on { 1 << (DG_LINES - 1) } else { 0 });
        let mut sol = vec![0u8; 48 * 0x200];
        for (k, r) in sol.chunks_exact_mut(0x200).enumerate() {
            (r[0x17A], r[0x1DA], r[0x1D8]) = (k as u8, 0x40, 0x40);
            r[0x114..0x116].copy_from_slice(&(1000u16 + k as u16).to_le_bytes());
            if matches!(k, 2 | 40) {
                (r[0x182], r[0x138], r[0x183], r[0x184]) = (1, 1, 60, 80);
            }
        }
        set(&mut sol);
        let mut know = vec![known; 48];
        let mut state = vec![9u8; 60 * 9];
        let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
        (w.soldiers, w.knowledge, w.sector_state) = (sol.as_mut_ptr(), know.as_mut_ptr() as *mut _, state.as_mut_ptr() as *mut _);
        let mut c = Ctx(vec![], sees);
        let h = Ja1Host { ctx: &mut c as *mut _ as *mut c_void, random: Some(rnd), call: Some(call), host_ops: !0 };
        go(&mut *w, &h);
        crate::fanfix::extra_set(old);
        c.0
    }

    #[test]
    fn the_killer_of_an_enemy_speaks() {
        let run = |on, victim: usize, killer: u8, hp: u8, quiet| {
            lines(on, 0, 0, &move |s| {
                s[victim * 0x200 + 0x1DA] = killer;
                s[2 * 0x200 + 0x183] = hp;
            }, &move |w, h| ja1_kill(w, h, victim as i32, quiet))
        };
        assert_eq!(run(true, 40, 2, 60, 0), [(2, KILL)]);
        assert_eq!(run(true, 40, 2, 15, 0), [(2, KILL)]);
        for (on, victim, killer, hp, quiet) in
            [(false, 40, 2, 60, 0), (true, 8, 2, 60, 0), (true, 40, 9, 60, 0), (true, 40, 3, 60, 0), (true, 40, 2, 14, 0), (true, 40, 2, 60, 1)]
        {
            assert_eq!(run(on, victim, killer, hp, quiet), [], "{on} {victim} {killer} {hp} {quiet}");
        }
    }

    #[test]
    fn a_bleeding_merc_on_his_feet_speaks() {
        let run = |on, slot: usize, hp: u8, down: u8, timer: u8| {
            lines(on, 0, 0, &move |s| {
                let r = &mut s[slot * 0x200..][..0x200];
                (r[0x182], r[0x183], r[0x184], r[0x185], r[0x186], r[0x1F0]) = (1, hp, 80, 20, down, timer);
            }, &move |w, h| ja1_bleed(w, h, slot as i32))
        };
        assert_eq!(run(true, 2, 40, 0, 1), [(2, BLEED)]);
        for (on, slot, hp, down, timer) in [(false, 2, 40, 0, 1), (true, 40, 40, 0, 1), (true, 2, 14, 0, 1), (true, 2, 40, 1, 1), (true, 2, 40, 0, 9)] {
            assert_eq!(run(on, slot, hp, down, timer).iter().filter(|l| l.1 == BLEED).count(), 0, "{on} {slot} {hp} {down} {timer}");
        }
    }

    #[test]
    fn a_shot_past_a_merc_is_a_near_miss() {
        // enemy `by` shoots at `to`; `far` = the bullet stopped long before him
        let run = |on, known, sees, by: usize, to: u8, far: bool| {
            lines(on, known, sees, &move |s| {
                let r = &mut s[by * 0x200..][..0x200];
                r[0x1D8] = to;
                let to_tile = to as usize * 0x200 + 0x114;
                r[0x118..0x11A].copy_from_slice(&(if far { 400u16 } else { 0 }).to_le_bytes());
                s[to_tile..to_tile + 2].fill(0);
            }, &move |w, h| ja1_shot_alert(w, h, by as i32, 1))
        };
        hit(2, 0);
        assert_eq!(run(true, 1, 0, 40, 2, false), [(2, NEAR_MISS)], "a known enemy");
        assert_eq!(run(true, 0, 1, 40, 2, false), [(2, NEAR_MISS)], "he sees the enemy now");
        assert_eq!(run(true, 0, 0, 40, 2, false), [], "DAY 1 comes");
        assert_eq!(run(false, 1, 0, 40, 2, false), []);
        assert_eq!(run(true, 1, 0, 40, 2, true), [], "the bullet did not come near");
        assert_eq!(run(true, 1, 0, 2, 40, false), [], "a merc shoots");
        // an earlier bullet of the same burst hit him
        crate::trace::attack::aim(40);
        crate::trace::attack::launch(40);
        hit(2, crate::trace::attack::flies(40));
        assert_eq!(run(true, 1, 0, 40, 2, false), []);
        crate::trace::attack::aim(40);
        crate::trace::attack::launch(40);
        assert_eq!(run(true, 1, 0, 40, 2, false), [(2, NEAR_MISS)], "the next attack");
    }

    #[test]
    fn a_hit_stops_the_waiting_line() {
        let run = |on, slot: i32| lines(on, 0, 0, &|_| {}, &move |w, h| ja1_take_damage(w, h, slot, 0x1356, 5, 1, 40, 0));
        assert_eq!(run(true, 2), [(2, CANCEL)]);
        assert_eq!((run(true, 40), run(false, 2)), (vec![], vec![]));
    }
}
