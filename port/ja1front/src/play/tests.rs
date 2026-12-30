#[cfg(test)]
mod tests {
    mod sup {
        pub(super) use super::super::super::{cb::*, host::*, runtime::*, script::*, session::*};
    }
    use crate::host::Ja1World;
    use crate::soldier::REC;
    use crate::world::World;
    use std::ffi::c_void;
    use sup::*;

    /// Insert #15649 part 2 T1 (TEST PASS rows): AP 10, reserve 6, step 4 counts in Keep and Spend; AP 8, reserve 6,
    /// step 4 counts only in Spend; reserve 0 = the same in both; a red AP number (AP < reserve) never counts in Keep.
    #[test]
    fn turn_warn_reserve_keeps_the_red_ap() {
        assert!(can_act(10, 6, 4, 0, true) && can_act(10, 6, 4, 0, false));
        assert!(!can_act(8, 6, 4, 0, true) && can_act(8, 6, 4, 0, false));
        for (ap, step, shot) in [(0, 4, 0), (3, 4, 0), (4, 4, 0), (5, 9, 5), (5, 9, 6), (12, 4, 8)] {
            assert_eq!(can_act(ap, 0, step, shot, true), can_act(ap, 0, step, shot, false), "{ap} {step} {shot}");
        }
        // The shot path: AP 10, reserve 4, no step (99), shot 6 counts in Keep; shot 7 does not.
        assert!(can_act(10, 4, 99, 6, true) && !can_act(10, 4, 99, 7, true));
        for ap in 0..20 {
            for res in ap + 1..25 {
                assert!(!can_act(ap, res, 0, 0, true) || ap - res >= 0, "red AP {ap} < {res} counts");
            }
        }
        // A reserve below 0 keeps nothing (the face never shows it red).
        assert_eq!(can_act(4, -3, 5, 0, true), can_act(4, -3, 5, 0, false));
        assert_eq!((crate::config::index_of(&crate::config::OPTS[crate::config::TURN_WARN_RESERVE], None), crate::config::index_of(&crate::config::OPTS[crate::config::TURN_WARN_RESERVE], Some("1"))), (0, 1));
    }

    /// Insert #14362: `select` = Portrait then Centre; `centre` = Centre only (no select).
    #[test]
    fn middle_face_inputs_follow_the_switch() {
        assert_eq!(middle_face_inputs(2, false, 0), vec![Input::Portrait(2, true), Input::Centre(2)]);
        assert_eq!(middle_face_inputs(2, true, 0), vec![Input::Centre(2)]);
        assert_eq!(middle_face_inputs(2, false, 2), vec![Input::Centre(2)], "the selected merc: centre only");
    }
    /// Ledger row c2aea50:ja1front:18098: Space is refused with an item on the cursor in any state, and in a fight
    /// while the screen is not drawn or the view is held.
    /// Ledger row c2aea50:ja1front:17912: the tile and effect animations of a tick run only with both round locks 0.
    #[test]
    fn the_animation_timers_need_both_locks_off() {
        assert!(sup::timer_gates_open(0, 0));
        assert!(!sup::timer_gates_open(1, 0));
        assert!(!sup::timer_gates_open(0, 1));
    }

    #[test]
    fn space_needs_an_empty_cursor() {
        assert!(sup::space_blocked(false, true, false, true));
        assert!(!sup::space_blocked(false, true, false, false));
        assert!(sup::space_blocked(true, false, false, false));
        assert!(sup::space_blocked(true, true, true, false));
        assert!(!sup::space_blocked(true, true, false, false));
    }

    /// Fan fix F66 (#70 row 90): a pick-up's inventory screen in the enemies' turn (screen_drawn 0) shows the
    /// pointer only with the fix; key I's screen and the screen of a pick-up in the player's turn stay as they were.
    #[test]
    fn fan66_pick_screen_shows_the_pointer() {
        use crate::invscreen::pointer_parts;
        assert_eq!(sup::pick_screen_drawn(0, true, false), 0);
        assert_eq!(sup::pick_screen_drawn(0, true, true), 1);
        assert_eq!(sup::pick_screen_drawn(0, false, true), 0);
        assert_eq!(sup::pick_screen_drawn(1, true, false), 1);
        // ShowMouse? does nothing with screen_drawn 0: no arrow, no held item
        assert_eq!(pointer_parts(false, false), (false, false));
        assert_eq!(pointer_parts(false, true), (false, false));
        assert_eq!(pointer_parts(true, false), (true, false));
        assert_eq!(pointer_parts(true, true), (false, true));
        // Insert #15706 part 3: outside the retail screen window (-1, -1) the arrow shows, the item does not.
        use crate::invscreen::held_on_pointer;
        assert_eq!(pointer_parts(true, held_on_pointer(true, (-1, -1))), (true, false));
        assert_eq!(pointer_parts(true, held_on_pointer(true, (0, 0))), (false, true));
        assert_eq!(pointer_parts(true, held_on_pointer(true, (319, 199))), (false, true));
        assert_eq!(pointer_parts(true, held_on_pointer(false, (100, 100))), (true, false));
    }

    /// Fan fix F65 (#70 row 73): the inventory time runs with round_lock2 set (1.15m cave 0x42780), so the
    /// timer does nothing: no Lock blink, the blink timer stays, round_lock2 is back at 0 after. 1.13b: Lock?(0)
    /// sets the blink byte and the timer counts down from 800; after a box the round lock is free (open ticks).
    #[test]
    fn fan65_inventory_time_stops_the_timer() {
        let (exe, jag, save) = crate::world::tests::files(&[]);
        for (fan, open) in [(false, 0), (false, 10), (true, 0), (true, 10)] {
            let mut w = World::from_files(&exe, &jag, &save).unwrap();
            let mut p = Play::new(1);
            (w.update.round_lock, w.update.round_lock2) = (0, 0);
            (p.pause.blink, p.pause.blink_timer) = (false, 5);
            w.update.busy_timer = 1000;
            p.inv_ticks_with(&mut w, 30, open, fan);
            // the busy timer runs only with the round lock free: the open ticks of 1.13b
            assert_eq!(w.update.busy_timer, if fan { 1000 } else { 1000 - 10 * open as i32 });
            assert_eq!((w.update.round_lock, w.update.round_lock2), (0, 0));
            assert!(!p.pause.lock_owned);
            if fan {
                assert_eq!((p.pause.blink, p.pause.blink_timer), (false, 5));
            } else {
                // the box's Lock? sets the blink timer to 800 again
                assert_eq!((p.pause.blink, p.pause.blink_timer), (true, 800 - 10 * if open > 0 { open } else { 30 } as i32));
            }
        }
    }

    /// Insert #15787: the game pixel (-1, -1) (the pointer over the #107 log window) is no screen edge, also with
    /// the mod off; a real left edge pixel still scrolls the view (1.13b).
    #[test]
    fn log_pointer_is_no_screen_edge() {
        let (exe, jag, save) = crate::world::tests::files(&[]);
        for (px, moves) in [((-1, -1), false), ((0, 100), true)] {
            let mut w = World::from_files(&exe, &jag, &save).unwrap();
            let mut p = Play::new(1);
            (w.view_x, w.view_y) = (320, 280);
            p.mouse_px = crate::uirevamp::GamePx::Frame(px.0, px.1);
            // this save has Alt Scroll on: the step runs with Alt held
            p.shift_alt = (false, true);
            for _ in 0..3 {
                (p.scroll.hover, p.scroll.delay) = (0, 0);   // the 200 ms hover and 70 ms delay are over
                p.scroll_pass(&mut w, &[]);
            }
            assert_eq!(w.view_x != 320, moves, "pixel {:?}: view x {}", px, w.view_x);
            assert_eq!(w.view_y, 280, "pixel {:?}", px);
        }
    }

    /// Ledger row c2aea50:ja1front:17378: Show Paths off hides the shown path marks also while a path preview
    /// is on (force 1; Hide path marks steps 1..3).
    #[test]
    fn show_paths_off_hides_the_preview_marks() {
        let (exe, jag, save) = crate::world::tests::files(&[]);
        let mut w = World::from_files(&exe, &jag, &save).unwrap();
        let mut p = Play::new(1);
        (w.update.marks_shown, w.update.marks_n, w.path_preview) = (1, 0, 1);
        sup::show_paths_off(&mut w, &mut p.host);
        assert_eq!((w.update.marks_shown, w.path_preview), (0, 0));
    }

    /// Ledger rows 0b4d529:ja1front:18428/18430 (TacticalKeyHandler case 0x20, play.rs next_merc): Space gives the
    /// next merc outside a fight with no item on the cursor, and does nothing while an item is on the cursor.
    #[test]
    fn space_picks_the_next_merc_only_with_an_empty_cursor() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe, save) = (root.join("rom/JA1.gog"), root.join("build/game113b/JA.EXE"), root.join("build/DAY_day3.SAV"));
        if !iso.exists() || !exe.exists() || !save.exists() {
            return;
        }
        let e = crate::enter::enter(iso.to_str().unwrap(), exe.to_str().unwrap(), save.to_str().unwrap(), 1).unwrap();
        let base = e.world;
        // (selected, view_x, view_y, marks_shown) after Space; the view starts far from the mercs, marks shown
        let run = |combat: u8, drawn: u8, item: u8| {
            let mut w = base.clone();
            let mut p = Play::new(1);
            (w.combat, w.update.screen_drawn, w.update.view_hold, w.held[0]) = (combat, drawn, 0, item);
            (w.view_x, w.view_y, w.update.marks_shown) = (0, 0, 1);
            let before = (w.selected, w.view_x, w.view_y, w.update.marks_shown);
            Session::new(&mut w, &mut p.host).next_merc();
            (before, (w.selected, w.view_x, w.view_y, w.update.marks_shown))
        };
        let (before, after) = run(0, 1, 0);
        assert_ne!(before.0, after.0, "no item: Space picks another merc");
        let (before, after) = run(0, 0, 0);
        assert_ne!(before, after, "out of a fight Space runs (the marks go, the view goes to the merc)");
        let (before, after) = run(1, 0, 0);
        assert_eq!(before, after, "in a fight before the screen is drawn Space does nothing");
        let (before, after) = run(0, 1, 7);
        assert_eq!(before, after, "an item on the cursor blocks Space");
    }

    /// Ledger rows c2aea50:ja1front:18190/18193/5416/5447, 0b4d529:ja1front:18502/18504/18517/18518 (cursor.md
    /// "Debug keys (level 4)"; TacticalKeyHandler 0x13490 cases 0xF, 0x10, 0x14, 0x46): a player enters level 4 with
    /// Ctrl+B, Ctrl+A, Ctrl+L, Ctrl+D; then F, Ctrl+P (+ page 4 "# enemies"), Ctrl+O and Ctrl+T act as the original.
    #[test]
    fn the_debug_keys_after_the_four_level_keys() {
        use crate::debugkeys as d;
        let _g = d::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe, save) = (root.join("rom/JA1.gog"), root.join("build/game113b/JA.EXE"), root.join("build/DAY_day3.SAV"));
        if !iso.exists() || !exe.exists() || !save.exists() {
            return;
        }
        let e = crate::enter::enter(iso.to_str().unwrap(), exe.to_str().unwrap(), save.to_str().unwrap(), 1).unwrap();
        let base = e.world;
        // A free tile with an object byte.
        let t = (0..3136).find(|&t| base.tiles[t * 8 + 1] != 0 && base.tiles[t * 8 + 5] & 0x7F == 0x40).unwrap() as i32;
        let level4 = |s: &mut Session| {
            d::set_level(0);
            assert!(s.debug_key(0x47, Some(t)).is_empty(), "G does nothing at level 0");
            assert!(s.debug_key(d::CTRL_A, None).is_empty());
            assert_eq!(d::level(), 0, "Ctrl+A out of order: level 0");
            for (k, l) in [(d::CTRL_B, 1), (d::CTRL_A, 2), (d::CTRL_L, 3), (d::CTRL_D, 4)] {
                assert!(s.debug_key(k, None).is_empty(), "nothing shows when the level changes");
                assert_eq!(d::level(), l);
            }
        };
        // F: "struc is N", N = T's object byte; Ctrl+P: "CHARACTER SELECTED = n", then the pages of n.
        let mut w = base.clone();
        let cur = w.cur_sector as usize;
        (w.sector_state[cur * 9 + 1], w.sector_state[cur + 10]) = (3, 9);
        let mut p = Play::new(1);
        let sel = w.selected as usize;
        {
            let mut s = Session::new(&mut w, &mut p.host);
            level4(&mut s);
            assert_eq!(s.debug_key(0x46, Some(t)), vec![format!("struc is {}", base.tiles[t as usize * 8 + 1])]);
            assert_eq!(s.debug_key(d::CTRL_P, None), vec![format!("CHARACTER SELECTED = {sel}")]);
        }
        assert_eq!(p.host.debug_pages, Some(sel), "Ctrl+P opens the pages of the selected soldier");
        let pg = crate::debugpage::pages_of(&w, sel);
        assert_eq!(pg[3].rows[5], ("# enemies", 3), "page 4 row 5 = the current sector's enemies byte");
        // Ctrl+O on soldiers of slot 15 (8 SEEN entries) and 16 (SEEN: alone, cursor.md "Opponent lists").
        for (slot, seen) in [(15usize, 8usize), (16, 0)] {
            let mut w = base.clone();
            w.soldiers[20 * 512 + 0x17A] = slot as u8;
            w.tiles[t as usize * 8 + 5] = 20;
            let mut p = Play::new(1);
            let mut s = Session::new(&mut w, &mut p.host);
            level4(&mut s);
            let m = s.debug_key(d::CTRL_O, Some(t));
            assert_eq!(m.len(), 4, "{m:?}");
            assert_eq!(m[3].split(' ').filter(|x| !x.is_empty()).count(), 1 + seen, "slot {slot}: {m:?}");
        }
        // Ctrl+T with the turn flag on: the "first merc" byte takes `selected` only below 8; a selected value past
        // the soldier table does nothing (the original reads a soldier pointer past its 48 entries: no defined result).
        for (sel, kept) in [(7u8, 7u8), (8, 0x55), (48, 0x55)] {
            let mut w = base.clone();
            let mut p = Play::new(1);
            w.selected = sel;
            (w.update.turn_moves, w.update.kept_merc) = (1, 0x55);
            let before = (w.soldiers.clone(), w.knowledge.clone());
            let mut s = Session::new(&mut w, &mut p.host);
            level4(&mut s);
            s.debug_key(d::CTRL_T, Some(t));
            if sel < 48 {
                assert_eq!(s.cw.kept_merc, kept, "selected {sel}");
            } else {
                assert_eq!((s.cw.kept_merc, s.cw.turn_moves), (0x55, 1), "selected 48: no next turn");
                drop(s);
                assert!(before == (w.soldiers.clone(), w.knowledge.clone()), "selected 48: no soldier changes");
            }
        }
        d::set_level(0);
    }

    /// Ledger row 0b4d529:ja1front:18776 (panel.md "The switch view"): a press on switch i of slot k flips byte
    /// 0x16A + i of merc k's record, not of record 0.
    #[test]
    fn a_switch_press_flips_the_switch_of_its_own_merc() {
        let (exe, jag, save) = crate::world::tests::files(&[]);
        let mut w = World::from_files(&exe, &jag, &save).unwrap();
        let mut p = Play::new(1);
        let (k, i) = (3usize, 1usize);
        let (mine, first) = (w.soldiers[k * REC + 0x16A + i], w.soldiers[0x16A + i]);
        p.switch_press(&mut w, k as u8, i);
        assert_eq!(w.soldiers[k * REC + 0x16A + i], mine ^ 1);
        assert_eq!(w.soldiers[0x16A + i], first);
    }

    /// Ledger row c2aea50:ja1front:18306: a view mode change (key 0 from mode 3) hides the path marks.
    #[test]
    fn a_view_mode_change_hides_the_marks() {
        let (exe, jag, save) = crate::world::tests::files(&[]);
        let mut w = World::from_files(&exe, &jag, &save).unwrap();
        let mut p = Play::new(1);
        w.opt_onscreen = 3;
        (w.update.marks_shown, w.update.marks_n, w.path_preview) = (1, 0, 0);
        p.view_key(&mut w, 0);
        assert_eq!(w.opt_onscreen, 0);
        assert_eq!(w.update.marks_shown, 0);
    }

    /// Ledger rows d057aca:ja1front:17970/18164/18171/18174/18192/18278: the small key and press rules of the
    /// tactical screen (Fast Fire switch, Ctrl+F, the strip press shape, Enter, the Ctrl+T turn).
    #[test]
    fn the_tactical_key_rules() {
        let (exe, jag, save) = crate::world::tests::files(&[]);
        let mut w = World::from_files(&exe, &jag, &save).unwrap();
        crate::ctlpanel::set(&mut w, 13, 1);
        assert!(sup::fast_fire_on(&w));
        crate::ctlpanel::set(&mut w, 13, 0);
        assert!(!sup::fast_fire_on(&w));
        assert!(!sup::ctrl_f_runs(0) && !sup::ctrl_f_runs(7) && sup::ctrl_f_runs(8) && sup::ctrl_f_runs(0xFF));
        assert!(sup::enter_runs(2, 1, 1));
        assert!(!sup::enter_runs(8, 1, 1) && !sup::enter_runs(2, 0, 1) && !sup::enter_runs(2, 1, 0));
        assert!(sup::strip_press_shapes(false, 1, 15));
        assert!(!sup::strip_press_shapes(true, 1, 15) && !sup::strip_press_shapes(false, 0, 15));
        assert!(!sup::strip_press_shapes(false, 1, 14) && !sup::strip_press_shapes(false, 1, -20));
        assert!(sup::ctrl_t_next_turn(1) && !sup::ctrl_t_next_turn(0));
    }

    /// Ledger rows d057aca:ja1front:17987 (overview press of a selected merc reads its own record, no panic) and
    /// 18513 (the switch release runs Reserve AP for switches 0 and 1 only).
    #[test]
    fn the_overview_press_and_the_switch_release() {
        let (exe, jag, save) = crate::world::tests::files(&[]);
        let mut w = World::from_files(&exe, &jag, &save).unwrap();
        let r = crate::soldier::REC;
        w.tiles[8 * 100 + 5] = 0x40;
        w.tiles[8 * 101 + 5] = 3;
        for k in [0u8, 1, 7, 48, 0xFF] {
            w.selected = k;
            let mut p = Play::new(1);
            let mut s = Session::new(&mut w, &mut p.host);
            assert!(s.overview_press_walks(100));
            assert!(!s.overview_press_walks(101));
        }
        let mut p = Play::new(1);
        (w.soldiers[3 * r], w.soldiers[3 * r + 0xEF]) = (0, 9);
        p.switch_release(&mut w, 3, 2);
        assert_eq!(w.soldiers[3 * r + 0xEF], 9);
        p.switch_release(&mut w, 3, 1);
        assert_eq!(w.soldiers[3 * r + 0xEF], 0);
    }

    /// Ledger row d057aca:ja1front:18419 (panel.md "The overview click"): the path marks go only when the click
    /// changes the view mode.
    #[test]
    fn an_overview_click_hides_the_marks_only_on_a_mode_change() {
        let (exe, jag, save) = crate::world::tests::files(&[]);
        let mut w = World::from_files(&exe, &jag, &save).unwrap();
        let mut p = Play::new(1);
        (w.opt_onscreen, w.view_old_mode, w.update.marks_shown, w.path_preview) = (1, 1, 1, 0);
        p.overview_jump(&mut w, 500);
        assert_eq!(w.update.marks_shown, 1, "marks hidden with no mode change");
        (w.opt_onscreen, w.view_old_mode) = (3, 1);
        p.overview_jump(&mut w, 500);
        assert_eq!((w.opt_onscreen, w.update.marks_shown), (1, 0));
    }

    /// Ledger row d057aca:ja1front:18589 (SlotMouse 0x1196C): a press on face k reads merc k's record: a merc that is
    /// not on the map takes no press, also when merc 0 would.
    #[test]
    fn a_face_press_reads_the_record_of_its_slot() {
        let (exe, jag, save) = crate::world::tests::files(&[]);
        let mut w = World::from_files(&exe, &jag, &save).unwrap();
        let r = crate::soldier::REC;
        w.update.screen_drawn = 1;
        for k in 0..8 {
            let x = &mut w.soldiers[k * r..(k + 1) * r];
            (x[0x182], x[0x194], x[0x138], x[0x17E], x[0x183]) = (1, 0, (k != 1) as u8, 0, 50);
        }
        let mut p = Play::new(1);
        p.pass(&mut w, &[sup::Input::Portrait(1, false)], 0);
        assert!(!p.face_press, "a press on the face of a merc off the map");
    }

    /// Ledger row c2aea50:ja1front:18090: Reserve AP (ReserveAp, sector_start.md) of a merc with nothing in hand
    /// sets its reserve byte +0xEF to 0.
    #[test]
    fn reserve_ap_writes_the_reserve() {
        let (exe, jag, save) = crate::world::tests::files(&[]);
        let mut w = World::from_files(&exe, &jag, &save).unwrap();
        let mut p = Play::new(1);
        let r = crate::soldier::REC;
        (w.soldiers[3 * r], w.soldiers[3 * r + 0xEF]) = (0, 9);
        Session::new(&mut w, &mut p.host).reserve_ap(3);
        assert_eq!(w.soldiers[3 * r + 0xEF], 0);
    }
    /// TacticalKeyHandler 0x13DE4: the key flags (Alt, Ctrl, Shift at 0x1409B) run after the key part and before
    /// the mouse part (0x141EC on). The inputs of the mouse part are the tile clicks and holds, the button poll,
    /// the portraits and faces and the strip press; a key input is not one of them, so the flags of its pass wait.
    #[test]
    fn the_key_flags_run_before_a_mouse_input_only() {
        use sup::Input::*;
        let (tile, shift, alt) = (5, false, false);
        for i in [Click { tile, shift, alt }, RClick { tile, shift, alt }, Drag { tile, dir: 1, shift, alt },
                  AllMove { tile, shift, alt }, RHold { tile, shift, alt, y: 9 }, Poll { left: true, right: false, y: 9 },
                  Portrait(1, false), Face(1), Strip { x: 40, y: 190, right: false, ctrl: false }] {
            assert!(i.is_mouse(), "{i:?}");
        }
        for i in [Escape, NextMerc, Swap, Arrow(1), EndTurn, Merc(1, false), View(1), Pause, Other] {
            assert!(!i.is_mouse(), "{i:?}");
        }
    }

    /// TacticalKeyHandler 0x140F8..0x1411B: a Ctrl press keeps the mode in 0x284F22, sets mode 3 and runs
    /// MoveCursorState? 0x1C464 of the selected merc. That calls HidePathMarks? 0x1D8B8 (0x1D8BC..0x1D8CF: AP
    /// number 0x229DEC = 0, cursor tile 0x229D2C = 0xC41) before mode 3 gives the hand 0x94.
    #[test]
    fn a_ctrl_press_runs_the_move_cursor_state_of_the_selected_merc() {
        let (exe, jag, save) = crate::world::tests::files(&[]);
        let mut w = World::from_files(&exe, &jag, &save).unwrap();
        w.selected = 0;
        let mut host = PlayHost::new(1);
        let mut s = Session::new(&mut w, &mut host);
        let mut c = crate::cursor::CursorState { mode: 1, value: 0xA1, ap: 5, tile: 0x100, ..Default::default() };
        let mut l = crate::cursor::KeyLatches::default();
        sup::Play::key_flags_step(&mut s, &mut c, &mut l, 0x104);
        assert_eq!((c.mode, c.value, c.ap, c.tile, l.ctrl, l.saved_mode), (3, 0x94, 0, 0xC41, true, 1));
    }

    /// Ledger rows c2aea50:ja1front:18063/18064 (Insert #12730): CursorItemBack? 0x53660 (cursorback_diff checks the
    /// raw routine against the original) through the session the window's keys and the guard screen use: the item on
    /// the cursor goes into strip box entry 0 of the selected merc, the cursor empties, the answer is yes; with an
    /// empty cursor nothing moves and the answer is no.
    #[test]
    fn the_session_puts_the_cursor_item_back() {
        let (exe, jag, save) = crate::world::tests::files(&[]);
        let mut w = World::from_files(&exe, &jag, &save).unwrap();
        w.selected = 0;
        w.update.screen_drawn = 1;
        w.inv.cursor_drop = 1;
        w.inv.strip_box = 0;
        w.soldiers[..12].fill(0);
        let item = [0x21, 0, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        w.held[..12].copy_from_slice(&item);
        let mut host = PlayHost::new(1);
        assert!(Session::new(&mut w, &mut host).cursor_back());
        assert_eq!((&w.soldiers[..12], &w.held[..12], w.inv.cursor_drop), (&item[..], &[0u8; 12][..], 0));
        // An empty cursor: no.
        w.inv.cursor_drop = 1;
        assert!(!Session::new(&mut w, &mut host).cursor_back());
        assert_eq!(&w.soldiers[..12], &item[..]);
    }

    /// Ledger row d057aca:ja1front:7146: SlotMouse 0x118EA asks OnScreen 0x1FC34 of the selected merc before "cont"
    /// shows; with the "on screen" option a merc out of the view answers no, and no merc (slot 8 and up) answers no.
    #[test]
    fn a_merc_out_of_the_view_is_not_on_screen() {
        let (exe, jag, save) = crate::world::tests::files(&[]);
        let mut w = World::from_files(&exe, &jag, &save).unwrap();
        w.selected = 0;
        w.opt_onscreen = 1;
        w.view_x = 30000;
        w.view_y = 30000;
        let mut host = PlayHost::new(1);
        {
            let mut s = Session::new(&mut w, &mut host);
            assert!(!s.slot_on_screen(0));
            assert!(!s.slot_on_screen(8));
        }
        // With the option off every merc counts as on screen (the library reads the world when the session opens).
        w.opt_onscreen = 0;
        let mut s = Session::new(&mut w, &mut host);
        assert!(s.slot_on_screen(0));
        assert!(!s.slot_on_screen(0xFF));
    }

    /// cursor.md "Clicks", right step 3.4: the posture change wrote its text before the hold is asked again, so
    /// that text stays when the hold answer has none; the wait and the other parts are the hold answer's.
    #[test]
    fn a_posture_confirm_keeps_its_text_over_the_hold_answer() {
        use crate::cursor::ClickOut;
        let o2 = ClickOut { look: true, popup: Some(7), ..Default::default() };
        let o = sup::Play::posture_out(Some("first".into()), o2.clone());
        assert_eq!(o, ClickOut { status: Some("first".into()), ..o2.clone() });
        assert_eq!(sup::Play::posture_out(None, o2.clone()), o2);
        let o3 = ClickOut { status: Some("second".into()), ..Default::default() };
        assert_eq!(sup::Play::posture_out(None, o3.clone()).status.as_deref(), Some("second"));
        assert_eq!(sup::Play::posture_out(Some("first".into()), o3).status.as_deref(), Some("first"));
    }

    /// strategic.md "The replay pictures": a picture with a picture right behind it is not shown; a sound takes no
    /// time; the last picture is shown.
    #[test]
    fn replay_shows_the_picture_before_a_wait() {
        use ReplayEv::*;
        let f = |b: u8| Frame(vec![b]);
        let ev = vec![f(0), Wait(90), f(1), Sound("EXPLODE", 104), f(2), Wait(400), f(3), f(4), Fx(1, 50), f(5)];
        assert_eq!(replay_shown(&ev), [true, false, false, false, true, false, false, false, false, true]);
    }

    /// EndTurn? 0x121D8: MouseSetPos? 0x6820B also writes the game's place, so a slide in the enemies' turn saves (80, 8) (live, fight59).
    #[test]
    fn turn_mouse_sets_the_game_place() {
        let mut host = PlayHost::new(1);
        host.mouse_now = (200, 100);
        crate::pointer::mouse_poll((200, 100));
        let ctx = &mut host as *mut PlayHost as *mut c_void;
        let args = [80, 8];
        unsafe {
            cb_call(ctx, 146, args.as_ptr(), 2, std::ptr::null_mut(), 0);
            cb_call(ctx, 147, std::ptr::null(), 0, std::ptr::null_mut(), 0);
        }
        assert_eq!(crate::pointer::game_place(), (80, 8));
        assert_eq!(crate::pointer::mouse_saved(), (80, 8));
    }


    /// SelectMerc 0x1148C (the end of its code at 0x116E2): the "cont" of the strip goes only when the choice took
    /// the open order (+0x16D) of a merc: it was set before and is 0 after.
    #[test]
    fn the_cont_goes_only_with_a_taken_order() {
        let mut soldiers = vec![0u8; 48 * crate::soldier::REC];
        soldiers[3 * crate::soldier::REC + 0x16D] = 5;
        soldiers[7 * crate::soldier::REC + 0x16D] = 1;
        soldiers[3 + 0x16D] = 9; // not an order byte
        assert_eq!(open_orders(&soldiers), [0, 0, 0, 5, 0, 0, 0, 1]);
        assert!(order_taken(&[0, 0, 0, 5, 0, 0, 0, 1], &[0, 0, 0, 0, 0, 0, 0, 1]));
        assert!(!order_taken(&[0, 0, 0, 5, 0, 0, 0, 1], &[0, 0, 0, 5, 0, 0, 0, 1]), "no order went");
        assert!(!order_taken(&[0; 8], &[0; 8]), "no order was open");
        assert!(!order_taken(&[0, 2, 0, 0, 0, 0, 0, 0], &[3, 2, 0, 0, 0, 0, 0, 0]), "a new order is no taken order");
    }

    /// The story find of the tactical loop (finder slot 0x92DE3): no scene for the "no finder" slot 0x40, nor while
    /// the finder's own health is below 15.
    #[test]
    fn the_story_scene_waits_for_a_finder_with_15_health() {
        let mut soldiers = vec![0u8; 48 * 512];
        soldiers[0x183] = 50; // slot 0 is fit; it is not the finder
        soldiers[512 + 0x183 + 3] = 50; // (slot 1's neighbour bytes)
        for (hp, fit) in [(14u8, false), (15, true), (100, true), (0, false), (0xF0, false)] {
            soldiers[3 * 512 + 0x183] = hp;
            assert_eq!(finder_fit(&soldiers, 3), fit, "health {}", hp as i8);
        }
        assert!(!finder_fit(&soldiers, 1) && finder_fit(&soldiers, 0));
        assert!(!finder_fit(&soldiers, 0x40));
    }

    /// panel.md "The small panel in the full view": Show (after an op 196, in mode 3): window 20 x 13, small panel =
    /// the op's time, strip flag = 1. Countdown: 10 per timer tick while no portrait is lit; at 0 panel ends = 1.
    #[test]
    fn the_small_panel_shows_and_counts_down() {
        let (exe, jag, save) = crate::world::tests::files(&[]);
        let mut w = World::from_files(&exe, &jag, &save).unwrap();
        let mut p = Play::new(1);
        (w.opt_onscreen, w.small_panel, w.strip_flag, w.view_h, w.panel_ends) = (3, 0, 0, 14 * 14, 0);
        w.update.round_lock2 = 0;
        p.host.select.panel = Some((0, 0));
        p.host.select.panel_timer = 3000;
        p.host.select.mouse_y = p.mouse_px.frame_or_out().1;
        p.hover.lit = 0x40;
        p.small_panel(&mut w, 0, false);
        assert_eq!((w.small_panel, w.strip_flag, w.view_h), (3000, 1, 14 * 13));
        assert!(p.host.select.panel.is_none());
        p.small_panel(&mut w, 299, false);
        assert_eq!((w.small_panel, w.panel_ends), (10, 0));
        p.small_panel(&mut w, 1, false);
        assert_eq!((w.small_panel, w.panel_ends), (0, 1));
    }

    /// Quick save block 78 (QuickRestore 0x2C898 reads the 10 tile animations of 0x229E24 back): an entry keeps the
    /// pointer to its frame table as the file holds it, 0x95659 (the ripple) or 0x9562E (the fire) + DOS/4GW's load
    /// base 0x1F1000. A ripple that was saved goes on after the restore and is saved again as it was.
    #[test]
    fn a_saved_ripple_goes_on_after_a_quick_restore() {
        let mut b = [0u8; 110];
        for (k, ptr) in [(1usize, 0x286659u32), (2, 0x28662E)] {
            let e = &mut b[11 * k..11 * k + 11];
            e[0] = 7;
            e[1..5].copy_from_slice(&40i32.to_le_bytes());
            e[5..7].copy_from_slice(&(900i16 + k as i16).to_le_bytes());
            e[7..11].copy_from_slice(&ptr.to_le_bytes());
        }
        let mut a = AnimTimers::default();
        a.from_block(&b);
        assert_eq!((a.frames[1], a.frames[2], a.frames[3]), (RIPPLE_FRAMES, FIRE_FRAMES, 0));
        assert_eq!((a.tiles[1].count, a.tiles[1].timer, a.tiles[1].tile), (7, 40, 901));
        assert_eq!(a.to_block(), b);
    }


    /// TacticalKeyHandler 0x134A0: MousePoll? runs only with screen_drawn 0x92DCC set, so the game's mouse place
    /// 0x229D00 keeps its old value in a pass with that byte 0 (live, #31 comment 11879).
    #[test]
    fn pass_polls_the_mouse_only_with_the_screen_drawn() {
        let (exe, jag, save) = crate::world::tests::files(&[]);
        let mut w = World::from_files(&exe, &jag, &save).unwrap();
        let mut p = Play::new(1);
        p.left = true; // the pass body returns at once: only the poll gate runs
        crate::pointer::mouse_poll((10, 20));
        p.mouse_px = (200, 100).into();
        w.update.screen_drawn = 0;
        p.pass(&mut w, &[], 1);
        assert_eq!(crate::pointer::game_place(), (10, 20));
        w.update.screen_drawn = 1;
        p.pass(&mut w, &[], 1);
        assert_eq!(crate::pointer::game_place(), (200, 100));
    }

    /// ShowMercMessage? 0x299B8 inside a pass: the library's timer runs in the wait, so the rest of the pass reads
    /// the timer's values. Under the balloon's Lock only the show timer (and the ambient timers) run.
    #[test]
    fn balloon_wait_runs_the_timer_inside_the_pass() {
        let (exe, jag, save) = crate::world::tests::files(&[]);
        let mut w = World::from_files(&exe, &jag, &save).unwrap();
        w.update.show_timer = 300;
        w.update.shown_slot = 2;
        w.update.busy_timer = 300;
        w.update.tick_step = 10;
        (w.update.round_lock, w.update.round_lock2) = (0, 0);
        w.busy = 1;
        let mut host = PlayHost::new(1);
        let mut s = Session::new(&mut w, &mut host);
        s.bind();
        let (cw, hp) = (&mut s.cw as *mut Ja1World, s.h.ctx as *mut PlayHost);
        unsafe {
            // Locked: the show timer ends, the busy timer stands.
            (*hp).timer_in_pass(29, true);
            assert_eq!(((*cw).show_timer, (*cw).shown_slot, (*cw).busy_timer, (*cw).round_lock), (10, 2, 300, 0));
            (*hp).timer_in_pass(1, true);
            assert_eq!(((*cw).show_timer, (*cw).shown_slot, (*cw).busy_timer), (0, 0x40, 300));
            // The release wait before the Lock: the whole timer runs.
            (*hp).timer_in_pass(30, false);
            assert_eq!(((*cw).busy_timer, (*cw).busy), (0, 0));
        }
    }

    #[test]
    fn balloon_wait_runs_the_animation_timers_inside_the_pass() {
        // TacticalTimer? 0x5EEA4 steps 1-2: the tile and effect animation timers run in a balloon's release wait
        // inside the pass (ShowMercMessage? 0x299B8), under the gates; the Lock stops them.
        let (exe, jag, save) = crate::world::tests::files(&[]);
        let mut w = World::from_files(&exe, &jag, &save).unwrap();
        (w.update.round_lock, w.update.round_lock2) = (0, 0);
        let mut host = PlayHost::new(1);
        let tile = 1000;
        assert!(host.anims.start(tile, 0, &mut w.tiles).is_some());
        w.fx_anims[0] = 5;
        host.anims.fx_timers[0] = 3;
        let mut s = Session::new(&mut w, &mut host);
        s.bind();
        let (cw, hp) = (&mut s.cw as *mut Ja1World, s.h.ctx as *mut PlayHost);
        unsafe {
            let tiles = |cw: *mut Ja1World| std::slice::from_raw_parts_mut((*cw).tiles, 3136 * 8).to_vec();
            let fx = |cw: *mut Ja1World| std::slice::from_raw_parts((*cw).fx_anims, crate::world::FX_ANIMS).to_vec();
            let (mut t0, mut f0, mut a0) = (tiles(cw), fx(cw), (*hp).anims.clone());
            // Locked: no animation step.
            (*hp).timer_in_pass(7, true);
            assert_eq!((tiles(cw), fx(cw), format!("{:?}", (*hp).anims)), (t0.clone(), f0.clone(), format!("{:?}", a0)));
            // The release wait: 7 steps, as 7 steps of AnimTimers::step on the same bytes.
            (*hp).timer_in_pass(7, false);
            for _ in 0..7 {
                a0.step(&mut t0, &mut f0);
            }
            assert_eq!((tiles(cw), fx(cw), format!("{:?}", (*hp).anims)), (t0.clone(), f0.clone(), format!("{:?}", a0)));
            assert_ne!(format!("{:?}", (*hp).anims.fx_timers), format!("{:?}", [3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]));
            // The ripple ends in a long wait: byte 3 of its tile (1000, beyond the first 392 bytes) goes back to 0.
            assert_ne!(t0[tile as usize * 8 + 3], 0);
            (*hp).timer_in_pass(2000, false);
            for _ in 0..2000 {
                a0.step(&mut t0, &mut f0);
            }
            assert_eq!(t0[tile as usize * 8 + 3], 0, "the ripple did not end in 20 s");
            assert_eq!(tiles(cw), t0, "the wait in the pass did not end the ripple of tile 1000");
        }
    }

    #[test]
    fn merc_quote_records() {
        // world_load.md "The last quote": the merc quotes (speaker profile, category, row, quote; member).
        let prof = |k: i32| [16u8, 32, 23][k as usize];
        let run = |op: i32, a: &[i32]| {
            let (mut q, mut m) = ([0xAA; 6], 0xEE);
            merc_quote(&mut q, &mut m, prof, op, a);
            (q, m)
        };
        assert_eq!(run(291, &[0, 32]), ([16, 2, 240, 0, 6, 0], 32));
        assert_eq!(run(289, &[2, 9, 32, 1]), ([23, 2, 89, 1, 9, 0], 32));
        assert_eq!(run(295, &[1, 23]), ([0xAA; 6], 23));
        assert_eq!(run(296, &[1, 3, 23]), ([32, 2, 224, 1, 3, 0], 0xEE));
        assert_eq!(run(298, &[1, 2]).0, [32, 2, 224, 1, 13, 0]);
        assert_eq!(run(298, &[1, 0]).0, [32, 2, 224, 1, 14, 0]);
        assert_eq!(run(328, &[0, 0, 0, 25]).0, [25, 0, 94, 1, 9, 0]);
        assert_eq!(run(252, &[25]).0, [25, 1, 57, 3, 6, 0]);
        assert_eq!(run(267, &[0, 0, 12]).0, [12, 2, 180, 0, 12, 0]);
        assert_eq!(run(276, &[12]).0, [12, 2, 180, 0, 0, 0]);
    }

    #[test]
    fn stash_ops() {
        let mut r = Vec::new();
        stash_put(&mut r, 5, 1, 50);
        stash_put(&mut r, 3, 1, 90);
        stash_put(&mut r, 5, 1, 80);
        assert_eq!(r, vec![[3, 1, 90], [5, 1, 80], [5, 1, 50]]);
        assert_eq!(stash_take(&mut r, 3, false), 1);
        assert_eq!(stash_take(&mut r, 9, true), 0);
        stash_take(&mut r, 5, true);
        assert_eq!(r, vec![[3, 1, 90], [5, 1, 50]]);
        // The last record with take = 0 is missed (as the original).
        assert_eq!(stash_take(&mut r, 5, false), 0);
        assert_eq!(stash_take(&mut r, 5, true), 1);
        assert!(r.len() == 1);
    }

    #[test]
    fn abort_lines_parse() {
        // poke: a byte of a soldier record (0..47), or of the current sector's 9 state bytes (48)
        assert_eq!(parse_script("poke 47 511 3\npoke 48 8 1\n").unwrap(), vec![Cmd::Poke(47, 511, 3), Cmd::Poke(48, 8, 1)]);
        assert!(["poke 48 9 1", "poke 49 0 1", "poke 47 512 1", "poke -1 0 1"].iter().all(|t| parse_script(t).is_err()));
        assert!(matches!(parse_script("hit 60 600 1\n").as_deref(), Ok([Cmd::Hit(60, 600, 1)])));
        assert_eq!(parse_script("abort 1\nabort 0\n").unwrap(), vec![Cmd::Abort(true), Cmd::Abort(false)]);
        assert_eq!(parse_script("trav N\ntrav w\n").unwrap(), vec![Cmd::Trav(10), Cmd::Trav(13)]);
        assert!(parse_script("trav X\n").is_err());
        assert!(parse_script("abort 2").is_err());
        assert!(parse_script("abort").is_err());
    }

    fn tiles() -> Vec<u8> {
        vec![0x55; 3136 * 8]
    }

    #[test]
    fn fire_starts_on_a_bare_tile_and_shows_its_frames() {
        // combat.md "Drawing the effect records": kind 3, count 5, tile byte 3 = 0 and byte 0 below 0x6C.
        let mut fx = vec![0u8; FX_REC * FX_ANIM_COUNT];
        let mut tiles = vec![0u8; 3136 * 8];
        fx[FX_REC * 2] = 5;
        fx[FX_REC * 2 + 0xB] = 3;
        fx[FX_REC * 2 + 9..FX_REC * 2 + 11].copy_from_slice(&700i16.to_le_bytes());
        assert_eq!(fire_tile(&fx, 2, &tiles), Some(700));
        tiles[700 * 8] = 0x6C;
        assert_eq!(fire_tile(&fx, 2, &tiles), None);
        tiles[700 * 8] = 0x10;
        fx[FX_REC * 2 + 0xB] = 2;
        assert_eq!(fire_tile(&fx, 2, &tiles), None);
        fx[FX_REC * 2 + 0xB] = 3;
        let mut a = AnimTimers::default();
        assert_eq!(a.start_table(700, FIRE_FRAMES, FIRE_TABLE_COUNT, &mut tiles), Some(1));
        assert_eq!(tiles[700 * 8 + 3], 1);
        assert_eq!(fire_tile(&fx, 2, &tiles), None);
        // tactical_map.md "Animated tiles": frame = table[count]; count 0x2A -> 0x80, count 1 -> 0x89.
        assert_eq!(a.sprite_frames()[1], Some(0x80));
        a.tiles[1].count = 1;
        assert_eq!(a.sprite_frames()[1], Some(0x89));
        a.tiles[1].count = 0;
        assert_eq!(a.sprite_frames()[1], None);
        // The ripple keeps its own table.
        assert_eq!(a.start(900, 0, &mut tiles), Some(1));
        assert_eq!(a.sprite_frames()[1], Some(0xD0));
    }

    #[test]
    fn tile_anim_counts_down_and_restarts_at_140() {
        let mut a = AnimTimers::default();
        a.tiles[0] = TileAnim { count: 2, timer: 20, tile: 100 };
        let (mut t, mut fx) = (tiles(), vec![0u8; 16 * 0x12]);
        a.step(&mut t, &mut fx);
        assert_eq!(a.tiles[0], TileAnim { count: 2, timer: 10, tile: 100 });
        a.step(&mut t, &mut fx);
        // Timer 0 (<= 0): count 1, still > 0: timer restarts at 140.
        assert_eq!(a.tiles[0], TileAnim { count: 1, timer: 140, tile: 100 });
        assert_eq!(t[100 * 8 + 3], 0x55);
        for _ in 0..13 {
            a.step(&mut t, &mut fx);
        }
        assert_eq!(a.tiles[0], TileAnim { count: 1, timer: 10, tile: 100 });
        assert_eq!(t[100 * 8 + 3], 0x55);
        a.step(&mut t, &mut fx);
        // The count runs out: tile byte 3 = 0, no tile.
        assert_eq!(a.tiles[0].count, 0);
        assert_eq!(a.tiles[0].tile, NO_TILE);
        assert_eq!(t[100 * 8 + 3], 0);
        assert_eq!(t[100 * 8 + 2], 0x55);
        assert_eq!(t[100 * 8 + 4], 0x55);
        // Count 0: nothing more happens.
        a.step(&mut t, &mut fx);
        assert_eq!(a.tiles[0].timer, 0);
    }

    #[test]
    fn tile_anim_tile_is_signed_16_bit() {
        let (mut t, mut fx) = (tiles(), vec![0u8; 16 * 0x12]);
        let mut a = AnimTimers::default();
        // 0xC41 and above (as s16): byte 3 stays, the tile stays.
        a.tiles[1] = TileAnim { count: 1, timer: 10, tile: 0xC41 };
        a.tiles[2] = TileAnim { count: 1, timer: 10, tile: 3135 };
        // 0xC40 (3136) is below 0xC41 but off the map: nothing is written, the animation has no tile.
        a.tiles[5] = TileAnim { count: 1, timer: 10, tile: 0xC40 };
        // 0x8000 as s16 is negative (below 0xC41): off the map, nothing is written, but the animation has no tile.
        a.tiles[3] = TileAnim { count: 1, timer: 10, tile: 0x8000u16 as i16 };
        // A negative count does not run.
        a.tiles[4] = TileAnim { count: -1, timer: 10, tile: 5 };
        a.step(&mut t, &mut fx);
        assert_eq!(a.tiles[1], TileAnim { count: 0, timer: 0, tile: 0xC41 });
        assert_eq!(a.tiles[2], TileAnim { count: 0, timer: 0, tile: NO_TILE });
        assert_eq!(t[3135 * 8 + 3], 0);
        assert_eq!(a.tiles[5].tile, NO_TILE);
        assert_eq!(a.tiles[3].tile, NO_TILE);
        assert_eq!(a.tiles[4], TileAnim { count: -1, timer: 10, tile: 5 });
        assert_eq!(t.iter().filter(|&&b| b == 0).count(), 1);
    }

    #[test]
    fn fx_anim_counts_down_8_bit() {
        let (mut t, mut fx) = (tiles(), vec![0u8; 16 * 0x12]);
        let mut a = AnimTimers::default();
        fx[0] = 2;
        fx[0x12] = 0x80; // -128: != 0, wraps to 0x7F
        fx[2 * 0x12] = 0; // count 0: timer stays
        a.fx_timers[0] = 20;
        a.fx_timers[2] = 30;
        a.step(&mut t, &mut fx);
        assert_eq!((fx[0], a.fx_timers[0]), (2, 10));
        // fx 1: timer 0 - 10 <= 0: restarts at 140, count - 1 (8-bit).
        assert_eq!((fx[0x12], a.fx_timers[1]), (0x7F, 140));
        assert_eq!(a.fx_timers[2], 30);
        a.step(&mut t, &mut fx);
        assert_eq!((fx[0], a.fx_timers[0]), (1, 140));
        for _ in 0..14 {
            a.step(&mut t, &mut fx);
        }
        assert_eq!((fx[0], a.fx_timers[0]), (0, 140));
        a.step(&mut t, &mut fx);
        assert_eq!((fx[0], a.fx_timers[0]), (0, 140));
        assert!(t.iter().all(|&b| b == 0x55));
    }

    #[test]
    fn panel_view_rule() {
        let mut ui = SelectUi { mouse_y: 190, ..SelectUi::default() };
        // Mouse at y >= 182 and room below: 14 pixels down, the mouse 14 up.
        assert_eq!(ui.panel_view(100), 114);
        assert_eq!((ui.mouse_y, ui.panel, ui.panel_timer), (176, Some((20, 13)), 3000));
        // The mouse is now above 182: no scroll.
        assert_eq!(ui.panel_view(100), 100);
        // No room: view_y + 14 must stay below 0x310 - 182.
        ui.mouse_y = 200;
        assert_eq!(ui.panel_view(0x310 - 182 - 14), 0x310 - 182 - 14);
        assert_eq!(ui.panel_view(0x310 - 182 - 15), 0x310 - 182 - 1);
    }

    #[test]
    fn message_ops_and_sees_line() {
        let mut h = PlayHost::new(1);
        h.log = false;
        let ctx = &mut h as *mut PlayHost as *mut c_void;
        let call = |op: i32, a: &[i32]| unsafe { cb_call(ctx, op, a.as_ptr(), a.len() as i32, std::ptr::null_mut(), 0) };
        assert_eq!(call(203, &[]), 0);
        assert_eq!(h.msg_box, Some(("Enemies nearby!".to_string(), 1500)));
        assert_eq!(call(326, &[]), 0);
        assert_eq!(h.msg_box, Some(("Guard sees a new enemy!".to_string(), 25000)));
        // The line text: nickname up to the zero byte, "1 enemy" / "N enemies" from +0x1D5 (signed).
        let mut rec = vec![0u8; 512];
        rec[0x16E..0x174].copy_from_slice(b"Grunty");
        rec[0x1D5] = 1;
        assert_eq!(sees_text(&rec), b"Grunty sees 1 enemy!".to_vec());
        rec[0x1D5] = 3;
        assert_eq!(sees_text(&rec), b"Grunty sees 3 enemies!".to_vec());
        rec[0x1D5] = 0;
        assert_eq!(sees_text(&rec), b"Grunty sees 0 enemies!".to_vec());
        // Op 57 merc_text: "NAME TEXT" for a merc (+0x17A < 8) only.
        assert_eq!(merc_text(&rec, 6).as_deref(), Some("Grunty is all bandaged!"));
        assert_eq!(merc_text(&rec, 10).as_deref(), Some("Grunty doesn't have enough Action Points to traverse!"));
        assert_eq!(merc_text(&rec, 11).as_deref(), Some("Grunty not healthy enough!"));
        assert_eq!(merc_text(&rec, 12).as_deref(), Some("Grunty hit in head, causing extra damage!"));
        assert_eq!(merc_text(&rec, 13), None);
        rec[0x17A] = 8;
        assert_eq!(merc_text(&rec, 1), None);
    }

    /// A reaction with a balloon keeps its last quote: the sector line of a native guide, or the DAY quote of a merc;
    /// a reaction with no balloon keeps nothing.
    #[test]
    fn a_reaction_sets_the_last_quote() {
        let mut h = PlayHost::new(1);
        h.log = false;
        let mut rec = vec![0u8; 512];
        rec[0x179] = 40;
        let mut r = crate::sighting::Reaction { how: 9, ..Default::default() };
        h.say(&r);
        assert_eq!(h.last_quote, [0; 6]);
        r.balloon = Some(rec);
        h.say(&r);
        let mut want = [0u8; 6];
        set_quote(&mut want, 40, 1, 9);
        assert_eq!(h.last_quote, want);
        r.nat = true;
        h.say(&r);
        assert_eq!(h.last_quote, [40, 8, 0, 0, 9, 0]);
    }

    /// MsgHearsNoise? 0x72BE0..0x72C3B: the text goes to StatusMessage? 0x27D24 (a box of 25 s).
    #[test]
    fn hears_op_shows_a_status_box() {
        let mut h = PlayHost::new(1);
        h.log = false;
        let mut cw: Ja1World = unsafe { std::mem::zeroed() };
        let mut soldiers = vec![0u8; 48 * 512];
        soldiers[2 * 512 + 0x16E..2 * 512 + 0x16E + 5].copy_from_slice(b"Ivan\0");
        cw.soldiers = soldiers.as_mut_ptr();
        h.world = &mut cw;
        let ctx = &mut h as *mut PlayHost as *mut c_void;
        let a = [2, 2, 1, 3];
        unsafe { cb_call(ctx, 213, a.as_ptr(), 4, std::ptr::null_mut(), 0) };
        let want = "Ivan hears a  LOUD MOVEMENT noise coming from the east".to_string();
        assert_eq!(h.msg_box, Some((want, 25000)));
    }

    /// #109 Insert #15515 part 12 noise_msgs: view = no box, the short line on the view (3 s of ticks, a new one
    /// replaces it); log = no box and no line.
    #[test]
    fn hears_op_view_and_log_modes() {
        let mut h = PlayHost::new(1);
        h.log = false;
        let mut cw: Ja1World = unsafe { std::mem::zeroed() };
        let mut soldiers = vec![0u8; 48 * 512];
        soldiers[2 * 512 + 0x16E..2 * 512 + 0x16E + 5].copy_from_slice(b"Ears\0");
        cw.soldiers = soldiers.as_mut_ptr();
        h.world = &mut cw;
        let ctx = &mut h as *mut PlayHost as *mut c_void;
        crate::enter::noise_line(None);
        h.noise_mode = 1;
        unsafe { cb_call(ctx, 213, [2, 2, 1, 3].as_ptr(), 4, std::ptr::null_mut(), 0) };
        assert_eq!((h.msg_box.is_none(), crate::enter::noise_shown()), (true, Some("EARS HEARS MOVEMENT TO THE EAST".into())));
        unsafe { cb_call(ctx, 213, [2, 0, 1, 1].as_ptr(), 4, std::ptr::null_mut(), 0) };
        assert_eq!(crate::enter::noise_shown(), Some("EARS HEARS MOVEMENT TO THE NORTH".into()), "32 characters");
        unsafe { cb_call(ctx, 213, [2, 0, 3, 2].as_ptr(), 4, std::ptr::null_mut(), 0) };
        assert_eq!(crate::enter::noise_shown(), Some("EARS HEARS SPLASHING (NE)".into()));
        soldiers[2 * 512 + 0x16E..2 * 512 + 0x16E + 7].copy_from_slice(b"Grunty\0");
        unsafe { cb_call(ctx, 213, [2, 0, 1, 6].as_ptr(), 4, std::ptr::null_mut(), 0) };
        assert_eq!(crate::enter::noise_shown(), Some("GRUNTY HEARS MOVEMENT (SW)".into()));
        for _ in 0..crate::enter::NOISE_TICKS - 1 {
            crate::enter::noise_tick();
        }
        assert!(crate::enter::noise_shown().is_some());
        crate::enter::noise_tick();
        assert_eq!(crate::enter::noise_shown(), None);
        h.noise_mode = 2;
        unsafe { cb_call(ctx, 213, [2, 2, 1, 3].as_ptr(), 4, std::ptr::null_mut(), 0) };
        assert_eq!((h.msg_box.is_none(), crate::enter::noise_shown()), (true, None));
        assert_eq!(h.noise_msg.as_deref(), Some("Grunty hears a  LOUD MOVEMENT noise coming from the east"));
    }

    #[test]
    fn select_ops_keep_ui_state() {
        let mut h = PlayHost::new(1);
        h.log = false;
        let ctx = &mut h as *mut PlayHost as *mut c_void;
        let call = |op: i32, a: &[i32]| unsafe { cb_call(ctx, op, a.as_ptr(), a.len() as i32, std::ptr::null_mut(), 0) };
        assert_eq!(call(195, &[3, 0xC]), 0);
        assert_eq!(call(195, &[0x103, 5]), 0); // byte slot: 0x103 -> 3
        assert_eq!(call(197, &[2]), 0);
        assert_eq!(call(200, &[]), 0);
        assert_eq!(call(198, &[]), 0);
        // op 196 answers the new view_y (here the mouse is at 0: unchanged).
        assert_eq!(call(196, &[77]), 77);
        assert_eq!(call(199, &[4]), 0); // no world bound: only the cursor slot
        assert_eq!(h.select.lights[3], 5);
        assert_eq!(h.select.sees_msg, Some(2));
        assert_eq!(h.select.cursor, Some((1, 0x8E)));
        assert_eq!(h.select.cursor_slot, Some(4));
        assert_eq!(h.select.panel_timer, 3000);
    }

    #[test]
    fn ops_55_and_199_hide_path_marks() {
        let mut tiles = vec![0x33u8; 3136 * 8];
        let mut marks = vec![0u8; 256];
        marks[0..4].copy_from_slice(&[10, 0, 20, 0]);
        // SAFETY: every pointer field is null except tiles and marks; the library reads only those here.
        let mut cw: Ja1World = unsafe { std::mem::zeroed() };
        cw.tiles = tiles.as_mut_ptr();
        cw.marks = marks.as_mut_ptr();
        cw.marks_shown = 1;
        cw.marks_n = 2;
        cw.opt_path_marks = 1;
        cw.path_preview = 3;
        let mut h = PlayHost::new(1);
        h.log = false;
        h.world = &mut cw;
        let ctx = &mut h as *mut PlayHost as *mut c_void;
        let call = |op: i32, a: &[i32]| unsafe { cb_call(ctx, op, a.as_ptr(), a.len() as i32, std::ptr::null_mut(), 0) };
        // Op 199 = Hide path marks (0): a preview that stays on (path_preview > 0) keeps its marks.
        call(199, &[1]);
        assert_eq!((cw.marks_shown, cw.marks_n, tiles[10 * 8 + 7]), (1, 2, 0x33));
        // Op 55 ui_refresh (1) forces it: the marked tiles' byte 7 and the list are cleared.
        call(55, &[1]);
        assert_eq!((cw.marks_shown, cw.path_preview, cw.marks_n), (0, 0, 0));
        assert_eq!((tiles[10 * 8 + 7], tiles[20 * 8 + 7], tiles[10 * 8 + 6]), (0, 0, 0x33));
        assert!(marks.iter().all(|&b| b == 0));
    }

    fn soldiers() -> Vec<u8> {
        vec![0u8; 48 * crate::soldier::REC]
    }

    fn rec(s: &mut [u8], k: usize) -> &mut [u8] {
        &mut s[k * crate::soldier::REC..(k + 1) * crate::soldier::REC]
    }

    #[test]
    fn script_eod_line() {
        assert_eq!(parse_script("eod 3\nwait 2\n# c\neod 0").unwrap(), vec![Cmd::Eod(3), Cmd::Wait(2), Cmd::Eod(0)]);
        assert_eq!(parse_script("hover 1483\nhover -1").unwrap(), vec![Cmd::Hover(1483), Cmd::Hover(-1)]);
        assert_eq!(parse_script("dragto 302 0 -20\ndragto up").unwrap(), vec![Cmd::DragTo(302, 0, -20), Cmd::DragUp]);
        assert!(parse_script("dragto 302 0").is_err());
        assert_eq!(parse_script("day\nmap 59 0 2\nstart 1").unwrap(), vec![Cmd::Day, Cmd::Map(59, 0, 2), Cmd::Start(1, 0)]);
        assert!(parse_script("day 1").is_err());
        assert!(parse_script("map 59 0").is_err());
        for bad in ["eod", "eod -1", "eod x", "eod 1 2"] {
            assert!(parse_script(bad).is_err(), "{}", bad);
        }
    }

    #[test]
    fn choose_merc_condition() {
        let mut s = soldiers();
        let r = rec(&mut s, 3);
        r[0x182] = 1;
        r[0x138] = 1;
        r[0x183] = 30;
        assert!(can_choose(&s, 3));
        assert!(!can_choose(&s, 2));
        assert!(!can_choose(&s, 8)); // keys give 0..7 only
        for (off, v) in [(0x182, 0u8), (0x138, 0), (0x183, 0), (0x183, 0x90), (0x188, 1)] {
            let mut c = s.clone();
            rec(&mut c, 3)[off] = v;
            assert!(!can_choose(&c, 3), "+{:#x} = {}", off, v);
        }
    }

    #[test]
    fn script_parsing() {
        let text = "# demo\n\nwait 3\n  click 1234  \nkey D\nkey d\nkey 1\nkey 8\n   # indented comment\nwait 0\n";
        assert_eq!(
            parse_script(text).unwrap(),
            vec![
                Cmd::Wait(3),
                Cmd::Do(Input::Click { tile: 1234, shift: false, alt: false }),
                Cmd::Do(Input::EndTurn),
                Cmd::Do(Input::EndTurn),
                Cmd::Do(Input::Merc(0, false)),
                Cmd::Do(Input::Merc(7, false)),
                Cmd::Wait(0),
            ]
        );
        for bad in ["key 0", "key 9", "key Q", "key 12", "wait", "wait -1", "click x", "walk 3", "wait 1 2"] {
            assert!(parse_script(bad).is_err(), "{}", bad);
        }
    }

    #[test]
    fn fx_timer_in_the_record_round_trip() {
        let mut a = AnimTimers::default();
        a.fx_timers[1] = 70;
        let mut fx = vec![0u8; FX_ANIM_COUNT * FX_REC];
        fx[FX_REC] = 5;
        fx[FX_REC + 5] = 0x11; // the record's tile stays
        a.fx_timers_to(&mut fx);
        assert_eq!(fx[FX_REC..FX_REC + 6], [5, 70, 0, 0, 0, 0x11]);
        let mut c = AnimTimers::default();
        c.fx_timers_from(&fx);
        assert_eq!(c.fx_timers, a.fx_timers);
        // The restored record loses a count after the rest of its 70 ms, not after its first step.
        let mut tiles = vec![0u8; 3136 * 8];
        for _ in 0..6 {
            c.step(&mut tiles, &mut fx);
        }
        assert_eq!(fx[FX_REC], 5);
        c.step(&mut tiles, &mut fx);
        assert_eq!((fx[FX_REC], c.fx_timers[1]), (4, 140));
    }

    #[test]
    fn tile_anim_block_round_trip() {
        // The bytes of QUICK_t10.SAV for a slot that ended: count 0, timer 0, tile 0xC41, the ripple table.
        let mut a = AnimTimers::default();
        let mut tiles = vec![0u8; 3136 * 8];
        a.start(500, 0, &mut tiles);
        a.tiles[1].timer = 70;
        a.start_table(600, FIRE_FRAMES, FIRE_TABLE_COUNT, &mut tiles);
        let b = a.to_block();
        assert_eq!(b[11..22], [0x11, 70, 0, 0, 0, 0xF4, 1, 0x59, 0x66, 0x28, 0]);
        assert_eq!(b[22..33], [0x2A, 0, 0, 0, 0, 0x58, 2, 0x2E, 0x66, 0x28, 0]);
        assert_eq!(b[..11], [0; 11]);
        let mut c = AnimTimers::default();
        c.from_block(&b);
        assert_eq!(c.tiles[1], a.tiles[1]);
        assert_eq!(c.frames[2], FIRE_FRAMES);
        assert_eq!(c.sprite_frames(), a.sprite_frames());
        // The restored ripple runs out and clears the tile's byte 3.
        tiles[500 * 8 + 3] = 1;
        let mut fx = vec![0u8; FX_ANIM_COUNT * 0x12];
        for _ in 0..0x12 * 14 + 7 {
            c.step(&mut tiles, &mut fx);
        }
        assert_eq!(tiles[500 * 8 + 3], 0);
    }

    #[test]
    fn tile_anim_start_ripple() {
        let mut t = vec![0u8; 3136 * 8];
        let mut a = AnimTimers::default();
        a.tiles[1].timer = 77;
        // Animation 0 is never used; the first free one of 1..9 gets count 0x11, the tile, byte 3 = its number.
        assert_eq!(a.start(500, 0, &mut t), Some(1));
        assert_eq!(a.tiles[1], TileAnim { count: 0x11, timer: 77, tile: 500 });
        assert_eq!((a.frames[1], t[500 * 8 + 3]), (RIPPLE_FRAMES, 1));
        assert_eq!(a.tiles[0].count, 0);
        a.tiles[2].count = -1; // not free (count != 0)
        assert_eq!(a.start(501, 0, &mut t), Some(3));
        assert_eq!(t[501 * 8 + 3], 3);
        // Kind != 0: nothing.
        assert_eq!(a.start(502, 1, &mut t), None);
        for k in 4..TILE_ANIMS {
            a.tiles[k].count = 1;
        }
        // No free animation: nothing.
        assert_eq!(a.start(503, 0, &mut t), None);
        assert_eq!(t[503 * 8 + 3], 0);
    }

    #[test]
    fn banner_table() {
        assert_eq!(Banner::from_kind(0), Some(Banner { kind: 0, text: "OPPONENTS' TURN...", colour: 0x72 }));
        assert_eq!(Banner::from_kind(3).map(|b| (b.text, b.colour)), Some(("GUARD INTERRUPTS!", 0xA2)));
        assert_eq!(Banner::from_kind(4).map(|b| b.colour), Some(0x72));
        assert_eq!(Banner::from_kind(5), None);
    }

    /// Ledger row 0b4d529:ja1front:17757: PlayWalterQuote 0x3C574 opens WPRO\wpro2 for quote 0x3C and up
    /// (asm 0x3C998 `cmp esi,0x3c; jl`), so quote 0x3C plays WP60.8 of WPRO2.
    #[test]
    fn walter_quote_60_comes_from_wpro2() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe) = (root.join("rom/JA1.gog"), root.join("build/game113b/JA.EXE"));
        if !iso.exists() || !exe.exists() {
            return;
        }
        let (iso, exe) = (iso.to_str().unwrap(), exe.to_str().unwrap());
        let member = |arc: &str, q: i32| {
            let a = crate::iso::Iso::open(iso).unwrap().read(arc).unwrap();
            crate::panel::archive_member(&a, &format!("WP{}.8", q)).ok()
        };
        let want60 = member("WPRO\\WPRO2", 0x3C).expect("WP60.8 in WPRO2");
        assert_eq!(sup::walter_files(iso, exe, 0x3C).0.as_deref(), Some(&want60[..]));
        assert_eq!(sup::walter_files(iso, exe, 0x3B).0, member("WPRO\\WPRO1", 0x3B));
        assert_ne!(member("WPRO\\WPRO1", 0x3C).as_deref(), Some(&want60[..]), "the two files differ at quote 60");
    }

    /// Ledger row ja1front:16761: op 195 face_light for a slot past the 48 lights changes no light and does not
    /// stop (the slot is a byte).
    #[test]
    fn a_face_light_past_the_last_slot_changes_nothing() {
        let mut ui = sup::SelectUi::default();
        ui.op(195, &[47, 2]);
        ui.op(195, &[48, 3]);
        ui.op(195, &[200, 3]);
        assert_eq!(ui.lights[47], 2);
        assert!(ui.lights[..47].iter().all(|&b| b == 0));
    }

    /// Ledger row ja1front:16998: a tile animation for a tile whose byte 3 is past the map gets no byte 3 and
    /// does not stop.
    #[test]
    fn a_tile_animation_past_the_map_writes_no_byte() {
        let mut t = sup::AnimTimers::default();
        let mut tiles = [0u8; 19];
        assert_eq!(t.start_table(1, sup::RIPPLE_FRAMES, 4, &mut tiles), Some(1));
        assert_eq!(tiles[11], 1);
        assert_eq!(t.start_table(2, sup::RIPPLE_FRAMES, 4, &mut tiles), Some(2));
        assert_eq!(tiles.iter().filter(|&&b| b != 0).count(), 1);
    }

    /// Ledger rows ja1front:17042/17085 (world_load.md "The last quote"): the quote is a u16 field, low byte first.
    #[test]
    fn the_last_quote_keeps_the_high_byte() {
        let mut lq = [0u8; 6];
        sup::npc_quote(&mut lq, 302, &[0x123, 1]);
        assert_eq!(lq, [0x40, 1, 0, 0, 0x23, 1]);
        sup::set_quote(&mut lq, 3, 1, 0x234);
        assert_eq!(lq, [3, 1, 99, 0, 0x34, 2]);
    }

    /// Ledger row ja1front:17117 (cursor.md "Off the map", 0x14308): the mouse off the map clears the cursor tile
    /// (0xC41) and the over-map flag.
    #[test]
    fn the_mouse_off_the_map_clears_the_cursor_tile() {
        let (exe, jag, save) = crate::world::tests::files(&[]);
        let mut w = World::from_files(&exe, &jag, &save).unwrap();
        let mut p = Play::new(1);
        let (mut st, mut hs) = (crate::cursor::CursorState::default(), crate::cursor::HoverState::default());
        (st.over_map, st.tile, st.ap) = (1, 0x123, 5);
        Session::new(&mut w, &mut p.host).off_map(&mut st, &mut hs);
        assert_eq!((st.over_map, st.tile, st.ap), (0, 0xC41, 0));
    }

    /// Insert #17281 part 5: the option Confirm Move of the Control Panel reaches the cursor steps.
    #[test]
    fn the_cursor_steps_read_confirm_move() {
        let (exe, jag, save) = crate::world::tests::files(&[]);
        for (opt, want) in [(0u8, false), (1, true)] {
            let mut w = World::from_files(&exe, &jag, &save).unwrap();
            w.opt_confirm_move = opt;
            let mut p = Play::new(1);
            let (mut st, mut hs) = (crate::cursor::CursorState::default(), crate::cursor::HoverState::default());
            let mut s = Session::new(&mut w, &mut p.host);
            let hv = s.cursor(&mut st, &mut hs, &[0; 256]);
            assert_eq!((hv.confirm_move, hv.shift, hv.alt, hv.drag, hv.squad), (want, false, false, 0, 0));
        }
    }

    /// Insert #17281 part 5: Escape drops the kept fire order of the selected merc only (port fix P30).
    #[test]
    fn escape_drops_the_kept_order_of_the_selected_merc() {
        let (exe, jag, save) = crate::world::tests::files(&[]);
        let mut w = World::from_files(&exe, &jag, &save).unwrap();
        w.selected = 1;
        let mut p = Play::new(1);
        (0..2).for_each(|k| crate::shotkeep::set(k, Some(order())));
        Session::new(&mut w, &mut p.host).escape_stop();
        assert_eq!((crate::shotkeep::get(0), crate::shotkeep::get(1)), (Some(order()), None));
        crate::shotkeep::set(0, None);
    }

    fn order() -> crate::shotkeep::Order {
        crate::shotkeep::Order { tile: 9, target: 0x40, aim: 0, item: 0xEE, mark: 0, from: 1, sector: 5, combat: 1, age: 0 }
    }

    /// Insert #17281 part 5: a pass looks at the kept fire orders (this one is not good any more and goes), a paused one
    /// does not.
    #[test]
    fn a_paused_pass_keeps_the_fire_orders() {
        let (exe, jag, save) = crate::world::tests::files(&[]);
        for (paused, want) in [(true, Some(order())), (false, None)] {
            let mut w = World::from_files(&exe, &jag, &save).unwrap();
            (w.update.screen_drawn, w.update.view_hold) = (1, 0);
            let mut p = Play::new(1);
            p.pause.paused = paused;
            crate::shotkeep::set(0, Some(order()));
            p.pass(&mut w, &[], 1);
            assert_eq!(crate::shotkeep::get(0), want, "paused {paused}");
        }
        crate::shotkeep::set(0, None);
    }

    /// Insert #17281 part 5: the squad's way out of the sector waits for the pick-up screen, then it runs once.
    #[test]
    fn the_way_out_waits_for_the_pick_up_screen() {
        let (exe, jag, save) = crate::world::tests::files(&[]);
        let mut w = World::from_files(&exe, &jag, &save).unwrap();
        let mut p = Play::new(1);
        (p.leave_held, p.host.pick_inv) = (true, Some(2));
        p.leave_late(&mut w);
        assert_eq!((p.leave_held, p.left), (true, false));
        p.host.pick_inv = None;
        p.leave_late(&mut w);
        assert_eq!((p.leave_held, p.left), (false, true));
        p.left = false;
        p.leave_late(&mut w);
        assert!(!p.left);
    }

    /// Insert #17281 part 5: the map of a left sector (0-based) is the CD's map of that sector, with its tmp file on it.
    #[test]
    fn a_left_sector_has_its_own_map() {
        let iso = concat!(env!("CARGO_MANIFEST_DIR"), "/../../rom/JA1.gog");
        if !std::path::Path::new(iso).exists() {
            return;
        }
        let common = crate::common(iso).unwrap();
        let map = |n: usize| {
            let mut t = vec![0u8; 8 * 3136];
            common.fill_map(n, &mut t);
            t
        };
        let mut left = map(6);
        left[8 * 100 + 2] ^= 1;
        let tmp = crate::host::make_tmp_file(&left, &[7; 0x960]);
        let (tiles, ground) = sup::left_map(&common, 5, &tmp);
        assert!(tiles == left && map(5) != map(6));
        assert_eq!(ground[..0x960], [7; 0x960]);
    }

    /// Insert #17281 part 5: the sure finds of the other held sectors come home at the day end, not that of the current one.
    #[test]
    fn the_finds_of_the_other_sectors() {
        crate::sidesave::run_alone("play::tests::tests::the_finds_of_the_other_sectors", || {
            use ja1logic::{fanfix, guns, sweep};
            fanfix::extra_set([sweep::SWEEP, guns::MORE_GUNS, guns::GUN_ROLES, guns::BURST].iter().fold(0, |m, x| m | 1 << (x - 1)));
            guns::campaign_set(7);
            let (exe, jag, save) = crate::world::tests::files(&[]);
            let mut w = World::from_files(&exe, &jag, &save).unwrap();
            for s in 0..w.tmp_files.len() {
                (w.sector_state[9 * s], w.sector_state[9 * s + 1]) = (1, 0);
            }
            let all: Vec<usize> = (0..w.tmp_files.len()).filter(|&s| guns::find_in(s).is_some()).collect();
            assert!(all.len() > 1 && all.len() < w.tmp_files.len(), "{all:?}");
            let mut p = Play::new(1);
            for here in [all[0], (0..60).find(|s| !all.contains(s)).unwrap()] {
                w.cur_sector = here as u8;
                let want: Vec<usize> = all.iter().copied().filter(|&s| s != here).collect();
                assert_eq!(Session::new(&mut w, &mut p.host).find_sectors(), want);
            }
        });
    }

    /// Insert #17281 part 5: the "BAD" cry sounds for a profile, not for None and not for a muted merc.
    #[test]
    fn the_enemy_spotted_cry() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../rom/");
        if !std::path::Path::new(&format!("{root}JA1.gog")).exists() {
            return; // no game files in this checkout
        }
        let (exe, jag, save) = crate::world::tests::files(&[]);
        let cries = |p: Option<u8>, mute: u8| {
            let mut w = World::from_files(&exe, &jag, &save).unwrap();
            (w.soldiers[0x179], w.soldiers[0x182], w.soldiers[0x16C]) = (16, 1, mute);
            let mut h = PlayHost::new(1);
            h.sound = crate::sound::Sound::with_files(&format!("{root}JA1.gog"), &format!("{root}JA.EXE"));
            let mut s = Session::new(&mut w, &mut h);
            s.bind();
            let host = s.h.ctx as *mut PlayHost;
            unsafe { (*host).spotted_cry(p) };
            unsafe { (*host).sound.started.len() }
        };
        assert_eq!((cries(Some(16), 0), cries(None, 0), cries(Some(16), 1)), (1, 0, 0));
    }

    /// Insert #17281 part 5: the balloon of a reaction speaks at once; one behind another balloon of the pass waits.
    #[test]
    fn a_second_balloon_has_no_voice_yet() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../rom/");
        if !std::path::Path::new(&format!("{root}JA1.gog")).exists() {
            return; // no game files in this checkout
        }
        let mut h = PlayHost::new(1);
        h.log = false;
        h.sound = crate::sound::Sound::with_files(&format!("{root}JA1.gog"), &format!("{root}JA.EXE"));
        let mut rec = vec![0u8; 512];
        rec[0x179] = 28;
        let r = crate::sighting::Reaction { how: 3, balloon: Some(rec), ..Default::default() };
        h.say(&r);
        assert_eq!(h.sound.started, ["quote:28DAY3"]);
        h.reactions.push(crate::sighting::Reaction { how: 3, balloon: r.balloon.clone(), ..Default::default() });
        h.say(&r);
        assert_eq!(h.sound.started, ["quote:28DAY3"]);
    }

    /// Ledger rows ja1front:17244/17246: the walter_say cursor reset (0x11418) and the op 139 marker clear (0x336B4)
    /// reach the window once each.
    #[test]
    fn the_cursor_reset_and_marker_clear_reach_the_window_once() {
        let (exe, jag, save) = crate::world::tests::files(&[]);
        let mut w = World::from_files(&exe, &jag, &save).unwrap();
        let mut p = Play::new(1);
        (p.host.cursor_reset, p.host.marker_clear) = (true, true);
        let mut s = Session::new(&mut w, &mut p.host);
        assert!(s.take_cursor_reset());
        assert!(!s.take_cursor_reset());
        assert!(s.take_marker_clear());
        assert!(!s.take_marker_clear());
    }

    /// Ledger rows ja1front:17513/17521/17529 (overview.md, OverviewMouse 0x24645): a mouse point that is not on
    /// the cursor's overview tile moves to that tile's point (4 x 3 pixels per tile from (48, 14)); the view window
    /// rectangle of mode 0 is (48, 14)..(271, 181) (14 x 12 tiles of 16 x 14).
    #[test]
    fn the_overview_cursor_takes_the_tile_point_and_the_view_rectangle() {
        let (exe, jag, save) = crate::world::tests::files(&[]);
        let mut w = World::from_files(&exe, &jag, &save).unwrap();
        w.opt_onscreen = 0;
        let mut p = Play::new(1);
        (p.mouse, p.mouse_px) = (Some(2 * 56 + 1), (0, 0).into());
        let o = p.ov_cursor(&w);
        assert_eq!((o.mouse_x, o.mouse_y), (54, 21));
        assert_eq!((o.left, o.top, o.right, o.bottom), (48, 14, 271, 181));
    }

    /// Ledger row ja1front:17620: only an op 344 pick-up opens the screen with the item info (0x54EC8); a strip
    /// click (op 349) opens it without; a stale info flag without a slot opens nothing with info.
    /// Ledger row ja1front:17637 (0x54D50 / 0x54EC8): after a pick-up screen with an item still on the cursor, the
    /// mouse limit goes on (cursor_drop 1) and the mouse goes to row 191.
    #[test]
    fn the_pick_up_screen_and_the_cursor_after_it() {
        assert!(sup::pick_shows_info(true, Some(2)));
        assert!(!sup::pick_shows_info(false, Some(2)));
        assert!(!sup::pick_shows_info(true, None));
        // Insert #14242: the switch makes a pick-up quiet and nothing else; `picked` (cursor_after) is not changed by it
        for (info, inv) in [(false, None), (false, Some(2)), (true, None), (true, Some(2))] {
            let picked = sup::pick_shows_info(info, inv);
            assert_eq!(sup::pick_modes(info, inv, false), (picked, false));
            assert_eq!(sup::pick_modes(info, inv, true), (picked, picked));
        }
        let (exe, jag, save) = crate::world::tests::files(&[]);
        let mut w = World::from_files(&exe, &jag, &save).unwrap();
        let mut p = Play::new(1);
        w.held[0] = 7;
        w.inv.cursor_drop = 0;
        p.mouse_px = (100, 50).into();
        p.cursor_after(&mut w, false, true);
        assert_eq!((w.inv.cursor_drop, p.mouse_px, p.host.mouse_to), (1, (100, 191).into(), Some((100, 191))));
    }

    /// Ledger rows c2aea50:ja1front:18421/18425 (TacticalKeyHandler 0x13DE4, cursor.md "Ctrl"): Ctrl down with no
    /// merc selected (0x40, also 48) runs MoveCursorState? 0x1C464 as for a merc (0x1411B has no slot test): the
    /// hand cursor 0x94, cursor tile 0xC41 and AP 0.
    #[test]
    fn ctrl_with_no_merc_selected_shows_the_hand() {
        let (exe, jag, save) = crate::world::tests::files(&[]);
        for sel in [48u8, 0x40] {
            let mut w = World::from_files(&exe, &jag, &save).unwrap();
            w.selected = sel;
            let mut p = Play::new(1);
            let mut cursor = crate::cursor::CursorState::default();
            let mut latches = crate::cursor::KeyLatches::default();
            (cursor.value, cursor.tile, cursor.ap) = (0x11, 0x123, 7);
            let mut s = Session::new(&mut w, &mut p.host);
            Play::key_flags_step(&mut s, &mut cursor, &mut latches, 0x104);
            assert_eq!((cursor.value, cursor.mode, cursor.tile, cursor.ap), (0x94, 3, 0xC41, 0), "selected {sel}");
        }
    }

    /// Ledger row c2aea50:ja1front:18937: a click panel request is read only through a host with a PlayHost; a null
    /// host or a host without one gives none.
    #[test]
    fn the_click_panel_request_needs_a_play_host() {
        assert_eq!(sup::take_click_panel_now(std::ptr::null()), None);
        let none = crate::host::Ja1Host { ctx: std::ptr::null_mut(), random: Some(sup::cb_random), call: Some(sup::cb_call), host_ops: 0 };
        assert_eq!(sup::take_click_panel_now(&none), None);
        let mut p = Play::new(1);
        p.host.click_panel = Some((2, 3));
        let h = crate::host::Ja1Host { ctx: &mut p.host as *mut PlayHost as *mut std::ffi::c_void, random: Some(sup::cb_random),
                                       call: Some(sup::cb_call), host_ops: 0 };
        assert_eq!(sup::take_click_panel_now(&h), Some((2, 3)));
        assert_eq!(sup::take_click_panel_now(&h), None);
    }

    /// Ledger row c2aea50:ja1front:17881: an overview press with no merc record selected (48) reads no record (hp 0)
    /// and does not stop; off the map (no occupant 0x40) the press walks.
    #[test]
    fn an_overview_press_with_no_merc_reads_no_record() {
        let (exe, jag, save) = crate::world::tests::files(&[]);
        let mut w = World::from_files(&exe, &jag, &save).unwrap();
        w.selected = 48;
        let mut p = Play::new(1);
        assert!(Session::new(&mut w, &mut p.host).overview_press_walks(-1));
    }

    /// Ledger row d057aca:ja1front:18198: key X swaps places only for a selected merc (< 8); out of a fight always,
    /// in a fight only after the screen is drawn.
    #[test]
    fn key_x_needs_a_selected_merc() {
        assert!(sup::swap_runs(2, 0, 0) && sup::swap_runs(2, 1, 1));
        assert!(!sup::swap_runs(2, 1, 0));
        assert!(!sup::swap_runs(8, 0, 0) && !sup::swap_runs(0x40, 1, 1));
    }

    /// Ledger rows d057aca:ja1front:18608 / 0b4d529:ja1front:18875: the window runs 20 hover steps for each tick of a
    /// pass (#29 H: ~20 loop passes per 10 ms tick in the original), at least one; the script runs one.
    #[test]
    fn the_hover_steps_follow_the_ticks() {
        assert_eq!(sup::hover_steps(20, 3), 60);
        assert_eq!(sup::hover_steps(20, 1), 20);
        assert_eq!(sup::hover_steps(20, 0), 1);
        assert_eq!(sup::hover_steps(0, 5), 1);
    }

    /// Ledger row 0b4d529:ja1front:18881 (smoke detector_far): the walk-end detector click opens the confirm wait for
    /// the selected merc with no wait open; not for another merc, not over an open wait.
    #[test]
    fn the_detector_wait_needs_the_selected_merc_and_no_wait() {
        assert!(sup::detector_wait_opens(1, 1, false));
        assert!(!sup::detector_wait_opens(2, 1, false));
        assert!(!sup::detector_wait_opens(1, 1, true));
    }

    /// Ledger row 0b4d529:ja1front:18739 (section 8 "Click"): before a press on the map the mouse comes to the
    /// press tile (one hover step there).
    #[test]
    fn a_map_press_moves_the_mouse_to_its_tile_first() {
        let (exe, jag, save) = crate::world::tests::files(&[]);
        let mut w = World::from_files(&exe, &jag, &save).unwrap();
        w.opt_onscreen = 1;
        let mut p = Play::new(1);
        p.gv_t3 = Some(Box::new([0u8; 256]));
        p.press_walks(&mut w, 0x123, false, false);
        assert_eq!(p.mouse, Some(0x123));
    }

    /// Ledger row ja1front:17530 (cursor.md "Clicks", right step 3.4): a posture confirm with no hold check after it
    /// keeps its own result (the merc text and the wait).
    #[test]
    fn a_posture_confirm_without_a_hold_keeps_its_result() {
        let (exe, jag, save) = crate::world::tests::files(&[]);
        let mut w = World::from_files(&exe, &jag, &save).unwrap();
        let mut p = Play::new(1);
        let (mut cursor, mut hover) = (crate::cursor::CursorState::default(), crate::cursor::HoverState::default());
        let o = crate::cursor::ClickOut { status: Some("Crouch".into()), traverse: Some(3), ..Default::default() };
        let mut lines = Vec::new();
        let mut s = Session::new(&mut w, &mut p.host);
        let r = Play::posture_end(&mut s, &mut cursor, &mut hover, &mut lines, false, &[0u8; 256], o.clone());
        assert_eq!(r, o);
    }

    /// Ledger row ja1front:17534 (panel.md "The small panel in the full view"): op 196's Show sets the small panel
    /// only in view mode 3; in another mode, or with no op 196, the panel stays.
    #[test]
    fn the_small_panel_shows_only_after_op_196_in_mode_3() {
        let (exe, jag, save) = crate::world::tests::files(&[]);
        for (op196, mode, shows) in [(true, 3u8, true), (true, 0, false), (false, 3, false)] {
            let mut w = World::from_files(&exe, &jag, &save).unwrap();
            let mut p = Play::new(1);
            (w.opt_onscreen, w.small_panel, w.strip_flag) = (mode, 0, 0);
            p.host.select.panel_timer = 3000;
            p.host.select.panel = op196.then_some((1, 0));
            p.small_panel(&mut w, 0, false);
            assert_eq!(w.strip_flag == 1, shows, "op 196 {op196} mode {mode}");
            assert!(p.host.select.panel.is_none());
        }
    }

    /// Regression test: with F72 enabled, `before_screen` must run BEFORE `InvScreen::draw` so the out-of-range `+0x1BB`
    /// flags computed by `draw_inventory` are not wiped out before `ja1_inventory_screen` runs.
    #[test]
    fn far_merc_stays_blocked_on_inventory_open_with_f72() {
        crate::sidesave::run_alone("play::tests::tests::far_merc_stays_blocked_on_inventory_open_with_f72", far_merc_case);
    }

    fn far_merc_case() {
        use crate::invscreen::{InvPoll, ScriptInput};
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe, save) = (root.join("rom/JA1.gog"), root.join("build/game113b/JA.EXE"), root.join("build/DAY_day3.SAV"));
        if !iso.exists() || !exe.exists() || !save.exists() {
            return;
        }
        let (iso_s, exe_s, save_s) = (iso.to_str().unwrap(), exe.to_str().unwrap(), save.to_str().unwrap());
        let old_mask = ja1logic::fanfix::mask();
        ja1logic::fanfix::set(1u128 << 71);
        let res = std::panic::catch_unwind(|| {
            let e = crate::enter::enter(iso_s, exe_s, save_s, 1).unwrap();
            let mut w = e.world;
            let mut sc = crate::screen::Screen::new(iso_s, exe_s, &mut w).unwrap();
            let active: Vec<usize> = (0..8)
                .filter(|&k| {
                    let b = k * REC;
                    w.soldiers[b + 0x182] != 0 && w.soldiers[b + 0x17E] == 0 && (w.soldiers[b + 0x183] as i8) >= 15
                })
                .collect();
            assert!(active.len() >= 2, "need at least 2 active mercs");
            let (a, b) = (active[0], active[1]);
            // Place merc b at least 10 tiles away from merc a (tile map is 56x56).
            let at = i16::from_le_bytes([w.soldiers[a * REC + 0x114], w.soldiers[a * REC + 0x115]]) as i32;
            let (ar, ac) = (at / 56, at % 56);
            let br = if ar + 15 < 55 { ar + 15 } else { ar - 15 };
            let bc = if ac + 15 < 55 { ac + 15 } else { ac - 15 };
            let bt = (br * 56 + bc) as i16;
            w.soldiers[b * REC + 0x114..b * REC + 0x116].copy_from_slice(&bt.to_le_bytes());
            // Keep vest slot 6 empty on both mercs and set stale +0x130 marks.
            w.soldiers[a * REC + 6 * 12..a * REC + 7 * 12].fill(0);
            w.soldiers[b * REC + 6 * 12..b * REC + 7 * 12].fill(0);
            w.soldiers[a * REC + 0x130] = 1;
            w.soldiers[b * REC + 0x130] = 1;
            w.combat = 0;
            w.update.screen_drawn = 1;
            w.held = [0; 12].to_vec();
            w.held[0] = 0x35;
            w.held[1] = 1;
            w.held[2] = 100;
            w.selected = b as u8;
            let mut play = Play::new(1);
            play.host.pick_inv = Some(a as i32);
            play.host.pick_info = false;
            let rx = if b < 4 { 0 } else { 272 };
            let ry = 14 + 42 * (b % 4) as i32;
            let mut input = ScriptInput {
                polls: std::collections::VecDeque::from(vec![
                    InvPoll { x: rx + 20, y: ry + 20, buttons: 1, flags: 0, keys: vec![] },
                    InvPoll { x: rx + 20, y: ry + 20, buttons: 0, flags: 0, keys: vec![] },
                    InvPoll { x: 220, y: 60, buttons: 1, flags: 0, keys: vec![] },
                    InvPoll { x: 220, y: 60, buttons: 0, flags: 0, keys: vec![] },
                    InvPoll { x: 220, y: 60, buttons: 0, flags: 0, keys: vec![0x1B] },
                ]),
            };
            play.inventory(&mut w, iso_s, exe_s, e.tileset, &sc.faces, &mut sc.table0, &mut input);
            assert_eq!(w.soldiers[b * REC + 6 * 12], 0, "far-away merc b must not receive the vest");
            assert_eq!(w.soldiers[a * REC + 6 * 12], 0x35, "picking-up merc a must receive the vest");
            assert_eq!(w.held[0], 0, "cursor must be empty after equipping vest");
            assert_eq!(w.soldiers[b * REC + 0x130], 0, "before_screen must zero +0x130 before screen runs");
        });
        ja1logic::fanfix::set(old_mask);
        if let Err(e) = res {
            std::panic::resume_unwind(e);
        }
    }

    /// Port fix P28 (#2 row 73): leaving a pick-up's inventory screen via right-click below y = 181 with an item still
    /// on the cursor selects the merc shown on the screen when P28 is on; without P28 (1.13b and 1.15m parity) the
    /// previously selected far-away merc stays selected.
    #[test]
    fn right_click_exit_with_held_item_selects_picker_with_p28() {
        crate::sidesave::run_alone(
            "play::tests::tests::right_click_exit_with_held_item_selects_picker_with_p28",
            p28_held_exit_case,
        );
    }

    fn p28_held_exit_case() {
        use crate::invscreen::{InvPoll, ScriptInput};
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe, save) = (root.join("rom/JA1.gog"), root.join("build/game113b/JA.EXE"), root.join("build/DAY_day3.SAV"));
        if !iso.exists() || !exe.exists() || !save.exists() {
            return;
        }
        let (iso_s, exe_s, save_s) = (iso.to_str().unwrap(), exe.to_str().unwrap(), save.to_str().unwrap());
        let old_f = ja1logic::fanfix::mask();
        let old_p = ja1logic::fanfix::port_mask();
        let res = std::panic::catch_unwind(|| {
            let run = |fan_mask: u128, port_mask: u64, keep_held: bool| -> (u8, usize, usize, u8) {
                ja1logic::fanfix::set(fan_mask);
                ja1logic::fanfix::port_set(port_mask);
                let e = crate::enter::enter(iso_s, exe_s, save_s, 1).unwrap();
                let mut w = e.world;
                let mut sc = crate::screen::Screen::new(iso_s, exe_s, &mut w).unwrap();
                let active: Vec<usize> = (0..8)
                    .filter(|&k| {
                        let b = k * REC;
                        w.soldiers[b + 0x182] != 0 && w.soldiers[b + 0x17E] == 0 && (w.soldiers[b + 0x183] as i8) >= 15
                    })
                    .collect();
                assert!(active.len() >= 2, "need at least 2 active mercs");
                let (a, b) = (active[0], active[1]);
                let at = i16::from_le_bytes([w.soldiers[a * REC + 0x114], w.soldiers[a * REC + 0x115]]) as i32;
                let (ar, ac) = (at / 56, at % 56);
                let br = if ar + 15 < 55 { ar + 15 } else { ar - 15 };
                let bc = if ac + 15 < 55 { ac + 15 } else { ac - 15 };
                let bt = (br * 56 + bc) as i16;
                w.soldiers[b * REC + 0x114..b * REC + 0x116].copy_from_slice(&bt.to_le_bytes());
                w.soldiers[a * REC + 6 * 12..a * REC + 7 * 12].fill(0);
                w.soldiers[b * REC + 6 * 12..b * REC + 7 * 12].fill(0);
                w.combat = 0;
                w.update.screen_drawn = 1;
                w.update.view_hold = 0;
                w.held = [0; 12].to_vec();
                w.held[0] = 0x35;
                w.held[1] = 1;
                w.held[2] = 100;
                w.selected = b as u8;
                let mut play = Play::new(1);
                play.host.pick_inv = Some(a as i32);
                play.host.pick_info = false;
                let polls = if keep_held {
                    vec![
                        InvPoll { x: 160, y: 190, buttons: 2, flags: 0, keys: vec![] },
                        InvPoll { x: 160, y: 190, buttons: 0, flags: 0, keys: vec![] },
                        InvPoll { x: 160, y: 190, buttons: 0, flags: 0, keys: vec![] },
                    ]
                } else {
                    vec![
                        InvPoll { x: 220, y: 60, buttons: 1, flags: 0, keys: vec![] },
                        InvPoll { x: 220, y: 60, buttons: 0, flags: 0, keys: vec![] },
                        InvPoll { x: 220, y: 60, buttons: 0, flags: 0, keys: vec![0x1B] },
                    ]
                };
                let mut input = ScriptInput { polls: std::collections::VecDeque::from(polls) };
                play.inventory(&mut w, iso_s, exe_s, e.tileset, &sc.faces, &mut sc.table0, &mut input);
                (w.selected, a, b, w.held[0])
            };
            let (sel, _a, b, held) = run(1u128 << 71, 0, true);
            assert_eq!(held, 0x35, "item stays on cursor after right-click exit");
            assert_eq!(sel, b as u8, "F72 without P28 keeps far-away b selected (1.15m parity)");
            let (sel, _a, b, held) = run(0, 0, true);
            assert_eq!(held, 0x35, "item stays on cursor after right-click exit");
            assert_eq!(sel, b as u8, "1.13b without P28 keeps far-away b selected (1.13b parity)");
            let (sel, a, _b, held) = run(1u128 << 71, 1u64 << 27, true);
            assert_eq!(held, 0x35, "item stays on cursor after right-click exit");
            assert_eq!(sel, a as u8, "F72 + P28 selects picker a when item stays on cursor");
            let (sel, a, _b, held) = run(0, 1u64 << 27, true);
            assert_eq!(held, 0x35, "item stays on cursor after right-click exit");
            assert_eq!(sel, a as u8, "1.13b + P28 selects picker a when item stays on cursor");
            let (sel, _a, b, held) = run(1u128 << 71, 1u64 << 27, false);
            assert_eq!(held, 0, "cursor is empty when item was equipped");
            assert_eq!(sel, b as u8, "P28 does not change selection when cursor is empty on close");
        });
        ja1logic::fanfix::set(old_f);
        ja1logic::fanfix::port_set(old_p);
        if let Err(e) = res {
            std::panic::resume_unwind(e);
        }
    }
}
