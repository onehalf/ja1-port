//! Mods gun_roles and burst (Insert #16242 part 5, pictures #123 round 3): the picture of a shot. A light trail behind each
//! bullet of a burst, a short pale one behind each pellet, smoke at the muzzle of a shotgun. Drawing only: the dots come
//! from the game state and the game clock, never from the game's random numbers. A single bullet stays the 1.13b dot.
use crate::mapdesk::{nearest, Rgb};
use ja1logic::guns::{Flash, Muzzle, SMOKE_MS, SPARK_MS};

/// One dot: the place (world pixels), the colour and its part of the mix (0..1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dot {
    pub x: i32,
    pub y: i32,
    pub c: Rgb,
    pub f: f32,
}

/// Pixels of a trail: a burst, a pellet.
pub const BURST_TAIL: i32 = 16;
pub const PELLET_TAIL: i32 = 5;
const HEAD: Rgb = (255, 255, 200);
const BURST_BODY: Rgb = (255, 190, 60);
const PELLET_BODY: Rgb = (230, 230, 220);
const SMOKE: Rgb = (200, 200, 190);
const JOIN: f32 = 40.0;
const SMOKE_DOTS: usize = 46;

/// The trail of a bullet at `at` that left the gun at `muzzle`: from the bullet back to the muzzle, weaker with the
/// distance, and the dark dot on the ground under the bullet.
pub fn trail(muzzle: (i32, i32), at: (i32, i32), burst: bool) -> Vec<Dot> {
    let (tail, body) = if burst { (BURST_TAIL, BURST_BODY) } else { (PELLET_TAIL, PELLET_BODY) };
    let (dx, dy) = ((muzzle.0 - at.0) as f32, (muzzle.1 - at.1) as f32);
    let len = dx.hypot(dy);
    let mut out = vec![Dot { x: at.0, y: at.1 + 11, c: (0, 0, 0), f: 0.55 }];
    for k in (0..=tail).filter(|&k| k as f32 <= len) {
        let q = if k == 0 { 0.0 } else { k as f32 / len };
        let f = 1.0 - 0.9 * k as f32 / (tail + 1) as f32;
        out.push(Dot { x: at.0 + (dx * q).round() as i32, y: at.1 + (dy * q).round() as i32, c: if k < 2 { HEAD } else { body }, f });
    }
    out
}

/// The muzzle `step` pixels away (a merc look with a lower gun). The line of the bullets stays, so `off` changes too.
pub fn moved(m: Muzzle, step: (i32, i32)) -> Muzzle {
    Muzzle { at: (m.at.0 + step.0, m.at.1 + step.1), off: (m.off.0 + step.0, m.off.1 + step.1), ..m }
}

/// The drawn place of bullet `j` of the shot (0 = the one in the soldier record). Pellets that hit all fly to one point; the
/// picture fans them out by up to 3.5 degrees, inside the cone. Over the first JOIN pixels the picture comes from the gun tip
/// down to the line of the bullets.
pub fn fan(m: &Muzzle, at: (i32, i32), j: usize) -> (i32, i32) {
    let k = if m.burst { 0.0 } else { [0.0, 0.03, -0.03, 0.06][j % 4] };
    let (dx, dy) = ((at.0 - m.at.0 + m.off.0) as f32, (at.1 - m.at.1 + m.off.1) as f32);
    let n = (1.0 - dx.hypot(dy) / JOIN).max(0.0);
    (at.0 + (m.off.0 as f32 * n - dy * k).round() as i32, at.1 + (m.off.1 as f32 * n + dx * k).round() as i32)
}

/// The picture of the spark (413 + it) at this age: the last two of the 1.13b bullet puff.
pub fn spark(age: i32) -> Option<usize> {
    match age / SPARK_MS {
        0 => Some(0x7A),
        1 => Some(0x7B),
        _ => None,
    }
}

/// The smoke of a shotgun: a thin cloud that grows along the shot, rises and fades. The same dots on each frame.
pub fn smoke(s: &Flash) -> Vec<Dot> {
    if !s.smoke || s.age < SPARK_MS || s.age >= SMOKE_MS {
        return vec![];
    }
    let t = s.age as f32 / SPARK_MS as f32;
    let len = (s.dir.0 as f32).hypot(s.dir.1 as f32).max(1.0);
    let (ux, uy) = (s.dir.0 as f32 / len, s.dir.1 as f32 / len);
    let mut seed = 5u32;
    let mut r = || {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (seed >> 16 & 0x7FFF) as f32 / 32768.0
    };
    (0..SMOKE_DOTS)
        .map(|_| {
            let far = r() * (3.0 + t * 1.2);
            let (s1, c1) = (r() * 0.8 - 0.4).sin_cos();
            let (a, b) = (3.0 + t * 0.6 + far * c1 * 1.3, far * s1);
            Dot { x: s.at.0 + (ux * a - uy * b).round() as i32, y: s.at.1 + (uy * a + ux * b - t * 0.3).round() as i32,
                  c: SMOKE, f: 0.6 - 0.065 * t }
        })
        .collect()
}

/// The palette entry for dot `d` over the pixel `under`.
pub fn mix(pal: &[u8; 768], under: u8, d: &Dot) -> u8 {
    let u = &pal[3 * under as usize..3 * under as usize + 3];
    let m = |a: u8, b: u8| (a as f32 * (1.0 - d.f) + b as f32 * d.f) as u8;
    nearest(pal, (m(u[0], d.c.0), m(u[1], d.c.1), m(u[2], d.c.2)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A lower gun moves the start of the trail; far from the gun the bullets fly on the same line.
    #[test]
    fn a_moved_muzzle_keeps_the_line() {
        let m = Muzzle { at: (100, 50), off: (0, -8), burst: true };
        let low = moved(m, (1, 2));
        assert_eq!((low.at, low.off, low.burst), ((101, 52), (1, -6), true));
        assert_eq!((fan(&low, (180, 58), 0), fan(&low, (100, 58), 0)), (fan(&m, (180, 58), 0), low.at));
    }

    /// The trail lies between the bullet and the muzzle, never behind the muzzle, and gets weaker.
    #[test]
    fn a_trail_ends_at_the_muzzle() {
        for (burst, tail) in [(true, 16), (false, 5)] {
            let t = trail((100, 50), (160, 50), burst);
            assert_eq!((t[0].y, t.len()), (61, tail + 2));
            assert!(t[1..].iter().enumerate().all(|(k, d)| (d.x, d.y) == (160 - k as i32, 50)));
            assert!(t[1..].windows(2).all(|w| w[1].f < w[0].f));
            assert_eq!(t[3].c, if burst { BURST_BODY } else { PELLET_BODY });
            let near = trail((100, 50), (97, 50), burst);
            assert_eq!(near[1..].iter().map(|d| d.x).collect::<Vec<_>>(), [97, 98, 99, 100]);
            assert_eq!(trail((9, 9), (9, 9), burst).len(), 2);
        }
    }

    /// Pellets on one line show side by side; the first one and a burst stay where they are.
    #[test]
    fn pellets_fan_out() {
        let f = |at, burst| [0, 1, 2, 3].map(|j| fan(&Muzzle { at: (100, 50), off: (0, 0), burst }, at, j));
        assert_eq!(f((200, 50), false), [(200, 50), (200, 53), (200, 47), (200, 56)]);
        assert_eq!(f((100, 150), false), [(100, 150), (97, 150), (103, 150), (94, 150)]);
        assert_eq!(f((200, 50), true), [(200, 50); 4]);
        // the line starts at (100, 58), 8 pixels under the tip
        let m = Muzzle { at: (100, 50), off: (0, -8), burst: true };
        assert_eq!([100, 120, 140, 180].map(|x| fan(&m, (x, 58), 0).1), [50, 54, 58, 58]);
    }

    /// Two pictures of 50 ms; the smoke starts after the first one, stays in front of the gun and fades.
    #[test]
    fn spark_and_smoke_by_the_clock() {
        assert_eq!([0, 49, 50, 99, 100].map(spark), [Some(0x7A), Some(0x7A), Some(0x7B), Some(0x7B), None]);
        let at = |age, smoke| Flash { slot: 0, at: (100, 100), dir: (-30, 0), smoke, age };
        assert!(smoke(&at(100, false)).is_empty() && smoke(&at(40, true)).is_empty() && smoke(&at(450, true)).is_empty());
        let (a, b) = (smoke(&at(50, true)), smoke(&at(440, true)));
        assert_eq!((a.len(), &a), (46, &smoke(&at(50, true))));
        assert!(a.iter().chain(&b).all(|d| d.x < 100 && d.x > 70 && (d.y - 100).abs() < 10));
        assert!(b[0].f < a[0].f && b[0].f > 0.0);
    }

    /// A trail that goes down and to the left: each dot on the line, the first two bright; the gun tip beside the line.
    #[test]
    fn a_trail_on_a_slope() {
        let t = trail((100, 50), (130, 90), true);
        let at = |k: usize| (t[k + 1].x, t[k + 1].y, t[k + 1].c);
        assert_eq!([at(0), at(1), at(2)], [(130, 90, HEAD), (129, 89, HEAD), (129, 88, BURST_BODY)]);
        assert_eq!([at(5), at(10), at(15)], [(127, 86, BURST_BODY), (124, 82, BURST_BODY), (121, 78, BURST_BODY)]);
        assert!((t[11].f - (1.0 - 9.0 / 17.0)).abs() < 1e-5);
        // the tip 6 pixels left of the line: half of it is left after 20 of the 40 pixels
        let m = Muzzle { at: (100, 50), off: (-6, 0), burst: true };
        assert_eq!([106, 126, 146].map(|x| fan(&m, (x, 50), 0)), [(100, 50), (123, 50), (146, 50)]);
    }

    /// The smoke goes the way of the shot, and the later cloud is longer, wider and higher.
    #[test]
    fn the_smoke_goes_the_way_of_the_shot() {
        let span = |dir, age| {
            let s = smoke(&Flash { slot: 0, at: (100, 100), dir, smoke: true, age });
            assert!(s.iter().all(|d| d.c == SMOKE));
            let m = |f: fn(&Dot) -> i32| (s.iter().map(f).min().unwrap() - 100, s.iter().map(f).max().unwrap() - 100);
            (m(|d| d.x), m(|d| d.y))
        };
        let got = [((30, 0), 50), ((30, 0), 440), ((-30, 0), 50), ((0, 30), 50), ((0, -30), 50), ((20, 20), 440)].map(|(d, a)| span(d, a));
        assert_eq!(got, [((4, 9), (-2, 1)), ((8, 26), (-7, 1)), ((-9, -4), (-1, 1)), ((-1, 1), (3, 9)), ((-1, 1), (-9, -4)), ((6, 20), (3, 17))]);
        // on a slope the cloud is wide too, to both sides of the line
        let side = smoke(&Flash { slot: 0, at: (100, 100), dir: (20, 20), smoke: true, age: 50 }).iter().map(|d| d.x - d.y).collect::<Vec<_>>();
        assert!(*side.iter().min().unwrap() <= -1 && *side.iter().max().unwrap() >= 1, "{side:?}");
    }

    /// The colour of a dot: its part of the dot colour and the rest of the picture under it, each channel on its own.
    #[test]
    fn a_dot_mixes_with_the_picture() {
        let mut pal = [0u8; 768];
        for (k, c) in [(6, [100, 40, 200]), (2, [125, 70, 150]), (3, [175, 130, 50]), (4, [200, 160, 0]), (5, [150, 100, 100])] {
            pal[3 * k..3 * k + 3].copy_from_slice(&c);
        }
        let dot = |f| Dot { x: 0, y: 0, c: (200, 160, 0), f };
        assert_eq!([0.0, 0.25, 0.5, 0.75, 1.0].map(|f| mix(&pal, 6, &dot(f))), [6, 2, 5, 3, 4]);
    }
}
