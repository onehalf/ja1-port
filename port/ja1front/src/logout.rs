//! The log writer (2026-12-27: the hits and the edge scroll stuttered). Every stderr line and every events.log line
//! goes into one queue, and a thread of its own writes them. Over a slow mount (sshfs) each write can wait for the
//! network; in the main thread the pellets of one shot then landed one after another and a scroll step came late.
//!
//! The lines keep their order, and lines that wait together go out in one write. [`flush`] waits until all is out: at the
//! program end ([`exit`]; `atexit` is the net under it), before a panic record, before the setup starts the game, and before a read of events.log.
//! Only the program starts the thread ([`start`]); in the library (validate/diff reads stderr right after a call) each
//! line goes out at once.
//! A signal crash (crashlog.rs) does not wait: its record has the last lines from the ring.
use std::collections::VecDeque;
use std::fs::File;
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Once};
use std::time::Duration;

/// An open log file; after its first failed write it takes no more lines.
pub struct LogFile {
    file: File,
    name: String,
    failed: AtomicBool,
}

impl LogFile {
    pub fn new(file: File, name: String) -> Arc<LogFile> {
        Arc::new(LogFile { file, name, failed: AtomicBool::new(false) })
    }
    /// One line; the newline comes here.
    pub fn line(self: &Arc<Self>, s: &str) {
        if !self.failed.load(Ordering::Relaxed) {
            put(Some(self.clone()), format!("{s}\n").into_bytes());
        }
    }
}

/// Where the bytes go: a file, or stderr (None).
type Target = Option<Arc<LogFile>>;

struct Queue {
    parts: VecDeque<(Target, Vec<u8>)>,
    /// The thread writes a part now.
    busy: bool,
    /// The thread runs. Without it (the library, or it cannot start) each part goes out at once in the caller's thread.
    runs: bool,
}

static QUEUE: Mutex<Queue> = Mutex::new(Queue { parts: VecDeque::new(), busy: false, runs: false });
static MORE: Condvar = Condvar::new();
static EMPTY: Condvar = Condvar::new();
static START: Once = Once::new();

/// A mount that is gone must not hold the program at its end.
const FLUSH_MAX: Duration = Duration::from_secs(5);

fn queue() -> MutexGuard<'static, Queue> {
    QUEUE.lock().unwrap_or_else(|e| e.into_inner())
}

fn same(a: &Target, b: &Target) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        _ => false,
    }
}

/// Text for stderr.
pub fn err(text: String) {
    put(None, text.into_bytes());
}

/// The program's start (main.rs): from here on the thread writes.
pub fn start() {
    START.call_once(|| {
        let ok = std::thread::Builder::new().name("log".into()).spawn(work).is_ok();
        queue().runs = ok;
        if ok {
            extern "C" {
                fn atexit(f: extern "C" fn()) -> i32;
            }
            extern "C" fn at_end() {
                flush();
            }
            // SAFETY: the C library's atexit; `at_end` only waits for the queue, with a time limit.
            unsafe { atexit(at_end) };
        }
    });
}

fn put(to: Target, bytes: Vec<u8>) {
    let mut q = queue();
    if !q.runs {
        drop(q);
        return write(&to, &bytes);
    }
    match q.parts.back_mut() {
        Some((t, b)) if same(t, &to) => b.extend_from_slice(&bytes),
        _ => q.parts.push_back((to, bytes)),
    }
    MORE.notify_one();
}

fn work() {
    let mut q = queue();
    loop {
        let Some((to, bytes)) = q.parts.pop_front() else {
            EMPTY.notify_all();
            q = MORE.wait(q).unwrap_or_else(|e| e.into_inner());
            continue;
        };
        q.busy = true;
        drop(q);
        write(&to, &bytes);
        q = queue();
        q.busy = false;
    }
}

/// A stderr that nobody reads is no error (crashlog.rs `log_line`); a file error gives one stderr line.
fn write(to: &Target, bytes: &[u8]) {
    let Some(f) = to else {
        let _ = std::io::stderr().lock().write_all(bytes);
        return;
    };
    if f.failed.load(Ordering::Relaxed) {
        return;
    }
    if let Err(e) = (&f.file).write_all(bytes) {
        f.failed.store(true, Ordering::Relaxed);
        crate::elog!("record: {}: {}", f.name, e);
    }
}

/// Waits until every line is out (at most `FLUSH_MAX`).
pub fn flush() {
    let q = queue();
    if q.runs {
        drop(EMPTY.wait_timeout_while(q, FLUSH_MAX, |q| q.busy || !q.parts.is_empty()));
    }
}

/// The program's end from any place: the lines that wait go out first. On Windows `std::process::exit` is `ExitProcess`:
/// it stops the log thread and no `atexit` call helps (#149). Use this in place of `std::process::exit`.
pub fn exit(code: i32) -> ! {
    flush();
    std::process::exit(code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// The lines of two files keep their order, `line` does not wait for the disk, and `flush` waits for all of them.
    #[test]
    fn lines_keep_their_order() {
        start();
        let d = std::env::temp_dir().join(format!("ja1logout_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let open = |n: &str| LogFile::new(File::create(d.join(n)).unwrap(), n.into());
        let (a, b) = (open("a"), open("b"));
        for k in 0..500 {
            a.line(&format!("a {k}"));
            if k % 3 == 0 {
                b.line(&format!("b {k}"));
            }
        }
        flush();
        let want = |n: &str, step: usize| (0..500).step_by(step).map(|k| format!("{n} {k}\n")).collect::<String>();
        assert_eq!(std::fs::read_to_string(d.join("a")).unwrap(), want("a", 1));
        assert_eq!(std::fs::read_to_string(d.join("b")).unwrap(), want("b", 3));
        std::fs::remove_dir_all(&d).unwrap();
    }

    /// A file that takes no bytes (open for reading only) fails once; the next lines are left out and nothing hangs.
    #[test]
    fn a_failed_file_takes_no_more() {
        start();
        let p = std::env::temp_dir().join(format!("ja1logout_ro_{}", std::process::id()));
        std::fs::write(&p, "old").unwrap();
        let f = LogFile::new(File::open(&p).unwrap(), "read only".into());
        f.line("one");
        flush();
        assert!(f.failed.load(Ordering::Relaxed));
        f.line("two");
        flush();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "old");
        std::fs::remove_file(&p).unwrap();
    }

    /// Insert #17281 part 5: without the thread a line is in the file at once; with it, the program's end waits for all.
    #[test]
    fn no_line_is_lost_at_the_end() {
        const KEY: &str = "JA1_LOGOUT_END";
        if let Ok(d) = std::env::var(KEY) {
            let open = |n: &str| LogFile::new(File::create(Path::new(&d).join(n)).unwrap(), n.into());
            let (a, b) = (open("a"), open("b"));
            a.line("now");
            assert_eq!(std::fs::read_to_string(Path::new(&d).join("a")).unwrap(), "now\n");
            start();
            (0..100_000).for_each(|_| [&a, &b].iter().for_each(|f| f.line("x"))); // two files in turn: one write per line
            if std::env::var("JA1_LOGOUT_OWN").is_ok() {
                exit(0);
            }
            std::process::exit(0);
        }
        for own in [true, false] {
            if !own && cfg!(windows) {
                continue; // ExitProcess: only `exit` keeps the lines
            }
            end_keeps_all(KEY, own);
        }
    }

    fn end_keeps_all(key: &str, own: bool) {
        let d = std::env::temp_dir().join(format!("ja1logout_end_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let mut c = std::process::Command::new(std::env::current_exe().unwrap());
        c.args(["logout::tests::no_line_is_lost_at_the_end", "--exact", "--nocapture"]).env(key, &d);
        if own {
            c.env("JA1_LOGOUT_OWN", "1");
        }
        let o = c.output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        let len = |n: &str| std::fs::read(d.join(n)).unwrap().len();
        assert_eq!((len("a"), len("b")), (200_004, 200_000));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
