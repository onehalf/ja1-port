//! Checkpoint gates (Insert #16204 part 4; docs/spec/tactical_map.md "Gate rules"). Port only: 1.13b has no such gate.
//! A gate is a post and lane tiles in a line. Closed: post and lanes hold the object `base`. Open: the post holds
//! `open`, the lanes hold nothing. The state is only in the tiles, so saves keep it. A gate is known by its record
//! (sector + tile), never by the object: a normal sandbag keeps every 1.13b rule. No gate in the table = 1.13b.
use super::search::{px, py};
use super::{doors, Ja1Host, Ja1World, SLOTS, TILES};
use std::cell::RefCell;

/// The arm stops a bullet from this height up to, not including, ARM_TOP (a shot at the torso).
const ARM_LOW: i32 = 2500;
const ARM_TOP: i32 = 5000;
/// The arm stops a bullet this many pixels from its line.
const ARM_HALF: i32 = 2;
/// A bullet that has flown fewer pixels passes: it starts at 4500..5500, so a merc who stands at the arm would hit the
/// arm with about half of his shots.
const ARM_FREE: i32 = 30;
/// What a destroyed gate leaves on the post: the object that EXPLODE.DAT gives for a sandbag.
const RUBBLE: u8 = 6;
const DOOR: u16 = 25300;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gate {
    /// As `Ja1World::cur_sector`.
    pub sector: u8,
    pub base: u8,
    pub open: u8,
    /// The line runs along a map row (else along a column).
    pub along_row: bool,
    /// The post first, then the lanes.
    pub tiles: Vec<u16>,
}

/// A cow (Insert #16222 part 3): two tiles that hold `up` (it stands) or `down` (it lies) together. A hand click on a tile
/// turns both. Half a cow, after a blast on the other half, does not turn. Both objects are sandbag pieces of one class,
/// so moves, cover, shots and blasts do not change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cow {
    /// As `Ja1World::cur_sector`.
    pub sector: u8,
    pub up: u8,
    pub down: u8,
    pub tiles: [u16; 2],
}

impl Cow {
    /// What both tiles hold after a click on tile t; None when a click there does not turn the cow.
    fn turned(&self, t: i32, t1: impl Fn(u16) -> u8) -> Option<u8> {
        let now = t1(self.tiles[0]);
        if !self.tiles.iter().any(|&k| k as i32 == t) || t1(self.tiles[1]) != now {
            return None;
        }
        if now == self.up { Some(self.down) } else { (now == self.down).then_some(self.up) }
    }
}

thread_local! {
    /// The cows of all sectors, set with the gates.
    static COWS: RefCell<Vec<Cow>> = const { RefCell::new(Vec::new()) };
    /// The gates of all sectors. The front-end sets them when it reads the game folder.
    static GATES: RefCell<Vec<Gate>> = const { RefCell::new(Vec::new()) };
}

pub fn set_gates(gates: Vec<Gate>) {
    GATES.with(|g| *g.borrow_mut() = gates);
}

pub fn set_cows(cows: Vec<Cow>) {
    COWS.with(|c| *c.borrow_mut() = cows);
}

/// The gates of the current sector that `pick` accepts.
fn here(w: *mut Ja1World, pick: impl Fn(&Gate) -> bool) -> Vec<Gate> {
    let sector = unsafe { (*w).cur_sector };
    GATES.with(|g| g.borrow().iter().filter(|g| g.sector == sector && pick(g)).cloned().collect())
}

fn t1(w: *mut Ja1World, t: u16) -> u8 {
    doors::tile_get(w, t as i32, 1)
}

/// Write the object of a tile and its move code, the same code that a sector start would give.
pub(super) fn put(w: *mut Ja1World, t: u16, object: u8) {
    doors::tile_put(w, t as i32, 1, object);
    let (gc, oc, mc) = unsafe { ((*w).t0_class, (*w).t1_class, (*w).move_codes) };
    if gc.is_null() || oc.is_null() || mc.is_null() || t as usize >= TILES {
        return;
    }
    let b = |i: usize| doors::tile_get(w, t as i32, i);
    // A door beside the tile marked it: that code stays. Any other old code was the arm's.
    let old = unsafe { u16::from_le_bytes([*mc.add(2 * t as usize), *mc.add(2 * t as usize + 1)]) };
    let old = if old == DOOR { DOOR } else { 0 };
    let (gc, oc) = unsafe { (&*(gc as *const [u8; 256]), &*(oc as *const [u8; 256])) };
    doors::move_put(w, t as i32, crate::move_code(b(0), object, b(3), old, gc, oc));
}

/// A living soldier on tile t. A dying one keeps his tile until his fall ends: he does not count.
fn living(w: *mut Ja1World, t: u16) -> bool {
    let slot = (doors::tile_get(w, t as i32, 5) & 0x7F) as usize;
    let p = unsafe { (*w).soldiers };
    slot < SLOTS && !p.is_null() && unsafe { p.add(slot * super::REC + 0x183).read() } as i8 > 0
}

impl Gate {
    /// A hand click on tile t moves the gate: the post of a standing gate, and each lane tile that the arm of a closed
    /// gate covers. `t1` gives the object of a tile.
    fn pushed(&self, t: i32, t1: impl Fn(u16) -> u8) -> bool {
        let post = t1(self.tiles[0]);
        match self.tiles.iter().position(|&l| l as i32 == t) {
            Some(0) => post == self.base || post == self.open,
            Some(i) => post == self.base && t1(self.tiles[i]) == self.base,
            None => false,
        }
    }
}

/// The mouse on tile t shows the hand (Insert #16222 part 2): a hand click there moves a gate or a cow of `sector`
/// (as `Ja1World::cur_sector`). `tiles` = the map, 8 bytes per tile. No hand on a tile with a soldier: a click does nothing.
pub fn shows_hand(sector: usize, tiles: &[u8], t: i32) -> bool {
    let byte = |t: usize, i: usize| tiles.get(8 * t + i).copied().unwrap_or(0);
    let object = |l: u16| byte(l as usize, 1);
    (GATES.with(|all| all.borrow().iter().any(|g| g.sector as usize == sector && g.pushed(t, object)))
        || COWS.with(|all| all.borrow().iter().any(|c| c.sector as usize == sector && c.turned(t, object).is_some())))
        && (byte(t as usize, 5) & 0x7F) as usize >= SLOTS
}

/// A hand click on tile t: true when it belongs to a gate (`Gate::pushed`). The gate opens or closes at once; a close
/// with a living soldier or another object on a lane does nothing.
pub(super) fn toggle(w: *mut Ja1World, h: *const Ja1Host, t: i32) -> bool {
    let Some(g) = here(w, |g| g.pushed(t, |l| t1(w, l))).pop() else { return false };
    let (post, lanes) = (g.tiles[0], &g.tiles[1..]);
    let now = t1(w, post);
    if now == g.base {
        put(w, post, g.open);
        lanes.iter().filter(|&&l| t1(w, l) == g.base).for_each(|&l| put(w, l, 0));
    } else if now == g.open {
        if lanes.iter().any(|&l| t1(w, l) != 0 || living(w, l)) {
            return true;
        }
        g.tiles.iter().for_each(|&l| put(w, l, g.base));
    } else {
        return false;
    }
    doors::sound(w, h, 1);
    true
}

/// A hand click on tile t: true when it turns a cow. Both tiles change at once, without a sound or a random number.
pub(super) fn turn_cow(w: *mut Ja1World, t: i32) -> bool {
    let sector = unsafe { (*w).cur_sector };
    let found = COWS.with(|all| {
        all.borrow().iter().filter(|c| c.sector == sector).find_map(|c| Some((c.tiles, c.turned(t, |k| t1(w, k))?)))
    });
    let Some((tiles, object)) = found else { return false };
    tiles.iter().for_each(|&k| put(w, k, object));
    true
}

/// A bullet at pixel (x, y) over tile t, height h, after `flown` pixels: Some(stopped) on a tile of a closed gate.
pub(super) fn stops(w: *mut Ja1World, t: i32, x: i32, y: i32, h: i32, flown: i32) -> Option<bool> {
    GATES.with(|all| {
        let all = all.borrow();
        let sector = unsafe { (*w).cur_sector };
        let g = all.iter().find(|g| g.sector == sector && g.tiles.iter().any(|&l| l as i32 == t))?;
        if t1(w, g.tiles[0]) != g.base || t1(w, t as u16) != g.base {
            return None;
        }
        let off = if g.along_row { y - py(t) } else { x - px(t) };
        Some((ARM_LOW..ARM_TOP).contains(&h) && off.abs() <= ARM_HALF && flown >= ARM_FREE)
    })
}

/// Run `blast`, then destroy each gate that it hit: one changed tile is enough. A raised arm dies only with its post.
pub(super) fn after_blast(w: *mut Ja1World, blast: impl FnOnce()) {
    let state = |g: &Gate| -> Vec<u8> {
        let n = if t1(w, g.tiles[0]) == g.open { 1 } else { g.tiles.len() };
        g.tiles[..n].iter().map(|&t| t1(w, t)).collect()
    };
    let stood: Vec<_> = here(w, |g| [g.base, g.open].contains(&t1(w, g.tiles[0]))).into_iter().map(|g| (state(&g), g)).collect();
    blast();
    for (before, g) in stood {
        if before.iter().zip(&g.tiles).all(|(&b, &t)| t1(w, t) == b) {
            continue;
        }
        for (i, &t) in g.tiles.iter().enumerate() {
            let now = t1(w, t);
            let gone = if i == 0 { [g.base, g.open].contains(&now) } else { now == g.base };
            put(w, t, if !gone { now } else if i == 0 { RUBBLE } else { 0 });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{op, usetile, Ai, REC};
    use super::*;
    use std::os::raw::c_void;

    const S: u8 = 0x93;
    const VN: u8 = 0x9F;
    /// Column 20, row 10.
    const POST: usize = 10 * 56 + 20;
    const MERC: usize = 2;
    const ENEMY: usize = 40;

    #[derive(Default)]
    struct Fake {
        seek: i32,
        sounds: usize,
        rolls: usize,
    }
    unsafe extern "C" fn random(ctx: *mut c_void, _n: i32) -> i32 {
        (*(ctx as *mut Fake)).rolls += 1;
        0
    }
    /// EXPLODE.DAT: the row of a sandbag changes it to 6 when the blast is on its own tile.
    unsafe extern "C" fn call(ctx: *mut c_void, o: i32, a: *const i32, _n: i32, out: *mut u8, size: i32) -> u32 {
        let f = &mut *(ctx as *mut Fake);
        match o {
            op::SFX => f.sounds += 1,
            op::SEEK => f.seek = *a,
            op::READ if size >= 2 => {
                let (object, word) = (f.seek / 36, f.seek % 36 / 2);
                let hit = [S as i32, VN as i32].contains(&object) && word == 8;
                f.seek += 2;
                (out.write(if hit { 6 } else { 0xFF }), out.add(1).write(0));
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
        codes: Vec<u8>,
        classes: (Vec<u8>, Vec<u8>),
        steps: Vec<u8>,
    }
    impl Env {
        /// A closed gate with the post on POST and 2 lanes in direction `step`, on grass (class 1).
        fn new(step: i32) -> Env {
            let mut e = Env {
                w: Box::new(unsafe { std::mem::zeroed() }),
                fake: Box::default(),
                tiles: [1, 0, 0, 0, 0, 0x40, 0xFF, 0].repeat(TILES),
                soldiers: vec![0; SLOTS * REC],
                codes: vec![0; TILES * 2],
                classes: (vec![1; 256], vec![9; 256]),
                steps: vec![0; 257 * 2],
            };
            e.classes.1[..8].fill(1);
            for (i, d) in [-56i16, -55, 1, 57, 56, 55, -1, -57].iter().enumerate() {
                e.steps[2 * i + 2..2 * i + 4].copy_from_slice(&d.to_le_bytes());
            }
            for s in 0..SLOTS {
                e.soldiers[s * REC + 0x17A] = s as u8;
            }
            let tiles: Vec<u16> = (0..3).map(|i| (POST as i32 + i * step) as u16).collect();
            tiles.iter().for_each(|&t| e.tiles[t as usize * 8 + 1] = S);
            set_gates(vec![
                Gate { sector: 4, base: S, open: VN, along_row: true, tiles: vec![9, 10] },
                Gate { sector: 5, base: S, open: VN, along_row: step.abs() == 1, tiles },
            ]);
            e.w.cur_sector = 5;
            e.w.combat = 1;
            (e.w.tiles, e.w.soldiers, e.w.move_codes) = (e.tiles.as_mut_ptr(), e.soldiers.as_mut_ptr(), e.codes.as_mut_ptr());
            (e.w.t0_class, e.w.t1_class, e.w.dir_steps) = (e.classes.0.as_ptr(), e.classes.1.as_ptr(), e.steps.as_ptr());
            e.codes = e.rebuilt();
            e.w.move_codes = e.codes.as_mut_ptr();
            e
        }
        fn run<T>(&mut self, f: impl FnOnce(*mut Ja1World, *const Ja1Host) -> T) -> T {
            let h = Ja1Host { ctx: &mut *self.fake as *mut Fake as *mut c_void, random: Some(random), call: Some(call), host_ops: 0 };
            f(&mut *self.w, &h)
        }
        fn use_post(&mut self, slot: usize) {
            self.run(|w, h| usetile::use_on_tile(w, h, slot as i32, POST as i32, 0));
        }
        fn blast(&mut self, t: usize) {
            self.run(|w, h| super::super::explode::explode_dat(w, h, t as i32, 0));
        }
        fn t1(&self, t: usize) -> u8 {
            self.tiles[8 * t + 1]
        }
        /// The objects of the post and the lanes of a gate to the east.
        fn gate(&self) -> [u8; 3] {
            [0, 1, 2].map(|i| self.t1(POST + i))
        }
        /// The move codes that a load of these tiles gives.
        fn rebuilt(&self) -> Vec<u8> {
            let gc: &[u8; 256] = self.classes.0[..].try_into().unwrap();
            let oc: &[u8; 256] = self.classes.1[..].try_into().unwrap();
            let mut out = vec![0u16; TILES];
            crate::rebuild(&self.tiles, gc, oc, &mut out);
            out.iter().flat_map(|c| c.to_le_bytes()).collect()
        }
        fn code(&self, t: usize) -> u16 {
            u16::from_le_bytes([self.codes[2 * t], self.codes[2 * t + 1]])
        }
        /// (stopped, random rolls) of the hit test at (dx, dy) from the centre of tile t: the same for a merc's bullet and
        /// for an enemy's.
        fn shot(&mut self, t: usize, d: (i32, i32), h: i32, flown: i32) -> (i32, usize) {
            let merc = self.shot_of(0, t, d, h, flown);
            assert_eq!(self.shot_of(ENEMY, t, d, h, flown), merc, "enemy: tile {t} {d:?} height {h} flown {flown}");
            merc
        }
        fn shot_of(&mut self, slot: usize, t: usize, (dx, dy): (i32, i32), h: i32, flown: i32) -> (i32, usize) {
            self.fake.rolls = 0;
            let (x, y) = (px(t as i32) + dx, py(t as i32) + dy);
            let r = self.run(|w, host| Ai::new(w, host, slot as i32).unwrap().hit_test(h, x, y, flown, 1, 0, 0, 5, 0, 0, 0).0);
            (r, self.fake.rolls)
        }
    }

    #[test]
    fn a_merc_opens_and_closes_the_gate_by_its_post() {
        let mut e = Env::new(1);
        e.soldiers[MERC * REC + 0x1A6] = 9;
        assert_eq!([0, 1, 2].map(|i| e.code(POST + i)), [25500; 3]);
        e.use_post(MERC);
        assert_eq!((e.gate(), e.fake.sounds), ([VN, 0, 0], 1));
        assert_eq!([0, 1, 2].map(|i| e.code(POST + i)), [25500, 1200, 1200]);
        assert_eq!(e.codes, e.rebuilt());
        assert_eq!(e.soldiers[MERC * REC + 0x1A6], 0, "the use order ends");
        e.use_post(MERC);
        assert_eq!((e.gate(), e.fake.sounds), ([S; 3], 2));
        assert_eq!(e.codes, e.rebuilt());
        assert_eq!(e.fake.rolls, 0);
    }

    /// The code of the arm does not stay under a raised arm, also on ground of class 0 (it keeps the old code); the mark
    /// of a door beside the lane stays.
    #[test]
    fn an_open_lane_gets_the_code_of_a_sector_start() {
        let mut e = Env::new(1);
        e.classes.0[2] = 0;
        e.tiles[8 * (POST + 1)] = 2;
        e.codes[2 * (POST + 2)..][..2].copy_from_slice(&DOOR.to_le_bytes());
        e.use_post(MERC);
        assert_eq!([1, 2].map(|i| e.code(POST + i)), [0, DOOR]);
        assert_eq!(e.codes[2 * (POST + 1)..][..2], e.rebuilt()[2 * (POST + 1)..][..2]);
    }

    #[test]
    fn only_a_merc_at_a_gate_of_this_sector() {
        for (what, sector, slot, tile) in [("an enemy", 5, 0x28, POST), ("an enemy at a lane", 5, 0x28, POST + 1), ("past the arm", 5, MERC, POST + 3),
                                         ("another sector", 3, MERC, POST), ("a lane of another sector", 3, MERC, POST + 1)] {
            let mut e = Env::new(1);
            e.w.cur_sector = sector;
            e.run(|w, h| usetile::use_on_tile(w, h, slot as i32, tile as i32, 0));
            assert_eq!(e.gate(), [S; 3], "{what}");
        }
    }

    /// Insert #16222 part 2: the arm opens by each lane tile too, but a raised arm closes by its post only. The hand shows
    /// exactly where a click moves the gate.
    #[test]
    fn the_hand_shows_where_a_click_moves_the_gate() {
        for step in [1, -1, 56, -56] {
            let at = |i: i32| POST as i32 + i * step;
            for (what, change, want) in [("closed", None, [1, 1, 1]), ("open", Some((0, VN, 0)), [1, 0, 0]),
                                         ("rubble", Some((0, RUBBLE, 0)), [0, 0, 0]), ("a mark on lane 1", Some((1, 0x86, S)), [1, 0, 1])] {
                for i in -1..4 {
                    let mut e = Env::new(step);
                    if let Some((k, object, rest)) = change {
                        (1..3).for_each(|l| e.tiles[at(l) as usize * 8 + 1] = if rest == 0 { 0 } else { S });
                        e.tiles[at(k) as usize * 8 + 1] = object;
                    }
                    let want = (0..3).contains(&i) && want[i.max(0) as usize % 3] == 1;
                    assert_eq!(shows_hand(5, &e.tiles, at(i)), want, "{what}, step {step}, tile {i}");
                    assert!(!shows_hand(3, &e.tiles, at(i)), "another sector");
                    let post = e.t1(POST);
                    e.run(|w, h| usetile::use_on_tile(w, h, MERC as i32, at(i), 0));
                    assert_eq!(e.t1(POST) != post, want, "{what}, step {step}, a click on tile {i}");
                }
            }
        }
        let mut e = Env::new(1);
        e.tiles[8 * POST + 5] = 41;
        assert!(!shows_hand(5, &e.tiles, POST as i32), "a soldier on the tile");
        assert!(!shows_hand(5, &e.tiles, -1) && !shows_hand(5, &e.tiles, 0xC41));
        set_gates(Vec::new());
        assert!(!shows_hand(5, &e.tiles, POST as i32 + 1), "no gate in the table");
    }

    #[test]
    fn a_close_waits_for_a_living_soldier_and_for_an_object() {
        for lane in [POST + 1, POST + 2] {
            let mut e = Env::new(1);
            e.use_post(MERC);
            e.tiles[8 * lane + 5] = 0x80 | 41; // the flag bit is not a part of the slot
            e.soldiers[41 * REC + 0x183] = 1; // unconscious counts
            e.use_post(MERC);
            assert_eq!((e.gate(), e.fake.sounds), ([VN, 0, 0], 1));
            // Shot dead: his slot stays on the tile until his fall ends.
            for hp in [0, 0xFB] {
                e.soldiers[41 * REC + 0x183] = hp;
                e.use_post(MERC);
                assert_eq!(e.gate(), [S; 3]);
                e.use_post(MERC);
            }
            e.tiles[8 * lane + 5] = 0x40;
            e.tiles[8 * lane + 6] = 3; // a ground item stays
            e.use_post(MERC);
            assert_eq!((e.gate(), e.tiles[8 * lane + 6]), ([S; 3], 3));
            e.use_post(MERC);
            e.tiles[8 * lane + 1] = 0x86; // a mine flag
            let (gate, sounds) = (e.gate(), e.fake.sounds);
            e.use_post(MERC);
            assert_eq!((e.gate(), e.fake.sounds), (gate, sounds));
        }
    }

    #[test]
    fn the_arm_stops_a_torso_shot_only() {
        for step in [1, -1, 56, -56] {
            let mut e = Env::new(step);
            let at = |i: i32| (POST as i32 + i * step) as usize;
            let along = |a: i32, off: i32| if step.abs() == 1 { (a, off) } else { (off, a) };
            for t in [at(0), at(1), at(2)] {
                for (h, stop) in [(1, 0), (2499, 0), (2500, 1), (4999, 1), (5000, 0), (6000, 0)] {
                    assert_eq!(e.shot(t, along(0, 0), h, 30), (stop, 0), "height {h}");
                }
                // The whole width of the lane, 2 pixels from the line.
                for a in [-5, 0, 8] {
                    for (off, stop) in [(-3, 0), (-2, 1), (2, 1), (3, 0)] {
                        assert_eq!(e.shot(t, along(a, off), 4000, 30).0, stop, "{a} {off}");
                    }
                }
                assert_eq!([29, 30].map(|f| e.shot(t, (0, 0), 4000, f).0), [0, 1]);
            }
            e.use_post(MERC);
            assert!([0, 1, 2].iter().all(|&i| e.shot(at(i), (0, 0), 4000, 30).0 == 0), "an open gate stops no torso shot");
            assert_eq!(e.shot(at(0), (0, 0), 3000, 10).0, 1, "the open post is a sandbag");
        }
    }

    /// A sandbag that is no gate, and a gate's record without a gate: every answer as with an empty table.
    #[test]
    fn a_plain_sandbag_keeps_its_rules() {
        let all = |plain: bool| {
            let mut e = Env::new(1);
            let t = POST + 3;
            e.tiles[8 * t + 1] = S;
            e.tiles[8 * POST + 1] = 6; // the post died, a sandbag on the lane is a sandbag
            if plain {
                set_gates(vec![]);
            }
            let mut out = vec![];
            for t in [t, POST + 1] {
                for h in [0, 1, 2499, 2500, 3000, 3001, 4999, 5000] {
                    for d in [(0, 0), (2, -2), (3, 0), (0, 3)] {
                        for flown in [10, 29, 30, 80] {
                            out.push(e.shot(t, d, h, flown));
                        }
                    }
                }
            }
            out
        };
        let (with, plain) = (all(false), all(true));
        assert_eq!(with, plain);
        assert!(plain.contains(&(1, 0)) && plain.contains(&(0, 0)));
    }

    /// The hit estimate (and so the enemy AI) sees the arm: 0 % through a closed gate, 100 % through an open one.
    #[test]
    fn the_hit_estimate_sees_the_arm() {
        let mut e = Env::new(1);
        let (from, to) = (POST + 1 + 4 * 56, POST + 1 - 4 * 56);
        for (slot, t) in [(MERC, from as i32), (ENEMY, to as i32)] {
            for (o, v) in [(0x114, t), (0x116, px(t)), (0x118, py(t))] {
                e.soldiers[slot * REC + o..][..2].copy_from_slice(&(v as u16).to_le_bytes());
            }
        }
        let pct = |e: &mut Env| {
            [(MERC, to), (ENEMY, from)].map(|(s, t)| e.run(|w, h| Ai::new(w, h, s as i32).unwrap().line_of_fire(t as i32, 0)))
        };
        assert_eq!(pct(&mut e), [0, 0]);
        e.use_post(MERC);
        assert_eq!(pct(&mut e), [100, 100]);
    }

    #[test]
    fn a_blast_destroys_the_whole_gate() {
        for (t, want) in [(POST, [6, 0, 0]), (POST + 1, [6, 6, 0]), (POST + 2, [6, 0, 6])] {
            let mut e = Env::new(1);
            e.blast(t);
            assert_eq!(e.gate(), want, "blast on {t}");
            let new = e.rebuilt();
            for i in 0..3 {
                assert_eq!(e.code(POST + i), u16::from_le_bytes([new[2 * (POST + i)], new[2 * (POST + i) + 1]]), "tile {i}");
            }
            e.use_post(MERC);
            assert_eq!(e.gate(), want, "nothing to lift");
        }
        // A blast beside the gate, on the ground and on a sandbag, changes no tile of the gate.
        let mut e = Env::new(1);
        e.tiles[8 * (POST - 1) + 1] = S;
        e.blast(POST - 1);
        e.blast(POST + 1 + 56);
        assert_eq!((e.t1(POST - 1), e.gate()), (6, [S; 3]));
    }

    #[test]
    fn a_raised_arm_dies_only_with_its_post() {
        let mut e = Env::new(1);
        e.use_post(MERC);
        e.blast(POST + 1);
        assert_eq!((e.t1(POST), e.t1(POST + 2)), (VN, 0));
        assert_ne!(e.t1(POST + 1), 0, "a crater");
        e.tiles[8 * (POST + 1) + 1] = S; // not the arm's
        e.blast(POST + 2);
        assert_eq!(e.t1(POST), VN);
        let mut e = Env::new(1);
        e.use_post(MERC);
        e.blast(POST);
        assert_eq!(e.gate(), [6, 0, 0]);
        assert_eq!(e.codes, e.rebuilt());
    }

    /// A cow on tiles POST and POST + 1 that holds `t1`, with no gate in the table.
    fn cow(t1: [u8; 2]) -> Env {
        let mut e = Env::new(1);
        set_gates(Vec::new());
        e.tiles[8 * (POST + 2) + 1] = 0;
        (e.tiles[8 * POST + 1], e.tiles[8 * POST + 9]) = (t1[0], t1[1]);
        set_cows(vec![Cow { sector: 5, up: S, down: VN, tiles: [POST as u16, POST as u16 + 1] }]);
        e.codes = e.rebuilt();
        e.w.move_codes = e.codes.as_mut_ptr();
        e
    }

    /// Insert #16222 part 3. The hand shows exactly where a click turns the cow.
    #[test]
    fn a_click_on_either_half_turns_a_whole_cow() {
        for (what, from, to) in [("up", [S, S], [VN, VN]), ("down", [VN, VN], [S, S]), ("no west half", [RUBBLE, S], [RUBBLE, S]),
                                 ("no east half", [VN, RUBBLE], [VN, RUBBLE]), ("gone", [RUBBLE; 2], [RUBBLE; 2]),
                                 ("two states", [S, VN], [S, VN])] {
            for i in -1..3 {
                let mut e = cow(from);
                let t = POST as i32 + i;
                let want = if (0..2).contains(&i) { to } else { from };
                assert_eq!(shows_hand(5, &e.tiles, t), want != from, "{what}, tile {i}");
                assert!(!shows_hand(3, &e.tiles, t), "another sector");
                let codes = e.codes.clone();
                e.soldiers[MERC * REC + 0x1A6] = 9;
                e.run(|w, h| usetile::use_on_tile(w, h, MERC as i32, t, 0));
                assert_eq!([e.t1(POST), e.t1(POST + 1)], want, "{what}, a click on tile {i}");
                assert_eq!(e.codes, codes, "a merc walks as before");
                if want != from {
                    assert_eq!((e.fake.sounds, e.fake.rolls, e.soldiers[MERC * REC + 0x1A6]), (0, 0, 0));
                    e.run(|w, h| usetile::use_on_tile(w, h, MERC as i32, t, 0));
                    assert_eq!([e.t1(POST), e.t1(POST + 1)], from, "and back");
                }
            }
        }
    }

    #[test]
    fn only_a_merc_turns_a_cow_of_this_sector() {
        for (sector, slot) in [(5, 0x28), (3, MERC)] {
            let mut e = cow([S, S]);
            e.w.cur_sector = sector;
            e.run(|w, h| usetile::use_on_tile(w, h, slot as i32, POST as i32, 0));
            assert_eq!([e.t1(POST), e.t1(POST + 1)], [S, S], "sector {sector}, slot {slot}");
        }
    }

    /// the maintainer wants the bullets to bounce off a cow in both states, and a blast to take one half.
    #[test]
    fn a_cow_keeps_the_rules_of_a_sandbag() {
        let shots = |t1: [u8; 2], plain: bool| {
            let mut e = cow(t1);
            if plain {
                set_cows(Vec::new());
            }
            let mut out = vec![];
            for t in [POST, POST + 1] {
                for h in [1, 2500, 3000, 3001, 5000] {
                    out.push(e.shot(t, (0, 0), h, 80));
                }
            }
            out
        };
        let up = shots([S, S], false);
        assert_eq!(up, shots([VN, VN], false));
        assert_eq!(up, shots([S, S], true));
        assert!(up.iter().any(|s| s.0 == 1) && up.iter().any(|s| s.0 == 0));
        for object in [S, VN] {
            let mut e = cow([object; 2]);
            e.blast(POST);
            assert_eq!([e.t1(POST), e.t1(POST + 1)], [RUBBLE, object]);
        }
    }

    /// Two gates in one sector: the arm of the second one stops a bullet as the only one does.
    #[test]
    fn each_gate_of_a_sector_has_its_own_arm() {
        let mut e = Env::new(1);
        // The arm stops the first shot; the second one flies below it, where a plain sandbag stops a bullet.
        let shots = |e: &mut Env| [ARM_LOW, ARM_LOW - 1].map(|h| e.shot(POST + 1, (0, 0), h, ARM_FREE).0);
        assert_eq!(shots(&mut e), [1, 0]);
        let mine = (0..3).map(|i| (POST + i) as u16).collect();
        set_gates(vec![
            Gate { sector: 5, base: S, open: VN, along_row: true, tiles: vec![900, 901] },
            Gate { sector: 5, base: S, open: VN, along_row: true, tiles: mine },
        ]);
        assert_eq!(shots(&mut e), [1, 0]);
    }

    /// What a blast leaves of a gate: it takes the arm and the post, but not a thing that the blast itself put there. A
    /// raised arm dies only with its post.
    #[test]
    fn a_blast_takes_only_the_parts_of_the_gate() {
        for (before, blast, after) in [
            ([S, S, S], vec![], [S, S, S]),
            ([S, S, S], vec![(1, 0)], [RUBBLE, 0, 0]),
            ([S, S, S], vec![(1, 0x20)], [RUBBLE, 0x20, 0]),
            ([S, S, S], vec![(2, VN)], [RUBBLE, 0, VN]),
            ([S, S, S], vec![(0, 0x21)], [0x21, 0, 0]),
            ([S, S, S], vec![(0, VN)], [RUBBLE, 0, 0]),
            ([VN, 0, 0x20], vec![(2, 0)], [VN, 0, 0]),
            ([VN, 0, 0x20], vec![(0, 0)], [0, 0, 0x20]),
            ([0x21, S, S], vec![(1, 0)], [0x21, 0, S]),
        ] {
            let mut e = Env::new(1);
            (0..3).for_each(|i| e.tiles[8 * (POST + i) + 1] = before[i]);
            let tiles = e.tiles.as_mut_ptr();
            e.run(|w, _| after_blast(w, || blast.iter().for_each(|&(i, v)| unsafe { *tiles.add(8 * (POST + i) + 1) = v })));
            assert_eq!(e.gate(), after, "{before:x?} blast {blast:x?}");
        }
    }
}
