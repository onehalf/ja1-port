//! #82 help card (Insert #14228; switch `help_card`, default on; not 1.13b): key H in the tactical normal view opens a
//! card over the map view (48, 14, 224 x 168) with the keys and the mouse of the tactical screen; the rows of a mod or
//! switch show only while it is on. 1.13b has no help screen (the keys are on rom/quickrefcard.pdf pages 7..10) and its
//! TacticalKeyHandler 0x13490 has no arm for plain H (jump table 0x13328, entry 0x13444 = the tail 0x1409B).
//! Front-end state only: the game loop does not run while the card shows (the clock stands still), no world byte, no
//! random number. The rows come from one table (`ROWS`); a unit test checks each against docs/help/keys.tsv.

use crate::panel::{self, Painter};

/// The card = the map view of the large panel.
pub const X: i32 = 48;
pub const Y: i32 = 14;
pub const W: i32 = 224;
pub const H: i32 = 168;

/// #82 mock colours: key yellow, text tan, labels, dim, mod keys white, the baked shadow.
const YEL: u8 = 237;
const TAN: u8 = 41;
const LABEL: u8 = 181;
const DIM: u8 = 7;
const WHITE: u8 = 0xFF;
const SHAD: u8 = 8;
/// Row step.
const ROW: i32 = 9;

/// Insert #14228 todo 1: `help_card` (JA1_HELP_CARD; setup page 1 slot 16, default on). Off = no change at all.
pub fn help_card_on() -> bool {
    crate::config::on(crate::config::HELP_CARD)
}

/// The switches that show rows (front-end switches; read once at start).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Switches {
    pub qol_keys: bool,
    pub aim_chance: bool,
    pub stat_tips: bool,
    pub spotted_eye: bool,
    pub hold_hint: bool,
    pub item_ping: bool,
    pub enemy_row: bool,
    /// #123 burst (Insert #16242 part 4): key B with an Uzi in the hand.
    pub burst: bool,
    /// #98 ui_revamp (Insert #15468): PgUp / PgDn zoom the map instead of the 1.13b view modes.
    pub ui_revamp: bool,
}

impl Switches {
    pub fn live() -> Switches {
        Switches {
            qol_keys: crate::cursor::qol_keys_on(),
            aim_chance: crate::cursor::aim_chance_on(),
            stat_tips: crate::screen::stat_tips_on(),
            spotted_eye: panel::spotted_eye_on(),
            hold_hint: crate::holdhint::hint_on(),
            item_ping: crate::cursor::item_ping_on(),
            enemy_row: crate::enemyrow::on(),
            burst: ja1logic::guns::bursts_on(),
            ui_revamp: crate::uirevamp::on(),
        }
    }
}

/// Which switch shows a row: None = a 1.13b row (always).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Need {
    Always,
    QolKeys,
    SpottedEye,
    HoldHint,
    ItemPing,
    EnemyRow,
    Burst,
    /// A 1.13b row that ui_revamp replaces (shown among the 1.13b rows while the mod is off).
    Old113,
    /// The ui_revamp row that replaces it (a mod row).
    UiRevamp,
}

impl Need {
    fn on(self, s: &Switches) -> bool {
        match self {
            Need::Always => true,
            Need::QolKeys => s.qol_keys,
            Need::SpottedEye => s.spotted_eye,
            Need::HoldHint => s.hold_hint,
            Need::ItemPing => s.item_ping,
            Need::EnemyRow => s.enemy_row,
            Need::Burst => s.burst,
            Need::Old113 => !s.ui_revamp,
            Need::UiRevamp => s.ui_revamp,
        }
    }
}

/// One card row: page, column (0 left, 1 right), the key words, the effect words, the switch that shows it, and the
/// keys.tsv key cells (Tactical rows) that it sums up.
pub struct Row {
    pub page: usize,
    pub col: u8,
    pub key: &'static str,
    pub words: &'static str,
    pub need: Need,
    pub tsv: &'static [&'static str],
}

const fn r(page: usize, col: u8, key: &'static str, words: &'static str, need: Need, tsv: &'static [&'static str]) -> Row {
    Row { page, col, key, words, need, tsv }
}

/// The pages (tab names).
pub const PAGES: [&str; 4] = ["KEYS", "MOUSE", "MERCS", "MODS"];
/// #107 Insert #15255 slice 1 step 5: the LOG tab after MODS (mocks 5 / 6), only while the mod `event_log` is on.
pub const LOG: usize = 4;
pub const LOG_TAB: &str = "LOG";

/// The tab names now: PAGES, then LOG while `event_log` is on.
pub fn page_names() -> Vec<&'static str> {
    page_names_if(crate::eventlog::on())
}

fn page_names_if(log: bool) -> Vec<&'static str> {
    let mut v = PAGES.to_vec();
    if log {
        v.push(LOG_TAB);
    }
    v
}

/// The name of page `page` (the stderr lines).
pub fn page_name(page: usize) -> &'static str {
    if page == LOG { LOG_TAB } else { PAGES.get(page).copied().unwrap_or("?") }
}

/// The LOG tab rows (row r): the label, and where its switch lives (`LogSw`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LogSw {
    /// eventlog::SWITCHES index.
    Filter(usize),
    /// The live switch log_window (key J).
    Window,
    /// Insert #15332 part 4b: how far back the window reads (eventlog::span, ja1.cfg `log_span`).
    Span,
}
pub const LOG_ROWS: [(&str, LogSw); 14] = [
    ("FIGHT", LogSw::Filter(0)), ("SHOTS", LogSw::Filter(1)), ("ROLLS", LogSw::Filter(2)), ("SPEECH", LogSw::Filter(3)),
    ("MESSAGES", LogSw::Filter(4)), ("LOG WINDOW", LogSw::Window), ("DEBUG", LogSw::Filter(5)), ("SPAN", LogSw::Span),
    ("WALK", LogSw::Filter(6)), ("SIGHT", LogSw::Filter(7)), ("AP", LogSw::Filter(8)), ("HP", LogSw::Filter(9)),
    ("ITEMS", LogSw::Filter(10)), ("AI", LogSw::Filter(11)),
];
/// The section heads (column, line, word): SHOW, WINDOW, and DEBUG while the DEBUG switch is on.
const LOG_HEADS: [(usize, usize, &str); 3] = [(0, 0, "SHOW"), (1, 0, "WINDOW"), (1, 4, "DEBUG")];

/// The place (column, line) of LOG row r; the DEBUG rows only with `debug` on (mock 6).
fn log_place(r: usize, debug: bool) -> Option<(usize, usize)> {
    match r {
        0..=4 => Some((0, 1 + r)),
        5..=7 => Some((1, r - 4)),
        8..=13 if debug => Some((1, r - 3)),
        _ => None,
    }
}

/// The LOG rows shown now, in Up / Down order.
pub fn log_rows(debug: bool) -> Vec<usize> {
    (0..LOG_ROWS.len()).filter(|&r| log_place(r, debug).is_some()).collect()
}

/// The LOG row under screen pixel (x, y).
pub fn log_at(debug: bool, x: i32, y: i32) -> Option<usize> {
    log_rows(debug).into_iter().find(|&r| {
        let (c, l) = log_place(r, debug).expect("a shown row");
        let (x0, y0, x1, y1) = line_rect(c, l);
        x >= x0 && x <= x1 && y >= y0 && y <= y1
    })
}

/// The value of LOG row r now (SPAN: true).
pub fn log_value(r: usize) -> bool {
    match LOG_ROWS[r].1 {
        LogSw::Filter(i) => crate::eventlog::filter().get(i),
        LogSw::Window => crate::eventlog::shown(),
        LogSw::Span => true,
    }
}

/// The value word of LOG row r now: ON / OFF, SPAN = TURN / SECTOR / DAY / ALL.
pub fn log_word(r: usize) -> String {
    match LOG_ROWS[r].1 {
        LogSw::Span => crate::eventlog::span().word().to_ascii_uppercase(),
        _ => (if log_value(r) { "ON" } else { "OFF" }).to_string(),
    }
}

/// The span after `s` on the SPAN row (TURN, SECTOR, DAY, ALL, then TURN again).
pub fn next_span(s: crate::eventlog::Span) -> crate::eventlog::Span {
    let e = crate::eventlog::Span::EACH;
    e[(e.iter().position(|&x| x == s).unwrap_or(0) + 1) % e.len()]
}

/// Flips LOG row r (the ja1.cfg line is written); the stderr line.
pub fn log_flip(r: usize) -> String {
    match LOG_ROWS[r].1 {
        LogSw::Filter(i) => {
            let (now, w) = crate::eventlog::flip(i);
            format!("help card log {} {}{}", LOG_ROWS[r].0, if now { "on" } else { "off" },
                    if w.is_err() { " (config not written)" } else { "" })
        }
        LogSw::Window => format!("help card log {}", crate::eventlog::toggle_key()),
        LogSw::Span => {
            let s = next_span(crate::eventlog::span());
            let w = crate::eventlog::set_span(s);
            format!("help card log SPAN {}{}", s.word(), if w.is_err() { " (config not written)" } else { "" })
        }
    }
}

fn draw_log(p: &mut Painter, sel: Option<usize>, hover: Option<usize>) {
    let debug = crate::eventlog::filter().debug;
    for &(c, l, word) in LOG_HEADS.iter().filter(|h| h.2 != "DEBUG" || debug) {
        let (x0, y0, x1, _) = line_rect(c, l);
        hline(p, y0 + 4, x0, x0 + 3);
        let xe = mod_text(p, word, x0 + 6, y0 + 2, DIM, 0);
        hline(p, y0 + 4, xe + 2, x1);
    }
    for r in log_rows(debug) {
        let (c, l) = log_place(r, debug).expect("a shown row");
        let (x0, y0, _, _) = line_rect(c, l);
        let lit = hover == Some(r) || sel == Some(r);
        mod_text(p, LOG_ROWS[r].0, x0, y0 + 2, if lit { YEL } else { TAN }, SHAD);
        let on = log_value(r);
        mod_text(p, &log_word(r), x0 + 60, y0 + 2, if on { YEL } else { LABEL }, SHAD);
    }
}

/// The MODS page (Insert #14391 item 8): the live switches only (`Opt::live`, the ones a click flips while the game
/// runs), under their setup tab names, in the setup screen's row order; 2 columns of 10 lines per sheet; the hint line
/// ended with MORE IN SETUP (gone: Insert #15177). Insert #14397 todo 2.4: no dim setup-only rows.
pub const MODS: usize = 3;
/// The MERCS page (Insert #14228 todo 3).
pub const MERCS: usize = 2;
/// Insert #14634 todo 2: lines per MODS column = as many 9 px lines (ROW) as end at or above y 142 (the help well of
/// Insert #14629 starts at y 144).
const MOD_LAST_Y: i32 = WELL_Y - 2;
const MOD_ROWS: usize = ((MOD_LAST_Y - (Y + 19) + 1) / ROW) as usize;
const MOD_COL_W: i32 = 108;

/// The MODS page keys: the live options of config::OPTS in table (= setup row) order.
/// Insert #15806 part 3: in group order (`Group::rank`), table order inside a group.
pub fn mod_keys() -> Vec<&'static str> {
    let mut v: Vec<&crate::config::Opt> =
        crate::config::OPTS.iter().filter(|o| o.live && !o.not_on_mods() && !setup_parent_off(o)).collect();
    v.sort_by_key(|o| group_of(o).rank());
    v.into_iter().map(|o| o.key).collect()
}

/// Agy audit 2026-12-04: a child row whose parent is setup-only (not live) and off for this run: hidden on MODS (the
/// player cannot turn the parent on here, so the row would stay dim the whole run).
fn setup_parent_off(o: &crate::config::Opt) -> bool {
    o.parent.and_then(|pk| crate::config::OPTS.iter().find(|q| q.key == pk)).is_some_and(|q| !q.live && value_now(q) == 0)
}

/// Insert #15806 part 3: a MODS group: a setup tab, or UI REVAMP (EXPERIMENTAL) for the MODS rows whose parent is
/// ui_revamp (that head is their parent: no child mark).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Tab(crate::config::Cat),
    /// The card and box rows of the setup tab DISPLAY (INFO_KEYS): one group of all its live rows is longer than a column.
    Info,
    UiRevamp,
}

impl Group {
    /// The head word of the group.
    pub fn name(self) -> &'static str {
        match self {
            Group::Tab(crate::config::Cat::Display) => "VIEW",
            Group::Tab(c) => c.name(),
            Group::Info => "INFO",
            Group::UiRevamp => "UI REVAMP (EXPERIMENTAL)",
        }
    }

    /// The order of the groups on the page: the tabs in strip order, then UI REVAMP (sheet 2).
    fn rank(self) -> usize {
        match self {
            Group::Tab(c) => 2 * c as usize,
            Group::Info => 2 * crate::config::Cat::Display as usize + 1,
            Group::UiRevamp => 2 * crate::config::Cat::ALL.len(),
        }
    }
}

/// The live rows of the group INFO.
pub const INFO_KEYS: [&str; 5] = ["stat_tips", "stat_progress", "item_stats", "short_text", "item_voice"];

/// The MODS group of option `o`.
pub fn group_of(o: &crate::config::Opt) -> Group {
    if o.parent == Some("ui_revamp") {
        Group::UiRevamp
    } else if INFO_KEYS.contains(&o.key) {
        Group::Info
    } else {
        Group::Tab(o.cat)
    }
}

/// One MODS line: a group head or row k (index into `mod_keys`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Line {
    Head(Group),
    Row(usize),
}

/// A MODS line's place: sheet, column (0 / 1), line in the column.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub sheet: usize,
    pub col: usize,
    pub line: usize,
    pub what: Line,
}

/// The MODS layout of rows `items` (group, child?) in order: a head before each group's rows. Insert #14634 todo 1:
/// when whole groups fit the 2 columns of one sheet (an empty line between 2 groups in one column), they go there: the
/// split with the shortest longer column, the first group in the left column, table order inside a column (the
/// reading order may differ from the table order). Insert #15806 part 3: else each sheet takes the most groups (in
/// order) that fit it that way. A group longer than a column: `mods_flow` (it splits groups over columns).
pub fn mods_layout(items: &[(Group, bool)]) -> Vec<Place> {
    let starts: Vec<usize> = (0..items.len()).filter(|&i| i == 0 || items[i].0 != items[i - 1].0).collect();
    let tabs = starts.len();
    let span = |t: usize| starts[t]..starts.get(t + 1).copied().unwrap_or(items.len());
    if tabs == 0 || tabs >= 20 || (0..tabs).any(|t| 1 + span(t).len() > MOD_ROWS) {
        return mods_flow(items);
    }
    // groups t0..t1 on one sheet: the column mask (bit = group in the left column) with the shortest longer column
    let pack = |t0: usize, t1: usize| -> Option<u32> {
        let n = t1 - t0;
        let lines = |mask: u32| -> usize {
            let ts: Vec<usize> = (0..n).filter(|&t| mask >> t & 1 == 1).collect();
            ts.iter().map(|&t| 1 + span(t0 + t).len()).sum::<usize>() + ts.len().saturating_sub(1)
        };
        let full = (1u32 << n) - 1;
        (1..=full).filter(|m| m & 1 == 1)
            .filter(|&m| lines(m) <= MOD_ROWS && lines(full & !m) <= MOD_ROWS)
            .min_by_key(|&m| lines(m).max(lines(full & !m)))
    };
    let mut out = Vec::new();
    let (mut t0, mut sheet) = (0, 0);
    while t0 < tabs {
        let (t1, m) = (t0 + 1..=tabs).rev().find_map(|t1| pack(t0, t1).map(|m| (t1, m))).expect("one group fits a sheet");
        for col in 0..2 {
            let mut line = 0;
            for t in (t0..t1).filter(|&t| (m >> (t - t0) & 1 == 1) == (col == 0)) {
                if line > 0 {
                    line += 1;
                }
                out.push(Place { sheet, col, line, what: Line::Head(items[starts[t]].0) });
                line += 1;
                for i in span(t) {
                    out.push(Place { sheet, col, line, what: Line::Row(i) });
                    line += 1;
                }
            }
        }
        (t0, sheet) = (t1, sheet + 1);
    }
    out
}

/// The flow layout of `mods_layout` (more than one sheet).
fn mods_flow(items: &[(Group, bool)]) -> Vec<Place> {
    let mut out = Vec::new();
    let (mut sheet, mut col, mut line) = (0usize, 0usize, 0usize);
    let next = |sheet: &mut usize, col: &mut usize, line: &mut usize| {
        *line = 0;
        *col += 1;
        if *col == 2 {
            (*col, *sheet) = (0, *sheet + 1);
        }
    };
    let mut i = 0;
    while i < items.len() {
        let cat = items[i].0;
        let end = (i..items.len()).find(|&j| items[j].0 != cat).unwrap_or(items.len());
        if line > 0 && line + 1 + (end - i) > MOD_ROWS {
            next(&mut sheet, &mut col, &mut line);
        }
        out.push(Place { sheet, col, line, what: Line::Head(cat) });
        line += 1;
        let mut j = i;
        while j < end {
            // a parent and its children stay in one column
            let unit = 1 + (j + 1..end).take_while(|&c| items[c].1).count();
            if line + unit > MOD_ROWS && line > 0 {
                next(&mut sheet, &mut col, &mut line);
            }
            for k in j..j + unit {
                out.push(Place { sheet, col, line, what: Line::Row(k) });
                line += 1;
            }
            j += unit;
        }
        i = end;
    }
    out
}

/// The layout of the live switches (built once).
pub fn mods_places() -> &'static [Place] {
    static P: std::sync::OnceLock<Vec<Place>> = std::sync::OnceLock::new();
    P.get_or_init(|| places_of(&mod_keys()))
}

/// The MODS layout of row keys `keys` (unit tests give other key sets, e.g. UI revamp on).
/// Insert #15806 part 1: a row counts as a child only when its parent has a MODS row too.
fn places_of(keys: &[&str]) -> Vec<Place> {
    let opt = |k: &str| crate::config::OPTS.iter().find(|o| o.key == k).expect("a config key");
    let items: Vec<_> = keys.iter().map(|&k| (group_of(opt(k)), opt(k).parent.is_some_and(|pk| keys.contains(&pk)))).collect();
    mods_layout(&items)
}

/// Insert #15806 part 1: row k of the MODS page draws the child mark only when its parent's row is on the same sheet
/// (a parent with no MODS row, e.g. Seen marks or UI revamp, gives no mark: the row is no child of the row above it).
pub fn mod_child_mark(k: usize) -> bool {
    child_mark_in(&mod_keys(), mods_places(), k, mod_opt(k).parent)
}

fn child_mark_in(keys: &[&str], places: &[Place], k: usize, parent: Option<&str>) -> bool {
    let sheet = |r: usize| places.iter().find(|p| p.what == Line::Row(r)).map(|p| p.sheet);
    let Some(pi) = parent.and_then(|pk| keys.iter().position(|&x| x == pk)) else { return false };
    sheet(pi).is_some() && sheet(pi) == sheet(k)
}

/// The number of MODS sheets (the VOLUME group counts).
pub fn mods_sheets() -> usize {
    sheets_of(mods_places())
}

/// mods_sheets for a layout `places` (unit tests give other layouts).
fn sheets_of(places: &[Place]) -> usize {
    places.iter().map(|p| p.sheet + 1).max().unwrap_or(1).max(vol_head_of(places).0 + 1)
}

/// Insert #14638 + #14644 (#89 part 2): the VOLUME group under the switch rows: a head and the rows MUSIC and SOUND
/// (the OPT screen words; SOUND = the one digital master of 1.13b, effects and voices). Not switches: no switches.tsv
/// row, no setup row; the state is the game's own volume numbers (sound::volumes()).
pub const VOL_ROWS: usize = 2;
pub const VOL_NAMES: [&str; VOL_ROWS] = ["MUSIC", "SOUND"];
/// Level steps of a VOLUME gauge (the maintainer #89 c14640: 10 steps).
pub const VOL_STEPS: i32 = 10;

/// The VOLUME head's place (sheet, column, line): the first column of the first sheet (right column first) where an
/// empty line, the head and both rows fit under the last line used; else (Insert #15093 rule 8: the 15th switch row,
/// sector_intel) where the head and both rows fit right under it, as a tab head follows a tab; else line 0 of a new
/// sheet. The group never splits.
pub fn vol_head() -> (usize, usize, usize) {
    vol_head_of(mods_places())
}

/// vol_head for a layout `places` (unit tests give other layouts).
fn vol_head_of(places: &[Place]) -> (usize, usize, usize) {
    let sheets = places.iter().map(|p| p.sheet + 1).max().unwrap_or(1);
    for gap in [1, 0] {
        for sheet in 0..sheets {
            for col in [1, 0] {
                let used = places.iter().filter(|p| p.sheet == sheet && p.col == col).map(|p| p.line + 1).max().unwrap_or(0);
                let line = if used == 0 { 0 } else { used + gap };
                if line + 1 + VOL_ROWS <= MOD_ROWS {
                    return (sheet, col, line);
                }
            }
        }
    }
    (sheets, 0, 0)
}

/// The rows of the MODS page: the switch rows (0..n, n = mod_keys().len()), then the VOLUME rows (n..n + VOL_ROWS).
pub fn row_count() -> usize {
    mod_keys().len() + VOL_ROWS
}

/// The VOLUME row of MODS row k (0 = MUSIC, 1 = SOUND), or None for a switch row.
pub fn vol_row(k: usize) -> Option<usize> {
    k.checked_sub(mod_keys().len()).filter(|&j| j < VOL_ROWS)
}

/// The gauge track of a VOLUME row whose line starts at x0: x TX0..=TX1 (51 px, mock x 197..247 in the right column).
pub fn vol_track(x0: i32) -> (i32, i32) {
    (x0 + 36, x0 + 86)
}

/// The volume number of level k (0..VOL_STEPS) under the cap: round(cap * k / 10).
pub fn level_value(cap: i32, k: i32) -> i32 {
    (2 * cap * k + VOL_STEPS) / (2 * VOL_STEPS)
}

/// The level nearest to the volume number v (a key value between 2 levels goes to the nearer one).
pub fn nearest_level(cap: i32, v: i32) -> i32 {
    ((2 * VOL_STEPS * v + cap) / (2 * cap)).clamp(0, VOL_STEPS)
}

/// The level of a press or drag at screen x on a track (tx0, tx1): the nearest step, held to 0..VOL_STEPS.
pub fn level_at(tx0: i32, tx1: i32, x: i32) -> i32 {
    let w = tx1 - tx0;
    ((2 * VOL_STEPS * (x - tx0) + w) / (2 * w)).clamp(0, VOL_STEPS)
}

/// The volume number of VOLUME row j now (0 = music, 1 = sound).
pub fn vol_value(j: usize) -> i32 {
    let v = crate::sound::volumes();
    if j == 0 { v.music } else { v.sound }
}

fn line_rect(col: usize, line: usize) -> (i32, i32, i32, i32) {
    // Insert #14634 todo 2: the 9 px step of the other pages; rows touch (no gap, no overlap)
    let (x0, y0) = (X + 5 + col as i32 * MOD_COL_W, Y + 19 + line as i32 * ROW);
    (x0, y0, x0 + MOD_COL_W - 6, y0 + ROW - 1)
}

/// The sheet of MODS row k and its rectangle (x0, y0, x1, y1).
pub fn mod_rect(k: usize) -> (usize, (i32, i32, i32, i32)) {
    if let Some(j) = vol_row(k) {
        let (sheet, col, line) = vol_head();
        return (sheet, line_rect(col, line + 1 + j));
    }
    let p = mods_places().iter().find(|p| p.what == Line::Row(k)).expect("a MODS row");
    (p.sheet, line_rect(p.col, p.line))
}

/// The MODS row of sheet `sheet` under the screen pixel (x, y).
pub fn mod_at(sheet: usize, x: i32, y: i32) -> Option<usize> {
    (0..row_count()).find(|&k| {
        let (s, (x0, y0, x1, y1)) = mod_rect(k);
        s == sheet && x >= x0 && x <= x1 && y >= y0 && y <= y1
    })
}

/// The option (config::OPTS) of MODS row k.
pub fn mod_opt(k: usize) -> &'static crate::config::Opt {
    let key = mod_keys()[k];
    crate::config::OPTS.iter().find(|o| o.key == key).expect("a config key")
}

/// Insert #14733 part 4: the colour of a row's value word. Only an off / on lever shows its state by colour (YEL on,
/// LABEL off, as the setup screen's lamp rule, setup.rs); a row with named values (Select / Look, Show / Find / Off,
/// the fixes levels) draws every value in YEL. A dim row stays DIM.
fn value_colour(o: &crate::config::Opt, v: usize, dim: bool) -> u8 {
    if dim {
        DIM
    } else if !o.lever() || v != 0 {
        YEL
    } else {
        LABEL
    }
}

/// The value index of option `o` now: from the cached runtime/env value table (`config::val`).
pub fn value_now(o: &crate::config::Opt) -> usize {
    crate::config::val(crate::config::idx_rt(o.key)) as usize
}

/// The MERCS page (Insert #14228 todo 3, mock #82 c14222): the selected merc's slot as the game drew it (copied from
/// the frame under the card), the bar colours (rom/quickrefcard.pdf p.7), the face marks with what they mean
/// (panel.md "Drawing one slot": slot k = 7, frame colours 0xA2 / 0x16 by sneak +0x1A8, darken for a duty or no AP,
/// the dying tint under 15 hp, the AP number and its red under the reserve, the duty text, the first-aid icons), and
/// under MODS ON the Merc marks of this build (mod on only).
const MARK_ROWS: [(&str, &str); 9] = [
    ("GOLD PANEL", "SELECTED MERC"),
    ("BLUE FRAME", "MERC STILL MOVING"),
    ("YELLOW FRAME", "MERC SNEAKS"),
    ("DARK PORTRAIT", "NO AP LEFT, OR ON DUTY"),
    ("RED PORTRAIT", "DYING, HEALTH UNDER 15"),
    ("AP 7", "AP LEFT THIS TURN"),
    ("AP 7 RED", "BELOW RSV PTS"),
    ("REST", "DUTY NAME ON PORTRAIT"),
    ("CROSS", "FIRST AID"),
];
const BAR_ROWS: [(&str, &str); 5] = [("RED", "HEALTH"), ("", "YELLOW HURT"), ("", "PINK BANDAGED"), ("BLUE", "BREATH"),
    ("ORANGE", "AP")];
/// The switch view of a right click on a face (panel.md "The switch view"): 3 lines under BARS on the MERCS page
/// (Insert #14397 todo 2.3; Insert #15177: the footer is a line with no text on every page).
pub const MERCS_RIGHT: [&str; 3] = ["RIGHT CLICK", "FACE: MAX AIM,", "RSV PTS, MUTE"];

fn draw_mercs(p: &mut Painter, slot_pic: &Option<Vec<u8>>, s: &Switches) {
    let (ox, oy) = (X + 8, Y + 24);
    if let Some(pic) = slot_pic {
        for y in 0..42 {
            for x in 0..48 {
                p.put(ox + x, oy + y, pic[(y * 48 + x) as usize]);
            }
        }
        frame(p, ox - 1, oy - 1, ox + 48, oy + 42, DIM);
    } else {
        mod_text(p, "NO MERC", ox + 6, oy + 17, DIM, 0);
    }
    mod_text(p, "BARS", ox, oy + 48, YEL, SHAD);
    for (i, (c, t)) in BAR_ROWS.iter().enumerate() {
        let y = oy + 57 + 9 * i as i32;
        if !c.is_empty() {
            mod_text(p, c, ox, y, WHITE, SHAD);
        }
        mod_text(p, t, ox + if c.is_empty() { 4 } else { 28 }, y, TAN, SHAD);
    }
    for (i, t) in MERCS_RIGHT.iter().enumerate() {
        mod_text(p, t, ox, oy + 101 + 9 * i as i32, if i == 0 { YEL } else { TAN }, SHAD);
    }
    let x = X + 68;
    for (i, (k, t)) in MARK_ROWS.iter().enumerate() {
        let y = Y + 20 + 9 * i as i32;
        mod_text(p, k, x + 5, y, YEL, SHAD);
        mod_text(p, t, x + 61, y, TAN, SHAD);
    }
    if s.spotted_eye {
        let ym = Y + 20 + 9 * 9 + 2;
        hline(p, ym + 2, x, x + 3);
        mod_text(p, "MODS ON", x + 6, ym, DIM, 0);
        hline(p, ym + 2, x + 36, X + W - 4);
        for (i, &m) in panel::ALL_MARKS.iter().enumerate() {
            let (cx, cy) = (x + 5 + 70 * (i as i32 / 4), ym + 8 + 11 * (i as i32 % 4));
            panel::draw_mark(p, cx, cy, m);
            mod_text(p, panel::mark_word(m), cx + 11, cy + 2, TAN, SHAD);
        }
    }
}

/// The selected merc's slot (48 x 42 pixels) from the frame `buf` (320 wide), or None with no merc selected.
pub fn slot_pic(buf: &[u8], selected: u8) -> Option<Vec<u8>> {
    if selected > 7 {
        return None;
    }
    let (sx, sy) = panel::slot_origin(selected);
    Some((0..42).flat_map(|y| (0..48).map(move |x| ((sy + y) * 320 + sx + x) as usize)).map(|i| buf[i]).collect())
}

/// Insert #14362 todo 2: the words of row `r` now; the middle click row follows `middle_click`.
pub fn row_words(r: &Row) -> &'static str {
    if r.key == "MIDDLE ON FACE" && crate::cursor::middle_centre_only() {
        MIDDLE_CENTRE_WORDS
    } else {
        r.words
    }
}
const MIDDLE_CENTRE_WORDS: &str = "CENTER ON THE MERC";

/// The MODS hint line (the last line of the page).

fn draw_mods(p: &mut Painter, sel: Option<usize>, hover: Option<usize>, sheet: usize) {
    for pl in mods_places().iter().filter(|pl| pl.sheet == sheet) {
        let (x0, y0, x1, _) = line_rect(pl.col, pl.line);
        match pl.what {
            Line::Head(g) => {
                hline(p, y0 + 4, x0, x0 + 3);
                let xe = mod_text(p, g.name(), x0 + 6, y0 + 2, DIM, 0);
                hline(p, y0 + 4, xe + 2, x1);
            }
            Line::Row(k) => {
                let o = mod_opt(k);
                // a child row: the stub mark; dim while its parent is off (the setup screen's rule)
                let dim = o.parent.is_some_and(|pk| {
                    crate::config::OPTS.iter().find(|q| q.key == pk).is_some_and(|q| value_now(q) == 0)
                });
                let mut lx = x0;
                if mod_child_mark(k) {
                    for y in y0 + 1..=y0 + 5 {
                        p.put(x0 + 1, y, DIM);
                    }
                    hline(p, y0 + 5, x0 + 1, x0 + 4);
                    lx = x0 + 7;
                }
                let v = o.values[value_now(o).min(o.values.len() - 1)].2.to_ascii_uppercase();
                // Insert #14542 item 7b: the row under the pointer takes the lit look (the label in YEL, as a lit
                // tab; the setup screen lights the row label the same way).
                // Insert #14634 todo 3: the Up / Down mark takes the same lit label (no frame).
                let lit = hover == Some(k) || sel == Some(k);
                mod_text(p, &o.label.to_ascii_uppercase(), lx, y0 + 2, if lit { YEL } else if dim { DIM } else { TAN },
                         if dim && !lit { 0 } else { SHAD });
                let fg = value_colour(o, value_now(o), dim);
                mod_text(p, &v, x0 + 60, y0 + 2, fg, if dim { 0 } else { SHAD });
            }
        }
    }
    draw_volume(p, sel, hover, sheet);
    // Insert #14629 (mock B, #87 c14628): the row under the pointer (else the Up / Down mark) puts its help in a well
    // in the place of the hint line, at once, as the SETUP screen help; off a row the hint line comes back.
    match hover.or(sel) {
        Some(k) => {
            hline(p, WELL_Y, X + 5, X + W - 6 + 2);
            // Insert #14680: option words lit (YEL), one option per line when it fits
            for (j, l) in well_layout(mods_opt(k), &mods_help(k)).iter().take(WELL_LINES).enumerate() {
                let (mut x, y) = (X + 6, WELL_Y + 3 + 8 * j as i32);
                for (n, (w, lit)) in l.iter().enumerate() {
                    if n > 0 {
                        x = mod_text(p, " ", x, y, TAN, SHAD);
                    }
                    x = mod_text(p, &w.to_ascii_uppercase(), x, y, if *lit { YEL } else { TAN }, SHAD);
                }
            }
        }
        // Insert #15177: no hint row under the list (the old "CLICK OR ENTER: SWITCH" / "MORE IN SETUP").
        None => {}
    }
}

/// The gold gauge of the tactical screen's top right corner (Insert #14638 todo 2), palette indexes read from the
/// tileset 4 palette at the grab's colours: bevel dark 48 (73,60,24) top / left, light 42 (182,158,125) bottom / right,
/// the hole 6 (65,32,8, the gauge's own dark row), the fill 16..21 (231,199,77) .. (170,117,0) left to right.
const GAUGE_DARK: u8 = 48;
const GAUGE_LIGHT: u8 = 42;
const GAUGE_HOLE: u8 = 6;
const GAUGE_GOLD: [u8; 6] = [16, 17, 18, 19, 20, 21];

/// The VOLUME group of sheet `sheet`: the head, then per row the label (lit = YEL), the gauge (bevel YEL when lit, a
/// fill of number / cap with a top shine row, a 1 px dark cut at each 10 %) and the number right-aligned.
fn draw_volume(p: &mut Painter, sel: Option<usize>, hover: Option<usize>, sheet: usize) {
    let (s, col, line) = vol_head();
    if s != sheet {
        return;
    }
    let (x0, y0, x1, _) = line_rect(col, line);
    hline(p, y0 + 4, x0, x0 + 3);
    let xe = mod_text(p, "VOLUME", x0 + 6, y0 + 2, DIM, 0);
    hline(p, y0 + 4, xe + 2, x1);
    let cap = crate::sound::volume_cap();
    let n = mod_keys().len();
    for j in 0..VOL_ROWS {
        let (_, (x0, y0, x1, _)) = mod_rect(n + j);
        let lit = hover == Some(n + j) || sel == Some(n + j);
        mod_text(p, VOL_NAMES[j], x0, y0 + 2, if lit { YEL } else { TAN }, SHAD);
        let v = vol_value(j);
        draw_gauge(p, vol_track(x0), y0 + 1, v, cap, lit);
        let t = v.to_string();
        mod_text(p, &t, x1 + 1 - text_w(p, &t), y0 + 2, YEL, SHAD);
    }
}

/// One gauge: bevel rows y and y + 6 around the track (tx0, tx1), the hole y + 1 .. y + 5.
fn draw_gauge(p: &mut Painter, (tx0, tx1): (i32, i32), y: i32, v: i32, cap: i32, lit: bool) {
    let (dk, lt) = if lit { (YEL, YEL) } else { (GAUGE_DARK, GAUGE_LIGHT) };
    for x in tx0 - 1..=tx1 + 1 {
        p.put(x, y, dk);
        p.put(x, y + 6, lt);
    }
    for yy in y..y + 6 {
        p.put(tx0 - 1, yy, dk);
        p.put(tx1 + 1, yy, lt);
    }
    let w = tx1 - tx0 + 1;
    let fill = (2 * w * v.clamp(0, cap) + cap) / (2 * cap);
    for x in tx0..=tx1 {
        let c = if x < tx0 + fill { GAUGE_GOLD[((x - tx0) * 6 / w) as usize] } else { GAUGE_HOLE };
        for yy in y + 1..=y + 5 {
            p.put(x, yy, if yy == y + 1 && x < tx0 + fill { GAUGE_GOLD[0] } else { c });
        }
    }
    for s in 1..VOL_STEPS {
        let x = tx0 + ((tx1 - tx0) * s * 2 + VOL_STEPS) / (2 * VOL_STEPS);
        for yy in y + 1..=y + 5 {
            p.put(x, yy, GAUGE_DARK);
        }
    }
}

/// The help well: its DIM line at y 144 (x 53..266), up to 3 text lines at y 147 / 155 / 163, 53 characters each.
pub const WELL_Y: i32 = 144;
pub const WELL_CHARS: usize = 53;
pub const WELL_LINES: usize = 3;

/// The help of MODS row k: the SETUP screen help of its option (config::opt_help, one source), "Needs <parent> on."
/// first while the parent is off.
pub fn mods_help(k: usize) -> String {
    match vol_row(k) {
        Some(0) => return VOL_HELP[0].to_string(),
        Some(_) => return VOL_HELP[1].to_string(),
        None => {}
    }
    let key = mod_keys()[k];
    let i = crate::config::OPTS.iter().position(|o| o.key == key).expect("a config key");
    let off = crate::config::needs_index(i).is_some_and(|q| value_now(&crate::config::OPTS[q]) == 0);
    let dg = crate::config::OPTS.iter().find(|o| o.key == "dg_mercs").is_some_and(|o| value_now(o) == 1);
    crate::config::merc_total(crate::config::opt_help(i, off), dg)
}

/// The VOLUME rows' help (Insert #14638 todo 4, #14644: SOUND = effects and voices).
pub const VOL_HELP: [&str; VOL_ROWS] = [
    "MUSIC: 10 steps from off to full. Kept in ja1.cfg.",
    "SOUND: effects and voices, 10 steps from off to full. Kept in ja1.cfg.",
];

/// The option index (config::OPTS) of MODS row k; None for the VOLUME rows.
pub fn mods_opt(k: usize) -> Option<usize> {
    if vol_row(k).is_some() {
        return None;
    }
    let key = mod_keys()[k];
    crate::config::OPTS.iter().position(|o| o.key == key)
}

/// One help well line: its words, each with "lit" (an option word: drawn in YEL).
pub type WellLine = Vec<(String, bool)>;

/// Insert #14680: the help well of option `opt` with help `s`. An option word = a display name of the option's own
/// values (3rd field), any case, directly followed by `:` (one word `NAME:`) or ` =` (the word and the `=` are lit).
/// The help is cut into the lead text and one part per option word; each part wraps on its own to WELL_CHARS, and when
/// the sum fits WELL_LINES each part starts a new line; else the whole help flows as `well_lines` (lit words kept).
pub fn well_layout(opt: Option<usize>, s: &str) -> Vec<WellLine> {
    let words: Vec<&str> = s.split_whitespace().collect();
    let names: Vec<String> = opt.map_or(Vec::new(), |i| crate::config::OPTS[i].values.iter().map(|v| v.2.to_ascii_uppercase()).collect());
    let mut toks: WellLine = words.iter().map(|w| (w.to_string(), false)).collect();
    let mut starts = Vec::new();
    for k in 0..words.len() {
        let up = words[k].to_ascii_uppercase();
        if names.iter().any(|n| up == format!("{n}:")) {
            toks[k].1 = true;
            starts.push(k);
        } else if names.iter().any(|n| up == *n) && words.get(k + 1) == Some(&"=") {
            toks[k].1 = true;
            toks[k + 1].1 = true;
            starts.push(k);
        }
    }
    let wrap = |t: &[(String, bool)]| -> Vec<WellLine> {
        let mut out: Vec<WellLine> = Vec::new();
        let mut cur: WellLine = Vec::new();
        let mut len = 0;
        for w in t {
            if !cur.is_empty() && len + 1 + w.0.len() > WELL_CHARS {
                out.push(std::mem::take(&mut cur));
                len = 0;
            }
            len += w.0.len() + if cur.is_empty() { 0 } else { 1 };
            cur.push(w.clone());
        }
        if !cur.is_empty() {
            out.push(cur);
        }
        out
    };
    if !starts.is_empty() {
        let mut cuts = starts.clone();
        if cuts[0] != 0 {
            cuts.insert(0, 0);
        }
        cuts.push(toks.len());
        let lines: Vec<WellLine> = cuts.windows(2).flat_map(|c| wrap(&toks[c[0]..c[1]])).collect();
        if lines.len() <= WELL_LINES {
            return lines;
        }
    }
    wrap(&toks)
}

/// `s` wrapped at word ends to WELL_CHARS characters (all lines; the well draws the first WELL_LINES).
pub fn well_lines(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    for w in s.split_whitespace() {
        if !cur.is_empty() && cur.len() + 1 + w.len() > WELL_CHARS {
            out.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(w);
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn text_w(p: &Painter, s: &str) -> i32 {
    s.bytes().map(|b| panel::text_width(&p.d.fonts, 0, &[b])).sum()
}

/// Every row of the card (one table, Insert #14228 todo 3).
pub const ROWS: &[Row] = &[
    r(0, 0, "F1-F8", "SELECT MERC", Need::Always, &["F1 to F8 (or Alt+F1 to Alt+F8)"]),
    r(0, 0, "SPACE", "NEXT MERC", Need::Always, &["Space"]),
    r(0, 0, "ESC", "STOP MERC", Need::Always, &["Escape"]),
    r(0, 0, "I", "INVENTORY", Need::Always, &["I"]),
    r(0, 0, "M", "GUARD SCREEN", Need::Always, &["M"]),
    r(0, 0, "T", "TRAVERSE", Need::Always, &["T"]),
    r(0, 0, "X", "SWAP PLACES", Need::Always, &["X"]),
    r(0, 0, "C", "COMPRESS TIME", Need::Always, &["C"]),
    r(0, 0, "D", "END TURN (FIGHT)", Need::Always, &["D"]),
    r(0, 0, "ENTER", "NEXT ENEMY (FIGHT)", Need::Always, &["Enter"]),
    r(0, 0, "Z", "ZOOM ITEM / SIGN", Need::Always, &["Z"]),
    r(0, 0, "L", "SAY AGAIN", Need::Always, &["L"]),
    r(0, 0, "S", "ALL STATS", Need::Always, &["S"]),
    r(0, 0, "P", "PAUSE", Need::Always, &["P"]),
    r(0, 1, "PGUP PGDN", "VIEW MODE", Need::Old113, &["PgUp", "PgDn"]),
    r(0, 1, "INSERT", "AUTOMAP", Need::Always, &["Insert"]),
    r(0, 1, "TAB", "LAST VIEW", Need::Always, &["Tab"]),
    r(0, 1, "F9", "SEEN ENEMIES", Need::Always, &["F9"]),
    r(0, 1, "F10", "CONTROL PANEL", Need::Always, &["F10"]),
    r(0, 1, "+ -", "MUSIC VOLUME", Need::Always, &["+ and -"]),
    r(0, 1, ". ,", "SOUND VOLUME", Need::Always, &[". and ,"]),
    r(0, 1, "ALT+S", "QUICK SAVE", Need::Always, &["Alt+S"]),
    r(0, 1, "ALT+R", "QUICK RESTORE", Need::Always, &["Alt+R"]),
    r(0, 1, "A", "ABORT DAY", Need::Always, &["A"]),
    r(0, 1, "ALT+X", "EXIT", Need::Always, &["Alt+X"]),
    r(0, 1, "R", "ITEM RINGS", Need::ItemPing, &["R (Item ping on)"]),
    r(0, 1, "B SHIFT+B", "MARK PLACE/HIDE", Need::SpottedEye, &["B (Face marks on)", "Shift+B (Face marks on)"]),
    r(0, 1, "SHIFT+ENTER", "LAST SEEN ENEMY", Need::EnemyRow, &["Shift+Enter (Enemy row on)"]),
    r(0, 1, "PGUP PGDN", "MAP ZOOM", Need::UiRevamp, &["PgUp, PgDn (UI revamp on)", "Ctrl + mouse wheel (UI revamp on)"]),
    r(1, 0, "LEFT", "WALK (2ND CLICK: GO)", Need::Always, &["Left click on a tile"]),
    r(1, 0, "SHIFT+LEFT", "SNEAK TO THE SQUARE", Need::Always, &["Shift + left click on a tile"]),
    r(1, 0, "RIGHT", "WALK / WEAPON CURSOR", Need::Always, &["Right click on a tile"]),
    r(1, 0, "RIGHT ON MERC", "POSTURE (CLICK AGAIN: YES)", Need::Always, &["Right click on the selected merc"]),
    r(1, 0, "HOLD R + LEFT", "TURN TO THE SQUARE", Need::Always, &["Hold right button + left click"]),
    r(1, 0, "HOLD R, DOWN", "AUTOMAP", Need::Always, &["Hold right button, move the mouse down, release"]),
    r(1, 0, "HOLD L + RIGHT", "ALL-MOVE (NOT IN A FIGHT)", Need::Always, &["Hold left button + right click"]),
    r(1, 0, "DRAG TO EDGE", "LEAVE THE SECTOR", Need::Always, &["Left drag from the map toward an edge"]),
    r(1, 0, "MIDDLE ON FACE", "SELECT AND CENTER THE MERC", Need::QolKeys, &["Middle click on a merc portrait (Quick keys on)"]),
    r(1, 0, "WHEEL", "CARD ROWS, SHIFT: PAGE", Need::QolKeys, &["Mouse wheel (Quick keys on)"]),
    r(1, 0, "HOLD RIGHT", "HINT BOX OF THE WAYS", Need::HoldHint, &["Right button hold (Hold hint on)"]),
    r(1, 0, "REST ON A MARK", "THE MARK'S CARD", Need::SpottedEye, &["Rest the mouse on a merc mark (Face marks on)"]),
    // (key B too: the KEYS page has no free row with all mods on)
    r(1, 0, "B, LEFT ON III", "GUN: SINGLE / BURST", Need::Burst, &["B (burst gun in the hand, Uzi + burst or New guns on)", "Left click on the three cartridges of a burst gun (Uzi + burst or New guns on)"]),
];

/// The rows of `page`, column `col`, that show with switches `s`: the 1.13b rows, then the mod rows.
pub fn rows(page: usize, col: u8, s: &Switches) -> (Vec<&'static Row>, Vec<&'static Row>) {
    let all = ROWS.iter().filter(|r| r.page == page && r.col == col && r.need.on(s));
    let (base, mods): (Vec<_>, Vec<_>) = all.partition(|r| matches!(r.need, Need::Always | Need::Old113));
    (base, mods)
}

/// The key column width (characters) of each page column.
fn key_chars(page: usize, col: u8) -> i32 {
    match (page, col) {
        (0, 0) => 6,
        (0, _) => 11,
        _ => 15,
    }
}

/// Column x of each page column.
fn col_x(page: usize, col: u8) -> i32 {
    if page == 0 && col == 1 { X + 110 } else { X + 4 }
}

/// Mod text in font 0: the sheet glyphs, but `+ < > * %` from the extras table (glyphs.rs). `sh` 0 = no shadow.
pub fn mod_text(p: &mut Painter, s: &str, mut x: i32, y: i32, fg: u8, sh: u8) -> i32 {
    for ch in s.chars() {
        if let Some(w) = crate::glyphs::russian_w(ch) {
            for (i, j, ink) in crate::glyphs::russian(ch) {
                if ink || sh != 0 {
                    p.put(x + i, y - 1 + j, if ink { fg } else { sh });
                }
            }
            x += w;
            continue;
        }
        let b = ch as u32 as u8;
        if crate::glyphs::has(b) {
            for (i, j, ink) in crate::glyphs::pixels(b) {
                if b == b'%' {
                    // the #74 glyph has no baked shadow: the +1,+1 pass of its users
                    if sh != 0 {
                        p.put(x + i + 1, y - 1 + j + 1, sh);
                    }
                    p.put(x + i, y - 1 + j, fg);
                } else if ink {
                    p.put(x + i, y - 1 + j, fg);
                } else if sh != 0 {
                    p.put(x + i, y - 1 + j, sh);
                }
            }
            x += crate::glyphs::W;
        } else {
            p.text(&[b], x, y, false, fg, sh, 0);
            x += panel::text_width(&p.d.fonts, 0, &[b]);
        }
    }
    x
}

fn hline(p: &mut Painter, y: i32, x0: i32, x1: i32) {
    for x in x0..x1 {
        p.put(x, y, DIM);
    }
}

fn frame(p: &mut Painter, x0: i32, y0: i32, x1: i32, y1: i32, c: u8) {
    for x in x0..=x1 {
        p.put(x, y0, c);
        p.put(x, y1, c);
    }
    for y in y0..=y1 {
        p.put(x0, y, c);
        p.put(x1, y, c);
    }
}

// Insert #15806 part 3: the card shows the MODS page alone (help_card off, `mods_alone`): one tab, no page step.
// Per thread: the card loop runs on the window thread, and a unit test that sets it touches no other test.
thread_local! {
    static ALONE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The card opens with the MODS page alone (true) or with all pages (false).
pub fn set_alone(on: bool) {
    ALONE.with(|a| a.set(on));
}

fn alone() -> bool {
    ALONE.with(|a| a.get())
}

/// Insert #15806 part 3: with the help card off, key H and the MENU item MODS open the MODS page alone while a mod
/// that owns a MODS-only row is on (Quick keys, Turn warning, UI revamp, Face marks, Enemy row): its MODS-only rows
/// stay in reach. With all those mods off, H and MODS stay as 1.13b (no card).
pub fn mods_alone() -> bool {
    mods_alone_if(help_card_on(), mods_only_parent_on())
}

/// mods_alone with the help_card switch and the parent test given (unit tests: help_card is read once per process).
fn mods_alone_if(card_on: bool, parent_on: bool) -> bool {
    !card_on && parent_on
}

/// A parent of a MODS-only row is on now.
pub fn mods_only_parent_on() -> bool {
    mods_only_parent_on_by(value_now)
}

/// mods_only_parent_on with the option values from `value` (unit tests: the live values are shared by every thread).
fn mods_only_parent_on_by(value: impl Fn(&crate::config::Opt) -> usize) -> bool {
    crate::config::OPTS.iter().filter(|o| o.ui == crate::config::Ui::Mods).any(|o| match o.parent {
        Some(pk) => crate::config::OPTS.iter().find(|q| q.key == pk).is_some_and(|q| value(q) != 0),
        // Item voice has no parent: muted, it keeps the page in reach, so a player can turn the voice on again
        None => value(o) != o.b113,
    })
}

/// The pages that have a tab now (page indices): all, or MODS alone.
fn tabs_if(alone: bool) -> Vec<usize> {
    if alone { vec![MODS] } else { (0..page_names().len()).collect() }
}

/// The tab rectangles (x0, y0, x1, y1) of the head row, one per `tabs_if` page; a left click inside one shows that page.
pub fn tab_rects() -> Vec<(i32, i32, i32, i32)> {
    let names: Vec<&str> = tabs_if(alone()).into_iter().map(|t| page_names_or(t)).collect();
    tab_rects_of(&names)
}

/// The tab name of page t.
fn page_names_or(t: usize) -> &'static str {
    page_names().get(t).copied().unwrap_or("?")
}

fn tab_rects_of(names: &[&str]) -> Vec<(i32, i32, i32, i32)> {
    let mut x = X + 5;
    names
        .iter()
        .map(|t| {
            let w = 4 * t.len() as i32;
            let r = (x - 2, Y + 3, x + w + 1, Y + 12);
            x += w + 9;
            r
        })
        .collect()
}

/// The page whose tab holds the screen pixel (x, y).
pub fn tab_at(x: i32, y: i32) -> Option<usize> {
    let pos = tab_rects().iter().position(|&(x0, y0, x1, y1)| x >= x0 && x <= x1 && y >= y0 && y <= y1)?;
    tabs_if(alone()).get(pos).copied()
}

/// The card of page `page` over the frame in `p` (the caller draws it on a copy of the frame).
pub fn draw(p: &mut Painter, card: &Card, s: &Switches, selected: u8) {
    let (page, sel) = (card.page, card.sel);
    // Insert #14547 item 7c: a tab under the pointer that is not the active tab takes the YEL text (no frame).
    let pic = slot_pic(p.buf, selected);
    panel::leather(p, X, Y, W, H);
    // head: the tabs (the active one framed yellow), the note at the right, a line
    for (i, &(x0, y0, x1, y1)) in tabs_if(alone()).into_iter().zip(tab_rects().iter()) {
        let t = page_names_or(i);
        if i == page {
            frame(p, x0, y0, x1, y1, YEL);
        }
        mod_text(p, t, x0 + 2, Y + 5, if i == page || card.tab_hover == Some(i) { YEL } else { LABEL }, SHAD);
    }
    // Insert #14397 todo 2.5: no "N MODS ON" head note; a MODS page of 2 or more sheets names its sheet there
    if page == MODS && mods_sheets() > 1 {
        let note = format!("SHEET {}/{}", card.sheet + 1, mods_sheets());
        mod_text(p, &note, X + W - 6 - text_w(p, &note), Y + 5, LABEL, SHAD);
    }
    hline(p, Y + 15, X + 3, X + W - 3);
    if page == MODS {
        draw_mods(p, sel, card.hover, card.sheet);
    }
    if page == MERCS {
        draw_mercs(p, &pic, s);
    }
    if page == LOG {
        draw_log(p, sel, card.hover);
    }
    for col in 0..2u8 {
        let (base, mods) = rows(page, col, s);
        if base.is_empty() && mods.is_empty() {
            continue;
        }
        let (x, kw) = (col_x(page, col), key_chars(page, col));
        let x_end = if page == 0 && col == 0 { X + 106 } else { X + W - 4 };
        let mut y = Y + 20;
        for r in &base {
            mod_text(p, r.key, x + 5, y, YEL, SHAD);
            mod_text(p, row_words(r), x + 5 + 4 * kw, y, TAN, SHAD);
            y += ROW;
        }
        if !mods.is_empty() {
            let ym = y + 2;
            hline(p, ym + 2, x, x + 3);
            mod_text(p, "MODS ON", x + 6, ym, DIM, 0);
            hline(p, ym + 2, x + 36, x_end);
            y = ym + 9;
            for r in &mods {
                mod_text(p, r.key, x + 5, y, WHITE, SHAD);
                mod_text(p, row_words(r), x + 5 + 4 * kw, y, TAN, SHAD);
                y += ROW;
            }
        }
    }
    // Insert #15177: the footer line stays, its text ("H OR ESC: CLOSE    < > PAGE") is gone.
    hline(p, Y + H - 13, X + 3, X + W - 3);
}

/// What one input does while the card shows (Insert #14228 todo 4, #82 c14227).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    /// The card closes (the input does nothing else).
    Close,
    /// Show this page.
    Page(usize),
    /// Nothing (a key the card swallows).
    None,
    /// MODS row k: flip it.
    Flip(usize),
    /// The MODS row mark moved: draw again.
    Redraw,
    /// VOLUME row j (0 = music, 1 = sound) goes to level k (0..VOL_STEPS) (Insert #14638 todo 3).
    Vol(usize, i32),
    /// #107 LOG row r: flip it (`log_flip`).
    LogFlip(usize),
}

/// The card's state: the page, the marked MODS row (Up / Down) and the MODS sheet.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Card {
    pub page: usize,
    pub sel: Option<usize>,
    pub sheet: usize,
    /// Insert #14542 / #14547: the MODS row and the tab under the pointer.
    pub hover: Option<usize>,
    pub tab_hover: Option<usize>,
    /// The VOLUME row whose track the left button holds (a drag moves through the levels).
    pub drag: Option<usize>,
}

/// Insert #14397 todo 2.1: the page of the last close, for the rest of the program run (not in ja1.cfg).
static LAST_PAGE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// #97 mod menu_bar: the MODS item of the MENU list opens the card on page `page`.
pub fn set_last_page(page: usize) {
    LAST_PAGE.store(page, std::sync::atomic::Ordering::Relaxed);
}

impl Card {
    /// The card at H: the page it showed at its last close in this run (no row mark, sheet 1).
    pub fn open() -> Card {
        // #107: the LOG page of a last close shows only while event_log is on (else page 1)
        let page = if alone() { MODS } else { LAST_PAGE.load(std::sync::atomic::Ordering::Relaxed) };
        Card { page: if page < page_names().len() { page } else { 0 }, ..Card::default() }
    }

    /// A mouse move to (x, y): the MODS row (only rows, not heads or the hint line) and the tab under the pointer;
    /// true when the picture changes.
    pub fn hover_at(&mut self, x: i32, y: i32) -> bool {
        let h = match self.page {
            MODS => mod_at(self.sheet, x, y),
            LOG => log_at(crate::eventlog::filter().debug, x, y),
            _ => None,
        };
        let t = tab_at(x, y);
        let changed = (h, t) != (self.hover, self.tab_hover);
        (self.hover, self.tab_hover) = (h, t);
        changed
    }

    /// The card closes: keep its page for the next open.
    pub fn closed(&self) {
        if !alone() {
            LAST_PAGE.store(self.page, std::sync::atomic::Ordering::Relaxed);
        }
        crate::sound::save_kept_volumes();   // (Insert #14709 part 2)
    }

    /// A key: on MODS, Up / Down move the row mark and Enter flips the marked row; else as `key`.
    pub fn key(&mut self, k: Key) -> Act {
        if self.page == LOG {
            let rows = log_rows(crate::eventlog::filter().debug);
            if let Some(a) = self.log_key(&rows, k) {
                return a;
            }
        }
        let n = row_count();
        if self.page == MODS {
            // Insert #14638 todo 3: Left / Right on a marked VOLUME row = one level down / up from the nearest level
            if let Some(j) = self.sel.and_then(vol_row) {
                let lv = nearest_level(crate::sound::volume_cap(), vol_value(j));
                match k {
                    Key::Left => return Act::Vol(j, (lv - 1).max(0)),
                    Key::Right => return Act::Vol(j, (lv + 1).min(VOL_STEPS)),
                    Key::Enter => return Act::None,
                    _ => {}
                }
            }
            match (k, self.sel) {
                (Key::Up, s) => {
                    let k = s.map_or(n - 1, |s| (s + n - 1) % n);
                    (self.sel, self.sheet) = (Some(k), mod_rect(k).0);
                    return Act::Redraw;
                }
                (Key::Down, s) => {
                    let k = s.map_or(0, |s| (s + 1) % n);
                    (self.sel, self.sheet) = (Some(k), mod_rect(k).0);
                    return Act::Redraw;
                }
                (Key::Enter, Some(s)) => return Act::Flip(s),
                _ => {}
            }
        }
        let a = key_of(self.page, page_names().len(), k);
        if alone() && matches!(a, Act::Page(_)) {
            return Act::None;
        }
        if let Act::Page(p) = a {
            (self.page, self.sel, self.sheet) = (p, None, 0);
        }
        a
    }

    /// A mouse press: on MODS a left press on a row flips it (and marks it); a left press on the lit MODS tab shows
    /// the next sheet; else as `press`.
    pub fn press(&mut self, left: bool, x: i32, y: i32) -> Act {
        if self.page == LOG && left {
            if let Some(r) = log_at(crate::eventlog::filter().debug, x, y) {
                self.sel = Some(r);
                return Act::LogFlip(r);
            }
        }
        if self.page == MODS && left {
            if let Some(k) = mod_at(self.sheet, x, y) {
                self.sel = Some(k);
                if let Some(j) = vol_row(k) {
                    // Insert #14638 todo 3: a press on a VOLUME row sets the nearest level and starts a drag
                    self.drag = Some(j);
                    let (tx0, tx1) = vol_track(mod_rect(k).1 .0);
                    return Act::Vol(j, level_at(tx0, tx1, x));
                }
                return Act::Flip(k);
            }
        }
        let a = press(left, x, y);
        if let Act::Page(p) = a {
            if p == MODS && self.page == MODS {
                (self.sheet, self.sel) = ((self.sheet + 1) % mods_sheets(), None);
                return Act::Redraw;
            }
            (self.page, self.sel, self.sheet) = (p, None, 0);
        }
        a
    }
}

impl Card {
    /// The LOG page keys with the shown rows `rows`: Up / Down move the row mark (wrap), Enter flips the marked row;
    /// None = the key acts as on the other pages.
    fn log_key(&mut self, rows: &[usize], k: Key) -> Option<Act> {
        let at = self.sel.and_then(|s| rows.iter().position(|&r| r == s));
        let n = rows.len();
        match (k, at) {
            (Key::Up, a) => self.sel = Some(rows[a.map_or(n - 1, |a| (a + n - 1) % n)]),
            (Key::Down, a) => self.sel = Some(rows[a.map_or(0, |a| (a + 1) % n)]),
            (Key::Enter, Some(_)) => return self.sel.map(Act::LogFlip),
            _ => return None,
        }
        Some(Act::Redraw)
    }
}

/// The next (down) or the previous sheet of n, with wrap: the MODS Shift + wheel step.
fn sheet_step(sheet: usize, n: usize, down: bool) -> usize {
    if down {
        (sheet + 1) % n
    } else {
        (sheet + n - 1) % n
    }
}

impl Card {
    /// Insert #14709 part 3 (qol_keys): one notch of the mouse wheel. On MODS it moves the row mark as Up / Down
    /// (the sheet follows the mark); with Shift it shows the next / the sheet before (wrap, as a press on the lit
    /// tab). On the other pages only Shift acts: the page step of Left / Right. qol_keys off: nothing.
    pub fn wheel(&mut self, down: bool, shift: bool) -> Act {
        self.wheel_on(crate::cursor::qol_keys_on(), down, shift)
    }

    /// `wheel` with the qol_keys switch given, so a unit test needs no shared switch.
    fn wheel_on(&mut self, on: bool, down: bool, shift: bool) -> Act {
        if !on || self.drag.is_some() {
            return Act::None;
        }
        match (self.page == MODS || self.page == LOG, shift) {
            (true, true) if self.page == LOG => self.key(if down { Key::Right } else { Key::Left }),
            (true, false) => self.key(if down { Key::Down } else { Key::Up }),
            (true, true) => {
                (self.sheet, self.sel) = (sheet_step(self.sheet, mods_sheets(), down), None);
                Act::Redraw
            }
            (false, true) => self.key(if down { Key::Right } else { Key::Left }),
            (false, false) => Act::None,
        }
    }

    /// A mouse move to screen x with the left button down: during a VOLUME drag, the level under x when it differs
    /// from the level of the number now; else None.
    pub fn drag_to(&self, x: i32) -> Option<Act> {
        let j = self.drag?;
        let (tx0, tx1) = vol_track(mod_rect(mod_keys().len() + j).1 .0);
        let lv = level_at(tx0, tx1, x);
        let cap = crate::sound::volume_cap();
        (level_value(cap, lv) != vol_value(j)).then_some(Act::Vol(j, lv))
    }

    /// The left button goes up: the drag ends.
    pub fn release(&mut self) {
        self.drag = None;
    }
}

/// VOLUME row j to level k: the number goes out as a volume key sends it (sound::send_volume); the new number.
pub fn set_level(j: usize, k: i32) -> i32 {
    let v = level_value(crate::sound::volume_cap(), k.clamp(0, VOL_STEPS));
    crate::sound::send_volume(if j == 0 { crate::sound::MasterSet::Music(v) } else { crate::sound::MasterSet::Digital(v) });
    v
}

/// Flips MODS row k when its switch is live: Some((new value index, file written)); None = a setup-only row (no change).
pub fn flip(k: usize) -> Option<(usize, bool)> {
    if vol_row(k).is_some() {
        return None;
    }
    let o = mod_opt(k);
    if !crate::config::live::is_live(o.key) {
        return None;
    }
    // Agy audit 2026-12-04: a dim row (its parent off) does not flip, as on the setup screen.
    if o.parent.and_then(|pk| crate::config::OPTS.iter().find(|q| q.key == pk)).is_some_and(|q| value_now(q) == 0) {
        return None;
    }
    // Insert #14531 item 7: the next value (a 3-value option such as marks_place cycles); "on" = not the first value
    let v = (value_now(o) + 1) % o.values.len();
    let file = crate::config::live::set_value(o.key, v as u8).unwrap_or_else(|e| {
        crate::elog!("help card: {} not written: {}", crate::config::path().display(), e);
        false
    });
    Some((v, file))
}

/// Keys: H or Escape close, Left / Right = page before / after (wraps); every other key does nothing.
pub fn key(page: usize, k: Key) -> Act {
    key_of(page, PAGES.len(), k)
}

/// `key` with n pages (the LOG tab adds one).
fn key_of(page: usize, n: usize, k: Key) -> Act {
    match k {
        Key::H | Key::Escape => Act::Close,
        Key::Left => Act::Page((page + n - 1) % n),
        Key::Right => Act::Page((page + 1) % n),
        Key::Up | Key::Down | Key::Enter | Key::Other => Act::None,
    }
}

/// The keys the card reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    H,
    Escape,
    Left,
    Right,
    Up,
    Down,
    Enter,
    Other,
}

/// A mouse press (Insert #14397 todo 2.2): a left press on a tab = that page; any other press inside the card does
/// nothing; a press outside the card closes it (and goes no further: the card waits for the release).
pub fn press(left: bool, x: i32, y: i32) -> Act {
    match tab_at(x, y) {
        Some(t) if left => Act::Page(t),
        _ if (X..X + W).contains(&x) && (Y..Y + H).contains(&y) => Act::None,
        _ => Act::Close,
    }
}

/// When H may open the card (Insert #14228 todo 4): the tactical screen drawn, the normal view (not the overview, not
/// the guard map), no item on the cursor, no aim or confirm open, not paused, not in time compression.
pub fn may_open(drawn: bool, opt_onscreen: u8, held: bool, waiting: bool, paused: bool, compress: bool) -> bool {
    may_open_if(help_card_on() || mods_alone(), drawn, opt_onscreen, held, waiting, paused, compress)
}

/// may_open with the help_card switch given (unit tests: the switch is read once per process).
fn may_open_if(on: bool, drawn: bool, opt_onscreen: u8, held: bool, waiting: bool, paused: bool, compress: bool) -> bool {
    on && drawn && opt_onscreen != 0 && !held && !waiting && !paused && !compress
}

#[cfg(test)]
mod tests {

    /// Insert #14616 (c14613 C1): the mod text uses the game's and the books' words. These words never show in
    /// the setup rows and helps, the H card, the trait cards, the switches.tsv setup rows or the keys.tsv mod rows.
    #[test]
    fn mod_text_uses_book_words() {
        const BANNED: [&str; 10] = ["tired", "hp", "hit points", "to-hit", "overview", "foe", "foes", "store", "tiles", "slot"];
        let bad = |s: &str| -> Option<&str> {
            let l = s.to_lowercase();
            BANNED.iter().copied().find(|w| {
                l.match_indices(w).any(|(i, _)| {
                    let b = l[..i].chars().last().map_or(true, |c| !c.is_alphanumeric());
                    let a = l[i + w.len()..].chars().next().map_or(true, |c| !c.is_alphanumeric());
                    a && b
                })
            })
        };
        let texts = mod_texts();
        let found: Vec<String> = texts.iter().filter_map(|t| bad(t).map(|w| format!("{w}: {t}"))).collect();
        assert!(found.is_empty(), "{}", found.join("\n"));
    }

    use super::*;

    /// Every player-visible mod text: the setup rows and helps, the H card, the trait cards, the switches.tsv setup
    /// rows and the keys.tsv mod rows.
    fn mod_texts() -> Vec<String> {
        let mut texts: Vec<String> = Vec::new();
        for o in crate::config::OPTS.iter() {
            texts.push(o.label.into());
            texts.push(o.help.into());
            texts.extend(o.values.iter().map(|v| v.2.to_string()));
        }
        texts.extend(ROWS.iter().flat_map(|r| [r.key.to_string(), r.words.to_string()]));
        texts.extend(MARK_ROWS.iter().chain(BAR_ROWS.iter()).flat_map(|r| [r.0.to_string(), r.1.to_string()]));
        texts.extend(MERCS_RIGHT.iter().map(|s| s.to_string()));
        // every trait card, mod on and off (by name: no global switch flips in a parallel test)
        let mods = (0..=255u8).filter_map(|p| ja1logic::perks::mod_trait(p).map(|t| t.0));
        let names = ja1logic::perks::RETAIL_TRAITS.iter().chain(ja1logic::perks::MOD_RETAIL_NAMES.iter()).copied().chain(mods);
        texts.extend(names.map(ja1logic::perks::trait_card));
        let sw = include_str!("../../../docs/help/switches.tsv");
        texts.extend(sw.lines().filter(|l| l.starts_with("setup\t")).map(|l| l.split('\t').take(4).collect::<Vec<_>>().join(" ")));
        let keys = include_str!("../../../docs/help/keys.tsv");
        texts.extend(keys.lines().filter(|l| l.contains("Not in 1.13b") || l.contains(" on)\t"))
            .map(|l| l.split('\t').take(3).collect::<Vec<_>>().join(" ")));
        texts
    }

    /// Insert #14629 part 2: the mod text is US English, as the game's own words (guide: armor, color, center).
    #[test]
    fn mod_text_uses_us_spelling() {
        const UK: [&str; 30] = ["centre", "centres", "centred", "colour", "colours", "armour", "grey", "behaviour",
            "metre", "metres", "favour", "neighbour", "defence", "licence", "travelled", "cancelled", "realise",
            "organise", "recognise", "minimise", "maximise", "customise", "optimise", "finalise", "summarise",
            "emphasise", "prioritise", "initialise", "normalise", "apologise"];
        let mut found = Vec::new();
        for t in mod_texts().iter().chain((0..mod_keys().len()).map(mods_help).collect::<Vec<_>>().iter()) {
            let l = t.to_lowercase();
            for w in l.split(|c: char| !c.is_alphanumeric()) {
                if UK.contains(&w) {
                    found.push(format!("{w}: {t}"));
                }
            }
        }
        assert!(found.is_empty(), "{}", found.join("\n"));
    }

    /// Insert #14680: option words lit, one option per line when the parts fit; flow when they do not; every layout
    /// fits the well (both parent states).
    /// Mutants 2026-11-28: each MODS row's option is the row's own key; `NAME =` lights the name and the `=` (a
    /// word that is no option name stays plain); a line of exactly WELL_CHARS characters stays one line.
    #[test]
    fn well_layout_exact_rules() {
        use crate::config::OPTS;
        for (k, key) in mod_keys().iter().enumerate() {
            if vol_row(k).is_none() {
                assert_eq!(OPTS[mods_opt(k).unwrap()].key, *key, "row {k}");
            }
        }
        let q = OPTS.iter().position(|o| o.key == "qol_keys").unwrap();
        let ls = well_layout(Some(q), "Lead. ON = on. X = y.");
        let lit: Vec<_> = ls.iter().flatten().filter(|w| w.1).map(|w| w.0.as_str()).collect();
        assert_eq!(lit, ["ON", "="]);
        let full = format!("{} b", "a".repeat(WELL_CHARS - 2));
        assert_eq!(well_layout(None, &full).len(), 1);
        assert_eq!(well_layout(None, &format!("{full}c")).len(), 2);
    }

    /// Insert #14733 part 4: Select and Look (middle_click) draw in one colour; a lever (qol_keys) flips YEL / LABEL;
    /// a dim row stays DIM.
    #[test]
    fn only_a_lever_value_changes_colour() {
        use crate::config::OPTS;
        let o = |k: &str| OPTS.iter().find(|o| o.key == k).unwrap();
        assert_eq!(value_colour(o("middle_click"), 0, false), value_colour(o("middle_click"), 1, false));
        for v in 0..3 {
            assert_eq!(value_colour(o("perk_display"), v, false), YEL);
            assert_eq!(value_colour(o("fixes"), v, false), YEL);
        }
        assert_eq!((value_colour(o("qol_keys"), 0, false), value_colour(o("qol_keys"), 1, false)), (LABEL, YEL));
        assert_eq!(value_colour(o("middle_click"), 1, true), DIM);
    }

    #[test]
    fn well_layout_lit_option_lines() {
        use crate::config::{opt_help, OPTS};
        let ix = |k: &str| OPTS.iter().position(|o| o.key == k).unwrap();
        let text = |l: &WellLine| l.iter().map(|w| w.0.as_str()).collect::<Vec<_>>().join(" ");
        let lit = |ls: &[WellLine]| ls.iter().flatten().filter(|w| w.1).map(|w| w.0.clone()).collect::<Vec<_>>();
        for (k, opts) in [("qol_keys", 2), ("middle_click", 2), ("marks_place", 3), ("perk_display", 3), ("fixes", 2)] {
            let ls = well_layout(Some(ix(k)), &opt_help(ix(k), false));
            let firsts = ls.iter().filter(|l| l[0].1).count();
            assert_eq!(firsts, opts, "{k}: one option per line: {:?}", ls.iter().map(text).collect::<Vec<_>>());
            assert!(ls.iter().flatten().filter(|w| w.1 && !w.0.ends_with(':') && w.0 != "=").all(|w| ls.iter().any(|l| l[0] == *w)), "{k}");
        }
        // parent off: "Needs Quick keys on." still fits the lead line of middle_click (3 lines by parts)
        let ls = well_layout(Some(ix("middle_click")), &opt_help(ix("middle_click"), true));
        assert_eq!((ls.len(), ls[1][0].0.as_str(), ls[2][0].0.as_str()), (3, "SELECT:", "CENTER:"));
        // parts that need 4 lines -> the flow wrap, lit words kept
        let h = "Needs Quick keys on. A long lead text that takes more than one line of the help well here. ON: on. OFF: off.";
        let ls = well_layout(Some(ix("qol_keys")), h);
        assert_eq!(ls.iter().map(text).collect::<Vec<_>>(), well_lines(h));
        assert_eq!(lit(&ls), ["ON:", "OFF:"]);
        for (i, o) in OPTS.iter().enumerate() {
            for off in [false, true] {
                let l = well_layout(Some(i), &opt_help(i, off));
                if o.live {
                    assert!(l.len() <= WELL_LINES, "{} ({off}): {} lines", o.key, l.len());
                }
                assert!(l.iter().all(|x| text(x).len() <= WELL_CHARS), "{} ({off})", o.key);
            }
        }
        let iv = ix("item_voice");
        assert_eq!(lit(&well_layout(Some(iv), &opt_help(iv, false))), ["On:", "Off:"]);
        let ps = ix("pointer_speed");
        assert_eq!(lit(&well_layout(Some(ps), &opt_help(ps, false))), ["Same", "="]);
        assert!(lit(&well_layout(Some(ix("qol_keys")), "Grab mouse ON.")).is_empty());
        assert!(lit(&well_layout(None, &VOL_HELP[0])).is_empty());
    }

    /// Insert #15806 part 3 item 4: every MODS row label (with its child mark) ends before the value column (x0 + 60),
    /// every value ends inside the column (108 px), every group head fits its line (UI REVAMP (EXPERIMENTAL) too).
    #[test]
    fn every_mods_label_fits_its_line() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe) = (root.join("rom/JA1.gog"), root.join("build/game113b/JA.EXE"));
        if !iso.exists() || !exe.exists() {
            return;
        }
        let _g = crate::sound::SCREEN_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let c = crate::common(&iso.to_string_lossy()).unwrap();
        let d = crate::panel::panel_data(&iso.to_string_lossy(), &exe.to_string_lossy()).unwrap();
        let mut img = vec![0u8; 64000];
        let mut table0 = c.remap[0];
        let p = Painter { d: &d, buf: &mut img, table0: &mut table0, table29: crate::panel::table29(&c) };
        for k in 0..mod_keys().len() {
            let o = mod_opt(k);
            let indent = if mod_child_mark(k) { 7 } else { 0 };
            let lw = text_w(&p, &o.label.to_ascii_uppercase());
            assert!(indent + lw + 2 <= 60, "{}: label {} px", o.key, indent + lw);
            for v in o.values {
                let vw = text_w(&p, &v.2.to_ascii_uppercase());
                assert!(60 + vw <= MOD_COL_W, "{}: value {} {} px", o.key, v.2, vw);
            }
        }
        for g in [Group::UiRevamp, Group::Info].into_iter().chain(crate::config::Cat::ALL.map(Group::Tab)) {
            assert!(6 + text_w(&p, g.name()) + 2 <= MOD_COL_W, "head {} too wide", g.name());
        }
    }

    /// Insert #15806 part 3: each Ui::Mods key has one MODS row; no option has zero surfaces (a setup row, a MODS row,
    /// the LOG tab or a ui_revamp tab); with the help card off a MODS-only row stays in reach (`mods_alone`) while its
    /// parent mod is on.
    #[test]
    fn mods_only_rows_have_a_surface() {
        use crate::config::{Ui, OPTS};
        let keys = mod_keys();
        let mods_only: Vec<&crate::config::Opt> = OPTS.iter().filter(|o| o.ui == Ui::Mods).collect();
        for o in &mods_only {
            // Agy audit 2026-12-04: a row whose setup-only parent is off is hidden for the run (setup_parent_off).
            let want = if setup_parent_off(o) { 0 } else { 1 };
            assert_eq!(keys.iter().filter(|&&x| x == o.key).count(), want, "{} MODS rows", o.key);
        }
        for o in OPTS.iter() {
            // a row hidden while its setup-only parent is off still has its MODS row (with the parent on)
            let mods_row = keys.contains(&o.key) || (o.live && setup_parent_off(o) && !o.not_on_mods());
            assert!(o.setup_row() || mods_row || matches!(o.ui, Ui::Log | Ui::Tab | Ui::File), "{} has no surface", o.key);
            assert!(!(mods_row && o.not_on_mods()));
        }
        // a MODS-only row has a parent mod (the `mods_alone` gate reads it); Item voice opens the gate itself while muted
        assert_eq!(mods_only.iter().filter(|o| o.parent.is_none()).map(|o| o.key).collect::<Vec<_>>(), ["item_voice"]);
        // the alone card: one tab (MODS), it opens on MODS, Left / Right keep it
        set_alone(true);
        let mut c = Card::open();
        let (rects, page) = (tab_rects(), c.page);
        let (lk, rk) = (c.key(Key::Left), c.key(Key::Right));
        let (x0, y0, _, _) = rects[0];
        let t = tab_at(x0 + 2, y0 + 2);
        set_alone(false);
        assert_eq!((rects.len(), page, lk, rk, c.page, t), (1, MODS, Act::None, Act::None, MODS, Some(MODS)));
        assert_eq!(tab_rects().len(), page_names().len());
    }

    /// Insert #14680: the drawn well: the option words of qol_keys in YEL (on the first and the last help line), the
    /// rest TAN; a VOLUME row's help has no YEL.
    #[test]
    fn well_draws_lit_words() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe) = (root.join("rom/JA1.gog"), root.join("build/game113b/JA.EXE"));
        if !iso.exists() || !exe.exists() {
            return;
        }
        let _g = crate::sound::SCREEN_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let c = crate::common(&iso.to_string_lossy()).unwrap();
        let d = crate::panel::panel_data(&iso.to_string_lossy(), &exe.to_string_lossy()).unwrap();
        let shot = |k: usize| {
            let mut img = vec![0u8; 64000];
            let mut table0 = c.remap[0];
            let mut p = Painter { d: &d, buf: &mut img, table0: &mut table0, table29: crate::panel::table29(&c) };
            draw_mods(&mut p, None, Some(k), 0);
            let count = |y0: i32, y1: i32, col: u8| (y0..y1).flat_map(|y| (X + 5..X + W - 5).map(move |x| (x, y)))
                .filter(|&(x, y)| img[(y * crate::panel::PW + x) as usize] == col).count();
            let r = [0, 1, 2].map(|j| count(WELL_Y + 2 + 8 * j, WELL_Y + 10 + 8 * j, YEL));
            (r, count(WELL_Y + 2, WELL_Y + 26, TAN))
        };
        let qol = mod_keys().iter().position(|&k| k == "qol_keys").unwrap();
        let (yel, tan) = shot(qol);
        assert!(yel[0] > 0 && yel[1] == 0 && yel[2] > 0 && tan > 100, "qol_keys: YEL per line {yel:?}, TAN {tan}");
        let vol = (0..64).find(|&k| vol_row(k).is_some()).unwrap();
        assert_eq!(shot(vol).0, [0, 0, 0], "VOLUME help: no lit word");
    }

    /// Insert #14629 part 1: every live row's help fits the well (3 lines of 53 characters), also with "Needs <parent> on."
    /// first; no word is longer than a line.
    #[test]
    fn every_mods_help_fits_the_well() {
        use crate::config::{opt_help, OPTS};
        for (i, o) in OPTS.iter().enumerate().filter(|(_, o)| o.live) {
            for off in [false, true] {
                let h = opt_help(i, off);
                let l = well_lines(&h);
                assert!(l.len() <= WELL_LINES && l.iter().all(|x| x.len() <= WELL_CHARS), "{} ({off}): {l:?}", o.key);
            }
        }
        assert_eq!(well_lines("aa bb cc"), vec!["aa bb cc".to_string()]);
        let h = opt_help(OPTS.iter().position(|o| o.key == "middle_click").unwrap(), true);
        assert!(h.starts_with("Needs Quick keys on. Middle click"), "{h}");
    }

    /// Insert #14391 item 8 + #14397 todo 2.4: the MODS page = the live rows of the option table in table order, under
    /// their tab heads, inside the card above the hint line; live::keys() = the `live` flags; no setup-only row.
    #[test]
    fn mods_page_is_the_live_rows_of_the_table() {
        let mod_opt_of = |k: &str| crate::config::OPTS.iter().find(|o| o.key == k).unwrap();
        use crate::config::{live, Cat, OPTS};
        let keys = mod_keys();
        // #107: a not_on_mods option is live but has no MODS row.
        let mut want: Vec<&crate::config::Opt> =
            OPTS.iter().filter(|o| o.live && !o.not_on_mods() && !setup_parent_off(o)).collect();
        want.sort_by_key(|o| group_of(o).rank());
        assert_eq!(keys, want.iter().map(|o| o.key).collect::<Vec<_>>());
        let mut lk: Vec<&str> = live::keys()
            .filter(|k| !OPTS.iter().any(|o| o.key == *k && (o.not_on_mods() || setup_parent_off(o)))).collect();
        let mut k2 = keys.clone();
        lk.sort();
        k2.sort();
        assert_eq!(lk, k2, "live::keys() out of step with the MODS rows");
        // Insert #15806 part 3: the groups CONTROLS, VIEW, INFO, then UI REVAMP (EXPERIMENTAL) (rows with parent ui_revamp)
        // Agy audit 2026-12-04: with the test default (Enemy row off, UI revamp off) Last seen and the 4 UI revamp
        // rows are hidden.
        let all = ["qol_keys", "middle_click", "turn_warn", "turn_warn_reserve",
                          "enemy_marks", "spotted_eye", "marks_place", "marks_shown", "hidden_spotter", "aim_chance", "item_ping",
                          "stat_tips", "stat_progress", "item_stats", "short_text", "item_voice",
                          "sector_intel", "edge_scroll", "middle_button", "view_scroll"];
        let shown: Vec<&str> = all.into_iter().filter(|k| !setup_parent_off(OPTS.iter().find(|o| o.key == *k).unwrap())).collect();
        assert_eq!(keys, shown);
        let pl = mods_places();
        let heads: Vec<Group> = pl.iter().filter_map(|p| match p.what { Line::Head(c) => Some(c), _ => None }).collect();
        // the UI REVAMP (EXPERIMENTAL) head only while its rows show (UI revamp on)
        let revamp = keys.iter().any(|k| mod_opt_of(k).parent == Some("ui_revamp"));
        let want_heads = [Group::Tab(Cat::Controls), Group::Info, Group::Tab(Cat::Display), Group::UiRevamp];
        assert_eq!(heads, want_heads[..3 + revamp as usize]);
        // every row once
        let mut rows: Vec<usize> = pl.iter().filter_map(|p| match p.what { Line::Row(k) => Some(k), _ => None }).collect();
        rows.sort();
        assert_eq!(rows, (0..keys.len()).collect::<Vec<_>>());
        // sheet 1: left = CONTROLS, an empty line, INFO; right = VIEW, then VOLUME (fixed on sheet 1); sheet 2 = UI REVAMP
        // (only with UI revamp on; Agy audit 2026-12-04: with it off, MODS is one sheet)
        let last_seen = keys.contains(&"enemy_marks") as usize;
        assert_eq!(mods_sheets(), 1 + revamp as usize);
        assert_eq!(vol_head(), (0, 1, 8 + last_seen));
        for k in 0..keys.len() {
            let (sh, (x0, y0, x1, y1)) = mod_rect(k);
            assert!(y1 < Y + H - 24 && x1 < X + W - 2 && x0 > X && y0 > Y + 15, "row {k} outside the card");
            assert_eq!(mod_at(sh, x0 + 3, y0 + 3), Some(k));
        }
        let at = |w: Line| pl.iter().find(|p| p.what == w).map(|p| (p.sheet, p.col, p.line)).unwrap();
        assert_eq!((at(Line::Head(Group::Tab(Cat::Controls))), at(Line::Head(Group::Tab(Cat::Display))),
                    at(Line::Head(Group::Info))),
                   ((0, 0, 0), (0, 1, 0), (0, 0, 6)));
        if revamp {
            assert_eq!(at(Line::Head(Group::UiRevamp)), (1, 0, 0));
        }
        // the UI REVAMP head is the parent of its rows: no child mark under it
        for key in ["sector_intel", "edge_scroll", "middle_button", "view_scroll"].into_iter().filter(|_| revamp) {
            let k = keys.iter().position(|&x| x == key).unwrap();
            assert_eq!(mod_rect(k).0, 1, "{key} not on sheet 2");
            assert!(!mod_child_mark(k), "{key} draws the child mark");
        }
        // Insert #14634 todo 2: 12 lines of 9 px; the last line of a full column ends above the help well; rows touch
        assert_eq!(MOD_ROWS, 12);
        let (_, _, _, y1) = line_rect(0, MOD_ROWS - 1);
        assert!(y1 < WELL_Y && line_rect(0, MOD_ROWS).3 >= WELL_Y - 1, "{y1}");
        for l in 0..MOD_ROWS - 1 {
            assert_eq!(line_rect(0, l).3 + 1, line_rect(0, l + 1).1);
        }
    }

    /// 2026-12-04 gap after the Agy audit: the test default has UI revamp off, so the test above never sees sheet 2.
    /// Here the layout gets every row (Enemy row on, UI revamp on): 2 sheets, UI REVAMP at sheet 2 line 0, its 4 rows
    /// on sheet 2 with no child mark, VOLUME on sheet 1 under VIEW, every row inside the card.
    #[test]
    fn mods_sheet_two_with_ui_revamp_on() {
        use crate::config::Cat;
        let mut keys: Vec<&str> = vec!["qol_keys", "middle_click", "turn_warn", "turn_warn_reserve",
                                       "enemy_marks", "spotted_eye", "marks_place", "marks_shown", "hidden_spotter", "aim_chance", "item_ping",
                                       "stat_tips", "stat_progress", "item_stats", "short_text", "item_voice",
                                       "sector_intel", "edge_scroll", "middle_button", "view_scroll"];
        // the same group order as mod_keys
        keys.sort_by_key(|k| group_of(crate::config::OPTS.iter().find(|o| o.key == *k).unwrap()).rank());
        let pl = places_of(&keys);
        let at = |w: Line| pl.iter().find(|p| p.what == w).map(|p| (p.sheet, p.col, p.line)).unwrap();
        assert_eq!(sheets_of(&pl), 2);
        assert_eq!(at(Line::Head(Group::UiRevamp)), (1, 0, 0));
        assert_eq!((at(Line::Head(Group::Tab(Cat::Controls))), at(Line::Head(Group::Tab(Cat::Display))),
                    at(Line::Head(Group::Info))),
                   ((0, 0, 0), (0, 1, 0), (0, 0, 6)));
        // VOLUME on sheet 1, right column, under VIEW with Last seen shown
        assert_eq!(vol_head_of(&pl), (0, 1, 9));
        // every row once, each inside the card
        let mut rows: Vec<usize> = pl.iter().filter_map(|p| match p.what { Line::Row(k) => Some(k), _ => None }).collect();
        rows.sort();
        assert_eq!(rows, (0..keys.len()).collect::<Vec<_>>());
        for p in &pl {
            let (x0, y0, x1, y1) = line_rect(p.col, p.line);
            assert!(y1 < Y + H - 24 && x1 < X + W - 2 && x0 > X && y0 > Y + 15, "{:?} outside the card", p.what);
        }
        for key in ["sector_intel", "edge_scroll", "middle_button", "view_scroll"] {
            let k = keys.iter().position(|&x| x == key).unwrap();
            assert_eq!(at(Line::Row(k)), (1, 0, 1 + ["sector_intel", "edge_scroll", "middle_button", "view_scroll"]
                .iter().position(|&x| x == key).unwrap()), "{key}");
            let parent = crate::config::OPTS.iter().find(|o| o.key == key).unwrap().parent;
            assert!(!child_mark_in(&keys, &pl, k, parent), "{key} draws the child mark");
        }
        // Last seen is a child of Enemy row, which has no MODS row: no child mark
        let ls = keys.iter().position(|&x| x == "enemy_marks").unwrap();
        assert!(!child_mark_in(&keys, &pl, ls, Some("enemy_row")));
    }

    #[test]
    fn mods_shows_bark_pack_when_more_barks_on() {
        use crate::config::Cat;
        let mut keys: Vec<&str> = vec!["qol_keys", "middle_click", "turn_warn", "turn_warn_reserve",
                                       "spotted_eye", "marks_place", "marks_shown", "hidden_spotter", "aim_chance", "item_ping",
                                       "stat_tips", "stat_progress", "item_stats", "short_text", "item_voice",
                                       "bark_pack"];
        keys.sort_by_key(|k| group_of(crate::config::OPTS.iter().find(|o| o.key == *k).unwrap()).rank());
        let pl = places_of(&keys);
        let at = |w: Line| pl.iter().find(|p| p.what == w).map(|p| (p.sheet, p.col, p.line)).unwrap();
        let bk = keys.iter().position(|&x| x == "bark_pack").unwrap();
        assert_eq!(at(Line::Head(Group::Tab(Cat::Campaign))), (0, 1, 8));
        assert_eq!(at(Line::Row(bk)), (0, 1, 9));
        assert!(!child_mark_in(&keys, &pl, bk, Some("more_barks")));
        let o = crate::config::OPTS.iter().find(|o| o.key == "bark_pack").unwrap();
        let l = well_lines(o.help);
        assert!(l.len() <= WELL_LINES && l.iter().all(|x| x.len() <= WELL_CHARS), "{l:?}");
    }

    /// Paginate past one sheet: a tab never starts on the last line of a column, a child stays under its parent, a
    /// long list goes on to sheet 2; no two lines share a place.
    #[test]
    fn a_child_mark_needs_its_parent_on_the_sheet() {
        // Insert #15806 part 1: Last seen (enemy_marks, parent Enemy row) and Sector intel (parent UI revamp) have no
        // MODS parent row; Hidden spotter's parent Seen marks has one on the same sheet.
        let keys = mod_keys();
        for key in ["enemy_marks", "sector_intel"] {
            // Agy audit 2026-12-04: hidden while the setup-only parent is off (the test default); shown: no mark.
            match keys.iter().position(|&x| x == key) {
                Some(k) => assert!(!mod_child_mark(k), "{key} draws the child mark"),
                None => assert!(setup_parent_off(crate::config::OPTS.iter().find(|o| o.key == key).unwrap()), "{key} lost"),
            }
        }
        for key in ["hidden_spotter", "marks_place", "middle_click"] {
            let k = keys.iter().position(|&x| x == key).expect(key);
            assert!(mod_child_mark(k), "{key} lost the child mark");
        }
        for k in 0..keys.len() {
            if mod_child_mark(k) {
                assert!(keys.contains(&mod_opt(k).parent.unwrap_or("")), "{}", keys[k]);
            }
        }
        // a parent on another sheet gives no mark; on the same sheet it does
        let pl = |s0: usize, s1: usize| vec![Place { sheet: s0, col: 0, line: 0, what: Line::Row(0) },
                                             Place { sheet: s1, col: 0, line: 1, what: Line::Row(1) }];
        assert!(child_mark_in(&["a", "b"], &pl(0, 0), 1, Some("a")));
        assert!(!child_mark_in(&["a", "b"], &pl(0, 1), 1, Some("a")));
        assert!(!child_mark_in(&["a", "b"], &pl(0, 0), 1, Some("c")));
        assert!(!child_mark_in(&["a", "b"], &pl(0, 0), 1, None));
    }

    #[test]
    fn mods_layout_columns_and_sheets() {
        use crate::config::Cat;
        let g = Group::Tab;
        let mut items = vec![(g(Cat::Controls), false); 6];
        items.extend([(g(Cat::Display), false); 5]);
        items.push((g(Cat::Display), true));
        items.extend([(g(Cat::Rules), false); 12]);
        items.extend([(g(Cat::Campaign), false), (g(Cat::Campaign), true), (g(Cat::Campaign), true)]);
        let pl = mods_layout(&items);
        let mut seen = std::collections::HashSet::new();
        for p in &pl {
            assert!(p.line < MOD_ROWS && seen.insert((p.sheet, p.col, p.line)), "{:?}", p);
            if let Line::Row(k) = p.what {
                if items[k].1 {
                    let up = pl.iter().find(|q| q.what == Line::Row(k - 1)).unwrap();
                    assert_eq!((up.sheet, up.col, up.line + 1), (p.sheet, p.col, p.line), "child {k} split");
                }
            }
            if let Line::Head(_) = p.what {
                assert!(p.line + 1 < MOD_ROWS, "a head on the last line");
            }
        }
        assert_eq!(pl.len(), items.len() + 4);
        assert!(pl.iter().map(|p| p.sheet).max() == Some(1), "no sheet 2");
        // MAP (6 rows + head) does not fit under CONTROLS (7 lines): it starts the right column
        assert_eq!(pl.iter().find(|p| p.what == Line::Head(g(Cat::Display))).map(|p| (p.col, p.line)), Some((1, 0)));
    }

    /// Insert #15806 part 3: groups that fit no single sheet pack sheet by sheet (whole groups, the most that fit in
    /// order, the shortest longer column); a group never splits.
    #[test]
    fn mods_layout_packs_sheet_by_sheet() {
        use crate::config::Cat;
        let g = Group::Tab;
        // 4 + 7 + 5 + 4 rows: CONTROLS + INFO left (12 lines), VIEW right; UI REVAMP alone on sheet 2
        let mut items = vec![(g(Cat::Controls), false); 4];
        items.extend([(g(Cat::Display), false); 7]);
        items.extend([(Group::Info, false); 5]);
        items.extend([(Group::UiRevamp, false); 4]);
        let pl = mods_layout(&items);
        let head = |w: Group| pl.iter().find(|p| p.what == Line::Head(w)).map(|p| (p.sheet, p.col, p.line)).unwrap();
        assert_eq!([head(g(Cat::Controls)), head(g(Cat::Display)), head(Group::Info), head(Group::UiRevamp)],
                   [(0, 0, 0), (0, 1, 0), (0, 0, 6), (1, 0, 0)]);
        assert_eq!(pl.len(), items.len() + 4);
        let mut seen = std::collections::HashSet::new();
        assert!(pl.iter().all(|p| p.line < MOD_ROWS && seen.insert((p.sheet, p.col, p.line))));
        // each group's rows stay in its head's column, right under it
        for (i, it) in items.iter().enumerate() {
            let r = pl.iter().find(|p| p.what == Line::Row(i)).unwrap();
            let h = head(it.0);
            assert_eq!((r.sheet, r.col), (h.0, h.1), "row {i}");
        }
        assert_eq!(vol_head_of(&pl), (0, 1, 9));
    }

    #[test]
    fn mods_layout_edge_cases() {
        // mutant hardening 2026-12-04: synthetic group sizes that pick other code paths than the real page
        let g = |n: usize, c: crate::config::Cat| vec![(Group::Tab(c), false); n];
        use crate::config::Cat::{Controls as A, Display as B, Rules as C};
        let head = |pl: &[Place], w: Group| pl.iter().find(|p| p.what == Line::Head(w)).map(|p| (p.sheet, p.col, p.line)).unwrap();
        let row = |pl: &[Place], i: usize| pl.iter().find(|p| p.what == Line::Row(i)).map(|p| (p.sheet, p.col, p.line)).unwrap();
        // 11 + 2 + 2 rows: a group of MOD_ROWS - 1 rows still packs (an empty line before C; the flow has none)
        let it = [g(11, A), g(2, B), g(2, C)].concat();
        assert_eq!(head(&mods_layout(&it), Group::Tab(C)), (0, 1, 4));
        // a group of MOD_ROWS rows: the flow splits it over 2 columns
        let it = [g(12, A), g(2, B)].concat();
        let pl = mods_layout(&it);
        assert_eq!((row(&pl, 10), row(&pl, 11), head(&pl, Group::Tab(B))), ((0, 0, 11), (0, 1, 0), (0, 1, 1)));
        // 1 + 1 + 5 rows: the split with the shortest longer column (A + B left 5 lines, C right 6), not the shortest left
        let pl = mods_layout(&[g(1, A), g(1, B), g(5, C)].concat());
        assert_eq!([head(&pl, Group::Tab(A)), head(&pl, Group::Tab(B)), head(&pl, Group::Tab(C))], [(0, 0, 0), (0, 0, 3), (0, 1, 0)]);
        // 5 + 5 + 5 rows: two groups in one column need 13 lines (an empty line between): C goes to sheet 2
        let pl = mods_layout(&[g(5, A), g(5, B), g(5, C)].concat());
        assert_eq!([head(&pl, Group::Tab(A)), head(&pl, Group::Tab(B)), head(&pl, Group::Tab(C))], [(0, 0, 0), (0, 1, 0), (1, 0, 0)]);
    }

    #[test]
    fn group_names() {
        assert_eq!(Group::UiRevamp.name(), "UI REVAMP (EXPERIMENTAL)");
        assert_eq!(Group::Tab(crate::config::Cat::Display).name(), "VIEW");
    }

    #[test]
    fn child_mark_finds_the_parent_row() {
        // a: sheet 1, b and c: sheet 0; c's parent b is on its sheet, a is not
        let mut pl = vec![Place { sheet: 0, col: 1, line: 0, what: Line::Head(Group::UiRevamp) }];
        pl.extend([(0, 1), (1, 0), (2, 0)].map(|(r, sheet)| Place { sheet, col: 0, line: r, what: Line::Row(r) }));
        let keys = ["a", "b", "c"];
        assert!(child_mark_in(&keys, &pl, 2, Some("b")));
        assert!(!child_mark_in(&keys, &pl, 2, Some("a")));
        assert!(!child_mark_in(&keys, &pl, 2, Some("x")));
        assert!(!child_mark_in(&keys, &pl, 2, None));
    }

    #[test]
    fn mods_alone_needs_a_mods_only_parent_on() {
        assert!(mods_alone_if(false, true));
        assert!(!mods_alone_if(true, true) && !mods_alone_if(false, false) && !mods_alone_if(true, false));
        // ui_revamp owns MODS-only rows (Edge scroll ...); fullscreen owns none
        // (item_voice is on in 1.13b: on in every case but the last)
        let on = |k: &'static str| move |o: &crate::config::Opt| usize::from(o.key == k || o.key == "item_voice");
        assert!(mods_only_parent_on_by(on("ui_revamp")));
        assert!(mods_only_parent_on_by(on("turn_warn")));
        assert!(!mods_only_parent_on_by(on("fullscreen")));
        assert!(!mods_only_parent_on_by(on("item_voice")));
        assert!(mods_only_parent_on_by(|_| 0), "Item voice muted: the page stays in reach");
    }

    #[test]
    fn sheet_step_wraps() {
        // 3 sheets: a 2-sheet card hides `+ n - 1` -> `- n - 1` style faults
        assert_eq!([0, 1, 2].map(|k| sheet_step(k, 3, true)), [1, 2, 0]);
        assert_eq!([0, 1, 2].map(|k| sheet_step(k, 3, false)), [2, 0, 1]);
        assert_eq!(sheet_step(0, 1, false), 0);
    }

    #[test]
    fn mouse_wheel_steps() {
        // Insert #14709 part 3: MODS: a notch = Up / Down (sheet follows the mark), Shift = the sheet step (wrap);
        // other pages: Shift = Left / Right page step, a plain notch nothing; qol_keys off or a drag: nothing.
        let n = mod_keys().len();
        let mut c = Card { page: MODS, ..Card::default() };
        assert_eq!(c.wheel_on(true, true, false), Act::Redraw);
        assert_eq!(c.sel, Some(0));
        c.wheel_on(true, true, false);
        assert_eq!(c.sel, Some(1), "one notch = one row, not two");
        c.wheel_on(true, false, false);
        c.wheel_on(true, false, false);
        assert_eq!(c.sel, Some(n + VOL_ROWS - 1));
        assert_eq!(c.sheet, mod_rect(n + VOL_ROWS - 1).0);
        let m = mods_sheets();
        c.sheet = 0;
        assert_eq!(c.wheel_on(true, true, true), Act::Redraw);
        assert_eq!((c.sheet, c.sel), (1 % m, None));
        c.wheel_on(true, false, true);
        c.wheel_on(true, false, true);
        assert_eq!(c.sheet, (m - 1) % m, "Shift + up from sheet 0 wraps to the last sheet");
        assert_eq!(c.wheel_on(false, true, false), Act::None);
        assert_eq!(c.sel, None);
        c.drag = Some(0);
        assert_eq!(c.wheel_on(true, true, false), Act::None);
        let mut c = Card { page: 0, ..Card::default() };
        assert_eq!(c.wheel_on(true, true, false), Act::None);
        assert_eq!(c.wheel_on(true, true, true), Act::Page(1));
        assert_eq!(c.wheel_on(true, false, true), Act::Page(0));
        assert_eq!(c.wheel_on(false, true, true), Act::None);
    }

    /// Addendum #14250 todo 1: Up / Down move the row mark (wrapping), Enter flips the marked row, a click on a row
    /// flips and marks it; Right leaves the page and drops the mark; a click inside the card off a row does nothing.
    /// Insert #14910 Part B (#87 H card): Esc and Enter from each page and state. Esc and H close from every page,
    /// sheet and row mark (and flip nothing); Enter does nothing on KEYS / MOUSE / MERCS and on MODS with no mark or a
    /// VOLUME row marked, and flips the marked switch row on MODS (no page change).
    #[test]
    fn esc_and_enter_from_each_page() {
        let n = row_count();
        let switch = (0..n).find(|&k| vol_row(k).is_none()).expect("a switch row");
        let vol = (0..n).find(|&k| vol_row(k).is_some()).expect("a VOLUME row");
        for page in 0..PAGES.len() {
            for sel in [None, Some(switch), Some(vol), Some(n - 1)] {
                let sel = if page == MODS { sel } else { None };
                let mk = || Card { page, sel, sheet: sel.map_or(0, |k| mod_rect(k).0), ..Card::default() };
                for k in [Key::Escape, Key::H] {
                    let mut c = mk();
                    assert_eq!(c.key(k), Act::Close, "{k:?} on page {page} sel {sel:?}");
                    assert_eq!((c.page, c.sel), (page, sel), "{k:?} on page {page}: no state change");
                }
                let mut c = mk();
                let want = match sel {
                    Some(s) if page == MODS && vol_row(s).is_none() => Act::Flip(s),
                    _ => Act::None,
                };
                assert_eq!(c.key(Key::Enter), want, "Enter on page {page} sel {sel:?}");
                assert_eq!((c.page, c.sel), (page, sel), "Enter on page {page}: no state change");
            }
        }
    }

    #[test]
    fn mods_page_keys_and_clicks() {
        let n = mod_keys().len();
        let mut c = Card { page: MODS, sel: None, sheet: 0, ..Card::default() };
        assert_eq!(c.key(Key::Enter), Act::None);
        assert_eq!(c.key(Key::Down), Act::Redraw);
        assert_eq!(c.sel, Some(0));
        assert_eq!(c.key(Key::Up), Act::Redraw);
        assert_eq!(c.sel, Some(n + VOL_ROWS - 1), "Up from the first row = the last VOLUME row");
        assert_eq!(c.key(Key::Enter), Act::None, "Enter on a VOLUME row");
        for _ in 0..VOL_ROWS {
            c.key(Key::Up);
        }
        assert_eq!(c.sel, Some(n - 1));
        assert_eq!(c.key(Key::Enter), Act::Flip(n - 1));
        let (sh, (x0, y0, _, _)) = mod_rect(4);
        c.sheet = sh;
        assert_eq!(c.press(true, x0 + 3, y0 + 3), Act::Flip(4));
        assert_eq!(c.sel, Some(4));
        assert_eq!(c.press(true, X + 10, Y + H - 22), Act::None, "a press on the hint line");
        let (x0, y0, ..) = tab_rects()[MODS];
        assert_eq!(c.press(true, x0 + 1, y0 + 1), Act::Redraw, "the lit MODS tab = next sheet");
        assert_eq!((c.page, c.sheet), (MODS, (sh + 1) % mods_sheets()));
        assert_eq!(c.key(Key::Right), Act::Page(0));
        assert_eq!(c, Card { page: 0, sel: None, sheet: 0, ..Card::default() });
        assert_eq!(c.key(Key::Down), Act::None);
    }

    /// Insert #14638 proof: level <-> number for cap 100 and 127 (0, 1 step, 10 steps, a key value between steps).
    #[test]
    fn volume_levels() {
        for cap in [100, 127] {
            assert_eq!(level_value(cap, 0), 0);
            assert_eq!(level_value(cap, VOL_STEPS), cap);
            for k in 0..=VOL_STEPS {
                assert_eq!(nearest_level(cap, level_value(cap, k)), k, "cap {cap} level {k}");
            }
        }
        assert_eq!(level_value(100, 1), 10);
        assert_eq!(level_value(127, 1), 13);
        assert_eq!(level_value(127, 5), 64);
        assert_eq!(nearest_level(100, 99), 10);
        assert_eq!(nearest_level(100, 94), 9);
        assert_eq!(nearest_level(100, 71), 7);
        assert_eq!(nearest_level(127, 70), 6);
        let (tx0, tx1) = vol_track(161);
        assert_eq!((tx0, tx1), (197, 247));
        assert_eq!(level_at(tx0, tx1, tx0 - 5), 0);
        assert_eq!(level_at(tx0, tx1, (tx0 + tx1) / 2), 5);
        assert_eq!(level_at(tx0, tx1, tx1 + 3), VOL_STEPS);
        assert_eq!(level_at(tx0, tx1, tx0 + 2), 0);
        assert_eq!(level_at(tx0, tx1, tx0 + 3), 1);
    }

    /// Insert #14638: the VOLUME group (a head, MUSIC, SOUND) fits in one column under the switch rows, above the well;
    /// a press on the middle of the SOUND track = level 5 and a drag start; Left / Right on a marked row step one level;
    /// the gauge and the key send the same master value; the help fits the well and draws the `+` glyph.
    #[test]
    fn volume_rows() {
        let _lock = crate::sound::TEST_FIX_MASK.lock().unwrap_or_else(|e| e.into_inner());
        let n = mod_keys().len();
        let (sheet, col, line) = vol_head();
        // Insert #15806 part 3: a fixed place on sheet 1: the right column, an empty line under VIEW.
        assert_eq!((sheet, col), (0, 1), "the right column of sheet 1");
        assert!(line + 1 + VOL_ROWS <= MOD_ROWS);
        // Agy audit 2026-12-04: Last seen (enemy_marks) is hidden with Enemy row off (the test default): one line less.
        let last_seen = mod_keys().contains(&"enemy_marks") as usize;
        assert_eq!(line, 8 + last_seen);
        assert!(!mods_places().iter().any(|p| p.sheet == sheet && p.col == col && p.line >= line), "under the rows");
        let (old, master) = (crate::sound::volumes(), crate::sound::digital_master());
        crate::sound::set_volumes(crate::sound::Volumes { music: 99, sound: 70 });
        let (sh, (x0, y0, _, _)) = mod_rect(n + 1);
        let mut c = Card { page: MODS, sheet: sh, ..Card::default() };
        let (tx0, tx1) = vol_track(x0);
        assert_eq!(mod_at(sh, tx0, y0 + 3), Some(n + 1));
        assert_eq!(c.press(true, (tx0 + tx1) / 2, y0 + 3), Act::Vol(1, 5));
        assert_eq!((c.sel, c.drag), (Some(n + 1), Some(1)));
        assert_eq!(c.drag_to(tx1), Some(Act::Vol(1, 10)));
        assert_eq!(c.drag_to(tx0 + 35), None, "level 7 = the number 70 now: no change");
        c.release();
        assert_eq!(c.drag_to(tx1), None);
        assert_eq!(c.key(Key::Right), Act::Vol(1, 8));
        assert_eq!(c.key(Key::Left), Act::Vol(1, 6));
        c.sel = Some(n);
        assert_eq!(c.key(Key::Right), Act::Vol(0, 10), "99 = nearest level 10");
        assert_eq!(c.key(Key::Left), Act::Vol(0, 9));
        // the gauge sends what a key sends
        assert_eq!(set_level(1, 5), 50);
        assert_eq!((crate::sound::volumes().sound, crate::sound::digital_master()), (50, 50));
        crate::sound::press_volume_key(b'.');
        assert_eq!((crate::sound::volumes().sound, crate::sound::digital_master()), (51, 51));
        assert_eq!(set_level(1, 7), 70);
        assert_eq!(crate::sound::digital_master(), 70);
        assert_eq!(set_level(0, 3), 30);
        assert_eq!(crate::sound::volumes().music, 30);
        assert_eq!(flip(n), None);
        crate::sound::set_volumes(old);
        crate::sound::set_digital_master(master);
        for j in 0..VOL_ROWS {
            let l = well_lines(&mods_help(n + j));
            assert!(l.len() <= WELL_LINES && l.iter().all(|x| x.len() <= WELL_CHARS), "{l:?}");
            assert!(mods_help(n + j).starts_with(VOL_NAMES[j]));
        }
        // Insert #15216: the VOLUME help names data only; the keys are in the KEYS list (rows "+ -" and ". ,").
        assert!(!mods_help(n).contains("click") && !mods_help(n + 1).contains("keys"), "no key words in the VOLUME help");
        assert!(ROWS.iter().any(|r| r.key == "+ -") && ROWS.iter().any(|r| r.key == ". ,"), "volume keys in the KEYS list");
    }

    /// Mutants 2026-11-29: the VOLUME place and the sheet count for other layouts, the VOLUME row rectangles, the
    /// value of a variable, the slot picture's merc range.
    #[test]
    fn volume_place_rules() {
        let row = |sheet, col, line| Place { sheet, col, line, what: Line::Row(0) };
        // empty layout: line 0 of the right column, one sheet
        assert_eq!(vol_head_of(&[]), (0, 1, 0));
        assert_eq!(sheets_of(&[]), 1);
        // right column used to line 3: an empty line, then the head on line 5
        assert_eq!(vol_head_of(&[row(0, 1, 3)]), (0, 1, 5));
        // the head + 2 rows need 3 lines after the empty one: the last line that still fits, then the left column
        let fit = MOD_ROWS - 1 - VOL_ROWS;
        assert_eq!(vol_head_of(&[row(0, 1, fit - 2)]), (0, 1, fit));
        assert_eq!(vol_head_of(&[row(0, 1, fit - 1)]), (0, 0, 0));
        // both columns of sheet 0 full: sheet 1 (empty there), and the count holds the VOLUME sheet
        let full = [row(0, 1, MOD_ROWS - 1), row(0, 0, MOD_ROWS - 1)];
        assert_eq!(vol_head_of(&full), (1, 0, 0));
        assert_eq!(sheets_of(&full), 2);
        // rows on sheets 0 and 1, VOLUME fits sheet 0: 2 sheets
        assert_eq!(sheets_of(&[row(0, 0, 0), row(1, 0, 0)]), 2);
        // the VOLUME rows lie under the head, one line each; past them no VOLUME row
        let n = mod_keys().len();
        let (sheet, col, line) = vol_head();
        assert_eq!(mod_rect(n), (sheet, line_rect(col, line + 1)));
        assert_eq!(mod_rect(n + 1), (sheet, line_rect(col, line + 2)));
        assert_eq!((vol_row(n - 1), vol_row(n), vol_row(n + 1), vol_row(n + VOL_ROWS)), (None, Some(0), Some(1), None));
        // a variable value picks its index; unknown or none = the default
        let o = crate::config::OPTS.iter().find(|o| o.values.len() >= 2 && !o.env.is_empty()).unwrap();
        let other = (o.default + 1) % o.values.len();
        assert_eq!(crate::config::index_of(o, Some(o.values[other].1)) as usize, other);
        assert_eq!(crate::config::index_of(o, Some("no such value")) as usize, o.default);
        assert_eq!(crate::config::index_of(o, None) as usize, o.default);
        // the well wraps a line only past WELL_CHARS: exactly WELL_CHARS characters stay on one line
        let a = "a".repeat(WELL_CHARS - 2);
        assert_eq!(well_lines(&format!("{a} b")), vec![format!("{a} b")]);
        assert_eq!(well_lines(&format!("{a}a b")), vec![format!("{a}a"), "b".to_string()]);
        // slot picture: mercs 0..7, none past 7
        let buf: Vec<u8> = (0..320 * 200).map(|i| (i % 251) as u8).collect();
        assert!(slot_pic(&buf, 0).is_some() && slot_pic(&buf, 7).is_some() && slot_pic(&buf, 8).is_none());
        for m in [0u8, 5] {
            let (sx, sy) = panel::slot_origin(m);
            let pic = slot_pic(&buf, m).unwrap();
            assert_eq!(pic.len(), 48 * 42);
            for (x, y) in [(0, 0), (47, 0), (0, 41), (47, 41), (13, 7)] {
                assert_eq!(pic[y * 48 + x], buf[(sy as usize + y) * 320 + sx as usize + x], "merc {m} ({x}, {y})");
            }
        }
        // each switch row shows the help of its own option (the "Needs" form when its parent is off)
        for k in 0..n {
            let i = crate::config::OPTS.iter().position(|o| o.key == mod_keys()[k]).unwrap();
            let h = mods_help(k);
            assert!(h == crate::config::opt_help(i, false) || h == crate::config::opt_help(i, true), "row {k}");
            assert!(h.ends_with(crate::config::OPTS[i].help), "row {k}");
        }
        // page columns and tab rectangles: 4 px per letter, 9 px apart, from X + 5
        assert_eq!((col_x(0, 0), col_x(0, 1), col_x(1, 1), col_x(1, 0)), (X + 4, X + 110, X + 4, X + 4));
        let t = tab_rects();
        let w0 = 4 * PAGES[0].len() as i32;
        assert_eq!(t[0], (X + 3, Y + 3, X + 5 + w0 + 1, Y + 12));
        let x1 = X + 5 + w0 + 9;
        assert_eq!(t[1], (x1 - 2, Y + 3, x1 + 4 * PAGES[1].len() as i32 + 1, Y + 12));
    }

    /// Mutants 2026-11-29: the card's input rules (row mark wrap, page wrap, card edges, presses on other pages,
    /// hover change, when H opens the card).
    #[test]
    fn card_input_edges() {
        let n = row_count();
        let mut c = Card { page: MODS, ..Card::default() };
        assert_eq!(c.key(Key::Up), Act::Redraw);
        assert_eq!(c.sel, Some(n - 1), "Up with no mark = the last row");
        assert_eq!(c.key(Key::Up), Act::Redraw);
        assert_eq!(c.sel, Some(n - 2));
        c.sel = Some(n - 1);
        c.key(Key::Down);
        assert_eq!(c.sel, Some(0), "Down wraps to the first row");
        c.key(Key::Down);
        assert_eq!(c.sel, Some(1));
        c.key(Key::Up);
        c.key(Key::Up);
        assert_eq!(c.sel, Some(n - 1), "Up wraps to the last row");
        // pages wrap both ways
        assert_eq!((key(0, Key::Left), key(PAGES.len() - 1, Key::Right)), (Act::Page(PAGES.len() - 1), Act::Page(0)));
        assert_eq!((key(1, Key::Left), key(1, Key::Right)), (Act::Page(0), Act::Page(2)));
        // inside the card = nothing, the first pixel outside each edge = close
        assert_eq!((press(false, X, Y), press(false, X + W - 1, Y + H - 1)), (Act::None, Act::None));
        assert_eq!((press(false, X + W, Y + 20), press(false, X + 20, Y + H)), (Act::Close, Act::Close));
        assert_eq!((press(false, X - 1, Y + 20), press(false, X + 20, Y - 1)), (Act::Close, Act::Close));
        // a right press on a MODS row does not flip it; a press on the MODS tab from another page opens sheet 0
        let (sh, (x0, y0, _, _)) = mod_rect(0);
        let mut c = Card { page: MODS, sheet: sh, ..Card::default() };
        assert_eq!(c.press(false, x0 + 2, y0 + 3), Act::None);
        assert_eq!(c.sel, None);
        let tab = tab_rects()[MODS];
        let mut c = Card { page: 0, ..Card::default() };
        assert_eq!(c.press(true, tab.0 + 2, tab.1 + 2), Act::Page(MODS));
        assert_eq!((c.page, c.sheet, c.sel), (MODS, 0, None));
        // hover: a MODS row only on the MODS page; true only when the picture changes
        let mut c = Card { page: 0, sheet: sh, ..Card::default() };
        assert!(!c.hover_at(x0 + 2, y0 + 3), "KEYS page: no row hover, nothing changes");
        assert_eq!(c.hover, None);
        c.page = MODS;
        assert!(c.hover_at(x0 + 2, y0 + 3));
        assert_eq!(c.hover, Some(0));
        assert!(!c.hover_at(x0 + 3, y0 + 3), "same row: no change");
        // H opens the card only with every condition met
        assert!(may_open_if(true, true, 1, false, false, false, false));
        for i in 0..7 {
            // g(j) = condition j met; condition i alone is not met
            let g = |j: usize| j != i;
            let opt = if g(2) { 1 } else { 0 };
            assert!(!may_open_if(g(0), g(1), opt, !g(3), !g(4), !g(5), !g(6)), "condition {i}");
        }
    }

    /// Insert #14397 todo 2.1: H opens the page of the last close (program run only).
    #[test]
    fn card_keeps_its_page() {
        let c = Card { page: MERCS, sel: Some(1), sheet: 0, ..Card::default() };
        c.closed();
        assert_eq!(Card::open(), Card { page: MERCS, sel: None, sheet: 0, ..Card::default() });
        Card::default().closed();
        assert_eq!(Card::open().page, 0);
    }

    /// Insert #14228 proof: a mod that is off shows no row; on = its row, under the MODS ON line.
    #[test]
    fn mod_rows_follow_the_switches() {
        let off = Switches::default();
        let (b, m) = rows(0, 1, &off);
        assert_eq!(b.len(), 11);
        assert!(m.is_empty(), "rows of a mod that is off: {:?}", m.iter().map(|r| r.key).collect::<Vec<_>>());
        assert!(rows(1, 0, &off).1.is_empty());
        let on = Switches { item_ping: true, ..off };
        assert_eq!(rows(0, 1, &on).1.iter().map(|r| r.key).collect::<Vec<_>>(), ["R"]);
        let row = Switches { enemy_row: true, ..off };
        assert_eq!(rows(0, 1, &row).1.iter().map(|r| r.key).collect::<Vec<_>>(), ["SHIFT+ENTER"]);
        // #98 Insert #15468: with ui_revamp on, PgUp / PgDn leave the 1.13b rows and show as MAP ZOOM under MODS ON.
        let rv = Switches { ui_revamp: true, ..off };
        let (b, m) = rows(0, 1, &rv);
        assert_eq!((b.len(), m.iter().map(|r| (r.key, r.words)).collect::<Vec<_>>()), (10, vec![("PGUP PGDN", "MAP ZOOM")]));
        assert!(rows(0, 1, &off).0.iter().any(|r| r.words == "VIEW MODE"));
        let all = Switches { qol_keys: true, aim_chance: true, stat_tips: true, spotted_eye: true, hold_hint: true,
                             item_ping: true, enemy_row: true, burst: true, ui_revamp: true };
        assert_eq!(rows(1, 0, &all).1.len(), 5);
        let uzi = Switches { burst: true, ..off };
        assert_eq!(rows(1, 0, &uzi).1.iter().map(|r| r.key).collect::<Vec<_>>(), ["B, LEFT ON III"]);
    }

    /// Every row fits the card: no row past the footer line, no text past the card's right edge.
    #[test]
    fn rows_fit_the_card() {
        let all = Switches { qol_keys: true, aim_chance: true, stat_tips: true, spotted_eye: true, hold_hint: true,
                             item_ping: true, enemy_row: true, burst: true, ui_revamp: true };
        for page in 0..PAGES.len() {
            for col in 0..2u8 {
                let (b, m) = rows(page, col, &all);
                let y_last = Y + 20 + ROW * (b.len() as i32 - 1) + if m.is_empty() { 0 } else { 11 + ROW * m.len() as i32 };
                assert!(y_last + 6 < Y + H - 13, "page {page} col {col}: last row at {y_last}");
                let end = if page == 0 && col == 0 { X + 108 } else { X + W - 3 };
                for r in b.iter().chain(m.iter()) {
                    assert!(r.key.len() as i32 <= key_chars(page, col) - 1 || r.key.len() as i32 == key_chars(page, col) && page == 0,
                            "key {:?} too wide", r.key);
                    let x = col_x(page, col) + 5 + 4 * key_chars(page, col) + 4 * r.words.len() as i32;
                    assert!(x <= end, "page {page} row {:?} ends at {x} > {end}", r.words);
                }
            }
        }
        // the MERCS page marks (key at X + 73, words at X + 129, 4 px a character, as above)
        for (k, t) in MARK_ROWS {
            assert!(X + 73 + 4 * k.len() as i32 + 4 <= X + 129, "mark key {k:?} too wide");
            assert!(X + 129 + 4 * t.len() as i32 <= X + W - 3, "mark row {t:?} too wide");
        }
    }

    /// Each row names keys.tsv rows of the tactical screen (docs/help/keys.tsv, the player's key list).
    #[test]
    fn every_row_has_a_keys_tsv_row() {
        let tsv = include_str!("../../../docs/help/keys.tsv");
        let keys: Vec<&str> = tsv
            .lines()
            .filter_map(|l| {
                let mut c = l.split('\t');
                let screen = c.next()?;
                screen.starts_with("Tactical").then(|| c.next()).flatten()
            })
            .collect();
        for r in ROWS {
            assert!(!r.tsv.is_empty(), "row {:?} names no keys.tsv row", r.key);
            for k in r.tsv {
                assert!(keys.contains(k), "row {:?}: no keys.tsv Tactical row {:?}", r.key, k);
            }
        }
        assert!(keys.iter().any(|k| k.starts_with("H (Help card")), "keys.tsv has no H row");
    }

    #[test]
    fn input_rules() {
        assert_eq!(key(0, Key::H), Act::Close);
        assert_eq!(key(0, Key::Escape), Act::Close);
        assert_eq!(key(0, Key::Right), Act::Page(1));
        assert_eq!(key(0, Key::Left), Act::Page(PAGES.len() - 1));
        assert_eq!(key(1, Key::Other), Act::None);
        let (x0, y0, ..) = tab_rects()[1];
        assert_eq!(press(true, x0 + 1, y0 + 1), Act::Page(1));
        assert_eq!(press(false, x0 + 1, y0 + 1), Act::None);
        assert_eq!(press(true, X + 100, Y + 100), Act::None, "a press inside the card closed it");
        assert_eq!(press(false, X + 100, Y + 100), Act::None);
        assert_eq!(press(true, X - 1, Y + 100), Act::Close);
        assert_eq!(press(false, X + 100, Y + H), Act::Close);
    }

    /// #107 Insert #15255 slice 1 step 5 (mocks 5 / 6): the LOG tab after MODS only with the mod on; SHOW rows in the
    /// left column, WINDOW + DEBUG rows in the right column, the DEBUG section only with DEBUG on; Up / Down skip the
    /// hidden rows; Enter flips the marked row.
    #[test]
    fn log_tab_rows_and_keys() {
        assert_eq!(page_names_if(false), PAGES.to_vec());
        assert_eq!(page_names_if(true), ["KEYS", "MOUSE", "MERCS", "MODS", "LOG"]);
        assert_eq!(page_names_if(true)[LOG], LOG_TAB);
        let t = tab_rects_of(&page_names_if(true));
        assert_eq!(t.len(), 5);
        assert!(t[4].0 > t[3].2 && t[4].2 < X + W - 4, "LOG tab right of MODS, inside the card: {:?}", t[4]);
        assert_eq!((key_of(LOG, 5, Key::Right), key_of(0, 5, Key::Left)), (Act::Page(0), Act::Page(LOG)));
        assert_eq!(page_name(LOG), "LOG");
        // mock 5 places
        assert_eq!(log_place(0, false), Some((0, 1)));
        assert_eq!(log_place(4, false), Some((0, 5)));
        assert_eq!(log_place(5, false), Some((1, 1)));
        assert_eq!(log_place(6, false), Some((1, 2)));
        assert_eq!(log_place(7, false), Some((1, 3)), "SPAN under DEBUG, above the DEBUG head");
        assert_eq!(log_place(7, true), Some((1, 3)));
        assert_eq!(log_place(8, false), None);
        // mock 6: WALK under the DEBUG head (line 4), AI on line 10 (RANDOM went out 2026-12-05), inside the rows of a column
        assert_eq!(log_place(8, true), Some((1, 5)));
        assert_eq!(log_place(13, true), Some((1, 10)));
        assert!(11 < MOD_ROWS);
        assert_eq!(log_rows(false), (0..8).collect::<Vec<_>>());
        assert_eq!(log_rows(true), (0..14).collect::<Vec<_>>());
        let (x0, y0, _, _) = line_rect(1, 10);
        assert_eq!((log_at(true, x0 + 2, y0 + 2), log_at(false, x0 + 2, y0 + 2)), (Some(13), None));
        let (x0, y0, _, _) = line_rect(1, 3);
        assert_eq!((log_at(true, x0 + 2, y0 + 2), log_at(false, x0 + 2, y0 + 2)), (Some(7), Some(7)));
        let (x0, y0, _, _) = line_rect(0, 1);
        assert_eq!(log_at(false, x0, y0), Some(0));
        let (x0, y0, _, _) = line_rect(0, 0);
        assert_eq!(log_at(false, x0 + 2, y0 + 2), None, "a head is no row");
        // keys
        let mut c = Card { page: LOG, ..Card::default() };
        let off = log_rows(false);
        assert_eq!(c.log_key(&off, Key::Down), Some(Act::Redraw));
        assert_eq!(c.sel, Some(0));
        assert_eq!(c.log_key(&off, Key::Up), Some(Act::Redraw));
        assert_eq!(c.sel, Some(7), "wrap to SPAN, the last shown row");
        assert_eq!(c.log_key(&off, Key::Down), Some(Act::Redraw));
        assert_eq!(c.sel, Some(0));
        assert_eq!(c.log_key(&off, Key::Enter), Some(Act::LogFlip(0)));
        assert_eq!(c.log_key(&off, Key::Left), None);
        let mut c = Card { page: LOG, sel: Some(13), ..Card::default() };
        assert_eq!(c.log_key(&off, Key::Down), Some(Act::Redraw));
        assert_eq!(c.sel, Some(0), "a hidden mark starts again at the top");
        assert_eq!(Card { page: LOG, ..Card::default() }.log_key(&off, Key::Enter), None);
        // labels as mock 5 / 6
        let words: Vec<&str> = LOG_ROWS.iter().map(|r| r.0).collect();
        assert_eq!(words, ["FIGHT", "SHOTS", "ROLLS", "SPEECH", "MESSAGES", "LOG WINDOW", "DEBUG", "SPAN", "WALK", "SIGHT",
                           "AP", "HP", "ITEMS", "AI"]);
        let sw: Vec<LogSw> = LOG_ROWS.iter().map(|r| r.1).collect();
        assert_eq!((sw[5], sw[7]), (LogSw::Window, LogSw::Span));
        // SPAN cycles TURN SECTOR DAY ALL, then TURN again
        use crate::eventlog::Span;
        assert_eq!(Span::EACH.map(next_span), [Span::Sector, Span::Day, Span::All, Span::Turn]);
        for (r, w) in LOG_ROWS.iter().enumerate().filter(|(r, _)| *r != 5 && *r != 7) {
            let LogSw::Filter(i) = w.1 else { panic!() };
            assert_eq!(crate::eventlog::SWITCHES[i].to_ascii_uppercase(), w.0, "row {r}");
        }
    }
}
