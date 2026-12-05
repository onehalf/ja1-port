//! #93 slice 2 (Insert #15210 items 2, 3, 6): the CHEATS tab of the GAMES sheet (mocks v3 C1..C5 c14902, v4 game box
//! c14903). A child module of setup.rs, beside setupquick.rs (the band, the v3 kit). The file work is setupcheat.rs.
//! Rows: left cell = the action button, right cell = what it acts on (a slider for ADD and AIM: the button label
//! carries the slider value). A button acts at once on QUICK.SAV of the picked game; before the first cheat the old
//! QUICK.SAV is kept as `CHEAT hh:mm`, and UNDO (under the help box) goes back to it. A button with nothing to do is
//! dim; with GAME.LCK held by another port, or no QUICK.SAV, every button is dim and the help says why.
//! REVIVE is always dim: a QUICK.SAV is a fight, and a merc who died in it has no body to give back (setupcheat `dead`).
use super::quick::{bottom_boxes, button, inside, plate_button, kit, BState, DOWN_MS};
use super::*;
use crate::quickkeep;
use crate::setupcheat::{self as sc, Cheat};

/// The rows of the sheet, top to bottom (mock v3 C1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CRow {
    Add,
    Heal,
    Revive,
    Medkits,
    Armor,
    Aim,
}

const CROWS: [(CRow, &str); 6] = [(CRow::Add, "ADD"), (CRow::Heal, "HEAL ALL"), (CRow::Revive, "REVIVE"),
                                  (CRow::Medkits, "MEDKITS"), (CRow::Armor, "BEST ARMOR"), (CRow::Aim, "AIM")];
/// The one button under the help box.
const UNDO: [((), &str); 1] = [((), "UNDO")];
/// Button and slider size in a cell (mock v3: 100 x 11, 3 pixels in). The row buttons are 12 high (Insert #15336:
/// font 1 caps, 6 rows, then sit with 1 clear face row above and below between the bevels); the slider keeps 9 rows.
const CTL_W: i32 = 100;
const CTL_H: i32 = 12;
const SLIDER_H: i32 = 9;
const CTL_IN: i32 = 3;
/// Row buttons (Insert #15353): they cover the switch plate (x+1..x+104), 1 px above the slot top.
const BTN_IN: i32 = 1;
const BTN_W: i32 = 104;

/// The CHEATS sheet state (inside Games, as Quick).
#[derive(Clone, Debug, Default)]
pub struct Cheats {
    /// QUICK.SAV of the picked game reads as a save: its row cell (`D2 S39 14,875`), else None.
    pub save: Option<String>,
    /// Per row: the button has something to do (AIM: per slider stop), and the right cell text.
    pub can: [bool; 6],
    pub aim_can: [bool; 4],
    pub cells: [String; 6],
    /// The slider stops of ADD and AIM.
    pub money: usize,
    pub aim: usize,
    pub hover: Option<CRow>,
    pub undo_hover: bool,
    /// The button drawn pressed (one frame); `undo_down` = UNDO.
    pub down: Option<CRow>,
    pub undo_down: bool,
    /// Another port holds GAME.LCK of the picked game.
    pub held: bool,
    /// A CHEAT set exists (UNDO has something to do).
    pub undo: bool,
    /// What the last action did (help until the pointer moves to a button), and a refused cheat (red line).
    pub note: Option<String>,
    pub err: Option<String>,
}

fn place_of(r: CRow) -> usize {
    CROWS.iter().position(|x| x.0 == r).unwrap_or(0)
}

/// The cheat of row `r` at the slider stops of `c` (None: REVIVE and BEST ARMOR, not in this slice).
fn cheat_of(c: &Cheats, r: CRow) -> Option<Cheat> {
    match r {
        CRow::Add => Some(Cheat::Funds(sc::FUNDS_STEPS[c.money])),
        CRow::Heal => Some(Cheat::Heal),
        CRow::Medkits => Some(Cheat::Medkits),
        CRow::Aim => Some(Cheat::Aim(sc::AIM_STEPS[c.aim])),
        CRow::Armor => Some(Cheat::Armor),
        CRow::Revive => None,
    }
}

/// `5,000` style.
fn grouped(n: i32) -> String {
    let s = n.to_string();
    let mut g = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            g.push(',');
        }
        g.push(ch);
    }
    g
}

/// The button label (ADD and AIM carry the slider value).
fn label(c: &Cheats, r: CRow) -> String {
    let t = CROWS[place_of(r)].1;
    match r {
        CRow::Add => format!("{} {}", t, grouped(sc::FUNDS_STEPS[c.money])),
        CRow::Aim => format!("{} +{}", t, sc::AIM_STEPS[c.aim]),
        _ => t.to_string(),
    }
}

fn dim(c: &Cheats, r: CRow) -> bool {
    c.held || c.save.is_none() || if r == CRow::Aim { !c.aim_can[c.aim] } else { !c.can[place_of(r)] }
}

/// The button box of row slot `k` and the slider box of its right cell.
fn btn_box(k: usize) -> (i32, i32, i32, i32) {
    let (x, y) = switchbox::place(k);
    (x + BTN_IN, y - 1, BTN_W, CTL_H)
}

fn slider_box(k: usize) -> (i32, i32, i32, i32) {
    let (x, y) = switchbox::place(10 + k);
    (x + CTL_IN, y, CTL_W, SLIDER_H)
}

/// The tick x of slider stop `i` of `n` (build3.py `slider`).
fn tick_x(bx: i32, i: usize, n: usize) -> i32 {
    bx + 6 + (CTL_W - 12) * i as i32 / (n as i32 - 1)
}

impl Setup {
    /// The base world for restore (a new game: the file does not depend on it, setupcheat base_world_does_not_matter).
    fn cheat_base(&mut self) -> Option<std::rc::Rc<(crate::world::World, Vec<u8>)>> {
        if self.cheat_base.is_none() {
            let (iso, exe) = self.files.clone();
            let w = crate::world::World::new_game(&iso, &exe, 0, 0).ok()?;
            let jagged = crate::iso::Iso::open(&iso).and_then(|mut d| d.read("DAT/JAGGED.DAT")).ok()?;
            self.cheat_base = Some(std::rc::Rc::new((w, jagged)));
        }
        self.cheat_base.clone()
    }

    /// Opens CHEATS for the picked game (the band tab).
    pub fn open_cheats(&mut self, steps: &mut Vec<Step>) -> Act {
        if self.games.is_none() {
            self.games_reload(None);
        }
        if let Some(g) = self.games.as_mut() {
            g.quick = None;
        }
        self.cheat_reload(None, None);
        self.cheat_show(steps)
    }

    /// Reads QUICK.SAV of the picked game again (the slider stops stay).
    fn cheat_reload(&mut self, note: Option<String>, err: Option<String>) {
        let dir = self.game_dir();
        let held = crate::games::held(&dir);
        let undo = quickkeep::list(&dir).iter().any(|k| k.reason == quickkeep::Reason::Cheat);
        let q = std::fs::read(crate::iso::any_case(&dir.join("QUICK.SAV"))).ok();
        let base = self.cheat_base();
        // The sliders open on their second stop (mock v3 C1: ADD 10,000, AIM +10) and keep their place after that.
        let (money, aim) = self.games.as_ref().and_then(|g| g.cheat.as_ref()).map_or((1, 1), |o| (o.money, o.aim));
        let mut c = Cheats { money, aim, held, undo, note, err, ..Default::default() };
        let w = q.as_deref().zip(base).and_then(|(q, b)| {
            let mut w = b.0.clone();
            crate::quicksave::restore(&mut w, &b.1, q).ok().map(|_| w)
        });
        if let (Some(w), Some(s)) = (&w, q.as_deref().and_then(|q| crate::quicksave::summary(q, true))) {
            c.save = Some(crate::quicksave::row_cell(&s));
            let (live, hurt, room, dead) = (sc::living(&w.soldiers).len(), sc::hurt(w), sc::kit_room(w), sc::dead(w));
            c.can = [true, sc::can(w, Cheat::Heal), false, sc::can(w, Cheat::Medkits), sc::can(w, Cheat::Armor), true];
            c.aim_can = sc::AIM_STEPS.map(|n| sc::can(w, Cheat::Aim(n)));
            let mercs = |n: usize| if n == 0 { "No room".to_string() } else { format!("{} merc{}", n, if n == 1 { "" } else { "s" }) };
            c.cells = [
                String::new(),
                if hurt == 0 { "None hurt".into() } else { format!("{} hurt", hurt) },
                if dead == 0 { "None dead".into() } else { format!("{} dead", dead) },
                mercs(room),
                if sc::armor_room(w) == 0 { "All have it".into() } else { mercs(sc::armor_room(w)) },
                String::new(),
            ];
            if live == 0 {
                c.cells[1] = "No merc".into();
            }
        } else {
            c.cells = std::array::from_fn(|k| if matches!(CROWS[k].0, CRow::Add | CRow::Aim) { String::new() } else { "-".into() });
        }
        if let Some(g) = self.games.as_mut() {
            g.cheat = Some(c);
        }
    }

    fn cheat_show(&mut self, steps: &mut Vec<Step>) -> Act {
        self.draw();
        steps.push(Step::Show(self.buf.clone(), 0));
        Act::None
    }

    fn cheat_btn_at(&self, x: i32, y: i32) -> Option<CRow> {
        (0..CROWS.len()).find(|&k| inside(btn_box(k), x, y)).map(|k| CROWS[k].0)
    }

    fn undo_at(&self, x: i32, y: i32) -> bool {
        bottom_boxes(&self.pd.fonts, &UNDO).into_iter().any(|(_, _, b)| inside(b, x, y))
    }

    /// The slider (ADD or AIM) and its nearest stop at (x, y): a click in the right cell of the row.
    fn slider_at(&self, x: i32, y: i32) -> Option<(CRow, usize)> {
        [CRow::Add, CRow::Aim].into_iter().find_map(|r| {
            let k = place_of(r);
            let (rx, ry) = switchbox::place(10 + k);
            if !(rx <= x && x < rx + ROW_W && ry - 3 <= y && y < ry + 11) {
                return None;
            }
            let (bx, ..) = slider_box(k);
            let n = 4;
            let i = (0..n).min_by_key(|&i| (tick_x(bx, i, n) - x).abs()).unwrap_or(0);
            Some((r, i))
        })
    }

    pub(super) fn cheat_hover(&mut self, x: i32, y: i32) -> bool {
        let (h, u, band) = (self.cheat_btn_at(x, y), self.undo_at(x, y), self.band_at(x, y));
        let Some(g) = self.games.as_mut() else { return false };
        let Some(c) = g.cheat.as_mut() else { return false };
        if (h, u, band) == (c.hover, c.undo_hover, g.band) {
            return false;
        }
        if h.is_some() || u {
            (c.note, c.err) = (None, None);
        }
        (c.hover, c.undo_hover, g.band) = (h, u, band);
        self.draw();
        true
    }

    /// - / + in the band: the previous / next game is picked (as on QUICK SAVES).
    fn cheat_step_game(&mut self, d: i32, steps: &mut Vec<Step>) -> Act {
        let Some(g) = self.games.as_ref() else { return Act::None };
        let n = g.list.len() as i32;
        let at = g.list.iter().position(|x| *x == self.game).unwrap_or(0) as i32;
        let to = (at + d).rem_euclid(n.max(1)) as usize;
        let act = self.pick(to, &mut vec![]);
        let note = (act == Act::Game).then(|| format!("Now the lever plays {}, and these tabs work on it.", self.game));
        self.cheat_reload(note, None);
        if act == Act::Game {
            steps.push(Step::Sfx(switchbox::FX_SWITCH, 0x2B11, 20, true));
        }
        self.cheat_show(steps);
        act
    }

    fn cheat_frame(&mut self, b: Option<CRow>, undo: bool, steps: &mut Vec<Step>) {
        if let Some(c) = self.games.as_mut().and_then(|g| g.cheat.as_mut()) {
            (c.down, c.undo_down) = (b, undo);
        }
        self.draw();
        steps.push(Step::Show(self.buf.clone(), DOWN_MS));
        if let Some(c) = self.games.as_mut().and_then(|g| g.cheat.as_mut()) {
            (c.down, c.undo_down) = (None, false);
        }
    }

    /// A button: the pressed frame, the cheat on QUICK.SAV, the sheet read again with the result in the help.
    fn cheat_button(&mut self, r: CRow, steps: &mut Vec<Step>) -> Act {
        let Some(c) = self.games.as_ref().and_then(|g| g.cheat.clone()) else { return Act::None };
        let Some(ch) = cheat_of(&c, r).filter(|_| !dim(&c, r)) else { return Act::None };
        self.cheat_frame(Some(r), false, steps);
        let Some(base) = self.cheat_base() else { return Act::None };
        let dir = self.game_dir();
        let ns = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let before = c.save.clone().unwrap_or_default();
        let (note, err) = match sc::cheat_game(&dir, &base.0, &base.1, ch, ns) {
            Ok(kept) => {
                let what = match ch {
                    Cheat::Funds(n) => format!("{} more money", grouped(n)),
                    Cheat::Heal => "every merc healed".into(),
                    Cheat::Medkits => "a medical kit for each merc with room".into(),
                    Cheat::Aim(n) => format!("marksmanship +{} (100 at most)", n),
                    Cheat::Armor => "the best helmet and body armour for each merc".into(),
                };
                let keep = match kept {
                    Some(_) => match quickkeep::list(&dir).into_iter().find(|k| k.reason == quickkeep::Reason::Cheat) {
                        Some(k) => format!(" The old QUICK SAVE is kept as {}.", k.name),
                        None => String::new(),
                    },
                    None => String::new(),
                };
                (Some(format!("{}: {}; was {}.{} UNDO: the save from before the first cheat.", self.game, what, before, keep)), None)
            }
            Err(e) => (None, Some(e)),
        };
        self.cheat_reload(note, err);
        self.cheat_show(steps)
    }

    fn cheat_undo(&mut self, steps: &mut Vec<Step>) -> Act {
        let Some(c) = self.games.as_ref().and_then(|g| g.cheat.clone()) else { return Act::None };
        if !c.undo || c.held {
            return Act::None;
        }
        self.cheat_frame(None, true, steps);
        let (note, err) = match sc::undo(&self.game_dir()) {
            Some(Ok(())) => (Some(format!("{}: the QUICK SAVE from before the cheats is back.", self.game)), None),
            Some(Err(e)) => (None, Some(e)),
            None => (None, None),
        };
        self.cheat_reload(note, err);
        self.cheat_show(steps)
    }

    fn cheat_slide(&mut self, r: CRow, i: usize, steps: &mut Vec<Step>) -> Act {
        let Some(c) = self.games.as_mut().and_then(|g| g.cheat.as_mut()) else { return Act::None };
        let at = if r == CRow::Add { &mut c.money } else { &mut c.aim };
        if *at == i {
            return Act::None;
        }
        *at = i;
        (c.note, c.err) = (None, None);
        self.cheat_show(steps)
    }

    pub(super) fn cheat_press(&mut self, x: i32, y: i32, right: bool, steps: &mut Vec<Step>) -> Act {
        if right {
            return Act::None;
        }
        if let Some(r) = self.cheat_btn_at(x, y) {
            return self.cheat_button(r, steps);
        }
        if self.undo_at(x, y) {
            return self.cheat_undo(steps);
        }
        if let Some((r, i)) = self.slider_at(x, y) {
            return self.cheat_slide(r, i, steps);
        }
        match self.band_at(x, y) {
            Some(Band::Games) => self.cheat_to_games(steps),
            Some(Band::Quick) => {
                if let Some(g) = self.games.as_mut() {
                    g.cheat = None;
                }
                self.open_quick(steps)
            }
            Some(Band::Minus) => self.cheat_step_game(-1, steps),
            Some(Band::Plus) => self.cheat_step_game(1, steps),
            Some(Band::Back) => {
                if let Some(g) = self.games.as_mut() {
                    g.cheat = None;
                }
                self.close_games(steps)
            }
            _ if Self::on_lever(x, y) => {
                if let Some(g) = self.games.as_mut() {
                    g.cheat = None;
                }
                self.pull(steps)
            }
            _ => Act::None,
        }
    }

    fn cheat_to_games(&mut self, steps: &mut Vec<Step>) -> Act {
        if let Some(g) = self.games.as_mut() {
            g.cheat = None;
        }
        self.cheat_show(steps)
    }

    /// Keys: Left / Right move the AIM slider, Shift-less PgUp / PgDn the ADD slider; - / + the game; Tab / G GAMES,
    /// Q QUICK SAVES; Esc / Enter back to SETUP; U = UNDO.
    pub(super) fn cheat_key(&mut self, name: &str, steps: &mut Vec<Step>) -> Act {
        let Some(c) = self.games.as_ref().and_then(|g| g.cheat.clone()) else { return Act::None };
        match name {
            "Left" => self.cheat_slide(CRow::Aim, c.aim.saturating_sub(1), steps),
            "Right" => self.cheat_slide(CRow::Aim, (c.aim + 1).min(3), steps),
            "PageDown" => self.cheat_slide(CRow::Add, c.money.saturating_sub(1), steps),
            "PageUp" => self.cheat_slide(CRow::Add, (c.money + 1).min(3), steps),
            "U" => self.cheat_undo(steps),
            "minus" | "Keypad -" | "-" => self.cheat_step_game(-1, steps),
            "plus" | "equal" | "Keypad +" | "+" => self.cheat_step_game(1, steps),
            "Tab" | "G" => self.cheat_to_games(steps),
            "Q" => {
                if let Some(g) = self.games.as_mut() {
                    g.cheat = None;
                }
                self.open_quick(steps)
            }
            "Escape" | "Return" | "Keypad Enter" => {
                if let Some(g) = self.games.as_mut() {
                    g.cheat = None;
                }
                self.close_games(steps)
            }
            _ => Act::None,
        }
    }

    /// The help of CHEATS: (head, text, red line).
    fn cheat_help(&self, g: &Games, c: &Cheats) -> (String, String, Option<String>) {
        let held = c.held.then(|| format!("{} is in play in another port.", self.game));
        if let Some(e) = &c.err {
            return ("Refused".into(), "The QUICK SAVE stays as it was.".into(), Some(e.clone()));
        }
        if let Some(r) = c.hover {
            let h = match r {
                _ if c.held => format!("{} is in play now: the cheats wait until that game ends.", self.game),
                _ if c.save.is_none() => format!("{} has no quick save now: Alt+S in the game makes one.", self.game),
                CRow::Add => format!("Adds {} to the money of the QUICK SAVE. The slider sets how much.", grouped(sc::FUNDS_STEPS[c.money])),
                CRow::Heal if dim(c, r) => "Every merc is well already.".into(),
                CRow::Heal => "Every living merc gets full health; the wounds go.".into(),
                CRow::Medkits if dim(c, r) => "No merc has room: the pocket for the kit is full.".into(),
                CRow::Medkits => "A medical kit in the pocket of each living merc (a pocket vest first). A full pocket is skipped.".into(),
                CRow::Aim if dim(c, r) => "Every merc has marksmanship 100.".into(),
                CRow::Aim => format!("Marksmanship +{} for each living merc, 100 at most. Left / Right set how much.", sc::AIM_STEPS[c.aim]),
                CRow::Armor if dim(c, r) => "Every merc wears the best helmet and body armour.".into(),
                CRow::Armor => "Each living merc gets the best helmet and body armour of the game, as new. The old ones go.".into(),
                CRow::Revive if c.cells[place_of(r)] == "None dead" => "No merc is dead.".into(),
                CRow::Revive => "A merc who died in this fight can not come back: the quick save keeps no body of him.".into(),
            };
            return (CROWS[place_of(r)].1.to_string(), h, None);
        }
        if c.undo_hover {
            let h = if c.undo { "The QUICK SAVE from before the first cheat comes back. Key U." } else { "No cheat yet: nothing to undo." };
            return ("Undo".into(), h.into(), None);
        }
        match g.band {
            Some(Band::Minus) | Some(Band::Plus) => {
                let w = if g.band == Some(Band::Minus) { "previous" } else { "next" };
                return ("Game".into(), format!("The {} game: the lever plays it, and these tabs work on it.", w), None);
            }
            Some(Band::Games) => return ("Games".into(), "The game list: the game the lever plays.".into(), None),
            Some(Band::Quick) => return ("Quick saves".into(), "The quick save and the kept sets of this game.".into(), None),
            Some(Band::Back) => return ("Back".into(), "Back to SETUP.".into(), None),
            _ => {}
        }
        if let Some(n) = &c.note {
            return ("Done".into(), n.clone(), held);
        }
        let h = match &c.save {
            _ if c.held => "The cheats wait until that game ends.".to_string(),
            None => "No quick save now: Alt+S in the game makes one.".to_string(),
            Some(s) => format!("Each button acts at once on the QUICK SAVE ({}). Before the first, the game keeps the old one. Sliders set how much.", s),
        };
        (self.game.clone(), h, held)
    }

    /// The CHEATS picture (mocks v3 C1..C5).
    pub(super) fn draw_cheats(&mut self) {
        let Some(g) = self.games.clone() else { return };
        let Some(c) = g.cheat.clone() else { return };
        let (room, _) = self.data.room();
        crate::office::put(&mut self.buf, room, 0, 0);
        let sw = self.data.swbox.clone();
        part(&mut self.buf, &sw, 0, 0, 282, 200, 0, 0);
        let (head, help, err) = self.cheat_help(&g, &c);
        let red = self.red;
        let k = kit(&self.pal);
        let mut buf = std::mem::take(&mut self.buf);
        let mut table0 = self.c.remap[0];
        let mut p = Painter { d: &self.pd, buf: &mut buf, table0: &mut table0, table29: panel::table29(&self.c) };
        self.draw_band(&mut p, Band::Cheats, g.band);
        for r in 0..GAME_ROWS {
            blank_slot(p.buf, r);
            blank_slot(p.buf, 10 + r);
            let Some(&(row, _)) = CROWS.get(r) else { continue };
            let st = if dim(&c, row) { BState::Dim } else if c.down == Some(row) { BState::Down } else { BState::Up };
            let fg = if c.hover == Some(row) && st == BState::Up { LIT } else { ON };
            button(&mut p, &k, btn_box(r), &label(&c, row), st, fg);
            let (x2, y2) = switchbox::place(10 + r);
            if matches!(row, CRow::Add | CRow::Aim) {
                let at = if row == CRow::Add { c.money } else { c.aim };
                let (bx, by, ..) = slider_box(r);
                // build3.py `slider`: the groove (a well), a tick per stop (lit up to the knob), the knob = a small button.
                let gy = by + 4;
                fill(p.buf, bx + 4, gy, CTL_W - 8, 3, k.lo);
                fill(p.buf, bx + 5, gy + 1, CTL_W - 10, 1, k.well_f);
                fill(p.buf, bx + 4, gy + 3, CTL_W - 8, 1, k.hi);
                for i in 0..4 {
                    fill(p.buf, tick_x(bx, i, 4), by + 9, 1, 1, if i <= at { ON } else { OFF });
                }
                button(&mut p, &k, (tick_x(bx, at, 4) - 3, by, 7, 9), "", BState::Up, ON);
            } else {
                p.text(c.cells[r].as_bytes(), x2 + 5, y2 + 2, false, OFF, 3, 1);
            }
        }
        well(p.buf, &sw);
        help_box(&mut p, Some(&head), &help, None, err.as_deref(), red, None);
        let (cx, cy, cw, ch) = lever_box(panel::text_width(&p.d.fonts, 1, LEVER_TEXT.as_bytes()));
        fill(p.buf, cx, cy, cw, ch, CELL_FILL);
        p.text(LEVER_TEXT.as_bytes(), cx + cw / 2, cy + 1, true, OFF, 3, 1);
        for (_, t, bx) in bottom_boxes(&self.pd.fonts, &UNDO) {
            let st = if !c.undo || c.held { BState::Dim } else if c.undo_down { BState::Down } else { BState::Up };
            plate_button(&mut p, &k, bx, t, st, if c.undo_hover { LIT } else { ON });
        }
        self.buf = buf;
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::open_setup;
    use super::*;

    fn mid((x, y, w, h): (i32, i32, i32, i32)) -> (i32, i32) {
        (x + w / 2, y + h / 2)
    }

    /// A real quick save (build/QUICK_t2.SAV) as MAIN's QUICK.SAV in a temp saves folder, the CHEATS sheet open.
    fn sheet(tag: &str) -> Option<(impl Drop, Setup, std::path::PathBuf, Vec<u8>)> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let q = std::fs::read(root.join("build/QUICK_t2.SAV")).ok()?;
        let (g, mut s) = open_setup()?;
        let saves = std::env::temp_dir().join(format!("ja1_cheattab_{}_{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&saves);
        std::fs::create_dir_all(&saves).unwrap();
        std::fs::write(saves.join("QUICK.SAV"), &q).unwrap();
        s.set_saves(saves.clone(), "");
        s.open_cheats(&mut vec![]);
        Some((g, s, saves, q))
    }

    fn state(s: &Setup) -> Cheats {
        s.games.as_ref().and_then(|g| g.cheat.clone()).expect("cheats sheet")
    }

    fn click(s: &mut Setup, (x, y): (i32, i32)) -> usize {
        let mut steps = vec![];
        s.press(x, y, false, &mut steps);
        steps.len()
    }

    fn balance(q: &[u8]) -> i32 {
        crate::quicksave::summary(q, true).unwrap().funds
    }

    /// Items 2, 3, 4: the band tab opens the sheet on the picked game; ADD at the slider stop changes the money of
    /// QUICK.SAV by that much (the button label says it), a pressed frame shows first; AIM +20 after a slider click;
    /// MEDKITS goes dim after it; UNDO gives back the old bytes; - / + and the GAMES tab leave the sheet.
    #[test]
    fn buttons_sliders_undo() {
        let Some((_g, mut s, saves, q)) = sheet("main") else { return };
        let c = state(&s);
        assert_eq!((c.money, c.aim, c.undo, c.held), (1, 1, false, false));
        assert!(c.save.is_some() && !dim(&c, CRow::Add) && dim(&c, CRow::Revive) && !dim(&c, CRow::Armor));
        assert_eq!(label(&c, CRow::Add), "ADD 10,000");
        // the ADD slider: a click near the last tick picks 50,000; the button label follows
        let (bx, by, ..) = slider_box(place_of(CRow::Add));
        assert_eq!(click(&mut s, (tick_x(bx, 3, 4) + 1, by + 4)), 1);
        assert_eq!(label(&state(&s), CRow::Add), "ADD 50,000");
        assert_eq!(std::fs::read(saves.join("QUICK.SAV")).unwrap(), q, "a slider click wrote the file");
        // ADD: pressed frame + the picture after it; money + 50,000, one CHEAT set, count 1
        assert_eq!(click(&mut s, mid(btn_box(place_of(CRow::Add)))), 2, "no pressed frame");
        let q1 = std::fs::read(saves.join("QUICK.SAV")).unwrap();
        assert_eq!(balance(&q1), balance(&q) + 50000);
        let c = state(&s);
        assert!(c.undo && c.err.is_none(), "{:?}", c.err);
        assert!(c.note.as_deref().unwrap().contains("kept as CHEAT "), "{:?}", c.note);
        assert_eq!(crate::setupcheat::cheats_used(&saves), 1);
        // AIM: the key Right moves its slider to +20; the button raises marksmanship
        s.key("Right", &mut vec![]);
        assert_eq!(label(&state(&s), CRow::Aim), "AIM +20");
        click(&mut s, mid(btn_box(place_of(CRow::Aim))));
        // MEDKITS: the cell says how many mercs get one; after the press the button is dim (no room)
        let c = state(&s);
        assert!(c.cells[place_of(CRow::Medkits)].ends_with("mercs") && !dim(&c, CRow::Medkits), "{:?}", c.cells);
        click(&mut s, mid(btn_box(place_of(CRow::Medkits))));
        let c = state(&s);
        assert!(dim(&c, CRow::Medkits) && c.cells[place_of(CRow::Medkits)] == "No room");
        let before_dim = std::fs::read(saves.join("QUICK.SAV")).unwrap();
        assert_eq!(click(&mut s, mid(btn_box(place_of(CRow::Medkits)))), 0, "a dim button acted");
        assert_eq!(std::fs::read(saves.join("QUICK.SAV")).unwrap(), before_dim);
        assert_eq!(crate::setupcheat::cheats_used(&saves), 3);
        // UNDO (the plate under the help box): the bytes from before the first cheat
        let (_, _, ub) = bottom_boxes(&s.pd.fonts, &UNDO)[0];
        click(&mut s, mid(ub));
        assert_eq!(std::fs::read(saves.join("QUICK.SAV")).unwrap(), q, "UNDO did not give the old bytes");
        // the GAMES tab leaves the sheet
        let gb = s.band_boxes(true)[0].2;
        click(&mut s, mid(gb));
        assert!(s.games.as_ref().unwrap().cheat.is_none());
        // and the CHEATS tab of GAMES opens it again (the sliders start on stop 2 again)
        let cb = s.band_boxes(false)[2].2;
        click(&mut s, mid(cb));
        assert_eq!(state(&s).money, 1);
        let _ = std::fs::remove_dir_all(&saves);
    }

    /// Item 6: GAME.LCK held by another port, or no QUICK.SAV: every button dim, a click changes no file, the help
    /// says why (hover on a button).
    #[test]
    fn dim_when_held_or_no_save() {
        let Some((_g, mut s, saves, q)) = sheet("held") else { return };
        let lock = crate::games::lock(&saves).unwrap();
        let held = std::thread::spawn({
            let saves = saves.clone();
            move || crate::games::held(&saves)
        }).join().unwrap();
        if held {
            s.open_cheats(&mut vec![]);
            let c = state(&s);
            assert!(c.held && CROWS.iter().all(|&(r, _)| dim(&c, r)));
            for (r, _) in CROWS {
                assert_eq!(click(&mut s, mid(btn_box(place_of(r)))), 0);
            }
            assert_eq!(std::fs::read(saves.join("QUICK.SAV")).unwrap(), q);
            let (hx, hy) = mid(btn_box(0));
            s.hover_at(hx, hy);
            let g = s.games.clone().unwrap();
            let (_, h, _) = s.cheat_help(&g, &state(&s));
            assert!(h.contains("is in play"), "{h}");
        }
        drop(lock);
        std::fs::remove_file(saves.join("QUICK.SAV")).unwrap();
        s.open_cheats(&mut vec![]);
        let c = state(&s);
        assert!(c.save.is_none() && CROWS.iter().all(|&(r, _)| dim(&c, r)));
        assert_eq!(click(&mut s, mid(btn_box(0))), 0);
        assert!(!saves.join("QUICK.SAV").exists() && !saves.join(quickkeep::KEPT).exists());
        let g = s.games.clone().unwrap();
        assert!(s.cheat_help(&g, &c).1.contains("No quick save"));
        let _ = std::fs::remove_dir_all(&saves);
    }

    /// Insert #15336: in each row button in the Up state the text ink has as many clear face rows above it as below
    /// it (between the bevel lines).
    #[test]
    fn row_button_text_centred() {
        let Some((_g, mut s, saves, _q)) = sheet("centre") else { return };
        s.draw_cheats();
        let c = state(&s);
        let k = kit(&s.pal);
        let mut seen = 0;
        for (r, &(row, _)) in CROWS.iter().enumerate() {
            if dim(&c, row) {
                continue;
            }
            let (x, y, w, h) = btn_box(r);
            let ink: Vec<bool> = (y + 2..y + h - 2)
                .map(|yy| (x + 2..x + w - 2).any(|xx| s.buf[(yy * 320 + xx) as usize] != k.face))
                .collect();
            let first = ink.iter().position(|&i| i).expect("no text ink");
            let last = ink.iter().rposition(|&i| i).unwrap();
            assert_eq!(first, ink.len() - 1 - last, "row {r}: {first} clear rows above, {} below", ink.len() - 1 - last);
            seen += 1;
        }
        assert!(seen > 0, "no Up row button");
        let _ = std::fs::remove_dir_all(&saves);
    }

    /// Insert #15353 (a): the light row divider under each row button shows as in a slot with no button.
    #[test]
    fn row_button_keeps_divider() {
        let Some((_g, mut s, saves, _q)) = sheet("divider") else { return };
        s.draw_cheats();
        let sw = s.data.swbox.clone();
        for r in 0..CROWS.len() {
            // The same slot with no button: the switch box picture with the slot blanked.
            let mut bare = s.buf.clone();
            part(&mut bare, &sw, 0, 0, 282, 200, 0, 0);
            blank_slot(&mut bare, r);
            let (x, y) = switchbox::place(r);
            for dx in 1..=104 {
                let got = s.buf[((y + 11) * 320 + x + dx) as usize];
                let want = bare[((y + 11) * 320 + x + dx) as usize];
                assert_eq!(got, want, "row {r} x+{dx}: the button covers the divider");
            }
            let (bx, _, bw, _) = btn_box(r);
            assert_eq!((bx, bw), (x + 1, 104), "row {r}: the button does not cover the plate");
        }
        let _ = std::fs::remove_dir_all(&saves);
    }

    /// Insert #15353 (b): button text ink rows = the right cell text ink rows on a row with no slider.
    #[test]
    fn row_button_text_level_with_cell() {
        let Some((_g, mut s, saves, _q)) = sheet("level") else { return };
        s.draw_cheats();
        let c = state(&s);
        let mut seen = 0;
        for (r, &(row, _)) in CROWS.iter().enumerate() {
            if matches!(row, CRow::Add | CRow::Aim) || dim(&c, row) || c.cells[r].trim().is_empty() {
                continue;
            }
            let (x, y, w, h) = btn_box(r);
            let b: Vec<i32> = (y + 2..y + h - 2).filter(|&yy| (x + 2..x + w - 2).any(|xx| s.buf[(yy * 320 + xx) as usize] == ON)).collect();
            let (x2, y2) = switchbox::place(10 + r);
            let t: Vec<i32> = (y2 - 1..y2 + 11).filter(|&yy| (x2 + 1..x2 + 104).any(|xx| s.buf[(yy * 320 + xx) as usize] == OFF)).collect();
            assert!(!b.is_empty() && !t.is_empty(), "row {r}: no ink");
            assert_eq!((b[0], b[b.len() - 1]), (t[0], t[t.len() - 1]), "row {r}: button text rows vs cell text rows");
            seen += 1;
        }
        assert!(seen > 0, "no row to compare");
        let _ = std::fs::remove_dir_all(&saves);
    }

    /// Insert #15353 (c): the tick is 1 row, then 1 clear row, then the row divider (no tick pixel on it).
    #[test]
    fn slider_ticks_off_divider() {
        let Some((_g, mut s, saves, _q)) = sheet("ticks") else { return };
        s.draw_cheats();
        let sw = s.data.swbox.clone();
        for row in [CRow::Add, CRow::Aim] {
            let r = place_of(row);
            let mut bare = s.buf.clone();
            part(&mut bare, &sw, 0, 0, 282, 200, 0, 0);
            blank_slot(&mut bare, 10 + r);
            let (x, y) = switchbox::place(10 + r);
            let (bx, by, ..) = slider_box(r);
            assert_eq!(by, y);
            for i in 0..4 {
                let tx = tick_x(bx, i, 4);
                assert_eq!(s.buf[((y + 11) * 320 + tx) as usize], bare[((y + 11) * 320 + tx) as usize], "tick {i} on the divider");
                assert!(matches!(s.buf[((by + 9) * 320 + tx) as usize], ON | OFF), "tick {i} missing");
                assert_eq!(s.buf[((by + 10) * 320 + tx) as usize], bare[((by + 10) * 320 + tx) as usize], "tick {i}: no clear row under it");
            }
        }
        let _ = std::fs::remove_dir_all(&saves);
    }
}
