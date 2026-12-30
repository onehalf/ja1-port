use crate::*;
use crate::render::{Scene, SceneSoldiers, MAP};
use crate::soldier::{SoldierEnv, REC};
use std::ffi::c_char;
use super::{cstr, guard};

/// C layout of the test interface scene (tactical_map.md "Front-end test interface").
#[repr(C)]
pub struct Ja1fScene {
    pub tilemap: *const u8,
    pub soldiers: *mut u8,
    pub script_words: *const u16,
    pub seen: *const u8,
    pub show_all: u8,
    pub viewer: u8,
    pub selected: u8,
    pub shade: u8,
    /// 200 x 12 bytes or null (no ground items drawn).
    pub ground_items: *const u8,
}


/// # Safety
/// The scene pointers must be valid: tilemap 3136 * 8 bytes, soldiers 48 * 512 bytes, script_words 48 u16,
/// seen 64 * 512 bytes, ground_items null or 200 * 12 bytes.
unsafe fn render_scene(iso_path: &str, exe_path: &str, tileset: i32, sc: &Ja1fScene, c0: i32, r0: i32, cols: i32, rows: i32) -> Result<Vec<u8>, i32> {
    if !(0..=9).contains(&tileset) {
        return Err(E_SECTOR);
    }
    check_view(c0, r0, cols, rows)?;
    if sc.tilemap.is_null() || sc.soldiers.is_null() || sc.script_words.is_null() || sc.seen.is_null() {
        return Err(E_ARG);
    }
    let c = common(iso_path)?;
    let e = exe_tables(exe_path)?;
    let t = tileset_data(iso_path, tileset as u8)?;
    let bank = soldier_bank(iso_path)?;
    let tilemap = std::slice::from_raw_parts(sc.tilemap, MAP as usize * MAP as usize * 8);
    let records = std::slice::from_raw_parts_mut(sc.soldiers, 48 * REC);
    let words = std::slice::from_raw_parts(sc.script_words, 48);
    let seen = std::slice::from_raw_parts(sc.seen, 64 * 512);
    let ground = if sc.ground_items.is_null() { None } else { Some(std::slice::from_raw_parts(sc.ground_items, 2400)) };
    // Tables as the static scene uses them: table 28 is the tileset's (LST overrides); 29 already has its overrides.
    let mut remap = c.remap.clone();
    remap[28] = t.table28;
    let art = |l: &crate::soldier::LookWanted| crate::look_art(iso_path, l);
    let looks: Option<&dyn Fn(&crate::soldier::LookWanted) -> _> = if crate::merc_looks_on() { Some(&art) } else { None };
    let env = SoldierEnv { bank: &bank, remap: &remap, seen, show_all: sc.show_all != 0, viewer: sc.viewer, selected: sc.selected, shade: sc.shade, looks };
    let soldiers = SceneSoldiers { env, records: std::cell::RefCell::new(records), script_words: words, texts: None };
    let scene = Scene { common: &c, exe: &e, ts: &t, sector: 1, c0, r0, cols, rows, tilemap: Some(tilemap), soldiers: Some(soldiers), cursor: None, lines: Vec::new(), portraits: None, fx: None, shadows: true, roofs: crate::debugkeys::roofs() != 0, dark: None, ground };
    Ok(scene.window())
}


/// # Safety
/// `iso_path`, `exe_path`: NUL-terminated paths; `scene`: valid Ja1fScene; `out`: room for 16*cols * 14*rows bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_render_scene(
    iso_path: *const c_char,
    exe_path: *const c_char,
    tileset: i32,
    scene: *const Ja1fScene,
    c0: i32,
    r0: i32,
    cols: i32,
    rows: i32,
    out: *mut u8,
) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso_path), cstr(exe_path)) else { return E_ARG };
    if out.is_null() || scene.is_null() {
        return E_ARG;
    }
    let (out, scene) = (out as usize, scene as usize);
    guard(move || match render_scene(iso, exe, tileset, &*(scene as *const Ja1fScene), c0, r0, cols, rows) {
        Ok(v) => {
            std::ptr::copy_nonoverlapping(v.as_ptr(), out as *mut u8, v.len());
            0
        }
        Err(e) => e,
    })
}


/// Test interface of cursor.md "Hover": `n` hover steps at mouse tile `tile` on the library world `w` (host `h`),
/// with gv_t3 from JA.EXE. `st` and `hs` are read and written back. The original is UseItemAt 0x1D9B8.
///
/// # Safety
/// `w` / `h` valid library world and host; `st`, `hs` valid; `exe_path` NUL-terminated.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn ja1f_hover(
    w: *mut host::Ja1World,
    h: *const host::Ja1Host,
    exe_path: *const c_char,
    st: *mut cursor::CursorState,
    hs: *mut cursor::HoverState,
    tile: i32,
    shift: i32,
    alt: i32,
    n: i32,
) -> i32 {
    let Some(exe) = cstr(exe_path) else { return E_ARG };
    if w.is_null() || h.is_null() || st.is_null() || hs.is_null() {
        return E_ARG;
    }
    let (wp, hp, sp, hsp) = (w as usize, h as usize, st as usize, hs as usize);
    guard(move || {
        let e = match exe_tables(exe) {
            Ok(e) => e,
            Err(c) => return c,
        };
        let mut hv = cursor::Hover {
            w: wp as *mut host::Ja1World,
            h: hp as *const host::Ja1Host,
            st: &mut *(sp as *mut cursor::CursorState),
            hs: &mut *(hsp as *mut cursor::HoverState),
            gv_t3: &e.gv_t3,
            shift: shift != 0,
            alt: alt != 0,
            confirm_move: false,
            fast_fire: false,
            drag: 0,
            squad: 0,
            aim_next: 0,
        };
        for _ in 0..n {
            hv.step(tile);
        }
        0
    })
}


/// Test entry for validate/diff/click_diff.py: `Hover::press_walks` (1 = this left press reaches AllMoveTraverse?).
#[no_mangle]
pub unsafe extern "C" fn ja1f_press_walks(
    w: *mut host::Ja1World,
    h: *const host::Ja1Host,
    exe_path: *const c_char,
    st: *mut cursor::CursorState,
    hs: *mut cursor::HoverState,
    tile: i32,
    shift: i32,
) -> i32 {
    let Some(exe) = cstr(exe_path) else { return E_ARG };
    if w.is_null() || h.is_null() || st.is_null() || hs.is_null() {
        return E_ARG;
    }
    let (wp, hp, sp, hsp) = (w as usize, h as usize, st as usize, hs as usize);
    guard(move || {
        let e = match exe_tables(exe) {
            Ok(e) => e,
            Err(c) => return c,
        };
        let hv = cursor::Hover {
            w: wp as *mut host::Ja1World,
            h: hp as *const host::Ja1Host,
            st: &mut *(sp as *mut cursor::CursorState),
            hs: &mut *(hsp as *mut cursor::HoverState),
            gv_t3: &e.gv_t3,
            shift: shift != 0,
            alt: false,
            confirm_move: false,
            fast_fire: false,
            drag: 0,
            squad: 0,
            aim_next: 0,
        };
        hv.press_walks(tile) as i32
    })
}


/// Test interface of cursor.md "Clicks": one click of `button` (1 left, 2 right) at `tile`; an open wait (aim or
/// confirm) gets a left click on `tile` at once. The library calls are not run: each one is written to `log` (8
/// int32 per call: kind 1 click / 2 reload / 3 select / 4 move, then its arguments; at most 8 calls, count in
/// `log_n`) and answered from `rets` (click, reload, select; a move gives 0). `status` gets the status line text
/// (80 bytes, NUL-ended, "" for none), `wait` the wait kind (0 none, 1 aim, 2 confirm, 3 walk, 4 posture).
/// A right press is a hold (cursor.md "Clicks", right step 3): `polls` = count n, then n pairs (buttons: 1 left,
/// 2 right; mouse y), the press at y 100 (null: one poll with both buttons up); a posture confirm gets the scripted
/// answer; then kinds 5 turn (slot, d, ticks; answered from rets[5]), 6 set anim (slot, code, keep, reset), 7 look, 8 merc message (slot, quote, near).
///
/// # Safety
/// As ja1f_hover (the original is UseItemAt 0x1D9B8, the click path); `rets` 5 int32 (7 with `polls`: rets[6] = the Fast Firing switch), `log` 64 int32, `log_n` 1 int32, `status` 80 bytes, `wait` 1
/// int32, `polls` null or 1 + 2n int32.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn ja1f_click(
    w: *mut host::Ja1World,
    h: *const host::Ja1Host,
    exe_path: *const c_char,
    st: *mut cursor::CursorState,
    hs: *mut cursor::HoverState,
    tile: i32,
    button: i32,
    shift: i32,
    alt: i32,
    rets: *const i32,
    log: *mut i32,
    log_n: *mut i32,
    status: *mut u8,
    wait: *mut i32,
    polls: *const i32,
    aim: *const i32,
) -> i32 {
    let Some(exe) = cstr(exe_path) else { return E_ARG };
    if w.is_null() || h.is_null() || st.is_null() || hs.is_null() || rets.is_null() || log.is_null()
        || log_n.is_null() || status.is_null() || wait.is_null() {
        return E_ARG;
    }
    let (wp, hp, sp, hsp) = (w as usize, h as usize, st as usize, hs as usize);
    let r = [*rets, *rets.add(1), *rets.add(2), if polls.is_null() { 0 } else { *rets.add(5) }];
    let (answer, confirm_move) = (*rets.add(3), *rets.add(4));
    let fast_fire = if polls.is_null() { 0 } else { *rets.add(6) };
    let pl: Vec<(i32, i32)> = if polls.is_null() {
        vec![(0, 100)]
    } else {
        (0..*polls as usize).map(|k| (*polls.add(1 + 2 * k), *polls.add(2 + 2 * k))).collect()
    };
    // AimLoop 0x1D744: `aim` = count n, then n pairs (buttons, key) per poll; a key is read before the buttons.
    let aim_script: Vec<cursor::Answer> = if aim.is_null() {
        Vec::new()
    } else {
        (0..*aim as usize).filter_map(|k| match (*aim.add(1 + 2 * k), *aim.add(2 + 2 * k)) {
            (_, 27) => Some(cursor::Answer::Escape),
            (b, _) if b & 1 != 0 => Some(cursor::Answer::Left(tile)),
            (b, _) if b & 2 != 0 => Some(cursor::Answer::Right),
            _ => None,
        }).collect()
    };
    let (lp, np, tp, wtp) = (log as usize, log_n as usize, status as usize, wait as usize);
    guard(move || {
        let e = match exe_tables(exe) {
            Ok(e) => e,
            Err(c) => return c,
        };
        let calls = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let c2 = calls.clone();
        cursor::LIB_HOOK.with(|k| {
            *k.borrow_mut() = Some(Box::new(move |c: cursor::LibCall| {
                use cursor::LibCall::*;
                let (row, ret) = match c {
                    Click { slot, tile, item } => ([1, slot, tile, item, 0, 0, 0, 0], r[0]),
                    ClickDetector { slot, tile } => ([1, slot, tile, 0x4D, 0, 0, 0, 0], r[0]),
                    Reload { slot } => ([2, slot, 0, 0, 0, 0, 0, 0], r[1]),
                    Select { slot, force, quote } => {
                        if r[2] != 0 {
                            // As the library: a selection that works makes the merc the selected one.
                            (*(wp as *mut host::Ja1World)).selected = slot as u8;
                        }
                        ([3, slot, force, quote, 0, 0, 0, 0], r[2])
                    }
                    // As the original test's record: a move order counts when its gates pass.
                    Move { slot, tile, .. } if cursor::move_gate(wp as *mut host::Ja1World, hp as *const host::Ja1Host,
                                                                 slot, tile) == 0 => return 0,
                    Move { slot, tile, marker, sneak, b177, alt, walk, .. } =>
                        ([4, slot, tile, marker, sneak, alt, walk.unwrap_or(-1), b177], 0),
                    // The gates run in the library (they change nothing).
                    Gate { slot, tile } => return cursor::move_gate(wp as *mut host::Ja1World, hp as *const host::Ja1Host, slot, tile),
                    Turn { slot, d, ticks } => ([5, slot, d, ticks, 0, 0, 0, 0], r[3]),
                    Anim { slot, code, keep, reset } => ([6, slot, code, keep, reset, 0, 0, 0], 0),
                    Message { slot, quote, near } => ([8, slot, quote, near, 0, 0, 0, 0], 0),
                    Effect { slot, kind } => ([10, slot, kind, 0, 0, 0, 0, 0], 0),
                    CursorBack => ([11, 0, 0, 0, 0, 0, 0, 0], 0),
                };
                c2.borrow_mut().push(row);
                ret
            }))
        });
        let mut hv = cursor::Hover {
            w: wp as *mut host::Ja1World,
            h: hp as *const host::Ja1Host,
            st: &mut *(sp as *mut cursor::CursorState),
            hs: &mut *(hsp as *mut cursor::HoverState),
            gv_t3: &e.gv_t3,
            shift: shift != 0,
            alt: alt != 0,
            confirm_move: confirm_move != 0,
            fast_fire: fast_fire != 0,
            drag: 0,
            squad: 0,
            aim_next: 0,
        };
        let scripted = |a: i32| match a {
            1 => cursor::Answer::Escape,
            2 => cursor::Answer::Right,
            3 => cursor::Answer::Left(tile + 1),
            _ => cursor::Answer::Left(tile),
        };
        let mut out = if button == 2 { hv.right(tile, 100) } else { hv.left(tile) };
        let mut kind = 0;
        if button == 2 {
            let mut k = 0;
            let mut last = (0, 100);
            let mut look = false;
            while let Some(wt) = out.wait {
                let a = match wt {
                    cursor::ClickWait::Hold(h) if h.check => cursor::Answer::Poll { left: false, right: last.0 & 2 != 0, y: last.1 },
                    cursor::ClickWait::Hold(_) => {
                        // (past the list: both buttons up)
                        last = pl.get(k).copied().unwrap_or((0, last.1));
                        k += 1;
                        cursor::Answer::Poll { left: last.0 & 1 != 0, right: last.0 & 2 != 0, y: last.1 }
                    }
                    cursor::ClickWait::Posture(_) => {
                        kind = 4;
                        scripted(answer)
                    }
                    _ => break,
                };
                let o2 = hv.answer(wt, a);
                look |= o2.look;
                out = cursor::ClickOut { status: out.status.or(o2.status), ..o2 };
            }
            if look {
                calls.borrow_mut().push([7, 0, 0, 0, 0, 0, 0, 0]);
            }
        }
        if kind == 0 {
            kind = match out.wait {
                Some(cursor::ClickWait::Aim { .. }) => 1,
                Some(cursor::ClickWait::Confirm { .. }) => 2,
                Some(cursor::ClickWait::Walk { .. }) => 3,
                _ => 0,
            };
        }
        if let Some(wt) = out.wait {
            // The aim always fires (its button is still down); a confirm gets the scripted answer.
            let a = if kind == 1 { cursor::Answer::Left(tile) } else { scripted(answer) };
            let mut wt = wt;
            let mut last = a;
            if kind == 1 {
                for &step in &aim_script {
                    if step != cursor::Answer::Right {
                        last = step;
                        break;
                    }
                    let o2 = hv.answer(wt, step);
                    wt = o2.wait.unwrap_or(wt);
                    calls.borrow_mut().push([9, hv.st.ap, hv.st.ap_fg as i32, hv.st.ap_shadow as i32, 0, 0, 0, 0]);
                }
            }
            let o2 = hv.answer(wt, last);
            out.status = out.status.or(o2.status);
        }
        cursor::LIB_HOOK.with(|k| *k.borrow_mut() = None);
        let calls = calls.borrow();
        for (i, row) in calls.iter().take(8).enumerate() {
            for (j, v) in row.iter().enumerate() {
                *(lp as *mut i32).add(8 * i + j) = *v;
            }
        }
        *(np as *mut i32) = calls.len() as i32;
        *(wtp as *mut i32) = kind;
        let text = out.status.unwrap_or_default();
        let b = text.as_bytes();
        let n = b.len().min(79);
        std::ptr::copy_nonoverlapping(b.as_ptr(), tp as *mut u8, n);
        *(tp as *mut u8).add(n) = 0;
        0
    })
}


/// Test interface of cursor.md "Drawing": the target mark, then the cursor pass, into `back` (384 x 854, in and
/// out) with a tile map (3136 x 8 bytes, for the occupant), remap table 0 (256 bytes, in and out) and the view in
/// pixels (x, y, w, h).
/// `st` is read and written back.
///
/// # Safety
/// All pointers valid with the sizes above; paths NUL-terminated.
#[no_mangle]
pub unsafe extern "C" fn ja1f_cursor_draw(
    iso_path: *const c_char,
    exe_path: *const c_char,
    tileset: i32,
    tilemap: *const u8,
    soldiers: *const u8,
    table0: *mut u8,
    view: *const i32,
    st: *mut cursor::CursorState,
    back: *mut u8,
) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso_path), cstr(exe_path)) else { return E_ARG };
    if tilemap.is_null() || soldiers.is_null() || table0.is_null() || view.is_null() || st.is_null() || back.is_null() || !(0..=9).contains(&tileset) {
        return E_ARG;
    }
    let (tilemap, soldiers, table0, view, st, back) =
        (tilemap as usize, soldiers as usize, table0 as usize, view as usize, st as usize, back as usize);
    guard(move || {
        let run = || -> Result<(), i32> {
            let e = exe_tables(exe)?;
            let t = tileset_data(iso, tileset as u8)?;
            let pd = panel::panel_data(iso, exe)?;
            let tm = std::slice::from_raw_parts(tilemap as *const u8, 3136 * 8);
            let v = std::slice::from_raw_parts(view as *const i32, 4);
            let st = &mut *(st as *mut cursor::CursorState);
            let buf = std::slice::from_raw_parts_mut(back as *mut u8, (render::PITCH * render::HEIGHT) as usize);
            let mut t0 = [0u8; 256];
            t0.copy_from_slice(std::slice::from_raw_parts(table0 as *const u8, 256));
            let mut env = cursor::CursorEnv { table: &e.cursor, font0: &pd.fonts[0], table0: t0, view_x: v[0], view_y: v[1], view_w: v[2], view_h: v[3] };
            // SPEC GAP: a mouse tile off the map has no occupant; taken as 0x40 (none).
            let occ = if (0..3136).contains(&st.tile) { tm[st.tile as usize * 8 + 5] } else { 0x40 };
            let recs = std::slice::from_raw_parts(soldiers as *const u8, 48 * 512);
            let cc = if ((occ & 0x7F) as usize) < 48 { recs[(occ & 0x7F) as usize * 512 + 0x9C] } else { 0 };
            cursor::target_mark(buf, &t.sprites, &mut env, st, occ, cc);
            cursor::cursor_pass(buf, &t.sprites, &mut env, st, Some((recs, tm)), None);
            std::slice::from_raw_parts_mut(table0 as *mut u8, 256).copy_from_slice(&env.table0);
            Ok(())
        };
        match run() {
            Ok(()) => 0,
            Err(e) => e,
        }
    })
}


/// SetViewPose? 0x2B6A0: the soldier's view pose from its level byte (+0x192) and item 3 type (+0x24).
#[no_mangle]
pub extern "C" fn ja1f_view_pose(level: u8, item3: u8) -> i32 {
    ja1logic::sector::view_pose(level, item3) as i32
}


/// C layout of the panel test interface (panel.md "Front-end interface").
#[repr(C)]
pub struct Ja1fPanel {
    pub slot: u8,
    pub selected: u8,
    pub combat: u8,
    pub opt_onscreen: u8,
    pub speaker: u8,
    pub hover: u8,
    pub ap_warned: [u8; 8],
    pub faces: *const u8,
    pub soldiers: *mut u8,
    pub table0: *mut u8,
}


/// # Safety
/// Pointers of `p` valid (faces 8 x 1024, soldiers 48 x 512, table0 256); `panel` 320 x 200 bytes.
unsafe fn draw_slot(iso_path: &str, exe_path: &str, tileset: i32, p: &Ja1fPanel, panel: *mut u8, what: i32)
    -> Result<(), i32> {
    if !(0..=9).contains(&tileset) || p.faces.is_null() || p.soldiers.is_null() || p.table0.is_null() {
        return Err(E_ARG);
    }
    let c = common(iso_path)?;
    let d = panel::panel_data(iso_path, exe_path)?;
    let t = tileset_data(iso_path, tileset as u8)?;
    let faces = std::slice::from_raw_parts(p.faces, 8 * 1024);
    let soldiers = std::slice::from_raw_parts_mut(p.soldiers, 48 * REC);
    let table0 = &mut *(p.table0 as *mut [u8; 256]);
    let buf = std::slice::from_raw_parts_mut(panel, (panel::PW * panel::PH) as usize);
    let env = panel::SlotEnv {
        slot: p.slot,
        selected: p.selected,
        combat: p.combat,
        opt_onscreen: p.opt_onscreen,
        speaker: p.speaker,
        hover: p.hover,
        ap_warned: p.ap_warned,
        faces,
        tileset: &t,
    };
    let mut painter = panel::Painter { d: &d, buf, table0, table29: panel::table29(&c) };
    match what {
        -1 => panel::draw_slot(&mut painter, &env, soldiers),
        0 => panel::draw_switch_view(&mut painter, &env, soldiers),
        1..=7 => panel::switch_frame(&mut painter, p.slot, p.selected, what as usize),
        0x100..=0x105 => {
            let i = (what - 0x100) as usize / 2;
            panel::switch_face(&mut painter, p.slot, p.selected, i, what & 1 != 0, true)
        }
        _ => return Err(E_ARG),
    }
    Ok(())
}


/// Draw one merc panel slot into `panel` (320 x 200, in/out).
///
/// # Safety
/// `iso_path`, `exe_path`: NUL-terminated paths; `p`: valid Ja1fPanel; `panel`: 320 x 200 bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_draw_slot(
    iso_path: *const c_char,
    exe_path: *const c_char,
    tileset: i32,
    p: *const Ja1fPanel,
    panel: *mut u8,
) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso_path), cstr(exe_path)) else { return E_ARG };
    if p.is_null() || panel.is_null() {
        return E_ARG;
    }
    let (p, panel) = (p as usize, panel as usize);
    guard(move || match draw_slot(iso, exe, tileset, &*(p as *const Ja1fPanel), panel as *mut u8, -1) {
        Ok(()) => 0,
        Err(e) => e,
    })
}


/// panel.md "The switch view": what = 0 the switch view of slot p.slot, 1..7 an open / close animation frame
/// (slot background element `what`), 0x100 + 2 i + on = switch i's pressed face.
///
/// # Safety
/// As ja1f_draw_slot.
#[no_mangle]
pub unsafe extern "C" fn ja1f_draw_switch(
    iso_path: *const c_char,
    exe_path: *const c_char,
    tileset: i32,
    p: *const Ja1fPanel,
    panel: *mut u8,
    what: i32,
) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso_path), cstr(exe_path)) else { return E_ARG };
    if p.is_null() || panel.is_null() {
        return E_ARG;
    }
    let (p, panel) = (p as usize, panel as usize);
    guard(move || match draw_slot(iso, exe, tileset, &*(p as *const Ja1fPanel), panel as *mut u8, what) {
        Ok(()) => 0,
        Err(e) => e,
    })
}


/// tacredraw_diff: the inputs of one tactical frame (TacticalRedraw 0x176C8) on a world restored from a quick save.
#[repr(C)]
pub struct Ja1fFrame {
    pub tileset: i32,
    pub c0: i32,
    pub r0: i32,
    pub cols: i32,
    pub rows: i32,
    pub turn_timer: i32,
    pub turn_timer2: i32,
    pub time_compress: i32,
    pub darken: i32,
    pub stop_timer: i32,
    pub screen_drawn: i32,
    pub sees_slot: i32,
    pub lit: i32,
    pub named: i32,
    pub roofs: i32,
    pub show_all: i32,
    pub view_mode: i32,
    pub banner_colour: i32,
    pub banner: *const c_char,
    pub sees_text: *const c_char,
    /// `patch_n` triples (soldier slot, record offset, byte), the 288 bytes of the effect records (null = keep), and
    /// the 240 bytes of the hit-number texts (null = keep).
    pub patch: *const i32,
    pub patch_n: i32,
    pub fx: *const u8,
    pub dmg_text: *const u8,
    /// 8 x 1024 face buffers, the combat byte, and the 8 "AP warned" bytes.
    pub faces: *const u8,
    pub combat: i32,
    pub ap_warned: *const u8,
    /// Out: the 8 eye bytes +0x1AC after the frame (null = not wanted).
    pub eyes_out: *mut u8,
}


/// tacredraw_diff: restore the fixed part + tail `q` of a quick save on the day save `day`, and draw one frame with
/// `enter::render_world_cursor`. `st` is read and written back; `out` gets 16*cols x 14*rows bytes, and
/// `reload_msg` the byte the frame sets (0x284F14 in the original is cleared by the frame: see the test).
///
/// # Safety
/// The paths and the texts are C strings; `q`: `q_len` bytes; `fr`, `st`, `reload_msg`: valid; `out`: room for the view.
#[no_mangle]
pub unsafe extern "C" fn ja1f_tactical_frame(iso_path: *const c_char, exe_path: *const c_char, day_path: *const c_char,
                                             q: *const u8, q_len: usize, fr: *const Ja1fFrame,
                                             st: *mut cursor::CursorState, out: *mut u8, reload_msg: *mut u8) -> i32 {
    let (Some(iso), Some(exe), Some(day)) = (cstr(iso_path), cstr(exe_path), cstr(day_path)) else { return E_ARG };
    if q.is_null() || out.is_null() || fr.is_null() || st.is_null() || q_len > 1 << 24 {
        return E_ARG;
    }
    let (q, fr, st, out, reload_msg) = (q as usize, fr as usize, st as usize, out as usize, reload_msg as usize);
    guard(move || {
        let fr = &*(fr as *const Ja1fFrame);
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
        w.update.turn_timer = fr.turn_timer as i16;
        w.update.turn_timer2 = fr.turn_timer2 as i16;
        w.update.time_compress = fr.time_compress as u8;
        w.update.stop_timer = fr.stop_timer;
        w.update.screen_drawn = fr.screen_drawn as u8;
        w.update.sees_slot = fr.sees_slot as u8;
        w.update.follow_all = fr.show_all as _;
        w.update.opt_reload_msg = 0;
        w.opt_onscreen = fr.view_mode as u8;
        w.view_w = fr.cols * 16;
        w.view_h = fr.rows * 14;
        if fr.patch_n > 0 {
            for t in std::slice::from_raw_parts(fr.patch, fr.patch_n as usize * 3).chunks(3) {
                w.soldiers[t[0] as usize * 512 + t[1] as usize] = t[2] as u8;
            }
        }
        if !fr.fx.is_null() {
            w.fx_anims.copy_from_slice(std::slice::from_raw_parts(fr.fx, 288));
        }
        if !fr.dmg_text.is_null() {
            w.dmg_text.copy_from_slice(std::slice::from_raw_parts(fr.dmg_text, 240));
        }
        if !fr.sees_text.is_null() {
            w.sees_text = std::ffi::CStr::from_ptr(fr.sees_text).to_bytes().to_vec();
        }
        if fr.darken != 0 {
            enter::darken_next();
        }
        w.combat = fr.combat as _;
        if !fr.ap_warned.is_null() {
            let n = w.ap_warned.len().min(8);
            w.ap_warned[..n].copy_from_slice(std::slice::from_raw_parts(fr.ap_warned, n));
        }
        if !fr.faces.is_null() {
            enter::view_faces(std::slice::from_raw_parts(fr.faces, 8 * 1024));
        }
        enter::label_slots(fr.lit as u8, fr.named as u8);
        debugkeys::set_roofs(fr.roofs as u8);
        let banner_text = if fr.banner.is_null() { None } else { cstr(fr.banner) };
        let banner = banner_text.map(|t| (t, fr.banner_colour as u8));
        let img = enter::render_world_cursor(iso, exe, &mut w, fr.tileset as u8, fr.c0, fr.r0, fr.cols, fr.rows,
                                             Some(&mut *(st as *mut cursor::CursorState)), banner, None);
        enter::label_slots(0x40, 0x40);
        debugkeys::set_roofs(1);
        match img {
            Ok(v) => {
                std::ptr::copy_nonoverlapping(v.as_ptr(), out as *mut u8, v.len());
                if reload_msg != 0 {
                    *(reload_msg as *mut u8) = w.update.opt_reload_msg;
                }
                if !fr.eyes_out.is_null() {
                    for k in 0..8 {
                        *fr.eyes_out.add(k) = w.soldiers[k * 512 + 0x1AC];
                    }
                }
                0
            }
            Err(e) => e,
        }
    })
}


/// The stat popup of slot k: the picture and numbers into `panel` at (173, 18), the block to `screen`.
///
/// # Safety
/// `soldiers`: 48 x 512 bytes; `panel`, `screen`: 320 x 200 bytes each.
#[no_mangle]
pub unsafe extern "C" fn ja1f_draw_popup(
    iso_path: *const c_char,
    exe_path: *const c_char,
    k: i32,
    soldiers: *const u8,
    panel: *mut u8,
    screen: *mut u8,
) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso_path), cstr(exe_path)) else { return E_ARG };
    if !(0..8).contains(&k) || soldiers.is_null() || panel.is_null() || screen.is_null() {
        return E_ARG;
    }
    let (soldiers, panel, screen) = (soldiers as usize, panel as usize, screen as usize);
    guard(move || {
        let (c, d) = match (common(iso), panel::panel_data(iso, exe)) {
            (Ok(c), Ok(d)) => (c, d),
            (Err(e), _) | (_, Err(e)) => return e,
        };
        let soldiers = std::slice::from_raw_parts(soldiers as *const u8, 48 * REC);
        let buf = std::slice::from_raw_parts_mut(panel as *mut u8, (panel::PW * panel::PH) as usize);
        let scr = std::slice::from_raw_parts_mut(screen as *mut u8, (panel::PW * panel::PH) as usize);
        let mut table0 = c.remap[0];
        let mut painter = panel::Painter { d: &d, buf, table0: &mut table0, table29: panel::table29(&c) };
        panel::draw_popup(&mut painter, soldiers, k as usize);
        let (sx, sy) = screen::slot_origin(k as usize);
        panel::popup_to_screen(painter.buf, scr, k as usize, sx, sy);
        0
    })
}


/// The drown / injection popup (LoadPopups? 0x288DC, host op 71): writes the frames into `out` and
/// returns the byte count, or a negative error. `out` = [n i32][per frame: x i32, y i32, w i32, h i32,
/// then the 120 x 60 source block].
///
/// # Safety
/// `iso_path`, `exe_path`: NUL-terminated paths; `out`: room for `out_size` bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_popup(
    iso_path: *const c_char,
    exe_path: *const c_char,
    slot: i32,
    selected: i32,
    flag: i32,
    out: *mut u8,
    out_size: i32,
) -> i32 {
    let (Some(_iso), Some(exe)) = (cstr(iso_path), cstr(exe_path)) else { return E_ARG };
    if out.is_null() || !(0..8).contains(&slot) {
        return E_ARG;
    }
    let (out, out_size) = (out as usize, out_size.max(0) as usize);
    if out_size < 4 {
        return E_ARG;
    }
    guard(move || {
        let f = match popup::frames(exe, slot as u8, selected as u8, flag) {
            Ok(f) => f,
            Err(e) => return e.raw_os_error().unwrap_or(E_FILE),
        };
        // The 4-byte count comes before the frames: `out_size - 4` bytes hold them.
        let n = ((out_size - 4) / (16 + popup::W as usize * popup::H as usize)).min(f.len());
        let buf = std::slice::from_raw_parts_mut(out as *mut u8, out_size);
        buf[..4].copy_from_slice(&(n as i32).to_le_bytes());
        let mut p = 4;
        for fr in &f[..n] {
            for (i, v) in [fr.x, fr.y, fr.w, fr.h].iter().enumerate() {
                buf[p + 4 * i..p + 4 * i + 4].copy_from_slice(&v.to_le_bytes());
            }
            p += 16;
            buf[p..p + (popup::W as usize * popup::H as usize)].copy_from_slice(&fr.src);
            p += popup::W as usize * popup::H as usize;
        }
        p as i32
    })
}


/// Draw frame `index` of a `ja1f_popup` result onto a 320 x 200 screen: the ScaledBlit of one popup
/// frame (LoadPopups? 0x288DC). Used by validate/diff/loadpopup_diff.py and the host play.
///
/// # Safety
/// `frames`: a `ja1f_popup` output buffer of `frames_size` bytes; `screen`: 320 x 200 bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_popup_draw(
    frames: *const u8,
    frames_size: i32,
    index: i32,
    screen: *mut u8,
) -> i32 {
    let frame_bytes = 16 + (popup::W * popup::H) as usize;
    if frames.is_null() || screen.is_null() || frames_size < 4 || index < 0 {
        return E_ARG;
    }
    let (frames, frames_size) = (frames as usize, frames_size as usize);
    if frames_size > 64 << 20 {
        return E_ARG;
    }
    let buf = std::slice::from_raw_parts(frames as *const u8, frames_size);
    let n = i32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
    let p = 4 + index as usize * frame_bytes;
    if index >= n || p + frame_bytes > frames_size {
        return E_ARG;
    }
    let rd = |q: usize| i32::from_le_bytes([buf[q], buf[q + 1], buf[q + 2], buf[q + 3]]);
    let block = &buf[p + 16..p + frame_bytes];
    let fr = popup::Frame { x: rd(p), y: rd(p + 4), w: rd(p + 8), h: rd(p + 12), src: block.to_vec() };
    let scr = std::slice::from_raw_parts_mut(screen as *mut u8, (panel::PW * panel::PH) as usize);
    popup::blit(&fr, scr);
    0
}


/// C layout of the inventory screen drawing (inventory.md "Front-end interface: ja1f_draw_inventory").
#[repr(C)]
pub struct Ja1fInventory {
    pub panel: Ja1fPanel,
    pub tileset: i32,
    pub sector: u8,
    pub enemies: u8,
    pub blink: u8,
    pub sight: [u8; 8],
    pub small_panel: i32,
    pub time_w: i32,
    pub tiles: *const u8,
    pub ground: *const u8,
}


#[repr(C)]
pub struct Ja1fInventoryOut {
    pub armour: i32,
    pub load_result: i32,
    pub blink: u8,
    pub drawn: u8,
    pub item_rects: [u8; 56],
}


/// Draw the inventory screen of merc `v.panel.slot` (steps 1..14) into `panel` and `screen`.
///
/// # Safety
/// `v`: valid Ja1fInventory (faces 8 x 1024, soldiers 48 x 512, table0 256, tiles 3136 x 8, ground 200 x 12);
/// `panel`, `screen`: 320 x 200 bytes each (in/out); `out`: valid Ja1fInventoryOut.
#[no_mangle]
pub unsafe extern "C" fn ja1f_draw_inventory(
    iso_path: *const c_char,
    exe_path: *const c_char,
    v: *const Ja1fInventory,
    panel: *mut u8,
    screen: *mut u8,
    out: *mut Ja1fInventoryOut,
) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso_path), cstr(exe_path)) else { return E_ARG };
    if v.is_null() || panel.is_null() || screen.is_null() || out.is_null() {
        return E_ARG;
    }
    let (v, panel, screen, out) = (v as usize, panel as usize, screen as usize, out as usize);
    guard(move || {
        let v = &*(v as *const Ja1fInventory);
        let p = &v.panel;
        if !(0..=9).contains(&v.tileset)
            || p.slot > 7
            || p.faces.is_null()
            || p.soldiers.is_null()
            || p.table0.is_null()
            || v.tiles.is_null()
            || v.ground.is_null()
        {
            return E_ARG;
        }
        let (c, d, id) = match (common(iso), panel::panel_data(iso, exe), invdraw::inv_data(iso, exe)) {
            (Ok(c), Ok(d), Ok(id)) => (c, d, id),
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => return e,
        };
        let t = match tileset_data(iso, v.tileset as u8) {
            Ok(t) => t,
            Err(e) => return e,
        };
        let faces = std::slice::from_raw_parts(p.faces, 8 * 1024);
        let soldiers = std::slice::from_raw_parts_mut(p.soldiers, 48 * REC);
        let table0 = &mut *(p.table0 as *mut [u8; 256]);
        let buf = std::slice::from_raw_parts_mut(panel as *mut u8, (panel::PW * panel::PH) as usize);
        let scr = std::slice::from_raw_parts_mut(screen as *mut u8, (panel::PW * panel::PH) as usize);
        let env = invdraw::InvEnv {
            rec: p.slot as usize,
            selected: p.selected,
            combat: p.combat,
            opt: p.opt_onscreen,
            speaker: p.speaker,
            hover: p.hover,
            ap_warned: p.ap_warned,
            faces,
            tileset: &t,
            sector: v.sector,
            enemies: v.enemies,
            blink: v.blink,
            sight: v.sight,
            small_panel: v.small_panel,
            time_w: v.time_w,
            tiles: std::slice::from_raw_parts(v.tiles, 3136 * 8),
            ground: std::slice::from_raw_parts(v.ground, 200 * 12),
            lost: [0; 3],
        };
        let mut painter = panel::Painter { d: &d, buf, table0, table29: panel::table29(&c) };
        let r = invdraw::draw_inventory(&mut painter, &id, &env, soldiers, scr);
        let o = &mut *(out as *mut Ja1fInventoryOut);
        o.armour = r.armour;
        o.load_result = r.load_result;
        o.blink = r.blink;
        o.drawn = r.drawn;
        o.item_rects = r.item_rects;
        0
    })
}


/// C layout of the interface strips drawing (panel.md "Front-end interface", ja1f_draw_strips).
#[repr(C)]
pub struct Ja1fStrips {
    pub panel: Ja1fPanel,
    pub tileset: i32,
    pub top: u8,
    pub keep: u8,
    pub sector: u8,
    pub mercs: u8,
    pub enemies: u8,
    pub strip_flag: u8,
    pub turn_slot: u8,
    pub blink: u8,
    pub combat_seen: u8,
    pub small_panel: i32,
    pub time_w: i32,
    pub sel_in_play: u8,
}


#[repr(C)]
pub struct Ja1fStripsOut {
    pub load_result: i32,
    pub blink: u8,
    pub combat_seen: u8,
    pub mouse_x: i32,
}


/// "The interface strips" into `panel` and `screen` (320 x 200 each, in/out); soldiers in/out.
///
/// # Safety
/// mouselimit_diff: the driver position of a mouse at (x, y) under the limit that 0x682AC sets.
/// pointer::poll_shape for pointer_diff.
#[no_mangle]
pub extern "C" fn ja1f_poll_shape(cur: i32, buttons: u8) -> i32 {
    pointer::poll_shape(cur, buttons)
}


/// pointer::shape for mouseshape_diff: `out` = w, h, hot x, hot y; `pix` holds w x h bytes (room for 42 x 16). 0 = no such
/// shape (an item), 1 = done, < 0 = load fault.
///
/// # Safety
/// C strings; `out` holds 4 i32, `pix` 672 bytes.
#[no_mangle]
pub unsafe extern "C" fn ja1f_pointer_shape(iso: *const c_char, exe: *const c_char, s: i32, out: *mut i32, pix: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return -1 };
    let d = match panel::panel_data(iso, exe) {
        Ok(d) => d,
        Err(c) => return -c.abs().max(1),
    };
    let Some(sh) = pointer::shape(&d, s) else { return 0 };
    if sh.pix.len() > 672 {
        return -100;
    }
    for (i, v) in [sh.w, sh.h, sh.hx, sh.hy].into_iter().enumerate() {
        *out.add(i) = v;
    }
    std::ptr::copy_nonoverlapping(sh.pix.as_ptr(), pix, sh.pix.len());
    1
}


/// pointer::held_picture + pointer::held_item for mouseshape_diff: item type `item` at mouse (mx, my) over `buf` (64000 bytes).
///
/// # Safety
/// C strings; `types` holds `ntypes` bytes, `buf` 64000.
#[no_mangle]
pub unsafe extern "C" fn ja1f_pointer_held(iso: *const c_char, exe: *const c_char, types: *const u8, ntypes: usize, item: usize,
                                           mx: i32, my: i32, buf: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return -1 };
    let (c, d, inv) = match (common(iso), panel::panel_data(iso, exe), invdraw::inv_data(iso, exe)) {
        (Ok(c), Ok(d), Ok(i)) => (c, d, i),
        _ => return -1,
    };
    let pic = pointer::held_picture(std::slice::from_raw_parts(types, ntypes), item);
    let mut table0 = c.remap[0];
    let buf = std::slice::from_raw_parts_mut(buf, 64000);
    let mut p = panel::Painter { d: &d, buf, table0: &mut table0, table29: panel::table29(&c) };
    pointer::held_item(&mut p, &inv, pic, mx, my);
    pic as i32
}


/// pointer::turn_mouse for mouseshape_diff: `tape` = `n` rows of (op, x, y); op 0 = the player moves the mouse to (x, y); `out` gets
/// the x, y after each row.
///
/// # Safety
/// `tape` holds 3 n i32, `out` 2 n i32.
#[no_mangle]
pub unsafe extern "C" fn ja1f_turn_mouse(x: i32, y: i32, tape: *const i32, n: i32, out: *mut i32) {
    let (mut now, mut saved) = ((x, y), (0, 0));
    for i in 0..n as usize {
        let (op, a, b) = (*tape.add(3 * i), *tape.add(3 * i + 1), *tape.add(3 * i + 2));
        if op == 0 {
            now = (a, b);
        } else if let Some(p) = pointer::turn_mouse(op, a, b, now, &mut saved) {
            now = p;
        }
        *out.add(2 * i) = now.0;
        *out.add(2 * i + 1) = now.1;
    }
}


/// pointer::top_row_hidden for pointer_diff.
#[no_mangle]
pub extern "C" fn ja1f_top_row_hidden(y: i32, hot_y: i32, flag: u8) -> i32 {
    pointer::top_row_hidden(y, hot_y, flag) as i32
}


/// pointer::hide_mouse for pointer_diff.
#[no_mangle]
pub extern "C" fn ja1f_hide_mouse(off: u8, over_map: u8) -> i32 {
    pointer::hide_mouse(off != 0, over_map) as i32
}


/// pointer::mouse_redraw for pointer_diff.
#[no_mangle]
pub extern "C" fn ja1f_mouse_redraw(off: u8, over_map: u8, ready: u8) -> i32 {
    pointer::mouse_redraw(off != 0, over_map, ready != 0) as i32
}


#[no_mangle]
pub extern "C" fn ja1f_mouse_clamp(x0: i32, y0: i32, x1: i32, y1: i32, x: i32, y: i32) -> i64 {
    let (a, b) = mouselimit::clamp((x0, y0, x1, y1), x, y);
    ((a as i64) << 16) | (b as i64 & 0xFFFF)
}


/// invwrap_diff: invscreen::cursor_after; result flag | moved << 8 | x << 16 (the row is always 191).
#[no_mangle]
pub extern "C" fn ja1f_cursor_after(held: u8, drop: u8, mouse_x: i32, screen_ran: i32, picked: i32) -> i64 {
    let (f, m) = invscreen::cursor_after(held, drop, mouse_x, screen_ran != 0, picked != 0);
    f as i64 | (m.is_some() as i64) << 8 | (m.map_or(0, |p| p.0) as i64) << 16
}


/// invwrap_diff --fan 66: screen_drawn 0x92DCC while a pick-up's inventory screen runs (play::pick_screen_drawn with
/// fan fix F66 from the switch mask, #70 row 90).
#[no_mangle]
pub extern "C" fn ja1f_pick_screen_drawn(drawn: u8, from_pick: i32) -> i32 {
    crate::play::pick_screen_drawn(drawn, from_pick != 0, ja1logic::fanfix::on(66)) as i32
}


/// payday_diff: the mouse place of a morning host op (mouselimit::place_of_op); 0 = no move.
///
/// # Safety
/// `out` points to 2 writable i32.
#[no_mangle]
pub unsafe extern "C" fn ja1f_mouse_op_place(op: i32, out: *mut i32) -> i32 {
    match mouselimit::place_of_op(op) {
        Some((x, y)) => {
            *out = x;
            *out.add(1) = y;
            1
        }
        None => 0,
    }
}


/// payroll_diff, payday_diff, xp_diff: the limit that a host op of the morning sets. Returns 1 and fills `out`, or 0.
///
/// # Safety
/// `out` points to 4 writable i32.
#[no_mangle]
pub unsafe extern "C" fn ja1f_mouse_op_limit(op: i32, out: *mut i32) -> i32 {
    match mouselimit::of_op(op) {
        Some(l) => {
            *out = l.0;
            *out.add(1) = l.1;
            *out.add(2) = l.2;
            *out.add(3) = l.3;
            1
        }
        None => 0,
    }
}


/// guard_diff: one pass of the map loops' mouse limit rule (`MapLimit::step`) with the mouse in row `y`. `below` is the state
/// between passes. Returns 1 and fills `out` when the pass sets a limit, or 0.
///
/// # Safety
/// `below` points to one writable byte, `out` to 4 writable i32.
#[no_mangle]
pub unsafe extern "C" fn ja1f_map_limit_step(below: *mut u8, y: i32, out: *mut i32) -> i32 {
    let mut m = mouselimit::MapLimit { below: *below != 0 };
    let r = m.step(y);
    *below = m.below as u8;
    match r {
        Some(l) => {
            *out = l.0;
            *out.add(1) = l.1;
            *out.add(2) = l.2;
            *out.add(3) = l.3;
            1
        }
        None => 0,
    }
}


/// `v`: valid Ja1fStrips (faces 8 x 1024, soldiers 48 x 512, table0 256); `panel`, `screen`: 320 x 200 bytes each;
/// `out`: valid Ja1fStripsOut.
#[no_mangle]
pub unsafe extern "C" fn ja1f_draw_strips(
    iso_path: *const c_char,
    exe_path: *const c_char,
    v: *const Ja1fStrips,
    mouse_x_in: i32,
    panel: *mut u8,
    screen: *mut u8,
    out: *mut Ja1fStripsOut,
) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso_path), cstr(exe_path)) else { return E_ARG };
    if v.is_null() || panel.is_null() || screen.is_null() || out.is_null() {
        return E_ARG;
    }
    let (v, panel, screen, out) = (v as usize, panel as usize, screen as usize, out as usize);
    guard(move || {
        let v = &*(v as *const Ja1fStrips);
        let p = &v.panel;
        if !(0..=9).contains(&v.tileset) || p.faces.is_null() || p.soldiers.is_null() || p.table0.is_null() {
            return E_ARG;
        }
        let (c, d, id) = match (common(iso), panel::panel_data(iso, exe), invdraw::inv_data(iso, exe)) {
            (Ok(c), Ok(d), Ok(id)) => (c, d, id),
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => return e,
        };
        let t = match tileset_data(iso, v.tileset as u8) {
            Ok(t) => t,
            Err(e) => return e,
        };
        let faces = std::slice::from_raw_parts(p.faces, 8 * 1024);
        let soldiers = std::slice::from_raw_parts_mut(p.soldiers, 48 * REC);
        let table0 = &mut *(p.table0 as *mut [u8; 256]);
        let buf = std::slice::from_raw_parts_mut(panel as *mut u8, (panel::PW * panel::PH) as usize);
        let scr = std::slice::from_raw_parts_mut(screen as *mut u8, (panel::PW * panel::PH) as usize);
        let env = strips::StripsEnv {
            top: v.top,
            keep: v.keep,
            opt: p.opt_onscreen,
            combat: p.combat,
            sector: v.sector,
            mercs: v.mercs,
            enemies: v.enemies,
            strip_flag: v.strip_flag,
            selected: p.selected,
            turn_slot: v.turn_slot,
            sel_in_play: v.sel_in_play,
            small_panel: v.small_panel,
            time_w: v.time_w,
            speaker: p.speaker,
            hover: p.hover,
            ap_warned: p.ap_warned,
            faces,
            tileset: &t,
            switch_as_normal: false,
            shade_last: 0,
        };
        let (mut blink, mut seen) = (v.blink, v.combat_seen);
        let mut painter = panel::Painter { d: &d, buf, table0, table29: panel::table29(&c) };
        let r = strips::draw_strips(&mut painter, &id, &env, &mut blink, &mut seen, mouse_x_in, soldiers, scr);
        let o = &mut *(out as *mut Ja1fStripsOut);
        o.load_result = r.load_result;
        o.blink = blink;
        o.combat_seen = seen;
        o.mouse_x = r.mouse_x;
        0
    })
}


#[no_mangle]
pub unsafe extern "C" fn ja1f_prompt_mouse(sub: i32, x: i32, y: i32, stack: i32, dx: i32, dy: i32, out: *mut i32) -> i32 {
    // The mouse calls of YesNoPrompt? 0x28C84: out[2 n], out[2 n + 1] = the place of call n; returns the number.
    if out.is_null() {
        return E_ARG;
    }
    let mut n = 0;
    let moved = question::prompt_warp(sub != 0, (x, y));
    if let Some(at) = moved {
        *out = at.0;
        *out.add(1) = at.1;
        n = 1;
    }
    let after = moved.unwrap_or((x, y));
    if stack != 0 && question::prompt_back(after, (after.0 + dx, after.1 + dy)) {
        *out.add(2 * n) = x;
        *out.add(2 * n + 1) = y;
        n += 1;
    }
    n as i32
}


/// The mouse calls of ItemInfoBox 0x25D20 for iteminfo_diff: out[3 n .. 3 n + 2] = (0 save | 1 move | 2 back, x, y);
/// the mouse goes to the place `(dx, dy)` from its place after the move before the box ends. Returns the number of calls.
#[no_mangle]
pub unsafe extern "C" fn ja1f_item_mouse(opt_info: i32, m: i32, picture: i32, x: i32, y: i32, dx: i32, dy: i32,
                                          out: *mut i32) -> i32 {
    if out.is_null() {
        return E_ARG;
    }
    if picture != 0 || opt_info == 0 {
        return 0;
    }
    let mut n = 0;
    let mut put = |kind: i32, at: (i32, i32)| {
        *out.add(3 * n) = kind;
        *out.add(3 * n + 1) = at.0;
        *out.add(3 * n + 2) = at.1;
        n += 1;
    };
    if m != 0 {
        put(0, (x, y));
    }
    let moved = iteminfo::mouse_open(m != 0, (x, y));
    if let Some(at) = moved {
        put(1, at);
    }
    let after = moved.unwrap_or((x, y));
    if let Some(at) = iteminfo::mouse_close(m != 0, after, (after.0 + dx, after.1 + dy)) {
        put(2, at);
    }
    n as i32
}


/// cursor.md "Tile popups": the popup of tile `t` with `tiles` (3136 x 8 bytes), `ground` (200 x 12 bytes), `view`
/// (6 i32: view_x, view_y, view left, view top, view_w, view_h) and sector `sector` over the 320 x 200 `screen` with
/// the cursor's saved 16 x 14 block `save`: its screens into `out` (at most 20 x 64000 bytes). Returns the screen
/// count (0 = no popup) or an error code.
#[no_mangle]
pub unsafe extern "C" fn ja1f_tile_popup(iso: *const c_char, exe: *const c_char, tiles: *const u8, ground: *const u8, t: i32,
                                         view: *const i32, sector: i32, screen: *const u8, save: *const u8, out: *mut u8) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if tiles.is_null() || ground.is_null() || view.is_null() || screen.is_null() || save.is_null() || out.is_null() {
        return E_ARG;
    }
    let (tiles, ground, view, screen, save, out) = (tiles as usize, ground as usize, view as usize, screen as usize,
                                                    save as usize, out as usize);
    guard(move || {
        let tiles = std::slice::from_raw_parts(tiles as *const u8, 3136 * 8);
        let ground = std::slice::from_raw_parts(ground as *const u8, 2400);
        let v = std::slice::from_raw_parts(view as *const i32, 6);
        let scr = std::slice::from_raw_parts(screen as *const u8, 64000);
        let save = std::slice::from_raw_parts(save as *const u8, 224);
        let out = std::slice::from_raw_parts_mut(out as *mut u8, 20 * 64000);
        let inv = match invdraw::inv_data(iso, exe) {
            Ok(i) => i,
            Err(e) => return e,
        };
        let Some(p) = tilepopup::which(tiles, ground, &inv.item_types, t, (v[0], v[1], v[2], v[3], v[4], v[5]), sector) else {
            return 0;
        };
        match tilepopup::screens(iso, exe, &p, scr, save) {
            Ok((v, _)) => {
                for (n, f) in v.iter().take(20).enumerate() {
                    out[n * 64000..(n + 1) * 64000].copy_from_slice(f);
                }
                v.len() as i32
            }
            Err(e) => e,
        }
    })
}


/// The overview picture (panel.md "The overview picture") drawn into a given back buffer.
/// flags: bit 0 overview filter, bit 1 roofs on, bit 2 "show all".
///
/// # Safety
/// `iso_path`, `exe_path`: NUL-terminated paths; `tiles`: 3136 x 8 bytes; `items`: 200 x 12; `soldiers`: 48 x 512;
/// `fx`: 16 x 18; `bb`: 384 x 854 bytes, read and written. `cur`: the overview cursor (step 4) or null (no cursor);
/// `table0`: remap table 0 (256 bytes) or null (the game's table).
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn ja1f_overview(
    iso_path: *const c_char,
    exe_path: *const c_char,
    tileset: i32,
    tiles: *const u8,
    items: *const u8,
    soldiers: *const u8,
    fx: *const u8,
    sees_slot: i32,
    flags: i32,
    bb: *mut u8,
    cur: *const overview::OvCursor,
    table0: *const u8,
) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso_path), cstr(exe_path)) else { return E_ARG };
    if tiles.is_null() || items.is_null() || soldiers.is_null() || fx.is_null() || bb.is_null() || !(0..10).contains(&tileset) {
        return E_ARG;
    }
    let tiles = std::slice::from_raw_parts(tiles, 3136 * 8).to_vec();
    let items = std::slice::from_raw_parts(items, 200 * 12).to_vec();
    let soldiers = std::slice::from_raw_parts(soldiers, 48 * 512).to_vec();
    let fx = std::slice::from_raw_parts(fx, 16 * 18).to_vec();
    let cur = if cur.is_null() { None } else { Some(*cur) };
    let t0 = if table0.is_null() { None } else { Some(std::slice::from_raw_parts(table0, 256).to_vec()) };
    let n = (render::PITCH * render::HEIGHT) as usize;
    let bbp = bb as usize;
    guard(move || {
        let run = || -> Result<(), i32> {
            let (c, e, t) = (common(iso)?, exe_tables(exe)?, tileset_data(iso, tileset as u8)?);
            let (pd, fxs) = (panel::panel_data(iso, exe)?, fx_sheets(exe)?);
            let buf = std::slice::from_raw_parts_mut(bbp as *mut u8, n);
            let w = overview::OverviewIn { sector: 0, tiles: &tiles, items: &items, soldiers: &soldiers, fx: &fx,
                sees_slot: sees_slot as u8, filter: flags & 1 != 0, roofs: flags & 2 != 0, show_all: flags & 4 != 0 };
            overview::draw(buf, &t, &e, &c, &pd.sheet, &fxs, &w);
            if let Some(cur) = &cur {
                let mut tab = c.remap[0];
                if let Some(t0) = &t0 {
                    tab.copy_from_slice(t0);
                }
                overview::cursor(buf, &t, &pd.fonts[0], &mut tab, cur);
            }
            Ok(())
        };
        match run() { Ok(()) => 0, Err(e) => e }
    })
}


/// TacticalKeyHandler's screen-pixel to map-tile conversion (original 0x159CC).
#[no_mangle]
pub extern "C" fn ja1f_tactical_tile(c0: i32, r0: i32, vx: i32, vy: i32) -> i32 {
    viewmode::tactical_tile(c0, r0, vx, vy)
}


/// Test interface of CursorModeSet? 0x1C438: the mode setter 0x284F1B (a mode above 2 becomes 1), then
/// MoveCursorState 0x1C464 of soldier `slot`. Returns (mode << 8) | value after the call, or -1 on a bad argument.
///
/// MoveCursorState 0x1C464 with the mode byte as it stands (key handler 0x14112 sets 3 with no setter). For the test.
/// # Safety
/// `w` / `h` valid library world and host; `st` valid.
#[no_mangle]
pub unsafe extern "C" fn ja1f_cursor_move_state(
    w: *mut host::Ja1World,
    h: *const host::Ja1Host,
    st: *mut cursor::CursorState,
    slot: i32,
) -> i32 {
    if w.is_null() || h.is_null() || st.is_null() {
        return -1;
    }
    let (wp, hp, sp) = (w as usize, h as usize, st as usize);
    guard(move || {
        // SAFETY: the caller passes valid pointers.
        let s = &mut *(sp as *mut cursor::CursorState);
        cursor::move_cursor_state(s, wp as *mut host::Ja1World, hp as *const host::Ja1Host, slot as usize);
        ((s.mode as i32) << 8) | s.value as i32
    })
}


/// # Safety
/// `w` / `h` valid library world and host; `st` valid.
#[no_mangle]
pub unsafe extern "C" fn ja1f_cursor_mode_set(
    w: *mut host::Ja1World,
    h: *const host::Ja1Host,
    st: *mut cursor::CursorState,
    slot: i32,
    mode: i32,
) -> i32 {
    if w.is_null() || h.is_null() || st.is_null() {
        return -1;
    }
    let (wp, hp, sp) = (w as usize, h as usize, st as usize);
    guard(move || {
        // SAFETY: the caller passes valid pointers.
        let s = &mut *(sp as *mut cursor::CursorState);
        cursor::click_panel(s, wp as *mut host::Ja1World, hp as *const host::Ja1Host, slot, mode);
        ((s.mode as i32) << 8) | s.value as i32
    })
}


/// OverviewTileAtMouse 0x24488: the overview tile (0..3135) at screen point (x, y), 4 x 3 pixels per tile.
#[no_mangle]
pub extern "C" fn ja1f_overview_tile(x: i32, y: i32) -> i32 {
    viewmode::overview_tile(x, y)
}


/// The mouse on the merc slots over a tape (slotmouse_diff). `soldiers`: 8 records. `state` = [cont, hover, last, over,
/// selected, alt, where, view mode 0x92DDF, busy 0x92DCE]: where 0 = off the map, 1 = on the map, 2 = off the map with
/// g_redrawOff 2, 3 = 0x92DCC at 0 (`pass_runs`); written back. `tape`: n x [x, y, buttons]; entry 0 is the pass, the rest the open switch
/// view. `ans` = [on screen, use cost, AP enough, ground item]. `out`: calls x 8 ints. Answers the number of calls.
#[no_mangle]
pub unsafe extern "C" fn ja1f_slot_mouse(soldiers: *mut u8, state: *mut i32, tape: *const i32, n: i32, ans: *const i32,
                                         out: *mut i32, cap: i32) -> i32 {
    use slotmouse::{Act, Call, ContPlan, Mouse, SlotMouse};
    if soldiers.is_null() || state.is_null() || tape.is_null() || ans.is_null() || out.is_null() || n < 1 {
        return E_ARG;
    }
    let (so, st, ta, an, ou) = (soldiers as usize, state as usize, tape as usize, ans as usize, out as usize);
    guard(move || {
        let soldiers = std::slice::from_raw_parts_mut(so as *mut u8, 8 * soldier::REC);
        let st = std::slice::from_raw_parts_mut(st as *mut i32, 9);
        let tape = std::slice::from_raw_parts(ta as *const i32, 3 * n as usize);
        let an = std::slice::from_raw_parts(an as *const i32, 4);
        let out = std::slice::from_raw_parts_mut(ou as *mut i32, 8 * cap as usize);
        let (selected, alt) = (st[4] as u8, st[5]);
        let mut sm = SlotMouse { cont: st[0] as u8, hover: st[1] as u8, last: st[2] as u8, over: st[3] as u8 };
        let mut log: Vec<[i32; 8]> = Vec::new();
        let log_cell = std::cell::RefCell::new(&mut log);
        let flush = |calls: &mut Vec<Call>, log: &mut Vec<[i32; 8]>| {
            for c in calls.drain(..) {
                log.push(match c {
                    Call::Redraw(k) => [1, k as i32, 1, 0, 0, 0, 0, 0],
                    Call::Frame(a, b, c, d) => [2, a, b, c, d, 0, 0, 0],
                    Call::Copy(k) => [3, k as i32, 0, 0, 0, 0, 0, 0],
                    Call::ContText(x, y) => [4, x, y, 0, 0, 0, 0, 0],
                });
            }
        };
        let mouse = Mouse { x: tape[0], y: tape[1], buttons: tape[2] };
        let mut calls = Vec::new();
        if !slotmouse::pass_runs((st[6] != 3) as u8) {
            // The handler returned: no call and no byte changes.
        } else if st[6] == 1 {
            sm.on_map(SlotMouse::use_item_clears(st[7] as u8, st[8] as u8, selected), &mut calls);
        } else {
            let mut on_screen = |_: u8| an[0] != 0;
            let mut act = |sm: &mut SlotMouse, k: u8, a: Act, r: &mut [u8], calls: &mut Vec<Call>| {
                let mut log = log_cell.borrow_mut();
                flush(calls, &mut log);
                match a {
                    Act::Popup => {
                        log.push([10, k as i32, 0, 0, 0, 0, 0, 0]);
                        log.push([11, 1, 0, 0, 0, 0, 0, 0]);
                        log.push([13, 0, 0, 0, 0, 0, 0, 0]);
                        log.push([12, 0, 0, 0, 0, 0, 0, 0]);
                        log.push([13, 0, 0, 0, 0, 0, 0, 0]);
                    }
                    Act::Cont => {
                        sm.cont = slotmouse::NONE;
                        log.push([14, 0, 0, 0, 0, 0, 0, 0]);
                        match slotmouse::cont_plan(r) {
                            ContPlan::Walk { dest, sneak, b177, b196 } => {
                                log.push([17, k as i32, dest, 1, sneak as i32, b177 as i32, b196 as i32, 0]);
                            }
                            ContPlan::Use { here, tile, task } => {
                                log.push([15, k as i32, here, tile, an[3], task as i32, 0, 0]);
                                log.push([16, k as i32, an[1] & 0xFF, 0, 0, 0, 0, 0]);
                                if an[2] != 0 {
                                    log.push([18, k as i32, tile, slotmouse::click_item(task), 0, 0, 0, 0]);
                                }
                            }
                        }
                        log.push([13, 0, 0, 0, 0, 0, 0, 0]);
                    }
                    Act::Select => {
                        if slotmouse::cursor_back_first() {
                            log.push([28, 0, 0, 0, 0, 0, 0, 0]);
                        }
                        log.push([19, k as i32, alt, 1, 0, 0, 0, 0]);
                        log.push([13, 0, 0, 0, 0, 0, 0, 0]);
                    }
                    Act::Switch => {
                        let view = |r: &mut [u8], log: &mut Vec<[i32; 8]>| {
                            let open = slotmouse::view_step(r);
                            log.push([21, r[0x17F] as i32, open as i32, 0, 0, 0, 0, 0]);
                        };
                        log.push([11, 1, 0, 0, 0, 0, 0, 0]);
                        log.push([20, 0, 0, 0, 0, 0, 0, 0]);
                        view(r, &mut log);
                        log.push([22, 0, 0, 0, 0, 0, 0, 0]);
                        let l = slotmouse::switch_limit(k);
                        log.push([23, l.0, l.1, l.2, l.3, 0, 0, 0]);
                        for t in tape.chunks(3).skip(1) {
                            if t[2] & 1 != 0 {
                                if let Some(i) = panel::switch_at(k, t[0], t[1]) {
                                    let e = slotmouse::switch_press(r, k, selected, i);
                                    let (x, y) = panel::slot_origin(k);
                                    log.push([24, e as i32, x, y + 5 + 9 * i as i32, 0, 0, 0, 0]);
                                    log.push([25, 0, 0x2B11, 0x32, 1, 0, 0, 0]);
                                    log.push([3, k as i32, 0, 0, 0, 0, 0, 0]);
                                    log.push([13, 0, 0, 0, 0, 0, 0, 0]);
                                    log.push([25, 1, 0x2B11, 0x32, 1, 0, 0, 0]);
                                    if slotmouse::switch_reserves(i) {
                                        log.push([26, k as i32, 0, 0, 0, 0, 0, 0]);
                                    }
                                    log.push([1, k as i32, 1, 0, 0, 0, 0, 0]);
                                }
                            } else if t[2] & 2 != 0 {
                                log.push([22, 0, 0, 0, 0, 0, 0, 0]);
                                break;
                            }
                        }
                        view(r, &mut log);
                        log.push([23, 0, 0, 319, 199, 0, 0, 0]);
                        log.push([12, 0, 0, 0, 0, 0, 0, 0]);
                    }
                }
            };
            sm.pass(mouse, if st[6] == 2 { 2 } else { 1 }, soldiers, selected, &mut on_screen, &mut calls, &mut act);
        }
        let mut log = log_cell.borrow_mut();
        flush(&mut calls, &mut log);
        st[0] = sm.cont as i32;
        st[1] = sm.hover as i32;
        st[2] = sm.last as i32;
        st[3] = sm.over as i32;
        for (i, c) in log.iter().take(cap as usize).enumerate() {
            out[i * 8..i * 8 + 8].copy_from_slice(c);
        }
        log.len() as i32
    })
}


/// The top strip buttons as the port does them, for stripbuttons_diff: `last` = 0: 0x10398 (buttons up); else 0x10454 (shade
/// 0x13..=last). `table0` = remap table 0 (256), panel and screen = 64000 bytes. Returns 0 or an error.
#[no_mangle]
pub unsafe extern "C" fn ja1f_strip_buttons(iso: *const c_char, exe: *const c_char, table0: *mut u8, panel: *mut u8, screen: *mut u8, last: i32,
                                            show: i32, redraw_off: i32) -> i32 {
    let (Some(iso), Some(exe)) = (cstr(iso), cstr(exe)) else { return E_ARG };
    if table0.is_null() || panel.is_null() || screen.is_null() {
        return E_ARG;
    }
    let (ta, pa, sc) = (table0 as usize, panel as usize, screen as usize);
    guard(move || {
        let (c, d) = match (common(iso), panel::panel_data(iso, exe)) {
            (Ok(c), Ok(d)) => (c, d),
            (Err(e), _) | (_, Err(e)) => return e,
        };
        let table0 = &mut *(ta as *mut [u8; 256]);
        let buf = std::slice::from_raw_parts_mut(pa as *mut u8, 64000);
        let mut p = panel::Painter { d: &d, buf, table0, table29: panel::table29(&c) };
        if last == 0 {
            strips::buttons_up(&mut p);
        } else {
            strips::buttons_shade(&mut p, last);
        }
        let scr = std::slice::from_raw_parts_mut(sc as *mut u8, 64000);
        strips::buttons_copy(p.buf, scr, show != 0, redraw_off as u8);
        0
    })
}


/// cursorback_diff: CursorItemBack? 0x53660 on a bound world (screen_drawn, cursor_drop, held, soldiers, selected, strip_box).
/// Returns 1 when it acted.
///
/// # Safety
/// `w`: a world whose `held` and `soldiers` buffers are valid.
#[no_mangle]
pub unsafe extern "C" fn ja1f_cursor_back(w: *mut host::Ja1World) -> i32 {
    play::cursor_back_raw(w) as i32
}


/// ja1f_cursor_back with the host (port fix P22 puts the item on the ground when the merc has no empty place).
///
/// # Safety
/// As ja1f_cursor_back; `h` is null or a valid host.
#[no_mangle]
pub unsafe extern "C" fn ja1f_cursor_back_host(w: *mut host::Ja1World, h: *const host::Ja1Host) -> i32 {
    play::cursor_back_host(w, h) as i32
}


/// squadlost_diff: the last shaded button of the next tactical frame.
#[no_mangle]
pub extern "C" fn ja1f_frame_shade(combat: u8, view_hold: u8) -> i32 {
    strips::frame_shade(combat, view_hold)
}


/// keyhandler_diff: `tactkeys::route` for the key bytes `first`, `second` and the 15 gate values
/// (selected, combat, drawn, turn_shown, view_hold, paused, compress, held, level, save_anywhere, mode, quick_file,
/// in_play, hp, turn_moves). out: route number, its argument, back, clears marks, the debug level after a level key, the strip
/// reload (fan fix F67, under the fan_fixes mask).
///
/// # Safety
/// `gates` points to 15 i32, `out` to 6 i32.
#[no_mangle]
pub unsafe extern "C" fn ja1f_tactical_key(first: i32, second: i32, gates: *const i32, out: *mut i32) {
    use tactkeys::Route as R;
    let v = std::slice::from_raw_parts(gates, 15);
    let g = tactkeys::Gates {
        selected: v[0] as u8, combat: v[1] != 0, drawn: v[2] != 0, turn_shown: v[3] != 0, view_hold: v[4] != 0,
        paused: v[5] != 0, compress: v[6] != 0, held: v[7] != 0, level: v[8] as u8, save_anywhere: v[9] != 0,
        mode: v[10] as u8, quick_file: v[11] != 0, in_play: v[12] != 0, hp: v[13] as i8,
        turn_moves: v[14] != 0,
    };
    let r = tactkeys::route(first as u8, second as u8, &g);
    let (n, arg) = match r {
        R::None => (0, 0), R::EndPause => (1, 0), R::EndCompress => (2, 0), R::AskQuit => (3, 0), R::QuickSave => (4, 0),
        R::QuickRestore => (5, 0), R::Debug(c) => (6, c as i32), R::Merc(k) => (7, k as i32), R::SeesLine => (8, 0),
        R::Options => (9, 0), R::Arrow(s) => (10, s as i32), R::View(k) => (11, k as i32), R::ForceTurn => (12, 0),
        R::NextEnemy => (13, 0), R::Escape => (14, 0), R::NextMerc => (15, 0), R::Volume(c) => (16, c as i32),
        R::Abort => (17, 0), R::Compress => (18, 0), R::NoCompress => (19, 0), R::EndTurn => (20, 0),
        R::CursorBack => (21, 0), R::Inventory => (22, 0), R::SayAgain => (23, 0), R::Map => (24, 0), R::Pause => (25, 0),
        R::StatPopups => (26, 0), R::Traverse => (27, 0), R::Version => (28, 0), R::Swap => (29, 0), R::Popup => (30, 0),
    };
    debugkeys::set_level(g.level);
    if let R::Debug(c) = r {
        debugkeys::level_key(c);
    }
    let fan67 = ja1logic::fanfix::on(67);
    let o = std::slice::from_raw_parts_mut(out, 6);
    o[0] = n;
    o[1] = arg;
    o[2] = r.back_fan(fan67) as i32;
    o[3] = tactkeys::clears_marks(g.mode) as i32;
    o[4] = debugkeys::level() as i32;
    o[5] = r.strip_reload(fan67) as i32;
}

