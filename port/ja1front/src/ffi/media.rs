use crate::*;
use crate::soldier::REC;
use std::ffi::{c_char, CStr};
use super::play_state::TIMER_WORLD;
use super::{cstr, guard};

/// A volume key (sound::volume_key, TacticalKeyHandler 0x13490) on the numbers `music` / `sound` (changed in
/// place). Returns 0 = no AIL call, 1 = XMIDI master volume set, 2 = digital master volume set; `sent` = the value.
///
/// # Safety
/// The pointers must be valid.
#[no_mangle]
pub unsafe extern "C" fn ja1f_volume_key(key: u8, music: *mut i32, sound: *mut i32, sent: *mut i32) -> i32 {
    let mut v = sound::Volumes { music: *music, sound: *sound };
    let r = sound::volume_key(key, &mut v);
    *music = v.music;
    *sound = v.sound;
    match r {
        None => 0,
        Some(sound::MasterSet::Music(x)) => {
            *sent = x;
            1
        }
        Some(sound::MasterSet::Digital(x)) => {
            *sent = x;
            2
        }
    }
}


/// QueueQuote? 0x1B2A4 on the queue fields `q` = slot, event, focus, delay, then tile (2 bytes). `a` = the 5 arguments.
/// Returns -1, or the slot of the pending quote that played first; `q_play` gets the delay at that moment.
///
/// # Safety
/// The pointers must be valid.
#[no_mangle]
pub unsafe extern "C" fn ja1f_queue_quote(q: *mut u8, a: *const i32, q_play: *mut i32) -> i32 {
    let mut w: Box<host::Ja1World> = Box::new(std::mem::zeroed());
    w.quote_slot = *q;
    w.quote_event = *q.add(1);
    w.quote_focus = *q.add(2);
    w.quote_delay = *q.add(3) as i8;
    w.quote_tile = u16::from_le_bytes([*q.add(4), *q.add(5)]);
    let mut played = -1;
    let wp: *mut host::Ja1World = &mut *w;
    play::queue_quote(wp, std::slice::from_raw_parts(a, 5), |w, slot| {
        played = slot;
        *q_play = (*w).quote_delay as i32;
    });
    *q = w.quote_slot;
    *q.add(1) = w.quote_event;
    *q.add(2) = w.quote_focus;
    *q.add(3) = w.quote_delay as u8;
    *q.add(4) = w.quote_tile as u8;
    *q.add(5) = (w.quote_tile >> 8) as u8;
    played
}


#[no_mangle]
pub extern "C" fn ja1f_bitmap_number(f: i32, frame: i32) -> i32 {
    soldier::bitmap_number(f as u16, frame as u16) as i32
}


/// quickrestore_diff: the volume numbers of sound.rs (music, sound), the two numbers that Quick Restore reads back.
///
/// # Safety
/// `out`: 2 i32.
#[no_mangle]
pub unsafe extern "C" fn ja1f_sound_volumes(out: *mut i32) {
    let v = sound::volumes();
    *out = v.music;
    *out.add(1) = v.sound;
}


/// squadlost_diff: the portrait frame changes noted since the last call (`panel::take_face_lights`), 8 bytes per slot,
/// 0 = no change, else the FaceLight? 0x46A4C element.
///
/// # Safety
/// `out`: 8 bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_take_face_lights(out: *mut u8) {
    std::ptr::copy_nonoverlapping(panel::take_face_lights().as_ptr(), out, 8);
}


/// balloonview_diff: `sighting::merc_message` with the balloon's end (`right` = the right button) and its view move.
/// `vals` (in / out): view x, y, w, h, opt_onscreen, follow_all, focus_slot, shown_slot, show_timer, view_tile, spotted,
/// focus_last. Result: 1 when the message ran, with a balloon 3; `slide`: the view slide's steps.
///
/// # Safety
/// `soldiers`: 48 x 512 bytes; `vals`: 12 values; `slide`: one value.
#[no_mangle]
pub unsafe extern "C" fn ja1f_balloon_view(soldiers: *mut u8, vals: *mut i32, slot: i32, how: i32, near: i32, right: i32, slide: *mut i32) -> i32 {
    let mut w: host::Ja1World = std::mem::zeroed();
    w.soldiers = soldiers;
    let v = std::slice::from_raw_parts_mut(vals, 12);
    (w.view_x, w.view_y, w.view_w, w.view_h) = (v[0], v[1], v[2], v[3]);
    w.opt_onscreen = v[4] as u8;
    w.follow_all = v[5] as u8;
    w.focus_slot = v[6] as u8;
    w.shown_slot = v[7];
    w.show_timer = v[8];
    w.view_tile = v[9];
    w.spotted = v[10];
    w.focus_last = v[11] as u8;
    let (mut msg, mut cry) = (None, None);
    let _ = focus::take_slides();
    let r = sighting::merc_message(&mut w, std::ptr::null(), slot as u8, how as i8, near, "", &mut msg, &mut cry);
    let mut res = 0;
    if let Some(r) = r {
        res = if r.balloon.is_some() { 3 } else { 1 };
        if let Some(u) = r.undo.filter(|u| right != 0 && u.right_skips) {
            let b = u.before;
            (w.view_x, w.view_y, w.show_timer, w.view_tile, w.spotted) = (b.view_x, b.view_y, b.show_timer, b.view_tile, b.spotted);
            (w.focus_slot, w.focus_last, w.shown_slot) = (b.focus_slot, b.focus_last, b.shown_slot);
            let _ = focus::take_slides();
        }
    }
    *slide = focus::take_slides().iter().map(|s| s.steps as i32).sum();
    (v[0], v[1], v[2], v[3]) = (w.view_x, w.view_y, w.view_w, w.view_h);
    v[6] = w.focus_slot as i32;
    v[7] = w.shown_slot;
    v[8] = w.show_timer;
    v[9] = w.view_tile;
    v[10] = w.spotted;
    v[11] = w.focus_last as i32;
    res
}


/// Sets the roofs flag (tactical_map.md "Drawing order"; Alt+Q in cursor.md "Debug keys (level 4)") for later renders.
#[no_mangle]
pub extern "C" fn ja1f_set_roofs(v: u8) {
    debugkeys::set_roofs(v)
}


/// # Safety
/// `iso_path`, `exe_path`: NUL-terminated paths; `out`: room for 16*cols * 14*rows bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_render_view(
    iso_path: *const c_char,
    exe_path: *const c_char,
    sector: i32,
    c0: i32,
    r0: i32,
    cols: i32,
    rows: i32,
    out: *mut u8,
) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso_path), cstr(exe_path)) else { return E_ARG };
    if out.is_null() {
        return E_ARG;
    }
    let out = out as usize;
    guard(move || match render_view(iso, exe, sector, c0, r0, cols, rows) {
        Ok(v) => {
            std::ptr::copy_nonoverlapping(v.as_ptr(), out as *mut u8, v.len());
            0
        }
        Err(e) => e,
    })
}


/// # Safety
/// `iso_path`: NUL-terminated path; `out768`: room for 768 bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_palette(iso_path: *const c_char, tileset: i32, out768: *mut u8) -> i32 {
    let Some(iso) = cstr(iso_path) else { return E_ARG };
    if out768.is_null() {
        return E_ARG;
    }
    let out = out768 as usize;
    guard(move || match palette(iso, tileset) {
        Ok(p) => {
            std::ptr::copy_nonoverlapping(p.as_ptr(), out as *mut u8, 768);
            0
        }
        Err(e) => e,
    })
}


/// LoadTerrainTileset 0x2A9FC: `record` = one 15,681-byte DAT/TERRAIN.DAT sector record (the 15680 tile bytes,
/// then the tileset byte); `base28` = the base remap table 28 (256 bytes); `lst` = MISC\TILESET<n>.LST (`lst_len`
/// bytes, 0xFF keeps the table's own byte). Fills `out_map` (3136 x 8), `out_tileset` and `out_table28` (256);
/// returns 0.
///
/// # Safety
/// The pointers must hold the sizes above.
#[no_mangle]
pub unsafe extern "C" fn ja1f_terrain_load(record: *const u8, base28: *const u8, lst: *const u8, lst_len: usize,
                                           out_map: *mut u8, out_tileset: *mut u8, out_table28: *mut u8) -> i32 {
    if record.is_null() || base28.is_null() || lst.is_null() || out_map.is_null() || out_tileset.is_null()
        || out_table28.is_null() {
        return E_ARG;
    }
    let record = std::slice::from_raw_parts(record, data::RECORD);
    let mut base = [0u8; 256];
    base.copy_from_slice(std::slice::from_raw_parts(base28, 256));
    let lst = std::slice::from_raw_parts(lst, lst_len);
    let ts = record[data::TILES * 5];
    data::fill_map_record(record, std::slice::from_raw_parts_mut(out_map, data::TILES * 8));
    let t = data::table28_from_lst(&base, lst, ts);
    std::ptr::copy_nonoverlapping(t.as_ptr(), out_table28, 256);
    *out_tileset = ts;
    0
}


/// terrainload_diff: remap table `k` of data::Common (JAGGED.DAT with table 29's fixed overrides) into `out` (256 B).
///
/// # Safety
/// `terrain` / `jag` hold `tlen` / `jlen` bytes, `out` 256.
#[no_mangle]
pub unsafe extern "C" fn ja1f_common_remap(terrain: *const u8, tlen: usize, jag: *const u8, jlen: usize, k: i32, out: *mut u8) -> i32 {
    let t = std::slice::from_raw_parts(terrain, tlen).to_vec();
    let Ok(c) = data::Common::from_files(t, std::slice::from_raw_parts(jag, jlen)) else { return E_ARG };
    let Some(tab) = usize::try_from(k).ok().and_then(|k| c.remap.get(k)) else { return E_ARG };
    std::ptr::copy_nonoverlapping(tab.as_ptr(), out, 256);
    0
}


/// Tileset (0..9) of sector 1..60, or a negative error.
///
/// # Safety
/// `iso_path`: NUL-terminated path.
#[no_mangle]
pub unsafe extern "C" fn ja1f_tileset(iso_path: *const c_char, sector: i32) -> i32 {
    let Some(iso) = cstr(iso_path) else { return E_ARG };
    guard(move || match sector_tileset(iso, sector) {
        Ok(t) => t as i32,
        Err(e) => e,
    })
}


/// Fill a face buffer for face number n: kind 0 alive (also writes *eye_row), 1 dead, 2 after the death morph.
///
/// # Safety
/// `iso_path`, `exe_path`: NUL-terminated paths; `out`: 1024 bytes; `eye_row`: 1 byte (kind 0).
#[no_mangle]
pub unsafe extern "C" fn ja1f_face(
    iso_path: *const c_char,
    exe_path: *const c_char,
    n: i32,
    kind: i32,
    out: *mut u8,
    eye_row: *mut u8,
) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso_path), cstr(exe_path)) else { return E_ARG };
    if out.is_null() || (kind == 0 && eye_row.is_null()) {
        return E_ARG;
    }
    let (out, eye_row) = (out as usize, eye_row as usize);
    guard(move || {
        let d = match panel::panel_data(iso, exe) {
            Ok(d) => d,
            Err(e) => return e,
        };
        let buf = std::slice::from_raw_parts_mut(out as *mut u8, 1024);
        match panel::load_face(iso, &d, n, kind, buf) {
            Ok(Some(eye)) => {
                *(eye_row as *mut u8) = eye;
                0
            }
            Ok(None) => 0,
            Err(e) => e,
        }
    })
}


/// Fonts loaded by LoadSmallFont 0x381F8: the three font sheets (0xC16 + 0xF72 + 0x24FC bytes, in file order) into
/// `sheets`, and the char table it computes (3 x 0x189 bytes: the running x offset as a word, then that char's width)
/// into `chars`. Returns 0, or E_FILE when a font file has not the size the loader's constants give.
///
/// # Safety
/// `iso_path`, `exe_path`: NUL-terminated paths; `sheets`: 16516 bytes; `chars`: 1183 bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_fonts(iso_path: *const c_char, exe_path: *const c_char, sheets: *mut u8,
                                    chars: *mut u8) -> i32 {
    const SIZES: [usize; 3] = [0xC16, 0xF72, 0x24FC];
    const CHARS: usize = 3 * 0x189;
    let (Some(iso), Some(exe)) = (cstr(iso_path), cstr(exe_path)) else { return E_ARG };
    if sheets.is_null() || chars.is_null() {
        return E_ARG;
    }
    let (sheets, chars) = (sheets as usize, chars as usize);
    guard(move || {
        let d = match panel::panel_data(iso, exe) {
            Ok(d) => d,
            Err(e) => return e,
        };
        let out = std::slice::from_raw_parts_mut(sheets as *mut u8, SIZES.iter().sum());
        let table = std::slice::from_raw_parts_mut(chars as *mut u8, CHARS);
        let mut at = 0;
        for (font, &n) in d.fonts.iter().zip(SIZES.iter()) {
            if font.sheet.len() != n {
                return E_FILE;
            }
            out[at..at + n].copy_from_slice(&font.sheet);
            at += n;
        }
        for (f, font) in d.fonts.iter().enumerate() {
            let mut off: u16 = 0;
            for c in 0..131 {
                let b = f * 0x189 + c * 3;
                table[b..b + 2].copy_from_slice(&off.to_le_bytes());
                table[b + 2] = font.widths[c];
                off = off.wrapping_add(font.widths[c] as u16);
            }
        }
        0
    })
}


/// startup::START.music for startup_diff, a zero-ended string.
#[no_mangle]
pub extern "C" fn ja1f_start_music() -> *const std::os::raw::c_char {
    std::ffi::CString::new(startup::START.music).unwrap_or_default().into_raw()
}


/// facelight_diff: 0x46A4C, frame picture `e` over a face buffer of 1024 bytes.
///
/// # Safety
/// `iso`, `exe`: C strings; `table0`: 256 bytes; `face`: 1024 bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_face_light(iso: *const c_char, exe: *const c_char, table0: *const u8, face: *mut u8, e: i32) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    let (t, f) = (table0 as usize, face as usize);
    guard(move || {
        let d = match panel::panel_data(iso, exe) {
            Ok(d) => d,
            Err(c) => return c,
        };
        let t = &*(t as *const [u8; 256]);
        panel::face_light(&d, t, std::slice::from_raw_parts_mut(f as *mut u8, 1024), e as u8);
        0
    })
}


/// facelight_diff: the face buffers of a new `Screen` after a quick restore (8 x 1024 bytes).
///
/// # Safety
/// `iso`, `exe`, `day`: C strings; `q`: `q_len` bytes; `out`: 8192 bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_screen_faces(iso: *const c_char, exe: *const c_char, day: *const c_char, q: *const u8, q_len: usize, out: *mut u8) -> i32 {
    let (Some(iso), Some(exe), Some(day)) = (cstr(iso), cstr(exe), cstr(day)) else { return E_ARG };
    let (q, out) = (q as usize, out as usize);
    guard(move || {
        let jagged = match jagged_dat(iso, exe) {
            Ok(j) => j,
            Err(_) => return E_FILE,
        };
        let mut w = match world::World::load(iso, exe, day) {
            Ok(w) => w,
            Err(_) => return E_FILE,
        };
        if quicksave::restore(&mut w, &jagged, std::slice::from_raw_parts(q as *const u8, q_len)).is_err() {
            return E_FILE;
        }
        match screen::Screen::new(iso, exe, &mut w) {
            Ok(sc) => {
                std::slice::from_raw_parts_mut(out as *mut u8, 8192).copy_from_slice(&sc.faces);
                0
            }
            Err(c) => c,
        }
    })
}


/// sound::quote_plan for speechwait_diff: `out` gets (part, volume) pairs, part 0 whole, 1 A, 2 name, 3 B, 4 kept
/// (no member: the stream behind the directory). Returns the count.
#[no_mangle]
pub unsafe extern "C" fn ja1f_quote_plan(whole: i32, a: i32, b: i32, out: *mut i32) -> i32 {
    let plan = sound::quote_plan(whole != 0, a != 0, b != 0);
    for (i, (part, vol)) in plan.iter().enumerate() {
        let code = match part {
            sound::QuotePart::Whole => 0,
            sound::QuotePart::A => 1,
            sound::QuotePart::Name => 2,
            sound::QuotePart::B => 3,
            sound::QuotePart::Kept => 4,
        };
        *out.add(2 * i) = code;
        *out.add(2 * i + 1) = *vol;
    }
    plan.len() as i32
}


/// SpeechWait over a tape (speechwait_diff). `sheet`: 148 x 69. `rules` = [text_ms, voiced, hold, subtitles], `spot` =
/// [x, y, b] of the face. `tape`: n x [now, x, y, buttons, key, playing, silent]. `out` (n + 1) x [redraw, text, end,
/// 0], `blocks` (n + 1) x 56 x 50: the face block each redraw shows; entry n is the plain face at the end.
/// `counts[0]` = the passes run. A pass that ends has its entry too.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn ja1f_speech_wait(iso: *const c_char, exe: *const c_char, sheet: *const u8, rules: *const i32,
                                          spot: *const i32, text: *const c_char, seed: u32, tape: *const i32, n: i32,
                                          out: *mut i32, blocks: *mut u8, counts: *mut i32) -> i32 {
    let (Some(iso), Some(exe), Some(text)) = (cstr(iso), cstr(exe), cstr(text)) else { return E_ARG };
    if sheet.is_null() || rules.is_null() || spot.is_null() || tape.is_null() || out.is_null() || blocks.is_null()
        || counts.is_null() || n < 0 {
        return E_ARG;
    }
    let (sh, ru, sp, ta, ou, bl, ct) = (sheet as usize, rules as usize, spot as usize, tape as usize, out as usize,
                                        blocks as usize, counts as usize);
    guard(move || {
        let n = n as usize;
        let sheet = std::slice::from_raw_parts(sh as *const u8, 148 * 69).to_vec();
        let ru = std::slice::from_raw_parts(ru as *const i32, 4);
        let sp = std::slice::from_raw_parts(sp as *const i32, 3);
        let tape = std::slice::from_raw_parts(ta as *const i32, 7 * n);
        let out = std::slice::from_raw_parts_mut(ou as *mut i32, 4 * (n + 1));
        let blocks = std::slice::from_raw_parts_mut(bl as *mut u8, 2800 * (n + 1));
        let spot = faceanim::FaceSpot { sheet, x: sp[0], y: sp[1], b: sp[2] };
        let face = faceanim::WaitFace::new(spot.clone(), None, seed);
        let rules = faceanim::WaitRules { text_ms: ru[0] as i64, voiced: ru[1] != 0, hold: ru[2] as i64, subtitles: ru[3] != 0,
                                          has_text: !text.is_empty() };
        let mut w = faceanim::SpeechWait::new(face, rules);
        let block = |spot: &faceanim::FaceSpot, e, m, txt: bool, o: &mut [u8]| -> Result<(), i32> {
            let mut scr = vec![0u8; 64000];
            spot.paint(&mut scr, e, m);
            if txt {
                balloon::wait_text(iso, exe, &mut scr, spot, text.as_bytes())?;
            }
            for j in 0..50 {
                let at = (spot.y as usize + j) * 320 + spot.x as usize;
                o[j * 56..(j + 1) * 56].copy_from_slice(&scr[at..at + 56]);
            }
            Ok(())
        };
        let mut k = 0;
        while k < n {
            let t = &tape[k * 7..k * 7 + 7];
            let i = faceanim::WaitInput { now: t[0] as i64, x: t[1], y: t[2], left: t[3] & 1 != 0, right: t[3] & 2 != 0,
                                          key: faceanim::wait_key_ends(t[4] as u8), playing: t[5] != 0, played_us: 0,
                                          silent: Some(t[6] != 0) };
            let st = w.pass(&i);
            out[k * 4] = st.redraw as i32;
            out[k * 4 + 1] = st.text as i32;
            out[k * 4 + 2] = st.end.map_or(0, |e| e as i32);
            if st.redraw {
                let (e, m) = (w.face.anim.e, w.face.anim.m);
                if let Err(c) = block(&spot, e, m, st.text, &mut blocks[k * 2800..(k + 1) * 2800]) {
                    return c;
                }
            }
            k += 1;
            if st.end.is_some() {
                break;
            }
        }
        // "When the wait ends the plain face (frames 0) is drawn once more."
        if let Err(c) = block(&spot, 0, 0, false, &mut blocks[n * 2800..(n + 1) * 2800]) {
            return c;
        }
        std::slice::from_raw_parts_mut(ct as *mut i32, 1)[0] = k as i32;
        0
    })
}


/// panel.md "Speech balloon" for soldier record `rec` (512 bytes) and quote `q`: the 9 screens (4 slide-in frames,
/// the screen at the wait, 4 slide-out frames) into `out` (9 x 64000 bytes), drawn over `screen` (64000 bytes).
/// 9 = done, < 0 = error.
///
/// # Safety
/// `iso`, `exe`: NUL-terminated; `rec` 512 bytes; `screen` 64000 bytes; `out` 576000 bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_speech_balloon(iso: *const c_char, exe: *const c_char, rec: *const u8, q: i32,
                                             text_on: i32, screen: *const u8, out: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if rec.is_null() || screen.is_null() || out.is_null() {
        return E_ARG;
    }
    let (rec, screen, out) = (rec as usize, screen as usize, out as usize);
    guard(move || {
        let r = std::slice::from_raw_parts(rec as *const u8, 512);
        let scr = std::slice::from_raw_parts(screen as *const u8, 64000);
        let out = std::slice::from_raw_parts_mut(out as *mut u8, 9 * 64000);
        match balloon::screens(iso, exe, r, q, text_on != 0, scr) {
            Ok((v, _)) => {
                for (n, f) in v.iter().enumerate() {
                    out[n * 64000..(n + 1) * 64000].copy_from_slice(f);
                }
                v.len() as i32
            }
            Err(e) => e,
        }
    })
}


/// turns.md "Sector line": the 9 screens of the native guide's sector line (record `rec`, NATQUOTE record `sector`)
/// over `screen` into `out` (9 x 64000 bytes); returns 9 or an error code.
///
/// # Safety
/// `iso`, `exe`: NUL-terminated; `rec` 512 bytes; `screen` 64000 bytes; `out` 576000 bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_sector_balloon(iso: *const c_char, exe: *const c_char, rec: *const u8, sector: i32,
                                             text_on: i32, screen: *const u8, out: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if rec.is_null() || screen.is_null() || out.is_null() {
        return E_ARG;
    }
    let (rec, screen, out) = (rec as usize, screen as usize, out as usize);
    guard(move || {
        let r = std::slice::from_raw_parts(rec as *const u8, 512);
        let scr = std::slice::from_raw_parts(screen as *const u8, 64000);
        let out = std::slice::from_raw_parts_mut(out as *mut u8, 9 * 64000);
        match balloon::sector_screens(iso, exe, r, sector, text_on != 0, scr) {
            Ok((v, _)) => {
                for (n, f) in v.iter().enumerate() {
                    out[n * 64000..(n + 1) * 64000].copy_from_slice(f);
                }
                v.len() as i32
            }
            Err(e) => e,
        }
    })
}


/// panel.md "Santino's balloon": the 9 screens of Santino's balloon into `out` (9 x 64000 bytes), drawn over
/// `screen` (64000 bytes). 9 = done, < 0 = error.
///
/// # Safety
/// `iso`, `exe`: NUL-terminated; `screen` 64000 bytes; `out` 576000 bytes.
/// panel.md "The guide's and Brenda's balloons": the 9 screens of host op `op` (302 guide_say (q, c) or 317
/// brenda_say (q)) over the 320 x 200 `screen` into `out` (9 x 64000 bytes); returns 9 or an error code.
#[no_mangle]
pub unsafe extern "C" fn ja1f_npc_balloon(iso: *const c_char, exe: *const c_char, op: i32, q: i32, c: i32, screen: *const u8, out: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if screen.is_null() || out.is_null() {
        return E_ARG;
    }
    let (screen, out) = (screen as usize, out as usize);
    guard(move || {
        let scr = std::slice::from_raw_parts(screen as *const u8, 64000);
        let out = std::slice::from_raw_parts_mut(out as *mut u8, 9 * 64000);
        match balloon::npc_screens(iso, exe, op, &[q, c], scr) {
            Ok((v, _)) => {
                for (n, f) in v.iter().enumerate() {
                    out[n * 64000..(n + 1) * 64000].copy_from_slice(f);
                }
                v.len() as i32
            }
            Err(e) => e,
        }
    })
}


/// balloon_diff: the Subtitles-on waits of ops 302 / 317 (`balloon::npc_sub_screens`) into `out` (2 x i32; -1 = until a
/// key, `balloon::UNTIL_KEY`). Returns the number of parts, or an error below 0.
#[no_mangle]
pub unsafe extern "C" fn ja1f_npc_sub_waits(iso: *const c_char, exe: *const c_char, op: i32, q: i32, c: i32, out: *mut i32) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if out.is_null() {
        return E_ARG;
    }
    let out = out as usize;
    guard(move || {
        let out = std::slice::from_raw_parts_mut(out as *mut i32, 2);
        let scr = vec![0u8; 64000];
        match balloon::npc_sub_screens(iso, exe, op, &[q, c], &scr, "PANEL_P.PCC") {
            Ok(v) => {
                for (n, x) in v.iter().take(2).enumerate() {
                    out[n] = x.2 as i32;
                }
                v.len().min(2) as i32
            }
            Err(e) => e,
        }
    })
}


/// balloon_diff: the speaker's quote list of host op 302 / 317 (`sound::npc_parts`, the voices that play): up to 3
/// quotes into `out`; returns their number, or -1 for another op.
#[no_mangle]
pub unsafe extern "C" fn ja1f_npc_parts(op: i32, q: i32, c: i32, out: *mut i32) -> i32 {
    match sound::npc_parts(op, &[q, c]) {
        Some((_, _, qs)) => {
            for (k, &v) in qs.iter().take(3).enumerate() {
                *out.add(k) = v;
            }
            qs.len() as i32
        }
        None => -1,
    }
}


/// balloon_diff: the last quote (6 bytes into `out`) after host op 302 guide_say (q, c) / 317 brenda_say (q) on a
/// record of 0x77 bytes (`play::npc_quote`).
#[no_mangle]
pub unsafe extern "C" fn ja1f_npc_quote(op: i32, q: i32, c: i32, out: *mut u8) -> i32 {
    let mut lq = [0x77u8; 6];
    play::npc_quote(&mut lq, op, &[q, c]);
    std::ptr::copy_nonoverlapping(lq.as_ptr(), out, 6);
    0
}


/// panel.md "The guide's and Brenda's balloons": the waits of host op 302 / 317 (quote q, category c) as triples
/// (quote, text time ms, hold ms) into `out` (at most 2 x 3 i32; text time -1 = until a key). Returns the wait count
/// or an error code.
#[no_mangle]
pub unsafe extern "C" fn ja1f_npc_waits(iso: *const c_char, exe: *const c_char, op: i32, q: i32, c: i32, out: *mut i32) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if out.is_null() {
        return E_ARG;
    }
    let out = out as usize;
    guard(move || {
        let out = std::slice::from_raw_parts_mut(out as *mut i32, 6);
        match balloon::npc_waits(iso, exe, op, &[q, c]) {
            Ok(w) => {
                for (n, &(q, t, h)) in w.iter().take(2).enumerate() {
                    out[3 * n..3 * n + 3].copy_from_slice(&[q, t as i32, h as i32]);
                }
                w.len().min(2) as i32
            }
            Err(e) => e,
        }
    })
}


/// panel.md "The travel animation": row `row` of archive `arc` (1 = SANIM.DAT, 2 = SANIM2.DAT) with `number` (< 0 =
/// none): its frames 0 .. n − 1 (w x h bytes each)
/// into `out` (at most 64 x 3000 bytes) and its text (40 bytes, 0-filled) into `text`. Returns n or an error code.
///
/// # Safety
/// `iso`, `exe`: NUL-terminated; the buffers have the sizes above.
#[no_mangle]
pub unsafe extern "C" fn ja1f_sanim(iso: *const c_char, exe: *const c_char, arc: i32, row: i32, number: i32,
                                    out: *mut u8, text: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if out.is_null() || text.is_null() {
        return E_ARG;
    }
    let (out, text) = (out as usize, text as usize);
    guard(move || {
        let name = if arc == 1 { "SANIM.DAT" } else { sanim::DAY_ARC };
        let a = match sanim::load(iso, exe, name, row, if number < 0 { None } else { Some(number) }) {
            Ok(a) => a,
            Err(e) => return e,
        };
        if a.n > 64 || a.w * a.h > 3000 {
            return E_ARG;
        }
        let out = std::slice::from_raw_parts_mut(out as *mut u8, 64 * 3000);
        for (k, f) in a.frames.iter().enumerate() {
            out[k * a.w * a.h..(k + 1) * a.w * a.h].copy_from_slice(f);
        }
        let t = std::slice::from_raw_parts_mut(text as *mut u8, 40);
        t.fill(0);
        t[..a.text.len()].copy_from_slice(&a.text);
        a.n as i32
    })
}


#[no_mangle]
pub unsafe extern "C" fn ja1f_santino_balloon(iso: *const c_char, exe: *const c_char, screen: *const u8, out: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if screen.is_null() || out.is_null() {
        return E_ARG;
    }
    let (screen, out) = (screen as usize, out as usize);
    guard(move || {
        let scr = std::slice::from_raw_parts(screen as *const u8, 64000);
        let out = std::slice::from_raw_parts_mut(out as *mut u8, 9 * 64000);
        match balloon::santino_screens(iso, exe, &balloon::santino_text(iso, exe, 0), scr) {
            Ok((v, _)) => {
                for (n, f) in v.iter().enumerate() {
                    out[n * 64000..(n + 1) * 64000].copy_from_slice(f);
                }
                v.len() as i32
            }
            Err(e) => e,
        }
    })
}


/// panel.md "Speech balloon" step 7 and "Santino's balloon": the wait without a voice (ms) of the balloon of record
/// `rec`, quote `q`; a null `rec` = Santino. Negative = error.
#[no_mangle]
pub unsafe extern "C" fn ja1f_balloon_wait(iso: *const c_char, exe: *const c_char, rec: *const u8, q: i32, text_on: i32) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    let rec = rec as usize;
    guard(move || {
        let scr = vec![0u8; 64000];
        let got = if rec == 0 {
            balloon::santino_screens(iso, exe, &balloon::santino_text(iso, exe, 0), &scr)
        } else {
            balloon::screens(iso, exe, std::slice::from_raw_parts(rec as *const u8, 512), q, text_on != 0, &scr)
        };
        match got {
            Ok((_, w)) => w as i32,
            Err(e) => e,
        }
    })
}


/// The FM chip imitation alone (validate/diff/oplchip_diff.py): `script` = `n` triples of i32: (0, register, value) writes a
/// register, (1, ms, 0) makes ms milliseconds of mono output at sound::RATE. Returns the number of samples, -2 when `cap` is
/// too small.
#[no_mangle]
pub unsafe extern "C" fn ja1f_opl_render(script: *const i32, n: i32, out: *mut f32, cap: i32) -> i32 {
    if script.is_null() || out.is_null() || n < 0 || cap < 0 {
        return E_ARG;
    }
    let script = std::slice::from_raw_parts(script, n as usize * 3);
    let out = std::slice::from_raw_parts_mut(out, cap as usize);
    let mut chip = fm::Opl::default();
    let mut k = 0;
    for t in script.chunks(3) {
        if t[0] == 0 {
            chip.write(t[1] as u8, t[2] as u8);
        } else {
            for _ in 0..t[1] as i64 * sound::RATE as i64 / 1000 {
                let Some(o) = out.get_mut(k) else { return -2 };
                *o = chip.sample();
                k += 1;
            }
        }
    }
    k as i32
}


/// music.md "The FM driver": the driver's register writes after its start (time -2), the AIL install reset (-1),
/// the install of `tims` (`ntims` bank, patch pairs; time 0, `inst` = 1 all installed, 0 one missing) and the
/// `nmsgs` messages of `msgs` (3 bytes each, status first; time k = message k, 1..). `out` gets 4 i32 per write:
/// time, chip (0 left, 1 right), register, value. Returns the number of writes, -2 when `cap` writes are too few.
#[no_mangle]
pub unsafe extern "C" fn ja1f_mdi(bank: *const c_char, tims: *const u8, ntims: i32, msgs: *const u8, nmsgs: i32,
                                  inst: *mut i32, out: *mut i32, cap: i32) -> i32 {
    let Some(bank) = cstr(bank) else { return E_ARG };
    if tims.is_null() || msgs.is_null() || inst.is_null() || out.is_null() || ntims < 0 || nmsgs < 0 {
        return E_ARG;
    }
    let Ok(b) = std::fs::read(bank) else { return E_FILE };
    let mut d = fm::Driver::new(fm::parse_bank(&b), true);
    let mut rows: Vec<[i32; 4]> = vec![];
    let take = |d: &mut fm::Driver, rows: &mut Vec<[i32; 4]>, t: i32| {
        rows.extend(d.writes.drain(..).map(|(c, r, v)| [t, c as i32, r as i32, v as i32]));
    };
    take(&mut d, &mut rows, -2);
    d.ail_reset();
    take(&mut d, &mut rows, -1);
    let t = std::slice::from_raw_parts(tims, 2 * ntims as usize);
    let list: Vec<(u8, u8)> = t.chunks(2).map(|p| (p[0], p[1])).collect();
    *inst = d.install(&list) as i32;
    take(&mut d, &mut rows, 0);
    let m = std::slice::from_raw_parts(msgs, 3 * nmsgs as usize);
    for (k, x) in m.chunks(3).enumerate() {
        d.msg(x[0], x[1], x[2]);
        take(&mut d, &mut rows, k as i32 + 1);
    }
    if rows.len() > cap.max(0) as usize {
        return E_SECTOR;
    }
    for (i, r) in rows.iter().enumerate() {
        std::ptr::copy_nonoverlapping(r.as_ptr(), out.add(4 * i), 4);
    }
    rows.len() as i32
}


/// PictureSize? 0x46AE4: the item picture size class of picture id `pic` (width << 8 | x offset in the 42-column
/// cursor buffer), the size used when a held item is drawn.
#[no_mangle]
pub extern "C" fn ja1f_picture_size(pic: i32) -> i32 {
    let (w, dx) = invdraw::picture_size(pic as u8);
    ((w as i32) << 8) | dx
}


/// PaletteRotate? 0x528AC: rotate the palette entries `first`..`last` of a 768-byte RGB palette by one toward
/// the lower index (host op 206 pal_cycle).
///
/// # Safety
/// `pal` points to a 768-byte palette.
#[no_mangle]
pub unsafe extern "C" fn ja1f_pal_rotate(pal: *mut u8, first: i32, last: i32) {
    if pal.is_null() {
        return;
    }
    // SAFETY: the caller passes a 768-byte palette.
    eod::rotate(&mut *(pal as *mut [u8; 768]), first, last);
}


/// complainquote_diff: host op 289 (hate 0: AimComplainQuote 0x44D28) or 291 (hate 1: HatedCheck? 0x44C10) of speaker profile p
/// about profile m with the nickname `nick`. `state` = the last quote (6) + the member byte, in and out; text_buf = 128 bytes,
/// in and out. out = per box: quote, length, text; then the shared buffer (200) and the cut StrReplace target. Returns the bytes written.
#[no_mangle]
pub unsafe extern "C" fn ja1f_complain_quote(iso_path: *const c_char, exe_path: *const c_char, nick: *const c_char, p: u8, m: u8, q: i32, first: i32,
                                             hate: i32, state: *mut u8, text_buf: *mut u8, out: *mut u8, cap: i32) -> i32 {
    let (Some(iso), Some(exe), Some(nick)) = (cstr(iso_path), cstr(exe_path), cstr(nick)) else { return E_ARG };
    if state.is_null() || text_buf.is_null() || out.is_null() || cap < 1 {
        return E_ARG;
    }
    let (sa, tb, ou) = (state as usize, text_buf as usize, out as usize);
    guard(move || {
        let st = std::slice::from_raw_parts_mut(sa as *mut u8, 7);
        let (lq, mb) = st.split_at_mut(6);
        let lq: &mut [u8; 6] = lq.try_into().unwrap();
        let (op, a) = if hate != 0 { (291, [0, m as i32, 0, 0]) } else { (289, [0, q, m as i32, first]) };
        play::merc_quote(lq, &mut mb[0], |_| p, op, &a);
        if hate == 0 {
            play::encode_name(std::slice::from_raw_parts_mut(tb as *mut u8, 128), nick.as_bytes());
        }
        // The window's path (main.rs merc_say_texts): the library op's arguments, then say_boxes.
        let (_, q, first) = play::say_args(op, &a);
        let boxes = balloon::say_boxes(iso, exe, p, q, nick.as_bytes(), first);
        let mut v = vec![boxes.len() as u8];
        for (q, t) in boxes {
            v.push(q as u8);
            v.extend((t.len() as u16).to_le_bytes());
            v.extend(t);
        }
        let (shared, target) = balloon::quote_buffers();
        v.extend(&shared);
        v.extend(target.iter().take_while(|&&b| b != 0));
        let o = std::slice::from_raw_parts_mut(ou as *mut u8, cap as usize);
        let n = v.len().min(cap as usize);
        o[..n].copy_from_slice(&v[..n]);
        n as i32
    })
}


/// raiseask_diff: the member of the name voice before box quote q of host op 296 (a = reason, g = grudge) / 298 (a =
/// answer) for profile p (`play::say_args` + `play::name_voice`), or -1 for none.
#[no_mangle]
pub extern "C" fn ja1f_raise_name_voice(p: i32, op: i32, a: i32, g: i32, q: i32) -> i32 {
    let (m, _, first) = play::say_args(op, &[0, a, g]);
    let s = play::MercSay { k: 0, x0: 0, p, m, q, first, sub: false, muted: false };
    play::name_voice(&s, q).map_or(-1, |(_, m)| m as i32)
}


/// raiseask_diff: one box of RaiseSalaryPrompt? 0x448A8. op 296 (a = reason, g = grudge profile or -1, nick = its name) or
/// op 298 (a = answer) of profile p. `state` and text_buf and out as in ja1f_complain_quote.
#[no_mangle]
pub unsafe extern "C" fn ja1f_raise_quote(iso_path: *const c_char, exe_path: *const c_char, nick: *const c_char, p: u8, op: i32, a: i32, g: i32,
                                          state: *mut u8, text_buf: *mut u8, out: *mut u8, cap: i32) -> i32 {
    let (Some(iso), Some(exe), Some(nick)) = (cstr(iso_path), cstr(exe_path), cstr(nick)) else { return E_ARG };
    if state.is_null() || text_buf.is_null() || out.is_null() || cap < 1 || !matches!(op, 296 | 298) {
        return E_ARG;
    }
    let (sa, tb, ou) = (state as usize, text_buf as usize, out as usize);
    guard(move || {
        let st = std::slice::from_raw_parts_mut(sa as *mut u8, 7);
        let (lq, mb) = st.split_at_mut(6);
        let lq: &mut [u8; 6] = lq.try_into().unwrap();
        let args = [0, a, g];
        if op == 296 && g >= 0 {
            // The library's order: op 295 raise_voice (k, g), then op 296.
            play::merc_quote(lq, &mut mb[0], |_| p, 295, &[0, g]);
        }
        play::merc_quote(lq, &mut mb[0], |_| p, op, &args);
        let (_, q, first) = play::say_args(op, &args);
        if op == 296 {
            play::encode_name(std::slice::from_raw_parts_mut(tb as *mut u8, 128), nick.as_bytes());
        }
        let boxes = balloon::say_boxes(iso, exe, p, q, nick.as_bytes(), first);
        let mut v = vec![boxes.len() as u8];
        for (q, t) in boxes {
            v.push(q as u8);
            v.extend((t.len() as u16).to_le_bytes());
            v.extend(t);
        }
        let (shared, target) = balloon::quote_buffers();
        v.extend(&shared);
        v.extend(target.iter().take_while(|&&b| b != 0));
        let o = std::slice::from_raw_parts_mut(ou as *mut u8, cap as usize);
        let n = v.len().min(cap as usize);
        o[..n].copy_from_slice(&v[..n]);
        n as i32
    })
}


/// LoadOffsetBank 0x52E00 (open_tiles = 0: file + max) or OpenTilesDat 0x36EA0 (open_tiles = 1: file only). len < 0 = no
/// file. On 0 `out` gets the buffer as the original leaves it for a buffer at `base`, without its last 4 bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_offset_bank(file: *const u8, len: i32, max: i32, open_tiles: i32, base: u32, out: *mut u8, cap: i32) -> i32 {
    if out.is_null() || (len >= 0 && file.is_null()) {
        return E_ARG;
    }
    let f = (len >= 0).then(|| std::slice::from_raw_parts(file, len as usize));
    let got = if open_tiles != 0 { offsetbank::open_tiles(f) } else { offsetbank::load(f, max) };
    let b = match got {
        Ok(b) => b,
        Err(r) => return r,
    };
    if b.image.len() > cap as usize {
        return E_ARG;
    }
    let o = std::slice::from_raw_parts_mut(out, b.image.len());
    o.copy_from_slice(&b.image);
    for (t, &e) in o.chunks_exact_mut(4).zip(&b.entries) {
        t.copy_from_slice(&base.wrapping_add(e as u32).to_le_bytes());
    }
    0
}


/// LoadPanels 0x46EC4: the panel sheet of PanelData::load. Returns its size, or an error.
#[no_mangle]
pub unsafe extern "C" fn ja1f_panel_sheet(iso_path: *const c_char, exe_path: *const c_char, out: *mut u8, cap: i32) -> i32 {
    if iso_path.is_null() || exe_path.is_null() || out.is_null() {
        return E_ARG;
    }
    let (Ok(iso), Ok(exe)) = (CStr::from_ptr(iso_path).to_str(), CStr::from_ptr(exe_path).to_str()) else { return E_ARG };
    let d = match panel::panel_data(iso, exe) {
        Ok(d) => d,
        Err(r) => return r,
    };
    if d.sheet.len() > cap as usize {
        return E_ARG;
    }
    std::slice::from_raw_parts_mut(out, d.sheet.len()).copy_from_slice(&d.sheet);
    d.sheet.len() as i32
}


/// 0x5C16C on a Sound with or without an old sample. len < 0 = no open archive. `stopped` = 1 when the old sample ended.
/// Returns the member's size (bytes in `out`), or -1 when nothing is found.
#[no_mangle]
pub unsafe extern "C" fn ja1f_speech_seek(arc: *const u8, len: i32, member: *const c_char, busy: i32, stopped: *mut i32, out: *mut u8,
                                          cap: i32) -> i32 {
    if member.is_null() || stopped.is_null() || out.is_null() || (len >= 0 && arc.is_null()) {
        return E_ARG;
    }
    let Ok(name) = CStr::from_ptr(member).to_str() else { return E_ARG };
    let mut s = sound::Sound::default();
    if busy != 0 {
        s.speech_raw("old", 22050, 70, &[1, 2, 3]);
    }
    let a = (len >= 0).then(|| std::slice::from_raw_parts(arc, len as usize));
    let got = s.speech_seek(a, name);
    *stopped = (busy != 0 && !s.speech_busy()) as i32;
    match got {
        Some(d) if d.len() <= cap as usize => {
            std::slice::from_raw_parts_mut(out, d.len()).copy_from_slice(&d);
            d.len() as i32
        }
        Some(_) => E_ARG,
        None => -1,
    }
}


/// OpenTilesDat 0x36EA0: the file name of a tile set. Writes a NUL-ended name, returns its length.
#[no_mangle]
pub unsafe extern "C" fn ja1f_tiles_name(tileset: u8, out: *mut u8, cap: i32) -> i32 {
    let n = offsetbank::tiles_name(tileset);
    if out.is_null() || n.len() as i32 + 1 > cap {
        return E_ARG;
    }
    let o = std::slice::from_raw_parts_mut(out, n.len() + 1);
    o[..n.len()].copy_from_slice(n.as_bytes());
    o[n.len()] = 0;
    n.len() as i32
}


/// TeamQuote? 0x61688 as the port does it, for teamquote_diff: `recs` = 8 soldier records, `seed` in and out; `out` (8 bytes)
/// gets the slots that speak, in order. Returns the count.
#[no_mangle]
pub unsafe extern "C" fn ja1f_team_quote(recs: *const u8, range: i32, seed: *mut u32, out: *mut u8) -> i32 {
    if recs.is_null() || seed.is_null() || out.is_null() {
        return E_ARG;
    }
    let (re, se, ou) = (recs as usize, seed as usize, out as usize);
    guard(move || {
        let mut rng = host::Rng::new(*(se as *const u32));
        let mut n = 0;
        sighting::team_quote(std::slice::from_raw_parts(re as *const u8, 8 * 512), range, |m| rng.random(m), |k| {
            *(ou as *mut u8).add(n) = k;
            n += 1;
        });
        *(se as *mut u32) = rng.seed;
        n as i32
    })
}


/// sndplan_diff: the tactical sound bank's load list (sound::tactical_plan) as text, one `folder archive member slot`
/// line per sample. `soldiers` = at least 8 records. Returns the length written, or E_ARG.
#[no_mangle]
pub unsafe extern "C" fn ja1f_snd_plan(soldiers: *const u8, len: usize, out: *mut u8, cap: usize) -> i32 {
    if soldiers.is_null() || out.is_null() {
        return E_ARG;
    }
    let mut s = String::new();
    for e in sound::tactical_plan(std::slice::from_raw_parts(soldiers, len)) {
        s.push_str(&format!("{} {} {} {}\n", e.folder, e.archive, e.member, e.slot));
    }
    if s.len() > cap {
        return E_ARG;
    }
    std::ptr::copy_nonoverlapping(s.as_ptr(), out, s.len());
    s.len() as i32
}


/// smallrows_diff: the face step of 0x2884C for one soldier record: -1 = clear, 0 alive, 1 dead.
#[no_mangle]
pub unsafe extern "C" fn ja1f_face_kind(s: *const u8) -> i32 {
    screen::face_kind(std::slice::from_raw_parts(s, REC)).unwrap_or(-1)
}


/// smallrows_diff: 0x46AC4 on a buffer of 1024 bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_face_clear(face: *mut u8) {
    screen::clear_face(std::slice::from_raw_parts_mut(face, 1024));
}


/// music_file_diff: PlayXmiMusic 0x5C4C8. Writes the short name of the file that Music::load takes to `base` (32 B, NUL
/// ended; empty = none); returns its size.
#[no_mangle]
pub unsafe extern "C" fn ja1f_music_file(exe: *const std::os::raw::c_char, name: *const std::os::raw::c_char, base: *mut u8) -> i32 {
    let exe = std::ffi::CStr::from_ptr(exe).to_string_lossy();
    let name = std::ffi::CStr::from_ptr(name).to_string_lossy();
    let (f, n) = music::Music::probe(&exe, &name);
    let b = f.as_bytes();
    let k = b.len().min(31);
    std::ptr::copy_nonoverlapping(b.as_ptr(), base, k);
    *base.add(k) = 0;
    n as i32
}


/// setmusic_diff: SetMusic 0x5C5EC, StopMusic 0x5C82C. `ops` holds n triples (kind 0 = play theme a, stop first b; 1 = stop;
/// 2 = Music option a). `out` gets 3 ints per op: playing, wanted, the theme that started (-1 none). Returns the sequence count.
#[no_mangle]
pub unsafe extern "C" fn ja1f_music_ops(exe: *const std::os::raw::c_char, ops: *const i32, n: i32, out: *mut i32) -> i32 {
    let exe = std::ffi::CStr::from_ptr(exe).to_string_lossy();
    music::Music::run_ops(&exe, std::slice::from_raw_parts(ops, 3 * n as usize), std::slice::from_raw_parts_mut(out, 3 * n as usize))
}


/// xmifind_diff: see `music::xmi_form`.
///
/// # Safety
/// `d` holds `len` bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_xmi_form(d: *const u8, len: i32, n: i32) -> i64 {
    music::xmi_form(std::slice::from_raw_parts(d, len as usize), n)
}


/// musicfade_diff: see `Music::run_fade`. `ops` holds n triples.
///
/// # Safety
/// `exe` and `file` are C strings, `out` holds `cap` * 4 ints.
#[no_mangle]
pub unsafe extern "C" fn ja1f_music_fade(exe: *const std::os::raw::c_char, file: *const std::os::raw::c_char, t: i32, ops: *const i32, n: i32, ticks: i32,
                                         out: *mut i32, cap: i32) -> i32 {
    let (exe, file) = (std::ffi::CStr::from_ptr(exe).to_string_lossy(), std::ffi::CStr::from_ptr(file).to_string_lossy());
    music::Music::run_fade(&exe, &file, t, std::slice::from_raw_parts(ops, 3 * n as usize), ticks, std::slice::from_raw_parts_mut(out, 4 * cap as usize))
}


/// sfx_diff: PlaySfxSlot 0x5CB34, ButtonPressSound 0x5C8A0, ButtonReleaseSound 0x5C900, StopAllSounds 0x5CE08, PlayVocSample 0x5C9C0. See Sound::run_ops.
#[no_mangle]
pub unsafe extern "C" fn ja1f_sfx_ops(ops: *const i32, n: i32, out: *mut i32) {
    sound::Sound::run_ops(std::slice::from_raw_parts(ops, 5 * n as usize), std::slice::from_raw_parts_mut(out, 37 * n as usize));
}


/// voice_diff: the sound loaders on the real files. kind 0 = name_voice(a, b); 1 = op 100 (speaker a, cry b); 2 = op 186 (the death
/// cry); 3 = effect 0x2D + b of the tactical bank, soldier 0 with profile a; 4, 5 = speech sample at rate a, volume b, Sound FX on, off
/// (three LE words: step, volume, loops); 6..9 = effect b of the main, door, 17 overhead, tactical bank; 10 = click sound; 11 = speech stop.
/// Writes the sample bytes to `out`; returns their
/// count, the sample count when `cap` is smaller, or -1 for no sample. kinds 0..2 start with the cry sample [1, 2, 3].
///
/// # Safety
/// `iso` and `exe` are C strings, `out` holds `cap` bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_voice(iso: *const std::os::raw::c_char, exe: *const std::os::raw::c_char, kind: i32, a: i32, b: i32,
                                    out: *mut u8, cap: i32) -> i32 {
    let (iso, exe) = (std::ffi::CStr::from_ptr(iso).to_string_lossy(), std::ffi::CStr::from_ptr(exe).to_string_lossy());
    let d = sound::Sound::with_files(&iso, &exe).voice_probe(kind, a, b);
    let Some(d) = d else { return -1 };
    if d.len() <= cap as usize {
        std::ptr::copy_nonoverlapping(d.as_ptr(), out, d.len());
    }
    d.len() as i32
}


/// itemvoice_diff: the item's voice (panel.md) on the real INV archives, as text `busy|names`: busy = 1 when the speech
/// channel plays after Sound::item_voice. Returns the text length.
///
/// # Safety
/// `iso` and `exe` are C strings, `out` holds `cap` bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_item_voice_list(iso: *const std::os::raw::c_char, exe: *const std::os::raw::c_char, profile: i32, t: i32,
                                              count: i32, value: i32, b: i32, out: *mut u8, cap: i32) -> i32 {
    let (iso, exe) = (std::ffi::CStr::from_ptr(iso).to_string_lossy(), std::ffi::CStr::from_ptr(exe).to_string_lossy());
    let Ok(inv) = invdraw::inv_data(&iso, &exe) else { return -1 };
    let i = iteminfo::Info { profile: profile as u8, t: t as u8, count: count as i8, value: value as i16, numbers: false,
                             opt_info: false, opt_sub: false, short: false, stats: None, entry: [0; 12] };
    let mut snd = sound::Sound::with_files(&iso, &exe);
    let v = iteminfo::voice(&i, &inv.item_types, b != 0, &|arc, m| snd.inv_has(arc, m));
    let names = snd.item_voice(v.as_deref().unwrap_or(&[]));
    let text = format!("{}|{}", snd.speech_busy() as u8, names.iter().map(|n| n.as_str()).collect::<Vec<_>>().join(" "));
    let n = text.len().min(cap as usize);
    std::ptr::copy_nonoverlapping(text.as_ptr(), out, n);
    n as i32
}


/// ai_diff door_fx: `sound::door_base` (the name stem of the door film) as text; returns its length, 0 for no film.
///
/// # Safety
/// `out` holds `cap` bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_door_base(big: i32, r: i32, phase: i32, out: *mut u8, cap: i32) -> i32 {
    let Some(text) = sound::door_base(big, r, phase) else { return 0 };
    let n = text.len().min(cap as usize);
    std::ptr::copy_nonoverlapping(text.as_ptr(), out, n);
    n as i32
}


/// DrawText 0x358D0 of the port (`Painter::text_mode`) on `screen` (320 x 200, in/out), with the first remap table of
/// the game. `left` gets the three table bytes 0xFF, 0xFE, 0 after the call (an unknown glyph leaves two of them
/// changed). 0 = done, < 0 = error.
///
/// # Safety
/// `iso`, `exe`, `text`: NUL-terminated; `screen` has 64000 bytes; `left` has 3 bytes.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn ja1f_draw_text(iso: *const c_char, exe: *const c_char, text: *const c_char, x: i32, y: i32,
                                        centred: i32, fg: i32, shadow: i32, font: i32, mode: i32, screen: *mut u8,
                                        left: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if text.is_null() || screen.is_null() || left.is_null() || !(0..3).contains(&font) {
        return E_ARG;
    }
    let text = std::ffi::CStr::from_ptr(text).to_bytes().to_vec();
    let (screen, left) = (screen as usize, left as usize);
    guard(move || {
        let scr = std::slice::from_raw_parts_mut(screen as *mut u8, 64000);
        let out = std::slice::from_raw_parts_mut(left as *mut u8, 3);
        let (c, d) = match (common(iso), panel::panel_data(iso, exe)) {
            (Ok(c), Ok(d)) => (c, d),
            (Err(e), _) | (_, Err(e)) => return e,
        };
        let mut table0 = c.remap[0];
        let mut p = panel::Painter { d: &d, buf: scr, table0: &mut table0, table29: panel::table29(&c) };
        p.text_mode(&text, x, y, centred != 0, fg as u8, shadow as u8, font as usize, mode);
        out.copy_from_slice(&[table0[0xFF], table0[0xFE], table0[0]]);
        0
    })
}


/// The place of team face `k` on the A.I.M. page (FacePanelX? 0x23214, FacePanelY? 0x23244).
///
/// # Safety
/// `x` and `y` are valid.
#[no_mangle]
pub unsafe extern "C" fn ja1f_face_xy(k: i32, x: *mut i32, y: *mut i32) {
    let (a, b) = aim::face_xy(k as usize);
    *x = a;
    *y = b;
}


/// InitSound 0x5CED4 + InitAil 0x5C1DC on `cfg` (82 bytes), for sounddrv_diff: out = sound driver, music driver, option 0,
/// option 1, option 5 after World::apply_sound_cfg on a world with options 0, 1 and 5 = `opts`; out[5..7] = the program's start
/// volumes (music, sound). Returns 0, or a negative error.
///
/// # Safety
/// The paths are C strings; `cfg` holds 82 bytes, `opts` 3 and `out` 7 ints.
#[no_mangle]
pub unsafe extern "C" fn ja1f_sound_setup(iso: *const c_char, exe: *const c_char, cfg: *const u8, opts: *const u8, out: *mut i32) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    TIMER_WORLD.with(|cell| {
        let mut cell = cell.borrow_mut();
        if cell.is_none() {
            match world::World::new_game(iso, exe, 0, 0) {
                Ok(w) => *cell = Some((w, play::PlayHost::new(1))),
                Err(_) => return E_ARG,
            }
        }
        let Some((w, _)) = cell.as_mut() else { return E_ARG };
        for (i, k) in [0usize, 1, 5].iter().enumerate() {
            ctlpanel::set(w, *k, *opts.add(i));
        }
        w.apply_sound_cfg(std::slice::from_raw_parts(cfg, 82));
        let v = sound::volumes();
        let r = [w.sound_setup.sound_driver as i32, w.sound_setup.music_driver as i32, ctlpanel::get(w, 0) as i32,
                 ctlpanel::get(w, 1) as i32, ctlpanel::get(w, 5) as i32, v.music, v.sound];
        std::ptr::copy_nonoverlapping(r.as_ptr(), out, 7);
        0
    })
}


/// faceanim::LipSync for the ReleaseTacticalTimer? 0x66D94 test: `n` bytes of voice, `ticks` timer steps. Bit 0 = the silence
/// flag before the release, bit 1 = after it, bit 2 = after it and `ticks` more steps.
///
/// # Safety
/// `pcm` is valid for `n` bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_lip_release(pcm: *const u8, n: i32, ticks: i32) -> i32 {
    let mut l = faceanim::LipSync::new(std::slice::from_raw_parts(pcm, n as usize));
    let us = ticks as u64 * 2500;
    let was = l.at(us);
    l.release();
    let now = l.at(us);
    let later = l.at(us * 2 + 2500);
    was as i32 | (now as i32) << 1 | (later as i32) << 2
}

