//! Insert #14698 part A (port safety, not in the original): a save write that fails must not leave a broken file,
//! must not write the side files of that save, and must tell the player. With no error nothing changes: the save
//! bytes and file names stay those of 1.13b.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The window's message for a failed save (a double-click start has no terminal). None = stderr only.
type FailHook = Box<dyn Fn(&str) + Send>;

static FAIL_HOOK: Mutex<Option<FailHook>> = Mutex::new(None);

/// The window sets the hook that shows a failed save to the player (None takes it away).
pub fn set_fail_hook(f: Option<FailHook>) {
    *FAIL_HOOK.lock().unwrap_or_else(|e| e.into_inner()) = f;
}

/// The text of the failed-save message: the file name and the note that the old save stays.
pub fn fail_text(path: &Path) -> String {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    format!("SAVE FAILED: {}. The old save is kept.", name)
}

/// A failed save: one stderr line with the cause, then the window's message.
pub fn report(path: &Path, e: &std::io::Error) {
    crate::elog!("save: {}: {}", path.display(), e);
    if let Some(f) = FAIL_HOOK.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        f(&fail_text(path));
    }
}

/// `NAME.tmp` beside `path`.
fn tmp_path(path: &Path) -> PathBuf {
    let mut n = path.file_name().map(|n| n.to_os_string()).unwrap_or_default();
    n.push(".tmp");
    path.with_file_name(n)
}

/// Writes `bytes` to `NAME.tmp` in the folder of `path`, flushes it to the disk, then renames it over `path`. An
/// error leaves the old file as it was and deletes the `.tmp`. An old file with the same name in another case is the
/// file that is written over (Insert #16326 part 8: never two sets of one save); a new file gets the name of `path`.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let path = &*crate::iso::any_case(path);
    let tmp = tmp_path(path);
    let r = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, path)
    })();
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}

/// Writes all of `files` (path, bytes) or none: first each new file and a copy of each old one go beside their places, so
/// a full disk stops here; then the new files are renamed over the old ones. An error puts the old files back.
/// `fail_at` (tests): the rename of this file fails.
pub fn write_all(files: &[(PathBuf, Vec<u8>)], fail_at: Option<usize>) -> std::io::Result<()> {
    let with = |p: &Path, ext: &str| {
        let mut n = p.file_name().map(|n| n.to_os_string()).unwrap_or_default();
        n.push(ext);
        p.with_file_name(n)
    };
    let mut done = 0;
    let r = (|| {
        for (p, b) in files {
            let mut f = std::fs::File::create(with(p, ".tmp"))?;
            f.write_all(b)?;
            f.sync_all()?;
            if p.exists() {
                std::fs::copy(p, with(p, ".old"))?;
            }
        }
        for (k, (p, _)) in files.iter().enumerate() {
            if fail_at == Some(k) {
                return Err(std::io::Error::other("test"));
            }
            std::fs::rename(with(p, ".tmp"), p)?;
            done = k + 1;
        }
        Ok(())
    })();
    if r.is_err() {
        for (p, _) in &files[..done] {
            let old = with(p, ".old");
            let back = if old.exists() { std::fs::rename(&old, p) } else { std::fs::remove_file(p) };
            if let Err(e) = back {
                // the copy of the old file stays beside it
                crate::elog!("save: {}: {}", old.display(), e);
                return r;
            }
        }
    }
    for (p, _) in files {
        let _ = std::fs::remove_file(with(p, ".tmp"));
        let _ = std::fs::remove_file(with(p, ".old"));
    }
    r
}

/// A save file and then its side files (dg_mercs `.DGM`, merc_perks `.STS`/`.FND`). An error: `report`, and no side
/// file is written or deleted. Returns whether the save is on the disk.
pub fn write_save(path: &Path, save: &[u8], profiles: &[u8], stash: &[[u8; 3]]) -> bool {
    if let Err(e) = write_atomic(path, save) {
        report(path, &e);
        return false;
    }
    crate::sidesave::after_write(path, save, profiles, stash);
    true
}

/// A side file: `write_atomic`, an error is one stderr line (the save itself is on the disk).
pub fn write_side(path: &Path, bytes: &[u8]) {
    if let Err(e) = write_atomic(path, bytes) {
        crate::elog!("save: {}: {}", path.display(), e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ja1-savewrite-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn atomic_write_replaces_and_leaves_no_tmp() {
        let d = dir("good");
        let p = d.join("GAME1.SAV");
        std::fs::write(&p, b"old").unwrap();
        write_atomic(&p, b"new bytes").unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"new bytes");
        assert!(!tmp_path(&p).exists());
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn failed_write_keeps_the_old_file() {
        let d = dir("fail");
        let p = d.join("GAME2.SAV");
        std::fs::write(&p, b"old save").unwrap();
        // A folder in the place of NAME.tmp: the create fails as on a read-only folder (also as root).
        std::fs::create_dir(tmp_path(&p)).unwrap();
        assert!(write_atomic(&p, b"new").is_err());
        assert_eq!(std::fs::read(&p).unwrap(), b"old save");
        std::fs::remove_dir(tmp_path(&p)).unwrap();
        // A missing folder: an error, no file appears.
        let q = d.join("none").join("QUICK.SAV");
        assert!(write_atomic(&q, b"x").is_err());
        assert!(!q.exists() && !tmp_path(&q).exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn failed_save_writes_no_side_file_and_tells() {
        let d = dir("side");
        let p = d.join("GAME3.SAV");
        std::fs::create_dir(tmp_path(&p)).unwrap();
        let seen = std::sync::Arc::new(Mutex::new(Vec::<String>::new()));
        let s2 = seen.clone();
        set_fail_hook(Some(Box::new(move |t| s2.lock().unwrap().push(t.to_string()))));
        let ok = write_save(&p, &[0u8; 64], &[], &[]);
        set_fail_hook(None);
        assert!(!ok);
        // Count only this save's line: the hook is global, and other tests run at the same time.
        let mine = seen.lock().unwrap().iter().filter(|t| t.as_str() == "SAVE FAILED: GAME3.SAV. The old save is kept.").count();
        assert_eq!(mine, 1);
        assert!(!p.exists() && !crate::dgsave::side_path(&p).exists() && !crate::perksave::side_path(&p).exists());
        let _ = std::fs::remove_dir_all(&d);
    }
}
