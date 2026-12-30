//! The bodies that are finished pictures (#138, approved by the maintainer 2026-12-24 and 2026-12-25): short, short fat,
//! short slim, strong, tall slim and tall slim with a soft chest. The pixels of the game body, moved by hand-checked scripts (`shortbank.py`, `padbank.py`, `parts/` and `tall/` of local-ai-stack
//! `system/ja1bodies`). To take this art out of the port: delete the files and this module, and give the mercs of these shapes
//! `Shape::Average` in roster.rs.
//!
//! A sheet has 8 rows (facings) x 182 columns (frames) of cells. The bitmap is at the top left of its cell, its values are
//! SH.DAT indices. An empty cell = the game's own frame (swimmers, and frame 54, which no script uses). All
//! others than short have an edge of 4 pixels around the bitmap of the game: a tall head is up to 2 pixels above it.
use super::{Frame, CLEAR, NF};

pub(super) struct Sheet {
    png: &'static [u8],
    /// The pixels around the bitmap of the game on each side.
    pub(super) edge: usize,
}

pub(super) const SHORT: Sheet = Sheet { png: include_bytes!("../../art/short_body.png"), edge: 0 };
pub(super) const SHORT_FAT: Sheet = Sheet { png: include_bytes!("../../art/short_fat_body.png"), edge: 4 };
pub(super) const SHORT_SLIM: Sheet = Sheet { png: include_bytes!("../../art/short_slim_body.png"), edge: 4 };
pub(super) const STRONG: Sheet = Sheet { png: include_bytes!("../../art/strong_body.png"), edge: 4 };
pub(super) const TALL_SLIM: Sheet = Sheet { png: include_bytes!("../../art/tall_slim_body.png"), edge: 4 };
pub(super) const TALL_WOMAN: Sheet = Sheet { png: include_bytes!("../../art/tall_woman_body.png"), edge: 4 };

impl Sheet {
    /// Width and height of a cell: the large bitmap of the game and the edge.
    fn cell(&self) -> (usize, usize) {
        (32 + 2 * self.edge, 28 + 2 * self.edge)
    }

    /// The indices of the sheet.
    fn read(&self) -> Option<Vec<u8>> {
        let mut r = png::Decoder::new(self.png).read_info().ok()?;
        let mut px = vec![0; r.output_buffer_size()];
        let i = r.next_frame(&mut px).ok()?;
        let good = i.color_type == png::ColorType::Indexed && i.bit_depth == png::BitDepth::Eight;
        let (w, h) = self.cell();
        (good && (i.width as usize, i.height as usize) == (NF * w, 8 * h)).then_some(px)
    }

    /// Put the pictures over the game frames (bitmap order of SH.DAT); every frame gets the edge.
    pub(super) fn put(&self, game: &mut [Frame]) {
        game.iter_mut().for_each(|a| a.grow(self.edge));
        let Some(px) = self.read() else { return };
        let (w, h) = self.cell();
        for (i, a) in game.iter_mut().enumerate() {
            let at = i / NF * h * NF * w + i % NF * w;
            let cell: Vec<u8> = (0..a.h).flat_map(|y| &px[at + y * NF * w..][..a.w]).copied().collect();
            if cell.iter().any(|&v| v != CLEAR) {
                a.px = cell;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 161 frames per facing have a picture, 157 on the diagonals (159..162 are swimmers there); the rest stay, with the edge.
    #[test]
    fn which_frames_have_a_picture() {
        for sheet in [SHORT, SHORT_FAT, SHORT_SLIM, STRONG, TALL_SLIM, TALL_WOMAN] {
            let blank = |i: usize| {
                let (w, h) = if i % NF < 0x43 { (20, 20) } else { (32, 28) };
                Frame { w, h, px: vec![0xAA; w * h] }
            };
            let mut all: Vec<Frame> = (0..8 * NF).map(blank).collect();
            sheet.put(&mut all);
            let same = |i: usize| {
                let mut b = blank(i);
                b.grow(sheet.edge);
                all[i] == b
            };
            let swim: Vec<usize> = (36..=39).chain(52..=54).chain(93..=102).chain(125..=128).collect();
            for f in 0..8 {
                let mut want = swim.clone();
                if f % 2 == 1 {
                    want.extend(159..=162);
                }
                assert_eq!((0..NF).filter(|&k| same(f * NF + k)).collect::<Vec<_>>(), want, "edge {} facing {}", sheet.edge, f + 1);
            }
        }
    }

    /// The edge is clear and the bitmap lies in its middle.
    #[test]
    fn grow_adds_a_clear_edge() {
        let mut a = Frame { w: 2, h: 1, px: vec![7, 8] };
        a.grow(1);
        assert_eq!((a.w, a.h), (4, 3));
        assert_eq!(a.px, [CLEAR, CLEAR, CLEAR, CLEAR, CLEAR, 7, 8, CLEAR, CLEAR, CLEAR, CLEAR, CLEAR]);
    }
}
