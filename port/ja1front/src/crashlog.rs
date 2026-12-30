//! Insert #15893 + #15894 (sticky #1): the crash record. One record writer for every platform; each OS adds only a
//! thin catch layer (unix: sigaction on an alternate stack, Windows: SetUnhandledExceptionFilter) that fills a
//! [`Fault`] and calls [`fault_record`]. The panic hook calls [`panic_record`]. The record goes to `crash.txt` beside
//! ja1.cfg (append; above 256 KiB the file moves to `crash.old.txt` first).
//!
//! The signal path is async-signal-safe: no allocation, no lock. Everything it needs (paths, the exe identity, the
//! load base) is made at [`install`], and the last log lines live in a static ring that [`log_line`] (the `elog!`
//! macro) fills. In play the only cost is the ring copy per log line.

use std::fmt::Write as _;
use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering};
use std::sync::OnceLock;

/// The ring: the last `RING_N` log lines, each cut to `RING_W` bytes.
pub const RING_N: usize = 32;
pub const RING_W: usize = 160;
/// Above this size the next record first moves `crash.txt` to `crash.old.txt`.
pub const MAX_FILE: u64 = 256 * 1024;

struct Ring {
    text: [[AtomicU8; RING_W]; RING_N],
    len: [AtomicUsize; RING_N],
    next: AtomicUsize,
}

impl Ring {
    const fn new() -> Self {
        Ring {
            text: [const { [const { AtomicU8::new(0) }; RING_W] }; RING_N],
            len: [const { AtomicUsize::new(0) }; RING_N],
            next: AtomicUsize::new(0),
        }
    }
}

static RING: Ring = Ring::new();

/// One log line: a copy into the ring, then stderr (`elog!`). A stderr that nobody reads is no error: the std macro
/// panics there, and the game must run on (Insert #16326 part 3).
pub fn log_line(s: &str) {
    ring_push(s);
    err_text(format_args!("{}\n", s));
}

/// The text on stdout / stderr; a failed write is ignored (the `println!` family of this crate, lib.rs). The stderr text
/// goes out in a thread of its own (logout.rs).
pub fn out_text(a: std::fmt::Arguments) {
    use std::io::Write;
    let _ = std::io::stdout().lock().write_fmt(a);
}

pub fn err_text(a: std::fmt::Arguments) {
    crate::logout::err(a.to_string());
}

/// Hands `rec` to `put` until all bytes are out (`put` returns how many it took). False: `put` took none.
fn put_all(mut rec: &[u8], mut put: impl FnMut(&[u8]) -> usize) -> bool {
    while !rec.is_empty() {
        let n = put(rec).min(rec.len());
        if n == 0 {
            return false;
        }
        rec = &rec[n..];
    }
    true
}

/// Copies each line of `s` into the ring (longer lines are cut in the ring only).
pub fn ring_push(s: &str) {
    push_into(&RING, s)
}

fn push_into(ring: &Ring, s: &str) {
    for line in s.split('\n') {
        let i = ring.next.fetch_add(1, Ordering::Relaxed) % RING_N;
        let b = line.as_bytes();
        let n = b.len().min(RING_W);
        ring.len[i].store(0, Ordering::Relaxed);
        for (dst, &src) in ring.text[i][..n].iter().zip(&b[..n]) {
            dst.store(src, Ordering::Relaxed);
        }
        ring.len[i].store(n, Ordering::Release);
    }
}

/// The ring's lines, oldest first, into `out` (two spaces in front of each).
fn ring_write(ring: &Ring, out: &mut Buf) {
    let next = ring.next.load(Ordering::Relaxed);
    let first = next.saturating_sub(RING_N);
    let mut tmp = [0u8; RING_W];
    for k in first..next {
        let i = k % RING_N;
        let n = ring.len[i].load(Ordering::Acquire).min(RING_W);
        for (dst, src) in tmp[..n].iter_mut().zip(&ring.text[i][..n]) {
            *dst = src.load(Ordering::Relaxed);
        }
        out.bytes(b"  ");
        out.bytes(&tmp[..n]);
        out.bytes(b"\n");
    }
}

/// A fixed text buffer: `write!` into it never allocates; text past its end is dropped.
pub struct Buf<'a> {
    b: &'a mut [u8],
    n: usize,
}

impl<'a> Buf<'a> {
    pub fn new(b: &'a mut [u8]) -> Self {
        Buf { b, n: 0 }
    }
    fn bytes(&mut self, s: &[u8]) {
        let k = s.len().min(self.b.len() - self.n);
        self.b[self.n..self.n + k].copy_from_slice(&s[..k]);
        self.n += k;
    }
    pub fn done(&self) -> &[u8] {
        &self.b[..self.n]
    }
}

impl std::fmt::Write for Buf<'_> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.bytes(s.as_bytes());
        Ok(())
    }
}

/// The identity of the program file: a different file under the same name (a refresh while the game ran) differs.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Ident {
    pub ino: u64,
    pub size: u64,
    pub mtime: i64,
}

/// What the catch layer found.
#[derive(Clone, Copy, Debug)]
pub struct Fault {
    /// SIGSEGV, EXCEPTION_ACCESS_VIOLATION, ...
    pub kind: &'static str,
    /// The signal number (unix) or the exception code (Windows).
    pub num: u32,
    /// si_code (unix); 0 on Windows.
    pub code: i32,
    /// The fault address (None: a sent signal such as abort's, whose si_addr means nothing).
    pub addr: Option<usize>,
    pub ip: Option<usize>,
}

/// What [`install`] makes once.
struct Setup {
    crash: sys::CPath,
    old: sys::CPath,
    exe: sys::CPath,
    exe_shown: String,
    start: Option<Ident>,
    base: Option<usize>,
    t0: std::time::Instant,
}

static SETUP: OnceLock<Setup> = OnceLock::new();

/// The record text up to the log lines. `now` = the exe identity at the crash, `unix_s` = the wall clock.
#[allow(clippy::too_many_arguments)]
fn render_head(ring: &Ring, out: &mut Buf, kind: &str, num_line: &str, addr: Option<usize>, ip: Option<usize>, base: Option<usize>,
               exe: &str, start: Option<Ident>, now: Option<Ident>, unix_s: u64, up_s: u64) {
    let _ = writeln!(out, "=== ja1-port {} (commit {}) crashed ===", env!("CARGO_PKG_VERSION"), crate::record::COMMIT);
    let (y, mo, d) = civil(unix_s / 86400);
    let t = unix_s % 86400;
    let _ = writeln!(out, "time: {:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC, {} s after start", y, mo, d, t / 3600,
                     t / 60 % 60, t % 60, up_s);
    let _ = if num_line.is_empty() { writeln!(out, "kind: {}", kind) } else { writeln!(out, "kind: {} {}", kind, num_line) };
    if let Some(a) = addr {
        let _ = writeln!(out, "fault address: {:#x}", a);
    }
    match (ip, base) {
        (Some(i), Some(b)) => {
            let _ = writeln!(out, "ip: {:#x}, base {:#x}, ip - base {:#x}", i, b, i.wrapping_sub(b));
        }
        (Some(i), None) => {
            let _ = writeln!(out, "ip: {:#x}, base ?", i);
        }
        (None, _) if addr.is_some() => {
            let _ = writeln!(out, "ip: ?");
        }
        _ => {}
    }
    let _ = writeln!(out, "exe: {}", exe);
    let id = |out: &mut Buf, w: &str, x: Option<Ident>| {
        let _ = match x {
            Some(x) => writeln!(out, "exe {}: inode {} size {} mtime {}", w, x.ino, x.size, x.mtime),
            None => writeln!(out, "exe {}: ?", w),
        };
    };
    id(out, "at start", start);
    id(out, "now", now);
    if start.is_some() && start != now {
        let _ = writeln!(out, "binary CHANGED while the game ran");
    }
    let _ = writeln!(out, "last log lines (oldest first):");
    ring_write(ring, out);
}

/// Days since 1970-01-01 -> (year, month, day) (H. Hinnant's civil_from_days).
fn civil(days: u64) -> (i64, u32, u32) {
    let z = days as i64 + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + if m <= 2 { 1 } else { 0 }, m, d)
}

fn clock(s: &Setup) -> (u64, u64) {
    let unix_s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    (unix_s, s.t0.elapsed().as_secs())
}

/// Appends `rec` to crash.txt (moves a file above [`MAX_FILE`] to crash.old.txt first). False: not all of it is in
/// the file. Async-signal-safe.
fn append(s: &Setup, rec: &[u8]) -> bool {
    if sys::stat(&s.crash).is_some_and(|i| i.size > MAX_FILE) {
        sys::rename(&s.crash, &s.old);
    }
    sys::append(&s.crash, rec)
}

/// The signal / exception path: one record from the static state. Async-signal-safe.
pub fn fault_record(f: &Fault) {
    let Some(s) = SETUP.get() else { return };
    let mut mem = [0u8; 12288];
    let mut out = Buf::new(&mut mem);
    let mut nl = [0u8; 64];
    let mut nb = Buf::new(&mut nl);
    if cfg!(windows) {
        let _ = write!(nb, "(code {:#x})", f.num);
    } else {
        let _ = write!(nb, "(signal {}, code {})", f.num, f.code);
    }
    let (unix_s, up_s) = clock(s);
    let nlen = nb.n;
    let num_line = std::str::from_utf8(&nl[..nlen]).unwrap_or("");
    render_head(&RING, &mut out, f.kind, num_line, f.addr, f.ip, s.base, &s.exe_shown, s.start, sys::stat(&s.exe),
                unix_s, up_s);
    let _ = writeln!(out, "=== end ===");
    let n = out.n;
    append(s, &mem[..n]);
}

/// The panic hook's record: the same head, then the message with its place and the backtrace. Returns the path
/// (None: the record is not in the file, so nothing may name it).
pub fn panic_record(msg: &str, backtrace: &str) -> Option<std::path::PathBuf> {
    crate::logout::flush();
    let s = SETUP.get()?;
    let mut mem = vec![0u8; 12288];
    let mut out = Buf::new(&mut mem);
    let (unix_s, up_s) = clock(s);
    render_head(&RING, &mut out, "panic", "", None, None, None, &s.exe_shown, s.start, sys::stat(&s.exe), unix_s, up_s);
    let mut rec = out.done().to_vec();
    rec.extend_from_slice(format!("message:\n{}\n\nbacktrace:\n{}\n=== end ===\n", msg, backtrace).as_bytes());
    append(s, &rec).then(|| sys::shown(&s.crash).into())
}

/// The text of the crash box. It names the record file only when the record is in it.
pub fn box_text(rec: Option<&std::path::Path>) -> String {
    match rec {
        Some(p) => format!("The game crashed. Details are in {}.", p.display()),
        None => "The game crashed.".into(),
    }
}

/// #125 item 11: whether the panic hook shows the crash box. Only a panic on the main thread ("main") ends the game;
/// a background thread (the data cache and speech preloads) dies alone and the game goes on, so a box that says "The
/// game crashed" would be false (its record still goes to crash.txt). JA1_CRASH_BOX=0 (the tests) = no box.
pub fn box_due(window_open: bool, crash_box: Option<&str>, thread: Option<&str>) -> bool {
    window_open && crash_box != Some("0") && thread == Some("main")
}

/// Program start: the record path (`crash` = crash.txt beside ja1.cfg), the exe identity and the load base, then the
/// catch layer. A dry run writes one record to the null device so that the writer's pages are mapped.
pub fn install(crash: &std::path::Path) {
    let crash = &std::path::absolute(crash).unwrap_or_else(|_| crash.to_path_buf()); // a later cwd change keeps it
    let exe = std::env::current_exe().ok().and_then(|p| std::fs::canonicalize(&p).ok().or(Some(p)));
    let exe_shown = exe.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "?".into());
    let exe_c = sys::cpath(exe.as_deref().unwrap_or(std::path::Path::new("")));
    let start = sys::stat(&exe_c);
    let old = crash.with_file_name("crash.old.txt");
    let s = Setup { crash: sys::cpath(crash), old: sys::cpath(&old), exe: exe_c, exe_shown, start, base: sys::base(),
                    t0: std::time::Instant::now() };
    // The dry run: the same writer into the null device.
    let dry = Setup { crash: sys::cpath(std::path::Path::new(sys::NULL_DEV)), old: sys::cpath(std::path::Path::new("")),
                      exe: s.exe.clone(), exe_shown: String::new(), start, base: s.base, t0: s.t0 };
    let mut mem = [0u8; 256];
    let mut out = Buf::new(&mut mem);
    render_head(&RING, &mut out, "dry", "", Some(0), Some(0), dry.base, "", start, sys::stat(&dry.exe), 0, 0);
    let n = out.n;
    sys::append(&dry.crash, &mem[..n]);
    if SETUP.set(s).is_ok() {
        sys::catch();
    }
}

/// `JA1_CRASH_TEST=segv|ill|abort|panic` (tests only): crash here. Called after the game window opens (not the
/// setup window: its game child crashes) and in --script.
pub fn test_point() {
    let Ok(k) = std::env::var("JA1_CRASH_TEST") else { return };
    log_line(&format!("crash test {}", k));
    crate::logout::flush();
    // JA1_CRASH_WAIT=FILE: wait (at most 30 s) until FILE exists, so a test can replace the program file first.
    if let Some(w) = std::env::var_os("JA1_CRASH_WAIT") {
        let w = std::path::PathBuf::from(w);
        let t = std::time::Instant::now();
        while !w.exists() && t.elapsed().as_secs() < 30 {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
    match k.as_str() {
        "segv" => unsafe { std::ptr::write_volatile(std::hint::black_box(16usize) as *mut u8, 1) },
        "ill" => sys::illegal(),
        "abort" => std::process::abort(),
        "panic" => panic!("JA1_CRASH_TEST planted panic"),
        _ => {}
    }
}

/// The setup parent: the game's end as a log line and the setup's own exit code (a signal N = 128 + N, as a shell
/// shows it, so the launcher's crash note names the real signal).
pub fn child_end(st: &std::process::ExitStatus) -> i32 {
    if let Some(c) = st.code() {
        if c != 0 {
            log_line(&format!("setup: game exit code {}", c));
        }
        return c;
    }
    match sys::exit_signal(st) {
        Some(n) => {
            log_line(&format!("setup: game killed by signal {} ({})", n, sys::sig_name(n)));
            128 + n
        }
        None => {
            log_line("setup: game ended with no exit code");
            1
        }
    }
}

#[cfg(unix)]
mod sys {
    //! unix catch layer: Linux (x86_64, aarch64) and macOS (x86_64, aarch64). Hand-declared calls, no libc crate.
    use super::{Fault, Ident};
    use std::ffi::{c_char, c_int, c_void};

    pub type CPath = Vec<u8>;
    pub const NULL_DEV: &str = "/dev/null";

    pub fn cpath(p: &std::path::Path) -> CPath {
        let mut v = p.to_string_lossy().into_owned().into_bytes();
        v.push(0);
        v
    }

    pub fn shown(p: &CPath) -> String {
        String::from_utf8_lossy(&p[..p.len().saturating_sub(1)]).into_owned()
    }

    #[cfg(target_os = "macos")]
    pub(super) mod k {
        pub const O_WRONLY: i32 = 1;
        pub const O_CREAT: i32 = 0x200;
        pub const O_APPEND: i32 = 0x8;
        pub const SA_ONSTACK: i32 = 0x1;
        pub const SA_RESETHAND: i32 = 0x4;
        pub const SA_SIGINFO: i32 = 0x40;
        pub const SIGBUS: i32 = 10;
        pub const SI_ADDR: usize = 24;
        pub const ST_INO: usize = 8;
        pub const ST_MTIME: usize = 48;
        pub const ST_SIZE: usize = 96;
        #[repr(C)]
        pub struct StackT {
            pub sp: *mut u8,
            pub size: usize,
            pub flags: i32,
        }
        #[repr(C)]
        pub struct SigAction {
            pub handler: usize,
            pub mask: u32,
            pub flags: i32,
        }
    }

    #[cfg(not(target_os = "macos"))]
    pub(super) mod k {
        pub const O_WRONLY: i32 = 1;
        pub const O_CREAT: i32 = 0o100;
        pub const O_APPEND: i32 = 0o2000;
        pub const SA_ONSTACK: i32 = 0x0800_0000;
        pub const SA_RESETHAND: i32 = 0x8000_0000u32 as i32;
        pub const SA_SIGINFO: i32 = 4;
        pub const SIGBUS: i32 = 7;
        pub const SI_ADDR: usize = 16;
        // struct stat: the same places on x86_64 and the generic (aarch64) layout.
        pub const ST_INO: usize = 8;
        pub const ST_SIZE: usize = 48;
        pub const ST_MTIME: usize = 88;
        #[repr(C)]
        pub struct StackT {
            pub sp: *mut u8,
            pub flags: i32,
            pub size: usize,
        }
        #[repr(C)]
        pub struct SigAction {
            pub handler: usize,
            pub mask: [u64; 16],
            pub flags: i32,
            pub restorer: usize,
        }
    }

    const SIGILL: c_int = 4;
    const SIGABRT: c_int = 6;
    const SIGFPE: c_int = 8;
    const SIGSEGV: c_int = 11;

    extern "C" {
        fn open(path: *const c_char, flags: c_int, ...) -> c_int;
        fn write(fd: c_int, buf: *const c_void, n: usize) -> isize;
        fn close(fd: c_int) -> c_int;
        #[cfg_attr(all(target_os = "macos", target_arch = "x86_64"), link_name = "stat$INODE64")]
        #[cfg_attr(not(all(target_os = "macos", target_arch = "x86_64")), link_name = "stat")]
        fn c_stat(path: *const c_char, buf: *mut u8) -> c_int;
        #[link_name = "rename"]
        fn c_rename(a: *const c_char, b: *const c_char) -> c_int;
        fn sigaltstack(ss: *const k::StackT, old: *mut k::StackT) -> c_int;
        fn sigaction(sig: c_int, act: *const k::SigAction, old: *mut k::SigAction) -> c_int;
        fn raise(sig: c_int) -> c_int;
    }

    pub fn stat_raw(p: &CPath) -> Option<Ident> {
        let mut b = [0u64; 32]; // 256 bytes, 8-aligned: larger than every struct stat here
        if unsafe { c_stat(p.as_ptr() as *const c_char, b.as_mut_ptr() as *mut u8) } != 0 {
            return None;
        }
        let rd = |off: usize| b[off / 8];
        Some(Ident { ino: rd(k::ST_INO), size: rd(k::ST_SIZE), mtime: rd(k::ST_MTIME) as i64 })
    }

    pub fn stat(p: &CPath) -> Option<Ident> {
        if p.len() <= 1 {
            return None;
        }
        stat_raw(p)
    }

    pub fn rename(a: &CPath, b: &CPath) {
        unsafe { c_rename(a.as_ptr() as *const c_char, b.as_ptr() as *const c_char) };
    }

    pub fn append(p: &CPath, rec: &[u8]) -> bool {
        unsafe {
            let fd = open(p.as_ptr() as *const c_char, k::O_WRONLY | k::O_CREAT | k::O_APPEND, 0o644 as c_int);
            if fd < 0 {
                return false;
            }
            let ok = super::put_all(rec, |d| write(fd, d.as_ptr() as *const c_void, d.len()).max(0) as usize);
            close(fd);
            ok
        }
    }

    #[cfg(target_os = "linux")]
    pub fn base() -> Option<usize> {
        #[repr(C)]
        struct PhdrInfo {
            addr: usize,
        }
        extern "C" {
            fn dl_iterate_phdr(cb: extern "C" fn(*mut PhdrInfo, usize, *mut c_void) -> c_int, data: *mut c_void) -> c_int;
        }
        extern "C" fn first(info: *mut PhdrInfo, _size: usize, data: *mut c_void) -> c_int {
            unsafe { *(data as *mut usize) = (*info).addr };
            1 // the first entry is the program itself
        }
        let mut b: usize = 0;
        unsafe { dl_iterate_phdr(first, &mut b as *mut usize as *mut c_void) };
        Some(b)
    }

    #[cfg(target_os = "macos")]
    pub fn base() -> Option<usize> {
        extern "C" {
            fn _dyld_get_image_header(i: u32) -> *const c_void;
        }
        Some(unsafe { _dyld_get_image_header(0) } as usize)
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    pub fn base() -> Option<usize> {
        None
    }

    /// The fault ip from the ucontext (None = a target without a known layout).
    fn ip(uc: *const u8) -> Option<usize> {
        if uc.is_null() {
            return None;
        }
        unsafe {
            #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
            return Some(*(uc.add(40 + 16 * 8) as *const usize)); // uc_mcontext.gregs[REG_RIP]
            #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
            return Some(*(uc.add(176 + 264) as *const usize)); // uc_mcontext.pc
            #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
            return Some(*((*(uc.add(48) as *const *const u8)).add(16 + 16 * 8) as *const usize)); // __ss.__rip
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            return Some(*((*(uc.add(48) as *const *const u8)).add(16 + 32 * 8) as *const usize)); // __ss.__pc
            #[allow(unreachable_code)]
            None
        }
    }

    pub fn sig_name(n: i32) -> &'static str {
        match n {
            SIGSEGV => "SIGSEGV",
            SIGILL => "SIGILL",
            SIGFPE => "SIGFPE",
            SIGABRT => "SIGABRT",
            n if n == k::SIGBUS => "SIGBUS",
            1 => "SIGHUP",
            2 => "SIGINT",
            9 => "SIGKILL",
            15 => "SIGTERM",
            _ => "signal",
        }
    }

    extern "C" fn handler(sig: c_int, info: *mut u8, uc: *mut c_void) {
        let (code, addr) = if info.is_null() {
            (0, 0)
        } else {
            unsafe { (*(info.add(8) as *const i32), *(info.add(k::SI_ADDR) as *const usize)) }
        };
        // si_code > 0 = the kernel found a fault (si_addr is its address); <= 0 = a sent signal (raise, kill, abort).
        let addr = if code > 0 { Some(addr) } else { None };
        let f = Fault { kind: sig_name(sig), num: sig as u32, code, addr, ip: ip(uc as *const u8) };
        super::fault_record(&f);
        // SA_RESETHAND set the default action back: the signal ends the program as before (kernel line, status).
        unsafe { raise(sig) };
    }

    pub fn catch() {
        const ALT: usize = 64 * 1024;
        let stack: &'static mut [u8] = Box::leak(vec![0u8; ALT].into_boxed_slice());
        unsafe {
            #[cfg(target_os = "macos")]
            let ss = k::StackT { sp: stack.as_mut_ptr(), size: ALT, flags: 0 };
            #[cfg(not(target_os = "macos"))]
            let ss = k::StackT { sp: stack.as_mut_ptr(), flags: 0, size: ALT };
            sigaltstack(&ss, std::ptr::null_mut());
            for sig in [SIGSEGV, k::SIGBUS, SIGILL, SIGFPE, SIGABRT] {
                let mut act: k::SigAction = std::mem::zeroed();
                act.handler = handler as extern "C" fn(c_int, *mut u8, *mut c_void) as usize;
                act.flags = k::SA_ONSTACK | k::SA_SIGINFO | k::SA_RESETHAND;
                sigaction(sig, &act, std::ptr::null_mut());
            }
        }
    }

    pub fn illegal() {
        #[cfg(any(target_arch = "x86_64", target_arch = "x86"))]
        unsafe {
            std::arch::asm!("ud2")
        };
        #[cfg(target_arch = "aarch64")]
        unsafe {
            std::arch::asm!("udf #0")
        };
        unsafe { raise(SIGILL) };
    }

    pub fn exit_signal(st: &std::process::ExitStatus) -> Option<i32> {
        use std::os::unix::process::ExitStatusExt;
        st.signal()
    }
}

#[cfg(windows)]
mod sys {
    //! Windows catch layer: SetUnhandledExceptionFilter. The same record; ino = 0 (no inode), mtime = FILETIME.
    use super::{Fault, Ident};

    pub type CPath = Vec<u16>;
    pub const NULL_DEV: &str = "NUL";

    pub fn cpath(p: &std::path::Path) -> CPath {
        let mut v: Vec<u16> = p.to_string_lossy().encode_utf16().collect();
        v.push(0);
        v
    }

    pub fn shown(p: &CPath) -> String {
        String::from_utf16_lossy(&p[..p.len().saturating_sub(1)])
    }

    #[repr(C)]
    struct Wfad {
        attrs: u32,
        ctime: [u32; 2],
        atime: [u32; 2],
        mtime: [u32; 2],
        size_hi: u32,
        size_lo: u32,
    }

    #[repr(C)]
    struct ExceptionRecord {
        code: u32,
        flags: u32,
        rec: *mut ExceptionRecord,
        address: usize,
        nparams: u32,
        info: [usize; 15],
    }

    #[repr(C)]
    struct ExceptionPointers {
        rec: *mut ExceptionRecord,
        ctx: *mut u8,
    }

    type Filter = unsafe extern "system" fn(*mut ExceptionPointers) -> i32;

    #[link(name = "kernel32")]
    extern "system" {
        fn SetUnhandledExceptionFilter(f: Option<Filter>) -> usize;
        fn CreateFileW(name: *const u16, access: u32, share: u32, sa: *mut u8, disp: u32, flags: u32, t: isize) -> isize;
        fn WriteFile(h: isize, buf: *const u8, n: u32, done: *mut u32, ov: *mut u8) -> i32;
        fn CloseHandle(h: isize) -> i32;
        fn GetFileAttributesExW(name: *const u16, level: i32, info: *mut Wfad) -> i32;
        fn MoveFileExW(a: *const u16, b: *const u16, flags: u32) -> i32;
        fn GetModuleHandleW(name: *const u16) -> isize;
    }

    pub fn stat(p: &CPath) -> Option<Ident> {
        if p.len() <= 1 {
            return None;
        }
        let mut d: Wfad = unsafe { std::mem::zeroed() };
        if unsafe { GetFileAttributesExW(p.as_ptr(), 0, &mut d) } == 0 {
            return None;
        }
        let mtime = ((d.mtime[1] as u64) << 32 | d.mtime[0] as u64) as i64;
        Some(Ident { ino: 0, size: (d.size_hi as u64) << 32 | d.size_lo as u64, mtime })
    }

    pub fn rename(a: &CPath, b: &CPath) {
        unsafe { MoveFileExW(a.as_ptr(), b.as_ptr(), 1) }; // MOVEFILE_REPLACE_EXISTING
    }

    pub fn append(p: &CPath, rec: &[u8]) -> bool {
        unsafe {
            // FILE_APPEND_DATA, share read + write, OPEN_ALWAYS, FILE_ATTRIBUTE_NORMAL
            let h = CreateFileW(p.as_ptr(), 4, 3, std::ptr::null_mut(), 4, 0x80, 0);
            if h == -1 {
                return false;
            }
            let ok = super::put_all(rec, |d| {
                let mut done = 0u32;
                let r = WriteFile(h, d.as_ptr(), d.len().min(u32::MAX as usize) as u32, &mut done, std::ptr::null_mut());
                if r == 0 { 0 } else { done as usize }
            });
            CloseHandle(h);
            ok
        }
    }

    pub fn base() -> Option<usize> {
        Some(unsafe { GetModuleHandleW(std::ptr::null()) } as usize)
    }

    fn name(code: u32) -> &'static str {
        match code {
            0xC000_0005 => "EXCEPTION_ACCESS_VIOLATION",
            0xC000_001D => "EXCEPTION_ILLEGAL_INSTRUCTION",
            0xC000_0094 => "EXCEPTION_INT_DIVIDE_BY_ZERO",
            0xC000_00FD => "EXCEPTION_STACK_OVERFLOW",
            0xC000_0409 => "STATUS_STACK_BUFFER_OVERRUN",
            0x8000_0003 => "EXCEPTION_BREAKPOINT",
            0xC000_0006 => "EXCEPTION_IN_PAGE_ERROR",
            _ => "exception",
        }
    }

    unsafe extern "system" fn filter(p: *mut ExceptionPointers) -> i32 {
        if !p.is_null() && !(*p).rec.is_null() {
            let r = &*(*p).rec;
            let addr = if (r.code == 0xC000_0005 || r.code == 0xC000_0006) && r.nparams >= 2 { Some(r.info[1]) } else { None };
            let f = Fault { kind: name(r.code), num: r.code, code: 0, addr, ip: Some(r.address) };
            super::fault_record(&f);
        }
        0 // EXCEPTION_CONTINUE_SEARCH: Windows ends the program as before
    }

    pub fn catch() {
        unsafe { SetUnhandledExceptionFilter(Some(filter as Filter)) };
    }

    pub fn illegal() {
        #[cfg(any(target_arch = "x86_64", target_arch = "x86"))]
        unsafe {
            std::arch::asm!("ud2")
        };
    }

    pub fn exit_signal(_st: &std::process::ExitStatus) -> Option<i32> {
        None
    }

    pub fn sig_name(_n: i32) -> &'static str {
        "signal"
    }
}

#[cfg(not(any(unix, windows)))]
mod sys {
    use super::Ident;
    pub type CPath = Vec<u8>;
    pub const NULL_DEV: &str = "";
    pub fn cpath(_p: &std::path::Path) -> CPath {
        Vec::new()
    }
    pub fn shown(_p: &CPath) -> String {
        String::new()
    }
    pub fn stat(_p: &CPath) -> Option<Ident> {
        None
    }
    pub fn rename(_a: &CPath, _b: &CPath) {}
    pub fn append(_p: &CPath, _rec: &[u8]) -> bool {
        false
    }
    pub fn base() -> Option<usize> {
        None
    }
    pub fn catch() {}
    pub fn illegal() {}
    pub fn exit_signal(_st: &std::process::ExitStatus) -> Option<i32> {
        None
    }
    pub fn sig_name(_n: i32) -> &'static str {
        "signal"
    }
}

/// True with JA1_DEBUG_LOG set (read once): the `dlog!` lines print. smoke_play.py sets it for every port run.
pub fn debug_log() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("JA1_DEBUG_LOG").is_some())
}

/// `dlog!(...)` = `elog!(...)` only with JA1_DEBUG_LOG set: lines that repeat on each frame, timer or hover step
/// (the maintainer 2026-12-05: "spam stuff isn't useful"); tests read them, a player log and the crash ring stay free of them.
#[macro_export]
macro_rules! dlog {
    ($($t:tt)*) => {
        if $crate::crashlog::debug_log() {
            $crate::crashlog::log_line(&format!($($t)*))
        }
    };
}

/// `elog!(...)` = a copy of the line into the crash ring, then the line on stderr.
#[macro_export]
macro_rules! elog {
    () => {
        $crate::crashlog::log_line("")
    };
    ($($t:tt)*) => {
        $crate::crashlog::log_line(&format!($($t)*))
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn setup_exit_code_names_the_signal() {
        use std::os::unix::process::ExitStatusExt;
        let st = |raw| std::process::ExitStatus::from_raw(raw);
        assert_eq!(child_end(&st(11)), 139); // killed by SIGSEGV
        assert_eq!(child_end(&st(4)), 132); // SIGILL
        assert_eq!(child_end(&st(3 << 8)), 3); // exit code 3
        assert_eq!(child_end(&st(0)), 0);
        assert_eq!(sys::sig_name(11), "SIGSEGV");
        assert_eq!(sys::sig_name(sys::k::SIGBUS), "SIGBUS");
    }

    #[test]
    fn put_all_loops_over_short_writes() {
        let mut got = Vec::new();
        assert!(put_all(b"0123456789", |d| {
            let n = d.len().min(3);
            got.extend_from_slice(&d[..n]);
            n
        }));
        assert_eq!(got, b"0123456789");
        let mut left = 2; // two good writes, then a full disk
        assert!(!put_all(b"0123456789", |_| if left == 0 { 0 } else { left -= 1; 3 }));
        assert!(put_all(b"", |_| 0));
    }

    /// #125 item 11: the box shows only for a panic on the main thread with the window open and JA1_CRASH_BOX not 0.
    #[test]
    fn crash_box_only_from_the_main_thread() {
        assert!(box_due(true, None, Some("main")));
        assert!(box_due(true, Some("1"), Some("main")));
        assert!(!box_due(false, None, Some("main")), "no window: no box");
        assert!(!box_due(true, Some("0"), Some("main")), "tests: no box");
        assert!(!box_due(true, None, None), "an unnamed background thread");
        let bg = std::thread::spawn(|| box_due(true, None, std::thread::current().name())).join().unwrap();
        assert!(!bg, "a preload thread (std::thread::spawn) has no name, so no box");
    }

    /// Insert #16326 part 3: a record that is not in a file has no file name for the crash box.
    #[test]
    fn a_failed_record_names_no_file() {
        let d = std::env::temp_dir().join(format!("ja1-crashlog-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let f = d.join("crash.txt");
        assert!(!sys::append(&sys::cpath(&f), b"x")); // no folder
        std::fs::create_dir_all(&d).unwrap();
        assert!(sys::append(&sys::cpath(&f), b"one\n") && sys::append(&sys::cpath(&f), b"two\n"));
        assert_eq!(std::fs::read(&f).unwrap(), b"one\ntwo\n");
        assert!(!sys::append(&sys::cpath(&d), b"x")); // a folder has the name
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(box_text(None), "The game crashed.");
        assert!(box_text(Some(&f)).contains("crash.txt"));
    }

    #[test]
    fn civil_dates() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(20427), (2025, 12, 5));
        assert_eq!(civil(11016), (2000, 2, 29));
    }

    #[test]
    fn buf_cuts_at_its_end() {
        let mut m = [0u8; 8];
        let mut b = Buf::new(&mut m);
        let _ = write!(b, "{}", "0123456789");
        assert_eq!(b.done(), b"01234567");
    }

    #[test]
    fn head_names_a_changed_binary_and_the_ring() {
        static R: Ring = Ring::new();
        for k in 0..40 {
            push_into(&R, &format!("old {}", k)); // the ring keeps only the last RING_N lines
        }
        push_into(&R, "ring line one\nring line two");
        push_into(&R, &"x".repeat(400));
        let mut m = vec![0u8; 12288];
        let mut b = Buf::new(&mut m);
        let a = Ident { ino: 1, size: 2, mtime: 3 };
        let c = Ident { ino: 9, size: 2, mtime: 3 };
        render_head(&R, &mut b, "SIGSEGV", "(signal 11, code 1)", Some(0x7ffe), Some(0x1234), Some(0x1000), "/x/ja1-port",
                    Some(a), Some(c), 1_764_892_800, 7);
        let t = String::from_utf8_lossy(b.done()).into_owned();
        assert!(t.contains("time: 2025-12-05 00:00:00 UTC, 7 s after start"), "{}", t);
        assert!(t.contains("kind: SIGSEGV (signal 11, code 1)\nfault address: 0x7ffe\n"), "{}", t);
        assert!(t.contains("ip - base 0x234\n"), "{}", t);
        assert!(t.contains("binary CHANGED while the game ran"), "{}", t);
        assert!(t.contains("  ring line one\n  ring line two\n"), "{}", t);
        assert!(!t.contains("  old 10\n") && t.contains("  old 11\n") && t.matches("\n  ").count() == RING_N, "{}", t);
        assert!(t.contains(&format!("  {}\n", "x".repeat(RING_W))) && !t.contains(&"x".repeat(RING_W + 1)), "{}", t);
        // The same file at the crash: no CHANGED line.
        let mut m2 = vec![0u8; 12288];
        let mut b2 = Buf::new(&mut m2);
        render_head(&R, &mut b2, "SIGILL", "", None, None, None, "", Some(a), Some(a), 0, 0);
        assert!(!String::from_utf8_lossy(b2.done()).contains("CHANGED"));
    }

    #[test]
    fn ring_concurrent_push_and_read() {
        static R: Ring = Ring::new();
        std::thread::scope(|s| {
            for t in 0..4 {
                s.spawn(move || {
                    for k in 0..64 {
                        push_into(&R, &format!("thread {t} line {k}"));
                    }
                });
            }
            s.spawn(|| {
                let mut m = [0u8; 8192];
                for _ in 0..64 {
                    let mut b = Buf::new(&mut m);
                    ring_write(&R, &mut b);
                    assert!(b.done().len() <= m.len());
                }
            });
        });
        let mut m = [0u8; 8192];
        let mut b = Buf::new(&mut m);
        ring_write(&R, &mut b);
        let text = std::str::from_utf8(b.done()).unwrap();
        assert_eq!(text.matches("\n").count(), RING_N);
    }
}
