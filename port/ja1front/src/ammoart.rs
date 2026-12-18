//! Mod `ammo_types` (#123 package C, Insert #16361 part 4; the look = #123 c16408, the maintainer 2026-12-16): the sign of the ammo type.
//! The colour of the count tells the type of the rounds in a gun and of the box of a stack that loads next: the colour of
//! 1.13b = normal, blue = armour piercing, orange = hollow point. The bar beside a stack has two rows per box in yellow,
//! blue and orange on a dark ground; the box on top loads next. The item pictures stay. Switch off = nothing here draws.

use crate::panel::Painter;
use ja1logic::ammo::{self, AP, HP};

/// The colours of a type: the count and the light row of the bar, the dark row of the bar.
fn shades(kind: u8) -> (u8, u8) {
    match kind {
        AP => (0xA0, 0xA2),
        HP => (0x43, 0x62), // not 0x9E: table 29 (the dark strip) turns that orange blue
        _ => (0xED, 0xF1),
    }
}

/// The blue of the palette of the assign screen, where 0xA0 is green. The other colours are the same there.
const STORE_BLUE: (u8, u8) = (0x17, 0x19);

/// The empty part of the bar: the tan of 1.13b hides the yellow rows.
const GROUND: u8 = 0x33;

/// The type that the entry `e` shows: the rounds in a loaded gun, or the box that loads next. None = no sign: another
/// item, an empty gun, or the switch is off.
pub(crate) fn shown(e: &[u8; 12]) -> Option<u8> {
    if !ammo::ammo_types_on() {
        None
    } else if ammo::is_box(e[0]) {
        (e[1] > 0).then(|| ammo::next(e))
    } else {
        ((1..=14).contains(&e[0]) && !matches!(e[1] as i8, 0 | 99)).then(|| ammo::in_gun(e[0], e[9]))
    }
}

/// The colour of the count of the entry `e`; `plain` = the colour of 1.13b.
pub(crate) fn ink(e: &[u8; 12], plain: u8) -> u8 {
    match shown(e) {
        Some(kind @ (AP | HP)) => shades(kind).0,
        _ => plain,
    }
}

/// The bar beside the stack `e` at (x, y): two rows per box from the bottom, the box that loads next on top. false = this
/// is no stack of boxes (or the switch is off): the condition bar of 1.13b stays. `store` = the team store of the assign screen.
pub(crate) fn bar(p: &mut Painter, e: &[u8; 12], x: i32, y: i32, store: bool) -> bool {
    if shown(e).is_none() || !ammo::is_box(e[0]) {
        return false;
    }
    for i in 0..20 {
        p.put(x + i % 2, y + i / 2, GROUND);
    }
    for k in 0..(e[1] as usize).min(5) {
        let (light, dark) = match ammo::kind(e[0], e[if k == 0 { 2 } else { 7 + k }]) {
            AP if store => STORE_BLUE,
            kind => shades(kind),
        };
        for dx in 0..2 {
            p.put(x + dx, y + 8 - 2 * k as i32, light);
            p.put(x + dx, y + 9 - 2 * k as i32, dark);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use ja1logic::fanfix;

    fn entry(t: u8, n: i8, units: [u8; 5]) -> [u8; 12] {
        let mut e = [0; 12];
        (e[0], e[1], e[2]) = (t, n as u8, units[0]);
        e[8..12].copy_from_slice(&units[1..]);
        e
    }

    /// A gun shows the rounds in it, a stack the last box; an empty gun, another item and the switch off show nothing.
    #[test]
    fn what_the_count_tells() {
        crate::sidesave::run_alone("ammoart::tests::what_the_count_tells", || {
            let gun = |n| entry(3, n, [100, 0, ammo::IN_GUN + AP, 0, 0]);
            let mixed = entry(0x38, 3, [AP, 100, HP, AP, 0]);
            fanfix::extra_set(1 << (ammo::AMMO_TYPES - 1));
            let on = [gun(9), gun(-9), gun(0), mixed, entry(0x38, 2, [AP, 100, HP, 0, 0]), entry(80, 1, [AP, 0, 0, 0, 0])].map(|e| shown(&e));
            assert_eq!(on, [Some(AP), Some(AP), None, Some(HP), Some(0), None]);
            assert_eq!([gun(9), mixed, entry(0x38, 1, [100, 0, 0, 0, 0]), gun(0)].map(|e| ink(&e, 0x29)), [0xA0, 0x43, 0x29, 0x29]);
            fanfix::extra_set(0);
            assert_eq!([gun(9), mixed].map(|e| shown(&e)), [None, None]);
            assert_eq!([gun(9), mixed].map(|e| ink(&e, 0xED)), [0xED, 0xED]);
        });
    }
}
