use crate::*;
use std::ffi::{c_char, CStr};
use super::{cstr, guard};

/// The header of a film (FLC `data`, `len` bytes) as FlcOpen 0x5BB30 reads it: `out` = ms per frame, the place of the
/// first frame, the frames. Returns 0, or -5 = not a film.
///
/// # Safety
/// `data` holds `len` bytes, `out` 3 numbers.
#[no_mangle]
pub unsafe extern "C" fn ja1f_flc_head(data: *const u8, len: i32, out: *mut i32) -> i32 {
    let data = std::slice::from_raw_parts(data, len as usize);
    let Some(f) = flc::Flc::new(data) else { return -5 };
    let out = std::slice::from_raw_parts_mut(out, 3);
    out[0] = f.speed_ms as i32;
    out[1] = f.pos() as i32;
    out[2] = f.frames as i32;
    0
}


/// A film (FLC `data`, `len` bytes) played at (x, y) on `screen` (320 x 200) with the DAC copy `dac` (4 bytes per
/// colour; changed only with `flag` != 0), every frame and then the ring frame: after each frame its screen + DAC
/// (65,024 bytes) go to `out` (room for `max` frames). Returns the frames written; -1 = not a film.
///
/// # Safety
/// The pointers must hold the sizes above.
#[no_mangle]
pub unsafe extern "C" fn ja1f_flc(data: *const u8, len: i32, x: i32, y: i32, flag: i32, screen: *mut u8, dac: *mut u8,
                                  out: *mut u8, max: i32) -> i32 {
    let data = std::slice::from_raw_parts(data, len as usize);
    let (screen, dac) = (std::slice::from_raw_parts_mut(screen, 64000), std::slice::from_raw_parts_mut(dac, 1024));
    let Some(mut f) = flc::Flc::new(data) else { return -1 };
    f.frames += 1;
    let mut n = 0;
    while n < max && f.next_frame(screen, x, y) {
        if flag != 0 {
            f.set_dac(dac);
        }
        let o = out.add(n as usize * 65024);
        std::ptr::copy_nonoverlapping(screen.as_ptr(), o, 64000);
        std::ptr::copy_nonoverlapping(dac.as_ptr(), o.add(64000), 1024);
        n += 1;
    }
    n
}


/// The test log of `ja1f_film_trace`.
struct FilmTrace<'a> {
    keys: &'a [u8],
    at: usize,
    lines: String,
    subtitles: bool,
}


impl FilmTrace<'_> {
    fn crc(s: &sab::Sab) -> (u32, u32) {
        (crc32(&s.screen), crc32(&s.dac))
    }
}


fn crc32(d: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in d {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
        }
    }
    !c
}


impl sab::SabIo for FilmTrace<'_> {
    fn file(&mut self, _name: &str) -> Option<Vec<u8>> {
        None
    }
    fn elapsed_ms(&mut self) -> i64 {
        0
    }
    fn timer_start(&mut self) {}
    fn fade(&mut self, _s: &mut sab::Sab, _pal: [u8; 1024], _steps: i32, _from: i32, _to: i32) {}
    fn film(&mut self, _s: &mut sab::Sab, _name: &str, _x: i32, _y: i32, _flag: i32, _loops: i32) {}
    fn film_wait(&mut self, _start: crate::dostime::Instant, after_ms: u64) {
        self.lines += &format!("tick {}\n", after_ms);
    }
    fn film_key(&mut self, s: &sab::Sab, j: i32) -> Option<i8> {
        let (a, b) = Self::crc(s);
        self.lines += &format!("frame {} {:x} {:x}\n", j, a, b);
        let k = self.keys.get(self.at).copied().unwrap_or(0);
        self.at += 1;
        // 0xFF = an extended key: the first GetKey byte is 0.
        (k != 0).then_some(if k == 0xFF { 0 } else { k as i8 })
    }
    fn subtitles(&self) -> bool {
        self.subtitles
    }
    fn int_quote(&mut self, q: i32) -> Vec<u8> {
        self.lines += &format!("quote {}\n", q);
        Vec::new()
    }
    fn draw_subtitle(&mut self, _screen: &mut [u8], _text: &[u8], fg: u8, shadow: u8) {
        self.lines += &format!("text {} {}\n", fg, shadow);
    }
    fn speech(&mut self, rate: i32, vol: i32, data: &[u8]) {
        self.lines += &format!("speech {} {} 0 {:x}\n", rate, vol, crc32(data));
    }
    fn film_show(&mut self, s: &sab::Sab) {
        let (a, b) = Self::crc(s);
        self.lines += &format!("show {:x} {:x} {} {}\n", a, b, s.cue_i, s.abort as i32);
    }
    fn sfx_play(&mut self, slot: i32, rate: i32, vol: u8, loops: i32) {
        self.lines += &format!("sfx {} {} {} {}\n", slot, rate, vol, loops);
    }
    fn music(&mut self, theme: i32, stop_first: i32) {
        self.lines += &format!("music {} {}\n", theme, stop_first);
    }
}


/// flcplay_diff.py: `Sab::play_film` on film `data` with the cue table `cues` (320 bytes), the key per callback `keys`
/// (0 = none), and the start `screen` + `dac`. Writes the text log to `out` and returns its length.
///
/// # Safety
/// The pointers must hold the sizes given and the sizes above (screen 64000, dac 1024).
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn ja1f_film_trace(data: *const u8, len: i32, x: i32, y: i32, flag: i32, loops: i32, film_flag: i32,
                                         rate: i32, cues: *const u8, keys: *const u8, nkeys: i32, screen: *const u8,
                                         dac: *const u8, out: *mut u8, cap: i32, voices: *const u8, nvoices: i32,
                                         subtitles: i32, vol: i32) -> i32 {
    let data = std::slice::from_raw_parts(data, len as usize);
    let mut s = sab::Sab::new();
    s.set_speech_archive(std::slice::from_raw_parts(voices, nvoices as usize).to_vec());
    s.cue_vol = vol;
    s.cues.copy_from_slice(std::slice::from_raw_parts(cues, 320));
    s.cue_rate = rate;
    s.film_flag = film_flag != 0;
    s.screen.copy_from_slice(std::slice::from_raw_parts(screen, 64000));
    s.dac.copy_from_slice(std::slice::from_raw_parts(dac, 1024));
    let mut io = FilmTrace { keys: std::slice::from_raw_parts(keys, nkeys as usize), at: 0, lines: String::new(),
                            subtitles: subtitles != 0 };
    s.play_film(&mut io, data, x, y, flag, loops);
    let n = io.lines.len().min(cap as usize);
    std::ptr::copy_nonoverlapping(io.lines.as_ptr(), out, n);
    n as i32
}


/// AnyGameSaveExists 0x4FDB8: 1 = a file GAMEn.SAV exists in the directory `dir` (a C string).
///
/// # Safety
/// `dir` must be a valid C string.
#[no_mangle]
pub unsafe extern "C" fn ja1f_any_game_save(dir: *const std::os::raw::c_char) -> i32 {
    let d = std::ffi::CStr::from_ptr(dir).to_string_lossy().into_owned();
    menu::any_game_save(Some(std::path::Path::new(&d))) as i32
}


/// 0x11DC0 with the answers `answers` (bit 0 first question, bit 1 second). `log` (at least 200 bytes) gets for each
/// question its text, a zero, its picture, a zero. Returns 0 = go on, 1 = abort, 3 = abort + restart.
///
/// # Safety
/// `log` must be valid.
#[no_mangle]
pub unsafe extern "C" fn ja1f_ask_abort(answers: i32, log: *mut u8) -> i32 {
    let mut out = Vec::new();
    let mut k = 0;
    let r = question::ask_abort(|(text, pic)| {
        out.extend_from_slice(text);
        out.push(0);
        out.extend_from_slice(pic.as_bytes());
        out.push(0);
        k += 1;
        answers >> (k - 1) & 1 != 0
    });
    std::ptr::copy_nonoverlapping(out.as_ptr(), log, out.len().min(200));
    match r {
        None => 0,
        Some(false) => 1,
        Some(true) => 3,
    }
}


/// 0x50B04 on the 8 team records `soldiers`.
///
/// # Safety
/// `soldiers` must hold 8 records.
#[no_mangle]
pub unsafe extern "C" fn ja1f_hired_this_visit(soldiers: *const u8, p: i32) -> i32 {
    aim::hired_this_visit(std::slice::from_raw_parts(soldiers, 8 * 0x200), p as u8) as i32
}


/// 0x4C26C on the palette `pal` (768 bytes): 1 = it rotated.
///
/// # Safety
/// `pal` must be valid.
#[no_mangle]
pub unsafe extern "C" fn ja1f_office_cycle(pal: *mut u8, elapsed_ms: i32) -> i32 {
    office::cycle_palette(&mut *(pal as *mut [u8; 768]), elapsed_ms as i64) as i32
}


/// OfficeHighlight 0x4C0C8 + OfficeHighlightFrame 0x4BFFC (office::highlight_on / highlight_off / play_frames) on a
/// picture `base`. `seq` holds n triples (k, on, gap in ms before the call). Log entries of 6 words: [0, picture index,
/// 0, 0, 0, clock] a picture on the screen, [1, fx, rate, vol, loops, clock] a sound, [2, 0, 0, 0, 0, clock] the
/// palette rotated. counts = [log entries, pictures].
///
/// # Safety
/// `base` holds 64000 bytes, `pal` 768, `seq` 3n words, `log` 6 * log_cap words, `pics` 64000 * pic_cap, `counts` 2.
#[no_mangle]
pub unsafe extern "C" fn ja1f_office_highlight(exe: *const c_char, base: *mut u8, seq: *const i32, n: i32, pal: *mut u8,
                                               log: *mut i32, log_cap: i32, pics: *mut u8, pic_cap: i32,
                                               counts: *mut i32) -> i32 {
    let Some(exe) = cstr(exe) else { return E_ARG };
    if base.is_null() || seq.is_null() || n < 0 || pal.is_null() || log.is_null() || pics.is_null() || counts.is_null() {
        return E_ARG;
    }
    let (ba, sq, pa, lg, pc, ct) = (base as usize, seq as usize, pal as usize, log as usize, pics as usize, counts as usize);
    guard(move || {
        let base = std::slice::from_raw_parts_mut(ba as *mut u8, 64000);
        let seq = std::slice::from_raw_parts(sq as *const i32, 3 * n as usize);
        let pal = &mut *(pa as *mut [u8; 768]);
        let lg = std::slice::from_raw_parts_mut(lg as *mut i32, 6 * log_cap.max(0) as usize);
        let pc = std::slice::from_raw_parts_mut(pc as *mut u8, 64000 * pic_cap.max(0) as usize);
        let ct = std::slice::from_raw_parts_mut(ct as *mut i32, 2);
        let d = match office::OfficeData::load(exe) {
            Ok(d) => d,
            Err(e) => return e,
        };
        let (mut saved, mut ck) = (vec![], office::HighlightClock::default());
        let clock = std::cell::Cell::new(1000i64);
        ck.cycled = clock.get();
        let (mut nl, mut np) = (0usize, 0usize);
        let mut put = |e: [i32; 5], nl: &mut usize, t: i64| {
            if let Some(w) = lg.get_mut(6 * *nl..6 * *nl + 6) {
                w[..5].copy_from_slice(&e);
                w[5] = t as i32;
            }
            *nl += 1;
        };
        for t in seq.chunks(3) {
            clock.set(clock.get() + t[2] as i64);
            let mut p = office::Poll::default();
            let (k, on) = (t[0] as usize, t[1] != 0);
            if !(1..=7).contains(&k) {
                return E_ARG;
            }
            if on {
                office::highlight_on(&d, base, &mut saved, k, &mut p);
            } else {
                office::highlight_off(&d, base, &saved, k, &mut p);
            }
            office::play_frames(&p, pal, &mut ck, &mut || clock.get(), &mut |st, _| match st {
                office::HighlightStep::Sfx { fx, rate, vol, loops } => put([1, fx, rate, vol, loops], &mut nl, clock.get()),
                office::HighlightStep::Show(f) => {
                    if let Some(w) = pc.get_mut(64000 * np..64000 * np + 64000) {
                        w.copy_from_slice(f);
                    }
                    put([0, np as i32, 0, 0, 0], &mut nl, clock.get());
                    np += 1;
                }
                office::HighlightStep::Tick => clock.set(clock.get() + 1),
                office::HighlightStep::Cycled(_) => put([2, 0, 0, 0, 0], &mut nl, clock.get()),
            });
            if !on {
                if let Some(w) = pc.get_mut(64000 * np..64000 * np + 64000) {
                    w.copy_from_slice(base);
                }
                put([0, np as i32, 0, 0, 0], &mut nl, clock.get());
                np += 1;
            }
        }
        if nl > log_cap.max(0) as usize || np > pic_cap.max(0) as usize {
            return E_ARG;
        }
        ct[0] = nl as i32;
        ct[1] = np as i32;
        0
    })
}


/// Test interface of InitProgramWorld? 0x377B0 (startworld_diff): the port's program-start state. `tiles`: the map
/// (25088 B); `window`: the 8 view values of 0x229CD4, 0x229CCC, 0x229CC8, 0x229CD0, 0x229CB8, 0x229CC4, 0x229CD8,
/// 0x229CDC; `table`: 48 soldier offsets; the result = the seed for the clock `secs`.
/// # Safety
/// `iso`, `exe`: NUL-terminated paths; the buffers have the sizes above. Returns -1 and no seed when the world fails.
#[no_mangle]
pub unsafe extern "C" fn ja1f_program_start(iso: *const std::ffi::c_char, exe: *const std::ffi::c_char, secs: u64,
                                            tiles: *mut u8, window: *mut i32, table: *mut u32, seed: *mut u32) -> i32 {
    let iso = std::ffi::CStr::from_ptr(iso).to_string_lossy().into_owned();
    let exe = std::ffi::CStr::from_ptr(exe).to_string_lossy().into_owned();
    let Ok(w) = world::World::program_start(&iso, &exe) else { return -1 };
    std::ptr::copy_nonoverlapping(w.tiles.as_ptr(), tiles, w.tiles.len());
    let mut f = vec![0u8; 0x10000];
    quicksave::fixed_state(&w, &mut f);
    for k in 0..8 {
        *window.add(k) = i32::from_le_bytes(f[0xE0D2 + 4 * k..0xE0D6 + 4 * k].try_into().unwrap());
    }
    let rec = world::size::SOLDIERS / 48;
    for k in 0..48 {
        *table.add(k) = (k * rec) as u32;
    }
    *seed = world::clock_seed(secs);
    0
}


/// 0x4E93C (QuickRestore): the allow-save mode on the day save's base bytes 21285..21286; `base` holds the first
/// 21648 bytes of the save. Returns -1 when `len` is too small.
///
/// # Safety
/// `base`: room for `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_allow_save_mode(base: *mut u8, len: usize, allow: i32) -> i32 {
    if len < 21287 {
        return -1;
    }
    world::set_allow_save_mode(std::slice::from_raw_parts_mut(base, len), allow != 0);
    0
}


/// SetSlotView 0x332E4: the view byte stored at +0x17F and the three open / close frame elements. `out[0]` = the
/// stored byte, `out[1..4]` = the frames, `out[4]` = the draw after them (0 = the slot, 1 = the switch view).
/// Returns -1 for a null `out`.
///
/// # Safety
/// `out`: room for 5 bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_slot_view(view: u32, redraw_off: u32, stored: *mut u8, out: *mut u32, max: i32) -> i32 {
    if out.is_null() || stored.is_null() {
        return E_ARG;
    }
    let (v, calls) = panel::slot_view_calls(view as u8, redraw_off as u8);
    if calls.len() > max as usize {
        return E_ARG;
    }
    *stored = v;
    for (i, c) in calls.iter().enumerate() {
        let (code, arg) = match *c {
            panel::SlotViewCall::Back(f) => (1, f as u32),
            panel::SlotViewCall::Copy => (2, 0),
            panel::SlotViewCall::Wait(ms) => (3, ms),
            panel::SlotViewCall::Slot => (4, 0),
            panel::SlotViewCall::Switch => (5, 0),
        };
        *out.add(i * 2) = code;
        *out.add(i * 2 + 1) = arg;
    }
    calls.len() as i32
}


/// LoadGame 0x4E964 vs the port: load the day save `save` (the original reads it at file offset 0x1C) and
/// write the fixed part back with `fill` in the bytes no world field holds (0 = the port's file). `keep` = the
/// running program's Sound FX (low byte) and Music (next byte) switches: a day save load puts them back after the
/// read like the Restore Game and "Abort this day" loads (`ctlpanel::put_sound_switches`); -1 = the file's values.
/// Returns the fixed part's length, or E_ARG / E_FILE.
///
/// # Safety
/// `iso_path`, `exe_path`: NUL-terminated paths; `save`: `save_len` bytes; `out`: `out_cap` bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_loadgame(iso_path: *const c_char, exe_path: *const c_char,
                                       save: *const u8, save_len: usize, fill: i32, keep: i32,
                                       out: *mut u8, out_cap: usize) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso_path), cstr(exe_path)) else { return E_ARG };
    if save.is_null() || out.is_null() || save_len > 1 << 24 {
        return E_ARG;
    }
    let (save, out) = (save as usize, out as usize);
    guard(move || {
        let files = match world_files(iso, exe) {
            Ok(f) => f,
            Err(e) => return e,
        };
        let save = std::slice::from_raw_parts(save as *const u8, save_len);
        let mut w = match world::World::from_parts(exe, &files.0, &files.1, save) {
            Ok(w) => w,
            Err(_) => return E_FILE,
        };
        if keep >= 0 {
            crate::ctlpanel::put_sound_switches(&mut w, [keep as u8, (keep >> 8) as u8]);
        }
        let bytes = w.save_bytes_fill(fill as u8);
        let n = bytes.len().min(world::SAVE_FIXED_END);
        if n > out_cap {
            return E_ARG;
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), out as *mut u8, n);
        n as i32
    })
}


/// startup::START and startup::set_music_zero for startup_diff: title argument, limit (4), mouse (2), shape, off, zero.
#[no_mangle]
pub unsafe extern "C" fn ja1f_start_plan(driver: u16, music_on: u8, out: *mut i32) {
    let p = startup::START;
    let v = [p.title_arg, p.limit.0, p.limit.1, p.limit.2, p.limit.3, p.mouse.0, p.mouse.1, p.shape, p.pointer_off as i32,
             startup::set_music_zero(driver, music_on) as i32];
    std::slice::from_raw_parts_mut(out, v.len()).copy_from_slice(&v);
}


/// ctlpanel_diff: the limit of the Control Panel, 0x4B854, 12 bits per value: x0, y0, x1, y1.
#[no_mangle]
pub extern "C" fn ja1f_ctl_mouse_box(view_w: i32, view_h: i32, onscreen: i32) -> i64 {
    let (a, b, c, d) = ctlpanel::mouse_box(view_w, view_h, onscreen);
    a as i64 | (b as i64) << 12 | (c as i64) << 24 | (d as i64) << 36
}


/// ctlshell_diff: ControlPanel 0x4B788 around its input loop. The lock state before (`st`: round_lock, lock_owned,
/// clock switch, blink byte, blink_timer) goes through the panel's Lock (clock 0) and Unlock (pause::Pause, the same
/// calls as `PlayState::locked_ticks` with no tick), and the close result `r` through `ctlpanel::after_close`.
/// `st` holds the state after; returns 1 = QuickSave, 0 = QuickRestore, -1 = neither.
///
/// # Safety
/// `st`: 5 i32.
#[no_mangle]
pub unsafe extern "C" fn ja1f_ctl_shell(st: *mut i32, r: i32) -> i32 {
    if st.is_null() {
        return E_ARG;
    }
    let v = std::slice::from_raw_parts_mut(st, 5);
    let mut rl = v[0] as u8;
    let mut p = pause::Pause { lock_owned: v[1] != 0, clock_on: v[2] != 0, blink: v[3] != 0, blink_timer: v[4],
                               ..Default::default() };
    p.lock(false, &mut rl);
    p.unlock(&mut rl);
    v.copy_from_slice(&[rl as i32, p.lock_owned as i32, p.clock_on as i32, p.blink as i32, p.blink_timer]);
    match ctlpanel::after_close(r) {
        Some(true) => 1,
        Some(false) => 0,
        None => -1,
    }
}


/// panel.md "Message box": the box of `text` (zero-ended) with darkening table `table` (not 28) drawn on `screen`
/// (320 x 200, in/out). 0 = done, < 0 = error.
///
/// # Safety
/// `iso`, `exe`, `text`: NUL-terminated; `screen` has 64000 bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_message_box(iso: *const c_char, exe: *const c_char, text: *const c_char, table: i32,
                                          screen: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if text.is_null() || screen.is_null() || !(0..34).contains(&table) || table == 28 {
        return E_ARG;
    }
    let text = std::ffi::CStr::from_ptr(text).to_bytes().to_vec();
    let screen = screen as usize;
    guard(move || {
        let scr = std::slice::from_raw_parts_mut(screen as *mut u8, 64000);
        let (c, d) = match (common(iso), panel::panel_data(iso, exe)) {
            (Ok(c), Ok(d)) => (c, d),
            (Err(e), _) | (_, Err(e)) => return e,
        };
        let mut table0 = c.remap[0];
        let mut p = panel::Painter { d: &d, buf: scr, table0: &mut table0, table29: panel::table29(&c) };
        msgbox::draw(&mut p, &text, &c.remap[table as usize], msgbox::frame_colour(table as usize));
        0
    })
}


/// panel.md "Question box": steps 2 + 3 for question `text` and MAIN.DAT picture `pic` (NULL = the frame only) on
/// `screen` (320 x 200, in/out); `pressed` 0 / 1 then draws the pressed face of button 5 / 6 (-1 = none). 0 = done,
/// < 0 = error.
///
/// # Safety
/// `iso`, `exe`, `text`, `pic` (when not NULL): NUL-terminated; `screen` has 64000 bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_question(iso: *const c_char, exe: *const c_char, text: *const c_char,
                                       pic: *const c_char, pressed: i32, screen: *mut u8, item: i32, item2: i32) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if text.is_null() || screen.is_null() || !(-1..2).contains(&pressed) {
        return E_ARG;
    }
    let pic = if pic.is_null() { None } else { cstr(pic).map(|s| s.to_string()) };
    let text = std::ffi::CStr::from_ptr(text).to_bytes().to_vec();
    let screen = screen as usize;
    guard(move || {
        let scr = std::slice::from_raw_parts_mut(screen as *mut u8, 64000);
        let (c, d, inv) = match (common(iso), panel::panel_data(iso, exe), invdraw::inv_data(iso, exe)) {
            (Ok(c), Ok(d), Ok(i)) => (c, d, i),
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => return e,
        };
        let mut table0 = c.remap[0];
        let mut p = panel::Painter { d: &d, buf: scr, table0: &mut table0, table29: panel::table29(&c) };
        let it = (item >= 0).then_some(((item & 0xFF) as u8, item >> 16 & 0xFF, item >> 24 & 0x7F, (item >> 8 & 0xFF) as u8));
        let mut items: Vec<question::BoxItem> = it.into_iter().collect();
        if item2 >= 0 {
            items.push(((item2 & 0xFF) as u8, item2 >> 16 & 0xFF, item2 >> 24 & 0x7F, (item2 >> 8 & 0xFF) as u8));
        }
        question::draw_items(&mut p, &inv, &text, pic.as_deref(), &items, "PANEL_P.PCC");
        if pressed >= 0 {
            question::button(&mut p, pressed as usize, true);
        }
        0
    })
}


/// The merc-face question box (docs/spec/panel.md "Merc-face question box") on `screen` (320 x 200): text, profile,
/// nickname, `office` ≠ 0 = PANEL_B.PCC; `pressed` 0 / 1 = that button's pressed face after (−1 = none); −2 = the box with the text only (ECX 0).
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn ja1f_face_question(iso: *const c_char, exe: *const c_char, text: *const c_char, profile: i32,
                                            nick: *const c_char, office: i32, pressed: i32, screen: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if text.is_null() || nick.is_null() || screen.is_null() || !(-2..2).contains(&pressed) {
        return E_ARG;
    }
    let text = std::ffi::CStr::from_ptr(text).to_bytes().to_vec();
    let nick = std::ffi::CStr::from_ptr(nick).to_bytes().to_vec();
    let screen = screen as usize;
    guard(move || {
        let scr = std::slice::from_raw_parts_mut(screen as *mut u8, 64000);
        let (c, d, inv) = match (common(iso), panel::panel_data(iso, exe), invdraw::inv_data(iso, exe)) {
            (Ok(c), Ok(d), Ok(i)) => (c, d, i),
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => return e,
        };
        let mut table0 = c.remap[0];
        let mut p = panel::Painter { d: &d, buf: scr, table0: &mut table0, table29: panel::table29(&c) };
        let panel = if office != 0 { "PANEL_B.PCC" } else { "PANEL_P.PCC" };
        if pressed == -2 {
            question::draw_face_text(&mut p, &inv, &text, profile as u8, &nick, panel);
        } else {
            question::draw_face(&mut p, &inv, &text, profile as u8, &nick, panel);
        }
        if pressed >= 0 {
            question::button(&mut p, pressed as usize, true);
        }
        0
    })
}


/// The item info box (docs/spec/panel.md "Item info box") on `screen` (320 x 200): profile, type, count (signed
/// byte), value (signed 16-bit), numbers flag a; `opts` bit 0 = Item Info, bit 1 = Subtitles; `info` = the mouse
/// flag (the mouse is not drawn here). Returns the result of the box (1 = a picture item: draw the screen again).
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn ja1f_item_info(iso: *const c_char, exe: *const c_char, profile: i32, t: i32, count: i32,
                                        value: i32, a: i32, opts: i32, _info: i32, screen: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if screen.is_null() {
        return E_ARG;
    }
    let screen = screen as usize;
    guard(move || {
        let scr = std::slice::from_raw_parts_mut(screen as *mut u8, 64000);
        let (c, d, inv) = match (common(iso), panel::panel_data(iso, exe), invdraw::inv_data(iso, exe)) {
            (Ok(c), Ok(d), Ok(i)) => (c, d, i),
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => return e,
        };
        let mut table0 = c.remap[0];
        let mut p = panel::Painter { d: &d, buf: scr, table0: &mut table0, table29: panel::table29(&c) };
        let i = iteminfo::Info { profile: profile as u8, t: t as u8, count: count as i8, value: value as i16,
                                 numbers: a == 1, opt_info: opts & 1 != 0, opt_sub: opts & 2 != 0, short: false, stats: None, entry: [0; 12] };
        iteminfo::draw(&mut p, &inv, i).result()
    })
}


/// The tooltip box (panel.md "Tooltip box") on `screen`, from T = 0 and the kept position (0, 0): `nop` operations
/// `ops` (6 x i32 each: number n, x0, y0, x1, y1, font; n = 0 = hide) with `texts` (48 bytes per operation: t1, t2,
/// t3, each NUL-padded to 16). `state` (3 x i32, out) = [T, kx, ky].
#[no_mangle]
pub unsafe extern "C" fn ja1f_tooltip(iso: *const c_char, exe: *const c_char, screen: *mut u8, ops: *const i32,
                                      texts: *const u8, nop: i32, state: *mut i32) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if screen.is_null() || state.is_null() || nop < 0 || (nop > 0 && (ops.is_null() || texts.is_null())) {
        return E_ARG;
    }
    let (scr, op, tx, stp) = (screen as usize, ops as usize, texts as usize, state as usize);
    guard(move || {
        let scr = std::slice::from_raw_parts_mut(scr as *mut u8, 64000);
        let op = std::slice::from_raw_parts(op as *const i32, 6 * nop as usize);
        let tx = std::slice::from_raw_parts(tx as *const u8, 48 * nop as usize);
        let s = std::slice::from_raw_parts_mut(stp as *mut i32, 3);
        let (c, d) = match (common(iso), panel::panel_data(iso, exe)) {
            (Ok(c), Ok(d)) => (c, d),
            (Err(e), _) | (_, Err(e)) => return e,
        };
        let mut t0 = c.remap[0];
        let mut sp = panel::Painter { d: &d, buf: scr, table0: &mut t0, table29: panel::table29(&c) };
        let mut tip = assign::Tooltip::default();
        for q in 0..nop as usize {
            let o = &op[6 * q..6 * q + 6];
            if o[0] == 0 {
                tip.hide(&mut sp);
                continue;
            }
            let t = |j: usize| {
                let a = &tx[48 * q + 16 * j..48 * q + 16 * j + 16];
                &a[..a.iter().position(|&b| b == 0).unwrap_or(16)]
            };
            tip.show(&mut sp, o[0] as u8, (o[1], o[2], o[3], o[4]), [t(0), t(1), t(2)], o[5].clamp(0, 2) as usize);
        }
        s[0] = tip.n as i32;
        (s[1], s[2]) = tip.at();
        0
    })
}


/// The switch box (strategic.md "The switch box (Control Panel)"): opens over the office picture `scr` (320 x 200)
/// with the 20 bytes `opts` (changed in place), then the left presses `xy` (n pairs) until the close lever (then the
/// close with the plain room `plain`). Each step goes to `log` (4 i32 each): (0, picture index, ms, 0) with the
/// picture at `pics` + 64000 index, (1, effect, rate, volume), (2, on, act, 0), (3, k, value, 0) per toggle;
/// `counts` = [log entries, pictures]. Returns 0, or E_ARG when a buffer is too small.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn ja1f_switchbox(iso: *const c_char, exe: *const c_char, scr: *const u8, plain: *const u8,
                                        opts: *mut u8, sound: i32, music: i32, wanted: i32, playing: i32,
                                        xy: *const i32, n: i32, log: *mut i32, log_cap: i32, pics: *mut u8,
                                        pic_cap: i32, counts: *mut i32) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if scr.is_null() || plain.is_null() || opts.is_null() || xy.is_null() || log.is_null() || pics.is_null()
        || counts.is_null() || n < 0 {
        return E_ARG;
    }
    let (sc, pl, op, xy, lg, pc, ct) = (scr as usize, plain as usize, opts as usize, xy as usize, log as usize,
                                        pics as usize, counts as usize);
    guard(move || {
        let sc = std::slice::from_raw_parts(sc as *const u8, 64000);
        let pl = std::slice::from_raw_parts(pl as *const u8, 64000);
        let op = &mut *(op as *mut [u8; 20]);
        let xy = std::slice::from_raw_parts(xy as *const i32, 2 * n as usize);
        let lg = std::slice::from_raw_parts_mut(lg as *mut i32, 4 * log_cap.max(0) as usize);
        let pc = std::slice::from_raw_parts_mut(pc as *mut u8, 64000 * pic_cap.max(0) as usize);
        let ct = std::slice::from_raw_parts_mut(ct as *mut i32, 2);
        let (c, d, od) = match (common(iso), panel::panel_data(iso, exe), office::OfficeData::load(exe)) {
            (Ok(c), Ok(d), Ok(o)) => (c, d, o),
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => return e,
        };
        let mut table0 = c.remap[0];
        let mut buf = sc.to_vec();
        let mut steps = vec![];
        let mut p = panel::Painter { d: &d, buf: &mut buf, table0: &mut table0, table29: panel::table29(&c) };
        let mut b = switchbox::SwitchBox::open(&od, &mut p, op, &mut steps);
        let mut out: Vec<(Vec<switchbox::Step>, Vec<(usize, u8)>)> = vec![(std::mem::take(&mut steps), vec![])];
        for q in xy.chunks(2) {
            let (t, closed) = b.press(&od, &mut p, q[0], q[1], op, sound != 0, music != 0, wanted, playing, &mut steps);
            if closed {
                b.close(&od, pl, op[0] != 0, &mut steps);
                out.push((std::mem::take(&mut steps), t));
                break;
            }
            out.push((std::mem::take(&mut steps), t));
        }
        let (mut nl, mut np) = (0usize, 0usize);
        let mut put = |e: [i32; 4], lg: &mut [i32]| -> bool {
            if nl * 4 + 4 > lg.len() {
                return false;
            }
            lg[nl * 4..nl * 4 + 4].copy_from_slice(&e);
            nl += 1;
            true
        };
        for (st, t) in out {
            for s in st {
                let ok = match s {
                    switchbox::Step::Show(img, ms) => {
                        if np * 64000 + 64000 > pc.len() {
                            return E_ARG;
                        }
                        pc[np * 64000..(np + 1) * 64000].copy_from_slice(&img);
                        np += 1;
                        put([0, np as i32 - 1, ms as i32, 0], lg)
                    }
                    switchbox::Step::Sfx(fx, rate, vol, _) => put([1, fx, rate, vol], lg),
                    switchbox::Step::Music(on, act) => put([2, on as i32, act as i32, 0], lg),
                };
                if !ok {
                    return E_ARG;
                }
            }
            for (k, v) in t {
                if !put([3, k as i32, v as i32, 0], lg) {
                    return E_ARG;
                }
            }
        }
        ct[0] = nl as i32;
        ct[1] = np as i32;
        0
    })
}


/// The tactical Control Panel's opening picture (panel.md "The Control Panel (key F10, `opt` button)") over the
/// screen `under` (320 x 200, in and out): the 16 switches with their ON / OFF values, Continue Game and the Quick
/// Save / Quick Restore buttons. `opts` = the 16 switch bytes; `combat` = the in-tactical-combat byte and `quick` =
/// the save byte (the two that show Quick Save). `places` (17 x 2 i32) = the item positions. 0 = done.
#[no_mangle]
pub unsafe extern "C" fn ja1f_ctlpanel_open(iso: *const c_char, exe: *const c_char, save: *const c_char,
                                            under: *mut u8, opts: *const u8, combat: i32, quick: i32,
                                            restore: i32, places: *mut i32) -> i32 {
    let (Some(iso), Some(exe), Some(save)) = (cstr(iso), cstr(exe), cstr(save)) else { return E_ARG };
    if under.is_null() || opts.is_null() || places.is_null() {
        return E_ARG;
    }
    let (op, un, pl) = (opts as usize, under as usize, places as usize);
    guard(move || {
        let opt = std::slice::from_raw_parts(op as *const u8, 16);
        let un = std::slice::from_raw_parts_mut(un as *mut u8, 64000);
        let pl = std::slice::from_raw_parts_mut(pl as *mut i32, 34);
        let (c, d) = match (common(iso), panel::panel_data(iso, exe)) {
            (Ok(c), Ok(d)) => (c, d),
            (Err(e), _) | (_, Err(e)) => return e,
        };
        let base = match world(iso, exe, save) {
            Ok(w) => w,
            Err(e) => return e,
        };
        let mut w = (*base).clone();
        w.combat = combat as u8;
        for (k, &v) in opt.iter().enumerate() {
            ctlpanel::set(&mut w, k, v);
        }
        let cp = ctlpanel::Panel::open(&w, quick != 0, restore != 0, true, true);
        let mut table0 = c.remap[0];
        let mut p = panel::Painter { d: &d, buf: un, table0: &mut table0, table29: panel::table29(&c) };
        ctlpanel::paint(&mut p, &[], &cp.log);
        for k in 0..17 {
            let (x, y) = ctlpanel::place(k);
            pl[2 * k] = x;
            pl[2 * k + 1] = y;
        }
        0
    })
}


/// The tactical Control Panel's input loop (ControlPanelInput 0x4BAA4; panel.md "The Control Panel"): the same
/// world as `ja1f_ctlpanel_open` with `opts`, `combat`, `quick`, `restore`, the sound / music driver bytes and the
/// music's wanted / playing themes, then the passes `tape` (4 i32 each: mouse x, y, left press, escape). Each pass
/// appends its effects to `effects` (4 i32 each): (1, 0, 0x2B11, 20) a click sound, (2, on, track, 0) a SetMusic
/// (on = 1) / StopMusic (on = 0) call, (3, 0, 0, 0) Show Paths went off, (4, result, 0, 0) the panel closes (the
/// run stops there). `opts` (17 bytes) = the 16 switches and byte 21554. `switches` (16 bytes) = the switch bytes at
/// the end; `counts[0]` = the effects written. `draws` gets one text line per drawing call of the passes (not of the
/// opening): `T x y fg shadow text` or `C x y`; `counts[1]` = its bytes. Returns 0, or E_ARG when a buffer is too small.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn ja1f_ctlpanel_pass(iso: *const c_char, exe: *const c_char, save: *const c_char,
                                            opts: *const u8, combat: i32, quick: i32, restore: i32, sound: i32,
                                            music: i32, wanted: i32, playing: i32, tape: *const i32, n: i32,
                                            effects: *mut i32, eff_cap: i32, switches: *mut u8,
                                            counts: *mut i32, draws: *mut u8, draw_cap: i32) -> i32 {
    let (Some(iso), Some(exe), Some(save)) = (cstr(iso), cstr(exe), cstr(save)) else { return E_ARG };
    if opts.is_null() || tape.is_null() || effects.is_null() || switches.is_null() || counts.is_null() || n < 0
        || draws.is_null() || draw_cap < 0 {
        return E_ARG;
    }
    let (op, ta, ef, sw, ct) = (opts as usize, tape as usize, effects as usize, switches as usize, counts as usize);
    let dr = draws as usize;
    guard(move || {
        let opt = std::slice::from_raw_parts(op as *const u8, 17);
        let dr = std::slice::from_raw_parts_mut(dr as *mut u8, draw_cap as usize);
        let tape = std::slice::from_raw_parts(ta as *const i32, 4 * n as usize);
        let ef = std::slice::from_raw_parts_mut(ef as *mut i32, 4 * eff_cap.max(0) as usize);
        let sw = std::slice::from_raw_parts_mut(sw as *mut u8, 16);
        let ct = std::slice::from_raw_parts_mut(ct as *mut i32, 2);
        let base = match world(iso, exe, save) {
            Ok(w) => w,
            Err(e) => return e,
        };
        let mut w = (*base).clone();
        w.combat = combat as u8;
        for (k, &v) in opt.iter().enumerate() {
            ctlpanel::set(&mut w, k, v);
        }
        let mut cp = ctlpanel::Panel::open(&w, quick != 0, restore != 0, sound != 0, music != 0);
        cp.log.clear();
        let mut lines: Vec<u8> = Vec::new();
        let mut nl = 0usize;
        let mut put = |e: [i32; 4], ef: &mut [i32]| -> bool {
            if nl * 4 + 4 > ef.len() {
                return false;
            }
            ef[nl * 4..nl * 4 + 4].copy_from_slice(&e);
            nl += 1;
            true
        };
        for q in tape.chunks(4) {
            let out = cp.pass(&mut w, q[0], q[1], q[2] != 0, q[3] != 0);
            for d in cp.log.drain(..) {
                match d.call() {
                    ctlpanel::Call::Text { s, x, y, fg, shadow } => {
                        lines.extend_from_slice(format!("T {x} {y} {fg} {shadow} ").as_bytes());
                        lines.extend_from_slice(s);
                        lines.push(b'\n');
                    }
                    ctlpanel::Call::Copy { x, y } => lines.extend_from_slice(format!("C {x} {y}\n").as_bytes()),
                }
            }
            if out.clicks >= 1 && !put([1, 0, 0x2B11, 20], ef) {
                return E_ARG;
            }
            if out.hide_marks && !put([3, 0, 0, 0], ef) {
                return E_ARG;
            }
            if let Some(on) = out.music {
                // The music module acts only with a wanted theme (on) or a playing theme (off): music.rs switch.
                let act = if on { wanted > 0 } else { playing > 0 };
                if act && !put([2, on as i32, if on { wanted } else { 0 }, 0], ef) {
                    return E_ARG;
                }
            }
            if out.clicks >= 2 && !put([1, 0, 0x2B11, 20], ef) {
                return E_ARG;
            }
            if let Some(r) = out.close {
                if !put([4, r, 0, 0], ef) {
                    return E_ARG;
                }
                break;
            }
        }
        for k in 0..16 {
            sw[k] = ctlpanel::get(&w, k);
        }
        ct[0] = nl as i32;
        if lines.len() > dr.len() {
            return E_ARG;
        }
        dr[..lines.len()].copy_from_slice(&lines);
        ct[1] = lines.len() as i32;
        0
    })
}


/// The office picture (strategic.md "The office"): the room (dark ≠ 0: the dark room) with the A.I.M. link byte and
/// `day` into `buf` (320 x 200), its palette (6-bit) into `pal` (768); then, when 1 ≤ hk ≤ 7, highlight frame hj
/// (0..3) of hot spot hk; then, when `label` is not null, the label text at the mouse (mx, my). 0 = done.
#[no_mangle]
pub unsafe extern "C" fn ja1f_office(iso: *const c_char, exe: *const c_char, link: u8, day: i32, dark: i32, hk: i32,
                                     hj: i32, label: *const c_char, mx: i32, my: i32, buf: *mut u8, pal: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if buf.is_null() || pal.is_null() || !(0..4).contains(&hj) {
        return E_ARG;
    }
    let label = if label.is_null() { None } else { Some(CStr::from_ptr(label).to_bytes().to_vec()) };
    let (bu, pa) = (buf as usize, pal as usize);
    guard(move || {
        let bu = std::slice::from_raw_parts_mut(bu as *mut u8, 64000);
        let pa = std::slice::from_raw_parts_mut(pa as *mut u8, 768);
        let (c, d, od) = match (common(iso), panel::panel_data(iso, exe), office::OfficeData::load(exe)) {
            (Ok(c), Ok(d), Ok(o)) => (c, d, o),
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => return e,
        };
        let mut table0 = c.remap[0];
        let mut p = panel::Painter { d: &d, buf: bu, table0: &mut table0, table29: panel::table29(&c) };
        pa.copy_from_slice(&office::room(&od, &mut p, link, day, dark != 0));
        if (1..=7).contains(&hk) {
            office::frame(&od, p.buf, hk as usize, hj as usize);
        }
        if let Some(l) = label {
            office::draw_label(&mut p, &String::from_utf8_lossy(&l), mx, my);
        }
        0
    })
}


/// The office input loop (OfficeScreen 0x4EE64; strategic.md "The office"): a world from `save` with the A.I.M.
/// link byte, the day and the first `team` soldier slots in the current sector, then `Office::new` and one poll for
/// each tape entry (4 i32: mouse x, y, buttons, key — a left press is the rising edge of bit 0, `key` ≠ 0 = the key
/// V). Each poll appends its effects to `events` (5 i32 each, the last = the tape index): (1, hot spot, on, 0) an
/// OfficeHighlight call,
/// (2, label id, x, y) the label drawn at every move (empty label = 8; the original draws it only on a move),
/// (3, text id, 0, 0) a message box (1 = the Sleep text, 2 = the version text), (4, what, a, 0) an action
/// (0 slots with a = 1 Save / 0 Restore, 1 A.I.M., 2 View Team, 3 Control Panel, 4 Sleep) and (5, result, 0, 0)
/// the loop ends (4 Sleep, 7 Leave). A message box eats the tape entries until one has a press or a key, as the
/// original's StatusMessage does. `counts[0]` = the events written. Returns 0, or E_ARG when a buffer is too small.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn ja1f_office_pass(iso: *const c_char, exe: *const c_char, save: *const c_char, link: i32,
                                          day: i32, team: i32, tape: *const i32, n: i32, events: *mut i32,
                                          cap: i32, counts: *mut i32) -> i32 {
    let (Some(iso), Some(exe), Some(save)) = (cstr(iso), cstr(exe), cstr(save)) else { return E_ARG };
    if tape.is_null() || events.is_null() || counts.is_null() || n < 0 || cap < 0 {
        return E_ARG;
    }
    let (ta, ev, ct) = (tape as usize, events as usize, counts as usize);
    guard(move || {
        let tape = std::slice::from_raw_parts(ta as *const i32, 4 * n as usize);
        let ev = std::slice::from_raw_parts_mut(ev as *mut i32, 5 * cap as usize);
        let ct = std::slice::from_raw_parts_mut(ct as *mut i32, 1);
        let base = match world(iso, exe, save) {
            Ok(w) => w,
            Err(e) => return e,
        };
        let mut w = (*base).clone();
        if let Some(b) = w.accounts.get_mut(0xA3) {
            *b = link as u8;
        }
        w.day = day;
        for k in 0..8 {
            if let Some(b) = w.soldiers.get_mut(k * 0x200 + 0x182) {
                *b = u8::from((k as i32) < team);
            }
        }
        let mut o = match office::Office::new(iso, exe, &w) {
            Ok(o) => o,
            Err(e) => return e,
        };
        // The harness leaves the original's mouse at (-1, -1) before the run.
        o.set_mouse(-1, -1);
        let mut nl = 0usize;
        let mut put = |e: [i32; 5]| -> bool {
            if nl * 5 + 5 > ev.len() {
                return false;
            }
            ev[nl * 5..nl * 5 + 5].copy_from_slice(&e);
            nl += 1;
            true
        };
        let label_id = |s: &str| -> i32 {
            match s {
                "Save Game" => 0,
                "Restore Game" => 1,
                "Contact A.I.M." => 2,
                "Sleep" => 4,
                "View Team" => 5,
                "Control Panel" => 6,
                "Leave" => 7,
                "" => 8,
                _ => 9,
            }
        };
        let mut prev = 0i32;
        let mut q = 0usize;
        while q < n as usize {
            let (x, y, btn, key) = (tape[4 * q], tape[4 * q + 1], tape[4 * q + 2], tape[4 * q + 3]);
            let press = btn & 1 != 0 && prev & 1 == 0;
            prev = btn;
            let qi = q as i32;
            q += 1;
            // The office loop's key handling: only V (any case) opens the version box; any other key does nothing.
            let out = o.poll(x, y, press, key == 0x56 || key == 0x76);
            for &(k, on) in &out.highlights {
                if !put([1, k as i32, on as i32, 0, qi]) {
                    return E_ARG;
                }
            }
            if let Some((t, lx, ly)) = o.label_drawn() {
                if !put([2, label_id(t), lx, ly, qi]) {
                    return E_ARG;
                }
            }
            if out.msg {
                if let Some(m) = o.msg {
                    if !put([3, if m == office::SLEEP_MSG { 1 } else { 2 }, 0, 0, qi]) {
                        return E_ARG;
                    }
                }
            }
            if let Some(m) = out.slots {
                if !put([4, 0, m, 0, qi]) {
                    return E_ARG;
                }
            }
            if out.aim && !put([4, 1, 0, 0, qi]) {
                return E_ARG;
            }
            if out.ledger && !put([4, 2, 0, 0, qi]) {
                return E_ARG;
            }
            if out.switchbox && !put([4, 3, 0, 0, qi]) {
                return E_ARG;
            }
            if out.sleep && !put([4, 4, 0, 0, qi]) {
                return E_ARG;
            }
            if out.aim {
                // The A.I.M. screen changed the link, the team and the faces: Office::new again, the mouse where
                // the screen left it (OfficeScreen 0x4F2C1), so the next poll at the same point is no move.
                o = match office::Office::new(iso, exe, &w) {
                    Ok(o) => o,
                    Err(e) => return e,
                };
                o.set_mouse(x, y);
            }
            if out.sleep || out.leave {
                let r = if out.sleep { 4 } else { 7 };
                put([5, r, 0, 0, qi]);
                break;
            }
            if out.msg {
                // The box waits: its entries never reach the office loop (StatusMessage).
                while q < n as usize {
                    let (bx, by, bb, bk) = (tape[4 * q], tape[4 * q + 1], tape[4 * q + 2], tape[4 * q + 3]);
                    let bp = bb & 1 != 0 && prev & 1 == 0;
                    prev = bb;
                    q += 1;
                    let closes = bp || bk != 0;
                    o.poll(bx, by, bp, bk != 0);
                    if closes {
                        break;
                    }
                }
            }
        }
        ct[0] = nl as i32;
        0
    })
}


/// The game-over screen (ending.md "The game-over screen") into `buf` (320 x 200), its palette (6-bit) into `pal`
/// (768). 0 = done.
#[no_mangle]
pub unsafe extern "C" fn ja1f_game_over(iso: *const c_char, exe: *const c_char, buf: *mut u8, pal: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if buf.is_null() || pal.is_null() {
        return E_ARG;
    }
    let (bu, pa) = (buf as usize, pal as usize);
    guard(move || {
        let bu = std::slice::from_raw_parts_mut(bu as *mut u8, 64000);
        let pa = std::slice::from_raw_parts_mut(pa as *mut u8, 768);
        let (c, d, od) = match (common(iso), panel::panel_data(iso, exe), office::OfficeData::load(exe)) {
            (Ok(c), Ok(d), Ok(o)) => (c, d, o),
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => return e,
        };
        let mut table0 = c.remap[0];
        let mut p = panel::Painter { d: &d, buf: bu, table0: &mut table0, table29: panel::table29(&c) };
        pa.copy_from_slice(&office::game_over(&od, &mut p));
        0
    })
}


/// The slot list (strategic.md "Save Game and Restore Game") on the screen `buf` (320 x 200) as it is: mode 1 = Save
/// Game, 0 = Restore Game; slot headers `used` (10 bytes, ≠ 0 = GAMEn.SAV opened), `days` (10 u16), `names` (10 x 26
/// bytes); the save name S in `name` (26 bytes, written back); the current `day`. `tape` holds the polls, each one
/// x (i16), y (i16), buttons (u8), n (u8), then n key bytes (queued before the poll). `out[0]` = the outcome (-1 not
/// ended, -2 cancel, -3 no saved games, else the slot), `out[1]` = the polls used. 0 = done.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn ja1f_slots(iso: *const c_char, exe: *const c_char, mode: i32, used: *const u8, days: *const u16,
                                    names: *const u8, name: *mut u8, day: i32, tape: *const u8, tape_len: i32,
                                    buf: *mut u8, out: *mut i32) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if [used as usize, days as usize, names as usize, name as usize, tape as usize, buf as usize, out as usize]
        .contains(&0) || tape_len < 0 || !(0..=1).contains(&mode)
    {
        return E_ARG;
    }
    let mut hdr = saveslots::Headers::default();
    for n in 0..10 {
        hdr.used[n] = *used.add(n) != 0;
        hdr.days[n] = *days.add(n);
        hdr.names[n].copy_from_slice(std::slice::from_raw_parts(names.add(26 * n), 26));
    }
    let tape = std::slice::from_raw_parts(tape, tape_len as usize).to_vec();
    let (na, bu, ou) = (name as usize, buf as usize, out as usize);
    guard(move || {
        let na = std::slice::from_raw_parts_mut(na as *mut u8, 26);
        let bu = std::slice::from_raw_parts_mut(bu as *mut u8, 64000);
        let ou = std::slice::from_raw_parts_mut(ou as *mut i32, 2);
        let (c, d, od) = match (common(iso), panel::panel_data(iso, exe), office::OfficeData::load(exe)) {
            (Ok(c), Ok(d), Ok(o)) => (c, d, o),
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => return e,
        };
        let mut table0 = c.remap[0];
        let mut p = panel::Painter { d: &d, buf: bu, table0: &mut table0, table29: panel::table29(&c) };
        let mut s0 = [0u8; 26];
        s0.copy_from_slice(na);
        let mut sl = saveslots::SlotList::new(mode, hdr, s0, day);
        let (mut i, mut polls, mut res) = (0usize, 0, None);
        while i + 6 <= tape.len() && res.is_none() {
            let x = i16::from_le_bytes([tape[i], tape[i + 1]]) as i32;
            let y = i16::from_le_bytes([tape[i + 2], tape[i + 3]]) as i32;
            let (b, n) = (tape[i + 4] as i32, tape[i + 5] as usize);
            for k in 0..n {
                sl.key(tape.get(i + 6 + k).copied().unwrap_or(0));
            }
            i += 6 + n;
            polls += 1;
            res = sl.poll(&mut p, &od.slab, x, y, b);
        }
        ou[0] = match res {
            None => -1,
            Some(saveslots::Outcome::Cancel) => -2,
            Some(saveslots::Outcome::NoSaves) => -3,
            Some(saveslots::Outcome::Slot(n)) => n as i32,
        };
        ou[1] = polls;
        na.copy_from_slice(&sl.name);
        0
    })
}


/// turns.md "New turn" step 14 e: the screens of view wipe `kind` (0 = op 164 close 0x124FC, 1 = op 165 open 0x1259C
/// with the w x h picture `view`) over `screen` (64000 bytes) for the view (left, top, w, h); at most `max` screens
/// into `out` (max x 64000 bytes). Returns the number of screens, or < 0 = error.
///
/// # Safety
/// `screen` 64000 bytes; `view` w x h bytes (kind 1); `out` max x 64000 bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_wipe(kind: i32, screen: *const u8, view: *const u8, left: i32, top: i32, w: i32, h: i32,
                                   max: i32, out: *mut u8) -> i32 {
    if screen.is_null() || out.is_null() || w <= 0 || h <= 0 || (kind == 1 && view.is_null()) {
        return E_ARG;
    }
    let r = wipe::Rect { left, top, w, h };
    let scr = std::slice::from_raw_parts(screen, 64000);
    let v = if kind == 1 { wipe::open(scr, std::slice::from_raw_parts(view, (w * h) as usize), r) } else { wipe::close(scr, r) };
    if v.len() > max.max(0) as usize {
        return E_ARG;
    }
    let out = std::slice::from_raw_parts_mut(out, v.len() * 64000);
    for (n, f) in v.iter().enumerate() {
        out[n * 64000..(n + 1) * 64000].copy_from_slice(f);
    }
    v.len() as i32
}


/// #43 `dg_mercs` save check (tools/dgconvert.py --check, one process per switch value). `mode` 0: a new game of
/// the game folder of `exe`; with 77 profile records, records 67..76 go to `out[0..900]`, then each changes (byte k
/// of record 67 + k XOR 0xA5), soldier slot 0 gets profile 67, the day save goes to `dir`/DAY.SAV with its side
/// file, and the records 67..76 of that save loaded again go to `out[900..1800]`. `mode` 1: loads `dir`/DAY.SAV
/// only. Returns the record count of the profile table (64 or 77), -100 when the load is refused, or an error.
#[no_mangle]
pub unsafe extern "C" fn ja1f_dg_trip(iso: *const c_char, exe: *const c_char, dir: *const c_char, mode: i32, out: *mut u8) -> i32 {
    let (Some(iso), Some(exe), Some(dir)) = (cstr(iso), cstr(exe), cstr(dir)) else { return E_ARG };
    if out.is_null() {
        return E_ARG;
    }
    let out = out as usize;
    guard(move || {
        let path = std::path::Path::new(dir).join("DAY.SAV");
        let recs = |w: &crate::world::World| w.profiles[67 * 0x5A..77 * 0x5A].to_vec();
        if mode == 1 {
            return match crate::world::World::load(iso, exe, &path.to_string_lossy()) {
                Ok(w) => (w.profiles.len() / 0x5A) as i32,
                Err(_) => -100,
            };
        }
        let Ok(mut w) = crate::world::World::new_game(iso, exe, 0, 0) else { return E_ARG };
        if mode == 2 {
            // Morning stat marks of a mod merc: Postie (70) in slot 0 with 100 strength progress gains 1 strength;
            // stat_changed[70 * 10 + 2] holds the mark (out[0]), out[1] = the strength after, out[2] = table bytes / 10.
            let o = std::slice::from_raw_parts_mut(out as *mut u8, 3);
            w.soldiers[0x179] = 70;
            w.soldiers[0x182] = 1;
            w.soldiers[0x183] = 40;
            w.soldiers[0x184] = 40;
            w.soldiers[0x18B] = 50;
            w.soldiers[0x200 + 0x182] = 0;
            w.stat_progress[2] = 100;
            w.stat_progress[3] = 0;
            let mut host = crate::play::PlayHost::new(1);
            crate::play::Session::new(&mut w, &mut host).stat_changes();
            o[0] = w.stat_changed.get(702).copied().unwrap_or(0xFF);
            o[1] = w.soldiers[0x18B];
            o[2] = (w.stat_changed.len() / 10) as u8;
            return 0;
        }
        if mode == 3 {
            // Death count of a mod merc (death.rs step 9): Postie (70) in slot 0 dies (quiet): out[0] = dead mercs,
            // out[1] = dead natives (mod on 1/0; mod off he counts as a native, 0/1, as the original's < 0x3C test).
            let o = std::slice::from_raw_parts_mut(out as *mut u8, 2);
            w.soldiers[0x179] = 70;
            w.soldiers[0x182] = 1;
            w.soldiers[0x183] = 1;
            let mut host = crate::play::PlayHost::new(1);
            crate::play::Session::new(&mut w, &mut host).kill(0, 1);
            o[0] = w.update.dead_mercs as u8;
            o[1] = w.update.dead_npc as u8;
            return 0;
        }
        if mode == 4 {
            // Insert #13986: DG Hamous (68) is not in the game, Hamous stays the JA1 guide 61. out[0] = non-zero bytes
            // of profile record 68 (capped), out[1] = 68 in the A.I.M. grid list (aimgrid::merc_ids), out[2] = the
            // A.I.M. ids of that list, out[3] = ja1_aim_refusal_rule(68) (0xFF = no profile), out[4] = has_profile(68),
            // out[5] / out[6] = the guide offer with guides_hired 1 (offer count, first offer): guide Hamous 61 as the
            // original, with merc 1 in slot 0 (guide_wait 40: the chance passes always).
            let o = std::slice::from_raw_parts_mut(out as *mut u8, 7);
            let rec = w.profiles.get(68 * 0x5A..69 * 0x5A).unwrap_or(&[]);
            o[0] = rec.iter().filter(|&&b| b != 0).count().min(255) as u8;
            let ids: Vec<usize> = crate::aimgrid::merc_ids(w.profiles.len() / 0x5A, ja1logic::dg_mercs_on()).collect();
            o[1] = ids.contains(&68) as u8;
            o[2] = ids.len() as u8;
            let mut host = crate::play::PlayHost::new(1);
            o[3] = crate::play::Session::new(&mut w.clone(), &mut host).aim_refusal(68) as u8;
            o[4] = ja1logic::has_profile(68) as u8;
            let mut g = w.clone();
            g.soldiers[0x179] = 1;
            g.soldiers[0x182] = 1;
            g.soldiers[0x183] = 40;
            g.soldiers[0x200 + 0x182] = 0;
            g.guides_hired = 1;
            g.guide_wait = 40;
            let mut host = crate::play::PlayHost::new(1);
            host.guide_yes = true;
            crate::play::Session::new(&mut g, &mut host).guide_advice();
            o[5] = host.offers.len() as u8;
            o[6] = host.offers.first().copied().unwrap_or(0xFF) as u8;
            return 0;
        }
        if mode == 5 {
            // The other is_aim_merc swaps of ac5ad5f7. out[0] / out[1] = how often ReviveRoll? (aim.rs revive_roll, op
            // 76) lets slot 0 get up in 200 seeds as Postie (70) / as merc 1 with the same bytes (natives get +40 %,
            // so mod off 70 gets up more often; mod on both equal); out[2] = CountLiveMercs (sighting::live_count)
            // with Postie alone in slot 0 (mod on 1, mod off 0).
            let o = std::slice::from_raw_parts_mut(out as *mut u8, 3);
            for (i, p) in [70u8, 1].iter().enumerate() {
                let mut up = 0;
                for seed in 1..=200u32 {
                    let mut w = w.clone();
                    let r = &mut w.soldiers[..0x200];
                    r[0x179] = *p;
                    r[0x182] = 1;
                    r[0x138] = 1;
                    r[0x188] = 0;
                    r[0x183] = 10;
                    r[0x184] = 60;
                    r[0x185] = 0;
                    r[0x18A] = 100;
                    r[0x18C] = 50;
                    r[0xBA] = 0;
                    for k in 0..7 * 12 {
                        r[k] = 0; // no first-aid kit in hand or pocket
                    }
                    let mut host = crate::play::PlayHost::new(seed);
                    crate::play::Session::new(&mut w, &mut host).revive_roll(0);
                    up += (w.soldiers[0x183] as i8 > 0 && w.soldiers[0x16D] == 0) as u8;
                }
                o[i] = up;
            }
            let mut s = vec![0u8; 8 * 0x200];
            s[0x179] = 70;
            s[0x182] = 1;
            s[0x183] = 40;
            o[2] = crate::sighting::live_count(&s) as u8;
            return 0;
        }
        if mode == 6 {
            // Lines of the mod mercs 67..76 (not 68) as the window reads them: DAY 0..32 (tactical balloon, balloon::quote_text),
            // PST 0 (payroll dismiss, pay_screens' record), PST 1..14 (morning boxes, balloon::say_boxes with the other
            // merc "Fox"). out[48 k + j] = the text length of line j (DAY 0..32, then PST 0..14) of merc 67 + k, capped
            // at 255 (the wait without a voice is 80 ms per byte: 0 = the balloon closes at once). Returns the count of
            // empty lines.
            let o = std::slice::from_raw_parts_mut(out as *mut u8, 480);
            let pst = crate::aim::edt(iso, exe, "PSTQUOTE.EDT");
            let mut empty = 0;
            for k in 0..10usize {
                let p = 67 + k as u8;
                if p as i32 == ja1logic::DG_EMPTY {
                    continue; // Insert #13986: no merc 68
                }
                let mut r = vec![0u8; 0x200];
                r[0x179] = p;
                for j in 0..48usize {
                    let n = if j < 33 {
                        balloon::quote_text(iso, exe, &r, j as i32).len()
                    } else if j == 33 {
                        balloon::record_text(&pst, 15 * p as usize).len()
                    } else {
                        let v = balloon::say_boxes(iso, exe, p, j as i32 - 33, b"Fox", false);
                        v.iter().map(|(_, t)| t.len()).min().unwrap_or(0)
                    };
                    o[48 * k + j] = n.min(255) as u8;
                    empty += (n == 0) as i32;
                }
            }
            return empty;
        }
        if mode == 7 {
            // #43 dg_voices: DAY lines of mercs 0..59 as the window gets them. out[5 (33 p + q)] = 1 when the text
            // (balloon::quote_text) is the DGALT record, 0 when it is the plain DAYQUOTE.EDT record, 2 else; the next
            // 4 bytes = the FNV-1a hash of the voice bytes (sound.rs cat_voice, LE; 0 = none). Returns the count of DG texts.
            let o = std::slice::from_raw_parts_mut(out as *mut u8, 60 * 33 * 5);
            let dir = std::path::Path::new(exe).parent().map(|d| d.to_path_buf()).unwrap_or_default();
            let alt = crate::datacache::read(dir.join("DGALT").join("DAYQUOTE.EDT")).unwrap_or_default();
            let plain = crate::datacache::read(dir.join("EDT").join("DAYQUOTE.EDT")).unwrap_or_default();
            let mut dg = 0;
            for p in 0..60u8 {
                let mut r = vec![0u8; 0x200];
                r[0x179] = p;
                for q in 0..33i32 {
                    let at = 200 * (33 * p as usize + q as usize);
                    let t = balloon::quote_text(iso, exe, &r, q);
                    let dec = |b: &[u8]| crate::aim::decode(b.get(at..at + 200).unwrap_or(&[]));
                    let k = 5 * (33 * p as usize + q as usize);
                    o[k] = if !alt.is_empty() && t == dec(&alt) && alt[at..at + 200].iter().any(|&b| b != 0) {
                        1
                    } else if t == dec(&plain) {
                        0
                    } else {
                        2
                    };
                    dg += (o[k] == 1) as i32;
                    let v = sound::Sound::with_files(iso, exe).voice_probe(13, p as i32, q).map_or(0, |d| {
                        d.iter().fold(0x811C_9DC5u32, |h, &b| (h ^ b as u32).wrapping_mul(0x0100_0193))
                    });
                    o[k + 1..k + 5].copy_from_slice(&v.to_le_bytes());
                }
            }
            return dg;
        }
        if mode == 8 {
            // #43 dg_voices: AIM (14 per merc) then PST (15 per merc) lines of mercs 0..59 as the window gets them:
            // out[5 k] = 1 when the text (aim::edt, the file the A.I.M. screen and the morning boxes read) is the DGALT
            // record, 0 when it is the plain record, 2 else; the next 4 bytes = the FNV-1a of the voice (sound.rs
            // cat_voice with the A / B halves; 0 = none). Returns the count of DG texts.
            let o = std::slice::from_raw_parts_mut(out as *mut u8, 60 * 29 * 5);
            let dir = std::path::Path::new(exe).parent().map(|d| d.to_path_buf()).unwrap_or_default();
            let mut dg = 0;
            let mut k = 0;
            for (file, js, kind) in [("AIMQUOTE.EDT", 14usize, 14), ("PSTQUOTE.EDT", 15, 15)] {
                let got = crate::aim::edt(iso, exe, file);
                let alt = crate::datacache::read(dir.join("DGALT").join(file)).unwrap_or_default();
                let plain = crate::datacache::read(dir.join("EDT").join(file)).unwrap_or_default();
                for p in 0..60usize {
                    for q in 0..js {
                        let at = 200 * (js * p + q);
                        let rec = |b: &[u8]| b.get(at..at + 200).map(|r| r.to_vec());
                        let t = rec(&got);
                        o[k] = if t.is_some() && t == rec(&alt) && alt[at..at + 200].iter().any(|&b| b != 0) {
                            1
                        } else if t == rec(&plain) {
                            0
                        } else {
                            2
                        };
                        dg += (o[k] == 1) as i32;
                        let v = sound::Sound::with_files(iso, exe).voice_probe(kind, p as i32, q as i32).map_or(0, |d| {
                            d.iter().fold(0x811C_9DC5u32, |h, &b| (h ^ b as u32).wrapping_mul(0x0100_0193))
                        });
                        o[k + 1..k + 5].copy_from_slice(&v.to_le_bytes());
                        k += 5;
                    }
                }
            }
            return dg;
        }
        let n = (w.profiles.len() / 0x5A) as i32;
        if n < 77 {
            return n;
        }
        let o = std::slice::from_raw_parts_mut(out as *mut u8, 1800);
        o[..900].copy_from_slice(&recs(&w));
        for k in 0..10 {
            w.profiles[(67 + k) * 0x5A + k] ^= 0xA5;
        }
        w.soldiers[0x179] = 67;
        let s = w.save_bytes();
        if std::fs::write(&path, &s).is_err() {
            return E_ARG;
        }
        crate::sidesave::after_write(&path, &s, &w.profiles, &w.stash_records);
        match crate::world::World::load(iso, exe, &path.to_string_lossy()) {
            Ok(w2) => {
                o[900..].copy_from_slice(&recs(&w2));
                n
            }
            Err(_) => -100,
        }
    })
}


/// strategic.md "The A.I.M. statistics page": the page for `soldiers` (8 x 512 bytes, the team), `accounts` (0xA8
/// bytes, after the ledger recalculation) and `rating` into `screen` (64000 bytes) and `pal` (768 bytes, 6-bit).
/// 0 = done, < 0 = error.
///
/// # Safety
/// `iso`, `exe`: NUL-terminated; the buffers have the sizes above.
#[no_mangle]
pub unsafe extern "C" fn ja1f_aim_stats(iso: *const c_char, exe: *const c_char, soldiers: *const u8, accounts: *const u8,
                                        rating: i32, screen: *mut u8, pal: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if soldiers.is_null() || accounts.is_null() || screen.is_null() || pal.is_null() {
        return E_ARG;
    }
    let (soldiers, accounts, screen, pal) = (soldiers as usize, accounts as usize, screen as usize, pal as usize);
    guard(move || {
        let soldiers = std::slice::from_raw_parts(soldiers as *const u8, 8 * 512);
        let accounts = std::slice::from_raw_parts(accounts as *const u8, 0xA8);
        let (c, d, inv) = match (common(iso), panel::panel_data(iso, exe), invdraw::inv_data(iso, exe)) {
            (Ok(c), Ok(d), Ok(i)) => (c, d, i),
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => return e,
        };
        match aim::stats_page(&inv.main, &d, &c, soldiers, accounts, rating) {
            Some((img, p)) => {
                std::slice::from_raw_parts_mut(screen as *mut u8, 64000).copy_from_slice(&img);
                std::slice::from_raw_parts_mut(pal as *mut u8, 768).copy_from_slice(&p);
                0
            }
            None => E_FILE,
        }
    })
}


/// strategic.md "Button faces": the pressed face of A.I.M. screen button `b` (0..4) drawn over `screen` (64000 bytes,
/// in and out); `view` = the view before the press. Returns 0 or an error code.
///
/// # Safety
/// `iso`, `exe`: NUL-terminated; `screen` has 64000 bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_aim_button(iso: *const c_char, exe: *const c_char, b: i32, view: i32, screen: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if screen.is_null() || !(0..5).contains(&b) {
        return E_ARG;
    }
    let screen = screen as usize;
    guard(move || {
        let screen = std::slice::from_raw_parts_mut(screen as *mut u8, 64000);
        let (c, d) = match (common(iso), panel::panel_data(iso, exe)) {
            (Ok(c), Ok(d)) => (c, d),
            (Err(e), _) | (_, Err(e)) => return e,
        };
        let mut table0 = c.remap[0];
        let mut p = panel::Painter { d: &d, buf: screen, table0: &mut table0, table29: panel::table29(&c) };
        aim::pressed_button(&mut p, b as usize, view as u8, false);
        0
    })
}


/// strategic.md "The salary panel": the panel of team record `k` (0..7) of `soldiers` (8 x 512 bytes) drawn over
/// `screen` (64000 bytes, in and out). Returns 0 or an error code.
///
/// # Safety
/// `iso`, `exe`: NUL-terminated; the buffers have the sizes above.
#[no_mangle]
pub unsafe extern "C" fn ja1f_aim_salary(iso: *const c_char, exe: *const c_char, soldiers: *const u8, k: i32,
                                         screen: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if soldiers.is_null() || screen.is_null() || !(0..8).contains(&k) {
        return E_ARG;
    }
    let (soldiers, screen) = (soldiers as usize, screen as usize);
    guard(move || {
        let soldiers = std::slice::from_raw_parts(soldiers as *const u8, 8 * 512);
        let screen = std::slice::from_raw_parts_mut(screen as *mut u8, 64000);
        let (c, d, inv) = match (common(iso), panel::panel_data(iso, exe), invdraw::inv_data(iso, exe)) {
            (Ok(c), Ok(d), Ok(i)) => (c, d, i),
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => return e,
        };
        let k = k as usize;
        let mut table0 = c.remap[0];
        let mut p = panel::Painter { d: &d, buf: screen, table0: &mut table0, table29: panel::table29(&c) };
        aim::salary_panel(&mut p, &inv, k, &aim::salary_values(&soldiers[k * 512..]));
        0
    })
}


/// FadePalette? 0x52908: the fade levels of the palette `pal` (768 bytes) over `n` steps from level `from` to
/// `to` (0..256), each level 768 bytes, one per vertical retrace; returns the level count, or -1 on a bad call.
///
/// # Safety
/// `pal` points to a 768-byte palette; `out` points to `cap` levels of 768 bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_fade(pal: *const u8, n: i32, from: i32, to: i32, out: *mut u8, cap: i32) -> i32 {
    if pal.is_null() || out.is_null() || n < 1 || cap < 0 {
        return -1;
    }
    // SAFETY: the caller passes a 768-byte palette and cap levels of 768 bytes.
    let p: &[u8; 768] = &*(pal as *const [u8; 768]);
    let levels = office::fade(p, n, from, to);
    let k = levels.len().min(cap as usize);
    let dst = std::slice::from_raw_parts_mut(out, k * 768);
    for (i, lv) in levels.iter().take(k).enumerate() {
        dst[i * 768..(i + 1) * 768].copy_from_slice(lv);
    }
    levels.len() as i32
}


/// aimquote_diff: `aim::quote_text` of profile p, quote q. `state` = the last quote (6 bytes), in and out; profiles = 64 records;
/// text_buf = 128 bytes, in and out. out = text length (u16), text, shared buffer (200), StrReplace target up to its 0.
#[no_mangle]
pub unsafe extern "C" fn ja1f_aim_quote_text(iso_path: *const c_char, exe_path: *const c_char, profiles: *const u8, state: *mut u8, text_buf: *mut u8,
                                             p: i32, q: i32, out: *mut u8, cap: i32) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso_path), cstr(exe_path)) else { return E_ARG };
    if profiles.is_null() || state.is_null() || text_buf.is_null() || out.is_null() || cap < 1 || !(0..64).contains(&p) {
        return E_ARG;
    }
    let (pa, sa, tb, ou) = (profiles as usize, state as usize, text_buf as usize, out as usize);
    guard(move || {
        let quotes = aim::edt(iso, exe, "AIMQUOTE.EDT");
        let lq: &mut [u8; 6] = std::slice::from_raw_parts_mut(sa as *mut u8, 6).try_into().unwrap();
        let prof = std::slice::from_raw_parts(pa as *const u8, 64 * 90);
        let tbuf = std::slice::from_raw_parts_mut(tb as *mut u8, 128);
        let (t, _) = aim::quote_text(&quotes, lq, prof, tbuf, p as usize, q);
        let mut v = (t.len() as u16).to_le_bytes().to_vec();
        v.extend(t);
        let (shared, target) = balloon::quote_buffers();
        v.extend(&shared);
        v.extend(target.iter().take_while(|&&b| b != 0));
        let o = std::slice::from_raw_parts_mut(ou as *mut u8, cap as usize);
        let n = v.len().min(cap as usize);
        o[..n].copy_from_slice(&v[..n]);
        n as i32
    })
}


/// playloop_diff: runs `playloop_run`; out gets its text lines. Returns the bytes written, or E_ARG / E_FILE.
#[no_mangle]
pub unsafe extern "C" fn ja1f_playloop_run(iso_path: *const c_char, exe_path: *const c_char, save: *const c_char, dir: *const c_char,
                                           start: i32, office: *const i32, n_office: i32, tact: *const i32, n_tact: i32,
                                           out: *mut u8, cap: i32) -> i32 {
    let (Some(iso), Some(exe), Some(save), Some(dir)) = (cstr(iso_path), cstr(exe_path), cstr(save), cstr(dir)) else { return E_ARG };
    if out.is_null() || cap < 1 || (n_office > 0 && office.is_null()) || (n_tact > 0 && tact.is_null()) {
        return E_ARG;
    }
    let (oa, ta, ou) = (office as usize, tact as usize, out as usize);
    guard(move || {
        let of: Vec<i32> = if n_office > 0 { std::slice::from_raw_parts(oa as *const i32, n_office as usize).to_vec() } else { Vec::new() };
        let tt: Vec<i32> = if n_tact > 0 { std::slice::from_raw_parts(ta as *const i32, n_tact as usize * 4).to_vec() } else { Vec::new() };
        let text = playloop_run(iso, exe, save, dir, start != 0, of, tt);
        let o = std::slice::from_raw_parts_mut(ou as *mut u8, cap as usize);
        let k = text.len().min(cap as usize);
        o[..k].copy_from_slice(&text.as_bytes()[..k]);
        k as i32
    })
}


/// playloop_diff: the day cycle of PlayLoop 0x4FB94 on the port's real steps (`day_steps`, `day_enter`, `abort_day`,
/// `continue_day`, `game_end`). `office` = the results of OfficeScreen (4 Sleep, 7 Leave; no entry left = 7); `tact` =
/// the results of TacticalLoop as (kind 0 normal / 1 restart / 2 abort, end code, day-end result, mark); no entry left =
/// a normal end. Day-end result 2, 3 or 4 sets the state that makes the real day's verdict stop the game with that code.
fn playloop_run(iso: &str, exe: &str, save: &str, dir: &str, start: bool, office: Vec<i32>, tact: Vec<i32>) -> String {
    use std::cell::RefCell;
    use std::rc::Rc;
    let dirp = std::path::PathBuf::from(dir);
    let mark_at = 59 * 0x5A + 0x59;
    let new_play = |seed: u32| {
        let mut p = play::Play::new(seed);
        p.files = Some((iso.to_string(), exe.to_string()));
        p.day.save_dir = Some(dirp.clone());
        p.day.trace = Some(Vec::new());
        p.host.day_phase = false;
        p
    };
    let mut w = match world::World::load(iso, exe, save) {
        Ok(w) => w,
        Err(e) => return format!("load error {}\n", e),
    };
    let mut p = new_play(1);
    let fin = |p: &mut play::Play, end: &str, m: Option<String>| {
        let mut t = p.day.trace.take().unwrap_or_default().join("\n");
        t.push('\n');
        if let Some(m) = m {
            t.push_str(&format!("error {}\n", m));
        }
        t.push_str(end);
        t.push('\n');
        t
    };
    if start {
        // The save folder as the Continue prompt finds it: the two day files and QUICK.SAV of the same day. Marks 1
        // (the office file), 2 (the day file), 3 (the quick save) tell them apart.
        w.profiles[mark_at] = 1;
        let _ = std::fs::write(dirp.join("OFFICE.SAV"), w.save_bytes());
        w.profiles[mark_at] = 2;
        p.day.trace = None;
        p.day_enter(&mut w, iso, exe).ok();
        w.profiles[mark_at] = 3;
        if let Err(m) = p.quick_save(&mut w) {
            return format!("quick save error {}\n", m);
        }
        let mut q = new_play(1);
        if let Err(m) = q.continue_day(&mut w, iso, exe) {
            return fin(&mut q, "stop", Some(m));
        }
        p = q;
    } else {
        // PlayLoop with EAX 0 starts at the office.
        p.left = true;
        p.day.from_office = true;
        let _ = std::fs::write(dirp.join("QUICK.SAV"), b"old");
    }
    let t0 = match common(iso) {
        Ok(c) => c.remap[0],
        Err(e) => return format!("common error {}\n", e),
    };
    p.host.eod = Some(eod::EodHost::new(iso, exe, t0, None));
    p.host.sunrise = Some(sunrise::Sunrise::new(iso, exe, t0));
    let of = Rc::new(RefCell::new(std::collections::VecDeque::from(office)));
    let of2 = of.clone();
    p.host.office_win = Some(Box::new(move |_w: &mut world::World, _s: &mut u32| -> i32 {
        if of2.borrow_mut().pop_front().unwrap_or(7) == 7 { 2 } else { 0 }
    }));
    let mut ops = tact.chunks(4).map(|c| (c[0], c[1], c[2], c[3])).collect::<std::collections::VecDeque<_>>();
    let mut tactical = start;
    loop {
        if !tactical {
            p.day_steps(&mut w);
            if p.day.game_over.is_some() {
                if let Err(m) = p.game_end(&mut w, iso, exe) {
                    return fin(&mut p, "stop", Some(m));
                }
                if p.day.exit_text.is_some() {
                    return fin(&mut p, "exit", None);
                }
                return fin(&mut p, "return", None);
            }
            if p.day.to_menu {
                return fin(&mut p, "return", None);
            }
            p.left = false;
            p.day.map_open = false;
            if let Err(m) = p.day_enter(&mut w, iso, exe) {
                return fin(&mut p, "stop", Some(m));
            }
        }
        tactical = false;
        // TacticalLoop returned: one result after the other until the day ended or was aborted.
        loop {
            let (kind, code, dayend, mark) = ops.pop_front().unwrap_or((0, 0, 0, 0));
            w.profiles[mark_at] = mark as u8;
            match kind {
                1 => {
                    if let Err(m) = p.abort_day(&mut w, true) {
                        return fin(&mut p, "stop", Some(m));
                    }
                }
                2 => {
                    if let Err(m) = p.abort_day(&mut w, false) {
                        return fin(&mut p, "stop", Some(m));
                    }
                    break;
                }
                _ => {
                    w.update.leave_reason = code as _;
                    match dayend {
                        // day_verdict (gate_endings): day 60 with 4 bad days in a row before it: 2.
                        2 => {
                            w.day = 60;
                            w.accounts[0x9B] = 4;
                        }
                        // day_verdict: the tree blight runs and no owned sector has trees: 3.
                        3 => {
                            w.story[0xA] = 1;
                            for n in 0..60 {
                                w.sector_state[9 * n + 6] = 0;
                            }
                        }
                        // day_verdict: the home sector is not owned: 4.
                        4 => w.sector_state[9 * 0x3B] &= !1,
                        _ => {}
                    }
                    p.left = true;
                    break;
                }
            }
        }
    }
}


/// menu_diff: the main menu, Set Difficulty and Set Quick-Save Mode (GameMain 0x4FFEC, NewGameSetup 0x4F548,
/// SetQuickSaveMode 0x4F898) on a tape of (x, y, left, key byte or -1, second key byte or -1) polls. `cont` = the file
/// test of the program start, the first row comes from `cont` (MainMenu(0x9609C)). out gets text lines: "poll N", the draw calls, "choice K", "game D Q", "exit".
/// Returns the bytes written, or E_ARG / E_FILE.
#[no_mangle]
pub unsafe extern "C" fn ja1f_menu_run(iso_path: *const c_char, exe_path: *const c_char, dir: *const c_char, cont: i32, tape: *const i32,
                                       n: i32, out: *mut u8, cap: i32) -> i32 {
    let (Some(iso), Some(exe), Some(dir)) = (cstr(iso_path), cstr(exe_path), cstr(dir)) else { return E_ARG };
    if tape.is_null() || out.is_null() || n < 1 || cap < 1 {
        return E_ARG;
    }
    let (ta, ou) = (tape as usize, out as usize);
    guard(move || {
        let tape = std::slice::from_raw_parts(ta as *const i32, n as usize * 5);
        let mut m = match menu::Menu::new(iso, exe, Some(std::path::PathBuf::from(dir))) {
            Ok(m) => m,
            Err(e) => return e,
        };
        m.cont = cont != 0;
        m.trace = Some(vec![]);
        m.open(cont);
        let mut text = String::new();
        let flush = |m: &mut menu::Menu, t: &mut String| {
            for l in m.trace.as_mut().unwrap().drain(..) {
                t.push_str(&l);
                t.push('\n');
            }
        };
        flush(&mut m, &mut text);
        let mut keys = std::collections::VecDeque::new();
        for (i, t) in tape.chunks(5).enumerate() {
            text.push_str(&format!("poll {}\n", i));
            keys.clear();
            if t[3] >= 0 {
                keys.push_back(t[3] as u8);
                if t[3] == 0 {
                    keys.push_back(t[4] as u8);
                }
            }
            let mut o = m.poll(t[0], t[1], t[2] & 1 != 0, &mut keys);
            // WaitLeftUp in the same poll: the button comes up at the same point.
            if m.waiting() {
                let mut none = std::collections::VecDeque::new();
                let (x, y) = m.warp.unwrap_or((t[0], t[1]));
                let warp = m.warp;
                o = m.poll(x, y, false, &mut none);
                m.warp = m.warp.or(warp);
            }
            flush(&mut m, &mut text);
            match o {
                Some(menu::Outcome::NewGame(d, q)) => {
                    text.push_str(&format!("game {} {}\n", d, q));
                    m.reopen();
                }
                Some(menu::Outcome::Continue) => {
                    text.push_str("game\n");
                    m.reopen();
                }
                Some(menu::Outcome::Exit) => {
                    text.push_str("exit\n");
                    break;
                }
                None => {}
            }
            flush(&mut m, &mut text);
        }
        let b = text.as_bytes();
        let k = b.len().min(cap as usize);
        std::slice::from_raw_parts_mut(ou as *mut u8, k).copy_from_slice(&b[..k]);
        k as i32
    })
}


/// allmove_diff: the loop of AllMoveTraverse? 0x1CFEC (drag.rs) on a tape.
/// state (in): tile, press x, press y, cursor value, cursor tile, combat, locked, shift, alt, confirm, move result;
/// (out, index 11..): value, cursor tile, end code (0 refused, 1 traverse, 2 no edge, 3 walk), direction, all,
/// marker (kind, tile, blink, life; 0 when none), MoveMercTo marker, sneak, b177, alt, squad.
/// tape rows of 5: x, y, buttons, left after WaitRightUp, edge answer. soldier: a 512-byte record (press_fields runs on it).
/// out: rows of 4 (kind 1 edge dir; 2 redraw value x y, then 5 tile; 3 refuse; 4 wait right; 6 value at a poll).
/// Returns the number of log rows; polls used are written to state[26].
#[no_mangle]
pub unsafe extern "C" fn ja1f_drag_run(state: *mut i32, tape: *const i32, n: i32, soldier: *mut u8, out: *mut i32, cap: i32) -> i32 {
    if state.is_null() || tape.is_null() || soldier.is_null() || out.is_null() || n < 1 || cap < 1 {
        return E_ARG;
    }
    let (st, ta, so, ou) = (state as usize, tape as usize, soldier as usize, out as usize);
    guard(move || {
        let st = std::slice::from_raw_parts_mut(st as *mut i32, 27);
        let tape = std::slice::from_raw_parts(ta as *const i32, n as usize * 5);
        let rec = std::slice::from_raw_parts_mut(so as *mut u8, 512);
        let out = std::slice::from_raw_parts_mut(ou as *mut i32, cap as usize * 4);
        struct H<'a> {
            out: &'a mut [i32],
            used: usize,
            edge: bool,
            tile: i32,
        }
        impl H<'_> {
            fn row(&mut self, r: [i32; 4]) {
                let i = self.used * 4;
                if i + 4 <= self.out.len() {
                    self.out[i..i + 4].copy_from_slice(&r);
                    self.used += 1;
                }
            }
        }
        impl drag::Host for H<'_> {
            fn edge(&mut self, dir: u8) -> bool {
                self.row([1, dir as i32, 0, 0]);
                self.edge
            }
            fn redraw(&mut self, value: u8, x: i32, y: i32) {
                self.row([2, value as i32, x, y]);
                self.row([5, self.tile, 0, 0]);
            }
            fn refuse(&mut self) {
                self.row([3, 0, 0, 0]);
            }
        }
        drag::press_fields(rec);
        let mut d = drag::Drag::new(st[0], (st[1], st[2]), st[3] as u8, st[4]);
        let mut h = H { out, used: 0, edge: false, tile: st[0] };
        let (combat, locked) = (st[5] != 0, st[6] != 0);
        let (mut end, mut polls) = (None, 0);
        'tape: for t in tape.chunks(5) {
            polls += 1;
            h.edge = t[4] != 0;
            h.row([6, d.value as i32, 0, 0]);
            if let Some(e) = d.poll(t[0], t[1], t[2] as u8, combat, locked, &mut h) {
                end = Some(e);
                break;
            }
            if d.waiting() {
                h.row([4, 0, 0, 0]);
                if let Some(e) = d.poll(t[0], t[1], t[3] as u8 & 1, combat, locked, &mut h) {
                    end = Some(e);
                    break 'tape;
                }
            }
        }
        st[26] = polls;
        st[11] = d.value as i32;
        st[12] = d.cursor_tile;
        let (code, dir, all) = match end {
            Some(drag::End::Refused) => (0, 0, 0),
            Some(drag::End::Traverse(v)) => (1, v as i32, 0),
            Some(drag::End::NoEdge) => (2, 0, 0),
            Some(drag::End::Walk { all }) => (3, 0, all as i32),
            None => (-1, 0, 0),
        };
        st[13] = code;
        st[14] = dir;
        st[15] = all;
        if code == 3 {
            let mut c = cursor::CursorState::default();
            let a = drag::move_args(st[7], st[8], all);
            if drag::all_marker(all != 0, st[10]) {
                cursor::marker_set(&mut c, 0x0F, st[0]);
                st[16..20].copy_from_slice(&[c.marker_kind, c.marker_tile, c.marker_blink, c.marker_life]);
            }
            st[20..25].copy_from_slice(&[a.0, a.1, a.2, a.3, a.4]);
        }
        h.used as i32
    })
}


/// confirm_diff: `confirm::run` on `screen` (320 x 200, also the screen at the end). `rows` = wait, yes, no (-1 = none);
/// `iv` = number for the row texts (-1 = none), office, restore flag, mouse flag, mouse x, mouse y, answer. `due` and
/// `stop` = the answers of the frame timer and of KeyOrClick, `n` bytes each (past the end: 1). `shots` gets the box
/// at the input, then each picture shown (64000 bytes each, at most `cap`). `log`: rows of 3 (1 sound slot loop;
/// 2 warp x y; 3 ask; 4 show; 5 stop sounds; 6 due; 7 poll). Returns the row count, or below 0; iv[6] = the answer.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn ja1f_confirm(iso: *const c_char, exe: *const c_char, arc: *const c_char, text: *const c_char,
                                      rows: *const i32, iv: *mut i32, due: *const u8, stop: *const u8, n: i32,
                                      screen: *mut u8, shots: *mut u8, cap: i32, log: *mut i32, nlog: i32) -> i32 {
    let (Some(iso), Some(exe), Some(arc)) = (cstr(iso), cstr(exe), cstr(arc)) else { return E_ARG };
    if text.is_null() || rows.is_null() || iv.is_null() || due.is_null() || stop.is_null() || screen.is_null()
        || shots.is_null() || log.is_null() || n < 0 || cap < 1 || nlog < 1 {
        return E_ARG;
    }
    let text = std::ffi::CStr::from_ptr(text).to_bytes().to_vec();
    let (ro, ivp, du, st, sc, sh, lo) = (rows as usize, iv as usize, due as usize, stop as usize, screen as usize,
                                         shots as usize, log as usize);
    guard(move || {
        struct H<'a> { due: &'a [u8], stop: &'a [u8], kd: usize, ks: usize, shots: &'a mut [u8], ns: usize, log: &'a mut [i32],
                       nl: usize, answer: bool }
        impl H<'_> {
            fn row(&mut self, r: [i32; 3]) {
                if self.nl + 3 <= self.log.len() {
                    self.log[self.nl..self.nl + 3].copy_from_slice(&r);
                    self.nl += 3;
                }
            }
            fn shot(&mut self, img: &[u8]) {
                if (self.ns + 1) * 64000 <= self.shots.len() {
                    self.shots[self.ns * 64000..(self.ns + 1) * 64000].copy_from_slice(img);
                    self.ns += 1;
                }
            }
        }
        impl confirm::Host for H<'_> {
            fn sound(&mut self, slot: i32, sound_loop: i32) { self.row([1, slot, sound_loop]); }
            fn warp(&mut self, at: (i32, i32)) { self.row([2, at.0, at.1]); }
            fn ask(&mut self, imgs: &[Vec<u8>], _wait: Option<&sanim::Anim>) -> bool {
                self.row([3, 0, 0]);
                self.shot(&imgs[0]);
                self.answer
            }
            fn due(&mut self, _ms: u32) -> bool {
                let v = self.due.get(self.kd).copied().unwrap_or(1) != 0;
                self.kd += 1;
                self.row([6, v as i32, 0]);
                v
            }
            fn show(&mut self, img: &[u8]) {
                self.row([4, 0, 0]);
                self.shot(img);
            }
            fn stopped(&mut self) -> bool {
                let v = self.stop.get(self.ks).copied().unwrap_or(1) != 0;
                self.ks += 1;
                self.row([7, v as i32, 0]);
                v
            }
            fn stop_sounds(&mut self) { self.row([5, 0, 0]); }
        }
        let n = n as usize;
        let rows = std::slice::from_raw_parts(ro as *const i32, 3);
        let iv = std::slice::from_raw_parts_mut(ivp as *mut i32, 7);
        let screen = std::slice::from_raw_parts_mut(sc as *mut u8, 64000);
        let number = (iv[0] >= 0).then_some(iv[0]);
        let load = |r: i32| -> Result<Option<sanim::Anim>, i32> {
            // Only the "Destination" rows hold a sector number in their text.
            let number = if matches!(r, 7 | 13 | 15 | 17) { number } else { None };
            if r < 0 { Ok(None) } else { sanim::load(iso, exe, arc, r, number).map(Some) }
        };
        let (wait, yes, no) = match (load(rows[0]), load(rows[1]), load(rows[2])) {
            (Ok(a), Ok(b), Ok(c)) => (a, b, c),
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => return e,
        };
        let c = confirm::Confirm {
            iso: iso.to_string(), exe: exe.to_string(), text, panel: if iv[1] != 0 { "PANEL_B.PCC" } else { "PANEL_P.PCC" },
            wait, yes, no, flags: confirm::Flags { restore: iv[2] != 0, mouse: iv[3] != 0 },
            under: screen.to_vec(), mouse: (iv[4], iv[5]),
        };
        let mut h = H {
            due: std::slice::from_raw_parts(du as *const u8, n), stop: std::slice::from_raw_parts(st as *const u8, n),
            kd: 0, ks: 0, shots: std::slice::from_raw_parts_mut(sh as *mut u8, cap as usize * 64000), ns: 0,
            log: std::slice::from_raw_parts_mut(lo as *mut i32, nlog as usize * 3), nl: 0, answer: iv[6] != 0,
        };
        match confirm::run(&c, &mut h) {
            Ok((yes, end)) => {
                iv[6] = yes as i32;
                screen.copy_from_slice(&end);
                (h.nl / 3) as i32
            }
            Err(e) => e,
        }
    })
}


/// confirm_diff: the key table of the wait 0x2538C for key byte `c`: 1 yes, 0 no, -1 no answer.
#[no_mangle]
pub extern "C" fn ja1f_question_key(c: u8) -> i32 {
    question::key_answer(c).map_or(-1, |y| y as i32)
}


/// flipin_diff: AssignPanelFlipIn? 0x47B68. `screen`: 64000 bytes (read), `panel`: 64000 bytes (written), `frames`: `cap`
/// x 64000 bytes, `ms`: `cap` i32, `sfx`: 4 `cap` i32 (slot -1 = none), `ptr`: `cap` i32 (the pointer of each step: -1
/// hidden, else the shape). Returns the step count.
///
/// # Safety
/// The paths are C strings; the buffers hold the sizes above.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn ja1f_flipin(iso: *const c_char, exe: *const c_char, screen: *const u8, panel: *mut u8, acc: *const u8,
                                     acc_len: usize, frames: *mut u8, ms: *mut i32, sfx: *mut i32, cap: usize, ptr: *mut i32) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if screen.is_null() || panel.is_null() || acc.is_null() || frames.is_null() || ms.is_null() || sfx.is_null() || ptr.is_null() {
        return E_ARG;
    }
    let (sc, pa, ac, fr, mi, sf, pt) = (screen as usize, panel as usize, acc as usize, frames as usize, ms as usize, sfx as usize,
                                        ptr as usize);
    guard(move || {
        let mut map = mapui::MapUi::new(iso, exe, 1);
        let screen = std::slice::from_raw_parts(sc as *const u8, 64000);
        let panel = std::slice::from_raw_parts_mut(pa as *mut u8, 64000);
        let acc = std::slice::from_raw_parts(ac as *const u8, acc_len);
        let steps = match map.flipin_test(screen, panel, acc) {
            Ok(s) => s,
            Err(e) => return e,
        };
        if steps.len() > cap {
            return E_ARG;
        }
        for (k, (img, m, s, p)) in steps.iter().enumerate() {
            std::slice::from_raw_parts_mut((fr + k * 64000) as *mut u8, 64000).copy_from_slice(img);
            *(mi as *mut i32).add(k) = *m as i32;
            *(pt as *mut i32).add(k) = *p;
            let (a, b, c, d) = s.unwrap_or((-1, 0, 0, 0));
            for (o, v) in [a, b, c, d].into_iter().enumerate() {
                *(sf as *mut i32).add(k * 4 + o) = v;
            }
        }
        steps.len() as i32
    })
}


/// flipin_diff: a plain PlayFlipAnim 0x51264 of the port, `MapUi::flip_test`. `screen`: 64000 bytes (read), `frames`:
/// `cap` x 64000 bytes, `ms`: `cap` i32, `sfx`: 4 `cap` i32 (slot -1 = none). Returns the step count.
///
/// # Safety
/// The paths are C strings; the buffers hold the sizes above.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn ja1f_flip_steps(iso: *const c_char, exe: *const c_char, screen: *const u8, kind: i32, frames: *mut u8,
                                         ms: *mut i32, sfx: *mut i32, cap: usize) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if screen.is_null() || frames.is_null() || ms.is_null() || sfx.is_null() {
        return E_ARG;
    }
    let (sc, fr, mi, sf) = (screen as usize, frames as usize, ms as usize, sfx as usize);
    guard(move || {
        let mut map = mapui::MapUi::new(iso, exe, 1);
        let screen = std::slice::from_raw_parts(sc as *const u8, 64000);
        let steps = match map.flip_test(screen, kind) {
            Ok(s) => s,
            Err(e) => return e,
        };
        if steps.len() > cap {
            return E_ARG;
        }
        for (k, (img, m, s)) in steps.iter().enumerate() {
            std::slice::from_raw_parts_mut((fr + k * 64000) as *mut u8, 64000).copy_from_slice(img);
            *(mi as *mut i32).add(k) = *m as i32;
            let (a, b, c, d) = s.unwrap_or((-1, 0, 0, 0));
            for (o, v) in [a, b, c, d].into_iter().enumerate() {
                *(sf as *mut i32).add(k * 4 + o) = v;
            }
        }
        steps.len() as i32
    })
}


/// aimshow_diff: ShowAimScreen 0x1FEB0. `profiles`: 60 records, `soldiers`: 8 records, `accounts`: the accounts block,
/// `view`: 0 bio, 1 gear; `screen`: 64000 bytes, `pal`: 768 bytes. Returns the mode, with P in bits 8 up.
///
/// # Safety
/// The paths are C strings; the buffers hold the sizes above.
#[no_mangle]
pub unsafe extern "C" fn ja1f_aim_show(iso: *const c_char, exe: *const c_char, profiles: *const u8, soldiers: *const u8,
                                       accounts: *const u8, acc_len: usize, view: i32, screen: *mut u8, pal: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if profiles.is_null() || soldiers.is_null() || accounts.is_null() || screen.is_null() || pal.is_null() {
        return E_ARG;
    }
    let (pr, so, ac, sc, pa) = (profiles as usize, soldiers as usize, accounts as usize, screen as usize, pal as usize);
    guard(move || {
        let Ok(mut w) = world::World::new_game(iso, exe, 1, 0) else { return E_FILE };
        w.profiles[..60 * 0x5A].copy_from_slice(std::slice::from_raw_parts(pr as *const u8, 60 * 0x5A));
        w.soldiers[..8 * aim::SOLDIER].copy_from_slice(std::slice::from_raw_parts(so as *const u8, 8 * aim::SOLDIER));
        let n = w.accounts.len().min(acc_len);
        w.accounts[..n].copy_from_slice(std::slice::from_raw_parts(ac as *const u8, n));
        let screen = std::slice::from_raw_parts_mut(sc as *mut u8, 64000);
        let pal = std::slice::from_raw_parts_mut(pa as *mut u8, 768);
        match aim::show_test(iso, exe, &mut w, view as u8, screen, pal) {
            Ok(r) => r,
            Err(e) => e,
        }
    })
}


/// aimpage_diff: the A.I.M. page of profile `pi` (`aim::page_test`) on `screen`. Returns the mode byte or below 0.
#[no_mangle]
pub unsafe extern "C" fn ja1f_aim_page(iso: *const c_char, exe: *const c_char, profiles: *const u8, soldiers: *const u8,
                                       pi: i32, view: i32, screen: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if profiles.is_null() || soldiers.is_null() || screen.is_null() || !(0..60).contains(&pi) {
        return E_ARG;
    }
    let (pr, so, sc) = (profiles as usize, soldiers as usize, screen as usize);
    guard(move || {
        let profiles = std::slice::from_raw_parts(pr as *const u8, 60 * 0x5A);
        let soldiers = std::slice::from_raw_parts(so as *const u8, 8 * aim::SOLDIER);
        let screen = std::slice::from_raw_parts_mut(sc as *mut u8, 64000);
        match aim::page_test(iso, exe, profiles, soldiers, pi as usize, view as u8, screen) {
            Ok(m) => m as i32,
            Err(e) => e,
        }
    })
}


/// aimface_diff: `aim::face_click_test`. `profiles` (60 × 0x5A) and `accounts` (0xA8) are read and written back;
/// `out` gets the script lines (newline-separated, NUL-terminated, `out_len` bytes). Returns the page mode or below 0.
#[no_mangle]
pub unsafe extern "C" fn ja1f_aim_face_click(iso: *const c_char, exe: *const c_char, profiles: *mut u8, soldiers: *const u8,
                                             accounts: *mut u8, mode: i32, sub: i32, out: *mut u8, out_len: i32) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if profiles.is_null() || soldiers.is_null() || accounts.is_null() || out.is_null() || out_len < 1 {
        return E_ARG;
    }
    let (pr, so, ac, o) = (profiles as usize, soldiers as usize, accounts as usize, out as usize);
    guard(move || {
        let profiles = std::slice::from_raw_parts_mut(pr as *mut u8, 60 * 0x5A);
        let soldiers = std::slice::from_raw_parts(so as *const u8, 8 * aim::SOLDIER);
        let accounts = std::slice::from_raw_parts_mut(ac as *mut u8, 0xA8);
        let out = std::slice::from_raw_parts_mut(o as *mut u8, out_len as usize);
        match aim::face_click_test(iso, exe, profiles, soldiers, accounts, mode as u8, sub as u8) {
            Ok((m, lines)) => {
                let t = lines.join("\n");
                let n = t.len().min(out.len() - 1);
                out[..n].copy_from_slice(&t.as_bytes()[..n]);
                out[n] = 0;
                m as i32
            }
            Err(e) => e,
        }
    })
}


/// funds_diff: `aim::count_test`. `boxes` may be null: no pictures.
#[no_mangle]
pub unsafe extern "C" fn ja1f_aim_count(iso: *const c_char, exe: *const c_char, balance: i32, amount: i32, max: i32,
                                        values: *mut i32, waits: *mut u8, boxes: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if values.is_null() || waits.is_null() || max < 0 {
        return E_ARG;
    }
    let (va, wa, bo) = (values as usize, waits as usize, boxes as usize);
    guard(move || {
        let n = max as usize;
        let boxes: &mut [u8] = if bo == 0 { &mut [] } else { std::slice::from_raw_parts_mut(bo as *mut u8, n.max(1) * aim::FUNDS_PART) };
        match aim::count_test(iso, exe, balance, amount, std::slice::from_raw_parts_mut(va as *mut i32, n),
                              std::slice::from_raw_parts_mut(wa as *mut u8, n), boxes) {
            Ok(k) => k as i32,
            Err(e) => e,
        }
    })
}


/// 0x50908 (balloon::talk_box): out = up to 9 screens. `wait` = the wait in ms. Returns the screen count.
#[no_mangle]
pub unsafe extern "C" fn ja1f_talk_box(iso: *const c_char, exe: *const c_char, x0: i32, y0: i32, p: i32, nick: *const c_char, sub: i32,
                                       text: *const c_char, screen: *const u8, out: *mut u8, wait: *mut u32) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if nick.is_null() || text.is_null() || screen.is_null() || out.is_null() || wait.is_null() {
        return E_ARG;
    }
    let (nick, text) = (CStr::from_ptr(nick).to_bytes(), CStr::from_ptr(text).to_bytes().to_vec());
    let scr = std::slice::from_raw_parts(screen, 64000);
    match balloon::talk_box(iso, exe, x0, y0, p as u8, nick, sub != 0, text, scr) {
        Ok((v, w)) => {
            for (n, f) in v.iter().enumerate() {
                std::slice::from_raw_parts_mut(out.add(n * 64000), 64000).copy_from_slice(f);
            }
            *wait = w;
            v.len() as i32
        }
        Err(e) => e,
    }
}


/// MainMenu 0x4FDF4: the screen after Menu::open(row): out = 64000 pixels, pal = 768 VGA bytes (the palette of the last
/// fade), first = 768 bytes of the first fade, warp = mouse x, y.
#[no_mangle]
pub unsafe extern "C" fn ja1f_main_menu(iso_path: *const c_char, exe_path: *const c_char, row: i32, out: *mut u8, pal: *mut u8, first: *mut u8,
                                        warp: *mut i32) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso_path), cstr(exe_path)) else { return E_ARG };
    if out.is_null() || pal.is_null() || first.is_null() || warp.is_null() {
        return E_ARG;
    }
    let (ou, pa, fi, wa) = (out as usize, pal as usize, first as usize, warp as usize);
    guard(move || {
        let mut m = match menu::Menu::new(iso, exe, None) {
            Ok(m) => m,
            Err(e) => return e,
        };
        m.fades.clear();
        m.open(row);
        std::slice::from_raw_parts_mut(ou as *mut u8, 64000).copy_from_slice(&m.buf);
        std::slice::from_raw_parts_mut(pa as *mut u8, 768).copy_from_slice(&m.pal);
        std::slice::from_raw_parts_mut(fi as *mut u8, 768).copy_from_slice(&m.fades[0].1);
        let (x, y) = m.warp.unwrap_or((-1, -1));
        *(wa as *mut i32) = x;
        *(wa as *mut i32).add(1) = y;
        0
    })
}


/// The A.I.M. quote box 0x28FB8 as the port does it, for aimtalk_diff. `out` = 5 numbers: boxed, x, y, ms, hold; `name` = 8 bytes, the 0-ended face member.
#[no_mangle]
pub unsafe extern "C" fn ja1f_aim_talk(sub: i32, profile: i32, len: i32, out: *mut i32, name: *mut u8) -> i32 {
    if out.is_null() || name.is_null() || len < 0 {
        return E_ARG;
    }
    let (o, na) = (out as usize, name as usize);
    guard(move || {
        let p = aim::talk_plan(sub != 0, profile as u8, len as usize);
        let v = [p.boxed as i32, p.point.0, p.point.1, p.text_ms as i32, p.hold as i32];
        std::slice::from_raw_parts_mut(o as *mut i32, 5).copy_from_slice(&v);
        let n = std::slice::from_raw_parts_mut(na as *mut u8, 8);
        n.fill(0);
        n[..p.face.len().min(7)].copy_from_slice(&p.face.as_bytes()[..p.face.len().min(7)]);
        0
    })
}


/// ContinueDayPrompt 0x4FF00 as the port does it, for continue_diff. `tape` = the answers (0 or 1), `dir` = the save
/// folder. Out: pal = 768 palette bytes, boxes = 64000 pixels per question asked (at most `max_boxes`), log = the lines
/// `fade N FROM TO`, `flush`, `show`, `ask`, `hide`, `delete` (one 0-ended text). Returns 0 or 1 (the answer) or an error.
#[no_mangle]
pub unsafe extern "C" fn ja1f_continue_prompt(iso: *const c_char, exe: *const c_char, dir: *const c_char, tape: *const i32, n: i32, pal: *mut u8,
                                              boxes: *mut u8, max_boxes: i32, log: *mut u8, log_len: i32) -> i32 {
    let (Some(iso), Some(exe), Some(dir)) = (cstr(iso), cstr(exe), cstr(dir)) else { return E_ARG };
    if tape.is_null() || pal.is_null() || boxes.is_null() || log.is_null() || n < 0 || max_boxes < 0 || log_len <= 0 {
        return E_ARG;
    }
    let (ta, pa, bo, lo) = (tape as usize, pal as usize, boxes as usize, log as usize);
    guard(move || {
        struct Io<'a> {
            iso: &'a str,
            exe: &'a str,
            dir: &'a std::path::Path,
            tape: &'a [i32],
            at: usize,
            boxes: &'a mut [u8],
            lines: Vec<String>,
            err: i32,
        }
        impl quicksave::ContinueIo for Io<'_> {
            fn fade(&mut self, _pal: &[u8; 768], n: i32, from: i32, to: i32) {
                self.lines.push(format!("fade {} {} {}", n, from, to));
            }
            fn flush(&mut self) {
                self.lines.push("flush".into());
            }
            fn show_pointer(&mut self) {
                self.lines.push("show".into());
            }
            fn ask(&mut self, q: (&[u8], &str)) -> bool {
                self.lines.push("ask".into());
                match quicksave::continue_box(self.iso, self.exe, q) {
                    Ok(imgs) => {
                        if let Some(o) = self.boxes.chunks_mut(64000).nth(self.at) {
                            o.copy_from_slice(&imgs[0]);
                        }
                    }
                    Err(e) => self.err = e,
                }
                self.at += 1;
                // Past the end of the tape: a yes, so that a port that asks too often still ends.
                self.tape.get(self.at - 1).is_none_or(|&a| a != 0)
            }
            fn hide_pointer(&mut self) {
                self.lines.push("hide".into());
            }
            fn delete_day_files(&mut self) {
                self.lines.push("delete".into());
                quicksave::delete_day_files(self.dir);
            }
        }
        let p = match quicksave::start_palette(iso, exe) {
            Ok(p) => p,
            Err(e) => return e,
        };
        std::slice::from_raw_parts_mut(pa as *mut u8, 768).copy_from_slice(&p);
        let mut io = Io {
            iso,
            exe,
            dir: std::path::Path::new(dir),
            tape: std::slice::from_raw_parts(ta as *const i32, n as usize),
            at: 0,
            boxes: std::slice::from_raw_parts_mut(bo as *mut u8, max_boxes as usize * 64000),
            lines: Vec::new(),
            err: 0,
        };
        let yes = quicksave::continue_prompt(&p, &mut io);
        if io.err != 0 {
            return io.err;
        }
        let text = io.lines.join("\n");
        let o = std::slice::from_raw_parts_mut(lo as *mut u8, log_len as usize);
        let k = text.len().min(o.len() - 1);
        o[..k].copy_from_slice(&text.as_bytes()[..k]);
        o[k] = 0;
        yes as i32
    })
}


/// ExitToDosPrompt 0x38084 as the port does it, for exitdos_diff: the box over `noise` (64000 pixels) into `out`; when
/// `answer` is yes, question::exit_finish. `line` gets the 0-ended quit line, `seed` is the random seed in and out. Bit 0
/// of the result = the prompt ended the program, bit 1 = day files went, bit 2 = Quick Save ran.
#[no_mangle]
pub unsafe extern "C" fn ja1f_exit_prompt(iso: *const c_char, exe: *const c_char, dir: *const c_char, tactical: i32, answer: i32, seed: *mut u32,
                                          noise: *const u8, out: *mut u8, line: *mut u8, line_len: i32) -> i32 {
    let (Some(iso), Some(exe), Some(dir)) = (cstr(iso), cstr(exe), cstr(dir)) else { return E_ARG };
    if seed.is_null() || noise.is_null() || out.is_null() || line.is_null() || line_len <= 0 {
        return E_ARG;
    }
    let (se, no, ou, li) = (seed as usize, noise as usize, out as usize, line as usize);
    guard(move || {
        let imgs = match question::screens(iso, exe, question::EXIT.0, Some(question::EXIT.1), std::slice::from_raw_parts(no as *const u8, 64000)) {
            Ok(i) => i,
            Err(e) => return e,
        };
        std::slice::from_raw_parts_mut(ou as *mut u8, 64000).copy_from_slice(&imgs[0]);
        if answer == 0 {
            return 0;
        }
        let mut rng = host::Rng::new(*(se as *const u32));
        let mut quick = false;
        let (deleted, l) = question::exit_finish(tactical != 0, Some(std::path::Path::new(dir)), exe, &mut rng, || quick = true);
        *(se as *mut u32) = rng.seed;
        let o = std::slice::from_raw_parts_mut(li as *mut u8, line_len as usize);
        let k = l.len().min(o.len() - 1);
        o[..k].copy_from_slice(&l[..k]);
        o[k] = 0;
        1 | (deleted as i32) << 1 | (quick as i32) << 2
    })
}


/// InitOfficeScreen 0x4ED1C as the port does it: Office::new on the world of `save` with the link byte and the day.
/// out = 64000 pixels, pal = 768 VGA bytes, music = the wanted theme. Returns 0 or an error.
#[no_mangle]
pub unsafe extern "C" fn ja1f_office_init(iso: *const c_char, exe: *const c_char, save: *const c_char, link: i32, day: i32, out: *mut u8,
                                          pal: *mut u8, music: *mut i32) -> i32 {
    let (Some(iso), Some(exe), Some(save)) = (cstr(iso), cstr(exe), cstr(save)) else { return E_ARG };
    if out.is_null() || pal.is_null() || music.is_null() {
        return E_ARG;
    }
    let (ou, pa, mu) = (out as usize, pal as usize, music as usize);
    guard(move || {
        let base = match world(iso, exe, save) {
            Ok(w) => w,
            Err(e) => return e,
        };
        let mut w = (*base).clone();
        if let Some(b) = w.accounts.get_mut(0xA3) {
            *b = link as u8;
        }
        w.day = day;
        let o = match office::Office::new(iso, exe, &w) {
            Ok(o) => o,
            Err(e) => return e,
        };
        std::slice::from_raw_parts_mut(ou as *mut u8, 64000).copy_from_slice(&o.picture());
        std::slice::from_raw_parts_mut(pa as *mut u8, 768).copy_from_slice(&o.pal);
        *(mu as *mut i32) = music::with(|m| m.wanted());
        0
    })
}


/// WaitConfirmClick? 0x1C514: walks a tape of polls (mouse x, y, buttons, key: 5 i32 with the mode's map view x, y in the
/// window; view x < 0 = off the map) through cursor::confirm_poll and confirm_end. state = result, cursor tile, item
/// timer, polls used. Returns 0.
#[no_mangle]
pub unsafe extern "C" fn ja1f_confirm_click(tile: i32, c0: i32, r0: i32, tape: *const i32, n: i32, timer0: i32, state: *mut i32) -> i32 {
    if tape.is_null() || state.is_null() || n < 1 {
        return E_ARG;
    }
    let tape = std::slice::from_raw_parts(tape, n as usize * 4);
    let st = std::slice::from_raw_parts_mut(state, 4);
    let (mut cur, mut timer) = (tile, timer0);
    let mut res = -1;
    let mut used = n;
    for (i, t) in tape.chunks(4).enumerate() {
        let under = (t[0] >= 0).then(|| viewmode::tactical_tile(c0, r0, t[0], t[1]));
        if let Some(a) = cursor::confirm_poll(tile, under, t[2] & 1 != 0, t[2] & 2 != 0, t[3] == 27) {
            res = cursor::confirm_end(a, tile, &mut cur, &mut timer) as i32;
            used = i as i32 + 1;
            break;
        }
    }
    st.copy_from_slice(&[res, cur, timer, used]);
    0
}


/// ReadSaveSlotHeaders 0x4DB34: saveslots::Headers::read on `dir`. used = 10 bytes, days = 10 u16, names = 260 bytes.
/// Returns the count of files.
#[no_mangle]
pub unsafe extern "C" fn ja1f_slot_headers(dir: *const c_char, used: *mut u8, days: *mut u16, names: *mut u8) -> i32 {
    let Some(dir) = cstr(dir) else { return E_ARG };
    if used.is_null() || days.is_null() || names.is_null() {
        return E_ARG;
    }
    let h = saveslots::Headers::read(std::path::Path::new(dir));
    for i in 0..10 {
        *used.add(i) = h.used[i] as u8;
        *days.add(i) = h.days[i];
        std::ptr::copy_nonoverlapping(h.names[i].as_ptr(), names.add(26 * i), 26);
    }
    h.used.iter().filter(|u| **u).count() as i32
}


/// confirm_diff: question::go_screen, the map's box after yes (row `row` of `arc` over the screen `base`, 64000 bytes), into
/// `out`. Returns 0 or an error code.
///
/// # Safety
/// `iso`, `exe` and `arc` are C strings, `base` and `out` hold 64000 bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_go_screen(iso: *const c_char, exe: *const c_char, arc: *const c_char, row: i32, number: i32,
                                        base: *const u8, out: *mut u8) -> i32 {
    let (Some(iso), Some(exe), Some(arc)) = (cstr(iso), cstr(exe), cstr(arc)) else { return E_ARG };
    let base = std::slice::from_raw_parts(base, 64000);
    let go = match sanim::load(iso, exe, arc, row, (number >= 0).then_some(number)) {
        Ok(a) => a,
        Err(c) => return c,
    };
    match question::go_screen(iso, exe, base, &go) {
        Ok(img) => {
            std::ptr::copy_nonoverlapping(img.as_ptr(), out, 64000);
            0
        }
        Err(c) => c,
    }
}


/// The exit branch of the A.I.M. screen as `aim::leave_route` gives it, for aimleave_diff: `soldiers` = 8 records,
/// `answers` = 2 bytes, `out` = up to 8 numbers. The count of numbers, < 0 = error.
///
/// # Safety
/// `soldiers` has 8 records of 0x200 bytes, `answers` 2 bytes, `out` 8 numbers.
#[no_mangle]
pub unsafe extern "C" fn ja1f_aim_leave(soldiers: *const u8, balance: i32, difficulty: i32, answers: *const u8, out: *mut i32) -> i32 {
    if soldiers.is_null() || answers.is_null() || out.is_null() || !(0..3).contains(&difficulty) {
        return E_ARG;
    }
    let (soldiers, answers, out) = (soldiers as usize, answers as usize, out as usize);
    guard(move || {
        let s = std::slice::from_raw_parts(soldiers as *const u8, 8 * 0x200);
        let a = std::slice::from_raw_parts(answers as *const u8, 2);
        let r = aim::leave_route(s, balance, difficulty as u8, &[a[0] != 0, a[1] != 0]);
        std::slice::from_raw_parts_mut(out as *mut i32, r.len()).copy_from_slice(&r);
        r.len() as i32
    })
}


/// Record `pi` of EDT/BIOQUOTE.EDT as the A.I.M. page reads it (LoadBioQuoteEdt 0x234E0). Returns its length.
///
/// # Safety
/// The paths are C strings, `out` holds 320 bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_aim_bio(iso: *const c_char, exe: *const c_char, pi: i32, out: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    let bio = aim::edt(iso, exe, "BIOQUOTE.EDT");
    let rec = aim::bio_record(&bio, pi as usize);
    if rec.is_empty() {
        return 0;
    }
    std::slice::from_raw_parts_mut(out, 320).copy_from_slice(rec);
    320
}


/// iso::game_file (OpenCDFile 0x38304): the bytes of `name`. Returns the length, -1 when no source holds it.
///
/// # Safety
/// The strings are C strings, `out` holds `cap` bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_game_file(iso: *const c_char, exe: *const c_char, name: *const c_char, out: *mut u8,
                                        cap: i32) -> i32 {
    // sweeprows_diff changes the game folder between calls (the game never does): each call checks the disk again
    // (datacache checks a cached file at most once per 5 s, Insert #15454 part 3).
    crate::datacache::recheck();
    let (Some(iso), Some(exe), Some(name)) = (cstr(iso), cstr(exe), cstr(name)) else { return E_ARG };
    let Ok(mut i) = iso::Iso::open(iso) else { return E_FILE };
    let Ok(b) = iso::game_file(Some(exe), &mut i, name) else { return -1 };
    let n = b.len().min(cap as usize);
    std::slice::from_raw_parts_mut(out, n).copy_from_slice(&b[..n]);
    b.len() as i32
}

