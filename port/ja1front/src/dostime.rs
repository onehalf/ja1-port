//! The game clock (docs/spec/world_load.md "Game speed", The game clock): the DOS time of day, which moves in steps
//! of one BIOS tick (65536 / 1193180 s, ~54.9 ms). Clock waits ("until at least t ms passed") end on such a step.
//! The original's TimerStart 0x47020 / TimerElapsedMs 0x47040 (ftime_ 0x76253) are replaced by this clock.
//!
//! Test clock (Insert #15423 part 1): with `JA1_TEST_CLOCK=1` (tests only, never in ja1.cfg) every game time in the
//! window comes from a virtual clock. It moves only when the game waits: `pause(d)` adds `d` and does not sleep. The
//! window's play loop ends each pass with `pause(10 ms)` (main.rs, one 10 ms game tick), so one pass = 10 ms of game
//! time on a busy and on an idle box; box and film loops add their own waits the same way. The audio follows the
//! test clock too: the tactical queue's stale check counts a virtual queue (sound::VirtualQueue) and the screen
//! sound's device plays its buffers in game time (main.rs virtual_audio_tick). Left on the wall clock:
//! the real SDL audio device, the speech drift note in sound.rs, the preload limit in
//! datacache.rs and the setup launcher (setupwin.rs). Game code reads the time through [`Instant`] (not `std::time::Instant`) and waits through [`pause`] (not
//! `std::thread::sleep`); the unit test `game_code_reads_the_game_clock` keeps it so.
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::Duration;

static START: OnceLock<std::time::Instant> = OnceLock::new();

/// A clock: real time, or a virtual time that moves only by `pause`.
pub struct Clock {
    /// `None` = real time; `Some(ns)` = the virtual time since START.
    virt: Option<AtomicU64>,
}

impl Clock {
    pub const fn real() -> Clock {
        Clock { virt: None }
    }
    pub const fn virtual_from_zero() -> Clock {
        Clock { virt: Some(AtomicU64::new(0)) }
    }
    pub fn is_virtual(&self) -> bool {
        self.virt.is_some()
    }
    pub fn now(&self) -> Instant {
        let start = *START.get_or_init(std::time::Instant::now);
        match &self.virt {
            None => Instant(std::time::Instant::now().max(start)),
            Some(ns) => Instant(start + Duration::from_nanos(ns.load(Ordering::SeqCst))),
        }
    }
    /// A wait of `d`: real time sleeps, the virtual clock moves by `d` at once.
    pub fn pause(&self, d: Duration) {
        match &self.virt {
            None => std::thread::sleep(d),
            Some(ns) => {
                ns.fetch_add(d.as_nanos() as u64, Ordering::SeqCst);
                std::thread::yield_now();
            }
        }
    }
}

/// The clock of this program: virtual when `JA1_TEST_CLOCK=1`.
pub fn clock() -> &'static Clock {
    static C: OnceLock<Clock> = OnceLock::new();
    C.get_or_init(|| {
        if std::env::var("JA1_TEST_CLOCK").is_ok_and(|v| v == "1") {
            crate::elog!("test clock on: game time moves only by game waits");
            Clock::virtual_from_zero()
        } else {
            Clock::real()
        }
    })
}

/// True when the test clock runs (`JA1_TEST_CLOCK=1`).
pub fn test_clock() -> bool {
    clock().is_virtual()
}

static PAUSE_HOOK: OnceLock<fn()> = OnceLock::new();

/// Insert #15423 part 2: a function the test clock calls after each game wait (the window's `JA1_INPUT` lines).
pub fn set_pause_hook(f: fn()) {
    PAUSE_HOOK.set(f).ok();
}

/// A wait in game code (replaces `std::thread::sleep`): see [`Clock::pause`].
pub fn pause(d: Duration) {
    let c = clock();
    c.pause(d);
    if c.is_virtual() {
        if let Some(f) = PAUSE_HOOK.get() {
            f();
        }
    }
}

/// The test clock in ms since the start (0 with the real clock).
pub fn test_ms() -> u64 {
    match &clock().virt {
        Some(ns) => ns.load(Ordering::SeqCst) / 1_000_000,
        None => 0,
    }
}

/// The test clock in ns since the start (0 with the real clock).
pub fn test_ns() -> u64 {
    match &clock().virt {
        Some(ns) => ns.load(Ordering::SeqCst),
        None => 0,
    }
}

/// A moment on the game clock (replaces `std::time::Instant` in game code).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Instant(std::time::Instant);

impl Instant {
    pub fn now() -> Instant {
        clock().now()
    }
    pub fn elapsed(&self) -> Duration {
        Instant::now().0.saturating_duration_since(self.0)
    }
    pub fn duration_since(&self, earlier: Instant) -> Duration {
        self.0.saturating_duration_since(earlier.0)
    }
    pub fn saturating_duration_since(&self, earlier: Instant) -> Duration {
        self.0.saturating_duration_since(earlier.0)
    }
    pub fn checked_duration_since(&self, earlier: Instant) -> Option<Duration> {
        self.0.checked_duration_since(earlier.0)
    }
    pub fn checked_add(&self, d: Duration) -> Option<Instant> {
        self.0.checked_add(d).map(Instant)
    }
    pub fn checked_sub(&self, d: Duration) -> Option<Instant> {
        self.0.checked_sub(d).map(Instant)
    }
}

impl std::ops::Add<Duration> for Instant {
    type Output = Instant;
    fn add(self, d: Duration) -> Instant {
        Instant(self.0 + d)
    }
}
impl std::ops::AddAssign<Duration> for Instant {
    fn add_assign(&mut self, d: Duration) {
        self.0 += d;
    }
}
impl std::ops::Sub<Duration> for Instant {
    type Output = Instant;
    fn sub(self, d: Duration) -> Instant {
        Instant(self.0 - d)
    }
}
impl std::ops::Sub<Instant> for Instant {
    type Output = Duration;
    fn sub(self, o: Instant) -> Duration {
        self.0.saturating_duration_since(o.0)
    }
}

/// The clock in ms (1000 × seconds + 10 × hundredths) for a BIOS tick count.
pub fn tick_ms(tick: u64) -> i64 {
    // hundredths since the start = floor(tick × 65536 / 1193180 s × 100)
    (10 * (tick as u128 * 6_553_600 / 1_193_180)) as i64
}

/// The BIOS tick count at a moment (ticks since the program start).
pub fn tick_at(t: Instant) -> u64 {
    let start = *START.get_or_init(std::time::Instant::now);
    let t = t.0;
    (t.saturating_duration_since(start).as_nanos() * 1_193_180 / 65_536 / 1_000_000_000) as u64
}

/// world_load.md "Game time": every 10 ms of real time is one game tick, the original's 10 ms timer (the soldier
/// timer +0xB0 and ripple_timer count it: a merc walks 166 ms per tile, the view slides 50 ms per 5-tick step).
pub fn game_ticks(elapsed: Duration) -> u64 {
    elapsed.as_millis() as u64 / 10
}

/// FadePalette? 0x52908 writes one level per VGA vertical retrace (70 Hz, 14.286 ms): the moment that level `k`
/// (0-based) of a fade ends, from the fade's start.
pub fn retrace_due(k: usize) -> Duration {
    Duration::from_micros(14_286 * (k as u64 + 1))
}

/// The end of the next VGA vertical retrace (70 Hz) after `last`: a day-end fade level shows no earlier.
pub fn next_retrace(last: Instant) -> Instant {
    last + Duration::from_micros(1_000_000 / 70)
}

/// The clock now, in ms.
pub fn now_ms() -> i64 {
    tick_ms(tick_at(Instant::now()))
}

/// Wait until the clock reads at least `ms` more than `from` (a clock reading in ms). Returns the clock at the end.
pub fn wait_from(from: i64, ms: i64) -> i64 {
    loop {
        let now = now_ms();
        if now - from >= ms {
            return now;
        }
        pause(Duration::from_millis(1));
    }
}

/// A clock wait that starts now (the original's TimerStart, then TimerElapsedMs >= `ms`).
pub fn sleep(ms: i64) {
    wait_from(now_ms(), ms);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_of_one_tick() {
        assert_eq!(tick_ms(0), 0);
        // 1 tick = 0.0549 s: 5 hundredths; 2 ticks = 0.1099 s: 10 hundredths; 18 ticks = 0.9887 s; 19 = 1.0436 s
        assert_eq!(tick_ms(1), 50);
        assert_eq!(tick_ms(2), 100);
        assert_eq!(tick_ms(18), 980);
        assert_eq!(tick_ms(19), 1040);
        // the clock never goes back and moves at most 60 ms per tick
        for k in 0..2000 {
            let d = tick_ms(k + 1) - tick_ms(k);
            assert!((50..=60).contains(&d), "tick {k}: {d}");
        }
    }

    #[test]
    fn the_clock_runs_at_the_rate_of_the_pc_timer() {
        // The PC timer runs at 1193180 Hz and the BIOS tick comes each 65536 counts: 18.2 ticks per second.
        let start = Instant(*START.get_or_init(std::time::Instant::now));
        assert_eq!(tick_at(start + Duration::from_secs(10)), 182);
    }

    /// Ledger rows c2aea50:ja1front:1059/1060/995/1381/1383/1594/1768 (the window's game time).
    #[test]
    fn one_game_tick_per_10_ms() {
        assert_eq!(game_ticks(Duration::from_millis(0)), 0);
        assert_eq!(game_ticks(Duration::from_millis(9)), 0);
        assert_eq!(game_ticks(Duration::from_millis(10)), 1);
        // the walk of 7 tile steps in window_speed: 1160 ms = 116 ticks
        assert_eq!(game_ticks(Duration::from_millis(1160)), 116);
        assert_eq!(game_ticks(Duration::from_millis(1234)), 123);
    }

    /// Ledger row c2aea50:ja1front:805 (fade_show): 56 fade steps take 800 ms, one 70 Hz retrace each.
    #[test]
    fn a_fade_level_per_retrace() {
        assert_eq!(retrace_due(0), Duration::from_micros(14_286));
        assert_eq!(retrace_due(55).as_millis(), 800);
        assert_eq!(retrace_due(23).as_millis(), 342);
    }

    /// Ledger row c2aea50:ja1front:1958 (WinEod::show): a day-end fade level waits for the next 70 Hz retrace after
    /// the last one.
    #[test]
    fn the_next_retrace_is_1_70_s_later() {
        let t = Instant::now();
        assert_eq!(next_retrace(t) - t, Duration::from_micros(14_285));
    }

    #[test]
    fn now_ms_moves_with_the_clock() {
        let a = now_ms();
        std::thread::sleep(Duration::from_millis(130));
        assert!(now_ms() - a >= 100);
    }

    #[test]
    fn a_short_wait_ends_on_the_next_step() {
        // the sunset's "2 ms" waits: 4 in a row take 3 clock steps after the first (~165 ms)
        let mut c = wait_from(now_ms(), 2);
        let t = Instant::now();
        for _ in 0..3 {
            c = wait_from(c, 2);
        }
        let ms = t.elapsed().as_millis();
        assert!((150..=200).contains(&ms), "{ms} ms");
    }

    /// Test clock on: 1000 frames of 15 ms are 15000 ms of game time, whatever the box does in between.
    #[test]
    fn test_clock_counts_frames_not_wall_time() {
        for busy in [false, true] {
            let c = Clock::virtual_from_zero();
            let t0 = c.now();
            let wall = std::time::Instant::now();
            for k in 0..1000u64 {
                if busy && k % 100 == 0 {
                    std::thread::sleep(Duration::from_millis(3));
                }
                c.pause(Duration::from_millis(15));
            }
            assert_eq!(c.now().duration_since(t0), Duration::from_millis(15_000), "busy {busy}");
            // and the 1000 frames did not take 15 s of wall time
            assert!(wall.elapsed() < Duration::from_secs(5));
        }
        // with no pause the virtual clock stands still
        let c = Clock::virtual_from_zero();
        let t0 = c.now();
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(c.now(), t0);
    }

    /// Test clock off: the clock is the wall clock and a pause sleeps.
    #[test]
    fn real_clock_is_wall_time() {
        let c = Clock::real();
        assert!(!c.is_virtual());
        let (t0, wall) = (c.now(), std::time::Instant::now());
        c.pause(Duration::from_millis(30));
        let d = c.now().duration_since(t0);
        assert!(d >= Duration::from_millis(30) && wall.elapsed() >= Duration::from_millis(30), "{d:?}");
        // the program clock is real unless JA1_TEST_CLOCK=1 (cargo test does not set it)
        if std::env::var("JA1_TEST_CLOCK").is_err() {
            assert!(!test_clock());
        }
    }

    /// Insert #15423 part 1: game code reads [`Instant`] and waits with [`pause`]. The lines below may stay on the
    /// wall clock (each with its reason); any other `std::time::Instant` or `std::thread::sleep` in src/ is a fault.
    #[test]
    fn game_code_reads_the_game_clock() {
        // (file, text) pairs allowed to use the wall clock
        const WALL: &[(&str, &str, &str)] = &[
            ("dostime.rs", "", "the clock itself and its tests"),
            ("datacache.rs", "", "loader thread: waits on the preload thread, a 10 s real-time limit"),
            ("sound.rs", "", "audio callback: speech drift = wall time vs sound time (diagnostic)"),
            ("setupwin.rs", "", "setup launcher before the game: no game time"),
            ("dgconvert.rs", "", "the setup waits for another conversion (#147): before the game, no game time"),
            ("crashlog.rs", "", "crash record: seconds since the start and the JA1_CRASH_WAIT test wait (no game time)"),
        ];
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = vec![];
        let mut dirs = vec![src.clone()];
        while let Some(d) = dirs.pop() {
            for e in std::fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() { dirs.push(p) } else if p.extension().is_some_and(|x| x == "rs") { files.push(p) }
            }
        }
        let mut bad = vec![];
        for p in files {
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            let text = std::fs::read_to_string(&p).unwrap();
            let mut ctx = String::new();
            for (i, line) in text.lines().enumerate() {
                if line.contains("fn ") { ctx = line.to_string(); }
                let wall = line.contains("std::time::Instant") || line.contains("thread::sleep")
                    || (line.contains("time::{") && line.contains("Instant"));
                if !wall || line.trim_start().starts_with("//") {
                    continue;
                }
                let ok = WALL.iter().any(|(f, t, _)| *f == name && (t.is_empty() || ctx.contains(t)));
                if !ok { bad.push(format!("{name}:{}: {}", i + 1, line.trim())); }
            }
        }
        assert!(bad.is_empty(), "wall clock in game code:\n{}", bad.join("\n"));
    }
}
