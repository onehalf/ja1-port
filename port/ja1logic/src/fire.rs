//! Slice 2c part 3: Line of fire (docs/spec/ai.md "Line of fire", "Exact procedure"; library op 42 fire_line).
//!
//! A child module of `ai`. Inner calls are host calls: direction (6), hit_test (48), sight_line (49), div_zero
//! (47) and the host random.
use super::search::{px, py, s16, step};
use super::{f, op, Ai};

const ITEM_B1B3: usize = 0x1B3;

/// vt(x, y) = cdiv(x, 16) + cdiv(y, 14) × 56: the tile under a pixel.
pub(super) fn vt(x: i32, y: i32) -> i32 {
    x / 16 + (y / 14) * 56
}

/// SPEC GAP: "Repeat" has no end other than reaching T or leaving the map; a path that never does (not possible
/// for a T on the map) stops after this many pixels with result 0.
const MAX_PIXELS: i32 = 1 << 20;

impl Ai {
    /// Line of fire of this soldier to tile t (s16) with the thrown flag: the chance in %.
    pub(super) fn line_of_fire(&self, t: i32, thrown: u8) -> i32 {
        let me = self.slot();
        let t = s16(t);
        // 1.
        let my = s16(self.rd16(f::TILE) as i32);
        if my == t {
            return 100;
        }
        // 2.
        let (tx, ty) = (px(t) + 2, py(t) + 4);
        let mut x = s16(self.rd16(f::X2) as i32) + 2;
        let mut y = s16(self.rd16(f::Y2) as i32) + 4;
        // 3.
        let d = (self.call(op::DIRECTION, &[x, y, tx, ty]) as u8) as i32;
        // 4.
        let dist = (x - tx).abs().max((y - ty).abs());
        // 5.
        let mut skip: u8 = 0;
        if self.call(op::SIGHT_LINE, &[me, x, y, t, tx, ty, 0, 0x0E, 0x40]) != 0 {
            skip = dist as u8;
        }
        // 6.
        let item = if thrown != 0 { 1 } else { self.rd8(f::ITEMS) };
        let throw = self.item_kind(item) == super::KIND_THROW;
        // 7.
        let (cap, down, mut h, mut slope);
        if throw {
            cap = if self.rd8(ITEM_B1B3) == 3 { 9000 } else { 22000 };
            h = 8000;
            let half = dist / 2;
            slope = (self.cdiv((cap - 8000) * 2, half) + 1) / 2;
            down = (self.cdiv(-cap * 2, half) - 1) / 2;
        } else {
            cap = 0;
            down = 0;
            h = self.random(1001) + 4500;
            let e = 4000 - h;
            slope = (self.cdiv(e * 2, dist) + if e >= 0 { 1 } else { -1 }) / 2;
        }
        // 8.
        let (mut ax, mut ay) = (tx - x, ty - y);
        let sx = if ax < 0 { -1 } else { 1 };
        let sy = if ay < 0 { -1 } else { 1 };
        ax = ax.abs();
        ay = ay.abs();
        let (major, minor, mx, myy) = if ax >= ay { (ax, ay, sx, 0) } else { (ay, ax, 0, sy) };
        let mut err = 2 * minor - major;
        // 9.
        let mut prev = vt(x, y);
        let mut flown = 0;
        let mut pct = 100;
        // 10.
        while flown < MAX_PIXELS {
            // a.
            if err < 0 {
                x += mx;
                y += myy;
                err += 2 * minor;
            } else {
                x += sx;
                y += sy;
                err += 2 * minor - 2 * major;
            }
            // b.
            let tt = vt(x, y);
            flown += 1;
            h = (h + slope).max(0);
            if cap != 0 && h > cap {
                h = cap;
                slope = down;
            }
            // c.
            if tt != prev && tt != my {
                if step(prev, tt.wrapping_sub(prev)) != tt {
                    return 0;
                }
                prev = tt;
            }
            // d.
            if tt != my {
                // The out record starts as skip and chance 100 (unchanged unless hit_test writes them).
                let mut out = [skip, 0, 0, 0, 100, 0, 0, 0];
                let res = self.call_out(op::HIT_TEST, &[h, x, y, flown, d, skip as i32, cap, t, 1], &mut out);
                skip = out[0];
                let chance = i32::from_le_bytes([out[4], out[5], out[6], out[7]]);
                if res != 0 {
                    return if tt == t { pct } else { 0 };
                }
                pct = pct.wrapping_mul(chance) / 100;
            }
            // e.
            if tt == t {
                return pct;
            }
        }
        0
    }
}

// ---- #74 mod (aim_chance setting): the way of the real bullet, for the label ----
thread_local! {
    /// The draw of `preview_random`: the value it gives and the range of the last call (0 = no call yet).
    static DRAW: std::cell::Cell<(i32, i32)> = const { std::cell::Cell::new((0, 0)) };
}

/// The random function of the previews (the game's own source does not move): the value set in DRAW, 0 when none is set.
pub(super) unsafe extern "C" fn preview_random(_ctx: *mut std::ffi::c_void, n: i32) -> i32 {
    DRAW.with(|d| {
        let v = d.get().0;
        d.set((v, n));
        v
    })
}

/// `f` with draw `v`: its result and the range of its random call (0 = it made none).
fn drawn<T>(v: i32, f: impl FnOnce() -> T) -> (T, i32) {
    DRAW.with(|d| d.set((v, 0)));
    let r = f();
    let n = DRAW.with(|d| d.replace((0, 0)).1);
    (r, n)
}

/// End heights of a bullet at a soldier (Fire gun step 4 b): 16 of 20 are 2500..4999, 3 are 5000..6000, 1 is 0..2499.
/// One value from the middle of each twentieth.
const END_HEIGHTS: [i32; 20] = [
    2578, 2734, 2890, 3046, 3203, 3359, 3515, 3671, 3828, 3984, 4140, 4296, 4453, 4609, 4765, 4921, 5166, 5500, 5833, 1250,
];
/// Start heights (Launch step 4: 4500 + Random(1001)), one from the middle of each fifth.
const START_HEIGHTS: [i32; 5] = [4600, 4800, 5000, 5200, 5400];

impl Ai {
    /// The chance in % (0..100) that a bullet whose roll is a hit reaches `tile`: the bullet of Fire gun, Launch and
    /// Projectile step on its real line, with the game's own hit test on each pixel. The mean over the heights above;
    /// where the hit test draws a random number, every value it can draw counts. Line of fire (above) is only the AI's
    /// estimate: with the draws of the old preview a merc close to the shooter counted as a wall.
    /// The caller gives `preview_random` as the host's random function.
    pub(super) fn bullet_path(&self, tile: i32) -> i32 {
        let t = s16(tile);
        let w = |o: usize| s16(self.rd16(o) as i32);
        if !(0..super::TILES as i32).contains(&t) || w(f::TILE) == t {
            return 100;
        }
        let occ = self.a_occupant(t) as usize;
        let (sx, sy) = (w(f::X2) + 2, w(f::Y2) + 4);
        let facing = self.aim_dir(t).0;
        let (ex, ey, ends) = self.bullet_end(t, occ, facing);
        let dist = (sx - ex).abs().max((sy - ey).abs());
        // Launch step 9: a near end point is hit at once.
        if dist <= 20 {
            return 100;
        }
        let skip = self.bullet_skip(t, occ, (sx, sy), (ex, ey));
        let mut sum = 0.0;
        for &end in &ends {
            for &start in &START_HEIGHTS {
                sum += self.fly((sx, sy, start), (ex, ey, end), dist, t, facing, skip);
            }
        }
        (100.0 * sum / (ends.len() * START_HEIGHTS.len()) as f64).round() as i32
    }

    /// Launch step 9: a bullet whose end point is at most 20 pixels away (the next tile) hits at once, and the end point of a
    /// missed roll moves only a few pixels there, so the shot hits with any roll. Not for a burst (each miss flies on).
    pub(super) fn sure_shot(&self, tile: i32) -> bool {
        let t = s16(tile);
        let w = |o: usize| s16(self.rd16(o) as i32);
        if !(0..super::TILES as i32).contains(&t) || w(f::TILE) == t || self.burst_mode() {
            return false;
        }
        let (ex, ey, _) = self.bullet_end(t, self.a_occupant(t) as usize, self.aim_dir(t).0);
        (2..=20).contains(&(w(f::X2) + 2 - ex).abs().max((w(f::Y2) + 4 - ey).abs()))
    }

    /// Fire gun step 4: the end point of the bullet and its end heights. Open ground with no seen soldier counts as a tile
    /// where a soldier stands: the real bullet at one that nobody sees has his heights, and the label must not tell
    /// that he is there (at ground with nobody the bullet falls to the floor, which tells the player nothing).
    fn bullet_end(&self, t: i32, occ: usize, facing: u8) -> (i32, i32, Vec<i32>) {
        if occ < super::SLOTS {
            let w = |o: usize| s16(self.rd16_of(occ, o) as i32);
            let a = self.a_anim_of(occ);
            let low = a <= 3 || a >= 0x39;
            return (w(0x116) + 2, w(0x118) + 4, END_HEIGHTS.iter().map(|&h| if low { h / 6 } else { h }).collect());
        }
        let object = self.empty_end(t);
        if object == 0 {
            return (px(t) + 2, py(t) + 4, END_HEIGHTS.to_vec());
        }
        let dy = match facing {
            1 | 2 | 8 => 5,
            4..=6 => -5,
            _ => 0,
        };
        (px(t), py(t) + dy, vec![object])
    }

    /// Attack go step 4: the first `skip` pixels in which walls and windows do not stop the bullet (0 = none).
    fn bullet_skip(&self, t: i32, occ: usize, from: (i32, i32), end: (i32, i32)) -> u8 {
        let (x, y) = (from.0 - 2, from.1 - 4);
        let far = |a: (i32, i32)| (x - a.0).abs().max((y - a.1).abs()) as u8;
        if occ >= super::SLOTS || (occ < 0x28 && self.slot() < 0x28) {
            let last = if occ >= super::SLOTS { 0x40 } else { occ as i32 };
            let sees = self.call(op::SIGHT_LINE, &[self.slot(), from.0, from.1, t, end.0, end.1, 0x58, 14, last]) != 0;
            return if sees { far(end) } else { 0 };
        }
        let i = if occ >= 0x28 { occ - 0x28 } else { occ };
        if self.rd8(0x13A + i) == 1 { far((end.0 - 2, end.1 - 4)) } else { 0 }
    }

    /// One flight (Launch step 5, Projectile step 3): the chance 0..1 that the bullet stops in tile `t`.
    fn fly(&self, from: (i32, i32, i32), end: (i32, i32, i32), dist: i32, t: i32, dir: u8, mut skip: u8) -> f64 {
        let me = s16(self.rd16(f::TILE) as i32);
        let (mut x, mut y, mut h) = from;
        let d = end.2 - h;
        let slope = self.cdiv((if d < 0 { -1 } else { 1 }) + self.cdiv(2 * d, dist), 2);
        let (ax, ay) = ((end.0 - x).abs(), (end.1 - y).abs());
        let (mx, my) = (if end.0 < x { -1 } else { 1 }, if end.1 < y { -1 } else { 1 });
        let (major, minor) = (ax.max(ay), ax.min(ay));
        let mut err = 2 * minor - major;
        let mut prev = vt(x, y);
        let (mut alive, mut hit) = (1.0, 0.0);
        // An empty tile has no body that stops the bullet: it counts when the bullet comes to its end point.
        let empty = self.a_occupant(t) as usize >= super::SLOTS;
        for flown in 1..=dist + 2 {
            if err < 0 {
                x += if ax < ay { 0 } else { mx };
                y += if ax < ay { my } else { 0 };
                err += 2 * minor;
            } else {
                x += mx;
                y += my;
                err += 2 * minor - 2 * major;
            }
            h = (h + slope).max(0);
            let tt = vt(x, y);
            if tt == me {
                continue;
            }
            if tt != prev {
                if step(prev, tt.wrapping_sub(prev)) != tt {
                    return hit;
                }
                prev = tt;
            }
            if skip as i32 <= flown {
                skip = 0;
            }
            if empty && tt == t && flown >= dist {
                return hit + alive;
            }
            let test = |v: i32| drawn(v, || self.hit_test(h, x, y, flown, dir, skip, 0, t, 1, skip, 0));
            let ((stop, next, _), n) = test(0);
            let (mut stops, mut go) = ((stop != 0) as i32, (stop == 0).then_some(next));
            for v in 1..n {
                let (stop, next, _) = test(v).0;
                stops += (stop != 0) as i32;
                go = go.or((stop == 0).then_some(next));
            }
            let part = alive * stops as f64 / n.max(1) as f64;
            if tt == t {
                hit += part;
            }
            alive -= part;
            match go {
                Some(s) if alive > 0.0005 => skip = s,
                _ => return hit,
            }
        }
        hit
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tile_under_pixel() {
        assert_eq!(vt(0, 0), 0);
        assert_eq!(vt(16, 14), 57);
        assert_eq!(vt(-1, 0), 0);
    }
}
