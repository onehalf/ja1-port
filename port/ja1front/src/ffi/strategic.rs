use crate::*;
use std::ffi::c_char;
use super::{cstr, guard};

/// The island map picture (strategic.md "The island map picture"): `sectors` 60 x 9 bytes, `marks` 60 signed
/// bytes, `screen` 320 x 200 (out), `palette` 768 bytes (out, 6-bit values).
///
/// # Safety
/// `iso`, `exe`: NUL-terminated paths; the buffers have the sizes above.
#[no_mangle]
pub unsafe extern "C" fn ja1f_island_map(
    iso: *const c_char,
    exe: *const c_char,
    sectors: *const u8,
    marks: *const i8,
    screen: *mut u8,
    palette: *mut u8,
) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if sectors.is_null() || marks.is_null() || screen.is_null() || palette.is_null() {
        return E_ARG;
    }
    let (sectors, marks, screen, palette) = (sectors as usize, marks as usize, screen as usize, palette as usize);
    guard(move || {
        let sec = std::slice::from_raw_parts(sectors as *const u8, 540);
        let mk = std::slice::from_raw_parts(marks as *const i8, 60);
        match island::island_cells(iso, exe, sec, mk) {
            Ok((s, p)) => {
                std::slice::from_raw_parts_mut(screen as *mut u8, 64000).copy_from_slice(&s);
                std::slice::from_raw_parts_mut(palette as *mut u8, 768).copy_from_slice(&p);
                0
            }
            Err(e) => e,
        }
    })
}


/// InitStrategicMap 0x43ECC: the whole opening picture of the island map (mapopen_diff).
///
/// # Safety
/// `sectors` = 540 bytes, `marks` = 60 bytes, `screen` = 64000 bytes, `palette` = 768 bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_map_open(
    iso: *const c_char,
    exe: *const c_char,
    sectors: *const u8,
    marks: *const i8,
    screen: *mut u8,
    palette: *mut u8,
) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if sectors.is_null() || marks.is_null() || screen.is_null() || palette.is_null() {
        return E_ARG;
    }
    let (sectors, marks, screen, palette) = (sectors as usize, marks as usize, screen as usize, palette as usize);
    guard(move || {
        let sec = std::slice::from_raw_parts(sectors as *const u8, 540);
        let mk = std::slice::from_raw_parts(marks as *const i8, 60);
        match island::island_map(iso, exe, sec, mk) {
            Ok((s, p)) => {
                std::slice::from_raw_parts_mut(screen as *mut u8, 64000).copy_from_slice(&s);
                std::slice::from_raw_parts_mut(palette as *mut u8, 768).copy_from_slice(&p);
                0
            }
            Err(e) => e,
        }
    })
}


/// strategic.md "The replay pictures": replay_draw (k, a) on R (`r` 60 x 9 bytes) with the given screen and clean
/// map (320 x 200 each, in and out); `waits` (out) = the sum of the waits of the draw (ms).
///
/// # Safety
/// `iso`, `exe`: NUL-terminated paths; the buffers have the sizes above.
#[no_mangle]
pub unsafe extern "C" fn ja1f_replay_draw(
    iso: *const c_char,
    exe: *const c_char,
    r: *const u8,
    k: i32,
    a: i32,
    screen: *mut u8,
    clean: *mut u8,
    waits: *mut i32,
) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if r.is_null() || screen.is_null() || clean.is_null() || waits.is_null() {
        return E_ARG;
    }
    let (r, screen, clean, waits) = (r as usize, screen as usize, clean as usize, waits as usize);
    guard(move || {
        let r = std::slice::from_raw_parts(r as *const u8, 540);
        let scr = std::slice::from_raw_parts_mut(screen as *mut u8, 64000);
        let cln = std::slice::from_raw_parts_mut(clean as *mut u8, 64000);
        let mut p = match replaypic::ReplayPic::new(iso, exe, r) {
            Ok(p) => p,
            Err(e) => return e,
        };
        p.screen.copy_from_slice(scr);
        p.set_clean(cln);
        p.draw(k, a, r);
        scr.copy_from_slice(&p.screen);
        cln.copy_from_slice(p.clean());
        *(waits as *mut i32) = p.out.iter().map(|e| if let play::ReplayEv::Wait(ms) = e { *ms as i32 } else { 0 }).sum();
        0
    })
}


/// strategic.md "The replay pictures": replay_anim k (0 flags, 1 march, 3 burn, 4 explosion) with arguments `a`
/// (5 values) and the carry on R (`r` 60 x 9 bytes) with the given screen and clean map (320 x 200 each, in and
/// out); `waits` (out) = the sum of the waits of the animation (ms).
///
/// # Safety
/// `iso`, `exe`: NUL-terminated paths; `a` holds 5 values; the buffers have the sizes above.
#[no_mangle]
pub unsafe extern "C" fn ja1f_replay_anim(
    iso: *const c_char,
    exe: *const c_char,
    r: *const u8,
    k: i32,
    a: *const i32,
    carry: i32,
    screen: *mut u8,
    clean: *mut u8,
    waits: *mut i32,
) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if r.is_null() || a.is_null() || screen.is_null() || clean.is_null() || waits.is_null() {
        return E_ARG;
    }
    let (r, a, screen, clean, waits) = (r as usize, a as usize, screen as usize, clean as usize, waits as usize);
    guard(move || {
        let r = std::slice::from_raw_parts(r as *const u8, 540);
        let a = std::slice::from_raw_parts(a as *const i32, 5);
        let scr = std::slice::from_raw_parts_mut(screen as *mut u8, 64000);
        let cln = std::slice::from_raw_parts_mut(clean as *mut u8, 64000);
        let mut p = match replaypic::ReplayPic::new(iso, exe, r) {
            Ok(p) => p,
            Err(e) => return e,
        };
        p.screen.copy_from_slice(scr);
        p.set_clean(cln);
        p.carry = carry as u8;
        p.anim(k, [a[0], a[1], a[2], a[3], a[4]], r);
        scr.copy_from_slice(&p.screen);
        cln.copy_from_slice(p.clean());
        *(waits as *mut i32) = p.out.iter().map(|e| if let play::ReplayEv::Wait(ms) = e { *ms as i32 } else { 0 }).sum();
        0
    })
}


/// ReplayScreenInit? 0x64274: the opening picture of the day replay, the code `day_replay` runs. `r` = replay table
/// (540), `accounts` (0xA8 bytes, after the day-end accounts), `v` = 7 i32 (mappanel::replay_day). Out: `screen` and
/// `clean` 64000 bytes, `palette` 768 (8-bit), `fade` 25 x 768. Result: the number of fade levels, or < 0.
///
/// # Safety
/// `iso`, `exe`: NUL-terminated paths; the buffers have the sizes above.
#[no_mangle]
pub unsafe extern "C" fn ja1f_replay_init(iso: *const c_char, exe: *const c_char, r: *const u8, accounts: *const u8, v: *const i32,
                                          screen: *mut u8, clean: *mut u8, palette: *mut u8, fade: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if r.is_null() || accounts.is_null() || v.is_null() || screen.is_null() || clean.is_null() || palette.is_null() || fade.is_null() {
        return E_ARG;
    }
    let (r, accounts, v, screen, clean, palette, fade) = (r as usize, accounts as usize, v as usize, screen as usize, clean as usize, palette as usize, fade as usize);
    guard(move || {
        let r = std::slice::from_raw_parts(r as *const u8, 540);
        let acc = std::slice::from_raw_parts(accounts as *const u8, 0xA8);
        let mut vv = [0i32; 7];
        vv.copy_from_slice(std::slice::from_raw_parts(v as *const i32, 7));
        let mut p = match replaypic::ReplayPic::new(iso, exe, r) {
            Ok(p) => p,
            Err(e) => return e,
        };
        p.panel_numbers(acc, mappanel::replay_day(acc, vv));
        std::slice::from_raw_parts_mut(screen as *mut u8, 64000).copy_from_slice(&p.start);
        std::slice::from_raw_parts_mut(clean as *mut u8, 64000).copy_from_slice(p.clean());
        std::slice::from_raw_parts_mut(palette as *mut u8, 768).copy_from_slice(&p.palette);
        let levels = p.fade_in();
        let out = std::slice::from_raw_parts_mut(fade as *mut u8, 25 * 768);
        for (i, l) in levels.iter().take(25).enumerate() {
            out[i * 768..(i + 1) * 768].copy_from_slice(l);
        }
        levels.len() as i32
    })
}


/// The sounds of host op 355 replay_anim k with arguments `a` (5 values): "NAME VOL\n" per sound into `out` (`cap`
/// bytes). Result: the bytes written, or < 0.
///
/// # Safety
/// `iso`, `exe`: NUL-terminated paths; `r` 540 bytes; `a` holds 5 values; `out` `cap` bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_replay_sounds(iso: *const c_char, exe: *const c_char, r: *const u8, k: i32, a: *const i32, carry: i32,
                                            out: *mut u8, cap: i32) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if r.is_null() || a.is_null() || out.is_null() {
        return E_ARG;
    }
    let (r, a, out) = (r as usize, a as usize, out as usize);
    guard(move || {
        let r = std::slice::from_raw_parts(r as *const u8, 540);
        let a = std::slice::from_raw_parts(a as *const i32, 5);
        let mut p = match replaypic::ReplayPic::new(iso, exe, r) {
            Ok(p) => p,
            Err(e) => return e,
        };
        p.carry = carry as u8;
        p.anim(k, [a[0], a[1], a[2], a[3], a[4]], r);
        let mut t = String::new();
        for e in &p.out {
            if let play::ReplayEv::Sound(name, vol) = e {
                t.push_str(&format!("{} {}\n", name, vol));
            }
        }
        let n = t.len().min(cap as usize);
        std::slice::from_raw_parts_mut(out as *mut u8, n).copy_from_slice(&t.as_bytes()[..n]);
        n as i32
    })
}


/// strategic.md "The replay pictures": host op 355 replay_anim (k, call i) for the `n` calls `a` (5 values each) on
/// one picture (the battle scratch keeps its pixels from call to call), R `r` (60 x 9 bytes), the screen and clean
/// map (in and out). Each shown frame: its screen into `frames` (64000 bytes each, at most `cap`) and its wait (ms,
/// 0 when none follows) into `waits`. Result: the number of frames (more than `cap`: only `cap` written), or < 0.
///
/// # Safety
/// `iso`, `exe`: NUL-terminated paths; `a` holds 5 n values; `frames` 64000 cap bytes, `waits` cap values.
#[no_mangle]
pub unsafe extern "C" fn ja1f_replay_seq(
    iso: *const c_char,
    exe: *const c_char,
    r: *const u8,
    k: i32,
    a: *const i32,
    n: i32,
    screen: *mut u8,
    clean: *mut u8,
    frames: *mut u8,
    waits: *mut i32,
    cap: i32,
) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if r.is_null() || a.is_null() || screen.is_null() || clean.is_null() || frames.is_null() || waits.is_null() || n < 0 || cap < 0 {
        return E_ARG;
    }
    let (r, a, screen, clean, frames, waits) = (r as usize, a as usize, screen as usize, clean as usize, frames as usize, waits as usize);
    guard(move || {
        let r = std::slice::from_raw_parts(r as *const u8, 540);
        let a = std::slice::from_raw_parts(a as *const i32, 5 * n as usize);
        let scr = std::slice::from_raw_parts_mut(screen as *mut u8, 64000);
        let cln = std::slice::from_raw_parts_mut(clean as *mut u8, 64000);
        let frs = std::slice::from_raw_parts_mut(frames as *mut u8, 64000 * cap as usize);
        let ws = std::slice::from_raw_parts_mut(waits as *mut i32, cap as usize);
        let mut p = match replaypic::ReplayPic::new(iso, exe, r) {
            Ok(p) => p,
            Err(e) => return e,
        };
        p.screen.copy_from_slice(scr);
        p.set_clean(cln);
        for c in a.chunks(5) {
            p.anim(k, [c[0], c[1], c[2], c[3], c[4]], r);
        }
        scr.copy_from_slice(&p.screen);
        cln.copy_from_slice(p.clean());
        let mut got = 0usize;
        let shown = play::replay_shown(&p.out);
        for (ev, &on) in p.out.iter().zip(&shown) {
            match ev {
                play::ReplayEv::Frame(_) if !on => {}
                play::ReplayEv::Frame(f) => {
                    if got < cap as usize {
                        frs[got * 64000..(got + 1) * 64000].copy_from_slice(f);
                        ws[got] = 0;
                    }
                    got += 1;
                }
                play::ReplayEv::Wait(ms) if got > 0 && got <= cap as usize => ws[got - 1] += *ms as i32,
                _ => {}
            }
        }
        got as i32
    })
}


/// strategic.md "The map panel": drawing the panel (MAPPAN.PCC, the raised tab of `mode`, number fields 0..14).
#[no_mangle]
pub unsafe extern "C" fn ja1f_map_panel(
    iso: *const c_char,
    exe: *const c_char,
    accounts: *const u8,
    team_on_duty: i32,
    mode: i32,
    screen: *mut u8,
) -> i32 {
    map_panel_call(iso, exe, accounts, team_on_duty, mode, None, screen)
}


/// strategic.md "The map panel": number field k (0..15), 16 = the pressed wage number, 17 = wage box step 4.
#[no_mangle]
pub unsafe extern "C" fn ja1f_map_field(
    iso: *const c_char,
    exe: *const c_char,
    accounts: *const u8,
    team_on_duty: i32,
    k: i32,
    screen: *mut u8,
) -> i32 {
    map_panel_call(iso, exe, accounts, team_on_duty, 0, Some(k), screen)
}


unsafe fn map_panel_call(
    iso: *const c_char,
    exe: *const c_char,
    accounts: *const u8,
    on_duty: i32,
    mode: i32,
    what: Option<i32>,
    screen: *mut u8,
) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if accounts.is_null() || screen.is_null() {
        return E_ARG;
    }
    let (accounts, screen) = (accounts as usize, screen as usize);
    guard(move || {
        let acc = std::slice::from_raw_parts(accounts as *const u8, 0xA8);
        let scr = std::slice::from_raw_parts_mut(screen as *mut u8, 64000);
        match mappanel::draw(iso, exe, acc, on_duty, mode, what, scr) {
            Ok(()) => 0,
            Err(e) => e,
        }
    })
}


/// strategic.md "The day-end accounts": the replay panel's number fields 31..42 on `screen` (320 x 200, in/out);
/// `day` = 6 i32 (fields 31, 32, 33, 40, 41, 42).
#[no_mangle]
pub unsafe extern "C" fn ja1f_replay_fields(iso: *const c_char, exe: *const c_char, accounts: *const u8, day: *const i32,
                                            screen: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if accounts.is_null() || day.is_null() || screen.is_null() {
        return E_ARG;
    }
    let (accounts, day, screen) = (accounts as usize, day as usize, screen as usize);
    guard(move || {
        let acc = std::slice::from_raw_parts(accounts as *const u8, 0xA8);
        let mut d = [0i32; 6];
        d.copy_from_slice(std::slice::from_raw_parts(day as *const i32, 6));
        let scr = std::slice::from_raw_parts_mut(screen as *mut u8, 64000);
        let (Ok(c), Ok(pd)) = (crate::common(iso), crate::panel::panel_data(iso, exe)) else { return crate::E_FILE };
        let mut table0 = c.remap[0];
        let mut p = crate::panel::Painter { d: &pd, buf: scr, table0: &mut table0, table29: crate::panel::table29(&c) };
        mappanel::replay_fields(&mut p, acc, d);
        0
    })
}


/// strategic.md "The processing plants": steps 1..3 on `screen` (320 x 200, in/out).
#[no_mangle]
pub unsafe extern "C" fn ja1f_processing(
    iso: *const c_char,
    exe: *const c_char,
    accounts: *const u8,
    plants: *const u8,
    sectors: *const u8,
    screen: *mut u8,
) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if accounts.is_null() || plants.is_null() || sectors.is_null() || screen.is_null() {
        return E_ARG;
    }
    let (accounts, plants, sectors, screen) = (accounts as usize, plants as usize, sectors as usize, screen as usize);
    guard(move || {
        let acc = std::slice::from_raw_parts(accounts as *const u8, 0xA8);
        let pl = std::slice::from_raw_parts(plants as *const u8, 48);
        let sec = std::slice::from_raw_parts(sectors as *const u8, 540);
        let scr = std::slice::from_raw_parts_mut(screen as *mut u8, 64000);
        match mappanel::draw_processing(iso, exe, acc, pl, sec, scr) {
            Ok(()) => 0,
            Err(e) => e,
        }
    })
}


/// strategic.md "Mouse over the island map": the sector under the mouse at (x, y), -1 when y >= 141.
#[no_mangle]
pub extern "C" fn ja1f_map_sector(x: i32, y: i32) -> i32 {
    island::sector_at(x, y)
}


/// The frame of sector (0..59) with `colour` drawn on `screen` (320 x 200, in/out). 0 = done, < 0 = error.
///
/// # Safety
/// `iso`, `exe`: NUL-terminated paths; `screen` has 64000 bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_map_frame(iso: *const c_char, exe: *const c_char, sector: i32, colour: i32, screen: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if screen.is_null() {
        return E_ARG;
    }
    let screen = screen as usize;
    guard(move || {
        let scr = std::slice::from_raw_parts_mut(screen as *mut u8, 64000);
        match island::sector_frame(iso, exe, sector, colour as u8, scr) {
            Ok(()) => 0,
            Err(e) => e,
        }
    })
}


/// strategic.md "The battle box": the box of host op 334 battle_box (s, enemies, guards, tappers, kind) with darkening
/// table `table` (0..33 except 28) on `screen` (320 x 200, the tactical view as shown; in/out). 0 = done, < 0 = error.
///
/// # Safety
/// `iso`, `exe`: NUL-terminated; `screen` has 64000 bytes.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn ja1f_battle_box(iso: *const c_char, exe: *const c_char, table: i32, s: i32, enemies: i32,
                                         guards: i32, tappers: i32, kind: i32, screen: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if screen.is_null() || !(0..34).contains(&table) || table == 28 {
        return E_ARG;
    }
    let screen = screen as usize;
    guard(move || {
        let scr = std::slice::from_raw_parts_mut(screen as *mut u8, 64000);
        let (c, d) = match (common(iso), panel::panel_data(iso, exe)) {
            (Ok(c), Ok(d)) => (c, d),
            (Err(e), _) | (_, Err(e)) => return e,
        };
        let mut table0 = c.remap[0];
        let mut p = panel::Painter { d: &d, buf: scr, table0: &mut table0, table29: panel::table29(&c) };
        battlebox::draw(&mut p, &c.remap[table as usize], s, enemies as u8, guards as u8, tappers as u8, kind);
        0
    })
}


/// The salary box (strategic.md "Salary raise", host op 297) over `screen` (320 x 200): profile, nickname, the start
/// offer, then the presses `keys` (0 NO, 1 OK, 2 down, 3 up; a press of a button that is not tested does nothing).
/// `frames` gets n screens: the screen before each press. After the presses, `pressed` >= 0 draws that button's
/// pressed face on `screen`. Returns the box's offer (NO = 0), or -100000 when no press ended the box.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn ja1f_salary(iso: *const c_char, exe: *const c_char, profile: i32, nick: *const c_char,
                                     start: i32, keys: *const i32, n: i32, pressed: i32, frames: *mut u8,
                                     screen: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if nick.is_null() || screen.is_null() || frames.is_null() || (n > 0 && keys.is_null()) || n < 0 {
        return E_ARG;
    }
    let nick = std::ffi::CStr::from_ptr(nick).to_bytes().to_vec();
    let keys: Vec<i32> = (0..n as usize).map(|i| *keys.add(i)).collect();
    let (screen, frames) = (screen as usize, frames as usize);
    guard(move || {
        let scr = std::slice::from_raw_parts_mut(screen as *mut u8, 64000);
        let out = std::slice::from_raw_parts_mut(frames as *mut u8, 64000 * keys.len());
        let (c, d, inv) = match (common(iso), panel::panel_data(iso, exe), invdraw::inv_data(iso, exe)) {
            (Ok(c), Ok(d), Ok(i)) => (c, d, i),
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => return e,
        };
        let mut table0 = c.remap[0];
        let mut p = panel::Painter { d: &d, buf: scr, table0: &mut table0, table29: panel::table29(&c) };
        let mut b = salary::SalaryBox::new(&mut p, &inv, profile as u8, &nick, start as i16);
        b.show(p.buf);
        let mut r = -100000;
        for (i, &k) in keys.iter().enumerate() {
            out[64000 * i..64000 * (i + 1)].copy_from_slice(&p.buf[..64000]);
            if r == -100000 && (0..4).contains(&k) {
                if let Some(v) = b.press(&mut p, k as usize) {
                    r = v as i32;
                }
            }
        }
        if (0..4).contains(&pressed) {
            b.face(&mut p, pressed as usize, true);
        }
        r
    })
}


/// The payroll screen (docs/spec/strategic.md "The payroll screen (host op 301)"): `screen` (320 x 200, the island
/// map before) becomes the screen at the end, `panel` the panel buffer at the end; `sounds` (8 i32) gets the page
/// sound and the slide sound (effect, rate, volume, times) in their order. Other arguments as ja1f_assign_map;
/// `prev` = `prev_balance`. Returns the number of shown screens.
#[no_mangle]
pub unsafe extern "C" fn ja1f_payroll(iso: *const c_char, exe: *const c_char, soldiers: *const u8, faces: *const u8,
                                      stat_changed: *const u8, accounts: *const u8, prev: i32, screen: *mut u8,
                                      panel: *mut u8, sounds: *mut i32) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if soldiers.is_null() || faces.is_null() || stat_changed.is_null() || accounts.is_null() || screen.is_null()
        || panel.is_null() || sounds.is_null() {
        return E_ARG;
    }
    let (so, fa, sc, ac, sr, pa, sd) = (soldiers as usize, faces as usize, stat_changed as usize, accounts as usize,
                                        screen as usize, panel as usize, sounds as usize);
    guard(move || {
        let so = std::slice::from_raw_parts(so as *const u8, 9 * assign::SOLDIER);
        let fa = std::slice::from_raw_parts(fa as *const u8, 8 * 1024);
        let sc = std::slice::from_raw_parts(sc as *const u8, 640);
        let ac = std::slice::from_raw_parts(ac as *const u8, 0xA8);
        let sr = std::slice::from_raw_parts_mut(sr as *mut u8, 64000);
        let pa = std::slice::from_raw_parts_mut(pa as *mut u8, 64000);
        let sd = std::slice::from_raw_parts_mut(sd as *mut i32, 8);
        let (c, d, inv) = match (common(iso), panel::panel_data(iso, exe), invdraw::inv_data(iso, exe)) {
            (Ok(c), Ok(d), Ok(i)) => (c, d, i),
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => return e,
        };
        let mut table0 = c.remap[0];
        let mut p = panel::Painter { d: &d, buf: pa, table0: &mut table0, table29: panel::table29(&c) };
        let steps = payroll::run(&mut p, &inv, sr, so, fa, sc, ac, prev);
        let mut n = 0;
        for st in &steps {
            if let (Some((a, b, v, t)), true) = (st.sound, n < 2) {
                sd[4 * n..4 * n + 4].copy_from_slice(&[a, b, v, t]);
                n += 1;
            }
        }
        if let Some(last) = steps.last() {
            sr.copy_from_slice(&last.screen);
        }
        steps.len() as i32
    })
}


/// The assignment picture (docs/spec/strategic.md "The assignment picture") into `panel` (320 x 200).
/// `soldiers` = 9 soldier records (team slots 0..8; duties may change), `faces` = 8 face buffers of 32 x 32,
/// `stat_changed` = 640 bytes, `accounts` = the 0xA8 bytes of the day accounts. Returns 0.
#[no_mangle]
pub unsafe extern "C" fn ja1f_assign_map(iso: *const c_char, exe: *const c_char, soldiers: *mut u8,
                                         faces: *const u8, stat_changed: *const u8, accounts: *const u8,
                                         panel: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if soldiers.is_null() || faces.is_null() || stat_changed.is_null() || accounts.is_null() || panel.is_null() {
        return E_ARG;
    }
    let (so, fa, sc, ac, pa) = (soldiers as usize, faces as usize, stat_changed as usize, accounts as usize,
                                panel as usize);
    guard(move || {
        let so = std::slice::from_raw_parts_mut(so as *mut u8, 9 * assign::SOLDIER);
        let fa = std::slice::from_raw_parts(fa as *const u8, 8 * 1024);
        let sc = std::slice::from_raw_parts(sc as *const u8, 640);
        let ac = std::slice::from_raw_parts(ac as *const u8, 0xA8);
        let pa = std::slice::from_raw_parts_mut(pa as *mut u8, 64000);
        let (c, d, inv) = match (common(iso), panel::panel_data(iso, exe), invdraw::inv_data(iso, exe)) {
            (Ok(c), Ok(d), Ok(i)) => (c, d, i),
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => return e,
        };
        let mut table0 = c.remap[0];
        let mut p = panel::Painter { d: &d, buf: pa, table0: &mut table0, table29: panel::table29(&c) };
        assign::draw(&mut p, &inv, &c.remap[30], so, fa, sc, ac);
        0
    })
}


/// The duty menu (strategic.md "The duty menu") driven by `n` input polls `events` (x, y, buttons per poll; poll
/// 0 = the press on a duty name box), from the assignment picture in `panel` / `screen`. After each poll j the
/// screen goes to `shots` + 64000 j. `result` = [polls used, chosen duty or -1, training subject or -1, 1 when
/// CalcLedgerAll would run (the caller counts the accounts; the picture is drawn with `accounts` as given),
/// mouse y of Open step 6 or -1]. `soldiers` = team slots 0..8 (9 records), changed by the choice.
#[no_mangle]
pub unsafe extern "C" fn ja1f_duty_script(iso: *const c_char, exe: *const c_char, soldiers: *mut u8,
                                          faces: *const u8, stat_changed: *const u8, accounts: *const u8,
                                          panel: *mut u8, screen: *mut u8, events: *const i32, n: i32,
                                          shots: *mut u8, result: *mut i32) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if soldiers.is_null() || faces.is_null() || stat_changed.is_null() || accounts.is_null() || panel.is_null()
        || screen.is_null() || events.is_null() || n < 1 || shots.is_null() || result.is_null() {
        return E_ARG;
    }
    let (so, fa, sc, ac, pa, scr, ev, sh, re) = (soldiers as usize, faces as usize, stat_changed as usize,
        accounts as usize, panel as usize, screen as usize, events as usize, shots as usize, result as usize);
    let n = n as usize;
    guard(move || {
        let so = std::slice::from_raw_parts_mut(so as *mut u8, 9 * assign::SOLDIER);
        let fa = std::slice::from_raw_parts(fa as *const u8, 8 * 1024);
        let sc = std::slice::from_raw_parts(sc as *const u8, 640);
        let ac = std::slice::from_raw_parts(ac as *const u8, 0xA8);
        let pa = std::slice::from_raw_parts_mut(pa as *mut u8, 64000);
        let scr = std::slice::from_raw_parts_mut(scr as *mut u8, 64000);
        let ev = std::slice::from_raw_parts(ev as *const i32, 3 * n);
        let sh = std::slice::from_raw_parts_mut(sh as *mut u8, 64000 * n);
        let re = std::slice::from_raw_parts_mut(re as *mut i32, 5);
        let (c, d, inv) = match (common(iso), panel::panel_data(iso, exe), invdraw::inv_data(iso, exe)) {
            (Ok(c), Ok(d), Ok(i)) => (c, d, i),
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => return e,
        };
        let (mut t0, mut t1) = (c.remap[0], c.remap[0]);
        let mut pp = panel::Painter { d: &d, buf: pa, table0: &mut t0, table29: panel::table29(&c) };
        let mut sp = panel::Painter { d: &d, buf: scr, table0: &mut t1, table29: panel::table29(&c) };
        re.copy_from_slice(&[1, -1, -1, 0, -1]);
        let k = match assign::duty_box_at(ev[0], ev[1]) {
            Some(k) if ev[2] & 1 != 0 && assign::in_sector(so, k) => k,
            _ => {
                sh[..64000].copy_from_slice(&sp.buf[..64000]);
                return 0;
            }
        };
        let (mut menu, wy) = assign::DutyMenu::open(&mut pp, &mut sp, &inv, so, ac, k);
        re[4] = wy;
        sh[..64000].copy_from_slice(&sp.buf[..64000]);
        for j in 1..n {
            re[0] = j as i32 + 1;
            let mut click = false;
            if let Some(ch) = menu.poll(&mut sp, ev[3 * j], ev[3 * j + 1], ev[3 * j + 2], &mut click) {
                if let Some((dt, tw)) = ch {
                    re[1] = dt as i32;
                    re[2] = tw.map_or(-1, |t| t as i32);
                }
                re[3] = assign::choose(so, k, ch) as i32;
                assign::draw(&mut pp, &inv, &c.remap[30], so, fa, sc, ac);
                sp.buf[..64000].copy_from_slice(&pp.buf[..64000]);
                sh[64000 * j..64000 * (j + 1)].copy_from_slice(&sp.buf[..64000]);
                return 0;
            }
            sh[64000 * j..64000 * (j + 1)].copy_from_slice(&sp.buf[..64000]);
        }
        0
    })
}


/// Merc selection on the assignment screen (strategic.md "Selecting a merc"): a left press at (x, y) on the
/// assignment picture in `panel` / `screen` (both 320 x 200, in/out). `soldiers` = team slots 0..8 (9 records, the
/// item places may change them), `faces` = 8 face buffers, `accounts` = 0xA8 bytes, `view` = the store view,
/// `counts` = stash_counts (136), `records` = `nrec` (≤ 4) store records of 3 bytes from the current record on.
/// `result` (9 x i32) = [selected slot or 99, mouse x, mouse y (-1 = no move), loader result, top type (0 at the
/// screen's opening), shown types 0..3].
#[no_mangle]
pub unsafe extern "C" fn ja1f_assign_select(iso: *const c_char, exe: *const c_char, soldiers: *mut u8,
                                            faces: *const u8, accounts: *const u8, view: i32, counts: *const u8,
                                            records: *const u8, nrec: i32, panel: *mut u8, screen: *mut u8,
                                            x: i32, y: i32, result: *mut i32) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if soldiers.is_null() || faces.is_null() || accounts.is_null() || counts.is_null() || panel.is_null()
        || screen.is_null() || result.is_null() || !(0..=4).contains(&nrec) || (nrec > 0 && records.is_null()) {
        return E_ARG;
    }
    let (so, fa, ac, co, rc, pa, scr, re) = (soldiers as usize, faces as usize, accounts as usize, counts as usize,
        records as usize, panel as usize, screen as usize, result as usize);
    guard(move || {
        let so = std::slice::from_raw_parts_mut(so as *mut u8, 9 * assign::SOLDIER);
        let fa = std::slice::from_raw_parts(fa as *const u8, 8 * 1024);
        let ac = std::slice::from_raw_parts(ac as *const u8, 0xA8);
        let co = std::slice::from_raw_parts(co as *const u8, 136);
        let recs: Vec<[u8; 3]> = (0..nrec as usize)
            .map(|j| { let r = std::slice::from_raw_parts((rc + 3 * j) as *const u8, 3); [r[0], r[1], r[2]] })
            .collect();
        let pa = std::slice::from_raw_parts_mut(pa as *mut u8, 64000);
        let scr = std::slice::from_raw_parts_mut(scr as *mut u8, 64000);
        let re = std::slice::from_raw_parts_mut(re as *mut i32, 9);
        let (c, d, inv) = match (common(iso), panel::panel_data(iso, exe), invdraw::inv_data(iso, exe)) {
            (Ok(c), Ok(d), Ok(i)) => (c, d, i),
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => return e,
        };
        let (mut t0, mut t1) = (c.remap[0], c.remap[0]);
        let mut pp = panel::Painter { d: &d, buf: pa, table0: &mut t0, table29: panel::table29(&c) };
        let mut sp = panel::Painter { d: &d, buf: scr, table0: &mut t1, table29: panel::table29(&c) };
        re.copy_from_slice(&[99, -1, -1, 0, 0, 0, 0, 0, 0]);
        let k = match assign::face_box_at(x, y) {
            Some(k) if assign::duty_box_at(x, y).is_none() && assign::in_sector(so, k) => k,
            _ => return 0,
        };
        let mut st = assign::Store { view: view as u8, counts: co, records: &recs, cur: 0, top: 0, shown: [0; 4],
                                     v: 0x38 };
        re[3] = assign::select(&mut pp, &mut sp, &inv, so, k, fa, ac, &mut st);
        re[0] = k as i32;
        (re[1], re[2]) = assign::SELECT_MOUSE;
        re[4] = st.top as i32;
        for j in 0..4 {
            re[5 + j] = st.shown[j] as i32;
        }
        0
    })
}


/// The panel buttons of the assignment screen (strategic.md "The panel buttons"): a left press at (x, y) selects a
/// merc as ja1f_assign_select, then each of the `npress` presses `presses` (x, y as i32 pairs; each = left down,
/// then up at the same place; x < 0 = the key byte -1 - x, extra X08 ARROWS) acts. Stops after a deselect. `stat_changed` (640) is for the picture of the
/// deselect. `state` (12 x i32, in/out) = [view, current record (nrec or more = none), top type, shown types 0..3,
/// V, last listed slot, selected slot (out, 99 = none), loader result (out), mouse moved (out: x * 1000 + y or -1)];
/// `records` = `nrec` (≤ 16) store records of 3 bytes from record 0 on.
#[no_mangle]
pub unsafe extern "C" fn ja1f_assign_panel(iso: *const c_char, exe: *const c_char, soldiers: *mut u8,
                                           faces: *const u8, stat_changed: *const u8, accounts: *const u8,
                                           counts: *const u8, records: *const u8, nrec: i32, panel: *mut u8,
                                           screen: *mut u8, x: i32, y: i32, presses: *const i32, npress: i32,
                                           state: *mut i32) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if soldiers.is_null() || faces.is_null() || stat_changed.is_null() || accounts.is_null() || counts.is_null()
        || panel.is_null() || screen.is_null() || state.is_null() || !(0..=16).contains(&nrec)
        || (nrec > 0 && records.is_null()) || npress < 0 || (npress > 0 && presses.is_null()) {
        return E_ARG;
    }
    let (so, fa, sc, ac, co, rc, pa, scr, pr, stp) = (soldiers as usize, faces as usize, stat_changed as usize,
        accounts as usize, counts as usize, records as usize, panel as usize, screen as usize, presses as usize,
        state as usize);
    guard(move || {
        let so = std::slice::from_raw_parts_mut(so as *mut u8, 9 * assign::SOLDIER);
        let fa = std::slice::from_raw_parts(fa as *const u8, 8 * 1024);
        let sc = std::slice::from_raw_parts(sc as *const u8, 640);
        let ac = std::slice::from_raw_parts(ac as *const u8, 0xA8);
        let co = std::slice::from_raw_parts(co as *const u8, 136);
        let recs: Vec<[u8; 3]> = (0..nrec as usize)
            .map(|j| { let r = std::slice::from_raw_parts((rc + 3 * j) as *const u8, 3); [r[0], r[1], r[2]] })
            .collect();
        let pa = std::slice::from_raw_parts_mut(pa as *mut u8, 64000);
        let scr = std::slice::from_raw_parts_mut(scr as *mut u8, 64000);
        let pr = std::slice::from_raw_parts(pr as *const i32, 2 * npress as usize);
        let s = std::slice::from_raw_parts_mut(stp as *mut i32, 12);
        let (c, d, inv) = match (common(iso), panel::panel_data(iso, exe), invdraw::inv_data(iso, exe)) {
            (Ok(c), Ok(d), Ok(i)) => (c, d, i),
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => return e,
        };
        let (mut t0, mut t1) = (c.remap[0], c.remap[0]);
        let mut pp = panel::Painter { d: &d, buf: pa, table0: &mut t0, table29: panel::table29(&c) };
        let mut sp = panel::Painter { d: &d, buf: scr, table0: &mut t1, table29: panel::table29(&c) };
        let mut st = assign::Store { view: s[0] as u8, counts: co, records: &recs, cur: s[1].max(0) as usize,
                                     top: s[2] as u8, shown: [s[3] as u8, s[4] as u8, s[5] as u8, s[6] as u8],
                                     v: s[7] as u8 };
        let last = s[8].max(0) as usize;
        s[9] = 99;
        s[11] = -1;
        let mut k = match assign::face_box_at(x, y) {
            Some(k) if assign::duty_box_at(x, y).is_none() && assign::in_sector(so, k) => k,
            _ => return 0,
        };
        st.top = 0;
        s[10] = assign::select(&mut pp, &mut sp, &inv, so, k, fa, ac, &mut st);
        s[11] = assign::SELECT_MOUSE.0 * 1000 + assign::SELECT_MOUSE.1;
        let mut selected = true;
        for j in 0..npress as usize {
            let (px, py) = (pr[2 * j], pr[2 * j + 1]);
            if px < 0 {
                // A key (x = -1 - key byte): extra X08 ARROWS runs a panel button without its press (mapui key).
                let Some(i) = assign::arrow_button((-1 - px) as u8) else { continue };
                match i {
                    0 | 1 => {
                        k = assign::other_merc(k, last, i == 1);
                        s[10] = assign::show_merc(&mut pp, &mut sp, &inv, so, k, fa, ac, &mut st);
                    }
                    _ => {
                        if st.scroll(i == 3) {
                            assign::store_again(&mut pp, &mut sp, &inv, &mut st);
                        }
                    }
                }
                continue;
            }
            if assign::panel_face_at(px, py) {
                assign::draw(&mut pp, &inv, &c.remap[30], so, fa, sc, ac);
                sp.buf[..64000].copy_from_slice(&pp.buf[..64000]);
                let (mx, my) = assign::deselect_mouse(k);
                s[11] = mx * 1000 + my;
                s[10] = 0;
                selected = false;
                break;
            }
            if assign::panel_body_at(px, py) {
                continue;
            }
            let Some(i) = assign::panel_button_at(px, py) else { continue };
            assign::panel_button(&mut sp, i, true, st.v);
            if i == 4 {
                assign::toggle_view(&mut st);
            }
            assign::panel_button(&mut sp, i, false, st.v);
            match i {
                0 | 1 => {
                    k = assign::other_merc(k, last, i == 1);
                    s[10] = assign::show_merc(&mut pp, &mut sp, &inv, so, k, fa, ac, &mut st);
                }
                2 | 3 => {
                    if st.scroll(i == 3) {
                        assign::store_again(&mut pp, &mut sp, &inv, &mut st);
                    }
                }
                _ => assign::store_view(&mut pp, &mut sp, &inv, &mut st),
            }
        }
        s[0] = st.view as i32;
        s[1] = st.cur.min(recs.len()) as i32;
        s[2] = st.top as i32;
        for q in 0..4 {
            s[3 + q] = st.shown[q] as i32;
        }
        s[7] = st.v as i32;
        s[9] = if selected { k as i32 } else { 99 };
        0
    })
}


/// Hover on the assignment screen (strategic.md "Hover on the assignment screen", panel.md "Tooltip box"): the
/// screen is open with no merc selected, tooltip T = 0, kept position (0, 0), lit row 99; then the `nev` polls
/// `events` (x, y, button as i32 triples). A poll with no button runs the hover; a left press on a face box selects
/// that merc as ja1f_assign_panel (no merc selected) or on the item panel's face deselects (merc selected); a press
/// uses its poll and the next one. Other presses are not allowed (E_ARG). `state` (14 x i32, in/out) = [view,
/// current record, top type, shown types 0..3, V, last listed slot, selected slot (out, 99 = none), T (out), kx
/// (out), ky (out), lit row L (out)]; the other arguments as ja1f_assign_panel.
#[no_mangle]
pub unsafe extern "C" fn ja1f_assign_hover(iso: *const c_char, exe: *const c_char, soldiers: *mut u8,
                                           faces: *const u8, stat_changed: *const u8, accounts: *const u8,
                                           counts: *const u8, records: *const u8, nrec: i32, panel: *mut u8,
                                           screen: *mut u8, events: *const i32, nev: i32, state: *mut i32) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if soldiers.is_null() || faces.is_null() || stat_changed.is_null() || accounts.is_null() || counts.is_null()
        || panel.is_null() || screen.is_null() || state.is_null() || !(0..=16).contains(&nrec)
        || (nrec > 0 && records.is_null()) || nev < 0 || (nev > 0 && events.is_null()) {
        return E_ARG;
    }
    let (so, fa, sc, ac, co, rc, pa, scr, ev, stp) = (soldiers as usize, faces as usize, stat_changed as usize,
        accounts as usize, counts as usize, records as usize, panel as usize, screen as usize, events as usize,
        state as usize);
    guard(move || {
        let so = std::slice::from_raw_parts_mut(so as *mut u8, 9 * assign::SOLDIER);
        let fa = std::slice::from_raw_parts(fa as *const u8, 8 * 1024);
        let sc = std::slice::from_raw_parts(sc as *const u8, 640);
        let ac = std::slice::from_raw_parts(ac as *const u8, 0xA8);
        let co = std::slice::from_raw_parts(co as *const u8, 136);
        let recs: Vec<[u8; 3]> = (0..nrec as usize)
            .map(|j| { let r = std::slice::from_raw_parts((rc + 3 * j) as *const u8, 3); [r[0], r[1], r[2]] })
            .collect();
        let pa = std::slice::from_raw_parts_mut(pa as *mut u8, 64000);
        let scr = std::slice::from_raw_parts_mut(scr as *mut u8, 64000);
        let ev = std::slice::from_raw_parts(ev as *const i32, 3 * nev as usize);
        let s = std::slice::from_raw_parts_mut(stp as *mut i32, 14);
        let (c, d, inv) = match (common(iso), panel::panel_data(iso, exe), invdraw::inv_data(iso, exe)) {
            (Ok(c), Ok(d), Ok(i)) => (c, d, i),
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => return e,
        };
        let (mut t0, mut t1) = (c.remap[0], c.remap[0]);
        let mut pp = panel::Painter { d: &d, buf: pa, table0: &mut t0, table29: panel::table29(&c) };
        let mut sp = panel::Painter { d: &d, buf: scr, table0: &mut t1, table29: panel::table29(&c) };
        let mut st = assign::Store { view: s[0] as u8, counts: co, records: &recs, cur: s[1].max(0) as usize,
                                     top: s[2] as u8, shown: [s[3] as u8, s[4] as u8, s[5] as u8, s[6] as u8],
                                     v: s[7] as u8 };
        let (mut tip, mut lit, mut sel) = (assign::Tooltip::default(), 99u8, None::<usize>);
        let mut j = 0;
        while j < nev as usize {
            let (x, y, b) = (ev[3 * j], ev[3 * j + 1], ev[3 * j + 2]);
            j += 1;
            if b == 0 {
                assign::hover(&mut sp, so, sel, (x, y), &mut tip, &mut lit);
                continue;
            }
            match sel {
                None => {
                    let k = match assign::face_box_at(x, y) {
                        Some(k) if assign::duty_box_at(x, y).is_none() && assign::in_sector(so, k) => k,
                        _ => return E_ARG,
                    };
                    st.top = 0;
                    assign::select(&mut pp, &mut sp, &inv, so, k, fa, ac, &mut st);
                    sel = Some(k);
                }
                Some(_) if assign::panel_face_at(x, y) => {
                    assign::draw(&mut pp, &inv, &c.remap[30], so, fa, sc, ac);
                    sp.buf[..64000].copy_from_slice(&pp.buf[..64000]);
                    sel = None;
                }
                _ => return E_ARG,
            }
            tip.n = 0;
            j += 1;
        }
        s[9] = sel.map_or(99, |k| k as i32);
        s[10] = tip.n as i32;
        (s[11], s[12]) = tip.at();
        s[13] = lit as i32;
        0
    })
}


/// Item moves on the item panel (strategic.md "Item moves on the item panel"): a left press at (x, y) selects a
/// merc as ja1f_assign_panel, then each of the `npress` presses (x, y as i32 pairs) is one ja1_assign_item_press
/// (x < 0: the key E instead, ja1_assign_key_e; x ≥ 1000: a right press at (x − 1000, y), ja1_assign_right_press,
/// its polls get two right-button-up events) (left down at the place; its polls get the left button up at the same place). `counts` (136, in/out),
/// `records` (256 x 3 bytes, in/out) with `nrec` (in/out) = the item store. `state` (16 x i32, in/out) = [view,
/// current record (nrec or more = none), top type, shown types 0..3, V, vest owner, shift (in), ctrl (in), the
/// question answer (in), loader result (out), the result of the last press (out)]. `cursor` / `swap` = 12 bytes
/// each (in/out). `log` (512 i32) gets (kind, value) pairs as assign_items::AssignHost writes them, `log_n` the
/// pair count.
///
/// # Safety
/// Pointers as described, sizes as listed.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn ja1f_assign_items(iso: *const c_char, exe: *const c_char, soldiers: *mut u8,
                                           faces: *const u8, accounts: *const u8, counts: *mut u8,
                                           records: *mut u8, nrec: *mut i32, panel: *mut u8, screen: *mut u8,
                                           x: i32, y: i32, presses: *const i32, npress: i32, state: *mut i32,
                                           cursor: *mut u8, swap: *mut u8, log: *mut i32, log_n: *mut i32) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if soldiers.is_null() || faces.is_null() || accounts.is_null() || counts.is_null() || records.is_null()
        || nrec.is_null() || !(0..=256).contains(&*nrec) || panel.is_null() || screen.is_null() || state.is_null()
        || npress < 0 || (npress > 0 && presses.is_null()) || cursor.is_null() || swap.is_null() || log.is_null()
        || log_n.is_null() {
        return E_ARG;
    }
    let (so, fa, ac, co, rc, nr, pa, scr, pr, stp, cu, sw, lg, ln) = (soldiers as usize, faces as usize,
        accounts as usize, counts as usize, records as usize, nrec as usize, panel as usize, screen as usize,
        presses as usize, state as usize, cursor as usize, swap as usize, log as usize, log_n as usize);
    guard(move || {
        let so = std::slice::from_raw_parts_mut(so as *mut u8, 9 * assign::SOLDIER);
        let fa = std::slice::from_raw_parts(fa as *const u8, 8 * 1024);
        let ac = std::slice::from_raw_parts(ac as *const u8, 0xA8);
        let co = std::slice::from_raw_parts_mut(co as *mut u8, 136);
        let nr = &mut *(nr as *mut i32);
        let recs = std::slice::from_raw_parts_mut(rc as *mut u8, 3 * 256);
        let pa = std::slice::from_raw_parts_mut(pa as *mut u8, 64000);
        let scr = std::slice::from_raw_parts_mut(scr as *mut u8, 64000);
        let pr = std::slice::from_raw_parts(pr as *const i32, 2 * npress as usize);
        let s = std::slice::from_raw_parts_mut(stp as *mut i32, 16);
        let cu = std::slice::from_raw_parts_mut(cu as *mut u8, 12);
        let sw = std::slice::from_raw_parts_mut(sw as *mut u8, 12);
        let lg = std::slice::from_raw_parts_mut(lg as *mut i32, 512);
        let ln = &mut *(ln as *mut i32);
        let (c, d, inv) = match (common(iso), panel::panel_data(iso, exe), invdraw::inv_data(iso, exe)) {
            (Ok(c), Ok(d), Ok(i)) => (c, d, i),
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => return e,
        };
        let Ok(exe_bytes) = crate::datacache::read(exe) else { return E_FILE };
        let tab = |off: usize, n: usize| exe_bytes.get(off..off + n).map(|b| b.to_vec());
        let (Some(mut item_types), Some(mut weapons), Some(attach)) = (tab(900764, 1632), tab(900309, 1536), tab(899918, 328))
        else { return E_FILE };
        invdraw::add_ball_row(&mut item_types); // Insert #14788: rules read row 136 with merc_perks on
        if ja1logic::guns::roles_on() {
            ja1logic::guns::apply_roles(&mut item_types, &mut weapons, ja1logic::guns::attach_on()); // Insert #16242 part 1
        }
        let mut store = assign_items::ItemStore {
            view: s[0] as u8,
            records: (0..*nr as usize).map(|j| [recs[3 * j], recs[3 * j + 1], recs[3 * j + 2]]).collect(),
            cur: 0, top: s[2] as u8, shown: [s[3] as u8, s[4] as u8, s[5] as u8, s[6] as u8], v: s[7] as u8,
        };
        store.cur = if (s[1].max(0) as usize) < store.records.len() { s[1] as usize } else { assign_items::NONE };
        let (mut t0, mut t1) = (c.remap[0], c.remap[0]);
        let mut pp = panel::Painter { d: &d, buf: pa, table0: &mut t0, table29: panel::table29(&c) };
        let mut sp = panel::Painter { d: &d, buf: scr, table0: &mut t1, table29: panel::table29(&c) };
        let k = match assign::face_box_at(x, y) {
            Some(k) if assign::duty_box_at(x, y).is_none() && assign::in_sector(so, k) => k,
            _ => return 0,
        };
        store.top = 0;
        cu[..6].fill(0);                          // the screen opens with cursor and swap bytes 0..5 = 0
        sw[..6].fill(0);
        let loader = store.with(co, |st| assign::select(&mut pp, &mut sp, &inv, so, k, fa, ac, st));
        let mut armour = invdraw::armour(&so[k * assign::SOLDIER..(k + 1) * assign::SOLDIER]);
        let (mut picked, mut give) = ([0u8; 12], [0u8; 12]);
        let rects = assign_items::item_rects();
        let mut w: host::Ja1World = std::mem::zeroed();
        w.soldiers = so.as_mut_ptr();
        w.item_types = item_types.as_ptr();
        w.weapons = weapons.as_ptr();
        w.attach = attach.as_ptr();
        w.inv_cursor = cu.as_mut_ptr();
        w.inv_swap = sw.as_mut_ptr();
        w.inv_picked = picked.as_mut_ptr();
        w.inv_give = give.as_mut_ptr();
        w.item_rects = rects.as_ptr();
        w.vest_owner = s[8] as u8;
        w.key_shift = s[9] as u8;
        w.key_ctrl = s[10] as u8;
        w.stash_counts = co.as_mut_ptr();
        let mut h = assign_items::AssignHost {
            pp, sp, inv: &inv, soldiers: so.as_mut_ptr(), faces: fa, store, world: &mut w,
            events: Default::default(), log: vec![(1, 0)], loader, quote: None, answer: s[11], show_info: false, info_under: None, info_mouse: false, info_box: None, info_shot: None, band: None, pal: Default::default(),
            opt_info: crate::iteminfo::OPT_INFO, opt_sub: crate::iteminfo::OPT_SUB, extra: None,
        };
        let jh = assign_items::ja1_host(&mut h);
        let mut last = 0;
        for j in 0..npress as usize {
            let (px, py) = (pr[2 * j], pr[2 * j + 1]);
            if px < 0 {
                // key E (strategic.md "Key E: all items into the store"); the mouse stays where it was
                h.events.clear();
                assign_items::ja1_assign_key_e(h.world, &jh, k as i32);
                continue;
            }
            if px >= 1000 {
                (*h.world).mouse_x = px - 1000;
                (*h.world).mouse_y = py;
                (*h.world).mouse_buttons = 2;
                h.events.clear();
                h.events.extend([(px - 1000, py, 0), (px - 1000, py, 0)]);
                last = assign_items::ja1_assign_right_press(h.world, &jh, k as i32);
                if last != 0 {
                    break;
                }
                continue;
            }
            (*h.world).mouse_x = px;
            (*h.world).mouse_y = py;
            (*h.world).mouse_buttons = 1;
            h.events.clear();
            h.events.push_back((px, py, 0));
            last = assign_items::ja1_assign_item_press(h.world, &jh, k as i32, &mut armour);
            if last != 0 {
                break;
            }
        }
        let st = &h.store;
        *nr = st.records.len().min(256) as i32;
        for (j, r) in st.records.iter().take(256).enumerate() {
            recs[3 * j..3 * j + 3].copy_from_slice(r);
        }
        s[0] = st.view as i32;
        s[1] = st.cur.min(st.records.len()) as i32;
        s[2] = st.top as i32;
        for q in 0..4 {
            s[3 + q] = st.shown[q] as i32;
        }
        s[7] = st.v as i32;
        s[8] = (*h.world).vest_owner as i32;
        s[12] = h.loader;
        s[13] = last;
        *ln = h.log.len().min(256) as i32;
        for (j, &(a, b)) in h.log.iter().take(256).enumerate() {
            lg[2 * j] = a;
            lg[2 * j + 1] = b;
        }
        0
    })
}


/// The office's team ledger page (strategic.md "The team ledger", steps 1 to 4; the count between steps 3 and 4 is
/// the caller's): `soldiers` = team slots 0..7 (8 x 0x200 bytes), `faces` = 8 face buffers (32 x 32), `acc` = the
/// 0xA8 `accounts` bytes, `room` = the room buffer (in and out: the health bars are drawn there), `screen` = the
/// 320 x 200 screen (in and out), `pal` = the page's palette (768 bytes, 6-bit). Returns 0.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn ja1f_ledger(iso: *const c_char, exe: *const c_char, soldiers: *const u8, faces: *const u8,
                                     acc: *const u8, difficulty: u8, room: *mut u8, screen: *mut u8, pal: *mut u8)
    -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if soldiers.is_null() || faces.is_null() || acc.is_null() || room.is_null() || screen.is_null() || pal.is_null() {
        return E_ARG;
    }
    let (so, fa, ac, ro, sc, pa) = (soldiers as usize, faces as usize, acc as usize, room as usize, screen as usize,
                                    pal as usize);
    guard(move || {
        let so = std::slice::from_raw_parts(so as *const u8, 8 * 0x200);
        let fa = std::slice::from_raw_parts(fa as *const u8, 8 * 1024);
        let ac = std::slice::from_raw_parts(ac as *const u8, 0xA8);
        let ro = std::slice::from_raw_parts_mut(ro as *mut u8, 64000);
        let sc = std::slice::from_raw_parts_mut(sc as *mut u8, 64000);
        let pa = std::slice::from_raw_parts_mut(pa as *mut u8, 768);
        let (c, d, od) = match (common(iso), panel::panel_data(iso, exe), office::OfficeData::load(exe)) {
            (Ok(c), Ok(d), Ok(o)) => (c, d, o),
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => return e,
        };
        let mut table0 = c.remap[0];
        let mut p = panel::Painter { d: &d, buf: sc, table0: &mut table0, table29: panel::table29(&c) };
        let day = i32::from_le_bytes([ac[4], ac[5], ac[6], ac[7]]);
        pa.copy_from_slice(&office::ledger_team(&od, &mut p, ro, so, fa, day));
        office::ledger_accounts(&mut p, ac, difficulty);
        0
    })
}


/// Sunrise::run with its log on (sunrise_screen_diff): `frames` holds cap x (64000 + 768) bytes (screen + 6-bit
/// palette), `sounds` holds sound_cap x 5 i32; counts = [frames, sounds, final seed].
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn ja1f_sunrise_screen(iso: *const c_char, exe: *const c_char, day: i32, balance: i32, arrivals: i16,
                                             poll_at: i32, seed: u32, frames: *mut u8, cap: i32, sounds: *mut i32,
                                             sound_cap: i32, counts: *mut i32) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if frames.is_null() || sounds.is_null() || counts.is_null() || cap < 0 || sound_cap < 0 {
        return E_ARG;
    }
    let (fp, sp, ct) = (frames as usize, sounds as usize, counts as usize);
    guard(move || {
        let t0 = match common(iso) {
            Ok(c) => c.remap[0],
            Err(e) => return e,
        };
        let mut s = sunrise::Sunrise::new(iso, exe, t0);
        s.poll_at = u32::try_from(poll_at).ok();
        s.log = Some(sunrise::RunLog::default());
        let mut rng = host::Rng::new(seed);
        s.run(day, balance, arrivals, &mut rng);
        let log = s.log.take().unwrap_or_default();
        if log.frames.len() > cap as usize || log.sounds.len() > sound_cap as usize {
            return E_ARG;
        }
        let out = std::slice::from_raw_parts_mut(fp as *mut u8, cap as usize * (64000 + 768));
        for (k, (scr, pal)) in log.frames.iter().enumerate() {
            let o = &mut out[k * (64000 + 768)..(k + 1) * (64000 + 768)];
            o[..64000].copy_from_slice(scr);
            o[64000..].copy_from_slice(pal);
        }
        let ev = std::slice::from_raw_parts_mut(sp as *mut i32, sound_cap as usize * 5);
        for (k, e) in log.sounds.iter().enumerate() {
            ev[k * 5..k * 5 + 5].copy_from_slice(e);
        }
        let ct = std::slice::from_raw_parts_mut(ct as *mut i32, 3);
        ct[0] = log.frames.len() as i32;
        ct[1] = log.sounds.len() as i32;
        ct[2] = rng.seed as i32;
        0
    })
}


/// turns.md step 19: host op 167 speech_ready (CountLiveMercs? 0x410C4) over the 8 merc records `mercs` (4096 bytes).
///
/// # Safety
/// `mercs` holds 4096 bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_live_mercs(mercs: *const u8) -> i32 {
    if mercs.is_null() {
        return E_ARG;
    }
    sighting::live_count(std::slice::from_raw_parts(mercs, 8 * 512))
}


/// newgame_diff: the last 4 profile records of a new game (`World::new_game`; EDT\\NEWPROF.EDT bytes 5400..5760: the day
/// save holds only the first 60 records) into `out` (360 bytes). Returns 360, or an error below 0.
#[no_mangle]
pub unsafe extern "C" fn ja1f_new_game_tail(iso: *const c_char, exe: *const c_char, out: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if out.is_null() {
        return E_ARG;
    }
    let out = out as usize;
    guard(move || match crate::world::World::new_game(iso, exe, 0, 0) {
        Ok(w) => {
            std::slice::from_raw_parts_mut(out as *mut u8, 360).copy_from_slice(&w.profiles[5400..5760]);
            360
        }
        Err(_) => E_ARG,
    })
}


/// question_diff --face: the day-end Fire question of team slot `k` (`MapUi::payroll_fire_imgs`) after the day save
/// `save`: the three pictures (up, NO pressed, OK pressed) over `under` into `out` (3 x 64000 bytes), the merc's record
/// into `rec` (512 bytes). Returns 3, or an error below 0.
#[no_mangle]
pub unsafe extern "C" fn ja1f_payroll_fire(iso: *const c_char, exe: *const c_char, save: *const u8, save_len: usize, k: i32,
                                           under: *const u8, out: *mut u8, rec: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    let (save, under, out, rec) = (save as usize, under as usize, out as usize, rec as usize);
    guard(move || {
        let files = match world_files(iso, exe) {
            Ok(f) => f,
            Err(e) => return e,
        };
        let save = std::slice::from_raw_parts(save as *const u8, save_len);
        let Ok(w) = world::World::from_parts(exe, &files.0, &files.1, save) else { return E_FILE };
        let map = mapui::MapUi::new(iso, exe, 1);
        let under = std::slice::from_raw_parts(under as *const u8, 64000);
        let k = k as usize;
        std::slice::from_raw_parts_mut(rec as *mut u8, 512).copy_from_slice(&w.soldiers[k * 0x200..(k + 1) * 0x200]);
        match map.payroll_fire_imgs(&w, k, under) {
            Ok(v) => {
                let out = std::slice::from_raw_parts_mut(out as *mut u8, 3 * 64000);
                for (n, f) in v.iter().enumerate() {
                    out[n * 64000..(n + 1) * 64000].copy_from_slice(f);
                }
                v.len() as i32
            }
            Err(e) => e,
        }
    })
}


/// The experience count (strategic.md "The experience count") in `panel` (P, 320 x 200, changed) with `bg` = B
/// (320 x 146, BASSMAP.PCC). `esc` = `n_esc` bytes, one per number counted (Escape waiting; past the end: 0);
/// `fast` = the fast flag (in and out). The events go to `evs` (at most `cap` pairs: kind 1 Show with the shot
/// index, 2 Wait with ms, 3 Click with 0) and Show j's rows 0..145 to `shots` + 46720 j (at most `cap_shots`).
/// Returns the number of events, or -2 when a buffer is too small.
#[no_mangle]
pub unsafe extern "C" fn ja1f_xp_count(iso: *const c_char, exe: *const c_char, panel: *mut u8, bg: *const u8,
                                       slot: i32, stat: i32, value: i32, delta: i32, fast: *mut i32,
                                       esc: *const u8, n_esc: i32, evs: *mut i32, cap: i32, shots: *mut u8,
                                       cap_shots: i32) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if panel.is_null() || bg.is_null() || fast.is_null() || evs.is_null() || shots.is_null() || !(0..10).contains(&stat) {
        return E_ARG;
    }
    let (pa, bgp, fa, es, ev, sh) = (panel as usize, bg as usize, fast as usize, esc as usize, evs as usize, shots as usize);
    guard(move || {
        let pa = std::slice::from_raw_parts_mut(pa as *mut u8, 64000);
        let bg = std::slice::from_raw_parts(bgp as *const u8, 320 * 146);
        let es: &[u8] = if es == 0 || n_esc <= 0 { &[] } else { std::slice::from_raw_parts(es as *const u8, n_esc as usize) };
        let fast = &mut *(fa as *mut i32);
        let (c, d) = match (common(iso), panel::panel_data(iso, exe)) {
            (Ok(c), Ok(d)) => (c, d),
            (Err(e), _) | (_, Err(e)) => return e,
        };
        let mut table0 = c.remap[0];
        let mut p = panel::Painter { d: &d, buf: pa, table0: &mut table0, table29: panel::table29(&c) };
        let mut f = *fast != 0;
        let mut i = 0;
        let mut esc = || {
            i += 1;
            es.get(i - 1).copied().unwrap_or(0) != 0
        };
        let out = xpcount::count(&mut p, bg, slot as u8, stat as usize, value, delta, &mut f, &mut esc);
        *fast = f as i32;
        let n_shows = out.iter().filter(|e| matches!(e, xpcount::Ev::Show(_))).count();
        if out.len() > cap as usize || n_shows > cap_shots as usize {
            return -2;
        }
        let ev = std::slice::from_raw_parts_mut(ev as *mut i32, 2 * out.len());
        let sh = std::slice::from_raw_parts_mut(sh as *mut u8, n_shows * 46720);
        let mut j = 0;
        for (k, e) in out.iter().enumerate() {
            let (a, b) = match e {
                xpcount::Ev::Show(s) => {
                    sh[j * 46720..(j + 1) * 46720].copy_from_slice(s);
                    j += 1;
                    (1, j as i32 - 1)
                }
                xpcount::Ev::Wait(ms) => (2, *ms as i32),
                xpcount::Ev::Click => (3, 0),
            };
            ev[2 * k] = a;
            ev[2 * k + 1] = b;
        }
        out.len() as i32
    })
}


/// The island map's water rotation (`mapui::rotate_water`) on the 768-byte palette `pal`.
///
/// # Safety
/// `pal` points to a 768-byte palette.
#[no_mangle]
pub unsafe extern "C" fn ja1f_map_water(pal: *mut u8) {
    if pal.is_null() {
        return;
    }
    // SAFETY: the caller passes a 768-byte palette.
    mapui::rotate_water(&mut *(pal as *mut [u8; 768]));
}


/// One poll of the tape of the strategic screen's input loop (x, y, buttons).
const MAP_POLL: usize = 3;

/// The clock of the tape: every poll takes this time (the water check of `ja1f_map_pass`).
const MAP_POLL_MS: i64 = 100;


/// One water check of the loop at the time of poll `q` (`MAP_POLL_MS` per poll): event 8 (0, 0, q) after a rotation.
fn map_water(map: &mut mapui::MapUi, q: usize, ev: &mut [i32], nl: &mut usize) -> Result<(), i32> {
    if map.cycle(q as i64 * MAP_POLL_MS) {
        if *nl * 4 + 4 > ev.len() {
            return Err(E_ARG);
        }
        ev[*nl * 4..*nl * 4 + 4].copy_from_slice(&[8, 0, 0, q as i32]);
        *nl += 1;
    }
    Ok(())
}


/// One WaitLeftUp / WaitRightUp of the click block: poll until the button `bit` is up (at least once), as the
/// original does at 0x67C54 / 0x67C68.
unsafe fn map_wait_up(map: &mut mapui::MapUi, w: &mut world::World, ta: &[i32], q: &mut usize, bit: i32,
                      prev: &mut i32, ev: &mut [i32], nl: &mut usize) -> Result<bool, i32> {
    loop {
        if *q >= ta.len() / MAP_POLL {
            return Ok(false);
        }
        let (x, y, b) = (ta[MAP_POLL * *q], ta[MAP_POLL * *q + 1], ta[MAP_POLL * *q + 2]);
        *q += 1;
        // The window's calls of this poll: while the press holds, they must change nothing.
        if map.map_held() {
            map.track(w, (x, y))?;
            if b & 3 & !*prev != 0 {
                map.click(w, b & 3 & !*prev)?;
            }
            map_water(map, *q, ev, nl)?;
            if *prev & !b & 3 != 0 {
                map.release(w, *prev & !b & 3)?;
            }
            *prev = b;
            if b & bit == 0 {
                return Ok(true);
            }
            continue;
        }
        *prev = b;
        if b & bit == 0 {
            map.release(w, bit)?;
            return Ok(true);
        }
    }
}


/// The financial page's flip runs since the last call, as events: (3, first picture, count) and (4, step, 0), with
/// no poll index. The original's PlayFlipAnim call of the open runs at the field 4 press and the close at the back
/// press; the port opens the page at the field 4 release and closes it at the back release (its button boxes act on
/// the release), so a poll index would differ by one. The count of polls used still compares the tape as a whole.
unsafe fn map_flip_events(map: &mut mapui::MapUi, ev: &mut [i32], nl: &mut usize) -> Result<(), i32> {
    for (first, count, step) in std::mem::take(&mut map.flip_log) {
        if (*nl + 2) * 4 > ev.len() {
            return Err(E_ARG);
        }
        ev[*nl * 4..*nl * 4 + 4].copy_from_slice(&[3, first, count, 0]);
        *nl += 1;
        ev[*nl * 4..*nl * 4 + 4].copy_from_slice(&[4, step, 0, 0]);
        *nl += 1;
    }
    Ok(())
}


/// The strategic screen's input loop (StrategicScreen 0x432F4) on a tape of mouse polls: the map area, the
/// panel's tab row and its start button, the port side of validate/diff/strat_input_diff.py.
///
/// The world comes from `save`; `sectors` (720 bytes), `accounts` (0xA8), `plants` (48), `sector_order` (61),
/// `cur`, `team` and the hint flag `hinted` replace its state, so both sides start from the same fuzzed globals.
/// The tape holds `n` polls of (x, y, buttons): map clicks at y <= 140, panel tab presses at y >= 141. Events, 4
/// ints each: 0 (sector, colour, poll) a sector frame (FlashSectorFrame), 1 (text offset, text length, poll) a
/// message box, 2 (op, first argument, poll) a guide quote (host op 302), 3 (first picture, count, 0) and 4
/// (step, 0, 0) a finance page flip run (PlayFlipAnim). `counts` = [events, warned, cur_sector, polls used, mode,
/// hinted]. `texts` holds the message strings back to back. Returns 0 when done, or E_ARG.
///
/// The day-start question of a start press whose hint is already shown is answered NO by the harness's
/// ConfirmDialog stub (0x275E4), so the original stays in its loop; the port does too (it runs no day start).
///
/// # Safety
/// The caller passes the buffers described above.
#[no_mangle]
pub unsafe extern "C" fn ja1f_map_pass(
    iso: *const c_char, exe: *const c_char, save: *const c_char, sectors: *mut u8, accounts: *mut u8,
    plants: *mut u8, order: *mut u8, cur: i32, team: i32, mode: i32, hinted: i32, tape: *const i32, n: i32,
    events: *mut i32, cap: i32, counts: *mut i32, texts: *mut u8, tcap: i32,
) -> i32 {
    let (Some(iso), Some(exe), Some(save)) = (cstr(iso), cstr(exe), cstr(save)) else { return E_ARG };
    if sectors.is_null() || accounts.is_null() || plants.is_null() || order.is_null() || tape.is_null()
        || events.is_null() || counts.is_null() || texts.is_null() || n < 0 || cap < 0 || tcap < 0
    {
        return E_ARG;
    }
    let (se, ac, pl, or, ta, ev, ct, tx) = (sectors as usize, accounts as usize, plants as usize, order as usize,
                                            tape as usize, events as usize, counts as usize, texts as usize);
    guard(move || {
        // SAFETY: the caller passes the buffers the doc comment describes (720 + 0xA8 + 48 + 61 bytes, 3 n tape
        // ints, 4 cap event ints, 6 count ints, tcap text bytes).
        let se = std::slice::from_raw_parts_mut(se as *mut u8, 720);
        let ac = std::slice::from_raw_parts_mut(ac as *mut u8, 0xA8);
        let pl = std::slice::from_raw_parts(pl as *const u8, 48);
        let or = std::slice::from_raw_parts(or as *const u8, 61);
        let ta = std::slice::from_raw_parts(ta as *const i32, MAP_POLL * n as usize);
        let ev = std::slice::from_raw_parts_mut(ev as *mut i32, 4 * cap as usize);
        let ct = std::slice::from_raw_parts_mut(ct as *mut i32, 6);
        let tx = std::slice::from_raw_parts_mut(tx as *mut u8, tcap as usize);
        let base = match world(iso, exe, save) {
            Ok(w) => w,
            Err(e) => return e,
        };
        let mut w = (*base).clone();
        if w.sector_state.len() < 720 || w.accounts.len() < 0xA8 || w.plants.len() < 48 || w.sector_order.len() < 61 {
            return E_ARG;
        }
        w.sector_state[..720].copy_from_slice(se);
        w.accounts[..0xA8].copy_from_slice(ac);
        w.plants[..48].copy_from_slice(pl);
        w.sector_order[..61].copy_from_slice(or);
        w.cur_sector = cur as u8;
        w.team_on_duty = team;
        w.hinted = hinted as u8;
        let mut map = mapui::MapUi::new(iso, exe, 1);
        // StrategicScreen is the day loop's map: its panel's start button opens the day end.
        map.day = true;
        // The view opens with the mouse off the map (y 200): no sector framed, as the original's loop starts
        // with its current sector at 0x3C.
        if let Err(e) = map.show(&mut w, (0, 200)) {
            return e;
        }
        map.set_mode(mode);
        let (mut nl, mut toff, mut seen, mut q, mut prev) = (0usize, 0usize, 0usize, 0usize, 0i32);
        let mut asked = false;
        'polls: loop {
            // The end of the loop's round: StrategicScreen's water check 0x43E07.
            if let Err(e) = map_water(&mut map, q, ev, &mut nl) {
                return e;
            }
            if q >= n as usize {
                break;
            }
            let (x, y, btn) = (ta[MAP_POLL * q], ta[MAP_POLL * q + 1], ta[MAP_POLL * q + 2]);
            q += 1;
            let qi = (q - 1) as i32;
            if let Err(e) = map.track(&mut w, (x, y)) {
                return e;
            }
            for &(s, c) in &map.frame_log[seen..] {
                if nl * 4 + 4 > ev.len() {
                    return E_ARG;
                }
                ev[nl * 4..nl * 4 + 4].copy_from_slice(&[0, s, c as i32, qi]);
                nl += 1;
            }
            seen = map.frame_log.len();
            // A button that comes up on this poll: the finance page's back button and the number fields act on the
            // release (the window calls track, then release). The map-area clicks run WaitLeftUp instead, in
            // `map_wait_up` below, so their release polls never reach this point.
            let up = prev & !btn & 3;
            if up != 0 {
                for bit in [1, 2] {
                    if up & bit != 0 {
                        if let Err(e) = map.release(&mut w, bit) {
                            return e;
                        }
                    }
                }
                if let Err(e) = map_flip_events(&mut map, ev, &mut nl) {
                    return e;
                }
                // The assignment screen's opening and closing pictures need no time here.
                map.drain();
                // Its question "Hmmm. No one assigned to duty?" opens at the release of Exit.
                let q = map.no_duty_asked();
                if q && !asked {
                    if nl * 4 + 4 > ev.len() {
                        return E_ARG;
                    }
                    ev[nl * 4..nl * 4 + 4].copy_from_slice(&[6, 0, 0, 0]);
                    nl += 1;
                }
                asked = q;
            }
            let press = btn & 3 & !prev;
            prev = btn;
            if press != 0 {
                // The wage question's box (`asking`) holds the screen: its press is the answer and the original
                // reads it in its ConfirmDialog (which this harness stubs with its own answer). The map and the
                // panel run nothing while it shows, so the press takes no start check and no click waits.
                let asking = map.asking();
                let plants = map.plants_shown();
                // The assignment screen (AssignScreen 0x4891C) owns its presses: no start check, no click waits.
                let assigning = map.assigning();
                if let Err(e) = map.click(&mut w, press) {
                    return e;
                }
                if asking || assigning {
                    continue 'polls;
                }
                // Tab 3's processing page (DrawProcessingUsage 0x42148), shown by the press and held until the
                // button comes up; the original draws it in the press poll.
                if !plants && map.plants_shown() {
                    if nl * 4 + 4 > ev.len() {
                        return E_ARG;
                    }
                    ev[nl * 4..nl * 4 + 4].copy_from_slice(&[5, 0, 0, qi]);
                    nl += 1;
                }
                // The guide's quote of the click (host op 302), taken now: the original shows its message box
                // first and speaks after it, so the event goes out after the box events below.
                let said = map.take_said();
                // The panel's start button (field 7): the original checks ButtonAt(7,1) on every panel poll
                // (0x4386C) and shows its message in the loop's StatusMessage box. 0 = the day start path: the
                // original asks its Get to work? question there (ConfirmDialog 0x275E4), which this harness stubs
                // with the NO answer, so the loop goes on. The port runs no day start here.
                if y >= 141 && press & 1 != 0 && !map.box_shown() {
                    match map.start_pressed(&mut w, (x, y)) {
                        Ok(-1) => {}
                        Ok(0) => {}
                        Ok(n) => {
                            if let Err(e) = map.set_msg(&w, n) {
                                return e;
                            }
                        }
                        Err(e) => return e,
                    }
                }
                // The message boxes of the click, one after the other; each waits for a new mouse press (the
                // tape model of StatusMessage: a key would end it too, but this tape has no keys).
                let mut done = false;
                while map.box_shown() {
                    if let Some(t) = map.box_text() {
                        let b = t.as_bytes();
                        if toff + b.len() > tx.len() || nl * 4 + 4 > ev.len() {
                            return E_ARG;
                        }
                        tx[toff..toff + b.len()].copy_from_slice(b);
                        ev[nl * 4..nl * 4 + 4].copy_from_slice(&[1, toff as i32, b.len() as i32, qi]);
                        nl += 1;
                        toff += b.len();
                    }
                    let mut closed = false;
                    while q < n as usize {
                        let bb = ta[MAP_POLL * q + 2];
                        q += 1;
                        if bb & 3 != 0 {
                            for i in [mapui::BoxInput::Down(1), mapui::BoxInput::Up(1)] {
                                if let Err(e) = map.box_input(i) {
                                    return e;
                                }
                            }
                            closed = true;
                            // KeyOrClick 0x67E44 waits until the button is up.
                            while q < n as usize && ta[MAP_POLL * q + 2] & 3 != 0 {
                                q += 1;
                            }
                            break;
                        }
                    }
                    if !closed {
                        done = true;
                        break;
                    }
                }
                for (op, a) in said {
                    if nl * 4 + 4 > ev.len() {
                        return E_ARG;
                    }
                    // Host op 302 (guide_say) is the original's GuideSpeech(quote, category); any other op keeps
                    // its number as the first value.
                    let (x, y) = if op == 302 {
                        (a.first().copied().unwrap_or(0), a.get(1).copied().unwrap_or(0))
                    } else {
                        (op, 0)
                    };
                    ev[nl * 4..nl * 4 + 4].copy_from_slice(&[2, x, y, qi]);
                    nl += 1;
                }
                if done {
                    break 'polls;
                }
                // The WaitLeftUp and WaitRightUp of the click block, except the enemy-hands and not-linked
                // messages (1 and 2), which return before the waits. The map panel's branch (mouse y >= 141) has
                // no waits: the loop polls the release itself, so the same tape entry must not be eaten here.
                let m = map.last_click_msg();
                if y < 141 && m != 1 && m != 2 {
                    prev = btn;
                    for bit in [1, 2] {
                        match map_wait_up(&mut map, &mut w, ta, &mut q, bit, &mut prev, ev, &mut nl) {
                            Ok(true) => {}
                            Ok(false) => break 'polls,
                            Err(e) => return e,
                        }
                    }
                    // Both waits end on a button-up poll; the edge detector must not keep the old press.
                    prev = 0;
                }
            }
        }
        se.copy_from_slice(&w.sector_state[..720]);
        ac.copy_from_slice(&w.accounts[..0xA8]);
        for &(x0, y0, x1, y1) in &map.limit_log {
            if nl * 4 + 4 > ev.len() {
                return E_ARG;
            }
            ev[nl * 4..nl * 4 + 4].copy_from_slice(&[7, (y0 << 16) | x0, (y1 << 16) | x1, 0]);
            nl += 1;
        }
        ct[0] = nl as i32;
        ct[1] = map.warned() as i32;
        ct[2] = w.cur_sector as i32;
        ct[3] = q as i32;
        ct[4] = map.mode();
        ct[5] = w.hinted as i32;
        0
    })
}


/// travprompt_diff: TraversePrompt 0x1CBA8's gate, loop and close on a tape of (x, y, buttons, key or -1) polls.
/// state: selected, mercs, hp, button path, over_map, tile, view cols, view rows, view left, view top (in), corner x, y (out),
/// tile, over_map (out). out: 3 values per poll (lit or -1, redraw, done), then the pick or -1 and the ShowMouse flag.
/// Returns the number of polls; 0 when the gate refuses, E_ARG on a null pointer.
#[no_mangle]
pub unsafe extern "C" fn ja1f_trav_prompt(state: *mut i32, tape: *const i32, n: i32, out: *mut i32) -> i32 {
    if state.is_null() || tape.is_null() || out.is_null() || n < 1 {
        return E_ARG;
    }
    let (st, ta, ou) = (state as usize, tape as usize, out as usize);
    guard(move || {
        let st = std::slice::from_raw_parts_mut(st as *mut i32, 14);
        let tape = std::slice::from_raw_parts(ta as *const i32, n as usize * 4);
        let out = std::slice::from_raw_parts_mut(ou as *mut i32, n as usize * 3 + 2);
        if !travprompt::gate(st[0] as u8, st[1] as u8, st[2] as u8) {
            return 0;
        }
        let (x0, y0) = if st[3] != 0 { strips::trav_button_corner() } else { strips::TRAV_KEY_CORNER };
        st[10] = x0;
        st[11] = y0;
        let mut p = travprompt::Prompt::new(x0, y0);
        let mut used = 0;
        for t in tape.chunks(4) {
            let key = (t[3] >= 0).then_some(t[3] as u8);
            let s = p.poll(t[0], t[1], t[2] as u8, key);
            out[used * 3] = s.lit.map_or(-1, |i| i as i32);
            out[used * 3 + 1] = s.redraw as i32;
            out[used * 3 + 2] = s.done as i32;
            used += 1;
            if s.done {
                let (mx, my) = (t[0], t[1]);
                let in_map = mx >= st[8] && mx < st[8] + st[6] * 16 && my >= st[9] && my < st[9] + st[7] * 14;
                let mut c = cursor::CursorState::default();
                c.over_map = st[4] as u8;
                c.tile = st[5];
                let show = travprompt::close(&mut c, s.pick, in_map);
                st[12] = c.tile;
                st[13] = c.over_map as i32;
                out[used * 3] = s.pick.map_or(-1, |i| strips::TRAV_CODES[i]);
                out[used * 3 + 1] = show as i32;
                break;
            }
        }
        used as i32
    })
}


/// travprompt_diff: the popup picture over a 320 x 200 frame, `lit` = -1 for no word.
#[no_mangle]
pub unsafe extern "C" fn ja1f_trav_picture(iso_path: *const c_char, exe_path: *const c_char, x0: i32, y0: i32, lit: i32, frame: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso_path), cstr(exe_path)) else { return E_ARG };
    if frame.is_null() {
        return E_ARG;
    }
    let fr = frame as usize;
    guard(move || {
        let (c, d) = match (common(iso), panel::panel_data(iso, exe)) {
            (Ok(c), Ok(d)) => (c, d),
            (Err(e), _) | (_, Err(e)) => return e,
        };
        let buf = std::slice::from_raw_parts_mut(fr as *mut u8, 64000);
        let mut table0 = c.remap[0];
        let mut p = panel::Painter { d: &d, buf, table0: &mut table0, table29: panel::table29(&c) };
        strips::trav_popup(&mut p, x0, y0, (lit >= 0).then_some(lit as usize));
        0
    })
}


/// dayend_diff: the wait loop of DayEndScreen? 0x65BD4 on a tape of 8 ints per poll (x, y, buttons, key byte or -1, second key
/// byte, answer of a question in this poll, mouse x and y after that question). `soldiers` = 8 records of 0x200 B, a copy. out
/// gets text lines: "poll N" and the calls of the loop. The test's fire shifts the records up, as its stub in the original.
/// Returns the bytes written, or E_ARG.
#[no_mangle]
pub unsafe extern "C" fn ja1f_dayend_run(soldiers: *const u8, tape: *const i32, n: i32, subtitles: i32, out: *mut u8, cap: i32) -> i32 {
    if soldiers.is_null() || tape.is_null() || out.is_null() || n < 1 || cap < 1 {
        return E_ARG;
    }
    struct T<'a> {
        s: Vec<u8>,
        tape: &'a [i32],
        i: usize,
        m: (i32, i32, u8),
        key: Option<(u8, u8)>,
        log: String,
        subtitles: bool,
    }
    impl T<'_> {
        fn row(&self) -> &[i32] {
            &self.tape[(self.i - 1) * 8..self.i * 8]
        }
    }
    impl dayend::Host for T<'_> {
        fn poll(&mut self) -> bool {
            if self.i * 8 >= self.tape.len() {
                return false;
            }
            self.log.push_str(&format!("poll {}\n", self.i));
            self.i += 1;
            let t = self.row().to_vec();
            self.m = (t[0], t[1], t[2] as u8);
            self.key = (t[3] >= 0).then_some((t[3] as u8, t[4] as u8));
            true
        }
        fn mouse(&self) -> (i32, i32, u8) {
            self.m
        }
        fn key(&mut self) -> Option<u8> {
            self.key.map(|k| k.0)
        }
        fn key2(&mut self) -> u8 {
            self.key.map_or(0, |k| k.1)
        }
        fn exit_prompt(&mut self) -> bool {
            self.log.push_str("exit prompt\n");
            let yes = self.row()[5] != 0;
            if yes {
                self.log.push_str("exit\n");
            }
            yes
        }
        fn say_again(&mut self) {
            self.log.push_str("again\n");
        }
        fn toggle_text(&mut self) {
            self.log.push_str("toggle\n");
        }
        fn button_sound(&mut self, which: u8) {
            self.log.push_str(&format!("sound {}\n", which));
        }
        fn ok_face(&mut self, b: u8, pressed: bool) {
            if pressed {
                self.log.push_str(&format!("press {}\n", b));
            }
        }
        fn wait_left_up(&mut self) {
            self.m.2 &= !1;
        }
        fn present(&self, k: usize) -> bool {
            self.s[k * 0x200 + 0x182] != 0
        }
        fn tip(&mut self, k: Option<usize>) {
            match k {
                Some(k) => {
                    let x = dayend::face_rect(k, false).0;
                    self.log.push_str(&format!("tip {} {} 20 {} 45\n", k + 1, x + 1, x + 29));
                }
                None => self.log.push_str("hide\n"),
            }
        }
        fn ask_fire(&mut self, k: usize) -> bool {
            let r = &self.s[k * 0x200..(k + 1) * 0x200];
            let nick = &r[0x16E..0x16E + 9];
            let nick = &nick[..nick.iter().position(|&c| c == 0).unwrap_or(9)];
            let text = dayend::fire_text(nick);
            self.log.push_str(&format!("ask {} {} {}\n", String::from_utf8_lossy(&text), r[0x179], String::from_utf8_lossy(nick)));
            let t = self.row().to_vec();
            self.m.0 = t[6];
            self.m.1 = t[7];
            t[5] != 0
        }
        fn subtitles(&self) -> bool {
            self.subtitles
        }
        fn close_question(&mut self) {
            self.log.push_str("close\n");
        }
        fn fire(&mut self, k: usize) {
            let (slot, x, y) = dayend::fire_args(&self.s, k);
            self.log.push_str(&format!("fire {} {} {}\ncompact\n", slot, x, y));
            self.s.copy_within((k + 1) * 0x200..8 * 0x200, k * 0x200);
            self.s[7 * 0x200..].fill(0);
        }
        fn redraw(&mut self) {
            self.log.push_str(&format!("redraw {:?}\n", dayend::slot_marks(&self.s)));
        }
    }
    let (so, ta, ou) = (soldiers as usize, tape as usize, out as usize);
    guard(move || {
        let mut t = T { subtitles: subtitles != 0, s: std::slice::from_raw_parts(so as *const u8, 8 * 0x200).to_vec(),
                        tape: std::slice::from_raw_parts(ta as *const i32, n as usize * 8),
                        i: 0, m: (0, 0, 0), key: None, log: String::new() };
        if dayend::wait(&mut t, 15) == dayend::End::Ok {
            t.log.push_str("morning\n");
            if dayend::wait(&mut t, 16) == dayend::End::Ok {
                t.log.push_str("day end\n");
            }
        }
        let b = t.log.as_bytes();
        if b.len() > cap as usize {
            return E_ARG;
        }
        std::ptr::copy_nonoverlapping(b.as_ptr(), ou as *mut u8, b.len());
        b.len() as i32
    })
}


/// guardpic_diff: the first picture of the guard screen (`MapUi::guard_show`): `sectors` 540 bytes, `marks` the 60 old guard counts, sector `cur`, `screen`
/// 64000 bytes and `pal` 768 bytes out. Returns 0, 1 when the screen does not open, or below 0.
///
/// # Safety
/// `iso`, `exe`: NUL-terminated paths; the buffers have the sizes above.
#[no_mangle]
pub unsafe extern "C" fn ja1f_guard_picture(iso: *const c_char, exe: *const c_char, sectors: *const u8, marks: *const i8, cur: i32,
                                            screen: *mut u8, pal: *mut u8, elapsed: *const i32, passes: i32) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if sectors.is_null() || marks.is_null() || screen.is_null() || pal.is_null() {
        return E_ARG;
    }
    let (se, mk, sc, pa, el) = (sectors as usize, marks as usize, screen as usize, pal as usize, elapsed as usize);
    guard(move || {
        let Ok(mut w) = world::World::new_game(iso, exe, 1, 0) else { return E_FILE };
        w.sector_state[..540].copy_from_slice(std::slice::from_raw_parts(se as *const u8, 540));
        w.cur_sector = cur as u8;
        let mut old = [0i8; 60];
        old.copy_from_slice(std::slice::from_raw_parts(mk as *const i8, 60));
        island::set_guard_marks(old);
        let mut map = mapui::MapUi::new(iso, exe, 1);
        match map.guard_open(&mut w) {
            Ok(true) => {}
            Ok(false) => return 1,
            Err(e) => return e,
        }
        // guardpic_diff: the loop passes with these times on the screen timer (ms).
        for k in 0..passes.max(0) as usize {
            if let Err(e) = map.guard_pass_at(&mut w, *(el as *const i32).add(k) as i64) {
                return e;
            }
        }
        std::slice::from_raw_parts_mut(sc as *mut u8, 64000).copy_from_slice(&map.img);
        std::slice::from_raw_parts_mut(pa as *mut u8, 768).copy_from_slice(&map.pal);
        0
    })
}


/// guardpic_diff clicks: as `ja1f_guard_picture` with no rotation (one pass first), then the script of `n` x 4 i32 (x, y, buttons,
/// ctrl) per pass. A step with a button up before it is a press; a step with no button is a hover pass. Returns 0, 1 when the
/// screen does not open, 2 when a box came up, or below 0.
///
/// # Safety
/// As `ja1f_guard_picture`; `script` holds `n` x 4 i32.
#[no_mangle]
pub unsafe extern "C" fn ja1f_guard_clicks(iso: *const c_char, exe: *const c_char, sectors: *const u8, marks: *const i8, cur: i32,
                                           screen: *mut u8, script: *const i32, n: i32) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if sectors.is_null() || marks.is_null() || screen.is_null() || script.is_null() {
        return E_ARG;
    }
    let (se, mk, sc, sp) = (sectors as usize, marks as usize, screen as usize, script as usize);
    guard(move || {
        let Ok(mut w) = world::World::new_game(iso, exe, 1, 0) else { return E_FILE };
        w.sector_state[..540].copy_from_slice(std::slice::from_raw_parts(se as *const u8, 540));
        w.cur_sector = cur as u8;
        let mut old = [0i8; 60];
        old.copy_from_slice(std::slice::from_raw_parts(mk as *const i8, 60));
        island::set_guard_marks(old);
        let mut map = mapui::MapUi::new(iso, exe, 1);
        match map.guard_open(&mut w) {
            Ok(true) => {}
            Ok(false) => return 1,
            Err(e) => return e,
        }
        let mut was = 0;
        for k in 0..n.max(0) as usize {
            let s = std::slice::from_raw_parts((sp as *const i32).add(4 * k), 4);
            if let Err(e) = map.track(&mut w, (s[0], s[1])) {
                return e;
            }
            map.keys.1 = s[3] != 0;
            let r = if s[2] != 0 && was == 0 { map.guard_click(&mut w, s[2]) } else { map.guard_pass_at(&mut w, 0) };
            if let Err(e) = r {
                return e;
            }
            was = s[2];
            if map.box_shown() {
                return 2;
            }
        }
        std::slice::from_raw_parts_mut(sc as *mut u8, 64000).copy_from_slice(&map.img);
        0
    })
}


/// 0x47AE4 (MapUi::assign_start): saved = the screen kept for the leave; places = assign::ITEM_PLACES as 14 x (u16, u16).
#[no_mangle]
pub unsafe extern "C" fn ja1f_assign_start(iso: *const c_char, exe: *const c_char, screen: *const u8, saved: *mut u8, places: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if screen.is_null() || saved.is_null() || places.is_null() {
        return E_ARG;
    }
    let (sc, sa, pl) = (screen as usize, saved as usize, places as usize);
    guard(move || {
        let mut map = mapui::MapUi::new(iso, exe, 1);
        let got = match map.assign_start_test(std::slice::from_raw_parts(sc as *const u8, 64000)) {
            Ok(g) => g,
            Err(e) => return e,
        };
        std::slice::from_raw_parts_mut(sa as *mut u8, 64000).copy_from_slice(&got);
        let o = std::slice::from_raw_parts_mut(pl as *mut u8, 56);
        for (c, &(x, y)) in o.chunks_exact_mut(4).zip(assign::ITEM_PLACES.iter()) {
            c[..2].copy_from_slice(&(x as u16).to_le_bytes());
            c[2..].copy_from_slice(&(y as u16).to_le_bytes());
        }
        0
    })
}


/// 0x424BC (mapui::guard::guard_cell) on `screen`.
#[no_mangle]
pub unsafe extern "C" fn ja1f_guard_cell(iso: *const c_char, exe: *const c_char, n: i32, x0: i32, y0: i32, screen: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if screen.is_null() {
        return E_ARG;
    }
    let sc = screen as usize;
    guard(move || {
        let (c, d) = match (common(iso), panel::panel_data(iso, exe)) {
            (Ok(c), Ok(d)) => (c, d),
            _ => return E_FILE,
        };
        let buf = std::slice::from_raw_parts_mut(sc as *mut u8, 64000);
        let mut table0 = c.remap[0];
        let mut p = panel::Painter { d: &d, buf, table0: &mut table0, table29: panel::table29(&c) };
        mapui::guard::guard_cell(&mut p, n, x0, y0);
        0
    })
}


/// guardopen_diff: the steps of FUN_1328C as text, one line each, "screen" between the two lists; `state` = wobble dx, wobble dy,
/// over_map, cursor tile, changed by `guardopen::mouse_off`. Returns the bytes written, or E_ARG.
///
/// # Safety
/// `state`: 4 ints; `out`: `cap` bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_guard_steps(state: *mut i32, out: *mut u8, cap: i32) -> i32 {
    if state.is_null() || out.is_null() || cap < 1 {
        return E_ARG;
    }
    let mut st: cursor::CursorState = std::mem::zeroed();
    let s = std::slice::from_raw_parts_mut(state, 4);
    st.wobble_dx = s[0] as _;
    st.wobble_dy = s[1] as _;
    st.over_map = s[2] as _;
    st.tile = s[3] as _;
    guardopen::mouse_off(&mut st);
    s.copy_from_slice(&[st.wobble_dx as i32, st.wobble_dy as i32, st.over_map as i32, st.tile as i32]);
    let mut log = String::new();
    for k in guardopen::ENTER {
        log.push_str(&format!("{:?}\n", k));
    }
    log.push_str("screen\n");
    for k in guardopen::LEAVE {
        log.push_str(&format!("{:?}\n", k));
    }
    let b = log.as_bytes();
    let k = b.len().min(cap as usize);
    std::ptr::copy_nonoverlapping(b.as_ptr(), out, k);
    k as i32
}


/// mapkey_diff: MapKeyHandler? 0x426D0. `keys` = n pairs (ascii, scan); ascii 0 = an extended key. `guard` != 0 = the
/// guard screen (no Alt-X). `subs` = the Subtitles switch, in and out. `out` = 2 ints per key: kind (0 nothing, 1 Enter,
/// 2 message box, 3 Alt-X, 4 key L) and the offset of the box text in `text` (NUL ended, -1 = no text). Enter on the
/// guard screen is not pressed here: its exit test is guard_diff's. Returns 0, or an error code.
#[no_mangle]
pub unsafe extern "C" fn ja1f_map_key(iso: *const c_char, exe: *const c_char, save: *const c_char, on_guard: i32,
                                      keys: *const i32, n: i32, subs: *mut i32, out: *mut i32, text: *mut u8,
                                      cap: i32) -> i32 {
    let (Some(iso), Some(exe), Some(save)) = (cstr(iso), cstr(exe), cstr(save)) else { return E_ARG };
    if keys.is_null() || subs.is_null() || out.is_null() || text.is_null() || n < 0 || cap < 0 {
        return E_ARG;
    }
    let (ke, su, ou, te) = (keys as usize, subs as usize, out as usize, text as usize);
    guard(move || {
        // SAFETY: the caller passes 2 n key ints, 2 n out ints, cap text bytes and one int for the switch.
        let ke = std::slice::from_raw_parts(ke as *const i32, 2 * n as usize);
        let ou = std::slice::from_raw_parts_mut(ou as *mut i32, 2 * n as usize);
        let te = std::slice::from_raw_parts_mut(te as *mut u8, cap as usize);
        let su = su as *mut i32;
        let base = match world(iso, exe, save) {
            Ok(w) => w,
            Err(e) => return e,
        };
        let mut w = (*base).clone();
        ctlpanel::set(&mut w, 5, *su as u8);
        let mut map = mapui::MapUi::new(iso, exe, 1);
        map.day = true;
        if let Err(e) = map.show(&mut w, (0, 200)) {
            return e;
        }
        if on_guard != 0 {
            // QICKSTRT.SAV has no current sector; the screen needs one below 90.
            w.cur_sector = 38;
            match map.guard_show(&mut w) {
                Ok(true) => {}
                Ok(false) => return E_ARG,
                Err(e) => return e,
            }
        }
        let mut off = 0usize;
        for i in 0..n as usize {
            let (a, scan) = (ke[2 * i], ke[2 * i + 1]);
            let before = map.again_keys;
            // The window: Alt-X asks if exit_key_ok; every other extended key gives no letter.
            if a == 0 {
                ou[2 * i] = if scan == 0x2D && map.exit_key_ok() { 3 } else { 0 };
                ou[2 * i + 1] = -1;
                continue;
            }
            let c = (a as u8).to_ascii_uppercase();
            let r = match map.key(&mut w, c) {
                Ok(r) => r,
                Err(e) => return e,
            };
            let mut kind = match r {
                mapui::Key::Start => 1,
                _ => 0,
            };
            if map.again_keys != before {
                kind = 4;
            }
            ou[2 * i + 1] = -1;
            if map.box_shown() && kind == 0 {
                kind = 2;
                let t = map.box_text().unwrap_or("").as_bytes().to_vec();
                if off + t.len() + 1 > te.len() {
                    return E_ARG;
                }
                te[off..off + t.len()].copy_from_slice(&t);
                te[off + t.len()] = 0;
                ou[2 * i + 1] = off as i32;
                off += t.len() + 1;
            }
            if map.box_shown() {
                for b in [mapui::BoxInput::Down(1), mapui::BoxInput::Up(1)] {
                    if let Err(e) = map.box_input(b) {
                        return e;
                    }
                }
            }
            ou[2 * i] = kind;
        }
        *su = ctlpanel::get(&w, 5) as i32;
        0
    })
}


/// mappanel_diff: mappanel::draw_tab_switch on `screen` (64000 bytes). Returns 0, or an error code.
#[no_mangle]
pub unsafe extern "C" fn ja1f_map_tab_switch(iso: *const c_char, exe: *const c_char, accounts: *const u8, on_duty: i32,
                                             from: i32, to: i32, screen: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if accounts.is_null() || screen.is_null() || from < 0 || to < 0 {
        return E_ARG;
    }
    let (accounts, screen) = (accounts as usize, screen as usize);
    guard(move || {
        let acc = std::slice::from_raw_parts(accounts as *const u8, 0xA8);
        let scr = std::slice::from_raw_parts_mut(screen as *mut u8, 64000);
        match mappanel::draw_tab_switch(iso, exe, acc, on_duty, from as usize, to as usize, scr) {
            Ok(()) => 0,
            Err(e) => e,
        }
    })
}


/// smallrows_diff: RecordReplayEvent 0x3FA04 `n` times on a log of `start` records; `ev` = n x (from, to, code),
/// `out` = 3 n bytes. Returns the count word.
#[no_mangle]
pub unsafe extern "C" fn ja1f_replay_record(start: usize, ev: *const i32, n: usize, out: *mut u8) -> u32 {
    let mut log = vec![[0u8; 3]; start];
    let e = std::slice::from_raw_parts(ev, n * 3);
    for c in e.chunks(3) {
        play::record_replay_event(&mut log, c[0], c[1], c[2]);
    }
    let o = std::slice::from_raw_parts_mut(out, n * 3);
    for (i, r) in log[start..].iter().enumerate() {
        o[i * 3..i * 3 + 3].copy_from_slice(r);
    }
    play::replay_count(&log)
}


/// buttonat_diff: see `salary::button_hit` (k 0 NO, 1 OK, 2 down, 3 up).
#[no_mangle]
pub extern "C" fn ja1f_salary_button_hit(k: i32, x: i32, y: i32) -> i32 {
    ((0..4).contains(&k) && salary::button_hit(k as usize, x, y)) as i32
}


/// The replay log through the quick save, for the CopyReplayRec? 0x2C7D0 and OpenReplayRec 0x2C834 test: a new-game world
/// with `n` records of `recs` writes QUICK.SAV (`tail`: its last 3 x n bytes; `count`: its block 36), and Quick Restore of
/// that file gives the log back (`back`, 3 x n bytes). Returns 0, or a negative error.
///
/// # Safety
/// The paths are C strings; `recs`, `tail` and `back` hold 3 x n bytes, `count` is valid.
#[no_mangle]
pub unsafe extern "C" fn ja1f_replay_tail(iso: *const c_char, exe: *const c_char, recs: *const u8, n: i32, tail: *mut u8,
                                          count: *mut i32, back: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    let Ok(jagged) = jagged_dat(iso, exe) else { return E_FILE };
    let Ok(mut w) = world::World::new_game(iso, exe, 0, 0) else { return E_FILE };
    let k = 3 * n as usize;
    w.replay_log = std::slice::from_raw_parts(recs, k).chunks(3).map(|c| [c[0], c[1], c[2]]).collect();
    let q = quicksave::write(&w, -1);
    std::ptr::copy_nonoverlapping(q[q.len() - k..].as_ptr(), tail, k);
    *count = u16::from_le_bytes([q[0xC3B2], q[0xC3B3]]) as i32;
    w.replay_log.clear();
    if quicksave::restore(&mut w, &jagged, &q).is_err() {
        return E_FILE;
    }
    for (i, r) in w.replay_log.iter().enumerate().take(n as usize) {
        std::ptr::copy_nonoverlapping(r.as_ptr(), back.add(3 * i), 3);
    }
    if w.replay_log.len() != n as usize {
        return E_FILE;
    }
    0
}


/// island::sector on the clean map for the DrawCellAndMarkers? 0x41994 test: `r` 60 x 9 bytes, sector `s`, its signed guard
/// mark; `clean` 320 x 200, in and out. Returns 0, or a negative error.
///
/// # Safety
/// `iso`, `exe`: NUL-terminated paths; the buffers have the sizes above.
#[no_mangle]
pub unsafe extern "C" fn ja1f_map_cell(iso: *const c_char, exe: *const c_char, r: *const u8, s: i32, mark: i32, clean: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    let (map, d) = match (island::map_data(iso, exe), panel::panel_data(iso, exe)) {
        (Ok(m), Ok(d)) => (m, d),
        _ => return E_FILE,
    };
    let s = s as usize;
    let rec = std::slice::from_raw_parts(r.add(s * 9), 9);
    island::sector(&map, &d.sheet, rec, mark as i8, s, std::slice::from_raw_parts_mut(clean, 64000));
    0
}

