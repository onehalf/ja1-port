//! The `mute` switch of the switch view (soldier +0x16C, panel.md "The switch view") also stops a merc's spoken lines
//! (2026-12-26). 1.13b reads it only for the merc's short sounds (op 65 and the queued cries). A muted merc's line
//! shows as text, also with Subtitles off: a silent face with no words would hide what the merc says.
//! The switch is off at the hire, so a player who never uses it gets the 1.13b sounds.

/// The switch byte of soldier record `r`.
pub fn on(r: &[u8]) -> bool {
    r[0x16C] != 0
}

/// Profile `p` is on the team (slots 0..7, +0x182 set) with its switch on.
pub fn profile(soldiers: &[u8], p: u8) -> bool {
    soldiers.chunks_exact(512).take(8).any(|r| r[0x182] != 0 && r[0x179] == p && on(r))
}

/// The fifth argument of a kept host op 328 fire_quote (slot, x, y, profile): 1 for a muted merc. The record is gone
/// when the balloon shows, so the caller reads the switch before the call.
pub fn mark_fired(said: &mut [(i32, Vec<i32>)], muted: bool) {
    for (_, a) in said.iter_mut().filter(|(op, a)| muted && *op == 328 && a.len() == 4) {
        a.push(1);
    }
}

/// The mark of `mark_fired`.
pub fn fired(a: &[i32]) -> bool {
    a.get(4) == Some(&1)
}

/// A balloon shows its words: Subtitles on, or a muted merc.
pub fn words(subtitles: bool, muted: bool) -> bool {
    subtitles || muted
}

/// Quote `q` of voice file `cat` for the balloon of profile `p`; a muted merc has none.
pub fn say(s: &mut crate::sound::Sound, muted: bool, cat: &str, p: u8, q: i32) {
    if !muted {
        s.cat_quote(cat, p, q);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn team() -> Vec<u8> {
        let mut s = vec![0u8; 48 * 512];
        for (k, p, here, mute) in [(0, 28, 1, 1), (1, 16, 1, 0), (2, 5, 0, 1), (8, 64, 1, 1)] {
            (s[k * 512 + 0x179], s[k * 512 + 0x182], s[k * 512 + 0x16C]) = (p, here, mute);
        }
        s
    }

    #[test]
    fn only_a_team_merc_with_the_switch_on_is_muted() {
        let s = team();
        assert_eq!([28, 16, 5, 64, 0].map(|p| profile(&s, p)), [true, false, false, false, false]);
        assert!(on(&s[..512]) && !on(&s[512..1024]));
    }

    #[test]
    fn the_fire_quote_keeps_the_switch() {
        let quote = || vec![(337, vec![1, 2]), (328, vec![0, 11, 20, 28])];
        let mut v = quote();
        mark_fired(&mut v, false);
        assert_eq!(v, quote());
        assert!(!fired(&v[1].1));
        mark_fired(&mut v, true);
        assert_eq!(v, vec![(337, vec![1, 2]), (328, vec![0, 11, 20, 28, 1])]);
        assert!(fired(&v[1].1));
    }

    /// The voice of a balloon in the sector: a merc's quote and the native guide's line, switch off and on.
    #[test]
    fn a_muted_merc_has_no_voice_in_the_sector() {
        assert_eq!([(false, false), (true, false), (false, true), (true, true)].map(|(a, b)| words(a, b)), [false, true, true, true]);
        let iso = concat!(env!("CARGO_MANIFEST_DIR"), "/../../rom/JA1.gog");
        let exe = concat!(env!("CARGO_MANIFEST_DIR"), "/../../rom/JA.EXE");
        if !std::path::Path::new(iso).exists() || !std::path::Path::new(exe).exists() {
            return; // no game files in this checkout
        }
        let voices = |mute: u8| {
            let mut h = crate::play::PlayHost::new(1);
            h.sound = crate::sound::Sound::with_files(iso, exe);
            let mut r = vec![0u8; 512];
            (r[0x179], r[0x16C]) = (28, mute);
            h.reaction_voice(&r, 3, false);
            h.reaction_voice(&r, 30, true);
            h.sound.started.clone()
        };
        assert_eq!(voices(0), ["quote:28DAY3", "quote:28NAT30"]);
        assert!(voices(1).is_empty());
        // the pay and the fire balloon
        let mut s = crate::sound::Sound::with_files(iso, exe);
        say(&mut s, true, "PST", 28, 0);
        assert!(s.started.is_empty());
        say(&mut s, false, "PST", 28, 0);
        assert_eq!(s.started, ["quote:28PST0"]);
    }
}
