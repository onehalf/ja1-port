use crate::*;
use crate::soldier::REC;
use std::ffi::{c_char, CStr};
use super::{cstr, guard, put_text, write_out};

/// cursor.md "Debug keys (level 4)" debug pages: writes one line per text, "P X Y TEXT\n" (P = page 1..4, after
/// a line "P redraw map|screen"), for record `rec` (512 bytes) into `out` (NUL-terminated). Returns the length or
/// -1 when `out` is too small.
///
/// # Safety
/// `rec`: 512 bytes; `out`: room for `cap` bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_debug_pages(rec: *const u8, call_m_tile: i32, call_m_level: i32, call_e_tile: i32,
                                          call_e_level: i32, enemies: i32, script_word: i32, out: *mut u8, cap: i32) -> i32 {
    let r = std::slice::from_raw_parts(rec, 512);
    let o = debugpage::Outside { call_m: (call_m_tile as i16, call_m_level as u8), call_e: (call_e_tile as i16, call_e_level as u8),
                                 enemies: enemies as u8, script_word: script_word as u16 };
    let mut t = String::new();
    for (k, p) in debugpage::pages(r, &o).iter().enumerate() {
        t += &format!("{} redraw {}\n", k + 1, if p.map_view { "map" } else { "screen" });
        for (x, y, s) in debugpage::texts(p) {
            t += &format!("{} {} {} {}\n", k + 1, x, y, String::from_utf8_lossy(&s));
        }
    }
    write_out(&t, out, cap)
}


/// cursor.md "Opponent lists (Ctrl+O)": the messages, one per line.
///
/// # Safety
/// `rec`: 512 bytes; `knowledge`: 48; `rem_m`: 128; `rem_e`: 320; `out`: room for `cap` bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_opp_lists(rec: *const u8, knowledge: *const u8, rem_m: *const u8, rem_e: *const u8,
                                        out: *mut u8, cap: i32) -> i32 {
    let l = debugpage::opp_lists(std::slice::from_raw_parts(rec, 512), std::slice::from_raw_parts(knowledge, 48),
                                 std::slice::from_raw_parts(rem_m, 128), std::slice::from_raw_parts(rem_e, 320));
    write_out(&(l.join("\n") + "\n"), out, cap)
}


/// The tmp file of op 219 save_tmp (SaveSectorTmp 0x2F800) from `tiles` (3136 x 8 bytes) and `ground` (0x960 bytes)
/// into `out` (room for 18,080 bytes); returns the length.
///
/// # Safety
/// The pointers must hold the sizes above.
#[no_mangle]
pub unsafe extern "C" fn ja1f_tmp_file(tiles: *const u8, ground: *const u8, out: *mut u8) -> i32 {
    let f = host::make_tmp_file(std::slice::from_raw_parts(tiles, 3136 * 8), std::slice::from_raw_parts(ground, 0x960));
    std::ptr::copy_nonoverlapping(f.as_ptr(), out, f.len());
    f.len() as i32
}


/// ClearItemStash? 0x515DC on a store of `n` records (type, quantity, condition) in `records` with its 136 `counts`;
/// returns the records left.
///
/// # Safety
/// `counts`: 136 bytes, `records`: 3 x `n` bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_stash_clear(counts: *mut u8, records: *mut u8, n: i32) -> i32 {
    let counts = std::slice::from_raw_parts_mut(counts, 136);
    let flat = std::slice::from_raw_parts_mut(records, 3 * n.max(0) as usize);
    let mut recs: Vec<[u8; 3]> = flat.chunks(3).map(|c| [c[0], c[1], c[2]]).collect();
    world::clear_stash(counts, &mut recs);
    for (k, r) in recs.iter().enumerate() {
        flat[3 * k..3 * k + 3].copy_from_slice(r);
    }
    recs.len() as i32
}


/// LoadItemStash 0x51508 on a save's stash tail (`tail` = 136 counts, then `counts[i]` 3-byte records for each
/// type i): writes the counts after the load to `counts_out` (136 bytes) and the store's records to
/// `records_out` (3 x `cap` bytes); returns the record count, or -1 when `cap` is too small.
///
/// # Safety
/// `tail`: `len` bytes; `counts_out`: 136 bytes; `records_out`: 3 x `cap` bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_stash_load(tail: *const u8, len: usize, counts_out: *mut u8,
                                         records_out: *mut u8, cap: i32) -> i32 {
    let tail = std::slice::from_raw_parts(tail, len);
    let counts = std::slice::from_raw_parts_mut(counts_out, 136);
    let mut recs: Vec<[u8; 3]> = Vec::new();
    world::read_stash(tail, counts, &mut recs);
    if recs.len() > cap.max(0) as usize {
        return -1;
    }
    for (k, r) in recs.iter().enumerate() {
        std::ptr::copy_nonoverlapping(r.as_ptr(), records_out.add(3 * k), 3);
    }
    recs.len() as i32
}


/// SaveItemStash 0x51590: writes the 136 `counts` and `n` 3-byte `records` to `out` (136 + 3 x `n` bytes);
/// returns the byte count, or -1 when `cap` is too small.
///
/// # Safety
/// `counts`: 136 bytes; `records`: 3 x `n` bytes; `out`: `cap` bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_stash_save(counts: *const u8, records: *const u8, n: i32,
                                         out: *mut u8, cap: usize) -> i32 {
    let counts = std::slice::from_raw_parts(counts, 136);
    let flat = std::slice::from_raw_parts(records, 3 * n.max(0) as usize);
    let recs: Vec<[u8; 3]> = flat.chunks(3).map(|c| [c[0], c[1], c[2]]).collect();
    let b = world::write_stash(counts, &recs);
    if b.len() > cap {
        return -1;
    }
    std::ptr::copy_nonoverlapping(b.as_ptr(), out, b.len());
    b.len() as i32
}


/// ResetSectorsFromDat 0x3712C: rewrites `sectors` (60 records of 177 bytes) from `jagged` (JAGGED.DAT);
/// returns 0, or -1 when JAGGED.DAT is too short.
///
/// # Safety
/// `jagged`: `len` bytes; `sectors`: 60 x 177 bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_sector_reset(jagged: *const u8, len: usize, sectors: *mut u8) -> i32 {
    let jagged = std::slice::from_raw_parts(jagged, len);
    let sectors = std::slice::from_raw_parts_mut(sectors, 60 * 177);
    match world::reset_sectors(jagged, sectors) {
        Ok(()) => 0,
        Err(_) => -1,
    }
}


/// Random 0x53538: `draws` calls of Random(n) from `seed` over the front-end's Watcom rand (host::Rng);
/// returns the last value and writes the final seed to `final_seed`.
///
/// # Safety
/// `final_seed` must point to a u32.
#[no_mangle]
pub unsafe extern "C" fn ja1f_random(seed: u32, n: i32, draws: u32, final_seed: *mut u32) -> i32 {
    let mut r = host::Rng::new(seed);
    let mut v = 0;
    for _ in 0..draws {
        v = r.random(n);
    }
    if !final_seed.is_null() {
        *final_seed = r.seed;
    }
    v
}


/// Pause? 0x1002C (panel.md "Pause (key P) and the clock"): pause::Pause::set on the same fields plus `paused`.
/// Result: 1 when the screen must be drawn again.
///
/// # Safety
/// The pointers must be valid.
#[no_mangle]
pub unsafe extern "C" fn ja1f_pause_set(on: i32, paused: *mut u8, round_lock: *mut u8, clock_on: *mut u8,
                                        lock_owned: *mut u8, blink: *mut u8, blink_timer: *mut i32) -> i32 {
    let mut p = pause::Pause {
        paused: *paused != 0,
        clock_on: *clock_on != 0,
        lock_owned: *lock_owned != 0,
        blink: *blink != 0,
        blink_timer: *blink_timer,
        steps: 0,
    };
    let redraw = p.set(on != 0, &mut *round_lock);
    *paused = p.paused as u8;
    *clock_on = p.clock_on as u8;
    *lock_owned = p.lock_owned as u8;
    *blink = p.blink as u8;
    *blink_timer = p.blink_timer;
    redraw as i32
}


/// puff_diff: host op 178 on the 16 effect records (`fx`, 16 x 0x12 bytes), `a` = 7 i32. Result as `play::puff`.
///
/// # Safety
/// The pointers must be valid.
#[no_mangle]
pub unsafe extern "C" fn ja1f_puff(fx: *mut u8, a: *const i32) -> i32 {
    play::puff(std::slice::from_raw_parts_mut(fx, 16 * play::FX_REC), std::slice::from_raw_parts(a, 7))
}


/// The table of 0x381C0: see soldier::bitmap_number.
/// Test export of ParseCmdArg 0x1008C (cmdarg_diff): the result 0 NOCRITICAL, 1 RESET, 2 ALLOWSAVE, 3 unknown; `out` gets the line.
#[no_mangle]
pub unsafe extern "C" fn ja1f_cmd_word(word: *const std::os::raw::c_char, out: *mut u8, cap: i32) -> i32 {
    let w = world::cmd_word(std::ffi::CStr::from_ptr(word).to_bytes());
    let line = world::cmd_word_line(&w);
    let n = line.len().min(cap.max(1) as usize - 1);
    std::ptr::copy_nonoverlapping(line.as_ptr(), out, n);
    *out.add(n) = 0;
    match w {
        world::CmdWord::NoCritical => 0,
        world::CmdWord::Reset => 1,
        world::CmdWord::AllowSave => 2,
        world::CmdWord::Unknown(_) => 3,
    }
}


/// FormatSectorDatName 0x2F7C8: the name goes to `out` (at least 32 bytes, zero end).
///
/// # Safety
/// `out` must be valid.
#[no_mangle]
pub unsafe extern "C" fn ja1f_sector_dat_name(tileset: i32, out: *mut u8) {
    let n = sound::sector_dat_name(tileset as u8);
    std::ptr::copy_nonoverlapping(n.as_ptr(), out, n.len().min(31));
    *out.add(n.len().min(31)) = 0;
}


/// Lock? 0x4B730 / Unlock? 0x4B764 (panel.md "Other users of Lock") on the fields they read and write. `unlock` != 0
/// runs Unlock, else Lock with `clock` (the original's AL, 0 or 1). `paused` is not used by either call.
///
/// # Safety
/// The pointers must be valid.
#[no_mangle]
pub unsafe extern "C" fn ja1f_pause_op(unlock: i32, clock: i32, round_lock: *mut u8, clock_on: *mut u8,
                                       lock_owned: *mut u8, blink: *mut u8, blink_timer: *mut i32) -> i32 {
    let mut p = pause::Pause {
        paused: false,
        clock_on: *clock_on != 0,
        lock_owned: *lock_owned != 0,
        blink: *blink != 0,
        blink_timer: *blink_timer,
        steps: 0,
    };
    if unlock != 0 {
        p.unlock(&mut *round_lock);
    } else {
        p.lock(clock != 0, &mut *round_lock);
    }
    *clock_on = p.clock_on as u8;
    *lock_owned = p.lock_owned as u8;
    *blink = p.blink as u8;
    *blink_timer = p.blink_timer;
    0
}


/// InvGradeName 0x25BDC: the item voice's grade name for `base` text, prefix `code` (2 C / 3 L / 4 U) and signed
/// count `v`; the text goes to `out` (NUL ended, at most `max` bytes). Returns the text length.
///
/// # Safety
/// `base`: NUL-terminated bytes; `out`: room for `max` bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_inv_grade_name(base: *const u8, code: u32, v: i32, out: *mut u8, max: i32) -> i32 {
    let b = std::ffi::CStr::from_ptr(base as *const std::ffi::c_char).to_string_lossy().into_owned();
    let s = iteminfo::inv_grade_name(&b, code as u8, v as i8);
    let bytes = s.as_bytes();
    let n = bytes.len().min((max.max(1) - 1) as usize);
    std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, n);
    *out.add(n) = 0;
    n as i32
}


/// ToggleMessage 0x3F994: the switch byte at `switch` flips and `word` gets " on" / " off"; the text goes to `out`
/// (NUL ended, at most `max` bytes). Returns the text length.
///
/// # Safety
/// `word`: NUL-terminated bytes; `out`: room for `max` bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_toggle_text(word: *const u8, switch: *mut u8, out: *mut u8, max: i32) -> i32 {
    let w = std::ffi::CStr::from_ptr(word as *const std::ffi::c_char).to_string_lossy().into_owned();
    let s = play::toggle_text(&w, &mut *switch);
    let b = s.as_bytes();
    let n = b.len().min((max.max(1) - 1) as usize);
    std::ptr::copy_nonoverlapping(b.as_ptr(), out, n);
    *out.add(n) = 0;
    n as i32
}


pub(crate) fn put_fields(w: &world::World, out: *mut u8, cap: usize) -> i32 {
    let o = quicksave::field_bytes(w);
    if o.len() > cap {
        return E_ARG;
    }
    // SAFETY: the caller gives `cap` bytes at `out`.
    unsafe { std::ptr::copy_nonoverlapping(o.as_ptr(), out, o.len()) };
    o.len() as i32
}


/// quickrestore_diff: the world's fields by name after `quicksave::restore` of `q` over the day save `day`
/// (`quicksave::field_table`: u8 name length, name, u32 length, bytes). Result: the bytes written.
///
/// # Safety
/// The paths are C strings; `q`: `q_len` bytes; `out`: `cap` bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_quick_fields(iso_path: *const c_char, exe_path: *const c_char, day_path: *const c_char,
                                           q: *const u8, q_len: usize, out: *mut u8, cap: usize) -> i32 {
    let (Some(iso), Some(exe), Some(day)) = (cstr(iso_path), cstr(exe_path), cstr(day_path)) else { return E_ARG };
    let (q, out) = (q as usize, out as usize);
    guard(move || {
        let Ok(jagged) = jagged_dat(iso, exe) else { return E_FILE };
        let Ok(mut w) = world::World::load(iso, exe, day) else { return E_FILE };
        let q = std::slice::from_raw_parts(q as *const u8, q_len);
        if quicksave::restore(&mut w, &jagged, q).is_err() {
            return E_FILE;
        }
        put_fields(&w, out as *mut u8, cap)
    })
}


/// loadgame_diff: the world's fields by name after `World::from_parts` on the day save `save`.
///
/// # Safety
/// The paths are C strings; `save`: `save_len` bytes; `out`: `cap` bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_day_fields(iso_path: *const c_char, exe_path: *const c_char, save: *const u8,
                                         save_len: usize, out: *mut u8, cap: usize) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso_path), cstr(exe_path)) else { return E_ARG };
    let (save, out) = (save as usize, out as usize);
    guard(move || {
        let files = match world_files(iso, exe) {
            Ok(f) => f,
            Err(e) => return e,
        };
        let save = std::slice::from_raw_parts(save as *const u8, save_len);
        let Ok(w) = world::World::from_parts(exe, &files.0, &files.1, save) else { return E_FILE };
        put_fields(&w, out as *mut u8, cap)
    })
}


/// loadsector_diff: the world's fields by name after the day save `save` and a sector entry
/// (`enter::enter_world`: the job of LoadTacticalSector? 0x2AD20 with EAX 0) from the random seed `seed`.
/// `*end_seed` = the seed after the entry. Result: the byte count, or an error below 0.
///
/// # Safety
/// The paths are C strings; `save`: `save_len` bytes; `out`: `cap` bytes; `end_seed`: one u32.
#[no_mangle]
pub unsafe extern "C" fn ja1f_enter_fields(iso_path: *const c_char, exe_path: *const c_char, save: *const u8,
                                           save_len: usize, seed: u32, out: *mut u8, cap: usize,
                                           end_seed: *mut u32) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso_path), cstr(exe_path)) else { return E_ARG };
    let (save, out, end_seed) = (save as usize, out as usize, end_seed as usize);
    guard(move || {
        let files = match world_files(iso, exe) {
            Ok(f) => f,
            Err(e) => return e,
        };
        let save = std::slice::from_raw_parts(save as *const u8, save_len);
        let Ok(mut w) = world::World::from_parts(exe, &files.0, &files.1, save) else { return E_FILE };
        // Noise in every field the entry starts again: a reset the port lacks shows up as a mismatch.
        {
            let u = &mut w.update;
            u.first_hit = 0x55;
            u.turn_flag = 0x55;
            u.turn_clock = 0x5555;
            u.redraw_pending = 0x5555;
            u.squad_lost = 0x55;
            u.enemies_warned = 0x55;
            u.quit_tactical = 0x55;
            u.dead_mercs = 0x55;
            u.dead_allies = 0x55;
            u.dead_npc = 0x55;
            u.enemy_deaths = 0x55;
            u.redraw_next = 0x55;
            u.weather_tire = 0x55;
        }
        w.small_panel = 0x55;
        w.strip_flag = 0x55;
        w.inv.strip_box = 0x55;
        w.inv.face_left = 0x55;
        let Ok((_, end, _)) = enter::enter_world(iso, exe, &mut w, seed) else { return E_FILE };
        *(end_seed as *mut u32) = end;
        let mut p = play::Play::new(end);
        let c = &mut p.cursor;
        (c.marker_kind, c.marker_tile, c.marker_blink, c.blink_timer, c.mark_timer) = (0x55, 0x55, 0x55, 0x55, 0x55);
        (c.over_map, c.mode, c.value, c.tile, c.ap) = (0x55, 0x55, 0x55, 0x55, 0x55);
        p.scroll = viewmode::Scroll { dy: 0x55, dx: 0x55, hover: 0x55, delay: 0x55 };
        p.hover.lit = 0x55;
        p.slots.hover = 0x55;
        p.sector_start(&mut w);
        put_enter_fields(&w, &p, out as *mut u8, cap)
    })
}


/// The world's fields and the front-end state of the sector entry (see `ja1f_enter_fields`).
///
/// # Safety
/// `out`: `cap` bytes.
unsafe fn put_enter_fields(w: &world::World, p: &play::Play, out: *mut u8, cap: usize) -> i32 {
    let n = put_fields(w, out, cap);
    if n < 0 {
        return n;
    }
    let (c, sc) = (&p.cursor, &p.scroll);
    let mut o = Vec::new();
    let i4 = |v: i32| v.to_le_bytes().to_vec();
    for (name, b) in [("c.marker_kind", i4(c.marker_kind)), ("c.marker_tile", i4(c.marker_tile)),
                      ("c.marker_blink", i4(c.marker_blink)), ("c.blink_timer", i4(c.blink_timer)),
                      ("c.mark_timer", i4(c.mark_timer)), ("c.over_map", vec![c.over_map]), ("c.mode", vec![c.mode]),
                      ("c.value", vec![c.value]), ("c.tile", i4(c.tile)), ("c.ap", i4(c.ap)),
                      ("c.scroll_dy", vec![sc.dy as u8]), ("c.scroll_dx", vec![sc.dx as u8]),
                      ("c.scroll_hover", i4(sc.hover)), ("c.scroll_delay", i4(sc.delay)),
                      ("c.lit", vec![p.hover.lit]), ("c.slot_hover", vec![p.slots.hover]),
                      ("c.strip_box", vec![w.inv.strip_box]), ("c.quit_tactical", vec![w.update.quit_tactical]),
                      ("c.strip_flag", vec![w.strip_flag])] {
        o.push(name.len() as u8);
        o.extend_from_slice(name.as_bytes());
        o.extend_from_slice(&(b.len() as u32).to_le_bytes());
        o.extend_from_slice(&b);
    }
    if n as usize + o.len() > cap {
        return E_ARG;
    }
    std::ptr::copy_nonoverlapping(o.as_ptr(), (out as *mut u8).add(n as usize), o.len());
    n + o.len() as i32
}


/// squadlost_diff: enter the sector of the day save (as `ja1f_enter_fields`), noise in the state that SquadLost?
/// 0x3A32C sets (the original gets the same noise), `sel` selected, then `Play::squad_lost_move`.
///
/// # Safety
/// As `ja1f_enter_fields`.
#[no_mangle]
pub unsafe extern "C" fn ja1f_squadlost_fields(iso_path: *const c_char, exe_path: *const c_char, save: *const u8,
                                               save_len: usize, seed: u32, sel: u8, out: *mut u8, cap: usize,
                                               end_seed: *mut u32) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso_path), cstr(exe_path)) else { return E_ARG };
    let (save, out, end_seed) = (save as usize, out as usize, end_seed as usize);
    guard(move || {
        let files = match world_files(iso, exe) {
            Ok(f) => f,
            Err(e) => return e,
        };
        let save = std::slice::from_raw_parts(save as *const u8, save_len);
        let Ok(mut w) = world::World::from_parts(exe, &files.0, &files.1, save) else { return E_FILE };
        let Ok((_, end, _)) = enter::enter_world(iso, exe, &mut w, seed) else { return E_FILE };
        let mut p = play::Play::new(end);
        p.sector_start(&mut w);
        p.files = Some((iso.to_string(), exe.to_string()));
        w.combat = 1;
        w.selected = sel;
        w.update.screen_drawn = 0;
        w.update.view_hold = 1;
        w.update.turn_shown = 1;
        p.cursor.over_map = 0;
        p.cursor.mode = 3;
        panel::take_face_lights(); // only the move's frame changes count (ja1f_take_face_lights)
        if let Err(m) = p.squad_lost_move(&mut w) {
            crate::elog!("squad_lost_move: {}", m);
            return E_FILE;
        }
        *(end_seed as *mut u32) = p.host.rng.seed;
        put_enter_fields(&w, &p, out as *mut u8, cap)
    })
}


/// aimhired_diff: `aim::hired_text` of the 90-byte profile record `pr` (AimAlreadyHiredMsg? 0x2306C).
/// `info[0]` = the box's text x (0x42 = 66 at the left, 0 = centred), `info[1]` = its time limit. Result: text length.
///
/// # Safety
/// `pr`: 90 bytes; `out`: `max` bytes; `info`: 2 values.
#[no_mangle]
pub unsafe extern "C" fn ja1f_hired_text(pr: *const u8, out: *mut u8, max: i32, info: *mut i32) -> i32 {
    let (t, left) = aim::hired_text(std::slice::from_raw_parts(pr, 90));
    *info = if left { 0x42 } else { 0 };
    *info.add(1) = aim::HIRED_MS as i32;
    put_text(&t, out, max)
}


/// msgtext_diff: `play::sees_text` of the 512-byte record `rec` (MsgSeesEnemies 0x11448). Result: the text length.
///
/// # Safety
/// `rec`: 512 bytes; `out`: `max` bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_sees_text(rec: *const u8, out: *mut u8, max: i32) -> i32 {
    put_text(&play::sees_text(std::slice::from_raw_parts(rec, 512)), out, max)
}


/// msgtext_diff: `sighting::weapon_text` of the 512-byte record `rec` (WeaponStatusText 0x56F4C).
///
/// # Safety
/// `rec`: 512 bytes; `out`: `max` bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_weapon_text(rec: *const u8, out: *mut u8, max: i32) -> i32 {
    put_text(sighting::weapon_text(std::slice::from_raw_parts(rec, 512)).as_bytes(), out, max)
}


/// msgtext_diff: `play::guards_text` (count, number) (0x1F724 + MsgStrInt 0x27CE0); `ms`: the box time.
///
/// # Safety
/// `out`: `max` bytes; `ms`: one u32.
#[no_mangle]
pub unsafe extern "C" fn ja1f_guards_text(count: i32, number: i32, out: *mut u8, max: i32, ms: *mut u32) -> i32 {
    *ms = play::STATUS_MS;
    put_text(play::guards_text(count, number).as_bytes(), out, max)
}


/// msgtext_diff: the text of host op 213 hears_msg (MsgHearsNoise? 0x72A60).
///
/// # Safety
/// `rec`: 512 bytes; `out`: `max` bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_hears_text(rec: *const u8, level: i32, kind: i32, dir: i32, out: *mut u8, max: i32) -> i32 {
    let rec = std::slice::from_raw_parts(rec, 512);
    put_text(play::hears_text(rec, level, kind, dir).as_bytes(), out, max)
}


/// msgtext_diff: the text of host op 335 battle_msg.
///
/// # Safety
/// `out`: `max` bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_battle_text(t: i32, n: i32, out: *mut u8, max: i32) -> i32 {
    put_text(play::battle_text(t, n).as_bytes(), out, max)
}


/// msgtext_diff: the text of host op 125 message; -1 for no text.
///
/// # Safety
/// `out`: `max` bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_message_text(text: i32, out: *mut u8, max: i32) -> i32 {
    match play::message_text(text) {
        Some(t) => put_text(t.as_bytes(), out, max),
        None => -1,
    }
}


/// msgtext_diff: the turn banner of `kind`; `colour`: one i32; -1 for no banner.
///
/// # Safety
/// `out`: `max` bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_banner(kind: i32, out: *mut u8, max: i32, colour: *mut i32) -> i32 {
    match play::Banner::from_kind(kind) {
        Some(b) => {
            *colour = b.colour as i32;
            put_text(b.text.as_bytes(), out, max)
        }
        None => -1,
    }
}


/// msgtext_diff: the box of host op 203 (MsgEnemiesNearby 0x1B0EC); `ms`: the box time.
///
/// # Safety
/// `out`: `max` bytes; `ms`: one u32.
#[no_mangle]
pub unsafe extern "C" fn ja1f_nearby_msg(out: *mut u8, max: i32, ms: *mut u32) -> i32 {
    let (text, time) = play::nearby_box();
    *ms = time;
    put_text(text.as_bytes(), out, max)
}


/// msgtext_diff: the sighting part of the loop head (`sighting::loop_head_with`, FUN_56D3C 0x56D3C) with the Merc
/// message call logged. `sight`: in/out slot, how, near, fx_id (4 bytes). `called`: 1 when the message call ran,
/// with `slot_how_near` = its slot, how, near. Result: the text length, or 0 with no call.
///
/// # Safety
/// `soldiers`: 48 x 512 bytes; `fx_anims`: 16 x 0x12 bytes; `sight`: 4 bytes; `called`: one byte;
/// `slot_how_near`: 3 bytes; `out`: `max` bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_sight_head(soldiers: *mut u8, fx_anims: *const u8, sight: *mut u8, called: *mut u8,
                                         slot_how_near: *mut u8, out: *mut u8, max: i32) -> i32 {
    let mut w: host::Ja1World = std::mem::zeroed();
    w.soldiers = soldiers;
    w.fx_anims = fx_anims;
    w.fx_id = *sight.add(3);
    let mut s = sighting::Sight { slot: *sight, how: *sight.add(1) as i8, near: *sight.add(2) };
    let mut len = 0;
    *called = 0;
    sighting::loop_head_with(&mut s, &mut w, |slot, how, near, text| {
        *called = 1;
        *slot_how_near = slot;
        *slot_how_near.add(1) = how as u8;
        *slot_how_near.add(2) = near as u8;
        len = put_text(text.as_bytes(), out, max);
        None
    });
    *sight = s.slot;
    *sight.add(1) = s.how as u8;
    *sight.add(2) = s.near;
    *sight.add(3) = w.fx_id;
    len
}


/// Quick Save 0x2D880 vs the port: restore the original's QUICK.SAV image `q` on a world loaded from `day_path`
/// (quick-save.md) and write it again with `fill` in the bytes no world field holds (0 = the port's file).
/// Returns the number of bytes written, or E_ARG / E_FILE.
///
/// # Safety
/// `iso_path`, `exe_path`, `day_path`: NUL-terminated paths; `q`: `q_len` bytes; `out`: `out_cap` bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_quick_rewrite(iso_path: *const c_char, exe_path: *const c_char,
                                            day_path: *const c_char, q: *const u8, q_len: usize, fill: i32,
                                            out: *mut u8, out_cap: usize) -> i32 {
    let (Some(iso), Some(exe), Some(day)) = (cstr(iso_path), cstr(exe_path), cstr(day_path)) else { return E_ARG };
    if q.is_null() || out.is_null() || q_len > 1 << 24 {
        return E_ARG;
    }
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
        let q = std::slice::from_raw_parts(q as *const u8, q_len);
        let theme = match quicksave::restore(&mut w, &jagged, q) {
            Ok(t) => t,
            Err(_) => return E_FILE,
        };
        let bytes = quicksave::write_fill(&w, theme, fill as u8);
        if bytes.len() > out_cap {
            return E_ARG;
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), out as *mut u8, bytes.len());
        bytes.len() as i32
    })
}


/// The wrapper of the inventory screen 0x54D50 after the screen: invscreen::after_screen + wrapper_end, the code the
/// window runs. `opener` = the merc that opened the screen, `mode` = the view mode, `ends` = panel ends (in and out).
/// Result: 0, or with fan fix F72 0x100 | the slot that the caller selects (SelectSoldier?(slot, 1, 0), 1.15m 0x54D1C).
///
/// # Safety
/// `w` / `h` valid library world and host; `ends` one byte.
#[no_mangle]
pub unsafe extern "C" fn ja1f_inv_after(w: *mut host::Ja1World, h: *const host::Ja1Host, opener: i32, mode: i32, ends: *mut u8) -> i32 {
    if w.is_null() || h.is_null() || ends.is_null() || !(0..48).contains(&opener) {
        return E_ARG;
    }
    let (wp, hp, ep) = (w as usize, h as usize, ends as usize);
    guard(move || {
        let chosen = invscreen::after_screen(wp as *mut host::Ja1World, hp as *const host::Ja1Host, opener as usize);
        invscreen::wrapper_end(mode as u8, &mut *(ep as *mut u8));
        chosen.map_or(0, |c| 0x100 | c as i32)
    })
}


/// Fan fix F72: the wrapper 0x54D50 before the screen (1.15m 0x54DA6): invscreen::before_screen.
///
/// # Safety
/// `w` a valid library world.
#[no_mangle]
pub unsafe extern "C" fn ja1f_inv_before(w: *mut host::Ja1World) -> i32 {
    if w.is_null() {
        return E_ARG;
    }
    let wp = w as usize;
    guard(move || {
        invscreen::before_screen(wp as *mut host::Ja1World);
        0
    })
}


/// cursor.md "Debug keys (level 4)" 1, Ctrl+R: the full clips on the 8 merc records `soldiers` (8 x 512 bytes, changed
/// in place) with the item table `item_types` (136 x 12 bytes). Returns 0 or an error code.
#[no_mangle]
pub unsafe extern "C" fn ja1f_full_clips(soldiers: *mut u8, item_types: *const u8) -> i32 {
    if soldiers.is_null() || item_types.is_null() {
        return E_ARG;
    }
    let (s, t) = (soldiers as usize, item_types as usize);
    guard(move || {
        let s = std::slice::from_raw_parts_mut(s as *mut u8, 8 * 512);
        let t = std::slice::from_raw_parts(t as *const u8, 136 * 12);
        debugkeys::full_clips(s, t);
        0
    })
}


/// The nickname of the guide offer's box for profile `p` over the `len` bytes of `profiles`, into `out` (16 bytes).
/// Returns its length.
#[no_mangle]
pub unsafe extern "C" fn ja1f_guide_nick(profiles: *const u8, len: usize, p: i32, out: *mut u8) -> i32 {
    if profiles.is_null() || out.is_null() {
        return E_ARG;
    }
    let (profiles, out) = (profiles as usize, out as usize);
    guard(move || {
        let n = mapui::guide_nick(std::slice::from_raw_parts(profiles as *const u8, len), p as u8);
        let k = n.len().min(16);
        std::slice::from_raw_parts_mut(out as *mut u8, 16)[..k].copy_from_slice(&n[..k]);
        k as i32
    })
}


/// sayagain_diff: `balloon::again_text` on the save `save` with `last_quote` = `quote`, the byte after it = `member`,
/// the nicknames of the profiles `k` and `member` poked in. out = k, the name's length, the name, the text. Returns
/// the bytes written, 0 when k names nobody, or E_ARG / E_FILE.
#[no_mangle]
pub unsafe extern "C" fn ja1f_again_text(iso_path: *const c_char, exe_path: *const c_char, save: *const c_char, quote: *const u8, member: u8,
                                         nick_k: *const c_char, nick_m: *const c_char, text_buf: *const c_char, out: *mut u8, cap: i32) -> i32 {
    let (Some(iso), Some(exe), Some(save), Some(nk), Some(nm), Some(tb)) = (cstr(iso_path), cstr(exe_path), cstr(save), cstr(nick_k), cstr(nick_m), cstr(text_buf)) else { return E_ARG };
    if quote.is_null() || out.is_null() || cap < 1 {
        return E_ARG;
    }
    let (qa, ou) = (quote as usize, out as usize);
    guard(move || {
        let Ok(mut w) = world::World::load(iso, exe, save) else { return E_FILE };
        w.last_quote.copy_from_slice(std::slice::from_raw_parts(qa as *const u8, 6));
        w.quote_member = member;
        w.text_buf.fill(0);
        w.text_buf[..tb.len()].copy_from_slice(tb.as_bytes());
        let mut poke = |p: usize, n: &str| {
            if p < 64 {
                let r = &mut w.profiles[p * 0x5A..p * 0x5A + 10];
                r.fill(0);
                r[..n.len().min(10)].copy_from_slice(&n.as_bytes()[..n.len().min(10)]);
            }
        };
        poke(*(qa as *const u8) as usize, nk);
        poke(member as usize, nm);
        let Some((k, name, text)) = balloon::again_text(iso, exe, &w) else { return 0 };
        let mut v = vec![k, name.len() as u8];
        v.extend(&name);
        v.extend(&text);
        let o = std::slice::from_raw_parts_mut(ou as *mut u8, cap as usize);
        let n = v.len().min(cap as usize);
        o[..n].copy_from_slice(&v[..n]);
        n as i32
    })
}


/// LoadInvDat 0x38190: the INV.DAT buffer of invdraw::inv_data for a buffer at `base` (pointers as the original writes
/// them). `same` = 1 when a second call gives the same data without a new file read (the once flag 0x949F0).
#[no_mangle]
pub unsafe extern "C" fn ja1f_inv_image(iso_path: *const c_char, exe_path: *const c_char, base: u32, out: *mut u8, cap: i32,
                                        same: *mut i32) -> i32 {
    if iso_path.is_null() || exe_path.is_null() || out.is_null() || same.is_null() {
        return E_ARG;
    }
    let (Ok(iso), Ok(exe)) = (CStr::from_ptr(iso_path).to_str(), CStr::from_ptr(exe_path).to_str()) else { return E_ARG };
    let d = match invdraw::inv_data(iso, exe) {
        Ok(d) => d,
        Err(r) => return r,
    };
    let Ok(again) = invdraw::inv_data(iso, exe) else { return E_FILE };
    *same = std::sync::Arc::ptr_eq(&d, &again) as i32;
    // Insert #14788: the CD part only (the baseball picture and the empty places before it are port additions).
    let n = d.inv_off.get(ja1logic::perks::BALL_PIC as usize).copied().unwrap_or(d.inv.len()).min(d.inv.len());
    if n > cap as usize {
        return E_ARG;
    }
    let o = std::slice::from_raw_parts_mut(out, n);
    o.copy_from_slice(&d.inv[..n]);
    for (t, &e) in o.chunks_exact_mut(4).zip(d.inv_off.iter().take_while(|&&e| e < n)) {
        t.copy_from_slice(&base.wrapping_add(e as u32).to_le_bytes());
    }
    n as i32
}


/// ArcSeek 0x534A4 on the archive bytes: writes offset and size. Returns 0, or -2 when no member has that name.
/// # Safety
/// `arc` holds `len` bytes, `member` is a C string, `out` holds 2 values.
#[no_mangle]
pub unsafe extern "C" fn ja1f_find_member(arc: *const u8, len: i32, member: *const c_char, out: *mut i32) -> i32 {
    if arc.is_null() || member.is_null() || out.is_null() || len < 0 {
        return E_ARG;
    }
    let Ok(name) = CStr::from_ptr(member).to_str() else { return E_ARG };
    match sab::find_member(std::slice::from_raw_parts(arc, len as usize), name) {
        Some((o, s)) => {
            *out = o as i32;
            *out.add(1) = s as i32;
            0
        }
        None => -2,
    }
}


/// OpenInvExtra 0x25CA4: the archive name as folder + "\\" + file. Returns the length.
#[no_mangle]
pub unsafe extern "C" fn ja1f_inv_extra_name(out: *mut u8, cap: i32) -> i32 {
    let n = format!("{}\\{}", sound::INV_EXTRA.0, sound::INV_EXTRA.1);
    if out.is_null() || n.len() as i32 + 1 > cap {
        return E_ARG;
    }
    let o = std::slice::from_raw_parts_mut(out, n.len() + 1);
    o[..n.len()].copy_from_slice(n.as_bytes());
    o[n.len()] = 0;
    n.len() as i32
}


/// invextra_diff: PlayInvExtra? 0x25AD8 on a tape of 4 ints per poll (ms since the box showed, button level, key byte or -1,
/// speech busy after this poll's refill). `playing` = the speech channel is busy after the start. out gets text lines: "start
/// MEMBER", "box TEXT", "boxend", "poll MODE", "refill", "queue KEY". Returns the bytes written, or E_ARG.
#[no_mangle]
pub unsafe extern "C" fn ja1f_inv_extra(snd: i32, txt: i32, subtitles: i32, playing: i32, start: i32, tape: *const i32, n: i32,
                                        out: *mut u8, cap: i32) -> i32 {
    if tape.is_null() || out.is_null() || n < 1 || cap < 1 {
        return E_ARG;
    }
    struct T<'a> {
        tape: &'a [i32],
        i: usize,
        ms: i32,
        busy: bool,
        playing: bool,
        log: String,
    }
    impl invextra::Host for T<'_> {
        fn start(&mut self, member: &str, rate: i32, volume: i32) {
            self.log.push_str(&format!("start {} {} {}\n", member, rate, volume));
            self.busy = self.playing;
        }
        fn show_box(&mut self, text: &str) -> Result<(), i32> {
            self.log.push_str(&format!("box {}\n", text));
            Ok(())
        }
        fn box_end(&mut self) {
            self.log.push_str("boxend\n");
        }
        fn poll(&mut self, mode: i32) -> Option<invextra::Poll> {
            let r = self.tape.get(self.i * 4..self.i * 4 + 4)?;
            self.i += 1;
            self.ms = r[0];
            self.log.push_str(&format!("poll {}\n", mode));
            Some(invextra::Poll { buttons: r[1] as u8, keys: if r[2] >= 0 { vec![r[2] as u8] } else { Vec::new() } })
        }
        fn elapsed(&mut self) -> i32 {
            self.ms
        }
        fn speaking(&mut self) -> bool {
            self.busy
        }
        fn refill(&mut self) {
            self.log.push_str("refill\n");
            self.busy = self.tape[(self.i - 1) * 4 + 3] != 0;
        }
        fn queue(&mut self, key: u8) {
            self.log.push_str(&format!("queue {}\n", key));
        }
    }
    let (member, text) = invscreen::extra_names(snd, txt);
    let mut t = T { tape: std::slice::from_raw_parts(tape, n as usize * 4), i: 0, ms: 0, busy: false, playing: playing != 0,
                    log: String::new() };
    let _ = invextra::run(&mut t, member, text, subtitles != 0, start as u8);
    let b = t.log.as_bytes();
    let k = b.len().min(cap as usize);
    std::ptr::copy_nonoverlapping(b.as_ptr(), out, k);
    k as i32
}


/// smallrows_diff: LoadQuestRecord 0x614D4; `out` holds 250 bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_quest_record(q: *const u8, len: usize, n: i32, out: *mut u8) {
    play::quest_record(Some(std::slice::from_raw_parts(q, len)), n, std::slice::from_raw_parts_mut(out, 250));
}


/// smallrows_diff: ClearMarksBeforeQuote? 0x11418; `io` = over_map, wobble dx, wobble dy, ap, tile.
#[no_mangle]
pub unsafe extern "C" fn ja1f_clear_marks(io: *mut i32) {
    let v = std::slice::from_raw_parts_mut(io, 5);
    let mut c = cursor::CursorState { over_map: v[0] as u8, wobble_dx: v[1] as _, wobble_dy: v[2] as _, ap: v[3] as _, tile: v[4] as _, ..Default::default() };
    cursor::clear_marks_before_quote(&mut c);
    v[0] = c.over_map as i32;
    v[1] = c.wobble_dx as i32;
    v[2] = c.wobble_dy as i32;
    v[3] = c.ap as i32;
    v[4] = c.tile as i32;
}


/// smallrows_diff: InitTempFiles 0x38038. `files`: 1 = sector file k exists (`n` entries); `replay`: the record count.
#[no_mangle]
pub unsafe extern "C" fn ja1f_init_temp_files(files: *mut u8, n: usize, replay: *mut i32) {
    let f = std::slice::from_raw_parts_mut(files, n);
    let mut tmp: Vec<Option<Vec<u8>>> = f.iter().map(|&b| if b != 0 { Some(Vec::new()) } else { None }).collect();
    let mut log = vec![[0u8; 3]; *replay as usize];
    world::init_temp_files(&mut tmp, &mut log);
    for (i, b) in f.iter_mut().enumerate() {
        *b = tmp.get(i).map_or(0, |t| t.is_some() as u8);
    }
    *replay = log.len() as i32;
}


/// smallrows_diff: ShowAllStatPopups 0x40024. Returns the slot count; `out` 8 bytes; `over` = over_map in and out.
#[no_mangle]
pub unsafe extern "C" fn ja1f_key_s(soldiers: *const u8, over: *mut u8, out: *mut u8) -> i32 {
    let ks = screen::key_s(std::slice::from_raw_parts(soldiers, 8 * REC), &mut *over);
    std::slice::from_raw_parts_mut(out, ks.len()).copy_from_slice(&ks);
    ks.len() as i32
}


/// stripbuttons_diff: StopWalk 0x104C8; `io` = view_hold, turn_shown. Returns the last shaded element of the frame.
#[no_mangle]
pub unsafe extern "C" fn ja1f_stop_walk(slot: u8, flag: i32, combat: u8, selected: u8, io: *mut u8) -> i32 {
    let (mut v, mut t) = (*io, *io.add(1));
    strips::set_shade_last(0);
    strips::stop_walk(slot, flag, combat, selected, &mut v, &mut t);
    *io = v;
    *io.add(1) = t;
    strips::shade_of(v)
}


/// smallrows_diff: 0x1CB78. Returns -1 for TacticalRedraw(1), else AL for OverviewRedraw(1, AL, 0, 0).
#[no_mangle]
pub extern "C" fn ja1f_redraw_choice(mode: u8, al: u8) -> i32 {
    viewmode::redraw_choice(mode, al).map_or(-1, |a| a as i32)
}


/// smallrows_diff: 0x4E700. `kind` 0 = no slot in use, 1 = cancel, else a chosen slot. Writes the message (NUL ended) into
/// `text` (64 B; empty = no box); returns 1 when LoadGame runs.
#[no_mangle]
pub unsafe extern "C" fn ja1f_restore_steps(kind: i32, text: *mut u8) -> i32 {
    use saveslots::Outcome::*;
    let (m, load) = saveslots::restore_steps(match kind { 0 => NoSaves, 1 => Cancel, _ => Slot(0) });
    let t = std::slice::from_raw_parts_mut(text, 64);
    t.fill(0);
    if let Some(m) = m {
        t[..m.len()].copy_from_slice(m.as_bytes());
    }
    load as i32
}


/// quickrestore_diff: `quicksave::after_restore(theme)` as [over_map, playing theme, started theme or -1].
///
/// # Safety
/// `out` holds 3 ints.
#[no_mangle]
pub unsafe extern "C" fn ja1f_quick_after(theme: i32, out: *mut i32) {
    let (o, p, s) = quicksave::after_restore(theme as i16);
    *out = o as i32;
    *out.add(1) = p as i32;
    *out.add(2) = s.map_or(-1, |t| t as i32);
}


/// Test hook (waitms_diff): WaitMs? 0x67F48 over a tape of polls, rows of 4 bytes (elapsed low, elapsed high, buttons,
/// arrival count). A row's arrival count takes that many bytes from `keys` into the key queue. `iv`: [ms, start flags,
/// old key byte], then out: [answer, rows used, key byte, flags, keys left]. Returns 0.
#[no_mangle]
pub unsafe extern "C" fn ja1f_waitms(tape: *const u8, n: i32, keys: *const u8, nkeys: i32, iv: *mut i32) -> i32 {
    let tape = std::slice::from_raw_parts(tape, n as usize * 4);
    let keys = std::slice::from_raw_parts(keys, nkeys as usize);
    let iv = std::slice::from_raw_parts_mut(iv, 8);
    let mut w = invextra::WaitMs::new(iv[0], iv[1] as u8, iv[2] as u8);
    let (mut q, mut next, mut pos) = (std::collections::VecDeque::new(), 0usize, 0usize);
    let answer = loop {
        let Some(r) = tape.chunks(4).nth(pos) else { break -1 };
        let elapsed = i32::from(r[0]) | i32::from(r[1]) << 8;
        // The timer comes before the poll: a timed end leaves this row unread.
        if !w.in_release() && iv[0] <= elapsed {
            break w.step(elapsed, 0, None).map_or(-1, i32::from);
        }
        pos += 1;
        for _ in 0..r[3] {
            q.push_back(keys[next]);
            next += 1;
        }
        let key = if w.in_release() {
            None
        } else {
            q.pop_front().map(|k| if k == 0 { q.pop_front().unwrap_or(0) } else { k })
        };
        if let Some(a) = w.step(elapsed, r[2], key) {
            break i32::from(a);
        }
    };
    iv[3] = answer;
    iv[4] = pos as i32;
    iv[5] = i32::from(w.last_key);
    iv[6] = i32::from(w.flags());
    iv[7] = q.len() as i32;
    0
}


/// Test hook (waitms_diff): WaitKeyOrClick 0x67F34 over the tape of `ja1f_waitms` (the elapsed bytes are not read).
/// `iv`: [unused, start flags, old key byte], then out: [1, rows used, key byte, flags, keys left]. Returns 0.
#[no_mangle]
pub unsafe extern "C" fn ja1f_waitkey(tape: *const u8, n: i32, keys: *const u8, nkeys: i32, iv: *mut i32) -> i32 {
    let tape = std::slice::from_raw_parts(tape, n as usize * 4);
    let keys = std::slice::from_raw_parts(keys, nkeys as usize);
    let iv = std::slice::from_raw_parts_mut(iv, 8);
    let mut w = invextra::WaitKey::new(iv[1] as u8, iv[2] as u8);
    let (mut q, mut next, mut pos) = (std::collections::VecDeque::new(), 0usize, 0usize);
    let answer = loop {
        let Some(r) = tape.chunks(4).nth(pos) else { break -1 };
        pos += 1;
        for _ in 0..r[3] {
            q.push_back(keys[next]);
            next += 1;
        }
        let key = if w.in_release() {
            None
        } else {
            q.pop_front().map(|k| if k == 0 { q.pop_front().unwrap_or(0) } else { k })
        };
        if w.step(r[2], key) {
            break 1;
        }
    };
    iv[3] = answer;
    iv[4] = pos as i32;
    iv[5] = i32::from(w.last_key);
    iv[6] = i32::from(w.flags());
    iv[7] = q.len() as i32;
    0
}


/// Test hook (pressbtn_diff): the hold of a pressed button over a tape of queue rows (buttons only: the moves do not
/// count). `out`: [rows used, x the mouse goes to, y]. Returns 0, or -1 when the tape ends first.
#[no_mangle]
pub unsafe extern "C" fn ja1f_button_hold(x: i32, y: i32, tape: *const u8, n: i32, out: *mut i32) -> i32 {
    let tape = std::slice::from_raw_parts(tape, n as usize);
    let out = std::slice::from_raw_parts_mut(out, 3);
    let h = pointer::ButtonHold::press((x, y));
    for (i, b) in tape.iter().enumerate() {
        if let Some((sx, sy)) = h.step(*b) {
            out[0] = i as i32 + 1;
            out[1] = sx;
            out[2] = sy;
            return 0;
        }
    }
    -1
}


/// Test hook (waitms_diff): EscPressed? 0x67300 on a key queue, `calls` times. `out` gets one answer byte per call.
/// Returns the bytes left in the queue.
#[no_mangle]
pub unsafe extern "C" fn ja1f_esc_pressed(keys: *const u8, nkeys: i32, calls: i32, out: *mut u8) -> i32 {
    let mut q: std::collections::VecDeque<u8> = std::slice::from_raw_parts(keys, nkeys as usize).iter().copied().collect();
    for i in 0..calls as usize {
        *out.add(i) = u8::from(invextra::esc_pressed(&mut q));
    }
    q.len() as i32
}


/// Host op 57 of the end of day (eod::EodHost, DrawMercText 0x27B38) on the picture `screen` (64000 bytes): soldier 0
/// is the record `rec` (512 bytes), `n` 3 or 4 picks the text. For retreat line tests. Returns 0 when it drew.
///
/// # Safety
/// The paths are C strings, `rec` holds 512 bytes and `screen` 64000 bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_retreat_line(iso: *const c_char, exe: *const c_char, rec: *const u8, n: i32,
                                           screen: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    let t0 = match common(iso) {
        Ok(c) => c.remap[0],
        Err(e) => return e,
    };
    let mut e = eod::EodHost::new(iso, exe, t0, None);
    e.op(254, &[3], None);
    let s = std::slice::from_raw_parts_mut(screen, 64000);
    e.s.copy_from_slice(s);
    let sol = std::slice::from_raw_parts(rec, 512);
    e.op(57, &[0, n, 1500], Some(sol));
    if e.texts != 1 {
        return E_FILE;
    }
    s.copy_from_slice(&e.s);
    0
}


/// The text of play::merc_text or play::dead_text (MsgMercText 0x15910). Returns its length, -1 when there is no message.
///
/// # Safety
/// `rec` holds 512 bytes, `out` holds `cap` bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_merc_text(rec: *const u8, text: i32, out: *mut u8, cap: i32) -> i32 {
    let rec = std::slice::from_raw_parts(rec, 512);
    // Code 100 = op 186's "NAME is dead!", the same routine in the original.
    let t = if text == 100 { play::dead_text(rec) } else { play::merc_text(rec, text) };
    let Some(t) = t else { return -1 };
    let n = t.len().min(cap as usize);
    std::slice::from_raw_parts_mut(out, n).copy_from_slice(&t.as_bytes()[..n]);
    n as i32
}


/// The stat-loss message state for tests: the fields of `World` that play::loss_set, loss_pass and the quick save use.
#[repr(C)]
pub struct LossIo {
    pub slot: i32,
    pub amount: i32,
    pub timer: i32,
    pub part: [u8; 16],
    pub stat: [u8; 16],
}


thread_local! {
    static LOSS_WORLD: std::cell::RefCell<Option<world::World>> = const { std::cell::RefCell::new(None) };
}


/// One step of the stat-loss message for lossmsg_diff on `io`, with the soldier records `soldiers` (size::SOLDIERS bytes):
/// mode 0 = play::loss_set (a, b, c); 1 = play::loss_pass; 2 = play::loss_timer_tick.
/// Returns 0, or for mode 1: 1 = a box (text in `out`, its length in `len`, `ms`), 2 = the team quote. Negative = error.
///
/// # Safety
/// The paths are C strings; the pointers are valid for the sizes above, `out` for `cap` bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_loss_step(iso: *const c_char, exe: *const c_char, soldiers: *const u8, io: *mut LossIo,
                                        mode: i32, a: i32, b: i32, c: i32, out: *mut u8, cap: i32, len: *mut i32,
                                        ms: *mut i32) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    LOSS_WORLD.with(|cell| {
        let mut cell = cell.borrow_mut();
        if cell.is_none() {
            match world::World::new_game(iso, exe, 0, 0) {
                Ok(w) => *cell = Some(w),
                Err(_) => return E_ARG,
            }
        }
        let Some(w) = cell.as_mut() else { return E_ARG };
        let n = w.soldiers.len();
        w.soldiers.copy_from_slice(std::slice::from_raw_parts(soldiers, n));
        let s = &mut *io;
        (w.loss_slot, w.accounts[0x8F], w.loss_timer) = (s.slot as u8, s.amount as u8, s.timer);
        (w.loss_part, w.loss_stat) = (s.part, s.stat);
        let mut r = 0;
        match mode {
            0 => play::loss_set(w, a, b, c),
            1 => match play::loss_pass(w) {
                Some(play::LossShow::Box(t, m)) => {
                    let k = t.len().min(cap as usize);
                    std::ptr::copy_nonoverlapping(t.as_ptr(), out, k);
                    *len = k as i32;
                    *ms = m as i32;
                    r = 1;
                }
                Some(play::LossShow::Quote) => r = 2,
                None => {}
            },
            _ => play::loss_timer_tick(&mut w.loss_timer),
        }
        (s.slot, s.amount, s.timer) = (w.loss_slot as i32, w.accounts[0x8F] as i32, w.loss_timer);
        (s.part, s.stat) = (w.loss_part, w.loss_stat);
        r
    })
}


/// world::main_words_text for main_diff: `words` holds `n` C strings one behind the other. Writes up to `cap` bytes of the text
/// to `out` and its length to `len`. Returns 1 when the program ends at an unknown word, else 0.
///
/// # Safety
/// `words` holds `n` C strings, `out` `cap` bytes, `len` is valid.
#[no_mangle]
pub unsafe extern "C" fn ja1f_main_words(words: *const u8, n: i32, out: *mut u8, cap: i32, len: *mut i32) -> i32 {
    let mut p = words as *const c_char;
    let mut list = Vec::new();
    for _ in 0..n {
        let c = CStr::from_ptr(p).to_bytes();
        list.push(c);
        p = p.add(c.len() + 1);
    }
    let (t, end) = world::main_words_text(&list);
    let k = t.len().min(cap as usize);
    std::ptr::copy_nonoverlapping(t.as_ptr(), out, k);
    *len = k as i32;
    end as i32
}


/// The values of the whole timer callback TacticalTimer? 0x5EE98 that have a place in the port (timer_diff).
#[repr(C)]
pub struct TimerIo {
    pub lock2: i32,
    pub lock: i32,
    pub lit: i32,
    pub hover: i32,
    pub delay: i32,
    pub ambient_t1: i32,
    pub ambient_t2: i32,
    pub mark_timer: i32,
    pub pause_blink: i32,
    pub cursor_blink: i32,
    pub small_panel: i32,
    pub panel_ends: i32,
    pub marker_tile: i32,
    pub marker_life: i32,
    pub marker_blink: i32,
    pub show_timer: i32,
    pub tick_step: i32,
    pub shown_slot: i32,
    pub spotted: i32,
    pub view_tile: i32,
    pub loss_timer: i32,
    pub busy_timer: i32,
    pub busy: i32,
    pub fast_timer: i32,
    pub turn_based: i32,
    pub turn_clock: i32,
    pub turn_tick: i32,
    pub ripple_timer: i32,
    pub stop_timer: i32,
    pub screen_drawn: i32,
    pub fuse_beep_timer: i32,
    pub fuse_beep: i32,
    pub anim_count: [i32; 10],
    pub anim_timer: [i32; 10],
    pub anim_tile: [i32; 10],
    pub fx_timer: [i32; 16],
}


thread_local! {
    pub(super) static TIMER_WORLD: std::cell::RefCell<Option<(world::World, play::PlayHost)>> = const { std::cell::RefCell::new(None) };
}


/// `n` ticks of the port's timer (play::timer_ticks + play::panel_countdown) on the given state, for the test of the
/// whole callback TacticalTimer? 0x5EE98. Returns 0, or a negative error.
///
/// # Safety
/// The paths are C strings; `soldiers`, `tiles`, `fx_anims` and `timed_fx` hold the world's buffer sizes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_timer_step(iso: *const c_char, exe: *const c_char, io: *mut TimerIo, soldiers: *mut u8,
                                         tiles: *mut u8, fx_anims: *mut u8, timed_fx: *mut u8, n: i32) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    TIMER_WORLD.with(|cell| {
        let mut cell = cell.borrow_mut();
        if cell.is_none() {
            match world::World::new_game(iso, exe, 0, 0) {
                Ok(w) => *cell = Some((w, play::PlayHost::new(1))),
                Err(_) => return E_ARG,
            }
        }
        let Some((w, host)) = cell.as_mut() else { return E_ARG };
        let (sn, tn, an, fn_) = (w.soldiers.len(), w.tiles.len(), w.fx_anims.len(), w.timed_fx.len());
        w.soldiers.copy_from_slice(std::slice::from_raw_parts(soldiers, sn));
        w.tiles.copy_from_slice(std::slice::from_raw_parts(tiles, tn));
        w.fx_anims.copy_from_slice(std::slice::from_raw_parts(fx_anims, an));
        w.timed_fx.copy_from_slice(std::slice::from_raw_parts(timed_fx, fn_));
        let v = &mut *io;
        let u = &mut w.update;
        u.round_lock2 = v.lock2 as u8;
        u.round_lock = v.lock as u8;
        u.ambient_t1 = v.ambient_t1;
        u.ambient_t2 = v.ambient_t2;
        u.show_timer = v.show_timer;
        u.tick_step = v.tick_step;
        u.shown_slot = v.shown_slot as _;
        u.spotted = v.spotted as _;
        u.view_tile = v.view_tile as _;
        u.busy_timer = v.busy_timer;
        w.busy = v.busy;
        u.fast_timer = v.fast_timer;
        w.turn_based = v.turn_based;
        u.turn_clock = v.turn_clock;
        u.turn_tick = v.turn_tick;
        u.ripple_timer = v.ripple_timer;
        u.stop_timer = v.stop_timer;
        u.screen_drawn = v.screen_drawn as _;
        u.fuse_beep_timer = v.fuse_beep_timer;
        u.fuse_beep = v.fuse_beep as _;
        w.loss_timer = v.loss_timer;
        w.small_panel = v.small_panel;
        w.panel_ends = v.panel_ends as u8;
        for k in 0..10 {
            let a = &mut host.anims.tiles[k];
            (a.count, a.timer, a.tile) = (v.anim_count[k], v.anim_timer[k], v.anim_tile[k] as i16);
        }
        host.anims.fx_timers.copy_from_slice(&v.fx_timer);
        let mut pause = pause::Pause { blink_timer: v.pause_blink, ..Default::default() };
        let mut cursor = cursor::CursorState::default();
        cursor.blink_timer = v.cursor_blink;
        cursor.mark_timer = v.mark_timer;
        cursor.marker_tile = v.marker_tile;
        cursor.marker_life = v.marker_life;
        cursor.marker_blink = v.marker_blink;
        let mut scroll = viewmode::Scroll { hover: v.hover, delay: v.delay, ..Default::default() };
        let mut lines = Vec::new();
        {
            let mut s = play::Session::new(w, host);
            play::timer_ticks(&mut s, &mut pause, &mut cursor, &mut scroll, &mut lines, n as u64);
        }
        for _ in 0..n {
            play::panel_countdown(w, v.lit as u8);
        }
        let u = &w.update;
        v.ambient_t1 = u.ambient_t1;
        v.ambient_t2 = u.ambient_t2;
        v.show_timer = u.show_timer;
        v.shown_slot = u.shown_slot as _;
        v.spotted = u.spotted as _;
        v.view_tile = u.view_tile as _;
        v.busy_timer = u.busy_timer;
        v.busy = w.busy;
        v.fast_timer = u.fast_timer;
        v.turn_based = w.turn_based;
        v.turn_clock = u.turn_clock;
        v.turn_tick = u.turn_tick;
        v.ripple_timer = u.ripple_timer;
        v.stop_timer = u.stop_timer;
        v.fuse_beep_timer = u.fuse_beep_timer;
        v.fuse_beep = u.fuse_beep as _;
        v.loss_timer = w.loss_timer;
        v.small_panel = w.small_panel;
        v.panel_ends = w.panel_ends as i32;
        for k in 0..10 {
            let a = &host.anims.tiles[k];
            (v.anim_count[k], v.anim_timer[k], v.anim_tile[k]) = (a.count, a.timer, a.tile as i32);
        }
        v.fx_timer.copy_from_slice(&host.anims.fx_timers);
        v.pause_blink = pause.blink_timer;
        v.cursor_blink = cursor.blink_timer;
        v.mark_timer = cursor.mark_timer;
        v.marker_tile = cursor.marker_tile;
        v.marker_life = cursor.marker_life;
        v.marker_blink = cursor.marker_blink;
        v.hover = scroll.hover;
        v.delay = scroll.delay;
        std::ptr::copy_nonoverlapping(w.soldiers.as_ptr(), soldiers, sn);
        std::ptr::copy_nonoverlapping(w.tiles.as_ptr(), tiles, tn);
        std::ptr::copy_nonoverlapping(w.fx_anims.as_ptr(), fx_anims, an);
        std::ptr::copy_nonoverlapping(w.timed_fx.as_ptr(), timed_fx, fn_);
        0
    })
}


/// play::AnimTimers::start_table on the given tile animations, for the StartTileAnim 0x15720 test: `counts`, `anim_tile`
/// and `frames` hold 10 entries, `tiles` size::TILES bytes. Returns the animation's number, -1 when none is free.
///
/// # Safety
/// The pointers are valid for the sizes above.
#[no_mangle]
pub unsafe extern "C" fn ja1f_tile_anim_start(counts: *mut i32, anim_tile: *mut i16, frames: *mut u8, tile: i32, table: i32,
                                              count: i32, tiles: *mut u8) -> i32 {
    let mut a = play::AnimTimers::default();
    for k in 0..10 {
        a.tiles[k].count = *counts.add(k);
        a.tiles[k].tile = *anim_tile.add(k);
        a.frames[k] = *frames.add(k);
    }
    let t = std::slice::from_raw_parts_mut(tiles, world::size::TILES);
    let r = a.start_table(tile, table as u8, count, t);
    for k in 0..10 {
        *counts.add(k) = a.tiles[k].count;
        *anim_tile.add(k) = a.tiles[k].tile;
        *frames.add(k) = a.frames[k];
    }
    r.map_or(-1, |k| k as i32)
}


/// sighting::merc_sees for the MercSees? 0x56D28 test: `out` holds slot, how, near.
///
/// # Safety
/// `out` is valid for 3 bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_merc_sees(a: i32, b: i32, c: i32, out: *mut u8) {
    let mut s = sighting::Sight::default();
    sighting::merc_sees(&mut s, &[a, b, c]);
    *out = s.slot;
    *out.add(1) = s.how as u8;
    *out.add(2) = s.near;
}


/// play::stop_redraw for the RedrawMercPortrait? 0x336B4 test: bit 0 = the panel redraws, bit 1 = the cursor tile clears.
#[no_mangle]
pub extern "C" fn ja1f_stop_redraw(opt_onscreen: u8, slot: i32, selected: u8) -> i32 {
    let (d, c) = play::stop_redraw(opt_onscreen, slot, selected);
    d as i32 | (c as i32) << 1
}


/// World::from_parts on a day save for the CopySaveChunks? 0x4E840 test: `out` 60 x world::TMP_FILE bytes, the file of each
/// sector at its place; `have` 60 bytes, 1 = the sector has a file. Returns 0, or a negative error.
///
/// # Safety
/// `iso`, `exe`: NUL-terminated paths; `save` holds `n` bytes; the buffers have the sizes above.
#[no_mangle]
pub unsafe extern "C" fn ja1f_tmp_chunks(iso: *const c_char, exe: *const c_char, save: *const u8, n: usize, out: *mut u8, have: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    let files = match world_files(iso, exe) {
        Ok(f) => f,
        Err(e) => return e,
    };
    let Ok(w) = world::World::from_parts(exe, &files.0, &files.1, std::slice::from_raw_parts(save, n)) else { return E_FILE };
    for (i, t) in w.tmp_files.iter().enumerate() {
        *have.add(i) = t.is_some() as u8;
        if let Some(t) = t {
            std::ptr::copy_nonoverlapping(t.as_ptr(), out.add(i * world::TMP_FILE), world::TMP_FILE);
        }
    }
    0
}


/// keyhandler_diff: `cursor::key_flags_pass`. io = [alt, ctrl, shift, saved mode, cursor mode, cursor tile]; returns 0 no
/// call, 1 MoveCursorState, 2 + mode CursorModeSet.
///
/// # Safety
/// `io` points at 6 ints.
#[no_mangle]
pub unsafe extern "C" fn ja1f_key_flags(flags: i32, io: *mut i32) -> i32 {
    let o = std::slice::from_raw_parts_mut(io, 6);
    let mut l = cursor::KeyLatches { alt: o[0] != 0, ctrl: o[1] != 0, shift: o[2] != 0, saved_mode: o[3] as u8 };
    let mut st = cursor::CursorState { mode: o[4] as u8, tile: o[5], ..Default::default() };
    let r = cursor::key_flags_pass(&mut st, &mut l, flags as u16);
    o[0] = l.alt as i32;
    o[1] = l.ctrl as i32;
    o[2] = l.shift as i32;
    o[3] = l.saved_mode as i32;
    o[4] = st.mode as i32;
    o[5] = st.tile;
    match r {
        cursor::CtrlCall::None => 0,
        cursor::CtrlCall::Hand => 1,
        cursor::CtrlCall::Back(m) => 2 + m as i32,
    }
}

