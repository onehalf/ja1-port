//! #76 `merc_perks` + `perk_display` discover (Insert #14316 todo 4): the side file of a save with the FOUND bits
//! (ja1logic perks::found_bytes: per profile, which traits the player saw fire). No save of the original has room
//! for them, so they go into `<save name>.FND` beside the save (the save keeps the original's layout), bound to the
//! save bytes it was written with (FNV-1a, as QUICK.STS of #73 and the .DGM file of #43): a stale side file of an
//! older save does nothing. A load ORs the bits in (what the player saw stays seen); a new game clears them.
//!
//! Insert #14657: version 2 adds the 8 nervous-alone counts (perks::alone_bytes) after the FOUND bytes; a load sets
//! them (a version-1 file, a stale file or no file: 0).
//!
//! Insert #14780: version 3 adds the concussion end days (perks::concussion_bytes, 128 x u16 LE, per profile) after
//! the alone counts; a load sets them (version 1 or 2, a stale file or no file: no concussion).
//!
//! Insert #14879: version 4 adds the 8 Dug In step bytes (perks::dug_bytes) after the concussion bytes; a load sets
//! them (version 1..3, a stale file or no file: "stepped", so no Dug In until a full turn without a step).
//!
//! Insert #15349: version 5 adds the 2 Murderer bytes (perks::murder_bytes: Reuban's kills, the picked victim or
//! 99) after the Dug In bytes; a load sets them (version 1..4, a stale file or no file: 0 kills, no pick).
//!
//! Insert #15515 part 1: version 6 adds the Lazarus bytes (perks::lazarus_bytes: Needle's save day i32 LE, the saves
//! used on it, 128 dying timers per profile) after the Murderer bytes; a load sets them (version 1..5, a stale file
//! or no file: no save used, no dying merc).
//!
//! Insert #15515 part 5: version 7 adds the Prankster byte (perks::prank_bytes: today's marked teammate or 0xFF) after
//! the Lazarus bytes; a load sets it (version 1..6, a stale file or no file: no mark).
//!
//! Insert #15515 part 6: version 8 adds the In and Out bytes (perks::in_out_bytes: Jimmy's buff turns left, today's
//! door count and 32 x [sector, tile u16 LE]) after the Prankster byte; a load sets them (version 1..7, a stale file or
//! no file: no buff, no door used today).
//!
//! Insert #15515 part 8: version 9 adds the Follow My Lead bytes (perks::follow_bytes: the targets that a merc other
//! than Beth shot at, this turn and the turn before, u64 LE each) after the In and Out bytes; a load sets them
//! (version 1..8, a stale file or no file: no marks).
//!
//! File: `JA1FND`, version u16 LE (9; 1..8 are read too), FNV-1a u64 LE of the save bytes, then 128 FOUND bytes,
//! then (version 2+) 8 alone counts, then (version 3+) 256 concussion bytes, then (version 4+) 8 Dug In bytes, then
//! (version 5+) 2 Murderer bytes, then (version 6+) 133 Lazarus bytes, then (version 7+) 1 Prankster byte, then (version 8+) 98 In and Out bytes, then (version 9) 16 Follow My Lead bytes. Insert #15947 part 4: version 10 (written since 2026-12-05) holds the same parts as tagged chunks (CHUNKS); 1..9 are still read.
//! Insert #17197 part 3: chunk 10 adds the family bytes (perks::family_bytes: the day and the bonus share of Larry's last
//! dose, the end day of the grief); a file without it: no dose known, no grief.
//! Mod off: no side file is written or read (except the FOUND bits with perk_display discover, part 2).
use std::path::{Path, PathBuf};

const MAGIC: &[u8; 6] = b"JA1FND";
const VERSION: u16 = 9;
/// Insert #15947 part 4: the version that after_write writes: tagged chunks after the head (CHUNKS).
const VERSION_TAGS: u16 = 10;
const HEAD: usize = 6 + 2 + 8;
const COUNT: usize = 128;
const ALONE: usize = 8;
const CONC: usize = 256;
const DUG: usize = 8;
const MURDER: usize = 2;
/// Bytes of a version-1 side file.
pub const SIZE1: usize = HEAD + COUNT;
/// Bytes of a version-2 side file.
pub const SIZE2: usize = HEAD + COUNT + ALONE;
/// Bytes of a version-3 side file.
pub const SIZE3: usize = HEAD + COUNT + ALONE + CONC;
/// Bytes of a version-4 side file.
pub const SIZE4: usize = SIZE3 + DUG;
/// Bytes of a version-5 side file.
pub const SIZE5: usize = SIZE4 + MURDER;
const LAZ: usize = ja1logic::perks::LAZARUS_BYTES;
/// Bytes of a version-6 side file.
pub const SIZE6: usize = SIZE5 + LAZ;
const PRANK: usize = 1;
/// Bytes of a version-7 side file.
pub const SIZE7: usize = SIZE6 + PRANK;
const IN_OUT: usize = ja1logic::perks::IN_OUT_BYTES;
/// Bytes of a version-8 side file.
pub const SIZE8: usize = SIZE7 + IN_OUT;
const FOLLOW: usize = ja1logic::perks::FOLLOW_BYTES;
/// Bytes of a side file.
pub const SIZE: usize = SIZE8 + FOLLOW;

/// Insert #15947 part 4, version 10: after the head (magic, version, FNV-1a) one chunk per state: tag u8, length u16
/// LE, the bytes. A reader skips a tag it does not know; a known tag of another length, or a missing tag, gives that
/// state's default (its setter with no bytes). (tag, bytes, read, set, size); set ORs for FOUND, sets for the rest,
/// in this order.
type Chunk = (u8, fn() -> Vec<u8>, fn(&[u8]), usize);
const CHUNKS: [Chunk; 11] = [
    (1, ja1logic::perks::found_bytes, ja1logic::perks::found_merge, COUNT),
    (5, murder_vec, ja1logic::perks::murder_set, MURDER),
    (6, ja1logic::perks::lazarus_bytes, ja1logic::perks::lazarus_set, LAZ),
    (7, prank_vec, ja1logic::perks::prank_set, PRANK),
    (8, ja1logic::perks::in_out_bytes, ja1logic::perks::in_out_set, IN_OUT),
    (9, ja1logic::perks::follow_bytes, ja1logic::perks::follow_set, FOLLOW),
    (4, dug_vec, ja1logic::perks::dug_set, DUG),
    (2, alone_vec, ja1logic::perks::alone_set, ALONE),
    (3, ja1logic::perks::concussion_bytes, ja1logic::perks::concussion_set, CONC),
    (10, ja1logic::perks::family_bytes, ja1logic::perks::family_set, ja1logic::perks::FAMILY_BYTES),
    (11, ja1logic::perks::papa_bytes, ja1logic::perks::papa_set, 1),
];

fn alone_vec() -> Vec<u8> {
    ja1logic::perks::alone_bytes().to_vec()
}
fn murder_vec() -> Vec<u8> {
    ja1logic::perks::murder_bytes().to_vec()
}
fn prank_vec() -> Vec<u8> {
    ja1logic::perks::prank_bytes().to_vec()
}
fn dug_vec() -> Vec<u8> {
    ja1logic::perks::dug_bytes().to_vec()
}

/// Version-10 side file bytes for the save bytes `save` with the given chunks (tag, bytes).
pub fn tagged_bytes(save: &[u8], chunks: &[(u8, Vec<u8>)]) -> Vec<u8> {
    let mut v = MAGIC.to_vec();
    v.extend(VERSION_TAGS.to_le_bytes());
    v.extend(crate::dayloop::fnv(save).to_le_bytes());
    for (t, b) in chunks {
        v.push(*t);
        v.extend((b.len() as u16).to_le_bytes());
        v.extend(b);
    }
    v
}

/// The chunks (tag, bytes) of side file bytes `b` of the save bytes `save`: version 10 as written; versions 1..9
/// through their positional readers (side_found ...), a part that the version lacks left out. None = no side file
/// of this save (or a broken version-10 chunk list).
pub fn side_chunks(save: &[u8], b: &[u8]) -> Option<Vec<(u8, Vec<u8>)>> {
    let ok = b.len() >= HEAD && &b[..6] == MAGIC && b[8..16] == crate::dayloop::fnv(save).to_le_bytes();
    if ok && b[6..8] == VERSION_TAGS.to_le_bytes() {
        let (mut v, mut i) = (vec![], HEAD);
        while i < b.len() {
            let n = u16::from_le_bytes(b.get(i + 1..i + 3)?.try_into().ok()?) as usize;
            v.push((b[i], b.get(i + 3..i + 3 + n)?.to_vec()));
            i += 3 + n;
        }
        return Some(v);
    }
    let (f, a, c) = side_found(save, b)?;
    let mut v = vec![(1, f.to_vec()), (2, a.to_vec())];
    if !c.is_empty() {
        v.push((3, c.to_vec()));
    }
    for (t, x) in [(4, side_dug(save, b)), (5, side_murder(save, b)), (6, side_lazarus(save, b)), (7, side_prank(save, b)),
                   (8, side_in_out(save, b)), (9, side_follow(save, b))] {
        if let Some(x) = x {
            v.push((t, x.to_vec()));
        }
    }
    Some(v)
}

/// What a side file holds: FOUND bytes, alone counts, concussion bytes (empty = none).
pub type Side<'a> = (&'a [u8], [u8; ALONE], &'a [u8]);

/// The side file of the save at `save`: the same name with the extension FND (DAY.SAV -> DAY.FND).
pub fn side_path(save: &Path) -> PathBuf {
    save.with_extension("FND")
}

/// Side file bytes for the save bytes `save`, the FOUND bytes `found`, the alone counts `alone` and the concussion
/// bytes `conc`, the Dug In bytes `dug` and the Murderer bytes `murder`.
pub fn side_bytes(save: &[u8], found: &[u8], alone: &[u8], conc: &[u8], dug: &[u8], murder: &[u8], laz: &[u8],
                  prank: &[u8], in_out: &[u8], follow: &[u8]) -> Vec<u8> {
    let mut v = MAGIC.to_vec();
    v.extend(VERSION.to_le_bytes());
    v.extend(crate::dayloop::fnv(save).to_le_bytes());
    let mut f = found.to_vec();
    f.resize(COUNT, 0);
    v.extend(f);
    let mut a = alone.to_vec();
    a.resize(ALONE, 0);
    v.extend(a);
    let mut c = conc.to_vec();
    c.resize(CONC, 0);
    v.extend(c);
    let mut d = dug.to_vec();
    d.resize(DUG, ja1logic::perks::DUG_STEP_NOW | ja1logic::perks::DUG_STEP_LAST);
    v.extend(d);
    let mut m = murder.to_vec();
    m.resize(MURDER, 0);
    m.truncate(MURDER);
    if murder.len() < 2 {
        m[1] = ja1logic::perks::MURDER_NONE;
    }
    v.extend(m);
    let mut l = laz.to_vec();
    l.resize(LAZ, 0);
    v.extend(l);
    v.push(prank.first().copied().unwrap_or(ja1logic::perks::PRANK_NONE));
    let mut io = in_out.to_vec();
    io.resize(IN_OUT, 0);
    v.extend(io);
    let mut fl = follow.to_vec();
    fl.resize(FOLLOW, 0);
    v.extend(fl);
    v
}

/// The Dug In bytes of side file bytes `b` of the save bytes `save` (version 4+; else None = "stepped").
pub fn side_dug<'a>(save: &[u8], b: &'a [u8]) -> Option<&'a [u8]> {
    side_found(save, b)?;
    (b.len() >= SIZE4).then(|| &b[SIZE3..SIZE4])
}

/// The Murderer bytes [kills, pick] of side file bytes `b` of the save bytes `save` (version 5; else None = 0 kills,
/// no pick).
pub fn side_murder<'a>(save: &[u8], b: &'a [u8]) -> Option<&'a [u8]> {
    side_found(save, b)?;
    (b.len() >= SIZE5).then(|| &b[SIZE4..SIZE5])
}

pub fn side_lazarus<'a>(save: &[u8], b: &'a [u8]) -> Option<&'a [u8]> {
    side_found(save, b)?;
    (b.len() >= SIZE6).then(|| &b[SIZE5..SIZE6])
}

/// The Prankster byte of side file bytes `b` of the save bytes `save` (version 7+; else None = no mark).
pub fn side_prank<'a>(save: &[u8], b: &'a [u8]) -> Option<&'a [u8]> {
    side_found(save, b)?;
    (b.len() >= SIZE7).then(|| &b[SIZE6..SIZE7])
}

/// The In and Out bytes of side file bytes `b` of the save bytes `save` (version 8+; else None = no buff, no door).
pub fn side_in_out<'a>(save: &[u8], b: &'a [u8]) -> Option<&'a [u8]> {
    side_found(save, b)?;
    (b.len() >= SIZE8).then(|| &b[SIZE7..SIZE8])
}

/// The Follow My Lead bytes of side file bytes `b` of the save bytes `save` (version 9; else None = no marks).
pub fn side_follow<'a>(save: &[u8], b: &'a [u8]) -> Option<&'a [u8]> {
    side_found(save, b)?;
    (b.len() == SIZE).then(|| &b[SIZE8..])
}

/// The FOUND bytes, the alone counts and the concussion bytes of side file bytes `b`; None when `b` is no side file
/// of the save bytes `save`. A version-1 file gives no alone counts (all 0), version 1 or 2 no concussion bytes.
pub fn side_found<'a>(save: &[u8], b: &'a [u8]) -> Option<Side<'a>> {
    let ok = b.len() >= HEAD && &b[..6] == MAGIC && b[8..16] == crate::dayloop::fnv(save).to_le_bytes();
    let alone = |b: &[u8]| -> [u8; ALONE] { b[HEAD + COUNT..SIZE2].try_into().expect("8 bytes") };
    match (ok, b.len(), b.get(6..8)) {
        (true, SIZE, Some(v)) if v == VERSION.to_le_bytes() => Some((&b[HEAD..HEAD + COUNT], alone(b), &b[SIZE2..SIZE3])),
        (true, SIZE8, Some(v)) if v == 8u16.to_le_bytes() => Some((&b[HEAD..HEAD + COUNT], alone(b), &b[SIZE2..SIZE3])),
        (true, SIZE7, Some(v)) if v == 7u16.to_le_bytes() => Some((&b[HEAD..HEAD + COUNT], alone(b), &b[SIZE2..SIZE3])),
        (true, SIZE6, Some(v)) if v == 6u16.to_le_bytes() => Some((&b[HEAD..HEAD + COUNT], alone(b), &b[SIZE2..SIZE3])),
        (true, SIZE5, Some(v)) if v == 5u16.to_le_bytes() => Some((&b[HEAD..HEAD + COUNT], alone(b), &b[SIZE2..SIZE3])),
        (true, SIZE4, Some(v)) if v == 4u16.to_le_bytes() => Some((&b[HEAD..HEAD + COUNT], alone(b), &b[SIZE2..SIZE3])),
        (true, SIZE3, Some(v)) if v == 3u16.to_le_bytes() => Some((&b[HEAD..HEAD + COUNT], alone(b), &b[SIZE2..])),
        (true, SIZE2, Some(v)) if v == 2u16.to_le_bytes() => Some((&b[HEAD..HEAD + COUNT], alone(b), &[])),
        (true, SIZE1, Some(v)) if v == 1u16.to_le_bytes() => Some((&b[HEAD..], [0; ALONE], &[])),
        _ => None,
    }
}

/// Is a side file written and read? With `merc_perks` on, or with `perk_display` discover (Insert #15947 part 2: the
/// FOUND bits of the 1.13b traits outlive a restart with New traits off too).
fn side_on() -> bool {
    ja1logic::perks::merc_perks_on() || ja1logic::perks::perk_display() == 1
}

/// After a save `save` was written to `path`: with side_on(), write its side file (an error: one stderr line). With
/// `merc_perks` off the other mod states are as mod off (their defaults).
pub fn after_write(path: &Path, save: &[u8]) {
    if !side_on() {
        return;
    }
    crate::savewrite::write_side(&side_path(path), &tagged_bytes(save, &chunks()));
}

/// After the save bytes `save` from `path` went into the world: with `merc_perks` on, OR its side file's FOUND bits
/// into this run's bits (none or a stale file: no change) and set its alone counts (none, stale or version 1: 0)
/// and its concussions (none, stale, version 1 or 2: none) and the Murderer state (none, stale, version 1..4: none).
/// With `merc_perks` off (perk_display discover) only the FOUND bits are read; the mod states stay as mod off.
pub fn after_load(path: &Path, save: &[u8]) {
    ja1logic::perks::kids_fired_clear(); // Insert #17197 part 2: Roach Motel, no shot of the game before the load
    if !side_on() {
        return;
    }
    let chunks = std::fs::read(crate::iso::any_case(&side_path(path))).ok().and_then(|b| side_chunks(save, &b)).unwrap_or_default();
    if !ja1logic::perks::merc_perks_on() {
        // perk_display discover with New traits off: only the FOUND bits (Insert #15947 part 2)
        ja1logic::perks::found_merge(chunks.iter().find(|c| c.0 == 1 && c.1.len() == COUNT).map_or(&[][..], |c| &c.1[..]));
        return;
    }
    put(&chunks);
}

/// The mod states of this run, as a side file holds them (sidesave::State).
pub fn chunks() -> Vec<(u8, Vec<u8>)> {
    CHUNKS.iter().map(|c| (c.0, (c.1)())).collect()
}

/// The states of `chunks` go into this run; a state that is not there gets its default. FOUND is an OR: a trait that the
/// player saw stays seen.
fn put(chunks: &[(u8, Vec<u8>)]) {
    for c in CHUNKS.iter() {
        (c.2)(chunks.iter().find(|x| x.0 == c.0 && x.1.len() == c.3).map_or(&[][..], |x| &x.1[..]));
    }
    ja1logic::perks::mentor_clear(); // Insert #15515 part 3: Mentor half points are not saved
}

/// The same for a copy in memory (sidesave::State): with `merc_perks` off the states stay, as in after_load.
pub fn put_back(chunks: &[(u8, Vec<u8>)]) {
    if ja1logic::perks::merc_perks_on() {
        put(chunks);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bytes round-trip; another save's bytes, a short file or a wrong magic give None.
    #[test]
    fn side_round_trip() {
        let mut f = vec![0u8; COUNT];
        f[12] = 1;
        f[5] = 2;
        let mut c = vec![0u8; CONC];
        c[80] = 9;
        let laz: Vec<u8> = (0..ja1logic::perks::LAZARUS_BYTES as u8).collect();
        let mut io = vec![0u8; ja1logic::perks::IN_OUT_BYTES];
        io[..5].copy_from_slice(&[2, 1, 11, 0x1D, 3]);
        let b = side_bytes(b"day save", &f, &[1, 0, 2], &c, &[0, 2, 1], &[4, 18], &laz, &[7], &io, &[1, 0, 0, 0, 0, 0, 0, 0x80, 2]);
        assert_eq!(b.len(), SIZE);
        // Insert #15515 part 8: the Follow My Lead bytes; a version-8 file has none, keeps its In and Out bytes
        let fl = [1u8, 0, 0, 0, 0, 0, 0, 0x80, 2, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(side_follow(b"day save", &b), Some(&fl[..]));
        let mut v8 = b[..SIZE8].to_vec();
        v8[6] = 8;
        assert_eq!((side_in_out(b"day save", &v8), side_follow(b"day save", &v8)), (Some(&io[..]), None));
        let mut v9s = b[..SIZE8].to_vec();
        v9s[6] = 9;
        assert_eq!(side_found(b"day save", &v9s), None, "version 9 with the version-8 size");
        // Insert #15515 part 6: the In and Out bytes; a version-7 file has none, keeps its Prankster byte
        assert_eq!(side_in_out(b"day save", &b), Some(&io[..]));
        let mut v7 = b[..SIZE7].to_vec();
        v7[6] = 7;
        assert_eq!((side_prank(b"day save", &v7), side_in_out(b"day save", &v7)), (Some(&[7][..]), None));
        let mut v8s = b[..SIZE7].to_vec();
        v8s[6] = 8;
        assert_eq!(side_found(b"day save", &v8s), None, "version 8 with the version-7 size");
        // Insert #15515 part 5: the Prankster byte (none = 0xFF); a version-6 file has none, keeps its Lazarus bytes
        assert_eq!(side_prank(b"day save", &b), Some(&[7][..]));
        assert_eq!(side_bytes(b"day save", &f, &[], &c, &[], &[], &[], &[], &[], &[])[SIZE6], ja1logic::perks::PRANK_NONE);
        let mut v6 = b[..SIZE6].to_vec();
        v6[6] = 6;
        assert_eq!((side_lazarus(b"day save", &v6), side_prank(b"day save", &v6)), (Some(&laz[..]), None));
        let mut v7s = b[..SIZE6].to_vec();
        v7s[6] = 7;
        assert_eq!(side_found(b"day save", &v7s), None, "version 7 with the version-6 size");
        // Insert #15349: the Murderer bytes; a version-4 file has none, keeps its Dug In bytes
        assert_eq!(side_murder(b"day save", &b), Some(&[4, 18][..]));
        assert_eq!(&side_bytes(b"day save", &f, &[], &c, &[], &[], &[], &[], &[], &[])[SIZE4..SIZE5], &[0, ja1logic::perks::MURDER_NONE]);
        // Insert #15515 part 1: the Lazarus bytes; a version-5 file has none, keeps its Murderer bytes
        assert_eq!(side_lazarus(b"day save", &b), Some(&laz[..]));
        assert!(side_bytes(b"day save", &f, &[], &c, &[], &[], &[], &[], &[], &[])[SIZE5..SIZE6].iter().all(|&x| x == 0));
        let mut v5 = b[..SIZE5].to_vec();
        v5[6] = 5;
        assert_eq!((side_murder(b"day save", &v5), side_lazarus(b"day save", &v5)), (Some(&[4, 18][..]), None));
        let mut v6s = b[..SIZE5].to_vec();
        v6s[6] = 6;
        assert_eq!(side_found(b"day save", &v6s), None, "version 6 with the version-5 size");
        let mut v4 = b[..SIZE4].to_vec();
        v4[6] = 4;
        assert_eq!(side_found(b"day save", &v4), Some((&f[..], [1, 0, 2, 0, 0, 0, 0, 0], &c[..])));
        assert_eq!((side_dug(b"day save", &v4), side_murder(b"day save", &v4)), (Some(&[0, 2, 1, 3, 3, 3, 3, 3][..]), None));
        let mut v4x = b.clone();
        v4x[6] = 4;
        assert_eq!(side_found(b"day save", &v4x), None, "version 4 with the version-6 size");
        let mut v5s = b[..SIZE4].to_vec();
        v5s[6] = 5;
        assert_eq!(side_found(b"day save", &v5s), None, "version 5 with the version-4 size");
        assert_eq!(side_found(b"day save", &b), Some((&f[..], [1, 0, 2, 0, 0, 0, 0, 0], &c[..])));
        // Insert #14879: the Dug In bytes (missing ones = stepped, 3); a version-3 file has none
        assert_eq!(side_dug(b"day save", &b), Some(&[0, 2, 1, 3, 3, 3, 3, 3][..]));
        let mut v3 = b[..SIZE3].to_vec();
        v3[6] = 3;
        assert_eq!(side_found(b"day save", &v3), Some((&f[..], [1, 0, 2, 0, 0, 0, 0, 0], &c[..])));
        assert_eq!(side_dug(b"day save", &v3), None);
        let mut v3x = b.clone();
        v3x[6] = 3;
        assert_eq!(side_found(b"day save", &v3x), None, "version 3 with the version-4 size");
        let mut v4s = b[..SIZE3].to_vec();
        assert_eq!(side_found(b"day save", &v4s), None, "version 4 with the version-3 size");
        v4s[6] = 9;
        assert_eq!(side_found(b"day save", &v4s), None, "an unknown version");
        // a version-2 file (before Insert #14780): FOUND bytes and alone counts, no concussions
        let mut v2 = b[..SIZE2].to_vec();
        v2[6] = 2;
        assert_eq!(side_found(b"day save", &v2), Some((&f[..], [1, 0, 2, 0, 0, 0, 0, 0], &[][..])));
        let mut v2x = b.clone();
        v2x[6] = 2;
        assert_eq!(side_found(b"day save", &v2x), None, "version 2 with the version-3 size");
        // a version-1 file (before Insert #14657): FOUND bytes, no alone counts
        let mut v1 = b[..SIZE1].to_vec();
        v1[6] = 1;
        assert_eq!(side_found(b"day save", &v1), Some((&f[..], [0; ALONE], &[][..])));
        let mut v1x = v1.clone();
        v1x.push(0);
        assert_eq!(side_found(b"day save", &v1x), None);
        assert_eq!(side_found(b"other save", &b), None);
        assert_eq!(side_found(b"day save", &b[..SIZE - 1]), None);
        let mut m = b.clone();
        m[0] = b'X';
        assert_eq!(side_found(b"day save", &m), None);
        // a size that fits one version with another version number: no side file
        let mut v2w = v2.clone();
        v2w[6] = 3;
        assert_eq!(side_found(b"day save", &v2w), None, "version-2 size, version 3");
        let mut v1w = v1.clone();
        v1w[6] = 2;
        assert_eq!(side_found(b"day save", &v1w), None, "version-1 size, version 2");
    }

    /// Insert #14910 Part B: a Quick Save then Quick Restore (QUICK.SAV + QUICK.FND through after_write / after_load)
    /// brings back the FOUND bits (OR), the alone counts, the concussion end days and the Dug In bytes; a stale side
    /// file, no side file and an old save give the defaults; mod off writes and reads no side file.
    #[test]
    fn quick_restore_side_state() {
        crate::sidesave::run_alone("perksave::tests::quick_restore_side_state", side_state_case);
    }

    fn side_state_case() {
        use ja1logic::perks as pk;
        let d = std::env::temp_dir().join(format!("ja1-perksave-quick-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let q = d.join("QUICK.SAV");
        let save = b"quick save bytes".to_vec();
        let stepped = pk::DUG_STEP_NOW | pk::DUG_STEP_LAST;
        // mod off: no side file
        pk::merc_perks_set(false);
        after_write(&q, &save);
        let off_file = side_path(&q).exists();
        pk::merc_perks_set(true);
        pk::found_clear();
        pk::find(pk::TURTLE, pk::FOUND_MOD);
        pk::alone_set(&[0, 2, 1]);
        pk::concussion_set(&[]);
        pk::concuss(3, 40, 5);
        pk::dug_set(&[0, pk::DUG_STEP_LAST, pk::DUG_STEP_NOW]);
        pk::murder_set(&[3, pk::IVAN]);
        let laz_state = [3u8, 0, 0, 0, 1, 0, 0, 0, 0, 0, 2];
        pk::lazarus_set(&laz_state);
        let laz_saved = pk::lazarus_bytes();
        pk::prank_set(&[pk::IVAN]);
        let family = [0x2C, 1, 85, 0x2F, 1]; // a dose of day 300 at 85 %, grief until day 303
        pk::family_set(&family);
        pk::papa_set(&[1]); // Insert #17197 part 4: chunk 11, Leon said his line
        after_write(&q, &save);
        let file = std::fs::read(side_path(&q)).unwrap();
        // the same state as a version-9 file (positional): the old-version cases below cut it short
        let file9 = side_bytes(&save, &pk::found_bytes(), &pk::alone_bytes(), &pk::concussion_bytes(), &pk::dug_bytes(),
                               &pk::murder_bytes(), &pk::lazarus_bytes(), &pk::prank_bytes(), &pk::in_out_bytes(),
                               &pk::follow_bytes());
        // the game goes on: other state
        pk::found_clear();
        pk::find(pk::WINK, pk::FOUND_MOD);
        pk::alone_set(&[]);
        pk::concussion_set(&[]);
        pk::dug_set(&[]);
        pk::murder_set(&[]);
        pk::lazarus_set(&[]);
        pk::prank_set(&[]);
        pk::family_set(&[]);
        pk::papa_set(&[]);
        after_load(&q, &save);
        assert_eq!(pk::papa_bytes(), [1]);
        let family_back = (pk::family_bytes(), pk::grief_hit(pk::LEON, 302), pk::grief_hit(pk::LEON, 303));
        let prank_back = pk::prank_mark();
        let murder_back = pk::murder_bytes();
        let laz_back = (pk::lazarus_bytes() == laz_saved, pk::lazarus_dying(5));
        let back = (pk::found(pk::TURTLE) & pk::FOUND_MOD, pk::found(pk::WINK) & pk::FOUND_MOD, pk::alone_bytes(),
                    pk::concussion_days(40, 5), pk::dug_bytes());
        // a stale side file (other save bytes) = defaults; the FOUND bits stay as they are
        after_load(&q, b"another quick save");
        let family_stale = pk::family_bytes();
        assert_eq!(pk::papa_bytes(), [0], "a stale side file");
        let stale = (pk::found(pk::TURTLE) & pk::FOUND_MOD, pk::alone_bytes(), pk::concussed(40, 5), pk::dug_bytes());
        // no side file (an old save) = defaults
        after_load(&q, &save);
        std::fs::remove_file(side_path(&q)).unwrap();
        after_load(&q, &save);
        let none = (pk::alone_bytes(), pk::concussed(40, 5), pk::dug_bytes());
        let murder_none = pk::murder_bytes();
        let laz_none = pk::lazarus_dying(5);
        let prank_none = pk::prank_mark();
        // a version-6 side file (before Prankster): Lazarus kept, no mark
        pk::prank_set(&[pk::IVAN]);
        std::fs::write(side_path(&q), { let mut v = file9[..SIZE6].to_vec(); v[6] = 6; v }).unwrap();
        pk::family_set(&family);
        after_load(&q, &save);
        let family_old = pk::family_bytes();
        let v6 = (pk::lazarus_bytes() == laz_saved, pk::prank_mark());
        // a version-5 side file (before Lazarus): Murderer kept, Lazarus = none
        pk::lazarus_set(&laz_state);
        std::fs::write(side_path(&q), { let mut v = file9[..SIZE5].to_vec(); v[6] = 5; v }).unwrap();
        after_load(&q, &save);
        let v5 = (pk::murder_bytes(), pk::lazarus_dying(5));
        // a version-4 side file (before Murderer): Dug In kept, Murderer = none
        pk::murder_set(&[3, pk::IVAN]);
        std::fs::write(side_path(&q), { let mut v = file9[..SIZE4].to_vec(); v[6] = 4; v }).unwrap();
        after_load(&q, &save);
        let v4 = (pk::dug_bytes()[1], pk::murder_bytes());
        // a version-3 side file (before Dug In): concussion kept, Dug In = stepped
        std::fs::write(side_path(&q), { let mut v = file9[..SIZE3].to_vec(); v[6] = 3; v }).unwrap();
        after_load(&q, &save);
        let v3 = (pk::concussion_days(40, 5), pk::dug_bytes());
        // mod off: the file is not read
        std::fs::write(side_path(&q), &file).unwrap();
        pk::dug_set(&[0; 8]);
        pk::merc_perks_set(false);
        after_load(&q, &save);
        let off_read = pk::dug_bytes();
        pk::murder_set(&[]);
        pk::lazarus_set(&[]);
        pk::prank_set(&[]);
        pk::found_clear();
        pk::concussion_set(&[]);
        pk::alone_set(&[]);
        let _ = std::fs::remove_dir_all(&d);
        assert!(!off_file, "mod off writes no side file");
        assert_eq!(family_back, (family.to_vec(), pk::GRIEF_HIT, 0), "the family state comes back");
        assert_eq!((family_stale, family_old), (vec![0; 5], vec![0; 5]), "a stale or an older side file: none");
        assert_eq!((prank_back, prank_none, v6), (Some(pk::IVAN), None, (true, None)), "Prankster mark");
        assert_eq!((laz_back, laz_none, v5), ((true, 2), 0, ([3, pk::IVAN], 0)));
        assert_eq!(file.len(), HEAD + CHUNKS.iter().map(|c| 3 + c.3).sum::<usize>(), "version 10: every chunk at its size");
        let s = stepped;
        assert_eq!(back, (pk::FOUND_MOD, pk::FOUND_MOD, [0, 2, 1, 0, 0, 0, 0, 0], Some(2),
                          [0, pk::DUG_STEP_LAST, pk::DUG_STEP_NOW, s, s, s, s, s]));
        assert_eq!(stale, (pk::FOUND_MOD, [0; 8], false, [s; 8]));
        assert_eq!(none, ([0; 8], false, [s; 8]));
        assert_eq!(v3, (Some(2), [s; 8]));
        assert_eq!(off_read, [0; 8], "mod off reads no side file");
        assert_eq!((murder_back, murder_none, v4), ([3, pk::IVAN], [0, pk::MURDER_NONE], (pk::DUG_STEP_LAST, [0, pk::MURDER_NONE])));
    }

    /// Insert #15947 part 2: New traits off + Traits = Find: a 1.13b trait that acts marks FOUND, the save writes the
    /// side file, a load brings the bits back and leaves the mod states as they are; Show writes no side file.
    #[test]
    fn find_without_merc_perks() {
        use ja1logic::perks as pk;
        let _g = crate::sound::SCREEN_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let d = std::env::temp_dir().join(format!("ja1-perksave-find-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let q = d.join("DAY.SAV");
        let save = b"day save bytes".to_vec();
        pk::merc_perks_set(false);
        pk::perk_display_set(0);
        pk::found_clear();
        pk::find(9, pk::FOUND_RETAIL);
        let show_found = pk::found(9);
        after_write(&q, &save);
        let show_file = side_path(&q).exists();
        pk::perk_display_set(1);
        pk::find(9, pk::FOUND_RETAIL);
        after_write(&q, &save);
        let find_file = side_path(&q).exists();
        pk::found_clear();
        pk::alone_set(&[0, 2]);
        after_load(&q, &save);
        let back = (pk::found(9), pk::alone_bytes()[1]);
        pk::found_clear();
        after_load(&q, b"another day save");
        let stale = pk::found(9);
        pk::perk_display_set(0);
        pk::found_clear();
        pk::alone_set(&[]);
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!((show_found, show_file), (0, false), "Show + mod off: no FOUND bit, no side file");
        assert!(find_file, "Find + mod off writes the side file");
        assert_eq!(back, (pk::FOUND_RETAIL, 2), "the FOUND bit comes back; the alone counts stay as they are");
        assert_eq!(stale, 0, "a stale side file gives no bit");
    }

    /// Insert #15947 part 4: a version-10 file round-trips its chunks; a reader skips an unknown tag; another save's
    /// bytes or a cut chunk give None; a version-9 file reads as the same chunks.
    #[test]
    fn tagged_chunks() {
        let ch = vec![(1u8, vec![0u8, 2, 1]), (99, vec![7, 7]), (7, vec![18])];
        let b = tagged_bytes(b"save", &ch);
        assert_eq!(side_chunks(b"save", &b), Some(ch.clone()));
        assert_eq!(side_chunks(b"other save", &b), None);
        assert_eq!(side_chunks(b"save", &b[..b.len() - 1]), None, "cut chunk");
        let known: Vec<u8> = side_chunks(b"save", &b).unwrap().iter().map(|c| c.0).filter(|t| CHUNKS.iter().any(|k| k.0 == *t)).collect();
        assert_eq!(known, [1, 7], "tag 99 is skipped by after_load");
        let mut f = vec![0u8; COUNT];
        f[12] = 1;
        let v9 = side_bytes(b"save", &f, &[1, 0, 2], &[], &[], &[4, 18], &[], &[7], &[], &[]);
        let c9 = side_chunks(b"save", &v9).unwrap();
        assert_eq!(c9.iter().map(|c| c.0).collect::<Vec<_>>(), [1, 2, 3, 4, 5, 6, 7, 8, 9]);
        assert_eq!((c9[0].1[12], &c9[1].1[..3], &c9[4].1[..], &c9[6].1[..]), (1, &[1u8, 0, 2][..], &[4u8, 18][..], &[7u8][..]));
        assert_eq!(CHUNKS.iter().filter(|c| c.0 < 10).map(|c| c.3).sum::<usize>(), SIZE - HEAD, "the chunks hold what version 9 held");
    }

    /// The side file sits beside the save with the extension FND.
    #[test]
    fn side_file_name() {
        let d = Path::new("saves").join("IRON");
        assert_eq!(side_path(&d.join("DAY.SAV")), d.join("DAY.FND"));
        assert_eq!(side_path(&d.join("QUICK.SAV")), d.join("QUICK.FND"));
    }
}
