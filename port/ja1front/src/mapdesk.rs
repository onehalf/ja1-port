//! #103 mod `ui_revamp` slice 5e part 1 (sticky #1 Insert #15075): the day-start island map screen, the "map desk".
//! Not in 1.13b. Part 1a here: the materials of rule 2 (ground, plate, well, wood) on an 8-bit canvas with the
//! screen's palette. Each colour is the palette entry nearest to the RGB value of the rule (mock builder
//! `~/scratch/ja1-uimock/day4.py`, mock E on #103 c15073). Ground and plate are a low-frequency value noise
//! (bilinear between random grid points, plus 20 % fine noise) mapped to 4 colours by weight: blotches, no tile repeat.
//! The noise has a fixed seed, so a screen open draws the same ground each time.

use crate::panel::Font;

/// An RGB colour of the rule (8 bits per channel).
pub type Rgb = (u8, u8, u8);

const fn hx(v: u32) -> Rgb {
    ((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// Rule 2 ground: the retail MAPPAN.PCC groove colours and their weights (percent), noise cell 7 px.
pub const GROUND: [Rgb; 4] = [hx(0x302307), hx(0x2a1e06), hx(0x443515), hx(0x100700)];
pub const GROUND_W: [u32; 4] = [55, 25, 12, 8];
pub const GROUND_CELL: i32 = 7;
/// Rule 2 plate: the MAPPAN.PCC plate colours and weights, noise cell 5 px; bevel and the 1 px line outside.
pub const PLATE: [Rgb; 4] = [hx(0x714e30), hx(0x6c4428), hx(0x80583a), hx(0x8a6744)];
pub const PLATE_W: [u32; 4] = [60, 18, 16, 6];
pub const PLATE_CELL: i32 = 5;
pub const PLATE_HI: Rgb = hx(0x947153);
pub const PLATE_LO: Rgb = hx(0x443515);
pub const OUTLINE: Rgb = hx(0x100700);
/// Rule 2 well (readouts): fill, inset bevel (dark top-left, light bottom-right).
pub const WELL_FILL: Rgb = hx(0x100700);
/// Rule 2 wood (only on things you click): normal, lit and disabled.
pub const WOOD_FILL: Rgb = hx(0x714c30);
pub const WOOD_HI: Rgb = hx(0x957150);
pub const WOOD_LO: Rgb = hx(0x503018);
pub const WOOD_INK: Rgb = hx(0xceb28d);
pub const WOOD_LIT_FRAME: Rgb = hx(0xcba204);
pub const WOOD_LIT_INK: Rgb = hx(0xffff51);
pub const WOOD_DIS_FILL: Rgb = hx(0x443414);
pub const WOOD_DIS_INK: Rgb = hx(0x594420);

/// The entry of `pal` (8-bit RGB, 256 x 3, as the screens hold it after `eod::scale_palette`) nearest to `c`.
pub fn nearest(pal: &[u8; 768], c: Rgb) -> u8 {
    let (r, g, b) = (c.0 as i32, c.1 as i32, c.2 as i32);
    (0..256usize)
        .min_by_key(|&k| {
            let d = |a: u8, v: i32| (a as i32 - v).pow(2);
            d(pal[3 * k], r) + d(pal[3 * k + 1], g) + d(pal[3 * k + 2], b)
        })
        .unwrap_or(0) as u8
}

/// A small fixed generator (xorshift32): the same seed gives the same ground on every machine.
struct Rng(u32);

impl Rng {
    fn new(seed: u32) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9) | 1)
    }
    /// The next value in 0..1 << 16.
    fn next(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x >> 16
    }
}

/// Value noise of `w` x `h` pixels: each pixel = the index 0..3 of its colour by `weights` (rule 2). The value is the
/// bilinear mix of the 4 grid points round it (grid cell `cell` px) * 0.8 + a fine random part * 0.2.
pub fn mottle(w: i32, h: i32, weights: &[u32; 4], seed: u32, cell: i32) -> Vec<u8> {
    const ONE: i64 = 1 << 16;
    let (w, h, cell) = (w.max(0), h.max(0), cell.max(1));
    let mut rnd = Rng::new(seed);
    let (gw, gh) = ((w / cell + 2) as usize, (h / cell + 2) as usize);
    let g: Vec<i64> = (0..gw * gh).map(|_| rnd.next() as i64).collect();
    let total: i64 = weights.iter().map(|&x| x as i64).sum::<i64>().max(1);
    let mut cum = [0i64; 4];
    let mut t = 0;
    for (k, &wt) in weights.iter().enumerate() {
        t += wt as i64;
        cum[k] = t;
    }
    let mut out = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        let (gy, fy) = ((y / cell) as usize, (y % cell) as i64 * ONE / cell as i64);
        for x in 0..w {
            let (gx, fx) = ((x / cell) as usize, (x % cell) as i64 * ONE / cell as i64);
            let at = |c: usize, r: usize| g[r * gw + c];
            let top = at(gx, gy) * (ONE - fx) + at(gx + 1, gy) * fx;
            let bot = at(gx, gy + 1) * (ONE - fx) + at(gx + 1, gy + 1) * fx;
            let v = (top / ONE * (ONE - fy) + bot / ONE * fy) / ONE;
            let v = (v * 8 + rnd.next() as i64 * 2) / 10;
            // v in 0..ONE: colour k is the first with v * total <= cum[k] * ONE.
            let k = (0..4).find(|&k| v * total <= cum[k] * ONE).unwrap_or(3);
            out.push(k as u8);
        }
    }
    out
}

/// An 8-bit canvas: `pitch` bytes per row, `h` rows. Drawing clips at its edges.
pub struct Canvas<'a> {
    pub buf: &'a mut [u8],
    pub pitch: i32,
    pub h: i32,
}

impl Canvas<'_> {
    pub fn put(&mut self, x: i32, y: i32, c: u8) {
        if x >= 0 && y >= 0 && x < self.pitch && y < self.h {
            self.buf[(y * self.pitch + x) as usize] = c;
        }
    }
    pub fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, c: u8) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.put(xx, yy, c);
            }
        }
    }
    /// The bevel of a box: `tl` on the top and left lines, `br` on the bottom and right lines (inside the box).
    pub fn bevel(&mut self, x: i32, y: i32, w: i32, h: i32, tl: u8, br: u8) {
        for k in 0..w {
            self.put(x + k, y, tl);
        }
        for k in 0..h {
            self.put(x, y + k, tl);
        }
        for k in 1..w {
            self.put(x + k, y + h - 1, br);
        }
        for k in 1..h {
            self.put(x + w - 1, y + k, br);
        }
    }
    /// A 1 px frame round the box, outside it.
    pub fn frame_out(&mut self, x: i32, y: i32, w: i32, h: i32, c: u8) {
        for k in -1..=w {
            self.put(x + k, y - 1, c);
            self.put(x + k, y + h, c);
        }
        for k in 0..h {
            self.put(x - 1, y + k, c);
            self.put(x + w, y + k, c);
        }
    }
    /// Text in font `f` (the font sheet's 0xFF pixels = `fg`, 0xFE = `shadow` when not 0), upper case, from (x, y);
    /// font 0 starts one row higher (panel.md "Text"). Result: the x after the text.
    #[allow(clippy::too_many_arguments)]
    pub fn text(&mut self, f: &Font, s: &str, mut x: i32, y: i32, fg: u8, shadow: u8, font0: bool) -> i32 {
        let y = y - font0 as i32;
        for b in s.bytes() {
            let c = b.to_ascii_uppercase() as i32 - 0x20;
            if !(0..131).contains(&c) {
                continue;
            }
            // Rule 3: font 0 signs + < > * ; from the glyph extras (JA_SMALL.FNT has empty cells for them).
            if font0 && b != b'%' && crate::glyphs::has(b) {
                for (i, j, ink) in crate::glyphs::pixels(b) {
                    if ink {
                        self.put(x + i, y + j, fg);
                    } else if shadow != 0 {
                        self.put(x + i, y + j, shadow);
                    }
                }
                x += crate::glyphs::W;
                continue;
            }
            let (gx, w) = (f.x_of(c as usize), f.widths[c as usize] as i32);
            for j in 0..f.height as i32 {
                for i in 0..w {
                    match f.sheet.get(j as usize * f.pitch + gx + i as usize).copied().unwrap_or(0) {
                        0xFF => self.put(x + i, y + j, fg),
                        0xFE if shadow != 0 => self.put(x + i, y + j, shadow),
                        _ => {}
                    }
                }
            }
            x += w;
        }
        x
    }
    /// A noise patch: index k of `mottle` -> `cols[k]`.
    pub fn mottle(&mut self, x: i32, y: i32, w: i32, h: i32, cols: &[u8; 4], weights: &[u32; 4], seed: u32, cell: i32) {
        let m = mottle(w, h, weights, seed, cell);
        for yy in 0..h.max(0) {
            for xx in 0..w.max(0) {
                self.put(x + xx, y + yy, cols[m[(yy * w + xx) as usize] as usize]);
            }
        }
    }
}

/// Rule 2 colours as entries of the screen's palette.
#[derive(Clone, Copy, Debug)]
pub struct Materials {
    pub ground: [u8; 4],
    pub plate: [u8; 4],
    pub plate_hi: u8,
    pub plate_lo: u8,
    pub outline: u8,
    pub well_fill: u8,
    pub wood: [u8; 4],
    pub wood_lit: [u8; 2],
    pub wood_dis: [u8; 2],
}

/// The wood face of a clickable thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wood {
    Normal,
    Lit,
    Disabled,
}

impl Materials {
    pub fn of(pal: &[u8; 768]) -> Materials {
        let n = |c| nearest(pal, c);
        Materials {
            ground: GROUND.map(n),
            plate: PLATE.map(n),
            plate_hi: n(PLATE_HI),
            plate_lo: n(PLATE_LO),
            outline: n(OUTLINE),
            well_fill: n(WELL_FILL),
            wood: [n(WOOD_FILL), n(WOOD_HI), n(WOOD_LO), n(WOOD_INK)],
            wood_lit: [n(WOOD_LIT_FRAME), n(WOOD_LIT_INK)],
            wood_dis: [n(WOOD_DIS_FILL), n(WOOD_DIS_INK)],
        }
    }

    /// The whole canvas as ground (rule 2, seed 7 as in the mock).
    pub fn ground(&self, c: &mut Canvas) {
        let (w, h) = (c.pitch, c.h);
        c.mottle(0, 0, w, h, &self.ground, &GROUND_W, 7, GROUND_CELL);
    }

    /// A plate: plate noise, light bevel top-left, dark bottom-right, the 1 px outline outside.
    pub fn plate(&self, c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, seed: u32) {
        c.mottle(x, y, w, h, &self.plate, &PLATE_W, seed, PLATE_CELL);
        c.bevel(x, y, w, h, self.plate_hi, self.plate_lo);
        c.frame_out(x, y, w, h, self.outline);
    }

    /// A well for readouts: dark fill, inset bevel (dark top-left, light bottom-right).
    pub fn well(&self, c: &mut Canvas, x: i32, y: i32, w: i32, h: i32) {
        c.fill(x, y, w, h, self.well_fill);
        c.bevel(x, y, w, h, self.plate_lo, self.plate_hi);
    }

    /// A wood face (mock builder `wood`); returns the ink colour for its label. Lit = the normal face plus a 1 px gold
    /// frame outside it; disabled = the dark fill with the dark line all round.
    pub fn wood(&self, c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, how: Wood) -> u8 {
        match how {
            Wood::Disabled => {
                c.fill(x, y, w, h, self.wood_dis[0]);
                c.bevel(x, y, w, h, self.wood[2], self.wood[2]);
                self.wood_dis[1]
            }
            Wood::Normal | Wood::Lit => {
                c.fill(x, y, w, h, self.wood[0]);
                c.bevel(x, y, w, h, self.wood[1], self.wood[2]);
                if how == Wood::Lit {
                    c.frame_out(x, y, w, h, self.wood_lit[0]);
                    self.wood_lit[1]
                } else {
                    self.wood[3]
                }
            }
        }
    }

    /// A wood face with its label centred in font `font` (shadow = the wood's dark colour).
    #[allow(clippy::too_many_arguments)]
    pub fn wood_label(&self, c: &mut Canvas, fonts: &[Font; 3], r: Rect, how: Wood, label: &str, font: usize) {
        let ink = self.wood(c, r.0, r.1, r.2, r.3, how);
        let f = &fonts[font];
        let tw = if font == 0 { text_width0(f, label) } else { text_width(f, label) };
        let tx = r.0 + (r.2 - tw) / 2;
        let ty = r.1 + (r.3 - f.height as i32) / 2 + (font == 0) as i32;
        c.text(f, label, tx, ty, ink, self.wood[2], font == 0);
    }
}

/// The width of `s` in font `f` (upper case; bytes outside the font count 0).
pub fn text_width(f: &Font, s: &str) -> i32 {
    s.bytes().map(|b| b.to_ascii_uppercase() as i32 - 0x20).filter(|c| (0..131).contains(c)).map(|c| f.widths[c as usize] as i32).sum()
}

/// The width of `s` in font 0 as `Canvas::text` draws it (the glyph extras are `glyphs::W` wide).
pub fn text_width0(f: &Font, s: &str) -> i32 {
    s.bytes().map(|b| if b != b'%' && crate::glyphs::has(b) { crate::glyphs::W } else { text_width(f, &(b as char).to_string()) }).sum()
}

/// Rule 4 layout (game px of the 960 x 540 screen): (x, y, w, h).
pub type Rect = (i32, i32, i32, i32);
pub const SCREEN: (i32, i32) = (960, 540);
pub const MAP_PLATE: Rect = (2, 2, 652, 296);
pub const MAP_WELL: Rect = (6, 6, 644, 288);
/// The island map at 2x starts here.
pub const MAP_AT: (i32, i32) = (8, 8);
/// The 4 map tools (SELECT, SQUAD, TAPPERS, GUARDS): wood 48 x 16 at x 4 + 50 k, y 303.
pub const TOOLS: [&str; 4] = ["SELECT", "SQUAD", "TAPPERS", "GUARDS"];
pub fn tool_rect(k: usize) -> Rect {
    (4 + 50 * k as i32, 303, 48, 16)
}
/// The status line starts at this x on the tool row.
pub const STATUS_X: i32 = 210;
pub const BUDGET_PLATE: Rect = (2, 324, 202, 126);
pub const NATIVES_PLATE: Rect = (208, 324, 446, 126);
pub const NATIVES_WELL: Rect = (212, 337, 216, 109);
pub const TREES_WELL: Rect = (434, 337, 216, 109);
pub const LOG_PLATE: Rect = (2, 456, 420, 82);
pub const ISLAND_PLATE: Rect = (428, 456, 226, 82);
pub const SECTOR_PLATE: Rect = (660, 2, 298, 296);
pub const SQUAD_PLATE: Rect = (660, 304, 298, 174);
pub const START_BAR: Rect = (660, 484, 298, 54);
/// The plates in draw order, with their noise seeds.
pub const PLATES: [Rect; 7] = [MAP_PLATE, BUDGET_PLATE, NATIVES_PLATE, LOG_PLATE, ISLAND_PLATE, SECTOR_PLATE, SQUAD_PLATE];

/// The screen's fixed parts (rules 2 and 4): ground, the 7 plates, the map well and the two NATIVES / TREES wells,
/// the 4 tool woods (`lit` = the tool in use, 0..3) and the lit START bar. Text and pictures come on top.
pub fn draw_frame(m: &Materials, c: &mut Canvas, lit: usize) {
    m.ground(c);
    for (k, r) in PLATES.iter().enumerate() {
        m.plate(c, r.0, r.1, r.2, r.3, k as u32 + 1);
    }
    for r in [MAP_WELL, NATIVES_WELL, TREES_WELL] {
        m.well(c, r.0, r.1, r.2, r.3);
    }
    for k in 0..TOOLS.len() {
        let r = tool_rect(k);
        m.wood(c, r.0, r.1, r.2, r.3, if k == lit { Wood::Lit } else { Wood::Normal });
    }
    m.wood(c, START_BAR.0, START_BAR.1, START_BAR.2, START_BAR.3, Wood::Lit);
}

/// The island map part of the 320 x 200 strategic screen (rows 0..142), drawn at 2x in the map well (rule 4).
pub const MAP_SRC: (i32, i32) = (320, 142);

/// Rule 3 colours of the labels.
pub const HEAD: Rgb = hx(0xfbcf59);
pub const KEY: Rgb = hx(0xffffff);

/// The plate titles of rule 4 / the mock (font 1, HEAD, shadow = the plate's dark colour) and where they start.
/// `sector` = the SECTOR plate's sector 1..60; None (day 1 before the squad lands) = the bare word.
pub fn titles(sector: Option<i32>, squad: i32) -> [(String, i32, i32); 7] {
    [
        ("BUDGET".into(), 8, 328),
        ("NATIVES".into(), 214, 328),
        ("TREES AND PLANTS".into(), 436, 328),
        ("DAY LOG".into(), 8, 460),
        ("ISLAND".into(), 434, 460),
        (sector.map_or("SECTOR".into(), |n| format!("SECTOR {}", n)), 666, 6),
        (format!("SQUAD   {} OF 8", squad), 666, 308),
    ]
}

/// Part 1 picture: the frame of `draw_frame` with the island map of `strategic` (the 1.13b 320 x 200 screen) at 2x,
/// the plate titles, the tool labels (tool `lit` lit) and "START THE DAY" (big font, white) on the START bar.
/// Result: a 960 x 540 canvas in the strategic screen's palette `pal` (8-bit RGB).
pub fn compose(strategic: &[u8], pal: &[u8; 768], fonts: &[Font; 3], lit: usize, sector: Option<i32>, squad: i32) -> Vec<u8> {
    let m = Materials::of(pal);
    let mut buf = vec![0u8; (SCREEN.0 * SCREEN.1) as usize];
    let mut c = Canvas { buf: &mut buf, pitch: SCREEN.0, h: SCREEN.1 };
    draw_frame(&m, &mut c, lit);
    for y in 0..MAP_SRC.1 * 2 {
        for x in 0..MAP_SRC.0 * 2 {
            if let Some(&v) = strategic.get(((y / 2) * 320 + x / 2) as usize) {
                c.put(MAP_AT.0 + x, MAP_AT.1 + y, v);
            }
        }
    }
    let head = nearest(pal, HEAD);
    for (t, x, y) in titles(sector, squad) {
        c.text(&fonts[1], &t, x, y, head, m.plate_lo, false);
    }
    for (k, name) in TOOLS.iter().enumerate() {
        m.wood_label(&mut c, fonts, tool_rect(k), if k == lit { Wood::Lit } else { Wood::Normal }, name, 1);
    }
    c.text(&fonts[2], "START THE DAY", 702, 489, nearest(pal, KEY), m.wood[2], false);
    m.wood_label(&mut c, fonts, ASSIGN, Wood::Normal, "ASSIGN", 0);
    buf
}

/// Rule 0: the desk picture `desk` (960 x 540) centred on a canvas of `cw` x `ch` (each at least the desk's size)
/// of one ground: the ground between and round the plates comes from the canvas's own ground noise, so the desk shows
/// no seam. Returns the canvas and the desk's top-left pixel on it.
pub fn on_ground(desk: &[u8], pal: &[u8; 768], cw: i32, ch: i32) -> (Vec<u8>, (i32, i32)) {
    let (cw, ch) = (cw.max(SCREEN.0), ch.max(SCREEN.1));
    let (ox, oy) = ((cw - SCREEN.0) / 2, (ch - SCREEN.1) / 2);
    let m = Materials::of(pal);
    let mut buf = vec![0u8; (cw * ch) as usize];
    m.ground(&mut Canvas { buf: &mut buf, pitch: cw, h: ch });
    let grow = |r: Rect| (r.0 - 1, r.1 - 1, r.2 + 2, r.3 + 2);
    let mut parts: Vec<Rect> = PLATES.iter().map(|&r| grow(r)).collect();
    parts.extend((0..TOOLS.len()).map(|k| grow(tool_rect(k))));
    parts.push(grow(START_BAR));
    for y in 0..SCREEN.1 {
        for x in 0..SCREEN.0 {
            if parts.iter().any(|&r| inside_rect(r, x, y)) {
                buf[((oy + y) * cw + ox + x) as usize] = desk[(y * SCREEN.0 + x) as usize];
            }
        }
    }
    (buf, (ox, oy))
}

/// Insert #15075 rule 5: what lies at desk pixel (x, y) for the mouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    /// The island map at 2x: the 1.13b strategic screen pixel (x, y) (y < 142).
    Map(i32, i32),
    /// Map tool k (`TOOLS`).
    Tool(usize),
    /// The START bar (= the 1.13b start button).
    Start,
    /// The ASSIGN wood of the SQUAD plate (= the 1.13b field 0 box: the assignment screen).
    Assign,
    /// The RAISE wood of the NATIVES plate (= the 1.13b native wage box, rule 8).
    Raise,
    /// Rule 6: a - / + wood of the SECTOR plate; k = 0 TAPPERS, 1 GUARDS.
    Count { k: usize, plus: bool },
    /// Rule 6: the SQUAD STARTS HERE wood of the SECTOR plate (it shows on the first day only).
    Starts,
    /// Anything else (ground, plates, wells): no 1.13b pixel.
    Off,
}

/// Rule 12: the ASSIGN wood at the right end of the SQUAD plate's title row (mock day4.py).
pub const ASSIGN: Rect = (906, 306, 48, 11);
/// The middle pixel of the 1.13b field 0 box (22..56 x 180..188), which opens the assignment screen at the release.
pub const ASSIGN_PIXEL: (i32, i32) = (39, 184);

/// The 1.13b start button's middle pixel (button 7 of the map panel: 281..306 x 176..191).
pub const START_PIXEL: (i32, i32) = (293, 183);

fn inside_rect(r: Rect, x: i32, y: i32) -> bool {
    (r.0..r.0 + r.2).contains(&x) && (r.1..r.1 + r.3).contains(&y)
}

/// The thing at desk pixel (x, y).
pub fn hit(x: i32, y: i32) -> Hit {
    let map = (MAP_AT.0, MAP_AT.1, MAP_SRC.0 * 2, MAP_SRC.1 * 2);
    if inside_rect(map, x, y) {
        return Hit::Map((x - MAP_AT.0) / 2, (y - MAP_AT.1) / 2);
    }
    if let Some(k) = (0..TOOLS.len()).find(|&k| inside_rect(tool_rect(k), x, y)) {
        return Hit::Tool(k);
    }
    if inside_rect(START_BAR, x, y) {
        return Hit::Start;
    }
    if inside_rect(ASSIGN, x, y) {
        return Hit::Assign;
    }
    if inside_rect(RAISE, x, y) {
        return Hit::Raise;
    }
    if inside_rect(STARTS, x, y) {
        return Hit::Starts;
    }
    for k in 0..2 {
        for plus in [false, true] {
            if inside_rect(count_button(k, plus), x, y) {
                return Hit::Count { k, plus };
            }
        }
    }
    Hit::Off
}

/// The 1.13b pixel that the map code reads for the ground, a plate or a tool: the panel's bottom-right corner, where
/// no sector, tab, box or button lies (so no sector hover frame shows while the mouse is off the map).
pub const OFF_PIXEL: (i32, i32) = (319, 199);

/// Desk pixel -> the 1.13b strategic screen pixel that the map code reads.
pub fn frame_pixel(x: i32, y: i32) -> Option<(i32, i32)> {
    match hit(x, y) {
        Hit::Map(px, py) => Some((px, py)),
        Hit::Start => Some(START_PIXEL),
        Hit::Assign => Some(ASSIGN_PIXEL),
        Hit::Raise => Some(RAISE_PIXEL),
        _ => Some(OFF_PIXEL),
    }
}

/// The 1.13b strategic screen pixel (x, y) -> the desk pixel at its middle (a mouse move of the map code); a pixel
/// that the desk does not show goes to the desk's middle.
pub fn canvas_pixel(x: i32, y: i32) -> (i32, i32) {
    if (0..MAP_SRC.0).contains(&x) && (0..MAP_SRC.1).contains(&y) {
        return (MAP_AT.0 + 2 * x, MAP_AT.1 + 2 * y);
    }
    if (281..=306).contains(&x) && (176..=191).contains(&y) {
        return (START_BAR.0 + START_BAR.2 / 2, START_BAR.1 + START_BAR.3 / 2);
    }
    if (22..=56).contains(&x) && (180..=188).contains(&y) {
        return (ASSIGN.0 + ASSIGN.2 / 2, ASSIGN.1 + ASSIGN.3 / 2);
    }
    // The wage box (its mouse limit keeps the pointer in it while it is pressed).
    if (138..=172).contains(&x) && (162..=170).contains(&y) {
        return (RAISE.0 + RAISE.2 / 2, RAISE.1 + RAISE.3 / 2);
    }
    (SCREEN.0 / 2, SCREEN.1 / 2)
}

/// Rule 0: the desk needs a canvas of at least 960 x 540 game pixels.
pub fn fits(canvas: (u32, u32)) -> bool {
    canvas.0 >= SCREEN.0 as u32 && canvas.1 >= SCREEN.1 as u32
}

/// What a press on the desk does (rule 5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// A tool button: the tool changed (or stayed); the map code does not see the press.
    Tool,
    /// SELECT on the map: the sector is selected for the SECTOR plate; the map code does not see the press.
    Select,
    /// The map code gets the press (a map click with the tool's mode, the START bar).
    Pass,
    /// Rule 6: a - / + wood of the SECTOR plate: `ja1_map_click` with map mode `mode` (1 TAPPERS, 2 GUARDS) and the
    /// left (+) or right (-) button on the plate's sector (`count_click`); SQUAD STARTS HERE = mode 0, left.
    Count { mode: i32, plus: bool },
    /// Nothing (ground, plates).
    Nothing,
}

/// Rule 5: the desk's tool state. Tool 0 = SELECT, 1..3 = SQUAD / TAPPERS / GUARDS = map mode 0 / 1 / 2.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Desk {
    pub tool: usize,
    /// The sector (0..59) that SELECT picked for the SECTOR plate.
    pub selected: Option<i32>,
    first_day: bool,
}

impl Desk {
    /// The screen opens: SQUAD lit on the first day (no start sector yet and mercs on duty), else SELECT.
    pub fn open(cur_sector: u8, team_on_duty: i32) -> Desk {
        let first_day = cur_sector == 0xFF && team_on_duty != 0;
        Desk { tool: if first_day { 1 } else { 0 }, selected: None, first_day }
    }

    /// After each pass: once the squad has a start sector on the first day, the tool goes back to SELECT. True when
    /// the tool changed.
    pub fn follow(&mut self, cur_sector: u8) -> bool {
        if self.first_day && cur_sector != 0xFF {
            self.first_day = false;
            self.tool = 0;
            return true;
        }
        false
    }

    /// The map mode of the tool (None = SELECT).
    pub fn map_mode(&self) -> Option<i32> {
        (self.tool > 0).then(|| self.tool as i32 - 1)
    }

    /// Keys 1 2 3 = SQUAD / TAPPERS / GUARDS, Escape = SELECT. True when the desk took the key.
    pub fn key(&mut self, c: u8) -> bool {
        match c {
            b'1'..=b'3' => self.tool = (c - b'0') as usize,
            27 => self.tool = 0,
            _ => return false,
        }
        true
    }

    /// A left or right press at desk pixel (x, y).
    pub fn press(&mut self, x: i32, y: i32, left: bool) -> Press {
        match hit(x, y) {
            Hit::Tool(k) if left => {
                self.tool = k;
                Press::Tool
            }
            Hit::Tool(_) => Press::Nothing,
            Hit::Map(px, py) if self.tool == 0 => {
                let s = crate::island::sector_at(px, py);
                if (0..60).contains(&s) && left {
                    self.selected = Some(s);
                }
                Press::Select
            }
            Hit::Map(..) => Press::Pass,
            Hit::Start | Hit::Assign | Hit::Raise if left => Press::Pass,
            Hit::Count { k, plus } if left => Press::Count { mode: k as i32 + 1, plus },
            Hit::Starts if left && self.first_day => Press::Count { mode: 0, plus: true },
            _ => Press::Nothing,
        }
    }
}

/// Rule 5: the white 1 px frame round sector `s` (0..59) of the island map at 2x on the desk picture `buf`.
pub fn mark_sector(buf: &mut [u8], pal: &[u8; 768], s: i32) {
    if !(0..60).contains(&s) {
        return;
    }
    let white = nearest(pal, (0xff, 0xff, 0xff));
    let mut c = Canvas { buf, pitch: SCREEN.0, h: SCREEN.1 };
    let (x, y) = (MAP_AT.0 + 2 * (3 + 31 * (s % 10)), MAP_AT.1 + 2 * (3 + 23 * (s / 10)));
    c.fill(x, y, 62, 1, white);
    c.fill(x, y + 45, 62, 1, white);
    c.fill(x, y, 1, 46, white);
    c.fill(x + 61, y, 1, 46, white);
}

// ---- Part 3 (rules 3, 7, 11, 13): the numbers of the BUDGET and ISLAND plates and the START bar. ----

/// Rule 3 row colours.
pub const LABEL: Rgb = hx(0x9a9e82);
pub const VALUE: Rgb = hx(0xcbb292);
pub const GOOD: Rgb = hx(0x3c8100);
pub const BAD: Rgb = hx(0xfb0000);
pub const WARN: Rgb = hx(0xeebe44);

/// The wells of the BUDGET and ISLAND plates (mock E).
pub const BUDGET_WELL: Rect = (6, 337, 194, 109);
pub const ISLAND_WELL: Rect = (432, 469, 218, 65);
/// Rule 10: the DAY LOG well.
pub const DAYLOG_WELL: Rect = (6, 469, 412, 65);

/// Rule 7 LAST 3 DAYS: the nets of the 3 newest closed days of the day log (oldest first), "NONE" with no day.
pub fn last_days_row(log: &crate::daylog::Log) -> Row {
    let d = log.last_days(3);
    if d.is_empty() {
        return row("LAST 3 DAYS", "NONE", Tone::Value);
    }
    let v: Vec<String> = d.iter().map(|x| if x.net > 0 { format!("+{}", x.net) } else { x.net.to_string() }).collect();
    row("LAST 3 DAYS", v.join("  "), Tone::Value)
}

/// Rule 9: the PRICE TREND value with the tree prices of the 3 newest closed days ("STEADY  (300 300 300)").
pub fn trend_with_prices(trend: &str, log: &crate::daylog::Log) -> String {
    let d = log.last_days(3);
    if d.is_empty() {
        return trend.to_string();
    }
    let p: Vec<String> = d.iter().map(|x| x.price.to_string()).collect();
    format!("{}  ({})", trend, p.join(" "))
}

/// Rule 10: the 6 newest DAY LOG lines, newest on top: "DAY d hh:mm" at x 11, the text at x 62; the 2 newest in
/// VALUE, the rest in LABEL.
pub fn day_log_lines(log: &crate::daylog::Log) -> Vec<(String, String, Tone)> {
    log.newest(6)
        .into_iter()
        .enumerate()
        .map(|(i, l)| {
            (format!("DAY {} {:02}:{:02}", l.day, l.minute / 60, l.minute % 60), l.text, if i < 2 { Tone::Value } else { Tone::Label })
        })
        .collect()
}

/// A 32-bit little-endian value of the Day accounts (0 past the end).
fn acc32(acc: &[u8], off: usize) -> i32 {
    acc.get(off..off + 4).map_or(0, |b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// Money as the mock writes it: "$900", "-$200"; `sign` adds "+" to a value above 0.
pub fn money(v: i32, sign: bool) -> String {
    let a = (v as i64).abs();
    if v < 0 {
        format!("-${}", a)
    } else if sign && v > 0 {
        format!("+${}", a)
    } else {
        format!("${}", a)
    }
}

/// The colour role of a value (rule 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Label,
    Value,
    Key,
    Good,
    Bad,
    Warn,
    /// #103 guard window (Insert #15093 rule 6): guards on the way, the arrow colour.
    Arrow,
}

/// One readout row: label left, value right-aligned to the well's edge.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub label: String,
    pub value: String,
    pub tone: Tone,
}

pub fn row(label: impl Into<String>, value: impl Into<String>, tone: Tone) -> Row {
    Row { label: label.into(), value: value.into(), tone }
}

/// Rule 7 "MONEY LASTS": balance / -net whole days while the net is below 0, else "NET IS UP" / "NET IS ZERO".
/// A balance at or below 0 with a net below 0 lasts 0 days.
pub fn money_lasts(balance: i32, net: i32) -> Row {
    match net {
        n if n > 0 => row("MONEY LASTS", "NET IS UP", Tone::Good),
        0 => row("MONEY LASTS", "NET IS ZERO", Tone::Warn),
        n => {
            let days = (balance as i64).max(0) / -(n as i64);
            let tone = if days < 3 { Tone::Bad } else { Tone::Warn };
            row("MONEY LASTS", if days == 1 { "1 DAY".to_string() } else { format!("{} DAYS", days) }, tone)
        }
    }
}

/// The BUDGET plate (rule 7) from the Day accounts (strategic.md Day accounts; the ledger of the day start).
/// Rows: income, SQUAD PAY, TAPPERS, GUARDS, NET TODAY, BALANCE NOW; then BALANCE AFTER DAY (big font) and MONEY LASTS.
/// LAST 3 DAYS (rule 7) comes from the day log: `last_days_row`.
pub fn budget(acc: &[u8]) -> (Vec<Row>, i32, Row) {
    let (tapped, price, income) = (acc32(acc, 0x1C), acc32(acc, 0x10), acc32(acc, 0x20));
    let (count, pay) = (acc32(acc, 0x08), acc32(acc, 0x38));
    let wage = acc32(acc, 0x54);
    let (tappers, guards) = (acc32(acc, 0x40), acc32(acc, 0x44));
    let (tcost, gcost) = (acc32(acc, 0x58), acc32(acc, 0x5C));
    let (net, balance, after) = (acc32(acc, 0x2C), acc32(acc, 0x24), acc32(acc, 0x28));
    let cost = |v: i32| money(v.wrapping_neg(), false);
    let tone = |v: i32, t: Tone| if v == 0 { Tone::Value } else { t };
    let rows = vec![
        row(format!("{} {} X {}", tapped, if tapped == 1 { "TREE" } else { "TREES" }, money(price, false)),
            money(income, true), tone(income, Tone::Good)),
        row(format!("SQUAD PAY ({})", count), cost(pay), tone(pay, Tone::Bad)),
        row(format!("TAPPERS {} X {}", tappers, money(wage, false)), cost(tcost), tone(tcost, Tone::Bad)),
        row(format!("GUARDS {} X {}", guards, money(wage, false)), cost(gcost), tone(gcost, Tone::Bad)),
        row("NET TODAY", money(net, true), if net < 0 { Tone::Bad } else { Tone::Key }),
        row("BALANCE NOW", money(balance, false), Tone::Value),
    ];
    (rows, after, money_lasts(balance, net))
}

/// The ISLAND plate (rule 11). `sector_state` = 80 x 9 bytes, `plants` = 4 x 12 bytes, `connected` = Connected to
/// home of a sector byte (`mappanel::connected_home`). PLANTS LINKED = the plants of `calc_process_cap` that add to
/// the process cap (owned, linked, state 2) of the plants owned (accounts + 0x88).
pub fn island(acc: &[u8], sector_state: &[u8], plants: &[u8], day: i32, connected: &dyn Fn(u8) -> bool) -> Vec<Row> {
    let b = |s: usize, i: usize| sector_state.get(s * 9 + i).copied().unwrap_or(0);
    let owned = |s: usize| b(s, 0) & 1 != 0;
    let linked = (0..60).filter(|&s| owned(s) && connected(s as u8)).count();
    let moving: i32 = (0..60).map(|s| b(s, 5) as i32).sum();
    let plants_linked = (0..4)
        .filter(|&k| {
            let s = plants.get(k * 12 + 4).copied().unwrap_or(0xFF) as usize;
            s < 60 && owned(s) && connected(s as u8) && plants.get(k * 12 + 8) == Some(&2)
        })
        .count();
    vec![
        row("SECTORS OWNED", format!("{} / 60", acc32(acc, 0x74)), Tone::Value),
        row("GAINED / LOST", format!("{} / {}", acc32(acc, 0x78), acc32(acc, 0x7C)), Tone::Value),
        row("LINKED HOME", linked.to_string(), Tone::Value),
        row("GUARDS ON THE WAY", moving.to_string(), Tone::Value),
        row("PLANTS LINKED", format!("{} / {}", plants_linked, acc32(acc, 0x88)), Tone::Value),
        row("DAY", day.to_string(), Tone::Value),
    ]
}

/// Rule 9 PRICE TREND: tree price story stage 3 (story byte 0x27 = 3; strategic.md The guide's advice, step 4)
/// moves the price toward t = (tapped / 10) x 20 + 300: t above the price = UP, below = DOWN; else STEADY.
pub fn price_trend(stage: u8, tapped: i32, price: i32) -> &'static str {
    if stage != 3 {
        return "STEADY";
    }
    let t = (tapped / 10) * 20 + 300;
    match t.cmp(&price) {
        std::cmp::Ordering::Greater => "UP",
        std::cmp::Ordering::Less => "DOWN",
        std::cmp::Ordering::Equal => "STEADY",
    }
}

/// One plant line of rule 9.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlantLine {
    /// Sector number 1..60 as the map names it.
    pub sector: i32,
    pub used: i32,
    pub cap: i32,
    pub linked: bool,
    /// "LINKED", "NOT LINKED" or "FULL".
    pub word: &'static str,
}

/// The TREES AND PLANTS well (rule 9): the rows, the plant lines (the per-plant use of the processing plants page:
/// the trees tapped fill the linked plants in order) and the warning line of the guide's rule
/// (g_tappers div 3 > g_processCap; strategic.md mode 1 process warning). A plant sector outside 0..59 has no line.
pub fn trees(acc: &[u8], stage: u8, plants: &[u8], connected: &dyn Fn(u8) -> bool) -> (Vec<Row>, Vec<PlantLine>, Option<String>) {
    let (price, tapped, owned, workable) = (acc32(acc, 0x10), acc32(acc, 0x1C), acc32(acc, 0x18), acc32(acc, 0x14));
    let (tappers, cap) = (acc32(acc, 0x40), acc32(acc, 0x84));
    let rows = vec![
        row("PRICE PER TREE", money(price, false), Tone::Key),
        row("PRICE TREND", price_trend(stage, tapped, price), Tone::Value),
        row("TREES OWNED / WORKABLE", format!("{} / {}", owned, workable), Tone::Value),
        row(format!("TAPPERS {} = TREES", tappers), (tappers / 3).to_string(), Tone::Value),
    ];
    let mut remaining = acc.get(0x1C).copied().unwrap_or(0);
    let mut lines = Vec::new();
    for k in 0..4 {
        let Some(e) = plants.get(k * 12..k * 12 + 12) else { break };
        let (pcap, sector, state) = (acc32(e, 0), acc32(e, 4), e[8]);
        let linked = connected(sector as u8) && state == 2;
        let used = if !linked { 0 } else if pcap <= remaining as i32 { pcap } else { remaining as i32 };
        remaining = remaining.wrapping_sub(used as u8);
        if !(0..60).contains(&sector) {
            continue;
        }
        let word = if !linked { "NOT LINKED" } else if used >= pcap { "FULL" } else { "LINKED" };
        lines.push(PlantLine { sector: sector + 1, used, cap: pcap, linked, word });
    }
    let q = tappers / 3;
    let warn = (q > cap).then(|| format!("PLANTS TAKE {} OF {}: {} TAPPERS IDLE", cap, q, 3 * (q - cap)));
    (rows, lines, warn)
}

/// Rule 9 red frame round the plants block.
pub const PLANTS_BLOCK: Rect = (436, 383, 212, 60);

/// The terms of the Worker pool formula (strategic.md "Worker pool"; ja1logic ledger.rs `worker_pool`), each taken
/// as the formula adds it in 16 bits and read as signed. `sum` = v before the clamp, `pool` = v clamped to 0..500.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PoolTerms {
    /// Difficulty k (0..2; another value uses 0, the port's SPEC GAP rule).
    pub k: usize,
    pub base: i32,
    /// W + Q (wage over $35 and its product with the sector moves).
    pub wage: i32,
    pub gained: i32,
    pub bonus: i32,
    /// L (sectors lost + the accounts byte 0x91).
    pub lost: i32,
    /// −loss x L.
    pub lost_term: i32,
    /// + (u16 accounts 0x94) − (u16 accounts 0x92) − (low 16 bits of the native deaths).
    pub other: i32,
    pub sum: i32,
    pub pool: i32,
}

/// `gained_bonus` of strategic.md: 15 per sector for the first 10 gains, 14 for the next 10, ... 1 for 141..150.
pub fn gained_bonus(g: i32) -> i32 {
    (0..15).map(|j| {
        let i = 10 * j;
        if i < g { (g - i).min(10) * (15 - j) } else { 0 }
    }).sum()
}

pub fn pool_terms(acc: &[u8], difficulty: u8) -> PoolTerms {
    let k = if (0..=2).contains(&(difficulty as i8)) { difficulty as usize } else { 0 };
    let base = [20i32, 15, 10][k];
    let loss = [15u16, 20, 25][k];
    let u16at = |o: usize| acc.get(o..o + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));
    let w = (acc32(acc, 0x54) as u16).wrapping_sub(35) as i16;
    let l = (acc.get(0x91).copied().unwrap_or(0) as u16).wrapping_add(acc32(acc, 0x7C) as u16) as i16;
    let gained = acc32(acc, 0x78);
    let q = (w as i32).wrapping_mul((l as i32).wrapping_add(gained)).wrapping_div(5);
    let bonus = gained_bonus(gained);
    let lost_term = loss.wrapping_mul(l as u16).wrapping_neg() as i16 as i32;
    let other = u16at(0x94).wrapping_sub(u16at(0x92)).wrapping_sub(acc32(acc, 0x50) as u16) as i16 as i32;
    let wage = (w as u16).wrapping_add(q as u16) as i16 as i32;
    let sum = (base as u16)
        .wrapping_add(wage as u16)
        .wrapping_add(bonus as u16)
        .wrapping_add(lost_term as u16)
        .wrapping_add(other as u16) as i16 as i32;
    PoolTerms { k, base, wage, gained, bonus, lost: l as i32, lost_term, other, sum, pool: sum.clamp(0, 500) }
}

/// A signed count: "+15", "-20", "0".
fn signed(v: i32) -> String {
    if v > 0 { format!("+{}", v) } else { v.to_string() }
}

/// The NATIVES well (rule 8) below the WAGE PER DAY line: POOL, WORKING, IDLE, the pool terms (the first row says
/// the clamp when v left 0..500) and the quit line: the pool of these terms minus g_workers (accounts 0x48);
/// below 0 = that many natives quit at the next Worker pool (the morning).
pub fn natives(acc: &[u8], difficulty: u8) -> (Vec<Row>, Row) {
    let t = pool_terms(acc, difficulty);
    let (pool, tappers, guards, workers, idle) = (acc32(acc, 0x3C), acc32(acc, 0x40), acc32(acc, 0x44), acc32(acc, 0x48), acc32(acc, 0x4C));
    let head = if t.sum != t.pool { format!("POOL {} ({} KEPT IN 0..500) = BASE", t.pool, t.sum) } else { format!("POOL {} = BASE", t.pool) };
    let rows = vec![
        row("POOL", pool.to_string(), Tone::Value),
        row(format!("WORKING ({} TAP, {} GUARD)", tappers, guards), workers.to_string(), Tone::Value),
        row("IDLE", idle.to_string(), if idle > 0 { Tone::Good } else { Tone::Value }),
        row(format!("{} ({})", head, ["EASY", "NORMAL", "HARD"][t.k]), t.base.to_string(), Tone::Value),
        row(format!("  WAGE OVER $35"), signed(t.wage), Tone::Value),
        row(format!("  SECTORS GAINED ({})", t.gained), signed(t.bonus), Tone::Value),
        row(format!("  SECTORS LOST ({})", t.lost), signed(t.lost_term), Tone::Value),
        row("  DEATHS AND OTHER", signed(t.other), Tone::Value),
    ];
    // The idle pool after the next Worker pool with today's terms: g_idlePool when nothing changes before it.
    let next_idle = t.pool as i64 - workers as i64;
    let quit = if next_idle < 0 {
        row(format!("{} QUIT TOMORROW", -next_idle), "", Tone::Bad)
    } else {
        row("NO ONE QUITS TOMORROW", "", Tone::Good)
    };
    (rows, quit)
}

/// The RAISE wood of rule 8 (step 1 of the retail native wage box).
pub const RAISE: Rect = (324, 340, 40, 13);
/// The middle pixel of the 1.13b native wage box (138..172 x 162..170, strategic.md "Native wage box").
pub const RAISE_PIXEL: (i32, i32) = (155, 166);

/// The SECTOR plate's well (mock E).
pub const SECTOR_WELL: Rect = (664, 15, 290, 279);

/// Rule 6: the - (plus false) / + wood of the SECTOR plate's TAPPERS (k 0) or GUARDS (k 1) row (mock E: 16 x 14 at
/// x 748 / 822, y 232 + 18 k).
pub fn count_button(k: usize, plus: bool) -> Rect {
    (if plus { 822 } else { 748 }, 232 + 18 * k as i32, 16, 14)
}

/// Rule 6: n and the cap of the TAPPERS (k 0: cap = 3 x workable) or GUARDS (k 1: cap 8) row of sector s.
pub fn count_of(sector_state: &[u8], s: i32, k: usize) -> (i32, i32) {
    let b = |i: usize| sector_state.get(s as usize * 9 + i).copied().unwrap_or(0) as i32;
    if k == 0 { (b(3), 3 * b(7)) } else { (b(4), 8) }
}

/// Rule 6: the SQUAD STARTS HERE wood of the first day (mock E: 120 x 16 at 670, 270), in place of the SQUAD row.
pub const STARTS: Rect = (670, 270, 120, 16);

/// Rule 6: the map click of a - / + wood on sector s (0..59): Some((map mode, buttons)) = `ja1_map_click` with mode
/// 1 / 2 and the left (+, bit 0) or right (-, bit 1) button; None = the + wood is disabled (n at the cap) or no sector.
/// Mode 0 (SQUAD STARTS HERE) = the left button.
pub fn count_click(sector_state: &[u8], s: i32, mode: i32, plus: bool) -> Option<(i32, i32)> {
    if !(0..60).contains(&s) || !(0..=2).contains(&mode) {
        return None;
    }
    if mode == 0 {
        return plus.then_some((0, 1));
    }
    let (n, cap) = count_of(sector_state, s, mode as usize - 1);
    if plus && n >= cap {
        return None;
    }
    Some((mode, if plus { 1 } else { 2 }))
}

/// The 1.13b strategic screen pixel at the middle of sector s's island map cell (`island::sector_at` gives s back).
pub fn cell_pixel(s: i32) -> (i32, i32) {
    (3 + 31 * (s % 10) + 15, 3 + 23 * (s / 10) + 11)
}

/// Safe sides of sector s for the Workable trees rule (ja1logic ledger.rs `workable`): a side at the map edge, with an
/// owned neighbour, or with its barrier bit (byte 0 bits 1..4 = north, east, south, west) set.
pub fn safe_sides(sector_state: &[u8], s: i32) -> i32 {
    let b0 = |n: i32| if (0..80).contains(&n) { sector_state.get(n as usize * 9).copied().unwrap_or(0) } else { 0 };
    let f = b0(s);
    [(s < 10, s - 10, 0x02u8), (s % 10 == 9, s + 1, 0x04), (s >= 50, s + 10, 0x08), (s % 10 == 0, s - 1, 0x10)]
        .iter()
        .filter(|&&(edge, nb, bit)| edge || b0(nb) & 1 != 0 || f & bit != 0)
        .count() as i32
}

/// The SECTOR plate rows (rule 6) of sector s (0..59): OWNER, TREES, LINK HOME, TAPPERS n / cap (cap = 3 x workable:
/// the map's tapper rule adds 3 while tappers div 3 < workable), GUARDS n / 8 and, for the squad's sector,
/// "n MERCS START HERE" (`draw_figures` draws the TAPPERS / GUARDS rows with their - / + woods; the ENEMY row from
/// the day log: `enemy_row`); `draw_sector_picture` draws the picture.
pub fn sector_rows(sector_state: &[u8], s: i32, cur_sector: u8, squad: i32, connected: &dyn Fn(u8) -> bool) -> Vec<Row> {
    let b = |i: usize| sector_state.get(s as usize * 9 + i).copied().unwrap_or(0) as i32;
    let owned = b(0) & 1 != 0;
    let link = owned && connected(s as u8);
    let mut rows = vec![
        row("OWNER", if owned { "MERCS" } else { "NOT TAKEN" }, Tone::Value),
        row("TREES", format!("{}  ({} WORKABLE, {} OF 4 SIDES SAFE)", b(6), b(7), safe_sides(sector_state, s)), Tone::Value),
        row("LINK HOME", if link { "YES" } else { "NO" }, if link { Tone::Good } else { Tone::Bad }),
        row("TAPPERS", format!("{} / {}", b(3), 3 * b(7)), Tone::Value),
        row("GUARDS", format!("{} / 8", b(4)), if b(4) >= 8 { Tone::Warn } else { Tone::Value }),
    ];
    if cur_sector as i32 == s {
        rows.push(row("SQUAD", format!("{} {} START HERE", squad, if squad == 1 { "MERC" } else { "MERCS" }), Tone::Value));
    }
    rows
}

/// Rule 6 ENEMY row of sector s (0..59): the newest sighting of the day log ("LAST SEEN DAY d hh:mm, n SOLDIERS"),
/// else "NONE SEEN".
pub fn enemy_row(log: &crate::daylog::Log, s: i32) -> Row {
    match log.enemy_seen(s) {
        Some((d, m, n)) => row("ENEMY", format!("LAST SEEN DAY {} {:02}:{:02}, {} {}", d, m / 60, m % 60, n,
                                                if n == 1 { "SOLDIER" } else { "SOLDIERS" }), Tone::Value),
        None => row("ENEMY", "NONE SEEN", Tone::Value),
    }
}

/// Rule 6: the top-left of the SECTOR plate picture (the 224 x 168 overview, centred at the top of the well; mock E).
pub const PICTURE_AT: (i32, i32) = (SECTOR_WELL.0 + (SECTOR_WELL.2 - crate::overview::OV_W) / 2, 18);

/// Rule 6: the view mode 0 overview picture of sector s (0..59) from its TERRAIN.DAT record (static terrain, roofs
/// on, no effects): 224 x 168 pixels in the tileset's palette, and that palette. `items` = the 200 ground item records
/// of the squad's sector (their marks), else None. No soldier is drawn: at the day map no merc stands on a map yet (the
/// sector entry places them at the day start).
pub fn sector_overview(iso: &str, exe: &str, s: i32, items: Option<&[u8]>) -> Result<(Vec<u8>, [u8; 768]), i32> {
    use crate::overview::{OV_H, OV_W};
    use crate::render::{HEIGHT, PITCH};
    if !(0..60).contains(&s) {
        return Err(crate::E_ARG);
    }
    let c = crate::common(iso)?;
    let ts_n = c.tileset(s as usize + 1);
    let (e, ts) = (crate::exe_tables(exe)?, crate::tileset_data(iso, ts_n)?);
    let (pd, fxs) = (crate::panel::panel_data(iso, exe)?, crate::fx_sheets(exe)?);
    let mut tiles = vec![0u8; 3136 * 8];
    c.fill_map(s as usize + 1, &mut tiles);
    let none = vec![0u8; 2400];
    let items = items.filter(|i| i.len() >= 2400).unwrap_or(&none);
    let (soldiers, fx) = (vec![0u8; 48 * 512], vec![0u8; 16 * 18]);
    let w = crate::overview::OverviewIn { sector: s as usize + 1, tiles: &tiles, items, soldiers: &soldiers, fx: &fx, sees_slot: 0, filter: false,
                                          roofs: true, show_all: false };
    let mut bb = vec![0u8; (PITCH * HEIGHT) as usize];
    crate::overview::draw(&mut bb, &ts, &e, &c, &pd.sheet, &fxs, &w);
    let mut pic = Vec::with_capacity((OV_W * OV_H) as usize);
    for y in 0..OV_H {
        let o = ((28 + y) * PITCH + 32) as usize;
        pic.extend_from_slice(&bb[o..o + OV_W as usize]);
    }
    Ok((pic, ts.palette))
}

/// Rule 6: island map cell s (0..59) of the 1.13b strategic picture (31 x 23 at 3 + 31 col, 3 + 23 row) at 4x.
pub fn cell_4x(strategic: &[u8], s: i32) -> Vec<u8> {
    let (x0, y0) = (3 + 31 * (s % 10), 3 + 23 * (s / 10));
    let mut out = Vec::with_capacity(124 * 92);
    for y in 0..92 {
        for x in 0..124 {
            let i = ((y0 + y / 4) * 320 + x0 + x / 4) as usize;
            out.push(strategic.get(i).copied().unwrap_or(0));
        }
    }
    out
}

/// Rule 6: the SECTOR plate picture on the desk `buf` (desk palette `pal`): the overview of an owned sector or of the
/// squad's sector, else (a sector the player has not taken) the island map cell at 4x. `items` = the squad's ground
/// items. A picture that does not load is left out (stderr).
#[allow(clippy::too_many_arguments)]
pub fn draw_sector_picture(buf: &mut [u8], pal: &[u8; 768], iso: &str, exe: &str, s: i32, sector_state: &[u8],
                           cur_sector: u8, items: &[u8], strategic: &[u8]) {
    if !(0..60).contains(&s) {
        return;
    }
    let owned = sector_state.get(s as usize * 9).is_some_and(|b| b & 1 != 0);
    let squad = cur_sector as i32 == s;
    let mut c = Canvas { buf, pitch: SCREEN.0, h: SCREEN.1 };
    if !owned && !squad {
        let cell = cell_4x(strategic, s);
        let x = SECTOR_WELL.0 + (SECTOR_WELL.2 - 124) / 2;
        for y in 0..92 {
            for i in 0..124 {
                c.put(x + i, PICTURE_AT.1 + y, cell[(y * 124 + i) as usize]);
            }
        }
        return;
    }
    match sector_overview(iso, exe, s, squad.then_some(items)) {
        Ok((pic, ppal)) => {
            let mut lut = [0u8; 256];
            for (k, l) in lut.iter_mut().enumerate() {
                *l = nearest(pal, (ppal[3 * k], ppal[3 * k + 1], ppal[3 * k + 2]));
            }
            let (w, h) = (crate::overview::OV_W, crate::overview::OV_H);
            for y in 0..h {
                for x in 0..w {
                    c.put(PICTURE_AT.0 + x, PICTURE_AT.1 + y, lut[pic[(y * w + x) as usize] as usize]);
                }
            }
        }
        Err(e) => crate::elog!("desk overview {} error {}", s + 1, e),
    }
}

/// Rule 12: the SQUAD plate's well (mock E).
pub const SQUAD_WELL: Rect = (664, 319, 290, 155);

/// Rule 12: the top-left of SQUAD place k (0..7): 2 columns x 4 rows, pitch 38 (mock E).
pub fn squad_place(k: usize) -> (i32, i32) {
    (667 + 144 * (k % 2) as i32, 322 + 38 * (k / 2) as i32)
}

/// Rule 12: the text of one SQUAD place for soldier record `r` (512 bytes): the name (card name), "$n / DAY"
/// (salary +0x110) and the duty word (+0x17E, the assignment screen's words; ON DUTY = good). SPEC GAP: rule 12's
/// "contract days left" has no source in JA1 (pay is per day, no contract length field): that row stays empty.
pub fn squad_text(r: &[u8]) -> (String, String, &'static str, Tone) {
    let name = String::from_utf8_lossy(&crate::panel::card_name(r)).into_owned();
    let pay = format!("{} / DAY", money(u16::from_le_bytes([r[0x110], r[0x111]]) as i32, false));
    let duty = r[0x17E] as usize;
    let word = crate::assign::DUTY_NAMES.get(duty).map_or("", |w| std::str::from_utf8(w).unwrap_or(""));
    (name, pay, word, if duty == 0 { Tone::Good } else { Tone::Value })
}

/// Rule 12: the 8 SQUAD places on the desk `buf` (palette `pal`): for each merc of the squad the 1.13b slot portrait
/// + bars (`panel::draw_slot` in a scratch strip, its 48 x 34 face part without the name band, colours from the
/// tileset palette to the desk's nearest), name (font 1, plate title colour), pay and duty; an empty place = disabled
/// wood + "EMPTY". A portrait that does not load is left out (stderr).
pub fn draw_squad(buf: &mut [u8], pal: &[u8; 768], fonts: &[Font; 3], iso: &str, exe: &str, soldiers: &[u8], squad: i32,
                  tileset: u8, faces: &[u8]) {
    let strip = squad_strip(iso, exe, soldiers, squad, tileset, faces);
    let m = Materials::of(pal);
    let mut c = Canvas { buf, pitch: SCREEN.0, h: SCREEN.1 };
    let (head, dis) = (nearest(pal, HEAD), nearest(pal, WOOD_DIS_INK));
    m.well(&mut c, SQUAD_WELL.0, SQUAD_WELL.1, SQUAD_WELL.2, SQUAD_WELL.3);
    for k in 0..8usize {
        let (x, y) = squad_place(k);
        if (k as i32) < squad && soldiers.len() >= (k + 1) * 512 {
            match &strip {
                Ok((pic, ppal)) => {
                    let mut lut = [0u8; 256];
                    for (i, l) in lut.iter_mut().enumerate() {
                        *l = nearest(pal, (ppal[3 * i], ppal[3 * i + 1], ppal[3 * i + 2]));
                    }
                    let (bx, by) = (if k < 4 { 0 } else { 272 }, 14 + 42 * (k as i32 % 4));
                    for yy in 0..34 {
                        for xx in 0..48 {
                            c.put(x + xx, y + yy, lut[pic[((by + yy) * 320 + bx + xx) as usize] as usize]);
                        }
                    }
                }
                Err(e) => crate::elog!("desk squad portrait error {}", e),
            }
            let (name, pay, word, tone) = squad_text(&soldiers[k * 512..(k + 1) * 512]);
            c.text(&fonts[1], &name, x + 52, y + 1, head, 0, false);
            c.text(&fonts[0], &pay, x + 52, y + 12, nearest(pal, VALUE), 0, true);
            c.text(&fonts[0], word, x + 52, y + 30, tone_colour(pal, tone), 0, true);
        } else {
            m.wood(&mut c, x, y, 48, 34, Wood::Disabled);
            c.text(&fonts[0], "EMPTY", x + 52, y + 15, dis, 0, true);
        }
    }
}

/// The 1.13b strip (320 x 200, tileset palette) with the slots of the squad's mercs drawn, and that palette.
fn squad_strip(iso: &str, exe: &str, soldiers: &[u8], squad: i32, tileset: u8, faces: &[u8]) -> Result<(Vec<u8>, [u8; 768]), i32> {
    let (c, d) = (crate::common(iso)?, crate::panel::panel_data(iso, exe)?);
    let ts = crate::tileset_data(iso, tileset.min(9))?;
    let mut so = soldiers.to_vec();
    if so.len() < 48 * 512 || faces.len() < 8 * 1024 {
        return Err(crate::E_ARG);
    }
    let mut pic = vec![0u8; 320 * 200];
    let mut table0 = c.remap[0];
    let mut p = crate::panel::Painter { d: &d, buf: &mut pic, table0: &mut table0, table29: crate::panel::table29(&c) };
    for k in 0..squad.clamp(0, 8) as u8 {
        let env = crate::panel::SlotEnv { slot: k, selected: 0xFF, combat: 0, opt_onscreen: 0, speaker: 0xFF, hover: 0xFF,
                                          ap_warned: [0; 8], faces, tileset: &ts };
        crate::panel::draw_slot(&mut p, &env, &mut so);
    }
    Ok((pic, ts.palette))
}

/// Rule 13 line under START THE DAY.
pub fn start_line(acc: &[u8]) -> String {
    format!("NET {}    AFTER DAY {}", money(acc32(acc, 0x2C), false), money(acc32(acc, 0x28), false))
}

/// The world numbers the plates read.
pub struct Figures<'a> {
    pub acc: &'a [u8],
    pub sector_state: &'a [u8],
    pub plants: &'a [u8],
    /// The tree price stage (story byte 0x27, docs/story_map.md).
    pub price_stage: u8,
    pub day: i32,
    pub difficulty: u8,
    /// The wage box is pressed: RAISE lit.
    pub raise_lit: bool,
    /// The SECTOR plate's sector 0..59 (None: no rows), the squad's sector and size.
    pub sector: Option<i32>,
    pub cur_sector: u8,
    pub squad: i32,
    /// The first day (no start sector yet, mercs on duty: `Desk::open`): SQUAD STARTS HERE in place of the SQUAD row.
    pub first_day: bool,
    /// Rule 10: the DAY LOG (lines, LAST 3 DAYS, the last 3 prices).
    pub log: &'a crate::daylog::Log,
}

pub fn tone_colour(pal: &[u8; 768], t: Tone) -> u8 {
    nearest(pal, match t {
        Tone::Label => LABEL,
        Tone::Value => VALUE,
        Tone::Key => KEY,
        Tone::Good => GOOD,
        Tone::Bad => BAD,
        Tone::Warn => WARN,
        Tone::Arrow => crate::guardwin::ARROW,
    })
}

/// Rule 13: the status line (tool row, x STATUS_X .. the map plate's right edge) holds the message of the map's
/// message box in place of the 1.13b popup: upper case, the small font, in up to 2 rows of 8 px; a word that does
/// not fit in row 2 is cut.
pub fn status_rows(f: &Font, text: &str) -> Vec<String> {
    let width = MAP_PLATE.0 + MAP_PLATE.2 - STATUS_X;
    let mut rows: Vec<String> = vec![String::new()];
    for word in text.split(|c: char| c.is_whitespace() || c == '|').filter(|w| !w.is_empty()) {
        let word = word.to_ascii_uppercase();
        let last = rows.last_mut().expect("one row");
        let joined = if last.is_empty() { word.clone() } else { format!("{} {}", last, word) };
        if text_width0(f, &joined) <= width {
            *last = joined;
        } else if rows.len() < 2 {
            rows.push(word);
        } else {
            break;
        }
    }
    rows.retain(|r| !r.is_empty());
    rows
}

/// Rule 13: draws the status line rows of `text` (value colour; 1 row = centred on the tool row) on the canvas
/// picture of `on_ground` (`cw` x `ch`, the desk at `at`): the status line lies on the ground, which `on_ground` makes.
pub fn draw_status(buf: &mut [u8], cw: i32, ch: i32, at: (i32, i32), pal: &[u8; 768], fonts: &[Font; 3], text: &str) {
    let mut c = Canvas { buf, pitch: cw, h: ch };
    let rows = status_rows(&fonts[0], text);
    let y0 = if rows.len() == 1 { 308 } else { 304 };
    for (k, r) in rows.iter().enumerate() {
        c.text(&fonts[0], r, at.0 + STATUS_X, at.1 + y0 + 8 * k as i32, nearest(pal, VALUE), 0, true);
    }
}

/// Rows at 9 px pitch from (x, y): label in LABEL left, value right-aligned to `xr` (small font).
pub fn draw_rows(c: &mut Canvas, f: &Font, pal: &[u8; 768], rows: &[Row], x: i32, xr: i32, y: &[i32]) {
    let label = nearest(pal, LABEL);
    for (r, &ry) in rows.iter().zip(y) {
        c.text(f, &r.label, x, ry, label, 0, true);
        c.text(f, &r.value, xr - text_width0(f, &r.value), ry, tone_colour(pal, r.tone), 0, true);
    }
}

/// Part 3: the BUDGET and ISLAND wells with their rows and the START bar line (mock E row places).
pub fn draw_figures(buf: &mut [u8], pal: &[u8; 768], fonts: &[Font; 3], fig: &Figures, connected: &dyn Fn(u8) -> bool) {
    let m = Materials::of(pal);
    let mut c = Canvas { buf, pitch: SCREEN.0, h: SCREEN.1 };
    for r in [BUDGET_WELL, ISLAND_WELL, DAYLOG_WELL] {
        m.well(&mut c, r.0, r.1, r.2, r.3);
    }
    for (i, (when, text, tone)) in day_log_lines(fig.log).iter().enumerate() {
        let y = 474 + 9 * i as i32;
        c.text(&fonts[0], when, 11, y, nearest(pal, LABEL), 0, true);
        c.text(&fonts[0], text, 62, y, tone_colour(pal, *tone), 0, true);
    }
    let (rows, after, lasts) = budget(fig.acc);
    draw_rows(&mut c, &fonts[0], pal, &rows, 11, 195, &[343, 352, 361, 370, 383, 392]);
    c.text(&fonts[0], "BALANCE AFTER DAY", 11, 405, nearest(pal, LABEL), 0, true);
    let a = money(after, false);
    c.text(&fonts[2], &a, 195 - text_width(&fonts[2], &a), 413, nearest(pal, if after < 0 { BAD } else { KEY }), 0, false);
    draw_rows(&mut c, &fonts[0], pal, &[last_days_row(fig.log), lasts], 11, 195, &[429, 438]);
    let isl = island(fig.acc, fig.sector_state, fig.plants, fig.day, connected);
    draw_rows(&mut c, &fonts[0], pal, &isl, 437, 645, &[474, 483, 492, 501, 510, 519]);
    let (mut rows, lines, warn) = trees(fig.acc, fig.price_stage, fig.plants, connected);
    rows[1].value = trend_with_prices(&rows[1].value, fig.log);
    draw_rows(&mut c, &fonts[0], pal, &rows[..2], 439, 645, &[343, 352]);
    draw_rows(&mut c, &fonts[0], pal, &rows[2..], 439, 645, &[365, 374]);
    let (bad, label, value) = (nearest(pal, BAD), nearest(pal, LABEL), nearest(pal, VALUE));
    if warn.is_some() {
        let r = PLANTS_BLOCK;
        c.frame_out(r.0 + 1, r.1 + 1, r.2 - 2, r.3 - 2, bad);
    }
    for (i, l) in lines.iter().enumerate() {
        let y = 389 + 10 * i as i32;
        let red = warn.is_some() && l.linked && l.word == "FULL";
        let ink = if red { bad } else if l.linked { value } else { label };
        c.text(&fonts[1], &format!("PLANT {}", l.sector), 439, y - 1, if l.linked { value } else { label }, 0, false);
        c.text(&fonts[0], &format!("{} / {}", l.used, l.cap), 520, y, ink, 0, true);
        let wx = 643 - text_width(&fonts[0], l.word);
        c.text(&fonts[0], l.word, wx, y, ink, 0, true);
    }
    if let Some(w) = &warn {
        c.text(&fonts[0], w, 439, 431, bad, 0, true);
    }
    let wage = money(acc32(fig.acc, 0x54), false);
    c.text(&fonts[0], "WAGE PER DAY", 217, 343, label, 0, true);
    c.text(&fonts[0], &wage, 300, 343, nearest(pal, KEY), 0, true);
    m.wood_label(&mut c, fonts, RAISE, if fig.raise_lit { Wood::Lit } else { Wood::Normal }, "RAISE", 0);
    let (nrows, quit) = natives(fig.acc, fig.difficulty);
    draw_rows(&mut c, &fonts[0], pal, &nrows[..3], 217, 423, &[359, 368, 377]);
    draw_rows(&mut c, &fonts[0], pal, &nrows[3..], 217, 423, &[390, 399, 408, 417, 426]);
    c.text(&fonts[0], &quit.label, 217, 437, tone_colour(pal, quit.tone), 0, true);
    m.well(&mut c, SECTOR_WELL.0, SECTOR_WELL.1, SECTOR_WELL.2, SECTOR_WELL.3);
    if let Some(sec) = fig.sector.filter(|s| (0..60).contains(s)) {
        let rows = sector_rows(fig.sector_state, sec, fig.cur_sector, fig.squad, connected);
        let ys = [192, 201, 219, 236, 254, 274];
        let value = nearest(pal, VALUE);
        for (i, (r, &y)) in rows.iter().zip(&ys).enumerate() {
            c.text(&fonts[0], &r.label, 670, y, label, 0, true);
            if i == 3 || i == 4 {
                // Rule 6: TAPPERS - n / cap + and GUARDS - n / 8 + (+ disabled at the cap; "FULL" at the right edge).
                let k = i - 3;
                let (n, cap) = count_of(fig.sector_state, sec, k);
                m.wood_label(&mut c, fonts, count_button(k, false), Wood::Normal, "-", 0);
                c.text(&fonts[0], &format!("{} / {}", n, cap), 784, y, nearest(pal, KEY), 0, true);
                m.wood_label(&mut c, fonts, count_button(k, true), if n >= cap { Wood::Disabled } else { Wood::Normal }, "+", 0);
                if n >= cap && cap > 0 {
                    let warn = nearest(pal, WARN);
                    c.text(&fonts[0], "FULL", 948 - text_width0(&fonts[0], "FULL"), y, warn, 0, true);
                }
                continue;
            }
            let tone = if r.tone == Tone::Value { value } else { tone_colour(pal, r.tone) };
            c.text(&fonts[0], &r.value, 748, y, tone, 0, true);
        }
        let e = enemy_row(fig.log, sec);
        c.text(&fonts[0], &e.label, 670, 210, label, 0, true);
        c.text(&fonts[0], &e.value, 748, 210, value, 0, true);
        if fig.first_day {
            m.wood_label(&mut c, fonts, STARTS, Wood::Normal, "SQUAD STARTS HERE", 0);
        }
    }
    c.text(&fonts[0], &start_line(fig.acc), 702, 507, m.wood[3], m.wood[2], true);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A test palette that holds every rule colour exactly at entries 200..216, the rest a grey ramp.
    fn pal() -> [u8; 768] {
        let mut p = [0u8; 768];
        for k in 0..256 {
            p[3 * k..3 * k + 3].copy_from_slice(&[k as u8; 3]);
        }
        let all = [GROUND[0], GROUND[1], GROUND[2], GROUND[3], PLATE[0], PLATE[1], PLATE[2], PLATE[3], PLATE_HI,
                   WOOD_FILL, WOOD_HI, WOOD_LO, WOOD_INK, WOOD_LIT_FRAME, WOOD_LIT_INK, WOOD_DIS_FILL, WOOD_DIS_INK];
        for (i, c) in all.iter().enumerate() {
            let k = 200 + i;
            p[3 * k..3 * k + 3].copy_from_slice(&[c.0, c.1, c.2]);
        }
        p
    }

    #[test]
    fn nearest_finds_the_exact_entry() {
        let p = pal();
        assert_eq!(nearest(&p, GROUND[0]), 200);
        assert_eq!(nearest(&p, WOOD_DIS_INK), 216);
        // PLATE_LO = GROUND[2] (the same retail colour): the first entry with it.
        assert_eq!(nearest(&p, PLATE_LO), 202);
        // A pure grey goes to the ramp.
        assert_eq!(nearest(&p, (0x80, 0x80, 0x80)), 0x80);
    }

    #[test]
    fn mottle_keeps_the_weights_and_the_seed() {
        let m = mottle(320, 200, &GROUND_W, 7, GROUND_CELL);
        assert_eq!(m.len(), 320 * 200);
        let mut n = [0usize; 4];
        for &k in &m {
            n[k as usize] += 1;
        }
        let pc: Vec<i64> = n.iter().map(|&x| (x * 100 / m.len()) as i64).collect();
        // The mix of 4 grid points pulls the value to the middle (as in the mock builder), so colour 0 gets more than
        // its weight and the darkest colour 3 shows only as rare specks; the order stays.
        assert!(pc[0] > pc[1] && pc[1] > pc[2] && pc[2] > 0 && n[3] > 0, "{:?} {:?}", pc, n);
        assert!((50..=75).contains(&pc[0]), "{:?}", pc);
        assert_eq!(m, mottle(320, 200, &GROUND_W, 7, GROUND_CELL), "same seed, same ground");
        assert_ne!(m, mottle(320, 200, &GROUND_W, 8, GROUND_CELL), "other seed, other ground");
        // No repeat: the left and right halves differ.
        let half = |x0: usize| (0..200).flat_map(|y| m[y * 320 + x0..y * 320 + x0 + 160].to_vec()).collect::<Vec<u8>>();
        assert_ne!(half(0), half(160));
        // Blotches, not salt: most pixels have the colour of their right neighbour.
        let same = (0..200).flat_map(|y| (0..319).map(move |x| (y, x))).filter(|&(y, x)| m[y * 320 + x] == m[y * 320 + x + 1]).count();
        assert!(same * 100 / (200 * 319) >= 50, "{}", same * 100 / (200 * 319));
        assert!(mottle(0, 5, &GROUND_W, 1, 7).is_empty());
    }

    #[test]
    fn plate_well_and_wood_put_the_rule_colours() {
        let p = pal();
        let m = Materials::of(&p);
        let mut buf = vec![0u8; 64 * 40];
        let mut c = Canvas { buf: &mut buf, pitch: 64, h: 40 };
        m.plate(&mut c, 2, 2, 30, 20, 1);
        let at = |c: &Canvas, x: i32, y: i32| c.buf[(y * c.pitch + x) as usize];
        assert_eq!(at(&c, 2, 2), m.plate_hi);
        assert_eq!(at(&c, 2, 21), m.plate_hi, "left line is light");
        assert_eq!(at(&c, 31, 21), m.plate_lo, "bottom right is dark");
        assert_eq!(at(&c, 31, 3), m.plate_lo);
        assert_eq!(at(&c, 1, 1), m.outline);
        assert_eq!(at(&c, 32, 22), m.outline);
        assert!(m.plate.contains(&at(&c, 10, 10)));
        m.well(&mut c, 40, 2, 10, 10);
        assert_eq!((at(&c, 40, 2), at(&c, 49, 11), at(&c, 45, 6)), (m.plate_lo, m.plate_hi, m.well_fill));
        assert_eq!(m.wood(&mut c, 0, 26, 20, 10, Wood::Normal), m.wood[3]);
        assert_eq!((at(&c, 0, 26), at(&c, 19, 35), at(&c, 5, 30)), (m.wood[1], m.wood[2], m.wood[0]));
        assert_eq!(m.wood(&mut c, 22, 26, 20, 10, Wood::Lit), m.wood_lit[1]);
        // Lit: the normal face, the gold frame 1 px outside it.
        assert_eq!((at(&c, 22, 26), at(&c, 41, 35), at(&c, 30, 30)), (m.wood[1], m.wood[2], m.wood[0]));
        assert_eq!((at(&c, 21, 25), at(&c, 42, 36)), (m.wood_lit[0], m.wood_lit[0]));
        assert_eq!(m.wood(&mut c, 44, 26, 20, 10, Wood::Disabled), m.wood_dis[1]);
        assert_eq!((at(&c, 44, 26), at(&c, 63, 35), at(&c, 50, 30)), (m.wood[2], m.wood[2], m.wood_dis[0]));
        // Clip: a plate past the edge writes nothing outside the buffer.
        m.plate(&mut c, 50, 30, 40, 40, 2);
        m.ground(&mut c);
        assert!(c.buf.iter().all(|k| m.ground.contains(k)));
    }

    fn inside(a: Rect, b: Rect) -> bool {
        a.0 >= b.0 && a.1 >= b.1 && a.0 + a.2 <= b.0 + b.2 && a.1 + a.3 <= b.1 + b.3
    }
    fn apart(a: Rect, b: Rect) -> bool {
        // With the 1 px outline outside each plate: at least 1 px of ground between two plates' outlines may be 0.
        a.0 + a.2 < b.0 || b.0 + b.2 < a.0 || a.1 + a.3 < b.1 || b.1 + b.3 < a.1
    }

    #[test]
    fn layout_fits_and_plates_do_not_overlap() {
        let all = (1, 1, SCREEN.0 - 2, SCREEN.1 - 2);
        for (i, a) in PLATES.iter().enumerate() {
            assert!(inside(*a, all), "plate {} {:?} with its outline is on the screen", i, a);
            for b in &PLATES[i + 1..] {
                assert!(apart(*a, *b), "{:?} {:?}", a, b);
            }
        }
        assert!(inside(MAP_WELL, MAP_PLATE) && inside(NATIVES_WELL, NATIVES_PLATE) && inside(TREES_WELL, NATIVES_PLATE));
        assert!(apart(NATIVES_WELL, TREES_WELL));
        // The island map (320 x 142 game px of the strategic screen) at 2x fits in its well.
        assert!(inside((MAP_AT.0, MAP_AT.1, 640, 284), MAP_WELL));
        for k in 0..4 {
            let t = tool_rect(k);
            assert!(t.0 + t.2 < STATUS_X && t.1 > MAP_PLATE.1 + MAP_PLATE.3 && t.1 + t.3 < BUDGET_PLATE.1, "{:?}", t);
        }
        assert!(inside(START_BAR, all) && apart(START_BAR, SQUAD_PLATE));
    }

    #[test]
    fn frame_lights_one_tool() {
        let p = pal();
        let m = Materials::of(&p);
        let mut buf = vec![0u8; (SCREEN.0 * SCREEN.1) as usize];
        let mut c = Canvas { buf: &mut buf, pitch: SCREEN.0, h: SCREEN.1 };
        draw_frame(&m, &mut c, 1);
        let at = |c: &Canvas, x: i32, y: i32| c.buf[(y * c.pitch + x) as usize];
        let lit = |c: &Canvas, k: usize| at(c, tool_rect(k).0 - 1, tool_rect(k).1 - 1) == m.wood_lit[0];
        assert_eq!((0..4).map(|k| lit(&c, k)).collect::<Vec<_>>(), [false, true, false, false]);
        assert_eq!(at(&c, START_BAR.0 - 1, START_BAR.1 - 1), m.wood_lit[0]);
        assert_eq!(at(&c, MAP_WELL.0 + 10, MAP_WELL.1 + 10), m.well_fill);
        assert_eq!(at(&c, MAP_PLATE.0 - 1, MAP_PLATE.1 - 1), m.outline);
        assert!(m.ground.contains(&at(&c, 206, 300)), "ground between the plates");
    }


    /// Fonts whose glyphs are full blocks of 0xFF (w 4, h 5) with a 0xFE last row: text shows as boxes.
    fn test_fonts() -> [Font; 3] {
        static W: [u8; 131] = [4; 131];
        std::array::from_fn(|_| {
            let mut sheet = vec![0xFFu8; 4 * 131 * 5];
            sheet[4 * 131 * 4..].fill(0xFE);
            Font { sheet, pitch: 4 * 131, height: 5, widths: &W }
        })
    }

    #[test]
    fn status_rows_wrap_into_two_and_cut() {
        let f = test_fonts();
        // 4 px per glyph: 444 px = 111 glyphs per row.
        assert_eq!(status_rows(&f[0], "Starting sector not specified!"), vec!["STARTING SECTOR NOT SPECIFIED!"]);
        let long: String = (0..60).map(|k| format!("w{:02}", k)).collect::<Vec<_>>().join(" ");
        let r = status_rows(&f[0], &long);
        assert_eq!(r.len(), 2, "{:?}", r);
        // 28 words of 3 glyphs + 27 spaces = 111 glyphs fill a row exactly; the rest is cut after row 2.
        assert_eq!(r[0].split(' ').count(), 28);
        assert_eq!(r[1].split(' ').count(), 28);
        assert!(r.iter().all(|x| text_width0(&f[0], x) <= MAP_PLATE.0 + MAP_PLATE.2 - STATUS_X));
        assert!(long.to_ascii_uppercase().starts_with(&r.join(" ")));
        assert_eq!(status_rows(&f[0], "a|b"), vec!["A B"]);
        assert!(status_rows(&f[0], "  ").is_empty());
    }

    #[test]
    fn text_draws_fg_and_shadow() {
        let f = test_fonts();
        let mut buf = vec![0u8; 40 * 10];
        let mut c = Canvas { buf: &mut buf, pitch: 40, h: 10 };
        assert_eq!(c.text(&f[1], "ab\u{1}c", 2, 1, 7, 9, false), 14, "3 glyphs, the byte 1 is skipped");
        assert_eq!((c.buf[40 + 2], c.buf[4 * 40 + 13], c.buf[5 * 40 + 2], c.buf[40 + 14]), (7, 7, 9, 0));
        assert_eq!(c.text(&f[0], "a", 20, 1, 5, 0, true), 24);
        assert_eq!((c.buf[20], c.buf[3 * 40 + 20], c.buf[4 * 40 + 20]), (5, 5, 0), "font 0: one row up, no shadow");
        assert_eq!(text_width(&f[2], "TREES"), 20);
    }

    #[test]
    fn compose_puts_the_map_at_2x() {
        let p = pal();
        let mut st = vec![0u8; 320 * 200];
        st[5 * 320 + 7] = 99;
        st[141 * 320 + 319] = 98;
        st[150 * 320 + 10] = 97; // the panel below the map does not come
        let c = compose(&st, &p, &test_fonts(), 0, Some(49), 4);
        assert_eq!(titles(None, 0)[5].0, "SECTOR");
        assert_eq!((titles(Some(49), 4)[5].0.as_str(), titles(Some(49), 4)[6].0.as_str()), ("SECTOR 49", "SQUAD   4 OF 8"));
        let at = |x: i32, y: i32| c[(y * SCREEN.0 + x) as usize];
        assert_eq!((at(8 + 14, 8 + 10), at(8 + 15, 8 + 11), at(8 + 13, 8 + 10)), (99, 99, 0));
        assert_eq!((at(8 + 638, 8 + 282), at(8 + 639, 8 + 283)), (98, 98));
        assert!(!c.contains(&97));
    }


    #[test]
    fn desk_hit_maps_the_map_tools_and_start() {
        assert_eq!(hit(8, 8), Hit::Map(0, 0));
        assert_eq!(hit(8 + 639, 8 + 283), Hit::Map(319, 141));
        assert_eq!(hit(8 + 640, 8), Hit::Off);
        assert_eq!(hit(4, 303), Hit::Tool(0));
        assert_eq!(hit(4 + 150 + 47, 318), Hit::Tool(3));
        assert_eq!(hit(4 + 48, 310), Hit::Off, "gap between tools");
        assert_eq!(hit(700, 500), Hit::Start);
        assert_eq!(hit(800, 100), Hit::Off);
        assert_eq!(hit(906, 306), Hit::Assign);
        assert_eq!(hit(953, 316), Hit::Assign);
        assert_eq!(hit(905, 306), Hit::Off);
        assert_eq!(frame_pixel(930, 311), Some(ASSIGN_PIXEL));
        assert_eq!(frame_pixel(700, 500), Some(START_PIXEL));
        assert_eq!(frame_pixel(800, 100), Some(OFF_PIXEL));
        assert_eq!(frame_pixel(-5, 2000), Some(OFF_PIXEL));
        assert_eq!(crate::island::sector_at(OFF_PIXEL.0, OFF_PIXEL.1), -1);
        assert_eq!(frame_pixel(8 + 2 * 100 + 1, 8 + 2 * 50 + 1), Some((100, 50)));
        // canvas_pixel goes back to the same 1.13b pixel.
        for (x, y) in [(0, 0), (100, 50), (319, 141), START_PIXEL, ASSIGN_PIXEL] {
            let (cx, cy) = canvas_pixel(x, y);
            assert_eq!(frame_pixel(cx, cy), Some((x, y)));
        }
        assert_eq!(canvas_pixel(10, 190), (480, 270));
        assert!(fits((960, 540)) && !fits((959, 540)) && !fits((960, 539)));
    }

    #[test]
    fn desk_tools_keys_and_first_day() {
        let mut d = Desk::open(0xFF, 3);
        assert_eq!((d.tool, d.map_mode()), (1, Some(0)), "first day: SQUAD lit");
        assert!(!d.follow(0xFF));
        assert!(d.follow(12) && d.tool == 0 && d.map_mode().is_none(), "start sector set: back to SELECT");
        assert!(!d.follow(12));
        assert_eq!(Desk::open(0xFF, 0).tool, 0, "no merc on duty: SELECT");
        assert_eq!(Desk::open(4, 3).tool, 0);
        let mut d = Desk::open(4, 3);
        assert!(d.key(b'3') && d.map_mode() == Some(2));
        assert!(d.key(b'2') && d.map_mode() == Some(1));
        assert!(d.key(b'1') && d.map_mode() == Some(0));
        assert!(d.key(27) && d.map_mode().is_none());
        assert!(!d.key(b'4') && !d.key(b'M') && !d.key(13));
    }

    #[test]
    fn desk_press_selects_or_passes() {
        let mut d = Desk::open(4, 3);
        // SELECT: a map press picks the sector (sector 12 = row 1, column 2) and the map code does not see it.
        let (x, y) = canvas_pixel(3 + 31 * 2 + 5, 3 + 23 + 5);
        assert_eq!(d.press(x, y, true), Press::Select);
        assert_eq!(d.selected, Some(12));
        assert_eq!(d.press(x, y, false), Press::Select, "right press: no pick, still not the map's");
        assert_eq!(d.press(4 + 100, 305, true), Press::Tool);
        assert_eq!(d.tool, 2);
        assert_eq!(d.press(4 + 50, 305, false), Press::Nothing, "right press on a tool");
        assert_eq!(d.tool, 2);
        assert_eq!(d.press(x, y, true), Press::Pass, "TAPPERS: the map click");
        assert_eq!(d.press(700, 500, true), Press::Pass, "START bar");
        assert_eq!(d.press(930, 311, true), Press::Pass, "ASSIGN");
        assert_eq!(d.press(930, 311, false), Press::Nothing, "right press on ASSIGN");
        assert_eq!(d.press(800, 100, true), Press::Nothing);
    }

    #[test]
    fn mark_sector_frames_the_cell() {
        let p = pal();
        let mut b = vec![0u8; (SCREEN.0 * SCREEN.1) as usize];
        mark_sector(&mut b, &p, 12);
        let at = |x: i32, y: i32| b[(y * SCREEN.0 + x) as usize];
        let (x, y) = (MAP_AT.0 + 2 * (3 + 62), MAP_AT.1 + 2 * (3 + 23));
        assert_eq!(at(x, y), 255);
        assert_eq!(at(x + 61, y + 45), 255);
        assert_eq!(at(x + 1, y + 1), 0);
        assert_eq!(b.iter().filter(|&&v| v == 255).count(), 2 * 62 + 2 * 44);
        mark_sector(&mut b, &p, 60);
        assert_eq!(b.iter().filter(|&&v| v == 255).count(), 2 * 62 + 2 * 44);
    }

    #[test]
    fn on_ground_centres_the_desk_without_a_seam() {
        let p = pal();
        let fonts = test_fonts();
        let desk = compose(&vec![1u8; 320 * 200], &p, &fonts, 0, None, 0);
        let (big, (ox, oy)) = on_ground(&desk, &p, 960, 600);
        assert_eq!((big.len(), ox, oy), (960 * 600, 0, 30));
        let m = Materials::of(&p);
        let mut g = vec![0u8; 960 * 600];
        m.ground(&mut Canvas { buf: &mut g, pitch: 960, h: 600 });
        // Ground between the plates = the canvas ground; a plate pixel and a map pixel = the desk's.
        let at = |b: &[u8], x: i32, y: i32, w: i32| b[(y * w + x) as usize];
        assert_eq!(at(&big, 300, 30 + 320, 960), at(&g, 300, 30 + 320, 960));
        assert_eq!(at(&big, 0, 0, 960), at(&g, 0, 0, 960));
        assert_eq!(at(&big, 100, 30 + 400, 960), at(&desk, 100, 400, 960));
        assert_eq!(at(&big, 20, 30 + 20, 960), 1, "map pixel");
        let (same, _) = on_ground(&desk, &p, 960, 540);
        assert_eq!(same.len(), 960 * 540);
    }
    fn acc_with(v: &[(usize, i32)]) -> Vec<u8> {
        let mut a = vec![0u8; 0xA8];
        for &(o, x) in v {
            a[o..o + 4].copy_from_slice(&x.to_le_bytes());
        }
        a
    }

    #[test]
    fn budget_rows_read_the_day_accounts() {
        // 3 trees x $300, squad of 4 pays $200, 12 tappers + 8 guards at $35, balance $13120.
        let a = acc_with(&[(0x1C, 3), (0x10, 300), (0x20, 900), (0x08, 4), (0x38, 200), (0x54, 35), (0x40, 12),
                           (0x44, 8), (0x58, 420), (0x5C, 280), (0x2C, 0), (0x24, 13120), (0x28, 13120)]);
        let (rows, after, lasts) = budget(&a);
        let v: Vec<(&str, &str)> = rows.iter().map(|r| (r.label.as_str(), r.value.as_str())).collect();
        assert_eq!(v, [("3 TREES X $300", "+$900"), ("SQUAD PAY (4)", "-$200"), ("TAPPERS 12 X $35", "-$420"),
                       ("GUARDS 8 X $35", "-$280"), ("NET TODAY", "$0"), ("BALANCE NOW", "$13120")]);
        assert_eq!(rows[0].tone, Tone::Good);
        assert_eq!(rows[1].tone, Tone::Bad);
        assert_eq!(after, 13120);
        assert_eq!(lasts, row("MONEY LASTS", "NET IS ZERO", Tone::Warn));
        assert_eq!(start_line(&a), "NET $0    AFTER DAY $13120");
        // One tree, nothing paid: singular word, zero costs in the value colour.
        let (rows, _, _) = budget(&acc_with(&[(0x1C, 1), (0x10, 250), (0x20, 250)]));
        assert_eq!(rows[0].label, "1 TREE X $250");
        assert_eq!(rows[1].tone, Tone::Value);
    }

    #[test]
    fn money_lasts_edges() {
        assert_eq!(money_lasts(1000, 10).value, "NET IS UP");
        assert_eq!(money_lasts(1000, 0).value, "NET IS ZERO");
        assert_eq!(money_lasts(1000, -100), row("MONEY LASTS", "10 DAYS", Tone::Warn));
        assert_eq!(money_lasts(299, -100), row("MONEY LASTS", "2 DAYS", Tone::Bad));
        assert_eq!(money_lasts(100, -100).value, "1 DAY");
        assert_eq!(money_lasts(-50, -100).value, "0 DAYS");
        assert_eq!(money(i32::MIN, false), "-$2147483648");
        assert_eq!(money(5, true), "+$5");
        assert_eq!(money(-5, true), "-$5");
    }

    #[test]
    fn island_rows_count_sectors_guards_and_plants() {
        let mut st = vec![0u8; 80 * 9];
        for s in [59usize, 49, 27] {
            st[s * 9] = 1; // owned
        }
        st[49 * 9 + 5] = 3;
        st[10 * 9 + 5] = 2; // guards on the way to a sector not owned count too
        let a = acc_with(&[(0x74, 3), (0x78, 2), (0x7C, 1), (0x88, 2)]);
        let mut plants = vec![0u8; 48];
        for (k, (sec, state)) in [(59u8, 2u8), (27, 2), (49, 1), (0xFF, 2)].iter().enumerate() {
            plants[k * 12 + 4] = *sec;
            plants[k * 12 + 8] = *state;
        }
        // 27 owned but not linked home.
        let linked = |c: u8| c == 59 || c == 49;
        let r = island(&a, &st, &plants, 3, &linked);
        let v: Vec<(&str, &str)> = r.iter().map(|r| (r.label.as_str(), r.value.as_str())).collect();
        assert_eq!(v, [("SECTORS OWNED", "3 / 60"), ("GAINED / LOST", "2 / 1"), ("LINKED HOME", "2"),
                       ("GUARDS ON THE WAY", "5"), ("PLANTS LINKED", "1 / 2"), ("DAY", "3")]);
    }

    #[test]
    fn price_trend_follows_story_stage_3() {
        assert_eq!(price_trend(0, 50, 300), "STEADY");
        // t = 50 / 10 x 20 + 300 = 400.
        assert_eq!(price_trend(3, 50, 300), "UP");
        assert_eq!(price_trend(3, 50, 420), "DOWN");
        assert_eq!(price_trend(3, 59, 400), "STEADY");
        assert_eq!(price_trend(4, 50, 300), "STEADY");
    }

    fn plants_of(e: &[(i32, u8, u8)]) -> Vec<u8> {
        let mut p = vec![0u8; 48];
        for (k, &(cap, sec, state)) in e.iter().enumerate() {
            p[k * 12..k * 12 + 4].copy_from_slice(&cap.to_le_bytes());
            p[k * 12 + 4] = sec;
            p[k * 12 + 8] = state;
        }
        p
    }

    #[test]
    fn trees_fill_linked_plants_in_order_and_warn_by_the_guide_rule() {
        // Tapped 4, cap 3 (plant 60 only linked): 12 tappers -> q 4 > 3 -> warning, 3 tappers idle.
        let a = acc_with(&[(0x10, 300), (0x1C, 4), (0x18, 4), (0x14, 3), (0x40, 12), (0x84, 3)]);
        let p = plants_of(&[(3, 59, 2), (3, 26, 2), (3, 53, 1), (3, 30, 0)]);
        let linked = |c: u8| c == 59 || c == 53;
        let (rows, lines, warn) = trees(&a, 0, &p, &linked);
        let v: Vec<(&str, &str)> = rows.iter().map(|r| (r.label.as_str(), r.value.as_str())).collect();
        assert_eq!(v, [("PRICE PER TREE", "$300"), ("PRICE TREND", "STEADY"), ("TREES OWNED / WORKABLE", "4 / 3"),
                       ("TAPPERS 12 = TREES", "4")]);
        let w: Vec<(i32, i32, &str)> = lines.iter().map(|l| (l.sector, l.used, l.word)).collect();
        // 54 is linked home but its state is 1: not linked.
        assert_eq!(w, [(60, 3, "FULL"), (27, 0, "NOT LINKED"), (54, 0, "NOT LINKED"), (31, 0, "NOT LINKED")]);
        assert_eq!(warn.as_deref(), Some("PLANTS TAKE 3 OF 4: 3 TAPPERS IDLE"));
        // q = cap: no warning; part use reads LINKED.
        let a = acc_with(&[(0x1C, 2), (0x40, 9), (0x84, 3)]);
        let (_, lines, warn) = trees(&a, 0, &p, &linked);
        assert_eq!(warn, None);
        assert_eq!((lines[0].used, lines[0].word), (2, "LINKED"));
        // A plant sector outside 0..59 has no line (entries 3 and 4 stay sector 0).
        let (_, lines, _) = trees(&a, 0, &plants_of(&[(3, 60, 2), (3, 59, 2)]), &|_| true);
        assert_eq!(lines.iter().map(|l| l.sector).collect::<Vec<_>>(), [60, 1, 1]);
    }

    extern "C" {
        fn ja1_worker_pool(w: *mut crate::host::Ja1World, h: *const crate::host::Ja1Host);
        fn ja1_map_click(w: *mut crate::host::Ja1World, h: *const crate::host::Ja1Host, sector: i32, mode: i32, buttons: i32,
                         warned: *mut u8) -> i32;
    }

    /// Insert #15075 tests, click parity: for random worlds, each SECTOR plate - / + wood gives the same world and
    /// message as the retail map click of its mode (1 TAPPERS, 2 GUARDS; + = left, - = right) on its sector: the wood
    /// sends that click to the cell middle (`cell_pixel`, which the 1.13b sector rule reads back as the sector). A
    /// disabled + (n at the cap) loses no world change: the retail click there changes no sector byte.
    #[test]
    fn count_woods_match_the_retail_map_click() {
        let mut seed = 0x0BAD_5EEDu32;
        let mut rnd = |n: u32| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            (seed >> 8) % n
        };
        let (mut same, mut capped) = (0, 0);
        for case in 0..200 {
            let mut st = vec![0u8; 80 * 9];
            for s in 0..60 {
                let t = &mut st[9 * s..9 * s + 9];
                t[0] = (rnd(2) as u8) | (rnd(32) as u8) << 1;
                t[2] = rnd(30) as u8;
                t[3] = rnd(if case % 3 == 0 { 30 } else { 12 }) as u8;
                t[4] = rnd(10) as u8;
                t[7] = rnd(8) as u8;
                t[8] = rnd(4) as u8;
            }
            let mut acc = vec![0u8; 0xA8];
            acc[0x3C..0x40].copy_from_slice(&(rnd(120) as i32).to_le_bytes());
            acc[0x54..0x58].copy_from_slice(&35i32.to_le_bytes());
            // A world as the game keeps it: the worker pool runs Territory (workable, unowned sectors empty) and Natives
            // quit (null host: no message).
            // SAFETY: as below.
            unsafe {
                let mut w: crate::host::Ja1World = std::mem::zeroed();
                w.accounts = acc.as_mut_ptr();
                w.sector_state = st.as_mut_ptr();
                w.difficulty = rnd(3) as u8;
                ja1_worker_pool(&mut w, std::ptr::null());
            }
            for s in 0..60 {
                assert_eq!(crate::island::sector_at(cell_pixel(s).0, cell_pixel(s).1), s, "cell_pixel {}", s);
                for mode in 1..=2 {
                    for plus in [false, true] {
                        let retail_buttons = if plus { 1 } else { 2 };
                        // SAFETY: Ja1World is plain pointers and integers; the click reads and writes the sector
                        // table and the accounts (null host: no host op).
                        let run = |stc: &mut Vec<u8>, accc: &mut Vec<u8>, m: i32, b: i32| unsafe {
                            let mut w: crate::host::Ja1World = std::mem::zeroed();
                            w.accounts = accc.as_mut_ptr();
                            w.sector_state = stc.as_mut_ptr();
                            w.cur_sector = 0xFF;
                            let mut warned = 1u8;
                            ja1_map_click(&mut w, std::ptr::null(), s, m, b, &mut warned)
                        };
                        let (mut st_r, mut acc_r) = (st.clone(), acc.clone());
                        let msg_r = run(&mut st_r, &mut acc_r, mode, retail_buttons);
                        match count_click(&st, s, mode, plus) {
                            Some((m, b)) => {
                                let (mut st_d, mut acc_d) = (st.clone(), acc.clone());
                                let msg_d = run(&mut st_d, &mut acc_d, m, b);
                                assert!((msg_d, &st_d, &acc_d) == (msg_r, &st_r, &acc_r), "case {} s {} mode {} plus {}: msg {} / {}", case, s, mode, plus, msg_d, msg_r);
                                // An enabled + never meets the cap: no "No more tappers" (10), "no trees" (8),
                                // "too scared" (9) or "Guard capacity reached!" (13) answer.
                                let cap_msgs: &[i32] = if mode == 1 { &[8, 9, 10] } else { &[13] };
                                assert!(!plus || !cap_msgs.contains(&msg_r), "case {} s {} mode {}: + enabled at the cap (msg {})", case, s, mode, msg_r);
                                same += 1;
                            }
                            None => {
                                assert!(plus, "a - wood is never disabled");
                                let diff: Vec<usize> = (0..st.len()).filter(|&i| st_r[i] != st[i]).collect();
                                assert!(diff.is_empty(), "case {} s {} mode {}: the retail + at the cap changed bytes {:?} (msg {})", case, s, mode, diff, msg_r);
                                capped += 1;
                            }
                        }
                    }
                }
            }
        }
        assert!(same > 30_000 && capped > 5_000, "{} {}", same, capped);
    }

    #[test]
    fn pool_terms_sum_to_the_worker_pool_of_the_library() {
        let mut seed = 0x1234_5678u32;
        let mut rnd = |n: u32| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
            (seed >> 8) % n
        };
        for case in 0..3000 {
            let mut acc = vec![0u8; 0xA8];
            let mut put = |o: usize, v: i32| acc[o..o + 4].copy_from_slice(&v.to_le_bytes());
            put(0x54, 35 + rnd(70) as i32 - if case % 7 == 0 { 40 } else { 0 });
            put(0x78, rnd(if case % 5 == 0 { 200 } else { 30 }) as i32);
            put(0x7C, rnd(if case % 9 == 0 { 60 } else { 6 }) as i32);
            put(0x50, rnd(40) as i32);
            acc[0x91] = rnd(if case % 4 == 0 { 256 } else { 4 }) as u8;
            acc[0x92..0x94].copy_from_slice(&(rnd(if case % 3 == 0 { 65536 } else { 30 }) as u16).to_le_bytes());
            acc[0x94..0x96].copy_from_slice(&(rnd(if case % 6 == 0 { 65536 } else { 30 }) as u16).to_le_bytes());
            let d = rnd(3) as u8;
            let t = pool_terms(&acc, d);
            assert_eq!(((t.base + t.wage + t.bonus + t.lost_term + t.other) as u16) as i16 as i32, t.sum, "case {}", case);
            let mut st = vec![0u8; 80 * 9];
            let mut a2 = acc.clone();
            // SAFETY: Ja1World is plain pointers and integers; worker_pool reads accounts + sector_state (no sector
            // owned, so g_workers = 0, the idle pool is never below 0 and the host is not called).
            let pool = unsafe {
                let mut w: crate::host::Ja1World = std::mem::zeroed();
                w.accounts = a2.as_mut_ptr();
                w.sector_state = st.as_mut_ptr();
                w.difficulty = d;
                ja1_worker_pool(&mut w, std::ptr::null());
                i32::from_le_bytes([a2[0x3C], a2[0x3D], a2[0x3E], a2[0x3F]])
            };
            assert_eq!(t.pool, pool, "case {} terms {:?}", case, t);
        }
    }

    #[test]
    fn natives_rows_and_quit_line() {
        // NORMAL, wage $35, 1 sector gained: pool 15 + 15 = 30; 12 tappers + 8 guards working, 10 idle.
        let a = acc_with(&[(0x54, 35), (0x78, 1), (0x3C, 30), (0x40, 12), (0x44, 8), (0x48, 20), (0x4C, 10)]);
        let (rows, quit) = natives(&a, 1);
        let v: Vec<(&str, &str)> = rows.iter().map(|r| (r.label.as_str(), r.value.as_str())).collect();
        assert_eq!(v, [("POOL", "30"), ("WORKING (12 TAP, 8 GUARD)", "20"), ("IDLE", "10"), ("POOL 30 = BASE (NORMAL)", "15"),
                       ("  WAGE OVER $35", "0"), ("  SECTORS GAINED (1)", "+15"), ("  SECTORS LOST (0)", "0"),
                       ("  DEATHS AND OTHER", "0")]);
        assert_eq!(quit, row("NO ONE QUITS TOMORROW", "", Tone::Good));
        // 2 sectors lost on HARD: 10 - 50 = -40 -> pool 0 (clamp shown); 20 working -> 20 quit.
        let a = acc_with(&[(0x54, 35), (0x7C, 2), (0x48, 20)]);
        let (rows, quit) = natives(&a, 2);
        assert_eq!(rows[3].label, "POOL 0 (-40 KEPT IN 0..500) = BASE (HARD)");
        assert_eq!(rows[6].value, "-50");
        assert_eq!(quit, row("20 QUIT TOMORROW", "", Tone::Bad));
    }

    #[test]
    fn raise_wood_is_the_wage_box() {
        assert_eq!(hit(344, 346), Hit::Raise);
        assert_eq!(frame_pixel(344, 346), Some(RAISE_PIXEL));
        let (x0, y0, x1, y1) = crate::mappanel::WAGE_BOX;
        assert!((x0..=x1).contains(&RAISE_PIXEL.0) && (y0..=y1).contains(&RAISE_PIXEL.1));
        assert_eq!(canvas_pixel(RAISE_PIXEL.0, RAISE_PIXEL.1), (344, 346));
        let mut d = Desk::open(5, 1);
        assert_eq!(d.press(344, 346, true), Press::Pass);
        assert_eq!(d.press(344, 346, false), Press::Nothing);
    }

    #[test]
    fn sector_rows_owner_trees_link_and_counts() {
        let mut st = vec![0u8; 80 * 9];
        // Sector 48: owned, barrier north, 4 trees 3 workable, 0 tappers, 8 guards; 49 owned east, 58 owned south.
        st[48 * 9] = 1 | 0x02;
        st[48 * 9 + 6] = 4;
        st[48 * 9 + 7] = 3;
        st[48 * 9 + 4] = 8;
        st[49 * 9] = 1;
        assert_eq!(safe_sides(&st, 48), 2);
        st[58 * 9] = 1;
        assert_eq!(safe_sides(&st, 48), 3);
        assert_eq!(safe_sides(&st, 0), 2); // north + west edges
        let r = sector_rows(&st, 48, 48, 4, &|_| true);
        let v: Vec<(&str, &str)> = r.iter().map(|r| (r.label.as_str(), r.value.as_str())).collect();
        assert_eq!(v, [("OWNER", "MERCS"), ("TREES", "4  (3 WORKABLE, 3 OF 4 SIDES SAFE)"), ("LINK HOME", "YES"),
                       ("TAPPERS", "0 / 9"), ("GUARDS", "8 / 8"), ("SQUAD", "4 MERCS START HERE")]);
        assert_eq!(r[4].tone, Tone::Warn);
        // Not owned: NOT TAKEN, no link even when the walk says yes; no SQUAD row away from the squad.
        let r = sector_rows(&st, 47, 48, 4, &|_| true);
        assert_eq!((r[0].value.as_str(), r[2].value.as_str(), r.len()), ("NOT TAKEN", "NO", 5));
    }

    #[test]
    fn squad_places_and_text() {
        assert_eq!((squad_place(0), squad_place(1), squad_place(6), squad_place(7)), ((667, 322), (811, 322), (667, 436), (811, 436)));
        // Every place lies in the well with its 48 x 34 portrait and text column.
        for k in 0..8 {
            let (x, y) = squad_place(k);
            assert!(x >= SQUAD_WELL.0 && y >= SQUAD_WELL.1 && x + 144 <= SQUAD_WELL.0 + SQUAD_WELL.2 + 3 && y + 34 <= SQUAD_WELL.1 + SQUAD_WELL.3);
        }
        let mut r = vec![0u8; 512];
        r[0x16E..0x174].copy_from_slice(b"\x47RUNTY");
        r[0x110..0x112].copy_from_slice(&490u16.to_le_bytes());
        let (name, pay, word, tone) = squad_text(&r);
        assert_eq!((pay.as_str(), word, tone), ("$490 / DAY", "ON DUTY", Tone::Good));
        assert_eq!(name, String::from_utf8_lossy(&crate::panel::card_name(&r)));
        r[0x17E] = 1;
        assert_eq!(squad_text(&r).2..=squad_text(&r).2, "REST"..="REST");
        assert_eq!(squad_text(&r).3, Tone::Value);
        r[0x17E] = 7;
        assert_eq!(squad_text(&r).2, "ESCORT");
        r[0x17E] = 8;
        assert_eq!(squad_text(&r).2, "", "no word past the table");
    }

    #[test]
    fn cell_at_4x() {
        // Sector 12 (row 1, column 2): cell 31 x 23 at (65, 26); each pixel 4 x 4.
        let mut m = vec![0u8; 320 * 200];
        m[26 * 320 + 65] = 7;
        m[(26 + 22) * 320 + 65 + 30] = 9;
        m[26 * 320 + 64] = 5;
        let c = cell_4x(&m, 12);
        assert_eq!(c.len(), 124 * 92);
        assert_eq!((c[0], c[3 * 124 + 3], c[4]), (7, 7, 0));
        assert_eq!((c[88 * 124 + 120], c[91 * 124 + 123], c[91 * 124 + 119]), (9, 9, 0));
        assert!(!c.contains(&5), "the column left of the cell");
        assert_eq!(PICTURE_AT, (697, 18));
    }

    #[test]
    fn count_buttons_hit_press_and_click() {
        // Rule 6: the - / + woods of mock E (16 x 14 at x 748 / 822, y 232 + 18 k).
        assert_eq!(hit(748, 232), Hit::Count { k: 0, plus: false });
        assert_eq!(hit(822 + 15, 232 + 13), Hit::Count { k: 0, plus: true });
        assert_eq!(hit(748, 250), Hit::Count { k: 1, plus: false });
        assert_eq!(hit(822, 250 + 13), Hit::Count { k: 1, plus: true });
        assert_eq!(hit(747, 232), Hit::Off);
        assert_eq!(hit(784, 236), Hit::Off, "the n / cap text is no button");
        assert_eq!(hit(822, 246), Hit::Off, "gap between the rows");
        assert_eq!(frame_pixel(822, 232), Some(OFF_PIXEL), "the map code sees no sector under a wood");
        // Press: the left button only; the tool stays.
        let mut d = Desk::open(5, 4);
        assert_eq!(d.press(822, 232, true), Press::Count { mode: 1, plus: true });
        assert_eq!(d.press(748, 250, true), Press::Count { mode: 2, plus: false });
        assert_eq!(d.press(748, 250, false), Press::Nothing);
        assert_eq!((d.tool, d.selected), (0, None));
        // Click: + = left (bit 0), - = right (bit 1); + disabled at the cap (tappers 3 x workable, guards 8).
        let mut st = vec![0u8; 80 * 9];
        st[48 * 9 + 7] = 3;
        st[48 * 9 + 3] = 6;
        st[48 * 9 + 4] = 7;
        assert_eq!(count_click(&st, 48, 1, true), Some((1, 1)));
        assert_eq!(count_click(&st, 48, 1, false), Some((1, 2)));
        assert_eq!(count_click(&st, 48, 2, true), Some((2, 1)));
        assert_eq!(count_click(&st, 48, 2, false), Some((2, 2)));
        st[48 * 9 + 3] = 9;
        st[48 * 9 + 4] = 8;
        assert_eq!(count_click(&st, 48, 1, true), None, "tappers 9 / 9");
        assert_eq!(count_click(&st, 48, 2, true), None, "guards 8 / 8");
        assert_eq!(count_click(&st, 48, 1, false), Some((1, 2)), "- stays at the cap");
        assert_eq!(count_click(&st, 47, 1, false), Some((1, 2)), "- at 0 goes to the map code (its message)");
        assert_eq!(count_click(&st, 47, 1, true), None, "no workable tree: cap 0");
        assert_eq!(count_click(&st, 60, 2, false), None);
        assert_eq!(count_click(&st, -1, 2, false), None);
        assert_eq!(count_click(&st, 48, 0, false), None);
        // SQUAD STARTS HERE: a press only on the first day; = mode 0, left button, on any sector.
        assert_eq!(hit(670, 270), Hit::Starts);
        assert_eq!(hit(670 + 119, 270 + 15), Hit::Starts);
        assert_eq!(hit(670 + 120, 270), Hit::Off);
        assert_eq!(d.press(700, 275, true), Press::Nothing, "not the first day");
        let mut f = Desk::open(0xFF, 4);
        assert_eq!(f.press(700, 275, false), Press::Nothing);
        assert_eq!(f.press(700, 275, true), Press::Count { mode: 0, plus: true });
        assert_eq!(f.tool, 1, "SQUAD stays lit");
        assert_eq!(count_click(&st, 47, 0, true), Some((0, 1)));
        assert_eq!(count_click(&st, 60, 0, true), None);
        // The click pixel is in the sector's cell.
        for s in 0..60 {
            let (x, y) = cell_pixel(s);
            assert_eq!(crate::island::sector_at(x, y), s);
        }
    }


    #[test]
    fn day_log_rows_rules_7_9_10() {
        let mut l = crate::daylog::Log::default();
        assert_eq!(last_days_row(&l), row("LAST 3 DAYS", "NONE", Tone::Value));
        assert_eq!(trend_with_prices("UP", &l), "UP");
        assert!(day_log_lines(&l).is_empty());
        for (d, b, p) in [(1, 20000, 300), (2, 19556, 300), (3, 19556, 320), (4, 19976, 320), (5, 20286, 340)] {
            l.sunrise(d, b, p);
        }
        // Days 2..4 are the 3 newest closed days (day 1 = -444 drops out), oldest first.
        assert_eq!(last_days_row(&l), row("LAST 3 DAYS", "0  +420  +310", Tone::Value));
        assert_eq!(trend_with_prices("STEADY", &l), "STEADY  (300 320 320)");
        for k in 0..7 {
            l.push(5, 360 + k, &format!("line {}", k));
        }
        let v = day_log_lines(&l);
        assert_eq!(v.len(), 6);
        assert_eq!(v[0], ("DAY 5 06:06".to_string(), "LINE 6".to_string(), Tone::Value));
        assert_eq!(v[1].2, Tone::Value);
        assert_eq!(v[2].2, Tone::Label);
        assert_eq!(v[5].1, "LINE 1");
        assert!(inside(DAYLOG_WELL, (2, 456, 420, 82)) && apart(DAYLOG_WELL, ISLAND_WELL));
        assert_eq!(enemy_row(&l, 47), row("ENEMY", "NONE SEEN", Tone::Value));
        l.push(5, 1185, "ENEMY SEEN IN SECTOR 48 (1 SOLDIER).");
        assert_eq!(enemy_row(&l, 47), row("ENEMY", "LAST SEEN DAY 5 19:45, 1 SOLDIER", Tone::Value));
    }

}
