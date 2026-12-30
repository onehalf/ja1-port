//! Merc looks (Insert #16906, wishlist #41): the body shapes and haircuts of the A.I.M. mercs, built in memory from the
//! player's own DAT/SH.DAT. Port only: the game draws every soldier with one body.
//!
//! The bodies are no rule: average is the game's own frame, the others are finished pictures (art.rs, art/*_body.png). The
//! haircuts are rules (cuts.rs, hair.rs). The Python reference is local-ai-stack `system/ja1bodies`; tests/rom.rs compares
//! every bank with its sha256.
mod art;
mod cuts;
mod hair;
mod hairstamps;
mod hats;
mod roster;
mod stamps;
pub use hair::hair_layer;
pub use hats::{hat_layer, hat_of, shown_colours, Hat, HatLayer, HatPixel};
pub use roster::{look_colour, look_of, outfit_table, Colours, Hair, Look, Skin, LOOKS};

use crate::soldier::{SoldierBank, SH_COUNT};

/// Frames per facing in SH.DAT; bitmap = (facing - 1) * NF + frame, facings 1..8 = N NE E SE S SW W NW.
pub const NF: usize = 182;
const CLEAR: u8 = 0x18;
const SHADOW: u8 = 0x1C;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shape {
    Average,
    /// Wide shoulders, the waist of the game body (#138).
    Strong,
    /// Up to 2 pixels higher than the game body, and slim.
    TallSlim,
    /// Tall slim with a soft chest: the two tall women.
    TallWoman,
    /// 1 or 2 pixels lower than the game body.
    Short,
    /// The short body with a round belly.
    ShortFat,
    /// The short body, slim, with a soft chest: the two short women.
    ShortSlim,
}

impl Shape {
    fn sheet(self) -> Option<art::Sheet> {
        match self {
            Shape::Average => None,
            Shape::Strong => Some(art::STRONG),
            Shape::TallSlim => Some(art::TALL_SLIM),
            Shape::TallWoman => Some(art::TALL_WOMAN),
            Shape::ShortFat => Some(art::SHORT_FAT),
            Shape::ShortSlim => Some(art::SHORT_SLIM),
            Shape::Short => Some(art::SHORT),
        }
    }

    /// How far the gun tip is from its place on the game body, in the standing shot animations: (right, down).
    pub fn gun_step(self) -> (i32, i32) {
        match self {
            Shape::Average | Shape::Strong => (0, 0),
            Shape::TallSlim | Shape::TallWoman => (-1, -2),
            Shape::Short | Shape::ShortFat | Shape::ShortSlim => (1, 2),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cut {
    Short,
    Long,
    Ponytail,
    Balding,
    Bald,
}

fn is_hair(v: u8) -> bool {
    matches!(v, 0x01..=0x0A)
}
fn is_skin(v: u8) -> bool {
    matches!(v, 0x3D..=0x4F | 0x57..=0x66)
}
fn is_body(v: u8) -> bool {
    v != CLEAR && v != SHADOW
}

/// One bitmap.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Frame {
    w: usize,
    h: usize,
    px: Vec<u8>,
}

impl Frame {
    /// `edge` clear pixels more on every side.
    fn grow(&mut self, edge: usize) {
        let w = self.w + 2 * edge;
        let mut px = vec![CLEAR; w * (self.h + 2 * edge)];
        for (y, r) in self.px.chunks(self.w).enumerate() {
            px[(y + edge) * w + edge..][..self.w].copy_from_slice(r);
        }
        (self.w, self.h, self.px) = (w, self.h + 2 * edge, px);
    }
    fn row(&self, y: usize) -> &[u8] {
        &self.px[y * self.w..(y + 1) * self.w]
    }
    /// The pixel at (y, x); None outside the frame.
    fn get(&self, y: i32, x: i32) -> Option<u8> {
        self.inside(y, x).then(|| self.px[y as usize * self.w + x as usize])
    }
    fn set(&mut self, y: i32, x: i32, v: u8) {
        if self.inside(y, x) {
            self.px[y as usize * self.w + x as usize] = v;
        }
    }
    fn inside(&self, y: i32, x: i32) -> bool {
        (0..self.h as i32).contains(&y) && (0..self.w as i32).contains(&x)
    }
    fn count(&self, y: usize, is: fn(u8) -> bool) -> usize {
        self.row(y).iter().filter(|&&v| is(v)).count()
    }
    /// The first and last column of a class on rows top..=bot.
    fn columns(&self, top: i32, bot: i32, is: fn(u8) -> bool) -> Option<(i32, i32)> {
        let mut found: Option<(i32, i32)> = None;
        for y in top.max(0)..=bot.min(self.h as i32 - 1) {
            for (x, &v) in self.row(y as usize).iter().enumerate() {
                if is(v) {
                    let x = x as i32;
                    found = Some(found.map_or((x, x), |(a, b)| (a.min(x), b.max(x))));
                }
            }
        }
        found
    }
}

/// The frames of a bank with its edge; a pixel past the end of SH.DAT counts as clear.
fn frames(game: &SoldierBank) -> Vec<Frame> {
    let one = |(i, &at): (usize, &usize)| {
        let (w, h) = if i % NF < 0x43 { (20, 20) } else { (32, 28) };
        let (w, h) = (w + 2 * game.edge, h + 2 * game.edge);
        let px = (at..at + w * h).map(|p| game.bank.get(p).copied().unwrap_or(CLEAR)).collect();
        Frame { w, h, px }
    };
    game.offsets.iter().take(SH_COUNT).enumerate().map(one).collect()
}

/// The bank of a shape with a haircut, in the bitmap order of SH.DAT.
pub fn build(game: &SoldierBank, shape: Shape, cut: Cut) -> SoldierBank {
    let mut game = frames(game);
    let sheet = shape.sheet();
    if let Some(s) = &sheet {
        s.put(&mut game);
    }
    let mut bank = SoldierBank { bank: vec![], offsets: vec![], edge: sheet.map_or(0, |s| s.edge) };
    for (i, a) in game.iter().enumerate() {
        bank.offsets.push(bank.bank.len());
        let a = if cut == Cut::Long { hair::cut(a, i / NF + 1, i % NF) } else { cuts::cut(a, i / NF + 1, cut) };
        bank.bank.extend(a.px);
    }
    bank
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame from rows of text: `.` clear, `s` shadow, `h` hair, `T` shirt, `a` skin, `p` pants, `b` boots.
    pub(super) fn pic(rows: &[&str]) -> Frame {
        let v = |c| match c {
            '.' => CLEAR,
            's' => SHADOW,
            'h' => 0x02,
            'T' => 0xF7,
            'a' => 0x45,
            'p' => 0x52,
            'b' => 0x00,
            _ => panic!("{}", c),
        };
        Frame { w: rows[0].len(), h: rows.len(), px: rows.iter().flat_map(|r| r.chars().map(v)).collect() }
    }
}
