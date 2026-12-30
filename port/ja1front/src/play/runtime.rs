use crate::host::Ja1World;
use crate::invscreen::{can_open, InvInput, InvScreen};
use crate::soldier::REC;
use crate::world::World;
use super::host::*;
use super::session::Session;

/// Section 8 "Choose a merc": merc k (0..7) can be chosen when +0x182 != 0, +0x138 != 0, s8 +0x183 > 0 and
/// +0x188 = 0.
/// SelectMerc 0x1148C with the end of its code at 0x116E2: when it takes the open order (+0x16D) of the merc it leaves,
/// the "cont" goes too.
/// The Fast Fire switch (Control Panel switch 13) for the cursor's Hover.
pub(super) fn fast_fire_on(w: &World) -> bool {
    crate::ctlpanel::get(w, 13) != 0
}

/// Ctrl+F (0x13BA3): NewTurn runs only with no merc selected (selected >= 8).
pub(super) fn ctrl_f_runs(selected: u8) -> bool {
    !(selected < 8)
}

/// Enter (TacticalKeyHandler case 0x0D): NextEnemy only with a selected merc, in a fight, with screen_drawn != 0.
pub(super) fn enter_runs(selected: u8, combat: u8, screen_drawn: u8) -> bool {
    !(selected >= 8 || combat == 0 || screen_drawn == 0)
}

/// The hover steps of a pass: one (the script's rule, `per_tick` = 0) or `per_tick` for each 10 ms tick of the pass,
/// at least one (the original's loop makes ~20 passes per tick at cycles=max, see Play::hover_per_tick).
pub(super) fn hover_steps(per_tick: u32, ticks: u32) -> u32 {
    if per_tick == 0 { 1 } else { (per_tick * ticks).max(1) }
}

/// The walk-end detector click (MoveMercTo 0x1C7A8) opens its confirm wait only for the selected merc (the confirm
/// is the selected merc's cursor) and only while no other wait is open.
pub(super) fn detector_wait_opens(slot: i32, selected: u8, wait_open: bool) -> bool {
    slot == selected as i32 && !wait_open
}

/// Key X (TacticalKeyHandler case 0x58): a selected merc (< 8), and in a fight only with screen_drawn != 0.
pub(super) fn swap_runs(selected: u8, combat: u8, screen_drawn: u8) -> bool {
    !(selected >= 8 || (combat != 0 && screen_drawn == 0))
}

/// StripClick 0x54F3C: a left press of a merc on the map with hp above 14 takes the pointer shape of the held item.
pub(super) fn strip_press_shapes(right: bool, in_play: u8, hp: i8) -> bool {
    !right && in_play != 0 && hp > 14
}

/// Debug key Ctrl+T (cursor.md "Debug keys (level 4)"): after the teleport, NextTurn runs only in a turn-based round.
pub(super) fn ctrl_t_next_turn(turn_moves: u8) -> bool {
    turn_moves != 0
}

pub(super) fn choose_merc_slots(s: &mut Session, sm: &mut crate::slotmouse::SlotMouse, k: usize, alt: bool) {
    let before = open_orders(&s.w.soldiers);
    s.choose_merc(k, alt);
    if order_taken(&before, &open_orders(&s.w.soldiers)) {
        sm.cont = crate::slotmouse::NONE;
    }
}

/// The story scene of the finder in slot `k` starts only for a soldier slot (< 0x40) whose health (s8 +0x183) is 15
/// or more (the test of 0x92DE3 in the tactical loop).
pub(super) fn finder_fit(soldiers: &[u8], k: usize) -> bool {
    k < 0x40 && (soldiers[k * 512 + 0x183] as i8) >= 15
}

/// The inventory screen after an op 344 pick-up (`info`, CursorItemToSoldier 0x54EC8) opens with the cursor item's
/// info box; a strip click (op 349 inv_open) also sets `inv` but not `info`.
pub(super) fn pick_shows_info(info: bool, inv: Option<i32>) -> bool {
    info && inv.is_some()
}

/// The (picked, quiet) of the screen after an op 344 pick-up: `picked` = pick_shows_info (the library's info flag and
/// the mouse limit of cursor_after); Insert #14242 mod `quiet_pickup`: `quiet` = that screen opens without the item's
/// voice and info box. The switch changes `quiet` only, never `picked`.
pub(super) fn pick_modes(info: bool, inv: Option<i32>, switch_on: bool) -> (bool, bool) {
    let picked = pick_shows_info(info, inv);
    (picked, picked && switch_on)
}

/// The `quiet_pickup` switch (JA1_QUIET_PICKUP, ja1.cfg; default on).
pub fn quiet_pickup_on() -> bool {
    crate::config::on(crate::config::QUIET_PICKUP)
}

/// The open order byte (+0x16D) of the 8 team slots.
/// Insert #15143 part 2c: note soldier record `k`'s start-of-day progress row after merc_join (k < 0 = no join).
pub(super) unsafe fn note_join_row(w: &Ja1World, k: i32) {
    if k < 0 || k >= 8 || w.soldiers.is_null() || w.stat_progress.is_null() {
        return;
    }
    let r = std::slice::from_raw_parts(w.soldiers.add(k as usize * 512), 512);
    crate::progview::note_join(r, std::slice::from_raw_parts(w.stat_progress, 8 * 0x12));
}

pub(super) fn open_orders(soldiers: &[u8]) -> Vec<u8> {
    (0..8).map(|j| soldiers[j * crate::soldier::REC + 0x16D]).collect()
}

/// True when a merc had an open order `before` and has none `after` (SelectMerc 0x1148C took it at 0x116E2).
pub(super) fn order_taken(before: &[u8], after: &[u8]) -> bool {
    before.iter().zip(after).any(|(a, b)| *a != 0 && *b == 0)
}

pub fn can_choose(soldiers: &[u8], k: usize) -> bool {
    use crate::soldier::REC;
    if k >= 8 {
        return false;
    }
    let r = &soldiers[k * REC..(k + 1) * REC];
    r[0x182] != 0 && r[0x138] != 0 && (r[0x183] as i8) > 0 && r[0x188] == 0
}

/// Insert #14170 + #14362: the inputs of a middle click on face k (qol_keys on): select + centre (Portrait first), or
/// with middle_click `centre` the centre alone (selected merc, cursor mode and panel stay).
/// Insert #14733 part 1: the select is the Alt press (SelectMerc force = 1, as Alt + 1..8). A plain face press on a
/// merc off the view only moves the view to them (SelectMerc steps 4..7, select.md) and a second press selects; the
/// middle click must select at the first press. The face of the merc who is selected already gets the centre only.
pub fn middle_face_inputs(k: u8, centre_only: bool, selected: u8) -> Vec<Input> {
    if centre_only || k == selected {
        vec![Input::Centre(k)]
    } else {
        vec![Input::Portrait(k, true), Input::Centre(k)]
    }
}

/// One input of a play pass (section 8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    /// A left click on tile `tile` with the Shift / Alt keys at that moment.
    Click { tile: i32, shift: bool, alt: bool },
    /// A left press on tile `tile` dragged before its release so far that it points at the sector edge `dir` (10
    /// north, 11 east, 12 south, 13 west; cursor.md "Drag to an edge"). With result 1 play stops at once and the
    /// caller runs `traverse_move`.
    Drag { tile: i32, dir: i32, shift: bool, alt: bool },
    /// The release of a left press on `tile` during which the right button came (cursor.md "ALL-move"): the walk
    /// with the squad.
    AllMove { tile: i32, shift: bool, alt: bool },
    /// A right click on tile `tile` (press and release, no drag, no left button): a hold of one poll.
    RClick { tile: i32, shift: bool, alt: bool },
    /// The right button goes down on tile `tile` with the mouse at y (cursor.md "Clicks": the hold starts).
    RHold { tile: i32, shift: bool, alt: bool, y: i32 },
    /// One mouse poll while the right button is held (the hold ends when `right` is false).
    Poll { left: bool, right: bool, y: i32 },
    /// #80 mod hold_actions: the release of a right hold moved Right (the posture with no question).
    HoldRight { y: i32 },
    /// #80 mod hold_actions: the hold's release moved Up (the tile's context action).
    HoldUp { y: i32 },
    /// Key Escape: answers an open aim or confirm; else it stops the selected merc (section 8 "Quit").
    Escape,
    /// Space: the next merc (NextMerc? 0x1315C).
    NextMerc,
    /// Enter: the view on the next enemy in sight (NextEnemy 0x3F7C8).
    NextEnemy,
    /// X: swap places with the merc at the mouse tile (SwapPlaces 0x40568).
    Swap,
    /// B, mod burst (Insert #16242 part 4): an Uzi in the hand fires single or burst; another hand = the marks key (#79).
    Burst,
    /// `+` `-` `.` `,`: music or sound volume up / down (sound::volume_key).
    Volume(u8),
    /// V: the version text as a status message (TacticalKeyHandler case V 0x13B94: StatusMessage 0x90334).
    Version,
    /// An arrow key (scan code 0x48 up, 0x4B left, 0x4D right, 0x50 down): the view scroll (viewmode::Scroll).
    Arrow(u8),
    /// Ctrl+F with no merc selected: the player's turn starts now (TacticalKeyHandler 0x13BA3).
    ForceTurn,
    /// Key D: end turn.
    EndTurn,
    /// Key 1..8: merc 0..7 (Alt held).
    Merc(u8, bool),
    /// A left click on the face of slot 0..7 (Alt held).
    Portrait(u8, bool),
    /// The mouse over the face of slot 0..7 (0xFF: off the faces).
    Face(u8),
    /// Key C: time compression on / off (turns.md "Time compression").
    Compress,
    /// Key F9: the "sees enemies" line on / off (panel.md "Tactical messages").
    SeesLine,
    /// Any other key or mouse button press of the window: only turns time compression off (while it is on).
    Other,
    /// Key A (or the abort button) answered Y to "ABORT this day?", then `restart` = the answer to "RESTART this
    /// day?" (section 8 "Abort or restart the day"): play stops at once.
    Abort { restart: bool },
    /// The traverse popup's pick (soldier_update.md "Traverse to a neighbour sector"): 10 north, 11 east, 12 south,
    /// 13 west. With result 1 play stops at once and the caller runs `traverse_move`.
    Traverse(i32),
    /// panel.md "Clicks on the bottom strip": a left (or right) press at strip x `x` (mouse y 182..198), Ctrl held.
    Strip { x: i32, y: i32, right: bool, ctrl: bool },
    /// #98 ui_revamp action bar DRINK (0) / CAMO (1): the inventory screen's mouth / body click for the selected merc
    /// with the canteen / kit from its entry (`ja1_act_item`), between passes as a strip press.
    ActItem(i32),
    /// Insert #14170 (qol_keys): after a middle click on portrait k (sent as Portrait(k) first), the view centres on
    /// the merc.
    Centre(u8),
    /// #83 mod enemy_row (Insert #14253 item 4): a left click on an enemy socket; the view centres on the tile (the
    /// enemy's tile when in sight, its last known tile when grey). Nothing else.
    ViewTo(i32),
    /// panel.md "View modes": key 1 PgUp, 2 PgDn, 3 Insert, 4 Tab (run after the pass's other inputs).
    View(u8),
    /// panel.md "Pause (key P) and the clock": key P.
    Pause,
    /// cursor.md "Tile popups": key Z (the popup of the mouse tile).
    Popup,
    /// panel.md "Say it again (key L)": the last quote's text again.
    SayAgain,
    /// cursor.md "Debug keys (level 4)": a key code of debugkeys.
    Debug(u16),
}

impl Input {
    /// An input of the mouse part of TacticalKeyHandler (0x141EC on); the rest are keys.
    pub(super) fn is_mouse(&self) -> bool {
        matches!(self, Input::Click { .. } | Input::RClick { .. } | Input::Drag { .. } | Input::AllMove { .. } | Input::RHold { .. }
            | Input::Poll { .. } | Input::HoldRight { .. } | Input::HoldUp { .. } | Input::Portrait(..) | Input::Face(..) | Input::Strip { .. } | Input::Centre(..) | Input::ViewTo(..))
    }
}

/// cursor.md "Drag to an edge": the loop state of AllMoveTraverse? 0x1CFEC + the keys of the press and the last point.
/// #92 Insert #15217: the warning count of Play and of the view text (enter.rs view_texts).
pub(super) fn warn_set(field: &mut usize, n: usize) {
    *field = n;
    crate::enter::turn_warn_text(n);
}

/// Insert #15649 part 2 T1: whether a merc with AP left `ap` and reserve `reserve` (+0xEF, signed) can still act for
/// turn_warn: his AP pays the cheapest `step` or a `shot` (0 = no weapon). `keep` = turn_warn_reserve KEEP: the AP
/// above the reserve must pay it. A reserve below 0 never draws the AP number red (panel.rs: red when ap < reserve),
/// so it keeps nothing.
pub fn can_act(ap: i32, reserve: i32, step: i32, shot: i32, keep: bool) -> bool {
    let ap = if keep { ap - reserve.max(0) } else { ap };
    ap >= step || (shot > 0 && ap >= shot)
}

/// Insert #15649 part 2 T2: turn_warn (on) and turn_warn_reserve (true = KEEP), live switches (the H card MODS rows
/// flip them; the first read takes JA1_TURN_WARN / JA1_TURN_WARN_RESERVE, the file values).
pub fn turn_warn_switches() -> (bool, bool) {
    (crate::config::on(crate::config::TURN_WARN), crate::config::val(crate::config::TURN_WARN_RESERVE) == 0)
}

/// #92 Insert #15217: the inputs that clear the turn warning (every order but the end-turn order itself).
pub(super) fn turn_warn_clears(i: &Input) -> bool {
    !matches!(i, Input::EndTurn | Input::Poll { .. } | Input::HoldRight { .. } | Input::HoldUp { .. } | Input::Volume(_)
        | Input::Version | Input::Face(_) | Input::Arrow(_) | Input::Centre(_) | Input::ViewTo(_) | Input::View(_)
        | Input::SeesLine | Input::Pause | Input::SayAgain)
}

#[derive(Clone, Copy, Debug)]
pub struct EdgeDrag {
    pub loop_: crate::drag::Drag,
    pub shift: bool,
    pub alt: bool,
    /// The mouse point of the last poll.
    pub at: (i32, i32),
}

/// The drag loop's calls on the running game.
struct DragHost<'a, 'b> {
    s: &'a mut Session<'b>,
    refused: bool,
}

impl crate::drag::Host for DragHost<'_, '_> {
    fn edge(&mut self, dir: u8) -> bool {
        self.s.traverse_edge(dir as i32) != 0
    }
    fn redraw(&mut self, _value: u8, _x: i32, _y: i32) {}
    fn refuse(&mut self) {
        self.refused = true;
    }
}

/// The play loop's state (section 8): the host, whether the sector was left, the count of passes.
pub struct Play {
    pub host: PlayHost,
    /// The 8-bit sum of a pass's results (loop head, frame, update end, leave tests) was != 0: the sector was
    /// left, no more passes run.
    pub left: bool,
    /// The sector ended in the pass of a pick-up whose inventory screen is still to run: the leave path waits for
    /// it (`leave_late`).
    pub leave_held: bool,
    pub passes: u64,
    /// The inventory screen's blink byte (kept between drawings) and the last frame it showed.
    pub inv_blink: u8,
    pub inv_last: Option<Vec<u8>>,
    /// The script's last message box text (JA1_MSG_PNG); a script line `msgbox TEXT` per box.
    pub last_box: Option<String>,
    /// The script's last battle box (JA1_BATTLE_PNG): sector, (enemies, guards, tappers), kind.
    pub last_battle: Option<(i32, (u8, u8, u8), i32)>,
    /// strategic.md "The battle show", At the end of a sector: the last box came after the Leave path's fade
    /// out (black palette: nothing of it shows).
    pub last_battle_dark: bool,
    /// The stat popups of key S when the script's last line is `statkey` (JA1_STATS_PNG).
    pub stat_shown: Option<Vec<u8>>,
    /// The script's open Control Panel (`opt` lines) and the drawing steps of the last one (JA1_PANEL_PNG).
    pub ctl: Option<crate::ctlpanel::Panel>,
    pub ctl_log: Option<Vec<crate::ctlpanel::Draw>>,
    /// The script's last speech balloon (soldier record, quote) for JA1_BALLOON_PNG.
    pub last_balloon: Option<(Vec<u8>, i32, String, bool)>,
    /// The script's last speech balloon was Santino's (panel.md "Santino's balloon").
    pub last_santino: bool,
    /// The script's last door film (member, x, y, FLC bytes) for JA1_DOOR_PNG.
    pub last_door_film: Option<(String, i32, i32, Vec<u8>)>,
    /// The script's last drown / injection popup (slot, flag, selected slot) for JA1_ANIMPOP_PNG.
    pub last_anim_popup: Option<(u8, i32, u8)>,
    /// The last guide or Brenda balloon of the script (op, arguments), for JA1_BALLOON_PNG (None when a merc or
    /// Santino balloon came after it).
    pub last_guide: Option<(i32, Vec<i32>, bool)>,
    /// The day loop (world_load.md section 9).
    pub day: crate::dayloop::DayLoop,
    /// The CD image and JA.EXE paths for the day loop's sector entry (None: a `start` line cannot enter).
    pub files: Option<(String, String)>,
    /// JA1_SCREEN_PNG: keep a copy of the world (and the tileset) before each pass while the sector is not left,
    /// so that the tactical frame before a leave can be drawn after the script.
    pub keep_frame: bool,
    pub frame_world: Option<(Box<World>, u8)>,
    /// An `Input::Abort` stopped the last pass (the answer to "RESTART this day?"); the caller runs
    /// `abort_day` with it.
    pub aborted: Option<bool>,
    /// The script's Control Panel closed with Quick Save (100) or Quick Restore (101): the next `quick Y|N` line
    /// answers its question box (savegame.md "Quick Save and Quick Restore: the steps").
    pub quick: Option<i32>,
    /// A traverse with result 1 stopped the last pass: out of `ja1_traverse` (entry tile, new sector, facing); the
    /// caller runs `traverse_move` with it.
    pub traversed: Option<[i16; 3]>,
    /// soldier_update.md "Squad lost" loaded sector 59 in the last pass: the window loads the new tileset,
    /// palette and strips (as after a traverse).
    pub moved: bool,
    /// `moved` comes from Quick Restore, not from Squad lost.
    pub quick_restored: bool,
    /// Section 8 "Hover": the cursor state and the hover state (cursor.md), the mouse tile over the map (None = off
    /// the map), a mouse button held, Shift / Alt held, and gv_t3 of JA.EXE (None: no hover step).
    pub cursor: crate::cursor::CursorState,
    pub hover: crate::cursor::HoverState,
    pub mouse: Option<i32>,
    pub mouse_held: bool,
    /// Hover steps per tick (0 = one per pass, the script's rule). The original runs one hover step per loop pass,
    /// and its loop is not paced: DOSBox at cycles=max (the GOG setting) makes ~20 passes per 10 ms tick (measured
    /// 2026-10-29: the AP delay 800 -> 0 in 0.04 s; #29 H). The window sets 20, so the path marks, the AP number
    /// and the other hover delays come as quickly as there.
    pub hover_per_tick: u32,
    /// The right button is held (the window's state; a posture confirm hands it to the hold).
    pub right_held: bool,
    /// #92 Insert #15217 mod turn_warn (JA1_TURN_WARN at Play::new) and the count of the warning on screen (0 = none):
    /// the next end-turn order ends the turn while it is set; any other order clears it.
    pub turn_warn: usize,
    /// A right-button look ended in this pass: Set mode (0) after it (panel.md "View modes").
    pub look_view: bool,
    /// cursor.md "Tile popups": the tile whose popup the front-end shows after the pass, and true for the key Z
    /// (the end wait is a key or a click) or false for the right click (the right button up).
    pub popup: Option<(i32, bool)>,
    /// The script's last tile popup (`popup ...` line), kept for JA1_POPUP_PNG.
    pub last_popup: Option<crate::tilepopup::Popup>,
    /// The messages of the last debug key (cursor.md "Debug keys (level 4)"), for the script report.
    pub debug_msgs: Vec<String>,
    /// The soldier of the script's last debug pages (JA1_PAGES_PNG).
    pub last_pages: Option<usize>,
    /// panel.md "Say it again (key L)": the box shows after the pass; `last_again` = a script's key L (JA1_AGAIN_PNG).
    pub again: bool,
    pub last_again: bool,
    /// panel.md "The overview mouse step": its values (overview colour and "over") and the tile of a right click
    /// in mode 0 (the overview click after the pass).
    pub ov: crate::viewmode::OvMouse,
    pub ov_jump: Option<i32>,
    /// panel.md "Pause (key P) and the clock".
    pub pause: crate::pause::Pause,
    /// The mouse point on the screen (the window sets it; a script keeps (160, 100)) and the point Set mode moved
    /// it to (the window moves the real mouse there). Plan D part 4 (a): with ui_revamp a map pixel of the canvas
    /// outside the 1.13b view is `GamePx::Map`; no 1.13b hit test takes it.
    pub mouse_px: crate::uirevamp::GamePx,
    /// In a hold with the mouse off the map the frames do not show a held item (HideMouse? 0x67368).
    pub held_off: bool,
    /// The mouse left the window (the window sets it; a DOS mouse never leaves the screen, so a mouse outside the
    /// window does not scroll the view at its last edge point, unless `edge_out` gives an edge point).
    pub mouse_out: bool,
    /// Port option (2026-11-25): the screen point at the window edge nearest to a released pointer outside the
    /// focused window (the window sets it before each pass); with it the edge scroll goes on while `mouse_out`. Play
    /// scripts never set it (the DOS rule above).
    pub edge_out: Option<(i32, i32)>,
    /// Insert #15647 B1 (#98 ui_revamp): the 1.13b edge pixel of the pointer in the canvas edge band over a surface
    /// (the strip, the slot row, the hand box give their own frame pixel to a click); None = use `mouse_px`.
    pub edge_band: Option<(i32, i32)>,
    /// The mouse point off the map, None = on the map (the window and the script line `face` set it).
    pub slot_pt: Option<(i32, i32)>,
    /// The mouse on the merc slots: its four bytes (0x92DC8, 0x93448, 0x92E58, 0x284F16).
    pub slots: crate::slotmouse::SlotMouse,
    /// SlotMouse 0x92DC8: the slot whose face shows "cont" (0x40 none).
    /// A left press on a merc slot ran its action: the window stops the game until the release (WaitLeftUp of SlotMouse's left arm).
    pub face_press: bool,
    pub cont: u8,
    pub mouse_warp: Option<(i32, i32)>,
    /// Insert #15791: the window runs the mouse step of a warp at the pointer's place, with no move (P19 op 157).
    pub mouse_refresh: bool,
    /// cursor.md "Drag to an edge": the left press on the map in walk mode that waits for its release.
    pub drag: Option<EdgeDrag>,
    /// The cursor value the drag shows (the edge arrow 0x0A..0x0D or 0xA1); None = the value of the press.
    pub drag_value: Option<u8>,
    /// AllMoveTraverse? 0x1CFEC wrote the cursor tile 0xC41 at the release: the walk or traverse of its input runs with
    /// that, and the next pass's hover finds the mouse's tile as a new one.
    pub drag_end: bool,
    /// The pass after the end of the loop of AllMoveTraverse? 0x1CFEC is the rest of the pass of the press: its key flag
    /// step 0x1409B ran before the press, so the Alt, Ctrl and Shift latches keep their state of the press until the
    /// next pass (a key held in the loop reads the Alt latch of the press, not the Alt state at the release).
    pub drag_tail_done: bool,
    /// An open aim or confirm of cursor.md "Clicks" (section 8 "Click": a wait).
    pub wait: Option<crate::cursor::ClickWait>,
    pub shift_alt: (bool, bool),
    /// The keyboard flags 0x22A46C of this pass, written by the window before `pass`: 3 Shift, 0x104 Ctrl, 0x208 Alt.
    pub key_flags: u16,
    /// The latches of `cursor::key_flags_pass`.
    pub key_latches: crate::cursor::KeyLatches,
    pub gv_t3: Option<Box<[u8; 256]>>,
    /// Key V's text (TacticalKeyHandler, from JA.EXE: data::VERSION_TACTICAL; "" before set_exe).
    pub version: &'static str,
    /// panel.md "Arrow-key scroll": the steps and timers of the view scroll.
    pub scroll: crate::viewmode::Scroll,
    /// The `amap` lines' island map screen (the window's day map: assignment screen, item panel); made at the
    /// first `amap` line of a day, dropped at `start`.
    pub amap: Option<Box<crate::mapui::MapUi>>,
    /// Mod `micky`: the panel as the script's last `micky` line left it (JA1_MICKY_PNG).
    pub micky_last: Option<crate::mickyui::Shop>,
    /// The `gmap` lines' guard screen (tactical key M, strategic.md "The guard screen"); made at the first `gmap`
    /// line, dropped when the screen closes.
    pub gmap: Option<Box<crate::mapui::MapUi>>,
    /// The screen after the last `amap` line and its palette (JA1_AMAP_PNG).
    pub amap_last: Option<(Vec<u8>, [u8; 768])>,
}

impl Play {
    /// The values of the overview cursor (panel.md "The overview picture" step 4) for a draw in view mode 0: the
    /// mouse point (the window's mouse; a script's mouse tile gives the middle of its overview cell), the window
    /// rectangle and the overview mouse step's colour, cost and "over". combat / tactical_on / overlay_up come from
    /// the cursor state at the draw.
    /// The mouse place for the view sums of the view modes (`viewmode::from_world`: tile = view first pixel +
    /// (mouse - window left/top) / tile size). Plan D part 4 (a): a map point outside the 1.13b view gives the window
    /// left/top plus its view pixel, so the sum gives its tile; no hit test reads this place.
    pub fn mouse_sum(&self, w: &World) -> (i32, i32) {
        let (_, _, left, top) = crate::viewmode::world_window(w);
        self.mouse_px.sum(left, top)
    }

    pub fn ov_cursor(&self, w: &World) -> crate::overview::OvCursor {
        let (cols, rows, left, top) = crate::viewmode::world_window(w);
        let (mut mx, mut my) = self.mouse_px.frame_or_out();
        if let Some(t) = self.mouse {
            if crate::viewmode::overview_tile(mx, my) != t || mx < 48 || my < 14 {
                (mx, my) = (48 + 4 * (t % 56) + 2, 14 + 3 * (t / 56) + 1);
            }
        }
        // AllMoveTraverse? 0x1CFEC: the drag's last redraw gives the overview its value and point.
        let (p, px, py) = match self.drag.and_then(|d| d.loop_.shown) {
            Some((v, x, y)) => (v as i32, x, y),
            None => (self.ov.colour, 0, 0),
        };
        crate::overview::OvCursor { p, px, py, mouse_x: mx, mouse_y: my, left, top,
            right: left + cols * 16 - 1, bottom: top + rows * 14 - 1, cost: self.ov.cost, over: self.ov.over,
            combat: 0, tactical_on: 0, overlay_up: 0, clock: self.pause.clock_shows() as i32,
            clock_hour: w.clock.hour as i32, clock_minute: w.clock.minute as i32 }
    }

    /// The result of a posture confirm and of the hold answer after it: the confirm's text (a merc text or a status
    /// line text of the posture change) stays; the hold answer gives the wait and the rest.
    pub(super) fn posture_out(confirm_status: Option<String>, o2: crate::cursor::ClickOut) -> crate::cursor::ClickOut {
        crate::cursor::ClickOut { status: confirm_status.or(o2.status.clone()), ..o2 }
    }

    /// After a posture confirm (cursor.md "Clicks", right step 3.4): the hold ends or goes on by the right
    /// button's state now.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn posture_end(s: &mut Session, cursor: &mut crate::cursor::CursorState, hover: &mut crate::cursor::HoverState,
                   lines: &mut Vec<String>, right_held: bool, g: &[u8; 256], o: crate::cursor::ClickOut) -> crate::cursor::ClickOut {
        match o.wait {
            Some(h @ crate::cursor::ClickWait::Hold(crate::cursor::Hold { check: true, .. })) => {
                let p = crate::cursor::Answer::Poll { left: false, right: right_held, y: 0 };
                let o2 = s.answer(cursor, hover, g, h, p);
                Self::hold_line(lines, cursor, &o2, h);
                Self::posture_out(o.status, o2)
            }
            _ => o,
        }
    }

    /// panel.md "The small panel in the full view": Show (after an op 196 of this pass), End (`in_view` = the mouse
    /// step ran inside the view window), then the Countdown over the pass's timer ticks.
    pub fn small_panel(&mut self, w: &mut World, ticks: u32, in_view: bool) {
        if self.host.select.panel.take().is_some() && w.opt_onscreen == 3 {
            w.small_panel = self.host.select.panel_timer;
            w.strip_flag = 1;
            w.view_h = 14 * 13;
            if let crate::uirevamp::GamePx::Frame(x, y) = self.mouse_px {
                if self.host.select.mouse_y != y {
                    self.mouse_px = (x, self.host.select.mouse_y).into();
                    self.mouse_warp = Some((x, self.host.select.mouse_y));
                }
            }
        }
        if in_view && w.panel_ends as i8 == 1 {
            w.panel_ends = 0;
            let mut v = crate::viewmode::from_world(w, self.mouse_sum(w));
            v.full_view();
            crate::viewmode::to_world(&v, w);
            self.day.lines.push(format!("full view x {} y {}", w.view_x, w.view_y));
        }
        for _ in 0..ticks {
            panel_countdown(w, self.hover.lit);
        }
    }

    /// panel.md "View modes": key 0 = Set mode (0) (the end of a look), 1 PgUp, 2 PgDn, 3 Insert, 4 Tab. Writes the
    /// script line `view mode M x X y Y filter F`.
    pub fn view_key(&mut self, w: &mut World, key: u8) {
        let mut v = crate::viewmode::from_world(w, self.mouse_sum(w));
        match key {
            0 => v.set(0),
            1 => v.page_up(),
            2 => v.page_down(),
            3 => v.insert(),
            _ => v.tab(),
        }
        crate::viewmode::to_world(&v, w);
        if v.marks_off > 0 {
            Session::new(w, &mut self.host).hide_path_marks(0);
        }
        if v.mouse_moves > 0 {
            self.mouse_px = (v.mouse_x, v.mouse_y).into();
            self.mouse_warp = Some((v.mouse_x, v.mouse_y));
            self.day.lines.push(format!("view mouse {} {}", v.mouse_x, v.mouse_y));
        }
        self.day.lines.push(format!("view mode {} x {} y {} filter {}", w.opt_onscreen, w.view_x, w.view_y, w.overview_filter));
    }

    /// panel.md "Arrow-key scroll" + "Mouse-edge scroll": the arrow keys of this pass, the mouse at a screen edge,
    /// then the scroll step (TacticalKeyHandler's end). Writes the script line `scroll x X y Y` when the view moved.
    pub fn scroll_pass(&mut self, w: &mut World, inputs: &[Input]) {
        let mut key = false;
        for i in inputs {
            if let Input::Arrow(k) = *i {
                key |= self.scroll.arrow_key(k);
            }
        }
        let mut v = crate::viewmode::from_world(w, self.mouse_sum(w));
        // Plan D part 4 (a): a map point outside the 1.13b view is no screen edge.
        let edge = if self.mouse_out { self.edge_out } else { self.edge_band.or(self.mouse_px.frame()) };
        // #98 ui_revamp rule 7: setup row "Edge scroll" OFF (mod on only).
        let edge = edge.filter(|_| !crate::uirevamp::edge_scroll_off());
        // (-1, -1) is no screen edge in every mode (the 1.13b mouse stays inside 0..319 x 0..199): #98 ui_revamp
        // (Insert #15017) gives it for the band and the stone inside the canvas (frame.rs pixel_of), the #107 log
        // window for a pointer over the log (Insert #15787: with the mod off it scrolled the view left and up).
        let edge = edge.filter(|&(x, y)| !no_edge_point(x, y));
        if let Some((x, y)) = edge {
            self.scroll.mouse_edge(&v, x, y);
        }
        let (fast, alt_scroll) = (crate::ctlpanel::get(w, 2), crate::ctlpanel::get(w, 3));
        if self.scroll.pass(&mut v, &mut self.cursor.tile, key, fast, alt_scroll, self.shift_alt.1 as u8) {
            crate::viewmode::to_world(&v, w);
            self.day.lines.push(format!("scroll x {} y {}", w.view_x, w.view_y));
        }
    }

    /// panel.md "The overview click" at the overview point of tile `t`: the view goes there and the old mode comes
    /// back. Writes the script line `overview T view mode M x X y Y`.
    pub fn overview_jump(&mut self, w: &mut World, t: i32) {
        let mut v = crate::viewmode::from_world(w, self.mouse_sum(w));
        let (x, y) = crate::viewmode::overview_point(t);
        let tile = v.overview_click(x, y);
        crate::viewmode::to_world(&v, w);
        if v.marks_off > 0 {
            Session::new(w, &mut self.host).hide_path_marks(0);
        }
        self.cursor.tile = tile;
        self.mouse_px = (v.mouse_x, v.mouse_y).into();
        self.mouse_warp = Some((v.mouse_x, v.mouse_y));
        self.mouse = Some(tile);
        self.day.lines.push(format!("overview {} view mode {} x {} y {}", tile, w.opt_onscreen, w.view_x, w.view_y));
    }

    /// The script line of a right button hold: `hold T posture confirm` when the posture's confirm opens,
    /// `hold T turn A look B posture C value V mode M` when the hold ends.
    pub(super) fn hold_line(lines: &mut Vec<String>, cur: &crate::cursor::CursorState, out: &crate::cursor::ClickOut, h: crate::cursor::ClickWait) {
        let crate::cursor::ClickWait::Hold(h) = h else { return };
        if let Some(crate::cursor::ClickWait::Posture(_)) = out.wait {
            lines.push(format!("hold {} posture confirm", h.tile));
        } else if let Some(g) = out.ended {
            lines.push(format!("hold {} turn {} look {} posture {} value {:#x} mode {}", g.tile, g.turn as u8,
                               g.look as u8, g.posture as u8, cur.value, cur.mode));
        }
    }

    /// One `amap` line on the window's island map screen (the random numbers are play's, as in the window).
    /// Returns the script line `amap X Y B assign A selected K cursor T`.
    pub(super) fn amap_line(&mut self, w: &mut World, x: i32, y: i32, b: i32) -> Result<String, String> {
        let fail = |what: &str, c: i32| format!("amap: {} failed ({})", what, c);
        if self.amap.is_none() {
            let (iso, exe) = self.files.clone().ok_or("amap: no CD image / JA.EXE")?;
            let mut m = Box::new(crate::mapui::MapUi::new(&iso, &exe, self.host.rng.seed));
            m.day = true;
            m.show(w, (x.max(0), y)).map_err(|c| fail("show", c))?;
            self.amap = Some(m);
        }
        let m = self.amap.as_mut().expect("amap");
        if x == -3 {
            m.keys.1 = y != 0;
            return Ok(format!("amap ctrl {}", y));
        }
        if x == -4 {
            let acted = m.wheel(w, y > 0).map_err(|c| fail("wheel", c))?;
            self.amap_last = Some((m.img.clone(), m.pal));
            let sel = m.selected_merc().map(|k| k as i32).unwrap_or(-1);
            return Ok(format!("amap wheel {} acted {} selected {}", y, acted as u8, sel));
        }
        *m.rng() = crate::host::Rng { seed: self.host.rng.seed, draws: self.host.rng.draws };
        if m.box_shown() {
            // panel.md "Message box": as in the window, a key or a press (up again) only ends the box.
            use crate::mapui::BoxInput;
            if x < 0 {
                m.box_input(BoxInput::Key).map_err(|c| fail("box", c))?;
            } else if b != 0 {
                m.box_input(BoxInput::Down(1)).map_err(|c| fail("box", c))?;
                m.box_input(BoxInput::Up(1)).map_err(|c| fail("box", c))?;
            } else {
                m.track(w, (x, y)).map_err(|c| fail("mouse", c))?;
            }
        } else if x < 0 {
            m.key(w, y as u8).map_err(|c| fail("key", c))?;
            if y == b'T' as i32 && m.box_shown() {
                self.day.lines.push(format!("map msg {}", m.box_text().unwrap_or("")));
            }
            if y == b'L' as i32 && m.box_shown() {
                // panel.md "Say it again (key L)": the shown quote as `again S cat C row R quote Q member M`.
                let q = &w.last_quote;
                self.day.lines.push(format!("again {} cat {} row {} quote {} member {}", q[0], q[1],
                                            u16::from_le_bytes([q[2], q[3]]), u16::from_le_bytes([q[4], q[5]]), w.quote_member));
            }
        } else {
            m.track(w, (x, y)).map_err(|c| fail("mouse", c))?;
            // Button value + 16: only the press. + 32: only the release.
            let (down, up, bits) = (b & 32 == 0, b & 16 == 0, b & 3);
            if bits != 0 {
                if down {
                    m.click(w, bits).map_err(|c| fail("click", c))?;
                    m.warp = None;
                }
                if up {
                    m.release(w, bits).map_err(|c| fail("release", c))?;
                    // Keys kept in the queue during the release wait go to the map now (as `amap key`).
                    for c in m.take_kept().into_iter().filter(|&c| c != crate::mapui::KEPT_ALT_X) {
                        self.day.lines.push(format!("map kept key {}", c));
                        m.key(w, c).map_err(|c| fail("key", c))?;
                        if c == b'T' && m.box_shown() {
                            self.day.lines.push(format!("map msg {}", m.box_text().unwrap_or("")));
                        }
                    }
                }
            }
        }
        m.drain();
        (self.host.rng.seed, self.host.rng.draws) = (m.rng().seed, m.rng().draws);
        let sel = m.selected_merc().map(|k| k as i32).unwrap_or(-1);
        self.amap_last = Some((m.img.clone(), m.pal));
        Ok(format!("amap {} {} {} assign {} selected {} cursor {}", x, y, b, m.assigning() as u8, sel, w.held[0]))
    }

    /// The steps of `guardopen::ENTER` and `LEAVE` that change the world; a window does the other ones.
    pub fn guard_step(&mut self, w: &mut World, step: crate::guardopen::Step) {
        use crate::guardopen::Step;
        match step {
            Step::CursorBack => {
                if Session::new(w, &mut self.host).cursor_back() {
                    self.day.lines.push("gmap cursor back".into());
                }
            }
            Step::HideMarks => Session::new(w, &mut self.host).hide_path_marks(0),
            Step::MouseOff => crate::guardopen::mouse_off(&mut self.cursor),
            Step::HideMouse | Step::Fade(..) | Step::Palette | Step::Strips | Step::Redraw => {}
        }
    }

    /// One `gmap` line on the guard screen (tactical key M; as the window: main.rs runs guard_show, then track /
    /// click / release / key, guard_pass every round and Close through `guard_close`). Returns the script line
    /// `gmap X Y B pick P here H sent N box M` (M = 1: a message box shows); a line that closes the screen adds the line
    /// `guard screen closed: N guards sent, M here`. The line opens the screen first when it is not open
    /// (`gmap open` only opens it; `gmap open` when the screen does not open: `gmap open no`).
    pub(super) fn gmap_line(&mut self, w: &mut World, x: i32, y: i32, b: i32) -> Result<(), String> {
        let fail = |what: &str, c: i32| format!("gmap: {} failed ({})", what, c);
        if self.gmap.is_none() {
            if !crate::guardopen::key_m_opens(w.combat, w.update.screen_drawn) {
                self.day.lines.push("gmap open no".into());
                return Ok(());
            }
            for k in crate::guardopen::ENTER {
                self.guard_step(w, k);
            }
            let (iso, exe) = self.files.clone().ok_or("gmap: no CD image / JA.EXE")?;
            let mut m = Box::new(crate::mapui::MapUi::new(&iso, &exe, self.host.rng.seed));
            *m.rng() = crate::host::Rng { seed: self.host.rng.seed, draws: self.host.rng.draws };
            let shown = m.guard_show(w).map_err(|c| fail("open", c))?;
            (self.host.rng.seed, self.host.rng.draws) = (m.rng().seed, m.rng().draws);
            if !shown {
                self.day.lines.push("gmap open no".into());
                return Ok(());
            }
            m.warp = None;
            // #103 guard window (Insert #15093 rule 6): in the window the message shows on its status line, not as
            // a box on the map (the desk rule 13 switch). JA1_GUARDWIN_PNG = the window picture of this script.
            if std::env::var("JA1_GUARDWIN_PNG").is_ok() {
                m.set_desk(true).map_err(|c| fail("map", c))?;
            }
            self.gmap = Some(m);
            if x == -2 {
                let m = self.gmap.as_ref().expect("gmap");
                self.amap_last = Some((m.img.clone(), m.pal));
                self.day.lines.push("gmap open".into());
                return Ok(());
            }
        }
        if x == -2 {
            return Ok(());
        }
        let m = self.gmap.as_mut().expect("gmap");
        *m.rng() = crate::host::Rng { seed: self.host.rng.seed, draws: self.host.rng.draws };
        if m.box_shown() {
            use crate::mapui::BoxInput;
            if x < 0 {
                m.box_input(BoxInput::Key).map_err(|c| fail("box", c))?;
            } else if b != 0 {
                m.box_input(BoxInput::Down(1)).map_err(|c| fail("box", c))?;
                m.box_input(BoxInput::Up(1)).map_err(|c| fail("box", c))?;
            } else {
                m.track(w, (x, y)).map_err(|c| fail("mouse", c))?;
            }
        } else if x < 0 {
            m.key(w, y as u8).map_err(|c| fail("key", c))?;
            if y == b'T' as i32 && m.box_shown() {
                self.day.lines.push(format!("map msg {}", m.box_text().unwrap_or("")));
            }
        } else {
            m.track(w, (x, y)).map_err(|c| fail("mouse", c))?;
            if b != 0 {
                m.click(w, b).map_err(|c| fail("click", c))?;
                m.warp = None;
                m.release(w, b).map_err(|c| fail("release", c))?;
            }
        }
        m.guard_pass(w).map_err(|c| fail("pass", c))?;
        m.drain();
        (self.host.rng.seed, self.host.rng.draws) = (m.rng().seed, m.rng().draws);
        self.amap_last = Some((m.img.clone(), m.pal));
        let line = match m.guard_state() {
            Some(g) => format!("gmap {} {} {} pick {} here {} sent {} box {}", x, y, b, g.pick_n, g.here,
                               g.moves_n.iter().map(|&n| n as i32).sum::<i32>(), m.box_shown() as u8),
            None => format!("gmap {} {} {}", x, y, b),
        };
        self.day.lines.push(line);
        if let Some(mut g) = m.guard_take_closing() {
            let sent: i32 = g.moves_n.iter().map(|&n| n as i32).sum();
            self.gmap = None;
            self.guard_close(w, &mut g);
            self.day.lines.push(format!("guard screen closed: {} guards sent, {} here", sent, g.here));
        }
        Ok(())
    }

    /// cursor.md "Drag to an edge": a left press on map tile `tile` at screen point `at` in walk mode.
    /// A left press on the map: does it start the edge drag? UseItemAt 0x1D9B8 and OverviewMouse 0x24630 run the loop
    /// only for a tile with no merc; every other press acts at once.
    pub fn press_walks(&mut self, w: &mut World, tile: i32, shift: bool, alt: bool) -> bool {
        let overview = w.opt_onscreen == 0;
        let Some(g) = self.gv_t3.as_deref() else { return false };
        let mut s = Session::new(w, &mut self.host);
        if overview {
            return s.overview_press_walks(tile);
        }
        // Section 8 "Click": the mouse comes to the tile one frame before the press.
        if self.mouse != Some(tile) {
            self.mouse = Some(tile);
            s.hover(&mut self.cursor, &mut self.hover, g, tile, shift, alt);
        }
        s.press_walks(&mut self.cursor, &mut self.hover, g, tile, shift, alt)
    }

    pub fn drag_press(&mut self, tile: i32, at: (i32, i32), shift: bool, alt: bool, value: u8, cursor_tile: i32) {
        self.drag = Some(EdgeDrag { loop_: crate::drag::Drag::new(tile, at, value, cursor_tile), shift, alt, at });
        self.drag_value = None;
    }

    /// One mouse poll of the loop of AllMoveTraverse? 0x1CFEC (drag.rs). `buttons`: 1 left, 2 right. At the end of the
    /// loop: the input that goes on (the walk or the traverse), if one does.
    pub fn drag_step(&mut self, w: &mut World, x: i32, y: i32, buttons: u8) -> Option<Input> {
        use crate::drag::End;
        let mut d = self.drag?;
        d.at = (x, y);
        let (combat, locked) = (w.combat != 0, self.pause.paused);
        let all0 = d.loop_.all;
        let (end, refused) = {
            let mut s = Session::new(w, &mut self.host);
            let mut h = DragHost { s: &mut s, refused: false };
            let end = d.loop_.poll(x, y, buttons, combat, locked, &mut h);
            (end, h.refused)
        };
        if refused {
            self.host.status_msg("ALL-MOVE not available during Turn-based".into());
            self.day.lines.push("allmove refused".into());
        }
        if d.loop_.all && !all0 {
            self.day.lines.push("allmove on".into());
        }
        self.drag_value = d.loop_.shown.map(|v| v.0);
        let Some(end) = end else {
            self.drag = Some(d);
            return None;
        };
        self.drag = None;
        self.drag_value = None;
        self.drag_tail_done = true;
        let (tile, shift, alt) = (d.loop_.tile, d.shift, d.alt);
        match end {
            End::Refused | End::NoEdge => {
                // The value and the tile of the loop's end; the next pass finds the mouse's tile again.
                self.cursor.value = d.loop_.value;
                self.cursor.tile = d.loop_.cursor_tile;
                self.mouse = None;
                // 0x1CFFC: the press's field resets; a walk or a traverse runs them in `Walk`.
                Session::new(w, &mut self.host).drag_resets();
                if end == End::NoEdge {
                    self.host.status_msg("Can't traverse here!".into());
                    self.day.lines.push("drag noedge".into());
                }
                None
            }
            End::Traverse(dir) => {
                self.drag_end = true;
                Some(Input::Drag { tile, dir: dir as i32, shift, alt })
            }
            End::Walk { all: true } => {
                self.drag_end = true;
                Some(Input::AllMove { tile, shift, alt })
            }
            End::Walk { all: false } => {
                self.drag_end = true;
                Some(Input::Click { tile, shift, alt })
            }
        }
    }

    /// The timer runs while the left button holds the drag loop; the game's passes do not.
    pub fn drag_ticks(&mut self, w: &mut World, n: u64) {
        let mut s = Session::new(w, &mut self.host);
        timer_ticks(&mut s, &mut self.pause, &mut self.cursor, &mut self.scroll, &mut self.day.lines, n);
    }

    /// Play goes on from the seed at the end of the sector entry.
    pub fn new(seed: u32) -> Play {
        crate::shotkeep::clear();
        Play { host: PlayHost::new(seed), quick_restored: false, left: false, leave_held: false, passes: 0, inv_blink: 0, inv_last: None, last_box: None, last_battle: None, last_battle_dark: false, stat_shown: None, ctl: None, ctl_log: None, last_balloon: None, last_santino: false, last_door_film: None, last_anim_popup: None, last_guide: None, day: Default::default(), files: None,
               keep_frame: false, frame_world: None, aborted: None, quick: None, traversed: None, moved: false, cursor: Default::default(), hover: Default::default(),
               key_flags: 0, key_latches: Default::default(), mouse: None, mouse_held: false, hover_per_tick: 0, right_held: false, turn_warn: 0, look_view: false, popup: None, last_popup: None, debug_msgs: Vec::new(), last_pages: None, again: false, last_again: false, ov: Default::default(), ov_jump: None, pause: Default::default(), mouse_px: crate::uirevamp::GamePx::Frame(160, 100), held_off: false, mouse_out: false, edge_out: None, edge_band: None, slot_pt: None, slots: Default::default(), cont: 0x40, face_press: false, mouse_warp: None, mouse_refresh: false, drag: None, drag_value: None, drag_end: false, drag_tail_done: false, wait: None, shift_alt: (false, false), gv_t3: None, version: "", scroll: Default::default(), amap: None, gmap: None, amap_last: None, micky_last: None }
    }

    /// Takes gv_t3 from JA.EXE (needed by the hover step).
    pub fn set_exe(&mut self, exe: &str) -> Result<(), i32> {
        crate::music::set_exe(exe);
        let tables = crate::exe_tables(exe)?;
        ja1logic::ai::gates::set_gates(tables.pics.gates());
        ja1logic::ai::gates::set_cows(tables.pics.cows());
        ja1logic::ai::barrels::set_drums(tables.pics.barrels());
        ja1logic::ai::cracks::set_cracks(tables.pics.cracks());
        self.gv_t3 = Some(Box::new(tables.gv_t3));
        self.version = crate::data::exe_text(exe, crate::data::VERSION_TACTICAL);
        Ok(())
    }

    /// Section 8 "Hover": the mouse over map tile `t` (None = off the map). Off the map over_map stays as the last
    /// hover step left it: the pass's off-map step (TacticalKeyHandler 0x13490) clears it and the rest.
    pub fn set_mouse(&mut self, t: Option<i32>) {
        self.mouse = t;
    }

    /// Key I (section 8 "Inventory screen"): when the rule allows it, the screen runs with `input` (faces and
    /// table 0 of the tactical screen); returns None when it did not open, else the library's result.
    /// The guard screen closes (strategic.md "The guard screen", Close).
    pub fn guard_close(&mut self, w: &mut World, g: &mut crate::mapui::guard::GuardScreen) {
        crate::strips::clear_lost_shade(); // GuardAssignScreen 0x132F2 reloads the strip.
        Session::new(w, &mut self.host).guard_close(g);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn inventory(&mut self, w: &mut World, iso: &str, exe: &str, tileset: u8, faces: &[u8], table0: &mut [u8; 256],
                     input: &mut dyn InvInput) -> Option<i32> {
        // Op 344 cursor_to_soldier (a pick-up put an item on the cursor): the screen opens for that merc unless its
        // +0x188 = 1, without key I's other tests; the screen shows the merc that picked up, also when another merc
        // is selected (CursorItemToSoldier 0x54EC8 passes its soldier on).
        let (picked, quiet) = pick_modes(std::mem::take(&mut self.host.pick_info), self.host.pick_inv, quiet_pickup_on());
        let from_pick = self.host.pick_inv.is_some();
        let who = if let Some(k) = self.host.pick_inv.take() {
            let dead = w.soldiers.get(k as usize * crate::soldier::REC + 0x188).copied() == Some(1);
            if self.left || dead {
                crate::elog!("pick up screen skipped: slot {} selected {}", k, w.selected);
                if dead && !self.left {
                    self.cursor_after(w, false, picked);
                }
                return None;
            }
            if k != w.selected as i32 {
                crate::elog!("pick up screen for slot {} (selected {})", k, w.selected);
            }
            k as usize
        } else if self.left || !can_open(&w.soldiers, w.selected, w.combat, w.update.screen_drawn) {
            return None;
        } else {
            w.selected as usize
        };
        self.sound_files();
        let mut blink = self.inv_blink;
        let mut screen = InvScreen::new(iso, exe, tileset, faces, table0, &mut blink, input, who);
        screen.opt_info = crate::ctlpanel::get(w, 6) != 0;
        screen.opt_sub = crate::ctlpanel::subtitles(w);
        screen.quiet_pick = quiet;
        screen.day_stats = w.day_stats;
        // Fan fix F66 (#70 row 90; 1.15m CursorItemToSoldier? 0x54EE9 calls cave 0x2B6A1): the pick-up's screen runs
        // with screen_drawn 0x92DCC = 1 and puts the old value back after, so a merc that an enemy interrupted in the
        // pick-up sees the pointer (changelog 1.15 jan 08, found by DarzaR). 1.13b: the byte stays (0 in the
        // enemies' turn: no pointer, invscreen::pointer_parts).
        let drawn = w.update.screen_drawn;
        w.update.screen_drawn = pick_screen_drawn(drawn, from_pick, ja1logic::fanfix::on(66));
        screen.ready = w.update.screen_drawn != 0;
        let r = Session::new(w, &mut self.host).inventory(&mut screen, who, picked);
        w.update.screen_drawn = drawn;
        // InvScreenRun? 0x54DD3 reloads the top strip when 0x92DDF < 2.
        crate::strips::inv_end_strip(w.opt_onscreen);
        self.inv_last = Some(screen.frame.clone());
        drop(screen);
        self.inv_blink = blink;
        crate::invscreen::wrapper_end(w.opt_onscreen, &mut w.panel_ends);
        self.cursor_after(w, true, picked);
        Some(r)
    }

    /// The leave path that waited for the pick-up's inventory screen (`leave_held`); the game stops until the screen ran.
    pub fn leave_late(&mut self, w: &mut World) {
        if self.leave_held && self.host.pick_inv.is_none() {
            self.leave_held = false;
            self.host.squad_play = self as *mut Play;
            self.host.squad_world = w as *mut World;
            Session::new(w, &mut self.host).leave_path(self.files.as_ref().map(|f| f.0.as_str()));
            self.host.squad_play = std::ptr::null_mut();
            self.host.squad_world = std::ptr::null_mut();
            self.left = true;
        }
    }

    /// 0x54D50 and 0x54EC8 after the inventory screen: see invscreen::cursor_after.
    pub(super) fn cursor_after(&mut self, w: &mut World, screen_ran: bool, picked: bool) {
        let held = w.held.first().copied().unwrap_or(0);
        let (flag, to) = crate::invscreen::cursor_after(held, w.inv.cursor_drop, self.mouse_sum(w).0, screen_ran, picked);
        w.inv.cursor_drop = flag;
        if let Some(p) = to {
            self.host.mouse_to = Some(p);
            self.mouse_px = p.into();
        }
    }

    /// sound.md: the game's files give the sound (once).
    pub(super) fn sound_files(&mut self) {
        if !self.host.sound.has_files() {
            if let Some((iso, exe)) = self.files.as_ref() {
                let live = self.host.sound.live;
                self.host.sound = crate::sound::Sound::with_files(iso, exe);
                self.host.sound.live = live;
                self.host.sound.wav = std::env::var_os("JA1_WAV").map(|_| Vec::new());
            }
        }
    }

    /// One pass of the play loop, the same for the window and `--script`: `ja1_loop_head`, the inputs (in order),
    /// `ticks` x `ja1_tick` (each followed by the front-end's animation timers), `ja1_frame`, `ja1_update_end`,
    /// `ja1_fuses`, `ja1_leave_tests`. Every step runs; the 8-bit sum of the results is tested at the end; a sum
    /// != 0 runs `ja1_leave_path` once and ends play.
    /// The caller draws after it. Nothing happens once the sector was left.
    /// panel.md "Other users of Lock": a box, balloon or button hold that Locks the game while `n` timer ticks
    /// pass (the soldiers and the turn stand still; the show timer, the blink timer and the tile marker's life
    /// run). `clock` = the clock switch of its Lock; `box_end` = the message box's end (cursor tile 0xC41).
    /// panel.md "The switch view", a left press on switch i of slot k: the switch flips, its pressed face shows
    /// and the press sound plays.
    pub fn switch_press(&mut self, w: &mut World, k: u8, i: usize) {
        let (at, sel) = (k as usize * REC, w.selected);
        crate::slotmouse::switch_press(&mut w.soldiers[at..at + REC], k, sel, i);
        self.sound_files();
        self.host.sound.sfx(0, 0x2B11, 0x32, 1);
    }

    /// panel.md "The switch view", the left button comes up after a press on switch i: the release sound, then
    /// Reserve AP for switches 0 and 1.
    pub fn switch_release(&mut self, w: &mut World, k: u8, i: usize) {
        self.host.sound.sfx(1, 0x2B11, 0x32, 1);
        if crate::slotmouse::switch_reserves(i) {
            Session::new(w, &mut self.host).reserve_ap(k as i32);
        }
    }

    /// #80 mod hold_actions: the Up action of a hold on T (the hint box's Up row); None with no tile map.
    pub fn up_action(&mut self, w: &mut World, t: i32) -> crate::cursor::UpAction {
        let Some(g) = self.gv_t3.clone() else { return crate::cursor::UpAction::None };
        let mut s = Session::new(w, &mut self.host);
        s.up_action(&mut self.cursor, &mut self.hover, &g, t)
    }

    /// The window: the mouse moved, so the merc slots take one pass at once (the hover frame and the press read them).
    pub fn slots_moved(&mut self, w: &mut World) {
        let mut s = Session::new(w, &mut self.host);
        s.slot_mouse(&mut self.slots, self.slot_pt);
        self.cont = self.slots.cont;
    }

    pub fn locked_ticks(&mut self, w: &mut World, clock: bool, n: u64, box_end: bool) {
        let mut s = Session::new(w, &mut self.host);
        s.lock(&mut self.pause, clock);
        timer_ticks(&mut s, &mut self.pause, &mut self.cursor, &mut self.scroll, &mut self.day.lines, n);
        s.unlock(&mut self.pause);
        if box_end {
            self.cursor.tile = 0xC41;
        }
    }

    /// The time that the inventory screen stayed open (section 8 "Inventory screen", window): `locked` ticks, then
    /// `open` ticks after the first message box in it.
    /// 1.13b: UseInventoryItem? 0x53B06 Lock?(0) takes the round lock; a message box (ShowMessage? Lock? + Unlock?
    /// 0x27CCA) frees it again because the screen's lock_owned 0x92DE2 is still set, so the rest of the screen's time
    /// is plain time (fuses, turn timers); 0x54D0E Unlock? then does nothing.
    /// Fan fix F65 (#70 row 73; 1.15m calls cave 0x42780 at both places instead, `xor byte [0x92DE1], 1`): the
    /// screen sets round_lock2 for its time, so TacticalTimer? 0x5EEA4 does nothing (no fuse, turn or blink timer),
    /// and the pause blink byte stays as it was (changelog 1.15l, found by DarzaR).
    pub fn inv_ticks(&mut self, w: &mut World, locked: u64, open: u64) {
        self.inv_ticks_with(w, locked, open, ja1logic::fanfix::on(65))
    }

    pub fn inv_ticks_with(&mut self, w: &mut World, locked: u64, open: u64, fan65: bool) {
        if fan65 {
            w.update.round_lock2 ^= 1;
            let mut s = Session::new(w, &mut self.host);
            timer_ticks(&mut s, &mut self.pause, &mut self.cursor, &mut self.scroll, &mut self.day.lines, locked + open);
            drop(s);
            w.update.round_lock2 ^= 1;
            return;
        }
        let mut s = Session::new(w, &mut self.host);
        s.lock(&mut self.pause, false);
        timer_ticks(&mut s, &mut self.pause, &mut self.cursor, &mut self.scroll, &mut self.day.lines, locked);
        if open > 0 {
            // the box's Lock? (round lock already taken: no change) and Unlock? (lock_owned set: frees it)
            s.lock(&mut self.pause, false);
            s.unlock(&mut self.pause);
            timer_ticks(&mut s, &mut self.pause, &mut self.cursor, &mut self.scroll, &mut self.day.lines, open);
        }
        s.unlock(&mut self.pause);
    }

    /// After a pass: the front-end's timers of `n` locked balloon ticks whose library Timer tick ran inside the
    /// pass (`PlayHost::timer_in_pass`).
    pub fn locked_ticks_ui(&mut self, w: &mut World, n: u64) {
        let mut s = Session::new(w, &mut self.host);
        s.lock(&mut self.pause, false);
        timer_ticks_in(&mut s, &mut self.pause, &mut self.cursor, &mut self.scroll, &mut self.day.lines, n, Some(false));
        s.unlock(&mut self.pause);
    }

    /// After a pass: the front-end's timers of `n` release-wait ticks whose library Timer tick ran inside the pass.
    /// The tile and effect animation timers of those ticks ran in the wait too (`PlayHost::timer_in_pass`).
    pub fn drag_ticks_ui(&mut self, w: &mut World, n: u64) {
        let mut s = Session::new(w, &mut self.host);
        timer_ticks_in(&mut s, &mut self.pause, &mut self.cursor, &mut self.scroll, &mut self.day.lines, n, None);
        drop(s);
        w.tile_frames = self.host.anims.sprite_frames();
        w.props.ms = self.host.anims.props_ms;
    }

    /// world_load.md section 8 "The slide in time": the game time of the view slides of the last pass. The timer
    /// runs while the view slides (no frames): `ticks` plain ticks, then ripple_timer = 50 (the last step set it).
    /// Script mode logs `slide X0 Y0 X1 Y1 STEPS TICKS`.
    pub fn slide_ticks(&mut self, w: &mut World, slides: &[crate::focus::Slide]) {
        for sl in slides {
            self.day.lines.push(format!("slide {} {} {} {} {} {}", sl.from.0, sl.from.1, sl.target.0, sl.target.1, sl.steps, sl.ticks()));
            let mut s = Session::new(w, &mut self.host);
            timer_ticks(&mut s, &mut self.pause, &mut self.cursor, &mut self.scroll, &mut self.day.lines, sl.ticks() as u64);
            drop(s);
            w.update.ripple_timer = 50;
        }
    }

    pub fn pass(&mut self, w: &mut World, inputs: &[Input], ticks: u32) {
        // soldier_update.md "Squad lost": host op 188 in this pass moves to sector 59 at once.
        self.host.squad_play = self as *mut Play;
        self.host.squad_world = w as *mut World;
        // cursor.md: overlay_up is the busy display 0x92DCE (op 72 stop_walk): no cursor and no hover during a walk.
        self.cursor.overlay_up = w.update.view_hold;
        // cursor.md: tactical_on is 0x92DCC (screen_drawn): no tile cursor and no marks in the opponents' turn.
        self.cursor.tactical_on = (w.update.screen_drawn != 0) as u8;
        // Plan D part 4 (a): a map point outside the 1.13b view has no 1.13b place (as the band): the turn mouse
        // ops and the poll see (-1, -1), and a restore to it leaves the pointer where it is.
        self.host.mouse_now = self.mouse_px.frame_or_out();
        // TacticalKeyHandler 0x134A0: the poll runs only with 0x92DCC set.
        if w.update.screen_drawn != 0 {
            crate::pointer::mouse_poll(self.mouse_px.frame_or_out());
        }
        self.pass_inner(w, inputs, ticks);
        // #103 map desk rule 10: the DAY LOG lines of what this pass changed (mod on only).
        crate::daylog::watch(w.day, w.clock.hour as i32 * 60 + w.clock.minute as i32, &w.sector_state, w.cur_sector, &w.soldiers);
        crate::daylog::team_watch(w.day, w.clock.hour as i32 * 60 + w.clock.minute as i32, &w.soldiers, &w.profiles);
        crate::daylog::probation_watch(w.day, w.clock.hour as i32 * 60 + w.clock.minute as i32, &w.accounts);
        if let Some(p) = self.host.turn_warp.take() {
            self.mouse_px = p.into();
            self.mouse_warp = Some(p);
        }
        if std::mem::take(&mut self.host.turn_refresh) {
            self.mouse_refresh = true;
        }
        self.cursor.overlay_up = w.update.view_hold;
        self.cursor.tactical_on = (w.update.screen_drawn != 0) as u8;
        self.host.squad_play = std::ptr::null_mut();
        self.host.squad_world = std::ptr::null_mut();
        if let Some(f) = self.host.log_draw.as_mut() {
            f(w);
        }
    }

    /// TacticalKeyHandler 0x1409B..0x141A8: the Alt, Ctrl and Shift keys. Ctrl holds the hand cursor.
    pub(super) fn key_flags_step(s: &mut Session, cursor: &mut crate::cursor::CursorState, latches: &mut crate::cursor::KeyLatches, flags: u16) {
        let slot = s.w.selected as usize;
        match crate::cursor::key_flags_pass(cursor, latches, flags) {
            crate::cursor::CtrlCall::None => {}
            // 0x1411B calls MoveCursorState? 0x1C464 for any selected value (also 0x40 = none): in mode 3 it reads no
            // record, clears the cursor tile and the AP and sets the hand 0x94 (move_cursor_state reads 0 past 48).
            crate::cursor::CtrlCall::Hand => s.cursor_state_move(cursor, slot),
            crate::cursor::CtrlCall::Back(m) => s.cursor_mode_set(cursor, slot as i32, m as i32),
        }
        // TacticalClick reads this latch 0x284F1F: with Ctrl held the click sets no cursor mode (live, #31).
        s.cw.key_ctrl = latches.ctrl as u8;
    }

    pub(super) fn pass_inner(&mut self, w: &mut World, inputs: &[Input], ticks: u32) {
        if self.leave_held {
            self.leave_late(w);
        }
        if self.left || self.leave_held {
            return;
        }
        if self.keep_frame {
            self.frame_world = Some((Box::new(w.clone()), self.day.tileset));
        }
        self.sound_files();
        if self.host.sound.bank_stale {
            self.host.sound.load_tactical(&w.soldiers);
            // music.md "Who plays what": leaving the island map stops the music; a sector entry loads DAY and
            // plays theme 1.
            crate::music::with(|m| m.stop_theme());
            crate::music::screen("DAY", 1);
        }
        // music.md "The tactical theme rule" (enemies alive in the sector, sector enemies in sight).
        let enemies = w.sector_state.get(w.cur_sector as usize * 9 + 1).copied().unwrap_or(0);
        let seen = (0x28..0x30usize)
            .filter(|k| {
                let s = &w.soldiers[k * 512..(k + 1) * 512];
                s[0x182] != 0 && s[0x138] != 0 && s[0x188] == 0 && (s[0x9C] as i8) > 0
            })
            .count();
        crate::music::with(|m| m.tactical(enemies, seen as u32, w.santino_spoke != 0));
        self.host.sound.pass(ticks);
        // panel.md "View modes": in mode 0 the overview mouse step takes the place of the hover and the clicks.
        let overview = w.opt_onscreen == 0;
        // cursor.md "Hover": redraw_off is the view mode byte.
        self.hover.redraw_off = w.opt_onscreen;
        // select.md "Panel view (op 196)" reads the mouse pointer's y.
        self.host.select.panel = None;
        self.host.select.mouse_y = self.mouse_px.frame_or_out().1;
        let mut s = Session::new(w, &mut self.host);
        // world_load.md section 8 "Loop head": before the inputs (also restarts the fast timer).
        let r0 = s.loop_head();
        // A cursor_select of the previous pass's ticks (an interrupt) lands before this pass's inputs.
        s.cursor_select_apply(&mut self.cursor);
        let mut clicked = false;
        let mut status = None;
        // Section 8 "Click": the mouse off the tile of an open confirm answers it at once.
        // The posture confirm (right step 3.3) is the same wait: off the tile it ends as a no, then the hold's end.
        if let Some(crate::cursor::ClickWait::Confirm { tile } | crate::cursor::ClickWait::Walk { tile, .. }
                    | crate::cursor::ClickWait::Posture(crate::cursor::Hold { tile, .. })) = self.wait {
            if let Some(a) = crate::cursor::confirm_poll(tile, self.mouse, false, false, false) {
                if let (Some(wt), Some(g)) = (self.wait.take(), self.gv_t3.as_deref()) {
                    let o = s.answer(&mut self.cursor, &mut self.hover, g, wt, a);
                    self.wait = Self::posture_end(&mut s, &mut self.cursor, &mut self.hover, &mut self.day.lines, self.right_held, g, o).wait;
                }
            }
        }
        // TacticalKeyHandler: the mouse on the merc slots, at each pass (the window sets slot_pt).
        s.slot_mouse(&mut self.slots, self.slot_pt);
        self.cont = self.slots.cont;
        // A pass that starts paused: its view keys only end the pause (they run after the other inputs).
        let was_paused = self.pause.paused;
        let mut flags_done = std::mem::take(&mut self.drag_tail_done);
        // #92 Insert #15217: the turn warning goes with the player's turn (an enemy turn, the fight's end).
        if self.turn_warn > 0 && (s.cw.combat == 0 || s.cw.turn_shown == 0) {
            warn_set(&mut self.turn_warn, 0);
        }
        for i in inputs {
            // ... and with any other order (a walk, a shot, a merc pick); the mouse moves, view keys and sound keys
            // are no orders.
            if self.turn_warn > 0 && turn_warn_clears(i) {
                warn_set(&mut self.turn_warn, 0);
            }
            // TacticalKeyHandler runs the key flags at 0x1409B, after the key and before the mouse (0x141EC on).
            if !flags_done && self.wait.is_none() && i.is_mouse() {
                Self::key_flags_step(&mut s, &mut self.cursor, &mut self.key_latches, self.key_flags);
                flags_done = true;
            }
            // cursor.md "Clicks": the window's right press starts a hold only with no wait open; an open wait (the
            // aim: one more AP per right click; a confirm) takes it as a right click (play test #14 C).
            let rclick;
            let i = match (i, self.wait) {
                (Input::RHold { tile, shift, alt, .. }, Some(w)) if !matches!(w, crate::cursor::ClickWait::Hold(_)) => {
                    rclick = Input::RClick { tile: *tile, shift: *shift, alt: *alt };
                    &rclick
                }
                _ => i,
            };
            // Mod burst (Insert #16342 part 1): key B and a left press on the three cartridges also work while the aim is open.
            let mode = matches!(self.wait, Some(crate::cursor::ClickWait::Aim { .. })) && s.burst_mode().is_some()
                && match *i {
                    Input::Burst => true,
                    Input::Strip { x, y, right, ctrl } => !right && !ctrl && s.w.held[0] == 0 && crate::invdraw::on_burst_mark(x, y),
                    _ => false,
                };
            // Section 8 "Click": while a wait is open, keys other than Escape do nothing.
            if self.wait.is_some() && !mode && !matches!(*i, Input::Click { .. } | Input::RClick { .. } | Input::Drag { .. } | Input::AllMove { .. } | Input::Escape | Input::Poll { .. } | Input::HoldRight { .. } | Input::HoldUp { .. }) {
                continue;
            }
            // panel.md "Pause (key P) and the clock": while paused, any key or click only ends the pause.
            if self.pause.paused && !matches!(*i, Input::Poll { .. } | Input::HoldRight { .. } | Input::HoldUp { .. }) {
                s.pause(&mut self.pause, false);
                continue;
            }
            // turns.md "Time compression": while it is on, any other key or click only turns it off.
            if *i != Input::Compress && s.compressing() {
                s.time_compress(0);
                continue;
            }
            match *i {
                Input::Compress => s.compress_key(),
                Input::Pause => s.pause(&mut self.pause, true),
                // cursor.md "Tile popups": key Z at the mouse tile, in every view mode but the overview.
                Input::Popup => {
                    if !overview {
                        if let Some(t) = self.mouse {
                            self.popup = Some((t, true));
                        }
                    }
                }
                Input::SayAgain => self.again = true,
                Input::Other => {}
                Input::ForceTurn => s.force_turn(),
                Input::Debug(code) => self.debug_msgs = s.debug_key(code, self.mouse),
                Input::Click { tile, shift, alt } | Input::RClick { tile, shift, alt } | Input::Drag { tile, shift, alt, .. }
                | Input::AllMove { tile, shift, alt } => {
                    // 0x141EC: the enemies' turn takes no press on the map.
                    if !crate::slotmouse::pass_runs(s.w.update.screen_drawn) {
                        continue;
                    }
                    let right = matches!(*i, Input::RClick { .. });
                    s.squad = matches!(*i, Input::AllMove { .. }) as i32;
                    let drag = if let Input::Drag { dir, .. } = *i { dir } else { 0 };
                    clicked = true;
                    let Some(g) = self.gv_t3.as_deref() else { continue };
                    // The mouse came to T before the press: off the tile of an open confirm, that answers it first.
                    if let Some(crate::cursor::ClickWait::Confirm { tile: t0 } | crate::cursor::ClickWait::Walk { tile: t0, .. }
                                | crate::cursor::ClickWait::Posture(crate::cursor::Hold { tile: t0, .. })) = self.wait {
                        if let Some(a @ crate::cursor::Answer::Off) = crate::cursor::confirm_poll(t0, Some(tile), false, false, false) {
                            let wt = self.wait.take().expect("wait");
                            let o = s.answer(&mut self.cursor, &mut self.hover, g, wt, a);
                            self.wait = Self::posture_end(&mut s, &mut self.cursor, &mut self.hover, &mut self.day.lines, self.right_held, g, o).wait;
                        }
                    }
                    let mut out = if let Some(wt) = self.wait.take() {
                        // The press in an open confirm is one poll of WaitConfirmClick? 0x1C514 with the mouse on `tile`.
                        let a = match wt {
                            crate::cursor::ClickWait::Confirm { tile: t0 } | crate::cursor::ClickWait::Walk { tile: t0, .. }
                            | crate::cursor::ClickWait::Posture(crate::cursor::Hold { tile: t0, .. }) => {
                                crate::cursor::confirm_poll(t0, Some(tile), !right, right, false).expect("a press answers")
                            }
                            _ if right => crate::cursor::Answer::Right,
                            _ => crate::cursor::Answer::Left(tile),
                        };
                        let o = s.answer(&mut self.cursor, &mut self.hover, g, wt, a);
                        if right && matches!(wt, crate::cursor::ClickWait::Aim { .. }) {
                            crate::elog!("aim ap {}", self.cursor.ap);
                            // sound.md "Click sound": each right click of the aim (AimLoop 0x1D7F4)
                            s.click_sound();
                        }
                        Self::posture_end(&mut s, &mut self.cursor, &mut self.hover, &mut self.day.lines, self.right_held, g, o)
                    } else if overview {
                        // `tile` is the overview tile under the mouse.
                        self.mouse = Some(tile);
                        s.set_keys(shift, alt);
                        let (o, jump) = s.overview_mouse(&mut self.cursor, &mut self.hover, g, &mut self.ov, tile,
                                                         if right { 2 } else { 1 }, shift, alt, drag);
                        if jump {
                            self.ov_jump = Some(tile);
                        }
                        o
                    } else {
                        // Section 8 "Click": the mouse comes to the tile one frame before the press.
                        if self.mouse != Some(tile) {
                            self.mouse = Some(tile);
                            s.hover(&mut self.cursor, &mut self.hover, g, tile, shift, alt);
                        }
                        s.set_keys(shift, alt);
                        let o = s.press(&mut self.cursor, &mut self.hover, g, tile, shift, alt, right, 100, drag);
                        if matches!(o.wait, Some(crate::cursor::ClickWait::Aim { .. })) {
                            // The aim starts with the click sound (UseItemAt? 0x1DFFA, before AimLoop).
                            s.click_sound();
                        }
                        o
                    };
                    s.squad = 0;
                    // 0x1D0C8: the loop's release left tile 0xC41. A walk confirm sets the tile again in its own step.
                    if std::mem::take(&mut self.drag_end) && out.wait.is_none() {
                        self.cursor.tile = crate::drag::TILE_OFF;
                    }
                    // A right click is a hold of one poll with both buttons up.
                    if let Some(h @ crate::cursor::ClickWait::Hold(_)) = out.wait.filter(|_| right) {
                        let p = crate::cursor::Answer::Poll { left: false, right: false, y: 100 };
                        let o2 = s.answer(&mut self.cursor, &mut self.hover, g, h, p);
                        Self::hold_line(&mut self.day.lines, &self.cursor, &o2, h);
                        out = crate::cursor::ClickOut { status: out.status.or(o2.status), ..o2 };
                    }
                    self.wait = out.wait;
                    status = out.status.or(status);
                    if let Some((k, t)) = s.take_marker() {
                        put_marker(&mut self.cursor, &mut self.day.lines, k, t);
                    }
                    // ClearMarksBeforeQuote 0x11418: HidePathMarks(0) clears the AP number 0x229DEC and the cursor
                    // tile 0x229D2C; over_map 0x284F13 and the mouse wobble 0x22A47E / 0x22A47C go to 0.
                    if s.take_cursor_reset() {
                        crate::cursor::clear_marks_before_quote(&mut self.cursor);
                    }
                    // RedrawMercPortrait 0x336B4: the selected soldier's stop clears the cursor tile 0x229D2C.
                    if s.take_marker_clear() && self.cursor.tile != 0xC41 {
                        self.cursor.tile = 0xC41;
                        self.day.lines.push("cursor tile off".into());
                    }
                    // CursorModeSet? 0x1C438 (host op 185 click_panel of TacticalClick, SoldierDies, StoryFind).
                    if let Some((slot, mode)) = s.take_click_panel() {
                        s.apply_click_panel(&mut self.cursor, slot, mode);
                    }
                    if let Some(t) = out.all_marker {
                        put_marker(&mut self.cursor, &mut self.day.lines, 0x0F, t);
                    }
                    if let Some(t) = out.popup {
                        self.popup = Some((t, false));
                    }
                    if let Some(o) = out.debug_pages {
                        s.debug_open(o);
                    }
                    // cursor.md "Drag to an edge": the release ends the walk with the traverse.
                    if let Some(dir) = out.traverse {
                        let (v, to) = s.traverse(dir);
                        self.day.lines.push(format!("drag {} result {}", ["N", "E", "S", "W"][(dir - 10) as usize & 3], v));
                        if v == 1 {
                            drop(s);
                            self.traversed = Some(to);
                            self.passes += 1;
                            return;
                        }
                    }
                }
                Input::RHold { tile, shift, alt, y } => {
                    // 0x141EC: UseItemAt 0x1D9B8 has its two calls behind this gate, so the enemies' turn takes no right press.
                    if !crate::slotmouse::pass_runs(s.w.update.screen_drawn) {
                        continue;
                    }
                    crate::elog!("right hold {}", tile);
                    clicked = true;
                    let Some(g) = self.gv_t3.as_deref() else { continue };
                    if self.wait.is_some() {
                        continue;
                    }
                    if overview {
                        // The overview has no hold: the right press is the overview click.
                        self.ov_jump = Some(tile);
                        continue;
                    }
                    if self.mouse != Some(tile) {
                        self.mouse = Some(tile);
                        s.hover(&mut self.cursor, &mut self.hover, g, tile, shift, alt);
                    }
                    s.set_keys(shift, alt);
                    self.right_held = true;
                    let out = s.press(&mut self.cursor, &mut self.hover, g, tile, shift, alt, true, y, 0);
                    self.wait = out.wait;
                    if let Some(t) = out.popup {
                        self.popup = Some((t, false));
                    }
                    status = out.status.or(status);
                }
                Input::Poll { left, right, y } => {
                    self.right_held = right;
                    let (Some(g), Some(h @ crate::cursor::ClickWait::Hold(_))) = (self.gv_t3.as_deref(), self.wait) else { continue };
                    let out = s.answer(&mut self.cursor, &mut self.hover, g, h, crate::cursor::Answer::Poll { left, right, y });
                    Self::hold_line(&mut self.day.lines, &self.cursor, &out, h);
                    self.look_view |= out.look;
                    self.wait = out.wait;
                    status = out.status.or(status);
                }
                Input::HoldRight { y } => {
                    self.right_held = false;
                    let (Some(g), Some(h @ crate::cursor::ClickWait::Hold(hold))) = (self.gv_t3.as_deref(), self.wait) else { continue };
                    let out = s.hold_right(&mut self.cursor, &mut self.hover, g, hold, y);
                    Self::hold_line(&mut self.day.lines, &self.cursor, &out, h);
                    self.look_view |= out.look;
                    self.wait = out.wait;
                    status = out.status.or(status);
                }
                Input::HoldUp { y } => {
                    self.right_held = false;
                    let (Some(g), Some(h @ crate::cursor::ClickWait::Hold(hold))) = (self.gv_t3.as_deref(), self.wait) else { continue };
                    let out = s.hold_up(&mut self.cursor, &mut self.hover, g, hold, y);
                    Self::hold_line(&mut self.day.lines, &self.cursor, &out, h);
                    self.look_view |= out.look;
                    self.wait = out.wait;
                    status = out.status.or(status);
                }
                Input::Escape => {
                    if let (Some(wt), Some(g)) = (self.wait.take(), self.gv_t3.as_deref()) {
                        let out = s.answer(&mut self.cursor, &mut self.hover, g, wt, crate::cursor::Answer::Escape);
                        let out = Self::posture_end(&mut s, &mut self.cursor, &mut self.hover, &mut self.day.lines, self.right_held, g, out);
                        self.wait = out.wait;
                    } else {
                        s.escape_stop();
                    }
                }
                Input::EndTurn => {
                    // #92 Insert #15217 mod turn_warn: the first order with a merc that can still act shows the count.
                    // Insert #15649 part 2 T2: both switches are live (the H card flips them; read at each D).
                    let (on, keep) = turn_warn_switches();
                    let n = if on && self.turn_warn == 0 { s.mercs_can_act(keep) } else { 0 };
                    if n > 0 {
                        warn_set(&mut self.turn_warn, n);
                        self.day.lines.push(format!("turn warn {}", n));
                    } else {
                        warn_set(&mut self.turn_warn, 0);
                        s.end_turn();
                    }
                }
                Input::NextMerc => s.next_merc(),
                Input::NextEnemy => s.next_enemy(),
                Input::Version => status = Some(self.version.to_string()),
                Input::Volume(k) => {
                    if crate::sound::press_volume_key(k).is_some() {
                        let v = crate::sound::volumes();
                        self.day.lines.push(format!("volume music {} sound {}", v.music, v.sound));
                    }
                }
                Input::Swap => {
                    if let Some(t) = self.mouse {
                        s.swap_places(t as i32);
                    }
                }
                Input::Burst => {
                    if s.burst_mode().is_some() {
                        if let Some(g) = self.gv_t3.as_deref() {
                            let (line, wait, st) = s.burst_flip(&mut self.cursor, &mut self.hover, g, self.wait);
                            self.day.lines.extend(line);
                            self.wait = wait;
                            status = st.or(status);
                        }
                    } else if crate::panel::spotted_eye_on() {
                        crate::elog!("{}", crate::panel::marks_key(false));
                    }
                }
                Input::Merc(k, alt) => {
                    // #70 F60 (row 87): 1.15m TacticalKeyHandler 0x136B3..0x1377B call tail 0x8AEED: no merc
                    // switch while an item is on the cursor (0x222B50 != 0), so it cannot move to another merc.
                    if ja1logic::fanfix::on(60) && s.w.held[0] != 0 {
                        self.day.lines.push(format!("merc key {} held", k));
                        continue;
                    }
                    choose_merc_slots(&mut s, &mut self.slots, k as usize, alt);
                    self.cont = self.slots.cont;
                }
                // SlotMouse 0x11714 left button on a face: "cont" shown = go on with the order, else choose the merc
                // (SelectMerc (k, Alt held, quote 1), 0x11B18).
                Input::Face(k) => {
                    self.slot_pt = (k < 8).then(|| crate::slotmouse::face_point(k, s.w.soldiers[k as usize * crate::soldier::REC + 0x180]));
                    s.slot_mouse(&mut self.slots, self.slot_pt);
                    self.cont = self.slots.cont;
                    self.day.lines.push(format!("face {} cont {}", k, (self.cont < 8) as u8));
                }
                Input::Portrait(k, alt) => {
                    // A press is one pass on the face of slot k, then the left button (SlotMouse 0x1196C).
                    use crate::slotmouse::{face_point, slot_takes_mouse, Act};
                    if !crate::slotmouse::pass_runs(s.w.update.screen_drawn) {
                        continue;
                    }
                    let rec = k as usize * crate::soldier::REC;
                    s.slot_mouse(&mut self.slots, Some(face_point(k, s.w.soldiers[rec + 0x180])));
                    let r = &s.w.soldiers[rec..rec + crate::soldier::REC];
                    let act = if slot_takes_mouse(r) { self.slots.left(k, r, s.w.selected) } else { None };
                    match (act, self.gv_t3.as_deref()) {
                        (Some(Act::Cont), Some(g)) => {
                            self.slots.cont = crate::slotmouse::NONE;
                            let out = s.cont(&mut self.cursor, &mut self.hover, g);
                            self.day.lines.push(format!("cont slot {} status {:?}", k, out.status));
                            status = out.status.or(status);
                        }
                        (Some(Act::Select), _) => {
                            // #70 F61 (row 87): 1.15m SlotMouse 0x11B24 calls cave 0x8AF04: CursorItemBack? 0x53660
                            // puts a held item back into the old merc's box before SelectMerc? 0x1148C.
                            if crate::slotmouse::cursor_back_first() {
                                s.cursor_back();
                            }
                            choose_merc_slots(&mut s, &mut self.slots, k as usize, alt);
                        }
                        _ => {}
                    }
                    self.cont = self.slots.cont;
                    // 0x119AE: every road of the left arm ends in WaitLeftUp 0x67C54: the game stops until the release (live, issue #31).
                    if act.is_some() {
                        self.face_press = true;
                    }
                }
                Input::Centre(k) => {
                    let from = (s.cw.view_x, s.cw.view_y);
                    if crate::slotmouse::pass_runs(s.w.update.screen_drawn) && s.centre(k) {
                        let t = i16::from_le_bytes([s.w.soldiers[k as usize * crate::soldier::REC + 0x114],
                                                    s.w.soldiers[k as usize * crate::soldier::REC + 0x115]]) as i32;
                        let l = format!("centre slot {} tile {} view {} {} -> {} {}", k, t, from.0, from.1, s.cw.view_x, s.cw.view_y);
                        crate::elog!("{}", l);
                        self.day.lines.push(l);
                    }
                }
                Input::ViewTo(t) => {
                    let from = (s.cw.view_x, s.cw.view_y);
                    if s.centre_tile(t) {
                        let l = format!("enemy row view tile {} view {} {} -> {} {}", t, from.0, from.1, s.cw.view_x, s.cw.view_y);
                        crate::elog!("{}", l);
                        self.day.lines.push(l);
                    }
                }
                Input::SeesLine => s.sees_key(),
                Input::View(_) | Input::Arrow(_) => {}
                Input::ActItem(kind) => {
                    if !crate::slotmouse::pass_runs(s.w.update.screen_drawn) {
                        continue;
                    }
                    s.act_item(kind);
                }
                Input::Strip { x, y, right, ctrl } => {
                    // 0x141EC, and 0x1462A again before StripClick 0x54F3C: the enemies' turn takes no press on the strip.
                    if !crate::slotmouse::pass_runs(s.w.update.screen_drawn) {
                        continue;
                    }
                    // #123 mod burst (Insert #16242 part 4): a left press on the place of the three cartridges = key B.
                    if !right && !ctrl && s.w.held[0] == 0 && crate::invdraw::on_burst_mark(x, y) && s.burst_mode().is_some() {
                        if let Some(g) = self.gv_t3.as_deref() {
                            let (line, wait, st) = s.burst_flip(&mut self.cursor, &mut self.hover, g, self.wait);
                            self.day.lines.extend(line);
                            self.wait = wait;
                            status = st.or(status);
                        }
                        continue;
                    }
                    if let Some(g) = self.gv_t3.as_deref() {
                        s.strip_click(&mut self.cursor, &mut self.hover, g, x, right, ctrl);
                    }
                }
                Input::Abort { restart } => {
                    // Play stops at once: the rest of the pass (ticks, frame, update end, fuses, leave tests)
                    // does not run, and neither does the leave path.
                    drop(s);
                    self.aborted = Some(restart);
                    self.passes += 1;
                    return;
                }
                Input::Traverse(dir) => {
                    if !s.can_traverse() {
                        continue;
                    }
                    let (v, out) = s.traverse(dir);
                    if v == 1 {
                        // The squad leaves: the rest of the pass does not run (the move loads the new sector).
                        drop(s);
                        self.traversed = Some(out);
                        self.passes += 1;
                        return;
                    }
                }
            }
            // select.md Select soldier step 3: op 200 cursor_select puts the cursor in walk mode (1, 0x8E), also
            // when the merc was chosen by key or the hand emptied in weapon mode.
            s.cursor_select_apply(&mut self.cursor);
        }
        // Section 8 "Click": while an aim or confirm is open the pass runs only its inputs.
        if self.wait.is_some() {
            drop(s);
            for t in status.iter().flat_map(|t| t.split('\n')) {
                self.host.status_msg(t.to_string());
            }
            self.cursor.combat = w.combat;
            self.passes += 1;
            return;
        }
        // A pass with no mouse input runs the key step here.
        if !flags_done {
            Self::key_flags_step(&mut s, &mut self.cursor, &mut self.key_latches, self.key_flags);
        }
        // 0x14635: StripClick on each pass with the mouse in the strip; a press ran it already above.
        let (mx, my) = self.mouse_px.frame_or_out();
        if (182..=198).contains(&my) && !self.mouse_out && !was_paused && !self.pause.paused
            && !inputs.iter().any(|i| matches!(i, Input::Strip { .. }))
            && crate::slotmouse::pass_runs(s.w.update.screen_drawn) {
            if let Some(g) = self.gv_t3.as_deref() {
                let was = s.cw.cursor_drop;
                s.strip_hover(&mut self.cursor, &mut self.hover, g, mx, my);
                if was != 0 && s.cw.cursor_drop == 0 {
                    self.day.lines.push(format!("strip free {} {}", mx, my));
                }
            }
        }
        // TacticalKeyHandler 0x13490, the mouse off the map (asm 0x14308): the frame the mouse leaves the map,
        // unlight the lit portrait, forget the name, hide the path marks, clear the mouse wobble and the cursor
        // tile, and set over_map = 0. The name over the merc and the lit face frame go in this same frame.
        // 0x141EC: in the enemies' turn neither this step nor the hover step runs.
        let mouse_steps = crate::slotmouse::pass_runs(s.w.update.screen_drawn);
        if self.mouse.is_none() && mouse_steps {
            s.off_map(&mut self.cursor, &mut self.hover);
        }
        // Section 8 "Hover": after the inputs, before the ticks (a click took the hover step's place).
        if let (Some(t), false, false, true, Some(g)) = (self.mouse, self.mouse_held, clicked, mouse_steps, self.gv_t3.as_deref()) {
            if overview {
                s.overview_mouse(&mut self.cursor, &mut self.hover, g, &mut self.ov, t, 0, self.shift_alt.0, self.shift_alt.1, 0);
            } else {
                let n = hover_steps(self.hover_per_tick, ticks);
                crate::cursor::hand_clock(10 * ticks as i32);
                for _ in 0..n {
                    s.hover(&mut self.cursor, &mut self.hover, g, t, self.shift_alt.0, self.shift_alt.1);
                }
            }
        }
        if let Some((k, t)) = s.take_marker() {
            put_marker(&mut self.cursor, &mut self.day.lines, k, t);
        }
        // ClearMarksBeforeQuote 0x11418: HidePathMarks(0) clears the AP number 0x229DEC and the cursor tile
        // 0x229D2C; over_map 0x284F13 and the mouse wobble 0x22A47E / 0x22A47C go to 0.
        if s.take_cursor_reset() {
            crate::cursor::clear_marks_before_quote(&mut self.cursor);
        }
        // RedrawMercPortrait 0x336B4: the selected soldier's stop clears the cursor tile 0x229D2C.
        if s.take_marker_clear() && self.cursor.tile != 0xC41 {
            self.cursor.tile = 0xC41;
            self.day.lines.push("cursor tile off".into());
        }
        // CursorModeSet? 0x1C438 (host op 185 click_panel of TacticalClick, SoldierDies, StoryFind).
        if let Some((slot, mode)) = s.take_click_panel() {
            s.apply_click_panel(&mut self.cursor, slot, mode);
        }
        // Port fix P30: a fire order that came while the merc's last shot was not out yet.
        if !self.pause.paused {
            if let Some(m) = s.kept_orders(&mut self.cursor, &mut self.hover, ticks as i32) {
                status = Some(m);
            }
        }
        timer_ticks(&mut s, &mut self.pause, &mut self.cursor, &mut self.scroll, &mut self.day.lines, ticks as u64);
        // panel.md "Pause (key P) and the clock": the loop's blink step.
        self.pause.pass();
        s.fuse_beep_step();
        if let Some(d7) = s.story_step() {
            if self.hover.lit == d7 {
                self.hover.lit = 0x40;
            }
        }
        s.santino_step();
        let r1 = s.frame();
        s.effect_hits();
        let r2 = s.update_end();
        s.fuses();
        // soldier_update.md "Squad lost": op 188 outside a pass's library calls (squad_play not set) moves here,
        // before the leave tests (they test the new sector, as after the death).
        if s.squad_lost() {
            drop(s);
            self.host.squad_lost = false;
            if let Err(m) = self.squad_lost_move(w) {
                crate::elog!("squad lost: {}", m);
            }
            s = Session::new(w, &mut self.host);
        }
        if let Some((k, t)) = s.take_marker() {
            put_marker(&mut self.cursor, &mut self.day.lines, k, t);
        }
        // ClearMarksBeforeQuote 0x11418: HidePathMarks(0) clears the AP number 0x229DEC and the cursor tile
        // 0x229D2C; over_map 0x284F13 and the mouse wobble 0x22A47E / 0x22A47C go to 0.
        if s.take_cursor_reset() {
            crate::cursor::clear_marks_before_quote(&mut self.cursor);
        }
        // RedrawMercPortrait 0x336B4: the selected soldier's stop clears the cursor tile 0x229D2C.
        if s.take_marker_clear() && self.cursor.tile != 0xC41 {
            self.cursor.tile = 0xC41;
            self.day.lines.push("cursor tile off".into());
        }
        // CursorModeSet? 0x1C438 (host op 185 click_panel of TacticalClick, SoldierDies, StoryFind).
        if let Some((slot, mode)) = s.take_click_panel() {
            s.apply_click_panel(&mut self.cursor, slot, mode);
        }
        // MoveMercTo 0x1C7A8: the walk end's TacticalClick (ActiveFrame 0x1BFD9) with the mine detector in hand left
        // its move order: the confirm wait opens now (the original waits inside the pass), or the merc moves.
        if let Some((slot, t)) = s.take_detector_wait() {
            if detector_wait_opens(slot, s.selected(), self.wait.is_some()) {
                if let Some(g) = self.gv_t3.as_deref() {
                    let out = s.detector_pass(&mut self.cursor, &mut self.hover, g, t);
                    self.day.lines.push(format!("detector pass {} wait {}", t, out.wait.is_some() as u8));
                    self.wait = out.wait;
                    status = out.status.or(status);
                }
            }
        }
        let r3 = s.leave_tests();
        let sum = (r0 as u8).wrapping_add(r1 as u8).wrapping_add(r2 as u8).wrapping_add(r3 as u8);
        if sum != 0 {
            if s.pick_screen_due() {
                // Op 344 runs the screen inside the pick-up in the original (CursorItemToSoldier? 0x54EC8, before
                // CursorItemBack? 0x11370 of the leave); here it runs after the pass, so the leave waits for it.
                self.leave_held = true;
            } else {
                // world_load.md section 8: the sector ends; Leave path runs once, then play stops.
                s.leave_path(self.files.as_ref().map(|f| f.0.as_str()));
                self.left = true;
            }
        }
        drop(s);
        for t in status.iter().flat_map(|t| t.split('\n')) {
            self.host.status_msg(t.to_string());
        }
        self.small_panel(w, ticks, self.mouse.is_some() && !overview);
        // panel.md "View modes": the keys of this pass, then the end of a look.
        for i in inputs.iter().filter(|_| !was_paused) {
            if let Input::View(k) = *i {
                self.view_key(w, k);
            }
        }
        if std::mem::take(&mut self.look_view) {
            self.view_key(w, 0);
        }
        if !was_paused {
            self.scroll_pass(w, inputs);
        }
        if let Some(t) = self.ov_jump.take() {
            self.overview_jump(w, t);
        }
        // Section 8 "Hover": the cursor's combat byte is the world's.
        self.cursor.combat = w.combat;
        // Op 219 save_tmp came in this pass: the front-end keeps the file with the sector files.
        if let Some((sec, f)) = self.host.saved_tmp.take() {
            if let Some(slot) = w.tmp_files.get_mut(sec as usize) {
                *slot = Some(f);
            }
        }
        self.passes += 1;
    }
}

impl Play {
    /// A play script closes each message box at once (no game time passes while a box shows): the line
    /// `msgbox TEXT`, and the text is kept for JA1_MSG_PNG. Before it, the `sighting` lines.
    pub(super) fn script_guide(&mut self, sub: bool) {
        // panel.md "The guide's and Brenda's balloons": Subtitles off = `balloon guide X Y` / `balloon brenda X Y`
        // (the face point); Subtitles on = `balloon guide box Q` / `balloon brenda box Q` per part (the text-only
        // merc-face box); the last one is kept for JA1_BALLOON_PNG (drawn over the island map).
        for (op, a) in std::mem::take(&mut self.host.guide_said) {
            if sub {
                for q in crate::sound::npc_parts(op, &a).map(|p| p.2).unwrap_or_default() {
                    self.day.lines.push(format!("balloon {} box {}", crate::balloon::npc_name(op), q));
                }
            } else {
                let (x, y) = crate::balloon::SANTINO;
                self.day.lines.push(format!("balloon {} {} {}", crate::balloon::npc_name(op), x, y));
            }
            self.last_guide = Some((op, a, sub));
            (self.last_balloon, self.last_santino) = (None, false);
        }
    }

    pub(super) fn script_box(&mut self, sub: bool) {
        for k in std::mem::take(&mut self.host.wipes) {
            self.day.lines.push(format!("wipe {}", if k == 0 { "close" } else { "open" }));
        }
        // combat.md "Doors": `door film MEMBER X Y FRAMES`; the last one is kept for JA1_DOOR_PNG.
        for f in std::mem::take(&mut self.host.door_films) {
            let n = crate::flc::Flc::new(&f.3).map(|c| c.frames).unwrap_or(0);
            self.day.lines.push(format!("door film {} {} {} {}", f.0, f.1, f.2, n));
            self.last_door_film = Some(f);
        }
        // LoadPopups? 0x288DC (op 71): `anim popup SLOT FLAG FRAMES` (flag 1 = drown, 0 = injection); the last one
        // is kept for JA1_ANIMPOP_PNG.
        for (slot, flag, selected) in std::mem::take(&mut self.host.popups) {
            let n = match &self.files {
                Some((_, exe)) => crate::popup::frames(exe, slot, selected, flag).map(|f| f.len()).unwrap_or(0),
                None => 0,
            };
            self.day.lines.push(format!("anim popup {} {} {}", slot, flag, n));
            self.last_anim_popup = Some((slot, flag, selected));
        }
        // soldier_update.md "Merc sighting": one line `sighting SLOT HOW FOCUS TEXT` per reaction.
        for r in std::mem::take(&mut self.host.reactions) {
            if r.nat {
                self.day.lines.push(format!("sector line {} {} {}", r.slot, r.how, r.focus.unwrap_or(-1)));
            } else {
                self.day.lines.push(format!("sighting {} {} {} {}", r.slot, r.how, r.focus.unwrap_or(-1), r.text));
            }
            // panel.md "Speech balloon": `balloon SLOT QUOTE TEXT` (the decoded quote); kept for JA1_BALLOON_PNG.
            if let Some(rec) = r.balloon {
                let t = match (&self.files, r.nat) {
                    (Some((iso, exe)), false) => crate::balloon::quote_text(iso, exe, &rec, r.how as i32),
                    (Some((iso, exe)), true) => crate::balloon::nat_text(iso, exe, r.how as i32),
                    (None, _) => Vec::new(),
                };
                // turns.md "Sector line": `balloon SLOT nat SECTOR TEXT`.
                let q = if r.nat { format!("nat {}", r.how) } else { r.how.to_string() };
                self.day.lines.push(format!("balloon {} {} {}", r.slot, q, String::from_utf8_lossy(&t)));
                self.last_balloon = Some((rec, r.how as i32, r.text.clone(), r.nat));
                self.last_santino = false;
                self.last_guide = None;
            }
        }
        for (cat, q) in std::mem::take(&mut self.host.npc_said) {
            let t = match (&self.files, cat) {
                (Some((iso, exe)), 9) => crate::balloon::shared_text(&crate::aim::edt(iso, exe, "SANQUOTE.EDT"), 200 * q as usize),
                _ => Vec::new(),
            };
            self.day.lines.push(format!("speech {} {} {}", cat, q, String::from_utf8_lossy(&t)));
            // panel.md "Santino's balloon" (Subtitles off): `balloon santino X Y` = the face point; JA1_BALLOON_PNG.
            if cat == 9 {
                let (x, y) = crate::balloon::SANTINO;
                self.day.lines.push(format!("balloon santino {} {}", x, y));
                self.last_santino = true;
                self.last_guide = None;
            }
        }
        self.script_guide(sub);
        // strategic.md "The battle show": a script starts the sounds at once and keeps the last box (JA1_BATTLE_PNG).
        // After the Leave path (the screen faded out) the show is dark: the line `battle dark`.
        // Fan fix F28: a fade held back for the show (fade_held) means the show was lit.
        let dark = self.left && self.host.fade_held.take().is_none();
        if dark && !self.host.battle_show.is_empty() {
            self.day.lines.push("battle dark".to_string());
        }
        for ev in std::mem::take(&mut self.host.battle_show) {
            match ev {
                BattleEv::Sound(n) => {
                    self.host.sound.battle(&n);
                }
                BattleEv::Box(s, e, g, t, k) => {
                    self.last_battle = Some((s, (e, g, t), k));
                    self.last_battle_dark = dark;
                }
                _ => {}
            }
        }
        // Loud deaths: one "is dead!" box each, in death order (MercDies? 0x3A4A4).
        for (_, text) in std::mem::take(&mut self.host.morph) {
            if let Some(t) = text {
                crate::events::out(&format!("ev msg {}", t));
                self.day.lines.push(format!("msgbox {}", t));
                self.last_box = Some(t);
            }
        }
        if let Some((t, _)) = self.host.msg_take() {
            self.day.lines.push(format!("msgbox {}", t));
            self.last_box = Some(t);
        }
    }
}

/// CursorModeSet? 0x1C438: the host op 185 click_panel (slot, mode) of the library call that just returned, if any.
/// The click handler applies it inside the call: the original's UseItemAt 0x1D9B8 reads the cursor mode right after
/// TacticalClick returns at 0x1ECFD.
pub fn take_click_panel_now(h: *const crate::host::Ja1Host) -> Option<(i32, i32)> {
    // SAFETY: h.ctx is a PlayHost while a library call of a Session runs; null in the unit tests.
    unsafe {
        if h.is_null() || (*h).ctx.is_null() {
            return None;
        }
        let host = &mut *((*h).ctx as *mut PlayHost);
        host.click_panel.take()
    }
}

/// cursor.md "Tile popups": the popup of tile `t` in the world's view (None when nothing shows).
pub fn popup_of(w: &World, t: i32) -> Option<crate::tilepopup::Popup> {
    let (_, _, left, top) = crate::viewmode::world_window(w);
    crate::tilepopup::which(&w.tiles, &w.ground_items, &w.item_types, t, (w.view_x, w.view_y, left, top, w.view_w, w.view_h), w.cur_sector as i32)
}

/// s16 +0x114 of soldier `slot` (its tile).
/// Insert #15017 + #15787: the game pixel (-1, -1) is no 1.13b mouse place (its mouse stays inside the frame). With
/// #98 ui_revamp it is the band or the stone inside the canvas (`Wide::frame_pixel` None); in every mode it is a
/// pointer over the #107 event log. The mouse-edge scroll skips it.
pub fn no_edge_point(x: i32, y: i32) -> bool {
    (x, y) == (-1, -1)
}

pub fn soldier_tile(w: &World, slot: usize) -> i16 {
    let o = slot * crate::soldier::REC + 0x114;
    i16::from_le_bytes([w.soldiers[o], w.soldiers[o + 1]])
}

/// The game's 10 ms timer, `n` ticks: the library's Timer tick, the blink timer and the tile marker.
/// TacticalTimer? 0x5EF30..0x5EF6F: the small panel's countdown while no merc is lit (0x284F0E = 0x40).
pub fn panel_countdown(w: &mut World, lit: u8) {
    // 0x5EEA4: round_lock2 stops the whole callback.
    if w.update.round_lock2 == 0 && w.small_panel > 0 && lit == 0x40 {
        w.small_panel -= 10;
        if w.small_panel <= 0 {
            w.small_panel = 0;
            w.panel_ends = 1;
        }
    }
}

pub fn timer_ticks(s: &mut Session, pause: &mut crate::pause::Pause, cursor: &mut crate::cursor::CursorState,
               scroll: &mut crate::viewmode::Scroll, lines: &mut Vec<String>, n: u64) {
    timer_ticks_in(s, pause, cursor, scroll, lines, n, Some(true))
}

/// `timer_ticks`; `lib` = false leaves out the library's Timer tick (it ran inside the pass) but keeps the
/// front-end's animation timers.
#[allow(clippy::too_many_arguments)]
/// screen_drawn 0x92DCC while the inventory screen runs: 1 for a pick-up's screen under fan fix F66 (cave 0x2B6A1),
/// else as it was.
pub fn pick_screen_drawn(drawn: u8, from_pick: bool, fan66: bool) -> u8 {
    if from_pick && fan66 {
        1
    } else {
        drawn
    }
}

pub(super) fn timer_ticks_in(s: &mut Session, pause: &mut crate::pause::Pause, cursor: &mut crate::cursor::CursorState,
               scroll: &mut crate::viewmode::Scroll, lines: &mut Vec<String>, n: u64, lib: Option<bool>) {
    // lib: Some(true) = the library's Timer tick (with the animation timers), Some(false) = the animation timers
    // only, None = neither (both ran inside the pass).
    for _ in 0..n {
        crate::enter::noise_tick();
        let (lock2_open, open) = s.round_gates();
        match lib {
            Some(true) => s.tick(),
            Some(false) => s.anims_tick(),
            None => {}
        }
        // TacticalTimer? 0x5EEA4: round_lock2 stops the whole callback, the pause blink timer 0x229D48 too.
        if lock2_open {
            pause.tick();
        }
        let had = cursor.marker_tile != 0xC41;
        crate::cursor::marker_tick(cursor, lock2_open, open);
        crate::cursor::clocks_tick(cursor, lock2_open);
        // TacticalTimer? 0x5EE98: the scroll's hover timer 0x229D28 and delay 0x229D44 go with the blink timer.
        if lock2_open {
            s.loss_tick();
            scroll.hover = scroll.hover.wrapping_sub(10);
            scroll.delay = scroll.delay.wrapping_sub(10);
        }
        if had && cursor.marker_tile == 0xC41 {
            lines.push("marker off".into());
        }
    }
}

/// Section 8 "Test command" after the entry: move order (SLOT, TILE, 0, 0, 0, 0, 0), then TICKS x (tick, frame).
/// Returns the move order's result.
pub fn walk(w: &mut World, host: &mut PlayHost, slot: i32, tile: i32, ticks: u32) -> i32 {
    let mut s = Session::new(w, host);
    let r = s.move_order(slot, tile, 0, 0, 0, 0, 0);
    for _ in 0..ticks {
        s.tick();
        s.frame();
    }
    r
}
