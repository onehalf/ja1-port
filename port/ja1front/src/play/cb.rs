use crate::host::Ja1Host;
use std::ffi::c_void;
use ja1logic::ffi::{ja1_hide_path_marks, ja1_merc_join, ja1_merc_quote, ja1_rest, ja1_stat_practice};
use super::host::*;
use super::runtime::note_join_row;
use super::session::squad_lost_now;

/// world_load.md section 9 step 1: the host ops of the morning's "Not enough funds" dialog (strategic.md), or None
/// for any other op. Op 221 inv_poll: the next poll of the window (`pay_win`) or of the script (`pay_polls`); none
/// left: 1 (stop, as before the dialog had a front-end). Op 270 pd_message keeps its text, 271 / 272 the blink
/// timer on the game clock (crate::dostime; the script's elapsed time is always 0), 275 pd_ask the answer, 268 island_map asks for a new picture.
///
/// # Safety
/// `host.world` is the world of the running library call; `args` holds `nargs` values.
pub(super) unsafe fn pay_op(host: &mut PlayHost, op: i32, args: *const i32, nargs: i32) -> Option<u32> {
    let arg = |i: i32| if !args.is_null() && i < nargs { *args.add(i as usize) } else { 0 };
    Some(match op {
        221 => {
            let p = match host.pay_win.as_mut() {
                Some(f) => {
                    let redraw = std::mem::take(&mut host.pay_redraw);
                    f(&host.pay_msgs, &host.pay_view, redraw)
                }
                None => host.pay_polls.pop_front().map(|(x, y, b, a, ms)| {
                    if let Some(f) = host.pay_shot.as_mut() {
                        f(&host.pay_msgs, &host.pay_view, None);
                    }
                    host.pay_answer = a;
                    host.pay_ms = ms;
                    (x, y, b)
                }),
            };
            let Some((x, y, b)) = p else { return Some(1) };
            if !host.world.is_null() {
                let w = &mut *host.world;
                w.mouse_x = x;
                w.mouse_y = y;
                w.mouse_buttons = b as _;
            }
            0
        }
        268 => {
            host.pay_redraw = true;
            0
        }
        // strategic.md "Not enough funds", Dismiss: op 269 puts the panel buffer (fresh payroll numbers) on the screen.
        269 => {
            host.pay_view.fields = true;
            host.pay_redraw = true;
            0
        }
        233 => {
            host.pay_view.tip = 0;
            0
        }
        234 => {
            host.pay_view.tip = arg(0);
            0
        }
        274 => {
            host.pay_view.blink = arg(0) != 0;
            if let Some(f) = host.pay_blink_shot.as_mut() {
                f(&host.pay_view);
            }
            0
        }
        276 => {
            host.pay_quote = arg(0);
            0
        }
        277 => {
            let (k, x0, p) = (arg(0), arg(1), host.pay_quote);
            let w = host.world;
            let muted = !w.is_null() && !(*w).soldiers.is_null()
                && crate::mute::profile(std::slice::from_raw_parts((*w).soldiers, 8 * 512), p as u8);
            let sub = muted || (!w.is_null() && crate::ctlpanel::sub_byte((*w).opt_step_text));
            host.pay_said.push((k, x0, p));
            if let Some(f) = host.pay_say.as_mut() {
                f(k, x0, p, sub, muted);
            } else if let Some(f) = host.pay_end_shot.as_mut() {
                f(&host.pay_view, Some((k, x0, p, sub)));
            }
            0
        }
        278 => {
            host.pay_view.end = true;
            host.pay_view.fields = true;
            host.pay_view.tip = 0;
            0
        }
        279 => {
            host.pay_view.frames.push(arg(0));
            0
        }
        // Op 280 pd_panel_show: the end picture goes to the screen (the window polls once for it).
        280 => {
            if let Some(f) = host.pay_win.as_mut() {
                f(&host.pay_msgs, &host.pay_view, true);
            } else if let Some(f) = host.pay_end_shot.as_mut() {
                f(&host.pay_view, None);
            }
            0
        }
        270 => {
            host.pay_msgs.push(arg(0));
            0
        }
        271 => {
            host.pay_timer = Some(crate::dostime::now_ms());
            0
        }
        272 => match (host.pay_win.is_some(), host.pay_timer) {
            (true, Some(t)) => (crate::dostime::now_ms() - t).clamp(0, i32::MAX as i64) as u32,
            _ => host.pay_ms as u32,
        },
        275 => {
            let (k, family) = (arg(0), arg(1));
            let a = match host.pay_ask.as_mut() {
                Some(f) => f(k, family),
                None => {
                    if let Some(f) = host.pay_shot.as_mut() {
                        f(&host.pay_msgs, &host.pay_view, Some((k, family)));
                    }
                    host.pay_answer
                }
            };
            host.pay_asks.push((k, family, a));
            a as u32
        }
        _ => return None,
    })
}

/// The window's `balloon_win` for the merc balloons of a pass that wait now (not in the story scene).
/// # Safety: `host` is the session's PlayHost, in a host op.
pub(super) unsafe fn balloon_show(host: *mut PlayHost) {
    if (*host).story_scene || !(*host).reactions.iter().any(|r| r.balloon.is_some()) {
        return;
    }
    if let Some(mut f) = (*host).balloon_win.take() {
        f();
        (*host).balloon_win = Some(f);
        (*host).balloon_shown = true;
    }
}

/// The window's `scene_win` in the story scene. # Safety: `host` is the session's PlayHost, in a host op.
pub(super) unsafe fn scene_show(host: *mut PlayHost) {
    if (*host).story_scene {
        if let Some(mut f) = (*host).scene_win.take() {
            f();
            (*host).scene_win = Some(f);
        }
    }
}


pub(super) unsafe extern "C" fn cb_call(ctx: *mut c_void, op: i32, args: *const i32, nargs: i32, out: *mut u8, out_size: i32) -> u32 {
    let r = cb_op(ctx, op, args, nargs, out, out_size);
    (*(ctx as *mut PlayHost)).msg_log();
    r
}

unsafe fn cb_op(ctx: *mut c_void, op: i32, args: *const i32, nargs: i32, out: *mut u8, out_size: i32) -> u32 {
    {
        let host = &mut *(ctx as *mut PlayHost);
        host.ev.host_op(host.world, op, args, nargs);
        host.ev.poll(host.world);
        // #103 map desk rule 10: the DAY LOG line of natives who quit (op 261 natives_quit_msg (number, kind)).
        if op == 261 && nargs >= 2 && !host.world.is_null() && !(*host.world).accounts.is_null() && !(*host.world).sector_state.is_null() {
            let w = &*host.world;
            let acc = std::slice::from_raw_parts(w.accounts as *const u8, 0xA8);
            let st = std::slice::from_raw_parts(w.sector_state as *const u8, 60 * 9);
            let a = std::slice::from_raw_parts(args, 2);
            crate::daylog::quit_op(w.day, w.clock_hour as i32 * 60 + w.clock_minute as i32, a, acc, st);
        }
    }
    // Check aid (window_held_story): the first pass with an item on the cursor plays a quote of Brenda, as StoryFind does. A natural road
    // is not practical: a held item keeps the mouse in the strip, so no walk starts, and a strip press does not act in a walk.
    {
        static AID: std::sync::atomic::AtomicI8 = std::sync::atomic::AtomicI8::new(-1);
        use std::sync::atomic::Ordering::Relaxed;
        if AID.load(Relaxed) < 0 {
            AID.store(std::env::var_os("JA1_HELD_BRENDA").is_some() as i8, Relaxed);
        }
        let w = (*(ctx as *mut PlayHost)).world;
        if AID.load(Relaxed) == 1 && !w.is_null() && !(*w).held.is_null() && *(*w).held != 0 {
            AID.store(0, Relaxed);
            let q = [12];
            cb_call(ctx, 317, q.as_ptr(), 1, std::ptr::null_mut(), 0);
        }
    }
    // The shaded buttons: 0x10454 (op 144: EndTurn 0x121D8, RedrawTacticalPanel? 0x12CBC), 0x10398 (op 148).
    if op == 144 && !args.is_null() && nargs >= 1 {
        crate::strips::set_shade_last(*args);
    } else if op == 148 {
        crate::strips::set_shade_last(0);
    }
    // soldier_update.md "Queue a merc quote" (host op 103 quote_event: slot, event, delay, tile, focus).
    if op == 103 {
        let host = &mut *(ctx as *mut PlayHost);
        let w = host.world;
        if !w.is_null() && !args.is_null() && nargs >= 5 {
            let a = std::slice::from_raw_parts(args, 5);
            queue_quote(w, a, |w, slot| {
                let h = Ja1Host { ctx, random: Some(cb_random), call: Some(cb_call), host_ops: 0 };
                ja1_merc_quote(w, &h, slot);
            });
            crate::elog!("quote queued {} event {:#X} delay {}", a[0] as u8, a[1] as u8, a[2] as u8 as i8);
        }
        return 0;
    }
    if matches!(op, 267 | 276 | 289 | 291 | 295 | 296 | 298 | 328) {
        let a = if args.is_null() || nargs <= 0 { &[][..] } else { std::slice::from_raw_parts(args, nargs as usize) };
        let host = &mut *(ctx as *mut PlayHost);
        let w = host.world;
        let prof = |k: i32| -> u8 {
            if (0..48).contains(&k) && !w.is_null() && !(*w).soldiers.is_null() {
                *(*w).soldiers.add(k as usize * 512 + 0x179)
            } else {
                0xFF
            }
        };
        merc_quote(&mut host.last_quote, &mut host.last_member, prof, op, a);
        if matches!(op, 289 | 291 | 296 | 298) && !w.is_null() && !(*w).soldiers.is_null() && (0..8).contains(&a[0]) {
            let rec = std::slice::from_raw_parts((*w).soldiers.add(a[0] as usize * 512), 512);
            let (m, q, first) = say_args(op, a);
            // Insert #15349: the Murderer warning has no voice, so its text box shows with Subtitles off too.
            let murder = q == 6 && !(*w).profiles.is_null() && (0..64).contains(&m) && crate::balloon::murder_warning(
                rec[0x179] as i32, m, &crate::balloon::profile_nick(std::slice::from_raw_parts((*w).profiles.add(m as usize * 0x5A), 10), 0)).is_some();
            let say = MercSay { k: a[0], x0: rec[0x17A] as i32 * 0x25 + 0xB, p: rec[0x179] as i32, m, q, first,
                                sub: crate::ctlpanel::sub_byte((*w).opt_step_text) || murder || crate::mute::on(rec),
                                muted: crate::mute::on(rec) };
            if matches!(op, 289 | 296) && !(*w).text_buf.is_null() && !(*w).profiles.is_null() && ((0..64).contains(&m) || op == 296) {
                // 0x448A8 encodes its stack name: empty for the reasons 1..4.
                let nick: &[u8] = if m < 0 { &[] } else { std::slice::from_raw_parts((*w).profiles.add(m as usize * 0x5A), 10) };
                let nick = &nick[..nick.iter().position(|&b| b == 0).unwrap_or(nick.len())];
                encode_name(std::slice::from_raw_parts_mut((*w).text_buf, 128), nick);
            }
            host.merc_said.push(say);
            if let Some(f) = host.merc_say.as_mut() {
                f(say);
            }
        }
    }
    if matches!(op, 38 | 302 | 317) {
        let a = if args.is_null() || nargs <= 0 { &[][..] } else { std::slice::from_raw_parts(args, nargs as usize) };
        npc_quote(&mut (*(ctx as *mut PlayHost)).last_quote, op, a);
        let w = (*(ctx as *mut PlayHost)).world;
        if !w.is_null() && !(*w).held.is_null() {
            crate::pointer::speech_arrow(*(*w).held);
        }
        // speech.md "Quote categories": Santino's speech (ai.md Think step 3) = SAN quote 0 of speaker 0x42, voice
        // SAN\66 (the guide's and Brenda's quotes have no sound or text yet).
        if op == 38 {
            let host = &mut *(ctx as *mut PlayHost);
            host.sound.cat_quote("SAN", 0x42, 0);
            host.npc_said.push((9, 0));
        } else {
            // panel.md "The guide's and Brenda's balloons": the voices on the screen sound (these quotes come on
            // the island map and the day's screens), stderr `speech C Q TEXT` per part; guide_said keeps the call
            // for the face balloon.
            let host = &mut *(ctx as *mut PlayHost);
            if host.guide_say.is_some() {
                // The window's balloon at the call: the original waits inside the say, so the quote shows before
                // the guide offer (op 319) of the same day steps (#36 D).
                let under = host.quote_under.clone().map(|(mut s, p)| {
                    if let (Some(r), Some((iso, exe))) = (host.rating, host.sound.files()) {
                        crate::dayloop::rating_word_on(&iso, &exe, &mut s, r);
                    }
                    (s, p)
                });
                if let Some(f) = host.guide_say.as_mut() {
                    f(op, a, under.as_ref().map(|(s, p)| (s.as_slice(), p)));
                }
            } else {
                host.guide_said.push((op, a.to_vec()));
            }
            if !host.voice_later {
                let files = host.sound.files();
                for l in crate::sound::npc_say(files.as_ref().map(|(i, e)| (i.as_str(), e.as_str())), op, a) {
                    crate::elog!("{}", l);
                }
            }
            if op == 317 {
                scene_show(ctx as *mut PlayHost);
            }
        }
    }
    // Op 344 cursor_to_soldier (port_api.md): with an item on the cursor, the soldier's inventory screen runs as
    // key I does. SPEC GAP (front-end): the screen runs after the pass, so the story-item test of the pick-up (combat.md
    // "Picking up a ground item" step 5) sees the cursor before the screen.
    if op == 344 {
        let host = &mut *(ctx as *mut PlayHost);
        let slot = if args.is_null() || nargs <= 0 { -1 } else { *args };
        let w = host.world;
        let held = if w.is_null() || (*w).held.is_null() { 0 } else { *(*w).held };
        crate::elog!("pick up slot {} cursor {}", slot, held);
        if held != 0 && (0..8).contains(&slot) {
            host.pick_inv = Some(slot);
            host.pick_info = true;
        }
        return 0;
    }
    // Strip click ops (panel.md "Clicks on the bottom strip"; port_api.md): op 349 inv_open (slot) = the soldier's
    // inventory screen, run after the pass as key I; op 350 mouse_to (x, y, _) = the window warps the mouse;
    // op 351 wait_up (button) = the window waits for the release (a script's press is already up); op 352 weapon_cursor (slot) = the
    // cursor value from the hand item after the click.
    if op == 85 {
        let host = &mut *(ctx as *mut PlayHost);
        host.call(op);
        if !host.world.is_null() {
            let h = Ja1Host { ctx, random: Some(cb_random), call: Some(cb_call), host_ops: 0 };
            cursor_back_host(host.world, &h);
        }
        return 0;
    }
    if matches!(op, 146 | 147 | 157) {
        let host = &mut *(ctx as *mut PlayHost);
        host.call(op);
        let a = |i: usize| if !args.is_null() && nargs as usize > i { *args.add(i) } else { 0 };
        let now = host.turn_warp.unwrap_or(host.mouse_now);
        let mut saved = crate::pointer::mouse_saved();
        if let Some(p) = crate::pointer::turn_mouse(op, a(0), a(1), now, &mut saved) {
            crate::elog!("turn mouse {} {}", p.0, p.1);
            host.turn_warp = Some(p);
            // MouseSetPos? 0x6820B also writes the game's place.
            crate::pointer::mouse_poll(p);
        }
        crate::pointer::mouse_save(saved);
        if crate::pointer::turn_refresh(op) {
            host.turn_refresh = true;
        }
        match op {
            147 => host.mouse_hold = true,
            157 => {
                host.mouse_hold = false;
                host.turn_back = host.balloon_shown || host.reactions.iter().any(|r| r.balloon.is_some());
                if host.turn_back {
                    crate::elog!("op 157 behind a balloon");
                }
            }
            _ => {}
        }
        return 0;
    }
    if (349..=352).contains(&op) {
        let host = &mut *(ctx as *mut PlayHost);
        let a = |i: usize| if !args.is_null() && nargs as usize > i { *args.add(i) } else { 0 };
        match op {
            349 => {
                let slot = a(0);
                crate::elog!("strip open slot {}", slot);
                if (0..8).contains(&slot) {
                    host.pick_inv = Some(slot);
                }
            }
            350 => host.mouse_to = Some((a(0), a(1))),
            351 => host.wait_up = a(0),
            352 => host.weapon_due = true,
            _ => {}
        }
        return 0;
    }
    // Op 345 disarm_ask (slot, kind; port_api.md): the merc's yes / no question with the face of S[0x179] and his
    // nickname S[0x16E] (panel.md "Merc-face question box", PANEL_P.PCC on the tactical screen): kind 0 "Attempt to
    // disarm explosive?", kind 1 "Remove blue flag?". The answer: the script's next `disarm` line, else the window's
    // box, else no. stderr `disarm ask SLOT KIND ANSWER`.
    if op == 345 {
        let host = &mut *(ctx as *mut PlayHost);
        let a = |i: usize| if !args.is_null() && nargs as usize > i { *args.add(i) } else { 0 };
        let (slot, kind) = (a(0), a(1));
        let w = host.world;
        let text: &[u8] = if kind == 1 { b"Remove blue flag?" } else { b"Attempt to disarm explosive?" };
        let who = if (0..48).contains(&slot) && !w.is_null() && !(*w).soldiers.is_null() {
            let rec = std::slice::from_raw_parts((*w).soldiers.add(slot as usize * 512), 512);
            let nick = &rec[0x16E..0x16E + 9];
            Some((rec[0x179], nick[..nick.iter().position(|&b| b == 0).unwrap_or(9)].to_vec()))
        } else {
            None
        };
        if let Some((p, n)) = who.as_ref() {
            host.disarm_last = Some((text.to_vec(), *p, n.clone()));
        }
        // #86 action_chance (Insert #14343 slice 1): kind 0 shows the step 6 chance from the live stats (no stat
        // changes between this ask and the roll: only RedrawChoice runs there, ai_diff disarm proves it).
        host.disarm_chance = None;
        if kind == 0 && who.is_some() && crate::question::action_chance_on() {
            let c = ja1logic::ai::ja1_disarm_chance((*w).soldiers.add(slot as usize * 512));
            host.disarm_chance = Some(c);
            crate::elog!("disarm chance {} shown {}", c, c.clamp(0, 100));
        }
        let yes = if let Some(y) = host.disarm_answers.pop_front() {
            y
        } else if let (Some(f), Some((p, n))) = (host.disarm_win.as_mut(), who.as_ref()) {
            f(text, *p, n)
        } else {
            false
        };
        crate::elog!("disarm ask {} {} {}", slot, kind, yes as u8);
        return yes as u32;
    }
    // Op 297 raise_offer (slot, start; strategic.md "Salary raise" step 3): the salary box of SalaryDialog? 0x29074
    // with the face of S[0x179], the nickname S[0x16E] and the start offer (salary.rs). The answer: the box of the
    // script's next `raise` line, else the window's box, else NO (0). stderr `raise offer SLOT START RESULT`.
    if op == 297 {
        let host = &mut *(ctx as *mut PlayHost);
        let a = |i: usize| if !args.is_null() && nargs as usize > i { *args.add(i) } else { 0 };
        let (slot, start) = (a(0), a(1) as i16);
        let w = host.world;
        let who = if (0..48).contains(&slot) && !w.is_null() && !(*w).soldiers.is_null() {
            let rec = std::slice::from_raw_parts((*w).soldiers.add(slot as usize * 512), 512);
            let nick = &rec[0x16E..0x16E + 9];
            Some((rec[0x179], nick[..nick.iter().position(|&b| b == 0).unwrap_or(9)].to_vec()))
        } else {
            None
        };
        let r = if let Some(keys) = host.raise_presses.pop_front() {
            if let Some((p, n)) = who.as_ref() {
                host.raise_last = Some((*p, n.clone(), start, keys.clone()));
            }
            crate::salary::script_offer(start, &keys)
        } else if let (Some(f), Some((p, n))) = (host.raise_win.as_mut(), who.as_ref()) {
            f(*p, n, start)
        } else {
            0
        };
        crate::elog!("raise offer {} {} {}", slot, start, r);
        return r as i32 as u32;
    }
    // Ops 180 hit_location, 182 interrupt_check (shooting.md batch 3) are library ops now (host_ops 0). Ops 181
    // knockdown_anim and 184-188 (merc_sees, squad_lost; death_show: above; 187 sector_won is a library op): nothing
    // (result 0, as every other op). Op 185 click_panel goes to `PlayHost::click_panel` (CursorModeSet 0x1C438).
    // Op 190 reloaded: 0 (no reload message). Ops 191 first_aid (0: no first aid),
    // 192 attack_cursor, 193 voc (click.md): nothing. Op 194 banner (turns.md Turn start): the host keeps the
    // banner's text and colour (`PlayHost::banner`); op 123 turn_banner is a library op now (Turn start).
    // sound.md "Requests": the sound ops start or load sounds (the result stays that of the host call).
    {
        let host = &mut *(ctx as *mut PlayHost);
        let a = if args.is_null() || nargs <= 0 { &[][..] } else { std::slice::from_raw_parts(args, nargs as usize) };
        let w = host.world;
        // CursorModeSet? 0x1C438 (op 185 click_panel of TacticalClick, SoldierDies and StoryFind): Play sets the
        // cursor mode and runs MoveCursorState on that slot after the call.
        if op == 185 && a.len() >= 2 {
            host.click_panel = Some((a[0], a[1]));
        }
        if op == 65 && !w.is_null() && !(*w).soldiers.is_null() {
            let all = std::slice::from_raw_parts_mut((*w).soldiers, 48 * 512);
            let (k, c) = (a.first().copied().unwrap_or(0), a.get(1).copied().unwrap_or(0));
            if let Some((fx, rate, vol)) = crate::sound::effect_slot(all, k, c) {
                let chan = host.sound.free_chan();
                if (0..8).contains(&k) && crate::barks::on() {
                    let r = &all[k as usize * 512..k as usize * 512 + 512];
                    // The slowed 1994 voice follows the mod's own rule too (barks::strained).
                    let (h, e) = crate::barks::condition(r);
                    let rate = crate::barks::rate(h, e);
                    crate::elog!("merc sound {} {} effect {} rate {}", k, c, fx, rate);
                    host.sound.bark_sfx(r[0x179], c, fx, crate::barks::strained(h, e), rate, vol);
                } else {
                    crate::elog!("merc sound {} {} effect {} rate {}", k, c, fx, rate);
                    host.sound.op(60, &[fx, rate, vol, 1], &[]);
                }
                if (0..8).contains(&k) {
                    host.sound.merc_bark(chan); // (mod dg_lines: a line waits for the bark)
                }
            }
        }
        // Mod dg_lines (ja1logic dglines.rs): (slot, line); line 0 = the merc was hit, his waiting line goes.
        if op == ja1logic::ai::op::DG_LINE && a.len() >= 2 && (0..8).contains(&a[0]) && !w.is_null() && !(*w).soldiers.is_null() {
            let (k, q) = (a[0] as usize, a[1]);
            let r = std::slice::from_raw_parts((*w).soldiers.add(k * 512), 512);
            if q == ja1logic::dglines::CANCEL {
                host.sound.dg_line_cancel(Some(k));
            } else if !crate::mute::on(r) && !host.reactions.iter().any(|o| o.balloon.is_some())
                && crate::dgvoice::line_wanted((*w).day as i32, r[0x179], q)
            {
                host.sound.dg_line(k, r[0x179], q, (*w).day as i32);
            }
        }
        if op == 210 && a.len() >= 5 && !w.is_null() {
            if let Some((m, d)) = host.sound.door_film(a[0], a[1], a[2], (*w).tileset) {
                host.door_films.push((m, a[3], a[4], d));
            }
        }
        // LoadPopups? 0x288DC (op 71, anim words 0x1D5 / 0x1D6): the picture grows over the merc's slot after the
        // pass. The original does nothing for a slot above 7 (only the player's team has the pictures).
        if op == 71 && a.len() >= 2 && (0..8).contains(&a[0]) && !w.is_null() {
            host.popups.push((a[0] as u8, a[1], (*w).selected));
        }
        // RedrawMercPortrait? 0x336B4 (StopAnim's step sound off, host op 139 with the soldier's slot): the portrait
        // panel of team slot < 8 redraws while opt_onscreen < 2 and the selected slot's stop clears the cursor tile
        // 0x229D2C = 0xC41 (the animated tile marker 0x229CAC keeps its life). The portrait is the front-end's
        // whole-frame draw; the cursor tile clear goes to Play (PlayHost::marker_clear).
        if op == 139 && a.len() >= 1 && !w.is_null() && stop_redraw((*w).opt_onscreen, a[0], (*w).selected).1 {
            host.marker_clear = true;
        }
        let soldiers = if w.is_null() || (*w).soldiers.is_null() { &[][..] } else { std::slice::from_raw_parts((*w).soldiers, 8 * 512) };
        host.sound.op(op, a, soldiers);
        // #14168: the window plays the door films now, with their cue sound (op 210 above), before a bark of the pass.
        let hp = host as *mut PlayHost;
        if op == 210 && !(*hp).door_films.is_empty() {
            if let Some(mut f) = (*hp).film_win.take() {
                f();
                (*hp).film_win = Some(f);
            }
        }
        // The op 71 popups show now too (story scene: after the pass, as its balloons).
        if op == 71 && !(*hp).popups.is_empty() && !(*hp).story_scene {
            if let Some(mut f) = (*hp).popup_win.take() {
                f();
                (*hp).popup_win = Some(f);
            }
        }
    }
    let r = (*(ctx as *mut PlayHost)).call(op);
    // Section 8 "End-of-day screen": ops 254..260, 206, 207, 37, 57 and 215 while the screen is open.
    {
        let a = if args.is_null() || nargs <= 0 { &[][..] } else { std::slice::from_raw_parts(args, nargs as usize) };
        if let Some(v) = crate::eod::host_op(&mut *(ctx as *mut PlayHost), op, a) {
            return v;
        }
        // The screen is not open: FadePalette? on the tactical picture (TacticalLoop 0x1136B, TraverseMove 0x3164E, StoryFind).
        if op == 215 {
            scene_show(ctx as *mut PlayHost);
        }
        let host = &mut *(ctx as *mut PlayHost);
        if let (215, true, [_, n, from, to, ..]) = (op, ja1logic::fanfix::on(28) && !host.battle_show.is_empty(), a) {
            // Fan fix F28: the battle show of the leave cleanup came first; it plays lit after the pass, then the fade.
            host.fade_held = Some((*n, *from, *to));
        } else if let (215, Some(f), [_, n, from, to, ..]) = (op, host.fade_win.as_mut(), a) {
            f(*n, *from, *to);
        }
    }
    // Section 9: during the morning op 221 inv_poll answers 1 (stop: no "Not enough funds" dialog yet); op 301
    // payroll_show: the payroll screen of the front-end; op 304 sunrise_show: the title shows "Day N"; op 303 day_ask: the answer of the
    // front-end (the window waits for Y / N, the script gives it).
    {
        let host = &mut *(ctx as *mut PlayHost);
        // panel.md "The mouse pointer": the morning's shapes (payroll 201, the funds dialog 0 then 201, 0 after the
        // stat changes).
        let shape = match op {
            301 | 278 => Some(201),
            226 if host.day_phase && host.inv.is_null() && (args.is_null() || nargs < 1 || *args == 0) => Some(0),
            287 => Some(0),
            _ => None,
        };
        if let (Some(s), Some(f)) = (shape, host.pointer.as_mut()) {
            f(s);
        }
        if let (Some((x, y)), Some(f)) = (crate::mouselimit::place_of_op(op), host.mouse_place.as_mut()) {
            f(x, y);
        }
        if let (Some(l), Some(f)) = (crate::mouselimit::of_op(op), host.mouse_limit.as_mut()) {
            f(l);
        }
        if host.day_phase && host.inv.is_null() {
            if let Some(v) = pay_op(host, op, args, nargs) {
                return v;
            }
        }
        if (282..=287).contains(&op) {
            let a = if args.is_null() || nargs <= 0 { &[][..] } else { std::slice::from_raw_parts(args, nargs as usize) };
            if let Some(l) = host.xp_op.as_mut().and_then(|f| f(op, a)) {
                crate::elog!("{}", l);
                host.payroll_lines.push(l);
            }
            return 0;
        }
        if op == 301 {
            // strategic.md "The payroll screen": the screen before it is the replay screen at its end.
            let under = host.replay_last.as_ref().map(|(s, _)| s.as_slice()).or(host.replay_start.as_deref());
            if let Some(l) = host.payroll_show.as_mut().and_then(|f| f(under)) {
                crate::elog!("{}", l);
                host.payroll_lines.push(l);
            }
            return 0;
        }
        if op == 304 {
            host.sunrise_shown = true;
            crate::sunrise::host_op(host);
            return 0;
        }
        // The strategic screen opening: op 305 merc_gone keeps the profile; ops 306 map_show and 302 guide_say:
        // nothing.
        // Story events (step 1 of the opening): op 307 quest_record (n) gives QUESTS.DAT bytes 250 (n − 5) .. + 249
        // (zero past the end of the file); op 308 stash_take (type, take) with the store records (port_api.md):
        // the first record of that type; take ≠ 0 takes it out.
        if op == 307 {
            let n = if !args.is_null() && nargs >= 1 { *args } else { 5 };
            if !out.is_null() && out_size > 0 {
                quest_record(host.quests.as_deref(), n, std::slice::from_raw_parts_mut(out, out_size as usize));
            }
            return 0;
        }
        // Op 206 pal_cycle outside the end-of-day screen: the tactical palette rotates (first .. last toward the
        // lower index); the window applies it to its palette.
        if op == 206 && !args.is_null() && nargs >= 2 {
            host.pal_rot.push((*args, *args.add(1)));
            return 0;
        }
        // The crater file (library op 336 explode_art): op 86 open_patch kind 5 opens DAT\EXPLODE.DAT, op 96 seek,
        // op 87 read (n) copies from the position, op 88 close. SPEC GAP: no file (or another kind): -1, reads give
        // 0 bytes.
        if matches!(op, 86 | 87 | 88 | 96) {
            let a0 = if !args.is_null() && nargs >= 1 { *args } else { 0 };
            match op {
                86 => {
                    host.explode_pos = (a0 == 5 && host.explode.is_some()).then_some(0);
                    return if host.explode_pos.is_some() { 0 } else { u32::MAX };
                }
                96 => {
                    if host.explode_pos.is_some() {
                        host.explode_pos = Some(a0.max(0) as usize);
                    }
                    return 0;
                }
                87 => {
                    let (Some(f), Some(pos)) = (host.explode.as_ref(), host.explode_pos) else { return 0 };
                    if out.is_null() || out_size <= 0 {
                        return 0;
                    }
                    let o = std::slice::from_raw_parts_mut(out, out_size as usize);
                    let k = (a0.max(0) as usize).min(o.len()).min(f.len().saturating_sub(pos));
                    o[..k].copy_from_slice(&f[pos..pos + k]);
                    host.explode_pos = Some(pos + k);
                    return k as u32;
                }
                _ => {
                    host.explode_pos = None;
                    return 0;
                }
            }
        }
        if op == 308 {
            let t = if !args.is_null() && nargs >= 1 { *args as u8 } else { 0 };
            let take = !args.is_null() && nargs >= 2 && *args.add(1) != 0;
            return stash_take(&mut host.stash, t, take);
        }
        // Op 264 stash_put (type, count, condition): the sorted insert of the item store (strategic.md).
        if op == 264 {
            let a = |i: usize| if !args.is_null() && nargs as usize > i { *args.add(i) as u8 } else { 0 };
            return stash_put(&mut host.stash, a(0), a(1), a(2));
        }
        // Host ops of the day clock (section 8): 309 day_bar keeps the bar length; 310 enemy_pick and 311
        // enemy_move, 312 guard_enter and 329 enemy_walk_in are library ops (strategic.md Enemy moves, Walk-ins);
        // 313 mode_banner, 316 refresh: the window draws anyway; 314 guards_msg: the status line text; 315
        // mouse_release: nothing to wait for.
        if op == 309 {
            let w = host.world;
            if !w.is_null() {
                host.day_bar = (*w).day_bar;
            }
            return 0;
        }
        if op == 314 {
            let count = if !args.is_null() && nargs >= 1 { *args } else { 0 };
            let number = if !args.is_null() && nargs >= 2 { *args.add(1) } else { 0 };
            host.status_msg(guards_text(count, number));
            return 0;
        }
        if matches!(op, 311 | 312 | 313 | 315 | 316) {
            return 0;
        }
        // The guide's advice: 317 brenda_say keeps the quote (no sound or text yet, as op 302 guide_say);
        // 318 panel_draw: the map draws its panel when it opens; 319 guide_offer answers guide_yes; 320 merc_join
        // calls ja1_merc_join (strategic.md "A merc joins the team"); the screens load the new face themselves.
        if op == 317 {
            let q = if !args.is_null() && nargs >= 1 { *args } else { 0 };
            host.brenda.push(q);
            crate::elog!("brenda says quote {}", q);
            return 0;
        }
        if op == 318 {
            return 0;
        }
        // Op 292 corpse_ask (cost, can_pay; strategic.md "Corpse export" step 2): "Dish out $cost for corpse
        // export?" in the question box over the island map. The answer: the script's next `corpse` line, else the
        // window's box, else no. With can_pay = 0 the answer does not count (only the box's yes row differs). stderr
        // `corpse ask COST CAN_PAY ANSWER`.
        if op == 292 {
            let a = |i: usize| if !args.is_null() && nargs as usize > i { *args.add(i) } else { 0 };
            let (cost, can) = (a(0), a(1) != 0);
            let yes = if let Some(y) = host.corpse_answers.pop_front() {
                y
            } else if let Some(f) = host.corpse_win.as_mut() {
                f(cost, can)
            } else {
                false
            };
            host.corpse_last = Some((cost, can, yes));
            crate::elog!("corpse ask {} {} {}", cost, can as u8, yes as u8);
            return yes as u32;
        }
        // Op 294 corpse_end: the grudges at the end of the corpse export (smoke corpse_grudge reads them).
        let w = host.world;
        if op == 294 && !w.is_null() && !(*w).profiles.is_null() {
            for p in 0..60usize {
                let m = *(*w).profiles.add(p * 0x5A + 0x3B);
                if m < 60 {
                    crate::elog!("corpse grudge {} hates {}", p, m);
                }
            }
        }
        if op == 319 {
            let p = if !args.is_null() && nargs >= 1 { *args } else { 0 };
            host.offers.push(p);
            return match host.guide_ask.as_mut() { Some(f) => f(p) as u32, None => host.guide_yes as u32 };
        }
        // Op 105 stat_practice (slot, stat, n, flag): ja1_stat_practice on the world of the running call
        // (world_load.md section 8 "Stat practice"; combat.md Stat practice). Op 281 practice (team slot, stat,
        // amount, flag) of the morning duties is the same work with a 16-bit amount (strategic.md Morning duties).
        if op == 105 || op == 281 {
            let a = |i: usize| if !args.is_null() && nargs as usize > i { *args.add(i) } else { 0 };
            let w = host.world;
            if !w.is_null() {
                let h = Ja1Host { ctx, random: Some(cb_random), call: Some(cb_call), host_ops: 0 };
                ja1_stat_practice(w, &h, a(0), a(1), a(2), a(3));
            }
            return 0;
        }
        if op == 320 {
            let p = if !args.is_null() && nargs >= 1 { *args } else { 0 };
            let w = host.world;
            if !w.is_null() {
                let h = Ja1Host { ctx, random: Some(cb_random), call: Some(cb_call), host_ops: 0 };
                let k = ja1_merc_join(w, &h, p);
                crate::elog!("profile {} joins the team in slot {}", p, k);
                // Insert #15143 part 2c / #15151 trap 1: the new hire's start-of-day row = its counters after
                // merc_join's random seed (strategic.md "A merc joins the team" step 7), so the seed is no gain.
                note_join_row(&*w, k);
            }
            return 0;
        }
        // The day's verdict: op 330 home_lost_msg and op 331 rating_word (score) keep what came (the day loop shows
        // it).
        if op == 330 {
            host.home_lost = true;
            return 0;
        }
        if op == 331 {
            host.rating = Some(if !args.is_null() && nargs >= 1 { *args } else { 0 });
            return 0;
        }
        if op == 305 {
            host.gone.push(if !args.is_null() && nargs >= 1 { *args } else { 0 });
            return 0;
        }
        if op == 303 {
            let mut v = [0i32; 4];
            for (i, x) in v.iter_mut().enumerate() {
                if !args.is_null() && (i as i32) < nargs {
                    *x = *args.add(i);
                }
            }
            host.day_ask_args = Some(v);
            if let Some(f) = host.ask_show.as_mut() {
                f(v);
            }
            return match host.day_ask.as_mut() {
                Some(f) => f(v),
                None => 0,
            };
        }
    }
    // Section 8 "Inventory screen": the screen's ops while it is open.
    let inv = (*(ctx as *mut PlayHost)).inv;
    if !inv.is_null() {
        let a = if args.is_null() || nargs <= 0 { &[][..] } else { std::slice::from_raw_parts(args, nargs as usize) };
        let h = Ja1Host { ctx, random: Some(cb_random), call: Some(cb_call), host_ops: 0 };
        let w = (*(ctx as *mut PlayHost)).world;
        if !w.is_null() {
            if let Some(v) = (*inv).op(w, &h, op, a) {
                return v;
            }
        }
    }
    // #98 ui_revamp DRINK / CAMO (`ja1_act_item` with no inventory screen open): op 241 rest (slot, amount, redraw) as
    // the screen does it, op 237 inv_extra (sound, text): the screen's sound and, with Subtitles on, its text as a
    // tactical status text (the screen's box needs the screen picture).
    if (op == 241 || op == 237) && inv.is_null() && !args.is_null() && nargs >= 2 {
        let host = &mut *(ctx as *mut PlayHost);
        let a = std::slice::from_raw_parts(args, nargs as usize);
        if op == 241 {
            let h = Ja1Host { ctx, random: Some(cb_random), call: Some(cb_call), host_ops: 0 };
            if !host.world.is_null() {
                ja1_rest(host.world, &h, a[0], a[1], a.get(2).copied().unwrap_or(0));
            }
        } else {
            let (member, text) = crate::invscreen::extra_names(a[0], a[1]);
            let played = !member.is_empty() && host.sound.inv_extra(member);
            if crate::iteminfo::subtitles() && !text.is_empty() {
                host.status_msg(text.to_string());
            }
            crate::elog!("act extra {} {}", if played { member } else { "-" }, if text.is_empty() { "-" } else { text });
        }
        return 0;
    }
    // Ops 55 ui_refresh (force) and 199 cursor_state (slot): Hide path marks (force; 0 for op 199) on the world of
    // the running call (select.md). Ops 195..200: the front-end's selection state (`SelectUi`).
    if op == 55 || op == 199 {
        let w = (*(ctx as *mut PlayHost)).world;
        if !w.is_null() {
            let force = if op == 55 && !args.is_null() && nargs >= 1 { *args } else { 0 };
            ja1_hide_path_marks(w, std::ptr::null(), force);
        }
    }
    // soldier_update.md "Merc sighting": op 184 keeps its bytes for the loop head; op 54 merc_message is a Merc
    // message with an empty text.
    if op == 184 {
        let a = if args.is_null() || nargs <= 0 { &[][..] } else { std::slice::from_raw_parts(args, nargs as usize) };
        crate::sighting::merc_sees(&mut (*(ctx as *mut PlayHost)).sight, a);
        return 0;
    }
    // soldier_update.md "Team quote": op 202 won_quote (q, range, 1).
    if op == 202 && !args.is_null() && nargs >= 2 {
        let host = &mut *(ctx as *mut PlayHost);
        let h = Ja1Host { ctx, random: Some(cb_random), call: Some(cb_call), host_ops: 0 };
        let (q, range) = (*args as u8 as i8, *args.add(1));
        let w = host.world;
        if w.is_null() || (*w).soldiers.is_null() {
            return 0;
        }
        let recs = std::slice::from_raw_parts((*w).soldiers, 8 * 512);
        crate::sighting::team_quote(recs, range, |n| cb_random(ctx, n), |k| {
            if host.log {
                crate::elog!("team quote {} {}", k, q);
            }
            let mut cry = None;
            let m = crate::sighting::merc_message(w, &h, k, q, 0x40, "", &mut host.msg_box, &mut cry);
            host.spotted_cry(cry);
            if let Some(m) = m {
                host.say(&m);
                host.reactions.push(m);
            }
        });
        balloon_show(ctx as *mut PlayHost);
        return 0;
    }
    // Check aid (window_story_right): the mercs of the scene stand close together, so a merc's view move shows only from a far view.
    if op == 54 && (*(ctx as *mut PlayHost)).story_scene && std::env::var_os("JA1_STORY_FAR").is_some() {
        static DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        let w = (*(ctx as *mut PlayHost)).world;
        if !w.is_null() && !DONE.swap(true, std::sync::atomic::Ordering::Relaxed) {
            ((*w).view_x, (*w).view_y) = (0, 0);
        }
    }
    if op == 54 && !args.is_null() && nargs >= 3 {
        let host = &mut *(ctx as *mut PlayHost);
        let h = Ja1Host { ctx, random: Some(cb_random), call: Some(cb_call), host_ops: 0 };
        let (k, how, near) = (*args as u8, *args.add(1) as u8 as i8, *args.add(2));
        let mut cry = None;
        let r = crate::sighting::merc_message(host.world, &h, k, how, near, "", &mut host.msg_box, &mut cry);
        host.spotted_cry(cry);
        if let Some(r) = r {
            host.say(&r);
            host.reactions.push(r);
        }
        balloon_show(ctx as *mut PlayHost);
        // StoryFind 0x6179C waits inside each quote: a right click on one balloon keeps the view for the next quote.
        scene_show(ctx as *mut PlayHost);
        return 0;
    }
    // turns.md step 19 "Sector line": op 167 speech_ready = the count of live mercs (0x410C4); op 168 sector_speech
    // (slot, sector) = the native guide's sector line (0x297D4).
    if op == 164 || op == 165 {
        let host = &mut *(ctx as *mut PlayHost);
        host.wipes.push((op - 164) as u8);
        if host.log {
            crate::elog!("wipe {}", if op == 164 { "close" } else { "open" });
        }
        return 0;
    }
    if op == 167 {
        return crate::sighting::live_mercs((*(ctx as *mut PlayHost)).world) as u32;
    }
    if op == 168 && !args.is_null() && nargs >= 2 {
        let host = &mut *(ctx as *mut PlayHost);
        let h = Ja1Host { ctx, random: Some(cb_random), call: Some(cb_call), host_ops: 0 };
        if let Some(r) = crate::sighting::sector_line(host.world, &h, *args, *args.add(1)) {
            if host.log {
                crate::elog!("sector line {} {}", r.slot, r.how);
            }
            host.say(&r);
            host.reactions.push(r);
        }
        return 0;
    }
    // Check aid (window_balloon_new_turn): a merc quote written at the start of NewTurn?, so that its step 6 plays it, and the
    // MouseRestorePos2? behind SelectMerc? stands behind the balloon. Value "new": the aid of op 99 below has no effect then.
    // An enemy is selected at that point only behind the enemies' turn, not at the combat start of the first pass.
    if op == 158 && std::env::var("JA1_TURN_QUOTE").map_or(false, |v| v == "new") {
        let host = &*(ctx as *mut PlayHost);
        if !host.world.is_null() && (*host.world).combat != 0 && (*host.world).selected >= 8 && (*host.world).merc_to_show < 8 {
            let slot = (*host.world).merc_to_show;
            crate::elog!("new turn quote {}", slot);
            (*host.world).quote_slot = slot;
            (*host.world).quote_event = 1;
            (*host.world).quote_delay = 0;
        }
    }
    // Op 99 focus (slot, flag): the view goes to the soldier (world_load.md section 8 "Focus").
    if op == 99 && !args.is_null() && nargs >= 2 {
        let a = std::slice::from_raw_parts(args, 2);
        // Check aid (window_balloon_back): a merc quote for the merc that NewTurn? selects next (focus, then SelectMerc?), the same
        // write that the original got at 0x12A17 (live on #31, build/probe/live_turnquote2.py).
        let host = &*(ctx as *mut PlayHost);
        if host.mouse_hold && a[0] < 8 && !host.world.is_null() && std::env::var("JA1_TURN_QUOTE").map_or(false, |v| v != "new") {
            crate::elog!("turn quote {} interrupter {}", a[0], (*host.world).interrupter);
            (*host.world).quote_slot = a[0] as u8;
            (*host.world).quote_event = 1;
            (*host.world).quote_delay = 0;
        }
        crate::focus::focus_world((*(ctx as *mut PlayHost)).world, a[0], a[1]);
        return 0;
    }
    // Op 357 slide_view (tile): fan fix F15 slides the view to a down enemy that bled (EnemiesTurn? step 6).
    if op == 357 && !args.is_null() && nargs >= 1 {
        crate::focus::slide_world((*(ctx as *mut PlayHost)).world, *args);
        return 0;
    }
    // Op 205 tile_anim (tile, kind): the front-end's animation timers start a water ripple (kind 0, Update end
    // step 2) or a fire (kind 1, effect_pass).
    if op == 205 && !args.is_null() && nargs >= 2 {
        let host = &mut *(ctx as *mut PlayHost);
        let a = std::slice::from_raw_parts(args, 2);
        let w = host.world;
        if !w.is_null() && !(*w).tiles.is_null() {
            let tiles = std::slice::from_raw_parts_mut((*w).tiles, crate::world::size::TILES);
            if a[1] == 1 {
                // effect_pass: the fire of a kind-3 record (DrawProjectilePass? 0x1769B StartTileAnim table 0x9562E).
                if host.anims.start_table(a[0], FIRE_FRAMES, FIRE_TABLE_COUNT, tiles).is_some() {
                    crate::elog!("fire {}", a[0]);
                }
            } else {
                host.anims.start(a[0], a[1], tiles);
            }
        }
        return 0;
    }
    // Op 183 loss_msg: the stat-loss message starts its timer (`loss_flush` gives it to the world, loss_pass shows it).
    if op == 183 && !args.is_null() && nargs >= 3 {
        (*(ctx as *mut PlayHost)).loss_new.push((*args, *args.add(1), *args.add(2)));
    }
    // Op 57 merc_text (slot, text, ms): a message box "NAME TEXT" for ms (panel.md "Tactical messages").
    if op == 57 && !args.is_null() && nargs >= 3 {
        let host = &mut *(ctx as *mut PlayHost);
        let w = host.world;
        let k = *args as u8 as usize;
        if host.inv.is_null() && !w.is_null() && !(*w).soldiers.is_null() && k < 48 {
            let rec = std::slice::from_raw_parts((*w).soldiers.add(k * 512), 512);
            if let Some(t) = merc_text(rec, *args.add(1)) {
                host.msg_box = Some((t, *args.add(2) as u32));
            }
        }
    }
    // Op 186 death_show (slot, quiet) (shooting.md "Merc dies"): a loud death shows "NAME is dead!" for 800 ms
    // (the sound is in sound.rs).
    if op == 186 && !args.is_null() && nargs >= 2 {
        let host = &mut *(ctx as *mut PlayHost);
        let w = host.world;
        let (k, quiet) = (*args as u8 as usize, *args.add(1));
        if !w.is_null() && !(*w).soldiers.is_null() && k < 8 {
            let rec = std::slice::from_raw_parts((*w).soldiers.add(k * 512), 512);
            crate::elog!("death show {} quiet {}", k, quiet);
            crate::panel::note_dead_face(k);
            if quiet == 0 {
                let text = if host.inv.is_null() { dead_text(rec) } else { None };
                host.morph.push((k as u8, text));
            }
        }
    }
    // Op 125 message (text): the text in a message box (port_api.md op 125, panel.md "Tactical messages").
    if op == 125 && !args.is_null() && nargs >= 1 {
        if let Some(t) = message_text(*args) {
            (*(ctx as *mut PlayHost)).status_msg(t.to_string());
        }
    }
    // Op 129 show_msg (port_api.md op 129 step_text): a subtitle in the message box for 500 ms: 0..5 the loud
    // step-noise texts, 6 the trigger's "click" (ShowMessage 0x27B98 of PlayEmptyClick 0x1ABAC, Subtitles on).
    if op == 129 && !args.is_null() && nargs >= 1 {
        const TEXTS: [&str; 7] = ["splash", "SPLASH!", "clunk", "CLUNK!", "snap", "SNAP!", "click"];
        if let Some(t) = TEXTS.get(*args as usize) {
            (*(ctx as *mut PlayHost)).msg_box = Some((t.to_string(), 500));
        }
    }
    // Ops 203 enemies_msg (MsgEnemiesNearby 0x1B0EC sets the flag 0x22A0CF after the box) and 326 guard_sees_msg:
    // a message box (panel.md "Tactical messages").
    if op == 203 {
        (*(ctx as *mut PlayHost)).msg_box = Some(nearby_box());
    }
    // Op 204 music (theme, stop first) and op 216 music_stop: music.md "Theme state" (theme -1 = stop).
    if op == 204 && !args.is_null() && nargs >= 2 {
        let (t, f) = (*args, *args.add(1));
        crate::music::with(|m| m.play(t, f != 0));
    }
    if op == 216 {
        crate::music::with(|m| m.stop_theme());
    }
    // Op 188 squad_lost: music.md "Who plays what", theme 6.
    if op == 188 {
        crate::music::with(|m| m.play(6, false));
        let ph = ctx as *mut PlayHost;
        if !(*ph).squad_play.is_null() && !(*ph).world.is_null() {
            squad_lost_now(ph);
        } else {
            (*ph).squad_lost = true;
        }
    }
    if op == 326 {
        (*(ctx as *mut PlayHost)).msg_box = Some(("Guard sees a new enemy!".to_string(), 25000));
    }
    // Op 348 walter_say (q) (combat.md "walter_say"): the listening device's clip on the speech channel and, with
    // Subtitles on, its caption in a message box until the clip ends; stderr `walter Q TEXT`.
    // Op 72 stop_walk (slot, flag): StopWalk 0x104C8, the busy display of the selected merc's walk in a fight.
    if op == 72 && !args.is_null() && nargs >= 2 {
        let host = &mut *(ctx as *mut PlayHost);
        let w = host.world;
        if !w.is_null() {
            crate::strips::stop_walk(*args as u8, *args.add(1), (*w).combat, (*w).selected, &mut (*w).view_hold, &mut (*w).turn_shown);
        }
        return 0;
    }
    if op == 348 && !args.is_null() && nargs >= 1 {
        let host = &mut *(ctx as *mut PlayHost);
        // ClearMarksBeforeQuote? 0x11418, called by PlayWalterQuote 0x3C574 before the quote's wait loop: path
        // marks off, AP number and cursor tile none, over_map / mouse wobble 0.
        let w = host.world;
        if !w.is_null() {
            ja1_hide_path_marks(w, std::ptr::null(), 0);
        }
        host.cursor_reset = true;
        let q = *args;
        let files = host.sound.files();
        let (clip, text) = files.map(|(iso, exe)| walter_files(&iso, &exe, q)).unwrap_or_default();
        // PlayWalterQuote 0x3C574: with Sound FX off SpeechStream plays nothing, and the caption box gets its 2000 ms.
        let clip = clip.filter(|_| !host.sound.fx_off);
        let ms = clip.as_ref().map(|d| d.len() as u64 * 1000 / 0x2B11).unwrap_or(0);
        if let Some(d) = clip {
            host.sound.speech_raw(&format!("wp{}", q), 0x2B11, 0x7F, &d);
        }
        if host.log {
            crate::elog!("walter {} {}", q, text);
        }
        if crate::iteminfo::subtitles() && !text.is_empty() {
            host.msg_box = Some((text, ms.max(2000) as u32));
        }
        return 0;
    }
    // strategic.md "The day replay": op 89 replay_event adds to the day's list; ops 353..356 of `ja1_day_replay`
    // answer from it (no Escape: the window plays the sounds after the library call, a key ends them).
    if op == 89 || (353..=356).contains(&op) {
        let host = &mut *(ctx as *mut PlayHost);
        let a = if args.is_null() { &[][..] } else { std::slice::from_raw_parts(args, nargs.max(0) as usize) };
        let arg = |i: usize| a.get(i).copied().unwrap_or(0);
        return match op {
            89 => {
                record_replay_event(&mut host.replay_events, arg(0), arg(1), arg(2));
                0
            }
            353 => replay_count(&host.replay_events),
            354 => {
                let e = host.replay_events.get(arg(0).max(0) as usize).copied().unwrap_or([0; 3]);
                e[0] as u32 | (e[1] as u32) << 8 | (e[2] as u32) << 16
            }
            355 => {
                if host.log {
                    crate::elog!("replay anim {} {} {} {}", arg(0), arg(1), arg(2), arg(3));
                }
                let r = replay_table(host);
                match (host.replay_pic.as_mut(), r) {
                    (Some(p), Some(r)) => {
                        p.carry = (*host.world).replay_carry;
                        p.anim(arg(0), [arg(1), arg(2), arg(3), arg(4), arg(5)], &r);
                        host.replay_show.append(&mut p.out);
                    }
                    _ => host.replay_show.extend(replay_steps(arg(0), [arg(1), arg(2), arg(3)])),
                }
                0
            }
            _ => {
                // strategic.md "The replay pictures": op 356 replay_draw (k, a).
                if let (Some(r), true) = (replay_table(host), host.replay_pic.is_some()) {
                    let p = host.replay_pic.as_mut().unwrap();
                    p.draw(arg(0), arg(1), &r);
                    host.replay_show.append(&mut p.out);
                }
                0
            }
        };
    }
    // Ops 332 battle_ui, 333 battle_wait, 334 battle_box (strategic.md "The battle show"): steps of the show, played
    // after the pass. SPEC GAP (front-end): the waits come after the pass, so op 333 always answers "not skipped".
    if (332..=334).contains(&op) && !args.is_null() && nargs >= 1 {
        let host = &mut *(ctx as *mut PlayHost);
        let a = std::slice::from_raw_parts(args, nargs as usize);
        let arg = |i: usize| a.get(i).copied().unwrap_or(0);
        let ev = match (op, arg(0)) {
            (332, 2) => Some(BattleEv::Sound("ATTACK.8".to_string())),
            (332, 3) => Some(BattleEv::Sound(format!("DIE{}.8", arg(1)))),
            (332, 4) => Some(BattleEv::Sound(format!("MINE{}.8", arg(1)))),
            (332, 5) => Some(BattleEv::WaitSound),
            (332, 6) => Some(BattleEv::Stop),
            (332, 9) => Some(BattleEv::ClearKey),
            (332, _) => None,
            (333, ms) => Some(BattleEv::Wait(ms.max(0) as u32)),
            _ => Some(BattleEv::Box(arg(0), arg(1) as u8, arg(2) as u8, arg(3) as u8, arg(4))),
        };
        if let Some(ev) = ev {
            if host.log {
                match &ev {
                    BattleEv::Sound(n) => crate::elog!("battle sound {}", n),
                    BattleEv::Box(s, e, g, t, k) => crate::elog!("battle box {} {} {} {} {}", s, e, g, t, k),
                    _ => {}
                }
            }
            host.battle_show.push(ev);
        }
        return 0;
    }
    // Op 335 battle_msg (t, n) (strategic.md Sector battles): t = 0 the mine line on the status line, else the
    // result as a 1500 ms message box; a play script writes the line `battle TEXT`.
    if op == 335 && !args.is_null() && nargs >= 2 {
        let host = &mut *(ctx as *mut PlayHost);
        let t = battle_text(*args, *args.add(1));
        if host.log {
            crate::elog!("battle {}", t);
        }
        if *args == 0 {
            host.status = Some(t);
        } else {
            host.msg_box = Some((t, 1500));
        }
        return 0;
    }
    // Op 197 sees_msg (slot): sees_slot = the soldier's +0x17A and the "sees enemies" line (panel.md).
    if op == 197 && !args.is_null() && nargs >= 1 {
        let host = &mut *(ctx as *mut PlayHost);
        let w = host.world;
        let k = *args as u8 as usize;
        if !w.is_null() && !(*w).soldiers.is_null() && k < 48 {
            let rec = std::slice::from_raw_parts((*w).soldiers.add(k * 512), 512);
            (*w).sees_slot = rec[0x17A];
            host.sees_text = Some(sees_text(rec));
        }
    }
    if op == 130 && !args.is_null() && nargs >= 2 {
        let a = std::slice::from_raw_parts(args, 2);
        (*(ctx as *mut PlayHost)).marker = Some((a[0], a[1]));
    }
    if (195..=200).contains(&op) {
        let a = if args.is_null() || nargs <= 0 { &[][..] } else { std::slice::from_raw_parts(args, nargs as usize) };
        return (*(ctx as *mut PlayHost)).select.op(op, a);
    }
    if op == 213 && !args.is_null() && nargs >= 4 {
        // Op 213 hears_msg (ai.md Hearing a noise): the host keeps the text line (`PlayHost::noise_msg`).
        let a = std::slice::from_raw_parts(args, 4);
        // MsgHearsNoise? 0x72BE0..0x72C3B: sprintf, then StatusMessage? 0x27D24 (a box of 25 s).
        let host = &mut *(ctx as *mut PlayHost);
        let w = host.world;
        let k = a[0] as u8 as usize;
        if !w.is_null() && !(*w).soldiers.is_null() && k < 48 {
            let rec = std::slice::from_raw_parts((*w).soldiers.add(k * 512), 512);
            let t = hears_text(rec, a[1], a[2], a[3]);
            host.noise_msg = Some(t.clone());
            // #109 Insert #15515 part 12 noise_msgs (design c15414): 0 = the 1.13b box; 1 = a short line on the view
            // for 3 s, 2 = no screen text. The event log gets the full line each way (the box logs it as it shows).
            match host.noise_mode {
                0 => host.status_msg(t),
                m => {
                    crate::events::out(&format!("ev msg {}", t));
                    if m == 1 {
                        let l = hears_short(rec, a[2], a[3]);
                        crate::elog!("noise view {}", l);
                        crate::enter::noise_line(Some(l));
                    }
                }
            }
        }
    }
    if op == 217 {
        // Op 217 end_of_day (soldier_update.md Leaving the sector): no end-of-day screen; the title says so.
        // Ops 216 music_stop, 218 resolve_battle, 220 timer_off: nothing (result 0).
        (*(ctx as *mut PlayHost)).end_of_day = true;
    }
    if op == 219 {
        // Op 219 save_tmp (section 8): the tmp file of sector cur_sector from the tiles and the ground items.
        let host = &mut *(ctx as *mut PlayHost);
        let w = host.world;
        if !w.is_null() && !(*w).tiles.is_null() && !(*w).ground_items.is_null() {
            let tiles = std::slice::from_raw_parts((*w).tiles, crate::world::size::TILES);
            let ground = std::slice::from_raw_parts((*w).ground_items, 0x960);
            host.saved_tmp = Some(((*w).cur_sector, crate::host::make_tmp_file(tiles, ground)));
        }
    }
    if op == 194 && !args.is_null() && nargs >= 1 {
        (*(ctx as *mut PlayHost)).banner = Banner::from_kind(*args);
    }
    if op == 178 && !args.is_null() && nargs >= 7 {
        // Op 178 puff (combat.md The explosion effect record): the front-end's effect record in fx_anims.
        let w = (*(ctx as *mut PlayHost)).world;
        if !w.is_null() && !(*w).fx_anims.is_null() {
            let fx = std::slice::from_raw_parts_mut((*w).fx_anims as *mut u8, FX_ANIM_COUNT * FX_REC);
            return puff(fx, std::slice::from_raw_parts(args, 7)) as u32;
        }
    }
    if op == 189 && !args.is_null() && nargs >= 4 {
        // Op 189 aim_dir (shooting.md batch 5): the direction by arc tangent; the out word (soldier +0x10A) is 0.
        let a = std::slice::from_raw_parts(args, 4);
        if !out.is_null() && out_size >= 2 {
            out.write(0);
            out.add(1).write(0);
        }
        return crate::host::aim_dir(a[0], a[1], a[2], a[3]);
    }
    // Op 124 nearest_merc (NearestMerc 0x1AAF0, ActiveFrame step 3: a nervous merc's DAY 4 "alone" quote). Before
    // 2026-11-27 it got the generic 0 here, so the quote never came.
    if op == 124 && !args.is_null() && nargs >= 2 {
        let a = std::slice::from_raw_parts(args, 2);
        let w = (*(ctx as *mut PlayHost)).world;
        if !w.is_null() && !(*w).soldiers.is_null() && (0..8).contains(&a[0]) {
            let sol = std::slice::from_raw_parts((*w).soldiers, 48 * 0x200);
            let d = ja1logic::ai::nearest_merc_now(sol, a[0] as usize, a[1]) as u32;
            (*(ctx as *mut PlayHost)).ev.nearest(a[0], d as i32);
            return d;
        }
    }
    // Debug aid: JA1_ZERO_OPS=1 writes `zero op N` to stderr for each op that gets the generic answer (and a few
    // handled ops that fall through: 194, 197, 203, 213, 217, 219, 326).
    if std::env::var_os("JA1_ZERO_OPS").is_some() {
        crate::elog!("zero op {}", op);
    }
    r
}
