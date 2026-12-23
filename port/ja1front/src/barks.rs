//! Extra merc barks (`more_barks` mod): regular and strained variations from `BARKS/<pack>/<p>` of the voice pack.
//!
//! Pack layout: Sir-tech archive `BARKS/<pack>/<p>` where `<pack>` is `s2pro`, `omnivoice`, or `voxcpm2`, and `<p>`
//! is the decimal profile id. Legacy `BARKS/<p>` is kept as a fallback for `s2pro`.
//!
//! The packs are a separate download (`ja1-port-voices-*.zip`, built by ja1-port `scripts/build-voice-pack.sh`).
//! `root` finds `BARKS/` in the game folder, beside the program, or one folder under the program (an unzip into its
//! own subfolder). Without it `config::dg_missing("more_barks")` is set: main.rs turns the mod off and the setup
//! row is dead.
//! Members are raw unsigned 8-bit mono PCM at 11025 Hz (silence = `0x80`), named case-insensitively:
//! - Regular variants: `<KIND>_R1.8`, `<KIND>_R2.8`, ... (consecutive from 1)
//! - Strained variants (`hp < 50 || energy < 60`): `<KIND>_S1.8`, `<KIND>_S2.8`, ... (consecutive from 1)
//!
//! Kinds: tactical `ATT`, `OK`, `HIT`, `DIE` (indices 0..3) and cries `BAD`, `GOOD`, `EMPTY`, `NOTHING`, `HMM`
//! (cry indices 0..4, internal keys 4..8).
//!
//! Uses its own PRNG (`AtomicU64` splitmix, optional `JA1_MORE_BARKS_SEED` for deterministic tests) and never
//! touches the game RNG. Keeps a per-`(pack, profile, kind, strained)` last-pick index so consecutive barks never
//! repeat when a pool has two or more entries.

use crate::sound::Sample;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Tactical bark member prefixes (op 65 `effect_slot` kinds 0..3).
pub const TACTICAL: [&str; 4] = ["ATT", "OK", "HIT", "DIE"];
/// Cry member prefixes (op 100 `cry` kinds 0..4).
pub const CRIES: [&str; 5] = ["BAD", "GOOD", "EMPTY", "NOTHING", "HMM"];

/// Base playback rate of `SNDS/<p>` and `BARKS/<pack>/<p>` samples.
pub const RATE: i32 = 0x2B11; // 11025 Hz

/// Selectable bark voice pack (`ja1.cfg` key `bark_pack`, `JA1_BARK_PACK`, live on H -> MODS).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pack {
    S2Pro,
    OmniVoice,
    VoxCpm2,
    Orig,
}

static RNG: AtomicU64 = AtomicU64::new(0);
static LAST_PICK: Mutex<Option<HashMap<(u8, u8, u8, bool), usize>>> = Mutex::new(None);
static ARCHIVES: Mutex<Option<HashMap<PathBuf, Option<Arc<HashMap<String, Arc<Vec<u8>>>>>>>> = Mutex::new(None);
static ROOTS: Mutex<Option<HashMap<PathBuf, Option<PathBuf>>>> = Mutex::new(None);

/// The `BARKS/` folder of `base` (any letter case) when it holds at least one pack archive: a file in
/// `BARKS/<pack>/` or a legacy `BARKS/<p>` file.
fn barks_in(base: &Path) -> Option<PathBuf> {
    let b = crate::iso::find_any_case(base, "BARKS").filter(|p| p.is_dir())?;
    let has_file = |d: &Path| std::fs::read_dir(d).is_ok_and(|r| r.flatten().any(|e| e.path().is_file()));
    let packs = [Pack::S2Pro, Pack::OmniVoice, Pack::VoxCpm2].into_iter().filter_map(pack_dir);
    let any_pack = packs.into_iter().any(|s| crate::iso::find_any_case(&b, s).is_some_and(|d| has_file(&d)));
    let legacy = || std::fs::read_dir(&b).is_ok_and(|r| {
        r.flatten().any(|e| e.path().is_file() && e.file_name().to_string_lossy().parse::<u8>().is_ok())
    });
    (any_pack || legacy()).then_some(b)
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

/// Active bark pack from `config::val(config::BARK_PACK)`.
pub fn pack() -> Pack {
    match crate::config::val(crate::config::BARK_PACK) {
        1 => Pack::OmniVoice,
        2 => Pack::VoxCpm2,
        3 => Pack::Orig,
        _ => Pack::S2Pro,
    }
}

/// Subdirectory under `BARKS/` for `pack`, or `None` for original 1994 barks.
pub fn pack_dir(p: Pack) -> Option<&'static str> {
    match p {
        Pack::S2Pro => Some("s2pro"),
        Pack::OmniVoice => Some("omnivoice"),
        Pack::VoxCpm2 => Some("voxcpm2"),
        Pack::Orig => None,
    }
}

/// The switch: `ja1.cfg` key `more_barks` (`JA1_MORE_BARKS = 1`) with an AI pack selected.
pub fn on() -> bool {
    crate::config::on(crate::config::MORE_BARKS) && pack() != Pack::Orig
}

/// Exact JA1 `effect_slot` threshold (`sound.rs`): strained when hurt (`hp < 50`) or winded (`energy < 60`).
pub fn strained(hp: i32, energy: i32) -> bool {
    hp < 50 || energy < 60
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

/// Load and cache the parsed member map of `BARKS/<pack>/<p>` (case-insensitive path and member names).
/// Falls back to legacy `BARKS/<p>` only when `pack == Pack::S2Pro` and the subdirectory archive is absent.
fn archive_map(dir: &Path, pack: Pack, p: u8) -> Option<Arc<HashMap<String, Arc<Vec<u8>>>>> {
    let sub = pack_dir(pack)?;
    let barks = barks_dir(dir)?;
    let primary = barks.join(sub).join(p.to_string());
    if let Some(m) = load_archive_cached(&primary) {
        return Some(m);
    }
    if pack == Pack::S2Pro {
        let legacy = barks.join(p.to_string());
        return load_archive_cached(&legacy);
    }
    None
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

/// Collect consecutive numbered variants `<kind>_<tag>1.8`, `<kind>_<tag>2.8`, ... from `map`.
fn variants(map: &HashMap<String, Arc<Vec<u8>>>, kind: &str, tag: char, prefix: &str) -> Vec<Sample> {
    let mut out = Vec::new();
    let mut i = 1usize;
    loop {
        let member = format!("{kind}_{tag}{i}.8");
        let Some(data) = map.get(&member) else { break };
        out.push(Sample { name: format!("{prefix}{kind}_{tag}{i}"), data: data.clone() });
        i += 1;
    }
    out
}

/// Pick an index in `0..len`, avoiding `prev` when `len >= 2`.
fn choose_index(key: (u8, u8, u8, bool), len: usize) -> usize {
    debug_assert!(len > 0);
    if len == 1 {
        return 0;
    }
    let mut g = LAST_PICK.lock().unwrap_or_else(|e| e.into_inner());
    let hist = g.get_or_insert_with(HashMap::new);
    let r = next_rand() as usize;
    let idx = match hist.get(&key).copied() {
        Some(prev) if prev < len => {
            let step = r % (len - 1);
            if step >= prev { step + 1 } else { step }
        }
        _ => r % len,
    };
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
    let map = archive_map(dir, pack, p)?;
    if is_strained {
        let pool = variants(&map, kind_name, 'S', prefix);
        if !pool.is_empty() {
            let idx = choose_index((pack as u8, p, kind_id, true), pool.len());
            return Some((pool[idx].clone(), true));
        }
    }
    let reg = variants(&map, kind_name, 'R', prefix);
    if reg.is_empty() {
        return None;
    }
    let mut pool = Vec::with_capacity(reg.len() + usize::from(base.is_some()));
    if let Some(b) = base {
        pool.push(b);
    }
    pool.extend(reg);
    let idx = choose_index((pack as u8, p, kind_id, false), pool.len());
    Some((pool[idx].clone(), false))
}

/// Pick a tactical bark (`ATT`, `OK`, `HIT`, `DIE`) for profile `p` from the active pack.
/// Returns `Some((sample, native_strained))`; `native_strained` is `true` only when a dedicated `_S*` sample was
/// picked (so the caller should play it at 11025 Hz instead of applying JA1's pitch-slowdown).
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
        // The folder of the active voice (the default of bark_pack), so a new default needs no new fixture.
        let sub = dir.join("BARKS").join(pack_dir(pack()).unwrap());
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
    fn strained_matches_effect_slot_threshold() {
        assert!(!strained(50, 60));
        assert!(!strained(80, 90));
        assert!(strained(49, 60));
        assert!(strained(50, 59));
        assert!(strained(20, 20));
    }

    #[test]
    fn regular_pool_includes_base_and_never_repeats() {
        let dir = write_fixture("reg", 3, &[("ATT_R1.8", 10), ("ATT_R2.8", 20), ("ATT_R3.8", 30)]);
        RNG.store(42, Ordering::Relaxed);
        let base = base_sample("ATT", 1);
        let mut seen = std::collections::BTreeSet::new();
        let mut prev = String::new();
        for _ in 0..40 {
            let (s, native_s) = pick_tactical(&dir, 3, 0, false, Some(base.clone())).unwrap();
            assert!(!native_s);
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

        // DIE has no _S* variants: strained falls back to regular pool with native_strained = false.
        let (s, native_s) = pick_tactical(&dir, 16, 3, true, Some(base_sample("DIE", 2))).unwrap();
        assert!(!native_s);
        assert!(s.name == "DIE" || s.name == "DIE_R1");

        // HIT has no variants at all: returns None.
        assert!(pick_tactical(&dir, 16, 2, false, Some(base_sample("HIT", 3))).is_none());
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
        let s = pick_cry(&dir, 24, 1, true, Some(base_sample("voc:GOOD", 1))).unwrap();
        assert_eq!(s.name, "voc:GOOD_S1");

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
        std::fs::create_dir_all(exe.join("ja1-port-voices-v1").join("barks").join("S2PRO")).unwrap();
        assert_eq!(barks_dir_in(&game, Some(&exe)), None);
        // One folder under the program, any letter case.
        std::fs::write(exe.join("ja1-port-voices-v1").join("barks").join("S2PRO").join("3"), b"x").unwrap();
        assert_eq!(barks_dir_in(&game, Some(&exe)), Some(exe.join("ja1-port-voices-v1").join("barks")));
        // Beside the program wins over a subfolder.
        std::fs::create_dir_all(exe.join("BARKS").join("voxcpm2")).unwrap();
        std::fs::write(exe.join("BARKS").join("voxcpm2").join("9"), b"x").unwrap();
        assert_eq!(barks_dir_in(&game, Some(&exe)), Some(exe.join("BARKS")));
        // The game folder wins; a legacy BARKS/<p> file counts.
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

    #[test]
    fn pack_subdirectories_and_orig_and_legacy_fallback() {
        let dir = std::env::temp_dir().join(format!("ja1_barks_packs_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (sub, b) in [("s2pro", 11u8), ("omnivoice", 22u8), ("voxcpm2", 33u8)] {
            let pd = dir.join("BARKS").join(sub);
            std::fs::create_dir_all(&pd).unwrap();
            let arc = crate::dgconvert::arc_write(b"3", &[("ATT_R1.8".to_string(), vec![b; 16])], 80);
            std::fs::write(pd.join("3"), arc).unwrap();
        }
        // Legacy root archive for profile 5 (only s2pro should fall back to it).
        let legacy_arc = crate::dgconvert::arc_write(b"5", &[("ATT_R1.8".to_string(), vec![44u8; 16])], 80);
        std::fs::write(dir.join("BARKS").join("5"), legacy_arc).unwrap();

        for (pk, want_byte) in [(Pack::S2Pro, 11u8), (Pack::OmniVoice, 22u8), (Pack::VoxCpm2, 33u8)] {
            let (s, native_s) = pick_tactical_pack(&dir, pk, 3, 0, false, None).unwrap();
            assert!(!native_s);
            assert_eq!(s.data[0], want_byte, "{pk:?}");
        }
        assert!(pick_tactical_pack(&dir, Pack::Orig, 3, 0, false, None).is_none());
        assert!(pick_cry_pack(&dir, Pack::Orig, 3, 0, false, None).is_none());
        assert_eq!(pack_dir(Pack::S2Pro), Some("s2pro"));
        assert_eq!(pack_dir(Pack::OmniVoice), Some("omnivoice"));
        assert_eq!(pack_dir(Pack::VoxCpm2), Some("voxcpm2"));
        assert_eq!(pack_dir(Pack::Orig), None);

        // Legacy fallback applies to S2Pro only.
        assert_eq!(pick_tactical_pack(&dir, Pack::S2Pro, 5, 0, false, None).unwrap().0.data[0], 44u8);
        assert!(pick_tactical_pack(&dir, Pack::OmniVoice, 5, 0, false, None).is_none());
        assert!(pick_tactical_pack(&dir, Pack::VoxCpm2, 5, 0, false, None).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
