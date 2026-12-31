use std::time::Duration;

use sdl2::{event::Event, keyboard::Keycode};

use ja1front::dostime::Instant;

use crate::app::balloons::{end_window, fire_balloon, guide_balloon, merc_balloons, pay_balloon, win_window};
use crate::app::gfx::{
    aim_event, box_wait, fade_show, fade_show8, mouse_bits, pointer_box, pointer_shape,
    pointer_visible, prompt_mouse, warp_frame, window_wait_ms, OfficePointer, Show,
};
use crate::app::hosts::{confirm_win, DayEndWin, WinEod};
use crate::app::keys::{aim_music_fade_now, buttons_up, office_key, OfficeKey};
use crate::app::modals::{question_loop, raise_loop};
use crate::app::play_state::{LoopFlow, PassFlags, PlayWin};
use crate::frame::{self, Frame};
use crate::{blit, die, exit, fail, println, screen_pixel, wheel_down, SH, SW};

pub(crate) fn play_day(st: &mut PlayWin<'_, '_>, pass: &mut PassFlags) -> LoopFlow {
    if st.play.left && !st.play.day.map_open && !st.map.open {
        // Section 9 steps 1..3 after the sector was left (and its end-of-day screen closed), then the map.
        // Op 319 guide_offer asks in the merc-face question box (strategic.md "The guide's advice" 13) over the
        // island map: pictures with no button / NO / OK pressed for the next guide's profile.
        let gp = st.e.world.guides_hired.wrapping_add(60);
        let imgs: Vec<Vec<u8>> = [None, Some(0), Some(1)].into_iter()
            .map(|pr| st.map.guide_offer_img(&st.e.world, gp, pr).unwrap_or_else(|c| fail("map", c))).collect();
        let mpal = st.map.pal;
        // The day-end screen keeps the POSTPAN.PCC palette of ReplayScreenInit? 0x64274 (replaypic::postpan_palette).
        let dpal = ja1front::replaypic::postpan_palette(st.exe).unwrap_or_else(|c| fail("postpan", c));
        let cv = &mut st.canvas as *mut Frame;
        let tx = &mut st.tex as *mut sdl2::render::Texture<'_> as *mut sdl2::render::Texture<'static>;
        let ev = &mut st.events as *mut sdl2::EventPump;
        let gw = &st.e.world as *const ja1front::world::World;
        st.play.host.guide_ask = Some(Box::new(move |p: i32| -> bool {
            if p != gp as i32 {
                // SPEC GAP front-end: the pictures are made for guides_hired + 60 before the steps.
                ja1front::elog!("guide offer for profile {} (pictures for {}): no", p, gp);
                return false;
            }
            // The day ended (smoke_play asserts this line: the box waits for an answer).
            ja1front::elog!("guide offer asks (profile {})", p);
            // SAFETY: as for the day start question below (day_steps runs inside this round of the loop).
            unsafe {
                prompt_mouse(&*cv, &*ev, ja1front::ctlpanel::subtitles(&*gw));
                question_loop(&mut *cv, &mut *tx, &mut *ev, &imgs, &mpal, None)
            }
        }));
        // Section 9 step 1, "Not enough funds": the dialog polls the window over the assignment picture with its
        // message box; op 275 asks in the merc-face question box ("Don't pay NICK?").
        let mpm = &mut st.map as *mut ja1front::mapui::MapUi;
        let mp = mpm as *const ja1front::mapui::MapUi;
        let wp = &st.e.world as *const ja1front::world::World;
        // Op 301: the payroll screen (strategic.md "The payroll screen") over the replay screen, its screens at
        // their times and its sounds; its last screen stays under "Not enough funds".
        let (piso, pexe) = (st.iso.to_string(), st.exe.to_string());
        st.play.host.pointer = Some(Box::new(pointer_shape));
        st.play.host.show_mouse = Some(Box::new(|| pointer_visible(true)));
        let mut limit_was = None;
        st.play.host.mouse_limit = Some(Box::new(move |l| {
            frame::set_limit(l);
            if limit_was != Some(l) {
                ja1front::elog!("mouse limit {} {} {} {}", l.0, l.1, l.2, l.3);
                limit_was = Some(l);
            }
        }));
        let place_mouse = st.sdl.mouse();
        st.play.host.mouse_place = Some(Box::new(move |x, y| {
            // SAFETY: as for pay_win below.
            let c = unsafe { &*cv };
            warp_frame(&place_mouse, c, x, y);
            ja1front::elog!("mouse place {} {}", x, y);
        }));
        st.play.host.payroll_show = Some(Box::new(move |under: Option<&[u8]>| {
            // SAFETY: as for pay_win below.
            let (cv, tx, map, w) = unsafe { (&mut *cv, &mut *tx, &mut *mpm, &*wp) };
            map.redraw(w).unwrap_or_else(|c| fail("map", c));
            let steps = map.payroll_steps(w, under).unwrap_or_else(|c| fail("payroll", c));
            let mut names = Vec::new();
            ja1front::sound::screen_main(&piso, &pexe);
            for st in &steps {
                if let Some((fx, rate, vol, n)) = st.sound {
                    ja1front::sound::screen(|x| x.sfx(fx, rate, vol, n));
                    names.push(ja1front::sound::main_name(fx));
                }
                blit(tx, &st.screen, &dpal, SW, SH);
                cv.draw(tx);
                cv.present();
                // strategic.md "The payroll screen": waits on the game clock (world_load.md "Game speed")
                ja1front::dostime::sleep(st.ms as i64);
            }
            Some(format!("payroll steps {} sounds {}", steps.len(), names.join(" ")))
        }));
        // strategic.md "The day-end screen": the OK buttons 15 (replay screen) and 16 (payroll screen) wait for
        // a left press in their hit area: the press sound, the pressed face until the left button is up, the
        // up face, the release sound. Closing the window ends the program (#36 C: the original is a DOS
        // program in DOSBox-X, whose window close kills the game at once; re-queued, the event died in the
        // payroll / xp polls and the day ran on).
        let (diso, dexe) = (st.iso.to_string(), st.exe.to_string());
        // The last picture of the payroll wait, for the fade out at the end of DayEndScreen? (0x65F9C).
        let dayend_last: std::rc::Rc<std::cell::RefCell<Option<Vec<u8>>>> = Default::default();
        {
            let last = dayend_last.clone();
            st.play.host.dayend_fade = Some(Box::new(move |shot: Option<(&[u8], &[u8; 768])>| {
                // SAFETY: as for pay_win below.
                let (cv, tx) = unsafe { (&mut *cv, &mut *tx) };
                // strategic.md "The day-end screen": 24 steps, 256 -> 0, in the POSTPAN.PCC palette.
                if let Some((pic, pal)) = shot {
                    fade_show8(cv, tx, pic, pal, 24, 256, 0, Show::Window);
                    ja1front::elog!("day-end faded out (replay screen)");
                } else if let Some(pic) = last.borrow_mut().take() {
                    fade_show8(cv, tx, &pic, &dpal, 24, 256, 0, Show::Window);
                    ja1front::elog!("day-end faded out");
                }
            }));
        }
        let last = dayend_last.clone();
        st.play.host.dayend_win = Some(Box::new(move |w: &mut ja1front::world::World, b: u8,
                                                   shot: Option<(&[u8], &[u8; 768])>| -> i32 {
            // SAFETY: as for pay_win below; the world comes as the loop's own argument.
            let (cv, tx, ev, map) = unsafe { (&mut *cv, &mut *tx, &mut *ev, &mut *mpm) };
            let (mut s, pal) = match shot {
                Some((s, p)) => (s.to_vec(), *p),
                // The payroll wait starts on the screen the morning left: PayDayDialog? ends with the team slot
                // marks (PAID, 0x4558F), and every later redraw pairs DrawBassMap 0x4420C with
                // DrawTeamSlotMarks? 0x4508C (live shot 2026-11-05: the marks stay under the Fire question).
                None => match map.payroll {
                    Some(_) => (map.payroll_again(w).unwrap_or_else(|c| fail("payroll", c)), dpal),
                    None => return 0,
                },
            };
            ja1front::dayloop::dayend_ok_face(&mut s, &diso, &dexe, b, false);
            ja1front::elog!("day-end wait {}", b);
            let mut host = DayEndWin { question: None, cv, tx, ev, map, w, s, pal, iso: &diso, exe: &dexe, b, at: (0, 0), buttons: 0,
                                       keys: Default::default(), tip: Default::default() };
            host.show();
            match ja1front::dayend::wait(&mut host, b) {
                ja1front::dayend::End::Exit => 3,
                _ => {
                    ja1front::elog!("day-end ok {}", b);
                    if b == 16 {
                        *last.borrow_mut() = Some(host.s.clone());
                    }
                    0
                }
            }
        }));
        // Ops 282..287 (strategic.md "The experience count"): the counts on the payroll screen with their waits
        // and click sounds; Escape drops the waits and the clicks.
        {
            let (xiso, xexe) = (st.iso.to_string(), st.exe.to_string());
            let mut xv: Option<ja1front::xpcount::XpView> = None;
            st.play.host.xp_op = Some(Box::new(move |op: i32, a: &[i32]| {
                // SAFETY: as for pay_win below.
                let (cv, tx, ev, map, w) = unsafe { (&mut *cv, &mut *tx, &mut *ev, &*mpm, &*wp) };
                if xv.is_none() {
                    let faces = map.faces(w).unwrap_or_else(|c| fail("faces", c));
                    let under = map.payroll.clone().unwrap_or_else(|| vec![0u8; 64000]);
                    xv = Some(ja1front::xpcount::XpView::new(&xiso, &xexe, &w.soldiers[..9 * 0x200], &faces,
                                                             &w.stat_changed, &under).unwrap_or_else(|c| fail("xp", c)));
                }
                let v = xv.as_mut().unwrap();
                let evr: *mut sdl2::EventPump = ev;
                let mut esc = || {
                    let mut hit = false;
                    // SAFETY: the out closure below polls the same pump only while esc does not run.
                    for evt in unsafe { &mut *evr }.poll_iter() {
                        if let Event::KeyDown { keycode: Some(Keycode::Escape), .. } = evt {
                            hit = true;
                        }
                    }
                    hit
                };
                let l = v.op(&xiso, &xexe, op, a, &w.soldiers[..9 * 0x200], &mut esc, &mut |o| match o {
                    ja1front::xpcount::Out::Screen(sc) => {
                        // The payroll screen: the floating window (plan D part 1), as the payroll it counts on.
                        blit(tx, sc, &dpal, SW, SH);
                        cv.draw(tx);
                        cv.present();
                    }
                    ja1front::xpcount::Out::Wait(ms) => ja1front::dostime::pause(Duration::from_millis(ms as u64)),
                    ja1front::xpcount::Out::Click => {
                        ja1front::sound::screen_sfx(&xiso, &xexe, ja1front::mapui::CLICK_SOUND)
                    }
                    // panel.md "Message box": a key, a new press or 25 s close it.
                    ja1front::xpcount::Out::Message(sc, text) => {
                        ja1front::elog!("window msgbox 25000 {}", text);
                        // ShowMessage? 0x27BBE, 0x27CC0: no pointer while the level box shows.
                        pointer_box(true);
                        // The payroll screen: the floating window (plan D part 1), as the payroll it counts on.
                        blit(tx, sc, &dpal, SW, SH);
                        cv.draw(tx);
                        cv.present();
                        let shown = Instant::now();
                        // SAFETY: as for esc above. (A close of the window here ends the box only, as before.)
                        box_wait(unsafe { &mut *evr }, 25000, &shown, &mut |_| {});
                        ja1front::elog!("window msgbox end 25000");
                        pointer_box(false);
                    }
                });
                if op == 287 {
                    xv = None;
                }
                l
            }));
        }
        let mut shown: Option<(Vec<i32>, ja1front::dayloop::PayView, Vec<u8>)> = None;
        let mut mouse = (0, 0);
        // The dialog's last shown state (strategic.md "Not enough funds"): the boxes and the balloon draw over it.
        let pv = std::rc::Rc::new(std::cell::RefCell::new(ja1front::dayloop::PayView::default()));
        let pv_win = pv.clone();
        st.play.host.pay_win = Some(Box::new(move |msgs: &[i32], view: &ja1front::dayloop::PayView, redraw: bool| -> Option<(i32, i32, i32)> {
            // SAFETY: as for the day start question below (day_steps runs inside this round of the loop); the
            // map and the world stay in place while it runs, and the library writes only through its view.
            let (cv, tx, ev, map, w) = unsafe { (&mut *cv, &mut *tx, &mut *ev, &*mp, &*wp) };
            if redraw || shown.as_ref().map(|s| (s.0.as_slice(), &s.1)) != Some((msgs, view)) {
                if shown.as_ref().map(|s| s.0.as_slice()) != Some(msgs) || view.end {
                    ja1front::elog!("pay dialog shows {:?}{}", msgs, if view.end { " end" } else { "" });
                }
                let text = ja1front::dayloop::pay_box_text(msgs);
                let img = map.payday_img(w, text.as_deref(), view).unwrap_or_else(|c| fail("map", c));
                blit(tx, &img, &dpal, SW, SH);
                shown = Some((msgs.to_vec(), view.clone(), img));
                *pv_win.borrow_mut() = view.clone();
            }
            cv.draw(tx);
            cv.present();
            ja1front::dostime::pause(Duration::from_millis(10));
            let mut b = 0;
            for evt in ev.poll_iter() {
                match evt {
                    // #150: as the balloons of this dialog; a None went on to the office. The pay is half done, so
                    // nothing is saved: the day files stay as they are.
                    Event::Quit { .. } => {
                        ja1front::elog!("pay dialog closed");
                        exit(0);
                    }
                    Event::MouseMotion { x, y, .. } => mouse = screen_pixel(cv, x, y),
                    Event::MouseButtonDown { mouse_btn: sdl2::mouse::MouseButton::Left, x, y, .. } => {
                        mouse = screen_pixel(cv, x, y);
                        b = 1;
                    }
                    _ => {}
                }
            }
            Some((mouse.0, mouse.1, b))
        }));
        let pv_say = pv.clone();
        st.play.host.pay_say = Some(Box::new(move |k: i32, x0: i32, p: i32, sub: bool, muted: bool| {
            // SAFETY: as for pay_win.
            let (cv, tx, ev, map, w) = unsafe { (&mut *cv, &mut *tx, &mut *ev, &*mp, &*wp) };
            let under = map.payday_img(w, None, &pv_say.borrow()).unwrap_or_else(|c| fail("map", c));
            let nick = ja1front::aimgrid::nick_field(&w.profiles, p);
            if !pay_balloon(&map.iso, &map.exe, k, x0, p, nick, sub, muted, &under, &dpal, cv, tx, ev) {
                exit(0);
            }
        }));
        let pv_merc = pv.clone();
        st.play.host.merc_say = Some(Box::new(move |s: ja1front::play::MercSay| {
            // SAFETY: as for pay_win.
            let (cv, tx, ev, map, w) = unsafe { (&mut *cv, &mut *tx, &mut *ev, &*mp, &*wp) };
            let under = map.payday_img(w, None, &pv_merc.borrow()).unwrap_or_else(|c| fail("map", c));
            if !merc_balloons(&map.iso, &map.exe, s, w, &under, &dpal, cv, tx, ev) {
                exit(0);
            }
        }));
        let pv_ask = pv.clone();
        let pv_corpse = pv.clone();
        let pv_raise = pv.clone();
        st.play.host.pay_ask = Some(Box::new(move |k: i32, family: i32| -> bool {
            // SAFETY: as for pay_win.
            let (cv, tx, ev, map, w) = unsafe { (&mut *cv, &mut *tx, &mut *ev, &*mp, &*wp) };
            ja1front::elog!("pay dialog asks (slot {} family {})", k, family);
            let under = map.payday_img(w, None, &pv_ask.borrow()).unwrap_or_else(|c| fail("map", c));
            let imgs: Vec<Vec<u8>> = [None, Some(0), Some(1)].into_iter()
                .map(|pr| map.payday_ask_img(w, &under, k.clamp(0, 7) as usize, family, pr).unwrap_or_else(|c| fail("map", c)))
                .collect();
            prompt_mouse(cv, ev, ja1front::ctlpanel::subtitles(w));
            crate::app::modals::QUESTION_CLOSED.with(|q| q.set(false));
            let yes = question_loop(cv, tx, ev, &imgs, &dpal, None);
            if crate::app::modals::QUESTION_CLOSED.with(|q| q.take()) {
                ja1front::elog!("pay dialog closed");
                exit(0);
            }
            yes
        }));
        let cmouse = st.sdl.mouse();
        let cevents = match st.sdl.event() {
            Ok(e) => Some(e),
            Err(m) => {
                frame::sdl_err("events", &m);
                None
            }
        };
        // Op 292 corpse_ask (strategic.md "Corpse export"): the question box over the morning's island map.
        st.play.host.corpse_win = Some(Box::new(move |cost: i32, can: bool| -> bool {
            // SAFETY: as for pay_win.
            let (cv, tx, ev, map, w) = unsafe { (&mut *cv, &mut *tx, &mut *ev, &*mp, &*wp) };
            ja1front::elog!("corpse export asks ({} can pay {})", cost, can as u8);
            let under = map.payday_img(w, None, &pv_corpse.borrow()).unwrap_or_else(|c| fail("map", c));
            // panel.md "The travel animation": the wait row in the box, then the row of the answer.
            let (wr, yr, nr) = ja1front::dayloop::corpse_rows(can);
            confirm_win(cv, tx, ev, &cmouse, &dpal, &map.iso, &map.exe, &ja1front::dayloop::corpse_text(cost),
                        ja1front::dayloop::CORPSE_ARC, (wr, yr, Some(nr)), None, &under, cevents.as_ref())
        }));
        // Op 297 raise_offer (strategic.md "Salary raise" step 3): the salary box over the morning's island map.
        let (riso, rexe) = (st.iso.to_string(), st.exe.to_string());
        let rmouse = st.sdl.mouse();
        st.play.host.raise_win = Some(Box::new(move |prof: u8, nick: &[u8], start: i16| -> i16 {
            // SAFETY: as for pay_win.
            let (cv, tx, ev, map, w) = unsafe { (&mut *cv, &mut *tx, &mut *ev, &*mp, &*wp) };
            ja1front::elog!("window raise asks (profile {} start {})", prof, start);
            let under = map.payday_img(w, None, &pv_raise.borrow()).unwrap_or_else(|c| fail("map", c));
            let mut b = ja1front::salary::Screen::new(&riso, &rexe, prof, nick, start, &under)
                .unwrap_or_else(|c| fail("salary box", c));
            // 0x29074: a mouse outside the box (52..267, 37..116) moves to (237, 102).
            let ms = frame::mouse_now();
            let (mx, my) = screen_pixel(cv, ms.x(), ms.y());
            if !(52..=267).contains(&mx) || !(37..=116).contains(&my) {
                warp_frame(&rmouse, cv, 237, 102);
            }
            let r = raise_loop(cv, tx, ev, &mut b, &dpal);
            ja1front::sound::screen(|s| s.stop_all());
            r
        }));
        // Section 9 step 2: the office waits for Sleep (strategic.md "The office").
        let (oiso, oexe) = (st.iso.to_string(), st.exe.to_string());
        let sdir = st.play.day.save_dir.clone();
        let omouse = st.sdl.mouse();
        st.play.host.office_win = Some(Box::new(move |w: &mut ja1front::world::World, seed: &mut u32| -> i32 {
            // SAFETY: as for pay_win.
            let (cv, tx, ev) = unsafe { (&mut *cv, &mut *tx, &mut *ev) };
            let mut o = match ja1front::office::Office::new(&oiso, &oexe, w) {
                Ok(o) => o,
                Err(c) => {
                    ja1front::elog!("office: error {}", c);
                    return 0;
                }
            };
            ja1front::elog!("office opens");
            let _pointer = OfficePointer::new();
            // strategic.md "Fades of the office": the room fades in (24 steps).
            fade_show(cv, tx, &o.picture(), &o.pal, 24, 0, 256, Show::Window);
            fn show(cv: &mut Frame, tx: &mut sdl2::render::Texture<'static>,
                    img: &[u8], pal: &[u8; 768]) {
                blit(tx, img, &ja1front::eod::scale_palette(pal), SW, SH);
                cv.draw(tx);
                cv.present();
            }
            show(cv, tx, &o.picture(), &o.pal);
            let mut mouse = (0, 0);
            let mut hl_clock = ja1front::office::HighlightClock { timer: None, cycled: ja1front::dostime::now_ms() };
            loop {
                ja1front::dostime::pause(Duration::from_millis(10));
                let (mut press, mut key_v, mut exit) = (false, false, false);
                for evt in ev.poll_iter() {
                    match evt {
                        Event::Quit { .. } => return 1,
                        Event::MouseMotion { x, y, .. } => mouse = screen_pixel(cv, x, y),
                        Event::MouseButtonDown { mouse_btn: sdl2::mouse::MouseButton::Left, x, y, .. } => {
                            mouse = screen_pixel(cv, x, y);
                            press = true;
                        }
                        Event::KeyDown { keycode, keymod, .. } => match office_key(keycode, keymod, o.msg.is_some()) {
                            OfficeKey::V => key_v = true,
                            OfficeKey::Exit => exit = true,
                            OfficeKey::None => {}
                        },
                        _ => {}
                    }
                }
                // strategic.md "The office": Alt+X fades out (24 steps), the program ends with "Normal exit.".
                if exit {
                    ja1front::elog!("office exit");
                    ja1front::music::with(|m| m.set_volume(0, 1200));
                    fade_show(cv, tx, &o.picture(), &o.pal, 24, 256, 0, Show::Window);
                    println!("{}\n", ja1front::office::NORMAL_EXIT);
                    return 3;
                }
                // strategic.md "The office": more than 80 ms on the game clock (world_load.md "Game speed")
                if o.cycle(ja1front::dostime::now_ms() - hl_clock.cycled) {
                    hl_clock.cycled = ja1front::dostime::now_ms();
                }
                let p = o.poll(mouse.0, mouse.1, press, key_v);
                {
                    use ja1front::office::{play_frames, HighlightStep as H};
                    let mut pal = o.pal;
                    play_frames(&p, &mut pal, &mut hl_clock, &mut ja1front::dostime::now_ms, &mut |st, pal| match st {
                        H::Sfx { fx, rate, vol, loops } => ja1front::sound::screen(|s| s.sfx(fx, rate, vol, loops)),
                        H::Show(f) | H::Cycled(f) => show(cv, tx, f, pal),
                        // MousePoll? 0x678E8 in each pass of the wait: the pointer moves during the highlight frames
                        // (#64 rig: the original never stands still more than 58 ms on these sweeps).
                        H::Tick => {
                            ev.pump_events();
                            ja1front::dostime::pause(Duration::from_millis(1));
                        }
                    });
                    o.pal = pal;
                }
                if let Some(k) = p.click {
                    ja1front::elog!("office click {}", k);
                }
                if p.ledger {
                    // strategic.md "The team ledger": open until a left or right press, Return, Escape or Space.
                    // strategic.md "The team ledger", Fades: the room fades out, the page fades in (24 steps,
                    // one per vertical retrace).
                    let fades = |cv: &mut Frame,
                                 tx: &mut sdl2::render::Texture<'static>, img: &[u8], pal: &[u8; 768], out: bool| {
                        let (from, to) = if out { (256, 0) } else { (0, 256) };
                        fade_show(cv, tx, img, pal, 24, from, to, Show::Window);
                    };
                    fades(cv, tx, &o.picture(), &o.pal, true);
                    o.open_ledger(w);
                    ja1front::elog!("office ledger");
                    // DrawOfficeLedger: the page shows shape 0, shape 202 again at its close.
                    pointer_shape(0);
                    fades(cv, tx, &o.picture(), &o.pal, false);
                    'ledger: loop {
                        ja1front::dostime::pause(Duration::from_millis(10));
                        for evt in ev.poll_iter() {
                            match evt {
                                Event::Quit { .. } => return 1,
                                Event::MouseMotion { x, y, .. } => mouse = screen_pixel(cv, x, y),
                                Event::MouseButtonDown { mouse_btn: sdl2::mouse::MouseButton::Left, .. }
                                | Event::MouseButtonDown { mouse_btn: sdl2::mouse::MouseButton::Right, .. }
                                | Event::KeyDown { keycode: Some(Keycode::Return | Keycode::Escape | Keycode::Space), .. }
                                    if !o.ledger_again_shown() => break 'ledger,
                                // panel.md "Say it again (key L)": the box until a key or a click.
                                Event::KeyDown { .. } | Event::MouseButtonDown { .. } if o.ledger_again_shown() => {
                                    o.ledger_again_end();
                                    show(cv, tx, &o.picture(), &o.pal);
                                }
                                Event::KeyDown { keycode: Some(Keycode::L), .. } => {
                                    if let Ok(Some((k, _))) = o.ledger_again(&oiso, &oexe, w) {
                                        ja1front::elog!("office ledger again {}", k);
                                        if let Some((x, y)) = ja1front::question::prompt_warp(ja1front::ctlpanel::subtitles(w), mouse) {
                                            warp_frame(&cv.window().subsystem().sdl().mouse(), cv, x, y);
                                            ja1front::elog!("prompt mouse {} {}", x, y);
                                        }
                                        show(cv, tx, &o.picture(), &o.pal);
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                    fades(cv, tx, &o.picture(), &o.pal, true);
                    o.close_ledger();
                    ja1front::elog!("office ledger closed");
                    pointer_shape(202);
                    fades(cv, tx, &o.picture(), &o.pal, false);
                }
                if p.switchbox {
                    // strategic.md "The switch box (Control Panel)": left presses until the close lever.
                    let play_steps = |cv: &mut Frame,
                                      tx: &mut sdl2::render::Texture<'static>, steps: &[ja1front::switchbox::Step],
                                      pal: &[u8; 768]| {
                        for st in steps {
                            match st {
                                ja1front::switchbox::Step::Show(img, ms) => {
                                    show(cv, tx, img, pal);
                                    // 90 ms frames wait on the game clock (world_load.md "Game speed")
                                    if *ms >= 90 {
                                        ja1front::dostime::sleep(*ms as i64);
                                    } else {
                                        ja1front::dostime::pause(Duration::from_millis((*ms).max(12) as u64));
                                    }
                                }
                                ja1front::switchbox::Step::Sfx(fx, rate, vol, heard) => {
                                    if *heard {
                                        ja1front::sound::screen(|s| s.sfx(*fx, *rate, *vol, 1));
                                    }
                                }
                                ja1front::switchbox::Step::Music(on, _) => ja1front::music::with(|m| m.switch(*on)),
                            }
                        }
                    };
                    let steps = o.open_switchbox(w);
                    ja1front::elog!("office switchbox");
                    // Test line (window_gameover_switches): the switch values that the box shows.
                    ja1front::elog!("switches {}", (0..16).map(|k| ja1front::ctlpanel::get(w, k).to_string()).collect::<Vec<_>>().join(" "));
                    play_steps(cv, tx, &steps, &o.pal);
                    'sbox: loop {
                        ja1front::dostime::pause(Duration::from_millis(10));
                        let mut at = None;
                        for evt in ev.poll_iter() {
                            match evt {
                                Event::Quit { .. } => return 1,
                                Event::MouseMotion { x, y, .. } => mouse = screen_pixel(cv, x, y),
                                Event::MouseButtonDown { mouse_btn: sdl2::mouse::MouseButton::Left, x, y, .. } => {
                                    mouse = screen_pixel(cv, x, y);
                                    at = Some(mouse);
                                }
                                _ => {}
                            }
                        }
                        if let Some((x, y)) = at {
                            let mut steps = vec![];
                            let (t, closed) = o.switchbox_press(w, x, y, &mut steps);
                            play_steps(cv, tx, &steps, &o.pal);
                            for (k, v) in t {
                                ja1front::elog!("switchbox {} {}", k, v);
                            }
                            let fx_off = ja1front::ctlpanel::fx_off(w);
                            ja1front::sound::screen(|s| s.fx_off = fx_off);
                            if closed {
                                ja1front::elog!("switchbox closed");
                                break 'sbox;
                            }
                        }
                    }
                }
                if let Some(m) = p.slots {
                    // strategic.md "Save Game and Restore Game": the slot list reads the buttons held and the
                    // typed keys until it ends.
                    o.open_slots(m, sdir.as_deref(), w);
                    ja1front::elog!("slots open {}", m);
                    loop {
                        ja1front::dostime::pause(Duration::from_millis(10));
                        let mut keys: Vec<u8> = vec![];
                        // A press seen in this batch counts as held in this poll (a short click falls between
                        // two polls otherwise).
                        let mut down = 0;
                        for evt in ev.poll_iter() {
                            match evt {
                                Event::Quit { .. } => return 1,
                                Event::MouseMotion { x, y, .. } => mouse = screen_pixel(cv, x, y),
                                Event::MouseButtonDown { mouse_btn, x, y, .. } => {
                                    mouse = screen_pixel(cv, x, y);
                                    down |= match mouse_btn {
                                        sdl2::mouse::MouseButton::Left => 1,
                                        sdl2::mouse::MouseButton::Right => 2,
                                        _ => 0,
                                    };
                                }
                                Event::TextInput { text, .. } => keys.extend(text.bytes().filter(|b| b.is_ascii())),
                                Event::KeyDown { keycode: Some(k), keymod, .. } => match k {
                                    _ if frame::ctrl_plain_char(k.into_i32(), keymod.bits()).is_some() => {
                                        keys.extend(frame::ctrl_plain_char(k.into_i32(), keymod.bits()))
                                    }
                                    _ if !frame::name_line_refused(k.into_i32(), keymod.bits()).is_empty() => {
                                        keys.extend(frame::name_line_refused(k.into_i32(), keymod.bits()))
                                    }
                                    Keycode::F24 => keys.push(frame::CTRL_LETTER.load(std::sync::atomic::Ordering::Relaxed)),
                                    Keycode::Backspace => keys.push(8),
                                    Keycode::Return | Keycode::KpEnter => keys.push(13),
                                    Keycode::Escape => keys.push(27),
                                    Keycode::Home => keys.extend([0, 0x47]),
                                    Keycode::Left => keys.extend([0, 0x4B]),
                                    Keycode::Right => keys.extend([0, 0x4D]),
                                    Keycode::End => keys.extend([0, 0x4F]),
                                    Keycode::Delete => keys.extend([0, 0x53]),
                                    _ => {}
                                },
                                _ => {}
                            }
                        }
                        let ms = frame::mouse_now();
                        let b = ms.left() as i32 | (ms.right() as i32) << 1 | down;
                        let r = o.slots_poll(mouse.0, mouse.1, b, &keys);
                        show(cv, tx, &o.picture(), &o.pal);
                        match r {
                            Some(ja1front::saveslots::Outcome::NoSaves) => {
                                ja1front::elog!("slots none");
                                break;
                            }
                            Some(out) => {
                                let sl = o.close_slots().expect("open list");
                                if let Some(t) = ja1front::saveslots::busy_text(&sl, out) {
                                    show(cv, tx, &o.busy_picture(t), &o.pal);
                                }
                                let line = ja1front::saveslots::finish(w, &sl, out, sdir.as_deref(), &oiso, &oexe);
                                ja1front::elog!("{}", line);
                                if line.starts_with("slots restored") {
                                    match ja1front::office::Office::new(&oiso, &oexe, w) {
                                        Ok(n) => o = n,
                                        Err(c) => ja1front::elog!("office: error {}", c),
                                    }
                                }
                                break;
                            }
                            None => {}
                        }
                    }
                }
                if p.aim {
                    // strategic.md "The A.I.M. screen": open until EXIT (or Escape) ends it; the buttons held
                    // and the keys each poll. "Fades of the office": the office fades out first.
                    // The music fade (1200 ms) comes before the picture fade from field 2, after it from field 3.
                    if aim_music_fade_now(p.aim_fade_first, false) {
                        ja1front::music::with(|m| m.set_volume(0, 1200));
                    }
                    fade_show(cv, tx, &o.picture(), &o.pal, 24, 256, 0, Show::Window);
                    if aim_music_fade_now(p.aim_fade_first, true) {
                        ja1front::music::with(|m| m.set_volume(0, 1200));
                    }
                    match ja1front::aim::Aim::new(&oiso, &oexe, w, *seed) {
                        Ok((mut a, lines)) => {
                            a.repeat = true;
                            a.timed = true;
                            *seed = a.rng.seed;
                            for l in lines {
                                ja1front::elog!("{}", l);
                            }
                            // "The A.I.M. screen", Fades: the screen fades in (24 steps).
                            fade_show(cv, tx, &a.picture(), &a.pal, 24, 0, 256, Show::Window);
                            let mut info = a.info_open();
                            let mut info_last = (a.picture(), a.pal);
                            // The press on Contact A.I.M. does not count on the new screen: wait for the release.
                            // Keys pressed meanwhile (also during the fades) stay queued for the screen.
                            loop {
                                ev.pump_events();   // the original's KeyPressed 0x5616C (kbhit) is this poll
                                let ms = frame::mouse_now();
                                if buttons_up(ms.left(), ms.right()) {
                                    break;
                                }
                                ja1front::dostime::pause(Duration::from_millis(10));
                            }
                            loop {
                                ja1front::dostime::pause(Duration::from_millis(10));
                                let mut keys: Vec<u8> = vec![];
                                // As in the slot list: a press seen in this batch counts as held in this poll.
                                let mut down = 0;
                                let mut wheel = vec![];
                                for evt in ev.poll_iter() {
                                    // Insert #14709 part 3 (qol_keys): wheel notches flip the #42 grid's pages.
                                    if let Event::MouseWheel { y: dy, direction, .. } = evt {
                                        if dy != 0 {
                                            wheel.push(wheel_down(dy, direction));
                                        }
                                    }
                                    if aim_event(&evt, |x, y| screen_pixel(cv, x, y), &mut mouse, &mut down, &mut keys) {
                                        return 1;
                                    }
                                }
                                let ms = frame::mouse_now();
                                let b = mouse_bits(ms.left(), ms.right(), down);
                                let mut r = a.poll(w, mouse.0, mouse.1, b, &keys);
                                for d in wheel {
                                    r.lines.extend(a.wheel(w, d).lines);
                                }
                                *seed = a.rng.seed;
                                if let Some((x, y)) = a.warp.take() {
                                    mouse = (x, y);
                                    warp_frame(&omouse, cv, x, y);
                                }
                                for l in &r.lines {
                                    ja1front::elog!("{}", l);
                                }
                                // strategic.md "Firing a merc": the fired A.I.M. merc's quote balloon at its face.
                                if let Some((fa, under)) = r.fire.as_ref() {
                                    let p = fa.get(3).copied().unwrap_or(0);
                                    let pr = ja1front::aimgrid::nick_field(&w.profiles, p);
                                    let nick: Vec<u8> = pr.iter().copied().take_while(|&b| b != 0).collect();
                                    let sub = ja1front::ctlpanel::sub_byte(w.update.opt_step_text);
                                    if !fire_balloon(&oiso, &oexe, fa, &nick, sub, under, &a.pal, cv, tx, ev) {
                                        return 1;
                                    }
                                }
                                // panel.md "Exit to DOS" (argument 0): the day files go when there is no
                                // QUICK.SAV, then the program ends with the quit line.
                                if let Some(line) = r.quit.as_ref() {
                                    if let Some(d) = sdir.as_ref() {
                                        if ja1front::question::exit_deletes(d) {
                                            ja1front::elog!("aim quit: day files deleted");
                                        }
                                    }
                                    println!("{}\n", String::from_utf8_lossy(line));
                                    return 3;
                                }
                                if r.leave {
                                    // Leaving fades out (24 steps).
                                    ja1front::aim::Aim::leave_music();
                                    fade_show(cv, tx, &a.picture(), &a.pal, 24, 256, 0, Show::Window);
                                    ja1front::music::with(|m| m.stop_theme());
                                    break;
                                }
                                if a.info_open() != info {
                                    // "The A.I.M. statistics page": the screen shown fades out, the next one in.
                                    fade_show(cv, tx, &info_last.0, &info_last.1, 24, 256, 0, Show::Window);
                                    fade_show(cv, tx, &a.picture(), &a.pal, 24, 0, 256, Show::Window);
                                    info = a.info_open();
                                }
                                info_last = (a.picture(), a.pal);
                                show(cv, tx, &info_last.0, &info_last.1);
                            }
                            // The link, the team and the faces changed: the office is drawn again and fades in.
                            match ja1front::office::Office::new(&oiso, &oexe, w) {
                                Ok(n) => o = n,
                                Err(c) => ja1front::elog!("office: error {}", c),
                            }
                            // The mouse stays where the A.I.M. screen left it: the office redraws without a
                            // move, so no hot spot highlights until the mouse moves (OfficeScreen 0x4F2C1).
                            o.set_mouse(mouse.0, mouse.1);
                            fade_show(cv, tx, &o.picture(), &o.pal, 24, 0, 256, Show::Window);
                        }
                        Err(c) => ja1front::elog!("aim: error {}", c),
                    }
                }
                show(cv, tx, &o.picture(), &o.pal);
                if p.sleep {
                    ja1front::elog!("office sleep");
    ja1front::music::with(|m| m.set_volume(0, 2400));
                    // "Fades of the office": 700 ms (a key or a click ends it early), then out over 56 steps.
                    if window_wait_ms(ev, 700, |_| {}).is_none() {
                        return 1;
                    }
                    fade_show(cv, tx, &o.picture(), &o.pal, 56, 256, 0, Show::Window);
                    return 0;
                }
                if p.leave {
                    ja1front::elog!("office leave");
                    ja1front::music::with(|m| m.set_volume(0, 1200));
                    fade_show(cv, tx, &o.picture(), &o.pal, 56, 256, 0, Show::Window);
                    return 2;
                }
            }
        }));
        if let Some(sr) = st.play.host.sunrise.as_mut() {
            // SAFETY: as for pay_win (the day steps run inside this round of the loop).
            sr.sink = Some(Box::new(WinEod { canvas: cv, tex: tx, events: ev, last: Instant::now(),
                // The day replay's sounds (dayloop.rs day_replay) go to the window's queue.
                audio: st.audio.as_ref().map_or(std::ptr::null(), |q| q as *const _), clock: None, keys: Default::default() }));
        }
        let mut said_quit = false;
        {
            // #36 D: the day-start quotes show at their host op (302 / 317), inside the steps. The guide offer
            // (op 319) runs later in the same steps and its box waits for an answer; a front-end that played
            // the balloons after the steps showed the Elio box before Jack's line (day 2).
            let mpm = &mut st.map as *mut ja1front::mapui::MapUi;
            let wp = &st.e.world as *const ja1front::world::World;
            let cv = &mut st.canvas as *mut Frame;
            let tx = &mut st.tex as *mut sdl2::render::Texture<'_> as *mut sdl2::render::Texture<'static>;
            let ev = &mut st.events as *mut sdl2::EventPump;
            let qp = &mut said_quit as *mut bool;
            let (piso, pexe) = (st.iso.to_string(), st.exe.to_string());
            let held = dayend_last.clone();
            st.play.host.guide_say = Some(Box::new(move |op, a, under: Option<(&[u8], &[u8; 768])>| {
                // SAFETY: as for the day start question below (day_steps runs inside this round of the loop).
                let (map, w, cv, tx, ev) = unsafe { (&mut *mpm, &*wp, &mut *cv, &mut *tx, &mut *ev) };
                let sub = ja1front::ctlpanel::sub_byte(w.update.opt_step_text);
                // DayEndBankrupt? 0x62304 speaks after the payroll wait, before the fade at 0x65F9C: GuideSpeech?
                // saves and restores the payroll screen under its balloon (POSTPAN palette), not the island map.
                // DayEndVerdict 0x60756 speaks over the day replay screen in its own palette (`quote_under`).
                let (base, pal) = match (under, held.borrow().as_ref()) {
                    (Some((s, p)), _) => (s.to_vec(), *p),
                    (None, Some(pic)) => (pic.clone(), dpal),
                    (None, None) => {
                        map.redraw(w).unwrap_or_else(|c| fail("map", c));
                        (map.img.clone(), map.pal)
                    }
                };
                if !guide_balloon(&piso, &pexe, op, a, sub, &base, false, &pal, cv, tx, ev) {
                    unsafe { *qp = true; }
                }
            }));
        }
        let (m, d) = st.play.day_steps(&mut st.e.world);
        st.play.host.guide_say = None;
        if said_quit {
            return LoopFlow::Break;
        }
        if let Some(sr) = st.play.host.sunrise.as_mut() {
            sr.sink = None;
        }
        st.play.host.guide_ask = None;
        st.play.host.payroll_show = None;
        st.play.host.dayend_win = None;
        st.play.host.dayend_fade = None;
        st.play.host.pay_win = None;
        st.play.host.pay_ask = None;
        st.play.host.corpse_win = None;
        st.play.host.office_win = None;
        if std::mem::take(&mut st.play.host.office_quit) {
            return LoopFlow::Break;
        }
        if std::mem::take(&mut st.play.day.to_menu) {
            // world_load.md section 12: Leave ends the game; the main menu opens.
            st.to_menu = true;
            return LoopFlow::Break;
        }
        if let Some(r) = st.play.day.verdict {
            ja1front::elog!("verdict {} rating {}", r, st.play.day.rating.map(ja1front::dayloop::rating_word).unwrap_or("-"));
        }
        if let Some(r) = st.play.day.game_over {
            // ending.md "Game end": the end show of the code, the game-over screen, a new game with the same
            // difficulty, the main sound bank again; then the main menu.
            ja1front::elog!("game over {}", r);
            if r == 1 {
                // End code 1: the win sequence and the credits, the rating text, then the program ends.
                let (v, score) = {
                    let mut se = ja1front::play::Session::new(&mut st.e.world, &mut st.play.host);
                    (se.win_vars(), se.performance_rating())
                };
                let t = ja1front::ending::rating_text(score);
                win_window(st.iso, st.exe, ja1front::ctlpanel::sub_byte(st.e.world.update.opt_step_text), v, &t, &mut st.canvas, &mut st.tex, &mut st.events);
                println!("{}", t);
                exit(0);
            }
            end_window(st.iso, st.exe, ja1front::ctlpanel::sub_byte(st.e.world.update.opt_step_text), r, &mut st.canvas, &mut st.tex, &mut st.events);
            if ja1logic::fanfix::on(62) {
                // Fan fix F62 (#70 row 72): after the game-over screen, the rating text; the program ends.
                let score = ja1front::play::Session::new(&mut st.e.world, &mut st.play.host).performance_rating();
                println!("{}", ja1front::ending::rating_text(score));
                exit(0);
            }
            st.e.world = ja1front::ending::new_game_after(st.iso, st.exe, &st.e.world).unwrap_or_else(|m| die(format!("new game: {}", m)));
            ja1front::sound::screen_main(st.iso, st.exe);
            st.to_menu = true;
            return LoopFlow::Break;
        }
        ja1front::elog!("day morning {} day {}", m.map(|m| m.to_string()).unwrap_or("-".into()), d);
        ja1front::dgvoice::reroll(); // #43 dg_voices: new picks for the new day (after the morning's quotes)
        // DayEndMercUpdate? 0x44197 (StrategicScreen, before the guide): the island map fades in over 24 steps.
        st.map.redraw(&st.e.world).unwrap_or_else(|c| fail("map", c));
        let mpal = st.map.pal;
        fade_show8(&mut st.canvas, &mut st.tex, &st.map.img, &mpal, 24, 0, 256, Show::Window);
        ja1front::elog!("island map faded in");
        // panel.md "The guide's and Brenda's balloons": the quotes of the day's steps over the island map.
        // SPEC GAP (front-end): the verdict's quote shows over the map too (the port draws no verdict screen).
        let said = std::mem::take(&mut st.play.host.guide_said);
        if !said.is_empty() {
            st.map.redraw(&st.e.world).unwrap_or_else(|c| fail("map", c));
            let base = st.map.img.clone();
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
        }
        st.map.day = true;
        pass.open_map = true;
    }
    LoopFlow::Next
}
