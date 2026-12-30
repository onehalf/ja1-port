mod sup {
    pub(super) use crate::save_dir_of;
    #[cfg(feature = "gui")]
    pub(super) use crate::{popup_save, takes_cmd_word};
    #[cfg(feature = "gui")]
    pub(super) use crate::frame::{self, Frame};
    #[cfg(feature = "gui")]
    pub(super) use crate::{SH, SW};
    pub(super) use crate::app::gfx::{CanvasCard, Outside};
    #[cfg(feature = "gui")]
    pub(super) use crate::app::{
        balloons::*, gfx::*, hosts::*, keys::*, modals::*,
    };
}

#[cfg(all(test, feature = "gui"))]
mod window_tests {
    /// Ledger rows ja1front:355/361 (popup_on), 838/845 (box_wait), 1418/1539 (play_window), 829/857
    /// (pointer_hold_end), 1981 (WindowWaitKey), 1752/1764 (note_last_key), 2170 (dos_key_of F11).
    #[test]
    fn window_input_rules() {
        use sdl2::event::Event;
        use sdl2::keyboard::{Keycode, Mod};
        // The popup block: only on-screen pixels are read; rows above the screen save 0.
        let clean: Vec<u8> = (0..64000).map(|i| (i % 251) as u8 + 1).collect();
        let save = super::sup::popup_save(&clean, 310, -4);
        assert_eq!(save[0], 0);
        assert_eq!(save[16 * 4], clean[310]);
        assert_eq!(save[16 * 4 + 10], 0);
        let save = super::sup::popup_save(&clean, -3, 195);
        assert_eq!(save[3], clean[320 * 195]);
        assert_eq!(save[16 * 5 + 3], 0);
        // Mouse driver bits: left 1, right 2, presses or-ed in.
        assert_eq!(super::sup::mouse_bits(true, false, 1), 1);
        assert_eq!(super::sup::mouse_bits(false, true, 0), 2);
        assert_eq!(super::sup::mouse_bits(true, true, 2), 3);
        // The end of a hold with the pointer back on clears the left-the-window flag.
        super::sup::POINTER_LEFT.with(|v| v.set(true));
        super::sup::pointer_hold_end(false, 1, true, false);
        assert!(!super::sup::POINTER_LEFT.with(|v| v.get()));
        super::sup::POINTER_LEFT.with(|v| v.set(true));
        super::sup::pointer_hold_end(true, 1, true, false);
        assert!(super::sup::POINTER_LEFT.with(|v| v.get()));
        super::sup::POINTER_LEFT.with(|v| v.set(false));
        // Keys stay queued in a right press alone and in a hold wait alone (row 0b4d529:1058).
        assert!(super::sup::keys_held(false, false, true, false));
        assert!(super::sup::keys_held(false, false, false, true));
        assert!(super::sup::keys_held(true, false, false, false));
        assert!(super::sup::keys_held(false, true, false, false));
        assert!(!super::sup::keys_held(false, false, false, false));
        // A middle press or release on the open island map stays there; with the map closed it goes on (row 1143).
        let mid = Event::MouseButtonDown { timestamp: 0, window_id: 0, which: 0, mouse_btn: sdl2::mouse::MouseButton::Middle,
                                           clicks: 1, x: 5, y: 5 };
        let mid_up = Event::MouseButtonUp { timestamp: 0, window_id: 0, which: 0, mouse_btn: sdl2::mouse::MouseButton::Middle,
                                            clicks: 1, x: 5, y: 5 };
        assert!(super::sup::map_eats_button(&mid, true));
        assert!(super::sup::map_eats_button(&mid_up, true));
        assert!(!super::sup::map_eats_button(&mid, false));
        assert!(!super::sup::map_eats_button(&Event::Quit { timestamp: 0 }, true));
        // WaitKeyOrClick: a press sets its button in the level.
        let mut k = super::sup::WindowWaitKey::new();
        let down = Event::MouseButtonDown { timestamp: 0, window_id: 0, which: 0, mouse_btn: sdl2::mouse::MouseButton::Left,
                                            clicks: 1, x: 5, y: 5 };
        k.event(&down);
        assert_eq!(k.level, 1);
        // A key in a KeyOrClick wait goes to byte 0x95DC3.
        super::sup::LAST_KEY.with(|v| v.set(0));
        let key = Event::KeyDown { timestamp: 0, window_id: 0, keycode: Some(Keycode::A), scancode: None, keymod: Mod::NOMOD,
                                   repeat: false };
        super::sup::note_last_key(&key);
        assert_ne!(super::sup::LAST_KEY.with(|v| v.get()), 0);
        // Balloon wait rules (ledger rows ja1front:989, 993, 961, 999, 1464).
        assert!(super::sup::seen_or_held(true, false) && super::sup::seen_or_held(false, true) && !super::sup::seen_or_held(false, false));
        assert!(super::sup::any_input(true, false, false) && super::sup::any_input(false, true, false) && super::sup::any_input(false, false, true));
        assert!(!super::sup::any_input(false, false, false));
        assert!(super::sup::pass_owes_ticks(true, true) && !super::sup::pass_owes_ticks(true, false) && !super::sup::pass_owes_ticks(false, true));
        // The box wait: the window close ends it (ledger row ja1front:867).
        let (mut kk, mut q, mut d) = (false, false, 0u8);
        super::sup::box_event(&Event::Quit { timestamp: 0 }, &mut kk, &mut q, &mut d);
        assert!(q && !kk && d == 0);
        super::sup::box_event(&down, &mut kk, &mut q, &mut d);
        assert_eq!(d, 1);
        // A scene's key poll: the window close sets quit (ledger row ja1front:2069).
        let mut q = false;
        assert_eq!(super::sup::sab_event(&Event::Quit { timestamp: 0 }, &mut q), None);
        assert!(q);
        // The question box takes no key while a button is held (ledger row ja1front:709).
        assert!(super::sup::question_key(Keycode::Return, false).is_some());
        assert_eq!(super::sup::question_key(Keycode::Return, true), None);
        // Ctrl on the map: either Ctrl key (ledger row ja1front:1225).
        assert!(super::sup::ctrl_down(Mod::LCTRLMOD) && super::sup::ctrl_down(Mod::RCTRLMOD) && !super::sup::ctrl_down(Mod::LSHIFTMOD));
        // The full map view: 14 rows of 13 pixels (ledger row ja1front:1295).
        assert!(super::sup::full_view(182) && !super::sup::full_view(1) && !super::sup::full_view(169));
        // A.I.M. music fade order (ledger row ja1front:1409).
        assert!(super::sup::aim_music_fade_now(false, false) && !super::sup::aim_music_fade_now(false, true));
        assert!(super::sup::aim_music_fade_now(true, true) && !super::sup::aim_music_fade_now(true, false));
        // Command words (ledger row ja1front:594): a letters-only word that names a file is a path.
        assert!(super::sup::takes_cmd_word(false, 0, false, || true));
        assert!(super::sup::takes_cmd_word(true, 2, true, || false));
        assert!(!super::sup::takes_cmd_word(true, 2, true, || true));
        assert!(!super::sup::takes_cmd_word(true, 2, false, || false));
        assert!(!super::sup::takes_cmd_word(true, 1, true, || false));
        // F11 = scan code 0x85.
        assert_eq!(super::sup::dos_key_of(Keycode::F11, Mod::NOMOD).map(|k| k.1), Some(0x85));
    }
    /// Ledger rows d057aca:ja1front:1026/1172/1266/1280/1406/1407/1453/1466/1472/1489: small rules of the window loop.
    #[test]
    fn the_window_loop_rules() {
        use sdl2::keyboard::Mod;
        assert_eq!(super::sup::release_net(false, true), (true, false));
        assert_eq!(super::sup::release_net(false, false), (true, true));
        assert_eq!(super::sup::release_net(true, false), (false, false));
        assert!(super::sup::shift_down(Mod::LSHIFTMOD) && super::sup::shift_down(Mod::RSHIFTMOD) && !super::sup::shift_down(Mod::LCTRLMOD));
        assert!(super::sup::quotes_wait(&[1]) && !super::sup::quotes_wait::<u8>(&[]));
        for i in 0..10 {
            let mut o = [false; 10];
            o[i] = true;
            assert!(super::sup::show_mouse_flag(o), "{i}");
        }
        assert!(!super::sup::show_mouse_flag([false; 10]));
        assert!(super::sup::buttons_up(false, false) && !super::sup::buttons_up(true, false) && !super::sup::buttons_up(false, true));
        assert!(super::sup::key_m_refused(true, false, false));
        assert!(!super::sup::key_m_refused(true, false, true) && !super::sup::key_m_refused(true, true, false) && !super::sup::key_m_refused(false, false, false));
        assert!(super::sup::slide_shape_ends(201, true) && !super::sup::slide_shape_ends(201, false) && !super::sup::slide_shape_ends(0, true));
        let held = (1..=255u8).find(|&h| ja1front::pointer::held_is_pointer(h)).unwrap();
        assert!(super::sup::box_change_redraws(true, false, held) && super::sup::box_change_redraws(false, true, held));
        assert!(!super::sup::box_change_redraws(true, true, held) && !super::sup::box_change_redraws(true, false, 0));
        assert!(super::sup::face_waits(true, true) && !super::sup::face_waits(true, false) && !super::sup::face_waits(false, true));
    }
    /// Ledger row c2aea50:ja1front:1657: each of a held strip press, the stat keys and the switch box alone stops the game.
    #[test]
    fn each_held_box_stops_the_game() {
        assert!(super::sup::press_stops_the_game(true, false, false));
        assert!(super::sup::press_stops_the_game(false, true, false));
        assert!(super::sup::press_stops_the_game(false, false, true));
        assert!(!super::sup::press_stops_the_game(false, false, false));
    }
    /// Ledger rows c2aea50:ja1front:1581/1582: on the way to the guard screen (key M) the window hides the pointer,
    /// then fades the tactical picture out in 24 steps (GuardScreenFromTactical 0x1331B).
    #[test]
    fn the_guard_screen_way_hides_the_pointer_then_fades() {
        use super::sup::{guard_window_step, GuardWin};
        let w: Vec<GuardWin> = ja1front::guardopen::ENTER.into_iter().map(guard_window_step).collect();
        assert_eq!(w, vec![GuardWin::Library, GuardWin::HidePointer, GuardWin::Fade(24, 256, 0), GuardWin::Library, GuardWin::Library]);
    }
    /// Ledger rows c2aea50:ja1front:1526/1530: on the A.I.M. screen the arrow and page keys are extended keys (0 +
    /// scan code: Up 0x48, PageUp 0x49 ...), as the original's key read gives them.
    #[test]
    fn a_balloon_click_is_left_or_right() {
        // Ledger row d057aca:ja1front:2108.
        use sdl2::mouse::MouseButton;
        let mut i = ja1front::faceanim::WaitInput::default();
        super::sup::balloon_click(&mut i, MouseButton::Left);
        assert!(i.left && !i.right);
        let mut i = ja1front::faceanim::WaitInput::default();
        super::sup::balloon_click(&mut i, MouseButton::Right);
        assert!(!i.left && i.right);
    }

    #[test]
    fn aim_arrow_keys_are_extended() {
        use sdl2::keyboard::{Keycode, Mod};
        let k = |c| super::sup::aim_key_bytes(c, Mod::NOMOD);
        assert_eq!(k(Keycode::Up), vec![0, 0x48]);
        assert_eq!(k(Keycode::Down), vec![0, 0x50]);
        assert_eq!(k(Keycode::PageUp), vec![0, 0x49]);
        assert_eq!(k(Keycode::PageDown), vec![0, 0x51]);
        assert_eq!(k(Keycode::Escape), vec![27]);
        // Ledger row 0b4d529:ja1front:2215: Space gives the byte 32 (the A.I.M. waits end on any key, aim.md).
        assert_eq!(k(Keycode::Space), vec![32]);
        assert_eq!(super::sup::aim_key_bytes(Keycode::X, Mod::LALTMOD), vec![0, 0x2D]);
    }
    /// Ledger row 0b4d529:ja1front:1410 (the A.I.M. screen's poll): closing the window ends the program; a press
    /// gives the place and its button bit, a key its bytes, and neither ends the screen.
    #[test]
    fn aim_poll_events_close_press_and_key() {
        use sdl2::event::Event;
        use sdl2::keyboard::{Keycode, Mod};
        use sdl2::mouse::MouseButton;
        let (mut mouse, mut down, mut keys) = ((0, 0), 0, Vec::new());
        let half = |x: i32, y: i32| (x / 2, y / 2);
        assert!(super::sup::aim_event(&Event::Quit { timestamp: 0 }, half, &mut mouse, &mut down, &mut keys), "closing the window was ignored");
        let press = Event::MouseButtonDown { timestamp: 0, window_id: 0, which: 0, mouse_btn: MouseButton::Right, clicks: 1, x: 100, y: 40 };
        assert!(!super::sup::aim_event(&press, half, &mut mouse, &mut down, &mut keys));
        assert_eq!((mouse, down), ((50, 20), 2));
        let key = Event::KeyDown { timestamp: 0, window_id: 0, keycode: Some(Keycode::Escape), scancode: None, keymod: Mod::NOMOD, repeat: false };
        assert!(!super::sup::aim_event(&key, half, &mut mouse, &mut down, &mut keys));
        assert_eq!(keys, vec![27]);
    }
    /// Ledger rows c2aea50:ja1front:1464/1465: in the office any key ends a message (as key V), Alt+X exits, a plain
    /// X does nothing.
    /// Ledger rows d057aca:ja1front:803/804: a left press and the arrow keys reach the main menu.
    #[test]
    fn main_menu_events() {
        use sdl2::event::Event;
        use sdl2::keyboard::{Keycode, Mod};
        use sdl2::mouse::{MouseButton, MouseState};
        let mut keys = std::collections::VecDeque::new();
        let press = Event::MouseButtonDown { timestamp: 0, window_id: 0, which: 0, mouse_btn: MouseButton::Left, clicks: 1, x: 5, y: 6 };
        assert_eq!(super::sup::menu_event(&press, &mut keys), Some((5, 6, true)));
        let right = Event::MouseButtonDown { timestamp: 0, window_id: 0, which: 0, mouse_btn: MouseButton::Right, clicks: 1, x: 5, y: 6 };
        assert_eq!(super::sup::menu_event(&right, &mut keys), None);
        let mv = Event::MouseMotion { timestamp: 0, window_id: 0, which: 0, mousestate: MouseState::from_sdl_state(0), x: 7, y: 8, xrel: 0, yrel: 0 };
        assert_eq!(super::sup::menu_event(&mv, &mut keys), Some((7, 8, false)));
        for k in [Keycode::Up, Keycode::Down, Keycode::KpEnter] {
            let ev = Event::KeyDown { timestamp: 0, window_id: 0, keycode: Some(k), scancode: None, keymod: Mod::NOMOD, repeat: false };
            assert_eq!(super::sup::menu_event(&ev, &mut keys), None);
        }
        assert_eq!(keys, [0, 0x48, 0, 0x50, 13]);
    }

    /// Ledger row d057aca:ja1front:693: the Control Panel moves the mouse back only out of its box and with focus.
    #[test]
    fn control_panel_mouse_hold() {
        let focus = sdl2::sys::SDL_WindowFlags::SDL_WINDOW_INPUT_FOCUS as u32;
        assert!(super::sup::panel_warps((10, 10), (5, 10), focus));
        assert!(!super::sup::panel_warps((10, 10), (10, 10), focus));
        assert!(!super::sup::panel_warps((10, 10), (5, 10), 0));
    }

    /// Ledger row d057aca:ja1front:977: the end of a balloon shows the pointer again only on the drawn tactical screen.
    #[test]
    fn balloon_end_pointer_needs_the_drawn_screen() {
        assert!(!super::sup::tactical_ready(0));
        assert!(super::sup::tactical_ready(1));
        assert!(ja1front::pointer::mouse_redraw(true, 0, super::sup::tactical_ready(0)));
        assert!(!ja1front::pointer::mouse_redraw(true, 0, super::sup::tactical_ready(1)));
    }

    /// Ledger row d057aca:ja1front:2182: the keypad Enter gives the BIOS Enter byte 13, as the main Enter key.
    #[test]
    fn keypad_enter_is_enter() {
        use sdl2::keyboard::{Keycode, Mod};
        assert_eq!(super::sup::dos_key_of(Keycode::KpEnter, Mod::NOMOD).map(|k| k.0), Some(13));
        assert_eq!(super::sup::dos_key_of(Keycode::KpEnter, Mod::NOMOD), super::sup::dos_key_of(Keycode::Return, Mod::NOMOD));
    }

    /// Ledger rows 0b4d529:ja1front:964/968/1002/2060/2062/2092/1964/926/1540: small rules of the balloon wait,
    /// the day-end buttons, the speech button-up wait and a check aid (panel.md "Speech balloon", "Face animation").
    #[test]
    fn the_balloon_and_button_rules() {
        use std::time::Duration;
        assert!(super::sup::weapon_text_frame(4) && !super::sup::weapon_text_frame(3) && !super::sup::weapon_text_frame(0));
        let ms = |v| Duration::from_millis(v);
        assert!(super::sup::balloon_waits(true, ms(900), 500) && super::sup::balloon_waits(false, ms(400), 500));
        assert!(!super::sup::balloon_waits(false, ms(500), 500));
        assert!(super::sup::right_undoes_move(true, true));
        assert!(!super::sup::right_undoes_move(true, false) && !super::sup::right_undoes_move(false, true));
        assert!(super::sup::has_voice(1) && !super::sup::has_voice(0));
        assert!(super::sup::voice_plays(true, ms(1100), 1000) && !super::sup::voice_plays(true, ms(1200), 1000));
        assert!(!super::sup::voice_plays(false, ms(0), 1000));
        assert_eq!((super::sup::button_bits(0, true, false), super::sup::button_bits(0, false, true), super::sup::button_bits(1, false, true)), (1, 2, 3));
        assert_eq!(super::sup::button_bits(0, false, false), 0);
        // Ledger row 0b4d529:ja1front:1967: a press that is still held counts once (bit 1 stays set).
        assert_eq!((super::sup::button_bits(1, true, false), super::sup::button_bits(3, true, true)), (1, 3));
        assert!(super::sup::wanted_buttons_up(true, false, false, true) && super::sup::wanted_buttons_up(false, true, true, false));
        assert!(!super::sup::wanted_buttons_up(true, true, false, true) && !super::sup::wanted_buttons_up(true, true, true, false));
        assert!(super::sup::wanted_buttons_up(true, true, false, false));
        assert!(super::sup::turn_sight_aid(true, true) && !super::sup::turn_sight_aid(true, false) && !super::sup::turn_sight_aid(false, true));
    }

    /// Ledger row 0b4d529:ja1front:2152: the four arrow keys give their BIOS scan codes (Up 0x48, Left 0x4B,
    /// Right 0x4D, Down 0x50; TacticalKeyHandler scrolls the view by them, the original reads INT 16h scan codes).
    #[test]
    fn the_arrow_keys_give_their_bios_scan_codes() {
        use sdl2::keyboard::{Keycode, Mod};
        for (k, scan) in [(Keycode::Up, 0x48), (Keycode::Left, 0x4B), (Keycode::Right, 0x4D), (Keycode::Down, 0x50)] {
            let want = ja1front::tactkeys::dos_key(k.into_i32(), 0, scan, false, false, false);
            assert!(want.is_some(), "{k:?}");
            assert_eq!(super::sup::dos_key_of(k, Mod::NOMOD), want, "{k:?}");
            assert_ne!(super::sup::dos_key_of(k, Mod::NOMOD), ja1front::tactkeys::dos_key(k.into_i32(), 0, 0, false, false, false), "{k:?}");
        }
    }

    #[test]
    fn office_keys() {
        use super::sup::{office_key, OfficeKey};
        use sdl2::keyboard::{Keycode, Mod};
        assert_eq!(office_key(Some(Keycode::V), Mod::NOMOD, false), OfficeKey::V);
        assert_eq!(office_key(Some(Keycode::Q), Mod::NOMOD, true), OfficeKey::V);
        assert_eq!(office_key(Some(Keycode::Q), Mod::NOMOD, false), OfficeKey::None);
        assert_eq!(office_key(Some(Keycode::X), Mod::LALTMOD, false), OfficeKey::Exit);
        assert_eq!(office_key(Some(Keycode::X), Mod::NOMOD, false), OfficeKey::None);
    }
    /// Ledger rows c2aea50:ja1front:1191/1192: while an aim or a confirm is open, Escape answers it and other keys do
    /// nothing; else keys go to TacticalKeyHandler, but not after the sector is left.
    #[test]
    fn keys_wait_while_an_aim_is_open() {
        use super::sup::{key_way, KeyWay};
        assert_eq!(key_way(true, false, true), KeyWay::Escape);
        assert_eq!(key_way(true, true, false), KeyWay::Escape);
        assert_eq!(key_way(false, false, true), KeyWay::Swallow);
        assert_eq!(key_way(false, false, false), KeyWay::Tactical);
        assert_eq!(key_way(true, false, false), KeyWay::Tactical);
        assert_eq!(key_way(false, true, false), KeyWay::Other);
    }
    /// Ledger row c2aea50:ja1front:1215: key N answers No to a question box on the island map.
    #[test]
    fn key_n_answers_no_on_the_map() {
        use sdl2::keyboard::Keycode;
        assert_eq!(super::sup::map_key_byte(Keycode::N), b'N');
        assert_eq!(ja1front::question::key_answer(super::sup::map_key_byte(Keycode::N)), Some(false));
        assert_eq!(ja1front::question::key_answer(super::sup::map_key_byte(Keycode::Y)), Some(true));
        assert_eq!(super::sup::map_key_byte(Keycode::Q), 0);
        // Extra X08 ARROWS: the arrows are key 0 with the extra off, the assignment screen's arrow bytes with it on.
        ja1logic::fanfix::extra_set(0);
        assert_eq!(super::sup::map_key_byte(Keycode::Left), 0);
        ja1logic::fanfix::extra_set(1 << 7);
        assert_eq!(super::sup::map_key_byte(Keycode::Down), ja1front::assign::KEY_DOWN);
        assert_eq!(ja1front::assign::arrow_button(super::sup::map_key_byte(Keycode::Left)), Some(0));
        ja1logic::fanfix::extra_set(0);
    }

    /// Ledger row c2aea50:ja1front:2014: the DOS mouse button mask, bit 1 left and bit 2 right (KeyOrClick? 0x67E44
    /// tests 0x229CF4 & 1 and & 2); other buttons count as none.
    #[test]
    fn the_right_button_is_dos_bit_2() {
        use sdl2::mouse::MouseButton;
        assert_eq!(super::sup::dos_button(MouseButton::Left), 1);
        assert_eq!(super::sup::dos_button(MouseButton::Right), 2);
        assert_eq!(super::sup::dos_button(MouseButton::Middle), 0);
    }
}

#[cfg(test)]
mod card_tests {
    use super::sup::{CanvasCard, Outside};

    /// Plan D part 2: the card maps a canvas pixel to its frame rect; outside it clamps (Control Panel) or gives no
    /// frame pixel (help card, question box); off the canvas the clamp card gives its top left.
    #[test]
    fn a_card_maps_canvas_pixels_to_its_frame_rect() {
        let panel = CanvasCard { at: (100, 50, 60, 40), org: (8, 20), out: Outside::Edge };
        let help = CanvasCard { out: Outside::Off, ..panel };
        let menu = CanvasCard { out: Outside::Canvas, ..panel };
        for c in [panel, help, menu] {
            assert_eq!(c.frame_pixel(Some((100, 50))), Some((8, 20)));
            assert_eq!(c.frame_pixel(Some((159, 89))), Some((67, 59)));
            assert_eq!(c.frame_pixel(Some((130, 70))), Some((38, 40)));
        }
        assert_eq!(panel.frame_pixel(Some((99, 70))), Some((8, 40)));
        assert_eq!(panel.frame_pixel(Some((160, 90))), Some((67, 59)));
        assert_eq!(panel.frame_pixel(None), Some((8, 20)));
        assert_eq!(help.frame_pixel(Some((99, 70))), Some((-1, -1)));
        assert_eq!(help.frame_pixel(Some((130, 90))), Some((-1, -1)));
        assert_eq!(help.frame_pixel(None), Some((-1, -1)));
        assert_eq!(menu.frame_pixel(Some((99, 70))), None);
        assert_eq!(menu.frame_pixel(Some((160, 50))), None);
        assert_eq!(menu.frame_pixel(None), None);
    }
}

#[cfg(test)]
mod show_tests {
    /// Plan D part 1 (#98 Insert #15658): `blit()` shows no canvas by itself, and the 320 x 200 screens that use the
    /// floating window (`blit` / `Show::Window`) are a closed set. A tactical picture (the frame, a modal loop over
    /// it) uses `blit_canvas`; a new plain `blit` call must get a row here with its reason.
    const GUI_SOURCES: &[(&str, &str)] = &[
        ("app/gfx.rs", include_str!("gfx.rs")),
        ("app/modals.rs", include_str!("modals.rs")),
        ("app/balloons.rs", include_str!("balloons.rs")),
        ("app/hosts.rs", include_str!("hosts.rs")),
        ("app/keys.rs", include_str!("keys.rs")),
        ("app/play_state.rs", include_str!("play_state.rs")),
        ("app/play_events.rs", include_str!("play_events.rs")),
        ("app/play_modals.rs", include_str!("play_modals.rs")),
        ("app/play_day.rs", include_str!("play_day.rs")),
        ("app/play_map.rs", include_str!("play_map.rs")),
        ("app/play_step.rs", include_str!("play_step.rs")),
        ("app/play_render.rs", include_str!("play_render.rs")),
        ("main.rs", include_str!("../main.rs")),
    ];

    fn normalize_top(line: &str) -> String {
        let s = line.strip_prefix("pub(crate) ").or_else(|| line.strip_prefix("pub ")).unwrap_or(line);
        s.split(['(', '{', '<']).next().unwrap().trim().to_string()
    }

    #[test]
    fn all_app_gui_modules_are_listed() {
        let app_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/app");
        let mut app_files: Vec<String> = std::fs::read_dir(&app_dir).unwrap()
            .filter_map(|e| {
                let p = e.ok()?.path();
                let name = p.file_name()?.to_str()?.to_string();
                (p.extension().is_some_and(|x| x == "rs")
                    && !matches!(name.as_str(), "mod.rs" | "tests.rs" | "script.rs"))
                    .then_some(format!("app/{name}"))
            })
            .collect();
        app_files.sort();
        let mut listed: Vec<String> = GUI_SOURCES.iter()
            .filter(|(n, _)| n.starts_with("app/"))
            .map(|(n, _)| (*n).to_string())
            .collect();
        listed.sort();
        assert_eq!(app_files, listed, "every GUI module in src/app/ must be checked by show_tests");
    }

    #[test]
    fn plain_blits_are_the_floating_window_screens() {
        let gfx_src = include_str!("gfx.rs");
        let body = gfx_src.split("\npub(crate) fn blit(").nth(1).expect("fn blit").split("\n}\n").next().unwrap();
        assert!(!body.contains("wide_blit"), "blit() shows the canvas by itself");
        // Top item (fn or impl at column 0) -> count of plain `blit(` calls, with the reason.
        let want: &[(&str, usize)] = &[
            ("fn raise_loop", 1),                                   // salary box over the morning's island map
            ("fn micky_loop", 1),                                   // the gun dealer over the morning's island map
            ("impl ja1front::confirm::Host for WinConfirm", 1),     // confirm box over the island map
            ("fn blit_on", 1),                 // the dispatcher: after `frame::wide_blit` for Show::Canvas
            ("fn menu_loop", 2),               // main menu (no tactical screen)
            ("fn play_day", 5),                // payroll + pay dialog (map), xp count + level box, office
            ("fn play_map", 2),                // map desk, island map
            ("impl ja1front::invscreen::InvInput for WinInput", 1), // inventory (Insert #15658 part 1)
            ("impl ja1front::eod::EodSink for WinEod", 1),           // end of day / sunrise pictures
            ("impl WinSab", 1),                                     // films
            ("impl ja1front::sab::SabIo for WinSab", 1),            // films (wait)
            ("impl DayEndWin", 1),                                  // day-end screen
            ("impl ja1front::dayend::Host for DayEndWin", 2),       // day-end screen (say again, text switch)
        ];
        let mut got: Vec<(String, usize)> = Vec::new();
        for &(_, src) in GUI_SOURCES {
            let mut top = String::new();
            for line in src.lines() {
                if line.starts_with("fn ") || line.starts_with("pub fn ") || line.starts_with("pub(crate) fn ") || line.starts_with("impl") {
                    top = normalize_top(line);
                }
                let t = line.trim_start();
                if t.starts_with("//") || t.starts_with("fn blit(") || t.starts_with("pub(crate) fn blit(") || t.starts_with("pub fn blit(") {
                    continue;
                }
                let plain = line.match_indices("blit(").filter(|(i, _)| {
                    let b = line.as_bytes();
                    *i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_' || b[i - 1] == b':' || b[i - 1] == b'"')
                }).count();
                if plain > 0 {
                    match got.iter_mut().find(|(k, _)| *k == top) {
                        Some((_, n)) => *n += plain,
                        None => got.push((top.clone(), plain)),
                    }
                }
            }
        }
        got.sort();
        let mut want: Vec<(String, usize)> = want.iter().map(|&(k, n)| (k.to_string(), n)).collect();
        want.sort();
        assert_eq!(got, want, "plain blit calls (floating window) changed: a tactical picture uses blit_canvas");
    }

    /// Plan D part 2 (#98 Insert #15658, the closed set): every canvas picture (`blit_canvas`, `Show::Canvas`) of a
    /// tactical modal loop goes through a canvas card (a card call in the 20 lines before it), or has a `// canvas:`
    /// line above it with its reason: `frame` (the tactical frame itself), `fade` (a fade of the frame) or `todo` (a
    /// box not moved to a card yet). A new canvas picture with neither fails here; moving a box to a card changes the
    /// list.
    #[test]
    fn canvas_pictures_are_cards_or_listed() {
        let mut cards = 0usize;
        let mut got: Vec<(String, String)> = Vec::new();
        for &(_, src) in GUI_SOURCES {
            let lines: Vec<&str> = src.lines().collect();
            let mut top = String::new();
            for (i, line) in lines.iter().enumerate() {
                if line.starts_with("fn ") || line.starts_with("pub fn ") || line.starts_with("pub(crate) fn ") || line.starts_with("impl") {
                    top = normalize_top(line);
                }
                let t = line.trim_start();
                if t.starts_with("//") || !(t.contains("blit_canvas(") || t.contains("Show::Canvas")) || top == "fn blit_canvas"
                    || top == "fn blit_on" || t.starts_with("fn ") || t.starts_with("pub(crate) fn ") || t.starts_with("pub fn ") {
                    continue;
                }
            if let Some(r) = lines[i.saturating_sub(3)..i].iter().rev().find_map(|l| l.trim_start().strip_prefix("// canvas: ")) {
                got.push((top.clone(), r.to_string()));
                continue;
            }
            let back = &lines[i.saturating_sub(20)..=i];
            assert!(back.iter().any(|l| l.contains("add_wide_card(") || l.contains("balloon_on_canvas(") || l.contains("add_wide_clear_card(")
                                        || l.contains("add_wide_dark_card(") || l.contains("msgbox_on(")
                                        || l.contains("battlebox_on(")),
                    "a canvas picture with no card and no `// canvas:` reason: line {} in {}", i + 1, top);
                cards += 1;
            }
        }
        let want: &[(&str, &str)] = &[
            ("fn anim_popups_show", "frame (anim popup end)"),
            ("fn door_films_show", "frame (door film: on the wide map through set_wide_view_window)"),
            ("fn window_slides", "frame (view slide: the wide source's shown view moves with it, move_wide_view)"),
            ("fn install_host_callbacks", "fade (frame)"),
            ("fn play_modals", "fade (frame)"),
            ("fn play_modals", "fade (frame)"),
            ("fn play_modals", "fade (frame)"),
            ("fn play_modals", "fade (frame)"),            // #91: a kept set from the restore list
            ("fn play_map", "fade (frame)"),
            ("fn play_map", "fade (frame)"),
            ("fn play_map", "fade (frame)"),
            ("fn play_step", "frame (death morph)"),
            ("fn play_step", "frame (tile popup: on the wide map through set_wide_view_window)"),
            ("fn play_step", "frame (turn wipe: the wide source's shown view through set_wide_view_pic)"),
            ("fn play_render", "fade (frame)"),            // Insert #15732 B20: the fade in that waited for the frame
            ("fn play_render", "frame (tactical)"),
        ];
        let want: Vec<(String, String)> = want.iter().map(|&(k, r)| (k.to_string(), r.to_string())).collect();
        assert_eq!(got, want, "canvas pictures without a card changed");
        // control panel (2), help card (2), question box, restore list, message box (3), say again, trav popup, menu list, battle box, debug page, anim popup,
        // merc balloon (2: show + face box), guide subtitle box in a sector (Show::Canvas)
        assert_eq!(cards, 19, "canvas pictures through a card");
    }

    #[test]
    fn no_sdl_expect_in_gui_sources() {
        let mut files: Vec<(&str, &str)> = GUI_SOURCES.to_vec();
        files.push(("frame.rs", include_str!("../frame.rs")));
        files.push(("setupwin.rs", include_str!("../setupwin.rs")));
        let mut got: Vec<(String, String)> = Vec::new();
        for (name, src) in files {
            let mut in_test = false;
            let mut seen_brace = false;
            let mut depth: i32 = 0;
            for line in src.lines() {
                let t = line.trim_start();
                if !in_test && (t.starts_with("#[cfg(test)]") || t.starts_with("#[cfg(all(test")) {
                    in_test = true;
                    seen_brace = false;
                    depth = 0;
                }
                if in_test {
                    let mut chars = line.chars().peekable();
                    let mut in_str = false;
                    while let Some(c) = chars.next() {
                        if in_str {
                            if c == '\\' {
                                chars.next();
                            } else if c == '"' {
                                in_str = false;
                            }
                            continue;
                        }
                        if c == '/' && chars.peek() == Some(&'/') {
                            break;
                        }
                        match c {
                            '"' => in_str = true,
                            '{' => {
                                seen_brace = true;
                                depth += 1;
                            }
                            '}' => depth -= 1,
                            _ => {}
                        }
                    }
                    if seen_brace && depth <= 0 {
                        in_test = false;
                    }
                    continue;
                }
                if t.starts_with("//") {
                    continue;
                }
                let mut rest = line;
                while let Some(pos) = rest.find(".expect(") {
                    let after = &rest[pos + ".expect(".len()..];
                    let arg = after.split(')').next().unwrap_or(after).trim();
                    got.push((name.to_string(), arg.to_string()));
                    rest = after;
                }
            }
        }
        got.sort();
        let mut want: Vec<(String, String)> = [
            ("app/gfx.rs", "\"JA1_FRAMES write\""),
            ("app/gfx.rs", "\"JA1_FRAMES write\""),
            ("app/play_day.rs", "\"open list\""),
        ]
        .into_iter()
        .map(|(f, a)| (f.to_string(), a.to_string()))
        .collect();
        want.sort();
        assert_eq!(got, want, "new .expect() in GUI production code; log SDL errors instead");
    }
}

#[cfg(test)]
mod save_dir_tests {
    /// Section 10: the day saves go beside the loaded save, as the original writes them into its game folder (the
    /// folder it loads from); `JA1_SAVE_DIR` names another folder, and the play script with no folder writes none.
    #[test]
    fn the_day_saves_go_beside_the_loaded_save() {
        use std::path::{Path, PathBuf};
        let beside = Path::new("games").join("week1");
        let save = beside.join("DAY.SAV");
        assert_eq!(super::sup::save_dir_of(None, save.to_str()), Some(beside.clone()));
        assert_eq!(super::sup::save_dir_of(Some(String::new()), save.to_str()), Some(beside));
        assert_eq!(super::sup::save_dir_of(None, Some("DAY.SAV")), Some(PathBuf::from(".")));
        assert_eq!(super::sup::save_dir_of(Some("other".into()), save.to_str()), Some(PathBuf::from("other")));
        assert_eq!(super::sup::save_dir_of(None, None), None);
        assert_eq!(super::sup::save_dir_of(Some("other".into()), None), Some(PathBuf::from("other")));
    }
}

/// The window bodies of the films and the day-end screen on SDL's dummy video driver (no desktop needed).
#[cfg(all(test, feature = "gui"))]
mod sdl_window_tests {
    use super::sup::{ButtonRead, DayEndWin, Frame, WinSab, SH, SW};
    use sdl2::pixels::PixelFormatEnum;
    use ja1front::dostime::Instant;
    static SDL_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn files() -> Option<(String, String)> {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
        let (iso, exe) = (format!("{}/rom/JA1.gog", root), format!("{}/build/game113b/JA.EXE", root));
        (std::path::Path::new(&iso).exists() && std::path::Path::new(&exe).exists()).then_some((iso, exe))
    }

    fn with_window(f: impl FnOnce(&mut Frame, &mut sdl2::render::Texture<'static>, &mut sdl2::EventPump)) {
        let _g = SDL_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // Override: the test env sets SDL_VIDEODRIVER=x11 (Insert #15582), which beats a normal hint.
        sdl2::hint::set_with_priority("SDL_VIDEODRIVER", "dummy", &sdl2::hint::Hint::Override);
        let sdl = sdl2::init().expect("sdl");
        let video = sdl.video().expect("video");
        let mut cv = Frame::new(video.window("test", SW, SH).hidden(), SW, SH).expect("frame");
        let tc: &'static sdl2::render::TextureCreator<_> = Box::leak(Box::new(cv.texture_creator()));
        let mut tex = tc.create_texture_streaming(PixelFormatEnum::RGB24, SW, SH).expect("texture");
        let mut ev = sdl.event_pump().expect("events");
        f(&mut cv, &mut tex, &mut ev);
    }

    /// The colour in the middle of the window.
    fn middle(cv: &Frame) -> [u8; 3] {
        let (w, h) = cv.window().size();
        let px = cv.read_pixels(None, PixelFormatEnum::RGB24).expect("pixels");
        let at = ((h / 2) * w + w / 2) as usize * 3;
        [px[at], px[at + 1], px[at + 2]]
    }

    /// SDL starts on one thread only, so one test holds both window bodies.
    #[test]
    fn window_bodies_on_the_dummy_driver() {
        a_film_shows_its_frames_plays_its_effects_and_stops_its_theme();
        the_day_end_screen_shows_its_picture();
        the_end_show_fades_loads_effects_and_speaks();
        the_film_shows_draw_subtitles_by_the_option_and_captions();
        the_speech_waits_hold_until_the_buttons_are_up();
        a_closed_window_ends_the_pay_balloon();
        a_cut_voice_is_silent();
        let _g = SDL_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        sdl2::hint::set_with_priority("SDL_VIDEODRIVER", "dummy", &sdl2::hint::Hint::Override);
        let sdl = sdl2::init().expect("sdl");
        super::sup::frame::dos_draw_tests::the_pointer_is_drawn_into_the_picture(&sdl.video().expect("video"));
        drop(_g);
        the_day_end_poll_sees_a_key_or_a_press();
    }

    /// Ledger row 0b4d529:ja1front:1744 (eod.rs, the end-of-day waits end on a key or a button press,
    /// KeyOrClick 0x67E44): the window's poll is false with no input and true after a key or a press.
    fn the_day_end_poll_sees_a_key_or_a_press() {
        use ja1front::eod::EodSink;
        use sdl2::event::Event;
        use sdl2::keyboard::{Keycode, Mod, Scancode};
        with_window(|cv, tex, ev| {
            let es = sdl2::init().expect("sdl").event().expect("events");
            let mut sink = super::sup::WinEod { canvas: cv, tex, events: ev, last: Instant::now(), audio: std::ptr::null(), clock: None,
                                           keys: Default::default() };
            while sink.poll() {}
            assert!(!sink.poll(), "no input");
            assert!(!sink.has_audio());
            sink.audio = std::ptr::NonNull::dangling().as_ptr(); // only its null test is read
            assert!(sink.has_audio());
            sink.audio = std::ptr::null();
            es.push_event(Event::KeyDown { timestamp: 0, window_id: 0, keycode: Some(Keycode::A), scancode: Some(Scancode::A),
                                           keymod: Mod::NOMOD, repeat: false }).expect("push");
            assert!(sink.poll(), "a key");
            assert!(!sink.poll(), "the key counts once");
            es.push_event(Event::MouseButtonDown { timestamp: 0, window_id: 0, which: 0, mouse_btn: sdl2::mouse::MouseButton::Left,
                                                   clicks: 1, x: 10, y: 10 }).expect("push");
            assert!(sink.poll(), "a press");
        });
    }

    /// Insert #17281 part 5: the window closes while a merc speaks about his pay: the balloon says so (the program ends).
    fn a_closed_window_ends_the_pay_balloon() {
        let Some((iso, exe)) = files() else { return };
        with_window(|cv, tex, ev| {
            let es = sdl2::init().expect("sdl").event().expect("events");
            es.push_event(sdl2::event::Event::Quit { timestamp: 0 }).expect("push");
            let base = vec![0u8; (SW * SH) as usize];
            assert!(!super::sup::pay_balloon(&iso, &exe, 0, 11, 28, b"X", false, true, &base, &[0; 768], cv, tex, ev));
        });
    }

    /// Insert #17281 part 5: a key or a click at the end of a speech wait stops the voice.
    fn a_cut_voice_is_silent() {
        let Some((iso, exe)) = files() else { return };
        let mut s = ja1front::sound::Sound::with_files(&iso, &exe);
        s.cat_quote("PST", 28, 0);
        assert!(s.speaking());
        super::sup::voice_cut(&mut s);
        assert!(!s.speaking());
    }

    /// Held buttons for the button-up wait: one (left, right) state per read, then both up.
    struct Held(Vec<(bool, bool)>, usize);
    impl ButtonRead for Held {
        fn buttons(&mut self) -> (bool, bool, i32, i32) {
            self.1 += 1;
            let (l, r) = if self.0.is_empty() { (false, false) } else { self.0.remove(0) };
            (l, r, 0, 0)
        }
    }

    /// Ledger row 0b4d529:ja1front:924 (WaitLeftUp 0x67C54 / WaitRightUp 0x67C68 of the speech roads, live #31
    /// comment 11937): the wait goes on while a button that it waits for is down, the timer ticks in it, and it gives
    /// its time (at least 1 ms); with the buttons up it gives 0 at once. A right button held in a left-only wait does
    /// not hold it.
    fn the_speech_waits_hold_until_the_buttons_are_up() {
        with_window(|cv, _tex, _ev| {
            let mut ticks = 0;
            let mut h = Held(vec![(true, false), (true, true), (false, true)], 0);
            let ms = super::sup::speech_buttons_up(cv, &mut h, true, true, |_| ticks += 1);
            assert!(ms >= 1 && ticks == 3 && h.1 == 4, "held 3 reads: ms {ms}, ticks {ticks}, reads {}", h.1);
            let (mut ticks, mut h) = (0, Held(vec![], 0));
            assert_eq!(super::sup::speech_buttons_up(cv, &mut h, true, true, |_| ticks += 1), 0);
            assert_eq!((ticks, h.1), (0, 1));
            let mut h = Held(vec![(false, true)], 0);
            assert_eq!(super::sup::speech_buttons_up(cv, &mut h, true, false, |_| {}), 0, "the right button held a left-only wait");
        });
    }

    /// Ledger row 0b4d529:ja1front:17097 (ending.md op 29, op 30): the window's film shows give op 29 the Subtitles
    /// option: off, a quote below 77 draws no text; on, it draws INTQUOTE's text in rows 152 and below; quote 79 (the
    /// win sequence) draws with the option off. Op 30 draws the intro caption "Metavira Island" at y 85.
    fn the_film_shows_draw_subtitles_by_the_option_and_captions() {
        let Some((iso, exe)) = files() else { return };
        with_window(|cv, tex, ev| {
            let dir = std::path::Path::new(&exe).parent().unwrap().to_path_buf();
            let mut io = WinSab { canvas: cv, tex, events: ev, dir, iso: iso.clone(), t0: Instant::now(), quit: false, subtitles: false };
            let drawn = |io: &mut WinSab, q: i32| {
                let mut s = ja1front::sab::Sab::default();
                s.screen = vec![0u8; (SW * SH) as usize];
                s.subtitle(io, q, 127, 25);
                let rows: Vec<usize> = (0..SH as usize).filter(|y| s.screen[y * SW as usize..(y + 1) * SW as usize].iter().any(|&b| b != 0)).collect();
                (rows.first().copied(), rows.len())
            };
            assert_eq!(drawn(&mut io, 38), (None, 0), "a quote below 77 drew text with the Subtitles option off");
            let (first, n) = drawn(&mut io, 79);
            assert!(first.is_some_and(|y| y >= 152) && n > 0, "quote 79 drew no text in rows 152..: {:?}", (first, n));
            io.subtitles = true;
            let (first, n) = drawn(&mut io, 38);
            assert!(first.is_some_and(|y| y >= 152) && n > 0, "quote 38 drew no text with the option on: {:?}", (first, n));
            use ja1front::sab::SabIo;
            let mut screen = vec![0u8; (SW * SH) as usize];
            io.draw_caption(&mut screen, b"Metavira Island", 85);
            let rows: Vec<usize> = (0..SH as usize).filter(|y| screen[y * SW as usize..(y + 1) * SW as usize].iter().any(|&b| b != 0)).collect();
            assert!(rows.first().is_some_and(|&y| (80..=90).contains(&y)), "the caption rows: {:?}", rows.first());
        });
    }

    /// Ledger rows c2aea50:ja1front:2064/2128/2130: a film frame shows its screen in its DAC colours (6-bit values
    /// scaled to 8 bits), the film's effect slot plays on the screen sound, and the end of a film stops the theme.
    fn a_film_shows_its_frames_plays_its_effects_and_stops_its_theme() {
        use ja1front::sab::SabIo;
        let Some((iso, exe)) = files() else { return };
        with_window(|cv, tex, ev| {
            let dir = std::path::Path::new(&exe).parent().unwrap().to_path_buf();
            let mut io = WinSab { canvas: cv, tex, events: ev, dir, iso: iso.clone(), t0: Instant::now(), quit: false, subtitles: false };
            let mut dac = [0u8; 1024];
            dac[4 * 7..4 * 7 + 3].copy_from_slice(&[63, 32, 0]);
            io.show(&vec![7u8; (SW * SH) as usize], &dac);
            assert_eq!(middle(io.canvas), [255, 130, 0]);
            // Effect slot 3 holds one second of sound: the film's sfx call starts it on the screen sound.
            ja1front::sound::screen(|s| {
                *s = ja1front::sound::Sound::default();
                s.set_effect(3, "test", Some(&vec![128u8; 22050]));
            });
            io.sfx_play(3, 22050, 100, 1);
            assert!(ja1front::sound::screen(|s| s.effects_playing()) > 0, "the effect did not start");
            ja1front::sound::screen(|s| *s = ja1front::sound::Sound::default());
            ja1front::music::set_exe(&exe);
            ja1front::music::screen("INTRO", 1);
            assert_eq!(ja1front::music::with(|m| m.playing()), 1);
            io.music_end();
            assert_eq!(ja1front::music::with(|m| m.playing()), -1);
        });
    }

    /// Ledger rows d057aca:ja1front:1884/1886/1914/1916/1917: a fade of the end show (ops 24 / 25) shows each level
    /// and ends on its last level (here the full palette); the effect a SAB script loads goes into its slot of the
    /// screen sound; its voice plays on the screen sound and `speaking` reports it (false when nothing speaks).
    fn the_end_show_fades_loads_effects_and_speaks() {
        use ja1front::sab::SabIo;
        let Some((iso, exe)) = files() else { return };
        with_window(|cv, tex, ev| {
            let dir = std::path::Path::new(&exe).parent().unwrap().to_path_buf();
            let mut io = WinSab { canvas: cv, tex, events: ev, dir, iso: iso.clone(), t0: Instant::now(), quit: false, subtitles: false };
            io.show(&vec![0u8; (SW * SH) as usize], &[0u8; 1024]);
            assert_eq!(middle(io.canvas), [0, 0, 0]);
            let mut s = ja1front::sab::Sab::default();
            s.screen = vec![7u8; (SW * SH) as usize];
            let mut pal = [0u8; 1024];
            pal[4 * 7..4 * 7 + 3].copy_from_slice(&[63, 32, 0]);
            io.fade(&mut s, pal, 4, 0, 256);
            assert_eq!(&s.dac[4 * 7..4 * 7 + 3], &[63, 32, 0], "the fade did not end on the full palette");
            assert_eq!(middle(io.canvas), [255, 130, 0], "the fade did not show its last level");
            // Ledger row 0b4d529:ja1front:1862 (ending.md, the credits wait for the VGA retrace): one retrace
            // shows the screen and lasts one 1/70 s frame.
            io.show(&vec![0u8; (SW * SH) as usize], &[0u8; 1024]);
            let t = Instant::now();
            io.retrace(&s);
            assert!(t.elapsed().as_micros() >= 1_000_000 / 70, "a retrace shorter than 1/70 s");
            assert_eq!(middle(io.canvas), [255, 130, 0], "the retrace did not show the screen");
            ja1front::sound::screen(|s| *s = ja1front::sound::Sound::default());
            assert!(!io.speaking(), "speaking with no voice");
            io.sfx_load("TEST", 3, Some(&vec![128u8; 22050]));
            io.sfx_play(3, 22050, 100, 1);
            assert!(ja1front::sound::screen(|s| s.effects_playing()) > 0, "the loaded effect did not play");
            io.speech(22050, 100, &vec![128u8; 22050]);
            assert!(io.speaking(), "the voice did not start");
            ja1front::sound::screen(|s| *s = ja1front::sound::Sound::default());
        });
    }

    /// Ledger row c2aea50:ja1front:2196: the day-end screen shows its picture in its palette.
    fn the_day_end_screen_shows_its_picture() {
        let Some((iso, exe)) = files() else { return };
        let mut w = ja1front::world::World::new_game(&iso, &exe, 1, 1).expect("new game");
        let mut map = ja1front::mapui::MapUi::new(&iso, &exe, 1);
        with_window(|cv, tx, ev| {
            let mut pal = [0u8; 768];
            pal[3 * 9..3 * 9 + 3].copy_from_slice(&[10, 200, 30]);
            let mut host = DayEndWin { question: None, cv, tx, ev, map: &mut map, w: &mut w, s: vec![9u8; (SW * SH) as usize], pal,
                                       iso: &iso, exe: &exe, b: 0, at: (0, 0), buttons: 0, keys: Default::default(),
                                       tip: Default::default() };
            host.show();
            assert_eq!(middle(host.cv), [10, 200, 30]);
        });
    }
}
