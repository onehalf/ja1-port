//! Port fix P30 (#2 row 75): a fire order that comes while the merc's last attack still runs.
//!
//! 1.13b takes the click: TacticalClick 0x59C14 writes attack stage 1 (+0x1BE) and the tile +0xDC over the attack that
//! runs. Two later steps of the first shot then delete the new order: LaunchProjectile 0x58DE4 clears the stage
//! (0x58E8C) when the bullet leaves, and ShotEnd clears the tile +0xDC when it lands. At some times Fire gun also takes
//! the AP of the new order and no second bullet comes. With P30 the front-end keeps the order, one per merc, and gives it
//! to the library after the first attack ended. A later fire order of the merc takes the place of the kept one; any other
//! order of the merc drops it (`Hover::lib`), and so do the end of the turn and a quick restore.
use std::cell::RefCell;

/// A kept order waits at most this many ticks (3 s) for its turn; then it goes to the library as it is (a stage byte
/// that no attack clears must not hold the order for ever). The time of an enemy's interrupt does not count.
pub const MAX_WAIT: i32 = 300;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Order {
    /// The tile, and the soldier on it at the click (0x40 = nobody).
    pub tile: i32,
    pub target: u8,
    /// The aim clicks (+0x1FD).
    pub aim: i32,
    /// The item in the hand and its mark byte (+0x00, +0x08), the merc's tile, the sector and the fight flag at the
    /// click: another value drops the order.
    pub item: u8,
    pub mark: u8,
    pub from: i32,
    pub sector: u8,
    pub combat: u8,
    pub age: i32,
}

impl Order {
    /// The hand item, its mark byte, the merc's tile, the sector and the fight flag are those of the click.
    pub fn same(&self, now: (u8, u8, i32, u8, u8)) -> bool {
        now == (self.item, self.mark, self.from, self.sector, self.combat)
    }
    /// The order waits: the attack (or anything in flight: `busy`) runs, or the merc's animation takes no order.
    pub fn waits(&self, attack: bool, busy: i32, acts: bool) -> bool {
        self.age < MAX_WAIT && (attack || busy > 0 || !acts)
    }
    /// The target (`now` = who is on the tile, with health `hp`) is still there and alive; an empty tile is still empty.
    pub fn target_there(&self, now: u8, hp: i32) -> bool {
        now == self.target && (now >= 0x30 || hp > 0)
    }
}

/// A merc who is there, with 15 health or more, and a gun that is not jammed (its rounds byte is below 0 then).
pub fn can_fire(in_play: u8, hp: i32, rounds: i32) -> bool {
    in_play != 0 && hp >= 15 && rounds >= 0
}

/// An attack of a merc runs (`Hover::in_attack`): its stage and flight bytes, the bullets still to come, the active slot.
pub fn attack_runs(stage: u8, flight: u8, queued: usize, active: bool) -> bool {
    stage != 0 || flight == 3 || queued > 0 || active
}

/// Slot `slot` keeps orders: a merc with the weapon `item` in the hand (class 0x95 = the other items that fire).
pub fn can_keep(slot: usize, item: u8, class: u8) -> bool {
    slot < 8 && ((1..=0x10).contains(&item) || class == 0x95)
}

thread_local! {
    static KEPT: RefCell<[Option<Order>; 8]> = const { RefCell::new([None; 8]) };
}

pub fn get(slot: usize) -> Option<Order> {
    KEPT.with(|k| k.borrow().get(slot).copied().flatten())
}

pub fn set(slot: usize, o: Option<Order>) {
    KEPT.with(|k| {
        if let Some(p) = k.borrow_mut().get_mut(slot) {
            *p = o;
        }
    })
}

/// Drops the order of `slot`.
pub fn drop_slot(slot: i32) {
    if (0..8).contains(&slot) && get(slot as usize).is_some() {
        crate::elog!("shot order dropped {}", slot);
        set(slot as usize, None);
    }
}

/// Drops every order (a new game world, a quick restore, the end of the turn).
pub fn clear() {
    KEPT.with(|k| *k.borrow_mut() = [None; 8]);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Insert #17281 part 5: each sign of a running attack counts alone; only mercs with a weapon keep an order.
    #[test]
    fn the_signs_of_a_running_attack() {
        assert!(!attack_runs(0, 2, 0, false));
        for (stage, flight, queued, active) in [(1, 0, 0, false), (2, 0, 0, false), (0, 3, 0, false), (0, 0, 2, false), (0, 0, 0, true)] {
            assert!(attack_runs(stage, flight, queued, active), "{stage} {flight} {queued} {active}");
        }
        let keep = [(0, 1, 0), (7, 0x10, 0), (3, 0x40, 0x95), (8, 1, 0), (8, 0x40, 0x95), (3, 0x11, 0), (3, 0, 0x94)];
        assert_eq!(keep.map(|(s, i, c)| can_keep(s, i, c)), [true, true, true, false, false, false, false]);
    }

    /// Insert #17281 part 5: what drops a kept order, and what holds it.
    #[test]
    fn the_rules_of_a_kept_order() {
        let q = Order { tile: 9, target: 43, aim: 2, item: 3, mark: 1, from: 700, sector: 5, combat: 1, age: 0 };
        assert!(q.same((3, 1, 700, 5, 1)));
        for other in [(4, 1, 700, 5, 1), (3, 0, 700, 5, 1), (3, 1, 701, 5, 1), (3, 1, 700, 6, 1), (3, 1, 700, 5, 0)] {
            assert!(!q.same(other), "{other:?}");
        }
        assert_eq!([(1, 15, 0), (0, 75, 5), (1, 14, 5), (1, 75, -1)].map(|(a, b, c)| can_fire(a, b, c)), [true, false, false, false]);
        assert_eq!([(true, 0, true), (false, 1, true), (false, 0, false), (false, 0, true)].map(|(a, b, c)| q.waits(a, b, c)), [true, true, true, false]);
        assert!(Order { age: MAX_WAIT - 1, ..q }.waits(true, 0, true) && !Order { age: MAX_WAIT, ..q }.waits(true, 0, true));
        assert_eq!([(43, 1), (43, 0), (43, -5), (42, 75), (0x40, 0)].map(|(a, b)| q.target_there(a, b)), [true, false, false, false, false]);
        assert!(Order { target: 0x40, ..q }.target_there(0x40, 0) && Order { target: 0x30, ..q }.target_there(0x30, 0));
    }

    #[test]
    fn one_order_per_merc() {
        let q = Order { tile: 9, target: 43, aim: 2, item: 3, mark: 1, from: 700, sector: 5, combat: 1, age: 0 };
        clear();
        set(2, Some(q));
        set(7, Some(q));
        set(8, Some(q));
        assert_eq!((get(2), get(3), get(8)), (Some(q), None, None));
        drop_slot(-1);
        drop_slot(8);
        drop_slot(2);
        assert_eq!((get(2), get(7)), (None, Some(q)));
        clear();
        assert_eq!(get(7), None);
    }
}
