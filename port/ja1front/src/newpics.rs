//! DAT\NEWPICS.DAT of a game folder (Insert #16151 part 1; written by tools/newpics.py): extra pictures for single map
//! tiles. The map keeps a plain low-cover object (class 9) and a record says which picture the port draws in its
//! place, so the number of pictures has no 255 limit and the game rules do not know it. Port only. No file = no picture.
//! Version 2 (Insert #16204 part 1) holds props: pictures that move (a loop) or change with a click (a gate), each frame
//! a list of slices with a sort tile of their own. A version 1 file loads as loops of one frame.
//! Format: docs/spec/tactical_map.md "Picture records".
use crate::data::{SECTORS, TILES};
use crate::sprite::{decode, Px};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io;
use std::path::Path;

const MAGIC: &[u8] = b"JAPC";
const MAGIC2: &[u8] = b"JAP2";
/// The t1 class that can have a picture (low cover).
pub const CLASS: u8 = 9;
/// The base objects of a red drum: the drum of tileset 0 and of tileset 1.
pub const DRUMS: [u8; 2] = [0xEF, 0xE7];
/// The inner wall object that a crack picture replaces (Insert #16591; class 8, not CLASS).
pub const CRACK_BASE: u8 = 0x57;
/// The blue flag of a found mine: a wire picture shows only while its anchor holds it (Insert #16591).
pub const FLAG: u8 = 0x86;
/// The x and sort column of the 3 slices of a wire: west, the anchor, east.
const WIRE_AT: [(i32, i32); 3] = [(-16, -1), (0, 0), (16, 1)];
/// A pixel lies at most this far from the tile corner; in a slice from its sort tile's corner.
pub const REACH: i32 = 64;
/// Tiles per map row and column, pixels per tile.
const SIDE: i32 = 56;
const TILE_W: i32 = 16;
const TILE_H: i32 = 14;
/// The directions of the file (column, row): north, east, south, west.
const STEPS: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

/// A part of a frame: sprite `sprite` at (x, y) pixels from the anchor's tile corner, drawn when pass 3 is at the sort
/// tile (dc, dr) tiles from the anchor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slice {
    pub sprite: u16,
    pub x: i32,
    pub y: i32,
    pub dc: i32,
    pub dr: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub ms: u16,
    pub slices: Vec<Slice>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The frames run round and round. One frame = a still picture.
    Loop,
    /// A lifting arm: the post on the anchor and `lanes` tiles in the direction `step` (column, row) under the arm.
    /// Frame 0 = closed, the last frame = open.
    Gate { step: (i32, i32), lanes: u8 },
    /// One of two tiles that a click changes together (a cow, Insert #16222 part 3); the other one is at `step`. The
    /// first `up` frames are the loop while the tile holds `base`, the others the loop while it holds `open`.
    Turn { step: (i32, i32), up: u8 },
    /// A red drum (Insert #16389): one still sprite on an object of DRUMS.
    RedDrum,
    /// A gas drum (Insert #16591): as a red drum, drawn green.
    GasDrum,
    /// A cracked inner wall (Insert #16591): one still sprite on CRACK_BASE.
    Crack,
    /// A tripwire (Insert #16591): 3 slices at WIRE_AT, shown while the anchor holds FLAG (a merc found it).
    Wire,
}

impl Kind {
    /// One still frame in fixed slices (Insert #16389, #16591).
    fn still(self) -> bool {
        matches!(self, Kind::RedDrum | Kind::GasDrum | Kind::Crack | Kind::Wire)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Prop {
    pub kind: Kind,
    pub frames: Vec<Frame>,
    /// Overview minis (sprite numbers). Loop: the one of the anchor. Gate: closed post, each closed lane tile, open post.
    /// Turn: one for each state.
    pub minis: Vec<u16>,
}

impl Prop {
    /// The tiles whose objects belong to the prop, from the anchor: the anchor first, then the lane tiles.
    pub fn footprint(&self) -> impl Iterator<Item = (i32, i32)> {
        let (step, lanes) = match self.kind {
            Kind::Loop | Kind::Turn { .. } | Kind::RedDrum | Kind::GasDrum | Kind::Crack | Kind::Wire => ((0, 0), 0),
            Kind::Gate { step, lanes } => (step, lanes as i32),
        };
        (0..=lanes).map(move |i| (step.0 * i, step.1 * i))
    }

    /// The frame of a loop `ms` milliseconds after its start. `open` = the second loop of a turn.
    pub fn frame_at(&self, open: bool, ms: u32) -> usize {
        let part = match self.kind {
            Kind::Turn { up, .. } if open => up as usize..self.frames.len(),
            Kind::Turn { up, .. } => 0..up as usize,
            _ => 0..self.frames.len(),
        };
        let mut left = ms % self.frames[part.clone()].iter().map(|f| f.ms as u32).sum::<u32>();
        part.start + self.frames[part].iter().position(|f| {
            let here = left < f.ms as u32;
            left = left.wrapping_sub(f.ms as u32);
            here
        }).unwrap_or(0)
    }

    /// How long a gate's arm swings: the frames between the first and the last, which are its two ends.
    fn swing_ms(&self) -> u32 {
        self.frames[1..self.frames.len() - 1].iter().map(|f| f.ms as u32).sum()
    }

    /// The frame of a gate `ms` milliseconds after it opened (from the second frame to the last) or closed (back).
    fn swing_at(&self, open: bool, mut ms: u32) -> usize {
        let last = self.frames.len() - 1;
        for i in 1..last {
            let f = if open { i } else { last - i };
            if ms < self.frames[f].ms as u32 {
                return f;
            }
            ms -= self.frames[f].ms as u32;
        }
        if open { last } else { 0 }
    }
}

/// The draw clock of the props (Insert #16204 part 3): drawing only, in no save, no random number. `AnimTimers::step`
/// counts `ms` beside the fire and ripple timers, so a loop stands still when they do. It starts again at each sector
/// entry and quick restore.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PropClock {
    pub ms: u32,
    sector: usize,
    /// Each gate of the sector by its anchor: open, and the clock when its swing began.
    gates: BTreeMap<u16, (bool, u32)>,
}

impl PropClock {
    /// Before each draw: a gate whose post changed since the last draw begins its swing. A gate seen for the first time
    /// stands at its end. A swing that turns back goes on from the arm's place. `t1(k)` = the object of map tile `k`.
    pub fn see(&mut self, pics: &NewPics, sector: usize, t1: impl Fn(usize) -> u8) {
        if self.sector != sector {
            (self.sector, self.gates) = (sector, BTreeMap::new());
        }
        let swings = |r: &&Rec| r.sector as usize == sector && matches!(pics.props[r.prop as usize].kind, Kind::Gate { .. });
        for r in pics.recs.iter().filter(swings) {
            let now = t1(r.anchor as usize);
            if now != r.base && now != r.open {
                self.gates.remove(&r.anchor);
                continue;
            }
            let (open, all) = (now == r.open, pics.props[r.prop as usize].swing_ms());
            let gone = match self.gates.get(&r.anchor) {
                Some(&(was, _)) if was == open => continue,
                Some(&(_, start)) => all - self.ms.wrapping_sub(start).min(all),
                None => all,
            };
            self.gates.insert(r.anchor, (open, self.ms.wrapping_sub(gone)));
        }
    }

    /// The frame of the gate on `anchor`; its end when `see` does not know it.
    fn gate(&self, p: &Prop, anchor: u16, open: bool) -> usize {
        let start = self.gates.get(&anchor).filter(|g| g.0 == open).map(|g| g.1);
        p.swing_at(open, start.map_or(u32::MAX, |s| self.ms.wrapping_sub(s)))
    }
}

/// A prop on the map: its anchor tile holds `base` (a gate's lane tiles too); an open gate's anchor holds `open`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rec {
    pub sector: u8,
    pub anchor: u16,
    pub base: u8,
    /// 0 for a loop.
    pub open: u8,
    pub prop: u16,
    /// Milliseconds that a loop is ahead of the clock.
    pub phase: u16,
}

/// A slice on the map: drawn at map pixel (x, y) when pass 3 is at its sort tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placed<'a> {
    /// Map row and column of the sort tile, then 0 = in the place of the anchor's own object, 1 = after the tile's
    /// soldier, object and item. Pass 3 draws in the order of this key.
    pub key: (i32, i32, u8),
    pub x: i32,
    pub y: i32,
    pub px: &'a [Px],
}

/// What the props of a sector show now.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Shown<'a> {
    /// The map tiles whose object sprite is not drawn, with the overview's 4 x 3 mini of each.
    pub minis: HashMap<usize, &'a [Px]>,
    /// In the order of `key`.
    pub slices: Vec<Placed<'a>>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct NewPics {
    pub sprites: Vec<Vec<Px>>,
    pub props: Vec<Prop>,
    pub recs: Vec<Rec>,
}

/// The map index of the tile (dc, dr) tiles from tile `k`; None off the map.
fn beside(k: u16, dc: i32, dr: i32) -> Option<u16> {
    let (c, r) = (k as i32 % SIDE + dc, k as i32 / SIDE + dr);
    ((0..SIDE).contains(&c) && (0..SIDE).contains(&r)).then_some((r * SIDE + c) as u16)
}

/// The bytes not read yet; every read is None past the end.
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(a)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn i8(&mut self) -> Option<i32> {
        Some(self.u8()? as i8 as i32)
    }
    fn u16(&mut self) -> Option<u16> {
        let b = self.take(2)?;
        Some(u16::from_le_bytes([b[0], b[1]]))
    }
    fn i16(&mut self) -> Option<i32> {
        Some(self.u16()? as i16 as i32)
    }
    fn sprite(&mut self, len: u16) -> Option<Vec<Px>> {
        let px = decode(self.take(len as usize)?).ok()?;
        near(&px, 0, 0).then_some(px)
    }
}

/// Is each pixel of a sprite drawn at (x, y) within reach of (0, 0)?
fn near(px: &[Px], x: i32, y: i32) -> bool {
    let ok = -REACH..=REACH;
    px.iter().all(|p| ok.contains(&(p.row + y)) && ok.contains(&(p.col + x)))
}

impl NewPics {
    /// The pictures of these file bytes (tests).
    #[cfg(test)]
    pub(crate) fn from_bytes(b: &[u8]) -> Option<NewPics> {
        NewPics::parse(b)
    }

    /// The file of the folder of `exe`; no pictures when the folder has none, an error when it is damaged.
    pub fn of(exe: &str) -> io::Result<NewPics> {
        let dir = Path::new(exe).parent().unwrap_or(Path::new("."));
        match crate::iso::read_any_case(dir, "DAT\\NEWPICS.DAT") {
            Some(b) => NewPics::parse(&b)
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "DAT\\NEWPICS.DAT is damaged")),
            None => Ok(NewPics::default()),
        }
    }

    fn parse(b: &[u8]) -> Option<NewPics> {
        if let Some(b) = b.strip_prefix(MAGIC) {
            return NewPics::parse1(Bytes(b));
        }
        NewPics::parse2(Bytes(b.strip_prefix(MAGIC2)?))
    }

    /// Version 1: picture i = sprites 2i (tile) and 2i + 1 (mini), prop i = a loop of one frame.
    fn parse1(mut b: Bytes) -> Option<NewPics> {
        let (n_pics, n_recs) = (b.u16()?, b.u16()?);
        let mut n = NewPics::default();
        for i in 0..n_pics {
            let (tile, mini) = (b.u16()?, b.u16()?);
            n.sprites.push(b.sprite(tile)?);
            n.sprites.push(b.sprite(mini)?);
            // Two u16 sprite numbers per picture: a file with more than 32768 pictures is refused.
            let sprite = i.checked_mul(2)?;
            let slices = vec![Slice { sprite, x: 0, y: 0, dc: 0, dr: 0 }];
            n.props.push(Prop { kind: Kind::Loop, frames: vec![Frame { ms: 1, slices }], minis: vec![sprite + 1] });
        }
        for _ in 0..n_recs {
            n.recs.push(Rec { sector: b.u8()?, anchor: b.u16()?, base: b.u8()?, open: 0, prop: b.u16()?, phase: 0 });
        }
        n.checked(b)
    }

    fn parse2(mut b: Bytes) -> Option<NewPics> {
        let (n_sprites, n_props, n_recs) = (b.u16()?, b.u16()?, b.u16()?);
        let mut n = NewPics::default();
        for _ in 0..n_sprites {
            let len = b.u16()?;
            n.sprites.push(b.sprite(len)?);
        }
        for _ in 0..n_props {
            let kind = match (b.u8()?, b.u8()?, b.u8()?) {
                (0, 0, 0) => Kind::Loop,
                (1, dir, lanes) if lanes > 0 => {
                    Kind::Gate { step: *STEPS.get(dir as usize)?, lanes }
                }
                (2, dir, up) if up > 0 => Kind::Turn { step: *STEPS.get(dir as usize)?, up },
                (3, 0, 0) => Kind::RedDrum,
                (4, 0, 0) => Kind::GasDrum,
                (5, 0, 0) => Kind::Crack,
                (6, 0, 0) => Kind::Wire,
                _ => return None,
            };
            let mut frames = Vec::new();
            for _ in 0..b.u8()? {
                let (ms, n_slices) = (b.u16()?, b.u8()?);
                let mut slices = Vec::new();
                for _ in 0..n_slices {
                    slices.push(Slice { sprite: b.u16()?, x: b.i16()?, y: b.i16()?, dc: b.i8()?, dr: b.i8()? });
                }
                frames.push(Frame { ms, slices });
            }
            let minis = match kind {
                Kind::Loop | Kind::RedDrum | Kind::GasDrum | Kind::Crack | Kind::Wire => 1,
                Kind::Gate { lanes, .. } => lanes as usize + 2,
                Kind::Turn { .. } => 2,
            };
            let minis = (0..minis).map(|_| b.u16()).collect::<Option<_>>()?;
            n.props.push(Prop { kind, frames, minis });
        }
        for _ in 0..n_recs {
            n.recs.push(Rec { sector: b.u8()?, anchor: b.u16()?, base: b.u8()?, open: b.u8()?, prop: b.u16()?, phase: b.u16()? });
        }
        n.checked(b)
    }

    /// The rules of both versions; None when the file breaks one, or when bytes are left.
    fn checked(self, rest: Bytes) -> Option<NewPics> {
        if !rest.0.is_empty() {
            return None;
        }
        for p in &self.props {
            let least = match p.kind {
                Kind::Loop | Kind::RedDrum | Kind::GasDrum | Kind::Crack | Kind::Wire => 1,
                Kind::Gate { .. } => 2,
                Kind::Turn { up, .. } => up as usize + 1,
            };
            if p.frames.len() < least || p.frames.iter().any(|f| f.ms == 0) {
                return None;
            }
            let still = |s: &Slice| (s.x, s.y, s.dc, s.dr) == (0, 0, 0, 0);
            let wire = |sl: &[Slice]| sl.len() == 3 && sl.iter().zip(WIRE_AT).all(|(s, (x, dc))| (s.x, s.y, s.dc, s.dr) == (x, 0, dc, 0));
            let fixed = |sl: &[Slice]| if p.kind == Kind::Wire { wire(sl) } else { matches!(sl, [s] if still(s)) };
            if p.kind.still() && !matches!(&p.frames[..], [Frame { ms: 1, slices }] if fixed(slices)) {
                return None;
            }
            for s in p.frames.iter().flat_map(|f| &f.slices) {
                if !near(self.sprites.get(s.sprite as usize)?, s.x - TILE_W * s.dc, s.y - TILE_H * s.dr) {
                    return None;
                }
            }
            if p.minis.iter().any(|&m| m as usize >= self.sprites.len()) {
                return None;
            }
        }
        let mut taken = HashSet::new();
        for r in &self.recs {
            let p = self.props.get(r.prop as usize)?;
            let round: u32 = p.frames.iter().map(|f| f.ms as u32).sum();
            let state = match p.kind {
                Kind::Loop => r.open == 0 && (r.phase as u32) < round,
                Kind::Gate { .. } => r.open != 0 && r.open != r.base && r.phase == 0,
                Kind::RedDrum | Kind::GasDrum => r.open == 0 && r.phase == 0 && DRUMS.contains(&r.base),
                Kind::Crack => r.open == 0 && r.phase == 0 && r.base == CRACK_BASE,
                Kind::Wire => r.open == 0 && r.phase == 0 && r.base == FLAG,
                Kind::Turn { .. } => r.open != 0 && r.open != r.base && (r.phase as u32) < round,
            };
            if !state || !(1..=SECTORS as u8).contains(&r.sector) || r.anchor as usize >= TILES || r.base == 0 {
                return None;
            }
            for (dc, dr) in p.footprint() {
                if !taken.insert((r.sector, beside(r.anchor, dc, dr)?)) {
                    return None; // two props on one tile
                }
            }
            for s in p.frames.iter().flat_map(|f| &f.slices) {
                beside(r.anchor, s.dc, s.dr)?;
            }
            self.partner(r)?;
        }
        Some(self)
    }

    /// The other tile of a turn: its record has the same objects and phase and points back. None when the file has no such
    /// record; a record of another kind gives its own anchor.
    fn partner(&self, r: &Rec) -> Option<u16> {
        let Kind::Turn { step, .. } = self.props[r.prop as usize].kind else { return Some(r.anchor) };
        let there = beside(r.anchor, step.0, step.1)?;
        self.recs.iter().find(|q| {
            let back = matches!(self.props.get(q.prop as usize), Some(Prop { kind: Kind::Turn { step: s, .. }, .. }) if *s == (-step.0, -step.1));
            back && (q.sector, q.anchor, q.base, q.open, q.phase) == (r.sector, there, r.base, r.open, r.phase)
        }).map(|q| q.anchor)
    }

    /// The cows for the game rules (ja1logic gates.rs), each once.
    pub fn cows(&self) -> Vec<ja1logic::ai::gates::Cow> {
        self.recs.iter().filter_map(|r| {
            let other = self.partner(r).filter(|&t| t > r.anchor)?;
            Some(ja1logic::ai::gates::Cow { sector: r.sector - 1, up: r.base, down: r.open, tiles: [r.anchor, other] })
        }).collect()
    }

    /// The gates for the game rules (ja1logic gates.rs).
    pub fn gates(&self) -> Vec<ja1logic::ai::gates::Gate> {
        self.recs.iter().filter_map(|r| {
            let p = &self.props[r.prop as usize];
            let Kind::Gate { step, .. } = p.kind else { return None };
            let tiles = p.footprint().map(|(dc, dr)| beside(r.anchor, dc, dr)).collect::<Option<_>>()?;
            Some(ja1logic::ai::gates::Gate { sector: r.sector - 1, base: r.base, open: r.open, along_row: step.1 == 0, tiles })
        }).collect()
    }

    /// The red and gas drums for the game rules (ja1logic barrels.rs).
    pub fn barrels(&self) -> Vec<ja1logic::ai::barrels::Drum> {
        self.recs.iter().filter_map(|r| {
            let gas = match self.props[r.prop as usize].kind {
                Kind::RedDrum => false,
                Kind::GasDrum => true,
                _ => return None,
            };
            Some(ja1logic::ai::barrels::Drum { sector: r.sector - 1, tile: r.anchor, base: r.base, gas })
        }).collect()
    }

    /// The cracked walls for the game rules (ja1logic cracks.rs, Insert #16591 part 3).
    pub fn cracks(&self) -> Vec<ja1logic::ai::cracks::Crack> {
        self.recs.iter().filter(|r| self.props[r.prop as usize].kind == Kind::Crack)
            .map(|r| ja1logic::ai::cracks::Crack { sector: r.sector - 1, tile: r.anchor }).collect()
    }

    /// Map tile `k` of `sector` (1-based) is the tile behind a crack (one row north of it), where the money lies.
    pub fn behind_crack(&self, sector: usize, k: usize) -> bool {
        self.recs.iter().any(|r| r.sector as usize == sector && self.props[r.prop as usize].kind == Kind::Crack && r.anchor as usize == k + 56)
    }

    /// The props of `sector` (1-based) as they show now. `low(k)` = the object of map tile `k` when its class is CLASS
    /// or it is CRACK_BASE, else 0; only a crack takes CRACK_BASE. A prop shows only while its anchor holds the record's object, so a blast that changes the object removes
    /// the prop too. `clock` gives the frame of a loop and of a gate's swing; a gate is closed or open by its post.
    pub fn show(&self, sector: usize, low: impl Fn(usize) -> u8, clock: &PropClock) -> Shown<'_> {
        let mut out = Shown::default();
        for r in self.recs.iter().filter(|r| r.sector as usize == sector) {
            let p = &self.props[r.prop as usize];
            let low = |k: usize| match low(k) {
                CRACK_BASE if p.kind != Kind::Crack => 0,
                t1 => t1,
            };
            let t1 = low(r.anchor as usize);
            let mini = |i: usize| &self.sprites[p.minis[i] as usize][..];
            let frame = if t1 == r.base {
                for (i, (dc, dr)) in p.footprint().enumerate() {
                    let k = beside(r.anchor, dc, dr).unwrap_or(r.anchor) as usize;
                    if low(k) == r.base {
                        out.minis.insert(k, mini(i));
                    }
                }
                match p.kind {
                    Kind::Gate { .. } => clock.gate(p, r.anchor, false),
                    _ => p.frame_at(false, clock.ms.wrapping_add(r.phase as u32)),
                }
            } else if t1 != 0 && t1 == r.open {
                out.minis.insert(r.anchor as usize, mini(p.minis.len() - 1));
                match p.kind {
                    Kind::Gate { .. } => clock.gate(p, r.anchor, true),
                    _ => p.frame_at(true, clock.ms.wrapping_add(r.phase as u32)),
                }
            } else {
                continue;
            };
            let (c, row) = (r.anchor as i32 % SIDE, r.anchor as i32 / SIDE);
            out.slices.extend(p.frames[frame].slices.iter().map(|s| Placed {
                key: (row + s.dr, c + s.dc, ((s.dc, s.dr) != (0, 0)) as u8),
                x: TILE_W * c + s.x,
                y: TILE_H * row + s.y,
                px: &self.sprites[s.sprite as usize],
            }));
        }
        out.slices.sort_by_key(|s| s.key); // stable: one tile keeps the order of the file
        out
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A sprite of one pixel `v` at (col, row = -1): 29 DF, mov byte [edi + col], v, ret.
    fn dot(col: i8, v: u8) -> Vec<u8> {
        vec![0x29, 0xDF, 0xC6, 0x47, col as u8, v, 0xC3]
    }

    /// A sprite of w x h pixels `v` from (x, y).
    pub(crate) fn block(x: i8, y: i32, w: i8, h: i32, v: u8) -> Vec<u8> {
        let mut b = if y < 0 { [0x29, 0xDF].repeat(-y as usize) } else { [0x01, 0xDF].repeat(y as usize) };
        for _ in 0..h {
            (x..x + w).for_each(|c| b.extend([0xC6, 0x47, c as u8, v]));
            b.extend([0x01, 0xDF]);
        }
        b.push(0xC3);
        b
    }

    /// The slices and the mini of tile `k` when it holds `t1` and every other tile is empty.
    fn at(n: &NewPics, sector: usize, k: usize, t1: u8) -> Option<(Vec<Placed<'_>>, &[Px])> {
        let s = n.show(sector, |i| if i == k { t1 } else { 0 }, &PropClock::default());
        assert_eq!(s.minis.is_empty(), s.slices.is_empty());
        Some((s.slices, s.minis.get(&k)?))
    }

    /// File bytes: picture i is (tile code, mini code), the records (sector, tile, t1, picture).
    pub(crate) fn file(pics: &[(Vec<u8>, Vec<u8>)], recs: &[(u8, u16, u8, u16)]) -> Vec<u8> {
        let mut b = MAGIC.to_vec();
        b.extend((pics.len() as u16).to_le_bytes());
        b.extend((recs.len() as u16).to_le_bytes());
        for (t, m) in pics {
            b.extend((t.len() as u16).to_le_bytes());
            b.extend((m.len() as u16).to_le_bytes());
            b.extend(t);
            b.extend(m);
        }
        for &(s, k, t1, p) in recs {
            b.push(s);
            b.extend(k.to_le_bytes());
            b.push(t1);
            b.extend(p.to_le_bytes());
        }
        b
    }

    #[test]
    fn a_record_names_its_own_picture_only_on_its_base_object() {
        let pics = [(dot(1, 11), dot(0, 12)), (dot(2, 21), dot(0, 22))];
        let n = NewPics::parse(&file(&pics, &[(34, 100, 0x93, 1), (35, 100, 0x93, 0)])).unwrap();
        let (slices, mini) = at(&n, 34, 100, 0x93).unwrap();
        assert_eq!(slices, [Placed { key: (1, 44, 0), x: 16 * 44, y: 14, px: &[Px { row: -1, col: 2, val: 21 }] }]);
        assert_eq!(mini, [Px { row: -1, col: 0, val: 22 }]);
        assert_eq!(at(&n, 35, 100, 0x93).unwrap().0[0].px[0].val, 11);
        for (s, k, t1) in [(34, 100, 6), (34, 101, 0x93), (36, 100, 0x93), (0, 100, 0x93), (290, 100, 0x93), (34, 65636, 0x93)] {
            assert_eq!(at(&n, s, k, t1), None, "{s} {k} {t1}");
        }
    }

    /// More pictures than one byte can name.
    #[test]
    fn three_hundred_pictures() {
        let pics: Vec<_> = (0..300).map(|i| (dot((i / 250) as i8, (i % 250 + 1) as u8), dot(0, 1))).collect();
        let recs: Vec<_> = (0..300).map(|i| (7, 10 * i, 0x8F, i)).collect();
        let n = NewPics::parse(&file(&pics, &recs)).unwrap();
        for i in 0..300usize {
            let p = at(&n, 7, 10 * i, 0x8F).unwrap().0[0].px[0];
            assert_eq!((p.col, p.val), ((i / 250) as i32, (i % 250 + 1) as u8), "picture {i}");
        }
    }

    #[test]
    fn a_damaged_file_is_an_error() {
        let pic = [(dot(1, 1), dot(0, 2))];
        let good = file(&pic, &[(60, 3135, 0x93, 0)]);
        assert!(NewPics::parse(&good).is_some());
        for n in 0..good.len() {
            assert!(NewPics::parse(&good[..n]).is_none(), "cut at {n}");
        }
        assert!(NewPics::parse(&[&good[..], &[0]].concat()).is_none(), "a byte too many");
        for (what, b) in [
            ("sector 0", file(&pic, &[(0, 1, 0x93, 0)])),
            ("sector 61", file(&pic, &[(61, 1, 0x93, 0)])),
            ("tile 3136", file(&pic, &[(1, 3136, 0x93, 0)])),
            ("no base object", file(&pic, &[(1, 1, 0, 0)])),
            ("picture 1 of 1", file(&pic, &[(1, 1, 0x93, 1)])),
            ("two records on a tile", file(&pic, &[(1, 1, 0x93, 0), (1, 1, 0x8F, 0)])),
            ("an unknown sprite form", file(&[(vec![0x90, 0xC3], dot(0, 1))], &[])),
            ("a pixel far away", file(&[(dot(65, 1), dot(0, 1))], &[])),
        ] {
            assert!(NewPics::parse(&b).is_none(), "{what}");
        }
    }

    #[test]
    fn the_folder_file_loads_and_a_damaged_one_stops_the_tables() {
        let exe = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../build/game113b/JA.EXE");
        if !exe.exists() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("ja1_newpics_{}", std::process::id()));
        let good = file(&[(dot(1, 1), dot(0, 2))], &[(34, 100, 0x93, 0)]);
        for (tag, data, want) in [("none", None, Some(false)), ("good", Some(good.clone()), Some(true)),
                                  ("bad", Some(good[..9].to_vec()), None)] {
            let d = dir.join(tag);
            std::fs::create_dir_all(d.join("dat")).unwrap();
            std::fs::copy(&exe, d.join("JA.EXE")).unwrap();
            if let Some(b) = data {
                std::fs::write(d.join("dat/newpics.dat"), b).unwrap();
            }
            let t = crate::data::ExeTables::load(d.join("JA.EXE").to_str().unwrap());
            assert_eq!(t.ok().map(|t| !t.pics.show(34, |_| 0x93, &PropClock::default()).slices.is_empty()), want, "{tag}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A version 2 file in parts, for tests: sprites, props (header bytes, frames (ms, slices), minis), records.
    pub(crate) type RawProp = ([u8; 3], Vec<(u16, Vec<(u16, i16, i16, i8, i8)>)>, Vec<u16>);
    pub(crate) type RawRec = (u8, u16, u8, u8, u16, u16);
    #[derive(Clone)]
    pub(crate) struct Raw {
        pub sprites: Vec<Vec<u8>>,
        pub props: Vec<RawProp>,
        pub recs: Vec<RawRec>,
    }

    impl Raw {
        fn bytes(&self) -> Vec<u8> {
            let mut b = MAGIC2.to_vec();
            let mut w = |v: &[u8]| b.extend(v);
            for n in [self.sprites.len(), self.props.len(), self.recs.len()] {
                w(&(n as u16).to_le_bytes());
            }
            for s in &self.sprites {
                w(&(s.len() as u16).to_le_bytes());
                w(s);
            }
            for (head, frames, minis) in &self.props {
                w(head);
                w(&[frames.len() as u8]);
                for (ms, slices) in frames {
                    w(&ms.to_le_bytes());
                    w(&[slices.len() as u8]);
                    for (sprite, x, y, dc, dr) in slices {
                        w(&sprite.to_le_bytes());
                        w(&x.to_le_bytes());
                        w(&y.to_le_bytes());
                        w(&[*dc as u8, *dr as u8]);
                    }
                }
                minis.iter().for_each(|m| w(&m.to_le_bytes()));
            }
            for (s, k, base, open, prop, phase) in &self.recs {
                w(&[*s]);
                w(&k.to_le_bytes());
                w(&[*base, *open]);
                w(&prop.to_le_bytes());
                w(&phase.to_le_bytes());
            }
            b
        }
        pub fn load(&self) -> Option<NewPics> {
            NewPics::parse(&self.bytes())
        }
    }

    /// Prop 0 = a loop of 2 frames, prop 1 = a gate with 2 lane tiles to the east. Tile 100 = column 44, row 1.
    fn raw() -> Raw {
        Raw {
            sprites: vec![dot(1, 11), dot(2, 22), dot(0, 33)],
            props: vec![
                ([0, 0, 0], vec![(300, vec![(0, 0, 0, 0, 0)]), (700, vec![(1, -3, 5, 0, 0), (0, 16, 0, 1, 0)])], vec![2]),
                ([1, 1, 2], vec![(80, vec![(0, 0, 0, 0, 0), (1, 16, -2, 1, 0), (1, 32, -2, 2, 0)]), (90, vec![(0, 0, -20, 0, 0)])],
                 vec![2, 2, 2, 0]),
            ],
            recs: vec![(34, 100, 0x93, 0, 0, 999), (34, 200, 0x93, 0x9F, 1, 0)],
        }
    }

    #[test]
    fn a_version_2_file_holds_loops_and_gates() {
        let n = raw().load().unwrap();
        assert_eq!(n.sprites[1], [Px { row: -1, col: 2, val: 22 }]);
        assert_eq!(n.props[0].kind, Kind::Loop);
        assert_eq!(n.props[0].frames[1], Frame { ms: 700, slices: vec![Slice { sprite: 1, x: -3, y: 5, dc: 0, dr: 0 },
                                                                       Slice { sprite: 0, x: 16, y: 0, dc: 1, dr: 0 }] });
        assert_eq!(n.props[0].footprint().collect::<Vec<_>>(), [(0, 0)]);
        assert_eq!(n.props[1].minis, [2, 2, 2, 0]);
        assert_eq!(n.recs, [Rec { sector: 34, anchor: 100, base: 0x93, open: 0, prop: 0, phase: 999 },
                            Rec { sector: 34, anchor: 200, base: 0x93, open: 0x9F, prop: 1, phase: 0 }]);
        for (dir, step) in [(0, (0, -1)), (1, (1, 0)), (2, (0, 1)), (3, (-1, 0))] {
            let mut r = raw();
            r.props[1].0[1] = dir;
            let n = r.load().unwrap();
            assert_eq!(n.props[1].kind, Kind::Gate { step, lanes: 2 });
            assert_eq!(n.props[1].footprint().collect::<Vec<_>>(), [(0, 0), step, (2 * step.0, 2 * step.1)]);
        }
    }

    /// Tiles 300 + 301 = a cow: each half has 2 frames up (300 + 700 ms) and 1 down (500 ms).
    fn cow() -> Raw {
        let half = |dir, x| {
            let f = |ms, sprite| (ms, vec![(sprite, x, 0, 0, 0)]);
            ([2, dir, 2], vec![f(300, 0), f(700, 1), f(500, 2)], vec![0, 2])
        };
        Raw {
            sprites: vec![dot(1, 11), dot(2, 22), dot(0, 33)],
            props: vec![half(1, 0), half(3, 4)],
            recs: vec![(34, 300, 0x93, 0x9F, 0, 250), (34, 301, 0x93, 0x9F, 1, 250)],
        }
    }

    #[test]
    fn each_half_of_a_cow_shows_the_loop_of_its_own_object() {
        let n = cow().load().unwrap();
        assert_eq!(n.props[0].kind, Kind::Turn { step: (1, 0), up: 2 });
        let seen = |w: u8, e: u8, ms| {
            let clock = PropClock { ms, ..Default::default() };
            let s = n.show(34, |k| match k { 300 => w, 301 => e, _ => 0 }, &clock);
            let mini = |k| s.minis.get(&k).map(|m| m[0].val);
            (s.slices.iter().map(|p| p.px[0].val).collect::<Vec<_>>(), [mini(300), mini(301)])
        };
        let (up, down) = ([Some(11); 2], [Some(33); 2]);
        for (ms, v) in [(0, 11), (49, 11), (50, 22), (749, 22), (750, 11), (1049, 11), (1050, 22)] {
            assert_eq!(seen(0x93, 0x93, ms), (vec![v; 2], up), "{ms} ms");
            assert_eq!(seen(0x9F, 0x9F, ms), (vec![33; 2], down), "{ms} ms");
        }
        assert_eq!(seen(6, 0x9F, 0), (vec![33], [None, down[1]]), "the half that a blast left");
        assert_eq!(seen(0x93, 6, 0), (vec![11], [up[0], None]));
        // It is no gate: the clock keeps no swing for it.
        let mut clock = PropClock::default();
        clock.see(&n, 34, |_| 0x93);
        assert!(clock.gates.is_empty() && n.gates().is_empty());
    }

    #[test]
    fn the_rules_get_each_cow_once() {
        use ja1logic::ai::gates::Cow;
        assert_eq!(cow().load().unwrap().cows(), [Cow { sector: 33, up: 0x93, down: 0x9F, tiles: [300, 301] }]);
        assert_eq!(raw().load().unwrap().cows(), []);
    }

    #[test]
    fn a_cow_needs_both_halves() {
        type Change = fn(&mut Raw);
        let cases: [(&str, bool, Change); 12] = [
            ("as it is", true, |_| ()),
            ("the last phase", true, |r| r.recs.iter_mut().for_each(|q| q.5 = 1499)),
            ("a phase of all frames", false, |r| r.recs.iter_mut().for_each(|q| q.5 = 1500)),
            ("one half", false, |r| r.recs.truncate(1)),
            ("the other half one tile off", false, |r| r.recs[1].1 = 302),
            ("the other half in another sector", false, |r| r.recs[1].0 = 35),
            ("two west halves", false, |r| r.recs[1].4 = 0),
            ("two phases", false, |r| r.recs[1].5 = 0),
            ("two lying objects", false, |r| r.recs[1].3 = 0x9A),
            ("no lying object", false, |r| r.recs.iter_mut().for_each(|q| q.3 = 0)),
            ("no standing frame", false, |r| r.props[0].0[2] = 0),
            ("no lying frame", false, |r| r.props[0].0[2] = 3),
        ];
        for (what, good, change) in cases {
            let mut r = cow();
            change(&mut r);
            assert_eq!(r.load().is_some(), good, "{what}");
        }
    }

    /// Insert #16389 part 1. Sprite 2 = the mini.
    fn red() -> Raw {
        Raw {
            sprites: vec![dot(1, 11), dot(2, 22), dot(0, 33)],
            props: vec![([3, 0, 0], vec![(1, vec![(1, 0, 0, 0, 0)])], vec![2])],
            recs: vec![(34, 100, 0xEF, 0, 0, 0), (34, 200, 0xE7, 0, 0, 0)],
        }
    }

    #[test]
    fn a_red_drum_shows_on_its_drum_only() {
        let n = red().load().unwrap();
        assert_eq!(n.props[0].kind, Kind::RedDrum);
        for (k, base) in [(100, 0xEF), (200, 0xE7)] {
            for t1 in 0..=255 {
                let got = at(&n, 34, k, t1).map(|(s, m)| (s.len(), s[0].px[0].val, s[0].key.2, m[0].val));
                assert_eq!(got, (t1 == base).then_some((1, 22, 0, 33)), "tile {k}, object {t1:02X}");
            }
            assert!(at(&n, 34, k + 1, base).is_none(), "the brown drum beside it keeps its own picture");
            assert!(at(&n, 35, k, base).is_none(), "another sector");
        }
        assert!(n.gates().is_empty() && n.cows().is_empty());
        use ja1logic::ai::barrels::Drum;
        assert_eq!(n.barrels(), [Drum { sector: 33, tile: 100, base: 0xEF, gas: false }, Drum { sector: 33, tile: 200, base: 0xE7, gas: false }]);
        assert!(raw().load().unwrap().barrels().is_empty(), "a loop and a gate are no drums");
    }

    #[test]
    fn a_damaged_red_drum_is_an_error() {
        type Change = fn(&mut Raw);
        let cases: [(&str, Change); 11] = [
            ("a direction", |r| r.props[0].0[1] = 1),
            ("a lane", |r| r.props[0].0[2] = 1),
            ("kind 7", |r| r.props[0].0[0] = 7),
            ("two frames", |r| { let f = r.props[0].1[0].clone(); r.props[0].1.push(f) }),
            ("two slices", |r| r.props[0].1[0].1.push((1, 0, 0, 0, 0))),
            ("no slice", |r| r.props[0].1[0].1.clear()),
            ("a moved slice", |r| r.props[0].1[0].1[0].1 = 1),
            ("a slice of the next tile", |r| r.props[0].1[0].1[0] = (1, 16, 0, 1, 0)),
            ("an open object", |r| r.recs[0].3 = 6),
            ("a phase", |r| r.recs[0].5 = 1),
            ("no drum", |r| r.recs[0].2 = 0xD8),
        ];
        for (what, change) in cases {
            let mut r = red();
            change(&mut r);
            assert!(r.load().is_none(), "{what}");
        }
        for t1 in 0..=255 {
            let mut r = red();
            r.recs[0].2 = t1;
            assert_eq!(r.load().is_some(), t1 == 0xEF || t1 == 0xE7, "base {t1:02X}");
        }
    }

    /// Insert #16591 part 1: prop 0 = a gas drum, 1 = a crack, 2 = a wire (3 slices), 3 = a loop; one record each.
    fn store() -> Raw {
        Raw {
            sprites: vec![dot(1, 11), dot(2, 22), dot(0, 33), dot(3, 44), dot(4, 55)],
            props: vec![
                ([4, 0, 0], vec![(1, vec![(1, 0, 0, 0, 0)])], vec![2]),
                ([5, 0, 0], vec![(1, vec![(0, 0, 0, 0, 0)])], vec![2]),
                ([6, 0, 0], vec![(1, vec![(0, -16, 0, -1, 0), (3, 0, 0, 0, 0), (4, 16, 0, 1, 0)])], vec![2]),
                ([0, 0, 0], vec![(1, vec![(1, 0, 0, 0, 0)])], vec![2]),
            ],
            recs: vec![(34, 100, 0xEF, 0, 0, 0), (34, 300, 0x57, 0, 1, 0), (34, 500, 0x86, 0, 2, 0), (34, 700, 0x57, 0, 3, 0)],
        }
    }

    #[test]
    fn a_gas_drum_a_crack_and_a_wire_show_on_their_objects_only() {
        let n = store().load().unwrap();
        assert_eq!(n.props.iter().map(|p| p.kind).collect::<Vec<_>>(), [Kind::GasDrum, Kind::Crack, Kind::Wire, Kind::Loop]);
        for t1 in 0..=255 {
            let got = |k| at(&n, 34, k, t1).map(|(s, m)| (s.iter().map(|p| (p.px[0].val, p.key, p.x)).collect::<Vec<_>>(), m[0].val));
            assert_eq!(got(100), (t1 == 0xEF).then(|| (vec![(22, (1, 44, 0), 16 * 44)], 33)), "gas drum, object {t1:02X}");
            assert_eq!(got(300), (t1 == 0x57).then(|| (vec![(11, (5, 20, 0), 16 * 20)], 33)), "crack, object {t1:02X}");
            let wire = vec![(11, (8, 51, 1), 16 * 52 - 16), (44, (8, 52, 0), 16 * 52), (55, (8, 53, 1), 16 * 52 + 16)];
            assert_eq!(got(500), (t1 == 0x86).then(|| (wire, 33)), "wire: only the blue flag of a found mine shows it, object {t1:02X}");
            assert!(got(700).is_none(), "a loop never takes the crack wall, object {t1:02X}");
        }
        use ja1logic::ai::barrels::Drum;
        assert_eq!(n.barrels(), [Drum { sector: 33, tile: 100, base: 0xEF, gas: true }], "only the gas drum is a drum");
        assert!(n.gates().is_empty() && n.cows().is_empty());
    }

    /// Insert #16591 part 3: the crack goes to the game rules (0-based sector); its money tile is one row north.
    #[test]
    fn the_crack_goes_to_the_rules_and_names_the_money_tile() {
        let n = store().load().unwrap();
        assert_eq!(n.cracks(), [ja1logic::ai::cracks::Crack { sector: 33, tile: 300 }]);
        let money: Vec<(usize, usize)> = [33, 34, 35].into_iter().flat_map(|s| (0..3136).map(move |k| (s, k))).filter(|&(s, k)| n.behind_crack(s, k)).collect();
        assert_eq!(money, [(34, 300 - 56)], "only the tile behind the crack");
        assert!(raw().load().unwrap().cracks().is_empty(), "no crack record: no crack");
    }

    #[test]
    fn a_damaged_gas_drum_crack_or_wire_is_an_error() {
        type Change = fn(&mut Raw);
        let cases: [(&str, Change); 10] = [
            ("a crack on a drum", |r| r.recs[1].2 = 0xEF),
            ("a gas drum on the wall", |r| r.recs[0].2 = 0x57),
            ("a wire on no flag", |r| r.recs[2].2 = 0x93),
            ("a wire of 2 slices", |r| { r.props[2].1[0].1.pop(); }),
            ("a wire slice moved", |r| r.props[2].1[0].1[2].1 = 17),
            ("a wire slice on its own row", |r| r.props[2].1[0].1[0].4 = 1),
            ("a crack of 2 frames", |r| { let f = r.props[1].1[0].clone(); r.props[1].1.push(f) }),
            ("a wire with a lane", |r| r.props[2].0[2] = 1),
            ("an open object", |r| r.recs[2].3 = 6),
            ("a phase", |r| r.recs[1].5 = 1),
        ];
        assert!(store().load().is_some());
        for (what, change) in cases {
            let mut r = store();
            change(&mut r);
            assert!(r.load().is_none(), "{what}");
        }
        for t1 in 0..=255u8 {
            for (i, ok) in [(0, t1 == 0xEF || t1 == 0xE7), (1, t1 == 0x57), (2, t1 == 0x86)] {
                let mut r = store();
                r.recs[i].2 = t1;
                assert_eq!(r.load().is_some(), ok, "record {i}, base {t1:02X}");
            }
        }
    }

    /// The gate of raw() for the game rules: the sector counts from 0, a loop is no gate.
    #[test]
    fn the_rules_get_each_gate_with_its_tiles() {
        for (dir, along_row, tiles) in [(0, false, [200, 144, 88]), (1, true, [200, 201, 202]), (2, false, [200, 256, 312]),
                                        (3, true, [200, 199, 198])] {
            let mut r = raw();
            r.props[1].0[1] = dir;
            assert_eq!(r.load().unwrap().gates(),
                       [ja1logic::ai::gates::Gate { sector: 33, base: 0x93, open: 0x9F, along_row, tiles: tiles.to_vec() }]);
        }
    }

    #[test]
    fn a_version_1_file_is_the_version_2_file_of_still_loops() {
        let pics = [(dot(1, 11), dot(0, 12)), (dot(2, 21), dot(0, 22))];
        let v1 = NewPics::parse(&file(&pics, &[(34, 100, 0x93, 1)])).unwrap();
        let still = |i: u16| ([0u8; 3], vec![(1u16, vec![(2 * i, 0i16, 0i16, 0i8, 0i8)])], vec![2 * i + 1]);
        let raw = Raw { sprites: vec![dot(1, 11), dot(0, 12), dot(2, 21), dot(0, 22)], props: vec![still(0), still(1)],
                            recs: vec![(34, 100, 0x93, 0, 1, 0)] };
        let v2 = raw.load().unwrap();
        assert_eq!(v1, v2);
        assert_eq!(at(&v2, 34, 100, 0x93).unwrap().0[0].px[0].val, 21);
    }

    #[test]
    fn a_loop_stands_at_its_phase() {
        let n = raw().load().unwrap();
        for (ms, f) in [(0, 0), (299, 0), (300, 1), (999, 1), (1000, 0), (1300, 1)] {
            assert_eq!(n.props[0].frame_at(false, ms), f, "{ms} ms");
        }
        let (slices, _) = at(&n, 34, 100, 0x93).unwrap(); // phase 999
        assert_eq!(slices.iter().map(|s| (s.key, s.x, s.y, s.px[0].val)).collect::<Vec<_>>(),
                   [((1, 44, 0), 16 * 44 - 3, 14 + 5, 22), ((1, 45, 1), 16 * 45, 14, 11)]);
    }

    /// The gate of raw(): post on tile 200 = column 32, row 3, lanes on 201 and 202.
    #[test]
    fn a_gate_shows_the_state_of_its_post() {
        let n = raw().load().unwrap();
        let show = |tiles: [u8; 3]| n.show(34, move |k| if (200..203).contains(&k) { tiles[k - 200] } else { 0 }, &PropClock::default());
        let cols = |s: &Shown| s.slices.iter().map(|p| p.key).collect::<Vec<_>>();
        let covered = |s: &Shown| (200..203).filter(|k| s.minis.contains_key(k)).collect::<Vec<_>>();
        let closed = show([0x93; 3]);
        assert_eq!((cols(&closed), covered(&closed)), (vec![(3, 32, 0), (3, 33, 1), (3, 34, 1)], vec![200, 201, 202]));
        assert_eq!((closed.minis[&200][0].val, closed.slices[1].x, closed.slices[1].y), (33, 16 * 33, 14 * 3 - 2));
        let open = show([0x9F, 0, 0]);
        assert_eq!((cols(&open), covered(&open), open.slices[0].y), (vec![(3, 32, 0)], vec![200], 14 * 3 - 20));
        assert_eq!(open.minis[&200][0].val, 11, "the open post has its own mini");
        // a lane tile with another object keeps that object's sprite
        assert_eq!(covered(&show([0x93, 6, 0x93])), [200, 202]);
        assert_eq!(covered(&show([0x9F, 0x93, 0])), [200]);
        // no post, no gate: the lane tiles are plain sandbags
        assert_eq!(show([6, 0x93, 0x93]), Shown::default());
        assert_eq!(show([0, 0, 0]), Shown::default());
    }

    /// A gate with frames of 80 (closed), 30, 50 and 90 ms (open): the arm swings for 80 ms.
    fn swing() -> NewPics {
        let mut r = raw();
        r.props[1].1 = [80, 30, 50, 90].map(|ms| (ms, vec![(0, ms as i16 / 10, 0, 0, 0)])).to_vec();
        r.load().unwrap()
    }

    /// The frame (0..3) of swing()'s gate with the post `t1` after `ms` more milliseconds of the clock `c`.
    fn arm(n: &NewPics, c: &mut PropClock, ms: u32, t1: u8) -> Option<usize> {
        c.ms = c.ms.wrapping_add(ms);
        let low = |k: usize| if k == 200 { t1 } else { 0 };
        c.see(n, 34, low);
        let s = n.show(34, low, c);
        [8, 3, 5, 9].iter().position(|x| s.slices.first().is_some_and(|p| p.x == 16 * 32 + x))
    }

    #[test]
    fn a_gate_swings_when_its_post_changes() {
        let (n, mut c) = (swing(), PropClock::default());
        // the first draw shows the end, for an open gate too
        assert_eq!(arm(&n, &mut PropClock::default(), 0, 0x9F), Some(3));
        assert_eq!(arm(&n, &mut c, 0, 0x93), Some(0));
        // open: 30 ms of frame 1, 50 ms of frame 2, then the end; a slow draw does not shorten the swing
        let up = [(1000, 1), (29, 1), (1, 2), (49, 2), (1, 3), (5000, 3)];
        assert_eq!(up.map(|(ms, _)| arm(&n, &mut c, ms, 0x9F).unwrap()), up.map(|u| u.1));
        // closed: the same frames back, each for its own time
        let down = [(10, 2), (49, 2), (1, 1), (29, 1), (1, 0), (5000, 0)];
        assert_eq!(down.map(|(ms, _)| arm(&n, &mut c, ms, 0x93).unwrap()), down.map(|u| u.1));
        // turned back after 40 ms of 80: 40 ms are left on the way back
        assert_eq!([(0, 0x9F), (40, 0x9F), (0, 0x93), (9, 0x93), (1, 0x93), (29, 0x93), (1, 0x93)]
            .map(|(ms, t1)| arm(&n, &mut c, ms, t1).unwrap()), [1, 2, 2, 2, 1, 1, 0]);
        // a destroyed gate shows nothing, and a later post stands at its end
        assert_eq!(arm(&n, &mut c, 0, 6), None);
        assert_eq!(arm(&n, &mut c, 0, 0x9F), Some(3));
        // another sector forgets the gate; the clock may wrap in a swing
        c.see(&n, 35, |_| 0);
        c.ms = u32::MAX - 19;
        assert_eq!(arm(&n, &mut c, 0, 0x93), Some(0));
        assert_eq!([0, 29, 1].map(|ms| arm(&n, &mut c, ms, 0x9F).unwrap()), [1, 1, 2]);
    }

    #[test]
    fn a_gate_of_two_frames_changes_at_once() {
        let (n, mut c) = (raw().load().unwrap(), PropClock::default());
        for (t1, y) in [(0x93, 0), (0x9F, -20), (0x93, 0)] {
            c.see(&n, 34, |k| if k == 200 { t1 } else { 0 });
            assert_eq!(n.show(34, |k| if k == 200 { t1 } else { 0 }, &c).slices[0].y, 42 + y);
        }
    }

    /// Loop of raw(): 300 ms of one slice, 700 ms of two; its phase is 999 ms.
    #[test]
    fn a_loop_runs_from_its_phase() {
        let n = raw().load().unwrap();
        let at = |ms| n.show(34, |k| if k == 100 { 0x93 } else { 0 }, &PropClock { ms, ..Default::default() }).slices.len();
        assert_eq!([0, 1, 300, 301, 1000, 1001, 1300, 1301].map(at), [2, 1, 1, 2, 2, 1, 1, 2]);
    }

    /// Each rule at its last good value and at the first bad one.
    #[test]
    fn a_damaged_version_2_file_is_an_error() {
        let good = raw().bytes();
        for n in 0..good.len() {
            assert!(NewPics::parse(&good[..n]).is_none(), "cut at {n}");
        }
        assert!(NewPics::parse(&[&good[..], &[0]].concat()).is_none(), "a byte too many");
        let case = |ok: bool, what: &str, change: &dyn Fn(&mut Raw)| {
            let mut r = raw();
            change(&mut r);
            assert_eq!(r.load().is_some(), ok, "{what}");
        };
        case(true, "no record", &|r| r.recs.clear());
        case(false, "kind 2", &|r| r.props[0].0[0] = 2);
        case(false, "a loop with a direction", &|r| r.props[0].0[1] = 1);
        case(false, "a loop with a lane", &|r| r.props[0].0[2] = 1);
        case(false, "direction 4", &|r| r.props[1].0[1] = 4);
        case(false, "a gate without a lane", &|r| {
            r.props[1].0[2] = 0;
            r.props[1].2.truncate(2);
        });
        case(false, "a loop without a frame", &|r| r.props[0].1.clear());
        case(false, "a gate of one frame", &|r| r.props[1].1.truncate(1));
        case(false, "a frame of 0 ms", &|r| r.props[0].1[1].0 = 0);
        case(false, "sprite 3 of 3 in a slice", &|r| r.props[0].1[1].1[0].0 = 3);
        case(false, "mini 3 of 3", &|r| r.props[1].2[3] = 3);
        // sprite 0 = one pixel at (1, -1); sort tile (0, 0) and (1, 0)
        case(true, "pixel 64 to the east", &|r| r.props[0].1[0].1[0].1 = 63);
        case(false, "pixel 65 to the east", &|r| r.props[0].1[0].1[0].1 = 64);
        case(true, "pixel 64 to the north", &|r| r.props[0].1[0].1[0].2 = -63);
        case(false, "pixel 65 to the north", &|r| r.props[0].1[0].1[0].2 = -64);
        case(true, "pixel 64 from a sort tile one column east", &|r| r.props[0].1[1].1[1].1 = 79);
        case(false, "pixel 65 from a sort tile one column east", &|r| r.props[0].1[1].1[1].1 = 80);
        case(true, "pixel 64 from a sort tile one row south", &|r| r.props[0].1[0].1[0] = (0, 0, 79, 0, 1));
        case(false, "pixel 65 from a sort tile one row south", &|r| r.props[0].1[0].1[0] = (0, 0, 80, 0, 1));
        case(false, "sector 0", &|r| r.recs[0].0 = 0);
        case(false, "sector 61", &|r| r.recs[0].0 = 61);
        case(false, "tile 3136", &|r| r.recs[0].1 = 3136);
        case(false, "no base object", &|r| r.recs[0].2 = 0);
        case(false, "a loop with an open object", &|r| r.recs[0].3 = 1);
        case(false, "a gate without an open object", &|r| r.recs[1].3 = 0);
        case(false, "a gate with one object for both states", &|r| r.recs[1].3 = 0x93);
        case(false, "prop 2 of 2", &|r| r.recs[0].4 = 2);
        case(false, "a phase of a whole round", &|r| r.recs[0].5 = 1000);
        case(false, "a gate with a phase", &|r| r.recs[1].5 = 1);
        case(true, "a slice in the last column", &|r| r.recs[0].1 = 54);
        case(false, "a slice past the last column", &|r| r.recs[0].1 = 55);
        case(true, "a lane to the last column", &|r| r.recs[1].1 = 53);
        case(false, "a lane past the last column", &|r| {
            r.recs[1].1 = 54;
            r.props[1].1[0].1.clear();
        });
        case(false, "a loop on a gate's last lane tile", &|r| r.recs[0].1 = 202);
        case(true, "a loop beside a gate", &|r| r.recs[0].1 = 203);
        case(true, "the same tile in another sector", &|r| r.recs[0] = (35, 200, 0x93, 0, 0, 0));
    }
}
