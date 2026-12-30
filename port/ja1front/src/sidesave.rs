//! Insert #15947 part 4: the hub of the side files of a save (port only; no save of the original has room for them).
//! Each side file sits beside its save and is bound to the save bytes it was written with (FNV-1a), so a stale one
//! does nothing:
//! - `.DGM` the Deadly Games merc records (#43, dgsave.rs),
//! - `.FND` the trait FOUND bits and trait states (#76, perksave.rs),
//! - `.DLG` the DAY LOG (#103, daylog.rs),
//! - `.GUN` the campaign seed of the new guns, their sure finds that are done, and the marks of our guns in the team store and of mercs who left,
//!   the stored rounds of `ammo_types` (#123, gunsave.rs),
//! - `QUICK.STS` the day stats of QUICK.SAV only (#73, dayloop.rs; written by the quick save itself, not here).
//!
//! Every save writer and loader calls after_write / after_load here; every delete and copy of a set takes
//! side_paths / remove_sides, so a new side file needs one line in this file.
use std::path::{Path, PathBuf};

/// After a save `save` with the team store `stash` was written to `path`: each side file whose mod is on (an error: one stderr line).
pub fn after_write(path: &Path, save: &[u8], profiles: &[u8], stash: &[[u8; 3]]) {
    crate::perksave::after_write(path, save);
    crate::daylog::after_write(path, save);
    crate::gunsave::after_write(path, save, stash);
    crate::dgsave::after_write(path, save, profiles);
}

/// After the save bytes `save` from `path` went into a world (`soldiers`, `profiles`): each side file whose mod is on.
/// Err = the dg_mercs rule (a Deadly Games merc in a slot with the mod off).
pub fn after_load(path: &Path, save: &[u8], soldiers: &[u8], profiles: &mut [u8]) -> Result<(), String> {
    crate::perksave::after_load(path, save);
    crate::daylog::after_load(path, save, soldiers);
    crate::gunsave::after_load(path, save);
    crate::dgsave::after_load(path, save, soldiers, profiles)
}

/// Insert #16326 part 5: what the side files hold and the world does not: the trait states, the DAY LOG, the campaign
/// seed, the sure finds that are done, the guns of the mercs who left, the guns in the store that a switch hides and the rounds stored with the guns. A world that is kept for "Restart this day" or "Abort this day" carries the state of the same moment
/// (World::side), so the two go back together, with no file.
pub struct State {
    perks: Vec<(u8, Vec<u8>)>,
    log: crate::daylog::Log,
    seed: u32,
    finds: u32,
    left: Vec<(u8, [u8; 10])>,
    hidden: Vec<([u8; 3], u8)>,
    visit: Option<ja1logic::micky::Visit>,
    ammo: ja1logic::ammo::Kept,
}

impl State {
    /// The state of this run now.
    pub fn now() -> State {
        State {
            perks: crate::perksave::chunks(),
            log: crate::daylog::get(),
            seed: ja1logic::guns::campaign(),
            finds: ja1logic::guns::finds_done(),
            left: ja1logic::guns::left(),
            hidden: crate::gunsave::hidden(),
            visit: ja1logic::micky::visit(),
            ammo: ja1logic::ammo::table(),
        }
    }

    /// The state goes back into this run, each part by the rule of its side file (a switch that is off: no change);
    /// `soldiers` = the records of the world that goes with it.
    pub fn put(&self, soldiers: &[u8]) {
        crate::perksave::put_back(&self.perks);
        crate::daylog::put_back(&self.log, soldiers);
        crate::gunsave::campaign_back(self.seed, self.finds);
        ja1logic::guns::left_set(self.left.clone());
        crate::gunsave::hidden_set(self.hidden.clone());
        ja1logic::micky::visit_set(self.visit);
        ja1logic::ammo::table_set(self.ammo.clone());
    }
}

/// The side file paths of the save at `save` (whether they are there or not): QUICK.STS first when the save is
/// QUICK.SAV (any case), then .DGM, .FND, .DLG, .GUN.
pub fn side_paths(save: &Path) -> Vec<PathBuf> {
    let mut v = vec![];
    if save.file_name().is_some_and(|n| n.eq_ignore_ascii_case("QUICK.SAV")) {
        v.push(save.with_file_name(crate::dayloop::QUICK_STS));
    }
    v.extend([crate::dgsave::side_path(save), crate::perksave::side_path(save), crate::daylog::side_path(save), crate::gunsave::side_path(save)]);
    v
}

/// Deletes each side file of the save at `save` that is there (any case of the name; no error when one is missing).
pub fn remove_sides(save: &Path) {
    for p in side_paths(save) {
        let _ = std::fs::remove_file(crate::iso::any_case(&p));
    }
}

/// For a writer that changes the save at `save` from the bytes `old` to `new` with no world (the CHEATS tab): each side
/// file that is bound to `old`, with the hash of `new` (its path, its new bytes). A stale file is not in the list: it
/// stays stale. Err = a side file that cannot be read.
pub fn rebound(save: &Path, old: &[u8], new: &[u8]) -> Result<Vec<(PathBuf, Vec<u8>)>, String> {
    let (was, now) = (crate::dayloop::fnv(old).to_le_bytes(), crate::dayloop::fnv(new).to_le_bytes());
    let mut v = vec![];
    for p in side_paths(save) {
        // QUICK.STS starts with the hash; the others have a magic and a version first.
        let at = if p.file_name().is_some_and(|n| n == crate::dayloop::QUICK_STS) { 0 } else { 8 };
        let p = crate::iso::any_case(&p);
        if !p.is_file() {
            continue;
        }
        let mut b = std::fs::read(&p).map_err(|e| format!("{}: {}", p.display(), e))?;
        if b.get(at..at + 8) == Some(&was[..]) {
            b[at..at + 8].copy_from_slice(&now);
            v.push((p, b));
        }
    }
    Ok(v)
}

/// Tests only: runs `case`, the body of the test `name` (module path), in a process of its own. The trait state, the day
/// log and the file cache are shared by the whole process, and other tests load worlds and play turns at the same time.
#[cfg(test)]
pub(crate) fn run_alone(name: &str, case: fn()) {
    const KEY: &str = "JA1_TEST_ALONE";
    if std::env::var(KEY).is_ok_and(|v| v == name) {
        return case();
    }
    let o = std::process::Command::new(std::env::current_exe().unwrap()).args([name, "--exact", "--nocapture"]).env(KEY, name).output().unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(o.status.success() && out.contains("1 passed"), "{name}:\n{out}{}", String::from_utf8_lossy(&o.stderr));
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
        assert_eq!(names(&d.join("DAY.SAV")), ["DAY.DGM", "DAY.FND", "DAY.DLG", "DAY.GUN"]);
        assert_eq!(names(&d.join("QUICK.SAV")), ["QUICK.STS", "QUICK.DGM", "QUICK.FND", "QUICK.DLG", "QUICK.GUN"]);
        assert_eq!(names(&d.join("quick.sav")), ["QUICK.STS", "quick.DGM", "quick.FND", "quick.DLG", "quick.GUN"]);
        let t = std::env::temp_dir().join(format!("ja1-sidesave-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        std::fs::create_dir_all(&t).unwrap();
        for n in ["QUICK.SAV", "QUICK.FND", "quick.dlg", "quick.gun", "QUICK.STS", "DAY.SAV", "DAY.FND"] {
            std::fs::write(t.join(n), [1]).unwrap();
        }
        remove_sides(&t.join("QUICK.SAV"));
        let mut left: Vec<String> = std::fs::read_dir(&t).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        left.sort();
        let _ = std::fs::remove_dir_all(&t);
        assert_eq!(left, ["DAY.FND", "DAY.SAV", "QUICK.SAV"]);
    }
}
