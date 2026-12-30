//! The tactical screen (docs/spec/panel.md "The tactical screen"): the 8 merc slots and the map view in one
//! 320 x 200 picture, the face buffers filled at sector entry, and the mouse areas of the slots.
use crate::panel::{self, Painter, SlotEnv, PH, PW};
use crate::soldier::REC;
use crate::world::World;
use crate::{common, tileset_data};

/// Where the map view goes in the screen (the view is 14 x 12 tiles = 224 x 168 pixels).
pub const VIEW_X: i32 = 48;
pub const VIEW_Y: i32 = 14;

/// Slot origin of slot k (0..7).
pub fn slot_origin(k: usize) -> (i32, i32) {
    (if k < 4 { 0 } else { 272 }, 14 + 42 * (k as i32 % 4))
}

/// The #73 `stat_tips` setting (JA1_STAT_TIPS = 1), read once.
pub fn stat_tips_on() -> bool {
    crate::config::on(crate::config::STAT_TIPS)
}

use crate::host::Ja1WorldExt;
use ja1logic::ffi::ja1_stat_penalty;

unsafe extern "C" fn no_random(_: *mut std::ffi::c_void, _: i32) -> i32 {
    0
}
unsafe extern "C" fn no_call(_: *mut std::ffi::c_void, _: i32, _: *const i32, _: i32, _: *mut u8, _: i32) -> u32 {
    0
}

/// #73: the points of agility, dexterity and wisdom that slot k lost today (World::day_stats against the record
/// now; 0 when the slot holds another merc than at the start of the day).
pub fn stats_lost(w: &World, k: usize) -> [i32; 3] {
    let (Some(r), Some(d)) = (w.soldiers.get(k * REC..(k + 1) * REC), w.day_stats.get(k)) else { return [0; 3] };
    lost_of(r, d)
}

/// #73: the points of agility, dexterity and wisdom that record `r` lost against its day_stats entry `d` (0 when
/// `d` names another merc).
pub fn lost_of(r: &[u8], d: &[u8; 12]) -> [i32; 3] {
    if r.len() < REC || r[0x16E..0x16E + 9] != d[..9] {
        return [0; 3];
    }
    std::array::from_fn(|i| (d[9 + i] as i32 - r[0x18B + i] as i32).max(0))
}

/// #76 Insert #14330: a perk part of max AP (Turtle's Bastion, a nervous merc alone) in the #73 rows `rows` of record
/// `r` with ja1_stat_penalty numbers `pen`: AP/TURN blue and a cause row after it. Perk part = AP per turn - the
/// floored step 4 (out[1] - out[2] - out[3]). Nothing with merc_perks off or perk_display off.
pub fn perk_ap_rows(r: &[u8], pen: &[i32; 7], rows: &mut Vec<(&'static str, String, u8)>) {
    let extra = pen[0] - (pen[1] - pen[2] - pen[3]);
    if ja1logic::perks::merc_perks_on() && ja1logic::perks::perk_display() != 2 && extra > 0 && !rows.is_empty() {
        let turtle = r.get(0x179) == Some(&ja1logic::perks::TURTLE);
        rows[0].2 = panel::STAT_BLUE;
        // Insert #14656: the `+` of glyphs.rs (panel::stat_text draws it)
        rows.insert(1, (if turtle { "BASTION:" } else { "ALONE  :" }, format!("AP +{}", extra), panel::STAT_BLUE));
    }
}

/// #76 Insert #14330: Larry's dose that record `r` holds now (perks::lab_dose_now against his profile in
/// `profiles`); None with merc_perks off, perk_display off, or another merc.
pub fn perk_dose(r: &[u8], profiles: &[u8], day: i32) -> Option<(usize, i32)> {
    if !ja1logic::perks::merc_perks_on() || ja1logic::perks::perk_display() == 2 || r.get(0x179) != Some(&ja1logic::perks::LARRY) {
        return None;
    }
    let po = ja1logic::perks::LARRY as usize * 0x5A;
    ja1logic::perks::lab_dose_now(day, r, profiles.get(po..po + 0x5A)?)
}

/// Insert #15515 part 2 rest: tell perks which profiles the team records `soldiers` (8 x REC, in use = +0x182, alive = +0x183)
/// hold, so Larry and Sparky show Sibling Rivalry only while another kid is on the team. Each screen that draws trait names calls it.
pub fn sibling_team(soldiers: &[u8]) {
    ja1logic::perks::sibling_team_set((0..8).filter_map(|k| soldiers.get(k * REC..(k + 1) * REC))
        .filter(|r| r[0x182] != 0 && r[0x183] as i8 > 0).map(|r| r[0x179]));
    // Insert #17197 part 4: Roach Motel, with its rank, in place of Sibling Rivalry.
    ja1logic::perks::motel_shown_set(ja1logic::perks::motel_rank(|k, o| soldiers.get(k * REC + o).copied().unwrap_or(0)));
}

/// #76 Insert #14316 todo 4: the TRAIT rows of record `r` (held stat card and inventory hover tip): one row per
/// trait (perk_display show; discover: the traits that fired once, then one "?" row for the others), none (off,
/// or no trait; Insert #14622: with merc_perks off the retail trait under its guide name).
pub fn trait_rows(r: &[u8]) -> Vec<(&'static str, String, u8)> {
    if ja1logic::perks::perk_display() == 2 || r.len() < REC {
        return Vec::new();
    }
    let shown = ja1logic::perks::trait_shown(r[0x179], r[0x19C]);
    // Insert #14891: a ranked trait shows its rank ("QUICK DRAW II").
    let rank = ja1logic::perks::rank_rec(r);
    let mut v: Vec<_> = shown.iter()
        .map(|t| {
            let l = ja1logic::perks::rank_label(ja1logic::perks::short_name(t), ja1logic::perks::shown_rank(t, rank)).to_uppercase();
            // Insert #15420: the name in the colour of its kind; the discover "?" keeps 41.
            let ink = panel::trait_ink_tac(&l, 41);
            ("TRAIT  :", l, ink)
        }).collect();
    // Tex's live draw state (Insert #14316 todo 4), once his Quick Draw shows by name: READY = no last target
    // (+0xD0 = 0xFFFF: any target is a new draw), SPENT = a last target is held (a shot at it gets no draw bonus;
    // a shot at another tile still does). A cost cut only: no colour (Insert #14330).
    if r[0x179] == ja1logic::perks::TEX && shown.contains(&"Quick Draw") {
        let last = u16::from_le_bytes([r[0xD0], r[0xD1]]);
        v.push(("DRAW   :", (if last == 0xFFFF { "READY" } else { "SPENT" }).to_string(), 41));
    }
    v
}

/// Mod merc_perks, Concussed (Insert #14780): the rows of record `r` on day `day` with a concussion, red, under the
/// TRAIT rows: "CONCUSSED" and the days left (two rows: "CONCUSSED (2 DAYS)" is wider than the value column). A
/// state, not a hidden trait: it shows with perk_display show and discover alike; off (2), the mod off or no
/// concussion: none.
pub fn concussion_row(r: &[u8], day: i32) -> Vec<(&'static str, String, u8)> {
    if ja1logic::perks::perk_display() == 2 || r.len() < REC {
        return Vec::new();
    }
    match ja1logic::perks::concussion_days(r[0x179], day) {
        Some(n) => vec![("TRAIT  :", "CONCUSSED".to_string(), panel::STAT_RED), ("DAYS   :", n.to_string(), panel::STAT_RED)],
        None => Vec::new(),
    }
}

/// Mod `cover` (Insert #15182 part 2): the rows of the effects merc record `r` has NOW, rebuilt at each draw (none
/// when no effect acts, so the card stays as it was): CAMO (camo days and a matching ground class: the 1.13b Sight
/// line camo cut), CROUCH (in a fight, a crouched animation: the ChanceToHit -20 malus on shots at the merc), COVER
/// under CROUCH (a brush or tree square on the merc's square or a neighbour: `brush_at(tile)`; -10 with the camo row,
/// the 40 % cap). Shown as the Concussed rows: `perk_display` off hides them; `cover` off = no rows.
pub fn cover_rows(r: &[u8], combat: bool, brush_at: impl Fn(i32) -> bool) -> Vec<(&'static str, String, u8)> {
    use ja1logic::ai::sight;
    if !sight::cover_on() || ja1logic::perks::perk_display() == 2 || r.len() < REC {
        return Vec::new();
    }
    let mut v = Vec::new();
    let camo = sight::camo_works(r[0x1B1], r[0x1B3]);
    if camo {
        v.push(("CAMO   :", "-30 SPOT".to_string(), panel::STAT_BLUE));
    }
    let a = 0x1E8 + 2 * r[0x1F3] as usize;
    let anim = u16::from_le_bytes([r.get(a).copied().unwrap_or(0), r.get(a + 1).copied().unwrap_or(0)]);
    if combat && sight::crouch_anim(anim) {
        v.push(("CROUCH :", "-20 HIT".to_string(), panel::STAT_BLUE));
        let t = u16::from_le_bytes([r[0x114], r[0x115]]) as i32;
        let near = (-1..=1).any(|dy| (-1..=1).any(|dx| {
            let n = t + dy * 56 + dx;
            sight::next_to(n, t) && brush_at(n)
        }));
        if near {
            v.push(("COVER  :", (if camo { "-10 SPOT" } else { "-15 SPOT" }).to_string(), panel::STAT_BLUE));
        }
    }
    v
}

/// The DOSE row of dose (stat i, points d): blue `+d` for a bonus, red `-d` for a malus (Insert #14656: the `+` of
/// glyphs.rs).
pub fn dose_row(i: usize, d: i32) -> (&'static str, String, u8) {
    let w = ja1logic::perks::LAB_WORDS[i];
    if d > 0 { ("DOSE   :", format!("{} +{}", w, d), panel::STAT_BLUE) } else { ("DOSE   :", format!("{} {}", w, d), panel::STAT_RED) }
}

/// `ja1_stat_penalty` of the soldier in slot k (AP per turn, max AP, wound / energy AP cuts, wound / energy aim
/// cuts, chance before the cuts); None = no soldier there. The library only reads the world; the host does nothing.
pub fn stat_penalty(w: &mut World, k: usize) -> Option<[i32; 7]> {
    let mut cw = crate::host::Ja1World::view(w);
    // SAFETY: `cw` points into `w`'s buffers at their full sizes for the whole call.
    unsafe { stat_penalty_of(&mut cw, k) }
}

/// `stat_penalty` on a library world `cw` (the inventory screen's hover tip).
///
/// # Safety
/// `cw`: a valid world whose buffers have their port_api.md sizes.
pub unsafe fn stat_penalty_of(cw: *mut crate::host::Ja1World, k: usize) -> Option<[i32; 7]> {
    let h = crate::host::Ja1Host { ctx: std::ptr::null_mut(), random: Some(no_random), call: Some(no_call), host_ops: 0 };
    let mut out = [0i32; 7];
    let r = ja1_stat_penalty(cw, &h, k as i32, out.as_mut_ptr());
    (r == 0).then_some(out)
}

/// Health-bar offset of a column (soldier +0x180: 0 left, else right).
fn bar_offset(column: u8) -> (i32, i32) {
    if crate::panel::slot_column(column) == 0 { (3, 4) } else { (35, 4) }
}

/// What a screen pixel (x, y) is: a slot's bar area (11 x 27 at the health-bar offset), another part of a slot,
/// the map view (view pixel), or nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    Bars(u8),
    Slot(u8),
    View(i32, i32),
    None,
}

/// `spot` of a game point. Plan D part 4 (a), #98 ui_revamp: a map pixel of the wide canvas outside the 1.13b view
/// (`uirevamp::GamePx::Map`) is a view pixel; no slot takes it.
pub fn spot_px(soldiers: &[u8], p: crate::uirevamp::GamePx, view_w: i32, view_h: i32, mode: u8) -> Spot {
    match p {
        crate::uirevamp::GamePx::Map(vx, vy) => Spot::View(vx, vy),
        crate::uirevamp::GamePx::Frame(x, y) => spot(soldiers, x, y, view_w, view_h, mode),
    }
}

/// `mode` = opt_onscreen (panel.md "View modes"): the slots are there only in modes 0 and 1; the view window is the
/// mode's.
pub fn spot(soldiers: &[u8], x: i32, y: i32, view_w: i32, view_h: i32, mode: u8) -> Spot {
    // TacticalKeyHandler 0x14650: at x 0 and x 319 the mouse scrolls the view and no slot takes it.
    for k in 0..if mode < 2 && (1..=318).contains(&x) { 8usize } else { 0 } {
        let (sx, sy) = slot_origin(k);
        if x < sx || x >= sx + 48 || y < sy || y >= sy + 42 {
            continue;
        }
        let (bx, by) = bar_offset(soldiers[k * REC + 0x180]);
        if x >= sx + bx && x < sx + bx + 11 && y >= sy + by && y < sy + by + 27 {
            return Spot::Bars(k as u8);
        }
        return Spot::Slot(k as u8);
    }
    let (_, _, left, top) = crate::viewmode::window(mode, false);
    let (vx, vy) = (x - left, y - top);
    if vx >= 0 && vy >= 0 && vx < view_w && vy < view_h {
        return Spot::View(vx, vy);
    }
    Spot::None
}

/// The bar-area press rule (panel.md "The front-end's tactical screen"): a left button press on the bar area of
/// slot k (= the hover slot) with merc k on the map (+0x138) and hp (+0x183, signed) above 0 starts the stat popup.
pub fn popup_press(soldiers: &[u8], hover: u8, at: Spot) -> Option<u8> {
    match at {
        Spot::Bars(k) if k == hover && k < 8 => {
            let r = &soldiers[k as usize * REC..(k as usize + 1) * REC];
            crate::slotmouse::left_acts(r).then_some(k)
        }
        _ => None,
    }
}

/// panel.md "The switch view": the right button on slot k opens it when opt_onscreen < 2 and merc k is in the
/// sector (+0x182), not shaded (+0x194 = 0), on the map (+0x138), on no assignment (+0x17E = 0) and hp ≠ 0.
pub fn switch_can_open(w: &World, k: u8) -> bool {
    if k >= 8 || !panel::slot_view_runs(w.opt_onscreen) || !crate::slotmouse::pass_runs(w.update.screen_drawn) {
        return false;
    }
    let r = &w.soldiers[k as usize * REC..(k as usize + 1) * REC];
    crate::slotmouse::slot_takes_mouse(r) && crate::slotmouse::right_opens(r)
}

/// Key S of the tactical key handler (panel.md "Key S: all stat popups"): the slots whose stat popup it shows, in
/// slot order: merc k in the current sector (+0x182) and on the map (+0x138).
pub fn stat_all(soldiers: &[u8]) -> Vec<u8> {
    (0..8u8).filter(|&k| { let r = &soldiers[k as usize * REC..(k as usize + 1) * REC]; r[0x182] != 0 && r[0x138] != 0 }).collect()
}

/// ShowAllStatPopups 0x40024 up to its wait: the slots of `stat_all`, and over_map 0x284F13 = 0.
pub fn key_s(soldiers: &[u8], cursor_over_map: &mut u8) -> Vec<u8> {
    let ks = stat_all(soldiers);
    *cursor_over_map = 0;
    ks
}

/// The face step of 0x2884C for one soldier record (QuickRestore, LoadGame): None = not in the current sector, the
/// buffer is cleared (0x46AC4); else the LoadMercFace 0x286C4 kind: 0 alive, 1 dead (+0x183 <= 0).
pub fn face_kind(s: &[u8]) -> Option<i32> {
    if s[0x182] == 0 {
        None
    } else if s[0x183] as i8 > 0 {
        Some(0)
    } else {
        Some(1)
    }
}

/// 0x46AC4: clears the first 0x380 bytes of a face buffer. The last 128 bytes (rows 28..31) keep their old values.
pub fn clear_face(face: &mut [u8]) {
    face[..0x380].fill(0);
}

/// The panel state the front-end keeps across frames.
pub struct Screen {
    /// 8 x 1024 face buffers (32 x 32), slot order.
    pub faces: Vec<u8>,
    /// Remap table 0 as the drawing leaves it.
    pub table0: [u8; 256],
    /// Per slot: the face buffer holds an alive face (a death in the sector then loads the morph face).
    alive: [bool; 8],
    /// Per slot: the profile whose face the buffer holds (a team change, e.g. a fired merc, loads the faces again).
    profiles: [u8; 8],
    /// Per slot: the frame picture in the face buffer (panel::LIGHT_OFF, LIGHT_ON).
    lit: [u8; 8],
    /// The bar area under the mouse (0xFF none).
    pub hover: u8,
    /// SlotMouse 0x92DC8: the slot whose face shows "cont" (0x40 none).
    pub cont: u8,
    /// The front-end's combat seen byte of the interface strips (start 0).
    pub combat_seen: u8,
    /// The stored mouse x of the strips' step 1.1 (not used by the front-end's mouse).
    pub mouse_x: i32,
    /// The top-strip button held down (panel.md "Clicks on the top strip": the pressed face until release).
    pub pressed: Option<usize>,
    /// #97 mod menu_bar: the MENU list shows (MENU keeps its pressed face).
    pub menu_open: bool,
    /// The tile cursor (cursor.md); over_map = 1 while the mouse is over the map window.
    pub cursor: crate::cursor::CursorState,
    /// The overview cursor's values of the play loop (panel.md "The overview picture" step 4), view mode 0.
    pub ov_cursor: Option<crate::overview::OvCursor>,
    /// #83 mod enemy_row: the row's memory of the enemies (front-end only, not in the save).
    pub enemy_track: crate::enemyrow::Track,
}

/// LoadStripPccs? 0x2F928 step 3 reads the in-play byte +0x138 of record `selected`.
/// panel.md "Selected ≥ 8 in step 3": record 64's in-play byte is byte 0 of tile 1039 (the tile map follows).
fn sel_in_play(w: &World, inv: &[u8]) -> u8 {
    let sel = w.selected as usize;
    match sel {
        0..48 => w.soldiers[sel * REC + 0x138],
        64 => w.tiles.get(1039 * 8).copied().unwrap_or(0),
        // record 255's in-play byte lies in the loaded INV.DAT (file byte 0x44C8, a picture byte: 0xDF).
        255 => inv.get(0x44C4).copied().unwrap_or(0),
        _ => 0,
    }
}

impl Screen {
    /// Sector entry: the face buffer of each of the 8 slots from the merc's face number (`profileId` +0x179):
    /// alive (hp > 0, the eye row +0x1AA from JAGGED.DAT) or dead; a record not in the sector (+0x182 = 0) keeps a
    /// cleared face buffer.
    pub fn new(iso: &str, exe: &str, w: &mut World) -> Result<Screen, i32> {
        let c = common(iso)?;
        let d = panel::panel_data(iso, exe)?;
        let mut faces = vec![0u8; 8 * 1024];
        let mut alive = [false; 8];
        let mut profiles = [0u8; 8];
        for k in 0..8usize {
            let s = &mut w.soldiers[k * REC..(k + 1) * REC];
            let n = s[0x179] as i32;
            profiles[k] = s[0x179];
            let face = &mut faces[k * 1024..(k + 1) * 1024];
            match face_kind(s) {
                // Not in the current sector (an empty place after a merc left the team): the face stays cleared.
                None => continue,
                Some(0) => {
                    if let Some(eye) = panel::load_face(iso, &d, n, 0, face)? {
                        s[0x1AA] = eye;
                    }
                    alive[k] = true;
                }
                Some(kind) => {
                    panel::load_face(iso, &d, n, kind, face)?;
                }
            }
        }
        // LoadTacticalSector? 0x2B127 / QuickRestore 0x2D7C6: frame picture 5 on all 8 buffers, then 0xC on the selected
        // slot (0x2B142: the sector has mercs).
        let mercs = w.sector_state.get(w.cur_sector as usize * 9 + 2).copied().unwrap_or(0);
        let mut lit = [panel::LIGHT_OFF; 8];
        if (w.selected as usize) < 8 && mercs != 0 {
            lit[w.selected as usize] = panel::LIGHT_ON;
        }
        for k in 0..8 {
            panel::face_light(&d, &c.remap[0], &mut faces[k * 1024..(k + 1) * 1024], lit[k]);
        }
        panel::take_face_lights();
        panel::take_dead_faces();
        Ok(Screen { faces, table0: c.remap[0], alive, profiles, lit, hover: 0xFF, cont: 0x40, combat_seen: 0, mouse_x: 0, pressed: None, menu_open: false, cursor: Default::default(), ov_cursor: None, enemy_track: Default::default() })
    }

    /// The death morph of slot k, read once for its 10 frames (`morph_frame`).
    pub fn morph(iso: &str, exe: &str, w: &World, k: usize) -> Result<panel::Morph, i32> {
        if k >= 8 {
            return Err(crate::E_ARG);
        }
        panel::Morph::load(iso, std::path::Path::new(exe).parent(), w.soldiers[k * REC + 0x179] as i32)
    }

    /// panel.md "Faces": frame i of slot k's death morph into its face buffer (the window plays frames 0..9 at a loud
    /// death); the buffer then counts as a dead face.
    pub fn morph_frame(&mut self, m: &panel::Morph, k: usize, i: usize) -> Result<(), i32> {
        if k >= 8 {
            return Err(crate::E_ARG);
        }
        m.frame(i, &mut self.faces[k * 1024..(k + 1) * 1024])?;
        panel::drop_dead_face(k);
        self.alive[k] = false;
        Ok(())
    }

    /// A merc whose death op 186 reported since the last call gets the death-morph face (its last frame). A slot
    /// whose profile changed (the team closed up after a merc left) gets its face as at the sector entry.
    pub fn update_faces(&mut self, iso: &str, exe: &str, w: &World) -> Result<(), i32> {
        let lights = panel::take_face_lights();
        let dead = panel::take_dead_faces();
        for k in 0..8usize {
            if lights[k] != 0 && lights[k] != self.lit[k] {
                self.lit[k] = lights[k];
                let d = panel::panel_data(iso, exe)?;
                panel::face_light(&d, &self.table0, &mut self.faces[k * 1024..(k + 1) * 1024], lights[k]);
            }
        }
        for k in 0..8usize {
            let s = &w.soldiers[k * REC..(k + 1) * REC];
            if s[0x179] != self.profiles[k] {
                let d = panel::panel_data(iso, exe)?;
                let face = &mut self.faces[k * 1024..(k + 1) * 1024];
                clear_face(face);
                self.profiles[k] = s[0x179];
                self.alive[k] = s[0x182] != 0 && s[0x183] as i8 > 0;
                if s[0x182] == 0 {
                    continue;
                }
                panel::face_light(&d, &self.table0, face, self.lit[k]);
                panel::load_face(iso, &d, s[0x179] as i32, if self.alive[k] { 0 } else { 1 }, face)?;
                continue;
            }
            // Insert #14823 A: the face changes at the death (op 186 death_show, MercDies? 0x3A4A4 loads the morph
            // there), not when hp reaches 0: the fall animation runs first with the alive face.
            if self.alive[k] && dead & 1 << k != 0 {
                let d = panel::panel_data(iso, exe)?;
                panel::load_face(iso, &d, s[0x179] as i32, 2, &mut self.faces[k * 1024..(k + 1) * 1024])?;
                self.alive[k] = false;
            }
        }
        Ok(())
    }

    /// #97 mod menu_bar: the MENU list over `frame` (the frame drawn with MENU pressed), item `lit` lit, `grey` items
    /// with the strip shade.
    pub fn menu_list(&self, iso: &str, exe: &str, lit: Option<usize>, grey: &[bool; 6], frame: &mut [u8]) -> Result<(), i32> {
        let c = common(iso)?;
        let d = panel::panel_data(iso, exe)?;
        let id = crate::invdraw::inv_data(iso, exe)?;
        let mut table0 = self.table0;
        let mut p = Painter { d: &d, buf: frame, table0: &mut table0, table29: panel::table29(&c) };
        crate::menubar::draw_list(&mut p, &id, lit, grey);
        Ok(())
    }

    /// The stat popup of slot k on the screen as drawn so far (`frame`, 320 x 200).
    /// The traverse popup over `frame` at corner (x0, y0), word `lit` lit (soldier_update.md "Traverse to a
    /// neighbour sector").
    pub fn trav_popup(&self, iso: &str, exe: &str, x0: i32, y0: i32, lit: Option<usize>, frame: &mut [u8]) -> Result<(), i32> {
        let c = common(iso)?;
        let d = panel::panel_data(iso, exe)?;
        let mut table0 = self.table0;
        let mut p = Painter { d: &d, buf: frame, table0: &mut table0, table29: panel::table29(&c) };
        crate::strips::trav_popup(&mut p, x0, y0, lit);
        Ok(())
    }

    /// panel.md "The switch view" over a drawn frame: slot k's open / close frame (`anim` = element 1..3) or
    /// switch i's pressed face (`pressed` = (i, on)).
    pub fn switch_part(&mut self, iso: &str, exe: &str, w: &World, k: u8, anim: Option<usize>,
                       pressed: Option<(usize, bool)>, frame: &mut [u8]) -> Result<(), i32> {
        let c = common(iso)?;
        let d = panel::panel_data(iso, exe)?;
        let mut table0 = self.table0;
        let mut p = Painter { d: &d, buf: frame, table0: &mut table0, table29: panel::table29(&c) };
        if let Some(e) = anim {
            panel::switch_frame(&mut p, k, w.selected, e);
        }
        if let Some((i, on)) = pressed {
            panel::switch_face(&mut p, k, w.selected, i, on, true);
        }
        Ok(())
    }

    /// #79 Insert #14238 item 10: the long-hover card of mark socket `m` over a drawn frame.
    pub fn mark_card(&mut self, iso: &str, exe: &str, w: &World, m: &panel::MarkSocket, frame: &mut [u8]) -> Result<(), i32> {
        let c = common(iso)?;
        let d = panel::panel_data(iso, exe)?;
        let mut table0 = self.table0;
        let mut p = Painter { d: &d, buf: frame, table0: &mut table0, table29: panel::table29(&c) };
        panel::draw_mark_card(&mut p, &w.soldiers, &w.knowledge, &w.tiles, w.sector_safe(), m);
        Ok(())
    }

    /// #83 Insert #14253 item 4: the long-hover card of enemy socket i (entry `e`) over a drawn frame.
    pub fn enemy_card(&mut self, iso: &str, exe: &str, e: &crate::enemyrow::Entry, i: usize, left: i32,
                      frame: &mut [u8]) -> Result<(), i32> {
        let c = common(iso)?;
        let d = panel::panel_data(iso, exe)?;
        let mut table0 = self.table0;
        let mut p = Painter { d: &d, buf: frame, table0: &mut table0, table29: panel::table29(&c) };
        crate::enemyrow::draw_card(&mut p, e, i, crate::enemyrow::Place::now(left));
        Ok(())
    }

    /// #83 Insert #15169: the gold frame round enemy socket i after Enter / Shift+Enter, over a drawn frame.
    pub fn enemy_show_frame(&mut self, iso: &str, exe: &str, i: usize, left: i32, frame: &mut [u8]) -> Result<(), i32> {
        let c = common(iso)?;
        let d = panel::panel_data(iso, exe)?;
        let mut table0 = self.table0;
        let mut p = Painter { d: &d, buf: frame, table0: &mut table0, table29: panel::table29(&c) };
        crate::enemyrow::draw_show_frame(&mut p, i, crate::enemyrow::Place::now(left));
        Ok(())
    }

    /// #80 mod hold_hint: the hint box of a right hold over a drawn frame (no pixel outside `view` changes).
    pub fn hold_hint(&mut self, iso: &str, exe: &str, rows: &[crate::holdhint::Row], press: (i32, i32),
                     view: (i32, i32, i32, i32), frame: &mut [u8]) -> Result<(), i32> {
        let c = common(iso)?;
        let d = panel::panel_data(iso, exe)?;
        let mut table0 = self.table0;
        let mut p = Painter { d: &d, buf: frame, table0: &mut table0, table29: panel::table29(&c) };
        crate::holdhint::draw(&mut p, rows, press, view);
        Ok(())
    }

    /// #80 mod hold_hint (Insert #15263 part 2b): the box rect that `hold_hint` draws for these arguments.
    pub fn hold_hint_rect(&mut self, iso: &str, exe: &str, rows: &[crate::holdhint::Row], press: (i32, i32),
                          view: (i32, i32, i32, i32)) -> Result<(i32, i32, i32, i32), i32> {
        let c = common(iso)?;
        let d = panel::panel_data(iso, exe)?;
        let mut table0 = self.table0;
        let mut buf = [0u8; 0];
        let p = Painter { d: &d, buf: &mut buf, table0: &mut table0, table29: panel::table29(&c) };
        Ok(crate::holdhint::rect_of(&p, rows, press, view))
    }

    /// #107 mod event_log: the log window over `frame` at `rect` with the ring lines now (names and quotes from `w`).
    pub fn event_log(&mut self, iso: &str, exe: &str, w: &World, rect: (i32, i32, i32, i32), frame: &mut [u8]) -> Result<(), i32> {
        let c = common(iso)?;
        let d = panel::panel_data(iso, exe)?;
        let quotes = crate::eventlog::quotes(iso, exe);
        let inv = crate::invdraw::inv_data(iso, exe)?;
        let words = crate::eventlog::WorldWords { soldiers: &w.soldiers, quotes: &quotes, items: &inv.item_names };
        let rows = ((rect.3 - 8) / crate::eventlog::LINE_H) as usize;
        let lines = crate::eventlog::window_lines(&words, rows, crate::eventlog::chars(rect.2));
        let mut table0 = self.table0;
        let mut p = Painter { d: &d, buf: frame, table0: &mut table0, table29: panel::table29(&c) };
        crate::eventlog::draw(&mut p, rect, &lines);
        Ok(())
    }

    /// Insert #15263 part 2c: a tab of the ui_revamp tab bar at (0, 0) of `frame` (rows of 320), `uirevamp::draw_tab`.
    pub fn ui_tab(&mut self, iso: &str, exe: &str, pal: &[u8; 768], label: &str, open: bool, frame: &mut [u8]) -> Result<(), i32> {
        let c = common(iso)?;
        let d = panel::panel_data(iso, exe)?;
        let mut table0 = self.table0;
        let mut p = Painter { d: &d, buf: frame, table0: &mut table0, table29: panel::table29(&c) };
        crate::uirevamp::draw_tab(&mut p, pal, (0, 0), label, open);
        Ok(())
    }

    /// Insert #15263 part 2c (b): an action bar button at (0, 0) of `frame` (rows of 320).
    pub fn ui_act_button(&mut self, iso: &str, exe: &str, pal: &[u8; 768], w: i32, label: &str, on: bool, grey: bool, frame: &mut [u8]) -> Result<(), i32> {
        let c = common(iso)?;
        let d = panel::panel_data(iso, exe)?;
        let mut table0 = self.table0;
        let mut p = Painter { d: &d, buf: frame, table0: &mut table0, table29: panel::table29(&c) };
        crate::uirevamp::draw_act_button(&mut p, pal, (0, 0), w, label, on, grey);
        Ok(())
    }

    /// The stat card of slot k over `frame`. `grow` = the one card of a hold on the bars (the #73 mod grows only that
    /// one: key S shows all cards at once, and grown cards would cover each other).
    pub fn popup(&mut self, iso: &str, exe: &str, w: &mut World, k: u8, grow: bool, frame: &mut [u8]) -> Result<(i32, i32, i32, i32), i32> {
        let c = common(iso)?;
        let d = panel::panel_data(iso, exe)?;
        // #73 mod: with `stat_tips` on, the card grows by the penalty rows (and rises to stay on the screen).
        let pen = if grow && stat_tips_on() { stat_penalty(w, k as usize) } else { None };
        let lost = stats_lost(w, k as usize);
        // The panel buffer is the screen as drawn so far; the popup goes into a copy, the block is copied back.
        let mut buf = frame.to_vec();
        let mut table0 = self.table0;
        let mut p = Painter { d: &d, buf: &mut buf, table0: &mut table0, table29: panel::table29(&c) };
        panel::draw_popup(&mut p, &w.soldiers, k as usize);
        let mut rows = pen.map(|pen| panel::stat_rows(&pen, &lost));
        // #76 Insert #14330: a perk that raises max AP now (Turtle's Bastion, a nervous merc alone) makes the AP/TURN
        // number blue and adds its cause row. Perk part = AP per turn - the floored step 4 (out[1] - out[2] - out[3]).
        if let (Some(pen), Some(rows)) = (pen, rows.as_mut()) {
            perk_ap_rows(&w.soldiers[k as usize * REC..(k as usize + 1) * REC], &pen, rows);
        }
        // #79 place C (Insert #14203 item 6, #14238 item 10): the words of the active merc marks as card rows (the
        // held card only, as the #73 rows; none while Shift+B hides the marks).
        if grow && panel::spotted_eye_on() && panel::marks_shown() && panel::marks_place() == 2 {
            let marks = panel::slot_marks(&w.soldiers, &w.knowledge, &w.tiles, w.sector_safe(), k as usize);
            if !marks.is_empty() {
                rows.get_or_insert_with(Vec::new).extend(marks.iter().map(|&m| (panel::mark_word(m), String::new(), panel::MARK_WORD)));
            }
        }
        // #76 merc_perks display (Insert #14316 todo 4): one TRAIT row per trait of the held card (perk_display show),
        // discover: the fired ones + one "?" row (screen::trait_rows), none (off or no trait).
        if grow {
            let r = &w.soldiers[k as usize * REC..(k as usize + 1) * REC];
            let mut t = trait_rows(r);
            t.extend(concussion_row(r, w.day));
            t.extend(cover_rows(r, w.combat != 0, |n| {
                w.tiles.get(n as usize * 8 + 1).is_some_and(|&o| ja1logic::ai::sight::brush_object(o))
            }));
            if !t.is_empty() {
                rows.get_or_insert_with(Vec::new).extend(t);
            }
        }
        // #76 Insert #14330: Larry's dose today: a DOSE row and the stat number in blue (bonus) or red (malus).
        let dose = if grow { perk_dose(&w.soldiers[k as usize * REC..(k as usize + 1) * REC], &w.profiles, w.day) } else { None };
        if let Some((i, d)) = dose {
            let row = dose_row(i, d);
            panel::popup_number_in(&mut p, &w.soldiers[k as usize * REC..(k as usize + 1) * REC], 2 + i, row.2);
            rows.get_or_insert_with(Vec::new).push(row);
        }
        if pen.is_some() {
            // POPUP rows 2, 3, 4 = agility, dexterity, wisdom.
            for (i, &n) in lost.iter().enumerate() {
                if n > 0 {
                    panel::popup_number_in(&mut p, &w.soldiers[k as usize * REC..(k as usize + 1) * REC], 2 + i, panel::STAT_RED);
                }
            }
        }
        let (sx, sy) = slot_origin(k as usize);
        let rows = rows.map(|r| panel::stat_lines(&d.fonts, &r, panel::STAT_RIGHT_CARD));
        let ext = rows.as_ref().map_or(0, |r| panel::stat_ext(r.len()));
        let (x0, y0) = panel::popup_corner(k as usize, sx, sy, ext);
        panel::popup_to_screen(&buf, frame, k as usize, sx, y0);
        if let Some(rows) = rows {
            let mut table0 = self.table0;
            let mut p = Painter { d: &d, buf: frame, table0: &mut table0, table29: panel::table29(&c) };
            panel::draw_stat_ext(&mut p, x0, y0, &rows);
        }
        // -> the card's frame rect (plan D part 3: the ui_revamp stat card cuts it out by this rect): the 100 x 42 card,
        // its grown part (draw_stat_ext rows 39 .. 42 + ext) below.
        Ok((x0, y0, panel::POP_W, panel::POP_H + ext))
    }

    /// The whole screen (panel.md "The front-end's tactical screen"): the 8 slots ("Drawing one slot"), then the map
    /// view (view_w x view_h) at (48, 14), then the interface strips (top 1, keep 0). `blink` = the front-end's
    /// blink byte: the strips' new value stays only when `blink_step` (the loop's blink step came since the last frame).
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, iso: &str, exe: &str, w: &mut World, tileset: u8, view: &[u8], view_w: i32, view_h: i32,
                blink: &mut u8, blink_step: bool) -> Result<Vec<u8>, i32> {
        let c = common(iso)?;
        let d = panel::panel_data(iso, exe)?;
        let t = tileset_data(iso, tileset)?;
        sibling_team(&w.soldiers);
        let mut buf = vec![0u8; (PW * PH) as usize];
        // cursor.md "Light": the portrait under the mouse (or of the merc under the mouse on the map) is lit.
        let lit = crate::enter::lit_slot();
        let mut ap_warned = [0u8; 8];
        for (k, a) in ap_warned.iter_mut().enumerate() {
            *a = w.ap_warned.get(k).copied().unwrap_or(0);
        }
        {
            let mut p = Painter { d: &d, buf: &mut buf, table0: &mut self.table0, table29: panel::table29(&c) };
            for k in 0..8u8 {
                let env = SlotEnv {
                    slot: k,
                    selected: w.selected,
                    combat: w.combat,
                    opt_onscreen: w.opt_onscreen,
                    speaker: lit,
                    hover: self.hover,
                    ap_warned,
                    faces: &self.faces,
                    tileset: &t,
                };
                panel::draw_slot(&mut p, &env, &mut w.soldiers);
            }
        }
        // panel.md "View modes": the view goes into the mode's window; in mode 3 (no strips) after the strips.
        let (_, _, left, top) = crate::viewmode::world_window(w);
        let put_view = |buf: &mut Vec<u8>| {
            for y in 0..view_h.min(PH - top) {
                let n = view_w.min(PW - left) as usize;
                let src = &view[(y * view_w) as usize..(y * view_w) as usize + n];
                let at = ((top + y) * PW + left) as usize;
                buf[at..at + n].copy_from_slice(src);
            }
        };
        if w.opt_onscreen != 3 {
            put_view(&mut buf);
        }
        let id = crate::invdraw::inv_data(iso, exe)?;
        let cur = w.cur_sector as usize;
        // SPEC GAP: a current sector past the 60 sector_state records reads mercs = enemies = 0.
        let byte = |i: usize| w.sector_state.get(cur * 9 + i).copied().filter(|_| cur < 60).unwrap_or(0);
        let (mercs, enemies) = (byte(2), byte(1));
        let sel_in_play = sel_in_play(w, &id.inv);
        let env = crate::strips::StripsEnv {
            top: 1,
            keep: 0,
            opt: w.opt_onscreen,
            combat: w.combat,
            sector: w.cur_sector,
            mercs,
            enemies,
            strip_flag: w.strip_flag,
            selected: w.selected,
            // The port keeps no turn slot: 64 = none.
            turn_slot: 64,
            sel_in_play,
            small_panel: w.small_panel,
            time_w: w.clock.bar,
            speaker: lit,
            hover: self.hover,
            ap_warned,
            faces: &self.faces,
            tileset: &t,
            switch_as_normal: false,
            shade_last: crate::strips::frame_shade(w.combat, w.update.view_hold),
        };
        let mut scr = buf.clone();
        let mut b = *blink;
        {
            let mut p = Painter { d: &d, buf: &mut buf, table0: &mut self.table0, table29: panel::table29(&c) };
            let r = crate::strips::draw_strips(&mut p, &id, &env, &mut b, &mut self.combat_seen, self.mouse_x, &mut w.soldiers, &mut scr);
            self.mouse_x = r.mouse_x;
            if let Some(i) = self.pressed {
                crate::strips::button_face(&mut p, i, true);
            }
            // #97 mod menu_bar: DONE, INV and MENU over the six 1.13b buttons (MENU pressed while held or its list
            // shows; grey only with the enemies' turn shade 0x18).
            if crate::menubar::on() && env.top != 0 && env.opt < 3 {
                let grey = env.shade_last >= crate::strips::BUTTON_FIRST + crate::menubar::MENU as i32;
                crate::menubar::strip_overlay(&mut p, &id, grey, self.pressed == Some(crate::menubar::MENU) || self.menu_open);
            }
            // SlotMouse 0x118F3 draws "cont" on the screen, over the strips' slot redraw.
            if w.opt_onscreen < 2 {
                panel::draw_cont(&mut p, self.cont, &w.soldiers);
                // #79 mod spotted_eye: the marks over the faces (and over "cont").
                if panel::spotted_eye_on() {
                    panel::draw_spotted(&mut p, &w.soldiers, &w.knowledge, &w.tiles, w.sector_safe());
                }
            }
        }
        // #83 mod enemy_row: the enemy sockets at the top-left of the map view (view modes 1 and 2; not the overview
        // or the full view). Draw only.
        // The memory follows the sight and the turns in every view mode, so a turn in the overview still counts.
        if crate::enemyrow::on() {
            self.enemy_track.update(&w.soldiers, &w.knowledge, w.day as u16, w.cur_sector, crate::enemyrow::mercs_turn(w.selected, w.update.interrupt_turn));
        }
        if crate::enemyrow::on() && matches!(w.opt_onscreen, 1 | 2) {
            let rows = self.enemy_track.entries(&w.soldiers);
            let mut p = Painter { d: &d, buf: &mut buf, table0: &mut self.table0, table29: panel::table29(&c) };
            // Item 5 (enemy_marks): the grey busts on the map under the row.
            if crate::enemyrow::marks_on() {
                crate::enemyrow::draw_marks(&mut p, &rows, &w.soldiers, &w.tiles, (w.view_x, w.view_y, view_w, view_h), left, top);
                crate::cursor::aim_label_again(p.buf, 320, (left, top));
            }
            // Insert #14955: with menu_bar on too, the row stands in the top strip. Insert #15263 part 2b: on the
            // ui_revamp canvas the map-corner row goes to the corner of the big view (main.rs), not into this frame.
            if crate::enemyrow::in_strip() || !crate::uirevamp::logic_wide() {
                crate::enemyrow::draw(&mut p, &rows, crate::enemyrow::Place::now(left));
            }
        }
        if blink_step {
            *blink = b;
        }
        if w.opt_onscreen == 3 {
            put_view(&mut buf);
            // panel.md "The small panel in the full view" step 4: under the 196-pixel map the rows 196..199 are
            // black (the original clears them once when the full view shows; its screen keeps them).
            if view_h == 196 {
                buf[(196 * PW) as usize..(200 * PW) as usize].fill(0);
            }
            // panel.md "The small panel in the full view" step 4: the redraw after the full view showed.
            if w.full_shown != 0 {
                w.strip_flag = 0;
            }
            w.full_shown = 0;
        }
        // The picture shown = the panel buffer (it also holds the time meter and the sector box, which the
        // original's screen gets with the next copy).
        Ok(buf)
    }
}

/// The fades of a sector change (SquadLost? 0x3A374, TraverseMove 0x3164E, QuickRestore 0x2D7AB): the step count (56,
/// QuickRestore 24), the fade out before the load (a move that is not a Quick Restore) and the fade out after the
/// read (only a Quick Restore: it already uses the palette of the restored sector).
pub fn sector_fade(moved: bool, quick_restored: bool) -> (i32, bool, bool) {
    let steps = if quick_restored { 24 } else { 56 };
    (steps, moved && !quick_restored, moved && quick_restored)
}

/// The bar area under the mouse for `Screen::hover` from SlotMouse 0x93448: slots 0..7, else 0xFF (none).
pub fn bar_hover(slot_hover: u8) -> u8 {
    if slot_hover < 8 { slot_hover } else { 0xFF }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mod `cover` (Insert #15182 part 2): the CAMO / CROUCH / COVER rows show only while each effect acts.
    #[test]
    fn cover_rows_only_while_active() {
        use ja1logic::{ai::sight, perks};
        let _g = crate::sound::SCREEN_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut r = vec![0u8; REC];
        r[0x114..0x116].copy_from_slice(&1130u16.to_le_bytes());
        r[0x1E8] = 4; // standing
        let bush = |t: i32| move |n: i32| n == t;
        let rows = |r: &[u8], combat: bool, b: i32| cover_rows(r, combat, bush(b)).into_iter().map(|x| format!("{} {}", x.0, x.1)).collect::<Vec<_>>();
        perks::perk_display_set(0);
        sight::cover_set(true);
        assert!(rows(&r, true, 1131).is_empty(), "standing, no camo: the card stays as it was");
        r[0x1B1] = 3;
        r[0x1B3] = 3; // water: camo does nothing there
        assert!(rows(&r, true, 1131).is_empty());
        r[0x1B3] = 1;
        assert_eq!(rows(&r, true, 1131), ["CAMO   : -30 SPOT"]);
        r[0x1E8] = 5; // crouched
        assert_eq!(rows(&r, true, 1131), ["CAMO   : -30 SPOT", "CROUCH : -20 HIT", "COVER  : -10 SPOT"]);
        assert_eq!(rows(&r, true, 1132), ["CAMO   : -30 SPOT", "CROUCH : -20 HIT"], "brush 2 squares away");
        assert_eq!(rows(&r, false, 1131), ["CAMO   : -30 SPOT"], "no fight: no CROUCH");
        r[0x1B1] = 0;
        assert_eq!(rows(&r, true, 1130 + 56), ["CROUCH : -20 HIT", "COVER  : -15 SPOT"]);
        assert_eq!(rows(&r, true, 1130), ["CROUCH : -20 HIT", "COVER  : -15 SPOT"], "own square");
        perks::perk_display_set(2);
        assert!(rows(&r, true, 1131).is_empty(), "perk_display off");
        perks::perk_display_set(0);
        sight::cover_set(false);
        assert!(rows(&r, true, 1131).is_empty(), "mod off");
    }

    /// #76 Tex's DRAW row: READY with no last target (+0xD0 = 0xFFFF), SPENT with one; discover hides it until his
    /// Quick Draw fired; another merc or the mod off: no row.
    #[test]
    fn tex_draw_row() {
        use ja1logic::perks;
        let _g = crate::sound::SCREEN_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut r = vec![0u8; REC];
        r[0x179] = perks::TEX;
        let draw = |r: &[u8]| trait_rows(r).into_iter().find(|x| x.0 == "DRAW   :").map(|x| x.1);
        perks::merc_perks_set(true);
        perks::perk_display_set(0);
        r[0xD0..0xD2].copy_from_slice(&[0xFF, 0xFF]);
        assert_eq!(draw(&r).as_deref(), Some("READY"));
        r[0xD0..0xD2].copy_from_slice(&[0x01, 0x06]);
        assert_eq!(draw(&r).as_deref(), Some("SPENT"));
        perks::perk_display_set(1);
        perks::found_clear();
        assert_eq!(draw(&r), None);
        perks::find(perks::TEX, perks::FOUND_MOD);
        assert_eq!(draw(&r).as_deref(), Some("SPENT"));
        perks::perk_display_set(0);
        r[0x179] = perks::LARRY;
        assert_eq!(draw(&r), None);
        r[0x179] = perks::TEX;
        perks::merc_perks_set(false);
        assert_eq!(draw(&r), None);
        perks::found_clear();
    }

    /// Insert #15515 / #17197 part 4: Larry shows Sibling Rivalry while another living kid is on the team, and Roach
    /// Motel while all three are; a kid with 0 health or in an empty slot does not count.
    #[test]
    fn the_kids_of_the_team() {
        use ja1logic::perks;
        let _g = crate::sound::SCREEN_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        perks::merc_perks_set(true);
        perks::perk_display_set(0);
        let mut s = vec![0u8; 8 * REC];
        for (k, p) in [(1usize, perks::LARRY), (3, perks::GARY), (6, perks::SPARKY)] {
            (s[k * REC + 0x182], s[k * REC + 0x179], s[k * REC + 0x183], s[k * REC + 0x192]) = (1, p, 60, 3);
        }
        let got = |s: &[u8]| {
            sibling_team(s);
            (perks::trait_shown(perks::LARRY, 0).contains(&"Sibling Rivalry"), perks::motel_shown(perks::LARRY) > 0)
        };
        let all = got(&s);
        s[6 * REC + 0x182] = 0;
        let two = got(&s);
        s[3 * REC + 0x183] = 0;
        let dead = got(&s);
        s[3 * REC + 0x183] = 60;
        s[3 * REC + 0x182] = 0;
        let gone = got(&s);
        sibling_team(&[]);
        perks::merc_perks_set(false);
        assert_eq!((all, two, dead, gone), ((false, true), (true, false), (false, false), (false, false)));
    }

    /// The death morph of slot 1: its own face, into its own buffer, which counts as dead after it.
    #[test]
    fn the_morph_of_a_slot() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe) = (root.join("rom/JA1.gog"), root.join("build/game113b/JA.EXE"));
        if !iso.exists() || !exe.exists() {
            return;
        }
        let (iso, exe) = (iso.to_str().unwrap(), exe.to_str().unwrap());
        let (e, j, save) = crate::world::tests::files(&[]);
        let mut w = World::from_files(&e, &j, &save).unwrap();
        w.soldiers[..3 * REC].fill(0);
        w.soldiers[REC + 0x179] = 5;
        let m = Screen::morph(iso, exe, &w, 1).unwrap();
        let (mut five, mut got) = (vec![0u8; 1024], vec![0u8; 1024]);
        panel::Morph::load(iso, None, 5).unwrap().frame(4, &mut five).unwrap();
        m.frame(4, &mut got).unwrap();
        assert_eq!(got, five);
        assert!(Screen::morph(iso, exe, &w, 8).is_err());
    }

    /// Ledger row ja1front:19246 (panel.md "The front-end's tactical screen"): only merc slots 0..7 start the stat popup.
    #[test]
    fn only_merc_slots_start_the_popup() {
        let mut s = vec![0u8; 48 * REC];
        for k in [7usize, 8] {
            s[k * REC + 0x138] = 1;
            s[k * REC + 0x183] = 20;
        }
        assert_eq!(popup_press(&s, 7, Spot::Bars(7)), Some(7));
        assert_eq!(popup_press(&s, 8, Spot::Bars(8)), None);
    }

    /// Ledger row d057aca:ja1front:20331 (panel.md "The switch view"): each slot's right button reads that merc's
    /// own record; merc 5 on an assignment does not open it, the others do.
    #[test]
    fn the_switch_view_reads_the_record_of_its_slot() {
        let (exe, jag, save) = crate::world::tests::files(&[]);
        let mut w = World::from_files(&exe, &jag, &save).unwrap();
        w.update.screen_drawn = 1;
        w.opt_onscreen = 0;
        for k in 0..8 {
            let r = &mut w.soldiers[k * REC..(k + 1) * REC];
            (r[0x182], r[0x194], r[0x138], r[0x17E], r[0x183]) = (1, 0, 1, (k == 5) as u8, 50);
        }
        let open: Vec<bool> = (0..9u8).map(|k| switch_can_open(&w, k)).collect();
        assert_eq!(open, [true, true, true, true, true, false, true, true, false]);
    }

    /// Ledger row c2aea50:ja1front:1419: a sector move fades out once, before the load (56 steps); a Quick Restore
    /// fades out once, after the read (24 steps).
    #[test]
    fn a_sector_change_fades_out_once() {
        assert_eq!(sector_fade(true, false), (56, true, false));
        assert_eq!(sector_fade(true, true), (24, false, true));
        assert_eq!(sector_fade(false, false), (56, false, false));
    }

    /// Ledger row c2aea50:ja1front:1266: the bar area of slot 0..7 under the mouse lights; no slot (0x93448 >= 8) is none.
    #[test]
    fn a_bar_hover_names_slots_0_to_7() {
        assert_eq!(bar_hover(0), 0);
        assert_eq!(bar_hover(3), 3);
        assert_eq!(bar_hover(7), 7);
        assert_eq!(bar_hover(8), 0xFF);
        assert_eq!(bar_hover(0x40), 0xFF);
    }

    /// LoadStripPccs? 0x2F928 step 3: the item boxes show by the in-play byte of the selected record, not of
    /// record 0 (strips_diff feeds this byte from g_soldiers[selected] + 0x138).
    #[test]
    fn the_strip_reads_the_selected_record() {
        let (exe, jag, save) = crate::world::tests::files(&[]);
        let mut w = World::from_files(&exe, &jag, &save).unwrap();
        w.soldiers[0x138] = 0;
        w.soldiers[3 * REC + 0x138] = 7;
        w.selected = 3;
        assert_eq!(sel_in_play(&w, &[]), 7);
        w.selected = 0;
        assert_eq!(sel_in_play(&w, &[]), 0);
    }

    #[test]
    fn spots() {
        let mut s = vec![0u8; 48 * REC];
        for k in 4..8 {
            s[k * REC + 0x180] = 1;
        }
        assert_eq!(spot(&s, 3, 18, 224, 168, 1), Spot::Bars(0));
        assert_eq!(spot(&s, 13, 44, 224, 168, 1), Spot::Bars(0));
        assert_eq!(spot(&s, 14, 44, 224, 168, 1), Spot::Slot(0));
        assert_eq!(spot(&s, 30, 20, 224, 168, 1), Spot::Slot(0));
        assert_eq!(spot(&s, 1, 140, 224, 168, 1), Spot::Slot(3));
        assert_eq!(spot(&s, 0, 140, 224, 168, 1), Spot::None);
        assert_eq!(spot(&s, 319, 60, 224, 168, 1), Spot::None);
        assert_eq!(spot(&s, 47, 181, 224, 168, 1), Spot::Slot(3));
        assert_eq!(spot(&s, 307, 60, 224, 168, 1), Spot::Bars(5));
        assert_eq!(spot(&s, 300, 60, 224, 168, 1), Spot::Slot(5));
        assert_eq!(spot(&s, 48, 14, 224, 168, 1), Spot::View(0, 0));
        assert_eq!(spot(&s, 271, 181, 224, 168, 1), Spot::View(223, 167));
        assert_eq!(spot(&s, 100, 5, 224, 168, 1), Spot::None);
        assert_eq!(spot(&s, 10, 190, 224, 168, 1), Spot::None);
        assert_eq!(spot(&s, 3, 18, 320, 168, 2), Spot::View(3, 4));
        assert_eq!(spot(&s, 3, 18, 320, 196, 3), Spot::View(3, 18));
    }

    /// LoadMercFace 0x286C4 at the sector entry takes kind 1 for hp <= 0; a slot that gets a dead merc's profile holds
    /// no alive face, so the next call plays no death.
    #[test]
    fn profile_change_to_a_dead_merc() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
        let (iso, exe) = (format!("{}/rom/JA1.gog", root), format!("{}/build/game113b/JA.EXE", root));
        if !std::path::Path::new(&exe).exists() {
            crate::elog!("rom/ or build/game113b missing: skipped");
            return;
        }
        let mut w = World::new_game(&iso, &exe, 2, 1).unwrap();
        w.soldiers[0x182] = 1;
        w.soldiers[0x183] = 20;
        w.soldiers[0x179] = 5;
        let mut sc = Screen::new(&iso, &exe, &mut w).unwrap();
        assert!(sc.alive[0]);
        w.soldiers[0x179] = 6;
        w.soldiers[0x183] = 0;
        sc.update_faces(&iso, &exe, &w).unwrap();
        assert!(!sc.alive[0]);
        let mut want = sc.faces[..1024].to_vec();
        panel::load_face(&iso, &panel::panel_data(&iso, &exe).unwrap(), 6, 1, &mut want).unwrap();
        assert_eq!(sc.faces[..1024], want[..]);
    }

    /// Insert #14823 A: hp 0 with the fall still running keeps the alive face; op 186 death_show (quiet 1, no morph
    /// frames) gives the last morph frame (kind 2); a loud death's morph frame clears the pending face, so the next
    /// call does not load the skull over the morph.
    #[test]
    fn dead_face_waits_for_death_show() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
        let (iso, exe) = (format!("{}/rom/JA1.gog", root), format!("{}/build/game113b/JA.EXE", root));
        if !std::path::Path::new(&exe).exists() {
            crate::elog!("rom/ or build/game113b missing: skipped");
            return;
        }
        let mut w = World::new_game(&iso, &exe, 2, 1).unwrap();
        w.soldiers[0x182] = 1;
        w.soldiers[0x183] = 20;
        w.soldiers[0x179] = 5;
        let mut sc = Screen::new(&iso, &exe, &mut w).unwrap();
        let alive = sc.faces[..1024].to_vec();
        w.soldiers[0x183] = 0;
        sc.update_faces(&iso, &exe, &w).unwrap();
        assert!(sc.alive[0] && sc.faces[..1024] == alive[..], "hp 0 in the fall: the alive face stays");
        panel::note_dead_face(0);
        sc.update_faces(&iso, &exe, &w).unwrap();
        let mut skull = alive.clone();
        panel::load_face(&iso, &panel::panel_data(&iso, &exe).unwrap(), 5, 2, &mut skull).unwrap();
        assert!(!sc.alive[0] && sc.faces[..1024] == skull[..], "after death_show: the last morph frame");
        // A loud death: the morph frame 0 is in the buffer; the next frame's update keeps it.
        let mut sc = Screen::new(&iso, &exe, &mut w).unwrap();
        panel::note_dead_face(0);
        let looks = || crate::iso::LOOKUPS.with(|c| c.get());
        let at = looks();
        let morph = Screen::morph(&iso, &exe, &w, 0).unwrap();
        assert_eq!(looks() - at, 1, "the morph file is looked up once");
        assert!(Screen::morph(&iso, &exe, &w, 8).is_err() && sc.morph_frame(&morph, 8, 0).is_err());
        sc.morph_frame(&morph, 0, 0).unwrap();
        let f0 = sc.faces[..1024].to_vec();
        sc.update_faces(&iso, &exe, &w).unwrap();
        assert!(sc.faces[..1024] == f0[..] && f0 != skull, "the morph frame 0 stays");
        for i in 1..10 {
            sc.morph_frame(&morph, 0, i).unwrap();
        }
        assert_eq!(looks() - at, 1, "the 10 frames ask the disk no more (Insert #17281 part 2)");
        let inner = |f: &[u8]| (2..27).flat_map(|r| f[r * 32 + 2..r * 32 + 30].to_vec()).collect::<Vec<_>>();
        assert!(inner(&sc.faces[..1024]) == inner(&skull), "frame 9 is the face of a dead merc");
    }

    #[test]
    fn popup_press_rule() {
        let mut s = vec![0u8; 48 * REC];
        s[0x138] = 1;
        s[0x183] = 20;
        assert_eq!(popup_press(&s, 0, Spot::Bars(0)), Some(0));
        assert_eq!(popup_press(&s, 0xFF, Spot::Bars(0)), None); // not the hover slot
        assert_eq!(popup_press(&s, 0, Spot::Slot(0)), None);
        s[0x183] = 0;
        assert_eq!(popup_press(&s, 0, Spot::Bars(0)), None); // hp 0
        s[0x183] = 20;
        s[0x138] = 0;
        assert_eq!(popup_press(&s, 0, Spot::Bars(0)), None); // not on the map
    }
}
