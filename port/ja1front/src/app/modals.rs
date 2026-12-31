use sdl2::{event::Event, keyboard::Keycode};

use crate::app::balloons::{intro_window, title_window};
use crate::app::gfx::{
    blit, blit_canvas, blit_on, card_pixel, cut_rect, fade_show, gfx, hold_end, pointer_left,
    pointer_shape, pointer_top, pointer_visible, popup_pointer, question_key, screen_pixel,
    sdl_die, seen_or_held, streaming_tex, warp_frame, wheel_down, CanvasCard, Gfx, Outside, Show,
    POINTER_BOX, POINTER_ON, POINTER_WANT,
};
use crate::app::keys::{button_bits, dos_key_of};
use crate::app::play_state::PlayEnd;
use crate::frame::{self, Frame};
use crate::{die, exit, fail, play_window, Draw, COLS, H, ROWS, SCALE, SH, SW, W};
use ja1front::palette;

#[cfg(feature = "gui")]
/// The 4x window: `draw(sector, c0, r0)` gives the view; PageUp / PageDown change the sector when `sectors`.
pub(crate) fn window(title: &str, draw: &mut Draw, mut sector: i32, mut c0: i32, mut r0: i32, sectors: bool) {

    let sdl = sdl2::init().unwrap_or_else(|e| {
        ja1front::elog!("ja1-port: SDL: {}", e);
        exit(1)
    });
    let video = sdl.video().unwrap_or_else(|m| die(format!("SDL video: {}", m)));
    let mut canvas = Frame::new(video.window("ja1front", W * SCALE, H * SCALE).position_centered(), W, H)
        .unwrap_or_else(|e| sdl_die(e));
    let tc = canvas.texture_creator();
    let mut tex = streaming_tex(&tc, W, H);
    frame::drop_lone_modifiers();
    let mut events = sdl.event_pump().unwrap_or_else(|m| sdl_die(format!("SDL events: {}", m)));
    let mut dirty = true;
    loop {
        if dirty {
            let (idx, pal) = draw(sector, c0, r0);
            match tex.with_lock(None, |buf: &mut [u8], pitch: usize| {
                for y in 0..H as usize {
                    for x in 0..W as usize {
                        let v = idx[y * W as usize + x] as usize * 3;
                        let d = y * pitch + x * 3;
                        buf[d..d + 3].copy_from_slice(&pal[v..v + 3]);
                    }
                }
            }) {
                Ok(()) => frame::sdl_ok("texture lock"),
                Err(e) => frame::sdl_err("texture lock", &e),
            }
            canvas.window_mut().set_title(&if sectors {
                format!("{}: sector {} at ({}, {})", title, sector, c0, r0)
            } else {
                format!("{} at ({}, {})", title, c0, r0)
            }).ok();
            dirty = false;
        }
        canvas.draw(&tex);
        canvas.present();
        let ev = events.wait_event();
        let (oc, or, os) = (c0, r0, sector);
        match ev {
            Event::Quit { .. } | Event::KeyDown { keycode: Some(Keycode::Escape), .. } => break,
            Event::KeyDown { keycode: Some(k), .. } => match k {
                Keycode::Left => c0 = (c0 - 1).max(0),
                Keycode::Right => c0 = (c0 + 1).min(56 - COLS),
                Keycode::Up => r0 = (r0 - 1).max(0),
                Keycode::Down => r0 = (r0 + 1).min(56 - ROWS),
                Keycode::PageUp if sectors => sector = (sector - 1).max(1),
                Keycode::PageDown if sectors => sector = (sector + 1).min(60),
                _ => {}
            },
            _ => {}
        }
        dirty |= (oc, or, os) != (c0, r0, sector);
    }
}

/// A question box in the window (panel.md "Question box" input): `imgs` = the screen with no button, NO, OK
/// pressed. Y / N / Enter / Escape (question::key_answer) or a press and release on a button answers; true = yes.
#[cfg(feature = "gui")]
/// panel.md "The Control Panel": passes until it closes; (result, Show Paths turned off). A left press acts when
/// the button comes up, at the place of the press.
#[allow(clippy::too_many_arguments)]
pub(crate) fn control_panel_loop(cv: &mut Frame, tx: &mut sdl2::render::Texture,
                      ev: &mut sdl2::EventPump, iso: &str, exe: &str, base: &[u8], pal: &[u8; 768],
                      w: &mut ja1front::world::World, host: &mut ja1front::play::PlayHost, restore: bool,
                      mouse: &sdl2::mouse::MouseUtil) -> (i32, bool) {
    pointer_top(false);
    pointer_left(false);
    // panel.md "The Control Panel" Opening step 2: the mouse stays inside the map view while the panel shows, and
    // 1.13b draws its pointer over the panel: the pointer is on for the whole panel, also when it opens with the mouse
    // over the map (MENU -> OPT, key F10; Insert #15179). The old wish comes back after it (the next pass decides).
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            pointer_visible(self.0);
        }
    }
    let _restore = Restore(POINTER_WANT.with(|v| v.get()));
    pointer_visible(true);
    popup_pointer("control panel");
    use sdl2::event::Event;
    use sdl2::keyboard::Keycode;
    use sdl2::mouse::MouseButton;
    let (c, d) = (ja1front::common(iso).unwrap_or_else(|c| fail("palette", c)),
                  ja1front::panel::panel_data(iso, exe).unwrap_or_else(|c| fail("panel", c)));
    let quick = w.base.get(21285).is_some_and(|&b| b != 0);
    // The window always has sound and music (SDL audio), so both drivers count as installed.
    let mut cp = ja1front::ctlpanel::Panel::open(w, quick, restore, w.sound_setup.sound_driver, w.sound_setup.music_driver);
    let mut img = base.to_vec();
    let mut table0 = c.remap[0];
    // #98 ui_revamp: the clear card of the panel (ctlpanel::paint_card), painted with the frame.
    let (mut card, mut card_t0) = (vec![0u8; 320 * 200], c.remap[0]);
    let mut hide = false;
    let mut press: Option<(i32, i32)> = None;
    // Insert #15513 part 3 (rule 1): on the ui_revamp canvas the panel text is a clear card centred on the canvas (the
    // map shows round and under it), not at its 1.13b place in the old view patch. A canvas pixel maps back to the
    // frame through the card; a pixel outside the card goes to the card edge (the 1.13b mouse box clamp, no warp).
    let ccard = CanvasCard::centred("panel", ja1front::ctlpanel::RECT, Outside::Edge);
    let wide_at = ccard.map(|c| c.at);
    let screen_pixel = |cv: &Frame, x: i32, y: i32| card_pixel(cv, ccard, x, y);
    loop {
        let (mut left, mut esc) = (None, false);
        for e in ev.poll_iter() {
            match e {
                Event::KeyDown { keycode: Some(Keycode::Escape), .. } => esc = true,
                Event::MouseButtonDown { mouse_btn: MouseButton::Left, x, y, .. } => press = Some(screen_pixel(cv, x, y)),
                Event::MouseButtonUp { mouse_btn: MouseButton::Left, .. } => left = press.take(),
                _ => {}
            }
        }
        let ms = frame::mouse_now();
        // panel.md "The Control Panel" Opening step 2: the mouse stays inside the map view while the panel is open.
        let (px, py) = screen_pixel(cv, ms.x(), ms.y());
        let (bx0, by0, bx1, by1) = ja1front::ctlpanel::mouse_box(w.view_w, w.view_h, w.opt_onscreen as i32);
        let (cx, cy) = (px.clamp(bx0, bx1), py.clamp(by0, by1));
        if panel_warps((cx, cy), (px, py), cv.window().window_flags()) {
            warp_frame(&mouse, cv, cx, cy);
        }
        let (mx, my) = left.unwrap_or_else(|| press.unwrap_or((cx, cy)));
        let out = cp.pass(w, mx, my, left.is_some(), esc);
        for _ in 0..out.clicks {
            host.sound.sfx(0, 0x2B11, 20, 1);
        }
        host.sound.fx_off = ja1front::ctlpanel::fx_off(w);
        let fx_off = host.sound.fx_off;
        ja1front::sound::screen(|s| s.fx_off = fx_off);
        if let Some(on) = out.music {
            ja1front::music::with(|m| m.switch(on));
        }
        if out.hide_marks {
            let n = ja1front::play::show_paths_off(w, host);
            ja1front::elog!("control panel marks {} -> {}", n, w.update.marks_n);
            hide = true;
        }
        if let Some(k) = out.toggled {
            ja1front::elog!("control panel {} {}", k, ja1front::ctlpanel::get(w, k));
        }
        {
            let mut p = ja1front::panel::Painter { d: &d, buf: &mut img, table0: &mut table0, table29: ja1front::panel::table29(&c) };
            ja1front::ctlpanel::paint(&mut p, base, &cp.log);
        }
        if wide_at.is_some() {
            let mut p = ja1front::panel::Painter { d: &d, buf: &mut card, table0: &mut card_t0, table29: ja1front::panel::table29(&c) };
            ja1front::ctlpanel::paint_card(&mut p, &cp.log);
        }
        cp.log.clear();
        if let Some(at) = wide_at {
            frame::add_wide_clear_card(Some(ja1front::uirevamp::SurfaceId::Panel), at,
                                       ja1front::ctlpanel::rect_px(&card, ja1front::ctlpanel::RECT));
            blit_canvas(tx, base, pal, SW, SH);
        } else {
            blit_canvas(tx, &img, pal, SW, SH);
        }
        cv.draw(tx);
        cv.present();
        if let Some(r) = out.close {
            return (r, hide);
        }
        ja1front::dostime::pause(std::time::Duration::from_millis(10));
    }
}

/// #82 help card: an FNV-1a sum of the world's save bytes and soldier records (the window test's "no world write").
#[cfg(feature = "gui")]
pub(crate) fn help_world_sum(w: &ja1front::world::World) -> u64 {
    w.save_bytes().iter().chain(w.soldiers.iter()).fold(0xcbf29ce484222325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

/// #82 help card (Insert #14228, not 1.13b): the card over a copy of the tactical frame `base` until H, Escape or a
/// click outside the tabs closes it. The game loop does not run meanwhile (the caller skips the elapsed ticks: the
/// clock stands still); no world byte, no random number. A closing click closes at its release, so the game sees
/// neither the press nor the release.
#[cfg(feature = "gui")]
pub(crate) fn help_card_loop(cv: &mut Frame, tx: &mut sdl2::render::Texture, ev: &mut sdl2::EventPump, iso: &str, exe: &str,
                  base: &[u8], pal: &[u8; 768], selected: u8) {
    use ja1front::helpcard::{self, Act, Key};
    use sdl2::event::Event;
    use sdl2::keyboard::Keycode;
    use sdl2::mouse::MouseButton;
    pointer_top(false);
    pointer_left(false);
    let (c, d) = (ja1front::common(iso).unwrap_or_else(|c| fail("palette", c)),
                  ja1front::panel::panel_data(iso, exe).unwrap_or_else(|c| fail("panel", c)));
    let mut table0 = c.remap[0];
    let mut card = helpcard::Card::open();
    let mut closing = false;
    let mut draw = true;
    // Insert #15263 part 2b: on the ui_revamp canvas the card is a canvas card centred on the big view (the map shows
    // round it); a mouse pixel maps from the canvas card to the card's place in the 320 x 200 frame, (-1, -1) outside.
    let ccard = CanvasCard::centred("help", (helpcard::X, helpcard::Y, helpcard::W, helpcard::H), Outside::Off);
    let wide_at = ccard.map(|c| c.at);
    let screen_pixel = |cv: &Frame, x: i32, y: i32| card_pixel(cv, ccard, x, y);
    loop {
        let mut acts = Vec::new();
        for e in ev.poll_iter() {
            match e {
                // Insert #14531 item 8: the volume keys of the tactical view (+ - . , as TacticalKeyHandler, live
                // in 1.13b: number row -, Shift+=, ., , and the keypad) also act while the card is open.
                Event::KeyDown { keycode: Some(k), keymod, .. }
                    if matches!(dos_key_of(k, keymod), Some((b'+' | b'-' | b'.' | b',', 0))) =>
                {
                    let c = dos_key_of(k, keymod).unwrap().0;
                    if ja1front::sound::press_volume_key(c).is_some() {
                        let v = ja1front::sound::volumes();
                        ja1front::elog!("help card volume key {} music {} sound {}", c as char, v.music, v.sound);
                        draw = true;
                    }
                }
                Event::KeyDown { keycode: Some(k), repeat: false, .. } => acts.push(card.key(match k {
                    Keycode::H => Key::H,
                    Keycode::Escape => Key::Escape,
                    Keycode::Left | Keycode::Kp4 => Key::Left,
                    Keycode::Right | Keycode::Kp6 => Key::Right,
                    Keycode::Up | Keycode::Kp8 => Key::Up,
                    Keycode::Down | Keycode::Kp2 => Key::Down,
                    Keycode::Return | Keycode::KpEnter => Key::Enter,
                    _ => Key::Other,
                })),
                Event::MouseButtonDown { mouse_btn: b @ (MouseButton::Left | MouseButton::Right), x, y, .. } => {
                    let (px, py) = screen_pixel(cv, x, y);
                    match card.press(b == MouseButton::Left, px, py) {
                        Act::Close => closing = true,
                        a => acts.push(a),
                    }
                }
                Event::MouseButtonUp { mouse_btn: MouseButton::Left | MouseButton::Right, .. } if closing => {
                    acts.push(Act::Close)
                }
                Event::MouseWheel { y: dy, direction, .. } if dy != 0 && !closing => {
                    let shift = frame::shift_down();
                    acts.push(card.wheel(wheel_down(dy, direction), shift));
                }
                Event::MouseButtonUp { mouse_btn: MouseButton::Left, .. } => card.release(),
                // Insert #14542 / #14547: the MODS row and the tab under the pointer light up at once.
                Event::MouseMotion { x, y, mousestate, .. } => {
                    let (px, py) = screen_pixel(cv, x, y);
                    // Insert #14638 todo 3: a drag on a VOLUME track moves through the levels
                    if mousestate.left() {
                        if let Some(a) = card.drag_to(px) {
                            acts.push(a);
                        }
                    }
                    if card.drag.is_none() && card.hover_at(px, py) {
                        ja1front::dlog!("help card hover row {:?} tab {:?}", card.hover, card.tab_hover);
                        draw = true;
                    }
                }
                Event::Window { .. } => draw = true,
                Event::Quit { .. } => acts.push(Act::Close),
                _ => {}
            }
        }
        for a in acts {
            match a {
                Act::Close => {
                    ja1front::elog!("help card closes page {}", helpcard::page_name(card.page));
                    card.closed();
                    return;
                }
                Act::Page(_) => {
                    draw = true;
                    ja1front::elog!("help card page {}", helpcard::page_name(card.page));
                }
                Act::Flip(k) => {
                    draw = true;
                    match helpcard::flip(k) {
                        Some((v, file)) => ja1front::elog!("help card switch {} {} file {}", helpcard::mod_keys()[k],
                                                      helpcard::mod_opt(k).values[v].0, file),
                        None => ja1front::elog!("help card switch {} setup only", helpcard::mod_keys()[k]),
                    }
                }
                Act::Redraw => draw = true,
                Act::LogFlip(r) => {
                    draw = true;
                    ja1front::elog!("{}", helpcard::log_flip(r));
                }
                Act::Vol(j, k) => {
                    draw = true;
                    let v = helpcard::set_level(j, k);
                    let vs = ja1front::sound::volumes();
                    ja1front::elog!("help card volume {} level {} = {} music {} sound {} master {}", helpcard::VOL_NAMES[j], k,
                              v, vs.music, vs.sound, ja1front::sound::digital_master());
                }
                Act::None => {}
            }
        }
        if draw {
            let mut img = base.to_vec();
            {
                let mut p = ja1front::panel::Painter { d: &d, buf: &mut img, table0: &mut table0, table29: ja1front::panel::table29(&c) };
                helpcard::draw(&mut p, &card, &helpcard::Switches::live(), selected);
            }
            if let Some(at) = wide_at {
                let mut keep = img.clone();
                let px = cut_rect(&mut keep, base, (helpcard::X, helpcard::Y, helpcard::W, helpcard::H));
                frame::add_wide_card(Some(ja1front::uirevamp::SurfaceId::Help), at, px);
                blit_canvas(tx, base, pal, SW, SH);
                cv.draw(tx);
                cv.present();
            } else {
                blit_canvas(tx, &img, pal, SW, SH);
            }
            draw = false;
        }
        // (the canvas picture shows only after a blit: it is presented above at each draw)
        if wide_at.is_none() {
            cv.draw(tx);
            cv.present();
        }
        ja1front::dostime::pause(std::time::Duration::from_millis(10));
    }
}

/// QuestionBox? 0x279B1 in the window: the mouse place goes to MouseSavePos2?, a mouse outside the box moves to
/// (237, 102), then the wait. These boxes have the return flag 0 (0x27AF0): the mouse stays where the answer left it.
#[cfg(feature = "gui")]
pub(crate) fn question_box(cv: &mut Frame, tx: &mut sdl2::render::Texture, ev: &mut sdl2::EventPump, imgs: &[Vec<u8>],
                pal: &[u8; 768]) -> bool {
    question_box_under(cv, tx, ev, imgs, pal, None)
}

/// `question_box` with the picture `under` the box (the tactical frame that `question::screens` drew it on): on the
/// ui_revamp canvas the box then leaves the 1.13b frame and draws once, as the card (Plan D part 2, B17 "Alt+S / Alt+R
/// quick box drawn twice"). None: the frame keeps the box (its old place may show through the old view patch).
#[cfg(feature = "gui")]
pub(crate) fn question_box_under(cv: &mut Frame, tx: &mut sdl2::render::Texture, ev: &mut sdl2::EventPump, imgs: &[Vec<u8>],
                      pal: &[u8; 768], under: Option<&[u8]>) -> bool {
    let ms = frame::mouse_now();
    let at = screen_pixel(cv, ms.x(), ms.y());
    ja1front::pointer::mouse_save(at);
    if let Some((x, y)) = ja1front::confirm::open_warp(at) {
        warp_frame(&cv.window().subsystem().sdl().mouse(), cv, x, y);
        ja1front::elog!("question mouse {} {} from {} {}", x, y, at.0, at.1);
    }
    question_loop_under(cv, tx, ev, imgs, pal, None, under)
}

#[cfg(feature = "gui")]
thread_local! {
    /// The last `question_loop` ended because the window closed (its caller takes it).
    pub(crate) static QUESTION_CLOSED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(feature = "gui")]
pub(crate) fn question_loop(cv: &mut Frame, tx: &mut sdl2::render::Texture,
                 ev: &mut sdl2::EventPump, imgs: &[Vec<u8>], pal: &[u8; 768],
                 anim: Option<&ja1front::sanim::Anim>) -> bool {
    question_loop_under(cv, tx, ev, imgs, pal, anim, None)
}

/// `question_loop` with the picture `under` the box (see `question_box_under`).
#[cfg(feature = "gui")]
pub(crate) fn question_loop_under(cv: &mut Frame, tx: &mut sdl2::render::Texture,
                       ev: &mut sdl2::EventPump, imgs: &[Vec<u8>], pal: &[u8; 768],
                       anim: Option<&ja1front::sanim::Anim>, under: Option<&[u8]>) -> bool {
    pointer_top(false);
    pointer_left(false);
    // QuestionBox? 0x279B1 calls ShowMouse? 0x673AC before QuestionWait? 0x2538C, and ShowMouse? does not test the
    // over-map byte 0x284F13: the pointer shows in every question box, also when the box opens with the mouse over the
    // tactical map (Alt+S / Alt+R, Insert #14870). The old wish comes back after the box (the next pass decides again).
    struct Restore(bool, bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            POINTER_BOX.with(|v| v.set(self.1));
            pointer_visible(self.0);
        }
    }
    let _restore = Restore(POINTER_WANT.with(|v| v.get()), POINTER_BOX.with(|v| v.get()));
    POINTER_BOX.with(|v| v.set(false));
    pointer_visible(true);
    ja1front::elog!("question pointer {}", POINTER_ON.with(|v| v.get()).unwrap_or(false) as u8);
    use sdl2::event::Event;
    use sdl2::mouse::MouseButton;
    // panel.md "The travel animation": a wait row loops in the picture frame (frame k at each step, k = 0 .. n − 2).
    let mut frame: Option<usize> = None;
    let mut step = ja1front::dostime::Instant::now();
    // Insert #15513 part 3 (rule 1): on the ui_revamp canvas the box (drawn in the old 1.13b view patch, which the
    // canvas does not show) is a card centred on the canvas; a canvas pixel maps back to the frame through the card,
    // a pixel outside the card is no frame pixel (-1, -1: no button, the click does nothing).
    let qb = ja1front::question::BOX;
    let ccard = CanvasCard::centred("question", qb, Outside::Off);
    let wide_at = ccard.map(|c| c.at);
    let screen_pixel = |cv: &Frame, x: i32, y: i32| card_pixel(cv, ccard, x, y);
    let mut show = |cv: &mut Frame, n: usize, frame: Option<usize>| {
        let mut img = imgs[n].clone();
        if let (Some(a), Some(k)) = (anim, frame) {
            a.put(&mut img, k);
        }
        if let Some(at) = wide_at {
            let px = match under {
                Some(u) => cut_rect(&mut img, u, qb),
                None => cut_rect(&mut img.clone(), &imgs[n], qb),
            };
            frame::add_wide_card(Some(ja1front::uirevamp::SurfaceId::Question), at, px);
        }
        // Insert #15732 B20: over a retail screen (the island map: no canvas) the box shows in the floating window.
        blit_on(if wide_at.is_some() { Show::Canvas } else { Show::Window }, tx, &img, pal, SW, SH);
        cv.draw(tx);
        cv.present();
    };
    show(cv, 0, None);
    let mut down: Option<usize> = None;
    let mut hold = None;
    loop {
        if let Some(a) = anim {
            if frame.is_none() || step.elapsed().as_millis() as u32 >= a.ms {
                let k = frame.map_or(0, |k| if k + 1 >= a.shown() { 0 } else { k + 1 });
                frame = Some(k);
                step = ja1front::dostime::Instant::now();
                show(cv, down.map_or(0, |k| 1 + k), frame);
            }
        }
        let evs: Vec<Event> = ev.poll_iter().collect();
        for e in evs {
            match e {
                Event::KeyDown { keycode: Some(k), .. } => {
                    if let Some(yes) = question_key(k, down.is_some()) {
                        ja1front::elog!("question answer {}", yes as u8);
                        return yes;
                    }
                }
                Event::MouseButtonDown { mouse_btn: MouseButton::Left, x, y, .. } if down.is_none() => {
                    let (sx, sy) = screen_pixel(cv, x, y);
                    down = ja1front::question::button_at(sx, sy);
                    if let Some(k) = down {
                        hold = Some(ja1front::pointer::ButtonHold::press((sx, sy)));
                        // sound.md "Button sounds": press = IN, release = OUT
                        ja1front::sound::screen_button_loaded(0);
                        show(cv, 1 + k, frame);
                    }
                }
                Event::MouseButtonUp { mouse_btn: MouseButton::Left, .. } => {
                    if let Some(k) = down {
                        // (on the canvas the press frame pixel has no window place: the pointer stays at the press)
                        if wide_at.is_none() {
                            hold_end(cv, hold);
                        }
                        ja1front::sound::screen_button_loaded(1);
                        ja1front::elog!("question answer {}", (k == 1) as u8);
                        return k == 1;
                    }
                }
                // SPEC GAP: closing the window during the question answers "no".
                Event::Quit { .. } => {
                    QUESTION_CLOSED.with(|q| q.set(true));
                    return false;
                }
                _ => {}
            }
        }
        ja1front::dostime::pause(std::time::Duration::from_millis(10));
    }
}

/// #91 mod restore_list: the list (restorelist.rs) over `base` until an answer; the picked row, None = no. The pointer
/// shows as in the question box and moves to OK when it is outside the list.
#[cfg(feature = "gui")]
#[allow(clippy::too_many_arguments)]
pub(crate) fn restore_choose(cv: &mut Frame, tx: &mut sdl2::render::Texture, ev: &mut sdl2::EventPump, iso: &str, exe: &str,
                  base: &[u8], pal: &[u8; 768], rows: &[ja1front::restorelist::Row]) -> Option<usize> {
    use ja1front::restorelist::{self as rl, Act};
    use sdl2::event::Event;
    use sdl2::mouse::MouseButton;
    if rows.is_empty() {
        return None;
    }
    let rect = rl::frame(rows.len());
    let ms = frame::mouse_now();
    let at = screen_pixel(cv, ms.x(), ms.y());
    ja1front::pointer::mouse_save(at);
    if !((rect.0..rect.0 + rect.2).contains(&at.0) && (rect.1..rect.1 + rect.3).contains(&at.1)) {
        let ok = rl::BUTTONS[1];
        warp_frame(&cv.window().subsystem().sdl().mouse(), cv, ok.0 + 19, ok.1 + 8);
    }
    pointer_top(false);
    pointer_left(false);
    struct Restore(bool, bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            POINTER_BOX.with(|v| v.set(self.1));
            pointer_visible(self.0);
        }
    }
    let _restore = Restore(POINTER_WANT.with(|v| v.get()), POINTER_BOX.with(|v| v.get()));
    POINTER_BOX.with(|v| v.set(false));
    pointer_visible(true);
    let ccard = CanvasCard::centred("question", rect, Outside::Off);
    let show = |cv: &mut Frame, tx: &mut sdl2::render::Texture, l: &rl::List| {
        let mut img = rl::draw(iso, exe, base, rows, l.sel, l.down).unwrap_or_else(|c| fail("restore list", c));
        if let Some(c) = ccard {
            let px = cut_rect(&mut img, base, rect);
            frame::add_wide_card(Some(ja1front::uirevamp::SurfaceId::Question), c.at, px);
        }
        blit_on(if ccard.is_some() { Show::Canvas } else { Show::Window }, tx, &img, pal, SW, SH);
        cv.draw(tx);
        cv.present();
    };
    let mut l = rl::List::new(rows.len());
    ja1front::elog!("restore list rows {}", rows.len());
    show(cv, tx, &l);
    loop {
        let evs: Vec<Event> = ev.poll_iter().collect();
        for e in evs {
            let act = match e {
                Event::KeyDown { keycode: Some(Keycode::Up), .. } => l.step(-1),
                Event::KeyDown { keycode: Some(Keycode::Down), .. } => l.step(1),
                Event::KeyDown { keycode: Some(k), .. } => question_key(k, l.down.is_some()).map_or(Act::None, |yes| l.answer(yes)),
                Event::MouseButtonDown { mouse_btn: MouseButton::Left, x, y, .. } => {
                    let (sx, sy) = card_pixel(cv, ccard, x, y);
                    let a = l.press(sx, sy);
                    if l.down.is_some() && a == Act::Show {
                        ja1front::sound::screen_button_loaded(0);
                    }
                    a
                }
                Event::MouseButtonUp { mouse_btn: MouseButton::Left, .. } => {
                    let a = l.release();
                    if a != Act::None {
                        ja1front::sound::screen_button_loaded(1);
                    }
                    a
                }
                Event::MouseButtonDown { mouse_btn: MouseButton::Right, .. } if l.down.is_none() => l.answer(false),
                Event::Quit { .. } => Act::Done(None),
                _ => Act::None,
            };
            match act {
                Act::None => {}
                Act::Show => {
                    ja1front::elog!("restore list row {}", l.sel);
                    show(cv, tx, &l);
                }
                Act::Done(pick) => {
                    ja1front::elog!("restore list answer {:?}", pick);
                    frame::remove_wide_card(ja1front::uirevamp::SurfaceId::Question);
                    return pick;
                }
            }
        }
        ja1front::dostime::pause(std::time::Duration::from_millis(10));
    }
}

/// Waits for a key or a mouse button.
#[cfg(feature = "gui")]
pub(crate) fn wait_press(ev: &mut sdl2::EventPump) {
    use sdl2::event::Event;
    loop {
        let evs: Vec<Event> = ev.poll_iter().collect();
        if evs.iter().any(|e| matches!(e, Event::KeyDown { .. } | Event::MouseButtonDown { .. } | Event::Quit { .. })) {
            return;
        }
        ja1front::dostime::pause(std::time::Duration::from_millis(10));
    }
}

/// The salary box (op 297, 0x2573C): a left press on a tested button shows its pressed face (sound 0), the release
/// shows it up again (sound 1) and presses it; the box has no keys. Returns the offer (NO = 0).
#[cfg(feature = "gui")]
pub(crate) fn raise_loop(cv: &mut Frame, tx: &mut sdl2::render::Texture,
              ev: &mut sdl2::EventPump, b: &mut ja1front::salary::Screen, pal: &[u8; 768]) -> i16 {
    pointer_top(false);
    pointer_left(false);
    use sdl2::event::Event;
    use sdl2::mouse::MouseButton;
    let show = |cv: &mut Frame, tx: &mut sdl2::render::Texture, img: &[u8]| {
        // Over the morning's island map: the floating window (plan D part 1).
        blit(tx, img, pal, SW, SH);
        cv.draw(tx);
        cv.present();
    };
    show(cv, tx, &b.img);
    let mut down: Option<usize> = None;
    let mut hold = None;
    loop {
        let evs: Vec<Event> = ev.poll_iter().collect();
        for e in evs {
            match e {
                Event::MouseButtonDown { mouse_btn: MouseButton::Left, x, y, .. } if down.is_none() => {
                    let (sx, sy) = screen_pixel(cv, x, y);
                    down = b.button_at(sx, sy);
                    if let Some(k) = down {
                        hold = Some(ja1front::pointer::ButtonHold::press((sx, sy)));
                        ja1front::sound::screen_button_loaded(0);
                        b.face(k, true);
                        show(cv, tx, &b.img);
                    }
                }
                Event::MouseButtonUp { mouse_btn: MouseButton::Left, .. } => {
                    if let Some(k) = down.take() {
                        hold_end(cv, hold);
                        ja1front::sound::screen_button_loaded(1);
                        b.face(k, false);
                        let r = b.press(k);
                        let o = b.offer();
                        ja1front::elog!("window raise press {} offer {}", k, o.cur);
                        show(cv, tx, &b.img);
                        if let Some(v) = r {
                            return v;
                        }
                    }
                }
                // SPEC GAP: closing the window during the box answers NO.
                Event::Quit { .. } => return 0,
                _ => {}
            }
        }
        ja1front::dostime::pause(std::time::Duration::from_millis(10));
    }
}

/// Mod `micky` (#123): the gun dealer's panel over the morning's island map, until CANCEL and the end of his last line (a
/// press or a key ends that at once). The island map under it follows each trade. false = the window closes.
#[cfg(feature = "gui")]
pub(crate) fn micky_loop(cv: &mut Frame, tx: &mut sdl2::render::Texture, ev: &mut sdl2::EventPump, map: &mut ja1front::mapui::MapUi,
              w: &mut ja1front::world::World, art: &ja1front::mickyui::Art, shop: &mut ja1front::mickyui::Shop) -> bool {
    use ja1front::mickyui::{button_at, key_named, Key};
    use sdl2::event::Event;
    use sdl2::mouse::MouseButton;
    pointer_top(false);
    pointer_left(false);
    pointer_visible(true);
    let mut said = usize::MAX;
    let mut talk = art.talk(shop.line, false, 0);
    let mut began = ja1front::dostime::Instant::now();
    let (mut down, mut hold): (Option<Key>, _) = (None, None);
    let mut last = None;
    let mut leaves = false;
    let open = loop {
        if said != shop.said {
            said = shop.said;
            ja1front::sound::screen(|s| s.speech_raw("micky", ja1front::sound::RATE as i32, 100, &art.voice(shop.line)));
            talk = art.talk(shop.line, ja1front::sound::screen(|s| s.speaking()), w.day as u32 * 64 + said as u32);
            began = ja1front::dostime::Instant::now();
            ja1front::elog!("micky speaks {} ms {} pages {}", shop.line, talk.ms, art.pages(shop.line).len());
        }
        let ms = began.elapsed().as_millis() as u64;
        if leaves && talk.over(ms) {
            break true;
        }
        let now = (said, talk.page(ms), talk.mouth(ms), down, shop.sell, shop.sel);
        if last != Some(now) {
            if last.is_some_and(|l| l.0 == now.0 && l.1 != now.1) {
                ja1front::elog!("micky page {}", now.1);
            }
            last = Some(now);
            // Over the morning's island map: the floating window (plan D part 1).
            blit(tx, &art.draw(&map.img, &map.pal, w, shop, now.1, now.2, down), &map.pal, SW, SH);
            cv.draw(tx);
            cv.present();
        }
        let mut press = None;
        let (mut quit, mut skip) = (false, false);
        let ok = shop.ok(w);
        let live = |k: &Key| *k != Key::Ok || ok; // a dim OK is no button
        let evs: Vec<Event> = ev.poll_iter().collect();
        for e in evs {
            match e {
                Event::Quit { .. } => quit = true,
                Event::KeyDown { repeat: false, .. } | Event::MouseButtonDown { .. } if leaves => skip = true,
                Event::KeyDown { keycode: Some(k), repeat: false, .. } if down.is_none() && press.is_none() => press = key_named(&k.name()).filter(live),
                Event::MouseButtonDown { mouse_btn: MouseButton::Left, x, y, .. } if down.is_none() && press.is_none() => {
                    let (sx, sy) = screen_pixel(cv, x, y);
                    down = button_at(sx, sy).filter(live);
                    if down.is_some() {
                        hold = Some(ja1front::pointer::ButtonHold::press((sx, sy)));
                        ja1front::sound::screen_button_loaded(0);
                    }
                }
                Event::MouseButtonUp { mouse_btn: MouseButton::Left, .. } if down.is_some() => {
                    hold_end(cv, hold);
                    press = down.take();
                }
                _ => {}
            }
        }
        if quit || skip {
            break !quit;
        }
        if let Some(k) = press {
            ja1front::sound::screen_button_loaded(1);
            let deals = shop.deals;
            leaves = shop.press(w, art.item_types(), k);
            ja1front::elog!("window micky press {:?} sell {} sel {} deals {}", k, shop.sell as u8, shop.sel, shop.deals);
            if deals != shop.deals {
                map.redraw(w).unwrap_or_else(|c| fail("map", c));
            }
        }
        ja1front::dostime::pause(std::time::Duration::from_millis(10));
    };
    ja1front::sound::screen(|s| s.speech_stop());
    ja1front::elog!("window micky closed deals {}", shop.deals);
    open
}

/// ContinueDayPrompt 0x4FF00 in the window (quicksave::continue_prompt); true = go on from QUICK.SAV.
#[cfg(feature = "gui")]
pub(crate) fn continue_prompt(iso: &str, exe: &str, dir: Option<&std::path::PathBuf>, g: &mut Gfx) -> bool {
    struct Win<'a> {
        iso: &'a str,
        exe: &'a str,
        dir: Option<&'a std::path::PathBuf>,
        g: &'a mut Gfx,
        tex: sdl2::render::Texture<'a>,
        pal8: [u8; 768],
    }
    impl ja1front::quicksave::ContinueIo for Win<'_> {
        fn fade(&mut self, pal: &[u8; 768], n: i32, from: i32, to: i32) {
            fade_show(&mut self.g.canvas, &mut self.tex, &[0u8; (SW * SH) as usize], pal, n, from, to, Show::Window);
        }
        fn flush(&mut self) {
            if self.g.events.poll_iter().fold(false, |q, e| q || matches!(e, sdl2::event::Event::Quit { .. })) {
                exit(0);
            }
        }
        fn show_pointer(&mut self) {
            pointer_shape(0);
        }
        fn ask(&mut self, q: (&[u8], &str)) -> bool {
            let imgs = ja1front::quicksave::continue_box(self.iso, self.exe, q).unwrap_or_else(|c| fail("question box", c));
            question_box(&mut self.g.canvas, &mut self.tex, &mut self.g.events, &imgs, &self.pal8)
        }
        fn hide_pointer(&mut self) {
            pointer_visible(false);
        }
        fn delete_day_files(&mut self) {
            if let Some(d) = self.dir {
                ja1front::quicksave::delete_day_files(d);
            }
        }
    }
    let pal = ja1front::quicksave::start_palette(iso, exe).unwrap_or_else(|c| fail("AIMSCRN.PCX", c));
    let tc = g.canvas.texture_creator();
    let tex = streaming_tex(&tc, SW, SH);
    // The original's pointer stays off until the fade in ends.
    pointer_visible(false);
    let mut w = Win { iso, exe, dir, g, tex, pal8: ja1front::eod::scale_palette(&pal) };
    let yes = ja1front::quicksave::continue_prompt(&pal, &mut w);
    // The menu and the map do not switch the pointer on themselves.
    pointer_visible(true);
    ja1front::elog!("{}", if yes { "continue day yes" } else { "continue day no, day files deleted" });
    yes
}

/// The window from the main menu (world_load.md section 12): the menu screens, then the game from the office; Leave
/// opens the menu again.
#[cfg(feature = "gui")]
pub(crate) fn menu_window(iso: &str, exe: &str, dir: Option<std::path::PathBuf>) -> ! {
    let seed = ja1front::world::start_seed();
    menu_loop(iso, exe, dir, gfx("ja1front: main menu", iso, exe), None, seed, false)
}

/// The menu loop of `menu_window`; with `world` (a game ended in the window: ending.md "Game end" step 4) the menu
/// opens again as after a game, with that world for Continue.
/// `seed`: main_ 0x10150 and InitProgramWorld? 0x377B0 seed the numbers from the clock once, and the stream goes on over
/// every game of the run. The port seeds each next game from the clock again (JA1_SEED: tests).
/// One window event on the main menu: Up and Down queue the extended key bytes (0, 0x48) and (0, 0x50), Enter the
/// byte 13 (MainMenu? reads them through GetKey); Some((x, y, press)) = the mouse at window place (x, y), press = a
/// left press there.
#[cfg(feature = "gui")]
pub(crate) fn menu_event(ev: &Event, keys: &mut std::collections::VecDeque<u8>) -> Option<(i32, i32, bool)> {
    match *ev {
        Event::MouseMotion { x, y, .. } => Some((x, y, false)),
        Event::MouseButtonDown { mouse_btn: sdl2::mouse::MouseButton::Left, x, y, .. } => Some((x, y, true)),
        Event::KeyDown { keycode: Some(Keycode::Up), .. } => {
            keys.extend([0, 0x48]);
            None
        }
        Event::KeyDown { keycode: Some(Keycode::Down), .. } => {
            keys.extend([0, 0x50]);
            None
        }
        Event::KeyDown { keycode: Some(Keycode::Return | Keycode::KpEnter), .. } => {
            keys.push_back(13);
            None
        }
        _ => None,
    }
}

/// The Control Panel puts the mouse back into its box only when the mouse is out of the box and the window has
/// the input focus (a window in the background does not take the desktop pointer).
#[cfg(feature = "gui")]
pub(crate) fn panel_warps(clamped: (i32, i32), at: (i32, i32), window_flags: u32) -> bool {
    clamped != at && (window_flags & sdl2::sys::SDL_WindowFlags::SDL_WINDOW_INPUT_FOCUS as u32) != 0
}

#[cfg(feature = "gui")]
pub(crate) fn menu_loop(iso: &str, exe: &str, dir: Option<std::path::PathBuf>, g: Gfx, world: Option<ja1front::world::World>, seed: u32, resume: bool) -> ! {
    use std::time::Duration;
    let mut g = g;
    let mut m = ja1front::menu::Menu::new(iso, exe, dir.clone()).unwrap_or_else(|c| fail("menu", c));
    if resume {
        // #91 restore list: no title part and no menu before the game.
    } else if world.is_some() {
        m.reopen();
    } else if std::env::var("JA1_TITLE").map_or(true, |v| v != "0") {
        // The program start: the title part, then the main menu (JA1_TITLE=0 skips it: the window tests).
        let tc = g.canvas.texture_creator();
        let mut tex = streaming_tex(&tc, SW, SH);
        g.canvas.window_mut().set_title("ja1front: title").ok();
        // InitMainDatMouse 0x36F90: the pointer stays off through the title part; then the mouse goes to the middle of the
        // screen with the arrow shape.
        let start = ja1front::startup::START;
        pointer_visible(!start.pointer_off);
        // config.rs title_films = off (JA1_TITLE_FILMS=0, port option): no films; the mouse start stays.
        if ja1front::config::on(ja1front::config::TITLE_FILMS) {
            title_window(iso, exe, ja1front::ctlpanel::sub_byte(ja1front::world::World::program_start_subtitles(exe) as u8), &mut g.canvas, &mut tex, &mut g.events);
        } else {
            ja1front::elog!("title films off");
        }
        ja1front::elog!("start mouse {} {}", start.mouse.0, start.mouse.1);
        warp_frame(&g.sdl.mouse(), &g.canvas, start.mouse.0, start.mouse.1);
        pointer_visible(true);
    }
    let mut world = world;
    let mut keys = std::collections::VecDeque::new();
    let mut mouse = if std::env::var("JA1_TITLE").map_or(true, |v| v != "0") { ja1front::startup::START.mouse } else { (0, 0) };
    // world_load.md section 12 "Continue last day in progress?": at the program start with QUICK.SAV the day goes on
    // from it (the menu does not show first).
    let mut seed = seed;
    // #150 office_save: a game that ended in the office is newer than QUICK.SAV; Continue Game loads it.
    let mut quick_start = resume || world.is_none() && !ja1front::exitsave::waits(dir.as_deref()) && dir.as_ref().is_some_and(|d| ja1front::iso::any_case(&d.join("QUICK.SAV")).exists()) && continue_prompt(iso, exe, dir.as_ref(), &mut g);
    loop {
        if quick_start {
            ja1front::record::start(exe, "quick continue");
            let w = ja1front::world::World::new_game(iso, exe, 0, 0).unwrap_or_else(|e| die(format!("world: {}", e)));
            let mut e = ja1front::enter::Entered { loaded: Box::new(w.clone()), world: w, tileset: 0, seed, draws: 0 };
            let mut screen = ja1front::screen::Screen::new(iso, exe, &mut e.world).unwrap_or_else(|c| fail("faces", c));
            let pal = palette(iso, 0).unwrap_or_else(|c| fail("palette", c));
            let (end, g2) = play_window(iso, exe, "ja1front", &mut e, &mut screen, &pal, 0, 0, dir.clone(), g, false, true);
            g = g2;
            if end == PlayEnd::Closed {
                exit(0);
            }
            world = Some(e.world);
            seed = ja1front::world::start_seed();
            if end == PlayEnd::Resume {
                quick_start = true;
                continue;
            }
            m.reopen();
        }
        let o = {
            let tc = g.canvas.texture_creator();
            let mut tex = streaming_tex(&tc, SW, SH);
            g.canvas.window_mut().set_title("ja1front: main menu").ok();
            // panel.md "The mouse pointer": the main menu shows the shape set last (0 at the program start and after a game)
            pointer_shape(0);
            loop {
                ja1front::dostime::pause(Duration::from_millis(10));
                let mut down = false;
                for evt in g.events.poll_iter() {
                    match evt {
                        Event::Quit { .. } => exit(0),
                        e => {
                            if let Some((x, y, press)) = menu_event(&e, &mut keys) {
                                mouse = screen_pixel(&g.canvas, x, y);
                                down |= press;
                            }
                        }
                    }
                }
                let left = seen_or_held(down, frame::mouse_now().left());
                let o = m.poll(mouse.0, mouse.1, left, &mut keys);
                for l in m.lines.drain(..) {
                    ja1front::elog!("{}", l);
                }
                // Insert #13553: config.rs intro = off (JA1_INTRO=0) skips the film; START NEW GAME goes on to Set
                // Difficulty with the same fades and pointer shape 202.
                let film = std::mem::take(&mut m.intro);
                if film && !ja1front::config::on(ja1front::config::INTRO) {
                    ja1front::elog!("intro off");
                    pointer_shape(202);
                } else if film {
                    let sub = world.as_ref().map_or_else(|| ja1front::ctlpanel::sub_byte(ja1front::world::World::program_start_subtitles(exe) as u8), |w| ja1front::ctlpanel::sub_byte(w.update.opt_step_text));
                    intro_window(iso, exe, sub, &mut g.canvas, &mut tex, &mut g.events);
                    keys.clear();
                    // panel.md "The mouse pointer": shape 202 after the intro (Set Difficulty, Set Quick-Save Mode)
                    pointer_shape(202);
                }
                // world_load.md "Fades of the menu screens": one level per vertical retrace.
                for (img, pal, n, from, to) in std::mem::take(&mut m.fades) {
                    for p in ja1front::office::fade(&pal, n, from, to) {
                        blit(&mut tex, &img, &ja1front::eod::scale_palette(&p), SW, SH);
                        g.canvas.draw(&tex);
                        g.canvas.present();
                        ja1front::dostime::pause(Duration::from_micros(14_286));
                    }
                }
                if let Some((x, y)) = m.warp.take() {
                    mouse = (x, y);
                    warp_frame(&g.sdl.mouse(), &g.canvas, x, y);
                }
                if let Some(o) = o {
                    // Every choice ends with a fade out (above): the screen stays black.
                    break o;
                }
                blit(&mut tex, &m.buf, &ja1front::eod::scale_palette(&m.pal), SW, SH);
                g.canvas.draw(&tex);
                g.canvas.present();
            }
        };
        let w = match o {
            ja1front::menu::Outcome::NewGame(d, q) => {
                ja1front::record::start(exe, "new game");
                ja1front::events::loaded("new", None);
                let mut n = ja1front::world::World::new_game_after(iso, exe, d, q, world.as_ref())
                    .unwrap_or_else(|e| die(format!("world: {}", e)));
                // strategic.md "The day replay": no new game writes replay_carry (the original's byte is not in a save).
                match world.as_ref() {
                    Some(old) => n.replay_carry = old.replay_carry,
                    None => n.sound_cfg_options(exe),
                }
                n
            }
            // Section 12: Continue at the program start uses the program-start world.
            ja1front::menu::Outcome::Continue => match {
                ja1front::record::start(exe, "continue");
                ja1front::events::loaded("continue", None);
                world.take().or_else(|| ja1front::exitsave::load(iso, exe, dir.as_deref()))
            } {
                Some(w) => w,
                None => ja1front::world::World::program_start(iso, exe).unwrap_or_else(|e| die(format!("world: {}", e))),
            },
            ja1front::menu::Outcome::Exit => exit(0),
        };
        let mut e = ja1front::enter::Entered { loaded: Box::new(w.clone()), world: w, tileset: 0, seed, draws: 0 };
        let mut screen = ja1front::screen::Screen::new(iso, exe, &mut e.world).unwrap_or_else(|c| fail("faces", c));
        let pal = palette(iso, 0).unwrap_or_else(|c| fail("palette", c));
        let (end, g2) = play_window(iso, exe, "ja1front", &mut e, &mut screen, &pal, 0, 0, dir.clone(), g, true, false);
        g = g2;
        if end == PlayEnd::Closed {
            exit(0);
        }
        world = Some(e.world);
        seed = ja1front::world::start_seed();
        quick_start = end == PlayEnd::Resume;
        if !quick_start {
            m.reopen();
        }
    }
}

/// soldier_update.md "Traverse to a neighbour sector", the popup over `base` at (x0, y0): the pick (0 NORTH, 1 WEST,
/// 2 EAST, 3 SOUTH) and the mouse point at its end (travprompt::Prompt = the loop of TraversePrompt 0x1CBA8). The
/// original reads the button levels; a press and release inside one poll here counts as held in that poll. After the
/// loop it waits until both buttons are up (WaitLeftUp, WaitRightUp).
#[cfg(feature = "gui")]
#[allow(clippy::too_many_arguments)]
pub(crate) fn trav_choose(canvas: &mut Frame, tex: &mut sdl2::render::Texture,
               events: &mut sdl2::EventPump, pal: &[u8; 768], screen: &ja1front::screen::Screen, iso: &str, exe: &str,
               base: &[u8], x0: i32, y0: i32) -> (Option<usize>, (i32, i32)) {
    let mut prompt = ja1front::travprompt::Prompt::new(x0, y0);
    popup_pointer("trav");
    let mut first = true;
    let (mut pick, mut at);
    // Insert #15513 part 3 (rule 1): on the ui_revamp canvas the popup is a card: under the canvas strip at its 1.13b
    // place to the strip when it opens from the TRAV button (corner under the strip), else (key T, corner in the old
    // view patch) centred on the canvas. A canvas pixel on the card maps back to the frame through it; any other pixel
    // is no frame pixel (-1, -1: off the popup).
    let wide_l = frame::wide_src_layout();
    let mut wide_at: Option<((i32, i32, i32, i32), (i32, i32, i32, i32))> = None;
    if let Some(l) = wide_l {
        // Plan D part 3: the popup's own rect (strips::trav_popup_rect), no pixel diff.
        {
            let r = ja1front::strips::trav_popup_rect(x0, y0);
            let at = if y0 < 30 {
                (l.strip.0 + r.0, l.strip.1 + r.1, r.2, r.3)
            } else {
                ja1front::uirevamp::centre_card(&l, (r.2, r.3))
            };
            ja1front::elog!("wide card trav at {} {} {} {} corner {} {} from {} {}", at.0, at.1, at.2, at.3, x0, y0, r.0, r.1);
            wide_at = Some((at, r));
        }
    }
    let ccard = wide_at.map(|(at, r)| CanvasCard { at, org: (r.0, r.1), out: Outside::Off });
    let screen_pixel = |cv: &Frame, x: i32, y: i32| card_pixel(cv, ccard, x, y);
    'outer: loop {
        // One key per poll, as GetKey; the keys after the one that ends the popup stay out of the game.
        let (mut keys, mut pressed, mut quit) = (Vec::new(), 0u8, false);
        for ev in events.poll_iter() {
            match ev {
                Event::KeyDown { keycode: Some(k), .. } => {
                    let c = k.into_i32();
                    if (0..128).contains(&c) {
                        keys.push(c as u8);
                    }
                }
                Event::MouseButtonDown { mouse_btn: sdl2::mouse::MouseButton::Left, .. } => pressed |= 1,
                Event::MouseButtonDown { mouse_btn: sdl2::mouse::MouseButton::Right, .. } => pressed |= 2,
                // SPEC GAP: closing the window while the popup is open closes it with no pick.
                Event::Quit { .. } => quit = true,
                _ => {}
            }
        }
        let ms = frame::mouse_now();
        at = screen_pixel(canvas, ms.x(), ms.y());
        let buttons = button_bits(pressed, ms.left(), ms.right());
        keys.reverse();
        loop {
            let s = prompt.poll(at.0, at.1, buttons, keys.pop());
            pick = s.pick;
            if first || s.redraw {
                first = false;
                let mut f = base.to_vec();
                screen.trav_popup(iso, exe, x0, y0, s.lit, &mut f).unwrap_or_else(|c| fail("traverse popup", c));
                ja1front::elog!("trav popup lit {:?}", s.lit);
                if let Some((at, r)) = wide_at {
                    let px = cut_rect(&mut f.clone(), &f, r);
                    frame::add_wide_card(Some(ja1front::uirevamp::SurfaceId::Trav), at, px);
                    // the frame keeps no popup (its old place may show on the canvas map)
                    f.copy_from_slice(base);
                }
                blit_canvas(tex, &f, pal, SW, SH);
                canvas.draw(tex);
                canvas.present();
            }
            if s.done {
                break 'outer;
            }
            if quit {
                pick = None;
                break 'outer;
            }
            if keys.is_empty() {
                break;
            }
        }
        ja1front::dostime::pause(std::time::Duration::from_millis(10));
    }
    // WaitLeftUp, WaitRightUp: the release events stay in the queue for the main loop.
    loop {
        events.pump_events();
        let ms = frame::mouse_now();
        if !ms.left() && !ms.right() {
            break;
        }
        ja1front::dostime::pause(std::time::Duration::from_millis(10));
    }
    ja1front::elog!("trav popup close {:?}", pick);
    (pick, at)
}

/// #97 mod menu_bar: the MENU list over `base` (the frame with MENU pressed) until a pick or a close
/// (menubar::List). No game tick runs meanwhile. After the loop it waits until both buttons are up and drops the mouse
/// button events, so the click that closed the list does nothing else. Returns the pick and the mouse point.
#[cfg(feature = "gui")]
#[allow(clippy::too_many_arguments)]
pub(crate) fn menu_choose(canvas: &mut Frame, tex: &mut sdl2::render::Texture, events: &mut sdl2::EventPump, pal: &[u8; 768],
               screen: &ja1front::screen::Screen, iso: &str, exe: &str, base: &[u8], grey: [bool; 6])
               -> (Option<ja1front::menubar::Item>, (i32, i32)) {
    let mut list = ja1front::menubar::List::new(grey);
    let (mut pick, mut at);
    ja1front::elog!("menu list open grey {:?}", grey);
    popup_pointer("menu list");
    // Insert #15513 part 3 (rule 1): on the ui_revamp canvas the list (its plate hangs over the old 1.13b view patch,
    // which the canvas does not show) is a card under the canvas strip, at its 1.13b place to the strip; a canvas pixel
    // on the card maps back to the frame through it, any other pixel as before (the strip's MENU button).
    let pl = ja1front::menubar::PLATE;
    let wide_at = frame::wide_src_layout().map(|l| (l.strip.0 + pl.0, l.strip.1 + pl.1, pl.2, pl.3));
    if let Some(at) = wide_at {
        ja1front::elog!("wide card menu list at {} {} {} {}", at.0, at.1, at.2, at.3);
    }
    let ccard = wide_at.map(|at| CanvasCard { at, org: (pl.0, pl.1), out: Outside::Canvas });
    let screen_pixel = |cv: &Frame, x: i32, y: i32| card_pixel(cv, ccard, x, y);
    'outer: loop {
        let (mut keys, mut pressed, mut quit) = (Vec::new(), 0u8, false);
        for ev in events.poll_iter() {
            match ev {
                Event::KeyDown { keycode: Some(k), .. } => keys.push(k.into_i32()),
                Event::MouseButtonDown { mouse_btn: sdl2::mouse::MouseButton::Left, .. } => pressed |= 1,
                Event::MouseButtonDown { mouse_btn: sdl2::mouse::MouseButton::Right, .. } => pressed |= 2,
                Event::Quit { .. } => quit = true,
                _ => {}
            }
        }
        let ms = frame::mouse_now();
        at = screen_pixel(canvas, ms.x(), ms.y());
        let buttons = button_bits(pressed, ms.left(), ms.right());
        keys.reverse();
        loop {
            let s = list.poll(at.0, at.1, buttons, keys.pop());
            pick = s.pick;
            if s.redraw {
                let mut f = base.to_vec();
                screen.menu_list(iso, exe, s.lit, &grey, &mut f).unwrap_or_else(|c| fail("menu list", c));
                if let Some(at) = wide_at {
                    // Plan D part 2 (B2, Insert #15647 "MENU list draws twice"): the list leaves the 1.13b frame (its
                    // old place shows on the canvas map through the view patch) and draws once, as the card.
                    let px = cut_rect(&mut f, base, pl);
                    frame::add_wide_card(Some(ja1front::uirevamp::SurfaceId::MenuList), at, px);
                }
                blit_canvas(tex, &f, pal, SW, SH);
                canvas.draw(tex);
                canvas.present();
                ja1front::elog!("menu list lit {:?}", s.lit.map(|k| ja1front::menubar::ITEMS[k].name()));
            }
            if s.done {
                break 'outer;
            }
            if quit {
                pick = None;
                break 'outer;
            }
            if keys.is_empty() {
                break;
            }
        }
        ja1front::dostime::pause(std::time::Duration::from_millis(10));
    }
    loop {
        events.pump_events();
        let ms = frame::mouse_now();
        if !ms.left() && !ms.right() {
            break;
        }
        ja1front::dostime::pause(std::time::Duration::from_millis(10));
    }
    // The release events (and any event of the wait) go: the closing click does nothing else.
    for _ in events.poll_iter() {}
    // Plan D part 2: the list closed, so its card leaves the canvas (the popup of the pick, e.g. the OPT panel under
    // its shade, opens over the view with no list).
    frame::remove_wide_card(ja1front::uirevamp::SurfaceId::MenuList);
    ja1front::elog!("menu list close {}", pick.map_or("none", |p| p.name()));
    (pick, at)
}
