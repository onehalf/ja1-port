use crate::host::{Ja1Host, Ja1World, Ja1WorldExt};
use crate::invscreen::InvScreen;
use crate::world::World;
use ja1logic::ffi::{
    ja1_act_item, ja1_aim_refusal_rule, ja1_anim_set, ja1_break_object, ja1_click, ja1_day_bonus, ja1_day_end,
    ja1_day_end_accounts, ja1_day_replay, ja1_day_start, ja1_day_verdict, ja1_debug_heal, ja1_effect_pass,
    ja1_end_turn, ja1_escape_stop, ja1_explode, ja1_first_merc, ja1_frame, ja1_fuses, ja1_guard_close,
    ja1_guide_advice, ja1_hide_path_marks, ja1_hit_location, ja1_inventory_screen, ja1_kill, ja1_leave_path,
    ja1_leave_sector, ja1_leave_tests, ja1_loop_head, ja1_map_click, ja1_map_start, ja1_morning, ja1_move_ap,
    ja1_move_order, ja1_new_turn, ja1_next_enemy, ja1_next_merc, ja1_next_turn, ja1_performance_rating,
    ja1_perk_sight, ja1_put_item, ja1_replace_soldier, ja1_reserve_ap, ja1_revive_roll, ja1_select_merc,
    ja1_select_soldier, ja1_shot_ap, ja1_stat_changes, ja1_story_find, ja1_strategic_open, ja1_strip_click,
    ja1_sunrise, ja1_swap_places, ja1_take_damage, ja1_teleport, ja1_tick, ja1_tile_dist, ja1_time_compress,
    ja1_traverse, ja1_traverse_edge, ja1_traverse_in, ja1_traverse_out, ja1_turn_sightings, ja1_update_end,
    ja1_win_vars,
};
use std::ffi::c_void;
use super::cb::cb_call;
use super::runtime::{
    can_act, can_choose, ctrl_f_runs, ctrl_t_next_turn, enter_runs, fast_fire_on, finder_fit,
    strip_press_shapes, swap_runs,
};
use super::host::*;

/// TileDistance in the library.
pub(crate) fn tile_dist(a: i32, b: i32) -> i32 {
    ja1_tile_dist(a, b)
}

/// The map (8 bytes per tile) and the items of sector `from` (0-based) that the squad left: the CD's map with `tmp` on it.
pub(super) fn left_map(common: &crate::data::Common, from: u8, tmp: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let mut tiles = vec![0u8; 8 * 3136];
    common.fill_map(from as usize + 1, &mut tiles);
    let ground = crate::host::read_tmp_file(tmp, &mut tiles);
    (tiles, ground)
}

/// One library call session on `w`: the C world view is made at the start and stored back at the end.
pub struct Session<'a> {
    pub(super) w: &'a mut World,
    pub(super) cw: Ja1World,
    pub(super) h: Ja1Host,
    /// cursor.md "ALL-move": the next press's walk moves the squad.
    pub squad: i32,
}

impl<'a> Session<'a> {
    pub fn new(w: &'a mut World, host: &'a mut PlayHost) -> Session<'a> {
        let cw = Ja1World::view(w);
        host.stash = std::mem::take(&mut w.stash_records);
        host.last_quote = w.last_quote;
        host.last_member = w.quote_member;
        // host_ops 0: every library op runs in the library.
        let h = Ja1Host { ctx: host as *mut PlayHost as *mut c_void, random: Some(cb_random), call: Some(cb_call), host_ops: 0 };
        Session { w, cw, h, squad: 0 }
    }

    /// CursorModeSet? 0x1C438 of slot `slot` with mode `mode`.
    pub fn cursor_mode_set(&mut self, st: &mut crate::cursor::CursorState, slot: i32, mode: i32) {
        self.bind();
        crate::cursor::click_panel(st, &mut self.cw, &self.h, slot, mode);
    }

    /// `cursor::move_cursor_state` for record `slot` (MoveCursorState 0x1C464).
    pub fn cursor_state_move(&mut self, st: &mut crate::cursor::CursorState, slot: usize) {
        self.bind();
        crate::cursor::move_cursor_state(st, &mut self.cw, &self.h, slot);
    }

    /// Points the host at this session's world (the address of `cw` can change when the session moves).
    pub(super) fn bind(&mut self) {
        // SAFETY: `ctx` is the session's PlayHost; no library call runs now.
        unsafe { (*(self.h.ctx as *mut PlayHost)).world = &mut self.cw };
    }

    /// The cursor steps on this session: the Control Panel's switches, no key held, no drag, one merc.
    pub(super) fn cursor<'b>(&'b mut self, st: &'b mut crate::cursor::CursorState, hs: &'b mut crate::cursor::HoverState,
                             gv_t3: &'b [u8; 256]) -> crate::cursor::Hover<'b> {
        crate::cursor::Hover { w: &mut self.cw, h: &self.h, st, hs, gv_t3, shift: false, alt: false,
                               confirm_move: self.w.opt_confirm_move != 0, fast_fire: fast_fire_on(self.w), drag: 0, squad: 0, aim_next: 0 }
    }

    /// One cursor.md "Hover" step at tile `t`.
    pub fn hover(&mut self, st: &mut crate::cursor::CursorState, hs: &mut crate::cursor::HoverState, gv_t3: &[u8; 256],
                 t: i32, shift: bool, alt: bool) {
        self.bind();
        let mut hv = self.cursor(st, hs, gv_t3);
        (hv.shift, hv.alt) = (shift, alt);
        hv.step(t);
    }

    /// TacticalKeyHandler 0x13490, the mouse off the map (cursor::off_map): the unlight, the path marks and the
    /// cursor tile go, over_map = 0, once after the mouse left the map.
    pub fn off_map(&mut self, st: &mut crate::cursor::CursorState, hs: &mut crate::cursor::HoverState) {
        self.bind();
        crate::cursor::off_map(st, hs, &mut self.cw, &self.h);
    }

    /// panel.md "The overview mouse step" at the overview point of tile `t` (mode 0); see `Hover::overview`.
    #[allow(clippy::too_many_arguments)]
    pub fn overview_mouse(&mut self, st: &mut crate::cursor::CursorState, hs: &mut crate::cursor::HoverState, gv_t3: &[u8; 256],
                          ov: &mut crate::viewmode::OvMouse, t: i32, buttons: i32, shift: bool, alt: bool, drag: i32)
                          -> (crate::cursor::ClickOut, bool) {
        self.bind();
        // OverviewMouse 0x24645: the overview step counts as the mouse on the map (0x14308 reads it when the mouse leaves).
        st.over_map = 1;
        let squad = self.squad;
        let mut hv = self.cursor(st, hs, gv_t3);
        (hv.shift, hv.alt, hv.drag, hv.squad) = (shift, alt, drag, squad);
        let (x, y) = crate::viewmode::overview_point(t);
        hv.overview(ov, x, y, buttons)
    }

    /// `Hover::press_walks`: does a left press at `t` start the edge drag?
    #[allow(clippy::too_many_arguments)]
    pub fn press_walks(&mut self, st: &mut crate::cursor::CursorState, hs: &mut crate::cursor::HoverState, gv_t3: &[u8; 256],
                       t: i32, shift: bool, alt: bool) -> bool {
        self.bind();
        let drag = 0;
        let squad = self.squad;
        let mut hv = self.cursor(st, hs, gv_t3);
        (hv.shift, hv.alt, hv.drag, hv.squad) = (shift, alt, drag, squad);
        hv.press_walks(t)
    }

    /// `viewmode::press_walks` for overview tile `t`.
    pub fn overview_press_walks(&mut self, t: i32) -> bool {
        let o = if (0..3136).contains(&t) { self.w.tiles[8 * t as usize + 5] & 0x7F } else { 0x40 };
        let k = self.w.selected as usize;
        let hp = if k < 48 { self.w.soldiers[k * 512 + 0x183] as i8 as i32 } else { 0 };
        // SPEC GAP: occupants 0x30..0x3F / 0x80.. have no record here; read their visible byte as 0 (walk, as 1.13b).
        let vis = if (o as usize) < 48 { self.w.soldiers[o as usize * 512 + 0x9C] as i8 as i32 } else { 0 };
        crate::viewmode::press_walks(o, hp, vis)
    }

    /// One cursor.md "Clicks" press at tile `t` (left, or right when `right`: the hold starts, mouse y = `y`).
    #[allow(clippy::too_many_arguments)]
    pub fn press(&mut self, st: &mut crate::cursor::CursorState, hs: &mut crate::cursor::HoverState, gv_t3: &[u8; 256],
                 t: i32, shift: bool, alt: bool, right: bool, y: i32, drag: i32) -> crate::cursor::ClickOut {
        self.bind();
        let squad = self.squad;
        let mut hv = self.cursor(st, hs, gv_t3);
        (hv.shift, hv.alt, hv.drag, hv.squad) = (shift, alt, drag, squad);
        if right { hv.right(t, y) } else { hv.left(t) }
    }

    /// The answer to an open aim or confirm (cursor.md "Clicks").
    pub fn answer(&mut self, st: &mut crate::cursor::CursorState, hs: &mut crate::cursor::HoverState, gv_t3: &[u8; 256],
                  wait: crate::cursor::ClickWait, a: crate::cursor::Answer) -> crate::cursor::ClickOut {
        self.bind();
        let mut hv = self.cursor(st, hs, gv_t3);
        hv.answer(wait, a)
    }

    /// Port fix P30: the fire orders that wait for the end of an attack (`Hover::kept_orders`).
    pub fn kept_orders(&mut self, st: &mut crate::cursor::CursorState, hs: &mut crate::cursor::HoverState, ticks: i32) -> Option<String> {
        self.bind();
        let mut hv = crate::cursor::Hover { w: &mut self.cw, h: &self.h, st, hs, gv_t3: &[0; 256], shift: false, alt: false,
                                                  confirm_move: false, fast_fire: false, drag: 0, squad: 0, aim_next: 0 };
        hv.kept_orders(ticks)
    }

    /// #80 mod hold_actions: the release of an open hold moved Right (`Hover::hold_right`).
    pub fn hold_right(&mut self, st: &mut crate::cursor::CursorState, hs: &mut crate::cursor::HoverState, gv_t3: &[u8; 256],
                      g: crate::cursor::Hold, y: i32) -> crate::cursor::ClickOut {
        self.bind();
        let mut hv = self.cursor(st, hs, gv_t3);
        hv.hold_right(g, y)
    }

    /// #80 mod `hold_actions`: the release of a hold moved Up (Hover::hold_up).
    pub fn hold_up(&mut self, st: &mut crate::cursor::CursorState, hs: &mut crate::cursor::HoverState, gv_t3: &[u8; 256],
                   g: crate::cursor::Hold, y: i32) -> crate::cursor::ClickOut {
        self.bind();
        let mut hv = self.cursor(st, hs, gv_t3);
        hv.hold_up(g, y)
    }

    /// #80 mod `hold_actions`: the Up action of a hold on T (the hint box row).
    pub fn up_action(&mut self, st: &mut crate::cursor::CursorState, hs: &mut crate::cursor::HoverState, gv_t3: &[u8; 256],
                     t: i32) -> crate::cursor::UpAction {
        self.bind();
        let hv = crate::cursor::Hover { w: &mut self.cw, h: &self.h, st, hs, gv_t3, shift: false, alt: false,
                                               confirm_move: false, fast_fire: false, drag: 0, squad: 0, aim_next: 0 };
        hv.up_action(t)
    }

    /// strategic.md "The guard screen", Close: the guards set off (op 82 merc_dies runs in the library).
    pub fn guard_close(&mut self, g: &mut crate::mapui::guard::GuardScreen) {
        self.bind();
        // SAFETY: as in move_order; `g` is the open screen's state.
        ja1_guard_close(&mut self.cw, &self.h, g)
    }

    /// `ja1_move_order (slot, tile, marker, sneak, byte177, alt, squad)`.
    #[allow(clippy::too_many_arguments)]
    /// `ja1_explode` (combat.md "Explosion, exact steps").
    /// Script line `mine TILE COND`: a set mine (item 0x11, count 1, condition COND, byte 6 0xFF) on TILE, as the
    /// sector maps lay them (sector_start.md Put item, exact 1).
    pub fn put_mine(&mut self, tile: i32, cond: i32) {
        self.put_ground(tile, 0x11, cond, 0xFF)
    }

    /// One item (type, count 1, condition) put on the tile with byte 6 = b6.
    pub fn put_ground(&mut self, tile: i32, ty: i32, cond: i32, b6: i32) {
        let mut item = [0u8; 12];
        item[0] = ty as u8;
        item[1] = 1;
        item[2] = cond as u8;
        // SAFETY: as in move_order.
        self.bind();
        ja1_put_item(&mut self.cw, &self.h, tile, item.as_ptr(), b6, 1, 0, 0)
    }

    pub fn explode(&mut self, thrower: i32, tile: i32, kind: i32, hit: i32) {
        // SAFETY: as in move_order.
        self.bind();
        ja1_explode(&mut self.cw, &self.h, thrower, tile, kind, hit)
    }

    pub fn move_order(&mut self, slot: i32, tile: i32, marker: i32, sneak: i32, byte177: i32, alt: i32, squad: i32) -> i32 {
        // SAFETY: `cw` points into the buffers of `w` (borrowed mutably for the session's life); the host
        // callbacks do not touch the world.
        self.bind();
        ja1_move_order(&mut self.cw, &self.h, slot, tile, marker, sneak, byte177, alt, squad)
    }

    /// The library's Timer tick, then (under the same gates as its steps 1-2: round_lock2 = 0 and round_lock = 0)
    /// the front-end's animation timers.
    pub fn tick(&mut self) {
        // Check aid (window_mark_balloon): 150 ticks after the first hover marks, a merc quote of the selected merc comes over them.
        if self.cw.marks_shown != 0 && self.cw.marks_n > 0 && std::env::var_os("JA1_MARK_QUOTE").is_some() {
            static WAIT: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(150);
            let left = WAIT.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
            if left == 1 {
                crate::elog!("mark quote {} marks {}", self.cw.selected, self.cw.marks_n);
                self.cw.quote_slot = self.cw.selected as u8;
                self.cw.quote_event = 1;
                self.cw.quote_delay = 0;
            }
        }
        let gates_open = timer_gates_open(self.cw.round_lock2, self.cw.round_lock);
        // SAFETY: as in move_order.
        self.bind();
        ja1_tick(&mut self.cw, &self.h);
        if gates_open {
            self.anims_step();
        }
    }

    /// The front-end's animation timers of one tick (under the gates of the Timer tick's steps 1-2).
    pub(super) fn anims_tick(&mut self) {
        if timer_gates_open(self.cw.round_lock2, self.cw.round_lock) {
            self.anims_step();
        }
    }

    pub(super) fn anims_step(&mut self) {
        {
            // SAFETY: `ctx` is the session's PlayHost (no library call runs now); `tiles` and `fx_anims` point
            // into `w`'s buffers (fx_anims made from the mutable buffer), which keep their sizes.
            unsafe {
                let host = &mut *(self.h.ctx as *mut PlayHost);
                let tiles = std::slice::from_raw_parts_mut(self.cw.tiles, self.w.tiles.len());
                let fx = std::slice::from_raw_parts_mut(self.cw.fx_anims as *mut u8, self.w.fx_anims.len());
                host.anims.step(tiles, fx);
                self.w.tile_frames = host.anims.sprite_frames();
                self.w.props.ms = host.anims.props_ms;
            }
        }
    }

    /// world_load.md section 8 "Frames", Santino's step: after his quote (santino_spoke = 1) he uses tile 291 by
    /// hand once (santino_spoke = 2, op 99 focus (0x28, 1), `ja1_click (0x28, 291, 0)`).
    /// soldier_update.md "Fuse tick": when fuse_beep is set, effect 0x2C plays (rate 11025, volume 0x68, once) and
    /// fuse_beep = 0 (TacticalLoop 0x10BD1, before One frame).
    pub fn fuse_beep_step(&mut self) {
        if self.cw.fuse_beep == 0 {
            return;
        }
        self.cw.fuse_beep = 0;
        // SAFETY: ctx is the PlayHost of this session.
        let host = unsafe { &mut *(self.h.ctx as *mut PlayHost) };
        crate::elog!("fuse beep");
        host.sound.op(60, &[0x2C, 0x2B11, 0x68, 1], &[]);
    }

    /// sound.md "Click sound" (the original's 0x5C880): effect 0 (IN) at 11025, volume 6, once.
    pub fn click_sound(&mut self) {
        // SAFETY: ctx is the PlayHost of this session.
        let host = unsafe { &mut *(self.h.ctx as *mut PlayHost) };
        crate::elog!("click sound");
        host.sound.op(60, &[0, 0x2B11, 6, 1], &[]);
    }

    /// soldier_update.md "Merc view": TacticalLoop 0x10BFB, before the Santino step. A merc saw a story tile
    /// (story_finder < 0x40) and has hp >= 15: the story-object find scene (`ja1_story_find`), then story_finder =
    /// 0x40. Returns the duty-7 merc when the scene ran (the caller clears the lit face slot 0x284F0E for it).
    pub fn story_step(&mut self) -> Option<u8> {
        let k = self.cw.story_finder as usize;
        if !finder_fit(&self.w.soldiers, k) {
            return None;
        }
        self.bind();
        // SAFETY: as in move_order; `ctx` is the session's PlayHost.
        unsafe {
            (*(self.h.ctx as *mut PlayHost)).story_scene = true;
            ja1_story_find(&mut self.cw, &self.h);
            (*(self.h.ctx as *mut PlayHost)).story_scene = false;
        }
        self.cw.story_finder = 0x40;
        crate::elog!("story find {} duty7 {} view {} {}", k, self.cw.duty7_merc, self.cw.view_x, self.cw.view_y);
        Some(self.cw.duty7_merc)
    }

    pub fn santino_step(&mut self) {
        if self.cw.santino_spoke != 1 {
            return;
        }
        self.cw.santino_spoke = 2;
        self.bind();
        // SAFETY: cw is this session's world, its soldier buffer holds 48 records.
        unsafe { crate::focus::focus_world(&mut self.cw, 0x28, 1) };
        self.click(0x28, 0x123, 0);
    }

    pub fn frame(&mut self) -> i32 {
        // SAFETY: as in move_order.
        self.bind();
        let r = ja1_frame(&mut self.cw, &self.h);
        self.perk_sight();
        r
    }

    /// Insert #15215: the X10 relentless lock's own-sight answer for this frame (ai::perk_sight_refresh: one Sight
    /// line per merc with a lock target), read by the lock mark and the dark hand boxes of the draws. Mod off: none.
    pub fn perk_sight(&mut self) {
        if ja1logic::perks::lock_rule_mod() {
            self.bind();
            // SAFETY: as in move_order.
            ja1_perk_sight(&mut self.cw, &self.h);
        }
    }

    /// The explosion effect records of this frame: `ja1_effect_pass` (blast.rs effect_pass, DrawProjectilePass?
    /// 0x17548; view mode 0 = OverviewRedraw's copy with limit 0x16). The hit, the fire (op 205 kind 1) and the
    /// fire sound run in the library; the log names the records that hit at this level (not the ones a merc death
    /// re-hits inside the pass, #70 row 30).
    pub fn effect_hits(&mut self) {
        let limit = if self.w.opt_onscreen == 0 { 0x16 } else { 0x13 };
        // SAFETY: fx_anims points into `w`'s buffer, which keeps its size; no library call runs while it is read.
        let hits: Vec<(i32, i32, i32)> = unsafe {
            let fx = std::slice::from_raw_parts(self.cw.fx_anims, self.w.fx_anims.len());
            (1..FX_ANIM_COUNT).filter_map(|k| effect_hit_due(fx, k, limit)).collect()
        };
        for (t, kind, power) in hits {
            crate::elog!("effect_hit {} {} {}", t, kind, power);
        }
        // SAFETY: as in move_order.
        self.bind();
        ja1_effect_pass(&mut self.cw, &self.h, limit as i32);
        // SAFETY: as in tick (no library call runs now).
        unsafe {
            let host = &mut *(self.h.ctx as *mut PlayHost);
            self.w.tile_frames = host.anims.sprite_frames();
            self.w.props.ms = host.anims.props_ms;
        }
    }

    /// `ja1_update_end` (soldier_update.md "Update end").
    pub fn update_end(&mut self) -> i32 {
        // SAFETY: as in move_order.
        self.bind();
        ja1_update_end(&mut self.cw, &self.h)
    }

    /// `ja1_fuses` (soldier_update.md "Fuses").
    pub fn fuses(&mut self) {
        // SAFETY: as in move_order.
        self.bind();
        ja1_fuses(&mut self.cw, &self.h)
    }

    /// `ja1_loop_head` (soldier_update.md "Loop head").
    pub fn loop_head(&mut self) -> i32 {
        // SAFETY: as in move_order.
        self.bind();
        // TacticalLoop 0x10800: the stat-loss message comes first in each pass.
        unsafe { loss_flush(&mut *(self.h.ctx as *mut PlayHost), self.w) };
        match loss_pass(self.w) {
            Some(LossShow::Box(t, ms)) => unsafe {
                let (t, ms) = concussion_box(self.w, t, ms);
                (*(self.h.ctx as *mut PlayHost)).msg_box = Some((t, ms))
            },
            Some(LossShow::Quote) => unsafe {
                let a = [0x1C, 0xE, 0];
                cb_call(self.h.ctx, 202, a.as_ptr(), 3, std::ptr::null_mut(), 0);
            },
            None => {}
        }
        // soldier_update.md "Merc sighting": the front-end's part, before the library's loop head.
        unsafe {
            let host = &mut *(self.h.ctx as *mut PlayHost);
            host.msg_log();
            let mut cry = None;
            let r = crate::sighting::loop_head(&mut host.sight, &mut self.cw, &self.h, &mut host.msg_box, &mut cry);
            if host.msg_box.as_ref().map(|b| &b.0) != host.msg_told.as_ref() {
                host.ev.poll(&self.cw); // (the `ev sees` lines first)
                host.msg_log();
            }
            host.spotted_cry(cry);
            if let Some(r) = r {
                host.say(&r);
                host.reactions.push(r);
            }
        }
        ja1_loop_head(&mut self.cw, &self.h)
    }

    /// `ja1_hit_location` (script line `hit K HEIGHT DAMAGE`).
    pub fn hit_location(&mut self, k: i32, height: i32, damage: i32) -> i32 {
        // SAFETY: as in move_order.
        self.bind();
        ja1_hit_location(&mut self.cw, &self.h, k, height, damage)
    }

    /// Script line `tile K T`: the ground bytes +0x1B2..+0x1B7 of soldier K from tile T, as Step start writes them
    /// (soldier_update.md step 6). A soldier who goes from water to land stands (4), from land to water he swims:
    /// without this a merc put on land still swam there and no door click worked (0x1B2 = the old water tile).
    pub(super) fn ground_under(&mut self, k: usize, t: usize) {
        let o = k * 512;
        let water = |s: &[u8]| s[o + 0x1B2] >= 0x6C && !matches!(s[o + 0x1B4], 0x1C | 0x1F);
        let was = water(&self.w.soldiers);
        for (b, f) in [(0, 0x1B2), (1, 0x1B4), (2, 0x1B6)] {
            let v = self.w.tiles[t * 8 + b];
            let class = [&self.w.t0_class, &self.w.t1_class, &self.w.t2_class][b].get(v as usize).copied().unwrap_or(0);
            self.w.soldiers[o + f] = v;
            self.w.soldiers[o + f + 1] = class;
        }
        let now = water(&self.w.soldiers);
        if was != now {
            let code = match self.w.soldiers[o + 0x1B2] {
                _ if !now => 4,
                0..=0x96 => 0x33,
                0x97..=0x99 => 0x36,
                _ => 0x39,
            };
            self.bind();
            // SAFETY: as in move_order.
            ja1_anim_set(&mut self.cw, &self.h, k as i32, code, 0, 1)
        }
    }

    /// TacticalTimer? 0x5EFDE: g_lossTimer goes down to 0.
    pub(super) fn loss_tick(&mut self) {
        loss_timer_tick(&mut self.w.loss_timer);
    }

    /// `ja1_leave_tests` (soldier_update.md "Leave tests").
    /// Host op 344 asked for the inventory screen in this pass and the screen did not run yet.
    pub fn pick_screen_due(&self) -> bool {
        // SAFETY: `ctx` is the session's PlayHost; no library call runs now.
        unsafe { (*(self.h.ctx as *mut PlayHost)).pick_inv.is_some() }
    }

    pub fn leave_tests(&mut self) -> i32 {
        // SAFETY: as in move_order.
        self.bind();
        ja1_leave_tests(&mut self.cw, &self.h)
    }

    /// Mod `sweep`, the sectors that this day won and the squad walked out of (the maintainer 2026-12-26: every sector won that day,
    /// at the end of the day): the map from the CD image `iso` with the sector's tmp file on it, the sweep, a new tmp file.
    fn sweep_left(&mut self, iso: &str) {
        if !ja1logic::sweep::sweep_on() {
            return;
        }
        // SAFETY: as in leave_path.
        let events = unsafe { (*(self.h.ctx as *const PlayHost)).replay_events.clone() };
        for (from, dest) in ja1logic::sweep::left_today(&events, self.cw.cur_sector) {
            let Some(Some(tmp)) = self.w.tmp_files.get(from as usize) else { continue };
            let Ok(common) = crate::common(iso) else { return };
            let (mut tiles, mut ground) = left_map(&common, from, tmp);
            self.bind();
            if ja1logic::sweep::sweep_left(&mut self.cw, &self.h, from, dest, &mut tiles, &mut ground) {
                self.w.tmp_files[from as usize] = Some(crate::host::make_tmp_file(&tiles, &ground));
            }
        }
    }

    /// The sectors with a sure find that this day end brings, without the current one (its items are in the world).
    pub(super) fn find_sectors(&self) -> Vec<usize> {
        let here = self.cw.cur_sector as usize;
        (0..self.w.tmp_files.len()).filter(|&s| s != here && ja1logic::sweep::find_due(&self.cw, s as u8).is_some()).collect()
    }

    /// Mod `sweep`, the sure finds of mod `more_guns` (Insert #17130 part 4): each other sector that the player holds gives
    /// its hidden gun and boxes to the team store at the day end, from its tmp file, or with no file when nobody was there.
    fn finds_left(&mut self) {
        for s in self.find_sectors() {
            let mut tiles = vec![0u8; 8 * 3136];
            let mut ground = self.w.tmp_files[s].as_ref().map(|tmp| crate::host::read_tmp_file(tmp, &mut tiles));
            self.bind();
            let map = ground.as_mut().map(|g| (&mut tiles[..], &mut g[..]));
            let ran = ja1logic::sweep::find_left(&mut self.cw, &self.h, s as u8, map);
            if let (true, Some(g)) = (ran, ground) {
                self.w.tmp_files[s] = Some(crate::host::make_tmp_file(&tiles, &g));
            }
        }
    }

    /// `ja1_leave_path` (soldier_update.md "Leaving the sector"). `iso` = the CD image (mod `sweep`).
    pub fn leave_path(&mut self, iso: Option<&str>) {
        if let Some(iso) = iso {
            self.sweep_left(iso);
        }
        self.finds_left();
        // Mod `sweep` (Insert #16242 part 6): did this day win the sector? The day's events say so, and a Quick Save
        // keeps them. They start empty at the first sector entry of a day.
        // SAFETY: ctx is the PlayHost that `new` borrowed for the life of this session.
        let won = unsafe { (*(self.h.ctx as *const PlayHost)).replay_events.contains(&[self.cw.cur_sector, self.cw.cur_sector, 0x4F]) };
        ja1logic::sweep::won_today_set(won);
        // SAFETY: as in move_order.
        self.bind();
        ja1_leave_path(&mut self.cw, &self.h)
    }

    /// `ja1_leave_sector (flag)` (soldier_update.md "Leaving the sector", host op 214).
    pub fn leave_sector(&mut self, flag: i32) {
        // SAFETY: as in move_order.
        self.bind();
        ja1_leave_sector(&mut self.cw, &self.h, flag)
    }

    /// `ja1_first_merc` (turns.md "First merc"; 0x40 when no merc is on duty).
    pub fn first_merc(&mut self) -> i32 {
        // SAFETY: as in move_order.
        self.bind();
        ja1_first_merc(&mut self.cw, &self.h)
    }

    /// `ja1_morning` (strategic.md The morning).
    pub fn morning(&mut self) -> i32 {
        // SAFETY: as in move_order.
        self.bind();
        ja1_morning(&mut self.cw, &self.h)
    }

    /// `ja1_stat_changes` (strategic.md "Morning stat changes"), the last step of `ja1_morning`.
    pub fn stat_changes(&mut self) {
        // SAFETY: as in move_order.
        self.bind();
        ja1_stat_changes(&mut self.cw, &self.h)
    }

    /// `ja1_kill` (death.rs KillSoldier; quiet 1 = no animation, sound or panel calls).
    pub fn kill(&mut self, slot: i32, quiet: i32) {
        // SAFETY: as in move_order.
        self.bind();
        ja1_kill(&mut self.cw, &self.h, slot, quiet)
    }

    /// `ja1_guide_advice` (the guide's advice and hire offer, the last step of the strategic opening).
    pub fn guide_advice(&mut self) {
        // SAFETY: as in move_order.
        self.bind();
        ja1_guide_advice(&mut self.cw, &self.h)
    }

    /// `ja1_revive_roll` (library op 76, combat.md Getting up after a collapse).
    pub fn revive_roll(&mut self, slot: i32) {
        // SAFETY: as in move_order.
        self.bind();
        ja1_revive_roll(&mut self.cw, &self.h, slot)
    }

    /// `ja1_aim_refusal_rule`: the A.I.M. refusal reason of profile p (0 = signs), no side effect.
    pub fn aim_refusal(&mut self, p: i32) -> i32 {
        // SAFETY: as in move_order.
        self.bind();
        ja1_aim_refusal_rule(&mut self.cw, &self.h, p)
    }

    /// `ja1_day_replay` (strategic.md The day replay): the day's events again on the replay table.
    pub fn day_replay(&mut self) {
        // SAFETY: as in move_order.
        self.bind();
        ja1_day_replay(&mut self.cw, &self.h)
    }

    /// `ja1_day_verdict` (strategic.md The day's verdict): 0 = the game goes on; 2, 3, 4 = the game ends.
    pub fn day_verdict(&mut self) -> i32 {
        // SAFETY: as in move_order.
        self.bind();
        ja1_day_verdict(&mut self.cw, &self.h)
    }

    /// `ja1_win_vars` (ending.md "Game end", win sequence step 1): script variables v0..v3 of WINGAME.SAB.
    pub fn win_vars(&mut self) -> [i16; 4] {
        let mut v = [0i16; 4];
        // SAFETY: as in move_order; `v` holds the 4 values written.
        self.bind();
        ja1_win_vars(&mut self.cw, &self.h, v.as_mut_ptr());
        v
    }

    /// `ja1_performance_rating` (ending.md "The performance rating"): the score 0..100.
    pub fn performance_rating(&mut self) -> i32 {
        // SAFETY: as in move_order.
        self.bind();
        ja1_performance_rating(&mut self.cw, &self.h)
    }

    /// `ja1_day_bonus` (strategic.md The day's verdict), only after a verdict 0.
    pub fn day_bonus(&mut self) {
        // SAFETY: as in move_order.
        self.bind();
        ja1_day_bonus(&mut self.cw, &self.h)
    }

    /// `ja1_day_end_accounts` (strategic.md "The day-end accounts").
    pub fn day_end_accounts(&mut self) {
        // SAFETY: as in move_order.
        self.bind();
        ja1_day_end_accounts(&mut self.cw, &self.h)
    }

    /// `ja1_day_end` (strategic.md "The day-end screen", day-end steps 1 and 2): 0, or 3 = the game ends.
    pub fn day_end(&mut self) -> i32 {
        // SAFETY: as in move_order.
        self.bind();
        ja1_day_end(&mut self.cw, &self.h)
    }

    /// `ja1_sunrise` (strategic.md Sunrise).
    pub fn sunrise(&mut self) {
        // music.md "Who plays what": the sunrise screen stops the music.
        crate::music::with(|m| m.stop_theme());
        // SAFETY: as in move_order.
        self.bind();
        ja1_sunrise(&mut self.cw, &self.h)
    }

    /// `ja1_strategic_open` (strategic.md Strategic screen opening).
    pub fn strategic_open(&mut self) {
        // SAFETY: as in move_order.
        self.bind();
        // SAFETY: as in bind: `h.ctx` is the PlayHost of this session.
        let host = unsafe { &mut *(self.h.ctx as *mut PlayHost) };
        if let Some((base, _)) = host.clock_seed {
            host.rng.seed = base.wrapping_add(0x7F00_0000).wrapping_add(self.cw.day as u32);
        }
        ja1_strategic_open(&mut self.cw, &self.h)
    }

    /// `ja1_map_click (sector, mode, buttons, warned)` (strategic.md Sector click on the island map).
    pub fn map_click(&mut self, sector: i32, mode: i32, buttons: i32, warned: &mut u8) -> i32 {
        // SAFETY: as in move_order; `warned` is a valid byte.
        self.bind();
        ja1_map_click(&mut self.cw, &self.h, sector, mode, buttons, warned)
    }

    /// `ja1_map_start (button, hinted)` (button 1 = the start button, 0 = the Enter key).
    pub fn map_start(&mut self, button: i32, hinted: &mut u8) -> i32 {
        // SAFETY: as in move_order.
        ja1_map_start(&self.cw, button, hinted)
    }

    /// `ja1_day_start` (strategic.md Day start).
    pub fn day_start(&mut self) -> i32 {
        // SAFETY: as in move_order.
        self.bind();
        ja1_day_start(&mut self.cw, &self.h)
    }

    /// `ja1_click (slot, tile, item)` (click.md).
    pub fn click(&mut self, slot: i32, tile: i32, item: i32) -> i32 {
        // SAFETY: as in move_order.
        self.bind();
        ja1_click(&mut self.cw, &self.h, slot, tile, item)
    }

    /// `ja1_select_merc (slot, force, quote)` (select.md).
    pub fn select_merc(&mut self, slot: i32, force: i32, quote: i32) -> i32 {
        // SAFETY: as in move_order.
        self.bind();
        ja1_select_merc(&mut self.cw, &self.h, slot, force, quote)
    }

    /// The cursor of the last op 200 cursor_select, once.
    /// cursor.md "Tile marker": the op 130 of the last library calls (kind, tile).
    pub fn take_marker(&mut self) -> Option<(i32, i32)> {
        // SAFETY: h.ctx is the PlayHost this session was made with (Session::new).
        unsafe { (*(self.h.ctx as *mut PlayHost)).marker.take() }
    }

    /// ClearMarksBeforeQuote? 0x11418: host op 348 walter_say came since the last call.
    pub fn take_cursor_reset(&mut self) -> bool {
        // SAFETY: h.ctx is the PlayHost this session was made with (Session::new).
        unsafe { std::mem::take(&mut (*(self.h.ctx as *mut PlayHost)).cursor_reset) }
    }

    /// RedrawMercPortrait? 0x336B4: host op 139 step_sound_stop cleared the cursor tile 0x229D2C since the last call.
    pub fn take_marker_clear(&mut self) -> bool {
        // SAFETY: h.ctx is the PlayHost this session was made with (Session::new).
        unsafe { std::mem::take(&mut (*(self.h.ctx as *mut PlayHost)).marker_clear) }
    }

    /// CursorModeSet? 0x1C438: host op 185 click_panel (slot, mode) came since the last call.
    pub fn take_click_panel(&mut self) -> Option<(i32, i32)> {
        // SAFETY: h.ctx is the PlayHost this session was made with (Session::new).
        unsafe { (*(self.h.ctx as *mut PlayHost)).click_panel.take() }
    }

    /// MoveMercTo 0x1C7A8: a library TacticalClick with the detector 0x4D left its move order (Ja1World detector_slot /
    /// detector_tile) since the last call.
    pub fn take_detector_wait(&mut self) -> Option<(i32, i32)> {
        let t = std::mem::replace(&mut self.cw.detector_tile, -1);
        (t >= 0).then_some((self.cw.detector_slot as i32, t as i32))
    }

    /// The move order of `take_detector_wait` for the selected merc: the confirm wait (option on) or the move.
    pub fn detector_pass(&mut self, st: &mut crate::cursor::CursorState, hs: &mut crate::cursor::HoverState, gv_t3: &[u8; 256],
                         t: i32) -> crate::cursor::ClickOut {
        self.bind();
        let mut hv = self.cursor(st, hs, gv_t3);
        hv.detector_pass(t)
    }

    /// Applies host op 185 click_panel to the front-end cursor state (CursorModeSet 0x1C438 / MoveCursorState
    /// 0x1C464).
    pub fn apply_click_panel(&mut self, st: &mut crate::cursor::CursorState, slot: i32, mode: i32) {
        crate::cursor::click_panel(st, &mut self.cw, &self.h, slot, mode);
    }

    /// The timer gates (soldier_update.md "Timer tick"): (round_lock2 = 0, round_lock2 = 0 and round_lock = 0).
    pub fn round_gates(&self) -> (bool, bool) {
        (self.cw.round_lock2 == 0, self.cw.round_lock2 == 0 && self.cw.round_lock == 0)
    }

    pub fn take_cursor_select(&mut self) -> Option<(i32, i32)> {
        // SAFETY: h.ctx is the PlayHost this session was made with (Session::new).
        unsafe { (*(self.h.ctx as *mut PlayHost)).select.cursor.take() }
    }

    /// select.md Select soldier step 3: op 200 cursor_select puts the cursor in walk mode (1, 0x8E), also when the
    /// merc was chosen by key or the hand emptied in weapon mode. An interrupt's Select merc raises it during a
    /// pass's ticks; the value must land before the next input. Applied after a click that starts an aim it replaced
    /// the aim cursor and left the aim open (#36 A: the walk reticule with a shot still attached).
    pub(super) fn cursor_select_apply(&mut self, cursor: &mut crate::cursor::CursorState) {
        if let Some((m, v)) = self.take_cursor_select() {
            cursor.mode = m as u8;
            cursor.value = v as u8;
        }
    }

    /// Section 8 "Choose a merc": key 1..8 or a portrait click = merc k = 0..7. Returns whether `ja1_select_merc`
    /// ran. TacticalKeyHandler 0x136BD: SelectMerc (k, force = Alt held (0x284F20), quote = 1), so a merc off the
    /// view is only focused by the first press and selected by the second.
    pub fn choose_merc(&mut self, k: usize, alt: bool) -> bool {
        if !can_choose(&self.w.soldiers, k) {
            return false;
        }
        self.select_merc(k as i32, alt as i32, 1);
        true
    }

    /// OnScreen 0x1FC34 of merc k (crate::cursor::slot_on_screen).
    pub fn slot_on_screen(&mut self, k: u8) -> bool {
        self.bind();
        crate::cursor::slot_on_screen(&mut self.cw, &self.h, k)
    }

    /// One pass of the mouse on the merc slots with no button (crate::slotmouse). `pt` = the mouse point off the map,
    /// None = on the map.
    pub fn slot_mouse(&mut self, sm: &mut crate::slotmouse::SlotMouse, pt: Option<(i32, i32)>) {
        if !crate::slotmouse::pass_runs(self.w.update.screen_drawn) {
            return;
        }
        match pt {
            Some((x, y)) => {
                let sel = self.w.selected;
                let on = self.slot_on_screen(sel);
                let mode = self.w.opt_onscreen;
                sm.hover_pass(x, y, mode, &mut self.w.soldiers, sel, on);
            }
            None => {
                let clears = crate::slotmouse::SlotMouse::use_item_clears(self.w.opt_onscreen, self.w.update.view_hold,
                                                                         self.w.selected);
                sm.on_map(clears, &mut Vec::new())
            }
        }
    }

    /// SlotMouse 0x119CC: a left click on the face that shows "cont": the selected merc goes on with its order.
    pub fn cont(&mut self, st: &mut crate::cursor::CursorState, hs: &mut crate::cursor::HoverState, gv_t3: &[u8; 256])
        -> crate::cursor::ClickOut {
        self.bind();
        let mut hv = self.cursor(st, hs, gv_t3);
        hv.cont()
    }

    /// Sets the key fields before a move order (section 8 "Click to walk").
    /// cursor.md "Debug keys (level 4)", Shift + left click: the inventory screen of soldier `o` after the pass,
    /// then its debug pages.
    pub fn debug_open(&mut self, o: usize) {
        // SAFETY: `ctx` is the session's PlayHost; no library call runs now.
        let host = unsafe { &mut *(self.h.ctx as *mut PlayHost) };
        host.pick_inv = Some(o as i32);
        host.debug_pages = Some(o);
    }

    pub fn set_keys(&mut self, shift: bool, alt: bool) {
        self.cw.key_shift = shift as u8;
        self.cw.key_alt = alt as u8;
    }

    /// panel.md "Cursor item back".
    pub fn cursor_back(&mut self) -> bool {
        self.bind();
        // SAFETY: as in move_order.
        unsafe { cursor_back_host(&mut self.cw, &self.h) }
    }

    /// select.md "Hide path marks" (`force`).
    pub fn hide_path_marks(&mut self, force: i32) {
        self.bind();
        // SAFETY: as in move_order.
        ja1_hide_path_marks(&mut self.cw, &self.h, force);
    }

    /// Section 8 "End turn": `ja1_end_turn`, only while combat, screen_drawn and turn_shown are all ≠ 0.
    /// Returns whether it ran.
    pub fn end_turn(&mut self) -> bool {
        if self.cw.combat == 0 || self.cw.screen_drawn == 0 || self.cw.turn_shown == 0 {
            return false;
        }
        // SAFETY: as in move_order.
        self.bind();
        crate::shotkeep::clear();
        ja1_end_turn(&mut self.cw, &self.h);
        true
    }

    /// #92 Insert #15217 mod turn_warn: the player's mercs that can still act in this turn of a fight (0 outside a
    /// shown turn of a fight). A merc counts when the turn start (turns.rs turn_start step 1-2) would give him a turn:
    /// in the sector (0x182), in play (0x138), not dead and removed, hp 15 or more, turn not over (0x1B0), aiType not 2;
    /// and his AP left (0x1A5, signed as the interrupt test reads it) pay a step or a shot: the walking cost (op 13
    /// move_ap: the cheapest step into a neighbour tile) or ShotApCost at his last target (the cheapest aim; 0 = no
    /// weapon in the hand).
    ///
    /// Insert #15649 part 2 T1: `keep` (turn_warn_reserve KEEP) takes the reserve (+0xEF, signed; the face draws the AP
    /// number red when AP left < reserve) off the AP left first, so a merc with a red AP number never counts.
    pub fn mercs_can_act(&mut self, keep: bool) -> usize {
        if self.cw.combat == 0 || self.cw.screen_drawn == 0 || self.cw.turn_shown == 0 {
            return 0;
        }
        self.bind();
        let mut n = 0;
        for k in 0..8usize {
            let Some(r) = self.w.soldiers.get(0x200 * k..0x200 * (k + 1)) else { break };
            if r[0x182] == 0 || r[0x138] == 0 || r[0x188] != 0 || (r[0x183] as i8) < 15 || r[0x1B0] != 0 || r[0xBA] == 2 {
                continue;
            }
            let (ap, last) = (r[0x1A5] as i8 as i32, i16::from_le_bytes([r[0xD0], r[0xD1]]) as i32);
            // SAFETY: as in move_order (both only read the world).
            let step = ja1_move_ap(&mut self.cw, &self.h, k as i32) as u8 as i32;
            let shot = ja1_shot_ap(&mut self.cw, &self.h, k as i32, last) & 0xFF;
            if can_act(ap, r[0xEF] as i8 as i32, step, shot, keep) {
                n += 1;
            }
        }
        n
    }

    /// Ctrl+F (0x13BA3): with selected >= 8, NewTurn (1), then turn_shown = 1.
    pub fn force_turn(&mut self) {
        if !ctrl_f_runs(self.cw.selected) {
            return;
        }
        self.bind();
        // SAFETY: as in move_order.
        crate::shotkeep::clear();
        ja1_new_turn(&mut self.cw, &self.h, 1);
        self.cw.turn_shown = 1;
    }

    /// #98 ui_revamp DRINK (`kind` 0) / CAMO (1) for the selected merc (`ja1_act_item`: the inventory screen's mouth /
    /// body click with the item from its entry). The answer: -1 no item, 0 refused for AP, 1 the click ran.
    pub fn act_item(&mut self, kind: i32) -> i32 {
        self.bind();
        let slot = self.cw.selected as usize;
        if slot >= 8 {
            return -1;
        }
        // SAFETY: as in move_order; `bind` set the world and slot < 8.
        let r = ja1_act_item(&mut self.cw, &self.h, slot as i32, kind);
        crate::elog!("ui act item {} merc {} answer {}", kind, slot, r);
        r
    }

    /// #123 mod burst (Insert #16242 part 4): byte +8 of the selected merc's Uzi after a change of its mode. None = no
    /// merc of the player, no Uzi in his hand, or the enemies' turn.
    pub fn burst_mode(&self) -> Option<u8> {
        let k = self.w.selected as usize;
        let r = k * crate::soldier::REC;
        let turn = self.w.combat == 0 || self.w.update.screen_drawn != 0;
        (k < 8 && turn).then(|| ja1logic::guns::mode_flip(self.w.soldiers[r], self.w.soldiers[r + 8])).flatten()
    }

    /// Sets that mode: the script line of the change (None = no change), the wait and the status line after it. It works
    /// with no order on the cursor and while the aim is open (Insert #16342 part 1: the aim counts again); not with
    /// another wait open and not while he attacks.
    pub fn burst_flip(&mut self, st: &mut crate::cursor::CursorState, hs: &mut crate::cursor::HoverState, gv_t3: &[u8; 256],
                      wait: Option<crate::cursor::ClickWait>) -> (Option<String>, Option<crate::cursor::ClickWait>, Option<String>) {
        let aim = matches!(wait, Some(crate::cursor::ClickWait::Aim { .. }));
        let Some(b) = self.burst_mode().filter(|_| (aim || wait.is_none()) && self.w.busy == 0) else { return (None, wait, None) };
        let r = self.w.selected as usize * crate::soldier::REC;
        let (out_wait, status) = if let Some(wt) = wait {
            self.bind();
            let mut hv = self.cursor(st, hs, gv_t3);
            let o = hv.aim_mode(wt, b);
            (o.wait, o.status)
        } else {
            self.w.soldiers[r + 8] = b;
            (None, None)
        };
        let line = status.is_none().then(|| format!("burst {} {}", self.w.selected, ja1logic::guns::burst_set(self.w.soldiers[r], b) as u8));
        (line, out_wait, status)
    }

    /// Section 8 "Quit": Escape stops the selected merc (`ja1_escape_stop` checks selected, combat, screen_drawn).
    /// panel.md "Clicks on the bottom strip": a press at strip x `x` (y 190) for the selected merc; then the
    /// weapon cursor when op 352 came.
    pub fn strip_click(&mut self, st: &mut crate::cursor::CursorState, hs: &mut crate::cursor::HoverState,
                       gv_t3: &[u8; 256], x: i32, right: bool, ctrl: bool) {
        self.bind();
        let slot = self.cw.selected as usize;
        if slot >= 48 {
            return;
        }
        // SAFETY: as in move_order; `bind` set `soldiers` and slot < 48.
        let (in_play, hp) = unsafe {
            let so = self.cw.soldiers.add(slot * crate::soldier::REC);
            (*so.add(0x138), *so.add(0x183) as i8)
        };
        if strip_press_shapes(right, in_play, hp) {
            crate::pointer::shape_from_held();
        }
        (self.cw.mouse_x, self.cw.mouse_y, self.cw.mouse_buttons) = (x, 190, if right { 2 } else { 1 });
        let latch = std::mem::replace(&mut self.cw.key_ctrl, ctrl as u8);
        // SAFETY: as in move_order.
        ja1_strip_click(&mut self.cw, &self.h, slot as i32, st.mode as i32);
        (self.cw.mouse_buttons, self.cw.key_ctrl) = (0, latch);
        // SAFETY: `ctx` is the session's PlayHost.
        let host = unsafe { &mut *(self.h.ctx as *mut PlayHost) };
        if std::mem::take(&mut host.weapon_due) {
            let mut hv = self.cursor(st, hs, gv_t3);
            hv.weapon();
        }
    }

    /// panel.md "Clicks on the bottom strip": 1.13b runs the strip click (0x54F3C from 0x14635) on each pass with the
    /// mouse y in 182..198, also with no button. With no button only steps 5 and 6 can act: an empty cursor with the
    /// flag `cursor_drop` set frees the mouse (#14183), and mode 2 takes the weapon cursor.
    pub fn strip_hover(&mut self, st: &mut crate::cursor::CursorState, hs: &mut crate::cursor::HoverState,
                       gv_t3: &[u8; 256], x: i32, y: i32) {
        self.bind();
        let slot = self.cw.selected as usize;
        if slot >= 48 {
            return;
        }
        (self.cw.mouse_x, self.cw.mouse_y, self.cw.mouse_buttons) = (x, y, 0);
        // SAFETY: as in move_order.
        ja1_strip_click(&mut self.cw, &self.h, slot as i32, st.mode as i32);
        // SAFETY: `ctx` is the session's PlayHost.
        let host = unsafe { &mut *(self.h.ctx as *mut PlayHost) };
        if std::mem::take(&mut host.weapon_due) {
            let mut hv = self.cursor(st, hs, gv_t3);
            hv.weapon();
        }
    }

    /// Insert #14170: the view centres on merc `k` (< 8).
    pub fn centre(&mut self, k: u8) -> bool {
        self.bind();
        // SAFETY: cw is this session's world, its soldier buffer holds 48 records.
        unsafe { crate::focus::centre_world(&mut self.cw, k as i32) }
    }

    /// #83 enemy_row: the view centres on tile `t` (a socket click).
    pub fn centre_tile(&mut self, t: i32) -> bool {
        self.bind();
        // SAFETY: cw is this session's world.
        unsafe { crate::focus::centre_tile_world(&mut self.cw, t) }
    }

    /// sector_start.md "Reserve AP" for merc `slot`.
    pub fn reserve_ap(&mut self, slot: i32) {
        self.bind();
        // SAFETY: as in move_order.
        ja1_reserve_ap(&mut self.cw, &self.h, slot);
    }

    pub fn escape_stop(&mut self) {
        // SAFETY: as in move_order.
        self.bind();
        crate::shotkeep::drop_slot(self.cw.selected as i32);
        ja1_escape_stop(&mut self.cw, &self.h);
    }

    pub fn selected(&self) -> u8 {
        self.cw.selected
    }

    /// Space (TacticalKeyHandler case 0x20): the next merc, `ja1_next_merc` from the selected one, only while
    /// combat = 0 or (screen_drawn != 0 and view_hold = 0), and with no item on the cursor.
    pub fn next_merc(&mut self) {
        let held = !self.cw.held.is_null() && unsafe { *self.cw.held } != 0;
        if space_blocked(self.cw.combat != 0, self.cw.screen_drawn != 0, self.cw.view_hold != 0, held) {
            return;
        }
        self.bind();
        let sel = self.cw.selected as i32;
        // SAFETY: as in move_order.
        ja1_next_merc(&mut self.cw, &self.h, sel);
    }

    /// Enter (TacticalKeyHandler case 0x0D): the view goes to the next enemy the selected merc sees,
    /// `ja1_next_enemy` (NextEnemy 0x3F7C8), only with a selected merc, in a fight, and with screen_drawn != 0.
    pub fn next_enemy(&mut self) {
        if !enter_runs(self.cw.selected, self.cw.combat, self.cw.screen_drawn) {
            return;
        }
        self.bind();
        let sel = self.cw.selected as i32;
        // SAFETY: as in move_order.
        ja1_next_enemy(&mut self.cw, &self.h, sel);
    }

    /// X (TacticalKeyHandler case 0x58): the selected merc swaps places with the merc or guard on `tile` (the
    /// mouse tile), `ja1_swap_places` (SwapPlaces 0x40568); with a selected merc, and in a fight only with
    /// screen_drawn != 0.
    pub fn swap_places(&mut self, tile: i32) {
        if !swap_runs(self.cw.selected, self.cw.combat, self.cw.screen_drawn) {
            return;
        }
        self.bind();
        let sel = self.cw.selected as i32;
        // SAFETY: as in move_order.
        ja1_swap_places(&mut self.cw, &self.h, sel, tile);
    }

    /// Host op 188 squad_lost came (soldier_update.md "Squad lost").
    pub fn squad_lost(&self) -> bool {
        // SAFETY: `ctx` is the session's PlayHost.
        unsafe { (*(self.h.ctx as *const PlayHost)).squad_lost }
    }

    /// soldier_update.md "Traverse to a neighbour sector", the popup's condition: selected < 8, byte 2 (mercs) of
    /// sector_state entry cur_sector >= 1 and hp (selected) > 15.
    pub fn can_traverse(&self) -> bool {
        traverse_ok(self.w, self.cw.selected as usize)
    }

    /// The popup's pick `dir` (10 north, 11 east, 12 south, 13 west): `ja1_traverse (selected, dir, out)`.
    /// Returns the result and out (entry tile, new sector, facing).
    pub fn traverse(&mut self, dir: i32) -> (i32, [i16; 3]) {
        let mut out = [0i16; 3];
        // SAFETY: as in move_order; `out` holds the 3 int16 values the call writes.
        self.bind();
        let v = unsafe { ja1_traverse(&mut self.cw, &self.h, self.cw.selected as i32, dir, out.as_mut_ptr()) };
        (v, out)
    }

    /// The field resets at the start of AllMoveTraverse? 0x1CFEC (with ClearTask 0x3DDB8, DL = 1).
    pub(super) fn drag_resets(&mut self) {
        let k = self.w.selected as usize;
        if k < 48 {
            crate::drag::press_fields(&mut self.w.soldiers[k * 512..(k + 1) * 512]);
        }
    }

    /// The edge test of a drag toward `dir` (cursor.md "Drag to an edge"): `ja1_traverse_edge (selected, dir)`.
    pub fn traverse_edge(&mut self, dir: i32) -> i32 {
        // SAFETY: as in move_order.
        self.bind();
        ja1_traverse_edge(&mut self.cw, &self.h, self.cw.selected as i32, dir)
    }

    /// The move step 1: `ja1_traverse_out (dest)`.
    pub fn traverse_out(&mut self, dest: i32) {
        // SAFETY: as in move_order.
        self.bind();
        ja1_traverse_out(&mut self.cw, &self.h, dest)
    }

    /// The move step 4: `ja1_traverse_in (theme, playing)`; the music theme to change to (0 = none).
    pub fn traverse_in(&mut self, theme: i32, playing: i32) -> i32 {
        // SAFETY: as in move_order.
        self.bind();
        ja1_traverse_in(&mut self.cw, &self.h, theme, playing)
    }

    /// `ja1_time_compress (on)` (turns.md "Time compression").
    pub fn time_compress(&mut self, on: i32) {
        // SAFETY: as in move_order.
        self.bind();
        ja1_time_compress(&mut self.cw, &self.h, on)
    }

    /// Key C (turns.md "Time compression", the key): toggles time compression out of combat; in combat the
    /// status line says why not.
    /// Key F9 (panel.md "Tactical messages"): with selected < 8, the "sees enemies" line of the selected merc
    /// when none shows (as host op 197), else sees_slot = 0x40.
    pub fn sees_key(&mut self) {
        let k = self.cw.selected as usize;
        if k >= 8 {
            return;
        }
        if self.cw.sees_slot == 0x40 {
            let rec = &self.w.soldiers[k * 512..(k + 1) * 512];
            self.cw.sees_slot = rec[0x17A];
            self.w.sees_text = sees_text(rec);
        } else {
            self.cw.sees_slot = 0x40;
        }
    }

    /// cursor.md "Debug keys (level 4)": a level key, or a level-4 key with `t` = the mouse tile. Returns the
    /// messages it showed (the first in the message box, the others after it).
    pub fn debug_key(&mut self, code: u16, t: Option<i32>) -> Vec<String> {
        use crate::debugkeys as d;
        let mut msgs = Vec::new();
        if d::level_key(code) || d::level() != 4 {
            return msgs;
        }
        self.bind();
        let sel = self.cw.selected as usize;
        let tb = |w: &World, t: i32, i: usize| w.tiles.get(t as usize * 8 + i).copied().unwrap_or(0);
        let occ = |w: &World, t: i32| {
            let o = tb(w, t, 5) & 0x7F;
            if o < 0x30 { o } else { 0x40 }
        };
        match (code, t) {
            (d::CTRL_R, _) => d::full_clips(&mut self.w.soldiers, &self.w.item_types),
            // SAFETY: the session's world and host; no other library call runs now.
            (d::ALT_L, _) if sel < 48 => ja1_debug_heal(&mut self.cw, &self.h, sel as i32),
            (d::CTRL_F1, _) => d::flip_save_anywhere(),
            // The toggle texts: the name, then " on" or " off" (0x3F994).
            (d::ALT_Q, _) => msgs.push(format!("Show Roofs {}", if d::flip_roofs() != 0 { " on" } else { " off" })),
            (d::ALT_E, _) => msgs.push(toggle_text("Enemies", &mut self.cw.follow_all)),
            (d::CTRL_T, Some(t)) if sel < 48 => {
                ja1_teleport(&mut self.cw, &self.h, sel as i32, t);
                ja1_replace_soldier(&mut self.cw, &self.h, sel as i32);
                ja1_turn_sightings(&mut self.cw, &self.h, 1);
                if ctrl_t_next_turn(self.cw.turn_moves) {
                    if sel < 8 {
                        self.cw.kept_merc = sel as u8;
                    }
                    ja1_next_turn(&mut self.cw, &self.h, 1);
                }
            }
            (0x4B, Some(t)) => {
                let o = occ(self.w, t);
                if o < 0x40 {
                    // SAFETY: as above.
                    ja1_take_damage(&mut self.cw, &self.h, o as i32, 0x1356, 99, 1, 0x40, 0xC41)
                }
            }
            (0x40, Some(t)) => {
                let obj = tb(self.w, t, 1) as i32;
                // SAFETY: as above.
                ja1_break_object(&mut self.cw, &self.h, t, obj, 1)
            }
            (0x45, Some(t)) => {
                msgs.push(format!("overlay is {}", tb(self.w, t, 2)));
                msgs.push(format!("overlay2 is {}", tb(self.w, t, 3)));
            }
            (0x46, Some(t)) => msgs.push(format!("struc is {}", tb(self.w, t, 1))),
            (0x47, Some(t)) => msgs.push(format!("gridno is {}", t)),
            (d::CTRL_P, _) => {
                // SAFETY: as above.
                unsafe { crate::focus::focus_world(&mut self.cw, sel as i32, 0) };
                msgs.push(format!("CHARACTER SELECTED = {}", sel));
            }
            (d::CTRL_O, Some(t)) => {
                let o = occ(self.w, t);
                if o < 0x30 {
                    msgs = crate::debugpage::opp_lists_of(self.w, o as usize);
                }
            }
            _ => {}
        }
        // SAFETY: `ctx` is the session's PlayHost; no library call runs now.
        let host = unsafe { &mut *(self.h.ctx as *mut PlayHost) };
        let mut it = msgs.iter();
        if let Some(m) = it.next() {
            host.status_msg(m.clone());
            host.msg_more.extend(it.cloned());
        }
        // Ctrl+P: the debug pages of the selected soldier after the message box.
        if code == d::CTRL_P && sel < 0x30 {
            host.debug_pages = Some(sel);
        }
        msgs
    }

    pub fn compress_key(&mut self) {
        if self.cw.combat == 0 {
            let on = (self.cw.time_compress == 0) as i32;
            self.time_compress(on);
        } else {
            // SAFETY: `ctx` is the session's PlayHost; no library call runs now.
            unsafe { (*(self.h.ctx as *mut PlayHost)).status_msg(NO_COMPRESS.to_string()) };
        }
    }

    /// panel.md "Pause (key P) and the clock": Pause (on) with the world's round_lock.
    pub fn pause(&mut self, p: &mut crate::pause::Pause, on: bool) {
        p.set(on, &mut self.cw.round_lock);
    }

    /// panel.md "Other users of Lock": Lock (clock switch `clock`) and Unlock with the world's round_lock.
    pub fn lock(&mut self, p: &mut crate::pause::Pause, clock: bool) {
        p.lock(clock, &mut self.cw.round_lock);
    }

    pub fn unlock(&mut self, p: &mut crate::pause::Pause) {
        p.unlock(&mut self.cw.round_lock);
    }

    /// The world's time_compress byte now.
    pub fn compressing(&self) -> bool {
        self.cw.time_compress != 0
    }

    /// Section 8 "Inventory screen" steps 1-3 for the selected merc (the caller tested Key I's rule). Returns the
    /// result of `ja1_inventory_screen` (1 = the input said stop).
    /// `info`: CursorItemToSoldier 0x54EC8 opens the screen with DL = 1 (0x54D50 -> 0x53A9C): the item info box of
    /// the cursor item (and its voice) on the first pass; key I and the others pass 0.
    pub fn inventory(&mut self, screen: &mut InvScreen, who: usize, info: bool) -> i32 {
        self.bind();
        let old_opt = self.cw.opt_onscreen;
        self.cw.opt_onscreen = 1;
        let sel = who;
        // SAFETY: as in move_order; `screen` outlives the call (the host pointer is cleared before return).
        let r = unsafe {
            // 1.15m F72 (0x54D8D -> 0x54DA6 -> 0x54D8F): zero +0x1BB / +0x130 before DrawMercBody? (0x555DC) sets +0x1BB.
            crate::invscreen::before_screen(&mut self.cw);
            let _ = screen.draw(&mut self.cw, &self.h, sel);
            let host = &mut *(self.h.ctx as *mut PlayHost);
            host.inv = screen as *mut InvScreen as *mut InvScreen<'static>;
            let r = ja1_inventory_screen(&mut self.cw, &self.h, sel as i32, info as i32);
            (*(self.h.ctx as *mut PlayHost)).inv = std::ptr::null_mut();
            // 0x54E32 puts the view mode back before the reserve (1.13b 0x54E7B) and before 1.15m's select.
            self.cw.opt_onscreen = old_opt;
            let after = crate::invscreen::after_screen(&mut self.cw, &self.h, who);
            let held = if self.cw.held.is_null() { 0 } else { *self.cw.held };
            if let Some(chosen) = crate::invscreen::held_select(after, self.cw.selected, screen.shown, held) {
                // Fan fix F72 (1.15m 0x54D1C) and port fix P28 (#2 row 73): select `chosen` (show 1, no quote).
                ja1_select_soldier(&mut self.cw, &self.h, chosen as i32, 1, 0);
            }
            r
        };
        r
    }
}

impl Drop for Session<'_> {
    fn drop(&mut self) {
        // SAFETY: as in bind.
        unsafe { session_out(&self.cw, self.h.ctx as *mut PlayHost, self.w) };
    }
}

/// The end of a session: the host forgets the library's world, and the world gets the session's values.
///
/// # Safety
/// `host` is the session's PlayHost; no library call reads `cw` while this runs.
pub(super) unsafe fn session_out(cw: &Ja1World, host: *mut PlayHost, w: &mut World) {
    loss_flush(&mut *host, w);
    (*host).ev.poll(cw);
    (*host).world = std::ptr::null_mut();
    cw.store(w);
    w.stash_records = std::mem::take(&mut (*host).stash);
    w.last_quote = (*host).last_quote;
    w.quote_member = (*host).last_member;
    if let Some(t) = (*host).sees_text.take() {
    loss_flush(&mut *host, w);
        w.sees_text = t;
    }
}

/// soldier_update.md "Squad lost" inside host op 188, as in the original: the session of the running library call
/// gives its values to the world, the move to sector 59 runs, and the same session (`cw`, at the same address)
/// then views the new world, so the library goes on in sector 59.
///
/// # Safety
/// `host` is the running Play's PlayHost with `squad_play` / `squad_world` set by `Play::pass` and `world` set by
/// the session of the running library call.
pub(super) unsafe fn squad_lost_now(host: *mut PlayHost) {
    let (play, w, cw) = ((*host).squad_play, &mut *(*host).squad_world, (*host).world);
    session_out(&*cw, host, w);
    (*host).squad_play = std::ptr::null_mut();
    crate::elog!("squad lost inside op 188");
    if let Err(m) = (*play).squad_lost_move(w) {
        crate::elog!("squad lost: {}", m);
    }
    *cw = Ja1World::view(w);
    (*host).stash = std::mem::take(&mut w.stash_records);
    (*host).last_quote = w.last_quote;
    (*host).last_member = w.quote_member;
    (*host).world = cw;
    (*host).squad_play = play;
}
