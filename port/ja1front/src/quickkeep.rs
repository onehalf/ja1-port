//! #93 QUICK SAVES (Insert #14904 items 1 + 2, port only): kept sets of a game's day files. A kept set = QUICK.SAV,
//! QUICK.STS, DAY.SAV, OFFICE.SAV and the side files of the three saves (.DGM dg_mercs, .FND merc_perks), copied to
//! `<game>/KEPT/<folder>/` with `KEPT.TXT` (name, reason, real time, source). The copy goes to a temp folder first,
//! then one rename (as games::copy). An AUTO set is made before each step that writes over or deletes QUICK.SAV:
//! a Quick Save (reason quick), the delete at the start of a day or a new game (newday), the delete of a declined
//! Continue or an Exit to DOS (delete), USE (use). The newest KEEP_AUTO AUTO sets of the reasons quick and use stay;
//! older ones go. An AUTO set of newday or delete stays until the player deletes it. No QUICK.SAV = no set. An error
//! = one stderr line; the game step goes on unchanged. Nothing here changes a byte the game reads.
use std::path::{Path, PathBuf};

/// The folder of the kept sets inside a game folder (games.rs refuses it as a game name: MAIN is `saves/` itself).
pub const KEPT: &str = "KEPT";
/// The text file of a kept set.
pub const KEPT_TXT: &str = "KEPT.TXT";
/// The count of AUTO sets of the reasons quick and use that stay.
pub const KEEP_AUTO: usize = 5;

/// Why a set was kept.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reason {
    /// Before a Quick Save wrote over QUICK.SAV (dayloop.rs quick_save).
    Quick,
    /// Before the start of a day or a new game deleted it (dayloop.rs write_save, office).
    NewDay,
    /// Before a declined Continue or an Exit to DOS deleted it (quicksave.rs delete_day_files).
    Delete,
    /// Before USE put another set in its place.
    Use,
    /// The player's own KEEP.
    Own,
    /// Before the first cheat on a QUICK.SAV (#93 Insert #15210 item 4; UNDO = USE of it). Not one of the KEEP_AUTO.
    Cheat,
}

impl Reason {
    const ALL: [Reason; 6] = [Reason::Quick, Reason::NewDay, Reason::Delete, Reason::Use, Reason::Own, Reason::Cheat];
    /// The word in KEPT.TXT.
    pub fn word(self) -> &'static str {
        match self {
            Reason::Quick => "quick",
            Reason::NewDay => "newday",
            Reason::Delete => "delete",
            Reason::Use => "use",
            Reason::Own => "own",
            Reason::Cheat => "cheat",
        }
    }
    fn from_word(w: &str) -> Option<Reason> {
        Reason::ALL.into_iter().find(|r| r.word() == w)
    }
    /// The help line text of the reason.
    pub fn text(self) -> &'static str {
        match self {
            Reason::Quick => "kept before a Quick Save wrote over it",
            Reason::NewDay => "kept when a new day or NEW GAME deleted it",
            Reason::Delete => "kept when Continue (no) or Exit to DOS deleted it",
            Reason::Use => "kept before USE put another set in its place",
            Reason::Own => "kept by you",
            Reason::Cheat => "kept before the first cheat (UNDO)",
        }
    }
    /// An AUTO set of this reason is one of the KEEP_AUTO that go by themselves.
    pub fn rolls(self) -> bool {
        matches!(self, Reason::Quick | Reason::Use)
    }
}

/// One kept set.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    pub folder: PathBuf,
    /// The name the list shows (`AUTO hh:mm`, or the player's name).
    pub name: String,
    pub reason: Reason,
    /// AUTO = made by the port; a KEEP on it makes it the player's own (it never goes by itself).
    pub auto: bool,
    /// Real time of the keep, nanoseconds since 1970 (UTC).
    pub time_ns: u128,
}

/// The day file names of a set, the saves first.
const SAVES: [&str; 3] = ["QUICK.SAV", "DAY.SAV", "OFFICE.SAV"];

/// The files of the set in `dir` that are there (canonical name, path found in any case).
pub fn set_files(dir: &Path) -> Vec<(String, PathBuf)> {
    let mut names = vec![];
    for s in SAVES {
        let p = dir.join(s);
        names.push(s.to_string());
        for side in crate::sidesave::side_paths(&p) {
            names.push(side.file_name().unwrap().to_string_lossy().into_owned());
        }
    }
    // One listing of the folder, not a look-up per name: over sshfs each look-up waits for the network.
    let there: Vec<String> = std::fs::read_dir(dir)
        .map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|f| names.iter().any(|n| n.eq_ignore_ascii_case(f))).collect())
        .unwrap_or_default();
    names
        .into_iter()
        .filter_map(|n| {
            let f = there.iter().find(|f| **f == n).or_else(|| there.iter().find(|f| f.eq_ignore_ascii_case(&n)))?;
            let p = dir.join(f);
            p.is_file().then_some((n, p))
        })
        .collect()
}

/// Real time now, nanoseconds since 1970.
fn now_ns() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())
}

/// `hh:mm` of `ns` in local time (Insert #15159: tz.rs; no zone = UTC).
pub fn hhmm(ns: u128) -> String {
    hhmm_at(ns, crate::tz::local())
}

/// `hh:mm` of `ns` in zone `z` (None = UTC).
pub fn hhmm_at(ns: u128, z: Option<&crate::tz::Zone>) -> String {
    let secs = (ns / 1_000_000_000) as i64;
    let m = (secs + z.map_or(0, |z| z.offset(secs)) as i64).div_euclid(60).rem_euclid(24 * 60);
    format!("{:02}:{:02}", m / 60, m % 60)
}

/// `YYYY-MM-DD hh:mm` of `ns` in local time; with no zone `YYYY-MM-DD hh:mm UTC`.
pub fn date_time(ns: u128) -> String {
    date_time_at(ns, crate::tz::local())
}

/// `date_time` in zone `z` (None = UTC, the text says `UTC`; days to civil date: the proleptic Gregorian calendar).
pub fn date_time_at(ns: u128, z: Option<&crate::tz::Zone>) -> String {
    let secs = (ns / 1_000_000_000) as i64;
    let secs = secs + z.map_or(0, |z| z.offset(secs)) as i64;
    let (days, rem) = (secs.div_euclid(86400), secs.rem_euclid(86400));
    let z0 = days + 719_468;
    let era = z0.div_euclid(146_097);
    let doe = z0 - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + (m <= 2) as i64;
    format!("{:04}-{:02}-{:02} {:02}:{:02}{}", y, m, d, rem / 3600, rem / 60 % 60, if z.is_some() { "" } else { " UTC" })
}

/// The file time of `p`, nanoseconds since 1970.
pub fn file_ns(p: &Path) -> Option<u128> {
    let t = std::fs::metadata(p).and_then(|m| m.modified()).ok()?;
    t.duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_nanos())
}

/// Copies a file with its file time (#91: the time of the save, which the restore list shows). A time that cannot be
/// set is no error.
fn copy_file(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::copy(from, to)?;
    if let Ok(t) = std::fs::metadata(from).and_then(|m| m.modified()) {
        let _ = std::fs::OpenOptions::new().write(true).open(to).and_then(|f| f.set_modified(t));
    }
    Ok(())
}

/// Copies the set of `dir` (when QUICK.SAV is there) to `dir/KEPT/<folder>` with KEPT.TXT. Ok(None) = no QUICK.SAV.
/// A folder that exists is an error (the caller picks a free one).
pub fn keep(dir: &Path, folder: &str, name: &str, reason: Reason, auto: bool, time_ns: u128) -> Result<Option<PathBuf>, String> {
    keep_into(dir, &dir.join(KEPT), folder, name, reason, auto, time_ns)
}

/// keep with the kept folder `kept` of any game (COPY of the QUICK SAVE row puts the set in another game's list).
fn keep_into(dir: &Path, kept: &Path, folder: &str, name: &str, reason: Reason, auto: bool, time_ns: u128) -> Result<Option<PathBuf>, String> {
    let files = set_files(dir);
    if !files.iter().any(|(n, _)| n == "QUICK.SAV") {
        return Ok(None);
    }
    let kept = kept.to_path_buf();
    let to = kept.join(folder);
    if to.exists() {
        return Err(format!("{} is in use.", folder));
    }
    let part = kept.join(format!(".part-{}", folder));
    let _ = std::fs::remove_dir_all(&part);
    std::fs::create_dir_all(&part).map_err(|e| format!("Cannot make {}: {}", part.display(), e))?;
    let go = || -> Result<(), String> {
        for (n, p) in &files {
            copy_file(p, &part.join(n)).map_err(|e| format!("{}: {}", p.display(), e))?;
        }
        std::fs::write(part.join(KEPT_TXT), kept_txt(dir, name, reason, auto, time_ns)).map_err(|e| format!("{}: {}", KEPT_TXT, e))?;
        std::fs::rename(&part, &to).map_err(|e| format!("{}: {}", to.display(), e))
    };
    go().inspect_err(|_| {
        let _ = std::fs::remove_dir_all(&part);
    })?;
    Ok(Some(to))
}

/// The text of KEPT.TXT.
fn kept_txt(dir: &Path, name: &str, reason: Reason, auto: bool, time_ns: u128) -> String {
    format!(
        "name {}\nreason {}\nauto {}\ntime {}\nkept {}\nsource {}\n",
        name,
        reason.word(),
        auto as u8,
        time_ns,
        date_time(time_ns),
        dir.display()
    )
}

/// The kept sets of `dir`, newest first (sets with a broken KEPT.TXT are left out).
pub fn list(dir: &Path) -> Vec<Kept> {
    let mut v: Vec<Kept> = std::fs::read_dir(dir.join(KEPT))
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().is_dir() && !e.file_name().to_string_lossy().starts_with('.'))
                .filter_map(|e| read_txt(&e.path()))
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| b.time_ns.cmp(&a.time_ns).then(b.folder.cmp(&a.folder)));
    v
}

fn read_txt(folder: &Path) -> Option<Kept> {
    let t = std::fs::read_to_string(folder.join(KEPT_TXT)).ok()?;
    let get = |k: &str| t.lines().find_map(|l| l.strip_prefix(k).and_then(|r| r.strip_prefix(' ')));
    Some(Kept {
        folder: folder.to_path_buf(),
        name: get("name")?.to_string(),
        reason: Reason::from_word(get("reason")?)?,
        auto: get("auto")? == "1",
        time_ns: get("time")?.parse().ok()?,
    })
}

/// A free AUTO folder name for `ns`: `AUTO-hhmm`, then `AUTO-hhmm-2`, `-3` ... (no `:` in a folder name: Windows).
fn auto_folder(kept: &Path, ns: u128) -> (String, String) {
    word_folder(kept, ns, "AUTO")
}

/// A free kept folder `WORD-hhmm[-k]` and its list name `WORD hh:mm[k]` (AUTO, CHEAT).
pub(crate) fn word_folder(kept: &Path, ns: u128, word: &str) -> (String, String) {
    let hm = hhmm(ns);
    let base = format!("{}-{}", word, hm.replace(':', ""));
    let mut k = 1;
    loop {
        let (f, n) = if k == 1 { (base.clone(), format!("{} {}", word, hm)) } else { (format!("{}-{}", base, k), format!("{} {}{}", word, hm, k)) };
        if !kept.join(&f).exists() {
            return (f, n);
        }
        k += 1;
    }
}

/// A set on its way out: `prune` renames it to this + its keep time (the list leaves out names with a dot), then
/// `sweep` deletes it.
const OLD: &str = ".old-";

/// Takes the AUTO sets of the rolling reasons past the newest KEEP_AUTO out of the list. `sweep` deletes their files.
fn prune(dir: &Path) {
    for k in list(dir).into_iter().filter(|k| k.auto && k.reason.rolls()).skip(KEEP_AUTO) {
        if let Err(e) = std::fs::rename(&k.folder, dir.join(KEPT).join(format!("{}{}", OLD, k.time_ns))) {
            crate::elog!("quick saves: {}: {}", k.folder.display(), e);
        }
    }
}

/// Deletes the sets that `prune` took out of the list, also those of a run that ended before its sweep did.
fn sweep(dir: &Path) {
    let Ok(rd) = std::fs::read_dir(dir.join(KEPT)) else { return };
    for e in rd.flatten().filter(|e| e.file_name().to_string_lossy().starts_with(OLD)) {
        if let Err(x) = std::fs::remove_dir_all(e.path()) {
            crate::elog!("quick saves: {}: {}", e.path().display(), x);
        }
    }
}

/// The AUTO keep of `reason` before a step that writes over or deletes QUICK.SAV of `dir`. An error = one stderr
/// line; the caller goes on.
pub fn auto_keep(dir: &Path, reason: Reason) -> Option<PathBuf> {
    auto_keep_at(dir, reason, now_ns())
}

fn auto_keep_at(dir: &Path, reason: Reason, ns: u128) -> Option<PathBuf> {
    let (folder, name) = auto_folder(&dir.join(KEPT), ns);
    match keep(dir, &folder, &name, reason, true, ns) {
        Ok(p) => {
            if p.is_some() && reason.rolls() {
                prune(dir);
                sweep(dir);
            }
            p
        }
        Err(e) => {
            crate::elog!("quick saves: keep {}: {}", folder, e);
            None
        }
    }
}

/// KEEP on the QUICK SAVE row (item 5): the day files now as the player's set `name` (A-Z 0-9, 1 to 8: the game name
/// rule). Err = the red help line ("NAME is in use.", the name rule, no QUICK.SAV).
pub fn keep_own(dir: &Path, name: &str) -> Result<PathBuf, String> {
    let n = crate::games::check_name(name)?;
    if dir.join(KEPT).join(&n).exists() {
        return Err(format!("{} is in use.", n));
    }
    keep(dir, &n, &n, Reason::Own, false, now_ns())?.ok_or_else(|| "No quick save to keep.".to_string())
}

fn write_txt(k: &Kept, folder: &Path) -> Result<(), String> {
    let p = folder.join(KEPT_TXT);
    let old = std::fs::read_to_string(&p).map_err(|e| format!("{}: {}", KEPT_TXT, e))?;
    let new: String = old
        .lines()
        .map(|l| match l.split_once(' ').map(|x| x.0) {
            Some("name") => format!("name {}\n", k.name),
            Some("auto") => format!("auto {}\n", k.auto as u8),
            _ => format!("{}\n", l),
        })
        .collect();
    std::fs::write(&p, new).map_err(|e| format!("{}: {}", KEPT_TXT, e))
}

/// KEEP on a kept row (item 5): the set gets the name `name` and is the player's own (an AUTO set then never goes by
/// itself). Its reason and time stay.
pub fn rename(dir: &Path, k: &Kept, name: &str) -> Result<PathBuf, String> {
    let n = crate::games::check_name(name)?;
    let to = dir.join(KEPT).join(&n);
    if to != k.folder && to.exists() {
        return Err(format!("{} is in use.", n));
    }
    std::fs::rename(&k.folder, &to).map_err(|e| format!("Cannot rename {}: {}", k.name, e))?;
    write_txt(&Kept { name: n, auto: false, ..k.clone() }, &to)?;
    Ok(to)
}

/// The AUTO keep of USE: the day files `files` of `dir` move into a new set (a rename each, no copy). KEPT.TXT comes
/// first and the folder has its last name from the start, so a run that ends in the middle hides no file. Err = the
/// files are back in their places.
fn move_set(dir: &Path, files: &[(String, PathBuf)], ns: u128) -> Result<(), String> {
    let kept = dir.join(KEPT);
    let (folder, name) = auto_folder(&kept, ns);
    let to = kept.join(&folder);
    std::fs::create_dir_all(&to).map_err(|e| format!("Cannot make {}: {}", to.display(), e))?;
    let mut res = std::fs::write(to.join(KEPT_TXT), kept_txt(dir, &name, Reason::Use, true, ns)).map_err(|e| format!("{}: {}", KEPT_TXT, e));
    let mut moved = vec![];
    for (n, p) in files {
        if res.is_ok() {
            res = std::fs::rename(p, to.join(n)).map_err(|e| format!("{}: {}", p.display(), e));
            if res.is_ok() {
                moved.push((n, p));
            }
        }
    }
    if res.is_err() {
        let back = moved.iter().filter(|(n, p)| std::fs::rename(to.join(n), p).is_err()).count() == 0;
        // A file that did not go back stays in the set.
        if back {
            let _ = std::fs::remove_dir_all(&to);
        }
    }
    res
}

/// USE (item 5): an AUTO keep (reason use) of the day files, then the set `k` becomes the day files of `dir`
/// (a day file that the set does not hold goes). Continue and Alt+R then load it.
pub fn use_set(dir: &Path, k: &Kept) -> Result<(), String> {
    put_set(dir, k)?;
    sweep(dir);
    Ok(())
}

/// `use_set` for the restore list in the game: a background thread deletes the files of the set that rolled out, so
/// the player does not wait for it.
pub fn use_set_in_game(dir: &Path, k: &Kept) -> Result<(), String> {
    put_set(dir, k)?;
    let dir = dir.to_path_buf();
    std::thread::spawn(move || sweep(&dir));
    Ok(())
}

/// `use_set` without the sweep.
fn put_set(dir: &Path, k: &Kept) -> Result<(), String> {
    let files: Vec<(String, PathBuf)> = set_files(&k.folder);
    if !files.iter().any(|(n, _)| n == "QUICK.SAV") {
        return Err(format!("{} holds no QUICK.SAV.", k.name));
    }
    // Copy each file beside its place first, so a copy error leaves the day files and the sets as they were. All at
    // the same time: over sshfs each step of a copy waits for the network.
    let parts: Vec<PathBuf> = files.iter().map(|(n, _)| dir.join(format!(".part-{}", n))).collect();
    let res: Vec<std::io::Result<()>> = std::thread::scope(|s| {
        let jobs: Vec<_> = files.iter().zip(&parts).map(|((_, p), part)| s.spawn(move || copy_file(p, part))).collect();
        jobs.into_iter().map(|j| j.join().unwrap_or_else(|_| Err(std::io::Error::other("copy failed")))).collect()
    });
    if let Some(((_, p), Err(e))) = files.iter().zip(&res).find(|(_, r)| r.is_err()) {
        for q in &parts {
            let _ = std::fs::remove_file(q);
        }
        return Err(format!("{}: {}", p.display(), e));
    }
    let now = set_files(dir);
    if now.iter().any(|(n, _)| n == "QUICK.SAV") {
        if let Err(e) = move_set(dir, &now, now_ns()) {
            // No move (a file that another program holds): the copy of the other AUTO keeps.
            crate::elog!("quick saves: move: {}", e);
            auto_keep(dir, Reason::Use);
        }
    }
    // What did not move: a set with no QUICK.SAV (nothing to keep), or the files of the copy.
    for (_, p) in set_files(dir) {
        let _ = std::fs::remove_file(p);
    }
    for ((n, _), part) in files.iter().zip(&parts) {
        std::fs::rename(part, dir.join(n)).map_err(|e| format!("{}: {}", n, e))?;
    }
    // #150: the set is the game now, not the office that was left.
    crate::exitsave::remove(dir);
    // #140: after the copy, because the prune can take out `k` itself (the oldest rolling set).
    prune(dir);
    Ok(())
}

/// COPY (item 5): the set `k` into the kept list of the game folder `to` (its folder name, then `.2`, `.3` ... on a
/// clash). The target's own day files stay as they are.
pub fn copy_to(k: &Kept, to: &Path) -> Result<PathBuf, String> {
    let kept = to.join(KEPT);
    let base = k.folder.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
    let dst = (1..).map(|i| if i == 1 { kept.join(&base) } else { kept.join(format!("{}.{}", base, i)) }).find(|p| !p.exists()).unwrap_or_default();
    let part = kept.join(format!(".part-{}", base));
    let _ = std::fs::remove_dir_all(&part);
    std::fs::create_dir_all(&part).map_err(|e| format!("Cannot make {}: {}", part.display(), e))?;
    let go = || -> Result<(), String> {
        for e in std::fs::read_dir(&k.folder).map_err(|e| e.to_string())?.flatten() {
            if e.path().is_file() {
                copy_file(&e.path(), &part.join(e.file_name())).map_err(|x| format!("{}: {}", e.path().display(), x))?;
            }
        }
        std::fs::rename(&part, &dst).map_err(|e| format!("{}: {}", dst.display(), e))
    };
    go().inspect_err(|_| {
        let _ = std::fs::remove_dir_all(&part);
    })?;
    Ok(dst)
}

/// COPY on the QUICK SAVE row (item 5): the day files of `dir` (game `game`) as a set of the player's own in the kept
/// list of the game folder `to`, named after the game (`MAIN`, then `MAIN2` ... on a clash, 8 characters at most).
/// The target's own day files stay as they are.
pub fn copy_quick(dir: &Path, game: &str, to: &Path) -> Result<PathBuf, String> {
    let kept = to.join(KEPT);
    let name = (1..)
        .map(|i: usize| if i == 1 { game.to_string() } else { let t = i.to_string(); format!("{}{}", &game[..game.len().min(8 - t.len())], t) })
        .find(|n| !kept.join(n).exists())
        .unwrap_or_default();
    keep_into(dir, &kept, &name, &name, Reason::Own, false, now_ns())?.ok_or_else(|| "No quick save to copy.".to_string())
}

/// DELETE (item 5): the set goes to `saves/TRASH/<folder>` (`.2`, `.3` ... when the trash holds one); no file is erased.
pub fn trash(saves: &Path, k: &Kept) -> Result<PathBuf, String> {
    let bin = saves.join(crate::games::TRASH);
    std::fs::create_dir_all(&bin).map_err(|e| format!("Cannot make {}: {}", crate::games::TRASH, e))?;
    let base = k.folder.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
    let to = (1..).map(|i| if i == 1 { bin.join(&base) } else { bin.join(format!("{}.{}", base, i)) }).find(|p| !p.exists()).unwrap_or_default();
    std::fs::rename(&k.folder, &to).map_err(|e| format!("Cannot move {}: {}", k.name, e))?;
    Ok(to)
}

/// "Same as quick" (v3 Q1): the set's QUICK.SAV has the bytes of the game's QUICK.SAV now.
pub fn same_as_quick(dir: &Path, k: &Kept) -> bool {
    let q = |d: &Path| std::fs::read(crate::iso::any_case(&d.join("QUICK.SAV"))).ok();
    matches!((q(dir), q(&k.folder)), (Some(a), Some(b)) if a == b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> PathBuf {
        let d = std::env::temp_dir().join(format!("ja1_quickkeep_{}_{}", std::process::id(), now_ns()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Mutant hardening (2026-11-30): COPY of the QUICK SAVE row names the set after the game (then MAIN2 ..., 8
    /// characters at most) and needs a QUICK.SAV; USE refuses a set with no QUICK.SAV; the list leaves out a
    /// half-made `.part-` folder; each reason has its help text.
    #[test]
    fn copy_quick_names_use_needs_quick_list_skips_parts() {
        let (d, to) = (game(), game());
        assert_eq!(copy_quick(&d, "MAIN", &to).unwrap_err(), "No quick save to copy.");
        std::fs::write(d.join("QUICK.SAV"), [7]).unwrap();
        assert_eq!(copy_quick(&d, "MAIN", &to).unwrap(), to.join(KEPT).join("MAIN"));
        assert_eq!(std::fs::read(to.join(KEPT).join("MAIN").join("QUICK.SAV")).unwrap(), [7]);
        assert_eq!(copy_quick(&d, "MAIN", &to).unwrap(), to.join(KEPT).join("MAIN2"));
        assert_eq!(copy_quick(&d, "ABCDEFGH", &to).unwrap(), to.join(KEPT).join("ABCDEFGH"));
        assert_eq!(copy_quick(&d, "ABCDEFGH", &to).unwrap(), to.join(KEPT).join("ABCDEFG2"));
        let l = list(&to);
        assert_eq!(l.len(), 4);
        assert!(l.iter().all(|k| k.reason == Reason::Own && !k.auto), "{l:?}");
        // a set with DAY.SAV only: USE says so and changes nothing
        let bad = to.join(KEPT).join("MAIN2");
        std::fs::remove_file(bad.join("QUICK.SAV")).unwrap();
        std::fs::write(bad.join("DAY.SAV"), [8]).unwrap();
        let k = list(&to).into_iter().find(|k| k.folder == bad).unwrap();
        assert_eq!(use_set(&d, &k).unwrap_err(), "MAIN2 holds no QUICK.SAV.");
        assert_eq!(std::fs::read(d.join("QUICK.SAV")).unwrap(), [7]);
        assert!(!d.join("DAY.SAV").exists() && !d.join(KEPT).exists(), "no AUTO keep before a refused USE");
        // a half-made copy (a .part- folder with its KEPT.TXT) is no set
        let part = to.join(KEPT).join(".part-X");
        std::fs::create_dir_all(&part).unwrap();
        std::fs::copy(to.join(KEPT).join("MAIN").join(KEPT_TXT), part.join(KEPT_TXT)).unwrap();
        assert_eq!(list(&to).len(), 4);
        assert_eq!(Reason::Own.text(), "kept by you");
        assert_eq!(Reason::Use.text(), "kept before USE put another set in its place");
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&to);
    }

    /// Item 1: the set = the three saves, QUICK.STS and the side files there; any case of a name; KEPT.TXT.
    #[test]
    fn keep_copies_the_set() {
        let d = game();
        assert_eq!(keep(&d, "A", "A", Reason::Own, false, 1).unwrap(), None, "no QUICK.SAV = no set");
        std::fs::write(d.join("quick.sav"), [1, 2, 3]).unwrap();
        std::fs::write(d.join("QUICK.STS"), [4]).unwrap();
        std::fs::write(d.join("DAY.SAV"), [5]).unwrap();
        std::fs::write(d.join("DAY.FND"), [6]).unwrap();
        std::fs::write(d.join("QUICK.DGM"), [7]).unwrap();
        std::fs::write(d.join("GAME1.SAV"), [8]).unwrap();
        let to = keep(&d, "MINE", "MINE", Reason::Own, false, 1_764_459_900_000_000_000).unwrap().unwrap();
        let mut got: Vec<String> = std::fs::read_dir(&to).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        got.sort();
        assert_eq!(got, ["DAY.FND", "DAY.SAV", "KEPT.TXT", "QUICK.DGM", "QUICK.SAV", "QUICK.STS"]);
        assert_eq!(std::fs::read(to.join("QUICK.SAV")).unwrap(), [1, 2, 3]);
        let k = list(&d);
        assert_eq!(k.len(), 1);
        assert_eq!((k[0].name.as_str(), k[0].reason, k[0].auto), ("MINE", Reason::Own, false));
        assert!(std::fs::read_to_string(to.join(KEPT_TXT)).unwrap().contains(&format!("kept {}", date_time(1_764_459_900_000_000_000))));
        assert!(keep(&d, "MINE", "MINE", Reason::Own, false, 2).is_err(), "a folder in use");
        assert!(!d.join(KEPT).join(".part-MINE").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Item 2: 7 Quick Saves leave the 5 newest AUTO sets; a newday and a delete AUTO stay past them; names
    /// `AUTO hh:mm` with a digit on a clash.
    #[test]
    fn auto_keeps_roll_at_five() {
        let d = game();
        assert_eq!(auto_keep_at(&d, Reason::Quick, 1), None, "no QUICK.SAV = no set");
        std::fs::write(d.join("QUICK.SAV"), [0]).unwrap();
        let min = 60_000_000_000u128;
        auto_keep_at(&d, Reason::NewDay, 21 * 60 * min).unwrap();
        auto_keep_at(&d, Reason::Delete, 21 * 60 * min + 1).unwrap();
        for k in 0..7u8 {
            std::fs::write(d.join("QUICK.SAV"), [k]).unwrap();
            auto_keep_at(&d, Reason::Quick, (21 * 60 + 1) * min + k as u128).unwrap();
        }
        let l = list(&d);
        let names: Vec<&str> = l.iter().map(|k| k.name.as_str()).collect();
        // the 7th takes the free base name again (the prune of the 6th removed AUTO-2101)
        // (the names use the local hour of this run: Insert #15159; minutes 00 / 01 are the same in each zone in use)
        let h = hhmm(21 * 60 * min)[..2].to_string();
        let want: Vec<String> = ["01", "016", "015", "014", "013", "002", "00"].iter().map(|m| format!("AUTO {h}:{m}")).collect();
        assert_eq!(names, want);
        assert_eq!(std::fs::read(l[0].folder.join("QUICK.SAV")).unwrap(), [6]);
        assert_eq!(std::fs::read(l[4].folder.join("QUICK.SAV")).unwrap(), [2]);
        assert_eq!((l[5].reason, l[6].reason), (Reason::Delete, Reason::NewDay));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Item 2c: delete_day_files (declined Continue, Exit to DOS) keeps the set first (reason delete), then deletes.
    #[test]
    fn delete_day_files_keeps_first() {
        let d = game();
        std::fs::write(d.join("QUICK.SAV"), [9, 9]).unwrap();
        std::fs::write(d.join("OFFICE.SAV"), [8]).unwrap();
        crate::quicksave::delete_day_files(&d);
        assert!(!d.join("QUICK.SAV").exists() && !d.join("OFFICE.SAV").exists());
        let l = list(&d);
        assert_eq!((l.len(), l[0].reason, l[0].auto), (1, Reason::Delete, true));
        assert_eq!(std::fs::read(l[0].folder.join("QUICK.SAV")).unwrap(), [9, 9]);
        assert_eq!(std::fs::read(l[0].folder.join("OFFICE.SAV")).unwrap(), [8]);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Item 5 file actions: KEEP (own name, clash, rename of an AUTO set: it no longer rolls), USE (an AUTO keep of
    /// reason use first, then the set's bytes are the day files; a day file the set lacks goes), COPY (the target's
    /// QUICK.SAV stays; a clash gets .2), DELETE (to saves/TRASH, .2 on a clash), Same as quick.
    #[test]
    fn keep_use_copy_delete() {
        let saves = game();
        let d = saves.join("IRON");
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(keep_own(&d, "mine").unwrap_err(), "No quick save to keep.");
        std::fs::write(d.join("QUICK.SAV"), [1]).unwrap();
        std::fs::write(d.join("DAY.SAV"), [2]).unwrap();
        let mine = keep_own(&d, "mine").unwrap();
        assert_eq!(mine, d.join(KEPT).join("MINE"));
        assert_eq!(keep_own(&d, "MINE").unwrap_err(), "MINE is in use.");
        assert!(keep_own(&d, "no-way").is_err());
        assert!(same_as_quick(&d, &list(&d)[0]));
        // an AUTO set renamed by KEEP is own: 6 more quick keeps do not remove it
        std::fs::write(d.join("QUICK.SAV"), [3]).unwrap();
        let a = auto_keep_at(&d, Reason::Quick, 5).unwrap();
        let ak = list(&d).into_iter().find(|k| k.folder == a).unwrap();
        assert!(!same_as_quick(&d, &list(&d).into_iter().find(|k| k.name == "MINE").unwrap()));
        assert_eq!(rename(&d, &ak, "MINE").unwrap_err(), "MINE is in use.");
        let r = rename(&d, &ak, "best").unwrap();
        for i in 0..6 {
            auto_keep_at(&d, Reason::Quick, 10 + i).unwrap();
        }
        let l = list(&d);
        let best = l.iter().find(|k| k.folder == r).expect("renamed set gone");
        assert_eq!((best.name.as_str(), best.auto, best.reason), ("BEST", false, Reason::Quick));
        assert_eq!(l.iter().filter(|k| k.auto).count(), KEEP_AUTO);
        // USE MINE: QUICK.SAV [1] + DAY.SAV [2] come back; the day files of now ([3], DAY [2], OFFICE [4]) are kept
        std::fs::write(d.join("OFFICE.SAV"), [4]).unwrap();
        let mk = list(&d).into_iter().find(|k| k.name == "MINE").unwrap();
        use_set(&d, &mk).unwrap();
        assert_eq!(std::fs::read(d.join("QUICK.SAV")).unwrap(), [1]);
        assert_eq!(std::fs::read(d.join("DAY.SAV")).unwrap(), [2]);
        assert!(!d.join("OFFICE.SAV").exists(), "a day file the set lacks goes");
        let u = list(&d).into_iter().find(|k| k.reason == Reason::Use).expect("no AUTO of reason use");
        assert_eq!(std::fs::read(u.folder.join("QUICK.SAV")).unwrap(), [3]);
        assert_eq!(std::fs::read(u.folder.join("OFFICE.SAV")).unwrap(), [4]);
        // COPY into game TEST: its QUICK.SAV stays; a second copy gets .2
        let t = saves.join("TEST");
        std::fs::create_dir_all(&t).unwrap();
        std::fs::write(t.join("QUICK.SAV"), [7]).unwrap();
        assert_eq!(copy_to(&mk, &t).unwrap(), t.join(KEPT).join("MINE"));
        assert_eq!(copy_to(&mk, &t).unwrap(), t.join(KEPT).join("MINE.2"));
        assert_eq!(std::fs::read(t.join("QUICK.SAV")).unwrap(), [7]);
        assert_eq!(std::fs::read(t.join(KEPT).join("MINE").join("QUICK.SAV")).unwrap(), [1]);
        assert_eq!(list(&t).len(), 2);
        // DELETE: to saves/TRASH
        assert_eq!(trash(&saves, &mk).unwrap(), saves.join("TRASH").join("MINE"));
        let m2 = list(&t).into_iter().find(|k| k.folder.ends_with("MINE")).unwrap();
        assert_eq!(trash(&saves, &m2).unwrap(), saves.join("TRASH").join("MINE.2"));
        assert!(!mk.folder.exists() && std::fs::read(saves.join("TRASH").join("MINE").join("QUICK.SAV")).unwrap() == [1]);
        let _ = std::fs::remove_dir_all(&saves);
    }

    /// #140: USE on the oldest of KEEP_AUTO rolling sets. The AUTO keep of USE removes that set from the list, but its
    /// files (side files too) are the day files then, and no `.part-` file stays.
    #[test]
    fn use_the_oldest_auto_set() {
        let d = game();
        for k in 0..=KEEP_AUTO as u8 {
            for (n, b) in [("QUICK.SAV", k), ("QUICK.STS", 10 + k), ("DAY.SAV", 20 + k), ("OFFICE.SAV", 30 + k)] {
                std::fs::write(d.join(n), [b]).unwrap();
            }
            if (k as usize) < KEEP_AUTO {
                auto_keep_at(&d, Reason::Quick, 1 + k as u128).unwrap();
            }
        }
        let l = list(&d);
        assert_eq!(l.len(), KEEP_AUTO);
        use_set(&d, l.last().unwrap()).unwrap();
        let day = |n: &str| std::fs::read(d.join(n)).unwrap();
        assert_eq!([day("QUICK.SAV"), day("QUICK.STS"), day("DAY.SAV"), day("OFFICE.SAV")], [[0], [10], [20], [30]]);
        let l = list(&d);
        let quick: Vec<u8> = l.iter().map(|k| std::fs::read(k.folder.join("QUICK.SAV")).unwrap()[0]).collect();
        assert_eq!(quick, [5, 4, 3, 2, 1], "the old day files are the newest AUTO set");
        assert_eq!(l[0].reason, Reason::Use);
        assert_eq!(std::fs::read(l[0].folder.join("OFFICE.SAV")).unwrap(), [35]);
        for dir in [&d, &l[0].folder] {
            assert!(!std::fs::read_dir(dir).unwrap().flatten().any(|e| e.file_name().to_string_lossy().starts_with(".part-")));
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The restore list in the game: the same end state as USE, and the set that rolled out goes in the background. A
    /// sweep that did not run (`.old-` folder) shows no set and goes at the next one.
    #[test]
    fn use_in_game_and_the_sweep() {
        let d = game();
        for k in 0..=KEEP_AUTO as u8 {
            std::fs::write(d.join("QUICK.SAV"), [k]).unwrap();
            if (k as usize) < KEEP_AUTO {
                auto_keep_at(&d, Reason::Quick, 1 + k as u128).unwrap();
            }
        }
        let l = list(&d);
        put_set(&d, &l[0]).unwrap();
        let old = d.join(KEPT).join(".old-1");
        assert!(old.join("QUICK.SAV").exists(), "put_set deletes no set");
        assert_eq!(list(&d).len(), KEEP_AUTO);
        assert_eq!(std::fs::read(d.join("QUICK.SAV")).unwrap(), [4]);
        use_set_in_game(&d, &l[1]).unwrap();
        assert_eq!(std::fs::read(d.join("QUICK.SAV")).unwrap(), [3]);
        assert_eq!(list(&d).len(), KEEP_AUTO);
        let end = now_ns() + 10_000_000_000;
        let left = || std::fs::read_dir(d.join(KEPT)).unwrap().flatten().any(|e| e.file_name().to_string_lossy().starts_with(OLD));
        while left() && now_ns() < end {
            std::thread::yield_now();
        }
        assert!(!left(), "the background sweep did not delete the old sets");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The move of the day files: an error puts each file back and leaves no set.
    #[test]
    fn a_move_error_puts_the_files_back() {
        let d = game();
        std::fs::write(d.join("quick.sav"), [1]).unwrap();
        let mut f = set_files(&d);
        assert_eq!(f, [("QUICK.SAV".to_string(), d.join("quick.sav"))]);
        f.push(("DAY.SAV".to_string(), d.join("DAY.SAV"))); // not there: its rename fails
        assert!(move_set(&d, &f, 1).unwrap_err().contains("DAY.SAV"));
        assert_eq!(std::fs::read(d.join("quick.sav")).unwrap(), [1]);
        assert_eq!(std::fs::read_dir(d.join(KEPT)).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// #91: the file time of a save goes with it through the AUTO keep, COPY and USE.
    #[test]
    fn the_save_time_goes_with_the_set() {
        let (d, to) = (game(), game());
        let q = d.join("QUICK.SAV");
        std::fs::write(&q, [1]).unwrap();
        let t = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_764_459_900);
        std::fs::OpenOptions::new().write(true).open(&q).unwrap().set_modified(t).unwrap();
        let ns = Some(1_764_459_900_000_000_000);
        auto_keep_at(&d, Reason::Quick, 7).unwrap();
        std::fs::write(&q, [2]).unwrap();
        assert_ne!(file_ns(&q), ns);
        let k = list(&d).remove(0);
        assert_eq!((k.time_ns, file_ns(&k.folder.join("QUICK.SAV"))), (7, ns), "keep");
        assert_eq!(file_ns(&copy_to(&k, &to).unwrap().join("QUICK.SAV")), ns, "copy");
        use_set(&d, &k).unwrap();
        assert_eq!((std::fs::read(&q).unwrap(), file_ns(&q)), (vec![1], ns), "use");
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&to);
    }

    /// #140: a copy error in USE leaves the day files and every set as they were (no AUTO keep, no prune).
    #[test]
    fn use_copy_error_changes_nothing() {
        let d = game();
        for k in 0..=KEEP_AUTO as u8 {
            std::fs::write(d.join("QUICK.SAV"), [k]).unwrap();
            std::fs::write(d.join("DAY.SAV"), [20 + k]).unwrap();
            if (k as usize) < KEEP_AUTO {
                auto_keep_at(&d, Reason::Quick, 1 + k as u128).unwrap();
            }
        }
        // a folder at the place of the second copy: that copy fails
        std::fs::create_dir(d.join(".part-DAY.SAV")).unwrap();
        let before = list(&d);
        assert!(use_set(&d, before.last().unwrap()).unwrap_err().contains("DAY.SAV"));
        assert_eq!(list(&d), before);
        assert_eq!((std::fs::read(d.join("QUICK.SAV")).unwrap(), std::fs::read(d.join("DAY.SAV")).unwrap()), (vec![5], vec![25]));
        assert!(!d.join(".part-QUICK.SAV").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn times() {
        assert_eq!(date_time_at(0, None), "1970-01-01 00:00 UTC");
        assert_eq!(date_time_at(951_782_400_000_000_000, None), "2000-02-29 00:00 UTC");
        // century and leap-year edges (mutant hardening 2026-11-30: the 36524 / 146096 terms of the year of the era)
        for (secs, t) in [(4_107_456_000u128, "2100-02-28 00:00"), (4_107_542_400, "2100-03-01 00:00"), (4_102_358_400, "2099-12-31 00:00"),
                          (13_574_563_200, "2400-02-29 00:00"), (13_574_649_600, "2400-03-01 00:00"), (1_772_236_800, "2026-02-28 00:00"),
                          (1_772_323_200, "2026-03-01 00:00"), (946_684_740, "1999-12-31 23:59"), (10_418_803_200, "2300-02-28 00:00"),
                          (7_289_568_000, "2200-12-31 00:00")] {
            assert_eq!(date_time_at(secs * 1_000_000_000, None), format!("{t} UTC"));
        }
        assert_eq!(hhmm_at(1_764_459_900_000_000_000, None), "23:45");
        // Insert #15159: local time from a TZif zone (America/Chicago fixture), no "UTC" word
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("data").join("America_Chicago.tzif");
        let z = crate::tz::parse_tzif(&std::fs::read(p).unwrap()).unwrap();
        assert_eq!(hhmm_at(1_796_084_975_284_057_842, Some(&z)), "18:29");
        assert_eq!(date_time_at(1_796_084_975_284_057_842, Some(&z)), "2026-11-30 18:29");
        assert_eq!(date_time_at(1_796_084_975_284_057_842, None), "2026-12-01 00:29 UTC");
        // each side of the DST changes of 2026 (03-08 08:00 UTC, 11-01 07:00 UTC)
        let ns = |s: i64| s as u128 * 1_000_000_000;
        let mar = crate::tz::days_from_civil(2026, 3, 8) * 86400 + 8 * 3600;
        let nov = crate::tz::days_from_civil(2026, 11, 1) * 86400 + 7 * 3600;
        assert_eq!([hhmm_at(ns(mar - 60), Some(&z)), hhmm_at(ns(mar), Some(&z))], ["01:59", "03:00"]);
        assert_eq!([hhmm_at(ns(nov - 60), Some(&z)), hhmm_at(ns(nov), Some(&z))], ["01:59", "01:00"]);
    }
}
