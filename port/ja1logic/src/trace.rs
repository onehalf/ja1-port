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
    /// bullet_damage (op 175): shooter, weapon damage, factor (100 - range fall + roll + aim / 2), result (at least 1).
    Dmg { by: u8, base: i32, factor: i32, dmg: i32 },
    /// hit_location (op 180): target, part (1 head, 2 torso, 3 legs), damage in, damage armour took, damage out.
    Loc { to: u8, part: u8, dmg_in: i32, armour: i32, dmg_out: i32 },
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
