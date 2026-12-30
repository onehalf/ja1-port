//! Soft long hair (#138, the maintainer 2026-12-24): a small hair shape in the view of the game on top of the finished sprite, by quarter
//! pixels on the smoothed path of the head, as the hats. The method and its reference are `softhair.py` of local-ai-stack
//! `system/ja1bodies`; tests/rom.rs compares all frames with its sha256. Whole numbers only.
use super::hairstamps::{HairStamp, LONG};
use super::hats::{allowed, centre, nearest, rgb, HatLayer, HatPixel};
use super::{cuts, frames, is_skin, Cut, Frame, Hair, CLEAR, NF, SHADOW};
use crate::soldier::SoldierBank;

/// Frames that keep the hard cut: deep water, swimmers, burnt bodies and the body on the ground, where hair does not hang down
/// the screen.
fn hard(facing: usize, frame: usize) -> bool {
    matches!(frame, 19..=24 | 36..=39 | 52..=54 | 84..=102 | 120..=128 | 131..=147 | 151..=154 | 171 | 174 | 177 | 178)
        || (facing % 2 == 0 && matches!(frame, 159..=162))
}

/// The long cut of a bank frame: the hard cut in the hard frames; the layer draws the others.
pub(super) fn cut(a: &Frame, facing: usize, frame: usize) -> Frame {
    if hard(facing, frame) { cuts::cut(a, facing, Cut::Long) } else { a.clone() }
}

/// What the colours of a layer come from.
struct Paint<'a> {
    /// `hats::shown_colours`.
    shown: &'a [u8; 256],
    pal: &'a [u8; 768],
    /// The part of the hair ramp from shade 0 to 64, in 64ths of a step: the dark end of blond is skin orange.
    long: i32,
}

/// The hair pixels of one frame.
fn layer(facing: &[Frame], frame: usize, stamps: &[HairStamp], f: usize, paint: &Paint) -> Vec<HatPixel> {
    let Some((cx, cy)) = (if hard(f, frame) { None } else { centre(facing, frame) }) else { return vec![] };
    let key = (f as u8, cx.rem_euclid(4) as u8, cy.rem_euclid(4) as u8);
    let Some(stamp) = stamps.iter().find(|s| (s.0, s.1, s.2) == key) else { return vec![] };
    let ramp = &paint.shown[1..=10];
    let (r, c) = cuts::AHEAD[f - 1];
    // the edge of the bank: a pixel is counted from the bitmap of the game
    let edge = (facing[frame].w as i32 - if frame < 0x43 { 20 } else { 32 }).max(0) / 2;
    let mut out = vec![];
    for &(y, x, cover, shade) in stamp.3 {
        let (y, x, k) = (y as i32 + cy.div_euclid(4), x as i32 + cx.div_euclid(4), cover as i32);
        let v = facing[frame].get(y, x).unwrap_or(CLEAR);
        let (dy, dx) = (4 * y - cy, 4 * x - cx);
        // the face stays; in S the two strands beside it go over the skin
        if is_skin(v) && dy * r + dx * c >= -1 && dy <= 10 && !(f == 5 && dx.abs() >= 5) {
            continue;
        }
        let at = shade as i32 * paint.long / 64;
        let (i, part) = ((at / 64) as usize, at % 64);
        let (light, dark) = (rgb(paint.pal, ramp[i]), rgb(paint.pal, ramp[i + 1]));
        let hair: [i32; 3] = std::array::from_fn(|q| (light[q] * (64 - part) + dark[q] * part) / 64);
        let mixed = if matches!(v, CLEAR | SHADOW) {
            // over the ground: no half-transparent pixels, so the edge is darker
            if k < 29 {
                continue;
            }
            hair.map(|q| q * (3520 + 45 * k) / 6400)
        } else {
            let below = rgb(paint.pal, paint.shown[v as usize]);
            std::array::from_fn(|q| (hair[q] * k + below[q] * (64 - k)) / 64)
        };
        out.push(HatPixel { y: (y - edge) as i8, x: (x - edge) as i8, v: nearest(paint.pal, mixed, |i| allowed(i) || ramp.contains(&i)) });
    }
    out
}

/// The layer of the long cut over all frames of the look bank `bank`; `shown` and `pal` as `hats::hat_layer`.
pub fn hair_layer(bank: &SoldierBank, hair: Hair, shown: &[u8; 256], pal: &[u8; 768]) -> HatLayer {
    let paint = Paint { shown, pal, long: if hair == Hair::Blond { 179 } else { 256 } };
    let all = frames(bank);
    all.chunks(NF).enumerate().flat_map(|(i, facing)| {
        let paint = &paint;
        (0..facing.len()).map(move |k| layer(facing, k, &LONG, i + 1, paint))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::super::tests::pic;
    use super::*;

    /// The face keeps its skin, a strand in S goes over it, a thin edge over the ground is left out, a hard frame has no layer.
    #[test]
    fn face_strands_and_edges() {
        let pal: [u8; 768] = std::array::from_fn(|i| (i / 3) as u8);
        let mut shown: [u8; 256] = std::array::from_fn(|i| i as u8);
        shown[1..=10].copy_from_slice(&[90, 80, 70, 60, 50, 40, 30, 20, 10, 5]);
        let paint = Paint { shown: &shown, pal: &pal, long: 256 };
        // the head point: column 3.5, row 1.5
        let a = pic(&["...hh...", "...hh...", "aaaaaaaa", "aaaaaaaa", "........"]);
        let facing = vec![a; NF];
        let px: &[(i8, i8, u8, u8)] = &[(1, 0, 64, 0), (1, 2, 64, 0), (3, 0, 28, 0), (3, 1, 64, 32)];
        let at = |f: usize, k: usize| layer(&facing, k, &[(f as u8, 2, 2, px)], f, &paint);
        // shade 32 = two steps down the ramp
        let ground = HatPixel { y: 4, x: 4, v: 70 };
        assert_eq!(at(5, 0), [HatPixel { y: 2, x: 5, v: 90 }, ground]);
        assert_eq!(at(1, 0), [HatPixel { y: 2, x: 3, v: 90 }, HatPixel { y: 2, x: 5, v: 90 }, ground]);
        assert!(at(5, 90).is_empty() && at(4, 160).is_empty() && !at(5, 160).is_empty());
    }

    /// The hard frames get the hard cut in the bank, the others keep the hair of the game.
    #[test]
    fn hard_frames() {
        let a = pic(&["..hhhh..", "..hhhh..", "..aaaa..", "..aaaa..", "...aa..."]);
        assert_eq!(cut(&a, 5, 0), a);
        assert_eq!(cut(&a, 5, 90), cuts::cut(&a, 5, Cut::Long));
        assert_eq!((0..NF).filter(|&k| hard(5, k)).count(), 6 + 4 + 3 + 19 + 9 + 17 + 4 + 4);
    }
}
