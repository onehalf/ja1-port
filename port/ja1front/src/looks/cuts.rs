//! Haircuts: which body pixels hold hair. A cut never adds or takes a body pixel, so the outline stays.
use super::{is_body, is_hair, Cut, Frame};

/// Hair shade 1..10 (lightest first, as the game draws them) as lit face skin.
const SCALP: [u8; 10] = [0x3E, 0x3F, 0x41, 0x43, 0x44, 0x46, 0x47, 0x48, 0x4A, 0x4B];

/// The same for the balding cut: darker, so the hair around it and the bare crown read apart.
const CROWN: [u8; 10] = [0x41, 0x44, 0x44, 0x46, 0x47, 0x48, 0x49, 0x4A, 0x4A, 0x4B];

/// Step (row, column) towards the face for facings 1..8.
pub(super) const AHEAD: [(i32, i32); 8] = [(-1, 0), (-1, 1), (0, 1), (1, 1), (1, 0), (1, -1), (0, -1), (-1, -1)];

fn scalp(v: u8) -> u8 {
    if is_hair(v) { SCALP[v as usize - 1] } else { v }
}

#[derive(Clone, Copy, PartialEq)]
enum View {
    /// The face shows.
    Front,
    Back,
    /// The back of the head is on the left side.
    BackLeft,
    BackRight,
}

fn view(facing: usize) -> View {
    match facing {
        4..=6 => View::Front,
        3 => View::BackLeft,
        7 => View::BackRight,
        _ => View::Back,
    }
}

/// First and last row, first and last column of the hair; None below three pixels.
fn hair_box(a: &Frame) -> Option<(i32, i32, i32, i32)> {
    if a.px.iter().filter(|&&v| is_hair(v)).count() < 3 {
        return None;
    }
    let (x0, x1) = a.columns(0, a.h as i32 - 1, is_hair)?;
    let mut rows = (0..a.h).filter(|&y| a.count(y, is_hair) > 0).map(|y| y as i32);
    let y0 = rows.next()?;
    Some((y0, rows.last().unwrap_or(y0), x0, x1))
}

/// Hair on a body pixel that has none.
fn paint(a: &mut Frame, y: i32, x: i32, shade: u8) {
    if a.get(y, x).is_some_and(|v| is_body(v) && !is_hair(v)) {
        a.set(y, x, shade);
    }
}

pub(super) fn cut(a: &Frame, facing: usize, cut: Cut) -> Frame {
    let mut out = a.clone();
    let view = view(facing);
    if cut == Cut::Bald {
        out.px.iter_mut().for_each(|v| *v = scalp(*v));
        return out;
    }
    let Some((y0, y1, x0, x1)) = hair_box(a) else { return out };
    match cut {
        Cut::Short | Cut::Bald => {}
        // two rows below the head; from the front only beside the face
        Cut::Long => {
            let cols: Vec<i32> = match view {
                View::Back => (x0..=x1).collect(),
                View::Front => vec![x0, x1],
                View::BackLeft => vec![x0, x0 + 1],
                View::BackRight => vec![x1 - 1, x1],
            };
            for &x in &cols {
                paint(&mut out, y1 + 1, x, 0x04);
                paint(&mut out, y1 + 2, x, 0x05);
            }
            if view == View::Front {
                for y in y0..=y1 {
                    paint(&mut out, y, x0, 0x04);
                    paint(&mut out, y, x1, 0x04);
                }
            }
        }
        // one column, two rows, at the back of the head
        Cut::Ponytail => {
            let x = match view {
                View::Front => return out,
                View::Back => (x0 + x1) / 2,
                View::BackLeft => x0,
                View::BackRight => x1,
            };
            paint(&mut out, y1 + 1, x, 0x04);
            paint(&mut out, y1 + 2, x, 0x05);
        }
        // hair on the sides and the back only (Insert #16925): scalp = the hair with hair on all four sides, and the
        // hair one pixel or more ahead of the middle of the hair, towards the face
        Cut::Balding => {
            let hair = |y: i32, x: i32| a.get(y, x).is_some_and(is_hair);
            let (r, c) = AHEAD[facing - 1];
            let cells: Vec<(i32, i32)> =
                (y0..=y1).flat_map(|y| (x0..=x1).map(move |x| (y, x))).filter(|&(y, x)| hair(y, x)).collect();
            let n = cells.len() as i32;
            let total: i32 = cells.iter().map(|&(y, x)| y * r + x * c).sum();
            for &(y, x) in &cells {
                let inner = hair(y - 1, x) && hair(y + 1, x) && hair(y, x - 1) && hair(y, x + 1);
                let ahead = n * (y * r + x * c) - total; // n times the distance (times the root of 2 on a diagonal)
                if inner || (ahead > 0 && ahead * ahead >= (r * r + c * c) * n * n) {
                    let v = a.px[y as usize * a.w + x as usize];
                    out.set(y, x, CROWN[v as usize - 1]);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::tests::pic;
    use super::*;

    fn hair(a: &Frame) -> Vec<(usize, usize)> {
        (0..a.px.len()).filter(|&i| is_hair(a.px[i])).map(|i| (i / a.w, i % a.w)).collect()
    }

    /// Where each cut has hair, by facing; no cut changes the outline.
    #[test]
    fn hair_by_cut_and_facing() {
        let a = pic(&["..hhhh..", "..hhhh..", "..aaaa..", "..aaaa..", "...aa..."]);
        let head = |ys: std::ops::Range<usize>| ys.flat_map(|y| (2..6).map(move |x| (y, x))).collect::<Vec<_>>();
        let with = |mut v: Vec<(usize, usize)>, more: &[(usize, usize)]| {
            v.extend(more);
            v.sort();
            v
        };
        for (c, facing, want) in [
            (Cut::Short, 1, head(0..2)),
            (Cut::Long, 1, head(0..4)),
            (Cut::Long, 5, with(head(0..2), &[(2, 2), (2, 5), (3, 2), (3, 5)])),
            (Cut::Long, 3, with(head(0..2), &[(2, 2), (2, 3), (3, 2), (3, 3)])),
            (Cut::Long, 7, with(head(0..2), &[(2, 4), (2, 5), (3, 4), (3, 5)])),
            (Cut::Ponytail, 1, with(head(0..2), &[(2, 3), (3, 3)])),
            (Cut::Ponytail, 3, with(head(0..2), &[(2, 2), (3, 2)])),
            (Cut::Ponytail, 7, with(head(0..2), &[(2, 5), (3, 5)])),
            (Cut::Ponytail, 5, head(0..2)),
            (Cut::Bald, 5, vec![]),
        ] {
            let o = cut(&a, facing, c);
            assert_eq!(hair(&o), want, "{:?} facing {}", c, facing);
            assert!(o.px.iter().zip(&a.px).all(|(&n, &v)| is_body(n) == is_body(v)));
        }
        // balding: the 4 inner pixels and the 2 nearest the face are bare
        let a = pic(&["...hh...", "..hhhh..", "..hhhh..", "...hh...", "..aaaa.."]);
        for (facing, bare) in [
            (1, [(0, 3), (0, 4)]),
            (2, [(0, 4), (1, 5)]),
            (3, [(1, 5), (2, 5)]),
            (4, [(2, 5), (3, 4)]),
            (5, [(3, 3), (3, 4)]),
            (6, [(2, 2), (3, 3)]),
            (7, [(1, 2), (2, 2)]),
            (8, [(0, 3), (1, 2)]),
        ] {
            let mut want = hair(&a);
            want.retain(|p| !bare.contains(p) && ![(1, 3), (1, 4), (2, 3), (2, 4)].contains(p));
            let o = cut(&a, facing, Cut::Balding);
            assert_eq!((hair(&o), want.len()), (want, 6), "balding facing {facing}");
            assert!(o.px.iter().zip(&a.px).all(|(&n, &v)| is_body(n) == is_body(v)));
        }
        // fewer than 3 hair pixels: no change
        let two = pic(&["..hh..", "..aa.."]);
        assert_eq!(cut(&two, 5, Cut::Balding).px, two.px);
    }
}
