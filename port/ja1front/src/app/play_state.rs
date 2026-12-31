use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use sdl2::event::Event;
use sdl2::render::{Texture, TextureCreator};
use sdl2::video::WindowContext;

use ja1front::dostime::Instant;
use ja1front::enter::Entered;
use ja1front::host::Ja1WorldExt;
use ja1front::mapdesk::Desk;
use ja1front::mapui::{guard::GuardScreen, MapUi};
use ja1front::panel::{MarkSocket, PanelData};
use ja1front::play::{Input, Play};
use ja1front::pointer::ButtonHold;
use ja1front::screen::Screen;
use ja1front::strips::StripAction;
use ja1front::uirevamp::{BandCache, MiddleHold, SurfaceId, Wide};

use crate::app::balloons::{guide_balloon, show_balloons};
use crate::app::gfx::{
    fade_show8, feed_audio, pointer_log, pointer_visible, prompt_mouse, streaming_tex,
    world_view, Show, SwitchUi, WindowWaitKey,
};
use crate::app::modals::{question_box, question_loop_under};
use crate::app::play_day::play_day;
use crate::app::play_events::play_events;
use crate::app::play_map::play_map;
use crate::app::play_modals::play_modals;
use crate::app::play_render::play_render;
use crate::app::play_step::play_step;
use crate::frame::{self, Frame};
use crate::{fail, play_frame, SH, SW};

// #98 Insert #15785: the releases (bit 1 = left, 2 = right) of presses that `held_lock` refused; they do not reach the game.
thread_local! { pub(crate) static HELD_EAT: Cell<u8> = const { Cell::new(0) }; }

/// #98 Insert #15785 rule 4: an item waits on the pointer from the strip (1.13b cursor_drop: the original's mouse limit
/// to the strip rows) while the wide canvas is on, so the pointer is free (rule 3) and other presses must be refused.
pub(crate) fn held_lock(w: &ja1front::world::World, map_open: bool) -> bool {
    frame::wide().is_some()
        && !map_open
        && w.update.screen_drawn != 0
        && w.inv.cursor_drop != 0
        && w.held.first().is_some_and(|&b| b != 0)
}

/// #103 guard window (Insert #15093) while it is open: its live state, the tactical canvas under it and that
/// canvas's RGB at the open.
pub(crate) struct GwOpen {
    pub live: ja1front::guardwin::Live,
    pub wide: Wide,
    pub bg: Vec<u8>,
}

/// Insert #15732 B26: how long the zoom message shows (real time).
pub(crate) const ZOOM_MSG_MS: u64 = 1500;

/// #98 Insert #15468 rule 8: a zoom step writes ja1.cfg `map_zoom` (an existing file only; a failed write keeps the
/// zoom for this run).
pub(crate) fn keep_map_zoom(z: u32) {
    // Insert #15732 B26: the game keeps it too (the next save's side file).
    ja1front::daylog::set_zoom(z);
    if let Err(e) = ja1front::config::set_map_zoom_in_file(z) {
        ja1front::elog!("map zoom not kept in ja1.cfg: {}", e);
    }
}

/// #98 Insert #15468 rules 2, 4 + 5: the map zoom one step from the shown canvas `wd` (`closer`: PgDn, Ctrl + wheel
/// up) and the shown view's new corner: kept on the tile under window pixel `at` (Ctrl + wheel) or on the centre tile
/// (a key). None = no step (at a limit: no change, no sound).
pub(crate) fn zoom_step_at(
    win: (u32, u32),
    wd: &Wide,
    closer: bool,
    at: Option<(i32, i32)>,
) -> Option<(u32, (i32, i32))> {
    let n = ja1front::uirevamp::zoom_step(win, wd.z, closer);
    if n == wd.z {
        return None;
    }
    let v = match at {
        Some(p) => ja1front::uirevamp::zoom_keep_pointer(win, wd.z, n, wd.sv, p),
        None => ja1front::uirevamp::zoom_keep_centre(win, n, wd.sv),
    };
    ja1front::elog!("wide zoom {} -> {} shown {} {} tiles {} {}", wd.z, n, v.0, v.1, v.2, v.3);
    Some((n, (v.0, v.1)))
}

impl GwOpen {
    pub(crate) fn cv(&self) -> (i32, i32) {
        (self.wide.l.w, self.wide.l.h)
    }
    /// Window pixel -> canvas pixel (the canvas centred in the window at the wide scale, as `copy_desk` shows it).
    pub(crate) fn canvas_px(&self, win: (u32, u32), x: i32, y: i32) -> (i32, i32) {
        let (ox, oy) = self.wide.origin(win);
        let s = self.wide.s as i32;
        ((x - ox).div_euclid(s), (y - oy).div_euclid(s))
    }
    /// Canvas pixel -> the window pixel in its middle.
    pub(crate) fn window_px(&self, win: (u32, u32), (cx, cy): (i32, i32)) -> (i32, i32) {
        let (ox, oy) = self.wide.origin(win);
        let s = self.wide.s as i32;
        (ox + cx * s + s / 2, oy + cy * s + s / 2)
    }
}

/// What the shown window picture came from (a change draws it again).
pub(crate) type GwKey = (
    Vec<u8>,
    Vec<u8>,
    ja1front::guardwin::Live,
    Option<i32>,
    String,
    Option<GuardScreen>,
);

#[derive(Copy, Clone, Eq, PartialEq)]
pub(crate) enum LoopFlow {
    Next,
    Continue,
    Break,
}

/// How `play_window` ended.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub(crate) enum PlayEnd {
    /// The window closed.
    Closed,
    /// The main menu opens again (the office's Leave, a game end).
    Menu,
    /// #91 restore list: the game starts again from the day files, as "Continue last day in progress?".
    Resume,
}

#[derive(Default)]
pub(crate) struct PassFlags {
    pub open_inv: bool,
    pub open_map: bool,
    pub guard_leave: bool,
    pub start_day: bool,
    // 0 = Enter, 1 = the start button (the argument of ja1_map_start).
    pub start_button: i32,
    pub ask_abort: bool,
    pub ask_quit: bool,
    // Alt+S (true) / Alt+R (false): the quick save keys of the tactical screen.
    pub quick_key: Option<bool>,
    // panel.md "Exit to DOS" (argument 1): yes to Alt-X's question; Quick Save first, then the quit line.
    pub exit_dos: bool,
    pub exit_zero: bool,
    pub map_quit: bool,
    // panel.md "The Control Panel" (F10, `opt`).
    pub open_opt: bool,
    pub open_help: bool,
    // #97 mod menu_bar: a release on MENU opens its list.
    pub open_menu: bool,
    // soldier_update.md "Traverse to a neighbour sector": the popup's corner (T key or the TRAV button).
    pub ask_trav: Option<((i32, i32), bool)>,
    pub polled: bool,
    pub switch_anim: Option<usize>,
}

#[derive(Copy, Clone)]
pub(crate) struct WinPtrs {
    pub cv: *mut Frame,
    pub tx: *mut Texture<'static>,
    pub ev: *mut sdl2::EventPump,
    pub lf: *mut Vec<u8>,
    pub pp: *const [u8; 768],
    pub ep: *mut Entered,
    pub sp: *mut Screen,
    pub plp: *mut Play,
    pub tdp: *mut u64,
    pub ap: *const Option<sdl2::audio::AudioQueue<i16>>,
    pub mp: *const [u8; 768],
}

impl WinPtrs {
    fn null() -> Self {
        Self {
            cv: std::ptr::null_mut(),
            tx: std::ptr::null_mut(),
            ev: std::ptr::null_mut(),
            lf: std::ptr::null_mut(),
            pp: std::ptr::null(),
            ep: std::ptr::null_mut(),
            sp: std::ptr::null_mut(),
            plp: std::ptr::null_mut(),
            tdp: std::ptr::null_mut(),
            ap: std::ptr::null(),
            mp: std::ptr::null(),
        }
    }
}

pub(crate) type DeskLastKey = (
    Vec<u8>,
    usize,
    Option<i32>,
    (i32, i32),
    (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>, i32),
    bool,
    Option<String>,
);

pub(crate) struct PlayWin<'a, 't> {
    pub iso: &'a str,
    pub exe: &'a str,
    pub e: &'a mut Entered,
    pub screen: &'a mut Screen,
    pub tc: &'t TextureCreator<WindowContext>,
    pub sdl: sdl2::Sdl,
    pub canvas: Frame,
    pub events: sdl2::EventPump,
    pub audio: Option<sdl2::audio::AudioQueue<i16>>,
    pub tex: Texture<'t>,
    pub desk_tex: Texture<'t>,
    pub pal: [u8; 768],
    pub title: String,
    pub c0: i32,
    pub r0: i32,
    pub wide_on: bool,
    pub wide_stone: Vec<u8>,
    // Insert #15263 part 2c: the minimap terrain of (sector, tileset).
    pub mini_cache: Option<((u8, u8), Vec<u8>)>,
    pub band_cache: BandCache,
    // Rule 5 step 1: the shown view's first tile and the 1.13b view it last saw (uirevamp::follow).
    pub wide_last: Option<((i32, i32), (i32, i32))>,
    // Insert #15269: the sector of the last shown view (a new one = a sector entry: the whole squad is the focus).
    pub wide_sector: Option<u8>,
    // #98 rule 7 smooth scroll: the running pan (start time, start offset in pixels).
    pub wide_pan: Option<(Instant, (i32, i32))>,
    pub wide_zoom: u32,
    // Insert #15732 B26: the zoom message ("ZOOM N", the message box look on its canvas place) and when it started.
    pub zoom_msg: Option<(u32, Instant)>,
    pub zoom_msg_said: Option<u32>,
    pub zoom_seen: Option<u32>,
    pub zoom_corner: Option<(i32, i32)>,
    pub wide_pick: Option<u32>,
    // Insert #15732 B20: a fade in of the tactical screen (steps, from, to) that waits for the next tactical frame,
    // when the canvas shows it: only that frame has the canvas of the new view (else the 320 x 200 frame showed).
    pub fade_in_due: Option<(i32, i32, i32)>,
    // #103 map desk (Insert #15075): the day map as the desk while ui_revamp is on and the canvas is >= 960 x 540.
    pub desk: Option<Desk>,
    pub desk_ate: bool,
    // #103 map desk rule 6: a SECTOR plate - / + press: the map mode to put back once the map click ended, and the
    // map buttons that the left release ends (the - wood is the map's right button).
    pub desk_mode_back: Option<i32>,
    pub desk_release: Option<i32>,
    pub desk_last: Option<DeskLastKey>,
    pub desk_fonts: Option<Arc<PanelData>>,
    // #103 guard window (Insert #15093): key M opens the guard screen as a window over the tactical canvas while
    // ui_revamp is on and the canvas is >= 960 x 540. Its place stays for the next open (rule 2).
    pub gwin: Option<GwOpen>,
    pub gwin_last_pos: Option<(i32, i32)>,
    pub gwin_art: Option<Vec<u8>>,
    pub gwin_ov: HashMap<i32, Option<(Vec<u8>, [u8; 768])>>,
    pub gwin_last: Option<GwKey>,
    pub to_menu: bool,
    /// #91 restore list: the loop ends and the game starts from the day files.
    pub resume: bool,
    /// #150 quit_save: passes since a close of the window with an aim or a confirm open (0 = none).
    pub closing: u8,
    /// The program ends by Exit to DOS, which asked for its own quick save.
    pub asked_exit: bool,
    pub play: Play,
    pub start: Instant,
    pub drag_keys: Vec<Event>,
    pub drag_drawn: Option<Option<(u8, i32, i32)>>,
    pub ticks_done: u64,
    pub after_guard: bool,
    // Op 345 disarm_ask (combat.md "Disarming an explosive"): the merc-face question box (PANEL_P.PCC) over the
    // tactical screen as last drawn; the game waits for the answer.
    pub last_frame: Vec<u8>,
    pub speed_log: bool,
    pub hover_seen: (i32, u128, bool),
    pub last_blink: Option<u8>,
    pub last_tile: Option<(usize, i16)>,
    pub last_clock: Option<i32>,
    // Clicks and keys wait for the next pass with a tick; they run before that pass's ticks, in order.
    pub inputs: Vec<Input>,
    pub drawn_left: bool,
    pub last_step: Option<u32>,
    // The slot whose stat popup shows while the left button is held (the game stops meanwhile).
    pub held: Option<u8>,
    // Key S (panel.md "Key S: all stat popups"): the slots whose popups show until a key or a mouse button.
    pub stat_keys: Option<Vec<u8>>,
    // Insert #15513 part 3: the stat cards of the last frame on the ui_revamp canvas (stderr only on a change).
    pub stat_said: Vec<String>,
    // #79 Insert #14238 item 10: the mark socket under the mouse since when (real time), and "closed" (a key or a
    // mouse button closed the card; it opens again only on the next socket).
    pub mark_hover: Option<(MarkSocket, Instant)>,
    pub mark_shut: bool,
    pub mark_open: bool,
    // Insert #15263 part 2b: the canvas place of the open mark card is logged once per card.
    pub mark_wide_said: bool,
    pub row_wide_said: bool,
    pub wide_row_said: Option<(usize, i32)>,
    pub wide_clock_said: Option<(i8, i8)>,
    pub wide_marks_said: Option<(Vec<(i32, i32)>, (i32, i32))>,
    pub mark_press: bool,
    // #83 mod enemy_row (Insert #14410): the row is display only for the mouse. Enter / Shift+Enter show one enemy's
    // card + frame: (enemy slot, since when, line written); the enemy of the last Shift+Enter.
    pub row_show: Option<(usize, Instant, bool)>,
    // #97 Insert #14955 (menu_bar + enemy_row): the strip row's socket under the mouse (place, slot, since when), its
    // card shown, and the tile of a left press on a socket (sent at the release).
    pub row_hover: Option<(usize, usize, Instant)>,
    pub row_card: bool,
    pub row_press: Option<i32>,
    // #98 ui_revamp rule 7: the held middle button over the wide map (setup row "Middle").
    pub mid_hold: Option<MiddleHold>,
    pub row_grey_last: Option<usize>,
    // #80 mod hold_hint: the press point and the start of a right hold on the map (real time), the box shown once.
    pub hint_hold: Option<((i32, i32), Instant)>,
    pub hint_shown: bool,
    // Insert #15263 part 2b: the canvas pixel of that press with ui_revamp (the hint box goes there on the canvas).
    pub hint_canvas: Option<(i32, i32)>,
    pub hint_wide_said: bool,
    // #80 mod hold_actions (Insert #14198 todo 6): the mouse motion of the open right hold (window pixels, the sum of
    // the events' relative motion, so a press at a view edge or at the mouse limit still moves).
    pub hold_rel: (i32, i32),
    pub stat_wait: WindowWaitKey,
    // panel.md "The switch view": the slot whose switch view is up (the game is Locked meanwhile).
    pub switch_ui: Option<SwitchUi>,
    pub right_press: Option<(i32, i32)>,
    // cursor.md right step 3.1: the turn's wait for the left button reads only the mouse, so a right release in it ends
    // the hold at the poll with the left button up (Insert #14562: the hold stayed open and the cursor stuck).
    pub hold_right_up: bool,
    pub left_held: bool,
    // #107 event_log: the buttons pressed outside the log window and still down, the last mouse point outside it.
    pub log_hold: u8,
    pub log_last: (i32, i32),
    pub log_kept: bool,
    pub map_press: bool,
    // Insert #15263 part 2c (b): the CROUCH button label last drawn (the log line on a change).
    pub act_label: Option<(&'static str, usize, u8, [u8; 2], u8, u8)>,
    // StripClick 0x54F3C ends in WaitLeftUp or WaitRightUp: the button of that wait, 0 = none.
    pub strip_wait: i32,
    // PressPanelButton 0x35DA4 stops the game until the release, once the pressed face shows.
    pub strip_face_shown: bool,
    // OverviewMouse 0x24630 reads the left button as a level and has no wait of its own: while the button stays down after a
    // press on the overview, each pass acts on the place under the mouse (live in the original, issue #31).
    pub ov_press: bool,
    // A left press in the enemies' turn: 0x141EC skips it, but the button is a level (live, issue #31).
    pub turn_press: bool,
    // Insert #14397 todo 1: the place and time of the last margin move (viewmode::margin_late).
    pub margin_wait: Option<((i32, i32), Instant)>,
    // Bug 12-04 (the maintainer: the pointer stuck between the log and the portrait frame): the pointer came onto the strip beside
    // the map from the event log window. The log covers the map's edge column, so the margin rule counts it as the map.
    pub from_log: bool,
    pub mouse_reads: bool,
    // Check aid (window_turn_win): the cursor tile at each change, `cursor tile T` on stderr.
    pub tile_seen: Option<i32>,
    pub tile_log: bool,
    pub shown_selected: u8,
    pub shown_view: u8,
    // The action of the top-strip button held down (done on release).
    pub strip_action: Option<StripAction>,
    pub strip_hold: Option<ButtonHold>,
    pub map: MapUi,
    // strategic.md "Start the day": the start button of the day loop's map is held down.
    pub start_down: bool,
    pub ptrs: Rc<Cell<WinPtrs>>,
}

impl<'a, 't> PlayWin<'a, 't> {
    #[allow(clippy::too_many_arguments)]
    fn new(
        iso: &'a str,
        exe: &'a str,
        title: &str,
        e: &'a mut Entered,
        screen: &'a mut Screen,
        pal0: &[u8; 768],
        c0: i32,
        r0: i32,
        save_dir: Option<std::path::PathBuf>,
        sdl: sdl2::Sdl,
        mut canvas: Frame,
        events: sdl2::EventPump,
        tc: &'t TextureCreator<WindowContext>,
        from_office: bool,
        quick_start: bool,
    ) -> Self {
        // The palette and the title change when the day loop enters a new sector (world_load.md section 9).
        let pal: [u8; 768] = *pal0;
        let title: String = title.to_string();
        canvas.window_mut().set_title(&title).ok();
        // sound.md "Output": the mix goes to an SDL audio queue (22050 Hz, mono, 16 bits); no audio device: no sound.
        let audio = sdl.audio().and_then(|a| {
            let want = sdl2::audio::AudioSpecDesired {
                freq: Some(ja1front::sound::RATE as i32),
                channels: Some(1),
                samples: Some(512),
            };
            a.open_queue::<i16, _>(None, &want)
        });
        let audio = match audio {
            Ok(q) => {
                q.resume();
                ja1front::elog!("audio on ({} Hz)", q.spec().freq);
                Some(q)
            }
            Err(e) => {
                ja1front::elog!("audio off (no audio device: {})", e);
                None
            }
        };
        let tex = streaming_tex(tc, SW, SH);
        // #98 ui_revamp (Insert #15017 slice 1a, step 1): the canvas texture (size, texture) and the band of the last view.
        let wide_on = ja1front::uirevamp::on();
        let wide_stone = if wide_on {
            ja1front::panel::panel_data(iso, exe)
                .map(|d| d.stone.clone())
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        // #98 Insert #15468 part 2: the map zoom pick (0 = follow the UI scale) and the shown view's corner after a zoom
        // step (taken by the next pass, as a view jump).
        // Rule 8: the env JA1_MAP_ZOOM wins over the ja1.cfg `map_zoom` line (as each option's variable wins).
        // Insert #15732 B26: the zoom of the game (its save's side file, or a zoom step of this run) wins over ja1.cfg.
        let wide_zoom: u32 = std::env::var("JA1_MAP_ZOOM")
            .ok()
            .and_then(|v| v.parse().ok())
            .or_else(ja1front::daylog::zoom)
            .unwrap_or_else(ja1front::config::map_zoom);
        ja1front::elog!("map zoom pick {}", wide_zoom);
        // Insert #15732 B26: the game's zoom as last seen; a load (Quick Restore, Restore Game, the next day's save)
        // that brings another one sets the zoom (a save with none: the zoom stays).
        let zoom_seen = ja1front::daylog::zoom();
        // Rule 1: the setup row's scale; Ctrl + wheel steps it (for this play window).
        let wide_pick = ja1front::uirevamp::picked_scale();
        let desk_tex = streaming_tex(
            tc,
            ja1front::mapdesk::SCREEN.0 as u32,
            ja1front::mapdesk::SCREEN.1 as u32,
        );
        let desk_fonts = if wide_on {
            ja1front::panel::panel_data(iso, exe).ok()
        } else {
            None
        };
        let gwin_art = if wide_on {
            ja1front::guardwin::ok_art(iso, exe).ok()
        } else {
            None
        };
        // Random numbers of play go on from the seed at the end of the sector entry (section 8).
        let mut play = Play::new(e.seed);
        play.host.replay_events.append(&mut e.world.replay_log);
        play.hover_per_tick = 20;
        play.host.voice_later = true;
        ja1front::ctlpanel::put_sound_switches(
            &mut e.world,
            [1, ja1front::music::with(|m| m.on) as u8],
        );
        play.day.save_dir = save_dir;
        ja1front::record::set_game_dir(play.day.save_dir.as_deref());
        // End-of-day screen (section 8): its frames go to this window (the sink is bound before each pass).
        play.host.eod = Some(ja1front::eod::EodHost::new(iso, exe, screen.table0, None));
        // The sunrise screen (section 9 step 3): its frames go to this window (the sink is bound for the day steps).
        play.host.sunrise = Some(ja1front::sunrise::Sunrise::new(iso, exe, screen.table0));
        let start = Instant::now();
        let speed_log = std::env::var("JA1_SPEED_LOG").is_ok_and(|v| v == "1");
        let tile_log = std::env::var_os("JA1_ENEMY_TURN_WIN").is_some();
        let shown_selected = e.world.selected;
        let shown_view = e.world.opt_onscreen;
        // The island map (key M): the picture and its 8-bit palette while it shows.
        let map = ja1front::mapui::MapUi::new(iso, exe, e.seed);
        play.files = Some((iso.to_string(), exe.to_string()));
        play.host.explode = ja1front::explode_dat(iso, exe);
        play.set_exe(exe).unwrap_or_else(|c| fail("JA.EXE", c));
        play.day.tileset = e.tileset;
        // Before the first day start of the run, "Restart this day" goes back to the world as loaded.
        play.day.day_save = Some(e.loaded.clone());
        if from_office {
            // world_load.md sections 11 and 12: a game from the main menu starts at the office (step 2).
            play.left = true;
            play.day.from_office = true;
        }
        if quick_start {
            // world_load.md section 12 "Continue last day in progress?": the day goes on from QUICK.SAV (Quick Restore
            // steps 2..7 with no question). Restart this day and Abort this day take the day files of the save folder.
            match play.continue_day(&mut e.world, iso, exe) {
                Ok(t) => ja1front::elog!(
                    "quick restore day {} sector {} theme {}",
                    e.world.day,
                    e.world.cur_sector,
                    t
                ),
                Err(m) => crate::die(m),
            }
            // #91: smoke window_restore_list compares a pick in the list with USE + Continue.
            ja1front::elog!("continue world {:016x}", crate::app::modals::help_world_sum(&e.world));
            // #83 enemy_row: a load starts the row memory again (Insert #14253 item 2; a restore with a sector move also makes a new Screen).
            screen.enemy_track.reset();
        }
        play.host.sound.live = audio.is_some();
        Self {
            iso,
            exe,
            e,
            screen,
            tc,
            sdl,
            canvas,
            events,
            audio,
            tex,
            desk_tex,
            pal,
            title,
            c0,
            r0,
            wide_on,
            wide_stone,
            mini_cache: None,
            band_cache: BandCache::default(),
            wide_last: None,
            wide_sector: None,
            wide_pan: None,
            wide_zoom,
            zoom_msg: None,
            zoom_msg_said: None,
            zoom_seen,
            zoom_corner: None,
            wide_pick,
            fade_in_due: None,
            desk: None,
            desk_ate: false,
            desk_mode_back: None,
            desk_release: None,
            desk_last: None,
            desk_fonts,
            gwin: None,
            gwin_last_pos: None,
            gwin_art,
            gwin_ov: HashMap::new(),
            gwin_last: None,
            to_menu: false,
            resume: false,
            closing: 0,
            asked_exit: false,
            play,
            start,
            drag_keys: Vec::new(),
            drag_drawn: None,
            ticks_done: 0,
            after_guard: false,
            last_frame: vec![0; (SW * SH) as usize],
            speed_log,
            hover_seen: (-1, 0, false),
            last_blink: None,
            last_tile: None,
            last_clock: None,
            inputs: Vec::new(),
            drawn_left: false,
            last_step: None,
            held: None,
            stat_keys: None,
            stat_said: Vec::new(),
            mark_hover: None,
            mark_shut: false,
            mark_open: false,
            mark_wide_said: false,
            row_wide_said: false,
            wide_row_said: None,
            wide_clock_said: None,
            wide_marks_said: None,
            mark_press: false,
            row_show: None,
            row_hover: None,
            row_card: false,
            row_press: None,
            mid_hold: None,
            row_grey_last: None,
            hint_hold: None,
            hint_shown: false,
            hint_canvas: None,
            hint_wide_said: false,
            hold_rel: (0, 0),
            stat_wait: WindowWaitKey::new(),
            switch_ui: None,
            right_press: None,
            hold_right_up: false,
            left_held: false,
            log_hold: 0,
            log_last: (-1, -1),
            log_kept: false,
            map_press: false,
            act_label: None,
            strip_wait: 0,
            strip_face_shown: false,
            ov_press: false,
            turn_press: false,
            margin_wait: None,
            from_log: false,
            mouse_reads: true,
            tile_seen: None,
            tile_log,
            shown_selected,
            shown_view,
            strip_action: None,
            strip_hold: None,
            map,
            start_down: false,
            ptrs: Rc::new(Cell::new(WinPtrs::null())),
        }
    }

    pub(crate) fn refresh_ptrs(&mut self) {
        self.ptrs.set(WinPtrs {
            cv: &mut self.canvas as *mut Frame,
            tx: &mut self.tex as *mut Texture<'_> as *mut Texture<'static>,
            ev: &mut self.events as *mut sdl2::EventPump,
            lf: &mut self.last_frame as *mut Vec<u8>,
            pp: &self.pal as *const [u8; 768],
            ep: self.e as *mut Entered,
            sp: self.screen as *mut Screen,
            plp: &mut self.play as *mut Play,
            tdp: &mut self.ticks_done as *mut u64,
            ap: &self.audio as *const Option<sdl2::audio::AudioQueue<i16>>,
            mp: &self.map.pal as *const [u8; 768],
        });
    }

    fn clear_host_callbacks(&mut self) {
        self.play.host.fade_win = None;
        self.play.host.scene_win = None;
        self.play.host.balloon_win = None;
        self.play.host.film_win = None;
        self.play.host.popup_win = None;
        self.play.host.disarm_win = None;
        ja1front::question::set_merge_wait(None);
    }
}

pub(crate) fn install_host_callbacks(st: &mut PlayWin<'_, '_>) {
    let start = st.start;
    {
        let ptrs = st.ptrs.clone();
        st.play.host.fade_win = Some(Box::new(move |n: i32, from: i32, to: i32| {
            let p = ptrs.get();
            // SAFETY: as for disarm_win below: the pass runs inside this function's loop.
            // canvas: fade (frame)
            unsafe { fade_show8(&mut *p.cv, &mut *p.tx, &*p.lf, &*p.pp, n, from, to, Show::Canvas) }
        }));
    }
    {
        let ptrs = st.ptrs.clone();
        let (iso_sc, exe_sc) = (st.iso.to_string(), st.exe.to_string());
        st.play.host.scene_win = Some(Box::new(move || {
            let p = ptrs.get();
            // SAFETY: as for disarm_win below: the pass runs inside this function's loop.
            unsafe {
                // The pass holds the state in the library's world: the pictures of the scene need its values.
                let cw = (*p.plp).host.world;
                (*cw).store(&mut (*p.ep).world);
                let pending: Vec<_> = std::mem::take(&mut (*p.plp).host.reactions)
                    .into_iter()
                    .filter_map(|r| r.balloon.map(|b| Some((b, r.how, r.text, r.nat, r.undo, r.marks))))
                    .collect();
                let (c0, r0) = ja1front::enter::view_tile(&(*p.ep).world);
                if !pending.is_empty()
                    && !show_balloons(
                        &iso_sc,
                        &exe_sc,
                        &mut *p.ep,
                        &mut *p.sp,
                        c0,
                        r0,
                        &mut *p.plp,
                        &mut *p.cv,
                        &mut *p.tx,
                        &mut *p.ev,
                        &*p.pp,
                        (*p.ap).as_ref(),
                        start,
                        &mut *p.tdp,
                        pending,
                        false,
                        false,
                    )
                {
                    (*p.plp).host.scene_closed = true;
                    return;
                }
                // A right click on a balloon keeps the old view: the pass goes on with it.
                let v = world_view(&(*p.ep).world);
                ((*cw).view_x, (*cw).view_y, (*cw).show_timer, (*cw).view_tile) =
                    (v.view_x, v.view_y, v.show_timer, v.view_tile);
                ((*cw).spotted, (*cw).focus_slot, (*cw).focus_last, (*cw).shown_slot) =
                    (v.spotted, v.focus_slot, v.focus_last, v.shown_slot);
                let (c0, r0) = ja1front::enter::view_tile(&(*p.ep).world);
                for (op, a) in std::mem::take(&mut (*p.plp).host.guide_said) {
                    let idx = play_frame(&iso_sc, &exe_sc, &mut *p.ep, &mut *p.sp, c0, r0, &mut *p.plp, false);
                    if !guide_balloon(
                        &iso_sc,
                        &exe_sc,
                        op,
                        &a,
                        ja1front::ctlpanel::sub_byte((*p.ep).world.update.opt_step_text),
                        &idx,
                        true,
                        &*p.pp,
                        &mut *p.cv,
                        &mut *p.tx,
                        &mut *p.ev,
                    ) {
                        (*p.plp).host.scene_closed = true;
                        return;
                    }
                }
                // RedrawChoice before FadePalette?: the fade shows the state of this moment.
                *p.lf = play_frame(&iso_sc, &exe_sc, &mut *p.ep, &mut *p.sp, c0, r0, &mut *p.plp, false);
                *p.tdp = ja1front::dostime::game_ticks(start.elapsed());
            }
        }));
    }
    {
        let ptrs = st.ptrs.clone();
        let (iso_b, exe_b) = (st.iso.to_string(), st.exe.to_string());
        st.play.host.balloon_win = Some(Box::new(move || {
            let p = ptrs.get();
            // SAFETY: as for disarm_win below: the pass runs inside this function's loop.
            unsafe {
                // ShowMercMessage? 0x299B8 waits inside the call: the picture shows the state of this moment, and a
                // right click keeps the old view for the rest of the pass.
                let cw = (*p.plp).host.world;
                (*cw).store(&mut (*p.ep).world);
                let pending: Vec<_> = std::mem::take(&mut (*p.plp).host.reactions)
                    .into_iter()
                    .filter_map(|r| r.balloon.map(|b| Some((b, r.how, r.text, r.nat, r.undo, r.marks))))
                    .collect();
                // The slide of a balloon's view move plays after the balloon (and after the pass).
                for sl in pending
                    .iter()
                    .flatten()
                    .filter_map(|b| b.4.as_ref().and_then(|u| u.slide))
                {
                    ja1front::focus::hold_slide(&sl);
                }
                let (c0, r0) = ja1front::enter::view_tile(&(*p.ep).world);
                let mut td = ja1front::dostime::game_ticks(start.elapsed());
                if !show_balloons(
                    &iso_b,
                    &exe_b,
                    &mut *p.ep,
                    &mut *p.sp,
                    c0,
                    r0,
                    &mut *p.plp,
                    &mut *p.cv,
                    &mut *p.tx,
                    &mut *p.ev,
                    &*p.pp,
                    (*p.ap).as_ref(),
                    start,
                    &mut td,
                    pending,
                    true,
                    true,
                ) {
                    (*p.plp).host.scene_closed = true;
                }
                let v = world_view(&(*p.ep).world);
                ja1front::elog!("balloon in pass view {} {}", v.view_x, v.view_y);
                ((*cw).view_x, (*cw).view_y, (*cw).show_timer, (*cw).view_tile) =
                    (v.view_x, v.view_y, v.show_timer, v.view_tile);
                ((*cw).spotted, (*cw).focus_slot, (*cw).focus_last, (*cw).shown_slot) =
                    (v.spotted, v.focus_slot, v.focus_last, v.shown_slot);
                *p.lf = play_frame(&iso_b, &exe_b, &mut *p.ep, &mut *p.sp, c0, r0, &mut *p.plp, false);
            }
        }));
    }
    // #14168: PlayDoorFx 0x3B03C plays the door films inside the door's move, before the sight update and a
    // merc's bark of the same pass: the window plays them at op 210 over the screen as last drawn (the view of
    // that moment), the cue sound mixed with the frames. The game ticks of the films pass with no game timer.
    {
        let ptrs = st.ptrs.clone();
        st.play.host.film_win = Some(Box::new(move || {
            let p = ptrs.get();
            // SAFETY: as for disarm_win below: the pass runs inside this function's loop.
            unsafe {
                let films = std::mem::take(&mut (*p.plp).host.door_films);
                let begin = Instant::now();
                let mut mixed = ja1front::dostime::game_ticks(start.elapsed());
                let sound = &mut (*p.plp).host.sound as *mut ja1front::sound::Sound;
                if !crate::app::balloons::door_films_show(
                    &mut *p.cv,
                    &mut *p.tx,
                    &mut *p.ev,
                    &*p.pp,
                    &mut *p.lf,
                    &films,
                    || {
                        let now = ja1front::dostime::game_ticks(start.elapsed());
                        if now > mixed {
                            (*sound).pass((now - mixed) as u32);
                            mixed = now;
                            feed_audio((*p.ap).as_ref(), &mut *sound);
                        }
                    },
                ) {
                    (*p.plp).host.scene_closed = true;
                }
                *p.tdp += ja1front::dostime::game_ticks(begin.elapsed());
            }
        }));
    }
    // #14168: LoadPopups? 0x288DC shows the drown / injection picture inside the call: the window shows it at op 71
    // over the state of that moment (as balloon_win), before a later bark of the same pass.
    {
        let ptrs = st.ptrs.clone();
        let (iso_p, exe_p) = (st.iso.to_string(), st.exe.to_string());
        st.play.host.popup_win = Some(Box::new(move || {
            let p = ptrs.get();
            // SAFETY: as for disarm_win below: the pass runs inside this function's loop.
            unsafe {
                let pops = std::mem::take(&mut (*p.plp).host.popups);
                ja1front::elog!("window popup in pass");
                let begin = Instant::now();
                let cw = (*p.plp).host.world;
                (*cw).store(&mut (*p.ep).world);
                let (c0, r0) = ja1front::enter::view_tile(&(*p.ep).world);
                let base = play_frame(&iso_p, &exe_p, &mut *p.ep, &mut *p.sp, c0, r0, &mut *p.plp, false);
                if !crate::app::balloons::anim_popups_show(
                    &mut *p.cv,
                    &mut *p.tx,
                    &mut *p.ev,
                    &*p.pp,
                    &exe_p,
                    &base,
                    &pops,
                ) {
                    (*p.plp).host.scene_closed = true;
                }
                *p.lf = base;
                *p.tdp += ja1front::dostime::game_ticks(begin.elapsed());
            }
        }));
    }
    {
        let ptrs = st.ptrs.clone();
        let (iso_s, exe_s) = (st.iso.to_string(), st.exe.to_string());
        st.play.host.disarm_win = Some(Box::new(move |text: &[u8], prof: u8, nick: &[u8]| -> bool {
            let p = ptrs.get();
            // SAFETY: the pass runs inside this function's loop; canvas, texture, events, frame and palette live
            // until it returns, and nothing else uses them during the pass.
            unsafe {
                // #36 B: the trap bark (op 54 merc_message 0x13) comes from combat.md "Disarming an explosive"
                // step 4, before the ask, and the original shows its balloon before the box. The front-end plays a
                // pass's balloons after the pass, so show the ones this pass queued before the box opens.
                let pending: Vec<_> = std::mem::take(&mut (*p.plp).host.reactions)
                    .into_iter()
                    .filter_map(|r| r.balloon.map(|b| Some((b, r.how, r.text, r.nat, r.undo, r.marks))))
                    .collect();
                if !pending.is_empty() {
                    let (c0, r0) = ja1front::enter::view_tile(&(*p.ep).world);
                    if !show_balloons(
                        &iso_s,
                        &exe_s,
                        &mut *p.ep,
                        &mut *p.sp,
                        c0,
                        r0,
                        &mut *p.plp,
                        &mut *p.cv,
                        &mut *p.tx,
                        &mut *p.ev,
                        &*p.pp,
                        (*p.ap).as_ref(),
                        start,
                        &mut *p.tdp,
                        pending,
                        false,
                        false,
                    ) {
                        return false;
                    }
                    let (c0, r0) = ja1front::enter::view_tile(&(*p.ep).world);
                    // The box's saved background is the screen just after the balloon.
                    *p.lf = play_frame(&iso_s, &exe_s, &mut *p.ep, &mut *p.sp, c0, r0, &mut *p.plp, false);
                }
                let imgs = ja1front::question::face_screens_chance(
                    &iso_s,
                    &exe_s,
                    text,
                    prof,
                    nick,
                    "PANEL_P.PCC",
                    &*p.lf,
                    (*p.plp).host.disarm_chance,
                )
                .unwrap_or_else(|c| fail("question box", c));
                ja1front::elog!("window disarm asks (profile {})", prof);
                // #36 B: YesNoPrompt 0x28C84 calls ShowMouse (0x673AC) before its wait, so the game pointer shows
                // in the box; the tactical map hides the system pointer (the tile cursor shows the mouse there).
                pointer_visible(true);
                prompt_mouse(&*p.cv, &*p.ev, ja1front::ctlpanel::subtitles(&(*p.ep).world));
                // Plan D part 2 (#98 Insert #15658): the box screens are drawn over the last frame, so that frame is
                // the picture under the box (on the ui_revamp canvas the box is a card and draws once).
                let under = (*p.lf).clone();
                let yes = question_loop_under(&mut *p.cv, &mut *p.tx, &mut *p.ev, &imgs, &*p.pp, None, Some(&under));
                frame::remove_wide_card(SurfaceId::Question);
                yes
            }
        }));
    }
    // MergeItemsPrompt 0x4AA26 on the inventory and assignment screens: asked inside the library's press.
    {
        let ptrs = st.ptrs.clone();
        let (miso, mexe) = (st.iso.to_string(), st.exe.to_string());
        ja1front::question::set_merge_wait(Some(Box::new(move |base, items, on_map| -> bool {
            let p = ptrs.get();
            ja1front::elog!("merge asks");
            let label = ja1front::question::merge_label_shown();
            if let Some((c, t)) = &label {
                ja1front::elog!("merge chance {} shown {}", c, String::from_utf8_lossy(t));
            }
            let imgs = ja1front::question::merge_screens(
                &miso,
                &mexe,
                base,
                &items,
                label.as_ref().map(|l| &l.1[..]),
            )
            .unwrap_or_else(|c| fail("question box", c));
            // SAFETY: the press runs inside play_window, and nothing else uses these meanwhile (as for guide_ask).
            unsafe {
                let pal = if on_map { *p.mp } else { *p.pp };
                let yes = question_box(&mut *p.cv, &mut *p.tx, &mut *p.ev, &imgs, &pal);
                ja1front::elog!("merge answer {}", yes as i32);
                yes
            }
        })));
    }
}

/// Play in the window `g`; returns how it ended.
#[allow(clippy::too_many_arguments)]
pub(crate) fn play_window(
    iso: &str,
    exe: &str,
    title: &str,
    e: &mut Entered,
    screen: &mut Screen,
    pal0: &[u8; 768],
    c0: i32,
    r0: i32,
    save_dir: Option<std::path::PathBuf>,
    g: crate::app::gfx::Gfx,
    from_office: bool,
    quick_start: bool,
) -> (PlayEnd, crate::app::gfx::Gfx) {
    let crate::app::gfx::Gfx {
        sdl,
        canvas,
        events,
        music,
    } = g;
    let tc = canvas.texture_creator();
    let mut st = PlayWin::new(
        iso,
        exe,
        title,
        e,
        screen,
        pal0,
        c0,
        r0,
        save_dir,
        sdl,
        canvas,
        events,
        &tc,
        from_office,
        quick_start,
    );
    st.refresh_ptrs();
    install_host_callbacks(&mut st);
    // SAFETY: `st` stays in its place until the loop ends; exit_flush below.
    unsafe { ja1front::events::window_log(&mut st.play.host.ev) };

    'outer: loop {
        feed_audio(st.audio.as_ref(), &mut st.play.host.sound);
        let mut pass = PassFlags::default();
        match play_events(&mut st, &mut pass) {
            LoopFlow::Next => {}
            LoopFlow::Continue => continue 'outer,
            LoopFlow::Break => break 'outer,
        }
        match play_modals(&mut st, &mut pass) {
            LoopFlow::Next => {}
            LoopFlow::Continue => continue 'outer,
            LoopFlow::Break => break 'outer,
        }
        match play_day(&mut st, &mut pass) {
            LoopFlow::Next => {}
            LoopFlow::Continue => continue 'outer,
            LoopFlow::Break => break 'outer,
        }
        match play_map(&mut st, &mut pass) {
            LoopFlow::Next => {}
            LoopFlow::Continue => continue 'outer,
            LoopFlow::Break => break 'outer,
        }
        match play_step(&mut st, &mut pass) {
            LoopFlow::Next => {}
            LoopFlow::Continue => continue 'outer,
            LoopFlow::Break => break 'outer,
        }
        match play_render(&mut st, &pass) {
            LoopFlow::Next => {}
            LoopFlow::Continue => continue 'outer,
            LoopFlow::Break => break 'outer,
        }
    }

    if ja1front::exitsave::quit_on() && !(st.to_menu || st.resume || st.asked_exit) {
        ja1front::exitsave::quit_save(&mut st.play, &mut st.e.world);
    }
    ja1front::events::exit_flush(0);
    st.clear_host_callbacks();
    let PlayWin {
        sdl,
        canvas,
        events,
        tex,
        desk_tex,
        to_menu,
        resume,
        ..
    } = st;
    drop(tex);
    drop(desk_tex);
    frame::set_wide_src(None);
    ja1front::eventlog::set_hole(None);
    pointer_log(false);
    (
        match (resume, to_menu) {
            (true, _) => PlayEnd::Resume,
            (_, true) => PlayEnd::Menu,
            _ => PlayEnd::Closed,
        },
        crate::app::gfx::Gfx {
            sdl,
            canvas,
            events,
            music,
        },
    )
}
