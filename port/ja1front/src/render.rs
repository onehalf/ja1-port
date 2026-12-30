//! The static scene (tactical_map.md "Back buffer", "Drawing order").
use crate::data::{Common, ExeTables, Tileset, RAW_FIRST, SHADOW_IDS};
use crate::sprite::Px;
use crate::newpics::{Placed, Shown};
use crate::soldier::{draw_soldier, SoldierEnv, REC};
use crate::cursor::{self, CursorEnv, CursorState};
use crate::panel::Font;
use std::cell::RefCell;

pub const PITCH: i32 = 384;
pub const HEIGHT: i32 = 28 + 14 * 57 + 28; // 854
pub const WIN_X: i32 = 32;
pub const WIN_Y: i32 = 28;
pub const MAP: i32 = 56;
/// Widest window that fits the 384-pixel buffer after the 32-pixel margin.
pub const MAX_COLS: i32 = (PITCH - WIN_X) / 16; // 22
/// The effect pictures' bottom limit in back-buffer rows (`draw_effect`: y > 252 - picture height draws nothing).
pub const FX_BOTTOM: i32 = 252;

// #98 mod ui_revamp (uirevamp.rs): the wide back buffer of the mod's own draw path as (pitch, height, effect
// bottom). None = the 1.13b 384 x 854 buffer; the 1.13b path never sets it.
thread_local! { static WIDE: std::cell::Cell<Option<(i32, i32, i32)>> = const { std::cell::Cell::new(None) }; }

/// The back buffer's row length: 384, or the mod's wide pitch inside `with_wide`.
pub fn pitch() -> i32 {
    WIDE.with(|w| w.get().map_or(PITCH, |w| w.0))
}

/// The back buffer's rows: 854, or the mod's wide height inside `with_wide`.
pub fn height() -> i32 {
    WIDE.with(|w| w.get().map_or(HEIGHT, |w| w.1))
}

/// The effect bottom limit: 252, or inside `with_wide` the same 56 rows under the view's real bottom.
pub fn fx_bottom() -> i32 {
    WIDE.with(|w| w.get().map_or(FX_BOTTOM, |w| w.2))
}

// Insert #15647 B7 (#98 ui_revamp): `with_top(n, f)` = `window` cuts `n` more back buffer rows above the window
// (the top margin, where the passes draw the part of a sprite of the window's first row that rises above it).
thread_local! { static TOP: std::cell::Cell<i32> = const { std::cell::Cell::new(0) }; }

/// Runs `f` with `n` (0..=WIN_Y) margin rows above the window kept by `window` / `window_then` (see `TOP`).
pub fn with_top<R>(n: i32, f: impl FnOnce() -> R) -> R {
    struct Reset(i32);
    impl Drop for Reset {
        fn drop(&mut self) {
            TOP.with(|t| t.set(self.0));
        }
    }
    let _reset = Reset(TOP.with(|t| t.replace(n.clamp(0, WIN_Y))));
    f()
}

/// Runs `f` with a back buffer for a view of `cols` x `rows` tiles (the 1.13b margins: 32 left and right, 28 top and
/// bottom). Insert #15017 rule 5: the effect cull uses the real view bottom (252 = 28 + 14 * 12 + 56 in 1.13b).
pub fn with_wide<R>(cols: i32, rows: i32, f: impl FnOnce() -> R) -> R {
    struct Reset(Option<(i32, i32, i32)>);
    impl Drop for Reset {
        fn drop(&mut self) {
            WIDE.with(|w| w.set(self.0));
        }
    }
    let rows = rows.max(1);
    let wide = ((WIN_X + 16 * cols + WIN_X).max(PITCH), (WIN_Y + 14 * (rows + 1) + WIN_Y).max(HEIGHT),
                WIN_Y + 14 * rows + 56);
    let _reset = Reset(WIDE.with(|w| w.replace(Some(wide))));
    f()
}

pub struct Scene<'a> {
    pub common: &'a Common,
    pub exe: &'a ExeTables,
    pub ts: &'a Tileset,
    pub sector: usize,
    pub c0: i32,
    pub r0: i32,
    pub cols: i32,
    pub rows: i32,
    /// A given tile map (3136 x 8 bytes, map index = row * 56 + column) instead of TERRAIN.DAT.
    pub tilemap: Option<&'a [u8]>,
    /// Soldier records (48 x 512, anchor fields written), script words and draw environment.
    pub soldiers: Option<SceneSoldiers<'a>>,
    /// The tile cursor (cursor.md "Drawing"), drawn when given.
    pub cursor: Option<SceneCursor<'a>>,
    /// The "sees enemies" line (panel.md "Tactical messages"): font 2, text and centre x, drawn after the cursor.
    /// Texts on the view after the cursor pass (panel.md "Tactical messages"): font, text, x, y, fg; centred.
    pub lines: Vec<(&'a Font, Vec<u8>, i32, i32, u8)>,
    /// The effect records (combat.md "Drawing the effect records"): the pictures and the `fx_anims` bytes.
    pub fx: Option<SceneFx<'a>>,
    /// The Control Panel switch Shadows (save byte 21542): off = no shadow pass (tactical_map.md pass 2).
    pub shadows: bool,
    /// The roofs flag (tactical_map.md "Drawing order"); off = every ground sprite and tall object, no roofs.
    pub roofs: bool,
    /// Time compression on (panel.md "The turn banner and the other view texts"): after the first n `lines` the
    /// window's pixels become table[pixel].
    pub dark: Option<(usize, &'a [u8; 256])>,
    /// View modes 2 and 3: the slot portraits over the map, before the texts (TacticalRedraw 0x17759).
    pub portraits: Option<RefCell<crate::panel::ViewPortraits<'a>>>,
    /// The world's ground items (200 x 12 bytes; tactical_map.md "Ground items"); None = none drawn.
    pub ground: Option<&'a [u8]>,
}

/// The effect pictures of MAIN.DAT (combat.md "Drawing the effect records").
pub struct FxSheets {
    /// EXPLODE.PCX: 1596 x 60, 21 frames of 76 x 60.
    pub explode: Vec<u8>,
    /// SMOKBOMB.PCC: 420 x 34, 10 frames of 42 x 34.
    pub smoke: Vec<u8>,
}

/// Width and height of EXPLODE.PCX and SMOKBOMB.PCC.
pub const EXPLODE_W: usize = 1596;
pub const EXPLODE_H: usize = 60;
pub const SMOKE_W: usize = 420;
pub const SMOKE_H: usize = 34;

impl FxSheets {
    /// The two pictures from MAIN.DAT in the directory of JA.EXE.
    pub fn load(exe_path: &str) -> std::io::Result<FxSheets> {
        let dir = std::path::Path::new(exe_path).parent().map(|p| p.to_path_buf()).unwrap_or_default();
        let main = crate::datacache::read(dir.join("DAT").join("MAIN.DAT"))?;
        let pic = |name: &str, w: usize, h: usize| -> std::io::Result<Vec<u8>> {
            let (pw, ph, px) = crate::panel::pcx(&crate::panel::archive_member(&main, name)?)?;
            // SPEC GAP: a picture of another size is cut or padded with 0 to the size the original loads.
            let mut v = vec![0u8; w * h];
            for r in 0..h.min(ph) {
                for c in 0..w.min(pw) {
                    v[r * w + c] = px[r * pw + c];
                }
            }
            Ok(v)
        };
        Ok(FxSheets { explode: pic("EXPLODE.PCX", EXPLODE_W, EXPLODE_H)?, smoke: pic("SMOKBOMB.PCC", SMOKE_W, SMOKE_H)? })
    }
}

/// The effect records to draw: the pictures and the `fx_anims` buffer (16 x 0x12 bytes).
pub struct SceneFx<'a> {
    pub sheets: &'a FxSheets,
    pub entries: &'a [u8],
    /// tactical_map.md "Animated tiles": the frame of each tile animation 0..9 (None = count 0).
    pub tile_frames: [Option<u8>; 10],
    /// tactical_map.md "Props": the draw clock of the loops and the gate swings.
    pub props: &'a crate::newpics::PropClock,
}

pub struct SceneCursor<'a> {
    pub st: RefCell<&'a mut CursorState>,
    pub font0: &'a Font,
}

pub struct SceneSoldiers<'a> {
    pub env: SoldierEnv<'a>,
    pub records: RefCell<&'a mut [u8]>,
    pub script_words: &'a [u16],
    /// tactical_map.md "Soldier texts" (None = the soldiers only, as the test interface draws them).
    pub texts: Option<RefCell<SoldierTexts<'a>>>,
}

/// tactical_map.md "Soldier texts": fonts 0 and 1, remap table 0, the lit and the named slot (cursor.md "Hover"),
/// the hit numbers (5 bytes per slot).
pub struct SoldierTexts<'a> {
    pub font0: &'a Font,
    pub font1: &'a Font,
    pub table0: [u8; 256],
    pub lit: u8,
    pub named: u8,
    pub dmg_text: &'a [u8],
    /// The boxes of the hit numbers drawn in this frame (hitnum.rs).
    pub boxes: Vec<crate::hitnum::Rect>,
}

struct Buf(Vec<u8>);

impl Buf {
    #[inline]
    fn put(&mut self, off: i64, v: u8) {
        // A pixel outside 0 .. 384 x 854 - 1 is dropped; x >= 384 simply lands on the next row.
        if off >= 0 && (off as usize) < self.0.len() {
            self.0[off as usize] = v;
        }
    }
    /// A prop's slice: clipped on all four sides of the buffer, so no pixel lands on the next row.
    fn slice(&mut self, px: &[Px], x: i32, y: i32) {
        for p in px {
            let (px, py) = (x + p.col, y + p.row);
            if (0..pitch()).contains(&px) && (0..height()).contains(&py) {
                self.0[(py * pitch() + px) as usize] = p.val;
            }
        }
    }
    fn sprite(&mut self, px: &[Px], x: i32, y: i32) {
        for p in px {
            let off = (y + p.row) as i64 * pitch() as i64 + (x + p.col) as i64;
            self.put(off, p.val);
        }
    }
}

impl<'a> Scene<'a> {
    fn on_map(&self, c: i32, r: i32) -> bool {
        let (mc, mr) = (self.c0 + c, self.r0 + r);
        (0..MAP).contains(&mc) && (0..MAP).contains(&mr)
    }
    /// Tile bytes of window tile (c, r); the caller checks `on_map`.
    fn tile(&self, c: i32, r: i32) -> [u8; 5] {
        if let Some(m) = self.tilemap {
            let k = ((self.r0 + r) * 56 + self.c0 + c) as usize;
            return [m[k * 8], m[k * 8 + 1], m[k * 8 + 2], m[k * 8 + 3], m[k * 8 + 4]];
        }
        self.common.tile(self.sector, (self.c0 + c) as usize, (self.r0 + r) as usize)
    }
    /// Tile byte 7 (path marks) of window tile (c, r); 0 without a tile map.
    fn mark(&self, c: i32, r: i32) -> u8 {
        match self.tilemap {
            Some(m) => m[((self.r0 + r) * 56 + self.c0 + c) as usize * 8 + 7],
            None => 0,
        }
    }
    /// tactical_map.md "Ground items": the item picture of window tile (c, r), if it shows one.
    fn ground_item(&self, c: i32, r: i32) -> Option<&'a [Px]> {
        use crate::config::read;
        self.ground_item_with(c, r, || read::gun_art(read::var("JA1_GUN_ART").as_deref()))
    }
    /// `ground_item` with the switch `gun_art` given (read only for a gun that it changes).
    fn ground_item_with(&self, c: i32, r: i32, gun_art: impl FnOnce() -> bool) -> Option<&'a [Px]> {
        let (m, gi) = (self.tilemap?, self.ground?);
        let g = m[((self.r0 + r) * 56 + self.c0 + c) as usize * 8 + 6] as usize;
        if g >= 200 || gi.get(12 * g + 6).map_or(true, |&b| b as i8 <= 0) {
            return None;
        }
        // A gun of ours has its own sprite; the Uzi without UZI.SPR shows the retail one.
        let own = ja1logic::guns::plain_row(gi[12 * g], gi[12 * g + 8]).and_then(|k| self.ts.items.get(ja1logic::guns::UZI_TYPE as usize + k));
        if let Some(v) = own.filter(|v| !v.is_empty()) {
            return Some(v.as_slice());
        }
        // Option `gun_art`: the Ithaca 37 and the Mossberg 590, plain or Modified.
        if let Some(k) = crate::gunart::ground_place(gi[12 * g]) {
            let art = self.ts.items.get(ja1logic::guns::UZI_TYPE as usize + k);
            if let Some(v) = art.filter(|_| gun_art()) {
                return Some(v.as_slice());
            }
        }
        let s = *self.exe.item_sprite.get(gi[12 * g] as usize)? as usize;
        self.ts.items.get(s).map(|v| v.as_slice())
    }
    /// Insert #16591 part 3 (port only, by record): the money behind a crack is drawn LIFT pixels higher, so the wall
    /// edge does not hide half of it. Every other item: 0.
    fn money_lift(&self, c: i32, r: i32) -> i32 {
        const LIFT: i32 = 4;
        let (Some(m), Some(gi)) = (self.tilemap, self.ground) else { return 0 };
        let k = ((self.r0 + r) * 56 + self.c0 + c) as usize;
        let g = m[k * 8 + 6] as usize;
        let money = g < 200 && gi.get(12 * g) == Some(&ja1logic::ai::cracks::MONEY);
        if money && self.exe.pics.behind_crack(self.sector, k) { LIFT } else { 0 }
    }
    /// Occupant byte t5 of a map tile by linear index (0 without a tile map; no soldiers there).
    fn occupant_at(&self, k: i32) -> u8 {
        match self.tilemap {
            Some(m) if (0..(MAP * MAP)).contains(&k) => m[k as usize * 8 + 5],
            _ => 0x40,
        }
    }
    fn t1_at(&self, k: i32) -> Option<u8> {
        if !(0..(MAP * MAP)).contains(&k) {
            return None;
        }
        let (col, row) = ((k % MAP) as usize, (k / MAP) as usize);
        Some(match self.tilemap {
            Some(m) => m[k as usize * 8 + 1],
            None => self.common.tile(self.sector, col, row)[1],
        })
    }
    /// combat.md "Drawing the effect records": entries 1..15 with count ≠ 0 and kind ≠ 0.
    /// DrawProjectilePass? 0x17548: the projectiles in flight (the shadow sprite +0x1C5 at (+0xF6, +0x9E) of slots
    /// 0..15 and 40..47 with +0x1C7 set, combat.md "Projectile flight"), then the effect records: kind 0 = the
    /// sprite of its look's frame table at the count (bullet puff / splash), else the explosion frames.
    fn effects(&self, buf: &mut Buf, fx: &SceneFx) {
        if let Some(sd) = &self.soldiers {
            let recs = sd.records.borrow();
            for s in (0..16).chain(40..48) {
                let Some(r) = recs.get(s * REC..(s + 1) * REC) else { continue };
                // Mods gun_roles and burst: the other bullets of a shot, and the trail behind each one (shotpic.rs).
                // The gun of a short merc look is lower: the trail starts there.
                let step = sd.env.gun_step(s, r);
                let muzzle = ja1logic::guns::muzzle(s).filter(|_| r[0x1BF] == 3).map(|m| crate::shotpic::moved(m, step));
                let bullet = |buf: &mut Buf, j: usize, sprite: u8, x: i32, y: i32| {
                    let (mut x, mut y) = (x, y);
                    if let Some(m) = &muzzle {
                        (x, y) = crate::shotpic::fan(m, (x, y), j);
                        self.dots(buf, &crate::shotpic::trail(m.at, (x, y), m.burst));
                    }
                    self.world_sprite(buf, sprite as usize, x, y);
                };
                if r[0x1C7] != 0 {
                    let (x, y) = (i16::from_le_bytes([r[0xF6], r[0xF7]]) as i32, i16::from_le_bytes([r[0x9E], r[0x9F]]) as i32);
                    bullet(buf, 0, r[0x1C5], x, y);
                }
                if r[0x1BF] == 3 {
                    for (j, (sprite, x, y)) in ja1logic::guns::air_sprites(s).into_iter().enumerate() {
                        bullet(buf, j + 1, sprite, x as i32, y as i32);
                    }
                }
            }
            // The spark and the smoke at the muzzle: an enemy out of sight shows none.
            for mut f in ja1logic::guns::flashes() {
                let Some(r) = recs.get(f.slot * REC..(f.slot + 1) * REC) else { continue };
                if !crate::soldier::in_sight(r, f.slot, &sd.env) {
                    continue;
                }
                let step = sd.env.gun_step(f.slot, r);
                f.at = (f.at.0 + step.0, f.at.1 + step.1);
                self.dots(buf, &crate::shotpic::smoke(&f));
                if let Some(n) = crate::shotpic::spark(f.age) {
                    self.world_sprite(buf, n, f.at.0 - 8, f.at.1 - 7);
                }
            }
        }
        let table0 = &self.ts.table0;
        for k in 1..16 {
            let Some(e) = fx.entries.get(k * 0x12..(k + 1) * 0x12) else { break };
            let (c, kind) = (e[0] as i8 as i32, e[0xB]);
            if c == 0 {
                continue;
            }
            let x = i16::from_le_bytes([e[5], e[6]]) as i32;
            let y = i16::from_le_bytes([e[7], e[8]]) as i32;
            if kind == 0 {
                // The frame tables of host op 178's looks: 0 splash 0x95670, 1 puff 0x9566B (5 bytes each, frame 0
                // unused); the original reads table + count (s8).
                // SPEC GAP: other looks and counts outside 0..4 have no kind-0 table here; nothing is drawn.
                let look = i32::from_le_bytes([e[0xC], e[0xD], e[0xE], e[0xF]]);
                let table: &[u8] = match look {
                    0 => &[0, 0x7C, 0x7D, 0x7E, 0x7F],
                    1 => &[0, 0x78, 0x79, 0x7A, 0x7B],
                    _ => &[],
                };
                if let Some(&n) = usize::try_from(c).ok().and_then(|i| table.get(i)) {
                    self.world_sprite(buf, n as usize, x, y);
                }
                continue;
            }
            draw_effect(&mut buf.0, fx.sheets, table0, c, kind, x - 16 * self.c0 + WIN_X, y - 14 * self.r0 + WIN_Y);
        }
    }
    /// DrawSpriteAtWorld 0x1698C: sprite 413 + n at world pixel (x, y) when 16 < X < view_w + 32 and
    /// 14 < Y < view_h + 28 (X, Y = the back-buffer position).
    fn world_sprite(&self, buf: &mut Buf, n: usize, x: i32, y: i32) {
        let (bx, by) = (x - 16 * self.c0 + WIN_X, y - 14 * self.r0 + WIN_Y);
        if bx > 16 && by > 14 && bx < 16 * self.cols + 32 && by < 14 * self.rows + 28 {
            self.sprite(buf, 413 + n, bx, by);
        }
    }
    /// Dots at world pixels, inside the view only, mixed with the picture under them.
    fn dots(&self, buf: &mut Buf, dots: &[crate::shotpic::Dot]) {
        for d in dots {
            let (x, y) = (d.x - 16 * self.c0, d.y - 14 * self.r0);
            if (0..16 * self.cols).contains(&x) && (0..14 * self.rows).contains(&y) {
                let off = ((y + WIN_Y) * pitch() + x + WIN_X) as usize;
                if let Some(&under) = buf.0.get(off) {
                    buf.put(off as i64, crate::shotpic::mix(&self.ts.palette, under, d));
                }
            }
        }
    }
    fn corner(c: i32, r: i32) -> (i32, i32) {
        (WIN_X + 16 * c, WIN_Y + 14 * r)
    }
    fn sprite(&self, buf: &mut Buf, n: usize, x: i32, y: i32) {
        // SPEC GAP: sprite numbers at or past 1293 (a large t1/t2/t3 or composite value) are raw bitmaps, not code;
        // the spec does not say what the game draws then. They are not drawn here.
        if let Some(px) = self.ts.sprites.get(n) {
            buf.sprite(px, x, y);
        }
    }

    /// tactical_map.md "Props": what the props of the sector show. A slice whose sort tile has a roof over it is left
    /// out, as a tall object there is.
    fn props(&self) -> Shown<'a> {
        let still = Default::default();
        let mut s = self.exe.pics.show(self.sector, |k| {
            self.t1_at(k as i32)
                .filter(|&t1| self.common.t1class[t1 as usize] == crate::newpics::CLASS || t1 == crate::newpics::CRACK_BASE)
                .unwrap_or(0)
        }, self.fx.as_ref().map_or(&still, |fx| fx.props));
        s.slices.retain(|p| !self.roofs || self.exe.gv_t3[self.tile(p.key.1 - self.c0, p.key.0 - self.r0)[3] as usize] != 0);
        s
    }
    /// Draws the first slices of `left` whose key is below `end`.
    fn slices(&self, buf: &mut Buf, left: &mut &[Placed], end: (i32, i32, u8)) {
        while let Some((p, rest)) = left.split_first().filter(|(p, _)| p.key < end) {
            buf.slice(p.px, WIN_X + p.x - 16 * self.c0, WIN_Y + p.y - 14 * self.r0);
            *left = rest;
        }
    }

    fn shadow(&self, buf: &mut Buf, id: usize, x: i32, y: i32) {
        let Some(&(bmp, dx, dy)) = self.exe.shadow.get(id) else { return };
        let entry = RAW_FIRST + bmp as usize;
        // SPEC GAP: a table bitmap number past entry 1326 is not described; such a shadow is not drawn.
        let Some(&src) = self.ts.offsets.get(entry) else { return };
        let (sx, sy) = (x + dx as i32, y + dy as i32);
        // Quirk: rows above the buffer top are skipped, but 14 rows are still drawn, reading on past this bitmap.
        // SPEC GAP: "reading on into the next bitmap" is taken as the bytes that follow this entry in the bank file.
        let skip = if sy < 0 { -sy } else { 0 };
        for i in 0..14 {
            let srow = (skip + i) as usize;
            let by = sy + skip + i;
            for j in 0..16 {
                let v = self.ts.bank.get(src + srow * 16 + j as usize).copied().unwrap_or(0);
                if v == 0 {
                    continue;
                }
                let off = by as i64 * pitch() as i64 + (sx + j) as i64;
                if off < 0 || off as usize >= buf.0.len() {
                    continue;
                }
                let d = buf.0[off as usize];
                buf.0[off as usize] = if v == 0x17 { self.ts.table28[d as usize] } else { self.ts.table0[v as usize] };
            }
        }
    }

    /// tactical_map.md "Soldier texts": after the soldier's bitmap, at its place (x, y, width w).
    fn soldier_texts(&self, buf: &mut [u8], tx: &mut SoldierTexts, rec: &[u8], (x, y, w): (i32, i32, i32)) {
        let slot = rec[0x17A];
        let s16 = |o: usize| i16::from_le_bytes([rec[o], rec[o + 1]]) as i32;
        if rec[0x1D2] == 0 {
            if slot == tx.lit || slot == tx.named {
                if let Some(sc) = &self.cursor {
                    let mut st = sc.st.borrow_mut();
                    st.label_y = (if s16(0x114) < 0x38 { y + 8 } else { y - 3 }) as i16;
                    st.label_x = (x + w / 2) as i16;
                }
            }
        } else {
            let (hx, hy) = (x + s16(0xD8), y + s16(0xDA));
            let k = 5 * slot as usize;
            let t = tx.dmg_text.get(k..(k + 5).min(tx.dmg_text.len())).unwrap_or(&[]).to_vec();
            // The sum of a shotgun shot or a burst: its hits have their own numbers (hitnum.rs, after the cursor pass).
            let split = crate::hitnum::shows_sum(&ja1logic::guns::hit_numbers(), slot as usize, &t);
            if crate::hitnum::in_window(hx, hy, self.rows) && !split {
                tx.boxes.push(crate::hitnum::text_box(tx.font1, &t, hx, hy));
                cursor::text(buf, tx.font1, &mut tx.table0, &t, hx, hy, false, 0xFF, 1, false);
            }
        }
        if slot < 8 && rec[0x195] != 0 {
            let n: Vec<u8> = rec[0x16E..0x177].iter().copied().take_while(|&b| b != 0).collect();
            cursor::text(buf, tx.font0, &mut tx.table0, &n, x + w / 2, y + 0x12, true, 0xFF, 1, true);
        }
    }

    /// The hit numbers of shotgun shots and bursts (hitnum.rs) on soldiers in sight and in the window: box and text.
    fn hit_numbers(&self) -> Vec<(crate::hitnum::Rect, Vec<u8>)> {
        let Some(sd) = &self.soldiers else { return vec![] };
        let Some(tx) = &sd.texts else { return vec![] };
        let (recs, tx) = (sd.records.borrow(), tx.borrow());
        let view = (WIN_X, WIN_Y, 16 * self.cols, 14 * self.rows);
        ja1logic::guns::hit_numbers()
            .iter()
            .filter(|n| recs.get(n.to * REC..(n.to + 1) * REC).is_some_and(|r| crate::soldier::in_sight(r, n.to, &sd.env)))
            .filter_map(|n| {
                let at = (n.at.0 - 16 * self.c0 + WIN_X, n.at.1 - 14 * self.r0 + WIN_Y);
                let t = format!("-{}", n.damage).into_bytes();
                crate::hitnum::place(tx.font1, &t, n, at, view).map(|b| (b, t))
            })
            .collect()
    }

    /// The whole back buffer (384 x 854) after the four steps. The port redraws the panel instead of retaining
    /// the original's per-element screen rectangle (0x46850) for temporary element animations.
    pub fn back_buffer(&self) -> Vec<u8> {
        let mut buf = Buf(vec![0u8; (pitch() * height()) as usize]);
        // cursor.md "Drawing": the full redraw clears under_soldier and the hover label first.
        let mut cenv = self.cursor.as_ref().map(|sc| {
            let mut st = sc.st.borrow_mut();
            st.under_soldier = 0;
            st.label_x = -1;
            CursorEnv {
                table: &self.exe.cursor,
                font0: sc.font0,
                table0: self.common.remap[0],
                view_x: 16 * self.c0,
                view_y: 14 * self.r0,
                view_w: 16 * self.cols,
                view_h: 14 * self.rows,
            }
        });
        let (gv1, gv3) = (&self.exe.gv_t1, &self.exe.gv_t3);
        let (t1c, t2c) = (&self.common.t1class, &self.common.t2class);
        // For a cols x rows window the spec's 13 / 14 / 11 / 12 are cols-1 / cols / rows-1 / rows.

        // 1. Ground, window tiles, row by row.
        for r in 0..self.rows {
            for c in 0..self.cols {
                let [t0, t1, t2, t3, _] = self.tile(c, r);
                let (x, y) = Self::corner(c, r);
                if (gv1[t1 as usize] != 0 && gv3[t3 as usize] != 0) || t3 == 0x73 || !self.roofs {
                    self.sprite(&mut buf, t0 as usize, x, y);
                }
                if t1 != 0 && t1c[t1 as usize] < 6 && t3 != 0x73 {
                    self.sprite(&mut buf, 157 + t1 as usize, x, y);
                }
                if t2 != 0 && t2c[t2 as usize] < 12 {
                    self.sprite(&mut buf, 413 + t2 as usize, x, y);
                }
                if t1 < 0x75 {
                    if let Some(px) = self.ground_item(c, r) {
                        buf.sprite(px, x, y - self.money_lift(c, r));
                    }
                }
                // The path marks of tile byte 7 (select.md).
                let b7 = self.mark(c, r);
                let n = (b7 >> 4) as usize;
                if n != 0 {
                    self.sprite(&mut buf, if n < 10 { 644 + n } else { 595 }, x, y);
                }
                if b7 & 0x0F != 0 {
                    self.sprite(&mut buf, 652 + (b7 & 0x0F) as usize, x, y);
                }
                // tactical_map.md "Animated tiles" (the front-end clears t3 itself when the count runs out).
                if (1..=9).contains(&t3) {
                    if let Some(f) = self.fx.as_ref().and_then(|fx| fx.tile_frames[t3 as usize]) {
                        self.sprite(&mut buf, 413 + f as usize, x, y);
                    }
                }
            }
        }

        // 2. Shadows, rows -1..rows, columns -1..cols-1 (only tiles on the map), while the switch Shadows is on.
        for r in (-1..=self.rows).filter(|_| self.shadows) {
            for c in -1..self.cols {
                if !self.on_map(c, r) {
                    continue;
                }
                let id = (self.tile(c, r)[4] & 0x7F) as i32;
                if id >= SHADOW_IDS as i32 {
                    continue;
                }
                let (x, y) = Self::corner(c, r);
                if id < 0x40 {
                    let (px, py) = (x + 2, y - 2);
                    self.shadow(&mut buf, id as usize, px, py);
                    // DrawShadow2x2 0x16588.
                    for (k, (ox, oy)) in [(1, (-16, 0)), (2, (0, -14)), (3, (-16, -14))] {
                        let (qx, qy) = (px + ox, py + oy);
                        // SPEC GAP: "its position" is taken as the placement point before the table dx, dy.
                        // SPEC GAP: ids id-1..id-3 below 0 (id < 3) are not described; they are skipped.
                        if qx < 0 || qy < 0 || id - k < 0 {
                            continue;
                        }
                        self.shadow(&mut buf, (id - k) as usize, qx, qy);
                    }
                } else {
                    self.shadow(&mut buf, id as usize, x, y);
                }
            }
        }

        // Target mark: after the shadows, before soldiers and objects.
        if let (Some(sc), Some(env)) = (&self.cursor, cenv.as_mut()) {
            let mut st = sc.st.borrow_mut();
            let occ = self.occupant_at(st.tile);
            let slot = (occ & 0x7F) as usize;
            let cc = self.soldiers.as_ref().and_then(|sd| sd.records.borrow().get(slot * REC + 0x9C).copied());
            cursor::target_mark(&mut buf.0, &self.ts.sprites, env, &mut st, occ, if slot < 48 { cc.unwrap_or(0) } else { 0 });
        }

        // 3. Soldiers and objects, rows -1..rows, columns -1..cols, only tiles on the map. The slices of the props come
        // in between in the order of their sort tiles, those of tiles outside this range too (tactical_map.md "Props").
        let props = self.props();
        let mut slices = &props.slices[..];
        for r in -1..=self.rows {
            for c in -1..=self.cols {
                self.slices(&mut buf, &mut slices, (self.r0 + r, self.c0 + c, 0));
                if !self.on_map(c, r) {
                    continue;
                }
                let [_, t1, _, t3, _] = self.tile(c, r);
                let class = t1c[t1 as usize];
                let (x, y) = Self::corner(c, r);
                let k = (self.r0 + r) * MAP + self.c0 + c;
                let occ = (self.occupant_at(k) & 0x7F) as usize;
                if occ < 0x30 {
                    if let Some(sd) = &self.soldiers {
                        let mut recs = sd.records.borrow_mut();
                        if (occ + 1) * REC <= recs.len() {
                            let (head, tail) = recs.split_at_mut((occ + 1) * REC);
                            let rec = &mut head[occ * REC..];
                            // SPEC GAP: a script word list shorter than the slot number gives script word 0.
                            let sw = sd.script_words.get(occ).copied().unwrap_or(0);
                            let at = draw_soldier(&mut buf.0, &sd.env, rec, tail, sw, self.c0, self.r0, self.cols, self.rows);
                            if let (Some(at), Some(tx)) = (at, &sd.texts) {
                                self.soldier_texts(&mut buf.0, &mut tx.borrow_mut(), rec, at);
                            }
                        }
                    }
                    if c >= 0 && r >= 0 {
                        if let Some(nt1) = self.t1_at(k - 55) {
                            if nt1 == 0x41 || nt1 == 0x60 {
                                self.sprite(&mut buf, 157 + nt1 as usize, x + 16, y - 14);
                            }
                        }
                    }
                }
                let tall_ok = c >= 0 && r >= 0; // window tiles and column cols / row rows, not -1
                if class >= 7 {
                    if tall_ok && (gv3[t3 as usize] != 0 || !self.roofs) {
                        let (ox, oy) = if t1 > 0x82 { (x - 2, y - 1) } else { (x, y) };
                        // A prop stands in the place of its object, with no (-2, -1) shift; an item on the tile keeps its
                        // place.
                        if props.minis.contains_key(&(k as usize)) {
                            self.slices(&mut buf, &mut slices, (self.r0 + r, self.c0 + c, 1));
                        } else {
                            self.sprite(&mut buf, 157 + t1 as usize, ox, oy);
                        }
                        // The ground item on a tall object (t1 >= 0x75) at (-3, -3) from the object.
                        if t1 >= 0x75 {
                            if let Some(px) = self.ground_item(c, r) {
                                buf.sprite(px, ox - 3, oy - 3);
                            }
                        }
                    }
                } else if class == 6 {
                    let (px, py) = (x + 2, y - 2);
                    self.sprite(&mut buf, 157 + t1 as usize, px, py);
                    // SPEC GAP: the composite table starts at t1 = 0x27; a class-6 t1 below that has no entry and
                    // gets only its own sprite.
                    // DrawComposite2x2 0x164BC.
                    if t1 >= 0x27 {
                        let [al, ab, le] = self.exe.composite[(t1 - 0x27) as usize];
                        // SPEC GAP: "overlay numbers" are drawn as sprite 413 + n (like t2), including n = 0.
                        for (n, (ox, oy)) in [(ab, (0, -14)), (al, (-16, -14)), (le, (-16, 0))] {
                            let (qx, qy) = (px + ox, py + oy);
                            if qx < 0 || qy < 0 {
                                continue;
                            }
                            self.sprite(&mut buf, 413 + n as usize, qx, qy);
                        }
                    }
                }
            }
        }

        self.slices(&mut buf, &mut slices, (MAP, 0, 0));

        // 4. Overlays and roofs, window tiles.
        for r in 0..self.rows {
            for c in 0..self.cols {
                let [_, _, t2, t3, _] = self.tile(c, r);
                let (x, y) = Self::corner(c, r);
                if t2 > 0x3F {
                    self.sprite(&mut buf, 413 + t2 as usize, x, y);
                }
                if t3 > 0x50 && t3 != 0x73 && self.roofs {
                    self.sprite(&mut buf, 413 + t3 as usize, x, y);
                }
            }
        }
        // 5. The projectiles in flight and the effect records (combat.md "Drawing the effect records").
        if let Some(fx) = &self.fx {
            self.effects(&mut buf, fx);
        }
        let numbers = self.hit_numbers();
        // Cursor pass: the last step of 1.13b.
        if let (Some(sc), Some(env)) = (&self.cursor, cenv.as_mut()) {
            let mut st = sc.st.borrow_mut();
            static NO_MAP: [u8; 3136 * 8] = [0; 3136 * 8];
            let recs = self.soldiers.as_ref().map(|sd| sd.records.borrow());
            let marks = recs.as_ref().filter(|r| r.len() >= 48 * REC).map(|r| (&r[..], self.tilemap.unwrap_or(&NO_MAP)));
            // Insert #16222 part 2 (not 1.13b): the X of walk mode is the hand on what a hand click moves. Only the picture:
            // the click still reads the X, so its steps stay.
            let x = st.value;
            let hand = x == 0xB5 && st.mode == 1
                && self.tilemap.is_some_and(|m| ja1logic::ai::gates::shows_hand(self.sector.wrapping_sub(1), m, st.tile));
            st.value = if hand { 0x94 } else { x };
            // The health word (or the name) of the hovered soldier gives way to a hit number.
            if let Some(tx) = self.soldiers.as_ref().and_then(|sd| sd.texts.as_ref()) {
                let mut tx = tx.borrow_mut();
                tx.boxes.extend(numbers.iter().map(|n| n.0));
                crate::hitnum::SEEN.with(|s| *s.borrow_mut() = (tx.boxes.clone(), None));
                if st.label_x >= 0 && crate::hitnum::on() {
                    let l = crate::hitnum::label_box(sc.font0, &st.label, st.label_x as i32, st.label_y as i32);
                    let waits = tx.boxes.iter().any(|b| crate::hitnum::touch(*b, l));
                    if waits {
                        st.label_x = -1;
                    }
                    crate::hitnum::SEEN.with(|s| s.borrow_mut().1 = Some(st.label_x < 0));
                }
            }
            cursor::cursor_pass(&mut buf.0, &self.ts.sprites, env, &mut st, marks, self.ground);
            st.value = x;
        }
        // Mods gun_roles and burst: the numbers of the pellets and bullets, over the trees, the cursor and the marks.
        if let Some(tx) = self.soldiers.as_ref().and_then(|sd| sd.texts.as_ref()) {
            let tx = &mut *tx.borrow_mut();
            for (b, t) in &numbers {
                cursor::text(&mut buf.0, tx.font1, &mut tx.table0, t, b.0, b.1, false, 0xFF, 1, false);
            }
        }
        if let (Some(v), Some(sd)) = (&self.portraits, &self.soldiers) {
            v.borrow_mut().draw(&mut buf.0, &mut sd.records.borrow_mut());
        }
        self.view_lines(&mut buf.0, (16 * self.cols) as usize, (14 * self.rows) as usize);
        // Mod aim_chance: over everything, and clear of the other texts.
        if let Some(sc) = &self.cursor {
            let st = sc.st.borrow();
            let mut texts: Vec<_> = self.lines.iter().map(|(f, t, x, y, _)| crate::hitnum::centred_box(f, t, *x, *y)).collect();
            if st.label_x >= 0 {
                texts.push(crate::hitnum::label_box(sc.font0, &st.label, st.label_x as i32, st.label_y as i32));
            }
            if let Some(tx) = self.soldiers.as_ref().and_then(|sd| sd.texts.as_ref()) {
                texts.extend(&tx.borrow().boxes);
            }
            texts.retain(|b| b.2 > 0);
            cursor::aim_label(&mut buf.0, sc.font0, &st, (16 * self.cols, 14 * self.rows), &texts);
        } else {
            cursor::aim_label_none();
        }
        buf.0
    }

    /// The view texts into the back buffer `bb`, with the darkening of `dark` over the w x h window between them.
    fn view_lines(&self, bb: &mut [u8], w: usize, h: usize) {
        for (i, (f, t, x, y, fg)) in self.lines.iter().enumerate() {
            if let Some((_, table)) = self.dark.filter(|d| d.0 == i) {
                dark_rect(bb, table, w, h);
            }
            let mut table0 = self.common.remap[0];
            cursor::text(bb, f, &mut table0, t, *x, *y, true, *fg, 0xFE, false);
        }
        if let Some((_, table)) = self.dark.filter(|d| d.0 >= self.lines.len()) {
            dark_rect(bb, table, w, h);
        }
    }

    /// The 16*cols x 14*rows window, row-major palette indexes.
    pub fn window(&self) -> Vec<u8> {
        self.window_then(|_| {})
    }

    /// `window` with a last drawing step `f` into the back buffer before the window is cut out.
    pub fn window_then(&self, f: impl FnOnce(&mut [u8])) -> Vec<u8> {
        let mut bb = self.back_buffer();
        f(&mut bb);
        let (w, h) = ((16 * self.cols) as usize, (14 * self.rows) as usize);
        let top = TOP.with(|t| t.get()) as usize;
        let mut out = Vec::with_capacity(w * (h + top));
        for y in 0..h + top {
            let at = (WIN_Y as usize - top + y) * pitch() as usize + WIN_X as usize;
            out.extend_from_slice(&bb[at..at + w]);
        }
        out
    }
}

/// The w x h window at (WIN_X, WIN_Y) of the back buffer: each pixel becomes table[pixel].
fn dark_rect(bb: &mut [u8], table: &[u8; 256], w: usize, h: usize) {
    for y in 0..h {
        let at = (WIN_Y as usize + y) * pitch() as usize + WIN_X as usize;
        if let Some(row) = bb.get_mut(at..at + w) {
            for p in row {
                *p = table[*p as usize];
            }
        }
    }
}

impl<'a> Scene<'a> {
    /// The overview picture of view mode 0 (panel.md "The overview picture") with the view's texts, as the
    /// 224 x 168 block at (32, 28) of the back buffer.
    pub fn overview_window(&self, sheet: &[u8], w: &crate::overview::OverviewIn, font0: &crate::panel::Font,
                           cur: Option<&crate::overview::OvCursor>) -> Vec<u8> {
        let mut bb = vec![0u8; (pitch() * height()) as usize];
        if let Some(fx) = &self.fx {
            crate::overview::draw(&mut bb, self.ts, self.exe, self.common, sheet, fx.sheets, w);
        }
        // Step 4: the overview cursor, before the texts.
        if let Some(c) = cur {
            let mut table0 = self.common.remap[0];
            crate::overview::cursor(&mut bb, self.ts, font0, &mut table0, c);
        }
        self.view_lines(&mut bb, crate::overview::OV_W as usize, crate::overview::OV_H as usize);
        let (ow, oh) = (crate::overview::OV_W as usize, crate::overview::OV_H as usize);
        let mut out = Vec::with_capacity(ow * oh);
        for y in 0..oh {
            let at = (WIN_Y as usize + y) * pitch() as usize + WIN_X as usize;
            out.extend_from_slice(&bb[at..at + ow]);
        }
        out
    }
}

/// combat.md "Drawing the effect records", steps 1..4: frame c − 1 of an entry of `kind` at back buffer point
/// (x, y) (pitch 384).
pub fn draw_effect(bb: &mut [u8], sh: &FxSheets, table0: &[u8; 256], c: i32, kind: u8, x: i32, y: i32) {
    let (mut w, mut h, mw, mh) = match kind {
        3 => (76, 60, 76, 60),
        2 => (76, 60, 38, 30),
        _ => (42, 34, 42, 34),
    };
    let (mut x, mut y, mut sx, mut sy) = (x, y, 0i64, 0i64);
    if x < 0 {
        sx = -x as i64;
        w += x;
        x = 0;
    }
    if y < 0 {
        sy = -y as i64;
        h += y;
        y = 0;
    }
    if w <= 0 || h <= 0 || x >= pitch() - mw || y > fx_bottom() - mh {
        return;
    }
    // A source offset outside the picture reads 0 (SPEC GAP: the original reads the memory after it).
    let px = |sheet: &[u8], o: i64| -> u8 { if o >= 0 { sheet.get(o as usize).copied().unwrap_or(0) } else { 0 } };
    let mut put = |r: i32, col: i32, v: u8| {
        let o = (y + r) as usize * pitch() as usize + (x + col) as usize;
        if let Some(d) = bb.get_mut(o) {
            *d = v;
        }
    };
    let base = (c as i64 - 1) * if kind == 2 || kind == 3 { 76 } else { 42 } + sx;
    match kind {
        3 => {
            for r in 0..h {
                for col in 0..w {
                    let v = px(&sh.explode, (sy + r as i64) * EXPLODE_W as i64 + base + col as i64);
                    if v != 0x7B {
                        put(r, col, v);
                    }
                }
            }
        }
        2 => {
            for r in 0..30 {
                for col in 0..38 {
                    let v = px(&sh.explode, 2 * r as i64 * EXPLODE_W as i64 + base + 2 * col as i64);
                    if v != 0x7B {
                        put(r, col, table0[v as usize]);
                    }
                }
            }
        }
        _ => {
            for r in 0..34 {
                for col in 0..42 {
                    let v = px(&sh.smoke, r as i64 * SMOKE_W as i64 + base + col as i64);
                    if v != 0xD3 {
                        put(r, col, v);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ledger rows ja1front:18326/18330: a pixel outside the buffer is dropped; the last byte is written.
    #[test]
    fn buf_put_drops_outside() {
        let mut b = Buf(vec![0; 4]);
        b.put(-1, 1);
        b.put(4, 1);
        b.put(3, 2);
        assert_eq!(b.0, vec![0, 0, 0, 2]);
    }

    /// Ledger row c2aea50:ja1front:19198: the widest window = (384 - 32) / 16 = 22 tile columns.
    #[test]
    fn max_cols_is_22() {
        assert_eq!(MAX_COLS, 22);
    }

    fn sheets() -> FxSheets {
        // pixel value = column % 251 (+1), with key values in one column of each sheet
        let mut explode: Vec<u8> = (0..EXPLODE_W * EXPLODE_H).map(|i| ((i % EXPLODE_W) % 251) as u8 + 1).collect();
        explode[3] = 0x7B;
        let mut smoke: Vec<u8> = (0..SMOKE_W * SMOKE_H).map(|i| ((i % SMOKE_W) % 200) as u8 + 1).collect();
        smoke[SMOKE_W + 1] = 0xD3;
        FxSheets { explode, smoke }
    }

    #[test]
    fn effect_pictures() {
        let sh = sheets();
        let mut t0 = [0u8; 256];
        for (i, v) in t0.iter_mut().enumerate() {
            *v = (i as u8).wrapping_add(100);
        }
        let p = PITCH as usize;
        // Kind 3, frame 0 at (40, 30): 76 x 60 copied, the key pixel (column 3) not written.
        let mut bb = vec![0u8; p * 300];
        draw_effect(&mut bb, &sh, &t0, 1, 3, 40, 30);
        assert_eq!((bb[30 * p + 40], bb[30 * p + 43], bb[89 * p + 115], bb[90 * p + 40]), (1, 0, 76, 0));
        // Kind 3, frame 1 at x = -10: source column 76 + 10, drawn from x = 0, 66 wide.
        let mut bb = vec![0u8; p * 300];
        draw_effect(&mut bb, &sh, &t0, 2, 3, -10, 30);
        assert_eq!((bb[30 * p], bb[30 * p + 65], bb[30 * p + 66]), (87, 152, 0));
        // Kind 2: half size 38 x 30, every second pixel, remapped with table 0.
        let mut bb = vec![0u8; p * 300];
        draw_effect(&mut bb, &sh, &t0, 1, 2, 40, 30);
        assert_eq!((bb[30 * p + 40], bb[30 * p + 41], bb[59 * p + 77], bb[60 * p + 40]), (101, 103, 175, 0));
        // Other kinds: smoke 42 x 34, the key 0xD3 skipped.
        let mut bb = vec![0u8; p * 300];
        draw_effect(&mut bb, &sh, &t0, 2, 4, 40, 30);
        assert_eq!((bb[30 * p + 40], bb[31 * p + 40], bb[33 * p + 81], bb[30 * p + 82]), (43, 43, 84, 0));
        let mut bb = vec![0u8; p * 300];
        draw_effect(&mut bb, &sh, &t0, 1, 4, 40, 30);
        assert_eq!(bb[31 * p + 41], 0);
        // Out of the view: x >= 384 - 76, y > 252 - 60 draw nothing.
        let mut bb = vec![0u8; p * 300];
        draw_effect(&mut bb, &sh, &t0, 1, 3, 308, 30);
        draw_effect(&mut bb, &sh, &t0, 1, 3, 40, 193);
        draw_effect(&mut bb, &sh, &t0, 1, 3, -76, 30);
        assert!(bb.iter().all(|&v| v == 0));
    }

    /// Ledger rows 0b4d529:ja1front:20006/20007 (DrawGroundPass 0x16BAF..0x16BF4, tactical_map.md "Animated tiles"):
    fn test_scene<R>(f: impl FnOnce(&Common, &ExeTables, &Tileset) -> R) -> Option<R> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe) = (root.join("rom/JA1.gog"), root.join("build/game113b/JA.EXE"));
        if !iso.exists() || !exe.exists() {
            return None;
        }
        let (iso, exe) = (iso.to_str().unwrap(), exe.to_str().unwrap());
        let c = crate::common(iso).unwrap();
        let e = crate::exe_tables(exe).unwrap();
        let t = crate::tileset_data(iso, c.tileset(38)).unwrap();
        Some(f(&c, &e, &t))
    }

    /// Pass 3: a tall object (t1 class >= 7) on the column -1 or the row -1 around the window is not drawn; the
    /// same object on window tile (0, 3) is.
    #[test]
    fn tall_objects_only_on_window_tiles() {
        test_scene(|c, e, t| {
            let mut m = vec![0u8; 3136 * 8];
            let draw = |m: &[u8]| {
                Scene { common: c, exe: e, ts: t, sector: 38, c0: 5, r0: 5, cols: 14, rows: 12, tilemap: Some(m),
                        soldiers: None, cursor: None, lines: Vec::new(), portraits: None, fx: None, shadows: false,
                        roofs: false, dark: None, ground: None }.back_buffer()
            };
            let blank = draw(&m);
            let k = |cc: i32, rr: i32| (((5 + rr) * 56 + 5 + cc) * 8 + 1) as usize;
            let mut checked = 0;
            for t1 in 1..=255u8 {
                if c.t1class[t1 as usize] < 7 {
                    continue;
                }
                m[k(0, 3)] = t1;
                let on = draw(&m);
                m[k(0, 3)] = 0;
                if on == blank {
                    continue;
                }
                for (cc, rr) in [(-1, 3), (3, -1)] {
                    m[k(cc, rr)] = t1;
                    assert!(draw(&m) == blank, "t1 {t1} at ({cc}, {rr})");
                    m[k(cc, rr)] = 0;
                }
                checked += 1;
                if checked == 3 {
                    break;
                }
            }
            assert_eq!(checked, 3);
        });
    }

    /// Pass 3: an object t1 > 0x82 stands at (-2, -1) from the tile corner, 0x82 and lower ones at the corner
    /// (tactical_map.md:114); each class >= 7 object of the tileset, both sides of the limit.
    #[test]
    fn objects_above_0x82_stand_two_left_one_up() {
        test_scene(|c, e, t| {
            let (cc, rr) = (4i32, 6i32);
            let k = ((5 + rr) * 56 + 5 + cc) as usize;
            let draw = |t1: u8| {
                let mut m = vec![0u8; 3136 * 8];
                m[k * 8 + 1] = t1;
                Scene { common: c, exe: e, ts: t, sector: 38, c0: 5, r0: 5, cols: 14, rows: 12, tilemap: Some(&m),
                        soldiers: None, cursor: None, lines: Vec::new(), portraits: None, fx: None, shadows: false,
                        roofs: true, dark: None, ground: None }.back_buffer()
            };
            let blank = draw(0);
            let (x, y) = Scene::corner(cc, rr);
            let mut seen = Vec::new();
            for t1 in (1..=255u8).filter(|&o| c.t1class[o as usize] >= 7 && !t.sprites[157 + o as usize].is_empty()) {
                let mut want = Buf(blank.clone());
                let (dx, dy) = if t1 >= 0x83 { (-2, -1) } else { (0, 0) };
                want.sprite(&t.sprites[157 + t1 as usize], x + dx, y + dy);
                assert!(draw(t1) == want.0, "t1 {t1:#x}");
                seen.push(t1);
            }
            assert!(seen.contains(&0x82) && seen.contains(&0x83), "both sides of the limit: {seen:x?}");
        });
    }

    /// Insert #16151: a record's picture is drawn at the tile corner in place of the class 9 object, in the 1.13b
    /// view, the wide view and the overview; not when the tile holds another object (after a blast), not in another
    /// sector, and not for a class other than 9.
    #[test]
    fn a_picture_record_draws_only_on_its_base_object() {
        test_scene(|c, _, t| {
            let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
            let mut e = ExeTables::load(root.join("build/game113b/JA.EXE").to_str().unwrap()).unwrap();
            let (cc, rr) = (4i32, 6i32);
            let k = ((5 + rr) * 56 + 5 + cc) as usize;
            let other = (1..=255u8).find(|&o| o != 0x93 && c.t1class[o as usize] == 9 && !t.sprites[157 + o as usize].is_empty()).unwrap();
            let tall = (1..=255u8).find(|&o| c.t1class[o as usize] == 7 && !t.sprites[157 + o as usize].is_empty()).unwrap();
            assert_eq!(c.t1class[0x93], 9);
            // tile picture: (-3, -2) and (0, 0) from the corner; mini: (1, 1)
            let pic = (vec![0x29, 0xDF, 0x29, 0xDF, 0xC6, 0x47, 0xFD, 251, 0x01, 0xDF, 0x01, 0xDF, 0xC6, 0x07, 252, 0xC3],
                       vec![0x01, 0xDF, 0xC6, 0x47, 1, 253, 0xC3]);
            let file = |sector: u8, t1: u8| crate::newpics::NewPics::from_bytes(
                &crate::newpics::tests::file(&[pic.clone()], &[(sector, k as u16, t1, 0)])).unwrap();
            let map = |t1: u8| {
                let mut m = vec![0u8; 3136 * 8];
                m[k * 8 + 1] = t1;
                m
            };
            let draw = |e: &ExeTables, t1: u8| {
                Scene { common: c, exe: e, ts: t, sector: 38, c0: 5, r0: 5, cols: 14, rows: 12, tilemap: Some(&map(t1)),
                        soldiers: None, cursor: None, lines: Vec::new(), portraits: None, fx: None, shadows: true,
                        roofs: true, dark: None, ground: None }.window()
            };
            let sheets = FxSheets { explode: Vec::new(), smoke: Vec::new() };
            let mini = |e: &ExeTables, t1: u8| {
                let mut bb = vec![0u8; (PITCH * HEIGHT) as usize];
                let none = vec![0u8; 48 * 512];
                crate::overview::draw(&mut bb, t, e, c, &[], &sheets, &crate::overview::OverviewIn { sector: 38, tiles: &map(t1),
                    items: &none, soldiers: &none, fx: &none, sees_slot: 0, filter: false, roofs: true, show_all: false });
                bb
            };
            let plain: Vec<_> = [0, 0x93, other, tall].iter().map(|&o| (draw(&e, o), mini(&e, o))).collect();
            e.pics = file(38, 0x93);
            // the picture over the empty tile; nothing of the base object is left
            let (mut want, mut want_mini) = plain[0].clone();
            let at = (14 * rr * 224 + 16 * cc) as usize;
            (want[at], want[at - 2 * 224 - 3]) = (252, 251);
            want_mini[((28 + 3 * (5 + rr) + 1) * PITCH + 32 + 4 * (5 + cc) + 1) as usize] = 253;
            // the ground under the base object: the ground-visible bytes are those of the object, as today
            assert!(draw(&e, 0x93) == want, "the view");
            assert!(with_wide(40, 30, || draw(&e, 0x93)) == want, "the wide view");
            assert!(mini(&e, 0x93) == want_mini, "the overview");
            assert_ne!(plain[1].0, want);
            for (i, o) in [(0, 0), (2, other), (3, tall)] {
                assert!(draw(&e, o) == plain[i].0 && mini(&e, o) == plain[i].1, "another object {o} on the tile");
            }
            for (pics, o, i) in [(file(37, 0x93), 0x93, 1), (file(38, tall), tall, 3)] {
                e.pics = pics;
                assert!(draw(&e, o) == plain[i].0 && mini(&e, o) == plain[i].1, "no picture for {o}");
            }
        });
    }

    /// Insert #16591 part 1: a crack record draws its picture in place of the inner wall 0x57 (class 8, drawn in pass
    /// 3); a loop record on 0x57, a crack on another tile object and another sector leave the view as in 1.13b.
    #[test]
    fn a_crack_record_replaces_the_inner_wall() {
        test_scene(|c, _, t| {
            use crate::newpics::tests::{block, Raw};
            let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
            let mut e = ExeTables::load(root.join("build/game113b/JA.EXE").to_str().unwrap()).unwrap();
            let (cc, rr) = (4i32, 6i32);
            let k = ((5 + rr) * 56 + 5 + cc) as usize;
            assert_eq!((c.t1class[0x57], c.t1class[0x56]), (8, 8));
            let draw = |e: &ExeTables, t1: u8| {
                let mut m = vec![0u8; 3136 * 8];
                m[k * 8 + 1] = t1;
                Scene { common: c, exe: e, ts: t, sector: 38, c0: 5, r0: 5, cols: 14, rows: 12, tilemap: Some(&m),
                        soldiers: None, cursor: None, lines: Vec::new(), portraits: None, fx: None, shadows: true,
                        roofs: true, dark: None, ground: None }.window()
            };
            let plain = [draw(&e, 0x57), draw(&e, 0x56)];
            let pics = |kind: u8, sector: u8| Raw {
                sprites: vec![block(0, 0, 16, 14, 201), block(0, 0, 1, 1, 202)],
                props: vec![([kind, 0, 0], vec![(1, vec![(0, 0, 0, 0, 0)])], vec![1])],
                recs: vec![(sector, k as u16, 0x57, 0, 0, 0)],
            }.load().unwrap();
            e.pics = pics(5, 38);
            let mut want = plain[0].clone();
            for y in 0..14 {
                for x in 0..16 {
                    want[((14 * rr + y) * 224 + 16 * cc + x) as usize] = 201;
                }
            }
            assert!(want != plain[0] && draw(&e, 0x57) == want, "the crack in place of the wall");
            assert!(draw(&e, 0x56) == plain[1], "another wall keeps its picture");
            for (what, pics) in [("a loop on 0x57", pics(0, 38)), ("another sector", pics(5, 37))] {
                e.pics = pics;
                assert!(draw(&e, 0x57) == plain[0], "{what}");
            }
        });
    }

    /// Insert #16591 part 3: the money (item 0x6F) on the tile behind a crack record is drawn 4 px higher; other items
    /// there, the money elsewhere and a crack of another sector leave the view as in 1.13b.
    #[test]
    fn the_money_behind_a_crack_is_drawn_4_px_higher() {
        test_scene(|c, _, t| {
            use crate::newpics::tests::{block, Raw};
            let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
            let mut e = ExeTables::load(root.join("build/game113b/JA.EXE").to_str().unwrap()).unwrap();
            let (cc, rr) = (4i32, 6i32);
            let k = ((5 + rr) * 56 + 5 + cc) as usize;
            let draw = |e: &ExeTables, item: Option<u8>| {
                let mut m = vec![0u8; 3136 * 8];
                m.chunks_mut(8).for_each(|b| b[6] = 0xFF);
                let mut g = vec![0u8; 200 * 12];
                if let Some(i) = item {
                    m[(k - 56) * 8 + 6] = 0;
                    (g[0], g[1], g[2], g[6]) = (i, 1, 50, 1);
                }
                Scene { common: c, exe: e, ts: t, sector: 38, c0: 5, r0: 5, cols: 14, rows: 12, tilemap: Some(&m),
                        soldiers: None, cursor: None, lines: Vec::new(), portraits: None, fx: None, shadows: true,
                        roofs: true, dark: None, ground: Some(&g) }.window()
            };
            let top = |a: &[u8], b: &[u8]| a.iter().zip(b).position(|(x, y)| x != y).map(|i| i / 224);
            let pics = |sector: u8| Raw {
                sprites: vec![block(0, 0, 16, 14, 201), block(0, 0, 1, 1, 202)],
                props: vec![([5, 0, 0], vec![(1, vec![(0, 0, 0, 0, 0)])], vec![1])],
                recs: vec![(sector, k as u16, 0x57, 0, 0, 0)],
            }.load().unwrap();
            let money = ja1logic::ai::cracks::MONEY;
            let (empty, plain) = (draw(&e, None), draw(&e, Some(money)));
            let y = top(&plain, &empty).expect("the money shows");
            e.pics = pics(38);
            assert_eq!(top(&draw(&e, Some(money)), &empty), Some(y - 4), "the money 4 px higher");
            assert_eq!(draw(&e, Some(money)).iter().filter(|&&p| p != 0).count(), plain.iter().filter(|&&p| p != 0).count(), "the whole picture moves");
            let other = draw(&e, Some(0x11));
            e.pics = pics(37);
            assert!(draw(&e, Some(money)) == plain, "a crack of another sector");
            assert!(draw(&e, Some(0x11)) == other, "another item stays");
            e.pics = Default::default();
            assert!(draw(&e, Some(0x11)) == other, "another item behind the crack stays in place");
        });
    }

    /// Map tile (9, 11) = the post of a gate with two lane tiles to the east; each slice is a block of 16 x 18 pixels
    /// from 6 rows above its sort tile, colour 201 (post), 202, 203 (lanes); open = colour 204 from 30 rows above.
    const POST: (i32, i32) = (9, 11);
    fn gate() -> crate::newpics::tests::Raw {
        use crate::newpics::tests::{block, Raw};
        let closed = (0..3).map(|i| (i, 16 * i as i16, 0, i as i8, 0)).collect();
        Raw {
            sprites: vec![block(0, -6, 16, 18, 201), block(0, -6, 16, 18, 202), block(0, -6, 16, 18, 203),
                          block(0, -30, 16, 42, 204), block(1, 1, 1, 1, 205), block(1, 1, 1, 1, 206)],
            props: vec![([1, 1, 2], vec![(80, closed), (80, vec![(3, 0, 0, 0, 0)])], vec![4, 4, 4, 5])],
            recs: vec![(38, (POST.1 * 56 + POST.0) as u16, 0x93, 0x9F, 0, 0)],
        }
    }
    /// A map with the objects `t1` on the post and the lane tiles.
    fn gate_map(t1: [u8; 3]) -> Vec<u8> {
        let mut m = vec![0u8; 3136 * 8];
        for (i, t) in t1.into_iter().enumerate() {
            m[(POST.1 * 56 + POST.0) as usize * 8 + 8 * i + 1] = t;
        }
        m
    }
    fn gate_tables(raw: &crate::newpics::tests::Raw) -> ExeTables {
        let exe = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../build/game113b/JA.EXE");
        let mut e = ExeTables::load(exe.to_str().unwrap()).unwrap();
        e.pics = raw.load().unwrap();
        e
    }

    /// A slice covers a soldier on its sort tile and north of it; a soldier south of it, or on the next tile east,
    /// covers the slice.
    #[test]
    fn slices_sort_with_the_soldiers() {
        test_scene(|c, _, t| {
            let e = gate_tables(&gate());
            let n = crate::soldier::SH_COUNT;
            let mut b = (n as u32).to_le_bytes().to_vec();
            (0..n).for_each(|i| b.extend(((i * 400) as u32).to_le_bytes()));
            b.extend(vec![0x05u8; n * 400]);
            let bank = crate::soldier::SoldierBank::from_bytes(b).unwrap();
            let remap = vec![[99u8; 256]; 34]; // a soldier = 20 x 20 pixels of colour 99
            // (soldier's tile from the post, objects, pixel from the post's tile corner, colour there)
            let closed = [0x93; 3];
            for (what, (dc, dr), t1, (x, y), want) in [
                ("north of a lane tile", (1, -1), closed, (20, -3), 202),
                ("north, above the arm", (1, -1), closed, (20, -7), 99),
                ("south of a lane tile", (1, 1), closed, (20, 10), 99),
                ("on a lane tile", (1, 0), closed, (20, 5), 202),
                ("on a lane tile, below the arm", (1, 0), closed, (20, 13), 99),
                ("on the last lane tile, over the slice to the west", (2, 0), closed, (31, 5), 99),
                ("on the last lane tile", (2, 0), closed, (32, 5), 203),
                ("on the first lane tile, under the slice to the east", (1, 0), closed, (32, 5), 203),
                ("on the post", (0, 0), closed, (8, 5), 201),
                ("north of the open post", (0, -1), [0x9F, 0, 0], (8, -10), 204),
                ("two rows north of the open post", (0, -2), [0x9F, 0, 0], (8, -25), 204),
                ("south of the open post", (0, 1), [0x9F, 0, 0], (8, 10), 99),
                ("on a free lane tile", (1, 0), [0x9F, 0, 0], (20, 5), 99),
            ] {
                let (sc, sr) = (POST.0 + dc, POST.1 + dr);
                let mut m = gate_map(t1);
                (0..3136).for_each(|k| m[k * 8 + 5] = 0x40);
                m[(sr * 56 + sc) as usize * 8 + 5] = 0;
                let mut rec = vec![0u8; REC];
                (rec[0x1A1], rec[0x9C]) = (1, 50);
                rec[0x116..0x118].copy_from_slice(&((16 * sc + 8) as u16).to_le_bytes());
                rec[0x118..0x11A].copy_from_slice(&((14 * sr + 7) as u16).to_le_bytes());
                let env = SoldierEnv { bank: &bank, remap: &remap, seen: &[], show_all: true, viewer: 0xFF, selected: 0xFF, shade: 2, looks: None };
                let sd = SceneSoldiers { env, records: RefCell::new(&mut rec), script_words: &[0], texts: None };
                let w = Scene { common: c, exe: &e, ts: t, sector: 38, c0: 5, r0: 5, cols: 14, rows: 12, tilemap: Some(&m),
                                soldiers: Some(sd), cursor: None, lines: Vec::new(), portraits: None, fx: None,
                                shadows: true, roofs: true, dark: None, ground: None }.window();
                assert_eq!(w[((14 * (POST.1 - 5) + y) * 224 + 16 * (POST.0 - 5) + x) as usize], want, "soldier {what}");
            }
        });
    }

    /// Every place of the 14 x 12 window around the gate shows the same pixels as a window that holds all of it: the
    /// anchor outside, a part of a slice inside, and no pixel on the other side of the buffer.
    #[test]
    fn slices_reach_into_the_window_from_each_side() {
        test_scene(|c, _, t| {
            // The longest reach: the last column and row of each slice lie 64 pixels from the sort tile.
            let mut far = gate();
            far.props[0].1[0].1 = vec![(0, 49, 53, 0, 0), (1, 16 - 64, -58, 1, 0), (2, 32, 0, 2, 0)];
            let whole = |e: &ExeTables, m: &[u8], (c0, r0, cols, rows)| {
                Scene { common: c, exe: e, ts: t, sector: 38, c0, r0, cols, rows, tilemap: Some(m), soldiers: None,
                        cursor: None, lines: Vec::new(), portraits: None, fx: None, shadows: true, roofs: true,
                        dark: None, ground: None }.window()
            };
            // The gate in the middle of the map, so the window can stand on each side of it.
            for (raw, t1) in [(gate(), [0x93; 3]), (gate(), [0x9F, 0, 0]), (far, [0x93; 3])] {
                let mut m = vec![0u8; 3136 * 8];
                let g = gate_map(t1);
                m[(13 * 56 + 13) * 8..].copy_from_slice(&g[..(3136 - 13 * 56 - 13) * 8]);
                let mut raw = raw.clone();
                raw.recs[0].1 += 13 * 56 + 13;
                let e = gate_tables(&raw);
                let all = with_wide(56, 56, || whole(&e, &m, (0, 0, 56, 56)));
                let mut seen = 0;
                for c0 in 0..=42 {
                    for r0 in 0..=44 {
                        let w = whole(&e, &m, (c0, r0, 14, 12));
                        for y in 0..14 * 12 {
                            let at = ((14 * r0 as usize + y) * 16 * 56) + 16 * c0 as usize;
                            assert!(w[224 * y..224 * (y + 1)] == all[at..at + 224], "window at ({c0}, {r0}), line {y}");
                        }
                        seen += w.iter().any(|v| (201..=204).contains(v)) as usize;
                    }
                }
                assert!(seen > 14 * 12 && seen < 43 * 45, "{seen} windows show the gate");
            }
        });
    }

    /// Insert #16222 part 2: the X of walk mode is drawn as the hand on a gate, and the state keeps the X.
    #[test]
    fn the_hand_shows_on_a_gate_in_walk_mode() {
        test_scene(|c, _, t| {
            let e = gate_tables(&gate());
            ja1logic::ai::gates::set_gates(e.pics.gates());
            let font = Font { sheet: Vec::new(), pitch: 1, height: 1, widths: &[1; 131] }; // no text in this pass
            let post = POST.1 * 56 + POST.0;
            let draw = |t1: [u8; 3], sector: usize, mode: u8, value: u8, tile: i32| {
                let mut m = gate_map(t1);
                (0..3136).for_each(|k| m[k * 8 + 5] = 0x40);
                let mut st = CursorState { over_map: 1, under_soldier: 1, mode, value, tile, ..Default::default() };
                let w = Scene { common: c, exe: &e, ts: t, sector, c0: 0, r0: 0, cols: 14, rows: 12, tilemap: Some(&m),
                    soldiers: None, cursor: Some(SceneCursor { st: RefCell::new(&mut st), font0: &font }), lines: Vec::new(),
                    portraits: None, shadows: true, roofs: true, dark: None, fx: None, ground: None }.window();
                assert_eq!((st.value, st.mode), (value, mode));
                w
            };
            let (shut, open) = ([0x93; 3], [0x9F, 0, 0]);
            let same = |t1, sector, mode, tile| draw(t1, sector, mode, 0xB5, tile) == draw(t1, sector, mode, 0x94, tile);
            assert_ne!(draw(shut, 38, 2, 0xB5, post), draw(shut, 38, 2, 0x94, post), "the X and the hand differ");
            assert_eq!([0, 1, 2, 3].map(|i| same(shut, 38, 1, post + i)), [true, true, true, false]);
            assert_eq!([0, 1, 2].map(|i| same(open, 38, 1, post + i)), [true, false, false]);
            assert_eq!([same(shut, 37, 1, post), same(shut, 38, 0, post), same(shut, 38, 2, post)], [false; 3]);
        });
    }

    /// The scene draws the frame of the clock that it gets.
    #[test]
    fn the_scene_draws_a_swing() {
        test_scene(|c, _, t| {
            let mut raw = gate();
            raw.props[0].1.insert(1, (80, vec![(1, 0, 0, 0, 0)]));
            let e = gate_tables(&raw);
            let sheets = FxSheets { explode: Vec::new(), smoke: Vec::new() };
            let mut clock = crate::newpics::PropClock::default();
            let mut post = |ms: u32, t1: [u8; 3]| {
                let m = gate_map(t1);
                clock.ms += ms;
                clock.see(&e.pics, 38, |k| m[k * 8 + 1]);
                let w = Scene { common: c, exe: &e, ts: t, sector: 38, c0: 0, r0: 0, cols: 14, rows: 12, tilemap: Some(&m),
                    soldiers: None, cursor: None, lines: Vec::new(), portraits: None, shadows: true, roofs: true, dark: None,
                    fx: Some(SceneFx { sheets: &sheets, entries: &[], tile_frames: [None; 10], props: &clock }),
                    ground: None }.window();
                w[((14 * POST.1 + 5) * 224 + 16 * POST.0 + 5) as usize]
            };
            let (shut, open) = ([0x93; 3], [0x9F, 0, 0]);
            assert_eq!([post(0, shut), post(0, open), post(79, open), post(1, open)], [201, 202, 202, 204]);
        });
    }

    #[test]
    fn the_overview_shows_the_minis_of_a_gate() {
        test_scene(|c, _, t| {
            let e = gate_tables(&gate());
            let sheets = FxSheets { explode: Vec::new(), smoke: Vec::new() };
            let none = vec![0u8; 48 * 512];
            let mini = |t1: [u8; 3]| {
                let mut bb = vec![0u8; (PITCH * HEIGHT) as usize];
                crate::overview::draw(&mut bb, t, &e, c, &[], &sheets, &crate::overview::OverviewIn { sector: 38,
                    tiles: &gate_map(t1), items: &none, soldiers: &none, fx: &none, sees_slot: 0, filter: false, roofs: true,
                    show_all: false });
                [0, 1, 2].map(|i| bb[((28 + 3 * POST.1 + 1) * PITCH + 32 + 4 * (POST.0 + i) + 1) as usize])
            };
            let ground = mini([0; 3]);
            assert_eq!(mini([0x93; 3]), [205; 3]);
            assert_eq!(mini([0x9F, 0, 0]), [206, ground[1], ground[2]]);
        });
    }

    #[test]
    fn slices_under_a_roof_and_with_an_item() {
        test_scene(|c, _, t| {
            let e = gate_tables(&gate());
            let item = (1..e.item_sprite.len()).find(|&i| t.items.get(e.item_sprite[i] as usize).is_some_and(|p| !p.is_empty())).unwrap();
            let px = t.items[e.item_sprite[item] as usize][0];
            let mut gi = vec![0u8; 12 * 200];
            (gi[12], gi[18]) = (item as u8, 1);
            let draw = |m: &[u8], roofs: bool| {
                let w = Scene { common: c, exe: &e, ts: t, sector: 38, c0: 5, r0: 5, cols: 14, rows: 12, tilemap: Some(m),
                        soldiers: None, cursor: None, lines: Vec::new(), portraits: None, fx: None, shadows: true, roofs,
                        dark: None, ground: Some(&gi) }.window();
                move |x: i32, y: i32| w[((14 * (POST.1 - 5) + y) * 224 + 16 * (POST.0 - 5) + x) as usize]
            };
            let post = (POST.1 * 56 + POST.0) as usize * 8;
            // a roof on the first lane tile hides that slice only
            let roof = (0x51..=255u8).find(|&v| v != 0x73 && e.gv_t3[v as usize] == 0).unwrap();
            let mut m = gate_map([0x93; 3]);
            m[post + 8 + 3] = roof;
            let (on, off) = (draw(&m, true), draw(&m, false));
            assert_eq!((on(8, 0), on(40, 0), off(24, 0)), (201, 203, 202));
            assert_ne!(on(24, -3), 202);
            // an item lies on the object of the anchor, and under the arm on a lane tile
            for (tile, want) in [(0, px.val), (1, 202)] {
                let mut m = gate_map([0x93; 3]);
                (0..3136).for_each(|k| m[k * 8 + 6] = 200);
                m[post + 8 * tile + 6] = 1;
                let (x, y) = (16 * tile as i32 - 2 - 3 + px.col, -1 - 3 + px.row);
                let x_in = (16 * tile as i32..16 * tile as i32 + 16).contains(&x);
                assert!(x_in && (-6..12).contains(&y), "the item's first pixel ({x}, {y}) lies on the slice");
                assert_eq!(draw(&m, true)(x, y), want, "item on tile {tile}");
            }
        });
    }

    /// Insert #16345 part 5: on the map each row of `guns::GUNS` (plain, set to burst, Modified) draws its own sprite. A
    /// retail gun, a gun without a sprite and every gun with the switches off draw the retail sprite. Option `gun_art`
    /// (Insert #16420 part 4) changes items 8, 9 and 12 and the Modified Ithaca, and nothing else.
    #[test]
    fn our_guns_on_the_ground() {
        use ja1logic::guns::{mark_of, ATTACHMENTS, BURST, GUNS, GUN_ROLES, MORE_GUNS, UZI_TYPE};
        let _lock = crate::sound::TEST_FIX_MASK.lock().unwrap_or_else(|e| e.into_inner());
        let mask = ja1logic::fanfix::extra_mask();
        test_scene(|c, e, t| {
            let first = UZI_TYPE as usize;
            let mut items = t.items.clone();
            items.truncate(first);
            let uzi = vec![Px { row: 1, col: 1, val: 1 }];
            items.extend(crate::gunart::ground_sprites(Some(uzi)));
            let full = Tileset { items, sprites: t.sprites.clone(), bank: t.bank.clone(), offsets: t.offsets.clone(), palette: t.palette,
                                 table0: t.table0, table28: t.table28, decode_errors: 0 };
            let m = { let mut m = vec![0u8; 3136 * 8]; m[(5 * 56 + 5) * 8 + 6] = 1; m };
            let drawn_with = |t: &Tileset, item: u8, b8: u8, art: bool| {
                let mut gi = vec![0u8; 2400];
                (gi[12], gi[18], gi[20]) = (item, 1, b8);
                Scene { common: c, exe: e, ts: t, sector: 38, c0: 5, r0: 5, cols: 14, rows: 12, tilemap: Some(&m), soldiers: None,
                        cursor: None, lines: Vec::new(), portraits: None, fx: None, shadows: true, roofs: false, dark: None,
                        ground: Some(&gi) }.ground_item_with(0, 0, || art).map(|p| p.to_vec())
            };
            let drawn = |t: &Tileset, item: u8, b8: u8| drawn_with(t, item, b8, false);
            let retail = |item: u8| Some(t.items[e.item_sprite[item as usize] as usize].clone());
            let all = [GUN_ROLES, BURST, MORE_GUNS, ATTACHMENTS].iter().fold(0, |m, id| m | 1 << (id - 1));
            let mut bare = Tileset { items: t.items.clone(), sprites: Vec::new(), bank: Vec::new(), offsets: Vec::new(), palette: t.palette,
                                     table0: t.table0, table28: t.table28, decode_errors: 0 };
            bare.items.truncate(first);
            // no UZI.SPR: the Uzi's place is empty, its Beretta shows, and the next gun keeps its own sprite
            ja1logic::fanfix::extra_set(mask | all);
            let mut no_uzi = full;
            std::mem::swap(&mut no_uzi.items, &mut bare.items);
            no_uzi.items.extend(crate::gunart::ground_sprites(None));
            assert_eq!(drawn(&no_uzi, GUNS[0].base, mark_of(GUNS[0].id, false)), retail(GUNS[0].base), "no UZI.SPR");
            assert_eq!(drawn(&no_uzi, GUNS[1].base, mark_of(GUNS[1].id, false)), Some(bare.items[first + 1].clone()), "no UZI.SPR: the FN FAL");
            std::mem::swap(&mut no_uzi.items, &mut bare.items);
            let full = no_uzi;
            bare.items.truncate(first);
            for on in [true, false] {
                ja1logic::fanfix::extra_set(if on { mask | all } else { mask & !all });
                for (k, g) in GUNS.iter().enumerate() {
                    for mark in [mark_of(g.id, false), mark_of(g.id, false) + 1, mark_of(g.id, true)] {
                        if mark == mark_of(g.id, false) + 1 && g.burst.is_none() {
                            continue;   // no such mark
                        }
                        let want = if on { Some(full.items[first + k].clone()) } else { retail(g.base) };
                        assert_eq!(drawn(&full, g.base, mark), want, "{} mark {mark} on {on}", g.name);
                        assert_eq!(drawn(&bare, g.base, mark), retail(g.base), "{}: no sprite, on {on}", g.name);
                    }
                }
                for item in 1..=14 {
                    assert_eq!(drawn(&full, item, 0), retail(item), "retail gun {item} on {on}");
                }
                let shotgun = mark_of(ja1logic::guns::MODS[11].id, true);
                assert_eq!(drawn(&full, ja1logic::guns::SHOTGUN, shotgun), retail(ja1logic::guns::SHOTGUN), "Modified Ithaca on {on}");
                let (ithaca, mossberg) = (Some(full.items[first + GUNS.len()].clone()), Some(full.items[first + GUNS.len() + 1].clone()));
                for item in 1..=14 {
                    let want = match item { 8 => ithaca.clone(), 9 | 12 => mossberg.clone(), _ => retail(item) };
                    assert_eq!(drawn_with(&full, item, 0, true), want, "gun_art: gun {item} on {on}");
                }
                assert_eq!(drawn_with(&full, ja1logic::guns::SHOTGUN, shotgun, true), ithaca, "gun_art: Modified Ithaca on {on}");
                assert_eq!(drawn_with(&bare, 9, 0, true), retail(9), "gun_art without the sprites");
                for (k, g) in GUNS.iter().enumerate().filter(|_| on) {
                    assert_eq!(drawn_with(&full, g.base, mark_of(g.id, false), true), Some(full.items[first + k].clone()), "gun_art: {}", g.name);
                }
            }
        });
        ja1logic::fanfix::extra_set(mask);
    }

    /// Quirk of the shadow pass: a shadow 3 rows above the buffer top still draws 14 rows (buffer rows 0..13), reading
    /// bitmap rows 3..16, past its own 14 rows.
    #[test]
    fn a_shadow_above_the_top_draws_14_rows() {
        test_scene(|c, e, t| {
            let m = vec![0u8; 3136 * 8];
            let sc = Scene { common: c, exe: e, ts: t, sector: 38, c0: 5, r0: 5, cols: 14, rows: 12, tilemap: Some(&m),
                             soldiers: None, cursor: None, lines: Vec::new(), portraits: None, fx: None, shadows: true,
                             roofs: false, dark: None, ground: None };
            for (id, &(bmp, dx, dy)) in e.shadow.iter().enumerate() {
                let Some(&src) = t.offsets.get(RAW_FIRST + bmp as usize) else { continue };
                let row16: Vec<u8> = (0..16).map(|j| t.bank.get(src + 16 * 16 + j).copied().unwrap_or(0)).collect();
                if row16.iter().all(|&v| v == 0) {
                    continue;
                }
                let mut buf = Buf(vec![0x40u8; (PITCH * HEIGHT) as usize]);
                sc.shadow(&mut buf, id, 100 - dx as i32, -3 - dy as i32);
                for (j, &v) in row16.iter().enumerate() {
                    let want = if v == 0 { 0x40 } else if v == 0x17 { t.table28[0x40] } else { t.table0[v as usize] };
                    assert_eq!(buf.0[(13 * PITCH + 100) as usize + j], want, "shadow {id} pixel {j}");
                }
                return;
            }
            panic!("no shadow bitmap with data in row 16");
        });
    }

    /// a tile with t3 = k and a live animation k draws sprite 413 + frame at the tile corner; the same sprite as a
    /// tile object t2 = frame (413 + t2) on a tile without the animation.
    #[test]
    fn an_animated_tile_draws_sprite_413_plus_its_frame() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe) = (root.join("rom/JA1.gog"), root.join("build/game113b/JA.EXE"));
        if !iso.exists() || !exe.exists() {
            return;
        }
        let (iso, exe) = (iso.to_str().unwrap(), exe.to_str().unwrap());
        let mut w = crate::world::World::new_game(iso, exe, 0, 0).unwrap();
        w.cur_sector = 38; // a tactical sector (the new game starts in the office)
        let ts = crate::enter::fill_map(&mut w, iso).unwrap();
        let (c0, r0, k) = (20, 20, 3usize);
        let at = ((r0 + 4) * 56 + c0 + 5) as usize * 8;
        let mut draw = |t2: u8, frame: Option<u8>| {
            (w.tiles[at + 2], w.tiles[at + 3], w.tiles[at + 7]) = (t2, k as u8, 0);
            w.tile_frames = [None; 10];
            w.tile_frames[k] = frame;
            crate::enter::render_world(iso, exe, &mut w, ts, c0, r0, crate::enter::COLS, crate::enter::ROWS).unwrap()
        };
        let none = draw(0, None);
        let mut checked = 0;
        for f in 1..=12u8 {
            let as_object = draw(f, None);
            if as_object == none {
                continue; // t2 = f is not drawn in pass 1 (its class), no reference picture
            }
            assert_eq!(draw(0, Some(f)), as_object, "frame {f}");
            checked += 1;
        }
        assert!(checked >= 3, "{checked}");
    }

    /// Insert #16131 part 1: a sprite with rows above its tile (29 DF) lands on the same (x, y) in the 1.13b buffer
    /// and in the wide one. A row up written as a displacement of 384 does not: it is right at pitch 384 only.
    #[test]
    fn a_tall_sprite_lands_on_the_same_place_in_both_buffers() {
        let up = crate::sprite::decode(&[0x29, 0xDF, 0x29, 0xDF, 0xC6, 0x47, 0xF8, 5, 0x01, 0xDF, 0x01, 0xDF, 0xC6, 0x07, 6,
                                         0xC3]).unwrap();
        let mut disp = vec![0xC6, 0x87];
        disp.extend((-8 - 2 * PITCH).to_le_bytes());
        disp.extend([5, 0xC6, 0x07, 6, 0xC3]);
        let disp = crate::sprite::decode(&disp).unwrap();
        let draw = |px: &[Px]| {
            let mut buf = Buf(vec![0u8; (pitch() * height()) as usize]);
            buf.sprite(px, 100, 50);
            let at = |(o, &v): (usize, &u8)| (v != 0).then_some((o as i32 % pitch(), o as i32 / pitch(), v));
            buf.0.iter().enumerate().filter_map(at).collect::<Vec<_>>()
        };
        let want = vec![(92, 48, 5), (100, 50, 6)];
        assert_eq!(draw(&up), want);
        assert_eq!(draw(&disp), want);
        with_wide(40, 30, || {
            assert!(pitch() > PITCH);
            assert_eq!(draw(&up), want);
            assert_ne!(draw(&disp), want, "a 384 displacement must not look right in the wide buffer");
        });
    }

    /// #98 ui_revamp (Insert #15017 rule 4): the mod's wide back buffer draws a 1.13b-size view with the same bytes,
    /// and a 40 x 30 view holds the 1.13b view's ground pass; the 1.13b buffer comes back after `with_wide`.
    #[test]
    fn wide_buffer_draws_the_same_view() {
        test_scene(|c, e, t| {
            let scene = |cols, rows| Scene { common: c, exe: e, ts: t, sector: 38, c0: 5, r0: 5, cols, rows, tilemap: None,
                                             soldiers: None, cursor: None, lines: Vec::new(), portraits: None, fx: None,
                                             shadows: true, roofs: true, dark: None, ground: None };
            let narrow = scene(14, 12).window();
            let wide = with_wide(56, 56, || scene(14, 12).window());
            assert_eq!(narrow, wide);
            assert_eq!((pitch(), height(), fx_bottom()), (PITCH, HEIGHT, FX_BOTTOM));
            let big = with_wide(40, 30, || {
                assert_eq!((pitch(), fx_bottom()), (32 + 640 + 32, 28 + 420 + 56));
                scene(40, 30).window()
            });
            assert_eq!(big.len(), 640 * 420);
            assert!(big.iter().filter(|&&v| v != 0).count() > 640 * 420 / 2, "the whole view draws");
        });
    }
}
