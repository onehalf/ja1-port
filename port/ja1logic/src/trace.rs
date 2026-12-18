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
    Hit { by: u8, chance: i32, roll: i32 },
    /// Mod gun_roles: the same for the 2nd and later pellets of a shotgun shot.
    Pellet { by: u8, chance: i32, roll: i32 },
    /// bullet_damage (op 175): shooter, weapon damage, factor (100 - range fall + roll + aim / 2), result (at least 1).
    Dmg { by: u8, base: i32, factor: i32, dmg: i32 },
    /// hit_location (op 180): target, part (1 head, 2 torso, 3 legs), damage in, damage armour took, damage out.
    Loc { to: u8, part: u8, dmg_in: i32, armour: i32, dmg_out: i32 },
    /// gun_jam (op 68) step 5: the gun in hand jams: merc, item row of the gun, its condition.
    Jam { by: u8, gun: u8, cond: i32 },
    /// gun_jam step 3: a try to clear the jam, and whether it worked.
    Unjam { by: u8, gun: u8, cond: i32, ok: bool },
    /// Launch step 3 of a thrown item: thrower, item type, target tile.
    Throw { by: u8, item: u8, tile: i32 },
    /// Projectile impact step 2 "Explosive": the thrown item did not go off; it lies on the tile.
    Dud { by: u8, item: u8, tile: i32 },
    /// Explode (op 90): the thrower (0x30 and up = nobody), the tile, the kind (2, 3 explosion, 4..9 gas and stun).
    Blast { by: u8, tile: i32, kind: i32 },
    /// Red drum (barrels.rs): it goes off now: who started it (0x30 and up = nobody), its tile, by a shot or by a blast.
    Barrel { by: u8, tile: i32, shot: bool },
    /// Blast tile: a soldier in the blast: damage before armour, stun, the item in hand and its condition before and after.
    Blasted { to: u8, kind: i32, dmg: i32, stun: i32, item: u8, cond: (i32, i32) },
    /// Fire gun after step 5 (Insert #16426 part 2): one attack with a gun. `gun` = item row of the gun in hand
    /// (attack.rs hand_row), `round` = the type of its rounds (ammo.rs in_gun), `mode` 0 single, 1 burst, 2 pellets,
    /// `n` = bullets or pellets, `aim` = aim clicks, `chance` = the chance of the first bullet, `from` / `at` = tiles,
    /// `target` = the soldier on `at` (0xFF = nobody), `dist` = tile distance, `ap` = AP before the shot's spend,
    /// `cost` = the AP of that spend, `rounds` / `cond` = the gun's rounds and condition at the record.
    Fire { by: u8, gun: u8, round: u8, mode: u8, n: u8, aim: i32, chance: i32, from: i32, at: i32, target: u8, dist: i32, ap: i32, cost: i32, rounds: i32, cond: i32 },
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
        roll(Roll::Hit { by: 77, chance: 1, roll: 1 });
        assert!(take_rolls().is_empty(), "off: no record, take gives nothing");
        set_rolls(true);
        for i in 0..70 {
            roll(Roll::Hit { by: 77, chance: 9000 + i, roll: 50 });
        }
        let got = mine(&take_rolls());
        assert!(got.len() <= ROLLS_MAX && got.len() >= ROLLS_MAX - 4, "cap {}: {}", ROLLS_MAX, got.len());
        assert_eq!(*got.last().unwrap(), 9069, "newest kept");
        assert!(got.windows(2).all(|p| p[1] == p[0] + 1), "oldest first, no gap");
        assert!(mine(&take_rolls()).is_empty(), "a take empties the list");
        roll(Roll::Hit { by: 77, chance: 5, roll: 5 });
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
}
