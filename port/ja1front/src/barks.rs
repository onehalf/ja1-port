//! Extra merc barks (`more_barks` mod): regular and strained variations from `BARKS/<p>` of the voice pack.
//!
//! Pack layout: one Sir-tech archive `BARKS/<p>` per merc, `<p>` = the decimal profile id. The row "Barks"
//! (`bark_pack`) picks what plays: Orig (the 1994 barks), Mixed (the 1994 barks and the pack) or New (the pack only; a
//! bark that the pack does not have stays the 1994 one).
//!
//! The pack is a separate download (`ja1-port-voices-*.zip`, built by ja1-port `scripts/build-voice-pack.sh`).
//! `barks_dir` finds `BARKS/` in the game folder, beside the program, or one folder under the program (an unzip into its
//! own subfolder). Without it `config::dg_missing("more_barks")` is set: main.rs turns the mod off and the setup
//! row is dead.
//! Members are raw unsigned 8-bit mono PCM at 11025 Hz (silence = `0x80`), named case-insensitively:
//! - Regular lines: `<KIND>_R1.8`, `<KIND>_R2.8`, ... (consecutive from 1)
//! - Strained lines (see [`strained`]): `<KIND>_S1.8`, `<KIND>_S2.8`, ... (consecutive from 1)
//! - More takes of the same words: a letter after the number, `<KIND>_R1B.8`, `<KIND>_R1C.8`, ... (from B, no hole)
//! - Weight of a line (optional): `<KIND>_R4.W`, one byte 1..=9, the share of the line in its pool (no member = 1)
//!
//! Kinds: tactical `ATT`, `OK`, `HIT`, `DIE` (indices 0..3) and cries `BAD`, `GOOD`, `EMPTY`, `NOTHING`, `HMM`
//! (cry indices 0..4, internal keys 4..8).
//!
//! Uses its own PRNG (`AtomicU64` splitmix, optional `JA1_MORE_BARKS_SEED` for deterministic tests) and never
//! touches the game RNG. Keeps a per-`(pack, profile, kind, strained)` last line, so the same words never
//! come twice in a row when a pool has two or more lines. The chance of a line comes from its weight, not from its
//! number of takes: the pack gives the lines written for one merc more weight than the stock lines and the 1994 bark.

use crate::sound::Sample;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Tactical bark member prefixes (op 65 `effect_slot` kinds 0..3).
pub const TACTICAL: [&str; 4] = ["ATT", "OK", "HIT", "DIE"];
/// Cry member prefixes (op 100 `cry` kinds 0..4).
pub const CRIES: [&str; 5] = ["BAD", "GOOD", "EMPTY", "NOTHING", "HMM"];

/// Base playback rate of `SNDS/<p>` and `BARKS/<p>` samples.
pub const RATE: i32 = 0x2B11; // 11025 Hz

/// Which barks play (`ja1.cfg` key `bark_pack`, `JA1_BARK_PACK`, live on H -> MODS).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pack {
    /// The 1994 barks only.
    Orig,
    /// The 1994 barks and the voice pack.
    Mixed,
    /// The voice pack only.
    New,
}

static RNG: AtomicU64 = AtomicU64::new(0);
static LAST_PICK: Mutex<Option<HashMap<(u8, u8, u8, bool), usize>>> = Mutex::new(None);
static ARCHIVES: Mutex<Option<HashMap<PathBuf, Option<Arc<HashMap<String, Arc<Vec<u8>>>>>>>> = Mutex::new(None);
static ROOTS: Mutex<Option<HashMap<PathBuf, Option<PathBuf>>>> = Mutex::new(None);

/// The `BARKS/` folder of `base` (any letter case) when it holds at least one pack archive (a file
/// `BARKS/<p>`).
fn barks_in(base: &Path) -> Option<PathBuf> {
    let b = crate::iso::find_any_case(base, "BARKS").filter(|p| p.is_dir())?;
    let any = std::fs::read_dir(&b).is_ok_and(|r| {
        r.flatten().any(|e| e.path().is_file() && e.file_name().to_string_lossy().parse::<u8>().is_ok())
    });
    any.then_some(b)
}

/// The first of: the game folder `dir`, the program folder `exe_dir`, a folder one level under `exe_dir`, whose
/// `BARKS/` holds a pack. Returns that `BARKS/` path.
fn barks_dir_in(dir: &Path, exe_dir: Option<&Path>) -> Option<PathBuf> {
    if let Some(b) = barks_in(dir) {
        return Some(b);
    }
    let exe = exe_dir?;
    if let Some(b) = barks_in(exe) {
        return Some(b);
    }
    let mut subs: Vec<PathBuf> = std::fs::read_dir(exe).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    subs.sort();
    subs.iter().find_map(|s| barks_in(s))
}

/// The `BARKS/` folder of the voice pack for the game folder `dir` (see the module text), cached per game folder.
pub fn barks_dir(dir: &Path) -> Option<PathBuf> {
    {
        let g = ROOTS.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(r) = g.as_ref().and_then(|c| c.get(dir)) {
            return r.clone();
        }
    }
    let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf));
    let found = barks_dir_in(dir, exe.as_deref());
    let mut g = ROOTS.lock().unwrap_or_else(|e| e.into_inner());
    g.get_or_insert_with(HashMap::new).insert(dir.to_path_buf(), found.clone());
    found
}

/// A voice pack is there for the game folder `dir`.
pub fn installed(dir: &Path) -> bool {
    barks_dir(dir).is_some()
}

/// The value of the row "Barks", from `config::val(config::BARK_PACK)`.
pub fn pack() -> Pack {
    match crate::config::val(crate::config::BARK_PACK) {
        0 => Pack::Orig,
        2 => Pack::New,
        _ => Pack::Mixed,
    }
}

/// The switch: `ja1.cfg` key `more_barks` (`JA1_MORE_BARKS = 1`), and the row "Barks" is not Orig.
pub fn on() -> bool {
    crate::config::on(crate::config::MORE_BARKS) && pack() != Pack::Orig
}

/// Health and breath of soldier record `r` as the mod's barks hear them, both 0..100. Health = the part of max health
/// (+0x184) that is not an open wound (+0x185, the unbandaged points), so a merc with a low max at full health is 100
/// and a bandage counts as healed. (2026-12-24, #137; the 1994 rule takes the plain health +0x183.)
pub fn condition(r: &[u8]) -> (i32, i32) {
    let (max, wounds) = (r[0x184] as i8 as i32, r[0x185] as i8 as i32);
    let health = if max > 0 { 100 - wounds.clamp(0, max) * 100 / max } else { 100 };
    (health, r[0x18A] as i8 as i32)
}

/// Strained when hurt (the 1994 limit 50, on the health of [`condition`]) or winded (breath 40 and below, the maintainer
/// 2026-12-24, #137; the 1994 limit is below 60).
pub fn strained(health: i32, energy: i32) -> bool {
    health < 50 || energy <= 40
}

/// The rate of a merc's 1994 voice while the mod is on: the 1994 slowdown, only when [`strained`].
pub fn rate(health: i32, energy: i32) -> i32 {
    if strained(health, energy) { crate::sound::slot_rate(health, energy) } else { RATE }
}

fn splitmix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn next_rand() -> u64 {
    let mut cur = RNG.load(Ordering::Relaxed);
    if cur == 0 {
        let init = std::env::var("JA1_MORE_BARKS_SEED")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or_else(|| {
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_nanos() as u64)
                    .unwrap_or(1)
            })
            | 1;
        let _ = RNG.compare_exchange(0, init, Ordering::Relaxed, Ordering::Relaxed);
        cur = RNG.load(Ordering::Relaxed);
    }
    loop {
        let nxt = splitmix(cur) | 1;
        match RNG.compare_exchange_weak(cur, nxt, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return nxt,
            Err(actual) => cur = actual,
        }
    }
}

/// A random number in `0..n`. The lowest bit of `next_rand` is always 1 (its state must never be 0), so it goes.
fn below(n: usize) -> usize {
    ((next_rand() >> 1) % n as u64) as usize
}

/// Load and cache the parsed member map of `BARKS/<p>` (case-insensitive path and member names).
fn archive_map(dir: &Path, p: u8) -> Option<Arc<HashMap<String, Arc<Vec<u8>>>>> {
    load_archive_cached(&barks_dir(dir)?.join(p.to_string()))
}

fn load_archive_cached(key: &Path) -> Option<Arc<HashMap<String, Arc<Vec<u8>>>>> {
    {
        let g = ARCHIVES.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(m) = g.as_ref().and_then(|c| c.get(key)) {
            return m.clone();
        }
    }
    let path = crate::iso::any_case(key);
    let loaded = crate::datacache::file(&path).ok().and_then(|bytes| {
        let items = crate::dgconvert::arc_read(&bytes);
        if items.is_empty() {
            return None;
        }
        let mut map = HashMap::with_capacity(items.len());
        for (name, data) in items {
            if !data.is_empty() {
                map.insert(name.to_ascii_uppercase(), Arc::new(data));
            }
        }
        if map.is_empty() { None } else { Some(Arc::new(map)) }
    });
    let mut g = ARCHIVES.lock().unwrap_or_else(|e| e.into_inner());
    let cache = g.get_or_insert_with(HashMap::new);
    cache.insert(key.to_path_buf(), loaded.clone());
    loaded
}

/// One line of a pool: its weight and all its takes.
type Line = (usize, Vec<Sample>);

/// The lines `<kind>_<tag>1`, `<kind>_<tag>2`, ... of `map`, each with its weight (`1.W`) and all its takes (`1.8`,
/// `1B.8`, `1C.8`, ...).
fn lines(map: &HashMap<String, Arc<Vec<u8>>>, kind: &str, tag: char, prefix: &str) -> Vec<Line> {
    let take = |i: usize, letter: &str| {
        let name = format!("{kind}_{tag}{i}{letter}");
        map.get(&format!("{name}.8")).map(|d| Sample { name: format!("{prefix}{name}"), data: d.clone() })
    };
    (1usize..)
        .map_while(|i| {
            let first = take(i, "")?;
            let weight = map.get(&format!("{kind}_{tag}{i}.W")).map_or(1, |d| d[0].clamp(1, 9) as usize);
            Some((weight, std::iter::once(first).chain(('B'..='Z').map_while(|c| take(i, &c.to_string()))).collect()))
        })
        .collect()
}

/// Pick an index of `weights` (each 1 or more), avoiding `prev` when there are two or more.
fn choose_index(key: (u8, u8, u8, bool), weights: &[usize]) -> usize {
    debug_assert!(!weights.is_empty());
    if weights.len() == 1 {
        return 0;
    }
    let mut g = LAST_PICK.lock().unwrap_or_else(|e| e.into_inner());
    let hist = g.get_or_insert_with(HashMap::new);
    let prev = hist.get(&key).copied().filter(|&p| p < weights.len());
    let open = || weights.iter().enumerate().filter(|&(i, _)| Some(i) != prev);
    let mut left = below(open().map(|(_, w)| w).sum());
    let mut idx = 0;
    for (i, &w) in open() {
        idx = i;
        if left < w {
            break;
        }
        left -= w;
    }
    hist.insert(key, idx);
    idx
}

fn pick_from_pool_in(
    dir: &Path,
    pack: Pack,
    p: u8,
    kind_id: u8,
    kind_name: &str,
    prefix: &str,
    is_strained: bool,
    base: Option<Sample>,
) -> Option<(Sample, bool)> {
    if pack == Pack::Orig {
        return None;
    }
    let map = archive_map(dir, p)?;
    let mut pool = if is_strained { lines(&map, kind_name, 'S', prefix) } else { vec![] };
    let strained_pool = !pool.is_empty();
    if !strained_pool {
        pool = lines(&map, kind_name, 'R', prefix);
    }
    if pool.is_empty() {
        return None;
    }
    // The 1994 bark is one more line of a regular pool, and of a strained pool with a single line (else that line
    // would come every time). New leaves it out.
    let base_at = match base {
        Some(b) if pack == Pack::Mixed && (!strained_pool || pool.len() == 1) => {
            pool.insert(0, (1, vec![b]));
            Some(0)
        }
        _ => None,
    };
    let weights: Vec<usize> = pool.iter().map(|l| l.0).collect();
    let idx = choose_index((pack as u8, p, kind_id, strained_pool), &weights);
    let takes = &pool[idx].1;
    let take = if takes.len() > 1 { below(takes.len()) } else { 0 };
    Some((takes[take].clone(), base_at != Some(idx)))
}

/// Pick a tactical bark (`ATT`, `OK`, `HIT`, `DIE`) for profile `p` from the active pack.
/// Returns `Some((sample, from_pack))`; `from_pack` is `false` only for the 1994 bark `base`: JA1's slowdown of a hurt
/// or winded merc is for that one. A take of the pack plays at 11025 Hz.
/// Returns `None` when `Orig` is selected or no extra variants exist for this merc/kind (caller keeps `base` and original rate).
pub fn pick_tactical(dir: &Path, p: u8, kind: usize, is_strained: bool, base: Option<Sample>) -> Option<(Sample, bool)> {
    pick_tactical_pack(dir, pack(), p, kind, is_strained, base)
}

fn pick_tactical_pack(dir: &Path, pack: Pack, p: u8, kind: usize, is_strained: bool, base: Option<Sample>) -> Option<(Sample, bool)> {
    let name = *TACTICAL.get(kind)?;
    pick_from_pool_in(dir, pack, p, kind as u8, name, "", is_strained, base)
}

/// Pick a cry bark (`BAD`, `GOOD`, `EMPTY`, `NOTHING`, `HMM`) for profile `p` from the active pack.
/// Returns `None` when `Orig` is selected or no extra variants exist for this merc/cry (caller keeps `base`).
pub fn pick_cry(dir: &Path, p: u8, cry_idx: usize, is_strained: bool, base: Option<Sample>) -> Option<Sample> {
    pick_cry_pack(dir, pack(), p, cry_idx, is_strained, base)
}

fn pick_cry_pack(dir: &Path, pack: Pack, p: u8, cry_idx: usize, is_strained: bool, base: Option<Sample>) -> Option<Sample> {
    let name = *CRIES.get(cry_idx)?;
    pick_from_pool_in(dir, pack, p, 4 + cry_idx as u8, name, "voc:", is_strained, base).map(|(s, _)| s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_fixture(tag: &str, p: u8, items: &[(&str, u8)]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ja1_barks_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let sub = dir.join("BARKS");
        std::fs::create_dir_all(&sub).unwrap();
        let members: Vec<(String, Vec<u8>)> = items.iter().map(|&(n, b)| (n.to_string(), vec![b; 16])).collect();
        let arc = crate::dgconvert::arc_write(p.to_string().as_bytes(), &members, members.len().max(79) + 1);
        std::fs::write(sub.join(p.to_string()), arc).unwrap();
        dir
    }

    fn base_sample(name: &str, b: u8) -> Sample {
        Sample { name: name.to_string(), data: Arc::new(vec![b; 16]) }
    }

    #[test]
    fn strained_limits_and_rate() {
        assert!(!strained(50, 41));
        assert!(!strained(80, 90));
        assert!(strained(49, 60));
        assert!(strained(50, 40));
        assert!(strained(20, 20));
        assert_eq!(rate(50, 41), RATE);
        assert_eq!(rate(49, 60), RATE - 5);
        assert_eq!(rate(50, 40), RATE - 100);
    }

    /// Only open wounds and breath count: not a low max health, not bandaged health.
    #[test]
    fn condition_counts_open_wounds_and_breath() {
        let c = |hp: u8, max: u8, wounds: u8, energy: u8| {
            let mut r = vec![0u8; 512];
            (r[0x183], r[0x184], r[0x185], r[0x18A]) = (hp, max, wounds, energy);
            let (h, e) = condition(&r);
            (h, strained(h, e))
        };
        assert_eq!(c(37, 37, 0, 100), (100, false), "low max, full health");
        assert_eq!(c(30, 80, 0, 100), (100, false), "all bandaged");
        assert_eq!(c(40, 80, 40, 100), (50, false));
        assert_eq!(c(39, 80, 41, 100), (49, true));
        assert_eq!(c(18, 37, 19, 100), (49, true), "low max, hurt");
        assert_eq!(c(37, 37, 0, 41), (100, false), "a little winded");
        assert_eq!(c(37, 37, 0, 40), (100, true), "winded");
        assert_eq!(c(0, 80, 80, 100), (0, true));
        assert_eq!(c(80, 80, 0xFF, 100), (100, false), "a negative wound byte is no wound");
        assert_eq!(c(0, 0, 0, 100), (100, false));
    }

    #[test]
    fn regular_pool_includes_base_and_never_repeats() {
        let dir = write_fixture("reg", 3, &[("ATT_R1.8", 10), ("ATT_R2.8", 20), ("ATT_R3.8", 30)]);
        RNG.store(42, Ordering::Relaxed);
        let base = base_sample("ATT", 1);
        let mut seen = std::collections::BTreeSet::new();
        let mut prev = String::new();
        for _ in 0..40 {
            let (s, from_pack) = pick_tactical(&dir, 3, 0, false, Some(base.clone())).unwrap();
            assert_eq!(from_pack, s.name != "ATT");
            assert_ne!(s.name, prev, "consecutive repeat of {}", s.name);
            prev = s.name.clone();
            seen.insert(s.name);
        }
        assert_eq!(seen.len(), 4, "expected base + 3 regular variants, got {seen:?}");
        assert!(seen.contains("ATT"));
        assert!(seen.contains("ATT_R1"));
        assert!(seen.contains("ATT_R2"));
        assert!(seen.contains("ATT_R3"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn strained_uses_s_pool_and_falls_back_when_missing() {
        let dir = write_fixture("str", 16, &[
            ("OK_R1.8", 10),
            ("OK_S1.8", 40),
            ("OK_S2.8", 41),
            ("DIE_R1.8", 50),
        ]);
        RNG.store(123, Ordering::Relaxed);
        let mut seen = std::collections::BTreeSet::new();
        let mut prev = String::new();
        for _ in 0..20 {
            let (s, native_s) = pick_tactical(&dir, 16, 1, true, Some(base_sample("OK", 1))).unwrap();
            assert!(native_s, "OK strained should use _S* pool");
            assert_ne!(s.name, prev);
            prev = s.name.clone();
            seen.insert(s.name);
        }
        assert_eq!(seen, ["OK_S1", "OK_S2"].into_iter().map(String::from).collect());

        // DIE has no _S* lines: strained falls back to the regular pool. Only the 1994 bark is slowed.
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..4 {
            let (s, from_pack) = pick_tactical(&dir, 16, 3, true, Some(base_sample("DIE", 2))).unwrap();
            assert_eq!(from_pack, s.name == "DIE_R1", "{}", s.name);
            seen.insert(s.name);
        }
        assert_eq!(seen.len(), 2);

        // HIT has no variants at all: returns None.
        assert!(pick_tactical(&dir, 16, 2, false, Some(base_sample("HIT", 3))).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Takes of the same words are one line: never twice in a row, every take comes, and three takes give the line no
    /// larger share. A strained pool of one line with two takes gets the 1994 bark, at its own slowed rate.
    #[test]
    fn takes_of_one_line_count_as_one() {
        let dir = write_fixture("takes", 41, &[
            ("ATT_R1.8", 1), ("ATT_R1B.8", 2), ("ATT_R1C.8", 3), ("ATT_R2.8", 4), ("ATT_R3.8", 5), ("ATT_R3C.8", 6),
            ("ATT_S1.8", 7), ("ATT_S1B.8", 8),
        ]);
        RNG.store(42, Ordering::Relaxed);
        let mut n: HashMap<String, usize> = HashMap::new();
        let mut prev = String::new();
        for _ in 0..4000 {
            let (s, _) = pick_tactical(&dir, 41, 0, false, Some(base_sample("ATT", 9))).unwrap();
            let line = s.name.trim_end_matches(['B', 'C']).to_string();
            assert_ne!(line, prev, "the same words twice in a row");
            prev = line.clone();
            *n.entry(s.name).or_default() += 1;
            *n.entry(format!("line {line}")).or_default() += 1;
        }
        for t in ["ATT_R1", "ATT_R1B", "ATT_R1C"] {
            assert!((250..420).contains(&n[t]), "{n:?}");
        }
        for l in ["line ATT", "line ATT_R1", "line ATT_R2", "line ATT_R3"] {
            assert!((900..1100).contains(&n[l]), "{n:?}");
        }
        assert!(!n.contains_key("ATT_R3C"), "a take after a hole");

        let mut seen = std::collections::BTreeSet::new();
        let mut was_base = None;
        for _ in 0..40 {
            let (s, from_pack) = pick_tactical(&dir, 41, 0, true, Some(base_sample("ATT", 9))).unwrap();
            assert_eq!(from_pack, s.name != "ATT");
            assert_ne!(was_base, Some(!from_pack));
            was_base = Some(!from_pack);
            seen.insert(s.name);
        }
        assert_eq!(seen, ["ATT", "ATT_S1", "ATT_S1B"].into_iter().map(String::from).collect());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cry_pool_and_missing_profile() {
        let dir = write_fixture("cry", 24, &[
            ("GOOD_R1.8", 11),
            ("GOOD_S1.8", 22),
            ("BAD_R1.8", 33),
        ]);
        RNG.store(77, Ordering::Relaxed);
        // One strained line: the 1994 cry takes turns with it.
        let good = [0; 4].map(|_| pick_cry(&dir, 24, 1, true, Some(base_sample("voc:GOOD", 1))).unwrap().name);
        assert!(good[0] != good[1] && good[0] == good[2] && good[1] == good[3], "{good:?}");
        assert!(good.contains(&"voc:GOOD".to_string()) && good.contains(&"voc:GOOD_S1".to_string()), "{good:?}");
        assert_eq!(pick_cry(&dir, 24, 1, true, None).unwrap().name, "voc:GOOD_S1");

        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..10 {
            let s = pick_cry(&dir, 24, 0, false, Some(base_sample("voc:BAD", 2))).unwrap();
            seen.insert(s.name);
        }
        assert_eq!(seen, ["voc:BAD", "voc:BAD_R1"].into_iter().map(String::from).collect());

        // Missing profile archive returns None cleanly.
        assert!(pick_tactical(&dir, 59, 0, false, Some(base_sample("ATT", 1))).is_none());
        assert!(pick_cry(&dir, 59, 0, false, Some(base_sample("voc:BAD", 1))).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The pack is found in the game folder, beside the program, or one folder under the program; an empty
    /// `BARKS/` (or none) is no pack.
    #[test]
    fn pack_found_in_game_folder_program_folder_or_one_below() {
        let t = std::env::temp_dir().join(format!("ja1_barks_root_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        let (game, exe) = (t.join("game").join("JA"), t.join("install"));
        std::fs::create_dir_all(&game).unwrap();
        std::fs::create_dir_all(exe.join("saves")).unwrap();
        assert_eq!(barks_dir_in(&game, Some(&exe)), None);
        // An empty pack folder is no pack.
        std::fs::create_dir_all(exe.join("ja1-port-voices-v1").join("barks")).unwrap();
        assert_eq!(barks_dir_in(&game, Some(&exe)), None);
        // One folder under the program, any letter case.
        std::fs::write(exe.join("ja1-port-voices-v1").join("barks").join("3"), b"x").unwrap();
        assert_eq!(barks_dir_in(&game, Some(&exe)), Some(exe.join("ja1-port-voices-v1").join("barks")));
        // Beside the program wins over a subfolder.
        std::fs::create_dir_all(exe.join("BARKS")).unwrap();
        std::fs::write(exe.join("BARKS").join("9"), b"x").unwrap();
        assert_eq!(barks_dir_in(&game, Some(&exe)), Some(exe.join("BARKS")));
        // The game folder wins when it has an archive; another file does not count.
        std::fs::create_dir_all(game.join("BARKS")).unwrap();
        std::fs::write(game.join("BARKS").join("README.txt"), b"x").unwrap();
        assert_eq!(barks_dir_in(&game, Some(&exe)), Some(exe.join("BARKS")));
        std::fs::write(game.join("BARKS").join("12"), b"x").unwrap();
        assert_eq!(barks_dir_in(&game, Some(&exe)), Some(game.join("BARKS")));
        assert_eq!(barks_dir_in(&t.join("none"), None), None);
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn default_switch_is_off() {
        assert!(!on());
    }

    /// The two setup rows: the mod alone turns the barks on, the row "Barks" selects what plays, and `orig` means the
    /// 1994 barks, so the mod does nothing.
    #[test]
    fn setup_rows_select_the_pack() {
        crate::sidesave::run_alone("barks::tests::setup_rows_select_the_pack", || {
            use crate::config::{val, BARK_PACK, MORE_BARKS};
            std::env::set_var("JA1_MORE_BARKS", "1");
            assert_eq!(val(MORE_BARKS), 1);
            for (v, want) in [(0u8, Pack::Orig), (1, Pack::Mixed), (2, Pack::New)] {
                crate::config::set_for_test(BARK_PACK, v);
                assert_eq!(pack(), want);
                assert_eq!(on(), want != Pack::Orig, "{want:?}");
            }
            crate::config::set_for_test(MORE_BARKS, 0);
            crate::config::set_for_test(BARK_PACK, 1);
            assert!(!on());
        });
    }

    /// The pack's own random numbers: the same start gives the same row, the state never becomes 0 (0 = not started, it
    /// would take a new start from the clock), and JA1_MORE_BARKS_SEED sets the start.
    #[test]
    fn random_row_repeats_and_never_stops() {
        crate::sidesave::run_alone("barks::tests::random_row_repeats_and_never_stops", || {
            let row = |start: u64| {
                RNG.store(start, Ordering::Relaxed);
                (0..32).map(|_| next_rand()).collect::<Vec<_>>()
            };
            let a = row(42);
            assert_eq!(a, row(42));
            assert!(a.iter().all(|v| v & 1 == 1), "an even state can reach 0: {a:?}");
            assert_eq!(a.iter().collect::<std::collections::BTreeSet<_>>().len(), 32);
            std::env::set_var("JA1_MORE_BARKS_SEED", "42");
            assert_eq!(row(0), row(43)); // the start is always odd
            std::env::set_var("JA1_MORE_BARKS_SEED", "43");
            assert_eq!(row(0), row(43));
            assert_ne!(row(0), a);
        });
    }

    /// The first numbers of the published splitmix64 for the seeds 0 and 0x9E3779B97F4A7C15.
    #[test]
    fn splitmix_is_the_published_one() {
        assert_eq!(splitmix(0), 0xE220_A839_7B1D_CDAF);
        assert_eq!(splitmix(0x9E37_79B9_7F4A_7C15), 0x6E78_9E6A_A1B9_65F4);
    }

    /// The last pick counts only while it is inside the pool: after a change to a smaller pool every take can come.
    #[test]
    fn a_smaller_pool_gives_every_take() {
        let key = (250, 250, 250, false); // no merc: a history of its own
        for prev in [3, 7] {
            let mut seen = std::collections::BTreeSet::new();
            for _ in 0..200 {
                LAST_PICK.lock().unwrap().get_or_insert_with(HashMap::new).insert(key, prev);
                seen.insert(choose_index(key, &[1; 3]));
            }
            assert_eq!(seen.into_iter().collect::<Vec<_>>(), [0, 1, 2], "last pick {prev}");
        }
    }

    /// Every line of a pool has the same share, whatever the size (an odd random number left the first of 3 out).
    #[test]
    fn every_line_has_the_same_share() {
        for len in 2..=7usize {
            let key = (251, 251, len as u8, false); // no merc: a history of its own
            let mut n = vec![0usize; len];
            for _ in 0..len * 2000 {
                n[choose_index(key, &vec![1; len])] += 1;
            }
            assert!(n.iter().all(|c| (1700..2300).contains(c)), "{len}: {n:?}");
        }
    }

    /// A line with weight 3 comes more often than the stock lines and the 1994 bark, and never twice in a row.
    #[test]
    fn a_heavy_line_comes_more_often() {
        let dir = write_fixture("weight", 78, &[
            ("ATT_R1.8", 1), ("ATT_R2.8", 2), ("ATT_R3.8", 3), ("ATT_R3.W", 3), ("ATT_R4.8", 4), ("ATT_R4B.8", 5), ("ATT_R4.W", 3),
        ]);
        let mut n: HashMap<String, usize> = HashMap::new();
        let mut prev = String::new();
        for _ in 0..9000 {
            let (s, _) = pick_tactical(&dir, 78, 0, false, Some(base_sample("ATT", 9))).unwrap();
            let line = s.name.trim_end_matches('B').to_string();
            assert_ne!(line, prev, "the same words twice in a row");
            prev = line.clone();
            *n.entry(line).or_default() += 1;
        }
        // The share is w * (9 - w) / sum: 8 of 60 for weight 1, 18 of 60 for weight 3.
        for l in ["ATT", "ATT_R1", "ATT_R2"] {
            assert!((1050..1350).contains(&n[l]), "{n:?}");
        }
        for l in ["ATT_R3", "ATT_R4"] {
            assert!((2500..2900).contains(&n[l]), "{n:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Every bark and every cry of a merc has a history of its own.
    #[test]
    fn each_kind_has_its_own_history() {
        let items: Vec<(String, u8)> = TACTICAL.iter().chain(&CRIES).flat_map(|k| [(format!("{k}_R1.8"), 1), (format!("{k}_R2.8"), 2)]).collect();
        let items: Vec<(&str, u8)> = items.iter().map(|(n, b)| (n.as_str(), *b)).collect();
        let dir = write_fixture("hist", 77, &items);
        for k in 0..TACTICAL.len() {
            pick_tactical(&dir, 77, k, false, None).unwrap();
        }
        for c in 0..CRIES.len() {
            pick_cry(&dir, 77, c, false, None).unwrap();
        }
        let g = LAST_PICK.lock().unwrap();
        let mut kinds: Vec<u8> = g.as_ref().unwrap().keys().filter(|k| k.1 == 77).map(|k| k.2).collect();
        kinds.sort();
        assert_eq!(kinds, [0, 1, 2, 3, 4, 5, 6, 7, 8]);
        drop(g);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `installed` tells whether the game folder has a voice pack. The answer is kept per game folder.
    #[test]
    fn installed_needs_a_pack_file() {
        let t = std::env::temp_dir().join(format!("ja1_barks_installed_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        let (with, without) = (t.join("with"), t.join("without"));
        std::fs::create_dir_all(with.join("BARKS")).unwrap();
        std::fs::write(with.join("BARKS").join("9"), b"x").unwrap();
        std::fs::create_dir_all(without.join("BARKS")).unwrap();
        assert!(installed(&with));
        assert!(!installed(&without));
        assert_eq!(barks_dir(&with), Some(with.join("BARKS")));
        let _ = std::fs::remove_dir_all(&t);
        assert!(installed(&with));
    }

    /// Orig = no line of the pack; Mixed = the 1994 bark and the pack; New = the pack only, also for a strained pool of
    /// one line. A bark that the pack does not have stays the 1994 one (`None`) with New too.
    #[test]
    fn orig_mixed_and_new() {
        let dir = write_fixture("modes", 79, &[("ATT_R1.8", 1), ("ATT_R2.8", 2), ("ATT_S1.8", 3), ("BAD_R1.8", 4)]);
        let seen = |pack: Pack, strained: bool| -> Vec<String> {
            let one = || pick_tactical_pack(&dir, pack, 79, 0, strained, Some(base_sample("ATT", 9)));
            let s: std::collections::BTreeSet<_> = (0..60).filter_map(|_| one()).map(|(s, from_pack)| {
                assert_eq!(from_pack, s.name != "ATT");
                s.name
            }).collect();
            s.into_iter().collect()
        };
        assert!(seen(Pack::Orig, false).is_empty() && seen(Pack::Orig, true).is_empty());
        assert_eq!(seen(Pack::Mixed, false), ["ATT", "ATT_R1", "ATT_R2"]);
        assert_eq!(seen(Pack::Mixed, true), ["ATT", "ATT_S1"]);
        assert_eq!(seen(Pack::New, false), ["ATT_R1", "ATT_R2"]);
        assert_eq!(seen(Pack::New, true), ["ATT_S1"]);
        let cry = |pack| pick_cry_pack(&dir, pack, 79, 0, false, Some(base_sample("voc:BAD", 9))).map(|s| s.name);
        assert_eq!(cry(Pack::Orig), None);
        assert_eq!((0..4).map(|_| cry(Pack::New).unwrap()).collect::<Vec<_>>(), ["voc:BAD_R1"; 4]);
        assert!(pick_tactical_pack(&dir, Pack::New, 79, 1, false, Some(base_sample("OK", 9))).is_none(), "no line in the pack");
        assert!(pick_tactical_pack(&dir, Pack::New, 80, 0, false, Some(base_sample("ATT", 9))).is_none(), "no archive");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
