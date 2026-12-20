use std::time::Duration;

use sdl2::keyboard::Keycode;

use crate::frame;

/// The DOS key bytes of an SDL key (tactkeys::dos_key).
#[cfg(feature = "gui")]
pub(crate) fn dos_key_of(k: Keycode, m: sdl2::keyboard::Mod) -> Option<(u8, u8)> {
    use sdl2::keyboard::Mod;
    if k == Keycode::F24 {
        return Some((frame::CTRL_LETTER.load(std::sync::atomic::Ordering::Relaxed), 0));
    }
    let alt = m.intersects(Mod::LALTMOD | Mod::RALTMOD);
    let ctrl = m.intersects(Mod::LCTRLMOD | Mod::RCTRLMOD);
    let shift = m.intersects(Mod::LSHIFTMOD | Mod::RSHIFTMOD);
    const F: [Keycode; 10] = [Keycode::F1, Keycode::F2, Keycode::F3, Keycode::F4, Keycode::F5, Keycode::F6, Keycode::F7,
                              Keycode::F8, Keycode::F9, Keycode::F10];
    let f = F.iter().position(|&x| x == k).map_or(0, |i| i as u8 + 1);
    let scan = match k {
        Keycode::F11 => 0x85,
        Keycode::F12 => 0x86,
        Keycode::Up => 0x48,
        Keycode::Left => 0x4B,
        Keycode::Right => 0x4D,
        Keycode::Down => 0x50,
        Keycode::PageUp => 0x49,
        Keycode::PageDown => 0x51,
        Keycode::Insert => 0x52,
        Keycode::Home => 0x47,
        Keycode::End => 0x4F,
        Keycode::Delete => 0x53,
        _ => 0,
    };
    let key = match k {
        Keycode::KpEnter => 13,
        Keycode::KpPlus => b'+' as i32,
        Keycode::KpMinus => b'-' as i32,
        Keycode::KpPeriod => b'.' as i32,
        _ => k.into_i32(),
    };
    ja1front::tactkeys::dos_key(key, f, scan, alt, ctrl, shift)
}

/// The state that the key arms of TacticalKeyHandler read.
#[cfg(feature = "gui")]
pub(crate) fn window_gates(w: &ja1front::world::World, paused: bool, quick_file: bool) -> ja1front::tactkeys::Gates {
    ja1front::tactkeys::gates_of(w, paused, quick_file)
}

/// A held strip press, the stat keys or the switch box stop the game (no turns, no animation, no other input)
/// until the button is up.
/// panel.md "Speech balloon" step 7: the weapon text shows over the face in frame 4 of the balloon only.
#[cfg(feature = "gui")]
pub(crate) fn weapon_text_frame(n: usize) -> bool {
    n == 4
}
/// The balloon wait goes on while the face-and-voice rules run, or until the text time `ms` passed.
#[cfg(feature = "gui")]
pub(crate) fn balloon_waits(rules: bool, elapsed: Duration, ms: u64) -> bool {
    rules || elapsed < Duration::from_millis(ms)
}
/// Byte 0x92F65 (the right button in the wait) takes the balloon's view move back only for a message whose move
/// the right button skips.
#[cfg(feature = "gui")]
pub(crate) fn right_undoes_move(right: bool, skips: bool) -> bool {
    right && skips
}
/// A balloon frame has a voice when the screen sound has speech time left.
#[cfg(feature = "gui")]
pub(crate) fn has_voice(voice_ms: u64) -> bool {
    voice_ms > 0
}
/// The voice plays while the screen sound speaks, at most the voice's own length + 200 ms after the frame shows.
#[cfg(feature = "gui")]
pub(crate) fn voice_plays(speaking: bool, elapsed: Duration, voice_ms: u64) -> bool {
    speaking && elapsed < Duration::from_millis(voice_ms + 200)
}
/// The day-end screen's button value: presses since the last read and the held buttons (bit 0 left, bit 1 right).
#[cfg(feature = "gui")]
pub(crate) fn button_bits(pressed: u8, left: bool, right: bool) -> u8 {
    pressed | left as u8 | (right as u8) << 1
}
/// The speech button-up wait ends when no button that it waits for is still down.
#[cfg(feature = "gui")]
pub(crate) fn wanted_buttons_up(left: bool, right: bool, left_down: bool, right_down: bool) -> bool {
    !(left && left_down) && !(right && right_down)
}
/// Check aid JA1_TURN_SIGHT (window_balloon_press): the sighting at the turn start only with the aid set.
#[cfg(feature = "gui")]
pub(crate) fn turn_sight_aid(reads: bool, aid: bool) -> bool {
    reads && aid
}
/// panel.md "The guide's and Brenda's balloons": the map click left quotes to show.
#[cfg(feature = "gui")]
pub(crate) fn quotes_wait<T>(said: &[T]) -> bool {
    !said.is_empty()
}

/// Release net after a box took the release event (WaitLeftUp 0x67C54 reads the level): (left press ends, mouse hold ends).
#[cfg(feature = "gui")]
pub(crate) fn release_net(left: bool, right: bool) -> (bool, bool) {
    (!left, !left && !right)
}

/// The office to A.I.M. music fade: before the picture fade from field 2, after it from field 3 (`aim_fade_first`).
#[cfg(feature = "gui")]
pub(crate) fn aim_music_fade_now(fade_first: bool, after_picture: bool) -> bool {
    fade_first == after_picture
}
/// The map view has its full 14 rows of 13 pixels (no small panel).
#[cfg(feature = "gui")]
pub(crate) fn full_view(view_h: i32) -> bool {
    view_h == 14 * 13
}
/// Either Ctrl key.
#[cfg(feature = "gui")]
pub(crate) fn ctrl_down(ms: sdl2::keyboard::Mod) -> bool {
    ms.intersects(sdl2::keyboard::Mod::LCTRLMOD | sdl2::keyboard::Mod::RCTRLMOD)
}
/// Either Shift key.
#[cfg(feature = "gui")]
pub(crate) fn shift_down(ms: sdl2::keyboard::Mod) -> bool {
    ms.intersects(sdl2::keyboard::Mod::LSHIFTMOD | sdl2::keyboard::Mod::RSHIFTMOD)
}
/// ShowMouse 0x673AC: byte 0x92E4F is 1 while any of the boxes, screens or held presses is open.
#[cfg(feature = "gui")]
pub(crate) fn show_mouse_flag(open: [bool; 10]) -> bool {
    open.iter().any(|&b| b)
}
/// The wait after the press on Contact A.I.M. ends when both buttons are up.
#[cfg(feature = "gui")]
pub(crate) fn buttons_up(left: bool, right: bool) -> bool {
    !left && !right
}
/// TacticalKeyHandler 0x13E78: tactical key M does nothing while the guard screen may not open.
#[cfg(feature = "gui")]
pub(crate) fn key_m_refused(open_map: bool, day: bool, opens: bool) -> bool {
    open_map && !day && !opens
}
/// 0x47CE4: the slide-in's shape 201 goes back to shape 0 once the assignment screen is open.
#[cfg(feature = "gui")]
pub(crate) fn slide_shape_ends(base: i32, assign_open: bool) -> bool {
    base == 201 && assign_open
}
/// The held item drawn as the pointer leaves the map picture when a box starts and comes back when it ends.
#[cfg(feature = "gui")]
pub(crate) fn box_change_redraws(box_now: bool, box_before: bool, held: u8) -> bool {
    box_now != box_before && ja1front::pointer::held_is_pointer(held)
}
/// A strip button press draws its face in one pass, then only the timer runs.
#[cfg(feature = "gui")]
pub(crate) fn face_waits(pressed: bool, shown_before: bool) -> bool {
    pressed && shown_before
}

#[cfg(feature = "gui")]
pub(crate) fn press_stops_the_game(held: bool, stat_keys: bool, switch_ui: bool) -> bool {
    held || stat_keys || switch_ui
}

/// The window's part of a guard screen step (strategic.md "The guard screen"): the pointer goes, the tactical picture
/// fades; the other steps are the library's (`Play::guard_step`).
#[cfg(feature = "gui")]
#[derive(Debug, PartialEq)]
pub(crate) enum GuardWin {
    HidePointer,
    Fade(i32, i32, i32),
    Library,
}

#[cfg(feature = "gui")]
pub(crate) fn guard_window_step(k: ja1front::guardopen::Step) -> GuardWin {
    use ja1front::guardopen::Step;
    match k {
        Step::HideMouse => GuardWin::HidePointer,
        Step::Fade(n, f, t) => GuardWin::Fade(n, f, t),
        _ => GuardWin::Library,
    }
}

/// A key on the A.I.M. screen as the bytes of the original's key read (0 + scan code for an extended key).
#[cfg(feature = "gui")]
pub(crate) fn aim_key_bytes(k: Keycode, keymod: sdl2::keyboard::Mod) -> Vec<u8> {
    use sdl2::keyboard::Mod;
    match k {
        Keycode::Escape => vec![27],
        Keycode::Return | Keycode::KpEnter => vec![13],
        Keycode::Space => vec![32],
        Keycode::X if keymod.intersects(Mod::LALTMOD | Mod::RALTMOD) => vec![0, 0x2D],
        // letters as their bytes (V, L, T; Y / N / O answer a question)
        _ if (Keycode::A.into_i32()..=Keycode::Z.into_i32()).contains(&k.into_i32()) => vec![k.into_i32() as u8],
        Keycode::Up => vec![0, 0x48],
        Keycode::Down => vec![0, 0x50],
        Keycode::Left => vec![0, 0x4B],
        Keycode::Right => vec![0, 0x4D],
        Keycode::PageUp => vec![0, 0x49],
        Keycode::PageDown => vec![0, 0x51],
        _ => vec![],
    }
}

/// A key in the office (strategic.md "The office").
#[cfg(feature = "gui")]
#[derive(Debug, PartialEq)]
pub(crate) enum OfficeKey {
    /// Key V (the View Team ledger), or any key while a message shows (it ends the message).
    V,
    /// Alt+X: "Exit to DOS".
    Exit,
    None,
}

#[cfg(feature = "gui")]
pub(crate) fn office_key(k: Option<Keycode>, keymod: sdl2::keyboard::Mod, msg: bool) -> OfficeKey {
    match k {
        Some(Keycode::V) => OfficeKey::V,
        _ if msg => OfficeKey::V,
        Some(Keycode::X) if keymod.intersects(sdl2::keyboard::Mod::LALTMOD | sdl2::keyboard::Mod::RALTMOD) => OfficeKey::Exit,
        _ => OfficeKey::None,
    }
}

/// Where a key goes on the tactical screen (no map open).
#[cfg(feature = "gui")]
#[derive(Debug, PartialEq)]
pub(crate) enum KeyWay {
    /// Escape answers an open aim or confirm (or the left sector's screen).
    Escape,
    /// While an aim or a confirm is open, other keys do nothing (world_load.md section 8 "Click").
    Swallow,
    /// TacticalKeyHandler 0x13490 (tactkeys::route).
    Tactical,
    /// Later arms (the sector is left).
    Other,
}

#[cfg(feature = "gui")]
pub(crate) fn key_way(escape: bool, left: bool, wait: bool) -> KeyWay {
    if escape && (left || wait) {
        KeyWay::Escape
    } else if wait {
        KeyWay::Swallow
    } else if !left {
        KeyWay::Tactical
    } else {
        KeyWay::Other
    }
}

/// #103 map desk rule 5: the desk's tool keys (1 2 3, Escape); 0 = not a desk key.
#[cfg(feature = "gui")]
pub(crate) fn desk_key(k: Keycode) -> u8 {
    match k {
        Keycode::Num1 | Keycode::Kp1 => b'1',
        Keycode::Num2 | Keycode::Kp2 => b'2',
        Keycode::Num3 | Keycode::Kp3 => b'3',
        Keycode::Escape => 27,
        _ => 0,
    }
}

/// The keys of the island map and the assignment screen as the original's key codes: Escape, Enter, M T P G (view
/// modes), Y / N (the answer of a question box, question::key_answer), O, E, L; any other key is 0.
#[cfg(feature = "gui")]
pub(crate) fn map_key_byte(k: Keycode) -> u8 {
    match k {
        Keycode::Escape => 27,
        Keycode::Return | Keycode::KpEnter => 13,
        Keycode::M => b'M',
        Keycode::T => b'T',
        Keycode::P => b'P',
        Keycode::G => b'G',
        Keycode::Y => b'Y',
        Keycode::N => b'N',
        Keycode::O => b'O',
        Keycode::E => b'E',
        Keycode::L => b'L',
        // Extra X08 ARROWS only: with it off the arrows stay key 0, as before.
        Keycode::Left if ja1logic::fanfix::extra_on(8) => ja1front::assign::KEY_LEFT,
        Keycode::Right if ja1logic::fanfix::extra_on(8) => ja1front::assign::KEY_RIGHT,
        Keycode::Up if ja1logic::fanfix::extra_on(8) => ja1front::assign::KEY_UP,
        Keycode::Down if ja1logic::fanfix::extra_on(8) => ja1front::assign::KEY_DOWN,
        _ => 0,
    }
}
