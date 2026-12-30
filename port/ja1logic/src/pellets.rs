//! Mod gun_roles (Insert #16242 part 2): the pellets of a shotgun shot. A soldier record holds one bullet. The other
//! pellets of the shot wait in guns.rs; each one takes its turn in the record and runs the retail flight and hit test.
//! With the switch off no list exists and every path here is dead. A child module of `ai`.
use super::damage::{put8, DMG_TEXT_LEN};
use super::search::s16;
use super::shoot::{tbl, SHOT_RANGE_LEN};
use super::{op, Ai, NO_SLOT};
use crate::guns::{self, Aim, Pellet, SNAP, SNAP_LEN};

/// A pellet that misses flies to a point this many pixels away, so a small angle keeps its value in whole pixels.
const FAR: f64 = 400.0;

impl Ai {
    fn snap(&self) -> Pellet {
        let mut p = [0u8; SNAP_LEN];
        for (v, o) in p.iter_mut().zip(SNAP.iter().flat_map(|&(o, n)| o..o + n)) {
            *v = self.rd8(o);
        }
        p
    }
    fn put(&self, p: &Pellet) {
        for (&v, o) in p.iter().zip(SNAP.iter().flat_map(|&(o, n)| o..o + n)) {
            self.wr8(o, v);
        }
    }

    /// Is the gun in the hand of this merc set to burst? The mode belongs to the player: other soldiers may hold a gun with
    /// the mark, and it means nothing to them.
    pub(super) fn burst_mode(&self) -> bool {
        self.s < 8 && guns::burst_armed(self.rd8(0), self.rd8(1), self.rd8(8))
    }

    /// Does this enemy fire a burst at the soldier on `tile`? `cost` = the AP of one shot.
    pub(super) fn enemy_burst(&self, tile: i32, cost: i32) -> bool {
        if guns::burst_done(self.s) || self.hand_gun(self.s).is_none() || self.a_occupant(tile) >= NO_SLOT {
            return false;
        }
        let own = unsafe { (*self.w).combat != 0 && (*self.w).interrupt_turn != 0 };
        let tiles = self.call(op::TILE_DIST, &[tile, s16(self.rd16(0x114) as i32)]) as i32;
        guns::enemy_bursts(self.rd8(0), self.rd8(1), self.rd8(8), own, tiles, self.s8(0x1A5), cost)
    }

    /// An enemy won an interrupt against a merc (`selected` = who has the turn): no burst until his next own turn.
    pub(super) fn no_burst_in_interrupt(&self) {
        if unsafe { (*self.w).selected } < 8 {
            guns::burst_done_set(self.s);
        }
    }

    /// The chances of a burst at `tile`; `ch` = the normal chance with no aim clicks.
    pub(super) fn burst_chances(&self, tile: i32, ch: i32) -> [i32; guns::BURST_SHOTS as usize] {
        let me = s16(self.rd16(0x114) as i32);
        let tiles = self.call(op::TILE_DIST, &[tile, me]) as i32;
        let Some(b) = self.hand_gun(self.s).and_then(|g| g.burst.as_ref()) else { return [ch; guns::BURST_SHOTS as usize] };
        guns::burst_chances(b, ch, tile == s16(self.rd16(0xD0) as i32), tiles)
    }

    /// The AP that a burst of the gun in the hand costs on top of a shot.
    pub(super) fn burst_ap(&self) -> i32 {
        self.hand_gun(self.s).and_then(|g| g.burst.as_ref()).map_or(0, |b| b.ap)
    }

    /// Fire gun steps 5..7 for a gun with pellets, and for a burst: each one has its own roll at its chance. A hit flies
    /// at the end point of step 4. A miss flies past it, at a random angle inside the cone; in a burst also at the next tile.
    pub(super) fn fire_pellets(&self, tile: i32, chances: &[i32], spread: u8, burst: bool) {
        let g = |o: usize| s16(self.rd16(o) as i32);
        let (x0, y0) = (g(0x116) + 2, g(0x118) + 4);
        let (dx, dy) = (g(0xDE) - x0, g(0xE0) - y0);
        let dist = dx.abs().max(dy.abs());
        let aims: Vec<Aim> = chances
            .iter()
            .enumerate()
            .map(|(k, &ch)| {
                let r = (self.random(100) + 1) as i8 as i32;
                let (by, id) = (self.slot() as u8, crate::trace::attack::aimed(self.s));
                crate::trace::roll(match k {
                    0 => crate::trace::Roll::Hit { by, chance: ch, roll: r, id },
                    _ => crate::trace::Roll::Pellet { by, chance: ch, roll: r, id },
                });
                let (mut x, mut y) = (g(0xDE), g(0xE0));
                // At 20 pixels and less every bullet hits (Launch step 9), also a pellet. Not a bullet of a burst (the maintainer
                // 2026-12-14: "each shot should roll separately for hit"): its miss flies past the target.
                if r > ch && (dist > 20 || burst && dist > 0) {
                    let a = (self.random(spread as i32 * 10 + 1) - spread as i32 * 5) as f64 / 10.0;
                    let (s, c) = a.to_radians().sin_cos();
                    let k = FAR / dist as f64;
                    let (dx, dy) = (dx as f64 * k, dy as f64 * k);
                    (x, y) = (x0 + (dx * c - dy * s).round() as i32, y0 + (dx * s + dy * c).round() as i32);
                }
                Aim { x: x as u16, y: y as u16, hit: r <= ch, margin: (ch - r).max(0) as u8 }
            })
            .collect();
        self.wr16(0xDC, tile as u16);
        self.put_aim(&aims[0]);
        guns::volley_aim(self.s, self.hand_item(), burst, &aims[1..]);
    }

    fn put_aim(&self, a: &Aim) {
        self.wr16(0xDE, a.x);
        self.wr16(0xE0, a.y);
        self.wr8(0x1BC, a.hit as u8);
        self.wr8(0x1FC, a.margin);
    }

    /// Launch steps 4 and 5 for the other pellets. The record keeps the first one. Those of a burst wait in the gun.
    pub(super) fn launch_pellets(&self, aims: &[Aim], burst: bool) {
        let first = self.snap();
        let g = |o: usize| s16(self.rd16(o) as i32);
        let air: Vec<Pellet> = aims
            .iter()
            .map(|a| {
                self.put(&first);
                self.put_aim(a);
                self.bullet_height((g(0xE4) - g(0xDE)).abs().max((g(0xE6) - g(0xE0)).abs()).max(1));
                self.line_start();
                self.snap()
            })
            .collect();
        self.put(&first);
        if burst {
            guns::queue_set(self.s, air);
        } else {
            guns::air_set(self.s, air);
        }
    }

    /// Part 5, for the drawing only: the bullet in the record leaves the gun now. The light is at the gun tip of the
    /// shot animation. The bullets fly on a line some pixels lower: its first shown place is past shot_range of the facing
    /// (Projectile step 4).
    pub(super) fn muzzle_light(&self, smoke: bool) {
        let g = |o: usize| s16(self.rd16(o) as i32);
        let dir = (g(0xDE) - g(0xE4), g(0xE0) - g(0xE6));
        let dist = dir.0.abs().max(dir.1.abs()).max(1);
        let n = (tbl(unsafe { (*self.w).shot_range }, SHOT_RANGE_LEN, self.s8(0x1A1) as i64) as i32 + 1).min(dist);
        let line = (g(0xE4) + dir.0 * n / dist, g(0xE6) + dir.1 * n / dist - (g(0xF2) + g(0xE8) * n) / 400);
        let long = guns::pose(self.rd8(0), self.rd8(8)) >= 8;
        let tip = guns::TIPS[long as usize].get((self.s8(0x1A1) - 1) as usize);
        let at = tip.map_or(line, |t| (g(0x116) + t.0, g(0x118) + t.1));
        guns::flash_add(guns::Flash { slot: self.s, at, dir, smoke, age: 0 }, (at.0 - line.0, at.1 - line.1));
    }

    /// Mod burst, each frame: the next bullet of the burst leaves the gun when its time came. It has its own jam roll,
    /// sound, wear roll and round. A jam, and a soldier who is down or has another item in his hand, stop the burst.
    pub(super) fn burst_next(&self) {
        if guns::queued(self.s) == 0 {
            return;
        }
        let able = |a: &Self| {
            let (up, rounds) = (a.rd8(0x183) as i8 >= 15, a.rd8(1) as i8);
            a.rd8(0x182) != 0 && a.rd8(0x138) != 0 && up && a.hand_gun(a.s).is_some_and(|g| g.burst.is_some()) && rounds > 0
        };
        if !able(self) {
            return self.burst_stop();
        }
        if !guns::queue_due(self.s) {
            return;
        }
        // Gun jam forgets the attack: the bullet in flight and the alert of its target (+0x1D8) stay.
        let (flying, target) = (self.snap(), self.rd8(0x1D8));
        self.call(op::GUN_JAM, &[self.slot()]);
        if !able(self) {
            self.put(&flying);
            self.wr8(0x1D8, target);
            return self.burst_stop();
        }
        let Some(next) = guns::queue_pop(self.s) else { return };
        if self.rd8(0x1BF) == 3 {
            let mut air = guns::air_take(self.s);
            air.push(flying);
            guns::air_set(self.s, air);
        }
        self.put(&next);
        self.muzzle_light(false);
        unsafe { (*self.w).busy_timer = 5000 };
        self.shot_sound(self.rd8(0x1F5));
        self.spend_round();
        // Launch step 9 for this bullet only.
        let new = std::cell::Cell::new(true);
        self.volley_run(|a| {
            let g = |o: usize| s16(a.rd16(o) as i32);
            if new.replace(false) {
                a.near_impact((g(0xE4) - g(0xDE)).abs().max((g(0xE6) - g(0xE0)).abs()));
            }
        });
    }

    /// The bullets that did not leave the gun stay in it. With no bullet in flight the attack ends now.
    fn burst_stop(&self) {
        crate::trace::roll(crate::trace::Roll::Held { by: self.slot() as u8, n: guns::queued(self.s) as u8, id: crate::trace::attack::flies(self.s) }); // (fight log only)
        guns::queue_set(self.s, vec![]);
        if self.rd8(0x1BF) != 3 {
            self.shot_end(0, 0);
            unsafe { (*self.w).active_slot = self.slot() as u8 };
        }
    }

    /// Run `f` on every pellet that flies; the record then holds one that still flies (if any).
    pub(super) fn volley_run(&self, f: impl Fn(&Self)) {
        let mut all = guns::air_take(self.s);
        all.insert(0, self.snap());
        let mut alive: Vec<Pellet> = Vec::new();
        for (k, p) in all.iter().enumerate() {
            self.put(p);
            guns::others_set(self.s, alive.len() + all.len() - k - 1);
            f(self);
            if self.rd8(0x1BF) == 3 {
                alive.push(self.snap());
            }
        }
        if !alive.is_empty() {
            self.put(&alive.remove(0));
        }
        guns::air_set(self.s, alive);
    }

    /// A pellet goes on where the hit test stops it: a soldier that an earlier pellet killed, and the soldier aimed at
    /// when the roll of this pellet was a miss.
    pub(super) fn pellet_passes(&self, t: i32) -> bool {
        let o = self.occupant(t as u16);
        o != NO_SLOT && (self.rd8_of(o as usize, 0x183) == 0 || self.rd8(0x1BC) == 0 && t == s16(self.rd16(0xDC) as i32))
    }

    /// The number over a soldier shows the damage of all pellets of the shot so far (TakeDamage step 7 a wrote the one
    /// of the last pellet).
    pub(super) fn pellet_text(&self, o: usize) {
        let p = unsafe { (*self.w).dmg_text };
        if p.is_null() || o >= 48 {
            return;
        }
        let text: String = (0..5).map(|k| unsafe { p.add(5 * o + k).read() }).take_while(|&b| b != 0).map(char::from).collect();
        let d = text.trim_start_matches('-').parse().unwrap_or(0);
        let sum = guns::dealt(self.s, o, d);
        if d > 0 {
            guns::number_add(o, d, sum, (s16(self.rd16_of(o, 0x116) as i32), s16(self.rd16_of(o, 0x118) as i32)));
        }
        if sum > 0 {
            for (k, b) in format!("-{sum}\0").bytes().take(5).enumerate() {
                put8(p, DMG_TEXT_LEN, (5 * o + k) as i64, b);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Ja1Host, Ja1World};
    use super::*;
    use std::ffi::c_void;

    const ME: usize = 0;
    const FOE: usize = 41;
    /// Shooter on row 20, column 10; target 8 tiles to the right.
    const FROM: usize = 20 * 56 + 10;
    const TO: usize = FROM + 8;

    struct Sim {
        ops: Vec<(i32, Vec<i32>)>,
        /// Random answers in order; then the middle of the range.
        draws: Vec<i32>,
        world: *mut Ja1World,
        /// Damage of a pellet.
        dmg: u8,
        /// Gun jam number k (0 = the first call) jams the gun.
        jam: Option<usize>,
    }
    unsafe extern "C" fn rnd(ctx: *mut c_void, n: i32) -> i32 {
        let s = &mut *(ctx as *mut Sim);
        if s.draws.is_empty() { n / 2 } else { s.draws.remove(0).min(n - 1) }
    }
    /// Retail hit test on the centre of a body; damage: health and text as TakeDamage writes them.
    unsafe extern "C" fn call(ctx: *mut c_void, o: i32, a: *const i32, n: i32, _: *mut u8, _: i32) -> u32 {
        let s = &mut *(ctx as *mut Sim);
        let a = if n > 0 { std::slice::from_raw_parts(a, n as usize).to_vec() } else { vec![] };
        s.ops.push((o, a.clone()));
        let w = &mut *s.world;
        if o == op::CHANCE_TO_HIT {
            return 50;
        }
        if o == op::HIT_TEST {
            let t = super::super::fire::vt(a[1], a[2]) as usize;
            let who = *w.tiles.add(t * 8 + 5) & 0x7F;
            return (who < 0x30 && (a[1] - (t as i32 % 56 * 16 + 7)).abs() <= 1) as u32;
        }
        if o == op::TILE_DIST {
            return (a[0] % 56 - a[1] % 56).abs().max((a[0] / 56 - a[1] / 56).abs()) as u32;
        }
        if o == op::GUN_JAM && s.ops.iter().filter(|x| x.0 == o).count() == s.jam.map_or(0, |k| k + 1) {
            // As Gun jam leaves it: a negative count, the attack forgotten.
            let r = w.soldiers.add(a[0] as usize * 0x200);
            *r.add(1) = (*r.add(1)).wrapping_neg();
            *r.add(0x1D8) = NO_SLOT;
            (r.add(0xDC) as *mut u16).write_unaligned(0x0C41);
        }
        if o == op::BULLET_DAMAGE {
            return s.dmg as u32;
        }
        if o == op::TAKE_DAMAGE {
            let hp = w.soldiers.add(a[0] as usize * 0x200 + 0x183);
            let d = (*hp).min(a[2] as u8);
            *hp -= d;
            for (k, b) in format!("-{d}\0").bytes().enumerate() {
                *w.dmg_text.add(a[0] as usize * 5 + k) = b;
            }
        }
        0
    }

    struct Scene {
        sol: Vec<u8>,
        _bufs: Vec<Vec<u8>>,
        text: Vec<u8>,
        w: Box<Ja1World>,
        sim: Box<Sim>,
    }
    impl Scene {
        fn new(item: u8, hp: u8, dmg: u8, draws: &[i32]) -> Scene {
            let (mut sol, mut tiles) = (vec![0u8; 48 * 0x200], vec![0u8; 3136 * 8]);
            (0..3136).for_each(|t| tiles[t * 8 + 5] = 0x7F);
            for (s, t) in [(ME, FROM), (FOE, TO)] {
                tiles[t * 8 + 5] = s as u8;
                let r = &mut sol[s * 0x200..];
                let mut p = |o: usize, v: usize| r[o..o + 2].copy_from_slice(&(v as u16).to_le_bytes());
                p(0x114, t);
                p(0x116, t % 56 * 16 + 5);
                p(0x118, t / 56 * 14 + 5);
                p(0xDC, TO);
                (r[0x182], r[0x183], r[0x138]) = (1, hp, 1);
            }
            (sol[0], sol[1], sol[2], sol[0x1D8]) = (item, 6, 100, FOE as u8);
            let mut weapons = vec![0u8; 256 * 6];
            (0..256).for_each(|k| weapons[k * 6 + 4] = 6);
            let types = vec![0u8; crate::perks::item_types_len()];
            let mut text = vec![0u8; 240];
            let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
            (w.soldiers, w.tiles, w.dmg_text) = (sol.as_mut_ptr(), tiles.as_mut_ptr(), text.as_mut_ptr());
            (w.weapons, w.item_types, w.selected, w.active_slot) = (weapons.as_ptr(), types.as_ptr(), 0x40, 0x40);
            let sim = Box::new(Sim { ops: vec![], draws: draws.to_vec(), world: &mut *w, dmg, jam: None });
            Scene { sol, _bufs: vec![tiles, weapons, types], text, w, sim }
        }
        fn run<T>(&mut self, f: impl FnOnce(&Ai) -> T) -> T {
            let h = Ja1Host { ctx: &mut *self.sim as *mut Sim as *mut c_void, random: Some(rnd), call: Some(call), host_ops: !0 };
            f(&Ai::new(&mut *self.w, &h, ME as i32).unwrap())
        }
        fn fire(&mut self) {
            self.run(|a| {
                a.fire_gun(TO as i32);
                a.launch();
            });
        }
        /// Step until the shot ends; the most pellets seen in flight.
        fn fly(&mut self) -> usize {
            let mut most = 0;
            for _ in 0..500 {
                if self.sol[0x1BF] != 3 {
                    return most;
                }
                most = most.max(1 + guns::others(ME));
                self.run(|a| {
                    a.fire_now(); // the frame asks; a shot in flight does not end
                    a.wr32(0xCC, 0);
                    a.projectile_step();
                });
            }
            panic!("the shot does not end");
        }
        fn count(&self, o: i32) -> usize {
            self.sim.ops.iter().filter(|x| x.0 == o).count()
        }
        fn health(&self) -> u8 {
            self.sol[FOE * 0x200 + 0x183]
        }
        fn number(&self) -> String {
            self.text[FOE * 5..].iter().take_while(|&&b| b != 0).map(|&b| b as char).collect()
        }
    }
    fn roles(on: bool) -> (std::sync::MutexGuard<'static, ()>, u64) {
        let g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old = crate::fanfix::extra_mask();
        crate::fanfix::extra_set(if on { 1 << (guns::GUN_ROLES - 1) } else { 0 });
        guns::volleys_clear();
        (g, old)
    }

    /// Insert #16242 part 3: the Uzi = a Beretta (24, 12 tiles) with the mark: 22 and 12 tiles (Insert #16342) for the damage of a
    /// bullet, the AI's damage and the hit chance. No mark, another value, another gun or the switch off = the table. The bullet
    /// keeps its gun when the hand is empty.
    #[test]
    fn uzi_numbers() {
        let (_g, old) = roles(false);
        let mut chances = vec![];
        for (on, item, b8, dmg, range) in [
            (true, 3u8, guns::UZI_MARK, 22, 12),
            (true, 3, 0, 24, 12),
            (true, 3, 100, 24, 12),
            (true, 5, guns::UZI_MARK, 24, 12),
            (false, 3, guns::UZI_MARK, 24, 12),
        ] {
            crate::fanfix::extra_set(if on { 1 << (guns::BURST - 1) } else { 0 });
            let mut s = Scene::new(item, 60, 10, &[]);
            let at = item as usize;
            s._bufs[1][at * 6 + 5] = 24;
            s._bufs[2][at * 12 + 11] = 12;
            s.sol[8] = b8;
            let case = format!("on {on}, item {item}, byte {b8}");
            s.run(|a| {
                assert_eq!(a.gun_range(ME), range, "{case}");
                // About 8 tiles, chance 100: the share that the distance and the chance leave
                let g = |r: usize, o: usize| s16(a.rd16_of(r, o) as i32);
                let d = super::super::search::world_dist(g(ME, 0x116), g(ME, 0x118), g(FOE, 0x116), g(FOE, 0x118));
                let q = d as i32 * 50 / (range * 15);
                assert_eq!(a.expected_damage(FOE, 100), dmg * (125 - q) / 100, "{case}: expected damage");
            });
            // 11 tiles away: in the range of both, so the Uzi has the chance of the Beretta.
            (s.sol[0x184], s.sol[0x18A], s.sol[0x191], s.sol[0x192]) = (60, 100, 100, 5);
            chances.push(s.run(|a| a.chance_to_hit(FROM as i32 + 11, 0)));
            // The bullet flew half its range: 75 %; the draw in the middle adds 0.
            s.run(|a| a.launch());
            (0..12).for_each(|k| s.sol[k] = 0);
            s.sol[0x1FC] = 0;
            s.sol[0xC8..0xCA].copy_from_slice(&((range * 15 / 2) as u16).to_le_bytes());
            assert_eq!(s.run(|a| a.bullet_damage()), dmg * 75 / 100, "{case}: bullet");
        }
        assert!(chances[1] > 20 && chances.iter().all(|&c| c == chances[1]), "{chances:?}");
        crate::fanfix::extra_set(old);
    }

    /// Draws of Fire gun on a soldier: 2 for the height, then one roll for each pellet (a roll of 10 hits at 50).
    const HITS: [i32; 6] = [0, 0, 9, 9, 9, 9];

    /// One shot = 1 round, 1 AP cost, 1 launch sound, 1 alert, 1 shot noise, 1 busy count, 1 practice; 4 pellets hit, the number over the
    /// target is the sum.
    #[test]
    fn four_pellets_one_shot() {
        let (_g, old) = roles(true);
        for (item, n) in [(8u8, 4usize), (9, 3), (12, 3)] {
            let mut s = Scene::new(item, 90, 11, &HITS);
            s.w.busy = 2; // two other things run
            s.fire();
            assert_eq!((s.sol[1], s.w.busy, s.count(op::SPEND_AP), s.count(op::STAT_PRACTICE)), (5, 3, 1, 1), "item {item}");
            assert_eq!(s.fly(), n, "item {item}: pellets in flight");
            assert_eq!((s.count(op::TAKE_DAMAGE), s.health()), (n, 90 - 11 * n as u8), "item {item}");
            assert_eq!((s.count(op::SHOT_ALERT), s.w.busy, s.number()), (1, 2, format!("-{}", 11 * n)), "item {item}");
            let shots = s.sim.ops.iter().filter(|o| o.0 == op::MAKE_NOISE && o.1[4] == 5).count();
            assert_eq!((shots, s.count(op::STAT_PRACTICE)), (1, 2), "item {item}: noise, practice");
            assert_eq!((s.w.active_slot, s.count(op::NEXT_TURN)), (ME as u8, 0), "the frame ends the attack");
        }
        crate::fanfix::extra_set(old);
    }

    /// Part 5: buckshot gives one light with smoke at the gun tip, each bullet of a burst its own light without smoke, a
    /// retail bullet none. They end on the clock, and another game has none.
    #[test]
    fn the_light_at_the_muzzle() {
        let (_g, old) = roles(true);
        guns::volleys_clear();
        let mut s = Scene::new(8, 90, 11, &HITS);
        s.sol[0x1A1] = 3;
        s.fire();
        let (f, m) = (guns::flashes(), guns::muzzle(ME).unwrap());
        let p = (FROM as i32 % 56 * 16 + 5, FROM as i32 / 56 * 14 + 5);
        assert_eq!((f.len(), f[0].at, f[0].smoke, f[0].age, m.burst), (1, (p.0 + 5, p.1 - 10), true, 0, false));
        assert_eq!((m.at, m.off.0), (f[0].at, 5 - 2 - 1), "no shot_range table here: 1 pixel from the start");
        guns::flash_tick(440);
        assert_eq!(guns::flashes()[0].age, 440);
        guns::flash_tick(10);
        assert!(guns::flashes().is_empty());
        for (on, item) in [(false, 8u8), (true, 10)] {
            crate::fanfix::extra_set(if on { 1 << (guns::GUN_ROLES - 1) } else { 0 });
            Scene::new(item, 90, 11, &HITS).fire();
            assert_eq!((guns::flashes().len(), guns::muzzle(ME)), (0, None), "item {item}");
        }
        crate::fanfix::extra_set(1 << (guns::BURST - 1));
        let mut s = burst_scene(guns::BURST_MARK, 6, &[0, 0, 0, 0, 0]);
        s.fire();
        s.burst();
        let f = guns::flashes();
        assert!(f.len() == 3 && f.iter().all(|x| !x.smoke) && guns::muzzle(ME).unwrap().burst);
        guns::flash_tick(100);
        assert!(guns::flashes().is_empty());
        Scene::new(guns::BERETTA, 90, 11, &HITS).fire();
        assert_eq!(guns::muzzle(ME), None, "a single shot after the burst");
        burst_scene(guns::BURST_MARK, 6, &[0, 0, 0, 0, 0]).fire();
        assert_eq!(guns::flashes().len(), 1);
        guns::volleys_clear();
        assert!(guns::flashes().is_empty(), "another game");
        crate::fanfix::extra_set(old);
    }

    /// The other guns, and the shotgun with the switch off, fire one bullet with one roll.
    #[test]
    fn one_bullet() {
        for (on, item) in [(false, 8u8), (false, 9), (true, 1), (true, 10)] {
            let (_g, old) = roles(on);
            let mut s = Scene::new(item, 90, 11, &HITS);
            s.fire();
            // 6 draws given: 2 heights and 1 roll at Fire gun, 1 height and 1 wear roll at Launch
            assert_eq!((s.sim.draws.len(), guns::is_volley(ME)), (1, false), "item {item} on {on}");
            assert_eq!((s.fly(), s.count(op::TAKE_DAMAGE)), (1, 1), "item {item} on {on}");
            crate::fanfix::extra_set(old);
        }
    }

    /// The target dies from the 2nd pellet: the others go through and fly on; the attack ends with the last one.
    #[test]
    fn dead_target_lets_pellets_by() {
        let (_g, old) = roles(true);
        let mut s = Scene::new(8, 20, 11, &HITS);
        s.fire();
        s.fly();
        assert_eq!((s.count(op::TAKE_DAMAGE), s.health(), s.number()), (2, 0, "-20".into()));
        assert_eq!((s.count(op::SHOT_ALERT), s.w.busy), (1, 0));
        crate::fanfix::extra_set(old);
    }

    /// A miss flies past the target inside the cone, also straight through him (angle 0); a soldier behind can be hit.
    #[test]
    fn a_miss_stays_in_the_cone() {
        let (_g, old) = roles(true);
        // pellet 1 misses at -4, 2 at 0 and 3 at +4 degrees; pellet 4 hits
        let mut s = Scene::new(8, 90, 11, &[0, 0, 99, 0, 99, 40, 99, 80, 9]);
        s.w.combat = 0;
        s.run(|a| a.fire_gun(TO as i32));
        let first = (s.run(|a| (a.rd16(0xDE) as i32, a.rd16(0xE0) as i32)), s.sol[0x1BC]);
        let rest = guns::volley_take(ME, 8).1;
        let (x0, y0) = ((FROM % 56 * 16 + 7) as f64, (FROM / 56 * 14 + 9) as f64);
        let deg = |x: f64, y: f64| (y - y0).atan2(x - x0).to_degrees();
        let all: Vec<f64> = std::iter::once(deg(first.0 .0 as f64, first.0 .1 as f64)).chain(rest.iter().map(|a| deg(a.x as f64, a.y as f64))).collect();
        for (a, want) in all.iter().zip([-4.0, 0.0, 4.0, 0.0]) {
            assert!((a - want).abs() < 0.2, "{all:?}");
        }
        assert_eq!((first.1, rest.iter().map(|a| a.hit).collect::<Vec<_>>()), (0, vec![false, false, true]));
        // the shot itself, with a soldier 3 tiles behind the target on the line of pellet 2
        let mut s = Scene::new(8, 90, 11, &[0, 0, 99, 0, 99, 40, 99, 80, 9]);
        let behind = TO + 3;
        s._bufs[0][behind * 8 + 5] = 42;
        s.sol[42 * 0x200 + 0x183] = 50;
        s.fire();
        s.fly();
        let who: Vec<i32> = s.sim.ops.iter().filter(|o| o.0 == op::TAKE_DAMAGE).map(|o| o.1[0]).collect();
        assert_eq!(who, vec![FOE as i32, 42], "one pellet in the target, one in the soldier behind");
        crate::fanfix::extra_set(old);
    }

    /// Issue #124: a shot that hits nobody leaves the map. The last pellet hands the attack to the frame (active slot); a
    /// plain bullet ends it itself (op 39 Fire now), as the original does.
    #[test]
    fn pellets_off_the_map_end_the_attack() {
        for on in [true, false] {
            let (_g, old) = roles(on);
            let mut s = Scene::new(8, 90, 11, &HITS);
            s._bufs[0][TO * 8 + 5] = 0x7F; // the target left his tile
            s.fire();
            s.w.active_slot = NO_SLOT;
            assert_eq!(s.fly(), if on { 4 } else { 1 }, "on {on}: in flight");
            assert_eq!(s.count(op::TAKE_DAMAGE), 0, "on {on}");
            let want = if on { (ME as u8, 0) } else { (NO_SLOT, 1) };
            assert_eq!((s.w.active_slot, s.count(op::FIRE)), want, "on {on}: active slot, Fire now calls");
            crate::fanfix::extra_set(old);
        }
    }

    /// 20 pixels and less: every pellet hits at once, a missed roll too, with one alert.
    #[test]
    fn point_blank() {
        let (_g, old) = roles(true);
        let mut s = Scene::new(8, 90, 11, &[0, 0, 99, 99, 99, 99]);
        s.sol[FOE * 0x200 + 0x116..FOE * 0x200 + 0x118].copy_from_slice(&((FROM % 56 * 16 + 5 + 16) as u16).to_le_bytes());
        s.fire();
        assert_eq!((s.sol[0x1BF], s.count(op::TAKE_DAMAGE), s.count(op::SHOT_ALERT), s.w.busy), (0, 4, 1, 0));
        crate::fanfix::extra_set(old);
    }

    /// A jam keeps the pellets in the gun: nothing flies, and the next gun of the soldier fires one bullet.
    #[test]
    fn jam_drops_the_pellets() {
        let (_g, old) = roles(true);
        let mut s = Scene::new(8, 90, 11, &HITS);
        s.run(|a| a.fire_gun(TO as i32));
        s.sol[1] = -5i8 as u8;
        s.run(|a| a.launch());
        assert_eq!((s.sol[0x1BF], s.w.busy, guns::is_volley(ME)), (0, 0, true));
        (s.sol[0], s.sol[1]) = (1, 5);
        s.run(|a| a.launch());
        assert_eq!((s.sol[0x1BF], guns::is_volley(ME), guns::others(ME)), (3, false, 0));
        crate::fanfix::extra_set(old);
    }

    // ---- Burst (Insert #16242 part 4) ----
    fn burst_scene(mark: u8, rounds: u8, draws: &[i32]) -> Scene {
        let mut s = Scene::new(guns::BERETTA, 90, 11, draws);
        (s.sol[1], s.sol[8], s.w.busy) = (rounds, mark, 2);
        s
    }
    impl Scene {
        /// Frames of 15 ms until the attack ends (the frame asks Fire now); the time of each shot sound, and the most
        /// bullets in flight at once.
        fn burst(&mut self) -> (Vec<i32>, usize) {
            let (mut at, mut most) = (vec![0], 0);
            self.sim.ops.retain(|o| o.0 != op::SFX);
            for ms in (0..9000).step_by(15) {
                self.run(|a| {
                    guns::queue_tick(ME, 15);
                    a.burst_next();
                });
                if self.sol[0x1BF] == 3 {
                    most = most.max(1 + guns::others(ME) - guns::queued(ME));
                    self.run(|a| {
                        a.wr32(0xCC, 0);
                        a.projectile_step();
                    });
                }
                (at.len()..=self.count(op::SFX)).for_each(|_| at.push(ms + 15));
                if self.w.active_slot == ME as u8 {
                    self.run(|a| a.fire_now());
                    if self.w.active_slot == NO_SLOT {
                        return (at, most);
                    }
                }
            }
            panic!("the burst does not end");
        }
        fn rolls(&self) -> usize {
            self.sim.draws.len()
        }
    }
    fn burst_only() -> (std::sync::MutexGuard<'static, ()>, u64) {
        let (g, old) = roles(false);
        crate::fanfix::extra_set(1 << (guns::BURST - 1));
        (g, old)
    }

    /// The chance of each bullet: the Uzi loses 1 per tile for each next bullet (the FN FAL 5 at once, then 2 per tile); only the first has the +10 of the same
    /// tile; never below 1.
    #[test]
    fn burst_chance_falls_with_the_distance() {
        assert_eq!(guns::burst_chances(guns::GUNS[0].burst.as_ref().unwrap(), 80, false, 3), [80, 77, 74]);
        assert_eq!(guns::burst_chances(guns::GUNS[1].burst.as_ref().unwrap(), 80, true, 3), [75, 59, 53]);
        assert_eq!(guns::burst_chances(guns::GUNS[0].burst.as_ref().unwrap(), 80, true, 3), [80, 67, 64]);
        assert_eq!(guns::burst_chances(guns::GUNS[0].burst.as_ref().unwrap(), 30, false, 10), [30, 20, 10]);
        assert_eq!(guns::burst_chances(guns::GUNS[0].burst.as_ref().unwrap(), 3, true, 1), [3, 1, 1]);
    }

    /// Insert #16326 part 10 b: a shot that cannot hit (chance 0) stays so for all three bullets; a chance of 1 stays 1.
    #[test]
    fn a_burst_with_no_chance_has_none() {
        let b = guns::GUNS[0].burst.as_ref().unwrap();
        for same in [false, true] {
            assert_eq!(guns::burst_chances(b, 0, same, 5), [0, 0, 0]);
            assert_eq!(guns::burst_chances(b, 1, same, 5), [1, 1, 1]);
        }
    }

    /// Mod ammo_types (Insert #16361 part 2): a burst carries the type in the gun to each hit (the 8th argument of op
    /// TAKE_DAMAGE) and to the damage of the bullet; a normal round and the switch off have the 6 arguments of 1.13b, with
    /// the same random draws.
    #[test]
    fn a_shot_has_the_type_in_the_gun() {
        let (_g, old) = burst_only();
        let on = 1u64 << (crate::ammo::AMMO_TYPES - 1);
        let mut draws = vec![];
        for (mask, b9, want) in [(on, 211u8, 11u8), (on, 212, 12), (on, 0, 0), (on, 11, 0), (0, 211, 0)] {
            crate::fanfix::extra_set(1 << (guns::BURST - 1) | mask);
            let mut s = burst_scene(guns::BURST_MARK, 6, &[0, 0, 44, 36, 28]);
            s.sol[9] = b9;
            s.fire();
            s.burst();
            let hits: Vec<_> = s.sim.ops.iter().filter(|o| o.0 == op::TAKE_DAMAGE).map(|o| o.1.clone()).collect();
            assert_eq!(hits.len(), 3, "byte {b9}");
            for a in hits {
                assert_eq!(a[6..], if want == 0 { vec![] } else { vec![1, want as i32] }, "byte {b9}");
            }
            draws.push(s.rolls());
            // The bullet itself: base damage 40, half of its range, the draw in the middle.
            s._bufs[1][3 * 6 + 5] = 40;
            s._bufs[2][3 * 12 + 11] = 12;
            s.sol[8] = 0;
            s.run(|a| a.launch());
            (s.sol[0x1FC], s.sol[0xC8], s.sol[0xC9]) = (0, 90, 0);
            s.sim.draws = vec![0x19].into();
            let d = s.run(|a| a.bullet_damage());
            assert_eq!(d, match want { 11 => 26, 12 => 38, _ => 30 }, "byte {b9}");
        }
        assert!(draws.iter().all(|&d| d == draws[0]));
        guns::round_set(39, 11);
        guns::round_set(40, 11);
        assert_eq!((guns::round(39), guns::round(40), guns::round(99)), (11, 0, 0), "an enemy has normal rounds");
        guns::volleys_clear();
        assert_eq!(guns::round(39), 0);
        crate::fanfix::extra_set(old);
    }

    /// 8 tiles, chance 50: 50, 42 and 34. One burst = 3 rounds, 3 sounds 150 ms apart, 2 jam rolls here (the script of the
    /// shot has the first one), 1 alert, 1 AP cost, 1 busy count, and the sum over the target. Aim clicks do not count.
    #[test]
    fn burst_fires_three_bullets() {
        let (_g, old) = burst_only();
        for (last, hits, left) in [(33, 3, 0), (34, 2, 0)] {
            // 2 draws for the height, then each roll is the draw + 1; a miss draws its angle.
            let mut s = burst_scene(guns::BURST_MARK, 6, &[0, 0, 49, 41, last]);
            s.sol[0x1FD] = 4;
            s.fire();
            assert_eq!((s.rolls(), s.sol[1], guns::queued(ME), s.w.busy), (left, 5, 2, 3));
            let chance = s.sim.ops.iter().find(|o| o.0 == op::CHANCE_TO_HIT).unwrap().1[2];
            let spent = s.sim.ops.iter().find(|o| o.0 == op::SPEND_AP).unwrap().1[1];
            assert_eq!((chance, spent), (0, 0), "no aim clicks");
            let (at, most) = s.burst();
            assert_eq!(at, vec![0, 150, 300], "shot sounds");
            assert!(most >= 1);
            assert_eq!((s.count(op::TAKE_DAMAGE), s.health(), s.number()), (hits, 90 - 11 * hits as u8, format!("-{}", 11 * hits)));
            assert_eq!((s.sol[1], s.count(op::GUN_JAM), s.count(op::SHOT_ALERT), s.w.busy), (3, 2, 1, 2));
            assert_eq!((s.sol[0x1BF], guns::queued(ME), guns::others(ME)), (0, 0, 0));
        }
        crate::fanfix::extra_set(old);
    }

    /// A slow bullet still flies when the next one leaves the gun: both fly, and each one hits.
    #[test]
    fn burst_bullets_fly_together() {
        let (_g, old) = burst_only();
        let mut s = burst_scene(guns::BURST_MARK, 3, &[0, 0, 0, 0, 0]);
        s._bufs[1][guns::BERETTA as usize * 6 + 4] = 2;
        s.fire();
        let (_, most) = s.burst();
        assert_eq!((most, s.count(op::TAKE_DAMAGE), s.sol[1]), (3, 3, 0));
        assert_eq!((s.count(op::SHOT_ALERT), s.w.busy), (1, 2));
        crate::fanfix::extra_set(old);
    }

    /// Next to the target each bullet has its own roll too (2026-12-14): a hit lands at once, a miss flies past the
    /// target, and the gaps stay. One alert for the burst.
    #[test]
    fn burst_at_the_next_tile() {
        let (_g, old) = burst_only();
        for (rolls, at_once, hits) in [
            ([0, 0, 0], 1, 3),
            ([0, 99, 99], 1, 1),
            ([99, 0, 99], 0, 1),
            ([99, 99, 0], 0, 1),
            ([99, 99, 99], 0, 0),
        ] {
            // The draws come in order: 2 of the jam roll, then each roll, and after a miss its angle (50 = straight on).
            let mut draws = vec![0, 0];
            for r in rolls {
                draws.push(r);
                if r == 99 {
                    draws.push(50);
                }
            }
            let mut s = burst_scene(guns::BURST_MARK, 3, &draws);
            s.run(|a| {
                let near = FROM as i32 + 1;
                unsafe {
                    (*(*a.w).tiles.add(TO * 8 + 5), *(*a.w).tiles.add(near as usize * 8 + 5)) = (0x7F, FOE as u8);
                }
                unsafe { ((*a.w).soldiers.add(FOE * 0x200 + 0x116) as *mut u16).write_unaligned((near % 56 * 16 + 5) as u16) };
                a.fire_gun(near);
                a.launch();
            });
            assert_eq!((s.count(op::TAKE_DAMAGE), guns::queued(ME), s.sol[1]), (at_once, 2, 2), "{rolls:?}");
            assert_eq!(s.burst().0, vec![0, 150, 300], "{rolls:?}");
            let end = (s.count(op::TAKE_DAMAGE), s.count(op::SHOT_ALERT), s.w.busy, s.sol[1]);
            assert_eq!(end, (hits, 1, 2, 0), "{rolls:?}");
        }
        crate::fanfix::extra_set(old);
    }

    /// A jam before bullet 2 or 3 stops the burst: the rounds stay in the gun, the target still gets its alert, the attack
    /// ends. The same for a shooter who goes down and for a gun that leaves the hand.
    #[test]
    fn a_stopped_burst_ends_the_attack() {
        let (_g, old) = burst_only();
        // (the event log's record: the bullets that stayed in the gun, once)
        crate::trace::set_rolls(true);
        let held = || -> Vec<u8> {
            crate::trace::take_rolls().iter().filter_map(|r| match *r { crate::trace::Roll::Held { by: 0, n, .. } => Some(n), _ => None }).collect()
        };
        for (speed, jam, want) in [(6u8, 0usize, (1usize, 5u8)), (6, 1, (2, 4)), (40, 0, (1, 5)), (40, 1, (2, 4)), (2, 0, (1, 5)), (2, 1, (2, 4))] {
            let mut s = burst_scene(guns::BURST_MARK, 6, &[0, 0, 0, 0, 0]);
            s._bufs[1][guns::BERETTA as usize * 6 + 4] = speed;
            s.sim.jam = Some(jam);
            held();
            s.fire();
            let (at, _) = s.burst();
            let case = format!("speed {speed}, jam {jam}");
            assert_eq!((at.len(), s.count(op::TAKE_DAMAGE), s.sol[1]), (want.0, want.0, want.1.wrapping_neg()), "{case}");
            assert_eq!((s.count(op::SHOT_ALERT), s.w.busy, s.sol[0x1BF], guns::queued(ME)), (1, 2, 0, 0), "{case}");
            assert_eq!(held(), [2 - jam as u8], "{case}");
        }
        for (at, v) in [(0x183usize, 14u8), (0x182, 0), (0x138, 0), (0, 4), (8, 0), (1, 0)] {
            let mut s = burst_scene(guns::BURST_MARK, 6, &[0, 0, 0, 0, 0]);
            s.sol[0x183] = 60;
            s.fire();
            s.sol[at] = v;
            assert_eq!(s.burst().0.len(), 1, "byte {at:#x}");
            assert_eq!((s.count(op::SHOT_ALERT), s.w.busy, guns::queued(ME)), (1, 2, 0), "byte {at:#x}");
            assert_eq!(held(), [2], "byte {at:#x}");
        }
        crate::trace::set_rolls(false);
        crate::fanfix::extra_set(old);
    }

    /// Insert #16297 part 1: every gun of the table has its own numbers in each rule: range and damage of the AI, AP of a
    /// shot, AP with the gun down, damage of a bullet, hit chance, AP of a burst. A marked entry over tables with other
    /// numbers = a retail entry over tables with the numbers of the gun. With the switches off the mark means nothing.
    #[test]
    fn every_gun_has_its_numbers() {
        let (_g, old) = roles(false);
        let all = [guns::GUN_ROLES, guns::BURST, guns::MORE_GUNS].iter().fold(0u64, |m, &x| m | 1 << (x - 1));
        // `n` = damage, range, speed, extra AP in the tables
        let get = |on: bool, item: u8, b8: u8, n: [u8; 4]| {
            crate::fanfix::extra_set(if on { all } else { 0 });
            let mut s = Scene::new(item, 60, 10, &[0; 8]);
            for k in 0..256 {
                (s._bufs[1][k * 6 + 2], s._bufs[1][k * 6 + 3], s._bufs[1][k * 6 + 5]) = (n[3], n[2], n[0]);
            }
            for k in 0..15 {
                (s._bufs[2][k * 12 + 2], s._bufs[2][k * 12 + 11]) = (super::super::KIND_GUN, n[1]);
            }
            (s.sol[1], s.sol[2], s.sol[8], s.sol[0x191], s.sol[0x184], s.sol[0x18A]) = (15, 100, b8, 80, 60, 80);
            s.run(|a| {
                a.wr8(0x1F5, item);
                guns::shot_set(ME, a.hand_row(ME));
                a.wr16(0xC8, 60);
                let hit = a.chance_to_hit(TO as i32, 0);
                ([a.gun_range(ME), a.expected_damage(FOE, 100), a.shot_ap(TO as i32), a.action_ap(TO as i32, 0), a.bullet_damage()], hit)
            })
        };
        let other = [60, 26, 3, 9];
        for g in &guns::GUNS {
            let m = guns::mark_of(g.id, false);
            let name = format!("{} (base {})", g.name, g.base);
            let want = get(true, g.base, 0, [g.damage, g.range, g.speed, g.extra_ap]);
            let retail = get(true, g.base, 0, other);
            assert!((0..5).all(|k| want.0[k] != retail.0[k]), "{name}: a blind test {want:?} {retail:?}");
            for mark in [m, m + 2] {
                let got = get(true, g.base, mark, other);
                assert_eq!(got.0, want.0, "{name}: numbers");
                assert!(want.1 > 1 && want.1 + g.aim < 99, "{name}: the chance has room");
                assert_eq!(got.1, want.1 + g.aim, "{name}: hit chance");
                assert_eq!(get(false, g.base, mark, other), retail, "{name}: switches off");
            }
            if let Some(b) = &g.burst {
                assert_eq!(get(true, g.base, m + 1, other).0[2], want.0[2] + b.ap, "{name}: AP of a burst");
            }
        }
        crate::fanfix::extra_set(old);
    }

    /// Insert #17281 part 1: a pellet of an enemy (slots 40 to 47) has the damage from before Insert #17130, for the bullet and
    /// for what the AI expects. Mercs, natives and guards have the number of the gun, also with the gun of an enemy. Other
    /// guns are the same for all. With `gun_roles` off the table counts for everyone.
    #[test]
    fn enemy_pellets_are_weaker() {
        let (_g, old) = roles(false);
        let all = [guns::GUN_ROLES, guns::MORE_GUNS, guns::ATTACHMENTS].iter().fold(0u64, |m, &x| m | 1 << (x - 1));
        let (sawed, ithaca) = (guns::mark_of(7, false), guns::mark_of(10, true));
        for (item, b8, merc, enemy) in [
            (8u8, 0u8, 24i32, 16i32),
            (8, ithaca, 24, 16),
            (9, 0, 22, 14),
            (12, 0, 24, 16),
            (8, sawed, 28, 18),
            (10, 0, 42, 42),
            (10, guns::mark_of(8, false), 46, 46),
        ] {
            for (on, slot) in [(true, 0usize), (true, 7), (true, 39), (true, 40), (true, 47), (false, 0), (false, 40)] {
                crate::fanfix::extra_set(if on { all } else { 0 });
                let mut s = Scene::new(item, 60, 10, &[]);
                for r in &guns::ROLES {
                    s._bufs[1][r.item as usize * 6 + 5] = if on { r.damage } else { 77 };
                    s._bufs[2][r.item as usize * 12 + 11] = 20;
                }
                s.sol[8] = b8;
                if slot != ME {
                    s.sol.copy_within(0..0x200, slot * 0x200);
                }
                let h = Ja1Host { ctx: &mut *s.sim as *mut Sim as *mut c_void, random: Some(rnd), call: Some(call), host_ops: !0 };
                let a = Ai::new(&mut *s.w, &h, slot as i32).unwrap();
                let want = if !on { 77 } else if slot >= 40 { enemy } else { merc };
                let case = format!("item {item}, byte {b8}, slot {slot}, on {on}");
                // At distance 0 with chance 100: 125 % of the number; no armour.
                for o in [0x116, 0x118] {
                    a.wr16(o, a.rd16_of(FOE, o));
                }
                assert_eq!(a.expected_damage(FOE, 100), want * 125 / 100, "{case}: expected");
                guns::shot_set(slot, a.hand_row(slot));
                a.wr8(0x1F5, item);
                a.wr16(0xC8, 0);
                a.wr8(0x1FC, 0);
                // the middle roll adds 0, so the damage is the number
                assert_eq!(a.bullet_damage(), want, "{case}: bullet");
            }
        }
        crate::fanfix::extra_set(old);
    }

    /// Insert #17130 part 1: a burst of the FN FAL uses 3 rounds and 4 AP more than a shot; with fewer than 3 rounds it is a
    /// plain shot with the plain AP.
    #[test]
    fn the_fn_fal_fires_a_burst() {
        let (_g, old) = roles(false);
        crate::fanfix::extra_set([guns::GUN_ROLES, guns::MORE_GUNS].iter().fold(0u64, |m, &x| m | 1 << (x - 1)));
        let ap = |b8: u8, rounds: u8| {
            let mut s = Scene::new(10, 60, 10, &[0; 8]);
            (s.sol[1], s.sol[8]) = (rounds, b8);
            s.run(|a| a.shot_ap(TO as i32))
        };
        assert_eq!((guns::mode_flip(10, 0x96), guns::mode_flip(10, 0x97), guns::mode_flip(10, 0x98)), (Some(0x97), Some(0x96), Some(0x99)));
        assert_eq!((ap(0x97, 20), ap(0x99, 20), ap(0x97, 2)), (ap(0x96, 20) + 4, ap(0x96, 20) + 4, ap(0x96, 20)));
        for (b8, left) in [(0x97, 17), (0x96, 19)] {
            let mut s = Scene::new(10, 90, 11, &[0; 12]);
            (s.sol[1], s.sol[8], s.w.busy) = (20, b8, 2);
            s.fire();
            s.burst();
            assert_eq!((s.sol[1], s.sol[8]), (left, b8));
        }
        crate::fanfix::extra_set(old);
    }

    /// Each of the 5 guns with a burst fires 3 bullets with its own chances and spread; the Sawed-off 4 pellets. A gun with no
    /// burst has one roll.
    #[test]
    fn every_gun_fires_its_own_way() {
        let (_g, old) = roles(false);
        crate::fanfix::extra_set([guns::GUN_ROLES, guns::BURST, guns::MORE_GUNS].iter().fold(0u64, |m, &x| m | 1 << (x - 1)));
        for g in &guns::GUNS {
            let mut s = Scene::new(g.base, 90, 11, &[0; 12]);
            (s.sol[1], s.sol[8], s.w.busy) = (6, guns::mark_of(g.id, false) + g.burst.is_some() as u8, 2);
            s.run(|a| a.fire_gun(TO as i32));
            s.run(|a| a.launch());
            let n = if g.burst.is_some() { 3 } else { g.pellets.map_or(1, |p| p.0 as usize) };
            assert_eq!(1 + guns::others(ME), n, "{}: bullets", g.name);
            assert_eq!(guns::queued(ME), if g.burst.is_some() { 2 } else { 0 }, "{}: burst", g.name);
            if let Some(b) = &g.burst {
                let got = s.run(|a| (a.burst_chances(TO as i32 + 1, 80), a.call(op::TILE_DIST, &[TO as i32 + 1, a.rd16(0x114) as i32]) as i32));
                assert!(got.1 > 0);
                assert_eq!(got.0, guns::burst_chances(b, 80, false, got.1), "{}: chances", g.name);
            }
            // Every draw at its top: each bullet misses at the edge of the cone.
            if let Some(deg) = g.burst.as_ref().map(|b| b.spread).or(g.pellets.map(|p| p.1)) {
                guns::volleys_clear();
                let mut s = Scene::new(g.base, 60, 11, &[9999; 40]);
                (s.sol[1], s.sol[8], s.w.busy) = (6, guns::mark_of(g.id, false) + g.burst.is_some() as u8, 2);
                let at = |s: &Scene, o: usize| i16::from_le_bytes([s.sol[o], s.sol[o + 1]]) as f64;
                let foe = |s: &Scene, o: usize| at(s, FOE * 0x200 + o);
                let (x0, y0) = (at(&s, 0x116) + 2.0, at(&s, 0x118) + 4.0);
                let line = (foe(&s, 0x118) + 4.0 - y0).atan2(foe(&s, 0x116) + 2.0 - x0);
                s.run(|a| a.fire_gun(TO as i32));
                let turn = ((at(&s, 0xE0) - y0).atan2(at(&s, 0xDE) - x0) - line).to_degrees();
                assert!((turn - deg as f64 / 2.0).abs() < 0.3, "{}: {turn} of {deg} degrees", g.name);
            }
            // Condition 0 and the worst roll: the gun jams, but not a revolver.
            let mut s = Scene::new(g.base, 60, 11, &[0, 99, 99, 99, 99]);
            (s.sol[1], s.sol[2], s.sol[8]) = (6, 0, guns::mark_of(g.id, false));
            s.run(|a| a.gun_jam());
            assert_eq!(s.sol[1] as i8 > 0, g.never_jams, "{}: jam", g.name);
        }
        crate::fanfix::extra_set(old);
        guns::volleys_clear();
    }

    /// Single mode, fewer than 3 rounds, another gun and the switch off: one bullet, one roll, the AP of a shot. A
    /// burst costs 2 AP more. Key B changes only an Uzi.
    #[test]
    fn burst_needs_the_mode_and_the_rounds() {
        let (_g, old) = burst_only();
        let mut ap = vec![];
        for (on, item, rounds, mark, want) in [
            (true, 3u8, 3u8, guns::BURST_MARK, true),
            (true, 3, 2, guns::BURST_MARK, false),
            (true, 3, 250, guns::BURST_MARK, false),
            (true, 3, 15, guns::UZI_MARK, false),
            (true, 3, 15, 0, false),
            (true, 11, 15, guns::BURST_MARK, false),
            (false, 3, 15, guns::BURST_MARK, false),
        ] {
            crate::fanfix::extra_set(if on { 1 << (guns::BURST - 1) } else { 0 });
            let case = format!("on {on}, item {item}, rounds {rounds}, mark {mark}");
            let mut s = burst_scene(mark, rounds, &[0, 0, 0, 0, 0]);
            s.sol[0] = item;
            (0..256).for_each(|k| s._bufs[1][k * 6 + 3] = 9);
            (s.sol[0x191], s.sol[0x184], s.sol[0x18A]) = (80, 60, 80);
            ap.push(s.run(|a| a.shot_ap(TO as i32)));
            s.run(|a| a.fire_gun(TO as i32));
            assert_eq!(s.rolls(), if want { 0 } else { 2 }, "{case}: rolls");
            if rounds < 100 {
                s.run(|a| a.launch());
                assert_eq!((guns::queued(ME), guns::is_volley(ME)), (if want { 2 } else { 0 }, want), "{case}");
            }
            let flip = match (on && item == 3, mark) {
                (true, guns::BURST_MARK) => Some(guns::UZI_MARK),
                (true, guns::UZI_MARK) => Some(guns::BURST_MARK),
                _ => None,
            };
            assert_eq!(guns::mode_flip(item, mark), flip, "{case}: key B");
        }
        assert!(ap[0] == ap[1] + 2 && ap[1..].iter().all(|&a| a == ap[1]), "{ap:?}");
        crate::fanfix::extra_set(old);
    }

    // ---- Enemy burst (Insert #16242 part 4, slice 3) ----
    const EN: usize = 43;
    /// Soldier `slot` with an Uzi in single mode, `tiles` tiles from slot 1, in the enemies' turn of day 10.
    struct Foe {
        s: Scene,
        slot: usize,
        at: usize,
    }
    impl Foe {
        fn new(slot: usize, tiles: usize) -> Foe {
            let mut s = burst_scene(guns::UZI_MARK, 15, &[]);
            let at = TO - tiles;
            s.sol.copy_within(0..0x200, slot * 0x200);
            s._bufs[0][FROM * 8 + 5] = 0x7F;
            s._bufs[0][at * 8 + 5] = slot as u8;
            let r = &mut s.sol[slot * 0x200..];
            r[0x114..0x116].copy_from_slice(&(at as u16).to_le_bytes());
            r[0x116..0x118].copy_from_slice(&((at % 56 * 16 + 5) as u16).to_le_bytes());
            (r[0x1A5], r[0x1FD], r[0x191], r[0x184], r[0x18A]) = (20, 4, 80, 60, 80);
            (s.w.day, s.w.combat, s.w.interrupt_turn, s.w.selected) = (10, 1, 1, slot as u8);
            guns::burst_done_clear();
            Foe { s, slot, at }
        }
        fn ai<T>(&mut self, f: impl FnOnce(&Ai) -> T) -> T {
            let h = Ja1Host { ctx: &mut *self.s.sim as *mut Sim as *mut c_void, random: Some(rnd), call: Some(call), host_ops: !0 };
            f(&Ai::new(&mut *self.s.w, &h, self.slot as i32).unwrap())
        }
        /// Fire at slot 1 -> (bullets that wait in the gun, AP spent). The scene's Shot AP is 0.
        fn fire(&mut self) -> (usize, i32) {
            self.s.sim.ops.clear();
            self.ai(|a| {
                a.fire_gun(TO as i32);
                a.launch();
            });
            (guns::queued(self.slot), self.s.sim.ops.iter().find(|o| o.0 == op::SPEND_AP).unwrap().1[1])
        }
        fn byte(&mut self, o: usize, v: u8) {
            self.s.sol[self.slot * 0x200 + o] = v;
        }
    }

    /// An enemy with an Uzi bursts at 5 tiles or less on every day, in the enemies' turn, with 3 rounds and 2 AP to
    /// spare: 2 AP more, the aim clicks of the AI fall away. In every other case one aimed shot, also when the gun holds
    /// the mark of a player's burst mode; a guard never bursts.
    #[test]
    fn enemy_bursts_close_and_late() {
        let (_g, old) = burst_only();
        let (burst, single) = ((2, 2), (0, 4));
        type Change = fn(&mut Foe);
        let cases: [(&str, usize, usize, Change, (usize, i32)); 14] = [
            ("5 tiles", EN, 5, |_| {}, burst),
            ("1 tile", EN, 1, |_| {}, burst),
            ("slot 40", 40, 5, |_| {}, burst),
            ("slot 47", 47, 5, |_| {}, burst),
            ("player's mark", EN, 5, |f| f.byte(8, guns::BURST_MARK), burst),
            ("6 tiles", EN, 6, |_| {}, single),
            ("6 tiles, player's mark", EN, 6, |f| f.byte(8, guns::BURST_MARK), single),
            ("mercs' turn", EN, 5, |f| f.s.w.interrupt_turn = 0, single),
            ("no combat", EN, 5, |f| f.s.w.combat = 0, single),
            ("2 rounds", EN, 5, |f| f.byte(1, 2), single),
            ("1 AP", EN, 5, |f| f.byte(0x1A5, 1), single),
            ("a Beretta", EN, 5, |f| f.byte(8, 0), single),
            ("no one there", EN, 5, |f| f.s._bufs[0][TO * 8 + 5] = 0x7F, single),
            ("a guard", 20, 5, |f| f.byte(8, guns::BURST_MARK), single),
        ];
        for (name, slot, tiles, change, want) in cases {
            let mut f = Foe::new(slot, tiles);
            change(&mut f);
            assert_eq!(f.fire(), want, "{name} (from {})", f.at);
        }
        crate::fanfix::extra_set(0);
        assert_eq!(Foe::new(EN, 5).fire(), single, "switch off");
        crate::fanfix::extra_set(old);
    }

    /// One burst per enemy and turn. The next enemies' turn gives it back, and another game too. An enemy who won an
    /// interrupt against a merc has none until then; a contest while an enemy has the turn changes nothing.
    #[test]
    fn enemy_bursts_once_per_turn() {
        let (_g, old) = burst_only();
        let mut f = Foe::new(EN, 4);
        assert_eq!((f.fire().0, f.fire().0), (2, 0), "the second shot of the turn");
        assert!(!guns::burst_done(EN - 1), "another enemy");
        guns::burst_done_clear();
        assert_eq!(f.fire().0, 2, "the next turn");
        guns::volleys_clear();
        assert_eq!(f.fire().0, 2, "another game");
        guns::burst_done_clear();
        f.ai(|a| a.no_burst_in_interrupt());
        assert_eq!(f.fire().0, 2, "an enemy has the turn");
        guns::burst_done_clear();
        f.s.w.selected = 3;
        f.ai(|a| a.no_burst_in_interrupt());
        assert_eq!(f.fire().0, 0, "after an interrupt");
        // The places that set and clear it: both ways to win an interrupt, and Enemies' turn.
        let turn = |f: &mut Foe| {
            let h = Ja1Host { ctx: &mut *f.s.sim as *mut Sim as *mut c_void, random: Some(rnd), call: Some(call), host_ops: !0 };
            crate::ai::turns::ja1_enemies_turn(&mut *f.s.w, &h);
        };
        turn(&mut f);
        assert!(!guns::burst_done(EN), "Enemies' turn");
        (f.s.w.selected, f.s.w.itq_len) = (3, 0);
        assert_eq!(f.ai(|a| a.enemy_contest(1)), 1);
        assert!(guns::burst_done(EN), "a won contest");
        turn(&mut f);
        f.byte(0x1E8, 4);
        (f.s.w.selected, f.s.w.itq_len) = (3, 0);
        f.ai(|a| a.noise_interrupt());
        assert!(guns::burst_done(EN), "a heard noise");
        guns::burst_done_clear();
        crate::fanfix::extra_set(old);
    }

    impl Scene {
        fn put(&mut self, words: &[(usize, i32)]) {
            for &(o, v) in words {
                self.sol[o..o + 2].copy_from_slice(&(v as u16).to_le_bytes());
            }
        }
    }

    /// The end point of a pellet that misses: 400 pixels away on the longer axis, turned by the drawn angle around the
    /// start point. 20 pixels and less: the end point stays. A roll equal to the chance hits.
    #[test]
    fn a_miss_flies_past_at_the_drawn_angle() {
        let (_g, old) = roles(true);
        // Start (167, 289); (draws, end, want) at chance 50 and spread 10 (-5.0 .. 5.0 degrees).
        for (draws, end, want) in [
            (&[49][..], (267, 339), (267, 339, true, 0)),
            (&[40], (267, 339), (267, 339, true, 9)),
            (&[50, 50], (267, 339), (567, 489, false, 0)),
            (&[99, 100], (267, 339), (548, 523, false, 0)),
            (&[99, 0], (267, 339), (583, 453, false, 0)),
            (&[99, 100], (147, 339), (-27, 674, false, 0)),
            (&[99, 100], (187, 289), (187, 289, false, 0)),
            (&[99, 50], (188, 289), (567, 289, false, 0)),
        ] {
            let mut s = Scene::new(8, 90, 11, draws);
            s.put(&[(0xDE, end.0), (0xE0, end.1)]);
            s.run(|a| a.fire_pellets(TO as i32, &[50], 10, false));
            let g = |o: usize| i16::from_le_bytes([s.sol[o], s.sol[o + 1]]) as i32;
            assert_eq!((g(0xDE), g(0xE0), s.sol[0x1BC] != 0, s.sol[0x1FC]), want, "draws {draws:?}, end {end:?}");
        }
        crate::fanfix::extra_set(old);
    }

    /// Each other pellet gets the height step for its own distance (the longer axis); the record keeps the first pellet.
    #[test]
    fn each_pellet_has_its_own_height_step() {
        let (_g, old) = roles(true);
        let mut s = Scene::new(8, 90, 11, &[]);
        s.put(&[(0xE4, 500), (0xE6, 300), (0xE2, 9000), (0xDE, 1), (0xE0, 2)]);
        let aim = |x, y| Aim { x, y, hit: true, margin: 0 };
        let (steps, want) = s.run(|a| {
            a.launch_pellets(&[aim(600, 310), aim(510, 100), aim(460, 290)], false);
            // 0xE8 is byte 22 of a pellet: 2 + 8 bytes stand before 0xDC.
            let steps: Vec<i32> = guns::air_take(ME).iter().map(|p| i16::from_le_bytes([p[22], p[23]]) as i32).collect();
            let want: Vec<i32> = [100, 200, 40].iter().map(|n| (1 + 8000 / n) / 2).collect();
            (steps, want)
        });
        assert_eq!(steps, want);
        assert_eq!((s.sol[0xDE], s.sol[0xE0]), (1, 2));
        crate::fanfix::extra_set(old);
    }

    /// Insert #16342 part 2: the aim posture, the fire pose (far and at point-blank) and the gun tip of the light follow the
    /// pose of the gun in the hand: handguns 0x1A, 0x1C, 0x2D, long guns 0x1E, 0x20, 0x20.
    #[test]
    fn long_guns_pose_as_long_guns() {
        let (_g, old) = roles(true);
        crate::fanfix::extra_set(crate::fanfix::extra_mask() | 1 << (guns::MORE_GUNS - 1) | 1 << (guns::BURST - 1));
        let (pistol, long) = ([0x1A, 0x1C, 0x2D], [0x1E, 0x20, 0x20]);
        let anims = vec![1u8; 256 * 8];
        for (item, b8, want, tip) in [
            (1, 0, pistol, 0),
            (1, 0x66, pistol, 0),     // the Snub of old saves = a .38
            (10, guns::mark_of(12, false), long, 1),     // FN FAL
            (1, guns::mark_of(3, false), pistol, 0),     // Python
            (guns::BERETTA, guns::UZI_MARK, pistol, 0),
            (1, guns::mark_of(1, false), long, 1),       // Sharps
            (1, guns::mark_of(2, false), long, 1),       // Winchester 66
            (2, guns::mark_of(4, false), long, 1),       // Thompson
            (guns::BERETTA, guns::mark_of(6, false) + 1, long, 1), // MP5 set to burst
            (11, guns::mark_of(9, false), long, 1),      // Steyr AUG
            (10, 0, long, 1),
        ] {
            let pose = |s: &Scene| s.sim.ops.iter().filter(|o| o.0 == op::SET_ANIM).map(|o| o.1[1]).collect::<Vec<_>>();
            let scene = |anim: i32, target: usize| {
                let mut s = Scene::new(item, 90, 11, &[]);
                s.w.anim_table = anims.as_ptr();
                s.put(&[(0x1E8, anim), (0xDC, target as i32)]);
                (s.sol[8], s.sol[0x1BE], s.sol[0x1A1]) = (b8, 2, 3);
                s
            };
            for (anim, posed) in [(0, false), (want[0], true), (want[0] + 1, true), (pistol[0] + long[0] - want[0], false)] {
                let mut s = scene(anim, TO);
                s.run(|a| a.aim_posture(TO as i32));
                assert_eq!(pose(&s), if posed { vec![] } else { vec![want[0]] }, "item {item}, mark {b8}, from pose {anim:#x}");
            }
            for (target, code) in [(TO, want[1]), (FROM + 1, want[2])] {
                let mut s = scene(want[0] + 1, target);
                s.run(|a| a.attack_go());
                assert_eq!(pose(&s), [code], "item {item}, mark {b8}, target {target}");
            }
            // The chance preview tires him for the turn (10) only when he is in the aim posture of this gun already.
            for (anim, turn) in [(want[0] + 1, true), (pistol[0] + long[0] - want[0], false)] {
                let mut s = scene(anim, TO);
                s.put(&[(0x10C, 1000)]);
                s.sol[0x1A2] = 0;
                let was = s.sol[0x10C..0x10E].to_vec();
                s.run(|a| a.preview_shot_tire(TO as i32));
                assert_eq!(s.sol[0x10C..0x10E] != was[..], turn, "item {item}, mark {b8}, preview from pose {anim:#x}");
            }
            let mut s = scene(want[1], TO);
            guns::volleys_clear();
            s.run(|a| a.muzzle_light(false));
            let g = |o: usize| i16::from_le_bytes([s.sol[o], s.sol[o + 1]]) as i32;
            let t = guns::TIPS[tip][2];
            assert_eq!(guns::flashes()[0].at, (g(0x116) + t.0, g(0x118) + t.1), "item {item}, mark {b8}");
        }
        guns::volleys_clear();
        crate::fanfix::extra_set(old);
    }

    /// The light stands at the gun tip; `off` leads from the line of the bullet (shot_range + 1 pixels along it, lifted by
    /// its height) to the tip. A facing with no tip: on the line.
    #[test]
    fn the_light_and_the_line_of_the_bullet() {
        let (_g, old) = roles(true);
        let ranges = [0u8, 0, 0, 9, 0, 0, 0, 0, 0];
        // (end point, facing, shown point of the bullet)
        for (end, face, line) in [((180, 160), 3u8, (110, 178)), ((60, 280), 3, (95, 193)), ((180, 160), 0, (101, 187))] {
            let mut s = Scene::new(8, 90, 11, &[]);
            s.w.shot_range = ranges.as_ptr();
            s.put(&[(0xE4, 100), (0xE6, 200), (0xDE, end.0), (0xE0, end.1), (0xF2, 5000), (0xE8, 200)]);
            s.sol[0x1A1] = face;
            guns::volleys_clear();
            s.run(|a| a.muzzle_light(true));
            let at = if face == 3 { (165 + 5, 285 - 10) } else { line };
            let (f, m) = (guns::flashes(), guns::muzzle(ME).unwrap());
            assert_eq!((f[0].at, f[0].dir), (at, (end.0 - 100, end.1 - 200)));
            assert_eq!(m.off, (at.0 - line.0, at.1 - line.1), "end {end:?}, facing {face}");
        }
        guns::volleys_clear();
        crate::fanfix::extra_set(old);
    }

    /// Slots 0..7 are the player's: the burst mode of a gun means nothing in slot 8. An interrupt against slot 8 is none
    /// against a merc.
    #[test]
    fn mercs_are_slots_0_to_7() {
        let (_g, old) = roles(false);
        crate::fanfix::extra_set(1 << (guns::BURST - 1));
        let mut s = Scene::new(guns::BERETTA, 90, 11, &[]);
        for k in [7, 8, FOE] {
            (s.sol[k * 0x200], s.sol[k * 0x200 + 1], s.sol[k * 0x200 + 8]) = (guns::BERETTA, 6, guns::BURST_MARK);
        }
        let h = Ja1Host { ctx: &mut *s.sim as *mut Sim as *mut c_void, random: Some(rnd), call: Some(call), host_ops: !0 };
        assert!(Ai::new(&mut *s.w, &h, 7).unwrap().burst_mode());
        assert!(!Ai::new(&mut *s.w, &h, 8).unwrap().burst_mode());
        for (who, done) in [(8u8, false), (7, true)] {
            guns::burst_done_clear();
            s.w.selected = who;
            Ai::new(&mut *s.w, &h, FOE as i32).unwrap().no_burst_in_interrupt();
            assert_eq!(guns::burst_done(FOE), done, "selected {who}");
        }
        guns::volleys_clear();
        crate::fanfix::extra_set(old);
    }

    /// The picture: each pellet that hits has its own number, in its own lane, at the place of the hit. They end on the
    /// clock, a free lane is used again, and one bullet has none.
    #[test]
    fn a_number_for_each_hit() {
        let (_g, old) = roles(true);
        let mut s = Scene::new(8, 90, 11, &[0, 0, 9, 99, 9, 9, 9]);
        s.fire();
        s.fly();
        let at = (TO as i32 % 56 * 16 + 5, TO as i32 / 56 * 14 + 5);
        let got: Vec<_> = guns::hit_numbers().iter().map(|n| (n.to, n.damage, n.sum, n.at, n.lane, n.age)).collect();
        assert_eq!(got, [(FOE, 11, 11, at, 0, 0), (FOE, 11, 22, at, 1, 0), (FOE, 11, 33, at, 2, 0)]);
        assert_eq!(s.number(), "-33", "the game state keeps the sum");
        guns::flash_tick(guns::NUMBER_MS - 10);
        guns::number_add(FOE, 5, 38, at);
        guns::number_add(42, 6, 6, at);
        assert_eq!(guns::hit_numbers().iter().map(|n| n.lane).collect::<Vec<_>>(), [0, 1, 2, 3, 0]);
        guns::flash_tick(10);
        assert_eq!(guns::hit_numbers().iter().map(|n| n.damage).collect::<Vec<_>>(), [5, 6]);
        guns::number_add(FOE, 7, 45, at);
        assert_eq!(guns::hit_numbers()[2].lane, 0);
        guns::volleys_clear();
        assert!(guns::hit_numbers().is_empty(), "another game");
        let mut s = Scene::new(1, 90, 11, &HITS); // a plain bullet
        s.fire();
        s.fly();
        assert!(s.count(op::TAKE_DAMAGE) == 1 && guns::hit_numbers().is_empty());
        crate::fanfix::extra_set(old);
    }

    /// No damage writes no number.
    #[test]
    fn no_damage_no_number() {
        let (_g, old) = roles(true);
        let mut s = Scene::new(8, 90, 11, &[]);
        s.run(|a| a.pellet_text(FOE));
        assert_eq!(s.number(), "");
        assert!(guns::hit_numbers().is_empty());
        crate::fanfix::extra_set(old);
    }

    /// The event log: the first bullet of a shot is a `Hit` roll, each other one a `Pellet` roll, with its own chance.
    #[test]
    fn the_first_roll_is_the_hit_roll() {
        use crate::trace::Roll::{self, Hit, Pellet};
        let (_g, old) = roles(true);
        crate::trace::set_rolls(true);
        let mut s = Scene::new(8, 90, 11, &[9, 70, 40, 19]);
        s.run(|a| a.fire_pellets(TO as i32, &[41, 42, 43], 8, false));
        // (another test may record too: only the three chances of this one)
        let mine = |r: &Roll| matches!(r, Hit { chance: 41..=43, .. } | Pellet { chance: 41..=43, .. });
        let got: Vec<Roll> = crate::trace::take_rolls().into_iter().filter(mine).collect();
        crate::trace::set_rolls(false);
        let by = ME as u8;
        assert_eq!(got, [Hit { by, chance: 41, roll: 10, id: 0 }, Pellet { by, chance: 42, roll: 71, id: 0 }, Pellet { by, chance: 43, roll: 20, id: 0 }]);
        crate::fanfix::extra_set(old);
    }

    /// The next bullet of a burst at a target above or below: up to 20 pixels it hits at once, farther it flies.
    #[test]
    fn the_next_bullet_is_near_on_the_vertical_axis_too() {
        let (_g, old) = burst_only();
        for (dy, flies) in [(14, false), (-14, false), (20, false), (-20, false), (21, true), (-21, true), (40, true)] {
            let mut s = burst_scene(guns::BURST_MARK, 6, &[0, 0, 0, 0, 0]);
            s.fire();
            let (x, y) = s.run(|a| (a.rd16(0xE4), a.rd16(0xE6)));
            // the first bullet is gone; the second one waits with its end point dy pixels down
            s.run(|a| {
                let mut p = guns::queue_pop(ME).unwrap();
                a.put(&p);
                a.wr16(0xDE, x);
                a.wr16(0xE0, (y as i32 + dy) as u16);
                a.wr16(0xE4, x);
                a.wr16(0xE6, y);
                p = a.snap();
                a.wr8(0x1BF, 0);
                guns::queue_set(ME, vec![p]);
                guns::queue_tick(ME, 1000);
                a.burst_next();
            });
            assert_eq!((s.sol[0x1BF] == 3, guns::queued(ME)), (flies, 0), "{dy} pixels");
        }
        crate::fanfix::extra_set(old);
    }

    /// A bullet of a burst that misses draws an angle, also near the target; at distance 0 there is none to draw.
    #[test]
    fn a_miss_at_distance_0_draws_no_angle() {
        let (_g, old) = burst_only();
        for (dx, left) in [(0, 2), (1, 1), (20, 1)] {
            let mut s = burst_scene(guns::BURST_MARK, 6, &[99, 0, 0]);
            s.run(|a| {
                a.wr16(0xDE, a.rd16(0x116) + 2 + dx);
                a.wr16(0xE0, a.rd16(0x118) + 4);
                a.fire_pellets(TO as i32, &[50], 8, true);
            });
            assert_eq!(s.rolls(), left, "{dx} pixels");
        }
        guns::volleys_clear();
        crate::fanfix::extra_set(old);
    }

    /// The pellets of a shotgun at a target straight above or below: near it they all hit at once, farther away they fly.
    #[test]
    fn pellets_are_near_on_the_vertical_axis_too() {
        let (_g, old) = roles(true);
        for (dy, flies) in [(14, false), (-14, false), (42, true), (-42, true)] {
            let mut s = Scene::new(8, 90, 11, &[0; 6]);
            let (x, y) = (FROM % 56 * 16 + 5, (FROM / 56 * 14 + 5) as i32 + dy);
            s.sol[FOE * 0x200 + 0x116..FOE * 0x200 + 0x118].copy_from_slice(&(x as u16).to_le_bytes());
            s.sol[FOE * 0x200 + 0x118..FOE * 0x200 + 0x11A].copy_from_slice(&(y as u16).to_le_bytes());
            s.fire();
            let now = (s.sol[0x1BF] == 3, s.count(op::TAKE_DAMAGE), s.w.busy);
            assert_eq!(now, if flies { (true, 0, 1) } else { (false, 4, 0) }, "{dy} pixels");
        }
        guns::volleys_clear();
        crate::fanfix::extra_set(old);
    }

    /// The sound of a shot: the Uzi has its own; another gun of ours and a Beretta have the sound of their item.
    #[test]
    fn only_the_uzi_has_the_uzi_sound() {
        let (_g, old) = roles(false);
        crate::fanfix::extra_set([guns::GUN_ROLES, guns::BURST, guns::MORE_GUNS].iter().fold(0, |m, k| m | 1 << (k - 1)));
        let sounds: Vec<u8> = (0..34).map(|k| if k % 2 == 0 { 0x20 + k / 2 } else { 60 + k / 2 }).collect();
        let smg = guns::GUNS.iter().position(|g| g.name == "MP5").unwrap() as u8 + guns::UZI_TYPE;
        assert_eq!(guns::row(smg).unwrap().base, 3);
        for (row, want) in [(guns::shown(3, guns::UZI_MARK), (guns::UZI_SFX, guns::UZI_VOLUME)), (smg, (0x23, 63)), (3, (0x23, 63))] {
            let mut s = Scene::new(3, 90, 11, &[]);
            s.w.shot_sound = sounds.as_ptr();
            guns::shot_set(ME, row);
            s.run(|a| a.shot_sound(3));
            let got: Vec<(i32, i32)> = s.sim.ops.iter().filter(|x| x.0 == op::SFX).map(|x| (x.1[0], x.1[2])).collect();
            assert_eq!(got, [want], "row {row}");
        }
        guns::volleys_clear();
        crate::fanfix::extra_set(old);
    }

    /// `fixed_perks`: a relentless merc locks on the soldier he shoots at; a shot at an empty tile ends the lock. Another
    /// merc, an enemy and the game without the mod leave the lock as it is.
    #[test]
    fn a_shot_sets_the_relentless_lock() {
        let (_g, old) = roles(false);
        let perks = crate::perks::merc_perks_on();
        crate::perks::merc_perks_set(false);
        let before = crate::ai::perk_target(ME);
        for (on, me, attitude, tile5, want) in [
            (true, ME, 3, FOE as u8, Some(FOE)),
            (true, ME, 3, FOE as u8 | 0x80, Some(FOE)),
            (true, ME, 3, 0x2F, Some(0x2F)),
            (true, ME, 3, 0x7F, None),
            (true, ME, 2, FOE as u8, Some(9)),
            (true, 40, 3, FOE as u8, Some(9)),
            (false, ME, 3, FOE as u8, Some(9)),
        ] {
            crate::fanfix::extra_set(if on { 1 << 9 } else { 0 });
            crate::ai::perk_target_set(ME, Some(9));
            let mut s = Scene::new(3, 90, 11, &[]);
            s.sol.copy_within(0..0x200, 40 * 0x200);
            s.sol[me * 0x200 + 0x19C] = attitude;
            s._bufs[0][TO * 8 + 5] = tile5;
            let h = Ja1Host { ctx: &mut *s.sim as *mut Sim as *mut c_void, random: Some(rnd), call: Some(call), host_ops: !0 };
            Ai::new(&mut *s.w, &h, me as i32).unwrap().fire_gun(TO as i32);
            assert_eq!(crate::ai::perk_target(ME), want, "on {on}, slot {me}, attitude {attitude}, tile byte {tile5:#x}");
        }
        crate::ai::perk_target_set(ME, before);
        crate::perks::merc_perks_set(perks);
        crate::fanfix::extra_set(old);
    }

    /// Insert #17220: Speck's Steady Hands (profile 35, personality 4, level 3 over start level 1 = Rank III): every gun
    /// + HANDS_HIT to hit, a long gun shot (guns::pose) HANDS_AP less and at least 1, a burst once. A knife, a throw,
    /// Rank II, another trait, a slot past the team and the mod off: no change.
    #[test]
    fn steady_hands_shots() {
        use crate::perks;
        let (_g, old) = roles(false);
        crate::fanfix::extra_set([guns::GUN_ROLES, guns::BURST, guns::MORE_GUNS].iter().fold(0u64, |m, &x| m | 1 << (x - 1)));
        // [AP of a shot, chance to hit, throw chance, blow chance]; who = (profile, personality, start level)
        let get = |on: bool, me: usize, who: (u8, u8, u8), gun: (u8, u8), class: u8, speed: u8| {
            let mut edt = vec![0u8; 64 * 0x5A];
            edt[who.0 as usize * 0x5A + 0x44] = who.2;
            perks::start_levels_set(&edt);
            perks::merc_perks_set(on);
            let mut s = Scene::new(gun.0, 60, 10, &[0; 8]);
            (0..256).for_each(|k| (s._bufs[1][k * 6], s._bufs[1][k * 6 + 3]) = (class, speed));
            (0..15).for_each(|k| (s._bufs[2][k * 12 + 2], s._bufs[2][k * 12 + 11]) = (super::super::KIND_GUN, 26));
            (s.sol[1], s.sol[8], s.sol[0x191], s.sol[0x184], s.sol[0x18A]) = (15, gun.1, 60, 60, 80);
            (s.sol[0x179], s.sol[0x19C], s.sol[0x192]) = (who.0, who.1, 3);
            (0x18B..0x191).for_each(|o| (s.sol[o], s.sol[FOE * 0x200 + o]) = (20, 20));
            s.sol[0xD0..0xD2].copy_from_slice(&(TO as u16).to_le_bytes());
            if me != ME {
                s.sol.copy_within(0..0x200, me * 0x200);
            }
            let h = Ja1Host { ctx: &mut *s.sim as *mut Sim as *mut c_void, random: Some(rnd), call: Some(call), host_ops: !0 };
            let a = Ai::new(&mut *s.w, &h, me as i32).unwrap();
            let r = [a.shot_ap(TO as i32), a.chance_to_hit(TO as i32, 0), a.throw_chance(TO as i32, 1), a.melee_hit_chance(FOE, 1)];
            perks::merc_perks_set(false);
            perks::start_levels_set(&[]);
            r
        };
        let speck = (35u8, 4u8, 1u8);
        let m = |id: u8| guns::mark_of(id, false);
        let marked = |name: &str| guns::GUNS.iter().find(|g| g.name.contains(name)).map(|g| (g.base, m(g.id))).unwrap();
        let guns_ = [((3u8, 0u8), 0), ((7, 0), 0), ((8, 0), 1), ((0x0E, 0), 1), (marked("Sharps"), 1), (marked("Winchester"), 1),
                     (marked("Thompson"), 1), (marked("MP5"), 1), (marked("Sawed"), 0)];
        for (gun, cut) in guns_ {
            let (off, on) = (get(false, ME, speck, gun, 0, 3), get(true, ME, speck, gun, 0, 3));
            assert!(off[0] > 2 && off[1] > 1 && off[1] + perks::HANDS_HIT < 99, "{gun:?}: no room {off:?}");
            assert_eq!(on, [off[0] - cut, off[1] + 10, off[2], off[3]], "{gun:?}");
            // Rank II or another trait: as with the mod off
            for who in [(35, 4, 2), (35, 2, 1)] {
                assert_eq!(get(true, ME, who, gun, 0, 3), get(false, ME, who, gun, 0, 3), "{gun:?} {who:?}");
            }
        }
        // The burst pays the cut once.
        let mp5 = marked("MP5");
        let burst = guns::mode_flip(mp5.0, mp5.1).unwrap();
        let (one, three) = (get(true, ME, speck, mp5, 0, 3), get(true, ME, speck, (mp5.0, burst), 0, 3));
        assert_eq!(three[0] - one[0], get(false, ME, speck, (mp5.0, burst), 0, 3)[0] - get(false, ME, speck, mp5, 0, 3)[0]);
        assert!(three[0] > one[0]);
        // A cost of 1 stays 1. A knife, a hand item that is no weapon and an enemy's slot: no change.
        assert_eq!((get(false, ME, speck, (8, 0), 0, 255)[0], get(true, ME, speck, (8, 0), 0, 255)[0]), (1, 1));
        for (me, gun, class) in [(ME, (0x0F, 0), 4), (ME, (8, 0), 4), (ME, (0x5D, 0), 0), (8, (8, 0), 0), (40, (8, 0), 0)] {
            let off = get(false, me, speck, gun, class, 3);
            assert_eq!(get(true, me, speck, gun, class, 3), off, "slot {me}, {gun:?}, class {class}");
            assert!(gun.0 != 0x5D || off[2] + perks::HANDS_HIT < 99, "throw: no room {off:?}");
            assert!(gun.0 != 0x0F || (off[3] > 0 && off[3] + perks::HANDS_HIT < 99), "blow: no room {off:?}");
        }
        crate::fanfix::extra_set(old);
    }

    /// Inserts #17197 and #15515 in the real Fire gun and Chance to hit: a kid's shot is marked for his siblings (a team
    /// slot only), the rivalry adds to his chance, and an enemy's chance at Needle is EVIL_EYE_HIT less (joke traits).
    #[test]
    fn traits_reach_the_shot() {
        use crate::perks::{self, GARY, LARRY, NEEDLE};
        let (_g, old) = roles(false);
        perks::merc_perks_set(true);
        for (me, want) in [(ME, true), (7, true), (8, false), (40, false)] {
            perks::kids_fired_clear();
            let mut s = Scene::new(3, 90, 11, &[]);
            s.sol[0x179] = GARY;
            s.sol.copy_within(0..0x200, me * 0x200);
            let h = Ja1Host { ctx: &mut *s.sim as *mut Sim as *mut c_void, random: Some(rnd), call: Some(call), host_ops: !0 };
            Ai::new(&mut *s.w, &h, me as i32).unwrap().fire_gun(TO as i32);
            assert_eq!(perks::kid_has_fired(GARY), want, "slot {me}");
        }
        perks::kids_fired_clear();
        // The chance of `me`; `kills` = Larry's lead, `target` = the profile of a merc in slot 1 on the target tile.
        let at = |item: u8, me: usize, kills: u8, target: Option<u8>| {
            let mut s = Scene::new(item, 60, 10, &[0; 8]);
            (0..256).for_each(|k| s._bufs[1][k * 6 + 3] = 3);
            (0..15).for_each(|k| (s._bufs[2][k * 12 + 2], s._bufs[2][k * 12 + 11]) = (super::super::KIND_GUN, 26));
            (s.sol[1], s.sol[0x191], s.sol[0x184], s.sol[0x18A], s.sol[0x179]) = (15, 60, 60, 80, GARY);
            (s.sol[0x200 + 0x182], s.sol[0x200 + 0x183]) = (1, 50);
            (s.sol[0x200 + 0x179], s.sol[0x200 + 0x1D9]) = (LARRY, kills);
            if let Some(p) = target {
                s.sol[0x200 + 0x179] = p;
                s._bufs[0][TO * 8 + 5] = 1;
            }
            (0x18B..0x191).for_each(|o| s.sol[o] = 20);
            s._bufs[2][0x5D * 12 + 11] = 15;
            if me != ME {
                s.sol[0x191] = 99;
                s.sol.copy_within(0..0x200, me * 0x200);
            }
            let h = Ja1Host { ctx: &mut *s.sim as *mut Sim as *mut c_void, random: Some(rnd), call: Some(call), host_ops: !0 };
            let a = Ai::new(&mut *s.w, &h, me as i32).unwrap();
            if item == 3 { a.chance_to_hit(TO as i32, 0) } else { a.throw_chance(TO as i32, 1) }
        };
        let chance = |me: usize, kills: u8, target: Option<u8>| [3, 0x5D].map(|item| at(item, me, kills, target)); // (a gun, a throw)
        let (even, behind) = (chance(ME, 0, None), chance(ME, 3, None));
        perks::joke_traits_set(true);
        let (other, needle, nobody) = (chance(40, 0, Some(1)), chance(40, 0, Some(NEEDLE)), chance(40, 0, None));
        perks::joke_traits_set(false);
        perks::merc_perks_set(false);
        crate::fanfix::extra_set(old);
        for k in 0..2 {
            assert!(even[k] > 1 && even[k] + 10 < 99, "no room {even:?}");
            assert_eq!(behind[k], even[k] + 10, "Larry leads by 3 ({k})");
            assert!(other[k] > 1 + perks::EVIL_EYE_HIT && other[k] < 99, "no room {other:?}");
            assert_eq!((needle[k], nobody[k]), (other[k] - perks::EVIL_EYE_HIT, other[k]), "{k}");
        }
    }

    /// #143 part 4: a thrown item that comes down with no explosion ends its attack in the log. A bullet, an item with no
    /// known attack and a dud that goes off later write no end.
    #[test]
    fn a_throw_without_an_explosion_ends() {
        use crate::trace::{self, attack, Roll};
        let (_g, old) = roles(false);
        attack::clear();
        trace::set_rolls(true);
        let mut got = vec![];
        for (thrown, known, dud) in [(1, true, false), (0, true, false), (1, false, false), (1, true, true)] {
            let mut s = Scene::new(3, 90, 11, &[]);
            s.sol[0x1C9] = thrown;
            attack::clear();
            let id = if known { attack::throw(ME) } else { 0 };
            if dud {
                let _run = attack::run(id);
                attack::fuse(TO as i32 + 3, ME as i32);
            }
            trace::take_rolls();
            s.run(|a| a.projectile_impact(TO as i32 + 2, 0, 0, 0));
            let ends: Vec<u32> = trace::take_rolls().iter().filter_map(|r| match *r { Roll::ThrowEnd { id } => Some(id), _ => None }).collect();
            got.push(ends == [id] || ends.is_empty() && { assert_ne!((thrown, known, dud), (1, true, false)); false });
        }
        trace::set_rolls(false);
        attack::clear();
        crate::fanfix::extra_set(old);
        assert_eq!(got, [true, false, false, false]);
    }
}
