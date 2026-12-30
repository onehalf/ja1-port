use std::time::Duration;

use ja1front::dostime::Instant;
use sdl2::{event::Event, keyboard::Keycode};

use crate::app::balloons::fire_balloon;
use crate::app::gfx::{
    blit, feed_audio, hold_end, note_last_key, pointer_box, pointer_visible, prompt_mouse,
    push_dos_key, queue_part, screen_pixel, warp_frame, window_wait_from, window_wait_ms,
    WindowWaitKey,
};
use crate::app::keys::{button_bits, dos_key_of};
use crate::app::modals::{question_box, question_loop};
use crate::frame::{self, Frame};
use crate::{exit, fail, SH, SW};

/// ConfirmDialog 0x275E4 in the window: `ja1front::confirm::run` with SDL events, the mouse and the sounds.
#[cfg(feature = "gui")]
pub(crate) struct WinConfirm<'a, 'b> {
    pub(crate) cv: &'a mut Frame,
    pub(crate) tx: &'a mut sdl2::render::Texture<'b>,
    pub(crate) ev: &'a mut sdl2::EventPump,
    pub(crate) mouse: &'a sdl2::mouse::MouseUtil,
    pub(crate) pal: &'a [u8; 768],
    pub(crate) iso: &'a str,
    pub(crate) exe: &'a str,
    pub(crate) step: Option<ja1front::dostime::Instant>,
    /// Some: the keys typed while the answer row waits for the release stay queued for the next reader (KeyOrClick
    /// 0x67E44 reads no key in its release loop, and the caller flushes none: the corpse export question).
    pub(crate) keep: Option<&'a sdl2::EventSubsystem>,
}

#[cfg(feature = "gui")]
impl ja1front::confirm::Host for WinConfirm<'_, '_> {
    fn sound(&mut self, slot: i32, sound_loop: i32) {
        ja1front::sound::screen_sfx(self.iso, self.exe, (slot, 0x2B11, 20, sound_loop));
    }

    fn warp(&mut self, at: (i32, i32)) {
        warp_frame(&self.mouse, self.cv, at.0, at.1);
    }

    fn ask(&mut self, imgs: &[Vec<u8>], wait: Option<&ja1front::sanim::Anim>) -> bool {
        question_loop(self.cv, self.tx, self.ev, imgs, self.pal, wait)
    }

    fn due(&mut self, ms: u32) -> bool {
        let due = self.step.map_or(true, |t| t.elapsed().as_millis() as u32 >= ms);
        if due {
            self.step = Some(ja1front::dostime::Instant::now());
        }
        due
    }

    fn show(&mut self, img: &[u8]) {
        // Over the island map (its only callers): the floating window (plan D part 1).
        blit(self.tx, img, self.pal, SW, SH);
        self.cv.draw(self.tx);
        self.cv.present();
    }

    fn stopped(&mut self) -> bool {
        use sdl2::event::Event;
        // KeyOrClick 0x67E44: a key, or a button when it comes up; the original stays inside the call until then. The
        // start flags are the globals 0x284F1A / 0x284F1C as the last KeyOrClick left them (ConfirmDialog sets none).
        let mut wait = ja1front::invextra::KeyOrClick::new(ja1front::invextra::latch());
        let mut kept = Vec::new();
        let keep = self.keep;
        let give_back = |kept: Vec<Event>| {
            if let Some(es) = keep {
                for e in kept {
                    if let Event::KeyDown { keycode, .. } = &e {
                        ja1front::elog!("confirm kept key {}", keycode.map_or(0, |k| k.into_i32()));
                    }
                    let _ = es.push_event(e);
                }
            }
        };
        loop {
            let (mut key, mut quit) = (false, false);
            let in_wait = wait.in_release();
            for e in self.ev.poll_iter() {
                note_last_key(&e);
                key |= matches!(e, Event::KeyDown { .. });
                quit |= matches!(e, Event::Quit { .. });
                if in_wait && matches!(e, Event::KeyDown { .. }) {
                    kept.push(e);
                }
            }
            let m = frame::mouse_now();
            let buttons = m.left() as u8 | (m.right() as u8) << 1;
            let before = wait.in_release();
            if quit || wait.step(buttons, key) {
                give_back(kept);
                return true;
            }
            ja1front::dostime::pause(std::time::Duration::from_millis(5));
            if !wait.in_release() {
                give_back(kept);
                return false;
            }
            if !before {
                ja1front::elog!("confirm release wait");
            }
        }
    }

    fn stop_sounds(&mut self) {
        ja1front::sound::screen(|s| s.stop_all());
    }
}

/// The map keys that waited in the queue during a release wait of the wage question's yes row, read now as the map
/// loop reads them after the box. True when one of them starts the day; a kept Alt-X sets `quit` when the map asks.
#[cfg(feature = "gui")]
pub(crate) fn map_kept_keys(map: &mut ja1front::mapui::MapUi, w: &mut ja1front::world::World, quit: &mut bool) -> bool {
    let mut start = false;
    for c in map.take_kept() {
        ja1front::elog!("map kept key {}", c);
        if c == ja1front::mapui::KEPT_ALT_X {
            *quit |= map.alt_x(w).unwrap_or_else(|c| fail("map", c));
        } else {
            start |= map.key(w, c).unwrap_or_else(|c| fail("map key", c)) == ja1front::mapui::Key::Start;
        }
    }
    start
}

/// One ConfirmDialog box in the window over the screen `under`, flags 1, 1, 1 (the island map's callers). `rows` =
/// wait, yes, no row of archive `arc`; `number` goes into the yes row's text. Returns the answer.
#[cfg(feature = "gui")]
#[allow(clippy::too_many_arguments)]
pub(crate) fn confirm_win(cv: &mut Frame, tx: &mut sdl2::render::Texture, ev: &mut sdl2::EventPump,
               mouse: &sdl2::mouse::MouseUtil, pal: &[u8; 768], iso: &str, exe: &str, text: &[u8], arc: &str,
               rows: (i32, i32, Option<i32>), number: Option<i32>, under: &[u8],
               keep: Option<&sdl2::EventSubsystem>) -> bool {
    use ja1front::sanim::load;
    let ms = frame::mouse_now();
    let at = screen_pixel(cv, ms.x(), ms.y());
    let c = ja1front::confirm::Confirm {
        iso: iso.to_string(), exe: exe.to_string(), text: text.to_vec(), panel: "PANEL_P.PCC",
        wait: load(iso, exe, arc, rows.0, None).ok(), yes: load(iso, exe, arc, rows.1, number).ok(),
        no: rows.2.and_then(|r| load(iso, exe, arc, r, None).ok()),
        flags: ja1front::confirm::MAP, under: under.to_vec(), mouse: at,
    };
    let mut h = WinConfirm { cv, tx, ev, mouse, pal, iso, exe, step: None, keep };
    match ja1front::confirm::run(&c, &mut h) {
        Ok((yes, end)) => {
            use ja1front::confirm::Host;
            h.show(&end);
            yes
        }
        Err(code) => fail("question box", code),
    }
}

/// The window as the inventory screen's input (section 8 "Inventory screen", op 221).
#[cfg(feature = "gui")]
pub(crate) struct WinInput<'a, 'b> {
    pub(crate) sdl_mouse: sdl2::mouse::MouseUtil,
    pub(crate) canvas: &'a mut Frame,
    pub(crate) tex: &'a mut sdl2::render::Texture<'b>,
    pub(crate) events: &'a mut sdl2::EventPump,
    pub(crate) pal: &'a [u8; 768],
    /// Buttons down (bit 0 left, bit 1 right) and the ones released in the same poll as their press (up at the
    /// next poll).
    pub(crate) buttons: u8,
    pub(crate) release: u8,
    pub(crate) mouse: (i32, i32),
    /// The last pointer state set (None = not yet in this screen).
    pub(crate) arrow: Option<bool>,
    /// The sound card's queue and the clock of the sound passed in this screen (start, ticks mixed).
    pub(crate) audio: Option<&'a sdl2::audio::AudioQueue<i16>>,
    pub(crate) clock: Option<(ja1front::dostime::Instant, u128)>,
}

#[cfg(feature = "gui")]
impl ja1front::invscreen::InvInput for WinInput<'_, '_> {
    fn now_ms(&self) -> Option<u64> {
        static T0: std::sync::OnceLock<ja1front::dostime::Instant> = std::sync::OnceLock::new();
        Some(T0.get_or_init(ja1front::dostime::Instant::now).elapsed().as_millis() as u64)
    }
    fn warp(&mut self, at: (i32, i32)) {
        warp_frame(&self.sdl_mouse, self.canvas, at.0, at.1);
        self.mouse = at;
    }
    fn pointer(&mut self, arrow: bool) {
        if self.arrow != Some(arrow) {
            self.arrow = Some(arrow);
            pointer_visible(arrow);
            ja1front::elog!("inv pointer {}", if arrow { "arrow" } else { "item" });
        }
    }
    fn pointer_box(&mut self, on: bool) {
        pointer_box(on);
    }
    // the maintainer play test #14 D: the item voice plays at once and in real time while the screen waits (not 10 ms per
    // frame, sent at the close).
    fn sound(&mut self, s: &mut ja1front::sound::Sound) {
        let (t0, mixed) = self.clock.get_or_insert((ja1front::dostime::Instant::now(), 0));
        let due = ja1front::dostime::game_ticks(t0.elapsed()) as u128 + 1;
        if due > *mixed {
            s.pass((due - *mixed) as u32);
            *mixed = due;
        }
        feed_audio(self.audio, s);
    }
    fn sound_restart(&mut self) {
        self.clock = None;
    }
    fn poll(&mut self, frame: &[u8]) -> Option<ja1front::invscreen::InvPoll> {
        use sdl2::keyboard::Scancode;
        use sdl2::mouse::MouseButton;
        blit(self.tex, frame, self.pal, SW, SH);
        self.canvas.draw(self.tex);
        self.canvas.present();
        ja1front::dostime::pause(std::time::Duration::from_millis(10));
        self.buttons &= !self.release;
        self.release = 0;
        let mut pressed = 0u8;
        let mut keys = Vec::new();
        let bit = |b: MouseButton| match b {
            MouseButton::Left => 1u8,
            MouseButton::Right => 2,
            _ => 0,
        };
        for ev in self.events.poll_iter() {
            match ev {
                Event::Quit { .. } => return None,
                Event::MouseMotion { x, y, .. } => self.mouse = screen_pixel(self.canvas, x, y),
                Event::MouseButtonDown { mouse_btn, x, y, .. } => {
                    self.mouse = screen_pixel(self.canvas, x, y);
                    pressed |= bit(mouse_btn);
                    self.buttons |= bit(mouse_btn);
                }
                Event::MouseButtonUp { mouse_btn, .. } => {
                    if pressed & bit(mouse_btn) != 0 {
                        self.release |= bit(mouse_btn);
                    } else {
                        self.buttons &= !bit(mouse_btn);
                    }
                }
                Event::KeyDown { keycode: Some(k), repeat, .. } => {
                    let c = k.into_i32();
                    // Insert #14169 (qol_keys): key I closes the screen as Escape does (1.13b reads only Escape and T
                    // here, inventory.md "The loop" step 3); a held item still gets "put it down".
                    if k == Keycode::Escape || (k == Keycode::I && !repeat && ja1front::cursor::qol_keys_on()) {
                        keys.push(0x1B);
                    } else if (0x20..0x7F).contains(&c) {
                        keys.push((c as u8).to_ascii_uppercase());
                    }
                }
                _ => {}
            }
        }
        // A box inside the press (the merge question) takes the release event: the real button state ends the hold,
        // or the release wait of the press would eat the next click.
        let held = frame::mouse_now();
        if !held.left() && pressed & 1 == 0 {
            self.buttons &= !1;
        }
        if !held.right() && pressed & 2 == 0 {
            self.buttons &= !2;
        }
        let ks = self.events.keyboard_state();
        let mut flags = 0u16;
        if ks.is_scancode_pressed(Scancode::LShift) || ks.is_scancode_pressed(Scancode::RShift) {
            flags |= 1;
        }
        if ks.is_scancode_pressed(Scancode::LCtrl) || ks.is_scancode_pressed(Scancode::RCtrl) {
            flags |= 4;
        }
        Some(ja1front::invscreen::InvPoll { x: self.mouse.0, y: self.mouse.1, buttons: self.buttons, flags, keys })
    }
}

/// The window as the end-of-day screen's output (section 8 "End-of-day screen"): raw pointers, valid during one pass.
#[cfg(feature = "gui")]
pub(crate) struct WinEod {
    pub(crate) canvas: *mut Frame,
    pub(crate) tex: *mut sdl2::render::Texture<'static>,
    pub(crate) events: *mut sdl2::EventPump,
    /// The time of the previous op 207 frame (70 frames per second).
    pub(crate) last: ja1front::dostime::Instant,
    /// The window's audio queue (null: none).
    pub(crate) audio: *const sdl2::audio::AudioQueue<i16>,
    /// The game clock at the end of the previous op 255 wait (None: no wait yet).
    pub(crate) clock: Option<i64>,
    /// The DOS key queue that EscPressed? reads.
    pub(crate) keys: std::collections::VecDeque<u8>,
}

#[cfg(feature = "gui")]
impl ja1front::eod::EodSink for WinEod {
    fn clock_wait(&mut self, ms: i64) {
        self.clock = Some(match self.clock {
            Some(c) => ja1front::dostime::wait_from(c, ms),
            None => ja1front::dostime::now_ms(),
        });
    }
    fn show(&mut self, s: &[u8], pal: &[u8; 768], retrace: bool) {
        if retrace {
            let next = ja1front::dostime::next_retrace(self.last);
            if let Some(w) = next.checked_duration_since(ja1front::dostime::Instant::now()) {
                ja1front::dostime::pause(w);
            }
            self.last = ja1front::dostime::Instant::now();
        }
        // SAFETY: see the binding in play_window.
        unsafe {
            blit(&mut *self.tex, s, pal, SW, SH);
            (*self.canvas).draw(&*self.tex);
            (*self.canvas).present();
        }
    }
    fn delay(&mut self, ms: u32) {
        ja1front::dostime::pause(std::time::Duration::from_millis(ms as u64));
    }
    fn has_audio(&self) -> bool {
        !self.audio.is_null()
    }
    fn audio(&mut self, pcm: &[i16]) {
        // SAFETY: as above.
        if let Some(q) = unsafe { self.audio.as_ref() } {
            queue_part(q, pcm);
        }
    }
    fn poll(&mut self) -> bool {
        // SAFETY: as above. A key press or a mouse button press since the last poll; closing the window counts.
        let events = unsafe { &mut *self.events };
        let mut hit = false;
        for ev in events.poll_iter() {
            note_last_key(&ev);
            if matches!(ev, Event::KeyDown { .. } | Event::MouseButtonDown { .. } | Event::Quit { .. }) {
                hit = true;
            }
        }
        hit
    }

    fn poll_escape(&mut self) -> bool {
        // strategic.md "The day replay": EscPressed? 0x67300 reads one waiting key per call; only Escape stops the
        // replay, a click or another key does not. Only a window close also ends it here.
        // SAFETY: as above.
        let events = unsafe { &mut *self.events };
        let mut closed = false;
        for ev in events.poll_iter() {
            match ev {
                Event::KeyDown { keycode: Some(k), .. } => push_dos_key(&mut self.keys, k),
                Event::Quit { .. } => closed = true,
                _ => {}
            }
        }
        ja1front::invextra::esc_pressed(&mut self.keys) || closed
    }
}

#[cfg(feature = "gui")]
pub(crate) struct WinSab<'a, 'b> {
    pub(crate) canvas: &'a mut Frame,
    pub(crate) tex: &'a mut sdl2::render::Texture<'b>,
    pub(crate) events: &'a mut sdl2::EventPump,
    pub(crate) dir: std::path::PathBuf,
    pub(crate) iso: String,
    pub(crate) t0: Instant,
    /// The window was closed: every wait and film ends, the keys answer Escape.
    pub(crate) quit: bool,
    /// The Subtitles option (g_options + 5) that op 29 reads.
    pub(crate) subtitles: bool,
}

#[cfg(feature = "gui")]
impl WinSab<'_, '_> {
    pub(crate) fn show(&mut self, screen: &[u8], dac: &[u8; 1024]) {
        let pal = ja1front::ending::dac_rgb(dac);
        blit(self.tex, screen, &pal, SW, SH);
        // Insert #15518 rule 1: films and the end shows keep the integer-scale fill.
        frame::set_film(true);
        self.canvas.draw(self.tex);
        self.canvas.present();
        frame::set_film(false);
    }

    /// The next key as the player reads it (its character code; Escape 27), None when no key waits.
    pub(crate) fn poll_key(&mut self) -> Option<i8> {
        for ev in self.events.poll_iter() {
            if let Some(k) = sab_event(&ev, &mut self.quit) {
                return Some(k);
            }
        }
        self.quit.then_some(27)
    }
}

/// One event of a scene's key poll: the window close sets `quit`; a key gives its first BIOS byte.
#[cfg(feature = "gui")]
pub(crate) fn sab_event(ev: &Event, quit: &mut bool) -> Option<i8> {
    match ev {
        Event::Quit { .. } => *quit = true,
        // GetKey 0x560F4: an extended key (F1, an arrow, Alt+letter) gives byte 0: no Escape, but any key stops the
        // film of FilmCallback 0x5BE18 when its any-key byte is set. Shift alone is no BIOS key.
        Event::KeyDown { keycode: Some(k), keymod, .. } => {
            if let Some((first, _)) = dos_key_of(*k, *keymod) {
                return Some(first as i8);
            }
        }
        _ => {}
    }
    None
}

#[cfg(feature = "gui")]
impl ja1front::sab::SabIo for WinSab<'_, '_> {
    fn file(&mut self, name: &str) -> Option<Vec<u8>> {
        let rel = name.replace('\\', "/");
        ja1front::datacache::read(self.dir.join(&rel)).ok().or_else(|| ja1front::iso::Iso::open(&self.iso).ok().and_then(|mut i| i.read(&rel).ok()))
    }
    fn key(&mut self, _s: &ja1front::sab::Sab) -> Option<i8> {
        self.poll_key()
    }
    fn elapsed_ms(&mut self) -> i64 {
        if self.quit {
            return i64::MAX;
        }
        self.t0.elapsed().as_millis() as i64
    }
    fn wait_ms(&mut self, s: &ja1front::sab::Sab, ms: i64) {
        if self.quit {
            return;
        }
        // Site 0x66ADA of the credits: a key or a click ends the wait, and the answer is not used.
        let pal = ja1front::ending::dac_rgb(&s.dac);
        let (canvas, tex) = (&mut *self.canvas, &mut *self.tex);
        ja1front::elog!("credits last wait");
        if window_wait_ms(self.events, ms as u64, |_| {
            blit(tex, &s.screen, &pal, SW, SH);
            canvas.draw(tex);
            canvas.present();
        }).is_none() {
            self.quit = true;
        }
        ja1front::elog!("credits last wait end");
    }
    fn timer_start(&mut self) {
        self.t0 = Instant::now();
    }
    fn idle(&mut self, s: &ja1front::sab::Sab) {
        self.show(&s.screen, &s.dac);
        ja1front::dostime::pause(Duration::from_millis(5));
    }
    fn retrace(&mut self, s: &ja1front::sab::Sab) {
        // One 1/70 s frame (the VGA retrace the credits wait for).
        self.show(&s.screen, &s.dac);
        ja1front::dostime::pause(Duration::from_micros(1_000_000 / 70));
    }
    fn fade(&mut self, s: &mut ja1front::sab::Sab, pal: [u8; 1024], steps: i32, from: i32, to: i32) {
        // Op 24 / 25: levels l0 .. l1 toward l1, each colour (R, G, B) · l / n.
        let n = steps.max(1);
        let (l0, l1) = (n * from / 256, n * to / 256);
        let mut l = l0;
        loop {
            ja1front::sab::fade_dac(&mut s.dac, &pal, l, n);
            if !self.quit {
                let (scr, dac) = (s.screen.clone(), s.dac);
                self.show(&scr, &dac);
                ja1front::dostime::pause(Duration::from_micros(14_286));
            }
            if l == l1 {
                break;
            }
            l += if l1 > l0 { 1 } else { -1 };
        }
    }
    fn film(&mut self, s: &mut ja1front::sab::Sab, name: &str, x: i32, y: i32, flag: i32, loops: i32) {
        // ending.md "Films": the frames at (x, y) on the screen, each after its frame time; a key stops the film
        // (with the film flag every key, else Escape; both set the abort flag). Loops 0 = until a key.
        let Some(data) = s.graphic(name).map(|d| d.to_vec()) else { return };
        s.play_film(self, &data, x, y, flag, loops);
        ja1front::elog!("film end {}", name);
    }
    fn film_wait(&mut self, start: Instant, after_ms: u64) {
        let due = start + Duration::from_millis(after_ms);
        while Instant::now() < due {
            ja1front::dostime::pause(Duration::from_millis(1));
        }
    }
    fn film_key(&mut self, _s: &ja1front::sab::Sab, _j: i32) -> Option<i8> {
        self.poll_key()
    }
    fn film_show(&mut self, s: &ja1front::sab::Sab) {
        self.show(&s.screen, &s.dac);
    }
    fn music_load(&mut self, name: &str) {
        ja1front::music::with(|m| m.load(name));
    }
    fn music(&mut self, theme: i32, stop_first: i32) {
        ja1front::music::with(|m| m.play(theme, stop_first != 0));
    }
    fn theme(&self) -> i32 {
        ja1front::music::with(|m| m.playing())
    }
    fn sequence_volume(&mut self, v: i32, ms: i32) {
        ja1front::music::with(|m| m.set_volume(v, ms));
    }
    fn music_end(&mut self) {
        ja1front::music::with(|m| m.stop_theme());
    }
    fn sfx_load(&mut self, name: &str, slot: i32, data: Option<&[u8]>) {
        ja1front::sound::screen(|s| s.set_effect(slot.max(0) as usize, name, data));
    }
    fn sfx_play(&mut self, slot: i32, rate: i32, vol: u8, loops: i32) {
        ja1front::sound::screen(|s| s.sfx(slot, rate, vol as i32, loops));
    }
    fn speech(&mut self, rate: i32, vol: i32, data: &[u8]) {
        ja1front::sound::screen(|s| s.speech_raw("end", rate, vol, data));
    }
    fn speaking(&self) -> bool {
        ja1front::sound::screen(|s| s.speaking())
    }
    fn speech_stop(&mut self) {
        ja1front::sound::screen(|s| s.speech_stop());
    }
    fn speech_end_quiet(&mut self) {
        ja1front::sound::screen(|s| s.speech_stop());
    }
    fn samples_end(&mut self) {
        ja1front::sound::screen(|s| s.effects_stop());
    }
    fn subtitles(&self) -> bool {
        self.subtitles
    }
    fn int_quote(&mut self, q: i32) -> Vec<u8> {
        ja1front::sab::int_quote(&self.iso, &self.dir.join("JA.EXE").to_string_lossy(), q)
    }
    fn draw_subtitle(&mut self, screen: &mut [u8], text: &[u8], fg: u8, shadow: u8) {
        ja1front::sab::draw_subtitle_files(&self.iso, &self.dir.join("JA.EXE").to_string_lossy(), screen, text, fg, shadow);
    }
    fn draw_caption(&mut self, screen: &mut [u8], text: &[u8], y: i32) {
        ja1front::sab::draw_caption(&self.iso, &self.dir.join("JA.EXE").to_string_lossy(), screen, text, y);
    }
}

/// ending.md "Game end" step 3 in the window for end code 1: 2000 ms, the win sequence with variables `v` (WINGAME.SAB,
/// INTRO05.FLC, the credits), then the rating text `text`. The original prints it on the DOS text screen as the
/// program ends; the window shows it white on black until a key or a click (SPEC GAP: front-end choice).
/// panel.md "The guide's and Brenda's balloons": the face slides in over `base`, waits while the voices speak on
/// the screen sound (or the wait without a voice), and slides out; Enter, Escape, Space or a click end the wait.
/// Returns false when the window closed.

#[cfg(feature = "gui")]
#[allow(clippy::too_many_arguments)]
/// strategic.md "The day-end screen": the window as the host of the wait loop (dayend.rs).
pub(crate) struct DayEndWin<'a> {
    pub(crate) cv: &'a mut Frame,
    pub(crate) tx: &'a mut sdl2::render::Texture<'static>,
    pub(crate) ev: &'a mut sdl2::EventPump,
    pub(crate) map: &'a mut ja1front::mapui::MapUi,
    pub(crate) w: &'a mut ja1front::world::World,
    pub(crate) s: Vec<u8>,
    pub(crate) pal: [u8; 768],
    pub(crate) iso: &'a str,
    pub(crate) exe: &'a str,
    pub(crate) b: u8,
    pub(crate) at: (i32, i32),
    pub(crate) buttons: u8,
    pub(crate) keys: std::collections::VecDeque<u8>,
    pub(crate) tip: ja1front::assign::Tooltip,
    /// The picture with the "Fire NICK?" box, while the box is on the screen.
    pub(crate) question: Option<Vec<u8>>,
}

#[cfg(feature = "gui")]
impl DayEndWin<'_> {
    pub(crate) fn show(&mut self) {
        blit(self.tx, &self.s, &self.pal, SW, SH);
        self.cv.draw(self.tx);
        self.cv.present();
    }

    /// The events since the last read. Closing the window ends the program (#36 C: the original is a DOS program in
    /// DOSBox-X, whose window close kills the game at once). A button that went down and up between two reads counts
    /// as down for one poll (the window test clicks fast).
    fn read_input(&mut self) {
        use sdl2::{keyboard::Mod, mouse::MouseButton};
        let mut pressed = 0u8;
        for evt in self.ev.poll_iter() {
            match evt {
                Event::Quit { .. } => exit(0),
                Event::MouseButtonDown { mouse_btn: MouseButton::Left, .. } => pressed |= 1,
                Event::MouseButtonDown { mouse_btn: MouseButton::Right, .. } => pressed |= 2,
                Event::KeyDown { keycode: Some(Keycode::X), keymod, .. } if keymod.intersects(Mod::LALTMOD | Mod::RALTMOD) => {
                    self.keys.extend([0, 0x2D]);
                }
                Event::KeyDown { keycode: Some(k), .. } if (1..128).contains(&k.into_i32()) => {
                    self.keys.push_back(k.into_i32() as u8);
                }
                _ => {}
            }
        }
        let ms = frame::mouse_now();
        self.at = screen_pixel(self.cv, ms.x(), ms.y());
        self.buttons = button_bits(pressed, ms.left(), ms.right());
    }

    /// A box over the screen until a key or a mouse button goes down (and the button is up again), or `ms` pass
    /// (panel.md "Message box" step 3; "Say it again" waits without a time limit).
    /// WaitKeyOrClick 0x67F34 (site 0x28F29 of the text-only YesNoPrompt): a key, or the release of the left or right button.
    fn wait_key(&mut self) {
        let mut any = WindowWaitKey::new();
        loop {
            ja1front::dostime::pause(Duration::from_millis(10));
            for evt in self.ev.poll_iter() {
                if matches!(evt, Event::Quit { .. }) || any.event(&evt) {
                    return;
                }
            }
        }
    }
}

#[cfg(feature = "gui")]
impl ja1front::dayend::Host for DayEndWin<'_> {
    fn poll(&mut self) -> bool {
        ja1front::dostime::pause(Duration::from_millis(10));
        self.read_input();
        true
    }
    fn mouse(&self) -> (i32, i32, u8) {
        (self.at.0, self.at.1, self.buttons)
    }
    fn key(&mut self) -> Option<u8> {
        self.keys.pop_front()
    }
    fn key2(&mut self) -> u8 {
        self.keys.pop_front().unwrap_or(0)
    }
    fn exit_prompt(&mut self) -> bool {
        let (text, pic) = ja1front::question::EXIT;
        let imgs = ja1front::question::screens(self.iso, self.exe, text, Some(pic), &self.s)
            .unwrap_or_else(|c| fail("question", c));
        ja1front::elog!("day-end ask exit");
        let pal = self.pal;
        let yes = question_box(self.cv, self.tx, self.ev, &imgs, &pal);
        if !yes {
            self.show();
        }
        yes
    }
    fn say_again(&mut self) {
        match ja1front::balloon::say_again(self.iso, self.exe, self.w, "PANEL_P.PCC", &self.s) {
            Ok(Some((img, _))) => {
                ja1front::elog!("day-end again");
                prompt_mouse(self.cv, self.ev, ja1front::ctlpanel::subtitles(self.w));
                blit(self.tx, &img, &self.pal, SW, SH);
                self.cv.draw(self.tx);
                self.cv.present();
                self.wait_key();
                ja1front::elog!("day-end box end");
                self.show();
            }
            Ok(None) => ja1front::elog!("day-end again none"),
            Err(c) => fail("say again", c),
        }
    }
    fn toggle_text(&mut self) {
        let v = ja1front::ctlpanel::get(self.w, 5) ^ 1;
        ja1front::ctlpanel::set(self.w, 5, v);
        let text = if v != 0 { "Text  on" } else { "Text  off" };
        ja1front::elog!("day-end msg {}", text);
        let img = self.map.msg_img(&self.s, text.as_bytes()).unwrap_or_else(|c| fail("message box", c));
        blit(self.tx, &img, &self.pal, SW, SH);
        self.cv.draw(self.tx);
        self.cv.present();
        // ShowMessage? 0x27BF4: the start flags come from the button level; 25 s, a key or a click ends the wait.
        window_wait_from(self.ev, 25_000, self.buttons, |_| {});
        ja1front::elog!("day-end box end");
        self.show();
    }
    fn button_sound(&mut self, which: u8) {
        ja1front::sound::screen_button(self.iso, self.exe, which as i32);
    }
    fn ok_face(&mut self, b: u8, pressed: bool) {
        ja1front::dayloop::dayend_ok_face(&mut self.s, self.iso, self.exe, b, pressed);
        self.show();
    }
    fn wait_left_up(&mut self) {
        let hold = ja1front::pointer::ButtonHold::press(self.at);
        loop {
            ja1front::dostime::pause(Duration::from_millis(10));
            self.read_input();
            if self.buttons & 1 == 0 {
                break;
            }
        }
        hold_end(self.cv, Some(hold));
    }
    fn present(&self, k: usize) -> bool {
        self.w.soldiers[k * 0x200 + 0x182] != 0
    }
    fn tip(&mut self, k: Option<usize>) {
        // ShowTooltip with the shown number and HideTooltip with none shown change nothing.
        if k.map_or(0, |k| k as u8 + 1) != self.tip.n {
            ja1front::elog!("day-end tip {}", k.map_or(0, |k| k + 1));
            self.map.payroll_tip(&mut self.s, &mut self.tip, k).unwrap_or_else(|c| fail("payroll", c));
            self.show();
        }
    }
    fn ask_fire(&mut self, k: usize) -> bool {
        let imgs = self.map.payroll_fire_imgs(self.w, k, &self.s).unwrap_or_else(|c| fail("payroll", c));
        ja1front::elog!("day-end ask fire {}", k);
        let pal = self.pal;
        prompt_mouse(self.cv, self.ev, ja1front::ctlpanel::subtitles(self.w));
        let yes = question_loop(self.cv, self.tx, self.ev, &imgs, &pal, None);
        if !yes {
            ja1front::elog!("day-end fire {} no", k);
        }
        self.read_input();
        self.question = imgs.into_iter().next();
        yes
    }
    fn subtitles(&self) -> bool {
        ja1front::ctlpanel::subtitles(self.w)
    }
    fn close_question(&mut self) {
        self.question = None;
    }
    fn fire(&mut self, k: usize) {
        let nick: Vec<u8> = self.w.soldiers[k * 0x200 + 0x16E..k * 0x200 + 0x177].iter()
            .copied().take_while(|&c| c != 0).collect();
        let sub = ja1front::ctlpanel::subtitles(self.w);
        let said = self.map.payroll_fire(self.w, k);
        ja1front::elog!("day-end fire {}", k);
        ja1front::elog!("day-end quote over the question {}", self.question.is_some() as u8);
        if let Some(a) = said {
            // 0x65E1E: with Subtitles on, the quote shows over the question box.
            let (s, pal) = (self.question.take().unwrap_or_else(|| self.s.clone()), self.pal);
            fire_balloon(self.iso, self.exe, &a, &nick, sub, &s, &pal, self.cv, self.tx, self.ev);
        }
        self.read_input();
    }
    fn redraw(&mut self) {
        self.s = self.map.payroll_again(self.w).unwrap_or_else(|c| fail("payroll", c));
        ja1front::dayloop::dayend_ok_face(&mut self.s, self.iso, self.exe, self.b, false);
        self.show();
    }
}

