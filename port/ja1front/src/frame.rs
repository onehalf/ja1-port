//! The game window keeps the shape of its picture (the maintainer, sticky #1 Inserts 11519 + 11524): 8:5 for the game, on every
//! platform. `Frame` wraps the SDL canvas: the draw sites still write `copy(tex, None, None)` + `present()`, and
//! these two calls do the work. A maximized or full-screen window shows the picture with black bars; mouse positions
//! go through `screen_pixel` / `warp_frame`. No SDL logical size: it would scale mouse events but not `mouse_state`.
use sdl2::rect::Rect;
use sdl2::sys;
use sdl2::render::{Canvas, Texture};
use sdl2::video::{Window, WindowBuilder};
use ja1front::mouselimit::{clamp, Limit, FULL};
use ja1front::dosmouse;

const SW: u32 = 320;
const SH: u32 = 200;

/// Rounding room of `shape_fix`, in `w * sh - h * sw` units of the reduced shape: about one pixel.
fn near_shape(w: u32, h: u32, sw: u32, sh: u32) -> bool {
    (w as i64 * sh as i64 - h as i64 * sw as i64).abs() <= sw as i64
}

fn reduced(sw: u32, sh: u32) -> (u32, u32) {
    let (mut a, mut b) = (sw, sh);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    (sw / a, sh / a)
}

/// The size to ask for after the window got `w` x `h`: same area, the shape `sw`:`sh`. Stateless, because a window
/// manager can apply its own size again at the mouse release, and SDL sends two events per resize. `None`: leave it.
pub fn shape_fix(w: u32, h: u32, sw: u32, sh: u32) -> Option<(u32, u32)> {
    let (sw, sh) = reduced(sw, sh);
    if w == 0 || h == 0 || near_shape(w, h, sw, sh) {
        return None;
    }
    let nw = (((w as f64) * (h as f64) * (sw as f64) / (sh as f64)).sqrt() + 0.5) as u32;
    let nh = (nw * sh + sw / 2) / sw;
    Some((nw, nh)).filter(|&s| s != (w, h))
}

/// The part of a `w` x `h` window that shows a `sw` x `sh` picture (x, y, w, h).
pub fn frame_rect(w: u32, h: u32, sw: u32, sh: u32) -> (i32, i32, u32, u32) {
    // #98 ui_revamp rule 2: with the stone frame the screen picture keeps an integer scale in the middle.
    if stone_on() {
        // Insert #15518 rule 2: a retail screen = a window at the UI scale in the card frame.
        if let Some(r) = screen_window_rect(w, h, sw, sh) {
            return r;
        }
        if let Some(r) = ja1front::uirevamp::stone_rect(w, h, sw, sh) {
            return r;
        }
    }
    let (rw, rh) = reduced(sw, sh);
    if near_shape(w, h, rw, rh) {
        (0, 0, w, h)
    } else if w as u64 * rh as u64 > h as u64 * rw as u64 {
        let fw = (h as u64 * rw as u64 / rh as u64) as u32;
        (((w - fw) / 2) as i32, 0, fw, h)
    } else {
        let fh = (w as u64 * rh as u64 / rw as u64) as u32;
        (0, ((h - fh) / 2) as i32, w, fh)
    }
}

/// Window pixel -> game screen pixel in a `w` x `h` window. A point on a black bar counts as the nearest screen
/// pixel: the mouse of the original cannot leave the screen. (-1, -1) = left or above the window.
pub fn pixel_of(w: u32, h: u32, x: i32, y: i32) -> (i32, i32) {
    if x < 0 || y < 0 || w == 0 || h == 0 {
        return (-1, -1);
    }
    if let Some(ds) = DESK.with(|c| c.get()) {
        // #103 map desk (Insert #15075): desk pixel -> the 1.13b strategic screen pixel; the rest = out.
        let (ox, oy) = desk_origin((w, h), ds);
        let s = ds.0 as i32;
        return ja1front::mapdesk::frame_pixel((x - ox).div_euclid(s), (y - oy).div_euclid(s)).unwrap_or((-1, -1));
    }
    if let Some(wd) = WIDE.with(|c| c.get()) {
        // #98 ui_revamp: canvas pixel -> 1.13b frame pixel; band, stone and the map outside the 1.13b view = out.
        // Insert #15468 rule 7: the UI at the UI scale, the map at its zoom.
        return wd.frame_pixel_at((w, h), x, y).unwrap_or((-1, -1));
    }
    // Insert #15518 rule 3: outside the retail screen window the game has no pixel (as the band of the canvas).
    if outside_screen_window(w, h, x, y) {
        return (-1, -1);
    }
    let (fx, fy, fw, fh) = frame_rect(w, h, SW, SH);
    let px = (x - fx) as i64 * SW as i64 / fw.max(1) as i64;
    let py = (y - fy) as i64 * SH as i64 / fh.max(1) as i64;
    let px = if x < w as i32 { px.clamp(0, SW as i64 - 1) } else { px };
    let py = if y < h as i32 { py.clamp(0, SH as i64 - 1) } else { py };
    (px as i32, py as i32)
}

/// Insert #15647 B1 (#98 ui_revamp): the 1.13b edge pixel of window pixel (x, y) in the canvas edge band (None =
/// no canvas, or not in the band). The edge scroll reads it over every surface; a click keeps `pixel_of`.
pub fn edge_band_pixel(w: u32, h: u32, x: i32, y: i32) -> Option<(i32, i32)> {
    if DESK.with(|c| c.get()).is_some() {
        return None;
    }
    WIDE.with(|c| c.get())?.edge_pixel_at((w, h), x, y)
}

/// Plan D part 4 (a): `limited_pixel` as a game point; with ui_revamp a map pixel of the canvas outside the 1.13b
/// view is `GamePx::Map` (no 1.13b limit), else the limited frame pixel.
pub fn game_pixel(w: u32, h: u32, x: i32, y: i32) -> ja1front::uirevamp::GamePx {
    if DESK.with(|c| c.get()).is_none() && x >= 0 && y >= 0 && w > 0 && h > 0 {
        if let Some(p @ ja1front::uirevamp::GamePx::Map(..)) = WIDE.with(|c| c.get()).and_then(|wd| wd.game_pixel_at((w, h), x, y)) {
            return p;
        }
    }
    limited_pixel(w, h, x, y).into()
}

/// `window_of` of a game point (None = no window pixel).
pub fn window_of_px(w: u32, h: u32, p: ja1front::uirevamp::GamePx) -> Option<(i32, i32)> {
    match p {
        ja1front::uirevamp::GamePx::Frame(x, y) => window_at(w, h, x, y),
        ja1front::uirevamp::GamePx::Map(..) => WIDE.with(|c| c.get())?.window_pixel_of((w, h), p),
    }
}

/// `pixel_of` under the mouse limit: what the game reads as the mouse position.
pub fn limited_pixel(w: u32, h: u32, x: i32, y: i32) -> (i32, i32) {
    let (px, py) = pixel_of(w, h, x, y);
    if px < 0 {
        return (px, py);
    }
    clamp(LIMIT.with(|c| c.get()), px, py)
}

/// `window_of` for a warp: None = the frame pixel has no place in the window (#98 ui_revamp: band, stone, a part
/// that the layout does not show), so the pointer must not move.
pub fn window_at(w: u32, h: u32, x: i32, y: i32) -> Option<(i32, i32)> {
    let (wx, wy) = window_of(w, h, x, y);
    (WIDE.with(|c| c.get()).is_none() || (wx, wy) != (-1, -1)).then_some((wx, wy))
}

/// The window pixel that the mouse limit `l` moves the pointer at window pixel (x, y) to (None = it stays).
/// Insert #15513 part 1 (a): with ui_revamp a pointer on a part with no 1.13b pixel (band, stone, the map outside
/// the 1.13b view) has no 1.13b limit; a 1.13b pixel keeps the limit, moved to the canvas place of its element.
/// #103 map desk, the same rule: a desk pixel with no 1.13b element (the woods, the plates, the ground: the map code
/// reads `mapdesk::OFF_PIXEL` there) has no 1.13b limit, so a tool limit (TAPPERS, GUARDS) does not pull the pointer
/// off the GUARDS wood to the desk's middle (Insert #15423 part 3 found it by frame; real X hid it because SDL read
/// the press before the warp).
pub fn limit_warp(w: u32, h: u32, x: i32, y: i32, l: Limit) -> Option<(i32, i32)> {
    let (px, py) = pixel_of(w, h, x, y);
    if DESK.with(|c| c.get()).is_some() && (px < 0 || (px, py) == ja1front::mapdesk::OFF_PIXEL) {
        return None;
    }
    if WIDE.with(|c| c.get()).is_some() && px < 0 {
        return None;
    }
    // Insert #15732 B25: outside the retail screen window (Insert #15518 rule 3: no game pixel) the pointer took the
    // limit's corner (a jump to the top-left of the 1.13b guard screen). It counts as the nearest screen pixel, as
    // the black bars do: a limit stops it at the window edge beside it, and a full limit leaves it alone.
    let (px, py) = match screen_window_rect(w, h, SW, SH) {
        Some((fx, fy, fw, fh)) if px < 0 && fw > 0 && fh > 0 => {
            let (nx, ny) = (x.clamp(fx, fx + fw as i32 - 1), y.clamp(fy, fy + fh as i32 - 1));
            let near = pixel_of(w, h, nx, ny);
            if clamp(l, near.0, near.1) == near {
                return None;
            }
            near
        }
        _ => (px, py),
    };
    let (cx, cy) = clamp(l, px, py);
    if (cx, cy) == (px, py) {
        return None;
    }
    window_at(w, h, cx, cy)
}

/// Moves the desktop pointer to a window pixel, with one stderr line `warp SRC from X,Y to X,Y` (Insert #15513 part 1).
pub fn warp_window(win: *mut sys::SDL_Window, wx: i32, wy: i32, src: &str) {
    let (mut x, mut y) = (0, 0);
    unsafe {
        get_mouse_state(&mut x, &mut y);
        sys::SDL_WarpMouseInWindow(win, wx, wy);
    }
    // Insert #15423 part 3: with JA1_INPUT the scripted mouse is the pointer, so a warp moves it as it moves a real one.
    if let Some(i) = INJ.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        (i.x, i.y) = (wx, wy);
    }
    ja1front::elog!("warp {} from {},{} to {},{}", src, x, y, wx, wy);
}

/// Game screen pixel -> the window pixel at its middle, so that `pixel_of` gives the same pixel back at any size.
pub fn window_of(w: u32, h: u32, x: i32, y: i32) -> (i32, i32) {
    if let Some(ds) = DESK.with(|c| c.get()) {
        let (ox, oy) = desk_origin((w, h), ds);
        let (cx, cy) = ja1front::mapdesk::canvas_pixel(x, y);
        let s = ds.0 as i32;
        return (ox + cx * s + s / 2, oy + cy * s + s / 2);
    }
    if let Some(wd) = WIDE.with(|c| c.get()) {
        // Insert #15513 part 1 (b): a frame pixel with no canvas place has no window pixel (was: the window centre).
        return wd.window_pixel((w, h), x, y).unwrap_or((-1, -1));
    }
    let (fx, fy, fw, fh) = frame_rect(w, h, SW, SH);
    (fx + ((x as i64 * 2 + 1) * fw as i64 / (2 * SW as i64)) as i32,
     fy + ((y as i64 * 2 + 1) * fh as i64 / (2 * SH as i64)) as i32)
}

thread_local! { static LIMIT: std::cell::Cell<Limit> = const { std::cell::Cell::new(FULL) }; }

// #98 ui_revamp rule 2 (Insert #15017 slice 1d): the stone patch in RGB (`panel::stone_rgb`) that fills the window
// round a 320 x 200 screen, and its texture (made at the first fill). None = the 1.13b black bars.
struct Stone {
    rgb: Vec<u8>,
    tex: *mut sys::SDL_Texture,
}
thread_local! { static STONE: std::cell::RefCell<Option<Stone>> = const { std::cell::RefCell::new(None) }; }

/// Turns the stone frame on (the mod is on and the patch loaded) for the rest of the run.
pub fn set_stone(rgb: Vec<u8>) {
    if rgb.len() == 3 * (ja1front::panel::STONE_W * ja1front::panel::STONE_H) as usize {
        STONE.with(|c| *c.borrow_mut() = Some(Stone { rgb, tex: std::ptr::null_mut() }));
        ja1front::elog!("stone frame on");
    }
}

fn stone_on() -> bool {
    STONE.with(|c| c.borrow().is_some())
}

// Insert #15518: the card frame round a retail screen window (RGB, (SW + 6) x (SH + 6), `panel::card_frame_rgb`) and
// its texture; the UI scale pick of the run; true while a film or an end show (SAB scene) draws (today's fill).
struct ScreenCard {
    rgb: Vec<u8>,
    tex: *mut sys::SDL_Texture,
}
thread_local! {
    static CARD: std::cell::RefCell<Option<ScreenCard>> = const { std::cell::RefCell::new(None) };
    static UI_PICK: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
    static FILM: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Insert #15518 rule 2: the card frame art round the retail screens (with `set_stone`).
pub fn set_screen_card(rgb: Vec<u8>) {
    if rgb.len() == 3 * ((SW + 6) * (SH + 6)) as usize {
        CARD.with(|c| *c.borrow_mut() = Some(ScreenCard { rgb, tex: std::ptr::null_mut() }));
        UI_PICK.with(|c| c.set(ja1front::uirevamp::picked_scale()));
        ja1front::elog!("screen window on");
    }
}

/// Insert #15518 rule 1: films and the end shows keep today's fill (the integer scale on stone) while `on`.
pub fn set_film(on: bool) {
    FILM.with(|c| c.set(on));
}

/// Insert #15518 rule 2: the retail screen window rect in a `w` x `h` window (None: no card frame, a film, the wide
/// canvas, the map desk, or no room; then the old fill).
fn screen_window_rect(w: u32, h: u32, sw: u32, sh: u32) -> Option<(i32, i32, u32, u32)> {
    if (sw, sh) != (SW, SH) || FILM.with(|c| c.get()) || WIDE.with(|c| c.get()).is_some()
        || DESK.with(|c| c.get()).is_some() || CARD.with(|c| c.borrow().is_none()) {
        return None;
    }
    ja1front::uirevamp::screen_window_rect(w, h, sw, sh, UI_PICK.with(|c| c.get()))
}

/// Insert #15518 rule 3: true when window pixel (x, y) of a `w` x `h` window is outside the retail screen window.
fn outside_screen_window(w: u32, h: u32, x: i32, y: i32) -> bool {
    screen_window_rect(w, h, SW, SH).is_some_and(|r| ja1front::uirevamp::outside_screen_window(r, x, y))
}

/// Draws the card frame round the screen window `(fx, fy, fw, fh)` at scale `s`.
unsafe fn draw_screen_card(r: *mut sys::SDL_Renderer, (fx, fy, fw, fh): (i32, i32, u32, u32), s: i32) {
    CARD.with(|c| {
        let mut c = c.borrow_mut();
        let Some(cd) = c.as_mut() else { return };
        let (cw, ch) = (SW as i32 + 6, SH as i32 + 6);
        if cd.tex.is_null() {
            cd.tex = sys::SDL_CreateTexture(r, sys::SDL_PixelFormatEnum::SDL_PIXELFORMAT_RGB24 as u32,
                                            sys::SDL_TextureAccess::SDL_TEXTUREACCESS_STATIC as i32, cw, ch);
            if cd.tex.is_null() {
                return;
            }
            sys::SDL_UpdateTexture(cd.tex, std::ptr::null(), cd.rgb.as_ptr() as *const std::ffi::c_void, 3 * cw);
        }
        let e = 3 * s.max(1);
        let dst = sys::SDL_Rect { x: fx - e, y: fy - e, w: fw as i32 + 2 * e, h: fh as i32 + 2 * e };
        sys::SDL_RenderCopy(r, cd.tex, std::ptr::null(), &dst);
    });
}

/// The window round the picture place `rect` (`fx, fy, fw, fh`, scale `s`): black, then (stone frame on) the stone
/// patch tiled at scale `s` from the picture's top-left corner, every second tile mirrored as `panel::stone_at`.
unsafe fn fill_round(r: *mut sys::SDL_Renderer, w: i32, h: i32, (fx, fy, fw, fh): (i32, i32, u32, u32), s: i32) {
    sys::SDL_RenderClear(r);
    if (fx, fy, fw as i32, fh as i32) == (0, 0, w, h) {
        return;
    }
    STONE.with(|c| {
        let mut c = c.borrow_mut();
        let Some(st) = c.as_mut() else { return };
        let (pw, ph) = (ja1front::panel::STONE_W, ja1front::panel::STONE_H);
        if st.tex.is_null() {
            st.tex = sys::SDL_CreateTexture(r, sys::SDL_PixelFormatEnum::SDL_PIXELFORMAT_RGB24 as u32,
                                            sys::SDL_TextureAccess::SDL_TEXTUREACCESS_STATIC as i32, pw, ph);
            if st.tex.is_null() {
                return;
            }
            sys::SDL_UpdateTexture(st.tex, std::ptr::null(), st.rgb.as_ptr() as *const std::ffi::c_void, 3 * pw);
        }
        let (tw, th) = (pw * s.max(1), ph * s.max(1));
        let (kx0, ky0) = (-(fx + tw - 1) / tw, -(fy + th - 1) / th);
        for ky in ky0..=(h - fy) / th {
            for kx in kx0..=(w - fx) / tw {
                let dst = sys::SDL_Rect { x: fx + kx * tw, y: fy + ky * th, w: tw, h: th };
                let mut flip = 0u32;
                if kx.rem_euclid(2) == 1 {
                    flip |= sys::SDL_RendererFlip::SDL_FLIP_HORIZONTAL as u32;
                }
                if ky.rem_euclid(2) == 1 {
                    flip |= sys::SDL_RendererFlip::SDL_FLIP_VERTICAL as u32;
                }
                sys::SDL_RenderCopyEx(r, st.tex, std::ptr::null(), &dst, 0.0, std::ptr::null(),
                                      std::mem::transmute::<u32, sys::SDL_RendererFlip>(flip));
            }
        }
    });
    if screen_window_rect(w as u32, h as u32, SW, SH) == Some((fx, fy, fw, fh)) {
        draw_screen_card(r, (fx, fy, fw, fh), s);
    }
}

// #98 ui_revamp (Insert #15017 slice 1a): the wide canvas that the last picture showed, None = the 320 x 200 frame.
thread_local! { static WIDE: std::cell::Cell<Option<ja1front::uirevamp::Wide>> = const { std::cell::Cell::new(None) }; }

/// Plan D part 1 (#98 Insert #15658): forget the shown canvas now (before the next picture shows), so the mouse maps
/// to the floating window of a retail screen that opens over the tactical screen (its first picture comes later).
pub fn clear_wide() {
    WIDE.with(|c| c.set(None));
}

// #103 map desk (Insert #15075): the scale of the desk that the last picture showed (None = no desk).
// The scale and the canvas (game pixels) round the desk.
thread_local! { static DESK: std::cell::Cell<Option<(u32, (i32, i32))>> = const { std::cell::Cell::new(None) }; }

/// The desk's top-left window pixel at scale `s` on canvas `cv` (the canvas centred in window `win`, the desk
/// centred on the canvas as `mapdesk::on_ground` puts it).
fn desk_origin(win: (u32, u32), (s, cv): (u32, (i32, i32))) -> (i32, i32) {
    let (dw, dh) = ja1front::mapdesk::SCREEN;
    let si = s as i32;
    ((win.0 as i32 - cv.0 * si) / 2 + (cv.0.max(dw) - dw) / 2 * si, (win.1 as i32 - cv.1 * si) / 2 + (cv.1.max(dh) - dh) / 2 * si)
}

/// The scale of the desk that the last picture showed (None: the last picture was not the desk).
pub fn desk_scale() -> Option<u32> {
    DESK.with(|c| c.get()).map(|d| d.0)
}

/// The desk pixel under window pixel (x, y) when the last picture was the desk (None: no desk, or outside it).
pub fn desk_at(win: (u32, u32), x: i32, y: i32) -> Option<(i32, i32)> {
    let ds = DESK.with(|c| c.get())?;
    let (ox, oy) = desk_origin(win, ds);
    let (dw, dh) = ja1front::mapdesk::SCREEN;
    let (cx, cy) = ((x - ox).div_euclid(ds.0 as i32), (y - oy).div_euclid(ds.0 as i32));
    ((0..dw).contains(&cx) && (0..dh).contains(&cy)).then_some((cx, cy))
}

/// The wide canvas of the last picture (None = the 320 x 200 frame).
pub fn wide() -> Option<ja1front::uirevamp::Wide> {
    WIDE.with(|c| c.get())
}

/// #98 ui_revamp: window pixel (x, y) of a window of size `win` -> canvas pixel of the wide canvas (None: no wide
/// canvas, or the pixel lies outside it).
pub fn canvas_of(win: (u32, u32), x: i32, y: i32) -> Option<(i32, i32)> {
    let wd = wide()?;
    let (ox, oy) = wd.origin(win);
    let s = wd.s as i32;
    let (cx, cy) = ((x - ox).div_euclid(s), (y - oy).div_euclid(s));
    ((0..wd.l.w).contains(&cx) && (0..wd.l.h).contains(&cy)).then_some((cx, cy))
}

/// #98 ui_revamp rule 7: the canvas pixel of window pixel (x, y) when it lies on the map (the sector part, not the
/// band, the stone, the strip, the slots or the hand box).
pub fn wide_map_at(win: (u32, u32), x: i32, y: i32) -> Option<(i32, i32)> {
    let wd = wide()?;
    let c = canvas_of(win, x, y)?;
    matches!(wd.hit_at(win, x, y), ja1front::uirevamp::Hit::Map { .. }).then_some(c)
}

/// The tactical screen's source of the wide canvas: the canvas, the shown view with its band, the stone patch, and
/// the canvas RGB of the last 320 x 200 frame that `wide_blit` got (`copy` shows it once).
struct WideSrc {
    wide: ja1front::uirevamp::Wide,
    view: Vec<u8>,
    stone: Vec<u8>,
    /// The canvas RGB (one layer), or with a map zoom apart from the UI scale (Insert #15468 part 2) the map layer RGB
    /// and the UI layer RGBA (alpha 0 where the map shows).
    rgb: Option<(Vec<u8>, Option<Vec<u8>>)>,
    /// #107 event_log: the log window pixels at their canvas rect, pasted after `compose` (Insert #15261).
    log: Option<((i32, i32, i32, i32), Vec<u8>)>,
    /// Insert #15263 part 2b: the mod cards (mark card, ...) at their canvas rects, pasted after the log window.
    /// The last tuple field: index 0 is clear (an overlay over the map, e.g. the F10 control panel text, Insert #15513
    /// part 3); false = an opaque card.
    cards: Vec<(Option<ja1front::uirevamp::SurfaceId>, (i32, i32, i32, i32), Vec<u8>, CardMode)>,
    /// Plan D part 2 (B3, Insert #15647): a shade table over the whole canvas (map, surfaces, band) and the number of
    /// cards under it (the cards added later, e.g. the control panel text, stay bright). None = no shade.
    shade: Option<([u8; 256], usize)>,
}
/// How a card's pixels go on the canvas.
#[derive(Clone, Copy)]
enum CardMode {
    /// Every pixel of the card.
    Opaque,
    /// Pixel index 0 is clear (the canvas under it shows).
    Clear,
    /// Plan D part 2: pixel index 0 darkens the canvas pixel under it with the table (the message box).
    Dark([u8; 256]),
}

thread_local! { static WIDE_SRC: std::cell::RefCell<Option<WideSrc>> = const { std::cell::RefCell::new(None) }; }

// Insert #15732 B20: the last 320 x 200 picture in the texture was a tactical picture (`Show::Canvas`).
thread_local! { static CANVAS_PIC: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
// The frames in a row that showed the old view (the `old view` lines log on change).
thread_local! { static OLD_VIEW_FRAMES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }; }

/// Insert #15732 B20: the texture now holds a tactical picture (`on`) or a retail screen's picture.
pub fn set_canvas_pic(on: bool) {
    CANVAS_PIC.with(|c| c.set(on));
}

thread_local! {
    /// Insert #15513 part 2 (fault a): the held item picture (`pointer::HELD_W` x `HELD_H`, 0 = clear) that the wide
    /// canvas draws at the pointer's canvas pixel (None: no held item, or it is gone in a hold).
    static WIDE_HELD: std::cell::RefCell<Option<Vec<u8>>> = const { std::cell::RefCell::new(None) };
}

/// Insert #15513 part 2: the held item picture for the wide canvas (see `WIDE_HELD`). The tactical frame then leaves
/// it out of the 320 x 200 frame, where its place is the 1.13b mouse pixel (none on the far map, cut apart over the
/// slot row).
pub fn set_wide_held(px: Option<Vec<u8>>) {
    WIDE_HELD.with(|c| *c.borrow_mut() = px);
}

/// The canvas rect of the held item picture on canvas `wd` now (pointer canvas pixel - the 1.13b hot spot), with its
/// pixels; None: no held item picture or no window.
fn wide_held_at(wd: &ja1front::uirevamp::Wide) -> Option<((i32, i32, i32, i32), Vec<u8>)> {
    let px = WIDE_HELD.with(|c| c.borrow().clone())?;
    let (_, win, _, _) = SHOWN.with(|s| s.get())?;
    let (mut x, mut y, mut w, mut h) = (0, 0, 0, 0);
    unsafe {
        sys::SDL_GetWindowSize(win, &mut w, &mut h);
        get_mouse_state(&mut x, &mut y);
    }
    let (ox, oy) = wd.origin((w as u32, h as u32));
    let s = wd.s as i32;
    Some((ja1front::pointer::held_rect((x - ox).div_euclid(s), (y - oy).div_euclid(s)), px))
}

/// #98 ui_revamp: the tactical screen sets the canvas and its shown view at each frame (None: the 320 x 200 frame,
/// e.g. another screen or the mod off). Each 320 x 200 frame after it (also of the popups and holds inside the
/// tactical screen) shows on this canvas until the next call.
pub fn set_wide_src(src: Option<(ja1front::uirevamp::Wide, Vec<u8>, Vec<u8>)>) {
    WIDE_SRC.with(|c| *c.borrow_mut() = src.map(|(wide, view, stone)| WideSrc { wide, view, stone, rgb: None, log: None, cards: Vec::new(), shade: None }));
}

/// Plan D part 3 (#98 Insert #15658): the shown view of the wide source as a 320 x 200 window at frame pixel `org`
/// (window pixel (x, y) = frame pixel org + (x, y) = shown view pixel org + (x + dx, y + dy), `Wide::frame_in_view`;
/// 0 outside the view). None = no wide source. A frame pixel may lie outside 320 x 200: the wide view shows more than
/// the old 1.13b view.
/// A map picture that 1.13b draws over its view (the door films) draws on this window and goes back with
/// `set_wide_view_window`, so it shows on the wide map at the map zoom without the old view patch.
pub fn wide_view_window(org: (i32, i32)) -> Option<Vec<u8>> {
    WIDE_SRC.with(|c| {
        let b = c.borrow();
        let src = b.as_ref()?;
        let (pw, ph) = (16 * src.wide.sv.2, 14 * src.wide.sv.3);
        let (dx, dy) = src.wide.frame_in_view();
        let (dx, dy) = (dx + org.0, dy + org.1);
        let mut out = vec![0u8; 320 * 200];
        for y in 0..200 {
            for x in 0..320 {
                let (vx, vy) = (x + dx, y + dy);
                if (0..pw).contains(&vx) && (0..ph).contains(&vy) {
                    out[(y * 320 + x) as usize] = src.view.get((vy * pw + vx) as usize).copied().unwrap_or(0);
                }
            }
        }
        Some(out)
    })
}

/// Plan D part 3 (B14): the wide source's canvas terms and its whole shown view picture (16 sv.2 x 14 sv.3 pixels).
pub fn wide_view_pic() -> Option<(ja1front::uirevamp::Wide, Vec<u8>)> {
    WIDE_SRC.with(|c| c.borrow().as_ref().map(|src| (src.wide, src.view.clone())))
}

/// Plan D part 3 (B14): `px` (as `wide_view_pic`) becomes the shown view picture of the wide source.
pub fn set_wide_view_pic(px: &[u8]) {
    WIDE_SRC.with(|c| {
        if let Some(src) = c.borrow_mut().as_mut() {
            if src.view.len() == px.len() {
                src.view.copy_from_slice(px);
            }
        }
    });
}

/// Plan D part 3 (view slide): the wide source shows `view` (window_view of `wide`) at the canvas terms `wide` (a
/// moved shown view); the cards, the shade and the stone stay.
pub fn move_wide_view(wide: ja1front::uirevamp::Wide, view: Vec<u8>) {
    WIDE_SRC.with(|c| {
        if let Some(src) = c.borrow_mut().as_mut() {
            src.wide = wide;
            src.view = view;
        }
    });
}

/// Plan D part 3: window `px` at frame pixel `org` (see `wide_view_window`) goes back into the shown view of the wide
/// source (the pixels that lie in the view).
pub fn set_wide_view_window(org: (i32, i32), px: &[u8]) {
    WIDE_SRC.with(|c| {
        let mut b = c.borrow_mut();
        let Some(src) = b.as_mut() else { return };
        let (pw, ph) = (16 * src.wide.sv.2, 14 * src.wide.sv.3);
        let (dx, dy) = src.wide.frame_in_view();
        let (dx, dy) = (dx + org.0, dy + org.1);
        for y in 0..200 {
            for x in 0..320 {
                let (vx, vy) = (x + dx, y + dy);
                if (0..pw).contains(&vx) && (0..ph).contains(&vy) && px.len() >= 320 * 200 {
                    if let Some(v) = src.view.get_mut((vy * pw + vx) as usize) {
                        *v = px[(y * 320 + x) as usize];
                    }
                }
            }
        }
    });
}

/// Plan D part 2 (B3, Insert #15647 "OPT dim shade in the top left"): shade table `t` over the whole canvas of the
/// wide source (map, surfaces, band) until the next `set_wide_src`; the cards added after this call stay bright.
pub fn set_wide_shade(t: [u8; 256]) {
    WIDE_SRC.with(|c| {
        if let Some(src) = c.borrow_mut().as_mut() {
            src.shade = Some((t, src.cards.len()));
            ja1front::elog!("wide shade on, {} card(s) under it", src.cards.len());
        }
    });
}

/// #107 event_log (Insert #15261): the log window pixels (rect, rows of rect.2) that each canvas of the wide source
/// shows over `compose` (None: no window). Set after `set_wide_src`.
pub fn set_wide_log(log: Option<((i32, i32, i32, i32), Vec<u8>)>) {
    WIDE_SRC.with(|c| {
        if let Some(src) = c.borrow_mut().as_mut() {
            src.log = log;
        }
    });
}

/// Insert #15263 part 2b: a mod card (pixels `px`, rows of rect.2) on the canvas of the wide source at canvas rect
/// `r`, a card surface `id` of the router (a hole in the map). Set after `set_wide_src`.
/// `id` None: pixels only, a map overlay (input goes on to the map under it).
pub fn add_wide_card(id: Option<ja1front::uirevamp::SurfaceId>, r: (i32, i32, i32, i32), px: Vec<u8>) {
    add_wide_surface(id, ja1front::uirevamp::SurfaceKind::Card, r, px);
}

/// Insert #15263 part 2c: as `add_wide_card`, a surface of kind `kind` (a tab of the tab bar is a `Bar`).
pub fn add_wide_surface(id: Option<ja1front::uirevamp::SurfaceId>, kind: ja1front::uirevamp::SurfaceKind,
                        r: (i32, i32, i32, i32), px: Vec<u8>) {
    add_surface_px(id, kind, r, px, CardMode::Opaque);
}

/// Insert #15513 part 3: as `add_wide_card`, but pixel index 0 of `px` is clear (the canvas under it shows): a
/// popup drawn straight over the 1.13b map view (the F10 control panel text) on its card rect.
pub fn add_wide_clear_card(id: Option<ja1front::uirevamp::SurfaceId>, r: (i32, i32, i32, i32), px: Vec<u8>) {
    add_surface_px(id, ja1front::uirevamp::SurfaceKind::Card, r, px, CardMode::Clear);
}

/// Plan D part 2 (#98 Insert #15658): the card and surface `id` leave the canvas of the wide source (a modal loop
/// ended; the next tactical frame sets a new source anyway). Returns whether it was there.
pub fn remove_wide_card(id: ja1front::uirevamp::SurfaceId) -> bool {
    WIDE_SRC.with(|c| {
        let mut b = c.borrow_mut();
        let Some(src) = b.as_mut() else { return false };
        for o in src.wide.l.surfaces.iter_mut() {
            if o.is_some_and(|s| s.id == id) {
                *o = None;
            }
        }
        let n = src.cards.len();
        src.cards.retain(|c| c.0 != Some(id));
        src.cards.len() != n
    })
}

/// Plan D part 2 (#98 Insert #15658): as `add_wide_card`, but pixel index 0 of `px` darkens the canvas pixel under it
/// with table `t` (the tactical message box: the box darkens the screen under it, msgbox.rs `draw`).
pub fn add_wide_dark_card(id: Option<ja1front::uirevamp::SurfaceId>, r: (i32, i32, i32, i32), px: Vec<u8>, t: [u8; 256]) {
    add_surface_px(id, ja1front::uirevamp::SurfaceKind::Card, r, px, CardMode::Dark(t));
}

fn add_surface_px(id: Option<ja1front::uirevamp::SurfaceId>, kind: ja1front::uirevamp::SurfaceKind,
                  r: (i32, i32, i32, i32), px: Vec<u8>, clear: CardMode) {
    WIDE_SRC.with(|c| {
        if let Some(src) = c.borrow_mut().as_mut() {
            if let Some(id) = id {
                src.wide.l.add_surface(ja1front::uirevamp::Surface { id, kind, rect: r });
                src.cards.retain(|c| c.0 != Some(id));
            }
            src.cards.push((id, r, px, clear));
        }
    });
}

/// Insert #15513 part 2 (measure): with `JA1_HOVER_LOG` set, one stderr line per shown canvas frame whose hover
/// state changed: `hover WX,WY hit HIT ptr ON SHAPE cards ID@x,y,w,h ...` (pointer window pixel, its `Hit`, the arrow
/// on / off and its shape index, every card / surface
/// and map overlay on the canvas; overlay id `-`).
fn hover_log(wd: &ja1front::uirevamp::Wide, win: (u32, u32)) {
    thread_local! { static LAST: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) }; }
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*ON.get_or_init(|| std::env::var_os("JA1_HOVER_LOG").is_some()) {
        return;
    }
    let (mut x, mut y) = (0, 0);
    unsafe { get_mouse_state(&mut x, &mut y) };
    let mut cards: Vec<String> = wd.l.surfaces.iter().flatten()
        .map(|s| format!("{:?}@{},{},{},{}", s.id, s.rect.0, s.rect.1, s.rect.2, s.rect.3)).collect();
    WIDE_SRC.with(|c| {
        if let Some(src) = c.borrow().as_ref() {
            for (id, r, _, _) in &src.cards {
                if id.is_none() {
                    cards.push(format!("-@{},{},{},{}", r.0, r.1, r.2, r.3));
                }
            }
        }
    });
    if let Some((r, _)) = wide_held_at(wd) {
        cards.push(format!("held@{},{},{},{}", r.0, r.1, r.2, r.3));
    }
    let (shape, on) = (PTR_SHAPE.with(|c| c.get()), PTR_ON.with(|c| c.get()));
    let line = format!("hover {},{} hit {:?} ptr {} {} cards {}", x, y, wd.hit_at(win, x, y), on as u8, shape, cards.join(" "));
    if LAST.with(|l| l.replace(line.clone())) != line {
        ja1front::elog!("{}", line);
    }
}

/// Insert #15263 part 2b: the canvas layout of the wide source (None: no canvas, the 320 x 200 frame shows).
pub fn wide_src_layout() -> Option<ja1front::uirevamp::Layout> {
    WIDE_SRC.with(|c| c.borrow().as_ref().map(|s| s.wide.l))
}

fn src_canvas(src: &WideSrc, idx: &[u8]) -> Vec<u8> {
    let mut cv = ja1front::uirevamp::window_canvas(&src.wide, idx, &src.view, &src.stone);
    if let Some((r, px)) = &src.log {
        ja1front::uirevamp::paste(&mut cv, src.wide.l.w, *r, px);
    }
    for (k, (_, r, px, mode)) in src.cards.iter().enumerate() {
        if src.shade.is_some_and(|(_, n)| n == k) {
            shade(&mut cv, src.shade);
        }
        match mode {
            CardMode::Clear => ja1front::uirevamp::paste_clear(&mut cv, None, src.wide.l.w, *r, px),
            CardMode::Opaque => ja1front::uirevamp::paste(&mut cv, src.wide.l.w, *r, px),
            CardMode::Dark(t) => ja1front::uirevamp::paste_dark(&mut cv, src.wide.l.w, *r, px, t),
        }
    }
    if src.shade.is_some_and(|(_, n)| n >= src.cards.len()) {
        shade(&mut cv, src.shade);
    }
    if let Some((r, px)) = wide_held_at(&src.wide) {
        ja1front::uirevamp::paste_clear(&mut cv, None, src.wide.l.w, r, &px);
    }
    cv
}

/// Plan D part 2 (B3): the shade table over canvas pixels `px` (None: no shade).
fn shade(px: &mut [u8], sh: Option<([u8; 256], usize)>) {
    if let Some((t, _)) = sh {
        for v in px.iter_mut() {
            *v = t[*v as usize];
        }
    }
}

/// Insert #15468 part 2: the map layer at z and the UI layer at s (with its mask) of 320 x 200 frame `idx`, with the
/// log window, the cards, the shade (B3: map and UI under the cards that came after it) and the held item.
fn src_layers(src: &WideSrc, idx: &[u8]) -> (Vec<u8>, Vec<u8>, Vec<bool>) {
    let (mut map, mut ui, mut mask) = ja1front::uirevamp::window_layers(&src.wide, idx, &src.view, &src.stone);
    let win = SHOWN.with(|s| s.get()).map(|(_, win, _, _)| {
        let (mut w, mut h) = (0, 0);
        unsafe { sys::SDL_GetWindowSize(win, &mut w, &mut h) };
        (w.max(0) as u32, h.max(0) as u32)
    });
    let w = src.wide.l.w;
    if let Some((r, px)) = &src.log {
        ja1front::uirevamp::paste_masked(&mut ui, &mut mask, w, *r, px);
    }
    for (k, (_, r, px, mode)) in src.cards.iter().enumerate() {
        if src.shade.is_some_and(|(_, n)| n == k) {
            shade(&mut map, src.shade);
            shade(&mut ui, src.shade);
        }
        match mode {
            CardMode::Clear => ja1front::uirevamp::paste_clear(&mut ui, Some(&mut mask), w, *r, px),
            CardMode::Opaque => ja1front::uirevamp::paste_masked(&mut ui, &mut mask, w, *r, px),
            // The UI layer gets the darkened pixel that the window shows there (a UI pixel, else the zoomed map).
            CardMode::Dark(t) => {
                if let Some(win) = win {
                    let flat = ja1front::uirevamp::flat_canvas(&src.wide, win, &map, &ui, &mask);
                    ja1front::uirevamp::paste_dark_on(&mut ui, &mut mask, &flat, w, *r, px, t);
                }
            }
        }
    }
    if src.shade.is_some_and(|(_, n)| n >= src.cards.len()) {
        shade(&mut map, src.shade);
        shade(&mut ui, src.shade);
    }
    if let Some((r, px)) = wide_held_at(&src.wide) {
        ja1front::uirevamp::paste_clear(&mut ui, Some(&mut mask), w, r, &px);
    }
    (map, ui, mask)
}

/// #107 event_log: whether window pixel (x, y) of a `w` x `h` window lies over the log window, or (Insert #15263
/// part 2a) over any hole surface of the router (canvas `Hit::Log` / `Hit::Surface` with ui_revamp), else the base
/// hole of `eventlog::in_hole`.
pub fn over_log(w: u32, h: u32, x: i32, y: i32) -> bool {
    if let Some(wd) = WIDE.with(|c| c.get()) {
        let (ox, oy) = wd.origin((w, h));
        let s = wd.s as i32;
        let (cx, cy) = ((x - ox).div_euclid(s), (y - oy).div_euclid(s));
        return matches!(ja1front::uirevamp::hit(&wd.l, wd.sv, cx, cy), ja1front::uirevamp::Hit::Log | ja1front::uirevamp::Hit::Surface(_));
    }
    let (px, py) = pixel_of(w, h, x, y);
    ja1front::eventlog::in_hole(px, py)
}

/// Insert #15332 part 5: a press at window pixel (x, y) over the log window's scroll bar column (its right 7 px):
/// (y inside the window, window height); None = not on the bar.
pub fn log_bar_at(w: u32, h: u32, x: i32, y: i32) -> Option<(i32, i32)> {
    log_point(w, h, x, y).and_then(|(dx, dy, rw, rh)| (dx >= rw - 7).then_some((dy, rh)))
}

/// A window pixel (x, y) over the log window: (dx, dy) inside it and its (w, h); None = not over it.
pub fn log_point(w: u32, h: u32, x: i32, y: i32) -> Option<(i32, i32, i32, i32)> {
    let ((px, py), (rx, ry, rw, rh)) = if let Some(wd) = WIDE.with(|c| c.get()) {
        let (ox, oy) = wd.origin((w, h));
        let s = wd.s as i32;
        let c = ((x - ox).div_euclid(s), (y - oy).div_euclid(s));
        if ja1front::uirevamp::hit(&wd.l, wd.sv, c.0, c.1) != ja1front::uirevamp::Hit::Log {
            return None;
        }
        (c, ja1front::uirevamp::log_rect(&wd.l))
    } else {
        (pixel_of(w, h, x, y), ja1front::eventlog::hole()?)
    };
    ((rx..rx + rw).contains(&px) && (ry..ry + rh).contains(&py)).then_some((px - rx, py - ry, rw, rh))
}

/// Insert #15263 part 2c: the hole surface (`uirevamp::surface_at`) under window pixel (x, y) of a `w` x `h` window on
/// the shown canvas (None: no canvas or no hole there).
pub fn hole_at(w: u32, h: u32, x: i32, y: i32) -> Option<ja1front::uirevamp::SurfaceId> {
    let wd = WIDE.with(|c| c.get())?;
    let (ox, oy) = wd.origin((w, h));
    let s = wd.s as i32;
    ja1front::uirevamp::surface_at(&wd.l, (x - ox).div_euclid(s), (y - oy).div_euclid(s)).map(|s| s.id)
}

/// Insert #15263 part 2c (a): the minimap tile under window pixel (x, y) of a `w` x `h` window (None: no canvas, or
/// not on the minimap's map part).
pub fn mini_tile_at(w: u32, h: u32, x: i32, y: i32) -> Option<(i32, i32)> {
    let wd = WIDE.with(|c| c.get())?;
    if !wd.l.map_open {
        return None;
    }
    let (ox, oy) = wd.origin((w, h));
    let s = wd.s as i32;
    ja1front::uirevamp::mini_tile(&wd.l, (x - ox).div_euclid(s), (y - oy).div_euclid(s))
}

/// The canvas RGB of a 320 x 200 frame `idx` with palette `pal` (8-bit), when a wide source is set.
pub fn wide_blit(idx: &[u8], pal: &[u8; 768]) {
    WIDE_SRC.with(|c| {
        if let Some(src) = c.borrow_mut().as_mut() {
            let rgb_of = |cv: &[u8]| {
                let mut rgb = Vec::with_capacity(cv.len() * 3);
                for &v in cv {
                    rgb.extend_from_slice(&pal[3 * v as usize..3 * v as usize + 3]);
                }
                rgb
            };
            if src.wide.zoomed() {
                // Insert #15468 part 2: the map layer at z, the UI layer at s with alpha holes over the map.
                let (map, ui, mask) = src_layers(src, idx);
                let mut rgba = Vec::with_capacity(ui.len() * 4);
                for (&v, &m) in ui.iter().zip(&mask) {
                    rgba.extend_from_slice(&pal[3 * v as usize..3 * v as usize + 3]);
                    rgba.push(if m { 255 } else { 0 });
                }
                src.rgb = Some((rgb_of(&map), Some(rgba)));
            } else {
                src.rgb = Some((rgb_of(&src_canvas(src, idx)), None));
            }
        }
    });
}

/// #103 guard window (Insert #15093 rule 2): the canvas RGB of 320 x 200 frame `idx` (palette `pal`) on the wide source
/// that the tactical screen set last, and its canvas (None: no wide source). The source stays as it is. With a map
/// zoom apart from the UI scale (Insert #15468) the canvas shows the zoomed map of window `win` under the UI parts.
pub fn wide_canvas_rgb(idx: &[u8], pal: &[u8; 768], win: (u32, u32)) -> Option<(ja1front::uirevamp::Wide, Vec<u8>)> {
    WIDE_SRC.with(|c| {
        c.borrow().as_ref().map(|src| {
            let cv = if src.wide.zoomed() {
                let (map, ui, mask) = src_layers(src, idx);
                ja1front::uirevamp::flat_canvas(&src.wide, win, &map, &ui, &mask)
            } else {
                src_canvas(src, idx)
            };
            (src.wide, cv.iter().flat_map(|&v| pal[3 * v as usize..3 * v as usize + 3].to_vec()).collect())
        })
    })
}

/// The mouse limit of the original, 0x682AC. It stays until the next call, as in the mouse driver.
pub fn set_limit(l: Limit) {
    LIMIT.with(|c| c.set(l));
}

pub struct Frame {
    cv: Canvas<Window>,
    shape: (u32, u32),
    /// The last window size that `present` looked at. A size is corrected once: no repeat if the desktop refuses.
    seen: (u32, u32),
    /// The last picture (a render target of the picture size), or null if the renderer has none. Some wait loops
    /// draw only on a change: the event watch below shows this picture again after a resize.
    last: *mut sys::SDL_Texture,
    /// #98 ui_revamp: the canvas texture and its size (null = none yet).
    wide_tex: (*mut sys::SDL_Texture, (u32, u32)),
    /// Insert #15468 part 2: the UI layer texture (RGBA) over a zoomed map.
    ui_tex: (*mut sys::SDL_Texture, (u32, u32)),
}

impl std::ops::Deref for Frame {
    type Target = Canvas<Window>;
    fn deref(&self) -> &Canvas<Window> {
        &self.cv
    }
}

impl std::ops::DerefMut for Frame {
    fn deref_mut(&mut self) -> &mut Canvas<Window> {
        &mut self.cv
    }
}

/// Shows the last picture in the frame rectangle, black around it. The caller presents.
unsafe fn show_last(r: *mut sys::SDL_Renderer, win: *mut sys::SDL_Window, last: *mut sys::SDL_Texture, shape: (u32, u32)) {
    let (mut w, mut h) = (0, 0);
    sys::SDL_GetWindowSize(win, &mut w, &mut h);
    let (fx, fy, fw, fh) = frame_rect(w as u32, h as u32, shape.0, shape.1);
    if (fw, fh) != (w as u32, h as u32) {
        fill_round(r, w, h, (fx, fy, fw, fh), (fw / shape.0.max(1)) as i32);
    }
    let dst = sys::SDL_Rect { x: fx, y: fy, w: fw.max(1) as i32, h: fh.max(1) as i32 };
    sys::SDL_RenderCopy(r, last, std::ptr::null(), &dst);
    if look().scanlines {
        let rows = scanline_rects(fx, fy, fw, fh, shape.1);
        if !rows.is_empty() {
            sys::SDL_SetRenderDrawBlendMode(r, sys::SDL_BlendMode::SDL_BLENDMODE_BLEND);
            sys::SDL_SetRenderDrawColor(r, 0, 0, 0, 96);
            sys::SDL_RenderFillRects(r, rows.as_ptr(), rows.len() as i32);
            sys::SDL_SetRenderDrawBlendMode(r, sys::SDL_BlendMode::SDL_BLENDMODE_NONE);
            sys::SDL_SetRenderDrawColor(r, 0, 0, 0, 255);
        }
    }
    draw_pointer(r, win);
}

/// The window options of ja1.cfg (config.rs; port options, not in the original), read once from the environment.
pub struct Look {
    /// Window size in picture pixels per game pixel (JA1_WINDOW_SCALE, 1..8, default 4).
    pub scale: u32,
    /// JA1_FULLSCREEN=1: the desktop's full screen.
    pub fullscreen: bool,
    /// JA1_PIXELS=smooth: linear scaling (default sharp, nearest).
    pub smooth: bool,
    /// JA1_SCANLINES=1: a dark band over the lower half of each game pixel row.
    pub scanlines: bool,
    /// JA1_POINTER_SPEED: a factor on the DOS mouse speed (0.25..4, default 1).
    pub pointer: f32,
}

pub fn look() -> &'static Look {
    static L: std::sync::OnceLock<Look> = std::sync::OnceLock::new();
    L.get_or_init(|| {
        use ja1front::config::{self as cfg, read as r};
        let var = |k: &str| std::env::var(k).ok();
        Look {
            scale: r::window_size(var("JA1_WINDOW_SCALE").as_deref()),
            fullscreen: cfg::on(cfg::FULLSCREEN),
            smooth: cfg::on(cfg::SOFT_PIXELS),
            scanlines: cfg::on(cfg::SCANLINES),
            pointer: r::pointer_speed(var("JA1_POINTER_SPEED").as_deref()),
        }
    })
}

/// The scanline bands of a picture `rows` game pixels high in the frame (fx, fy, fw, fh): the lower half of each
/// row. None when a row is less than 2 window pixels high (the bands would hide the picture).
pub fn scanline_rects(fx: i32, fy: i32, fw: u32, fh: u32, rows: u32) -> Vec<sys::SDL_Rect> {
    if rows == 0 || fh < 2 * rows {
        return vec![];
    }
    (0..rows as i64).filter_map(|y| {
        let top = fy as i64 + (2 * y + 1) * fh as i64 / (2 * rows as i64);
        let bottom = fy as i64 + (y + 1) * fh as i64 / rows as i64;
        (bottom > top).then(|| sys::SDL_Rect { x: fx, y: top as i32, w: fw as i32, h: (bottom - top) as i32 })
    }).collect()
}

/// The DOS mouse mode of #64 (captured mouse, half a game pixel per count, the pointer drawn into the picture) is the
/// game window's default; JA1_MOUSE=desktop gives the desktop pointer (the window tests, which move it with XTEST).
pub fn dos_mode() -> bool {
    // #98 ui_revamp rule 8: the mod uses the absolute mouse (no DOS mickey pin).
    (ja1front::config::on(ja1front::config::MOUSE) && !ja1front::uirevamp::on()) || DOS_TEST.load(std::sync::atomic::Ordering::Relaxed)
}

/// The game window starts the DOS mouse mode (after its pointer shapes): the mouse is captured.
pub fn dos_start() {
    if !dos_mode() {
        return;
    }
    let Some((_, win, ..)) = SHOWN.with(|s| s.get()) else { return };
    unsafe {
        sys::SDL_AddEventWatch(Some(dos_watch), std::ptr::null_mut());
        dos_capture(win, true);
    }
}

/// Unit tests turn the DOS mouse mode on without the environment.
static DOS_TEST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

struct DosPtr {
    tex: *mut sys::SDL_Texture,
    /// The shape's colour indexes (0 = not drawn); the texture gets the colours of the shown palette.
    pix: Vec<u8>,
    w: i32,
    h: i32,
    hx: i32,
    hy: i32,
}

thread_local! {
    static DOS_PTRS: std::cell::RefCell<Vec<DosPtr>> = const { std::cell::RefCell::new(Vec::new()) };
    /// The shape index and the pointer on or off, as the game asks.
    static DOS_CUR: std::cell::Cell<(usize, bool)> = const { std::cell::Cell::new((0, true)) };
    /// The pointer on / off and shape index of every mouse mode (the hover log reads them).
    static PTR_ON: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
    static PTR_SHAPE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static DOS_DRAWN: std::cell::Cell<Option<dosmouse::Drawn>> = const { std::cell::Cell::new(None) };
    static DOS_CAPTURED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// A capture change that an event asked for; `Frame::present` does it, outside the event pump.
    static DOS_WANT: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    /// The palette of the shown picture, and true when the pointer textures do not have its colours yet.
    static DOS_PAL: std::cell::Cell<([u8; 768], bool)> = const { std::cell::Cell::new(([0; 768], true)) };
}

/// The palette of the picture that goes to the screen: the DOS pointer is drawn with it (MousePoll 0x678E8 draws
/// into the 8-bit picture).
pub fn dos_palette(pal: &[u8; 768]) {
    if !dos_mode() {
        return;
    }
    DOS_PAL.with(|c| {
        let (old, dirty) = c.get();
        if dirty || old != *pal {
            c.set((*pal, true));
        }
    });
}

/// True while the DOS mouse mode holds the mouse (the desktop pointer is off).
pub fn dos_captured() -> bool {
    DOS_CAPTURED.with(|c| c.get())
}

/// The pointer shapes of the DOS mouse mode (RGBA, width, height, hot spot), at game size.
/// The DOS pointer shapes: (colour indexes, w, h, hot spot x, y); `dos_palette` gives their colours.
pub fn dos_pointers(list: Vec<(Vec<u8>, u32, u32, i32, i32)>) {
    let Some((r, ..)) = SHOWN.with(|s| s.get()) else { return };
    let ptrs = list.into_iter().filter_map(|(pix, w, h, hx, hy)| unsafe {
        let t = sys::SDL_CreateTexture(r, sys::SDL_PixelFormatEnum::SDL_PIXELFORMAT_ABGR8888 as u32,
                                       sys::SDL_TextureAccess::SDL_TEXTUREACCESS_STATIC as i32, w as i32, h as i32);
        if t.is_null() {
            return None;
        }
        sys::SDL_SetTextureBlendMode(t, sys::SDL_BlendMode::SDL_BLENDMODE_BLEND);
        Some(DosPtr { tex: t, pix, w: w as i32, h: h as i32, hx, hy })
    }).collect();
    DOS_PTRS.with(|p| *p.borrow_mut() = ptrs);
    DOS_PAL.with(|c| c.set((c.get().0, true)));
}

/// The pointer textures get the colours of the shown palette after a palette change.
unsafe fn pointer_colours() {
    let (pal, dirty) = DOS_PAL.with(|c| c.get());
    if !dirty {
        return;
    }
    DOS_PAL.with(|c| c.set((pal, false)));
    DOS_PTRS.with(|p| {
        for d in p.borrow().iter() {
            let px = dosmouse::pointer_rgba(&d.pix, &pal);
            sys::SDL_UpdateTexture(d.tex, std::ptr::null(), px.as_ptr() as *const _, d.w * 4);
        }
    });
}

/// The game sets the pointer shape (`shape`) or turns it on or off (`on`); the picture shows it at once.
pub fn dos_pointer(shape: Option<usize>, on: Option<bool>) {
    if let Some(on) = on {
        PTR_ON.with(|c| c.set(on));
    }
    if let Some(k) = shape {
        PTR_SHAPE.with(|c| c.set(k));
    }
    if !dos_mode() {
        return;
    }
    DOS_CUR.with(|c| {
        let (s0, o0) = c.get();
        c.set((shape.unwrap_or(s0), on.unwrap_or(o0)));
    });
    unsafe { redraw_if_moved() };
}

/// The pointer's game pixel, shape and on/off now.
unsafe fn pointer_now(win: *mut sys::SDL_Window) -> dosmouse::Drawn {
    let (mut w, mut h, mut x, mut y) = (0, 0, 0, 0);
    sys::SDL_GetWindowSize(win, &mut w, &mut h);
    get_mouse_state(&mut x, &mut y);
    let (gx, gy) = pixel_of(w as u32, h as u32, x, y);
    let (k, on) = DOS_CUR.with(|c| c.get());
    (gx, gy, k, on && dos_captured())
}

/// MousePoll 0x678E8: the pointer is drawn into the picture at its game pixel (game size, scaled with the picture).
unsafe fn draw_pointer(r: *mut sys::SDL_Renderer, win: *mut sys::SDL_Window) {
    if !dos_mode() {
        return;
    }
    let now = pointer_now(win);
    DOS_DRAWN.with(|d| d.set(Some(now)));
    record_pointer(now);
    let (gx, gy, k, on) = now;
    if !on {
        return;
    }
    pointer_colours();
    let (mut w, mut h) = (0, 0);
    sys::SDL_GetWindowSize(win, &mut w, &mut h);
    let (fx, fy, fw, fh) = frame_rect(w as u32, h as u32, SW, SH);
    DOS_PTRS.with(|p| {
        let p = p.borrow();
        let Some(d) = p.get(k).or(p.first()) else { return };
        let sx = |v: i32| v * fw as i32 / SW as i32;
        let sy = |v: i32| v * fh as i32 / SH as i32;
        let dst = sys::SDL_Rect { x: fx + sx(gx - d.hx), y: fy + sy(gy - d.hy), w: sx(d.w).max(1), h: sy(d.h).max(1) };
        let clip = sys::SDL_Rect { x: fx, y: fy, w: fw.max(1) as i32, h: fh.max(1) as i32 };
        sys::SDL_RenderSetClipRect(r, &clip);
        sys::SDL_RenderCopy(r, d.tex, std::ptr::null(), &dst);
        sys::SDL_RenderSetClipRect(r, std::ptr::null());
    });
}

/// `JA1_FRAMES=PATH`: each change of the drawn pointer goes as one pointer line to PATH.pointer (#64 step 2), so the
/// recorded frames plus these lines give the pictures with the pointer, also for a pointer-only redraw.
fn record_pointer(now: dosmouse::Drawn) {
    use std::io::Write;
    static OUT: std::sync::Mutex<(Option<Option<std::fs::File>>, Option<dosmouse::Drawn>)> = std::sync::Mutex::new((None, None));
    let mut g = OUT.lock().unwrap_or_else(|e| e.into_inner());
    let (out, last) = &mut *g;
    let out = out.get_or_insert_with(|| {
        let path = std::env::var("JA1_FRAMES").ok()?;
        std::fs::File::create(format!("{}.pointer", path)).ok()
    });
    let Some(f) = out else { return };
    if let Some(line) = dosmouse::pointer_record(last, record_ms(), now) {
        f.write_all(line.as_bytes()).ok();
    }
}

/// The last picture again with the pointer, when the pointer's place, shape or on/off changed.
unsafe fn redraw_if_moved() {
    let Some((r, win, last, shape)) = SHOWN.with(|s| s.get()) else { return };
    if dosmouse::needs_draw(DOS_DRAWN.with(|d| d.get()), pointer_now(win)) {
        show_last(r, win, last, shape);
        sys::SDL_RenderPresent(r);
    }
}

/// The DOS mouse mode's events: the edge pin, Ctrl+F10 (release), a click (capture again), the pointer at a move.
unsafe extern "C" fn dos_watch(_: *mut std::ffi::c_void, ev: *mut sys::SDL_Event) -> i32 {
    use sys::SDL_EventType as T;
    let t = (*ev).type_;
    if t == T::SDL_KEYDOWN as u32 {
        let k = (*ev).key.keysym;
        let ctrl = k.mod_ & (sys::SDL_Keymod::KMOD_LCTRL as u16 | sys::SDL_Keymod::KMOD_RCTRL as u16) != 0;
        if dos_captured() && dosmouse::release_key(k.sym == sys::SDL_KeyCode::SDLK_F10 as i32, ctrl) {
            DOS_WANT.with(|c| c.set(Some(false)));
        }
    } else if t == T::SDL_MOUSEBUTTONDOWN as u32 && !dos_captured() {
        DOS_WANT.with(|c| c.set(Some(true)));
    } else if t == T::SDL_MOUSEMOTION as u32 && dos_captured() {
        let m = (*ev).motion;
        let win = sys::SDL_GetWindowFromID(m.windowID);
        if !win.is_null() {
            let (mut w, mut h) = (0, 0);
            sys::SDL_GetWindowSize(win, &mut w, &mut h);
            let (px, py) = dosmouse::pin(frame_rect(w as u32, h as u32, SW, SH), m.x, m.y);
            if (px, py) != (m.x, m.y) {
                sys::SDL_WarpMouseInWindow(win, px, py);
                return 1;
            }
        }
        redraw_if_moved();
    }
    1
}

/// Captures the mouse (relative mode, half a game pixel per count) or gives it back to the desktop.
unsafe fn dos_capture(win: *mut sys::SDL_Window, on: bool) {
    let (mut w, mut h) = (0, 0);
    sys::SDL_GetWindowSize(win, &mut w, &mut h);
    let (_, _, fw, _) = frame_rect(w as u32, h as u32, SW, SH);
    let scale = std::ffi::CString::new(format!("{}", dosmouse::speed_scale(fw, SW) * look().pointer)).unwrap_or_default();
    sys::SDL_SetHint(c"SDL_MOUSE_RELATIVE_SPEED_SCALE".as_ptr(), scale.as_ptr());
    if sys::SDL_SetRelativeMouseMode(if on { sys::SDL_bool::SDL_TRUE } else { sys::SDL_bool::SDL_FALSE }) == 0 {
        DOS_CAPTURED.with(|c| c.set(on));
        ja1front::elog!("dos mouse {}", if on { "captured" } else { "released" });
    }
    sys::SDL_ShowCursor((!on) as i32);
}

type Shown = (*mut sys::SDL_Renderer, *mut sys::SDL_Window, *mut sys::SDL_Texture, (u32, u32));
thread_local! { static SHOWN: std::cell::Cell<Option<Shown>> = const { std::cell::Cell::new(None) }; }

/// A resize or an uncovered window shows the last picture at once, also in a wait loop that draws only on a change.
/// Only the picture: `Frame::present` does the shape correction, outside the event pump.
unsafe extern "C" fn watch(_: *mut std::ffi::c_void, ev: *mut sys::SDL_Event) -> i32 {
    if (*ev).type_ == sys::SDL_EventType::SDL_WINDOWEVENT as u32 {
        let e = (*ev).window.event as u32;
        if e == sys::SDL_WindowEventID::SDL_WINDOWEVENT_SIZE_CHANGED as u32
            || e == sys::SDL_WindowEventID::SDL_WINDOWEVENT_EXPOSED as u32 {
            if let Some((r, win, last, shape)) = SHOWN.with(|s| s.get()) {
                show_last(r, win, last, shape);
                sys::SDL_RenderPresent(r);
            }
        }
    }
    1
}

/// The clock of the `JA1_FRAMES` record: the frames and the input lines count their ms from the same start.
pub fn record_ms() -> u32 {
    static T0: std::sync::OnceLock<ja1front::dostime::Instant> = std::sync::OnceLock::new();
    T0.get_or_init(ja1front::dostime::Instant::now).elapsed().as_millis() as u32
}

/// One input line of the `JA1_FRAMES` record (#64 step 2): ms on the frame clock, the game pixel x y (-1 = off the
/// picture), the buttons after the event (1 left, 2 right, 4 middle), the relative move dx dy of the event.
pub fn input_line(ms: u32, (x, y): (i32, i32), buttons: u32, (dx, dy): (i32, i32)) -> String {
    format!("{} {} {} {} {} {}\n", ms, x, y, buttons, dx, dy)
}

/// The SDL button state bits as the input line writes them: 1 left, 2 right, 4 middle.
pub fn input_buttons(sdl_state: u32) -> u32 {
    (sdl_state & 1) | ((sdl_state >> 1) & 2) | ((sdl_state << 1) & 4)
}

/// `JA1_FRAMES=PATH`: every mouse event goes as one input line to PATH.input (the frames stay in PATH).
unsafe extern "C" fn input_watch(_: *mut std::ffi::c_void, ev: *mut sys::SDL_Event) -> i32 {
    use std::io::Write;
    use sys::SDL_EventType as T;
    static OUT: std::sync::Mutex<Option<Option<std::fs::File>>> = std::sync::Mutex::new(None);
    let t = (*ev).type_;
    let (wid, x, y, state, rel) = if t == T::SDL_MOUSEMOTION as u32 {
        let m = (*ev).motion;
        (m.windowID, m.x, m.y, m.state, (m.xrel, m.yrel))
    } else if t == T::SDL_MOUSEBUTTONDOWN as u32 || t == T::SDL_MOUSEBUTTONUP as u32 {
        let b = (*ev).button;
        // The state after the event: the other buttons from SDL, this button from the event itself.
        let bit = 1u32 << (b.button as u32).saturating_sub(1).min(31);
        let mut st = get_mouse_state(std::ptr::null_mut(), std::ptr::null_mut()) & !bit;
        if t == T::SDL_MOUSEBUTTONDOWN as u32 {
            st |= bit;
        }
        (b.windowID, b.x, b.y, st, (0, 0))
    } else {
        return 1;
    };
    let win = sys::SDL_GetWindowFromID(wid);
    let (mut w, mut h) = (0, 0);
    if !win.is_null() {
        sys::SDL_GetWindowSize(win, &mut w, &mut h);
    }
    let line = input_line(record_ms(), pixel_of(w as u32, h as u32, x, y), input_buttons(state), rel);
    let mut g = OUT.lock().unwrap_or_else(|e| e.into_inner());
    let out = g.get_or_insert_with(|| {
        let path = std::env::var("JA1_FRAMES").ok()?;
        std::fs::File::create(format!("{}.input", path)).ok()
    });
    if let Some(f) = out {
        f.write_all(line.as_bytes()).ok();
    }
    1
}

/// Rate-limited deduplication state for transient SDL render/texture errors so a window minimize or GPU reset
/// logs once on entry, suppresses identical repeats, and logs recovery instead of flooding `crashlog`.
struct SdlErrLog {
    last: Option<(String, String)>,
    suppressed: u64,
}

impl SdlErrLog {
    const fn new() -> Self {
        SdlErrLog { last: None, suppressed: 0 }
    }

    fn on_err(&mut self, what: &str, err: &str) -> Option<String> {
        if self.last.as_ref().is_some_and(|(w, e)| w == what && e == err) {
            self.suppressed += 1;
            return None;
        }
        let prev = self.last.replace((what.to_string(), err.to_string()));
        let sup = std::mem::replace(&mut self.suppressed, 0);
        match prev {
            Some((pw, _)) if sup > 0 => Some(format!("SDL {}: {} ({} earlier {} errors suppressed)", what, err, sup, pw)),
            _ => Some(format!("SDL {}: {}", what, err)),
        }
    }

    fn on_ok(&mut self, what: &str) -> Option<String> {
        if !self.last.as_ref().is_some_and(|(w, _)| w == what) {
            return None;
        }
        self.last = None;
        let sup = std::mem::replace(&mut self.suppressed, 0);
        if sup > 0 {
            Some(format!("SDL {}: recovered after {} failed frames", what, sup + 1))
        } else {
            None
        }
    }
}

static SDL_ERR_ACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static SDL_ERR_LOG: std::sync::Mutex<SdlErrLog> = std::sync::Mutex::new(SdlErrLog::new());

/// Logs a transient SDL error with rate-limiting via `SdlErrLog`.
pub fn sdl_err(what: &str, err: &dyn std::fmt::Display) {
    let text = err.to_string();
    let msg = {
        let mut g = SDL_ERR_LOG.lock().unwrap_or_else(|e| e.into_inner());
        SDL_ERR_ACTIVE.store(true, std::sync::atomic::Ordering::Relaxed);
        g.on_err(what, &text)
    };
    if let Some(m) = msg {
        ja1front::elog!("{}", m);
    }
}

/// Clears any matching active SDL error and logs recovery if frames were suppressed.
pub fn sdl_ok(what: &str) {
    if !SDL_ERR_ACTIVE.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let msg = {
        let mut g = SDL_ERR_LOG.lock().unwrap_or_else(|e| e.into_inner());
        let m = g.on_ok(what);
        if g.last.is_none() {
            SDL_ERR_ACTIVE.store(false, std::sync::atomic::Ordering::Relaxed);
        }
        m
    };
    if let Some(m) = msg {
        ja1front::elog!("{}", m);
    }
}

impl Frame {
    /// A resizable window of a `sw` x `sh` picture. The X11 hint comes after the renderer, because SDL can make the
    /// X window again for its renderer.
    pub fn new(b: &mut WindowBuilder, sw: u32, sh: u32) -> Result<Frame, String> {
        static INPUT: std::sync::Once = std::sync::Once::new();
        INPUT.call_once(input_start);
        b.resizable();
        let window = b.build().map_err(|e| format!("SDL window: {}", e))?;
        let size = window.size();
        let mut cv = window.into_canvas().build().map_err(|e| format!("SDL canvas: {}", e))?;
        cv.window_mut().set_minimum_size(sw, sh).ok();
        cv.set_draw_color(sdl2::pixels::Color::RGB(0, 0, 0));
        let (rw, rh) = reduced(sw, sh);
        let hint = aspect_hint(cv.window(), rw, rh);
        ja1front::elog!("window aspect hint {}", if hint { "set" } else { "off" });
        let last = unsafe {
            let t = sys::SDL_CreateTexture(cv.raw(), sys::SDL_PixelFormatEnum::SDL_PIXELFORMAT_RGB888 as u32,
                                           sys::SDL_TextureAccess::SDL_TEXTUREACCESS_TARGET as i32, sw as i32, sh as i32);
            if !t.is_null() && sys::SDL_SetRenderTarget(cv.raw(), t) == 0 {
                sys::SDL_RenderClear(cv.raw());
                sys::SDL_SetRenderTarget(cv.raw(), std::ptr::null_mut());
                SHOWN.with(|s| s.set(Some((cv.raw(), cv.window().raw(), t, (sw, sh)))));
                sys::SDL_AddEventWatch(Some(watch), std::ptr::null_mut());
                t
            } else {
                std::ptr::null_mut()
            }
        };
        if std::env::var_os("JA1_FRAMES").is_some() {
            unsafe { sys::SDL_AddEventWatch(Some(input_watch), std::ptr::null_mut()) };
        }
        Ok(Frame { cv, shape: (sw, sh), seen: size, last, wide_tex: (std::ptr::null_mut(), (0, 0)), ui_tex: (std::ptr::null_mut(), (0, 0)) })
    }

    /// Presents `tex` on the frame and logs any transient SDL error without panicking.
    pub fn draw(&mut self, tex: &Texture) {
        match self.copy(tex, None, None) {
            Ok(()) => sdl_ok("copy"),
            Err(e) => sdl_err("copy", &e),
        }
    }

    /// Presents the map desk / guard window texture `tex` and logs any transient SDL error without panicking.
    pub fn draw_desk(&mut self, tex: &Texture, s: u32, cv: (i32, i32)) {
        match self.copy_desk(tex, s, cv) {
            Ok(()) => sdl_ok("copy_desk"),
            Err(e) => sdl_err("copy_desk", &e),
        }
    }

    /// #103 map desk: the canvas picture `tex` (`cv` game pixels, the desk centred on its ground) at scale `s` in the
    /// middle of the window, the rest black. The mouse then maps through the desk until the next `copy` / `copy_wide`.
    pub fn copy_desk(&mut self, tex: &Texture, s: u32, cv: (i32, i32)) -> Result<(), String> {
        WIDE.with(|c| c.set(None));
        DESK.with(|c| c.set(Some((s, cv))));
        let win = self.cv.window().size();
        let si = s as i32;
        let (ox, oy) = ((win.0 as i32 - cv.0 * si) / 2, (win.1 as i32 - cv.1 * si) / 2);
        self.cv.clear();
        self.cv.copy(tex, None, Rect::new(ox, oy, (cv.0 * si) as u32, (cv.1 * si) as u32))
    }

    pub fn copy(&mut self, tex: &Texture, src: Option<Rect>, dst: Option<Rect>) -> Result<(), String> {
        debug_assert!(src.is_none() && dst.is_none());
        DESK.with(|c| c.set(None));
        // #98 ui_revamp: a 320 x 200 frame of the tactical screen shows on the wide canvas (`set_wide_src`).
        let wide = WIDE_SRC.with(|c| c.borrow_mut().as_mut().and_then(|s| s.rgb.take().map(|rgb| (s.wide, rgb))));
        WIDE.with(|c| c.set(wide.as_ref().map(|w| w.0)));
        if let Some((wd, _)) = wide.as_ref() {
            hover_log(wd, self.cv.window().size());
        }
        if let Some((wd, (rgb, ui))) = wide {
            let (cw, ch) = if wd.zoomed() { (wd.m.w as u32, wd.m.h as u32) } else { wd.size() };
            let (ox, oy) = wd.map_origin(self.cv.window().size());
            let k = wd.z;
            unsafe {
                let r = self.cv.raw();
                if self.wide_tex.1 != (cw, ch) {
                    if !self.wide_tex.0.is_null() {
                        sys::SDL_DestroyTexture(self.wide_tex.0);
                    }
                    let t = sys::SDL_CreateTexture(r, sys::SDL_PixelFormatEnum::SDL_PIXELFORMAT_RGB24 as u32,
                                                   sys::SDL_TextureAccess::SDL_TEXTUREACCESS_STREAMING as i32, cw as i32, ch as i32);
                    self.wide_tex = (t, (cw, ch));
                    ja1front::elog!("wide canvas {} {} scale {} view {} {} {} {} zoom {}", cw, ch, wd.s, wd.sv.0, wd.sv.1, wd.sv.2, wd.sv.3, wd.z);
                }
                let t = self.wide_tex.0;
                if t.is_null() {
                    return Err("wide texture".into());
                }
                sys::SDL_UpdateTexture(t, std::ptr::null(), rgb.as_ptr() as *const std::ffi::c_void, 3 * cw as i32);
                sys::SDL_RenderClear(r);
                let dst = sys::SDL_Rect { x: ox, y: oy, w: (cw * k) as i32, h: (ch * k) as i32 };
                sys::SDL_RenderCopy(r, t, std::ptr::null(), &dst);
                if let Some(rgba) = ui {
                    // Insert #15468 part 2: the UI layer at the UI scale over the map (alpha 0 = the map shows).
                    let (uw, uh) = wd.size();
                    if self.ui_tex.1 != (uw, uh) {
                        if !self.ui_tex.0.is_null() {
                            sys::SDL_DestroyTexture(self.ui_tex.0);
                        }
                        let t = sys::SDL_CreateTexture(r, sys::SDL_PixelFormatEnum::SDL_PIXELFORMAT_ABGR8888 as u32,
                                                       sys::SDL_TextureAccess::SDL_TEXTUREACCESS_STREAMING as i32, uw as i32, uh as i32);
                        if !t.is_null() {
                            sys::SDL_SetTextureBlendMode(t, sys::SDL_BlendMode::SDL_BLENDMODE_BLEND);
                        }
                        self.ui_tex = (t, (uw, uh));
                    }
                    let t = self.ui_tex.0;
                    if t.is_null() {
                        return Err("ui texture".into());
                    }
                    sys::SDL_UpdateTexture(t, std::ptr::null(), rgba.as_ptr() as *const std::ffi::c_void, 4 * uw as i32);
                    let (ux, uy) = wd.origin(self.cv.window().size());
                    let dst = sys::SDL_Rect { x: ux, y: uy, w: (uw * wd.s) as i32, h: (uh * wd.s) as i32 };
                    sys::SDL_RenderCopy(r, t, std::ptr::null(), &dst);
                }
            }
            return Ok(());
        }
        // Insert #15732 B20: with ui_revamp on and a window that takes the canvas, a tactical picture must never show
        // in the 320 x 200 frame (the old 1.13b layout for a moment on a screen switch).
        // Log on change (the maintainer 2026-12-05, no per-frame lines): one line when the old view comes, one with its frame
        // count when it goes.
        let old = CANVAS_PIC.with(|c| c.get()) && ja1front::uirevamp::on()
            && ja1front::uirevamp::Wide::of(self.cv.window().size(), ja1front::uirevamp::picked_scale(), (0, 0)).is_some();
        OLD_VIEW_FRAMES.with(|n| {
            match (old, n.get()) {
                (true, 0) => ja1front::elog!("old view on screen"),
                (false, k) if k > 0 => ja1front::elog!("old view off after {} frames", k),
                _ => {}
            }
            n.set(if old { n.get() + 1 } else { 0 });
        });
        if !self.last.is_null() {
            unsafe {
                let r = self.cv.raw();
                sys::SDL_SetRenderTarget(r, self.last);
                sys::SDL_RenderCopy(r, tex.raw(), std::ptr::null(), std::ptr::null());
                sys::SDL_SetRenderTarget(r, std::ptr::null_mut());
                show_last(r, self.cv.window().raw(), self.last, self.shape);
            }
            return Ok(());
        }
        let (w, h) = self.cv.window().size();
        let (fx, fy, fw, fh) = frame_rect(w, h, self.shape.0, self.shape.1);
        if (fw, fh) != (w, h) {
            unsafe { fill_round(self.cv.raw(), w as i32, h as i32, (fx, fy, fw, fh), (fw / self.shape.0.max(1)) as i32) };
        }
        self.cv.copy(tex, None, Rect::new(fx, fy, fw.max(1), fh.max(1)))
    }

    /// The desktop pointer goes back into the mouse limit, as the driver of the original keeps it there.
    fn hold_mouse(&mut self) {
        let l = LIMIT.with(|c| c.get());
        if l == FULL {
            return;
        }
        let win = self.cv.window();
        if !has_input_focus(win.window_flags()) {
            return;
        }
        let (mut x, mut y) = (0, 0);
        unsafe {
            if sys::SDL_GetMouseFocus() != win.raw() {
                return;
            }
            get_mouse_state(&mut x, &mut y);
        }
        let (w, h) = win.size();
        if let Some((wx, wy)) = limit_warp(w, h, x, y, l) {
            warp_window(win.raw(), wx, wy, "limit");
        }
    }

    /// Shows the frame, then corrects a window of a wrong shape that the desktop gave (the hint keeps most drags right).
    pub fn present(&mut self) {
        let want = WIN_GRAB.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some((path, frame)) = want {
            self.win_grab(&path, frame);
        }
        if FULL_WANT.swap(false, std::sync::atomic::Ordering::Relaxed) {
            use sdl2::video::FullscreenType as T;
            let to = if self.cv.window().fullscreen_state() == T::Off { T::Desktop } else { T::Off };
            match self.cv.window_mut().set_fullscreen(to) {
                Ok(()) => ja1front::elog!("fullscreen {}", if to == T::Off { "off" } else { "on" }),
                Err(e) => ja1front::elog!("fullscreen switch: {}", e),
            }
        }
        if dos_mode() {
            if let Some(on) = DOS_WANT.with(|c| c.take()) {
                unsafe { dos_capture(self.cv.window().raw(), on) };
            }
        }
        self.cv.present();
        self.hold_mouse();
        let size = self.cv.window().size();
        if size == self.seen {
            return;
        }
        self.seen = size;
        if dos_captured() {
            unsafe { dos_capture(self.cv.window().raw(), true) };
        }
        use sys::SDL_WindowFlags as F;
        let flags = self.cv.window().window_flags();
        if flags & (F::SDL_WINDOW_MAXIMIZED as u32 | F::SDL_WINDOW_FULLSCREEN as u32) != 0 {
            return;
        }
        // #98 ui_revamp rule 1: with the wide canvas the window may take any shape.
        if WIDE.with(|c| c.get()).is_some() || stone_on() {
            return;
        }
        if let Some((w, h)) = shape_fix(size.0, size.1, self.shape.0, self.shape.1) {
            ja1front::elog!("window shape set {} {}", w, h);
            self.cv.window_mut().set_size(w, h).ok();
        }
    }
}

impl Drop for Frame {
    fn drop(&mut self) {
        // The renderer frees the texture.
        SHOWN.with(|s| s.set(None));
        unsafe { sys::SDL_DelEventWatch(Some(watch), std::ptr::null_mut()) };
        unsafe { sys::SDL_DelEventWatch(Some(input_watch), std::ptr::null_mut()) };
        unsafe { sys::SDL_DelEventWatch(Some(dos_watch), std::ptr::null_mut()) };
    }
}

/// X11 only: asks the window manager for a fixed shape (`WM_NORMAL_HINTS`, PAspect). libX11 comes through SDL's loader:
/// the program must start with no libX11. Any failure leaves the hint out, and `Frame::present` still corrects.
/// JA1_NO_ASPECT_HINT=1 (tests): the correction alone.
#[cfg(target_os = "linux")]
fn aspect_hint(window: &Window, rw: u32, rh: u32) -> bool {
    use sys as s;
    use std::ffi::c_void;
    #[repr(C)]
    #[derive(Default)]
    struct SizeHints {
        flags: std::ffi::c_long,
        geometry: [i32; 4],
        min_size: [i32; 2],
        max_size: [i32; 2],
        inc: [i32; 2],
        min_aspect: [i32; 2],
        max_aspect: [i32; 2],
        base: [i32; 2],
        win_gravity: i32,
    }
    const P_ASPECT: std::ffi::c_long = 1 << 7;
    type Get = unsafe extern "C" fn(*mut c_void, std::ffi::c_ulong, *mut SizeHints, *mut std::ffi::c_long) -> i32;
    type Set = unsafe extern "C" fn(*mut c_void, std::ffi::c_ulong, *const SizeHints) -> i32;
    type Flush = unsafe extern "C" fn(*mut c_void) -> i32;
    if std::env::var_os("JA1_NO_ASPECT_HINT").is_some() {
        return false;
    }
    unsafe {
        let mut info: s::SDL_SysWMinfo = std::mem::zeroed();
        s::SDL_GetVersion(&mut info.version);
        if s::SDL_GetWindowWMInfo(window.raw(), &mut info) != s::SDL_bool::SDL_TRUE
            || info.subsystem != s::SDL_SYSWM_TYPE::SDL_SYSWM_X11 {
            return false;
        }
        let lib = s::SDL_LoadObject(c"libX11.so.6".as_ptr());
        if lib.is_null() {
            return false;
        }
        let (get, set, flush) = (s::SDL_LoadFunction(lib, c"XGetWMNormalHints".as_ptr()),
                                 s::SDL_LoadFunction(lib, c"XSetWMNormalHints".as_ptr()),
                                 s::SDL_LoadFunction(lib, c"XFlush".as_ptr()));
        if get.is_null() || set.is_null() || flush.is_null() {
            return false;
        }
        let (get, set, flush): (Get, Set, Flush) = (std::mem::transmute(get), std::mem::transmute(set), std::mem::transmute(flush));
        let (dpy, win) = (info.info.x11.display as *mut c_void, info.info.x11.window as std::ffi::c_ulong);
        let (mut h, mut supplied) = (SizeHints::default(), 0);
        if get(dpy, win, &mut h, &mut supplied) == 0 {
            h = SizeHints::default();
        }
        h.flags |= P_ASPECT;
        h.min_aspect = [rw as i32, rh as i32];
        h.max_aspect = [rw as i32, rh as i32];
        set(dpy, win, &h);
        flush(dpy);
    }
    true
}

#[cfg(not(target_os = "linux"))]
fn aspect_hint(_: &Window, _: u32, _: u32) -> bool {
    false
}

/// The keyboard interrupt handler 0x74CD5 queues no key for a shift, Ctrl, Alt or lock key alone: their table entries are 0
/// (0x9B6B2, scans 0x1D, 0x2A, 0x36, 0x38, 0x3A, 0x45, 0x46), so a wait for "any key" goes on. The Windows and menu keys have no
/// DOS code here. SDL still tracks the modifier state: only the key-down event goes.
pub fn is_lone_modifier(sym: i32) -> bool {
    use sys::SDL_KeyCode::*;
    [SDLK_LSHIFT, SDLK_RSHIFT, SDLK_LCTRL, SDLK_RCTRL, SDLK_LALT, SDLK_RALT, SDLK_CAPSLOCK, SDLK_NUMLOCKCLEAR, SDLK_SCROLLLOCK,
     SDLK_LGUI, SDLK_RGUI, SDLK_MODE, SDLK_APPLICATION]
        .iter()
        .any(|&k| k as i32 == sym)
}

/// Alt+P (either Alt, no Ctrl): the screenshot key on every screen. The original reads no Alt+P anywhere (tactkeys.rs
/// jump table, cursor.md, savegame.md), so the key never reaches the game.
fn shot_key(sym: i32, keymod: u16) -> bool {
    let (ctrl, alt) = ((sys::SDL_Keymod::KMOD_LCTRL as u16) | (sys::SDL_Keymod::KMOD_RCTRL as u16), (sys::SDL_Keymod::KMOD_LALT as u16) | (sys::SDL_Keymod::KMOD_RALT as u16));
    sym == b'p' as i32 && keymod & alt != 0 && keymod & ctrl == 0
}

/// Alt+Enter (either Alt, no Ctrl; the main Enter or the keypad Enter): fullscreen on or off for this session (the maintainer
/// 2026-12-06; ja1.cfg `fullscreen` stays the start value). The original reads Enter with no Alt check, so the key
/// does not reach the game: it would press the screen's Enter button too.
fn full_key(sym: i32, keymod: u16) -> bool {
    let (ctrl, alt) = ((sys::SDL_Keymod::KMOD_LCTRL as u16) | (sys::SDL_Keymod::KMOD_RCTRL as u16), (sys::SDL_Keymod::KMOD_LALT as u16) | (sys::SDL_Keymod::KMOD_RALT as u16));
    (sym == sys::SDL_KeyCode::SDLK_RETURN as i32 || sym == sys::SDL_KeyCode::SDLK_KP_ENTER as i32) && keymod & alt != 0 && keymod & ctrl == 0
}

/// Set by the key filter at Alt+Enter; Frame::present switches the window (no window call inside the filter).
static FULL_WANT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The screenshot folder: JA1_SHOT_DIR, else `screenshots` in the working folder (the ja1-play launchers and a plain
/// start work in the program's folder).
fn shot_dir() -> std::path::PathBuf {
    std::env::var_os("JA1_SHOT_DIR").filter(|d| !d.is_empty()).map_or_else(|| "screenshots".into(), Into::into)
}

/// `dir/ja1_YYYY-MM-DD_hh-mm-ss.png` of real time `ns` in zone `z` (None = UTC); `_2`, `_3` ... when the name is taken.
fn shot_path(dir: &std::path::Path, ns: u128, z: Option<&ja1front::tz::Zone>) -> std::path::PathBuf {
    let secs = (ns / 1_000_000_000) as i64;
    let dt = ja1front::quickkeep::date_time_at(ns, z);
    let s = (secs + z.map_or(0, |z| z.offset(secs)) as i64).rem_euclid(60);
    let base = format!("ja1_{}-{:02}", dt[..16].replace(' ', "_").replace(':', "-"), s);
    let mut p = dir.join(format!("{}.png", base));
    let mut n = 2;
    while p.exists() {
        p = dir.join(format!("{}_{}.png", base, n));
        n += 1;
    }
    p
}

/// Asks for a screenshot at the next present (`Frame::win_grab`: the whole window as the player sees it).
fn ask_shot() {
    let dir = shot_dir();
    if let Err(e) = std::fs::create_dir_all(&dir) {
        return ja1front::elog!("screenshot {}: {}", dir.display(), e);
    }
    let ns = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let p = shot_path(&dir, ns, ja1front::tz::local());
    *WIN_GRAB.lock().unwrap_or_else(|e| e.into_inner()) = Some((p.to_string_lossy().into_owned(), 0));
}

/// Set by the screenshot key: the text event of the same press goes too (Right Alt + P keeps its text in SDL).
static SHOT_TEXT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The key Ctrl+[ with no Alt.
fn ctrl_bracket(sym: i32, keymod: u16) -> bool {
    let (ctrl, alt) = ((sys::SDL_Keymod::KMOD_LCTRL as u16) | (sys::SDL_Keymod::KMOD_RCTRL as u16), (sys::SDL_Keymod::KMOD_LALT as u16) | (sys::SDL_Keymod::KMOD_RALT as u16));
    sym == b'[' as i32 && keymod & ctrl != 0 && keymod & alt == 0
}

/// The upper case letter of a Ctrl+letter key with no Alt.
fn ctrl_letter(sym: i32, keymod: u16) -> Option<u8> {
    let (ctrl, alt) = ((sys::SDL_Keymod::KMOD_LCTRL as u16) | (sys::SDL_Keymod::KMOD_RCTRL as u16), (sys::SDL_Keymod::KMOD_LALT as u16) | (sys::SDL_Keymod::KMOD_RALT as u16));
    ((b'a' as i32..=b'z' as i32).contains(&sym) && keymod & ctrl != 0 && keymod & alt == 0).then(|| (sym as u8).to_ascii_uppercase())
}

/// The character of a Ctrl key that keeps its plain character in the original (live, issue #31): digits but 6, and these signs.
/// Ctrl+6 and Ctrl+- give control bytes, Ctrl+= gives none, Ctrl+Shift gives none. X11 changes such text input, so the
/// window takes it from the key.
pub fn ctrl_plain_char(sym: i32, keymod: u16) -> Option<u8> {
    let (ctrl, other) = ((sys::SDL_Keymod::KMOD_LCTRL as u16) | (sys::SDL_Keymod::KMOD_RCTRL as u16), (sys::SDL_Keymod::KMOD_LALT as u16) | (sys::SDL_Keymod::KMOD_RALT as u16) | (sys::SDL_Keymod::KMOD_LSHIFT as u16) | (sys::SDL_Keymod::KMOD_RSHIFT as u16));
    let c = u8::try_from(sym).ok()?;
    (keymod & ctrl != 0 && keymod & other == 0 && matches!(c, b'0'..=b'5' | b'7'..=b'9' | b' ' | b',' | b'.' | b'/' | b';' | b'\'')).then_some(c)
}

/// The bytes of a key that the save name line refuses (live in the original, issue #31): the key reader of `saveslots` gives 0
/// for it, and the next key goes to the raw read and types nothing. Empty for the other keys.
pub fn name_line_refused(sym: i32, keymod: u16) -> &'static [u8] {
    let ctrl = (sys::SDL_Keymod::KMOD_LCTRL as u16) | (sys::SDL_Keymod::KMOD_RCTRL as u16);
    let lalt = sys::SDL_Keymod::KMOD_LALT as u16;
    if sym == sys::SDL_KeyCode::SDLK_TAB as i32 {
        return &[9];
    }
    const SCAN: [(sys::SDL_KeyCode, u8); 18] = [
        (sys::SDL_KeyCode::SDLK_F1, 0x3B), (sys::SDL_KeyCode::SDLK_F2, 0x3C), (sys::SDL_KeyCode::SDLK_F3, 0x3D),
        (sys::SDL_KeyCode::SDLK_F4, 0x3E), (sys::SDL_KeyCode::SDLK_F5, 0x3F), (sys::SDL_KeyCode::SDLK_F6, 0x40),
        (sys::SDL_KeyCode::SDLK_F7, 0x41), (sys::SDL_KeyCode::SDLK_F8, 0x42), (sys::SDL_KeyCode::SDLK_F9, 0x43),
        (sys::SDL_KeyCode::SDLK_F10, 0x44), (sys::SDL_KeyCode::SDLK_F11, 0x85), (sys::SDL_KeyCode::SDLK_F12, 0x86),
        (sys::SDL_KeyCode::SDLK_UP, 0x48), (sys::SDL_KeyCode::SDLK_DOWN, 0x50), (sys::SDL_KeyCode::SDLK_PAGEUP, 0x49),
        (sys::SDL_KeyCode::SDLK_PAGEDOWN, 0x51), (sys::SDL_KeyCode::SDLK_INSERT, 0x52), (sys::SDL_KeyCode::SDLK_KP_5, 0x4C),
    ];
    const BYTES: [[u8; 2]; 18] = {
        let mut b = [[0u8; 2]; 18];
        let mut i = 0;
        while i < 18 {
            b[i][1] = SCAN[i].1;
            i += 1;
        }
        b
    };
    static STORE: [[u8; 2]; 18] = BYTES;
    if let Some(i) = SCAN.iter().position(|&(k, _)| k as i32 == sym) {
        return &STORE[i];
    }
    let Ok(c) = u8::try_from(sym) else { return &[] };
    if keymod & lalt != 0 && (0x20..0x7F).contains(&c) {
        return &[0, 0x10];
    }
    let shift = (sys::SDL_Keymod::KMOD_LSHIFT as u16) | (sys::SDL_Keymod::KMOD_RSHIFT as u16);
    if keymod & ctrl != 0 && keymod & shift == 0 && matches!(c, b'6' | b'-' | b'=' | b'`' | b'\\' | b']') {
        return &[0x1F];
    }
    &[]
}

/// Insert #14709 part 3: a Shift key is down now (the wheel's page step). Safe to call on the main thread.
pub fn shift_down() -> bool {
    let m = unsafe { sys::SDL_GetModState() } as u16;
    m & ((sys::SDL_Keymod::KMOD_LSHIFT as u16) | (sys::SDL_Keymod::KMOD_RSHIFT as u16)) != 0
}

/// The BIOS byte (1..26) of the last Ctrl+letter key: `key_filter` turns that key into F24, so that no screen reads it as
/// its letter. Readers of DOS key bytes take the byte from here.
pub static CTRL_LETTER: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

// Insert #15518 rule 3: the buttons whose press outside the retail screen window was dropped (bit b - 1), so their
// release is dropped too and `get_mouse_state` does not show them held.
static DROPPED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Insert #15518 rule 3: a press or a wheel turn outside the retail screen window does nothing (the event is dropped,
/// with one stderr line `outside press at X,Y`); the release of a dropped press goes too.
unsafe fn outside_drop(ev: *mut sys::SDL_Event) -> bool {
    use std::sync::atomic::Ordering::Relaxed;
    use sys::SDL_EventType as T;
    let t = (*ev).type_;
    let (wid, at) = if t == T::SDL_MOUSEBUTTONDOWN as u32 || t == T::SDL_MOUSEBUTTONUP as u32 {
        let b = (*ev).button;
        let bit = 1u32 << (b.button as u32).saturating_sub(1).min(31);
        if t == T::SDL_MOUSEBUTTONUP as u32 {
            return DROPPED.fetch_and(!bit, Relaxed) & bit != 0;
        }
        (b.windowID, Some((b.x, b.y, bit)))
    } else if t == T::SDL_MOUSEWHEEL as u32 {
        ((*ev).wheel.windowID, None)
    } else {
        return false;
    };
    let win = sys::SDL_GetWindowFromID(wid);
    if win.is_null() {
        return false;
    }
    let (mut w, mut h) = (0, 0);
    sys::SDL_GetWindowSize(win, &mut w, &mut h);
    // A wheel turn: the event's own mouse place (SDL puts the pointer place there; a JA1_INPUT `wheel` line puts the
    // scripted mouse there, which SDL_GetMouseState does not know: Insert #15423 part 3, window_ui_revamp_screens).
    let (x, y) = match at {
        Some((x, y, _)) => (x, y),
        None => ((*ev).wheel.mouseX, (*ev).wheel.mouseY),
    };
    if !outside_screen_window(w as u32, h as u32, x, y) {
        return false;
    }
    if let Some((_, _, bit)) = at {
        DROPPED.fetch_or(bit, Relaxed);
        ja1front::elog!("outside press at {},{}", x, y);
    } else {
        ja1front::elog!("outside wheel at {},{}", x, y);
    }
    true
}

unsafe extern "C" fn key_filter(_: *mut std::os::raw::c_void, ev: *mut sys::SDL_Event) -> std::os::raw::c_int {
    focus_note(ev);
    if outside_drop(ev) {
        return 0;
    }
    if (*ev).type_ == sys::SDL_EventType::SDL_KEYDOWN as u32 && is_lone_modifier((*ev).key.keysym.sym) {
        return 0;
    }
    if (*ev).type_ == sys::SDL_EventType::SDL_KEYDOWN as u32 && shot_key((*ev).key.keysym.sym, (*ev).key.keysym.mod_) {
        if (*ev).key.repeat == 0 {
            ask_shot();
        }
        SHOT_TEXT.store(true, std::sync::atomic::Ordering::Relaxed);
        return 0;
    }
    if (*ev).type_ == sys::SDL_EventType::SDL_KEYUP as u32 && shot_key((*ev).key.keysym.sym, (*ev).key.keysym.mod_) {
        return 0;
    }
    if (*ev).type_ == sys::SDL_EventType::SDL_KEYDOWN as u32 && full_key((*ev).key.keysym.sym, (*ev).key.keysym.mod_) {
        if (*ev).key.repeat == 0 {
            FULL_WANT.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        return 0;
    }
    if (*ev).type_ == sys::SDL_EventType::SDL_KEYUP as u32 && full_key((*ev).key.keysym.sym, (*ev).key.keysym.mod_) {
        return 0;
    }
    if (*ev).type_ == sys::SDL_EventType::SDL_TEXTINPUT as u32 && SHOT_TEXT.swap(false, std::sync::atomic::Ordering::Relaxed) {
        return 0;
    }
    if (*ev).type_ == sys::SDL_EventType::SDL_TEXTINPUT as u32 {
        // The name line takes a Ctrl key from `ctrl_plain_char`; AltGr (Ctrl + Alt on some systems) keeps its text.
        let m = sys::SDL_GetModState() as u16;
        let (ctrl, alt) = ((sys::SDL_Keymod::KMOD_LCTRL as u16) | (sys::SDL_Keymod::KMOD_RCTRL as u16), (sys::SDL_Keymod::KMOD_LALT as u16) | (sys::SDL_Keymod::KMOD_RALT as u16));
        // Ctrl + Shift + sign is the shifted sign (live, issue #31).
        let shift = (sys::SDL_Keymod::KMOD_LSHIFT as u16) | (sys::SDL_Keymod::KMOD_RSHIFT as u16);
        if m & ctrl != 0 && m & alt == 0 && m & shift == 0 {
            return 0;
        }
        // Left Alt + key is an extended key on the name line (`name_line_refused`), not its text.
        if m & (sys::SDL_Keymod::KMOD_LALT as u16) != 0 {
            return 0;
        }
    }
    if (*ev).type_ == sys::SDL_EventType::SDL_KEYDOWN as u32 {
        // BIOS: Ctrl+[ gives byte 27, the byte of Escape, on every screen (live in the original, issue #31).
        let k = &mut (*ev).key.keysym;
        if ctrl_bracket(k.sym, k.mod_) {
            k.sym = sys::SDL_KeyCode::SDLK_ESCAPE as i32;
            k.mod_ = 0;
        } else if let Some(c) = ctrl_letter(k.sym, k.mod_) {
            // BIOS: Ctrl+letter gives byte 1..26, not the letter. Ctrl+M is the byte of Return, Ctrl+H of Backspace and
            // Ctrl+I of Tab on every screen; the other bytes answer no box (live in the original, issue #31).
            match c {
                b'M' | b'H' | b'I' => {
                    k.sym = (if c == b'M' { sys::SDL_KeyCode::SDLK_RETURN } else if c == b'H' { sys::SDL_KeyCode::SDLK_BACKSPACE } else { sys::SDL_KeyCode::SDLK_TAB }) as i32;
                    k.mod_ = 0;
                }
                _ => {
                    CTRL_LETTER.store(c - b'A' + 1, std::sync::atomic::Ordering::Relaxed);
                    k.sym = sys::SDL_KeyCode::SDLK_F24 as i32;
                }
            }
        }
    }
    hold_still(ev)
}

/// PressPanelButton? 0x35D44 and the other button holds: the move does not count and the pointer stands still (the original
/// polls no pointer during MouseQueueNext? 0x6782C). A move during a hold goes back to the press; the left button's release ends it.
unsafe fn hold_still(ev: *mut sys::SDL_Event) -> std::os::raw::c_int {
    use std::sync::atomic::Ordering::Relaxed;
    let hold = ja1front::pointer::HOLD_AT.load(Relaxed);
    if hold < 0 {
        return 1;
    }
    let t = (*ev).type_;
    if t == sys::SDL_EventType::SDL_MOUSEBUTTONUP as u32 && (*ev).button.button == 1 {
        ja1front::pointer::HOLD_AT.store(-1, Relaxed);
    } else if t == sys::SDL_EventType::SDL_MOUSEMOTION as u32 {
        let m = (*ev).motion;
        if m.state & 1 == 0 {
            ja1front::pointer::HOLD_AT.store(-1, Relaxed);
            return 1;
        }
        let win = sys::SDL_GetWindowFromID(m.windowID);
        if !win.is_null() {
            let (mut w, mut h) = (0, 0);
            sys::SDL_GetWindowSize(win, &mut w, &mut h);
            if let Some((wx, wy)) = window_at(w as u32, h as u32, (hold >> 16) as i32, (hold & 0xFFFF) as i32) {
                if (m.x, m.y) != (wx, wy) {
                    warp_window(win, wx, wy, "hold_lock");
                    return 0;
                }
            }
        }
    }
    1
}

/// Call once after the window opens: the event queue drops the key-down of a lone modifier, and `key_filter` keeps the
/// keyboard focus for the sound thread (`has_focus`) from here on.
pub fn drop_lone_modifiers() {
    unsafe {
        sys::SDL_SetEventFilter(Some(key_filter), std::ptr::null_mut());
        HAS_FOCUS.store(!sys::SDL_GetKeyboardFocus().is_null(), std::sync::atomic::Ordering::Relaxed);
    }
}

/// Insert #16326 part 6: the window has the keyboard focus. The main thread writes it (the window start, the focus
/// events); the sound thread reads it, because SDL's own call is for the thread of the window only.
static HAS_FOCUS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn has_focus() -> bool {
    HAS_FOCUS.load(std::sync::atomic::Ordering::Relaxed)
}

/// `key_filter` sees each event before any event loop takes it, so one place serves them all.
unsafe fn focus_note(ev: *const sys::SDL_Event) {
    if (*ev).type_ != sys::SDL_EventType::SDL_WINDOWEVENT as u32 {
        return;
    }
    let e = (*ev).window.event as u32;
    if e == sys::SDL_WindowEventID::SDL_WINDOWEVENT_FOCUS_GAINED as u32 {
        HAS_FOCUS.store(true, std::sync::atomic::Ordering::Relaxed);
    } else if e == sys::SDL_WindowEventID::SDL_WINDOWEVENT_FOCUS_LOST as u32 {
        HAS_FOCUS.store(false, std::sync::atomic::Ordering::Relaxed);
    }
}

/// The window holds the desktop pointer only while it has the keyboard focus (another window's pointer stays free).
fn has_input_focus(flags: u32) -> bool {
    flags & (sys::SDL_WindowFlags::SDL_WINDOW_INPUT_FOCUS as u32) != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Insert #16326 part 6: the focus events set the flag of the sound thread through the event filter; no other
    /// window event changes it.
    #[test]
    fn the_focus_events_set_the_flag_of_the_sound_thread() {
        use sys::SDL_WindowEventID as W;
        let send = |id: W| unsafe {
            let mut ev: sys::SDL_Event = std::mem::zeroed();
            ev.window.type_ = sys::SDL_EventType::SDL_WINDOWEVENT as u32;
            ev.window.event = id as u8;
            assert_eq!(key_filter(std::ptr::null_mut(), &mut ev), 1);
            has_focus()
        };
        assert!(send(W::SDL_WINDOWEVENT_FOCUS_GAINED));
        assert!(send(W::SDL_WINDOWEVENT_LEAVE) && send(W::SDL_WINDOWEVENT_MINIMIZED));
        assert!(!send(W::SDL_WINDOWEVENT_FOCUS_LOST));
        assert!(!send(W::SDL_WINDOWEVENT_ENTER) && !send(W::SDL_WINDOWEVENT_SHOWN));
        assert!(send(W::SDL_WINDOWEVENT_FOCUS_GAINED));
    }

    /// Ledger row d057aca:ja1front:23749: the pointer hold runs only with the input focus flag, whatever other window
    /// flags are set.
    #[test]
    fn the_pointer_hold_needs_the_input_focus() {
        use sys::SDL_WindowFlags as F;
        let (focus, shown) = (F::SDL_WINDOW_INPUT_FOCUS as u32, F::SDL_WINDOW_SHOWN as u32);
        assert!(has_input_focus(focus | shown) && has_input_focus(focus));
        assert!(!has_input_focus(shown) && !has_input_focus(0));
    }

    /// Ledger row c2aea50:ja1front:23443: the mouse limit of 0x682AC holds the game's mouse inside its box; a point left
    /// of the window stays (-1, -1).
    #[test]
    fn the_mouse_limit_holds_the_mouse() {
        let (px, py) = pixel_of(640, 400, 600, 380);
        assert!(px > 100 && py > 50);
        set_limit((0, 0, 100, 50));
        let got = (limited_pixel(640, 400, 600, 380), limited_pixel(640, 400, -3, 10));
        set_limit(FULL);
        assert_eq!(got, ((100, 50), (-1, -1)));
    }

    #[test]
    fn name_line_refuses_the_live_list() {
        let c = sys::SDL_Keymod::KMOD_LCTRL as u16;
        for k in *b"6-=`\\]" {
            assert_eq!(name_line_refused(k as i32, c), &[0x1F]);
            assert!(name_line_refused(k as i32, 0).is_empty());
            assert!(name_line_refused(k as i32, c | sys::SDL_Keymod::KMOD_LSHIFT as u16).is_empty());
        }
        assert_eq!(name_line_refused(sys::SDL_KeyCode::SDLK_TAB as i32, 0), &[9]);
        assert_eq!(name_line_refused(sys::SDL_KeyCode::SDLK_F1 as i32, 0), &[0, 0x3B]);
        assert_eq!(name_line_refused(sys::SDL_KeyCode::SDLK_UP as i32, 0), &[0, 0x48]);
        assert_eq!(name_line_refused(b'q' as i32, sys::SDL_Keymod::KMOD_LALT as u16), &[0, 0x10]);
        assert!(name_line_refused(b'q' as i32, sys::SDL_Keymod::KMOD_RALT as u16).is_empty());
        assert!(name_line_refused(b'q' as i32, 0).is_empty());
    }

    #[test]
    fn ctrl_plain_char_follows_the_live_list() {
        let c = sys::SDL_Keymod::KMOD_LCTRL as u16;
        let s = sys::SDL_Keymod::KMOD_LSHIFT as u16;
        for k in *b"012345789 ,./;'" {
            assert_eq!(ctrl_plain_char(k as i32, c), Some(k));
            assert_eq!(ctrl_plain_char(k as i32, 0), None);
            assert_eq!(ctrl_plain_char(k as i32, c | s), None);
        }
        for k in *b"6-=`a" {
            assert_eq!(ctrl_plain_char(k as i32, c), None);
        }
        assert_eq!(ctrl_plain_char(0x4000_0050, c), None);
    }

    #[test]
    fn ctrl_letter_only_with_ctrl_and_no_alt() {
        let (c, a) = (sys::SDL_Keymod::KMOD_LCTRL as u16, sys::SDL_Keymod::KMOD_LALT as u16);
        assert_eq!(ctrl_letter(b'y' as i32, c), Some(b'Y'));
        assert_eq!(ctrl_letter(b'y' as i32, 0), None);
        assert_eq!(ctrl_letter(b'y' as i32, c | a), None);
        assert_eq!(ctrl_letter(b'1' as i32, c), None);
    }

    #[test]
    fn full_key_is_alt_enter_with_no_ctrl() {
        let (a, r, c) = (sys::SDL_Keymod::KMOD_LALT as u16, sys::SDL_Keymod::KMOD_RALT as u16, sys::SDL_Keymod::KMOD_LCTRL as u16);
        let (ret, kp) = (sys::SDL_KeyCode::SDLK_RETURN as i32, sys::SDL_KeyCode::SDLK_KP_ENTER as i32);
        assert!(full_key(ret, a) && full_key(ret, r) && full_key(kp, a));
        assert!(!full_key(ret, 0) && !full_key(ret, c | a) && !full_key(b'p' as i32, a));
    }

    #[test]
    fn shot_key_is_alt_p_with_no_ctrl() {
        let (c, a, r) = (sys::SDL_Keymod::KMOD_LCTRL as u16, sys::SDL_Keymod::KMOD_LALT as u16, sys::SDL_Keymod::KMOD_RALT as u16);
        assert!(shot_key(b'p' as i32, a));
        assert!(shot_key(b'p' as i32, r));
        assert!(!shot_key(b'p' as i32, 0));
        assert!(!shot_key(b'p' as i32, c | a));
        assert!(!shot_key(b's' as i32, a));
    }

    #[test]
    fn shot_path_names_by_local_time_and_never_overwrites() {
        let dir = std::env::temp_dir().join(format!("ja1_shot_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // 2026-12-04 15:20:57 UTC.
        let ns = 1_796_397_657u128 * 1_000_000_000;
        let p = shot_path(&dir, ns, None);
        assert_eq!(p.file_name().unwrap(), "ja1_2026-12-04_15-20-57.png");
        std::fs::write(&p, b"x").unwrap();
        assert_eq!(shot_path(&dir, ns, None).file_name().unwrap(), "ja1_2026-12-04_15-20-57_2.png");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn ctrl_bracket_is_escape() {
        let (c, a) = (sys::SDL_Keymod::KMOD_LCTRL as u16, sys::SDL_Keymod::KMOD_LALT as u16);
        assert!(ctrl_bracket(b'[' as i32, c));
        assert!(!ctrl_bracket(b'[' as i32, 0));
        assert!(!ctrl_bracket(b'[' as i32, c | a));
        assert!(!ctrl_bracket(b']' as i32, c));
    }

    #[test]
    fn near_shape_has_one_pixel_of_room() {
        // 826x516 is the size where the rule of Insert 11524 ends: it counts as the shape, and fills the window.
        assert!(near_shape(826, 516, 8, 5));
        assert!(near_shape(1280, 800, 8, 5));
        assert!(!near_shape(830, 516, 8, 5));
        assert!(!near_shape(826, 520, 8, 5));
        assert_eq!(frame_rect(826, 516, SW, SH), (0, 0, 826, 516));
    }

    #[test]
    fn a_window_with_no_width_or_no_height_keeps_its_size() {
        assert_eq!(shape_fix(0, 100, SW, SH), None);
        assert_eq!(shape_fix(100, 0, SW, SH), None);
    }

    #[test]
    fn a_point_below_the_window_stays_below_the_screen() {
        // Inside the window the point clamps to the last row; at the window height and below it stays outside.
        assert_eq!(pixel_of(640, 400, 10, 399), (5, 199));
        assert_eq!(pixel_of(640, 400, 10, 400), (5, 200));
    }

    /// Insert #15518 rules 2 + 3: with the card frame on, a game pixel maps to the window rect at the UI scale and back
    /// (window pixel -> frame pixel -> window pixel), and every window pixel outside the rect has no game pixel.
    /// Runs on its own thread: the stone and the card are thread-local.
    #[test]
    fn screen_window_round_trip() {
        std::thread::spawn(|| {
            set_stone(vec![0; 3 * (ja1front::panel::STONE_W * ja1front::panel::STONE_H) as usize]);
            set_screen_card(vec![0; 3 * ((SW + 6) * (SH + 6)) as usize]);
            for (w, h) in [(1280u32, 720u32), (1920, 1080), (2560, 1440), (3840, 2160)] {
                let (fx, fy, fw, _) = frame_rect(w, h, SW, SH);
                assert_eq!(Some((fx, fy, fw, fw * SH / SW)),
                           ja1front::uirevamp::screen_window_rect(w, h, SW, SH, None), "{w}x{h}");
                let s = (fw / SW) as i32;
                for (gx, gy) in [(0, 0), (319, 199), (160, 100), (17, 183)] {
                    let (wx, wy) = window_of(w, h, gx, gy);
                    assert_eq!((wx, wy), (fx + s * gx + s / 2, fy + s * gy + s / 2), "{w}x{h} ({gx}, {gy})");
                    assert_eq!(pixel_of(w, h, wx, wy), (gx, gy));
                    // Every window pixel of the game pixel's block maps back to it, and the block's middle again.
                    for (dx, dy) in [(0, 0), (s - 1, s - 1)] {
                        let (px, py) = pixel_of(w, h, fx + s * gx + dx, fy + s * gy + dy);
                        assert_eq!(window_of(w, h, px, py), (wx, wy));
                    }
                }
                // Outside: the card frame, the stone, the window corners = no game pixel.
                for (x, y) in [(fx - 1, fy), (fx, fy - 1), (fx + fw as i32, fy + 10), (5, 5), (w as i32 - 1, h as i32 - 1)] {
                    assert_eq!(pixel_of(w, h, x, y), (-1, -1), "{w}x{h} ({x}, {y})");
                }
            }
            // A film keeps the integer-scale fill (no window, the edge pixels clamp as before).
            set_film(true);
            assert_eq!(frame_rect(1920, 1080, SW, SH), (160, 40, 1600, 1000));
            assert_eq!(pixel_of(1920, 1080, 10, 500), (0, 92));
            set_film(false);
        }).join().unwrap();
    }

    #[test]
    fn wm_release_size_settles() {
        // Insert 11524: the openbox drag with no hint gives 1040x410; the rule ends at 826x516 and stays there.
        assert_eq!(shape_fix(1040, 410, SW, SH), Some((826, 516)));
        assert_eq!(shape_fix(826, 516, SW, SH), None);
        assert_eq!(shape_fix(1280, 800, SW, SH), None);
        for w in 320..2000 {
            for h in [200, 317, 410, 777, 1080] {
                if let Some((a, b)) = shape_fix(w, h, SW, SH) {
                    assert_eq!(shape_fix(a, b, SW, SH), None, "{} {} -> {} {}", w, h, a, b);
                }
            }
        }
    }

    #[test]
    fn corners_map_back_at_any_size() {
        for (w, h) in [(1280, 800), (320, 200), (826, 516), (1920, 1080), (1000, 1000), (1040, 410), (1280, 801)] {
            for (x, y) in [(0, 0), (319, 0), (0, 199), (319, 199), (160, 100)] {
                let (wx, wy) = window_of(w, h, x, y);
                assert!(wx >= 0 && wy >= 0 && wx < w as i32 && wy < h as i32);
                assert_eq!(pixel_of(w, h, wx, wy), (x, y), "{}x{}", w, h);
            }
        }
    }

    #[test]
    fn wide_limit_and_warp_keep_the_pointer() {
        // Insert #15513 part 1: on the ui_revamp canvas a band pixel or a map pixel outside the 1.13b view has no limit and no warp target (no window
        // centre); a 1.13b pixel under a limit goes to the canvas place of the limit's edge, and maps back to it.
        let lim: Limit = (40, 20, 200, 150);
        for win in [(1280u32, 720u32), (1920, 1080), (2560, 1440), (3840, 2160)] {
            let wd = ja1front::uirevamp::Wide::of(win, None, (22, 19)).expect("the canvas fits");
            WIDE.with(|c| c.set(Some(wd)));
            let (w, h) = win;
            let (mut band, mut moved) = (0, 0);
            for y in (0..h as i32).step_by(7) {
                for x in (0..w as i32).step_by(7) {
                    let p = pixel_of(w, h, x, y);
                    if p.0 < 0 {
                        // Plan D part 4 (a): a map point outside the 1.13b view has no frame pixel (`game_pixel` gives it).
                        band += 1;
                        assert_eq!(limit_warp(w, h, x, y, lim), None, "{:?} band {} {}", win, x, y);
                        assert_eq!(limited_pixel(w, h, x, y), p);
                        continue;
                    }
                    if let Some((wx, wy)) = limit_warp(w, h, x, y, lim) {
                        moved += 1;
                        assert_eq!(pixel_of(w, h, wx, wy), clamp(lim, p.0, p.1), "{:?} {} {}", win, x, y);
                    }
                }
            }
            assert!(band > 0 && moved > 0, "{:?} band {} moved {}", win, band, moved);
            assert_eq!(window_at(w, h, -1, -1), None);
            WIDE.with(|c| c.set(None));
        }
        // Mod off: the 1.13b limit as before (a pixel off the limit goes to its edge).
        let (wx, wy) = limit_warp(640, 400, 2, 2, lim).expect("1.13b warp");
        assert_eq!(pixel_of(640, 400, wx, wy), (40, 20));
    }

    #[test]
    fn bars_count_as_the_nearest_pixel() {
        assert_eq!(frame_rect(1920, 1080, SW, SH), (96, 0, 1728, 1080));
        assert_eq!(pixel_of(1920, 1080, 0, 500).0, 0);
        assert_eq!(pixel_of(1920, 1080, 1919, 500).0, 319);
        assert_eq!(frame_rect(1000, 1000, SW, SH), (0, 187, 1000, 625));
        assert_eq!(pixel_of(1000, 1000, 500, 0).1, 0);
        assert_eq!(pixel_of(1000, 1000, 500, 999).1, 199);
        assert_eq!(pixel_of(1280, 800, 1279, 799), (319, 199));
    }
}

#[cfg(test)]
pub(crate) mod dos_draw_tests {
    use super::*;

    /// #64 step 3: the DOS mouse mode draws the pointer into the picture at the mouse's game pixel, hot spot first,
    /// at the picture's scale; with the pointer off, the picture stays clean.
    pub(crate) fn the_pointer_is_drawn_into_the_picture(video: &sdl2::VideoSubsystem) {
        DOS_TEST.store(true, std::sync::atomic::Ordering::Relaxed);
        let mut cv = Frame::new(video.window("dos", SW * 2, SH * 2).hidden(), SW, SH).expect("frame");
        let tc = cv.texture_creator();
        let mut tex = tc.create_texture_streaming(sdl2::pixels::PixelFormatEnum::RGB24, SW, SH).expect("texture");
        tex.with_lock(None, |b: &mut [u8], _| b.fill(0)).expect("lock");
        // A 3 x 3 red pointer (colour 1 of the shown palette) with its hot spot in the middle.
        dos_pointers(vec![(vec![1; 9], 3, 3, 1, 1)]);
        let mut pal = [0u8; 768];
        pal[3..6].copy_from_slice(&[255, 0, 0]);
        dos_palette(&pal);
        DOS_CAPTURED.with(|c| c.set(true));
        unsafe { sys::SDL_WarpMouseInWindow(cv.window().raw(), 100 * 2 + 1, 50 * 2 + 1) };
        let at = |cv: &Frame, x: i32, y: i32| {
            let p = cv.read_pixels(Some(Rect::new(x, y, 1, 1)), sdl2::pixels::PixelFormatEnum::RGB24).expect("pixels");
            (p[0], p[1], p[2])
        };
        DOS_CUR.with(|c| c.set((0, true)));
        cv.copy(&tex, None, None).expect("copy");
        let (w, h) = cv.window().size();
        let (mut mx, mut my) = (0, 0);
        unsafe { get_mouse_state(&mut mx, &mut my) };
        assert_eq!(pixel_of(w, h, mx, my), (100, 50), "mouse place");
        // Game pixels 99..101 x 49..51 are red, 102 is not.
        assert_eq!(at(&cv, 99 * 2, 49 * 2), (255, 0, 0));
        assert_eq!(at(&cv, 101 * 2 + 1, 51 * 2 + 1), (255, 0, 0));
        assert_eq!(at(&cv, 102 * 2, 50 * 2), (0, 0, 0));
        // A fade step (fade_show -> blit -> dos_palette) gives the picture a darker palette: the pointer takes it too,
        // as in the original, where the pointer is part of the 8-bit picture under the DAC fade (#64 held point).
        pal[3..6].copy_from_slice(&[128, 0, 0]);
        dos_palette(&pal);
        cv.copy(&tex, None, None).expect("copy");
        assert_eq!(at(&cv, 100 * 2, 50 * 2), (128, 0, 0), "pointer colour after a fade step");
        DOS_CUR.with(|c| c.set((0, false)));
        cv.copy(&tex, None, None).expect("copy");
        assert_eq!(at(&cv, 100 * 2, 50 * 2), (0, 0, 0));
        DOS_CAPTURED.with(|c| c.set(false));
        DOS_PTRS.with(|p| p.borrow_mut().clear());
        DOS_TEST.store(false, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Insert #15423 part 2: the `JA1_INPUT` lines (ja1front::testinput) and the mouse they set.
struct Inj {
    lines: Vec<ja1front::testinput::Line>,
    next: usize,
    /// window pixel and SDL button bits of the scripted mouse
    x: i32,
    y: i32,
    bits: u32,
    /// the frame at which the key mods of the last key line go back to the held ones
    mods_off: Option<u64>,
    /// SDL mod bits of the mod keys that a `kdown` line holds (a `kup` line lets go)
    held: u16,
}

static INJ: std::sync::Mutex<Option<Inj>> = std::sync::Mutex::new(None);

/// True when `JA1_INPUT` drives the window.
pub fn input_on() -> bool {
    INJ.lock().unwrap_or_else(|e| e.into_inner()).is_some()
}

/// The window opens: with `JA1_INPUT=PATH` its lines drive the window, frame by frame of the test clock.
pub fn input_start() {
    let path = std::env::var("JA1_INPUT").ok();
    if path.is_some() && !ja1front::dostime::test_clock() {
        ja1front::elog!("JA1_INPUT needs JA1_TEST_CLOCK=1");
        ja1front::logout::exit(2);
    }
    if ja1front::dostime::test_clock() {
        ja1front::dostime::set_pause_hook(test_tick);
    }
    let Some(path) = path else { return };
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        ja1front::elog!("JA1_INPUT {}: {}", path, e);
        ja1front::logout::exit(2)
    });
    let lines = ja1front::testinput::parse(&text).unwrap_or_else(|e| {
        ja1front::elog!("{}", e);
        ja1front::logout::exit(2)
    });
    ja1front::elog!("input lines {} from {}", lines.len(), path);
    *INJ.lock().unwrap_or_else(|e| e.into_inner()) = Some(Inj { lines, next: 0, x: 0, y: 0, bits: 0, mods_off: None, held: 0 });
}

/// The test clock's audio device (main.rs `virtual_audio_tick`; None = the window has a real one or none).
pub static AUDIO_TICK: std::sync::OnceLock<fn()> = std::sync::OnceLock::new();

/// After each game wait on the test clock: the audio device's buffers that are due, then the input lines.
fn test_tick() {
    if let Some(f) = AUDIO_TICK.get() {
        f();
    }
    input_tick();
}

/// The mouse as the game reads it: `SDL_GetMouseState`, or the scripted mouse under `JA1_INPUT`.
pub unsafe fn get_mouse_state(x: *mut i32, y: *mut i32) -> u32 {
    if let Some(i) = INJ.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        if !x.is_null() {
            *x = i.x;
        }
        if !y.is_null() {
            *y = i.y;
        }
        return i.bits;
    }
    // Insert #15518 rule 3: a button pressed outside the retail screen window is not held for the game.
    sys::SDL_GetMouseState(x, y) & !DROPPED.load(std::sync::atomic::Ordering::Relaxed)
}

/// The mouse now (window pixel x y, SDL button bits): the place of `sdl2::mouse::MouseState` in game code.
#[derive(Clone, Copy, Debug)]
pub struct MouseNow {
    x: i32,
    y: i32,
    bits: u32,
}

impl MouseNow {
    pub fn x(&self) -> i32 {
        self.x
    }
    pub fn y(&self) -> i32 {
        self.y
    }
    pub fn left(&self) -> bool {
        self.bits & 1 != 0
    }
    pub fn middle(&self) -> bool {
        self.bits & 2 != 0
    }
    pub fn right(&self) -> bool {
        self.bits & 4 != 0
    }
}

pub fn mouse_now() -> MouseNow {
    let (mut x, mut y) = (0, 0);
    let bits = unsafe { get_mouse_state(&mut x, &mut y) };
    MouseNow { x, y, bits }
}

/// The game window for scripted events: the one that shows the game picture.
unsafe fn input_window() -> *mut sys::SDL_Window {
    if let Some((_, win, _, _)) = SHOWN.with(|s| s.get()) {
        return win;
    }
    for id in 1..8 {
        let w = sys::SDL_GetWindowFromID(id);
        if !w.is_null() {
            return w;
        }
    }
    std::ptr::null_mut()
}

/// A scripted line button (1 left, 2 right, 4 middle) as an SDL button number.
fn sdl_button(b: u8) -> u8 {
    match b {
        2 => 3,
        4 => 2,
        _ => 1,
    }
}

/// A `wgrab` line waits here (path, frame of the line) for the next present.
static WIN_GRAB: std::sync::Mutex<Option<(String, u64)>> = std::sync::Mutex::new(None);
/// A `slide T` input line not yet taken by the tactical loop (the JA1_SLIDE_TEST check aid with tile T).
static SLIDE_TEST: std::sync::Mutex<Option<i32>> = std::sync::Mutex::new(None);

/// The tile of a pending `slide T` input line (taken once).
pub fn take_slide_test() -> Option<i32> {
    SLIDE_TEST.lock().unwrap_or_else(|e| e.into_inner()).take()
}

impl Frame {
    /// `wgrab`: the window's picture as it is about to show, as an RGB PNG.
    fn win_grab(&self, path: &str, frame: u64) {
        let (w, h) = self.cv.output_size().unwrap_or((0, 0));
        let px = match self.cv.read_pixels(None, sdl2::pixels::PixelFormatEnum::RGB24) {
            Ok(p) => p,
            Err(e) => return ja1front::elog!("input wgrab {}: {}", path, e),
        };
        let write = || -> std::io::Result<()> {
            let f = std::io::BufWriter::new(std::fs::File::create(path)?);
            let mut enc = png::Encoder::new(f, w, h);
            enc.set_color(png::ColorType::Rgb);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header().map_err(std::io::Error::other)?.write_image_data(&px).map_err(std::io::Error::other)
        };
        match write() {
            Ok(()) => ja1front::elog!("input wgrab {} {}x{} at frame {} (line frame {})", path, w, h,
                ja1front::testinput::frame_of(ja1front::dostime::test_ms()), frame),
            Err(e) => ja1front::elog!("input wgrab {}: {}", path, e),
        }
    }
}

/// After each game wait under the test clock: the lines due at this frame go into SDL's event queue.
fn input_tick() {
    let frame = ja1front::testinput::frame_of(ja1front::dostime::test_ms());
    let mut todo = vec![];
    {
        let mut g = INJ.lock().unwrap_or_else(|e| e.into_inner());
        let Some(i) = g.as_mut() else { return };
        if i.mods_off.is_some_and(|f| frame >= f) {
            i.mods_off = None;
            unsafe { sys::SDL_SetModState(std::mem::transmute::<u32, sys::SDL_Keymod>(i.held as u32)) };
        }
        let end = ja1front::testinput::due(&i.lines, i.next, frame);
        todo.extend(i.lines[i.next..end].iter().cloned());
        i.next = end;
    }
    for l in todo {
        unsafe { input_act(frame, &l.act) };
    }
}

/// The SDL mod bits that `kdown` lines hold now.
fn held() -> u16 {
    INJ.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map_or(0, |i| i.held)
}

unsafe fn push(mut ev: sys::SDL_Event) {
    sys::SDL_PushEvent(&mut ev);
}

unsafe fn input_act(frame: u64, act: &ja1front::testinput::Act) {
    use ja1front::testinput::Act;
    use sys::SDL_EventType as T;
    let win = input_window();
    let wid = if win.is_null() { 0 } else { sys::SDL_GetWindowID(win) };
    let (mut w, mut h) = (0, 0);
    if !win.is_null() {
        sys::SDL_GetWindowSize(win, &mut w, &mut h);
    }
    let ts = sys::SDL_GetTicks();
    // Insert #15513 part 1: `wmove` gives a window pixel (`gx` = -1 - window x), so a test reaches the ui_revamp band.
    let mouse_to = |gx: i32, gy: i32| -> (i32, i32, u32) {
        let here = INJ.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map_or((0, 0), |i| (i.x, i.y));
        let (wx, wy) = if gx == ja1front::testinput::HERE {
            here
        } else if gx < 0 {
            (-1 - gx, gy)
        } else {
            window_of(w as u32, h as u32, gx, gy)
        };
        let mut g = INJ.lock().unwrap_or_else(|e| e.into_inner());
        let i = g.as_mut().unwrap();
        let (dx, dy) = (wx - i.x, wy - i.y);
        (i.x, i.y) = (wx, wy);
        let bits = i.bits;
        drop(g);
        if (dx, dy) != (0, 0) {
            let mut ev: sys::SDL_Event = std::mem::zeroed();
            ev.motion = sys::SDL_MouseMotionEvent { type_: T::SDL_MOUSEMOTION as u32, timestamp: ts, windowID: wid, which: 0,
                state: bits, x: wx, y: wy, xrel: dx, yrel: dy };
            push(ev);
        }
        (wx, wy, bits)
    };
    match act {
        Act::Move(gx, gy) => {
            mouse_to(*gx, *gy);
        }
        Act::WinMove(wx, wy) => {
            mouse_to(-1 - *wx, *wy);
        }
        Act::MapMove(vx, vy) => {
            let p = ja1front::uirevamp::GamePx::Map(*vx, *vy);
            let (wx, wy) = window_of_px(w as u32, h as u32, p).unwrap_or((0, 0));
            mouse_to(-1 - wx, wy);
        }
        Act::Down(gx, gy, b) | Act::Up(gx, gy, b) => {
            let down = matches!(act, Act::Down(..));
            let (wx, wy, _) = mouse_to(*gx, *gy);
            let sb = sdl_button(*b);
            {
                let mut g = INJ.lock().unwrap_or_else(|e| e.into_inner());
                let i = g.as_mut().unwrap();
                let bit = 1u32 << (sb - 1);
                i.bits = if down { i.bits | bit } else { i.bits & !bit };
            }
            let mut ev: sys::SDL_Event = std::mem::zeroed();
            ev.button = sys::SDL_MouseButtonEvent {
                type_: if down { T::SDL_MOUSEBUTTONDOWN } else { T::SDL_MOUSEBUTTONUP } as u32, timestamp: ts,
                windowID: wid, which: 0, button: sb, state: down as u8, clicks: 1, padding1: 0, x: wx, y: wy };
            push(ev);
        }
        Act::Wheel(n, mods) => {
            if *mods != 0 {
                let mut m = 0u16;
                for (bit, k) in [(1, sys::SDL_Keymod::KMOD_LSHIFT), (2, sys::SDL_Keymod::KMOD_LCTRL), (4, sys::SDL_Keymod::KMOD_LALT)] {
                    if mods & bit != 0 {
                        m |= k as u16;
                    }
                }
                sys::SDL_SetModState(std::mem::transmute::<u32, sys::SDL_Keymod>((m | held()) as u32));
                INJ.lock().unwrap_or_else(|e| e.into_inner()).as_mut().unwrap().mods_off = Some(frame + 2);
            }
            let (mx, my) = INJ.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map_or((0, 0), |i| (i.x, i.y));
            let mut ev: sys::SDL_Event = std::mem::zeroed();
            ev.wheel.mouseX = mx;
            ev.wheel.mouseY = my;
            ev.wheel.type_ = T::SDL_MOUSEWHEEL as u32;
            ev.wheel.timestamp = ts;
            ev.wheel.windowID = wid;
            ev.wheel.y = *n;
            ev.wheel.preciseY = *n as f32;
            push(ev);
        }
        Act::Key(name, mods) => {
            let cname = std::ffi::CString::new(name.as_str()).unwrap_or_default();
            let sym = sys::SDL_GetKeyFromName(cname.as_ptr());
            if sym == 0 {
                ja1front::elog!("JA1_INPUT: no key {:?}", name);
                ja1front::logout::exit(2);
            }
            let mut m = 0u16;
            for (bit, k) in [(1, sys::SDL_Keymod::KMOD_LSHIFT), (2, sys::SDL_Keymod::KMOD_LCTRL), (4, sys::SDL_Keymod::KMOD_LALT)] {
                if mods & bit != 0 {
                    m |= k as u16;
                }
            }
            let m = m | held();
            sys::SDL_SetModState(std::mem::transmute::<u32, sys::SDL_Keymod>(m as u32));
            INJ.lock().unwrap_or_else(|e| e.into_inner()).as_mut().unwrap().mods_off = Some(frame + 2);
            let keysym = sys::SDL_Keysym { scancode: sys::SDL_GetScancodeFromKey(sym), sym, mod_: m, unused: 0 };
            for (t, st) in [(T::SDL_KEYDOWN, 1u8), (T::SDL_KEYUP, 0u8)] {
                let mut ev: sys::SDL_Event = std::mem::zeroed();
                ev.key = sys::SDL_KeyboardEvent { type_: t as u32, timestamp: ts, windowID: wid, state: st, repeat: 0,
                    padding2: 0, padding3: 0, keysym };
                push(ev);
                if st == 1 && sys::SDL_IsTextInputActive() == sys::SDL_bool::SDL_TRUE && name.chars().count() == 1 && mods & 6 == 0 {
                    let c = name.chars().next().unwrap();
                    let c = if mods & 1 != 0 { c.to_ascii_uppercase() } else { c.to_ascii_lowercase() };
                    let mut te: sys::SDL_Event = std::mem::zeroed();
                    te.text.type_ = T::SDL_TEXTINPUT as u32;
                    te.text.timestamp = ts;
                    te.text.windowID = wid;
                    te.text.text[0] = c as u8 as std::os::raw::c_char;
                    push(te);
                }
            }
        }
        Act::KeyDown(name) | Act::KeyUp(name) => {
            let down = matches!(act, Act::KeyDown(_));
            let (sdl_name, bit) = match name.as_str() {
                "ctrl" => ("Left Ctrl", sys::SDL_Keymod::KMOD_LCTRL as u16),
                "shift" => ("Left Shift", sys::SDL_Keymod::KMOD_LSHIFT as u16),
                "alt" => ("Left Alt", sys::SDL_Keymod::KMOD_LALT as u16),
                n => (n, 0),
            };
            let cname = std::ffi::CString::new(sdl_name).unwrap_or_default();
            let sym = sys::SDL_GetKeyFromName(cname.as_ptr());
            if sym == 0 {
                ja1front::elog!("JA1_INPUT: no key {:?}", name);
                ja1front::logout::exit(2);
            }
            let m = {
                let mut g = INJ.lock().unwrap_or_else(|e| e.into_inner());
                let i = g.as_mut().unwrap();
                i.held = if down { i.held | bit } else { i.held & !bit };
                i.held
            };
            sys::SDL_SetModState(std::mem::transmute::<u32, sys::SDL_Keymod>(m as u32));
            let keysym = sys::SDL_Keysym { scancode: sys::SDL_GetScancodeFromKey(sym), sym, mod_: m, unused: 0 };
            let mut ev: sys::SDL_Event = std::mem::zeroed();
            ev.key = sys::SDL_KeyboardEvent { type_: if down { T::SDL_KEYDOWN } else { T::SDL_KEYUP } as u32, timestamp: ts,
                windowID: wid, state: down as u8, repeat: 0, padding2: 0, padding3: 0, keysym };
            push(ev);
            ja1front::elog!("input {} {} at frame {}", if down { "kdown" } else { "kup" }, name, frame);
        }
        Act::Grab(name) => crate::grab_last(name),
        Act::WinSize(ww, wh) => {
            sys::SDL_SetWindowSize(input_window(), *ww as i32, *wh as i32);
            ja1front::elog!("input wsize {} {} at frame {}", ww, wh, frame);
        }
        Act::WinGrab(name) => *WIN_GRAB.lock().unwrap_or_else(|e| e.into_inner()) = Some((name.clone(), frame)),
        Act::Where => {
            let (x, y) = INJ.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map_or((0, 0), |i| (i.x, i.y));
            let (gx, gy) = pixel_of(w as u32, h as u32, x, y);
            ja1front::elog!("input where at frame {}: window {} {} game {} {}", frame, x, y, gx, gy);
        }
        Act::Slide(t) => {
            *SLIDE_TEST.lock().unwrap_or_else(|e| e.into_inner()) = Some(*t);
            ja1front::elog!("input slide {} at frame {}", t, frame);
        }
        Act::Quit => {
            ja1front::elog!("input quit at frame {}", frame);
            ja1front::logout::exit(0);
        }
    }
}

#[cfg(test)]
mod input_line_tests {
    /// #64 step 2: an input line is "ms x y buttons dx dy", one event per line.
    #[test]
    fn an_input_line_holds_time_place_buttons_and_move() {
        assert_eq!(super::input_line(1234, (160, 99), 3, (-7, 2)), "1234 160 99 3 -7 2\n");
        assert_eq!(super::input_line(0, (-1, -1), 0, (0, 0)), "0 -1 -1 0 0 0\n");
    }

    /// SDL's left, middle, right bits (1, 2, 4) become left 1, right 2, middle 4.
    #[test]
    fn input_buttons_are_left_right_middle() {
        assert_eq!(super::input_buttons(1), 1);
        assert_eq!(super::input_buttons(4), 2);
        assert_eq!(super::input_buttons(2), 4);
        assert_eq!(super::input_buttons(7), 7);
        assert_eq!(super::input_buttons(0), 0);
    }

    /// The frames and the input lines read one clock: it never goes back.
    #[test]
    fn the_record_clock_runs_forward() {
        let a = super::record_ms();
        ja1front::dostime::pause(std::time::Duration::from_millis(15));
        assert!(super::record_ms() >= a + 10);
    }
}

#[cfg(test)]
mod sdl_err_log_tests {
    use super::SdlErrLog;

    #[test]
    fn deduplicates_identical_errors_and_logs_recovery() {
        let mut log = SdlErrLog::new();
        assert_eq!(log.on_err("copy", "target lost").as_deref(), Some("SDL copy: target lost"));
        assert_eq!(log.on_err("copy", "target lost"), None);
        assert_eq!(log.on_err("copy", "target lost"), None);
        // Unrelated healthy operation must not clear the ongoing error or its suppressed count.
        assert_eq!(log.on_ok("texture lock"), None);
        assert_eq!(log.on_err("copy", "target lost"), None);
        // Different error logs with the prior suppressed count.
        assert_eq!(
            log.on_err("copy_desk", "reset").as_deref(),
            Some("SDL copy_desk: reset (3 earlier copy errors suppressed)")
        );
        // Recovery after one failure only (suppressed == 0) clears quietly.
        assert_eq!(log.on_ok("copy_desk"), None);
        // Re-occurring error after recovery logs again.
        assert_eq!(log.on_err("copy", "lost").as_deref(), Some("SDL copy: lost"));
        assert_eq!(log.on_err("copy", "lost"), None);
        assert_eq!(
            log.on_ok("copy").as_deref(),
            Some("SDL copy: recovered after 2 failed frames")
        );
        assert_eq!(log.on_err("copy", "lost").as_deref(), Some("SDL copy: lost"));
    }
}
