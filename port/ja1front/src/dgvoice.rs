//! #43 mod `dg_voices` (c13866 row 1, Insert #13869 todo 4): the Deadly Games lines of the 60 A.I.M. mercs for
//! situations JA1 also plays. `./t dgconvert` writes them beside JA.EXE: DGALT/<quote file> (the JA1 layout, the DG
//! record where an alternate exists, zero bytes elsewhere) and DGALT/<CAT>/<n> (their voices under the JA1 member
//! names). Per line the mod picks the JA1 or the DG version; the text (aim::edt) and the voice (sound.rs cat_voice)
//! ask the same `pick`, so they always match. The pick uses the mod's own seed, never the game's random numbers, so
//! campaigns, replays and saves stay the same; the seed changes once a day (`reroll`). Off (default): no change.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

/// The quote files with alternates: (category, file, records per merc).
const FILES: [(&str, &str, usize); 3] = [("AIM", "AIMQUOTE.EDT", 14), ("DAY", "DAYQUOTE.EDT", 33), ("PST", "PSTQUOTE.EDT", 15)];

static SEED: AtomicU64 = AtomicU64::new(0);
static ALT: Mutex<Option<HashMap<(PathBuf, usize), Vec<u8>>>> = Mutex::new(None);

/// The switch: env JA1_DG_VOICES = "1" (ja1.cfg `dg_voices`, setup page 2 slot 11), read once.
pub fn on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("JA1_DG_VOICES").ok().as_deref() == Some("1"))
}

/// The game folder `dir` holds the converter's alternates.
pub fn has_files(dir: &Path) -> bool {
    FILES.iter().all(|(_, f, _)| crate::iso::any_case(&dir.join("DGALT").join(f)).is_file())
}

fn splitmix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn seed() -> u64 {
    let s = SEED.load(Ordering::Relaxed);
    if s != 0 {
        return s;
    }
    // JA1_DG_VOICES_SEED fixes it for tests; else the clock (not the game's random numbers).
    let s = std::env::var("JA1_DG_VOICES_SEED").ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or_else(|| {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1)
    }) | 1;
    let _ = SEED.compare_exchange(0, s, Ordering::Relaxed, Ordering::Relaxed);
    SEED.load(Ordering::Relaxed)
}

/// A new day: every line gets a new pick (called at sunrise, between quotes).
pub fn reroll() {
    let s = splitmix(seed()) | 1;
    SEED.store(s, Ordering::Relaxed);
}

/// The JA1 (false) or DG (true) version of line q of merc p in category `cat` (one of FILES); about half are DG.
pub fn pick(cat: usize, p: u8, q: i32) -> bool {
    splitmix(seed() ^ ((cat as u64) << 40 | (p as u64) << 16 | (q as u32 as u64))) & 1 == 1
}

fn cat_index(cat: &str) -> Option<usize> {
    FILES.iter().position(|(c, _, _)| *c == cat)
}

/// The alternate file `k` of FILES in the game folder `dir` (read once; empty when missing).
fn with_alt<R>(dir: &Path, k: usize, f: impl FnOnce(&[u8]) -> R) -> R {
    let mut g = ALT.lock().unwrap_or_else(|e| e.into_inner());
    let m = g.get_or_insert_with(HashMap::new);
    let a = m.entry((dir.to_path_buf(), k)).or_insert_with(|| crate::datacache::read(dir.join("DGALT").join(FILES[k].1)).unwrap_or_default());
    f(a)
}

fn has_alt(a: &[u8], js: usize, p: u8, q: i32) -> bool {
    if !(0..js as i32).contains(&q) {
        return false;
    }
    let at = 200 * (js * p as usize + q as usize);
    a.get(at..at + 200).is_some_and(|r| r.iter().any(|&b| b != 0))
}

/// #76 merc_perks Lab Rat (c14288): Larry's bonus-dose line is his DAY 29; with the mod on and the converter's files
/// in the game folder (DGALT/PERKS.EDT + DGALT/PERKS/12, `./t dgconvert` VERSION 2) it is DG DAY 31 "Everything's A -
/// O.K., man!" with its DG voice, whatever `dg_voices` says. Without them the base DAY 29 stays (the fallback).
/// Retail plays DAY 29 only at the campaign end (won_quote, #76 c14450 row 5): with the mod on Larry says the DG line
/// there too.
const PERK_Q: i32 = ja1logic::perks::LAB_LINE_BONUS as i32;

fn perk_line(cat: &str, p: u8, q: i32) -> bool {
    cat == "DAY" && p == ja1logic::perks::LARRY && q == PERK_Q && ja1logic::perks::merc_perks_on()
}

/// aim::edt after it read the quote file `name` from the game folder `dir` or the CD: with the mod on, every line whose
/// pick is DG gets the DG record.
pub fn overlay(dir: &Path, name: &str, data: &mut [u8]) {
    if on() {
        if let Some(k) = FILES.iter().position(|(_, f, _)| f.eq_ignore_ascii_case(name)) {
            let js = FILES[k].2;
            with_alt(dir, k, |a| {
                for p in 0..60u8 {
                    for q in 0..js as i32 {
                        if has_alt(a, js, p, q) && pick(k, p, q) {
                            let at = 200 * (js * p as usize + q as usize);
                            if let Some(d) = data.get_mut(at..at + 200) {
                                d.copy_from_slice(&a[at..at + 200]);
                            }
                        }
                    }
                }
            });
        }
    }
    // The perk line wins over a dg_voices pick of the same line (voice_archive asks it first too).
    if name.eq_ignore_ascii_case("DAYQUOTE.EDT") && perk_line("DAY", ja1logic::perks::LARRY, PERK_Q) {
        if let Ok(r) = crate::datacache::read(dir.join("DGALT").join("PERKS.EDT")) {
            let at = 200 * (33 * ja1logic::perks::LARRY as usize + PERK_Q as usize);
            if let (Some(d), true) = (data.get_mut(at..at + 200), r.len() == 200) {
                d.copy_from_slice(&r);
            }
        }
    }
}

/// sound.rs cat_voice: the DG voice archive (DGALT/<CAT>/<p>) of line q when its pick is DG, else None.
pub fn voice_archive(dir: &Path, cat: &str, p: u8, q: i32) -> Option<Vec<u8>> {
    if perk_line(cat, p, q) {
        if let Ok(a) = crate::datacache::read(dir.join("DGALT").join("PERKS").join(p.to_string())) {
            return Some(a);
        }
    }
    if !on() || p >= 60 {
        return None;
    }
    let k = cat_index(cat)?;
    let js = FILES[k].2;
    if !(with_alt(dir, k, |a| has_alt(a, js, p, q)) && pick(k, p, q)) {
        return None;
    }
    crate::datacache::read(dir.join("DGALT").join(cat).join(p.to_string())).ok()
}

/// Combat voices (c13866 row 3): the SNDS members with a DG alternate (DGALT/SNDS/<p>): the tactical bank's four barks
/// and the five cry samples. The index is the pick key (category 3), so each bark of each merc picks on its own.
const SNDS: [&str; 9] = ["ATT.8", "OK.8", "HIT.8", "DIE.8", "BAD.VOC", "GOOD.VOC", "EMPTY.VOC", "NOTHING.VOC", "HMM.VOC"];

/// sound.rs (tactical bank, cry sample): the DG bytes of SNDS member `member` of merc p when the mod is on, the
/// converter wrote a DG alternate for it and its pick is DG; else None (the JA1 member plays).
pub fn snds_member(dir: &Path, p: u8, member: &str) -> Option<Vec<u8>> {
    if !on() || p >= 60 {
        return None;
    }
    let k = SNDS.iter().position(|m| m.eq_ignore_ascii_case(member))?;
    if !pick(3, p, k as i32) {
        return None;
    }
    let arc = crate::datacache::read(dir.join("DGALT").join("SNDS").join(p.to_string())).ok()?;
    crate::panel::archive_member(&arc, member).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pick_is_about_half_and_changes_with_the_day() {
        SEED.store(12345, Ordering::Relaxed);
        let a: Vec<bool> = (0..60u8).flat_map(|p| (0..33).map(move |q| pick(1, p, q))).collect();
        let n = a.iter().filter(|&&b| b).count();
        assert!((800..1180).contains(&n), "{n} of 1980");
        reroll();
        let b: Vec<bool> = (0..60u8).flat_map(|p| (0..33).map(move |q| pick(1, p, q))).collect();
        assert_ne!(a, b);
        // the same seed gives the same picks (text and voice ask separately)
        assert_eq!(b, (0..60u8).flat_map(|p| (0..33).map(move |q| pick(1, p, q))).collect::<Vec<_>>());
    }

    /// #76 Lab Rat: Larry's DAY 29 text + voice come from DGALT/PERKS* only with merc_perks on; other lines, other
    /// mercs and a folder without the files keep the base line.
    #[test]
    fn larry_perk_line_from_the_converter_files() {
        let _g = crate::sound::SCREEN_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("ja1_perkline_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("DGALT").join("PERKS")).unwrap();
        let mut rec = b"#Fwfszuijoh(t B . P/L/- nbo\"# ".to_vec();
        rec.resize(200, 0);
        std::fs::write(dir.join("DGALT").join("PERKS.EDT"), &rec).unwrap();
        std::fs::write(dir.join("DGALT").join("PERKS").join("12"), b"arc12").unwrap();
        let base: Vec<u8> = (0..200 * 33 * 60).map(|i| (i % 7) as u8 + 1).collect();
        let at = 200 * (33 * 12 + 29);
        let run = |on: bool, d: &Path| {
            ja1logic::perks::merc_perks_set(on);
            let mut b = base.clone();
            overlay(d, "DAYQUOTE.EDT", &mut b);
            let v = (voice_archive(d, "DAY", 12, 29), voice_archive(d, "DAY", 12, 30), voice_archive(d, "DAY", 11, 29));
            ja1logic::perks::merc_perks_set(false);
            (b, v)
        };
        let (b, v) = run(true, &dir);
        assert_eq!(&b[at..at + 200], &rec[..]);
        assert_eq!((&b[..at], &b[at + 200..]), (&base[..at], &base[at + 200..]));
        assert_eq!(v, (Some(b"arc12".to_vec()), None, None));
        let (b, v) = run(false, &dir);
        assert_eq!((b == base, v), (true, (None, None, None)));
        let (b, v) = run(true, &dir.join("nothing"));
        assert_eq!((b == base, v), (true, (None, None, None)));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
