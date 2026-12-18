//! One read cache for game data (Insert #14598): game-folder files (`iso::read_any_case`, `iso::game_file`), CD image
//! extents (`Iso::read` and its folder lists) and the sound archives (`Sound::archive`). The first read fills the cache;
//! later reads share the bytes. Over a slow mount (sshfs) a right click on an item read 14 MB of INV archives before the
//! item box showed; the original reads nothing new there.
//!
//! Files the port writes are never cached: saves (*.SAV, *.DGM, *.STS, *.FND, *.DLG, anything under a `saves` folder), the config
//! (*.cfg), logs and recordings. A cached file is checked against its length and change time, so a file that changes
//! on disk is read again; Insert #15454 part 3: at most once per [`CHECK_EVERY`] per path (a stat over sshfs waits for
//! the network, and a voice start in the main thread must not wait). A game-data path found missing is not looked up
//! again (the game folder gets no new game data while the game runs; Sound::archive looks for a voice archive in the
//! game folder before the CD on each quote). [`recheck`] makes the next read of every path check again.
//!
//! `JA1_SLOW_READ_MS=N` (tests): each open, stat and read from disk here waits N ms first (a slow mount).
//!
//! `JA1_READ_LOG=FILE` appends one line per read from disk (`path` or `path@offset+len`): the read-count test uses it.
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

/// Insert #15454 part 3: a cached file's stamp (and a missing path) is checked again after this wall time.
pub const CHECK_EVERY: Duration = Duration::from_secs(5);

/// [`recheck`] moves it on: a check made at an older value is out of date.
static EPOCH: AtomicU64 = AtomicU64::new(0);

/// The next read of every path checks the disk again (a cached file's stamp, a missing path).
pub fn recheck() {
    EPOCH.fetch_add(1, Ordering::Relaxed);
    missing().lock().unwrap_or_else(|e| e.into_inner()).clear();
}

/// A check made at `at` holds still (same epoch, less than [`CHECK_EVERY`] ago).
fn fresh(at: Option<(Instant, u64)>) -> bool {
    at.is_some_and(|(t, e)| e == EPOCH.load(Ordering::Relaxed) && t.elapsed() < CHECK_EVERY)
}

fn now() -> Option<(Instant, u64)> {
    Some((Instant::now(), EPOCH.load(Ordering::Relaxed)))
}

/// Paths found missing, with the time of the check.
fn missing() -> &'static Mutex<HashMap<PathBuf, (Instant, u64)>> {
    static M: OnceLock<Mutex<HashMap<PathBuf, (Instant, u64)>>> = OnceLock::new();
    M.get_or_init(Default::default)
}

thread_local! {
    /// The disk calls (open, stat, read) of this thread (`slow` counts them).
    static DISK_CALLS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// `JA1_SLOW_READ_MS` (0 = not set).
pub fn slow_ms() -> u64 {
    static MS: OnceLock<u64> = OnceLock::new();
    *MS.get_or_init(|| std::env::var("JA1_SLOW_READ_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(0))
}

/// The disk calls of this thread so far (each one waits `slow_ms` in tests): smoke window_slow_read counts the ones
/// of a voice start (a preloaded voice = 0).
pub fn disk_calls() -> u64 {
    DISK_CALLS.with(|c| c.get())
}

/// `JA1_SLOW_READ_MS`: the wait before each disk call (a slow mount in tests).
fn slow() {
    DISK_CALLS.with(|c| c.set(c.get() + 1));
    let ms = slow_ms();
    if ms > 0 {
        std::thread::sleep(Duration::from_millis(ms));
    }
}

type Key = (PathBuf, u64, u64);
type Stamp = (u64, Option<SystemTime>);

#[derive(Default)]
struct Slot {
    have: Option<(Stamp, Arc<Vec<u8>>)>,
    /// When the stamp of `have` was last checked (Insert #15454 part 3).
    checked: Option<(Instant, u64)>,
}

fn map() -> &'static Mutex<HashMap<Key, Arc<Mutex<Slot>>>> {
    static M: OnceLock<Mutex<HashMap<Key, Arc<Mutex<Slot>>>>> = OnceLock::new();
    M.get_or_init(Default::default)
}

fn slot(key: Key) -> Arc<Mutex<Slot>> {
    map().lock().unwrap_or_else(|e| e.into_inner()).entry(key).or_default().clone()
}

/// True for a file that the port writes (never cached).
pub fn written(path: &Path) -> bool {
    let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_uppercase()).unwrap_or_default();
    if ["SAV", "DGM", "STS", "FND", "DLG", "GUN", "CFG", "LOG", "TXT", "TSV", "JSON", "PNG", "WAV", "TMP"].contains(&ext.as_str()) {
        return true;
    }
    path.components().any(|c| c.as_os_str().to_string_lossy().eq_ignore_ascii_case("saves"))
}

#[cfg(test)]
thread_local! {
    /// A test's own read log (in place of `JA1_READ_LOG`, which is shared by every test thread).
    static TEST_LOG: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Tests: this thread's reads from disk go to the log `f` (None: back to `JA1_READ_LOG`).
#[cfg(test)]
pub(crate) fn test_log(f: Option<PathBuf>) {
    TEST_LOG.with(|t| *t.borrow_mut() = f);
}

fn log_target() -> Option<std::ffi::OsString> {
    #[cfg(test)]
    if let Some(p) = TEST_LOG.with(|t| t.borrow().clone()) {
        return Some(p.into_os_string());
    }
    std::env::var_os("JA1_READ_LOG")
}

fn log(path: &Path, part: Option<(u64, u64)>) {
    let Some(f) = log_target().filter(|v| !v.is_empty()) else { return };
    let line = match part {
        Some((o, l)) => format!("{}@{}+{}\n", path.display(), o, l),
        None => format!("{}\n", path.display()),
    };
    if let Ok(mut out) = std::fs::OpenOptions::new().create(true).append(true).open(f) {
        let _ = out.write_all(line.as_bytes());
    }
}

fn stamp(path: &Path) -> io::Result<Stamp> {
    slow();
    let m = std::fs::metadata(path)?;
    Ok((m.len(), m.modified().ok()))
}

/// The whole file at `path`, from the cache when it is there and unchanged on disk. A path that is not there is
/// looked up in any letter case (Insert #14698 B4, iso::any_case).
pub fn file(path: &Path) -> io::Result<Arc<Vec<u8>>> {
    let keep = !written(path);
    let gone = missing().lock().unwrap_or_else(|e| e.into_inner()).get(path).copied();
    if keep && gone.is_some_and(|(_, e)| e == EPOCH.load(Ordering::Relaxed)) {
        return Err(io::Error::new(io::ErrorKind::NotFound, path.display().to_string()));
    }
    let r = match file_exact(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            slow();
            let p = crate::iso::any_case(path);
            if p.as_path() == path { Err(e) } else { file_exact(&p) }
        }
        r => r,
    };
    if keep {
        let mut m = missing().lock().unwrap_or_else(|e| e.into_inner());
        match &r {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                m.insert(path.to_path_buf(), now().unwrap());
            }
            _ => {
                m.remove(path);
            }
        }
    }
    r
}

fn file_exact(path: &Path) -> io::Result<Arc<Vec<u8>>> {
    if written(path) {
        log(path, None);
        slow();
        return std::fs::read(path).map(Arc::new);
    }
    let s = slot((path.to_path_buf(), 0, u64::MAX));
    let mut s = s.lock().unwrap_or_else(|e| e.into_inner());
    if let (Some((_, d)), true) = (&s.have, fresh(s.checked)) {
        return Ok(d.clone());
    }
    let st = stamp(path)?;
    if let Some((old, d)) = &s.have {
        if *old == st {
            let d = d.clone();
            s.checked = now();
            return Ok(d);
        }
    }
    log(path, None);
    slow();
    let d = Arc::new(std::fs::read(path)?);
    s.have = Some((st, d.clone()));
    s.checked = now();
    Ok(d)
}

/// `std::fs::read` through the cache (a copy of the cached bytes): for the game-data reads that want their own `Vec`.
pub fn read<P: AsRef<Path>>(path: P) -> io::Result<Vec<u8>> {
    file(path.as_ref()).map(|d| (*d).clone())
}

/// `len` bytes at `off` of the open file `f` (the CD image at `path`), from the cache when it is there.
pub fn extent(f: &mut File, path: &Path, off: u64, len: u64) -> io::Result<Arc<Vec<u8>>> {
    let s = slot((path.to_path_buf(), off, len));
    let mut s = s.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, d)) = &s.have {
        return Ok(d.clone());
    }
    log(path, Some((off, len)));
    slow();
    let mut v = vec![0u8; len as usize];
    f.seek(SeekFrom::Start(off))?;
    f.read_exact(&mut v)?;
    let d = Arc::new(v);
    s.have = Some(((len, None), d.clone()));
    Ok(d)
}

/// Insert #14598 step 4: a background thread reads the INV archives (16 MB) into the cache. Nothing waits for it: a
/// right click before it ends reads through the same cache (the slot lock makes it wait for that one file only).
pub fn preload_inv(dir: &Path) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    let mut first = false;
    ONCE.call_once(|| first = true);
    if !first {
        return;
    }
    let dir = dir.to_path_buf();
    std::thread::spawn(move || {
        for n in ["1_54", "55_81", "82_135", "EXTRA", "MONEY"] {
            let p = dir.join("INV").join(n);
            let p = if p.exists() { p } else { dir.join("INV").join(n.to_ascii_lowercase()) };
            let _ = file(&p);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tests that call `recheck` or count on its absence run one at a time.
    static RECHECK_TESTS: Mutex<()> = Mutex::new(());

    /// Insert #15454 part 3: within CHECK_EVERY a cached game file is not checked on disk (a change is not seen), and
    /// a missing path stays missing; after `recheck` both are seen.
    #[test]
    fn checks_once_per_interval() {
        crate::sidesave::run_alone("datacache::tests::checks_once_per_interval", interval_case);
    }

    fn interval_case() {
        let dir = std::env::temp_dir().join(format!("ja1_dcache_chk_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("DATA");
        std::fs::write(&p, b"old").unwrap();
        assert_eq!(&file(&p).unwrap()[..], b"old");
        std::fs::write(&p, b"newer").unwrap();
        assert_eq!(&file(&p).unwrap()[..], b"old", "no disk check within CHECK_EVERY");
        let gone = dir.join("LATER");
        assert_eq!(file(&gone).unwrap_err().kind(), io::ErrorKind::NotFound);
        std::fs::write(&gone, b"here").unwrap();
        assert!(file(&gone).is_err(), "a missing path is not looked up again");
        recheck();
        assert_eq!(&file(&p).unwrap()[..], b"newer");
        assert_eq!(&file(&gone).unwrap()[..], b"here");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Smoke window_slow_read's count: a first read of a file makes disk calls on this thread, a cached read none.
    #[test]
    fn disk_calls_count_this_thread() {
        let _g = RECHECK_TESTS.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("ja1_dcache_calls_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("VOICE");
        std::fs::write(&p, b"pcm").unwrap();
        let n0 = disk_calls();
        assert_eq!(&file(&p).unwrap()[..], b"pcm");
        let n1 = disk_calls();
        assert!(n1 >= n0 + 2, "stat + read: {n0} -> {n1}");
        // (Other tests call `recheck` without the lock: then the cached read stats once, but never reads again.)
        assert_eq!(&file(&p).unwrap()[..], b"pcm");
        let n2 = disk_calls();
        assert!(n2 - n1 < n1 - n0, "the cached read makes fewer disk calls: {n0} -> {n1} -> {n2}");
        let q = dir.join("OTHER");
        std::fs::write(&q, b"pcm").unwrap();
        let other = std::thread::spawn(move || { let _ = file(&q); disk_calls() }).join().unwrap();
        assert!(other >= 2 && disk_calls() == n2, "another thread's count is its own: {other}, {n2}");
        std::fs::remove_dir_all(std::env::temp_dir().join(format!("ja1_dcache_calls_{}", std::process::id()))).ok();
    }

    /// A save written and read again gives the new bytes; a game file changed on disk is read again.
    #[test]
    fn written_files_give_new_bytes() {
        let _g = RECHECK_TESTS.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("ja1_dcache_{}", std::process::id()));
        std::fs::create_dir_all(dir.join("saves")).unwrap();
        for p in [dir.join("saves").join("GAME1"), dir.join("DAY.SAV"), dir.join("ja1.cfg"), dir.join("DATA")] {
            std::fs::write(&p, b"old").unwrap();
            assert_eq!(&file(&p).unwrap()[..], b"old");
            std::fs::write(&p, b"newer").unwrap();
            recheck();
            assert_eq!(&file(&p).unwrap()[..], b"newer", "{}", p.display());
        }
        assert!(written(&dir.join("saves").join("GAME1")));
        assert!(written(&dir.join("QUICK.SAV")));
        assert!(written(&dir.join("G").join("GAME3.FND")) && written(&dir.join("quick.fnd")) && written(&dir.join("G").join("DAY.DLG")) && written(&dir.join("G").join("game0.gun")), "#93: the side files");
        assert!(!written(&dir.join("INV").join("1_54")));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The second read of an unchanged game file shares the first read's bytes.
    #[test]
    fn second_read_shares() {
        let p = std::env::temp_dir().join(format!("ja1_dcache_share_{}", std::process::id()));
        std::fs::write(&p, b"abc").unwrap();
        let a = file(&p).unwrap();
        let b = file(&p).unwrap();
        assert!(Arc::ptr_eq(&a, &b));
        std::fs::remove_file(&p).ok();
    }

    /// `read` gives the file's bytes; `extent` gives `len` bytes at `off` and keeps them for the next call.
    #[test]
    fn read_and_extent_bytes() {
        let p = std::env::temp_dir().join(format!("ja1_dcache_ext_{}", std::process::id()));
        std::fs::write(&p, b"0123456789").unwrap();
        assert_eq!(read(&p).unwrap(), b"0123456789");
        let mut f = File::open(&p).unwrap();
        let a = extent(&mut f, &p, 3, 4).unwrap();
        assert_eq!(&a[..], b"3456");
        let b = extent(&mut f, &p, 3, 4).unwrap();
        assert!(Arc::ptr_eq(&a, &b));
        assert_eq!(&extent(&mut f, &p, 0, 2).unwrap()[..], b"01");
        std::fs::remove_file(&p).ok();
    }

    /// The read log (`JA1_READ_LOG`) gets one line per read from disk: none for a read from the cache.
    #[test]
    fn read_log_lines() {
        let id = std::process::id();
        let lf = std::env::temp_dir().join(format!("ja1_dcache_log_{id}.log"));
        let p = std::env::temp_dir().join(format!("ja1_dcache_logged_{id}"));
        std::fs::write(&p, b"xyz").unwrap();
        TEST_LOG.with(|t| *t.borrow_mut() = Some(lf.clone()));
        file(&p).unwrap();
        file(&p).unwrap();
        let mut f = File::open(&p).unwrap();
        extent(&mut f, &p, 1, 2).unwrap();
        extent(&mut f, &p, 1, 2).unwrap();
        TEST_LOG.with(|t| *t.borrow_mut() = None);
        let log = std::fs::read_to_string(&lf).unwrap_or_default();
        let name = p.display().to_string();
        assert_eq!(log.lines().filter(|l| *l == name).count(), 1, "{log}");
        assert_eq!(log.lines().filter(|l| *l == format!("{name}@1+2")).count(), 1, "{log}");
        std::fs::remove_file(&p).ok();
        std::fs::remove_file(&lf).ok();
    }

    /// `preload_inv` fills the cache with the INV archives in the background (lower-case names too).
    #[test]
    fn preload_fills_cache() {
        let dir = std::env::temp_dir().join(format!("ja1_dcache_inv_{}", std::process::id()));
        std::fs::create_dir_all(dir.join("INV")).unwrap();
        std::fs::write(dir.join("INV").join("1_54"), b"inv").unwrap();
        std::fs::write(dir.join("INV").join("extra"), b"ext").unwrap();
        preload_inv(&dir);
        let filled = |p: PathBuf| {
            map().lock().unwrap().get(&(p, 0, u64::MAX)).is_some_and(|s| s.lock().unwrap().have.is_some())
        };
        let t0 = std::time::Instant::now();
        while !(filled(dir.join("INV").join("1_54")) && filled(dir.join("INV").join("extra"))) {
            assert!(t0.elapsed().as_secs() < 10, "INV archives not preloaded");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        std::fs::remove_dir_all(&dir).ok();
    }
}
