//! The look of each A.I.M. merc (Insert #16906 part 2, wishlist #41): body shape, skin, haircut and hair colour, and the
//! colour maps. The table is `roster.py` MERCS of local-ai-stack `system/ja1bodies` (#138): the shape comes from the
//! body number of the profile (byte +0x49), the rest from the A.I.M. face and the bio.
use super::{is_hair, is_skin, Cut, Shape};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Skin {
    Light,
    Tan,
    Brown,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hair {
    Black,
    Brown,
    Blond,
    Red,
    White,
    Grey,
    /// Brown five steps darker: Beth (brown on tan skin looks like skin), Fox (the contrast of her A.I.M. face).
    DarkBrown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Look {
    /// The game's colour table of the merc (profile byte +0x48, record byte +0x17B).
    pub colour: u8,
    pub shape: Shape,
    pub skin: Skin,
    pub cut: Cut,
    pub hair: Hair,
}

/// The look of the soldier in `slot` with profile `profile`: only the 60 A.I.M. mercs on the player's side have one.
/// Enemies, guards, natives and the Deadly Games mercs (67, 69..76) keep the game's body and colours.
pub fn look_of(slot: usize, profile: u8) -> Option<&'static Look> {
    if slot < 8 { LOOKS.get(profile as usize) } else { None }
}

/// The game table of a merc with a look for the pixels that are no hair and no skin: 7 and 8 also darken the skin
/// shades of the outfit, so the merc takes table 1 (the same outfit).
pub fn outfit_table(colour: u8) -> u8 {
    if matches!(colour, 7 | 8) { 1 } else { colour }
}

/// The final colour of a hair or skin pixel (no game table runs after it); None = the game table draws the pixel.
pub fn look_colour(map: &[u8; 256], v: u8) -> Option<u8> {
    (is_hair(v) || is_skin(v)).then(|| map[v as usize])
}

/// The colour map of every pair of skin and hair, identity outside the hair and skin indices.
pub struct Colours([[[u8; 256]; 7]; 4]);

impl Colours {
    /// `pal` = the palette of tileset 0 as RGB bytes, `remap` = the remap tables of JAGGED.DAT.
    pub fn new(pal: &[u8; 768], remap: &[[u8; 256]]) -> Colours {
        let skins = [None, Some([0.84, 0.68, 0.52]), Some([0.62, 0.46, 0.34]), None].map(|m| m.map(|m| tint(pal, remap, m)));
        let grey = ramp(pal, &HAIR_GREY);
        Colours(std::array::from_fn(|s| {
            std::array::from_fn(|h| {
                std::array::from_fn(|i| {
                    let v = i as u8;
                    if is_hair(v) {
                        // the hair colours are the game's own (tables 1..5); only grey and dark brown are new
                        if h == Hair::Grey as usize {
                            grey[i]
                        } else if h == Hair::DarkBrown as usize {
                            remap[2][(i + 5).min(0x0A)]
                        } else {
                            remap[h + 1][i]
                        }
                    } else if is_skin(v) {
                        match &skins[s] {
                            Some(m) => m[i],
                            None if s == Skin::Dark as usize => remap[7][i],
                            None => v,
                        }
                    } else {
                        v
                    }
                })
            })
        }))
    }
    pub fn map(&self, skin: Skin, hair: Hair) -> &[u8; 256] {
        &self.0[skin as usize][hair as usize]
    }
}

const HAIR_GREY: [u8; 8] = [0x67, 0x68, 0x69, 0x6A, 0x6B, 0x6C, 0x6D, 0x6E];

fn rgb(pal: &[u8; 768], i: u8) -> [f64; 3] {
    [0, 1, 2].map(|k| pal[i as usize * 3 + k] as f64)
}

/// The hair indices onto `to`, each at the same brightness rank.
fn ramp(pal: &[u8; 768], to: &[u8]) -> [u8; 256] {
    let ranked = |v: &mut Vec<u8>| {
        let lum = |i: u8| {
            let [r, g, b] = rgb(pal, i);
            0.3 * r + 0.59 * g + 0.11 * b
        };
        v.sort_by(|&a, &b| lum(b).total_cmp(&lum(a)));
    };
    let mut from: Vec<u8> = (0..=255).filter(|&v| is_hair(v)).collect();
    let mut to = to.to_vec();
    ranked(&mut from);
    ranked(&mut to);
    let mut m: [u8; 256] = std::array::from_fn(|i| i as u8);
    for (k, &i) in from.iter().enumerate() {
        m[i as usize] = to[(k as f64 * (to.len() - 1) as f64 / (from.len() - 1) as f64).round_ties_even() as usize];
    }
    m
}

/// Each skin colour times `mul`, then the nearest palette colour that the outfit tables 1..6 leave alone.
fn tint(pal: &[u8; 768], remap: &[[u8; 256]], mul: [f64; 3]) -> [u8; 256] {
    let free: Vec<u8> = (0x20..0x60).chain(0xB3..0xC0).filter(|&v: &u8| (1..7).all(|k| remap[k][v as usize] == v)).collect();
    let far = |v: u8, want: [f64; 3]| {
        let c = rgb(pal, v);
        (0..3).map(|k| (c[k] - want[k]).powi(2)).sum::<f64>()
    };
    std::array::from_fn(|i| {
        let c = rgb(pal, i as u8);
        let want = std::array::from_fn(|k| c[k] * mul[k]);
        // the first of two equal distances, as the reference
        free.iter().copied().min_by(|&a, &b| far(a, want).total_cmp(&far(b, want))).unwrap_or(i as u8)
    })
}

const fn look(colour: u8, shape: Shape, skin: Skin, cut: Cut, hair: Hair) -> Look {
    Look { colour, shape, skin, cut, hair }
}

/// By profile 0..59.
pub const LOOKS: [Look; 60] = {
    use Hair::{Black, Blond, Grey, Red, White};
    use Shape::*;
    use Skin::{Dark, Light, Tan};
    [
        look(8, TallSlim, Dark, Cut::Short, Black), // 0 Needle
        look(2, Average, Light, Cut::Short, Hair::Brown), // 1 Gary
        look(5, Short, Skin::Brown, Cut::Balding, White), // 2 Sam
        look(2, Average, Light, Cut::Long, Hair::Brown), // 3 Boss
        look(2, TallSlim, Light, Cut::Short, Hair::Brown), // 4 Smoke
        look(6, TallSlim, Light, Cut::Bald, Hair::Brown), // 5 Jimmy
        look(1, Short, Tan, Cut::Short, Black), // 6 Doc
        look(2, TallSlim, Light, Cut::Short, Hair::Brown), // 7 Wink
        look(2, ShortSlim, Tan, Cut::Long, Hair::DarkBrown), // 8 Beth
        look(2, Average, Light, Cut::Short, Hair::Brown), // 9 Lynx
        look(2, Average, Light, Cut::Short, Hair::Brown), // 10 Bud
        look(7, TallWoman, Dark, Cut::Ponytail, Black), // 11 Vicki
        look(2, Average, Light, Cut::Long, Hair::Brown), // 12 Larry
        look(1, Average, Light, Cut::Short, Black), // 13 Ears
        look(5, Average, Light, Cut::Balding, White), // 14 Moses
        look(6, Average, Light, Cut::Bald, Hair::Brown), // 15 Screw
        look(3, Average, Light, Cut::Short, Blond), // 16 Grunty
        look(1, Average, Light, Cut::Short, Black), // 17 Rusty
        look(1, Strong, Light, Cut::Short, Hair::Brown), // 18 Ivan
        look(5, Average, Light, Cut::Balding, White), // 19 Bernie
        look(2, Average, Light, Cut::Short, Black), // 20 Reuban
        look(5, Average, Light, Cut::Balding, White), // 21 Pops
        look(2, TallSlim, Light, Cut::Short, Hair::Brown), // 22 Kelly
        look(1, Short, Tan, Cut::Short, Black), // 23 Tex
        look(1, Short, Tan, Cut::Short, Black), // 24 Fidel
        look(2, Short, Light, Cut::Short, Hair::Brown), // 25 Hurl
        look(4, Average, Light, Cut::Balding, Red), // 26 Biff
        look(2, Strong, Light, Cut::Short, Hair::Brown), // 27 Spike
        look(7, TallSlim, Skin::Brown, Cut::Short, Hair::Brown), // 28 Raffi
        look(2, TallWoman, Light, Cut::Long, Hair::DarkBrown), // 29 Fox
        look(2, TallSlim, Light, Cut::Short, Hair::Brown), // 30 Sidney
        look(2, TallSlim, Light, Cut::Short, Hair::Brown), // 31 Mike
        look(1, Short, Tan, Cut::Short, Black), // 32 Hector
        look(1, Strong, Light, Cut::Short, Black), // 33 Snake
        look(7, Average, Dark, Cut::Short, Black), // 34 Ice
        look(2, TallSlim, Light, Cut::Balding, Hair::Brown), // 35 Speck
        look(1, Short, Light, Cut::Short, Black), // 36 Weasel
        look(2, Average, Light, Cut::Short, Hair::Brown), // 37 Leech
        look(2, TallSlim, Light, Cut::Short, Hair::Brown), // 38 Cliff
        look(1, Average, Light, Cut::Short, Black), // 39 Hitman
        look(2, Average, Light, Cut::Short, Hair::Brown), // 40 Lance
        look(2, Average, Light, Cut::Short, Hair::Brown), // 41 Stella
        look(5, Average, Light, Cut::Short, White), // 42 Eli
        look(2, Average, Light, Cut::Short, Hair::Brown), // 43 Elroy
        look(2, Strong, Light, Cut::Short, Hair::Brown), // 44 Wolf
        look(6, TallSlim, Light, Cut::Bald, Hair::Brown), // 45 Skitz
        look(2, Short, Light, Cut::Short, Hair::Brown), // 46 Wally
        look(2, Average, Light, Cut::Long, Hair::Brown), // 47 Static
        look(2, ShortFat, Tan, Cut::Balding, Hair::Brown), // 48 Turtle
        look(8, TallSlim, Dark, Cut::Short, Grey), // 49 Len
        look(2, Strong, Light, Cut::Short, Hair::Brown), // 50 Kaboom
        look(1, TallSlim, Dark, Cut::Short, Black), // 51 Magic
        look(8, Strong, Dark, Cut::Short, Black), // 52 Rev
        look(3, ShortSlim, Light, Cut::Long, Blond), // 53 Sparky
        look(2, Average, Light, Cut::Short, Hair::Brown), // 54 Mitch
        look(3, Strong, Light, Cut::Long, Blond), // 55 Scully
        look(5, ShortFat, Light, Cut::Short, White), // 56 Carp
        look(2, Strong, Light, Cut::Short, Hair::Brown), // 57 It
        look(1, Short, Tan, Cut::Short, Black), // 58 Vinny
        look(2, Average, Light, Cut::Short, Grey), // 59 Bob
    ]
};
