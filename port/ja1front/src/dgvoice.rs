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
    crate::config::on(crate::config::DG_VOICES)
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

/// #76 merc_perks Sibling Rivalry: a Roachburn kid says DAY 2 when a kill makes him the only leader (death.rs). The
/// JA1 line is a threat or "some action"; the DG line in that slot reports many enemies ("It's looking like a grunt
/// farm!"), wrong after a kill (2026-12-26). So with merc_perks on the kids keep the JA1 line, text and voice.
fn sibling_line(cat: &str, p: u8, q: i32) -> bool {
    cat == "DAY" && q == ja1logic::perks::SIBLING_QUOTE && ja1logic::perks::is_kid(p)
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
                        if has_alt(a, js, p, q) && pick(k, p, q) && !sibling_line(FILES[k].0, p, q) {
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
    if !on() || p >= 60 || sibling_line(cat, p, q) {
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

/// Mod `dg_lines` (#137 c17363, ja1logic dglines.rs): the Deadly Games DAY lines for events that JA1 has no line for:
/// a kill, a bleeding wound, a near miss. The converter writes them for the 60 + 9 mercs: DGALT/LINES.EDT (record
/// `LINES.len() * p + k`, 200 bytes) and DGALT/LINES/<p> (member `<p>DAY<q>.8`).
/// It is a voice and a line of the event log, no balloon: a balloon stops the game and moves the view.
pub const LINES: [i32; 3] = [ja1logic::dglines::KILL, ja1logic::dglines::BLEED, ja1logic::dglines::NEAR_MISS];

/// The lines said: (day, profile, line). Each merc says each line once per day at most. Not in a save: a new program
/// start forgets it.
static SAID: Mutex<Option<std::collections::HashSet<(i32, u8, i32)>>> = Mutex::new(None);
/// The mod's own random numbers (never the game's); JA1_DG_LINES_SEED fixes them for tests.
static LINE_RNG: AtomicU64 = AtomicU64::new(0);

/// Does an event play its line? 1 in 2, so the first kill of each day is not always followed by the line.
fn line_roll() -> bool {
    let fixed = || std::env::var("JA1_DG_LINES_SEED").ok().and_then(|v| v.parse::<u64>().ok());
    let s = match LINE_RNG.load(Ordering::Relaxed) {
        0 => fixed().unwrap_or_else(|| splitmix(seed())),
        s => s,
    };
    let s = splitmix(s).max(1);
    LINE_RNG.store(s, Ordering::Relaxed);
    s >> 63 == 1
}

/// Host op 360: may merc `p` say line `q` on `day` now (not said today, and the roll says yes)?
pub fn line_wanted(day: i32, p: u8, q: i32) -> bool {
    let said = SAID.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|s| s.contains(&(day, p, q)));
    LINES.contains(&q) && !said && line_roll()
}

/// Merc `p` said line `q` on `day`.
pub fn line_said(day: i32, p: u8, q: i32) {
    SAID.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Default::default).insert((day, p, q));
}

/// The 200-byte text record of line `q` of merc `p`; None without the file or the text.
pub fn line_record(dir: &Path, p: u8, q: i32) -> Option<Vec<u8>> {
    let k = LINES.iter().position(|&l| l == q)?;
    let t = crate::datacache::read(dir.join("DGALT").join("LINES.EDT")).ok()?;
    let at = 200 * (LINES.len() * p as usize + k);
    t.get(at..at + 200).filter(|r| r[0] != 0).map(|r| r.to_vec())
}

/// The voice of line `q` of merc `p` (22050 Hz); None without it.
pub fn line_voice(dir: &Path, p: u8, q: i32) -> Option<Vec<u8>> {
    let a = crate::datacache::file(&dir.join("DGALT").join("LINES").join(p.to_string())).ok()?;
    crate::panel::archive_member(&a, &format!("{}DAY{}.8", p, q)).ok().filter(|v| !v.is_empty())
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

    /// Sibling Rivalry: with dg_voices and merc_perks on, DAY 2 of Gary, Larry and Sparky is the JA1 line at every pick, text
    /// and voice; another merc, another line and merc_perks off still get the DG line.
    #[test]
    fn the_brothers_keep_the_ja1_line_after_a_kill() {
        crate::sidesave::run_alone("dgvoice::tests::the_brothers_keep_the_ja1_line_after_a_kill", || {
            std::env::set_var("JA1_DG_VOICES", "1");
            assert!(on());
            let dir = std::env::temp_dir().join(format!("ja1_sibline_{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(dir.join("DGALT").join("DAY")).unwrap();
            std::fs::write(dir.join("DGALT").join("DAYQUOTE.EDT"), vec![9u8; 200 * 33 * 60]).unwrap();
            for p in [1u8, 2, 12, 53] {
                std::fs::write(dir.join("DGALT").join("DAY").join(p.to_string()), b"dg").unwrap();
            }
            // How often (text, voice) of the line is DG over 64 seeds.
            let count = |p: u8, q: i32| {
                let mut n = (0, 0);
                for _ in 0..64 {
                    reroll();
                    let mut b = vec![1u8; 200 * 33 * 60];
                    overlay(&dir, "DAYQUOTE.EDT", &mut b);
                    n.0 += (b[200 * (33 * p as usize + q as usize)] == 9) as i32;
                    n.1 += voice_archive(&dir, "DAY", p, q).is_some() as i32;
                }
                n
            };
            ja1logic::perks::merc_perks_set(true);
            assert_eq!([1, 12, 53].map(|p| count(p, 2)), [(0, 0); 3]);
            for (p, q) in [(1, 1), (12, 22), (2, 2)] {
                let n = count(p, q);
                assert!(n.0 > 0 && n.0 == n.1, "merc {p} line {q}: {n:?}");
            }
            ja1logic::perks::merc_perks_set(false);
            assert!(count(1, 2).0 > 0 && count(12, 2).1 > 0);
            let _ = std::fs::remove_dir_all(&dir);
        });
    }

    /// dg_lines: one line per merc and day once it is said; an event that the roll drops can come again.
    #[test]
    fn a_line_comes_once_per_merc_and_day() {
        crate::sidesave::run_alone("dgvoice::tests::a_line_comes_once_per_merc_and_day", || {
            let n = (0..400).filter(|_| line_wanted(3, 5, 40)).count();
            assert!((140..260).contains(&n), "{n} of 400");
            line_said(3, 5, 40);
            assert!(!(0..64).any(|_| line_wanted(3, 5, 40)));
            for (d, p, q) in [(4, 5, 40), (3, 6, 40), (3, 5, 28)] {
                assert!((0..64).any(|_| line_wanted(d, p, q)), "{d} {p} {q}");
            }
            assert!(!(0..64).any(|_| line_wanted(3, 5, 17)), "a line that is not in the mod");
        });
    }
}
