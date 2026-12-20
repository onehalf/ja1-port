#[cfg(feature = "gui")]
use std::time::Duration;

#[cfg(feature = "gui")]
use ja1front::dostime::Instant;
#[cfg(feature = "gui")]
use ja1front::uirevamp::GamePx;
#[cfg(feature = "gui")]
use sdl2::{event::Event, keyboard::Keycode};

#[cfg(feature = "gui")]
use crate::app::keys::{aim_key_bytes, wanted_buttons_up};
#[cfg(feature = "gui")]
use crate::frame::{self, Frame};
#[cfg(feature = "gui")]
use crate::{die, fail, SCALE, WINDOW_OPEN};
use crate::{write_png_wh, SH, SW};

/// Plan D part 2 (#98 Insert #15658): a tactical modal loop's 320 x 200 rect shown as a card centred on the wide
/// canvas (the map shows round it). One presenter for the loops that had their own `screen_pixel` closure.
#[cfg(any(test, feature = "gui"))]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct CanvasCard {
    /// The card on the canvas (x, y, w, h).
    pub(crate) at: (i32, i32, i32, i32),
    /// The card's top left in the 320 x 200 frame.
    pub(crate) org: (i32, i32),
    /// What a canvas pixel outside the card gives.
    pub(crate) out: Outside,
}

/// A canvas pixel outside a `CanvasCard`.
#[cfg(any(test, feature = "gui"))]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Outside {
    /// The card edge (the 1.13b mouse box clamp, no warp).
    Edge,
    /// No frame pixel (-1, -1: no button, a click does nothing).
    Off,
    /// The frame pixel of the canvas as before (the MENU list: the strip's MENU button stays live).
    Canvas,
}

#[cfg(any(test, feature = "gui"))]
impl CanvasCard {
    /// The card of frame rect `r` centred on the canvas that the tactical screen set (None: no canvas, mod off).
    #[cfg(feature = "gui")]
    pub(crate) fn centred(name: &str, r: (i32, i32, i32, i32), out: Outside) -> Option<Self> {
        let cc = Self::placed(r, out)?;
        ja1front::elog!("wide card {} at {} {} {} {}", name, cc.at.0, cc.at.1, cc.at.2, cc.at.3);
        Some(cc)
    }

    /// `centred` without the `wide card` line, for a caller that runs on each frame (the zoom message logs its own
    /// line once per zoom step).
    #[cfg(feature = "gui")]
    pub(crate) fn placed(r: (i32, i32, i32, i32), out: Outside) -> Option<Self> {
        let at = frame::wide_src_layout().map(|l| ja1front::uirevamp::centre_card(&l, (r.2, r.3)))?;
        Some(CanvasCard { at, org: (r.0, r.1), out })
    }

    /// The frame pixel of canvas pixel `c` (None for `c`: the window pixel is off the canvas). None = the frame
    /// pixel of the canvas as before (`Outside::Canvas`).
    pub(crate) fn frame_pixel(&self, c: Option<(i32, i32)>) -> Option<(i32, i32)> {
        let at = self.at;
        let on = |cx: i32, cy: i32| (at.0..at.0 + at.2).contains(&cx) && (at.1..at.1 + at.3).contains(&cy);
        match (c, self.out) {
            (Some((cx, cy)), Outside::Edge) => Some(ja1front::uirevamp::card_to_frame(at, self.org, (cx, cy))),
            (Some((cx, cy)), _) if on(cx, cy) => Some(ja1front::uirevamp::card_to_frame(at, self.org, (cx, cy))),
            (None, Outside::Edge) => Some(self.org),
            (_, Outside::Off) => Some((-1, -1)),
            _ => None,
        }
    }
}

/// The frame pixel of window pixel (x, y) in a modal loop: through its canvas card, else the 320 x 200 frame.
#[cfg(feature = "gui")]
pub(crate) fn card_pixel(cv: &Frame, card: Option<CanvasCard>, x: i32, y: i32) -> (i32, i32) {
    match card {
        Some(c) => c.frame_pixel(frame::canvas_of(cv.window().size(), x, y)).unwrap_or_else(|| screen_pixel(cv, x, y)),
        None => screen_pixel(cv, x, y),
    }
}

/// The tactical message box of `s` over `idx` (panel.md "Tactical messages"). Plan D part 2 (#98 Insert #15658): with
/// the `ui_revamp` canvas the box is a dark card centred on the canvas (`frame::add_wide_dark_card`) and `idx` stays
/// without it; else the box goes into `idx` as in 1.13b.
#[cfg(feature = "gui")]
pub(crate) fn msgbox_on(iso: &str, exe: &str, tileset: u8, s: &[u8], idx: &mut [u8]) {
    let card = ja1front::msgbox::tactical_card(iso, exe, tileset, s).unwrap_or_else(|c| fail("message box", c));
    match CanvasCard::centred("message", card.0, Outside::Off) {
        Some(cc) => frame::add_wide_dark_card(Some(ja1front::uirevamp::SurfaceId::Message), cc.at, card.1, card.2),
        None => ja1front::msgbox::draw_tactical(iso, exe, tileset, s, idx).unwrap_or_else(|c| fail("message box", c)),
    }
}

/// Plan D part 2 B11 (#98 Insert #15658): frame `n` of a speech balloon (`f`, built over `idx`) on the `ui_revamp`
/// canvas. The face box is a clear card over its merc's slot in the slot row (centred for Santino) and the text a
/// clear card above it (`uirevamp::balloon_place`); the returned frame has neither (idx there), so nothing of the
/// balloon shows twice. Mod off (no canvas) or no balloon parts: `f` as it is.
#[cfg(feature = "gui")]
pub(crate) fn balloon_on_canvas(f: &[u8], idx: &[u8], n: usize) -> Vec<u8> {
    let mut img = f.to_vec();
    let (Some(l), Some(bc)) = (frame::wide_src_layout(), ja1front::balloon::last_cards()) else { return img };
    let face_px = cut_rect(&mut img, idx, bc.face);
    let text = bc.text.filter(|_| n >= ja1front::balloon::SLIDE_IN.len());
    let (fa, ta) = ja1front::uirevamp::balloon_place(&l, bc.slot, bc.face, text.as_ref().map(|t| (t.0 .2, t.0 .3)));
    // The face and its frame line only (`Balloon::frame`): an opaque card of that rect in the face box; the rest of
    // the box is the picture under it, so the canvas shows there. A small frame (w <= 28) draws no face.
    match ja1front::balloon::face_rect(n) {
        Some((x, y, w, h)) => {
            let px = (0..h).flat_map(|j| (0..w).map(move |i| (i, j))).map(|(i, j)| face_px[((y + j) * bc.face.2 + x + i) as usize]).collect();
            frame::add_wide_card(Some(ja1front::uirevamp::SurfaceId::BalloonFace), (fa.0 + x, fa.1 + y, w, h), px);
        }
        None => {
            frame::remove_wide_card(ja1front::uirevamp::SurfaceId::BalloonFace);
        }
    }
    if n == 0 {
        ja1front::elog!("wide card balloon face at {} {} {} {}", fa.0, fa.1, fa.2, fa.3);
    }
    if let (Some((r, tpx)), Some(ta)) = (text, ta) {
        cut_rect(&mut img, idx, r);
        if n == ja1front::balloon::SLIDE_IN.len() {
            ja1front::elog!("wide card balloon text at {} {} {} {}", ta.0, ta.1, ta.2, ta.3);
        }
        frame::add_wide_clear_card(Some(ja1front::uirevamp::SurfaceId::BalloonText), ta, tpx);
    }
    img
}

/// The battle box (strategic.md "The battle box") over `idx`. Plan D part 2 (#98 Insert #15658): with the `ui_revamp`
/// canvas the box is a dark card centred on the canvas and `idx` stays without it; else the box goes into `idx`.
#[cfg(feature = "gui")]
pub(crate) fn battlebox_on(iso: &str, exe: &str, tileset: u8, s: i32, counts: (u8, u8, u8), kind: i32, idx: &mut [u8]) {
    let card = ja1front::battlebox::tactical_card(iso, exe, tileset, s, counts, kind).unwrap_or_else(|c| fail("battle box", c));
    match CanvasCard::centred("battle", card.0, Outside::Off) {
        Some(cc) => frame::add_wide_dark_card(Some(ja1front::uirevamp::SurfaceId::Battle), cc.at, card.1, card.2),
        None => ja1front::battlebox::draw_tactical(iso, exe, tileset, s, counts, kind, idx)
            .unwrap_or_else(|c| fail("battle box", c)),
    }
}

/// Plan D part 1 (#98 Insert #15658): where a 320 x 200 picture shows with the `ui_revamp` mod on. Each call site
/// names it; with the mod off (no wide source) both show the 320 x 200 frame.
#[cfg(feature = "gui")]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Show {
    /// The tactical frame and the modal loops over it: the wide canvas (`frame::wide_blit`).
    Canvas,
    /// Every other 320 x 200 screen (map, office, A.I.M., day end, films): the floating window (Insert #15518).
    Window,
}

/// Insert #15732 B20: the tactical screen shows on the ui_revamp canvas in this window (mod on, window big enough).
#[cfg(feature = "gui")]
pub(crate) fn canvas_takes(canvas: &Frame, wide_on: bool, pick: Option<u32>) -> bool {
    wide_on && ja1front::uirevamp::Wide::of(canvas.window().size(), pick, (0, 0)).is_some()
}

/// A tactical picture: the wide canvas when the tactical screen set a wide source, else the 320 x 200 frame.
#[cfg(feature = "gui")]
pub(crate) fn blit_canvas(tex: &mut sdl2::render::Texture, idx: &[u8], pal: &[u8; 768], w: u32, h: u32) {
    blit_on(Show::Canvas, tex, idx, pal, w, h);
}

#[cfg(feature = "gui")]
pub(crate) fn blit_on(show: Show, tex: &mut sdl2::render::Texture, idx: &[u8], pal: &[u8; 768], w: u32, h: u32) {
    if show == Show::Canvas && w * h == SW * SH {
        frame::wide_blit(idx, pal);
    }
    blit(tex, idx, pal, w, h);
    frame::set_canvas_pic(show == Show::Canvas);
}

/// A 320 x 200 screen in the floating window (no canvas: `Show::Window`); the texture gets the picture.
#[cfg(feature = "gui")]
pub(crate) fn blit(tex: &mut sdl2::render::Texture, idx: &[u8], pal: &[u8; 768], w: u32, h: u32) {
    frame::set_canvas_pic(false);
    if w * h == SW * SH {
        record_frame(idx, pal);
        if frame::input_on() {
            let mut g = LAST_PIC.lock().unwrap_or_else(|e| e.into_inner());
            g.clear();
            g.extend_from_slice(idx);
            g.extend_from_slice(pal);
        }
        // #64 rig: the DOS pointer is drawn into the picture, so it takes this palette's colours.
        frame::dos_palette(pal);
    }
    match tex.with_lock(None, |buf: &mut [u8], pitch: usize| {
        for y in 0..h as usize {
            for x in 0..w as usize {
                let v = idx[y * w as usize + x] as usize * 3;
                let d = y * pitch + x * 3;
                buf[d..d + 3].copy_from_slice(&pal[v..v + 3]);
            }
        }
    }) {
        Ok(()) => frame::sdl_ok("texture lock"),
        Err(e) => frame::sdl_err("texture lock", &e),
    }
}

/// Logs a fatal SDL setup/resource error, shows an error box if a window is open, and exits.
#[cfg(feature = "gui")]
pub(crate) fn sdl_die(msg: String) -> ! {
    ja1front::elog!("ja1-port: {}", msg);
    if ja1front::crashlog::box_due(
        WINDOW_OPEN.load(std::sync::atomic::Ordering::Relaxed),
        std::env::var("JA1_CRASH_BOX").ok().as_deref(),
        std::thread::current().name(),
    ) {
        use sdl2::messagebox::{show_simple_message_box, MessageBoxFlag};
        let _ = show_simple_message_box(MessageBoxFlag::ERROR, "JA1 port", &msg, None);
    }
    crate::exit(1)
}

/// Creates a streaming RGB24 texture or exits with a logged SDL error on failure.
#[cfg(feature = "gui")]
pub(crate) fn streaming_tex<'a>(
    tc: &'a sdl2::render::TextureCreator<sdl2::video::WindowContext>,
    w: u32,
    h: u32,
) -> sdl2::render::Texture<'a> {
    tc.create_texture_streaming(sdl2::pixels::PixelFormatEnum::RGB24, w, h)
        .unwrap_or_else(|e| sdl_die(format!("SDL texture ({}x{}): {}", w, h, e)))
}

/// Insert #15423 part 2: the game picture blit got last (320x200 indexes + palette), for a `JA1_INPUT` grab line.
pub(crate) static LAST_PIC: std::sync::Mutex<Vec<u8>> = std::sync::Mutex::new(Vec::new());

/// A `JA1_INPUT` grab line: the game picture shown last as a PNG (palette 8-bit as blit got it).
pub fn grab_last(path: &str) {
    let g = LAST_PIC.lock().unwrap_or_else(|e| e.into_inner());
    let n = (SW * SH) as usize;
    if g.len() != n + 768 {
        ja1front::elog!("input grab {}: no picture yet", path);
        return;
    }
    let mut pal = [0u8; 768];
    pal.copy_from_slice(&g[n..]);
    match write_png_wh(path, &g[..n], &pal, SW, SH) {
        Ok(()) => ja1front::elog!("input grab {} at frame {}", path, ja1front::testinput::frame_of(ja1front::dostime::test_ms())),
        Err(e) => ja1front::elog!("input grab {}: {}", path, e),
    }
}

/// #31 step 4: JA1_FRAMES=FILE records every DISTINCT frame that the window shows (tools/effects.py reads it):
/// the header "JA1F", then per frame u32 ms since the first frame (real time), the 320x200 colour indexes and the
/// 768-byte palette as blit got it (8-bit values).
#[cfg(feature = "gui")]
pub(crate) fn record_frame(idx: &[u8], pal: &[u8; 768]) {
    use std::io::Write;
    type Rec = (std::fs::File, Vec<u8>);
    pub(crate) static REC: std::sync::Mutex<Option<Option<Rec>>> = std::sync::Mutex::new(None);
    let mut g = REC.lock().unwrap();
    let rec = g.get_or_insert_with(|| {
        let path = std::env::var("JA1_FRAMES").ok()?;
        let mut f = std::fs::File::create(&path).unwrap_or_else(|e| die(format!("{}: {}", path, e)));
        f.write_all(b"JA1F").expect("JA1_FRAMES write");
        Some((f, Vec::new()))
    });
    let Some((f, last)) = rec else { return };
    if last.len() == idx.len() + 768 && last[..idx.len()] == *idx && last[idx.len()..] == pal[..] {
        return;
    }
    last.clear();
    last.extend_from_slice(idx);
    last.extend_from_slice(pal);
    let ms = frame::record_ms();
    f.write_all(&ms.to_le_bytes()).and_then(|_| f.write_all(last)).expect("JA1_FRAMES write");
}

/// A fade (ending.md op 24 / 25 rule; office::fade) of `img` with the colours `pal` (6-bit): n steps from level
/// `from` to `to`, one level per vertical retrace (1/70 s).
#[cfg(feature = "gui")]
pub(crate) fn fade_show(cv: &mut Frame, tx: &mut sdl2::render::Texture<'_>, img: &[u8],
             pal: &[u8; 768], n: i32, from: i32, to: i32, show: Show) {
    // FadePalette? 0x52908 writes one level per vertical retrace (70 Hz); the draw time is part of that step.
    let t0 = ja1front::dostime::Instant::now();
    for (k, p) in ja1front::office::fade(pal, n, from, to).iter().enumerate() {
        blit_on(show, tx, img, &ja1front::eod::scale_palette(p), SW, SH);
        cv.draw(tx);
        cv.present();
        ja1front::dostime::pause(ja1front::dostime::retrace_due(k).saturating_sub(t0.elapsed()));
    }
}

/// `fade_show` for a palette in 8-bit window form (the tactical palette, the island map's): the fade runs on the 6-bit
/// values of the original's DAC.
#[cfg(feature = "gui")]
pub(crate) fn fade_show8(cv: &mut Frame, tx: &mut sdl2::render::Texture<'_>, img: &[u8],
              pal8: &[u8; 768], n: i32, from: i32, to: i32, show: Show) {
    fade_show(cv, tx, img, &pal8.map(|v| v >> 2), n, from, to, show);
}

/// The SDL window of a run (the main menu, the office and play share it).
#[cfg(feature = "gui")]
pub(crate) struct Gfx {
    pub(crate) sdl: sdl2::Sdl,
    pub(crate) canvas: Frame,
    pub(crate) events: sdl2::EventPump,
    /// music.md "Output": the music's own audio device (None: no audio device).
    pub(crate) music: Option<sdl2::audio::AudioDevice<MusicOut>>,
}

/// Not in the original: with `JA1_MUTE_UNFOCUSED` = 1 the window is silent while another window has the keyboard
/// focus (to compare the port with the original side by side). The sound still runs, only the output is muted.
#[cfg(feature = "gui")]
pub(crate) fn muted() -> bool {
    ja1front::config::on(ja1front::config::MUTE_WHEN_AWAY) && !frame::has_focus()
}

/// music.md "Output": the window renders the music from the audio callback.
#[cfg(feature = "gui")]
pub(crate) struct MusicOut {
    buf: Vec<i32>,
}

#[cfg(feature = "gui")]
impl sdl2::audio::AudioCallback for MusicOut {
    type Channel = i16;
    fn callback(&mut self, out: &mut [i16]) {
        self.buf.clear();
        self.buf.resize(out.len(), 0);
        ja1front::music::with(|m| m.render(&mut self.buf));
        ja1front::sound::screen(|s| s.render_add(&mut self.buf));
        if muted() {
            self.buf.fill(0);
        }
        for (o, v) in out.iter_mut().zip(self.buf.iter()) {
            *o = (*v).clamp(-32768, 32767) as i16;
        }
    }
}

/// The test clock's audio device (JA1_TEST_CLOCK=1 with JA1_DUMMY_SCREEN_AUDIO): the MusicOut callback for each
/// buffer of 1024 samples (the real device's size) that is due in game time; the samples go nowhere. A buffer waits
/// while the game holds the music or the screen sound (the device runs on the game's own thread here).
#[cfg(feature = "gui")]
pub(crate) fn virtual_audio_tick() {
    use std::sync::Mutex;
    const BUF: u64 = 1024;
    pub(crate) static MADE: Mutex<u64> = Mutex::new(0);
    let due = ja1front::dostime::test_ns() as u128 * ja1front::sound::RATE as u128 / 1_000_000_000;
    let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
    let mut buf = vec![0i32; BUF as usize];
    while (*made + BUF) as u128 <= due {
        buf.fill(0);
        let ok = ja1front::music::try_with(|m| {
            ja1front::sound::try_screen(|s| {
                m.render(&mut buf);
                s.render_add(&mut buf);
            })
            .is_some()
        });
        if ok != Some(true) {
            return;
        }
        *made += BUF;
    }
}

#[cfg(feature = "gui")]
pub(crate) fn gfx(title: &str, iso: &str, exe: &str) -> Gfx {
    // Insert #14598 step 4: the INV archives fill the read cache in the background (nothing waits for it).
    if let Some(d) = std::path::Path::new(exe).parent() {
        ja1front::datacache::preload_inv(d);
    }
    let sdl = sdl2::init().unwrap_or_else(|m| die(format!("SDL: {}", m)));
    let video = sdl.video().unwrap_or_else(|m| die(format!("SDL video: {}", m)));
    // Insert #14698 part A: a failed save and a crash show a box (stderr has no reader at a double-click start).
    WINDOW_OPEN.store(true, std::sync::atomic::Ordering::Relaxed);
    ja1front::savewrite::set_fail_hook(Some(Box::new(|t| {
        use sdl2::messagebox::{show_simple_message_box, MessageBoxFlag};
        let _ = show_simple_message_box(MessageBoxFlag::ERROR, "JA1 port", t, None);
    })));
    // config.rs window options (port options): size, full screen, smooth scaling (the hint holds for the textures
    // made after it).
    let look = frame::look();
    if look.smooth {
        sdl2::hint::set("SDL_RENDER_SCALE_QUALITY", "linear");
    }
    let mut b = video.window(title, SW * look.scale, SH * look.scale);
    b.position_centered();
    if look.fullscreen {
        b.fullscreen_desktop();
    }
    let canvas = Frame::new(&mut b, SW, SH).unwrap_or_else(|e| sdl_die(e));
    // #98 ui_revamp rule 2 (Insert #15017 slice 1d): the other screens at an integer scale in a stone frame.
    if ja1front::uirevamp::on() {
        frame::set_stone(ja1front::panel::stone_rgb_of(iso, exe));
        // Insert #15518: the retail screens in a window with the card frame.
        frame::set_screen_card(ja1front::panel::card_frame_rgb_of(iso, exe, SW as i32, SH as i32));
    }
    pointer_install(iso, exe);
    frame::drop_lone_modifiers();
    let events = sdl.event_pump().unwrap_or_else(|m| sdl_die(format!("SDL events: {}", m)));
    let want = sdl2::audio::AudioSpecDesired { freq: Some(ja1front::sound::RATE as i32), channels: Some(1), samples: Some(1024) };
    // SDL's dummy audio driver (tests) has one device only: the sound queue takes it, the music has none.
    // JA1_DUMMY_SCREEN_AUDIO=1 (tests): the screen sound takes it, so a voice on the office and A.I.M. screens plays to its end.
    let screen_audio = std::env::var_os("JA1_DUMMY_SCREEN_AUDIO").is_some();
    let audio = sdl.audio().ok().filter(|a| ja1front::music::opens_device(a.current_audio_driver(), screen_audio));
    // the test clock: the screen sound's device plays its buffers in game time (virtual_audio_tick), not real time
    let virt = audio.is_some() && screen_audio && ja1front::dostime::test_clock();
    let music = audio.filter(|_| !virt).and_then(|a| a.open_playback(None, &want, |_| MusicOut { buf: vec![] }).ok());
    if virt {
        frame::AUDIO_TICK.set(virtual_audio_tick).ok();
        ja1front::music::DEVICE.store(true, std::sync::atomic::Ordering::Relaxed);
        ja1front::elog!("audio device on the test clock");
    }
    if let Some(d) = music.as_ref() {
        ja1front::music::DEVICE.store(true, std::sync::atomic::Ordering::Relaxed);
        d.resume();
    }
    // Insert #15893 tests: JA1_CRASH_TEST crashes here, the game window open (the setup window's game child crashes).
    if title != "JA1 Setup" {
        ja1front::crashlog::test_point();
    }
    Gfx { sdl, canvas, events, music }
}

#[cfg(feature = "gui")]
thread_local! {
    /// panel.md "The mouse pointer": the window's pointers for shapes 0, 200, 202, 203, 201, and the shape shown while
    /// no button is held (0, 201 or 202).
    pub(crate) static POINTERS: std::cell::RefCell<Vec<sdl2::mouse::Cursor>> = const { std::cell::RefCell::new(Vec::new()) };
    pub(crate) static POINTER_BASE: std::cell::Cell<i32> = const { std::cell::Cell::new(0) };
    /// A map flip hides the pointer now (stderr `pointer flip 0|1` at each change).
    pub(crate) static POINTER_FLIP: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The pointer is off over the island map or the guard map (stderr `pointer map 0|1` at each change).
    pub(crate) static POINTER_MAP: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The system pointer shown (None = not set yet).
    pub(crate) static POINTER_ON: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    pub(crate) static POINTER_WANT: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
    pub(crate) static POINTER_TOP: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    pub(crate) static POINTER_BOX: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    pub(crate) static POINTER_LEFT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    pub(crate) static POINTER_LEFT_VIEW: std::cell::Cell<(u8, bool)> = const { std::cell::Cell::new((1, false)) };
    /// #107 bug 12-04: the mouse is over the event log window (stderr `pointer log 0|1` at each change).
    pub(crate) static POINTER_LOG: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The system pointer on or off (off over the tactical map, where the tile cursor shows the mouse, and while the
/// screen draws a held item at the mouse); stderr `pointer visible 0|1` at each change.
#[cfg(feature = "gui")]
pub(crate) fn pointer_visible(on: bool) {
    POINTER_WANT.with(|v| v.set(on));
    pointer_apply();
}

/// stderr `popup pointer NAME 0|1`: the system pointer state when a popup (box, list, panel) is up. The smoke
/// window_popup_pointer reads it for every popup (Insert #15179: a new modal screen or box prints it too).
#[cfg(feature = "gui")]
pub(crate) fn popup_pointer(name: &str) {
    ja1front::elog!("popup pointer {} {}", name, POINTER_ON.with(|v| v.get()).unwrap_or(false) as u8);
}

/// HideMouse? 0x67368 in the window: the start of a hold in which the game draws by itself (a view slide, a speech balloon,
/// a death morph). Returns the off byte for `pointer_hold_end`. stderr `pointer hold off N` (not over the map: 1).
#[cfg(feature = "gui")]
pub(crate) fn pointer_hold_start(over_map: u8) -> bool {
    let off = ja1front::pointer::hide_mouse(!POINTER_WANT.with(|v| v.get()), over_map);
    ja1front::elog!("pointer hold off {}", (over_map == 0) as u8);
    pointer_visible(!off);
    off
}

/// MouseRedraw? 0x67398 in the window, the end of the hold. A held item stays the frame's picture, not the system pointer.
#[cfg(feature = "gui")]
/// Byte 0x92DCC (`screen_drawn`): the tactical screen is drawn; ShowMouse? does nothing while it is 0.
pub(crate) fn tactical_ready(screen_drawn: u8) -> bool {
    screen_drawn != 0
}

/// The button bits of the mouse driver: bit 0 left, bit 1 right, or-ed with the bits of the presses seen since the
/// last poll (`down`).
/// Keys stay queued while a drag, a map/strip press, a right press or a hold wait runs (WaitRightUp at the end of
/// the right arm of UseItemAt 0x1D9B8: keys act after the release too, live, issue #31). Ledger row 0b4d529:1058.
/// The island map eats every other mouse button (middle, extra) while it is open: none reaches the tactical arms
/// below it (a press there ends a pause or time compression). Ledger row d057aca:1143.
#[cfg(feature = "gui")]
pub(crate) fn map_eats_button(ev: &sdl2::event::Event, map_open: bool) -> bool {
    use sdl2::event::Event;
    map_open && matches!(ev, Event::MouseButtonDown { .. } | Event::MouseButtonUp { .. })
}

#[cfg(feature = "gui")]
pub(crate) fn keys_held(drag: bool, map_press: bool, right_press: bool, hold_wait: bool) -> bool {
    drag || map_press || right_press || hold_wait
}

#[cfg(feature = "gui")]
pub(crate) fn mouse_bits(left: bool, right: bool, down: i32) -> i32 {
    left as i32 | (right as i32) << 1 | down
}

/// One event of the box wait: a key, the window close, a left (bit 0) or right (bit 1) press.
#[cfg(feature = "gui")]
pub(crate) fn box_event(ev: &Event, key: &mut bool, quit: &mut bool, down: &mut u8) {
    match ev {
        Event::KeyDown { .. } => *key = true,
        Event::Quit { .. } => *quit = true,
        Event::MouseButtonDown { mouse_btn: sdl2::mouse::MouseButton::Left, .. } => *down |= 1,
        Event::MouseButtonDown { mouse_btn: sdl2::mouse::MouseButton::Right, .. } => *down |= 2,
        _ => {}
    }
}

/// A key in the question box: Return 13, Escape 27, else its code; no answer while a button is held down.
#[cfg(feature = "gui")]
pub(crate) fn question_key(k: Keycode, held: bool) -> Option<bool> {
    if held {
        return None;
    }
    let c = match k {
        Keycode::Return => 13,
        Keycode::Escape => 27,
        k => k.into_i32().clamp(0, 255) as u8,
    };
    ja1front::question::key_answer(c)
}

/// A button of a wait: pressed since the last poll (an event) or held now.
#[cfg(feature = "gui")]
pub(crate) fn seen_or_held(seen: bool, held: bool) -> bool {
    seen | held
}

/// A wait without face rules ends at any key or button.
#[cfg(feature = "gui")]
pub(crate) fn any_input(key: bool, left: bool, right: bool) -> bool {
    key || left || right
}

/// A Locked balloon inside a pass owes its ticks to the pass timers (`balloon_owed`); outside a pass the game's
/// locked ticks run.
#[cfg(feature = "gui")]
pub(crate) fn pass_owes_ticks(locked: bool, in_pass: bool) -> bool {
    locked && in_pass
}

#[cfg(feature = "gui")]
pub(crate) fn pointer_hold_end(off: bool, over_map: u8, ready: bool, held: bool) {
    let off = ja1front::pointer::mouse_redraw(off, over_map, ready);
    ja1front::elog!("pointer hold end {}", off as u8);
    if !off {
        POINTER_LEFT.with(|v| v.set(false));
    }
    pointer_visible(!off && !held);
}

/// The wait of ShowMessage? 0x27C69 .. 0x27C82 in a box on the tactical screen: MousePoll?, KeyOrClick 0x67E44, then the timer. A
/// press ends the box at its release, and neither a key nor the timer counts until then; a button that was down at the start of the
/// box counts only after it came up. stderr `box release wait` at a press. True when the window closed.
/// `tick` gets the ms since `shown` at each poll (Insert #14823 B: the tactical box mixes the sound by wall time, as
/// the original's sound runs on the timer interrupt while the box waits).
#[cfg(feature = "gui")]
pub(crate) fn box_wait(events: &mut sdl2::EventPump, ms: u64, shown: &Instant, tick: &mut dyn FnMut(u128)) -> bool {
    let level = |m: frame::MouseNow| mouse_bits(m.left(), m.right(), 0) as u8;
    let mut wait = ja1front::invextra::KeyOrClick::new(level(frame::mouse_now()));
    loop {
        let (mut key, mut quit, mut down) = (false, false, 0u8);
        for ev in events.poll_iter() {
            note_last_key(&ev);
            box_event(&ev, &mut key, &mut quit, &mut down);
        }
        if quit {
            return true;
        }
        tick(shown.elapsed().as_millis());
        // (a press and its release between two polls: the driver's queue 0x68470 keeps both)
        let was = wait.in_release();
        let m = frame::mouse_now();
        let mut end = wait.step(mouse_bits(m.left(), m.right(), down as i32) as u8, key && !was);
        if !was && wait.in_release() {
            ja1front::elog!("box release wait");
            end = wait.step(level(frame::mouse_now()), false);
        }
        if end {
            return false;
        }
        if !wait.in_release() && shown.elapsed() >= Duration::from_millis(ms) {
            return false;
        }
        ja1front::dostime::pause(Duration::from_millis(10));
    }
}

/// ja1front::pointer::top_row_hidden in the window: the pointer is off on the top rows of the plain tactical screen.
/// The window's tactical pass decides it per frame, and every box loop lets it go. stderr `pointer top N` at each change.
#[cfg(feature = "gui")]
pub(crate) fn pointer_top(hide: bool) {
    if POINTER_TOP.with(|v| v.replace(hide)) != hide {
        ja1front::elog!("pointer top {}", hide as u8);
    }
    pointer_apply();
}

/// ja1front::pointer::leave_hides in the window: rows 196..199 of the view with no panel show no pointer. stderr `pointer left N`
/// at each change.
#[cfg(feature = "gui")]
pub(crate) fn pointer_left(off: bool) {
    if POINTER_LEFT.with(|v| v.replace(off)) != off {
        ja1front::elog!("pointer left {}", off as u8);
    }
    pointer_apply();
}

/// #107 bug 12-04: the mouse over the event log window (or not); the arrow shows there.
#[cfg(feature = "gui")]
pub(crate) fn pointer_log(over: bool) {
    if POINTER_LOG.with(|v| v.replace(over)) != over {
        ja1front::elog!("pointer log {}", over as u8);
        pointer_apply();
    }
}

/// ShowMessage? 0x27B98 in the window: HidePointer? 0x67BF0 at the start (0x27BBE), ShowMouse? 0x673AC at the end
/// (0x27CC0), so the pointer is off while the box shows. stderr `pointer box N` at each change.
#[cfg(feature = "gui")]
pub(crate) fn pointer_box(on: bool) {
    if POINTER_BOX.with(|v| v.replace(on)) != on {
        ja1front::elog!("pointer box {}", on as u8);
    }
    pointer_apply();
}

#[cfg(feature = "gui")]
pub(crate) fn pointer_apply() {
    // #107 bug 12-04: over the event log the game keeps the last map point (Insert #15787), so it keeps the map's
    // pointer off; the arrow shows there anyway (no box: a box takes the whole screen).
    let log = POINTER_LOG.with(|v| v.get()) && !POINTER_BOX.with(|v| v.get());
    let on = log || (POINTER_WANT.with(|v| v.get()) && !POINTER_TOP.with(|v| v.get()) && !POINTER_BOX.with(|v| v.get())
        && !POINTER_LEFT.with(|v| v.get()));
    // The DOS mouse mode draws the pointer into the picture; the desktop pointer shows only with the mouse released.
    unsafe {
        sdl2::sys::SDL_ShowCursor((on && !frame::dos_captured()) as i32);
    }
    frame::dos_pointer(None, Some(on));
    if POINTER_ON.with(|v| v.replace(Some(on))) != Some(on) {
        ja1front::elog!("pointer visible {}", on as u8);
    }
}

/// panel.md "The switch view" in the window.
#[cfg(feature = "gui")]
pub(crate) struct SwitchUi {
    pub(crate) k: u8,
    pub(crate) step: SwStep,
    pub(crate) t: Instant,
}

#[cfg(feature = "gui")]
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum SwStep {
    /// the open frames (20 ms each), then Up
    Open,
    /// open; a left press on a switch presses it, a right press ends it
    Up,
    /// switch i held down
    Press(usize),
    /// the right button went down: the close starts when it comes up
    WaitRight,
    /// the close frames, then the slot
    Close,
}

/// The index in POINTERS of shape `base` (0, 201 or 202), turned when a button is held (200 / 203; 201 stays).
#[cfg(feature = "gui")]
pub(crate) fn pointer_index(base: i32, buttons: u32) -> usize {
    ja1front::pointer::window_index(base, buttons)
}

/// panel.md "The mouse pointer": the window shows shape `base` (0, 201 or 202) from now on; stderr `pointer shape N`.
#[cfg(feature = "gui")]
pub(crate) fn pointer_shape(base: i32) {
    // #20 C: a screen with a pointer shape shows the pointer (the tactical map may have hidden it before the day end)
    pointer_visible(true);
    if POINTER_BASE.with(|b| b.replace(base)) != base {
        let held = unsafe { frame::get_mouse_state(std::ptr::null_mut(), std::ptr::null_mut()) };
        POINTERS.with(|p| {
            if let Some(c) = p.borrow().get(pointer_index(base, held)) {
                c.set();
            }
        });
        frame::dos_pointer(Some(pointer_index(base, held)), None);
        ja1front::elog!("pointer shape {}", base);
    }
}

/// Shape 202 while the office is up (InitOfficeScreen? 0xCA), shape 0 again when it ends.
#[cfg(feature = "gui")]
pub(crate) struct OfficePointer;

#[cfg(feature = "gui")]
impl OfficePointer {
    pub(crate) fn new() -> OfficePointer {
        pointer_shape(202);
        // The tactical pass can leave the pointer off (the mouse over the map, key A); the office always shows it.
        pointer_visible(true);
        OfficePointer
    }
}

#[cfg(feature = "gui")]
impl Drop for OfficePointer {
    fn drop(&mut self) {
        pointer_shape(0);
    }
}

/// panel.md "The mouse pointer": the window's pointer is shape 0 of the panel sheet (tileset 0 colours, SCALE times
/// as big), shape 200 while a mouse button is held (202 / 203 in the office). stderr `pointer shapes 0 200 202 203`.
#[cfg(feature = "gui")]
pub(crate) fn pointer_install(iso: &str, exe: &str) {
    let (Ok(d), Ok(pal)) = (ja1front::panel::panel_data(iso, exe), ja1front::palette(iso, 0)) else { return };
    let mut set = Vec::new();
    let mut dos = Vec::new();
    for s in [0, 200, 202, 203, 201] {
        let Some(sh) = ja1front::pointer::shape(&d, s) else { return };
        let (dw, dh) = ja1front::pointer::rgba_size(&sh, 1);
        dos.push((sh.pix.clone(), dw, dh, sh.hx, sh.hy));
        let k = SCALE as i32;
        let mut px = ja1front::pointer::rgba(&sh, &pal, k);
        let (w, h) = ja1front::pointer::rgba_size(&sh, k);
        let Ok(surf) = sdl2::surface::Surface::from_data(&mut px, w, h, w * 4, sdl2::pixels::PixelFormatEnum::RGBA32) else { return };
        let Ok(c) = sdl2::mouse::Cursor::from_surface(surf, sh.hx * k, sh.hy * k) else { return };
        set.push(c);
    }
    set[0].set();
    POINTERS.with(|p| *p.borrow_mut() = set);
    if frame::dos_mode() {
        frame::dos_pointers(dos);
        frame::dos_palette(&pal);
        frame::dos_start();
    }
    unsafe extern "C" fn watch(_: *mut std::ffi::c_void, ev: *mut sdl2::sys::SDL_Event) -> i32 {
        let t = (*ev).type_;
        if t == sdl2::sys::SDL_EventType::SDL_MOUSEBUTTONDOWN as u32 || t == sdl2::sys::SDL_EventType::SDL_MOUSEBUTTONUP as u32 {
            let held = frame::get_mouse_state(std::ptr::null_mut(), std::ptr::null_mut());
            POINTERS.with(|p| {
                if let Some(c) = p.borrow().get(pointer_index(POINTER_BASE.with(|b| b.get()), held)) {
                    c.set();
                }
            });
            frame::dos_pointer(Some(pointer_index(POINTER_BASE.with(|b| b.get()), held)), None);
        }
        1
    }
    unsafe { sdl2::sys::SDL_AddEventWatch(Some(watch), std::ptr::null_mut()) };
    ja1front::elog!("pointer shapes 0 200 202 203 201");
}

/// The button number of the message box rule (0 = a button the game does not read).
#[cfg(feature = "gui")]
pub(crate) fn box_button(b: sdl2::mouse::MouseButton) -> u8 {
    match b {
        sdl2::mouse::MouseButton::Left => 1,
        sdl2::mouse::MouseButton::Right => 2,
        _ => 0,
    }
}

/// LoadPopups? 0x288DC (op 71): the drown / injection picture grows over the merc's slot, 50 ms for the first frame
/// and 60 ms for each next one (timer 0x92EF8), then Dissolve puts the saved block back. The game waits meanwhile;
/// the next frame of the game draws over the popup. `base` is the screen under them. False = the window closed.

/// sound.md "Output": the samples mixed since the last call go to the window's audio queue.
#[cfg(feature = "gui")]
pub(crate) fn feed_audio(q: Option<&sdl2::audio::AudioQueue<i16>>, s: &mut ja1front::sound::Sound) {
    let p = std::mem::take(&mut s.pending);
    if let Some(q) = q {
        queue_part(q, &p);
    }
}

/// Late sound waiting in the queue (the window was held up) goes, so the new part plays at once. stderr `audio
/// cleared N ms` for each clear and `audio queue max N ms` every 5 s (the most sound that waited, after the part).
#[cfg(feature = "gui")]
pub(crate) fn queue_part(q: &sdl2::audio::AudioQueue<i16>, p: &[i16]) {
    use std::sync::Mutex;
    pub(crate) static STAT: Mutex<Option<(ja1front::dostime::Instant, u32)>> = Mutex::new(None);
    // the test clock: the queue a player's device would hold (sound::VirtualQueue), not the test box's real one
    pub(crate) static VIRT: Mutex<ja1front::sound::VirtualQueue> = Mutex::new(ja1front::sound::VirtualQueue::ZERO);
    let virt = ja1front::dostime::test_clock();
    let now = ja1front::dostime::test_ns();
    let size = || if virt { VIRT.lock().unwrap().size(now) } else { q.size() };
    let clear = || {
        q.clear();
        VIRT.lock().unwrap().clear(now);
    };
    let ms = |b: u32| b as u64 * 1000 / (2 * ja1front::sound::RATE as u64);
    if ja1front::sound::queue_stale(size()) {
        ja1front::elog!("audio cleared {} ms", ms(size()));
        clear();
    }
    if muted() {
        // the part is dropped, so nothing old plays when the focus comes back
        clear();
        return;
    }
    if virt && q.size() > 10 * 2 * ja1front::sound::RATE {
        // the test box runs ahead of the real device: no more than 10 s wait in its real queue
        q.clear();
    }
    q.queue_audio(p).ok();
    if virt {
        VIRT.lock().unwrap().push(2 * p.len() as u64, now);
    }
    let mut st = STAT.lock().unwrap();
    let (t0, max) = st.get_or_insert((ja1front::dostime::Instant::now(), 0));
    *max = (*max).max(size());
    if t0.elapsed().as_secs() >= 5 {
        ja1front::elog!("audio queue max {} ms", ms(*max));
        *st = Some((ja1front::dostime::Instant::now(), 0));
    }
}

/// panel.md "Speech balloon": the face slides in, the text shows until the wait ends, the face slides out; no game
/// time passes meanwhile. `locked` runs the Locked time of each wait as timer ticks (the balloons of a finished
/// pass); a balloon shown inside a pass (the trap bark before the disarm box, #36 B) must not run them again.
/// Returns false when the window closed.
#[cfg(feature = "gui")]
pub(crate) fn world_view(w: &ja1front::world::World) -> ja1front::sighting::ViewBytes {
    let u = &w.update;
    ja1front::sighting::ViewBytes { view_x: w.view_x, view_y: w.view_y, show_timer: u.show_timer, view_tile: u.view_tile, spotted: u.spotted,
                                    focus_slot: u.focus_slot, focus_last: u.focus_last, shown_slot: u.shown_slot }
}

#[cfg(feature = "gui")]
pub(crate) fn set_world_view(w: &mut ja1front::world::World, b: &ja1front::sighting::ViewBytes) {
    (w.view_x, w.view_y) = (b.view_x, b.view_y);
    let u = &mut w.update;
    (u.show_timer, u.view_tile, u.spotted) = (b.show_timer, b.view_tile, b.spotted);
    (u.focus_slot, u.focus_last, u.shown_slot) = (b.focus_slot, b.focus_last, b.shown_slot);
}

/// WaitLeftUp 0x67C54 and WaitRightUp 0x67C68 of the speech roads: the poll goes on until the buttons are up, with no
/// new picture. The other events stay in the queue. Returns the time of the wait in ms, 0 = no wait.
#[cfg(feature = "gui")]
pub(crate) fn speech_buttons_up(canvas: &Frame, events: &mut impl ButtonRead, left: bool, right: bool, mut tick: impl FnMut(GamePx)) -> u128 {
    let begin = Instant::now();
    let mut waited = false;
    loop {
        let (left_down, right_down, x, y) = events.buttons();
        if wanted_buttons_up(left, right, left_down, right_down) {
            break;
        }
        waited = true;
        let at = game_px(canvas, x, y);
        ja1front::pointer::mouse_poll(at.frame_or_out());
        tick(at);
        ja1front::dostime::pause(Duration::from_millis(5));
    }
    if waited { begin.elapsed().as_millis().max(1) } else { 0 }
}

/// Insert #14709 part 3: a wheel event moves a list down (toward the player = SDL y < 0; a flipped wheel the other way).
#[cfg(feature = "gui")]
pub(crate) fn wheel_down(dy: i32, direction: sdl2::mouse::MouseWheelDirection) -> bool {
    (dy < 0) != (direction == sdl2::mouse::MouseWheelDirection::Flipped)
}

/// One window event of the A.I.M. screen's poll: the mouse place (`to_px` maps window to screen pixels), the presses
/// of this batch (bit 0 left, bit 1 right) and the key bytes. True = the window closes: the program ends.
#[cfg(feature = "gui")]
pub(crate) fn aim_event(evt: &Event, to_px: impl Fn(i32, i32) -> (i32, i32), mouse: &mut (i32, i32), down: &mut i32, keys: &mut Vec<u8>) -> bool {
    match *evt {
        Event::Quit { .. } => return true,
        Event::MouseMotion { x, y, .. } => *mouse = to_px(x, y),
        Event::MouseButtonDown { mouse_btn, x, y, .. } => {
            *mouse = to_px(x, y);
            *down |= match mouse_btn {
                sdl2::mouse::MouseButton::Left => 1,
                sdl2::mouse::MouseButton::Right => 2,
                _ => 0,
            };
        }
        Event::KeyDown { keycode: Some(k), keymod, .. } => keys.extend(aim_key_bytes(k, keymod)),
        _ => {}
    }
    false
}

/// The mouse buttons and place now (left down, right down, window x, y): the speech button-up waits read them.
#[cfg(feature = "gui")]
pub(crate) trait ButtonRead {
    fn buttons(&mut self) -> (bool, bool, i32, i32);
}

#[cfg(feature = "gui")]
impl ButtonRead for sdl2::EventPump {
    fn buttons(&mut self) -> (bool, bool, i32, i32) {
        self.pump_events();
        let ms = frame::mouse_now();
        (ms.left(), ms.right(), ms.x(), ms.y())
    }
}

/// Insert #15263 part 2b: the pixels of rect `r` of 320 x 200 frame `idx` (rows of r.2), and `idx` there back to
/// `keep` (the card leaves the 1.13b frame and goes to the canvas). Parts outside the frame are 0.
#[cfg(feature = "gui")]
pub(crate) fn cut_rect(idx: &mut [u8], keep: &[u8], (x, y, w, h): (i32, i32, i32, i32)) -> Vec<u8> {
    let mut px = vec![0u8; (w.max(0) * h.max(0)) as usize];
    for yy in 0..h {
        for xx in 0..w {
            let (fx, fy) = (x + xx, y + yy);
            if (0..320).contains(&fx) && (0..200).contains(&fy) {
                let i = (fy * 320 + fx) as usize;
                px[(yy * w + xx) as usize] = idx[i];
                idx[i] = keep[i];
            }
        }
    }
    px
}

/// A key press in the DOS key queue: its character code, or the two bytes 0 + a scan code of a key without one.
#[cfg(feature = "gui")]
pub(crate) fn push_dos_key(q: &mut std::collections::VecDeque<u8>, k: sdl2::keyboard::Keycode) {
    let c = k.into_i32();
    if k == sdl2::keyboard::Keycode::F24 {
        q.push_back(frame::CTRL_LETTER.load(std::sync::atomic::Ordering::Relaxed));
    } else if (1..128).contains(&c) {
        q.push_back(c as u8);
    } else {
        q.extend([0, 0x3B]);
    }
}

// Byte 0x95DC3: the last key that KeyOrClick 0x67E44 read in any box. Only WaitMs? clears it, at an Escape, so a click in
// a later WaitMs? reads an old Escape from a box too.
#[cfg(feature = "gui")]
thread_local! {
    pub(crate) static LAST_KEY: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}

/// A key event in a KeyOrClick wait that has no key queue: byte 0x95DC3 takes the key.
#[cfg(feature = "gui")]
pub(crate) fn note_last_key(e: &sdl2::event::Event) {
    if let sdl2::event::Event::KeyDown { keycode: Some(k), .. } = e {
        let mut q = std::collections::VecDeque::new();
        push_dos_key(&mut q, *k);
        if let Some(c) = ja1front::invextra::read_key(&mut q) {
            LAST_KEY.with(|v| v.set(c));
        }
    }
}

/// WaitKeyOrClick 0x67F34 fed by window events: `event` answers true when the wait ended. An Up of a button that was
/// down before the wait counts: the original saw that button at its first poll.
#[cfg(feature = "gui")]
pub(crate) struct WindowWaitKey {
    pub(crate) w: ja1front::invextra::WaitKey,
    pub(crate) level: u8,
    pub(crate) keys: std::collections::VecDeque<u8>,
}

#[cfg(feature = "gui")]
impl WindowWaitKey {
    pub(crate) fn new() -> Self {
        WindowWaitKey { w: ja1front::invextra::WaitKey::new(ja1front::invextra::latch(), 0), level: 0, keys: Default::default() }
    }

    pub(crate) fn poll(&mut self, buttons: u8) -> bool {
        let key = if self.w.in_release() {
            None
        } else {
            ja1front::invextra::read_key(&mut self.keys)
        };
        if let Some(k) = key {
            LAST_KEY.with(|v| v.set(k));
        }
        self.w.step(buttons, key)
    }

    pub(crate) fn event(&mut self, ev: &sdl2::event::Event) -> bool {
        match ev {
            Event::KeyDown { keycode: Some(k), .. } => push_dos_key(&mut self.keys, *k),
            Event::MouseButtonDown { mouse_btn, .. } => self.level |= dos_button(*mouse_btn),
            Event::MouseButtonUp { mouse_btn, .. } => {
                let bit = dos_button(*mouse_btn);
                if bit != 0 && self.poll(self.level | bit) {
                    return true;
                }
                self.level &= !bit;
            }
            _ => return false,
        }
        self.poll(self.level)
    }
}

/// WaitMs? 0x67F48 in the window: `tick` runs at each pass. Some(true) = Escape, Some(false) = the time passed or
/// another key or a click ended this wait, None = the window closed.
/// The start flags stay as the last KeyOrClick left them (`invextra::latch`); the button level is the one at the start.
#[cfg(feature = "gui")]
pub(crate) fn window_wait_ms(events: &mut sdl2::EventPump, ms: u64, tick: impl FnMut(u128)) -> Option<bool> {
    let m = frame::mouse_now();
    let level = m.left() as u8 | (m.right() as u8) << 1;
    let w = ja1front::invextra::WaitMs::from_latch(ms as i32, LAST_KEY.with(|v| v.get()));
    window_wait_run(events, w, level, tick)
}

/// window_wait_ms with button start flags `start`: a button down at the start counts only after it came up.
#[cfg(feature = "gui")]
pub(crate) fn window_wait_from(events: &mut sdl2::EventPump, ms: u64, start: u8, tick: impl FnMut(u128)) -> Option<bool> {
    let w = ja1front::invextra::WaitMs::new(ms as i32, start, LAST_KEY.with(|v| v.get()));
    window_wait_run(events, w, start, tick)
}

/// The poll loop of window_wait_from / window_wait_ms; `level` = the button level at the start.
#[cfg(feature = "gui")]
pub(crate) fn window_wait_run(events: &mut sdl2::EventPump, mut w: ja1front::invextra::WaitMs, mut level: u8, mut tick: impl FnMut(u128)) -> Option<bool> {
    let (t0, mut keys) = (Instant::now(), std::collections::VecDeque::new());
    loop {
        let mut ups = 0u8;
        for ev in events.poll_iter() {
            match ev {
                Event::Quit { .. } => return None,
                Event::KeyDown { keycode: Some(k), .. } => push_dos_key(&mut keys, k),
                Event::MouseButtonDown { mouse_btn, .. } => level |= dos_button(mouse_btn),
                Event::MouseButtonUp { mouse_btn, .. } => ups |= dos_button(mouse_btn),
                _ => {}
            }
        }
        let key = if w.in_release() { None } else { keys.pop_front().map(|k| if k == 0 { keys.pop_front().unwrap_or(0) } else { k }) };
        let ms_now = t0.elapsed().as_millis();
        let answer = w.step(ms_now.min(i32::MAX as u128) as i32, level, key);
        LAST_KEY.with(|v| v.set(w.last_key));
        if let Some(esc) = answer {
            return Some(esc);
        }
        // A press and a release in one pass still count: the level goes down after the step that saw the press.
        level &= !ups;
        tick(ms_now);
        ja1front::dostime::pause(Duration::from_millis(5));
    }
}

/// The DOS button bit of a window button (bit 0 left, bit 1 right).
#[cfg(feature = "gui")]
pub(crate) fn dos_button(b: sdl2::mouse::MouseButton) -> u8 {
    match b {
        sdl2::mouse::MouseButton::Left => 1,
        sdl2::mouse::MouseButton::Right => 2,
        _ => 0,
    }
}

/// Window pixel -> tactical screen pixel (-1 outside).
#[cfg(feature = "gui")]
/// The size of the game frame in the window (#80 hold_actions scales the mouse motion with it).
pub(crate) fn frame_size(canvas: &Frame) -> (u32, u32) {
    let (ww, wh) = canvas.window().size();
    let (_, _, fw, fh) = frame::frame_rect(ww, wh, SW, SH);
    (fw, fh)
}

#[cfg(feature = "gui")]
pub(crate) fn screen_pixel(canvas: &Frame, x: i32, y: i32) -> (i32, i32) {
    let (ww, wh) = canvas.window().size();
    frame::limited_pixel(ww, wh, x, y)
}

/// `screen_pixel` as a game point (Plan D part 4 (a): a map pixel outside the 1.13b view is `GamePx::Map`).
#[cfg(feature = "gui")]
pub(crate) fn game_px(canvas: &Frame, x: i32, y: i32) -> GamePx {
    let (ww, wh) = canvas.window().size();
    frame::game_pixel(ww, wh, x, y)
}

/// The end of a button hold (MouseRestorePos? 0x67444): the mouse goes back to the place of the press.
#[cfg(feature = "gui")]
pub(crate) fn hold_end(canvas: &Frame, hold: Option<ja1front::pointer::ButtonHold>) {
    if let Some((x, y)) = hold.and_then(|h| h.step(0)) {
        ja1front::elog!("mouse back {} {}", x, y);
        warp_kept(canvas, x, y, "hold_end");
    }
}

/// Moves the mouse to a screen pixel.
#[cfg(feature = "gui")]
/// YesNoPrompt? 0x28D88 in the window: `question::prompt_warp` with the place of the mouse now.
pub(crate) fn prompt_mouse(cv: &Frame, _ev: &sdl2::EventPump, sub: bool) {
    let ms = frame::mouse_now();
    if let Some((x, y)) = ja1front::question::prompt_warp(sub, screen_pixel(cv, ms.x(), ms.y())) {
        warp_frame(&cv.window().subsystem().sdl().mouse(), cv, x, y);
        ja1front::elog!("prompt mouse {} {}", x, y);
    }
}

/// `viewmode::margin_late` with the map window of the world.
#[cfg(feature = "gui")]
pub(crate) fn margin_late_at(w: &ja1front::world::World, wait: Option<((i32, i32), ja1front::dostime::Instant)>, x: i32, y: i32) -> Option<(i32, i32)> {
    // Insert #15513 part 1: the ui_revamp canvas has no 1.13b strip beside the map; no margin move, no late event.
    if frame::wide().is_some() {
        return None;
    }
    let (cols, rows, l, t) = ja1front::viewmode::world_window(w);
    ja1front::viewmode::margin_late((l, t, l + cols * 16 - 1, t + rows * 14 - 1), wait.map(|(p, t0)| (p, t0.elapsed().as_millis())), x, y)
}

/// `viewmode::margin_mouse` with the map window of the world.
#[cfg(feature = "gui")]
pub(crate) fn margin_to(w: &ja1front::world::World, over_map: bool, x: i32, y: i32) -> Option<(i32, i32)> {
    if frame::wide().is_some() {
        return None;
    }
    let (cols, rows, l, t) = ja1front::viewmode::world_window(w);
    ja1front::viewmode::margin_mouse((l, t, l + cols * 16 - 1, t + rows * 14 - 1), over_map, x, y)
}

/// A 1.13b warp of the mouse. Insert #15513 part 1: with the #98 ui_revamp canvas the pointer moves only by the
/// player's hand, so every 1.13b warp is dropped (stderr `warp drop SRC`); `warp_kept` is the short kept list.
#[cfg(feature = "gui")]
#[track_caller]
pub(crate) fn warp_frame(_mouse: &sdl2::mouse::MouseUtil, canvas: &Frame, x: i32, y: i32) -> bool {
    let at = std::panic::Location::caller();
    let src = format!("main.rs:{}", at.line());
    if frame::wide().is_some() {
        ja1front::elog!("warp drop {} to {} {}", src, x, y);
        return false;
    }
    warp_to(canvas, x, y, &src)
}

/// A warp that the ui_revamp canvas keeps (Insert #15513 part 1): the button hold return (MouseRestorePos? 0x67444).
#[cfg(feature = "gui")]
pub(crate) fn warp_kept(canvas: &Frame, x: i32, y: i32, src: &str) -> bool {
    warp_to(canvas, x, y, src)
}

#[cfg(feature = "gui")]
pub(crate) fn warp_to(canvas: &Frame, x: i32, y: i32, src: &str) -> bool {
    let (ww, wh) = canvas.window().size();
    let Some((wx, wy)) = frame::window_at(ww, wh, x, y) else {
        ja1front::elog!("warp none {} to {} {}", src, x, y);
        return false;
    };
    frame::warp_window(canvas.window().raw(), wx, wy, src);
    true
}

/// The game state of the top-strip reaction rule (panel.md "Clicks on the top strip").
#[cfg(feature = "gui")]
pub(crate) fn strip_click_env(w: &ja1front::world::World) -> ja1front::strips::ClickEnv {
    let cur = w.cur_sector as usize;
    let mercs = if cur < 60 { w.sector_state.get(cur * 9 + 2).copied().unwrap_or(0) } else { 0 };
    let sel = w.selected as usize;
    let sel_hp = if sel < 8 { w.soldiers[sel * ja1front::soldier::REC + 0x183] } else { 0 };
    ja1front::strips::ClickEnv { turn_shown: w.update.turn_shown, combat: w.combat, selected: w.selected, mercs, sel_hp }
}
