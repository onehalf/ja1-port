//! #103 mod `ui_revamp` slice 5e part 2 (sticky #1 Insert #15093): the guard screen (key M) as a floating window
//! over the tactical view, modes GUARDS | SECTOR. Not in 1.13b. Mock builder `~/scratch/ja1-uimock/guard.py`
//! (`round4` layout, `gbutton` + `round5` buttons; mock L1 on #103).
//! Part 1 here: the window picture (rules 2, 3, 4): plate, wells, titles, the island map at 1x, the seam and the status
//! line, and the three buttons with the face of the retail OK art. The window's logic stays `ja1_guard_*`.
//!
//! Layout note: the Insert's grid puts the readout well at x 176 (176 + 160 = 336 = the sector rows well); the mock
//! (`middle4`: x = 170) keeps a 4 px gap on the left and 6 px on the right. The mock is the layout, so x = 170 here.

use crate::mapdesk::{draw_rows, nearest, row, text_width, tone_colour, Canvas, Materials, Rect, Rgb, Row, Tone};
use crate::mapui::guard::GuardScreen;
use crate::panel::Font;

const fn hx(v: u32) -> Rgb {
    ((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// The window (game px) without its 1 px outline.
pub const WIN: (i32, i32) = (574, 261);
/// The picture holds the outline too: window pixel (x, y) = picture pixel (x + 1, y + 1).
pub const PIC: (i32, i32) = (WIN.0 + 2, WIN.1 + 2);
const O: i32 = 1;

/// Rule 3 grid (window px).
pub const MAP_WELL: Rect = (6, 15, 324, 172);
pub const MAP_AT: (i32, i32) = (8, 17);
/// The island map part of the strategic / guard screen (rows 0..141) at 1x.
pub const MAP_SRC: (i32, i32) = (320, 142);
pub const SEAM_Y: i32 = 160;
pub const STATUS_AT: (i32, i32) = (12, 170);
pub const PICTURE_WELL: Rect = (336, 15, 232, 172);
pub const LEFT_WELL: Rect = (6, 191, 160, 64);
pub const READOUT_WELL: Rect = (170, 191, 160, 35);
pub const ROWS_WELL: Rect = (336, 191, 232, 64);
/// GUARDS, SECTOR, OK.
pub const BUTTONS: [Rect; 3] = [(170, 230, 52, 25), (224, 230, 52, 25), (278, 230, 52, 25)];
pub const LABELS: [&str; 3] = ["GUARDS", "SECTOR", "OK"];

pub const SEAM: Rgb = hx(0x443515);
/// Rule 6: the move arrows and the ON THE WAY value.
pub const ARROW: Rgb = hx(0xfcd800);
pub const STATUS: Rgb = hx(0xfb0000);
/// Rule 4 button edges.
pub const OK_LIGHT: Rgb = hx(0xceb28d);
pub const OK_DARK_IN: Rgb = hx(0x482004);
pub const OK_DARK_OUT: Rgb = hx(0x443414);
/// The face colours of the OK art (the letters are every other colour).
pub const OK_FACE: [Rgb; 3] = [hx(0x714c30), hx(0x6d4428), hx(0x815938)];
/// Label ramps by glyph row (big font): gold (lit mode and OK), tan (the other mode).
pub const GOLD: [Rgb; 11] = [hx(0xffff9d), hx(0xffff9d), hx(0xffde5d), hx(0xffde5d), hx(0xe6b214), hx(0xe6b214),
                             hx(0xcea500), hx(0xcea500), hx(0xaa7100), hx(0xaa7100), hx(0xaa7100)];
pub const DULL: [Rgb; 11] = [hx(0xceb28d), hx(0xceb28d), hx(0xb28e71), hx(0xb28e71), hx(0x967150), hx(0x967150),
                             hx(0x815938), hx(0x815938), hx(0x6d4428), hx(0x6d4428), hx(0x6d4428)];
pub const RED_SH: Rgb = hx(0x6d0000);
pub const SIDE_SH: Rgb = hx(0x381400);

/// Rule 4 button states.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    /// Raised, tan label (the mode that is not lit).
    Up,
    /// Pressed in, gold label 1 px down (the lit mode).
    Down,
    /// Raised, gold (OK).
    Ok,
}

/// The two window modes (rule 5..7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Guards,
    Sector,
}

/// The retail OK art (MAPPANEL.PCC elements 20 + 58 as the strategic screen's start button draws them, 26 x 16).
pub const ART: (i32, i32) = (26, 16);

/// The OK art in the strategic screen's palette (`mappanel::back_button_at`, not pressed).
pub fn ok_art(iso: &str, exe: &str) -> Result<Vec<u8>, i32> {
    let (c, d) = (crate::common(iso)?, crate::panel::panel_data(iso, exe)?);
    let mut pic = vec![0u8; 320 * 200];
    let mut table0 = c.remap[0];
    let mut p = crate::panel::Painter { d: &d, buf: &mut pic, table0: &mut table0, table29: crate::panel::table29(&c) };
    crate::mappanel::back_button_at(&mut p, (0, 0), false);
    Ok((0..ART.1).flat_map(|y| (0..ART.0).map(move |x| (y, x))).map(|(y, x)| pic[(y * 320 + x) as usize]).collect())
}

/// Rule 4 face texture: the face pixels of `art` (ART.0 x ART.1, palette indices) inside its 2 px edge, letter
/// pixels replaced by the nearest face pixel of the same column (else of the row), tiled over w x h by 2D mirror
/// tiles (as the stat tip stone). `face` = the palette entries of OK_FACE.
pub fn face_texture(art: &[u8], face: &[u8; 3], w: i32, h: i32) -> Vec<u8> {
    let (tw, th) = (ART.0 - 4, ART.1 - 4);
    let at = |x: i32, y: i32| art.get(((y + 2) * ART.0 + x + 2) as usize).copied().unwrap_or(face[0]);
    let is_face = |v: u8| face.contains(&v);
    let mut tile = vec![face[0]; (tw * th) as usize];
    for y in 0..th {
        for x in 0..tw {
            let v = at(x, y);
            tile[(y * tw + x) as usize] = if is_face(v) {
                v
            } else {
                // The nearest face pixel up or down the column, then left or right in the row.
                (1..th.max(tw))
                    .flat_map(|d| [(x, y - d), (x, y + d), (x - d, y), (x + d, y)])
                    .filter(|&(i, j)| (0..tw).contains(&i) && (0..th).contains(&j))
                    .map(|(i, j)| at(i, j))
                    .find(|&p| is_face(p))
                    .unwrap_or(face[0])
            };
        }
    }
    let fold = |v: i32, n: i32| {
        let k = v % (2 * n);
        if k < n { k } else { 2 * n - 1 - k }
    };
    let mut out = vec![0u8; (w.max(0) * h.max(0)) as usize];
    for y in 0..h.max(0) {
        for x in 0..w.max(0) {
            out[(y * w + x) as usize] = tile[(fold(y, th) * tw + fold(x, tw)) as usize];
        }
    }
    out
}

/// A text in the big font with a colour per glyph row (`ramp`), the font's shadow pixels in `red` under an ink pixel
/// and `side` elsewhere (rule 4 labels).
#[allow(clippy::too_many_arguments)]
fn ramp_text(c: &mut Canvas, f: &Font, s: &str, mut x: i32, y: i32, ramp: &[u8; 11], red: u8, side: u8) {
    for b in s.bytes() {
        let g = b.to_ascii_uppercase() as i32 - 0x20;
        if !(0..131).contains(&g) {
            continue;
        }
        let (gx, w) = (f.x_of(g as usize), f.widths[g as usize] as i32);
        let px = |i: i32, j: i32| if j < 0 { 0 } else { f.sheet.get(j as usize * f.pitch + gx + i as usize).copied().unwrap_or(0) };
        for j in 0..f.height as i32 {
            for i in 0..w {
                match px(i, j) {
                    0xFF => c.put(x + i, y + j, ramp[j.clamp(0, 10) as usize]),
                    0xFE => c.put(x + i, y + j, if px(i, j - 1) == 0xFF { red } else { side }),
                    _ => {}
                }
            }
        }
        x += w;
    }
}

/// One button of rule 4 at window rect `r` (on canvas `c`, picture px = window px + O).
#[allow(clippy::too_many_arguments)]
pub fn button(c: &mut Canvas, pal: &[u8; 768], fonts: &[Font; 3], art: &[u8], r: Rect, label: &str, state: Button, seed: usize) {
    let n = |v| nearest(pal, v);
    let face = OK_FACE.map(n);
    let (x, y, w, h) = (r.0 + O, r.1 + O, r.2, r.3);
    // A different start in the mirror tiling per button, so the three faces do not look the same.
    let tex = face_texture(art, &face, w + 7 * seed as i32, h + 3 * seed as i32);
    let tw = w + 7 * seed as i32;
    for j in 0..h {
        for i in 0..w {
            c.put(x + i, y + j, tex[((j + 3 * seed as i32) * tw + i + 7 * seed as i32) as usize]);
        }
    }
    let (lt, dk) = if state == Button::Down { (n(OK_DARK_IN), n(OK_LIGHT)) } else { (n(OK_LIGHT), n(OK_DARK_IN)) };
    for k in 0..h - 1 {
        c.put(x, y + k, lt);
    }
    for k in 0..w - 1 {
        c.put(x + k, y, lt);
    }
    for k in 1..w - 1 {
        c.put(x + k, y + h - 2, dk);
    }
    for k in 1..h - 1 {
        c.put(x + w - 2, y + k, dk);
    }
    let out = n(OK_DARK_OUT);
    for k in 0..w {
        c.put(x + k, y + h - 1, out);
    }
    for k in 0..h {
        c.put(x + w - 1, y + k, out);
    }
    let down = (state == Button::Down) as i32;
    if label == "OK" {
        // The retail OK letters, cut from the art by colour (the art's inner 17 x 10 at 4, 4).
        let (ox, oy) = (x + (w - 16) / 2, y + (h - 10) / 2 + down);
        for j in 4..14 {
            for i in 4..21 {
                let p = art.get((j * ART.0 + i) as usize).copied().unwrap_or(face[0]);
                if !face.contains(&p) {
                    c.put(ox + i - 4, oy + j - 4, p);
                }
            }
        }
        return;
    }
    let ramp = if state == Button::Up { DULL.map(n) } else { GOLD.map(n) };
    let f = &fonts[2];
    let tx = x + (w - text_width(f, label)) / 2;
    // The red under-shadow only under gold letters (mock `gbutton`); tan letters have the side shadow all round.
    let red = if state == Button::Up { n(SIDE_SH) } else { n(RED_SH) };
    ramp_text(c, f, label, tx, y + (h - 12) / 2 + down, &ramp, red, n(SIDE_SH));
}

/// Rules 2..4: the window picture (PIC, palette of `pal`): plate, wells, titles "ISLAND" and "SECTOR n" (`sector`
/// 1..60, None = the bare word), the island map rows of `map` (the 320 x 200 screen) at 1x, the seam, `status` on the
/// status line (red), and the three buttons (`mode` lit). `art` = the OK art (ART).
#[allow(clippy::too_many_arguments)]
pub fn compose(map: &[u8], pal: &[u8; 768], fonts: &[Font; 3], art: &[u8], mode: Mode, sector: Option<i32>, status: &str) -> Vec<u8> {
    let m = Materials::of(pal);
    let mut buf = vec![0u8; (PIC.0 * PIC.1) as usize];
    let mut c = Canvas { buf: &mut buf, pitch: PIC.0, h: PIC.1 };
    m.plate(&mut c, O, O, WIN.0, WIN.1, 23);
    for r in [MAP_WELL, PICTURE_WELL, LEFT_WELL, READOUT_WELL, ROWS_WELL] {
        m.well(&mut c, r.0 + O, r.1 + O, r.2, r.3);
    }
    let head = nearest(pal, crate::mapdesk::HEAD);
    c.text(&fonts[1], "ISLAND", 8 + O, 4 + O, head, m.plate_lo, false);
    let title = sector.map_or("SECTOR".to_string(), |s| format!("SECTOR {}", s));
    c.text(&fonts[1], &title, 338 + O, 4 + O, head, m.plate_lo, false);
    for y in 0..MAP_SRC.1 {
        for x in 0..MAP_SRC.0 {
            if let Some(&v) = map.get((y * 320 + x) as usize) {
                c.put(MAP_AT.0 + O + x, MAP_AT.1 + O + y, v);
            }
        }
    }
    let seam = nearest(pal, SEAM);
    for x in MAP_WELL.0 + 1..MAP_WELL.0 + MAP_WELL.2 - 1 {
        c.put(x + O, SEAM_Y + O, seam);
    }
    if !status.is_empty() {
        c.text(&fonts[0], status, STATUS_AT.0 + O, STATUS_AT.1 + O, nearest(pal, STATUS), 0, true);
    }
    let lit = match mode { Mode::Guards => 0, Mode::Sector => 1 };
    for (k, r) in BUTTONS.iter().enumerate() {
        let state = if k == 2 { Button::Ok } else if k == lit { Button::Down } else { Button::Up };
        button(&mut c, pal, fonts, art, *r, LABELS[k], state, k + 3);
    }
    buf
}

/// strategic.md "The guard screen", travel time: minutes as "h.t HRS" (h = m div 60, t = (m mod 60) x 100 div 600).
pub fn travel_text(min: i32) -> String {
    format!("{}.{} HRS", min / 60, (min % 60) * 100 / 600)
}

/// Distance of strategic.md (|a mod 10 - b mod 10| + |a div 10 - b div 10|).
pub fn distance(a: i32, b: i32) -> i32 {
    (a % 10 - b % 10).abs() + (a / 10 - b / 10).abs()
}

/// Rule 6: the (source, destination, count) pairs of `moves` (sectors 0..59), destination order, then entry order.
pub fn move_pairs(g: &GuardScreen) -> Vec<(i32, i32, i32)> {
    let mut v: Vec<(i32, i32, i32)> = Vec::new();
    for d in 0..60 {
        for j in 0..g.moves_n[d].clamp(0, 8) as usize {
            let src = g.moves[8 * d + j] as i32;
            match v.iter_mut().find(|p| p.0 == src && p.1 == d as i32) {
                Some(p) => p.2 += 1,
                None => v.push((src, d as i32, 1)),
            }
        }
    }
    v
}

/// One MOVES row: count, text, the right-hand word, tone.
pub type MoveRow = (String, String, String, Tone);

/// Rule 6 left well: one row per pair ("s TO d", travel = Distance x 30 min), then the hand row ("FROM s", AWAITING
/// DEST, warning colour) while guards are picked; more than 4 rows = the last 4. `pairs` oldest first.
pub fn moves_rows(pairs: &[(i32, i32, i32)], pick: i32, pick_n: i32) -> Vec<MoveRow> {
    let mut v: Vec<MoveRow> = pairs.iter().map(|&(s, d, n)| {
        (n.to_string(), format!("{} TO {}", s + 1, d + 1), travel_text(30 * distance(s, d)), Tone::Value)
    }).collect();
    if pick_n > 0 && (0..60).contains(&pick) {
        v.push((pick_n.to_string(), format!("FROM {}", pick + 1), "AWAITING DEST".into(), Tone::Warn));
    }
    let cut = v.len().saturating_sub(4);
    v.split_off(cut)
}

/// Rule 6 readout well: the retail Totals.
pub fn readout(g: &GuardScreen) -> Vec<Row> {
    vec![row("STATIONARY", g.here.to_string(), Tone::Key), row("IN TRANSIT", g.moving.to_string(), Tone::Key),
         row("TOTAL", g.all.to_string(), Tone::Key)]
}

/// Rule 6 sector rows of sector s (0..59): OWNER, GUARDS n / 8, ON THE WAY (`b5` + `moves_n`), LINK HOME, TRAVEL
/// FROM p (the retail `travel` value; empty value while nothing is in the hand). `sector_state` = 9 bytes a sector.
pub fn guard_rows(sector_state: &[u8], s: i32, g: &GuardScreen, connected: &dyn Fn(u8) -> bool) -> Vec<Row> {
    let b = |o: usize| sector_state.get(9 * s.clamp(0, 59) as usize + o).copied().unwrap_or(0);
    let owned = b(0) & 1 != 0;
    let on_way = b(5) as i32 + g.moves_n[s.clamp(0, 59) as usize] as i32;
    let link = owned && connected(s as u8);
    let mut v = vec![
        if owned { row("OWNER", "MERCS", Tone::Value) } else { row("OWNER", "ENEMY", Tone::Bad) },
        row("GUARDS", format!("{} / 8", b(4)), Tone::Value),
        row("ON THE WAY", on_way.to_string(), Tone::Arrow),
        if link { row("LINK HOME", "YES", Tone::Good) } else { row("LINK HOME", "NO", Tone::Value) },
    ];
    if g.pick_n > 0 && (0..60).contains(&g.pick) {
        v.push(row(format!("TRAVEL FROM {}", g.pick + 1), travel_text(g.travel), Tone::Key));
    }
    v
}

/// Rule 6: the GUARDS mode wells of the window picture `buf` (PIC): MOVES, readout, sector rows of `s`.
#[allow(clippy::too_many_arguments)]
pub fn draw_guards(buf: &mut [u8], pal: &[u8; 768], fonts: &[Font; 3], g: &GuardScreen, pairs: &[(i32, i32, i32)],
                   sector_state: &[u8], s: i32, connected: &dyn Fn(u8) -> bool) {
    let mut c = Canvas { buf, pitch: PIC.0, h: PIC.1 };
    let (lx, ly) = (LEFT_WELL.0 + O, LEFT_WELL.1 + O);
    c.text(&fonts[1], "MOVES", lx + 5, ly + 3, nearest(pal, crate::mapdesk::HEAD), 0, false);
    let f = &fonts[0];
    for (k, (n, t, r, tone)) in moves_rows(pairs, g.pick, g.pick_n).iter().enumerate() {
        let (y, col) = (ly + 16 + 9 * k as i32, tone_colour(pal, *tone));
        c.text(f, n, lx + 5, y, col, 0, true);
        c.text(f, t, lx + 16, y, col, 0, true);
        c.text(f, r, lx + 155 - crate::mapdesk::text_width0(f, r), y, col, 0, true);
    }
    let pitch = |x0: i32, n: usize| (0..n as i32).map(|k| x0 + 4 + 9 * k).collect::<Vec<_>>();
    let (rx, ry) = (READOUT_WELL.0 + O, READOUT_WELL.1 + O);
    draw_rows(&mut c, f, pal, &readout(g), rx + 5, rx + 155, &pitch(ry, 3));
    let rows = guard_rows(sector_state, s, g, connected);
    let (sx, sy) = (ROWS_WELL.0 + O, ROWS_WELL.1 + O);
    draw_rows(&mut c, f, pal, &rows, sx + 5, sx + 227, &pitch(sy, rows.len()));
}

/// The centre of sector s (0..59) in window px: the cell at (3 + 31 col, 3 + 23 row) of the island map, 31 x 23.
pub fn cell_centre(s: i32) -> (i32, i32) {
    (MAP_AT.0 + 3 + 31 * (s % 10) + 15, MAP_AT.1 + 3 + 23 * (s / 10) + 11)
}

/// Rule 6 arrow pixels of one pair: (line, head) in window px. Line = Bresenham from the source centre to 5 px
/// before the destination centre; head = the filled triangle of 5 px with its tip on the destination centre.
pub fn arrow_pixels(src: i32, dst: i32) -> (Vec<(i32, i32)>, Vec<(i32, i32)>) {
    let ((x0, y0), (x1, y1)) = (cell_centre(src), cell_centre(dst));
    let (fx, fy) = ((x1 - x0) as f32, (y1 - y0) as f32);
    let len = (fx * fx + fy * fy).sqrt().max(1.0);
    let (ux, uy) = (fx / len, fy / len);
    let (bx, by) = (x1 as f32 - 5.0 * ux, y1 as f32 - 5.0 * uy);
    let mut line = Vec::new();
    let (ex, ey) = (bx.round() as i32, by.round() as i32);
    let (dx, dy) = ((ex - x0).abs(), -(ey - y0).abs());
    let (sx, sy) = (if x0 < ex { 1 } else { -1 }, if y0 < ey { 1 } else { -1 });
    let (mut x, mut y, mut err) = (x0, y0, dx + dy);
    loop {
        line.push((x, y));
        if x == ex && y == ey {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
    // Head: tip (x1, y1), base corners at the base centre +- 2.5 px across.
    let (px, py) = (-uy * 2.5, ux * 2.5);
    let t = [(x1 as f32, y1 as f32), (bx + px, by + py), (bx - px, by - py)];
    let side = |a: (f32, f32), b: (f32, f32), p: (f32, f32)| (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
    let mut head = Vec::new();
    for y in y1 - 6..=y1 + 6 {
        for x in x1 - 6..=x1 + 6 {
            let p = (x as f32, y as f32);
            let (a, b, c) = (side(t[0], t[1], p), side(t[1], t[2], p), side(t[2], t[0], p));
            if (a >= -0.5 && b >= -0.5 && c >= -0.5) || (a <= 0.5 && b <= 0.5 && c <= 0.5) {
                head.push((x, y));
            }
        }
    }
    (line, head)
}

/// Rule 6: one arrow per pair on the window picture: a 1 px black edge round each line and head pixel (inside the
/// map well), then the line and head in ARROW.
pub fn draw_arrows(buf: &mut [u8], pal: &[u8; 768], pairs: &[(i32, i32, i32)]) {
    let (yellow, black) = (nearest(pal, ARROW), nearest(pal, (0, 0, 0)));
    let mut c = Canvas { buf, pitch: PIC.0, h: PIC.1 };
    let inside = |x: i32, y: i32| x >= MAP_AT.0 && y >= MAP_AT.1 && x < MAP_AT.0 + MAP_SRC.0 && y < MAP_AT.1 + MAP_SRC.1;
    let all: Vec<Vec<(i32, i32)>> = pairs.iter().filter(|p| p.0 != p.1 && (0..60).contains(&p.0) && (0..60).contains(&p.1))
        .map(|p| { let (l, h) = arrow_pixels(p.0, p.1); l.into_iter().chain(h).collect() }).collect();
    for px in &all {
        for &(x, y) in px {
            for (i, j) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                if inside(x + i, y + j) {
                    c.put(x + i + O, y + j + O, black);
                }
            }
        }
    }
    for px in &all {
        for &(x, y) in px {
            c.put(x + O, y + O, yellow);
        }
    }
}

/// Rule 8: whether sector s (0..59) has an owned (`sector_state` byte 0 bit 0) neighbour north, east, south or west
/// on the 10 x 6 island grid (the four sides of Enemy move; no wrap at a row end).
pub fn next_to_owned(sector_state: &[u8], s: i32) -> bool {
    let owned = |n: i32| sector_state.get(9 * n as usize).is_some_and(|b| b & 1 != 0);
    if !(0..60).contains(&s) {
        return false;
    }
    [(s >= 10, s - 10), (s % 10 < 9, s + 1), (s < 50, s + 10), (s % 10 > 0, s - 1)].iter().any(|&(on, n)| on && owned(n))
}

/// Rule 8: the live switch `sector_intel` (JA1_SECTOR_INTEL, default off; the MODS page flips it).
pub fn intel_on() -> bool {
    crate::config::live::get("sector_intel", || crate::config::read::sector_intel(std::env::var("JA1_SECTOR_INTEL").ok().as_deref()))
}

/// Rule 8 band words of an enemy count (sector_state byte 1): NONE 0, FEW 1..2, SOME 3..5, MANY 6.. (8 at most).
pub fn enemy_band(n: u8) -> (&'static str, &'static str, Tone) {
    match n {
        0 => ("NONE", "0", Tone::Good),
        1..=2 => ("FEW", "1 - 2", Tone::Warn),
        3..=5 => ("SOME", "3 - 5", Tone::Warn),
        _ => ("MANY", "6 - 8", Tone::Bad),
    }
}

/// Rule 8 ENEMY row of sector s: "-" (label colour) for an owned sector; with `intel` (switch `sector_intel`) and s
/// next to an owned sector, the band ("SOME  (3 - 5)"); every other sector "UNKNOWN" (label colour). Never the count.
pub fn enemy_row(sector_state: &[u8], s: i32, intel: bool) -> Row {
    let b = |o: usize| sector_state.get(9 * s.clamp(0, 59) as usize + o).copied().unwrap_or(0);
    if b(0) & 1 != 0 {
        row("ENEMY", "-", Tone::Label)
    } else if intel && next_to_owned(sector_state, s) {
        let (w, r, t) = enemy_band(b(1));
        row("ENEMY", format!("{}  ({})", w, r), t)
    } else {
        row("ENEMY", "UNKNOWN", Tone::Label)
    }
}

/// Rule 7 sector rows of sector s (0..59): OWNER (MERCS / ENEMY), ENEMY (rule 8), TREES ("?" in label colour for a
/// sector never `visited` and not owned), GUARDS n / 8, TAPPERS n / cap (cap = 3 x workable), LINK HOME. A sector not
/// owned: GUARDS and TAPPERS "-", LINK HOME "NO", in label colour (mock K2..K4).
pub fn sector_rows(sector_state: &[u8], s: i32, visited: bool, intel: bool, connected: &dyn Fn(u8) -> bool) -> Vec<Row> {
    let b = |o: usize| sector_state.get(9 * s.clamp(0, 59) as usize + o).copied().unwrap_or(0) as i32;
    let owned = b(0) & 1 != 0;
    let trees = if owned || visited { row("TREES", b(6).to_string(), Tone::Value) } else { row("TREES", "?", Tone::Label) };
    if !owned {
        return vec![row("OWNER", "ENEMY", Tone::Bad), enemy_row(sector_state, s, intel), trees,
                    row("GUARDS", "-", Tone::Label), row("TAPPERS", "-", Tone::Label), row("LINK HOME", "NO", Tone::Label)];
    }
    let link = connected(s as u8);
    vec![row("OWNER", "MERCS", Tone::Value), enemy_row(sector_state, s, intel), trees,
         row("GUARDS", format!("{} / 8", b(4)), Tone::Value), row("TAPPERS", format!("{} / {}", b(3), 3 * b(7)), Tone::Value),
         if link { row("LINK HOME", "YES", Tone::Good) } else { row("LINK HOME", "NO", Tone::Value) }]
}

/// Rule 7 readout: SQUAD IN (cur_sector + 1) and DISTANCE to s; "-" for both while the squad has no sector (the
/// first day's 0xFF).
pub fn sector_readout(cur_sector: u8, s: i32) -> Vec<Row> {
    if cur_sector >= 60 {
        return vec![row("SQUAD IN", "-", Tone::Label), row("DISTANCE", "-", Tone::Label)];
    }
    let d = distance(cur_sector as i32, s);
    vec![row("SQUAD IN", (cur_sector as i32 + 1).to_string(), Tone::Value),
         row("DISTANCE", format!("{} {}", d, if d == 1 { "SECTOR" } else { "SECTORS" }), Tone::Value)]
}

/// Rule 7 SECTOR LOG: the day log lines (daylog.rs texts) about sector s (0..59), newest first, at most 4, as
/// ("DAY d hh:mm", short text without the sector number). None of the lines = empty (the well prints NONE).
pub fn log_rows(log: &crate::daylog::Log, s: i32) -> Vec<(String, String)> {
    let n = (s + 1).to_string();
    let mut v = Vec::new();
    for l in log.lines.iter().rev() {
        let t = l.text.trim_end_matches('.');
        let short = if let Some(r) = t.strip_prefix("SQUAD MOVES FROM SECTOR ") {
            let (a, b) = r.split_once(" TO ").unwrap_or((r, ""));
            if b == n { Some("SQUAD MOVES IN".to_string()) } else if a == n { Some("SQUAD MOVES OUT".to_string()) } else { None }
        } else if let Some(r) = t.strip_prefix(&format!("ENEMY SEEN IN SECTOR {} (", n)) {
            Some(format!("ENEMY SEEN, {}", r.trim_end_matches(')')))
        } else if let Some(r) = t.strip_prefix(&format!("SECTOR {} ", n)) {
            Some(r.to_string())
        } else {
            t.strip_suffix(&format!(" IN SECTOR {}", n)).map(str::to_string)
        };
        if let Some(x) = short {
            v.push((format!("DAY {} {:02}:{:02}", l.day, l.minute / 60, l.minute % 60), x));
            if v.len() == 4 {
                break;
            }
        }
    }
    v
}

/// Rule 9 "visited": the sector record byte +0xA9 (`hasTmp`, defs/types.toml struct sector) of sector s. Source: the
/// sector setup SetupSectorFromXra (0x2F782..0x2F792) sets it to 1 when the mercs are in the sector at its setup
/// (`sector_state` byte 2 of g_curSector, the replay's green flag), NewGameInit clears it, nothing else writes it;
/// day and quick saves keep it (with the sector's sec%02d.tmp). So no side file is needed.
pub fn visited(sectors: &[u8], s: i32) -> bool {
    (0..60).contains(&s) && sectors.get(s as usize * 0xB1 + 0xA9).is_some_and(|&b| b != 0)
}

/// Rule 9 "darkened with remap table 31": JAGGED.DAT's remap tables index the tactical (tileset) palettes; on the
/// strategic palette table 31 gives wrong colours (smoke grab 2026-12-01: yellow sea). So the table here is the mock's
/// look (`guard.py` round 4: every colour x 55 / 100), as the nearest colours of `pal`.
pub fn dark_table(pal: &[u8; 768]) -> [u8; 256] {
    std::array::from_fn(|k| {
        let d = |v: u8| (v as u32 * 55 / 100) as u8;
        nearest(pal, (d(pal[3 * k]), d(pal[3 * k + 1]), d(pal[3 * k + 2])))
    })
}

/// Rule 9: the 7x cell picture: 210 x 154 pixels.
pub const CELL7: (i32, i32) = (210, 154);

/// Rule 9: the inner 30 x 22 of sector s's island map cell (screen (31 col + 6, 23 row + 4), island.rs `cell`; no grid
/// line) of the 320 x 200 screen `map` at 7x, each pixel through `dark` (dark_table).
pub fn cell_7x(map: &[u8], s: i32, dark: &[u8; 256]) -> Vec<u8> {
    let (x0, y0) = (31 * (s.clamp(0, 59) % 10) + 6, 23 * (s.clamp(0, 59) / 10) + 4);
    let mut out = Vec::with_capacity((CELL7.0 * CELL7.1) as usize);
    for y in 0..CELL7.1 {
        for x in 0..CELL7.0 {
            out.push(dark[map.get(((y0 + y / 7) * 320 + x0 + x / 7) as usize).copied().unwrap_or(0) as usize]);
        }
    }
    out
}

/// Rule 9: the picture well of the window picture `buf`: the overview `ov` (224 x 168 pixels in palette `ov_pal`) of a
/// visited sector, else `cell` (CELL7, already in `pal`), centred in the well.
pub fn draw_picture(buf: &mut [u8], pal: &[u8; 768], ov: Option<(&[u8], &[u8; 768])>, cell: &[u8]) {
    let mut c = Canvas { buf, pitch: PIC.0, h: PIC.1 };
    let (w, h, lut, px): (i32, i32, [u8; 256], &[u8]) = match ov {
        Some((pic, opal)) => {
            let mut lut = [0u8; 256];
            for (k, l) in lut.iter_mut().enumerate() {
                *l = nearest(pal, (opal[3 * k], opal[3 * k + 1], opal[3 * k + 2]));
            }
            (crate::overview::OV_W, crate::overview::OV_H, lut, pic)
        }
        None => (CELL7.0, CELL7.1, std::array::from_fn(|k| k as u8), cell),
    };
    let (x0, y0) = (PICTURE_WELL.0 + (PICTURE_WELL.2 - w) / 2 + O, PICTURE_WELL.1 + (PICTURE_WELL.3 - h) / 2 + O);
    for y in 0..h {
        for x in 0..w {
            if let Some(&v) = px.get((y * w + x) as usize) {
                c.put(x0 + x, y0 + y, lut[v as usize]);
            }
        }
    }
}

/// Rule 7: the SECTOR mode wells of the window picture `buf` (PIC): SECTOR LOG, readout, sector rows of `s`.
#[allow(clippy::too_many_arguments)]
pub fn draw_sector(buf: &mut [u8], pal: &[u8; 768], fonts: &[Font; 3], log: &crate::daylog::Log, sector_state: &[u8],
                   s: i32, cur_sector: u8, visited: bool, intel: bool, connected: &dyn Fn(u8) -> bool) {
    let mut c = Canvas { buf, pitch: PIC.0, h: PIC.1 };
    let (lx, ly) = (LEFT_WELL.0 + O, LEFT_WELL.1 + O);
    c.text(&fonts[1], "SECTOR LOG", lx + 5, ly + 3, nearest(pal, crate::mapdesk::HEAD), 0, false);
    let f = &fonts[0];
    let (lab, val) = (tone_colour(pal, Tone::Label), tone_colour(pal, Tone::Value));
    let lines = log_rows(log, s);
    if lines.is_empty() {
        c.text(f, "NONE", lx + 5, ly + 16, lab, 0, true);
    }
    for (k, (t, line)) in lines.iter().enumerate() {
        let y = ly + 16 + 9 * k as i32;
        c.text(f, t, lx + 5, y, lab, 0, true);
        let mut cut = line.clone();
        while !cut.is_empty() && lx + 52 + crate::mapdesk::text_width0(f, &cut) > lx + 155 {
            cut.pop();
        }
        c.text(f, cut.trim_end(), lx + 52, y, val, 0, true);
    }
    let pitch = |x0: i32, n: usize| (0..n as i32).map(|k| x0 + 4 + 9 * k).collect::<Vec<_>>();
    let (rx, ry) = (READOUT_WELL.0 + O, READOUT_WELL.1 + O);
    draw_rows(&mut c, f, pal, &sector_readout(cur_sector, s), rx + 5, rx + 155, &pitch(ry, 2));
    let rows = sector_rows(sector_state, s, visited, intel, connected);
    let (sx, sy) = (ROWS_WELL.0 + O, ROWS_WELL.1 + O);
    draw_rows(&mut c, f, pal, &rows, sx + 5, sx + 227, &pitch(sy, rows.len()));
}

// ---- The window in the screen (rules 2, 5, 10): position, drag, hit, the mouse of the guard screen's logic ----

/// What a canvas pixel hits when the window's picture (PIC) starts at canvas `pos`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    /// Not on the window: a click there does nothing (rule 2, modal).
    Outside,
    /// The title row (window y 0..13): a press there drags the window.
    Title,
    /// GUARDS, SECTOR, OK.
    Button(usize),
    /// The island map at 1x: the 1.13b guard screen pixel (x 0..319, y 0..141).
    Map(i32, i32),
    /// Any other window pixel (plate, wells).
    Plate,
}

/// The guard screen's mouse place for every window pixel that is not on the island map: row 199 under the map and
/// left of the 1.13b start button (281..306, 176..191), so the 1.13b screen counts it as no sector (60) and a press
/// there does nothing.
pub const OFF_MAP: (i32, i32) = (0, 199);

/// The live state of the window while it is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Live {
    /// The picture's top-left canvas pixel.
    pub pos: (i32, i32),
    pub mode: Mode,
    /// Rule 5: the sector (0..59) that a SECTOR mode click locked.
    pub lock: Option<i32>,
    /// A title-row drag: (press canvas pixel, pos at the press).
    pub drag: Option<((i32, i32), (i32, i32))>,
    /// The mouse buttons of a map press that went to the guard screen's logic (its release goes there too).
    pub map_down: i32,
}

impl Live {
    /// Rule 2: the first open centres the window on the map view (the canvas above the slot row); a later open
    /// takes the last place (`last`), kept on canvas `cv`.
    pub fn open(cv: (i32, i32), last: Option<(i32, i32)>) -> Live {
        let first = ((cv.0 - PIC.0) / 2, (cv.1 - crate::uirevamp::SLOT_ROW_H - PIC.1) / 2);
        Live { pos: clamp_pos(last.unwrap_or(first), cv), mode: Mode::Guards, lock: None, drag: None, map_down: 0 }
    }
}

/// Rule 2: the window stays fully on the canvas.
pub fn clamp_pos(pos: (i32, i32), cv: (i32, i32)) -> (i32, i32) {
    (pos.0.clamp(0, (cv.0 - PIC.0).max(0)), pos.1.clamp(0, (cv.1 - PIC.1).max(0)))
}

/// What canvas pixel `c` hits with the picture at `pos`.
pub fn hit(pos: (i32, i32), c: (i32, i32)) -> Hit {
    let (x, y) = (c.0 - pos.0 - O, c.1 - pos.1 - O);
    if !(-O..WIN.0 + O).contains(&x) || !(-O..WIN.1 + O).contains(&y) {
        return Hit::Outside;
    }
    if (0..14).contains(&y) {
        return Hit::Title;
    }
    for (k, r) in BUTTONS.iter().enumerate() {
        if (r.0..r.0 + r.2).contains(&x) && (r.1..r.1 + r.3).contains(&y) {
            return Hit::Button(k);
        }
    }
    let (mx, my) = (x - MAP_AT.0, y - MAP_AT.1);
    if (0..MAP_SRC.0).contains(&mx) && (0..MAP_SRC.1).contains(&my) {
        return Hit::Map(mx, my);
    }
    Hit::Plate
}

/// The guard screen's mouse place (1.13b screen pixel) for a hit.
pub fn map_mouse(h: Hit) -> (i32, i32) {
    match h {
        Hit::Map(x, y) => (x, y),
        _ => OFF_MAP,
    }
}

/// The canvas pixel of 1.13b guard screen pixel `m` (the mouse warp of the open, rule 0 = GuardAssignScreen?).
pub fn map_canvas(pos: (i32, i32), m: (i32, i32)) -> (i32, i32) {
    (pos.0 + O + MAP_AT.0 + m.0, pos.1 + O + MAP_AT.1 + m.1)
}

/// Rule 2: the place of a title-row drag that started at canvas pixel `press` with the window at `from`.
pub fn drag_to(from: (i32, i32), press: (i32, i32), now: (i32, i32), cv: (i32, i32)) -> (i32, i32) {
    clamp_pos((from.0 + now.0 - press.0, from.1 + now.1 - press.1), cv)
}

/// Rule 5: the sector of the title, the picture and the rows: SECTOR mode = the locked sector, else the hover;
/// GUARDS mode = the hover (the retail travel text follows it); no hover = the squad's sector.
pub fn shown_sector(mode: Mode, lock: Option<i32>, hover: i32, cur: u8) -> Option<i32> {
    let hover = (0..60).contains(&hover).then_some(hover);
    let lock = if mode == Mode::Sector { lock } else { None };
    lock.or(hover).or((cur < 60).then_some(cur as i32))
}

/// Rule 5: the white 1 px frame of the locked sector s on the window picture (the cell's 32 x 24 outline).
pub fn draw_lock(buf: &mut [u8], pal: &[u8; 768], s: i32) {
    let white = nearest(pal, (255, 255, 255));
    let (x0, y0) = (O + MAP_AT.0 + 3 + 31 * (s % 10), O + MAP_AT.1 + 3 + 23 * (s / 10));
    let mut c = Canvas { buf, pitch: PIC.0, h: PIC.1 };
    for x in x0..=x0 + 31 {
        c.put(x, y0, white);
        c.put(x, y0 + 23, white);
    }
    for y in y0..=y0 + 23 {
        c.put(x0, y, white);
        c.put(x0 + 31, y, white);
    }
}

/// The window picture `pic` (palette `pal`) over the canvas RGB `bg` (cv.0 x cv.1) at `pos`.
pub fn over_rgb(bg: &[u8], cv: (i32, i32), pic: &[u8], pal: &[u8; 768], pos: (i32, i32)) -> Vec<u8> {
    let mut out = bg.to_vec();
    for y in 0..PIC.1 {
        let cy = pos.1 + y;
        if !(0..cv.1).contains(&cy) {
            continue;
        }
        for x in 0..PIC.0 {
            let cx = pos.0 + x;
            if !(0..cv.0).contains(&cx) {
                continue;
            }
            let v = pic[(y * PIC.0 + x) as usize] as usize;
            let at = 3 * (cy * cv.0 + cx) as usize;
            if let (Some(d), Some(rgb)) = (out.get_mut(at..at + 3), pal.get(3 * v..3 * v + 3)) {
                d.copy_from_slice(rgb);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_fits_the_window() {
        for r in [MAP_WELL, PICTURE_WELL, LEFT_WELL, READOUT_WELL, ROWS_WELL].iter().chain(BUTTONS.iter()) {
            assert!(r.0 >= 6 && r.1 >= 15 && r.0 + r.2 <= WIN.0 - 6 && r.1 + r.3 <= WIN.1 - 6, "{:?}", r);
        }
        // Wells and buttons do not overlap.
        let all: Vec<Rect> = [MAP_WELL, PICTURE_WELL, LEFT_WELL, READOUT_WELL, ROWS_WELL].into_iter().chain(BUTTONS).collect();
        for (i, a) in all.iter().enumerate() {
            for b in &all[i + 1..] {
                assert!(a.0 + a.2 <= b.0 || b.0 + b.2 <= a.0 || a.1 + a.3 <= b.1 || b.1 + b.3 <= a.1, "{:?} {:?}", a, b);
            }
        }
        assert!(MAP_AT.1 + MAP_SRC.1 <= SEAM_Y && SEAM_Y < STATUS_AT.1, "the seam is under the map, over the status line");
    }

    #[test]
    fn face_texture_is_face_only_and_mirrored() {
        // Art: face colour 1 with a letter (9) in the middle and the blotch colours 2, 3.
        let mut art = vec![1u8; (ART.0 * ART.1) as usize];
        for y in 6..10 {
            for x in 8..16 {
                art[(y * ART.0 + x) as usize] = 9;
            }
        }
        art[(3 * ART.0 + 3) as usize] = 2;
        art[(12 * ART.0 + 20) as usize] = 3;
        let face = [1, 2, 3];
        let t = face_texture(&art, &face, 52, 25);
        assert!(t.iter().all(|v| face.contains(v)), "a letter pixel in the face");
        let (tw, th) = (ART.0 - 4, ART.1 - 4);
        // Mirror: column tw - 1 - k = column tw + k; row th - 1 = row th.
        for y in 0..25 {
            for k in 0..tw.min(52 - tw) {
                assert_eq!(t[(y * 52 + tw - 1 - k) as usize], t[(y * 52 + tw + k) as usize]);
            }
        }
        for x in 0..52 {
            assert_eq!(t[((th - 1) * 52 + x) as usize], t[(th * 52 + x) as usize]);
        }
        assert_eq!(t[(52 + 1) as usize], 2, "the blotch at art (3, 3) = texture (1, 1)");
    }

    fn screen() -> GuardScreen {
        GuardScreen { moves: [99; 480], moves_n: [0; 60], pick: 99, pick_n: 0, travel: 30, pick_no: 0, here: 0, moving: 0,
                      all: 0, hover: 99, last: 99, changed: 0 }
    }

    #[test]
    fn arrows() {
        assert_eq!(cell_centre(0), (26, 31));
        assert_eq!(cell_centre(59), (26 + 9 * 31, 31 + 5 * 23));
        // 60 -> 59 (left): the line runs from the centre of 60 to 5 px right of the centre of 59, the tip is on it.
        let (l, h) = arrow_pixels(59, 58);
        let ((x0, y0), (x1, y1)) = (cell_centre(59), cell_centre(58));
        assert_eq!((l[0], *l.last().unwrap()), ((x0, y0), (x1 + 5, y1)));
        assert!(l.iter().all(|&(_, y)| y == y0), "a straight line");
        assert!(h.contains(&(x1, y1)) && h.contains(&(x1 + 5, y1 - 2)) && h.contains(&(x1 + 5, y1 + 2)), "{:?}", h);
        assert!(!h.contains(&(x1 - 1, y1)) && !h.contains(&(x1 + 6, y1)) && !h.contains(&(x1 + 5, y1 + 4)), "{:?}", h);
        // Up (59 -> 49): the head points up.
        let (l, h) = arrow_pixels(59, 49);
        let (x1, y1) = cell_centre(49);
        assert_eq!(*l.last().unwrap(), (x1, y1 + 5));
        assert!(h.contains(&(x1, y1)) && h.contains(&(x1 - 2, y1 + 5)) && !h.contains(&(x1, y1 - 1)));
        // A diagonal ends at the base too.
        let (l, _) = arrow_pixels(0, 59);
        assert_eq!(l[0], cell_centre(0));
    }

    #[test]
    fn travel_and_distance() {
        assert_eq!((travel_text(0), travel_text(30), travel_text(60), travel_text(90), travel_text(330)),
                   ("0.0 HRS".into(), "0.5 HRS".into(), "1.0 HRS".into(), "1.5 HRS".into(), "5.5 HRS".into()));
        assert_eq!(travel_text(10), "0.1 HRS", "(10 x 100) div 600 = 1");
        assert_eq!((distance(59, 48), distance(0, 59), distance(9, 50), distance(37, 37)), (2, 14, 14, 0));
    }

    #[test]
    fn pairs_rows_and_hand() {
        let mut g = screen();
        // 3 guards 59 -> 48 (sector 60 TO 49), 2 guards 59 -> 49, 1 guard 58 -> 48.
        g.moves[8 * 48..8 * 48 + 4].copy_from_slice(&[59, 58, 59, 59]);
        g.moves_n[48] = 4;
        g.moves[8 * 49..8 * 49 + 2].copy_from_slice(&[59, 59]);
        g.moves_n[49] = 2;
        let p = move_pairs(&g);
        assert_eq!(p, vec![(59, 48, 3), (58, 48, 1), (59, 49, 2)]);
        let r = moves_rows(&p, 99, 0);
        assert_eq!(r[0], ("3".into(), "60 TO 49".into(), "1.0 HRS".into(), Tone::Value));
        assert_eq!(r[2].1, "60 TO 50");
        assert_eq!(r[2].2, "0.5 HRS");
        // Hand: one more row in WARN, and with 4 pairs + the hand only the last 4 show.
        g.moves[8 * 10] = 59;
        g.moves_n[10] = 1;
        let p = move_pairs(&g);
        let r = moves_rows(&p, 59, 1);
        assert_eq!(r.len(), 4);
        assert_eq!(r[3], ("1".into(), "FROM 60".into(), "AWAITING DEST".into(), Tone::Warn));
        assert_eq!(r[0].1, "60 TO 49", "the oldest pair (60 TO 11) is cut");
        // A negative count (signed byte) adds no row.
        g.moves_n[20] = -1;
        assert_eq!(move_pairs(&g).len(), 4);
    }

    #[test]
    fn guard_sector_rows() {
        let mut st = vec![0u8; 80 * 9];
        st[48 * 9] = 1;
        st[48 * 9 + 4] = 3;
        st[48 * 9 + 5] = 2;
        let mut g = screen();
        g.moves_n[48] = 1;
        let yes = |_| true;
        let r = guard_rows(&st, 48, &g, &yes);
        assert_eq!(r.len(), 4, "no TRAVEL row with an empty hand");
        assert_eq!((r[0].value.as_str(), r[1].value.as_str(), r[2].value.as_str(), r[3].value.as_str()), ("MERCS", "3 / 8", "3", "YES"));
        assert_eq!(r[2].tone, Tone::Arrow);
        g.pick = 59;
        g.pick_n = 2;
        g.travel = 60;
        let r = guard_rows(&st, 47, &g, &yes);
        assert_eq!((r[0].value.as_str(), r[0].tone, r[3].value.as_str()), ("ENEMY", Tone::Bad, "NO"), "not owned: no link");
        assert_eq!((r[4].label.as_str(), r[4].value.as_str()), ("TRAVEL FROM 60", "1.0 HRS"));
        let no = |_| false;
        assert_eq!(guard_rows(&st, 48, &g, &no)[3].value, "NO");
    }

    fn world(owned: &[i32], enemies: &[(i32, u8)]) -> Vec<u8> {
        let mut st = vec![0u8; 80 * 9];
        for &o in owned {
            st[9 * o as usize] |= 1;
        }
        for &(e, n) in enemies {
            st[9 * e as usize + 1] = n;
        }
        st
    }

    #[test]
    fn neighbour_rule() {
        // Corners and edges: 0 sees 1 and 10 only; 9 does not wrap to 10; 50 / 59 have no south side.
        let st = world(&[1], &[]);
        assert!(next_to_owned(&st, 0) && next_to_owned(&st, 2) && next_to_owned(&st, 11) && !next_to_owned(&st, 10));
        let st = world(&[10], &[]);
        assert!(!next_to_owned(&st, 9), "no wrap from row 0 col 9 to row 1 col 0");
        assert!(next_to_owned(&st, 0) && next_to_owned(&st, 11) && next_to_owned(&st, 20));
        let st = world(&[9], &[]);
        assert!(!next_to_owned(&st, 10) && next_to_owned(&st, 8) && next_to_owned(&st, 19));
        let st = world(&[59], &[]);
        assert!(next_to_owned(&st, 58) && next_to_owned(&st, 49) && !next_to_owned(&st, 60) && !next_to_owned(&st, 50));
        let st = world(&[50], &[]);
        assert!(next_to_owned(&st, 40) && next_to_owned(&st, 51) && !next_to_owned(&st, 49));
        // Diagonals do not count; sectors 60.. (sea rows of the table) are never owned neighbours.
        let st = world(&[22], &[]);
        assert!(!next_to_owned(&st, 11) && !next_to_owned(&st, 33) && !next_to_owned(&st, 24));
        let mut st = world(&[], &[]);
        st[9 * 60] = 1;
        assert!(!next_to_owned(&st, 50), "sector 60 is not on the island grid");
        assert!(!next_to_owned(&st, -1) && !next_to_owned(&st, 60));
    }

    #[test]
    fn band_edges() {
        let w: Vec<&str> = (0..=9u8).map(|n| enemy_band(n).0).collect();
        assert_eq!(w, ["NONE", "FEW", "FEW", "SOME", "SOME", "SOME", "MANY", "MANY", "MANY", "MANY"]);
        assert_eq!(enemy_band(0).2, Tone::Good);
        assert_eq!(enemy_band(3).2, Tone::Warn);
        assert_eq!(enemy_band(8).2, Tone::Bad);
    }

    #[test]
    fn enemy_row_switch() {
        // Owned 48 (sector 49); 47 and 38 are next to it, 37 is not; sector 0 is owned and next to nothing owned.
        let st = world(&[48, 0], &[(47, 4), (38, 0), (37, 7), (1, 2)]);
        assert_eq!(enemy_row(&st, 47, true), row("ENEMY", "SOME  (3 - 5)", Tone::Warn));
        assert_eq!(enemy_row(&st, 38, true), row("ENEMY", "NONE  (0)", Tone::Good));
        assert_eq!(enemy_row(&st, 1, true), row("ENEMY", "FEW  (1 - 2)", Tone::Warn));
        assert_eq!(enemy_row(&st, 37, true), row("ENEMY", "UNKNOWN", Tone::Label));
        assert_eq!(enemy_row(&st, 48, true), row("ENEMY", "-", Tone::Label));
        assert_eq!(enemy_row(&st, 0, true), row("ENEMY", "-", Tone::Label));
        // Switch OFF: UNKNOWN on every sector not owned, "-" on the owned ones.
        for s in 0..60 {
            let want = if s == 48 || s == 0 { "-" } else { "UNKNOWN" };
            assert_eq!(enemy_row(&st, s, false).value, want, "sector {}", s);
        }
        // The count is never printed.
        for s in 0..60 {
            assert!(!enemy_row(&st, s, true).value.contains('4') && !enemy_row(&st, s, true).value.contains('7'));
        }
    }

    #[test]
    fn sector_mode_rows() {
        let mut st = world(&[48], &[(47, 4)]);
        st[9 * 48 + 3] = 5;
        st[9 * 48 + 4] = 2;
        st[9 * 48 + 6] = 6;
        st[9 * 48 + 7] = 2;
        st[9 * 47 + 6] = 3;
        let yes = |_: u8| true;
        let r = sector_rows(&st, 48, true, true, &yes);
        let v: Vec<(&str, &str)> = r.iter().map(|r| (r.label.as_str(), r.value.as_str())).collect();
        assert_eq!(v, [("OWNER", "MERCS"), ("ENEMY", "-"), ("TREES", "6"), ("GUARDS", "2 / 8"), ("TAPPERS", "5 / 6"),
                       ("LINK HOME", "YES")]);
        let r = sector_rows(&st, 47, true, true, &yes);
        let v: Vec<(&str, &str)> = r.iter().map(|r| (r.label.as_str(), r.value.as_str())).collect();
        assert_eq!(v, [("OWNER", "ENEMY"), ("ENEMY", "SOME  (3 - 5)"), ("TREES", "3"), ("GUARDS", "-"), ("TAPPERS", "-"),
                       ("LINK HOME", "NO")]);
        assert_eq!(r[0].tone, Tone::Bad);
        assert!(r[3..].iter().all(|r| r.tone == Tone::Label));
        let r = sector_rows(&st, 47, false, false, &yes);
        assert_eq!((r[1].value.as_str(), r[2].value.as_str(), r[2].tone), ("UNKNOWN", "?", Tone::Label));
        assert_eq!(sector_rows(&st, 48, false, false, &|_| false)[5], row("LINK HOME", "NO", Tone::Value));
        assert_eq!(sector_rows(&st, 48, false, false, &yes)[2].value, "6", "an owned sector shows its trees");
    }

    #[test]
    fn readout_and_log() {
        let v: Vec<String> = sector_readout(48, 36).iter().map(|r| r.value.clone()).collect();
        assert_eq!(v, ["49", "3 SECTORS"]);
        assert_eq!(sector_readout(48, 47)[1].value, "1 SECTOR");
        assert_eq!(sector_readout(48, 48)[1].value, "0 SECTORS");
        assert_eq!(sector_readout(0xFF, 3)[0].value, "-");
        let mut log = crate::daylog::Log::default();
        log.push(1, 8 * 60, "SQUAD MOVES FROM SECTOR 49 TO 48.");
        log.push(1, 9 * 60, "SECTOR 48 TAKEN.");
        log.push(2, 19 * 60 + 45, "ENEMY SEEN IN SECTOR 48 (4 SOLDIERS).");
        log.push(2, 20 * 60, "2 GUARDS ARRIVE IN SECTOR 48.");
        log.push(2, 21 * 60, "SECTOR 480 TAKEN.");
        log.push(3, 7 * 60, "SQUAD MOVES FROM SECTOR 48 TO 38.");
        let r = log_rows(&log, 47);
        assert_eq!(r, [("DAY 3 07:00".to_string(), "SQUAD MOVES OUT".to_string()),
                       ("DAY 2 20:00".into(), "2 GUARDS ARRIVE".into()),
                       ("DAY 2 19:45".into(), "ENEMY SEEN, 4 SOLDIERS".into()),
                       ("DAY 1 09:00".into(), "TAKEN".into())]);
        assert_eq!(log_rows(&log, 48)[0].1, "SQUAD MOVES OUT");
        assert_eq!(log_rows(&log, 37), [("DAY 3 07:00".to_string(), "SQUAD MOVES IN".to_string())]);
        assert!(log_rows(&log, 5).is_empty());
    }

    #[test]
    fn visited_flag_and_cell() {
        let mut sec = vec![0u8; 60 * 0xB1];
        sec[47 * 0xB1 + 0xA9] = 1;
        assert!(visited(&sec, 47) && !visited(&sec, 48) && !visited(&sec, 46) && !visited(&sec, 60) && !visited(&sec, -1));
        // The cell: map pixel (31 col + 6 + i, 23 row + 4 + j) -> 7 x 7 block, through the table.
        let mut map = vec![0u8; 320 * 200];
        let (x0, y0) = (31 * 7 + 6, 23 * 4 + 4);
        map[y0 * 320 + x0] = 5;
        map[(y0 + 21) * 320 + x0 + 29] = 9;
        map[(y0 - 1) * 320 + x0] = 77;   // the grid line row above: not in the picture
        map[y0 * 320 + x0 + 30] = 78;    // the grid line column right: not in the picture
        let mut dark = [0u8; 256];
        dark[5] = 50;
        dark[9] = 90;
        dark[77] = 177;
        dark[78] = 178;
        let c = cell_7x(&map, 47, &dark);
        assert_eq!(c.len(), 210 * 154);
        assert!(c[..7].iter().all(|&v| v == 50) && c[7] == 0 && c[6 * 210] == 50 && c[7 * 210] == 0);
        assert_eq!(c[153 * 210 + 209], 90);
        assert_eq!(c[147 * 210 + 203], 90);
        assert!(!c.contains(&177) && !c.contains(&178), "a grid line pixel in the picture");
    }

    #[test]
    fn dark_table_is_55_percent() {
        // Grey ramp palette: index k = (k, k, k).
        let mut pal = [0u8; 768];
        for k in 0..256 {
            pal[3 * k..3 * k + 3].copy_from_slice(&[k as u8; 3]);
        }
        let t = dark_table(&pal);
        assert_eq!((t[0], t[100], t[200], t[255]), (0, 55, 110, 140));
    }

    #[test]
    fn live_place_and_drag() {
        let cv = (960, 600);
        let l = Live::open(cv, None);
        assert_eq!(l.pos, ((960 - PIC.0) / 2, (600 - 42 - PIC.1) / 2), "first open: centred above the slot row");
        assert_eq!((l.mode, l.lock, l.drag, l.map_down), (Mode::Guards, None, None, 0));
        assert_eq!(Live::open(cv, Some((5, 7))).pos, (5, 7), "a later open keeps the last place");
        assert_eq!(Live::open(cv, Some((900, -3))).pos, (960 - PIC.0, 0), "kept on the canvas");
        // Drag: the window follows the mouse and stops at each canvas edge.
        assert_eq!(drag_to((100, 100), (110, 105), (130, 95), cv), (120, 90));
        assert_eq!(drag_to((100, 100), (110, 105), (-500, -500), cv), (0, 0));
        assert_eq!(drag_to((100, 100), (110, 105), (5000, 5000), cv), (960 - PIC.0, 600 - PIC.1));
        assert_eq!(clamp_pos((10, 10), (500, 200)), (0, 0), "a canvas smaller than the window: the corner");
    }

    #[test]
    fn hits_and_map_mouse() {
        let pos = (100, 50);
        let at = |x: i32, y: i32| hit(pos, (pos.0 + O + x, pos.1 + O + y));
        assert_eq!(at(-2, 30), Hit::Outside);
        assert_eq!(at(WIN.0 + 1, 30), Hit::Outside);
        assert_eq!(at(-1, 30), Hit::Plate, "the outline is part of the window");
        assert_eq!(at(200, 0), Hit::Title);
        assert_eq!(at(200, 13), Hit::Title);
        assert_eq!(at(200, 14), Hit::Plate);
        for (k, r) in BUTTONS.iter().enumerate() {
            assert_eq!(at(r.0, r.1), Hit::Button(k));
            assert_eq!(at(r.0 + r.2 - 1, r.1 + r.3 - 1), Hit::Button(k));
        }
        assert_eq!(at(MAP_AT.0, MAP_AT.1), Hit::Map(0, 0));
        assert_eq!(at(MAP_AT.0 + 319, MAP_AT.1 + 141), Hit::Map(319, 141));
        assert_eq!(at(MAP_AT.0 + 320, MAP_AT.1), Hit::Plate);
        assert_eq!(at(MAP_AT.0, MAP_AT.1 + 142), Hit::Plate);
        // The map pixel goes to the logic as it is; every other place = below the map, not the start button.
        assert_eq!(map_mouse(Hit::Map(40, 30)), (40, 30));
        for h in [Hit::Outside, Hit::Title, Hit::Button(2), Hit::Plate] {
            let (x, y) = map_mouse(h);
            assert!(y >= 141 && !((281..=306).contains(&x) && (176..=191).contains(&y)), "{:?}", h);
            assert_eq!(crate::island::sector_at(x, y), -1);
        }
        // The warp of the open lands on the same map pixel.
        for m in [(3, 3), (34, 26), (319, 141)] {
            assert_eq!(hit(pos, map_canvas(pos, m)), Hit::Map(m.0, m.1));
        }
    }

    #[test]
    fn shown_sector_rule5() {
        assert_eq!(shown_sector(Mode::Sector, Some(12), 30, 5), Some(12), "SECTOR: the lock wins");
        assert_eq!(shown_sector(Mode::Guards, Some(12), 30, 5), Some(30), "GUARDS: the hover, no lock");
        assert_eq!(shown_sector(Mode::Sector, None, 30, 5), Some(30));
        assert_eq!(shown_sector(Mode::Guards, None, 60, 5), Some(5), "no hover: the squad's sector");
        assert_eq!(shown_sector(Mode::Guards, None, -1, 60), None);
    }

    #[test]
    fn lock_frame_and_rgb() {
        let mut pal = [0u8; 768];
        pal[3..6].copy_from_slice(&[255, 255, 255]);
        pal[6..9].copy_from_slice(&[10, 20, 30]);
        let mut pic = vec![2u8; (PIC.0 * PIC.1) as usize];
        draw_lock(&mut pic, &pal, 11);
        let (x0, y0) = (O + MAP_AT.0 + 3 + 31, O + MAP_AT.1 + 3 + 23);
        let px = |x: i32, y: i32| pic[(y * PIC.0 + x) as usize];
        assert_eq!((px(x0, y0), px(x0 + 31, y0 + 23), px(x0 + 15, y0), px(x0, y0 + 12)), (1, 1, 1, 1));
        assert_eq!((px(x0 + 1, y0 + 1), px(x0 + 32, y0), px(x0 - 1, y0)), (2, 2, 2));
        // The picture over the canvas: pixels under it change, the rest stays; parts off the canvas are cut.
        let cv = (700, 300);
        let bg = vec![7u8; (3 * cv.0 * cv.1) as usize];
        let out = over_rgb(&bg, cv, &pic, &pal, (200, 100));
        let at = |x: i32, y: i32| &out[3 * (y * cv.0 + x) as usize..3 * (y * cv.0 + x) as usize + 3];
        assert_eq!(at(200 + 5, 100 + 30), &pal[6..9]);
        assert_eq!(at(199, 100), &[7, 7, 7]);
        assert_eq!(at(200 + PIC.0, 100), &[7, 7, 7]);
        assert_eq!(over_rgb(&bg, cv, &pic, &pal, (650, 280)).len(), bg.len());
    }
}
