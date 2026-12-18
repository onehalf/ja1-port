//! #93 slice 2 (Insert #15210 item 1): cheats on a QUICK.SAV for the CHEATS tab of the GAMES sheet.
//!
//! The writer restores QUICK.SAV into a World, changes only the cheat's fields, writes the file and restores the new
//! bytes again. Every `quicksave::field_table` field must then be byte-equal to the old one, except the cheat's own
//! bytes (merc slots 0..7 at the cheat's soldier offsets; `ADD` funds: g_balance only). Any other change = no file
//! (the caller keeps the old one). The rules follow tools/cheat.py (heal, medkit) and Insert #15210 item 3 (ADD adds,
//! AIM adds up to 100). Port-only: the 1.13b game has no cheats.
use crate::quickkeep;
use crate::quicksave;
use crate::world::World;
use std::path::{Path, PathBuf};

/// Soldier record size and the merc slots a cheat may touch.
const SOLDIER: usize = 0x200;
const MERCS: usize = 8;
/// defs/types.toml struct.soldier (tools/cheat.py): hp, hpMax, wounds, dead-and-removed, marksmanship.
const HP: usize = 0x183;
const HP_MAX: usize = 0x184;
const WOUNDS: usize = 0x185;
const DEAD: usize = 0x188;
/// Slot in use (0x182; MercDies keeps it set for a merc slot).
const IN_USE: usize = 0x182;
const MARKS: usize = 0x191;
/// Item entry size; the vest place (6), pocket 7; the vest type whose pockets 7 and 8 hold items; the medical kit.
const ITEM: usize = 0x0C;
const VEST: usize = 6;
const POCKET: usize = 7;
const POCKET_VEST: u8 = 0x32;
const MEDKIT: u8 = 0x4A;
/// The head and body places and the armour types the inventory accepts there (docs/spec/inventory.md item_fits;
/// tools/cheat.py HELMETS / BODIES).
const HEAD: usize = 2;
const BODY: usize = 5;
const HELMETS: std::ops::RangeInclusive<u8> = 0x23..=0x26;
const BODIES: std::ops::RangeInclusive<u8> = 0x2D..=0x30;
/// g_balance (0x229FC4) = World::accounts +0x24.
const BALANCE: usize = 0x24;

/// One cheat of the CHEATS tab (Insert #15210 item 3).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cheat {
    /// `ADD n`: g_balance + n.
    Funds(i32),
    /// `HEAL ALL`: every living merc hp = hpMax, wounds 0.
    Heal,
    /// `MEDKITS`: a medical kit in pocket 7 of every living merc (a pocket vest first); pocket 7 full = skipped.
    Medkits,
    /// `AIM +n`: marksmanship + n, at most 100, every living merc.
    Aim(u8),
    /// `BEST ARMOR`: every living merc gets the best helmet (place 2) and body armour (place 5), condition 100.
    Armor,
}

/// The ADD slider values and the AIM slider values (mock v3 c14902).
pub const FUNDS_STEPS: [i32; 4] = [5000, 10000, 25000, 50000];
pub const AIM_STEPS: [u8; 4] = [5, 10, 20, 30];

/// The living merc slots (hpMax set, not dead and removed), as cheat.py `living`.
pub fn living(soldiers: &[u8]) -> Vec<usize> {
    (0..MERCS).filter(|&k| soldiers[SOLDIER * k + HP_MAX] != 0 && soldiers[SOLDIER * k + DEAD] == 0).collect()
}

/// The best helmet and body armour by the armour table the hit code reads (ja1logic attack.rs ExpectedDamage: a
/// helmet counts absorb[type + 15], body armour absorb[type]; s16 entries; a tie keeps the higher type).
pub fn best_armor(w: &World) -> (u8, u8) {
    let ab = |i: usize| w.absorb.get(2 * i..2 * i + 2).map_or(0, |b| i16::from_le_bytes([b[0], b[1]]));
    let helm = HELMETS.max_by_key(|&t| (ab(t as usize + 15), t)).unwrap_or(0x23);
    let body = BODIES.max_by_key(|&t| (ab(t as usize), t)).unwrap_or(0x2D);
    (helm, body)
}

/// The item records BEST ARMOR writes: (place, record) with count 1 and condition 100 (tools/cheat.py `armor`).
fn armor_recs(w: &World) -> [(usize, [u8; ITEM]); 2] {
    let (h, b) = best_armor(w);
    let rec = |t: u8| {
        let mut r = [0u8; ITEM];
        r[..3].copy_from_slice(&[t, 1, 100]);
        r
    };
    [(HEAD, rec(h)), (BODY, rec(b))]
}

/// The living mercs that BEST ARMOR changes.
pub fn armor_room(w: &World) -> usize {
    let recs = armor_recs(w);
    living(&w.soldiers).into_iter().filter(|&k| recs.iter().any(|(p, r)| w.soldiers[SOLDIER * k + ITEM * p..][..ITEM] != r[..])).count()
}

/// The living mercs that HEAL ALL changes (hp below hpMax or wounds), and those MEDKITS gives a kit (pocket 7 empty).
pub fn hurt(w: &World) -> usize {
    living(&w.soldiers).into_iter().filter(|&k| {
        let o = SOLDIER * k;
        w.soldiers[o + HP] != w.soldiers[o + HP_MAX] || w.soldiers[o + WOUNDS] != 0
    }).count()
}

pub fn kit_room(w: &World) -> usize {
    living(&w.soldiers).into_iter().filter(|&k| w.soldiers[SOLDIER * k + ITEM * POCKET] == 0).count()
}

/// The mercs who died in this fight: slot in use (0x182) and dead and removed. A death in the fight (MercDies, op 82,
/// ja1logic death.rs) clears hp, hpMax, wounds, 0x138 and the tile flag of his square, so his record has no body to
/// give back; a QUICK.SAV is written only in a fight (dayloop quick_save), and the day end closes the slots up, so
/// every dead merc of a QUICK.SAV died in the sector of the save. REVIVE stays dim on a QUICK.SAV (Insert #15210
/// item 3, the "needs more than the day-save path" case; note on #93): `./t cheat --revive` works on a day save.
pub fn dead(w: &World) -> usize {
    (0..MERCS).filter(|&k| w.soldiers[SOLDIER * k + IN_USE] != 0 && w.soldiers[SOLDIER * k + DEAD] != 0).count()
}

/// The soldier byte ranges (within one merc record) that cheat `c` may change; funds touch no soldier byte.
fn soldier_ranges(c: Cheat) -> &'static [(usize, usize)] {
    match c {
        Cheat::Funds(_) => &[],
        Cheat::Heal => &[(HP, HP + 1), (WOUNDS, WOUNDS + 1)],
        Cheat::Medkits => &[(ITEM * VEST, ITEM * (POCKET + 1))],
        Cheat::Aim(_) => &[(MARKS, MARKS + 1)],
        Cheat::Armor => &[(ITEM * HEAD, ITEM * (HEAD + 1)), (ITEM * BODY, ITEM * (BODY + 1))],
    }
}

/// Applies `c` to the world; returns false when it has nothing to do (the button is dim).
pub fn apply(w: &mut World, c: Cheat) -> bool {
    let mut changed = false;
    match c {
        Cheat::Funds(n) => {
            let old = i32::from_le_bytes(w.accounts[BALANCE..BALANCE + 4].try_into().unwrap());
            let new = old.saturating_add(n);
            changed = new != old;
            w.accounts[BALANCE..BALANCE + 4].copy_from_slice(&new.to_le_bytes());
        }
        Cheat::Heal => {
            for k in living(&w.soldiers) {
                let o = SOLDIER * k;
                if w.soldiers[o + HP] != w.soldiers[o + HP_MAX] || w.soldiers[o + WOUNDS] != 0 {
                    w.soldiers[o + HP] = w.soldiers[o + HP_MAX];
                    w.soldiers[o + WOUNDS] = 0;
                    changed = true;
                }
            }
        }
        Cheat::Medkits => {
            for k in living(&w.soldiers) {
                let o = SOLDIER * k;
                if w.soldiers[o + ITEM * POCKET] != 0 {
                    continue;
                }
                let mut rec = [0u8; ITEM];
                rec[..3].copy_from_slice(&[POCKET_VEST, 1, 100]);
                if w.soldiers[o + ITEM * VEST] < POCKET_VEST {
                    w.soldiers[o + ITEM * VEST..o + ITEM * (VEST + 1)].copy_from_slice(&rec);
                }
                rec[0] = MEDKIT;
                w.soldiers[o + ITEM * POCKET..o + ITEM * (POCKET + 1)].copy_from_slice(&rec);
                changed = true;
            }
        }
        Cheat::Armor => {
            for k in living(&w.soldiers) {
                for (place, rec) in armor_recs(w) {
                    let o = SOLDIER * k + ITEM * place;
                    if w.soldiers[o..o + ITEM] != rec {
                        w.soldiers[o..o + ITEM].copy_from_slice(&rec);
                        changed = true;
                    }
                }
            }
        }
        Cheat::Aim(n) => {
            for k in living(&w.soldiers) {
                let m = &mut w.soldiers[SOLDIER * k + MARKS];
                let new = (*m as u32 + n as u32).min(100) as u8;
                changed |= new != *m;
                *m = new.max(*m);
            }
        }
    }
    changed
}

/// The cheat has something to do on this world (else its button is dim).
pub fn can(w: &World, c: Cheat) -> bool {
    apply(&mut w.clone(), c)
}

/// The changes of `after` against `before` outside what cheat `c` may change; empty = allowed.
pub fn outside(before: &World, after: &World, c: Cheat) -> Vec<String> {
    let (a, b) = (quicksave::field_table(before), quicksave::field_table(after));
    let mut bad = Vec::new();
    for ((name, x), (_, y)) in a.iter().zip(b.iter()) {
        if x == y {
            continue;
        }
        let ok = match *name {
            "w.soldiers" => (0..x.len().min(y.len())).filter(|&i| x[i] != y[i]).all(|i| {
                i / SOLDIER < MERCS && soldier_ranges(c).iter().any(|&(lo, hi)| (lo..hi).contains(&(i % SOLDIER)))
            }) && x.len() == y.len(),
            "w.accounts" => matches!(c, Cheat::Funds(_))
                && x.len() == y.len()
                && (0..x.len()).filter(|&i| x[i] != y[i]).all(|i| (BALANCE..BALANCE + 4).contains(&i)),
            _ => false,
        };
        if !ok {
            bad.push(name.to_string());
        }
    }
    if a.len() != b.len() {
        bad.push("field count".into());
    }
    bad
}

/// The cheated QUICK.SAV bytes of `q`: `base` = a loaded world (the restore target), `jagged` = DAT/JAGGED.DAT.
/// Err = no write (nothing to do, a restore failed, or a change outside the cheat's fields).
pub fn cheat_quick(base: &World, jagged: &[u8], q: &[u8], c: Cheat) -> Result<Vec<u8>, String> {
    cheat_quick_with(base, jagged, q, c, |_| {})
}

/// `cheat_quick` with a hook that runs after the cheat (tests plant a wrong write there).
pub(crate) fn cheat_quick_with(base: &World, jagged: &[u8], q: &[u8], c: Cheat, hook: impl Fn(&mut World))
                               -> Result<Vec<u8>, String> {
    let mut before = base.clone();
    let theme = quicksave::restore(&mut before, jagged, q)?;
    // The plain write of the restored save must give the same bytes: then no byte of `base` goes into the file.
    let mut w = before.clone();
    if !apply(&mut w, c) {
        return Err("nothing to do".into());
    }
    hook(&mut w);
    let out = quicksave::write(&w, theme);
    let mut back = base.clone();
    quicksave::restore(&mut back, jagged, &out)?;
    let bad = outside(&before, &back, c);
    if !bad.is_empty() {
        return Err(format!("refused: changes outside the cheat in {}", bad.join(", ")));
    }
    if quicksave::field_table(&w) != quicksave::field_table(&back) {
        return Err("refused: the round trip differs".into());
    }
    Ok(out)
}

/// GAME.TXT keys (Insert #15210 items 4 and 5): the count of cheats used, and a sum of the QUICK.SAV that the last
/// cheat wrote (the same sum = no new keep: the save is cheated already).
const CHEATS_KEY: &str = "cheats";
const SUM_KEY: &str = "cheat_quick";

/// FNV-1a 64 of the bytes, as hex (only to see that QUICK.SAV is the file the last cheat wrote).
fn sum(b: &[u8]) -> String {
    format!("{:016x}", b.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &x| (h ^ x as u64).wrapping_mul(0x100_0000_01b3)))
}

/// The value of `key` in the GAME.TXT of `dir`.
pub fn info_get(dir: &Path, key: &str) -> Option<String> {
    let t = std::fs::read_to_string(crate::iso::any_case(&dir.join(crate::games::INFO))).ok()?;
    t.lines().find_map(|l| {
        let (k, v) = l.split('#').next()?.split_once('=')?;
        (k.trim() == key).then(|| v.trim().to_string())
    })
}

/// The GAME.TXT text `t` with `key = val` (the other lines stay; an empty text gets this line only).
fn info_set(t: &str, key: &str, val: &str) -> String {
    let mut found = false;
    let mut out: Vec<String> = t
        .lines()
        .map(|l| match l.split('#').next().and_then(|a| a.split_once('=')) {
            Some((k, _)) if k.trim() == key && !found => {
                found = true;
                format!("{} = {}", key, val)
            }
            _ => l.to_string(),
        })
        .collect();
    if !found {
        out.push(format!("{} = {}", key, val));
    }
    out.join("\n") + "\n"
}

/// Item 5: the cheats used in the game of `dir` (0 = none; the GAMES help line says "Cheats used" when > 0).
pub fn cheats_used(dir: &Path) -> u32 {
    info_get(dir, CHEATS_KEY).and_then(|v| v.parse().ok()).unwrap_or(0)
}

/// Items 1, 4, 5, 6: cheat `c` on the QUICK.SAV of game folder `dir` at once (no APPLY). Before the first cheat on
/// this QUICK.SAV the day files are kept as `CHEAT hh:mm` (returned). Err = the red help line; the files stay.
/// Insert #16326 part 2: the side files that fit the old QUICK.SAV get the hash of the new one (no cheat changes the
/// order of the team store, so the record numbers in QUICK.GUN stay right). QUICK.SAV, its side files and GAME.TXT change
/// together or not at all.
pub fn cheat_game(dir: &Path, base: &World, jagged: &[u8], c: Cheat, ns: u128) -> Result<Option<PathBuf>, String> {
    cheat_game_at(dir, base, jagged, c, ns, None)
}

/// `cheat_game`; `fail_at` (tests) = the number of the file whose write fails.
fn cheat_game_at(dir: &Path, base: &World, jagged: &[u8], c: Cheat, ns: u128, fail_at: Option<usize>)
                 -> Result<Option<PathBuf>, String> {
    if crate::games::held(dir) {
        return Err("The game runs in another copy of the port: close it first.".into());
    }
    let Some((_, path)) = quickkeep::set_files(dir).into_iter().find(|(n, _)| n == "QUICK.SAV") else {
        return Err("No QUICK.SAV: no day in progress.".into());
    };
    let q = std::fs::read(&path).map_err(|e| format!("{}: {}", path.display(), e))?;
    let out = cheat_quick(base, jagged, &q, c)?;
    let mut files = vec![(path.clone(), out.clone())];
    files.extend(crate::sidesave::rebound(&path, &q, &out)?);
    let info = crate::iso::any_case(&dir.join(crate::games::INFO));
    let t = std::fs::read_to_string(&info).unwrap_or_default();
    let t = info_set(&info_set(&t, CHEATS_KEY, &(cheats_used(dir) + 1).to_string()), SUM_KEY, &sum(&out));
    files.push((info, t.into_bytes()));
    let mut kept = None;
    if info_get(dir, SUM_KEY).as_deref() != Some(sum(&q).as_str()) {
        let (folder, name) = quickkeep::word_folder(&dir.join(quickkeep::KEPT), ns, "CHEAT");
        kept = quickkeep::keep(dir, &folder, &name, quickkeep::Reason::Cheat, true, ns)?;
    }
    if let Err(e) = crate::savewrite::write_all(&files, fail_at) {
        // no cheat, so no CHEAT set: UNDO must not offer one
        if let Some(k) = &kept {
            let _ = std::fs::remove_dir_all(k);
        }
        return Err(format!("{}: {}", path.display(), e));
    }
    Ok(kept)
}

/// Item 4: UNDO = USE of the newest CHEAT set (None = no CHEAT set).
pub fn undo(dir: &Path) -> Option<Result<(), String>> {
    let k = quickkeep::list(dir).into_iter().find(|k| k.reason == quickkeep::Reason::Cheat)?;
    Some(quickkeep::use_set(dir, &k))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> Option<(World, Vec<u8>, std::path::PathBuf)> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe, day) = (root.join("rom/JA1.gog"), root.join("rom/JA.EXE"), root.join("build/DAY_day3.SAV"));
        if !iso.exists() || !day.exists() {
            return None;
        }
        let jagged = crate::iso::Iso::open(iso.to_str().unwrap()).unwrap().read("DAT/JAGGED.DAT").unwrap();
        let w = World::load(iso.to_str().unwrap(), exe.to_str().unwrap(), day.to_str().unwrap()).unwrap();
        Some((w, jagged, root.join("build")))
    }

    /// Soldier bytes (slots 0..7, file offset 2 + 512 k) and g_balance read straight from the QUICK.SAV bytes.
    fn sol(q: &[u8], k: usize, off: usize) -> u8 {
        q[2 + SOLDIER * k + off]
    }

    /// Insert #15210 item 7: each cheat on 3 real quick saves changes only its fields (field table and file bytes
    /// both ways), the round trip restores what it wrote, a planted story write is refused, and a cheat with
    /// nothing to do writes nothing.
    #[test]
    fn cheats_change_only_their_fields() {
        let Some((base, jagged, dir)) = setup() else { return };
        let mut n = 0;
        for name in ["QUICK_t10.SAV", "QUICK_t2.SAV", "QUICK_s59start.SAV"] {
            let Ok(q) = std::fs::read(dir.join(name)) else { continue };
            let mut w0 = base.clone();
            quicksave::restore(&mut w0, &jagged, &q).unwrap();
            let theme = quicksave::restore(&mut base.clone(), &jagged, &q).unwrap();
            let plain = quicksave::write(&w0, theme);
            let live = living(&w0.soldiers);
            assert!(!live.is_empty(), "{name}: no living merc");
            for c in [Cheat::Funds(25000), Cheat::Heal, Cheat::Medkits, Cheat::Aim(10), Cheat::Armor] {
                let out = match cheat_quick(&base, &jagged, &q, c) {
                    Ok(o) => o,
                    Err(e) => {
                        assert!(!can(&w0, c) && e == "nothing to do", "{name} {c:?}: {e}");
                        continue;
                    }
                };
                // the file: only the cheat's bytes differ from the plain write of the same save
                let diff: Vec<usize> = (0..out.len()).filter(|&i| out[i] != plain[i]).collect();
                assert!(!diff.is_empty() && out.len() == plain.len(), "{name} {c:?}: no change");
                for &i in &diff {
                    let ok = match c {
                        Cheat::Funds(_) => false,
                        _ => (2..2 + SOLDIER * MERCS).contains(&i)
                            && soldier_ranges(c).iter().any(|&(lo, hi)| (lo..hi).contains(&((i - 2) % SOLDIER))),
                    };
                    let funds = matches!(c, Cheat::Funds(_));
                    assert!(ok || funds, "{name} {c:?}: byte {i:#x} changed");
                }
                let mut w1 = base.clone();
                quicksave::restore(&mut w1, &jagged, &out).unwrap();
                match c {
                    Cheat::Funds(v) => {
                        let bal = |w: &World| i32::from_le_bytes(w.accounts[BALANCE..BALANCE + 4].try_into().unwrap());
                        assert_eq!(bal(&w1), bal(&w0) + v, "{name}: funds");
                        assert!(diff.len() <= 4, "{name}: funds bytes {}", diff.len());
                    }
                    Cheat::Heal => {
                        for &k in &live {
                            assert_eq!((sol(&out, k, HP), sol(&out, k, WOUNDS)), (sol(&out, k, HP_MAX), 0), "{name}: heal {k}");
                        }
                    }
                    Cheat::Medkits => {
                        for &k in &live {
                            let was = sol(&plain, k, ITEM * POCKET);
                            let want = if was != 0 { was } else { MEDKIT };
                            assert_eq!(sol(&out, k, ITEM * POCKET), want, "{name}: medkit {k}");
                            assert!(sol(&out, k, ITEM * VEST) >= POCKET_VEST || was != 0, "{name}: vest {k}");
                        }
                    }
                    Cheat::Armor => {
                            let (h, b) = best_armor(&w0);
                            for &k in &live {
                                assert_eq!(&out[2 + SOLDIER * k + ITEM * HEAD..][..3], &[h, 1, 100], "{name}: helmet {k}");
                                assert_eq!(&out[2 + SOLDIER * k + ITEM * BODY..][..3], &[b, 1, 100], "{name}: body {k}");
                            }
                        }
                    Cheat::Aim(v) => {
                        for &k in &live {
                            let old = sol(&plain, k, MARKS) as u32;
                            assert_eq!(sol(&out, k, MARKS) as u32, (old + v as u32).min(100).max(old), "{name}: aim {k}");
                        }
                    }
                }
                // a second cheat on the cheated file works on the new bytes (no stale copy)
                if let Cheat::Funds(v) = c {
                    let again = cheat_quick(&base, &jagged, &out, c).unwrap();
                    let mut w2 = base.clone();
                    quicksave::restore(&mut w2, &jagged, &again).unwrap();
                    let bal = |w: &World| i32::from_le_bytes(w.accounts[BALANCE..BALANCE + 4].try_into().unwrap());
                    assert_eq!(bal(&w2), bal(&w0) + 2 * v);
                }
                n += 1;
            }
            // a planted write to a story byte (and to a soldier byte outside the cheat) is refused
            let story = cheat_quick_with(&base, &jagged, &q, Cheat::Funds(5000), |w| w.story[3] ^= 1);
            let e = story.unwrap_err(); assert!(e.starts_with("refused"), "{name}: story write not refused: {e}");
            let other = cheat_quick_with(&base, &jagged, &q, Cheat::Heal.min_or_funds(&w0), |w| w.soldiers[MARKS] ^= 1);
            assert!(other.unwrap_err().contains("w.soldiers"), "{name}: soldier write not refused");
            // an enemy slot is never a cheat byte
            let enemy = cheat_quick_with(&base, &jagged, &q, Cheat::Aim(5), |w| w.soldiers[SOLDIER * 40 + MARKS] ^= 1);
            assert!(enemy.is_err(), "{name}: enemy slot write not refused");
        }
        assert!(n >= 9, "only {n} cheat runs");
    }

    /// BEST ARMOR picks the top of the armour table (own s16 reader): no helmet / body type of the inventory is better.
    #[test]
    fn dead_counts_a_death_in_the_fight() {
        // q_fire of validate/save_xcompat.py: a blast kills Larry (profile 12, slot 7) in a port fight; Quick Save.
        let Some((w0, jagged, dir)) = setup() else { return };
        let Ok(q) = std::fs::read(dir.join("xcompat/q_fire/QUICK.SAV")) else { return };
        let mut w = w0.clone();
        quicksave::restore(&mut w, &jagged, &q).unwrap();
        assert_eq!(sol(&q, 7, 0x179), 12);
        assert_eq!((dead(&w), sol(&q, 7, HP_MAX)), (1, 0), "Larry dead in the fight, hpMax cleared");
        let Ok(q2) = std::fs::read(dir.join("QUICK_t2.SAV")) else { return };
        quicksave::restore(&mut w, &jagged, &q2).unwrap();
        assert_eq!(dead(&w), 0);
    }

    /// Insert #15210 item 7: `apply` on a day save against tools/cheat.py on the same save (`./t cheat --xcheck`
    /// writes the files into $JA1_XCHECK and runs this test): heal, medkit, armor, aim +10, funds +10,000 must give
    /// the same soldier bytes and the same g_balance.
    #[test]
    #[ignore]
    fn xcheck_day_save() {
        let dir = std::path::PathBuf::from(std::env::var("JA1_XCHECK").expect("JA1_XCHECK"));
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe) = (root.join("rom/JA1.gog"), root.join("rom/JA.EXE"));
        let load = |n: &str| World::load(iso.to_str().unwrap(), exe.to_str().unwrap(), dir.join(n).to_str().unwrap()).unwrap();
        let base = load("base.SAV");
        assert_eq!(best_armor(&base), (0x26, 0x30), "xcheck: the tool's armour pair is not best_armor");
        let mut bad = Vec::new();
        for (name, c) in [("heal", Cheat::Heal), ("medkit", Cheat::Medkits), ("armor", Cheat::Armor), ("aim", Cheat::Aim(10)),
                          ("funds", Cheat::Funds(10000))] {
            let mut w = base.clone();
            assert!(apply(&mut w, c), "xcheck: {} has nothing to do", name);
            let t = load(&format!("{}.SAV", name));
            let diff: Vec<usize> = (0..w.soldiers.len()).filter(|&i| w.soldiers[i] != t.soldiers[i]).collect();
            if !diff.is_empty() || w.accounts[BALANCE..BALANCE + 4] != t.accounts[BALANCE..BALANCE + 4] {
                bad.push(format!("{}: {} soldier bytes differ (first {:?}), balance {:?} vs {:?}", name, diff.len(),
                                 diff.first().map(|i| (i / SOLDIER, i % SOLDIER)), &w.accounts[BALANCE..BALANCE + 4],
                                 &t.accounts[BALANCE..BALANCE + 4]));
            }
            println!("xcheck {}: Rust vs ./t cheat {}", name, if bad.is_empty() { "equal" } else { "differ" });
        }
        assert!(bad.is_empty(), "xcheck: {}", bad.join("; "));
    }

    #[test]
    fn best_armor_is_the_top() {
        let Some((base, ..)) = setup() else { return };
        let v = |i: usize| i16::from_le_bytes([base.absorb[2 * i], base.absorb[2 * i + 1]]);
        let (h, b) = best_armor(&base);
        crate::elog!("best armor: helmet {h:#x} ({}), body {b:#x} ({})", v(h as usize + 15), v(b as usize));
        assert!(HELMETS.contains(&h) && BODIES.contains(&b));
        assert!((0x23..=0x26).all(|t: usize| v(t + 15) <= v(h as usize + 15)));
        assert!((0x2D..=0x30).all(|t: usize| v(t) <= v(b as usize)));
        assert!(v(h as usize + 15) > 0 && v(b as usize) > 0, "empty armour table");
    }

    /// AIM caps at 100 and a merc at 100 makes the button dim; HEAL on a healed team is dim.
    #[test]
    fn dim_when_nothing_to_do() {
        let Some((base, jagged, dir)) = setup() else { return };
        let Ok(q) = std::fs::read(dir.join("QUICK_t2.SAV")) else { return };
        let mut w = base.clone();
        quicksave::restore(&mut w, &jagged, &q).unwrap();
        for k in living(&w.soldiers) {
            w.soldiers[SOLDIER * k + MARKS] = 97;
        }
        let mut a = w.clone();
        assert!(apply(&mut a, Cheat::Aim(30)));
        assert!(living(&a.soldiers).iter().all(|&k| a.soldiers[SOLDIER * k + MARKS] == 100));
        assert!(!can(&a, Cheat::Aim(5)), "AIM at 100 not dim");
        let mut h = w.clone();
        apply(&mut h, Cheat::Heal);
        assert!(!can(&h, Cheat::Heal), "HEAL on a healed team not dim");
        let mut a2 = w.clone();
        assert!(apply(&mut a2, Cheat::Armor) && !can(&a2, Cheat::Armor) && armor_room(&a2) == 0, "ARMOR twice not dim");
        let mut m = w.clone();
        apply(&mut m, Cheat::Medkits);
        assert!(!can(&m, Cheat::Medkits), "MEDKITS twice not dim");
        assert!(can(&w, Cheat::Funds(5000)) && !can(&w, Cheat::Funds(0)));
    }

    /// Items 4, 5, 6: two cheats on a game folder keep one CHEAT set (before the first), count 2 in GAME.TXT (the dg
    /// line stays), UNDO gives back the old QUICK.SAV bytes; a held lock refuses and leaves the file byte-same.
    #[test]
    fn keep_count_undo_lock() {
        let Some((base, jagged, dir)) = setup() else { return };
        let Ok(q) = std::fs::read(dir.join("QUICK_t2.SAV")) else { return };
        let g = std::env::temp_dir().join(format!("ja1-cheat-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&g);
        std::fs::create_dir_all(&g).unwrap();
        std::fs::write(g.join("QUICK.SAV"), &q).unwrap();
        std::fs::write(g.join(crate::games::INFO), crate::games::info_text(false)).unwrap();
        let ns = 1_700_000_000u128 * 1_000_000_000;
        let k1 = cheat_game(&g, &base, &jagged, Cheat::Funds(5000), ns).unwrap();
        assert!(k1.is_some(), "no keep before the first cheat");
        let k2 = cheat_game(&g, &base, &jagged, Cheat::Funds(5000), ns + 60_000_000_000).unwrap();
        assert!(k2.is_none(), "a second keep on a cheated save");
        assert_eq!(cheats_used(&g), 2);
        assert_eq!(crate::games::made_with(&g), Some(false), "GAME.TXT lost the dg line");
        let sets: Vec<_> = quickkeep::list(&g).into_iter().filter(|k| k.reason == quickkeep::Reason::Cheat).collect();
        assert_eq!(sets.len(), 1);
        assert!(sets[0].name.starts_with("CHEAT ") && sets[0].auto, "{}", sets[0].name);
        let cheated = std::fs::read(g.join("QUICK.SAV")).unwrap();
        assert!(cheated != q);
        // the lock of a running port: refused, the file byte-same
        let lock = crate::games::lock(&g).unwrap();
        let held = std::thread::spawn({
            let (g, base, jagged) = (g.clone(), base.clone(), jagged.clone());
            move || cheat_game(&g, &base, &jagged, Cheat::Heal, ns)
        }).join().unwrap();
        drop(lock);
        assert!(held.is_err() && std::fs::read(g.join("QUICK.SAV")).unwrap() == cheated, "lock not respected");
        undo(&g).unwrap().unwrap();
        assert!(std::fs::read(g.join("QUICK.SAV")).unwrap() == q, "UNDO did not give the old bytes back");
        let _ = std::fs::remove_dir_all(&g);
    }

    /// Insert #16326 part 2: the side files go with the save through each cheat and UNDO.
    #[test]
    fn side_files_go_with_the_cheat() {
        crate::sidesave::run_alone("setupcheat::tests::side_files_go_with_the_cheat", side_files_case);
    }

    /// The files of folder `g` (GAME.TXT too, no kept sets), by name.
    fn folder(g: &Path) -> Vec<(String, Vec<u8>)> {
        let mut v: Vec<_> = std::fs::read_dir(g).unwrap().flatten().filter(|e| e.path().is_file())
            .map(|e| (e.file_name().to_string_lossy().into_owned(), std::fs::read(e.path()).unwrap())).collect();
        v.sort();
        v
    }

    fn side_files_case() {
        use ja1logic::guns::{mark_of, store_type, BURST, GUN_ROLES, MORE_GUNS};
        let Some((base, jagged, dir)) = setup() else { return };
        ja1logic::fanfix::extra_set([GUN_ROLES, BURST, MORE_GUNS].iter().fold(0, |m, x| m | 1 << (x - 1)));
        let g = std::env::temp_dir().join(format!("ja1-cheat-sides-{}", std::process::id()));
        let mut runs = 0;
        for name in ["QUICK_t10.SAV", "QUICK_t2.SAV", "QUICK_s59start.SAV"] {
            let Ok(q) = std::fs::read(dir.join(name)) else { continue };
            // the quick save with our guns in the team store: an Uzi and a new gun between two Berettas
            let mut w = base.clone();
            let theme = quicksave::restore(&mut w, &jagged, &q).unwrap();
            for (t, m, n, c) in [(3u8, 0u8, 15u8, 90u8), (3, 0x7A, 4, 80), (3, 0, 7, 80), (3, mark_of(6, true), 1, 70)] {
                w.stash_records.push([store_type(t, m), n, c]);
                w.stash_counts[t as usize] += 1;
            }
            w.stash_records.sort_by_key(|&[t, _, c]| (t, std::cmp::Reverse(c as i8)));
            let q = quicksave::write(&w, theme);
            let stats = [[7u8; 12]; 8];
            // what a load of the folder gives: the store with its marks, the seed, and that each side file is valid
            let load = |g: &Path| {
                let p = crate::iso::any_case(&g.join("QUICK.SAV"));
                let q = std::fs::read(&p).unwrap();
                let mut w = base.clone();
                quicksave::restore(&mut w, &jagged, &q).unwrap();
                crate::gunsave::after_load(&p, &q);
                crate::gunsave::stash_load(&p, &q, &mut w.stash_records);
                let rd = |n: &str| std::fs::read(g.join(n)).unwrap();
                let ok = [
                    crate::dayloop::day_stats_from(&q, &rd("QUICK.STS")).is_some_and(|x| x.0 == stats),
                    crate::perksave::side_chunks(&q, &rd("QUICK.FND")) == Some(vec![(1, vec![5; 9])]),
                    crate::daylog::Log::parse(&q, &rd("QUICK.DLG")).is_some_and(|l| l.lines.len() == 1),
                    crate::dgsave::side_records(&q, &rd("QUICK.DGM")).is_some(),
                ];
                (w.stash_records, ja1logic::guns::campaign(), ok)
            };
            for c in [Cheat::Funds(5000), Cheat::Heal, Cheat::Medkits, Cheat::Aim(5), Cheat::Armor] {
                if !can(&w, c) {
                    continue;
                }
                for stale in [false, true] {
                    let _ = std::fs::remove_dir_all(&g);
                    std::fs::create_dir_all(&g).unwrap();
                    std::fs::write(g.join("QUICK.SAV"), &q).unwrap();
                    let of: &[u8] = if stale { b"another save" } else { &q };
                    ja1logic::guns::campaign_set(0x1234_5678);
                    crate::gunsave::after_write(&g.join("QUICK.SAV"), &q, &w.stash_records);
                    std::fs::write(g.join("QUICK.STS"), crate::dayloop::day_stats_file(of, &stats, &[])).unwrap();
                    std::fs::write(g.join("QUICK.FND"), crate::perksave::tagged_bytes(of, &[(1, vec![5; 9])])).unwrap();
                    let mut l = crate::daylog::Log::default();
                    l.push(3, 60, "a line");
                    std::fs::write(g.join("QUICK.DLG"), l.bytes(of)).unwrap();
                    std::fs::write(g.join("QUICK.DGM"), crate::dgsave::side_bytes(of, &vec![9; 77 * 0x5A])).unwrap();
                    let (old, first) = (folder(&g), load(&g));
                    assert_eq!((&first.0, first.1, first.2), (&w.stash_records, 0x1234_5678, [!stale; 4]), "{name} {c:?}: the set before");
                    assert!(first.0.iter().filter(|r| r[0] >= 136).count() == 2, "no gun of ours in the store");
                    cheat_game(&g, &base, &jagged, c, 1_700_000_000_000_000_000).unwrap();
                    assert!(std::fs::read(g.join("QUICK.SAV")).unwrap() != q);
                    ja1logic::guns::campaign_set(0);
                    assert_eq!(load(&g), first, "{name} {c:?} stale {stale}: after the cheat");
                    for (n, b) in folder(&g).iter().filter(|_| stale) {
                        if ["QUICK.STS", "QUICK.FND", "QUICK.DLG", "QUICK.DGM"].contains(&n.as_str()) {
                            assert!(old.iter().any(|o| &o.0 == n && &o.1 == b), "{n}: a stale file changed");
                        }
                    }
                    undo(&g).unwrap().unwrap();
                    ja1logic::guns::campaign_set(0);
                    assert_eq!(load(&g), first, "{name} {c:?} stale {stale}: after UNDO");
                    let now = folder(&g);
                    assert!(old.iter().all(|o| now.contains(o)), "{name} {c:?}: UNDO does not give the old set");
                    runs += 1;
                    if stale || c != Cheat::Funds(5000) {
                        continue;
                    }
                    // a failed write of each of the 7 files: the folder is as before, with no kept set and no part file
                    let kept = quickkeep::list(&g).len();
                    for at in 0..7 {
                        let r = cheat_game_at(&g, &base, &jagged, c, 1_700_000_100_000_000_000, Some(at));
                        assert!(r.is_err(), "file {at}: no error");
                        assert!(folder(&g) == now, "file {at}: the folder is not as before");
                        assert_eq!(quickkeep::list(&g).len(), kept, "file {at}: a kept set of a cheat that failed");
                    }
                }
            }
        }
        let _ = std::fs::remove_dir_all(&g);
        assert!(runs >= 12, "only {runs} runs");
    }

    /// The CHEATS sheet uses a new-game world as base: a cheat gives the same file on the day-3 world.
    #[test]
    fn base_world_does_not_matter() {
        let Some((base, jagged, dir)) = setup() else { return };
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let nb = World::new_game(root.join("rom/JA1.gog").to_str().unwrap(), root.join("rom/JA.EXE").to_str().unwrap(), 0, 0).unwrap();
        let mut n = 0;
        for name in ["QUICK_t10.SAV", "QUICK_t2.SAV", "QUICK_s59start.SAV"] {
            let Ok(q) = std::fs::read(dir.join(name)) else { continue };
            for c in [Cheat::Funds(5000), Cheat::Heal, Cheat::Medkits, Cheat::Aim(5), Cheat::Armor] {
                let (a, b) = (cheat_quick(&base, &jagged, &q, c), cheat_quick(&nb, &jagged, &q, c));
                assert_eq!(a.is_ok(), b.is_ok(), "{name} {c:?}");
                if let (Ok(a), Ok(b)) = (a, b) {
                    assert!(a == b, "{name} {c:?}: the file depends on the base world");
                    n += 1;
                }
            }
        }
        assert!(n >= 6, "only {n} runs");
    }

    impl Cheat {
        /// HEAL when it has work on `w`, else ADD (the planted-fault test needs a cheat that writes).
        fn min_or_funds(self, w: &World) -> Cheat {
            if can(w, self) { self } else { Cheat::Funds(5000) }
        }
    }
}
