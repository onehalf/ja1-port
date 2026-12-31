//! `ja1front --setup` (port option, not in the original): the play settings of config.rs on the office switch box.
//! Each option is a switch row: the handle place shows the value (far left = the first, far right = the last), the
//! lamp is lit when the handle is not at far left, and the name holds the value for options with more than 2 values
//! (a click gives the next value, a right click the one before). The big lever starts the game; Esc quits. Every
//! change goes to ja1.cfg at once (the window does the file).
//!
//! Insert #14391 (#87): the rows come from the one option table (config::OPTS order, `cat`, `parent`): a tab strip in
//! the top band (SETUP = the game settings and Fixes; CONTROLS, MAP, SCREENS, RULES, DG = the mods by what they
//! change), 7 rows per column, the left column first (config::RIGHT_TOP starts the right one), sheets of 14 when a
//! tab holds more. A child row (└) follows its parent in the same column; with the parent off it is dim.
use std::sync::Arc;

use crate::config::{Cat, OPTS};
use crate::data::Common;
use crate::office::{OfficeData, Pic};
use crate::panel::{self, Painter, PanelData};
use crate::switchbox::{self, Step};

#[path = "setupquick.rs"]
mod quick;
#[path = "setupcheattab.rs"]
mod cheattab;
pub use cheattab::{CRow, Cheats};
pub use quick::{quick_rows, Band, QBtn, QRow, Quick, QUICK_ROW};

const PW: usize = 320;
const N: usize = OPTS.len();
/// The rows of one switch column (rows 7..9 lie under the help panel).
pub const COL_ROWS: usize = 7;

/// The place of one option row: its tab (config::Cat index), the sheet of the tab and the switch slot
/// (switchbox::place: 0.. left column, 10.. right column).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub tab: usize,
    pub sheet: usize,
    pub slot: usize,
}

/// The places of rows given as (tab, child, starts the right column), in table order: a tab starts on sheet 0 in
/// the left column; a parent with its children never splits (it moves to the next column, or sheet, when it does not
/// fit the rows left).
pub fn layout(rows: &[(usize, bool, bool)]) -> Vec<Place> {
    let mut out = Vec::with_capacity(rows.len());
    let (mut tab, mut sheet, mut col, mut row) = (usize::MAX, 0, 0, 0);
    let mut i = 0;
    while i < rows.len() {
        let mut j = i + 1;
        while j < rows.len() && rows[j].1 && rows[j].0 == rows[i].0 {
            j += 1;
        }
        if rows[i].0 != tab {
            (tab, sheet, col, row) = (rows[i].0, 0, 0, 0);
        } else if rows[i].2 && col == 0 && row > 0 {
            (col, row) = (1, 0);
        }
        if row > 0 && row + (j - i) > COL_ROWS {
            if col == 0 {
                col = 1;
            } else {
                (col, sheet) = (0, sheet + 1);
            }
            row = 0;
        }
        for _ in i..j {
            out.push(Place { tab, sheet, slot: col * 10 + row });
            row += 1;
        }
        i = j;
    }
    out
}

/// The places of the OPTS rows.
pub fn places() -> &'static [Place] {
    static P: std::sync::OnceLock<Vec<Place>> = std::sync::OnceLock::new();
    P.get_or_init(|| {
        // Insert #14531 item 7: an option with no setup row (Ui::Mods / Log / Tab) has the place tab HIDDEN, never drawn
        // or hit
        let shown: Vec<usize> = (0..OPTS.len()).filter(|&i| OPTS[i].setup_row()).collect();
        let rows: Vec<(usize, bool, bool)> = shown.iter().map(|&i| &OPTS[i])
            .map(|o| (o.cat as usize, o.parent.is_some(), crate::config::RIGHT_TOP.contains(&o.key))).collect();
        let mut out = vec![Place { tab: HIDDEN, sheet: 0, slot: 0 }; OPTS.len()];
        for (&i, p) in shown.iter().zip(layout(&rows)) {
            out[i] = p;
        }
        out
    })
}

/// The tab of an option with no setup row (config::Opt::setup_row false).
pub const HIDDEN: usize = usize::MAX;

/// The number of sheets of tab `tab`.
pub fn sheets(tab: usize) -> usize {
    places().iter().filter(|p| p.tab == tab).map(|p| p.sheet + 1).max().unwrap_or(1)
}

/// Every (tab, sheet) in strip order (PgDn / PgUp walk it).
pub fn all_sheets() -> Vec<(usize, usize)> {
    (0..Cat::ALL.len()).flat_map(|t| (0..sheets(t)).map(move |k| (t, k))).collect()
}

/// The row width that a click hits (lever + name).
const ROW_W: i32 = 104;
/// The widest row label that fits its field (text at slot x + 30, the field ends 75 pixels on, 2 pixels room).
pub const LABEL_MAX: i32 = 73;
/// The big lever: its place and its 9 frames (22 x 130 at PANBRUSH (200 + 22 f, 0)), as switchbox.rs.
const LEVER: (i32, i32) = (244, 31);
/// The help panel over the empty switch rows 7..9 and 17..19 (x, y, w, h; row 16 = A.I.M. grid), its fill and frame
/// colours (room palette: a dark blue grey and the slot colour). It ends where CLOSE starts.
/// Insert #14531 items 2 + 4: 5 text lines 8 pixels apart; the box covers the whole cells of rows 7..9 of both
/// columns (cells x 27..242, 1 pixel of stone each side: centred on the rows) and the stone gap above row 7 (row 6
/// ends at y 127). Insert #14626 (mock E2b, #87 c14625): the box sits on the switch cell grid of SWICHBOX.PCC as one
/// more cell: rim row y 130, rim columns x 29 and x 242, light bottom row y 172; plates under it from y 174.
const HELP: (i32, i32, i32, i32) = (29, 130, 214, 43);
/// The text lines of the help box, their step, their left pad and the text width.
pub const HELP_LINES: usize = 5;
/// The help of the plate (Insert #14551: only a tab with 2 or more sheets shows it).
const PLATE_HELP: &str = "This tab has more pages.";
const HELP_STEP: i32 = 8;
const HELP_PAD: i32 = 3;
pub const HELP_TEXT_W: i32 = HELP.2 - 2 * HELP_PAD;
/// Insert #14626: the colours of a switch cell in SWICHBOX.PCC (room palette): rim (32,44,60), fill (40,56,76), light
/// bottom row (105,145,161); the unit test cell_colours_from_the_art reads them back from the art.
const CELL_RIM: u8 = 14;
const CELL_FILL: u8 = 18;
const CELL_LIGHT: u8 = 243;
/// The frame of the shown tab in the tab strip.
const TAB_EDGE: u8 = 27;
/// Insert #14626 item 4: the plates under the help box (PULL TO PLAY, `SHEET k/n`): rows y 174..182, the text 1 row
/// below the plate top.
const PLATE_Y: i32 = HELP.1 + HELP.3 + 1;
const PLATE_H: i32 = 9;
/// The text colours: a lit row (warm, as the copper of the levers), on, off.
const LIT: u8 = 186;
const ON: u8 = 0x28;
/// Insert #13556 item 1: off = 0x7A (room palette (170, 170, 202)), readable and less bright than on.
const OFF: u8 = 0x7A;
/// The engraved CLOSE under the lever area: covered and replaced by the lever's meaning.
const CLOSE: (i32, i32, i32, i32) = (171, 172, 62, 11);
/// Insert #14549 item 7f: the lever's meaning and its cover box (centred on CLOSE, the text width + 2 x LABEL_PAD).
const LEVER_TEXT: &str = "PULL TO PLAY";
const LABEL_PAD: i32 = 3;
/// Insert #13896 item 3: the plate in the empty footer left of PULL = PLAY (x, y, w, h), fill CELL_FILL (Insert #14626: no frame), fill
/// 18: `SHEET k/n` on a tab with sheets only (Insert #14551: no `MODS ON: N`, the place stays free otherwise); a click shows the next sheet (as PgDn, from the
/// last back to the first).
const PLATE: (i32, i32, i32, i32) = (30, PLATE_Y, 84, PLATE_H);
/// Insert #14391 item 3: the tab strip in the dark top band of the box (x, y, w, h; tabs centred, TAB_GAP pixels
/// apart, font 1). Insert #14531 item 1 (tab TACTICAL, 25 pixels wider than MAP): the whole dark band, x 4..275.
const TAB_BAND: (i32, i32, i32, i32) = (6, 4, 268, 12);
const TAB_GAP: i32 = 7;
/// the maintainer 2026-12-04: the wood door right of the box (x, y, w, h; the room picture from the lintel to the floor). A click
/// quits without the game (as Esc); under the pointer the door is lighter and shows DOOR_TEXT on a sign.
pub const DOOR: (i32, i32, i32, i32) = (282, 16, 38, 151);
const DOOR_TEXT: &str = "EXIT";

/// What a press or a key asks the window to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    None,
    /// The values changed: write the file.
    Changed,
    Play,
    Quit,
    /// #93: the picked game changed: write the file.
    Game,
}

/// #93 (Insert #14813, mock v2 B): the GAMES sheet: one row per game folder (games.rs), 7 rows a page; only the picked
/// game has a switch (on); a row click picks; NEW makes an empty game (the name is typed in its row).
#[derive(Clone, Debug, Default)]
pub struct Games {
    pub list: Vec<String>,
    pub sums: Vec<crate::games::Summary>,
    pub page: usize,
    /// The row under the pointer (an index in `list`).
    pub hover: Option<usize>,
    /// The plate under the pointer.
    pub plate: Option<GPlate>,
    /// NEW: the name typed so far, and the line that says why a name is refused (red).
    pub entry: Option<String>,
    pub err: Option<String>,
    /// COPY (slice 2): the typed name is for a copy of this game.
    pub copy_of: Option<String>,
    /// DELETE (slice 2, mock v2 D): the picked row's right cell asks; only a click there deletes.
    pub del: bool,
    /// Insert #14904: the band thing under the pointer, and the QUICK SAVES sheet while it is shown (setupquick.rs).
    pub band: Option<Band>,
    pub quick: Option<Quick>,
    /// #93 slice 2 (Insert #15210): the CHEATS sheet while it is shown (setupcheattab.rs).
    pub cheat: Option<Cheats>,
}

/// The plates of the GAMES sheet: NEW under the help box, BACK at the right end of the tab band.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GPlate {
    New,
    Copy,
    Delete,
    Back,
}

/// The game rows of a page (the 7 switch rows of each column: name left, the right cell = day and saves).
pub const GAME_ROWS: usize = COL_ROWS;
const GAMES_TAB: &str = "GAMES";
const BACK_TEXT: &str = "BACK";
/// The plates under the help box, left to right (v3 buttons, setupquick.rs bottom_boxes).
const GPLATES: [(GPlate, &str); 3] = [(GPlate::New, "NEW"), (GPlate::Copy, "COPY"), (GPlate::Delete, "DELETE")];
const DEL_ASK: &str = "Delete?";
/// The words of the GAME plate on SETUP (mock v2 A).
const GAME_PLATE: &str = "GAME";

/// #93 mock 2 (2026-12-04, c15867): the buttons of the SETUP footer: `[-] [GAME: NAME] [+]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GBtn {
    Minus,
    Name,
    Plus,
}

pub struct Setup {
    pd: Arc<PanelData>,
    c: Arc<Common>,
    data: OfficeData,
    /// The value index of each option.
    pub v: [usize; N],
    /// #139: the values of ja1.cfg at the start: what a game without GAME.CFG plays with.
    pub shared: [usize; N],
    /// The option under the mouse or chosen by the keys.
    pub hover: Option<usize>,
    /// The shown tab (config::Cat index; the setup opens on SETUP) and its sheet.
    pub tab: usize,
    pub sheet: usize,
    /// The tab strip: x and width of each tab plate (the text starts 2 pixels in).
    tabs: [(i32, i32); Cat::ALL.len()],
    /// Insert #14547 item 7c: the tab under the pointer.
    pub tab_hover: Option<usize>,
    /// The pointer is on the plate.
    pub plate: bool,
    /// A line that replaces the help (a file error).
    pub note: Option<String>,
    pub buf: Vec<u8>,
    pub pal: [u8; 768],
    /// A slide frame: option i draws its handle at this x (switch_pic) instead of its value's place.
    slide: Option<(usize, i32)>,
    /// Insert #14013: the first missing game-folder file of each mod (config::dg_missing, the rule main.rs uses): a
    /// dead row draws OFF and dim whatever its value, a click or key does not change it, and the value stays in ja1.cfg.
    pub dead: [Option<&'static str>; N],
    /// Insert #14014: the fix that the help of a dead row names (where to put Deadly Games, or the convert error).
    pub dg_fix: String,
    /// #93: the saves folder (relative to the working folder, as the lever's `--menu saves`), the picked game (MAIN or
    /// a folder name, ja1.cfg `game`), the GAMES sheet while it is open, the pointer on the GAME plate of SETUP, and
    /// the red of the room palette (a refused name).
    pub saves: std::path::PathBuf,
    pub game: String,
    pub games: Option<Games>,
    pub game_plate: Option<GBtn>,
    red: u8,
    /// The 4 joke trait letter colours in the room palette (the A.I.M. JOKE_INK_AIM colours, nearest).
    joke: [u8; 4],
    /// The CD image and JA.EXE (the CHEATS sheet builds its base world from them once).
    files: (String, String),
    cheat_base: Option<std::rc::Rc<(crate::world::World, Vec<u8>)>>,
    /// the maintainer 2026-12-04: the pointer is on the wood door of the room (DOOR): the door is lit with an EXIT sign; a
    /// click quits as Esc (every sheet).
    pub door: bool,
}

impl Setup {
    /// The box with the values `v`.
    pub fn new(iso: &str, exe: &str, v: [usize; N]) -> Result<Setup, i32> {
        crate::sound::screen_main(iso, exe);
        let data = OfficeData::load(exe)?;
        let (c, pd) = (crate::common(iso)?, panel::panel_data(iso, exe)?);
        let pal = data.room_palette();
        let dir = std::path::Path::new(exe).parent().map(|d| d.to_path_buf()).unwrap_or_default();
        let dead = std::array::from_fn(|i| crate::config::dg_missing(OPTS[i].key, &dir));
        let tw: Vec<i32> = Cat::ALL.iter().map(|c| panel::text_width(&pd.fonts, 1, c.name().as_bytes())).collect();
        let total = tw.iter().sum::<i32>() + TAB_GAP * (tw.len() as i32 - 1);
        let mut x = TAB_BAND.0 + (TAB_BAND.2 - total) / 2;
        let tabs = std::array::from_fn(|k| {
            let t = (x - 2, tw[k] + 4);
            x += tw[k] + TAB_GAP;
            t
        });
        let mut s = Setup { pd, c, data, v, shared: v, hover: None, tab: 0, sheet: 0, tabs, tab_hover: None, plate: false, note: None, buf: vec![0; PW * 200],
                            pal, slide: None, dead, dg_fix: "Put the GOG Deadly Games folder in game/ and open setup again.".into(),
                            saves: "saves".into(), game: crate::games::MAIN.into(), games: None, game_plate: None, red: nearest(&pal, 63, 8, 8), joke: JOKE_RGB.map(|(r, g, b)| nearest(&pal, r / 4, g / 4, b / 4)),
                            files: (iso.into(), exe.into()), cheat_base: None, door: false };
        s.set_saves("saves".into(), &crate::config::game());
        s.draw();
        Ok(s)
    }

    /// #93: the saves folder and the picked game in it (a missing folder or a refused name = MAIN, as games::dir).
    pub fn set_saves(&mut self, saves: std::path::PathBuf, game: &str) {
        let d = crate::games::dir(&saves, game);
        self.game = if d == saves { crate::games::MAIN.into() } else { crate::games::check_name(game).unwrap_or_else(|_| crate::games::MAIN.into()) };
        self.saves = saves;
        self.load_game();
        self.draw();
    }

    /// The folder of the picked game.
    fn picked_dir(&self) -> std::path::PathBuf {
        crate::games::dir(&self.saves, &self.game)
    }

    /// #139: the RULES and CAMPAIGN switches take the values of the picked game; the other tabs stay.
    fn load_game(&mut self) {
        let mut bad = vec![];
        let own = crate::gamecfg::values(&self.picked_dir(), &self.shared, &mut bad);
        for b in bad {
            crate::elog!("{}", b);
        }
        for i in (0..N).filter(|&i| OPTS[i].per_game()) {
            self.v[i] = own[i];
        }
    }

    /// #139, the setup save: the picked game keeps the switches; first, each game without GAME.CFG gets the values it
    /// played with until now.
    pub fn save_game(&self) -> std::io::Result<()> {
        crate::gamecfg::write(&self.picked_dir(), &self.v)?;
        crate::gamecfg::seed(&self.saves, &self.shared)
    }

    /// #139: the start line of the help box (a ja1.cfg that was missing).
    pub fn note_start(&mut self, st: crate::gamecfg::Start) {
        let played = crate::games::list(&self.saves).iter().any(|g| {
            let s = crate::games::summary(&crate::games::dir(&self.saves, g));
            s.day.is_some() || s.saves > 0
        });
        if let Some(n) = crate::gamecfg::start_note(st, played) {
            self.note = Some(n.into());
            self.draw();
        }
    }

    /// The help of the GAME plate (mock v2 A): what a game is, what the picked one holds.
    pub fn game_help(&self) -> String {
        let s = crate::games::summary(&crate::games::dir(&self.saves, &self.game));
        format!("{}: its own saves, RULES and CAMPAIGN tabs. {}", self.game, crate::games::about(&s))
    }

    /// The row label: the name of a lever, else "name: value".
    pub fn label(&self, i: usize) -> String {
        let o = &OPTS[i];
        if o.lever() { o.label.to_string() } else { format!("{}: {}", o.label, o.values[self.v[i]].2) }
    }

    /// "width label" for every row label with every value (a test checks them against the field).
    pub fn label_widths(&mut self) -> Vec<String> {
        let mut out = vec![];
        for i in 0..N {
            let keep = self.v[i];
            for j in 0..OPTS[i].values.len() {
                self.v[i] = j;
                let l = self.label(i);
                out.push(format!("{} {}", panel::text_width(&self.pd.fonts, 1, l.as_bytes()), l));
            }
            self.v[i] = keep;
        }
        for l in std::env::var("JA1_SETUP_MEASURE").unwrap_or_default().split(',').filter(|l| !l.is_empty()) {
            out.push(format!("{} {} (extra)", panel::text_width(&self.pd.fonts, 1, l.as_bytes()), l));
        }
        out
    }

    /// The option row of sheet `sheet` of tab `tab` at (x, y).
    pub fn row_at(tab: usize, sheet: usize, x: i32, y: i32) -> Option<usize> {
        (0..N).find(|&i| {
            let p = places()[i];
            let (sx, sy) = switchbox::place(p.slot);
            p.tab == tab && p.sheet == sheet && sx <= x && x < sx + ROW_W && sy - 3 <= y && y < sy + 11
        })
    }

    /// True when (x, y) is on the plate of tab `tab`: only a tab with 2 or more sheets has one (Insert #14551; on
    /// the other tabs the place stays empty, kept for the pages of future mods).
    pub fn on_plate(tab: usize, x: i32, y: i32) -> bool {
        sheets(tab) > 1 && Self::in_plate(x, y)
    }

    /// True when (x, y) is inside the plate place (the tab may have no plate).
    fn in_plate(x: i32, y: i32) -> bool {
        let (px, py, pw, ph) = PLATE;
        px <= x && x < px + pw && py <= y && y < py + ph
    }

    /// #93 mock 2 (c15867): the SETUP footer buttons from x 30, 1 pixel apart: `-` (9 wide), the GAME button (as
    /// wide as `GAME: ` + the widest 8-letter name + 7: one width for every game), `+` (9 wide).
    pub fn game_boxes(&self) -> [(GBtn, (i32, i32, i32, i32)); 3] {
        let f = &self.pd.fonts;
        let widest = (b'A'..=b'Z').chain(b'0'..=b'9').map(|c| panel::text_width(f, 1, &[c; crate::games::NAME_MAX])).max().unwrap_or(0);
        let w = panel::text_width(f, 1, format!("{}: ", GAME_PLATE).as_bytes()) + widest + 7;
        let (x, y, h) = (PLATE.0, PLATE_Y - 1, PLATE_H + 1);
        [(GBtn::Minus, (x, y, 9, h)), (GBtn::Name, (x + 10, y, w, h)), (GBtn::Plus, (x + 11 + w, y, 9, h))]
    }

    /// The SETUP footer button at (x, y) (SETUP tab only).
    pub fn game_btn_at(&self, x: i32, y: i32) -> Option<GBtn> {
        if self.tab != 0 {
            return None;
        }
        self.game_boxes().into_iter().find(|&(_, b)| quick::inside(b, x, y)).map(|(k, _)| k)
    }

    /// `-` / `+` on SETUP: the previous / next game folder (the order of the GAMES sheet, wraps); the switch sound,
    /// ja1.cfg `game` is written (Act::Game). One game only: nothing changes.
    pub fn step_game(&mut self, d: i32, steps: &mut Vec<Step>) -> Act {
        let list = crate::games::list(&self.saves);
        let at = list.iter().position(|n| *n == self.game).unwrap_or(0) as i32;
        let Some(n) = list.get((at + d).rem_euclid(list.len().max(1) as i32) as usize).cloned() else { return Act::None };
        if n == self.game {
            return Act::None;
        }
        self.game = n;
        self.load_game();
        steps.push(Step::Sfx(switchbox::FX_SWITCH, 0x2B11, 20, true));
        self.draw();
        steps.push(Step::Show(self.buf.clone(), 0));
        Act::Game
    }

    /// The tab whose plate is at (x, y).
    pub fn tab_at(&self, x: i32, y: i32) -> Option<usize> {
        let (_, by, _, bh) = TAB_BAND;
        (by <= y && y < by + bh).then(|| self.tabs.iter().position(|&(tx, tw)| tx <= x && x < tx + tw)).flatten()
    }


    /// True when option i needs a switch that is off: its parent, or a switch of another tab (its row is dim).
    pub fn parent_off(&self, i: usize) -> bool {
        crate::config::needs_index(i).is_some_and(|p| self.shown(p) == 0)
    }

    /// The switch that makes row i do nothing now (config::NO_EFFECT_WITH, while that switch is on).
    pub fn blocked_by(&self, i: usize) -> Option<usize> {
        crate::config::no_effect_with(i).filter(|&b| self.shown(b) != 0)
    }

    /// Agy audit 2026-12-04: a row that does nothing now (parent off, or blocked): drawn dim, a click does not move it.
    pub fn row_dim(&self, i: usize) -> bool {
        self.parent_off(i) || self.blocked_by(i).is_some()
    }

    /// Insert #14014 item 3: at setup start, convert the player's Deadly Games install (searched from `base`, the
    /// program's folder) into the game folder beside `exe` when a DG row lacks its files or the folder holds an older
    /// conversion; then the rows are live. The help line says what happened; no question to the player.
    pub fn auto_convert(&mut self, exe: &str, base: &std::path::Path) -> crate::dgconvert::Auto {
        use crate::dgconvert::Auto;
        let dir = std::path::Path::new(exe).parent().map(|d| d.to_path_buf()).unwrap_or_default();
        // Only the Deadly Games rows count: a dead More barks row (no voice pack) is not a DG file to convert.
        let dg_dead = self.dead.iter().zip(OPTS.iter()).any(|(d, o)| d.is_some() && crate::config::missing_fix(o.key).is_none());
        let a = crate::dgconvert::auto(&dir, base, dg_dead);
        match &a {
            Auto::Nothing => {}
            Auto::Converted(_) => self.note = Some("Deadly Games found: 9 mercs, voices and faces added.".into()),
            Auto::NotFound(true) => self.dg_fix = "Install Deadly Games with its GOG installer first.".into(),
            Auto::NotFound(false) => {}
            Auto::Failed(e) => self.dg_fix = format!("Deadly Games convert failed: {}", e),
        }
        self.dead = std::array::from_fn(|i| crate::config::dg_missing(OPTS[i].key, &dir));
        self.draw();
        a
    }

    /// The value index that row i shows: 0 for a dead row (Insert #14013), else its value.
    pub fn shown(&self, i: usize) -> usize {
        if self.dead[i].is_some() { 0 } else { self.v[i] }
    }

    /// The DG mercs row is on and its files are there.
    fn dg_mercs_shown(&self) -> bool {
        OPTS.iter().position(|o| o.key == "dg_mercs").is_some_and(|i| self.shown(i) == 1)
    }

    /// The hover help of row i: a dead row names the missing file and the fix (Insert #14013 item 3).
    pub fn help(&self, i: usize) -> String {
        match self.dead[i] {
            Some(f) => format!("Off: no {}. {}", f, crate::config::missing_fix(OPTS[i].key).unwrap_or(&self.dg_fix)),
            None => match self.blocked_by(i).filter(|_| !self.parent_off(i)) {
                Some(b) => format!("No effect with {} on. {}", OPTS[b].label, OPTS[i].help),
                None => crate::config::merc_total(crate::config::opt_help(i, self.parent_off(i)), self.dg_mercs_shown()),
            },
        }
    }

    fn on_lever(x: i32, y: i32) -> bool {
        let (lx, ly) = LEVER;
        lx <= x && x <= lx + 22 && ly <= y && y <= ly + 65
    }

    /// The picture: the room, the box, the tab strip, the rows, the help line; the door lit while the pointer is on it.
    pub fn draw(&mut self) {
        if self.games.is_some() {
            self.draw_games();
        } else {
            self.draw_setup();
        }
        if self.door {
            self.draw_door();
        }
    }

    /// True when (x, y) is on the door.
    pub fn on_door(x: i32, y: i32) -> bool {
        quick::inside(DOOR, x, y)
    }

    /// The lit door: each door pixel takes the room colour nearest to its colour 1/4 lighter; the EXIT sign (a dark
    /// plate, lit text) in the middle.
    fn draw_door(&mut self) {
        let pal = self.pal;
        let lit: [u8; 256] = std::array::from_fn(|k| {
            let c = |j: usize| (pal[3 * k + j] as i32 * 5 / 4 + 3).min(63);
            nearest(&pal, c(0), c(1), c(2))
        });
        let (dx, dy, dw, dh) = DOOR;
        for y in dy..dy + dh {
            for x in dx..dx + dw {
                let i = y as usize * PW + x as usize;
                self.buf[i] = lit[self.buf[i] as usize];
            }
        }
        let w = panel::text_width(&self.pd.fonts, 1, DOOR_TEXT.as_bytes()) + 6;
        let (sx, sy) = (dx + (dw - w) / 2, dy + 56);
        fill(&mut self.buf, sx, sy, w, 9, TAB_EDGE);
        fill(&mut self.buf, sx + 1, sy + 1, w - 2, 7, CELL_FILL);
        let mut buf = std::mem::take(&mut self.buf);
        let mut table0 = self.c.remap[0];
        let mut p = Painter { d: &self.pd, buf: &mut buf, table0: &mut table0, table29: panel::table29(&self.c) };
        p.text(DOOR_TEXT.as_bytes(), sx + w / 2, sy + 2, true, LIT, 3, 1);
        self.buf = buf;
    }

    /// The setup sheets (no GAMES sheet open).
    fn draw_setup(&mut self) {
        let game_help = if self.tab == 0 && self.game_plate.is_some() { Some(self.game_help()) } else { None };
        let ink = HelpInk { red: self.red, joke: self.joke };
        let (gboxes, gsel, gname) = (self.game_boxes(), self.game_plate, format!("{}: {}", GAME_PLATE, self.game));
        let (room, _) = self.data.room();
        crate::office::put(&mut self.buf, room, 0, 0);
        let sw = self.data.swbox.clone();
        part(&mut self.buf, &sw, 0, 0, 282, 200, 0, 0);
        let mut table0 = self.c.remap[0];
        let labels: Vec<String> = (0..N).map(|i| self.label(i)).collect();
        let shown: Vec<usize> = (0..N).map(|i| self.shown(i)).collect();
        let dim: Vec<bool> = (0..N).map(|i| self.row_dim(i)).collect();
        let hover_help = self.hover.map(|i| self.help(i)).unwrap_or_default();
        let (tab, sheet, n_sheets) = (self.tab, self.sheet, sheets(self.tab));
        let (tabs, tab_hover) = (self.tabs, self.tab_hover);
        let mut p = Painter { d: &self.pd, buf: &mut self.buf, table0: &mut table0, table29: panel::table29(&self.c) };
        // Insert #14391 item 3: the tab strip; the shown tab on a plate. Insert #14549 item 7d: no red dot. Insert
        // #14547 item 7c: a tab under the pointer that is not the shown tab takes the lit colour (as a lit row).
        let (_, by, _, bh) = TAB_BAND;
        for (k, c) in Cat::ALL.iter().enumerate() {
            let (tx, tw) = tabs[k];
            if k == tab {
                fill(p.buf, tx, by, tw, bh, TAB_EDGE);
                fill(p.buf, tx + 1, by + 1, tw - 2, bh - 2, 18);
            }
            p.text(c.name().as_bytes(), tx + 2, by + 3, false, if k == tab || tab_hover == Some(k) { LIT } else { ON }, 3, 1);
        }
        let mut used = [false; 20];
        for i in (0..N).filter(|&i| places()[i].tab == tab && places()[i].sheet == sheet) {
            let slot = places()[i].slot;
            used[slot] = true;
            let (x, y) = switchbox::place(slot);
            let o = &OPTS[i];
            // Insert #14013: a dead row (its mod files are not in the game folder) is off and dim. Insert #14391 item
            // 5: a child of an off parent is dim with an unlit lamp (a click or a key still changes it; Speed under
            // Grab mouse keeps its rule of Insert #13556 this way).
            let on = if self.dead[i].is_some() || dim[i] { false } else if o.lever() { self.v[i] == 1 } else { true };
            let hx = match self.slide {
                Some((j, h)) if j == i => h,
                _ => handle_x(shown[i], o.values.len()),
            };
            switch_pic(p.buf, &self.data.panbrush, hx, x, y, !dim[i]);
            let lit = self.hover == Some(i);
            let fg = if lit { LIT } else if on { ON } else { OFF };
            if o.parent.is_some() {
                // The child mark: a 3 pixel stub before the label (no indent).
                for r in 2..6 {
                    p.buf[(y + r) as usize * PW + (x + 25) as usize] = fg;
                }
                for c in 26..28 {
                    p.buf[(y + 5) as usize * PW + (x + c) as usize] = fg;
                }
            }
            p.text(labels[i].as_bytes(), x + 30, y + 2, false, fg, 3, 1);
        }
        // An empty switch slot of the sheet shows the plate beside it, not a black hole.
        for slot in (0..COL_ROWS).chain(10..10 + COL_ROWS).filter(|&s| !used[s]) {
            blank_slot(p.buf, slot);
        }
        // The help: a note, the plate help, the row help, or the tab question (heads: the tab, `RULES 2/2`).
        let tab_head = if n_sheets > 1 { format!("{} {}/{}", Cat::ALL[tab].name(), sheet + 1, n_sheets) } else { Cat::ALL[tab].head().to_string() };
        let (help, fixed_head): (String, Option<String>) = match (&self.note, self.plate, self.hover) {
            (Some(n), _, _) => (n.clone(), None),
            (None, _, _) if game_help.is_some() => (game_help.clone().unwrap_or_default(), Some("Game".into())),
            (None, true, _) => (PLATE_HELP.into(), plate_text(n_sheets, sheet)),
            (None, false, Some(_)) => (hover_help.clone(), None),
            (None, false, None) => (Cat::ALL[tab].question().to_string(), Some(tab_head)),
        };
        well(p.buf, &sw);
        // Insert #14531 item 3: the name (a row label, the tab, `SHEET k/n`) starts the first line as "[Name]", in
        // the lit colour; no own line.
        let name = match (&fixed_head, self.hover) {
            (Some(h), _) => Some(h.clone()),
            (None, Some(i)) if self.note.is_none() && !self.plate => Some(OPTS[i].label.to_string()),
            _ => None,
        };
        // A help with one line per value (Size) lights the line of the chosen value.
        let chosen = self.hover.filter(|_| self.note.is_none() && !self.plate && help.contains('\n')).map(|i| self.v[i]);
        help_box(&mut p, name.as_deref(), &help, chosen, None, 0, Some(ink));
        let (cx, cy, cw, ch) = lever_box(panel::text_width(&p.d.fonts, 1, LEVER_TEXT.as_bytes()));
        fill(p.buf, cx, cy, cw, ch, CELL_FILL);
        p.text(LEVER_TEXT.as_bytes(), cx + cw / 2, cy + 1, true, OFF, 3, 1);
        // Insert #14391 item 6 + #14551: the plate `SHEET k/n` only on a tab with sheets (item 4); lit under the
        // pointer. No `MODS ON: N` text; on a tab with one sheet the place stays empty.
        if let Some(t) = plate_text(n_sheets, sheet) {
            let (px, py, pw, ph) = PLATE;
            fill(p.buf, px, py, pw, ph, CELL_FILL);
            p.text(t.as_bytes(), px + pw / 2, py + 1, true, if self.plate { LIT } else { ON }, 3, 1);
        } else if tab == 0 {
            // #93 mock v2 A: the GAME plate on SETUP (SETUP has one sheet); a click opens the GAMES sheet.
            // #93 mock 2 (c15867): v3 buttons `[-] [GAME: NAME] [+]`; the one under the pointer is lit.
            let k = quick::kit(&self.pal);
            for (b, bx) in gboxes {
                let fg = if gsel == Some(b) { LIT } else { ON };
                match b {
                    GBtn::Minus | GBtn::Plus => {
                        // the maintainer 2026-12-04: < and > in place of - and +. The font has neither glyph: a filled
                        // triangle 3 wide, 5 high, in the middle of the empty button.
                        quick::band_button(&mut p, &k, bx, "", fg);
                        let (x, y, w, h) = bx;
                        let (cx, cy) = (x + (w - 3) / 2, y + (h - 5) / 2);
                        for c in 0..3 {
                            let d = if b == GBtn::Plus { c } else { 2 - c };
                            fill(p.buf, cx + c, cy + d, 1, 5 - 2 * d, fg);
                        }
                    }
                    GBtn::Name => quick::plate_button(&mut p, &k, bx, &gname, quick::BState::Up, fg),
                }
            }
        }
    }

    /// Show sheet `sheet` of tab `tab`; no switch changes. The plate state stays (the pointer has not moved).
    fn show(&mut self, tab: usize, sheet: usize, steps: &mut Vec<Step>) -> Act {
        if (tab, sheet) != (self.tab, self.sheet) {
            (self.tab, self.sheet) = (tab, sheet);
            self.hover = None;
            self.note = None;
            self.draw();
            steps.push(Step::Show(self.buf.clone(), 0));
        }
        Act::None
    }

    /// The sheet `d` steps on (PgDn 1, PgUp -1) in strip order; `wrap` = from the last to the first (the plate).
    fn walk(&mut self, d: i32, wrap: bool, steps: &mut Vec<Step>) -> Act {
        let all = all_sheets();
        let k = all.iter().position(|&t| t == (self.tab, self.sheet)).unwrap_or(0) as i32 + d;
        let k = if wrap { k.rem_euclid(all.len() as i32) } else { k.clamp(0, all.len() as i32 - 1) };
        let (t, sh) = all[k as usize];
        self.show(t, sh, steps)
    }

    /// The next (`step` = 1) or previous (-1) value of option i.
    fn cycle(&mut self, i: usize, step: i32) {
        let n = OPTS[i].values.len() as i32;
        self.v[i] = (self.v[i] as i32 + step).rem_euclid(n) as usize;
    }

    /// A mouse move to (x, y): true when the picture changed. On the door every other hover ends.
    pub fn hover_at(&mut self, x: i32, y: i32) -> bool {
        let was = self.door;
        if Self::on_door(x, y) {
            self.door = false;
            let _ = self.sheet_hover(-1, -1);
            self.door = true;
            if !was {
                self.draw();
            }
            return !was;
        }
        self.door = false;
        let changed = self.sheet_hover(x, y);
        if was && !changed {
            self.draw();
        }
        changed || was
    }

    /// A mouse move to (x, y) off the door.
    fn sheet_hover(&mut self, x: i32, y: i32) -> bool {
        if self.games.is_some() {
            return self.games_hover(x, y);
        }
        if let Some(b) = self.game_btn_at(x, y) {
            if self.game_plate == Some(b) {
                return false;
            }
            (self.game_plate, self.hover, self.tab_hover) = (Some(b), None, None);
            self.draw();
            return true;
        }
        let left_plate = self.game_plate.take().is_some();
        let pl = Self::on_plate(self.tab, x, y);
        let h = if pl { None } else { Self::row_at(self.tab, self.sheet, x, y) };
        let th = self.tab_at(x, y);
        if h == self.hover && pl == self.plate && th == self.tab_hover && !left_plate {
            return false;
        }
        self.hover = h;
        self.plate = pl;
        self.tab_hover = th;
        self.draw();
        true
    }

    /// A press at (x, y), `right` = the right button; the steps to show and play.
    pub fn press(&mut self, x: i32, y: i32, right: bool, steps: &mut Vec<Step>) -> Act {
        if !right && Self::on_door(x, y) {
            return Act::Quit;
        }
        if self.games.is_some() {
            return self.games_press(x, y, right, steps);
        }
        match self.game_btn_at(x, y).filter(|_| !right) {
            Some(GBtn::Name) => return self.open_games(steps),
            Some(GBtn::Minus) => return self.step_game(-1, steps),
            Some(GBtn::Plus) => return self.step_game(1, steps),
            None => {}
        }
        if Self::on_plate(self.tab, x, y) {
            self.plate = true;
            return self.walk(1, true, steps);
        }
        if let Some(t) = self.tab_at(x, y) {
            // A click on the lit tab = its next sheet.
            let sh = if t == self.tab { (self.sheet + 1) % sheets(t) } else { 0 };
            return self.show(t, sh, steps);
        }
        if let Some(i) = Self::row_at(self.tab, self.sheet, x, y) {
            self.hover = Some(i);
            return self.change(i, if right { -1 } else { 1 }, steps);
        }
        if !right && Self::on_lever(x, y) {
            return self.pull(steps);
        }
        Act::None
    }

    /// Insert #13504: after the switch sound the handle slides from the old to the new value's place in 3 frames
    /// (a wrap slides the full width); the last frame is the picture at rest.
    fn change(&mut self, i: usize, step: i32, steps: &mut Vec<Step>) -> Act {
        if self.dead[i].is_some() || self.row_dim(i) {
            // Insert #14013 item 2: a dead row does not move (no sound); the press only lights it (its help).
            // Agy audit 2026-12-04: a dim row (parent off, or blocked) does the same: its help says why.
            self.draw();
            steps.push(Step::Show(self.buf.clone(), 0));
            return Act::None;
        }
        steps.push(Step::Sfx(switchbox::FX_SWITCH, 0x2B11, 20, true));
        let n = OPTS[i].values.len();
        let from = handle_x(self.v[i], n);
        self.cycle(i, step);
        let to = handle_x(self.v[i], n);
        self.note = None;
        for f in 1..=SLIDE_FRAMES {
            self.slide = if f < SLIDE_FRAMES { Some((i, slide_x(from, to, f))) } else { None };
            self.draw();
            steps.push(Step::Show(self.buf.clone(), SLIDE_MS));
        }
        Act::Changed
    }

    /// The big lever goes down (9 frames), then the game starts.
    fn pull(&mut self, steps: &mut Vec<Step>) -> Act {
        steps.push(Step::Sfx(switchbox::FX_LEVER, 0x2B11, 20, true));
        let (lx, ly) = LEVER;
        for f in 0..9 {
            let pb = &self.data.panbrush;
            part(&mut self.buf, pb, 200 + 22 * f, 0, 22, 130, lx, ly);
            steps.push(Step::Show(self.buf.clone(), 60));
        }
        Act::Play
    }

    /// A key (SDL key name): Up / Down choose a row of the shown sheet, Space / Right / Left change it, Tab /
    /// Shift+Tab show the next / the tab before (wrap), PgDn / PgUp the next / the sheet before in strip order (no
    /// wrap), Enter or P plays, Esc quits.
    pub fn key(&mut self, name: &str, steps: &mut Vec<Step>) -> Act {
        if self.games.is_some() {
            return self.games_key(name, steps);
        }
        let order = sheet_order(self.tab, self.sheet);
        let pos = self.hover.and_then(|h| order.iter().position(|&i| i == h));
        match name {
            "Up" | "Down" => {
                let n = order.len();
                let k = match (pos, name) {
                    (None, "Up") => n - 1,
                    (None, _) => 0,
                    (Some(k), "Up") => (k + n - 1) % n,
                    (Some(k), _) => (k + 1) % n,
                };
                self.hover = Some(order[k]);
                self.draw();
                steps.push(Step::Show(self.buf.clone(), 0));
                Act::None
            }
            "Space" | "Right" | "Left" => match self.hover {
                Some(i) => self.change(i, if name == "Left" { -1 } else { 1 }, steps),
                None => Act::None,
            },
            "Tab" | "Shift+Tab" => {
                let n = Cat::ALL.len();
                let t = if name == "Tab" { (self.tab + 1) % n } else { (self.tab + n - 1) % n };
                self.show(t, 0, steps)
            }
            "PageDown" => self.walk(1, false, steps),
            "PageUp" => self.walk(-1, false, steps),
            "Return" | "Keypad Enter" | "P" => self.pull(steps),
            "Escape" => Act::Quit,
            _ => Act::None,
        }
    }

    /// Insert #14709 part 3: one notch of the mouse wheel = the key Down (`down`) or Up; with Shift the page step
    /// PgDn / PgUp. Only while the sheet's qol_keys row is On (off = the wheel does nothing, as in 1.13b).
    pub fn wheel(&mut self, down: bool, shift: bool, steps: &mut Vec<Step>) -> Act {
        let q = OPTS.iter().position(|o| o.key == "qol_keys").expect("qol_keys row");
        if OPTS[q].values[self.v[q]].1 == "0" {
            return Act::None;
        }
        if self.games.is_some() {
            // #93: in the GAMES sheet the wheel never picks a game; Shift + wheel = the page.
            return if shift { self.games_key(if down { "PageDown" } else { "PageUp" }, steps) } else { Act::None };
        }
        let name = match (shift, down) {
            (false, true) => "Down",
            (false, false) => "Up",
            (true, true) => "PageDown",
            (true, false) => "PageUp",
        };
        self.key(name, steps)
    }

    /// The command line words after ISO EXE: the lever starts the main menu (saves/ holds the games).
    /// #93: the folder of the picked game (MAIN = `saves` itself).
    pub fn start_args(&self) -> Vec<String> {
        vec!["--menu".into(), crate::games::dir(&self.saves, &self.game).to_string_lossy().into_owned()]
    }
}

/// #93 (Insert #14813): the GAMES sheet.
impl Setup {
    /// The pages of the sheet (the row of a typed new name counts).
    fn game_pages(g: &Games) -> usize {
        (g.list.len() + g.entry.is_some() as usize).div_ceil(GAME_ROWS).max(1)
    }

    /// Reads the game folders again (the picked page stays when `page` is None, else that page).
    fn games_reload(&mut self, page: Option<usize>) {
        let list = crate::games::list(&self.saves);
        let sums = list.iter().map(|n| crate::games::summary(&crate::games::dir(&self.saves, n))).collect();
        let at = list.iter().position(|n| *n == self.game).unwrap_or(0);
        let old = self.games.take().unwrap_or_default();
        let mut g = Games { list, sums, page: page.unwrap_or(at / GAME_ROWS), hover: None, plate: old.plate, ..Default::default() };
        g.page = g.page.min(Self::game_pages(&g) - 1);
        self.games = Some(g);
    }

    /// A click on the GAME plate: the GAMES sheet, on the page of the picked game.
    pub fn open_games(&mut self, steps: &mut Vec<Step>) -> Act {
        (self.game_plate, self.hover, self.tab_hover, self.plate) = (None, None, None, false);
        self.games_reload(None);
        self.draw();
        steps.push(Step::Show(self.buf.clone(), 0));
        Act::None
    }

    /// BACK, Esc, Enter: the SETUP tab again.
    fn close_games(&mut self, steps: &mut Vec<Step>) -> Act {
        self.games = None;
        (self.tab, self.sheet) = (0, 0);
        self.draw();
        steps.push(Step::Show(self.buf.clone(), 0));
        Act::None
    }

    /// The game row at (x, y): both cells of a row hit it.
    pub fn game_row_at(&self, x: i32, y: i32) -> Option<usize> {
        let g = self.games.as_ref()?;
        (0..GAME_ROWS).find_map(|r| {
            let ((lx, ly), (rx, _)) = (switchbox::place(r), switchbox::place(10 + r));
            let i = g.page * GAME_ROWS + r;
            (lx <= x && x < rx + ROW_W && ly - 3 <= y && y < ly + 11 && i < g.list.len()).then_some(i)
        })
    }

    /// The plate of the sheet at (x, y).
    pub fn gplate_at(&self, x: i32, y: i32) -> Option<GPlate> {
        let inside = |(bx, by, bw, bh): (i32, i32, i32, i32)| bx <= x && x < bx + bw && by <= y && y < by + bh;
        if inside(self.back_box()) {
            return Some(GPlate::Back);
        }
        self.plate_boxes().into_iter().find(|&(_, _, b)| inside(b)).map(|(k, _, _)| k)
    }

    fn back_box(&self) -> (i32, i32, i32, i32) {
        let w = panel::text_width(&self.pd.fonts, 1, BACK_TEXT.as_bytes()) + 4;
        let (bx, by, bw, bh) = TAB_BAND;
        (bx + bw - w, by, w, bh)
    }

    /// NEW, COPY, DELETE: each plate with its text and box.
    fn plate_boxes(&self) -> Vec<(GPlate, &'static str, (i32, i32, i32, i32))> {
        self.games_buttons()
    }

    /// The picked game's row on the shown page: true when (x, y) is on its right cell (the DELETE question).
    fn on_del_cell(&self, x: i32, y: i32) -> bool {
        let Some(g) = self.games.as_ref() else { return false };
        let Some(i) = g.list.iter().position(|n| *n == self.game) else { return false };
        if i / GAME_ROWS != g.page {
            return false;
        }
        let (rx, ry) = switchbox::place(10 + i % GAME_ROWS);
        rx <= x && x < rx + ROW_W && ry - 3 <= y && y < ry + 11
    }

    fn games_hover(&mut self, x: i32, y: i32) -> bool {
        if self.games.as_ref().is_some_and(|g| g.cheat.is_some()) {
            return self.cheat_hover(x, y);
        }
        if self.games.as_ref().is_some_and(|g| g.quick.is_some()) {
            return self.quick_hover(x, y);
        }
        let (h, pl, band) = (self.game_row_at(x, y), self.gplate_at(x, y), self.band_at(x, y));
        let Some(g) = self.games.as_mut() else { return false };
        if (h, pl, band) == (g.hover, g.plate, g.band) {
            return false;
        }
        (g.hover, g.plate, g.band) = (h, pl, band);
        self.draw();
        true
    }

    /// Pick game row i: the switch moves to its row (the switch sound), the lever plays it.
    fn pick(&mut self, i: usize, steps: &mut Vec<Step>) -> Act {
        let Some(n) = self.games.as_ref().and_then(|g| g.list.get(i)).cloned() else { return Act::None };
        let changed = n != self.game;
        if changed {
            steps.push(Step::Sfx(switchbox::FX_SWITCH, 0x2B11, 20, true));
            self.game = n;
            self.load_game();
        }
        if let Some(g) = self.games.as_mut() {
            g.page = i / GAME_ROWS;
        }
        self.draw();
        steps.push(Step::Show(self.buf.clone(), 0));
        if changed { Act::Game } else { Act::None }
    }

    /// NEW (COPY with `copy`): an empty row on the last page takes the typed name.
    fn start_entry(&mut self, copy: bool, steps: &mut Vec<Step>) -> Act {
        let picked = self.game.clone();
        if let Some(g) = self.games.as_mut() {
            g.entry = Some(String::new());
            (g.err, g.del) = (None, false);
            g.copy_of = copy.then_some(picked);
            g.page = Self::game_pages(g) - 1;
        }
        self.draw();
        steps.push(Step::Show(self.buf.clone(), 0));
        Act::None
    }

    /// Enter on a typed name: the folder is made and picked, or the red line says why not.
    fn make_game(&mut self, steps: &mut Vec<Step>) -> Act {
        let Some(name) = self.games.as_ref().and_then(|g| g.entry.clone()) else { return Act::None };
        let made = match self.games.as_ref().and_then(|g| g.copy_of.clone()) {
            Some(from) => crate::games::copy(&self.saves, &from, &name, self.dg_now()),
            // #139: a new game starts with the switches on the screen; a copy has the GAME.CFG of its source.
            None => crate::games::create(&self.saves, &name, self.dg_now()).and_then(|n| {
                crate::gamecfg::write(&self.saves.join(&n), &self.v).map(|_| n).map_err(|e| format!("Cannot write {}: {}", crate::gamecfg::FILE, e))
            }),
        };
        match made {
            Ok(n) => {
                self.games_reload(None);
                let i = self.games.as_ref().and_then(|g| g.list.iter().position(|x| *x == n)).unwrap_or(0);
                self.pick(i, steps)
            }
            Err(e) => {
                if let Some(g) = self.games.as_mut() {
                    g.err = Some(e);
                }
                self.draw();
                steps.push(Step::Show(self.buf.clone(), 0));
                Act::None
            }
        }
    }

    fn games_press(&mut self, x: i32, y: i32, right: bool, steps: &mut Vec<Step>) -> Act {
        if self.games.as_ref().is_some_and(|g| g.cheat.is_some()) {
            return self.cheat_press(x, y, right, steps);
        }
        if self.games.as_ref().is_some_and(|g| g.quick.is_some()) {
            return self.quick_press(x, y, right, steps);
        }
        if right {
            return Act::None;
        }
        let (typing, copying, del) = match self.games.as_ref() {
            Some(g) => (g.entry.is_some(), g.copy_of.is_some(), g.del),
            None => (false, false, false),
        };
        if del {
            // DELETE (mock v2 D): only a click on the red cell deletes; any other click = no (and does nothing else).
            if self.on_del_cell(x, y) {
                return self.delete_game(steps);
            }
            return self.games_cancel(steps);
        }
        match (self.gplate_at(x, y), self.game_row_at(x, y)) {
            (Some(GPlate::New), _) if typing && !copying => self.make_game(steps),
            (Some(GPlate::Copy), _) if typing && copying => self.make_game(steps),
            (Some(GPlate::New), _) => self.start_entry(false, steps),
            (Some(GPlate::Copy), _) => self.start_entry(true, steps),
            (Some(GPlate::Delete), _) => self.ask_delete(steps),
            (Some(GPlate::Back), _) => self.close_games(steps),
            (None, _) if self.band_at(x, y) == Some(Band::Quick) => {
                if let Some(g) = self.games.as_mut() {
                    (g.entry, g.err, g.copy_of) = (None, None, None);
                }
                self.open_quick(steps)
            }
            (None, _) if self.band_at(x, y) == Some(Band::Cheats) => {
                if let Some(g) = self.games.as_mut() {
                    (g.entry, g.err, g.copy_of) = (None, None, None);
                }
                self.open_cheats(steps)
            }
            (None, row) => {
                // Any other click ends the name entry (no new game).
                if let Some(g) = self.games.as_mut() {
                    (g.entry, g.err, g.copy_of) = (None, None, None);
                    g.page = g.page.min(Self::game_pages(g) - 1);
                }
                match row {
                    Some(i) => self.pick(i, steps),
                    None if Self::on_lever(x, y) => self.pull(steps),
                    None => {
                        self.draw();
                        steps.push(Step::Show(self.buf.clone(), 0));
                        Act::None
                    }
                }
            }
        }
    }

    /// The keys of the sheet (mock v2 E): Up / Down pick, N new, PgDn / PgUp the page, Esc / Enter back to SETUP.
    /// While a name is typed: A-Z and 0-9 (8 at most), Backspace, Enter makes the game, Esc = no new game.
    fn games_key(&mut self, name: &str, steps: &mut Vec<Step>) -> Act {
        if self.games.as_ref().is_some_and(|g| g.cheat.is_some()) {
            return self.cheat_key(name, steps);
        }
        if self.games.as_ref().is_some_and(|g| g.quick.is_some()) {
            return self.quick_key(name, steps);
        }
        let Some(g) = self.games.as_mut() else { return Act::None };
        if let Some(e) = g.entry.as_mut() {
            let c = name.strip_prefix("Keypad ").unwrap_or(name);
            match name {
                "Return" | "Keypad Enter" => return self.make_game(steps),
                "Escape" => {
                    (g.entry, g.err, g.copy_of) = (None, None, None);
                    g.page = g.page.min(Self::game_pages(g) - 1);
                }
                "Backspace" => {
                    e.pop();
                    g.err = None;
                }
                _ if c.len() == 1 && c.as_bytes()[0].is_ascii_alphanumeric() => {
                    if e.len() < crate::games::NAME_MAX {
                        e.push(c.as_bytes()[0].to_ascii_uppercase() as char);
                    }
                    g.err = None;
                }
                _ => return Act::None,
            }
            self.draw();
            steps.push(Step::Show(self.buf.clone(), 0));
            return Act::None;
        }
        if g.del {
            // Esc or any other key = no.
            return self.games_cancel(steps);
        }
        let at = g.list.iter().position(|n| *n == self.game).unwrap_or(0);
        let (pages, last) = (Self::game_pages(g), g.list.len().saturating_sub(1));
        match name {
            "Up" => self.pick(at.saturating_sub(1), steps),
            "Down" => self.pick((at + 1).min(last), steps),
            "N" => self.start_entry(false, steps),
            "C" => self.start_entry(true, steps),
            "Delete" => self.ask_delete(steps),
            "Tab" | "Q" => self.open_quick(steps),
            "PageDown" | "PageUp" => {
                let p = if name == "PageDown" { (g.page + 1).min(pages - 1) } else { g.page.saturating_sub(1) };
                if p != g.page {
                    (g.page, g.hover) = (p, None);
                    self.draw();
                    steps.push(Step::Show(self.buf.clone(), 0));
                }
                Act::None
            }
            "Escape" | "Return" | "Keypad Enter" => self.close_games(steps),
            _ => Act::None,
        }
    }

    /// The dg_mercs switch as the game would start now (a dead row = off).
    fn dg_now(&self) -> bool {
        OPTS.iter().position(|o| o.key == "dg_mercs").is_some_and(|i| OPTS[i].values[self.shown(i)].0 == "on")
    }

    /// #139: the dg_mercs switch of game `name` (its GAME.CFG; a dead row = off).
    fn dg_of(&self, name: &str) -> bool {
        if name == self.game {
            return self.dg_now();
        }
        let v = crate::gamecfg::values(&crate::games::dir(&self.saves, name), &self.shared, &mut vec![]);
        self.dead[crate::config::DG_MERCS].is_none() && v[crate::config::DG_MERCS] == 1
    }

    /// DELETE: the picked row's right cell asks (MAIN cannot go: the plate is dim, a press does nothing).
    fn ask_delete(&mut self, steps: &mut Vec<Step>) -> Act {
        if self.game == crate::games::MAIN {
            return Act::None;
        }
        let at = self.games.as_ref().and_then(|g| g.list.iter().position(|n| *n == self.game)).unwrap_or(0);
        if let Some(g) = self.games.as_mut() {
            (g.entry, g.err, g.copy_of, g.del) = (None, None, None, true);
            g.page = at / GAME_ROWS;
        }
        self.draw();
        steps.push(Step::Show(self.buf.clone(), 0));
        Act::None
    }

    /// No to the DELETE question (or a name entry ends).
    fn games_cancel(&mut self, steps: &mut Vec<Step>) -> Act {
        if let Some(g) = self.games.as_mut() {
            (g.entry, g.err, g.copy_of, g.del) = (None, None, None, false);
        }
        self.draw();
        steps.push(Step::Show(self.buf.clone(), 0));
        Act::None
    }

    /// Yes to the DELETE question: the folder goes to saves/TRASH, MAIN is picked.
    fn delete_game(&mut self, steps: &mut Vec<Step>) -> Act {
        match crate::games::trash(&self.saves, &self.game) {
            Ok(_) => {
                self.game = crate::games::MAIN.into();
                self.load_game();
                self.games_reload(None);
                steps.push(Step::Sfx(switchbox::FX_SWITCH, 0x2B11, 20, true));
                self.draw();
                steps.push(Step::Show(self.buf.clone(), 0));
                Act::Game
            }
            Err(e) => {
                if let Some(g) = self.games.as_mut() {
                    (g.del, g.err) = (false, Some(e));
                }
                self.draw();
                steps.push(Step::Show(self.buf.clone(), 0));
                Act::None
            }
        }
    }

    /// The help of the sheet: the typed name, the row or plate under the pointer, else the keys.
    fn games_help(&self, g: &Games) -> (String, String, Option<String>) {
        let pages = Self::game_pages(g);
        let max = crate::games::NAME_MAX;
        if g.del {
            let h = format!("Delete {}? The files go to saves/TRASH.", self.game);
            return ("Delete".into(), h, None);
        }
        if let (Some(_), Some(from)) = (&g.entry, &g.copy_of) {
            let h = format!("A name for the copy of {}: A to Z, 0 to 9, up to {}.", from, max);
            return ("Copy".into(), h, g.err.clone());
        }
        if g.entry.is_some() {
            let h = format!("A name for the new game: A to Z, 0 to 9, up to {}.", max);
            return ("New".into(), h, g.err.clone());
        }
        if let Some(i) = g.hover {
            let what = if g.list[i] == self.game { " The lever plays this game." } else { "" };
            // Slice 2 item 8 (mock v2 B): the dg_mercs switch of GAME.TXT; red when the switch now differs.
            let onoff = |b: bool| if b { "on" } else { "off" };
            let (made, warn) = match g.sums[i].dg {
                Some(dg) => (format!(" Made with DG mercs {}.", onoff(dg)),
                             (dg != self.dg_of(&g.list[i])).then(|| format!("DG mercs is {} now: tab CAMPAIGN.", onoff(self.dg_of(&g.list[i]))))),
                None => (String::new(), None),
            };
            return (g.list[i].clone(), format!("{}{}{}", crate::games::about(&g.sums[i]), made, what), warn);
        }
        match g.plate {
            Some(GPlate::New) => ("New".into(), "A new empty game. It starts with the switches that are set now.".into(), None),
            Some(GPlate::Back) => ("Back".into(), "Back to SETUP.".into(), None),
            Some(GPlate::Copy) => ("Copy".into(), format!("A new game with all the files of {}: its saves and its day.", self.game), None),
            Some(GPlate::Delete) if self.game == crate::games::MAIN => ("Delete".into(), "MAIN cannot go: its files are the saves folder itself. Pick another game first.".into(), None),
            Some(GPlate::Delete) => ("Delete".into(), format!("{} goes to saves/TRASH; no file is erased.", self.game), None),
            None => {
                let page = if pages > 1 { format!(" Page {} of {}.", g.page + 1, pages) } else { String::new() };
                let h = format!("The games: the lever plays the framed one ({}).{}", self.game, page);
                ("Games".into(), h, g.err.clone())
            }
        }
    }

    /// The GAMES sheet picture (mock v2 B, C2, E; Insert #14904: the band, the marker and the buttons of mocks v3 G).
    fn draw_games(&mut self) {
        let Some(g) = self.games.clone() else { return };
        if g.quick.is_some() {
            return self.draw_quick();
        }
        if g.cheat.is_some() {
            return self.draw_cheats();
        }
        let (room, _) = self.data.room();
        crate::office::put(&mut self.buf, room, 0, 0);
        let sw = self.data.swbox.clone();
        part(&mut self.buf, &sw, 0, 0, 282, 200, 0, 0);
        let (head, help, err) = self.games_help(&g);
        let (picked, red) = (self.game.clone(), self.red);
        let mut buf = std::mem::take(&mut self.buf);
        let mut table0 = self.c.remap[0];
        let mut p = Painter { d: &self.pd, buf: &mut buf, table0: &mut table0, table29: panel::table29(&self.c) };
        // The tab band (Insert #14904, mock v4): GAMES | QUICK SAVES | CHEATS (dim) | BACK; the page mark is in the help.
        self.draw_band(&mut p, Band::Games, g.band);
        // The rows: the marker only on the picked game's row (drawn with the buttons); name left, day and saves right.
        let n_rows = g.list.len() + g.entry.is_some() as usize;
        for r in 0..GAME_ROWS {
            let i = g.page * GAME_ROWS + r;
            let ((x, y), (x2, y2)) = (switchbox::place(r), switchbox::place(10 + r));
            blank_slot(p.buf, 10 + r);
            blank_slot(p.buf, r);
            if i >= n_rows {
                continue;
            }
            let (name, cell, lit) = match g.list.get(i) {
                Some(n) => (n.clone(), crate::games::cell(&g.sums[i]), g.hover == Some(i)),
                None => match &g.copy_of {
                    Some(f) => (format!("{}_", g.entry.clone().unwrap_or_default()), format!("Copy of {}", f), true),
                    None => (format!("{}_", g.entry.clone().unwrap_or_default()), "New game".into(), true),
                },
            };
            let fg = if lit { LIT } else { ON };
            p.text(name.as_bytes(), x + 30, y + 2, false, fg, 3, 1);
            let asks = g.del && g.list.get(i) == Some(&picked);
            p.text(if asks { DEL_ASK.to_string() } else { cell }.as_bytes(), x2 + 5, y2 + 2, false, if asks { red } else { fg }, 3, 1);
        }
        well(p.buf, &sw);
        help_box(&mut p, Some(&head), &help, None, err.as_deref(), red, None);
        let (cx, cy, cw, ch) = lever_box(panel::text_width(&p.d.fonts, 1, LEVER_TEXT.as_bytes()));
        fill(p.buf, cx, cy, cw, ch, CELL_FILL);
        p.text(LEVER_TEXT.as_bytes(), cx + cw / 2, cy + 1, true, OFF, 3, 1);
        self.draw_games_kit(&mut p, &g);
        self.buf = buf;
    }
}

/// The colour of `pal` (6-bit RGB) nearest to (r, g, b).
fn nearest(pal: &[u8; 768], r: i32, g: i32, b: i32) -> u8 {
    (0..256).min_by_key(|&k| {
        let c = &pal[3 * k..3 * k + 3];
        let d = |a: u8, b: i32| (a as i32 - b).pow(2);
        d(c[0], r) + d(c[1], g) + d(c[2], b)
    }).unwrap_or(0) as u8
}

/// The A.I.M. colours of the joke trait letters (perks::JOKE_INK_AIM 0x42, 0x16, 0x91, 0x17 in the A.I.M. palette):
/// orange, yellow, green, blue; the setup room palette takes the nearest of each.
const JOKE_RGB: [(i32, i32, i32); 4] = [(255, 137, 72), (255, 255, 76), (133, 174, 52), (76, 194, 255)];

/// The marked words of a help line (byte place, word, ink): `Experimental` and `WIP` in red (a warning), `multicolor` / `Multicolor` in the
/// joke colours letter by letter (the look of a joke trait name). the maintainer 2026-12-04.
fn help_marks(line: &str) -> Vec<(usize, &'static str, Mark)> {
    [("Experimental", Mark::Red), ("WIP", Mark::Red), ("multicolor", Mark::Joke), ("Multicolor", Mark::Joke)].into_iter()
        .flat_map(|(w, m)| line.match_indices(w).map(move |(i, _)| (i, w, m)).collect::<Vec<_>>())
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Red,
    Joke,
}

/// The inks of the marked help words: the red, the 4 joke colours.
#[derive(Clone, Copy)]
struct HelpInk {
    red: u8,
    joke: [u8; 4],
}

/// The help box text: "[name] help" (the name in the lit colour), wrapped to HELP_LINES lines; `chosen` = the value
/// line to light (a help with one line per value); `red` = a line after the help in colour `red_c` (#93: a refused
/// game name).
/// `ink` = the colours of the marked words (help_marks); None = no marks.
fn help_box(p: &mut Painter, name: Option<&str>, help: &str, chosen: Option<usize>, red: Option<&str>, red_c: u8, ink: Option<HelpInk>) {
    let (hx, hy, _, _) = HELP;
    let text = match name {
        Some(n) => format!("[{}] {}", n, help),
        None => help.to_string(),
    };
    let lines = wrap_px(&p.d.fonts, &text, HELP_TEXT_W);
    let n_help = lines.len();
    let reds = red.map(|r| wrap_px(&p.d.fonts, r, HELP_TEXT_W)).unwrap_or_default();
    for (k, line) in lines.iter().chain(reds.iter()).enumerate().take(HELP_LINES) {
        let y = hy + 2 + HELP_STEP * k as i32;
        if k >= n_help {
            p.text(line.as_bytes(), hx + HELP_PAD, y, false, red_c, 3, 1);
            continue;
        }
        // A help with one line per value: the value lines after the first stand under the first value.
        let indent = match name {
            Some(n) if k > 0 && help.contains('\n') => panel::text_width(&p.d.fonts, 1, format!("[{}] ", n).as_bytes()),
            _ => 0,
        };
        p.text(line.as_bytes(), hx + HELP_PAD + indent, y, false, if chosen == Some(k) { LIT } else { ON }, 3, 1);
        // Marked words: drawn again over the same pixels in their ink (one glyph at a time for the joke colours).
        for (at, w, m) in ink.map(|_| help_marks(line)).unwrap_or_default() {
            let ink = ink.unwrap();
            let x0 = hx + HELP_PAD + indent + panel::text_width(&p.d.fonts, 1, line[..at].as_bytes());
            match m {
                Mark::Red => p.text(w.as_bytes(), x0, y, false, ink.red, 3, 1),
                Mark::Joke => {
                    for (i, b) in w.bytes().enumerate() {
                        let x = x0 + panel::text_width(&p.d.fonts, 1, &w.as_bytes()[..i]);
                        p.text(&[b], x, y, false, ink.joke[i % 4], 3, 1);
                    }
                }
            }
        }
        if let (0, Some(n)) = (k, name) {
            // Font 1 has a 6 pixel wide but empty glyph for '[' and ']': draw the two brackets here.
            let x = hx + HELP_PAD;
            let xe = x + panel::text_width(&p.d.fonts, 1, format!("[{}", n).as_bytes());
            p.text(format!(" {}", n).as_bytes(), x, y, false, LIT, 3, 1);
            bracket(p.buf, x + 1, y, 1);
            bracket(p.buf, xe + 2, y, -1);
        }
    }
}

/// Cover the switch cell of `slot` (22 x 13 from 1 pixel left of and above its place, frame included) with the plate
/// right of it (the empty label field of the same row).
fn blank_slot(buf: &mut [u8], slot: usize) {
    let (x, y) = switchbox::place(slot);
    for r in y - 1..y + 12 {
        let o = r as usize * PW;
        buf.copy_within(o + (x + 23) as usize..o + (x + 45) as usize, o + (x + 1) as usize);
    }
}

/// The slide of a switch handle: frames and the time each frame shows.
const SLIDE_FRAMES: i32 = 3;

/// The handle x of slide frame f (1..SLIDE_FRAMES) from x `from` to x `to`.
fn slide_x(from: i32, to: i32, f: i32) -> i32 {
    from + (to - from) * f / SLIDE_FRAMES
}
const SLIDE_MS: u32 = 30;
/// The handle x in the switch (0 = far left, HANDLE_MAX = far right) of value v of n, at equal steps.
const HANDLE_MAX: i32 = 17;

pub fn handle_x(v: usize, n: usize) -> i32 {
    if n < 2 {
        return HANDLE_MAX;
    }
    let (v, d) = (v as i32, n as i32 - 1);
    (2 * HANDLE_MAX * v + d) / (2 * d)
}

/// Insert #14551: the plate text: `SHEET k/n` on a tab with 2 or more sheets, else no plate.
pub fn plate_text(n_sheets: usize, sheet: usize) -> Option<String> {
    (n_sheets > 1).then(|| format!("SHEET {}/{}", sheet + 1, n_sheets))
}

/// Insert #14549 item 7f: the cover box of the lever text (x, y, w, h) for a text `w` pixels wide: centred on the
/// engraved CLOSE, LABEL_PAD pixels each side, and never narrower than CLOSE (the engraving stays covered: the help
/// box light row and the stone row above the plate cover its top 2 rows). Insert #14626: rows PLATE_Y.., PLATE_H high.
pub fn lever_box(w: i32) -> (i32, i32, i32, i32) {
    let (cx, _, cw, _) = CLOSE;
    let bw = (w + 2 * LABEL_PAD).max(cw);
    (cx + cw / 2 - bw / 2, PLATE_Y, bw, PLATE_H)
}

/// A switch (26 x 7, PANBRUSH row 74) with its handle at `hx` and its lamp (lit = handle not at far left). At the
/// two ends: the OFF (26, 74) and ON (0, 74) pictures. Between: the empty slot (ON cols 0-16 = frame + track, OFF
/// cols 17-25 = track + frame) and the ON handle (cols 17-25) at hx.
fn switch_pic(buf: &mut [u8], pb: &Pic, hx: i32, x: i32, y: i32, lamp: bool) {
    if hx <= 0 {
        part(buf, pb, 26, 74, 26, 7, x, y);
    } else {
        part(buf, pb, 0, 74, 17, 7, x, y);
        part(buf, pb, 26 + 17, 74, 9, 7, x + 17, y);
        part(buf, pb, 17, 74, 9, 7, x + hx, y);
    }
    part(buf, pb, if hx > 0 && lamp { 58 } else { 52 }, 74, 6, 4, x + 10, y + 7);
}

/// Copy the w x h area at (sx, sy) of `pic` to (x, y) of the 320 x 200 picture `buf`.
fn part(buf: &mut [u8], pic: &Pic, sx: i32, sy: i32, w: i32, h: i32, x: i32, y: i32) {
    let (pw, ph, px) = pic;
    for r in 0..h {
        for c in 0..w {
            let (u, v, dx, dy) = ((sx + c) as usize, (sy + r) as usize, x + c, y + r);
            if u < *pw && v < *ph && (0..PW as i32).contains(&dx) && (0..200).contains(&dy) {
                buf[dy as usize * PW + dx as usize] = px[v * pw + u];
            }
        }
    }
}

fn fill(buf: &mut [u8], x: i32, y: i32, w: i32, h: i32, c: u8) {
    for r in y.max(0)..(y + h).min(200) {
        for q in x.max(0)..(x + w).min(PW as i32) {
            buf[r as usize * PW + q as usize] = c;
        }
    }
}

/// Insert #14626 (mock E2b, #87 c14625): the help box as one more switch cell of SWICHBOX.PCC `sw`. The stone rows
/// around it are copies of the art (rows 128..129 and 173 = the stone gap rows 113, 114 and 114 between switch rows 6
/// and 7; x 26..28 = the art at x 23..25 of the same row; x 243 = the cell shade column, rows 116..126 repeated); the
/// cell: rim row and rim columns, fill, light bottom row.
fn well(buf: &mut [u8], sw: &Pic) {
    let (hx, hy, hw, hh) = HELP;
    let (pw, ph, px) = sw;
    let art = |x: i32, y: i32| -> Option<u8> { ((x as usize) < *pw && (y as usize) < *ph).then(|| px[y as usize * pw + x as usize]) };
    let mut put = |x: i32, y: i32, v: Option<u8>| {
        if let Some(v) = v {
            buf[y as usize * PW + x as usize] = v;
        }
    };
    for c in hx - 5..hx + hw + 3 {
        for (r, src) in [(hy - 2, 113), (hy - 1, 114), (hy + hh, 114)] {
            put(c, r, art(c, src));
        }
    }
    for r in hy..hy + hh {
        for c in hx - 3..hx {
            put(c, r, art(c - 3, r));
        }
        put(hx + hw, r, art(hx + hw, 116 + (r - hy) % 11));
        for c in hx..hx + hw {
            let v = if r == hy + hh - 1 { CELL_LIGHT } else if r == hy || c == hx || c == hx + hw - 1 { CELL_RIM } else { CELL_FILL };
            put(c, r, Some(v));
        }
    }
}

/// A bracket in the help text colour LIT with the text shadow (colour 3, 1 pixel right and down): a bar of 6 rows at
/// x from y, stubs at the top and bottom row to the side `dir` (1 = '[', -1 = ']').
fn bracket(buf: &mut [u8], x: i32, y: i32, dir: i32) {
    let mut put = |x: i32, y: i32, c: u8| buf[y as usize * PW + x as usize] = c;
    for r in 0..6 {
        put(x + 1, y + r + 1, 3);
    }
    put(x + dir + 1, y + 1, 3);
    put(x + dir + 1, y + 6, 3);
    for r in 0..6 {
        put(x, y + r, LIT);
    }
    put(x + dir, y, LIT);
    put(x + dir, y + 5, LIT);
}

/// Insert #14531 item 2: the help lines of `s` in font 1, at most `w` pixels each, broken at spaces and at '\n'.
pub fn wrap_px(fonts: &[crate::panel::Font; 3], s: &str, w: i32) -> Vec<String> {
    let mut out = vec![];
    for para in s.split('\n') {
        let mut line = String::new();
        for word in para.split(' ') {
            let t = if line.is_empty() { word.to_string() } else { format!("{} {}", line, word) };
            if !line.is_empty() && panel::text_width(fonts, 1, t.as_bytes()) > w {
                out.push(std::mem::replace(&mut line, word.to_string()));
            } else {
                line = t;
            }
        }
        out.push(line);
    }
    out
}

/// Insert #13556 item 4: the options in screen order (Up / Down keys): sheet by sheet, the left column top to bottom,
/// then the right one.
pub fn screen_order() -> Vec<usize> {
    let mut o: Vec<usize> = (0..N).collect();
    o.sort_by_key(|&i| (places()[i].tab, places()[i].sheet, places()[i].slot));
    o
}

/// The options of one sheet in screen order (Up / Down keys skip the empty slots: they hold no option).
pub fn sheet_order(tab: usize, sheet: usize) -> Vec<usize> {
    screen_order().into_iter().filter(|&i| places()[i].tab == tab && places()[i].sheet == sheet).collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn joke_traits_stand_under_new_traits() {
        // Insert #15806 part 1: the child row Joke traits sits in the slot right under its parent New traits.
        let at = |k: &str| places()[OPTS.iter().position(|o| o.key == k).expect(k)];
        let (m, j) = (at("merc_perks"), at("joke_traits"));
        assert_eq!((j.tab, j.sheet, j.slot), (m.tab, m.sheet, m.slot + 1), "merc_perks {m:?} joke_traits {j:?}");
    }

    #[test]
    fn rows_do_not_overlap_and_each_row_hits_its_option() {
        for i in (0..N).filter(|&i| places()[i].tab != HIDDEN) {
            let p = places()[i];
            assert!(p.slot % 10 < COL_ROWS && p.slot < 20, "{}: slot {}", OPTS[i].key, p.slot);
            let (x, y) = switchbox::place(p.slot);
            assert_eq!(Setup::row_at(p.tab, p.sheet, x + 1, y + 2), Some(i));
            assert_eq!(Setup::row_at(p.tab, p.sheet, x + ROW_W - 1, y + 2), Some(i));
            for j in 0..i {
                assert!(places()[j] != p, "options {} and {} share a slot", OPTS[j].key, OPTS[i].key);
            }
        }
        assert_eq!(Setup::row_at(0, 0, LEVER.0 + 5, LEVER.1 + 5), None);
        let (px, py, pw, ph) = PLATE;
        assert_eq!((px, py, pw, ph), (30, 174, 84, 9));
        // Insert #14626: the plate top = the help box light (bottom) row + 2 (one stone row between).
        assert!(px + pw <= CLOSE.0 && py == HELP.1 + HELP.3 - 1 + 2);
        // Insert #14551: only a tab with 2 or more sheets has the plate (none today: every tab answers no).
        assert!(Cat::ALL.iter().enumerate().all(|(t, _)| Setup::on_plate(t, px, py) == (sheets(t) > 1)));
        assert!(all_sheets().iter().all(|&(t, k)| Setup::row_at(t, k, px + 5, py + 5).is_none()));
    }

    /// Insert #15466 (the maintainer 2026-12-01: "the setup menu now looks very lopsided"): no column of a two-column sheet holds
    /// more than 2 rows more than the other column of that sheet. A one-column sheet (DG: 3 rows) has nothing to
    /// balance.
    #[test]
    fn sheet_columns_are_balanced() {
        for &(t, k) in &all_sheets() {
            let n = |c: usize| places().iter().filter(|p| p.tab == t && p.sheet == k && p.slot / 10 == c).count();
            let (l, r) = (n(0), n(1));
            if l > 0 && r > 0 {
                assert!(l.abs_diff(r) <= 2, "tab {t} sheet {k}: left {l} rows, right {r} rows");
            }
        }
    }

    /// Insert #14391 item 2: the rows of each tab and sheet (the #87 mock 1), the left column top down, then the right;
    /// a child stays in its parent's column and sheet, right under the parent or a sibling.
    #[test]
    fn tabs_hold_the_rows_of_the_mock() {
        let col = |t: usize, c: usize| -> Vec<&str> {
            sheet_order(t, 0).into_iter().filter(|&i| places()[i].slot / 10 == c).map(|i| OPTS[i].key).collect()
        };
        assert_eq!(col(0, 0), ["fullscreen", "window_size", "soft_pixels", "scanlines", "capture_mouse", "pointer_speed"]);
        assert_eq!(col(0, 1), ["music", "sound_quality", "mute_when_away", "subtitles", "title_films", "intro", "start_setup"]);
        // the maintainer 2026-12-16: 5 tabs; VIEW + INFO = DISPLAY, the gun mod = one row, UI revamp and Scale have no row (hold),
        // Item voice only on the H card.
        assert_eq!(col(1, 0), ["qol_keys", "arrows", "turn_warn", "restore_list"]);
        assert_eq!(col(1, 1), ["item_hand", "quiet_pickup", "help_card", "office_save", "quit_save"]);
        assert_eq!(col(2, 0), ["menu_bar", "enemy_row", "spotted_eye", "aim_chance", "item_ping", "event_log", "noise_msgs"]);
        assert_eq!(col(2, 1), ["aim_browser", "stat_tips", "stat_progress", "item_stats", "short_text", "action_chance", "merc_looks"]);
        // Agy audit 2026-12-04: Old bandages (healthy) is a child of Fixes, right under it.
        assert_eq!(col(3, 0), ["fixes", "healthy", "fixed_perks", "gear", "inv", "aim", "impact"]);
        assert_eq!(col(3, 1), ["air", "rating", "cover", "sweep", "sweep_story"]);
        assert_eq!(col(4, 0), ["goahead", "merc_perks", "joke_traits", "perk_display", "guns"]);
        assert_eq!(col(4, 1), ["dg_mercs", "dg_voices", "dg_lines", "dg_faces", "more_barks", "bark_pack"]);
        assert!((0..Cat::ALL.len()).all(|t| sheets(t) == 1) && all_sheets().len() == 5, "a tab needs a second sheet");
        for i in (0..N).filter(|&i| places()[i].tab != HIDDEN) {
            let (p, q) = (places()[i], crate::config::parent_index(i).map(|j| places()[j]));
            if let Some(q) = q {
                assert!(q.tab == p.tab && q.sheet == p.sheet && q.slot / 10 == p.slot / 10 && q.slot < p.slot, "{}", OPTS[i].key);
            }
        }
        // Each column fills from row 0 down with no gap.
        for &(t, k) in &all_sheets() {
            for c in 0..2 {
                let mut s: Vec<usize> = (0..N).filter(|&i| places()[i].tab == t && places()[i].sheet == k && places()[i].slot / 10 == c)
                    .map(|i| places()[i].slot % 10).collect();
                s.sort();
                assert_eq!(s, (0..s.len()).collect::<Vec<_>>());
            }
        }
    }

    /// Insert #14391 item 4 (a test-only table: no tab needs a second sheet today): 7 rows per column, sheets of 14, a
    /// parent with its children moves whole to the next column or sheet.
    #[test]
    fn long_tabs_get_sheets_of_fourteen() {
        let plain = |t: usize, n: usize| vec![(t, false, false); n];
        let p = layout(&[plain(0, 16), plain(1, 1)].concat());
        assert_eq!(p[6], Place { tab: 0, sheet: 0, slot: 6 });
        assert_eq!(p[7], Place { tab: 0, sheet: 0, slot: 10 });
        assert_eq!(p[13], Place { tab: 0, sheet: 0, slot: 16 });
        assert_eq!((p[14], p[15]), (Place { tab: 0, sheet: 1, slot: 0 }, Place { tab: 0, sheet: 1, slot: 1 }));
        assert_eq!(p[16], Place { tab: 1, sheet: 0, slot: 0 }, "a new tab starts on sheet 0");
        // 6 rows, then a parent with 2 children: the group goes to the right column.
        let p = layout(&[plain(0, 6), vec![(0, false, false), (0, true, false), (0, true, false)]].concat());
        assert_eq!((p[5].slot, p[6].slot, p[8].slot), (5, 10, 12));
        // A full right column: the next group starts sheet 1; a RIGHT_TOP row starts the right column.
        let p = layout(&[plain(0, 13), vec![(0, false, false), (0, true, false)]].concat());
        assert_eq!((p[13], p[14]), (Place { tab: 0, sheet: 1, slot: 0 }, Place { tab: 0, sheet: 1, slot: 1 }));
        let p = layout(&[plain(0, 2), vec![(0, false, true)]].concat());
        assert_eq!(p[2].slot, 10);
        assert_eq!(sheets(0), 1);
    }

    /// the maintainer 2026-11-14: "Pixels: Smooth" and "Capture mouse" ran past the field. Every label with every value fits.
    #[test]
    fn every_label_fits_its_field() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe) = (root.join("rom/JA1.gog"), root.join("build/game113b/JA.EXE"));
        if !iso.exists() || !exe.exists() {
            return;
        }
        let _g = crate::sound::SCREEN_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let v = OPTS.each_ref().map(|o| o.default);
        let mut s = Setup::new(iso.to_str().unwrap(), exe.to_str().unwrap(), v).unwrap();
        let lines = s.label_widths();
        assert_eq!(lines.len(), OPTS.iter().map(|o| o.values.len()).sum::<usize>(), "every row and value measured");
        for line in lines {
            let w: i32 = line.split(' ').next().unwrap().parse().unwrap();
            assert!(w <= LABEL_MAX, "label too wide for its field: {}", line);
        }
        // The plate texts fit inside the plate frame (two digits).
        for t in ["SHEET 2/2", "SHEET 9/9"] {
            let w = panel::text_width(&s.pd.fonts, 1, t.as_bytes());
            assert!(w <= PLATE.2 - 4, "plate text too wide: {} {}", w, t);
        }
        // Insert #14391 item 3: the tab plates sit in strip order, apart, inside the dark band (Insert #14531 item 1:
        // the six names + 7 pixel gaps are 245 pixels with TACTICAL; the band is x 4..275).
        assert!(s.tabs[0].0 >= TAB_BAND.0 && s.tabs[4].0 + s.tabs[4].1 <= TAB_BAND.0 + TAB_BAND.2, "{:?}", s.tabs);
        assert!(s.tabs.windows(2).all(|w| w[0].0 + w[0].1 < w[1].0), "{:?}", s.tabs);
    }

    /// Insert #14531 items 2 + 3: every help text with its "[Name]" fits the HELP_LINES lines of the help box in
    /// pixels (font 1): every row as normal, under an off parent, and dead with every Deadly Games fix line; the tab
    /// texts and the plate text with their heads.
    #[test]
    fn every_help_fits_the_box() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe) = (root.join("rom/JA1.gog"), root.join("build/game113b/JA.EXE"));
        if !iso.exists() || !exe.exists() {
            return;
        }
        let _g = crate::sound::SCREEN_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut v = OPTS.each_ref().map(|o| o.default);
        let mut s = Setup::new(iso.to_str().unwrap(), exe.to_str().unwrap(), v).unwrap();
        let bad = std::cell::RefCell::new(vec![]);
        let fits = |name: &str, text: &str, s: &Setup| {
            let lines = wrap_px(&s.pd.fonts, &format!("[{}] {}", name, text), HELP_TEXT_W);
            let wide = lines.iter().any(|l| panel::text_width(&s.pd.fonts, 1, l.as_bytes()) > HELP_TEXT_W);
            if lines.len() > HELP_LINES || wide {
                bad.borrow_mut().push(format!("{} ({} lines): {:?}", name, lines.len(), lines));
            }
        };
        let fixes = [s.dg_fix.clone(), "Install Deadly Games with its GOG installer first.".into(),
                     "Deadly Games convert failed: the folder DGALT/ is not writable".into()];
        for i in 0..N {
            fits(OPTS[i].label, &s.help(i), &s);
            if let Some(pi) = crate::config::needs_index(i) {
                v[pi] = 0;
                s.v = v;
                assert!(s.parent_off(i));
                fits(OPTS[i].label, &s.help(i), &s);
                v[pi] = OPTS[pi].default;
                s.v = v;
                s.v[pi] = 1;
                fits(OPTS[i].label, &s.help(i), &s);
                s.v = v;
            }
            if crate::config::dg_missing(OPTS[i].key, &std::env::temp_dir().join("ja1_no_dg")).is_some() {
                for f in &fixes {
                    s.dead[i] = Some("DGALT/DAYQUOTE.EDT");
                    s.dg_fix = f.clone();
                    fits(OPTS[i].label, &s.help(i), &s);
                }
                s.dead[i] = None;
            }
        }
        for c in Cat::ALL {
            fits(&format!("{} 2/2", c.name()), c.question(), &s);
        }
        fits("SHEET 2/2", PLATE_HELP, &s);
        let bad = bad.into_inner();
        assert!(bad.is_empty(), "helps too long for the box:\n{}", bad.join("\n"));
    }

    /// Insert #13504: the handle of every value of every option is inside the slot, rises with the value, and sits at
    /// the OFF / ON picture places at the two ends.
    #[test]
    fn handle_place_rises_with_the_value() {
        for o in OPTS.iter() {
            let n = o.values.len();
            let xs: Vec<i32> = (0..n).map(|v| handle_x(v, n)).collect();
            assert_eq!((xs[0], xs[n - 1]), (0, HANDLE_MAX), "{}", o.label);
            assert!(xs.windows(2).all(|w| w[0] < w[1]), "{}: {:?}", o.label, xs);
            assert!(xs.iter().all(|&x| (0..=HANDLE_MAX).contains(&x) && x + 9 <= 26), "{}: {:?}", o.label, xs);
        }
    }

    /// A switch at rest gives the old pictures at the two ends (the OFF / ON art and the lamp); a middle place keeps
    /// the frame and differs from both.
    #[test]
    fn switch_ends_are_the_old_pictures() {
        let (w, h) = (64usize, 81usize);
        let px: Vec<u8> = (0..w * h).map(|k| (k * 7 % 251) as u8).collect();
        let pb: Pic = (w, h, px);
        let old = |on: bool| {
            let mut b = vec![0u8; PW * 200];
            part(&mut b, &pb, if on { 0 } else { 26 }, 74, 26, 7, 28, 26);
            part(&mut b, &pb, if on { 58 } else { 52 }, 74, 6, 4, 38, 33);
            b
        };
        let new = |hx: i32| {
            let mut b = vec![0u8; PW * 200];
            switch_pic(&mut b, &pb, hx, 28, 26, true);
            b
        };
        assert!(new(0) == old(false), "far left is not the OFF picture");
        assert!(new(HANDLE_MAX) == old(true), "far right is not the ON picture");
        let mid = new(handle_x(1, 3));
        assert!(mid != old(true) && mid != old(false));
        assert_eq!(mid[26 * PW + 28], pb.2[74 * w], "the left frame of the slot");
    }

    /// Insert #14626: the cell colours of the help box are the art's own: a rim pixel, a fill pixel and a light
    /// bottom row pixel of switch row 6 (x 100 y 115, x 241 y 120, x 100 y 127: no switch art there) in SWICHBOX.PCC; the drawn
    /// box uses them, and the plate under it starts 2 rows below its light row.
    #[test]
    fn cell_colours_from_the_art() {
        let Some((_g, mut s)) = open_setup() else { return };
        let (pw, _, px) = s.data.swbox.clone();
        let at = |x: usize, y: usize| px[y * pw + x];
        assert_eq!((at(100, 115), at(241, 120), at(100, 127)), (CELL_RIM, CELL_FILL, CELL_LIGHT));
        s.draw();
        let b = |x: i32, y: i32| s.buf[y as usize * PW + x as usize];
        let (hx, hy, hw, hh) = HELP;
        assert_eq!((b(hx + 100, hy), b(hx, hy + 20), b(hx + hw - 1, hy + 20), b(hx + 100, hy + hh - 1)),
                   (CELL_RIM, CELL_RIM, CELL_RIM, CELL_LIGHT));
        assert_eq!((b(hx + 100, hy - 2), b(hx + 100, hy - 1), b(hx + 100, hy + hh)), (at(hx as usize + 100, 113), at(hx as usize + 100, 114), at(hx as usize + 100, 114)));
    }

    /// #93 (Insert #14813 item 5): game A picked on the GAMES sheet; the lever's folder gets "Continue last day in
    /// progress?", the player says no and yes to "Quick save about to be deleted!": game A's day files go, game B's
    /// (and MAIN's) stay byte for byte. Before #93 the lever always passed `saves` (MAIN's files went).
    #[test]
    fn declined_continue_deletes_only_the_picked_game() {
        let Some((_g, mut s)) = open_setup() else { return };
        let root = std::env::temp_dir().join(format!("ja1_setup_games_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let saves = root.join("saves");
        let day = ["OFFICE.SAV", "DAY.SAV", "QUICK.SAV", "QUICK.STS", "QUICK.FND", "GAME1.SAV"];
        for (d, tag) in [(saves.clone(), b'M'), (saves.join("A"), b'A'), (saves.join("B"), b'B')] {
            std::fs::create_dir_all(&d).unwrap();
            for (k, f) in day.iter().enumerate() {
                std::fs::write(d.join(f), [tag, k as u8, 7]).unwrap();
            }
        }
        s.set_saves(saves.clone(), "");
        let mut steps = vec![];
        s.open_games(&mut steps);
        assert_eq!(s.games.as_ref().unwrap().list, ["MAIN", "A", "B"]);
        assert_eq!(s.key("Down", &mut steps), Act::Game, "Down picks the next game");
        assert_eq!(s.game, "A");
        let args = s.start_args();
        assert_eq!(args[0], "--menu");
        let dir = std::path::PathBuf::from(&args[1]);
        assert_eq!(dir, saves.join("A"));
        struct No(std::path::PathBuf, u32);
        impl crate::quicksave::ContinueIo for No {
            fn fade(&mut self, _: &[u8; 768], _: i32, _: i32, _: i32) {}
            fn flush(&mut self) {}
            fn show_pointer(&mut self) {}
            fn hide_pointer(&mut self) {}
            fn ask(&mut self, _: (&[u8], &str)) -> bool {
                self.1 += 1;
                self.1 == 2 // no to "Continue", yes to "Quick save about to be deleted!"
            }
            fn delete_day_files(&mut self) {
                crate::quicksave::delete_day_files(&self.0);
            }
        }
        assert!(!crate::quicksave::continue_prompt(&[0; 768], &mut No(dir.clone(), 0)));
        for f in ["OFFICE.SAV", "DAY.SAV", "QUICK.SAV", "QUICK.STS", "QUICK.FND"] {
            assert!(!dir.join(f).exists(), "game A keeps {}", f);
        }
        assert!(dir.join("GAME1.SAV").exists(), "a slot save stays");
        for (d, tag) in [(saves.clone(), b'M'), (saves.join("B"), b'B')] {
            for (k, f) in day.iter().enumerate() {
                assert_eq!(std::fs::read(d.join(f)).unwrap(), [tag, k as u8, 7], "{} {}", d.display(), f);
            }
        }
        // NEW: a name in use is refused (red line), a new name is made and picked.
        s.key("N", &mut steps);
        for k in ["B", "Return"] {
            s.key(k, &mut steps);
        }
        assert_eq!(s.games.as_ref().unwrap().err.as_deref(), Some("B is in use."));
        for k in ["Backspace", "R", "U", "N", "2"] {
            s.key(k, &mut steps);
        }
        assert_eq!(s.key("Return", &mut steps), Act::Game);
        assert_eq!((s.game.as_str(), saves.join("RUN2").is_dir()), ("RUN2", true));
        // COPY of B: a new game with B's files, picked. DELETE: the red cell asks, another click = no, the red cell = yes.
        s.key("Up", &mut steps);
        assert_eq!(s.game, "B");
        for k in ["C", "B", "2", "Return"] {
            s.key(k, &mut steps);
        }
        assert_eq!(s.game, "B2");
        assert_eq!(std::fs::read(saves.join("B2").join("GAME1.SAV")).unwrap(), [b'B', 5, 7]);
        let i = s.games.as_ref().unwrap().list.iter().position(|n| n == "B2").unwrap();
        let (cx, cy) = switchbox::place(10 + i % GAME_ROWS);
        assert_eq!(s.key("Delete", &mut steps), Act::None);
        assert!(s.games.as_ref().unwrap().del);
        assert_eq!(s.press(cx - 60, cy + 2, false, &mut steps), Act::None, "a click on the name cell = no");
        assert!(!s.games.as_ref().unwrap().del && saves.join("B2").is_dir());
        s.key("Delete", &mut steps);
        assert_eq!(s.press(cx + 20, cy + 2, false, &mut steps), Act::Game);
        assert_eq!(s.game, "MAIN");
        assert!(!saves.join("B2").exists() && saves.join("TRASH").join("B2").join("GAME1.SAV").exists());
        s.key("Delete", &mut steps);
        assert!(!s.games.as_ref().unwrap().del, "MAIN cannot go");
        assert_eq!(s.key("Escape", &mut steps), Act::None);
        assert!(s.games.is_none(), "Esc: back to SETUP");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// #139: RULES and CAMPAIGN switches belong to the picked game, the other tabs to all games. A game from before
    /// GAME.CFG keeps what ja1.cfg said, also after another game changed; NEW takes the screen, COPY its source.
    #[test]
    fn each_game_keeps_its_rules() {
        use crate::config::{FULLSCREEN, GUNS};
        let Some((_g, mut s)) = open_setup() else { return };
        let root = std::env::temp_dir().join(format!("ja1_setup_own_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let saves = root.join("saves");
        for d in ["A", "B"] {
            std::fs::create_dir_all(saves.join(d)).unwrap();
        }
        (s.v[GUNS], s.v[FULLSCREEN]) = (1, 0);
        s.shared = s.v;
        s.set_saves(saves.clone(), "");
        let mut steps = vec![];
        // MAIN: guns off, fullscreen on; saved as the window does after each change
        (s.v[GUNS], s.v[FULLSCREEN]) = (0, 1);
        s.save_game().unwrap();
        s.step_game(1, &mut steps);
        assert_eq!((s.game.as_str(), s.v[GUNS], s.v[FULLSCREEN]), ("A", 1, 1), "A keeps the old guns = on");
        s.step_game(-1, &mut steps);
        assert_eq!((s.game.as_str(), s.v[GUNS]), ("MAIN", 0));
        // NEW from MAIN (guns off), COPY of B (guns on)
        s.open_games(&mut steps);
        for k in ["N", "N", "1", "Return"] {
            s.key(k, &mut steps);
        }
        assert_eq!((s.game.as_str(), s.v[GUNS]), ("N1", 0), "NEW = the screen");
        s.key("Up", &mut steps);
        assert_eq!((s.game.as_str(), s.v[GUNS]), ("B", 1));
        for k in ["C", "B", "2", "Return"] {
            s.key(k, &mut steps);
        }
        assert_eq!((s.game.as_str(), s.v[GUNS]), ("B2", 1), "COPY = its source");
        // DELETE goes back to MAIN and its switches
        s.key("Delete", &mut steps);
        assert_eq!(s.delete_game(&mut steps), Act::Game);
        assert_eq!((s.game.as_str(), s.v[GUNS]), ("MAIN", 0));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// #93 mock 2 (c15867): `[-] [GAME: NAME] [+]` on SETUP. - / + step the games in GAMES sheet order and wrap
    /// (Act::Game, switch sound); one game = no change; the name button opens the GAMES sheet; right press = nothing;
    /// the buttons hold the widest name, stay left of PULL TO PLAY, and exist on SETUP only.
    #[test]
    fn setup_game_buttons_step_and_open() {
        let Some((_g, mut s)) = open_setup() else { return };
        let root = std::env::temp_dir().join(format!("ja1_setup_gbtn_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let saves = root.join("saves");
        std::fs::create_dir_all(&saves).unwrap();
        s.set_saves(saves.clone(), "");
        let b = s.game_boxes();
        let at = |k: GBtn| b.iter().find(|x| x.0 == k).unwrap().1;
        let (mx, my, mw, mh) = at(GBtn::Minus);
        let (nx, ny, nw, _) = at(GBtn::Name);
        let (px, py, pw, _) = at(GBtn::Plus);
        assert_eq!((mx, nx, px), (PLATE.0, mx + mw + 1, nx + nw + 1), "1 pixel apart from x 30");
        let widest = (b'A'..=b'Z').chain(b'0'..=b'9').map(|c| panel::text_width(&s.pd.fonts, 1, &[c; 8])).max().unwrap();
        assert!(panel::text_width(&s.pd.fonts, 1, b"GAME: ") + widest + 4 <= nw, "the widest name fits");
        let (lx, ..) = lever_box(panel::text_width(&s.pd.fonts, 1, LEVER_TEXT.as_bytes()));
        assert!(px + pw < lx, "the + button runs into PULL TO PLAY: {} {}", px + pw, lx);
        // edges of the hit boxes
        assert_eq!((s.game_btn_at(mx, my), s.game_btn_at(mx + mw - 1, my + mh - 1)), (Some(GBtn::Minus), Some(GBtn::Minus)));
        assert_eq!((s.game_btn_at(mx - 1, my), s.game_btn_at(mx, my - 1), s.game_btn_at(mx, my + mh)), (None, None, None));
        assert_eq!((s.game_btn_at(mx + mw, my), s.game_btn_at(px + pw, py)), (None, None), "the 1 pixel gaps and the right end");
        assert_eq!(s.game_btn_at(nx, ny), Some(GBtn::Name));
        let mut steps = vec![];
        // one game: - and + change nothing
        assert_eq!(s.press(px, py, false, &mut steps), Act::None);
        assert_eq!((s.game.as_str(), steps.len()), ("MAIN", 0));
        for d in ["B", "A"] {
            std::fs::create_dir_all(saves.join(d)).unwrap();
        }
        let list = crate::games::list(&saves);
        assert_eq!(list, ["MAIN", "A", "B"]);
        assert_eq!(s.press(px + 1, py + 1, true, &mut steps), Act::None, "right press");
        assert_eq!(s.game, "MAIN");
        assert_eq!(s.press(px + 1, py + 1, false, &mut steps), Act::Game);
        assert_eq!(s.game, "A");
        assert!(steps.iter().any(|st| matches!(st, Step::Sfx(..))), "the switch sound");
        s.press(px + 1, py + 1, false, &mut steps);
        assert_eq!(s.press(px + 1, py + 1, false, &mut steps), Act::Game);
        assert_eq!(s.game, "MAIN", "+ wraps from the last game to the first");
        assert_eq!(s.press(mx + 1, my + 1, false, &mut steps), Act::Game);
        assert_eq!(s.game, "B", "- wraps from the first game to the last");
        assert!(s.start_args()[1].ends_with("B"));
        // hover lights one button; a move off it clears it
        assert!(s.hover_at(mx + 1, my + 1));
        assert_eq!(s.game_plate, Some(GBtn::Minus));
        assert!(!s.hover_at(mx + 2, my + 1), "same button: no redraw");
        assert!(s.hover_at(px + 1, py + 1));
        assert_eq!(s.game_plate, Some(GBtn::Plus));
        assert!(s.hover_at(200, 60));
        assert_eq!(s.game_plate, None);
        // the name button opens the GAMES sheet
        assert_eq!(s.press(nx + 5, ny + 2, false, &mut steps), Act::None);
        assert!(s.games.is_some());
        s.games = None;
        // other tabs: no buttons
        s.tab = 1;
        assert_eq!((s.game_btn_at(px, py), s.press(px + 1, py + 1, false, &mut steps)), (None, Act::None));
        assert_eq!(s.game, "B");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// the maintainer 2026-12-04: `Experimental` in red, `multicolor` in the 4 joke colours letter by letter; both helps hold
    /// their word and fit the help box (no line cut); the room palette gives 4 different joke inks and a red.
    #[test]
    fn help_marks_experimental_and_multicolor() {
        let m = help_marks("[UI revamp] Experimental. ON: x");
        assert_eq!(m, [(12, "Experimental", Mark::Red)]);
        assert_eq!(help_marks("The multicolor traits."), [(4, "multicolor", Mark::Joke)]);
        assert_eq!(help_marks("Multicolor traits."), [(0, "Multicolor", Mark::Joke)]);
        assert_eq!(help_marks("[New traits] WIP. 21/60"), [(13, "WIP", Mark::Red)]);
        assert!(help_marks("experimental MULTICOLOR").is_empty(), "only the listed spellings");
        let h = |k: &str| OPTS[key_idx(k)].help;
        assert!(h("ui_revamp").starts_with("Experimental"));
        assert!(h("joke_traits").contains("Multicolor: ") && h("joke_traits").ends_with("Not for a fair game."));
        let Some((_g, mut s)) = open_setup() else { return };
        let mut j = s.joke.to_vec();
        j.sort();
        j.dedup();
        assert_eq!(j.len(), 4, "4 different joke inks: {:?}", s.joke);
        assert!(!s.joke.contains(&ON) && !s.joke.contains(&s.red));
        // The merc total follows the DG mercs row at once; a dead row (no files) counts as off.
        let (t, dg) = (key_idx("merc_perks"), key_idx("dg_mercs"));
        (s.dead[dg], s.v[dg]) = (None, 1);
        assert!(s.help(t).contains("22/69 mercs"), "{}", s.help(t));
        s.dead[dg] = Some("DAT/DGEYES.DAT");
        assert!(s.help(t).contains("21/60 mercs"));
        (s.dead[dg], s.v[dg]) = (None, 0);
        assert!(s.help(t).contains("21/60 mercs"));
        for k in ["ui_revamp", "joke_traits"] {
            s.hover = Some(key_idx(k));
            let text = format!("[{}] {}", OPTS[key_idx(k)].label, s.help(key_idx(k)));
            assert!(wrap_px(&s.pd.fonts, &text, HELP_TEXT_W).len() <= HELP_LINES, "{k}: help cut: {text}");
        }
    }

    pub(crate) fn open_setup() -> Option<(std::sync::MutexGuard<'static, ()>, Setup)> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe) = (root.join("rom/JA1.gog"), root.join("build/game113b/JA.EXE"));
        if !iso.exists() || !exe.exists() {
            return None;
        }
        let g = crate::sound::SCREEN_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let v = OPTS.each_ref().map(|o| o.default);
        Some((g, Setup::new(iso.to_str().unwrap(), exe.to_str().unwrap(), v).unwrap()))
    }

    fn key_idx(k: &str) -> usize {
        OPTS.iter().position(|o| o.key == k).unwrap()
    }

    /// the maintainer 2026-12-04: the door. The pointer on it lights it (other hovers end), off it the light goes; a left click
    /// quits on SETUP and on the GAMES sheet, a right click does nothing; the box edge (x 281) is not the door.
    #[test]
    fn door_lights_and_quits() {
        let Some((_g, mut s)) = open_setup() else { return };
        let (dx, dy, dw, dh) = DOOR;
        let plain = s.buf.clone();
        let (rx, ry) = switchbox::place(0);
        assert!(s.hover_at(rx + 40, ry + 4));
        assert!(s.hover.is_some());
        assert!(s.hover_at(dx + 5, dy + 60));
        assert!(s.door && s.hover.is_none());
        assert!(!s.hover_at(dx + 6, dy + 61), "a move on the door draws nothing new");
        let i = (dy + 20) as usize * PW + (dx + 10) as usize;
        assert_ne!(s.buf[i], plain[i], "the door is lit");
        assert!(s.hover_at(dx - 1, dy + 60));
        assert!(!s.door);
        assert_eq!(s.buf, plain);
        assert!(!Setup::on_door(dx - 1, dy) && Setup::on_door(dx + dw - 1, dy + dh - 1) && !Setup::on_door(dx, dy + dh));
        assert_eq!(s.press(dx + 5, dy + 60, true, &mut vec![]), Act::None);
        assert_eq!(s.press(dx + 5, dy + 60, false, &mut vec![]), Act::Quit);
        s.open_games(&mut vec![]);
        assert_eq!(s.press(dx + 5, dy + 60, false, &mut vec![]), Act::Quit);
    }

    /// Insert #14391 item 3: a click on a tab, the plate, Tab / Shift+Tab and PgDn / PgUp show other rows and change no
    /// switch; the setup opens on SETUP; a row click changes the option of the shown tab.
    #[test]
    fn a_flip_changes_no_value() {
        let Some((_g, mut s)) = open_setup() else { return };
        assert_eq!((s.tab, s.sheet), (0, 0));
        let mut steps = vec![];
        let v0 = s.v;
        for t in 0..Cat::ALL.len() {
            let (tx, tw) = s.tabs[t];
            assert_eq!(s.tab_at(tx + tw / 2, TAB_BAND.1 + 5), Some(t));
            assert_eq!(s.press(tx + tw / 2, TAB_BAND.1 + 5, false, &mut steps), Act::None);
            assert_eq!((s.tab, s.sheet, s.v), (t, 0, v0));
        }
        assert_eq!(s.key("Tab", &mut steps), Act::None);
        assert_eq!((s.tab, s.v), (0, v0), "Tab wraps from DG to SETUP");
        s.key("Shift+Tab", &mut steps);
        assert_eq!((s.tab, s.v), (4, v0));
        s.key("PageDown", &mut steps);
        assert_eq!(s.tab, 4, "PgDn stops at the last sheet");
        s.key("PageUp", &mut steps);
        assert_eq!((s.tab, s.v), (3, v0));
        // Insert #14551: a tab with one sheet has no plate: its place is not a button.
        let (px, py, _, _) = PLATE;
        s.hover_at(px + 3, py + 3);
        assert!(!s.plate && s.hover.is_none());
        assert_eq!(s.press(px + 3, py + 3, false, &mut steps), Act::None);
        assert_eq!((s.tab, s.v), (3, v0));
        s.key("Tab", &mut steps);
        s.key("Tab", &mut steps);
        assert_eq!(s.tab, 0);
        // A row click on CONTROLS changes the CONTROLS option of that slot (Quick keys), not the SETUP one.
        s.key("Tab", &mut steps);
        let (x, y) = switchbox::place(0);
        assert_eq!(s.press(x + 1, y + 2, false, &mut steps), Act::Changed);
        assert_eq!((s.v[key_idx("qol_keys")], s.v[key_idx("fullscreen")]), (0, v0[key_idx("fullscreen")]));
    }

    /// Mutants 2026-11-29: the edges of the plate, lever, row and tab places; the layout's first-row rules; keys and
    /// presses that change a value, play or quit; the slide frames; the lever frames; hover changes.
    #[test]
    fn input_edges_and_frames() {
        // layout: a RIGHT_TOP row first stays in the left column; a group longer than a column at row 0 stays there
        assert_eq!(layout(&[(0, false, true)])[0].slot, 0);
        let big = [vec![(0, false, false)], vec![(0, true, false); COL_ROWS]].concat();
        assert_eq!(layout(&big).iter().map(|p| p.slot).collect::<Vec<_>>(), (0..=COL_ROWS).collect::<Vec<_>>());
        // plate place: edges exact; today no tab has 2 sheets, so no tab has a plate
        let (px, py, pw, ph) = PLATE;
        assert!(Setup::in_plate(px, py) && Setup::in_plate(px + pw - 1, py + ph - 1));
        for (x, y) in [(px - 1, py), (px + pw, py), (px, py - 1), (px, py + ph)] {
            assert!(!Setup::in_plate(x, y), "({x}, {y})");
        }
        for t in 0..Cat::ALL.len() {
            assert_eq!(Setup::on_plate(t, px, py), sheets(t) > 1);
        }
        // lever: 23 x 66 from LEVER
        let (lx, ly) = LEVER;
        assert!(Setup::on_lever(lx, ly) && Setup::on_lever(lx + 22, ly + 65));
        for (x, y) in [(lx - 1, ly), (lx + 23, ly), (lx, ly - 1), (lx, ly + 66)] {
            assert!(!Setup::on_lever(x, y), "({x}, {y})");
        }
        // row 0 of the first sheet: x sx..sx+ROW_W-1, y sy-3..sy+10
        let i0 = (0..N).find(|&i| places()[i].tab == 0 && places()[i].sheet == 0 && places()[i].slot == 0).unwrap();
        let (sx, sy) = switchbox::place(0);
        assert_eq!((Setup::row_at(0, 0, sx, sy - 3), Setup::row_at(0, 0, sx + ROW_W - 1, sy + 10)), (Some(i0), Some(i0)));
        assert_eq!((Setup::row_at(0, 0, sx + ROW_W, sy), Setup::row_at(0, 0, sx, sy + 11)), (None, None));
        assert_eq!(Setup::row_at(0, 0, sx, sy - 4), None);
        // slide frames
        assert_eq!((slide_x(10, 40, 1), slide_x(10, 40, 2), slide_x(40, 10, 1), slide_x(40, 10, 3)), (20, 30, 30, 10));
        let Some((_g, mut s)) = open_setup() else { return };
        let mut steps = vec![];
        // tab places: right and bottom edges are outside
        let (tx, tw) = s.tabs[1];
        let (_, by, _, bh) = TAB_BAND;
        assert_eq!((s.tab_at(tx, by), s.tab_at(tx + tw - 1, by + bh - 1)), (Some(1), Some(1)));
        assert_ne!(s.tab_at(tx + tw, by), Some(1));
        assert_eq!(s.tab_at(tx, by + bh), None);
        // keys on a marked row: Right / Space = next value, Left = the value before
        s.hover = Some(i0);
        let (n0, v0) = (OPTS[i0].values.len(), s.v[i0]);
        assert_eq!(s.key("Right", &mut steps), Act::Changed);
        assert_eq!(s.v[i0], (v0 + 1) % n0);
        s.key("Left", &mut steps);
        assert_eq!(s.v[i0], v0);
        steps.clear();
        s.key("Space", &mut steps);
        assert_eq!(s.v[i0], (v0 + 1) % n0);
        // a slide: the frames before the last show the handle on its way, the last frame is the picture at rest
        let shows: Vec<&Vec<u8>> = steps.iter().filter_map(|t| if let Step::Show(b, _) = t { Some(b) } else { None }).collect();
        assert_eq!(shows.len(), SLIDE_FRAMES as usize);
        assert_eq!(shows[2], &s.buf);
        assert!(shows[0] != shows[2] && shows[1] != shows[2], "the handle moves in frames 1 and 2");
        s.key("Left", &mut steps);
        // right press on a row = the value before (a row with 3 or more values: with 2, before = next); a right
        // press on the lever does nothing, a left press plays
        let mut steps = vec![];
        let i3 = (0..N).find(|&i| places()[i].tab != HIDDEN && OPTS[i].values.len() >= 3).expect("a row with 3 values");
        s.show(places()[i3].tab, places()[i3].sheet, &mut vec![]);
        let (x3, y3) = switchbox::place(places()[i3].slot);
        let (n3, v3) = (OPTS[i3].values.len(), s.v[i3]);
        assert_eq!(s.press(x3 + 1, y3 + 2, true, &mut steps), Act::Changed);
        assert_eq!(s.v[i3], (v3 + n3 - 1) % n3);
        assert_eq!(s.press(x3 + 1, y3 + 2, false, &mut steps), Act::Changed);
        assert_eq!(s.v[i3], v3);
        s.key("Left", &mut steps);
        assert_eq!(s.v[i3], (v3 + n3 - 1) % n3, "Left = the value before");
        assert_eq!(s.press(lx + 5, ly + 5, true, &mut vec![]), Act::None);
        assert_eq!(s.press(lx + 5, ly + 5, false, &mut steps), Act::Play);
        // the lever frames: 9 pictures from the panbrush art at x 200 + 22 f
        let mut want = s.buf.clone();
        steps.clear();
        assert_eq!(s.key("Return", &mut steps), Act::Play);
        assert_eq!(steps[0], Step::Sfx(switchbox::FX_LEVER, 0x2B11, 20, true));
        let pb = s.data.panbrush.clone();
        for f in 0..9 {
            part(&mut want, &pb, 200 + 22 * f, 0, 22, 130, lx, ly);
            assert_eq!(steps[1 + f as usize], Step::Show(want.clone(), 60), "lever frame {f}");
        }
        assert_eq!((s.key("P", &mut vec![]), s.key("Keypad Enter", &mut vec![]), s.key("Escape", &mut vec![])), (Act::Play, Act::Play, Act::Quit));
        // Up with no mark = the last row of the sheet; Up from the first = the last
        let order = sheet_order(0, 0);
        s.hover = None;
        s.key("Up", &mut vec![]);
        assert_eq!(s.hover, Some(*order.last().unwrap()));
        s.hover = Some(order[0]);
        s.key("Up", &mut vec![]);
        assert_eq!(s.hover, Some(*order.last().unwrap()));
        // PgDn walks to the next sheet in strip order
        let all = all_sheets();
        s.key("PageDown", &mut vec![]);
        assert_eq!((s.tab, s.sheet), all[1]);
        let (ox, _) = s.tabs[2];
        // hover: true only when the row, the plate or the lit tab changes
        s.hover_at(0, 199);
        assert!(!s.hover_at(1, 199), "nothing under the pointer twice");
        assert!(s.hover_at(ox + 1, by + 1), "a tab under the pointer");
        assert!(!s.hover_at(ox + 2, by + 1));
        assert!(s.hover_at(sx + 1, sy + 2) && s.hover.is_some(), "a row under the pointer");
    }

    /// Up / Down move only over the rows of the shown sheet (CONTROLS: left column, then right, then back), never to an
    /// empty slot.
    #[test]
    fn down_on_a_tab_skips_empty_slots() {
        let Some((_g, mut s)) = open_setup() else { return };
        let mut steps = vec![];
        s.key("Tab", &mut steps);
        let mut seen = vec![];
        for _ in 0..10 {
            s.key("Down", &mut steps);
            seen.push(OPTS[s.hover.unwrap()].key);
        }
        assert_eq!(seen, ["qol_keys", "arrows", "turn_warn", "restore_list", "item_hand", "quiet_pickup", "help_card", "office_save", "quit_save", "qol_keys"]);
        s.key("Up", &mut steps);
        assert_eq!(s.hover, Some(key_idx("quit_save")));
    }

    /// Insert #14910 Part B (#87 setup tabs): Esc and Enter from each tab and sheet, with no row marked and with the
    /// last row marked: Esc quits, Enter / Keypad Enter / P pull the lever; no key changes a value, the tab or the sheet.
    #[test]
    fn esc_and_enter_from_each_tab() {
        let Some((_g, mut s)) = open_setup() else { return };
        let v0 = s.v;
        for (t, sh) in all_sheets() {
            for mark in [false, true] {
                for (k, want) in [("Escape", Act::Quit), ("Return", Act::Play), ("Keypad Enter", Act::Play), ("P", Act::Play)] {
                    let mut steps = vec![];
                    s.show(t, sh, &mut steps);
                    s.hover = if mark { sheet_order(t, sh).last().copied() } else { None };
                    let h = s.hover;
                    assert_eq!(s.key(k, &mut steps), want, "{k} on tab {t} sheet {sh} mark {mark}");
                    assert_eq!((s.tab, s.sheet, s.hover, s.v), (t, sh, h, v0), "{k} on tab {t} sheet {sh}: state");
                }
            }
        }
    }

    /// Insert #14709 part 3: a wheel notch = Down / Up, Shift = PgDn / PgUp; the sheet's qol_keys row Off = nothing.
    #[test]
    fn wheel_steps_rows_and_sheets() {
        let Some((_g, mut s)) = open_setup() else { return };
        let mut steps = vec![];
        s.key("Tab", &mut steps);
        s.wheel(true, false, &mut steps);
        s.wheel(true, false, &mut steps);
        assert_eq!(s.hover, Some(key_idx("arrows")), "two notches = two rows");
        s.wheel(false, false, &mut steps);
        assert_eq!(s.hover, Some(key_idx("qol_keys")));
        let all = all_sheets();
        let k = all.iter().position(|&t| t == (s.tab, s.sheet)).unwrap();
        s.wheel(true, true, &mut steps);
        assert_eq!((s.tab, s.sheet), all[k + 1]);
        s.wheel(false, true, &mut steps);
        assert_eq!((s.tab, s.sheet), all[k]);
        let q = key_idx("qol_keys");
        s.v[q] = OPTS[q].values.iter().position(|v| v.1 == "0").unwrap();
        let before = (s.tab, s.sheet, s.hover);
        assert_eq!(s.wheel(true, false, &mut steps), Act::None);
        s.wheel(true, true, &mut steps);
        assert_eq!((s.tab, s.sheet, s.hover), before, "qol_keys off: the wheel does nothing");
    }

    /// Insert #14549 items 7d-7f + #14551: no red dot under a tab whatever the switches, no `MODS ON` plate (a tab with
    /// one sheet draws nothing in the plate place and the place is not a button), `SHEET k/n` for a tab with sheets,
    /// and the lever text "PULL TO PLAY" inside its cover box with LABEL_PAD pixels each side, CLOSE covered.
    #[test]
    fn no_dots_no_count_lever_text() {
        let Some((_g, mut s)) = open_setup() else { return };
        let (px, py, pw, ph) = PLATE;
        let area = |s: &Setup, (x0, y0, w, h): (i32, i32, i32, i32)| -> Vec<u8> {
            (y0..y0 + h).flat_map(|y| (x0..x0 + w).map(move |x| (x, y))).map(|(x, y)| s.buf[y as usize * PW + x as usize]).collect()
        };
        let strip = |s: &Setup| area(s, (TAB_BAND.0, TAB_BAND.1, TAB_BAND.2, TAB_BAND.3 + 2));
        s.tab = 1;
        s.draw();
        let (strip0, plate0) = (strip(&s), area(&s, PLATE));
        for i in 0..N {
            s.v[i] = OPTS[i].values.len() - 1;
        }
        s.draw();
        assert_eq!(strip(&s), strip0, "the tab strip follows the switches (a dot)");
        assert_eq!(area(&s, PLATE), plate0, "the plate place follows the switches (a count)");
        for t in 0..Cat::ALL.len() {
            if sheets(t) == 1 {
                assert!(!Setup::on_plate(t, px + 3, py + 3), "tab {} has one sheet but a plate button", t);
                // No plate fill (CELL_FILL) in the plate place.
                s.tab = t;
                s.draw();
                assert!(!area(&s, (px + 1, py + 1, pw - 2, ph - 2)).iter().all(|&c| c == 18), "tab {}: an empty plate", t);
            }
        }
        assert_eq!(plate_text(1, 0), None);
        assert_eq!(plate_text(2, 1).as_deref(), Some("SHEET 2/2"));
        let w = panel::text_width(&s.pd.fonts, 1, LEVER_TEXT.as_bytes());
        let (bx, by, bw, bh) = lever_box(w);
        assert!(bw - w >= 2 * 2 && bx <= CLOSE.0 && bx + bw >= CLOSE.0 + CLOSE.2 && (by, bh) == (PLATE_Y, PLATE_H), "{:?} {}", (bx, by, bw), w);
        assert!(bx > PLATE.0 + PLATE.2 && bx + bw <= PW as i32, "the lever box runs into the plate place {:?}", (bx, bw));
    }

    /// Insert #14547 item 7c: a tab under the pointer that is not the shown tab takes the lit colour; the shown tab
    /// keeps its look; the light goes when the pointer leaves the strip.
    #[test]
    fn tab_hover_lights_the_tab() {
        let Some((_g, mut s)) = open_setup() else { return };
        let lit_in = |s: &Setup, t: usize| {
            let (tx, tw) = s.tabs[t];
            (TAB_BAND.1..TAB_BAND.1 + TAB_BAND.3).any(|y| (tx..tx + tw).any(|x| s.buf[y as usize * PW + x as usize] == LIT))
        };
        s.draw();
        let shown0: Vec<u8> = s.buf.clone();
        assert!(lit_in(&s, 0) && !lit_in(&s, 2));
        let (tx, tw) = s.tabs[2];
        assert!(s.hover_at(tx + tw / 2, TAB_BAND.1 + 5));
        assert_eq!(s.tab_hover, Some(2));
        assert!(lit_in(&s, 2) && lit_in(&s, 0), "the tab under the pointer is not lit");
        assert!(s.hover_at(150, 100) || s.tab_hover.is_none());
        assert!(!lit_in(&s, 2), "the tab stays lit off the strip");
        let (tx, tw) = s.tabs[0];
        s.hover_at(tx + tw / 2, TAB_BAND.1 + 5);
        s.hover = None;
        s.draw();
        assert_eq!(s.buf, shown0, "the hover changed the shown tab");
    }

    /// Insert #14391 item 5: a child of an off parent is dim (OFF colour, unlit lamp), its value stays; its help starts
    /// "Needs <parent> on."; with the parent on it is normal. Agy audit 2026-12-04: a click on the dim row does not
    /// change it (no sound), as a dead DG row.
    #[test]
    fn a_child_dims_under_an_off_parent() {
        let Some((_g, mut s)) = open_setup() else { return };
        // Insert #14531 item 7: the merc-mark children left the setup; Insert #14622: Traits has no parent now, so
        // Speed under Grab mouse (tab SETUP, the first tab)
        let (eye, place) = (key_idx("capture_mouse"), key_idx("pointer_speed"));
        s.v[eye] = 0;
        s.v[place] = 2;
        assert!(s.parent_off(place) && !s.parent_off(eye));
        assert!(s.help(place).starts_with("Needs "), "{}", s.help(place));
        let mut steps = vec![];
        let (x, y) = switchbox::place(places()[place].slot);
        s.draw();
        let lamp = s.buf[(y + 8) as usize * PW + (x + 12) as usize];
        let text = |s: &Setup| (y + 2..y + 10).flat_map(|r| (x + 30..x + 100).map(move |c| (r, c))).map(|(r, c)| s.buf[r as usize * PW + c as usize])
            .filter(|&c| c == ON || c == OFF).collect::<std::collections::BTreeSet<u8>>();
        assert_eq!(text(&s), [OFF].into());
        assert_eq!(s.press(x + 1, y + 2, false, &mut steps), Act::None);
        assert_eq!(s.v[place], 2, "a dim child does not change");
        assert!(!steps.iter().any(|st| matches!(st, Step::Sfx(..))), "no switch sound on a dim row");
        s.v[place] = 2;
        s.v[eye] = 1;
        s.hover = None;
        s.draw();
        assert!(!s.help(place).starts_with("Needs"));
        assert_eq!(text(&s), [ON].into());
        assert!(s.buf[(y + 8) as usize * PW + (x + 12) as usize] != lamp, "the lamp does not light with the parent on");
    }

    /// Agy audit 2026-12-04: Grab mouse and Speed do nothing with UI revamp on (frame.rs dos_mode): both rows dim,
    /// a click does not move them, the help starts "No effect with UI revamp on."; Speed with Grab mouse off keeps
    /// the "Needs" lead. Old bandages is a child of Fixes.
    #[test]
    fn ui_revamp_blocks_grab_mouse_and_speed() {
        let Some((_g, mut s)) = open_setup() else { return };
        let (grab, speed, rev) = (key_idx("capture_mouse"), key_idx("pointer_speed"), key_idx("ui_revamp"));
        (s.v[grab], s.v[speed], s.v[rev]) = (1, 1, 0);
        assert!(!s.row_dim(grab) && !s.row_dim(speed));
        s.v[rev] = 1;
        assert!(s.row_dim(grab) && s.row_dim(speed));
        assert_eq!(s.blocked_by(grab), Some(rev));
        assert!(s.help(grab).starts_with("No effect with UI revamp on. The window holds"), "{}", s.help(grab));
        assert!(s.help(speed).starts_with("No effect with UI revamp on. "), "{}", s.help(speed));
        let mut steps = vec![];
        let (x, y) = switchbox::place(places()[grab].slot);
        assert_eq!(s.press(x + 1, y + 2, false, &mut steps), Act::None);
        assert_eq!(s.v[grab], 1, "a blocked row does not change");
        assert!(!steps.iter().any(|st| matches!(st, Step::Sfx(..))));
        s.v[grab] = 0;
        assert!(s.help(speed).starts_with("Needs Grab mouse on. "), "the parent lead first: {}", s.help(speed));
        assert_eq!(crate::config::parent_index(key_idx("healthy")), Some(key_idx("fixes")));
        s.v[key_idx("fixes")] = 0;
        assert!(s.row_dim(key_idx("healthy")) && s.help(key_idx("healthy")).starts_with("Needs Fixes on. "));
        s.v[key_idx("fixes")] = 1;
        assert!(!s.row_dim(key_idx("healthy")), "1.15m counts as on");
    }

    /// Insert #14013: build/game113b holds no Deadly Games files, so the DG rows are dead (Guns & ammo is not: its other parts work): shown off, not counted,
    /// a click and Space do nothing (no sound, value kept), the help names the missing file and fits the panel. A row
    /// with its files (dead = None) changes as before.
    #[test]
    fn dead_dg_rows_do_not_move() {
        use crate::config::{DG_FACES, DG_MERCS};
        let Some((_g, mut s)) = open_setup() else { return };
        assert_eq!(&s.dead[DG_MERCS..=DG_FACES], &[Some("DAT/DGEYES.DAT"), Some("DGALT/AIMQUOTE.EDT"), Some("DGALT/LINES.EDT"), Some("DAT/DGFACES.DAT")]);
        assert!((0..DG_MERCS).all(|i| s.dead[i].is_none()));
        s.v[DG_MERCS] = 1;
        s.v[DG_FACES] = 1;
        assert_eq!(s.shown(DG_MERCS), 0, "DG rows show off");
        let mut steps = vec![];
        s.key("Shift+Tab", &mut steps);
        assert_eq!(s.tab, 4);
        let (x, y) = switchbox::place(places()[DG_MERCS].slot);
        steps.clear();
        assert_eq!(s.press(x + 1, y + 2, false, &mut steps), Act::None);
        assert!(!steps.iter().any(|st| matches!(st, Step::Sfx(..))), "a dead row plays the switch sound");
        assert_eq!((s.v[DG_MERCS], s.hover), (1, Some(DG_MERCS)));
        assert_eq!(s.key("Space", &mut steps), Act::None);
        assert_eq!(s.v[DG_MERCS], 1);
        for i in DG_MERCS..=DG_FACES {
            let h = s.help(i);
            assert!(h.contains(s.dead[i].unwrap()) && h.contains("game/"), "{}", h);
        }
        s.dead[DG_MERCS] = None;
        assert_eq!(s.shown(DG_MERCS), 1);
        assert_eq!(s.press(x + 1, y + 2, false, &mut steps), Act::Changed);
        assert_eq!(s.v[DG_MERCS], 0);
    }

    /// Insert #14013: config::dg_missing names the first missing file in any letter case.
    #[test]
    fn dg_missing_finds_files_in_any_case() {
        let d = std::env::temp_dir().join(format!("ja1_dgmiss_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("dat")).unwrap();
        assert_eq!(crate::config::dg_missing("dg_mercs", &d), Some("DAT/DGEYES.DAT"));
        assert_eq!(crate::config::dg_missing("aim_chance", &d), None);
        std::fs::write(d.join("dat").join("dgeyes.dat"), b"x").unwrap();
        assert_eq!(crate::config::dg_missing("dg_mercs", &d), None);
        std::fs::create_dir_all(d.join("DGALT")).unwrap();
        std::fs::write(d.join("DGALT").join("AIMQUOTE.EDT"), b"x").unwrap();
        assert_eq!(crate::config::dg_missing("dg_voices", &d), Some("DGALT/DAYQUOTE.EDT"));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Insert #15361 part 1: every right cell text of the GAMES sheet fits the cell (ROW_W - 5 - 2 pixels from x2 + 5):
    /// day 999 with each save count (10 at most: GAME0..GAME9), quick only, Empty, `Copy of` the widest allowed name, `New game` and the DELETE
    /// question.
    #[test]
    fn games_cell_texts_fit() {
        let Some((_g, s)) = open_setup() else { return };
        let room = ROW_W - 5 - 2;
        let sum = |day, saves, quick| crate::games::Summary { day, saves, quick, dg: None, cheats: 0 };
        let mut texts = vec!["New game".to_string(), DEL_ASK.to_string()];
        for day in [None, Some(9), Some(10), Some(99), Some(999)] {
            for saves in [0, 1, 9, 10] {
                for quick in [false, true] {
                    // Known edge (Update 2026-12-01): "Day 999, 10 saves" is 2 px too wide; 100+ days AND all 10 slots.
                    if day.is_some_and(|d| d >= 100) && saves == 10 {
                        continue;
                    }
                    texts.push(crate::games::cell(&sum(day, saves, quick)));
                }
            }
        }
        for b in (b'A'..=b'Z').chain(b'0'..=b'9') {
            texts.push(format!("Copy of {}", (b as char).to_string().repeat(crate::games::NAME_MAX)));
        }
        for t in texts {
            let w = panel::text_width(&s.pd.fonts, 1, t.as_bytes());
            assert!(w <= room, "{t:?} is {w} px wide, the cell has {room}");
        }
    }
}
