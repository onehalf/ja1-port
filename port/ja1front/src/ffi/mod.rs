//! C FFI entry points (`ja1f_*`) and `#[repr(C)]` test-harness structs for `libja1front`.

use crate::{E_ARG, E_PANIC};
use std::ffi::{c_char, CStr};
use std::panic::catch_unwind;

mod media;
mod play_state;
mod screens;
mod strategic;
mod tactical;

#[cfg(test)]
pub(crate) use play_state::put_fields;
pub use tactical::{Ja1fScene, ja1f_render_scene, ja1f_hover, ja1f_press_walks, ja1f_click, ja1f_cursor_draw, ja1f_view_pose, Ja1fPanel, ja1f_draw_slot, ja1f_draw_switch, Ja1fFrame, ja1f_tactical_frame, ja1f_draw_popup, ja1f_popup, ja1f_popup_draw, Ja1fInventory, Ja1fInventoryOut, ja1f_draw_inventory, Ja1fStrips, Ja1fStripsOut, ja1f_poll_shape, ja1f_pointer_shape, ja1f_pointer_held, ja1f_turn_mouse, ja1f_top_row_hidden, ja1f_hide_mouse, ja1f_mouse_redraw, ja1f_mouse_clamp, ja1f_cursor_after, ja1f_pick_screen_drawn, ja1f_mouse_op_place, ja1f_mouse_op_limit, ja1f_map_limit_step, ja1f_draw_strips, ja1f_prompt_mouse, ja1f_item_mouse, ja1f_tile_popup, ja1f_overview, ja1f_tactical_tile, ja1f_cursor_move_state, ja1f_cursor_mode_set, ja1f_overview_tile, ja1f_slot_mouse, ja1f_strip_buttons, ja1f_cursor_back, ja1f_cursor_back_host, ja1f_frame_shade, ja1f_tactical_key};
pub use strategic::{ja1f_island_map, ja1f_map_open, ja1f_replay_draw, ja1f_replay_anim, ja1f_replay_init, ja1f_replay_sounds, ja1f_replay_seq, ja1f_map_panel, ja1f_map_field, ja1f_replay_fields, ja1f_processing, ja1f_map_sector, ja1f_map_frame, ja1f_battle_box, ja1f_salary, ja1f_payroll, ja1f_assign_map, ja1f_duty_script, ja1f_assign_select, ja1f_assign_panel, ja1f_assign_hover, ja1f_assign_items, ja1f_ledger, ja1f_sunrise_screen, ja1f_live_mercs, ja1f_new_game_tail, ja1f_payroll_fire, ja1f_xp_count, ja1f_map_water, ja1f_map_pass, ja1f_trav_prompt, ja1f_trav_picture, ja1f_dayend_run, ja1f_guard_picture, ja1f_guard_clicks, ja1f_assign_start, ja1f_guard_cell, ja1f_guard_steps, ja1f_map_key, ja1f_map_tab_switch, ja1f_replay_record, ja1f_salary_button_hit, ja1f_replay_tail, ja1f_map_cell};
pub use screens::{ja1f_flc_head, ja1f_flc, ja1f_film_trace, ja1f_any_game_save, ja1f_ask_abort, ja1f_hired_this_visit, ja1f_office_cycle, ja1f_office_highlight, ja1f_program_start, ja1f_allow_save_mode, ja1f_slot_view, ja1f_loadgame, ja1f_start_plan, ja1f_ctl_mouse_box, ja1f_ctl_shell, ja1f_message_box, ja1f_question, ja1f_face_question, ja1f_item_info, ja1f_tooltip, ja1f_switchbox, ja1f_ctlpanel_open, ja1f_ctlpanel_pass, ja1f_office, ja1f_office_pass, ja1f_game_over, ja1f_slots, ja1f_wipe, ja1f_dg_trip, ja1f_aim_stats, ja1f_aim_button, ja1f_aim_salary, ja1f_fade, ja1f_aim_quote_text, ja1f_playloop_run, ja1f_menu_run, ja1f_drag_run, ja1f_confirm, ja1f_question_key, ja1f_flipin, ja1f_flip_steps, ja1f_aim_show, ja1f_aim_page, ja1f_aim_face_click, ja1f_aim_count, ja1f_talk_box, ja1f_main_menu, ja1f_aim_talk, ja1f_continue_prompt, ja1f_exit_prompt, ja1f_office_init, ja1f_confirm_click, ja1f_slot_headers, ja1f_go_screen, ja1f_aim_leave, ja1f_aim_bio, ja1f_game_file};
pub use play_state::{ja1f_debug_pages, ja1f_opp_lists, ja1f_tmp_file, ja1f_stash_clear, ja1f_stash_load, ja1f_stash_save, ja1f_sector_reset, ja1f_random, ja1f_pause_set, ja1f_puff, ja1f_cmd_word, ja1f_sector_dat_name, ja1f_pause_op, ja1f_inv_grade_name, ja1f_toggle_text, ja1f_quick_fields, ja1f_day_fields, ja1f_enter_fields, ja1f_squadlost_fields, ja1f_hired_text, ja1f_sees_text, ja1f_weapon_text, ja1f_guards_text, ja1f_hears_text, ja1f_battle_text, ja1f_message_text, ja1f_banner, ja1f_nearby_msg, ja1f_sight_head, ja1f_quick_rewrite, ja1f_inv_after, ja1f_inv_before, ja1f_full_clips, ja1f_guide_nick, ja1f_again_text, ja1f_inv_image, ja1f_find_member, ja1f_inv_extra_name, ja1f_inv_extra, ja1f_quest_record, ja1f_clear_marks, ja1f_init_temp_files, ja1f_key_s, ja1f_stop_walk, ja1f_redraw_choice, ja1f_restore_steps, ja1f_quick_after, ja1f_waitms, ja1f_waitkey, ja1f_button_hold, ja1f_esc_pressed, ja1f_retreat_line, ja1f_merc_text, LossIo, ja1f_loss_step, ja1f_main_words, TimerIo, ja1f_timer_step, ja1f_tile_anim_start, ja1f_merc_sees, ja1f_stop_redraw, ja1f_tmp_chunks, ja1f_key_flags};
pub use media::{ja1f_volume_key, ja1f_queue_quote, ja1f_bitmap_number, ja1f_sound_volumes, ja1f_take_face_lights, ja1f_balloon_view, ja1f_set_roofs, ja1f_render_view, ja1f_palette, ja1f_terrain_load, ja1f_common_remap, ja1f_tileset, ja1f_face, ja1f_fonts, ja1f_start_music, ja1f_face_light, ja1f_screen_faces, ja1f_quote_plan, ja1f_speech_wait, ja1f_speech_balloon, ja1f_sector_balloon, ja1f_npc_balloon, ja1f_npc_sub_waits, ja1f_npc_parts, ja1f_npc_quote, ja1f_npc_waits, ja1f_sanim, ja1f_santino_balloon, ja1f_balloon_wait, ja1f_opl_render, ja1f_mdi, ja1f_picture_size, ja1f_pal_rotate, ja1f_complain_quote, ja1f_raise_name_voice, ja1f_raise_quote, ja1f_offset_bank, ja1f_panel_sheet, ja1f_speech_seek, ja1f_tiles_name, ja1f_team_quote, ja1f_snd_plan, ja1f_face_kind, ja1f_face_clear, ja1f_music_file, ja1f_music_ops, ja1f_xmi_form, ja1f_music_fade, ja1f_sfx_ops, ja1f_voice, ja1f_item_voice_list, ja1f_door_base, ja1f_draw_text, ja1f_face_xy, ja1f_sound_setup, ja1f_lip_release};

unsafe fn cstr<'a>(p: *const c_char) -> Option<&'a str> {
    if p.is_null() {
        return None;
    }
    CStr::from_ptr(p).to_str().ok()
}


pub(super) fn guard(f: impl FnOnce() -> i32 + std::panic::UnwindSafe) -> i32 {
    catch_unwind(f).unwrap_or(E_PANIC)
}


pub(super) unsafe fn write_out(t: &str, out: *mut u8, cap: i32) -> i32 {
    if t.len() + 1 > cap.max(0) as usize {
        return -1;
    }
    std::ptr::copy_nonoverlapping(t.as_ptr(), out, t.len());
    *out.add(t.len()) = 0;
    t.len() as i32
}


pub(super) unsafe fn put_text(t: &[u8], out: *mut u8, max: i32) -> i32 {
    if out.is_null() || max < 0 || t.len() > max as usize {
        return E_ARG;
    }
    std::ptr::copy_nonoverlapping(t.as_ptr(), out, t.len());
    t.len() as i32
}

