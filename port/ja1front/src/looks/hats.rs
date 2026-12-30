//! Hats (Insert #16932, wishlist #41): Fidel's beret and Ivan's fur hat, pixels on top of the finished sprite. The
//! method and its reference are `hats.py` of local-ai-stack `system/ja1bodies` at 078d961 (head, centre, nearest, layer);
//! tests/rom.rs compares all frames with its sha256. Whole numbers only.
use super::stamps::{Stamp, BERET, FUR};
use super::{frames, is_hair, is_skin, Frame, CLEAR, NF, SHADOW};
use crate::soldier::SoldierBank;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hat {
    Beret,
    Fur,
}

/// The hat of an A.I.M. merc (by profile number).
pub fn hat_of(profile: u8) -> Option<Hat> {
    match profile {
        24 => Some(Hat::Beret), // Fidel
        18 => Some(Hat::Fur),   // Ivan
        _ => None,
    }
}

/// A hat pixel: row and column in the bitmap of the frame (they may lie outside it) and the palette index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HatPixel {
    pub y: i8,
    pub x: i8,
    pub v: u8,
}

/// The hat pixels of every frame, in the bitmap order of SH.DAT.
pub type HatLayer = Vec<Vec<HatPixel>>;

/// The frames of the walk loop.
const WALK: std::ops::Range<usize> = 3..13;

/// Frames with no hat: swimming, wading under water, drowning and splash; the burnt body and the skeletons.
fn bare(frame: usize) -> bool {
    matches!(frame, 13..=24 | 36..=39 | 93..=102 | 120..=128 | 171 | 174 | 177 | 178)
}

/// The colours that a hat pixel may get: browns, skins, greys, shirt greens (not 0xB8: another colour in tilesets 1, 3,
/// 7..9).
pub(super) fn allowed(v: u8) -> bool {
    matches!(v, 0x0D | 0x0E | 0x27..=0x33 | 0x38..=0x54 | 0x56..=0x60 | 0x6B..=0x71 | 0xB9..=0xBF | 0xC9..=0xD2 | 0xDF..=0xE9 | 0xED)
}

/// The head centre in quarter pixels (x, y): the middle of the two top hair rows, 1.5 pixels below the top; None = no
/// head.
fn head(a: &Frame) -> Option<(i32, i32)> {
    let top = (0..a.h).find(|&y| a.count(y, is_hair) > 0)? as i32;
    let (x0, x1) = a.columns(top, top + 1, is_hair)?;
    Some((2 * (x0 + x1), 4 * top + 6))
}

/// The head centre of frame `frame` of one facing. In the walk the path of the head is smoothed over the loop of 10
/// frames (1-2-1), at most half a pixel away.
pub(super) fn centre(facing: &[Frame], frame: usize) -> Option<(i32, i32)> {
    let raw = head(&facing[frame])?;
    if !WALK.contains(&frame) {
        return Some(raw);
    }
    let near = |step: usize| head(&facing[WALK.start + (frame - WALK.start + step) % WALK.len()]);
    let (p, q) = (near(9)?, near(1)?);
    let smooth = |a: i32, b: i32, c: i32| (a + 2 * b + c + 2).div_euclid(4).clamp(b - 2, b + 2);
    Some((smooth(p.0, raw.0, q.0), smooth(p.1, raw.1, q.1)))
}

pub(super) fn rgb(pal: &[u8; 768], i: u8) -> [i32; 3] {
    [0, 1, 2].map(|k| pal[i as usize * 3 + k] as i32)
}

/// The first colour of `may` with the smallest distance 9 dr^2 + 12 dg^2 + 7 db^2.
pub(super) fn nearest(pal: &[u8; 768], want: [i32; 3], may: impl Fn(u8) -> bool) -> u8 {
    let far = |v: u8| {
        let c = rgb(pal, v);
        (0..3).map(|k| [9, 12, 7][k] * (c[k] - want[k]).pow(2)).sum::<i32>()
    };
    (0..=255).filter(|&v| may(v)).min_by_key(|&v| far(v)).unwrap_or(0)
}

/// The colours that the game shows for the indices of a frame: hair and skin from the look map, the rest from the table
/// of the outfit (of a selected merc: the table + 8).
pub fn shown_colours(map: &[u8; 256], outfit: &[u8; 256]) -> [u8; 256] {
    std::array::from_fn(|i| if is_hair(i as u8) || is_skin(i as u8) { map[i] } else { outfit[i] })
}

/// The hat pixels of one frame.
fn layer(facing: &[Frame], frame: usize, stamps: &[Stamp], f: usize, shown: &[u8; 256], pal: &[u8; 768]) -> Vec<HatPixel> {
    let Some((cx, cy)) = (if bare(frame) { None } else { centre(facing, frame) }) else { return vec![] };
    let key = (f as u8, cx.rem_euclid(4) as u8, cy.rem_euclid(4) as u8);
    let Some(stamp) = stamps.iter().find(|s| (s.0, s.1, s.2) == key) else { return vec![] };
    // the edge of the bank: a pixel is counted from the bitmap of the game
    let edge = (facing[frame].w as i32 - if frame < 0x43 { 20 } else { 32 }).max(0) / 2;
    let mut out = vec![];
    for &(y, x, cover, r, g, b) in stamp.3 {
        let (y, x, k) = (y as i32 + cy.div_euclid(4), x as i32 + cx.div_euclid(4), cover as i32);
        let hat = [r, g, b].map(i32::from);
        let v = facing[frame].get(y, x).unwrap_or(CLEAR);
        let mixed = if matches!(v, CLEAR | SHADOW) {
            // over the ground: no half-transparent pixels, so the edge is darker
            if k < 29 {
                continue;
            }
            hat.map(|q| q * (3520 + 45 * k) / 6400)
        } else {
            // over the body: hair counts as hat in shade
            let below = if is_hair(v) { hat.map(|q| q * 3 / 5) } else { rgb(pal, shown[v as usize]) };
            std::array::from_fn(|i| (hat[i] * k + below[i] * (64 - k)) / 64)
        };
        out.push(HatPixel { y: (y - edge) as i8, x: (x - edge) as i8, v: nearest(pal, mixed, allowed) });
    }
    out
}

/// The layer of a hat over all frames of the look bank `bank`. `shown` = `shown_colours`, `pal` = the palette of tileset
/// 0 as RGB bytes.
pub fn hat_layer(bank: &SoldierBank, hat: Hat, shown: &[u8; 256], pal: &[u8; 768]) -> HatLayer {
    let stamps: &[Stamp] = match hat {
        Hat::Beret => &BERET,
        Hat::Fur => &FUR,
    };
    let all = frames(bank);
    all.chunks(NF).enumerate().flat_map(|(i, facing)| (0..facing.len()).map(move |k| layer(facing, k, stamps, i + 1, shown, pal))).collect()
}

#[cfg(test)]
mod tests {
    use super::super::tests::pic;
    use super::*;

    /// The head point: the middle of the two top hair rows; the walk smooths it, other frames do not.
    #[test]
    fn head_point_and_walk() {
        let at = |x: usize| {
            let mut f = Frame { w: 20, h: 20, px: vec![CLEAR; 400] };
            for i in [5 * 20 + x, 5 * 20 + x + 1, 6 * 20 + x + 2, 7 * 20 + x + 9] {
                f.px[i] = 0x02;
            }
            f
        };
        assert_eq!(head(&at(4)), Some((2 * (4 + 6), 26)));
        assert_eq!(head(&pic(&["....", ".aa."])), None);
        let mut facing: Vec<Frame> = (0..14).map(|_| at(4)).collect();
        facing[12] = at(8); // the frame before 3 in the loop
        assert_eq!(centre(&facing, 3), Some((22, 26))); // (28 + 2 * 20 + 20 + 2) / 4
        facing[4] = at(10);
        assert_eq!(centre(&facing, 3), Some((22, 26))); // at most 2 quarter pixels
        assert_eq!(centre(&facing, 13), Some((20, 26)));
        facing[12] = at(4);
        assert_eq!(centre(&facing, 12), Some((20, 26)));
    }

    /// Only Fidel and Ivan wear a hat; a frame under water has none; over the ground a thin edge pixel is left out.
    #[test]
    fn who_and_where() {
        for p in 0..=255u8 {
            let want = match p {
                24 => Some(Hat::Beret),
                18 => Some(Hat::Fur),
                _ => None,
            };
            assert_eq!(hat_of(p), want);
        }
        assert_eq!((0..NF).filter(|&k| bare(k)).count(), 12 + 4 + 10 + 9 + 4);
        assert_eq!((0..=255).filter(|&v| allowed(v)).count(), 2 + 13 + 29 + 11 + 7 + 7 + 10 + 11 + 1);
        let pal: [u8; 768] = std::array::from_fn(|i| (i / 3) as u8);
        let shown: [u8; 256] = std::array::from_fn(|i| i as u8);
        let mut f = Frame { w: 20, h: 20, px: vec![CLEAR; 400] };
        f.px[5 * 20 + 5] = 0x02; // head point (20, 26): pixel (5, 6), quarters (0, 2)
        let facing = vec![f; 14];
        let stamps: [Stamp; 1] = [(1, 0, 2, &[(0, 0, 28, 80, 80, 80), (0, 1, 64, 80, 80, 80), (-1, 0, 64, 80, 80, 80), (-7, 0, 29, 80, 80, 80)])];
        let got = layer(&facing, 0, &stamps, 1, &shown, &pal);
        // full cover = the hat colour, over the hair too; cover 29 = 80 * 4825 / 6400 = 60 -> the nearest allowed colour
        assert_eq!(got, [HatPixel { y: 6, x: 6, v: 80 }, HatPixel { y: 5, x: 5, v: 80 }, HatPixel { y: -1, x: 5, v: 60 }]);
        assert!(layer(&facing, 13, &stamps, 1, &shown, &pal).is_empty() && layer(&facing, 0, &stamps, 2, &shown, &pal).is_empty());
    }
}
