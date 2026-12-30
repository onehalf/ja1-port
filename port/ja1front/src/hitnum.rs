//! Mods gun_roles and burst (2026-12-27): each pellet and each bullet of a burst that hits has its own number. They
//! stand in two columns over the soldier, clear of his white flash, and fly up and apart. Drawing only. The number of one
//! bullet stays the 1.13b one (render.rs `soldier_texts`).
use crate::panel::Font;
use ja1logic::guns::{HitNumber, NUMBER_MS};

/// x, y, width, height in the back buffer.
pub type Rect = (i32, i32, i32, i32);

/// From the pixel point of a soldier up to the lower row of numbers: above the head of a standing soldier.
const LIFT: i32 = 25;
/// From the middle to the near end of a number, and from row to row.
const GAP: i32 = 2;
const ROW: i32 = 9;
/// Pixels that a number moves up, and to its side, in its life.
const FLY: i32 = 10;

thread_local! {
    /// For the script's report: the boxes of the last drawn frame, and does the hover word wait (None = no word)?
    pub static SEEN: std::cell::RefCell<(Vec<Rect>, Option<bool>)> = const { std::cell::RefCell::new((Vec::new(), None)) };
}

pub fn on() -> bool {
    ja1logic::guns::roles_on() || ja1logic::guns::bursts_on()
}

fn width(f: &Font, s: &[u8]) -> i32 {
    s.iter().take_while(|&&b| b != 0).filter_map(|&b| f.widths.get((b as usize).wrapping_sub(0x20))).map(|&w| w as i32).sum()
}
pub fn text_box(f: &Font, s: &[u8], x: i32, y: i32) -> Rect {
    (x, y, width(f, s), f.height as i32)
}
/// The box of the hover label (centred, font 0: one pixel up).
pub fn label_box(f: &Font, s: &[u8], x: i32, y: i32) -> Rect {
    let w = width(f, s);
    (x - w / 2, y - 1, w, f.height as i32)
}
/// The box of a view line (centred, drawn at its own y).
pub fn centred_box(f: &Font, s: &[u8], x: i32, y: i32) -> Rect {
    label_box(f, s, x, y + 1)
}
/// The window test of 1.13b for the number of a hit at (x, y), with `rows` tile rows in the view.
pub fn in_window(x: i32, y: i32, rows: i32) -> bool {
    y < 14 * rows + 28 && x > 32 && y > 28
}
pub fn touch(a: Rect, b: Rect) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

/// Is `text` over soldier `slot` the sum whose hits have their own numbers?
pub fn shows_sum(all: &[HitNumber], slot: usize, text: &[u8]) -> bool {
    let end = text.iter().position(|&b| b == 0).unwrap_or(text.len());
    all.iter().rev().find(|n| n.to == slot).is_some_and(|n| format!("-{}", n.sum).as_bytes() == &text[..end])
}

/// The box of number `n` with the soldier's pixel point at `at`; None when he is outside the view (one
/// tile row below it his head still shows). Lanes 0 and 1 are the
/// upper row: a later number starts below an earlier one, so they never meet. At the edge of the view the group moves in.
pub fn place(f: &Font, text: &[u8], n: &HitNumber, at: (i32, i32), view: Rect) -> Option<Rect> {
    let (vx, vy, vw, vh) = view;
    if at.0 < vx || at.1 < vy || at.0 >= vx + vw || at.1 >= vy + vh + 14 {
        return None;
    }
    let (w, h) = (width(f, text), f.height as i32);
    let side = GAP + FLY + width(f, b"-000");
    let x = at.0.max(vx + side).min(vx + vw - side);
    let y = (at.1 - LIFT).max(vy + FLY + ROW);
    let far = FLY * n.age / NUMBER_MS;
    let x = if n.lane % 2 == 0 { x - GAP - w - far } else { x + GAP + far };
    Some((x, y - if n.lane % 4 < 2 { ROW } else { 0 } - far, w, h))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The numbers per hit come with the mods gun_roles, burst or more_guns only.
    #[test]
    fn on_with_the_gun_mods_only() {
        crate::sidesave::run_alone("hitnum::tests::on_with_the_gun_mods_only", || {
            use ja1logic::{fanfix::extra_set, guns};
            extra_set(0);
            assert!(!on());
            for id in [guns::GUN_ROLES, guns::BURST] {
                extra_set(1 << (id - 1));
                assert!(on(), "{id}");
            }
        });
    }

    const VIEW: Rect = (32, 28, 224, 168);
    fn font() -> Font {
        Font { sheet: vec![], pitch: 0, height: 8, widths: &[5; 131] }
    }
    fn number(lane: usize, age: i32) -> HitNumber {
        HitNumber { to: 41, damage: 25, sum: 55, at: (0, 0), lane, age }
    }

    /// Four pellets at once, and three bullets 150 ms apart: no number touches another one at any time, also with 3 digits.
    #[test]
    fn numbers_never_meet() {
        let f = font();
        for gap in [0, 150] {
            for now in (0..NUMBER_MS + 3 * gap).step_by(10) {
                let all: Vec<Rect> = (0..4).map(|k| (k, now - gap * k as i32)).filter(|&(_, age)| (0..NUMBER_MS).contains(&age))
                    .map(|(k, age)| place(&f, if k == 2 { b"-125" } else { b"-7" }, &number(k, age), (150, 120), VIEW).unwrap()).collect();
                for (i, a) in all.iter().enumerate() {
                    assert!(a.1 + a.3 <= 120 - 17, "gap {gap} at {now}: on the body {a:?}");
                    assert!(all[..i].iter().all(|b| !touch(*a, *b)), "gap {gap} at {now}: {all:?}");
                }
            }
        }
    }

    /// At each edge the whole number stays in the view; a soldier outside it has none.
    #[test]
    fn numbers_stay_in_the_view() {
        let f = font();
        for at in [(32, 28), (255, 28), (32, 195), (255, 195), (150, 209), (150, 40)] {
            for (lane, age) in (0..4).flat_map(|k| [(k, 0), (k, NUMBER_MS - 10)]) {
                let b = place(&f, b"-127", &number(lane, age), at, VIEW).unwrap();
                assert!(b.0 >= 32 && b.1 >= 28 && b.0 + b.2 <= 256 && b.1 + b.3 <= 196, "{at:?} lane {lane} age {age}: {b:?}");
            }
        }
        for at in [(31, 100), (256, 100), (100, 27), (100, 210)] {
            assert_eq!(place(&f, b"-1", &number(0, 0), at, VIEW), None);
        }
    }

    /// Insert #17281 part 5: the number of 1.13b shows from one pixel inside the left and top edge to the last row.
    #[test]
    fn the_window_of_a_number() {
        for (x, y, want) in [(33, 29, true), (32, 29, false), (33, 28, false), (33, 195, true), (33, 196, false), (999, 100, true)] {
            assert_eq!(in_window(x, y, 12), want, "{x} {y}");
        }
    }

    /// Insert #17281 part 5: the exact places of the 4 lanes, at the start and in flight, in the middle and at the edges.
    #[test]
    fn number_places() {
        let f = font();
        let at = |lane, age, p| place(&f, b"-12", &number(lane, age), p, VIEW).map(|b| (b.0, b.1)).unwrap();
        let half = NUMBER_MS / 2;
        let (w, side) = (15, GAP + FLY + 20);
        for (lane, right, up) in [(0, false, ROW), (1, true, ROW), (2, false, 0), (3, true, 0)] {
            for (age, far) in [(0, 0), (half, FLY / 2)] {
                let x = |c: i32| if right { c + GAP + far } else { c - GAP - w - far };
                assert_eq!(at(lane, age, (150, 120)), (x(150), 120 - LIFT - up - far), "lane {lane} age {age}");
                assert_eq!(at(lane, age, (33, 29)), (x(32 + side), 28 + FLY + ROW - up - far), "top left, lane {lane} age {age}");
                assert_eq!(at(lane, age, (255, 209)), (x(256 - side), 209 - LIFT - up - far), "bottom right, lane {lane} age {age}");
            }
        }
        assert!(!touch((5, 0, 5, 5), (0, 0, 5, 5)) && !touch((0, 5, 5, 5), (0, 0, 5, 5)));
    }

    /// Only the sum of the newest hit gives way: the number of another attack on the same soldier stays.
    #[test]
    fn only_the_sum_is_split() {
        let all = [HitNumber { sum: 25, ..number(0, 0) }, number(1, 0)];
        assert!(shows_sum(&all, 41, b"-55\0") && shows_sum(&all, 41, b"-55"));
        assert!(!shows_sum(&all, 41, b"-25\0") && !shows_sum(&all, 41, b"-5\0") && !shows_sum(&all, 42, b"-55\0") && !shows_sum(&[], 41, b"\0"));
    }

    #[test]
    fn a_label_box() {
        assert_eq!(label_box(&font(), b"POOR\0XX", 100, 50), (90, 49, 20, 8));
        assert!(touch((0, 0, 5, 5), (4, 4, 5, 5)) && !touch((0, 0, 5, 5), (5, 0, 5, 5)) && !touch((0, 0, 5, 5), (0, 5, 5, 5)));
    }
}
