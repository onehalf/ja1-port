//! #139 (port option, not in the original): the settings of one game. The options of the setup tabs RULES and CAMPAIGN
//! (`Opt::per_game`) change the play, so each game folder (games.rs) keeps its own in `GAME.CFG`; the other tabs are
//! one set for all games in ja1.cfg. A folder without GAME.CFG (a kept save, a test map, a game from before #139)
//! plays with the lines of ja1.cfg. Also the second copy of ja1.cfg (`ja1.cfg.bak`): a missing ja1.cfg comes back
//! from it, with a message, never the defaults without a word.
use crate::config::{self, OPTS};
use std::path::{Path, PathBuf};

pub const FILE: &str = "GAME.CFG";
/// One value index per option (config::parse).
pub type Values = [usize; OPTS.len()];

/// The GAME.CFG text of folder `dir` (None: no file, or only blanks).
fn text(dir: &Path) -> Option<String> {
    std::fs::read_to_string(crate::iso::any_case(&dir.join(FILE))).ok().filter(|t| !t.trim().is_empty())
}

pub fn has(dir: &Path) -> bool {
    text(dir).is_some()
}

/// `shared` (the values of ja1.cfg) with the per-game options of `dir`; the same values when it has no GAME.CFG. An
/// option that GAME.CFG does not name (one newer than the file) has its default, not the value of another game.
pub fn values(dir: &Path, shared: &Values, bad: &mut Vec<String>) -> Values {
    let mut v = *shared;
    if let Some(t) = text(dir) {
        let own = config::parse(&t, bad);
        for i in (0..OPTS.len()).filter(|&i| OPTS[i].per_game()) {
            v[i] = own[i];
        }
    }
    v
}

/// Writes the per-game options of `v` into `dir` (made when it is not there).
pub fn write(dir: &Path, v: &Values) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let head = "# JA1 port: the RULES and CAMPAIGN settings of this game (#139). The setup screen writes this file.\n\
                # An environment variable of the same option wins over the file.\n";
    std::fs::write(crate::iso::any_case(&dir.join(FILE)), head.to_string() + &config::option_lines(v, |o| o.per_game()))
}

/// Each game in `saves` that has no GAME.CFG gets one with `v` (the setup save, before ja1.cfg takes other values).
pub fn seed(saves: &Path, v: &Values) -> std::io::Result<()> {
    for g in crate::games::list(saves) {
        let d = crate::games::dir(saves, &g);
        if !has(&d) {
            write(&d, v)?;
        }
    }
    Ok(())
}

/// The game folder that a start with the arguments `argv` plays: `--menu DIR`, or the folder of `--play SAVE`.
pub fn start_dir(argv: &[String]) -> Option<PathBuf> {
    let after = |k: &str| argv.iter().position(|a| a == k).and_then(|i| argv.get(i + 1)).filter(|a| !a.starts_with("--"));
    after("--menu").map(PathBuf::from).or_else(|| after("--play").and_then(|s| Path::new(s).parent().map(Path::to_path_buf)))
}

/// The folder whose GAME.CFG this process read (config::load_into_env): a live per-game option goes there.
static ACTIVE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

pub fn set_active(dir: &Path) {
    let _ = ACTIVE.set(dir.to_path_buf());
}

/// The game folder that takes option `key` when play changes it (None = ja1.cfg takes it).
pub fn active_for(key: &str) -> Option<&'static Path> {
    let own = OPTS.iter().any(|o| o.key == key && o.per_game());
    ACTIVE.get().filter(|_| own).map(PathBuf::as_path)
}

/// Sets option `i` to value index `j` in the GAME.CFG of `dir`, the other options as the file has them.
pub fn set(dir: &Path, i: usize, j: usize) -> std::io::Result<()> {
    let mut v = values(dir, &OPTS.each_ref().map(|o| o.default), &mut vec![]);
    v[i] = j;
    write(dir, &v)
}

/// What the program start found (`start_file`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    /// ja1.cfg is there.
    Read,
    /// ja1.cfg was missing or blank: the copy is back in its place.
    Restored,
    /// No ja1.cfg and no copy: the defaults.
    Defaults,
}

/// The second copy of the settings file `cfg`: the same name with `.bak` behind it.
pub fn copy_path(cfg: &Path) -> PathBuf {
    let mut s = cfg.as_os_str().to_os_string();
    s.push(".bak");
    s.into()
}

fn filled(p: &Path) -> bool {
    std::fs::read_to_string(p).is_ok_and(|t| !t.trim().is_empty())
}

/// Puts the copy back when `cfg` is missing or blank.
pub fn restore(cfg: &Path) -> Start {
    let bak = copy_path(cfg);
    if filled(cfg) {
        return Start::Read;
    }
    if filled(&bak) {
        match std::fs::copy(&bak, cfg) {
            Ok(_) => {
                crate::elog!("config: {} was missing: {} put back", cfg.display(), bak.display());
                return Start::Restored;
            }
            Err(e) => crate::elog!("config: {} not put back: {}", bak.display(), e),
        }
    }
    if cfg.exists() { Start::Read } else { Start::Defaults }
}

/// `restore` of config::path(), once per process, before anything reads the file.
pub fn start_file() -> Start {
    static S: std::sync::OnceLock<Start> = std::sync::OnceLock::new();
    *S.get_or_init(|| restore(&config::path()))
}

/// Copies `cfg` to its second copy (only a file that holds something).
pub fn keep_copy(cfg: &Path) {
    if filled(cfg) {
        if let Err(e) = std::fs::copy(cfg, copy_path(cfg)) {
            crate::elog!("config: {}: {}", copy_path(cfg).display(), e);
        }
    }
}

/// The setup help line for `st`; `played` = the saves folder holds a game (a first start needs no warning).
pub fn start_note(st: Start, played: bool) -> Option<&'static str> {
    match st {
        Start::Restored => Some("ja1.cfg was missing. Setup put back its copy, ja1.cfg.bak. Check the tabs."),
        Start::Defaults if played => Some("ja1.cfg is missing and there is no copy. The settings for all games are the defaults."),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ja1_gamecfg_{}_{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn defaults() -> Values {
        OPTS.each_ref().map(|o| o.default)
    }

    /// GAME.CFG holds the RULES and CAMPAIGN options and no other; they win over ja1.cfg, the other options do not.
    #[test]
    fn a_game_has_its_own_rules() {
        let d = tmp("own");
        let mut a = defaults();
        (a[config::GUNS], a[config::FIXES], a[config::FULLSCREEN]) = (1, 2, 1);
        assert_eq!(values(&d, &a, &mut vec![]), a, "no file: ja1.cfg");
        write(&d, &a).unwrap();
        let t = text(&d).unwrap();
        for o in OPTS.iter() {
            assert_eq!(t.contains(&format!("\n{} = ", o.key)), o.per_game(), "{}", o.key);
        }
        let mut bad = vec![];
        let v = values(&d, &defaults(), &mut bad);
        assert_eq!((v[config::GUNS], v[config::FIXES], v[config::FULLSCREEN]), (1, 2, 0));
        assert!(bad.is_empty(), "{:?}", bad);
        // a key that the file lacks = its default, not the shared value; a blank file = no file
        std::fs::write(d.join(FILE), "fixes = all\n").unwrap();
        assert_eq!(values(&d, &a, &mut vec![])[config::GUNS], 0);
        std::fs::write(d.join(FILE), "\n").unwrap();
        assert_eq!(values(&d, &a, &mut vec![]), a);
        // a live change keeps the other options
        write(&d, &a).unwrap();
        set(&d, config::BARK_PACK, 2).unwrap();
        let v = values(&d, &defaults(), &mut vec![]);
        assert_eq!((v[config::BARK_PACK], v[config::GUNS], v[config::FIXES]), (2, 1, 2));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn seed_fills_only_games_without_a_file() {
        let s = tmp("seed");
        for g in ["A", "B", "KEPT", "TRASH"] {
            std::fs::create_dir_all(s.join(g)).unwrap();
        }
        let mut on = defaults();
        on[config::GUNS] = 1;
        write(&s.join("A"), &defaults()).unwrap();
        seed(&s, &on).unwrap();
        let guns = |d: &Path| values(d, &defaults(), &mut vec![])[config::GUNS];
        assert_eq!((guns(&s), guns(&s.join("A")), guns(&s.join("B"))), (1, 0, 1));
        assert!(!has(&s.join("KEPT")) && !has(&s.join("TRASH")));
        let _ = std::fs::remove_dir_all(&s);
    }

    /// A setting changed during play goes to the file it belongs to: a per-game one to the GAME.CFG that the start
    /// read, a shared one to ja1.cfg; the other file keeps its bytes. A game without GAME.CFG has all in ja1.cfg.
    #[test]
    fn a_live_change_goes_to_the_right_file() {
        crate::sidesave::run_alone("gamecfg::tests::a_live_change_goes_to_the_right_file", || {
            let d = tmp("live");
            let (cfg, old, new) = (d.join("ja1.cfg"), d.join("OLD"), d.join("NEW"));
            std::fs::create_dir_all(&old).unwrap();
            write(&new, &defaults()).unwrap();
            std::fs::write(&cfg, "music = off\n").unwrap();
            std::env::set_var("JA1_CONFIG", &cfg);
            let read = |p: &Path| std::fs::read_to_string(p).unwrap();
            let shared = || config::parse(&read(&cfg), &mut vec![]);
            let own = || config::parse(&read(&new.join(FILE)), &mut vec![]);

            config::load_into_env(Some(&old));
            assert_eq!((active_for("guns"), active_for("fullscreen")), (None, None));
            config::set_in_file("guns", "on").unwrap();
            assert_eq!((shared()[config::GUNS], shared()[config::MUSIC]), (1, 0));
            assert!(!has(&old), "a change makes no GAME.CFG");

            config::load_into_env(Some(&new));
            let before = read(&cfg);
            config::set_in_file("fixes", OPTS[config::FIXES].values[2].0).unwrap();
            assert_eq!((own()[config::FIXES], own()[config::GUNS]), (2, 0));
            config::set_in_file("fixes", "no such value").unwrap();
            assert_eq!(own()[config::FIXES], 2);
            assert_eq!(read(&cfg), before, "ja1.cfg keeps its bytes");

            let before = read(&new.join(FILE));
            config::set_in_file("fullscreen", "on").unwrap();
            assert_eq!((shared()[config::FULLSCREEN], shared()[config::FIXES]), (1, defaults()[config::FIXES]));
            assert_eq!(read(&new.join(FILE)), before, "GAME.CFG keeps its bytes");
            let _ = std::fs::remove_dir_all(&d);
        });
    }

    /// A damaged GAME.CFG: a bad line gives the default of that option and one message, the good lines count.
    #[test]
    fn a_damaged_file_keeps_its_good_lines() {
        let d = tmp("damaged");
        std::fs::write(d.join(FILE), "guns = on\nfixes = \u{1}\u{2}\nba").unwrap();
        let mut a = defaults();
        (a[config::FIXES], a[config::FULLSCREEN]) = (2, 1);
        let mut bad = vec![];
        let v = values(&d, &a, &mut bad);
        assert_eq!((v[config::GUNS], v[config::FIXES], v[config::FULLSCREEN]), (1, defaults()[config::FIXES], 1));
        assert!(!bad.is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn start_folder_from_the_arguments() {
        let a = |s: &str| start_dir(&s.split(' ').map(String::from).collect::<Vec<_>>());
        assert_eq!(a("i e --menu saves/A"), Some("saves/A".into()));
        assert_eq!(a("i e --play saves/DAY.SAV 7"), Some("saves".into()));
        assert_eq!((a("i e --menu"), a("i e --script x 1 y z")), (None, None));
    }

    /// The case of 2026-12-24: ja1.cfg went away. The copy comes back; without one the setup says so.
    #[test]
    fn a_missing_file_comes_back_from_the_copy() {
        let d = tmp("bak");
        let c = d.join("ja1.cfg");
        assert_eq!(restore(&c), Start::Defaults);
        keep_copy(&c);
        assert!(!c.exists() && !copy_path(&c).exists(), "nothing made from nothing");
        std::fs::write(&c, "guns = on\n").unwrap();
        assert_eq!(restore(&c), Start::Read);
        keep_copy(&c);
        std::fs::remove_file(&c).unwrap();
        assert_eq!(restore(&c), Start::Restored);
        assert_eq!(std::fs::read_to_string(&c).unwrap(), "guns = on\n");
        std::fs::write(&c, "").unwrap();
        keep_copy(&c);
        assert_eq!(restore(&c), Start::Restored, "a blank file does not replace the copy");
        assert!(start_note(Start::Restored, false).is_some() && start_note(Start::Defaults, true).is_some());
        assert_eq!((start_note(Start::Defaults, false), start_note(Start::Read, true)), (None, None));
        let _ = std::fs::remove_dir_all(&d);
    }
}
