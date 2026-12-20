//! Play (docs/spec/world_load.md section 8): the front-end as host during play, and the library's move order,
//! timer tick and frame on a `World`.

mod cb;
mod host;
mod runtime;
mod script;
mod session;
#[cfg(test)]
mod tests;

pub use host::{
    battle_text, can_traverse, clock_text, concussion_box, concussion_text, dead_text, effect_hit_due,
    encode_name, fire_tile, guards_text, hears_short, hears_text, loss_pass, loss_set, loss_timer_tick,
    merc_quote, merc_text, message_text, name_voice, nearby_box, npc_quote, puff, quest_record, queue_quote,
    record_replay_event, replay_count, replay_shown, replay_steps, say_args, sees_text, set_quote,
    show_paths_off, space_blocked, stash_put, stash_take, stop_redraw, timer_gates_open, toggle_text,
    walter_files, cursor_back_host, cursor_back_raw,
    AnimTimers, Banner, BattleEv, LossShow, MercSay, PlayHost, ReplayEv, SelectUi, TileAnim,
    FIRE_FRAMES, FIRE_TABLE, FIRE_TABLE_COUNT, FX_ANIM_COUNT, FX_REC, NEARBY_MSG, NOISE_LINE_CHARS, NO_COMPRESS,
    NO_TILE, RIPPLE_FRAMES, RIPPLE_TABLE, RIPPLE_TABLE_COUNT, STATUS_MS, TILE_ANIMS,
};
pub(crate) use session::tile_dist;
pub use session::Session;
pub use runtime::{
    can_act, can_choose, middle_face_inputs, no_edge_point, panel_countdown, pick_screen_drawn, popup_of,
    quiet_pickup_on, soldier_tile, take_click_panel_now, timer_ticks, turn_warn_switches, walk,
    EdgeDrag, Input, Play,
};
pub use script::{parse_script, run_script, run_script_part, script_report, Cmd, LATCH_POLL, PROF_POLL, WHEEL_POLL};
