use std::time::Duration;

use sdl2::{event::Event, mouse::MouseButton};

use ja1front::dostime::Instant;
use ja1front::palette;
use ja1front::play::Input;
use ja1front::screen::{spot_px, Spot};
use ja1front::uirevamp::GamePx;

use crate::app::balloons::{
    anim_popups_show, door_films_show, guide_balloon, show_balloons, window_slides,
};
use crate::app::gfx::{
    battlebox_on, blit_canvas, box_wait, cut_rect, feed_audio, game_px, msgbox_on, pointer_box,
    pointer_hold_end, pointer_hold_start, pointer_left, pointer_top, pointer_visible,
    prompt_mouse, warp_frame, window_wait_ms, CanvasCard, Outside, SwStep, WindowWaitKey,
    LAST_KEY,
};
use crate::app::hosts::WinEod;
use crate::app::keys::{face_waits, press_stops_the_game, turn_sight_aid};
use crate::app::play_state::{LoopFlow, PassFlags, PlayWin};
use crate::frame;
use crate::{
    die, fail, held_gone, map_tile, play_frame, popup_screens, popup_wide, screen_pixel, vw_now,
    wide_marks, SH, SW,
};

pub(crate) fn play_step(st: &mut PlayWin<'_, '_>, pass: &mut PassFlags) -> LoopFlow {
    st.refresh_ptrs();
    // panel.md "The switch view": 3 frames of 20 ms open it; the close runs the frames backwards, then the
    // slot again, the time passed runs as locked ticks (clock switch 1).
    if let Some(sw) = st.switch_ui.as_mut() {
        let ms = sw.t.elapsed().as_millis();
        let k = sw.k as usize * ja1front::soldier::REC + 0x17F;
        match sw.step {
            SwStep::Open => match ja1front::panel::slot_view_frame(1, ms) {
                Some(f) => pass.switch_anim = Some(f as usize),
                None => {
                    st.e.world.soldiers[k] = 1;
                    sw.step = SwStep::Up;
                }
            },
            SwStep::Close => match ja1front::panel::slot_view_frame(0, ms) {
                Some(f) => {
                    st.e.world.soldiers[k] = 0;
                    pass.switch_anim = Some(f as usize);
                }
                None => {
                    st.switch_ui = None;
                    let now = ja1front::dostime::game_ticks(st.start.elapsed());
                    st.play.locked_ticks(&mut st.e.world, true, now.saturating_sub(st.ticks_done), false);
                    st.ticks_done = now;
                }
            },
            _ => {}
        }
    }
    // cursor.md "Drag to an edge": one poll of the loop of AllMoveTraverse? 0x1CFEC per main loop, buttons as levels.
    if st.play.drag.is_none() {
        st.drag_drawn = None;
    }
    if st.play.drag.is_some() {
        // SAFETY: SDL is up; null pointers ask for the buttons only.
        let state = unsafe { frame::get_mouse_state(std::ptr::null_mut(), std::ptr::null_mut()) };
        let buttons = (state & 1) as u8 | if state & 4 != 0 { 2 } else { 0 };
        // Plan D part 4 (a): the drag reads the view sum place (a map point outside the 1.13b view too).
        let (mx, my) = st.play.mouse_sum(&st.e.world);
        let lines0 = st.play.day.lines.len();
        st.play.cursor = st.screen.cursor;
        let go = st.play.drag_step(&mut st.e.world, mx, my, buttons);
        st.screen.cursor = st.play.cursor;
        for l in st.play.day.lines[lines0..].iter().filter(|l| l.starts_with("allmove")) {
            ja1front::elog!("{}", l);
        }
        st.inputs.extend(go);
    }
    if st.shown_selected != st.e.world.selected {
        st.shown_selected = st.e.world.selected;
        ja1front::elog!("selected {}", st.shown_selected);
    }
    if st.shown_view != st.e.world.opt_onscreen {
        st.shown_view = st.e.world.opt_onscreen;
        ja1front::elog!("view mode {}", st.shown_view);
    }
    // A button press draws its face in one pass, then only the timer runs.
    let face_waits = face_waits(st.screen.pressed.is_some(), st.strip_face_shown);
    // "shown" = a frame with the face went out (set at canvas.present below): a pass that skips its frame (no
    // tick due) must not count, or the face never shows (35_window "key hold141,6" flake, 2026-11-27).
    if st.screen.pressed.is_none() {
        st.strip_face_shown = false;
    }
    if (st.map_press || st.strip_wait != 0 || face_waits) && st.inputs.is_empty() && st.held.is_none() && st.stat_keys.is_none() && st.switch_ui.is_none() {
        // WaitLeftUp: only the timer runs, the picture stays, and keys wait for the release.
        let now = ja1front::dostime::game_ticks(st.start.elapsed());
        st.play.cursor = st.screen.cursor;
        st.play.drag_ticks(&mut st.e.world, now.saturating_sub(st.ticks_done));
        st.screen.cursor = st.play.cursor;
        st.ticks_done = now;
        ja1front::dostime::pause(Duration::from_millis(10));
        return LoopFlow::Continue;
    }
    if st.play.drag.is_some() && st.held.is_none() && st.stat_keys.is_none() && st.switch_ui.is_none() {
        // The game stays in the loop: only the timer runs. Keys and other mouse events wait.
        st.inputs.clear();
        let now = ja1front::dostime::game_ticks(st.start.elapsed());
        st.play.cursor = st.screen.cursor;
        st.play.drag_ticks(&mut st.e.world, now.saturating_sub(st.ticks_done));
        st.screen.cursor = st.play.cursor;
        st.ticks_done = now;
        ja1front::dostime::pause(Duration::from_millis(10));
        // The loop redraws only when the arrow changes; a timer step (the walk marker's end, a blink) shows after it.
        let shown = st.play.drag.and_then(|d| d.loop_.shown);
        if st.drag_drawn == Some(shown) {
            return LoopFlow::Continue;
        }
        st.drag_drawn = Some(shown);
    } else if press_stops_the_game(st.held.is_some(), st.stat_keys.is_some(), st.switch_ui.is_some()) {
        // The game stops (no turns, no animation, no other input) until the button is up; the time that
        // passes meanwhile runs as locked ticks at the release.
        st.inputs.clear();
        ja1front::dostime::pause(Duration::from_millis(10));
    } else if st.play.left {
        // Play stops; the window stays until Escape (the view can still move).
        st.inputs.clear();
        if st.drawn_left {
            ja1front::dostime::pause(Duration::from_millis(20));
            return LoopFlow::Continue;
        }
        st.drawn_left = true;
    } else {
        // Game time: one tick per 10 ms of real time; a pass with no tick due waits for the next one.
        let due = ja1front::dostime::game_ticks(st.start.elapsed());
        if due <= st.ticks_done {
            let next = Duration::from_millis((st.ticks_done + 1) * 10);
            if let Some(wait) = next.checked_sub(st.start.elapsed()) {
                ja1front::dostime::pause(wait.min(Duration::from_millis(10)));
            }
            return LoopFlow::Continue;
        }
        // At most 10 ticks per pass; the rest run in the next passes.
        let n = due.saturating_sub(st.ticks_done).min(10);
        if std::mem::take(&mut st.after_guard) {
            ja1front::elog!("ticks after guard screen {}", n);
        }
        if let Some(eod) = st.play.host.eod.as_mut() {
            // SAFETY: the sink's pointers stay valid during this pass; the pass is the only user meanwhile.
            eod.sink = Some(Box::new({
                WinEod {
                    canvas: &mut st.canvas,
                    tex: &mut st.tex as *mut sdl2::render::Texture<'_> as *mut sdl2::render::Texture<'static>,
                    events: &mut st.events,
                    last: Instant::now(),
                    audio: st.audio.as_ref().map_or(std::ptr::null(), |q| q as *const _),
                    clock: None,
                    keys: Default::default(),
                }
            }));
        }
        // The pass's hover step works on the screen's cursor state (the drawing uses it after the pass).
        st.play.cursor = st.screen.cursor;
        let view0 = (st.e.world.view_x, st.e.world.view_y, st.e.world.opt_onscreen);
        {
            // TacticalKeyHandler reads the keyboard flags at each pass.
            use sdl2::keyboard::Mod as M;
            let ms = st.sdl.keyboard().mod_state();
            st.play.shift_alt = (ms.intersects(M::LSHIFTMOD | M::RSHIFTMOD) || ja1front::uirevamp::sneak_shift(st.play.cursor.mode),
                              ms.intersects(M::LALTMOD | M::RALTMOD));
            let (cm, am) = (ms.intersects(M::LCTRLMOD | M::RCTRLMOD), st.play.shift_alt.1);
            let old = st.play.cursor.mode;
            st.play.key_flags = st.play.shift_alt.0 as u16 | (cm as u16) << 2 | (am as u16) << 3;
            // Port option (2026-11-25): a released pointer outside the focused window keeps the edge scroll.
            st.play.edge_out = None;
            let win = st.canvas.window();
            st.play.edge_band = None;
            if !st.play.mouse_out {
                let (m, (ww, wh)) = (frame::mouse_now(), win.size());
                st.play.edge_band = frame::edge_band_pixel(ww, wh, m.x(), m.y());
            }
            let focus = win.window_flags() & sdl2::sys::SDL_WindowFlags::SDL_WINDOW_INPUT_FOCUS as u32 != 0;
            if st.play.mouse_out && focus && !frame::dos_captured() {
                let (mut gx, mut gy) = (0, 0);
                unsafe { sdl2::sys::SDL_GetGlobalMouseState(&mut gx, &mut gy) };
                let ((wx, wy), (ww, wh)) = (win.position(), win.size());
                if let Some((x, y)) = ja1front::dosmouse::outside_edge((wx, wy, ww, wh), (gx, gy)) {
                    // Insert #15706 part 1 (B1 rest): with the mod the window edge point is in the canvas edge band,
                    // so it gives the band's edge pixel over the strip, the slot row and the hand box too (their own
                    // pixel there is clamped inside 1..318 x 1..198, which is no screen edge).
                    st.play.edge_out = Some(frame::edge_band_pixel(ww, wh, x, y).unwrap_or_else(|| screen_pixel(&st.canvas, x, y)));
                }
            }
            // #98 ui_revamp rule 7: the arrow steps of a held middle button (a lost release ends the hold).
            if st.mid_hold.is_some() && (st.map.open || !frame::mouse_now().middle()) {
                st.mid_hold = None;
            }
            if let Some(h) = st.mid_hold.as_mut() {
                for k in h.arrows((st.e.world.view_x / ja1front::uirevamp::TILE_W, st.e.world.view_y / ja1front::uirevamp::TILE_H)) {
                    ja1front::dlog!("wide middle arrow {:#x}", k);
                    st.inputs.push(Input::Arrow(k));
                }
            }
            let lines0 = st.play.day.lines.len();
            st.play.pass(&mut st.e.world, &st.inputs, n as u32);
            // The right hold lines of the pass (window tests: the posture confirm, Insert #14188).
            for l in st.play.day.lines.get(lines0..).unwrap_or(&[]).iter().filter(|l| l.starts_with("hold ")) {
                ja1front::elog!("{}", l);
            }
            // The ticks of the balloons that waited inside the pass (balloon_win).
            st.play.host.balloon_shown = false;
            let (drag, held) = ja1front::balloon::owed_after_pass(std::mem::take(&mut st.play.host.balloon_owed), &mut st.ticks_done);
            if let Some(drag) = drag {
                st.play.drag_ticks_ui(&mut st.e.world, drag);
            }
            if let Some(held) = held {
                st.play.locked_ticks_ui(&mut st.e.world, held);
                // The view that the library's world held at the end of the pass, after the balloon's wait.
                ja1front::elog!("pass end view {} {}", st.e.world.view_x, st.e.world.view_y);
            }
            if st.play.cursor.mode != old {
                ja1front::elog!("cursor mode {} value {:#x}", st.play.cursor.mode, st.play.cursor.value);
            }
        }
        st.screen.cursor = st.play.cursor;
        // Op 206 pal_cycle (Pal Cycling): the water and fire colours of the tactical palette move.
        for (f, l) in st.play.host.pal_rot.drain(..) {
            ja1front::eod::rotate(&mut st.pal, f, l);
        }
        // Op 99 focus or a view mode moved the view (world_load.md section 8 "Focus", panel.md "View modes"):
        // the window follows.
        if (st.e.world.view_x, st.e.world.view_y, st.e.world.opt_onscreen) != view0 {
            (st.c0, st.r0) = ja1front::enter::view_tile(&st.e.world);
            let edge_px = st.play.mouse_px.frame().is_some_and(|(mx, my)| mx < 1 || mx > 318 || my < 1 || my > 198);
            let at_edge = st.play.edge_out.is_some() || st.play.edge_band.is_some() || (!st.play.mouse_out && edge_px);
            if at_edge || st.inputs.iter().any(|i| matches!(i, Input::Arrow(_))) {
                ja1front::elog!("window scroll x {} y {}", st.e.world.view_x, st.e.world.view_y);
            }
        }
        // End of a turn (0x121D8): the pointer is off and the mouse does not count until the next turn (op 157).
        let hold_now = st.play.host.mouse_hold && st.e.world.combat != 0;
        if hold_now {
            pointer_visible(false);
            // Check aid (window_turn_win): when the file JA1_ENEMY_TURN_WIN exists, the sector row has no enemies. Play has no
            // sure route to a death in the enemies' turn; the same write in the original gave the proof on #45.
            if std::env::var_os("JA1_ENEMY_TURN_WIN").is_some_and(|f| std::path::Path::new(&f).exists()) {
                let row = st.e.world.cur_sector as usize * 9 + 1;
                st.e.world.sector_state[row] = 0;
            }
        }
        // A combat end in the enemies' turn (0x10A01) has no MouseRestorePos2?: the next MousePoll? reads the place of the
        // mouse driver, and a move in that turn counts (live on #45, fight59).
        let hold_over = st.play.host.mouse_hold && st.e.world.combat == 0;
        if hold_over {
            st.play.host.mouse_hold = false;
            let ms = frame::mouse_now();
            st.play.mouse_px = game_px(&st.canvas, ms.x(), ms.y());
            ja1front::elog!("mouse after combat {} {}", st.play.mouse_px.frame_or_out().0, st.play.mouse_px.frame_or_out().1);
        }
        if st.tile_log && st.tile_seen != Some(st.play.cursor.tile) {
            st.tile_seen = Some(st.play.cursor.tile);
            ja1front::elog!("cursor tile {}", st.play.cursor.tile);
        }
        // The first MousePoll? after 0x92DCC comes back reads the driver's place, unless a mouse move of the game comes first.
        let reads = ja1front::slotmouse::pass_runs(st.e.world.update.screen_drawn);
        if reads != st.mouse_reads {
            st.mouse_reads = reads;
            if reads && st.play.mouse_warp.is_none() {
                let ms = frame::mouse_now();
                st.play.mouse_px = game_px(&st.canvas, ms.x(), ms.y());
            }
            // Check aid (window_balloon_press): a sighting at the start of the mercs' turn. The same write in the
            // original gave the proof on #31 comment 11937 (build/probe/live_turns3.py).
            if turn_sight_aid(reads, std::env::var_os("JA1_TURN_SIGHT").is_some()) {
                st.play.host.sight = ja1front::sighting::Sight { slot: st.e.world.selected, how: 0, near: 0x40 };
                ja1front::elog!("turn sight {}", st.e.world.selected);
            }
            ja1front::elog!("mouse reads {} at {} {}", reads as u8, st.play.mouse_px.frame_or_out().0, st.play.mouse_px.frame_or_out().1);
        }
        let mut warp = st.play.mouse_warp.take().map(GamePx::from);
        // the maintainer 12-04: the place of a 1.13b pointer jump that the port leaves out (see cursor::jump_left_out).
        let mut left_out: Option<GamePx> = None;
        if let Some(GamePx::Frame(x, y)) = warp {
            if !warp_frame(&st.sdl.mouse(), &st.canvas, x, y) && frame::wide().is_some() {
                // Insert #15513 part 1: the warp is dropped, so the game reads the real place of the pointer.
                let ms = frame::mouse_now();
                st.play.mouse_px = game_px(&st.canvas, ms.x(), ms.y());
                warp = Some(st.play.mouse_px);
                left_out = Some(GamePx::Frame(x, y));
            }
        }
        // Insert #15791: P19 op 157 moves nothing; the step of the warp below runs at the pointer's place (mouse_px:
        // a pass that turns the mouse reads on took the real place above). Only a cursor tile that is up can go stale.
        let refresh = std::mem::take(&mut st.play.mouse_refresh) && warp.is_none() && st.play.mouse.is_some();
        if refresh {
            ja1front::elog!("turn refresh {} {}", st.play.mouse_px.frame_or_out().0, st.play.mouse_px.frame_or_out().1);
            // 1.13b op 157 sends the pointer to the saved place.
            left_out = Some(ja1front::pointer::mouse_saved().into());
        }
        if let Some(g) = warp.or(refresh.then_some(st.play.mouse_px)).or(hold_over.then_some(st.play.mouse_px)) {
            let (vw, vh) = vw_now(&st.e.world);
            let tile_at = |p: GamePx| match spot_px(&st.e.world.soldiers, p, vw, vh, st.e.world.opt_onscreen) {
                Spot::View(vx, vy) => Some(map_tile(&st.e.world, st.c0, st.r0, vx, vy)),
                _ => None,
            };
            let now = tile_at(g);
            // the maintainer 12-04 (after Insert #15791): the AP box and the path stayed through the opponents' turn when
            // the jump of key D (ui_revamp drops it; the pointer hold of op 147 starts in the same pass) or of
            // op 157 (P19) was left out.
            if let Some(j) = left_out {
                if ja1front::cursor::jump_left_out(&mut st.screen.cursor, tile_at(j), now) {
                    st.play.cursor = st.screen.cursor;
                    ja1front::elog!("jump left out: cursor box off");
                }
            }
            if !hold_now {
                // The place of the mouse after its return decides the pointer; SDL sends no move when it did not change.
                st.play.set_mouse(now);
                pointer_visible(ja1front::pointer::tactical_pointer_shows(st.play.mouse.is_some(), st.e.world.held[0], st.play.host.mouse_hold, st.e.world.combat));
            }
        }
        if let Some(eod) = st.play.host.eod.as_mut() {
            eod.sink = None;
        }
        st.inputs.clear();
        st.ticks_done += n;
        // Check aid (window_held_slide): when the file JA1_SLIDE_TEST exists, one slide of the view. The walk that brings the
        // slide with an item on the cursor and the mouse off the map depends on the frame timing of an interrupt.
        // A `slide T` input line (#15423 part 3) is the same aid with tile T at a fixed frame.
        let aid = frame::take_slide_test().map(Some).or_else(|| {
            std::env::var_os("JA1_SLIDE_TEST").filter(|f| std::path::Path::new(f).exists()).map(|f| {
                let tile = std::fs::read_to_string(&f).ok().and_then(|t| t.trim().parse::<i32>().ok());
                let _ = std::fs::remove_file(&f);
                tile
            })
        });
        if let Some(tile) = aid {
            // A tile number in the file (Plan D part 4 B15, window_ui_revamp_slide): SlideViewToTile? on that tile
            // (the path of a focus and the enemy interrupt).
            if let Some(t) = tile {
                let w = &mut st.e.world;
                let (to, sl) = ja1front::focus::slide_view((w.view_x, w.view_y, w.view_w, w.view_h), w.opt_onscreen as i32, t);
                (w.view_x, w.view_y) = to;
                if let Some(sl) = sl {
                    ja1front::pointer::mouse_save(ja1front::pointer::game_place());
                    ja1front::focus::push_slide(sl);
                }
                ja1front::elog!("slide test tile {} slides {}", t, ja1front::focus::slide_count());
            } else {
                let to = (st.e.world.view_x, st.e.world.view_y);
                let steps = (to.0 / 16).min(25);
                ja1front::focus::push_slide(ja1front::focus::Slide { from: (to.0 - 16 * steps, to.1), target: to, steps: steps as u32, tile: -1 });
            }
        }
        // first after the ripple timer ran out), each step drawn; the timer runs meanwhile (no frames).
        // A slide of a balloon's view move plays after the balloon (show_balloons).
        for sl in st.play.host.reactions.iter().filter_map(|r| r.undo.as_ref().and_then(|u| u.slide)) {
            ja1front::focus::hold_slide(&sl);
        }
        if !window_slides(st.iso, st.exe, st.e, st.screen, &mut st.play, &mut st.canvas, &mut st.tex, &mut st.events, &st.pal, &mut st.ticks_done) {
            return LoopFlow::Break;
        }
        // JA1_SPEED_LOG=1: `speed MS SLOT TILE` when the selected merc's tile changes (validate/smoke_play.py
        // window_speed times the walk with it).
        if st.speed_log {
            let k = (st.e.world.selected as usize).min(47);
            let t = ja1front::play::soldier_tile(&st.e.world, k);
            if st.last_tile != Some((k, t)) {
                ja1front::elog!("speed {} {} {}", st.start.elapsed().as_millis(), k, t);
                st.last_tile = Some((k, t));
            }
            // `speed clock MS MINUTES COMPRESS` when the day clock moves (validate/gate_speed.py times a day
            // with Time compression: one turn of 5 minutes per 200 ms).
            if st.last_clock != Some(st.e.world.clock.minutes) {
                ja1front::elog!("speed clock {} {} {}", st.start.elapsed().as_millis(), st.e.world.clock.minutes, st.e.world.update.time_compress);
                st.last_clock = Some(st.e.world.clock.minutes);
            }
            // `speed hover_ap MS TILE AP`: the AP number of the path marks shows MS after the mouse came to the
            // tile (#29 H: the original at cycles=max ~40 ms).
            let ct = st.screen.cursor.tile;
            if st.hover_seen.0 != ct {
                st.hover_seen = (ct, st.start.elapsed().as_millis(), false);
            }
            if st.screen.cursor.ap != 0 && !st.hover_seen.2 {
                ja1front::elog!("speed hover_ap {} {} {}", st.start.elapsed().as_millis() - st.hover_seen.1, ct, st.screen.cursor.ap);
                st.hover_seen.2 = true;
            }
            // `speed ap_blink MS PHASE FG` when the drawn AP number's blink phase changes (#29 H: a cost above
            // the merc's AP flashes, fg 1 / 0xFF every 200 ms, cursor.md "Cursor sprite").
            if st.screen.cursor.ap != 0 && st.last_blink != Some(st.screen.cursor.blink_phase) {
                ja1front::elog!("speed ap_blink {} {} {}", st.start.elapsed().as_millis(), st.screen.cursor.blink_phase, st.screen.cursor.ap_fg);
                st.last_blink = Some(st.screen.cursor.blink_phase);
            }
        }
        // #14168 after-pass shows: a show that the original makes inside the pass must not wait here when the same
        // pass also shows a merc balloon inside the pass (balloon_win): the order would flip. Door films (op 210,
        // film_win) and the op 71 popups (popup_win) show inside the pass now. The others stay here:
        // - battle_show: the leave cleanup's show; no merc balloon comes in that pass (the sector is over).
        // - msg_box / msg_more: the status line box. Not checked against a balloon of the same pass (todo).
        // - debug_pages and the tile popups: input of this pass (a key, a right click); no move runs with them.
        // - wipes (ops 164 / 165): turn start step 14 e; the turn-start barks come before it in the original too.
        // strategic.md "The battle show": the boxes, sounds and waits of the pass in order; a key or a click ends
        // the rest of the show (the battle is already decided). No game time passes meanwhile.
        let show = std::mem::take(&mut st.play.host.battle_show);
        if !show.is_empty() {
            // At the end of a sector (the Leave path faded the screen out first) the palette stays black: only
            // the sounds and the waits of the show come through.
            // Fan fix F28: the leave path's fade waits for the show (fade_held): the show is lit, then it fades.
            let held = st.play.host.fade_held.take();
            let dark = st.play.left && st.held.is_none();
            let black = [0u8; 768];
            let show_pal = if dark { &black } else { &st.pal };
            ja1front::elog!("window battle {} steps{}", show.len(), if dark { " dark" } else { "" });
            let base = play_frame(st.iso, st.exe, st.e, st.screen, st.c0, st.r0, &mut st.play, false);
            let mut shown_box = base.clone();
            'show: for ev in show {
                let ms = match ev {
                    ja1front::play::BattleEv::Sound(n) => {
                        st.play.host.sound.battle(&n);
                        0
                    }
                    ja1front::play::BattleEv::Stop => {
                        st.play.host.sound.speech_stop();
                        0
                    }
                    ja1front::play::BattleEv::WaitSound => 0,
                    ja1front::play::BattleEv::ClearKey => {
                        LAST_KEY.with(|v| v.set(0));
                        0
                    }
                    ja1front::play::BattleEv::Wait(ms) => ms as u64,
                    ja1front::play::BattleEv::Box(s, en, g, t, k) => {
                        shown_box = base.clone();
                        battlebox_on(st.iso, st.exe, st.e.tileset, s, (en, g, t), k, &mut shown_box);
                        0
                    }
                };
                blit_canvas(&mut st.tex, &shown_box, show_pal, SW, SH);
                st.canvas.draw(&st.tex);
                st.canvas.present();
                // Only Escape skips the rest of the show; another key or a click ends this wait alone (WaitMs?).
                if ms > 0 {
                    let mut mixed = 0u128;
                    let sound = &mut st.play.host.sound;
                    match window_wait_ms(&mut st.events, ms, |now| {
                        let due = now / 10;
                        if due > mixed {
                            sound.pass((due - mixed) as u32);
                            mixed = due;
                            feed_audio(st.audio.as_ref(), sound);
                        }
                    }) {
                        None => return LoopFlow::Break,
                        Some(true) => {
                            st.play.host.sound.speech_stop();
                            ja1front::elog!("show escape");
                            break 'show;
                        }
                        Some(false) => ja1front::elog!("show wait end {} ms", ms),
                    }
                }
            }
            ja1front::elog!("window battle end");
            frame::remove_wide_card(ja1front::uirevamp::SurfaceId::Battle);
            if let (Some((n, from, to)), Some(f)) = (held, st.play.host.fade_win.as_mut()) {
                st.last_frame.clone_from(&shown_box);
                f(n, from, to);
            }
            let now = ja1front::dostime::game_ticks(st.start.elapsed());
            st.play.locked_ticks(&mut st.e.world, false, now.saturating_sub(st.ticks_done), false);
            st.ticks_done = now;
        }
        // panel.md "Faces": a loud death plays the 10 frames of the death morph in the merc's strip face, 10 ms
        // apart (the game waits meanwhile), before the "is dead!" box.
        // MercDies? 0x3A4A4: each loud death plays its morph, then its own "is dead!" box (MsgMercText 0x3A65C),
        // before the next death; then any other box of the batch.
        loop {
            let dead = if st.play.host.morph.is_empty() { None } else { Some(st.play.host.morph.remove(0)) };
            let had_death = dead.is_some();
            if let Some((k, text)) = dead {
                // MercDies? 0x3A519 .. 0x3A666: HideMouse? before the frames, MouseRedraw? after the "is dead!" text.
                let hold = pointer_hold_start(st.screen.cursor.over_map);
                held_gone(&mut st.play, &st.e.world, ja1front::pointer::held_gone(st.screen.cursor.over_map));
                // Insert #14823 B: the death sound (op 186) goes on through the frames: mixed by wall time.
                let (m0, mut mixed) = (Instant::now(), 0u128);
                let morph = ja1front::screen::Screen::morph(st.iso, st.exe, &st.e.world, k as usize).unwrap_or_else(|c| fail("death morph", c));
                for i in 0..10 {
                    st.screen.morph_frame(&morph, k as usize, i).unwrap_or_else(|c| fail("death morph", c));
                    let idx = play_frame(st.iso, st.exe, st.e, st.screen, st.c0, st.r0, &mut st.play, false);
                    // canvas: frame (death morph)
                    blit_canvas(&mut st.tex, &idx, &st.pal, SW, SH);
                    st.canvas.draw(&st.tex);
                    st.canvas.present();
                    ja1front::elog!("window morph {} {}", k, i);
                    // The first frame's CopySlotToScreen 0x33204 ends in MouseRedraw? 0x67398: off the map the pointer and a
                    // held item are back for the frames (live, #31). The redraw after the "is dead!" text finds them on.
                    if i == 0 {
                        pointer_hold_end(hold, st.screen.cursor.over_map, st.e.world.update.screen_drawn != 0, ja1front::pointer::held_is_pointer(st.e.world.held[0]));
                        held_gone(&mut st.play, &st.e.world, false);
                    }
                    ja1front::dostime::pause(Duration::from_millis(10));
                    let due = m0.elapsed().as_millis() / 10;
                    if due > mixed {
                        st.play.host.sound.pass((due - mixed) as u32);
                        mixed = due;
                        feed_audio(st.audio.as_ref(), &mut st.play.host.sound);
                    }
                }
                ja1front::elog!("window death mix {} ms", mixed * 10);
                let now = ja1front::dostime::game_ticks(st.start.elapsed());
                st.play.locked_ticks(&mut st.e.world, false, now.saturating_sub(st.ticks_done), true);
                st.ticks_done = now;
                if let Some(t) = text {
                    st.play.host.msg_box = Some((t, 800));
                }
            } else if st.play.host.msg_box.is_none() && !st.play.host.msg_more.is_empty() {
                st.play.host.msg_box = Some((st.play.host.msg_more.remove(0), 25000));
            }
            if let Some((text, ms)) = st.play.host.msg_take() {
                ja1front::elog!("window msgbox {} {}", ms, text);
                pointer_top(false);
                pointer_left(false);
                pointer_box(true);
                // panel.md "Tactical messages": the box over the screen as it is now; no game time passes while
                // it shows, and the key or click that closes it does nothing else.
                // A held item is the pointer (panel.md "Clicks on the bottom strip"), so it goes with it (0x27BBE).
                let held_was = std::mem::replace(&mut st.play.held_off, true);
                let mut idx = play_frame(st.iso, st.exe, st.e, st.screen, st.c0, st.r0, &mut st.play, false);
                st.play.held_off = held_was;
                let bytes = ja1front::msgbox::game_bytes(&text);
                msgbox_on(st.iso, st.exe, st.e.tileset, &bytes, &mut idx);
                // After the Leave path's fade out (a battle's result at the end of the day) the box does not show.
                let black = [0u8; 768];
                blit_canvas(&mut st.tex, &idx, if st.play.left { &black } else { &st.pal }, SW, SH);
                st.canvas.draw(&st.tex);
                st.canvas.present();
                let shown = Instant::now();
                let mut mixed = 0u128;
                let closed = {
                    let sound = &mut st.play.host.sound;
                    let aq = st.audio.as_ref();
                    box_wait(&mut st.events, ms as u64, &shown, &mut |now| {
                        let due = now / 10;
                        if due > mixed {
                            sound.pass((due - mixed) as u32);
                            mixed = due;
                            feed_audio(aq, sound);
                        }
                    })
                };
                if closed {
                    return LoopFlow::Break;
                }
                ja1front::elog!("window msgbox end {}", ms);
                frame::remove_wide_card(ja1front::uirevamp::SurfaceId::Message);
                ja1front::elog!("window box mix {} ms", mixed * 10);
                pointer_box(false);
                // ShowMessage? 0x27CCF: the cursor tile 0x229D2C goes to 0xC41 at the end of the box.
                st.play.cursor.tile = 0xC41;
                ja1front::elog!("msgbox tile {}", st.play.cursor.tile);
                if st.speed_log {
                    ja1front::elog!("speed msgbox {} ms {}", shown.elapsed().as_millis(), ms);
                }
                // panel.md "Other users of Lock": the box Locked the game while it showed.
                let now = ja1front::dostime::game_ticks(st.start.elapsed());
                st.play.locked_ticks(&mut st.e.world, false, now.saturating_sub(st.ticks_done), true);
                st.ticks_done = now;
            }
            if !had_death {
                break;
            }
        }
        // cursor.md "Debug keys (level 4)": the four debug pages (Ctrl+P, Shift+left click), each over the screen
        // as it is now (pages 1 and 2: the map view, also in the overview); a key or a click shows the next one
        // and does nothing else. The game does not run meanwhile.
        if let Some(k) = st.play.host.debug_pages.take() {
            ja1front::elog!("window pages {}", k);
            for page in ja1front::debugpage::pages_of(&st.e.world, k) {
                let mode = st.e.world.opt_onscreen;
                if page.map_view && mode == 0 {
                    st.e.world.opt_onscreen = 1;
                }
                let mut idx = play_frame(st.iso, st.exe, st.e, st.screen, st.c0, st.r0, &mut st.play, false);
                st.e.world.opt_onscreen = mode;
                // Plan D part 2 (#98 Insert #15658): on the ui_revamp canvas the page text is a clear card centred
                // on the canvas (no text at the 1.13b frame place).
                let card = ja1front::debugpage::card(st.iso, st.exe, &page).unwrap_or_else(|c| fail("debug page", c));
                match card.and_then(|(r, px)| CanvasCard::centred("debug", r, Outside::Off).map(|cc| (cc, px))) {
                    Some((cc, px)) => frame::add_wide_clear_card(Some(ja1front::uirevamp::SurfaceId::Debug), cc.at, px),
                    None => ja1front::debugpage::draw_on(st.iso, st.exe, &page, &mut idx).unwrap_or_else(|c| fail("debug page", c)),
                }
                blit_canvas(&mut st.tex, &idx, &st.pal, SW, SH);
                st.canvas.draw(&st.tex);
                st.canvas.present();
                let mut any = WindowWaitKey::new();
                'page: loop {
                    for ev in st.events.poll_iter() {
                        if let Event::Quit { .. } = ev {
                            return LoopFlow::Break;
                        }
                        if any.event(&ev) {
                            break 'page;
                        }
                    }
                    ja1front::dostime::pause(Duration::from_millis(10));
                }
            }
            ja1front::elog!("window pages end");
            frame::remove_wide_card(ja1front::uirevamp::SurfaceId::Debug);
            st.ticks_done = ja1front::dostime::game_ticks(st.start.elapsed());
        }
        // panel.md "Say it again (key L)": the last quote's text in the text-only merc-face box until a key or a
        // click; no voice, no game time.
        if std::mem::take(&mut st.play.again) {
            let base = play_frame(st.iso, st.exe, st.e, st.screen, st.c0, st.r0, &mut st.play, false);
            let shown = ja1front::balloon::say_again(st.iso, st.exe, &st.e.world, "PANEL_P.PCC", &base).unwrap_or_else(|c| fail("say again", c));
            ja1front::elog!("window again {:?}", st.e.world.last_quote);
            if let Some((mut img, _)) = shown {
                prompt_mouse(&st.canvas, &st.events, ja1front::ctlpanel::subtitles(&st.e.world));
                // Plan D part 2 (#98 Insert #15658): on the ui_revamp canvas the face box is a card centred on the
                // canvas; the 1.13b frame keeps the screen under it.
                let qb = ja1front::question::BOX;
                if let Some(cc) = CanvasCard::centred("again", qb, Outside::Off) {
                    let px = cut_rect(&mut img, &base, qb);
                    frame::add_wide_card(Some(ja1front::uirevamp::SurfaceId::Question), cc.at, px);
                }
                blit_canvas(&mut st.tex, &img, &st.pal, SW, SH);
                st.canvas.draw(&st.tex);
                st.canvas.present();
                'again: loop {
                    for ev in st.events.poll_iter() {
                        match ev {
                            Event::KeyDown { .. } | Event::MouseButtonDown { .. } => break 'again,
                            Event::Quit { .. } => return LoopFlow::Break,
                            _ => {}
                        }
                    }
                    ja1front::dostime::pause(Duration::from_millis(10));
                }
                ja1front::elog!("window again end");
                frame::remove_wide_card(ja1front::uirevamp::SurfaceId::Question);
            }
            st.ticks_done = ja1front::dostime::game_ticks(st.start.elapsed());
        }
        // cursor.md "Tile popups": the popup's screens, 20 ms each; at the end wait the right click waits for the
        // right button up, the key Z for a key or a click. The game does not run meanwhile.
        if let Some((t, key)) = st.play.popup.take() {
            if let Some(p) = ja1front::play::popup_of(&st.e.world, t) {
                ja1front::elog!("window popup {} {:?}", t, p);
                let (v, wait) = popup_screens(st.iso, st.exe, st.e, st.screen, st.c0, st.r0, &mut st.play, &p);
                let wide = {
                    let over = st.screen.cursor.over_map;
                    st.screen.cursor.over_map = 0;
                    let clean = play_frame(st.iso, st.exe, st.e, st.screen, st.c0, st.r0, &mut st.play, false);
                    st.screen.cursor.over_map = over;
                    popup_wide(st.iso, st.exe, &clean, &p)
                };
                if let Some((org, _)) = &wide {
                    ja1front::elog!("wide popup {} on the shown view window at {} {}", t, org.0, org.1);
                }
                'pop: for (n, f) in v.iter().enumerate() {
                    if let Some(w) = wide.as_ref().and_then(|(org, w)| w.get(n).map(|w| (*org, w))) {
                        frame::set_wide_view_window(w.0, w.1);
                    }
                    // canvas: frame (tile popup: on the wide map through set_wide_view_window)
                    blit_canvas(&mut st.tex, f, &st.pal, SW, SH);
                    st.canvas.draw(&st.tex);
                    st.canvas.present();
                    if n == wait {
                        let mut any = WindowWaitKey::new();
                        loop {
                            let mut end = !key && !frame::mouse_now().right();
                            for ev in st.events.poll_iter() {
                                match ev {
                                    Event::Quit { .. } => return LoopFlow::Break,
                                    Event::MouseButtonUp { mouse_btn: MouseButton::Right, .. } if !key => end = true,
                                    ev => end |= key && any.event(&ev),
                                }
                            }
                            if end {
                                break;
                            }
                            ja1front::dostime::pause(Duration::from_millis(10));
                        }
                    } else if n + 1 < v.len() {
                        ja1front::dostime::pause(Duration::from_millis(20));
                        for ev in st.events.poll_iter() {
                            if let Event::Quit { .. } = ev {
                                break 'pop;
                            }
                        }
                    }
                }
                ja1front::elog!("window popup end");
                st.ticks_done = ja1front::dostime::game_ticks(st.start.elapsed());
            }
        }
        // turns.md "New turn" step 14 e: the view closes to black from both sides (op 164), then the new view
        // opens from the middle row (op 165); 1 ms per step.
        for k in std::mem::take(&mut st.play.host.wipes) {
            let (cols, rows, left, top) = ja1front::viewmode::world_window(&st.e.world);
            let r = ja1front::wipe::Rect { left, top, w: 16 * cols, h: 14 * rows };
            let v = if k == 0 {
                ja1front::wipe::close(&st.last_frame, r)
            } else {
                let idx = play_frame(st.iso, st.exe, st.e, st.screen, st.c0, st.r0, &mut st.play, false);
                let mut view = Vec::with_capacity((r.w * r.h) as usize);
                for y in r.top..r.top + r.h {
                    let a = (y * SW as i32 + r.left) as usize;
                    view.extend_from_slice(idx.get(a..a + r.w as usize).unwrap_or(&[]));
                }
                ja1front::wipe::open(&st.last_frame, &view, r)
            };
            ja1front::elog!("window wipe {} {}", if k == 0 { "close" } else { "open" }, v.len());
            // Plan D part 3 (#98 Insert #15658, B14): on the ui_revamp canvas the wipe covers the whole shown view
            // (the wide source's picture), in the 1.13b step count and step wait; the surfaces stay on top. The
            // open wipe brings in the new shown view at the same place (the next frame follows the logic view).
            let wide = frame::wide_view_pic().map(|(wd, old)| {
                let (pw, ph) = (16 * wd.sv.2, 14 * wd.sv.3);
                let w = if k == 0 {
                    ja1front::wipe::close_in(&old, pw, ph, r.w / 2)
                } else {
                    let mut cur = st.screen.cursor;
                    let mut new = ja1front::uirevamp::window_view(st.iso, st.exe, &mut st.e.world, st.e.tileset, &wd, &mut st.band_cache, Some(&mut cur),
                                                              st.play.host.banner.map(|b| (b.text, b.colour)))
                        .unwrap_or_else(|c| fail("wide view", c));
                    wide_marks(st.screen, &st.e.world, &wd, &mut new);
                    ja1front::wipe::open_in(&old, &new, pw, ph, r.h / 2)
                };
                (pw, ph, w)
            });
            if let Some((pw, ph, w)) = &wide {
                let at = |i: usize| w.get(i).map(|p| ja1front::wipe::black_sides(p, *pw, *ph)).unwrap_or((0, 0));
                let n = w.len();
                ja1front::elog!("wide wipe {} {} view {} {} black {:?} {:?} {:?}", if k == 0 { "close" } else { "open" }, n, pw, ph,
                          at(0), at(n / 2), at(n.saturating_sub(1)));
            }
            for (n, f) in v.iter().enumerate() {
                // (plan D part 3: the frame's 1.13b view does not reach the canvas, so its own wipe never shows)
                if let Some(w) = wide.as_ref().and_then(|(_, _, w)| w.get(n)) {
                    frame::set_wide_view_pic(w);
                }
                // canvas: frame (turn wipe: the wide source's shown view through set_wide_view_pic)
                blit_canvas(&mut st.tex, f, &st.pal, SW, SH);
                st.canvas.draw(&st.tex);
                st.canvas.present();
                ja1front::dostime::pause(Duration::from_millis(ja1front::wipe::STEP_MS));
            }
            if let Some(f) = v.last() {
                st.last_frame.clone_from(f);
            }
        }
        // combat.md "Doors" (op 210 door_anim, PlayDoorFx 0x3B03C): the try film and then the outcome film play
        // on the screen at their place, frame i at i x frame time (FlcPlay 0x5BC58), the door film flag 0 (the
        // palette stays); Escape stops a film (FilmCallback 0x5BE18). The game waits meanwhile; the next frame
        // of the game draws over the film.
        // The window plays them inside the pass (`film_win` at op 210); films left here come from a pass without it.
        let films = std::mem::take(&mut st.play.host.door_films);
        if !films.is_empty() {
            let begin = Instant::now();
            if !door_films_show(&mut st.canvas, &mut st.tex, &mut st.events, &st.pal, &mut st.last_frame, &films, || {}) {
                return LoopFlow::Break;
            }
            st.ticks_done += ja1front::dostime::game_ticks(begin.elapsed());
        }
        // LoadPopups? 0x288DC (op 71): the drown / injection picture grows over the merc's slot, 50 ms for the
        // first frame and 60 ms for each next one (timer 0x92EF8), then Dissolve puts the saved block back. The
        // game waits meanwhile; the next frame of the game draws over the popup.
        // The window shows them inside the pass (`popup_win` at op 71); popups left here come from a pass without it.
        let anim_popups = std::mem::take(&mut st.play.host.popups);
        if !anim_popups.is_empty() {
            let begin = Instant::now();
            let base = play_frame(st.iso, st.exe, st.e, st.screen, st.c0, st.r0, &mut st.play, false);
            if !anim_popups_show(&mut st.canvas, &mut st.tex, &mut st.events, &st.pal, st.exe, &base, &anim_popups) {
                return LoopFlow::Break;
            }
            st.last_frame.clone_from(&base);
            st.ticks_done += ja1front::dostime::game_ticks(begin.elapsed());
        }
        // panel.md "Speech balloon": the face slides in, the text shows until the wait ends, the face slides
        // out; no game time passes meanwhile. The view moves after the wait; a right click skips that move.
        // panel.md "Santino's balloon": Santino's speech (op 38) shows his face the same way (None below).
        if std::mem::take(&mut st.play.host.scene_closed) {
            return LoopFlow::Break;
        }
        let turn_back = std::mem::take(&mut st.play.host.turn_back);
        let mut balloons: Vec<_> = std::mem::take(&mut st.play.host.reactions).into_iter().filter_map(|r| r.balloon.map(|b| Some((b, r.how, r.text, r.nat, r.undo, r.marks)))).collect();
        balloons.extend(std::mem::take(&mut st.play.host.npc_said).into_iter().filter(|&(cat, _)| cat == 9).map(|_| None));
        if !show_balloons(st.iso, st.exe, st.e, st.screen, st.c0, st.r0, &mut st.play, &mut st.canvas, &mut st.tex, &mut st.events, &st.pal,
                          st.audio.as_ref(), st.start, &mut st.ticks_done, balloons, true, false) {
            return LoopFlow::Break;
        }
        if turn_back {
            // A move in the balloon counts only until MouseRestorePos2?, which stands behind SelectMerc? in the turn start.
            if ja1front::pointer::turn_refresh(157) {
                // Insert #15791: with P19 the pointer stays; the next pass runs the mouse step at its place.
                st.play.mouse_refresh = true;
            } else {
                let p = ja1front::pointer::mouse_saved();
                ja1front::elog!("balloon mouse back {} {}", p.0, p.1);
                st.play.mouse_px = p.into();
                st.play.mouse_warp = Some(p);
                ja1front::pointer::mouse_poll(p);
            }
        }
        (st.c0, st.r0) = ja1front::enter::view_tile(&st.e.world);
        // panel.md "The guide's and Brenda's balloons": a quote during the tactical passes shows over the
        // tactical screen.
        for (op, a) in std::mem::take(&mut st.play.host.guide_said) {
            let idx = play_frame(st.iso, st.exe, st.e, st.screen, st.c0, st.r0, &mut st.play, false);
            if !guide_balloon(st.iso, st.exe, op, &a, ja1front::ctlpanel::sub_byte(st.e.world.update.opt_step_text), &idx, true, &st.pal, &mut st.canvas, &mut st.tex, &mut st.events) {
                return LoopFlow::Break;
            }
            st.ticks_done = ja1front::dostime::game_ticks(st.start.elapsed());
        }
        if let Some(restart) = st.play.aborted.take() {
            st.play.abort_day(&mut st.e.world, restart).unwrap_or_else(|m| die(m));
            ja1front::elog!("abort {} day {} sector {}", restart as u8, st.e.world.day, st.e.world.cur_sector);
            if !st.play.left {
                // Restart: the sector entry ran again; the window shows the new entry.
                st.e.tileset = st.play.day.tileset;
                st.pal = palette(st.iso, st.e.tileset as i32).unwrap_or_else(|c| fail("palette", c));
                st.title = format!("ja1front: sector {} (cur_sector {})", st.e.world.cur_sector as i32 + 1, st.e.world.cur_sector);
                (st.c0, st.r0) = ja1front::enter::view_tile(&st.e.world);
                *st.screen = ja1front::screen::Screen::new(st.iso, st.exe, &mut st.e.world).unwrap_or_else(|c| fail("faces", c));
                st.drawn_left = false;
            }
            // Abort: the day loop goes on at step 2 (the office) in the next round of the loop.
            st.ticks_done = ja1front::dostime::game_ticks(st.start.elapsed());
            return LoopFlow::Continue;
        }
    }
    // SlotMouse 0x11B18: SelectMerc? 0x1148C, then WaitLeftUp 0x67C54, and only then the rest of the pass and its
    // frame. A press on a face shows nothing new while the button is down; the new view comes after the release
    // (#64 rig: original 0 of 40 holds, the view 29 ms after the release). The next pass waits for the release.
    if st.play.face_press {
        return LoopFlow::Continue;
    }
    LoopFlow::Next
}
