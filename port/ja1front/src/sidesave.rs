//! Insert #15947 part 4: the hub of the side files of a save (port only; no save of the original has room for them).
//! Each side file sits beside its save and is bound to the save bytes it was written with (FNV-1a), so a stale one
//! does nothing:
//! - `.DGM` the Deadly Games merc records (#43, dgsave.rs),
//! - `.FND` the trait FOUND bits and trait states (#76, perksave.rs),
//! - `.DLG` the DAY LOG (#103, daylog.rs),
//! - `QUICK.STS` the day stats of QUICK.SAV only (#73, dayloop.rs; written by the quick save itself, not here).
//!
//! Every save writer and loader calls after_write / after_load here; every delete and copy of a set takes
//! side_paths / remove_sides, so a new side file needs one line in this file.
use std::path::{Path, PathBuf};

/// After a save `save` was written to `path`: each side file whose mod is on (an error: one stderr line).
pub fn after_write(path: &Path, save: &[u8], profiles: &[u8]) {
    crate::perksave::after_write(path, save);
    crate::daylog::after_write(path, save);
    crate::dgsave::after_write(path, save, profiles);
}

/// After the save bytes `save` from `path` went into a world (`soldiers`, `profiles`): each side file whose mod is on.
/// Err = the dg_mercs rule (a Deadly Games merc in a slot with the mod off).
pub fn after_load(path: &Path, save: &[u8], soldiers: &[u8], profiles: &mut [u8]) -> Result<(), String> {
    crate::perksave::after_load(path, save);
    crate::daylog::after_load(path, save, soldiers);
    crate::dgsave::after_load(path, save, soldiers, profiles)
}

/// The side file paths of the save at `save` (whether they are there or not): QUICK.STS first when the save is
/// QUICK.SAV (any case), then .DGM, .FND, .DLG.
pub fn side_paths(save: &Path) -> Vec<PathBuf> {
    let mut v = vec![];
    if save.file_name().is_some_and(|n| n.eq_ignore_ascii_case("QUICK.SAV")) {
        v.push(save.with_file_name(crate::dayloop::QUICK_STS));
    }
    v.extend([crate::dgsave::side_path(save), crate::perksave::side_path(save), crate::daylog::side_path(save)]);
    v
}

/// Deletes each side file of the save at `save` that is there (any case of the name; no error when one is missing).
pub fn remove_sides(save: &Path) {
    for p in side_paths(save) {
        let _ = std::fs::remove_file(crate::iso::any_case(&p));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The side files of a save (QUICK.STS only with QUICK.SAV); remove_sides deletes them in any case and keeps the
    /// save and the files of other saves.
    #[test]
    fn side_paths_and_remove() {
        let d = Path::new("saves");
        let names = |p: &Path| side_paths(p).iter().map(|x| x.file_name().unwrap().to_string_lossy().into_owned()).collect::<Vec<_>>();
        assert_eq!(names(&d.join("DAY.SAV")), ["DAY.DGM", "DAY.FND", "DAY.DLG"]);
        assert_eq!(names(&d.join("QUICK.SAV")), ["QUICK.STS", "QUICK.DGM", "QUICK.FND", "QUICK.DLG"]);
        assert_eq!(names(&d.join("quick.sav")), ["QUICK.STS", "quick.DGM", "quick.FND", "quick.DLG"]);
        let t = std::env::temp_dir().join(format!("ja1-sidesave-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        std::fs::create_dir_all(&t).unwrap();
        for n in ["QUICK.SAV", "QUICK.FND", "quick.dlg", "QUICK.STS", "DAY.SAV", "DAY.FND"] {
            std::fs::write(t.join(n), [1]).unwrap();
        }
        remove_sides(&t.join("QUICK.SAV"));
        let mut left: Vec<String> = std::fs::read_dir(&t).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        left.sort();
        let _ = std::fs::remove_dir_all(&t);
        assert_eq!(left, ["DAY.FND", "DAY.SAV", "QUICK.SAV"]);
    }
}
