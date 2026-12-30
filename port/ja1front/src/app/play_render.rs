use std::time::Duration;

use sdl2::event::Event;

use ja1front::screen::{spot_px, Spot};

use crate::app::gfx::{
    blit_canvas, cut_rect, fade_show8, frame_size, pointer_left, pointer_visible, CanvasCard,
    Outside, Show, SwStep,
};
use crate::app::keys::window_gates;
use crate::app::play_state::{LoopFlow, PassFlags, PlayWin, ZOOM_MSG_MS};
use crate::frame;
use crate::{drag_cursor, fail, map_tile, play_frame, vw_now, wide_marks, SH, SW};

pub(crate) fn play_render(st: &mut PlayWin<'_, '_>, pass: &PassFlags) -> LoopFlow {
    // The sector box flips with each blink step of the loop (panel.md "The front-end's tactical screen").
    let blink_step = st.last_step != Some(st.play.pause.steps);
    st.last_step = Some(st.play.pause.steps);
    // #98 ui_revamp rule 5 step 2b: in mode 1 on a window big enough, the game's view = the logic view (the shown
    // view clamped inside the sector), set before the frame so the 1.13b frame and the canvas show the same pass.
    // The shown view follows the logic view (`follow_logic`: a step moves it by the step, a jump centres it).
    // When the canvas goes (map, other mode, left, small window) the game gets a 1.13b view again.
    let slide_end = ja1front::uirevamp::take_view_set();
    let wide_wd = if st.wide_on && st.e.world.opt_onscreen == 1 && !st.play.left && !st.map.open {
        ja1front::uirevamp::Wide::of(st.canvas.window().size(), st.wide_pick, (st.c0, st.r0)).map(|wd| {
            let win = st.canvas.window().size();
            let dz = ja1front::daylog::zoom();
            if dz != st.zoom_seen {
                st.zoom_seen = dz;
                if let Some(z) = dz.filter(|&z| z != st.wide_zoom && std::env::var_os("JA1_MAP_ZOOM").is_none()) {
                    ja1front::elog!("map zoom restored {} -> {}", st.wide_zoom, z);
                    st.wide_zoom = z;
                }
            }
            let wd = wd.with_zoom(win, ja1front::uirevamp::zoom_of(win, st.wide_zoom, wd.s));
            let lv = (st.e.world.view_x, st.e.world.view_y, st.e.world.view_w, st.e.world.view_h);
            // Insert #15269: a jump keeps the selected merc (after a sector entry the whole squad, if it fits) out
            // from under the strip and the slot row. Only mercs that stand in the logic view count (the game's
            // jump put them there).
            let entry = st.wide_sector != Some(st.e.world.cur_sector);
            st.wide_sector = Some(st.e.world.cur_sector);
            let focus = wide_focus(&st.e.world, lv, entry);
            let push = ja1front::uirevamp::take_band_push();
            // Insert #15263 part 2c (a): a minimap press centres the shown view on its tile (a jump: only the view).
            let mut src = "jump";
            let s = match (ja1front::uirevamp::take_mini_jump(), st.zoom_corner.take()) {
                (Some(t), _) => {
                    src = "minimap";
                    let s = ja1front::uirevamp::mini_jump_corner(&wd.m, t);
                    let (cols, rows) = wd.m.view_tiles();
                    ja1front::elog!("ui minimap view {} {} shown {} {} tiles {} {}", t.0, t.1, s.0, s.1, cols, rows);
                    s
                }
                // Insert #15468 rule 5: a zoom step sets the corner (the kept tile); the logic view follows.
                (None, Some(c)) => {
                    src = "zoom";
                    c
                }
                // Plan D part 4 B15: the end of a view slide (the slide drew the move): no second move.
                (None, None) if slide_end.is_some() => {
                    src = "slide";
                    slide_end.unwrap()
                }
                (None, None) => {
                    let o = (lv.0.div_euclid(16), lv.1.div_euclid(14));
                    if st.wide_last.is_some_and(|(_, lo)| (o.0 - lo.0).abs() <= 1 && (o.1 - lo.1).abs() <= 1) {
                        src = "step";
                    }
                    ja1front::uirevamp::follow_logic_focus(&wd.m, st.wide_last, lv, push, &focus)
                }
            };
            let (cols, rows) = wd.m.view_tiles();
            let nv = ja1front::uirevamp::logic_view(s.0, s.1, cols, rows);
            (st.e.world.view_x, st.e.world.view_y, st.e.world.view_w, st.e.world.view_h) = nv;
            ja1front::uirevamp::set_logic_wide(true);
            let o = (nv.0 / 16, nv.1 / 14);
            if st.wide_last.is_none_or(|(s0, _)| s0 != s) {
                // B15: one line a view move of the shown view, with what moved it.
                ja1front::elog!("view {} to {},{} tiles {} {}", src, s.0, s.1, wd.m.view_tiles().0, wd.m.view_tiles().1);
                ja1front::elog!("wide shown {} {} logic {} {} {} {}", s.0, s.1, o.0, o.1, nv.2 / 16, nv.3 / 14);
                if std::env::var_os("JA1_CLICK_LOG").is_some() {
                    let f: Vec<String> = focus.iter().map(|t| format!("{},{}", t.0, t.1)).collect();
                    ja1front::elog!("wide focus {}{}", if entry { "entry " } else { "" }, f.join(" "));
                }
            }
            // Rule 7 smooth: a step of the shown view (at most one tile per axis) starts a pan from where the
            // map stood; a jump shows at once.
            let now_pan = st.wide_pan.map_or((0, 0), |(t, p)| ja1front::uirevamp::pan_at(p, t.elapsed().as_millis() as u32));
            match st.wide_last {
                Some((s0, _)) if ja1front::uirevamp::smooth_scroll() && s0 != s && (s.0 - s0.0).abs() <= 1 && (s.1 - s0.1).abs() <= 1 => {
                    st.wide_pan = Some((ja1front::dostime::Instant::now(), ja1front::uirevamp::pan_start(now_pan, (s.0 - s0.0, s.1 - s0.1))));
                }
                Some((s0, _)) if s0 != s => st.wide_pan = None,
                _ => {}
            }
            let moved = st.wide_last.is_some_and(|(s0, _)| s0 != s);
            st.wide_last = Some((s, o));
            (st.c0, st.r0) = o;
            let mut wd = wd.with_corner(s);
            wd.old = o;
            // #107 event_log (Insert #15261): the log window at the right side of the canvas is a hole in the map.
            wd.l.map_open = ja1front::uirevamp::mini_map_shown();
            wd.l.pockets = ja1front::uirevamp::pockets_open();
            wd.l.set_log(ja1front::eventlog::shown());
            if let Some((t, p)) = st.wide_pan {
                wd.pan = ja1front::uirevamp::pan_at(p, t.elapsed().as_millis() as u32);
                if wd.pan == (0, 0) {
                    st.wide_pan = None;
                } else {
                    ja1front::dlog!("wide pan {} {}", wd.pan.0, wd.pan.1);
                }
            }
            // Insert #15658 part 5 (hover sweep): a view move (edge scroll, arrow key) moves the map or the edge
            // band under a still pointer, and SDL sends no mouse move. The mouse place is read again under the
            // new view, as a move there would (the original's MousePoll? reads the driver place each pass);
            // else the arrow stayed off over the band (or the tile cursor on the old tile) until the next move.
            // No 1.13b path: this runs only with the canvas.
            if moved && !(st.play.host.mouse_hold && st.e.world.combat != 0) && st.play.mouse_warp.is_none() {
                let (mut x, mut y) = (0, 0);
                unsafe { frame::get_mouse_state(&mut x, &mut y) };
                let on_map = matches!(wd.hit_at(win, x, y), ja1front::uirevamp::Hit::Map { .. });
                let was = st.play.mouse.is_some();
                let at = wd.game_pixel_at(win, x, y).filter(|_| on_map)
                    .map(|g| (g, spot_px(&st.e.world.soldiers, g, vw_now(&st.e.world).0, vw_now(&st.e.world).1, st.e.world.opt_onscreen)));
                if let Some((g, Spot::View(vx, vy))) = at {
                    st.play.mouse_px = g;
                    st.play.set_mouse(Some(map_tile(&st.e.world, st.c0, st.r0, vx, vy)));
                } else if st.play.mouse.is_some() {
                    if ja1front::pointer::leave_hides(st.e.world.opt_onscreen, st.e.world.view_h == 14 * 13) {
                        pointer_left(true);
                    }
                    st.play.set_mouse(None);
                }
                if st.play.mouse.is_some() != was {
                    ja1front::elog!("view move mouse {}", if was { "off map" } else { "map" });
                }
            }
            wd
        })
    } else {
        None
    };
    if wide_wd.is_none() && st.wide_last.take().is_some() {
        if st.e.world.opt_onscreen <= 1 {
            let v = ja1front::uirevamp::save_view((st.e.world.view_x, st.e.world.view_y, st.e.world.view_w, st.e.world.view_h));
            (st.e.world.view_x, st.e.world.view_y, st.e.world.view_w, st.e.world.view_h) = v;
            (st.c0, st.r0) = ja1front::enter::view_tile(&st.e.world);
        }
        ja1front::uirevamp::set_logic_wide(false);
        ja1front::uirevamp::take_band_push();
        ja1front::uirevamp::take_mini_jump();
        st.wide_pan = None;
        ja1front::elog!("wide off view {} {}", st.c0, st.r0);
    }
    let mut idx = play_frame(st.iso, st.exe, st.e, st.screen, st.c0, st.r0, &mut st.play, blink_step);
    // #20 B: the frame draws a held item at the mouse; the system pointer is off then (and over the map).
    // Key S: ShowAllStatPopups 0x40024 sets over_map 0x284F13 = 0 and calls ShowMouse?, so the pointer shows while
    // the popups are up, also with the mouse over the map (Insert #14870 list item 5).
    pointer_visible(st.stat_keys.is_some()
        || ja1front::pointer::tactical_pointer_shows(st.play.mouse.is_some(), st.e.world.held[0], st.play.host.mouse_hold, st.e.world.combat));
    // Insert #15263 part 2b: the mod cards of this frame for the ui_revamp canvas (surface, canvas rect, pixels).
    let mut wide_cards: Vec<(Option<ja1front::uirevamp::SurfaceId>, (i32, i32, i32, i32), Vec<u8>)> = Vec::new();
    let mut wide_clock: Option<((i32, i32, i32, i32), Vec<u8>)> = None;
    // Insert #15513 part 3 (rule 1): on the ui_revamp canvas a stat popup (bar hold, key S) is a card above its
    // canvas slot (as the mark card); its 1.13b place is in the frame's view, which the canvas does not show.
    let mut stat_now: Vec<String> = Vec::new();
    // Plan D part 3: the card rect comes from Screen::popup (no pixel diff).
    let mut stat_card = |idx: &mut Vec<u8>, keep: Option<Vec<u8>>, k: u8, r: (i32, i32, i32, i32), cards: &mut Vec<_>| {
        if let (Some(wd), Some(keep)) = (wide_wd, keep) {
            let px = cut_rect(idx, &keep, r);
            let at = ja1front::uirevamp::mark_card_place(&wd.l, k as usize, (r.2, r.3));
            stat_now.push(format!("wide card stat {} at {} {} {} {}", k, at.0, at.1, at.2, at.3));
            cards.push((None, at, px));
        }
    };
    if let Some(k) = st.held {
        let keep = wide_wd.map(|_| idx.clone());
        let r = st.screen.popup(st.iso, st.exe, &mut st.e.world, k, true, &mut idx).unwrap_or_else(|c| fail("popup", c));
        stat_card(&mut idx, keep, k, r, &mut wide_cards);
    }
    if let Some(sw) = st.switch_ui.as_ref() {
        let pressed = match sw.step {
            SwStep::Press(i) => Some((i, st.e.world.soldiers[sw.k as usize * ja1front::soldier::REC + 0x16A + i] != 0)),
            _ => None,
        };
        st.screen.switch_part(st.iso, st.exe, &st.e.world, sw.k, pass.switch_anim, pressed, &mut idx)
            .unwrap_or_else(|c| fail("switch", c));
    }
    for &k in st.stat_keys.iter().flatten() {
        let keep = wide_wd.map(|_| idx.clone());
        let r = st.screen.popup(st.iso, st.exe, &mut st.e.world, k, false, &mut idx).unwrap_or_else(|c| fail("popup", c));
        stat_card(&mut idx, keep, k, r, &mut wide_cards);
    }
    if stat_now != st.stat_said {
        stat_now.iter().for_each(|l| ja1front::elog!("{l}"));
        st.stat_said = stat_now;
    }
    // #79 Insert #14238 item 10: the long-hover card of a mark socket (mod spotted_eye; no card while the stat card,
    // the switch view or a held button is up). Real time only: no game time, no random numbers.
    // The hover follows the mouse place only (a frame with the card held back keeps the hover and its "closed").
    let card_ok = st.stat_keys.is_none() && st.held.is_none() && st.switch_ui.is_none() && !st.play.mouse_out && !st.map.open;
    let over = if ja1front::panel::mark_hover_runs(ja1front::panel::spotted_eye_on(), st.e.world.opt_onscreen) {
        let socks = ja1front::panel::mark_sockets(&st.e.world.soldiers, &st.e.world.knowledge, &st.e.world.tiles, st.e.world.sector_safe());
        ja1front::panel::mark_hover_at(&socks, &st.e.world.soldiers, st.play.mouse_px.frame_or_out().0, st.play.mouse_px.frame_or_out().1)
    } else {
        None
    };
    if over.map(|m| (m.slot, m.x, m.y)) != st.mark_hover.map(|h| (h.0.slot, h.0.x, h.0.y)) {
        // Insert #14376: the hover changes go to stderr (smoke window_mark_card keeps the log of a rare second card).
        ja1front::elog!("mark hover {:?} mouse {:?} shut {} held {}", over.map(|m| (m.slot, m.x, m.y)), st.play.mouse_px, st.mark_shut, st.play.mouse_held);
        st.mark_hover = over.map(|m| (m, ja1front::dostime::Instant::now()));
        st.mark_shut = false;
        st.mark_open = false;
        st.mark_wide_said = false;
    }
    // A mouse button down closes the card (the press may end in a loop of its own, so the level counts too).
    {
        let ms = frame::mouse_now();
        // (a key or a press of this pass counts after a hover change of the same pass: a press on the face skips
        // the frame code until the release)
        if st.mark_press || st.play.mouse_held || ms.left() || ms.right() || ms.middle() {
            st.mark_shut = true;
        }
        st.mark_press = false;
    }
    if let Some((m, t0)) = st.mark_hover {
        let ms = t0.elapsed().as_millis();
        if card_ok && !st.mark_shut && !st.play.mouse_held && ms >= ja1front::panel::MARK_CARD_MS {
            if !st.mark_open {
                st.mark_open = true;
                let rows = ja1front::panel::slot_marks(&st.e.world.soldiers, &st.e.world.knowledge, &st.e.world.tiles, st.e.world.sector_safe(), m.slot).len();
                ja1front::elog!("mark card {} rows {} after {}", m.slot, rows, ms);
            }
            // Insert #15263 part 2b: on the ui_revamp canvas the card opens above its slot (a canvas card); the
            // 320 x 200 frame keeps only the hover frame round the socket (the slot reaches the canvas).
            let card_box = wide_wd.and_then(|_| ja1front::panel::mark_card_box(&st.e.world.soldiers, &st.e.world.knowledge, &st.e.world.tiles, st.e.world.sector_safe(), m.slot));
            let keep = card_box.map(|_| idx.clone());
            st.screen.mark_card(st.iso, st.exe, &st.e.world, &m, &mut idx).unwrap_or_else(|c| fail("mark card", c));
            if let (Some(wd), Some(r), Some(keep)) = (wide_wd, card_box, keep) {
                let px = cut_rect(&mut idx, &keep, r);
                let at = ja1front::uirevamp::mark_card_place(&wd.l, m.slot, (r.2, r.3));
                if !st.mark_wide_said {
                    st.mark_wide_said = true;
                    ja1front::elog!("wide card mark {} at {} {} {} {}", m.slot, at.0, at.1, at.2, at.3);
                }
                wide_cards.push((Some(ja1front::uirevamp::SurfaceId::Mark), at, px));
            }
        }
    }
    // #97 Insert #14955: 500 ms real time on one strip socket opens its card under the strip. Draw only (no game
    // time, no random numbers); a mouse button closes it until the mouse leaves the socket.
    {
        let (left, rows) = (ja1front::viewmode::world_window(&st.e.world).2, st.screen.enemy_track.entries(&st.e.world.soldiers));
        let over = if ja1front::enemyrow::in_strip() && matches!(st.e.world.opt_onscreen, 1 | 2) && !st.map.open && st.row_show.is_none() {
            let pl = ja1front::enemyrow::Place::STRIP;
            rows.iter().position(|r| Some(*r) == ja1front::enemyrow::socket_at(&rows, pl, st.play.mouse_px.frame_or_out().0, st.play.mouse_px.frame_or_out().1))
        } else {
            None
        };
        if over.map(|i| (i, rows[i].slot)) != st.row_hover.map(|h| (h.0, h.1)) {
            st.row_hover = over.map(|i| (i, rows[i].slot, ja1front::dostime::Instant::now()));
            st.row_wide_said = false;
            if st.row_card {
                ja1front::elog!("enemy hover card closed");
            }
            st.row_card = false;
        }
        if st.row_press.is_some() || st.play.mouse_held || frame::mouse_now().left() || frame::mouse_now().right() {
            st.row_hover = st.row_hover.map(|h| (h.0, h.1, ja1front::dostime::Instant::now() + std::time::Duration::from_secs(3600)));
        }
        if let Some((i, _, t0)) = st.row_hover {
            let ms = ja1front::dostime::Instant::now().saturating_duration_since(t0).as_millis();
            if card_ok && ms >= ja1front::enemyrow::CARD_MS {
                if !st.row_card {
                    st.row_card = true;
                    ja1front::elog!("enemy hover card {} slot {} seen {} hp {} ago {} after {}", i, rows[i].slot, rows[i].seen as u8, rows[i].hp, rows[i].ago, ms);
                }
                // Insert #15263 part 2b: on the ui_revamp canvas the card goes under its socket of the canvas
                // strip (a canvas card); the frame keeps the hover frame round the socket (the strip reaches it).
                let pl = ja1front::enemyrow::Place::now(left);
                let card_box = wide_wd.and_then(|_| ja1front::enemyrow::card_box(&rows[i], i, pl));
                let keep = card_box.map(|_| idx.clone());
                st.screen.enemy_card(st.iso, st.exe, &rows[i], i, left, &mut idx).unwrap_or_else(|c| fail("enemy card", c));
                if let (Some(wd), Some(r), Some(keep)) = (wide_wd, card_box, keep) {
                    let px = cut_rect(&mut idx, &keep, r);
                    let at = ja1front::uirevamp::strip_card_place(&wd.l, pl.socket_x(i), r);
                    if !st.row_wide_said {
                        st.row_wide_said = true;
                        ja1front::elog!("wide card enemy {} at {} {} {} {}", i, at.0, at.1, at.2, at.3);
                    }
                    wide_cards.push((Some(ja1front::uirevamp::SurfaceId::Enemy), at, px));
                }
            }
        }
    }
    // #83 mod enemy_row, Insert #15263 part 2b: on the ui_revamp canvas the map-corner row (menu_bar off) stands
    // at the top-left corner of the big view (`uirevamp::corner_row_at`); a map overlay, so its clicks reach the
    // map as in 1.13b. Screen::draw leaves it out of the frame then.
    let corner_wide = wide_wd.is_some() && ja1front::enemyrow::on() && !ja1front::enemyrow::in_strip() && !st.map.open;
    if let Some(wd) = wide_wd.filter(|_| corner_wide) {
        let rows = st.screen.enemy_track.entries(&st.e.world.soldiers);
        let (x0, y0) = ja1front::uirevamp::corner_row_at();
        for (i, r) in rows.iter().enumerate() {
            let g = ja1front::enemyrow::socket(r);
            let at = (x0 + ja1front::enemyrow::STEP * i as i32, y0, 9, 9);
            wide_cards.push((None, at, g.iter().flatten().copied().collect()));
        }
        if st.wide_row_said != Some((rows.len(), wd.l.w)) {
            st.wide_row_said = Some((rows.len(), wd.l.w));
            ja1front::elog!("wide enemy corner {} at {} {}", rows.len(), x0, y0);
        }
    }
    // Insert #15732 B22: the blinking pause clock (key P, panel.md "Pause (key P) and the clock") on the canvas;
    // the 1.13b view draws it into the window part that the canvas replaces. A map overlay (id None) as the corner row.
    if wide_wd.is_some() && st.play.pause.clock_shows() && !st.map.open {
        let (h, m) = (st.e.world.clock.hour as i8, st.e.world.clock.minute as i8);
        let (x, y) = ja1front::uirevamp::clock_at();
        let px = ja1front::pause::clock_card(st.iso, st.exe, st.e.tileset, h, m).unwrap_or_else(|c| fail("pause clock", c));
        wide_clock = Some(((x, y, ja1front::pause::CLOCK_W, ja1front::pause::CLOCK_H), px));
        if st.wide_clock_said != Some((h, m)) {
            st.wide_clock_said = Some((h, m));
            ja1front::elog!("wide pause clock {h}:{m:02} at {x} {y}");
        }
    } else {
        st.wide_clock_said = None;
    }
    // #83 mod enemy_row (Insert #14410 todo 2): after Enter / Shift+Enter, the 1 px frame round that enemy's socket
    // for SHOW_MS real time; Insert #15169: a gold frame (SHOW_GOLD), no card. Draw only (no game time, no random numbers).
    if let Some((slot, t0, said)) = st.row_show {
        let (left, rows) = (ja1front::viewmode::world_window(&st.e.world).2, st.screen.enemy_track.entries(&st.e.world.soldiers));
        let i = rows.iter().position(|r| r.slot == slot);
        let ms = t0.elapsed().as_millis();
        match i {
            Some(i) if ja1front::enemyrow::on() && matches!(st.e.world.opt_onscreen, 1 | 2) && !st.map.open
                && ms < ja1front::enemyrow::SHOW_MS => {
                if !said {
                    ja1front::elog!("enemy frame {} slot {} seen {} hp {} ago {}", i, rows[i].slot, rows[i].seen as u8, rows[i].hp, rows[i].ago);
                    st.row_show = Some((slot, t0, true));
                }
                if card_ok && corner_wide {
                    // Insert #15263 part 2b: the gold frame round the socket of the canvas corner row.
                    let (x0, y0) = ja1front::uirevamp::corner_row_at();
                    let at = (x0 + ja1front::enemyrow::STEP * i as i32 - 1, y0 - 1, 11, 11);
                    wide_cards.push((None, at, ja1front::enemyrow::show_frame_px(&rows[i])));
                } else if card_ok {
                    st.screen.enemy_show_frame(st.iso, st.exe, i, left, &mut idx).unwrap_or_else(|c| fail("enemy frame", c));
                }
            }
            _ => {
                if said {
                    ja1front::elog!("enemy frame gone after {}", ms);
                }
                st.row_show = None;
            }
        }
    }
    // #80 mod hold_hint (Insert #14193 todo 1): after 250 ms of a right hold on the map, the hint box next to the
    // press point, inside the current view. Draw only: the game is stopped in the hold, no game time, no random
    // numbers. Not for the posture question (its own wait) or the overview.
    if st.right_press.is_none() {
        st.hint_hold = None;
        st.hint_shown = false;
        st.hint_wide_said = false;
    }
    if let (Some((press, t0)), Some(ja1front::cursor::ClickWait::Hold(g))) = (st.hint_hold, st.play.wait) {
        let ms = t0.elapsed().as_millis();
        if ms >= ja1front::holdhint::HINT_MS && !st.map.open && st.e.world.opt_onscreen != 0 {
            let r = st.e.world.selected as usize * ja1front::soldier::REC;
            let hp = st.e.world.soldiers[r + 0x183] as i8 as i32;
            let mode = st.play.cursor.mode;
            let switch_to = (mode != 0 && st.e.world.soldiers[r] != 0 && hp > 14).then_some(if mode == 1 { 2 } else { 1 });
            let hold_st = ja1front::holdhint::HoldState { look: g.look, turn: g.turn, hp, switch_to,
                                                     on_map: (0..3136).contains(&g.tile),
                                                     up: if ja1front::holdhint::actions_on() { st.play.up_action(&mut st.e.world, g.tile).word() } else { "" } };
            let mut rows = ja1front::holdhint::rows(&hold_st);
            if ja1front::holdhint::actions_on() {
                ja1front::holdhint::action_rows(&mut rows, &hold_st, ja1front::holdhint::rel_dir(st.hold_rel, frame_size(&st.canvas)));
            }
            let view = ja1front::holdhint::view_rect(st.e.world.opt_onscreen, st.e.world.opt_onscreen == 3 && st.e.world.view_h == 14 * 13);
            if !st.hint_shown {
                st.hint_shown = true;
                ja1front::elog!("hold hint at {} {} after {} rows {}", press.0, press.1, ms,
                          rows.iter().map(|r| format!("{}={}", r.key, r.word)).collect::<Vec<_>>().join(","));
            }
            if let (Some(wd), Some(cp)) = (wide_wd, st.hint_canvas) {
                // Insert #15263 part 2b: on the ui_revamp canvas the box goes next to the press point of the
                // canvas, kept inside the view between the strip and the slot row (a canvas card). It is drawn at
                // the corner of a scratch frame and cut out from there.
                let (corner, full) = ((-8, -6), (0, 0, 320, 200));
                let r = st.screen.hold_hint_rect(st.iso, st.exe, &rows, corner, full).unwrap_or_else(|c| fail("hold hint", c));
                let mut scratch = idx.clone();
                st.screen.hold_hint(st.iso, st.exe, &rows, corner, full, &mut scratch).unwrap_or_else(|c| fail("hold hint", c));
                let px = cut_rect(&mut scratch, &idx, r);
                let at = ja1front::holdhint::box_rect(cp, (r.2, r.3), ja1front::uirevamp::hint_view(&wd.l));
                if !st.hint_wide_said {
                    st.hint_wide_said = true;
                    ja1front::elog!("wide card hint at {} {} {} {} press {} {}", at.0, at.1, at.2, at.3, cp.0, cp.1);
                }
                wide_cards.push((Some(ja1front::uirevamp::SurfaceId::Hint), at, px));
            } else {
                st.screen.hold_hint(st.iso, st.exe, &rows, press, view, &mut idx).unwrap_or_else(|c| fail("hold hint", c));
            }
        }
    }
    // #107 mod event_log (Insert #15255 slice 1): the log window over the view (key J), on the base screen. Its
    // rect is the pointer hole of the next events (no game point there, as the ui_revamp band).
    let log_rect = (ja1front::eventlog::shown() && !st.wide_on && !st.map.open && st.e.world.opt_onscreen != 0 && !st.play.left)
        .then_some(ja1front::eventlog::BASE);
    if let Some(r) = log_rect {
        st.screen.event_log(st.iso, st.exe, &st.e.world, r, &mut idx).unwrap_or_else(|c| fail("event log", c));
    }
    ja1front::eventlog::set_hole(log_rect);
    // #98 ui_revamp: in mode 1 on a window big enough, the canvas with the big view (the 1.13b frame on top).
    if st.wide_on {
        let wide = wide_wd;
        // Step 2a: a copy of the cursor state draws the tile cursor (the display writes no game state).
        // Insert #15732 B28: the drag's arrow (or "no") cursor as in play_frame (cursor.md "Drag to an edge").
        let mut cur = drag_cursor(st.screen.cursor, &st.play);
        let view = wide.map(|wd| {
            let mut v = ja1front::uirevamp::window_view(st.iso, st.exe, &mut st.e.world, st.e.tileset, &wd, &mut st.band_cache,
                                                        Some(&mut cur), st.play.host.banner.map(|b| (b.text, b.colour)))
                .unwrap_or_else(|c| fail("wide view", c));
            // stderr: each bust's top-left map pixel and the 1.13b view corner tile (smoke window_ui_revamp_marks).
            let n = wide_marks(st.screen, &st.e.world, &wd, &mut v);
            if st.wide_marks_said.as_ref() != Some(&(n.clone(), wd.old)) {
                if !n.is_empty() {
                    ja1front::elog!("wide enemy marks {} at {:?} old view {} {}", n.len(), n, wd.old.0, wd.old.1);
                }
                st.wide_marks_said = Some((n, wd.old));
            }
            v
        });
        frame::set_wide_src(wide.zip(view).map(|(wd, v)| (wd, v, st.wide_stone.clone())));
        // #107 event_log (Insert #15261): the log window on the canvas after `compose`, at the right side of the
        // view (not in the 320 x 200 frame: only its old view patch reaches the canvas).
        let log = wide.and_then(|wd| wd.l.log()).map(|r| {
            let mut buf = vec![0u8; (320 * r.3) as usize];
            st.screen.event_log(st.iso, st.exe, &st.e.world, (0, 0, r.2, r.3), &mut buf).unwrap_or_else(|c| fail("event log", c));
            let px: Vec<u8> = (0..r.3).flat_map(|y| buf[(y * 320) as usize..(y * 320 + r.2) as usize].to_vec()).collect();
            (r, px)
        });
        ja1front::eventlog::set_hole(log.as_ref().map(|(r, _)| *r));
        frame::set_wide_log(log);
        // Insert #15263 part 2c (mock D3): the LOG tab of the tab bar (event_log on) above the log window place; a
        // left press on it opens / closes the window (the same switch as key J). A bar surface: a hole in the map.
        if let Some(wd) = wide.filter(|_| ja1front::eventlog::on()) {
            let r = ja1front::uirevamp::log_tab_rect(&wd.l);
            let mut buf = vec![0u8; (320 * r.3) as usize];
            st.screen.ui_tab(st.iso, st.exe, &st.pal, "LOG", ja1front::eventlog::shown(), &mut buf).unwrap_or_else(|c| fail("ui tab", c));
            let px: Vec<u8> = (0..r.3).flat_map(|y| buf[(y * 320) as usize..(y * 320 + r.2) as usize].to_vec()).collect();
            frame::add_wide_surface(Some(ja1front::uirevamp::SurfaceId::TabLog), ja1front::uirevamp::SurfaceKind::Bar, r, px);
        }
        // Insert #15263 part 2c (mock D2): the MAP tab and, open, the minimap (terrain, the shown view as a frame,
        // the mercs and the enemies the side sees now; no item, no unseen enemy). Bar surfaces: holes in the map.
        if let Some(wd) = wide {
            let r = ja1front::uirevamp::map_tab_rect(&wd.l);
            let mut buf = vec![0u8; (320 * r.3) as usize];
            st.screen.ui_tab(st.iso, st.exe, &st.pal, "MAP", wd.l.map_open, &mut buf).unwrap_or_else(|c| fail("ui tab", c));
            let px: Vec<u8> = (0..r.3).flat_map(|y| buf[(y * 320) as usize..(y * 320 + r.2) as usize].to_vec()).collect();
            frame::add_wide_surface(Some(ja1front::uirevamp::SurfaceId::TabMap), ja1front::uirevamp::SurfaceKind::Bar, r, px);
            if wd.l.map_open {
                let key = (st.e.world.cur_sector, st.e.tileset);
                if st.mini_cache.as_ref().is_none_or(|(k, _)| *k != key) {
                    let t = ja1front::uirevamp::mini_terrain(st.iso, st.exe, ja1front::enter::view_sector(key.0), key.1).unwrap_or_else(|c| fail("minimap", c));
                    st.mini_cache = Some((key, t));
                }
                let (mercs, enemies) = mini_dots(&st.e.world);
                let t = &st.mini_cache.as_ref().unwrap().1;
                let px = ja1front::uirevamp::draw_minimap(&st.pal, t, wd.sv, &mercs, &enemies);
                let r = ja1front::uirevamp::map_rect(&wd.l);
                frame::add_wide_surface(Some(ja1front::uirevamp::SurfaceId::MiniMap), ja1front::uirevamp::SurfaceKind::Bar, r, px);
            }
        }
        // Insert #15263 part 2c (b) (mock D3): the ACT tab at the slot row's left edge and, open, the action bar
        // above the slot row. A button is grey (the retail checker) when its key's route does nothing now.
        if let Some(wd) = wide {
            let open = ja1front::uirevamp::act_bar_shown();
            let sub = |buf: &[u8], r: (i32, i32, i32, i32)| -> Vec<u8> {
                (0..r.3).flat_map(|y| buf[(y * 320) as usize..(y * 320 + r.2) as usize].to_vec()).collect()
            };
            let r = ja1front::uirevamp::act_tab_rect(&wd.l, open);
            let mut buf = vec![0u8; (320 * r.3) as usize];
            st.screen.ui_tab(st.iso, st.exe, &st.pal, "ACT", open, &mut buf).unwrap_or_else(|c| fail("ui tab", c));
            frame::add_wide_surface(Some(ja1front::uirevamp::SurfaceId::TabAct), ja1front::uirevamp::SurfaceKind::Bar, r, sub(&buf, r));
            // #98 Insert #15785 (mock v2 c15782): the expand button of the vest pocket column, the ACT tab face with
            // only its triangle (up = closed, down = open).
            let po = ja1front::uirevamp::pockets_open();
            let r = ja1front::uirevamp::pocket_button_rect(&wd.l, po);
            let mut buf = vec![0u8; (320 * r.3) as usize];
            st.screen.ui_tab(st.iso, st.exe, &st.pal, ja1front::uirevamp::POCKET_LABEL, po, &mut buf).unwrap_or_else(|c| fail("ui tab", c));
            frame::add_wide_surface(Some(ja1front::uirevamp::SurfaceId::PocketButton), ja1front::uirevamp::SurfaceKind::Bar, r, sub(&buf, r));
            if open {
                let g = window_gates(&st.e.world, st.play.pause.paused, false);
                let sel = st.e.world.selected as usize;
                let label = ja1front::uirevamp::crouch_label(ja1front::uirevamp::anim_word(&st.e.world.soldiers, sel));
                let ap = st.e.world.soldiers.get(sel * ja1front::soldier::REC + 0x1A5).copied().unwrap_or(0);
                let hands = [0, 12].map(|o| st.e.world.soldiers.get(sel * ja1front::soldier::REC + o).copied().unwrap_or(0));
                let view = st.e.world.opt_onscreen;
                let sneak = st.e.world.soldiers.get(sel * ja1front::soldier::REC + 0x1A8).copied().unwrap_or(0);
                if st.act_label != Some((label, sel, ap, hands, view, sneak)) {
                    ja1front::elog!("ui act label {} merc {} hands {} {} view {} sneak {} anim {} ap {}", label, sel, hands[0], hands[1], view,
                              sneak, ja1front::uirevamp::anim_word(&st.e.world.soldiers, sel), ap);
                    st.act_label = Some((label, sel, ap, hands, view, sneak));
                }
                for (k, b) in ja1front::uirevamp::ACT_BUTTONS.iter().enumerate() {
                    let grey = match (b.key(), b.switch()) {
                        (Some(key), _) => ja1front::tactkeys::route(key, 0, &g) == ja1front::tactkeys::Route::None,
                        (None, Some(_)) => !ja1front::screen::switch_can_open(&st.e.world, sel as u8),
                        (None, None) if *b == ja1front::uirevamp::ActButton::Sneak => sel >= 8,
                        (None, None) if *b == ja1front::uirevamp::ActButton::Look =>
                            !ja1front::uirevamp::look_possible(st.play.cursor.mode, st.play.cursor.value, st.e.world.opt_onscreen),
                        (None, None) if *b == ja1front::uirevamp::ActButton::Swap => !ja1front::uirevamp::swap_possible(&st.e.world.soldiers, sel),
                        (None, None) if b.item_kind().is_some() =>
                            !ja1front::uirevamp::item_possible(&st.e.world.soldiers, sel, st.e.world.held[0], b.item_kind().unwrap_or(0)),
                        (None, None) => !ja1front::uirevamp::crouch_possible(&st.e.world.soldiers, sel),
                    };
                    let on = b.switch().is_some_and(|i| st.e.world.soldiers.get(sel * ja1front::soldier::REC + 0x16A + i).is_some_and(|&v| v != 0))
                        || (*b == ja1front::uirevamp::ActButton::Sneak && ja1front::uirevamp::sneak_lit());
                    let text = if *b == ja1front::uirevamp::ActButton::Crouch { label } else { b.label() };
                    let r = ja1front::uirevamp::act_button_rect(&wd.l, k);
                    let mut buf = vec![0u8; (320 * r.3) as usize];
                    st.screen.ui_act_button(st.iso, st.exe, &st.pal, r.2, text, on, grey, &mut buf).unwrap_or_else(|c| fail("act button", c));
                    frame::add_wide_surface(Some(ja1front::uirevamp::SurfaceId::ActButton(k as u8)),
                                            ja1front::uirevamp::SurfaceKind::Bar, r, sub(&buf, r));
                }
            }
        }
        for (id, r, px) in wide_cards.drain(..) {
            frame::add_wide_card(id, r, px);
        }
        if let Some((r, px)) = wide_clock.take() {
            frame::add_wide_clear_card(None, r, px);
        }
        // Insert #15732 B26: "ZOOM N" for ZOOM_MSG_MS after a zoom step, on the message box's canvas place (the
        // surface of "INTERRUPT!" and the other tactical messages); no game time stops, the next key works.
        match st.zoom_msg {
            Some((z, t0)) if t0.elapsed() < Duration::from_millis(ZOOM_MSG_MS) => {
                let card = ja1front::msgbox::tactical_card(st.iso, st.exe, st.e.tileset, &ja1front::msgbox::game_bytes(&format!("ZOOM {z}")))
                    .unwrap_or_else(|c| fail("zoom message", c));
                if let Some(cc) = CanvasCard::placed(card.0, Outside::Off) {
                    frame::add_wide_dark_card(Some(ja1front::uirevamp::SurfaceId::Message), cc.at, card.1, card.2);
                    if st.zoom_msg_said != Some(z) {
                        st.zoom_msg_said = Some(z);
                        ja1front::elog!("zoom message ZOOM {} at {} {}", z, cc.at.0, cc.at.1);
                    }
                }
            }
            Some(_) => {
                st.zoom_msg = None;
                st.zoom_msg_said = None;
                ja1front::elog!("zoom message end");
            }
            None => {}
        }
    }
    // After the Leave path's fade out the palette stays black until the next screen fades in.
    if let Some((n, f, t)) = st.fade_in_due.take() {
        // Insert #15732 B20: the fade in that waited for this frame, on the canvas of the new view.
        ja1front::elog!("canvas fade in {}", n);
        // canvas: fade (frame)
        fade_show8(&mut st.canvas, &mut st.tex, &idx, &st.pal, n, f, t, Show::Canvas);
        if st.events.poll_iter().fold(false, |q, ev| q || matches!(ev, Event::Quit { .. })) {
            return LoopFlow::Break;
        }
        st.ticks_done = ja1front::dostime::game_ticks(st.start.elapsed());
    }
    // canvas: frame (tactical)
    blit_canvas(&mut st.tex, &idx, if st.play.left { &[0u8; 768] } else { &st.pal }, SW, SH);
    st.last_frame.clone_from(&idx);
    st.canvas.window_mut().set_title(&format!(
            "{} at ({}, {}) selected {}{}{}{}{}{}",
            st.title,
            st.c0,
            st.r0,
            st.e.world.selected,
            st.play.host.banner.map(|b| format!(" {}", b.text)).unwrap_or_default(),
            st.play.host.noise_msg.as_ref().map(|m| format!(" | {}", m)).unwrap_or_default(),
            format!(" | {}{}{}", ja1front::play::clock_text(&st.e.world),
                    if st.e.world.update.time_compress != 0 { " C" } else { "" },
                    st.play.host.status.as_ref().map(|m| format!(" | {}", m)).unwrap_or_default()),
            if st.play.host.end_of_day { " | end of day" } else { "" },
            if st.play.left { " sector left" } else { "" }
        )).ok();
    st.canvas.draw(&st.tex);
    st.canvas.present();
    st.strip_face_shown = st.screen.pressed.is_some();
    LoopFlow::Next
}

/// Insert #15269: the focus tiles (col, row) of a ui_revamp view jump: the selected merc first, then (`squad`, after a
/// sector entry) the other mercs in play; only mercs on a tile inside the logic view `lv` (pixels x, y, w, h).
/// Insert #15263 part 2c: the minimap dots (col, row): the mercs in the sector (alive), and the enemies (slots 0x28..)
/// the side sees now (knowledge 1, as the enemy_row socket), alive and in the sector.
#[cfg(feature = "gui")]
fn mini_dots(w: &ja1front::world::World) -> (Vec<(i32, i32)>, Vec<(i32, i32)>) {
    let rec = ja1front::soldier::REC;
    let at = |k: usize| -> Option<(i32, i32)> {
        let r = w.soldiers.get(k * rec..(k + 1) * rec)?;
        let t = ja1front::play::soldier_tile(w, k) as i32;
        (r[0x182] != 0 && r[0x138] != 0 && (0..3136).contains(&t)).then_some((t % 56, t / 56))
    };
    let mercs = (0..8).filter_map(at).collect();
    let first = ja1front::enemyrow::FIRST;
    let enemies = (first..first + ja1front::enemyrow::COUNT).filter(|&k| w.knowledge.get(k) == Some(&1)).filter_map(at).collect();
    (mercs, enemies)
}

#[cfg(feature = "gui")]
fn wide_focus(w: &ja1front::world::World, lv: (i32, i32, i32, i32), squad: bool) -> Vec<(i32, i32)> {
    let rec = ja1front::soldier::REC;
    let tile = |k: usize| -> Option<(i32, i32)> {
        let r = w.soldiers.get(k * rec..(k + 1) * rec)?;
        let t = ja1front::play::soldier_tile(w, k) as i32;
        let (c, row) = (t % 56, t / 56);
        let inside = (lv.0 / 16..(lv.0 + lv.2) / 16).contains(&c) && (lv.1 / 14..(lv.1 + lv.3) / 14).contains(&row);
        (r[0x182] != 0 && r[0x138] != 0 && (r[0x183] as i8) > 0 && (0..3136).contains(&t) && inside).then_some((c, row))
    };
    let sel = w.selected as usize;
    let mut v: Vec<(i32, i32)> = if sel < 8 { tile(sel).into_iter().collect() } else { vec![] };
    if squad && !v.is_empty() {
        v.extend((0..8).filter(|&k| k != sel).filter_map(tile));
    }
    v
}
