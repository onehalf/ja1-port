//! #98 mod `ui_revamp` slice 1 "Wide field" (Insert #15017; port mod, not in the original, default off): the tactical
//! screen on a big canvas of game pixels with a big map view, a fixed layout (mock D on #98) and an 8-tile edge band.
//! This file holds the rules that need no drawing: the canvas scale, the fixed layout, the view in tiles, the logic
//! view, the 1.13b view a save writes, the band's neighbour sectors and the palette table of a neighbour tileset.
//! Mod off = none of this runs (the 1.13b path draws as before).

/// The tile size in game pixels (tactical_map.md).
pub const TILE_W: i32 = 16;
pub const TILE_H: i32 = 14;
/// The sector side in tiles.
pub const MAP: i32 = 56;
/// Insert #15017 rule 4: the view is at most 56 x 56 tiles.
pub const VIEW_CAP: i32 = 56;
/// Insert #15017 rule 6: the view may go 8 tiles past each sector edge (display only).
pub const BAND: i32 = 8;
/// Insert #15017 rule 1: the scales of the setup row "Scale" (auto picks one of these too).
pub const SCALES: std::ops::RangeInclusive<u32> = 2..=8;
/// Insert #15017 rule 1: the smallest canvas the mod works on, and the height auto aims for.
pub const MIN_CANVAS: (u32, u32) = (640, 360);
pub const AUTO_HEIGHT: u32 = 540;
/// The 1.13b view (mode 1, 14 x 12 tiles) that a save writes with the mod on (Insert #15017 rule 5).
pub const SAVE_VIEW: (i32, i32) = (14, 12);
/// The island grid: 10 sectors across, 6 down; sector n = 1 + 10 * row + column (the world's cur_sector + 1).
pub const GRID: (i32, i32) = (10, 6);

/// The canvas of window `win` at scale `s`: floor(window / s) game pixels.
pub fn canvas(win: (u32, u32), s: u32) -> (u32, u32) {
    (win.0 / s.max(1), win.1 / s.max(1))
}

/// True when scale `s` is a setup scale and gives a canvas of at least 640 x 360 on window `win`.
pub fn scale_fits(win: (u32, u32), s: u32) -> bool {
    let (w, h) = canvas(win, s);
    SCALES.contains(&s) && w >= MIN_CANVAS.0 && h >= MIN_CANVAS.1
}

/// Insert #15017 rule 1, "auto": the largest setup scale with a canvas height of at least 540; if none, the largest
/// with a height of at least 360. None = the canvas is under 640 x 360 at every scale: the mod does nothing on this
/// window size.
pub fn auto_scale(win: (u32, u32)) -> Option<u32> {
    let best = |min_h: u32| SCALES.rev().find(|&s| canvas(win, s).1 >= min_h);
    best(AUTO_HEIGHT).or_else(|| best(MIN_CANVAS.1)).filter(|&s| scale_fits(win, s))
}

/// The scale in use: `pick` = the setup row (None = auto). A picked scale that does not fit falls back to the nearest
/// scale that fits (so a smaller window never shows a canvas under 640 x 360).
pub fn scale(win: (u32, u32), pick: Option<u32>) -> Option<u32> {
    match pick {
        None => auto_scale(win),
        Some(p) => {
            let p = p.clamp(*SCALES.start(), *SCALES.end());
            (*SCALES.start()..=p).rev().find(|&s| scale_fits(win, s))
        }
    }
}

/// Insert #15017 rule 1, Ctrl + wheel: scale `s` one step bigger (`up`, = a smaller canvas) or smaller, inside the
/// setup scales and the 640 x 360 floor. Returns `s` when the step would leave those limits.
pub fn scale_step(win: (u32, u32), s: u32, up: bool) -> u32 {
    let n = if up { s + 1 } else { s.saturating_sub(1) };
    if scale_fits(win, n) { n } else { s }
}

/// #98 Insert #15468 rule 1: the map zooms (window pixels per map pixel), apart from the UI scale `s`.
pub const ZOOMS: std::ops::RangeInclusive<u32> = 1..=8;

/// Insert #15468: the map area at zoom `z` in map pixels (floor(window / z)); the map covers the whole window.
pub fn map_area(win: (u32, u32), z: u32) -> (u32, u32) {
    canvas(win, z)
}

/// The view of the map area at zoom `z` before the 56-tile cap (cols, rows).
fn open_tiles(win: (u32, u32), z: u32) -> (i32, i32) {
    let (w, h) = map_area(win, z);
    ((w as i32 + TILE_W - 1) / TILE_W, (h as i32 + TILE_H - 1) / TILE_H)
}

/// Insert #15468 rule 4: zoom `z` is allowed on window `win` when it is in ZOOMS and still shows more map than zoom
/// z + 1 on one axis or more: a step out stops where the view would pass the 56-tile cap (Insert #15017 rule 4) on
/// both axes (past it only stone grows, so that step is no step).
pub fn zoom_fits(win: (u32, u32), z: u32) -> bool {
    if !ZOOMS.contains(&z) {
        return false;
    }
    let (c, r) = open_tiles(win, z + 1);
    z == *ZOOMS.end() || c < VIEW_CAP || r < VIEW_CAP
}

/// Insert #15468 rules 2 + 4: zoom `z` one step closer (`closer`: PgDn, Ctrl + wheel up) or out (PgUp, Ctrl + wheel
/// down). Returns `z` when the step would leave the limits (no step = no change).
pub fn zoom_step(win: (u32, u32), z: u32, closer: bool) -> u32 {
    let n = if closer { z + 1 } else { z.saturating_sub(1) };
    if zoom_fits(win, n) { n } else { z }
}

/// Insert #15468 rules 1 + 8: the zoom in use: `pick` = ja1.cfg `map_zoom` (0 = follow the UI scale `s`); a zoom out
/// of the limits moves to the nearest allowed one (a closer zoom always fits).
pub fn zoom_of(win: (u32, u32), pick: u32, s: u32) -> u32 {
    let z = if pick == 0 { s } else { pick }.clamp(*ZOOMS.start(), *ZOOMS.end());
    (z..=*ZOOMS.end()).find(|&z| zoom_fits(win, z)).unwrap_or(*ZOOMS.end())
}

/// Insert #15468 rule 7: the pixel of the shown view image under window pixel (px, py) at zoom `z` (the view sits at
/// `Layout::view_at` of the map area); it may lie off the view (stone).
pub fn map_pixel(win: (u32, u32), z: u32, (px, py): (i32, i32)) -> (i32, i32) {
    let (w, h) = map_area(win, z);
    let (vx, vy) = Layout::new(w, h).view_at();
    let (ox, oy) = map_origin(win, z);
    let z = z.max(1) as i32;
    ((px - ox).div_euclid(z) - vx, (py - oy).div_euclid(z) - vy)
}

/// Insert #15468 part 2: the map area's top-left window pixel at zoom `z` (centred, as the UI canvas at `s`; at z = s
/// the two match).
pub fn map_origin(win: (u32, u32), z: u32) -> (i32, i32) {
    let (w, h) = map_area(win, z);
    let z = z.max(1) as i32;
    ((win.0 as i32 - w as i32 * z) / 2, (win.1 as i32 - h as i32 * z) / 2)
}

/// Insert #15468 rule 7: the UI canvas pixel under window pixel (px, py) at UI scale `s`.
pub fn ui_pixel(s: u32, (px, py): (i32, i32)) -> (i32, i32) {
    let s = s.max(1) as i32;
    (px.div_euclid(s), py.div_euclid(s))
}

/// Insert #15468 rule 5, a key step: the shown view (c0, r0, cols, rows) at zoom `z` with the tile at the centre of
/// `view` kept at the centre (then clamped, rule 6 of #15017).
pub fn zoom_keep_centre(win: (u32, u32), z: u32, view: (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    let (c0, r0, cols, rows) = view;
    let (w, h) = map_area(win, z);
    Layout::new(w, h).shown_view(c0 + cols / 2, r0 + rows / 2)
}

/// Insert #15468 rule 5, Ctrl + wheel: the shown view at zoom `to` that keeps the tile under window pixel `at` (at
/// zoom `from`, view `view`) under the pointer, then clamped. A pointer off the view keeps the nearest view tile.
pub fn zoom_keep_pointer(win: (u32, u32), from: u32, to: u32, view: (i32, i32, i32, i32), at: (i32, i32)) -> (i32, i32, i32, i32) {
    let (c0, r0, cols, rows) = view;
    let (mx, my) = map_pixel(win, from, at);
    let (tc, tr) = (c0 + mx.div_euclid(TILE_W).clamp(0, cols - 1), r0 + my.div_euclid(TILE_H).clamp(0, rows - 1));
    let (w, h) = map_area(win, to);
    let (ncols, nrows) = Layout::new(w, h).view_tiles();
    let (nx, ny) = map_pixel(win, to, at);
    let (kc, kr) = (nx.div_euclid(TILE_W).clamp(0, ncols - 1), ny.div_euclid(TILE_H).clamp(0, nrows - 1));
    (clamp_shown(tc - kc, ncols), clamp_shown(tr - kr, nrows), ncols, nrows)
}

/// Insert #15017 rule 3 (mock D): the fixed places on a canvas of w x h game pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub w: i32,
    pub h: i32,
    /// The retail 320 x 14 top strip, centred at the top.
    pub strip: (i32, i32),
    /// The hand item box (left bottom corner).
    pub hand: (i32, i32),
    /// The map area: x, y, w, h = the whole canvas (mock D: the strip, the slots and the hand box lie over the map).
    pub area: (i32, i32, i32, i32),
    /// Insert #15263 part 2a: the UI surfaces on the canvas (`add_surface`; the router `surface_at` reads them).
    /// #107 event_log (Insert #15255 + #15261): the log window is the `SurfaceId::Log` card, a hole in the map.
    pub surfaces: [Option<Surface>; SURFACES],
    /// Insert #15263 part 2c: the minimap shows (the log window then starts below the MAP tab).
    pub map_open: bool,
    /// Insert #15732 B24 (the maintainer: "the held weapon square on bottom left needs to show the offhand item"): the second
    /// hand box = the 1.13b bottom strip's box 6 (frame (272, 182), 48 x 18, entry 1); Insert #15780: beside the hand box.
    pub hand2: (i32, i32),
    /// #98 Insert #15785 (B24 b, mock v2 c15782): the vest pocket column (the 1.13b strip's boxes 1..5) is open above
    /// the hand box; the expand button sits on top of it (`pocket_rect`, `pocket_button_rect`).
    pub pockets: bool,
    /// Insert #15269: the part of the map that no strip, slot row or hand box covers (x0, y0, x1, y1). On a map
    /// layout at a zoom apart from the UI scale (Insert #15468 part 2) it is the UI's part in map pixels.
    pub clear: (i32, i32, i32, i32),
}

/// Insert #15263 part 2a: the kind of a UI surface on the canvas. A surface draws on the canvas after `compose`
/// (canvas pixels, not into the 320 x 200 frame).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceKind {
    /// Draws in world pixels on the big view (as the cursor pass); input goes on to the map under it.
    MapOverlay,
    /// Draws on merc slot k at `Layout::slot(k)`; input goes on to the slot.
    SlotOverlay(u8),
    /// A row docked to a canvas edge: a hole in the map.
    Bar,
    /// A box with a size (`place_card` keeps it in the view, away from the edge scroll strip): a hole in the map.
    Card,
}

impl SurfaceKind {
    /// A press that starts on a hole never reaches the game; the pointer there is the arrow (the #15255 rule).
    pub fn hole(self) -> bool {
        matches!(self, SurfaceKind::Bar | SurfaceKind::Card)
    }
    /// The router order: a card over a bar over the overlays.
    pub fn z(self) -> u8 {
        match self {
            SurfaceKind::MapOverlay => 0,
            SurfaceKind::SlotOverlay(_) => 1,
            SurfaceKind::Bar => 2,
            SurfaceKind::Card => 3,
        }
    }
}

/// Which UI part a surface is (slice 2b adds the mod cards here).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceId {
    /// #107 event_log: the log window.
    Log,
    /// #79 spotted_eye: the mark card of a slot (Insert #15263 part 2b).
    Mark,
    /// #83 enemy_row: the hover card of a strip socket (Insert #15263 part 2b).
    Enemy,
    /// #80 hold_hint: the hint box of a right hold (Insert #15263 part 2b).
    Hint,
    /// #82 help_card: the H card (Insert #15263 part 2b).
    Help,
    /// Insert #15263 part 2c (D2 / D3): the LOG tab of the tab bar (shows with `event_log` on; it opens the log window).
    TabLog,
    /// Insert #15263 part 2c: the MAP tab (it opens the minimap).
    TabMap,
    /// Insert #15263 part 2c: the minimap panel.
    MiniMap,
    /// Insert #15263 part 2c (b): the ACT tab (it opens the action bar).
    TabAct,
    /// Insert #15263 part 2c (b): button k of the action bar (`ACT_BUTTONS`).
    ActButton(u8),
    /// Insert #15513 part 3: the F10 / MENU -> OPT control panel (its text centred on the canvas, the map shows round
    /// and under it).
    Panel,
    /// Insert #15513 part 3: a question box (ABORT / RESTART, Y / N boxes; `question::BOX`) centred on the canvas.
    Question,
    /// Insert #15513 part 3: the #97 menu_bar MENU list, under the canvas strip as the 1.13b list under the strip.
    MenuList,
    /// Insert #15513 part 3: the traverse popup (TRAV button / key T).
    Trav,
    /// Plan D part 2 (#98 Insert #15658): the tactical message box (a dark card centred on the canvas).
    Message,
    /// #98 Insert #15785: the expand button of the vest pocket column (`pocket_button_rect`).
    PocketButton,
    /// Plan D part 2 (#98 Insert #15658): the battle box of a sector battle (a dark card centred on the canvas).
    Battle,
    /// Plan D part 2 (#98 Insert #15658): a debug page (level 4, Ctrl+P / Shift+click): its text as a clear card.
    Debug,
    /// Plan D part 2 (#98 Insert #15658): the op 71 picture (drown / injection) that grows over a merc's slot.
    AnimPopup,
    /// Plan D part 2 B11 (#98 Insert #15658): the face box of a speech balloon (over its merc's slot, or centred).
    BalloonFace,
    /// Plan D part 2 B11: the text of a speech balloon (above its face box).
    BalloonText,
    /// A surface with no own hit word yet (`Hit::Surface`).
    Other(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Surface {
    pub id: SurfaceId,
    pub kind: SurfaceKind,
    /// x, y, w, h in canvas pixels.
    pub rect: (i32, i32, i32, i32),
}

/// The most surfaces on one canvas: every id at once (9 single ids + the action bar buttons) with room to spare. A full
/// list drops a new surface silently (2026-12-01: 12 dropped the 10th action bar button, so a press there walked).
pub const SURFACES: usize = 24;

/// The slot row: 8 slots in one row at the bottom, 48 pixels apart, 42 pixels high.
/// The slot row's left edge when the centred row would overlap the hand box (48 wide): 2 px right of it.
pub const SLOT_X0: i32 = 50;
pub const SLOT_DX: i32 = 48;
pub const SLOT_ROW_H: i32 = 42;
pub const STRIP_H: i32 = 14;
pub const HAND_H: i32 = 18;
/// Insert #15732 B24: the 1.13b frame x of the bottom strip's box 6 (the second hand, panel.md "Clicks on the bottom
/// strip": edge 272); the second hand box shows frame x 272..319.
pub const HAND2_FX: i32 = 272;
/// #98 Insert #15785: the 1.13b frame x range of the strip's boxes 1..5 (the vest pockets; the box finder takes the
/// largest k with x >= edge[k] - 1, edges 49, 94, 139, 184, 229, 272): x0 and width per box.
pub const POCKET_FX: [(i32, i32); 5] = [(48, 45), (93, 45), (138, 45), (183, 45), (228, 43)];

thread_local! { static POCKETS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }

/// #98 Insert #15785: whether the vest pocket column is open (ui_revamp on and the expand button pressed; not saved).
pub fn pockets_open() -> bool {
    pockets_open_if(on(), POCKETS.with(|c| c.get()))
}

/// pockets_open with the ui_revamp switch and the button state given (unit tests: the switch is process-wide).
fn pockets_open_if(on: bool, pressed: bool) -> bool {
    on && pressed
}

/// The expand button press: open / close the pocket column; the stderr line for the log.
pub fn pockets_toggle() -> String {
    let now = !POCKETS.with(|c| c.get());
    POCKETS.with(|c| c.set(now));
    format!("pocket column {}", now as u8)
}

/// Pocket box j (0..5 = strip box j + 1) of the open column: one column above the hand box, box 1 on top.
pub fn pocket_rect(l: &Layout, j: usize) -> (i32, i32, i32, i32) {
    (l.hand.0, l.hand.1 - (5 - j as i32) * HAND_H, POCKET_FX[j].1, HAND_H)
}

/// The expand button (the ACT tab face with no text, 26 x 12): closed on top of the hand box, open on top of the
/// column (1 pixel gap).
pub fn pocket_button_rect(l: &Layout, open: bool) -> (i32, i32, i32, i32) {
    let top = if open { pocket_rect(l, 0).1 } else { l.hand.1 };
    (l.hand.0, top - 1 - TAB_H, tab_w(POCKET_LABEL), TAB_H)
}

/// #98 Insert #15785 rule 4: what a mouse press does while an item waits on the pointer from the strip (1.13b
/// cursor_drop) and the wide canvas sets no mouse limit (rule 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeldPress {
    /// A box of the hand row or the open pocket column: the 1.13b strip click (frame rows 182..199).
    Take,
    /// Anywhere else (map, action bar, top strip, faces, expand button, other windows): nothing happens.
    Refuse,
    /// A right press outside the boxes: the item goes back to the box it came from (CursorItemBack? 0x53660).
    Back,
}

/// `HeldPress` of a press at game point `p` (None = no game point); `hole` = a canvas part with its own press (tab,
/// action button, expand button, mini map).
pub fn held_press(p: Option<GamePx>, hole: bool, right: bool) -> HeldPress {
    let row = !hole && matches!(p, Some(GamePx::Frame(fx, fy)) if (0..320).contains(&fx) && (182..200).contains(&fy));
    match (row, right) {
        (true, _) => HeldPress::Take,
        (false, true) => HeldPress::Back,
        (false, false) => HeldPress::Refuse,
    }
}

/// The expand button's label: three blanks give the ACT tab's width with only its triangle.
pub const POCKET_LABEL: &str = "   ";

impl Layout {
    pub fn new(w: u32, h: u32) -> Layout {
        let (w, h) = (w as i32, h as i32);
        Layout { w, h, strip: ((w - 320) / 2, 0), hand: (0, h - HAND_H), hand2: (48, h - HAND_H), pockets: false, area: (0, 0, w, h), surfaces: [None; SURFACES], map_open: false,
                 clear: (0, STRIP_H, w, h - SLOT_ROW_H.max(HAND_H)) }
    }

    /// Insert #15263 part 2a: put surface `s` on the canvas (the same id replaces the old one; a full list drops it).
    pub fn add_surface(&mut self, s: Surface) {
        if let Some(o) = self.surfaces.iter_mut().find(|o| o.is_some_and(|o| o.id == s.id)) {
            *o = Some(s);
        } else if let Some(o) = self.surfaces.iter_mut().find(|o| o.is_none()) {
            *o = Some(s);
        }
    }

    /// The log window rect when it shows (the `SurfaceId::Log` surface).
    pub fn log(&self) -> Option<(i32, i32, i32, i32)> {
        self.surfaces.iter().flatten().find(|s| s.id == SurfaceId::Log).map(|s| s.rect)
    }

    /// #107: the log window as a card surface at `log_rect` (`on` = it shows; off removes it).
    pub fn set_log(&mut self, on: bool) {
        if on {
            self.add_surface(Surface { id: SurfaceId::Log, kind: SurfaceKind::Card, rect: log_rect(self) });
        } else {
            for o in self.surfaces.iter_mut() {
                if o.is_some_and(|o| o.id == SurfaceId::Log) {
                    *o = None;
                }
            }
        }
    }

    /// Slot k (0..8) at (`slot_x0` + 48 k, h - 42): left slots 0..3, then right slots 4..7.
    pub fn slot(&self, k: usize) -> (i32, i32) {
        (self.slot_x0() + SLOT_DX * k as i32, self.h - SLOT_ROW_H)
    }

    /// Insert #15647 B13 (the maintainer: "the merc row at the bottom is off center"): the slot row's left edge. The 8 slots
    /// are centred on the canvas width; a row that would overlap the hand box starts 2 px right of it (`SLOT_X0`).
    pub fn slot_x0(&self) -> i32 {
        ((self.w - 8 * SLOT_DX) / 2).max(SLOT_X0)
    }

    /// The shown view in tiles (cols, rows): it covers the map area, capped at 56 x 56.
    pub fn view_tiles(&self) -> (i32, i32) {
        let (_, _, aw, ah) = self.area;
        (((aw + TILE_W - 1) / TILE_W).clamp(1, VIEW_CAP), ((ah + TILE_H - 1) / TILE_H).clamp(1, VIEW_CAP))
    }

    /// The shown view (c0, r0, cols, rows) of this canvas centred on tile (cc, cr), kept inside the sector plus the
    /// band (`clamp_shown`).
    pub fn shown_view(&self, cc: i32, cr: i32) -> (i32, i32, i32, i32) {
        let (cols, rows) = self.view_tiles();
        (clamp_shown(cc - cols / 2, cols), clamp_shown(cr - rows / 2, rows), cols, rows)
    }

    /// The view's top-left pixel on the canvas: centred in the map area (stone fills a gap when the cap is hit).
    pub fn view_at(&self) -> (i32, i32) {
        let (ax, ay, aw, ah) = self.area;
        let (c, r) = self.view_tiles();
        (ax + ((aw - c * TILE_W) / 2).max(0), ay + ((ah - r * TILE_H) / 2).max(0))
    }
}

/// Rule 6: the first tile of a shown view of `n` tiles kept inside the sector plus the band on each side.
pub fn clamp_shown(c0: i32, n: i32) -> i32 {
    let (lo, hi) = (-BAND, (MAP + BAND - n).max(-BAND));
    if n >= MAP + 2 * BAND { (MAP - n) / 2 } else { c0.clamp(lo, hi) }
}

/// Rule 5 (decision 2, c15011): the logic view = the shown view (first tile c0, n tiles) clamped inside the sector,
/// as (first tile, tiles). The band is display only.
pub fn logic_span(c0: i32, n: i32) -> (i32, i32) {
    let a = c0.clamp(0, MAP);
    let b = (c0 + n).clamp(0, MAP);
    (a, (b - a).max(0))
}

/// The logic view of a shown view (tiles c0, r0, cols, rows) as the world's view_x/y/w/h pixels.
pub fn logic_view(c0: i32, r0: i32, cols: i32, rows: i32) -> (i32, i32, i32, i32) {
    let (lc, lw) = logic_span(c0, cols);
    let (lr, lh) = logic_span(r0, rows);
    (TILE_W * lc, TILE_H * lr, TILE_W * lw, TILE_H * lh)
}

/// Rule 5, saves: the 1.13b view (mode 1, 224 x 168) that a quick or day save writes, around the centre of the view
/// (view_x, view_y, view_w, view_h pixels), on tile corners and clamped onto the sector. A save then loads with the
/// mod off.
pub fn save_view(view: (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    let (x, y, w, h) = view;
    let (sc, sr) = SAVE_VIEW;
    let cc = (x + w / 2).div_euclid(TILE_W);
    let cr = (y + h / 2).div_euclid(TILE_H);
    let c0 = (cc - sc / 2).clamp(0, MAP - sc);
    let r0 = (cr - sr / 2).clamp(0, MAP - sr);
    (TILE_W * c0, TILE_H * r0, TILE_W * sc, TILE_H * sr)
}

/// Rule 6: the sector beside sector `n` (1..=60) at step (dc, dr) (each -1, 0 or 1; corners too); None past the
/// 10 x 6 grid (the band there = checker over black). Left and right stay in the same grid row.
pub fn neighbour(n: i32, dc: i32, dr: i32) -> Option<i32> {
    let (gw, gh) = GRID;
    if !(1..=gw * gh).contains(&n) {
        return None;
    }
    let (c, r) = ((n - 1) % gw + dc, (n - 1) / gw + dr);
    if (0..gw).contains(&c) && (0..gh).contains(&r) { Some(1 + r * gw + c) } else { None }
}

/// Rule 6: the band's sector step of tile (c, r) of the current sector's frame (tiles past an edge give -1 or 1).
pub fn band_step(c: i32, r: i32) -> (i32, i32) {
    let s = |v: i32| if v < 0 { -1 } else if v >= MAP { 1 } else { 0 };
    (s(c), s(r))
}

/// Rule 6: the retail checker over the band: a pixel at canvas (x, y) with (x + y) odd becomes black.
pub fn checker_black(x: i32, y: i32) -> bool {
    (x + y) & 1 != 0
}

/// Rule 6: the 256-entry table from palette `from` (a neighbour tileset, 6-bit RGB) to the nearest colour of palette
/// `to` (the current one). A colour equal at the same index keeps its index, so the same palette = identity.
pub fn colour_table(from: &[u8; 768], to: &[u8; 768]) -> [u8; 256] {
    let mut t = [0u8; 256];
    for (k, out) in t.iter_mut().enumerate() {
        let c = &from[3 * k..3 * k + 3];
        if &to[3 * k..3 * k + 3] == c {
            *out = k as u8;
            continue;
        }
        let d = |j: usize| -> i32 { (0..3).map(|i| (to[3 * j + i] as i32 - c[i] as i32).pow(2)).sum() };
        *out = (0..256).min_by_key(|&j| d(j)).unwrap_or(0) as u8;
    }
    t
}

/// The shown view of `cols` x `rows` tiles with first tile (c0, r0) (`clamp_shown` already applied) as palette
/// indexes, 16 * cols x 14 * rows: the logic view (the sector part) drawn in the wide back buffer with the 1.13b
/// passes, the band black (slice 1b draws the neighbour terrain and the checker there). The world's view_x/y/w/h are
/// set to the logic view first (rule 5), so the soldier texts and the cursor see the view the logic uses.
#[allow(clippy::too_many_arguments)]
pub fn view_image(iso: &str, exe: &str, w: &mut crate::world::World, tileset: u8, (c0, r0, cols, rows): (i32, i32, i32, i32),
                  cursor: Option<&mut crate::cursor::CursorState>, banner: Option<(&str, u8)>) -> Result<Vec<u8>, i32> {
    let (vx, vy, vw, vh) = logic_view(c0, r0, cols, rows);
    (w.view_x, w.view_y, w.view_w, w.view_h) = (vx, vy, vw, vh);
    let (lc, lr, lw, lh) = (vx / TILE_W, vy / TILE_H, vw / TILE_W, vh / TILE_H);
    let (pw, ph) = ((TILE_W * cols) as usize, (TILE_H * rows) as usize);
    let mut out = vec![0u8; pw * ph];
    if lw == 0 || lh == 0 {
        VIEW_TOP.with(|t| t.borrow_mut().clear());
        return Ok(out);
    }
    // Insert #15647 B7: with band rows above the sector (lr > r0) keep the back buffer margin over map row 0 too.
    let top = (TILE_H * (lr - r0)).min(crate::render::WIN_Y);
    let part = crate::render::with_wide(lw, lh, || {
        crate::render::with_top(top, || crate::enter::render_world_cursor(iso, exe, w, tileset, lc, lr, lw, lh, cursor, banner, None))
    })?;
    let (dx, dy) = ((TILE_W * (lc - c0)) as usize, (TILE_H * (lr - r0)) as usize);
    let lw = (TILE_W * lw) as usize;
    let top = if part.len() == lw * (TILE_H * lh + top) as usize { top as usize } else { 0 };
    let mut over = Vec::new();
    for (y, row) in part.chunks_exact(lw).enumerate() {
        if y < top {
            let at = (dy + y - top) * pw + dx;
            over.extend(row.iter().enumerate().filter(|(_, &v)| v != 0).map(|(x, &v)| (at + x, v)));
            continue;
        }
        let at = (dy + y - top) * pw + dx;
        out[at..at + lw].copy_from_slice(row);
    }
    VIEW_TOP.with(|t| *t.borrow_mut() = over);
    Ok(out)
}

thread_local! {
    /// Insert #15647 B7: the pixels (index in the shown view, colour) that the last `view_image` drew above map row 0
    /// (a soldier, tree or wall of row 0 that rises over the north edge). They go over the band (`top_over`).
    static VIEW_TOP: std::cell::RefCell<Vec<(usize, u8)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Insert #15647 B7 (#98 ui_revamp: "mercs right up against the north map edge get cut off"): draws the part of the
/// last `view_image` that rises above map row 0 over the band in `out` (call it after the band is drawn).
pub fn top_over(out: &mut [u8]) {
    VIEW_TOP.with(|t| {
        for &(i, v) in t.borrow().iter() {
            if let Some(d) = out.get_mut(i) {
                *d = v;
            }
        }
    });
}

/// Rule 6, slice 1b: the band of the shown view `sv` in `out` (16 * cols x 14 * rows, the sector part already drawn):
/// each neighbour sector's static TERRAIN.DAT tiles (no soldiers, items, doors or blown walls) in its own tileset,
/// mapped to `tileset`'s palette by `colour_table`, then the retail checker over the whole band ((x + y) odd = black,
/// `at` = the view's place on the canvas). Past the 10 x 6 grid: checker over black.
pub fn draw_band(iso: &str, exe: &str, sector: i32, tileset: u8, sv: (i32, i32, i32, i32), at: (i32, i32), out: &mut [u8])
                 -> Result<(), i32> {
    let (c0, r0, cols, rows) = sv;
    let pw = (TILE_W * cols) as usize;
    let (c, e) = (crate::common(iso)?, crate::exe_tables(exe)?);
    let to = crate::palette(iso, tileset as i32)?;
    for dr in -1..=1 {
        for dc in -1..=1 {
            if (dc, dr) == (0, 0) {
                continue;
            }
            // The part of the shown view in this neighbour (current sector's tile frame).
            let span = |d: i32, v0: i32, n: i32| {
                let (lo, hi) = match d { -1 => (-BAND, 0), 0 => (0, MAP), _ => (MAP, MAP + BAND) };
                let (a, b) = (v0.max(lo), (v0 + n).min(hi));
                (a < b).then_some((a, b - a))
            };
            let (Some((ac, nc)), Some((ar, nr))) = (span(dc, c0, cols), span(dr, r0, rows)) else { continue };
            let Some(nb) = neighbour(sector, dc, dr) else { continue };
            let ts = c.tileset(nb as usize);
            let t = crate::tileset_data(iso, ts)?;
            let table = colour_table(&crate::palette(iso, ts as i32)?, &to);
            let scene = crate::render::Scene { common: &c, exe: &e, ts: &t, sector: nb as usize, c0: ac - MAP * dc,
                r0: ar - MAP * dr, cols: nc, rows: nr, tilemap: None, soldiers: None, cursor: None, lines: Vec::new(),
                portraits: None, fx: None, shadows: true, roofs: true, dark: None, ground: None };
            let part = crate::render::with_wide(nc, nr, || scene.window());
            let (dx, dy) = ((TILE_W * (ac - c0)) as usize, (TILE_H * (ar - r0)) as usize);
            let w = (TILE_W * nc) as usize;
            for (y, row) in part.chunks_exact(w).enumerate() {
                let o = (dy + y) * pw + dx;
                for (d, &v) in out[o..o + w].iter_mut().zip(row) {
                    *d = table[v as usize];
                }
            }
        }
    }
    for (i, v) in out.iter_mut().enumerate() {
        let (x, y) = ((i % pw) as i32, (i / pw) as i32);
        let (tc, tr) = (c0 + x.div_euclid(TILE_W), r0 + y.div_euclid(TILE_H));
        if band_step(tc, tr) != (0, 0) && checker_black(at.0 + x, at.1 + y) {
            *v = 0;
        }
    }
    Ok(())
}

/// Rule 3 (mock D): the canvas of layout `l`: `fill` (stone) where nothing else draws, the shown view `view`
/// (vw x vh pixels) at `l.view_at()`, then over it the 1.13b frame's top strip, the 8 slots in one row and the hand
/// item box, cut 1:1 out of `frame` (the 320 x 200 1.13b tactical frame: view at (48, 14), left slots 0..3 at x 0,
/// right slots 4..7 at x 272, each 48 x 42 from y 14; the hand box at (0, 182), 48 x 18).
pub fn compose(l: &Layout, frame: &[u8], view: &[u8], vw: i32, vh: i32, fill: impl Fn(i32, i32) -> u8) -> Vec<u8> {
    let (w, h) = (l.w, l.h);
    let mut c: Vec<u8> = (0..w * h).map(|i| fill(i % w, i / w)).collect();
    let mut blit = |src: &[u8], sw: i32, (sx, sy, bw, bh): (i32, i32, i32, i32), (dx, dy): (i32, i32)| {
        for y in 0..bh {
            for x in 0..bw {
                let (tx, ty) = (dx + x, dy + y);
                if (0..w).contains(&tx) && (0..h).contains(&ty) {
                    if let Some(&v) = src.get(((sy + y) * sw + sx + x) as usize) {
                        c[(ty * w + tx) as usize] = v;
                    }
                }
            }
        }
    };
    blit(view, vw, (0, 0, vw, vh), l.view_at());
    if frame.len() >= 320 * 200 {
        blit(frame, 320, (0, 0, 320, STRIP_H), l.strip);
        for k in 0..8 {
            let (dx, dy) = l.slot(k);
            // Insert #15647 B4: the right slots are drawn in the left layout (panel::slot_column), so a 1:1 cut.
            blit(frame, 320, (slot_frame_x(k), 14 + SLOT_ROW_H * (k as i32 % 4), SLOT_DX, SLOT_ROW_H), (dx, dy));
        }
        blit(frame, 320, (0, 182, 48, HAND_H), l.hand);
        blit(frame, 320, (HAND2_FX, 182, 48, HAND_H), l.hand2);
        if l.pockets {
            for (j, &(fx, fw)) in POCKET_FX.iter().enumerate() {
                let r = pocket_rect(l, j);
                blit(frame, 320, (fx, 182, fw, HAND_H), (r.0, r.1));
            }
        }
    }
    c
}

/// The 1.13b frame x of slot k's left edge (left slots 0..3 at x 0, right slots 4..7 at x 272).
pub fn slot_frame_x(k: usize) -> i32 {
    if k < 4 { 0 } else { 272 }
}

/// Rules 3, 6 and 8: what a canvas pixel is over. The 1.13b parts give the pixel of the 320 x 200 1.13b frame they
/// come from (so the 1.13b hit tests of the strip, the slots and the hand box work as they are).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    /// The top strip; the 1.13b frame pixel (x, y).
    Strip(i32, i32),
    /// Slot k; the 1.13b frame pixel.
    Slot(usize, i32, i32),
    /// The hand item box; the 1.13b frame pixel.
    Hand(i32, i32),
    /// The sector part of the view: the map tile (column, row) and the pixel in the logic view (view_x/y origin).
    Map { col: i32, row: i32, vx: i32, vy: i32 },
    /// The edge band (rule 6: a click there does nothing, the pointer is the arrow).
    Band,
    /// The stone round a capped view.
    Stone,
    /// #107 event_log: the log window (as the band: a click there does nothing, the pointer is the arrow).
    Log,
    /// Insert #15263 part 2a: another hole surface (`surface_at`): no game point, the pointer is the arrow.
    Surface(SurfaceId),
}

/// #107 event_log, mock 3 (Insert #15261): the log window at the right side of the view, `LOG_W` wide, from y `LOG_Y`
/// down to 4 pixels above the slot row (28 lines at 640 x 360; it grows with the canvas), `LOG_MARGIN` from the right
/// edge so the edge scroll strip (`EDGE`) stays free.
pub const LOG_W: i32 = 204;
pub const LOG_Y: i32 = 82;
pub const LOG_MARGIN: i32 = EDGE + 2;

/// Insert #15263 part 2c (mock D3): a tab of the tab bar is `TAB_H` high, 4 pixels per letter + 14 wide (5 before the
/// label, the arrow and its margin after it).
pub const TAB_H: i32 = 12;

/// The width of a tab with `label`.
pub fn tab_w(label: &str) -> i32 {
    4 * label.len() as i32 + 14
}

/// Insert #15263 part 2c: the LOG tab sits 1 pixel above the log window place, its right edge on the window's right
/// edge (the same place open or closed, so a second click closes what the first opened).
pub fn log_tab_rect(l: &Layout) -> (i32, i32, i32, i32) {
    let (x, y, w, _) = log_rect(l);
    let tw = tab_w("LOG");
    (x + w - tw, y - TAB_H - 1, tw, TAB_H)
}

/// Insert #15263 part 2c, mock D3 (#98 c15015): the slot wood of the ui_revamp buttons and tabs, measured from a merc
/// slot: 3 wood tones, the edge line, the light and dark bevel, the engraved letters and their light copy.
pub const TAB_WOOD: [(u8, u8, u8); 3] = [(113, 73, 44), (117, 81, 52), (109, 60, 36)];
pub const TAB_EDGE: (u8, u8, u8) = (52, 20, 0);
pub const TAB_HI: (u8, u8, u8) = (146, 109, 73);
pub const TAB_LO: (u8, u8, u8) = (60, 28, 8);
pub const TAB_INK: (u8, u8, u8) = (16, 20, 4);
pub const TAB_INK_HI: (u8, u8, u8) = (186, 146, 113);

/// The wood tone index of face pixel (x, y) (the mock's pattern: 5 steps over the 3 tones).
fn wood_tone(x: i32, y: i32) -> usize {
    [0, 1, 2, 0, 1][((x * 7 + y * 13 + (x * y) % 5) % 5) as usize]
}

/// Insert #15263 part 2c: a tab of the tab bar at (x, y) of the painter buffer (`tab_w(label)` x `TAB_H`): the D3 wood
/// face, the label engraved (ink with its light copy 1 pixel down-right), and a 3-row arrow made of pixels: up when
/// the tab can open, down when it can close. `pal` = the palette the canvas shows with.
pub fn draw_tab(p: &mut crate::panel::Painter, pal: &[u8; 768], (x, y): (i32, i32), label: &str, open: bool) {
    let n = |c: (u8, u8, u8)| crate::mapdesk::nearest(pal, c);
    let wood = TAB_WOOD.map(n);
    let (edge, hi, lo, ink, ink_hi) = (n(TAB_EDGE), n(TAB_HI), n(TAB_LO), n(TAB_INK), n(TAB_INK_HI));
    let (w, h) = (tab_w(label), TAB_H);
    for yy in 0..h {
        for xx in 0..w {
            let c = if xx == 0 || yy == 0 || xx == w - 1 || yy == h - 1 {
                edge
            } else if (xx == 1 && yy <= h - 2) || (yy == 1 && xx <= w - 2) {
                hi
            } else if (xx >= 2 && yy == h - 2) || (yy >= 2 && xx == w - 2) {
                lo
            } else {
                wood[wood_tone(xx, yy)]
            };
            p.put(x + xx, y + yy, c);
        }
    }
    // Font 0 draws one row above its y: the letter tops at y + 3.
    p.text(label.as_bytes(), x + 5, y + 5, false, ink_hi, 0, 0);
    p.text(label.as_bytes(), x + 4, y + 4, false, ink, 0, 0);
    let (ax, ay) = (x + w - 8, y + 4);
    for k in 0..3 {
        let r = if open { 2 - k } else { k };
        for i in -r..=r {
            p.put(ax + 1 + i, ay + k + 1, ink);
        }
    }
}

/// Insert #15263 part 2c (b), the action bar of #98 c15014: each button gives the game the retail key of its action,
/// in the same input path as the key (no new rule, no new AP cost). First cut: the two key actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActButton {
    /// Alt + left click on the selected merc (cursor.rs Alt branch: posture code 6 crouch / 7 stand).
    Crouch,
    /// Shift + left press on the map (cursor.md "Clicks": the walk with Shift is a sneak, ja1_move_order sneak = 1):
    /// a latch; while it is lit, the window adds Shift to the left presses on the map in walk mode.
    Sneak,
    /// A right press on the last bottom strip box (panel.md "Clicks on the bottom strip": x >= 271 = box 6, the two
    /// hands swap; StripClick 0x54F3C through play.strip_click, the same Input::Strip as that press).
    Swap,
    /// The inventory screen's mouth click with the first canteen / water of entries 0..11 (ja1_act_item kind 0:
    /// `drink_item`, 5 AP), the item put back after.
    Drink,
    /// The inventory screen's body click with the first camouflage kit (ja1_act_item kind 1: `camouflage_item`, 10 AP).
    Camo,
    /// The switch view's MAX AIM switch of the selected merc (byte +0x16A; play.switch_press + switch_release).
    MaxAim,
    /// The switch view's RSV PTS switch (byte +0x16B).
    RsvPts,
    /// Space: the next merc (TacticalKeyHandler route NextMerc).
    Next,
    /// Enter: the next seen enemy, in a fight (route NextEnemy).
    Enemy,
    /// The right button look (cursor.md "Clicks", right step 3.2: a right hold with the mouse 11+ pixels down, then
    /// the release): the overview (Set mode 0). The window gives the game that hold on the selected merc's tile.
    Look,
}

pub const ACT_BUTTONS: [ActButton; 10] = [ActButton::Crouch, ActButton::Sneak, ActButton::Swap, ActButton::Drink, ActButton::Camo, ActButton::MaxAim, ActButton::RsvPts, ActButton::Next, ActButton::Enemy, ActButton::Look];

impl ActButton {
    pub fn label(self) -> &'static str {
        match self {
            ActButton::Crouch => "CROUCH",
            ActButton::Sneak => "SNEAK",
            ActButton::Swap => "SWAP",
            ActButton::Drink => "DRINK",
            ActButton::Camo => "CAMO",
            ActButton::MaxAim => "MAX AIM",
            ActButton::RsvPts => "RSV PTS",
            ActButton::Next => "NEXT",
            ActButton::Enemy => "ENEMY",
            ActButton::Look => "LOOK",
        }
    }

    /// The retail key of the action (as a DOS key byte: 32 Space, 13 Enter); None = a click action.
    pub fn key(self) -> Option<u8> {
        match self {
            ActButton::Crouch | ActButton::Sneak | ActButton::Swap | ActButton::Drink | ActButton::Camo | ActButton::MaxAim | ActButton::RsvPts
            | ActButton::Look => None,
            ActButton::Next => Some(b' '),
            ActButton::Enemy => Some(13),
        }
    }

    /// The switch view switch of the action (0 max aim, 1 rsv pts: byte +0x16A + i); None = no switch.
    pub fn switch(self) -> Option<usize> {
        match self {
            ActButton::MaxAim => Some(0),
            ActButton::RsvPts => Some(1),
            _ => None,
        }
    }

    /// The `ja1_act_item` kind of the action (0 drink, 1 camouflage); None = no item action.
    pub fn item_kind(self) -> Option<i32> {
        match self {
            ActButton::Drink => Some(0),
            ActButton::Camo => Some(1),
            _ => None,
        }
    }
}

/// Whether DRINK (`kind` 0) / CAMO (1) can run for merc `r`: a merc slot, nothing on the item cursor (`held` = its
/// type byte: the inventory screen's mouth / body click takes the held item), and an entry 0..11 with a canteen or
/// water (0x41 / 0x4F) or a camouflage kit (0x47), the entries `ja1_act_item` takes. False = the button is grey.
pub fn item_possible(soldiers: &[u8], r: usize, held: u8, kind: i32) -> bool {
    let rec = crate::soldier::REC;
    let fits = |t: u8| if kind == 0 { t == 0x41 || t == 0x4F } else { kind == 1 && t == 0x47 };
    r < 8 && held == 0 && (0..12).any(|e| soldiers.get(r * rec + 12 * e).is_some_and(|&t| fits(t)))
}

/// The CROUCH button's label: the next posture (mock: "label shows the next posture"); anim word 5 = crouched, so the
/// Alt click stands the merc up (code 7).
pub fn crouch_label(anim: u16) -> &'static str {
    if anim == 5 { "STAND" } else { "CROUCH" }
}

/// The current animation word of soldier record `r` (cursor.rs `anim_word_of`: the word at 0x1E8 + 2 * byte 0x1F3,
/// which may reach into the next record); 0 off the records.
pub fn anim_word(soldiers: &[u8], r: usize) -> u16 {
    let rec = crate::soldier::REC;
    let Some(&k) = soldiers.get(r * rec + 0x1F3) else { return 0 };
    let i = r * rec + 0x1E8 + 2 * k as usize;
    if r >= 48 || i + 1 >= soldiers.len().min(48 * rec) {
        return 0;
    }
    u16::from_le_bytes([soldiers[i], soldiers[i + 1]])
}

/// Whether the Alt click on the selected merc `r` changes the posture (cursor.rs: anim word >= 4 and not in water:
/// ground byte 0x1B2 >= 0x6C unless the object byte 0x1B4 is 0x1C or 0x1F). False = the CROUCH button is grey.
pub fn crouch_possible(soldiers: &[u8], r: usize) -> bool {
    let rec = crate::soldier::REC;
    let (Some(&g), Some(&o)) = (soldiers.get(r * rec + 0x1B2), soldiers.get(r * rec + 0x1B4)) else { return false };
    r < 8 && anim_word(soldiers, r) >= 4 && !(g >= 0x6C && o != 0x1C && o != 0x1F)
}

/// The strip x of the SWAP press: inside the last bottom box (StripClick box 6 = mouse x >= 271).
pub const SWAP_X: i32 = 290;

/// Whether a right press on the last bottom box swaps the hands of merc `r` (StripClick 0x54F3C: hp byte 0x183 >= 15,
/// in play byte 0x138, and an item in the second hand, item 1 type at 12; with no item there the press opens the
/// inventory screen instead). False = the SWAP button is grey.
pub fn swap_possible(soldiers: &[u8], r: usize) -> bool {
    let rec = crate::soldier::REC;
    let b = |o: usize| soldiers.get(r * rec + o).copied().unwrap_or(0);
    r < 8 && b(0x183) as i8 >= 15 && b(0x138) != 0 && b(12) != 0
}

static SNEAK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The SNEAK button press: the latch flips; gives the new state.
pub fn sneak_toggle() -> bool {
    !SNEAK.fetch_xor(true, std::sync::atomic::Ordering::Relaxed)
}

/// Whether the SNEAK latch adds Shift now: lit, and the action bar shows (a closed bar = no latch), cursor mode 1
/// (the walk cursor: the latch is for walk clicks only).
pub fn sneak_shift(cursor_mode: u8) -> bool {
    SNEAK.load(std::sync::atomic::Ordering::Relaxed) && act_bar_shown() && cursor_mode == 1
}

/// Whether the SNEAK latch is lit (the gold frame).
pub fn sneak_lit() -> bool {
    SNEAK.load(std::sync::atomic::Ordering::Relaxed)
}

/// Whether a right hold can end in a look now (cursor.md "Clicks", right button: cursor mode 3 or value 0x94 gives
/// the tile popup instead of the hold; the overview (view mode 0) takes a right press as the overview click).
/// False = the LOOK button is grey.
pub fn look_possible(cursor_mode: u8, cursor_value: u8, view_mode: u8) -> bool {
    cursor_mode != 3 && cursor_value != 0x94 && view_mode != 0
}

/// The gold frame of an action bar button that is on (mock D3 GOLDF: the selected slot's frame gold).
pub const ACT_GOLD: (u8, u8, u8) = (203, 162, 4);

/// Insert #15732 B23 (the maintainer: "the quick action bar should be justified across the merc portrait width, there's
/// currently a bit of space on the left side"): the 10 buttons share the slot row's width (8 slots x 48 = 384
/// pixels), so a button face is 38 or 39 x 12. `ACT_W` = the narrowest face: the longest label, 7 letters = 28
/// pixels, keeps 4 clear columns or more each side.
pub const ACT_W: i32 = 8 * SLOT_DX / ACT_BUTTONS.len() as i32;

/// The action bar row: one pixel above the slot row (mock D3: y = canvas h - 42 - 13).
fn act_y(l: &Layout) -> i32 {
    l.h - SLOT_ROW_H - TAB_H - 1
}

/// Insert #15706 part 2 (B5, the maintainer: "it needs to be in line with the merc bar, it is off center") and Insert #15732 B23:
/// the action bar's left edge = the slot row's left edge (slot 0's left edge); its right edge = slot 7's right edge
/// (`act_x1`). The log window stops above the bar where they would meet (`log_rect`).
pub fn act_x0(l: &Layout) -> i32 {
    l.slot_x0()
}

/// The action bar's right edge (exclusive): slot 7's right edge.
pub fn act_x1(l: &Layout) -> i32 {
    l.slot_x0() + 8 * SLOT_DX
}

/// Button k of the action bar: button k's left edge = `act_x0` + k x 384 / 10 (rounded down), so the 10 faces are 38 or
/// 39 pixels wide and fill the slot row's width with no gap.
pub fn act_button_rect(l: &Layout, k: usize) -> (i32, i32, i32, i32) {
    let n = ACT_BUTTONS.len() as i32;
    let at = |k: i32| act_x0(l) + k * (act_x1(l) - act_x0(l)) / n;
    (at(k as i32), act_y(l), at(k as i32 + 1) - at(k as i32), TAB_H)
}

/// The ACT tab: closed at the action bar's left edge; open 2 pixels right of the last button.
pub fn act_tab_rect(l: &Layout, open: bool) -> (i32, i32, i32, i32) {
    let x = if open { act_x1(l) + 2 } else { act_x0(l) };
    (x, act_y(l), tab_w("ACT"), TAB_H)
}

/// Whether the action bar shows (ui_revamp on and the ACT tab open: the live switch `act_bar`).
pub fn act_bar_shown() -> bool {
    on() && crate::config::live::get("act_bar", || crate::config::read::act_bar(std::env::var("JA1_ACT_BAR").ok().as_deref()))
}

/// The ACT tab press: open / close the action bar; the stderr line for the log.
pub fn act_bar_toggle() -> String {
    let now = !act_bar_shown();
    let r = crate::config::live::set("act_bar", now);
    format!("action bar {}{}", now as u8, if r.is_err() { " (config not written)" } else { "" })
}

/// An action bar button at (x, y) of the painter buffer (`w` x `TAB_H`): the D3 wood face, the label engraved and
/// centred (4 pixels per letter); `on` (a switch that is on) = the gold frame of the selected slot round it; `grey`
/// (the action cannot run now) = the retail checker over it.
pub fn draw_act_button(p: &mut crate::panel::Painter, pal: &[u8; 768], (x, y): (i32, i32), w: i32, label: &str, on: bool, grey: bool) {
    let n = |c: (u8, u8, u8)| crate::mapdesk::nearest(pal, c);
    let wood = TAB_WOOD.map(n);
    let (edge, hi, lo, ink, ink_hi, black) = (n(TAB_EDGE), n(TAB_HI), n(TAB_LO), n(TAB_INK), n(TAB_INK_HI), n((0, 0, 0)));
    let h = TAB_H;
    for yy in 0..h {
        for xx in 0..w {
            let c = if xx == 0 || yy == 0 || xx == w - 1 || yy == h - 1 {
                edge
            } else if (xx == 1 && yy <= h - 2) || (yy == 1 && xx <= w - 2) {
                hi
            } else if (xx >= 2 && yy == h - 2) || (yy >= 2 && xx == w - 2) {
                lo
            } else {
                wood[wood_tone(xx, yy)]
            };
            p.put(x + xx, y + yy, c);
        }
    }
    let _ = (ink_hi, ink);
    if on {
        let gold = n(ACT_GOLD);
        for xx in 0..w {
            p.put(x + xx, y, gold);
            p.put(x + xx, y + h - 1, gold);
        }
        for yy in 0..h {
            p.put(x, y + yy, gold);
            p.put(x + w - 1, y + yy, gold);
        }
    }
    if grey {
        for yy in 0..h {
            for xx in 0..w {
                if (xx + yy) % 2 == 1 {
                    p.put(x + xx, y + yy, black);
                }
            }
        }
    }
    // Insert #15647 B5 (the maintainer: "the quick action menu is unreadable due to the small dark on dark font"): the label in
    // light ink with a dark shadow 1 pixel down-right, drawn last (over the checker of a grey button too), so the
    // ink keeps a contrast of 4.5 or more against the wood in every state. Font 0 (the tab font) draws one row above
    // its y: the letter tops at y + 3.
    let tx = x + (w - 4 * label.len() as i32) / 2;
    p.text(label.as_bytes(), tx + 1, y + 5, false, n(TAB_LO), 0, 0);
    p.text(label.as_bytes(), tx, y + 4, false, n(ACT_INK), 0, 0);
}

/// Insert #15647 B5: the action bar label ink (light, on the dark wood).
pub const ACT_INK: (u8, u8, u8) = (240, 224, 176);

/// The WCAG contrast ratio of two colours (relative luminance, sRGB): 1 .. 21.
pub fn contrast((a, b): ((u8, u8, u8), (u8, u8, u8))) -> f64 {
    let lum = |(r, g, b): (u8, u8, u8)| {
        let f = |v: u8| {
            let c = v as f64 / 255.0;
            if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b)
    };
    let (la, lb) = (lum(a), lum(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// Insert #15263 part 2c (mock D2 / D3): the minimap is the sector terrain at 1/8 of its pixels (896 x 784 -> 112 x
/// 98: one tile = 2 x 1.75 pixels), in a 2-pixel wood frame at the top right of the canvas, under the top strip line.
pub const MINI_W: i32 = 112;
pub const MINI_H: i32 = 98;

/// The minimap panel rect (map + frame) on layout `l`.
pub fn map_rect(l: &Layout) -> (i32, i32, i32, i32) {
    let (w, h) = (MINI_W + 4, MINI_H + 4);
    (l.w - LOG_MARGIN - w, STRIP_H + 4, w, h)
}

/// The MAP tab: closed at the top right corner (where the panel opens), open 1 pixel under the panel, left edge on it.
pub fn map_tab_rect(l: &Layout) -> (i32, i32, i32, i32) {
    let tw = tab_w("MAP");
    if l.map_open {
        let (x, y, _, h) = map_rect(l);
        (x, y + h + 1, tw, TAB_H)
    } else {
        (l.w - LOG_MARGIN - tw, STRIP_H + 4, tw, TAB_H)
    }
}

/// The log window rect (x, y, w, h) on layout `l` (with the minimap open it starts under the MAP tab and the LOG tab).
pub fn log_rect(l: &Layout) -> (i32, i32, i32, i32) {
    let x = l.w - LOG_W - LOG_MARGIN;
    // Insert #15706 part 2: where the open action bar reaches the log's column (a narrow canvas), the log ends 2 px
    // above the bar row.
    let bar_end = act_tab_rect(l, true);
    let bottom = if bar_end.0 + bar_end.2 > x { act_y(l) - 2 } else { l.h - SLOT_ROW_H - 4 };
    let top = if l.map_open {
        let (_, ty, _, th) = map_tab_rect(l);
        ty + th + 1 + TAB_H + 1
    } else {
        LOG_Y
    };
    (x, top, LOG_W, (bottom - top).max(16))
}

/// Whether the minimap shows (ui_revamp on and the MAP tab open: the live switch `mini_map`).
pub fn mini_map_shown() -> bool {
    on() && crate::config::live::get("mini_map", || crate::config::read::mini_map(std::env::var("JA1_MINI_MAP").ok().as_deref()))
}

/// The MAP tab press: open / close the minimap; the stderr line for the log.
pub fn mini_map_toggle() -> String {
    let now = !mini_map_shown();
    let r = crate::config::live::set("mini_map", now);
    format!("minimap {}{}", now as u8, if r.is_err() { " (config not written)" } else { "" })
}

/// The minimap pixel of tile (col, row) (top-left of its 2 x 2 dot).
pub fn mini_px(col: i32, row: i32) -> (i32, i32) {
    (2 * col, row * 7 / 4)
}

/// Insert #15263 part 2c (a): the tile (col, row) under canvas pixel (x, y) of the minimap panel on layout `l` (the
/// inverse of `mini_px`); None outside the map part (the wood frame is no tile).
pub fn mini_tile(l: &Layout, x: i32, y: i32) -> Option<(i32, i32)> {
    let (mx, my, _, _) = map_rect(l);
    let (px, py) = (x - mx - 2, y - my - 2);
    if !(0..MINI_W).contains(&px) || !(0..MINI_H).contains(&py) {
        return None;
    }
    Some(((px / 2).min(MAP - 1), ((4 * py + 3) / 7).min(MAP - 1)))
}

static MINI_JUMP: std::sync::Mutex<Option<(i32, i32)>> = std::sync::Mutex::new(None);

/// Insert #15263 part 2c (a): a left press on the minimap asks the shown view to centre on tile `t` (the window does
/// it in its next pass, as a view jump: only the view moves).
pub fn mini_jump_set(t: (i32, i32)) {
    *MINI_JUMP.lock().unwrap_or_else(|e| e.into_inner()) = Some(t);
}

/// The minimap jump asked since the last call, then none.
pub fn take_mini_jump() -> Option<(i32, i32)> {
    MINI_JUMP.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// The shown view's first tile after a minimap jump to tile `t`: the shown view centred on it (`shown_view`, kept in
/// the sector plus the band). Display only: the logic view follows as for every jump.
pub fn mini_jump_corner(l: &Layout, t: (i32, i32)) -> (i32, i32) {
    let v = l.shown_view(t.0, t.1);
    (v.0, v.1)
}

static VIEW_SET: std::sync::Mutex<Option<(i32, i32)>> = std::sync::Mutex::new(None);

/// Plan D part 4 (#98 Insert #15658, B15): the shown view's first tile at the end of a view slide (SlideViewToTile?
/// 0x3F578: a focus, the enemy interrupt, the enemies' turn). The window takes it in its next pass in place of
/// `follow_logic`, so the slide is the only view move: no second move follows it.
pub fn view_set(c: (i32, i32)) {
    *VIEW_SET.lock().unwrap_or_else(|e| e.into_inner()) = Some(c);
}

/// The corner set by `view_set` since the last call, then none.
pub fn take_view_set() -> Option<(i32, i32)> {
    VIEW_SET.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// B15: the shown view's first tile at the end of a slide: centred on the slide's tile (`tile` >= 0, row * 56 + col),
/// kept in the sector plus the band; with no tile, centred on the logic view at the slide's end (`end` pixel corner,
/// `size` pixels), as `follow_logic` does for a jump.
pub fn slide_corner(l: &Layout, tile: i32, end: (i32, i32), size: (i32, i32)) -> (i32, i32) {
    let t = if tile >= 0 {
        (tile % MAP, tile / MAP)
    } else {
        ((end.0 + size.0 / 2).div_euclid(TILE_W), (end.1 + size.1 / 2).div_euclid(TILE_H))
    };
    mini_jump_corner(l, t)
}

/// B15: the shown view's first tile at step `i` of `n` of a slide from corner `a` to corner `b`: an even share of the
/// way a step (rounded), so the last step ends on `b`.
pub fn slide_step_corner(a: (i32, i32), b: (i32, i32), i: u32, n: u32) -> (i32, i32) {
    let n = n.max(1) as f64;
    let i = (i as f64).min(n);
    let f = |p: i32, q: i32| p + ((q - p) as f64 * i / n).round() as i32;
    (f(a.0, b.0), f(a.1, b.1))
}

/// The sector terrain at 1/8 (`MINI_W` x `MINI_H`): the static TERRAIN.DAT tiles of `sector` (1-based, as
/// `enter::view_sector`; Insert #15647 B8: the 0-based world sector drew the sector before) (no soldiers, no items:
/// the minimap shows no unseen enemy and no item), each 8 x 8 block as its most common colour.
pub fn mini_terrain(iso: &str, exe: &str, sector: usize, tileset: u8) -> Result<Vec<u8>, i32> {
    let (c, e) = (crate::common(iso)?, crate::exe_tables(exe)?);
    let t = crate::tileset_data(iso, tileset)?;
    let scene = crate::render::Scene { common: &c, exe: &e, ts: &t, sector, c0: 0, r0: 0, cols: MAP,
        rows: MAP, tilemap: None, soldiers: None, cursor: None, lines: Vec::new(), portraits: None, fx: None,
        shadows: true, roofs: true, dark: None, ground: None };
    let full = crate::render::with_wide(MAP, MAP, || scene.window());
    Ok(mini_of(&full, (TILE_W * MAP) as usize))
}

/// Each 8 x 8 block of picture `full` (rows of `fw`) as its most common colour (ties: the lower index).
pub fn mini_of(full: &[u8], fw: usize) -> Vec<u8> {
    let mut out = vec![0u8; (MINI_W * MINI_H) as usize];
    for by in 0..MINI_H as usize {
        for bx in 0..MINI_W as usize {
            let mut n = [0u16; 256];
            for y in 8 * by..8 * by + 8 {
                for x in 8 * bx..8 * bx + 8 {
                    if let Some(&v) = full.get(y * fw + x) {
                        n[v as usize] += 1;
                    }
                }
            }
            let best = (0..256).max_by_key(|&i| (n[i], std::cmp::Reverse(i))).unwrap_or(0);
            out[by * MINI_W as usize + bx] = best as u8;
        }
    }
    out
}

/// The minimap panel pixels (`map_rect` size): the D3 wood frame, the terrain, the shown view `sv` as a 1-pixel frame
/// (light ink), the mercs (yellow 2 x 2 dots) and the seen enemies (red), tiles as (col, row).
pub fn draw_minimap(pal: &[u8; 768], terrain: &[u8], sv: (i32, i32, i32, i32), mercs: &[(i32, i32)], enemies: &[(i32, i32)]) -> Vec<u8> {
    let n = |c: (u8, u8, u8)| crate::mapdesk::nearest(pal, c);
    let (w, h) = (MINI_W + 4, MINI_H + 4);
    let mut px = vec![0u8; (w * h) as usize];
    let (edge, hi, lo) = (n(TAB_EDGE), n(TAB_HI), n(TAB_LO));
    for y in 0..h {
        for x in 0..w {
            px[(y * w + x) as usize] = if x == 0 || y == 0 || x == w - 1 || y == h - 1 {
                edge
            } else if x == 1 || y == 1 {
                hi
            } else if x == w - 2 || y == h - 2 {
                lo
            } else {
                terrain.get(((y - 2) * MINI_W + x - 2) as usize).copied().unwrap_or(0)
            };
        }
    }
    let mut put = |x: i32, y: i32, c: u8| {
        if (0..MINI_W).contains(&x) && (0..MINI_H).contains(&y) {
            px[((y + 2) * w + x + 2) as usize] = c;
        }
    };
    let frame = n(TAB_INK_HI);
    let (c0, r0, cols, rows) = sv;
    let (x0, y0) = mini_px(c0.max(0), r0.max(0));
    let (x1, y1) = mini_px((c0 + cols).min(MAP), (r0 + rows).min(MAP));
    for x in x0..x1 {
        put(x, y0, frame);
        put(x, y1 - 1, frame);
    }
    for y in y0..y1 {
        put(x0, y, frame);
        put(x1 - 1, y, frame);
    }
    for (list, c) in [(mercs, n((255, 255, 80))), (enemies, n((230, 30, 30)))] {
        for &(col, row) in list {
            let (x, y) = mini_px(col, row);
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                put(x + dx, y + dy, c);
            }
        }
    }
    px
}

/// Paste `px` (rect w x h, rows of w) into canvas `cv` (rows of `cw`) at rect (x, y); parts outside are dropped.
pub fn paste(cv: &mut [u8], cw: i32, (x, y, w, h): (i32, i32, i32, i32), px: &[u8]) {
    let ch = if cw > 0 { cv.len() as i32 / cw } else { 0 };
    for yy in 0..h {
        for xx in 0..w {
            let (cx, cy) = (x + xx, y + yy);
            if (0..cw).contains(&cx) && (0..ch).contains(&cy) {
                if let Some(&v) = px.get((yy * w + xx) as usize) {
                    cv[(cy * cw + cx) as usize] = v;
                }
            }
        }
    }
}

/// Insert #15513 part 2: `paste` with index 0 clear (the held item picture at the pointer); `mask` (the UI layer of a
/// zoomed canvas) gets true only where a pixel lands.
pub fn paste_clear(cv: &mut [u8], mut mask: Option<&mut [bool]>, cw: i32, (x, y, w, h): (i32, i32, i32, i32), px: &[u8]) {
    let ch = if cw > 0 { cv.len() as i32 / cw } else { 0 };
    for yy in 0..h {
        for xx in 0..w {
            let (cx, cy) = (x + xx, y + yy);
            match px.get((yy * w + xx) as usize) {
                Some(&v) if v != 0 && (0..cw).contains(&cx) && (0..ch).contains(&cy) => {
                    let i = (cy * cw + cx) as usize;
                    cv[i] = v;
                    if let Some(m) = mask.as_deref_mut() {
                        m[i] = true;
                    }
                }
                _ => {}
            }
        }
    }
}

/// Plan D part 2 (#98 Insert #15658): paste `px` (rows of r.2) at rect `r` of a `cw`-wide canvas; pixel index 0
/// darkens the canvas pixel under it with table `t` (the tactical message box, msgbox.rs `tactical_card`).
pub fn paste_dark(cv: &mut [u8], cw: i32, (x, y, w, h): (i32, i32, i32, i32), px: &[u8], t: &[u8; 256]) {
    let ch = if cw > 0 { cv.len() as i32 / cw } else { 0 };
    for yy in 0..h {
        for xx in 0..w {
            let (cx, cy) = (x + xx, y + yy);
            if let (Some(&v), true) = (px.get((yy * w + xx) as usize), (0..cw).contains(&cx) && (0..ch).contains(&cy)) {
                let i = (cy * cw + cx) as usize;
                cv[i] = if v == 0 { t[cv[i] as usize] } else { v };
            }
        }
    }
}

/// `paste_dark` on the UI layer `ui` (mask `mask`) of a zoomed map: a 0 pixel darkens the pixel the window shows
/// there (`flat`, see `flat_canvas`); every pixel of the rect becomes a UI pixel.
pub fn paste_dark_on(ui: &mut [u8], mask: &mut [bool], flat: &[u8], cw: i32, (x, y, w, h): (i32, i32, i32, i32),
                     px: &[u8], t: &[u8; 256]) {
    let ch = if cw > 0 { ui.len() as i32 / cw } else { 0 };
    for yy in 0..h {
        for xx in 0..w {
            let (cx, cy) = (x + xx, y + yy);
            if let (Some(&v), true) = (px.get((yy * w + xx) as usize), (0..cw).contains(&cx) && (0..ch).contains(&cy)) {
                let i = (cy * cw + cx) as usize;
                ui[i] = if v == 0 { t[flat.get(i).copied().unwrap_or(0) as usize] } else { v };
                mask[i] = true;
            }
        }
    }
}

/// Insert #15263 part 2a, the router: the top hole surface (`SurfaceKind::hole`) under canvas pixel (x, y): the
/// highest `z`, and of equal ones the one added last.
pub fn surface_at(l: &Layout, x: i32, y: i32) -> Option<Surface> {
    let mut top: Option<Surface> = None;
    for s in l.surfaces.iter().flatten() {
        let (rx, ry, rw, rh) = s.rect;
        if s.kind.hole() && (rx..rx + rw).contains(&x) && (ry..ry + rh).contains(&y) && top.is_none_or(|t| s.kind.z() >= t.kind.z()) {
            top = Some(*s);
        }
    }
    top
}

/// Insert #15263 part 2a: a card of w x h at the wanted top-left `want`, kept inside the canvas and `LOG_MARGIN`
/// (the edge scroll strip + 2) from each edge, and below the top strip.
pub fn place_card(l: &Layout, (w, h): (i32, i32), want: (i32, i32)) -> (i32, i32, i32, i32) {
    let x = want.0.clamp(LOG_MARGIN, (l.w - LOG_MARGIN - w).max(LOG_MARGIN));
    let y = want.1.clamp(STRIP_H.max(LOG_MARGIN), (l.h - LOG_MARGIN - h).max(STRIP_H.max(LOG_MARGIN)));
    (x, y, w, h)
}

/// Plan D part 2 (#98 Insert #15658): the canvas rect of a frame of the op 71 picture (popup.rs) of merc slot k. In
/// 1.13b it grows round the slot point (x + 24, y + 23) of the side column (`r` = its frame rect); on the canvas it
/// grows round the same point of slot k in the slot row, kept inside the canvas (`place_card`: a big frame rises
/// above the row).
pub fn anim_popup_place(l: &Layout, k: usize, r: (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    let fo = (if k < 4 { 0 } else { 272 }, STRIP_H + SLOT_ROW_H * (k as i32 % 4));
    let (cx, cy) = l.slot(k);
    place_card(l, (r.2, r.3), (cx + r.0 - fo.0, cy + r.1 - fo.1))
}

/// Plan D part 2 B11 (#98 Insert #15658, the maintainer: "the balloon text is cut at the face and the balloon is off
/// centre"); Insert #15706 part 4 (B11, the maintainer: "they're buried in the merc bar, maybe they should float above the
/// merc/action bar relative to the merc who's talking"): the canvas rects of a speech balloon's face box (frame rect
/// `face`) and of its text (w x h). The face box of merc slot k stands above the action bar row (`balloon_floor`; the
/// row of the bar and its ACT tab, one pixel above the slot row), its x centred on slot k, kept inside the canvas. A
/// balloon of no slot (Santino, the guide, Brenda) is centred on the canvas. The text stands above the face box,
/// centred on it, and both stay inside the canvas; the text never overlaps the face box (it goes beside it when no
/// room is above). Only the place moves: face, text, timing and art are the 1.13b balloon's.
pub fn balloon_place(l: &Layout, slot: Option<usize>, face: (i32, i32, i32, i32), text: Option<(i32, i32)>)
                     -> ((i32, i32, i32, i32), Option<(i32, i32, i32, i32)>) {
    let floor = balloon_floor(l);
    let f = match slot {
        Some(k) => {
            let (sx, _) = l.slot(k);
            let f = place_card(l, (face.2, face.3), (sx + SLOT_DX / 2 - face.2 / 2, floor - face.3));
            (f.0, f.1.min(floor - face.3), f.2, f.3)
        }
        None => centre_card(l, (face.2, face.3)),
    };
    let t = text.map(|(w, h)| {
        let above = place_card(l, (w, h), (f.0 + f.2 / 2 - w / 2, f.1 - h - 2));
        if above.1 + h <= f.1 {
            return above;
        }
        // No room above: right of the face box, else left of it (its bottom on the face box bottom).
        let y = f.1 + f.3 - h;
        let right = place_card(l, (w, h), (f.0 + f.2 + 2, y));
        if right.0 >= f.0 + f.2 { right } else { place_card(l, (w, h), (f.0 - w - 2, y)) }
    });
    (f, t)
}

/// Insert #15706 part 4 (B11): the lowest canvas y + 1 of a merc's speech balloon: 2 pixels above the action bar row
/// (open or closed: the ACT tab stays on that row).
pub fn balloon_floor(l: &Layout) -> i32 {
    act_y(l) - 2
}

/// Insert #15263 part 2b: the mark card (w x h) of merc slot k opens ABOVE the slot, its left edge on the slot's left
/// edge, kept inside the canvas (`place_card`).
pub fn mark_card_place(l: &Layout, k: usize, (w, h): (i32, i32)) -> (i32, i32, i32, i32) {
    let (sx, sy) = l.slot(k);
    place_card(l, (w, h), (sx, sy - h - 2))
}

/// Insert #15263 part 2b: the enemy hover card (w x h, frame rect `r`) of the strip socket whose frame x is `sx`: under
/// the strip on the canvas, its left edge 1 px left of the socket (the 1.13b frame keeps it left of x 272; the canvas
/// keeps it inside the canvas only).
pub fn strip_card_place(l: &Layout, sx: i32, r: (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    place_card(l, (r.2, r.3), (l.strip.0 + sx - 1, l.strip.1 + r.1))
}

/// Insert #15263 part 2b: the part of the canvas where the hold hint box stays (the view between the top strip and the
/// slot row, `LOG_MARGIN` from the side edges).
pub fn hint_view(l: &Layout) -> (i32, i32, i32, i32) {
    (LOG_MARGIN, STRIP_H, l.w - 2 * LOG_MARGIN, l.h - SLOT_ROW_H - STRIP_H)
}

/// Insert #15263 part 2b: the first socket corner of the `enemy_row` map-corner row (menu_bar off) on the canvas: the
/// top-left corner of the big view, below the strip line as the 1.13b row (3 px under the view top), `LOG_MARGIN`
/// from the left edge.
pub fn corner_row_at() -> (i32, i32) {
    (LOG_MARGIN, STRIP_H + 3)
}

/// Insert #15732 B22: the pause clock's place on the canvas: the view's top-left corner, as in 1.13b (the clock at the
/// 1.13b window's top-left corner), 3 pixels under the enemy corner row (`corner_row_at`, 9 high) so the two never
/// meet.
pub fn clock_at() -> (i32, i32) {
    let (x, y) = corner_row_at();
    (x, y + 9 + 3)
}

/// Insert #15513 part 3: the frame pixel of canvas pixel `c` for a card at canvas rect `at` that shows the frame rect
/// with top-left `org` (same size). A canvas pixel outside the card goes to the nearest card pixel.
pub fn card_to_frame(at: (i32, i32, i32, i32), org: (i32, i32), c: (i32, i32)) -> (i32, i32) {
    let x = c.0.clamp(at.0, at.0 + at.2 - 1);
    let y = c.1.clamp(at.1, at.1 + at.3 - 1);
    (x - at.0 + org.0, y - at.1 + org.1)
}

#[cfg(test)]
mod panel_card_tests {
    /// Insert #15513 part 3: a canvas pixel maps through the card to the frame; outside it goes to the card edge.
    #[test]
    fn card_to_frame_maps_and_clamps() {
        let at = (848, 456, 224, 168);
        assert_eq!(super::card_to_frame(at, (48, 14), (848, 456)), (48, 14));
        assert_eq!(super::card_to_frame(at, (48, 14), (848 + 7, 456 + 11)), (55, 25));
        assert_eq!(super::card_to_frame(at, (48, 14), (0, 0)), (48, 14));
        assert_eq!(super::card_to_frame(at, (48, 14), (5000, 5000)), (48 + 223, 14 + 167));
    }

    /// Plan D part 3 TEST PASS (ghost check): a frame whose 1.13b view (48, 14, 224 x 168) holds only colour 0xFE gives
    /// no 0xFE pixel on the canvas (window_canvas) or the map layer (window_layers) at 5 scroll places (4 corners + the
    /// middle), z = s and z != s; the strip row of the frame still reaches the canvas.
    #[test]
    fn no_old_view_pixel_on_the_canvas() {
        let win = (1920, 1080);
        let mut frame = vec![7u8; 320 * 200];
        for y in 14..14 + 168 {
            frame[y * 320 + 48..y * 320 + 48 + 224].fill(0xFE);
        }
        let stone = vec![3u8; 64 * 64];
        for z in [2, 3] {
            for old in [(0, 0), (42, 0), (0, 44), (42, 44), (21, 22)] {
                let wd = super::Wide::of(win, Some(2), old).unwrap().with_zoom(win, z);
                let (pw, ph) = (super::TILE_W * wd.sv.2, super::TILE_H * wd.sv.3);
                let view = vec![9u8; (pw * ph) as usize];
                let (map, ui, mask) = super::window_layers(&wd, &frame, &view, &stone);
                assert!(!map.contains(&0xFE), "z {} old {:?}: an old view pixel on the map layer", z, old);
                assert!(!ui.iter().zip(&mask).any(|(&v, &m)| m && v == 0xFE), "z {} old {:?}: on the UI layer", z, old);
                assert!(map.contains(&9), "z {} old {:?}: no shown view", z, old);
                if z == 2 {
                    let cv = super::window_canvas(&wd, &frame, &view, &stone);
                    assert!(!cv.contains(&0xFE), "old {:?}: an old view pixel on the canvas", old);
                    assert!(cv.contains(&7) && cv.contains(&9), "old {:?}: no frame part or no shown view", old);
                }
            }
        }
    }

    #[test]
    fn frame_in_view_is_the_patch_mapping() {
        // Plan D part 3: the door film's frame window (frame pixel + frame_in_view = shown view pixel) puts each
        // pixel of the old 1.13b view where the old view patch put it, at z = s and z != s, after a corner move.
        for (z, corner) in [(2, None), (3, None), (2, Some((5, 7)))] {
            let win = (1920, 1080);
            let mut wd = super::Wide::of(win, Some(2), (22, 19)).unwrap().with_zoom(win, z);
            if let Some(c) = corner {
                wd = wd.with_corner(c);
            }
            let (pw, ph) = (super::TILE_W * wd.sv.2, super::TILE_H * wd.sv.3);
            // the old patch put frame pixel (48 + x, 14 + y) at shown view pixel (16 (old col - sv col) + x, ...)
            let (dx, dy) = wd.frame_in_view();
            let o = (super::TILE_W * (wd.old.0 - wd.sv.0), super::TILE_H * (wd.old.1 - wd.sv.1));
            assert!(o.0 >= 0 && o.1 >= 0 && o.0 + 224 <= pw && o.1 + 168 <= ph, "z {} corner {:?}: old view in the shown view", z, corner);
            for (fx, fy) in [(48, 14), (48 + 223, 14 + 167), (0, 0), (319, 199)] {
                assert_eq!((fx + dx, fy + dy), (o.0 + fx - 48, o.1 + fy - 14), "z {} corner {:?} frame {} {}", z, corner, fx, fy);
            }
        }
    }
}

/// Insert #15263 part 2b: the H card (w x h) centred on the big view, kept inside the canvas.
pub fn centre_card(l: &Layout, (w, h): (i32, i32)) -> (i32, i32, i32, i32) {
    place_card(l, (w, h), ((l.w - w) / 2, (l.h - h) / 2))
}

/// The hit of canvas pixel (x, y) on layout `l` with the shown view `sv` (`Layout::shown_view`).
pub fn hit(l: &Layout, sv: (i32, i32, i32, i32), x: i32, y: i32) -> Hit {
    let inside = |(rx, ry): (i32, i32), w: i32, h: i32| (rx..rx + w).contains(&x) && (ry..ry + h).contains(&y);
    // Insert #15263 part 2a: a surface lies over the strip, the slots and the map (it draws after `compose`).
    if let Some(s) = surface_at(l, x, y) {
        return match s.id {
            SurfaceId::Log => Hit::Log,
            id => Hit::Surface(id),
        };
    }
    if inside(l.strip, 320, STRIP_H) {
        return Hit::Strip(x - l.strip.0, y - l.strip.1);
    }
    for k in 0..8 {
        let p = l.slot(k);
        if inside(p, SLOT_DX, SLOT_ROW_H) {
            return Hit::Slot(k, slot_frame_x(k) + x - p.0, 14 + SLOT_ROW_H * (k as i32 % 4) + y - p.1);
        }
    }
    if inside(l.hand, 48, HAND_H) {
        return Hit::Hand(x - l.hand.0, 182 + y - l.hand.1);
    }
    if inside(l.hand2, 48, HAND_H) {
        return Hit::Hand(HAND2_FX + x - l.hand2.0, 182 + y - l.hand2.1);
    }
    if l.pockets {
        for (j, &(fx, fw)) in POCKET_FX.iter().enumerate() {
            let r = pocket_rect(l, j);
            if inside((r.0, r.1), fw, HAND_H) {
                return Hit::Hand(fx + x - r.0, 182 + y - r.1);
            }
        }
    }
    map_hit(l, sv, x, y)
}

/// The map part of `hit`: pixel (x, y) of the map area of `l` (the view, the band or the stone). Insert #15649 B16:
/// a map layer at its own zoom (`Wide::m`) takes only this part; its layout's strip, slot row and hand box are not
/// drawn (the UI layer at `s` draws them), so a map pixel there is map.
pub fn map_hit(l: &Layout, sv: (i32, i32, i32, i32), x: i32, y: i32) -> Hit {
    let (c0, r0, cols, rows) = sv;
    let at = l.view_at();
    let (px, py) = (x - at.0, y - at.1);
    if !(0..TILE_W * cols).contains(&px) || !(0..TILE_H * rows).contains(&py) || y >= l.h || x >= l.w {
        return Hit::Stone;
    }
    let (col, row) = (c0 + px / TILE_W, r0 + py / TILE_H);
    if band_step(col, row) != (0, 0) {
        return Hit::Band;
    }
    let (lx, ly, _, _) = logic_view(c0, r0, cols, rows);
    Hit::Map { col, row, vx: TILE_W * c0 + px - lx, vy: TILE_H * r0 + py - ly }
}

/// Rule 0: the `ui_revamp` setting (JA1_UI_REVAMP = 1, ja1.cfg ui_revamp; default off; not live: the setup screen
/// sets it).
pub fn on() -> bool {
    // Insert #15947 part 3: the cached value index (one atomic load; was an environment read per call)
    crate::config::val(crate::config::UI_REVAMP) == 1
}

/// Rule 1: the picked scale (setup row "Scale", JA1_UI_SCALE; None = auto).
pub fn picked_scale() -> Option<u32> {
    crate::config::read::ui_scale(std::env::var("JA1_UI_SCALE").ok().as_deref())
}

/// Rule 5 step 2: the game's view is the shown view (ja1logic owns the switch, so its sector entry centre sees it
/// too). Only mod-path code reads it.
pub use ja1logic::sector::{centre_half, logic_wide, set_logic_wide};

/// Rule 2 (slice 1d): the place of a `sw` x `sh` screen picture (the other screens: office, A.I.M., island map, ...)
/// in a `w` x `h` window with the mod on: the largest integer scale that fits, in the middle; strip stone fills the
/// rest. None when not even scale 1 fits (the window then shows the 1.13b fit).
pub fn stone_rect(w: u32, h: u32, sw: u32, sh: u32) -> Option<(i32, i32, u32, u32)> {
    let s = (w / sw.max(1)).min(h / sh.max(1));
    (s >= 1).then(|| (((w - sw * s) / 2) as i32, ((h - sh * s) / 2) as i32, sw * s, sh * s))
}

/// Insert #15518 rule 2: the width of the card frame round a retail screen window, in game pixels (the 3 px POPINV
/// 9-slice edge of the slice 2 cards, `panel::frame9`).
pub const SCREEN_EDGE: u32 = 3;

/// Insert #15518 rule 2: the place of a `sw` x `sh` retail screen (office, A.I.M., save slots, day end, main menu,
/// ...) in a `w` x `h` window with the mod on: the picture at the UI scale (`pick` = the setup row, None = auto),
/// centred, with room for the card frame round it; when that does not fit, the largest scale that does. A window
/// with no UI scale (canvas under 640 x 360) takes the largest scale that fits. None = not even scale 1 with its
/// frame fits (`stone_rect` then).
pub fn screen_window_rect(w: u32, h: u32, sw: u32, sh: u32, pick: Option<u32>) -> Option<(i32, i32, u32, u32)> {
    let fit = (w / (sw + 2 * SCREEN_EDGE).max(1)).min(h / (sh + 2 * SCREEN_EDGE).max(1));
    if fit == 0 {
        return None;
    }
    let s = scale((w, h), pick).unwrap_or(fit).min(fit);
    Some((((w - sw * s) / 2) as i32, ((h - sh * s) / 2) as i32, sw * s, sh * s))
}

/// Insert #15518 rule 3: true when window pixel (x, y) is outside the retail screen window `r` (a press or a wheel
/// there does nothing).
pub fn outside_screen_window(r: (i32, i32, u32, u32), x: i32, y: i32) -> bool {
    x < r.0 || y < r.1 || x >= r.0 + r.2 as i32 || y >= r.1 + r.3 as i32
}

/// Rule 7: the mouse-edge scroll is off (setup row "Edge scroll" OFF with the mod on; the 1.13b path always scrolls).
pub fn edge_scroll_off() -> bool {
    // Insert #15806 part 1: a live switch (the MODS page flips it; read on each pass).
    mod_and(on(), !crate::config::live::get("edge_scroll", || crate::config::read::edge_scroll(std::env::var("JA1_EDGE_SCROLL").ok().as_deref())))
}

/// A ui_revamp sub-switch: true only with the mod on (unit tests: the mod switch is process-wide).
fn mod_and(on: bool, v: bool) -> bool {
    on && v
}

/// Rule 7: setup row "Pan" (`view_scroll`) = Smooth with the mod on.
pub fn smooth_scroll() -> bool {
    // Insert #15806 part 1: a live switch, read on each pass.
    mod_and(on(), crate::config::live::get("view_scroll", || crate::config::read::view_scroll(std::env::var("JA1_VIEW_SCROLL").ok().as_deref())))
}

/// Rule 7 smooth scroll: a pan lasts as long as the 1.13b scroll delay (70 ms), so a held arrow glides on.
pub const PAN_MS: u32 = 70;

/// The pan offset `ms` milliseconds after a pan that started at offset `start` (pixels): it goes linearly to (0, 0)
/// in `PAN_MS`.
pub fn pan_at(start: (i32, i32), ms: u32) -> (i32, i32) {
    let left = PAN_MS.saturating_sub(ms) as i32;
    let f = |v: i32| v * left / PAN_MS as i32;
    (f(start.0), f(start.1))
}

/// The start offset of a new pan after the shown view moved by `step` tiles, with `now` = the pan offset still left
/// from the pan before: the map first shows where it stood, then glides. Kept within one tile per axis.
pub fn pan_start(now: (i32, i32), step: (i32, i32)) -> (i32, i32) {
    ((now.0 - TILE_W * step.0).clamp(-TILE_W, TILE_W), (now.1 - TILE_H * step.1).clamp(-TILE_H, TILE_H))
}

/// Rule 7: the edge scroll band at the canvas edge, in canvas pixels.
pub const EDGE: i32 = 2;
/// The 1.13b view of mode 1 on the 320 x 200 frame: first pixel (48, 14), 14 x 12 tiles.
pub const OLD_AT: (i32, i32) = (48, 14);
pub const OLD_TILES: (i32, i32) = (14, 12);

/// Rule 5 step 1 (window): the shown view's first tile after the 1.13b view (mode 1, 14 x 12 tiles) moved from
/// `last.1` to `old`; `last.0` = the shown view's first tile before (None = no shown view yet). A step of at most one
/// tile per axis (an arrow, the edge scroll, the middle hold) moves the shown view by the same step, kept inside the
/// sector plus the band: so the map moves at the first step back from a band edge (a view centred on the 1.13b view
/// stood still there until the 1.13b view's centre came back). A bigger move (a focus, a centre on a merc, a new
/// sector) centres the shown view on the 1.13b view again. The 1.13b view always stays inside the shown view (the
/// window pastes the 1.13b frame's view there). Display only: the game's view is not changed.
pub fn follow(l: &Layout, last: Option<((i32, i32), (i32, i32))>, old: (i32, i32)) -> (i32, i32) {
    let (cols, rows) = l.view_tiles();
    let (c, r) = match last {
        Some((s, o)) if (old.0 - o.0).abs() <= 1 && (old.1 - o.1).abs() <= 1 =>
            (clamp_shown(s.0 + old.0 - o.0, cols), clamp_shown(s.1 + old.1 - o.1, rows)),
        _ => {
            let v = l.shown_view(old.0 + OLD_TILES.0 / 2, old.1 + OLD_TILES.1 / 2);
            (v.0, v.1)
        }
    };
    let keep = |v: i32, o: i32, n: i32, on: i32| if n >= on { v.clamp(o - (n - on), o) } else { v };
    (keep(c, old.0, cols, OLD_TILES.0), keep(r, old.1, rows, OLD_TILES.1))
}

/// Rule 5 step 2b: the shown view's first tile when the game's view is the logic view. `last` = (shown corner, the
/// first tile of the logic view that the window set from it) of the frame before, None at the start; `logic` = the
/// world's view (x, y, w, h pixels) after the pass. A step of at most one tile per axis (an arrow, the edge scroll,
/// the middle hold: the logic view moved inside the sector) moves the shown view by the same step, kept in the sector
/// plus the band; a bigger move (a focus or centre, a new sector, a load, the first frame) centres the shown view on
/// the logic view's centre. The window then sets the world's view to `logic_view` of the result.
///
/// `push` = the tiles of a scroll step that the sector edge stopped (`take_band_push`): with a step they move the
/// shown view on into the band, so an arrow at the edge shows the band although the logic view stays in the sector.
pub fn follow_logic(l: &Layout, last: Option<((i32, i32), (i32, i32))>, logic: (i32, i32, i32, i32), push: (i32, i32)) -> (i32, i32) {
    let (cols, rows) = l.view_tiles();
    let (vx, vy, vw, vh) = logic;
    let o = (vx.div_euclid(TILE_W), vy.div_euclid(TILE_H));
    match last {
        Some((s, lo)) if (o.0 - lo.0).abs() <= 1 && (o.1 - lo.1).abs() <= 1 =>
            (clamp_shown(s.0 + o.0 - lo.0 + push.0, cols), clamp_shown(s.1 + o.1 - lo.1 + push.1, rows)),
        _ => {
            let v = l.shown_view((vx + vw / 2).div_euclid(TILE_W), (vy + vh / 2).div_euclid(TILE_H));
            (v.0, v.1)
        }
    }
}

/// Insert #15269 (#98 c15212): the clear part of the canvas, in pixels (x0, y0, x1, y1, end exclusive): the canvas
/// minus the rows that the strip covers at the top and that the slot row and the hand box cover at the bottom.
pub fn clear_part(l: &Layout) -> (i32, i32, i32, i32) {
    l.clear
}

/// Insert #15269 step 2 + 3: the shown view's first tile `s` after a jump, moved by the fewest tiles that put the
/// focus tiles (col, row; the first = the selected merc) inside `clear_part` with one tile of margin: all of them if
/// they fit, else the first one only. Kept inside the sector plus the band (`clamp_shown`), so a focus near the band
/// limit may stay short of the clear part. No focus tiles: `s` as it is. Display only: the logic view follows.
pub fn into_clear(l: &Layout, s: (i32, i32), focus: &[(i32, i32)]) -> (i32, i32) {
    let Some(&first) = focus.first() else { return s };
    let (cols, rows) = l.view_tiles();
    let (vx, vy) = l.view_at();
    let (x0, y0, x1, y1) = clear_part(l);
    // The clear tiles of the view, relative to its first tile, with one tile of margin on each side.
    let span = |p0: i32, p1: i32, v: i32, t: i32| ((p0 - v + t - 1).div_euclid(t) + 1, (p1 - v).div_euclid(t) - 2);
    let (ca, cb) = span(x0, x1, vx, TILE_W);
    let (ra, rb) = span(y0, y1, vy, TILE_H);
    // The range of first tiles that holds every tile of `v` (lo > hi: they do not fit).
    let range = |v: &[i32], a: i32, b: i32| (v.iter().max().unwrap() - b, v.iter().min().unwrap() - a);
    let axis = |all: Vec<i32>, one: i32, a: i32, b: i32, cur: i32, n: i32| {
        let (lo, hi) = range(&all, a, b);
        let (lo, hi) = if lo <= hi { (lo, hi) } else { range(&[one], a, b) };
        if a > b { cur } else { clamp_shown(cur.clamp(lo, hi), n) }
    };
    (axis(focus.iter().map(|f| f.0).collect(), first.0, ca, cb, s.0, cols),
     axis(focus.iter().map(|f| f.1).collect(), first.1, ra, rb, s.1, rows))
}

/// `follow_logic` and, on a jump (not a step), `into_clear` with the focus tiles.
pub fn follow_logic_focus(l: &Layout, last: Option<((i32, i32), (i32, i32))>, logic: (i32, i32, i32, i32), push: (i32, i32),
                          focus: &[(i32, i32)]) -> (i32, i32) {
    let s = follow_logic(l, last, logic, push);
    let o = (logic.0.div_euclid(TILE_W), logic.1.div_euclid(TILE_H));
    match last {
        Some((_, lo)) if (o.0 - lo.0).abs() <= 1 && (o.1 - lo.1).abs() <= 1 => s,
        _ => into_clear(l, s, focus),
    }
}

static BAND_PUSH_X: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);
static BAND_PUSH_Y: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

/// Rule 5 + rule 6: a scroll step (`viewmode::Scroll::step`) with the logic view on records the pixels that the
/// sector clamp took off (dx, dy) as tiles; the window hands them to `follow_logic`.
pub fn band_push(dx: i32, dy: i32) {
    use std::sync::atomic::Ordering::Relaxed;
    BAND_PUSH_X.fetch_add(dx.signum(), Relaxed);
    BAND_PUSH_Y.fetch_add(dy.signum(), Relaxed);
}

/// The band push since the last call (each axis -1, 0 or 1), then zero.
pub fn take_band_push() -> (i32, i32) {
    use std::sync::atomic::Ordering::Relaxed;
    (BAND_PUSH_X.swap(0, Relaxed).clamp(-1, 1), BAND_PUSH_Y.swap(0, Relaxed).clamp(-1, 1))
}

/// Plan D part 4 (a): what the game reads as the mouse place with ui_revamp. `Frame` = a 1.13b frame pixel (the
/// strip, the slot row, the hand box, the 1.13b view, the edge pixels). `Map` = a map pixel of the canvas outside
/// the 1.13b view, given from the 1.13b view's first pixel (it may be negative or past the 1.13b view). No 1.13b hit
/// test takes a `Map` point: `screen::spot_px` gives it back as a view pixel (the map tile comes from the same sum
/// as in the 1.13b view), `viewmode::Scroll::mouse_edge` and the mouse limits skip it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GamePx {
    Frame(i32, i32),
    Map(i32, i32),
}

impl From<(i32, i32)> for GamePx {
    /// A 1.13b frame pixel.
    fn from((x, y): (i32, i32)) -> GamePx {
        GamePx::Frame(x, y)
    }
}

impl GamePx {
    /// The 1.13b frame pixel (None for a map pixel outside the 1.13b view).
    pub fn frame(self) -> Option<(i32, i32)> {
        match self {
            GamePx::Frame(x, y) => Some((x, y)),
            GamePx::Map(..) => None,
        }
    }

    /// The 1.13b frame pixel, or (-1, -1) (no 1.13b pixel, as the band) for a map pixel outside the 1.13b view.
    pub fn frame_or_out(self) -> (i32, i32) {
        self.frame().unwrap_or((-1, -1))
    }

    /// The place for the view sums with the view window at (left, top): the frame pixel, or for a map point the
    /// window's left/top plus its view pixel (no hit test reads it).
    pub fn sum(self, left: i32, top: i32) -> (i32, i32) {
        match self {
            GamePx::Frame(x, y) => (x, y),
            GamePx::Map(vx, vy) => (left + vx, top + vy),
        }
    }

    /// The pixel from the first pixel of the view window at (left, top) (the 1.13b view: `viewmode::window`), for a
    /// map pixel too.
    pub fn view(self, left: i32, top: i32) -> (i32, i32) {
        match self {
            GamePx::Frame(x, y) => (x - left, y - top),
            GamePx::Map(x, y) => (x, y),
        }
    }
}

/// Slice 1a in the window, step 1: the canvas shown at scale `s` in the middle of the window, with the shown view
/// `sv` round the 1.13b view whose first tile is `old` (the game still plays in the 1.13b view: the map pixels there
/// map to the 1.13b frame, the rest of the map is display only until the logic view grows, todo 2 of #98).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wide {
    pub s: u32,
    pub l: Layout,
    pub sv: (i32, i32, i32, i32),
    pub old: (i32, i32),
    /// Rule 7 smooth scroll: the shown map's pixel offset from `sv` (each axis within one tile; (0, 0) = none).
    pub pan: (i32, i32),
    /// Insert #15468 part 2: the map zoom (window pixels per map pixel; `s` = the map at the UI scale, one canvas).
    pub z: u32,
    /// The map layout at zoom `z` (the map area, the shown view's size and place, the clear part). At z = s it is
    /// `l` without the surfaces.
    pub m: Layout,
}

impl Wide {
    /// The canvas of window `win` (None: the mod does nothing on this window size) with the shown view centred on
    /// the middle of the 1.13b view at first tile `old`.
    pub fn of(win: (u32, u32), pick: Option<u32>, old: (i32, i32)) -> Option<Wide> {
        let s = scale(win, pick)?;
        let (w, h) = canvas(win, s);
        let l = Layout::new(w, h);
        let sv = l.shown_view(old.0 + OLD_TILES.0 / 2, old.1 + OLD_TILES.1 / 2);
        Some(Wide { s, l, sv, old, pan: (0, 0), z: s, m: l })
    }

    /// Insert #15468 part 2: this canvas with the map at zoom `z` on window `win` (z = s: as it is). The shown view
    /// gets the size of the map area at z (centred on the old view's centre tile; the window sets the corner next).
    pub fn with_zoom(mut self, win: (u32, u32), z: u32) -> Wide {
        if z == self.s || !ZOOMS.contains(&z) {
            return self;
        }
        let (w, h) = map_area(win, z);
        let mut m = Layout::new(w, h);
        // The UI's clear part in map pixels (the UI canvas and the map area are both centred in the window).
        let (uo, mo) = (self.origin(win), map_origin(win, z));
        let (s, zi) = (self.s as i32, z as i32);
        let (x0, y0, x1, y1) = self.l.clear;
        let at = |c: i32, o: i32, p: i32, up: bool| {
            let px = o + c * s - p;
            if up { (px + zi - 1).div_euclid(zi) } else { px.div_euclid(zi) }
        };
        m.clear = (at(x0, uo.0, mo.0, true), at(y0, uo.1, mo.1, true), at(x1, uo.0, mo.0, false), at(y1, uo.1, mo.1, false));
        let (c0, r0, cols, rows) = self.sv;
        self.sv = m.shown_view(c0 + cols / 2, r0 + rows / 2);
        self.z = z;
        self.m = m;
        self
    }

    /// Insert #15468 part 2: true when the map has its own zoom (two layers: the map at z under the UI at s).
    pub fn zoomed(&self) -> bool {
        self.z != self.s
    }

    /// The map area's top-left window pixel (`map_origin`; at z = s the canvas origin).
    pub fn map_origin(&self, win: (u32, u32)) -> (i32, i32) {
        if self.zoomed() { map_origin(win, self.z) } else { self.origin(win) }
    }

    /// Insert #15468 todo (rule 7 of #15017 at a map zoom): the pointer point of a held middle button. A drag keeps the
    /// map under the pointer, so it counts map layer pixels (a tile = 16 x 14 of them at every zoom); the autoscroll
    /// speed counts UI canvas pixels (its dead zone and steps stay the same size on the screen at every zoom).
    pub fn middle_pixel(&self, win: (u32, u32), x: i32, y: i32, mode: Middle) -> (i32, i32) {
        let (u, mp) = self.pixels_at(win, x, y);
        match mode {
            Middle::Drag => mp,
            Middle::Autoscroll => u,
        }
    }

    /// Window pixel (x, y) -> (UI canvas pixel, map layer pixel).
    fn pixels_at(&self, win: (u32, u32), x: i32, y: i32) -> ((i32, i32), (i32, i32)) {
        let (o, mo) = (self.origin(win), self.map_origin(win));
        let (s, z) = (self.s as i32, self.z as i32);
        (((x - o.0).div_euclid(s), (y - o.1).div_euclid(s)), ((x - mo.0).div_euclid(z), (y - mo.1).div_euclid(z)))
    }

    /// Insert #15468 rule 7: what window pixel (x, y) is over: the UI parts (strip, slots, hand box, surfaces) at the
    /// UI scale, else the map at its zoom.
    pub fn hit_at(&self, win: (u32, u32), x: i32, y: i32) -> Hit {
        let (u, mp) = self.pixels_at(win, x, y);
        self.hit_in(u, mp)
    }

    fn hit_in(&self, u: (i32, i32), mp: (i32, i32)) -> Hit {
        let h = hit(&self.l, self.sv, u.0, u.1);
        match h {
            Hit::Map { .. } | Hit::Band | Hit::Stone if self.zoomed() => map_hit(&self.m, self.sv, mp.0, mp.1),
            _ => h,
        }
    }

    /// Insert #15468 rule 7: window pixel (x, y) -> 1.13b frame pixel (`frame_pixel` with the map at its zoom).
    pub fn frame_pixel_at(&self, win: (u32, u32), x: i32, y: i32) -> Option<(i32, i32)> {
        self.game_pixel_at(win, x, y).and_then(GamePx::frame)
    }

    /// `frame_pixel_at` with the map outside the 1.13b view as `GamePx::Map`.
    pub fn game_pixel_at(&self, win: (u32, u32), x: i32, y: i32) -> Option<GamePx> {
        let (u, mp) = self.pixels_at(win, x, y);
        self.frame_pixel_in(u, mp)
    }

    /// Insert #15468 rule 7: 1.13b frame pixel -> the window pixel in its middle (the reverse of `frame_pixel_at`).
    pub fn window_pixel(&self, win: (u32, u32), fx: i32, fy: i32) -> Option<(i32, i32)> {
        self.window_pixel_of(win, GamePx::Frame(fx, fy))
    }

    /// `window_pixel` of a game point (a map pixel outside the 1.13b view too).
    pub fn window_pixel_of(&self, win: (u32, u32), p: GamePx) -> Option<(i32, i32)> {
        let (on_map, (cx, cy)) = self.canvas_pixel_in(p)?;
        let (o, k) = if on_map && self.zoomed() { (self.map_origin(win), self.z as i32) } else { (self.origin(win), self.s as i32) };
        Some((o.0 + cx * k + k / 2, o.1 + cy * k + k / 2))
    }

    /// Rule 5 step 1: this canvas with the shown view's first tile from `follow` (the window keeps it from pass to
    /// pass) instead of the view centred on the 1.13b view.
    pub fn with_corner(mut self, corner: (i32, i32)) -> Wide {
        (self.sv.0, self.sv.1) = corner;
        self
    }

    /// The canvas size in game pixels.
    pub fn size(&self) -> (u32, u32) {
        (self.l.w as u32, self.l.h as u32)
    }

    /// The canvas's top-left window pixel in a window of `win` (centred).
    pub fn origin(&self, win: (u32, u32)) -> (i32, i32) {
        ((win.0 as i32 - self.l.w * self.s as i32) / 2, (win.1 as i32 - self.l.h * self.s as i32) / 2)
    }

    /// The shown view pixel of 1.13b frame pixel (0, 0): frame pixel (fx, fy) of the 1.13b view lies at shown view
    /// pixel (fx + dx, fy + dy) (the mapping of the old view patch, extended to the whole 320 x 200 frame).
    pub fn frame_in_view(&self) -> (i32, i32) {
        let o = self.old_in_view();
        (o.0 - OLD_AT.0, o.1 - OLD_AT.1)
    }

    /// The map pixel of the shown view picture's first pixel (`window_view`; with the smooth scroll pan).
    pub fn view_origin(&self) -> (i32, i32) {
        (TILE_W * self.sv.0 + self.pan.0, TILE_H * self.sv.1 + self.pan.1)
    }

    /// The 1.13b view's first pixel in the shown view (pixels from the shown view's corner).
    fn old_in_view(&self) -> (i32, i32) {
        (TILE_W * (self.old.0 - self.sv.0), TILE_H * (self.old.1 - self.sv.1))
    }

    /// Canvas pixel -> 1.13b frame pixel: the strip, the slots and the hand box give their frame pixel, the map gives
    /// the 1.13b view pixel when it lies in the 1.13b view. None = band, stone, or map outside the 1.13b view (a
    /// click there does nothing in step 1).
    ///
    /// Edge scroll (rule 7, `viewmode::Scroll::mouse_edge` reads the 1.13b screen edge pixels x 0 / 319, y 0 / 199):
    /// the strip, the slots and the hand box never give an edge pixel (their sides lie inside the canvas); over the
    /// map, the band or the stone, the 2 pixels at a canvas edge give a 1.13b edge pixel outside the view rect
    /// (left (0, 13), right (319, 13), top (44, 0), bottom (48, 199), corners both).
    pub fn frame_pixel(&self, x: i32, y: i32) -> Option<(i32, i32)> {
        self.game_pixel(x, y).and_then(GamePx::frame)
    }

    /// `frame_pixel` with the map outside the 1.13b view as `GamePx::Map`.
    pub fn game_pixel(&self, x: i32, y: i32) -> Option<GamePx> {
        self.frame_pixel_in((x, y), (x, y))
    }

    /// Insert #15647 B1: the 1.13b edge pixel of window pixel (x, y) when its UI pixel lies in the `EDGE` band at
    /// the canvas edge, over any surface (strip, slot row, hand box, tabs, minimap, log, act bar) as over the map;
    /// None elsewhere. Only the edge scroll reads it: a click in the band still goes to the surface (`frame_pixel_at`).
    pub fn edge_pixel_at(&self, win: (u32, u32), x: i32, y: i32) -> Option<(i32, i32)> {
        self.edge_pixel(self.pixels_at(win, x, y).0)
    }

    /// `edge_pixel_at` of UI canvas pixel (x, y).
    pub fn edge_pixel(&self, (x, y): (i32, i32)) -> Option<(i32, i32)> {
        let (l, r, t, b) = (x < EDGE, x >= self.l.w - EDGE, y < EDGE, y >= self.l.h - EDGE);
        if !(l || r || t || b) {
            return None;
        }
        let fx = if l { 0 } else if r { 319 } else if t { 44 } else { 48 };
        let fy = if t { 0 } else if b { 199 } else { 13 };
        Some((fx, fy))
    }

    /// `frame_pixel` of UI canvas pixel `u` = (x, y) and map layer pixel `mp` (= `u` at z = s).
    fn frame_pixel_in(&self, (x, y): (i32, i32), mp: (i32, i32)) -> Option<GamePx> {
        let h = self.hit_in((x, y), mp);
        if let Hit::Strip(fx, fy) | Hit::Slot(_, fx, fy) | Hit::Hand(fx, fy) = h {
            return Some(GamePx::Frame(fx.clamp(1, 318), fy.clamp(1, 198)));
        }
        if let Some((ex, ey)) = self.edge_pixel((x, y)) {
            return Some(GamePx::Frame(ex, ey));
        }
        match h {
            Hit::Strip(..) | Hit::Slot(..) | Hit::Hand(..) => None,
            Hit::Map { .. } => {
                let at = self.m.view_at();
                let o = self.old_in_view();
                let (px, py) = (mp.0 - at.0 - o.0, mp.1 - at.1 - o.1);
                if (0..TILE_W * OLD_TILES.0).contains(&px) && (0..TILE_H * OLD_TILES.1).contains(&py) {
                    Some(GamePx::Frame(OLD_AT.0 + px, OLD_AT.1 + py))
                } else {
                    Some(GamePx::Map(px, py))
                }
            }
            Hit::Band | Hit::Stone | Hit::Log | Hit::Surface(_) => None,
        }
    }

    /// 1.13b frame pixel -> canvas pixel (the reverse of `frame_pixel`; None for a frame pixel the canvas does not
    /// show, as the bottom line beside the hand box).
    pub fn canvas_pixel(&self, fx: i32, fy: i32) -> Option<(i32, i32)> {
        self.canvas_pixel_in(GamePx::Frame(fx, fy)).map(|p| p.1)
    }

    /// `canvas_pixel` and whether the pixel lies on the map layer (true: a map layer pixel at zoom `z`).
    fn canvas_pixel_in(&self, p: GamePx) -> Option<(bool, (i32, i32))> {
        let (fx, fy) = match p {
            GamePx::Map(px, py) => {
                let at = self.m.view_at();
                let o = self.old_in_view();
                return Some((true, (at.0 + o.0 + px, at.1 + o.1 + py)));
            }
            GamePx::Frame(fx, fy) => (fx, fy),
        };
        let l = &self.l;
        let (ow, oh) = (TILE_W * OLD_TILES.0, TILE_H * OLD_TILES.1);
        if (0..320).contains(&fx) && (0..STRIP_H).contains(&fy) {
            return Some((false, (l.strip.0 + fx, l.strip.1 + fy)));
        }
        if (STRIP_H..STRIP_H + 4 * SLOT_ROW_H).contains(&fy) && (fx < SLOT_DX || fx >= 272) && (0..320).contains(&fx) {
            let k = ((fy - STRIP_H) / SLOT_ROW_H) as usize + if fx >= 272 { 4 } else { 0 };
            let (sx, sy) = l.slot(k);
            let y = (fy - STRIP_H) % SLOT_ROW_H;
            return Some((false, (sx + fx % 272 % SLOT_DX, sy + y)));
        }
        if (0..48).contains(&fx) && (182..200).contains(&fy) {
            return Some((false, (l.hand.0 + fx, l.hand.1 + fy - 182)));
        }
        if (HAND2_FX..320).contains(&fx) && (182..200).contains(&fy) {
            return Some((false, (l.hand2.0 + fx - HAND2_FX, l.hand2.1 + fy - 182)));
        }
        if let Some(j) = POCKET_FX.iter().position(|&(x0, w)| (x0..x0 + w).contains(&fx)).filter(|_| l.pockets && (182..200).contains(&fy)) {
            let r = pocket_rect(l, j);
            return Some((false, (r.0 + fx - POCKET_FX[j].0, r.1 + fy - 182)));
        }
        let (px, py) = (fx - OLD_AT.0, fy - OLD_AT.1);
        if (0..ow).contains(&px) && (0..oh).contains(&py) {
            let at = self.m.view_at();
            let o = self.old_in_view();
            return Some((true, (at.0 + o.0 + px, at.1 + o.1 + py)));
        }
        None
    }
}

/// The band picture of the last shown view (`draw_band` reads TERRAIN.DAT of up to 8 sectors: once per view).
#[derive(Default)]
pub struct BandCache {
    key: Option<(i32, (i32, i32, i32, i32))>,
    band: Vec<u8>,
}

/// Step 1 in the window: the shown view of `wide` for this frame with the band (palette indexes, 16 * cols x
/// 14 * rows). It is drawn with the world's view and soldier anchors kept as the 1.13b pass left them (the logic
/// still uses the 1.13b view).
///
/// Step 2a: `cursor` (a copy of the tactical screen's cursor state: this display writes no game state) draws the
/// tile cursor on the whole map, and `banner` the soldier texts.
#[allow(clippy::too_many_arguments)]
pub fn window_view(iso: &str, exe: &str, w: &mut crate::world::World, tileset: u8, wide: &Wide, cache: &mut BandCache,
                   cursor: Option<&mut crate::cursor::CursorState>, banner: Option<(&str, u8)>) -> Result<Vec<u8>, i32> {
    if wide.pan != (0, 0) {
        // Smooth scroll: the shown view with one more tile on each side, cut at the pan offset.
        let (c0, r0, cols, rows) = wide.sv;
        let big = Wide { sv: (c0 - 1, r0 - 1, cols + 2, rows + 2), pan: (0, 0), ..*wide };
        let v = window_view(iso, exe, w, tileset, &big, cache, cursor, banner)?;
        let (bw, pw, ph) = ((TILE_W * (cols + 2)) as usize, (TILE_W * cols) as usize, (TILE_H * rows) as usize);
        let (ox, oy) = ((TILE_W + wide.pan.0) as usize, (TILE_H + wide.pan.1) as usize);
        let mut out = vec![0u8; pw * ph];
        for y in 0..ph {
            out[y * pw..(y + 1) * pw].copy_from_slice(&v[(oy + y) * bw + ox..(oy + y) * bw + ox + pw]);
        }
        return Ok(out);
    }
    let sv = wide.sv;
    let keep = (w.view_x, w.view_y, w.view_w, w.view_h);
    let anchors = w.soldiers.clone();
    let view = view_image(iso, exe, w, tileset, sv, cursor, banner);
    (w.view_x, w.view_y, w.view_w, w.view_h) = keep;
    w.soldiers = anchors;
    let mut view = view?;
    let pw = TILE_W * sv.2;
    let key = (crate::enter::view_sector(w.cur_sector) as i32, sv);
    if cache.key != Some(key) {
        let mut band = vec![0u8; view.len()];
        draw_band(iso, exe, key.0, tileset, sv, wide.m.view_at(), &mut band)?;
        *cache = BandCache { key: Some(key), band };
    }
    for (i, v) in view.iter_mut().enumerate() {
        let (x, y) = (i as i32 % pw, i as i32 / pw);
        if band_step(sv.0 + x / TILE_W, sv.1 + y / TILE_H) != (0, 0) {
            *v = cache.band[i];
        }
    }
    top_over(&mut view);
    Ok(view)
}

/// Step 1 in the window: the canvas of `wide` from `frame` (a finished 1.13b 320 x 200 tactical frame) and `view`
/// (`window_view`): the shown view fills the map; the frame's strip, slots and hand box go on top (`compose`);
/// `stone` (panel::stone_at's patch) fills the rest. Plan D part 3 (Insert #15658): nothing of the frame's 1.13b view
/// (48, 14, 224 x 168) reaches the canvas; each map item draws on the shown view by its own path (`window_view`, the
/// grey enemy marks, door films, the tile popup, the wipe) or as a canvas card.
pub fn window_canvas(wide: &Wide, frame: &[u8], view: &[u8], stone: &[u8]) -> Vec<u8> {
    let sv = wide.sv;
    let (pw, ph) = (TILE_W * sv.2, TILE_H * sv.3);
    compose(&wide.l, frame, view, pw, ph, |x, y| crate::panel::stone_at(stone, x, y))
}

/// Insert #15468 part 2 (map zoom apart from the UI scale): the two layers of `wide` from `frame` and `view`: the map
/// layer (`wide.m`: stone, the shown view) and the UI layer (`wide.l`: the strip, the
/// slots and the hand box of the frame) with its mask (true = a UI pixel; the map shows where it is false).
pub fn window_layers(wide: &Wide, frame: &[u8], view: &[u8], stone: &[u8]) -> (Vec<u8>, Vec<u8>, Vec<bool>) {
    let sv = wide.sv;
    let (pw, ph) = (TILE_W * sv.2, TILE_H * sv.3);
    let map = compose(&wide.m, &[], view, pw, ph, |x, y| crate::panel::stone_at(stone, x, y));
    let (w, h) = (wide.l.w, wide.l.h);
    // The UI parts: `compose` with an empty view on a fill of 0; the mask marks the frame parts' rects.
    let ui = compose(&wide.l, frame, &[], 0, 0, |_, _| 0);
    let mut mask = vec![false; (w * h) as usize];
    let mut mark = |(dx, dy): (i32, i32), bw: i32, bh: i32| {
        for y in dy.max(0)..(dy + bh).min(h) {
            for x in dx.max(0)..(dx + bw).min(w) {
                mask[(y * w + x) as usize] = true;
            }
        }
    };
    if frame.len() >= 320 * 200 {
        mark(wide.l.strip, 320, STRIP_H);
        for k in 0..8 {
            mark(wide.l.slot(k), SLOT_DX, SLOT_ROW_H);
        }
        mark(wide.l.hand, 48, HAND_H);
        mark(wide.l.hand2, 48, HAND_H);
        if wide.l.pockets {
            for j in 0..5 {
                let r = pocket_rect(&wide.l, j);
                mark((r.0, r.1), r.2, r.3);
            }
        }
    }
    (map, ui, mask)
}

/// Insert #15468 todo (guard window over a zoomed map): one UI canvas (`wide.l`, at the UI scale) that looks as the two
/// layers of window `win` look: a UI pixel where `mask` holds, else the map layer pixel under the canvas pixel's middle
/// window pixel (0 = black off the map area).
pub fn flat_canvas(wide: &Wide, win: (u32, u32), map: &[u8], ui: &[u8], mask: &[bool]) -> Vec<u8> {
    let (w, h) = (wide.l.w, wide.l.h);
    let (o, mo) = (wide.origin(win), wide.map_origin(win));
    let (s, z) = (wide.s as i32, wide.z.max(1) as i32);
    let (mw, mh) = (wide.m.w, wide.m.h);
    let mut cv = Vec::with_capacity((w * h) as usize);
    for cy in 0..h {
        for cx in 0..w {
            let i = (cy * w + cx) as usize;
            if mask.get(i).copied().unwrap_or(false) {
                cv.push(ui[i]);
                continue;
            }
            let (mx, my) = ((o.0 + cx * s + s / 2 - mo.0).div_euclid(z), (o.1 + cy * s + s / 2 - mo.1).div_euclid(z));
            let on = (0..mw).contains(&mx) && (0..mh).contains(&my);
            cv.push(if on { map.get((my * mw + mx) as usize).copied().unwrap_or(0) } else { 0 });
        }
    }
    cv
}

/// Insert #15468 part 2: paste `px` (rows of r.2) at rect `r` of a w-wide canvas and mark the rect in `mask`.
pub fn paste_masked(cv: &mut [u8], mask: &mut [bool], w: i32, r: (i32, i32, i32, i32), px: &[u8]) {
    paste(cv, w, r, px);
    let h = cv.len() as i32 / w.max(1);
    let (rx, ry, rw, rh) = r;
    for y in ry.max(0)..(ry + rh).min(h) {
        for x in rx.max(0)..(rx + rw).min(w) {
            mask[(y * w + x) as usize] = true;
        }
    }
}

/// Rule 7: the setup row "Middle button" (`middle_button`, JA1_MIDDLE_BUTTON): drag (default) or autoscroll.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Middle {
    Drag,
    Autoscroll,
}

/// Rule 7: the "Middle button" row in use.
pub fn middle_mode() -> Middle {
    // Insert #15806 part 1: a live switch, read at each press.
    let auto = crate::config::live::get("middle_button", || crate::config::read::middle_button(std::env::var("JA1_MIDDLE_BUTTON").ok().as_deref()));
    if auto { Middle::Autoscroll } else { Middle::Drag }
}

/// Rule 7, autoscroll: the pointer may move this many canvas pixels from the press point before the map moves.
pub const AUTO_DEAD: i32 = 8;
/// Rule 7, autoscroll: one tile step per this many (canvas pixels past the dead zone) x passes, so the speed grows
/// with the distance from the press point; at most one step per axis and pass.
pub const AUTO_STEP: i32 = 320;

/// Rule 7: a held middle button over the map (the mod's input only: the 1.13b path does nothing with the middle
/// button). The map moves by 1.13b arrow steps, at most one per axis and pass (the 1.13b scroll delay applies).
#[derive(Clone, Copy, Debug)]
pub struct MiddleHold {
    pub mode: Middle,
    /// The press point and the pointer now (canvas pixels).
    pub start: (i32, i32),
    pub cur: (i32, i32),
    /// The first tile of the 1.13b view at the press.
    pub tile0: (i32, i32),
    acc: (i32, i32),
}

impl MiddleHold {
    pub fn press(mode: Middle, at: (i32, i32), tile0: (i32, i32)) -> MiddleHold {
        MiddleHold { mode, start: at, cur: at, tile0, acc: (0, 0) }
    }

    /// The arrow scans (0x48 up, 0x50 down, 0x4B left, 0x4D right) of one pass with the 1.13b view at first tile
    /// `tile`. Drag: toward the tile that keeps the map under the pointer (press tile minus the pointer's move in
    /// tiles, rounded, kept on the sector). Autoscroll: toward the pointer, faster the farther it is.
    pub fn arrows(&mut self, tile: (i32, i32)) -> Vec<u8> {
        let d = (self.cur.0 - self.start.0, self.cur.1 - self.start.1);
        let axis = |dv: i32, t0: i32, t: i32, size: i32, last: i32, acc: &mut i32| -> i32 {
            match self.mode {
                Middle::Drag => {
                    // The pointer's move in whole tiles, rounded half away from zero (i32 `/` cuts toward zero).
                    let moved = (dv + dv.signum() * size / 2) / size;
                    ((t0 - moved).clamp(0, last) - t).signum()
                }
                Middle::Autoscroll => {
                    let past = (dv.abs() - AUTO_DEAD).max(0);
                    if past == 0 {
                        *acc = 0;
                        return 0;
                    }
                    *acc += past;
                    if *acc < AUTO_STEP {
                        return 0;
                    }
                    *acc -= AUTO_STEP;
                    let s = dv.signum();
                    if (t + s).clamp(0, last) == t { 0 } else { s }
                }
            }
        };
        let mut acc = self.acc;
        let sx = axis(d.0, self.tile0.0, tile.0, TILE_W, MAP - OLD_TILES.0, &mut acc.0);
        let sy = axis(d.1, self.tile0.1, tile.1, TILE_H, MAP - OLD_TILES.1, &mut acc.1);
        self.acc = acc;
        let mut out = vec![];
        match sx { -1 => out.push(0x4B), 1 => out.push(0x4D), _ => {} }
        match sy { -1 => out.push(0x48), 1 => out.push(0x50), _ => {} }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_sits_under_the_corner_row() {
        assert_eq!(clock_at(), (LOG_MARGIN, STRIP_H + 3 + 9 + 3));
        assert!(mod_and(true, true) && !mod_and(true, false) && !mod_and(false, true));
    }

    #[test]
    fn hand_boxes_off_the_left_edge() {
        // mutant hardening 2026-12-04: today the hand box starts at x 0 (x - r.0 = x + r.0); a shifted hand box
        // keeps the frame x of each pocket box
        let mut l = Layout::new(640, 360);
        let sv = l.shown_view(0, 0);
        l.hand.0 = 10;
        l.pockets = true;
        for (j, &(fx, fw)) in POCKET_FX.iter().enumerate() {
            let (x, y, _, _) = pocket_rect(&l, j);
            assert_eq!(x, 10);
            assert_eq!(hit(&l, sv, x + fw - 1, y + 1), Hit::Hand(fx + fw - 1, 183), "pocket {j}");
        }
    }

    #[test]
    fn wide_pocket_column_maps_to_the_frame() {
        // the frame pixels of strip boxes 1..5 (row 182..199) map to the open column only; closed: no canvas pixel
        let mut wd = Wide::of((1920, 1200), None, (22, 19)).expect("1920 x 1200 fits");
        assert_eq!(wd.canvas_pixel(100, 190), None, "closed column: box 2's frame pixel has no canvas pixel");
        assert_eq!(wd.canvas_pixel(300, 250), None, "below the frame");
        wd.l.pockets = true;
        for (j, &(fx, fw)) in POCKET_FX.iter().enumerate() {
            let r = pocket_rect(&wd.l, j);
            assert_eq!(wd.canvas_pixel(fx, 182), Some((r.0, r.1)), "pocket {j}");
            assert_eq!(wd.canvas_pixel(fx + fw - 1, 199), Some((r.0 + fw - 1, r.1 + 17)), "pocket {j}");
        }
    }

    #[test]
    fn pocket_button_flips_the_column() {
        // a test thread starts with the column closed (thread-local)
        assert_eq!(pockets_toggle(), "pocket column 1");
        assert!(POCKETS.with(|c| c.get()));
        assert_eq!(pockets_toggle(), "pocket column 0");
        assert!(!POCKETS.with(|c| c.get()));
        assert!(pockets_open_if(true, true));
        assert!(!pockets_open_if(true, false) && !pockets_open_if(false, true) && !pockets_open_if(false, false));
    }

    /// Insert #15513 part 2: the held item picture pastes with index 0 clear, clipped at the canvas, and marks the UI
    /// layer only where a pixel lands; its rect puts the hot spot (24, 8) on the pointer.
    #[test]
    fn held_item_paste_keeps_index_0_clear() {
        let (cw, ch) = (8, 4);
        let mut cv = vec![9u8; (cw * ch) as usize];
        let mut mask = vec![false; cv.len()];
        paste_clear(&mut cv, Some(&mut mask), cw, (-1, 1, 3, 2), &[1, 0, 2, 3, 4, 0]);
        assert_eq!(&cv[8..11], &[9, 2, 9]);
        assert_eq!(&cv[16..19], &[4, 9, 9]);
        assert_eq!(mask.iter().filter(|&&m| m).count(), 2);
        assert!(mask[9] && mask[16] && !mask[10]);
        paste_clear(&mut cv, None, cw, (7, 3, 2, 2), &[5, 6, 7, 8]);
        assert_eq!(cv[31], 5);
        assert_eq!(crate::pointer::held_rect(100, 50), (76, 42, 42, 16));
        assert_eq!(crate::pointer::held_rect(0, 0), (-crate::pointer::HELD_HOT.0, -crate::pointer::HELD_HOT.1, 42, 16));
    }

    /// Plan D part 2 (the message box card): a 0 pixel darkens the canvas pixel under it with the table, other pixels
    /// paste, the rect clips at the canvas; on the UI layer the 0 pixel darkens the shown pixel and marks the mask.
    #[test]
    fn dark_card_darkens_under_zero_pixels() {
        let mut t = [0u8; 256];
        for (i, v) in t.iter_mut().enumerate() {
            *v = (i as u8).wrapping_add(100);
        }
        let cw = 4;
        let mut cv: Vec<u8> = (0..12).collect();
        paste_dark(&mut cv, cw, (2, 1, 3, 2), &[0, 7, 0, 0, 0, 9], &t);
        assert_eq!(cv, vec![0, 1, 2, 3, 4, 5, 106, 7, 8, 9, 110, 111]);
        let mut ui = vec![0u8; 12];
        let mut mask = vec![false; 12];
        let flat: Vec<u8> = (20..32).collect();
        paste_dark_on(&mut ui, &mut mask, &flat, cw, (0, 0, 2, 1), &[0, 5], &t);
        assert_eq!((&ui[..3], &mask[..3]), (&[120u8, 5, 0][..], &[true, true, false][..]));
    }

    /// Insert #15017 rule 7: a middle drag keeps the map under the pointer (tile steps, rounded, kept on the sector,
    /// one step per axis and pass); an autoscroll moves toward the pointer, faster when it is farther away.

    /// #98 Insert #15468 rule 4: the zoom limits at four window sizes (out: until the view passes the 56-tile cap on
    /// both axes; in: 8).
    #[test]
    fn zoom_limits_by_window() {
        let lo = |win| ZOOMS.find(|&z| zoom_fits(win, z)).unwrap();
        assert_eq!(lo((1280, 720)), 1, "z 1: 80 x 52 tiles, rows under the cap");
        assert_eq!(lo((1920, 1080)), 1, "z 1: 120 x 78 tiles; z 2 = 60 x 39 is under the cap");
        assert_eq!(lo((2560, 1440)), 1, "z 2 = 80 x 52: rows under the cap");
        assert_eq!(lo((3840, 2160)), 2, "z 2 = 120 x 78 is over the cap on both axes; z 3 = 80 x 52");
        for win in [(1280, 720), (1920, 1080), (2560, 1440), (3840, 2160)] {
            let z0 = lo(win);
            assert!(ZOOMS.filter(|&z| z >= z0).all(|z| zoom_fits(win, z)), "{win:?}: no hole");
            assert_eq!(zoom_step(win, z0, false), z0, "{win:?}: PgUp at the limit = no step");
            assert_eq!(zoom_step(win, 8, true), 8, "{win:?}: PgDn at 8 = no step");
            assert_eq!(zoom_step(win, z0, true), z0 + 1);
            assert_eq!(zoom_step(win, z0 + 1, false), z0);
            assert!(!zoom_fits(win, 0) && !zoom_fits(win, 9));
        }
        // Start = the UI scale (map_zoom 0); a pick under the limit moves up to it.
        assert_eq!(zoom_of((1920, 1080), 0, 2), 2);
        assert_eq!(zoom_of((1920, 1080), 3, 2), 3);
        assert_eq!(zoom_of((3840, 2160), 1, 4), 2);
        assert_eq!(zoom_of((1920, 1080), 12, 2), 8);
    }

    /// Insert #15468 rule 7: at 1920 x 1080, s 2, z 1..4: a map pixel = (window pixel - view origin) / z, a UI pixel =
    /// window pixel / s, whatever z.
    #[test]
    fn zoom_hit_tests() {
        let win = (1920, 1080);
        for z in 1..=4u32 {
            let (w, h) = map_area(win, z);
            let (vx, vy) = Layout::new(w, h).view_at();
            let zi = z as i32;
            // The view's first pixel and a pixel inside the tile (3, 2).
            assert_eq!(map_pixel(win, z, (vx * zi, vy * zi)), (0, 0), "z {z}");
            let p = ((vx + 3 * TILE_W + 5) * zi + zi - 1, (vy + 2 * TILE_H + 7) * zi);
            assert_eq!(map_pixel(win, z, p), (3 * TILE_W + 5, 2 * TILE_H + 7), "z {z}");
            assert_eq!(ui_pixel(2, p), (p.0 / 2, p.1 / 2), "z {z}: the UI stays at s");
        }
        // z 1 on 1920 x 1080: the view is capped at 56 x 56 tiles, centred (stone left and right).
        assert_eq!(Layout::new(1920, 1080).view_tiles(), (56, 56));
        assert_eq!(map_pixel(win, 1, (0, 0)).0, -(1920 - 56 * TILE_W) / 2);
    }

    /// Insert #15468 todo: a middle drag counts map pixels at the map zoom (one tile of pointer move = one tile of map
    /// at z 1, 2 and 4 on a UI scale 2 window), an autoscroll counts UI canvas pixels.
    #[test]
    fn middle_drag_follows_the_zoom() {
        let win = (1920, 1200);
        for z in [1u32, 2, 4] {
            let wd = Wide::of(win, None, (22, 19)).unwrap().with_zoom(win, z);
            assert_eq!((wd.s, wd.z), (2, z));
            let (x, y, zi) = (900, 500, z as i32);
            let a = wd.middle_pixel(win, x, y, Middle::Drag);
            let b = wd.middle_pixel(win, x + TILE_W * zi, y + TILE_H * zi, Middle::Drag);
            assert_eq!((b.0 - a.0, b.1 - a.1), (TILE_W, TILE_H), "z {z}");
            let (ua, ub) = (wd.middle_pixel(win, x, y, Middle::Autoscroll), wd.middle_pixel(win, x + 64, y, Middle::Autoscroll));
            assert_eq!(ub.0 - ua.0, 32, "z {z}: autoscroll in UI pixels");
            // One tile of pointer move left = the view one tile right.
            let mut h = MiddleHold::press(Middle::Drag, a, (20, 20));
            h.cur = wd.middle_pixel(win, x - TILE_W * zi, y, Middle::Drag);
            assert_eq!(h.arrows((20, 20)), vec![0x4D], "z {z}");
            assert_eq!(h.arrows((21, 20)), Vec::<u8>::new(), "z {z}: one tile only");
        }
    }

    /// Insert #15649 B16 (the maintainer: "can't click on mercs in the free space to the right of the merc bar"): with the map at
    /// its own zoom, a window pixel that the UI layer leaves to the map is map (or band / stone) at every place, also
    /// beside the slot row, the hand box and the strip. The map layer's own layout has a strip, a slot row and a hand
    /// box at other window pixels (centred on the map area); they are not drawn, so they take no click (the old hit
    /// gave Slot / Hand / Strip there: at z 3 on 1920 x 1200 the map right of the row hit slots 6 and 7).
    #[test]
    fn zoomed_map_takes_the_pixels_beside_the_ui() {
        let mut checked = 0;
        for win in [(1920u32, 1200u32), (1920, 1080), (2560, 1440)] {
            for z in ZOOMS {
                let wd = Wide::of(win, Some(2), (22, 19)).unwrap().with_zoom(win, z);
                for y in (1..win.1 as i32).step_by(7) {
                    for x in (1..win.0 as i32).step_by(11) {
                        let o = wd.origin(win);
                        let u = ((x - o.0).div_euclid(2), (y - o.1).div_euclid(2));
                        let ui = hit(&wd.l, wd.sv, u.0, u.1);
                        let h = wd.hit_at(win, x, y);
                        if matches!(ui, Hit::Map { .. } | Hit::Band | Hit::Stone) {
                            assert!(matches!(h, Hit::Map { .. } | Hit::Band | Hit::Stone), "{win:?} z {z} ({x}, {y}): {h:?}");
                            checked += 1;
                        } else {
                            assert_eq!(h, ui, "{win:?} z {z} ({x}, {y}): the UI layer keeps its hit");
                        }
                    }
                }
            }
        }
        assert!(checked > 100_000, "{checked}");
        // The maintainer's case: z 3, UI scale 2, 1920 x 1200: right of slot 7 on the bottom row is map.
        let win = (1920, 1200);
        let wd = Wide::of(win, Some(2), (22, 19)).unwrap().with_zoom(win, 3);
        for x in [1360, 1420, 1500] {
            assert!(matches!(wd.hit_at(win, x, 1170), Hit::Map { .. }), "x {x}: {:?}", wd.hit_at(win, x, 1170));
        }
    }

    /// Insert #15468 todo: the guard window's flat canvas over a zoomed map shows, at each canvas pixel, the map pixel
    /// that the window shows there (and the UI where the mask holds).
    #[test]
    fn anim_popup_grows_over_its_slot() {
        let l = Layout::new(960, 540);
        for k in 0..8usize {
            let fo = (if k < 4 { 0 } else { 272 }, STRIP_H + SLOT_ROW_H * (k as i32 % 4));
            let (sx, sy) = l.slot(k);
            // The first frame (20 x 10 round the slot point): the same place in the slot as in the 1.13b column.
            let r0 = (fo.0 + 24 - 10, fo.1 + 23 - 5, 20, 10);
            assert_eq!(anim_popup_place(&l, k, r0), (sx + 14, sy + 18, 20, 10), "slot {}", k);
            // The full 120 x 60 frame: inside the canvas, over the slot's middle column, above the bottom edge.
            let r = anim_popup_place(&l, k, (fo.0 + 24 - 60, fo.1 + 23 - 30, 120, 60));
            assert!(r.0 >= 0 && r.0 + r.2 <= l.w && r.1 >= STRIP_H && r.1 + r.3 <= l.h, "slot {} {:?}", k, r);
            assert!((r.0..r.0 + r.2).contains(&(sx + 24)) && (r.1..r.1 + r.3).contains(&(sy + 4)), "slot {} {:?}", k, r);
        }
    }

    /// Plan D part 2 B11 + Insert #15706 part 4: the balloon above the slot row and the action bar (open and closed),
    /// never over a slot or a bar button, centred on its slot, the text whole, inside the canvas, never on the face.
    #[test]
    fn balloon_above_the_bar() {
        let over = |a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)| a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3;
        let inside = |l: &Layout, r: (i32, i32, i32, i32)| r.0 >= 0 && r.0 + r.2 <= l.w && r.1 >= STRIP_H && r.1 + r.3 <= l.h;
        for (w, h) in [(320u32, 200u32), (640, 360), (960, 540), (1280, 720), (1920, 1080)] {
            let l = Layout::new(w, h);
            let mut bars: Vec<_> = (0..ACT_BUTTONS.len()).map(|b| act_button_rect(&l, b)).collect();
            bars.push(act_tab_rect(&l, true));
            bars.push(act_tab_rect(&l, false));
            for k in 0..8usize {
                let fo = (if k < 4 { 0 } else { 272 }, STRIP_H + SLOT_ROW_H * (k as i32 % 4));
                let (sx, sy) = l.slot(k);
                // 1.13b face box of slot k with face side c = 0, x clamped to 1..0x105 as Balloon::at does.
                let face = ((fo.0 + 1).clamp(1, 0x105), fo.1 - 9, 58, 52);
                for text in [(159, 40), (100, 10), (30, 50), (300, 50)] {
                    let (f, t) = balloon_place(&l, Some(k), face, Some(text));
                    let t = t.unwrap();
                    assert_eq!((f.2, f.3), (58, 52));
                    assert!(inside(&l, f) && inside(&l, t), "{w} slot {k} {f:?} {t:?}");
                    assert!(!over(f, t), "{w} slot {k} text on the face {f:?} {t:?}");
                    for r in [f, t] {
                        assert!(r.1 + r.3 <= balloon_floor(&l) && balloon_floor(&l) < act_y(&l), "{w} slot {k} {r:?}");
                        for j in 0..8 {
                            let (jx, jy) = l.slot(j);
                            assert!(!over(r, (jx, jy, SLOT_DX, SLOT_ROW_H)), "{w} slot {k} over slot {j} {r:?}");
                        }
                        for b in &bars {
                            assert!(!over(r, *b), "{w} slot {k} over the act bar {r:?} {b:?}");
                        }
                    }
                    // Centred on its slot unless the canvas edge clamps it.
                    let c = sx + SLOT_DX / 2;
                    assert!((f.0 + 29 - c).abs() <= 1 || f.0 == LOG_MARGIN || f.0 + 58 == l.w - LOG_MARGIN, "{w} slot {k} {f:?}");
                    assert!(f.1 + f.3 == balloon_floor(&l) && f.1 + f.3 < sy, "{w} slot {k} {f:?}");
                    if t.1 + t.3 <= f.1 {
                        assert!((t.0 + t.2 / 2 - (f.0 + 29)).abs() <= 1 || t.0 == LOG_MARGIN || t.0 + t.2 == l.w - LOG_MARGIN, "{w} slot {k} {t:?}");
                    }
                }
            }
            // No slot (Santino, guide, Brenda): the face box centred on the canvas, as before.
            let (f, t) = balloon_place(&l, None, (119, 36, 58, 52), None);
            assert_eq!((f.0, f.1), ((l.w - 58) / 2, (l.h - 52) / 2));
            assert!(t.is_none());
        }
    }

    #[test]
    fn flat_canvas_matches_the_window() {
        let win = (1920, 1200);
        for z in [1u32, 3, 4] {
            let wd = Wide::of(win, None, (22, 19)).unwrap().with_zoom(win, z);
            assert!(wd.zoomed());
            let (mw, mh) = (wd.m.w, wd.m.h);
            let map: Vec<u8> = (0..mw * mh).map(|i| (1 + (i % mw) / 7 + 3 * ((i / mw) / 5)) as u8).collect();
            let n = (wd.l.w * wd.l.h) as usize;
            let mut mask = vec![false; n];
            mask[0] = true;
            let ui = vec![200u8; n];
            let cv = flat_canvas(&wd, win, &map, &ui, &mask);
            assert_eq!((cv.len(), cv[0]), (n, 200));
            let (o, mo) = (wd.origin(win), wd.map_origin(win));
            for (cx, cy) in [(480, 300), (100, 77), (959, 599), (1, 1)] {
                // The window pixel in the canvas pixel's middle, then the map pixel there.
                let (wx, wy) = (o.0 + cx * 2 + 1, o.1 + cy * 2 + 1);
                let (mx, my) = ((wx - mo.0).div_euclid(z as i32), (wy - mo.1).div_euclid(z as i32));
                let want = if (0..mw).contains(&mx) && (0..mh).contains(&my) { map[(my * mw + mx) as usize] } else { 0 };
                assert_eq!(cv[(cy * wd.l.w + cx) as usize], want, "z {z} canvas ({cx}, {cy})");
            }
            // At z 4 one canvas pixel is half a map pixel: two canvas neighbours share a map pixel somewhere.
            if z == 4 {
                assert_eq!(cv[(300 * wd.l.w + 480) as usize], cv[(300 * wd.l.w + 481) as usize]);
            }
        }
    }

    /// Insert #15468 rule 5: a key step keeps the centre tile; Ctrl + wheel keeps the tile under the pointer (away
    /// from the clamp).
    #[test]
    fn zoom_keeps_the_tile() {
        let win = (1920, 1080);
        let (w, h) = map_area(win, 2);
        let v = Layout::new(w, h).shown_view(28, 28);
        let centre = |v: (i32, i32, i32, i32)| (v.0 + v.2 / 2, v.1 + v.3 / 2);
        for z in [3, 4] {
            let n = zoom_keep_centre(win, z, v);
            assert!((centre(n).0 - centre(v).0).abs() <= 1 && (centre(n).1 - centre(v).1).abs() <= 1, "z {z}: {n:?}");
        }
        let tile = |z, v: (i32, i32, i32, i32), at| {
            let (mx, my) = map_pixel(win, z, at);
            (v.0 + mx.div_euclid(TILE_W), v.1 + my.div_euclid(TILE_H))
        };
        for at in [(700, 400), (1100, 650), (960, 540)] {
            for (from, to) in [(2, 3), (3, 4), (3, 2), (2, 1)] {
                let a = if from == 2 { v } else { zoom_keep_centre(win, from, v) };
                let b = zoom_keep_pointer(win, from, to, a, at);
                assert_eq!(tile(to, b, at), tile(from, a, at), "{from} -> {to} at {at:?}: {a:?} -> {b:?}");
            }
        }
    }

    #[test]
    fn middle_hold_steps() {
        let walk = |h: &mut MiddleHold, mut t: (i32, i32), passes: usize| -> ((i32, i32), usize) {
            let mut steps = 0;
            for _ in 0..passes {
                for k in h.arrows(t) {
                    steps += 1;
                    match k { 0x4B => t.0 -= 1, 0x4D => t.0 += 1, 0x48 => t.1 -= 1, 0x50 => t.1 += 1, _ => panic!() }
                }
            }
            (t, steps)
        };
        // Drag: the pointer 3 tiles right and 2 rows down (7 px rounds down, 8 px rounds up) = view 3 left, 2 up.
        let mut h = MiddleHold::press(Middle::Drag, (100, 100), (20, 20));
        assert!(h.arrows((20, 20)).is_empty());
        h.cur = (100 + 3 * 16 + 7, 100 + 2 * 14 - 7);
        assert_eq!(h.arrows((20, 20)), vec![0x4B, 0x48]);
        assert_eq!(walk(&mut h, (20, 20), 10).0, (17, 18));
        h.cur = (100 + 3 * 16 + 8, 100 + 2 * 14 - 6);
        assert_eq!(walk(&mut h, (17, 18), 10).0, (16, 18));
        // Back to the press point = the press tile; left and up = the other way.
        h.cur = (100, 100);
        assert_eq!(walk(&mut h, (16, 18), 10).0, (20, 20));
        h.cur = (100 - 16, 100 - 14);
        assert_eq!(walk(&mut h, (20, 20), 10).0, (21, 21));
        // Kept on the sector: tiles 0..42 across, 0..44 down.
        h.cur = (100 + 40 * 16, 100 + 40 * 14);
        assert_eq!(walk(&mut h, (20, 20), 60).0, (0, 0));
        h.cur = (100 - 40 * 16, 100 - 40 * 14);
        assert_eq!(walk(&mut h, (20, 20), 60).0, (42, 44));
        // Autoscroll: in the dead zone nothing moves; farther away = more steps in the same passes.
        let mut a = MiddleHold::press(Middle::Autoscroll, (100, 100), (20, 20));
        a.cur = (100 + AUTO_DEAD, 100 - AUTO_DEAD);
        assert_eq!(walk(&mut a, (20, 20), 100).1, 0);
        a.cur = (100 + AUTO_DEAD + 32, 100);
        let (t1, n1) = walk(&mut a, (20, 20), 100);
        assert_eq!((t1, n1), ((30, 20), 10));
        let mut b = MiddleHold::press(Middle::Autoscroll, (100, 100), (20, 20));
        b.cur = (100, 100 - AUTO_DEAD - 160);
        let (t2, n2) = walk(&mut b, (20, 20), 100);
        assert_eq!(t2, (20, 0));
        assert!(n2 > n1);
        // At the sector edge an autoscroll sends no more steps.
        b.cur = (100 - AUTO_DEAD - 160, 100);
        assert!(walk(&mut b, (0, 0), 50).1 == 0);
    }

    /// Insert #15017 Tests "Unit": the scale rule for 720p, 1080p, 1440p, 2160p, 3440x1440 and a 1000x500 window.
    #[test]
    fn auto_scale_of_common_windows() {
        let a = |w, h| auto_scale((w, h)).map(|s| (s, canvas((w, h), s)));
        assert_eq!(a(1920, 1080), Some((2, (960, 540))));
        assert_eq!(a(2560, 1440), Some((2, (1280, 720))));
        assert_eq!(a(3840, 2160), Some((4, (960, 540))));
        assert_eq!(a(1280, 720), Some((2, (640, 360))), "720p: no s gives 540, s 2 gives 360");
        assert_eq!(a(3440, 1440), Some((2, (1720, 720))));
        assert_eq!(a(1000, 500), None, "under 640 x 360 at every scale: the mod does nothing");
        assert_eq!(a(1200, 800), None, "600 wide at s 2");
        assert_eq!(a(7680, 4320), Some((8, (960, 540))));
    }

    #[test]
    fn picked_scale_and_ctrl_wheel_stay_in_limits() {
        assert_eq!(scale((3840, 2160), Some(3)), Some(3));
        assert_eq!(scale((1920, 1080), Some(5)), Some(3), "s 3 = 640 x 360 is the biggest that fits");
        assert_eq!(scale((1920, 1080), Some(1)), Some(2), "1 is not a setup scale");
        assert_eq!(scale((1000, 500), Some(2)), None);
        assert_eq!(scale_step((1920, 1080), 2, true), 3);
        assert_eq!(scale_step((1920, 1080), 3, true), 3, "s 4 = 480 x 270");
        assert_eq!(scale_step((1920, 1080), 2, false), 2, "1 is not a setup scale");
        assert_eq!(scale_step((7680, 4320), 8, true), 8);
    }

    #[test]
    fn layout_of_mock_d() {
        let l = Layout::new(640, 360);
        assert_eq!(l.strip, (160, 0));
        // Insert #15647 B13: the row is centred ((640 - 8 * 48) / 2 = 128).
        assert_eq!(l.slot(0), (128, 318));
        assert_eq!(l.slot(7), (464, 318));
        assert_eq!(l.hand, (0, 342));
        assert_eq!(l.area, (0, 0, 640, 360));
        assert_eq!(l.view_tiles(), (40, 26));
        assert_eq!(l.view_at(), (0, 0));
        let l = Layout::new(960, 540);
        assert_eq!(l.view_tiles(), (56, 39), "60 columns capped at 56");
        assert_eq!(l.view_at(), (32, 0), "a 64-pixel gap, half on each side");
        let l = Layout::new(1280, 1440);
        assert_eq!(l.view_tiles(), (56, 56));
    }

    #[test]
    fn shown_view_stays_in_the_band_and_logic_view_in_the_sector() {
        assert_eq!(clamp_shown(-20, 40), -8);
        assert_eq!(clamp_shown(30, 40), 24, "56 + 8 - 40");
        assert_eq!(clamp_shown(10, 72), -8);
        assert_eq!(logic_span(-8, 40), (0, 32));
        assert_eq!(logic_span(24, 40), (24, 32));
        assert_eq!(logic_span(10, 20), (10, 20));
        assert_eq!(logic_view(-8, -8, 72, 72), (0, 0, 16 * 56, 14 * 56));
        assert_eq!(logic_view(5, 3, 14, 12), (80, 42, 224, 168), "a 1.13b-size view stays as it is");
    }

    #[test]
    fn shown_view_follows_the_113b_view_steps() {
        // 640 x 400 canvas: 40 x 29 tiles; first view centred on the 1.13b view at (22, 19).
        let l = Layout::new(640, 400);
        assert_eq!(l.view_tiles(), (40, 29));
        let mut last = None;
        let mut go = |old: (i32, i32)| {
            let s = follow(&l, last, old);
            last = Some((s, old));
            s
        };
        assert_eq!(go((22, 19)), (9, 11));
        // Steps right: the shown view moves with each step up to the band edge (64 - 40 = 24), then stands.
        for c in 23..=37 {
            assert_eq!(go((c, 19)).0, c - 13);
        }
        for c in 38..=42 {
            assert_eq!(go((c, 19)).0, 24);
        }
        // The first step back moves the map at once (a centred view stood at 24 until the 1.13b view was at 37).
        assert_eq!(go((41, 19)).0, 23);
        assert_eq!(l.shown_view(41 + 7, 25).0, 24);
        // A diagonal step (edge scroll corner) moves both ways.
        assert_eq!(go((40, 20)), (22, 12));
        // Rows: up to the band edge -8 and beyond the 1.13b clamp.
        for r in (0..20).rev() {
            go((40, r));
        }
        assert_eq!(go((40, 0)), (22, -8));
        // A jump (a focus) centres again; the 1.13b view stays inside the shown view.
        assert_eq!(go((10, 30)), (-3, 22));
        let (c, r) = go((0, 44));
        assert!((c..=c + 40 - 14).contains(&0) && (r..=r + 29 - 12).contains(&44), "{:?}", (c, r));
    }

    #[test]
    fn save_view_is_a_valid_113b_view_around_the_centre() {
        assert_eq!(save_view((0, 0, 896, 784)), (16 * 21, 14 * 22, 224, 168), "centre tile (28, 28)");
        assert_eq!(save_view((0, 0, 224, 168)), (0, 0, 224, 168), "a 1.13b view stays as it is");
        assert_eq!(save_view((16 * 42, 14 * 44, 224, 168)), (16 * 42, 14 * 44, 224, 168));
        let (x, y, _, _) = save_view((-128, -112, 640, 308));
        assert_eq!((x, y), (80, 0), "centre tile (12, 3): the row clamped onto the sector");
        let (x, y, _, _) = save_view((16 * 40, 14 * 40, 640, 308));
        assert_eq!((x, y), (16 * 42, 14 * 44));
    }

    #[test]
    fn neighbours_on_the_10_by_6_grid() {
        assert_eq!(neighbour(1, 1, 0), Some(2));
        assert_eq!(neighbour(1, -1, 0), None);
        assert_eq!(neighbour(10, 1, 0), None, "right stays in the same grid row");
        assert_eq!(neighbour(11, -1, 0), None);
        assert_eq!(neighbour(15, 0, -1), Some(5));
        assert_eq!(neighbour(55, 0, 1), None);
        assert_eq!(neighbour(15, 1, 1), Some(26));
        assert_eq!(neighbour(0, 0, 0), None);
        let pairs = (1..=60).map(|n| [(1, 0), (0, 1)].iter().filter(|&&(dc, dr)| neighbour(n, dc, dr).is_some()).count())
            .sum::<usize>();
        assert_eq!(pairs, 104, "the 104 neighbour pairs of Insert #15017 rule 6");
        assert_eq!(band_step(-1, 30), (-1, 0));
        assert_eq!(band_step(56, 56), (1, 1));
        assert_eq!(band_step(0, 55), (0, 0));
        assert!(checker_black(1, 0) && !checker_black(1, 1));
    }

    /// Insert #15017 rule 2 (slice 1d): the other screens at the largest integer scale, in the middle.
    #[test]
    fn stone_rect_integer_scale_in_the_middle() {
        assert_eq!(stone_rect(1600, 900, 320, 200), Some((160, 50, 1280, 800)));
        assert_eq!(stone_rect(1280, 800, 320, 200), Some((0, 0, 1280, 800)));
        assert_eq!(stone_rect(1920, 1080, 320, 200), Some((160, 40, 1600, 1000)));
        assert_eq!(stone_rect(3840, 2160, 320, 200), Some((320, 80, 3200, 2000)));
        assert_eq!(stone_rect(3440, 1440, 320, 200), Some((600, 20, 2240, 1400)));
        assert_eq!(stone_rect(639, 399, 320, 200), Some((159, 99, 320, 200)));
        assert_eq!(stone_rect(319, 900, 320, 200), None, "not even scale 1: the 1.13b fit");
        // A 4:3 look (320 x 240 shape) keeps its shape.
        assert_eq!(stone_rect(1920, 1080, 320, 240), Some((320, 60, 1280, 960)));
    }

    /// Insert #15518 rule 2: the retail screen window at the UI scale, centred, the card frame inside the window;
    /// a scale that does not fit falls to the largest that does.
    #[test]
    fn screen_window_at_the_ui_scale() {
        let r = |w, h, p| screen_window_rect(w, h, 320, 200, p);
        // Auto scale: 2 at 1280 x 720, 1920 x 1080, 2560 x 1440; 4 at 3840 x 2160.
        assert_eq!(r(1280, 720, None), Some((320, 160, 640, 400)));
        assert_eq!(r(1920, 1080, None), Some((640, 340, 640, 400)));
        assert_eq!(r(2560, 1440, None), Some((960, 520, 640, 400)));
        assert_eq!(r(3840, 2160, None), Some((1280, 680, 1280, 800)));
        for (w, h) in [(1280u32, 720u32), (1920, 1080), (2560, 1440), (3840, 2160)] {
            for p in 2..=8u32 {
                let (x, y, fw, fh) = r(w, h, Some(p)).unwrap();
                let s = fw / 320;
                assert_eq!((fw, fh), (320 * s, 200 * s), "integer scale {w}x{h} pick {p}");
                // The frame (3 px at scale s) stays inside the window.
                let e = (SCREEN_EDGE * s) as i32;
                assert!(x >= e && y >= e && x + fw as i32 + e <= w as i32 && y + fh as i32 + e <= h as i32,
                        "frame out of the window {w}x{h} pick {p}");
                // Centred (to the pixel).
                assert!(((w - fw) / 2) as i32 == x && ((h - fh) / 2) as i32 == y);
                // The picked scale when it fits as a canvas and with its frame, else smaller.
                let want = scale((w, h), Some(p)).unwrap();
                let fit = (w / 326).min(h / 206);
                assert_eq!(s, want.min(fit), "{w}x{h} pick {p}");
            }
        }
        // 1920 x 1080 at s 3 (the #15470 part 2 grab): 960 x 600.
        assert_eq!(r(1920, 1080, Some(3)), Some((480, 240, 960, 600)));
        // 1280 x 720 pick 4: the canvas floor gives s 2 (as the tactical canvas).
        assert_eq!(r(1280, 720, Some(4)), Some((320, 160, 640, 400)));
        // 3840 x 2160 pick 8: the canvas floor gives s 6.
        assert_eq!(r(3840, 2160, Some(8)), Some((960, 480, 1920, 1200)));
        // 2560 x 1440 pick 7: the canvas floor gives s 4.
        assert_eq!(r(2560, 1440, Some(7)), Some((640, 320, 1280, 800)));
        // 1280 x 800 (the 1.13b window at scale 4): s 2 with room for the frame.
        assert_eq!(r(1280, 800, None), Some((320, 200, 640, 400)));
        // No UI scale (canvas under 640 x 360): the largest scale that fits with its frame.
        assert_eq!(r(1000, 500, None), Some((180, 50, 640, 400)));
        assert_eq!(r(325, 205, None), None, "no room for the frame: stone_rect");
    }

    /// Insert #15518 rule 3: the window rect's inside / outside to the pixel.
    #[test]
    fn outside_the_screen_window() {
        let r = (640, 340, 640, 400);
        assert!(!outside_screen_window(r, 640, 340) && !outside_screen_window(r, 1279, 739));
        assert!(outside_screen_window(r, 639, 500) && outside_screen_window(r, 1280, 500));
        assert!(outside_screen_window(r, 700, 339) && outside_screen_window(r, 700, 740));
    }

    /// Insert #15269: a jump puts the focus tile into the clear part (one tile of margin), moving into the band if
    /// needed; a focus already clear = the jump as before; a step does not move; the squad shows when it fits.
    #[test]
    fn jump_keeps_the_focus_clear() {
        let clear = |l: &Layout, s: (i32, i32), t: (i32, i32)| {
            let (vx, vy) = l.view_at();
            let (x, y) = (vx + (t.0 - s.0) * TILE_W, vy + (t.1 - s.1) * TILE_H);
            let (x0, y0, x1, y1) = clear_part(l);
            x >= x0 + TILE_W && x + 2 * TILE_W <= x1 && y >= y0 + TILE_H && y + 2 * TILE_H <= y1
        };
        for (w, h) in [(640, 360), (960, 540)] {
            let l = Layout::new(w, h);
            let (cols, rows) = l.view_tiles();
            // The logic view after a jump to a merc on the south edge row (55): clamped at the sector bottom.
            let lv = logic_view(10, MAP - rows, cols, rows);
            let lv = (lv.0, lv.1, lv.2, lv.3);
            let old = follow_logic(&l, None, lv, (0, 0));
            assert!(!clear(&l, old, (20, 55)), "{w}x{h}: under the slot row before the change");
            let s = follow_logic_focus(&l, None, lv, (0, 0), &[(20, 55)]);
            assert!(clear(&l, s, (20, 55)), "{w}x{h}: {s:?}");
            assert!(s.1 > MAP - rows && s.1 <= MAP + BAND - rows, "{w}x{h}: in the band {s:?}");
            // The fewest tiles: one row less would put it back under the row.
            assert!(!clear(&l, (s.0, s.1 - 1), (20, 55)));
            // North edge row 0: under the strip -> the view goes up into the band.
            let ln = logic_view(10, 0, cols, rows);
            let n = follow_logic_focus(&l, None, ln, (0, 0), &[(20, 0)]);
            assert!(clear(&l, n, (20, 0)) && n.1 < 0 && n.1 >= -BAND, "{w}x{h}: north {n:?}");
            // A focus that is clear already: the same result as without a focus.
            let mid = logic_view(10, 10, cols, rows);
            let c = follow_logic(&l, None, mid, (0, 0));
            assert_eq!(follow_logic_focus(&l, None, mid, (0, 0), &[(c.0 + cols / 2, c.1 + rows / 2)]), c);
            // A step (one tile) keeps its own branch: the focus does not move it.
            let last = Some((old, (lv.0 / TILE_W, lv.1 / TILE_H)));
            assert_eq!(follow_logic_focus(&l, last, lv, (0, 0), &[(20, 55)]), follow_logic(&l, last, lv, (0, 0)));
            // The squad: the selected merc on row 55 and one on row 53 -> both clear; a squad that cannot fit
            // (rows 0 and 55) -> the selected merc wins.
            let sq = follow_logic_focus(&l, None, lv, (0, 0), &[(20, 55), (22, 53)]);
            assert!(clear(&l, sq, (20, 55)) && clear(&l, sq, (22, 53)));
            let far = follow_logic_focus(&l, None, lv, (0, 0), &[(20, 55), (22, 0)]);
            assert_eq!(far, s);
        }
        assert_eq!(into_clear(&Layout::new(640, 360), (3, 4), &[]), (3, 4), "no focus: no move");
    }

    /// Insert #15017 rule 5 step 2b: the shown view after the logic view moved (640 x 400 canvas: 40 x 29 tiles).
    #[test]
    fn slide_is_one_move_to_the_tile() {
        // Plan D part 4 B15: the slide ends with the shown view centred on its tile (kept in the sector plus the
        // band), its steps go there an even share at a time, and the window keeps that corner (no second move).
        let l = Layout::new(640, 400);
        let (cols, rows) = l.view_tiles();
        assert_eq!(slide_corner(&l, 28 * 56 + 28, (0, 0), (0, 0)), (28 - cols / 2, 28 - rows / 2));
        assert_eq!(slide_corner(&l, 2 * 56 + 2, (0, 0), (0, 0)), (-BAND, -BAND));
        assert_eq!(slide_corner(&l, 53 * 56 + 53, (0, 0), (0, 0)), (MAP + BAND - cols, MAP + BAND - rows));
        // No tile: the centre of the logic view at the end (as follow_logic's jump).
        let lv = (16 * 10, 14 * 12, 16 * 20, 14 * 10);
        assert_eq!(slide_corner(&l, -1, (lv.0, lv.1), (lv.2, lv.3)), { let v = follow_logic(&l, None, lv, (0, 0)); v });
        let (a, b) = ((-8, 3), (24, -5));
        assert_eq!(slide_step_corner(a, b, 0, 8), a);
        assert_eq!(slide_step_corner(a, b, 4, 8), (8, -1));
        assert_eq!(slide_step_corner(a, b, 8, 8), b);
        assert_eq!(slide_step_corner(a, b, 9, 8), b);
        let st: Vec<_> = (1..=8).map(|i| slide_step_corner(a, b, i, 8)).collect();
        assert!(st.windows(2).all(|w| w[1].0 >= w[0].0 && w[1].1 <= w[0].1), "{st:?}");
        view_set((3, 4));
        assert_eq!(take_view_set(), Some((3, 4)));
        assert_eq!(take_view_set(), None);
    }

    #[test]
    fn follow_logic_steps_and_jumps() {
        let l = Layout::new(640, 400);
        assert_eq!(l.view_tiles(), (40, 29));
        // First frame: the 1.13b view (22, 19) 14 x 12 -> centred on its centre tile (29, 25).
        let first = follow_logic(&l, None, (16 * 22, 14 * 19, 224, 168), (0, 0));
        assert_eq!(first, (29 - 20, 25 - 14));
        let lv = logic_view(first.0, first.1, 40, 29);
        assert_eq!(lv, (16 * 9, 14 * 11, 16 * 40, 14 * 29));
        let last = Some((first, (9, 11)));
        // No move: the same shown view.
        assert_eq!(follow_logic(&l, last, lv, (0, 0)), first);
        // An arrow right / up: one tile.
        assert_eq!(follow_logic(&l, last, (lv.0 + 16, lv.1, lv.2, lv.3), (0, 0)), (10, 11));
        assert_eq!(follow_logic(&l, last, (lv.0, lv.1 - 14, lv.2, lv.3), (0, 0)), (9, 10));
        // A focus 5 tiles away: centred on the new logic view's centre (same size: the same corner).
        assert_eq!(follow_logic(&l, last, (lv.0 + 80, lv.1, lv.2, lv.3), (0, 0)), (14, 11));
        // In the band: shown corner -3, logic from 0 (37 tiles). A step right moves the shown view into the sector
        // side by one; a step left at logic 0 cannot happen (the logic view is clamped), so the shown view stays.
        let band = Some(((-3, 11), (0, 11)));
        let lb = logic_view(-3, 11, 40, 29);
        assert_eq!(lb, (0, 14 * 11, 16 * 37, 14 * 29));
        assert_eq!(follow_logic(&l, band, (16, lb.1, lb.2, lb.3), (0, 0)), (-2, 11));
        assert_eq!(follow_logic(&l, band, lb, (0, 0)), (-3, 11));
        // Two tiles is a jump, not a step: centred on the logic view's centre (20, 25) -> corner (0, 11), not (-1, 11).
        assert_eq!(follow_logic(&l, band, (32, lb.1, lb.2, lb.3), (0, 0)), (0, 11));
        // The band limit: a shown corner of -8 stays -8.
        assert_eq!(follow_logic(&l, Some(((-8, 11), (1, 11))), (0, lb.1, lb.2, lb.3), (0, 0)), (-8, 11));
        // An arrow left at the sector edge: the clamp took the step (push -1), the shown view goes into the band;
        // at the band limit it stops. Up at the top edge the same; a push with a jump does not count.
        let edge = Some(((0, 11), (0, 11)));
        let le = logic_view(0, 11, 40, 29);
        assert_eq!(follow_logic(&l, edge, le, (-1, 0)), (-1, 11));
        assert_eq!(follow_logic(&l, Some(((-8, 11), (0, 11))), le, (-1, 0)), (-8, 11));
        assert_eq!(follow_logic(&l, Some(((5, 0), (5, 0))), logic_view(5, 0, 40, 29), (0, -1)), (5, -1));
        assert_eq!(follow_logic(&l, edge, (16 * 20, le.1, le.2, le.3), (-1, 0)), (20, 11));
    }

    /// Insert #15017 rule 7: a smooth pan starts where the map stood (one tile back against the step), goes
    /// linearly to 0 in 70 ms, and a step inside a running pan keeps the rest, within one tile.
    #[test]
    fn smooth_pan_glides_to_the_step() {
        assert_eq!(pan_start((0, 0), (1, 0)), (-16, 0));
        assert_eq!(pan_start((0, 0), (0, -1)), (0, 14));
        assert_eq!(pan_start((-8, 0), (1, 1)), (-16, -14));
        assert_eq!(pan_start((0, 7), (0, -1)), (0, 14));
        assert_eq!(pan_at((-16, 14), 0), (-16, 14));
        assert_eq!(pan_at((-16, 14), 35), (-8, 7));
        assert_eq!(pan_at((-16, 14), 70), (0, 0));
        assert_eq!(pan_at((-16, 14), 500), (0, 0));
    }

    #[test]
    fn colour_table_same_palette_is_identity() {
        let mut p = [0u8; 768];
        for (i, v) in p.iter_mut().enumerate() {
            *v = ((i * 7) % 61) as u8;
        }
        p[3..6].copy_from_slice(&[0, 0, 0]); // two equal colours (0 and 1) still map to themselves
        let t = colour_table(&p, &p);
        assert!(t.iter().enumerate().all(|(k, &v)| k == v as usize));
        let mut q = p;
        q[3 * 9..3 * 9 + 3].copy_from_slice(&[63, 63, 63]);
        let mut to = [0u8; 768];
        to[3 * 200..3 * 200 + 3].copy_from_slice(&[62, 63, 61]);
        let t = colour_table(&q, &to);
        assert_eq!(t[9], 200, "nearest colour");
    }

    #[test]
    fn compose_places_the_1113b_parts_of_mock_d() {
        let frame: Vec<u8> = (0..320 * 200).map(|i| {
            let (x, y) = (i % 320, i / 320);
            if y < 14 { 1 } else if y >= 182 { if x >= 272 { 3 } else { 2 } } else if x < 48 { 10 + ((y - 14) / 42) as u8 } else if x >= 272 { 20 + ((y - 14) / 42) as u8 } else { 99 }
        }).collect();
        let l = Layout::new(960, 540);
        let (vw, vh) = (16 * 56, 14 * 39);
        let view = vec![50u8; (vw * vh) as usize];
        let c = compose(&l, &frame, &view, vw, vh, |_, _| 7);
        let at = |x: i32, y: i32| c[(y * 960 + x) as usize];
        assert_eq!((at(0, 300), at(31, 300), at(32, 300), at(927, 300), at(928, 300)), (7, 7, 50, 50, 7), "stone beside the capped view");
        assert_eq!((at(320, 0), at(320, 13), at(320, 14)), (1, 1, 50));
        assert_eq!((at(319, 0), at(640, 0)), (50, 50), "the strip is 320 wide, centred");
        for k in 0..8 {
            let (x, y) = l.slot(k);
            assert_eq!(at(x + 5, y + 5), if k < 4 { 10 + k as u8 } else { 16 + k as u8 }, "slot {k}");
        }
        assert_eq!((at(10, 530), at(47, 530)), (2, 2), "hand box 48 wide");
        assert_eq!((at(48, 530), at(95, 539), at(96, 530), at(10, 510)), (3, 3, 50, 7), "Insert #15780: box 6 beside the hand box");
        assert!(!c.contains(&99), "nothing of the 1.13b view");
    }

    #[test]
    fn the_pocket_column_maps_to_strip_boxes_1_to_5() {
        // #98 Insert #15785: closed = the map; open = strip boxes 1..5 (box finder edges 49..229, -1) top to bottom.
        let mut l = Layout::new(640, 360);
        let sv = l.shown_view(0, 0);
        assert!(!matches!(hit(&l, sv, 10, 342 - 18 * 5 + 2), Hit::Hand(..)), "closed column took a hit");
        assert_eq!(pocket_button_rect(&l, false), (0, 342 - 13, 26, 12));
        l.pockets = true;
        assert_eq!(pocket_button_rect(&l, true), (0, 342 - 90 - 13, 26, 12));
        for (j, &(fx, fw)) in POCKET_FX.iter().enumerate() {
            let (x, y, w, h) = pocket_rect(&l, j);
            assert_eq!((x, y, w, h), (0, 342 - 18 * (5 - j as i32), fw, 18));
            assert_eq!(hit(&l, sv, x, y), Hit::Hand(fx, 182), "pocket {j}");
            assert_eq!(hit(&l, sv, x + w - 1, y + h - 1), Hit::Hand(fx + fw - 1, 199), "pocket {j}");
        }
        assert!(!matches!(hit(&l, sv, 45, 300), Hit::Hand(..)), "pocket 1 is 45 wide");
    }

    #[test]
    fn a_held_item_takes_only_hand_row_presses() {
        // #98 Insert #15785 rule 4: the strip rows take a press; the map, the faces, the top strip, a hole refuse it;
        // a right press outside puts the item back.
        let take = [GamePx::Frame(0, 182), GamePx::Frame(319, 199), GamePx::Frame(100, 190)];
        for p in take {
            assert_eq!(held_press(Some(p), false, false), HeldPress::Take, "{p:?}");
            assert_eq!(held_press(Some(p), false, true), HeldPress::Take, "{p:?} right = inventory screen");
            assert_eq!(held_press(Some(p), true, false), HeldPress::Refuse, "{p:?} under a hole");
        }
        for p in [Some(GamePx::Frame(100, 181)), Some(GamePx::Frame(10, 50)), Some(GamePx::Frame(100, 5)),
                  Some(GamePx::Map(100, 190)), Some(GamePx::Frame(-1, -1)), None] {
            assert_eq!(held_press(p, false, false), HeldPress::Refuse, "{p:?}");
            assert_eq!(held_press(p, false, true), HeldPress::Back, "{p:?}");
        }
    }

    #[test]
    fn hits_of_the_canvas() {
        let l = Layout::new(640, 360);
        let sv = l.shown_view(0, 0);
        assert_eq!(sv, (-8, -8, 40, 26));
        assert_eq!(hit(&l, sv, 160, 0), Hit::Strip(0, 0));
        assert_eq!(hit(&l, sv, 479, 13), Hit::Strip(319, 13));
        assert_eq!(hit(&l, sv, 128, 318), Hit::Slot(0, 0, 14));
        assert_eq!(hit(&l, sv, 128 + 48 * 5 + 3, 359), Hit::Slot(5, 275, 14 + 42 + 41));
        // Plan D part 4 (b): the frame draws a right slot in the left layout (panel::slot_column), so a slot pixel
        // is the frame pixel 1:1 (bars at x 3..13, the face box at 14..44 in both columns).
        assert_eq!(hit(&l, sv, 128 + 48 * 5 + 3, 318 + 10), Hit::Slot(5, 272 + 3, 14 + 42 + 10));
        assert_eq!(hit(&l, sv, 128 + 48 * 5 + 14, 318 + 10), Hit::Slot(5, 272 + 14, 14 + 42 + 10), "face box");
        assert_eq!(hit(&l, sv, 128 + 48 * 1 + 3, 318 + 10), Hit::Slot(1, 3, 14 + 42 + 10), "left slots as they are");
        assert_eq!(hit(&l, sv, 47, 359), Hit::Hand(47, 199));
        assert_eq!(hit(&l, sv, 48, 342), Hit::Hand(272, 182), "Insert #15780: the second hand box = strip box 6, beside the hand box");
        assert_eq!(hit(&l, sv, 95, 359), Hit::Hand(319, 199));
        assert_eq!(hit(&l, sv, 96, 359), Hit::Band, "between the second hand box and slot 0: the view");
        assert_eq!(hit(&l, sv, 127, 200), Hit::Band);
        assert_eq!(hit(&l, sv, 128, 112), Hit::Map { col: 0, row: 0, vx: 0, vy: 0 });
        assert_eq!(hit(&l, sv, 128 + 17, 112 + 15), Hit::Map { col: 1, row: 1, vx: 17, vy: 15 });
        let l = Layout::new(960, 540);
        let sv = l.shown_view(28, 28);
        assert_eq!(hit(&l, sv, 31, 100), Hit::Stone);
        assert_eq!(hit(&l, sv, 928, 100), Hit::Stone);
        let (c0, r0, _, _) = sv;
        assert_eq!(hit(&l, sv, 32 + 16 * (10 - c0) + 3, 14 * (12 - r0) + 2), Hit::Map { col: 10, row: 12, vx: 16 * (10 - c0) + 3, vy: 14 * (12 - r0) + 2 });
    }

    /// Slice 1a step 1 (the window): canvas pixel <-> 1.13b frame pixel on a 960 x 600 canvas round the view at
    /// tile (22, 19): the strip, a slot, the hand box and the 1.13b view map both ways; the map outside the 1.13b
    /// view and the band give none; the canvas edges give the 1.13b edge pixels, the parts' sides never do.
    #[test]
    fn wide_window_mouse_maps_to_the_frame() {
        let wd = Wide::of((1920, 1200), None, (22, 19)).expect("1920 x 1200 fits");
        assert_eq!((wd.s, wd.size()), (2, (960, 600)));
        assert_eq!(wd.sv, (1, 4, 56, 43), "view centred on tile (29, 25), capped at 56 columns");
        // Strip: canvas (320 + 150, 5) = frame (150, 5).
        assert_eq!(wd.frame_pixel(470, 5), Some((150, 5)));
        assert_eq!(wd.canvas_pixel(150, 5), Some((470, 5)));
        // Slot 4 (right column, first row) at (480, 558); x 10 = its bars, frame (272 + 10, 14 + 10); x 20 = the face
        // box, frame (272 + 20, 24) (plan D part 4 (b): the frame holds the left layout, a 1:1 cut).
        assert_eq!(wd.frame_pixel(490, 568), Some((282, 24)));
        assert_eq!(wd.canvas_pixel(282, 24), Some((490, 568)));
        assert_eq!(wd.frame_pixel(500, 568), Some((292, 24)));
        assert_eq!(wd.canvas_pixel(292, 24), Some((500, 568)));
        // Slot 2 (left column, third row) at (384, 558).
        assert_eq!(wd.frame_pixel(388, 560), Some((4, 14 + 84 + 2)));
        assert_eq!(wd.canvas_pixel(4, 100), Some((388, 560)));
        // Hand box at (0, 582).
        assert_eq!(wd.frame_pixel(20, 590), Some((20, 190)));
        assert_eq!(wd.canvas_pixel(20, 190), Some((20, 590)));
        // Insert #15780 part 1: the second hand box (frame box 6 at x 272) at (48, 582), beside the hand box.
        assert_eq!(wd.frame_pixel(68, 590), Some((292, 190)));
        assert_eq!(wd.canvas_pixel(292, 190), Some((68, 590)));
        assert_eq!(wd.frame_pixel(95, 599), Some((318, 198)), "edge pixels step in (rule above)");
        // The 1.13b view: first tile (22, 19) lies at shown-view pixel (16 * 21, 14 * 15) + view_at (32, 0).
        let (ox, oy) = (32 + 16 * 21, 14 * 15);
        assert_eq!(wd.frame_pixel(ox, oy), Some((48, 14)));
        assert_eq!(wd.frame_pixel(ox + 223, oy + 167), Some((271, 181)));
        assert_eq!(wd.canvas_pixel(48 + 100, 14 + 50), Some((ox + 100, oy + 50)));
        // Plan D part 4 (a): the map outside the 1.13b view gives a typed map point (from the 1.13b view's first
        // pixel) and back; no 1.13b frame pixel stands for it.
        assert_eq!(wd.game_pixel(ox - 1, oy), Some(GamePx::Map(-1, 0)));
        assert_eq!(wd.game_pixel(ox, oy + 168), Some(GamePx::Map(0, 168)));
        assert_eq!(wd.game_pixel(ox, oy), Some(GamePx::Frame(48, 14)));
        assert_eq!(wd.frame_pixel(ox - 1, oy), None);
        assert_eq!(wd.canvas_pixel_in(GamePx::Map(-1, 0)), Some((true, (ox - 1, oy))));
        assert_eq!(wd.canvas_pixel_in(GamePx::Map(300, 200)), Some((true, (ox + 300, oy + 200))));
        assert_eq!(GamePx::Map(-1, 168).view(48, 14), (-1, 168));
        assert_eq!(GamePx::Frame(49, 15).view(48, 14), (1, 1));
        assert_eq!(GamePx::Map(5, 5).frame_or_out(), (-1, -1));
        // spot: a map point is a view pixel (no slot takes it, also at the strip's frame pixels); map_tile's sum
        // gives the tile left of the view.
        let s = vec![0u8; 8 * crate::soldier::REC];
        assert_eq!(crate::screen::spot_px(&s, GamePx::Map(-1, 0), 224, 168, 1), crate::screen::Spot::View(-1, 0));
        assert_eq!(crate::screen::spot_px(&s, GamePx::Map(-40, 160), 224, 168, 1), crate::screen::Spot::View(-40, 160));
        assert_eq!(crate::viewmode::tactical_tile(22, 19, -1, 0), 19 * 56 + 21);
        assert_eq!(crate::viewmode::tactical_tile(22, 19, 300, 200), (19 + 200 / 14) * 56 + 22 + 300 / 16);
        // The band: tile column 56 (shown column 55) at canvas x 32 + 16 * 55.
        assert_eq!(hit(&wd.l, wd.sv, 32 + 16 * 55 + 3, 300), Hit::Band);
        assert_eq!(wd.frame_pixel(32 + 16 * 55 + 3, 300), None);
        // Canvas edges (over the stone or the map) give the 1.13b edge pixels; the parts' sides give none.
        assert_eq!(wd.frame_pixel(0, 300), Some((0, 13)));
        assert_eq!(wd.frame_pixel(959, 300), Some((319, 13)));
        assert_eq!(wd.frame_pixel(100, 1), Some((44, 0)));
        assert_eq!(wd.frame_pixel(700, 599), Some((48, 199)));
        assert_eq!(wd.frame_pixel(0, 0), Some((0, 0)));
        assert_eq!(wd.frame_pixel(959, 599), Some((319, 199)));
        assert_eq!(wd.frame_pixel(288, 560), Some((1, 16)), "slot 0's left side is no edge pixel");
        assert_eq!(wd.frame_pixel(320, 0), Some((1, 1)), "the strip's corner is no edge pixel");
        assert_eq!(wd.frame_pixel(0, 599), Some((1, 198)), "the hand box's corner is no edge pixel");
        // Insert #15647 B1: the edge scroll reads the band over every surface (strip top, slot row bottom, hand box
        // left + bottom), the same as over the map; the click pixel above stays the surface's own pixel.
        assert_eq!(wd.edge_pixel((470, 0)), Some((44, 0)), "strip top");
        assert_eq!(wd.edge_pixel((470, 1)), Some((44, 0)), "strip top, 2nd line");
        assert_eq!(wd.edge_pixel((470, 2)), None, "strip below the band");
        assert_eq!(wd.edge_pixel((300, 599)), Some((48, 199)), "slot row bottom");
        assert_eq!(wd.edge_pixel((300, 597)), None, "slot row above the band");
        assert_eq!(wd.edge_pixel((0, 590)), Some((0, 13)), "hand box left");
        assert_eq!(wd.edge_pixel((20, 598)), Some((48, 199)), "hand box bottom");
        assert_eq!(wd.edge_pixel((0, 599)), Some((0, 199)), "hand box corner");
        assert_eq!(wd.edge_pixel((959, 300)), Some((319, 13)));
        assert_eq!(wd.edge_pixel((500, 300)), None);
        for (x, y) in [(470, 1), (300, 599), (0, 590), (20, 598)] {
            assert!(matches!(wd.hit_in((x, y), (x, y)), Hit::Strip(..) | Hit::Slot(..) | Hit::Hand(..)), "{x},{y} is a surface");
            assert_eq!(wd.edge_pixel_at((1920, 1200), 2 * x + 1, 2 * y + 1), wd.edge_pixel((x, y)), "window pixel");
        }
        // Under 640 x 360 at every scale: no canvas.
        assert_eq!(Wide::of((1000, 500), None, (22, 19)), None);
    }

    /// Insert #15263 part 2a: the router order (card over bar over map, the last of equal ones on top), the hole rule
    /// (a hole = no game point; an overlay is not a hole), and a card kept inside the canvas at both canvases.
    #[test]
    fn surface_router_order_hole_and_card_place() {
        for (w, h) in [(640u32, 360u32), (960, 540)] {
            let mut wd = Wide::of((2 * w, 2 * h), Some(2), (22, 19)).unwrap();
            assert_eq!((wd.l.w, wd.l.h), (w as i32, h as i32));
            let (cx, cy) = (wd.l.w / 2, wd.l.h / 2);
            assert!(matches!(hit(&wd.l, wd.sv, cx, cy), Hit::Map { .. }));
            let bar = Surface { id: SurfaceId::Other(1), kind: SurfaceKind::Bar, rect: (cx - 50, cy - 10, 100, 20) };
            let card = Surface { id: SurfaceId::Other(2), kind: SurfaceKind::Card, rect: (cx - 10, cy - 30, 40, 60) };
            let over = Surface { id: SurfaceId::Other(3), kind: SurfaceKind::MapOverlay, rect: (0, 0, wd.l.w, wd.l.h) };
            // The card added first, the bar last: the card still wins where both lie.
            wd.l.add_surface(card);
            wd.l.add_surface(bar);
            wd.l.add_surface(over);
            assert_eq!(hit(&wd.l, wd.sv, cx, cy), Hit::Surface(SurfaceId::Other(2)), "card over bar");
            assert_eq!(hit(&wd.l, wd.sv, cx - 40, cy), Hit::Surface(SurfaceId::Other(1)), "bar over map");
            assert!(matches!(hit(&wd.l, wd.sv, cx - 80, cy), Hit::Map { .. }), "an overlay is not a hole");
            assert_eq!(wd.frame_pixel(cx, cy), None, "no game point over a card");
            assert_eq!(wd.frame_pixel(cx - 40, cy), None, "no game point over a bar");
            // Two cards: the one added last is on top; the same id replaces its old place.
            let c2 = Surface { id: SurfaceId::Other(4), kind: SurfaceKind::Card, rect: (cx, cy, 10, 10) };
            wd.l.add_surface(c2);
            assert_eq!(hit(&wd.l, wd.sv, cx + 1, cy + 1), Hit::Surface(SurfaceId::Other(4)));
            wd.l.add_surface(Surface { rect: (0, 100, 10, 10), ..c2 });
            assert_eq!(hit(&wd.l, wd.sv, cx + 1, cy + 1), Hit::Surface(SurfaceId::Other(2)));
            assert_eq!(wd.l.surfaces.iter().flatten().count(), 4);
            // A card over the strip and the slot row wins there too (it draws after compose).
            let sx = wd.l.slot(0).0;
            let low = Surface { id: SurfaceId::Other(5), kind: SurfaceKind::Card, rect: (sx - 10, wd.l.h - 40, 60, 40) };
            assert!(matches!(hit(&wd.l, wd.sv, sx + 10, wd.l.h - 20), Hit::Slot(..)));
            wd.l.add_surface(low);
            assert_eq!(hit(&wd.l, wd.sv, sx + 10, wd.l.h - 20), Hit::Surface(SurfaceId::Other(5)));
            // place_card: inside the canvas, LOG_MARGIN from each edge, under the strip.
            for want in [(-50, -50), (wd.l.w, wd.l.h), (cx, cy), (wd.l.w - 5, 3)] {
                let (x, y, cw, ch) = place_card(&wd.l, (120, 80), want);
                assert!(x >= LOG_MARGIN && x + cw <= wd.l.w - LOG_MARGIN && y >= STRIP_H && y + ch <= wd.l.h - LOG_MARGIN,
                        "{w}x{h} {want:?} -> {:?}", (x, y));
            }
            assert_eq!(place_card(&wd.l, (120, 80), (cx, cy)), (cx, cy, 120, 80), "a free place stays");
            // The log window is one router entry.
            wd.l.set_log(true);
            let (lx, ly, _, _) = log_rect(&wd.l);
            assert_eq!(hit(&wd.l, wd.sv, lx + 3, ly + 3), Hit::Log);
            wd.l.set_log(false);
            assert!(wd.l.log().is_none() && hit(&wd.l, wd.sv, lx + 3, ly + 3) != Hit::Log);
        }
    }

    #[test]
    fn event_log_window_is_mock_3_and_a_hole_before_the_map() {
        // Mock 3 (Insert #15261): 640 x 360 -> x 434 - 2 (EDGE + 2 from the right edge), y 82, 204 x 232 = 28 lines.
        // Insert #15706 part 2: at 640 x 360 the centred action bar reaches the log's column, so the log ends 2 px above
        // the bar row: 221 high = 26 lines (mock 3: 232 = 28 lines, made with the bar at the left).
        let l = Layout::new(640, 360);
        assert_eq!(log_rect(&l), (432, 82, 204, 221));
        assert_eq!((log_rect(&l).3 - 8) / 8, 26);
        // A bigger canvas: the window grows down to 4 pixels above the slot row and stays at the right side.
        let b = Layout::new(960, 540);
        assert_eq!(log_rect(&b), (752, 82, 204, 540 - 42 - 4 - 82));
        let wd = Wide::of((1280, 720), None, (22, 19)).unwrap();
        let mut lw = wd;
        lw.l.set_log(true);
        let (x, y, w, h) = log_rect(&lw.l);
        for (px, py) in [(x, y), (x + w - 1, y + h - 1), (x + w / 2, y + h / 2)] {
            assert!(matches!(hit(&wd.l, wd.sv, px, py), Hit::Map { .. }), "no window: the map");
            assert_eq!(hit(&lw.l, lw.sv, px, py), Hit::Log, "window: the hole ({}, {})", px, py);
            assert_eq!(lw.frame_pixel(px, py), None, "no game point over the window");
        }
        assert!(matches!(hit(&lw.l, lw.sv, x - 1, y + 5), Hit::Map { .. }));
        assert!(matches!(hit(&lw.l, lw.sv, x + 5, y - 1), Hit::Map { .. }));
        // The edge scroll strip stays free of the window.
        assert!(x + w <= lw.l.w - EDGE - 2);
        assert_eq!(lw.frame_pixel(lw.l.w - 1, y + 10), Some((319, 13)));
        // The paste: the window pixels go at the rect, the rest of the canvas stays.
        let mut cv = vec![0u8; 8 * 4];
        paste(&mut cv, 8, (6, 1, 3, 2), &[1, 2, 3, 4, 5, 6]);
        assert_eq!(&cv[8..16], &[0, 0, 0, 0, 0, 0, 1, 2]);
        assert_eq!(&cv[16..24], &[0, 0, 0, 0, 0, 0, 4, 5]);
        assert_eq!(cv.iter().filter(|&&v| v != 0).count(), 4);
    }

    /// Insert #15263 part 2b: the mark card opens above its slot, left edge on the slot, inside the canvas, and a
    /// press on it is a hole (no map point) at both fixed canvases.
    #[test]
    fn mark_card_above_slot() {
        for (w, h) in [(640, 360), (960, 540)] {
            let mut l = Layout::new(w, h);
            for k in 0..8 {
                let (sx, sy) = l.slot(k);
                let r = mark_card_place(&l, k, (52, 27));
                assert_eq!(r, (sx, sy - 29, 52, 27), "slot {k} at {w}x{h}");
                assert!(r.0 >= 0 && r.1 >= STRIP_H && r.0 + r.2 <= l.w && r.1 + r.3 <= sy);
            }
            // A tall card is kept below the strip.
            let r = mark_card_place(&l, 7, (60, 1000));
            assert_eq!(r.1, STRIP_H.max(LOG_MARGIN));
            let r = mark_card_place(&l, 1, (52, 27));
            l.add_surface(Surface { id: SurfaceId::Mark, kind: SurfaceKind::Card, rect: r });
            let sv = l.shown_view(28, 28);
            assert_eq!(hit(&l, sv, r.0 + 3, r.1 + 3), Hit::Surface(SurfaceId::Mark));
            assert!(matches!(hit(&l, sv, r.0 + 3, r.1 - 3), Hit::Map { .. }));
        }
    }

    /// Insert #15263 part 2b: the enemy hover card goes under its socket of the canvas strip, inside the canvas.
    #[test]
    fn enemy_card_under_strip_socket() {
        for (w, h) in [(640, 360), (960, 540)] {
            let l = Layout::new(w, h);
            let r = strip_card_place(&l, 141, (120, 15, 96, 45));
            assert_eq!(r, (l.strip.0 + 140, 15, 96, 45), "{w}x{h}");
            // A wide card at the last socket stays inside the canvas, not left of x 272 of the frame.
            let r = strip_card_place(&l, 218, (100, 15, 200, 45));
            assert!(r.0 + r.2 <= l.w - LOG_MARGIN && r.0 > l.strip.0 + 272 - 200, "{r:?}");
        }
    }

    /// Insert #15263 part 2c: the LOG tab above the log window's right end, at both canvases; as a bar surface it is
    /// a hole (no game point) under a card and over the map.
    #[test]
    fn log_tab_above_the_log_window() {
        let l = Layout::new(640, 360);
        assert_eq!(tab_w("LOG"), 26);
        assert_eq!(log_tab_rect(&l), (610, 69, 26, 12));
        for (w, h) in [(640, 360), (960, 540)] {
            let mut l = Layout::new(w, h);
            let (lx, ly, lw, _) = log_rect(&l);
            let (x, y, tw, th) = log_tab_rect(&l);
            assert_eq!((x + tw, y + th + 1), (lx + lw, ly), "{w}x{h}");
            assert!(x + tw <= w as i32 - EDGE - 2 && y >= STRIP_H, "{w}x{h}: inside the canvas, off the edge strip");
            let sv = l.shown_view(28, 28);
            assert!(!matches!(hit(&l, sv, x + 3, y + 3), Hit::Surface(_)), "no tab: no hole");
            l.add_surface(Surface { id: SurfaceId::TabLog, kind: SurfaceKind::Bar, rect: (x, y, tw, th) });
            assert_eq!(hit(&l, sv, x + 3, y + 3), Hit::Surface(SurfaceId::TabLog));
            assert_eq!(hit(&l, sv, x + tw - 1, y + th - 1), Hit::Surface(SurfaceId::TabLog));
            assert!(!matches!(hit(&l, sv, x - 1, y + 3), Hit::Surface(_)));
        }
    }

    /// Insert #15647 B8: the minimap terrain of world sector `cur` = the 1/8 picture of the tactical renderer's whole
    /// map of the sector that the tactical view draws (`enter::view_sector`), for 3 sectors; the 0-based number (the
    /// old cache key) gives another sector's picture.
    #[test]
    fn minimap_shows_the_tactical_sector() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe) = (root.join("rom/JA1.gog"), root.join("build/game113b/JA.EXE"));
        if !iso.exists() || !exe.exists() {
            return;
        }
        let (iso, exe) = (iso.to_str().unwrap(), exe.to_str().unwrap());
        for cur in [37u8, 18, 49] {
            let sec = crate::enter::view_sector(cur);
            let ts = crate::sector_tileset(iso, sec as i32).unwrap();
            let mut full = vec![0u8; (TILE_W * MAP * TILE_H * MAP) as usize];
            let fw = (TILE_W * MAP) as usize;
            for c0 in (0..MAP).step_by(crate::render::MAX_COLS as usize) {
                let cols = crate::render::MAX_COLS.min(MAP - c0);
                let part = crate::render_view(iso, exe, sec as i32, c0, 0, cols, MAP).unwrap();
                let pw = (TILE_W * cols) as usize;
                for y in 0..(TILE_H * MAP) as usize {
                    let x0 = (TILE_W * c0) as usize;
                    full[y * fw + x0..y * fw + x0 + pw].copy_from_slice(&part[y * pw..y * pw + pw]);
                }
            }
            let mini = mini_terrain(iso, exe, sec, ts).unwrap();
            assert_eq!(mini, mini_of(&full, fw), "world sector {cur}");
            let old = mini_terrain(iso, exe, cur as usize, crate::sector_tileset(iso, cur as i32).unwrap_or(ts)).unwrap();
            assert_ne!(mini, old, "world sector {cur}: the 0-based number is another sector");
        }
    }

    /// Insert #15263 part 2c: the MAP tab and the minimap panel at the top right; with the minimap open the log window
    /// and its tab start under the MAP tab; the minimap draws the view frame and the dots at their tiles.
    #[test]
    fn map_tab_panel_and_log_below() {
        let mut l = Layout::new(640, 360);
        assert_eq!(map_rect(&l), (520, 18, 116, 102));
        assert_eq!(map_tab_rect(&l), (610, 18, 26, 12));
        assert_eq!(log_rect(&l).1, LOG_Y);
        l.map_open = true;
        assert_eq!(map_tab_rect(&l), (520, 121, 26, 12));
        assert_eq!(log_rect(&l), (432, 147, 204, 360 - 42 - 12 - 1 - 2 - 147));
        assert_eq!(log_tab_rect(&l), (610, 134, 26, 12));
        for (w, h) in [(640, 360), (960, 540)] {
            for open in [false, true] {
                let mut l = Layout::new(w, h);
                l.map_open = open;
                let (mx, my, mw, mh) = map_rect(&l);
                assert!(mx + mw <= w as i32 - EDGE - 2 && my >= STRIP_H, "{w}x{h}");
                let (tx, ty, ..) = log_tab_rect(&l);
                let (ax, ay, aw, ah) = map_tab_rect(&l);
                // No overlap: MAP tab, LOG tab, panel (open) and log window.
                let over = |a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)| a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3;
                let lt = log_tab_rect(&l);
                assert!(!over((ax, ay, aw, ah), lt) && !over((ax, ay, aw, ah), log_rect(&l)), "{w}x{h} {open}");
                if open {
                    assert!(!over(map_rect(&l), lt) && !over(map_rect(&l), log_rect(&l)) && ty > my + mh, "{w}x{h}");
                }
                let _ = tx;
            }
        }
        // The panel: frame edge, terrain, the view frame and a merc / enemy dot.
        let pal: [u8; 768] = std::array::from_fn(|i| ((i / 3) as u8).wrapping_mul(if i % 3 == 0 { 1 } else { 0 }));
        let t = vec![7u8; (MINI_W * MINI_H) as usize];
        let p = draw_minimap(&pal, &t, (10, 20, 14, 12), &[(30, 30)], &[(40, 8)]);
        let at = |x: i32, y: i32| p[((y + 2) * (MINI_W + 4) + x + 2) as usize];
        assert_eq!(at(0, 0), 7);
        assert_eq!(mini_px(30, 30), (60, 52));
        assert_ne!(at(60, 52), 7);
        assert_ne!(at(61, 53), 7);
        assert_ne!(at(80, 14), 7);
        assert_ne!(at(20, 35), 7, "view frame top-left");
        assert_ne!(at(47, 55), 7, "view frame bottom-right");
        assert_eq!(at(30, 45), 7, "inside the view frame: terrain");
        assert_eq!(mini_of(&vec![3u8; 896 * 784], 896).len(), (MINI_W * MINI_H) as usize);
    }

    /// Insert #15513 part 4: at 1280 x 720, 1920 x 1080, 2560 x 1440 and 3840 x 2160, at every UI scale that fits and
    /// each map zoom z = s - 1, s, s + 1: no two docked surfaces overlap (strip, slot row, hand box, MAP tab + minimap,
    /// LOG tab + log window, ACT tab + action bar; minimap and action bar open and closed), none goes past the canvas,
    /// each keeps its anchor, the UI layout does not change with the zoom, and a card placed after a resize (the
    /// cards are placed from the layout at each frame) lies inside the new canvas.
    #[test]
    fn surfaces_at_every_size() {
        let over = |a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)| a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3;
        let inside = |a: (i32, i32, i32, i32), w: i32, h: i32| a.0 >= 0 && a.1 >= 0 && a.0 + a.2 <= w && a.1 + a.3 <= h;
        let wins = [(1280u32, 720u32), (1920, 1080), (2560, 1440), (3840, 2160)];
        let mut layouts = vec![];
        let mut n = 0;
        for win in wins {
            let fits: Vec<u32> = SCALES.filter(|&s| scale_fits(win, s)).collect();
            assert!(!fits.is_empty() && auto_scale(win).is_some_and(|s| fits.contains(&s)), "{win:?}");
            for s in fits {
                let base = Wide::of(win, Some(s), (20, 20)).unwrap();
                assert_eq!(base.s, s);
                let (w, h) = (base.l.w, base.l.h);
                assert_eq!((w as u32, h as u32), canvas(win, s));
                for z in [s - 1, s, s + 1].into_iter().filter(|z| ZOOMS.contains(z)) {
                    let wd = base.with_zoom(win, z);
                    assert_eq!((wd.l.w, wd.l.h, wd.l.strip, wd.l.hand, wd.l.clear), (w, h, base.l.strip, base.l.hand, base.l.clear),
                               "{win:?} s {s} z {z}: the UI layout changed with the zoom");
                    let (cx0, cy0, cx1, cy1) = wd.m.clear;
                    assert!(cx0 >= 0 && cy0 >= 0 && cx1 <= wd.m.w && cy1 <= wd.m.h && cx0 < cx1 && cy0 < cy1, "{win:?} s {s} z {z}: map clear {:?}", wd.m.clear);
                }
                for map_open in [false, true] {
                    for act_open in [false, true] {
                        let mut l = Layout::new(w as u32, h as u32);
                        l.map_open = map_open;
                        let tag = format!("{win:?} s {s} map {map_open} act {act_open}");
                        let strip = (l.strip.0, l.strip.1, 320, STRIP_H);
                        let slots = (l.slot(0).0, l.slot(0).1, 8 * SLOT_DX, SLOT_ROW_H);
                        // Insert #15647 B13: the slot row is centred on the canvas (|left gap - right gap| <= 1).
                        assert!((slots.0 - (w - slots.0 - slots.2)).abs() <= 1, "{tag}: slot row off centre {slots:?}");
                        assert!(slots.0 >= l.hand.0 + 48 + 2, "{tag}: slot row over the hand box");
                        let hand = (l.hand.0, l.hand.1, 48, HAND_H);
                        // Insert #15780 part 1: the second hand box beside the hand box, on the same row.
                        let hand2 = (l.hand2.0, l.hand2.1, 48, HAND_H);
                        assert_eq!((hand2.0, hand2.1), (hand.0 + 48, hand.1), "{tag}: hand boxes not side by side");
                        let mut parts = vec![("strip", strip), ("slots", slots), ("hand", hand), ("hand2", hand2), ("map tab", map_tab_rect(&l)),
                                             ("log", log_rect(&l)), ("log tab", log_tab_rect(&l)), ("act tab", act_tab_rect(&l, act_open))];
                        if map_open {
                            parts.push(("minimap", map_rect(&l)));
                        }
                        if act_open {
                            parts.extend((0..ACT_BUTTONS.len()).map(|k| ("act button", act_button_rect(&l, k))));
                        }
                        for (i, (na, a)) in parts.iter().enumerate() {
                            assert!(inside(*a, w, h), "{tag}: {na} {a:?} past the canvas");
                            for (nb, b) in &parts[i + 1..] {
                                assert!(!over(*a, *b), "{tag}: {na} {a:?} over {nb} {b:?}");
                            }
                        }
                        // Anchors: strip centred at the top; slot row and hand box on the bottom edge; minimap, MAP tab
                        // and log window on the right edge; action bar right above the slot row, on its left edge.
                        assert_eq!((strip.0 * 2 + 320 - w).abs() <= 1 && strip.1 == 0, true, "{tag}: strip");
                        assert_eq!((slots.1 + slots.3, hand.0, hand.1 + hand.3), (h, 0, h), "{tag}: bottom row");
                        let log = log_rect(&l);
                        assert_eq!(log.0 + log.2, w - LOG_MARGIN, "{tag}: log right edge");
                        let mt = map_tab_rect(&l);
                        if map_open {
                            let m = map_rect(&l);
                            assert_eq!((m.0 + m.2, m.1, mt.0), (w - LOG_MARGIN, STRIP_H + 4, m.0), "{tag}: minimap");
                        } else {
                            assert_eq!((mt.0 + mt.2, mt.1), (w - LOG_MARGIN, STRIP_H + 4), "{tag}: MAP tab");
                        }
                        let at = act_tab_rect(&l, act_open);
                        assert_eq!(at.1 + at.3 + 1, slots.1, "{tag}: action bar above the slot row");
                        // Insert #15706 part 2 (B5) + Insert #15732 B23: the 10 buttons span the slot row.
                        let (b0, b9) = (act_button_rect(&l, 0), act_button_rect(&l, ACT_BUTTONS.len() - 1));
                        assert_eq!((b0.0, b9.0 + b9.2), (slots.0, slots.0 + slots.2), "{tag}: action bar not on the slot row's edges");
                        assert_eq!(act_tab_rect(&l, false).0, b0.0, "{tag}: closed ACT tab at the bar's left edge");
                        n += 1;
                    }
                }
                layouts.push(Layout::new(w as u32, h as u32));
            }
        }
        assert_eq!(n, 4 * layouts.len());
        // Cards: the mark card of each slot, an enemy card under each strip socket and the biggest centred card (the
        // F10 panel, 320 x 200) lie inside every canvas; so a resize while a card is open keeps it inside, because
        // the card is placed again from the new layout at the next frame.
        for l in &layouts {
            for k in 0..8 {
                for size in [(52, 27), (120, 80)] {
                    let r = mark_card_place(l, k, size);
                    assert!(inside(r, l.w, l.h) && r.1 + r.3 <= l.slot(k).1, "{}x{} mark {k} {r:?}", l.w, l.h);
                }
            }
            for sx in (0..320).step_by(16) {
                let r = strip_card_place(l, sx, (0, 15, 60, 40));
                assert!(inside(r, l.w, l.h) && r.1 >= STRIP_H, "{}x{} enemy {sx} {r:?}", l.w, l.h);
            }
            let c = centre_card(l, (320, 200));
            assert!(inside(c, l.w, l.h), "{}x{} centred {c:?}", l.w, l.h);
            assert!(((c.0 * 2 + 320) - l.w).abs() <= 1 && ((c.1 * 2 + 200) - l.h).abs() <= 1, "{}x{} not centred {c:?}", l.w, l.h);
        }
    }

    /// Insert #15263 part 2c (a): a minimap pixel gives back the tile that `mini_px` put there (frame = no tile), and
    /// the jump centres the shown view on that tile, kept inside the sector plus the band.
    /// Insert #15647 B5: every action bar label pixel has a contrast of 4.5 or more against the lightest wood tone of
    /// the button, in each state (normal, on = gold frame, off = grey checker), with the tactical palette.
    #[test]
    fn act_bar_labels_readable() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe) = (root.join("rom/JA1.gog"), root.join("build/game113b/JA.EXE"));
        if !iso.exists() || !exe.exists() {
            return;
        }
        let (iso, exe) = (iso.to_str().unwrap(), exe.to_str().unwrap());
        let (c, d) = (crate::common(iso).unwrap(), crate::panel::panel_data(iso, exe).unwrap());
        let pal = crate::palette(iso, 0).unwrap();
        let rgb = |i: u8| (pal[3 * i as usize], pal[3 * i as usize + 1], pal[3 * i as usize + 2]);
        let n = |c: (u8, u8, u8)| crate::mapdesk::nearest(&pal, c);
        let ink = n(ACT_INK);
        let wood = TAB_WOOD.map(n);
        for b in ACT_BUTTONS {
            for (on, grey) in [(false, false), (true, false), (false, true)] {
                let mut buf = vec![0u8; 64000];
                let mut table0 = c.remap[0];
                let mut p = crate::panel::Painter { d: &d, buf: &mut buf, table0: &mut table0, table29: crate::panel::table29(&c) };
                draw_act_button(&mut p, &pal, (0, 0), ACT_W, b.label(), on, grey);
                let px: Vec<u8> = (0..TAB_H).flat_map(|y| (0..ACT_W).map(move |x| (x, y))).map(|(x, y)| buf[(y * 320 + x) as usize]).collect();
                let lit = px.iter().filter(|&&v| v == ink).count();
                assert!(lit >= 4 * b.label().len(), "{}: label ink pixels {lit}", b.label());
                for w in wood {
                    let r = contrast((rgb(ink), rgb(w)));
                    assert!(r >= 4.5, "{} on {on} grey {grey}: ink {:?} on wood {:?} = {r:.2}", b.label(), rgb(ink), rgb(w));
                }
            }
        }
    }

    #[test]
    fn act_bar_rects() {
        let over = |a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)| a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3;
        let l = Layout::new(640, 360);
        // Insert #15732 B23: the bar spans the slot row (x 128..511): 10 faces of 38 / 39 pixels, no gap.
        assert_eq!(act_tab_rect(&l, false), (128, 305, 26, 12), "closed tab at the bar's left edge, y h - 55");
        assert_eq!(act_button_rect(&l, 0), (128, 305, 38, 12));
        assert_eq!(act_button_rect(&l, 1), (166, 305, 38, 12));
        assert_eq!(act_button_rect(&l, 2), (204, 305, 39, 12));
        assert_eq!(act_button_rect(&l, 9), (473, 305, 39, 12));
        for k in 1..ACT_BUTTONS.len() {
            let (a, b) = (act_button_rect(&l, k - 1), act_button_rect(&l, k));
            assert_eq!(a.0 + a.2, b.0, "gap before button {k}");
        }
        assert_eq!(act_tab_rect(&l, true), (514, 305, 26, 12));
        assert_eq!(log_rect(&l), (432, 82, 204, 221), "640 x 360: the log ends 2 px above the bar row");
        assert_eq!(log_rect(&Layout::new(960, 540)).3, 540 - 42 - 4 - 82, "960 x 540: the log reaches the slot row");
        assert!(ACT_BUTTONS.iter().all(|b| 4 * b.label().len() as i32 + 4 <= ACT_W - 1), "labels keep 2 clear columns");
        assert_eq!(ACT_W, 38);
        // Every surface at once fits the list (none dropped).
        let mut full = Layout::new(640, 360);
        let ids = [SurfaceId::Log, SurfaceId::Mark, SurfaceId::Enemy, SurfaceId::Hint, SurfaceId::Help, SurfaceId::TabLog, SurfaceId::TabMap,
                   SurfaceId::MiniMap, SurfaceId::TabAct].into_iter().chain((0..ACT_BUTTONS.len() as u8).map(SurfaceId::ActButton));
        let mut n = 0;
        for (k, id) in ids.enumerate() {
            full.add_surface(Surface { id, kind: SurfaceKind::Card, rect: (k as i32, 0, 1, 1) });
            n += 1;
        }
        assert_eq!(full.surfaces.iter().flatten().count(), n, "a surface was dropped");
        for (w, h) in [(640, 360), (960, 540)] {
            for open in [false, true] {
                let mut l = Layout::new(w, h);
                l.map_open = open;
                let t = act_tab_rect(&l, open);
                let mut parts = vec![t];
                parts.extend((0..ACT_BUTTONS.len()).map(|k| act_button_rect(&l, k)));
                for (i, a) in parts.iter().enumerate() {
                    assert!(a.1 + a.3 < l.slot(0).1, "{w}x{h}: above the slot row");
                    assert!(a.0 >= LOG_MARGIN && a.0 + a.2 <= w as i32 - LOG_MARGIN);
                    for b in [log_rect(&l), log_tab_rect(&l), map_tab_rect(&l), map_rect(&l), (l.hand.0, l.hand.1, 48, HAND_H), (l.hand2.0, l.hand2.1, 48, HAND_H)] {
                        assert!(!over(*a, b), "{w}x{h} {open}: {a:?} over {b:?}");
                    }
                    for b in &parts[i + 1..] {
                        assert!(!open || !over(*a, *b), "{w}x{h}: {a:?} over {b:?}");
                    }
                }
            }
        }
        assert_eq!(ACT_BUTTONS.map(|b| (b.label(), b.key(), b.switch())), [("CROUCH", None, None), ("SNEAK", None, None), ("SWAP", None, None), ("DRINK", None, None), ("CAMO", None, None), ("MAX AIM", None, Some(0)),
                   ("RSV PTS", None, Some(1)), ("NEXT", Some(b' '), None), ("ENEMY", Some(13), None), ("LOOK", None, None)]);
        assert_eq!((crouch_label(4), crouch_label(5), crouch_label(0x1B)), ("CROUCH", "STAND", "CROUCH"));
        let rec = crate::soldier::REC;
        let mut sol = vec![0u8; 48 * rec];
        sol[2 * rec + 0x1F3] = 1;
        sol[2 * rec + 0x1EA] = 5;
        assert_eq!(anim_word(&sol, 2), 5);
        assert!(crouch_possible(&sol, 2));
        sol[2 * rec + 0x1B2] = 0x6C;
        assert!(!crouch_possible(&sol, 2), "in water");
        sol[2 * rec + 0x1B4] = 0x1C;
        assert!(crouch_possible(&sol, 2), "0x1C object: not water");
        sol[2 * rec + 0x1EA] = 3;
        assert!(!crouch_possible(&sol, 2), "anim below 4");
        sol[8 * rec + 0x1F3] = 0;
        sol[8 * rec + 0x1E8] = 5;
        assert!(!crouch_possible(&sol, 8), "not a merc slot");
        sol[2 * rec + 0x1F3] = 12;       // the word at +0x200 = bytes 0..1 of record 3
        sol[3 * rec] = 4;
        assert_eq!(anim_word(&sol, 2), 4);
        // SWAP: hp 15+, in play, an item in the second hand.
        let mut sol = vec![0u8; 48 * rec];
        sol[rec + 0x183] = 15;
        sol[rec + 0x138] = 1;
        sol[rec + 12] = 7;
        assert!(swap_possible(&sol, 1));
        sol[rec + 0x183] = 14;
        assert!(!swap_possible(&sol, 1), "hp below 15");
        sol[rec + 0x183] = 15;
        sol[rec + 0x138] = 0;
        assert!(!swap_possible(&sol, 1), "not in play");
        sol[rec + 0x138] = 1;
        sol[rec + 12] = 0;
        assert!(!swap_possible(&sol, 1), "second hand empty: the press opens the inventory");
        sol.copy_within(rec..2 * rec, 8 * rec);
        sol[8 * rec + 12] = 7;
        assert!(!swap_possible(&sol, 8), "not a merc slot");
        assert!(SWAP_X >= 271 && SWAP_X < 320);
        // DRINK / CAMO: an entry 0..11 with the item, nothing held, a merc slot.
        let mut sol = vec![0u8; 48 * rec];
        assert!(!item_possible(&sol, 3, 0, 0) && !item_possible(&sol, 3, 0, 1), "no item");
        sol[3 * rec + 12 * 11] = 0x41;
        assert!(item_possible(&sol, 3, 0, 0) && !item_possible(&sol, 3, 0, 1), "canteen in entry 11: DRINK only");
        assert!(!item_possible(&sol, 3, 0x10, 0), "an item held");
        sol[3 * rec + 12 * 11] = 0x4F;
        assert!(item_possible(&sol, 3, 0, 0), "water");
        sol[3 * rec + 12 * 11] = 0;
        sol[3 * rec + 12 * 12] = 0x41;
        assert!(!item_possible(&sol, 3, 0, 0), "entry 12 is not taken");
        sol[3 * rec] = 0x47;
        assert!(item_possible(&sol, 3, 0, 1) && !item_possible(&sol, 3, 0, 0) && !item_possible(&sol, 3, 0, 2), "kit in a hand: CAMO only");
        sol[9 * rec] = 0x47;
        assert!(!item_possible(&sol, 9, 0, 1), "not a merc slot");
        assert_eq!(ACT_BUTTONS.map(|b| b.item_kind()).iter().flatten().count(), 2);
        assert_eq!((ActButton::Drink.item_kind(), ActButton::Camo.item_kind()), (Some(0), Some(1)));
        // LOOK: no popup cursor (mode 3, value 0x94), not in the overview.
        assert!(look_possible(1, 0, 1) && look_possible(2, 0x46, 3));
        assert!(!look_possible(3, 0, 1), "mode 3: tile popup");
        assert!(!look_possible(1, 0x94, 1), "value 0x94: tile popup");
        assert!(!look_possible(1, 0, 0), "overview: overview click");
        // SNEAK: the latch flips; with the action bar closed (ui_revamp off here) it adds no Shift.
        let l0 = sneak_lit();
        assert_eq!(sneak_toggle(), !l0);
        assert_eq!(sneak_lit(), !l0);
        assert!(!sneak_shift(1), "no action bar: no Shift");
        assert_eq!(sneak_toggle(), l0);
    }

    #[test]
    fn mini_tile_and_jump() {
        for (w, h) in [(640, 360), (960, 540)] {
            let mut l = Layout::new(w, h);
            l.map_open = true;
            let (mx, my, mw, mh) = map_rect(&l);
            for (c, r) in (0..MAP).map(|i| (i, i)).chain((0..MAP).map(|i| (MAP - 1 - i, i))) {
                let (px, py) = mini_px(c, r);
                assert_eq!(mini_tile(&l, mx + 2 + px, my + 2 + py), Some((c, r)), "{w}x{h} {c},{r}");
            }
            assert_eq!(mini_tile(&l, mx, my), None);
            assert_eq!(mini_tile(&l, mx + 1, my + 50), None);
            assert_eq!(mini_tile(&l, mx + mw - 1, my + mh - 1), None);
            assert_eq!(mini_tile(&l, mx + mw - 3, my + mh - 3), Some((55, 55)));
            let (cols, rows) = l.view_tiles();
            let (c0, r0) = mini_jump_corner(&l, (28, 28));
            assert_eq!((c0 + cols / 2, r0 + rows / 2), (28, 28), "{w}x{h}");
            let far = mini_jump_corner(&l, (0, 55));
            assert_eq!(far, (clamp_shown(-cols / 2, cols), clamp_shown(55 - rows / 2, rows)));
        }
        mini_jump_set((4, 5));
        assert_eq!(take_mini_jump(), Some((4, 5)));
        assert_eq!(take_mini_jump(), None);
    }
}
