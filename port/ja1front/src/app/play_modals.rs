use ja1front::palette;
use ja1front::play::Input;
use ja1front::screen::{spot, Spot};

use crate::app::gfx::{
    blit_canvas, canvas_takes, fade_show8, game_px, msgbox_on, pointer_left, pointer_log,
    pointer_top, pointer_visible, popup_pointer, strip_click_env, warp_frame, Show, POINTER_LEFT,
    POINTER_LEFT_VIEW,
};
use crate::app::keys::{full_view, show_mouse_flag};
use crate::app::modals::{
    control_panel_loop, help_card_loop, help_world_sum, menu_choose, question_box,
    question_box_under, restore_choose, trav_choose, wait_press,
};
use crate::app::play_state::{LoopFlow, PassFlags, PlayWin};
use crate::frame;
use crate::{die, fail, map_tile, play_frame, vw_now, SH, SW};

pub(crate) fn play_modals(st: &mut PlayWin<'_, '_>, pass: &mut PassFlags) -> LoopFlow {
    st.refresh_ptrs();
    // panel.md "Abort and restart questions": question boxes over the tactical screen; the game waits for the
    // answers and the time meanwhile does not count.
    // ShowMouse 0x673AC: byte 0x92E4F is 1 in the boxes, the inventory, the Control Panel, the switch view and a held
    // strip button (ButtonAt? 0x67D99), 0 on the plain tactical screen.
    {
        let flag = show_mouse_flag([pass.ask_quit, pass.ask_abort, pass.open_opt, pass.open_inv, pass.open_map, pass.ask_trav.is_some(),
                                    st.switch_ui.is_some(), st.screen.pressed.is_some(), st.held.is_some(), st.map.day]);
        // pointer::top_row_hidden (ShowMouse? / MousePoll?: no pointer on rows 0..15 while byte 0x92E4F = 0) is not
        // applied, because the player never sees it: when that rule sets the hide byte 0x92E70, TacticalRedraw 0x176C8
        // draws the pointer into each tactical frame itself (DrawMousePointer? EBX 1, mouse off the map). Live in the
        // original (#36 comment 12569): byte 0 after a Quick Restore and after the inventory, red arrow on screen at
        // y 8 and y 12 in 6 of 6 grabs (side by side 2026-11-10 saw the same). The window never hides it.
        pointer_top(false);
        {
            // #107 bug 12-04: the log window opens or closes under a still mouse.
            let (ww, wh) = st.canvas.window().size();
            let ms = frame::mouse_now();
            pointer_log(ja1front::eventlog::hole().is_some() && frame::over_log(ww, wh, ms.x(), ms.y()));
        }
        let view = (st.e.world.opt_onscreen, full_view(st.e.world.view_h));
        let last = POINTER_LEFT_VIEW.with(|v| v.replace(view));
        pointer_left(ja1front::pointer::left_step(POINTER_LEFT.with(|v| v.get()), last, view, st.play.mouse.is_none(),
                                                  flag || st.stat_keys.is_some()));
    }
    // #97 mod menu_bar (Insert #14949 item 5): the MENU list over a fresh frame with MENU pressed; the game waits
    // until it closes (no tick, the clock stands still). The pick goes to the 1.13b button's road below.
    if pass.open_menu {
        let ce = strip_click_env(&st.e.world);
        let shade = ja1front::strips::frame_shade(st.e.world.combat, st.e.world.update.view_hold);
        let grey = ja1front::menubar::grey_items(ja1front::strips::button_action(1, &ce).is_some(),
                                                 shade > ja1front::strips::BUTTON_FIRST, ja1front::helpcard::help_card_on(),
                                                 ja1front::helpcard::mods_alone());
        st.screen.menu_open = true;
        let base = play_frame(st.iso, st.exe, st.e, st.screen, st.c0, st.r0, &mut st.play, false);
        pointer_visible(true);
        let (pick, at) = menu_choose(&mut st.canvas, &mut st.tex, &mut st.events, &st.pal, st.screen, st.iso, st.exe, &base, grey);
        st.screen.menu_open = false;
        st.play.mouse_px = at.into();
        let (cols, rows, l, t) = ja1front::viewmode::world_window(&st.e.world);
        let in_map = at.0 >= l && at.0 < l + cols * 16 && at.1 >= t && at.1 < t + rows * 14;
        ja1front::travprompt::close(&mut st.screen.cursor, None, in_map);
        if let Spot::View(vx, vy) = spot(&st.e.world.soldiers, at.0, at.1, vw_now(&st.e.world).0, vw_now(&st.e.world).1, st.e.world.opt_onscreen) {
            st.play.set_mouse(Some(map_tile(&st.e.world, st.c0, st.r0, vx, vy)));
        } else {
            st.play.set_mouse(None);
        }
        pointer_visible(ja1front::pointer::tactical_pointer_shows(st.play.mouse.is_some(), st.e.world.held[0], st.play.host.mouse_hold, st.e.world.combat));
        use ja1front::menubar::Item;
        match pick {
            Some(Item::Map) => pass.open_map = true,
            Some(Item::Trav) => pass.ask_trav = Some((ja1front::menubar::trav_corner(), false)),
            Some(Item::Opt) => pass.open_opt = true,
            Some(Item::Help) => pass.open_help = true,
            Some(Item::Mods) => {
                ja1front::helpcard::set_last_page(ja1front::helpcard::MODS);
                pass.open_help = true;
            }
            Some(Item::Abort) => pass.ask_abort = true,
            None => {}
        }
        st.ticks_done = ja1front::dostime::game_ticks(st.start.elapsed());
    }
    if pass.ask_quit || pass.ask_abort {
        let base = play_frame(st.iso, st.exe, st.e, st.screen, st.c0, st.r0, &mut st.play, false);
        let mut ask = |(text, pic): (&[u8], &str)| {
            let imgs = ja1front::question::screens(st.iso, st.exe, text, Some(pic), &base).unwrap_or_else(|c| fail("question box", c));
            question_box_under(&mut st.canvas, &mut st.tex, &mut st.events, &imgs, &st.pal, Some(&base))
        };
        if pass.ask_quit {
            // 0x3808D: over_map 0x284F13 = 0 for the box, so the pointer shows also with the mouse over the map.
            pointer_visible(true);
            if ask(ja1front::question::EXIT) {
                pass.exit_dos = true;
                pass.quick_key = Some(true);
            } else {
                pointer_visible(ja1front::pointer::tactical_pointer_shows(st.play.mouse.is_some(), st.e.world.held[0], st.play.host.mouse_hold, st.e.world.combat));
            }
        }
        if pass.ask_abort {
            // YesNoPrompt 0x28C84 calls ShowMouse: the pointer shows also with the mouse over the map; its end
            // hides the pointer again when over_map 0x284F13 is set (the next pass decides).
            pointer_visible(true);
            if let Some(restart) = ja1front::question::ask_abort(&mut ask) {
                st.inputs.push(Input::Abort { restart });
            }
        }
        st.ticks_done = ja1front::dostime::game_ticks(st.start.elapsed());
    }
    // panel.md "The Control Panel": over a fresh tactical frame; the game waits until it closes.
    if pass.open_opt && st.e.world.update.screen_drawn != 0 {
        // panel.md "The Control Panel" Opening step 2: the full draw under the panel is the dark view.
        ja1front::enter::darken_next();
        let base = play_frame(st.iso, st.exe, st.e, st.screen, st.c0, st.r0, &mut st.play, false);
        let restore = ja1front::restorelist::can_restore(st.play.day.save_dir.as_deref());
        // Plan D part 2 (B3): on the ui_revamp canvas the dark view is the whole canvas (map, surfaces, band) with
        // the dark table of the view (table 28 of the tileset); the panel text card stays bright over it.
        if let Ok(t) = ja1front::tileset_data(st.iso, st.e.tileset) {
            frame::set_wide_shade(t.table28);
        }
        let (r, _) = control_panel_loop(&mut st.canvas, &mut st.tex, &mut st.events, st.iso, st.exe, &base, &st.pal, &mut st.e.world,
                                           &mut st.play.host, restore, &st.sdl.mouse());
        ja1front::elog!("control panel closes {}", r);
        if let Some(save) = ja1front::ctlpanel::after_close(r) {
            pass.quick_key = Some(save);
        }
        // panel.md "Other users of Lock": the panel Locked the game (clock switch 0) while it showed.
        let now = ja1front::dostime::game_ticks(st.start.elapsed());
        st.play.locked_ticks(&mut st.e.world, false, now.saturating_sub(st.ticks_done), false);
        st.ticks_done = now;
    }
    // #82 help card: over a fresh tactical frame; no tick runs while it shows (the clock stands still).
    if pass.open_help && ja1front::helpcard::may_open(st.e.world.update.screen_drawn != 0, st.e.world.opt_onscreen,
                                                 st.e.world.held[0] != 0, st.play.wait.is_some() || st.play.left,
                                                 st.play.pause.paused, st.e.world.update.time_compress != 0) {
        let base = play_frame(st.iso, st.exe, st.e, st.screen, st.c0, st.r0, &mut st.play, false);
        let sum = help_world_sum(&st.e.world);
        ja1front::elog!("help card opens world {:016x} clock {}:{:02}", sum, st.e.world.clock.hour, st.e.world.clock.minute);
        pointer_visible(true);
        popup_pointer("help card");
        ja1front::helpcard::set_alone(!ja1front::helpcard::help_card_on());
        if !ja1front::helpcard::help_card_on() {
            ja1front::elog!("help card opens MODS alone");
        }
        help_card_loop(&mut st.canvas, &mut st.tex, &mut st.events, st.iso, st.exe, &base, &st.pal, st.e.world.selected);
        pointer_visible(ja1front::pointer::tactical_pointer_shows(st.play.mouse.is_some(), st.e.world.held[0], st.play.host.mouse_hold, st.e.world.combat));
        let sum2 = help_world_sum(&st.e.world);
        ja1front::elog!("help card closed world {:016x} clock {}:{:02}", sum2, st.e.world.clock.hour, st.e.world.clock.minute);
        st.ticks_done = ja1front::dostime::game_ticks(st.start.elapsed());
    }
    if let Some(save) = pass.quick_key {
        // savegame.md "Quick Save and Quick Restore: the steps": step 1, the question box over the redrawn
        // tactical screen.
        let base = play_frame(st.iso, st.exe, st.e, st.screen, st.c0, st.r0, &mut st.play, false);
        // #91 mod restore_list: the list in the place of the question. `set` = the kept set that was picked.
        let mut set = None;
        let listed = !save && ja1front::restorelist::on();
        let (text, pic) = if save { ja1front::quicksave::SAVE_ASK } else { ja1front::quicksave::RESTORE_ASK };
        let yes = if listed {
            let mut rows = st.play.day.save_dir.as_deref().map(ja1front::restorelist::rows).unwrap_or_default();
            let pick = restore_choose(&mut st.canvas, &mut st.tex, &mut st.events, st.iso, st.exe, &base, &st.pal, &rows);
            pick.map(|i| set = rows.swap_remove(i).kept).is_some()
        } else {
            let imgs = ja1front::question::screens(st.iso, st.exe, text, Some(pic), &base).unwrap_or_else(|c| fail("question box", c));
            question_box_under(&mut st.canvas, &mut st.tex, &mut st.events, &imgs, &st.pal, Some(&base))
        };
        if yes {
            // The "Saving..." / "Restoring..." message box with no wait: it stays on the screen while the file
            // is written or read, the next draw covers it.
            let mut boxed = base.clone();
            let msg: &[u8] = if save { ja1front::quicksave::SAVING } else { ja1front::quicksave::RESTORING };
            // (the question card leaves the canvas: the box takes its place, as the box over the redrawn screen)
            frame::remove_wide_card(ja1front::uirevamp::SurfaceId::Question);
            msgbox_on(st.iso, st.exe, st.e.tileset, msg, &mut boxed);
            blit_canvas(&mut st.tex, &boxed, &st.pal, SW, SH);
            st.canvas.draw(&st.tex);
            st.canvas.present();
            if save {
                match st.play.quick_save(&mut st.e.world) {
                    Ok(n) => ja1front::elog!("quick save {} bytes", n),
                    Err(m) => ja1front::elog!("quick save: {}", m),
                }
            } else if let Err(m) = match &set {
                Some(k) => st.play.use_kept(&st.e.world, k),
                None if listed => st.play.check_quick(&st.e.world, st.play.day.save_dir.as_deref().unwrap_or(std::path::Path::new(""))),
                None => Ok(()),
            } {
                // #91: a save that does not load leaves the game as it is.
                ja1front::elog!("restore list error: {}", m);
                let mut boxed = base.clone();
                msgbox_on(st.iso, st.exe, st.e.tileset, ja1front::restorelist::error_text(&m), &mut boxed);
                blit_canvas(&mut st.tex, &boxed, &st.pal, SW, SH);
                st.canvas.draw(&st.tex);
                st.canvas.present();
                wait_press(&mut st.events);
            } else if let Some(k) = set {
                // Restart day and Abort day need the day files of the set, so the game starts from them as at
                // "Continue last day in progress?" (menu_loop), with nothing of the game before.
                ja1front::elog!("restore list set {}", k.name);
                // canvas: fade (frame)
                fade_show8(&mut st.canvas, &mut st.tex, &base, &st.pal, 24, 256, 0, Show::Canvas);
                st.resume = true;
                return LoopFlow::Break;
            } else {
                match st.play.quick_restore(&mut st.e.world) {
                    Ok(t) => ja1front::elog!("quick restore day {} sector {} theme {}", st.e.world.day, st.e.world.cur_sector, t),
                    Err(m) => die(m),
                }
                // #83 enemy_row: a load starts the row memory again (Insert #14253 item 2; a restore with a sector move also makes a new Screen).
                st.screen.enemy_track.reset();
            }
        }
        st.ticks_done = ja1front::dostime::game_ticks(st.start.elapsed());
    }
    if pass.map_quit {
        // panel.md "Exit to DOS" (argument 0): the question in the map's box; yes: the day files go when there
        // is no QUICK.SAV, then the quit line.
        let (text, pic) = ja1front::question::EXIT;
        let imgs: Vec<Vec<u8>> = [None, Some(0), Some(1)].into_iter()
            .map(|p| st.map.question_img(&st.e.world, text, Some(pic), p).unwrap_or_else(|c| fail("map", c))).collect();
        st.map.redraw(&st.e.world).unwrap_or_else(|c| fail("map", c));
        let mpal = st.map.pal;
        ja1front::elog!("map ask exit");
        if question_box(&mut st.canvas, &mut st.tex, &mut st.events, &imgs, &mpal) {
            pass.exit_dos = true;
            pass.exit_zero = true;
        } else {
            ja1front::elog!("map answer no");
        }
        st.ticks_done = ja1front::dostime::game_ticks(st.start.elapsed());
    }
    if pass.exit_dos {
        // The tactical Quick Save (quick_key) ran above.
        let (deleted, line) = ja1front::question::exit_finish(!pass.exit_zero, st.play.day.save_dir.as_deref(), st.exe, &mut st.play.host.rng, || {});
        if deleted {
            ja1front::elog!("exit to dos: day files deleted");
        }
        ja1front::elog!("exit to dos {}", String::from_utf8_lossy(&line));
        println!("{}\n", String::from_utf8_lossy(&line));
        st.asked_exit = true;
        return LoopFlow::Break;
    }
    // Op 350 mouse_to of a strip click: the mouse goes to that game pixel.
    if let Some((mx, my)) = st.play.host.mouse_to.take() {
        st.play.mouse_px = (mx, my).into();
        if !warp_frame(&st.sdl.mouse(), &st.canvas, mx, my) && frame::wide().is_some() {
            // Insert #15513 part 1: the warp is dropped, so the game reads the real place of the pointer.
            let ms = frame::mouse_now();
            st.play.mouse_px = game_px(&st.canvas, ms.x(), ms.y());
        }
    }
    if let Some(((x0, y0), key)) = pass.ask_trav.take() {
        if ja1front::play::can_traverse(&st.e.world) {
            if key {
                // 0x1CC3E: the T key takes the tile cursor off the map before its redraw.
                st.screen.cursor.tile = ja1front::travprompt::TILE_OFF;
            }
            let base = play_frame(st.iso, st.exe, st.e, st.screen, st.c0, st.r0, &mut st.play, false);
            if key {
                // The T key puts the mouse at (x0 + 45, y0 + 35).
                warp_frame(&st.sdl.mouse(), &st.canvas, x0 + 45, y0 + 35);
            }
            // 0x1CD20: the arrow shows over the popup, also over the map.
            pointer_visible(true);
            let (pick, at) = trav_choose(&mut st.canvas, &mut st.tex, &mut st.events, &st.pal, st.screen, st.iso, st.exe, &base, x0, y0);
            // The popup took the motion events: the game goes on with the mouse where the popup left it.
            st.play.mouse_px = at.into();
            let (cols, rows, l, t) = ja1front::viewmode::world_window(&st.e.world);
            let in_map = at.0 >= l && at.0 < l + cols * 16 && at.1 >= t && at.1 < t + rows * 14;
            ja1front::travprompt::close(&mut st.screen.cursor, pick, in_map);
            if let Spot::View(vx, vy) = spot(&st.e.world.soldiers, at.0, at.1, vw_now(&st.e.world).0, vw_now(&st.e.world).1, st.e.world.opt_onscreen) {
                st.play.set_mouse(Some(map_tile(&st.e.world, st.c0, st.r0, vx, vy)));
            } else {
                st.play.set_mouse(None);
            }
            pointer_visible(ja1front::pointer::tactical_pointer_shows(st.play.mouse.is_some(), st.e.world.held[0], st.play.host.mouse_hold, st.e.world.combat));
            if let Some(i) = pick {
                st.inputs.push(Input::Traverse(ja1front::strips::TRAV_CODES[i]));
            }
        }
        st.ticks_done = ja1front::dostime::game_ticks(st.start.elapsed());
    }
    // SquadLost? 0x3A374 fades the old picture out over 56 steps before the load (TraverseMove 0x3164E: op 215 in its
    // traverse_out), and each fades the new picture in over 56 steps. QuickRestore 0x2D7AB does it in 24 steps, after the read: its fade out already uses the
    // palette of the restored sector (LoadTerrainTileset 0x2A9FC runs LoadTilePalette).
    let (fade_steps, out_first, quick_move) = ja1front::screen::sector_fade(st.play.moved, st.play.quick_restored);
    if out_first {
        // canvas: fade (frame)
        fade_show8(&mut st.canvas, &mut st.tex, &st.last_frame, &st.pal, fade_steps, 256, 0, Show::Canvas);
    }
    let traversed = st.play.traversed.is_some();
    let moved = if let Some(out) = st.play.traversed.take() {
        // The move: the new sector loads, the window shows it. TraverseMove 0x3169A: MouseSetPos(159, 99); the other
        // roads to a new picture (Squad lost, Quick Restore) have no such call.
        st.play.traverse_move(&mut st.e.world, out).unwrap_or_else(|m| die(m));
        ja1front::elog!("trav sector {}", st.e.world.cur_sector);
        warp_frame(&st.sdl.mouse(), &st.canvas, 159, 99);
        true
    } else if std::mem::take(&mut st.play.moved) {
        // soldier_update.md "Squad lost": the pass loaded sector 59. Quick Restore (0x2C898) also comes here.
        if !std::mem::take(&mut st.play.quick_restored) {
            ja1front::elog!("squad lost sector {}", st.e.world.cur_sector);
        }
        true
    } else {
        false
    };
    if moved {
        st.e.tileset = st.play.day.tileset;
        st.pal = palette(st.iso, st.e.tileset as i32).unwrap_or_else(|c| fail("palette", c));
        st.title = format!("ja1front: sector {} (cur_sector {})", st.e.world.cur_sector as i32 + 1, st.e.world.cur_sector);
        (st.c0, st.r0) = ja1front::enter::view_tile(&st.e.world);
        *st.screen = ja1front::screen::Screen::new(st.iso, st.exe, &mut st.e.world).unwrap_or_else(|c| fail("faces", c));
        if quick_move {
            // canvas: fade (frame)
            fade_show8(&mut st.canvas, &mut st.tex, &st.last_frame, &st.pal, fade_steps, 256, 0, Show::Canvas);
        }
        if canvas_takes(&st.canvas, st.wide_on, st.wide_pick) {
            st.fade_in_due = Some((fade_steps, 0, 256));
        } else {
            let idx = play_frame(st.iso, st.exe, st.e, st.screen, st.c0, st.r0, &mut st.play, false);
            // canvas: fade (frame)
            fade_show8(&mut st.canvas, &mut st.tex, &idx, &st.pal, fade_steps, 0, 256, Show::Canvas);
        }
        ja1front::elog!("sector move faded in {}", fade_steps);
        if traversed {
            st.play.traverse_theme(&mut st.e.world);
        }
        st.ticks_done = ja1front::dostime::game_ticks(st.start.elapsed());
    }
    LoopFlow::Next
}
