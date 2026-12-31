//! #150 switch `office_save` (port only, default on): a game that ends in the office goes on there at the next start.
//! 1.13b keeps the world of Continue Game only in memory: after a restart it opens the office of an empty game.
//! The office writes EXIT.SAV (a day save with its side files) when the window closes, at Alt+X, at Exit to DOS and at
//! Leave. Sleep deletes it, so while it is there it is the newest state of the game. The first Continue Game of a run
//! loads it, else OFFICE.SAV (the game ended after Sleep with no quick save), else the 1.13b world.
use crate::world::World;
use std::path::{Path, PathBuf};

pub const NAME: &str = "EXIT.SAV";

/// The `office_save` switch (JA1_OFFICE_SAVE).
pub fn on() -> bool {
    crate::config::on(crate::config::OFFICE_SAVE)
}

/// A game worth a save: a merc on the team, or a day played. The empty world of Continue Game never goes over a game.
fn played(w: &World) -> bool {
    w.day > 0 || w.soldiers.chunks_exact(0x200).take(8).any(|s| s[0x182] != 0)
}

/// `played` for the bytes of a day save (savegame.md "Day save": the day first, 8 soldier records from 0x1C).
fn played_save(s: &[u8]) -> bool {
    s.get(..2).is_some_and(|d| d != [0, 0]) || (0..8).any(|k| s.get(0x1C + 0x200 * k + 0x182).is_some_and(|&b| b != 0))
}

/// The office ends with no Sleep: `w` goes into EXIT.SAV of `dir`.
pub fn write(dir: Option<&Path>, w: &World) {
    let Some(dir) = dir.filter(|_| on() && played(w)) else { return };
    let s = w.save_bytes();
    if crate::savewrite::write_save(&dir.join(NAME), &s, &w.profiles, &w.stash_records) {
        crate::events::saved("continue", w.day, w.cur_sector, crate::dayloop::fnv(&s));
        crate::elog!("exit save day {}", w.day);
    }
}

/// The game went on after the office (Sleep), or another state takes its place (a kept set).
pub fn remove(dir: &Path) {
    let p = dir.join(NAME);
    if let Err(e) = std::fs::remove_file(crate::iso::any_case(&p)) {
        if e.kind() != std::io::ErrorKind::NotFound {
            crate::elog!("save: {}: {}", p.display(), e);
        }
    }
    crate::sidesave::remove_sides(&p);
}

/// EXIT.SAV is there: the program start asks nothing about the older QUICK.SAV.
pub fn waits(dir: Option<&Path>) -> bool {
    on() && dir.is_some_and(|d| crate::iso::any_case(&d.join(NAME)).is_file())
}

/// The save that the first Continue Game of a run loads. An OFFICE.SAV of an empty game does not count.
pub fn find(dir: Option<&Path>) -> Option<PathBuf> {
    let d = dir.filter(|_| on())?;
    [NAME, "OFFICE.SAV"].iter().map(|n| crate::iso::any_case(&d.join(n))).find(|p| std::fs::read(p).is_ok_and(|s| played_save(&s)))
}

/// The world of the first Continue Game of a run; None = no such save, or it does not load (one stderr line).
pub fn load(iso: &str, exe: &str, dir: Option<&Path>) -> Option<World> {
    let p = find(dir)?;
    match World::load(iso, exe, &p.to_string_lossy()) {
        Ok(w) => {
            crate::events::loaded("continue", std::fs::read(&p).ok().map(|b| crate::dayloop::fnv(&b)));
            crate::elog!("continue from {} day {}", p.file_name().unwrap_or_default().to_string_lossy(), w.day);
            Some(w)
        }
        Err(e) => {
            crate::elog!("continue: {}: {}", p.display(), e);
            None
        }
    }
}

/// The `quit_save` switch (JA1_QUIT_SAVE, default off): a close of the window in a sector makes a quick save.
pub fn quit_on() -> bool {
    crate::config::on(crate::config::QUIT_SAVE)
}

/// A quick save may run now: the rule of the Control Panel (panel.md "The Control Panel", When it opens and Opening
/// step 1): the screen is drawn, and no fight, or the game's quick-save mode or the save-anywhere byte allows it.
pub fn quick_ok(w: &World) -> bool {
    let mode = w.base.get(21285).is_some_and(|&b| b != 0);
    w.cur_sector < 60 && w.update.screen_drawn != 0 && (w.combat == 0 || mode || crate::debugkeys::save_anywhere())
}

/// The window closed in the sector play of `p`: the item on the cursor goes back (as before the Control Panel), then
/// the quick save. The old one goes to the kept sets, as at each quick save.
pub fn quit_save(p: &mut crate::play::Play, w: &mut World) {
    if p.left || p.wait.is_some() || !quick_ok(w) {
        crate::elog!("quit save: not now");
        return;
    }
    crate::play::Session::new(w, &mut p.host).cursor_back();
    match p.quick_save(w) {
        Ok(n) => crate::elog!("quit save {} bytes", n),
        Err(m) => crate::elog!("quit save: {}", m),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rule of the Control Panel: a fight needs the quick-save mode, the screen must be drawn.
    #[test]
    fn a_quit_saves_when_the_control_panel_would() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe) = (root.join("rom/JA1.gog"), root.join("build/game113b/JA.EXE"));
        if !iso.exists() || !exe.exists() {
            return;
        }
        for (sector, drawn, combat, mode, want) in [(5, 1, 0, 0, true), (5, 0, 0, 1, false), (5, 1, 1, 0, false), (5, 1, 1, 1, true), (255, 1, 0, 1, false)] {
            let mut w = World::new_game(iso.to_str().unwrap(), exe.to_str().unwrap(), 0, mode).unwrap();
            (w.cur_sector, w.update.screen_drawn, w.combat) = (sector, drawn, combat);
            assert_eq!(quick_ok(&w), want, "sector {sector} drawn {drawn} combat {combat} mode {mode}");
        }
    }

    /// The office writes the game, a new run finds it and loads the same bytes; Sleep takes it away and OFFICE.SAV is
    /// next; an empty new game writes nothing.
    #[test]
    fn the_office_goes_on_after_a_restart() {
        crate::sidesave::run_alone("exitsave::tests::the_office_goes_on_after_a_restart", case);
    }

    fn case() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe, day) = (root.join("rom/JA1.gog"), root.join("build/game113b/JA.EXE"), root.join("build/DAY_day3.SAV"));
        if !iso.exists() || !exe.exists() || !day.exists() {
            return;
        }
        let (iso, exe) = (iso.to_str().unwrap(), exe.to_str().unwrap());
        let d = std::env::temp_dir().join(format!("ja1-exitsave-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let dir = Some(d.as_path());
        let office = |w: &mut World, result: i32| {
            let mut p = crate::play::Play::new(1);
            p.files = Some((iso.into(), exe.into()));
            p.day.save_dir = Some(d.clone());
            p.day.from_office = true;
            p.host.office_win = Some(Box::new(move |_, _| result));
            p.day_steps(w);
        };
        office(&mut World::new_game(iso, exe, 0, 0).unwrap(), 1);
        assert!(find(dir).is_none(), "an empty game");
        std::fs::write(d.join("OFFICE.SAV"), World::new_game(iso, exe, 0, 0).unwrap().save_bytes()).unwrap();
        assert!(find(dir).is_none(), "OFFICE.SAV of an empty game");
        let mut w = World::load(iso, exe, day.to_str().unwrap()).unwrap();
        for result in [1, 2, 3] {
            remove(&d);
            let want = w.save_bytes();
            office(&mut w, result);
            assert!(waits(dir), "result {result}");
            assert!(load(iso, exe, dir).unwrap().save_bytes() == want, "result {result}");
        }
        office(&mut World::new_game(iso, exe, 0, 0).unwrap(), 1);
        assert_eq!(load(iso, exe, dir).unwrap().day, w.day, "an empty game goes over nothing");
        let day = w.day;
        office(&mut w, 0);
        assert!(!waits(dir), "Sleep");
        assert!(find(dir).unwrap().ends_with("OFFICE.SAV"));
        assert_eq!(load(iso, exe, dir).unwrap().day, day);
        let _ = std::fs::remove_dir_all(&d);
    }
}
