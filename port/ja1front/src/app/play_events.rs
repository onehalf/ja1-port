use sdl2::{event::Event, keyboard::{Keycode, Mod}, mouse::MouseButton};

use ja1front::dostime::Instant;
use ja1front::mapui::BoxInput;
use ja1front::play::Input;
use ja1front::screen::{popup_press, spot, spot_px, Spot};
use ja1front::strips::StripAction;
use ja1front::uirevamp::GamePx;

use crate::app::balloons::{fire_balloon, guide_balloon};
use crate::app::gfx::{
    box_button, frame_size, game_px, hold_end, keys_held, map_eats_button, margin_late_at,
    margin_to, note_last_key, pointer_left, pointer_log, pointer_visible, strip_click_env,
    warp_frame, SwStep, SwitchUi, WindowWaitKey, LAST_KEY, POINTER_ON,
};
use crate::app::hosts::map_kept_keys;
use crate::app::keys::{
    ctrl_down, desk_key, dos_key_of, key_way, map_key_byte, quotes_wait, release_net, shift_down,
    window_gates, KeyWay,
};
use crate::app::play_state::{
    held_lock, keep_map_zoom, zoom_step_at, LoopFlow, PassFlags, PlayWin, HELD_EAT,
};
use crate::frame;
use crate::{fail, map_tile, screen_pixel, vw_now, wheel_down};

pub(crate) fn play_events(st: &mut PlayWin<'_, '_>, pass: &mut PassFlags) -> LoopFlow {
    st.refresh_ptrs();
    if st.closing > 0 {
        if st.play.wait.is_none() || st.closing > 50 {
            return LoopFlow::Break;
        }
        st.closing += 1;
    }
    if st.map.open {
        // Rule 2: the window sets no mouse limit (the 1.13b guard pass limits the 320 x 200 screen only).
        frame::set_limit(if st.gwin.is_some() { ja1front::mouselimit::FULL } else { st.map.limit });
    }
    // AllMoveTraverse? 0x1CFEC reads no key: while its loop runs, key presses stay in the BIOS queue of 15 keys, and
    // the game reads them after the release.
    // KeyOrClick 0x67E44 (a press in a message box, up to its release) and PlayInvExtra? 0x25AD8 (the rest of the sound)
    // read no key either.
    let keys_wait = |map: &ja1front::mapui::MapUi, play_drag: bool| play_drag || (map.open && (map.box_pressed() || map.sound_held()));
    // UseItemAt 0x1E..: every press on the map ends in WaitLeftUp 0x67C54, so the whole game stops until the release
    // (live in the original, issue #31). A press that starts an aim has its own wait.
    // A box in the click (box_wait: "doesn't have enough Action Points!") takes the release event, so read the
    // level, as WaitLeftUp does. Without this the pass stayed in WaitLeftUp after the box: no hover, the right
    // button ignored, and the next press clicked again (play 2026-11-10, #36 A).
    {
        let ms = frame::mouse_now();
        let (left_up, both_up) = release_net(ms.left(), ms.right());
        if left_up {
            st.left_held = false;
        }
        if both_up {
            st.play.mouse_held = false;
        }
    }
    if st.map_press && (!st.left_held || st.play.wait.is_some() || st.play.drag.is_some()) {
        st.map_press = false;
        ja1front::elog!("map press hold 0");
    }
    // The button is a level: a box in the click can take the release event (live in the original, tac60).
    if std::mem::take(&mut st.play.face_press) {
        st.play.host.wait_up = 1;
    }
    if st.play.host.wait_up != 0 {
        st.strip_wait = std::mem::take(&mut st.play.host.wait_up);
        ja1front::elog!("strip wait {}", st.strip_wait);
    }
    if st.strip_wait != 0 {
        let ms = frame::mouse_now();
        if !(if st.strip_wait == 1 { ms.left() } else { ms.right() }) {
            st.strip_wait = 0;
            ja1front::elog!("strip wait 0");
        }
    }
    let map_press_now = st.map_press || st.strip_wait != 0;
    // WaitRightUp at the end of the right arm of UseItemAt 0x1D9B8: keys act after the release too (live, issue #31).
    let mut evq: Vec<Event> = if keys_wait(&st.map, keys_held(st.play.drag.is_some(), map_press_now, st.right_press.is_some(), matches!(st.play.wait, Some(ja1front::cursor::ClickWait::Hold(_))))) { Vec::new() } else { std::mem::take(&mut st.drag_keys) };
    evq.extend(st.events.poll_iter());
    // A box in a right hold (the turn's "doesn't have enough Action Points!" at the left release) takes the right
    // release too. The hold polls the level (right step 3), so a hold whose button is up ends here: without this
    // every later mouse event stayed a poll of the hold (the LOOK cursor stood still, a right click did nothing).
    if st.right_press.is_some() && !st.hold_right_up && !frame::mouse_now().right()
        && !evq.iter().any(|ev| matches!(ev, Event::MouseButtonUp { mouse_btn: MouseButton::Right, .. })) {
        let (ww, wh) = st.canvas.window().size();
        let (x, y) = frame::window_of_px(ww, wh, st.play.mouse_px).unwrap_or((-1, -1));
        ja1front::elog!("right up by level");
        evq.push(Event::MouseButtonUp { timestamp: 0, window_id: 0, which: 0, mouse_btn: MouseButton::Right, clicks: 1, x, y });
    }
    if st.turn_press {
        // The first pass of the mercs' turn reads the button that is still down, at the mouse place of the turn's end.
        if !frame::mouse_now().left() {
            st.turn_press = false;
            st.left_held = false;
        } else if ja1front::slotmouse::pass_runs(st.e.world.update.screen_drawn) && !st.play.host.mouse_hold && !st.play.left && st.play.wait.is_none()
            // A queued reaction runs first and takes the release (ShowMercMessage? 0x299B8, live: #31 comment 11937).
            && st.play.host.sight.slot >= 8
            && !st.map.open && st.held.is_none() && st.stat_keys.is_none() && st.switch_ui.is_none() && st.right_press.is_none() {
            st.turn_press = false;
            let (ww, wh) = st.canvas.window().size();
            let (x, y) = frame::window_of_px(ww, wh, st.play.mouse_px).unwrap_or((-1, -1));
            ja1front::elog!("turn press at {} {}", st.play.mouse_px.frame_or_out().0, st.play.mouse_px.frame_or_out().1);
            evq.push(Event::MouseButtonDown { timestamp: 0, window_id: 0, which: 0, mouse_btn: MouseButton::Left, clicks: 1, x, y });
        }
    }
    if st.ov_press {
        // A box in this press takes its own release, so the event does not come here: read the level, as the original does.
        let down = frame::mouse_now().left();
        if !down {
            st.left_held = false;
        }
        let up = evq.iter().any(|ev| matches!(ev, Event::MouseButtonUp { mouse_btn: MouseButton::Left, .. }));
        if up || !down || !st.left_held || st.e.world.opt_onscreen != 0 || st.map.open || st.play.wait.is_some() || st.play.drag.is_some() {
            st.ov_press = false;
        } else if ja1front::slotmouse::pass_runs(st.e.world.update.screen_drawn) && !st.play.left && !st.play.pause.paused
            && st.e.world.update.time_compress == 0 && st.held.is_none() && st.stat_keys.is_none() && st.switch_ui.is_none() && st.right_press.is_none() {
            st.ov_press = false;
            let (ww, wh) = st.canvas.window().size();
            let (x, y) = frame::window_of_px(ww, wh, st.play.mouse_px).unwrap_or((-1, -1));
            evq.push(Event::MouseButtonDown { timestamp: 0, window_id: 0, which: 0, mouse_btn: MouseButton::Left, clicks: 1, x, y });
        }
    }
    // Insert #15263 part 2c (b): a left press on an action bar button gives the game the retail key of its action
    // (key down + key up right after the press), so the key takes the same path as a key on the keyboard.
    let evq: Vec<Event> = {
        let (ww, wh) = st.canvas.window().size();
        let mut out = Vec::with_capacity(evq.len());
        for ev in evq {
            let key = match &ev {
                Event::MouseButtonDown { x, y, mouse_btn: MouseButton::Left, .. } if st.log_hold == 0 => {
                    match frame::hole_at(ww, wh, *x, *y) {
                        Some(ja1front::uirevamp::SurfaceId::ActButton(k)) => ja1front::uirevamp::ACT_BUTTONS.get(k as usize).copied(),
                        _ => None,
                    }
                }
                _ => None,
            };
            out.push(ev);
            if let Some(code) = key.and_then(|b| b.key().map(|c| (b, c))) {
                let (b, code) = code;
                let k = if code == 13 { Keycode::Return } else { Keycode::Space };
                ja1front::elog!("ui act {} key {}", b.label(), code);
                for down in [true, false] {
                    out.push(if down {
                        Event::KeyDown { timestamp: 0, window_id: 0, keycode: Some(k), scancode: None, keymod: Mod::NOMOD, repeat: false }
                    } else {
                        Event::KeyUp { timestamp: 0, window_id: 0, keycode: Some(k), scancode: None, keymod: Mod::NOMOD, repeat: false }
                    });
                }
            }
        }
        out
    };
    for mut ev in evq {
        // #98 Insert #15785 rules 4 + 5: while an item waits on the pointer from the strip and the wide canvas sets no
        // mouse limit, only a box of the hand row or the open pocket column takes a press; every other press does
        // nothing (its release too), a right press there or Escape puts the item back, and every other key but I is
        // refused (no screen change, no end of turn, no save with the item on the pointer).
        if held_lock(&st.e.world, st.map.open) && st.play.wait.is_none() {
            use ja1front::uirevamp::{HeldPress, SurfaceId as Sid};
            let (ww, wh) = st.canvas.window().size();
            match &ev {
                Event::MouseButtonDown { x, y, mouse_btn: b @ (MouseButton::Left | MouseButton::Right), .. } => {
                    let hole = frame::hole_at(ww, wh, *x, *y).is_some_and(|id| matches!(id, Sid::TabLog | Sid::TabMap | Sid::MiniMap | Sid::TabAct | Sid::ActButton(_) | Sid::PocketButton));
                    let p = (*x >= 0 && *y >= 0).then(|| frame::game_pixel(ww, wh, *x, *y));
                    match ja1front::uirevamp::held_press(p, hole, *b == MouseButton::Right) {
                        HeldPress::Take => {}
                        way => {
                            HELD_EAT.with(|c| c.set(c.get() | if *b == MouseButton::Right { 2 } else { 1 }));
                            if way == HeldPress::Back && ja1front::play::Session::new(&mut st.e.world, &mut st.play.host).cursor_back() {
                                ja1front::elog!("held item back (right press {} {})", x, y);
                            } else {
                                ja1front::elog!("held press refused {} {}", x, y);
                            }
                            continue;
                        }
                    }
                }
                // Key I opens the inventory screen with the item still on the pointer (1.13b, #15706 part 3 B10):
                // the item is not lost there, so the key goes on to the game.
                Event::KeyDown { keycode: Some(Keycode::I), keymod, .. } if !keymod.intersects(Mod::LALTMOD | Mod::RALTMOD | Mod::LCTRLMOD | Mod::RCTRLMOD) => {}
                Event::KeyDown { keycode: Some(k), repeat, .. } => {
                    if *k == Keycode::Escape && !*repeat {
                        if ja1front::play::Session::new(&mut st.e.world, &mut st.play.host).cursor_back() {
                            ja1front::elog!("held item back (Esc)");
                        }
                    } else if !matches!(*k, Keycode::LShift | Keycode::RShift | Keycode::LCtrl | Keycode::RCtrl | Keycode::LAlt | Keycode::RAlt) {
                        ja1front::elog!("held key refused {}", k.name());
                    }
                    continue;
                }
                _ => {}
            }
        }
        if let Event::MouseButtonUp { mouse_btn: b @ (MouseButton::Left | MouseButton::Right), .. } = &ev {
            let bit = if *b == MouseButton::Right { 2 } else { 1 };
            if HELD_EAT.with(|c| c.get()) & bit != 0 {
                HELD_EAT.with(|c| c.set(c.get() & !bit));
                continue;
            }
        }
        // #107 event_log: a mouse event over the log window reaches the game as one off the screen (window pixel
        // -1, -1: no game point, the pointer is the arrow); the wheel there scrolls the log.
        // Insert #15255 slice 1 step 4: a hold or drag that started outside the window and moves over it keeps the
        // last point outside (motion and release); a press that starts over the window is no game point.
        // Insert #15263 part 2c: a tab of the tab bar is a hole: a left press there flips its part, and no mouse
        // event over it reaches the game (a hold that started outside keeps its last point outside).
        {
            let (ww, wh) = st.canvas.window().size();
            use ja1front::uirevamp::SurfaceId as Sid;
            let on = |x: i32, y: i32| frame::hole_at(ww, wh, x, y).filter(|id| matches!(id, Sid::TabLog | Sid::TabMap | Sid::MiniMap | Sid::TabAct | Sid::ActButton(_) | Sid::PocketButton));
            let tab = |x: i32, y: i32| on(x, y).is_some();
            match &mut ev {
                Event::MouseButtonDown { x, y, mouse_btn, .. } if tab(*x, *y) => {
                    if *mouse_btn == MouseButton::Left && st.log_hold == 0 {
                        match on(*x, *y) {
                            Some(Sid::TabLog) => ja1front::elog!("ui tab LOG: {}", ja1front::eventlog::toggle_key()),
                            Some(Sid::TabMap) => ja1front::elog!("ui tab MAP: {}", ja1front::uirevamp::mini_map_toggle()),
                            Some(Sid::TabAct) => ja1front::elog!("ui tab ACT: {}", ja1front::uirevamp::act_bar_toggle()),
                            Some(Sid::PocketButton) => ja1front::elog!("ui pockets: {}", ja1front::uirevamp::pockets_toggle()),
                            // MAX AIM / RSV PTS = the switch of the selected merc's switch view (panel.md "The switch
                            // view"): its press (flip + press sound) and its release (sound, Reserve AP), when the
                            // view could open on that slot.
                            Some(Sid::ActButton(k)) if ja1front::uirevamp::ACT_BUTTONS.get(k as usize).and_then(|b| b.switch()).is_some() => {
                                let b = ja1front::uirevamp::ACT_BUTTONS[k as usize];
                                let (sel, i) = (st.e.world.selected, b.switch().unwrap_or(0));
                                if st.play.wait.is_none() && ja1front::screen::switch_can_open(&st.e.world, sel) {
                                    st.play.switch_press(&mut st.e.world, sel, i);
                                    st.play.switch_release(&mut st.e.world, sel, i);
                                    ja1front::elog!("ui act {} switch {} = {}", b.label(), i, st.e.world.soldiers[sel as usize * ja1front::soldier::REC + 0x16A + i]);
                                }
                            }
                            // The CROUCH button = an Alt + left press on the selected merc's tile, through the same
                            // steps as that press on the map (press_walks, then the click; cursor.rs Alt branch).
                            // Not in a wait (a press there would answer it), and not in the enemies' turn (0x141EC).
                            Some(Sid::ActButton(k)) if ja1front::uirevamp::ACT_BUTTONS.get(k as usize) == Some(&ja1front::uirevamp::ActButton::Crouch) => {
                                let sel = st.e.world.selected as usize;
                                let tile = ja1front::play::soldier_tile(&st.e.world, sel) as i32;
                                if !st.play.left && st.play.wait.is_none() && sel < 8 && (0..3136).contains(&tile)
                                    && ja1front::slotmouse::pass_runs(st.e.world.update.screen_drawn) {
                                    ja1front::elog!("ui act CROUCH tile {}", tile);
                                    if st.play.cursor.mode == 1 || st.e.world.opt_onscreen == 0 {
                                        st.play.cursor = st.screen.cursor;
                                        let walks = st.play.press_walks(&mut st.e.world, tile, false, true);
                                        st.screen.cursor = st.play.cursor;
                                        if !walks {
                                            st.inputs.push(Input::Click { tile, shift: false, alt: true });
                                        }
                                    } else {
                                        st.inputs.push(Input::Click { tile, shift: false, alt: true });
                                    }
                                }
                            }
                            // SNEAK = the Shift latch for the walk presses on the map (see `sneak_shift`).
                            Some(Sid::ActButton(k)) if ja1front::uirevamp::ACT_BUTTONS.get(k as usize) == Some(&ja1front::uirevamp::ActButton::Sneak) => {
                                ja1front::elog!("ui act SNEAK {}", ja1front::uirevamp::sneak_toggle() as u8);
                            }
                            // SWAP = a right press on the last bottom strip box (StripClick box 6: the hands
                            // swap), the same Input::Strip as that press; not in a wait.
                            Some(Sid::ActButton(k)) if ja1front::uirevamp::ACT_BUTTONS.get(k as usize) == Some(&ja1front::uirevamp::ActButton::Swap) => {
                                if !st.play.left && st.play.wait.is_none() && st.e.world.selected < 8 {
                                    ja1front::elog!("ui act SWAP strip x {}", ja1front::uirevamp::SWAP_X);
                                    st.inputs.push(Input::Strip { x: ja1front::uirevamp::SWAP_X, y: 190, right: true, ctrl: false });
                                }
                            }
                            // DRINK / CAMO = the inventory screen's mouth / body click with the merc's first canteen /
                            // kit (Input::ActItem, ja1_act_item between passes); not in a wait, not with an item held.
                            Some(Sid::ActButton(k)) if ja1front::uirevamp::ACT_BUTTONS.get(k as usize).and_then(|b| b.item_kind()).is_some() => {
                                let b = ja1front::uirevamp::ACT_BUTTONS[k as usize];
                                let (sel, kind) = (st.e.world.selected as usize, b.item_kind().unwrap_or(0));
                                if !st.play.left && st.play.wait.is_none() && ja1front::uirevamp::item_possible(&st.e.world.soldiers, sel, st.e.world.held[0], kind) {
                                    ja1front::elog!("ui act {} item {}", b.label(), kind);
                                    st.inputs.push(Input::ActItem(kind));
                                }
                            }
                            // LOOK = the right button look on the selected merc's tile (cursor.md "Clicks",
                            // right step 3.2): the press, one poll 11 pixels lower with the right button held
                            // (look = 1), one poll with it up (the hold ends: Set mode 0, the overview).
                            Some(Sid::ActButton(k)) if ja1front::uirevamp::ACT_BUTTONS.get(k as usize) == Some(&ja1front::uirevamp::ActButton::Look) => {
                                let sel = st.e.world.selected as usize;
                                let tile = ja1front::play::soldier_tile(&st.e.world, sel) as i32;
                                if !st.play.left && st.play.wait.is_none() && sel < 8 && (0..3136).contains(&tile) && st.right_press.is_none()
                                    && ja1front::uirevamp::look_possible(st.play.cursor.mode, st.play.cursor.value, st.e.world.opt_onscreen) {
                                    ja1front::elog!("ui act LOOK tile {}", tile);
                                    let y = 100;
                                    st.inputs.push(Input::RHold { tile, shift: false, alt: false, y });
                                    st.inputs.push(Input::Poll { left: false, right: true, y: y + 11 });
                                    st.inputs.push(Input::Poll { left: false, right: false, y: y + 11 });
                                }
                            }
                            Some(Sid::MiniMap) => {
                                if let Some(t) = frame::mini_tile_at(ww, wh, *x, *y) {
                                    ja1front::uirevamp::mini_jump_set(t);
                                    ja1front::elog!("ui minimap jump {} {}", t.0, t.1);
                                }
                            }
                            _ => {}
                        }
                    }
                    (*x, *y) = if st.log_hold != 0 { st.log_last } else { (-1, -1) };
                }
                Event::MouseMotion { x, y, .. } | Event::MouseButtonUp { x, y, .. } if tab(*x, *y) => {
                    (*x, *y) = if st.log_hold != 0 { st.log_last } else { (-1, -1) };
                }
                _ => {}
            }
        }
        if let Event::MouseMotion { x, y, .. } = &ev {
            let (ww, wh) = st.canvas.window().size();
            let over = ja1front::eventlog::hole().is_some() && frame::over_log(ww, wh, *x, *y);
            pointer_log(over);
            // On the strip beside the map `from_log` stays as it was; anywhere else it is `over`.
            let (sx, sy) = screen_pixel(&st.canvas, *x, *y);
            if over || margin_to(&st.e.world, false, sx, sy).is_none() {
                st.from_log = over;
            }
        }
        if ja1front::eventlog::hole().is_some() {
            let (ww, wh) = st.canvas.window().size();
            let ms = frame::mouse_now();
            let over = |x: i32, y: i32| frame::over_log(ww, wh, x, y);
            match &mut ev {
                Event::MouseWheel { y, .. } if over(ms.x(), ms.y()) => {
                    ja1front::eventlog::wheel(*y < 0);
                    ja1front::elog!("event log wheel {}", if *y < 0 { "down" } else { "up" });
                    continue;
                }
                Event::MouseButtonDown { x, y, mouse_btn: MouseButton::Left, .. } if st.log_hold == 0
                    && frame::log_bar_at(ww, wh, *x, *y).is_some() => {
                    let (dy, h) = frame::log_bar_at(ww, wh, *x, *y).unwrap();
                    let b = ja1front::eventlog::bar_press(dy, h);
                    match b {
                        Some((o, n, pg)) => ja1front::elog!("event log bar press {} back {} to {} page {}", dy, o, n, pg),
                        None => ja1front::elog!("event log bar press {} thumb", dy),
                    }
                    continue;   // Insert #15789: the log takes the press, the game gets none
                }
                Event::MouseButtonDown { x, y, mouse_btn: MouseButton::Left, .. } if st.log_hold == 0
                    && frame::log_point(ww, wh, *x, *y).and_then(|(_, dy, _, h)| ja1front::eventlog::new_press(dy, h)).is_some() => {
                    ja1front::elog!("event log new press: to the end");
                    continue;   // Insert #15789: the log takes the press, the game gets none
                }
                Event::MouseButtonDown { x, y, mouse_btn: MouseButton::Left, .. } if st.log_hold == 0
                    && frame::log_point(ww, wh, *x, *y).is_some() => {
                    let (dx, dy, _, _) = frame::log_point(ww, wh, *x, *y).unwrap();
                    if let Some(t) = ja1front::eventlog::name_press(dx, dy) {
                        ja1front::elog!("event log merc filter {}", t);
                    }
                    continue;   // Insert #15789: the log takes the press, the game gets none
                }
                Event::MouseMotion { x, y, .. } | Event::MouseButtonUp { x, y, .. } if over(*x, *y) && st.log_hold != 0 => {
                    if !st.log_kept {
                        ja1front::elog!("event log hold kept at {} {}", st.log_last.0, st.log_last.1);
                        st.log_kept = true;
                    }
                    (*x, *y) = st.log_last;
                }
                // Insert #15787 + #15789: over the log the game keeps the pointer's last real place (no edge
                // scroll, map cursor or hover step to the view's top-left), and a press or release on the log
                // never reaches the game (no walk, select or margin warp).
                // Bug 12-04 (the maintainer: the pointer stuck between the log and the portrait frame): no motion at all, not
                // the last real place again. That place can be on the strip beside the map (x 272..275); its
                // margin move (viewmode::margin_mouse, margin_late) put the pointer back at x 271, inside the
                // log, at every move over the log.
                Event::MouseMotion { x, y, .. } if over(*x, *y) => {
                    continue;
                }
                Event::MouseButtonDown { x, y, .. } | Event::MouseButtonUp { x, y, .. } if over(*x, *y) => {
                    continue;
                }
                _ => {}
            }
        }
        match &ev {
            Event::MouseMotion { x, y, .. } if (*x, *y) != (-1, -1) && (*x, *y) != st.log_last => {
                st.log_last = (*x, *y);
                st.log_kept = false;
            }
            Event::MouseButtonDown { x, y, mouse_btn, .. } if (*x, *y) != (-1, -1) => {
                st.log_last = (*x, *y);
                st.log_hold |= 1u8 << (*mouse_btn as u8 & 7);
            }
            Event::MouseButtonUp { mouse_btn, .. } => st.log_hold &= !(1u8 << (*mouse_btn as u8 & 7)),
            _ => {}
        }
        // #81 item ping: the R release ends the held part of the ping in every state (2 s after the press stay).
        // #98 ui_revamp rule 7: the pointer of a held middle button (every motion event, whatever arm takes it).
        if let (Some(h), Event::MouseMotion { x, y, .. }) = (st.mid_hold.as_mut(), &ev) {
            // Insert #15468: a drag counts map pixels (the map zoom), an autoscroll UI canvas pixels.
            if let Some(wd) = frame::wide() {
                h.cur = wd.middle_pixel(st.canvas.window().size(), *x, *y, h.mode);
            }
        }
        if let Event::KeyUp { keycode: Some(Keycode::R), .. } = ev {
            ja1front::cursor::ping_key(&st.e.world, false);
        }
        if keys_wait(&st.map, keys_held(st.play.drag.is_some(), map_press_now, st.right_press.is_some(), matches!(st.play.wait, Some(ja1front::cursor::ClickWait::Hold(_))))) && matches!(ev, Event::KeyDown { .. }) {
            if st.drag_keys.len() < 15 {
                st.drag_keys.push(ev);
            }
            continue;
        }
        // PlayInvExtra? 0x25AD8: no hover during the rest of the sound; a button down ends the wait and counts.
        if st.map.open && st.map.sound_held() {
            match ev {
                Event::MouseMotion { .. } => continue,
                Event::MouseButtonDown { .. } => {
                    st.map.sound_hold_over(true);
                }
                _ => {}
            }
        }
        // #79 card: a key or a mouse button down closes it.
        if matches!(ev, Event::KeyDown { .. } | Event::MouseButtonDown { .. }) {
            st.mark_press = true;
        }
        // Section 8 "Hover": no hover step while a mouse button is held.
        match ev {
            Event::MouseButtonDown { mouse_btn, x, y, .. } => {
                if std::env::var_os("JA1_CLICK_LOG").is_some() {
                    // Plan D part 4 (a): a map point outside the 1.13b view logs as `press at map (VX, VY)`.
                    match game_px(&st.canvas, x, y) {
                        GamePx::Frame(fx, fy) => ja1front::elog!("press at ({}, {})", fx, fy),
                        GamePx::Map(vx, vy) => ja1front::elog!("press at map ({}, {})", vx, vy),
                    }
                }
                st.play.mouse_held = true;
                st.left_held |= mouse_btn == MouseButton::Left;
            }
            Event::MouseButtonUp { mouse_btn, .. } => {
                st.play.mouse_held = false;
                st.left_held &= mouse_btn != MouseButton::Left;
            }
            _ => {}
        }
        // panel.md "Key S: all stat popups": a key, or a mouse button when it comes up, ends them and does nothing
        // else; the game was Locked (clock switch 1) meanwhile.
        if st.stat_keys.is_some() {
            if st.stat_wait.event(&ev) {
                st.stat_keys = None;
                ja1front::elog!("window stat popups end");
                let now = ja1front::dostime::game_ticks(st.start.elapsed());
                st.play.locked_ticks(&mut st.e.world, true, now.saturating_sub(st.ticks_done), false);
                st.ticks_done = now;
            }
            if !matches!(ev, Event::Quit { .. }) {
                continue;
            }
        }
        // panel.md "The switch view": only the mouse buttons act; the mouse stays inside the slot.
        if let Some(sw) = st.switch_ui.as_mut() {
            match ev {
                Event::MouseButtonDown { mouse_btn: MouseButton::Left, x, y, .. } if sw.step == SwStep::Up => {
                    let (px, py) = screen_pixel(&st.canvas, x, y);
                    if let Some(i) = ja1front::panel::switch_at(sw.k, px, py) {
                        st.play.switch_press(&mut st.e.world, sw.k, i);
                        sw.step = SwStep::Press(i);
                    }
                }
                Event::MouseButtonUp { mouse_btn: MouseButton::Left, .. } => {
                    if let SwStep::Press(i) = sw.step {
                        st.play.switch_release(&mut st.e.world, sw.k, i);
                        sw.step = SwStep::Up;
                    }
                }
                Event::MouseButtonDown { mouse_btn: MouseButton::Right, .. } if sw.step == SwStep::Up => {
                    sw.step = SwStep::WaitRight;
                }
                Event::MouseButtonUp { mouse_btn: MouseButton::Right, .. } if sw.step == SwStep::WaitRight => {
                    sw.step = SwStep::Close;
                    sw.t = Instant::now();
                    ja1front::elog!("switch {} closed flags {:?}", sw.k,
                              &st.e.world.soldiers[sw.k as usize * ja1front::soldier::REC + 0x16A..sw.k as usize * ja1front::soldier::REC + 0x16D]);
                }
                Event::MouseMotion { x, y, .. } => {
                    let (px, py) = screen_pixel(&st.canvas, x, y);
                    let (bx, by) = ja1front::panel::slot_origin(sw.k);
                    let (cx, cy) = (px.clamp(bx + 2, bx + 0x2F), py.clamp(by, by + 0x29));
                    if (cx, cy) != (px, py) {
                        warp_frame(&st.sdl.mouse(), &st.canvas, cx, cy);
                    }
                }
                _ => {}
            }
            if !matches!(ev, Event::Quit { .. }) {
                continue;
            }
        }
        // cursor.md "ALL-move": the drag loop reads the right button as a level (below); no hold starts.
        if st.play.drag.is_some() && matches!(ev, Event::MouseButtonDown { mouse_btn: MouseButton::Right, .. } | Event::MouseButtonUp { mouse_btn: MouseButton::Right, .. }) {
            continue;
        }
        // cursor.md "Clicks", right step 3: while the right button is held on the map, each mouse event is a poll
        // of the hold (the left button, the mouse y); the release ends it.
        if let Some((tile, _)) = st.right_press {
            let y = match ev {
                // Plan D part 4 (a): a map point outside the 1.13b view gives its view sum y (`GamePx::sum`), as at the press.
                Event::MouseMotion { x, y, .. } | Event::MouseButtonDown { x, y, .. } | Event::MouseButtonUp { x, y, .. } => {
                    let (_, _, l, t) = ja1front::viewmode::world_window(&st.e.world);
                    Some(game_px(&st.canvas, x, y).sum(l, t).1)
                }
                _ => None,
            };
            if let Event::MouseMotion { xrel, yrel, .. } = ev {
                st.hold_rel = (st.hold_rel.0 + xrel, st.hold_rel.1 + yrel);
            }
            if let Some(py) = y {
                let up = matches!(ev, Event::MouseButtonUp { mouse_btn: MouseButton::Right, .. });
                st.hold_right_up |= up;
                // #80 mod hold_actions: a release moved Right runs the posture with no question, Up the tile's action (the rest as 1.13b).
                let dir = if up && !st.left_held && ja1front::holdhint::actions_on() {
                    ja1front::holdhint::rel_dir(st.hold_rel, frame_size(&st.canvas))
                } else {
                    ja1front::holdhint::Dir::None
                };
                if dir == ja1front::holdhint::Dir::Right {
                    ja1front::elog!("hold action right rel {} {}", st.hold_rel.0, st.hold_rel.1);
                    st.inputs.push(Input::HoldRight { y: py });
                    st.right_press = None;
                    pass.polled = true;
                    continue;
                }
                if dir == ja1front::holdhint::Dir::Up {
                    ja1front::elog!("hold action up rel {} {}", st.hold_rel.0, st.hold_rel.1);
                    st.inputs.push(Input::HoldUp { y: py });
                    st.right_press = None;
                    pass.polled = true;
                    continue;
                }
                if std::env::var_os("JA1_CLICK_LOG").is_some() {
                    ja1front::elog!("hold poll y {} right {}", py, !st.hold_right_up as u8);
                }
                st.inputs.push(Input::Poll { left: st.left_held, right: !st.hold_right_up, y: py });
                // A right release with the left button down: the hold goes on until the left release.
                st.right_press = if st.hold_right_up && !st.left_held { None } else { Some((tile, py)) };
                pass.polled = true;
                continue;
            }
        }
        match ev {
            Event::Quit { .. } if ja1front::exitsave::quit_on() && st.play.wait.is_some() && !st.play.left => {
                // #150 quit_save: Escape ends the open aim or confirm first; the next passes see `closing`.
                st.closing = 1;
                st.inputs.push(Input::Escape);
            }
            Event::Quit { .. } => return LoopFlow::Break,
            // panel.md "Message box": while a box shows on the map, keys and new mouse presses only end it.
            Event::KeyDown { .. } if st.map.open && st.map.box_shown() => {
                // ShowMessage? 0x27C70 reads with KeyOrClick?: byte 0x95DC3 takes the key.
                note_last_key(&ev);
                ja1front::elog!("map box key, last key {}", LAST_KEY.with(|v| v.get()));
                st.map.box_input(BoxInput::Key).unwrap_or_else(|c| fail("message box", c));
            }
            Event::MouseButtonDown { mouse_btn, .. } if st.map.open && st.map.box_shown() => {
                let n = box_button(mouse_btn);
                st.map.box_input(BoxInput::Down(n)).unwrap_or_else(|c| fail("message box", c));
            }
            // The release of a press made while the box showed ends it (the release of the click that opened
            // it goes on to the map).
            Event::MouseButtonUp { mouse_btn, .. } if st.map.open && st.map.box_pressed() => {
                let n = box_button(mouse_btn);
                st.map.box_input(BoxInput::Up(n)).unwrap_or_else(|c| fail("message box", c));
            }
            // #103 guard window rules 2 + 10: Escape and Enter = the exit test (as the 1.13b Enter).
            Event::KeyDown { keycode: Some(Keycode::Escape | Keycode::Return | Keycode::KpEnter), repeat: false, .. }
                if st.map.open && st.gwin.is_some() =>
            {
                ja1front::elog!("guardwin exit test");
                st.map.key(&mut st.e.world, 13).unwrap_or_else(|c| fail("map key", c));
            }
            // Rule 2: a title-row drag moves the window (kept on the canvas); else the mouse place on the island
            // map goes to the guard screen's logic (off the map = no sector).
            Event::MouseMotion { x, y, .. } if st.map.open && st.gwin.is_some() => {
                if let Some(gw) = st.gwin.as_mut() {
                    let c = gw.canvas_px(st.canvas.window().size(), x, y);
                    if let Some((press, from)) = gw.live.drag {
                        gw.live.pos = ja1front::guardwin::drag_to(from, press, c, gw.cv());
                    } else {
                        st.map.track(&mut st.e.world, ja1front::guardwin::map_mouse(ja1front::guardwin::hit(gw.live.pos, c)))
                            .unwrap_or_else(|c| fail("map mouse", c));
                    }
                }
            }
            // Rules 2, 4, 5, 6: title row = drag; GUARDS / SECTOR = the mode only; OK = the exit test; GUARDS mode
            // map press = the 1.13b guard click; SECTOR mode left press = lock the card on that sector; any other
            // press (outside the window too: modal) does nothing.
            Event::MouseButtonDown { mouse_btn: btn @ (MouseButton::Left | MouseButton::Right), x, y, .. }
                if st.map.open && st.gwin.is_some() =>
            {
                let left = btn == MouseButton::Left;
                if let Some(gw) = st.gwin.as_mut() {
                    let c = gw.canvas_px(st.canvas.window().size(), x, y);
                    let h = ja1front::guardwin::hit(gw.live.pos, c);
                    match h {
                        ja1front::guardwin::Hit::Title if left => gw.live.drag = Some((c, gw.live.pos)),
                        ja1front::guardwin::Hit::Button(k @ (0 | 1)) if left => {
                            gw.live.mode = if k == 0 { ja1front::guardwin::Mode::Guards } else { ja1front::guardwin::Mode::Sector };
                            ja1front::elog!("guardwin mode {}", ja1front::guardwin::LABELS[k]);
                        }
                        ja1front::guardwin::Hit::Button(2) if left => {
                            ja1front::elog!("guardwin exit test");
                            st.map.key(&mut st.e.world, 13).unwrap_or_else(|c| fail("map key", c));
                        }
                        ja1front::guardwin::Hit::Map(mx, my) if gw.live.mode == ja1front::guardwin::Mode::Guards => {
                            let buttons = if left { 1 } else { 2 };
                            st.map.track(&mut st.e.world, (mx, my)).unwrap_or_else(|c| fail("map mouse", c));
                            let ms = st.sdl.keyboard().mod_state();
                            st.map.keys = (shift_down(ms), ctrl_down(ms));
                            st.map.click(&mut st.e.world, buttons).unwrap_or_else(|c| fail("map click", c));
                            st.map.warp = None;
                            gw.live.map_down |= buttons;
                            ja1front::elog!("guardwin click {} at {} {}", buttons, mx, my);
                        }
                        ja1front::guardwin::Hit::Map(mx, my) if left => {
                            let s = ja1front::island::sector_at(mx, my);
                            if (0..60).contains(&s) {
                                gw.live.lock = Some(s);
                                ja1front::elog!("guardwin lock {}", s + 1);
                            }
                        }
                        _ => {}
                    }
                }
            }
            Event::MouseButtonUp { mouse_btn: btn @ (MouseButton::Left | MouseButton::Right), x, y, .. }
                if st.map.open && st.gwin.is_some() =>
            {
                let b = if btn == MouseButton::Left { 1 } else { 2 };
                if let Some(gw) = st.gwin.as_mut() {
                    let c = gw.canvas_px(st.canvas.window().size(), x, y);
                    if b == 1 && gw.live.drag.take().is_some() {
                        ja1front::elog!("guardwin at {} {}", gw.live.pos.0, gw.live.pos.1);
                    } else if gw.live.map_down & b != 0 {
                        gw.live.map_down &= !b;
                        st.map.track(&mut st.e.world, ja1front::guardwin::map_mouse(ja1front::guardwin::hit(gw.live.pos, c)))
                            .unwrap_or_else(|c| fail("map mouse", c));
                        st.map.release(&mut st.e.world, b).unwrap_or_else(|c| fail("map release", c));
                    }
                }
            }
            // panel.md "Exit to DOS" (argument 0): Alt-X on the island map or the assignment screen.
            Event::KeyDown { keycode: Some(Keycode::X), keymod, .. }
                if st.map.open && keymod.intersects(Mod::LALTMOD | Mod::RALTMOD) =>
            {
                pass.map_quit = st.map.alt_x(&st.e.world).unwrap_or_else(|c| fail("map", c));
            }
            // #103 map desk rule 5: keys 1 2 3 = SQUAD / TAPPERS / GUARDS, Escape = SELECT.
            Event::KeyDown { keycode: Some(k), .. } if st.map.open && frame::desk_scale().is_some() && st.desk.is_some() && desk_key(k) != 0 => {
                if let Some(d) = st.desk.as_mut() {
                    d.key(desk_key(k));
                    ja1front::elog!("desk tool {}", ja1front::mapdesk::TOOLS[d.tool]);
                }
            }
            // The map view (key M): T / P / G = mode 0 / 1 / 2, Enter = start the day, M or Escape = leave.
            Event::KeyDown { keycode: Some(k), repeat, .. } if st.map.open => {
                let c = map_key_byte(k);
                // Insert #14169 (qol_keys): the held key M that opened the guard screen does not close it again.
                if repeat && st.map.guarding() && matches!(c, 27 | b'M') {
                    continue;
                }
                if st.map.key(&mut st.e.world, c).unwrap_or_else(|c| fail("map key", c)) == ja1front::mapui::Key::Start {
                    pass.start_day = true;
                }
            }
            // Insert #14709 part 3 (qol_keys): a wheel notch = a click on the store's up or down button.
            Event::MouseWheel { y: dy, direction, .. } if st.map.open && dy != 0 => {
                let down = wheel_down(dy, direction);
                if st.map.wheel(&mut st.e.world, down).unwrap_or_else(|c| fail("map wheel", c)) {
                    ja1front::elog!("map wheel {}", if down { 1 } else { -1 });
                }
            }
            // #98 Insert #15468 rule 2: Ctrl + wheel = the map zoom (wheel up = closer), kept on the tile under the
            // pointer (rule 5); the UI scale moves only on the setup row Scale (1.13b does nothing with the wheel).
            Event::MouseWheel { y: dy, direction, mouse_x, mouse_y, .. }
                if st.wide_on && !st.map.open && dy != 0
                    && st.sdl.keyboard().mod_state().intersects(sdl2::keyboard::Mod::LCTRLMOD | sdl2::keyboard::Mod::RCTRLMOD) =>
            {
                if let Some(wd) = frame::wide() {
                    if let Some((z, c)) = zoom_step_at(st.canvas.window().size(), &wd, !wheel_down(dy, direction), Some((mouse_x, mouse_y))) {
                        (st.wide_zoom, st.zoom_corner) = (z, Some(c));
                        keep_map_zoom(z);
                        st.zoom_msg = Some((z, Instant::now()));
                    }
                }
            }
            // #98 ui_revamp rule 7: the wheel over the map (no Ctrl) = one arrow key step up / down, Shift + wheel
            // = left / right (1.13b does nothing with the wheel on the tactical screen).
            Event::MouseWheel { y: dy, direction, .. } if st.wide_on && !st.map.open && dy != 0 && frame::wide().is_some() && st.play.mouse.is_some() => {
                let shift = st.sdl.keyboard().mod_state().intersects(sdl2::keyboard::Mod::LSHIFTMOD | sdl2::keyboard::Mod::RSHIFTMOD);
                let down = wheel_down(dy, direction);
                let scan = match (shift, down) { (false, false) => 0x48, (false, true) => 0x50, (true, false) => 0x4B, (true, true) => 0x4D };
                ja1front::elog!("wide wheel {:#x}", scan);
                st.inputs.push(Input::Arrow(scan));
            }
            Event::MouseMotion { x, y, .. } if st.map.open => {
                st.map.track(&mut st.e.world, screen_pixel(&st.canvas, x, y)).unwrap_or_else(|c| fail("map mouse", c));
            }
            // #103 map desk rule 5: a tool press, a SELECT press on the map and a press on the ground or a plate
            // stay on the desk; a map press with SQUAD / TAPPERS / GUARDS and the START bar go to the map code.
            Event::MouseButtonDown { mouse_btn: btn @ (MouseButton::Left | MouseButton::Right), x, y, .. }
                if st.map.open && frame::desk_scale().is_some() && !st.map.wage_busy() && st.desk.is_some_and(|mut d| {
                    frame::desk_at(st.canvas.window().size(), x, y).is_none_or(|(cx, cy)| d.press(cx, cy, btn == MouseButton::Left) != ja1front::mapdesk::Press::Pass)
                }) =>
            {
                st.desk_ate = true;
                if let (Some(d), Some((cx, cy))) = (st.desk.as_mut(), frame::desk_at(st.canvas.window().size(), x, y)) {
                    match d.press(cx, cy, btn == MouseButton::Left) {
                        ja1front::mapdesk::Press::Tool => {
                            ja1front::sound::screen_button(st.iso, st.exe, 0);
                            ja1front::elog!("desk tool {}", ja1front::mapdesk::TOOLS[d.tool]);
                        }
                        ja1front::mapdesk::Press::Select => ja1front::elog!("desk select {}", d.selected.map_or(0, |s| s + 1)),
                        ja1front::mapdesk::Press::Count { mode, plus } if !st.map.map_held() && !st.map.box_shown() => {
                            let s = d.selected.or((st.e.world.cur_sector < 60).then_some(st.e.world.cur_sector as i32));
                            if let Some((s, (mode, buttons))) = s.and_then(|s| ja1front::mapdesk::count_click(&st.e.world.sector_state, s, mode, plus).map(|c| (s, c))) {
                                ja1front::elog!("desk count {} mode {} buttons {}", s + 1, mode, buttons);
                                st.desk_mode_back.get_or_insert(st.map.mode());
                                st.map.set_mode(mode);
                                st.map.track(&mut st.e.world, ja1front::mapdesk::cell_pixel(s)).unwrap_or_else(|c| fail("map mouse", c));
                                if st.map.day {
                                    *st.map.rng() = ja1front::host::Rng { seed: st.play.host.rng.seed, draws: st.play.host.rng.draws };
                                }
                                let ms = st.sdl.keyboard().mod_state();
                                st.map.keys = (shift_down(ms), ctrl_down(ms));
                                st.map.click(&mut st.e.world, buttons).unwrap_or_else(|c| fail("map click", c));
                                let (t, g) = (ja1front::mapdesk::count_of(&st.e.world.sector_state, s, 0).0, ja1front::mapdesk::count_of(&st.e.world.sector_state, s, 1).0);
                                ja1front::elog!("desk count {} tappers {} guards {} msg {}", s + 1, t, g, st.map.last_click_msg());
                                st.map.warp = None;
                                if st.map.day {
                                    st.play.host.rng.seed = st.map.rng().seed;
                                    st.play.host.rng.draws = st.map.rng().draws;
                                }
                                st.desk_release = Some(buttons);
                            }
                        }
                        _ => {}
                    }
                }
            }
            Event::MouseButtonUp { mouse_btn: MouseButton::Left, x, y, .. } if st.map.open && st.desk_release.is_some() => {
                // Rule 6: the left release of a - / + wood ends the map click's button (right for -).
                st.desk_ate = false;
                st.map.track(&mut st.e.world, screen_pixel(&st.canvas, x, y)).unwrap_or_else(|c| fail("map mouse", c));
                st.map.release(&mut st.e.world, st.desk_release.take().unwrap_or(1)).unwrap_or_else(|c| fail("map release", c));
                st.map.warp = None;
                pass.start_day |= map_kept_keys(&mut st.map, &mut st.e.world, &mut pass.map_quit);
            }
            Event::MouseButtonUp { .. } if st.map.open && st.desk_ate && !st.start_down => st.desk_ate = false,
            Event::MouseButtonDown { mouse_btn: MouseButton::Left, x, y, .. }
                if st.map.open && st.map.start_button_at(screen_pixel(&st.canvas, x, y)) =>
            {
                // The button routine 0x67CD8(7, 1): the press sound, the pressed face while it is held.
                st.start_down = true;
                st.strip_hold = Some(ja1front::pointer::ButtonHold::press(screen_pixel(&st.canvas, x, y)));
                ja1front::sound::screen_button(st.iso, st.exe, 0);
                st.map.start_down = true;
                st.map.redraw(&st.e.world).unwrap_or_else(|c| fail("map", c));
            }
            Event::MouseButtonUp { mouse_btn: MouseButton::Left, .. } if st.map.open && st.start_down => {
                // The start button counts when the button goes up (wherever the mouse is then), after the
                // release sound.
                st.start_down = false;
                st.map.start_down = false;
                hold_end(&st.canvas, st.strip_hold.take());
                ja1front::sound::screen_button(st.iso, st.exe, 1);
                ja1front::elog!("map start button up");
                pass.start_day = true;
                pass.start_button = 1;
            }
            Event::MouseButtonDown { mouse_btn: btn @ (MouseButton::Left | MouseButton::Right), x, y, .. } if st.map.open => {
                let at = screen_pixel(&st.canvas, x, y);
                st.map.track(&mut st.e.world, at).unwrap_or_else(|c| fail("map mouse", c));
                let buttons = if btn == MouseButton::Left { 1 } else { 2 };
                // The day loop's map: the random numbers are play's (one seed for the whole game).
                if st.map.day {
                    *st.map.rng() = ja1front::host::Rng { seed: st.play.host.rng.seed, draws: st.play.host.rng.draws };
                }
                let ms = st.sdl.keyboard().mod_state();
                st.map.keys = (shift_down(ms), ctrl_down(ms));
                st.map.click(&mut st.e.world, buttons).unwrap_or_else(|c| fail("map click", c));
                // The click's own mouse limit holds before its mouse move (one driver state, as in the original);
                // the loop top sets it again for the next frame.
                frame::set_limit(if st.gwin.is_some() { ja1front::mouselimit::FULL } else { st.map.limit });
                if let Some((sx, sy)) = st.map.warp.take() {
                    // strategic.md "The duty menu", Open step 6: the mouse moves.
                    warp_frame(&st.sdl.mouse(), &st.canvas, sx, sy);
                }
                if st.map.day {
                    st.play.host.rng.seed = st.map.rng().seed;
                    st.play.host.rng.draws = st.map.rng().draws;
                }
            }
            Event::MouseButtonUp { mouse_btn: MouseButton::Left, x, y, .. } if st.map.open => {
                st.map.track(&mut st.e.world, screen_pixel(&st.canvas, x, y)).unwrap_or_else(|c| fail("map mouse", c));
                st.map.release(&mut st.e.world, 1).unwrap_or_else(|c| fail("map release", c));
                frame::set_limit(if st.gwin.is_some() { ja1front::mouselimit::FULL } else { st.map.limit });
                if let Some((sx, sy)) = st.map.warp.take() {
                    warp_frame(&st.sdl.mouse(), &st.canvas, sx, sy);
                }
                pass.start_day |= map_kept_keys(&mut st.map, &mut st.e.world, &mut pass.map_quit);
            }
            Event::MouseButtonUp { mouse_btn: MouseButton::Right, .. } if st.map.open => {
                st.map.release(&mut st.e.world, 2).unwrap_or_else(|c| fail("map release", c));
                pass.start_day |= map_kept_keys(&mut st.map, &mut st.e.world, &mut pass.map_quit);
            }
            ref b if map_eats_button(b, st.map.open) => {}
            // cursor.md "Clicks": Escape answers an open aim or confirm; else it stops the selected merc
            // (section 8 "Quit"; there is no quit key: Alt-X asks "Exit to DOS?" first).
            // panel.md "Pause (key P) and the clock": while paused, a mouse press only ends the pause; a key: tactkeys.
            Event::MouseButtonDown { .. } if !st.play.left && st.play.pause.paused && st.play.wait.is_none() => {
                st.inputs.push(Input::Other)
            }
            // #107 part 5 (mod event_log): Escape with a merc filter on and nothing else open = all lines again
            // (the key does not reach the game).
            Event::KeyDown { keycode: Some(Keycode::Escape), .. } if key_way(true, st.play.left, st.play.wait.is_some()) == KeyWay::Tactical
                && ja1front::eventlog::shown() && ja1front::eventlog::clear_merc() => {
                ja1front::elog!("event log merc filter off (Esc)");
            }
            // #98 Insert #15468 rules 2 + 3: with the wide canvas PgUp = zoom out, PgDn = closer, kept on the
            // centre tile; the 1.13b view modes (opt_onscreen) no longer change by these keys.
            Event::KeyDown { keycode: Some(k @ (Keycode::PageUp | Keycode::PageDown)), keymod, .. }
                if st.wide_on && !st.map.open && frame::wide().is_some() && !keymod.intersects(Mod::LALTMOD | Mod::RALTMOD | Mod::LCTRLMOD | Mod::RCTRLMOD)
                    && key_way(false, st.play.left, st.play.wait.is_some()) == KeyWay::Tactical => {
                if let Some(wd) = frame::wide() {
                    if let Some((z, c)) = zoom_step_at(st.canvas.window().size(), &wd, k == Keycode::PageDown, None) {
                        (st.wide_zoom, st.zoom_corner) = (z, Some(c));
                        keep_map_zoom(z);
                        st.zoom_msg = Some((z, Instant::now()));
                    }
                }
            }
            // world_load.md section 8 "Click": while an aim or a confirm is open, other keys do nothing.
            Event::KeyDown { keycode, .. } if key_way(keycode == Some(Keycode::Escape), st.play.left, st.play.wait.is_some()) == KeyWay::Escape => st.inputs.push(Input::Escape),
            // Mod burst (Insert #16342 part 1): key B changes the mode of the gun while the aim is open.
            Event::KeyDown { keycode: Some(Keycode::B), keymod, .. } if !st.play.left && ja1logic::guns::bursts_on()
                && matches!(st.play.wait, Some(ja1front::cursor::ClickWait::Aim { .. }))
                && !keymod.intersects(Mod::LCTRLMOD | Mod::RCTRLMOD | Mod::LALTMOD | Mod::RALTMOD | Mod::LSHIFTMOD | Mod::RSHIFTMOD) => {
                st.inputs.push(Input::Burst);
            }
            Event::KeyDown { keycode, .. } if key_way(keycode == Some(Keycode::Escape), st.play.left, st.play.wait.is_some()) == KeyWay::Swallow => {}
            // TacticalKeyHandler 0x13490: the rules are in tactkeys::route (keyhandler_diff).
            Event::KeyDown { keycode: Some(k), keymod, .. } if key_way(k == Keycode::Escape, st.play.left, st.play.wait.is_some()) == KeyWay::Tactical => {
                use ja1front::tactkeys::{self, Route};
                let Some((first, second)) = dos_key_of(k, keymod) else { continue };
                let g = window_gates(&st.e.world, st.play.pause.paused, ja1front::restorelist::can_restore(st.play.day.save_dir.as_deref()));
                if tactkeys::clears_marks(g.mode) {
                    st.e.world.update.spotted = 0x40;
                    st.e.world.update.view_tile = 0xC41;
                }
                let route = tactkeys::route(first, second, &g);
                ja1front::elog!("window key {:#x} {:#x} route {:?}", first, second, route);
                let fan67 = ja1logic::fanfix::on(67);
                if route.back_fan(fan67) {
                    ja1front::play::Session::new(&mut st.e.world, &mut st.play.host).cursor_back();
                }
                if route.strip_reload(fan67) {
                    // F67: the strip reload after the box ends a squad lost shade (strips.rs).
                    ja1front::strips::clear_lost_shade();
                }
                match route {
                    // #123 mod burst (Insert #16242 part 4): plain B with an Uzi in the hand = single or burst; else the
                    // marks key below (Input::Burst does both).
                    Route::None if k == Keycode::B && ja1logic::guns::bursts_on()
                        && !keymod.intersects(Mod::LCTRLMOD | Mod::RCTRLMOD | Mod::LALTMOD | Mod::RALTMOD | Mod::LSHIFTMOD | Mod::RSHIFTMOD) => {
                        st.inputs.push(Input::Burst);
                    }
                    // #79 merc marks (mod on): B = the next place, Shift+B = show / hide (1.13b: no action, #79
                    // c14249; Ctrl+B stays the debug toggle).
                    Route::None if k == Keycode::B && ja1front::panel::spotted_eye_on()
                        && !keymod.intersects(Mod::LCTRLMOD | Mod::RCTRLMOD | Mod::LALTMOD | Mod::RALTMOD) => {
                        ja1front::elog!("{}", ja1front::panel::marks_key(keymod.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD)));
                    }
                    // #81 item ping (mod on): R rings the seen ground items (1.13b: no arm for R).
                    Route::None if k == Keycode::R && ja1front::cursor::item_ping_on()
                        && !keymod.intersects(Mod::LCTRLMOD | Mod::RCTRLMOD | Mod::LALTMOD | Mod::RALTMOD) => {
                        if ja1front::cursor::ping_key(&st.e.world, true) {
                            ja1front::elog!("{}", ja1front::cursor::ping_report(&st.e.world));
                        }
                    }
                    // #107 event log (mod on): plain J shows / hides the log window (1.13b: no arm for J).
                    Route::None if k == Keycode::J && ja1front::eventlog::on()
                        && !keymod.intersects(Mod::LCTRLMOD | Mod::RCTRLMOD | Mod::LALTMOD | Mod::RALTMOD | Mod::LSHIFTMOD | Mod::RSHIFTMOD) => {
                        ja1front::elog!("{}", ja1front::eventlog::toggle_key());
                    }
                    // #82 help card (switch on): plain H opens it (1.13b: no arm for H, helpcard.rs).
                    // Insert #15806 part 3: help card off = the MODS page alone while a mod owns a MODS-only row.
                    Route::None if k == Keycode::H && (ja1front::helpcard::help_card_on() || ja1front::helpcard::mods_alone())
                        && !keymod.intersects(Mod::LCTRLMOD | Mod::RCTRLMOD | Mod::LALTMOD | Mod::RALTMOD | Mod::LSHIFTMOD | Mod::RSHIFTMOD) => {
                        pass.open_help = true;
                    }
                    Route::None => {}
                    Route::EndPause | Route::EndCompress => st.inputs.push(Input::Other),
                    Route::AskQuit => pass.ask_quit = true,
                    Route::QuickSave => pass.quick_key = Some(true),
                    Route::QuickRestore => pass.quick_key = Some(false),
                    Route::Debug(code) => st.inputs.push(Input::Debug(code)),
                    // SelectMerc gets the Alt latch 0x284F20 (TacticalKeyHandler 0x136A8 / 0x136BD), which the key
                    // flag step 0x1409B writes after the key: the Alt state of the previous pass, not of this key.
                    Route::Merc(n) => {
                        let alt = st.play.key_latches.alt;
                        ja1front::elog!("window merc {} alt {}", n, alt as u8);
                        st.inputs.push(Input::Merc(n, alt))
                    }
                    Route::SeesLine => st.inputs.push(Input::SeesLine),
                    Route::Options => pass.open_opt = true,
                    Route::Arrow(scan) => st.inputs.push(Input::Arrow(scan)),
                    Route::View(n) => st.inputs.push(Input::View(n)),
                    Route::ForceTurn => st.inputs.push(Input::ForceTurn),
                    // #83 enemy_row (Insert #14410 todo 2, mod on, view modes 1 + 2): Shift+Enter steps through the
                    // grey sockets (row order, wrapping), centres the view on the enemy's last known tile and shows
                    // its card; no grey socket = nothing. 1.13b reads Shift+Enter as Enter (#83 c14517), so with
                    // the row off it stays Enter.
                    Route::NextEnemy if matches!(k, Keycode::Return | Keycode::KpEnter)
                        && keymod.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD) && ja1front::enemyrow::on()
                        && matches!(st.e.world.opt_onscreen, 1 | 2) => {
                        let rows = st.screen.enemy_track.entries(&st.e.world.soldiers);
                        if let Some(i) = ja1front::enemyrow::next_grey(&rows, st.row_grey_last) {
                            let t = ja1front::enemyrow::target_tile(&rows[i], &st.e.world.soldiers);
                            ja1front::elog!("enemy row shift enter {} slot {} tile {}", i, rows[i].slot, t);
                            st.row_grey_last = Some(rows[i].slot);
                            st.row_show = Some((rows[i].slot, ja1front::dostime::Instant::now(), false));
                            st.inputs.push(Input::ViewTo(t));
                        }
                    }
                    // Enter = NextEnemy as 1.13b; with enemy_row on (view modes 1 + 2) the enemy it picks also gets
                    // the card + frame (enemyrow::enter_pick reads the world before the key: no write).
                    Route::NextEnemy => {
                        if ja1front::enemyrow::on() && matches!(st.e.world.opt_onscreen, 1 | 2) {
                            let w = &st.e.world;
                            if let Some(s) = ja1front::enemyrow::enter_pick(&w.soldiers, w.selected, w.update.focus_last, w.update.follow_all, w.update.sees_slot) {
                                st.row_show = Some((s, ja1front::dostime::Instant::now(), false));
                            }
                        }
                        st.inputs.push(Input::NextEnemy)
                    }
                    Route::Escape => {
                        ja1front::elog!("key escape");
                        st.inputs.push(Input::Escape);
                    }
                    Route::NextMerc => st.inputs.push(Input::NextMerc),
                    Route::Volume(c) => {
                        ja1front::elog!("window volume key {}", c as char);
                        st.inputs.push(Input::Volume(c))
                    }
                    Route::Abort => pass.ask_abort = true,
                    Route::Compress | Route::NoCompress => st.inputs.push(Input::Compress),
                    Route::EndTurn => st.inputs.push(Input::EndTurn),
                    Route::CursorBack => {}
                    Route::Inventory => pass.open_inv = true,
                    Route::SayAgain => st.inputs.push(Input::SayAgain),
                    Route::Map => pass.open_map = true,
                    Route::Pause => st.inputs.push(Input::Pause),
                    Route::StatPopups => {
                        st.stat_wait = WindowWaitKey::new();
                        ja1front::elog!("window stat popups");
                        st.stat_keys = Some(ja1front::screen::key_s(&st.e.world.soldiers, &mut st.play.cursor.over_map));
                        pointer_visible(true);
                        ja1front::elog!("window stat popups pointer {}", POINTER_ON.with(|v| v.get()).unwrap_or(false) as u8);
                    }
                    Route::Traverse => pass.ask_trav = Some((ja1front::strips::TRAV_KEY_CORNER, true)),
                    Route::Version => st.inputs.push(Input::Version),
                    Route::Swap => st.inputs.push(Input::Swap),
                    Route::Popup => st.inputs.push(Input::Popup),
                }
            }
            Event::KeyDown { keycode: Some(Keycode::X), keymod, .. } if keymod.intersects(Mod::LALTMOD | Mod::RALTMOD) => {
                pass.ask_quit = true;
            }
            Event::KeyDown { keycode: Some(Keycode::M), .. } => pass.open_map = true,
            Event::MouseButtonDown { .. } if !st.play.left && st.e.world.update.time_compress != 0 => st.inputs.push(Input::Other),
            // After the sector was left the arrows move the view at once; it goes into the world (view_x /
            // view_y) so that op 99 focus (world_load.md section 8 "Focus") knows what the window shows.
            Event::KeyDown { keycode: Some(k @ (Keycode::Left | Keycode::Right | Keycode::Up | Keycode::Down)), .. } => {
                let (cols, rows, _, _) = ja1front::viewmode::world_window(&st.e.world);
                match k {
                    Keycode::Left => st.c0 = (st.c0 - 1).max(0),
                    Keycode::Right => st.c0 = (st.c0 + 1).min(56 - cols),
                    Keycode::Up => st.r0 = (st.r0 - 1).max(0),
                    _ => st.r0 = (st.r0 + 1).min(56 - rows),
                }
                st.e.world.view_x = st.c0 * 16;
                st.e.world.view_y = st.r0 * 14;
            }
            Event::Window { win_event: sdl2::event::WindowEvent::Leave, .. } if ja1front::dosmouse::leave_counts(frame::dos_captured()) => {
                // over_map stays as the last hover step left it: the pass's off-map step (off_map) does the
                // unlight, the name and over_map = 0 in the same frame (TacticalKeyHandler 0x13490).
                st.play.set_mouse(None);
                st.play.mouse_out = true;
                pointer_visible(true);
            }
            Event::MouseMotion { x, y, .. } => {
                // The bar area under the mouse gets the hover frame (panel.md "hover slot").
                let g = game_px(&st.canvas, x, y);
                let (px, py) = g.frame_or_out();
                // The enemies' turn: no MousePoll? runs, so a move does not count and op 157 puts the mouse back.
                if st.play.host.mouse_hold && st.e.world.combat != 0 {
                    continue;
                }
                // TacticalKeyHandler 0x134A0: with 0x92DCC at 0 (an enemy acts in an interrupt too) no MousePoll? runs.
                if !ja1front::slotmouse::pass_runs(st.e.world.update.screen_drawn) {
                    continue;
                }
                // Insert #14397 todo 1: a late desktop event on the strip beside the map (made before the margin
                // move) is dropped, and the mouse goes to the margin place again.
                if let Some((mx, my)) = margin_late_at(&st.e.world, st.margin_wait, px, py).filter(|_| !st.from_log) {
                    ja1front::elog!("margin late {} {} to {} {}", px, py, mx, my);
                    warp_frame(&st.sdl.mouse(), &st.canvas, mx, my);
                    continue;
                }
                // AimLoop 0x1D744 (0x682AC): while the aim waits, the mouse cannot leave its place.
                if matches!(st.play.wait, Some(ja1front::cursor::ClickWait::Aim { .. })) {
                    if g != st.play.mouse_px {
                        let (ax, ay) = st.play.mouse_px.frame_or_out();
                        warp_frame(&st.sdl.mouse(), &st.canvas, ax, ay);
                    }
                    continue;
                }
                st.play.mouse_px = g;
                st.play.mouse_out = false;
                // panel.md "Clicks on the bottom strip": while an item waits on the cursor under the panel
                // (cursor_drop), the mouse stays inside x 1..318, y 190..197.
                if st.e.world.inv.cursor_drop != 0 && px >= 0 {
                    let (cx, cy) = (px.clamp(1, 318), py.clamp(190, 197));
                    if (cx, cy) != (px, py) {
                        warp_frame(&st.sdl.mouse(), &st.canvas, cx, cy);
                    }
                }
                let at = spot_px(&st.e.world.soldiers, g, vw_now(&st.e.world).0, vw_now(&st.e.world).1, st.e.world.opt_onscreen);
                st.play.slot_pt = if let Spot::View(..) = at { None } else { Some((px, py)) };
                st.play.slots_moved(&mut st.e.world);
                st.screen.hover = ja1front::screen::bar_hover(st.play.slots.hover);
                // cursor.md: over the map the system pointer is hidden and the tile cursor shows the mouse
                // tile; outside it the pointer is back. Over the map each pass runs a hover step (section 8).
                if let Spot::View(vx, vy) = at {
                    st.play.set_mouse(Some(map_tile(&st.e.world, st.c0, st.r0, vx, vy)));
                } else {
                    // 0x143AD: the mouse leaves the map.
                    if st.play.mouse.is_some() && ja1front::pointer::leave_hides(st.e.world.opt_onscreen, st.e.world.view_h == 14 * 13) {
                        pointer_left(true);
                    }
                    st.play.set_mouse(None);
                }
                pointer_visible(ja1front::pointer::tactical_pointer_shows(st.play.mouse.is_some(), st.e.world.held[0], st.play.host.mouse_hold, st.e.world.combat));
                let m = sdl2::keyboard::Mod::LSHIFTMOD | sdl2::keyboard::Mod::RSHIFTMOD;
                let ms = st.sdl.keyboard().mod_state();
                st.play.shift_alt = (ms.intersects(m) || ja1front::uirevamp::sneak_shift(st.play.cursor.mode),
                                  ms.intersects(sdl2::keyboard::Mod::LALTMOD | sdl2::keyboard::Mod::RALTMOD));
            }
            // #98 ui_revamp rule 7: a middle press on the map (the sector part) starts a drag or an autoscroll
            // (1.13b does nothing with the middle button). Not with the island map open.
            Event::MouseButtonDown { mouse_btn: MouseButton::Middle, x, y, .. }
                if st.wide_on && !st.map.open && frame::wide_map_at(st.canvas.window().size(), x, y).is_some() =>
            {
                if let Some(wd) = frame::wide() {
                    let mode = ja1front::uirevamp::middle_mode();
                    let c = wd.middle_pixel(st.canvas.window().size(), x, y, mode);
                    let tile0 = (st.e.world.view_x / ja1front::uirevamp::TILE_W, st.e.world.view_y / ja1front::uirevamp::TILE_H);
                    ja1front::elog!("wide middle {:?} at {} {} tile {} {}", mode, c.0, c.1, tile0.0, tile0.1);
                    st.mid_hold = Some(ja1front::uirevamp::MiddleHold::press(mode, c, tile0));
                }
            }
            Event::MouseButtonUp { mouse_btn: MouseButton::Middle, .. } if st.mid_hold.is_some() => {
                st.mid_hold = None;
                ja1front::elog!("wide middle up");
            }
            // Insert #14170 (qol_keys): a middle click on a portrait selects the merc as a left click does and
            // centres the view on them (1.13b does nothing with the middle button); Insert #14362 middle_click
            // `centre` = centre only.
            Event::MouseButtonDown { mouse_btn: MouseButton::Middle, x, y, .. } if !st.play.left && ja1front::cursor::qol_keys_on() => {
                let (px, py) = screen_pixel(&st.canvas, x, y);
                if let Spot::Slot(k) = spot(&st.e.world.soldiers, px, py, vw_now(&st.e.world).0, vw_now(&st.e.world).1, st.e.world.opt_onscreen) {
                    st.inputs.extend(ja1front::play::middle_face_inputs(k, ja1front::cursor::middle_centre_only(), st.e.world.selected));
                }
            }
            // #97 Insert #14955 (menu_bar + enemy_row): a left press on a strip socket goes no further (the game sees
            // neither the press nor the release); at the release the view centres on the enemy (red) or on its last
            // known tile (grey). Not with an item in the hand, in a wait, with the map open or in the enemies' turn.
            Event::MouseButtonDown { mouse_btn: MouseButton::Left, x, y, .. }
                if !st.play.left && st.play.wait.is_none() && st.e.world.held[0] == 0 && !st.map.open
                    && ja1front::slotmouse::pass_runs(st.e.world.update.screen_drawn)
                    && row_target(st.screen, &st.e.world, screen_pixel(&st.canvas, x, y)).is_some() => {
                st.row_press = row_target(st.screen, &st.e.world, screen_pixel(&st.canvas, x, y));
                ja1front::elog!("enemy row press tile {}", st.row_press.unwrap_or(-1));
            }
            Event::MouseButtonUp { mouse_btn: MouseButton::Left, .. } if st.row_press.is_some() => {
                if let Some(t) = st.row_press.take() {
                    ja1front::elog!("enemy row view to {}", t);
                    st.inputs.push(Input::ViewTo(t));
                }
            }
            Event::MouseButtonDown { mouse_btn: MouseButton::Left, x, y, .. } if !st.play.left => {
                // Plan D part 4 (a): a map point outside the 1.13b view has no frame pixel (no strip or slot takes
                // it); `spot_px` gives its view pixel.
                let g = game_px(&st.canvas, x, y);
                let (px, py) = g.frame_or_out();
                pointer_left(false);
                // The step of 0x14308 + 0x143CA comes before the press tests of the same pass.
                let (px, py) = if st.play.wait.is_none() && ja1front::slotmouse::pass_runs(st.e.world.update.screen_drawn) {
                    margin_to(&st.e.world, st.play.cursor.over_map != 0 || st.from_log, px, py).unwrap_or((px, py))
                } else {
                    (px, py)
                };
                // 0x141EC: in the enemies' turn the handler returns before the ButtonAt? tests of 0x14530..0x14600,
                // so a strip button shows no pressed face, plays no sound and does nothing.
                let strip_takes = ja1front::slotmouse::pass_runs(st.e.world.update.screen_drawn);
                st.turn_press |= !strip_takes;
                // panel.md "Clicks on the top strip": a button that reacts shows its pressed face until the
                // left button is up; the action follows on release.
                if let Some(i) = ja1front::menubar::strip_button_at(px, py).filter(|_| strip_takes) {
                    if let Some(a) = ja1front::strips::button_action(i, &strip_click_env(&st.e.world)) {
                        ja1front::elog!("strip press {}", i);
                        st.screen.pressed = Some(i);
                        st.strip_hold = Some(ja1front::pointer::ButtonHold::press((px, py)));
                        // sound.md "Button sounds": the press sound with the pressed face.
                        st.play.host.sound.button(0);
                        st.strip_action = Some(a);
                        continue;
                    }
                }
                // panel.md "Clicks on the top strip": the sector box (286, 3, 306, 11) pauses the game.
                if strip_takes && (286..=306).contains(&px) && (3..=11).contains(&py) {
                    ja1front::elog!("sector box press");
                    st.inputs.push(Input::Pause);
                    continue;
                }
                let g = if g.frame().is_some() { GamePx::Frame(px, py) } else { g };
                let at = spot_px(&st.e.world.soldiers, g, vw_now(&st.e.world).0, vw_now(&st.e.world).1, st.e.world.opt_onscreen);
                // panel.md "Clicks on the bottom strip": mouse y 182..198 is the strip of the selected merc.
                if at == Spot::None && (182..=198).contains(&py) {
                    let ctrl = st.sdl.keyboard().mod_state().intersects(Mod::LCTRLMOD | Mod::RCTRLMOD);
                    st.inputs.push(Input::Strip { x: px, y: py, right: false, ctrl });
                    continue;
                }
                // 0x141EC: in the enemies' turn no press reaches SlotMouse.
                st.held = popup_press(&st.e.world.soldiers, st.screen.hover, at).filter(|_| ja1front::slotmouse::pass_runs(st.e.world.update.screen_drawn));
                match at {
                    // A click on a portrait chooses that merc (the same as its number key).
                    Spot::Slot(k) => st.inputs.push(Input::Portrait(
                        k, st.sdl.keyboard().mod_state().intersects(Mod::LALTMOD | Mod::RALTMOD))),
                    // The bar area: the stat popup (held) or nothing; the inventory popup is not ported yet.
                    Spot::Bars(_) | Spot::None => {}
                    Spot::View(vx, vy) => {
                        let m = st.sdl.keyboard().mod_state();
                        let shift = m.intersects(sdl2::keyboard::Mod::LSHIFTMOD | sdl2::keyboard::Mod::RSHIFTMOD)
                            || ja1front::uirevamp::sneak_shift(st.play.cursor.mode);
                        let alt = m.intersects(Mod::LALTMOD | Mod::RALTMOD);
                        let tile = map_tile(&st.e.world, st.c0, st.r0, vx, vy);
                        // The overview mouse step's left press also runs Walk (panel.md step 6).
                        if st.play.wait.is_none() && (st.play.cursor.mode == 1 || st.e.world.opt_onscreen == 0) {
                            // cursor.md "Drag to an edge": the walk or the drag follows at the release.
                            // UseItemAt 0x1D9B8: only a tile with no merc reaches the loop; a merc is selected at the press.
                            st.play.cursor = st.screen.cursor;
                            let walks = st.play.press_walks(&mut st.e.world, tile, shift, alt);
                            st.screen.cursor = st.play.cursor;
                            ja1front::elog!("left press {} walks {}", tile, walks as u8);
                            ja1front::elog!("press shift {}", shift as u8);
                            if walks {
                                st.play.drag_press(tile, g.sum(ja1front::viewmode::world_window(&st.e.world).2, ja1front::viewmode::world_window(&st.e.world).3), shift, alt, st.play.cursor.value, st.play.cursor.tile);
                            } else {
                                st.inputs.push(Input::Click { tile, shift, alt });
                                st.map_press = st.e.world.opt_onscreen != 0;
                                st.ov_press = st.e.world.opt_onscreen == 0;
                            }
                        } else {
                            st.map_press = st.play.wait.is_none() && st.e.world.opt_onscreen != 0;
                            st.inputs.push(Input::Click { tile, shift, alt });
                        }
                        if st.map_press {
                            ja1front::elog!("map press hold 1");
                        }
                    }
                }
            }
            // cursor.md "Clicks", right button over the map with the left button up: the hold starts (its polls
            // and its release come above).
            Event::MouseButtonDown { mouse_btn: MouseButton::Right, x, y, .. } if !st.play.left => {
                // Plan D part 4 (a): a map point outside the 1.13b view has no frame pixel (no strip or slot takes
                // it); `spot_px` gives its view pixel.
                let g = game_px(&st.canvas, x, y);
                let (px, py) = g.frame_or_out();
                // Live in the original (issue #31): as with a left press, the pointer comes back on rows 196..199 of mode 3.
                pointer_left(false);
                let (px, py) = if st.play.wait.is_none() && ja1front::slotmouse::pass_runs(st.e.world.update.screen_drawn) {
                    margin_to(&st.e.world, st.play.cursor.over_map != 0 || st.from_log, px, py).unwrap_or((px, py))
                } else {
                    (px, py)
                };
                let g = if g.frame().is_some() { GamePx::Frame(px, py) } else { g };
                let at = spot_px(&st.e.world.soldiers, g, vw_now(&st.e.world).0, vw_now(&st.e.world).1, st.e.world.opt_onscreen);
                // panel.md "The switch view": the right button on a merc slot.
                if let (Spot::Slot(k) | Spot::Bars(k), false) = (at, st.left_held) {
                    if st.play.wait.is_none() && ja1front::screen::switch_can_open(&st.e.world, k) {
                        st.switch_ui = Some(SwitchUi { k, step: SwStep::Open, t: Instant::now() });
                        ja1front::elog!("switch {} open", k);
                    }
                    continue;
                }
                if at == Spot::None && (182..=198).contains(&py) && !st.left_held {
                    st.inputs.push(Input::Strip { x: px, y: py, right: true, ctrl: false });
                }
                if let (Spot::View(vx, vy), false) = (at, st.left_held) {
                    let tile = map_tile(&st.e.world, st.c0, st.r0, vx, vy);
                    let m = st.sdl.keyboard().mod_state();
                    let shift = m.intersects(sdl2::keyboard::Mod::LSHIFTMOD | sdl2::keyboard::Mod::RSHIFTMOD);
                    let alt = m.intersects(Mod::LALTMOD | Mod::RALTMOD);
                    // Plan D part 4 (a): a map point gives the view sum place (`GamePx::sum`).
                    let py = g.sum(ja1front::viewmode::world_window(&st.e.world).2, ja1front::viewmode::world_window(&st.e.world).3).1;
                    st.right_press = Some((tile, py));
                    st.hold_right_up = false;
                    st.inputs.push(Input::RHold { tile, shift, alt, y: py });
                    st.hold_rel = (0, 0);
                    if ja1front::holdhint::hint_on() {
                        st.hint_hold = Some(((px, py), ja1front::dostime::Instant::now()));
                        st.hint_canvas = frame::canvas_of(st.canvas.window().size(), x, y);
                        st.hint_shown = false;
                    }
                }
            }
            Event::MouseButtonUp { mouse_btn: MouseButton::Left, .. } => {
                if st.held.take().is_some() {
                    // panel.md "Other users of Lock": the hold Locked the game (clock switch 1) meanwhile.
                    let now = ja1front::dostime::game_ticks(st.start.elapsed());
                    st.play.locked_ticks(&mut st.e.world, true, now.saturating_sub(st.ticks_done), false);
                    st.ticks_done = now;
                }
                if st.screen.pressed.take().is_some() {
                    hold_end(&st.canvas, st.strip_hold.take());
                    st.play.host.sound.button(1);
                }
                match st.strip_action.take() {
                    Some(StripAction::EndTurn) => st.inputs.push(Input::EndTurn),
                    Some(StripAction::Inventory) => pass.open_inv = true,
                    Some(StripAction::Map) => pass.open_map = true,
                    // #97 mod menu_bar: the ABORT place is MENU.
                    Some(StripAction::Abort) if ja1front::menubar::on() => pass.open_menu = true,
                    Some(StripAction::Abort) => pass.ask_abort = true,
                    Some(StripAction::Options) => pass.open_opt = true,
                    Some(StripAction::Traverse) => pass.ask_trav = Some((ja1front::strips::trav_button_corner(), false)),
                    Some(StripAction::Nothing) | None => {}
                }
            }
            _ => {}
        }
    }
    // TacticalKeyHandler 0x14308 + 0x143CA: no rest for the mouse on the strip beside the map.
    if ja1front::slotmouse::rest_pass_runs([st.map.open, st.play.left, st.play.wait.is_some(), st.play.drag.is_some(), st.switch_ui.is_some(),
                                              st.stat_keys.is_some(), st.held.is_some(), st.right_press.is_some(), st.left_held,
                                              st.play.pause.paused], st.e.world.update.screen_drawn)
    {
        let ms = frame::mouse_now();
        let (px, py) = screen_pixel(&st.canvas, ms.x(), ms.y());
        // (the mouse state of SDL holds a late event too: the motion step above drops it and moves the mouse back)
        let late = margin_late_at(&st.e.world, st.margin_wait, px, py).is_some() && !st.from_log;
        if let Some((nx, ny)) = margin_to(&st.e.world, st.play.cursor.over_map != 0 || st.from_log, px, py).filter(|_| !late) {
            ja1front::elog!("margin mouse {} {}", nx, ny);
            warp_frame(&st.sdl.mouse(), &st.canvas, nx, ny);
            st.margin_wait = Some(((nx, ny), ja1front::dostime::Instant::now()));
        }
    }
    // cursor.md "Clicks", right step 3: the original polls the mouse all the time while the right button is
    // held, so a frame with no mouse event is one poll too.
    if let (Some((_, y)), false) = (st.right_press, pass.polled) {
        st.inputs.push(Input::Poll { left: st.left_held, right: !st.hold_right_up, y });
    }
    // panel.md "The guide's and Brenda's balloons": the guide's quote of a map click over the island map.
    if st.map.open {
        let said = st.map.take_said();
        if quotes_wait(&said) {
            let base = st.map.shown().to_vec();
            for (op, a) in said {
                let sub = ja1front::ctlpanel::sub_byte(st.e.world.update.opt_step_text);
                if op == 328 {
                    let under = st.map.fire_base.take().unwrap_or_else(|| base.clone());
                    let p = a.get(3).copied().unwrap_or(0);
                    let pr = st.e.world.profiles.get(p as usize * 0x5A..p as usize * 0x5A + 10).unwrap_or(&[]);
                    let nick: Vec<u8> = pr.iter().copied().take_while(|&b| b != 0).collect();
                    if !fire_balloon(st.iso, st.exe, &a, &nick, sub, &under, &st.map.pal, &mut st.canvas, &mut st.tex, &mut st.events) {
                        return LoopFlow::Break;
                    }
                    continue;
                }
                if !guide_balloon(st.iso, st.exe, op, &a, sub, &base, false, &st.map.pal, &mut st.canvas, &mut st.tex, &mut st.events) {
                    return LoopFlow::Break;
                }
            }
            st.ticks_done = ja1front::dostime::game_ticks(st.start.elapsed());
            // The balloon's waits read the release of the map press (SpeechBalloon? WaitLeftUp), so the map's own
            // WaitLeftUp / WaitRightUp after the quote (0x43A8F) finds the button up and ends at once: a button
            // that is up now ends the map hold (else the next press only ended the hold).
            let ms = frame::mouse_now();
            if !ms.left() {
                let b = st.desk_release.take().unwrap_or(1);
                st.desk_ate = false;
                if st.map.map_held() {
                    st.map.release(&mut st.e.world, b).unwrap_or_else(|c| fail("map release", c));
                }
            }
            if !ms.right() && st.map.map_held() {
                st.map.release(&mut st.e.world, 2).unwrap_or_else(|c| fail("map release", c));
            }
        }
    }
    LoopFlow::Next
}

/// #97 Insert #14955 (menu_bar + enemy_row): the target tile of the strip socket under screen pixel `p` (view modes 1
/// and 2, as the row's drawing).
#[cfg(feature = "gui")]
fn row_target(screen: &ja1front::screen::Screen, w: &ja1front::world::World, p: (i32, i32)) -> Option<i32> {
    if !ja1front::enemyrow::in_strip() || !matches!(w.opt_onscreen, 1 | 2) {
        return None;
    }
    let rows = screen.enemy_track.entries(&w.soldiers);
    ja1front::enemyrow::socket_at(&rows, ja1front::enemyrow::Place::STRIP, p.0, p.1).map(|e| ja1front::enemyrow::target_tile(&e, &w.soldiers))
}
