//! Red drums (Insert #16389 part 2; docs/spec/tactical_map.md "Red drum rules"). Port only: 1.13b has none. A red drum is
//! known by its record (sector + tile) while the tile still holds the drum object, so a brown drum keeps every 1.13b rule.
//! A bullet or a blast makes a drum wait; `frame` sets the waiting drums off one by one. The tile changes only when the
//! drum goes off: a save or a sector exit that forgets the queue leaves a whole drum. No drum in the table = 1.13b.
//! A gas drum (Insert #16591 part 2, #127) has the same triggers, but it goes off as a kind 4 gas grenade: a weak gas
//! cloud on its tile, no damage, and its gas sets off no drum. With 5 clouds in use it goes away with no cloud.
use super::search::{px, py};
use super::{blast, doors, explode, gates, turns, Ja1Host, Ja1World, REC, SLOTS};
use crate::trace::{roll, Roll};
use std::cell::RefCell;

/// The time between two drums of a chain, and from a blast to the first drum that it reaches (ms).
const CHAIN_MS: i32 = 250;
/// A bullet below this height stops at a drum, at most HALF pixels from the centre of its tile. (An aimed shot ends 5
/// pixels north or south of the centre for 6 of the 8 directions.)
const TOP: i32 = 3000;
const HALF: i32 = 5;
/// The explosion of a drum: the small one, reach 2.
const KIND: i32 = 2;
/// The explosion of a gas drum: the weak gas, as a gas grenade.
const GAS: i32 = 4;
/// What a drum leaves: the object that EXPLODE.DAT gives for it.
const RUBBLE: u8 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Drum {
    /// As `Ja1World::cur_sector`.
    pub sector: u8,
    pub tile: u16,
    pub base: u8,
    /// A gas drum (Insert #16591 part 2).
    pub gas: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Waiting {
    tile: i32,
    /// The soldier who started it (0x30 and up = nobody).
    by: u8,
    shot: bool,
    /// Its attack ID (fight log only).
    id: u32,
}

#[derive(Default)]
struct State {
    /// The drums of all sectors. The front-end sets them when it reads the game folder.
    drums: Vec<Drum>,
    queue: Vec<Waiting>,
    /// The time until the first drum of the queue may go off (ms).
    wait: i32,
    /// The drum that goes off now: its own explosion may change its tile.
    burning: Option<i32>,
    /// The drums that the running blast touched.
    touched: Vec<i32>,
    /// A turn change that came while a drum waited (its mode): it runs after the last drum.
    turn: Option<i32>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

fn with<T>(f: impl FnOnce(&mut State) -> T) -> T {
    STATE.with(|s| f(&mut s.borrow_mut()))
}

pub fn set_drums(drums: Vec<Drum>) {
    with(|s| *s = State { drums, ..State::default() });
}

/// Forget the waiting drums: another sector or another game starts.
pub(crate) fn clear() {
    with(|s| *s = State { drums: std::mem::take(&mut s.drums), ..State::default() });
}

/// Does a drum wait? Then the attack does not end and the turn does not pass.
pub fn waiting() -> bool {
    with(|s| !s.queue.is_empty())
}

/// The drum of tile t while the tile holds its object: Some(gas).
fn drum(w: *mut Ja1World, t: i32) -> Option<bool> {
    let sector = unsafe { (*w).cur_sector };
    let d = with(|s| s.drums.iter().find(|d| d.sector == sector && d.tile as i32 == t).copied());
    d.filter(|d| doors::tile_get(w, t, 1) == d.base).map(|d| d.gas)
}

fn red(w: *mut Ja1World, t: i32) -> bool {
    drum(w, t).is_some()
}

/// A bullet at pixel (x, y) over tile t, height h: Some(stopped) on a tile with a red drum.
pub(super) fn stops(w: *mut Ja1World, t: i32, x: i32, y: i32, h: i32) -> Option<bool> {
    red(w, t).then(|| h < TOP && (x - px(t)).abs().max((y - py(t)).abs()) <= HALF)
}

/// Only its own explosion changes the tile of a red drum.
pub(super) fn keeps_tile(w: *mut Ja1World, t: i32) -> bool {
    red(w, t) && with(|s| s.burning != Some(t))
}

/// A bullet of `slot` stopped on tile t. A red drum there goes off when no bullet flies any more.
pub(super) fn hit(w: *mut Ja1World, t: i32, slot: i32) {
    if red(w, t) {
        with(|s| add(s, Waiting { tile: t, by: slot as u8, shot: true, id: crate::trace::attack::now(slot as u8) }, 0));
    }
}

/// A drum waits once; `wait` counts only for the first drum of the queue.
fn add(s: &mut State, d: Waiting, wait: i32) {
    if s.queue.iter().any(|q| q.tile == d.tile) {
        return;
    }
    if s.queue.is_empty() {
        s.wait = s.wait.max(wait);
    }
    s.queue.push(d);
}

/// The blast that runs touches tile t.
pub(super) fn touch(w: *mut Ja1World, t: i32, kind: u32) {
    if matches!(kind, 2 | 3) && keeps_tile(w, t) {
        with(|s| s.touched.push(t));
    }
}

/// Run `blast` around tile c: the drums that it touches wait, the nearest first. `by` = who caused it.
pub(super) fn chain(c: i32, by: u8, blast: impl FnOnce()) {
    // (A death in a blast can run another blast inside it.)
    let outer = with(|s| std::mem::take(&mut s.touched));
    blast();
    with(|s| {
        let mut hit = std::mem::replace(&mut s.touched, outer);
        hit.sort_by_key(|&t| ((px(t) - px(c)).pow(2) + (py(t) - py(c)).pow(2), t));
        hit.into_iter().for_each(|tile| add(s, Waiting { tile, by, shot: false, id: crate::trace::attack::now(by) }, CHAIN_MS));
    });
}

pub(super) fn tick(step: i32) {
    with(|s| s.wait = (s.wait - step).max(0));
}

/// Keep a turn change for the time after the last drum: true when a drum waits.
pub(super) fn hold_turn(mode: i32) -> bool {
    with(|s| {
        if !s.queue.is_empty() {
            s.turn = Some(mode);
        }
        !s.queue.is_empty()
    })
}

/// Does a bullet or a thrown item fly, or does a round of a burst wait in the gun?
fn in_the_air(w: *mut Ja1World) -> bool {
    let p = unsafe { (*w).soldiers };
    !p.is_null() && (0..SLOTS).any(|s| {
        let b = |o: usize| unsafe { p.add(s * REC + o).read() };
        b(0x182) != 0 && b(0x138) != 0 && b(0x188) == 0 && b(0x1BF) == 3 || crate::guns::queued(s) > 0
    })
}

/// Each frame: the first drum of the queue goes off when its time came and nothing flies.
pub(super) fn frame(w: *mut Ja1World, h: *const Ja1Host) {
    if !waiting() || in_the_air(w) {
        return;
    }
    let next = with(|s| (s.wait <= 0).then(|| s.queue.remove(0)));
    if let Some((d, gas)) = next.and_then(|d| drum(w, d.tile).map(|g| (d, g))) {
        roll(Roll::Barrel { by: d.by, tile: d.tile, shot: d.shot });
        with(|s| (s.burning, s.wait) = (Some(d.tile), CHAIN_MS));
        let _run = crate::trace::attack::run(d.id);
        blast::explode(w, h, d.by, d.tile, if gas { GAS } else { KIND }, 1);
        // Now, not when the blast comes (effect_hit, some frames later): a drum that goes off cannot wait again.
        explode::explode_dat(w, h, d.tile, 0);
        if red(w, d.tile) {
            gates::put(w, d.tile as u16, RUBBLE);
        }
        with(|s| s.burning = None);
    }
}

/// Each frame, after the soldiers: the turn change that waited for the drums. The blast of the last drum can still reach
/// another one, so it waits for the end of that explosion too.
pub(super) fn turn_after(w: *mut Ja1World, h: *const Ja1Host) {
    if !waiting() && unsafe { (*w).anim_signal } == -1 {
        if let Some(mode) = with(|s| s.turn.take()) {
            turns::next_turn(w, h, mode);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{op, Ai, TILES};
    use super::*;
    use crate::{ai::update, fanfix, guns, trace};
    use std::os::raw::c_void;

    const RED: u8 = 0xEF;
    const SECTOR: u8 = 5;
    const ME: usize = 2;
    /// Row 20, column 20.
    const DRUM: i32 = 20 * 56 + 20;
    const FAR: i32 = DRUM - 8;
    /// The time of one `step`.
    const MS: i32 = 10;

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Ev {
        /// A bullet stopped on a tile.
        Puff(i32),
        /// An explosion (its kind) started on a tile.
        Boom(i32, i32),
        /// A soldier lost health; the second number = who caused the last explosion.
        Hurt(i32, i32),
    }

    struct Fake {
        seek: i32,
        /// Answers to Random(100), then 0 (a hit).
        rolls: Vec<i32>,
        world: *mut Ja1World,
        now: i32,
        log: Vec<(i32, Ev)>,
    }
    unsafe extern "C" fn random(ctx: *mut c_void, n: i32) -> i32 {
        let f = &mut *(ctx as *mut Fake);
        match n {
            100 if !f.rolls.is_empty() => f.rolls.remove(0),
            // The angle of a miss: the widest.
            101.. if n == guns::BURST_SPREAD as i32 * 10 + 1 => n - 1,
            _ => 0,
        }
    }
    unsafe extern "C" fn call(ctx: *mut c_void, o: i32, a: *const i32, n: i32, out: *mut u8, size: i32) -> u32 {
        let f = &mut *(ctx as *mut Fake);
        let a = if n > 0 { std::slice::from_raw_parts(a, n as usize) } else { &[] };
        match o {
            op::CHANCE_TO_HIT => return 50,
            op::SEEK => f.seek = a[0],
            // EXPLODE.DAT: the row of a drum changes it to 6 when the blast is on its own tile.
            op::READ if size >= 2 => {
                let hit = f.seek / 36 == RED as i32 && f.seek % 36 == 16;
                f.seek += 2;
                (out.write(if hit { 6 } else { 0xFF }), out.add(1).write(0));
            }
            op::PUFF if a[3] < 2 => f.log.push((f.now, Ev::Puff(a[0]))),
            op::PUFF => {
                f.log.push((f.now, Ev::Boom(a[0], a[5])));
                let fx = (*f.world).fx_anims as *mut u8;
                let k = (1..16).find(|k| *fx.add(k * 0x12) == 0).expect("a free effect");
                let r = fx.add(k * 0x12);
                (*r, *r.add(0xB), *r.add(0x10), *r.add(0x11)) = (a[4] as u8, a[5] as u8, 0, a[6] as u8);
                (r.add(9) as *mut u16).write_unaligned(a[0] as u16);
                return k as u32;
            }
            _ => {}
        }
        0
    }

    struct Env {
        w: Box<Ja1World>,
        fake: Box<Fake>,
        tiles: Vec<u8>,
        soldiers: Vec<u8>,
        fx: Vec<u8>,
        timed: Vec<u8>,
        clouds: Vec<u8>,
        _tables: Vec<Vec<u8>>,
        old: u64,
        _lock: std::sync::MutexGuard<'static, ()>,
    }
    impl Drop for Env {
        fn drop(&mut self) {
            set_drums(vec![]);
            guns::volleys_clear();
            fanfix::extra_set(self.old);
        }
    }
    impl Env {
        /// The shooter on tile `me`; a red drum on each of `drums`.
        fn new(me: i32, drums: &[i32]) -> Env {
            let lock = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            let old = fanfix::extra_mask();
            fanfix::extra_set(1 << (guns::BURST - 1) | 1 << (guns::GUN_ROLES - 1));
            guns::volleys_clear();
            let mut weapons = vec![0u8; 256 * 6];
            (0..256).for_each(|k| weapons[k * 6 + 4] = 6);
            let mut class = vec![9u8; 256];
            class[..8].fill(1);
            let mut steps = vec![0u8; 257 * 2];
            for (i, d) in [-56i16, -55, 1, 57, 56, 55, -1, -57].iter().enumerate() {
                steps[2 * i + 2..2 * i + 4].copy_from_slice(&d.to_le_bytes());
            }
            let tables = vec![weapons, vec![0; crate::perks::item_types_len()], vec![1; 256], class, steps, vec![0; TILES * 2]];
            let mut e = Env {
                w: Box::new(unsafe { std::mem::zeroed() }),
                fake: Box::new(Fake { seek: 0, rolls: vec![], world: std::ptr::null_mut(), now: 0, log: vec![] }),
                tiles: [1, 0, 0, 0, 0, 0x40, 0xFF, 0].repeat(TILES),
                soldiers: vec![0; SLOTS * REC],
                fx: vec![0; 16 * 0x12],
                timed: (0..65).collect(),
                clouds: [0x41, 0x0C, 0, 0, 0, 0].repeat(5),
                _tables: tables,
                old,
                _lock: lock,
            };
            (e.w.cur_sector, e.w.combat, e.w.selected, e.w.active_slot) = (SECTOR, 1, ME as u8, 0x40);
            (e.w.anim_signal, e.w.blaster, e.w.tick_step) = (-1, 0x40, MS as _);
            (e.w.tiles, e.w.soldiers, e.w.fx_anims) = (e.tiles.as_mut_ptr(), e.soldiers.as_mut_ptr(), e.fx.as_ptr());
            (e.w.timed_fx, e.w.gas_clouds) = (e.timed.as_mut_ptr(), e.clouds.as_mut_ptr());
            let t = &mut e._tables;
            (e.w.weapons, e.w.item_types, e.w.t0_class) = (t[0].as_ptr(), t[1].as_ptr(), t[2].as_ptr());
            (e.w.t1_class, e.w.dir_steps, e.w.move_codes) = (t[3].as_ptr(), t[4].as_ptr(), t[5].as_mut_ptr());
            e.fake.world = &mut *e.w;
            (0..SLOTS).for_each(|s| e.soldiers[s * REC + 0x17A] = s as u8);
            e.soldier(ME, me);
            e.gun(guns::BERETTA, 0);
            set_drums(drums.iter().map(|&t| Drum { sector: SECTOR, tile: t as u16, base: RED, gas: false }).collect());
            drums.iter().for_each(|&t| e.tiles[t as usize * 8 + 1] = RED);
            e
        }
        /// The drums of `tiles` let out gas.
        fn gas(&mut self, tiles: &[i32]) {
            with(|s| s.drums.iter_mut().filter(|d| tiles.contains(&(d.tile as i32))).for_each(|d| d.gas = true));
        }
        /// The tiles of the gas clouds.
        fn clouds(&self) -> Vec<i32> {
            let c = self.clouds.chunks(6).map(|c| u16::from_le_bytes([c[0], c[1]]) as i32);
            c.filter(|&t| t != 0xC41).collect()
        }
        /// The fatigue of soldier s (the stun of a gas raises it).
        fn tired(&self, s: usize) -> u16 {
            u16::from_le_bytes([self.soldiers[s * REC + 0x10C], self.soldiers[s * REC + 0x10D]])
        }
        fn kinds(&self) -> Vec<Ev> {
            self.fake.log.iter().map(|e| e.1).filter(|e| matches!(e, Ev::Boom(..))).collect()
        }
        fn soldier(&mut self, s: usize, t: i32) {
            self.tiles[t as usize * 8 + 5] = s as u8;
            let r = &mut self.soldiers[s * REC..];
            for (o, v) in [(0x114, t), (0x116, t % 56 * 16 + 5), (0x118, t / 56 * 14 + 5), (0xDC, 0xC41)] {
                r[o..o + 2].copy_from_slice(&(v as u16).to_le_bytes());
            }
            (r[0x182], r[0x183], r[0x138], r[0x1D8], r[0x1D9]) = (1, 90, 1, 0x40, 0x40);
            for o in [0xA8, 0xB0, 0xBC, 0xC0] {
                r[o..o + 4].copy_from_slice(&1_000_000i32.to_le_bytes());
            }
        }
        fn gun(&mut self, item: u8, mark: u8) {
            let r = &mut self.soldiers[ME * REC..];
            (r[0], r[1], r[2], r[8]) = (item, 6, 100, mark);
        }
        fn run<T>(&mut self, f: impl FnOnce(*mut Ja1World, *const Ja1Host) -> T) -> T {
            let ctx = &mut *self.fake as *mut Fake as *mut c_void;
            let host_ops = 1 << op::CHANCE_TO_HIT;
            f(&mut *self.w, &Ja1Host { ctx, random: Some(random), call: Some(call), host_ops })
        }
        fn ai<T>(&mut self, slot: usize, f: impl FnOnce(&Ai) -> T) -> T {
            self.run(|w, h| f(&Ai::new(w, h, slot as i32).unwrap()))
        }
        fn fire(&mut self, t: i32, rolls: &[i32]) {
            self.fire_by(ME, t, rolls);
        }
        fn fire_by(&mut self, slot: usize, t: i32, rolls: &[i32]) {
            self.fake.rolls = rolls.to_vec();
            self.ai(slot, |a| {
                let dir = a.call(op::DIRECTION, &[0, 0, (t % 56 - a.rd16(0x114) as i32 % 56) * 16, (t / 56 - a.rd16(0x114) as i32 / 56) * 14]);
                a.wr8(0x1A2, dir as u8);
                a.wr16(0xDC, t as u16);
                a.fire_gun(t);
            });
            self.fake.rolls.clear();
            self.ai(slot, |a| a.launch());
        }
        fn explode(&mut self, by: u8, t: i32, kind: i32) {
            self.run(|w, h| blast::explode(w, h, by, t, kind, 1));
        }
        /// One frame of 10 ms. The effect pictures count down one per frame, as the drawing does.
        fn step(&mut self) {
            let health = |e: &Env| -> Vec<u8> { (0..SLOTS).map(|s| e.soldiers[s * REC + 0x183]).collect() };
            let before = health(self);
            self.run(|w, h| {
                update::ja1_frame(w, h);
                update::ja1_tick(w, h);
                blast::effect_pass(w, h, 0x13);
            });
            for (s, _) in before.iter().zip(health(self)).enumerate().filter(|(_, (a, b))| *a != b) {
                self.fake.log.push((self.fake.now, Ev::Hurt(s as i32, self.w.blaster as i32)));
            }
            // No animation runs here: a soldier whom the blast hit is ready at once.
            (0..SLOTS).for_each(|s| self.soldiers[s * REC + 0x195] = 0);
            (0..16).for_each(|k| self.fx[k * 0x12] = self.fx[k * 0x12].saturating_sub(1));
            self.fake.now += MS;
        }
        fn until_waiting(&mut self) {
            (0..300).for_each(|_| if !waiting() { self.step() });
            assert!(waiting(), "no drum waits: {:?}", self.fake.log);
        }
        fn play(&mut self) {
            (0..300).for_each(|_| self.step());
            assert!(!waiting(), "a drum waits for ever");
        }
        fn booms(&self) -> Vec<i32> {
            self.fake.log.iter().filter_map(|e| if let Ev::Boom(t, 2) = e.1 { Some(t) } else { None }).collect()
        }
        fn times(&self, pick: impl Fn(Ev) -> bool) -> Vec<i32> {
            self.fake.log.iter().filter(|e| pick(e.1)).map(|e| e.0).collect()
        }
        fn boom_times(&self) -> Vec<i32> {
            self.times(|e| matches!(e, Ev::Boom(..)))
        }
        fn t1(&self, t: i32) -> u8 {
            self.tiles[8 * t as usize + 1]
        }
        fn hit_test(&mut self, d: (i32, i32), height: i32, chance: i32) -> i32 {
            self.ai(ME, |a| a.hit_test(height, px(DRUM) + d.0, py(DRUM) + d.1, 100, 1, 0, 0, DRUM, 0, 0, chance).0)
        }
    }

    #[test]
    fn an_aimed_shot_from_each_side_sets_it_off() {
        for d in [-56, -55, 1, 57, 56, 55, -1, -57] {
            for tiles in [1, 2, 5] {
                let mut e = Env::new(DRUM - d * tiles, &[DRUM]);
                e.fire(DRUM, &[]);
                e.play();
                let events: Vec<Ev> = e.fake.log.iter().map(|e| e.1).filter(|e| !matches!(e, Ev::Hurt(..))).collect();
                assert_eq!(events, [Ev::Puff(DRUM), Ev::Boom(DRUM, 2)], "direction {d}, {tiles} tiles");
                assert_eq!((e.t1(DRUM), e.w.active_slot), (RUBBLE, 0x40));
            }
        }
    }

    #[test]
    fn a_bullet_stops_below_3000_and_within_5_pixels() {
        let mut e = Env::new(FAR, &[DRUM]);
        for (d, height, want) in [((0, 0), 2999, 1), ((0, 0), 3000, 0), ((0, 0), 1, 1), ((5, 0), 2000, 1), ((-5, 5), 2000, 1),
                                  ((6, 0), 2000, 0), ((-6, 0), 2000, 0), ((0, 6), 2000, 0), ((0, -6), 2000, 0), ((0, -5), 2000, 1)] {
            assert_eq!(e.hit_test(d, height, 0), want, "{d:?} height {height}");
            assert_eq!(e.hit_test(d, height, 100), want, "line of fire: {d:?} height {height}");
        }
        assert_eq!(e.ai(ME, |a| a.line_of_fire(DRUM, 0)), 100, "the drum itself is a target");
        // A thrown item keeps the test of the brown drum; a line of fire after a throw does not.
        e.soldiers[ME * REC + 0x1C9] = 1;
        assert_eq!((e.hit_test((5, 0), 2000, 0), e.hit_test((2, 0), 2000, 0), e.hit_test((5, 0), 2000, 100)), (0, 1, 1));
        e.soldiers[ME * REC + 0x1C9] = 0;
        // The brown drum, and a red one that is gone.
        for (drums, object) in [(vec![], RED), (vec![Drum { sector: SECTOR + 1, tile: DRUM as u16, base: RED, gas: false }], RED),
                                (vec![Drum { sector: SECTOR, tile: DRUM as u16, base: RED, gas: false }], 0xE7)] {
            set_drums(drums);
            e.tiles[8 * DRUM as usize + 1] = object;
            assert_eq!((e.hit_test((5, 0), 2000, 0), e.hit_test((2, 0), 3000, 0)), (0, 1));
        }
    }

    #[test]
    fn a_brown_drum_never_explodes() {
        let mut e = Env::new(FAR, &[DRUM]);
        set_drums(vec![Drum { sector: SECTOR + 1, tile: DRUM as u16, base: RED, gas: false }]);
        e.fire(DRUM, &[]);
        e.play();
        e.explode(ME as u8, DRUM + 1, 2);
        e.play();
        assert_eq!((e.booms(), e.t1(DRUM)), (vec![DRUM + 1], RED));
        e.explode(ME as u8, DRUM, 2);
        e.play();
        assert_eq!((e.booms(), e.t1(DRUM)), (vec![DRUM + 1, DRUM], RUBBLE), "EXPLODE.DAT as in 1.13b");
    }

    #[test]
    fn a_rock_does_nothing_and_a_grenade_on_the_tile_does() {
        for (thrown, booms) in [(1u8, vec![]), (2, vec![DRUM, DRUM]), (3, vec![DRUM])] {
            let mut e = Env::new(FAR, &[DRUM]);
            let r = &mut e.soldiers[ME * REC..];
            (r[0x1C9], r[0x1E4], r[0x1F5]) = (thrown, 100, 28);
            e.ai(ME, |a| a.projectile_impact(DRUM, px(DRUM), py(DRUM), 1));
            e.play();
            assert_eq!((e.booms(), e.t1(DRUM)), (booms, if thrown == 1 { RED } else { RUBBLE }), "thrown kind {thrown}");
        }
    }

    /// Four drums in a line: each one goes off once, 250 ms apart, by the shooter; the attack and the turn wait for the last.
    #[test]
    fn a_chain_goes_off_in_order() {
        let drums = [DRUM, DRUM + 2, DRUM + 4, DRUM + 6];
        let mut e = Env::new(FAR, &drums);
        e.soldier(41, DRUM + 7);
        trace::set_rolls(true);
        trace::take_rolls();
        e.fire(DRUM, &[]);
        e.until_waiting();
        e.w.turn_moves = 1;
        e.run(|w, h| turns::next_turn(w, h, 1));
        while waiting() || !e.fx.iter().step_by(0x12).all(|&c| c == 0) {
            assert!(e.fake.now < 10_000, "the drums never go off");
            assert_eq!((e.w.active_slot, e.w.turn_moves), (ME as u8, 1), "the attack goes on at {} ms", e.fake.now);
            e.step();
        }
        e.play();
        assert_eq!((e.w.active_slot, e.w.turn_moves), (0x40, 0));
        assert_eq!(e.booms(), drums);
        let t = e.boom_times();
        let gaps: Vec<i32> = t.windows(2).map(|t| t[1] - t[0]).collect();
        assert!(gaps.iter().all(|g| (250..300).contains(g)), "{gaps:?}");
        assert!(drums.iter().all(|&t| e.t1(t) == RUBBLE));
        let all = trace::take_rolls();
        let rolls: Vec<_> = all.iter().copied().filter(|r| matches!(r, Roll::Barrel { .. })).collect();
        trace::set_rolls(false);
        // #143 part 4: the bullet, each drum of the chain and the wound of the last one are one attack.
        let shot = all.iter().find_map(|r| match *r { Roll::Fire { by: 2, id, .. } => Some(id), _ => None }).unwrap();
        let blasts: Vec<u32> = all.iter().filter_map(|r| match *r { Roll::Blast { by: 2, id, .. } => Some(id), _ => None }).collect();
        assert!(shot != 0 && blasts == [shot; 4], "{shot} {blasts:?}");
        assert!(all.iter().any(|r| matches!(*r, Roll::ThrowEnd { id } if id == shot)), "{all:?}");
        let want = drums.map(|tile| Roll::Barrel { by: ME as u8, tile, shot: tile == DRUM });
        assert_eq!(rolls, want);
        assert!(e.fake.log.iter().any(|l| l.1 == Ev::Hurt(41, ME as i32)), "the last drum hurts for the shooter: {:?}", e.fake.log);
    }

    /// A blast in the middle: the nearest drum first, then the others.
    #[test]
    fn the_nearest_drum_goes_first() {
        let mut e = Env::new(FAR, &[DRUM - 2, DRUM + 1, DRUM - 112]);
        e.explode(0x40, DRUM, 2);
        e.play();
        assert_eq!(e.booms(), [DRUM, DRUM + 1, DRUM - 112, DRUM - 2]);
    }

    #[test]
    fn a_blast_sets_off_the_drums_in_its_reach() {
        for d in [-56, -55, 1, 57, 56, 55, -1, -57] {
            for (kind, tiles, off) in [(2, 1, true), (2, 2, true), (2, 3, false), (3, 1, true), (3, 4, true), (3, 5, false)] {
                let mut e = Env::new(5, &[DRUM]);
                e.explode(0x40, DRUM - d * tiles, kind);
                e.play();
                assert_eq!(e.t1(DRUM), if off { RUBBLE } else { RED }, "direction {d}, kind {kind}, {tiles} tiles");
                assert_eq!(e.booms().contains(&DRUM), off);
                assert_eq!(e.w.active_slot, 0x40);
            }
        }
    }

    #[test]
    fn a_wall_protects_it_and_gas_does_nothing() {
        let mut e = Env::new(5, &[DRUM]);
        e._tables[3][0x30] = 7;
        (-5..=5).for_each(|r| e.tiles[8 * (DRUM - 1 + 56 * r) as usize + 1] = 0x30);
        for kind in [2, 3] {
            e.explode(0x40, DRUM - 2, kind);
            e.play();
            assert_eq!(e.t1(DRUM), RED, "a wall, kind {kind}");
        }
        let mut e = { drop(e); Env::new(5, &[DRUM]) };
        for kind in 4..10 {
            e.explode(0x40, DRUM - 1, kind);
            e.play();
            assert_eq!((e.t1(DRUM), e.booms().len()), (RED, 0), "gas, kind {kind}");
        }
    }

    #[test]
    fn one_stray_pellet_sets_it_off() {
        for k in 0..4 {
            let mut e = Env::new(FAR, &[DRUM]);
            e.gun(guns::SHOTGUN, 0);
            let mut rolls = [99; 4];
            rolls[k] = 0;
            // The angle of a miss is the widest to one side, so only pellet k comes to the drum.
            e.fire(DRUM, &rolls);
            e.play();
            assert_eq!(e.times(|e| e == Ev::Puff(DRUM)).len(), 1, "pellet {k}: {:?}", e.fake.log);
            assert_eq!((e.booms(), e.t1(DRUM)), (vec![DRUM], RUBBLE), "pellet {k}");
        }
        let mut e = Env::new(FAR, &[DRUM]);
        e.gun(guns::SHOTGUN, 0);
        e.fire(DRUM, &[0; 4]);
        e.play();
        assert_eq!((e.times(|e| e == Ev::Puff(DRUM)).len(), e.booms()), (4, vec![DRUM]), "four hits, one explosion");
    }

    /// Round 1, 2 or 3 of a burst: all rounds leave the gun and fly, then the drum goes off once. `tiles` 1 = the shooter
    /// stands beside it: he takes the damage after his burst.
    #[test]
    fn a_burst_ends_before_the_drum_goes_off() {
        for (tiles, rolls, hits) in [(8, [0, 99, 99], 1), (8, [99, 0, 99], 1), (8, [99, 99, 0], 1), (8, [0, 0, 0], 3), (1, [0, 0, 0], 3)] {
            let run = |red: bool| {
                let mut e = Env::new(DRUM - tiles, &[DRUM]);
                if !red {
                    set_drums(vec![]);
                }
                e.gun(guns::BERETTA, guns::BURST_MARK);
                e.fire(DRUM, &rolls);
                let mut last_round = 0;
                for _ in 0..300 {
                    let left = e.soldiers[ME * REC + 1];
                    e.step();
                    if e.soldiers[ME * REC + 1] != left || e.soldiers[ME * REC + 0x1BF] == 3 {
                        last_round = e.fake.now;
                    }
                }
                (e, last_round)
            };
            let (e, last_round) = run(true);
            let what = format!("{tiles} tiles, {rolls:?}: {:?}", e.fake.log);
            assert_eq!(e.soldiers[ME * REC + 1], 3, "three rounds fly: {what}");
            assert_eq!((e.times(|e| e == Ev::Puff(DRUM)).len(), e.booms(), e.t1(DRUM)), (hits, vec![DRUM], RUBBLE), "{what}");
            let boom = e.boom_times()[0];
            assert!(boom + MS >= last_round && last_round >= 300, "boom at {boom}, last round down at {last_round}: {what}");
            let hurt = e.times(|e| matches!(e, Ev::Hurt(2, 2)));
            assert_eq!(hurt.len(), (tiles == 1) as usize, "{what}");
            assert!(hurt.iter().all(|&t| t >= boom), "{what}");
            drop(e);
            let (brown, _) = run(false);
            assert_eq!((brown.soldiers[ME * REC + 1], brown.booms()), (3, vec![]));
        }
    }

    /// An enemy and a guard set it off too, and the blast is theirs.
    #[test]
    fn each_shooter_counts() {
        for slot in [12, 41] {
            let mut e = Env::new(5, &[DRUM]);
            e.soldier(slot, FAR);
            (e.soldiers[slot * REC], e.soldiers[slot * REC + 1], e.soldiers[slot * REC + 2]) = (guns::BERETTA, 6, 100);
            e.fire_by(slot, DRUM, &[]);
            e.play();
            assert_eq!((e.booms(), e.w.blaster), (vec![DRUM], slot as u8));
        }
    }

    #[test]
    fn a_planted_bomb_keeps_its_place() {
        let mut e = Env::new(FAR, &[DRUM, DRUM + 1, DRUM + 2]);
        let before = e.timed.clone();
        e.fire(DRUM, &[]);
        e.play();
        assert_eq!((e.booms().len(), &e.timed), (3, &before));
    }

    /// Another sector or another game forgets the waiting drums and leaves them whole.
    #[test]
    fn a_forgotten_drum_stays_whole() {
        let mut e = Env::new(FAR, &[DRUM, DRUM + 2]);
        e.fire(DRUM, &[]);
        e.until_waiting();
        clear();
        e.play();
        assert_eq!((e.booms(), e.t1(DRUM + 2), e.w.active_slot), (vec![DRUM], RED, 0x40));
        e.fire(DRUM + 2, &[]);
        e.play();
        assert_eq!(e.booms(), [DRUM, DRUM + 2], "the list of the drums stays");
    }

    // ---- Gas drums (Insert #16591 part 2) ----
    const NEXT: usize = 3;

    #[test]
    fn a_shot_at_a_gas_drum_starts_a_weak_gas_cloud() {
        for d in [-56, 1, 55] {
            let mut e = Env::new(DRUM - d * 3, &[DRUM]);
            e.gas(&[DRUM]);
            e.soldier(NEXT, DRUM + 56);
            e.fire(DRUM, &[]);
            e.play();
            assert_eq!(e.kinds(), [Ev::Boom(DRUM, GAS)], "direction {d}: {:?}", e.fake.log);
            assert_eq!((e.t1(DRUM), e.clouds()), (RUBBLE, vec![DRUM]), "direction {d}");
            assert!(e.tired(NEXT) > 0, "the gas takes energy");
            assert_eq!(e.soldiers[NEXT * REC + 0x183], 90, "and no health");
            assert_eq!(e.tired(ME), 0, "3 tiles away: out of the gas");
        }
    }

    #[test]
    fn a_red_drum_sets_off_a_gas_drum_but_gas_sets_off_no_drum() {
        let mut e = Env::new(DRUM - 56 * 4, &[DRUM, DRUM + 2]);
        e.gas(&[DRUM + 2]);
        e.fire(DRUM, &[]);
        e.play();
        assert_eq!(e.kinds(), [Ev::Boom(DRUM, KIND), Ev::Boom(DRUM + 2, GAS)]);
        assert_eq!((e.t1(DRUM), e.t1(DRUM + 2), e.clouds()), (RUBBLE, RUBBLE, vec![DRUM + 2]));
        drop(e);
        for (gas, red) in [(DRUM, DRUM + 1), (DRUM, DRUM + 2), (DRUM, DRUM + 56)] {
            let mut e = Env::new(DRUM - 56 * 4, &[gas, red]);
            e.gas(&[gas]);
            e.fire(gas, &[]);
            e.play();
            assert_eq!(e.kinds(), [Ev::Boom(gas, GAS)], "red drum on {red}");
            assert_eq!((e.t1(red), e.clouds()), (RED, vec![gas]), "red drum on {red}");
        }
        // A grenade (kind 2) and a big blast (kind 3) set it off too, a gas grenade does not.
        for (kind, booms) in [(2, 1), (3, 1), (4, 0)] {
            let mut e = Env::new(FAR, &[DRUM]);
            e.gas(&[DRUM]);
            e.explode(0x40, DRUM + 1, kind);
            e.play();
            assert_eq!(e.kinds().iter().filter(|b| **b == Ev::Boom(DRUM, GAS)).count(), booms, "kind {kind}");
        }
    }

    #[test]
    fn a_gas_mask_works_as_for_a_gas_grenade() {
        for mask in [None, Some(5), Some(50), Some(100)] {
            let mut tired = vec![];
            for drum in [true, false] {
                let mut e = Env::new(DRUM - 56 * 3, if drum { &[DRUM] } else { &[] });
                e.gas(&[DRUM]);
                e.soldier(NEXT, DRUM + 1);
                if let Some(c) = mask {
                    (e.soldiers[NEXT * REC + 0x24], e.soldiers[NEXT * REC + 0x26]) = (0x28, c);
                }
                if drum {
                    e.fire(DRUM, &[]);
                } else {
                    e.explode(ME as u8, DRUM, GAS);
                }
                e.play();
                tired.push(e.tired(NEXT));
            }
            assert_eq!(tired[0], tired[1], "mask {mask:?}");
            assert_eq!(tired[0] == 0, mask == Some(100), "mask {mask:?}: {tired:?}");
        }
    }

    #[test]
    fn with_5_clouds_the_gas_drum_goes_with_no_cloud() {
        let mut e = Env::new(DRUM - 56 * 3, &[DRUM]);
        e.gas(&[DRUM]);
        e.soldier(NEXT, DRUM + 1);
        for k in 0..5 {
            e.clouds[6 * k..6 * k + 6].copy_from_slice(&[k as u8, 0, 3, 0, 3, 0]);
        }
        e.fire(DRUM, &[]);
        e.play();
        assert_eq!(e.kinds(), [Ev::Boom(DRUM, GAS)]);
        assert_eq!((e.t1(DRUM), e.clouds(), e.tired(NEXT)), (RUBBLE, (0..5).collect(), 0));
    }

    #[test]
    fn a_gas_drum_without_its_record_is_a_drum_object_only() {
        for (sector, base) in [(SECTOR + 1, RED), (SECTOR, 0xE7)] {
            let mut e = Env::new(DRUM - 56 * 3, &[]);
            set_drums(vec![Drum { sector, tile: DRUM as u16, base, gas: true }]);
            e.tiles[DRUM as usize * 8 + 1] = RED;
            e.soldier(NEXT, DRUM + 1);
            e.fire(DRUM, &[]);
            e.play();
            assert!(e.kinds().is_empty(), "sector {sector}, base {base:02X}: {:?}", e.fake.log);
            assert_eq!((e.t1(DRUM), e.clouds(), e.tired(NEXT)), (RED, vec![], 0));
        }
    }
}
