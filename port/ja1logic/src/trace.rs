//! A record for the fight event log (port/ja1front/src/events.rs, docs/events.md): the interrupt contests that a soldier
//! won. A won contest and its queue pop can both fall between two polls of the log, so the log cannot see them in the
//! world. Off unless the log turns it on. It holds no game state: the game never reads it.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

static ON: AtomicBool = AtomicBool::new(false);
static GRANTS: Mutex<Vec<(u8, u8)>> = Mutex::new(Vec::new());

pub fn set_on(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

/// A soldier won an interrupt contest while `selected` was the selected soldier.
pub(crate) fn grant(winner: u8, selected: u8) {
    if ON.load(Ordering::Relaxed) {
        if let Ok(mut g) = GRANTS.lock() {
            g.push((winner, selected));
        }
    }
}

/// The contests won since the last call, oldest first.
pub fn take_grants() -> Vec<(u8, u8)> {
    if !ON.load(Ordering::Relaxed) {
        return Vec::new();
    }
    GRANTS.lock().map(|mut g| std::mem::take(&mut *g)).unwrap_or_default()
}

/// #107 event_log slice 2 ROLLS (Insert #15255): the numbers of a gun shot as the game drew them. Read only: the
/// records copy values the routines already hold; no random draw, no world write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Roll {
    /// fire_gun step 5: shooter, chance to hit (op 46), the roll 1..100 compared with it (a hit when roll <= chance).
    Hit { by: u8, chance: i32, roll: i32, id: u32 },
    /// Mod gun_roles: the same for the 2nd and later pellets of a shotgun shot.
    Pellet { by: u8, chance: i32, roll: i32, id: u32 },
    /// bullet_damage (op 175): shooter, weapon damage, factor (100 - range fall + roll + aim / 2), result (at least 1).
    Dmg { by: u8, base: i32, factor: i32, dmg: i32, id: u32 },
    /// take_damage (op 110) past step 2, before any change of the health: the soldier, the attacker (0x30 and up =
    /// nobody), the kind (1 bullet, rock or blow, 2 fall or drowning, 3 bleeding, else the effect of a blast) and the height.
    Hurt { to: u8, by: u8, kind: u8, height: i32, id: u32 },
    /// hit_location (op 180): target, part (1 head, 2 torso, 3 legs), damage in, damage armour took, damage out.
    Loc { to: u8, part: u8, dmg_in: i32, armour: i32, dmg_out: i32 },
    /// gun_jam (op 68) step 5: the gun in hand jams: merc, item row of the gun, its condition.
    Jam { by: u8, gun: u8, cond: i32 },
    /// gun_jam step 3: a try to clear the jam, and whether it worked.
    Unjam { by: u8, gun: u8, cond: i32, ok: bool },
    /// Launch step 3 of a thrown item: thrower, item type, target tile.
    Throw { by: u8, item: u8, tile: i32, id: u32 },
    /// Projectile impact step 2 "Explosive": the thrown item did not go off; it lies on the tile.
    Dud { by: u8, item: u8, tile: i32, id: u32 },
    /// Explode (op 90): the thrower (0x30 and up = nobody), the tile, the kind (2, 3 explosion, 4..9 gas and stun).
    Blast { by: u8, tile: i32, kind: i32, id: u32 },
    /// The thrown item of attack `id` did its work: it landed with no explosion, or its explosion or cloud touched
    /// everything around it (Effect hit). Its wounds of now are all told.
    ThrowEnd { id: u32 },
    /// Red drum (barrels.rs): it goes off now: who started it (0x30 and up = nobody), its tile, by a shot or by a blast.
    Barrel { by: u8, tile: i32, shot: bool },
    /// Blast tile: a soldier in the blast: damage before armour, stun, the item in hand and its condition before and after.
    Blasted { to: u8, kind: i32, dmg: i32, stun: i32, item: u8, cond: (i32, i32), id: u32 },
    /// Fire gun after step 5 (Insert #16426 part 2): one attack with a gun. `gun` = item row of the gun in hand
    /// (attack.rs hand_row), `round` = the type of its rounds (ammo.rs in_gun), `mode` 0 single, 1 burst, 2 pellets,
    /// `n` = bullets or pellets, `aim` = aim clicks, `chance` = the chance of the first bullet, `from` / `at` = tiles,
    /// `target` = the soldier on `at` (0xFF = nobody), `dist` = tile distance, `ap` = AP before the shot's spend,
    /// `cost` = the AP of that spend, `rounds` / `cond` = the gun's rounds and condition at the record.
    Fire { by: u8, gun: u8, round: u8, mode: u8, n: u8, aim: i32, chance: i32, from: i32, at: i32, target: u8, dist: i32, ap: i32, cost: i32, rounds: i32, cond: i32, id: u32 },
    /// `n` bullets of the newest attack of `by` stay in the gun (0xFF = all of them): a jam, a failed clear, or a burst
    /// that stops because the shooter is down or changed his item.
    Held { by: u8, n: u8, id: u32 },
    /// Fire now (op 39) past its waits: the attack of `by` is over, its last bullet or pellet landed.
    Done { by: u8, id: u32 },
    /// melee_hit (op 77) step 4: a blow (knife, fist, Body Slam) of `by`, before its damage: `to` = the soldier on `tile`
    /// (0xFF = nobody there: no chance, no roll), `chance`, the roll 0..99 (a hit when roll < chance), his AP now.
    Blow { by: u8, to: u8, tile: i32, chance: i32, roll: i32, ap: i32, id: u32 },
    /// A mine, a wire or another explosive on `tile` is known from now on: a blue flag (op 118) or the blast list.
    /// `item` = the ground item there (0 = none).
    Found { by: u8, item: u8, tile: i32 },
    /// Disarming an explosive (op 248) step 6, also the trap of a locked object: `item` = its type before the try,
    /// chance, roll 0..99 (works when roll < chance), `res` 0 = it worked, 1 = it goes off, 2 = failed, but it does not
    /// go off (Smoke's Smart Charges).
    Disarm { by: u8, item: u8, tile: i32, chance: i32, roll: i32, res: u8 },
    /// Burying a mine (op 75): `item` is armed on `tile` (a mine, or an explosive with a fuse).
    Plant { by: u8, item: u8, tile: i32 },
    /// The lock kit on a door (op 70) or the mission safe (op 69): it opens when `skill` (with the kit's condition)
    /// >= `need`; `kit` = the condition of the kit before and after.
    Lock { by: u8, tile: i32, safe: bool, skill: i32, need: i32, kit: (i32, i32) },
    /// Morning duties, repair: `by` worked on one item of soldier `to`: its item row, the condition of the first unit
    /// before and after, the repair points used (a jam takes 2, each condition point of each unit 1).
    Repair { by: u8, to: u8, item: u8, cond: (i32, i32), points: i32, jam: bool },
    /// Mod gun_kit: `by` puts a gun kit on the gun in his hand: its item row, its condition before and after, a jam cleared.
    GunKit { by: u8, item: u8, cond: (i32, i32), jam: bool },
    /// melee_hit step 6: blow `id` is over: the damage is done and the AP are spent; `ap` = his AP now.
    BlowEnd { id: u32, ap: i32 },
}

/// The attack IDs of the fight log (Insert #17185 part 4, #143): a number for each attack with a gun, each thrown item and
/// each blow, 0 = no attack is known. They are never in the world or a save. The ID belongs to the bullet or the item, not to
/// the soldier: his next attack can start while the last bullet flies. The `id` of the records above comes from here.
pub(crate) mod attack {
    use std::cell::{Cell, RefCell};

    type Slots = Cell<[u32; 48]>;
    thread_local! {
        static LAST: Cell<u32> = const { Cell::new(0) };
        /// Per soldier: his attack that did not leave the gun yet, and the one that flies (or flew last).
        static AIMED: Slots = const { Cell::new([0; 48]) };
        static FLIES: Slots = const { Cell::new([0; 48]) };
        /// The attack whose bullet, item or explosion does its work now.
        static NOW: Cell<u32> = const { Cell::new(0) };
        /// The newest explosion or cloud of each tile: (tile, ID).
        static BLASTS: RefCell<Vec<(i32, u32)>> = const { RefCell::new(Vec::new()) };
        /// The duds that still go off: (tile, thrower, ID).
        static FUSES: RefCell<Vec<(i32, i32, u32)>> = const { RefCell::new(Vec::new()) };
    }

    fn get(c: &'static std::thread::LocalKey<Slots>, slot: usize) -> u32 {
        c.get().get(slot).copied().unwrap_or(0)
    }
    fn put(c: &'static std::thread::LocalKey<Slots>, slot: usize, id: u32) {
        let mut v = c.get();
        if let Some(x) = v.get_mut(slot) {
            *x = id;
        }
        c.set(v);
    }
    fn next() -> u32 {
        LAST.set(LAST.get().wrapping_add(1).max(1));
        LAST.get()
    }

    /// Fire gun: a new attack of `slot`.
    pub(crate) fn aim(slot: usize) -> u32 {
        put(&AIMED, slot, next());
        aimed(slot)
    }
    pub(crate) fn aimed(slot: usize) -> u32 {
        get(&AIMED, slot)
    }
    /// The attack ends in the gun (a jam).
    pub(crate) fn held(slot: usize) -> u32 {
        let id = aimed(slot);
        put(&AIMED, slot, 0);
        id
    }
    /// Launch: the attack leaves the gun, with all its pellets and the later bullets of a burst.
    pub(crate) fn launch(slot: usize) {
        put(&FLIES, slot, held(slot));
    }
    /// Launch of a thrown item: a new attack.
    pub(crate) fn throw(slot: usize) -> u32 {
        put(&FLIES, slot, next());
        flies(slot)
    }
    /// A blow: a new attack. It is over in one call, so it takes no place of a shot that still flies.
    pub(crate) fn blow() -> u32 {
        next()
    }
    pub(crate) fn flies(slot: usize) -> u32 {
        get(&FLIES, slot)
    }

    /// `NOW` goes back to its old value at the end.
    pub(crate) struct Run(u32);
    impl Drop for Run {
        fn drop(&mut self) {
            NOW.set(self.0);
        }
    }
    /// The work of attack `id` runs until the result is dropped.
    #[must_use]
    pub(crate) fn run(id: u32) -> Run {
        Run(NOW.replace(id))
    }
    /// The attack that does a damage now; `by` = its soldier (0x30 and up = nobody: no attack).
    pub(crate) fn now(by: u8) -> u32 {
        if by < 0x30 { NOW.get() } else { 0 }
    }

    /// A dud on `tile` that goes off later.
    pub(crate) fn fuse(tile: i32, by: i32) {
        FUSES.with_borrow_mut(|f| {
            f.retain(|x| x.0 != tile);
            f.push((tile, by, NOW.get()));
        });
    }
    /// An explosion of `by` starts on `tile`: the attack that runs now, else that of a dud there, else none (a mine).
    pub(crate) fn blast(tile: i32, by: u8) -> u32 {
        let dud = FUSES.with_borrow_mut(|f| f.iter().position(|x| (x.0, x.1) == (tile, by as i32)).map(|i| f.remove(i).2));
        let id = match now(by) {
            0 => dud.unwrap_or(0),
            id => id,
        };
        BLASTS.with_borrow_mut(|b| {
            b.retain(|x| x.0 != tile);
            if id != 0 {
                b.push((tile, id));
            }
        });
        id
    }
    /// Does an explosion of attack `id` still come? (one started, or a dud goes off later)
    pub(crate) fn explodes(id: u32) -> bool {
        BLASTS.with_borrow(|b| b.iter().any(|x| x.1 == id)) || FUSES.with_borrow(|f| f.iter().any(|x| x.2 == id))
    }
    /// The attack of the newest explosion on `tile`.
    pub(crate) fn blast_at(tile: i32) -> u32 {
        BLASTS.with_borrow(|b| b.iter().find(|x| x.0 == tile).map_or(0, |x| x.1))
    }

    /// Another sector or another game: nothing flies. The counter goes on.
    pub(crate) fn clear() {
        AIMED.set([0; 48]);
        FLIES.set([0; 48]);
        BLASTS.with_borrow_mut(Vec::clear);
        FUSES.with_borrow_mut(Vec::clear);
    }
}

static ROLLS_ON: AtomicBool = AtomicBool::new(false);
static ROLLS: Mutex<Vec<Roll>> = Mutex::new(Vec::new());
/// The most records kept between two takes (a run with no take does not grow).
const ROLLS_MAX: usize = 64;

pub fn set_rolls(on: bool) {
    ROLLS_ON.store(on, Ordering::Relaxed);
    if !on {
        if let Ok(mut g) = ROLLS.lock() {
            g.clear();
        }
    }
}

/// Are the roll records on? (A record that costs work is made only then.)
pub(crate) fn rolls_on() -> bool {
    ROLLS_ON.load(Ordering::Relaxed)
}

pub(crate) fn roll(r: Roll) {
    if ROLLS_ON.load(Ordering::Relaxed) {
        if let Ok(mut g) = ROLLS.lock() {
            if g.len() == ROLLS_MAX {
                g.remove(0);
            }
            g.push(r);
        }
    }
}

/// The roll records since the last call, oldest first.
pub fn take_rolls() -> Vec<Roll> {
    if !ROLLS_ON.load(Ordering::Relaxed) {
        return Vec::new();
    }
    ROLLS.lock().map(|mut g| std::mem::take(&mut *g)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #108: the records stay empty while off, keep order, cap at ROLLS_MAX (oldest out) and clear when turned off.
    /// Other unit tests may record too while this one runs, so it looks only at its own marker values.
    #[test]
    fn records_on_off_and_cap() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner()); // (one switch for all tests)
        let mine = |v: &[Roll]| v.iter().filter_map(|r| match *r { Roll::Hit { by: 77, chance, .. } => Some(chance), _ => None }).collect::<Vec<_>>();
        set_rolls(false);
        roll(Roll::Hit { by: 77, chance: 1, roll: 1, id: 0 });
        assert!(take_rolls().is_empty(), "off: no record, take gives nothing");
        set_rolls(true);
        for i in 0..70 {
            roll(Roll::Hit { by: 77, chance: 9000 + i, roll: 50, id: 0 });
        }
        let got = mine(&take_rolls());
        assert!(got.len() <= ROLLS_MAX && got.len() >= ROLLS_MAX - 4, "cap {}: {}", ROLLS_MAX, got.len());
        assert_eq!(*got.last().unwrap(), 9069, "newest kept");
        assert!(got.windows(2).all(|p| p[1] == p[0] + 1), "oldest first, no gap");
        assert!(mine(&take_rolls()).is_empty(), "a take empties the list");
        roll(Roll::Hit { by: 77, chance: 5, roll: 5, id: 0 });
        set_rolls(false);
        set_rolls(true);
        assert!(mine(&take_rolls()).is_empty(), "turned off clears the list");
        set_rolls(false);

        set_on(false);
        grant(77, 3);
        assert!(take_grants().is_empty(), "grants off");
        set_on(true);
        grant(77, 3);
        grant(77, 4);
        let g: Vec<_> = take_grants().into_iter().filter(|g| g.0 == 77).collect();
        assert_eq!(g, [(77, 3), (77, 4)]);
        set_on(false);
    }

    /// #143 part 4: the attack IDs. (The state is per thread, so no lock.)
    #[test]
    fn attack_ids() {
        use super::attack::*;
        clear();
        // A gun attack has one ID from the aim to its flight; a throw and a blow are new attacks.
        let a = aim(3);
        assert_eq!((a != 0, aimed(3), flies(3), aimed(4)), (true, a, 0, 0));
        launch(3);
        assert_eq!((aimed(3), flies(3)), (0, a));
        let jam = aim(3);
        assert_eq!((held(3), aimed(3), flies(3)), (jam, 0, a), "a jam: the old bullet still flies");
        let t = throw(3);
        assert_eq!(flies(3), t);
        let b = blow();
        assert_eq!((flies(3), aimed(3)), (t, 0), "a blow takes no place");
        let mut ids = vec![a, jam, t, b];
        ids.dedup();
        assert_eq!(ids.len(), 4);
        assert_eq!((aim(48), aimed(48), flies(48)), (0, 0, 0), "no such soldier");
        // The attack that runs now, also one inside another; nobody (0x30 and up) has none.
        assert_eq!(now(3), 0);
        {
            let _a = run(a);
            assert_eq!((now(3), now(0x2F), now(0x30)), (a, a, 0));
            {
                let _t = run(t);
                assert_eq!(now(3), t);
            }
            assert_eq!(now(3), a);
        }
        assert_eq!(now(3), 0);
        // A dud goes off with the ID of its throw, only for its thrower and only once; a second dud on the tile wins.
        {
            let _a = run(a);
            fuse(500, 3);
            fuse(501, 3);
        }
        {
            let _t = run(t);
            fuse(500, 3);
        }
        assert_eq!((explodes(a), explodes(t), explodes(b)), (true, true, false));
        assert_eq!((blast(500, 4), blast_at(500)), (0, 0), "another soldier's explosion");
        assert_eq!((blast(500, 3), blast_at(500), blast_at(501)), (t, t, 0));
        assert_eq!(blast(501, 3), a);
        assert_eq!((blast(501, 3), blast_at(501), blast_at(500)), (0, 0, t), "a mine there later: no attack, the other tile stays");
        assert_eq!((explodes(a), explodes(t)), (false, true));
        {
            let _b = run(b);
            assert_eq!((blast(500, 3), blast_at(500), explodes(t), explodes(b)), (b, b, false, true), "the newest explosion");
        }
        aim(3);
        clear();
        assert_eq!((aimed(3), flies(3), blast_at(500), explodes(b)), (0, 0, 0, false));
        assert!(aim(3) > b, "the counter goes on");
        clear();
    }
}
