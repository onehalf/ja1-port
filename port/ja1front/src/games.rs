//! #93 (Insert #14813, port option, not in the original): game folders. A **game** = one folder of the retail save
//! files (GAME0..9.SAV, OFFICE.SAV, DAY.SAV, QUICK.SAV and their side files .FND, .DGM, QUICK.STS). The files in
//! `saves/` itself are the game MAIN (they never move); game N lives in `saves/<N>/`. The office Save/Restore list,
//! Quick Save and "Continue last day in progress?" stay as 1.13b, inside the picked folder. ja1.cfg names the picked
//! game (`game = N`, config::kept_game; no line = MAIN); the setup screen picks it (setup.rs GAMES sheet). #139: the
//! RULES and CAMPAIGN settings of a game are in its folder too (gamecfg.rs).
use std::path::{Path, PathBuf};

/// The game of the files in `saves/` itself.
pub const MAIN: &str = "MAIN";
/// The folder that a deleted game goes to (slice 2).
pub const TRASH: &str = "TRASH";
/// The longest name (8 letters: a DOS name, safe on Windows).
pub const NAME_MAX: usize = 8;

/// Names that are no folder name: the Windows device names, TRASH, MAIN (MAIN is `saves/` itself) and KEPT (the kept sets of MAIN, quickkeep.rs).
fn reserved(n: &str) -> bool {
    let dev = |p: &str| n.len() == 4 && n.starts_with(p) && (b'1'..=b'9').contains(&n.as_bytes()[3]);
    ["CON", "PRN", "AUX", "NUL", TRASH, MAIN, crate::quickkeep::KEPT].contains(&n) || dev("COM") || dev("LPT")
}

/// The game name `s` in capitals, or the help line that says why it is refused: A-Z and 0-9 only, 1 to 8 letters,
/// case-blind, no reserved name.
pub fn check_name(s: &str) -> Result<String, String> {
    let n = s.trim().to_ascii_uppercase();
    if n.is_empty() || n.len() > NAME_MAX {
        return Err(format!("A name has 1 to {} letters.", NAME_MAX));
    }
    if !n.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()) {
        return Err("A name uses A to Z and 0 to 9 only.".into());
    }
    if reserved(&n) {
        return Err(format!("{} is not a game name.", n));
    }
    Ok(n)
}

/// The folder in `saves` that holds game `name` (case-blind: a `metavira` folder copied from another box is the game
/// METAVIRA). An empty name or MAIN = `saves` itself; a refused name or a missing folder = MAIN too (one stderr line), so a bad line in
/// ja1.cfg never writes outside `saves`.
pub fn dir(saves: &Path, name: &str) -> PathBuf {
    if name.trim().is_empty() || name.trim().eq_ignore_ascii_case(MAIN) {
        return saves.to_path_buf();
    }
    let n = match check_name(name) {
        Ok(n) => n,
        Err(e) => {
            crate::elog!("games: game {:?}: {} Plays MAIN.", name, e);
            return saves.to_path_buf();
        }
    };
    if let Ok(rd) = std::fs::read_dir(saves) {
        for e in rd.flatten() {
            if e.path().is_dir() && e.file_name().to_string_lossy().eq_ignore_ascii_case(&n) {
                return e.path();
            }
        }
    }
    // No such folder (deleted or never made): MAIN, so the lever never plays an empty path.
    crate::elog!("games: no folder {} in {}. Plays MAIN.", n, saves.display());
    saves.to_path_buf()
}

/// The games in `saves`: MAIN first, then each folder with a game name, by name (TRASH and other folders not).
pub fn list(saves: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(saves)
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().is_dir())
                .filter_map(|e| check_name(&e.file_name().to_string_lossy()).ok())
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v.dedup();
    v.insert(0, MAIN.into());
    v
}

/// What a game folder holds: the day (bytes 0..1 of QUICK.SAV, else DAY.SAV, else OFFICE.SAV, else the latest of the
/// GAMEn.SAV days), the count of
/// GAME0..9.SAV, and a day in progress (QUICK.SAV).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub day: Option<u16>,
    pub saves: usize,
    pub quick: bool,
    /// GAME.TXT: the dg_mercs switch the game was made with (None: no file, as MAIN).
    pub dg: Option<bool>,
    /// GAME.TXT: the cheats used (#93 Insert #15210 item 5; 0 = none).
    pub cheats: u32,
}

fn file(d: &Path, f: &str) -> Option<PathBuf> {
    let p = crate::iso::any_case(&d.join(f));
    p.is_file().then_some(p)
}

pub fn summary(d: &Path) -> Summary {
    let day_of = |f: &str| {
        let b = std::fs::read(file(d, f)?).ok()?;
        (b.len() >= 2).then(|| u16::from_le_bytes([b[0], b[1]]))
    };
    // No day files: the latest day of the 10 saves (a game of slot saves only).
    let day = [crate::exitsave::NAME, "QUICK.SAV", "DAY.SAV", "OFFICE.SAV"].iter().find_map(|f| day_of(f))
        .or_else(|| (0..10).filter_map(|n| day_of(&format!("GAME{}.SAV", n))).max());
    let saves = (0..10).filter(|n| file(d, &format!("GAME{}.SAV", n)).is_some()).count();
    Summary { day, saves, quick: file(d, "QUICK.SAV").is_some(), dg: made_with(d), cheats: crate::setupcheat::cheats_used(d) }
}

/// The right cell of a game row (mock v2 B): `Day 4, 3 saves`, `Day 9, quick`, `Empty`. Insert #15361: `quick`,
/// not `quick only`, so that day 10 and up stays inside the cell; the help words (`about`) keep "quick only".
pub fn cell(s: &Summary) -> String {
    let n = |k: usize| if k == 1 { "1 save".to_string() } else { format!("{} saves", k) };
    match (s.day, s.saves, s.quick) {
        (None, 0, _) => "Empty".into(),
        (Some(d), 0, true) => format!("Day {}, quick", d),
        (Some(d), k, _) => format!("Day {}, {}", d, n(k)),
        (None, k, _) => n(k),
    }
}

/// The help words of a game (mock v2 A and B): what it holds, a day in progress.
pub fn about(s: &Summary) -> String {
    let t: String = match (s.day, s.saves, s.quick) {
        (None, 0, _) => "No saves yet: a new game starts here.".into(),
        (Some(d), 0, true) => format!("Day {}, quick only. A day is in progress.", d),
        (Some(_), _, true) => format!("{}. A day is in progress.", cell(s)),
        _ => format!("{}.", cell(s)),
    };
    // Insert #15210 item 5: a game with cheats says so.
    if s.cheats > 0 { t + " Cheats used." } else { t }
}

/// Slice 2 item 8: the file of a new game folder with the save-bound switches at its start (dg_mercs: the mercs of a
/// save with the mod on are not in a game with it off).
pub const INFO: &str = "GAME.TXT";
const DG_KEY: &str = "dg_mercs";

/// The GAME.TXT text for the dg_mercs switch `dg`.
pub fn info_text(dg: bool) -> String {
    format!("# JA1 port game folder (#93): the switches this game was made with. The setup screen warns when one differs.\n{} = {}\n",
            DG_KEY, if dg { "on" } else { "off" })
}

/// The dg_mercs switch in the GAME.TXT of folder `d` (None: no file or no line).
pub fn made_with(d: &Path) -> Option<bool> {
    let t = std::fs::read_to_string(file(d, INFO)?).ok()?;
    t.lines().find_map(|l| {
        let (k, v) = l.split('#').next()?.split_once('=')?;
        (k.trim() == DG_KEY).then(|| v.trim().eq_ignore_ascii_case("on"))
    })
}

/// NEW: an empty folder for game `name` with its GAME.TXT (`dg` = the dg_mercs switch now); refused: a bad name, a
/// name in use.
pub fn create(saves: &Path, name: &str, dg: bool) -> Result<String, String> {
    let n = check_name(name)?;
    if list(saves).iter().any(|g| *g == n) {
        return Err(format!("{} is in use.", n));
    }
    std::fs::create_dir_all(saves.join(&n)).map_err(|e| format!("Cannot make {}: {}", n, e))?;
    std::fs::write(saves.join(&n).join(INFO), info_text(dg)).map_err(|e| format!("Cannot write {}: {}", INFO, e))?;
    Ok(n)
}

/// COPY (slice 2): the whole folder of game `from` (its files only: the folders of MAIN are other games) as the new
/// game `name`. The files go to a temp folder first (a name with a dot: never a game), then one rename makes the game,
/// so a stopped copy leaves no half game. Side files bind to their save bytes: only whole folders are copied.
/// A source without GAME.TXT (MAIN) gets one with `dg`, the dg_mercs switch now.
pub fn copy(saves: &Path, from: &str, name: &str, dg: bool) -> Result<String, String> {
    let n = check_name(name)?;
    if list(saves).iter().any(|g| *g == n) {
        return Err(format!("{} is in use.", n));
    }
    let src = dir(saves, from);
    let tmp = saves.join(format!(".COPY.{}", n));
    let _ = std::fs::remove_dir_all(&tmp);
    let fail = |e: std::io::Error| format!("Cannot copy to {}: {}", n, e);
    std::fs::create_dir_all(&tmp).map_err(fail)?;
    let files = std::fs::read_dir(&src).map_err(fail)?;
    for e in files.flatten().filter(|e| e.path().is_file() && !e.file_name().eq_ignore_ascii_case(LOCK)) {
        std::fs::copy(e.path(), tmp.join(e.file_name())).map_err(fail)?;
    }
    if file(&tmp, INFO).is_none() {
        std::fs::write(tmp.join(INFO), info_text(dg)).map_err(fail)?;
    }
    std::fs::rename(&tmp, saves.join(&n)).map_err(fail)?;
    Ok(n)
}

/// DELETE (slice 2): game `name` goes to `saves/TRASH/<NAME>` (`<NAME>.2`, `.3` ... when the trash holds one); no
/// file is erased. MAIN cannot go.
pub fn trash(saves: &Path, name: &str) -> Result<PathBuf, String> {
    let n = check_name(name).map_err(|_| format!("{} cannot go.", name.to_ascii_uppercase()))?;
    let src = dir(saves, &n);
    if src == saves {
        return Err(format!("No game {}.", n));
    }
    let bin = saves.join(TRASH);
    std::fs::create_dir_all(&bin).map_err(|e| format!("Cannot make {}: {}", TRASH, e))?;
    let to = (1..).map(|k| if k == 1 { bin.join(&n) } else { bin.join(format!("{}.{}", n, k)) }).find(|p| !p.exists()).unwrap_or_default();
    std::fs::rename(&src, &to).map_err(|e| format!("Cannot move {}: {}", n, e))?;
    Ok(to)
}

/// The lock file of a game folder (slice 2 item 7).
pub const LOCK: &str = "GAME.LCK";

/// Slice 2 item 7: the port holds an OS file lock on `dir/GAME.LCK` while a game runs in `dir` (released when the
/// program ends, a crash too). A second copy of the port on the same folder gets the refusal text.
pub fn lock(dir: &Path) -> Result<std::fs::File, String> {
    let p = dir.join(LOCK);
    let f = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(&p)
        .map_err(|e| format!("Cannot open the lock file\n  {}\n({}).", p.display(), e))?;
    match f.try_lock() {
        Ok(()) => Ok(f),
        Err(std::fs::TryLockError::WouldBlock) => Err(format!(
            "Another copy of the JA1 port plays the game in\n  {}\nClose it first, or pick another game on the setup screen.",
            dir.display()
        )),
        Err(std::fs::TryLockError::Error(e)) => Err(format!("Cannot lock\n  {}\n({}).", p.display(), e)),
    }
}

/// Insert #14904 item 6: another copy of the port holds the lock of `dir` now (the QUICK SAVES sheet dims USE and
/// DELETE). The test lock is let go at once.
pub fn held(dir: &Path) -> bool {
    let Ok(f) = std::fs::OpenOptions::new().write(true).open(dir.join(LOCK)) else { return false };
    matches!(f.try_lock(), Err(std::fs::TryLockError::WouldBlock))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ja1_games_{}_{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn name_rule() {
        assert_eq!(check_name("metavira").unwrap(), "METAVIRA");
        assert_eq!(check_name("Run2").unwrap(), "RUN2");
        for bad in ["", "TOOLONGNAME", "a b", "dg-run", "ÄB", "con", "Lpt1", "COM9", "trash", "main", "nul"] {
            assert!(check_name(bad).is_err(), "{:?} passed", bad);
        }
        for ok in ["COM", "COM0", "LPT10", "CONS", "MAINS", "12345678"] {
            assert!(check_name(ok).is_ok(), "{:?} refused", ok);
        }
    }

    #[test]
    fn folders_list_and_cells() {
        let s = tmp("list");
        assert_eq!(dir(&s, ""), s);
        assert_eq!(dir(&s, "main"), s);
        assert_eq!(dir(&s, "../x"), s);
        assert_eq!(dir(&s, "dgrun"), s, "no folder: MAIN");
        std::fs::create_dir_all(s.join("iron")).unwrap();
        std::fs::create_dir_all(s.join("TRASH")).unwrap();
        std::fs::create_dir_all(s.join("KEPT")).unwrap(); // #93 Insert #14904: MAIN's kept sets, no game
        std::fs::create_dir_all(s.join("not a game")).unwrap();
        assert_eq!(dir(&s, "IRON"), s.join("iron"));
        assert_eq!(create(&s, "Test", false).unwrap(), "TEST");
        assert_eq!(create(&s, "iron", false).unwrap_err(), "IRON is in use.");
        assert_eq!(list(&s), ["MAIN", "IRON", "TEST"]);
        assert_eq!(cell(&summary(&s.join("TEST"))), "Empty");
        std::fs::write(s.join("iron").join("quick.sav"), [9, 0, 1]).unwrap();
        assert_eq!(cell(&summary(&s.join("iron"))), "Day 9, quick");
        std::fs::write(s.join("GAME0.SAV"), [3, 0]).unwrap();
        std::fs::write(s.join("GAME4.SAV"), [2, 0]).unwrap();
        std::fs::write(s.join("DAY.SAV"), [4, 0]).unwrap();
        assert_eq!(cell(&summary(&s)), "Day 4, 2 saves");
        std::fs::remove_file(s.join("GAME4.SAV")).unwrap();
        assert_eq!(cell(&summary(&s)), "Day 4, 1 save");
        // COPY: MAIN's files only (not the other games' folders), byte for byte; the name rule and a name in use.
        assert_eq!(copy(&s, "MAIN", "copy1", true).unwrap(), "COPY1");
        let mut c: Vec<String> = std::fs::read_dir(s.join("COPY1")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        c.sort();
        assert_eq!(c, ["DAY.SAV", "GAME.TXT", "GAME0.SAV"]);
        assert_eq!((made_with(&s.join("COPY1")), made_with(&s.join("TEST")), made_with(&s)), (Some(true), Some(false), None));
        assert_eq!(std::fs::read(s.join("COPY1").join("DAY.SAV")).unwrap(), [4, 0]);
        assert_eq!(copy(&s, "MAIN", "iron", true).unwrap_err(), "IRON is in use.");
        assert!(copy(&s, "MAIN", "co py", true).is_err());
        assert_eq!(list(&s), ["MAIN", "COPY1", "IRON", "TEST"]);
        // DELETE: to TRASH, a second one of the same name beside it; MAIN cannot go.
        assert_eq!(trash(&s, "COPY1").unwrap(), s.join("TRASH").join("COPY1"));
        assert_eq!(copy(&s, "IRON", "COPY1", false).unwrap(), "COPY1");
        assert_eq!(trash(&s, "copy1").unwrap(), s.join("TRASH").join("COPY1.2"));
        assert_eq!(std::fs::read(s.join("TRASH").join("COPY1.2").join("quick.sav")).unwrap(), [9, 0, 1]);
        assert!(trash(&s, "MAIN").is_err() && s.join("DAY.SAV").exists());
        assert_eq!(list(&s), ["MAIN", "IRON", "TEST"]);
        // The lock: a second lock on the same folder is refused, another folder is free; the lock ends with its file.
        let l = lock(&s).unwrap();
        assert!(lock(&s).unwrap_err().starts_with("Another copy"));
        assert!(lock(&dir(&s, "IRON")).is_ok());
        drop(l);
        // (another test can start a process now: until its exec the child holds a copy of the file, and so the lock)
        assert!((0..200_000).any(|_| lock(&s).is_ok() || { std::thread::yield_now(); false }));
        let _ = std::fs::remove_dir_all(&s);
    }

    /// The help words under a game row (mock v2 A and B): empty, a day in progress, saves only.
    #[test]
    fn about_words() {
        let s = |day, saves, quick| Summary { day, saves, quick, dg: None, cheats: 0 };
        assert_eq!(about(&s(None, 0, false)), "No saves yet: a new game starts here.");
        assert_eq!(about(&s(Some(9), 0, true)), "Day 9, quick only. A day is in progress.");
        assert_eq!(about(&s(Some(4), 2, true)), "Day 4, 2 saves. A day is in progress.");
        assert_eq!(about(&s(Some(4), 1, false)), "Day 4, 1 save.");
        assert_eq!(about(&s(None, 3, false)), "3 saves.");
        assert_eq!(about(&Summary { cheats: 2, ..s(Some(4), 0, true) }), "Day 4, quick only. A day is in progress. Cheats used.");
    }
}
