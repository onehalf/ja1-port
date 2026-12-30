//! Slice 2a: the enemy AI decision layer (docs/spec/ai.md "One tick", "Alert state", "Choosing an action",
//! "Starting an action"; C interface in docs/spec/port_api.md).
//!
//! Everything the host table lists (positions, sightings, scores, AP costs, turning, walking, ...) is a host call,
//! except the library ops of slice 2b (module `search`): `Ai::call` is the one dispatch point that runs them here
//! unless the host claims them in host_ops.
//! World memory belongs to the caller and a host call may change any of it, so every field is read through a raw
//! pointer at the point of use; no Rust reference into world memory is held across a host call.
use std::os::raw::c_void;
use std::panic::{catch_unwind, AssertUnwindSafe};

#[path = "search.rs"]
mod search;
#[path = "strength.rs"]
mod strength;
#[path = "positions.rs"]
mod positions;
#[path = "attack.rs"]
pub(crate) mod attack;
#[path = "fire.rs"]
mod fire;
#[path = "sight.rs"]
pub mod sight;
#[path = "anim.rs"]
pub(crate) mod anim;
pub use anim::set_keep_anim_loop;
#[path = "update.rs"]
pub(crate) mod update;
#[path = "turns.rs"]
pub(crate) mod turns;
#[path = "shoot.rs"]
pub(crate) mod shoot;
#[path = "pellets.rs"]
mod pellets;
#[path = "damage.rs"]
pub(crate) mod damage;
#[path = "death.rs"]
pub(crate) mod death;
#[path = "aim.rs"]
pub(crate) mod aim;
#[path = "click.rs"]
pub(crate) mod click;
#[path = "select.rs"]
pub(crate) mod select;
#[path = "doors.rs"]
pub(crate) mod doors;
#[path = "noise.rs"]
pub(crate) mod noise;
#[path = "leave.rs"]
pub(crate) mod leave;
#[path = "traverse.rs"]
pub(crate) mod traverse;
#[path = "home.rs"]
pub(crate) mod home;
#[path = "inventory.rs"]
pub(crate) mod inventory;
/// #86 action_chance: the merge ask preview.
pub use inventory::{merge_chance, merge_cond, merge_cond_base, ja1_merge_preview_base, ja1_merge_preview_chance, ja1_merge_preview_kind};
#[path = "ledger.rs"]
pub(crate) mod ledger;
#[path = "pay.rs"]
pub(crate) mod pay;
#[path = "sweep.rs"]
pub mod sweep;
#[path = "payday.rs"]
pub(crate) mod payday;
#[path = "duties.rs"]
pub(crate) mod duties;
#[path = "stats.rs"]
pub(crate) mod stats;
#[path = "morning.rs"]
pub(crate) mod morning;
#[path = "complain.rs"]
pub(crate) mod complain;
#[path = "corpse.rs"]
pub(crate) mod corpse;
#[path = "dismiss.rs"]
pub(crate) mod dismiss;
#[path = "join.rs"]
pub(crate) mod join;
#[path = "raise.rs"]
pub(crate) mod raise;
#[path = "dawn.rs"]
pub(crate) mod dawn;
#[path = "mapclick.rs"]
pub(crate) mod mapclick;
#[path = "daystart.rs"]
pub(crate) mod daystart;
#[path = "sunrise.rs"]
pub(crate) mod sunrise;
#[cfg(test)]
#[path = "kids_tests.rs"]
mod kids_tests;
#[path = "stratopen.rs"]
pub(crate) mod stratopen;
#[path = "storyday.rs"]
pub(crate) mod storyday;
#[path = "storyfind.rs"]
pub(crate) mod storyfind;
#[path = "clock.rs"]
pub(crate) mod clock;
#[path = "guide.rs"]
pub(crate) mod guide;
#[path = "sightings.rs"]
pub(crate) mod sightings;
#[path = "guard.rs"]
pub(crate) mod guard;
#[path = "enemy.rs"]
pub(crate) mod enemy;
#[path = "verdict.rs"]
pub(crate) mod verdict;
#[path = "replay.rs"]
pub(crate) mod replay;
#[path = "ending.rs"]
pub(crate) mod ending;
#[path = "newgame.rs"]
pub(crate) mod newgame;
#[path = "battle.rs"]
pub(crate) mod battle;
#[path = "practice.rs"]
pub(crate) mod practice;
#[path = "firstaid.rs"]
pub(crate) mod firstaid;
#[path = "blast.rs"]
pub(crate) mod blast;
#[path = "usetile.rs"]
pub(crate) mod usetile;
/// #86 action_chance: the disarm chance preview (combat.md "Disarming an explosive" step 6).
pub use usetile::{disarm_chance, ja1_disarm_chance};
#[path = "explode.rs"]
pub(crate) mod explode;
#[path = "barrels.rs"]
pub mod barrels;
#[path = "gates.rs"]
pub mod gates;
#[path = "cracks.rs"]
pub mod cracks;
#[path = "wires.rs"]
pub mod wires;
#[cfg(test)]
#[path = "null_rules.rs"]
mod null_rules;
#[path = "aimhire.rs"]
pub(crate) mod aimhire;

/// StepTile 0x46FF4: tile `t` + step `k`, or `t` when the step leaves the map (OffMapStep 0x46F70).
pub fn step_tile(t: i32, k: i32) -> i32 {
    search::step(t, k)
}

/// The shared world (port_api.md "World"). Field order and types are the C layout.
#[repr(C)]
pub struct Ja1World {
    pub soldiers: *mut u8,
    pub tiles: *mut u8,
    pub item_types: *const u8,
    pub anim_table: *const u8,
    pub sector_state: *mut u8,
    pub mission_done: *mut u8,
    pub cur_sector: u8,
    pub alarm: u8,
    pub combat: u8,
    pub difficulty: u8,
    pub mission_step: i8,
    pub mission_slot: u8,
    pub mission_target: u16,
    pub mission_spot: u16,
    pub turn_based: i32,
    pub busy: i32,
    pub active_slot: u8,
    pub santino_spoke: u8,
    pub santino_timer: i16,
    pub show_ai: u8,
    pub santino_word: u32,
    // slice 2b (Search procedures in ai.md):
    pub knowledge: *mut u8,
    pub fresher: *const u8,
    pub last_seen_m: *mut u8,
    pub last_seen_e: *mut u8,
    pub calls: *mut u8,
    pub paths: *mut u8,
    pub dir_steps: *const u8,
    pub t0_class: *const u8,
    pub t1_class: *const u8,
    pub last_spotter: u8,
    // slice 2b part 2 (Situation score in ai.md):
    pub remember_m: *mut u8,
    pub remember_e: *mut u8,
    // slice 2b part 2, batch 2 (Sector value in ai.md):
    pub story: *mut u8,
    pub plants: *mut u8,
    pub crates: *const u8,
    pub day: i32,
    // slice 2c part 1 (Attack options in ai.md):
    pub weapons: *const u8,
    pub absorb: *const u8,
    // animation (Animation script in ai.md):
    pub anim_rows: *const u8,
    pub selected: u8,
    // animation slice 3 (Starting an animation in ai.md):
    pub anim_scripts: *const u8,
    pub anim_free: *const u8,
    pub anim_sounds: *const u8,
    pub path_preview: i32,
    // animation slice 4 (Frame routine in ai.md):
    pub anim_steps_tile: *const u8,
    pub anim_turn_while: *const u8,
    pub opt_sound: u8,
    pub opt_onscreen: u8,
    pub view_x: i32,
    pub view_y: i32,
    pub view_w: i32,
    pub view_h: i32,
    pub anim_signal: i32,
    pub effect_tile: i16,
    // sector start batch 1 (sector_start.md):
    pub supplies: *mut u8,
    pub equip_skill: *const u8,
    pub attach: *const u8,
    // sector start batch 2:
    pub guard_skill: u8,
    // sector start batches 3 and 4 (ground items):
    pub ground_items: *mut u8,
    pub notes: *mut u8,
    pub move_codes: *mut u8,
    pub held: *mut u8,
    pub blast_list: *mut u8,
    pub listed: *const u8,
    // sector start batch 5 (soldier start):
    pub t2_class: *const u8,
    pub enemy_watch: *mut u8,
    // sector start batch 6 (map patches, supply drops, plants):
    pub text_buf: *mut u8,
    pub item_buf: *mut u8,
    pub crate_state: *mut u8,
    pub crate_shown: *mut u8,
    // sector start batch 7 (fixed items, tmp file, ground blast):
    pub fixed_items: *const u8,
    pub sectors: *mut u8,
    pub bomb_count: i32,
    // sector start batch 8 (the whole sector start):
    pub scratch: *mut u8,
    pub team_on_duty: i32,
    pub purifier: u8,
    // sector start batch 11 (quest check):
    pub safe_opened: u8,
    // soldier update (soldier_update.md):
    pub screen_drawn: u8,
    pub interrupt_go: u8,
    pub turn_moves: u8,
    pub kept_merc: u8,
    pub next_selected: u8,
    pub quote_slot: u8,
    pub quote_tile: u16,
    pub quote_focus: u8,
    pub quote_delay: i8,
    pub quote_event: u8,
    pub opt_half_delay: u8,
    pub opt_follow: u8,
    pub opt_reload_msg: u8,
    pub alone_warned: u8,
    pub follow_all: u8,
    pub stop_timer: i32,
    pub interrupted: u8,
    pub walk_ap: i32,
    pub ap_warned: *mut u8,
    pub splash: *const u8,
    pub spotted: i32,
    pub opt_step_text: u8,
    // move order (soldier_update.md):
    pub key_shift: u8,
    pub key_alt: u8,
    pub opt_move_fx: u8,
    // one frame and the timer tick (soldier_update.md):
    pub seen_enemies: u16,
    pub in_flight: u8,
    pub merc_shown: u8,
    pub interrupt_turn: u8,
    pub fx_anims: *const u8,
    pub tick_step: i32,
    // merc view (soldier_update.md "Merc view"):
    pub view_rays: *const u8,
    pub obj_block: *const u8,
    pub story_finder: u8,
    pub spot_stop: u8,
    // turns (turns.md):
    pub itq: *mut u8,
    pub itq_len: u8,
    pub bled: *mut u8,
    pub timed_fx: *mut u8,
    pub new_round: u8,
    pub turn_timer: i16,
    pub turn_timer2: i16,
    pub shown_slot: i32,
    pub view_tile: i32,
    pub focus_slot: u8,
    pub turn_shown: u8,
    pub merc_to_show: u8,
    pub view_hold: u8,
    // turns (turns.md "Spend AP"):
    pub weather_tire: i32,
    pub merc_tire: i8,
    // new turn (turns.md "New turn"):
    pub round_lock: u8,
    pub round_lock2: u8,
    pub handed_over: u8,
    pub turn_flag: u8,
    pub interrupter: u8,
    pub speaker: u8,
    pub speech_wait: u8,
    pub stage: u8,
    pub redraw_next: u8,
    pub redraw_pending: i32,
    pub turn_clock: i32,
    pub show_timer: i32,
    pub sector_spoken: *mut u8,
    // shooting (shooting.md):
    pub silencer: *const u8,
    pub shot_sound: *const u8,
    pub impact_noise: *const u8,
    pub shot_range: *const u8,
    pub busy_timer: i32,
    pub replay_m: u8,
    pub first_hit: u8,
    pub fx_id: u8,
    // shooting batch 2 (shooting.md):
    pub dmg_text: *mut u8,
    pub marked_slot: u8,
    pub knockdown: u8,
    pub focus_last: u8,
    pub hit_scale: u8,
    // death (shooting.md batch 4):
    pub dead_mercs: i32,
    pub dead_allies: i32,
    pub dead_npc: i32,
    pub enemy_deaths: i32,
    pub squad_lost: u8,
    pub last_killer: u8,
    // aiming (shooting.md batch 5):
    pub posture: *const u8,
    pub window: *const u8,
    pub attack_sound: *const u8,
    pub diff_mod: *const u8,
    // click (click.md):
    pub key_ctrl: u8,
    // turn start (turns.md):
    pub fast_timer: i32,
    // selecting a merc (select.md):
    pub marks_shown: i32,
    pub marks_n: i32,
    pub marks: *mut u8,
    pub opt_path_marks: u8,
    pub sees_slot: u8,
    pub preview_slot: u8,
    // the rest of the update pass (soldier_update.md Update end, Fuses, Timer tick):
    pub ripple_timer: i32,
    pub ripple_tile: i32,
    pub ambient_t1: i32,
    pub ambient_t2: i32,
    pub ambient_count: u8,
    pub opt_ambient: u8,
    pub time_compress: u8,
    pub enemies_warned: u8,
    pub leave_reason: u8,
    pub fuse_beep_timer: i32,
    pub fuse_beep: u8,
    // the tactical loop head (soldier_update.md Loop head):
    pub turn_tick: i32,
    // leaving the sector (soldier_update.md Leaving the sector):
    pub quit_tactical: u8,
    // the inventory screen (inventory.md):
    pub inv_cursor: *mut u8,
    pub inv_swap: *mut u8,
    pub inv_picked: *mut u8,
    pub inv_give: *mut u8,
    pub item_rects: *const u8,
    pub slot_rects: *const u8,
    pub vest_owner: u8,
    pub mouse_x: i32,
    pub mouse_y: i32,
    pub mouse_buttons: u8,
    pub key_flags: u16,
    pub tip_item: u8,
    pub face_left: u8,
    pub cursor_drop: u8,
    pub drop_answer: i32,
    pub panel_dy: i32,
    pub voice_test: u8,
    // the day accounts (strategic.md Day accounts, Worker pool):
    pub accounts: *mut u8,
    pub prev_balance: i32,
    pub sector_order: *mut u8,
    // morning pay (strategic.md Morning pay); accounts is 0xA8 bytes for it (+0xA0 = resignations):
    pub profiles: *mut u8,
    pub stash_counts: *mut u8,
    pub stat_progress: *mut u8,
    pub greed: *const u8,
    // morning stat changes (strategic.md Morning stat changes):
    pub stat_changed: *mut u8,
    // back on duty (strategic.md Back on duty):
    pub duty7_merc: u8,
    // day start (strategic.md Day start):
    pub sector_replay: *mut u8,
    // story events at the day start (strategic.md Story events at the day start):
    pub guide_queue: *mut u8,
    // the day clock (turns.md The day clock):
    pub clock_minute: u8,
    pub clock_hour: u8,
    pub day_hours: i8,
    pub day_minutes: i32,
    pub day_bar: i32,
    pub hard_day: u8,
    pub night_warned: u8,
    pub guard_eta: *mut u8,
    pub guard_rec: *mut u8,
    // the guide's advice (strategic.md The guide's advice):
    pub guides_hired: u8,
    pub guide_wait: u8,
    // world_load.md section 4 step 3:
    pub idle_day: u8,
    // strategic.md Enemy moves:
    pub enemy_counter: u8,
    // strategic.md The day's verdict:
    pub start_trees: i32,
    pub start_workable: i32,
    pub start_tapped: i32,
    pub start_sectors: i32,
    pub start_cap: i32,
    pub start_plants: i32,
    pub item_told: *mut u8,
    pub bonus_due: u8,
    pub bonus: u16,
    // combat.md Blast, exact steps:
    pub blaster: u8,
    pub gas_clouds: *mut u8,
    pub tileset: u8,
    pub no_break: *const u8,
    // combat.md The listening device at a door, exact steps:
    pub walter_said: *mut u8,
    pub walter_next: *mut u8,
    pub walter_sector: u8,
    // panel.md Clicks on the bottom strip:
    pub strip_box: u8,
    // strategic.md The day replay:
    pub opt_replays: u8,
    pub replay_carry: u8,
    // MoveMercTo 0x1C608 confirm (cursor.md "The walk confirm"): option byte 0x1163C6, and the detector wait that
    // a library TacticalClick with item 0x4D left for the front-end (slot, tile; tile < 0 = none).
    pub opt_confirm_move: u8,
    pub detector_slot: u8,
    pub detector_tile: i16,
}

pub type RandomFn = unsafe extern "C" fn(ctx: *mut c_void, n: i32) -> i32;
pub type CallFn =
    unsafe extern "C" fn(ctx: *mut c_void, op: i32, args: *const i32, nargs: i32, out: *mut u8, out_size: i32) -> u32;

/// The host (port_api.md "Host").
#[repr(C)]
pub struct Ja1Host {
    pub ctx: *mut c_void,
    pub random: Option<RandomFn>,
    pub call: Option<CallFn>,
    /// bit n set: op n goes to the host even when the library implements it.
    pub host_ops: u64,
}

/// Host call op numbers (port_api.md host table).
pub mod op {
    pub const IDLE: i32 = 1;
    pub const NOISE_TILE: i32 = 2;
    pub const FIND_DRY_TILE: i32 = 3;
    pub const PATROL_TILE: i32 = 4;
    pub const BUDDY_TILE: i32 = 5;
    pub const DIRECTION: i32 = 6;
    pub const TILE_DIST: i32 = 7;
    pub const NEWS_VALUE: i32 = 8;
    pub const SECTOR_VALUE: i32 = 9;
    pub const APPROACH_TILE: i32 = 10;
    pub const ALLY_CALL_TILE: i32 = 11;
    pub const SEARCH_TILE: i32 = 12;
    pub const MOVE_AP: i32 = 13;
    pub const REACH_AP: i32 = 14;
    pub const ATTACK_READY: i32 = 15;
    pub const SWAP_HAND: i32 = 16;
    pub const ACTION_AP: i32 = 17;
    pub const CAN_STAND_AT: i32 = 18;
    pub const MISSION_CANCEL: i32 = 19;
    pub const OPP_STRENGTH: i32 = 20;
    pub const RETREAT_TILE: i32 = 21;
    pub const ADVANCE_TILE: i32 = 22;
    pub const TARGET_TILE: i32 = 23;
    pub const GUN_OPTION: i32 = 24;
    pub const THROW_OPTION: i32 = 25;
    pub const KNIFE_OPTION: i32 = 26;
    pub const BUSY: i32 = 27;
    pub const TURN: i32 = 28;
    pub const WALK_TO: i32 = 29;
    pub const CLICK: i32 = 30;
    pub const SPEND_AP: i32 = 31;
    /// combat.md Mission blast (library op).
    pub const MISSION_BLAST: i32 = 32;
    pub const RADIO_RESULT: i32 = 33;
    pub const SHARE_SIGHTINGS: i32 = 34;
    pub const PERCEIVE: i32 = 35;
    pub const REDRAW: i32 = 36;
    pub const DELAY: i32 = 37;
    pub const SANTINO_SPEECH: i32 = 38;
    pub const FIRE: i32 = 39;
    pub const PATH_AP: i32 = 40;
    pub const FIND_PATH: i32 = 41;
    pub const FIRE_LINE: i32 = 42;
    pub const CONNECTED_HOME: i32 = 43;
    pub const QUEST_CHECK: i32 = 44;
    pub const SHOT_AP: i32 = 45;
    pub const CHANCE_TO_HIT: i32 = 46;
    pub const DIV_ZERO: i32 = 47;
    pub const HIT_TEST: i32 = 48;
    pub const SIGHT_LINE: i32 = 49;
    pub const END_TASK: i32 = 50;
    pub const REPLACE: i32 = 51;
    pub const SET_ANIM: i32 = 52;
    pub const STOP_ANIM: i32 = 53;
    pub const MERC_MESSAGE: i32 = 54;
    pub const UI_REFRESH: i32 = 55;
    pub const ANIM_TURN: i32 = 56;
    pub const MERC_TEXT: i32 = 57;
    pub const RESERVE_AP: i32 = 58;
    pub const WALK_SOUND: i32 = 59;
    pub const SFX: i32 = 60;
    pub const ANIM_FRAME: i32 = 61;
    pub const REVEAL_VIEW: i32 = 62;
    pub const ENEMY_TURNED: i32 = 63;
    pub const GUARD_TURNED: i32 = 64;
    pub const EFFECT_SLOT: i32 = 65;
    pub const TILE_EFFECT: i32 = 66;
    pub const QUOTE: i32 = 67;
    pub const GUN_JAM: i32 = 68;
    pub const USE_SPECIAL: i32 = 69;
    pub const DOOR_FX: i32 = 70;
    pub const POPUPS: i32 = 71;
    pub const STOP_WALK: i32 = 72;
    pub const PICKUP_HERE: i32 = 73;
    pub const USE_ON_TILE: i32 = 74;
    pub const BURY_MINE: i32 = 75;
    pub const REVIVE_ROLL: i32 = 76;
    pub const MELEE_HIT: i32 = 77;
    pub const KILL: i32 = 78;
    pub const START_ATTACK: i32 = 79;
    pub const ATTACK_GO: i32 = 80;
    pub const LAUNCH: i32 = 81;
    pub const MERC_DIES: i32 = 82;
    pub const ANIM_END: i32 = 83;
    pub const ANIM_STEP: i32 = 84;
    pub const CURSOR_BACK: i32 = 85;
    pub const OPEN_PATCH: i32 = 86;
    pub const READ: i32 = 87;
    pub const CLOSE: i32 = 88;
    pub const REPLAY_EVENT: i32 = 89;
    pub const EXPLODE: i32 = 90;
    pub const EFFECT: i32 = 91;
    pub const OPEN_TMP: i32 = 92;
    pub const SECTOR_RESETS: i32 = 93;
    pub const KEEP_SELECTED: i32 = 94;
    pub const SECTOR_TAIL: i32 = 95;
    pub const SEEK: i32 = 96;
    pub const ANIM_NEXT: i32 = 97;
    pub const WALK_BLOCKED: i32 = 98;
    pub const FOCUS: i32 = 99;
    pub const CRY: i32 = 100;
    pub const VOICE: i32 = 101;
    pub const RELOAD_CHECK: i32 = 102;
    pub const QUOTE_EVENT: i32 = 103;
    pub const CLOSE_DOOR: i32 = 104;
    pub const STAT_PRACTICE: i32 = 105;
    pub const CONSUME_TRIGGER: i32 = 106;
    pub const BREAK_OBJECT: i32 = 107;
    pub const TRIGGER_ITEM: i32 = 108;
    pub const TAKE_GROUND_ITEM: i32 = 109;
    pub const TAKE_DAMAGE: i32 = 110;
    pub const ENEMY_STEP: i32 = 111;
    pub const TAC_REDRAW: i32 = 112;
    pub const MERC_INTERRUPT: i32 = 113;
    pub const NEXT_TURN: i32 = 114;
    pub const SIGHT_CHECK: i32 = 115;
    pub const ASK_INTERRUPT: i32 = 116;
    pub const STEP_NOISE: i32 = 117;
    pub const MINE_FLAG: i32 = 118;
    pub const AI_THINK: i32 = 119;
    pub const LOW_AP_STOP: i32 = 120;
    pub const USE_COST: i32 = 121;
    pub const THROW_FOLLOW: i32 = 122;
    pub const TURN_BANNER: i32 = 123;
    pub const NEAREST_MERC: i32 = 124;
    pub const MESSAGE: i32 = 125;
    pub const MOVE_SOUND: i32 = 126;
    pub const MAKE_NOISE: i32 = 127;
    pub const ASK_MERC_INTERRUPT: i32 = 128;
    pub const STEP_TEXT: i32 = 129;
    pub const TILE_MARKER: i32 = 130;
    pub const ITQ_POP: i32 = 131;
    pub const TURN_HAND_OVER: i32 = 132;
    pub const ROUND_END: i32 = 133;
    pub const NEW_TURN: i32 = 134;
    pub const PORTRAIT: i32 = 135;
    pub const PROJECTILE_STEP: i32 = 136;
    pub const ACTIVE_FRAME: i32 = 137;
    pub const SOLDIER_FRAME: i32 = 138;
    pub const STEP_SOUND_STOP: i32 = 139;
    pub const MOVE_ORDER: i32 = 140;
    pub const START_TURN: i32 = 141;
    pub const MOUSE_HIDE: i32 = 142;
    pub const PANEL_REDRAW: i32 = 144;
    pub const MOUSE_OFF: i32 = 145;
    pub const MOUSE_MOVE: i32 = 146;
    pub const MOUSE_SAVE: i32 = 147;
    pub const PANEL_SLOTS: i32 = 148;
    pub const PORTRAIT_REFRESH: i32 = 149;
    pub const TIMED_EFFECT: i32 = 150;
    pub const AID_TICK: i32 = 151;
    pub const TURN_REST: i32 = 152;
    pub const WOUND_BAR: i32 = 153;
    pub const ENERGY_BAR: i32 = 154;
    pub const MERC_PANEL: i32 = 155;
    pub const PANEL_UPDATE: i32 = 156;
    pub const MOUSE_REFRESH: i32 = 157;
    pub const TURN_UI: i32 = 158;
    pub const GUARDS_ARRIVE: i32 = 159;
    pub const SECTOR_TICK: i32 = 160;
    pub const GAS_TICK: i32 = 161;
    pub const MOUSE_CHECK: i32 = 162;
    pub const CURSOR_RESET: i32 = 163;
    pub const VIEW_SAVE: i32 = 164;
    pub const VIEW_RESTORE: i32 = 165;
    pub const ITEM_PANEL: i32 = 166;
    pub const SPEECH_READY: i32 = 167;
    pub const SECTOR_SPEECH: i32 = 168;
    pub const STAGE_EFFECTS: i32 = 169;
    pub const STAGE_FIVE: i32 = 170;
    pub const KEPT_TURN_START: i32 = 171;
    pub const ENEMY_FOCUS: i32 = 172;
    pub const SHOT_ALERT: i32 = 173;
    pub const ITEM_COND: i32 = 174;
    pub const BULLET_DAMAGE: i32 = 175;
    pub const LAND_ITEM: i32 = 176;
    pub const STORY_HIT: i32 = 177;
    pub const PUFF: i32 = 178;
    pub const DOOR_LOOKUP: i32 = 179;
    pub const HIT_LOCATION: i32 = 180;
    pub const KNOCKDOWN_ANIM: i32 = 181;
    pub const INTERRUPT_CHECK: i32 = 182;
    pub const LOSS_MSG: i32 = 183;
    pub const MERC_SEES: i32 = 184;
    pub const CLICK_PANEL: i32 = 185;
    pub const DEATH_SHOW: i32 = 186;
    pub const SECTOR_WON: i32 = 187;
    pub const SQUAD_LOST: i32 = 188;
    pub const RELOADED: i32 = 190;
    pub const FIRST_AID: i32 = 191;
    pub const ATTACK_CURSOR: i32 = 192;
    pub const VOC: i32 = 193;
    pub const BANNER: i32 = 194;
    // select.md
    pub const SELECT_LIGHT: i32 = 195;
    pub const PANEL_VIEW: i32 = 196;
    pub const SEES_MSG: i32 = 197;
    pub const MOUSE_WAIT: i32 = 198;
    pub const CURSOR_STATE: i32 = 199;
    pub const CURSOR_SELECT: i32 = 200;
    // soldier_update.md Update end
    pub const SECTOR_GAINED: i32 = 201;
    pub const WON_QUOTE: i32 = 202;
    pub const ENEMIES_MSG: i32 = 203;
    pub const MUSIC: i32 = 204;
    pub const TILE_ANIM: i32 = 205;
    pub const PAL_CYCLE: i32 = 206;
    pub const PAL_SET: i32 = 207;
    pub const STRIP: i32 = 208;
    // combat.md Doors
    pub const DOOR_SND: i32 = 209;
    pub const DOOR_ANIM: i32 = 210;
    // ai.md Noise
    pub const HEARS: i32 = 211;
    pub const NOISE_INT: i32 = 212;
    pub const HEARS_MSG: i32 = 213;
    // soldier_update.md Leaving the sector
    pub const LEAVE_SECTOR: i32 = 214;
    pub const FADE: i32 = 215;
    pub const MUSIC_STOP: i32 = 216;
    pub const END_OF_DAY: i32 = 217;
    pub const RESOLVE_BATTLE: i32 = 218;
    pub const SAVE_TMP: i32 = 219;
    pub const TIMER_OFF: i32 = 220;
    // soldier_update.md End of day
    pub const EOD_BEGIN: i32 = 254;
    pub const EOD_WAIT: i32 = 255;
    pub const EOD_TEXT: i32 = 256;
    pub const EOD_POLL: i32 = 257;
    pub const EOD_SOUND_STOP: i32 = 258;
    pub const OVERHEAD_SOUNDS: i32 = 259;
    pub const SHOW_SCREEN: i32 = 260;
    // strategic.md Worker pool and natives who quit
    pub const NATIVES_QUIT_MSG: i32 = 261;
    pub const MAP_REDRAW: i32 = 262;
    // strategic.md Sector click on the island map
    pub const GUIDE_SAY: i32 = 302;
    pub const DAY_ASK: i32 = 303;
    // strategic.md Sunrise
    pub const SUNRISE_SHOW: i32 = 304;
    // strategic.md Strategic screen opening
    pub const MERC_GONE: i32 = 305;
    pub const MAP_SHOW: i32 = 306;
    pub const QUEST_RECORD: i32 = 307;
    pub const STASH_TAKE: i32 = 308;
    // turns.md The day clock, Time compression
    pub const DAY_BAR: i32 = 309;
    pub const ENEMY_PICK: i32 = 310;
    pub const ENEMY_MOVE: i32 = 311;
    pub const GUARD_ENTER: i32 = 312;
    pub const MODE_BANNER: i32 = 313;
    pub const GUARDS_MSG: i32 = 314;
    pub const MOUSE_RELEASE: i32 = 315;
    pub const REFRESH: i32 = 316;
    // strategic.md The guide's advice
    pub const BRENDA_SAY: i32 = 317;
    pub const PANEL_DRAW: i32 = 318;
    pub const GUIDE_OFFER: i32 = 319;
    pub const MERC_JOIN: i32 = 320;
    // ai.md Sightings as steps
    pub const GUARD_SEES_MSG: i32 = 326;
    pub const CLEAR_ROOMS: i32 = 327;
    // strategic.md Morning pay
    pub const FACE_CLEAR: i32 = 263;
    pub const STASH_PUT: i32 = 264;
    pub const FACE_MOVE: i32 = 265;
    pub const TEAM_REDRAW: i32 = 266;
    pub const RUNS_OFF: i32 = 267;
    pub const ISLAND_MAP: i32 = 268;
    pub const RUNS_OFF_END: i32 = 269;
    pub const FIRE_QUOTE: i32 = 328;
    /// strategic.md The A.I.M. screen: the named merc's voice remark (profile, m); A.I.M. merc removed (slot).
    pub const AIM_REMARK: i32 = 337;
    pub const AIM_REMOVED: i32 = 338;
    /// combat.md Springing a ground item, exact steps: the trigger click (host); call_enemies, take_patch and
    /// toggle_doors are library ops; pick_up (host).
    pub const CALL_ENEMIES: i32 = 340;
    pub const TAKE_PATCH: i32 = 341;
    pub const TOGGLE_DOORS: i32 = 342;
    pub const PICK_UP: i32 = 343;
    pub const MINE_SPOTTED: i32 = 247;
    pub const DISARM: i32 = 248;
    pub const CURSOR_TO_SOLDIER: i32 = 344;
    pub const DISARM_ASK: i32 = 345;
    pub const GROUND_ITEM_RESET: i32 = 346;
    pub const MENU_REDRAW: i32 = 347;
    pub const WALTER_SAY: i32 = 348;
    pub const REPLAY_COUNT: i32 = 353;
    pub const REPLAY_RECORD: i32 = 354;
    pub const REPLAY_ANIM: i32 = 355;
    pub const REPLAY_DRAW: i32 = 356;
    /// SlideViewToTile? 0x3F578 (tile): only fan fix F15 calls it from the library.
    pub const SLIDE_VIEW: i32 = 357;
    /// DrawProjectilePass? 0x17548, its effect-record part (blast.rs effect_pass): the frame's pass and the one that
    /// MercDies? runs through TacticalRedraw(1) (#70 row 30); arg = the count limit (0x13, overview 0x16). Library op.
    pub const EFFECT_PASS: i32 = 358;
    /// EffectHit? 0x173B4 (tile, kind, power) as effect_pass calls it. Library op.
    pub const EFFECT_HIT: i32 = 359;
    /// Mod dg_lines (dglines.rs), not in the original: (slot, Deadly Games DAY line; 0 = a waiting line does not play).
    pub const DG_LINE: i32 = 360;
    // strategic.md Enemy moves:
    pub const ENEMY_WALK_IN: i32 = 329;
    pub const HOME_LOST_MSG: i32 = 330;
    pub const RATING_WORD: i32 = 331;
    // strategic.md Sector battles
    pub const BATTLE_UI: i32 = 332;
    pub const BATTLE_WAIT: i32 = 333;
    pub const BATTLE_BOX: i32 = 334;
    pub const BATTLE_MSG: i32 = 335;
    pub const EXPLODE_ART: i32 = 336;
    // strategic.md Corpse export
    pub const CORPSE_ASK: i32 = 292;
    pub const CORPSE_PAID: i32 = 293;
    pub const CORPSE_END: i32 = 294;

    /// The ops the library implements itself (port_api.md "Library ops").
    pub const LIBRARY: u64 = 1 << NOISE_TILE
        | 1 << IDLE
        | 1 << DIRECTION
        | 1 << TILE_DIST
        | 1 << STOP_ANIM
        | 1 << WALK_TO
        | 1 << PATH_AP
        | 1 << FIND_PATH
        | 1 << FIND_DRY_TILE
        | 1 << PATROL_TILE
        | 1 << BUDDY_TILE
        | 1 << NEWS_VALUE
        | 1 << SECTOR_VALUE
        | 1 << CONNECTED_HOME
        | 1 << APPROACH_TILE
        | 1 << ALLY_CALL_TILE
        | 1 << CAN_STAND_AT
        | 1 << SEARCH_TILE
        | 1 << OPP_STRENGTH
        | 1 << RETREAT_TILE
        | 1 << ADVANCE_TILE
        | 1 << TARGET_TILE
        | 1 << GUN_OPTION
        | 1 << THROW_OPTION
        | 1 << KNIFE_OPTION
        | 1 << FIRE_LINE
        | 1 << SIGHT_LINE
        | 1 << ACTION_AP
        | 1 << SHOT_AP
        | 1 << RADIO_RESULT
        | 1 << MISSION_CANCEL
        | 1 << QUEST_CHECK
        | 1 << MISSION_BLAST
        | 1 << REPLACE
        | 1 << SET_ANIM
        | 1 << ANIM_TURN
        | 1 << RESERVE_AP
        | 1 << ANIM_FRAME
        | 1 << SPEND_AP
        | 1 << FIRE
        | 1 << CHANCE_TO_HIT
        | 1 << HIT_TEST
        | 1 << CLICK
        | 1 << ATTACK_READY
        | 1 << REACH_AP
        | 1 << REVEAL_VIEW
        | 1 << PERCEIVE
        | 1 << SHARE_SIGHTINGS
        | 1 << END_TASK
        | 1 << TURN
        | 1 << MOVE_AP
        | 1 << SWAP_HAND
        | 1 << BUSY;
}

/// Soldier record offsets (defs/types.toml struct.soldier; ai.md "One tick" for +0x120 / +0x124).
mod f {
    pub const ITEMS: usize = 0x000; // item[12], 12 bytes each, byte 0 = type
    pub const B09C: usize = 0x09C;
    pub const AI_TYPE: usize = 0x0BA;
    pub const ALERT: usize = 0x0BB;
    pub const LAST_TARGET_TILE: usize = 0x0D0;
    pub const ACTION_TICKS: usize = 0x0F0;
    pub const WALK_FAIL_TILE: usize = 0x10E;
    pub const TILE: usize = 0x114;
    pub const X2: usize = 0x116;
    pub const Y2: usize = 0x118;
    pub const WALK_TARGET: usize = 0x120;
    pub const STEP_TILE: usize = 0x124;
    pub const X: usize = 0x126;
    pub const Y: usize = 0x128;
    pub const HOME_TILE: usize = 0x12E;
    pub const CALM_BONUS: usize = 0x131;
    pub const AI_TARGET: usize = 0x132;
    pub const IN_PLAY: usize = 0x138;
    pub const IN_CUR_SECTOR: usize = 0x182;
    pub const HP: usize = 0x183;
    pub const HP_MAX: usize = 0x184;
    pub const ENERGY: usize = 0x18A;
    pub const EXPLOSIVES: usize = 0x18F;
    pub const B197: usize = 0x197;
    pub const FACING: usize = 0x1A1;
    pub const TURN_TO: usize = 0x1A2;
    pub const AP_LEFT: usize = 0x1A5;
    pub const B1A8: usize = 0x1A8;
    pub const B1AB: usize = 0x1AB;
    pub const TURN_DONE: usize = 0x1B0;
    pub const GROUND_UNDER: usize = 0x1B2;
    pub const OBJECT_UNDER: usize = 0x1B4;
    pub const B1B8: usize = 0x1B8;
    pub const RETHINK: usize = 0x1C1;
    pub const B1C4: usize = 0x1C4;
    pub const POST_FACING: usize = 0x1CF;
    pub const AI_ACTION: usize = 0x1D1;
    pub const ATTITUDE: usize = 0x1D3;   // debug page "attitude" (cursor.md:551)
    pub const ORDERS: usize = 0x1D4;    // debug page "orders" (cursor.md:551)
    pub const B1D5: usize = 0x1D5;
    pub const ACTION_RUNNING: usize = 0x1D6;
    pub const B1D7: usize = 0x1D7;
    pub const ATTACK_SLOT: usize = 0x1D8;
    pub const ANIM: usize = 0x1E8;
    pub const ANIM_IDX: usize = 0x1F3;
    pub const AIM: usize = 0x1FD;
}

const REC: usize = 0x200;

/// Bleed step 1 (turns.md "Bleed"): the bleed runs when the wounds +0x185 are above 12 or the bleeding mark +0x186 is
/// 1, and not while the merc gives or gets first aid (+0x1B9 4 or 6). Also the #79 bleed marks (ja1front panel.rs).
pub fn bleed_runs(wounds: i8, mark: i8, aid: u8) -> bool {
    (wounds > 12 || mark == 1) && !matches!(aid, 4 | 6)
}

/// TileDistance (update.rs tile_dist): the larger of the row and column distances, C division.
pub fn tile_distance(a: i32, b: i32) -> i32 {
    update::tile_dist(a, b)
}

/// MoveMercTo 0x1C608 step 2 (update.rs u_move_to): a relentless merc (+0x19C = 3, personality.md row 3) with a move
/// left (+0x1D5 > 0) is "not done with the target" (DAY quote 8) while the soldier on his target tile +0xD0 lives
/// (tile byte 5 & 0x7F = a slot below 0x30, health > 0) and his hand item +0x00 is 1..0x10 with +0x01 set; an item
/// 0x0F..0x10 counts only at distance 1 on the same row and column (never: the quirk is kept). `tile5` = tile byte 5,
/// `hp_of` = health +0x183 of a slot, `dist` = TileDistance (called only for an item 0x0F..0x10). Also the #79 mark
/// "locked on target" (ja1front panel.rs).
pub fn relentless_lock(rec: &[u8], tile5: impl Fn(i32) -> u8, hp_of: impl Fn(usize) -> i32,
                       mut dist: impl FnMut(i32, i32) -> i32) -> bool {
    let s16 = |o: usize| i16::from_le_bytes([rec[o], rec[o + 1]]) as i32;
    let d = s16(0xD0);
    if !(rec[0x19C] == 3 && rec[0x1D5] as i8 > 0 && d != NONE as i16 as i32) {
        return false;
    }
    let o = (tile5(d) & 0x7F) as usize;
    let ty = rec[0x00];
    // SPEC GAP: the hand gun state, +0x00 and +0x01 are read on the soldier's own record.
    if !(o < 0x30 && hp_of(o) > 0 && (1..=0x10).contains(&ty) && rec[0x01] != 0) {
        return false;
    }
    let me = s16(0x114);
    let (row, col) = (|t: i32| t / 56, |t: i32| t - (t / 56) * 56);
    ty < 0xF || (dist(me, d) == 1 && col(me) == col(d) && row(me) == row(d))
}

/// Extra X10 fixed_perks (Insert #14271 todo 1): the soldier that relentless merc `slot` (0..7) shot at last (the
/// occupant of his aim tile at the shot, aim.rs step 8); 0xFF = none. Program state: a load or a new sector starts
/// with none until he fires again (the lock also needs +0xD0, which the sector entry clears).
static PERK_TARGET: [std::sync::atomic::AtomicU8; 8] = [const { std::sync::atomic::AtomicU8::new(0xFF) }; 8];

/// The soldier of the X10 relentless lock of merc `slot`, if any.
pub fn perk_target(slot: usize) -> Option<usize> {
    let t = PERK_TARGET.get(slot)?.load(std::sync::atomic::Ordering::Relaxed);
    (t < 0x30).then_some(t as usize)
}

/// Sets (or clears, None) the soldier of the X10 relentless lock of merc `slot`.
pub fn perk_target_set(slot: usize, t: Option<usize>) {
    if let Some(a) = PERK_TARGET.get(slot) {
        a.store(t.filter(|&t| t < 0x30).map_or(0xFF, |t| t as u8), std::sync::atomic::Ordering::Relaxed);
    }
}

/// Extra X10 fixed_perks (Insert #15215): does relentless merc `slot` (0..7) see his perk_target with his own eyes
/// now? Cached per merc by `perk_sight_refresh` (one Sight line per merc with a target); 0 = no.
static PERK_SEES: [std::sync::atomic::AtomicU8; 8] = [const { std::sync::atomic::AtomicU8::new(0) }; 8];

/// The cached own-sight answer of merc `slot` for his X10 lock (see `perk_sight_refresh`).
pub fn perk_sees(slot: usize) -> bool {
    PERK_SEES.get(slot).is_some_and(|a| a.load(std::sync::atomic::Ordering::Relaxed) != 0)
}

/// Sets the cached own-sight answer of merc `slot` (tests; `perk_sight_refresh` in the game).
pub fn perk_sees_set(slot: usize, v: bool) {
    if let Some(a) = PERK_SEES.get(slot) {
        a.store(v as u8, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Extra X10 (Insert #15215): computes `perk_sees` again for the 8 mercs: with the mod on and a perk_target, the
/// game's own merc sighting test from the merc to that soldier (sightings.rs `perk_sees_now`: Sight check steps 1-4,
/// no write); else no. Callers: the move gate and the hand refusal (each check), the front-end once per tactical
/// frame and before the fire block. Costs one Sight line per merc with a target.
pub fn perk_sight_refresh(w: *mut Ja1World, h: *const Ja1Host) {
    for k in 0..8usize {
        let v = crate::perks::lock_rule_mod()
            && perk_target(k).is_some_and(|o| run(w, h, k as i32, false, |a| a.perk_sees_now(o)));
        perk_sees_set(k, v);
    }
}

/// C entry of `perk_sight_refresh` (the front-end).
#[no_mangle]
pub extern "C" fn ja1_perk_sight(w: *mut Ja1World, h: *const Ja1Host) {
    perk_sight_refresh(w, h)
}

/// Extra X10 fixed_perks (Insert #14269 todo 1 + Insert #14271): the relentless lock with the perk faults fixed.
/// The retail tests (`relentless_lock`: +0x19C = 3, +0x1D5 > 0, +0xD0 set, hand item 1..0x10, the 0x0F..0x10 quirk)
/// stay; then (a) the gun can fire: rounds +0x01 s8 > 0 (0 = no ammo, below 0 = jammed: soldier_update.md "Merc
/// sighting") and condition +0x02 s8 10+ (below 10 = ITEM BROKEN); (b) the target is the soldier `target` that he
/// shot at (perk_target), wherever he stands, not the occupant of the tile +0xD0: he lives (`hp_of` > 0); (c) Insert
/// #15215 (the maintainer 2026-11-30, "lets try it"): the merc sees him now with his OWN eyes: `sees(target)` = the game's own
/// merc sighting test from this merc (sightings.rs `perk_sees_now`, cached per merc by `perk_sight_refresh`, read
/// by `perk_sees`): walls, brush and his sight range count; a friend's sight does not. (Before: his sight byte
/// +0x112 + target = 1 AND the team-wide "visible" count +0x9C > 0; the byte stays 1 after the target leaves and
/// +0x9C counts any merc, so a target behind a wall that a friend saw kept the lock.) `tile_of` = the tile +0x114
/// of a slot (only for the 0x0F..0x10 quirk).
pub fn relentless_lock_mod(rec: &[u8], target: Option<usize>, hp_of: impl Fn(usize) -> i32, sees: impl Fn(usize) -> bool,
                           tile_of: impl Fn(usize) -> i32, mut dist: impl FnMut(i32, i32) -> i32) -> bool {
    let s16 = |o: usize| i16::from_le_bytes([rec[o], rec[o + 1]]) as i32;
    if !(rec[0x19C] == 3 && rec[0x1D5] as i8 > 0 && s16(0xD0) != NONE as i16 as i32) {
        return false;
    }
    let Some(o) = target.filter(|&o| o < 0x30) else { return false };
    let ty = rec[0x00];
    if !((1..=0x10).contains(&ty) && rec[0x01] as i8 > 0 && rec[0x02] as i8 >= 10 && hp_of(o) > 0) {
        return false;
    }
    if !sees(o) {
        return false;
    }
    // Insert #14274 fault 2: types 0x0F / 0x10 are the Knife and the Combat Knife (JA.EXE item names 0x96BD0). The
    // retail test (MoveMercTo 0x1C6F9: TileDistance = 1 AND the same TileColPx AND the same TileRowPx = the same tile)
    // can never hold, so a knife never locks. Mod: a knife locks while the target is next to him (distance 1 or less).
    let (me, d) = (s16(0x114), tile_of(o));
    ty < 0xF || dist(me, d) <= 1
}

/// The relentless lock that the game uses: `relentless_lock_mod` with extra X10 on, else the retail
/// `relentless_lock`. `slot` = the merc's slot (for perk_target); `tile5`, `hp_of`, `tile_of`, `dist` as there.
pub fn relentless_lock_now(rec: &[u8], slot: usize, tile5: impl Fn(i32) -> u8, hp_of: impl Fn(usize) -> i32,
                           tile_of: impl Fn(usize) -> i32, dist: impl FnMut(i32, i32) -> i32) -> bool {
    if crate::perks::lock_rule_mod() {
        relentless_lock_mod(rec, perk_target(slot), hp_of, |_| perk_sees(slot), tile_of, dist)
    } else {
        relentless_lock(rec, tile5, hp_of, dist)
    }
}

/// Extra X10 fixed_perks (Insert #14269 todos 2-4): the hand entries 0 and 1 of merc `slot` stay put (no pick-up,
/// drop, swap, give or reload, strip and inventory screen; their boxes draw dark) while his modded relentless lock
/// holds. `soldiers` = the 48 records. Checked each time (each click, each draw), so the hands come free on the next
/// frame after the target dies, the gun empties, jams or breaks, or the merc loses sight of him. Off = never.
pub fn perk_hands_locked(soldiers: &[u8], slot: usize) -> bool {
    if !crate::perks::lock_rule_mod() || slot >= 8 {
        return false;
    }
    let Some(rec) = soldiers.get(slot * REC..slot * REC + REC) else { return false };
    let hp_of = |o: usize| soldiers.get(o * REC + 0x183).map_or(0, |&h| h as i8 as i32);
    let tile_of = |o: usize| soldiers.get(o * REC + 0x114..o * REC + 0x116).map_or(-1, |b| i16::from_le_bytes([b[0], b[1]]) as i32);
    relentless_lock_mod(rec, perk_target(slot), hp_of, |_| perk_sees(slot), tile_of, tile_distance)
}

/// The tire cost step 5 (turns.rs): a merc that cannot swim (+0x19C = 5, personality.md row 5) in a swim animation
/// (0x39, 0x3A, 0x3C) tires five times as fast. Also the #79 mark "cannot swim" (ja1front panel.rs).
pub fn swim_tired(attitude: u8, anim: u16) -> bool {
    attitude == 5 && matches!(anim as i16, 0x39 | 0x3A | 0x3C)
}

/// The current animation code of a soldier record (u16 at +0x1E8 + 2 x +0x1F3), as anim.rs cur_anim.
pub fn rec_anim(rec: &[u8]) -> u16 {
    let i = 0x1E8 + 2 * rec[0x1F3] as usize;
    u16::from_le_bytes([rec[i], rec[i + 1]])
}

/// NearestMerc 0x1AAF0 (EAX = soldier, EDX = the caller's EDX) -> the distance to the nearest other merc, at most 99
/// (0x63). Register quirk (asm 0x1AB00..0x1AB53): the soldier's own tests (hp 15+, in sector, in play) and "k is not
/// the own slot +0x17A" gate only the TileDistance call (k's tile, own tile); the compare with the best runs for each
/// k = 0..7 with the last EDX, so the own slot compares the previous distance, or the entry `edx` for slot 0 (and for
/// every k when the own tests fail). The other merc's state is never tested: an empty or dead slot counts with its
/// tile word. Also the #79 mark "nervous alone" (ja1front panel.rs) reads it.
pub fn nearest_merc(soldiers: &[u8], slot: usize, edx: i32) -> i32 {
    let me = &soldiers[slot * REC..(slot + 1) * REC];
    let ok = me[0x183] as i8 >= 15 && me[0x182] != 0 && me[0x138] != 0;
    let tile = |r: &[u8]| i16::from_le_bytes([r[0x114], r[0x115]]) as i32;
    let (mut best, mut d) = (0x63, edx);
    for k in 0..8usize {
        if k != me[0x17A] as usize && ok {
            d = update::tile_dist(tile(&soldiers[k * REC..]), tile(me));
        }
        if d < best {
            best = d;
        }
    }
    best
}

/// Extra X10 fixed_perks (Insert #14274 fault 1): NearestMerc without the register quirk. Only another merc (k is not
/// the own slot +0x17A) that passes the game's own "can act here" tests (the tests 0x1AB0C..0x1AB28 make on the
/// nervous merc himself: hp 15+, +0x182 != 0, +0x138 != 0) counts; a dead, dying, empty or out-of-sector slot does
/// not. No caller EDX. At most 99.
pub fn nearest_merc_mod(soldiers: &[u8], slot: usize) -> i32 {
    let rec = |k: usize| &soldiers[k * REC..(k + 1) * REC];
    let acts = |r: &[u8]| r[0x183] as i8 >= 15 && r[0x182] != 0 && r[0x138] != 0;
    let me = rec(slot);
    if !acts(me) {
        return 0x63;
    }
    let tile = |r: &[u8]| i16::from_le_bytes([r[0x114], r[0x115]]) as i32;
    (0..8usize)
        .filter(|&k| k != me[0x17A] as usize && acts(rec(k)))
        .map(|k| update::tile_dist(tile(rec(k)), tile(me)))
        .fold(0x63, i32::min)
}

/// NearestMerc as the game uses it: `nearest_merc_mod` with extra X10 on, else the retail `nearest_merc`.
pub fn nearest_merc_now(soldiers: &[u8], slot: usize, edx: i32) -> i32 {
    if crate::fanfix::extra_on(10) {
        nearest_merc_mod(soldiers, slot)
    } else {
        nearest_merc(soldiers, slot, edx)
    }
}

#[cfg(test)]
mod relentless_mod_tests {
    use super::{relentless_lock, relentless_lock_mod, tile_distance, REC};
    /// Merc 0 relentless on tile 1000 with a pistol (type 5, 5 rounds, condition 50), aim tile 1010 where enemy 0x2A
    /// (health 40) stands and merc 0 sees him; merc 1 (health 60) on tile 1001.
    fn world() -> (Vec<u8>, Vec<u8>) {
        let mut so = vec![0u8; 0x30 * REC];
        let mut tiles = vec![0u8; 3136 * 8];
        (so[0x19C], so[0x1D5], so[0x00], so[0x01], so[0x02], so[0x112 + 0x2A]) = (3, 1, 5, 5, 50, 1);
        so[0x114..0x116].copy_from_slice(&1000i16.to_le_bytes());
        so[0xD0..0xD2].copy_from_slice(&1010i16.to_le_bytes());
        tiles[1010 * 8 + 5] = 0x2A;
        so[0x2A * REC + 0x183] = 40;
        so[0x2A * REC + 0x9C] = 1;                  // the map draws him (one merc sees him)
        so[0x2A * REC + 0x114..0x2A * REC + 0x116].copy_from_slice(&1010i16.to_le_bytes());
        so[REC + 0x183] = 60;
        so[REC + 0x114..REC + 0x116].copy_from_slice(&1001i16.to_le_bytes());
        (so, tiles)
    }
    fn modded(so: &[u8], target: Option<usize>) -> bool {
        let hp = |o: usize| so[o * REC + 0x183] as i8 as i32;
        let tile = |o: usize| i16::from_le_bytes([so[o * REC + 0x114], so[o * REC + 0x115]]) as i32;
        // Stand-in for the own Sight line (sees): the merc's sight byte +0x112 + target = 1 in these pure tests; the
        // real Sight line is tested in tests::relentless_lock_needs_own_sight_line.
        let sees = |o: usize| so[0x112 + o] == 1;
        relentless_lock_mod(&so[..REC], target, hp, sees, tile, tile_distance)
    }
    fn retail(so: &[u8], tiles: &[u8]) -> bool {
        relentless_lock(&so[..REC], |t| tiles[t as usize * 8 + 5], |o| so[o * REC + 0x183] as i8 as i32, tile_distance)
    }

    /// Insert #14269 todo 1: the lock needs a gun that can fire.
    #[test]
    fn the_lock_needs_a_gun_that_can_fire() {
        let (mut so, mut tiles) = world();
        assert!(modded(&so, Some(0x2A)) && retail(&so, &tiles));
        so[0x01] = 0;                               // no ammo
        assert!(!modded(&so, Some(0x2A)));
        so[0x01] = 0xFF;                            // jammed: retail keeps the lock (trap 1)
        assert!(!modded(&so, Some(0x2A)) && retail(&so, &tiles));
        so[0x01] = 5;
        so[0x02] = 9;                               // broken: retail keeps the lock
        assert!(!modded(&so, Some(0x2A)) && retail(&so, &tiles));
        so[0x02] = 10;
        assert!(modded(&so, Some(0x2A)));
        // Insert #14274 fault 2: a knife (0x0F) / combat knife (0x10) next to the target (also diagonal) locks in
        // the mod; retail never locks a knife (TileDistance 1 and the same tile).
        for ty in [0x0F, 0x10] {
            so[0x00] = ty;
            assert!(!modded(&so, Some(0x2A)), "knife, target 10 tiles away");
            for t in [1001i16, 1057, 1000] {
                so[0x2A * REC + 0x114..0x2A * REC + 0x116].copy_from_slice(&t.to_le_bytes());
                tiles[t as usize * 8 + 5] = 0x2A;
                so[0xD0..0xD2].copy_from_slice(&t.to_le_bytes());
                assert!(modded(&so, Some(0x2A)), "knife next to the target {t}");
                assert!(!retail(&so, &tiles), "retail knife lock {t}");
            }
            so[0x2A * REC + 0x114..0x2A * REC + 0x116].copy_from_slice(&1010i16.to_le_bytes());
            so[0xD0..0xD2].copy_from_slice(&1010i16.to_le_bytes());
        }
        so[0x00] = 0x11;                            // no gun: no lock in both (trap 2 stays)
        assert!(!modded(&so, Some(0x2A)) && !retail(&so, &tiles));
    }

    /// Insert #14271: the lock follows the soldier and needs the merc's own sight of him; retail reads the tile.
    #[test]
    fn the_lock_follows_the_soldier_in_sight() {
        let (mut so, mut tiles) = world();
        // (a) the target walks one tile away: retail ends, the mod keeps it.
        tiles[1010 * 8 + 5] = 0;
        tiles[1011 * 8 + 5] = 0x2A;
        so[0x2A * REC + 0x114..0x2A * REC + 0x116].copy_from_slice(&1011i16.to_le_bytes());
        assert!(!retail(&so, &tiles) && modded(&so, Some(0x2A)));
        // (b) own merc 1 on the old tile: retail locks on him, the mod has no lock on him.
        tiles[1010 * 8 + 5] = 1;
        assert!(modded(&so, Some(0x2A)), "the mod still follows enemy 0x2A");
        assert!(retail(&so, &tiles));
        so[0x112 + 0x2A] = 0;                       // out of the merc's sight
        assert!(!modded(&so, Some(0x2A)));
        so[0x112 + 0x2A] = 2;                       // seen before, not now
        assert!(!modded(&so, Some(0x2A)));
        so[0x112 + 0x2A] = 1;
        so[0x2A * REC + 0x183] = 0;                 // the target died
        assert!(!modded(&so, Some(0x2A)));
        so[0x2A * REC + 0x183] = 40;
        assert!(!modded(&so, None), "no shot yet");
    }

    /// Insert #15215: the team-wide "visible" count +0x9C plays no part any more (Insert #15167 used it): only the
    /// merc's own sight (`sees`) counts. The retail lock (mod off) does not look at sight.
    #[test]
    fn the_lock_ignores_the_team_visible_count() {
        let (mut so, tiles) = world();
        so[0x2A * REC + 0x9C] = 0;                  // no merc draws him, the own sight says yes
        assert!(modded(&so, Some(0x2A)));
        so[0x2A * REC + 0x9C] = 3;                  // friends see him, the own sight says no
        so[0x112 + 0x2A] = 0;
        assert!(!modded(&so, Some(0x2A)), "a friend's sight keeps the lock");
        assert!(retail(&so, &tiles), "mod off: 1.13b keeps its lock");
        so[0x112 + 0x2A] = 1;                       // back in his own view
        assert!(modded(&so, Some(0x2A)));
        assert!(!modded(&so, None), "back in view with no shot: no lock");
    }
}

#[cfg(test)]
mod nearest_merc_tests {
    use super::{nearest_merc, nearest_merc_mod, REC};
    /// Mercs 0..7 on tiles 56 * 10 + 10 + 2k (the same row, 2 columns apart); merc `me` in play with health `hp`.
    fn team(me: usize, hp: u8) -> Vec<u8> {
        let mut s = vec![0u8; 48 * REC];
        for k in 0..8 {
            let t = (570 + 2 * k as i16).to_le_bytes();
            s[k * REC + 0x114..k * REC + 0x116].copy_from_slice(&t);
            s[k * REC + 0x17A] = k as u8;
        }
        (s[me * REC + 0x183], s[me * REC + 0x182], s[me * REC + 0x138]) = (hp, 1, 1);
        s
    }
    #[test]
    fn the_nearest_other_merc_and_the_edx_quirk() {
        // Merc 3: mercs 2 and 4 are 2 tiles away; its own slot compares the previous distance (no change).
        assert_eq!(nearest_merc(&team(3, 50), 3, 0), 2);
        // Merc 0: its own slot (k = 0) compares the entry EDX first.
        assert_eq!(nearest_merc(&team(0, 50), 0, 99), 2);
        assert_eq!(nearest_merc(&team(0, 50), 0, 1), 1);
        // The own tests fail (health below 15): every k compares the entry EDX, at most 99.
        assert_eq!(nearest_merc(&team(3, 14), 3, 7), 7);
        assert_eq!(nearest_merc(&team(3, 14), 3, 500), 99);
    }

    /// Insert #14274 fault 1: retail counts the other mercs whatever their state (team() leaves them at hp 0, out of
    /// play); the mod counts only mercs that can act, never the own slot, and ignores the caller EDX.
    #[test]
    fn the_mod_counts_only_mercs_that_can_act() {
        let mut s = team(3, 50);
        assert_eq!(nearest_merc(&s, 3, 0), 2, "retail: the dead neighbours count");
        assert_eq!(nearest_merc_mod(&s, 3), 0x63, "mod: no merc can act, Speck is alone");
        (s[6 * REC + 0x183], s[6 * REC + 0x182], s[6 * REC + 0x138]) = (40, 1, 1);
        assert_eq!(nearest_merc_mod(&s, 3), 6, "mod: merc 6 (6 tiles) counts");
        s[6 * REC + 0x138] = 0;
        assert_eq!(nearest_merc_mod(&s, 3), 0x63, "mod: merc 6 out of play");
        (s[6 * REC + 0x138], s[6 * REC + 0x183]) = (1, 14);
        assert_eq!(nearest_merc_mod(&s, 3), 0x63, "mod: merc 6 below 15 health");
        s[6 * REC + 0x183] = 40;
        s[6 * REC + 0x182] = 0;
        assert_eq!(nearest_merc_mod(&s, 3), 0x63, "mod: merc 6 +0x182 = 0");
        // The own slot never counts, also not with a small caller EDX for slot 0.
        let s0 = team(0, 50);
        assert_eq!((nearest_merc(&s0, 0, 1), nearest_merc_mod(&s0, 0)), (1, 0x63));
        assert_eq!(nearest_merc_mod(&team(3, 14), 3), 0x63, "mod: Speck himself cannot act");
    }
}
const SLOTS: usize = 48;
const TILES: usize = 3136;
const SECTORS: usize = 80;
const ITEM_TYPES: usize = 136;
const NONE: u16 = 0xC41;
pub(crate) const NO_SLOT: u8 = 0x40;
const KIND_GUN: u8 = 0x92;
const KIND_THROW: u8 = 0x95;
const KIND_KNIFE: u8 = 0x96;

/// One attack option record (port_api.md "Option record").
#[derive(Clone, Copy)]
struct Opt {
    valid: bool,
    slot: u8,
    aim: u8,
    chance: u8,
    score: i32,
    tile: u16,
}

fn is_walk(code: u8) -> bool {
    matches!(code, 2 | 3 | 4 | 5 | 8 | 13)
}
fn is_attack(code: u8) -> bool {
    matches!(code, 11 | 12 | 14 | 16)
}

/// Tile number as a signed 16-bit host argument.
fn t16(t: u16) -> i32 {
    t as i16 as i32
}

/// Search / attack position mode by situation score (Combat step 7, Engaged step 7).
fn search_mode(s: i32) -> i32 {
    if s < 2 {
        1
    } else if s == 3 || s == 4 {
        2
    } else {
        0
    }
}

/// True during a per-frame draw (test only: the front-end's script line `framefree`, validate/replay_week.py).
static FRAME_DRAW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[no_mangle]
pub extern "C" fn ja1_frame_draw() -> i32 {
    FRAME_DRAW.load(std::sync::atomic::Ordering::Relaxed) as i32
}

struct Ai {
    w: *mut Ja1World,
    h: *const Ja1Host,
    s: usize,
}

impl Ai {
    fn new(w: *mut Ja1World, h: *const Ja1Host, slot: i32) -> Option<Ai> {
        // SPEC GAP: a null world, host or soldier buffer, or a slot outside 0..47, does nothing (the entry
        // points return 0, choose returns the fallback).
        if w.is_null() || h.is_null() || !(0..SLOTS as i32).contains(&slot) {
            return None;
        }
        if unsafe { (*w).soldiers.is_null() } {
            return None;
        }
        Some(Ai { w, h, s: slot as usize })
    }

    fn slot(&self) -> i32 {
        self.s as i32
    }

    /// Mod merc_perks (Insert #14316 slice 2, #17212): is the nervous trait of record `r` active (perks::alone_active on
    /// a copy of the 8 merc records)? Mod off: false, with no read.
    pub(super) fn perk_alone(&self, r: usize) -> bool {
        crate::perks::merc_perks_on() && r < 8 && self.rd8_of(r, 0x19C) == 4 && crate::perks::alone_turns(r) > 0
            && crate::perks::alone_active(&self.merc_records(), r, self.sector_safe())
    }

    /// Is the current sector safe (perks::alone_safe)?
    pub(super) fn sector_safe(&self) -> bool {
        let p = unsafe { (*self.w).sector_state };
        let row = [0, 1].map(|i| self.sector_byte(p, 9, i));
        crate::perks::alone_safe(&row, 0)
    }

    /// Mod merc_perks (Insert #14891): is record `r` a nervous merc at Rank II or III (Steady Alone / Steady Hands: no
    /// extra tiring)? Mod off: false.
    pub(super) fn perk_steady(&self, r: usize) -> bool {
        crate::perks::merc_perks_on() && r < 8
            && crate::perks::steady_alone(self.rd8_of(r, 0x179), self.rd8_of(r, 0x19C), self.rd8_of(r, 0x192))
    }

    /// A copy of the 8 merc records (the perks tests read them as one slice).
    pub(super) fn merc_records(&self) -> Vec<u8> {
        (0..8 * REC).map(|i| self.rd8_of(i / REC, i % REC)).collect()
    }

    /// Mod merc_perks (#76 Insert #14826): Lone Wolf's chance-to-hit change for record `me` (0 with no record read
    /// for anyone but Wolf and Lynx, and with the mod off).
    pub(super) fn lone_hit(&self, me: usize) -> i32 {
        if !crate::perks::lone_wolf(me, self.rd8_of(me, 0x179)) {
            return 0;
        }
        crate::perks::lone_wolf_hit(&self.merc_records(), me)
    }

    /// Mod merc_perks (Insert #17197 part 1): Sibling Rivalry, the most kills (+0x1D9) of the other living Roachburn
    /// kids on the team of the kid in merc record `me`; None = `me` is no kid, or no other kid.
    pub(super) fn rival_kills(&self, me: usize) -> Option<u8> {
        let p = if me < 8 { self.rd8_of(me, 0x179) } else { return None };
        if !crate::perks::is_kid(p) {
            return None;
        }
        (0..8)
            .filter(|&j| j != me && self.rd8_of(j, 0x182) != 0 && self.rd8_of(j, 0x183) as i8 > 0)
            .filter(|&j| self.rd8_of(j, 0x179) != p && crate::perks::is_kid(self.rd8_of(j, 0x179)))
            .map(|j| self.rd8_of(j, 0x1D9))
            .max()
    }

    /// Mod merc_perks (Insert #17197 part 1): Sibling Rivalry, more to hit for a kid behind the leader in kills.
    pub(super) fn sibling_hit(&self, me: usize) -> i32 {
        match self.rival_kills(me) {
            None => 0,
            t => crate::perks::sibling_hit(self.rd8_of(me, 0x1D9), t),
        }
    }

    /// Mod merc_perks (Insert #17197 part 2): the rank of Roach Motel for this team, 0 = not active.
    pub(super) fn motel(&self) -> u8 {
        crate::perks::motel_rank(|k, o| self.rd8_of(k, o))
    }

    /// Mod merc_perks (Insert #17197 part 2): the chance to hit of a kid in merc record `me` from the family traits:
    /// Sibling Rivalry + Roach Motel (another living kid in the sector fired this turn), at most KIDS_HIT_CAP, and outside
    /// that limit the grief for a dead kid (part 3; Leon has it too).
    pub(super) fn kid_hit(&self, me: usize) -> i32 {
        let p = if me < 8 { self.rd8_of(me, 0x179) } else { return 0 };
        let grief = crate::perks::grief_hit(p, unsafe { (*self.w).day });
        if !crate::perks::is_kid(p) {
            return grief + self.papa_roach(me).0; // part 4: Leon
        }
        let fired = (0..8).any(|j| {
            let q = self.rd8_of(j, 0x179);
            j != me && q != p && self.rd8_of(j, f::IN_CUR_SECTOR) != 0 && self.rd8_of(j, f::IN_PLAY) != 0
                && self.rd8_of(j, 0x183) as i8 > 0 && crate::perks::kid_has_fired(q)
        });
        (self.sibling_hit(me) + crate::perks::motel_hit(p, self.motel(), fired)).min(crate::perks::KIDS_HIT_CAP) + grief
    }

    /// Mod merc_perks (Insert #17197 part 4): Leon's Papa Roach for record `me`: (chance to hit, extra max AP) by the
    /// living kids in his sector. Another merc or the mod off: (0, 0).
    pub(super) fn papa_roach(&self, me: usize) -> (i32, i32) {
        if !crate::perks::merc_perks_on() || me >= 8 || self.rd8_of(me, 0x179) != crate::perks::LEON {
            return (0, 0);
        }
        crate::perks::papa_roach((0..8).filter(|&j| crate::perks::is_kid(self.rd8_of(j, 0x179))
            && self.rd8_of(j, f::IN_CUR_SECTOR) != 0 && self.rd8_of(j, f::IN_PLAY) != 0 && self.rd8_of(j, 0x183) as i8 > 0).count())
    }

    /// Mod merc_perks (Insert #17197 part 3): the merc in team slot `k` dies (before his record says so).
    pub(super) fn kid_dies(&self, k: usize) {
        crate::perks::kid_dies(self.rd8_of(k, 0x179), unsafe { (*self.w).day }, |j, o| self.rd8_of(j, o));
    }

    /// Mod merc_perks (#76 Insert #14868): is record `k` a native guide (personality 7, profile 60..63)? Mod off:
    /// false, with no read. SPEC GAP: the path search (Find path) keeps the retail step prices; only the AP paid and
    /// the path price (Path AP, the cursor's number) use the guide's cut.
    pub(super) fn native_guide_of(&self, k: usize) -> bool {
        crate::perks::merc_perks_on() && crate::perks::native_guide(self.rd8_of(k, 0x19C), self.rd8_of(k, 0x179))
    }

    /// Mod merc_perks (#76 Insert #14826): does this record (Wolf or Lynx, alone) walk quieter?
    pub(super) fn lone_quiet(&self) -> bool {
        crate::perks::lone_wolf(self.s, self.rd8(0x179)) && crate::perks::lone_wolf_quiet(&self.merc_records(), self.s)
    }

    /// Mod merc_perks (Insert #14657): is any merc record nervous (+0x19C = 4)? Mod off: false, with no read.
    pub(super) fn any_nervous(&self) -> bool {
        crate::perks::merc_perks_on() && (0..8).any(|r| self.rd8_of(r, 0x19C) == 4)
    }

    // ---- soldier record access (raw pointer, little-endian) ----
    fn rd8_of(&self, slot: usize, off: usize) -> u8 {
        // SPEC GAP: a read outside the 48 records (bad slot from a host record, offset past 0x1FF) gives 0.
        if slot >= SLOTS || off >= REC {
            return 0;
        }
        unsafe {
            let p = (*self.w).soldiers;
            if p.is_null() { 0 } else { p.add(slot * REC + off).read() }
        }
    }
    fn rd8(&self, off: usize) -> u8 {
        self.rd8_of(self.s, off)
    }
    /// Signed byte, widened.
    fn s8(&self, off: usize) -> i32 {
        self.rd8(off) as i8 as i32
    }
    fn rd16(&self, off: usize) -> u16 {
        self.rd8(off) as u16 | (self.rd8(off + 1) as u16) << 8
    }
    fn wr8(&self, off: usize, v: u8) {
        if off >= REC {
            return;
        }
        unsafe {
            let p = (*self.w).soldiers;
            if !p.is_null() {
                p.add(self.s * REC + off).write(v);
            }
        }
    }
    fn wr16(&self, off: usize, v: u16) {
        self.wr8(off, v as u8);
        self.wr8(off + 1, (v >> 8) as u8);
    }

    // ---- world access: copies of scalar fields, no reference kept ----
    fn w_turn_based(&self) -> i32 { unsafe { (*self.w).turn_based } }
    fn w_busy(&self) -> i32 { unsafe { (*self.w).busy } }
    fn w_active_slot(&self) -> u8 { unsafe { (*self.w).active_slot } }
    fn w_combat(&self) -> bool { unsafe { (*self.w).combat != 0 } }
    fn w_alarm(&self) -> bool { unsafe { (*self.w).alarm != 0 } }
    fn w_difficulty(&self) -> u8 { unsafe { (*self.w).difficulty } }
    fn w_cur_sector(&self) -> u8 { unsafe { (*self.w).cur_sector } }
    fn w_mission_step(&self) -> i32 { unsafe { (*self.w).mission_step as i32 } }
    fn w_mission_slot(&self) -> u8 { unsafe { (*self.w).mission_slot } }
    fn w_mission_target(&self) -> u16 { unsafe { (*self.w).mission_target } }
    fn w_mission_spot(&self) -> u16 { unsafe { (*self.w).mission_spot } }

    fn tile_byte(&self, tile: u16, i: usize) -> u8 {
        // SPEC GAP: a tile outside 0..3135 reads as all-zero bytes.
        unsafe {
            let p = (*self.w).tiles;
            if p.is_null() || tile as usize >= TILES {
                return 0;
            }
            p.add(tile as usize * 8 + i).read()
        }
    }
    /// Occupant of a tile: byte 5 & 0x7F, 0x30 and up = none (0x40).
    fn occupant(&self, tile: u16) -> u8 {
        let o = self.tile_byte(tile, 5) & 0x7F;
        if o >= 0x30 { NO_SLOT } else { o }
    }
    pub(super) fn item_kind(&self, item: u8) -> u8 {
        // SPEC GAP: a null item table or an item number of 136 and up has kind 0.
        unsafe {
            let p = (*self.w).item_types;
            if p.is_null() || item as usize >= crate::perks::item_type_count() {
                return 0;
            }
            p.add(item as usize * 12 + 2).read()
        }
    }
    fn anim_col(&self, code: u16, col: usize) -> u8 {
        // SPEC GAP: an animation word of 256 and up (past the 256-row table) or a null table reads as 0.
        unsafe {
            let p = (*self.w).anim_table;
            if p.is_null() || code as usize >= 256 {
                return 0;
            }
            p.add(code as usize * 8 + col).read()
        }
    }
    fn sector_byte(&self, p: *mut u8, size: usize, i: usize) -> u8 {
        // SPEC GAP: a current sector of 80 and up (or a null table) reads as 0.
        let s = self.w_cur_sector() as usize;
        if p.is_null() || s >= SECTORS {
            return 0;
        }
        unsafe { p.add(s * size + i).read() }
    }
    fn enemies_left(&self) -> u8 {
        self.sector_byte(unsafe { (*self.w).sector_state }, 9, 1)
    }
    fn mission_done(&self) -> bool {
        self.sector_byte(unsafe { (*self.w).mission_done }, 1, 0) != 0
    }

    // ---- derived soldier values ----
    fn item(&self, entry: usize) -> u8 {
        self.rd8(f::ITEMS + entry * 12)
    }
    /// Current animation: the word at 0x1E8 + 2 × animIdx.
    fn anim(&self) -> u16 {
        self.rd16(f::ANIM + 2 * self.rd8(f::ANIM_IDX) as usize)
    }
    fn own_tile(&self) -> u16 {
        self.rd16(f::TILE)
    }
    fn ap(&self) -> i32 {
        self.s8(f::AP_LEFT)
    }
    fn energy(&self) -> i32 {
        self.s8(f::ENERGY)
    }
    fn facing(&self) -> i32 {
        self.s8(f::FACING)
    }
    fn orders(&self) -> u8 {
        self.rd8(f::ORDERS)
    }
    fn attitude(&self) -> u8 {
        self.rd8(f::ATTITUDE)
    }
    fn calm_bonus(&self) -> i32 {
        self.rd8(f::CALM_BONUS) as i32
    }
    fn tired(&self) -> i32 {
        (self.s8(f::HP_MAX) - self.s8(f::HP)) + (100 - self.energy())
    }
    fn in_water(&self) -> bool {
        self.rd8(f::GROUND_UNDER) >= 0x6C && !matches!(self.rd8(f::OBJECT_UNDER), 0x1C | 0x1F)
    }
    /// Gas on the own tile and no gas mask. Fan fix F43 (#70 row 93; 1.15m CalmAction 0x6DB37 / EngagedAction
    /// 0x6EBB1 -> tails 0x8AD93 / 0x8AD80): the mask needs condition >= 10 (signed byte).
    fn in_gas(&self) -> bool {
        self.tile_byte(self.own_tile(), 5) & 0x80 != 0
            && (self.item(3) != 0x28 || (crate::fanfix::on(43) && (self.rd8(f::ITEMS + 3 * 12 + 2) as i8) < 10))
    }
    fn set_target(&self, t: u16) {
        self.wr16(f::AI_TARGET, t);
    }
    /// "Nothing": aiTarget = no tile, return 0.
    fn nothing(&self) -> i32 {
        self.set_target(NONE);
        0
    }
    /// "Walk to T with code C": set target T; Some(C) (and b1A8 = 0) when T is a tile.
    fn walk(&self, t: u16, code: i32) -> Option<i32> {
        self.set_target(t);
        if t == NONE {
            return None;
        }
        self.wr8(f::B1A8, 0);
        Some(code)
    }

    // ---- host ----
    /// A draw of TacticalLoop's per-frame draws: as `random`, with the mark for the front-end's test line `framefree`.
    fn frame_random(&self, n: i32) -> i32 {
        FRAME_DRAW.store(true, std::sync::atomic::Ordering::Relaxed);
        let r = self.random(n);
        FRAME_DRAW.store(false, std::sync::atomic::Ordering::Relaxed);
        r
    }

    fn random(&self, n: i32) -> i32 {
        unsafe {
            let h = &*self.h;
            match h.random {
                Some(r) => r(h.ctx, n),
                None => 0,
            }
        }
    }
    /// "Roll c": c cut to a signed 16-bit value, then random(100) < c.
    fn roll(&self, c: i32) -> bool {
        self.random(100) < c as i16 as i32
    }
    /// The one dispatch point for every op ("Library ops", port_api.md): a library op runs the library's own
    /// procedure unless its bit is set in host_ops; every other op (and a claimed one) is a host call.
    fn dispatch(&self, opc: i32, args: &[i32], out: Option<&mut [u8]>) -> u32 {
        // Library membership: LIBRARY bits for ops below 63, plus ops 83 anim_end, 84 anim_step, 97 anim_next, 98 walk_blocked,
        // 106 consume_trigger, 109 take_ground_item, 111 enemy_step, 117 step_noise, 119 ai_think, 122 throw_follow,
        // 131 itq_pop, 132 turn_hand_over, 133 round_end, 140 move_order, 141 start_turn, 134 new_turn, 114 next_turn and
        // 113 merc_interrupt, 81 launch, 136 projectile_step, 110 take_damage, 175 bullet_damage, 180 hit_location, 173 shot_alert,
        // 182 interrupt_check, 128 ask_merc_interrupt and 116 ask_interrupt (combat.md Interrupt contests), 78 kill, 82 merc_dies, 79 start_attack, 80 attack_go, 68 gun_jam, 123 turn_banner,
        // 120 low_ap_stop (select.md Select merc), 70 door_fx, 104 close_door, 107 break_object, 179 door_lookup
        // (combat.md Doors), 190 reloaded and 102 reload_check (combat.md Reload), 127 make_noise, 211 hears and
        // 212 noise_int (ai.md Noise), 214 leave_sector (soldier_update.md Leaving the sector), 217 end_of_day
        // (soldier_update.md End of day), 310 enemy_pick and 311 enemy_move (strategic.md Enemy moves), 336 explode_art (combat.md Craters), 77
        // melee_hit (shooting.md batch 6), 76 revive_roll (combat.md Getting up after a collapse), 177 story_hit (StoryHit? 0x61D28) (all on host_ops
        // bit 63).
        let lib = (0..63).contains(&opc) && op::LIBRARY & (1u64 << opc) != 0
            || matches!(
                opc,
                op::ANIM_END
                    | op::ANIM_STEP
                    | op::ANIM_NEXT
                    | op::WALK_BLOCKED
                    | op::CONSUME_TRIGGER
                    | op::TAKE_GROUND_ITEM
                    | op::ENEMY_STEP
                    | op::STEP_NOISE
                    | op::THROW_FOLLOW
                    | op::AI_THINK
                    | op::ACTIVE_FRAME
                    | op::SOLDIER_FRAME
                    | op::ITQ_POP
                    | op::TURN_HAND_OVER
                    | op::ROUND_END
                    | op::MOVE_ORDER
                    | op::START_TURN
                    | op::TURN_REST
                    | op::AID_TICK
                    | op::GAS_TICK
                    | op::EXPLODE
                    | op::SECTOR_TICK
                    | op::EXPLODE_ART
                    | op::FIRST_AID
                    | op::SECTOR_WON
                    | op::KEPT_TURN_START
                    | op::NEW_TURN
                    | op::NEXT_TURN
                    | op::MERC_INTERRUPT
                    | op::KNOCKDOWN_ANIM
                    | op::LAUNCH
                    | op::PROJECTILE_STEP
                    | op::TAKE_DAMAGE
                    | op::BULLET_DAMAGE
                    | op::HIT_LOCATION
                    | op::SHOT_ALERT
                    | op::INTERRUPT_CHECK
                    | op::ASK_MERC_INTERRUPT
                    | op::ASK_INTERRUPT
                    | op::MELEE_HIT
                    | op::REVIVE_ROLL
                    | op::KILL
                    | op::MERC_DIES
                    | op::START_ATTACK
                    | op::ATTACK_GO
                    | op::GUN_JAM
                    | op::TURN_BANNER
                    | op::LOW_AP_STOP
                    | op::DOOR_FX
                    | op::CLOSE_DOOR
                    | op::BREAK_OBJECT
                    | op::DOOR_LOOKUP
                    | op::RELOADED
                    | op::RELOAD_CHECK
                    | op::MAKE_NOISE
                    | op::HEARS
                    | op::NOISE_INT
                    | op::LEAVE_SECTOR
                    | op::END_OF_DAY
                    | op::GUARDS_ARRIVE
                    | op::SIGHT_CHECK
                    | op::ENEMY_TURNED
                    | op::GUARD_TURNED
                    | op::CLEAR_ROOMS
                    | op::ENEMY_PICK
                    | op::ENEMY_MOVE
                    | op::GUARD_ENTER
                    | op::ENEMY_WALK_IN
                    | op::RESOLVE_BATTLE
                    | op::SECTOR_GAINED
                    | op::USE_COST
                    | op::EFFECT
                    | op::STAGE_EFFECTS
                    | op::STAGE_FIVE
                    | op::TRIGGER_ITEM
                    | op::USE_ON_TILE
                    | op::BURY_MINE
                    | op::PICKUP_HERE
                    | op::LAND_ITEM
                    | op::USE_SPECIAL
                    | op::QUOTE
                    | op::MINE_FLAG
                    | op::PICK_UP
                    | op::MINE_SPOTTED
                    | op::DISARM
                    | op::GROUND_ITEM_RESET
                    | op::TIMED_EFFECT
                    | op::CALL_ENEMIES
                    | op::TAKE_PATCH
                    | op::TOGGLE_DOORS
                    | op::STORY_HIT
                    | op::EFFECT_PASS
                    | op::EFFECT_HIT
            );
        // host_ops bit 63 stands for op 63 and every higher op (port_api.md).
        let hbit = if opc < 0 { 0 } else { 1u64 << opc.min(63) };
        let host_ops = unsafe { (*self.h).host_ops };
        if lib && host_ops & hbit == 0 && opc == op::STORY_HIT {
            // StoryHit? 0x61D28 takes no slot (storyfind.rs story_hit).
            storyfind::story_hit_op(self.w, self.h);
            return 0;
        }
        if lib && host_ops & hbit == 0 && opc == op::SECTOR_WON {
            // SectorVictory? 0x3A0B0 takes no slot.
            update::sector_won(self.w, self.h);
            return 0;
        }
        if lib && host_ops & hbit == 0 && opc == op::SECTOR_VALUE {
            // sector_value takes (byte sector, int flag), not a slot.
            let n = args.first().copied().unwrap_or(0) as u8;
            let fl = args.get(1).copied().unwrap_or(0) as u8;
            return self.sector_value(n, fl) as u32;
        }
        if lib && host_ops & hbit == 0 && opc == op::RESOLVE_BATTLE {
            // strategic.md Sector battles: op 218 (byte sector, byte f), no slot.
            let s = args.first().copied().unwrap_or(0) as u8;
            let f = args.get(1).copied().unwrap_or(0) as u8;
            battle::resolve_battle_op(self.w, self.h, s, f);
            return 0;
        }
        if lib && host_ops & hbit == 0 && opc == op::SECTOR_GAINED {
            // strategic.md Sector battles: op 201 sector_gained (s8 sector), no slot.
            battle::sector_gained_op(self.w, self.h, args.first().copied().unwrap_or(0) as u8);
            return 0;
        }
        if lib && host_ops & hbit == 0 && opc == op::ENEMY_PICK {
            // enemy_pick takes no slot (strategic.md Enemy moves).
            return enemy::enemy_pick(self.w, self.h) as u32;
        }
        if lib && host_ops & hbit == 0 && opc == op::ENEMY_MOVE {
            // enemy_move takes a byte sector, not a slot (strategic.md Enemy moves).
            let n = args.first().copied().unwrap_or(0) as u8;
            return enemy::enemy_move(self.w, self.h, n) as u32;
        }
        if lib && host_ops & hbit == 0 && opc == op::GUARD_ENTER {
            // guard_enter takes the edge, not a slot (strategic.md Walk-ins).
            return crate::sector::guard_enter(self.w, self.h, args.first().copied().unwrap_or(0)) as u32;
        }
        if lib && host_ops & hbit == 0 && opc == op::ENEMY_WALK_IN {
            // enemy_walk_in takes (slot, edge) (strategic.md Walk-ins).
            let a = |i: usize| args.get(i).copied().unwrap_or(0);
            return crate::sector::enemy_walk_in(self.w, self.h, a(0), a(1)) as u32;
        }
        if lib && host_ops & hbit == 0 && opc == op::CONNECTED_HOME {
            // connected_home takes a byte sector, not a slot (soldier_update.md Joined to home).
            let n = args.first().copied().unwrap_or(0);
            return home::connected_home(self.w, n) as u32;
        }
        if lib && host_ops & hbit == 0 && opc == op::MISSION_CANCEL {
            // mission_cancel takes no slot (MissionCancel 0x72670, sector.rs).
            crate::sector::ja1_mission_cancel(self.w, self.h);
            return 0;
        }
        if lib && host_ops & hbit == 0 && opc == op::RADIO_RESULT {
            // radio_result takes no slot (sector_start.md batch 10).
            return crate::sector::ja1_radio_result(self.w, self.h) as u32;
        }
        if lib && host_ops & hbit == 0 && opc == op::QUEST_CHECK {
            // quest_check takes an int quest, not a slot (sector_start.md batch 11).
            let q = args.first().copied().unwrap_or(0);
            return crate::sector::ja1_quest_check(self.w, self.h, q) as u32;
        }
        if lib && host_ops & hbit == 0 && opc == op::TAKE_GROUND_ITEM {
            // take_ground_item takes (int tile, int keep), not a slot (sector_start.md batch 4).
            let t = args.first().copied().unwrap_or(0);
            let keep = args.get(1).copied().unwrap_or(0);
            crate::sector::ja1_take_ground_item(self.w, self.h, t, keep);
            return 0;
        }
        if lib && host_ops & hbit == 0 && opc == op::DIRECTION {
            // direction takes four ints (pixel points), no slot (soldier_update.md Direction).
            let g = |k: usize| args.get(k).copied().unwrap_or(0);
            return update::direction(g(0), g(1), g(2), g(3)) as u32;
        }
        if lib && host_ops & hbit == 0 && opc == op::HIT_TEST {
            // hit_test takes no slot (shooting.md batch 5); the out record gives the starting skip / chance.
            let mut none = [0u8; 0];
            return self.hit_test_op(args, out.unwrap_or(&mut none)) as u32;
        }
        if lib && host_ops & hbit == 0 && opc == op::TILE_DIST {
            // tile_dist takes two tiles, no slot (soldier_update.md Tile distance).
            let g = |k: usize| args.get(k).copied().unwrap_or(0);
            return update::tile_dist(g(0), g(1)) as u32;
        }
        if lib && host_ops & hbit == 0 && opc == op::TURN_BANNER {
            // turns.md: op 123 turn_banner (Turn start) takes no arguments.
            turns::turn_start(self.w, self.h);
            return 0;
        }
        if lib && host_ops & hbit == 0 && matches!(opc, op::ITQ_POP | op::TURN_HAND_OVER | op::ROUND_END) {
            // turns.md: ops 131, 132, 133 take no arguments.
            return match opc {
                op::ITQ_POP => turns::itq_pop(self.w, self.h) as u32,
                op::TURN_HAND_OVER => {
                    turns::mercs_turn(self.w, self.h);
                    0
                }
                _ => {
                    turns::enemies_turn(self.w, self.h);
                    0
                }
            };
        }
        if lib && host_ops & hbit == 0 && opc == op::SECTOR_TICK {
            // turns.md Sector tick: op 160 (none).
            blast::sector_tick(self.w, self.h);
            return 0;
        }
        if lib && host_ops & hbit == 0 && opc == op::EFFECT_PASS {
            blast::effect_pass(self.w, self.h, args.first().copied().unwrap_or(0x13));
            return 0;
        }
        if lib && host_ops & hbit == 0 && opc == op::EFFECT_HIT {
            let g = |k: usize| args.get(k).copied().unwrap_or(0);
            blast::effect_hit_op(self.w, self.h, g(0), g(1), g(2) as u8 as i8);
            return 0;
        }
        if lib && host_ops & hbit == 0 && opc == op::EXPLODE {
            // combat.md Explosion, exact steps: op 90 explode (byte thrower, tile, int kind, int hit); the thrower
            // may be 0x40 and up (no soldier), so it does not take the slot path.
            let g = |k: usize| args.get(k).copied().unwrap_or(0);
            blast::explode(self.w, self.h, g(0) as u8, g(1), g(2), g(3));
            return 0;
        }
        if lib && host_ops & hbit == 0 && matches!(opc, op::EFFECT | op::STAGE_EFFECTS | op::STAGE_FIVE) {
            // turns.md: op 91 effect (tile, byte kind, byte timer, int power, byte owner, byte flag) -> 1 when a free
            // entry took it; op 169 stage_effects and op 170 stage_five (none). No slot path.
            return match opc {
                op::EFFECT => turns::effect_start(self.w, self.h, args),
                op::STAGE_EFFECTS => {
                    turns::stage_effects(self.w, self.h);
                    0
                }
                _ => {
                    turns::stage_five(self.w, self.h);
                    0
                }
            };
        }
        if lib && host_ops & hbit == 0 && opc == op::USE_ON_TILE {
            // combat.md Using the hand item on a tile, exact steps: op 74 (slot, tile, byte flag).
            let g = |k: usize| args.get(k).copied().unwrap_or(0);
            usetile::use_on_tile(self.w, self.h, g(0), g(1), g(2) as u8);
            return 0;
        }
        if lib && host_ops & hbit == 0 && opc == op::BURY_MINE {
            // combat.md Burying a mine, exact steps: op 75 (slot, tile).
            let g = |k: usize| args.get(k).copied().unwrap_or(0);
            usetile::bury_mine(self.w, self.h, g(0), g(1));
            return 0;
        }
        if lib && host_ops & hbit == 0 && opc == op::MINE_FLAG {
            // combat.md A detected mine gets a blue flag, exact steps: op 118 (slot, tile).
            let g = |k: usize| args.get(k).copied().unwrap_or(0);
            usetile::mine_flag(self.w, self.h, g(0), g(1) as i16 as i32);
            return 0;
        }
        if lib && host_ops & hbit == 0 && opc == op::QUOTE {
            // combat.md The listening device at a door, exact steps: op 67 (slot, tile).
            let g = |k: usize| args.get(k).copied().unwrap_or(0);
            usetile::walter(self.w, self.h, g(0), g(1) as i16 as i32);
            return 0;
        }
        if lib && host_ops & hbit == 0 && opc == op::USE_SPECIAL {
            // combat.md Using the lock kit on the mission safe, exact steps: op 69 (slot).
            usetile::use_special(self.w, self.h, args.first().copied().unwrap_or(0));
            return 0;
        }
        if lib && host_ops & hbit == 0 && opc == op::LAND_ITEM {
            // combat.md A thrown item lands, exact steps: op 176 (slot, tile, byte item, int condition, int x, int y).
            let g = |k: usize| args.get(k).copied().unwrap_or(0);
            return usetile::land_item(self.w, self.h, g(0), g(1), g(2) as u8, g(3), g(4), g(5)) as u32;
        }
        if lib && host_ops & hbit == 0 && opc == op::PICKUP_HERE {
            // combat.md Picking up at the own tile, exact steps: op 73 (slot).
            usetile::pickup_here(self.w, self.h, args.first().copied().unwrap_or(0));
            return 0;
        }
        if lib && host_ops & hbit == 0 && matches!(opc, op::MINE_SPOTTED | op::DISARM | op::GROUND_ITEM_RESET) {
            // combat.md Mine spotted (slot, tile, byte g) -> byte; Disarming an explosive (slot, tile, byte g, byte
            // armed, byte menu) -> int; sector_start.md Item reset on ground entry g (byte g).
            let g = |k: usize| args.get(k).copied().unwrap_or(0);
            return match opc {
                op::MINE_SPOTTED => usetile::mine_spotted(self.w, self.h, g(0), g(1), g(2) as u8) as u32,
                op::DISARM => usetile::disarm(self.w, self.h, g(0), g(1), g(2) as u8, g(3) as u8, g(4) as u8) as u32,
                _ => {
                    usetile::ground_item_reset(self.w, self.h, g(0) as u8);
                    0
                }
            };
        }
        if lib && host_ops & hbit == 0 && opc == op::PICK_UP {
            // combat.md Picking up a ground item, exact steps: op 343 (slot, tile, byte cursor).
            let g = |k: usize| args.get(k).copied().unwrap_or(0);
            usetile::pick_up(self.w, self.h, g(0), g(1), g(2) as u8);
            return 0;
        }
        if lib && host_ops & hbit == 0 && opc == op::TRIGGER_ITEM {
            // combat.md Springing a ground item, exact steps: op 108 (slot, tile, byte g, byte armed) -> int.
            let g = |k: usize| args.get(k).copied().unwrap_or(0);
            return blast::trigger_item(self.w, self.h, g(0), g(1), g(2) as u8, g(3) as u8) as u32;
        }
        if lib && host_ops & hbit == 0 && matches!(opc, op::MISSION_BLAST | op::TIMED_EFFECT) {
            // combat.md Mission blast: op 32 (int power); sector_start.md Ground blast: op 150 (byte type, int flag,
            // int power, byte thrower, int last). No slot path.
            let g = |k: usize| args.get(k).copied().unwrap_or(0);
            if opc == op::MISSION_BLAST {
                blast::mission_blast(self.w, self.h, g(0));
            } else {
                crate::sector::ja1_ground_blast(self.w, self.h, g(0), g(1), g(2), g(3), g(4));
            }
            return 0;
        }
        if lib && host_ops & hbit == 0 && matches!(opc, op::CALL_ENEMIES | op::TAKE_PATCH | op::TOGGLE_DOORS) {
            // combat.md Enemy call (tile, int kind), Taking a patch (tile, byte type), Toggling doors by value (byte
            // mode, byte value). No slot path.
            let g = |k: usize| args.get(k).copied().unwrap_or(0);
            match opc {
                op::CALL_ENEMIES => blast::call_enemies(self.w, g(0)),
                op::TAKE_PATCH => crate::sector::ja1_take_ground_patch(self.w, self.h, g(0), g(1) as u8 as i32),
                _ => doors::toggle_doors(self.w, self.h, g(0) as u8, g(1) as u8),
            }
            return 0;
        }
        if lib && host_ops & hbit == 0 && opc == op::EXPLODE_ART {
            // combat.md Craters and blast leftovers: op 336 explode_art (tile, int big).
            let g = |k: usize| args.get(k).copied().unwrap_or(0);
            explode::explode_dat(self.w, self.h, g(0), g(1));
            return 0;
        }
        if lib && host_ops & hbit == 0 && opc == op::GAS_TICK {
            // combat.md Blast, exact steps: op 161 gas_tick (none).
            blast::gas_tick(self.w, self.h);
            return 0;
        }
        if lib && host_ops & hbit == 0 && opc == op::KEPT_TURN_START {
            turns::kept_turn_start(self.w, self.h);
            return 0;
        }
        if lib && host_ops & hbit == 0 && matches!(opc, op::NEW_TURN | op::NEXT_TURN | op::MERC_INTERRUPT) {
            // turns.md: op 134 new_turn (int focus), op 114 next_turn (int mode), op 113 merc_interrupt (none).
            let a0 = args.first().copied().unwrap_or(0);
            return match opc {
                op::NEW_TURN => turns::new_turn(self.w, self.h, a0) as u32,
                op::NEXT_TURN => {
                    turns::next_turn(self.w, self.h, a0);
                    0
                }
                _ => {
                    turns::interrupt_turn(self.w, self.h);
                    0
                }
            };
        }
        if lib && host_ops & hbit == 0 && matches!(opc, op::DOOR_LOOKUP | op::BREAK_OBJECT | op::CLOSE_DOOR) {
            // combat.md Doors: op 179 door_lookup (tile), 107 break_object and 104 close_door (tile, byte object,
            // int sound) take no slot.
            let g = |k: usize| args.get(k).copied().unwrap_or(0);
            return match opc {
                op::DOOR_LOOKUP => doors::door_lookup(self.w, g(0)) as u32,
                op::BREAK_OBJECT => {
                    doors::break_object(self.w, self.h, g(0), g(1) as u8, g(2));
                    0
                }
                _ => {
                    doors::close_door(self.w, self.h, g(0), g(1) as u8, g(2));
                    0
                }
            };
        }
        if lib && host_ops & hbit == 0 && opc == op::MAKE_NOISE {
            // ai.md Make noise: op 127 (byte src, tile, byte class, int loudness, byte kind); src may be 0x40 and up
            // (no soldier), so it does not take the slot path.
            let g = |k: usize| args.get(k).copied().unwrap_or(0);
            noise::make_noise(self.w, self.h, g(0) as u8, g(1), g(2) as u8, g(3), g(4) as u8);
            return 0;
        }
        if lib && host_ops & hbit == 0 && opc == op::LEAVE_SECTOR {
            // soldier_update.md Leaving the sector: op 214 (int flag), no slot.
            leave::leave_sector(self.w, self.h, args.first().copied().unwrap_or(0));
            return 0;
        }
        if lib && host_ops & hbit == 0 && opc == op::END_OF_DAY {
            // soldier_update.md End of day: op 217, no arguments.
            leave::end_of_day(self.w, self.h);
            return 0;
        }
        if lib && host_ops & hbit == 0 && opc == op::GUARDS_ARRIVE {
            // turns.md The day clock: op 159 (int minutes), no slot.
            return clock::day_clock(self.w, self.h, args.first().copied().unwrap_or(0)) as u32;
        }
        if lib && host_ops & hbit == 0 && opc == op::CLEAR_ROOMS {
            // ai.md Sightings as steps: op 327 clear_rooms takes no arguments.
            sightings::clear_rooms(self.w);
            return 0;
        }
        if lib && host_ops & hbit == 0 && opc == op::CONSUME_TRIGGER {
            // consume_trigger takes an int index, not a slot (soldier_update.md Consume trigger).
            let i = args.first().copied().unwrap_or(0);
            update::consume_trigger(self.w, i);
            return 0;
        }
        if lib && host_ops & hbit == 0 {
            // SPEC GAP: a library op whose slot argument is not 0..47 goes to the host (never happens from
            // the library's own calls, which always pass the soldier's slot).
            if let Some(&slot) = args.first() {
                if let Some(sub) = Ai::new(self.w, self.h, slot) {
                    let mut none = [0u8; 0];
                    return sub.lib_op(opc, args, out.unwrap_or(&mut none));
                }
            }
        }
        unsafe {
            let h = &*self.h;
            match h.call {
                Some(c) => match out {
                    Some(o) => c(h.ctx, opc, args.as_ptr(), args.len() as i32, o.as_mut_ptr(), o.len() as i32),
                    None => c(h.ctx, opc, args.as_ptr(), args.len() as i32, std::ptr::null_mut(), 0),
                },
                None => 0,
            }
        }
    }
    /// cdiv(n, d) with the "Division by zero" rule (port_api.md): d = 0 makes host call 47 div_zero (no args),
    /// then the quotient is 0.
    fn cdiv(&self, n: i32, d: i32) -> i32 {
        if d == 0 {
            self.call(op::DIV_ZERO, &[]);
            0
        } else {
            n.wrapping_div(d)
        }
    }
    fn call_out(&self, op: i32, args: &[i32], out: &mut [u8]) -> u32 {
        self.dispatch(op, args, Some(out))
    }
    fn call(&self, op: i32, args: &[i32]) -> u32 {
        self.dispatch(op, args, None)
    }
    /// A host call whose result is a tile (low 16 bits).
    fn tile_call(&self, op: i32, args: &[i32]) -> u16 {
        self.call(op, args) as u16
    }
    fn option(&self, op: i32) -> Opt {
        // Empty option: not valid, slot 0x40, tile none.
        let mut o = [0u8; 10];
        o[1] = NO_SLOT;
        o[8..10].copy_from_slice(&NONE.to_le_bytes());
        self.call_out(op, &[self.slot()], &mut o);
        Opt {
            valid: o[0] != 0,
            slot: o[1],
            aim: o[2],
            chance: o[3],
            score: i32::from_le_bytes([o[4], o[5], o[6], o[7]]),
            tile: u16::from_le_bytes([o[8], o[9]]),
        }
    }
    fn swap_hands(&self) {
        self.call(op::SWAP_HAND, &[self.slot(), 0, 6]);
    }
    /// Host direction between the pixel points of two tiles: x = (t % 56) × 16 + 5, y = (t / 56) × 14 + 5 on the
    /// signed 16-bit tile (truncating / and %).
    fn direction_to(&self, to: u16) -> i32 {
        let (a, b) = (t16(self.own_tile()), t16(to));
        let args = [(a % 56) * 16 + 5, (a / 56) * 14 + 5, (b % 56) * 16 + 5, (b / 56) * 14 + 5];
        (self.call(op::DIRECTION, &args) & 0xFF) as i32
    }
    fn tile_dist(&self, a: u16, b: u16) -> i32 {
        self.call(op::TILE_DIST, &[t16(a), t16(b)]) as i32
    }
    fn move_ap(&self) -> i32 {
        self.call(op::MOVE_AP, &[self.slot()]) as i32
    }
    fn news(&self) -> i32 {
        (self.call(op::NEWS_VALUE, &[self.slot()]) & 0xFF) as i32
    }
    fn opp_strength(&self) -> i32 {
        (self.call(op::OPP_STRENGTH, &[self.slot()]) & 0xFF) as i32
    }
    fn attack_ready(&self, tile: u16) -> i32 {
        self.call(op::ATTACK_READY, &[self.slot(), t16(tile)]) as u8 as i8 as i32
    }
    /// attack_ready, and on −6 or −5 swap the hands and ask again.
    fn attack_ready_swap(&self, tile: u16) -> i32 {
        let r = self.attack_ready(tile);
        if r == -6 || r == -5 {
            self.swap_hands();
            return self.attack_ready(tile);
        }
        r
    }
    fn shout_shift(&self) -> i32 {
        (match self.orders() { 0 => 20, 2 => -10, 3 => 10, 4 => -20, _ => 0 })
            + match self.attitude() { 0 => 20, 1 => -10, 3 => -5, 5 => -20, _ => 0 }
    }

    // ================= One tick =================
    fn tick(&self) {
        // 1.
        if self.s < 8 {
            return;
        }
        // 2.
        if self.w_turn_based() == 0 && (self.w_busy() > 0 || self.w_active_slot() < NO_SLOT) || barrels::waiting() {
            return;
        }
        // 3. Type 2; type 4 (Santino).
        let ty = self.s8(f::AI_TYPE);
        if ty == 2 {
            self.wr8(f::TURN_DONE, 1);
            return;
        }
        if ty == 4 {
            let spoke = unsafe { (*self.w).santino_spoke != 0 };
            if self.s8(f::B09C) > 0 && !spoke {
                // (his timer is turn_timer2: the Loop head counts it up while the screen is not drawn)
                if unsafe { (*self.w).turn_timer2 } < 20 {
                    return;
                }
                Ai::enemy_panel(self.w, self.h);
                self.call(op::DELAY, &[1500]);
                self.call(op::SANTINO_SPEECH, &[]);
                self.call(op::DELAY, &[300]);
                unsafe {
                    (*self.w).santino_spoke = 1;
                    (*self.w).santino_word = 0;
                }
            }
            self.wr8(f::TURN_DONE, 1);
            return;
        }
        // 4.
        if self.rd8(f::IN_CUR_SECTOR) == 0
            || self.rd8(f::IN_PLAY) == 0
            || self.s8(f::HP) < 15
            || (self.anim() < 4 && self.energy() < 10)
        {
            self.wr8(f::TURN_DONE, 1);
            return;
        }
        // 5.
        if self.rd8(f::B197) != 0 || self.anim_col(self.anim(), 0) == 0 {
            return;
        }
        // 6.
        if self.anim() < 4 {
            if self.ap() < 7 {
                self.wr8(f::TURN_DONE, 1);
            }
            return;
        }
        // 7.
        self.call(op::PERCEIVE, &[self.slot(), 0]);
        self.update_alert();
        // 8.
        if self.rd8(f::RETHINK) != 0 {
            self.wr8(f::RETHINK, 0);
            self.wr8(f::CALM_BONUS, 0);
            if self.rd8(f::AI_ACTION) != 0 {
                self.wr16(f::WALK_TARGET, NONE);
                self.wr8(f::B1B8, 1);
                self.wr8(f::AI_ACTION, 0);
                self.set_target(NONE);
                self.wr8(f::ACTION_RUNNING, 0);
                self.wr8(f::TURN_TO, self.rd8(f::FACING));
                self.wr16(f::STEP_TILE, self.own_tile());
                self.wr16(f::X, self.rd16(f::X2));
                self.wr16(f::Y, self.rd16(f::Y2));
            }
        }
        // 9.
        if self.rd8(f::B1B8) == 0 {
            return;
        }
        // 10. An action still runs.
        if self.rd8(f::AI_ACTION) != 0 && self.rd8(f::ACTION_RUNNING) != 0 {
            let wt = self.rd16(f::WALK_TARGET);
            if wt != NONE && self.rd16(f::STEP_TILE) != wt {
                self.call(op::WALK_TO, &[self.slot(), t16(wt)]);
                if self.rd16(f::STEP_TILE) != self.rd16(f::WALK_TARGET) {
                    self.wr8(f::RETHINK, 1);
                }
                return;
            }
            let code = self.rd8(f::AI_ACTION);
            let target = self.rd16(f::AI_TARGET);
            if code == 1 && self.s8(f::TURN_TO) != target as i16 as i32 {
                self.wr8(f::TURN_TO, target as u8);
                return;
            }
            let mut ticks = self.rd16(f::ACTION_TICKS);
            if code == 14 && self.occupant(target) == NO_SLOT {
                ticks = 350;
            }
            if self.w_turn_based() != 0 {
                ticks = 350;
            }
            // SPEC GAP: actionTicks is an unsigned 16-bit counter (wraps, compared unsigned).
            ticks = ticks.wrapping_add(1);
            self.wr16(f::ACTION_TICKS, ticks);
            if ticks < 350 {
                return;
            }
            if is_attack(code) {
                self.call(op::FIRE, &[self.slot()]);
                // #70 F36 (row 34): 1.15m AiThink 0x6D4DE jumps to 0x6D47A, which stores edx (0, the cdq of
                // 0x6D48A) into 0x92DAC: turn-based mode ends after the shot forced by the action timeout.
                if crate::fanfix::on(36) {
                    unsafe { (*self.w).turn_based = 0 };
                }
            } else {
                self.wr8(f::AP_LEFT, 0);
                self.wr8(f::TURN_DONE, 1);
            }
            self.wr16(f::ACTION_TICKS, 0);
            self.wr8(f::RETHINK, 1);
            return;
        }
        // 11.
        self.wr16(f::ACTION_TICKS, 0);
        if self.rd8(f::AI_ACTION) == 0 {
            self.wr8(f::ACTION_RUNNING, 0);
            let code = self.choose(0) as u8;
            self.wr8(f::AI_ACTION, code);
            if code == 0 {
                self.wr8(f::TURN_DONE, 1);
                return;
            }
        }
        // 12.
        if !self.affordable() {
            self.wr8(f::TURN_DONE, 1);
            return;
        }
        // 13.
        Ai::enemy_panel(self.w, self.h);
        let r = self.start();
        self.wr8(f::ACTION_RUNNING, r as u8);
    }

    // ================= Alert state =================
    fn update_alert(&self) {
        let old = self.s8(f::ALERT);
        let ty = self.rd8(f::AI_TYPE);
        let engaged = self.s8(f::B1D5) > 0;
        match ty {
            0..=2 => {
                if engaged {
                    self.wr8(f::ALERT, 3);
                } else if self.enemies_left() != 0 {
                    self.wr8(f::ALERT, 2);
                } else {
                    self.wr8(f::ALERT, 0);
                    if ty == 1 && old >= 2 {
                        let t1 = if self.rd16(f::HOME_TILE) == NONE { 3 } else { 1 };
                        self.wr8(f::ORDERS, t1);
                        self.wr8(f::CALM_BONUS, 0);
                        self.wr8(f::B1D7, 0);
                        self.call(op::IDLE, &[self.slot()]);
                    }
                }
            }
            3 | 4 => {
                let forced = || self.w_alarm() || self.rd8(f::B1C4) != 0;
                let noise = || self.tile_call(op::NOISE_TILE, &[self.slot()]) != NONE;
                let new = if engaged {
                    3
                } else {
                    match old {
                        3 => 2,
                        0 => if forced() { 2 } else if noise() { 1 } else { 0 },
                        1 => {
                            if forced() {
                                2
                            } else if !noise() && self.rd8(f::ACTION_RUNNING) == 0 {
                                0
                            } else {
                                1
                            }
                        }
                        o => o,
                    }
                };
                self.wr8(f::ALERT, new as u8);
            }
            _ => {}
        }
        let new = self.s8(f::ALERT);
        if old == new {
            let e = self.energy();
            if ((new == 0 && e < 75) || (new == 1 && e < 50)) && !self.in_water() {
                self.wr8(f::RETHINK, 1);
            }
        } else {
            if old < 2 || new < 2 {
                self.wr8(f::RETHINK, 1);
            }
            let t1 = self.orders();
            if old < 2 && new >= 2 && t1 < 2 {
                let keep = self.rd8(f::AI_TYPE) == 3 && t1 == 0 && self.s8(f::EXPLOSIVES) == 99;
                if !keep {
                    self.wr8(f::ORDERS, t1 + 1);
                }
            }
        }
    }

    // ================= Choosing an action =================
    fn choose(&self, fallback: i32) -> i32 {
        if self.calm_bonus() != 0 && self.s8(f::ALERT) < 3 {
            return self.calm();
        }
        match self.rd8(f::ALERT) {
            0 => self.calm(),
            1 => self.alerted(),
            2 => self.combat(),
            3 => self.engaged(),
            _ => fallback,
        }
    }

    /// "AP cost": affordable when the cost (signed byte) ≤ apLeft (signed byte).
    fn affordable(&self) -> bool {
        let code = self.rd8(f::AI_ACTION);
        let cost: i32 = match code {
            1 => 1,
            c if is_walk(c) => self.move_ap() as u8 as i8 as i32,
            6 | 7 => 5,
            9 | 10 => 2,
            c if is_attack(c) => {
                let t = self.rd16(f::AI_TARGET);
                self.call(op::ACTION_AP, &[self.slot(), t16(t), 1]) as u8 as i8 as i32
            }
            _ => 0,
        };
        cost <= self.ap()
    }

    // ---- Calm ----
    fn calm(&self) -> i32 {
        // 1.
        if !(self.w_combat()
            || self.rd8(f::B1AB) != 0
            || self.rd8(f::B1D7) != 0
            || self.in_water()
            || self.in_gas())
            && self.random(10) != 0
        {
            self.call(op::IDLE, &[self.slot()]);
            return self.nothing();
        }
        // 2.
        if self.in_water() || self.in_gas() {
            if let Some(c) = self.walk(self.tile_call(op::FIND_DRY_TILE, &[self.slot()]), 2) {
                return c;
            }
        }
        // 3.
        if !(self.energy() >= 75 || self.rd8(f::B1D7) != 0 || self.in_water()) {
            return self.nothing();
        }
        // 4. Patrol.
        let c = self.calm_bonus()
            + 25
            + (match self.orders() { 0 => -20, 1 => 15, 2 => 25, 4 => -10, _ => 0 })
            + (match self.attitude() { 0 => -10, 1 | 3 => 5, 5 => 10, _ => 0 })
            - self.tired();
        let forced = self.rd8(f::B1AB) != 0 || self.rd8(f::B1D7) != 0 || self.in_water();
        if forced || self.roll(c) {
            let t = self.tile_call(op::PATROL_TILE, &[self.slot()]);
            self.set_target(t);
            if t != NONE {
                self.wr8(f::B1A8, 0);
                self.wr8(f::B1D7, 0);
                return 2;
            }
        }
        // 5. Buddy.
        let mut c = self.calm_bonus() + 25 + match self.orders() { 0 => -20, 1 => 10, 2 => 20, 4 => -10, _ => 0 };
        match self.attitude() {
            1 | 3 => c = (c as i16 / 2) as i32,
            2 | 4 => c += 10,
            _ => {}
        }
        c -= self.tired();
        if self.roll(c) && self.call(op::BUDDY_TILE, &[self.slot()]) & 0xFF != 0 {
            self.wr8(f::B1A8, 0);
            return 3;
        }
        // 6. Turn.
        let c = self.calm_bonus()
            + 25
            + if self.orders() == 0 { 25 } else { 0 }
            + if self.attitude() == 0 { 25 } else { 0 };
        if self.roll(c) {
            // SPEC GAP: the spec repeats without limit; a host whose random never leaves the facing would hang,
            // so the loop stops after 100000 tries (direction then kept as drawn).
            for _ in 0..100_000 {
                let post = self.s8(f::POST_FACING);
                let dir = if (1..=8).contains(&post) && post != self.facing() && self.random(2) != 0 {
                    post
                } else {
                    self.random(8) + 1
                };
                self.set_target(dir as u16);
                if self.facing() != dir {
                    return 1;
                }
            }
            return 1;
        }
        // 7.
        self.nothing()
    }

    // ---- Alerted ----
    fn alerted(&self) -> i32 {
        // 1.
        if self.s8(f::AI_TYPE) != 3 {
            return 0;
        }
        // 2.
        let mut out = [0u8; 4];
        let noise = self.call_out(op::NOISE_TILE, &[self.slot()], &mut out) as u16;
        let loud = i32::from_le_bytes(out);
        if noise == NONE {
            return 0;
        }
        // 3.
        let d = self.direction_to(noise);
        if self.facing() != d && self.tile_dist(self.own_tile(), noise) <= 14 {
            let c = (if self.orders() != 0 { 35 } else { 60 }) + if self.attitude() == 0 { 15 } else { 0 };
            if self.roll(c) {
                self.set_target(d as u16);
                return 1;
            }
        }
        // 4. Shout for help.
        if self.s >= 0x28 && self.ap() >= 5 {
            let c = self.news() * 5;
            if c != 0 && self.rd8(f::GROUND_UNDER) < 0x9A {
                let sector = self.w_cur_sector() as i32;
                let v = self.call(op::SECTOR_VALUE, &[sector, 1]) as u16 as i16 as i32;
                let v = if v == -100 { 0 } else { v.min(100) };
                if self.roll(c + v / 2 + self.shout_shift()) {
                    return 6;
                }
            }
        }
        // 5.
        if !(self.energy() >= 50 || self.in_water()) {
            return self.nothing();
        }
        // 6. Walk toward the noise ("tired" = 100 − energy here).
        let c = loud
            + 75
            + (match self.orders() { 0 => -20, 1 => -10, 2 => 10, 4 => 25, _ => 0 })
            + (match self.attitude() { 0 => -10, 1 => 10, 2 | 3 => 5, 5 => 20, _ => 0 })
            - (100 - self.energy());
        if self.roll(c) {
            if let Some(c) = self.walk(self.tile_call(op::APPROACH_TILE, &[self.slot(), t16(noise)]), 2) {
                return c;
            }
        }
        // 7. Walk toward a calling ally.
        let a = self.tile_call(op::ALLY_CALL_TILE, &[self.slot()]);
        if a != NONE {
            let c = 50 - self.tile_dist(self.own_tile(), a)
                + (match self.orders() { 0 => -20, 1 => -10, 3 => 20, 4 => 10, _ => 0 })
                + (match self.attitude() { 0 => -10, 2 | 4 => 20, 5 => -20, _ => 0 })
                - (100 - self.energy());
            if self.roll(c) {
                if let Some(c) = self.walk(self.tile_call(op::APPROACH_TILE, &[self.slot(), t16(a)]), 3) {
                    return c;
                }
            }
        }
        // 8. Search.
        let c = (match self.orders() { 0 => 45, 1 => 35, 2 => 20, 4 => 5, _ => 25 })
            + (match self.attitude() { 0 => 10, 1 => -15, 2 => -20, 3 => 20, 4 => 15, 5 => -10, _ => 0 })
            - (100 - self.energy());
        if self.roll(c) {
            if let Some(c) = self.walk(self.tile_call(op::SEARCH_TILE, &[self.slot(), 0]), 5) {
                return c;
            }
        }
        // 9.
        if self.random(100) < 50 {
            self.wr8(f::CALM_BONUS, 15);
            return self.calm();
        }
        // 10.
        self.nothing()
    }

    // ---- Combat ----
    fn combat(&self) -> i32 {
        // 1.
        if self.rd8(f::AP_LEFT) == 0 {
            return self.nothing();
        }
        // 2.
        let can_walk = self.ap() >= self.move_ap();
        // 3. Scripted mission.
        if self.s >= 0x28 && self.w_mission_step() > 0 {
            if !self.mission_done() && (self.item(1) == 0x40 || self.item(0) == 0x40) {
                if self.ap() >= 2 {
                    return 10;
                }
                return self.nothing();
            }
            if self.w_mission_slot() as usize == self.s && self.w_mission_target() != NONE {
                if let Some(c) = self.mission(can_walk) {
                    return c;
                }
            }
        }
        // 4.
        if self.energy() < 25 && !self.in_water() && self.rd8(f::B1C4) == 0 {
            return self.nothing();
        }
        // 5.
        let s = self.opp_strength();
        if s == 0 && can_walk {
            if let Some(c) = self.walk(self.tile_call(op::RETREAT_TILE, &[self.slot()]), 8) {
                return c;
            }
        }
        // 6. Raise the alarm.
        if self.s >= 0x28 && self.ap() >= 5 {
            let c = (self.news() * 10) as i16 as i32;
            if c != 0 && self.rd8(f::GROUND_UNDER) < 0x9A {
                let c = if !self.w_alarm() {
                    // SPEC GAP: a difficulty above 2 uses the difficulty 2 chance (95).
                    match self.w_difficulty() { 0 => 50, 1 => 80, _ => 95 }
                } else {
                    let c = (c + self.shout_shift()) as i16 as i32;
                    match s {
                        0 => (c * 3) as i16 as i32,
                        1 => (c * 2) as i16 as i32,
                        3 => c / 2,
                        4 => c / 3,
                        _ => c,
                    }
                };
                if self.roll(c) {
                    return 7;
                }
            }
        }
        // 7. Advance / approach / attack position.
        if can_walk {
            let base: [i8; 3] = match s { 0 => [-99, -99, 1], 1 => [-1, 0, 1], 3 | 4 => [1, 0, -1], _ => [0, 0, 0] };
            let a: [i8; 3] = match self.orders() { 0 => [-1, -1, 1], 3 => [0, 1, -1], 4 => [1, 0, -1], _ => [0; 3] };
            let b: [i8; 3] = match self.attitude() {
                0 => [-1, 0, 1],
                1 => [1, -1, -1],
                2 => [1, 1, -1],
                3 => [0, -1, 1],
                4 => [0, 1, 1],
                5 => [1, 0, -1],
                _ => [0; 3],
            };
            let mut wt = [0i8; 3];
            for i in 0..3 {
                wt[i] = base[i].wrapping_add(a[i]).wrapping_add(b[i]);
            }
            while !wt.iter().all(|&x| x <= -90) {
                for i in 0..3 {
                    let top = wt[i] > -90 && (0..3).all(|j| wt[i] >= wt[j]);
                    if !top {
                        continue;
                    }
                    let found = match i {
                        0 => {
                            let t = self.tile_call(op::ADVANCE_TILE, &[self.slot(), 1]);
                            if t != NONE {
                                self.walk(self.tile_call(op::APPROACH_TILE, &[self.slot(), t16(t)]), 4)
                            } else {
                                None
                            }
                        }
                        1 => {
                            let t = self.tile_call(op::ALLY_CALL_TILE, &[self.slot()]);
                            if t != NONE {
                                self.walk(self.tile_call(op::APPROACH_TILE, &[self.slot(), t16(t)]), 3)
                            } else {
                                None
                            }
                        }
                        _ => {
                            let t = self.tile_call(op::TARGET_TILE, &[self.slot()]);
                            if t != NONE {
                                let m = search_mode(s);
                                self.walk(self.tile_call(op::SEARCH_TILE, &[self.slot(), m]), 5)
                            } else {
                                None
                            }
                        }
                    };
                    if let Some(c) = found {
                        return c;
                    }
                    wt[i] = -99;
                }
            }
        }
        // 8. Turn toward the current opponent.
        let t = self.tile_call(op::TARGET_TILE, &[self.slot()]);
        if t != NONE {
            let d = self.direction_to(t);
            if self.facing() != d && self.tile_dist(self.own_tile(), t) <= 14 {
                let c = (if self.orders() != 0 { 25 } else { 50 }) + if self.attitude() == 0 { 25 } else { 0 };
                if self.roll(c) {
                    self.set_target(d as u16);
                    return 1;
                }
            }
        }
        // 9.
        if can_walk {
            self.wr8(f::CALM_BONUS, 30);
            return self.calm();
        }
        // 10.
        self.nothing()
    }

    /// Combat step 3, the soldier ordered to the mission target. Some(code) returns; None goes on with step 4.
    fn mission(&self, can_walk: bool) -> Option<i32> {
        let target = self.w_mission_target();
        let saved = self.rd8(f::B09C);
        self.wr8(f::B09C, 0xFF);
        // SPEC GAP: "a result of 0" = the whole 32-bit result is 0.
        let r = self.call(op::REACH_AP, &[self.slot(), t16(target), 0]);
        self.wr8(f::B09C, saved);
        if r != 0 {
            let spot = self.w_mission_spot();
            if spot == self.own_tile() {
                let target = self.w_mission_target();
                if self.w_mission_step() != 1 {
                    if self.ap() >= 2 {
                        self.set_target(target);
                        return Some(9);
                    }
                    return Some(self.nothing());
                }
                if self.attack_ready_swap(target) == 1 {
                    let k0 = self.item_kind(self.item(0));
                    if self.item_kind(self.item(1)) == KIND_KNIFE || !(k0 == KIND_GUN || k0 == KIND_KNIFE) {
                        self.swap_hands();
                    }
                    let k0 = self.item_kind(self.item(0));
                    if (k0 == KIND_GUN || k0 == KIND_KNIFE)
                        && self.call(op::ACTION_AP, &[self.slot(), t16(target), 1]) as i32 <= self.ap()
                    {
                        self.set_target(target);
                        return Some(16);
                    }
                }
                return Some(self.nothing());
            }
            if !can_walk {
                return Some(self.nothing());
            }
            if self.call(op::CAN_STAND_AT, &[self.slot(), t16(spot)]) & 0xFF != 0 {
                self.set_target(spot);
                return Some(13);
            }
        }
        // Cancel.
        unsafe { (*self.w).mission_slot = NO_SLOT; }
        self.call(op::MISSION_CANCEL, &[]);
        None
    }

    // ---- Engaged ----
    fn engaged(&self) -> i32 {
        // 1.
        if self.rd8(f::AP_LEFT) == 0 {
            return self.nothing();
        }
        if self.w_mission_slot() as usize == self.s {
            return self.combat();
        }
        // 2.
        let mut s = self.opp_strength();
        let can_walk = self.ap() >= self.move_ap();
        // 3.
        if self.in_gas() || self.energy() < 5 {
            if can_walk {
                if let Some(c) = self.walk(self.tile_call(op::RETREAT_TILE, &[self.slot()]), 8) {
                    return c;
                }
            }
            s = 0;
        }
        // 4.
        let mut r = self.attack_ready_swap(NONE);
        if self.in_gas() {
            r = 0;
        }
        let l = self.rd16(f::LAST_TARGET_TILE);
        // 5. Options and pick: (code, option, from the second hand).
        let mut pick: Option<(i32, Opt)> = None;
        if r == 1 {
            // Gun.
            if self.item_kind(self.item(0)) != KIND_GUN {
                self.swap_hands();
                if self.item_kind(self.item(0)) != KIND_GUN {
                    return self.nothing();
                }
            }
            let mut gun: Option<Opt> = None;
            if self.ap() >= self.action_ap_byte(l) {
                let o = self.option(op::GUN_OPTION);
                if o.valid {
                    gun = Some(o);
                }
                // SPEC GAP: the weak-target check runs inside the "AP cover a shot" branch (after gun_option).
                if self.s8_of(o.slot as usize, f::HP) < 15
                    && self.attitude() != 5
                    && self.tile_call(op::ADVANCE_TILE, &[self.slot(), 0]) != NONE
                {
                    return self.combat();
                }
            }
            let throw = self.hand_option(KIND_THROW, op::THROW_OPTION, l);
            let knife = self.hand_option(KIND_KNIFE, op::KNIFE_OPTION, l);
            let chosen = match (gun, throw, knife) {
                (Some(g), Some(t), _) => Some(if g.score < t.0.score { (12, t.0, t.1) } else { (11, g, false) }),
                (Some(g), None, Some(k)) => Some(if g.score < k.0.score { (14, k.0, k.1) } else { (11, g, false) }),
                (Some(g), None, None) => Some((11, g, false)),
                (None, Some(t), _) => Some((12, t.0, t.1)),
                (None, None, Some(k)) => Some((14, k.0, k.1)),
                (None, None, None) => None,
            };
            if let Some((code, o, second)) = chosen {
                if second {
                    self.swap_hands();
                }
                pick = Some((code, o));
            }
        }
        // 6.
        if let Some((code, o)) = pick {
            // SPEC GAP: no threshold is defined for s above 4; such a pick is not taken here.
            let need = match s { 0 => 75, 1 => 10, 2 | 3 => 25, 4 => 50, _ => i32::MAX };
            if o.chance as i32 >= need {
                return self.attack(code, o);
            }
        }
        // 7.
        if can_walk {
            if s == 0 {
                if let Some(c) = self.walk(self.tile_call(op::RETREAT_TILE, &[self.slot()]), 8) {
                    return c;
                }
            }
            let mode = if self.in_water() { 0 } else { search_mode(s) };
            if let Some(c) = self.walk(self.tile_call(op::SEARCH_TILE, &[self.slot(), mode]), 5) {
                return c;
            }
        }
        // 8.
        if let Some((code, o)) = pick {
            return self.attack(code, o);
        }
        // 9.
        if (self.in_water() || self.in_gas()) && can_walk {
            if let Some(c) = self.walk(self.tile_call(op::FIND_DRY_TILE, &[self.slot()]), 2) {
                return c;
            }
            if let Some(c) = self.walk(self.tile_call(op::RETREAT_TILE, &[self.slot()]), 8) {
                return c;
            }
            s = 0;
        }
        // 10.
        if (s > 0 || can_walk) && self.call(op::BUSY, &[self.slot()]) == 0 {
            let t = self.tile_call(op::TARGET_TILE, &[self.slot()]);
            if t != NONE {
                let d = self.direction_to(t);
                if self.facing() != d {
                    self.set_target(d as u16);
                    return 1;
                }
            }
        }
        // 11.
        self.nothing()
    }

    fn s8_of(&self, slot: usize, off: usize) -> i32 {
        self.rd8_of(slot, off) as i8 as i32
    }

    /// Low byte of action_ap(slot, tile, 0), unsigned (0..255).
    fn action_ap_byte(&self, tile: u16) -> i32 {
        (self.call(op::ACTION_AP, &[self.slot(), t16(tile), 0]) & 0xFF) as i32
    }

    /// Throw / knife option (Engaged step 5): main hand if its kind matches, else the second hand (swapped in
    /// and back), else none. Returns (option, from the second hand) when the option is valid.
    fn hand_option(&self, kind: u8, opcode: i32, l: u16) -> Option<(Opt, bool)> {
        let second = if self.item_kind(self.item(0)) == kind {
            false
        } else if self.item_kind(self.item(1)) == kind {
            true
        } else {
            return None;
        };
        if second {
            self.swap_hands();
        }
        let mut o = None;
        if self.ap() >= self.action_ap_byte(l) {
            let r = self.option(opcode);
            if r.valid {
                o = Some(r);
            }
        }
        if second {
            self.swap_hands();
        }
        o.map(|o| (o, second))
    }

    /// "Attack": set target the pick's tile, aim, attackSlot, return its code.
    fn attack(&self, code: i32, o: Opt) -> i32 {
        self.set_target(o.tile);
        self.wr8(f::AIM, o.aim);
        self.wr8(f::ATTACK_SLOT, o.slot);
        code
    }

    // ================= Starting the chosen action =================
    fn start(&self) -> i32 {
        let code = self.rd8(f::AI_ACTION);
        let target = self.rd16(f::AI_TARGET);
        let slot = self.slot();
        let end = || {
            self.set_target(NONE);
            self.wr8(f::AI_ACTION, 0);
            0
        };
        match code {
            0 => 1,
            1 => {
                if self.call(op::TURN, &[slot, (target & 0xFF) as i32, 30]) != 0 {
                    return 1;
                }
                self.wr8(f::AP_LEFT, 0);
                self.wr8(f::RETHINK, 1);
                self.wr8(f::AI_ACTION, 0);
                self.set_target(NONE);
                0
            }
            c if is_walk(c) => {
                self.call(op::WALK_TO, &[slot, t16(target)]);
                let target = self.rd16(f::AI_TARGET);
                if self.rd16(f::STEP_TILE) != target {
                    self.wr8(f::RETHINK, 1);
                    self.wr16(f::WALK_FAIL_TILE, target);
                    self.set_target(NONE);
                    self.wr8(f::AI_ACTION, 0);
                    return 0;
                }
                self.wr16(f::WALK_FAIL_TILE, NONE);
                self.wr8(f::B1AB, 0);
                1
            }
            c if is_attack(c) => {
                self.call(op::CLICK, &[slot, t16(target), self.item(0) as i32]);
                1
            }
            9 => {
                self.call(op::CLICK, &[slot, t16(target), 0]);
                end()
            }
            10 => {
                self.call(op::SPEND_AP, &[slot, 2, 0]);
                self.call(op::MISSION_BLAST, &[1000]);
                let m = self.call(op::RADIO_RESULT, &[]) as u8;
                unsafe { (*self.w).mission_step = m as i8; }
                if m as i8 != 1 {
                    unsafe { (*self.w).mission_slot = NO_SLOT; }
                }
                end()
            }
            6 | 7 => {
                if code == 7 && self.s >= 0x28 && !self.w_alarm() {
                    unsafe { (*self.w).alarm = 1; }
                    if self.w_mission_step() > 0 && self.w_mission_target() != NONE {
                        self.call(op::MISSION_CANCEL, &[]);
                    }
                }
                self.call(op::SPEND_AP, &[slot, 5, 0]);
                self.call(op::SHARE_SIGHTINGS, &[slot, 0]);
                end()
            }
            _ => 0,
        }
    }
}

/// Shared tile helpers (ai.md "Shared definitions", "Standable tile", "Frame routine" helpers) for modules outside
/// `ai` (sector start). Each one views the world through an `Ai` on slot 0 (the slot is not used by these helpers);
/// a null world, host or soldier buffer gives 0 / no effect.
pub(crate) mod shared {
    use super::{Ai, Ja1Host, Ja1World};

    /// The buffer and index that byte i of the ground entries is in (combat.md Mine spotted, "G for g of 200 or more"):
    /// the 200 entries, then the 128-byte text buffer, then the 64 profiles (SPEC GAP: past them, none).
    fn ground_at(w: &Ja1World, i: usize) -> Option<(*mut u8, usize)> {
        const GROUND_LEN: usize = 200 * 12;
        let (p, len, i) = if i < GROUND_LEN {
            (w.ground_items, GROUND_LEN, i)
        } else if i - GROUND_LEN < 0x80 {
            (w.text_buf, 0x80, i - GROUND_LEN)
        } else {
            (w.profiles, crate::PROFILE_TABLE_ORIG * 0x5A, i - GROUND_LEN - 0x80)
        };
        (!p.is_null() && i < len).then_some((p, i))
    }
    /// Byte i of the ground entries and of the bytes after them; SPEC GAP: a null buffer or a byte past the profiles
    /// reads 0.
    pub(crate) fn ground_byte(w: *const Ja1World, i: usize) -> u8 {
        if w.is_null() {
            return 0;
        }
        ground_at(unsafe { &*w }, i).map_or(0, |(p, i)| unsafe { *p.add(i) })
    }
    /// The write of `ground_byte`; SPEC GAP: a null buffer or a byte past the profiles is not written.
    pub(crate) fn ground_byte_put(w: *const Ja1World, i: usize, v: u8) {
        if w.is_null() {
            return;
        }
        if let Some((p, i)) = ground_at(unsafe { &*w }, i) {
            unsafe { *p.add(i) = v }
        }
    }

    /// step(t, k).
    pub(crate) fn step(t: i32, k: i32) -> i32 {
        super::search::step(t, k)
    }
    /// dirStep(d) = signed entry d of dir_steps.
    pub(crate) fn dir_step(w: *mut Ja1World, h: *const Ja1Host, d: i32) -> i32 {
        Ai::new(w, h, 0).map_or(0, |a| a.dir_step(d))
    }
    /// occupant(t): byte 5 & 0x7F when below 0x30, else 0x40.
    pub(crate) fn occupant(w: *mut Ja1World, h: *const Ja1Host, t: i32) -> u8 {
        Ai::new(w, h, 0).map_or(0, |a| {
            let o = a.tb(t, 5) & 0x7F;
            if o >= 0x30 { super::NO_SLOT } else { o }
        })
    }
    /// An op through the library's own dispatch (a library op runs here unless its host_ops bit is set).
    pub(crate) fn lib_call(w: *mut Ja1World, h: *const Ja1Host, opc: i32, args: &[i32]) -> u32 {
        Ai::new(w, h, 0).map_or(0, |a| a.call(opc, args))
    }
    /// tile_standable(t).
    pub(crate) fn tile_standable(w: *mut Ja1World, h: *const Ja1Host, t: i32) -> i32 {
        Ai::new(w, h, 0).map_or(0, |a| a.tile_standable(t))
    }
    /// t0_class[t0 of t].
    pub(crate) fn ground_class(w: *mut Ja1World, h: *const Ja1Host, t: i32) -> u8 {
        Ai::new(w, h, 0).map_or(0, |a| a.t0_class(a.tb(t, 0)))
    }
    /// Max AP (ai.md "Max AP") of record r (0..47). Its s8 maxHealth x 3 = 0 division makes host call 47 div_zero
    /// as everywhere else.
    pub(crate) fn max_ap(w: *mut Ja1World, h: *const Ja1Host, r: usize) -> i32 {
        Ai::new(w, h, r as i32).map_or(0, |a| a.max_ap(r))
    }
    /// Frame delay (ai.md "Frame delay", `ja1_anim_delay`) of record r, with r as the slot.
    pub(crate) fn frame_delay(w: *mut Ja1World, h: *const Ja1Host, r: usize) {
        if let Some(a) = Ai::new(w, h, r as i32) {
            a.anim_delay();
        }
    }
    /// Action AP (sector_start.md batch 12) of record r: a byte 0..255.
    pub(crate) fn action_ap(w: *mut Ja1World, h: *const Ja1Host, r: usize, tile: i32, flag: u8) -> i32 {
        Ai::new(w, h, r as i32).map_or(0, |a| a.action_ap(tile, flag))
    }
    /// Occupy(t, slot): 1 = done, 0 = fails.
    pub(crate) fn occupy(w: *mut Ja1World, h: *const Ja1Host, t: i32, slot: u8) -> bool {
        Ai::new(w, h, 0).is_some_and(|a| a.occupy_for(t, slot))
    }
}

fn run<T>(w: *mut Ja1World, h: *const Ja1Host, slot: i32, dflt: T, f: impl FnOnce(&Ai) -> T) -> T {
    match Ai::new(w, h, slot) {
        None => dflt,
        Some(ai) => catch_unwind(AssertUnwindSafe(|| f(&ai))).unwrap_or(dflt),
    }
}

#[no_mangle]
pub extern "C" fn ja1_ai_tick(w: *mut Ja1World, h: *const Ja1Host, slot: i32) {
    run(w, h, slot, (), |a| a.tick())
}
/// NearestMerc 0x1AAF0 for the diff tests (ai_diff --port --only nearest_merc, issue #88): `nearest_merc_now` over
/// the 48 records, the same call as the front-end's op 124 answer (play.rs).
#[no_mangle]
pub extern "C" fn ja1_nearest_merc(w: *mut Ja1World, h: *const Ja1Host, slot: i32, edx: i32) -> i32 {
    run(w, h, slot, 0x63, |a| {
        let so: Vec<u8> = (0..SLOTS * REC).map(|i| a.rd8_of(i / REC, i % REC)).collect();
        nearest_merc_now(&so, a.s, edx)
    })
}
#[no_mangle]
pub extern "C" fn ja1_ai_update_alert(w: *mut Ja1World, h: *const Ja1Host, slot: i32) {
    run(w, h, slot, (), |a| a.update_alert())
}
#[no_mangle]
pub extern "C" fn ja1_ai_choose_action(w: *mut Ja1World, h: *const Ja1Host, slot: i32, fallback: i32) -> i32 {
    run(w, h, slot, fallback, |a| a.choose(fallback))
}
#[no_mangle]
pub extern "C" fn ja1_ai_calm_action(w: *mut Ja1World, h: *const Ja1Host, slot: i32) -> i32 {
    run(w, h, slot, 0, |a| a.calm())
}
#[no_mangle]
pub extern "C" fn ja1_ai_alerted_action(w: *mut Ja1World, h: *const Ja1Host, slot: i32) -> i32 {
    run(w, h, slot, 0, |a| a.alerted())
}
#[no_mangle]
pub extern "C" fn ja1_ai_combat_action(w: *mut Ja1World, h: *const Ja1Host, slot: i32) -> i32 {
    run(w, h, slot, 0, |a| a.combat())
}
#[no_mangle]
pub extern "C" fn ja1_ai_engaged_action(w: *mut Ja1World, h: *const Ja1Host, slot: i32) -> i32 {
    run(w, h, slot, 0, |a| a.engaged())
}
#[no_mangle]
pub extern "C" fn ja1_ai_action_affordable(w: *mut Ja1World, h: *const Ja1Host, slot: i32) -> i32 {
    run(w, h, slot, 0, |a| a.affordable() as i32)
}
#[no_mangle]
pub extern "C" fn ja1_ai_start_action(w: *mut Ja1World, h: *const Ja1Host, slot: i32) -> i32 {
    run(w, h, slot, 0, |a| a.start())
}

// ---- Search procedures (ai.md "Search procedures"); host_ops applies to their inner calls ----
// SPEC GAP: on a null world / host or a slot outside 0..47 the tile searches return NONE (0xC41), the others 0;
// *loudness is then left unchanged.
#[no_mangle]
pub extern "C" fn ja1_ai_noise_tile(w: *mut Ja1World, h: *const Ja1Host, slot: i32, loudness: *mut u16) -> i32 {
    run(w, h, slot, NONE as i32, |a| {
        let (t, loud) = a.noise_tile();
        if !loudness.is_null() {
            unsafe { loudness.write_unaligned(loud) };
        }
        t as i32
    })
}
#[no_mangle]
pub extern "C" fn ja1_ai_find_dry_tile(w: *mut Ja1World, h: *const Ja1Host, slot: i32) -> i32 {
    run(w, h, slot, NONE as i32, |a| a.find_dry_tile())
}
#[no_mangle]
pub extern "C" fn ja1_ai_patrol_tile(w: *mut Ja1World, h: *const Ja1Host, slot: i32) -> i32 {
    run(w, h, slot, NONE as i32, |a| a.patrol_tile())
}
#[no_mangle]
pub extern "C" fn ja1_ai_buddy_tile(w: *mut Ja1World, h: *const Ja1Host, slot: i32) -> i32 {
    run(w, h, slot, 0, |a| a.buddy_tile())
}
#[no_mangle]
pub extern "C" fn ja1_ai_news_value(w: *mut Ja1World, h: *const Ja1Host, slot: i32) -> i32 {
    run(w, h, slot, 0, |a| a.news_value())
}
#[no_mangle]
pub extern "C" fn ja1_ai_approach_tile(w: *mut Ja1World, h: *const Ja1Host, slot: i32, tile: i32) -> i32 {
    run(w, h, slot, NONE as i32, |a| a.approach_tile(tile))
}
#[no_mangle]
pub extern "C" fn ja1_ai_ally_call_tile(w: *mut Ja1World, h: *const Ja1Host, slot: i32) -> i32 {
    run(w, h, slot, NONE as i32, |a| a.ally_call_tile())
}
#[no_mangle]
pub extern "C" fn ja1_ai_can_stand_at(w: *mut Ja1World, h: *const Ja1Host, slot: i32, tile: i32) -> i32 {
    run(w, h, slot, 0, |a| a.can_stand_at(tile))
}
#[no_mangle]
pub extern "C" fn ja1_ai_advance_tile(w: *mut Ja1World, h: *const Ja1Host, slot: i32, weak: i32) -> i32 {
    run(w, h, slot, NONE as i32, |a| a.advance_tile(weak))
}
#[no_mangle]
pub extern "C" fn ja1_ai_target_tile(w: *mut Ja1World, h: *const Ja1Host, slot: i32) -> i32 {
    run(w, h, slot, NONE as i32, |a| a.target_tile())
}

// ---- Situation score (ai.md "Situation score"); inner calls (6, 9, 42) are always host calls ----
// SPEC GAP: on a null world / host or a slot outside 0..47 both return 0.
#[no_mangle]
pub extern "C" fn ja1_ai_opp_strength(w: *mut Ja1World, h: *const Ja1Host, slot: i32) -> i32 {
    run(w, h, slot, 0, |a| a.situation_score())
}
#[no_mangle]
pub extern "C" fn ja1_ai_soldier_power(w: *mut Ja1World, h: *const Ja1Host, slot: i32, tile: i32, flag: i32) -> i32 {
    run(w, h, slot, 0, |a| a.soldier_power(a.s, tile as i16 as i32, flag as u8))
}

// ---- Positions and sector value (ai.md); host_ops applies to inner library ops (18) ----
// SPEC GAP: on a null world / host or a slot outside 0..47 the tile searches return NONE (0xC41).
#[no_mangle]
pub extern "C" fn ja1_ai_retreat_tile(w: *mut Ja1World, h: *const Ja1Host, slot: i32) -> i32 {
    run(w, h, slot, NONE as i32, |a| a.retreat_tile())
}
#[no_mangle]
pub extern "C" fn ja1_ai_search_tile(w: *mut Ja1World, h: *const Ja1Host, slot: i32, mode: i32) -> i32 {
    run(w, h, slot, NONE as i32, |a| a.search_tile(mode))
}
// ---- Attack options (ai.md); the 10-byte option record is written to out ----
// SPEC GAP: on a null world / host or a slot outside 0..47, out is left unchanged; a null out writes nothing.
#[no_mangle]
pub extern "C" fn ja1_ai_gun_option(w: *mut Ja1World, h: *const Ja1Host, slot: i32, out: *mut u8) {
    run(w, h, slot, (), |a| {
        let b = a.gun_option().bytes();
        if !out.is_null() {
            unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), out, 10) };
        }
    })
}
// ---- Line of fire (ai.md "Line of fire"); library op 42 ----
// SPEC GAP: on a null world / host or a slot outside 0..47 the result is 0.
#[no_mangle]
pub extern "C" fn ja1_ai_line_of_fire(w: *mut Ja1World, h: *const Ja1Host, slot: i32, tile: i32, thrown: i32) -> i32 {
    run(w, h, slot, 0, |a| a.line_of_fire(tile, thrown as u8))
}
#[no_mangle]
pub extern "C" fn ja1_ai_throw_option(w: *mut Ja1World, h: *const Ja1Host, slot: i32, out: *mut u8) {
    run(w, h, slot, (), |a| {
        let b = a.throw_option().bytes();
        if !out.is_null() {
            unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), out, 10) };
        }
    })
}
#[no_mangle]
pub extern "C" fn ja1_ai_knife_option(w: *mut Ja1World, h: *const Ja1Host, slot: i32, out: *mut u8) {
    run(w, h, slot, (), |a| {
        let b = a.knife_option().bytes();
        if !out.is_null() {
            unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), out, 10) };
        }
    })
}

/// Sector value needs no soldier: it runs without the soldier-buffer check.
// SPEC GAP: on a null world / host the result is -100 ("never").
#[no_mangle]
pub extern "C" fn ja1_ai_sector_value(w: *mut Ja1World, h: *const Ja1Host, sector: i32, flag: i32) -> i32 {
    if w.is_null() || h.is_null() {
        return -100;
    }
    let ai = Ai { w, h, s: 0 };
    catch_unwind(AssertUnwindSafe(|| ai.sector_value(sector as u8, flag as u8))).unwrap_or(-100)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Fake host: records every call ("random" as op 0), answers from a queue / a table.
    #[derive(Default)]
    struct Fake {
        rnd: Vec<i32>,
        ret: HashMap<i32, u32>,
        log: Vec<(i32, Vec<i32>)>,
        /// Soldier buffer address (0 = off): at each fire_line call, record slot 2's (tile, px, py).
        peek: usize,
        seen: Vec<(u16, u16, u16)>,
        /// Bytes written to `out` per op (as far as they fit).
        outs: HashMap<i32, Vec<u8>>,
    }
    unsafe extern "C" fn f_random(ctx: *mut c_void, n: i32) -> i32 {
        let f = &mut *(ctx as *mut Fake);
        f.log.push((0, vec![n]));
        if f.rnd.is_empty() { 0 } else { f.rnd.remove(0) }
    }
    unsafe extern "C" fn f_call(ctx: *mut c_void, op: i32, a: *const i32, n: i32, o: *mut u8, sz: i32) -> u32 {
        let f = &mut *(ctx as *mut Fake);
        let args = if n > 0 { std::slice::from_raw_parts(a, n as usize).to_vec() } else { vec![] };
        f.log.push((op, args));
        if let Some(b) = f.outs.get(&op) {
            if !o.is_null() {
                let k = b.len().min(sz.max(0) as usize);
                std::ptr::copy_nonoverlapping(b.as_ptr(), o, k);
            }
        }
        if op == 42 && f.peek != 0 {
            let r = |off: usize| {
                let p = (f.peek + 2 * REC + off) as *const u8;
                p.read() as u16 | (p.add(1).read() as u16) << 8
            };
            f.seen.push((r(f::TILE), r(f::X2), r(f::Y2)));
        }
        *f.ret.get(&op).unwrap_or(&(NONE as u32))
    }

    struct Env {
        soldiers: Vec<u8>,
        tiles: Vec<u8>,
        items: Vec<u8>,
        anims: Vec<u8>,
        sectors: Vec<u8>,
        done: Vec<u8>,
        knowledge: Vec<u8>,
        fresher: Vec<u8>,
        last_m: Vec<u8>,
        last_e: Vec<u8>,
        calls: Vec<u8>,
        paths: Vec<u8>,
        dir_steps: Vec<u8>,
        t0c: Vec<u8>,
        t1c: Vec<u8>,
        rem_m: Vec<u8>,
        rem_e: Vec<u8>,
        story: Vec<u8>,
        plants: Vec<u8>,
        crates: Vec<u8>,
        day: i32,
        weapons: Vec<u8>,
        absorb: Vec<u8>,
        anim_rows: Vec<u8>,
        window: Vec<u8>,
        host_ops: u64,
        fake: Box<Fake>,
    }
    impl Env {
        fn new() -> Env {
            let mut tiles = vec![0u8; TILES * 8];
            for t in 0..TILES {
                tiles[t * 8 + 5] = 0x40;
            }
            Env {
                soldiers: vec![0u8; SLOTS * REC],
                tiles,
                items: vec![0u8; ITEM_TYPES * 12],
                anims: vec![1u8; 256 * 8],
                sectors: vec![0u8; SECTORS * 9],
                done: vec![0u8; SECTORS],
                knowledge: vec![0u8; 64],
                fresher: vec![0u8; 2304],
                last_m: vec![0u8; 256],
                last_e: vec![0u8; 640],
                calls: {
                    let mut c = vec![0u8; 8];
                    c[0..2].copy_from_slice(&NONE.to_le_bytes());
                    c[4..6].copy_from_slice(&NONE.to_le_bytes());
                    c
                },
                paths: vec![0u8; SLOTS * 80],
                dir_steps: {
                    let mut d = vec![0u8; 257 * 2];
                    for (i, k) in [-56i16, -55, 1, 57, 56, 55, -1, -57].iter().enumerate() {
                        d[(i + 1) * 2..(i + 1) * 2 + 2].copy_from_slice(&k.to_le_bytes());
                    }
                    d
                },
                t0c: vec![0u8; 256],
                t1c: vec![0u8; 256],
                rem_m: vec![0u8; 128],
                rem_e: vec![0u8; 320],
                story: vec![0u8; 32],
                plants: vec![0xFFu8; 48],
                crates: vec![0xFFu8; 16],
                day: 10,
                weapons: vec![0u8; 256 * 6],
                absorb: vec![0u8; 288 * 2],
                anim_rows: vec![0u8; 256 * 8],
                window: vec![0u8; 2056],
                // The slice 2a tests script every op: all library ops go to the host.
                host_ops: op::LIBRARY,
                fake: Box::default(),
            }
        }
        fn set16(&mut self, slot: usize, off: usize, v: u16) {
            self.set(slot, off, v as u8);
            self.set(slot, off + 1, (v >> 8) as u8);
        }
        fn set(&mut self, slot: usize, off: usize, v: u8) {
            self.soldiers[slot * REC + off] = v;
        }
        fn get(&self, slot: usize, off: usize) -> u8 {
            self.soldiers[slot * REC + off]
        }
        fn get16(&self, slot: usize, off: usize) -> u16 {
            self.get(slot, off) as u16 | (self.get(slot, off + 1) as u16) << 8
        }
        fn run<T>(&mut self, f: impl FnOnce(*mut Ja1World, *const Ja1Host) -> T) -> T {
            let mut w = Ja1World {
                soldiers: self.soldiers.as_mut_ptr(),
                tiles: self.tiles.as_mut_ptr(),
                item_types: self.items.as_ptr(),
                anim_table: self.anims.as_ptr(),
                sector_state: self.sectors.as_mut_ptr(),
                mission_done: self.done.as_mut_ptr(),
                cur_sector: 0,
                alarm: 0,
                combat: 0,
                difficulty: 0,
                mission_step: 0,
                mission_slot: 0x40,
                mission_target: NONE,
                mission_spot: NONE,
                turn_based: 1,
                busy: 0,
                active_slot: 0x40,
                santino_spoke: 0,
                santino_timer: 0,
                show_ai: 0,
                santino_word: 0,
                knowledge: self.knowledge.as_mut_ptr(),
                fresher: self.fresher.as_ptr(),
                last_seen_m: self.last_m.as_mut_ptr(),
                last_seen_e: self.last_e.as_mut_ptr(),
                calls: self.calls.as_mut_ptr(),
                paths: self.paths.as_mut_ptr(),
                dir_steps: self.dir_steps.as_ptr(),
                t0_class: self.t0c.as_ptr(),
                t1_class: self.t1c.as_ptr(),
                last_spotter: 0x40,
                remember_m: self.rem_m.as_ptr() as *mut u8,
                remember_e: self.rem_e.as_ptr() as *mut u8,
                story: self.story.as_ptr() as *mut u8,
                plants: self.plants.as_mut_ptr(),
                crates: self.crates.as_ptr(),
                day: self.day,
                weapons: self.weapons.as_ptr(),
                absorb: self.absorb.as_ptr(),
                anim_rows: self.anim_rows.as_ptr(),
                selected: 0,
                anim_scripts: std::ptr::null(),
                anim_free: std::ptr::null(),
                anim_sounds: std::ptr::null(),
                path_preview: 0,
                anim_steps_tile: std::ptr::null(),
                anim_turn_while: std::ptr::null(),
                opt_sound: 0,
                opt_onscreen: 0,
                view_x: 0,
                view_y: 0,
                view_w: 0,
                view_h: 0,
                anim_signal: 0,
                effect_tile: 0,
                supplies: std::ptr::null_mut(),
                equip_skill: std::ptr::null(),
                attach: std::ptr::null(),
                guard_skill: 0,
                ground_items: std::ptr::null_mut(),
                notes: std::ptr::null_mut(),
                move_codes: std::ptr::null_mut(),
                held: std::ptr::null_mut(),
                blast_list: std::ptr::null_mut(),
                listed: std::ptr::null(),
                t2_class: std::ptr::null(),
                enemy_watch: std::ptr::null_mut(),
                text_buf: std::ptr::null_mut(),
                item_buf: std::ptr::null_mut(),
                crate_state: std::ptr::null_mut(),
                crate_shown: std::ptr::null_mut(),
                fixed_items: std::ptr::null(),
                sectors: std::ptr::null_mut(),
                bomb_count: 0,
                scratch: std::ptr::null_mut(),
                team_on_duty: 0,
                purifier: 0,
                safe_opened: 0,
                screen_drawn: 0,
                interrupt_go: 0,
                turn_moves: 0,
                kept_merc: 0,
                next_selected: 0x40,
                quote_slot: 0x40,
                quote_tile: NONE,
                quote_focus: 0,
                quote_delay: 0,
                quote_event: 0,
                opt_half_delay: 0,
                opt_follow: 0,
                opt_reload_msg: 0,
                alone_warned: 0,
                follow_all: 0,
                stop_timer: 0,
                interrupted: 0,
                walk_ap: 0,
                ap_warned: std::ptr::null_mut(),
                splash: std::ptr::null(),
                spotted: 0x40,
                opt_step_text: 0,
                key_shift: 0,
                key_alt: 0,
                opt_move_fx: 0,
                seen_enemies: 0,
                in_flight: 0,
                merc_shown: 0,
                interrupt_turn: 0,
                fx_anims: std::ptr::null(),
                tick_step: 10,
                view_rays: std::ptr::null(),
                obj_block: std::ptr::null(),
                story_finder: 0x40,
                spot_stop: 0,
                itq: std::ptr::null_mut(),
                itq_len: 0,
                bled: std::ptr::null_mut(),
                timed_fx: std::ptr::null_mut(),
                new_round: 0,
                turn_timer: 0,
                turn_timer2: 0,
                shown_slot: 0x40,
                view_tile: NONE as i32,
                focus_slot: 0x40,
                turn_shown: 0,
                merc_to_show: 0x40,
                view_hold: 0,
                weather_tire: 0,
                merc_tire: 0,
                round_lock: 0,
                round_lock2: 0,
                handed_over: 0,
                turn_flag: 0,
                interrupter: 0x40,
                speaker: 0x40,
                speech_wait: 0,
                stage: 0,
                redraw_next: 0,
                redraw_pending: 0,
                turn_clock: 0,
                show_timer: 0,
                sector_spoken: std::ptr::null_mut(),
                silencer: std::ptr::null(),
                shot_sound: std::ptr::null(),
                impact_noise: std::ptr::null(),
                shot_range: std::ptr::null(),
                busy_timer: 0,
                replay_m: 0,
                first_hit: 0,
                fx_id: 0,
                dmg_text: std::ptr::null_mut(),
                marked_slot: 0x40,
                knockdown: 0,
                focus_last: 0,
                hit_scale: 0,
                dead_mercs: 0,
                dead_allies: 0,
                dead_npc: 0,
                enemy_deaths: 0,
                squad_lost: 0,
                last_killer: 0x40,
                posture: std::ptr::null(),
                window: self.window.as_ptr(),
                attack_sound: std::ptr::null(),
                diff_mod: std::ptr::null(),
                key_ctrl: 0,
                fast_timer: 0,
                marks_shown: 0,
                marks_n: 0,
                marks: std::ptr::null_mut(),
                opt_path_marks: 0,
                sees_slot: 0x40,
                preview_slot: 0x40,
                ripple_timer: 0,
                ripple_tile: 0,
                ambient_t1: 0,
                ambient_t2: 0,
                ambient_count: 0,
                opt_ambient: 0,
                time_compress: 0,
                enemies_warned: 0,
                leave_reason: 0,
                fuse_beep_timer: 0,
                fuse_beep: 0,
                turn_tick: 0,
                quit_tactical: 0,
                inv_cursor: std::ptr::null_mut(),
                inv_swap: std::ptr::null_mut(),
                inv_picked: std::ptr::null_mut(),
                inv_give: std::ptr::null_mut(),
                item_rects: std::ptr::null(),
                slot_rects: std::ptr::null(),
                vest_owner: 0x40,
                mouse_x: 0,
                mouse_y: 0,
                mouse_buttons: 0,
                key_flags: 0,
                tip_item: 0,
                face_left: 0,
                cursor_drop: 0,
                drop_answer: 0,
                panel_dy: 0,
                voice_test: 0,
                accounts: std::ptr::null_mut(),
                prev_balance: 0,
                sector_order: std::ptr::null_mut(),
                profiles: std::ptr::null_mut(),
                stash_counts: std::ptr::null_mut(),
                stat_progress: std::ptr::null_mut(),
                greed: std::ptr::null(),
                stat_changed: std::ptr::null_mut(),
                duty7_merc: 0x40,
                sector_replay: std::ptr::null_mut(),
                guide_queue: std::ptr::null_mut(),
                clock_minute: 0,
                clock_hour: 7,
                day_hours: 0,
                day_minutes: 0,
                day_bar: 0,
                hard_day: 0,
                night_warned: 0,
                guard_eta: std::ptr::null_mut(),
                guard_rec: std::ptr::null_mut(),
                guides_hired: 0,
                guide_wait: 0,
                idle_day: 0,
                enemy_counter: 0,
                start_trees: 0,
                start_workable: 0,
                start_tapped: 0,
                start_sectors: 0,
                start_cap: 0,
                start_plants: 0,
                item_told: std::ptr::null_mut(),
                bonus_due: 0,
                bonus: 0,
                blaster: 0x40,
                gas_clouds: std::ptr::null_mut(),
                tileset: 0,
                no_break: std::ptr::null(),
                walter_said: std::ptr::null_mut(),
                walter_next: std::ptr::null_mut(),
                walter_sector: 99,
                strip_box: 0,
                opt_replays: 0,
                replay_carry: 0,
                opt_confirm_move: 0,
                detector_slot: 0xFF,
                detector_tile: -1,
            };
            let h = Ja1Host {
                ctx: &mut *self.fake as *mut Fake as *mut c_void,
                random: Some(f_random),
                call: Some(f_call),
                // ops 6 direction, 7 tile_dist, 53 stop_anim stay scripted in these tests (library ops since the
                // soldier_update.md Small ops; tested in update.rs).
                host_ops: self.host_ops | 1 << op::DIRECTION | 1 << op::TILE_DIST | 1 << op::STOP_ANIM,
            };
            f(&mut w, &h)
        }
    }

    #[test]
    fn calm_idles_unless_random10_is_0() {
        let mut e = Env::new();
        e.fake.rnd = vec![3];
        e.set(40, f::AI_TARGET, 7);
        assert_eq!(e.run(|w, h| ja1_ai_calm_action(w, h, 40)), 0);
        assert_eq!(e.fake.log, vec![(0, vec![10]), (op::IDLE, vec![40])]);
        assert_eq!(e.get16(40, f::AI_TARGET), NONE);
        // 0 goes on; energy 0 then stops at step 3 with no more calls.
        let mut e = Env::new();
        e.fake.rnd = vec![0];
        assert_eq!(e.run(|w, h| ja1_ai_calm_action(w, h, 40)), 0);
        assert_eq!(e.fake.log, vec![(0, vec![10])]);
    }

    #[test]
    fn calm_patrol_walk() {
        let mut e = Env::new();
        e.set(40, f::ENERGY, 100);
        e.set(40, f::HP, 50);
        e.set(40, f::HP_MAX, 50);
        e.set(40, f::ORDERS, 2); // +25
        e.set(40, f::ATTITUDE, 5); // +10 -> chance 60
        e.set(40, f::B1A8, 1);
        e.fake.rnd = vec![0, 59];
        e.fake.ret.insert(op::PATROL_TILE, 123);
        assert_eq!(e.run(|w, h| ja1_ai_calm_action(w, h, 40)), 2);
        assert_eq!(e.fake.log, vec![(0, vec![10]), (0, vec![100]), (op::PATROL_TILE, vec![40])]);
        assert_eq!(e.get16(40, f::AI_TARGET), 123);
        assert_eq!(e.get(40, f::B1A8), 0);
    }

    #[test]
    fn type2_ends_turn() {
        let mut e = Env::new();
        e.set(9, f::AI_TYPE, 2);
        e.run(|w, h| ja1_ai_tick(w, h, 9));
        assert_eq!(e.get(9, f::TURN_DONE), 1);
        assert!(e.fake.log.is_empty());
        e.set(3, f::AI_TYPE, 2);
        e.run(|w, h| ja1_ai_tick(w, h, 3));
        assert_eq!(e.get(3, f::TURN_DONE), 0);
    }

    #[test]
    fn ap_cost_table() {
        let mut e = Env::new();
        let cases: [(u8, u8, i32); 9] =
            [(1, 1, 1), (1, 0, 0), (6, 5, 1), (6, 4, 0), (7, 4, 0), (9, 2, 1), (10, 1, 0), (0, 0, 1), (1, 0xFF, 0)];
        for (code, ap, want) in cases {
            e.set(40, f::AI_ACTION, code);
            e.set(40, f::AP_LEFT, ap);
            assert_eq!(e.run(|w, h| ja1_ai_action_affordable(w, h, 40)), want, "code {code} ap {ap}");
        }
        assert!(e.fake.log.is_empty());
        e.set(40, f::AI_ACTION, 2);
        e.set(40, f::AP_LEFT, 0);
        e.fake.ret.insert(op::MOVE_AP, 0x1FF); // low byte -1
        assert_eq!(e.run(|w, h| ja1_ai_action_affordable(w, h, 40)), 1);
        e.fake.log.clear();
        e.set(40, f::AI_ACTION, 11);
        e.set(40, f::AI_TARGET, 0x10);
        e.set(40, f::AP_LEFT, 8);
        e.fake.ret.insert(op::ACTION_AP, 0x109); // low byte 9 > 8
        assert_eq!(e.run(|w, h| ja1_ai_action_affordable(w, h, 40)), 0);
        assert_eq!(e.fake.log, vec![(op::ACTION_AP, vec![40, 0x10, 1])]);
    }

    #[test]
    fn alert_enters_combat() {
        let mut e = Env::new();
        e.sectors[1] = 3;
        e.set(9, f::AI_TYPE, 0);
        e.set(9, f::ORDERS, 1);
        e.run(|w, h| ja1_ai_update_alert(w, h, 9));
        assert_eq!(e.get(9, f::ALERT), 2);
        assert_eq!(e.get(9, f::ORDERS), 2);
        assert_eq!(e.get(9, f::RETHINK), 1);
        assert!(e.fake.log.is_empty());
    }

    #[test]
    fn start_walk_stopped_short() {
        let mut e = Env::new();
        e.set(40, f::AI_ACTION, 2);
        e.set(40, f::AI_TARGET, 0x20);
        assert_eq!(e.run(|w, h| ja1_ai_start_action(w, h, 40)), 0);
        assert_eq!(e.fake.log, vec![(op::WALK_TO, vec![40, 0x20])]);
        assert_eq!(e.get16(40, f::WALK_FAIL_TILE), 0x20);
        assert_eq!(e.get16(40, f::AI_TARGET), NONE);
        assert_eq!(e.get(40, f::RETHINK), 1);
    }

    #[test]
    fn c_layout() {
        assert_eq!(std::mem::size_of::<Ja1World>(), 1152); // gcc sizeof on x86-64
        assert_eq!(std::mem::offset_of!(Ja1World, walter_said), 1128);
        assert_eq!(std::mem::offset_of!(Ja1World, walter_sector), 1144);
        assert_eq!(std::mem::offset_of!(Ja1World, strip_box), 1145);
        assert_eq!(std::mem::offset_of!(Ja1World, start_trees), 1060);
        assert_eq!(std::mem::offset_of!(Ja1World, start_plants), 1080);
        assert_eq!(std::mem::offset_of!(Ja1World, item_told), 1088);
        assert_eq!(std::mem::offset_of!(Ja1World, bonus_due), 1096);
        assert_eq!(std::mem::offset_of!(Ja1World, bonus), 1098);
        assert_eq!(std::mem::offset_of!(Ja1World, gas_clouds), 1104);
        assert_eq!(std::mem::offset_of!(Ja1World, no_break), 1120);
        assert_eq!(std::mem::offset_of!(Ja1World, guides_hired), 1056);
        assert_eq!(std::mem::offset_of!(Ja1World, guide_wait), 1057);
        assert_eq!(std::mem::offset_of!(Ja1World, idle_day), 1058);
        assert_eq!(std::mem::offset_of!(Ja1World, enemy_counter), 1059);
        assert_eq!(std::mem::offset_of!(Ja1World, clock_minute), 1024);
        assert_eq!(std::mem::offset_of!(Ja1World, day_hours), 1026);
        assert_eq!(std::mem::offset_of!(Ja1World, day_minutes), 1028);
        assert_eq!(std::mem::offset_of!(Ja1World, day_bar), 1032);
        assert_eq!(std::mem::offset_of!(Ja1World, night_warned), 1037);
        assert_eq!(std::mem::offset_of!(Ja1World, guard_eta), 1040);
        assert_eq!(std::mem::offset_of!(Ja1World, guard_rec), 1048);
        assert_eq!(std::mem::offset_of!(Ja1World, profiles), 960);
        assert_eq!(std::mem::offset_of!(Ja1World, stash_counts), 968);
        assert_eq!(std::mem::offset_of!(Ja1World, stat_progress), 976);
        assert_eq!(std::mem::offset_of!(Ja1World, greed), 984);
        assert_eq!(std::mem::offset_of!(Ja1World, stat_changed), 992);
        assert_eq!(std::mem::offset_of!(Ja1World, duty7_merc), 1000);
        assert_eq!(std::mem::offset_of!(Ja1World, sector_replay), 1008);
        assert_eq!(std::mem::offset_of!(Ja1World, guide_queue), 1016);
        assert_eq!(std::mem::offset_of!(Ja1World, accounts), 936);
        assert_eq!(std::mem::offset_of!(Ja1World, prev_balance), 944);
        assert_eq!(std::mem::offset_of!(Ja1World, sector_order), 952);
        assert_eq!(std::mem::offset_of!(Ja1World, inv_cursor), 856);
        assert_eq!(std::mem::offset_of!(Ja1World, item_rects), 888);
        assert_eq!(std::mem::offset_of!(Ja1World, vest_owner), 904);
        assert_eq!(std::mem::offset_of!(Ja1World, mouse_x), 908);
        assert_eq!(std::mem::offset_of!(Ja1World, mouse_buttons), 916);
        assert_eq!(std::mem::offset_of!(Ja1World, key_flags), 918);
        assert_eq!(std::mem::offset_of!(Ja1World, tip_item), 920);
        assert_eq!(std::mem::offset_of!(Ja1World, drop_answer), 924);
        assert_eq!(std::mem::offset_of!(Ja1World, panel_dy), 928);
        assert_eq!(std::mem::offset_of!(Ja1World, voice_test), 932);
        assert_eq!(std::mem::offset_of!(Ja1World, quit_tactical), 848);
        assert_eq!(std::mem::offset_of!(Ja1World, ripple_timer), 812);
        assert_eq!(std::mem::offset_of!(Ja1World, ambient_count), 828);
        assert_eq!(std::mem::offset_of!(Ja1World, leave_reason), 832);
        assert_eq!(std::mem::offset_of!(Ja1World, fuse_beep_timer), 836);
        assert_eq!(std::mem::offset_of!(Ja1World, fuse_beep), 840);
        assert_eq!(std::mem::offset_of!(Ja1World, turn_tick), 844);
        assert_eq!(std::mem::offset_of!(Ja1World, marks_shown), 792);
        assert_eq!(std::mem::offset_of!(Ja1World, marks_n), 796);
        assert_eq!(std::mem::offset_of!(Ja1World, marks), 800);
        assert_eq!(std::mem::offset_of!(Ja1World, opt_path_marks), 808);
        assert_eq!(std::mem::offset_of!(Ja1World, sees_slot), 809);
        assert_eq!(std::mem::offset_of!(Ja1World, preview_slot), 810);
        assert_eq!(std::mem::offset_of!(Ja1World, key_ctrl), 784);
        assert_eq!(std::mem::offset_of!(Ja1World, fast_timer), 788);
        assert_eq!(std::mem::offset_of!(Ja1World, posture), 752);
        assert_eq!(std::mem::offset_of!(Ja1World, diff_mod), 776);
        assert_eq!(std::mem::offset_of!(Ja1World, dead_mercs), 732);
        assert_eq!(std::mem::offset_of!(Ja1World, enemy_deaths), 744);
        assert_eq!(std::mem::offset_of!(Ja1World, squad_lost), 748);
        assert_eq!(std::mem::offset_of!(Ja1World, last_killer), 749);
        assert_eq!(std::mem::offset_of!(Ja1World, dmg_text), 720);
        assert_eq!(std::mem::offset_of!(Ja1World, marked_slot), 728);
        assert_eq!(std::mem::offset_of!(Ja1World, hit_scale), 731);
        assert_eq!(std::mem::offset_of!(Ja1World, silencer), 680);
        assert_eq!(std::mem::offset_of!(Ja1World, shot_range), 704);
        assert_eq!(std::mem::offset_of!(Ja1World, busy_timer), 712);
        assert_eq!(std::mem::offset_of!(Ja1World, replay_m), 716);
        assert_eq!(std::mem::offset_of!(Ja1World, fx_id), 718);
        assert_eq!(std::mem::offset_of!(Ja1World, round_lock), 649);
        assert_eq!(std::mem::offset_of!(Ja1World, redraw_next), 657);
        assert_eq!(std::mem::offset_of!(Ja1World, redraw_pending), 660);
        assert_eq!(std::mem::offset_of!(Ja1World, show_timer), 668);
        assert_eq!(std::mem::offset_of!(Ja1World, sector_spoken), 672);
        assert_eq!(std::mem::offset_of!(Ja1World, weather_tire), 644);
        assert_eq!(std::mem::offset_of!(Ja1World, merc_tire), 648);
        assert_eq!(std::mem::offset_of!(Ja1World, itq), 592);
        assert_eq!(std::mem::offset_of!(Ja1World, new_round), 624);
        assert_eq!(std::mem::offset_of!(Ja1World, shown_slot), 632);
        assert_eq!(std::mem::offset_of!(Ja1World, view_hold), 643);
        assert_eq!(std::mem::offset_of!(Ja1World, view_rays), 568);
        assert_eq!(std::mem::offset_of!(Ja1World, obj_block), 576);
        assert_eq!(std::mem::offset_of!(Ja1World, story_finder), 584);
        assert_eq!(std::mem::offset_of!(Ja1World, spot_stop), 585);
        assert_eq!(std::mem::offset_of!(Ja1World, key_shift), 541);
        assert_eq!(std::mem::offset_of!(Ja1World, seen_enemies), 544);
        assert_eq!(std::mem::offset_of!(Ja1World, interrupt_turn), 548);
        assert_eq!(std::mem::offset_of!(Ja1World, fx_anims), 552);
        assert_eq!(std::mem::offset_of!(Ja1World, tick_step), 560);
        assert_eq!(std::mem::offset_of!(Ja1World, screen_drawn), 486);
        assert_eq!(std::mem::offset_of!(Ja1World, quote_tile), 492);
        assert_eq!(std::mem::offset_of!(Ja1World, follow_all), 501);
        assert_eq!(std::mem::offset_of!(Ja1World, stop_timer), 504);
        assert_eq!(std::mem::offset_of!(Ja1World, interrupted), 508);
        assert_eq!(std::mem::offset_of!(Ja1World, walk_ap), 512);
        assert_eq!(std::mem::offset_of!(Ja1World, ap_warned), 520);
        assert_eq!(std::mem::offset_of!(Ja1World, splash), 528);
        assert_eq!(std::mem::offset_of!(Ja1World, spotted), 536);
        assert_eq!(std::mem::offset_of!(Ja1World, opt_step_text), 540);
        assert_eq!(std::mem::offset_of!(Ja1World, text_buf), 416);
        assert_eq!(std::mem::offset_of!(Ja1World, crate_shown), 440);
        assert_eq!(std::mem::offset_of!(Ja1World, fixed_items), 448);
        assert_eq!(std::mem::offset_of!(Ja1World, sectors), 456);
        assert_eq!(std::mem::offset_of!(Ja1World, bomb_count), 464);
        assert_eq!(std::mem::offset_of!(Ja1World, scratch), 472);
        assert_eq!(std::mem::offset_of!(Ja1World, team_on_duty), 480);
        assert_eq!(std::mem::offset_of!(Ja1World, purifier), 484);
        assert_eq!(std::mem::offset_of!(Ja1World, safe_opened), 485);
        assert_eq!(std::mem::offset_of!(Ja1World, t2_class), 400);
        assert_eq!(std::mem::offset_of!(Ja1World, enemy_watch), 408);
        assert_eq!(std::mem::offset_of!(Ja1World, guard_skill), 344);
        assert_eq!(std::mem::offset_of!(Ja1World, ground_items), 352);
        assert_eq!(std::mem::offset_of!(Ja1World, listed), 392);
        assert_eq!(std::mem::size_of::<Ja1Host>(), 32);
    }

    #[test]
    fn bad_input_does_not_panic() {
        let mut e = Env::new();
        for slot in [-1, 48, 1000] {
            e.run(|w, h| ja1_ai_tick(w, h, slot));
            assert_eq!(e.run(|w, h| ja1_ai_choose_action(w, h, slot, 7)), 7);
        }
        assert_eq!(ja1_ai_start_action(std::ptr::null_mut(), std::ptr::null(), 9), 0);
        e.set(40, f::ANIM_IDX, 0xFF);
        e.set(40, f::TILE, 0xFF);
        e.set(40, f::TILE + 1, 0xFF);
        e.set(40, f::AI_ACTION, 14);
        e.set(40, f::ALERT, 3);
        e.set(40, f::AP_LEFT, 9);
        e.fake.ret.insert(op::ATTACK_READY, 1);
        e.items[2] = KIND_GUN;
        e.run(|w, h| ja1_ai_tick(w, h, 40));
        e.run(|w, h| ja1_ai_engaged_action(w, h, 40));
        e.run(|w, h| ja1_ai_start_action(w, h, 40));
        e.host_ops = 0;
        for slot in [0usize, 9, 20, 40, 47] {
            e.set(slot, f::TILE, 0xFF);
            e.set(slot, f::TILE + 1, 0x7F);
            e.set(slot, f::AI_TYPE, slot as u8 % 6);
            e.set(slot, 0xD4, 0xFF); // pathLen 0x7FFF: reads past the paths of this slot
            e.set(slot, 0xD5, 0x7F);
            e.set(slot, f::HOME_TILE, 0x00);
            e.set(slot, f::HOME_TILE + 1, 0x80);
            let s = slot as i32;
            e.fake.ret.insert(op::TILE_DIST, 0);
            e.fake.ret.insert(op::FIND_PATH, 1);
            e.run(|w, h| {
                ja1_ai_noise_tile(w, h, s, std::ptr::null_mut());
                ja1_ai_find_dry_tile(w, h, s);
                ja1_ai_patrol_tile(w, h, s);
                ja1_ai_buddy_tile(w, h, s);
                ja1_ai_news_value(w, h, s);
                ja1_ai_approach_tile(w, h, s, -1);
                ja1_ai_ally_call_tile(w, h, s);
                ja1_ai_can_stand_at(w, h, s, 40000);
                ja1_ai_advance_tile(w, h, s, 1);
                ja1_ai_target_tile(w, h, s);
            });
        }
    }

    // ---------------- slice 2b: search procedures ----------------

    /// A soldier at `tile` on an empty floor (t1 class 0 = standable everywhere).
    fn floor(slot: usize, tile: u16) -> Env {
        let mut e = Env::new();
        // fire_line (42), action_ap (17) and shot_ap (45) are scripted in these tests; the line-of-fire tests
        // clear the bits. find_path (41) and path_ap (40) are scripted too.
        e.host_ops = 1 << op::FIRE_LINE | 1 << op::ACTION_AP | 1 << op::SHOT_AP | 1 << op::FIND_PATH | 1 << op::PATH_AP
            | 1 << op::CHANCE_TO_HIT | 1 << op::HIT_TEST // (library ops 46, 48 since shooting.md batch 5: scripted here)
            | 1 << op::ATTACK_READY | 1 << op::REACH_AP | 1 << op::CLICK; // (library ops 15, 14, 30 since click.md)
        e.set16(slot, f::TILE, tile);
        e.set16(slot, f::WALK_FAIL_TILE, NONE);
        e.set16(slot, f::HOME_TILE, NONE);
        e.set16(slot, 0x122, NONE);
        e
    }

    #[test]
    fn can_stand_at_steps() {
        let mut e = floor(40, 100);
        e.fake.ret.insert(op::FIND_PATH, 1);
        assert_eq!(e.run(|w, h| ja1_ai_can_stand_at(w, h, 40, 200)), 1);
        assert_eq!(e.fake.log, vec![(op::FIND_PATH, vec![40, 200, 0])]);
        // Own tile: 0, no host call.
        e.fake.log.clear();
        assert_eq!(e.run(|w, h| ja1_ai_can_stand_at(w, h, 40, 100)), 0);
        assert!(e.fake.log.is_empty());
        // walkFailTile is tested after the path call.
        e.set16(40, f::WALK_FAIL_TILE, 200);
        assert_eq!(e.run(|w, h| ja1_ai_can_stand_at(w, h, 40, 200)), 0);
        assert_eq!(e.fake.log, vec![(op::FIND_PATH, vec![40, 200, 0])]);
        // Water and an occupied tile.
        e.fake.log.clear();
        e.tiles[300 * 8] = 0x6C;
        e.tiles[301 * 8 + 5] = 9;
        assert_eq!(e.run(|w, h| ja1_ai_can_stand_at(w, h, 40, 300)), 0);
        assert_eq!(e.run(|w, h| ja1_ai_can_stand_at(w, h, 40, 301)), 0);
        // A blocking object class: t1 0x3D gives -2.
        e.t1c[0x3D] = 9;
        e.tiles[302 * 8 + 1] = 0x3D;
        assert_eq!(e.run(|w, h| ja1_ai_can_stand_at(w, h, 40, 302)), 0);
        assert!(e.fake.log.is_empty());
    }

    /// Ledger row c2aea50:ja1logic:3750: library op 3 (FindDryTile?) from the AI's own calls (water and gas moves,
    /// AiThink) runs the port's search when its host_ops bit is clear: same tile as the direct entry point.
    #[test]
    fn library_op_3_runs_the_dry_tile_search() {
        let mut e = floor(40, 100);
        e.fake.ret.insert(op::PATH_AP, 5);
        let direct = e.run(|w, h| ja1_ai_find_dry_tile(w, h, 40));
        assert_ne!(direct, NONE as i32);
        e.fake.log.clear();
        let via_op = e.run(|w, h| Ai::new(w, h, 40).unwrap().tile_call(op::FIND_DRY_TILE, &[40]));
        assert_eq!(via_op as i32, direct);
        assert!(e.fake.log.iter().all(|(o, _)| *o != op::FIND_DRY_TILE));
    }

    #[test]
    fn host_ops_bit_sends_the_op_to_the_host() {
        let mut e = floor(40, 100);
        e.fake.ret.insert(op::FIND_PATH, 1);
        e.fake.ret.insert(op::CAN_STAND_AT, 0);
        e.host_ops = 1 << op::CAN_STAND_AT | 1 << op::FIRE_LINE;
        e.fake.rnd = vec![0; 10];
        // Patrol with leash 0 (orders 5): boxed, post NONE; can_stand_at goes to the host 10 times.
        e.set(40, f::ORDERS, 5);
        let t = e.run(|w, h| ja1_ai_patrol_tile(w, h, 40));
        assert_eq!(t, NONE as i32);
        let stands = e.fake.log.iter().filter(|c| c.0 == op::CAN_STAND_AT).count();
        assert_eq!(stands, 10);
        assert!(e.fake.log.iter().all(|c| c.0 != op::FIND_PATH));
        // Without the bit the library runs its own can_stand_at (find_path calls instead).
        e.host_ops = 0;
        e.fake.log.clear();
        e.fake.rnd = vec![0, 0];
        let t = e.run(|w, h| ja1_ai_patrol_tile(w, h, 40));
        // post = 3137: column 1, row 56; leash 0: wide = high = 1; t = 0 + 3137 + 0 -> outside the map: 0.
        assert_eq!(t, NONE as i32);
        assert!(e.fake.log.iter().all(|c| c.0 != op::CAN_STAND_AT));
    }

    #[test]
    fn patrol_boxed_draws() {
        let mut e = floor(40, 100);
        e.fake.ret.insert(op::FIND_PATH, 1);
        e.set(40, f::ORDERS, 1); // leash 5
        e.set16(40, f::HOME_TILE, 2 * 56 + 3); // col 3, row 2: left 3, right 5, top 2, bottom 5
        e.fake.rnd = vec![4, 6];
        let t = e.run(|w, h| ja1_ai_patrol_tile(w, h, 40));
        assert_eq!(t, (4 - 3) + 115 + (6 - 2) * 56);
        assert_eq!(e.fake.log[0], (0, vec![9]));
        assert_eq!(e.fake.log[1], (0, vec![8]));
        assert_eq!(e.fake.log[2], (op::FIND_PATH, vec![40, t, 0]));
    }

    #[test]
    fn decision_uses_library_patrol() {
        // The calm decision's patrol step now runs the library's patrol_tile.
        let mut e = floor(40, 100);
        e.set(40, f::ENERGY, 100);
        e.set(40, f::HP, 50);
        e.set(40, f::HP_MAX, 50);
        e.set(40, f::B1D7, 1); // forced: no random(10), no roll
        e.set(40, f::ORDERS, 3); // leash 99: not boxed
        e.fake.ret.insert(op::FIND_PATH, 1);
        e.fake.rnd = vec![500];
        assert_eq!(e.run(|w, h| ja1_ai_calm_action(w, h, 40)), 2);
        assert_eq!(e.fake.log, vec![(0, vec![0xC40]), (op::FIND_PATH, vec![40, 500, 0])]);
        assert_eq!(e.get16(40, f::AI_TARGET), 500);
    }

    #[test]
    fn noise_tile_offers() {
        let mut e = floor(40, 100);
        // Opponent slot 3: alive, heard (-2) at last-seen 700.
        e.set(3, f::IN_CUR_SECTOR, 1);
        e.set(3, f::IN_PLAY, 1);
        e.set(3, f::HP, 50);
        e.set(40, 0x13A + 3, 0xFE);
        e.last_e[3 * 2..3 * 2 + 2].copy_from_slice(&700u16.to_le_bytes());
        e.fake.ret.insert(op::TILE_DIST, 0x105); // low byte 5 -> v = -10
        let mut loud = 0u16;
        let t = e.run(|w, h| ja1_ai_noise_tile(w, h, 40, &mut loud));
        assert_eq!(t, 700);
        assert_eq!(loud as i16, -10);
        assert_eq!(e.fake.log, vec![(op::TILE_DIST, vec![100, 700])]);
        // Own call tile at the own tile is cleared.
        e.set16(40, 0x122, 100);
        e.set(40, 0x1C0, 7);
        e.run(|w, h| ja1_ai_noise_tile(w, h, 40, std::ptr::null_mut()));
        assert_eq!(e.get16(40, 0x122), NONE);
        assert_eq!(e.get(40, 0x1C0), 0);
    }

    #[test]
    fn news_value_sums_freshness() {
        let mut e = floor(40, 100);
        e.set(40, 0x1C0, 9);
        e.calls[6] = 4;
        e.fresher[1152] = 2; // fresher(0, 0) = 2 for each of 40 opponents
        assert_eq!(e.run(|w, h| ja1_ai_news_value(w, h, 40)), ((9 - 4 + 80) as u8) as i32);
        assert!(e.fake.log.is_empty());
    }

    #[test]
    fn target_tile_nearest_known() {
        let mut e = floor(40, 0);
        for (slot, tile) in [(1usize, 56u16 * 10), (2, 3)] {
            e.set(slot, f::IN_CUR_SECTOR, 1);
            e.set(slot, f::IN_PLAY, 1);
            e.set(slot, f::HP, 1);
            e.knowledge[slot] = 2;
            e.set16(slot, 0x108, tile);
        }
        assert_eq!(e.run(|w, h| ja1_ai_target_tile(w, h, 40)), 3);
    }

    fn fighter(e: &mut Env, slot: usize) {
        e.set(slot, f::IN_CUR_SECTOR, 1);
        e.set(slot, f::IN_PLAY, 1);
        e.set(slot, f::HP, 50);
        e.set(slot, f::HP_MAX, 50);
        e.set(slot, f::ENERGY, 100);
        e.set(slot, 0x192, 2); // level
        e.set(slot, 0x18B, 50); // agility
        e.set(slot, 0x18C, 50); // dexterity
        e.set(slot, 0x191, 50); // marksmanship
        e.set(slot, f::AP_LEFT, 10);
        e.set(slot, 0x17A, slot as u8);
    }

    #[test]
    fn soldier_power_steps() {
        let mut e = floor(3, 100);
        fighter(&mut e, 3);
        // Max AP 11, + 10/2 + 50/5 - 50/10 = 21; x level 2.
        assert_eq!(e.run(|w, h| ja1_ai_soldier_power(w, h, 3, NONE as i32, 1)), 42);
        assert!(e.fake.log.is_empty());
        // Last target tile: + 21/10, no host call.
        e.set16(3, f::LAST_TARGET_TILE, 200);
        assert_eq!(e.run(|w, h| ja1_ai_soldier_power(w, h, 3, 200, 0)), 46);
        assert!(e.fake.log.is_empty());
        // Facing the tile: + 21/20; then fire line 50 %.
        e.set(3, f::FACING, 4);
        e.fake.ret.insert(op::DIRECTION, 4);
        e.fake.ret.insert(op::FIRE_LINE, 50);
        assert_eq!(e.run(|w, h| ja1_ai_soldier_power(w, h, 3, 300, 1)), 22);
        assert_eq!(e.fake.log, vec![(op::DIRECTION, vec![709, 19, 325, 75]), (op::FIRE_LINE, vec![3, 300, 1])]);
        // Wounded below 15: divided by 19 - health; not in play: -999.
        e.fake.log.clear();
        e.set(3, f::HP, 10);
        // Max AP: 11 - 11*2*(20+40)/150 = 11 - 8 = 3 -> 8; v = 8 + 5 + 10 - 9 = 14, x2 = 28, / 9 = 3.
        assert_eq!(e.run(|w, h| ja1_ai_soldier_power(w, h, 3, NONE as i32, 0)), 3);
        e.set(3, f::IN_PLAY, 0);
        assert_eq!(e.run(|w, h| ja1_ai_soldier_power(w, h, 3, NONE as i32, 0)), -999);
    }

    #[test]
    fn situation_score_alone() {
        let mut e = floor(40, 100);
        fighter(&mut e, 40);
        e.set(40, f::ENERGY, 0);
        e.host_ops = 1 << op::SECTOR_VALUE; // scripted: returns 3137
        // ratio 500 -> 4; sector value 3137 > 50 -> 5; attitude 0 -> 4; energy 0 -> 2; b1C4 0 -> 3.
        assert_eq!(e.run(|w, h| ja1_ai_opp_strength(w, h, 40)), 3);
        assert_eq!(e.fake.log, vec![(op::SECTOR_VALUE, vec![0, 1])]);
    }

    #[test]
    fn situation_score_counts_seen_opponent() {
        let mut e = floor(40, 100);
        fighter(&mut e, 40);
        e.host_ops = 1 << op::SECTOR_VALUE;
        fighter(&mut e, 2); // opponent slot 2, seen (+0x13A + 2 = 1)
        e.set(2, 0x192, 9); // level 9: power 21 x 9 = 189 (no direction: own tile 0 vs my 100 -> call)
        e.set(40, 0x13A + 2, 1);
        e.set(40, f::ATTITUDE, 3);
        e.fake.ret.insert(op::DIRECTION, 0x100); // never equals facing 0
        e.fake.ret.insert(op::SECTOR_VALUE, 40);
        e.fresher[1152 + 1] = 1; // fresher(0, 1): the sight flag 1 is fresher than knowledge 0 -> lvl 1
        // oppSum = 100 * 189 / 100 = 189; allySum = 42; ratio = 4200 / 189 = 22 -> 0; sector value 40: no
        // change; energy 100 -> +1; health 50: none; b1C4 0 -> +1 = 2.
        assert_eq!(e.run(|w, h| ja1_ai_opp_strength(w, h, 40)), 2);
        assert_eq!(e.fake.log, vec![(op::DIRECTION, vec![5, 5, 709, 19]), (op::SECTOR_VALUE, vec![0, 1])]);
        // An unseen, unknown opponent is skipped unless remembered (then weight 50).
        e.set(40, 0x13A + 2, 0);
        e.fake.log.clear();
        assert_eq!(e.run(|w, h| ja1_ai_opp_strength(w, h, 40)), 4); // ratio 500 -> 4, +2 -> clamped
        assert_eq!(e.fake.log, vec![(op::SECTOR_VALUE, vec![0, 1])]);
        e.rem_e[2] = 1;
        e.fake.log.clear();
        // lvl 0: oppSum = 50 * 189 / 100 = 94; ratio = 4200 / 94 = 44 -> 1; +2 = 3.
        let s = e.run(|w, h| ja1_ai_opp_strength(w, h, 40));
        assert_eq!(e.fake.log[0].0, op::DIRECTION);
        assert_eq!(s, 3);
    }

    #[test]
    fn opp_strength_is_a_library_op() {
        let mut e = floor(40, 100);
        fighter(&mut e, 40);
        e.set(40, f::ENERGY, 0);
        e.host_ops = 1 << op::SECTOR_VALUE; // scripted: returns 3137
        assert_eq!(e.run(|w, h| run(w, h, 40, 0, |a| a.opp_strength())), 3);
        assert_eq!(e.fake.log, vec![(op::SECTOR_VALUE, vec![0, 1])]);
        e.fake.log.clear();
        e.host_ops = 1 << op::OPP_STRENGTH;
        e.fake.ret.insert(op::OPP_STRENGTH, 0x102);
        assert_eq!(e.run(|w, h| run(w, h, 40, 0, |a| a.opp_strength())), 2);
        assert_eq!(e.fake.log, vec![(op::OPP_STRENGTH, vec![40])]);
    }

    #[test]
    fn connected_home_library() {
        let mut e = Env::new();
        let ch = |e: &mut Env, c: i32| e.run(|w, _| home::ja1_connected_home(w, std::ptr::null(), c));
        assert_eq!(ch(&mut e, 59), 1);
        assert_eq!(ch(&mut e, 60), 0);
        assert_eq!(ch(&mut e, 0x13B), 1); // low byte 59
        assert_eq!(ch(&mut e, 49), 0); // unowned start
        // Isolated owned sector.
        let mut e = Env::new();
        e.sectors[22 * 9] = 1;
        assert_eq!(ch(&mut e, 22), 0);
        // Straight chain 49 -> 59 (south).
        let mut e = Env::new();
        e.sectors[49 * 9] = 1;
        e.sectors[59 * 9] = 1;
        assert_eq!(ch(&mut e, 49), 1);
        // Chain along row 5: 55..59.
        let mut e = Env::new();
        for n in 55..=59 {
            e.sectors[n * 9] = 1;
        }
        assert_eq!(ch(&mut e, 55), 1);
        // Gap at 57.
        e.sectors[57 * 9] = 0;
        assert_eq!(ch(&mut e, 55), 0);
    }

    #[test]
    fn sector_value_steps() {
        let mut e = Env::new();
        e.host_ops |= 1 << op::CONNECTED_HOME;
        e.fake.ret.insert(op::CONNECTED_HOME, 1);
        // 30 + connected 5 + four clear sides 4 + sector 5 bonus 20.
        assert_eq!(e.run(|w, h| ja1_ai_sector_value(w, h, 5, 1)), 59);
        assert_eq!(e.fake.log, vec![(op::CONNECTED_HOME, vec![5])]);
        assert_eq!(e.run(|w, h| ja1_ai_sector_value(w, h, 5, 0)), 34);
        // Home: day 10 > homeDay 6 -> + day; day 5 -> never (no host call).
        assert_eq!(e.run(|w, h| ja1_ai_sector_value(w, h, 0x3B, 1)), 49);
        e.day = 5;
        e.fake.log.clear();
        assert_eq!(e.run(|w, h| ja1_ai_sector_value(w, h, 0x3B, 1)), -100);
        assert!(e.fake.log.is_empty());
        // Story condition: 0x11 -> 250; a crate tomorrow and a plant add 25 each.
        e.story[0x09] = 2;
        e.story[0x06] = 2;
        assert_eq!(e.run(|w, h| ja1_ai_sector_value(w, h, 0x11, 1)), 250);
        e.story[0x09] = 0;
        e.crates[4] = 7;
        e.crates[5] = 6;
        e.plants[12 + 4..12 + 8].copy_from_slice(&7i32.to_le_bytes());
        assert_eq!(e.run(|w, h| ja1_ai_sector_value(w, h, 7, 1)), 30 + 5 + 4 + 50);
        // Quest sector 0x0B with mercs there: never.
        e.sectors[0x0B * 9 + 2] = 1;
        e.fake.ret.insert(op::QUEST_CHECK, 1);
        e.fake.log.clear();
        assert_eq!(e.run(|w, h| ja1_ai_sector_value(w, h, 0x0B, 1)), -100);
        assert_eq!(e.fake.log, vec![(op::CONNECTED_HOME, vec![0x0B]), (op::QUEST_CHECK, vec![0x1C9])]);
    }

    #[test]
    fn situation_score_uses_library_sector_value() {
        let mut e = floor(40, 100);
        fighter(&mut e, 40);
        e.set(40, f::ENERGY, 0);
        e.host_ops |= 1 << op::CONNECTED_HOME;
        e.fake.ret.insert(op::CONNECTED_HOME, 0);
        // Sector 0: 30 + 4 = 34 < 35 -> s - 1: 4 - 1 - 1 (attitude 0) - 2 (energy 0) + 1 = 1.
        assert_eq!(e.run(|w, h| ja1_ai_opp_strength(w, h, 40)), 1);
        assert_eq!(e.fake.log, vec![(op::CONNECTED_HOME, vec![0])]);
    }

    /// S (slot 40) at the middle of the map, opponent slot 2 known (knowledge 1) at 3 tiles east.
    fn retreat_env() -> Env {
        let my = 28 * 56 + 28;
        let mut e = floor(40, my);
        e.host_ops = 1 << op::CAN_STAND_AT | 1 << op::FIRE_LINE;
        fighter(&mut e, 40);
        fighter(&mut e, 2);
        e.set16(40, f::X2, 28 * 16 + 5);
        e.set16(40, f::Y2, 28 * 14 + 5);
        e.knowledge[2] = 1;
        e.set16(2, 0x108, my + 3);
        e.fake.ret.insert(op::CAN_STAND_AT, 1);
        e.fake.ret.insert(op::PATH_AP, 5);
        e.fake.ret.insert(op::DIRECTION, 0x100);
        e
    }

    #[test]
    fn retreat_tile_farthest() {
        let mut e = retreat_env();
        // near = 45; the first candidate at the far corner (dx -3, dy -3) gives 100.
        assert_eq!(e.run(|w, h| ja1_ai_retreat_tile(w, h, 40)), 1596 - 3 - 3 * 56);
        assert_eq!(e.fake.log[0].0, op::DIRECTION);
        assert_eq!(e.fake.log.iter().filter(|c| c.0 == op::CAN_STAND_AT).count(), 49);
        // Nobody known: NONE, no calls.
        e.knowledge[2] = 0;
        e.fake.log.clear();
        assert_eq!(e.run(|w, h| ja1_ai_retreat_tile(w, h, 40)), NONE as i32);
        assert!(e.fake.log.is_empty());
    }

    #[test]
    fn search_tile_moves_records_around_fire_line() {
        let mut e = retreat_env();
        e.set16(2, f::TILE, 7);
        e.set16(2, f::X2, 1);
        e.set16(2, f::Y2, 2);
        e.set(40, f::ORDERS, 3); // leash 99: no tile_dist
        e.fake.ret.insert(op::FIRE_LINE, 0);
        e.fake.peek = e.soldiers.as_ptr() as usize;
        assert_eq!(e.run(|w, h| ja1_ai_search_tile(w, h, 40, 0)), NONE as i32);
        // First position score: O moved to 1599 during both fire_line calls, then restored.
        let t = 1599u16;
        let want = (t, ((t % 56) * 16 + 5) as u16, ((t / 56) * 14 + 5) as u16);
        assert_eq!(&e.fake.seen[..2], &[want, want]);
        assert_eq!((e.get16(2, f::TILE), e.get16(2, f::X2), e.get16(2, f::Y2)), (7, 1, 2));
        let fl: Vec<_> = e.fake.log.iter().filter(|c| c.0 == op::FIRE_LINE).take(2).cloned().collect();
        assert_eq!(fl, vec![(op::FIRE_LINE, vec![2, 1596, 1]), (op::FIRE_LINE, vec![40, 1599, 1])]);
        // An old tile of NONE keeps the new values.
        e.set16(2, f::TILE, NONE);
        e.run(|w, h| ja1_ai_search_tile(w, h, 40, 0));
        assert_eq!(e.get16(2, f::TILE), 1599);
    }

    /// Runs `f` with the port fixes `mask` (bit n - 1 = Pn), then sets the old ones again.
    fn with_port<T>(mask: u64, f: impl FnOnce() -> T) -> T {
        let _lock = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old = crate::fanfix::port_mask();
        crate::fanfix::port_set(mask);
        let r = f();
        crate::fanfix::port_set(old);
        r
    }

    /// The set_anim (op 52) calls of a walk end of slot 40 with animation `code` on ground byte `ground`.
    fn walk_end_anims(mask: u64, code: u8, ground: u8) -> Vec<Vec<i32>> {
        let mut e = floor(40, 100);
        e.host_ops = op::LIBRARY;
        e.set(40, 0x18A, 90);
        e.set16(40, f::ANIM, code as u16);
        e.set(40, 0x1B2, ground);
        e.set16(40, f::WALK_TARGET, NONE);
        e.set16(40, 0xDC, NONE);
        with_port(mask, || e.run(|w, h| run(w, h, 40, (), |a| a.walk_end(code))));
        e.fake.log.iter().filter(|c| c.0 == op::SET_ANIM).map(|c| c.1.clone()).collect()
    }

    /// Port fix P31 (#2 row 76, #146 A): a walk that ends in a climb out of or into water (0x31, 0x32) starts the stand
    /// animation of its ground with the reset flag. Without the fix, and for a plain walk, only the 1.13b call comes.
    #[test]
    fn lock_climb_ends_in_a_stand() {
        const P31: u64 = 1 << 30;
        for (code, ground, old, new) in [(0x31, 0x7A, 4, 0x33), (0x31, 0x98, 4, 0x36), (0x31, 0x9A, 4, 0x39),
            (0x31, 0x20, 4, 4), (0x32, 0x20, 0x33, 4), (0x32, 0x96, 0x33, 0x33), (0x32, 0x97, 0x36, 0x36)] {
            assert_eq!(walk_end_anims(!P31, code, ground), [[40, old, 0, 0]], "off {code:x} {ground:x}");
            assert_eq!(walk_end_anims(P31, code, ground), [[40, old, 0, 0], [40, new, 0, 1]], "on {code:x} {ground:x}");
        }
        for (code, n) in [(0x15, 4), (0x30, 4), (0x33, 0x33), (0x34, 0x33)] {
            assert_eq!(walk_end_anims(P31, code, 0x7A), [[40, n, 0, 0]], "{code:x}");
        }
    }

    /// Slot `s` at tile 100, its goal two columns east (102); a soldier `o` that the player does not see stands on the
    /// only open side, 101. Returns the tile that reach_tile picks (0 = none).
    fn stab_side(mask: u64, s: usize, o: usize) -> u16 {
        let mut e = floor(s, 100);
        e.host_ops = 1 << op::FIND_PATH;
        e.fake.ret.insert(op::FIND_PATH, 1);
        e.tiles[102 * 8 + 5] = 2;
        e.set(2, f::B09C, 1); // the goal is a merc in sight: its own tile is not standable
        e.tiles[101 * 8 + 5] = o as u8;
        e.set(o, f::B09C, 0xFF);
        e.t1c[9] = 9;
        for t in [102 - 56, 102 + 56, 103] {
            e.tiles[t * 8 + 1] = 9; // no side but 101 is open
        }
        with_port(mask, || e.run(|w, h| {
            let r = run(w, h, s as i32, 0, |a| a.reach_tile(102, 0xF));
            if r == 0 { 0 } else { unsafe { (*w).mission_spot } }
        }))
    }

    /// Port fix P32 (#2 row 77, #146 C): an enemy does not stab from the tile of a comrade; 1.13b picks it when the
    /// player does not see the comrade. The other side, a merc in slot 0..7 and the soldier's own tile keep the 1.13b rule.
    #[test]
    fn lock_stab_side_with_a_comrade() {
        const P32: u64 = 1 << 31;
        assert_eq!(stab_side(!P32, 40, 41), 101);
        assert_eq!(stab_side(P32, 40, 41), 0);
        assert_eq!(stab_side(P32, 8, 9), 0, "two guards");
        assert_eq!(stab_side(P32, 40, 9), 101, "a guard is no comrade of an enemy");
        assert_eq!(stab_side(P32, 8, 41), 101, "an enemy is no comrade of a guard");
        assert_eq!(stab_side(P32, 1, 3), 101, "a merc");
        assert_eq!(stab_side(P32, 40, 40), 101, "his own tile");
    }

    /// walk_blocked in combat for slot `s` with AI action `act` and task `task`: (task, tile of the task, rethink,
    /// forced to stop).
    fn blocked(mask: u64, s: usize, act: u8, task: u8, combat: i32) -> (u8, u16, u8, u8) {
        let mut e = floor(s, 100);
        e.host_ops = op::LIBRARY;
        e.set16(s, f::STEP_TILE, 101);
        e.set(s, f::AI_ACTION, act);
        e.set(s, 0x1A6, task);
        e.set16(s, 0x134, 102);
        with_port(mask, || e.run(|w, h| {
            unsafe { (*w).combat = combat as _ };
            run(w, h, s as i32, (), |a| a.walk_blocked(101, 41))
        }));
        (e.get(s, 0x1A6), e.get16(s, 0x134), e.get(s, f::RETHINK), e.get(s, f::B197))
    }

    /// Port fix P32: a walk to a stab that meets somebody ends the task and the turn. Every other walk is as in 1.13b.
    #[test]
    fn lock_blocked_stab_ends_the_turn() {
        const P32: u64 = 1 << 31;
        let kept = (0xF, 102, 0, 0);
        assert_eq!(blocked(P32, 40, 0xE, 0xF, 1), (0, NONE, 1, 1));
        assert_eq!(blocked(P32, 8, 0xE, 0xF, 1), (0, NONE, 1, 1));
        assert_eq!(blocked(!P32, 40, 0xE, 0xF, 1), kept);
        assert_eq!(blocked(P32, 7, 0xE, 0xF, 1), kept, "a merc");
        assert_eq!(blocked(P32, 40, 5, 0xF, 1), kept, "another action");
        assert_eq!(blocked(P32, 40, 0xE, 0, 1), (0, 102, 0, 0), "no task");
        assert_eq!(blocked(P32, 40, 0xE, 0xF, 0), kept, "no combat");
    }

    /// S (slot 40, aiType 3, AP 10) at tile 100 with a gun; opponent slot 2 seen, at tile `ot`.
    fn attack_env(ot: u16) -> Env {
        let mut e = floor(40, 100);
        fighter(&mut e, 40);
        fighter(&mut e, 2);
        e.set(40, f::AI_TYPE, 3);
        e.set16(40, f::X2, 709);
        e.set16(40, f::Y2, 19);
        e.set16(2, f::TILE, ot);
        e.set16(2, f::X2, ((ot % 56) * 16 + 5) as u16);
        e.set16(2, f::Y2, ((ot / 56) * 14 + 5) as u16);
        e.set(40, 0x13A + 2, 1);
        e.items[5 * 12 + 11] = 20; // range 20
        e.weapons[5 * 6 + 5] = 30;
        e.weapons[15 * 6 + 5] = 10;
        e.fake.ret.insert(op::ACTION_AP, 4);
        e.fake.ret.insert(op::SHOT_AP, 3);
        e.fake.ret.insert(op::DIRECTION, 0x100);
        e
    }
    fn rec_of(b: &[u8; 10]) -> (u8, u8, u8, u8, i32, u16) {
        (b[0], b[1], b[2], b[3], i32::from_le_bytes([b[4], b[5], b[6], b[7]]), u16::from_le_bytes([b[8], b[9]]))
    }

    #[test]
    fn gun_option_scores() {
        let mut e = attack_env(103);
        e.set(40, 0, 5);
        e.fake.ret.insert(op::FIRE_LINE, 80);
        e.fake.ret.insert(op::CHANCE_TO_HIT, 50);
        let mut out = [0u8; 10];
        e.run(|w, h| ja1_ai_gun_option(w, h, 40, out.as_mut_ptr()));
        // best 250 (a 0), eff 40, power 42 x 80 % = 33, expected damage 31: 250 x 31 x 40 x 33.
        assert_eq!(rec_of(&out), (1, 2, 0, 40, 10230000, 103));
        let mut want = vec![(op::ACTION_AP, vec![40, 103, 1]), (op::FIRE_LINE, vec![40, 103, 0]), (op::SHOT_AP, vec![40, 3137])];
        for a in 0..5 {
            want.push((op::CHANCE_TO_HIT, vec![40, 103, a]));
        }
        want.push((op::DIRECTION, vec![757, 19, 709, 19]));
        want.push((op::FIRE_LINE, vec![2, 100, 1]));
        assert_eq!(e.fake.log, want);
        // Armour: helmet 0x23 (absorb 10 at [0x23 + 15]) at 100 %, body 0x2D (absorb 50) at 100 %.
        e.absorb[2 * (0x23 + 15)] = 10;
        e.absorb[2 * 0x2D] = 50;
        e.set(2, 0x18, 0x23);
        e.set(2, 0x1A, 100);
        e.set(2, 0x3C, 0x2D);
        e.set(2, 0x3E, 100);
        // 31 - (10 x 15 + 50 x 80) / 100 = 31 - 41 -> s8(u8(-10)) = -10 -> 1.
        assert_eq!(e.run(|w, h| run(w, h, 40, 0, |a| a.expected_damage(2, 50))), 1);
    }

    #[test]
    fn knife_option_sneak() {
        let mut e = attack_env(101);
        e.set(40, 0, 0x0F);
        e.set(40, 2, 100);
        e.fake.ret.insert(op::TILE_DIST, 1);
        let mut out = [0u8; 10];
        e.run(|w, h| ja1_ai_knife_option(w, h, 40, out.as_mut_ptr()));
        // Sneak (O does not see S, distance 1, not diagonal): chance 99, best 495, power 42, damage 21.
        assert_eq!(rec_of(&out), (1, 2, 0, 99, 21 * 495 * 99 * 42, 101));
        assert_eq!(
            e.fake.log,
            vec![
                (op::ACTION_AP, vec![40, 101, 1]),
                (op::SHOT_AP, vec![40, 3137]),
                (op::TILE_DIST, vec![100, 101]),
                (op::DIRECTION, vec![725, 19, 709, 19]),
            ]
        );
        // O sees S: no tile_dist call, melee hit chance instead.
        e.set(2, 0x13A, 1);
        e.fake.log.clear();
        e.run(|w, h| ja1_ai_knife_option(w, h, 40, out.as_mut_ptr()));
        assert!(e.fake.log.iter().all(|c| c.0 != op::TILE_DIST));
        // skill: S (50 x 3 + 50 + 50 + 20) / 6 = 45 both sides -> 50; enemy at difficulty 0: 40.
        assert_eq!(e.run(|w, h| run(w, h, 40, 0, |a| a.melee_hit_chance(2, 0))), 40);
    }

    #[test]
    fn clear_rooms_is_a_library_op() {
        // Op 327 = ClearRoomFlags 0x61744 on the world's tiles: byte 3 of tiles 232 + 56 r + c (7 x 6) and
        // 625 + 56 r + c (3 x 5) becomes 0; the tiles beside the two rectangles keep it.
        let mut e = attack_env(103);
        for t in 0..3136 {
            e.tiles[t * 8 + 3] = 0x5A;
        }
        e.host_ops = 0;
        e.run(|w, h| run(w, h, 40, (), |a| { a.call(op::CLEAR_ROOMS, &[]); }));
        let b = |t: usize| e.tiles[t * 8 + 3];
        assert_eq!((b(231), b(232), b(237), b(238), b(232 + 56 * 6 + 5), b(232 + 56 * 7)), (0x5A, 0, 0, 0x5A, 0, 0x5A));
        assert_eq!((b(624), b(625), b(629), b(630), b(625 + 56 * 2 + 4), b(625 + 56 * 3)), (0x5A, 0, 0, 0x5A, 0, 0x5A));
        assert_eq!(e.tiles.chunks(8).filter(|t| t[3] == 0).count(), 42 + 15);
    }

    #[test]
    fn options_are_library_ops() {
        let mut e = attack_env(103);
        e.host_ops = 1 << op::GUN_OPTION;
        let o = e.run(|w, h| run(w, h, 40, None, |a| Some(a.option(op::GUN_OPTION)))).unwrap();
        assert!(!o.valid);
        assert_eq!(e.fake.log, vec![(op::GUN_OPTION, vec![40])]);
        e.host_ops = 1 << op::ACTION_AP | 1 << op::SHOT_AP; // scripted (batches 12, 13 test the library ones)
        e.fake.log.clear();
        e.set(40, 0, 0x0F);
        e.fake.ret.insert(op::TILE_DIST, 1);
        let o = e.run(|w, h| run(w, h, 40, None, |a| Some(a.option(op::KNIFE_OPTION)))).unwrap();
        assert!(o.valid && o.slot == 2 && o.tile == 103);
        assert!(e.fake.log.iter().all(|c| c.0 != op::KNIFE_OPTION));
        // Op 25 runs the throw option (EngagedAction 0x6EB54 calls ThrowOption 0x717F8 for a thrown item in a
        // hand, KnifeOption 0x71DD4 only for a blade): the same record as the direct call, not valid here (the
        // hand holds a blade, so no thrown item scores), where op 26 gives a valid stab.
        let t = e.run(|w, h| run(w, h, 40, None, |a| Some((a.option(op::THROW_OPTION), a.throw_option().bytes())))).unwrap();
        assert_eq!((t.0.valid, t.0.slot, t.0.tile), (t.1[0] != 0, t.1[1], u16::from_le_bytes([t.1[8], t.1[9]])));
        assert!(!t.0.valid);
    }

    #[test]
    fn div_zero_calls_the_host() {
        // Range 0 in the expected damage: op 47, then quotient 0.
        let mut e = attack_env(103);
        e.set(40, 0, 6); // item 6: range 0
        let v = e.run(|w, h| run(w, h, 40, 0, |a| a.expected_damage(2, 50)));
        assert_eq!(e.fake.log, vec![(op::DIV_ZERO, vec![])]);
        assert_eq!(v, 1);
        // Melee hit chance with a + d = 0.
        let mut e = floor(40, 100);
        e.set(40, 0, 0x0F);
        e.set(40, f::ENERGY, 100);
        e.set(2, f::ENERGY, 100);
        assert_eq!(e.run(|w, h| run(w, h, 40, 0, |a| a.melee_hit_chance(2, 0))), 1);
        assert_eq!(e.fake.log, vec![(op::DIV_ZERO, vec![])]);
    }

    #[test]
    fn throw_option_scores() {
        let my = 1593u16;
        let mut e = attack_env(1596);
        e.set16(40, f::TILE, my);
        e.set16(40, f::X2, 405);
        e.set16(40, f::Y2, 397);
        e.set(40, 0, 0x18); // grenade: blast 10, gas 60
        e.set(40, 1, 1); // one unit left: condition = byte +2
        e.set(40, 2, 100);
        e.items[0x18 * 12 + 2] = 0x95;
        e.items[0x18 * 12 + 11] = 10;
        e.fake.ret.insert(op::FIRE_LINE, 80);
        e.fake.ret.insert(op::TILE_DIST, 0x103); // full 259 > 4 for the ally; low byte 3 for the target
        let mut out = [0u8; 10];
        e.run(|w, h| ja1_ai_throw_option(w, h, 40, out.as_mut_ptr()));
        // First candidate 1482: hit 45 -> 18 x power 42 = 756; throw AP 7; chance 100 at aim 0 -> best 142;
        // eff 80. Later candidates tie at best (not strictly higher).
        assert_eq!(rec_of(&out), (1, 2, 0, 80, 80 * 142 * 756, 1482));
        assert_eq!(
            &e.fake.log[..5],
            &[
                (op::DIRECTION, vec![453, 397, 405, 397]),
                (op::ACTION_AP, vec![40, 1482, 1]),
                (op::FIRE_LINE, vec![40, 1482, 0]),
                (op::TILE_DIST, vec![1593, 1482]),
                (op::TILE_DIST, vec![1596, 1482]),
            ]
        );
        assert_eq!(e.run(|w, h| run(w, h, 40, 0, |a| a.throw_damage(2, 1482))), 45);
        // Ground class 8 and up: halved only.
        e.t0c[0] = 8;
        assert_eq!(e.run(|w, h| run(w, h, 40, 0, |a| a.throw_damage(2, 1482))), 15);
        // Throw AP with a divisor of 0 (dexterity -100): div_zero, then (0 + 1) / 2 = 0 -> 1.
        e.set(40, 0x18C, 0x9C);
        e.fake.log.clear();
        assert_eq!(e.run(|w, h| run(w, h, 40, 0, |a| a.throw_ap())), 1);
        assert_eq!(e.fake.log, vec![(op::DIV_ZERO, vec![])]);
        // Library op 25 unless claimed.
        e.host_ops = 1 << op::THROW_OPTION;
        e.fake.log.clear();
        e.run(|w, h| run(w, h, 40, (), |a| { a.option(op::THROW_OPTION); }));
        assert_eq!(e.fake.log, vec![(op::THROW_OPTION, vec![40])]);
    }

    #[test]
    fn line_of_fire_bullet() {
        let mut e = floor(40, 100);
        e.host_ops = 1 << op::HIT_TEST | 1 << op::SIGHT_LINE; // hit_test scripted (library op 48 since shooting.md batch 5)
        e.set16(40, f::X2, 709);
        e.set16(40, f::Y2, 19);
        e.fake.ret.insert(op::HIT_TEST, 0);
        e.fake.outs.insert(op::HIT_TEST, vec![32, 0, 0, 0, 90, 0, 0, 0]);
        // Own tile: 100, no calls.
        assert_eq!(e.run(|w, h| ja1_ai_line_of_fire(w, h, 40, 100, 0)), 100);
        assert!(e.fake.log.is_empty());
        // Two tiles east: 16 pixels on tile 101 and one on 102, 90 % each (truncated): 13.
        assert_eq!(e.run(|w, h| ja1_ai_line_of_fire(w, h, 40, 102, 0)), 13);
        assert_eq!(e.fake.log[0], (op::DIRECTION, vec![711, 23, 743, 23]));
        assert_eq!(e.fake.log[1], (op::SIGHT_LINE, vec![40, 711, 23, 102, 743, 23, 0, 0x0E, 0x40]));
        assert_eq!(e.fake.log[2], (0, vec![1001]));
        // h 4500, slope (-1000 / 32 - 1) / 2 = -16; first hit test at x 720 after 9 pixels; d 0x41, skip 32.
        assert_eq!(e.fake.log[3], (op::HIT_TEST, vec![4500 - 16 * 9, 720, 23, 9, 0x41, 32, 0, 102, 1]));
        assert_eq!(e.fake.log.len(), 3 + 17);
        // Stopped before the target: 0.
        e.fake.ret.insert(op::HIT_TEST, 1);
        assert_eq!(e.run(|w, h| ja1_ai_line_of_fire(w, h, 40, 102, 0)), 0);
        // Soldier power with F = 1 now runs the library line of fire (hit_test calls, no fire_line call).
        e.fake.log.clear();
        fighter(&mut e, 40);
        e.run(|w, h| ja1_ai_soldier_power(w, h, 40, 102, 1));
        assert!(e.fake.log.iter().any(|c| c.0 == op::HIT_TEST));
        assert!(e.fake.log.iter().all(|c| c.0 != op::FIRE_LINE));
    }

    #[test]
    fn line_of_fire_throw_div_zero() {
        // A throw with dist 0 is not reachable from a different tile on the map; a pixel position that
        // equals the target point gives it: half = 0 -> div_zero.
        let mut e = floor(40, 100);
        e.host_ops = 1 << op::HIT_TEST;
        e.set16(40, f::X2, 741); // px(102)
        e.set16(40, f::Y2, 19);
        e.items[1 * 12 + 2] = 0x95;
        e.fake.ret.insert(op::HIT_TEST, 1);
        e.run(|w, h| ja1_ai_line_of_fire(w, h, 40, 102, 1));
        assert_eq!(e.fake.log[2], (op::DIV_ZERO, vec![]));
    }

    // ---- sector_start.md batch 12: Action AP ----
    fn ap_env(kind: u8) -> Env {
        let mut e = floor(40, 100);
        // shot_ap scripted (batch 13 tests the library one); path_ap and find_path scripted too.
        e.host_ops = 1 << op::SHOT_AP | 1 << op::PATH_AP | 1 << op::FIND_PATH | 1 << op::REACH_AP; // (reach_ap: library op 14 since click.md, scripted here)
        e.set(40, 0, 5);
        e.items[5 * 12 + 2] = kind;
        e.weapons[5 * 6 + 2] = 7;
        e.fake.ret.insert(op::SHOT_AP, 0x103);
        e
    }
    fn ap(e: &mut Env, tile: i32, flag: i32) -> i32 {
        e.fake.log.clear();
        e.run(|w, h| crate::ai::attack::ja1_action_ap(w, h, 40, tile, flag))
    }

    #[test]
    fn action_ap_gun() {
        let mut e = ap_env(0x92);
        e.set16(40, f::ANIM, 4);
        assert_eq!(ap(&mut e, 103, 1), 10); // not aiming: sap 3 + weapons[5].2 7
        assert_eq!(e.fake.log, vec![(op::SHOT_AP, vec![40, 103])]);
        e.set16(40, f::ANIM, 0x1F);
        assert_eq!(ap(&mut e, 103, 0x100), 3); // flag = low byte 0
        e.fake.ret.insert(op::DIRECTION, 3);
        e.set(40, f::FACING, 3);
        assert_eq!(ap(&mut e, 103, 1), 3);
        // me 100 = (44, 1), tile 103 = (47, 1).
        assert_eq!(e.fake.log[1], (op::DIRECTION, vec![44 * 16 + 5, 14 + 5, 47 * 16 + 5, 14 + 5]));
        e.set(40, f::FACING, 2);
        assert_eq!(ap(&mut e, 103, 1), 4);
        assert_eq!(ap(&mut e, NONE as i32, 1), 4);
        assert_eq!(e.fake.log, vec![(op::SHOT_AP, vec![40, NONE as i32])]);
    }

    #[test]
    fn action_ap_knife_and_other() {
        let mut e = ap_env(0x96);
        e.fake.ret.insert(op::TILE_DIST, 1);
        assert_eq!(ap(&mut e, 101, 1), 3); // near, same row
        assert_eq!(e.fake.log, vec![(op::TILE_DIST, vec![100, 101]), (op::SHOT_AP, vec![40, 101])]);
        // Distance 1 but another row and column: not near; reach_ap 1 -> path_ap to mission_spot, tile 0xC41.
        e.fake.ret.insert(op::REACH_AP, 1);
        e.fake.ret.insert(op::PATH_AP, 0x105);
        assert_eq!(ap(&mut e, 157, 1), 8);
        assert_eq!(
            e.fake.log,
            vec![
                (op::TILE_DIST, vec![100, 157]),
                (op::REACH_AP, vec![40, 157, 0xF]),
                (op::PATH_AP, vec![40, NONE as i16 as i32]),
                (op::SHOT_AP, vec![40, NONE as i32]),
            ]
        );
        e.fake.ret.insert(op::REACH_AP, 0);
        assert_eq!(ap(&mut e, 157, 1), 0x66);
        // tile 0xC41 and up: c = 0, no tile_dist.
        assert_eq!(ap(&mut e, NONE as i32, 1), 3);
        assert_eq!(e.fake.log, vec![(op::SHOT_AP, vec![40, NONE as i32])]);
        // Other kinds: 0x63, no host call.
        let mut e = ap_env(0x10);
        assert_eq!(ap(&mut e, 101, 1), 0x63);
        assert!(e.fake.log.is_empty());
        // Thrown: Throw AP.
        let mut e = ap_env(0x95);
        let want = e.run(|w, h| run(w, h, 40, 0, |a| a.throw_ap())) & 0xFF;
        assert_eq!(ap(&mut e, 101, 1), want);
    }

    // ---- sector_start.md batch 13: Shot AP ----
    #[test]
    fn shot_ap_steps() {
        let mut e = floor(40, 100);
        fighter(&mut e, 40);
        e.host_ops = 0;
        e.set(40, 0, 5);
        e.set(40, 0x191, 61); // marksmanship: k / 2 = 30
        e.set16(40, 0xD0, 103);
        e.weapons[5 * 6 + 3] = 10;
        let m = e.run(|w, h| run(w, h, 40, 0, |a| a.max_ap(40))) as u8 as i32;
        assert!(m > 2);
        let shot = |e: &mut Env, t: i32| {
            e.fake.log.clear();
            e.run(|w, h| crate::ai::attack::ja1_shot_ap(w, h, 40, t))
        };
        // d = (30 + 50) x 10 / 2 = 400; q = 200 m / 400.
        let q = 200 * m / 400;
        assert_eq!(shot(&mut e, 103), ((q + 1) / 2).min(m).max(1)); // c = 0: tile = +0xD0
        assert_eq!(shot(&mut e, 104), (1 + (q + 1) / 2).min(m)); // c = 1
        assert!(e.fake.log.is_empty());
        // weapons[6y] = 4: k = (agility 50 + dexterity 51) / 2 = 50 -> d = 75 x 10 / 2 = 375.
        e.weapons[5 * 6] = 4;
        e.set(40, 0x18C, 51);
        assert_eq!(shot(&mut e, 104), (1 + (200 * m / 375 + 1) / 2).min(m));
        // d = 0: div_zero, q = 0, b = c, then at least 1.
        e.weapons[5 * 6 + 3] = 0;
        assert_eq!(shot(&mut e, 103), 1);
        assert_eq!(e.fake.log, vec![(op::DIV_ZERO, vec![])]);
        // +0xD0 = 0xC41: c = 1 even for tile 0xC41.
        e.set16(40, 0xD0, NONE);
        assert_eq!(shot(&mut e, NONE as i32), 1);
        // y outside 1..0x10: 0.
        e.set(40, 0, 0x11);
        assert_eq!(shot(&mut e, 104), 0);
        e.set(40, 0, 0);
        assert_eq!(shot(&mut e, 104), 0);
    }

    /// Insert #15215: the relentless lock needs merc 0's own Sight line to soldier 40. Puts merc 0 (standing, its
    /// pixel point on tile `me_px`) and 40 (on tile `t`) on the map and scripts the test host's Direction and Tile
    /// distance answers; returns the facing that turns merc 0 away (sight range 0: `blind`).
    fn sight_to_40(e: &mut Env, me_px: i32, t: i32) -> u8 {
        use super::search::{px, py};
        e.set16(0, 0x116, px(me_px) as u16);
        e.set16(0, 0x118, py(me_px) as u16);
        e.set16(40, 0x116, px(t) as u16);
        e.set16(40, 0x118, py(t) as u16);
        e.set16(0, 0x1E8, 4);
        let d = super::update::direction(px(me_px) + 2, py(me_px) + 4, px(t) + 2, py(t) + 4);
        e.fake.ret.insert(op::DIRECTION, d as u32);
        let me = i16::from_le_bytes([e.soldiers[f::TILE], e.soldiers[f::TILE + 1]]) as i32;
        e.fake.ret.insert(op::TILE_DIST, tile_distance(me, t) as u32);
        ((d + 3) % 8 + 1) as u8
    }
    fn blind(e: &mut Env, away: u8, on: bool) {
        e.set(0, 0x112 + 40, (!on) as u8); // old sight flag 0: the range table by facing
        e.set(0, 0x1A1, if on { away } else { 0 });
    }

    /// Mod merc_perks (Insert #14316 slice 1): a relentless merc (slot 0) locked on soldier 40 pays ShotAP - 1 (at
    /// least 1) at 40's tile; another tile, the mod off, a lost sight or a non-relentless merc pay the retail cost.
    #[test]
    fn relentless_shot_cut() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut e = floor(0, 100);
        fighter(&mut e, 0);
        fighter(&mut e, 40);
        e.host_ops = 0;
        e.set16(40, f::TILE, 103);
        e.set(0, 0, 5); // gun item 5
        e.set(0, 1, 6); // rounds
        e.set(0, 2, 90); // condition
        e.set(0, 0x19C, 3); // relentless
        e.set(0, 0x1D5, 1);
        e.set16(0, 0xD0, 103);
        e.set(0, 0x112 + 40, 1); // sees 40
        e.set(40, 0x9C, 1); // the map draws 40 (Insert #15167)
        e.weapons[5 * 6 + 3] = 2; // a dear gun: retail cost well above 1
        let away = sight_to_40(&mut e, 100, 103);
        crate::ai::perk_target_set(0, Some(40));
        let shot = |e: &mut Env, t: i32| e.run(|w, h| crate::ai::attack::ja1_shot_ap(w, h, 0, t));
        crate::perks::merc_perks_set(false);
        let (r103, r104) = (shot(&mut e, 103), shot(&mut e, 104));
        assert!(r103 > 1, "retail cost {r103}");
        crate::perks::merc_perks_set(true);
        let (m103, m104) = (shot(&mut e, 103), shot(&mut e, 104));
        blind(&mut e, away, true);
        let blind_ap = shot(&mut e, 103);
        blind(&mut e, away, false);
        e.set(0, 0x19C, 0);
        let plain = shot(&mut e, 103);
        crate::perks::merc_perks_set(false);
        crate::ai::perk_target_set(0, None);
        assert_eq!(m103, r103 - 1);
        assert_eq!(m104, r104);
        assert_eq!(blind_ap, r103);
        assert_eq!(plain, r103);
        assert_eq!(crate::perks::relentless_shot_ap(1, 3, Some(5), 5), 1, "at least 1");
    }

    /// Insert #14891: a relentless merc (slot 0, profile 20, level 3) locked on soldier 40: the chance at 40's tile
    /// gets + 0 / + 5 / + 10 at Rank I / II / III (start level 3 / 2 / 1); another tile, a lost sight or the mod off: none.
    #[test]
    fn relentless_hit_by_rank() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut e = floor(0, 100);
        fighter(&mut e, 0);
        fighter(&mut e, 40);
        e.host_ops = 0;
        e.set16(40, f::TILE, 103);
        e.set(0, 0, 5);
        e.set(0, 1, 6);
        e.set(0, 2, 90);
        e.set(0, 0x179, 20);
        e.set(0, 0x192, 3);
        e.set(0, 0x191, 40); // marksmanship: room under 99
        e.set(0, 0x19C, 3);
        e.set(0, 0x1D5, 1);
        e.set16(0, 0xD0, 103);
        e.set(0, 0x112 + 40, 1);
        e.set(40, 0x9C, 1); // the map draws 40 (Insert #15167)
        e.weapons[5 * 6 + 3] = 2;
        // the shooter stands one tile left of tile 103 (world x / y +0x116 / +0x118): a short shot
        e.set16(0, 0x116, (super::search::px(103) - 16) as u16);
        e.set16(0, 0x118, super::search::py(103) as u16);
        let away = sight_to_40(&mut e, 102, 103);
        crate::ai::perk_target_set(0, Some(40));
        let ch = |e: &mut Env, t: i32| e.run(|w, h| crate::ai::aim::ja1_chance_to_hit(w, h, 0, t, 0));
        crate::perks::merc_perks_set(true);
        let mut at = vec![];
        let mut other = vec![];
        for start in [3u8, 2, 1] {
            let mut edt = vec![0u8; 64 * 0x5A];
            edt[20 * 0x5A + 0x44] = start;
            crate::perks::start_levels_set(&edt);
            at.push(ch(&mut e, 103));
            other.push(ch(&mut e, 104));
        }
        blind(&mut e, away, true);
        let blind_ch = ch(&mut e, 103);
        blind(&mut e, away, false);
        crate::perks::merc_perks_set(false);
        let off = ch(&mut e, 103);
        crate::perks::start_levels_set(&[]);
        crate::ai::perk_target_set(0, None);
        assert!(at[0] < 85, "room for the bonus: {at:?}");
        assert_eq!(at, vec![at[0], at[0] + 5, at[0] + 10], "Rank I / II / III at the locked target");
        assert!(other.iter().all(|&c| c == other[0]), "another tile: no bonus {other:?}");
        assert_eq!(blind_ch, at[0], "lock lost: no bonus");
        assert_eq!(off, at[0], "mod off");
    }

    /// Mod `cover` (Insert #15182): one Sight line from merc 0 on tile `me` to soldier 40 on tile `vt` (range 14 =
    /// the facing range), with soldier 40 crouched (anim 5) or standing (anim 4), a brush tile
    /// (object 0x30) at `brush`, camo (3 days, ground 1) and the old flag F.
    fn cover_look_at(me: i32, vt: i32, crouch: bool, brush: Option<i32>, camo: bool, flag: i32, on: bool) -> i32 {
        use super::search::{px, py};
        let mut e = floor(0, me as u16);
        e.set16(40, f::TILE, vt as u16);
        e.set16(40, 0x1E8, if crouch { 5 } else { 4 });
        if camo {
            e.set(40, 0x1B1, 3);
            e.set(40, 0x1B3, 1);
        }
        if let Some(b) = brush {
            e.tiles[b as usize * 8 + 1] = 0x30;
        }
        let (x, y, tx, ty) = (px(me) + 2, py(me) + 4, px(vt) + 2, py(vt) + 4);
        e.fake.ret.insert(op::DIRECTION, super::update::direction(x, y, tx, ty) as u32);
        super::sight::cover_set(on);
        let r = e.run(|w, h| run(w, h, 0, 0, |a| a.sight_line(&[0, x, y, vt, tx, ty, flag, 14, 40])));
        super::sight::cover_set(false);
        r
    }
    /// Mod `cover` (Insert #15182 tests 1-3): Sight lines from merc 0 on tile 1130 to a crouched soldier 40 at every
    /// (row, column) offset up to 14 tiles, with a brush tile on one of 40's neighbours (or its own tile). The 1.13b
    /// brush core already blocks a line through a brush centre past 2-3 tiles (Tile opacity), so the cover cut
    /// shows where the line grazes the brush tile near the end of the range. Rules: the mod only removes sight
    /// (never adds it); standing, F != 0 and a brush tile near the looker only = the 1.13b result; camo + cover
    /// cuts further than camo alone. One fixed case: offset (10, 12) with the brush left of 40.
    #[test]
    fn cover_cuts_crouched_sight() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let me = 1130;
        let (mut cut, mut camo_cut) = (0, 0);
        for dr in -14i32..=14 {
            for dc in 0i32..=14 {
                let vt = me + dr * 56 + dc;
                if vt == me {
                    continue;
                }
                for (nr, nc) in [(-1i32, -1i32), (-1, 0), (0, -1), (1, -1), (1, 0), (-1, 1), (0, 0)] {
                    let b = Some(vt + nr * 56 + nc);
                    let look = |crouch: bool, b: Option<i32>, camo: bool, flag: i32, on: bool| {
                        cover_look_at(me, vt, crouch, b, camo, flag, on)
                    };
                    let (off, on) = (look(true, b, false, 0, false), look(true, b, false, 0, true));
                    assert!(on <= off, "({dr}, {dc}) brush ({nr}, {nc}): cover adds sight");
                    cut += (off == 1 && on == 0) as i32;
                    assert_eq!(look(false, b, false, 0, true), look(false, b, false, 0, false), "({dr}, {dc}) standing");
                    assert_eq!(look(true, b, false, 1, true), look(true, b, false, 1, false), "({dr}, {dc}) F = 1");
                    let (c_off, c_on) = (look(true, b, true, 0, false), look(true, b, true, 0, true));
                    assert!(c_on <= c_off && c_off <= off);
                    camo_cut += (c_off == 1 && c_on == 0) as i32;
                }
                // a brush tile next to the looker only (the first tile of the line): no cover
                let first = if dc > dr.abs() { me + 1 } else if dr > 0 { me + 56 } else { me - 56 };
                if !super::sight::next_to(first, vt) {
                    let b = Some(first);
                    assert_eq!(cover_look_at(me, vt, true, b, false, 0, true), cover_look_at(me, vt, true, b, false, 0, false),
                               "({dr}, {dc}) brush near the looker");
                }
            }
        }
        assert!(cut >= 30 && camo_cut >= 10, "cover cut {cut} lines, camo + cover {camo_cut}");
        let vt = me + 10 * 56 + 12;
        let fixed = |on| cover_look_at(me, vt, true, Some(vt - 1), false, 0, on);
        assert_eq!((fixed(false), fixed(true)), (1, 0), "offset (10, 12), brush left of 40");
        assert_eq!(cover_look_at(me, vt, false, Some(vt - 1), false, 0, true), 1, "standing there: seen");
    }

    /// Insert #15215 (the maintainer 2026-11-30): the X10 relentless lock of merc 0 on soldier 40 holds only while merc 0 sees
    /// 40 with his OWN Sight line (the merc sighting arguments), not while a friend does. Merc 0 on tile 1130 with an
    /// old sight flag 1 (+0x13A = +0x112 + 40) and soldier 40 drawn on the map (+0x9C = 1, a friend sees him).
    /// Checked by the move gate (`relentless_locked`, DAY 8) and the hands (`perk_hands_locked`).
    #[test]
    fn relentless_lock_needs_own_sight_line() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut e = floor(0, 1130);
        fighter(&mut e, 0);
        fighter(&mut e, 40);
        e.host_ops = 1 << op::FIRE_LINE | 1 << op::MERC_MESSAGE; // scripted: fire_line 0 = no line of fire
        // The test host scripts Direction (6) and Tile distance (7): answer them as the game does for merc 0 on 1130.
        let at = |e: &mut Env, k: usize, t: i32| {
            e.set16(k, f::TILE, t as u16);
            e.set16(k, 0x116, super::search::px(t) as u16);
            e.set16(k, 0x118, super::search::py(t) as u16);
            if k == 40 {
                let (a, b) = ((super::search::px(1130), super::search::py(1130)), (super::search::px(t), super::search::py(t)));
                e.fake.ret.insert(op::DIRECTION, super::update::direction(a.0 + 2, a.1 + 4, b.0 + 2, b.1 + 4) as u32);
                e.fake.ret.insert(op::TILE_DIST, tile_distance(1130, t) as u32);
            }
        };
        at(&mut e, 0, 1130);
        at(&mut e, 40, 1135);
        e.set16(0, 0x1E8, 4); // a standing animation (Sight check step 1: code 4+)
        (e.soldiers[0], e.soldiers[1], e.soldiers[2]) = (5, 6, 90); // pistol, 6 rounds, condition 90
        e.set(0, 0x19C, 3); // relentless
        e.set(0, 0x1D5, 1);
        e.set16(0, 0xD0, 1135);
        e.set(0, 0x112 + 40, 1); // own sight byte 1 (stays 1 after the target leaves)
        e.set(40, 0x9C, 1); // a friend sees him
        crate::ai::perk_target_set(0, Some(40));
        crate::perks::merc_perks_set(true);
        let lock = |e: &mut Env| {
            let mv = e.run(|w, h| run(w, h, 0, false, |a| a.relentless_locked()));
            let hands = crate::ai::perk_hands_locked(&e.soldiers, 0);
            assert_eq!(mv, hands, "move gate and hands agree");
            mv
        };
        let open = lock(&mut e);
        // (a) a wall tile between them (window table 0x63 in every direction): no lock, though +0x112 and +0x9C say 1.
        e.tiles[1132 * 8 + 1] = 0x40;
        e.window[8 * 0x40..8 * 0x40 + 8].fill(0x63);
        let wall = lock(&mut e);
        e.tiles[1132 * 8 + 1] = 0;
        // (b) open ground beyond his range (old flag 1: 14 tiles), a friend sees him: no lock.
        at(&mut e, 40, 1150);
        let far = lock(&mut e);
        // (c) back in his own view: lock again.
        at(&mut e, 40, 1135);
        let back = lock(&mut e);
        // (d) the #15167 part 1 case: out of everyone's view (beyond range, +0x9C 0): no lock.
        at(&mut e, 40, 1150);
        e.set(40, 0x9C, 0);
        let gone = lock(&mut e);
        let n0 = super::sightings::PERK_SIGHT_LINES.load(std::sync::atomic::Ordering::Relaxed);
        crate::ai::perk_sight_refresh(std::ptr::null_mut(), std::ptr::null()); // no world: no lock, no panic
        let none = crate::ai::perk_sees(0);
        crate::perks::merc_perks_set(false);
        at(&mut e, 40, 1135);
        e.set(40, 0x9C, 1);
        let off = crate::ai::perk_hands_locked(&e.soldiers, 0);
        crate::ai::perk_target_set(0, None);
        crate::ai::perk_sees_set(0, false);
        assert!(open, "in the open, in range: lock");
        assert!(!wall, "(a) behind a wall, a friend sees him: no lock");
        assert!(!far, "(b) beyond his own range: no lock");
        assert!(back, "(c) back in his own view: lock");
        assert!(!gone, "(d) out of everyone's view: no lock");
        assert!(!none && n0 > 0);
        assert!(!off, "mod off: no hand lock");
    }

    /// Mod merc_perks (Insert #14316 slice 2): Speck's nervous alone. Slot 0 nervous (+0x19C = 4), merc 1 more than 5
    /// tiles away: max AP + 2 and the fatigue of an AP spend x 3 / 2; merc 1 within 5 tiles, the mod off or another
    /// trait: the retail values.
    #[test]
    fn nervous_alone_ap_and_tire() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut e = floor(0, 100);
        fighter(&mut e, 0);
        fighter(&mut e, 1);
        e.host_ops = 0;
        e.set(0, 0x19C, 4);
        e.set16(1, f::TILE, 100 + 56 * 10); // 10 rows away: alone
        let max = |e: &mut Env| e.run(|w, h| crate::ai::turns::ja1_max_ap(w, h, 0));
        let tire = |e: &mut Env| {
            e.set16(0, 0x10C, 0);
            e.run(|w, h| crate::ai::turns::ja1_spend_ap(w, h, 0, 0, 40));
            e.get16(0, 0x10C) as i32
        };
        crate::perks::merc_perks_set(false);
        crate::perks::alone_set(&[2; 8]);
        let (m_off, t_off) = (max(&mut e), tire(&mut e));
        crate::perks::merc_perks_set(true);
        let (m_on, t_on) = (max(&mut e), tire(&mut e));
        crate::perks::alone_set(&[1; 8]);
        let (m_one, t_one) = (max(&mut e), tire(&mut e));
        crate::perks::alone_set(&[2; 8]);
        e.set16(1, f::TILE, 103); // 3 tiles: company
        let (m_near, t_near) = (max(&mut e), tire(&mut e));
        assert_eq!(crate::perks::alone_turns(0), 0, "his own spend in company resets the count");
        crate::perks::alone_set(&[2; 8]);
        e.set16(1, f::TILE, 100 + 56 * 10);
        e.set(1, f::HP, 10); // dying: no company (fixed_perks count)
        let m_dying = max(&mut e);
        e.set(1, f::HP, 50);
        e.set(0, 0x19C, 0);
        let m_plain = max(&mut e);
        crate::perks::merc_perks_set(false);
        crate::perks::alone_set(&[]);
        assert!(t_off > 0, "no fatigue from the spend");
        assert_eq!((m_one, t_one), (m_off, t_off), "Insert #14657: 1 turn alone = no bonus");
        assert_eq!(m_on, m_off + crate::perks::ALONE_AP);
        assert_eq!(t_on, t_off * 3 / 2);
        assert_eq!((m_near, t_near), (m_off, t_off));
        assert_eq!(m_dying, m_off + crate::perks::ALONE_AP);
        assert_eq!(m_plain, m_off);
    }

    /// Insert #14891 + #17212: Speck (profile 35, level 3) at Rank II (start level 2): Steady Alone = no bonus in the
    /// middle of a turn (count 0), + ALONE_AP and the plain tire after 1 turn end alone; in company none. Rank I
    /// (start 3) with count 1: no bonus yet.
    #[test]
    fn steady_alone_by_rank() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut e = floor(0, 100);
        fighter(&mut e, 0);
        fighter(&mut e, 1);
        e.host_ops = 0;
        e.set(0, 0x19C, 4);
        e.set(0, 0x179, 35);
        e.set(0, 0x192, 3);
        e.set16(1, f::TILE, 100 + 56 * 10); // 10 rows away: alone
        let max = |e: &mut Env| e.run(|w, h| crate::ai::turns::ja1_max_ap(w, h, 0));
        let tire = |e: &mut Env| {
            e.set16(0, 0x10C, 0);
            e.run(|w, h| crate::ai::turns::ja1_spend_ap(w, h, 0, 0, 40));
            e.get16(0, 0x10C) as i32
        };
        let start = |k: u8| {
            let mut edt = vec![0u8; 64 * 0x5A];
            edt[35 * 0x5A + 0x44] = k;
            crate::perks::start_levels_set(&edt);
        };
        crate::perks::merc_perks_set(false);
        crate::perks::alone_set(&[0; 8]);
        let (m_off, t_off) = (max(&mut e), tire(&mut e));
        crate::perks::merc_perks_set(true);
        start(3);
        crate::perks::alone_set(&[1; 8]);
        let (m_r1, t_r1) = (max(&mut e), tire(&mut e));
        start(2);
        crate::perks::alone_set(&[0; 8]);
        let m_r2_mid = max(&mut e);
        crate::perks::alone_set(&[1; 8]);
        let (m_r2, t_r2) = (max(&mut e), tire(&mut e));
        crate::perks::alone_set(&[2; 8]);
        let t_r2_two = tire(&mut e);
        e.set16(1, f::TILE, 103); // 3 tiles: company
        let m_near = max(&mut e);
        crate::perks::start_levels_set(&[]);
        crate::perks::merc_perks_set(false);
        crate::perks::alone_set(&[]);
        assert!(t_off > 0);
        assert_eq!((m_r1, t_r1), (m_off, t_off), "Rank I, count 1: no bonus");
        assert_eq!(m_r2_mid, m_off, "Rank II alone in mid-turn: no bonus");
        assert_eq!((m_r2, t_r2), (m_off + crate::perks::ALONE_AP, t_off), "Rank II after 1 turn end: + AP, plain tire");
        assert_eq!(t_r2_two, t_off, "Rank II after 2 turns: still the plain tire");
        assert_eq!(m_near, m_off, "Rank II in company: none");
        assert_eq!((crate::perks::rank_label("Nervous Alone", 2), crate::perks::rank_label("Nervous Alone", 1)),
                   ("Steady Alone".into(), "Nervous Alone".into()));
    }

    /// Insert #14891: Speck's Steady Hands (profile 35, level 3, start 1 = Rank III): a failed lock pick at a door
    /// and at the mission safe rolls as before but never wears his kit; Rank I wears it (door and safe checked).
    #[test]
    fn steady_hands_kit_wear() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut got = vec![];
        for start in [3u8, 1] {
            let mut edt = vec![0u8; 64 * 0x5A];
            edt[35 * 0x5A + 0x44] = start;
            crate::perks::start_levels_set(&edt);
            crate::perks::merc_perks_set(true);
            let mut e = floor(0, 100);
            fighter(&mut e, 0);
            e.host_ops = 0;
            e.set(0, 0, 0x4C);
            e.set(0, 2, 50);
            e.set(0, 0x179, 35);
            e.set(0, 0x19C, 4);
            e.set(0, 0x192, 3);
            for o in [0x18C, 0x18D, 0x190] {
                e.set(0, o, 0);
            }
            // The door table is World.sectors (rows of 0xB1 bytes, pairs tile / value), not the Env's sector state.
            let mut doors = vec![0u8; 60 * 0xB1];
            doors[0..4].copy_from_slice(&[103, 0, 50, 0]);
            e.fake.rnd = vec![10];
            e.run(|w, h| {
                unsafe {
                    (*w).sectors = doors.as_mut_ptr();
                    (*w).cur_sector = 0;
                }
                crate::ai::doors::ja1_door_fx(w, h, 0, 103, 0)
            });
            let door = e.get(0, 2);
            let rolls = e.fake.log.iter().filter(|(o, _)| *o == 0).count();
            e.set(0, 2, 50);
            e.fake.rnd = vec![2];
            e.run(|w, h| crate::ai::usetile::ja1_use_special(w, h, 0));
            got.push((door, rolls, e.get(0, 2)));
            crate::perks::merc_perks_set(false);
        }
        crate::perks::start_levels_set(&[]);
        assert_eq!(got.iter().map(|g| g.2).collect::<Vec<_>>(), vec![47, 50], "safe: Rank I wears the kit, Rank III does not");
        assert_eq!(got.iter().map(|g| (g.0, g.1)).collect::<Vec<_>>(), vec![(49, 1), (50, 1)],
                   "door: Rank I wears the kit, Rank III does not; the Random call stays at both ranks");
    }

    /// Insert #15515 part 6: Jimmy's In and Out (profile 5, start level 2). Stats mech 92, dex 73, wisdom 0, kit at 100:
    /// door lock 50 -> 1.13b skill 0 x .. + level x 5 fails, his skill 92 x 73 / 100 + 10 = 77 opens it (every rank).
    /// A failed pick (lock 90) never wears his kit with the mod on (the Random call stays); mod off wears it. Mission
    /// safe (need 80, difficulty 0): Rank II (level 3) 67 + 15 = 82 opens it, Rank I keeps the 1.13b skill (fails).
    #[test]
    fn in_out_lock_pick() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut edt = vec![0u8; 64 * 0x5A];
        edt[5 * 0x5A + 0x44] = 2;
        crate::perks::start_levels_set(&edt);
        let run_c = |on: bool, lv: u8, lock: u8, roll: i32, safe: bool, cond: u8| {
            crate::perks::merc_perks_set(on);
            let mut e = floor(0, 100);
            fighter(&mut e, 0);
            e.host_ops = 0;
            e.set(0, 0, 0x4C);
            e.set(0, 2, cond);
            e.set(0, 0x179, 5);
            e.set(0, 0x192, lv);
            e.set(0, 0x18D, 0);
            e.set(0, 0x190, 92);
            e.set(0, 0x18C, 73);
            let mut doors = vec![0u8; 60 * 0xB1];
            doors[0..4].copy_from_slice(&[103, 0, lock, 0]);
            e.fake.rnd = vec![roll];
            let mut opened = 0;
            e.run(|w, h| {
                unsafe {
                    (*w).sectors = doors.as_mut_ptr();
                    (*w).cur_sector = 0;
                    (*w).difficulty = 0;
                    (*w).safe_opened = 0;
                }
                if safe {
                    crate::ai::usetile::ja1_use_special(w, h, 0);
                    opened = unsafe { (*w).safe_opened } as i32;
                } else {
                    crate::ai::doors::ja1_door_fx(w, h, 0, 103, 0);
                }
            });
            if !safe {
                opened = e.fake.log.iter().any(|(o, a)| *o == op::DOOR_ANIM && a.get(1) == Some(&10)) as i32;
            }
            let rolls = e.fake.log.iter().filter(|(o, _)| *o == 0).count();
            crate::perks::merc_perks_set(false);
            (opened, e.get(0, 2), rolls)
        };
        let run = |on, lv, lock, roll, safe| run_c(on, lv, lock, roll, safe, 100);
        assert_eq!(run(true, 2, 50, 0, false).0, 1, "Jimmy opens lock 50");
        assert_eq!(run(false, 2, 50, 0, false).0, 0, "mod off: 1.13b skill 10 fails");
        assert_eq!(run(true, 2, 90, 10, false), (0, 100, 1), "failed pick: kit kept, the roll stays");
        assert_eq!(run(false, 2, 90, 10, false), (0, 99, 1), "mod off: the kit wears");
        assert_eq!(run(true, 3, 0, 2, true).0, 1, "Rank II opens the safe");
        // The edge: kit at 98: 82 x 98 / 100 = 80 = need (opens), at 97: 79 (fails).
        assert_eq!((run_c(true, 3, 0, 2, true, 98).0, run_c(true, 3, 0, 2, true, 97).0), (1, 0), "safe edge");
        assert_eq!(run(true, 2, 0, 2, true), (0, 100, 1), "Rank I: 1.13b safe skill fails, kit kept");
        assert_eq!(run(false, 3, 0, 2, true), (0, 97, 1), "mod off: safe fails, kit wears");
        // AP back (Insert #15515 part 6 rest): a picked door gives max AP / 2 back once a day; a fail or the mod off
        // gives none. Returns (AP left after, max AP before, buff turns).
        let pick = |on: bool, lock: u8, tile: i32, ap: u8| {
            crate::perks::merc_perks_set(on);
            let mut e = floor(0, 100);
            fighter(&mut e, 0);
            e.host_ops = 0;
            e.set(0, 0, 0x4C);
            e.set(0, 2, 100);
            e.set(0, 0x179, 5);
            e.set(0, 0x192, 2);
            e.set(0, 0x190, 92);
            e.set(0, 0x18C, 73);
            e.set(0, 0x1A5, ap);
            let mut doors = vec![0u8; 60 * 0xB1];
            doors[0..8].copy_from_slice(&[103, 0, lock, 0, 104, 0, lock, 0]);
            e.fake.rnd = vec![99];
            let mut max = 0;
            e.run(|w, h| {
                unsafe {
                    (*w).sectors = doors.as_mut_ptr();
                    (*w).cur_sector = 0;
                }
                max = crate::ai::turns::ja1_max_ap(w, h, 0);
                crate::ai::doors::ja1_door_fx(w, h, 0, tile, 0);
            });
            crate::perks::merc_perks_set(false);
            (e.get(0, 0x1A5), max, crate::perks::in_out_turns())
        };
        crate::perks::in_out_morning();
        let (a, m, t) = pick(true, 50, 103, 2);
        assert!(m >= 8 && t == 2, "max {m} turns {t}");
        assert_eq!(a as i32, (2 + m / 2).min(m), "AP back on a picked lock");
        assert_eq!(pick(true, 50, 103, 2).0, 2, "same door again: no AP back");
        assert_eq!(pick(true, 90, 104, 2).0, 2, "failed pick: no AP back");
        let (a2, m2, _) = pick(true, 50, 104, 2);
        assert_eq!((a2 as i32, m2), ((2 + m2 / 2).min(m2), m + 3), "the other door gives it (max with the buff)");
        crate::perks::in_out_morning();
        assert_eq!(pick(false, 50, 103, 2), (2, m, 0), "mod off: 1.13b fails, no AP back");
        crate::perks::in_out_morning();
        crate::perks::start_levels_set(&[]);
    }

    /// Insert #14893 part 2 item 4: Wink's balls swap at the morning level step. Wink (profile 7, start level 1) at
    /// level 1 with level progress 1000 (-> level 2) / 3000 (-> level 3): a baseball in hand 0 and pocket 7 becomes
    /// worn / spiked, a worn ball in hand 1 stays / becomes spiked, the condition stays; a ball in place 3 and another
    /// merc's ball stay; mod off: no swap.
    #[test]
    fn wink_ball_swap_at_level_up() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut edt = vec![0u8; 64 * 0x5A];
        edt[crate::perks::WINK as usize * 0x5A + 0x44] = 1;
        crate::perks::start_levels_set(&edt);
        let (b, w) = (crate::perks::BALL, crate::perks::WORN_BALL);
        let run = |prog: i16, prof: u8, on: bool| {
            crate::perks::merc_perks_set(on);
            let mut e = floor(0, 100);
            fighter(&mut e, 0);
            e.host_ops = 0;
            for (o, v) in [(0x179, prof), (0x192, 1), (0, b), (2, 77), (12, w), (36, b), (84, b), (0x48, 0x35)] {
                e.set(0, o, v);
            }
            let mut progress = vec![0u8; 8 * 0x12];
            progress[16..18].copy_from_slice(&prog.to_le_bytes());
            e.run(|wp, h| {
                unsafe { (*wp).stat_progress = progress.as_mut_ptr() };
                crate::ai::stats::ja1_stat_changes(wp, h)
            });
            crate::perks::merc_perks_set(false);
            (e.get(0, 0x192), [0, 12, 36, 84].map(|o| e.get(0, o)), e.get(0, 2))
        };
        let (r2, r3, other, off) = (run(1000, 7, true), run(3000, 7, true), run(3000, 28, true), run(3000, 7, false));
        crate::perks::start_levels_set(&[]);
        let s = crate::perks::SPIKED_BALL;
        assert_eq!(r2, (2, [w, w, b, w], 77), "Rank II: baseball -> worn (hands, pockets), place 3 stays");
        assert_eq!(r3, (3, [s, s, b, s], 77), "Rank III: baseball / worn -> spiked");
        assert_eq!((other.1, off.1), ([b, w, b, b], [b, w, b, b]), "another merc / mod off: no swap");
        assert_eq!((other.0, off.0), (3, 3));
    }

    /// Insert #14893 part 1: Kaboom's Blast Proof by rank on mustard gas (kind 8, ring 0, Random 0: stun 4000, damage
    /// 15). Kaboom (profile 50, start level 1) at level 1 / 2 / 3 and another merc at level 3, mod on, and Kaboom at
    /// level 3 mod off: Rank I and the others = 1.13b; Rank II = half the health and breath loss; Rank III = no change
    /// at all to his record (health, breath, gassed +0x1C1, underFire +0x1C4) and no host call.
    #[test]
    fn kaboom_gas_by_rank() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut edt = vec![0u8; 64 * 0x5A];
        edt[crate::perks::KABOOM as usize * 0x5A + 0x44] = 1;
        crate::perks::start_levels_set(&edt);
        let run = |prof: u8, lvl: u8, on: bool| {
            crate::perks::merc_perks_set(on);
            let mut e = floor(0, 300);
            fighter(&mut e, 0);
            e.host_ops = 0;
            e.set(0, 0x179, prof);
            e.set(0, 0x192, lvl);
            e.set(0, f::HP, 60);
            e.set(0, f::HP_MAX, 60);
            e.tiles[300 * 8 + 5] = 0;
            e.fake.rnd = vec![0; 16];
            let before = e.soldiers[..REC].to_vec();
            e.run(|w, h| crate::ai::blast::ja1_blast_tile(w, h, 300, 300, 0, 8));
            let calls = e.fake.log.iter().filter(|(o, _)| *o != 0).count();
            let fat = e.get16(0, 0x10C) as i32;
            crate::perks::merc_perks_set(false);
            (60 - e.get(0, f::HP) as i32, fat, e.get(0, 0x1C1), e.get(0, 0x1C4), e.soldiers[..REC] == before[..], calls)
        };
        let off = run(crate::perks::KABOOM, 3, false);
        let (r1, r2, r3, other) = (run(crate::perks::KABOOM, 1, true), run(crate::perks::KABOOM, 2, true),
                                   run(crate::perks::KABOOM, 3, true), run(28, 3, true));
        crate::perks::start_levels_set(&[]);
        assert!(off.0 > 0 && off.1 > 0 && off.2 == 1 && off.3 == 1 && !off.4, "1.13b: the gas hurts and tires {off:?}");
        assert_eq!((r1, other), (off, off), "Rank I and another merc: 1.13b");
        assert_eq!((r2.0, r2.1), (off.0 / 2, off.1 / 2), "Rank II: half the gas damage and stun ({r2:?} vs {off:?})");
        assert_eq!((r3.0, r3.1, r3.2, r3.3, r3.4, r3.5), (0, 0, 0, 0, true, 0), "Rank III: gas does nothing");
    }

    /// Insert #14891 TEST PASS: Speck's Steady Hands repair. Profile 35 (personality 4), mech 80 / dex 80, level 3,
    /// kit 0x4B at 100: repair points = 96 (1.13b) -> 144 at Rank II and III (Insert #17216); two items at condition 10 take the points.
    /// Rank I (start level 3), mod off and a non-nervous merc at Rank III all repair 96.
    #[test]
    fn steady_hands_repair() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let run = |start: u8, pers: u8, on: bool| {
            let mut edt = vec![0u8; 64 * 0x5A];
            edt[35 * 0x5A + 0x44] = start;
            crate::perks::start_levels_set(&edt);
            crate::perks::merc_perks_set(on);
            let mut e = floor(0, 100);
            fighter(&mut e, 0);
            e.host_ops = 0;
            e.items[0x10 * 12 + 9] = 1;
            for (o, v) in [(0x17E, 5u8), (0x183, 50), (0x184, 50), (0x18C, 80), (0x190, 80), (0x192, 3), (0x179, 35),
                           (0x19C, pers), (0, 0x4B), (2, 100), (12, 0x10), (13, 1), (14, 10), (84, 0x10), (85, 1),
                           (86, 10)] {
                e.set(0, o, v);
            }
            e.fake.rnd = vec![99];
            e.run(|w, h| crate::ai::duties::ja1_morning_duties(w, h));
            let got = e.get(0, 14) as i32 + e.get(0, 86) as i32 - 20;
            crate::perks::merc_perks_set(false);
            crate::perks::start_levels_set(&[]);
            got
        };
        let off = run(1, 4, false);
        assert_eq!(off, 96, "1.13b repair points");
        assert_eq!(run(1, 4, true), 96 * crate::perks::HANDS_REPAIR.0 / crate::perks::HANDS_REPAIR.1, "Rank III x 3/2");
        assert_eq!(run(2, 4, true), 144, "Rank II x 3/2");
        assert_eq!(run(3, 4, true), off, "Rank I: no repair bonus");
        assert_eq!(run(1, 2, true), off, "not nervous: no repair bonus");
    }

    /// Insert #15515 part 4: Boss's Fix the Unfixable (Rank I first half). Boss (profile 3) mech 80 / dex 80, level 3,
    /// kit 0x4B at 100: 96 points; his place 1 at condition 10 takes 90, the 6 left go to merc 2's place 1 (10 -> 16),
    /// and his kit stays at 100. Mod off or another repair merc: merc 2's item stays at 10 and the kit wears (99).
    #[test]
    fn boss_team_repair() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let run = |prof: u8, on: bool| {
            crate::perks::merc_perks_set(on);
            let mut e = floor(0, 100);
            fighter(&mut e, 0);
            fighter(&mut e, 1);
            e.host_ops = 0;
            e.items[0x10 * 12 + 9] = 1;
            for (o, v) in [(0x17E, 5u8), (0x183, 50), (0x184, 50), (0x18C, 80), (0x190, 80), (0x192, 3), (0x179, prof),
                           (0, 0x4B), (2, 100), (12, 0x10), (13, 1), (14, 10)] {
                e.set(0, o, v);
            }
            for (o, v) in [(0x17E, 0u8), (0x179, 16), (12, 0x10), (13, 1), (14, 10)] {
                e.set(1, o, v);
            }
            e.fake.rnd = vec![0, 0];
            e.run(|w, h| crate::ai::duties::ja1_morning_duties(w, h));
            let got = (e.get(0, 14), e.get(1, 14), e.get(0, 2));
            crate::perks::merc_perks_set(false);
            got
        };
        assert_eq!(run(3, false), (100, 10, 99), "1.13b: own places only, the kit wears");
        assert_eq!(run(3, true), (100, 16, 100), "Boss: the points left go to merc 2, no kit wear");
        assert_eq!(run(2, true), (100, 10, 99), "another merc: 1.13b");
        // merc 2 with health 0 (not in the team pass): his item stays.
        crate::perks::merc_perks_set(true);
        let mut e = floor(0, 100);
        fighter(&mut e, 0);
        e.items[0x10 * 12 + 9] = 1;
        for (o, v) in [(0x17E, 5u8), (0x183, 50), (0x18C, 80), (0x190, 80), (0x192, 3), (0x179, 3), (0, 0x4B), (2, 100),
                       (12, 0x10), (13, 1), (14, 10)] {
            e.set(0, o, v);
        }
        for (o, v) in [(0x183, 0u8), (12, 0x10), (13, 1), (14, 10)] {
            e.set(1, o, v);
        }
        e.run(|w, h| crate::ai::duties::ja1_morning_duties(w, h));
        crate::perks::merc_perks_set(false);
        assert_eq!(e.get(1, 14), 10, "a dead record gets no repair");
    }

    /// Mod merc_perks (Insert #14657): the alone count. Two New turns with slot 0 nervous and alone: 0 -> 1 -> 2 and the
    /// bonus only at 2; a friend in range at a turn end -> 0; a friend's step in range mid-turn (an AP spend) -> 0 and
    /// the tire normal at once; the mod off -> the count never moves.
    #[test]
    fn nervous_alone_count() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut e = floor(0, 100);
        fighter(&mut e, 0);
        fighter(&mut e, 1);
        e.host_ops = 0;
        e.set(0, 0x19C, 4);
        let far = 100 + 56 * 10;
        e.set16(1, f::TILE, far);
        let turn_end = |e: &mut Env| e.run(|w, h| crate::ai::turns::new_turn(w, h, 0) as i32);
        let max = |e: &mut Env| e.run(|w, h| crate::ai::turns::ja1_max_ap(w, h, 0));
        let spend1 = |e: &mut Env| e.run(|w, h| crate::ai::turns::ja1_spend_ap(w, h, 1, 0, 40));
        crate::perks::alone_set(&[]);
        crate::perks::merc_perks_set(false);
        let m_off = max(&mut e);
        turn_end(&mut e);
        turn_end(&mut e);
        assert_eq!(crate::perks::alone_turns(0), 0, "mod off: no count");
        crate::perks::merc_perks_set(true);
        turn_end(&mut e);
        assert_eq!((crate::perks::alone_turns(0), max(&mut e)), (1, m_off));
        turn_end(&mut e);
        assert_eq!((crate::perks::alone_turns(0), max(&mut e)), (2, m_off + crate::perks::ALONE_AP));
        turn_end(&mut e);
        assert_eq!(crate::perks::alone_turns(0), 2, "the count stops at 2");
        spend1(&mut e);
        assert_eq!(crate::perks::alone_turns(0), 2, "a far friend's spend keeps the count");
        e.set16(1, f::TILE, 103);
        assert_eq!(max(&mut e), m_off, "a friend in range: no bonus at once");
        spend1(&mut e);
        assert_eq!(crate::perks::alone_turns(0), 0, "a friend's step in range resets the count");
        e.set16(1, f::TILE, far);
        assert_eq!(max(&mut e), m_off, "alone again: the count starts over");
        turn_end(&mut e);
        e.set16(1, f::TILE, 103);
        turn_end(&mut e);
        assert_eq!(crate::perks::alone_turns(0), 0, "a friend in range at a turn end");
        crate::perks::merc_perks_set(false);
        crate::perks::alone_set(&[]);
    }

    /// Insert #17212: Speck's Nervous Alone in a sector (row 0 of sector_state: byte 0 bit 0 owned, byte 1 living
    /// enemies) and his DAY 4 line in ActiveFrame. Rank II (start level 2, level 3), merc 1 ten rows away.
    /// - Alone in mid-turn: no line, no + AP; after 1 turn end alone both, and the line only once while alone_warned = 1.
    /// - Owned, no enemy = safe: the count goes to 0, nothing. An enemy enters: the count starts at 0. Not owned with no
    ///   enemy: active. Rank I needs 2 turn ends there too. Mod off: the 1.13b line at once, safe sector or not.
    /// - An AP spend in a safe sector clears the count, his own or a friend's.
    #[test]
    fn nervous_alone_safe_sector_and_line() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut e = floor(0, 100);
        fighter(&mut e, 0);
        fighter(&mut e, 1);
        e.host_ops = 0;
        e.set(0, 0x19C, 4);
        e.set(0, 0x179, 35);
        e.set(0, 0x192, 3);
        e.set16(1, f::TILE, 100 + 56 * 10);
        e.fake.ret.insert(op::NEAREST_MERC, 10);
        let start = |k: u8| {
            let mut edt = vec![0u8; 64 * 0x5A];
            edt[35 * 0x5A + 0x44] = k;
            crate::perks::start_levels_set(&edt);
        };
        let turn_end = |e: &mut Env| e.run(|w, h| crate::ai::turns::new_turn(w, h, 0) as i32);
        let max = |e: &mut Env| e.run(|w, h| crate::ai::turns::ja1_max_ap(w, h, 0));
        // (the DAY 4 calls, alone_warned after) of one frame with the flag at `warned`
        let line = |e: &mut Env, warned: u8| {
            e.fake.log.clear();
            let after = e.run(|w, h| {
                unsafe { (*w).alone_warned = warned };
                crate::ai::update::ja1_active_frame(w, h, 0);
                unsafe { (*w).alone_warned }
            });
            (e.fake.log.iter().filter(|(o, a)| *o == op::MERC_MESSAGE && a[1] == 4).count(), after)
        };
        let row = |e: &mut Env, owned: u8, enemies: u8| (e.sectors[0], e.sectors[1]) = (owned, enemies);
        let count = || crate::perks::alone_turns(0);
        crate::perks::merc_perks_set(false);
        crate::perks::alone_set(&[]);
        start(2);
        row(&mut e, 1, 0);
        let (m_off, l_off) = (max(&mut e), line(&mut e, 0));
        crate::perks::merc_perks_set(true);
        row(&mut e, 1, 1);
        let mid = (max(&mut e), line(&mut e, 0));
        turn_end(&mut e);
        let after = (max(&mut e), line(&mut e, 0), line(&mut e, 1));
        row(&mut e, 1, 0);
        let safe = (max(&mut e), line(&mut e, 0));
        turn_end(&mut e);
        let safe_count = count();
        row(&mut e, 1, 1);
        let enters = (max(&mut e), line(&mut e, 0));
        turn_end(&mut e);
        let active = (count(), max(&mut e));
        row(&mut e, 1, 0);
        e.run(|w, h| crate::ai::turns::ja1_spend_ap(w, h, 1, 0, 40));
        let spend = count();
        crate::perks::alone_set(&[1]);
        crate::perks::alone_turn_end(&e.soldiers, true);
        let end_safe = count();
        row(&mut e, 0, 0);
        turn_end(&mut e);
        let not_owned = (count(), max(&mut e));
        // Insert #17281 part 4: the turn end reads the row of the current sector (3), both bytes, and not the row of sector 0.
        let in_3 = |e: &mut Env, r0: [u8; 2], r3: [u8; 2]| {
            e.sectors[..2].copy_from_slice(&r0);
            e.sectors[27..29].copy_from_slice(&r3);
            crate::perks::alone_set(&[]);
            e.run(|w, h| {
                unsafe { (*w).cur_sector = 3 };
                crate::ai::turns::new_turn(w, h, 0)
            });
            count()
        };
        let sector_3 = [in_3(&mut e, [1, 0], [0, 1]), in_3(&mut e, [1, 0], [1, 1]), in_3(&mut e, [0, 1], [1, 0])];
        row(&mut e, 0, 0);
        start(3);
        crate::perks::alone_set(&[]);
        turn_end(&mut e);
        let one = (max(&mut e), line(&mut e, 0));
        turn_end(&mut e);
        let two = (max(&mut e), line(&mut e, 0));
        crate::perks::start_levels_set(&[]);
        crate::perks::merc_perks_set(false);
        crate::perks::alone_set(&[]);
        let m_on = m_off + crate::perks::ALONE_AP;
        assert_eq!(l_off, (1, 1), "mod off: the line at once, in a safe sector too");
        assert_eq!(mid, (m_off, (0, 0)), "Rank II alone in mid-turn");
        assert_eq!(after, (m_on, (1, 1), (0, 1)), "after 1 turn end: + AP and one line");
        assert_eq!((safe, safe_count), ((m_off, (0, 0)), 0), "owned, no enemy: off, count 0");
        assert_eq!(enters, (m_off, (0, 0)), "an enemy enters: the count starts at 0");
        assert_eq!(active, (1, m_on), "owned with 1 enemy: active after the count");
        assert_eq!(spend, 0, "a friend's AP spend in a safe sector clears the count");
        assert_eq!(end_safe, 0, "a turn end in a safe sector clears the count");
        assert_eq!(not_owned, (1, m_on), "not owned, no enemy: active");
        assert_eq!(sector_3, [1, 1, 0], "sector 3: not owned, an enemy, safe");
        assert_eq!((one, two), ((m_off, (0, 0)), (m_on, (1, 1))), "Rank I: 2 turn ends");
    }

    /// Insert #17212: the alone line flag. Mod on: the hour change (day clock step 3) keeps alone_warned = 1, so the
    /// line does not come again on the same day. Mod off: 1.13b clears it each hour.
    #[test]
    fn alone_line_once_a_day() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let hour = |on: bool| {
            crate::perks::merc_perks_set(on);
            let mut e = floor(0, 100);
            let got = e.run(|w, h| unsafe {
                (*w).clock_minute = 59;
                (*w).alone_warned = 1;
                crate::ai::clock::ja1_day_clock(w, h, 1);
                ((*w).day_hours, (*w).alone_warned)
            });
            crate::perks::merc_perks_set(false);
            got
        };
        assert_eq!((hour(true), hour(false)), ((1, 1), (1, 0)));
    }

    /// Mod merc_perks (#76 Insert #14826): Lone Wolf's quieter steps at the Ai level (update.rs walk noise). Wolf in
    /// slot 0 with merc 1 ten rows away: quiet; merc 1 two tiles away, the mod off or another profile: not quiet.
    #[test]
    fn lone_wolf_quiet_record() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut e = floor(0, 100);
        fighter(&mut e, 0);
        fighter(&mut e, 1);
        e.host_ops = 0;
        e.set(0, 0x179, crate::perks::WOLF);
        e.set16(1, f::TILE, 100 + 56 * 10);
        let quiet = |e: &mut Env| e.run(|w, h| Ai::new(w, h, 0).unwrap().lone_quiet());
        crate::perks::merc_perks_set(false);
        let off = quiet(&mut e);
        crate::perks::merc_perks_set(true);
        let alone = quiet(&mut e);
        e.set16(1, f::TILE, 102);
        let near = quiet(&mut e);
        e.set16(1, f::TILE, 100 + 56 * 10);
        e.set(0, 0x179, crate::perks::WOLF + 1);
        let other = quiet(&mut e);
        e.set(0, 0x179, crate::perks::LYNX);
        let lynx = quiet(&mut e);
        crate::perks::merc_perks_set(false);
        assert_eq!((off, alone, near, other, lynx), (false, true, false, false, true));
    }

    /// Mod merc_perks (#76 Insert #14868): a native guide (personality 7, profile 60..63) pays the cut on rough ground
    /// (brush 1600: 4 -> 3, swamp 3600: 8 -> 5), the full price on plain ground and walls; a profile-32 merc with 7,
    /// another trait or the mod off: retail.
    #[test]
    fn native_guide_step_cost() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut e = floor(0, 100);
        fighter(&mut e, 0);
        e.set(0, 0x19C, 7);
        e.set(0, 0x179, 61);
        let mut codes = vec![0u8; TILES * 2];
        for (t, c) in [(101usize, 1600u16), (102, 3600), (103, 1000), (104, 25500)] {
            codes[2 * t..2 * t + 2].copy_from_slice(&c.to_le_bytes());
        }
        let cp = codes.as_mut_ptr();
        let cost = |e: &mut Env| -> Vec<i32> {
            e.run(|w, h| {
                unsafe { (*w).move_codes = cp };
                let a = Ai::new(w, h, 0).unwrap();
                (101..=104).map(|t| a.step_cost(t, 0, 0, 0)).collect()
            })
        };
        crate::perks::merc_perks_set(false);
        let off = cost(&mut e);
        crate::perks::merc_perks_set(true);
        let guide = cost(&mut e);
        e.set(0, 0x179, 32);
        let hector = cost(&mut e);
        e.set(0, 0x179, 61);
        e.set(0, 0x19C, 0);
        let plain = cost(&mut e);
        crate::perks::merc_perks_set(false);
        assert_eq!(off, [4, 8, 2, 100]);
        assert_eq!(guide, [3, 5, 2, 100]);
        assert_eq!((hector, plain), (off.clone(), off));
    }

    /// Mod merc_perks (Insert #15906 part 1): Wink's pitch AP. Slot 0 as Wink (start level 1) with dexterity 68 and a
    /// rock 0x5D (kind 0x95): the throw AP is the 1.13b price x 3 / 4, 2 / 3, 1 / 2 at level 1 / 2 / 3, rounded up; a
    /// grenade 0x18, another profile and the mod off pay the 1.13b price.
    #[test]
    fn pitcher_pitch_ap() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut e = floor(0, 100);
        fighter(&mut e, 0);
        e.host_ops = 0;
        e.set(0, 0x179, crate::perks::WINK);
        e.set(0, 0x18C, 68);
        e.items[0x5D * 12 + 2] = 0x95;
        e.items[0x18 * 12 + 2] = 0x95;
        let mut edt = vec![0u8; 64 * 0x5A];
        edt[crate::perks::WINK as usize * 0x5A + 0x44] = 1;
        crate::perks::start_levels_set(&edt);
        let ap = |e: &mut Env, item: u8, level: u8| {
            e.set(0, 0, item);
            e.set(0, 0x192, level);
            e.run(|w, h| Ai::new(w, h, 0).unwrap().throw_ap())
        };
        crate::perks::merc_perks_set(false);
        let off = ap(&mut e, 0x5D, 2);
        crate::perks::merc_perks_set(true);
        let got = ([1, 2, 3].map(|l| ap(&mut e, 0x5D, l)), ap(&mut e, 0x18, 3));
        e.set(0, 0x179, crate::perks::WINK + 1);
        let other = ap(&mut e, 0x5D, 2);
        crate::perks::merc_perks_set(false);
        crate::perks::start_levels_set(&[]);
        assert!(off >= 4, "1.13b throw AP {off}");
        assert_eq!(got, ([(off * 3 + 3) / 4, (off * 2 + 2) / 3, (off + 1) / 2], off));
        assert_eq!(other, off);
    }

    /// Mod merc_perks (Insert #15906 part 2 rules 2 + 3, addendum #15919): Raffi (profile 28). Tiles: brush 1600, a
    /// swim tile (5000, t0 0x9C class 9), the same water with t1 0x10 (wading, no swim), plain 1000. No armour + no
    /// vest: Native cut and half swim; pocket vest: Native only; Shielded Vest: neither; Kevlar or a helmet only:
    /// swim only. Another profile, the mod off: retail.
    #[test]
    fn knife_surgeon_rough_and_swim_cost() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut e = floor(0, 100);
        fighter(&mut e, 0);
        e.set(0, 0x179, crate::perks::RAFFI);
        let mut codes = vec![0u8; TILES * 2];
        for (t, c) in [(101usize, 1600u16), (102, 5000), (103, 5000), (104, 1000)] {
            codes[2 * t..2 * t + 2].copy_from_slice(&c.to_le_bytes());
        }
        e.tiles[102 * 8] = 0x9C;
        e.tiles[103 * 8] = 0x9C;
        e.tiles[103 * 8 + 1] = 0x10;
        e.t0c[0x9C] = 9;
        let cp = codes.as_mut_ptr();
        let cost = |e: &mut Env| -> Vec<i32> {
            e.run(|w, h| {
                unsafe { (*w).move_codes = cp };
                let a = Ai::new(w, h, 0).unwrap();
                (101..=104).map(|t| a.step_cost(t, 0, 0, 0)).collect()
            })
        };
        crate::perks::merc_perks_set(false);
        let off = cost(&mut e);
        crate::perks::merc_perks_set(true);
        let bare = cost(&mut e);
        // Plain ground (extra 2) is no Native cut: the step must not mark the trait found.
        crate::perks::found_clear();
        let plain = e.run(|w, h| {
            unsafe { (*w).move_codes = cp };
            Ai::new(w, h, 0).unwrap().step_cost(104, 0, 0, 0)
        });
        let plain_found = crate::perks::found(crate::perks::RAFFI) & crate::perks::FOUND_MOD;
        let kit = |e: &mut Env, o: usize, t: u8| {
            for x in [0x18usize, 0x3C, 0x48] {
                e.set(0, x, 0);
            }
            if t != 0 {
                e.set(0, o, t);
                e.set(0, o + 2, 100);
            }
            cost(e)
        };
        let pocket = kit(&mut e, 0x48, 0x32);
        let shield = kit(&mut e, 0x48, 0x31);
        let kevlar = kit(&mut e, 0x3C, 0x2D);
        let helmet = kit(&mut e, 0x18, 0x23);
        kit(&mut e, 0x18, 0);
        e.set(0, 0x179, crate::perks::RAFFI + 1);
        let other = cost(&mut e);
        crate::perks::merc_perks_set(false);
        assert_eq!(off, [4, 7, 7, 2]);
        assert_eq!(bare, [3, 3, 5, 2]);
        assert_eq!((plain, plain_found), (2, 0));
        assert_eq!(pocket, [3, 5, 5, 2]);
        assert_eq!(shield, off);
        assert_eq!((kevlar, helmet), (vec![4, 4, 7, 2], vec![4, 4, 7, 2]));
        assert_eq!(other, off);
    }

    /// Mod merc_perks (Insert #14316 slice 3): Turtle's Bastion. Profile 48 at the floor of 8 max AP: no armour 8, a
    /// worn helmet at condition 0 9, the c14280 full kit (body 60 + helmet 15 + vest 20 = 95 at condition 100) 17;
    /// mod off or another profile: 8.
    #[test]
    fn bastion_max_ap() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut e = floor(0, 100);
        fighter(&mut e, 0);
        e.host_ops = 0;
        for (o, v) in [(0x192, 1), (0x18B, 10), (0x18C, 10)] {
            e.set(0, o, v); // weak: Max AP at the floor of 8
        }
        e.set(0, 0x179, 48);
        let max = |e: &mut Env| e.run(|w, h| crate::ai::turns::ja1_max_ap(w, h, 0));
        crate::perks::merc_perks_set(true);
        let bare = max(&mut e);
        e.set(0, 0x18, 0x26); // helmet, condition 0
        let worn = max(&mut e);
        for (o, t) in [(0x18, 0x26), (0x3C, 0x30), (0x48, 0x31)] {
            e.set(0, o, t);
            e.set(0, o + 2, 100);
        }
        let full = max(&mut e);
        // Insert #14879: the basic kit (helmet 0x23 + Kevlar 0x2D at condition 100, armour 25) = 13 (old curve 11)
        e.set(0, 0x48, 0);
        for (o, t) in [(0x18, 0x23), (0x3C, 0x2D)] {
            e.set(0, o, t);
            e.set(0, o + 2, 100);
        }
        let basic = max(&mut e);
        e.set(0, 0x179, 47);
        let other = max(&mut e);
        e.set(0, 0x179, 48);
        crate::perks::merc_perks_set(false);
        let off = max(&mut e);
        assert_eq!((bare, worn, full, basic, other, off), (8, 9, 17, 13, 8, 8));
    }

    /// Mod merc_perks (Insert #14316 slice 4): Raffi's Knife Surgeon. Slot 0 profile 28 with a knife: the blow AP is
    /// the retail ShotAP x 3 / 4 rounded up; MeleeChance takes agility x 3 + dexterity (agility 80, dexterity 20:
    /// a higher chance). A gun, another profile or the mod off: retail.
    #[test]
    fn knife_surgeon_ap_and_chance() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut e = floor(0, 100);
        fighter(&mut e, 0);
        fighter(&mut e, 2);
        e.host_ops = 0;
        e.set(0, 0, 0x0F);
        e.set(0, 2, 100);
        e.set(0, 0x18B, 80); // agility
        e.set(0, 0x18C, 20); // dexterity
        e.set(0, 0x179, 28);
        e.weapons[0x0F * 6] = 4;
        e.weapons[0x0F * 6 + 3] = 7;
        let ap = |e: &mut Env| e.run(|w, h| crate::ai::attack::ja1_shot_ap(w, h, 0, 103));
        let ch = |e: &mut Env| e.run(|w, h| crate::ai::attack::ja1_melee_chance(w, h, 0, 2, 0));
        crate::perks::merc_perks_set(false);
        let (ap_off, ch_off) = (ap(&mut e), ch(&mut e));
        crate::perks::merc_perks_set(true);
        let (ap_on, ch_on) = (ap(&mut e), ch(&mut e));
        e.set(0, 0x179, 27);
        let (ap_other, ch_other) = (ap(&mut e), ch(&mut e));
        crate::perks::merc_perks_set(false);
        assert!(ap_off >= 4, "retail blow AP {ap_off}");
        assert_eq!(ap_on, (ap_off * 3 + 3) / 4);
        assert!(ch_on > ch_off, "chance {ch_on} vs {ch_off}");
        assert_eq!((ap_other, ch_other), (ap_off, ch_off));
        assert_eq!((crate::perks::knife_ap(6), crate::perks::knife_ap(7), crate::perks::knife_ap(1)), (5, 6, 1));
        // Insert #14891: Rank II and III (level 3 over start 2 / 1) add KNIFE_HIT_RANK (+ 10) to the knife chance.
        e.set(0, 0x179, 28);
        e.set(0, 0x192, 3);
        crate::perks::merc_perks_set(true);
        let mut ranked = vec![];
        for start in [3u8, 2, 1] {
            let mut edt = vec![0u8; 64 * 0x5A];
            edt[28 * 0x5A + 0x44] = start;
            crate::perks::start_levels_set(&edt);
            ranked.push(ch(&mut e));
        }
        crate::perks::start_levels_set(&[]);
        crate::perks::merc_perks_set(false);
        assert_eq!(ranked, vec![ch_on, (ch_on + 10).min(99), (ch_on + 10).min(99)], "Rank I / II / III");
        assert!(ch_on < 90, "the chance leaves room for the bonus: {ch_on}");
    }

    #[test]
    fn action_ap_runs_library_shot_ap() {
        let mut e = ap_env(0x92);
        fighter(&mut e, 40);
        e.host_ops = 0;
        e.set16(40, f::ANIM, 4);
        e.weapons[5 * 6 + 3] = 10;
        let sap = e.run(|w, h| crate::ai::attack::ja1_shot_ap(w, h, 40, 103));
        e.fake.log.clear();
        assert_eq!(ap(&mut e, 103, 1), (sap + 7) & 0xFF);
        assert!(e.fake.log.is_empty());
    }

    #[test]
    fn reserve_ap_runs_library_action_ap() {
        let mut e = ap_env(0x92);
        e.set16(40, f::ANIM, 4);
        e.run(|w, h| crate::sector::ja1_reserve_ap(w, h, 40));
        assert_eq!(e.soldiers[40 * REC + 0xEF], 10);
        assert_eq!(e.fake.log, vec![(op::SHOT_AP, vec![40, NONE as i32])]);
    }
}

#[cfg(test)]
mod guard_world_tests {
    use super::*;
    fn host() -> Ja1Host {
        Ja1Host { ctx: std::ptr::null_mut::<std::os::raw::c_void>(), random: None, call: None, host_ops: 0 }
    }

    #[test]
    fn guard_sector_byte_range() {
        // Port rule (SPEC GAP): a current sector of 80 and up reads 0; the row after sector 79 holds 5.
        let mut tab = vec![0u8; (SECTORS + 1) * 9];
        tab[79 * 9 + 1] = 3;
        tab[80 * 9 + 1] = 5;
        let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
        let h = host();
        let ai = Ai { w: &mut *w, h: &h, s: 0 };
        w.cur_sector = 79;
        assert_eq!(ai.sector_byte(tab.as_mut_ptr(), 9, 1), 3);
        w.cur_sector = 80;
        assert_eq!(ai.sector_byte(tab.as_mut_ptr(), 9, 1), 0);
    }
}

/// TileStandable 0x23538 (ai.md "Tile standable"); the C entry is for ai_diff tile_standable (Insert #14709 part 1).
/// SPEC GAP: a null world / host gives 0.
#[no_mangle]
pub extern "C" fn ja1_tile_standable(w: *mut Ja1World, h: *const Ja1Host, tile: i32) -> i32 {
    Ai::new(w, h, 0).map_or(0, |a| std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| a.tile_standable(tile))).unwrap_or(0))
}
