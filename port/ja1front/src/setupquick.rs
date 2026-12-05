//! #93 QUICK SAVES tab (Insert #14904 items 3-6, port only; mocks v3 c14902 + v4 c14903 on #93): the quick save and
//! the kept sets (quickkeep.rs) of the picked game, on the GAMES sheet of the setup screen. A child module of
//! setup.rs (it uses the setup picture parts). The tab band: `GAMES | QUICK SAVES | CHEATS | [-] NAME [+] |
//! BACK`; the game box shows on QUICK SAVES and CHEATS (setupcheattab.rs), and - / + pick the previous / next game (as a row click on GAMES).
//! Rows: row 1 = QUICK SAVE, then the kept sets newest first; no control on a row, a click frames it. Buttons (v3
//! kit: the bevel of the tactical bar in the stone colours; pressed = the bevel turned round for one frame; dim = flat
//! and grey): KEEP / USE / COPY / DELETE act on the framed row. A game whose GAME.LCK another port holds: USE and
//! DELETE dim. Nothing here changes a byte the game reads, except USE (the day files of the picked game).
use super::*;
use crate::quickkeep::{self, Kept};

/// The things of the tab band of the GAMES and QUICK SAVES sheets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Band {
    Games,
    Quick,
    Cheats,
    Minus,
    Plus,
    Back,
}

/// The buttons under the help box of QUICK SAVES.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QBtn {
    Keep,
    Use,
    Copy,
    Delete,
}

const QBTNS: [(QBtn, &str); 4] = [(QBtn::Keep, "KEEP"), (QBtn::Use, "USE"), (QBtn::Copy, "COPY"), (QBtn::Delete, "DELETE")];
const QUICK_TAB: &str = "QUICK SAVES";
const CHEATS_TAB: &str = "CHEATS";
/// The name of row 1.
pub const QUICK_ROW: &str = "QUICK SAVE";
/// Tab band (v4 mock): the tabs from x 8, 7 pixels apart; the game box 70 wide, 6 pixels left of BACK.
const BAND_X: i32 = 8;
const BOX_W: i32 = 70;
const BOX_GAP: i32 = 6;
/// The time a pressed button shows (one frame of the window loop).
pub(super) const DOWN_MS: u32 = 60;

/// One row of QUICK SAVES.
#[derive(Clone, Debug, PartialEq)]
pub struct QRow {
    pub name: String,
    /// The right cell: `D2 S39 14,875`, `Same as quick`, or `No quick save`.
    pub cell: String,
    /// None = row 1 (QUICK SAVE).
    pub kept: Option<Kept>,
    pub team: Vec<String>,
    /// Real time of the file (row 1: QUICK.SAV's time) or of the keep.
    pub time_ns: u128,
}

/// The QUICK SAVES sheet state (inside Games: the GAMES sheet keeps its list for COPY and - / +).
#[derive(Clone, Debug, Default)]
pub struct Quick {
    pub rows: Vec<QRow>,
    /// The framed row.
    pub sel: usize,
    pub page: usize,
    pub hover: Option<usize>,
    pub btn: Option<QBtn>,
    /// The button drawn pressed (one frame).
    pub down: Option<QBtn>,
    /// KEEP: the name typed so far, and the red line of a refused name.
    pub entry: Option<String>,
    pub err: Option<String>,
    /// COPY: the rows show the games; a click copies the framed set there.
    pub copy: bool,
    /// DELETE: the framed row's right cell asks.
    pub del: bool,
    /// What the last action did (the help says it until the pointer moves to a row or a button).
    pub note: Option<String>,
    /// Another port holds GAME.LCK of the picked game.
    pub held: bool,
    /// The row of the AUTO set that goes next (when 5 rolling AUTO sets are there).
    pub next_go: Option<usize>,
}

/// The colours of the v3 kit (the mock's RGB, 8-bit) in the room palette.
pub(super) struct Kit {
    pub(super) face: u8,
    pub(super) hi: u8,
    pub(super) lo: u8,
    pub(super) outl: u8,
    pub(super) well_f: u8,
}

pub(super) fn kit(pal: &[u8; 768]) -> Kit {
    let n = |r: i32, g: i32, b: i32| nearest(pal, (r + 2) / 4, (g + 2) / 4, (b + 2) / 4);
    Kit { face: n(64, 86, 116), hi: n(126, 164, 180), lo: n(22, 30, 44), outl: n(4, 8, 20), well_f: n(24, 33, 46) }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum BState {
    Up,
    Down,
    Dim,
}

/// A v3 button (build4.py `button`): outline, face, bevel light top-left (up) or bottom-right (down); dim = flat.
pub(super) fn button(p: &mut Painter, k: &Kit, b: (i32, i32, i32, i32), s: &str, st: BState, fg: u8) {
    button_dx(p, k, b, s, st, fg, 0);
}

/// A bottom plate button (Insert #15361 part 2: box = text width + 7). DrawText centres by the advance widths, and the
/// last glyph's advance holds 1 blank column, so the text goes 1 pixel right: 2 clear columns each side of the ink.
pub(super) fn plate_button(p: &mut Painter, k: &Kit, b: (i32, i32, i32, i32), s: &str, st: BState, fg: u8) {
    button_dx(p, k, b, s, st, fg, 1);
}

/// The - or + box of the band (Insert #15361 part 3): the font 1 `+` is 6 wide with 1 blank column before its 3 ink
/// columns and 2 after, so centred by its width its ink sat 1 pixel left; `+` goes 1 pixel right (`-` is centred).
pub(super) fn band_button(p: &mut Painter, k: &Kit, b: (i32, i32, i32, i32), s: &str, fg: u8) {
    button_dx(p, k, b, s, BState::Up, fg, (s == "+") as i32);
}

/// `button` with the text `dx` pixels right of the box centre.
#[allow(clippy::too_many_arguments)]
fn button_dx(p: &mut Painter, k: &Kit, (x, y, w, h): (i32, i32, i32, i32), s: &str, st: BState, fg: u8, dx: i32) {
    fill(p.buf, x, y, w, h, k.outl);
    if st == BState::Dim {
        fill(p.buf, x + 1, y + 1, w - 2, h - 2, CELL_RIM);
        p.text(s.as_bytes(), x + w / 2 + dx, y + (h - 6) / 2, true, OFF, 3, 1);
        return;
    }
    let (tl, br) = if st == BState::Up { (k.hi, k.lo) } else { (k.lo, k.hi) };
    fill(p.buf, x + 1, y + 1, w - 2, h - 2, if st == BState::Up { k.face } else { CELL_RIM });
    fill(p.buf, x + 1, y + 1, w - 2, 1, tl);
    fill(p.buf, x + 1, y + 1, 1, h - 2, tl);
    fill(p.buf, x + 1, y + h - 2, w - 2, 1, br);
    fill(p.buf, x + w - 2, y + 1, 1, h - 2, br);
    let d = (st == BState::Down) as i32;
    p.text(s.as_bytes(), x + w / 2 + dx + d, y + (h - 6) / 2 + d, true, fg, 3, 1);
}

/// The yellow marker of the picked game (v3 G) in the old switch place of row slot `r`.
fn marker(buf: &mut [u8], r: usize) {
    let (x, y) = switchbox::place(r);
    for i in 0..5 {
        fill(buf, x + 10 + i, y + 1 + i, 1, 9 - 2 * i, LIT);
    }
}

/// The frame round both cells of row slot `r` (v3: the picked save), 1 pixel in the cell light colour.
fn frame(buf: &mut [u8], r: usize) {
    let ((x0, y0), (x2, _)) = (switchbox::place(r), switchbox::place(10 + r));
    let (x1, y1) = (x2 + 106, y0 + 11);
    fill(buf, x0 - 1, y0 - 2, x1 - x0 + 2, 1, CELL_LIGHT);
    fill(buf, x0 - 1, y1 + 1, x1 - x0 + 2, 1, CELL_LIGHT);
    fill(buf, x0 - 1, y0 - 2, 1, y1 - y0 + 4, CELL_LIGHT);
    fill(buf, x1, y0 - 2, 1, y1 - y0 + 4, CELL_LIGHT);
}

/// The buttons of a sheet bottom from x 30: (kind, text, box), 1 pixel apart (v3 `bottom`).
pub(super) fn bottom_boxes<K: Copy>(fonts: &[crate::panel::Font; 3], names: &[(K, &'static str)]) -> Vec<(K, &'static str, (i32, i32, i32, i32))> {
    let mut x = PLATE.0;
    names.iter().map(|&(k, t)| {
        let w = panel::text_width(fonts, 1, t.as_bytes()) + 7;
        x += w + 1;
        (k, t, (x - w - 1, PLATE_Y - 1, w, PLATE_H + 1))
    }).collect()
}

pub(super) fn inside((bx, by, bw, bh): (i32, i32, i32, i32), x: i32, y: i32) -> bool {
    bx <= x && x < bx + bw && by <= y && y < by + bh
}

/// The rows of the QUICK SAVES sheet of game folder `dir`.
pub fn quick_rows(dir: &std::path::Path) -> Vec<QRow> {
    let qpath = crate::iso::any_case(&dir.join("QUICK.SAV"));
    let qbytes = std::fs::read(&qpath).ok();
    let sum = |b: &[u8]| crate::quicksave::summary(b, true);
    let mtime = |p: &std::path::Path| {
        std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos())
    };
    let qs = qbytes.as_deref().and_then(sum);
    let mut rows = vec![QRow {
        name: QUICK_ROW.into(),
        cell: match (&qbytes, &qs) {
            (_, Some(s)) => crate::quicksave::row_cell(s),
            (Some(_), None) => "Not a save".into(),
            (None, None) => "No quick save".into(),
        },
        kept: None,
        team: qs.map(|s| s.team).unwrap_or_default(),
        time_ns: mtime(&qpath),
    }];
    for k in quickkeep::list(dir) {
        let b = std::fs::read(crate::iso::any_case(&k.folder.join("QUICK.SAV"))).ok();
        let s = b.as_deref().and_then(sum);
        let cell = match (&b, &qbytes, &s) {
            (Some(a), Some(q), _) if a == q => "Same as quick".to_string(),
            (_, _, Some(s)) => crate::quicksave::row_cell(s),
            (Some(_), _, None) => "Not a save".into(),
            _ => "No quick save".into(),
        };
        rows.push(QRow { name: k.name.clone(), cell, team: s.map(|s| s.team).unwrap_or_default(), time_ns: k.time_ns, kept: Some(k) });
    }
    rows
}

/// #93 Insert #14904: the band (both sheets) and the QUICK SAVES sheet.
impl Setup {
    /// The picked game's folder.
    pub(super) fn game_dir(&self) -> std::path::PathBuf {
        crate::games::dir(&self.saves, &self.game)
    }

    /// The band boxes: the three tabs, the game box buttons (`quick`: QUICK SAVES and CHEATS), BACK.
    pub(super) fn band_boxes(&self, quick: bool) -> Vec<(Option<Band>, &'static str, (i32, i32, i32, i32))> {
        let (_, by, _, bh) = TAB_BAND;
        let mut x = BAND_X;
        let mut v: Vec<_> = [(Some(Band::Games), GAMES_TAB), (Some(Band::Quick), QUICK_TAB), (Some(Band::Cheats), CHEATS_TAB)]
            .into_iter()
            .map(|(k, t)| {
                let w = panel::text_width(&self.pd.fonts, 1, t.as_bytes()) + 4;
                x += w + TAB_GAP;
                (k, t, (x - w - TAB_GAP, by, w, bh))
            })
            .collect();
        if quick {
            let (wx, wy, ww, wh) = self.game_box();
            v.push((Some(Band::Minus), "-", (wx + 1, wy + 1, 9, wh - 2)));
            v.push((Some(Band::Plus), "+", (wx + ww - 10, wy + 1, 9, wh - 2)));
        }
        v.push((Some(Band::Back), BACK_TEXT, self.back_box()));
        v
    }

    /// The game box of the band (v4: a well with - and +, BOX_GAP pixels left of BACK).
    fn game_box(&self) -> (i32, i32, i32, i32) {
        let (bx, ..) = self.back_box();
        let (_, by, _, bh) = TAB_BAND;
        (bx - BOX_GAP - BOX_W, by, BOX_W, bh)
    }

    pub(super) fn band_at(&self, x: i32, y: i32) -> Option<Band> {
        let quick = self.games.as_ref().is_some_and(|g| g.quick.is_some() || g.cheat.is_some());
        self.band_boxes(quick).into_iter().find(|&(_, _, b)| inside(b, x, y)).and_then(|(k, _, _)| k)
    }

    /// The band picture: `shown` = the shown tab, `lit` = the band thing under the pointer.
    pub(super) fn draw_band(&self, p: &mut Painter, shown: Band, lit: Option<Band>) {
        let k = kit(&self.pal);
        let quick = shown != Band::Games;
        for (kind, t, (x, y, w, h)) in self.band_boxes(quick) {
            match kind {
                Some(Band::Minus) | Some(Band::Plus) => {
                    band_button(p, &k, (x, y, w, h), t, if lit == kind { LIT } else { ON });
                }
                _ => {
                    if kind == Some(shown) {
                        fill(p.buf, x, y, w, h, TAB_EDGE);
                        fill(p.buf, x + 1, y + 1, w - 2, h - 2, 18);
                    }
                    let fg = if kind.is_none() { OFF } else if kind == Some(shown) || kind == lit { LIT } else { ON };
                    p.text(t.as_bytes(), x + 2, y + 3, false, fg, 3, 1);
                }
            }
        }
        if quick {
            // The well (build4.py `well`): dark rim, the light bottom row and right column; the buttons go on top.
            let (x, y, w, h) = self.game_box();
            fill(p.buf, x, y, w, h, k.lo);
            fill(p.buf, x + 1, y + 1, w - 2, h - 2, k.well_f);
            fill(p.buf, x + 1, y + h - 1, w - 1, 1, k.hi);
            fill(p.buf, x + w - 1, y + 1, 1, h - 1, k.hi);
            for (kind, t, b) in self.band_boxes(true).into_iter().filter(|(k, ..)| matches!(k, Some(Band::Minus) | Some(Band::Plus))) {
                band_button(p, &k, b, t, if lit == kind { LIT } else { ON });
            }
            p.text(self.game.as_bytes(), x + w / 2, y + (h - 6) / 2, true, LIT, 3, 1);
        }
    }

    /// The GAMES plates as v3 buttons (mock G) with their boxes.
    pub(super) fn games_buttons(&self) -> Vec<(GPlate, &'static str, (i32, i32, i32, i32))> {
        bottom_boxes(&self.pd.fonts, &GPLATES)
    }

    /// The v3 buttons of the GAMES sheet: NEW / COPY / DELETE, the marker in the picked game's row.
    pub(super) fn draw_games_kit(&self, p: &mut Painter, g: &Games) {
        let k = kit(&self.pal);
        for (kind, t, b) in self.games_buttons() {
            let active = match kind {
                GPlate::New => g.entry.is_some() && g.copy_of.is_none(),
                GPlate::Copy => g.copy_of.is_some(),
                GPlate::Delete => g.del,
                GPlate::Back => false,
            };
            let st = if kind == GPlate::Delete && self.game == crate::games::MAIN { BState::Dim } else { BState::Up };
            plate_button(p, &k, b, t, st, if active || g.plate == Some(kind) { LIT } else { ON });
        }
        if let Some(i) = g.list.iter().position(|n| *n == self.game).filter(|i| i / GAME_ROWS == g.page) {
            marker(p.buf, i % GAME_ROWS);
        }
    }

    /// Opens QUICK SAVES for the picked game (the band tab, key Tab or Q on GAMES).
    pub fn open_quick(&mut self, steps: &mut Vec<Step>) -> Act {
        if self.games.is_none() {
            self.games_reload(None);
        }
        self.quick_reload(Some(0), None);
        self.draw();
        steps.push(Step::Show(self.buf.clone(), 0));
        Act::None
    }

    /// Reads the rows again; `sel` = the row to frame (None: the same name as before, else row 1); `note` = the help.
    fn quick_reload(&mut self, sel: Option<usize>, note: Option<String>) {
        let dir = self.game_dir();
        let rows = quick_rows(&dir);
        let held = crate::games::held(&dir);
        let Some(g) = self.games.as_mut() else { return };
        let old = g.quick.take().unwrap_or_default();
        let sel = sel.unwrap_or_else(|| old.rows.get(old.sel).and_then(|r| rows.iter().position(|x| x.name == r.name)).unwrap_or(0)).min(rows.len() - 1);
        let rolling: Vec<usize> = rows.iter().enumerate().filter(|(_, r)| r.kept.as_ref().is_some_and(|k| k.auto && k.reason.rolls())).map(|(i, _)| i).collect();
        let next_go = (rolling.len() >= quickkeep::KEEP_AUTO).then(|| rolling[rolling.len() - 1]);
        g.quick = Some(Quick { page: sel / GAME_ROWS, sel, rows, held, note, next_go, btn: old.btn, ..Default::default() });
    }

    fn quick_pages(q: &Quick) -> usize {
        let n = if q.copy { 0 } else { q.rows.len() + (q.entry.is_some() && q.sel == 0) as usize };
        n.div_ceil(GAME_ROWS).max(1)
    }

    /// The row (an index in `rows`, or in the game list while COPY asks) at (x, y).
    pub fn quick_row_at(&self, x: i32, y: i32) -> Option<usize> {
        let g = self.games.as_ref()?;
        let q = g.quick.as_ref()?;
        let n = if q.copy { g.list.len() } else { q.rows.len() };
        let page = if q.copy { 0 } else { q.page };
        (0..GAME_ROWS).find_map(|r| {
            let ((lx, ly), (rx, _)) = (switchbox::place(r), switchbox::place(10 + r));
            let i = page * GAME_ROWS + r;
            (lx <= x && x < rx + ROW_W && ly - 3 <= y && y < ly + 11 && i < n).then_some(i)
        })
    }

    fn qbtn_at(&self, x: i32, y: i32) -> Option<QBtn> {
        bottom_boxes(&self.pd.fonts, &QBTNS).into_iter().find(|&(_, _, b)| inside(b, x, y)).map(|(k, _, _)| k)
    }

    /// A button that has nothing to do now: USE and DELETE on row 1 or while another port plays the game.
    fn qbtn_dim(q: &Quick, b: QBtn) -> bool {
        match b {
            QBtn::Use | QBtn::Delete => q.sel == 0 || q.held,
            QBtn::Keep => q.sel == 0 && q.rows[0].cell == "No quick save",
            QBtn::Copy => q.rows[q.sel].cell == "No quick save",
        }
    }

    pub(super) fn quick_hover(&mut self, x: i32, y: i32) -> bool {
        let (h, b, band) = (self.quick_row_at(x, y), self.qbtn_at(x, y), self.band_at(x, y));
        let Some(g) = self.games.as_mut() else { return false };
        let Some(q) = g.quick.as_mut() else { return false };
        if (h, b, band) == (q.hover, q.btn, g.band) {
            return false;
        }
        if h.is_some() || b.is_some() {
            q.note = None;
        }
        (q.hover, q.btn, g.band) = (h, b, band);
        self.draw();
        true
    }

    pub(super) fn quick_show(&mut self, steps: &mut Vec<Step>) -> Act {
        self.draw();
        steps.push(Step::Show(self.buf.clone(), 0));
        Act::None
    }

    /// The pressed frame of button `b` (v3: the bevel turned round), then the picture at rest after the action.
    fn press_frame(&mut self, b: QBtn, steps: &mut Vec<Step>) {
        if let Some(q) = self.games.as_mut().and_then(|g| g.quick.as_mut()) {
            q.down = Some(b);
        }
        self.draw();
        steps.push(Step::Show(self.buf.clone(), DOWN_MS));
        if let Some(q) = self.games.as_mut().and_then(|g| g.quick.as_mut()) {
            q.down = None;
        }
    }

    /// Ends a name entry, COPY or the DELETE question (no file changes).
    fn quick_cancel(&mut self) {
        if let Some(q) = self.games.as_mut().and_then(|g| g.quick.as_mut()) {
            (q.entry, q.err, q.copy, q.del) = (None, None, false, false);
            q.page = q.page.min(Self::quick_pages(q) - 1);
        }
    }

    fn quick_frame_row(&mut self, i: usize, steps: &mut Vec<Step>) -> Act {
        if let Some(q) = self.games.as_mut().and_then(|g| g.quick.as_mut()) {
            (q.sel, q.page, q.note) = (i, i / GAME_ROWS, None);
        }
        self.quick_show(steps)
    }

    /// - / + in the band: the previous / next game is picked (as a row click on GAMES); the rows are its rows.
    pub(super) fn quick_step_game(&mut self, d: i32, steps: &mut Vec<Step>) -> Act {
        let Some(g) = self.games.as_ref() else { return Act::None };
        let n = g.list.len() as i32;
        let at = g.list.iter().position(|x| *x == self.game).unwrap_or(0) as i32;
        let to = (at + d).rem_euclid(n.max(1)) as usize;
        let act = self.pick(to, &mut vec![]);
        let note = (act == Act::Game).then(|| format!("Now the lever plays {}, and these tabs work on it.", self.game));
        self.quick_reload(Some(0), note);
        if act == Act::Game {
            steps.push(Step::Sfx(switchbox::FX_SWITCH, 0x2B11, 20, true));
        }
        self.quick_show(steps);
        act
    }

    pub(super) fn quick_press(&mut self, x: i32, y: i32, right: bool, steps: &mut Vec<Step>) -> Act {
        if right {
            return Act::None;
        }
        let Some(q) = self.games.as_ref().and_then(|g| g.quick.clone()) else { return Act::None };
        if q.del {
            // Only a click on the red cell deletes; any other click = no.
            let r = q.sel % GAME_ROWS;
            let (rx, ry) = switchbox::place(10 + r);
            if q.sel / GAME_ROWS == q.page && rx <= x && x < rx + ROW_W && ry - 3 <= y && y < ry + 11 {
                return self.quick_delete(steps);
            }
            self.quick_cancel();
            return self.quick_show(steps);
        }
        if q.copy {
            if let Some(i) = self.quick_row_at(x, y) {
                return self.quick_copy_to(i, steps);
            }
            self.quick_cancel();
            return self.quick_show(steps);
        }
        if let Some(b) = self.qbtn_at(x, y) {
            return self.quick_button(b, steps);
        }
        match self.band_at(x, y) {
            Some(Band::Games) => {
                self.quick_cancel();
                if let Some(g) = self.games.as_mut() {
                    g.quick = None;
                }
                return self.quick_show(steps);
            }
            Some(Band::Cheats) => {
                self.quick_cancel();
                return self.open_cheats(steps);
            }
            Some(Band::Minus) => return self.quick_step_game(-1, steps),
            Some(Band::Plus) => return self.quick_step_game(1, steps),
            Some(Band::Back) => return self.close_games(steps),
            _ => {}
        }
        if q.entry.is_some() {
            self.quick_cancel();
        }
        match self.quick_row_at(x, y) {
            Some(i) => self.quick_frame_row(i, steps),
            None if Self::on_lever(x, y) => self.pull(steps),
            None => self.quick_show(steps),
        }
    }

    fn quick_button(&mut self, b: QBtn, steps: &mut Vec<Step>) -> Act {
        let Some(q) = self.games.as_ref().and_then(|g| g.quick.clone()) else { return Act::None };
        if Self::qbtn_dim(&q, b) {
            return Act::None;
        }
        if q.entry.is_some() && b == QBtn::Keep {
            return self.quick_keep_name(steps);
        }
        self.quick_cancel();
        self.press_frame(b, steps);
        let q = self.games.as_mut().and_then(|g| g.quick.as_mut()).expect("quick sheet");
        match b {
            QBtn::Keep => {
                q.entry = Some(String::new());
                q.page = Self::quick_pages(q) - 1;
                if q.sel != 0 {
                    q.page = q.sel / GAME_ROWS;
                }
                self.quick_show(steps)
            }
            QBtn::Copy => {
                if self.games.as_ref().is_some_and(|g| g.list.len() < 2) {
                    let n = Some("No other game: make one with NEW on GAMES first.".to_string());
                    self.games.as_mut().and_then(|g| g.quick.as_mut()).expect("quick sheet").note = n;
                } else {
                    self.games.as_mut().and_then(|g| g.quick.as_mut()).expect("quick sheet").copy = true;
                }
                self.quick_show(steps)
            }
            QBtn::Delete => {
                q.del = true;
                q.page = q.sel / GAME_ROWS;
                self.quick_show(steps)
            }
            QBtn::Use => self.quick_use(steps),
        }
    }

    /// USE: an AUTO keep of the quick save now, then the framed set is the day files (Continue and Alt+R load it).
    fn quick_use(&mut self, steps: &mut Vec<Step>) -> Act {
        let Some(q) = self.games.as_ref().and_then(|g| g.quick.clone()) else { return Act::None };
        let Some(k) = q.rows[q.sel].kept.clone() else { return Act::None };
        let dir = self.game_dir();
        let had = q.rows[0].cell != "No quick save";
        let note = match quickkeep::use_set(&dir, &k) {
            Ok(()) => {
                let old = if had {
                    quickkeep::list(&dir).first().map(|n| format!(" The old one is {}.", n.name)).unwrap_or_default()
                } else {
                    String::new()
                };
                format!("{} is the quick save now: Continue and Alt+R load it.{}", k.name, old)
            }
            Err(e) => e,
        };
        self.quick_reload(None, Some(note));
        steps.push(Step::Sfx(switchbox::FX_SWITCH, 0x2B11, 20, true));
        self.quick_show(steps)
    }

    /// Enter (or KEEP again) on a typed name: row 1 = a new kept set; a kept row = its new name (then it stays).
    fn quick_keep_name(&mut self, steps: &mut Vec<Step>) -> Act {
        let Some(q) = self.games.as_ref().and_then(|g| g.quick.clone()) else { return Act::None };
        let Some(name) = q.entry.clone() else { return Act::None };
        let dir = self.game_dir();
        let done = match &q.rows[q.sel].kept {
            None => quickkeep::keep_own(&dir, &name),
            Some(k) => quickkeep::rename(&dir, k, &name),
        };
        match done {
            Ok(_) => {
                let n = crate::games::check_name(&name).unwrap_or(name);
                let what = if q.sel == 0 { format!("The quick save is kept as {}. It never goes by itself.", n) } else { format!("{} is {} now. It never goes by itself.", q.rows[q.sel].name, n) };
                self.quick_reload(Some(0), Some(what));
                let at = self.games.as_ref().and_then(|g| g.quick.as_ref()).and_then(|q| q.rows.iter().position(|r| r.name == n)).unwrap_or(0);
                if let Some(q) = self.games.as_mut().and_then(|g| g.quick.as_mut()) {
                    (q.sel, q.page) = (at, at / GAME_ROWS);
                }
            }
            Err(e) => {
                if let Some(q) = self.games.as_mut().and_then(|g| g.quick.as_mut()) {
                    q.err = Some(e);
                }
            }
        }
        self.quick_show(steps)
    }

    /// COPY: game row `i` gets the framed set in its kept list (its own quick save stays).
    fn quick_copy_to(&mut self, i: usize, steps: &mut Vec<Step>) -> Act {
        let Some(g) = self.games.as_ref() else { return Act::None };
        let Some(q) = g.quick.clone() else { return Act::None };
        let Some(to) = g.list.get(i).cloned() else { return Act::None };
        if to == self.game {
            return Act::None;
        }
        let (dir, tdir) = (self.game_dir(), crate::games::dir(&self.saves, &to));
        let done = match &q.rows[q.sel].kept {
            None => quickkeep::copy_quick(&dir, &self.game, &tdir),
            Some(k) => quickkeep::copy_to(k, &tdir),
        };
        let note = match done {
            Ok(p) => format!("{} is in the kept list of {} as {}. Its quick save stays.", q.rows[q.sel].name, to,
                             p.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default()),
            Err(e) => e,
        };
        self.quick_cancel();
        if let Some(q) = self.games.as_mut().and_then(|g| g.quick.as_mut()) {
            q.note = Some(note);
        }
        self.quick_show(steps)
    }

    /// Yes to DELETE: the set goes to saves/TRASH.
    fn quick_delete(&mut self, steps: &mut Vec<Step>) -> Act {
        let Some(q) = self.games.as_ref().and_then(|g| g.quick.clone()) else { return Act::None };
        let Some(k) = q.rows[q.sel].kept.clone() else { return Act::None };
        let note = match quickkeep::trash(&self.saves, &k) {
            Ok(_) => format!("{} is in saves/TRASH now; no file is erased.", k.name),
            Err(e) => e,
        };
        self.quick_reload(Some(q.sel.saturating_sub(1)), Some(note));
        self.quick_show(steps)
    }

    /// The keys: Up / Down frame, PgDn / PgUp the page, K U C Del the buttons, - + the game, Tab / G back to GAMES,
    /// Esc / Enter back to SETUP. While a name is typed: A-Z 0-9 (8 at most), Backspace, Enter keeps, Esc = no.
    pub(super) fn quick_key(&mut self, name: &str, steps: &mut Vec<Step>) -> Act {
        let Some(q) = self.games.as_mut().and_then(|g| g.quick.as_mut()) else { return Act::None };
        if let Some(e) = q.entry.as_mut() {
            let c = name.strip_prefix("Keypad ").unwrap_or(name);
            match name {
                "Return" | "Keypad Enter" => return self.quick_keep_name(steps),
                "Escape" => {
                    self.quick_cancel();
                }
                "Backspace" => {
                    e.pop();
                    q.err = None;
                }
                _ if c.len() == 1 && c.as_bytes()[0].is_ascii_alphanumeric() => {
                    if e.len() < crate::games::NAME_MAX {
                        e.push(c.as_bytes()[0].to_ascii_uppercase() as char);
                    }
                    q.err = None;
                }
                _ => return Act::None,
            }
            return self.quick_show(steps);
        }
        if q.del || q.copy {
            // Esc or any other key = no.
            self.quick_cancel();
            return self.quick_show(steps);
        }
        let (sel, last, pages, page) = (q.sel, q.rows.len() - 1, Self::quick_pages(q), q.page);
        match name {
            "Up" => self.quick_frame_row(sel.saturating_sub(1), steps),
            "Down" => self.quick_frame_row((sel + 1).min(last), steps),
            "PageDown" | "PageUp" => {
                let p = if name == "PageDown" { (page + 1).min(pages - 1) } else { page.saturating_sub(1) };
                if p == page {
                    return Act::None;
                }
                self.quick_frame_row((p * GAME_ROWS).min(last), steps)
            }
            "K" => self.quick_button(QBtn::Keep, steps),
            "U" => self.quick_button(QBtn::Use, steps),
            "C" => self.quick_button(QBtn::Copy, steps),
            "Delete" => self.quick_button(QBtn::Delete, steps),
            "minus" | "Keypad -" | "-" => self.quick_step_game(-1, steps),
            "plus" | "equal" | "Keypad +" | "+" => self.quick_step_game(1, steps),
            "Tab" | "G" => {
                if let Some(g) = self.games.as_mut() {
                    g.quick = None;
                }
                self.quick_show(steps)
            }
            "Escape" | "Return" | "Keypad Enter" => self.close_games(steps),
            _ => Act::None,
        }
    }

    /// The help of QUICK SAVES: (head, text, red line).
    fn quick_help(&self, g: &Games, q: &Quick) -> (String, String, Option<String>) {
        let max = crate::games::NAME_MAX;
        let row = &q.rows[q.sel];
        let held = q.held.then(|| format!("{} is in play: USE and DELETE wait.", self.game));
        if q.del {
            return ("Delete".into(), format!("Delete {}? The files go to saves/TRASH.", row.name), None);
        }
        if q.copy {
            return ("Copy".into(), format!("Copy {} to which game? It goes to the kept list there; the quick save there stays.", row.name), None);
        }
        if q.entry.is_some() {
            let h = if q.sel == 0 {
                format!("A name for a copy of the QUICK SAVE: A to Z, 0 to 9, up to {}. A kept save never goes by itself.", max)
            } else {
                format!("A new name for {}: A to Z, 0 to 9, up to {}. Then it never goes by itself.", row.name, max)
            };
            return ("Keep".into(), h, q.err.clone());
        }
        if let Some(b) = q.btn {
            let dim = Self::qbtn_dim(q, b);
            let h = match b {
                QBtn::Keep if q.sel == 0 => "A copy of the QUICK SAVE with your name; it never goes by itself. Key K.".to_string(),
                QBtn::Keep => format!("A new name for {}; then it never goes by itself. Key K.", row.name),
                QBtn::Use if q.held => format!("{} is in play now: USE waits until that game ends.", self.game),
                QBtn::Use if dim => "The QUICK SAVE is what Continue and Alt+R load already.".into(),
                QBtn::Use => format!("{} becomes the quick save of {}: Continue and Alt+R load it. The quick save now is kept as AUTO first. Key U.", row.name, self.game),
                QBtn::Copy => format!("{} to the kept list of another game; the game the lever plays stays. Key C.", row.name),
                QBtn::Delete if q.held => format!("{} is in play now: DELETE waits until that game ends.", self.game),
                QBtn::Delete if dim => "The QUICK SAVE cannot go here: a new day or NEW GAME replaces it.".into(),
                QBtn::Delete => format!("{} goes to saves/TRASH; no file is erased. Key Del.", row.name),
            };
            let head = QBTNS.iter().find(|x| x.0 == b).map(|x| x.1).unwrap_or_default();
            return (format!("{}{}", &head[..1], head[1..].to_ascii_lowercase()), h, None);
        }
        match g.band {
            Some(Band::Minus) | Some(Band::Plus) => {
                let w = if g.band == Some(Band::Minus) { "previous" } else { "next" };
                return ("Game".into(), format!("The {} game: the lever plays it, and these tabs work on it.", w), None);
            }
            Some(Band::Games) => return ("Games".into(), "The game list: the game the lever plays.".into(), None),
            Some(Band::Back) => return ("Back".into(), "Back to SETUP.".into(), None),
            _ => {}
        }
        if let Some(n) = &q.note {
            return ("Done".into(), n.clone(), held);
        }
        let i = q.hover.unwrap_or(q.sel);
        let r = &q.rows[i];
        let h = match &r.kept {
            None if r.cell == "No quick save" => format!("{}: no quick save now. Alt+S in the game makes one.", self.game),
            None => format!("{}. Alt+R and Continue load it; the {} newest AUTO stay.", quickkeep::date_time(r.time_ns), quickkeep::KEEP_AUTO),
            Some(k) => {
                let stays = if q.next_go == Some(i) {
                    format!(" Next to go of the {}.", quickkeep::KEEP_AUTO)
                } else if k.auto && k.reason.rolls() {
                    format!(" One of the {} newest AUTO.", quickkeep::KEEP_AUTO)
                } else {
                    " It stays.".into()
                };
                format!("{}, {}: {}.{}", self.game, quickkeep::date_time(k.time_ns), k.reason.text(), stays)
            }
        };
        let pages = Self::quick_pages(q);
        let keys = if q.hover.is_none() && pages > 1 { format!(" PgDn, PgUp: page {} of {}.", q.page + 1, pages) } else { String::new() };
        // The team: as many names as the box holds, then "+n" (8 long names do not fit beside the rest).
        let n_team = r.team.len();
        // The page keys go last; they drop when nothing else makes room (the band has no page mark: v4).
        let text = [keys.clone(), String::new()]
            .iter()
            .flat_map(|keys| (0..=n_team).rev().map(move |n| (n, keys.clone())))
            .map(|(n, keys)| match (n, n_team - n) {
                (0, 0) => format!("{}{}", h, keys),
                (0, m) => format!("{} {} mercs.{}", h, m, keys),
                (n, 0) => format!("{} {}.{}", h, r.team[..n].join(", "), keys),
                (n, m) => format!("{} {} +{}.{}", h, r.team[..n].join(", "), m, keys),
            })
            .find(|t| self.help_fits(&r.name, t, held.as_deref()))
            .unwrap_or_else(|| format!("{}{}", h, keys));
        (r.name.clone(), text, held)
    }

    /// The help "[head] text" and the red line fit the HELP_LINES lines of the box.
    fn help_fits(&self, head: &str, text: &str, red: Option<&str>) -> bool {
        let n = wrap_px(&self.pd.fonts, &format!("[{}] {}", head, text), HELP_TEXT_W).len() + red.map_or(0, |r| wrap_px(&self.pd.fonts, r, HELP_TEXT_W).len());
        n <= HELP_LINES
    }

    /// The QUICK SAVES picture (mocks v3 Q1/Q2, v4 Q8).
    pub(super) fn draw_quick(&mut self) {
        let Some(g) = self.games.clone() else { return };
        let Some(q) = g.quick.clone() else { return };
        let (room, _) = self.data.room();
        crate::office::put(&mut self.buf, room, 0, 0);
        let sw = self.data.swbox.clone();
        part(&mut self.buf, &sw, 0, 0, 282, 200, 0, 0);
        let (head, help, err) = self.quick_help(&g, &q);
        let (picked, red) = (self.game.clone(), self.red);
        let k = kit(&self.pal);
        let btns = bottom_boxes(&self.pd.fonts, &QBTNS);
        let mut buf = std::mem::take(&mut self.buf);
        let mut table0 = self.c.remap[0];
        let mut p = Painter { d: &self.pd, buf: &mut buf, table0: &mut table0, table29: panel::table29(&self.c) };
        self.draw_band(&mut p, Band::Quick, g.band);
        for r in 0..GAME_ROWS {
            blank_slot(p.buf, r);
            blank_slot(p.buf, 10 + r);
            let ((x, y), (x2, y2)) = (switchbox::place(r), switchbox::place(10 + r));
            if q.copy {
                // COPY (v3 Q5): the rows show the games; the picked game says "This game".
                let Some(n) = g.list.get(r) else { continue };
                let lit = q.hover == Some(r) && *n != picked;
                let fg = if lit { LIT } else { ON };
                let cell = if *n == picked { "This game".to_string() } else { crate::games::cell(&g.sums[r]) };
                p.text(n.as_bytes(), x + 30, y + 2, false, fg, 3, 1);
                p.text(cell.as_bytes(), x2 + 5, y2 + 2, false, fg, 3, 1);
                continue;
            }
            let i = q.page * GAME_ROWS + r;
            let typing_new = q.entry.is_some() && q.sel == 0 && i == q.rows.len();
            let (name, cell, fg) = if typing_new {
                (format!("{}_", q.entry.clone().unwrap_or_default()), "Copy of quick".to_string(), LIT)
            } else if let Some(row) = q.rows.get(i) {
                let auto = row.kept.as_ref().is_some_and(|k| k.auto);
                let fg = if q.hover == Some(i) { LIT } else if auto { OFF } else { ON };
                match &q.entry {
                    Some(e) if i == q.sel && q.sel != 0 => (format!("{}_", e), row.cell.clone(), LIT),
                    _ => (row.name.clone(), row.cell.clone(), fg),
                }
            } else {
                continue;
            };
            p.text(name.as_bytes(), x + 6, y + 2, false, fg, 3, 1);
            let asks = q.del && i == q.sel;
            p.text(if asks { DEL_ASK.to_string() } else { cell }.as_bytes(), x2 + 5, y2 + 2, false, if asks { red } else { fg }, 3, 1);
        }
        if !q.copy && q.sel / GAME_ROWS == q.page {
            frame(p.buf, q.sel % GAME_ROWS);
        }
        well(p.buf, &sw);
        help_box(&mut p, Some(&head), &help, None, err.as_deref(), red, None);
        let (cx, cy, cw, ch) = lever_box(panel::text_width(&p.d.fonts, 1, LEVER_TEXT.as_bytes()));
        fill(p.buf, cx, cy, cw, ch, CELL_FILL);
        p.text(LEVER_TEXT.as_bytes(), cx + cw / 2, cy + 1, true, OFF, 3, 1);
        for (b, t, bx) in btns {
            let active = match b {
                QBtn::Keep => q.entry.is_some(),
                QBtn::Copy => q.copy,
                QBtn::Delete => q.del,
                QBtn::Use => false,
            };
            let st = if Self::qbtn_dim(&q, b) { BState::Dim } else if q.down == Some(b) { BState::Down } else { BState::Up };
            plate_button(&mut p, &k, bx, t, st, if active || q.btn == Some(b) { LIT } else { ON });
        }
        self.buf = buf;
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::open_setup;
    use super::*;

    /// Clear columns left and right of the light text ink of an Up button with box `b` and text `t` (ink = the
    /// text colour ON; the dark shadow does not count), inside the bevel.
    fn clear_cols(s: &Setup, b: (i32, i32, i32, i32), t: &str, band: bool) -> (i32, i32) {
        let k = kit(&s.pal);
        let mut buf = vec![0u8; 320 * 200];
        let mut table0 = s.c.remap[0];
        let mut p = Painter { d: &s.pd, buf: &mut buf, table0: &mut table0, table29: panel::table29(&s.c) };
        if band {
            band_button(&mut p, &k, b, t, ON);
        } else {
            plate_button(&mut p, &k, b, t, BState::Up, ON);
        }
        let (x, y, w, h) = b;
        let ink: Vec<bool> = (x + 2..x + w - 2)
            .map(|xx| (y + 2..y + h - 2).any(|yy| buf[(yy * 320 + xx) as usize] == ON))
            .collect();
        let first = ink.iter().position(|&i| i).expect("no text ink") as i32;
        let last = ink.iter().rposition(|&i| i).unwrap() as i32;
        (first, ink.len() as i32 - 1 - last)
    }

    /// Insert #15361 part 2: each Up bottom button (QUICK SAVES, GAMES, CHEATS UNDO) has as many clear face columns
    /// left of its text ink as right of it, and at least 2.
    #[test]
    fn bottom_button_text_centred() {
        let Some((_g, s)) = open_setup() else { return };
        let mut boxes: Vec<(&str, (i32, i32, i32, i32))> = bottom_boxes(&s.pd.fonts, &QBTNS).into_iter().map(|(_, t, b)| (t, b)).collect();
        boxes.extend(bottom_boxes(&s.pd.fonts, &GPLATES).into_iter().map(|(_, t, b)| (t, b)));
        boxes.extend(bottom_boxes(&s.pd.fonts, &[((), "UNDO")]).into_iter().map(|(_, t, b)| (t, b)));
        for (t, b) in boxes {
            let (l, r) = clear_cols(&s, b, t, false);
            assert!(l == r && l >= 2, "{t}: {l} clear columns left, {r} right");
        }
    }

    /// Insert #15361 part 3: the - and + band boxes have the same clear columns left and right of the glyph.
    #[test]
    fn band_plus_minus_centred() {
        let Some((_g, s)) = open_setup() else { return };
        for (k, t, b) in s.band_boxes(true) {
            if matches!(k, Some(Band::Minus) | Some(Band::Plus)) {
                let (l, r) = clear_cols(&s, b, t, true);
                assert_eq!(l, r, "{t}: {l} clear columns left, {r} right");
            }
        }
    }

    fn game_with_quick(tag: &str) -> Option<(impl Drop, Setup, std::path::PathBuf)> {
        let (g, mut s) = open_setup()?;
        let root = std::env::temp_dir().join(format!("ja1_setupquick_{}_{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let saves = root.join("saves");
        for d in [saves.clone(), saves.join("B")] {
            std::fs::create_dir_all(&d).unwrap();
        }
        std::fs::write(saves.join("QUICK.SAV"), [1u8, 2, 3]).unwrap();
        std::fs::write(saves.join("DAY.SAV"), [4u8]).unwrap();
        s.set_saves(saves.clone(), "");
        Some((g, s, saves))
    }

    /// The layout rules (mutant hardening, 2026-11-30): bottom buttons from x 30, text width + 7 wide (Insert #15361), 1 pixel apart, the last left of the PULL TO PLAY plate;
    /// band tabs from x 8, text width + 4, TAB_GAP apart; the game box BOX_GAP left of BACK with - and + inside its rim;
    /// `inside` takes the left and top edge, not the right and bottom.
    #[test]
    fn band_and_button_layout() {
        let Some((_g, s)) = open_setup() else { return };
        for names in [&QBTNS[..], &[(QBtn::Keep, "KEEP")][..]] {
            let b = bottom_boxes(&s.pd.fonts, names);
            let mut x = PLATE.0;
            for (k, t, bx) in &b {
                let w = panel::text_width(&s.pd.fonts, 1, t.as_bytes()) + 7;
                assert_eq!(*bx, (x, PLATE_Y - 1, w, PLATE_H + 1), "{k:?}");
                x += w + 1;
            }
        }
        let (lx, ..) = super::super::lever_box(panel::text_width(&s.pd.fonts, 1, LEVER_TEXT.as_bytes()));
        let ends = [bottom_boxes(&s.pd.fonts, &QBTNS).last().map(|b| (b.1, b.2)), bottom_boxes(&s.pd.fonts, &GPLATES).last().map(|b| (b.1, b.2))];
        for (t, (x, _, w, _)) in ends.into_iter().flatten() {
            assert!(x + w < lx, "{t} right edge {} reaches the PULL TO PLAY plate at x {lx}", x + w - 1);
        }
        let band = s.band_boxes(true);
        let mut x = BAND_X;
        for (_, t, b) in &band[..3] {
            let w = panel::text_width(&s.pd.fonts, 1, t.as_bytes()) + 4;
            assert_eq!(*b, (x, TAB_BAND.1, w, TAB_BAND.3), "{t}");
            x += w + TAB_GAP;
        }
        let (bx, ..) = s.back_box();
        let gb = s.game_box();
        assert_eq!(gb, (bx - BOX_GAP - BOX_W, TAB_BAND.1, BOX_W, TAB_BAND.3));
        assert_eq!(band[3], (Some(Band::Minus), "-", (gb.0 + 1, gb.1 + 1, 9, gb.3 - 2)));
        assert_eq!(band[4], (Some(Band::Plus), "+", (gb.0 + gb.2 - 10, gb.1 + 1, 9, gb.3 - 2)));
        assert_eq!(band[5].0, Some(Band::Back));
        assert_eq!(s.band_boxes(false).len(), 4, "no - and + on GAMES");
        let r = (10, 20, 5, 3);
        assert_eq!([inside(r, 10, 20), inside(r, 14, 22), inside(r, 15, 20), inside(r, 10, 23), inside(r, 9, 20), inside(r, 10, 19)],
                   [true, true, false, false, false, false]);
    }

    /// Row hit areas: row r spans x 28 .. 240 and y (26 + 15 r) - 3 .. + 10 (1 pixel gap); rows past the count, none.
    /// Pages: GAME_ROWS rows = 1 page, one more (or the KEEP entry on row 1) = 2; COPY lists the games on 1 page.
    #[test]
    fn quick_rows_hit_and_pages() {
        let Some((_g, mut s)) = open_setup() else { return };
        let row = |n: &str| QRow { name: n.into(), cell: String::new(), kept: None, team: Default::default(), time_ns: 0 };
        s.games_reload(None);
        let g = s.games.as_mut().unwrap();
        g.quick = Some(Quick { rows: (0..GAME_ROWS + 2).map(|i| row(&i.to_string())).collect(), ..Default::default() });
        let at = |s: &Setup, x, y| s.quick_row_at(x, y);
        let y1 = 26 + 15;
        assert_eq!([at(&s, 28, y1), at(&s, 240, y1), at(&s, 241, y1), at(&s, 27, y1)], [Some(1), Some(1), None, None]);
        assert_eq!([at(&s, 100, y1 - 3), at(&s, 100, y1 + 10), at(&s, 100, y1 + 11), at(&s, 100, y1 - 4)],
                   [Some(1), Some(1), None, None], "1 pixel between rows");
        assert_eq!((at(&s, 100, 26 + 30 - 3), at(&s, 100, 26 + 10)), (Some(2), Some(0)));
        assert_eq!((at(&s, 240, 26), at(&s, 241, 26)), (Some(0), None), "row 1 ends where every row ends");
        let q = s.games.as_mut().unwrap().quick.as_mut().unwrap();
        q.page = 1;
        assert_eq!((at(&s, 100, 26), at(&s, 100, 26 + 15), at(&s, 100, 26 + 30)), (Some(GAME_ROWS), Some(GAME_ROWS + 1), None));
        let mut q = Quick { rows: (0..GAME_ROWS).map(|i| row(&i.to_string())).collect(), ..Default::default() };
        assert_eq!(Setup::quick_pages(&q), 1);
        q.entry = Some(String::new());
        assert_eq!(Setup::quick_pages(&q), 2, "the entry row on row 1 adds a row");
        q.sel = 1;
        assert_eq!(Setup::quick_pages(&q), 1, "an entry on a kept row renames: no new row");
        q.rows.push(row("x"));
        assert_eq!(Setup::quick_pages(&q), 2);
        q.copy = true;
        assert_eq!(Setup::quick_pages(&q), 1);
    }

    /// The right cell of a kept row: the same bytes as QUICK.SAV = "Same as quick"; other bytes that are no save =
    /// "Not a save"; no QUICK.SAV in the set = "No quick save". Row 1 with no QUICK.SAV: "No quick save".
    #[test]
    fn kept_row_cells() {
        let Some((_g, mut s, saves)) = game_with_quick("cells") else { return };
        let mut st = vec![];
        s.open_quick(&mut st);
        for k in ["K", "B", "Return"] {
            s.key(k, &mut st);
        }
        let cell = |d: &std::path::Path| quick_rows(d).into_iter().map(|r| r.cell).collect::<Vec<_>>();
        assert_eq!(cell(&saves), ["Not a save", "Same as quick"]);
        std::fs::write(saves.join("KEPT/B/QUICK.SAV"), [9u8]).unwrap();
        assert_eq!(cell(&saves), ["Not a save", "Not a save"]);
        std::fs::remove_file(saves.join("KEPT/B/QUICK.SAV")).unwrap();
        assert_eq!(cell(&saves), ["Not a save", "No quick save"]);
        std::fs::remove_file(saves.join("QUICK.SAV")).unwrap();
        assert_eq!(cell(&saves)[0], "No quick save");
        // the reload keeps the framed row by name and its page; a short list clamps it
        s.quick_reload(Some(5), None);
        let q = s.games.as_ref().unwrap().quick.as_ref().unwrap();
        assert_eq!((q.sel, q.page), (1, 0));
    }

    /// The name entry keys (letters and digits upper case, at most NAME_MAX, other keys nothing, Backspace), Tab / G
    /// back to GAMES, the band clicks (GAMES tab, BACK), and the DELETE question: only a click in the red cell
    /// (x 137..240, the row's y - 3 .. + 10) deletes, a click one pixel outside it = no.
    #[test]
    fn quick_keys_band_and_red_cell() {
        let Some((_g, mut s, saves)) = game_with_quick("keys") else { return };
        let mut st = vec![];
        s.open_quick(&mut st);
        let entry = |s: &Setup| s.games.as_ref().unwrap().quick.as_ref().unwrap().entry.clone();
        for k in ["K", "a", "Keypad 1", "slash", "/", "Backspace", "b"] {
            s.key(k, &mut st);
        }
        assert_eq!(entry(&s).as_deref(), Some("AB"));
        for _ in 0..12 {
            s.key("C", &mut st);
        }
        assert_eq!(entry(&s).map(|e| e.len()), Some(crate::games::NAME_MAX));
        s.key("Escape", &mut st);
        assert_eq!(entry(&s), None);
        for k in ["Tab", "G"] {
            s.key(k, &mut st);
            assert!(s.games.as_ref().unwrap().quick.is_none(), "{k}: back to GAMES");
            s.open_quick(&mut st);
        }
        let mid = |b: (i32, i32, i32, i32)| (b.0 + b.2 / 2, b.1 + b.3 / 2);
        let (gx, gy) = mid(s.band_boxes(true)[0].2);
        s.press(gx, gy, false, &mut st);
        assert!(s.games.as_ref().unwrap().quick.is_none(), "the GAMES tab");
        s.open_quick(&mut st);
        // a kept row 2 for the DELETE question
        for k in ["K", "D", "Return", "Down"] {
            s.key(k, &mut st);
        }
        let rows = |s: &Setup| s.games.as_ref().unwrap().quick.as_ref().unwrap().rows.len();
        assert_eq!(rows(&s), 2);
        let ry = 26 + 15;
        for (x, y) in [(241, ry), (136, ry), (200, ry - 4), (200, ry + 11)] {
            s.key("Delete", &mut st);
            assert!(s.games.as_ref().unwrap().quick.as_ref().unwrap().del);
            s.press(x, y, false, &mut st);
            assert!(!s.games.as_ref().unwrap().quick.as_ref().unwrap().del && rows(&s) == 2, "({x}, {y}) is no");
        }
        s.key("Delete", &mut st);
        s.press(240, ry + 10, false, &mut st);
        assert_eq!(rows(&s), 1, "the red cell's last pixel deletes");
        assert!(!saves.join("KEPT/D").exists());
        let (bx, by) = mid(s.back_box());
        s.press(bx, by, false, &mut st);
        assert!(s.games.is_none(), "BACK closes the sheets");
    }

    /// Pages of QUICK SAVES (GAME_ROWS rows each): KEEP on row 1 shows the page of the new entry row, Escape goes back
    /// when that page ends; KEEP on a kept row stays on its page; a reload keeps the framed row and its page;
    /// PageDown / PageUp move a page and frame its first row. - / + (keys and band) step the game round the list.
    #[test]
    fn quick_paging_and_game_step() {
        let Some((_g, mut s, _saves)) = game_with_quick("page") else { return };
        let mut st = vec![];
        s.open_quick(&mut st);
        let q = |s: &Setup| s.games.as_ref().unwrap().quick.clone().unwrap();
        let keep = |s: &mut Setup, st: &mut Vec<Step>, n: &str| {
            for _ in 0..12 {
                s.key("Up", st);
            }
            for k in ["K", "A", n, "Return"] {
                s.key(k, st);
            }
        };
        for n in ["1", "2", "3", "4", "5", "6"] {
            keep(&mut s, &mut st, n);
        }
        assert_eq!(q(&s).rows.len(), GAME_ROWS);
        for _ in 0..12 {
            s.key("Up", &mut st);
        }
        s.key("K", &mut st);
        assert_eq!(q(&s).page, 1, "the entry row starts page 2");
        s.key("Escape", &mut st);
        assert_eq!(q(&s).page, 0, "no entry: page 2 ends");
        keep(&mut s, &mut st, "7");
        assert_eq!(q(&s).rows.len(), GAME_ROWS + 1);
        for _ in 0..12 {
            s.key("Down", &mut st);
        }
        assert_eq!((q(&s).sel, q(&s).page), (GAME_ROWS, 1));
        s.quick_reload(None, None);
        assert_eq!((q(&s).sel, q(&s).page), (GAME_ROWS, 1), "the reload keeps row and page");
        s.key("PageUp", &mut st);
        assert_eq!((q(&s).sel, q(&s).page), (0, 0));
        s.key("PageUp", &mut st);
        assert_eq!((q(&s).sel, q(&s).page), (0, 0));
        s.key("PageDown", &mut st);
        assert_eq!((q(&s).sel, q(&s).page), (GAME_ROWS, 1));
        assert_eq!(s.key("PageDown", &mut st), Act::None);
        assert_eq!(q(&s).page, 1, "no page 3");
        s.key("PageUp", &mut st);
        s.key("Down", &mut st);
        s.key("K", &mut st);
        assert_eq!((q(&s).sel, q(&s).page, q(&s).entry.is_some()), (1, 0, true), "KEEP on row 2 renames on page 1");
        s.key("Escape", &mut st);
        // - / + step the game round the list (MAIN first)
        let list = s.games.as_ref().unwrap().list.clone();
        assert!(list.len() >= 2 && s.game == crate::games::MAIN, "{list:?}");
        assert_eq!(s.key("plus", &mut st), Act::Game);
        assert_eq!(s.game, list[1]);
        assert!(q(&s).note.is_some() && q(&s).sel == 0);
        s.key("minus", &mut st);
        assert_eq!(s.game, crate::games::MAIN);
        s.key("-", &mut st);
        assert_eq!(&s.game, list.last().unwrap(), "- on MAIN = the last game");
        let b = s.band_boxes(true);
        let (_, _, (x, y, w, h)) = b.iter().find(|x| x.0 == Some(Band::Plus)).cloned().unwrap();
        s.press(x + w / 2, y + h / 2, false, &mut st);
        assert_eq!(s.game, crate::games::MAIN, "+ on the last game = MAIN");
        let (_, _, (x, y, w, h)) = b.iter().find(|x| x.0 == Some(Band::Minus)).cloned().unwrap();
        s.press(x + w / 2, y + h / 2, false, &mut st);
        assert_eq!(&s.game, list.last().unwrap());
    }

    /// Mutant hardening (2026-11-30, second part): the next AUTO to go is the oldest of the KEEP_AUTO rolling AUTO sets
    /// (own sets and AUTO sets of reasons that do not roll do not count; 4 rolling = none); a reload keeps the lit
    /// button; a hover on a row or a button clears the note, the same hover again draws nothing; the red cell's top
    /// pixel deletes; - and + differ with 3 games and a game step plays the switch sound; COPY with one game = a note;
    /// a click on the lever plays, a click beside it does not.
    #[test]
    fn next_to_go_hover_lever_and_steps() {
        use quickkeep::Reason::*;
        let Some((_g, mut s, saves)) = game_with_quick("next") else { return };
        let mut st = vec![];
        s.open_quick(&mut st);
        let q = |s: &Setup| s.games.as_ref().unwrap().quick.clone().unwrap();
        // newest first: rows 1..: Use 50, Quick 40, 30, 20, 10 (the 5 rolling), then own Quick 6, AUTO NewDay 5
        for (f, r, auto, t) in [("A", Quick, true, 10), ("B2", Quick, true, 20), ("C", Quick, true, 30), ("D", Quick, true, 40)] {
            quickkeep::keep(&saves, f, f, r, auto, t).unwrap();
        }
        quickkeep::keep(&saves, "O", "O", Quick, false, 6).unwrap();
        quickkeep::keep(&saves, "N", "N", NewDay, true, 5).unwrap();
        quickkeep::keep(&saves, "P", "P", Own, false, 3).unwrap();
        s.quick_reload(None, None);
        assert_eq!(q(&s).next_go, None, "4 rolling AUTO: none goes yet");
        quickkeep::keep(&saves, "U", "U", Use, true, 50).unwrap();
        s.games.as_mut().unwrap().quick.as_mut().unwrap().btn = Some(QBtn::Copy);
        s.quick_reload(None, None);
        assert_eq!(q(&s).rows[5].name, "A");
        assert_eq!((q(&s).next_go, q(&s).btn), (Some(5), Some(QBtn::Copy)), "the oldest rolling AUTO; the lit button stays");
        // a kept set with a real quick save of other bytes: its own day / sector / funds cell
        if let Ok(real) = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../build/QUICK_t2.SAV")) {
            std::fs::write(saves.join("KEPT/D/QUICK.SAV"), real).unwrap();
            assert_eq!(quick_rows(&saves)[2].cell, "D2 S59 19,200");
        }
        // hover: a row clears the note, a button too; the same place again = no draw
        let ry = 26 + 15;
        s.games.as_mut().unwrap().quick.as_mut().unwrap().note = Some("n".into());
        assert!(s.quick_hover(100, ry));
        assert_eq!((q(&s).note, q(&s).hover), (None, Some(1)));
        assert!(!s.quick_hover(100, ry), "the same hover draws nothing");
        s.games.as_mut().unwrap().quick.as_mut().unwrap().note = Some("n".into());
        let (_, _, (bx, by, bw, bh)) = bottom_boxes(&s.pd.fonts, &QBTNS)[0];
        assert!(s.quick_hover(bx + bw / 2, by + bh / 2));
        assert_eq!((q(&s).note, q(&s).hover), (None, None), "a button clears the note");
        // PageDown on the last page (2 rows there, the first framed) frames nothing
        assert_eq!(q(&s).rows.len(), GAME_ROWS + 2);
        s.key("PageDown", &mut st);
        assert_eq!(q(&s).sel, GAME_ROWS);
        assert_eq!(s.key("PageDown", &mut st), Act::None);
        assert_eq!(q(&s).sel, GAME_ROWS, "no page 3: the frame stays");
        s.key("PageUp", &mut st);
        // the red cell's top pixel (row 2 = kept U)
        s.key("Down", &mut st);
        s.key("Delete", &mut st);
        s.press(200, ry - 3, false, &mut st);
        assert!(!saves.join("KEPT/U").exists(), "the red cell's top pixel deletes");
        // COPY with one game: a note, no copy question
        for d in ["B", "C"] {
            let _ = std::fs::remove_dir_all(saves.join(d));
        }
        s.games_reload(None);
        s.open_quick(&mut st);
        s.key("Down", &mut st);
        click_btn(&mut s, QBtn::Copy, &mut st);
        assert!(!q(&s).copy && q(&s).note.as_deref().unwrap_or("").starts_with("No other game"), "{:?}", q(&s).note);
        // 3 games: the band - goes back, + forward, each with the switch sound
        for d in ["B", "C"] {
            std::fs::create_dir_all(saves.join(d)).unwrap();
        }
        s.games_reload(None);
        s.open_quick(&mut st);
        let b = s.band_boxes(true);
        let (_, _, (x, y, w, h)) = b.iter().find(|x| x.0 == Some(Band::Minus)).cloned().unwrap();
        st.clear();
        s.press(x + w / 2, y + h / 2, false, &mut st);
        assert_eq!(s.game, "C", "- on MAIN = the last of 3");
        assert!(st.iter().any(|x| matches!(x, Step::Sfx(f, ..) if *f == switchbox::FX_SWITCH)), "a game step plays the switch");
        s.key("-", &mut st);
        assert_eq!(s.game, "B", "key - goes back");
        // the lever: a click on it plays, beside it shows
        let (lx, ly) = LEVER;
        assert_eq!(s.press(lx + 1, ly + 1, false, &mut st), Act::Play);
        assert_ne!(s.press(lx - 1, ly + 1, false, &mut st), Act::Play);
    }

    /// The notes of KEEP (row 1: kept as; a kept row: renamed) and of USE with a quick save there (names the old one).
    #[test]
    fn keep_and_use_notes() {
        let Some((_g, mut s, _saves)) = game_with_quick("notes") else { return };
        let mut st = vec![];
        s.open_quick(&mut st);
        let note = |s: &Setup| s.games.as_ref().unwrap().quick.as_ref().unwrap().note.clone().unwrap_or_default();
        for k in ["K", "X", "Return"] {
            s.key(k, &mut st);
        }
        assert!(note(&s).starts_with("The quick save is kept as X."), "{}", note(&s));
        for k in ["Up", "Down", "K", "Y", "Return"] {
            s.key(k, &mut st);
        }
        assert!(note(&s).starts_with("X is Y now."), "{}", note(&s));
        for k in ["Up", "Down", "U"] {
            s.key(k, &mut st);
        }
        assert!(note(&s).starts_with("Y is the quick save now") && note(&s).contains(" The old one is AUTO "), "{}", note(&s));
    }

    /// KEEP on row 1 with a typed name makes an own set with QUICK.SAV's bytes; KEEP on a kept row renames it.
    #[test]
    fn keep_names_and_renames() {
        let Some((_g, mut s, saves)) = game_with_quick("keep") else { return };
        let mut st = vec![];
        s.open_quick(&mut st);
        assert_eq!(s.games.as_ref().unwrap().quick.as_ref().unwrap().rows.len(), 1);
        for k in ["K", "B", "O", "S", "S", "Return"] {
            s.key(k, &mut st);
        }
        let q = s.games.as_ref().unwrap().quick.clone().unwrap();
        assert_eq!(q.rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["QUICK SAVE", "BOSS"]);
        assert_eq!((q.sel, q.rows[1].cell.as_str()), (1, "Same as quick"));
        assert_eq!(std::fs::read(saves.join("KEPT/BOSS/QUICK.SAV")).unwrap(), [1, 2, 3]);
        for k in ["K", "Backspace", "X", "Return"] {
            s.key(k, &mut st);
        }
        let q = s.games.as_ref().unwrap().quick.clone().unwrap();
        assert_eq!(q.rows[1].name, "X", "KEEP on a kept row renames it (the entry starts empty)");
        // A name in use: the red line, no change.
        for k in ["Up", "K", "X", "Return"] {
            s.key(k, &mut st);
        }
        assert_eq!(s.games.as_ref().unwrap().quick.as_ref().unwrap().err.as_deref(), Some("X is in use."));
    }

    /// USE: the framed set becomes QUICK.SAV (and the quick save before it is an AUTO row); row 1: USE and DELETE dim.
    /// COPY never changes the target's QUICK.SAV; DELETE asks, and only the red cell moves the set to TRASH.
    #[test]
    fn use_copy_delete() {
        let Some((_g, mut s, saves)) = game_with_quick("use") else { return };
        std::fs::write(saves.join("B/QUICK.SAV"), [9u8]).unwrap();
        let mut st = vec![];
        s.open_quick(&mut st);
        for k in ["K", "A", "Return"] {
            s.key(k, &mut st);
        }
        std::fs::write(saves.join("QUICK.SAV"), [7u8, 7]).unwrap();
        s.key("Up", &mut st);
        assert_eq!(s.key("U", &mut st), Act::None);
        assert_eq!(std::fs::read(saves.join("QUICK.SAV")).unwrap(), [7, 7], "row 1: USE is dim");
        s.key("Down", &mut st);
        s.key("U", &mut st);
        assert_eq!(std::fs::read(saves.join("QUICK.SAV")).unwrap(), [1, 2, 3], "USE puts A's bytes in place");
        let q = s.games.as_ref().unwrap().quick.clone().unwrap();
        assert!(q.rows.iter().any(|r| r.name.starts_with("AUTO") && r.kept.as_ref().unwrap().reason == quickkeep::Reason::Use));
        assert!(q.note.as_deref().unwrap().starts_with("A is the quick save now"), "{:?}", q.note);
        assert_eq!(q.rows[q.sel].name, "A", "the used row stays framed");
        // COPY to game B (row 2 of the game list).
        s.key("C", &mut st);
        assert!(s.games.as_ref().unwrap().quick.as_ref().unwrap().copy);
        let (lx, ly) = switchbox::place(1);
        s.press(lx + 40, ly + 3, false, &mut st);
        assert_eq!(std::fs::read(saves.join("B/QUICK.SAV")).unwrap(), [9], "COPY leaves B's quick save");
        assert_eq!(std::fs::read(saves.join("B/KEPT/A/QUICK.SAV")).unwrap(), [1, 2, 3]);
        // DELETE: the question, a click elsewhere = no; then the red cell = TRASH.
        s.key("Delete", &mut st);
        s.press(5, 100, false, &mut st);
        assert!(saves.join("KEPT/A").is_dir());
        s.key("Delete", &mut st);
        let sel = s.games.as_ref().unwrap().quick.as_ref().unwrap().sel;
        let (rx, ry) = switchbox::place(10 + sel % GAME_ROWS);
        s.press(rx + 20, ry + 3, false, &mut st);
        assert!(!saves.join("KEPT/A").exists() && saves.join("TRASH/A/QUICK.SAV").is_file());
    }

    /// v4: + in the band picks the next game (the lever's folder follows) and shows its rows.
    #[test]
    fn plus_picks_the_next_game() {
        let Some((_g, mut s, saves)) = game_with_quick("plus") else { return };
        std::fs::create_dir_all(saves.join("C")).unwrap();
        let mut st = vec![];
        s.open_quick(&mut st);
        let b = s.band_boxes(true);
        let (_, _, (x, y, _, _)) = b.iter().find(|x| x.0 == Some(Band::Plus)).unwrap();
        assert_eq!(s.press(x + 2, y + 2, false, &mut st), Act::Game);
        assert_eq!(s.game, "B");
        let q = s.games.as_ref().unwrap().quick.clone().unwrap();
        assert_eq!(q.rows[0].cell, "No quick save");
        assert_eq!(s.start_args()[1], saves.join("B").to_string_lossy());
    }

    /// Item 6: another port holds GAME.LCK: USE and DELETE dim on a kept row.
    #[test]
    fn lock_dims_use_and_delete() {
        let Some((_g, mut s, saves)) = game_with_quick("lock") else { return };
        let _l = crate::games::lock(&saves).unwrap();
        let mut st = vec![];
        s.open_quick(&mut st);
        for k in ["K", "A", "Return"] {
            s.key(k, &mut st);
        }
        let q = s.games.as_ref().unwrap().quick.clone().unwrap();
        assert!(q.held && q.sel == 1);
        assert!(Setup::qbtn_dim(&q, QBtn::Use) && Setup::qbtn_dim(&q, QBtn::Delete) && !Setup::qbtn_dim(&q, QBtn::Copy));
    }

    /// Every help of the sheet (rows, buttons, band, entry, COPY, DELETE, a note with the lock line) fits the 5 lines of
    /// the help box with the longest names: an 8-letter game, an 8-letter set, 8 mercs of 8 letters.
    #[test]
    fn every_quick_help_fits_the_box() {
        let Some((_g, mut s, _saves)) = game_with_quick("fit") else { return };
        let mut st = vec![];
        s.game = "WWWWWWWW".into();
        s.open_quick(&mut st);
        let k = Kept { folder: "x".into(), name: "WWWWWWWW".into(), reason: quickkeep::Reason::Delete, auto: true, time_ns: 1 << 62 };
        let team: Vec<String> = (0..8).map(|_| "WWWWWWWW".to_string()).collect();
        let mut g = s.games.clone().unwrap();
        let mut q = g.quick.clone().unwrap();
        q.rows = vec![QRow { name: QUICK_ROW.into(), cell: "D99 S99 9,999,999".into(), kept: None, team: team.clone(), time_ns: 1 << 62 },
                      QRow { name: k.name.clone(), cell: "Same as quick".into(), kept: Some(k), team, time_ns: 1 << 62 }];
        q.held = true;
        let mut cases = vec![];
        for sel in 0..2 {
            for b in [None, Some(QBtn::Keep), Some(QBtn::Use), Some(QBtn::Copy), Some(QBtn::Delete)] {
                for band in [None, Some(Band::Games), Some(Band::Minus), Some(Band::Back)] {
                    cases.push((Quick { sel, btn: b, ..q.clone() }, band));
                }
            }
            cases.push((Quick { sel, entry: Some("WWWWWWWW".into()), err: Some("WWWWWWWW is in use.".into()), ..q.clone() }, None));
            cases.push((Quick { sel, copy: true, ..q.clone() }, None));
            cases.push((Quick { sel, del: true, ..q.clone() }, None));
            cases.push((Quick { sel, note: Some("WWWWWWWW is the quick save now: Continue and Alt+R load it. The old one is AUTO 23:592.".into()), ..q.clone() }, None));
            cases.push((Quick { sel, rows: vec![q.rows[0].clone(); 9], page: 1, hover: None, ..q.clone() }, None));
        }
        for (c, band) in &cases {
            g.band = *band;
            let (head, help, red) = s.quick_help(&g, c);
            let n = wrap_px(&s.pd.fonts, &format!("[{}] {}", head, help), HELP_TEXT_W).len()
                + red.map_or(0, |r| wrap_px(&s.pd.fonts, &r, HELP_TEXT_W).len());
            assert!(n <= HELP_LINES, "{} lines: [{}] {}", n, head, help);
        }
    }

    /// Mutant hardening (2026-11-30): the help line picks the text of each state: entry on row 1 / a kept row, each
    /// button lit on row 1 / a kept row / while the game is in play, each band place, a row with or without a quick
    /// save, next to go / rolling / own, page keys only with 2 pages, the team names with no "+n" when all fit.
    #[test]
    fn quick_help_picks_the_text() {
        let Some((_g, mut s, _saves)) = game_with_quick("pick") else { return };
        let mut st = vec![];
        s.open_quick(&mut st);
        let mut g = s.games.clone().unwrap();
        let k = Kept { folder: "x".into(), name: "AUTO 10:00".into(), reason: quickkeep::Reason::Quick, auto: true, time_ns: 1 << 60 };
        let team: Vec<String> = ["Grunty", "Hector"].iter().map(|x| x.to_string()).collect();
        let q = Quick {
            rows: vec![QRow { name: QUICK_ROW.into(), cell: "D2 S59 19,200".into(), kept: None, team: team.clone(), time_ns: 1 << 60 },
                       QRow { name: k.name.clone(), cell: "Same as quick".into(), kept: Some(k.clone()), team: vec![], time_ns: 1 << 60 }],
            ..Default::default()
        };
        let help = |s: &Setup, g: &Games, q: &Quick| s.quick_help(g, q);
        let h = |s: &Setup, g: &Games, q: Quick| help(s, g, &q).1;
        let has = |t: String, w: &str| assert!(t.contains(w), "{w:?} not in {t:?}");
        has(h(&s, &g, Quick { entry: Some(String::new()), ..q.clone() }), "A name for a copy");
        has(h(&s, &g, Quick { entry: Some(String::new()), sel: 1, ..q.clone() }), "A new name for AUTO 10:00:");
        has(h(&s, &g, Quick { btn: Some(QBtn::Keep), ..q.clone() }), "A copy of the QUICK SAVE");
        has(h(&s, &g, Quick { btn: Some(QBtn::Keep), sel: 1, ..q.clone() }), "A new name for AUTO 10:00;");
        for (b, held, dim, live) in [(QBtn::Use, "USE waits", "what Continue and Alt+R load", "becomes the quick save"),
                                     (QBtn::Delete, "DELETE waits", "cannot go here", "goes to saves/TRASH")] {
            has(h(&s, &g, Quick { btn: Some(b), sel: 1, held: true, ..q.clone() }), held);
            has(h(&s, &g, Quick { btn: Some(b), ..q.clone() }), dim);
            has(h(&s, &g, Quick { btn: Some(b), sel: 1, ..q.clone() }), live);
            assert_eq!(help(&s, &g, &Quick { btn: Some(b), ..q.clone() }).0, format!("{:?}", b), "the head names the button");
        }
        for (band, head, w) in [(Band::Minus, "Game", "The previous game"), (Band::Plus, "Game", "The next game"),
                                (Band::Games, "Games", "The game list"), (Band::Back, "Back", "Back to SETUP")] {
            g.band = Some(band);
            let (hd, t, _) = help(&s, &g, &q);
            assert_eq!(hd, head);
            has(t, w);
        }
        g.band = None;
        let t = h(&s, &g, q.clone());
        assert!(t.starts_with(&quickkeep::date_time(1 << 60)) && t.ends_with(" Grunty, Hector."), "{t}");
        let mut nq = q.clone();
        nq.rows[0].cell = "No quick save".into();
        has(h(&s, &g, nq), ": no quick save now.");
        has(h(&s, &g, Quick { sel: 1, next_go: Some(1), ..q.clone() }), "Next to go of the 5.");
        has(h(&s, &g, Quick { sel: 1, ..q.clone() }), "One of the 5 newest AUTO.");
        let mut own = q.clone();
        own.rows[1].kept = Some(Kept { auto: false, ..k });
        has(h(&s, &g, Quick { sel: 1, ..own }), "It stays.");
        let mut long = q.clone();
        long.rows.extend(vec![q.rows[1].clone(); GAME_ROWS]);
        has(h(&s, &g, Quick { sel: 1, ..long }), " PgDn, PgUp: page 1 of 2.");
        assert!(!h(&s, &g, q.clone()).contains("PgDn"));
    }

    // Insert #14910 Part A TEST PASS of the QUICK SAVES sheet (screen items 2 and 5).
    fn qs(s: &Setup) -> Quick {
        s.games.as_ref().unwrap().quick.clone().unwrap()
    }

    /// Every file under `dir` (relative path -> bytes): the byte-for-byte picture of a folder.
    fn tree(dir: &std::path::Path) -> std::collections::BTreeMap<String, Vec<u8>> {
        let mut out = std::collections::BTreeMap::new();
        let mut todo = vec![dir.to_path_buf()];
        while let Some(d) = todo.pop() {
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    todo.push(p);
                } else {
                    let rel = p.strip_prefix(dir).unwrap().to_string_lossy().replace('\\', "/");
                    out.insert(rel, std::fs::read(&p).unwrap());
                }
            }
        }
        out
    }

    fn click_btn(s: &mut Setup, b: QBtn, st: &mut Vec<Step>) -> Act {
        let (_, _, (x, y, w, h)) = bottom_boxes(&s.pd.fonts, &QBTNS).into_iter().find(|x| x.0 == b).unwrap();
        s.press(x + w / 2, y + h / 2, false, st)
    }

    /// Esc and Enter from each state: the name entry (Esc = no; Enter on no name = the red line), COPY and the DELETE
    /// question (both keys = no, the sheet stays), the sheet at rest (both keys = back to SETUP). No file changes.
    #[test]
    fn esc_and_enter_from_each_state() {
        let Some((_g, mut s, saves)) = game_with_quick("escent") else { return };
        let mut st = vec![];
        s.open_quick(&mut st);
        for k in ["K", "A", "Return"] {
            s.key(k, &mut st);
        }
        let before = tree(&saves);
        s.key("Up", &mut st);
        for (keys, what) in [(&["K", "B", "Escape"][..], "entry Esc"), (&["Down", "C", "Escape"], "copy Esc"),
                             (&["Down", "C", "Return"], "copy Enter"), (&["Down", "Delete", "Escape"], "delete Esc"),
                             (&["Down", "Delete", "Return"], "delete Enter"), (&["Down", "Delete", "Keypad Enter"], "delete keypad Enter")] {
            for k in keys {
                s.key(k, &mut st);
            }
            let q = qs(&s);
            assert!(q.entry.is_none() && !q.copy && !q.del && q.err.is_none(), "{}: the state stays", what);
            assert_eq!(tree(&saves), before, "{}: a file changed", what);
            s.key("Up", &mut st);
        }
        // Enter on no typed name: the red line, no set; Esc then ends the entry.
        s.key("K", &mut st);
        s.key("Return", &mut st);
        let q = qs(&s);
        assert!(q.entry.is_some() && q.err.is_some(), "Enter on no name: the red line ({:?})", q.err);
        assert_eq!(tree(&saves), before);
        s.key("Escape", &mut st);
        assert!(qs(&s).entry.is_none());
        for k in ["Return", "Escape", "Keypad Enter"] {
            s.key("G", &mut st);
            s.open_quick(&mut st);
            s.key(k, &mut st);
            assert!(s.games.is_none() && s.tab == 0, "{} at rest: back to SETUP", k);
        }
        assert_eq!(tree(&saves), before);
    }

    /// Page 2 (more than 7 rows): PgDn / PgUp, Down past row 7, a click on page 2 and Shift + wheel; the wheel alone
    /// frames nothing (as on GAMES).
    #[test]
    fn page_two_and_wheel() {
        let Some((_g, mut s, saves)) = game_with_quick("page") else { return };
        for k in 1..=9 {
            quickkeep::keep_own(&saves, &format!("S{}", k)).unwrap();
        }
        let qk = OPTS.iter().position(|o| o.key == "qol_keys").unwrap();
        s.v[qk] = OPTS[qk].values.iter().position(|v| v.1 != "0").unwrap();
        let mut st = vec![];
        s.open_quick(&mut st);
        let q = qs(&s);
        assert_eq!((q.rows.len(), Setup::quick_pages(&q)), (10, 2));
        assert_eq!(q.rows[1].name, "S9", "newest first");
        s.key("PageDown", &mut st);
        assert_eq!((qs(&s).page, qs(&s).sel), (1, 7));
        assert_eq!(s.key("PageDown", &mut st), Act::None);
        s.key("PageUp", &mut st);
        assert_eq!((qs(&s).page, qs(&s).sel), (0, 0));
        for _ in 0..7 {
            s.key("Down", &mut st);
        }
        assert_eq!((qs(&s).page, qs(&s).sel), (1, 7), "Down past row 7 turns the page");
        for _ in 0..5 {
            s.key("Down", &mut st);
        }
        assert_eq!(qs(&s).sel, 9, "Down stops at the last row");
        let (lx, ly) = switchbox::place(1);
        s.press(lx + 40, ly + 3, false, &mut st);
        assert_eq!(qs(&s).sel, 8, "a click on page 2 frames its row");
        let (lx, ly) = switchbox::place(5);
        s.press(lx + 40, ly + 3, false, &mut st);
        assert_eq!(qs(&s).sel, 8, "no row 13: nothing");
        s.wheel(false, true, &mut st);
        assert_eq!((qs(&s).page, qs(&s).sel), (0, 0), "Shift + wheel up = PgUp");
        s.wheel(true, false, &mut st);
        assert_eq!((qs(&s).page, qs(&s).sel), (0, 0), "the wheel alone frames nothing");
        s.wheel(true, true, &mut st);
        assert_eq!(qs(&s).page, 1, "Shift + wheel down = PgDn");
    }

    /// No QUICK.SAV and no kept set: one row "No quick save", all four buttons dim; keys and clicks change nothing.
    #[test]
    fn empty_list_dims_every_button() {
        let Some((_g, mut s, saves)) = game_with_quick("empty") else { return };
        std::fs::remove_file(saves.join("QUICK.SAV")).unwrap();
        let mut st = vec![];
        s.open_quick(&mut st);
        let q = qs(&s);
        assert_eq!(q.rows.iter().map(|r| r.cell.as_str()).collect::<Vec<_>>(), ["No quick save"]);
        for b in [QBtn::Keep, QBtn::Use, QBtn::Copy, QBtn::Delete] {
            assert!(Setup::qbtn_dim(&q, b), "{:?} is not dim", b);
        }
        let before = tree(&saves);
        for k in ["K", "U", "C", "Delete", "Down", "PageDown"] {
            s.key(k, &mut st);
        }
        for b in [QBtn::Keep, QBtn::Use, QBtn::Copy, QBtn::Delete] {
            assert_eq!(click_btn(&mut s, b, &mut st), Act::None);
        }
        let q = qs(&s);
        assert!(q.entry.is_none() && !q.copy && !q.del && q.sel == 0);
        assert_eq!(tree(&saves), before);
    }

    /// Each button by a click (the key path is in the tests above), each file action checked byte for byte: KEEP
    /// (all day files of the game), USE (the set's files in place, the old ones as an AUTO set), COPY (the set in B's
    /// kept list, B's own files stay), DELETE (the set moves to TRASH unchanged).
    #[test]
    fn buttons_by_click_byte_for_byte() {
        let Some((_g, mut s, saves)) = game_with_quick("click") else { return };
        std::fs::write(saves.join("OFFICE.SAV"), [5u8, 5]).unwrap();
        std::fs::write(saves.join("B/QUICK.SAV"), [9u8]).unwrap();
        let mut st = vec![];
        s.open_quick(&mut st);
        let day = |d: &std::path::Path| tree(d).into_iter().filter(|(k, _)| !k.contains('/')).collect::<std::collections::BTreeMap<_, _>>();
        let game0 = day(&saves);
        click_btn(&mut s, QBtn::Keep, &mut st);
        assert!(qs(&s).entry.is_some(), "click KEEP: the name entry");
        s.key("A", &mut st);
        click_btn(&mut s, QBtn::Keep, &mut st);
        let mut a = tree(&saves.join("KEPT/A"));
        assert!(a.remove("KEPT.TXT").is_some());
        assert_eq!(a, game0, "KEEP: A holds every day file of the game, byte for byte");
        assert_eq!(day(&saves), game0, "KEEP changes no day file");
        // USE by click on the framed A row (row 1 = dim).
        std::fs::write(saves.join("QUICK.SAV"), [7u8, 7]).unwrap();
        std::fs::write(saves.join("DAY.SAV"), [8u8]).unwrap();
        std::fs::remove_file(saves.join("OFFICE.SAV")).unwrap();
        let game1 = day(&saves);
        let (lx, ly) = switchbox::place(0);
        s.press(lx + 40, ly + 3, false, &mut st);
        assert_eq!(click_btn(&mut s, QBtn::Use, &mut st), Act::None);
        assert_eq!(day(&saves), game1, "row 1: USE is dim");
        let at = qs(&s).rows.iter().position(|r| r.name == "A").unwrap();
        let (lx, ly) = switchbox::place(at);
        s.press(lx + 40, ly + 3, false, &mut st);
        assert_eq!(qs(&s).sel, at);
        click_btn(&mut s, QBtn::Use, &mut st);
        assert_eq!(day(&saves), game0, "USE: the day files are A's, byte for byte");
        let q = qs(&s);
        let auto = q.rows.iter().find_map(|r| r.kept.as_ref().filter(|k| k.reason == quickkeep::Reason::Use)).unwrap();
        let mut old = tree(&auto.folder);
        old.remove("KEPT.TXT");
        assert_eq!(old, game1, "USE: the old day files are the AUTO set, byte for byte");
        // COPY by click, then a click on game B.
        let b0 = day(&saves.join("B"));
        click_btn(&mut s, QBtn::Copy, &mut st);
        assert!(qs(&s).copy);
        let (lx, ly) = switchbox::place(1);
        s.press(lx + 40, ly + 3, false, &mut st);
        assert_eq!(tree(&saves.join("B/KEPT/A")), tree(&saves.join("KEPT/A")), "COPY: B's set = A, byte for byte");
        assert_eq!(day(&saves.join("B")), b0, "COPY: B's own files stay");
        // DELETE by click, then the red cell.
        let a1 = tree(&saves.join("KEPT/A"));
        let sel = qs(&s).sel;
        click_btn(&mut s, QBtn::Delete, &mut st);
        assert!(qs(&s).del);
        let (rx, ry) = switchbox::place(10 + sel % GAME_ROWS);
        s.press(rx + 20, ry + 3, false, &mut st);
        assert!(!saves.join("KEPT/A").exists());
        assert_eq!(tree(&saves.join("TRASH/A")), a1, "DELETE: the set in TRASH, byte for byte");
        assert_eq!(day(&saves), game0, "DELETE changes no day file");
    }

    // Insert #14910 Part B: the TEST PASS of the GAMES sheet (#93 Insert #14813), with the helpers above.
    fn gs(s: &Setup) -> Games {
        s.games.clone().unwrap()
    }

    fn click_plate(s: &mut Setup, b: GPlate, st: &mut Vec<Step>) -> Act {
        let (_, _, (x, y, w, h)) = s.games_buttons().into_iter().find(|x| x.0 == b).unwrap();
        s.press(x + w / 2, y + h / 2, false, st)
    }

    /// COPY by click (the typed name, then COPY again) = a new folder with the picked game's files byte for byte
    /// (no GAME.LCK, its own GAME.TXT); DELETE by click asks, a click elsewhere = no, the red cell = the folder in TRASH
    /// byte for byte and MAIN picked. On MAIN, DELETE is dim. NEW by click makes an empty game.
    #[test]
    fn games_buttons_by_click_byte_for_byte() {
        let Some((_g, mut s, saves)) = game_with_quick("gclick") else { return };
        std::fs::write(saves.join("GAME0.SAV"), [6u8; 9]).unwrap();
        let mut st = vec![];
        s.open_games(&mut st);
        let top = |d: &std::path::Path| tree(d).into_iter().filter(|(k, _)| !k.contains('/')).collect::<std::collections::BTreeMap<_, _>>();
        let main0 = top(&saves);
        assert_eq!(s.key("Delete", &mut st), Act::None);
        assert!(!gs(&s).del, "MAIN: key Del does nothing");
        assert_eq!(click_plate(&mut s, GPlate::Delete, &mut st), Act::None);
        assert!(!gs(&s).del, "MAIN: DELETE is dim");
        click_plate(&mut s, GPlate::Copy, &mut st);
        assert_eq!(gs(&s).copy_of.as_deref(), Some("MAIN"));
        s.key("X", &mut st);
        assert_eq!(click_plate(&mut s, GPlate::Copy, &mut st), Act::Game);
        assert_eq!(s.game, "X");
        let mut x = top(&saves.join("X"));
        assert!(x.remove(crate::games::INFO).is_some(), "COPY: no GAME.TXT");
        let mut want = main0.clone();
        want.remove(crate::games::INFO);
        assert_eq!(x, want, "COPY: X holds MAIN's files byte for byte");
        assert_eq!(top(&saves), main0, "COPY changes no MAIN file");
        let x0 = tree(&saves.join("X"));
        click_plate(&mut s, GPlate::Delete, &mut st);
        assert!(gs(&s).del);
        s.press(5, 100, false, &mut st);
        assert!(!gs(&s).del && saves.join("X").is_dir(), "a click elsewhere = no");
        click_plate(&mut s, GPlate::Delete, &mut st);
        let at = gs(&s).list.iter().position(|n| n == "X").unwrap();
        let (rx, ry) = switchbox::place(10 + at % GAME_ROWS);
        assert_eq!(s.press(rx + 20, ry + 3, false, &mut st), Act::Game);
        assert!(!saves.join("X").exists() && s.game == crate::games::MAIN);
        assert_eq!(tree(&saves.join("TRASH/X")), x0, "DELETE: X in TRASH byte for byte");
        click_plate(&mut s, GPlate::New, &mut st);
        for k in ["N", "E", "W"] {
            s.key(k, &mut st);
        }
        assert_eq!(click_plate(&mut s, GPlate::New, &mut st), Act::Game);
        assert_eq!(tree(&saves.join("NEW")).keys().cloned().collect::<Vec<_>>(), [crate::games::INFO], "NEW: an empty game");
    }

    /// Esc and Enter from each state of GAMES: the name entry (Esc = no; Enter on no name or a name in use = the red
    /// line), the DELETE question (both = no), the sheet at rest (both = back to SETUP). No folder changes.
    #[test]
    fn games_esc_and_enter_from_each_state() {
        let Some((_g, mut s, saves)) = game_with_quick("gesc") else { return };
        let mut st = vec![];
        s.open_games(&mut st);
        s.key("Down", &mut st);
        assert_eq!(s.game, "B");
        let before = tree(&saves);
        for (keys, what) in [(&["N", "Z", "Escape"][..], "new Esc"), (&["C", "Z", "Escape"], "copy Esc"),
                             (&["Delete", "Escape"], "delete Esc"), (&["Delete", "Return"], "delete Enter")] {
            for k in keys {
                s.key(k, &mut st);
            }
            let g = gs(&s);
            assert!(g.entry.is_none() && g.copy_of.is_none() && !g.del && g.err.is_none(), "{}: the state stays", what);
            assert_eq!(tree(&saves), before, "{}: a file changed", what);
        }
        for keys in [&["N", "Return"][..], &["N", "B", "Return"]] {
            for k in keys {
                s.key(k, &mut st);
            }
            assert!(gs(&s).entry.is_some() && gs(&s).err.is_some(), "{:?}: the red line", keys);
            s.key("Escape", &mut st);
        }
        assert_eq!(tree(&saves), before);
        for k in ["Return", "Escape", "Keypad Enter"] {
            s.open_games(&mut st);
            s.key(k, &mut st);
            assert!(s.games.is_none() && s.tab == 0, "{} at rest: back to SETUP", k);
        }
    }

    /// More than 7 games: PgDn / PgUp, Down past row 7 and Shift + wheel turn the page; the wheel alone picks nothing.
    #[test]
    fn games_page_two_and_wheel() {
        let Some((_g, mut s, saves)) = game_with_quick("gpage") else { return };
        for k in 1..=8 {
            std::fs::create_dir_all(saves.join(format!("G{}", k))).unwrap();
        }
        let qk = OPTS.iter().position(|o| o.key == "qol_keys").unwrap();
        s.v[qk] = OPTS[qk].values.iter().position(|v| v.1 != "0").unwrap();
        let mut st = vec![];
        s.open_games(&mut st);
        let g = gs(&s);
        assert_eq!((g.list.len(), Setup::game_pages(&g)), (10, 2));
        s.key("PageDown", &mut st);
        assert_eq!((gs(&s).page, s.game.as_str()), (1, "MAIN"), "PgDn turns the page and picks nothing");
        s.key("PageUp", &mut st);
        for _ in 0..7 {
            s.key("Down", &mut st);
        }
        assert_eq!(gs(&s).page, 1, "Down past row 7 turns the page");
        let picked = s.game.clone();
        s.wheel(true, false, &mut st);
        assert_eq!(s.game, picked, "the wheel alone picks nothing");
        s.wheel(false, true, &mut st);
        assert_eq!(gs(&s).page, 0, "Shift + wheel up = PgUp");
    }
}
