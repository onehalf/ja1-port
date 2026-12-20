use std::time::Duration;

use sdl2::{event::Event, pixels::PixelFormatEnum};

use ja1front::mapui::BoxInput;
use ja1front::palette;

use crate::app::gfx::{
    any_input, canvas_takes, fade_show8, pointer_box, pointer_shape, pointer_visible,
    popup_pointer, warp_frame, Show, POINTER_BASE, POINTER_BOX, POINTER_FLIP, POINTER_MAP,
};
use crate::app::hosts::{confirm_win, WinInput};
use crate::app::keys::{
    box_change_redraws, guard_window_step, key_m_refused, slide_shape_ends, GuardWin,
};
use crate::app::modals::{micky_loop, question_box};
use crate::app::play_state::{GwKey, GwOpen, LoopFlow, PassFlags, PlayWin};
use crate::frame::{self, Frame};
use crate::{
    blit, desk_figures, desk_numbers_key, die, fail, guard_window_pic, play_frame, screen_pixel,
    write_png_wh, GW_QUIET, SH, SW,
};

pub(crate) fn play_map(st: &mut PlayWin<'_, '_>, pass: &mut PassFlags) -> LoopFlow {
    st.refresh_ptrs();
    if pass.start_day {
        // Section 9 step 4, Enter: the start checks, then the day start; op 303 waits for Y / N / Escape.
        // Section 9 step 4, Enter: the start checks, then the day start; op 303 asks in the question box
        // (panel.md "Question box"): pictures with no button / NO / OK pressed, per kind.
        let mut imgs = Vec::new();
        for kind in 0..1 {
            let (text, pic) = ja1front::dayloop::ask_question(kind);
            for pressed in [None, Some(0), Some(1)] {
                imgs.push(st.map.question_img(&st.e.world, text, pic, pressed).unwrap_or_else(|c| fail("map", c)));
            }
        }
        st.map.redraw(&st.e.world).unwrap_or_else(|c| fail("map", c));
        let mpal = st.map.pal;
        let cv = &mut st.canvas as *mut Frame;
        let tx = &mut st.tex as *mut sdl2::render::Texture<'_> as *mut sdl2::render::Texture<'static>;
        let ev = &mut st.events as *mut sdl2::EventPump;
        let map_img = st.map.img.clone();
        let (ai, ae) = (st.iso.to_string(), st.exe.to_string());
        let amouse = st.sdl.mouse();
        let ask = Box::new(move |v: [i32; 4]| -> u32 {
            let kind = v[0];
            let base = 0;
            // panel.md "The travel animation": kind 1 plays the wait row in the box, after yes the go row.
            // SAFETY: the window, texture and event pump outlive this call (it runs inside day_map_start
            // below, and nothing else uses them meanwhile).
            let (cv, tx, ev) = unsafe { (&mut *cv, &mut *tx, &mut *ev) };
            let yes = if kind == 1 {
                confirm_win(cv, tx, ev, &amouse, &mpal, &ai, &ae, ja1front::dayloop::ask_question(1).0,
                            ja1front::sanim::DAY_ARC, (v[1], v[2], None), Some(v[3]), &map_img, None)
            } else {
                question_box(cv, tx, ev, &imgs[base..base + 3], &mpal)
            };
            yes as u32
        });
        let (m, r) = st.play.day_map_start(&mut st.e.world, pass.start_button, ask);
        ja1front::elog!("start {} {}", m, r.map(|r| r.to_string()).unwrap_or("-".into()));
        st.map.set_msg(&st.e.world, m).unwrap_or_else(|c| fail("map", c));
        if r == Some(1) {
            // StrategicScreen 0x43E9E: the music volume, the 24 step fade of the map, the stop.
            ja1front::music::with(|m| m.set_volume(0, 1200));
            fade_show8(&mut st.canvas, &mut st.tex, &st.map.img, &mpal, 24, 256, 0, Show::Window);
            ja1front::music::with(|m| m.stop_theme());
            st.play.day_enter(&mut st.e.world, st.iso, st.exe).unwrap_or_else(|m| die(m));
            st.e.tileset = st.play.day.tileset;
            st.pal = palette(st.iso, st.e.tileset as i32).unwrap_or_else(|c| fail("palette", c));
            st.title = format!("ja1front: sector {} (cur_sector {})", st.e.world.cur_sector as i32 + 1, st.e.world.cur_sector);
            (st.c0, st.r0) = ja1front::enter::view_tile(&st.e.world);
            // Sector entry: the face buffers again (panel.md "The front-end's tactical screen").
            *st.screen = ja1front::screen::Screen::new(st.iso, st.exe, &mut st.e.world).unwrap_or_else(|c| fail("faces", c));
            // LoadTacticalSector? 0x2B21C (EAX 0): the new sector fades in over 24 steps, and FlushKeys 0x2B239 drops
            // what came meanwhile. A Quick Restore does neither. The timer starts only after the load (0x107F5).
            let idx = play_frame(st.iso, st.exe, st.e, st.screen, st.c0, st.r0, &mut st.play, false);
            ja1front::elog!("sector fade in");
            if canvas_takes(&st.canvas, st.wide_on, st.wide_pick) {
                st.fade_in_due = Some((24, 0, 256));
            } else {
                // canvas: fade (frame)
                fade_show8(&mut st.canvas, &mut st.tex, &idx, &st.pal, 24, 0, 256, Show::Canvas);
            }
            if st.events.poll_iter().fold(false, |q, ev| q || matches!(ev, Event::Quit { .. })) {
                return LoopFlow::Break;
            }
            ja1front::elog!("tactical ready day {} sector {}", st.e.world.day, st.e.world.cur_sector);
            st.map.open = false;
            st.map.day = false;
            st.drawn_left = false;
            st.ticks_done = ja1front::dostime::game_ticks(st.start.elapsed());
            return LoopFlow::Continue;
        }
    }
    // #103 guard window (Insert #15093 rule 0): ui_revamp on and a canvas >= 960 x 540 = the window over the
    // tactical canvas of the last frame (the game is paused under it); else the 1.13b guard screen.
    let gw_bg = if pass.open_map && !st.map.day && st.gwin_art.is_some() && st.desk_fonts.is_some() {
        frame::wide_canvas_rgb(&st.last_frame, &st.pal, st.canvas.window().size()).filter(|(wd, _)| ja1front::mapdesk::fits(wd.size()))
    } else {
        None
    };
    // #98 ui_revamp: the guard screen and the island map show 320 x 200 (the next tactical frame sets the canvas again).
    // Insert #15732 B20: the guard screen's fade out still shows the canvas; the source goes after it.
    let guard_opens = pass.open_map && !st.map.day
        && !key_m_refused(pass.open_map, st.map.day, ja1front::guardopen::key_m_opens(st.e.world.combat, st.e.world.update.screen_drawn));
    if pass.open_map && !guard_opens {
        frame::set_wide_src(None);
    }
    if key_m_refused(pass.open_map, st.map.day, ja1front::guardopen::key_m_opens(st.e.world.combat, st.e.world.update.screen_drawn)) {
        // TacticalKeyHandler 0x13E78: in the enemies' turn the screen is off and key M does nothing.
    } else if pass.open_map && !st.map.day {
        // strategic.md "The guard screen": tactical key M and the top strip's map button open it; the mouse
        // moves to the cell of cur_sector.
        for k in ja1front::guardopen::ENTER {
            st.play.guard_step(&mut st.e.world, k);
            if gw_bg.is_some() {
                // The window: the tactical view stays under it (no fade, the pointer stays).
                continue;
            }
            match guard_window_step(k) {
                GuardWin::HidePointer => pointer_visible(false),
                GuardWin::Fade(n, f, t) => {
                    let (c, r) = ja1front::enter::view_tile(&st.e.world);
                    let idx = play_frame(st.iso, st.exe, st.e, st.screen, c, r, &mut st.play, false);
                    // canvas: fade (frame)
                    fade_show8(&mut st.canvas, &mut st.tex, &idx, &st.pal, n, f, t, Show::Canvas);
                }
                GuardWin::Library => {}
            }
        }
        frame::set_wide_src(None);
        if st.map.guard_open(&mut st.e.world).unwrap_or_else(|c| fail("guard screen", c)) && gw_bg.is_some() {
            ja1front::elog!("guard screen open");
            let (wide, bg) = gw_bg.unwrap_or_else(|| unreachable!());
            let gw = GwOpen { live: ja1front::guardwin::Live::open((wide.l.w, wide.l.h), st.gwin_last_pos), wide, bg };
            ja1front::elog!("guardwin open at {} {} canvas {} {} scale {}", gw.live.pos.0, gw.live.pos.1, wide.l.w, wide.l.h, wide.s);
            st.map.set_desk(true).unwrap_or_else(|c| fail("map", c));
            // GuardAssignScreen? 0x4290C: the mouse moves to the cell of cur_sector (here in the window).
            if let Some(m) = st.map.warp.take() {
                let (wx, wy) = gw.window_px(st.canvas.window().size(), ja1front::guardwin::map_canvas(gw.live.pos, m));
                // Insert #15513 part 1: the ui_revamp window keeps the pointer where the hand put it.
                ja1front::elog!("warp drop guard_window to {} {}", wx, wy);
            }
            st.gwin = Some(gw);
            st.gwin_last = None;
            st.map.guard_pass(&mut st.e.world).unwrap_or_else(|c| fail("guard screen", c));
            pointer_visible(true);
            popup_pointer("guard screen");
        } else if st.map.guarding() {
            ja1front::elog!("guard screen open");
            if let Some((sx, sy)) = st.map.warp.take() {
                warp_frame(&st.sdl.mouse(), &st.canvas, sx, sy);
            }
            // GuardAssignScreen? 0x4290C: the mouse moves, then the screen fades in, then the first pass.
            let mpal = st.map.pal;
            fade_show8(&mut st.canvas, &mut st.tex, &st.map.img, &mpal, 24, 0, 256, Show::Window);
            ja1front::elog!("guard screen faded in");
            st.map.guard_pass(&mut st.e.world).unwrap_or_else(|c| fail("guard screen", c));
            pointer_visible(true);
            popup_pointer("guard screen");
        } else {
            pass.guard_leave = true;
        }
    } else if pass.open_map {
        let ms = frame::mouse_now();
        let at = screen_pixel(&st.canvas, ms.x(), ms.y());
        st.map.show(&mut st.e.world, at).unwrap_or_else(|c| fail("island map", c));
        if st.map.day {
            // Mod `micky`: the gun dealer comes first, once per morning (a game without his files never gets here).
            if ja1logic::micky::comes(st.e.world.day as i32) {
                let shop = ja1front::mickyui::Art::load(st.iso, st.exe).and_then(|a| Some((a, ja1front::mickyui::Shop::open(&st.e.world)?)));
                if let Some((art, mut shop)) = shop {
                    if !micky_loop(&mut st.canvas, &mut st.tex, &mut st.events, &mut st.map, &mut st.e.world, &art, &mut shop) {
                        return LoopFlow::Break;
                    }
                }
            }
            // Section 9: the last "... seems to have disappeared!" of the strategic screen opening.
            if let Some(t) = st.play.day.gone_text.take() {
                st.map.set_text(&st.e.world, t).unwrap_or_else(|c| fail("island map", c));
            }
        }
    }
    // Op 344 cursor_to_soldier: a pick-up put the item on the cursor; the merc's inventory screen opens.
    if st.play.host.pick_inv.is_some() {
        pass.open_inv = true;
    }
    if pass.open_inv {
        // Section 8 "Inventory screen": the game stops while it is open (its op 228 Lock, panel.md "Other users of
        // Lock"); the time meanwhile runs as locked ticks when it closes (fan fix F65: as round_lock2 ticks).
        // #98 Insert #15658 plan D part 1 (B9, B12): with ui_revamp the inventory screen is a retail screen in the
        // floating window (Insert #15518), as the island map: not a 320 x 200 frame on the tactical canvas (it lay
        // under the band at some map scrolls; its mouse limit was the canvas's). The next tactical frame sets
        // the canvas again. The mouse pixel is taken after the switch (floating window pixels).
        frame::set_wide_src(None);
        frame::clear_wide();
        let ms = frame::mouse_now();
        let mouse = screen_pixel(&st.canvas, ms.x(), ms.y());
        let mut input = WinInput { sdl_mouse: st.sdl.mouse(), canvas: &mut st.canvas, tex: &mut st.tex, events: &mut st.events, pal: &st.pal, buttons: 0, release: 0, mouse,
                                   arrow: None, audio: st.audio.as_ref(), clock: None };
        ja1front::elog!("inv screen open");
        let r = st.play.inventory(&mut st.e.world, st.iso, st.exe, st.e.tileset, &st.screen.faces, &mut st.screen.table0, &mut input);
        ja1front::elog!("inv screen closed");
        // Back on the map: the tile cursor (pointer hidden) or the pointer, as the mouse stands.
        pointer_visible(ja1front::pointer::tactical_pointer_shows(st.play.mouse.is_some(), st.e.world.held[0], st.play.host.mouse_hold, st.e.world.combat));
        if r == Some(1) {
            return LoopFlow::Break;
        }
        st.inputs.clear();
        let now = ja1front::dostime::game_ticks(st.start.elapsed());
        // 1.13b: the time after the first message box in the screen is plain time (play.rs inv_ticks).
        let open_from = st.play.host.inv_box_end.take().map_or(now, |t| ja1front::dostime::game_ticks(t.saturating_duration_since(st.start)).max(st.ticks_done).min(now));
        st.play.inv_ticks(&mut st.e.world, open_from.saturating_sub(st.ticks_done), now - open_from);
        st.ticks_done = now;
    }
    let mut gw_closed = false;
    if let Some(mut g) = st.map.guard_take_closing() {
        if let Some(gw) = st.gwin.take() {
            // Rule 10: the window goes; its place stays.
            st.gwin_last_pos = Some(gw.live.pos);
            gw_closed = true;
            st.map.set_desk(false).unwrap_or_else(|c| fail("map", c));
            ja1front::elog!("guardwin closed at {} {}", gw.live.pos.0, gw.live.pos.1);
        } else {
            // GuardAssignScreen? 0x431E5: the pointer goes, then the screen fades out.
            pointer_visible(false);
            let mpal = st.map.pal;
            fade_show8(&mut st.canvas, &mut st.tex, &st.map.img, &mpal, 24, 256, 0, Show::Window);
            ja1front::elog!("guard screen faded out");
        }
        let sent: i32 = g.moves_n.iter().map(|&n| n as i32).sum();
        st.play.guard_close(&mut st.e.world, &mut g);
        // The limit of the last guard pass stays (1.13b, #2 row 70); with port fix P25 it is the full screen.
        frame::set_limit(st.map.limit);
        ja1front::elog!("guard screen closed: {} guards sent, {} here", sent, g.here);
        // #103 guard window click parity: the world's sector table and the screen state after Close (FNV-1a).
        let fnv = |h: u64, b: &[u8]| b.iter().fold(h, |h, &v| (h ^ v as u64).wrapping_mul(0x100000001b3));
        let moves_n: Vec<u8> = g.moves_n.iter().map(|&v| v as u8).collect();
        let h = fnv(fnv(fnv(0xcbf29ce484222325, &st.e.world.sector_state), &g.moves), &moves_n);
        ja1front::elog!("guard screen state {:016x} here {} moving {} all {} day log {}", h, g.here, g.moving, g.all, ja1front::daylog::get().lines.len());
        ja1front::elog!("guard screen limit {:?}", st.map.limit);
        pass.guard_leave = true;
        st.inputs.clear();
        st.ticks_done = ja1front::dostime::game_ticks(st.start.elapsed());
    }
    if pass.guard_leave {
        for k in ja1front::guardopen::LEAVE {
            st.play.guard_step(&mut st.e.world, k);
            if let (ja1front::guardopen::Step::Fade(n, f, t), false) = (k, gw_closed) {
                if canvas_takes(&st.canvas, st.wide_on, st.wide_pick) {
                    st.fade_in_due = Some((n, f, t));
                } else {
                    let (c, r) = ja1front::enter::view_tile(&st.e.world);
                    let idx = play_frame(st.iso, st.exe, st.e, st.screen, c, r, &mut st.play, false);
                    // canvas: fade (frame)
                    fade_show8(&mut st.canvas, &mut st.tex, &idx, &st.pal, n, f, t, Show::Canvas);
                }
                ja1front::elog!("guard screen fade in");
            }
        }
        // GuardScreenFromTactical 0x1331B: the timer flag 0x92DE1 stays on through this fade, so its time is not game time.
        st.ticks_done = ja1front::dostime::game_ticks(st.start.elapsed());
        st.after_guard = true;
        pointer_visible(ja1front::pointer::tactical_pointer_shows(st.play.mouse.is_some(), st.e.world.held[0], st.play.host.mouse_hold, st.e.world.combat));
    }
    if !st.map.open {
        st.desk = None;
        st.desk_mode_back = None;
        st.desk_release = None;
    }
    if st.map.open {
        // The flips and the assignment slide-in (MapUi::anim_pointer): no pointer during a flip (PlayFlipAnim's
        // callers hide it), shape 201 through the slide-in, shape 0 again at its end (0x47BD2, 0x47CE4).
        let ap = st.map.anim_pointer();
        if POINTER_FLIP.with(|f| f.replace(ap == Some(-1))) != (ap == Some(-1)) {
            ja1front::elog!("pointer flip {}", (ap == Some(-1)) as u8);
        }
        if ap == Some(201) {
            pointer_shape(201);
        } else if slide_shape_ends(POINTER_BASE.with(|b| b.get()), st.map.assign_open()) {
            pointer_shape(0);
        }
        // #20 D: the assignment screen draws a held item with its hand at the mouse; the system arrow is off then.
        let over = st.map.pointer_off_over_map();
        if POINTER_MAP.with(|f| f.replace(over)) != over {
            ja1front::elog!("pointer map {}", over as u8);
        }
        pointer_visible(ja1front::pointer::map_pointer_shows(st.map.item_pointer(&st.e.world), ap, over));
        // The island map: the game stops; the time that passes meanwhile does not count.
        st.inputs.clear();
        st.ticks_done = ja1front::dostime::game_ticks(st.start.elapsed());
        st.map.box_input(BoxInput::Time).unwrap_or_else(|c| fail("message box", c));
        // ShowMessage? 0x27B98 on the map, as in the tactical box below.
        let map_box = st.map.box_shown();
        if !map_box && POINTER_BOX.with(|v| v.get()) {
            st.play.cursor.tile = 0xC41;
        }
        // The held item on the assignment screen is the pointer too: it leaves the picture with the box's start
        // and comes back at its end.
        if box_change_redraws(map_box, POINTER_BOX.with(|v| v.get()), st.e.world.held[0]) {
            st.map.redraw(&st.e.world).unwrap_or_else(|c| fail("map", c));
        }
        pointer_box(map_box);
        let ms = frame::mouse_now();
        if st.map.sound_hold_over(any_input(false, ms.left(), ms.right())) {
            // The screen's loop reads the mouse again: the hover of the place where the mouse is now.
            let at = match st.gwin.as_ref() {
                Some(gw) => ja1front::guardwin::map_mouse(ja1front::guardwin::hit(gw.live.pos, gw.canvas_px(st.canvas.window().size(), ms.x(), ms.y()))),
                None => screen_pixel(&st.canvas, ms.x(), ms.y()),
            };
            st.map.track(&mut st.e.world, at).unwrap_or_else(|c| fail("map mouse", c));
        }
        st.map.guard_pass(&mut st.e.world).unwrap_or_else(|c| fail("guard screen", c));
        st.map.after_hold(&mut st.e.world).unwrap_or_else(|c| fail("map mouse", c));
        if st.map.cycle(ja1front::dostime::now_ms()) {
            ja1front::dlog!("map water cycle");
        }
        if let Ok(png) = std::env::var("JA1_MAP_PNG") {
            write_png_wh(&png, &st.map.img, &st.map.pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", png, m)));
        }
        if st.map.day {
            // Section 9 step 0: the rating word of the day before.
            let rating = st.play.day.rating.map(|r| format!(" | rating {}", ja1front::dayloop::rating_word(r)));
            st.canvas.window_mut().set_title(&format!("{} | Day {}{}", st.title, st.e.world.day, rating.unwrap_or_default())).ok();
        }
        if st.map.anim.is_empty() {
            st.map.anim_step(&st.e.world).unwrap_or_else(|c| fail("map", c));
        }
        // The wage question ends by a key or by the last frame step: the mouse comes back (0x67E30).
        if let Some((sx, sy)) = st.map.warp.take() {
            warp_frame(&st.sdl.mouse(), &st.canvas, sx, sy);
        }
        // #103 map desk: the plain day map (no assignment or guard screen over it) on a canvas >= 960 x 540.
        let win = st.canvas.window().size();
        let desk_s = ja1front::uirevamp::scale(win, st.wide_pick).filter(|&s| ja1front::mapdesk::fits(ja1front::uirevamp::canvas(win, s)))
            .filter(|_| st.wide_on && st.map.day && !st.map.assign_open() && st.map.guard_state().is_none() && st.desk_fonts.is_some());
        // Rule 13: on the desk a message box shows on the status line (no popup on the map).
        st.map.set_desk(desk_s.is_some() || st.gwin.is_some()).unwrap_or_else(|c| fail("map", c));
        if desk_s.is_some() {
            let d = st.desk.get_or_insert_with(|| {
                ja1front::elog!("desk open");
                ja1front::mapdesk::Desk::open(st.e.world.cur_sector, st.e.world.team_on_duty)
            });
            if d.follow(st.e.world.cur_sector) {
                ja1front::elog!("desk tool {}", ja1front::mapdesk::TOOLS[d.tool]);
            }
            if let Some(m0) = st.desk_mode_back.filter(|_| st.desk_release.is_none() && !st.map.map_held() && !st.map.box_shown()) {
                // Rule 6: the - / + map click ended: the map mode goes back (SELECT keeps the mode it had).
                st.desk_mode_back = None;
                if m0 != st.map.mode() {
                    st.map.set_mode(m0);
                    st.map.redraw(&st.e.world).unwrap_or_else(|c| fail("map", c));
                }
            }
            if let Some(m) = d.map_mode().filter(|&m| m != st.map.mode() && st.desk_mode_back.is_none()) {
                st.map.set_mode(m);
                st.map.redraw(&st.e.world).unwrap_or_else(|c| fail("map", c));
            }
        }
        if let (Some(s), Some(d), Some(fonts)) = (desk_s, st.desk, st.desk_fonts.as_ref().map(|d| &d.fonts)) {
            let cv = ja1front::uirevamp::canvas(win, s);
            let cv = (cv.0 as i32, cv.1 as i32);
            let key = (st.map.shown().to_vec(), d.tool, d.selected.filter(|_| !st.map.wage_busy()), cv, desk_numbers_key(&st.e.world), st.map.wage_pressed(),
                       st.map.status_text().map(str::to_string));
            if st.desk_last.as_ref() != Some(&key) {
                let sector = d.selected.or((st.e.world.cur_sector < 60).then_some(st.e.world.cur_sector as i32)).map(|s| s + 1);
                let mut pic = ja1front::mapdesk::compose(st.map.shown(), &st.map.pal, fonts, d.tool, sector, ja1front::office::team_size(&st.e.world));
                desk_figures(&mut pic, &st.map.pal, fonts, &st.e.world, st.map.wage_pressed(), sector.map(|s| s - 1));
                if let Some(s0) = sector.map(|s| s - 1) {
                    ja1front::mapdesk::draw_sector_picture(&mut pic, &st.map.pal, st.iso, st.exe, s0, &st.e.world.sector_state, st.e.world.cur_sector,
                                                           &st.e.world.ground_items, st.map.plain_map());
                }
                match st.map.faces(&st.e.world) {
                    Ok(f) => ja1front::mapdesk::draw_squad(&mut pic, &st.map.pal, fonts, st.iso, st.exe, &st.e.world.soldiers,
                                                           ja1front::office::team_size(&st.e.world), st.e.world.tileset, &f),
                    Err(c) => ja1front::elog!("desk squad faces error {}", c),
                }
                ja1front::elog!("desk wage {} lit {}", i32::from_le_bytes(st.e.world.accounts[0x54..0x58].try_into().unwrap_or([0; 4])), st.map.wage_pressed() as u8);
                if let Some(sel) = d.selected.filter(|_| !st.map.wage_busy()) {
                    ja1front::mapdesk::mark_sector(&mut pic, &st.map.pal, sel);
                }
                let (mut pic, at) = ja1front::mapdesk::on_ground(&pic, &st.map.pal, cv.0, cv.1);
                if let Some(t) = st.map.status_text() {
                    ja1front::mapdesk::draw_status(&mut pic, cv.0.max(ja1front::mapdesk::SCREEN.0), cv.1.max(ja1front::mapdesk::SCREEN.1), at,
                                                   &st.map.pal, fonts, t);
                    ja1front::elog!("desk status {}", t);
                }
                let want_sz = (cv.0 as u32, cv.1 as u32);
                if (st.desk_tex.query().width, st.desk_tex.query().height) != want_sz {
                    match st.tc.create_texture_streaming(PixelFormatEnum::RGB24, want_sz.0, want_sz.1) {
                        Ok(t) => {
                            st.desk_tex = t;
                            frame::sdl_ok("desk texture");
                        }
                        Err(e) => frame::sdl_err("desk texture", &e),
                    }
                }
                if (st.desk_tex.query().width, st.desk_tex.query().height) == want_sz {
                    blit(&mut st.desk_tex, &pic, &st.map.pal, want_sz.0, want_sz.1);
                    st.desk_last = Some(key);
                }
            }
            if (st.desk_tex.query().width, st.desk_tex.query().height) == (cv.0 as u32, cv.1 as u32) {
                st.canvas.draw_desk(&st.desk_tex, s, cv);
            }
        } else if let (Some(gw), Some(fonts), Some(art)) = (st.gwin.as_ref(), st.desk_fonts.as_ref().map(|d| &d.fonts), st.gwin_art.as_ref()) {
            // #103 guard window: the window picture over the tactical canvas of the open.
            st.desk_last = None;
            let cv = gw.cv();
            let g = st.map.guard_state();
            let s0 = ja1front::guardwin::shown_sector(gw.live.mode, gw.live.lock, g.map_or(-1, |g| g.hover), st.e.world.cur_sector);
            // Rule 6: the retail message on the status line (GUARDS mode); rule 7: none in SECTOR mode.
            let status = if gw.live.mode == ja1front::guardwin::Mode::Guards { st.map.status_text().unwrap_or("").to_string() } else { String::new() };
            let key: GwKey = (st.map.shown().to_vec(), st.map.pal.to_vec(), gw.live, s0, status.clone(), g.cloned());
            if st.gwin_last.as_ref() != Some(&key) {
                if st.gwin_last.as_ref().is_none_or(|k| (k.2.mode, k.2.lock, k.3, &k.4) != (gw.live.mode, gw.live.lock, s0, &status)) {
                    ja1front::elog!("guardwin show {:?} sector {} lock {} status {:?}", gw.live.mode, s0.map_or(0, |s| s + 1),
                              gw.live.lock.map_or(0, |s| s + 1), status);
                }
                let pic = GW_QUIET.with(|q| { q.set(true); let p = guard_window_pic(st.iso, st.exe, fonts, art, st.map.shown(), st.map.plain_map(), &st.map.pal, g, &st.e.world,
                                                                              gw.live.mode, s0, gw.live.lock, &status, &mut st.gwin_ov); q.set(false); p });
                let rgb = ja1front::guardwin::over_rgb(&gw.bg, cv, &pic, &st.map.pal, gw.live.pos);
                let want_sz = (cv.0 as u32, cv.1 as u32);
                if (st.desk_tex.query().width, st.desk_tex.query().height) != want_sz {
                    match st.tc.create_texture_streaming(PixelFormatEnum::RGB24, want_sz.0, want_sz.1) {
                        Ok(t) => {
                            st.desk_tex = t;
                            frame::sdl_ok("desk texture");
                        }
                        Err(e) => frame::sdl_err("desk texture", &e),
                    }
                }
                if (st.desk_tex.query().width, st.desk_tex.query().height) == want_sz {
                    match st.desk_tex.update(None, &rgb, 3 * cv.0 as usize) {
                        Ok(()) => {
                            frame::sdl_ok("desk texture update");
                            st.gwin_last = Some(key);
                        }
                        Err(e) => frame::sdl_err("desk texture update", &e),
                    }
                }
            }
            if (st.desk_tex.query().width, st.desk_tex.query().height) == (cv.0 as u32, cv.1 as u32) {
                st.canvas.draw_desk(&st.desk_tex, gw.wide.s, cv);
            }
        } else {
            st.desk_last = None;
            blit(&mut st.tex, st.map.shown(), &st.map.pal, SW, SH);
            st.canvas.draw(&st.tex);
        }
        st.canvas.present();
        if st.map.anim.is_empty() {
            ja1front::dostime::pause(Duration::from_millis(20));
        } else {
            // strategic.md "The finance page": one picture step = 60 ms on the game clock; a slide step 1 ms.
            ja1front::dostime::sleep(st.map.anim_ms.front().copied().unwrap_or(60));
            st.map.tick();
        }
        return LoopFlow::Continue;
    }
    LoopFlow::Next
}
