//! #43 mod `dg_mercs` (c13865 "Saves"): the side file of a save with the profile records of the mod mercs 67..76.
//! No save of the original holds them: a day save keeps records 0..59 (bytes 4124..9523), QUICK.SAV the same 5400 B
//! (quicksave.rs DAY_BLOCKS), and records 60..76 come again from EDT\NEWPROF.EDT at each load. So a hire, a pay
//! change, a raise or a death of a mod merc goes into `<save name>.DGM` beside the save (the save keeps the
//! original's layout). The side file binds to the save bytes it was written with (FNV-1a, as QUICK.STS of #73):
//! a stale side file of an older save does nothing.
//!
//! File: `JA1DGM`, version u16 LE (1), FNV-1a u64 LE of the save bytes, then the 10 records 67..76 (10 x 0x5A).
//! Mod off: no side file is written; a save with a mod merc in a soldier slot 0..7 does not load (its profile id
//! would read past the original's 64 records).
use std::path::{Path, PathBuf};

const MAGIC: &[u8; 6] = b"JA1DGM";
const VERSION: u16 = 1;
const REC: usize = 0x5A;
const FIRST: usize = ja1logic::DG_FIRST as usize;
const COUNT: usize = (ja1logic::DG_LAST - ja1logic::DG_FIRST + 1) as usize;
const HEAD: usize = 6 + 2 + 8;
/// Bytes of a side file.
pub const SIZE: usize = HEAD + COUNT * REC;

/// The side file of the save at `save`: the same name with the extension DGM (DAY.SAV -> DAY.DGM).
pub fn side_path(save: &Path) -> PathBuf {
    save.with_extension("DGM")
}

/// Side file bytes for the save bytes `save` and the profile table `profiles` (77 records).
pub fn side_bytes(save: &[u8], profiles: &[u8]) -> Vec<u8> {
    let mut v = MAGIC.to_vec();
    v.extend(VERSION.to_le_bytes());
    v.extend(crate::dayloop::fnv(save).to_le_bytes());
    v.extend(&profiles[FIRST * REC..(FIRST + COUNT) * REC]);
    v
}

/// The 10 records of side file bytes `b`; None when `b` is no version-1 side file of the save bytes `save`.
pub fn side_records<'a>(save: &[u8], b: &'a [u8]) -> Option<&'a [u8]> {
    (b.len() == SIZE && &b[..6] == MAGIC && b[6..8] == VERSION.to_le_bytes() && b[8..16] == crate::dayloop::fnv(save).to_le_bytes())
        .then(|| &b[HEAD..])
}

/// The first player soldier slot 0..7 whose profile id (+0x179) is a mod merc 67..76.
fn mod_slot(soldiers: &[u8]) -> Option<usize> {
    (0..8).find(|&k| {
        let p = soldiers.get(k * 0x200 + 0x179).copied().unwrap_or(0) as i32;
        (ja1logic::DG_FIRST..=ja1logic::DG_LAST).contains(&p)
    })
}

/// After a save `save` was written to `path`: with the mod on, write its side file (an error: one stderr line).
pub fn after_write(path: &Path, save: &[u8], profiles: &[u8]) {
    // #76 perk_display discover: every save writer comes here, so the FOUND side file goes with it (perksave.rs).
    crate::perksave::after_write(path, save);
    // #103 map desk rule 10: the DAY LOG side file goes with every save too (daylog.rs).
    crate::daylog::after_write(path, save);
    after_write_rule(path, save, profiles, ja1logic::dg_mercs_on())
}

fn after_write_rule(path: &Path, save: &[u8], profiles: &[u8], on: bool) {
    if !on || profiles.len() < (FIRST + COUNT) * REC {
        return;
    }
    let p = side_path(path);
    crate::savewrite::write_side(&p, &side_bytes(save, profiles));
}

/// After the save bytes `save` from `path` went into a world (`soldiers`, `profiles`): with the mod on, the records
/// 67..76 of its side file (none or a stale one: they stay as loaded from EDT\NEWPROF.EDT). Mod off: an error when a
/// soldier slot holds a mod merc.
pub fn after_load(path: &Path, save: &[u8], soldiers: &[u8], profiles: &mut [u8]) -> Result<(), String> {
    crate::perksave::after_load(path, save);
    crate::daylog::after_load(path, save, soldiers);
    after_load_rule(path, save, soldiers, profiles, ja1logic::dg_mercs_on())
}

fn after_load_rule(path: &Path, save: &[u8], soldiers: &[u8], profiles: &mut [u8], on: bool) -> Result<(), String> {
    if !on {
        return match mod_slot(soldiers) {
            Some(k) => Err(format!("{}: slot {} holds a Deadly Games merc: turn on dg_mercs to load it", path.display(), k)),
            None => Ok(()),
        };
    }
    let end = (FIRST + COUNT) * REC;
    if profiles.len() < end {
        return Ok(());
    }
    if let Some(r) = std::fs::read(side_path(path)).ok().as_deref().and_then(|b| side_records(save, b).map(<[u8]>::to_vec)) {
        profiles[FIRST * REC..end].copy_from_slice(&r);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(fill: u8) -> Vec<u8> {
        let mut t = vec![0u8; ja1logic::PROFILE_TABLE_DG * REC];
        t[FIRST * REC..].iter_mut().enumerate().for_each(|(i, b)| *b = fill.wrapping_add(i as u8));
        t
    }

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ja1_dgsave_{}_{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Mod on: the records written beside a save come back at its load; records 0..66 are not touched.
    #[test]
    fn records_round_trip() {
        let d = dir("trip");
        let path = d.join("DAY.SAV");
        let save = b"save bytes".to_vec();
        let w = table(7);
        after_write_rule(&path, &save, &w, true);
        assert_eq!(std::fs::read(d.join("DAY.DGM")).unwrap().len(), SIZE);
        let mut r = table(99);
        r[..FIRST * REC].fill(5);
        after_load_rule(&path, &save, &[0; 0x1000], &mut r, true).unwrap();
        assert_eq!(r[FIRST * REC..], w[FIRST * REC..]);
        assert!(r[..FIRST * REC].iter().all(|&b| b == 5));
    }

    /// A side file of other save bytes (an older save under the same name) changes nothing.
    #[test]
    fn stale_side_file_is_ignored() {
        let d = dir("stale");
        let path = d.join("SLOT1.SAV");
        after_write_rule(&path, b"old save", &table(7), true);
        let mut r = table(99);
        after_load_rule(&path, b"new save", &[0; 0x1000], &mut r, true).unwrap();
        assert_eq!(r, table(99));
    }

    /// Mod off: no side file is written, a save with a mod merc in slot 3 is refused, one without loads.
    #[test]
    fn mod_off_writes_nothing_and_refuses_mod_mercs() {
        let d = dir("off");
        let path = d.join("DAY.SAV");
        after_write_rule(&path, b"s", &table(7), false);
        assert!(!side_path(&path).exists());
        let mut sol = vec![0u8; 0x1000];
        let mut r = vec![0u8; ja1logic::PROFILE_TABLE_ORIG * REC];
        assert!(after_load_rule(&path, b"s", &sol, &mut r, false).is_ok());
        sol[3 * 0x200 + 0x179] = 67;
        assert!(after_load_rule(&path, b"s", &sol, &mut r, false).is_err());
        sol[3 * 0x200 + 0x179] = 66;
        assert!(after_load_rule(&path, b"s", &sol, &mut r, false).is_ok());
    }
}
