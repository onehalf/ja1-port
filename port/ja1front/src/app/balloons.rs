use std::time::Duration;

use ja1front::dostime::Instant;
use sdl2::{event::Event, keyboard::Keycode};

use crate::app::gfx::{
    any_input, balloon_on_canvas, blit_canvas, blit_on, cut_rect, feed_audio, game_px,
    pass_owes_ticks, pointer_hold_end, pointer_hold_start, pointer_left, pointer_top,
    pointer_visible, prompt_mouse, screen_pixel, seen_or_held, set_world_view,
    speech_buttons_up, tactical_ready, world_view, CanvasCard, Outside, Show,
};
use crate::app::hosts::WinSab;
use crate::app::keys::{
    balloon_waits, has_voice, right_undoes_move, voice_plays, weapon_text_frame,
};
use crate::frame::{self, Frame};
use crate::{exit, fail, held_gone, merc_say_texts, play_frame, wide_marks, SH, SW};

#[cfg(feature = "gui")]
pub(crate) fn anim_popups_show(canvas: &mut Frame, tex: &mut sdl2::render::Texture, events: &mut sdl2::EventPump, pal: &[u8; 768],
                    exe: &str, base: &[u8], pops: &[(u8, i32, u8)]) -> bool {
    let mut open = true;
    'pops: for (slot, flag, selected) in pops {
        let f = match ja1front::popup::frames(exe, *slot, *selected, *flag) {
            Ok(f) => f,
            Err(_) => continue,
        };
        ja1front::elog!("window anim popup {} {} {}", slot, flag, f.len());
        for (i, fr) in f.iter().enumerate() {
            let mut img = base.to_vec();
            ja1front::popup::blit(fr, &mut img);
            // Plan D part 2 (#98 Insert #15658): on the ui_revamp canvas the picture is a card that grows over the
            // merc's slot in the slot row; the 1.13b frame keeps the screen under it.
            if let Some(l) = frame::wide_src_layout() {
                let r = (fr.x, fr.y, fr.w, fr.h);
                let at = ja1front::uirevamp::anim_popup_place(&l, *slot as usize, r);
                ja1front::elog!("wide card anim popup at {} {} {} {}", at.0, at.1, at.2, at.3);
                let px = cut_rect(&mut img, base, r);
                frame::add_wide_card(Some(ja1front::uirevamp::SurfaceId::AnimPopup), at, px);
            }
            blit_canvas(tex, &img, pal, SW, SH);
            canvas.draw(tex);
            canvas.present();
            ja1front::dostime::pause(Duration::from_millis(if i == 0 { 50 } else { 60 }));
            for ev in events.poll_iter() {
                if let Event::Quit { .. } = ev {
                    open = false;
                    break 'pops;
                }
            }
        }
    }
    frame::remove_wide_card(ja1front::uirevamp::SurfaceId::AnimPopup);
    // canvas: frame (anim popup end)
    blit_canvas(tex, base, pal, SW, SH);
    canvas.draw(tex);
    canvas.present();
    open
}

/// combat.md "Doors" (op 210 door_anim, PlayDoorFx 0x3B03C): the try film and then the outcome film play on the
/// screen at their place, frame i at i x frame time (FlcPlay 0x5BC58), the door film flag 0 (the palette stays);
/// Escape stops a film (FilmCallback 0x5BE18). The game waits meanwhile; the next frame of the game draws over the
/// film. `frame` is the screen as last drawn and becomes the screen after the films; `mix` runs on each frame (the
/// sound of the film's cues). False = the window closed.
#[cfg(feature = "gui")]
pub(crate) fn door_films_show(canvas: &mut Frame, tex: &mut sdl2::render::Texture, events: &mut sdl2::EventPump, pal: &[u8; 768],
                   frame: &mut Vec<u8>, films: &[(String, i32, i32, Vec<u8>)], mut mix: impl FnMut()) -> bool {
    let mut shown_frame = frame.clone();
    let mut open = true;
    'films: for (m, x, y, data) in films {
        let Some(mut f) = ja1front::flc::Flc::new(data) else { continue };
        // Plan D part 3 (#98 Insert #15658): on the ui_revamp canvas the film draws on the wide map itself (a second
        // decoder on the shown view's frame window, the same frame place), not through the old view patch.
        // A film inside the 320 x 200 frame decodes at its frame place; else (a door on the wide map outside the
        // old 1.13b view: 1.13b clips it away) the window starts at the film's corner.
        let inside = *x >= 0 && *y >= 0 && *x + f.width as i32 <= 320 && *y + f.height as i32 <= 200;
        let (org, at) = if inside { ((0, 0), (*x, *y)) } else { ((*x, *y), (0, 0)) };
        let mut wide = frame::wide_view_window(org).and_then(|w| ja1front::flc::Flc::new(data).map(|g| (g, w)));
        if wide.is_some() {
            ja1front::elog!("wide door film {} on the shown view window at {} {}", m, org.0, org.1);
        }
        let ms = f.speed_ms.max(1) as u64;
        let start = Instant::now();
        let mut k = 0u64;
        while f.next_frame(&mut shown_frame, *x, *y) {
            if let Some((g, w)) = wide.as_mut() {
                g.next_frame(w, at.0, at.1);
                frame::set_wide_view_window(org, w);
            }
            if k > 0 {
                let due = start + Duration::from_millis(ms * k);
                while Instant::now() < due {
                    mix();
                    ja1front::dostime::pause(Duration::from_millis(1));
                }
            }
            k += 1;
            // canvas: frame (door film: on the wide map through set_wide_view_window)
            blit_canvas(tex, &shown_frame, pal, SW, SH);
            canvas.draw(tex);
            canvas.present();
            mix();
            let mut esc = false;
            for ev in events.poll_iter() {
                match ev {
                    Event::Quit { .. } => {
                        open = false;
                        break 'films;
                    }
                    Event::KeyDown { keycode: Some(Keycode::Escape), .. } if k > 1 => esc = true,
                    _ => {}
                }
            }
            if esc {
                break;
            }
        }
        ja1front::elog!("window door film {} {} {} {}", m, x, y, k);
    }
    frame.clone_from(&shown_frame);
    open
}

/// A balloon of `show_balloons`: the soldier record, quote, weapon text, sector line flag, the view move and the path marks of the old picture. None = Santino's speech.
#[cfg(feature = "gui")]
pub(crate) type BalloonShow = Option<(Vec<u8>, i8, String, bool, Option<ja1front::sighting::ViewUndo>, Vec<(usize, u8)>)>;

#[cfg(feature = "gui")]
#[allow(clippy::too_many_arguments)]
pub(crate) fn show_balloons(iso: &str, exe: &str, e: &mut ja1front::enter::Entered, screen: &mut ja1front::screen::Screen,
                 _c0: i32, _r0: i32, play: &mut ja1front::play::Play,
                 canvas: &mut Frame, tex: &mut sdl2::render::Texture,
                 events: &mut sdl2::EventPump, pal: &[u8; 768], audio: Option<&sdl2::audio::AudioQueue<i16>>,
                 start: Instant, ticks_done: &mut u64,
                 balloons: Vec<BalloonShow>, locked: bool, in_pass: bool) -> bool {
    // A pass with no balloon leaves the top-row rule alone: this function runs on every pass.
    if balloons.iter().any(|b| b.is_some()) {
        pointer_top(false);
        pointer_left(false);
    }
    for (bn, who) in balloons.into_iter().enumerate() {
        // TimeCompress(0) 0x11DB3 at the top of ShowMercMessage? 0x299B8 and SectorLine? 0x297D4: WaitLeftUp + WaitRightUp
        // come before the voice, the Lock and the picture (live, #31 comment 11937). Only the timer runs in this wait.
        let mut release_ms = 0;
        if who.is_some() {
            let ms = frame::mouse_now();
            if ms.left() || ms.right() {
                if bn == 0 {
                    play.host.sound.speech_stop();
                }
                let begin = ja1front::dostime::game_ticks(start.elapsed());
                let mut mixed = begin;
                let (pl, cur) = (&mut *play, &mut *screen);
                release_ms = speech_buttons_up(canvas, events, true, true, |at| {
                    let now = ja1front::dostime::game_ticks(start.elapsed());
                    pl.mouse_px = at;
                    pl.cursor = cur.cursor;
                    if in_pass {
                        // The library's timer runs now, in the wait; no session inside a pass: the window runs the
                        // front-end's timers of these ticks after it (`balloon_owed`).
                        let n = now.saturating_sub(*ticks_done);
                        pl.host.timer_in_pass(n, false);
                        pl.host.balloon_owed.0 += n;
                    } else {
                        pl.drag_ticks(&mut e.world, now.saturating_sub(*ticks_done));
                    }
                    cur.cursor = pl.cursor;
                    *ticks_done = now;
                    if now > mixed {
                        pl.host.sound.pass((now - mixed) as u32);
                        mixed = now;
                        feed_audio(audio, &mut pl.host.sound);
                    }
                });
                if release_ms > 0 {
                    ja1front::elog!("balloon release start {}", release_ms);
                }
            }
        }
        // PlayHost::say voices only the first balloon of a pass; the others speak when they show.
        if let (true, Some((rec, q, _, nat, _, _))) = (ja1front::balloon::voice_when_shown(bn, release_ms), &who) {
            play.host.reaction_voice(rec, *q as i32, *nat);
        }
        // SectorVictory? 0x3A0B0 stops the combat only after this wait, and no frame comes in the wait (live, #2): the
        // picture under the quote of the last enemy's death still has DONE. The port runs that stop inside the pass.
        let won = ja1front::balloon::victory_quote_holds_combat(who.as_ref().map(|w| w.1 as i32), e.world.combat, e.world.update.turn_clock);
        if won {
            e.world.combat = 1;
        }
        // The view move of the balloon before this one can change the view.
        let mut right = false;
        // ShowMercMessage? 0x299B8: the balloon shows over the old view; the game state already holds the view move.
        let moved = world_view(&e.world);
        if let Some((_, _, _, _, Some(u), _)) = &who {
            set_world_view(&mut e.world, &u.before);
        }
        let (c0, r0) = ja1front::enter::view_tile(&e.world);
        held_gone(play, &e.world, ja1front::pointer::held_gone(screen.cursor.over_map));
        // 0x299B8 hides the path marks after its wait: the picture under the balloon still has them.
        let marks: &[(usize, u8)] = if let Some((_, _, _, _, _, m)) = &who { m } else { &[] };
        ja1front::sighting::show_marks(&mut e.world, marks, true);
        if !marks.is_empty() {
            ja1front::elog!("balloon marks {}", marks.len());
        }
        // The frames get a held item one by one (`held_in_balloon_frame`): the picture under them has none.
        let held_was = play.held_off;
        play.held_off = true;
        let idx = play_frame(iso, exe, e, screen, c0, r0, play, false);
        play.held_off = held_was;
        ja1front::sighting::show_marks(&mut e.world, marks, false);
        if won {
            e.world.combat = 0;
        }
        let (mut v, wait) = match &who {
            Some((rec, q, _, nat, _, _)) => {
                ja1front::elog!("balloon {} {}{}", rec[0x17A], if *nat { "nat " } else { "" }, q);
                // A muted merc has no voice: his words show (mute.rs). The wait ends by itself after the text time.
                let text = ja1front::mute::words(ja1front::ctlpanel::sub_byte(e.world.update.opt_step_text), ja1front::mute::on(rec));
                ja1front::balloon::reaction_screens(iso, exe, rec, *q as i32, *nat, text, &idx)
            }
            None => {
                ja1front::elog!("balloon santino");
                ja1front::balloon::santino_screens(iso, exe, &ja1front::balloon::santino_text(iso, exe, 0), &idx)
            }
        }
        .unwrap_or_else(|c| fail("speech balloon", c));
        // SpeechBalloon? 0x29589: HideMouse?. SpeechWait? 0x283A8 (argument 1): ShowMouse?, also over the map. 0x29765:
        // HidePointer? before the face slides out. 0x297BB: MouseRedraw? at the end.
        let held_item = ja1front::pointer::held_is_pointer(e.world.held[0]);
        pointer_hold_start(screen.cursor.over_map);
        if held_item {
            let over = screen.cursor.over_map;
            let shown: Vec<usize> = (0..v.len()).filter(|&n| ja1front::pointer::held_in_balloon_frame(n, over)).collect();
            ja1front::elog!("balloon held frames {:?} of {}", shown, v.len());
            for &n in &shown {
                if let Some((hx, hy)) = play.mouse_px.frame() {
                    ja1front::pointer::held_on_screen(iso, exe, &e.world, &mut v[n], hx, hy)
                        .unwrap_or_else(|c| fail("pointer", c));
                }
            }
        }
        for (n, f) in v.iter().enumerate() {
            pointer_visible(n == 4 && !held_item);
            blit_canvas(tex, &balloon_on_canvas(f, &idx, n), pal, SW, SH);
            canvas.draw(tex);
            canvas.present();
            // SpeechBalloon? 0x296DA: WaitLeftUp between the face's way in and SpeechWait?.
            if n == 4 {
                let mut mixed = ja1front::dostime::game_ticks(start.elapsed());
                let sound = &mut play.host.sound;
                let ms = speech_buttons_up(canvas, events, true, false, |_| {
                    let now = ja1front::dostime::game_ticks(start.elapsed());
                    if now > mixed {
                        sound.pass((now - mixed) as u32);
                        mixed = now;
                        feed_audio(audio, sound);
                    }
                });
                if ms > 0 {
                    ja1front::elog!("balloon release middle {}", ms);
                }
            }
            let shown = Instant::now();
            let ms = if n == 4 { wait as u64 } else { ja1front::balloon::FRAME_MS as u64 };
            // panel.md step 7 / sound.md "Merc quotes": with a voice the wait ends when the voice ends.
            let voiced = ja1front::balloon::held_voiced(n, 4, play.host.sound.speaking());
            let mut mixed = 0u128;
            // panel.md "Face animation": the face blinks and talks during the wait.
            let mut face = if n == 4 {
                let lip = play.host.sound.speech_lip();
                ja1front::balloon::last_face().map(|sp| ja1front::faceanim::WaitFace::new(sp, lip.as_ref().map(|l| l.0.as_slice()), start.elapsed().as_nanos() as u32 ^ 0x5EED))
            } else {
                None
            };
            // panel.md "Speech balloon" step 7: the weapon text shows over the face while the mouse is on it.
            let wtext = match &who { Some((_, _, t, _, _, _)) if weapon_text_frame(n) => t.clone(), _ => String::new() };
            // SectorLine? 0x29925 and ShowMercMessage? 0x29BDC pass 800 as the last SpeechBalloon? argument: the wait holds
            // 800 ms after the voice (or the text time) ends (live, #2: voice end -> combat end 1.08 s at the last enemy's
            // death). SantinoSpeech? passes 0.
            let hold = if who.is_some() { 800 } else { 0 };
            let rules = ja1front::faceanim::WaitRules { text_ms: ms as i64, voiced, hold, subtitles: ja1front::ctlpanel::sub_byte(e.world.update.opt_step_text),
                                                        has_text: !wtext.is_empty() };
            let mut wait_rules = face.take().map(|wf| ja1front::faceanim::SpeechWait::new(wf, rules));
            let mut cur = f.clone();
            'wait: while balloon_waits(wait_rules.is_some(), shown.elapsed(), ms) {
                let mut input = ja1front::faceanim::WaitInput::default();
                for ev in events.poll_iter() {
                    match ev {
                        Event::KeyDown { keycode: Some(Keycode::Return | Keycode::Escape | Keycode::Space), .. } if n == 4 => input.key = true,
                        Event::MouseButtonDown { mouse_btn, .. } if n == 4 => match mouse_btn {
                            sdl2::mouse::MouseButton::Left => input.left = true,
                            _ => input.right = true,
                        },
                        Event::Quit { .. } => return false,
                        _ => {}
                    }
                }
                if let Some(sw) = wait_rules.as_mut() {
                    let ms_ = frame::mouse_now();
                    play.mouse_px = game_px(canvas, ms_.x(), ms_.y());
                    (input.x, input.y) = play.mouse_px.frame_or_out();
                    // SpeechWait? 0x2817D has its own MousePoll?, also with 0x92DCC at 0: the slide behind the balloon saves this place.
                    ja1front::pointer::mouse_poll((input.x, input.y));
                    input.left = seen_or_held(input.left, ms_.left());
                    input.right = seen_or_held(input.right, ms_.right());
                    input.now = shown.elapsed().as_millis() as i64;
                    if let Some((_, us)) = play.host.sound.speech_lip() {
                        input.played_us = us;
                    }
                    input.playing = play.host.sound.speaking();
                    let step = sw.pass(&input);
                    if step.redraw {
                        cur.clone_from(f);
                        sw.face.spot.paint(&mut cur, sw.face.anim.e, sw.face.anim.m);
                        if step.text {
                            ja1front::elog!("balloon text {}", wtext);
                            ja1front::balloon::wait_text(iso, exe, &mut cur, &sw.face.spot, wtext.as_bytes()).unwrap_or_else(|c| fail("speech balloon", c));
                        } else if rules.has_text {
                            ja1front::elog!("balloon text off");
                        }
                        blit_canvas(tex, &balloon_on_canvas(&cur, &idx, n), pal, SW, SH);
                        canvas.draw(tex);
                        canvas.present();
                    }
                    if step.end.is_some() {
                        right = step.end == Some(ja1front::faceanim::WaitEnd::Right);
                        ja1front::elog!("balloon wait end {:?} at {} quiet {:?} hold {}", step.end.unwrap(), input.now, sw.quiet_since(), hold);
                        break 'wait;
                    }
                } else if any_input(input.key, input.left, input.right) {
                    right = input.right;
                    break 'wait;
                }
                let due = ja1front::dostime::game_ticks(shown.elapsed()) as u128;
                if due > mixed {
                    play.host.sound.pass((due - mixed) as u32);
                    mixed = due;
                    feed_audio(audio, &mut play.host.sound);
                }
                ja1front::dostime::pause(Duration::from_millis(5));
            }
            let face = wait_rules.map(|sw| sw.face);
            face_note(&face);
            if n == 4 {
                // The end of SpeechWait? 0x2866D: StopAllSounds? 0x5CE08 comes before the release wait: a key or a click cuts the voice.
                voice_cut(&mut play.host.sound);
                // The end of SpeechWait? 0x28682: WaitLeftUp + WaitRightUp, and the picture stays until the release.
                let mut mixed = ja1front::dostime::game_ticks(start.elapsed());
                let sound = &mut play.host.sound;
                let px = &mut play.mouse_px;
                let ms = speech_buttons_up(canvas, events, true, true, |at| {
                    *px = at;
                    let now = ja1front::dostime::game_ticks(start.elapsed());
                    if now > mixed {
                        sound.pass((now - mixed) as u32);
                        mixed = now;
                        feed_audio(audio, sound);
                    }
                });
                if ms > 0 {
                    ja1front::elog!("balloon release end {}", ms);
                }
            }
            let at = ja1front::pointer::game_place();
            ja1front::elog!("mouse at balloon end {} {}", at.0, at.1);
        }
        frame::remove_wide_card(ja1front::uirevamp::SurfaceId::BalloonFace);
        frame::remove_wide_card(ja1front::uirevamp::SurfaceId::BalloonText);
        pointer_hold_end(true, screen.cursor.over_map, tactical_ready(e.world.update.screen_drawn), held_item);
        held_gone(play, &e.world, false);
        // panel.md "Other users of Lock": the balloon Locked the game while it showed.
        let now = ja1front::dostime::game_ticks(start.elapsed());
        if pass_owes_ticks(locked, in_pass) {
            let n = now.saturating_sub(*ticks_done);
            play.host.timer_in_pass(n, true);
            play.host.balloon_owed.1 += n;
        } else if locked {
            play.locked_ticks(&mut e.world, false, now.saturating_sub(*ticks_done), false);
        }
        *ticks_done = now;
        // The view moves after the wait, and byte 0x92F65 (the right button) skips that move.
        if let Some((_, _, _, _, Some(u), _)) = &who {
            let before = (u.before.view_x, u.before.view_y);
            if right_undoes_move(right, u.right_skips) {
                // A later focus of the same pass stays: only the message's own move goes back.
                if moved != u.after {
                    set_world_view(&mut e.world, &moved);
                }
            } else {
                set_world_view(&mut e.world, &moved);
                if let Some(sl) = u.slide {
                    ja1front::focus::push_slide(sl);
                }
            }
            ja1front::elog!("balloon view {} {} {} {} {}", if right && u.right_skips { "stays" } else { "moves" }, before.0, before.1, e.world.view_x, e.world.view_y);
            // Inside a pass the slide waits in the list: the window plays it after the pass.
            if !ja1front::balloon::goes_on_after_view_move(in_pass, || window_slides(iso, exe, e, screen, play, canvas, tex, events, pal, ticks_done)) {
                return false;
            }
        }
    }
    true
}

/// The view slides of the last pass or balloon, one frame per step (SlideViewToTile? 0x3F683). False when the window closed.
#[cfg(feature = "gui")]
#[allow(clippy::too_many_arguments)]
pub(crate) fn window_slides(iso: &str, exe: &str, e: &mut ja1front::enter::Entered, screen: &mut ja1front::screen::Screen,
                 play: &mut ja1front::play::Play, canvas: &mut Frame, tex: &mut sdl2::render::Texture,
                 events: &mut sdl2::EventPump, pal: &[u8; 768], ticks_done: &mut u64) -> bool {
    let slides = ja1front::focus::take_slides();
    for sl in &slides {
        ja1front::elog!("window slide {} steps {} ticks", sl.steps, sl.ticks());
        let end = (e.world.view_x, e.world.view_y);
        // SlideViewToTile? 0x3F683: HideMouse?, MouseSavePos2?; the pointer stays off while the view slides.
        let hold = pointer_hold_start(screen.cursor.over_map);
        held_gone(play, &e.world, ja1front::pointer::held_gone(screen.cursor.over_map));
        // MouseSavePos2? 0x67E18 saves the game's place 0x229D00: the last MousePoll?, not the driver's place (#31 evidence).
        let mouse_at = ja1front::pointer::game_place();
        ja1front::pointer::mouse_save(mouse_at);
        ja1front::elog!("mouse saved {} {}", mouse_at.0, mouse_at.1);
        let first = sl.ticks() + 5 - 5 * sl.steps;
        // Plan D part 3 (#98 Insert #15658): on the ui_revamp canvas the shown view slides with the logic view, tile
        // by tile from its place at the start (kept in the sector plus the band), drawn by its own path; the frame
        // after the slide follows the logic view as after any centre.
        let wide0 = frame::wide_view_pic().map(|(wd, _)| wd);
        let mut band_cache = ja1front::uirevamp::BandCache::default();
        let t0 = Instant::now();
        for i in 1..=sl.steps {
            let due = Duration::from_millis(10 * (first + 5 * (i - 1)) as u64);
            while t0.elapsed() < due {
                for ev in events.poll_iter() {
                    if let Event::Quit { .. } = ev {
                        return false;
                    }
                }
                ja1front::dostime::pause(Duration::from_millis(2));
            }
            (e.world.view_x, e.world.view_y) = sl.at(i);
            let (c, r) = ja1front::enter::view_tile(&e.world);
            let idx = play_frame(iso, exe, e, screen, c, r, play, false);
            if let Some(w0) = wide0 {
                // Plan D part 4 B15: one move, from the start corner to the corner centred on the slide's tile.
                let last = ja1front::uirevamp::slide_corner(&w0.m, sl.tile, end, (e.world.view_w, e.world.view_h));
                let corner = ja1front::uirevamp::slide_step_corner((w0.sv.0, w0.sv.1), last, i, sl.steps);
                if i == sl.steps {
                    ja1front::uirevamp::view_set(last);
                }
                let mut wd = w0.with_corner(corner);
                wd.old = (c, r);
                let mut cur = screen.cursor;
                let mut v = ja1front::uirevamp::window_view(iso, exe, &mut e.world, e.tileset, &wd, &mut band_cache, Some(&mut cur),
                                                        play.host.banner.map(|b| (b.text, b.colour)))
                    .unwrap_or_else(|c| fail("wide view", c));
                wide_marks(screen, &e.world, &wd, &mut v);
                ja1front::dlog!("wide slide step {} corner {} {}", i, corner.0, corner.1);
                frame::move_wide_view(wd, v);
            }
            // canvas: frame (view slide: the wide source's shown view moves with it, move_wide_view)
            blit_canvas(tex, &idx, pal, SW, SH);
            canvas.draw(&tex);
            canvas.present();
        }
        (e.world.view_x, e.world.view_y) = end;
        *ticks_done += sl.ticks() as u64;
        // 0x3F70E, 0x3F713: MouseRestorePos2? puts the mouse back to its place at the start, then MouseRedraw?.
        let ms = frame::mouse_now();
        if screen_pixel(canvas, ms.x(), ms.y()) != mouse_at && !unsafe { sdl2::sys::SDL_GetMouseFocus() }.is_null() {
            ja1front::elog!("mouse back {} {}", mouse_at.0, mouse_at.1);
            play.mouse_px = mouse_at.into();
            play.mouse_warp = Some(mouse_at);
        }
        pointer_hold_end(hold, screen.cursor.over_map, e.world.update.screen_drawn != 0, ja1front::pointer::held_is_pointer(e.world.held[0]));
        held_gone(play, &e.world, false);
        ja1front::elog!("window slide end {} ms", t0.elapsed().as_millis());
    }
    play.slide_ticks(&mut e.world, &slides);
    true
}

#[cfg(feature = "gui")]
#[allow(clippy::too_many_arguments)]
pub(crate) fn guide_balloon(iso: &str, exe: &str, op: i32, a: &[i32], sub: bool, base: &[u8], tactical: bool, pal: &[u8; 768],
                 canvas: &mut Frame, tex: &mut sdl2::render::Texture,
                 events: &mut sdl2::EventPump) -> bool {
    // Subtitles on: no face slides in; per part its voice starts, then the text-only merc-face box with the
    // part's text waits (stderr `balloon guide box Q` / `balloon brenda box Q`).
    if sub {
        let Some((who, c, _)) = ja1front::sound::npc_parts(op, a) else { return true };
        let parts = ja1front::balloon::npc_sub_screens(iso, exe, op, a, base, "PANEL_P.PCC")
            .unwrap_or_else(|c| fail("speech balloon", c));
        for (q, scr, wait) in parts {
            ja1front::sound::screen(|s| {
                if !s.has_files() {
                    *s = ja1front::sound::Sound::with_files(iso, exe);
                    s.load_main();
                }
                s.cat_quote(ja1front::sound::CATS[c], who, q);
            });
            ja1front::elog!("balloon {} box {}", ja1front::balloon::npc_name(op), q);
            let shown = if tactical {
                sub_box_frames(&scr, wait, base, pal, canvas, tex, events)
            } else {
                balloon_frames(&[scr], wait, 0, pal, canvas, tex, events)
            };
            if !shown {
                return false;
            }
        }
        return true;
    }
    // The voices start with the balloon (PlayHost / MapHost voice_later); `speech C Q TEXT` per part.
    for l in ja1front::sound::npc_say(Some((iso, exe)), op, a) {
        ja1front::elog!("{}", l);
    }
    ja1front::elog!("balloon {}", ja1front::balloon::npc_name(op));
    let (v, _) = ja1front::balloon::npc_screens(iso, exe, op, a, base).unwrap_or_else(|c| fail("speech balloon", c));
    // SpeechBalloon? 0x29544: one SpeechWait? per part; the first part's voice plays alone, the second part's voice
    // starts after the first wait ended (its hold of 1000 ms passed with the face quiet, or a key ended it).
    let waits = ja1front::balloon::npc_waits(iso, exe, op, a).unwrap_or_else(|c| fail("speech balloon", c));
    let Some((who, c, _)) = ja1front::sound::npc_parts(op, a) else { return true };
    if ja1front::balloon::first_voice_here(waits.len()) {
        ja1front::sound::screen(|s| s.cat_quote(ja1front::sound::CATS[c], who, waits[0].0));
    }
    let parts: Vec<(u32, i64)> = waits.iter().map(|&(_, t, h)| (t, h)).collect();
    balloon_frames_parts(&v, &parts, 4, |k| {
        ja1front::sound::screen(|s| s.cat_quote(ja1front::sound::CATS[c], who, waits[k].0));
    }, pal, canvas, tex, events, tactical.then_some(base))
}

/// strategic.md "Not enough funds", Dismiss: the dismissed merc (team slot k, face x x0, profile p) speaks PST quote
/// 0 on the screen sound; its face slides in over `base` at (x0, 20) and out (Subtitles on: the merc-face box with
/// the text) as the guide's balloon. Returns false when the window closed.
#[cfg(feature = "gui")]
#[allow(clippy::too_many_arguments)]
pub(crate) fn pay_balloon(iso: &str, exe: &str, k: i32, x0: i32, p: i32, nick: &[u8], sub: bool, muted: bool, base: &[u8], pal: &[u8; 768],
               canvas: &mut Frame, tex: &mut sdl2::render::Texture,
               events: &mut sdl2::EventPump) -> bool {
    ja1front::sound::screen(|s| {
        if !s.has_files() {
            *s = ja1front::sound::Sound::with_files(iso, exe);
            s.load_main();
        }
        ja1front::mute::say(s, muted, "PST", p as u8, 0);
    });
    ja1front::elog!("balloon pay {} {} {}", k, x0, p);
    let (v, wait) = ja1front::balloon::pay_screens(iso, exe, x0, p as u8, nick, sub, base).unwrap_or_else(|c| fail("speech balloon", c));
    balloon_frames(&v, wait, if sub { 0 } else { 4 }, pal, canvas, tex, events)
}

/// A merc's morning quote in the window: per box its voice (the name sample comes before quote q, PlayMercVoice 0x24D14
/// in 0x44D28; HatedCheck? loads none) and the balloon of 0x50908 over `base`. Returns false when the window closed.
#[cfg(feature = "gui")]
#[allow(clippy::too_many_arguments)]
pub(crate) fn merc_balloons(iso: &str, exe: &str, s: ja1front::play::MercSay, w: &ja1front::world::World, base: &[u8], pal: &[u8; 768],
                 canvas: &mut Frame, tex: &mut sdl2::render::Texture,
                 events: &mut sdl2::EventPump) -> bool {
    let (boxes, nick) = merc_say_texts(iso, exe, s, w);
    for (q, text) in boxes {
        ja1front::sound::screen(|c| {
            if !c.has_files() {
                *c = ja1front::sound::Sound::with_files(iso, exe);
                c.load_main();
            }
            if let Some((p, m)) = ja1front::play::name_voice(&s, q) {
                ja1front::elog!("voice name {} {}", p, m);
                c.name_voice(p, m);
            }
            // Insert #15349: the Murderer warning about another merc than Ivan has no voice (text only).
            if q == 6 && ja1front::balloon::murder_warning(s.p, s.m, &ja1front::balloon::profile_nick(&w.profiles, s.m)).is_some() {
                ja1front::elog!("voice none murder {} {}", s.p, s.m);
            } else if s.muted {
                ja1front::elog!("voice muted {} {}", s.p, q);
            } else {
                ja1front::elog!("voice quote {} {}", s.p, q);
                c.cat_quote("PST", s.p as u8, q);
            }
        });
        ja1front::elog!("balloon merc {} {} {} quote {}", s.k, s.x0, s.p, q);
        let (v, wait) = ja1front::balloon::text_screens(iso, exe, s.x0, s.p as u8, &nick, s.sub, text, base)
            .unwrap_or_else(|c| fail("speech balloon", c));
        if !balloon_frames(&v, wait, if s.sub { 0 } else { 4 }, pal, canvas, tex, events) {
            return false;
        }
    }
    true
}

/// strategic.md "Firing a merc", host op 328 fire_quote (k, x, y, p): the fired AIM merc speaks AIM quote 9 on the
/// screen sound in the balloon of 0x50908 over `base`, as the dismiss balloon of the funds dialog. Returns false

#[cfg(feature = "gui")]
pub(crate) fn fire_balloon(iso: &str, exe: &str, a: &[i32], nick: &[u8], sub: bool, base: &[u8], pal: &[u8; 768],
                canvas: &mut Frame, tex: &mut sdl2::render::Texture,
                events: &mut sdl2::EventPump) -> bool {
    let arg = |i: usize| a.get(i).copied().unwrap_or(0);
    let (k, x0, y0, p) = (arg(0), arg(1), arg(2), arg(3));
    let muted = ja1front::mute::fired(a);
    let sub = ja1front::mute::words(sub, muted);
    ja1front::sound::screen(|s| {
        if !s.has_files() {
            *s = ja1front::sound::Sound::with_files(iso, exe);
            s.load_main();
        }
        ja1front::mute::say(s, muted, "AIM", p as u8, 9);
    });
    ja1front::elog!("balloon fire {} {} {}{}", k, x0, p, if sub { " box" } else { "" });
    let (v, wait) = ja1front::balloon::fire_screens(iso, exe, x0, y0, p as u8, nick, sub, base).unwrap_or_else(|c| fail("speech balloon", c));
    balloon_frames(&v, wait, if sub { 0 } else { 4 }, pal, canvas, tex, events)
}

/// Plan D part 2 B11 (#98 Insert #15658): the guide's / Brenda's text-only merc-face box (Subtitles on) in a sector.
/// On the `ui_revamp` canvas the box (`question::BOX`) is a card centred on the canvas, as the say-again box, and the
/// frame keeps the screen `base` under it; mod off: the 1.13b frame. The talking face redraws the card.
#[cfg(feature = "gui")]
pub(crate) fn sub_box_frames(scr: &[u8], wait: u32, base: &[u8], pal: &[u8; 768], canvas: &mut Frame,
                  tex: &mut sdl2::render::Texture, events: &mut sdl2::EventPump) -> bool {
    let qb = ja1front::question::BOX;
    let card = CanvasCard::centred("guide box", qb, Outside::Off);
    let on = |f: &[u8], _n: usize| {
        let mut img = f.to_vec();
        if let Some(cc) = card.as_ref() {
            let px = cut_rect(&mut img, base, qb);
            frame::add_wide_card(Some(ja1front::uirevamp::SurfaceId::Question), cc.at, px);
        }
        img
    };
    let r = balloon_frames_inner(&[scr.to_vec()], &[(wait, 0)], 0, &mut |_| {}, pal, canvas, tex, events, &on, Show::Canvas);
    frame::remove_wide_card(ja1front::uirevamp::SurfaceId::Question);
    r
}

/// Shows the frames `v` of a balloon (30 ms each); frame `hold` waits while the voice speaks (or `wait` ms without a
/// voice) until Enter, Escape, Space or a click. Returns false when the window closed.
#[cfg(feature = "gui")]
pub(crate) fn balloon_frames(v: &[Vec<u8>], wait: u32, hold: usize, pal: &[u8; 768],
                  canvas: &mut Frame, tex: &mut sdl2::render::Texture,
                  events: &mut sdl2::EventPump) -> bool {
    balloon_frames_parts(v, &[(wait, 0)], hold, |_| {}, pal, canvas, tex, events, None)
}

/// A click in the wait of a balloon: the left button is a left click, every other button a right click
/// (SpeechWait? 0x28682 reads the left button and "any other button").
#[cfg(feature = "gui")]
pub(crate) fn balloon_click(input: &mut ja1front::faceanim::WaitInput, b: sdl2::mouse::MouseButton) {
    match b {
        sdl2::mouse::MouseButton::Left => input.left = true,
        _ => input.right = true,
    }
}

/// As `balloon_frames` with one wait per part at frame `hold`: `parts` = (text time ms, hold ms after the talk), as
/// SpeechBalloon? 0x29544 runs SpeechWait? once per part. `next(k)` starts part k (k >= 1) after the wait of part
/// k - 1 ended; each wait starts the face again on its clean picture (0x28232 puts the saved face back).
#[cfg(feature = "gui")]
#[allow(clippy::too_many_arguments)]
pub(crate) fn balloon_frames_parts(v: &[Vec<u8>], parts: &[(u32, i64)], hold: usize, mut next: impl FnMut(usize), pal: &[u8; 768],
                        canvas: &mut Frame, tex: &mut sdl2::render::Texture,
                        events: &mut sdl2::EventPump, idx: Option<&[u8]>) -> bool {
    // B11: `idx` = the tactical picture under a slide balloon (the guide and Brenda in a sector): its face box is a
    // card centred on the canvas (`balloon_on_canvas`). None: the frames as they are.
    let on = |f: &[u8], n: usize| match idx { Some(i) => balloon_on_canvas(f, i, n), None => f.to_vec() };
    // Plan D part 2: a balloon of a retail screen (map, office, A.I.M., day end) shows in the floating window.
    let show = if idx.is_some() { Show::Canvas } else { Show::Window };
    let r = balloon_frames_inner(v, parts, hold, &mut next, pal, canvas, tex, events, &on, show);
    if idx.is_some() {
        frame::remove_wide_card(ja1front::uirevamp::SurfaceId::BalloonFace);
        frame::remove_wide_card(ja1front::uirevamp::SurfaceId::BalloonText);
    }
    r
}

#[cfg(feature = "gui")]
#[allow(clippy::too_many_arguments)]
pub(crate) fn balloon_frames_inner(v: &[Vec<u8>], parts: &[(u32, i64)], hold: usize, next: &mut impl FnMut(usize), pal: &[u8; 768],
                        canvas: &mut Frame, tex: &mut sdl2::render::Texture,
                        events: &mut sdl2::EventPump, on: &dyn Fn(&[u8], usize) -> Vec<u8>, show: Show) -> bool {
    // A single held frame is the text-only box of YesNoPrompt? (Subtitles on).
    if hold == 0 && v.len() == 1 {
        prompt_mouse(canvas, events, true);
    }
    for (n, f) in v.iter().enumerate() {
        blit_on(show, tex, &on(f, n), pal, SW, SH);
        canvas.draw(tex);
        canvas.present();
        // SpeechBalloon? 0x296DA: WaitLeftUp between the face's way in and SpeechWait?.
        let fw = ja1front::balloon::frame_wait(n, v.len(), hold);
        if fw.release {
            let ms = speech_buttons_up(canvas, events, true, false, |_| {});
            if ms > 0 {
                ja1front::elog!("balloon release middle {}", ms);
            }
        }
        for (k, &(wait, hold_ms)) in parts.iter().enumerate().take(if n == hold { parts.len() } else { 1 }) {
            if ja1front::balloon::part_restarts(k) {
                next(k);
                ja1front::elog!("balloon part {}", k);
                blit_on(show, tex, &on(f, n), pal, SW, SH);
                canvas.draw(tex);
                canvas.present();
            }
            let shown = Instant::now();
            let ms = if n == hold { wait as u64 } else { ja1front::balloon::FRAME_MS as u64 };
            // With a voice the wait ends when the voice ends; the voice's own length bounds it (a window without an
            // audio device does not play the screen sound).
            let voice = if n == hold { ja1front::sound::screen(|s| s.speech_ms_left()) } else { 0 };
            let voiced = has_voice(voice);
            // panel.md "Face animation": the face blinks and talks during the wait.
            let lip = if n == hold { ja1front::sound::screen(|s| s.speech_lip()) } else { None };
            // A single frame is the text-only merc-face box (Subtitles on): its face talks too.
            let mut face = if fw.face {
                ja1front::balloon::last_face().map(|sp| ja1front::faceanim::WaitFace::new(sp, lip.as_ref().map(|l| l.0.as_slice()), shown.elapsed().as_nanos() as u32 ^ 0x5EED))
            } else {
                None
            };
            // A single held frame is the text-only box: Subtitles are on, only the player ends that wait.
            let rules = ja1front::faceanim::WaitRules { text_ms: ms as i64, voiced, hold: hold_ms, subtitles: hold == 0 && v.len() == 1, has_text: false };
            let mut wait_rules = face.take().map(|wf| ja1front::faceanim::SpeechWait::new(wf, rules));
            'wait: while wait_rules.is_some() || if voiced {
                ja1front::sound::screen(|s| s.speaking()) && shown.elapsed() < Duration::from_millis(voice + 200)
            } else {
                shown.elapsed() < Duration::from_millis(ms + hold_ms as u64)
            } {
                let mut input = ja1front::faceanim::WaitInput::default();
                for ev in events.poll_iter() {
                    match ev {
                        Event::KeyDown { keycode: Some(Keycode::Return | Keycode::Escape | Keycode::Space), .. } if n == hold => input.key = true,
                        Event::MouseButtonDown { mouse_btn, .. } if n == hold => balloon_click(&mut input, mouse_btn),
                        Event::Quit { .. } => return false,
                        _ => {}
                    }
                }
                if let Some(sw) = wait_rules.as_mut() {
                    let ms_ = frame::mouse_now();
                    (input.x, input.y) = screen_pixel(canvas, ms_.x(), ms_.y());
                    input.left |= ms_.left();
                    input.right |= ms_.right();
                    input.now = shown.elapsed().as_millis() as i64;
                    if let Some((_, us)) = ja1front::sound::screen(|s| s.speech_lip()) {
                        input.played_us = us;
                    }
                    // The voice's own length bounds it (a window without an audio device does not play the screen sound).
                    input.playing = voice_plays(ja1front::sound::screen(|s| s.speaking()), shown.elapsed(), voice);
                    let step = sw.pass(&input);
                    if step.redraw {
                        let mut fr = f.clone();
                        sw.face.spot.paint(&mut fr, sw.face.anim.e, sw.face.anim.m);
                        blit_on(show, tex, &on(&fr, n), pal, SW, SH);
                        canvas.draw(tex);
                        canvas.present();
                    }
                    if step.end.is_some() {
                        break 'wait;
                    }
                } else if input.pressed() {
                    break 'wait;
                }
                ja1front::dostime::pause(Duration::from_millis(5));
            }
            let face = wait_rules.map(|sw| sw.face);
            face_note(&face);
            // The end of SpeechWait? 0x2866D, once per part: a key or a click cuts the voice (Jack at the day's end, the maintainer 2026-12-26).
            if n == hold {
                ja1front::sound::screen(voice_cut);
            }
            // The end of SpeechWait? 0x28682: WaitLeftUp + WaitRightUp, and the picture stays until the release.
            if fw.release {
                let ms = speech_buttons_up(canvas, events, true, true, |_| {});
                if ms > 0 {
                    ja1front::elog!("balloon release end {}", ms);
                }
            }
        }
    }
    ja1front::elog!("balloon end");
    true
}

/// The end of a speech wait: the voice stops, also in the middle of a word (stderr `balloon voice cut MS`, MS = what was
/// left). StopAllSounds? also ends the effects; here they play on, as a pass can start later effects before its balloon shows.
#[cfg(feature = "gui")]
pub(crate) fn voice_cut(s: &mut ja1front::sound::Sound) {
    if s.speaking() {
        ja1front::elog!("balloon voice cut {}", s.speech_left().as_millis());
    }
    s.speech_stop();
}

/// The face redraws of the last animated balloon wait (stderr `face anim N`).
#[cfg(feature = "gui")]
pub(crate) fn face_note(face: &Option<ja1front::faceanim::WaitFace>) {
    if let Some(wf) = face {
        ja1front::elog!("face anim {}", wf.redraws);
    }
}

/// ending.md "The title part (program start)" in the window: the films sirtech, title1 (with its cue sounds), title2
/// and the credits with real frame times; Escape stops one film or the credits. Then every sound stops.
#[cfg(feature = "gui")]
pub(crate) fn title_window(iso: &str, exe: &str, subtitles: bool, canvas: &mut Frame,
                tex: &mut sdl2::render::Texture, events: &mut sdl2::EventPump) {
    let dir = std::path::Path::new(exe).parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let mut io = WinSab { canvas, tex, events, dir, iso: iso.to_string(), t0: Instant::now(), quit: false, subtitles };
    ja1front::sound::screen_files(iso, exe);
    let mut s = ja1front::sab::Sab::new();
    let stop = ja1front::ending::title(&mut io, &mut s, &mut ja1front::ending::credits_draw(iso, exe));
    ja1front::elog!("title stop {}", stop as i32);
    ja1front::music::with(|m| m.stop_theme());
    ja1front::sound::screen(|s| s.stop_all());
    if io.quit {
        exit(0);
    }
}

#[cfg(feature = "gui")]
pub(crate) fn win_window(iso: &str, exe: &str, subtitles: bool, v: [i16; 4], text: &str, canvas: &mut Frame,
              tex: &mut sdl2::render::Texture, events: &mut sdl2::EventPump) {
    let dir = std::path::Path::new(exe).parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let mut io = WinSab { canvas, tex, events, dir, iso: iso.to_string(), t0: Instant::now(), quit: false, subtitles };
    ja1front::sound::screen_files(iso, exe);
    use ja1front::sab::SabIo;
    let mut s = ja1front::sab::Sab::new();
    io.timer_start();
    while io.elapsed_ms() < 2000 {
        io.poll_key();
        ja1front::dostime::pause(Duration::from_millis(10));
    }
    let (r, stop) = ja1front::ending::win(&mut io, &mut s, v, &mut ja1front::ending::credits_draw(iso, exe));
    ja1front::elog!("end show WINGAME.SAB {}", r);
    ja1front::elog!("credits stop {}", stop as i32);
    ja1front::music::with(|m| m.stop_theme());
    ja1front::sound::screen(|s| s.stop_all());
    // The DOS text screen: the text at the top left, white on black (font 2).
    let mut buf = vec![0u8; 64000];
    let mut dac = [0u8; 1024];
    dac[4 * 0xFF..4 * 0xFF + 3].copy_from_slice(&[63, 63, 63]);
    if let (Ok(c), Ok(d)) = (ja1front::common(iso), ja1front::panel::panel_data(iso, exe)) {
        let mut t0 = c.remap[0];
        let mut p = ja1front::panel::Painter { d: &d, buf: &mut buf, table0: &mut t0, table29: ja1front::panel::table29(&c) };
        p.text(text.as_bytes(), 4, 4, false, 0xFF, 0, 2);
    }
    ja1front::elog!("rating {}", text);
    while !io.quit {
        io.show(&buf, &dac);
        let mut hit = false;
        for ev in io.events.poll_iter() {
            match ev {
                Event::KeyDown { .. } | Event::MouseButtonDown { .. } => hit = true,
                Event::Quit { .. } => io.quit = true,
                _ => {}
            }
        }
        if hit {
            break;
        }
        ja1front::dostime::pause(Duration::from_millis(20));
    }
}

/// ending.md "The new-game intro" in the window: INTRO\SAT.DAT island.SAB with real waits, films and sounds; then
/// every sound and the music stop (SPEC GAP: front-end choice; Set Difficulty plays none).
#[cfg(feature = "gui")]
pub(crate) fn intro_window(iso: &str, exe: &str, subtitles: bool, canvas: &mut Frame,
                tex: &mut sdl2::render::Texture, events: &mut sdl2::EventPump) {
    let dir = std::path::Path::new(exe).parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let mut io = WinSab { canvas, tex, events, dir: dir.clone(), iso: iso.to_string(), t0: Instant::now(), quit: false, subtitles };
    ja1front::sound::screen_files(iso, exe);
    let t0 = Instant::now();
    match ja1front::ending::play_intro(&mut io, &dir) {
        Some((_, r)) => ja1front::elog!("intro island.SAB {}", r),
        None => ja1front::elog!("intro none"),
    }
    // JA1_SPEED_LOG=1 (world_load.md "Game speed"): the intro's time from START NEW GAME to its end
    if std::env::var("JA1_SPEED_LOG").is_ok_and(|v| v == "1") {
        ja1front::elog!("speed intro {} ms", t0.elapsed().as_millis());
    }
    use ja1front::sab::SabIo;
    io.samples_end();
    io.speech_stop();
    io.music_end();
    if io.quit {
        exit(0);
    }
}

/// ending.md "Game end" steps 3, 4 in the window for end code `code` (2, 3, 4 and above): the end show, then the
/// game-over screen (fade in over 24 levels, a key or a click, fade out over 56 levels).
#[cfg(feature = "gui")]
pub(crate) fn end_window(iso: &str, exe: &str, subtitles: bool, code: i32, canvas: &mut Frame,
              tex: &mut sdl2::render::Texture, events: &mut sdl2::EventPump) {
    let dir = std::path::Path::new(exe).parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let mut io = WinSab { canvas, tex, events, dir, iso: iso.to_string(), t0: Instant::now(), quit: false, subtitles };
    ja1front::sound::screen_files(iso, exe);
    if let Some((_, r)) = ja1front::ending::play_show(&mut io, code) {
        ja1front::elog!("end show {} {}", ja1front::ending::show_member(code).unwrap_or("-"), r);
    }
    // Step 1 of the game-over screen: the music and every sound stop.
    ja1front::music::with(|m| m.stop_theme());
    ja1front::sound::screen(|s| s.stop_all());
    let mut buf = vec![0u8; 64000];
    let Ok(pal) = ja1front::ending::game_over_picture(iso, exe, &mut buf) else { return };
    let mut slot = [0u8; 1024];
    for i in 0..256 {
        slot[4 * i..4 * i + 3].copy_from_slice(&pal[3 * i..3 * i + 3]);
    }
    let mut s = ja1front::sab::Sab::new();
    s.screen = buf;
    use ja1front::sab::SabIo;
    io.fade(&mut s, slot, 24, 0, 256);
    ja1front::elog!("game over screen");
    while !io.quit {
        let mut hit = false;
        for ev in io.events.poll_iter() {
            match ev {
                Event::KeyDown { .. } | Event::MouseButtonDown { .. } => hit = true,
                Event::Quit { .. } => io.quit = true,
                _ => {}
            }
        }
        if hit {
            break;
        }
        ja1front::dostime::pause(Duration::from_millis(10));
    }
    io.fade(&mut s, slot, 56, 256, 0);
}
