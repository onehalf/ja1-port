//! turns.md "New turn" step 14 e: the view wipes of host op 164 view_save (0x124FC, the view closes from both sides
//! to black) and op 165 view_restore (0x1259C, the new view opens from the middle row). Each step waits 1 ms
//! (0x67250(1)); the screens below are the screen at each wait.

/// The view window on the 320 x 200 screen: left, top, width, height (SetViewWindow 0x24880: 0x229CB8, 0x229CC4,
/// 0x229CBC, 0x229CC0; the right column 0x229CD8 = left + width - 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub w: i32,
    pub h: i32,
}

/// The wait of one wipe step in ms.
pub const STEP_MS: u64 = 1;

fn col_black(s: &mut [u8], x: i32, top: i32, h: i32) {
    for y in top..top + h {
        if let Some(p) = s.get_mut((y * 320 + x) as usize) {
            if (0..320).contains(&x) {
                *p = 0;
            }
        }
    }
}

/// Op 164 (0x124FC): for i = 0 .. w / 2 - 1 the columns left + i and right - i go black (FillRect 1 x h), then a
/// wait. The result has one screen per wait.
pub fn close(screen: &[u8], r: Rect) -> Vec<Vec<u8>> {
    let mut s = screen.to_vec();
    let right = r.left + r.w - 1;
    let mut out = Vec::new();
    for i in 0..r.w / 2 {
        col_black(&mut s, r.left + i, r.top, r.h);
        col_black(&mut s, right - i, r.top, r.h);
        out.push(s.clone());
    }
    out
}

/// Op 165 (0x1259C): `view` = the new view picture (w x h, row 0 at the top; the original draws it into the back
/// buffer at (32, 28)). With half = h / 2, for d = 0 .. half - 1 view rows half - d and half + d go to screen rows
/// top + half - d and top + half + d (w bytes each), then a wait. View row 0 (and row h - 1 when h is odd) never
/// reaches the screen (original quirk).
pub fn open(screen: &[u8], view: &[u8], r: Rect) -> Vec<Vec<u8>> {
    let mut s = screen.to_vec();
    let half = r.h / 2;
    let mut out = Vec::new();
    let row = |s: &mut Vec<u8>, src: i32, dst: i32| {
        let (a, b) = ((src * r.w) as usize, (dst * 320 + r.left) as usize);
        if let (Some(v), Some(d)) = (view.get(a..a + r.w as usize), s.get_mut(b..b + r.w as usize)) {
            d.copy_from_slice(v);
        }
    };
    for d in 0..half {
        row(&mut s, half - d, r.top + half - d);
        row(&mut s, half + d, r.top + half + d);
        out.push(s.clone());
    }
    out
}

/// Plan D part 3 (#98 Insert #15658, B14): op 164 on a w x h picture of its own (the ui_revamp shown view, row
/// 0 at the top) in `steps` steps, the step count of the 1.13b view (its width / 2): after step i the
/// ceil((i + 1) (w / 2) / steps) columns at each side are black (the last step: w / 2 at each side, as 1.13b).
pub fn close_in(pic: &[u8], w: i32, h: i32, steps: i32) -> Vec<Vec<u8>> {
    let mut s = pic.to_vec();
    let mut out = Vec::new();
    let mut done = 0;
    for i in 0..steps.max(0) {
        let n = ((i + 1) * (w / 2) + steps - 1) / steps;
        for c in done..n {
            for x in [c, w - 1 - c] {
                for y in 0..h {
                    if let Some(p) = s.get_mut((y * w + x) as usize) {
                        *p = 0;
                    }
                }
            }
        }
        done = done.max(n);
        out.push(s.clone());
    }
    out
}

/// Plan D part 3 (B14): op 165 on a w x h picture of its own in `steps` steps (1.13b: its view height / 2): from
/// `old`, the rows of `new` round the middle row half = h / 2 come in, after step d rows half - m .. half + m with
/// m = ceil((d + 1) (half - 1) / steps) (the last step: rows 1 .. 2 half - 1; row 0 never comes, the 1.13b quirk).
pub fn open_in(old: &[u8], new: &[u8], w: i32, h: i32, steps: i32) -> Vec<Vec<u8>> {
    let mut s = old.to_vec();
    let half = h / 2;
    let mut out = Vec::new();
    for d in 0..steps.max(0) {
        let m = ((d + 1) * (half - 1) + steps - 1) / steps;
        for y in (half - m).max(0)..(half + m + 1).min(h) {
            let a = (y * w) as usize;
            if let (Some(v), Some(t)) = (new.get(a..a + w as usize), s.get_mut(a..a + w as usize)) {
                t.copy_from_slice(v);
            }
        }
        out.push(s.clone());
    }
    out
}

/// The black columns at the left and at the right side of a w x h picture (whole black columns from each side).
pub fn black_sides(pic: &[u8], w: i32, h: i32) -> (i32, i32) {
    let col = |x: i32| (0..h).all(|y| pic.get((y * w + x) as usize) == Some(&0));
    let l = (0..w).take_while(|&x| col(x)).count() as i32;
    let r = (0..w).rev().take_while(|&x| col(x)).count() as i32;
    (l, r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wipes_in_a_picture_of_its_own() {
        // A 896 x 602 shown view in the 1.13b step counts (224 / 2, 168 / 2).
        let (w, h) = (896, 602);
        let pic = vec![7u8; (w * h) as usize];
        let c = close_in(&pic, w, h, 112);
        assert_eq!(c.len(), 112);
        assert_eq!(black_sides(&c[0], w, h), (4, 4));
        assert_eq!(black_sides(&c[55], w, h), (224, 224));
        assert!(c[111].iter().all(|&v| v == 0));
        // An odd width keeps its middle column, as 1.13b.
        let c = close_in(&vec![7u8; 5 * 3], 5, 3, 2);
        assert_eq!(c[1].iter().filter(|&&v| v == 7).count(), 3);
        let new = vec![5u8; (w * h) as usize];
        let o = open_in(&c111(w, h), &new, w, h, 84);
        assert_eq!(o.len(), 84);
        let rows = |p: &[u8]| (0..h).filter(|&y| p[(y * w) as usize] == 5).collect::<Vec<_>>();
        assert_eq!(rows(&o[0]), (297..=305).collect::<Vec<_>>());
        assert_eq!(rows(&o[83]), (1..=601).collect::<Vec<_>>());
    }

    fn c111(w: i32, h: i32) -> Vec<u8> {
        vec![0u8; (w * h) as usize]
    }

    #[test]
    fn wipes() {
        let r = Rect { left: 48, top: 14, w: 224, h: 168 };
        let scr = vec![7u8; 64000];
        let c = close(&scr, r);
        assert_eq!(c.len(), 112);
        assert!(c[111][14 * 320 + 48..14 * 320 + 272].iter().all(|&v| v == 0));
        assert_eq!(c[0][14 * 320 + 49], 7);
        let view = vec![5u8; 224 * 168];
        let o = open(&c[111], &view, r);
        assert_eq!(o.len(), 84);
        assert_eq!(o[83][14 * 320 + 48], 0);
        assert_eq!(o[83][15 * 320 + 48], 5);
        assert_eq!(o[83][181 * 320 + 48], 5);
    }
}
