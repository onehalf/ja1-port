use crate::host::{Ja1Host, Ja1World, Rng};
use crate::invscreen::InvScreen;
use crate::world::World;
use ja1logic::ffi::{ja1_clock_steps, ja1_frame_draw, ja1_put_item, ja1_tick};
use std::collections::BTreeSet;
use std::ffi::c_void;
use super::cb::cb_call;
use super::session::Session;
use super::runtime::Play;

/// Host state during play: the random numbers (section 5) and the op numbers already named on stderr.
pub struct PlayHost {
    pub rng: Rng,
    /// Script line `clockseed N` (test only, validate/replay_week.py): the first draw after a day clock step writes
    /// the seed N + day * 0x10000 + minutes, and the island map's opening writes N + 0x7F000000 + day. The other side of
    /// the compare is a guest patch at 0x1F724 and 0x432F4 in the original.
    pub clock_seed: Option<(u32, u64)>,
    /// Script line `setupseed N` (test only, validate/replay_week.py): the next sector move writes the seed N right
    /// before its sector setup. The other side of the compare is a breakpoint at 0x2E918 in the original.
    pub setup_seed: Option<u32>,
    /// Script line `framefree` (test only, validate/replay_week.py): a per-frame draw uses this second seed, so the
    /// main number stream follows the actions and not the frame count. The other side of the compare is a guest patch
    /// at the original's per-frame `call Random` sites.
    pub frame_free: Option<u32>,
    /// `JA1_RNGLOG=1` (test only, validate/replay_week.py): each main-stream draw writes its seed and limit to stderr.
    pub rng_log: bool,
    /// Every op number the host answered (in the order of first use: `order`).
    pub seen: BTreeSet<i32>,
    pub order: Vec<i32>,
    /// Write `host op N` to stderr for each new op.
    pub log: bool,
    /// events.rs: the fight event log (`JA1_EVENTS=1`).
    pub ev: crate::events::EvLog,
    /// The front-end's animation timers (soldier_update.md "The front-end's animation timers").
    pub anims: AnimTimers,
    /// The latest turn banner (host op 194 banner, turns.md Turn start); the front-end's own state.
    pub banner: Option<Banner>,
    /// The latest "… hears a … noise …" line (host op 213 hears_msg, ai.md Hearing a noise).
    pub noise_msg: Option<String>,
    /// #109 Insert #15515 part 12 noise_msgs (JA1_NOISE_MSGS at PlayHost::new): 0 = box, 1 = view line, 2 = log only.
    pub noise_mode: u8,
    /// NPC quotes spoken since the last script log (category, quote): `speech CAT Q TEXT` lines.
    pub npc_said: Vec<(u8, i32)>,
    /// Host ops 302 guide_say / 317 brenda_say since the window or the script last showed them (op, arguments):
    /// the face balloons (panel.md "The guide's and Brenda's balloons").
    pub guide_said: Vec<(i32, Vec<i32>)>,
    /// The window's balloon for op 302 / 317, shown at the call (op, arguments): the original waits inside the say,
    /// so the quote comes before the guide offer (op 319) of the same steps (#36 D). None: `guide_said` keeps it.
    /// The third argument: the screen under the balloon when it is not the island map (`quote_under`).
    pub guide_say: Option<Box<dyn FnMut(i32, &[i32], Option<(&[u8], &[u8; 768])>)>>,
    /// The screen under a guide or Brenda quote of the day's verdict (strategic.md "The day's verdict"): DayEndVerdict
    /// 0x60756 speaks over the day replay screen (GuideSpeech? 0x5F5AC saves and restores the screen that is on), with
    /// the rating word of op 331 from step 5 on. None: the island map.
    pub quote_under: Option<(Vec<u8>, [u8; 768])>,
    /// The window starts the voices of ops 302 / 317 with their balloons (main.rs guide_balloon), not at the op.
    pub voice_later: bool,
    /// Host op 217 end_of_day (soldier_update.md Leaving the sector) came: the window title shows "end of day".
    pub end_of_day: bool,
    /// The selection's UI state (host ops 195..200, select.md); the front-end's own state.
    pub select: SelectUi,
    /// Host op 130 tile_marker (kind, tile) came (cursor.md "Tile marker"); Play puts it in its cursor state.
    pub marker: Option<(i32, i32)>,
    /// ClearMarksBeforeQuote? 0x11418 came with host op 348 walter_say: the original resets the pointer before the
    /// quote's wait loop (HidePathMarks(0): AP number 0x229DEC = 0 and cursor tile 0x229D2C = 0xC41; over_map 0,
    /// mouse wobble 0). Play clears its cursor.
    pub cursor_reset: bool,
    /// RedrawMercPortrait? 0x336B4 came with host op 139 step_sound_stop of StopAnim: the panel redraws and the
    /// selected soldier's stop clears the cursor tile 0x229D2C = 0xC41 (not with opt_onscreen 2+). Play clears its
    /// cursor tile; the portrait redraw is the front-end's whole-frame draw.
    pub marker_clear: bool,
    /// The window: when the first message box in the inventory screen ended (ShowMessage? 0x27CCA Unlock? frees the
    /// round lock that the screen's Lock?(0) took, so 1.13b time runs from there; #70 row 73).
    pub inv_box_end: Option<crate::dostime::Instant>,
    /// CursorModeSet? 0x1C438 came with host op 185 click_panel (slot, mode) of TacticalClick, SoldierDies and
    /// StoryFind: Play sets the cursor mode and runs MoveCursorState on that slot after the call.
    pub click_panel: Option<(i32, i32)>,
    /// Op 206 pal_cycle during play (the ambient step of the tactical tick, Pal Cycling on): palette rotates
    /// (first, last) that the window or the script has not applied yet.
    pub pal_rot: Vec<(i32, i32)>,
    /// The world of the library call now running (set by `Session` before each call; null between calls): host
    /// ops 55 and 199 run Hide path marks on it.
    pub world: *mut Ja1World,
    /// soldier_update.md "Squad lost": the Play and the world of the running `Play::pass` (null else); host op 188
    /// moves to sector 59 inside the death with them.
    pub squad_play: *mut Play,
    pub squad_world: *mut World,
    /// The inventory screen while it is open (section 8 "Inventory screen"; null otherwise): its host ops go to it.
    pub inv: *mut InvScreen<'static>,
    /// The end-of-day screen (section 8 "End-of-day screen"); None = no front-end for it: its ops answer 0.
    pub eod: Option<crate::eod::EodHost>,
    /// The sunrise screen of op 304 (strategic.md "The sunrise screen"); None: no screen.
    pub sunrise: Option<crate::sunrise::Sunrise>,
    /// world_load.md section 9: the morning and the sunrise run (op 221 inv_poll answers 1: stop).
    pub day_phase: bool,
    /// Host op 304 sunrise_show came (section 9 step 3: the window title shows "Day N").
    pub sunrise_shown: bool,
    /// Host op 303 day_ask (kind, wait_row, go_row, number): the answer (section 9 step 4). None: answer 0.
    pub day_ask: Option<Box<dyn FnMut([i32; 4]) -> u32>>,
    /// The kind of the last op 303.
    pub day_ask_args: Option<[i32; 4]>,
    /// Script mode: called with the op 303 values before the answer (JA1_ASK_PNG pictures).
    pub ask_show: Option<Box<dyn FnMut([i32; 4])>>,
    /// The day's verdict (strategic.md): the score of op 331 rating_word (None = no op 331 came).
    pub rating: Option<i32>,
    /// Op 330 home_lost_msg came.
    pub home_lost: bool,
    /// The profiles of op 305 merc_gone, in order (section 9, the strategic screen opening).
    pub gone: Vec<i32>,
    /// The guide's advice (strategic.md; the last step of the strategic screen opening): the quotes of op 317
    /// brenda_say, in order.
    pub brenda: Vec<i32>,
    /// The world's `last_quote` while a session runs (npc_quote).
    pub last_quote: [u8; 6],
    /// The world's `quote_member` while a session runs (merc_quote).
    pub last_member: u8,
    /// The answer to op 319 guide_offer ("Accept this native guide?"). The opening runs before the map shows, so
    /// the front-end cannot ask the player; false (no) by default.
    pub guide_yes: bool,
    /// The window's question for op 319 (profile → answer); None: `guide_yes`.
    pub guide_ask: Option<Box<dyn FnMut(i32) -> bool>>,
    /// Op 345 disarm_ask (combat.md "Disarming an explosive"): the script's answers (`disarm Y|N` lines), used
    /// first, in order.
    pub disarm_answers: std::collections::VecDeque<bool>,
    /// The window's merc-face question for op 345 (text, profile, nickname → answer); None and no script answer: no.
    pub disarm_win: Option<Box<dyn FnMut(&[u8], u8, &[u8]) -> bool>>,
    /// Op 215 fade with no end-of-day screen open, in the window: FadePalette? 0x52908 on the tactical picture (steps, from, to).
    pub fade_win: Option<Box<dyn FnMut(i32, i32, i32)>>,
    /// Fan fix F28 (#70 row 17): the leave path's op 215 fade (steps, from, to) came after battle show steps of the
    /// same pass; the show plays lit first, then this fade runs.
    pub fade_held: Option<(i32, i32, i32)>,
    /// StoryFind 0x6179C runs inside one pass, and the original waits inside each quote: the window shows what the scene queued
    /// so far (merc balloons, Brenda) and redraws the picture, at each Brenda quote and fade.
    pub scene_win: Option<Box<dyn FnMut()>>,
    /// ShowMercMessage? 0x299B8 waits inside the call, and a right click on its balloon skips the view move: the rest
    /// of the pass reads the old view (on screen tests, blast volume). The window shows each merc balloon at op 54 /
    /// op 202 inside the pass (not in the story scene, which has `scene_win`).
    pub balloon_win: Option<Box<dyn FnMut()>>,
    /// The window's door films at op 210 inside the pass (PlayDoorFx 0x3B03C plays them inside the move; #14168).
    /// None: the films wait in `door_films` for the end of the pass (script mode logs them there).
    pub film_win: Option<Box<dyn FnMut()>>,
    /// The window's op 71 popups inside the pass (LoadPopups? 0x288DC shows them inside the call; #14168). None: they
    /// wait in `popups` for the end of the pass.
    pub popup_win: Option<Box<dyn FnMut()>>,
    /// The timer ticks of the balloons that `balloon_win` showed in this pass: (release wait, locked wait). The
    /// library's Timer tick of these ticks runs inside the pass (`timer_in_pass`), as the original's timer runs in
    /// the wait; the window runs the front-end's timers of them after the pass (no session may run inside a pass).
    pub balloon_owed: (u64, u64),
    /// `balloon_win` showed a balloon in this pass (op 157 restores the mouse behind it).
    pub balloon_shown: bool,
    /// `ja1_story_find` runs (ops 317 and 215 call `scene_win`).
    pub story_scene: bool,
    /// The window closed in `scene_win`.
    pub scene_closed: bool,
    /// The last op 345 question: text, profile, nickname (JA1_DISARM_PNG).
    pub disarm_last: Option<(Vec<u8>, u8, Vec<u8>)>,
    /// #86 action_chance: the raw disarm chance shown on the last op 345 kind 0 box (None = no label).
    pub disarm_chance: Option<i32>,
    /// Op 292 corpse_ask (strategic.md "Corpse export"): the script's answers (`corpse Y|N` lines), used first.
    pub corpse_answers: std::collections::VecDeque<bool>,
    /// The window's question for op 292 (cost, can_pay → answer); None and no script answer: no.
    pub corpse_win: Option<Box<dyn FnMut(i32, bool) -> bool>>,
    /// The last op 292 question: cost, can_pay (JA1_CORPSE_PNG).
    pub corpse_last: Option<(i32, bool, bool)>,
    /// Op 297 raise_offer (strategic.md "Salary raise" step 3): the script's presses (`raise up|down|ok|no ...`
    /// lines, one line per box; 0 NO, 1 OK, 2 down, 3 up), used first.
    pub raise_presses: std::collections::VecDeque<Vec<usize>>,
    /// The window's salary box for op 297 (profile, nickname, start offer → offer, 0 = NO); None and no script
    /// line: NO.
    pub raise_win: Option<Box<dyn FnMut(u8, &[u8], i16) -> i16>>,
    /// The last op 297 box: profile, nickname, start offer, the script's presses (JA1_RAISE_PNG).
    pub raise_last: Option<(u8, Vec<u8>, i16, Vec<usize>)>,
    /// The profiles of op 319 guide_offer, in order.
    pub offers: Vec<i32>,
    /// Section 9 step 1, "Not enough funds" (strategic.md): the script's polls (x, y, buttons, the answer to an op
    /// 275 pd_ask in that poll), used when `pay_win` is None; none left: op 221 answers 1 (stop).
    pub pay_polls: std::collections::VecDeque<(i32, i32, i32, bool, i32)>,
    /// The script's value of op 272 pd_elapsed in the current poll (the fifth number of the `pay` line).
    pub pay_ms: i32,
    /// The answer to the next op 275 pd_ask (from the last script poll).
    pub pay_answer: bool,
    /// The window's poll (the shown messages of op 270, newest last; true when op 268 came since the last poll) →
    /// (x, y, buttons), None = the window closed (stop).
    pub pay_win: Option<Box<dyn FnMut(&[i32], &crate::dayloop::PayView, bool) -> Option<(i32, i32, i32)>>>,
    /// The window's answer to op 275 pd_ask (team slot, family).
    pub pay_ask: Option<Box<dyn FnMut(i32, i32) -> bool>>,
    /// Script mode: called at each script poll (shown messages, None) and each op 275 (messages, Some((team slot,
    /// family))), for the dialog's pictures (JA1_PAY_PNG, JA1_PAY_ASK_PNG).
    pub pay_shot: Option<Box<dyn FnMut(&[i32], &crate::dayloop::PayView, Option<(i32, i32)>)>>,
    /// The dialog's picture state besides the messages (ops 233/234, 269, 274, 278..280).
    pub pay_view: crate::dayloop::PayView,
    /// Op 276 pd_quote: the profile whose PST quote 0 the balloon of op 277 speaks.
    pub pay_quote: i32,
    /// Op 277 pd_balloon in order: (team slot, face x, profile); `pay balloon K X P` lines.
    pub pay_said: Vec<(i32, i32, i32)>,
    /// The window's balloon of op 277 (team slot, face x, profile, Subtitles), over the dialog's picture.
    /// The last argument: his mute switch is on (mute.rs).
    pub pay_say: Option<Box<dyn FnMut(i32, i32, i32, bool, bool)>>,
    /// Ops 289 cp_quote / 291 hate_quote (`MercSay`): the window or the script shows the boxes.
    pub merc_say: Option<Box<dyn FnMut(MercSay)>>,
    /// The `MercSay` of the last morning, for the script's `complain` lines.
    pub merc_said: Vec<MercSay>,
    /// Script mode: the picture of op 280 (JA1_PAY_END_PNG) and of op 277 (JA1_PAY_BALLOON_PNG).
    pub pay_end_shot: Option<Box<dyn FnMut(&crate::dayloop::PayView, Option<(i32, i32, i32, bool)>)>>,
    /// Script mode: called after each op 274 (JA1_PAY_BLINK_PNG: the first picture with the blink on).
    pub pay_blink_shot: Option<Box<dyn FnMut(&crate::dayloop::PayView)>>,
    /// Host op 301 payroll_show (strategic.md "The payroll screen"): the window shows the screen, the script draws
    /// it, over `under` (the replay screen as it is at the end of the day replay; None: the island map); returns the
    /// script line `payroll steps N sounds A B`.
    pub payroll_show: Option<Box<dyn FnMut(Option<&[u8]>) -> Option<String>>>,
    /// strategic.md "The day-end screen": the window waits for OK button `b` (15 on the replay screen `shot` with
    /// its palette, 16 on the payroll screen: None, the window keeps its own picture); no hook (script): no wait.
    pub dayend_win: Option<Box<dyn FnMut(&mut World, u8, Option<(&[u8], &[u8; 768])>) -> i32>>,
    /// strategic.md "The day-end screen": DayEndScreen? 0x65BD4 ends with a 24 step fade out (FadePalette? 0x52908,
    /// 256 -> 0) in the POSTPAN.PCC palette after the payroll wait and DayEndBankrupt?, or on the replay screen `shot`
    /// when the verdict ends the game (None: the payroll screen of the window); None (script): no fade.
    pub dayend_fade: Option<Box<dyn FnMut(Option<(&[u8], &[u8; 768])>)>>,
    /// panel.md "The mouse pointer": the window's pointer shape set by the morning (201 at op 301 and op 278, 0 at
    /// op 226 with 0 in the Not enough funds dialog and at op 287 xp_end).
    pub pointer: Option<Box<dyn FnMut(i32)>>,
    /// DayEndScreen? 0x65C16: ShowMouse? 0x673AC after DayReplay, before the verdict and the OK waits (Insert #14673 bug 2:
    /// the tactical map hid the window pointer and nothing showed it again). The shape stays.
    pub show_mouse: Option<Box<dyn FnMut()>>,
    /// The mouse limit of the morning's host ops (mouselimit::of_op).
    pub mouse_limit: Option<Box<dyn FnMut(crate::mouselimit::Limit)>>,
    /// The mouse place of the morning's host ops (mouselimit::place_of_op).
    pub mouse_place: Option<Box<dyn FnMut(i32, i32)>>,
    /// #107 mod event_log (Insert #15255 slice 1 (c)): the script run draws the log window after each pass, as the
    /// window does (validate/mods_diff.py run c proves that the draw changes no game state).
    pub log_draw: Option<Box<dyn FnMut(&World)>>,
    /// Host ops 282..287 of the morning stat changes (strategic.md "The experience count"): the op and its
    /// arguments; returns a script line (the count of op 283 and the end of op 287).
    pub xp_op: Option<Box<dyn FnMut(i32, &[i32]) -> Option<String>>>,
    /// The `payroll ..` lines of the morning (day_steps moves them to the script lines).
    pub payroll_lines: Vec<String>,
    /// The texts of op 270 pd_message since the dialog began (0, 1, 2), the ops 275 (team slot, family, answer) in
    /// order, op 268 came since the last poll, and the start of the blink timer (op 271).
    pub pay_msgs: Vec<i32>,
    pub pay_asks: Vec<(i32, i32, bool)>,
    pub pay_redraw: bool,
    pub pay_timer: Option<i64>,
    /// Section 9 step 2, the office (strategic.md "The office"): the script's polls (x, y, buttons; bit 0 = a left
    /// press, bit 1 = the key V, bit 2 = a right press, bit 3 = the key Return), used when `office_win` is None; none
    /// left: the office ends as after Sleep. While the team ledger is open a poll with bit 0, 2 or 3 closes it.
    /// While the slot list is open (strategic.md "Save Game and Restore Game") every poll goes to it: B = the
    /// buttons held (bit 0 left, bit 1 right), with the key bytes of a `slots` line.
    pub office_polls: std::collections::VecDeque<(i32, i32, i32, Vec<u8>)>,
    /// Script line `aimdebt P N`: written when A.I.M. opens (the menu lines of a new game run after the parse).
    pub aim_debt: Option<(usize, u16)>,
    /// The window's office loop: returns when Sleep ended it (0), the window closed (1) Leave ended it (2) or Exit to DOS ended it (3).
    pub office_win: Option<Box<dyn FnMut(&mut World, &mut u32) -> i32>>,
    /// Script mode: the last office picture and its palette (6-bit), for JA1_OFFICE_PNG.
    pub office_shot: Option<Box<dyn FnMut(&[u8], &[u8; 768])>>,
    /// Script mode: the team ledger page when it opens, for JA1_LEDGER_PNG.
    pub ledger_shot: Option<Box<dyn FnMut(&[u8], &[u8; 768])>>,
    pub switchbox_shot: Option<Box<dyn FnMut(&[u8], &[u8; 768])>>,
    /// Script mode: the slot list after each of its polls, for JA1_SLOTS_PNG.
    pub slots_shot: Option<Box<dyn FnMut(&[u8], &[u8; 768])>>,
    /// Script mode: the A.I.M. screen after each of its polls that does not end it, for JA1_AIM_PNG.
    pub aim_shot: Option<Box<dyn FnMut(&[u8], &[u8; 768])>>,
    /// The stdout lines of the office (`office click K`, `office msg`, `office sleep`) and the window closed in it.
    pub office_lines: Vec<String>,
    pub office_quit: bool,
    /// `DAT\QUESTS.DAT` from the game folder, else the CD (section 9; op 307 quest_record). None: op 307 gives 250 zero bytes.
    pub quests: Option<Vec<u8>>,
    /// `DAT\EXPLODE.DAT` from the game folder, else the CD (combat.md Craters and blast leftovers; op 86 open_patch kind 5) and the read
    /// position while it is open (ops 96 seek, 87 read, 88 close).
    pub explode: Option<Vec<u8>>,
    pub explode_pos: Option<usize>,
    /// The tmp file made by op 219 save_tmp (sector `cur_sector`, bytes); `Play::pass` moves it into
    /// `World::tmp_files` when the session ends (the session's C view cannot reach the front-end world).
    pub saved_tmp: Option<(u8, Vec<u8>)>,
    /// Host op 188 squad_lost came in this pass: `Play::pass` runs soldier_update.md "Squad lost" after the update.
    pub squad_lost: bool,
    /// The status line message (section 8 "Time compression": key C refused, op 314 guards_msg); None = none.
    pub status: Option<String>,
    /// A message box to show (panel.md "Tactical messages"): text and time limit in ms (host ops 203, 326).
    pub msg_box: Option<(String, u32)>,
    /// The text of `msg_box` that has its `ev msg` line (`msg_log`).
    pub msg_told: Option<String>,
    /// Loud deaths (op 186 death_show with quiet 0) in order: the slots whose death morphs the window plays (panel.md
    /// "Faces"). A queue: two deaths in one batch of ticks (a slow frame) each keep their morph, as MercDies? 0x3A4A4
    /// plays it inside each death (a single slot dropped the first: smoke 38_window_squad_lost under load, 2026-11-07).
    /// Each entry keeps its own "NAME is dead!" text (None with the inventory open): MercDies? shows the box
    /// (MsgMercText 0x3A65C, 800 ms) right after the morph frames of that death, so two deaths show two boxes.
    pub morph: Vec<(u8, Option<String>)>,
    /// Message boxes that show one after the other once `msg_box` closed (cursor.md "Debug keys (level 4)", key E).
    pub msg_more: Vec<String>,
    /// cursor.md "Debug keys (level 4)": the soldier whose debug pages show next (Ctrl+P, Shift+left click).
    pub debug_pages: Option<usize>,
    /// strategic.md "The battle show": ops 332 / 333 / 334 of the pass in order; the window plays them after the pass
    /// (sounds, waits, boxes), a script starts the sounds and keeps the last box.
    pub battle_show: Vec<BattleEv>,
    /// strategic.md "The day replay": the day's events of op 89 replay_event (from, to, code) in order; the list
    /// empties at the first sector entry of a day (`replay_fresh`).
    pub replay_events: Vec<[u8; 3]>,
    pub replay_fresh: bool,
    /// Ops 355 replay_anim / 356 replay_draw of `ja1_day_replay` as sounds and waits; the day steps play them.
    pub replay_show: Vec<ReplayEv>,
    /// strategic.md "The replay pictures": the replay screen while `ja1_day_replay` runs (None: sounds only).
    pub replay_pic: Option<crate::replaypic::ReplayPic>,
    /// The fifth flag picture of the last day replay with its palette (JA1_REPLAY_PNG).
    pub replay_mid: Option<(Vec<u8>, [u8; 768])>,
    /// The last picture of the last day replay with its palette: the day's verdict draws its rating word on it
    /// (strategic.md "The day's verdict" step 5; JA1_RATING_PNG = that picture with the word).
    pub replay_last: Option<(Vec<u8>, [u8; 768])>,
    /// The start picture of the last day replay (the screen when the replay showed no picture).
    pub replay_start: Option<Vec<u8>>,
    /// Op 344 cursor_to_soldier (port_api.md): the merc whose inventory screen opens after the pass with the
    /// picked-up item on the cursor.
    pub pick_inv: Option<i32>,
    /// pick_inv came from op 344 (CursorItemToSoldier: the screen opens with the cursor item's info box).
    pub pick_info: bool,
    /// panel.md "Clicks on the bottom strip": op 350 mouse_to (x, y) for the window to warp the mouse to.
    pub mouse_to: Option<(i32, i32)>,
    /// The mouse at the start of the pass (pointer::turn_mouse).
    pub mouse_now: (i32, i32),
    /// A move of pointer::turn_mouse in this pass; see `Play::pass`.
    pub turn_warp: Option<(i32, i32)>,
    /// Insert #15791: op 157 with P19 came in this pass (pointer::turn_refresh); see `Play::pass`.
    pub turn_refresh: bool,
    /// Op 157 came in this pass behind a balloon of the pass: MouseRestorePos2? (NewTurn? 0x12A44, InterruptTurn? 0x13150) stands
    /// behind SelectMerc?, so the window puts the mouse back again when the balloon ends.
    pub turn_back: bool,
    /// From op 147 mouse_save (EndTurn?) to op 157 mouse_refresh: the game does not read the mouse queue and the pointer is off.
    pub mouse_hold: bool,
    /// Op 352 weapon_cursor came: the cursor value follows the hand item after the strip click.
    pub weapon_due: bool,
    /// Op 351 wait_up (button): StripClick 0x54F3C ends in WaitLeftUp 0x67C54 or WaitRightUp 0x67C68; the window stops the game until the release.
    pub wait_up: i32,
    /// soldier_update.md "Merc sighting": the bytes of the last op 184 merc_sees, and the reactions (loop head and
    /// op 54 merc_message) in order.
    pub sight: crate::sighting::Sight,
    pub reactions: Vec<crate::sighting::Reaction>,
    /// Op 183 loss_msg (slot, amount, part) waiting for `loss_flush`: the library's calls see only `Ja1World`.
    pub loss_new: Vec<(i32, i32, i32)>,
    /// turns.md "New turn" step 14 e: the view wipes of ops 164 view_save (0 = close) and 165 view_restore (1 = open)
    /// in order; the window plays them (wipe.rs), a script logs `wipe close` / `wipe open`.
    pub wipes: Vec<u8>,
    /// combat.md "Doors" (op 210 door_anim): the door films of the pass in order (member, x, y, FLC bytes); the
    /// window plays them after the pass, a script logs them (`door film MEMBER X Y FRAMES`).
    pub door_films: Vec<(String, i32, i32, Vec<u8>)>,
    /// LoadPopups? 0x288DC (host op 71) came: the drown (flag 1) / injection (flag 0) popups of the pass in order
    /// (slot, flag, selected slot at the call). The window grows the picture over the slot after the pass; a script
    /// logs `anim popup SLOT FLAG FRAMES`.
    pub popups: Vec<(u8, i32, u8)>,
    /// sound.md: the effect bank, channels and mix.
    pub sound: crate::sound::Sound,
    /// The "sees enemies" line made by host op 197 during a session; the session puts it into the world.
    pub sees_text: Option<Vec<u8>>,
    /// The day bar length of the last op 309 day_bar (turns.md The day clock), kept for the status line.
    pub day_bar: i32,
    /// The item store records (type, count, condition) in list order while a session runs (`Session` moves
    /// `World::stash_records` in and back): host ops 264 stash_put and 308 stash_take.
    pub stash: Vec<[u8; 3]>,
}

/// ToggleMessage 0x3F994: the switch byte flips (xor 1) and the word gets " on" / " off" (the same bytes the
/// original appends from 0x9A04F / 0x9A069). The caller shows the text in the status box.
pub fn toggle_text(word: &str, switch: &mut u8) -> String {
    *switch ^= 1;
    format!("{}{}", word, if *switch != 0 { " on" } else { " off" })
}

/// panel.md "Toggle switch" step 1: Show Paths goes off. The library's Hide path marks runs while the switch is
/// still on (the caller flipped it already) with force = 1 when path_preview != 0. Returns marks_n before.
pub fn show_paths_off(w: &mut World, host: &mut PlayHost) -> i32 {
    let before = w.update.marks_n;
    crate::ctlpanel::set(w, 7, 1);
    let force = (w.path_preview != 0) as i32;
    Session::new(w, host).hide_path_marks(force);
    crate::ctlpanel::set(w, 7, 0);
    before
}

/// The gates of the Timer tick's steps 1-2 (soldier_update.md "Timer tick"): the animation timers run only while
/// both round locks are 0.
pub fn timer_gates_open(round_lock2: u8, round_lock: u8) -> bool {
    round_lock2 == 0 && round_lock == 0
}

/// TacticalKeyHandler case 0x20 (Space, the next merc): no step in a fight while the screen is not drawn or the
/// view is held, and none with an item on the cursor.
pub fn space_blocked(combat: bool, drawn: bool, view_hold: bool, held: bool) -> bool {
    (combat && (!drawn || view_hold)) || held
}

/// Op 264 stash_put: the sorted insert of `assign_items::ItemStore::put` (no store list shown here).
pub fn stash_put(recs: &mut Vec<[u8; 3]>, t: u8, q: u8, c: u8) -> u32 {
    let mut st = crate::assign_items::ItemStore { view: 0, records: std::mem::take(recs),
                                                  cur: crate::assign_items::NONE, top: 0, shown: [0; 4], v: 0 };
    let r = st.put(t, q, c);
    *recs = st.records;
    r
}

/// Op 308 stash_take (port_api.md): 1 when the store holds a record of type `t`; with `take` the first such
/// record goes out. The original misses the record when it is the last of the list and take = 0: the port does
/// the same. SPEC GAP: Shift (a whole stack) is not read: the day start runs without the keyboard.
pub fn stash_take(recs: &mut Vec<[u8; 3]>, t: u8, take: bool) -> u32 {
    match recs.iter().position(|r| r[0] == t) {
        None => 0,
        Some(i) if !take && i + 1 == recs.len() => 0,
        Some(i) => {
            if take {
                recs.remove(i);
            }
            1
        }
    }
}

/// combat.md "walter_say": the clip `wp<q>.8` of the CD archive WPRO\WPRO1 (q < 0x3C) or WPRO\WPRO2 and the decoded
/// record q (200 bytes) of EDT\WALQUOTE.EDT; None / "" when a file or member is missing.
pub fn walter_files(iso: &str, exe: &str, q: i32) -> (Option<Vec<u8>>, String) {
    let arc = if q < 0x3C { "WPRO\\WPRO1" } else { "WPRO\\WPRO2" };
    let clip = crate::iso::Iso::open(iso)
        .ok()
        .and_then(|mut cd| cd.read(arc).ok())
        .and_then(|a| crate::panel::archive_member(&a, &format!("WP{}.8", q)).ok());
    let edt = crate::aim::edt(iso, exe, "WALQUOTE.EDT");
    let at = (q.max(0) as usize) * 200;
    let text = crate::msgbox::game_text(&crate::balloon::shared_text(&edt, at));
    (clip, text)
}

/// Op 203 enemies_msg: MsgEnemiesNearby 0x1B0EC's text and milliseconds.
pub const NEARBY_MSG: (&str, u32) = ("Enemies nearby!", 1500);

/// The box of op 203: text and milliseconds. msgtext_diff reads this same function.
pub fn nearby_box() -> (String, u32) {
    (NEARBY_MSG.0.to_string(), NEARBY_MSG.1)
}
/// A status line message box stays this long (MsgStrInt 0x27CE0).
pub const STATUS_MS: u32 = 25000;

/// The status line text of op 314 guards_msg (count, number) (MsgStrInt 0x27CE0, turns.md The day clock).
pub fn guards_text(count: i32, number: i32) -> String {
    if count == 1 {
        format!("1 Guard arrives in sector {}", number)
    } else {
        format!("{} Guards arrive in sector", count)
    }
}

/// R (`sector_replay`, 60 x 9 bytes) of the world of the running library call.
/// LoadQuestRecord 0x614D4 (op 307): record `n` of DAT\QUESTS.DAT, bytes 250 (n - 5) .. + 249, into `out`.
/// Zero past the end of the file (the original reads short and keeps the old buffer; the game asks only for real records).
pub fn quest_record(quests: Option<&[u8]>, n: i32, out: &mut [u8]) {
    out.fill(0);
    if let (Some(q), Ok(start)) = (quests, usize::try_from((n as i64 - 5) * 250)) {
        for (i, b) in out.iter_mut().take(250).enumerate() {
            *b = q.get(start + i).copied().unwrap_or(0);
        }
    }
}

/// RecordReplayEvent 0x3FA04 (op 89): one record (from, to, code). The original appends the 3 bytes to replay.rec
/// and counts them in the word 0x22A46E; the port keeps the records with the world.
pub fn record_replay_event(log: &mut Vec<[u8; 3]>, from: i32, to: i32, code: i32) {
    log.push([from as u8, to as u8, code as u8]);
}

/// The count word 0x22A46E of RecordReplayEvent 0x3FA04.
pub fn replay_count(log: &[[u8; 3]]) -> u32 {
    log.len() as u32 & 0xFFFF
}

pub(super) unsafe fn replay_table(host: &PlayHost) -> Option<Vec<u8>> {
    if host.world.is_null() || (*host.world).sector_replay.is_null() {
        return None;
    }
    Some(std::slice::from_raw_parts((*host.world).sector_replay, 540).to_vec())
}

/// strategic.md "The day replay", host op 355: the steps of one animation's sound timeline.
#[derive(Clone, Debug, PartialEq)]
pub enum ReplayEv {
    /// A `FX\REPLAY` member (`.8` added) on an effect channel at 11025 Hz with this volume.
    Sound(&'static str, i32),
    /// Effect e of the tactical bank (the merc's DIE.8) at 11025 Hz with this volume.
    Fx(i32, i32),
    /// A wait (ms).
    Wait(u32),
    /// A picture of the replay screen (320 x 200, the map palette; strategic.md "The replay pictures").
    Frame(Vec<u8>),
}

/// strategic.md "The replay pictures": which pictures of a replay timeline a player sees. The original draws each
/// step straight into the VGA memory and then the next step at once; only a wait keeps a picture on the screen. So a
/// picture is shown when the next picture or wait after it (sounds take no time) is a wait, or when it is the last
/// one. A picture with another picture right behind it (the clean cell before an explosion frame) is not shown.
pub fn replay_shown(ev: &[ReplayEv]) -> Vec<bool> {
    let mut shown = vec![false; ev.len()];
    let mut next_frame = false;
    for (i, e) in ev.iter().enumerate().rev() {
        match e {
            ReplayEv::Frame(_) => {
                shown[i] = !next_frame;
                next_frame = true;
            }
            ReplayEv::Wait(_) => next_frame = false,
            _ => {}
        }
    }
    shown
}

/// The sound timeline of host op 355 replay_anim (k, a1, a2, a3) (strategic.md "The day replay").
pub fn replay_steps(k: i32, a: [i32; 3]) -> Vec<ReplayEv> {
    use ReplayEv::*;
    match k {
        0 if a[2] != 0 => vec![Wait(3 * 90), Sound("WHOOSH", 88), Wait(5 * 90 + 90)],
        0 => vec![Wait(9 * 90)],
        1 if a[0] == a[1] => vec![],
        1 => (0..9).flat_map(|_| [Sound("MARCH2", 88), Wait(150)]).collect(),
        2 if a[1] == 0 => vec![Sound("BATTLE", 88), Wait(30)],
        2 => vec![Wait(30)],
        3 => vec![Sound("BURN", 88), Wait(11 * 90), Sound("ASHES", 88), Wait(11 * 90 + 90)],
        4 => (0..3).flat_map(|i| [Sound("EXPLODE", 104), Wait(if i == 0 { 400 } else { 200 }), Wait(if i == 2 { 600 } else { 400 })]).collect(),
        5 => vec![Fx(0x30 + 4 * a[2], 50), Wait(10 * 20 + 450 + 10 * 30 + 600 + 10 * 20)],
        _ => vec![],
    }
}

/// One step of the battle show (strategic.md "The battle show").
#[derive(Clone, Debug, PartialEq)]
pub enum BattleEv {
    /// Op 332 k 2 / 3 / 4: the speech channel plays this `FX\BATTLE` member.
    Sound(String),
    /// Op 332 k 5: SpeechRefill? 0x5CCF8, one stream refill and no wait (no loop at its 3 call sites).
    WaitSound,
    /// Op 332 k 6: the speech channel stops.
    Stop,
    /// Op 333 battle_wait (ms).
    Wait(u32),
    /// Op 334 battle_box (s, enemies, guards, tappers, kind).
    Box(i32, u8, u8, u8, i32),
    /// Op 332 k 9 (fan fix F27 only): the last key byte (0x95DC3) is cleared.
    ClearKey,
}

/// The text of op 335 battle_msg (t, n) (strategic.md Sector battles); n = the sector number s + 1.
pub fn battle_text(t: i32, n: i32) -> String {
    match t {
        0 => format!("Mine explodes, killing enemy in sector {}", n),
        1 => format!("GUARDS REGAIN SECTOR {}", n),
        2 => format!("ENEMY DEFEATED IN SECTOR {}", n),
        3 => format!("ENEMIES GAIN SECTOR {}", n),
        4 => format!("NATIVES LOSE SECTOR {}", n),
        _ => format!("GUARDS DEFEATED IN SECTOR {}", n),
    }
}

/// The status line text when key C is refused (turns.md "Time compression").
pub const NO_COMPRESS: &str = "Can't compress time, there are enemies nearby!";

/// The clock on the status line: `H:MM` (clock_hour, clock_minute with two digits; section 8).
pub fn clock_text(w: &World) -> String {
    format!("{}:{:02}", w.clock.hour, w.clock.minute)
}

/// The front-end's UI state that the selection ops (select.md host ops 195..200) change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectUi {
    /// Op 195 select_light: the last light kind per slot (5 = off, 0xC = on; 0 = never set).
    pub lights: [u8; 48],
    /// Op 196 panel_view: the view window in view mode 3 (columns, rows) once a selection moved the panel.
    pub panel: Option<(i32, i32)>,
    /// Op 196: the panel timer (3000 when the selection moves the panel).
    pub panel_timer: i32,
    /// The mouse pointer's y (pixels) as op 196 sees it; op 196 can move it 14 pixels up.
    pub mouse_y: i32,
    /// Op 197 sees_msg: the slot of the latest "… sees N enemies!" message.
    pub sees_msg: Option<i32>,
    /// Op 199 cursor_state: the soldier the cursor was last updated for.
    pub cursor_slot: Option<i32>,
    /// Op 200 cursor_select: the cursor (state, cursor number); (1, 0x8E) = "a merc is selected".
    pub cursor: Option<(i32, i32)>,
}

impl Default for SelectUi {
    fn default() -> SelectUi {
        SelectUi {
            lights: [0; 48],
            panel: None,
            panel_timer: 0,
            mouse_y: 0,
            sees_msg: None,
            cursor_slot: None,
            cursor: None,
        }
    }
}

impl SelectUi {
    /// select.md "Panel view (op 196)": the new view_y. The window becomes 20 x 13 (182 pixels high), the panel
    /// timer 3000; with the mouse at y >= 182 and room below, the view scrolls 14 pixels down and the mouse 14 up.
    pub fn panel_view(&mut self, view_y: i32) -> i32 {
        self.panel = Some((20, 13));
        self.panel_timer = 3000;
        if self.mouse_y >= 182 && view_y.wrapping_add(14) < 0x310 - 182 {
            self.mouse_y -= 14;
            view_y.wrapping_add(14)
        } else {
            view_y
        }
    }
    /// One selection op (195..200) with its arguments; the op's result.
    pub fn op(&mut self, op: i32, a: &[i32]) -> u32 {
        let arg = |i: usize| a.get(i).copied().unwrap_or(0);
        match op {
            195 => {
                let k = arg(0) as u8 as usize;
                if k < self.lights.len() {
                    self.lights[k] = arg(1) as u8;
                }
                crate::panel::note_face_light(k, arg(1) as u8);
                0
            }
            196 => self.panel_view(arg(0)) as u32,
            197 => {
                self.sees_msg = Some(arg(0));
                0
            }
            199 => {
                self.cursor_slot = Some(arg(0));
                0
            }
            200 => {
                self.cursor = Some((1, 0x8E));
                0
            }
            // 198 mouse_wait: the front-end polls the mouse between frames; nothing to wait for here.
            _ => 0,
        }
    }
}

/// The turn banner that host op 194 banner (kind) asks for: text and colour (palette index) from turns.md.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Banner {
    pub kind: i32,
    pub text: &'static str,
    pub colour: u8,
}

impl Banner {
    /// turns.md Turn start, the banner table. None for a kind outside 0..4 (SPEC GAP: no such kind is listed).
    pub fn from_kind(kind: i32) -> Option<Banner> {
        let (text, colour) = match kind {
            0 => ("OPPONENTS' TURN...", 0x72),
            1 => ("GUARDS' TURN...", 0xA2),
            2 => ("OPPONENT INTERRUPTS!", 0x72),
            3 => ("GUARD INTERRUPTS!", 0xA2),
            4 => ("SANTINO INTERRUPTS!", 0x72),
            _ => return None,
        };
        Some(Banner { kind, text, colour })
    }
}

/// soldier_update.md "Traverse to a neighbour sector", the popup's condition: selected < 8, byte 2 (mercs) of
/// sector_state entry cur_sector >= 1 and hp (selected) > 15.
pub fn can_traverse(w: &World) -> bool {
    traverse_ok(w, w.selected as usize)
}

pub(super) fn traverse_ok(w: &World, k: usize) -> bool {
    let mercs = w.sector_state.get(w.cur_sector as usize * 9 + 2).copied().unwrap_or(0);
    k < 8 && crate::travprompt::gate(k as u8, mercs, w.soldiers[k * 512 + 0x183])
}

/// The text of host op 125 message (text) (port_api.md); None for an unknown text.
pub fn message_text(text: i32) -> Option<&'static str> {
    Some(match text {
        1 => "Can't move there!",
        2 => "No one there",
        3 => "Can't get there!",
        4 => "Can't bury mine there!",
        6 => "Home sector LOST!",
        7 => "Better put that down first!",
        8 => "Can only drink from one item at a time!",
        9 => "Can only use one camouflage kit at a time!",
        10 => "Vest is not empty!",
        11 => "Can't traverse here!",
        12 => "Can't traverse during an interrupt!",
        13 => "Crowbar breaks!",
        14 => "Mine buried",
        15 => "No enemies visible!",
        16 => "Recipient too far!",
        17 => "Recipient not healthy enough!",
        18 => "Recipient doesn't have enough Action Points!",
        _ => return None,
    })
}

/// The merc text of host op 57 merc_text (slot, text, ms) (panel.md "Tactical messages"): "NAME TEXT" with NAME =
/// +0x16E up to the zero byte (at most 9 bytes); None for a soldier that is not a merc (+0x17A >= 8) or an unknown text.
pub fn merc_text(rec: &[u8], text: i32) -> Option<String> {
    let tail = match text {
        1 => "doesn't have enough Action Points!",
        2 => "has reloaded.",
        3 => "is shot retreating!",
        4 => "dies retreating!",
        5 => "abandoned first aid",
        6 => "is all bandaged!",
        7 => "ran out of bandages!",
        8 => "is already performing first aid! Press ESC to abort that first.",
        9 => "doesn't need first aid",
        10 => "doesn't have enough Action Points to traverse!",
        11 => "not healthy enough!",
        // TacticalLoop 0x108C2, the head hit of g_lossAmount -1 (loss_pass).
        12 => "hit in head, causing extra damage!",
        _ => return None,
    };
    if rec[0x17A] >= 8 {
        return None;
    }
    let nick = &rec[0x16E..0x16E + 9];
    let len = nick.iter().position(|&b| b == 0).unwrap_or(9);
    Some(format!("{} {}", String::from_utf8_lossy(&nick[..len]), tail))
}

/// Host op 183 loss_msg (slot, amount, part): HitLocationDamage 0x38EEC.. and StageEffects? 0x63630 arm the message.
/// Part 0 = a head hit with no stat loss (no text), 1 head, 2 arm, 3 leg, 4 the home warning of stage 0.
pub fn loss_set(w: &mut World, slot: i32, amount: i32, part: i32) {
    if part == 4 {
        w.loss_slot = 0;
        w.loss_timer = 7500;
        w.accounts[0x8F] = 0xFE;
        return;
    }
    let o = (slot as u8 as usize) * 512 + 0x17A;
    w.loss_slot = w.soldiers.get(o).copied().unwrap_or(0);
    w.loss_timer = 500;
    w.accounts[0x8F] = amount as u8;
    let (p, t): (&[u8], &[u8]) = match part {
        1 => (b"head", b"wisdom"),
        2 => (b"arm", b"dexterity"),
        3 => (b"leg", b"agility"),
        _ => return,
    };
    // strcpy: the bytes behind the zero stay (the quick save holds them).
    w.loss_part[..p.len()].copy_from_slice(p);
    w.loss_part[p.len()] = 0;
    w.loss_stat[..t.len()].copy_from_slice(t);
    w.loss_stat[t.len()] = 0;
}

/// The ops 183 of the library calls since the last flush, in order.
pub(super) fn loss_flush(host: &mut PlayHost, w: &mut World) {
    for (k, a, p) in std::mem::take(&mut host.loss_new) {
        loss_set(w, k, a, p);
    }
}

/// TacticalTimer? 0x5EFDE..0x5EFFD: 10 less per tick while above 0, floor 0; -1 stays.
pub fn loss_timer_tick(t: &mut i32) {
    if *t > 0 {
        *t = (*t - 10).max(0);
    }
}

/// What TacticalLoop 0x10800..0x108D8 does in a pass.
#[derive(Debug, PartialEq)]
pub enum LossShow {
    Box(String, u32),
    /// TeamQuote? 0x61688 (0x1C, 0xE, 0): op 202.
    Quote,
}

/// TacticalLoop 0x10800..0x108D8, each pass: the message of `loss_set` when its timer ended.
pub fn loss_pass(w: &mut World) -> Option<LossShow> {
    if w.loss_timer != 0 || w.loss_slot >= 0x40 {
        return None;
    }
    w.loss_timer = -1;
    let amount = w.accounts[0x8F] as i8;
    if amount < -1 {
        return Some(LossShow::Quote);
    }
    let k = w.loss_slot as usize * 512;
    let rec = w.soldiers.get(k..k + 512)?;
    if amount == -1 {
        return merc_text(rec, 12).map(|t| LossShow::Box(t, 800));
    }
    let cs = |b: &[u8]| String::from_utf8_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())]).into_owned();
    let t = format!("{} receives a critical {} injury, losing {} {} {}", cs(&rec[0x16E..0x16E + 9]), cs(&w.loss_part),
                    amount, if amount == 1 { "point of" } else { "points of" }, cs(&w.loss_stat));
    Some(LossShow::Box(t, 2000))
}

/// Mod merc_perks, Concussed (Insert #14780): the stat-loss box of the head hit that gave merc `w.loss_slot` a
/// concussion gets "NAME has a concussion!" after its text and shows at least 2000 ms (once per concussion; the
/// concussion rolls after the wisdom roll, so its message rides on that hit's box). Else the box is unchanged.
pub fn concussion_box(w: &World, t: String, ms: u32) -> (String, u32) {
    let k = w.loss_slot as usize;
    if k >= 8 || !ja1logic::perks::concussion_new_take(k) {
        return (t, ms);
    }
    match w.soldiers.get(k * 512..k * 512 + 512).and_then(concussion_text) {
        Some(c) => (format!("{} {}", t, c), ms.max(2000)),
        None => (t, ms),
    }
}

/// Concussed (Insert #14780): "NAME has a concussion!" for merc record `rec`; None for a non-merc.
pub fn concussion_text(rec: &[u8]) -> Option<String> {
    if rec[0x17A] >= 8 {
        return None;
    }
    let nick = &rec[0x16E..0x16E + 9];
    let len = nick.iter().position(|&b| b == 0).unwrap_or(9);
    Some(format!("{} has a concussion!", String::from_utf8_lossy(&nick[..len])))
}

/// Op 186's text (shooting.md "Merc dies"): "NAME is dead!" as op 57 merc_text; None for a non-merc.
pub fn dead_text(rec: &[u8]) -> Option<String> {
    if rec[0x17A] >= 8 {
        return None;
    }
    let nick = &rec[0x16E..0x16E + 9];
    let len = nick.iter().position(|&b| b == 0).unwrap_or(9);
    Some(format!("{} is dead!", String::from_utf8_lossy(&nick[..len])))
}

/// The "sees enemies" line of soldier record `rec` (MsgSeesEnemies 0x11448; panel.md "Tactical messages"):
/// "NAME sees N enemies!" or
/// "NAME sees 1 enemy!" with NAME = +0x16E up to the zero byte and N = +0x1D5 (signed).
pub fn sees_text(rec: &[u8]) -> Vec<u8> {
    // SPEC GAP: a nickname with no zero byte before the record end stops at the record end.
    let name = &rec[0x16E..];
    let name = &name[..name.iter().position(|&b| b == 0).unwrap_or(name.len())];
    let n = rec[0x1D5] as i8;
    let mut t = name.to_vec();
    if n == 1 {
        t.extend_from_slice(b" sees 1 enemy!");
    } else {
        t.extend_from_slice(format!(" sees {} enemies!", n).as_bytes());
    }
    t
}

/// #109 Insert #15515 part 12 noise_msgs = view: the short line of a heard noise ("EARS HEARS MOVEMENT TO THE NORTH"):
/// the listener's nickname, the kind and the direction of `hears_text`, in capitals; no level (the line must fit the
/// 224 px view).
pub fn hears_short(rec: &[u8], kind: i32, dir: i32) -> String {
    let full = hears_text(rec, 0, kind, dir);
    let nick = &rec[0x16E..];
    let len = nick.iter().position(|&b| b == 0).unwrap_or(nick.len());
    let rest = full.split("FAINT ").nth(1).unwrap_or("");
    let (k, d) = rest.split_once(" noise coming from the ").unwrap_or((rest, ""));
    let long = format!("{} HEARS {} TO THE {}", String::from_utf8_lossy(&nick[..len]), k, d).to_uppercase();
    if long.len() <= NOISE_LINE_CHARS {
        return long;
    }
    // The long form is cut at the view's left edge (38 characters: grab of 2026-12-02): the compass short form.
    let short = match d {
        "north" => "N", "northeast" => "NE", "east" => "E", "southeast" => "SE", "south" => "S", "southwest" => "SW",
        "west" => "W", "northwest" => "NW", o => o,
    };
    format!("{} HEARS {} ({})", String::from_utf8_lossy(&nick[..len]), k, short).to_uppercase()
}

/// The longest noise line with "TO THE <direction>" that fits the 224 px view in font 2.
pub const NOISE_LINE_CHARS: usize = 34;

/// Host op 213 hears_msg (slot, level, kind, direction): the text of MsgHearsNoise? 0x72A60, `rec` = the listener.
pub fn hears_text(rec: &[u8], level: i32, kind: i32, dir: i32) -> String {
    const LEVELS: [&str; 4] = ["FAINT", "DEFINITE", "LOUD", "VERY LOUD"];
    const KINDS: [&str; 10] =
        ["UNKNOWN", "MOVEMENT", "CREAKING", "SPLASHING", "IMPACT", "GUNFIRE", "EXPLOSION", "SCREAM", "IMPACT", "IMPACT"];
    // Table 0x9AEBB, 10 bytes per direction; DirectionTo 0 reads the "-" in front of the table.
    const DIRS: [&str; 9] = ["-", "north", "northeast", "east", "southeast", "south", "southwest", "west", "northwest"];
    let pick = |t: &[&'static str], i: i32| t.get(i as usize).copied().unwrap_or("?");
    let nick = &rec[0x16E..];
    let len = nick.iter().position(|&b| b == 0).unwrap_or(nick.len());
    // sprintf "%s %s %s %s %s %s" (0x9161C) with "hears a " (0x9AAC5): two spaces in front of the level.
    format!("{} hears a  {} {} noise coming from the {}", String::from_utf8_lossy(&nick[..len]), pick(&LEVELS, level),
            pick(&KINDS, kind), pick(&DIRS, dir))
}

/// Byte size of one `fx_anims` entry.
pub const FX_REC: usize = 0x12;

/// QueueQuote? 0x1B2A4 (soldier_update.md "Queue a merc quote"), arguments slot, event, delay, tile, focus: a pending
/// 0xFE quote of the queued slot plays first with delay 0, then the queue takes the arguments. Tile 0xC41 keeps the
/// old tile.
///
/// # Safety
/// `w` must be valid.
pub unsafe fn queue_quote(w: *mut Ja1World, a: &[i32], play: impl FnOnce(*mut Ja1World, i32)) {
    if (*w).quote_slot < 0x40 && (*w).quote_event == 0xFE {
        (*w).quote_delay = 0;
        play(w, (*w).quote_slot as i32);
    }
    (*w).quote_slot = a[0] as u8;
    (*w).quote_event = a[1] as u8;
    (*w).quote_focus = a[4] as u8;
    (*w).quote_delay = a[2] as u8 as i8;
    if a[3] as i16 != 0xC41 {
        (*w).quote_tile = a[3] as u16;
    }
}

/// Host op 178 puff (tile, x, y, look, count, kind, power) on the effect records `fx` (combat.md The explosion
/// effect record): the first entry 1..15 with count 0 gets count − 1, x, y, tile, look, kind, power and hit flag 0.
/// Layout (the front-end's own beyond byte 0): +0 count, +5 x, +7 y, +9 tile (i16), +0xB kind, +0xC look (i32),
/// +0x10 hit flag, +0x11 power. Returns the entry number, or −1 when all are in use.
pub fn puff(fx: &mut [u8], a: &[i32]) -> i32 {
    let Some(k) = (1..FX_ANIM_COUNT).find(|&k| fx[k * FX_REC] == 0) else { return -1 };
    let e = &mut fx[k * FX_REC..(k + 1) * FX_REC];
    e[0] = (a[4] as u8).wrapping_sub(1);
    e[5..7].copy_from_slice(&(a[1] as i16).to_le_bytes());
    e[7..9].copy_from_slice(&(a[2] as i16).to_le_bytes());
    e[9..11].copy_from_slice(&(a[0] as i16).to_le_bytes());
    e[0xB] = a[5] as u8;
    e[0xC..0x10].copy_from_slice(&a[3].to_le_bytes());
    e[0x10] = 0;
    e[0x11] = a[6] as u8;
    k as i32
}

/// Entry k hits in a pass with count limit `limit` (blast.rs effect_pass): (tile, kind, power), the flag unchanged.
pub fn effect_hit_due(fx: &[u8], k: usize, limit: i8) -> Option<(i32, i32, i32)> {
    let e = fx.get(k * FX_REC..(k + 1) * FX_REC)?;
    if e[0] == 0 || e[0xB] == 0 || e[0] as i8 > limit || e[0x10] != 0 {
        return None;
    }
    Some((i16::from_le_bytes([e[9], e[10]]) as i32, e[0xB] as i8 as i32, e[0x11] as i8 as i32))
}

/// combat.md "Drawing the effect records", the fire: entry k of kind 3 with count 5 whose tile has byte 3 = 0 and
/// byte 0 below 0x6C gives its tile (the fire starts there).
pub fn fire_tile(fx: &[u8], k: usize, tiles: &[u8]) -> Option<i32> {
    let e = fx.get(k * FX_REC..(k + 1) * FX_REC)?;
    if e[0] != 5 || e[0xB] != 3 {
        return None;
    }
    let t = i16::from_le_bytes([e[9], e[10]]) as i32;
    // SPEC GAP: a tile off the map (not 0..3135) starts no fire.
    let b = tiles.get(t.max(0) as usize * 8..t.max(0) as usize * 8 + 8).filter(|_| t >= 0)?;
    (b[3] == 0 && b[0] < 0x6C).then_some(t)
}

/// Number of tile animations (soldier_update.md: up to 10).
pub const TILE_ANIMS: usize = 10;
/// Number of effect animations (the 16 `fx_anims` entries).
pub const FX_ANIM_COUNT: usize = 16;
/// The tile value for "no tile".
pub const NO_TILE: i16 = 0xC41;

/// One tile animation: a count, a timer and a tile (the front-end sets the tile's byte 3 to the frame).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileAnim {
    pub count: i32,
    pub timer: i32,
    pub tile: i16,
}

impl Default for TileAnim {
    fn default() -> TileAnim {
        TileAnim { count: 0, timer: 0, tile: NO_TILE }
    }
}

/// soldier_update.md "The front-end's animation timers": the tile animations and the timers of the `fx_anims`
/// entries (their counts are byte 0 of each entry in the world).
#[derive(Clone, Debug, Default)]
pub struct AnimTimers {
    pub tiles: [TileAnim; TILE_ANIMS],
    /// The frame table of each tile animation (the front-end's own id: `RIPPLE_FRAMES` = the water ripple).
    pub frames: [u8; TILE_ANIMS],
    /// SPEC GAP: the spec does not say where in an `fx_anims` entry the timer is; the front-end keeps it here.
    pub fx_timers: [i32; FX_ANIM_COUNT],
    /// The milliseconds of `newpics::PropClock` (port only).
    pub props_ms: u32,
}

/// The front-end's id of the water ripple's frame table (soldier_update.md "Update end": count 0x12).
pub const RIPPLE_FRAMES: u8 = 1;
/// The count of the water ripple's frame table.
pub const RIPPLE_TABLE_COUNT: i32 = 0x12;
/// The front-end's id of the fire's frame table (combat.md "Drawing the effect records": count 0x2B).
pub const FIRE_FRAMES: u8 = 2;
/// The count of the fire's frame table.
pub const FIRE_TABLE_COUNT: i32 = 0x2B;
/// The frame tables 0x95659 and 0x9562E as the file holds them (image address + DOS/4GW's load base).
const RIPPLE_TABLE_PTR: u32 = 0x95659 + 0x1F1000;
const FIRE_TABLE_PTR: u32 = 0x9562E + 0x1F1000;
/// soldier_update.md: the water ripple's frames (indexed by the count).
pub const RIPPLE_TABLE: [u8; 0x12] = [0, 0xC0, 0xC1, 0xC2, 0xC3, 0xC4, 0xC5, 0xC6, 0xC7, 0xC8, 0xC9, 0xCA, 0xCB, 0xCC, 0xCD, 0xCE, 0xCF, 0xD0];
/// combat.md "Drawing the effect records": the fire's frames (indexed by the count).
pub const FIRE_TABLE: [u8; 0x2C] = [
    0, 0x89, 0x88, 0x87, 0x86, 0x85, 0x84, 0x83, 0x82, 0x81, 0x80, 0x83, 0x82, 0x81, 0x80, 0x83, 0x82, 0x81, 0x80, 0x83,
    0x82, 0x81, 0x80, 0x83, 0x82, 0x81, 0x80, 0x83, 0x82, 0x81, 0x80, 0x83, 0x82, 0x81, 0x80, 0x83, 0x82, 0x81, 0x80,
    0x83, 0x82, 0x81, 0x80, 0,
];

impl AnimTimers {
    /// Host op 205 tile_anim (tile, kind) (soldier_update.md "Update end", the front-end's part): kind 0 = the
    /// water ripple. The first free tile animation of 1..9 (free = count 0; animation 0 is never used) gets count
    /// 0x11, the ripple's frames and the tile (its timer stays as it is); the tile's byte 3 = the animation's
    /// number. Returns the animation's number, or None (no free animation, or a kind other than 0).
    pub fn start(&mut self, tile: i32, kind: i32, tiles: &mut [u8]) -> Option<usize> {
        if kind != 0 {
            // SPEC GAP: only kind 0 (the water ripple) is described; another kind starts nothing.
            return None;
        }
        self.start_table(tile, RIPPLE_FRAMES, RIPPLE_TABLE_COUNT, tiles)
    }

    /// Starts a tile animation with frame table `table` (`RIPPLE_FRAMES`, `FIRE_FRAMES`) and its count: the
    /// first free animation of 1..9 gets count - 1, the frames and the tile; the tile's byte 3 = its number.
    pub fn start_table(&mut self, tile: i32, table: u8, count: i32, tiles: &mut [u8]) -> Option<usize> {
        let k = (1..TILE_ANIMS).find(|&k| self.tiles[k].count == 0)?;
        let a = &mut self.tiles[k];
        a.count = count - 1;
        a.tile = tile as i16;
        self.frames[k] = table;
        // SPEC GAP: a tile off the map (not 0..3135) gets no byte 3 (the library only asks for map tiles).
        // StartTileAnim 0x15754: byte 3 only when count - 1 != 0 (the 3 call sites pass 0x12 or 0x2B: always).
        let o = (tile as i16 as isize) * 8 + 3;
        if a.count != 0 && o >= 3 && (o as usize) < tiles.len() {
            tiles[o as usize] = k as u8;
        }
        Some(k)
    }

    /// Quick save block 78: 10 entries of 11 bytes as 0x229E24 holds them: s8 count, i32 timer, i16 tile, u32 pointer to the
    /// frame table. An entry that never ran is all 0 (the original's bss); one that ended keeps tile 0xC41 and its pointer.
    pub fn to_block(&self) -> [u8; 110] {
        let mut b = [0u8; 110];
        for (k, e) in b.chunks_exact_mut(11).enumerate() {
            let table = match self.frames[k] {
                FIRE_FRAMES => FIRE_TABLE_PTR,
                RIPPLE_FRAMES => RIPPLE_TABLE_PTR,
                _ => continue,
            };
            let a = &self.tiles[k];
            e[0] = a.count as u8;
            e[1..5].copy_from_slice(&a.timer.to_le_bytes());
            e[5..7].copy_from_slice(&a.tile.to_le_bytes());
            e[7..11].copy_from_slice(&table.to_le_bytes());
        }
        b
    }

    /// QuickRestore 0x2C898 reads the tile animations back, so a ripple or a fire goes on and its end clears the tile's byte 3.
    pub fn from_block(&mut self, b: &[u8; 110]) {
        for (k, e) in b.chunks_exact(11).enumerate() {
            self.tiles[k] = TileAnim {
                count: e[0] as i8 as i32,
                timer: i32::from_le_bytes([e[1], e[2], e[3], e[4]]),
                tile: i16::from_le_bytes([e[5], e[6]]),
            };
            self.frames[k] = match u32::from_le_bytes([e[7], e[8], e[9], e[10]]) {
                FIRE_TABLE_PTR => FIRE_FRAMES,
                RIPPLE_TABLE_PTR => RIPPLE_FRAMES,
                _ => 0,
            };
        }
    }

    /// TacticalTimer 0x5F11x keeps an effect record's timer at its +1, so QuickSave 0x2E0B0 writes it inside block 79 and
    /// QuickRestore 0x2C898 reads it back. The port keeps the timers here and copies them at the save and the restore.
    pub fn fx_timers_to(&self, fx: &mut [u8]) {
        for (t, e) in self.fx_timers.iter().zip(fx.chunks_exact_mut(FX_REC)) {
            e[1..5].copy_from_slice(&t.to_le_bytes());
        }
    }

    pub fn fx_timers_from(&mut self, fx: &[u8]) {
        for (t, e) in self.fx_timers.iter_mut().zip(fx.chunks_exact(FX_REC)) {
            *t = i32::from_le_bytes([e[1], e[2], e[3], e[4]]);
        }
    }

    /// tactical_map.md "Animated tiles": the frame (sprite 413 + it) of each tile animation 0..9, or None when
    /// its count is 0 or less.
    pub fn sprite_frames(&self) -> [Option<u8>; TILE_ANIMS] {
        let mut f = [None; TILE_ANIMS];
        for (k, a) in self.tiles.iter().enumerate() {
            if a.count > 0 {
                let t: &[u8] = if self.frames[k] == FIRE_FRAMES { &FIRE_TABLE } else { &RIPPLE_TABLE };
                // SPEC GAP: a count past its table reads frame 0.
                f[k] = Some(t.get(a.count as usize).copied().unwrap_or(0));
            }
        }
        f
    }

    /// One 10 ms step. `tiles` = the world's tile bytes (3136 x 8), `fx` = the `fx_anims` buffer (16 x 0x12).
    pub fn step(&mut self, tiles: &mut [u8], fx: &mut [u8]) {
        self.props_ms = self.props_ms.wrapping_add(10);
        for a in self.tiles.iter_mut() {
            if a.count <= 0 {
                continue;
            }
            a.timer = a.timer.wrapping_sub(10);
            if a.timer > 0 {
                continue;
            }
            a.count = a.count.wrapping_sub(1);
            if a.count > 0 {
                a.timer = 140;
            } else if a.tile < NO_TILE {
                // SPEC GAP: a negative tile (below 0xC41 as s16) is off the map; nothing is written for it.
                let o = a.tile as isize * 8 + 3;
                if a.tile >= 0 && (o as usize) < tiles.len() {
                    tiles[o as usize] = 0;
                }
                a.tile = NO_TILE;
            }
        }
        for (k, t) in self.fx_timers.iter_mut().enumerate() {
            let Some(c) = fx.get_mut(k * 0x12) else { break };
            if *c == 0 {
                continue;
            }
            *t = t.wrapping_sub(10);
            if *t <= 0 {
                *t = 140;
                *c = c.wrapping_sub(1);
            }
        }
    }
}

impl PlayHost {
    /// The original's timer (TacticalTimer? 0x5EEA4) runs while ShowMercMessage? 0x299B8 waits inside a pass, so the
    /// rest of that pass reads its values (show timer, busy and fast timers, fuses). Inside a host op the library's
    /// world is `self.world`: its Timer tick runs `n` times there (`locked` = the balloon's Lock: only the ticks under
    /// round_lock run). The Timer tick makes no host call. The front-end's timers of the same ticks run after the
    /// pass (`Play::drag_ticks_ui`, `Play::locked_ticks_ui`).
    pub fn timer_in_pass(&mut self, n: u64, locked: bool) {
        let w = self.world;
        if w.is_null() || n == 0 {
            return;
        }
        let h = Ja1Host { ctx: self as *mut PlayHost as *mut c_void, random: Some(cb_random), call: Some(cb_call), host_ops: 0 };
        // SAFETY: `w` is the library world of the running pass (set by Session::bind), and the Timer tick makes no
        // host call, so nothing else reads or writes it while this runs.
        unsafe {
            let old = (*w).round_lock;
            if locked && old == 0 {
                (*w).round_lock = 1;
            }
            for _ in 0..n {
                // TacticalTimer? 0x5EEA4 steps 1-2 under the gates: the tile and effect animation timers run in the
                // wait too, and the frame steps after it in the same pass read the effect counts.
                let gates_open = timer_gates_open((*w).round_lock2, (*w).round_lock);
                ja1_tick(w, &h);
                if gates_open && !(*w).tiles.is_null() && !(*w).fx_anims.is_null() {
                    let tiles = std::slice::from_raw_parts_mut((*w).tiles, 3136 * 8);
                    let fx = std::slice::from_raw_parts_mut((*w).fx_anims as *mut u8, crate::world::FX_ANIMS);
                    self.anims.step(tiles, fx);
                }
            }
            (*w).round_lock = old;
        }
    }

    /// #143: the `ev msg` line of a new message box, at the moment the game asks for it (the box itself shows after the
    /// pass). The same text again before the box shows gives no second line.
    pub fn msg_log(&mut self) {
        if let Some((t, _)) = self.msg_box.as_ref().filter(|b| self.msg_told.as_ref() != Some(&b.0)) {
            crate::events::out(&format!("ev msg {}", t));
            self.msg_told = Some(t.clone());
        }
    }

    /// The message box to show now, if any; it has its line.
    pub fn msg_take(&mut self) -> Option<(String, u32)> {
        self.msg_log();
        self.msg_told = None;
        self.msg_box.take()
    }

    /// A status text: the original shows every one in the message box with the 25 000 ms limit (StatusMessage;
    /// panel.md "Tactical messages"); the window title keeps a copy.
    pub fn status_msg(&mut self, t: String) {
        self.status = Some(t.clone());
        self.msg_box = Some((t, STATUS_MS));
    }

    /// sound.md "Merc quotes": a reaction with a speech balloon starts the merc's voice.
    /// soldier_update.md "Merc message" step 2: the merc's "BAD" cry (profile p) at rate 0x2B11, volume 50, once.
    pub fn spotted_cry(&mut self, p: Option<u8>) {
        let Some(p) = p else { return };
        if self.world.is_null() || unsafe { (*self.world).soldiers.is_null() } {
            return;
        }
        // SAFETY: the world's soldier buffer holds 48 records.
        let mercs = unsafe { std::slice::from_raw_parts((*self.world).soldiers, 8 * 512) };
        if crate::mute::profile(mercs, p) {
            return;
        }
        self.sound.op(100, &[p as i32, -1, 0, 1, 1], mercs);
        self.sound.op(101, &[0x2B11, 50, 1], mercs);
        crate::elog!("spotted cry profile {} BAD", p);
    }

    /// The voice of the balloon of soldier record `rec`: NAT quote q (the sector line) or DAY quote q of his profile.
    /// None with his mute switch on (mute.rs).
    pub fn reaction_voice(&mut self, rec: &[u8], q: i32, nat: bool) {
        let p = rec[0x179];
        self.sound.dg_line_cancel(None); // a balloon comes first (mod dg_lines)
        if crate::mute::on(rec) {
            crate::elog!("voice muted {} {}", p, q);
            return;
        }
        if nat {
            self.sound.cat_quote("NAT", p, q);
        } else {
            self.sound.quote(p, q);
        }
    }

    pub fn say(&mut self, r: &crate::sighting::Reaction) {
        if let Some(rec) = r.balloon.as_ref() {
            // A balloon that waits behind another one of the same pass gets its voice when it shows (main.rs).
            if !self.reactions.iter().any(|o| o.balloon.is_some()) {
                self.reaction_voice(rec, r.how as i32, r.nat);
            }
            // world_load.md "The last quote": the merc message's DAY quote; the sector line's NAT quote (row 0).
            if r.nat {
                self.last_quote = [rec[0x179], 8, 0, 0, r.how as u8, 0];
            } else {
                set_quote(&mut self.last_quote, rec[0x179], 1, r.how as i32);
            }
        }
    }

    pub fn new(seed: u32) -> PlayHost {
        PlayHost {
            rng: Rng::new(seed),
            clock_seed: None,
            setup_seed: None,
            frame_free: None,
            rng_log: std::env::var_os("JA1_RNGLOG").is_some(),
            seen: BTreeSet::new(),
            order: Vec::new(),
            log: true,
            ev: crate::events::EvLog::new(),
            anims: AnimTimers::default(),
            banner: None,
            noise_msg: None,
            noise_mode: crate::config::val(crate::config::NOISE_MSGS),
            npc_said: Vec::new(),
            guide_said: Vec::new(),
            guide_say: None,
            voice_later: false,
            end_of_day: false,
            select: SelectUi::default(),
            marker: None,
            cursor_reset: false,
            marker_clear: false,
            inv_box_end: None,
            click_panel: None,
            pal_rot: Vec::new(),
            world: std::ptr::null_mut(),
            squad_play: std::ptr::null_mut(),
            squad_world: std::ptr::null_mut(),
            inv: std::ptr::null_mut(),
            eod: None,
            sunrise: None,
            day_phase: false,
            sunrise_shown: false,
            day_ask: None,
            day_ask_args: None,
            ask_show: None,
            rating: None,
            home_lost: false,
            gone: Vec::new(),
            brenda: Vec::new(),
            last_quote: [0; 6],
            last_member: 0,
            guide_yes: false,
            guide_ask: None,
            offers: Vec::new(),
            pay_polls: Default::default(),
            pay_ms: 0,
            pay_view: Default::default(),
            pay_quote: 0,
            pay_said: Vec::new(),
            pay_say: None,
            merc_say: None,
            merc_said: Vec::new(),
            pay_end_shot: None,
            pay_blink_shot: None,
            office_polls: Default::default(),
            aim_debt: None,
            office_win: None,
            office_shot: None,
            ledger_shot: None,
            switchbox_shot: None,
            slots_shot: None,
            aim_shot: None,
            office_lines: vec![],
            office_quit: false,
            pay_answer: false,
            pay_win: None,
            pay_ask: None,
            pay_shot: None,
            payroll_show: None,
            dayend_win: None,
            dayend_fade: None,
            pointer: None,
            show_mouse: None,
            mouse_limit: None,
            mouse_place: None,
            log_draw: None,
            payroll_lines: Vec::new(),
            xp_op: None,
            pay_msgs: Vec::new(),
            pay_asks: Vec::new(),
            pay_redraw: false,
            pay_timer: None,
            quests: None,
            explode: None,
            explode_pos: None,
            saved_tmp: None,
            squad_lost: false,
            status: None,
            msg_box: None,
            msg_told: None,
            morph: Vec::new(),
            msg_more: Vec::new(),
            debug_pages: None,
            battle_show: Vec::new(),
            replay_events: Vec::new(),
            replay_fresh: true,
            replay_show: Vec::new(),
            replay_pic: None,
            replay_mid: None,
            replay_last: None,
            quote_under: None,
            replay_start: None,
            pick_inv: None,
            pick_info: false,
            mouse_to: None,
            mouse_now: (0, 0),
            turn_warp: None,
            turn_refresh: false,
            turn_back: false,
            mouse_hold: false,
            weapon_due: false,
            wait_up: 0,
            disarm_answers: Default::default(),
            disarm_win: None,
            fade_win: None,
            fade_held: None,
            scene_win: None,
            balloon_win: None,
            film_win: None,
            popup_win: None,
            balloon_owed: (0, 0),
            balloon_shown: false,
            story_scene: false,
            scene_closed: false,
            disarm_last: None,
            disarm_chance: None,
            corpse_answers: Default::default(),
            corpse_win: None,
            corpse_last: None,
            raise_presses: Default::default(),
            raise_win: None,
            raise_last: None,
            sight: Default::default(),
            reactions: Vec::new(),
            loss_new: Vec::new(),
            wipes: Vec::new(),
            door_films: Vec::new(),
            popups: Vec::new(),
            sound: Default::default(),
            sees_text: None,
            day_bar: 0,
            stash: Vec::new(),
        }
    }

    /// "Host calls during play": every op that comes to the host gives result 0 and changes nothing; each new op
    /// number is written once to stderr.
    pub fn call(&mut self, op: i32) -> u32 {
        if self.seen.insert(op) {
            self.order.push(op);
            if self.log {
                crate::elog!("host op {}", op);
            }
        }
        // SPEC GAP: "result 0 and no world change" does not say what goes into an op's out buffer; it is not written.
        0
    }
}

pub(super) unsafe extern "C" fn cb_random(ctx: *mut c_void, n: i32) -> i32 {
    let host = &mut *(ctx as *mut PlayHost);
    host.ev.poll(host.world);
    if let (Some((base, last)), false) = (host.clock_seed, host.world.is_null()) {
        let now = ja1_clock_steps();
        if now != last {
            host.rng.seed = base.wrapping_add(((*host.world).day as u32) << 16).wrapping_add((*host.world).day_minutes as u32);
            host.clock_seed = Some((base, now));
        }
    }
    if let (Some(frame), true) = (host.frame_free, ja1_frame_draw() != 0) {
        let seed = std::mem::replace(&mut host.rng.seed, frame);
        let r = host.rng.random(n);
        host.frame_free = Some(std::mem::replace(&mut host.rng.seed, seed));
        return r;
    }
    if host.rng_log {
        crate::elog!("rng {:08x} {}", host.rng.seed, n);
    }
    // The #107 RANDOM kind (an `ev rnd N R` line per draw, 99.8% of events.log) went out 2026-12-05 (the maintainer: raw draws
    // with no caller say nothing; ROLLS shows the shot draws, the start seed gives the rest again).
    host.rng.random(n)
}


/// World_load.md section 3 "The last quote": host ops 302 guide_say, 317 brenda_say and 38 santino_speech record
/// the quote they play in `lq` (speaker, category, row u16, quote u16).
pub fn npc_quote(lq: &mut [u8; 6], op: i32, a: &[i32]) {
    let arg = |i: usize| a.get(i).copied().unwrap_or(0);
    let mut put = |who: u8, cat: i32, quote: i32| {
        if matches!(cat as i8, 4 | 5 | 10) {
            return;
        }
        *lq = [who, cat as u8, 0, 0, quote as u8, (quote >> 8) as u8];
    };
    match op {
        302 => {
            let (q, c) = (arg(0), arg(1));
            put(0x40, c, q);
            if q < 0x28 && c == 6 {
                put(0x40, 6, q + 1);
            }
        }
        317 => {
            let q = arg(0);
            put(0x41, 7, q);
            if q < 10 {
                put(0x41, 7, q + 1);
            }
        }
        38 => put(0x42, 9, 0),
        _ => {}
    }
}

/// One merc quote of the morning: soldier k (profile p, face x x0) speaks about profile m. q = 6 is HatedCheck?
/// 0x44C10 (op 291), else AimComplainQuote 0x44D28 (op 289; `first` = quote 7 before it). `sub` = Subtitles.
#[derive(Clone, Copy, Debug)]
pub struct MercSay {
    pub k: i32,
    pub x0: i32,
    pub p: i32,
    pub m: i32,
    pub q: i32,
    pub first: bool,
    pub sub: bool,
    /// His mute switch is on: no voice (mute.rs); `sub` is then set too.
    pub muted: bool,
}

/// The name voice before box quote q of a merc's morning quote, as (profile, member): PlayMercVoice 0x24D14 runs in
/// AimComplainQuote 0x44D28 and RaiseReason 0x44634 (member = the grudge profile), never for quotes 6 and 7, and
/// never in the raise answer (op 298, member -1) or HatedCheck? (op 291).
pub fn name_voice(s: &MercSay, q: i32) -> Option<(u8, u8)> {
    (q != 7 && q != 6 && s.m >= 0).then_some((s.p as u8, s.m as u8))
}

/// EncodeStringPlus1? 0x35810 in AimComplainQuote 0x44D28: g_textBuf gets the nickname, +1 encoded, and its end mark.
pub fn encode_name(text_buf: &mut [u8], nick: &[u8]) {
    let n = nick.len().min(text_buf.len().saturating_sub(1));
    for (d, &b) in text_buf.iter_mut().zip(&nick[..n]) {
        *d = b.wrapping_add(1);
    }
    text_buf[n] = 0;
}

/// The arguments of a merc's morning box from its host op, as (member, quote, first): op 289 complaint, op 291 hate quote,
/// op 296 raise_ask (reason quote, grudge g or -1), op 298 raise_answer (quote 13 for answer 2, else 14).
pub fn say_args(op: i32, a: &[i32]) -> (i32, i32, bool) {
    match op {
        289 => (a[2], a[1], a[3] != 0),
        296 => (a[2], a[1], false),
        298 => (-1, if a[1] == 2 { 13 } else { 14 }, false),
        _ => (a[1], 6, false),
    }
}

/// World_load.md "The last quote": speaker p (a profile < 64), category c (0 AIM, 1 DAY, 2 PST), quote q; the row
/// is 14 p, 33 p or 15 p by the category.
pub fn set_quote(lq: &mut [u8; 6], p: u8, c: u8, q: i32) {
    let row = (p as u16).wrapping_mul([14, 33, 15][c as usize]);
    *lq = [p, c, row as u8, (row >> 8) as u8, q as u8, (q >> 8) as u8];
}

/// World_load.md "The last quote", the merc quotes of the morning and of the merc screens: `prof(k)` = the profile
/// of soldier k.
pub fn merc_quote(lq: &mut [u8; 6], member: &mut u8, prof: impl Fn(i32) -> u8, op: i32, a: &[i32]) {
    let arg = |i: usize| a.get(i).copied().unwrap_or(0);
    match op {
        252 => set_quote(lq, arg(0) as u8, 1, 6),
        267 => set_quote(lq, arg(2) as u8, 2, 12),
        276 => set_quote(lq, arg(0) as u8, 2, 0),
        // AimComplainQuote 0x44D28: PlayQuote takes the speaker of the slot in AL, byte 0x22A1F0 the other merc's profile.
        289 => {
            set_quote(lq, prof(arg(0)), 2, arg(1));
            *member = arg(2) as u8;
        }
        291 => {
            set_quote(lq, prof(arg(0)), 2, 6);
            *member = arg(1) as u8;
        }
        295 => *member = arg(1) as u8,
        296 => set_quote(lq, prof(arg(0)), 2, arg(1)),
        298 => set_quote(lq, prof(arg(0)), 2, if arg(1) == 2 { 13 } else { 14 }),
        328 => set_quote(lq, arg(3) as u8, 0, 9),
        _ => {}
    }
}

/// cursor.md "Tile marker": Set, with the script line `marker kind K tile T`.
pub(super) fn put_marker(st: &mut crate::cursor::CursorState, lines: &mut Vec<String>, kind: i32, tile: i32) {
    crate::cursor::marker_set(st, kind, tile);
    lines.push(format!("marker kind {:#X} tile {}", kind, tile));
}

/// panel.md "Cursor item back" (host op 85 cursor_back; key F10): an item that waits on the cursor under the panel
/// goes back into strip box `strip_box` of the selected merc, the cursor is emptied and the mouse is free again.
/// Returns whether it acted.
///
/// # Safety
/// `w` points to a bound world whose `soldiers` and `held` buffers are valid.
pub unsafe fn cursor_back_raw(w: *mut Ja1World) -> bool {
    cursor_back_host(w, std::ptr::null())
}

/// cursor_back_raw with the host. Port fix P22 (#2 row 64): when the shown strip entry holds an item, the held item goes to
/// the first empty entry in the strip order (a vest pocket only when the merc has it), else to the ground under the merc
/// (the inventory screen's put-down: b6 2). Without a host (`h` null) the ground step is left out (the old copy).
///
/// # Safety
/// As cursor_back_raw; `h` is null or a valid host.
pub unsafe fn cursor_back_host(w: *mut Ja1World, h: *const Ja1Host) -> bool {
    const SHOWN: [usize; 7] = [0, 7, 8, 9, 10, 11, 1];
    let wp = w;
    let w = &mut *w;
    // CursorItemBack? 0x53660: first 0x92DCC. In the enemies' turn the screen is off: the item stays on the cursor.
    if w.screen_drawn == 0 || w.cursor_drop == 0 || w.held.is_null() || w.soldiers.is_null() || *w.held == 0 || w.selected >= 0x30 {
        return false;
    }
    let mut e = SHOWN[(w.strip_box as usize).min(6)];
    let rec = w.soldiers.add(0x200 * w.selected as usize);
    let mut ground = false;
    if ja1logic::fanfix::port_on(22) && *rec.add(12 * e) != 0 {
        let r = std::slice::from_raw_parts(rec, 0x200);
        match SHOWN.iter().find(|&&k| r[12 * k] == 0 && !crate::invdraw::pocket_missing(r, k)) {
            Some(&k) => e = k,
            None => ground = !h.is_null(),
        }
    }
    if ground {
        let tile = i16::from_le_bytes([*rec.add(0x114), *rec.add(0x115)]) as i32;
        ja1_put_item(wp, h, tile, w.held, 2, 0, 0, 0);
    } else {
        std::ptr::copy_nonoverlapping(w.held, rec.add(12 * e), 12);
    }
    std::ptr::write_bytes(w.held, 0, 12);
    w.drop_answer = 0;
    w.cursor_drop = 0;
    crate::elog!("cursor back slot {} {}", w.selected, if ground { "ground".to_string() } else { format!("entry {}", e) });
    true
}

/// RedrawMercPortrait? 0x336B4 (host op 139 with the soldier's slot): the answer (the portrait panel redraws, the cursor
/// tile 0x229D2C clears). The test is on the slot as a byte, as in the original.
pub fn stop_redraw(opt_onscreen: u8, slot: i32, selected: u8) -> (bool, bool) {
    let draw = opt_onscreen < 2 && (0..8).contains(&slot);
    (draw, draw && slot as u8 == selected)
}
