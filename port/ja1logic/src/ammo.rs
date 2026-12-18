//! Mod `ammo_types` (#123 package C, Insert #16361): armour piercing and hollow point rounds. The condition byte of each
//! box in a stack is its type: 11 = armour piercing, 12 = hollow point, every other value = normal. So all types of a
//! calibre share one stack. No retail map, no save and no rule of 1.13b gives an ammo box 11 or 12: a box does not wear
//! (item type bytes +7 and +8 are 0), and the lowest box of the maps is 50 (checked 2026-12-16 on XRA.DAT and 1500 saves).
//!
//! Part 3: a reload takes the last box of the stack, as in 1.13b. So the last box is the mark: the type that loads next.
//! The right click on a pocket opens the inventory in 1.13b and keeps that use; Ctrl + click turns the stack there, and
//! with a mixed stack it goes to the next type.
//!
//! A box of another type on a gun with rounds changes the type (4 AP in a fight). The old rounds stay stored with the gun
//! and load first when it goes back to that type. The entry holds only a number (`number`), the rounds are in `Kept`, and
//! the side file `.GUN` keeps that table.
//!
//! Part 1: the type goes with the box. Four rules of 1.13b lose the byte: a pick-up, the sweep, an item that
//! lands, and a merc who leaves and comes back. Each asks here first; with the switch off each does the same as in 1.13b.
//! The load of a fresh map also changes the bytes of a stack, but only retail boxes lie there (a visited sector comes
//! from its own file, byte for byte).

/// The extra id of `ammo_types`; JA1_AMMO_TYPES=1 or `ammo_types = on` in ja1.cfg; default off.
pub const AMMO_TYPES: u32 = 20;
/// Armour piercing.
pub const AP: u8 = 11;
/// Hollow point.
pub const HP: u8 = 12;

/// Supply (Insert #16361 part 5): two supply crates of 1.13b hold special boxes in place of their rifle boxes: file
/// number, box type, the type of each box. The other special boxes come from the gun dealer (micky.rs).
pub const CRATES: [(i32, u8, &[u8]); 2] = [(17, 0x3C, &[AP, AP, AP]), (42, 0x3D, &[AP, HP, AP, HP, AP])];
/// The special boxes in both.
pub const CRATE_BOXES: u8 = (CRATES[0].2.len() + CRATES[1].2.len()) as u8;

/// An item record of the supply crate `number` (MISC\ITEMnn.BIN): its rifle boxes get their types.
pub fn crate_boxes(number: i32, item: &mut [u8; 12]) {
    for (n, t, kinds) in CRATES {
        if ammo_types_on() && n == number && t == item[0] {
            for (k, &kind) in kinds.iter().enumerate().take(boxes(item)) {
                item[unit(k)] = kind;
            }
        }
    }
}

/// Is mod `ammo_types` on?
#[inline]
pub fn ammo_types_on() -> bool {
    crate::fanfix::extra_on(AMMO_TYPES)
}

/// Is the item an ammo box (the ammo column of the weapon table)?
pub fn is_box(item: u8) -> bool {
    matches!(item, 0x36..=0x39 | 0x3B..=0x3D)
}

/// Is the byte one of the two special types, whatever the switch is?
fn special(item: u8, cond: u8) -> bool {
    is_box(item) && matches!(cond, AP | HP)
}

/// The type of one box with condition byte `cond`: AP, HP, or 0 = normal (also each other item, and the switch off).
pub fn kind(item: u8, cond: u8) -> u8 {
    if special(item, cond) && ammo_types_on() { cond } else { 0 }
}

/// A pick-up or a sweep of an item that does not wear: 1.13b makes the first unit whole (100).
pub fn picked(item: u8, cond: u8) -> u8 {
    match kind(item, cond) {
        0 => 100,
        k => k,
    }
}

/// An item lands on the floor: 1.13b copies the first condition into each unit with condition 0. A normal box of 0
/// must not take the type of the first one.
pub fn landed(item: u8, first: u8) -> u8 {
    if kind(item, first) != 0 { 100 } else { first }
}

/// Where a merc's kit keeps the byte that goes with him when he leaves the team (guns::left): the type of a box, the
/// mark of a gun.
pub fn left_byte(item: u8) -> usize {
    if is_box(item) { 2 } else { 8 }
}

/// That byte of a box for the table guns::left: the type, whatever the switch is; else 0.
pub fn kept(item: u8, cond: u8) -> u8 {
    if special(item, cond) { cond } else { 0 }
}

/// The type of the rounds in a gun: byte +9 of its entry = 200 + type (211, 212). 1.13b uses +9 only for the third box
/// of a stack, and 18,111 guns of 1,193 saves hold 0 or 100 there (checked 2026-12-16). It is not the bare 11 or 12 of a
/// box, so a place that held a stack before cannot turn the rounds of a gun into a special type.
pub const IN_GUN: u8 = 200;

/// The type of the rounds in the gun `item` with byte +9 `b9`: AP, HP, or 0 = normal (also with the switch off).
pub fn in_gun(item: u8, b9: u8) -> u8 {
    if (1..=14).contains(&item) && stale(b9) { b9 - IN_GUN } else { 0 }
}
/// Is byte +9 the type of the rounds in a gun? A place that 1.13b clears only in part must lose it: the next gun there
/// has normal rounds. Switch off = the byte stays, as in 1.13b.
pub fn stale(b9: u8) -> bool {
    (b9 == IN_GUN + AP || b9 == IN_GUN + HP) && ammo_types_on()
}

/// Byte +9 of a gun after rounds of type `kind` went in. Normal rounds take an old type away; switch off = no change.
pub fn loaded(b9: u8, kind: u8) -> u8 {
    match kind {
        _ if !ammo_types_on() => b9,
        0 if stale(b9) => 0,
        0 => b9,
        k => IN_GUN + k,
    }
}

/// AP for a change of the type in a fight, with the box on the gun.
pub const CHANGE_AP: i32 = 4;
/// Bytes +10 and +11 of a gun with stored rounds: its number, +10 = NUMBER + the high byte. 1.13b has 0 or 100 there (the
/// fourth and the fifth box of a stack; a trap is 150 or 255).
const NUMBER: u8 = 201;
const NUMBERS: usize = (255 - NUMBER as usize) * 256;

/// The number in the bytes +9..+11 of a gun, whatever the switch is.
fn number(b: [u8; 3]) -> Option<u16> {
    (NUMBER..255).contains(&b[1]).then(|| (b[1] - NUMBER) as u16 * 256 + b[2] as u16)
}

/// Bytes +9..+11 of a place that 1.13b clears only in part: the type and the number go. None = nothing to clear.
pub fn cleared(b: [u8; 3]) -> Option<[u8; 3]> {
    let (kind, num) = (stale(b[0]), number(b).is_some() && ammo_types_on());
    (kind || num).then(|| [if kind { 0 } else { b[0] }, if num { 0 } else { b[1] }, if num { 0 } else { b[2] }])
}

/// Rounds that are stored with a gun: its number, the box they fit (a Python has two calibres), the type, how many.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stored {
    pub num: u16,
    pub ammo: u8,
    pub kind: u8,
    pub n: u8,
}

/// A gun in a place that has no room for its bytes +9..+11: the team store (key = the record: type, rounds, condition),
/// or the kit of a merc who left (key = 0, profile, place).
pub type Away = ([u8; 3], [u8; 3]);

/// What the records of 1.13b have no room for.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kept {
    pub stored: Vec<Stored>,
    pub away: Vec<Away>,
}

/// None until the front-end starts or loads a game (gunsave.rs), or the switch is on and a gun needs it.
static KEPT: std::sync::Mutex<Option<Kept>> = std::sync::Mutex::new(None);

fn kept_lock() -> std::sync::MutexGuard<'static, Option<Kept>> {
    KEPT.lock().unwrap_or_else(|e| e.into_inner())
}

/// The table for the side file or a copy of the world.
pub fn table() -> Kept {
    kept_lock().clone().unwrap_or_default()
}

/// The table of a new or a loaded game, or of a copy that goes back.
pub fn table_set(k: Kept) {
    *kept_lock() = Some(k);
}

impl Kept {
    /// `n` rounds go to the gun with bytes `b`, which gets a number when it has none.
    fn store(&mut self, b: &mut [u8; 3], ammo: u8, kind: u8, n: u8) {
        let num = number(*b).or_else(|| (0..NUMBERS as u16).find(|&x| self.stored.iter().all(|s| s.num != x)));
        let Some(num) = num else { return };
        (b[1], b[2]) = (NUMBER + (num >> 8) as u8, num as u8);
        match self.stored.iter_mut().find(|s| (s.num, s.ammo, s.kind) == (num, ammo, kind)) {
            Some(s) => s.n = s.n.saturating_add(n),
            None => self.stored.push(Stored { num, ammo, kind, n }),
        }
    }

    /// The stored rounds of one type leave the table; a gun with nothing left loses its number.
    fn take(&mut self, b: &mut [u8; 3], ammo: u8, kind: u8) -> Option<u8> {
        let num = number(*b)?;
        let n = self.stored.iter().position(|s| (s.num, s.ammo, s.kind) == (num, ammo, kind)).map(|i| self.stored.remove(i).n);
        if self.stored.iter().all(|s| s.num != num) {
            (b[1], b[2]) = (0, 0);
        }
        n
    }

    /// The table for a save with the team store `stash`: without the guns that left the store in another way (sold), and
    /// without their rounds. The base type counts, because a switch can show a gun of ours as its base gun.
    pub fn for_store(mut self, stash: &[[u8; 3]]) -> Kept {
        let base = |r: &[u8; 3]| (crate::guns::from_store(r[0]).0, r[1], r[2]);
        let mut there: Vec<_> = stash.iter().map(base).collect();
        let mut gone = vec![];
        self.away.retain(|(key, b)| {
            let at = there.iter().position(|r| *r == base(key));
            at.map(|i| there.swap_remove(i));
            let stays = key[0] == 0 || at.is_some();
            if !stays {
                gone.extend(number(*b));
            }
            stays
        });
        self.stored.retain(|s| !gone.contains(&s.num));
        self
    }
}

/// Does the box `box_` (its entry) change the type of a gun that holds rounds? `b9` = byte +9 of the gun `item`.
pub fn changes(item: u8, b9: u8, box_: &[u8; 12]) -> bool {
    ammo_types_on() && is_box(box_[0]) && next(box_) != in_gun(item, b9)
}

/// Rounds of type `kind` for the box `ammo` go into a gun with bytes +9..+11 `b` and `rounds` rounds, which fit `ammo` too:
/// the rounds in the gun are stored, and stored rounds of the new type load before a box. The answer: how many rounds
/// come from the store of the gun; None = a whole box.
pub fn load(b: &mut [u8; 3], rounds: u8, ammo: u8, kind: u8) -> Option<u8> {
    if !ammo_types_on() {
        return None;
    }
    let mut lock = kept_lock();
    let k = lock.get_or_insert_with(Kept::default);
    if rounds as i8 > 0 {
        let old = if stale(b[0]) { b[0] - IN_GUN } else { 0 };
        k.store(b, ammo, old, rounds);
    }
    b[0] = loaded(b[0], kind);
    k.take(b, ammo, kind)
}

/// The type of the rounds for the box `ammo` that are stored with a gun: the one that loads when no box is left.
pub fn stored(b: [u8; 3], ammo: u8) -> Option<u8> {
    let num = number(b).filter(|_| ammo_types_on())?;
    kept_lock().iter().flat_map(|k| &k.stored).filter(|s| s.num == num && s.ammo == ammo).map(|s| s.kind).min()
}

/// The gun with bytes +9..+11 `b` goes to a place with the key `key` (see `Away`). With the switch off too: a later run
/// with the switch on has its rounds again.
pub fn put_away(key: [u8; 3], b: [u8; 3]) {
    let mut lock = kept_lock();
    if lock.is_none() && !ammo_types_on() {
        return;
    }
    let kind = if b[0] == IN_GUN + AP || b[0] == IN_GUN + HP { b[0] } else { 0 };
    let num = if number(b).is_some() { [b[1], b[2]] } else { [0; 2] };
    if (kind, num) != (0, [0; 2]) {
        lock.get_or_insert_with(Kept::default).away.push((key, [kind, num[0], num[1]]));
    }
}

/// The bytes +9..+11 of the gun that comes back from the place `key`; None = a gun with normal rounds and nothing stored.
pub fn take_back(key: [u8; 3]) -> Option<[u8; 3]> {
    if !ammo_types_on() {
        return None;
    }
    let mut lock = kept_lock();
    let away = &mut lock.as_mut()?.away;
    away.iter().position(|a| a.0 == key).map(|i| away.remove(i).1)
}

/// Byte +9 (the type of the rounds) of the gun in the team store with the record `key`; None = normal rounds.
pub fn store_byte(key: [u8; 3]) -> Option<u8> {
    kept_lock().as_ref()?.away.iter().find(|a| a.0 == key && ammo_types_on()).map(|a| a.1[0])
}

/// Merc `p` leaves with the gun in place `i` of his kit. 1.13b fills it with normal rounds when he comes back, so special
/// rounds in it go to the stored ones.
pub fn gun_left(p: u8, i: u8, ammo: u8, rounds: u8, mut b: [u8; 3]) {
    if let Some(k) = kept_lock().as_mut() {
        k.away.retain(|a| a.0 != [0, p, i]);
        if (b[0] == IN_GUN + AP || b[0] == IN_GUN + HP) && rounds as i8 > 0 {
            let kind = b[0] - IN_GUN;
            k.store(&mut b, ammo, kind, rounds);
        }
    }
    b[0] = 0;
    put_away([0, p, i], b);
}

/// Where a 12-byte entry keeps the condition byte of box `k` of its stack (0 = the first).
fn unit(k: usize) -> usize {
    if k == 0 { 2 } else { 7 + k }
}

/// The number of boxes in the stack `e`, 0 = no stack of ammo boxes.
fn boxes(e: &[u8; 12]) -> usize {
    if is_box(e[0]) && e[1] <= 5 { e[1] as usize } else { 0 }
}

/// The type that the stack `e` loads next (the mark): a reload takes the last box.
pub fn next(e: &[u8; 12]) -> u8 {
    match boxes(e) {
        0 => 0,
        n => kind(e[0], e[unit(n - 1)]),
    }
}

/// The types in the stack `e` with their boxes, in the order in which they load (Ctrl + click goes the other way round).
pub fn types(e: &[u8; 12]) -> Vec<(u8, usize)> {
    let mut out: Vec<(u8, usize)> = Vec::new();
    for k in (0..boxes(e)).rev() {
        let t = kind(e[0], e[unit(k)]);
        match out.iter_mut().find(|o| o.0 == t) {
            Some(o) => o.1 += 1,
            None => out.push((t, 1)),
        }
    }
    out
}

/// The entry that the next item box shows: the box (host op 231) gets only the numbers of 1.13b.
static CARD: std::sync::Mutex<[u8; 12]> = std::sync::Mutex::new([0; 12]);

/// The next item box shows the entry `e` (0 = not a place of its own, for example an attachment).
pub fn show(e: [u8; 12]) {
    if ammo_types_on() {
        *CARD.lock().unwrap_or_else(|p| p.into_inner()) = e;
    }
}

/// The entry of this item box, one time; 0 = none, or the switch is off.
pub fn card() -> [u8; 12] {
    if ammo_types_on() { std::mem::take(&mut *CARD.lock().unwrap_or_else(|p| p.into_inner())) } else { [0; 12] }
}

/// The condition that the item box shows and says: a special box is whole, its 11 or 12 is the type.
pub fn whole(item: u8, cond: i32) -> i32 {
    if u8::try_from(cond).is_ok_and(|c| kind(item, c) != 0) { 100 } else { cond }
}

/// Turns the stack by one box, as Ctrl + click does in 1.13b: the first box becomes the last one.
fn turn(e: &mut [u8; 12], n: usize) {
    let first = e[unit(0)];
    for k in 1..n {
        e[unit(k - 1)] = e[unit(k)];
    }
    e[unit(n - 1)] = first;
}

/// Marks the type `kind` in the stack `e`: the stack turns until a box of it is the last one. A stack without that type
/// stays as it is, and so does each stack of one type.
pub fn mark(e: &mut [u8; 12], want: u8) {
    let n = boxes(e);
    if (0..n).any(|k| kind(e[0], e[unit(k)]) == want) {
        while next(e) != want {
            turn(e, n);
        }
    }
}

/// Ctrl + click on a stack with more than one type marks the next type in it. false = one type: 1.13b turns by one box.
pub fn mark_next(e: &mut [u8; 12]) -> bool {
    let (n, old) = (boxes(e), next(e));
    if (0..n).all(|k| kind(e[0], e[unit(k)]) == old) {
        return false;
    }
    while next(e) == old {
        turn(e, n);
    }
    true
}

/// The damage of a bullet in percent: armour piercing 90, hollow point 130.
pub fn damage_percent(kind: u8) -> i32 {
    match kind {
        AP => 90,
        HP => 130,
        _ => 100,
    }
}

/// What one piece of armour stops of a bullet: half (at least 1) of an armour piercing one, double of a hollow point.
pub fn absorbed(kind: u8, a: i32) -> i32 {
    match kind {
        AP => (a + 1) / 2,
        HP => a * 2,
        _ => a,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Part 5: the rifle boxes of the crates of sectors 18 and 43 get their types, and nothing else does; off = 1.13b.
    #[test]
    fn the_crates_hold_special_boxes() {
        let go = |number: i32, t: u8, n: u8| {
            let mut e = [t, n, 100, 0, 0, 0, 255, 0, 0, 0, 0, 0];
            crate_boxes(number, &mut e);
            e
        };
        let raw = |t: u8, n: u8| [t, n, 100, 0, 0, 0, 255, 0, 0, 0, 0, 0];
        with(true, || {
            assert_eq!(go(17, 0x3C, 3), [0x3C, 3, AP, 0, 0, 0, 255, 0, AP, AP, 0, 0]);
            assert_eq!(go(42, 0x3D, 5), [0x3D, 5, AP, 0, 0, 0, 255, 0, HP, AP, HP, AP]);
            assert_eq!(types(&go(42, 0x3D, 5)), [(AP, 3), (HP, 2)]);
            assert_eq!(go(42, 0x3D, 2)[8..], [HP, 0, 0, 0], "not more than there are");
            for (n, t, c) in [(17, 0x3B, 5), (17, 0x3D, 3), (42, 0x3C, 3), (35, 0x39, 2), (18, 0x3C, 3), (42, 0x0B, 1)] {
                assert_eq!(go(n, t, c), raw(t, c));
            }
        });
        with(false, || assert_eq!((go(17, 0x3C, 3), go(42, 0x3D, 5)), (raw(0x3C, 3), raw(0x3D, 5))));
        assert_eq!(CRATE_BOXES, 8);
    }

    /// Part 4: the item box gets its entry one time, the types in loading order and 100 % for a special box; off = nothing.
    #[test]
    fn the_card_of_a_stack() {
        let _l = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let e = [0x38, 5, AP, 0, 0, 0, 0, 0, 100, HP, AP, HP];
        crate::fanfix::extra_set(1 << (AMMO_TYPES - 1));
        show(e);
        let on = (card(), card(), types(&e), [whole(0x38, 11), whole(0x38, 12), whole(0x38, 50), whole(0x38, -11), whole(3, 11)]);
        crate::fanfix::extra_set(0);
        show(e);
        let off = (card(), types(&e), whole(0x38, 11));
        assert_eq!(on, (e, [0; 12], vec![(HP, 2), (AP, 2), (0, 1)], [100, 100, 50, -11, 11]));
        assert_eq!(off, ([0; 12], vec![(0, 5)], 11));
    }

    /// Part 3: the last box is the mark; a mark turns the stack and loses no box; normal boxes keep their order.
    #[test]
    fn the_mark_is_the_last_box() {
        let stack = |c: &[u8]| {
            let mut e = [0u8; 12];
            (e[0], e[1]) = (0x38, c.len() as u8);
            c.iter().enumerate().for_each(|(k, &b)| e[if k == 0 { 2 } else { 7 + k }] = b);
            e
        };
        with(true, || {
            assert_eq!([&[][..], &[AP], &[AP, 100], &[100, 90, 80, 70, HP]].map(|c| next(&stack(c))), [0, AP, 0, HP]);
            let marked = |c: &[u8], k: u8| {
                let mut e = stack(c);
                mark(&mut e, k);
                e
            };
            assert_eq!(marked(&[AP, 100, 90, HP, 80], AP), stack(&[100, 90, HP, 80, AP]));
            assert_eq!(marked(&[AP, 100, 90, HP, 80], HP), stack(&[80, AP, 100, 90, HP]));
            assert_eq!(marked(&[100, 90, 80], AP), stack(&[100, 90, 80]), "no such type");
            assert_eq!(marked(&[100, 90, 80], 0), stack(&[100, 90, 80]), "normal boxes do not move");
            let mut e = stack(&[AP, 100, 90, HP]);
            let seen: Vec<u8> = (0..4).map(|_| { assert!(mark_next(&mut e)); next(&e) }).collect();
            assert_eq!(seen, [AP, 0, HP, AP]);
            assert!(!mark_next(&mut stack(&[AP, AP])) && !mark_next(&mut stack(&[100, 90])) && !mark_next(&mut stack(&[])));
            let mut gun = stack(&[AP, 100]);
            gun[0] = 3;
            assert!(!mark_next(&mut gun) && next(&gun) == 0);
            assert_eq!([0, 100, 211, 212].map(|b| [0, AP, HP].map(|k| loaded(b, k))),
                       [[0, 211, 212], [100, 211, 212], [0, 211, 212], [0, 211, 212]]);
        });
        with(false, || {
            assert_eq!([0, 100, 211].map(|b| [0, AP].map(|k| loaded(b, k))), [[0, 0], [100, 100], [211, 211]]);
            assert!(!mark_next(&mut stack(&[AP, 100])));
        });
    }

    /// Part 3: the number of a gun, a place that 1.13b clears only in part, and a gun in a place with no room for its bytes.
    #[test]
    fn the_number_of_a_gun() {
        with(true, || {
            assert_eq!([[0, 200, 9], [0, 201, 9], [0, 254, 255], [0, 255, 0], [0, 100, 100], [0, 150, 0]].map(number),
                       [None, Some(9), Some(53 * 256 + 255), None, None, None]);
            assert_eq!([[100, 100, 100], [211, 100, 7], [0, 201, 7], [212, 203, 0]].map(cleared),
                       [None, Some([0, 100, 7]), Some([0, 0, 0]), Some([0, 0, 0])]);
            let mut k = Kept { stored: (0..300).map(|num| Stored { num, ammo: 1, kind: 0, n: 1 }).collect(), away: vec![] };
            let mut b = [0, 100, 100];
            k.store(&mut b, 0x38, AP, 250);
            assert_eq!((b, number(b)), ([0, 202, 44], Some(300)));
            k.store(&mut b, 0x38, AP, 9);
            assert_eq!((k.take(&mut b, 0x39, AP), k.take(&mut b, 0x38, HP), b), (None, None, [0, 202, 44]));
            assert_eq!((k.take(&mut b, 0x38, AP), b, k.stored.len()), (Some(255), [0, 0, 0], 300));

            table_set(Kept::default());
            put_away([3, 4, 80], [100, 100, 100]);
            assert!(table().away.is_empty(), "a normal gun");
            put_away([3, 4, 80], [211, 100, 100]);
            put_away([3, 4, 80], [0, 201, 5]);
            assert_eq!((take_back([3, 5, 80]), take_back([3, 4, 80]), take_back([3, 4, 80]), take_back([3, 4, 80])),
                       (None, Some([211, 0, 0]), Some([0, 201, 5]), None));
            // A merc leaves: the special rounds in the gun are stored; normal ones come back with 1.13b's full gun.
            gun_left(6, 1, 0x38, 5, [212, 100, 100]);
            gun_left(6, 0, 0x38, 5, [0, 0, 0]);
            assert_eq!(table().stored, [Stored { num: 0, ammo: 0x38, kind: HP, n: 5 }]);
            assert_eq!(table().away, [([0, 6, 1], [0, 201, 0])]);
            gun_left(6, 1, 0x38, 5, [0, 0, 0]);
            assert!(table().away.is_empty(), "he leaves again with another gun");
            put_away([3, 4, 80], [211, 0, 0]);
        });
        with(false, || {
            assert_eq!((cleared([211, 201, 7]), take_back([3, 4, 80]), stored([0, 201, 0], 0x38)), (None, None, None));
            put_away([3, 6, 80], [212, 201, 0]);
            assert_eq!(table().away.len(), 2, "a run with the switch off keeps the rounds");
            *kept_lock() = None;
            put_away([3, 6, 80], [212, 201, 0]);
            gun_left(6, 1, 0x38, 5, [212, 100, 100]);
            assert!(kept_lock().is_none(), "the rules alone do what 1.13b does");
        });
    }

    /// Part 2: only 211 and 212 on a gun are a type, and only with the switch on.
    #[test]
    fn rounds_in_a_gun_and_their_effect() {
        for on in [true, false] {
            with(on, || {
                assert_eq!((0..=255u8).filter(|&b| stale(b)).collect::<Vec<_>>(), if on { vec![211, 212] } else { vec![] });
                for t in 0..=255u8 {
                    for b in 0..=255u8 {
                        let want = if on && (1..=14).contains(&t) && (b == 211 || b == 212) { b - 200 } else { 0 };
                        assert_eq!(in_gun(t, b), want, "on {on}, item {t}, byte {b}");
                    }
                }
            });
        }
        assert_eq!([0, AP, HP].map(damage_percent), [100, 90, 130]);
        assert_eq!([0, AP, HP].map(|k| [0, 1, 7, 10].map(|a| absorbed(k, a))), [[0, 1, 7, 10], [0, 1, 4, 5], [0, 2, 14, 20]]);
    }

    /// Runs `f` with the switch on or off; the other extras are off.
    fn with(on: bool, f: impl FnOnce()) {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old = crate::fanfix::extra_mask();
        crate::fanfix::extra_set(if on { 1 << (AMMO_TYPES - 1) } else { 0 });
        f();
        crate::fanfix::extra_set(old);
    }

    #[test]
    fn only_11_and_12_on_an_ammo_box_are_a_type() {
        let boxes = [0x36u8, 0x37, 0x38, 0x39, 0x3B, 0x3C, 0x3D];
        with(true, || {
            for t in 0..=255u8 {
                assert_eq!(is_box(t), boxes.contains(&t));
                for c in 0..=255u8 {
                    let k = if boxes.contains(&t) && (c == 11 || c == 12) { c } else { 0 };
                    let want = (k, if k == 0 { 100 } else { k }, if k == 0 { c } else { 100 }, k);
                    assert_eq!((kind(t, c), picked(t, c), landed(t, c), kept(t, c)), want, "item {t} byte {c}");
                }
            }
        });
        with(false, || {
            for c in 0..=255u8 {
                assert_eq!((kind(0x38, c), picked(0x38, c), landed(0x38, c)), (0, 100, c));
            }
            assert_eq!((kept(0x38, AP), kept(0x38, HP), kept(0x38, 100)), (11, 12, 0), "the table keeps the type");
        });
        assert_eq!(crate::fanfix::EXTRA_KEYS[AMMO_TYPES as usize - 1], "ammo_types");
    }
}
