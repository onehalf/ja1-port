//! #123 (Insert #16297 parts 3 and 5): the side file `.GUN` of a save. It holds what the save of 1.13b has no room for:
//! - the campaign seed of mod `more_guns` (ja1logic guns::campaign), which picks the new guns on the maps. A new game takes
//!   it from the clock; a save with no seed (an old one) gets the FNV of its own bytes, so each load of that save gives
//!   the same maps.
//! - the marks of our guns in the team store. The save itself holds the record of the base gun. A run with a switch off
//!   keeps the marks that it does not show (`HIDDEN`).
//! - the marks of the guns of each merc who left the team (guns::left). His profile holds only the types.
//! - the visit of the gun dealer (mod `micky`, micky::Visit): what is left of his goods.
//! - the sure finds of mod `more_guns` that lie on a map or that the player got (guns::finds_done). A run with the switch
//!   off keeps them, and the seed with them.
//! - the rounds of mod `ammo_types` (ammo::Kept): those that are stored with a gun, and the type and number of the guns in
//!   the store and of mercs who left.
//!
//! Layout: the magic, u16 version, u64 FNV-1a of the save bytes, u32 seed (0 = none); from version 2 u16 n and n marks of
//! 3 bytes (u16 = the number of the record in the save's store, u8 = byte +8 of the gun); from version 3 u8 n
//! and n mercs of 11 bytes (u8 = profile, 10 x byte +8); version 4 = version 3 + u16 day and the 4 goods of the visit (a
//! file with no visit stays version 3); version 5 = version 3 + u8 0 or 1 and the 6 bytes of a visit, u16 n and n stored
//! rounds of 5 bytes (u16 = the number of the gun, box type, round type, count), u16 n and n guns of 6 bytes (ammo::Away);
//! a file with no such rounds stays version 3 or 4; version 6 = version 5 with 2 more bytes in the visit (the type of his
//! ammo box, the special boxes that he sold), only when one of them is not 0;
//! version 7 = version 6 with u32 finds at the end, only when they are not 0. Written with `more_guns` or `micky` on, or with something to keep. A game that never
//! had a gun of ours has no file with the switches off.
use ja1logic::ammo::{table, table_set, Kept, Stored};
use ja1logic::guns::{campaign, campaign_set, finds_done, finds_set, FIND_BITS, kept_mark, left, left_set, more_guns_on, store_type};
use ja1logic::micky::{micky_on, visit, visit_set, Visit};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

const MAGIC: &[u8; 6] = b"JA1GUN";
const VERSION: u16 = 7;
/// The size of version 1, and where the marks start from version 2 on.
const SIZE: usize = 6 + 2 + 8 + 4;

/// The side file of the save at `save`: the same name with the extension GUN (DAY.SAV -> DAY.GUN).
pub fn side_path(save: &Path) -> PathBuf {
    save.with_extension("GUN")
}

/// The guns of ours in the store that the switches of this run show as base guns (Insert #16326 part 12): the record of
/// the base gun and byte +8. The next save writes their marks again, so they are ours again with the switch on.
static HIDDEN: Mutex<Vec<([u8; 3], u8)>> = Mutex::new(Vec::new());

fn hidden_lock() -> MutexGuard<'static, Vec<([u8; 3], u8)>> {
    HIDDEN.lock().unwrap_or_else(|e| e.into_inner())
}

/// The table for a copy of the world (sidesave::State).
pub fn hidden() -> Vec<([u8; 3], u8)> {
    hidden_lock().clone()
}

/// The table of a new or a loaded game, or of a copy that goes back.
pub fn hidden_set(v: Vec<([u8; 3], u8)>) {
    *hidden_lock() = v;
}

/// The marks of the store's records `stash` (guns.rs `store_type`): the number of the record in the save, byte +8. Each
/// gun of `hidden` marks one base gun with its rounds and condition; a gun that is not in the store any more marks none.
fn marks(stash: &[[u8; 3]], hidden: &[([u8; 3], u8)]) -> Vec<(u16, u8)> {
    let mut v = crate::world::saved_stash(stash);
    for (gun, m) in hidden {
        if let Some(x) = v.iter_mut().find(|x| x.1 == 0 && x.0 == *gun) {
            x.1 = *m;
        }
    }
    v.iter().enumerate().filter(|(_, x)| x.1 != 0).map(|(i, x)| (i as u16, x.1)).collect()
}

/// What a side file holds.
#[derive(Debug, Default, PartialEq)]
struct Side {
    seed: u32,
    marks: Vec<(u16, u8)>,
    left: Vec<(u8, [u8; 10])>,
    visit: Option<Visit>,
    ammo: Kept,
    finds: u32,
}

/// Does this run use the campaign seed?
fn seeded() -> bool {
    more_guns_on() || micky_on()
}

/// The seed and the finds of a loaded game, or of a copy that goes back. The seed counts when this run uses it, or when
/// finds hang on it: the places of the other finds come from it when the switch is on again.
pub fn campaign_back(seed: u32, finds: u32) {
    finds_set(finds);
    if seeded() || finds != 0 {
        campaign_set(seed);
    }
}

fn side_bytes(save: &[u8], seed: u32, marks: &[(u16, u8)], left: &[(u8, [u8; 10])], visit: Option<Visit>, ammo: &Kept, finds: u32) -> Vec<u8> {
    let rounds = *ammo != Kept::default();
    let mut v = MAGIC.to_vec();
    let special = finds != 0 || visit.is_some_and(|x| (x.kind, x.sold) != (0, 0));
    v.extend((if finds != 0 { VERSION } else if special { 6 } else if rounds { 5 } else { 3 + visit.is_some() as u16 }).to_le_bytes());
    v.extend(crate::dayloop::fnv(save).to_le_bytes());
    v.extend(seed.to_le_bytes());
    v.extend((marks.len() as u16).to_le_bytes());
    for &(i, m) in marks {
        v.extend(i.to_le_bytes());
        v.push(m);
    }
    v.push(left.len() as u8);
    for (p, m) in left {
        v.push(*p);
        v.extend(m);
    }
    if rounds || special {
        v.push(visit.is_some() as u8);
    }
    if let Some(x) = visit {
        v.extend(x.day.to_le_bytes());
        v.extend(x.goods);
        if special {
            v.extend([x.kind, x.sold]);
        }
    }
    if rounds || special {
        v.extend((ammo.stored.len() as u16).to_le_bytes());
        for s in &ammo.stored {
            v.extend(s.num.to_le_bytes());
            v.extend([s.ammo, s.kind, s.n]);
        }
        v.extend((ammo.away.len() as u16).to_le_bytes());
        for (key, b) in &ammo.away {
            v.extend(key);
            v.extend(b);
        }
    }
    if finds != 0 {
        v.extend(finds.to_le_bytes());
    }
    v
}

/// The contents of the side file `b`; None = not a side file of the save bytes `save`.
fn parse(save: &[u8], b: &[u8]) -> Option<Side> {
    if b.get(..6)? != MAGIC || b.get(8..16)? != crate::dayloop::fnv(save).to_le_bytes() {
        return None;
    }
    let version = u16::from_le_bytes(b.get(6..8)?.try_into().ok()?);
    let seed = u32::from_le_bytes(b.get(16..SIZE)?.try_into().ok()?);
    let (mut marks, mut left, mut rest) = (&[][..], &[][..], &b[SIZE..]);
    if version >= 2 {
        let (n, r) = rest.split_at_checked(2)?;
        (marks, rest) = r.split_at_checked(3 * u16::from_le_bytes([n[0], n[1]]) as usize)?;
    }
    if version >= 3 {
        let (&n, r) = rest.split_first()?;
        (left, rest) = r.split_at_checked(11 * n as usize)?;
    }
    let mut visit = None;
    let mut has_visit = version == 4;
    if version >= 5 {
        let (&n, r) = rest.split_first()?;
        (has_visit, rest) = (n == 1, r);
        if n > 1 {
            return None;
        }
    }
    if has_visit {
        let (x, r) = rest.split_at_checked(if version >= 6 { 8 } else { 6 })?;
        let at = |i: usize| x.get(i).copied().unwrap_or(0);
        visit = Some(Visit { day: u16::from_le_bytes([x[0], x[1]]), goods: [x[2], x[3], x[4], x[5]], kind: at(6), sold: at(7) });
        rest = r;
    }
    let mut ammo = Kept::default();
    if version >= 5 {
        let mut rows = |size: usize| {
            let (n, r) = rest.split_at_checked(2)?;
            let (x, r) = r.split_at_checked(size * u16::from_le_bytes([n[0], n[1]]) as usize)?;
            rest = r;
            Some(x)
        };
        ammo.stored = rows(5)?.chunks_exact(5).map(|s| Stored { num: u16::from_le_bytes([s[0], s[1]]), ammo: s[2], kind: s[3], n: s[4] }).collect();
        ammo.away = rows(6)?.chunks_exact(6).map(|a| ([a[0], a[1], a[2]], [a[3], a[4], a[5]])).collect();
    }
    let mut finds = 0;
    if version >= 7 {
        let (x, r) = rest.split_at_checked(4)?;
        (finds, rest) = (u32::from_le_bytes(x.try_into().ok()?) & FIND_BITS, r);
    }
    if !(1..=VERSION).contains(&version) || !rest.is_empty() {
        return None;
    }
    Some(Side {
        seed,
        marks: marks.chunks_exact(3).map(|m| (u16::from_le_bytes([m[0], m[1]]), m[2])).collect(),
        left: left.chunks_exact(11).map(|m| (m[0], std::array::from_fn(|i| m[1 + i]))).collect(),
        visit,
        ammo,
        finds,
    })
}

/// The side file of the save bytes `save` at `path` (None = no file, or one of another save).
fn read(path: &Path, save: &[u8]) -> Option<Side> {
    parse(save, &std::fs::read(crate::iso::any_case(&side_path(path))).ok()?)
}

/// The seed for the save bytes `save` with the side file `side` (none = from the save itself).
fn seed_of(save: &[u8], side: Option<&Side>) -> u32 {
    side.map(|p| p.seed).filter(|&s| s != 0).unwrap_or_else(|| {
        let h = crate::dayloop::fnv(save);
        (h ^ h >> 32) as u32
    })
}

/// The marks go back on the records `stash` as the save gave them (world::read_stash). A mark that does not fit its
/// record does nothing. A mark whose switch is off does nothing either, and goes into the result (`HIDDEN`).
fn put_marks(stash: &mut [[u8; 3]], marks: &[(u16, u8)]) -> Vec<([u8; 3], u8)> {
    let mut hidden = vec![];
    for &(i, m) in marks {
        if let Some(r) = stash.get_mut(i as usize) {
            let t = store_type(r[0], m);
            if kept_mark(t, m) != 0 {
                hidden.push((*r, kept_mark(t, m)));
            }
            r[0] = t;
        }
    }
    stash.sort_by_key(|&[t, _, c]| (t, std::cmp::Reverse(c as i8)));
    hidden
}

/// A new game: a new seed (JA1_SEED in tests), and nobody left the team yet.
pub fn new_game() {
    left_set(vec![]);
    hidden_set(vec![]);
    visit_set(None);
    table_set(Kept::default());
    finds_set(0);
    if seeded() {
        campaign_set(crate::world::start_seed());
    }
}

/// Does the visit go with the save? With `micky` off only the count of the special boxes keeps it: he must not sell them
/// again after the switch is on again.
fn kept_visit(v: Option<Visit>) -> Option<Visit> {
    v.filter(|v| micky_on() || v.sold > 0)
}

/// After a save `save` with the team store `stash` was written to `path` (sidesave::after_write).
pub fn after_write(path: &Path, save: &[u8], stash: &[[u8; 3]]) {
    let (m, left, ammo, visit) = (marks(stash, &hidden()), left(), table().for_store(stash), kept_visit(visit()));
    let finds = finds_done();
    if seeded() || finds != 0 || visit.is_some() || ammo != Kept::default() || !m.is_empty() || left.iter().any(|e| e.1 != [0; 10]) {
        let seed = if seeded() || finds != 0 { campaign() } else { 0 };
        crate::savewrite::write_side(&side_path(path), &side_bytes(save, seed, &m, &left, visit, &ammo, finds));
    }
}

/// After the save bytes `save` from `path` went into a world (sidesave::after_load).
pub fn after_load(path: &Path, save: &[u8]) {
    let side = read(path, save);
    campaign_back(seed_of(save, side.as_ref()), side.as_ref().map_or(0, |s| s.finds));
    visit_set(kept_visit(side.as_ref().and_then(|s| s.visit)));
    let side = side.unwrap_or_default();
    // Insert #16420: the Snub is gone; a merc who took one along has a plain .38
    let plain = |m: u8| if ja1logic::guns::retired(m) { 0 } else { m };
    left_set(side.left.into_iter().map(|(p, m)| (p, m.map(plain))).collect());
    table_set(side.ammo);
}

/// After the team store of the save bytes `save` from `path` went into `stash`: our guns in it.
pub fn stash_load(path: &Path, save: &[u8], stash: &mut [[u8; 3]]) {
    let marks = read(path, save).map(|s| s.marks).unwrap_or_default();
    hidden_set(if marks.is_empty() { vec![] } else { put_marks(stash, &marks) });
}

/// Insert #16420: each Snub of an old save in the world (the soldiers, the ground, the sectors that were left) becomes a
/// plain .38. `stash_load` and `after_load` do the same for the team store and the mercs who left.
pub fn retire_snubs(soldiers: &mut [u8], ground: &mut [u8], tmp_files: &mut [Option<Vec<u8>>]) -> usize {
    const TILES: usize = 3136 * 5; // host.rs make_tmp_file: the tiles, then the ground items
    let hands = soldiers.chunks_exact_mut(0x200).map(|s| ja1logic::guns::retire(&mut s[..120])).sum::<usize>();
    let left = tmp_files.iter_mut().flatten().filter_map(|t| t.get_mut(TILES..)).map(ja1logic::guns::retire).sum::<usize>();
    hands + ja1logic::guns::retire(ground) + left
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With nothing to keep, a save gets no side file; a gun of ours that a merc took along makes one.
    #[test]
    fn a_plain_save_has_no_side_file() {
        crate::sidesave::run_alone("gunsave::tests::a_plain_save_has_no_side_file", || {
            let p = std::env::temp_dir().join(format!("ja1_plain_{}.SAV", std::process::id()));
            let _ = std::fs::remove_file(side_path(&p));
            for gone in [vec![], vec![(6, [0; 10])]] {
                left_set(gone); // a merc who left without a gun of ours is nothing to keep
                after_write(&p, &[1, 2, 3], &[]);
                assert!(!side_path(&p).exists());
            }
            left_set(vec![(6, [0, 0x7A, 0, 0, 0, 0, 0, 0, 0, 0])]);
            after_write(&p, &[1, 2, 3], &[]);
            assert!(side_path(&p).exists());
            let _ = std::fs::remove_file(side_path(&p));
        });
    }

    /// The seed comes back from the side file; a stale, short or missing file gives the seed of the save bytes.
    #[test]
    fn the_seed_goes_with_the_save() {
        let (a, b) = ([1u8, 2, 3], [1u8, 2, 4]);
        let (marks, left) = (vec![(7, 0x7A)], vec![(6, [0; 10]), (31, [0, 0x7A, 0, 0, 0, 0, 0, 0, 0, 0x66])]);
        let side = side_bytes(&a, 0x1234_5678, &marks, &left, None, &Kept::default(), 0);
        let seed = |save: &[u8], side: &[u8]| seed_of(save, parse(save, side).as_ref());
        assert_eq!((side.len(), seed(&a, &side)), (SIZE + 5 + 23, 0x1234_5678));
        let plain = seed_of(&a, None);
        assert!((0..side.len()).all(|n| seed(&a, &side[..n]) == plain), "a short file");
        assert_eq!(seed(&b, &side), seed_of(&b, None));
        // versions 1 (no marks) and 2 (the marks of the store) still load; a seed of 0 does not count
        let old = |v: u8, end: usize| parse(&a, &[&side[..6], &[v, 0], &side[8..end]].concat());
        let want = |marks: &[(u16, u8)], left: &[(u8, [u8; 10])]| Some(Side { seed: 0x1234_5678, marks: marks.to_vec(), left: left.to_vec(), visit: None, ammo: Kept::default(), finds: 0 });
        assert_eq!((old(1, SIZE), old(2, SIZE + 5)), (want(&[], &[]), want(&marks, &[])));
        assert_eq!((side[6], old(3, side.len()), old(4, side.len()), old(5, side.len())), (3, want(&marks, &left), None, None));
        // version 4: the visit of the gun dealer
        let v = Visit { day: 300, goods: [1, 0, 162, 0x36], kind: 0, sold: 0 };
        let four = side_bytes(&a, 0x1234_5678, &marks, &left, Some(v), &Kept::default(), 0);
        assert_eq!((four[6], four.len(), &four[8..side.len()]), (4, side.len() + 6, &side[8..]));
        assert_eq!(parse(&a, &four), want(&marks, &left).map(|s| Side { visit: Some(v), ..s }));
        assert!((1..four.len()).all(|n| parse(&a, &four[..n]).is_none()) && parse(&a, &[&four[..], &[0]].concat()).is_none());
        // version 5: the stored rounds, with and without a visit
        let ammo = Kept { stored: vec![Stored { num: 300, ammo: 0x38, kind: 0, n: 9 }, Stored { num: 300, ammo: 0x38, kind: 12, n: 3 }], away: vec![([3, 4, 80], [211, 202, 44])] };
        for visit in [None, Some(v)] {
            let five = side_bytes(&a, 0x1234_5678, &marks, &left, visit, &ammo, 0);
            assert_eq!((five[6], five.len()), (5, side.len() + 1 + 6 * visit.is_some() as usize + 2 + 10 + 2 + 6));
            assert_eq!(parse(&a, &five), want(&marks, &left).map(|s| Side { visit, ammo: ammo.clone(), ..s }));
            assert!((1..five.len()).all(|n| parse(&a, &five[..n]).is_none()) && parse(&a, &[&five[..], &[0]].concat()).is_none());
        }
        // version 6: the type of his ammo box and the count of those that he sold, with and without stored rounds
        for (kind, sold) in [(12, 0), (0, 16), (11, 3)] {
            let v = Visit { kind, sold, ..v };
            for (ammo, n) in [(&ammo, 16), (&Kept::default(), 0)] {
                let six = side_bytes(&a, 0x1234_5678, &marks, &left, Some(v), ammo, 0);
                assert_eq!((six[6], six.len()), (6, side.len() + 1 + 8 + 4 + n));
                assert_eq!(parse(&a, &six), want(&marks, &left).map(|s| Side { visit: Some(v), ammo: ammo.clone(), ..s }));
                assert!((1..six.len()).all(|n| parse(&a, &six[..n]).is_none()) && parse(&a, &[&six[..], &[0]].concat()).is_none());
            }
        }
        // version 7: the sure finds, with and without a visit; the bits above the 18 do not count
        for visit in [None, Some(v), Some(Visit { sold: 3, ..v })] {
            let seven = side_bytes(&a, 0x1234_5678, &marks, &left, visit, &ammo, 0x2_0101);
            assert_eq!((seven[6], seven.len()), (7, side.len() + 1 + 8 * visit.is_some() as usize + 2 + 10 + 2 + 6 + 4));
            assert_eq!(parse(&a, &seven), want(&marks, &left).map(|s| Side { visit, ammo: ammo.clone(), finds: 0x2_0101, ..s }));
            assert!((1..seven.len()).all(|n| parse(&a, &seven[..n]).is_none()) && parse(&a, &[&seven[..], &[0]].concat()).is_none());
        }
        assert_eq!(parse(&a, &side_bytes(&a, 1, &[], &[], None, &Kept::default(), 1 << 18 | 1)).map(|s| s.finds), Some(1));
        assert_eq!(seed(&a, &side_bytes(&a, 0, &[], &[], None, &Kept::default(), 0)), plain);
        assert!(plain != seed_of(&b, None) && plain != 0x1234_5678);
    }

    /// Our guns in the team store, through the save's store tail and the side file: the tail holds the base guns in the
    /// order of 1.13b, the counts hold them too, and the marks come back on the same records (an Uzi between two
    /// Berettas, a Modified gun, both Pythons). Switch off: base guns, and no file.
    #[test]
    fn our_guns_in_the_store_go_with_the_save() {
        crate::sidesave::run_alone("gunsave::tests::our_guns_in_the_store_go_with_the_save", store_case);
    }

    fn store_case() {
        use crate::assign_items::{ItemStore, NONE};
        use ja1logic::guns::{mark_of, BURST, GUN_ROLES, MORE_GUNS};
        let _g = crate::sound::TEST_FIX_MASK.lock().unwrap_or_else(|e| e.into_inner());
        let old = ja1logic::fanfix::extra_mask();
        let bits = |x: &[u32]| x.iter().fold(0u64, |m, &x| m | 1 << (x - 1));
        let (all, burst) = (bits(&[GUN_ROLES, BURST, MORE_GUNS]), bits(&[BURST]));
        ja1logic::fanfix::extra_set(all);
        // base type, byte +8, rounds, condition
        let items = [(3u8, 0u8, 15u8, 90u8), (3, 0x7A, 4, 80), (3, 0, 7, 80), (3, mark_of(6, true), 1, 70), (1, 0x72, 6, 50), (4, 0x72, 10, 60), (0x36, 0, 1, 100), (3, 0, 2, 10)];
        let mut st = ItemStore { view: 1, records: vec![], cur: NONE, top: 0, shown: [0; 4], v: 0 };
        let mut counts = [0u8; 136];
        for (t, m, q, c) in items {
            st.put(store_type(t, m), q, c);
            counts[t as usize] += 1;
        }
        let tail = crate::world::write_stash(&counts, &st.records);
        assert_eq!(tail[136..].chunks(3).map(|r| (r[0], r[1])).collect::<Vec<_>>(), [(1, 6), (3, 15), (3, 7), (3, 4), (3, 1), (3, 2), (4, 10), (0x36, 1)]);
        let dir = std::env::temp_dir().join(format!("ja1-gunsave-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("DAY.SAV");
        let load = || {
            let (mut c, mut r) = ([0u8; 136], vec![]);
            crate::world::read_stash(&tail, &mut c, &mut r);
            stash_load(&path, &tail, &mut r);
            (c, r)
        };
        after_write(&path, &tail, &st.records);
        assert_eq!(load(), (counts, st.records.clone()));
        // only Uzi + burst: the Uzi stays, the other guns are base guns; no switch: all are
        ja1logic::fanfix::extra_set(burst);
        assert_eq!(load().1.iter().filter(|r| r[0] > 136).map(|r| r[1]).collect::<Vec<_>>(), [4]);
        let uzi = load().1;
        std::fs::remove_file(side_path(&path)).unwrap();
        after_write(&path, &tail, &uzi);
        assert!(side_path(&path).is_file() && load().1 == uzi, "the file with Uzi + burst alone");
        ja1logic::fanfix::extra_set(0);
        let base = load().1;
        assert!(base.iter().all(|r| r[0] < 136));
        std::fs::remove_file(side_path(&path)).unwrap();
        assert_eq!(load().1, base);
        after_write(&path, &tail, &base);
        let none = !side_path(&path).exists();
        let _ = std::fs::remove_dir_all(&dir);
        ja1logic::fanfix::extra_set(old);
        assert!(none, "a file with every switch off");
    }

    /// Mod ammo_types: the stored rounds go with the save and with a copy of the world, whatever the switch of the next run
    /// is. A gun that was sold takes its rounds along. Another save, and a new game, have none. No rounds: no file.
    #[test]
    fn the_stored_rounds_go_with_the_save() {
        crate::sidesave::run_alone("gunsave::tests::the_stored_rounds_go_with_the_save", rounds_case);
    }

    fn rounds_case() {
        let dir = std::env::temp_dir().join(format!("ja1-gunammo-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (path, save) = (dir.join("DAY.SAV"), [5u8; 40]);
        let row = |num, n| Stored { num, ammo: 0x38, kind: 0, n };
        let full = Kept {
            stored: vec![row(0, 9), row(1, 8), row(2, 7)],
            // in the store; sold (another gun with the same rounds stays); with a merc who left
            away: vec![([3, 4, 80], [211, 201, 0]), ([3, 5, 80], [0, 201, 1]), ([3, 4, 80], [212, 0, 0]), ([0, 6, 1], [0, 201, 2])],
        };
        let want = Kept { stored: vec![row(0, 9), row(2, 7)], away: vec![full.away[0], full.away[3]] };
        table_set(full.clone());
        after_write(&path, &save, &[[3, 4, 80], [3, 5, 81]]);
        assert_eq!(table(), full, "the save changes nothing in the game");
        let copy = crate::sidesave::State::now();
        table_set(Kept::default());
        after_load(&path, &save);
        assert_eq!(table(), want);
        copy.put(&[]);
        assert_eq!(table(), full);
        after_load(&path, &[6u8; 40]);
        assert_eq!(table(), Kept::default(), "another save");
        copy.put(&[]);
        new_game();
        assert_eq!(table(), Kept::default(), "a new game");
        std::fs::remove_file(side_path(&path)).unwrap();
        after_write(&path, &save, &[[3, 4, 80]]);
        let none = !side_path(&path).exists();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(none, "a file with nothing to keep");
    }

    /// Insert #17130 part 3: the sure finds and the seed go with the save, with a save that a run with the switches off
    /// writes, and with a copy of the world. An older file and a save with no file give 0, and so does a new game.
    #[test]
    fn the_finds_go_with_the_save() {
        crate::sidesave::run_alone("gunsave::tests::the_finds_go_with_the_save", finds_case);
    }

    fn finds_case() {
        use ja1logic::guns::{GUN_ROLES, MORE_GUNS};
        let dir = std::env::temp_dir().join(format!("ja1-gunfinds-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (path, save) = (dir.join("DAY.SAV"), [5u8; 40]);
        let on = |x: bool| ja1logic::fanfix::extra_set(if x { 1 << (GUN_ROLES - 1) | 1 << (MORE_GUNS - 1) } else { 0 });
        let set = |seed: u32, finds: u32| {
            campaign_set(seed);
            finds_set(finds);
        };
        let now = || (campaign(), finds_done());
        on(true);
        set(77, 0x2_0105);
        after_write(&path, &save, &[]);
        let copy = crate::sidesave::State::now();
        for x in [true, false, false, true] {
            on(x);
            set(1, 0x10);
            after_load(&path, &save);
            assert_eq!(now(), (77, 0x2_0105), "a load, switch {x}");
            std::fs::remove_file(side_path(&path)).unwrap();
            after_write(&path, &save, &[]);
            set(1, 0x10);
            copy.put(&[]);
            assert_eq!(now(), (77, 0x2_0105), "a copy, switch {x}");
        }
        // a file with no finds and a save with no file: 0; the switch off and no finds: no file, the seed stays
        on(true);
        set(77, 0);
        after_write(&path, &save, &[]);
        set(1, 0x10);
        after_load(&path, &save);
        assert_eq!((now(), std::fs::read(side_path(&path)).unwrap()[6]), ((77, 0), 3));
        set(1, 0x10);
        after_load(&path, &[6u8; 40]);
        assert_eq!(now(), (seed_of(&[6u8; 40], None), 0));
        finds_set(0x10);
        new_game();
        assert_eq!(finds_done(), 0);
        on(false);
        set(1, 0x10);
        after_load(&path, &[6u8; 40]);
        assert_eq!(now(), (1, 0));
        std::fs::remove_file(side_path(&path)).unwrap();
        after_write(&path, &save, &[]);
        let none = !side_path(&path).exists();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(none, "a file with the switch off");
    }

    /// Mod `micky` alone: the seed and the visit of the dealer go with the save and with a copy of the world. A save with no
    /// visit clears the one of the game before; switch off: no file and no visit.
    #[test]
    fn the_visit_goes_with_the_save() {
        crate::sidesave::run_alone("gunsave::tests::the_visit_goes_with_the_save", visit_case);
    }

    fn visit_case() {
        use ja1logic::micky::{buy, MICKY};
        let dir = std::env::temp_dir().join(format!("ja1-gunvisit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (path, save) = (dir.join("DAY.SAV"), [5u8; 40]);
        let on = || ja1logic::fanfix::extra_set(1 << (MICKY - 1));
        on();
        campaign_set(77);
        visit_set(Some(Visit { day: 12, goods: [1, 2, 0x49, 0x36], kind: 12, sold: 3 }));
        assert_eq!(buy(1, 5000), Some((2, 0, 700)));
        let want = Some(Visit { day: 12, goods: [1, 0, 0x49, 0x36], kind: 12, sold: 3 });
        after_write(&path, &save, &[]);
        let copy = crate::sidesave::State::now();
        let clear = || {
            campaign_set(1);
            visit_set(Some(Visit { day: 9, goods: [9; 4], ..Visit::default() }));
        };
        clear();
        after_load(&path, &save);
        assert_eq!((campaign(), visit()), (77, want));
        clear();
        copy.put(&[]);
        assert_eq!((campaign(), visit()), (77, want));
        // a save of before the mod, and a new game
        after_load(&path, &[6u8; 40]);
        assert_eq!((campaign(), visit()), (seed_of(&[6u8; 40], None), None));
        clear();
        new_game();
        assert!(visit().is_none() && campaign() != 1);
        // off: a visit with sold special boxes stays, so that the count goes on; another one does not come up, and the
        // file is not written again
        ja1logic::fanfix::extra_set(0);
        clear();
        after_load(&path, &save);
        assert_eq!((campaign(), visit()), (1, want));
        std::fs::remove_file(side_path(&path)).unwrap();
        after_write(&path, &save, &[]);
        clear();
        after_load(&path, &save);
        assert_eq!(visit(), want, "the count after a day with the switch off");
        let none_sold = want.map(|v| Visit { kind: 11, sold: 0, ..v });
        on();
        visit_set(none_sold);
        after_write(&path, &save, &[]);
        ja1logic::fanfix::extra_set(0);
        after_load(&path, &save);
        assert_eq!(visit(), None);
        std::fs::remove_file(side_path(&path)).unwrap();
        visit_set(none_sold);
        after_write(&path, &save, &[]);
        let none = !side_path(&path).exists();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(none, "a file with the switch off");
    }

    /// Insert #16420: a day save and a quick save of v1.3.0 with a Snub in a hand, a pocket and an enemy's hand, on the ground
    /// of this sector and of one that was left, in the team store and with a merc who left. After each load and each save it
    /// is a plain .38 with no mark; the other guns of ours and the counts of the store stay.
    #[test]
    fn the_snubs_of_an_old_save_are_plain() {
        crate::sidesave::run_alone("gunsave::tests::the_snubs_of_an_old_save_are_plain", snub_case);
    }

    fn snub_case() {
        use ja1logic::guns::{mark_of, BURST, GUN_ROLES, MORE_GUNS};
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
        let (iso, exe) = (format!("{root}/rom/JA1.gog"), format!("{root}/rom/JA.EXE"));
        if !Path::new(&iso).exists() {
            return;
        }
        const TILES: usize = 3136 * 5;
        let dir = std::env::temp_dir().join(format!("ja1-gunsnub-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("DAY.SAV");
        for mask in [[GUN_ROLES, BURST, MORE_GUNS].iter().fold(0, |m, x| m | 1 << (x - 1)), 0] {
            ja1logic::fanfix::extra_set(mask);
            let _ = std::fs::remove_file(side_path(&path));
            let mut w = crate::world::World::new_game(&iso, &exe, 0, 0).unwrap();
            let lever = mark_of(2, false);
            // places: merc 0 hand and pocket (the second one a Winchester 66), an enemy, the ground of a sector that was left
            let put = |b: &mut [u8], at: usize, m: u8| (b[at], b[at + 1], b[at + 2], b[at + 8]) = (1, 6, 77, m);
            put(&mut w.soldiers, 0, 0x66);
            put(&mut w.soldiers, 12 * 7, 0x68);
            put(&mut w.soldiers, 12 * 8, lever);
            w.sectors[5 * crate::world::SECTOR_ROW + 169] = 1;
            let mut tmp = vec![0u8; crate::world::TMP_FILE];
            put(&mut tmp, TILES + 12 * 3, 0x66);
            put(&mut tmp, TILES + 12 * 4, lever);
            w.tmp_files[5] = Some(tmp);
            w.stash_records = vec![[1, 6, 90], [1, 6, 80], [1, 6, 70]];
            w.stash_counts = [0; 136].into();
            w.stash_counts[1] = 3;
            let save = w.save_bytes();
            std::fs::write(&path, &save).unwrap();
            // the side file of the old version: the Snub in the store and with Doc, a Winchester 66 beside each
            let old = side_bytes(&save, 7, &[(1, 0x66), (2, lever)], &[(6, [0x66, lever, 0, 0x68, 0, 0, 0, 0, 0, 0])], None, &Kept::default(), 0);
            std::fs::write(side_path(&path), old).unwrap();
            for turn in 0..2 {
                let w = crate::world::World::load(&iso, &exe, path.to_str().unwrap()).unwrap();
                let at = |b: &[u8], i: usize| (b[i], b[i + 1], b[i + 2], b[i + 8]);
                let t = w.tmp_files[5].as_ref().unwrap();
                assert_eq!([at(&w.soldiers, 0), at(&w.soldiers, 84), at(&w.soldiers, 96), at(t, TILES + 36), at(t, TILES + 48)],
                           [(1, 6, 77, 0), (1, 6, 77, 0), (1, 6, 77, lever), (1, 6, 77, 0), (1, 6, 77, lever)], "load {turn}, mask {mask:x}");
                assert_eq!((w.stash_counts[1], w.stash_records.iter().filter(|r| r[0] == 1).count()), (3, if mask == 0 { 3 } else { 2 }));
                assert!(w.stash_records.iter().any(|r| r == &[1, 6, 80]));
                assert_eq!(hidden(), if mask == 0 { vec![([1, 6, 70], lever)] } else { vec![] });
                assert_eq!(left(), [(6, [0, lever, 0, 0, 0, 0, 0, 0, 0, 0])]);
                let save = w.save_bytes();
                std::fs::write(&path, &save).unwrap();
                after_write(&path, &save, &w.stash_records);
                let side = read(&path, &save).unwrap();
                assert_eq!((side.marks, side.left), (vec![(2, lever)], left()), "save {turn}, mask {mask:x}");
            }
        }
        // the world of a quick save: each soldier, the ground of the sector
        let mut w = crate::world::World::new_game(&iso, &exe, 0, 0).unwrap();
        (w.soldiers[40 * 0x200], w.soldiers[40 * 0x200 + 8]) = (1, 0x66);
        (w.ground_items[12 * 199], w.ground_items[12 * 199 + 8]) = (1, 0x67);
        assert_eq!(retire_snubs(&mut w.soldiers, &mut w.ground_items, &mut w.tmp_files), 2);
        assert_eq!((w.soldiers[40 * 0x200 + 8], w.ground_items[12 * 199 + 8]), (0, 0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Insert #16326 part 12: a day with a switch off. The store shows the base guns and the save of that day keeps the
    /// marks, so the guns are ours again with the switch on. Only a gun that is still there comes back.
    #[test]
    fn the_marks_stay_through_a_day_with_the_switch_off() {
        crate::sidesave::run_alone("gunsave::tests::the_marks_stay_through_a_day_with_the_switch_off", off_case);
    }

    fn off_case() {
        use ja1logic::guns::{mark_of, BURST, GUN_ROLES, MORE_GUNS};
        let on = |x: &[u32]| ja1logic::fanfix::extra_set(x.iter().fold(0u64, |m, &x| m | 1 << (x - 1)));
        let all = [GUN_ROLES, BURST, MORE_GUNS];
        let dir = std::env::temp_dir().join(format!("ja1-gunoff-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("DAY.SAV");
        // a save of the store `r` (store type, rounds, condition), and a load of the newest one
        let save = |r: &[[u8; 3]]| {
            let mut c = [0u8; 136];
            r.iter().for_each(|x| c[ja1logic::guns::from_store(x[0]).0 as usize] += 1);
            let tail = crate::world::write_stash(&c, r);
            std::fs::write(&path, &tail).unwrap();
            let _ = std::fs::remove_file(side_path(&path));
            after_write(&path, &tail, r);
        };
        let load = || {
            let (tail, mut c, mut r) = (std::fs::read(&path).unwrap(), [0u8; 136], vec![]);
            crate::world::read_stash(&tail, &mut c, &mut r);
            stash_load(&path, &tail, &mut r);
            r
        };
        on(&all);
        let (uzi, new) = (store_type(3, 0x7A), store_type(3, mark_of(6, true)));
        let kit = ja1logic::guns::KIT_ROW;
        let all = [GUN_ROLES, BURST, MORE_GUNS, ja1logic::guns::GUN_KIT];
        let start = vec![[3, 15, 90], [3, 7, 80], [0x56, 99, 100], [uzi, 4, 80], [new, 1, 70], [kit, 99, 100]];
        // two days with each set of switches, each day with a load and a save
        for off in [&[][..], &[BURST], &[GUN_ROLES, MORE_GUNS], &[GUN_ROLES], &[ja1logic::guns::GUN_KIT]] {
            on(&all);
            save(&start);
            on(off);
            for _ in 0..2 {
                let day = load();
                assert_eq!(day.iter().filter(|r| r[0] == 3).count(), if off.contains(&BURST) || off.contains(&MORE_GUNS) { 3 } else { 4 }, "{off:?}");
                assert_eq!(day.iter().filter(|r| r[0] == 0x56).count(), if off == [ja1logic::guns::GUN_KIT] { 1 } else { 2 }, "{off:?}");
                save(&day);
            }
            on(&all);
            assert_eq!(load(), start, "{off:?}");
        }
        // the switch off: the Uzi leaves the store, a Beretta and a vest come in; the copy of "Restart this day" goes back
        save(&start);
        on(&[]);
        let mut day = load();
        let morning = crate::sidesave::State::now();
        day.retain(|r| r[1] != 4);
        day.insert(0, [3, 15, 95]);
        let at = day.iter().position(|r| r[0] == 0x56).unwrap(); // (the store is in the order of the types)
        day.insert(at, [0x36, 1, 100]);
        save(&day);
        on(&all);
        assert_eq!(load(), [[3, 15, 95], [3, 15, 90], [3, 7, 80], [0x36, 1, 100], [0x56, 99, 100], [new, 1, 70], [kit, 99, 100]]);
        // two equal guns and one mark: one of them is ours
        save(&start);
        on(&[]);
        load();
        save(&[[3, 1, 70], [3, 1, 70]]);
        on(&all);
        assert_eq!(load(), [[3, 1, 70], [new, 1, 70]]);
        morning.put(&[]);
        on(&[]);
        save(&[[3, 15, 90], [3, 7, 80], [3, 4, 80], [3, 1, 70], [0x56, 99, 100], [0x56, 99, 100]]);
        on(&all);
        assert_eq!(load(), start);
        // equal rounds and condition: two guns with a mark each, and a Beretta beside an Uzi that the store shows
        for (twins, off) in [(vec![[uzi, 4, 80], [uzi, 4, 80]], vec![]), (vec![[3, 4, 80], [uzi, 4, 80]], all.to_vec())] {
            save(&twins);
            on(&off);
            let day = load();
            save(&day);
            on(&all);
            assert_eq!(load(), twins, "{off:?}");
        }
        // another game: no mark of the game before
        for other in [true, false] {
            save(&start);
            on(&[]);
            let day = load();
            if other {
                std::fs::remove_file(side_path(&path)).unwrap();
                load();
            } else {
                new_game();
            }
            save(&day);
            assert!(!side_path(&path).exists());
            on(&all);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
