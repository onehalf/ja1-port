//! The inventory screen in play (docs/spec/world_load.md section 8 "Inventory screen", key I): the drawing of
//! inventory.md "Drawing the screen" (invdraw.rs) on the library's world, the host ops of `ja1_inventory_screen`,
//! and the input of each poll (the window or a play script).
use crate::host::{Ja1Host, Ja1World};
use crate::invdraw::{self, InvEnv};
use crate::panel::{self, Painter, PH, PW};
use crate::soldier::REC;
use crate::{common, tileset_data};
use std::collections::VecDeque;

/// What one poll of the screen reads: the mouse (tactical screen pixels), buttons (bit 0 left, bit 1 right),
/// key flags (0x1 Shift, 0x4 Ctrl) and the keys that came since the last poll.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InvPoll {
    pub x: i32,
    pub y: i32,
    pub buttons: u8,
    pub flags: u16,
    pub keys: Vec<u8>,
}

/// The input side of the screen: shows a frame (320 x 200), then gives the input of the poll; None = stop (the
/// window closes, or a play script has no `inv` line left).
pub trait InvInput {
    fn poll(&mut self, frame: &[u8]) -> Option<InvPoll>;
    /// The pointer of the next frames: true = the arrow (the cursor holds no item), false = the item picture only.
    fn pointer(&mut self, _arrow: bool) {}
    /// ShowMessage? 0x27B98: the pointer is off while the message box shows.
    fn pointer_box(&mut self, _on: bool) {}
    /// The mouse moves to this place (the window warps it; a script's next line gives the place).
    fn warp(&mut self, _at: (i32, i32)) {}
    /// The sound of one poll: one tick of 10 ms (a window passes its real time and sends it to the sound card).
    fn sound(&mut self, s: &mut crate::sound::Sound) {
        s.pass(1);
    }
    /// Insert #14598: a box or a remark starts its sound now. A window's sound clock runs only in these waits, so
    /// without a restart the 2nd box mixed all the time since the 1st box in one pass and the voice was cut.
    fn sound_restart(&mut self) {}
    /// Insert #14169 (qol_keys): the real time in ms for the face blink; None (a play script) = no blink.
    fn now_ms(&self) -> Option<u64> {
        None
    }
}

/// Insert #14169 (qol_keys, not in 1.13b: its inventory loop has no face step): the blink of the face on the screen.
/// It counts the eye state as the soldier update does in the tactical view (soldier_update.md step 5: +1 up to 0x14,
/// then 0; 100 ms in states 0..2, else 100 + random(40) ms), with its own generator: no game random numbers, and the
/// merc's record (+0x1AC) does not change.
pub struct EyeBlink {
    slot: usize,
    pub e: i32,
    next: u64,
    rng: crate::faceanim::AnimRng,
}

impl EyeBlink {
    pub fn new(slot: usize, e: i32, now: u64) -> EyeBlink {
        EyeBlink { slot, e: e.clamp(0, 0x14), next: now + 100, rng: crate::faceanim::AnimRng::new(now as u32 ^ 0x5EED) }
    }

    /// The state at time `now`.
    pub fn at(&mut self, now: u64) -> i32 {
        if now > self.next + 5000 {
            self.next = now;
        }
        while now >= self.next {
            self.e = if self.e + 1 > 0x14 { 0 } else { self.e + 1 };
            let r = if self.e < 3 { 0 } else { self.rng.random(0x28) };
            self.next += 100 + r as u64;
        }
        self.e
    }
}

/// A play script's `inv` lines, one per poll.
pub struct ScriptInput {
    pub polls: VecDeque<InvPoll>,
}

impl InvInput for ScriptInput {
    fn poll(&mut self, _frame: &[u8]) -> Option<InvPoll> {
        self.polls.pop_front()
    }
}

/// The screen's front-end state while it is open.
pub struct InvScreen<'a> {
    iso: String,
    exe: String,
    tileset: u8,
    /// The 8 face buffers (32 x 32 each), a copy of the tactical screen's: Insert #15143 part 1, a merc change inside
    /// the screen (select, op 195 face_light) moves the gold frame, so the screen stamps the frames into its copy.
    faces: Vec<u8>,
    /// The frame picture last stamped per slot into `faces` (0 = as copied).
    lit: [u8; 8],
    table0: &'a mut [u8; 256],
    blink: &'a mut u8,
    input: &'a mut dyn InvInput,
    /// The inventory picture (the screen as the last drawing left it).
    pub picture: Vec<u8>,
    /// The last frame shown (the picture with the cursor item).
    pub frame: Vec<u8>,
    /// The panel buffer as the last drawing left it (ops 239 and 244 draw into it, then copy a part to the screen).
    panel: Vec<u8>,
    /// The merc shown (record index).
    pub shown: usize,
    keys: VecDeque<u8>,
    mouse: (i32, i32),
    /// The input stopped during an item info box: the next polls stop too, and the frame keeps the box.
    ended: bool,
    /// The Control Panel switches Item Info (6) and Subtitles (5) of the world.
    pub opt_info: bool,
    pub opt_sub: bool,
    /// Insert #14242 mod `quiet_pickup`: the screen of a ground pick-up opens without the item's voice and info box
    /// (a picture item still shows its picture). Only the first item_info call (the opening one) takes it.
    pub quiet_pick: bool,
    /// screen_drawn 0x92DCC when the screen opened: ShowMouse? 0x673D0 does nothing at 0, so the pointer stays off
    /// (a pick-up whose merc an enemy interrupted opens the screen in the enemies' turn; #70 row 90).
    pub ready: bool,
    /// Insert #14169: the face blink (qol_keys, window only).
    eyes: Option<EyeBlink>,
    /// #73 mod: World::day_stats when the screen opened (all 0 = no merc matches, no red).
    pub day_stats: [[u8; 12]; 8],
    /// #73 mod: polls in a row with the mouse on the stat box and no item on the cursor (the tip opens at
    /// panel::INV_TIP_POLLS).
    tip_polls: u32,
    /// #95 mod: the progress rows of the hover tip last logged (a log line only when they change).
    prog_tip: String,
    /// #95 mod `stat_progress`: the stat box shows the progress view (a click on it flips; a new screen starts with
    /// the numbers, the view stays when the player picks another merc).
    pub progress: bool,
    /// The left button at the last poll (the flip acts on the press).
    left_down: bool,
}

impl<'a> InvScreen<'a> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(iso: &str, exe: &str, tileset: u8, faces: &'a [u8], table0: &'a mut [u8; 256], blink: &'a mut u8,
               input: &'a mut dyn InvInput, shown: usize) -> InvScreen<'a> {
        InvScreen {
            iso: iso.to_string(),
            exe: exe.to_string(),
            tileset,
            faces: faces.to_vec(),
            lit: [0; 8],
            table0,
            blink,
            input,
            picture: vec![0; (PW * PH) as usize],
            frame: vec![0; (PW * PH) as usize],
            panel: vec![0; (PW * PH) as usize],
            shown,
            keys: VecDeque::new(),
            mouse: (0, 0),
            ended: false,
            opt_info: crate::iteminfo::OPT_INFO,
            quiet_pick: false,
            opt_sub: crate::iteminfo::OPT_SUB,
            ready: true,
            eyes: None,
            day_stats: [[0; 12]; 8],
            tip_polls: 0,
            prog_tip: String::new(),
            progress: false,
            left_down: false,
        }
    }

    /// Step 1 "Draw" for record `rec`: the inventory picture, item_rects, the armour value (result).
    ///
    /// # Safety
    /// `w`: a valid world whose buffers have their port_api.md sizes.
    pub unsafe fn draw(&mut self, w: *mut Ja1World, h: *const Ja1Host, rec: usize) -> Result<i32, i32> {
        self.sync_faces()?;
        let w = &mut *w;
        let c = common(&self.iso)?;
        let d = panel::panel_data(&self.iso, &self.exe)?;
        let id = invdraw::inv_data(&self.iso, &self.exe)?;
        let t = tileset_data(&self.iso, self.tileset)?;
        let so = std::slice::from_raw_parts_mut(w.soldiers, 48 * REC);
        let mut ap_warned = [0u8; 8];
        if !w.ap_warned.is_null() {
            ap_warned.copy_from_slice(std::slice::from_raw_parts(w.ap_warned, 8));
        }
        let sec = w.cur_sector as usize;
        let enemies = if w.sector_state.is_null() || sec >= 80 { 0 } else { *w.sector_state.add(9 * sec + 1) };
        // Sight answers (world_load.md section 8 step 1): only for the mercs that step 12 of the drawing asks about.
        let rd16 = |b: usize, o: usize| (so[b + o] as u16 | (so[b + o + 1] as u16) << 8) as i16 as i32;
        let sb = rec * REC;
        let (st, sx, sy) = (rd16(sb, 0x114), rd16(sb, 0x116) + 2, rd16(sb, 0x118) + 4);
        let mut sight = [0u8; 8];
        for k in 0..8usize {
            let ob = k * REC;
            let ot = rd16(ob, 0x114);
            let dist = ((st / 56 - ot / 56).abs()).max((st - 56 * (st / 56) - (ot - 56 * (ot / 56))).abs());
            let out = so[ob + 0x182] == 0 || so[ob + 0x17E] != 0 || (so[ob + 0x183] as i8) < 1 || dist > 2;
            if !out && k != rec {
                sight[k] =
                    (ja1_sight_line(w as *mut Ja1World, h, rec as i32, sx, sy, ot, rd16(ob, 0x116) + 2, rd16(ob, 0x118) + 4, 1, 14, 0x40)
                        != 0) as u8;
            }
        }
        let env = InvEnv {
            rec,
            selected: w.selected,
            combat: w.combat,
            opt: w.opt_onscreen,
            speaker: 0xFF,
            hover: 0xFF,
            ap_warned,
            faces: &self.faces,
            tileset: &t,
            sector: w.cur_sector,
            enemies,
            blink: *self.blink,
            sight,
            small_panel: 0,
            time_w: w.day_bar,
            tiles: std::slice::from_raw_parts(w.tiles, 3136 * 8),
            ground: std::slice::from_raw_parts(w.ground_items, 200 * 12),
            lost: match self.day_stats.get(rec) {
                Some(d) if crate::screen::stat_tips_on() => crate::screen::lost_of(&so[sb..sb + REC], d),
                _ => [0; 3],
            },
        };
        let mut p = Painter { d: &d, buf: &mut self.panel, table0: self.table0, table29: panel::table29(&c) };
        let out = invdraw::draw_inventory(&mut p, &id, &env, so, &mut self.picture);
        // #97 mod menu_bar: the strip of the screen with DONE, INV and MENU (all grey, as the six buttons of 1.13b step 4).
        if crate::menubar::on() {
            crate::menubar::strip_overlay(&mut p, &id, true, false);
            self.picture[..14 * 320].copy_from_slice(&p.buf[..14 * 320]);
        }
        *self.blink = out.blink;
        std::slice::from_raw_parts_mut(w.item_rects as *mut u8, 56).copy_from_slice(&out.item_rects);
        self.shown = rec;
        Ok(out.armour)
    }

    /// Ops 238 draw_slot (s, k), 239 vestmap (s) and 244 inv_moved (s, dark, copy): one part of the picture
    /// (inventory.md "Drawing the screen": item place k onto the screen; the vest map (strategic.md "The vest map");
    /// the strip boxes into the panel buffer, then panel rows 182..199 to the screen when copy ≠ 0).
    unsafe fn part(&mut self, w: *mut Ja1World, op: i32, s: i32, a1: i32, a2: i32) -> Result<(), i32> {
        if !(0..48).contains(&s) {
            return Ok(());
        }
        let w = &mut *w;
        let c = common(&self.iso)?;
        let d = panel::panel_data(&self.iso, &self.exe)?;
        let id = invdraw::inv_data(&self.iso, &self.exe)?;
        let so = std::slice::from_raw_parts_mut(w.soldiers, 48 * REC);
        let r = std::slice::from_raw_parts(w.item_rects, 56);
        let mut rects = [(0i32, 0i32); 14];
        for (k, q) in rects.iter_mut().enumerate() {
            *q = (i16::from_le_bytes([r[4 * k], r[4 * k + 1]]) as i32, i16::from_le_bytes([r[4 * k + 2], r[4 * k + 3]]) as i32);
        }
        let tiles = std::slice::from_raw_parts(w.tiles, 3136 * 8);
        let ground = std::slice::from_raw_parts(w.ground_items, 200 * 12);
        let sb = s as usize * REC;
        let t29 = panel::table29(&c);
        match op {
            238 => {
                if (0..14).contains(&a1) {
                    let mut p = Painter { d: &d, buf: &mut self.picture, table0: self.table0, table29: t29 };
                    invdraw::item_place(&mut p, &id, &rects, tiles, ground, so, sb, a1 as usize);
                }
            }
            239 => {
                let (x7, y7) = rects[7];
                let mut p = Painter { d: &d, buf: &mut self.panel, table0: self.table0, table29: t29 };
                invdraw::load_pcx(&mut p, &id, "VESTMAP.PCC", x7, y7 + 1);
                for j in 7..12 {
                    if !invdraw::pocket_missing(&so[sb..sb + REC], j) {
                        invdraw::item_place(&mut p, &id, &rects, tiles, ground, so, sb, j);
                    }
                }
                // inventory.md "The vest map": on this screen the rectangle ends at (271, 181), not at the assignment
                // screen's (319, 140) (#20 A: pocket 11 was cut off at row 140).
                let x0 = x7.clamp(0, 272) as usize;
                for y in y7.max(0) as usize..=181 {
                    self.picture[y * 320 + x0..y * 320 + 272].copy_from_slice(&self.panel[y * 320 + x0..y * 320 + 272]);
                }
            }
            _ => {
                if so[sb + 0x17A] < 8 && w.opt_onscreen < 3 {
                    let mut p = Painter { d: &d, buf: &mut self.panel, table0: self.table0, table29: t29 };
                    for k in 0..7 {
                        invdraw::strip_box(&mut p, &id, so, sb, k, a1 & 0xFF != 0);
                    }
                    if a2 & 0xFF != 0 {
                        self.picture[182 * 320..].copy_from_slice(&self.panel[182 * 320..]);
                    }
                }
            }
        }
        Ok(())
    }

    /// Insert #15143 part 1: the frame changes that the selection noted since the screen opened (0x46A4C stamps
    /// into the face buffer the slot redraw then reads), into this screen's face copy. The notes stay for the
    /// tactical screen (`Screen::update_faces` takes them after the screen).
    fn sync_faces(&mut self) -> Result<(), i32> {
        let lights = panel::peek_face_lights();
        for k in 0..8usize {
            if lights[k] != 0 && lights[k] != self.lit[k] && self.faces.len() >= (k + 1) * 1024 {
                let d = panel::panel_data(&self.iso, &self.exe)?;
                panel::face_light(&d, self.table0, &mut self.faces[k * 1024..(k + 1) * 1024], lights[k]);
                self.lit[k] = lights[k];
            }
        }
        Ok(())
    }

    /// Ops 149 portrait_refresh (r, copy), 154 energy_bar (r, copy) and 155 merc_panel (k) on this screen (Insert
    /// #14558): a drink, a camouflage kit and a give change the strip of a merc while the screen is open.
    /// - 149 = RedrawMercSlot? 0x331A4 (strip slot of record r): with g_redrawOff 0x92DDF < 2 and slot < 8 the slot
    ///   (+0x17F = 0) or its switch view (+0x17F = 1) into the panel buffer, then CopySlotToScreen 0x33204 when copy.
    /// - 154 = DrawEnergyBar? 0x32610: the energy bar of record r into the panel buffer, then the copy when copy.
    /// - 155 = CopySlotToScreen 0x33204 (strip slot k).
    ///
    /// The ops pass the record; for the mercs (records 0..7) it is the strip slot table's entry (SPEC GAP as in
    /// panel::draw_slot). The tactical host draws its strip from the records each frame, so only this screen needs
    /// them (its picture is drawn once).
    unsafe fn strip_op(&mut self, w: *mut Ja1World, op: i32, r: i32, copy: i32) -> Result<(), i32> {
        let w = &mut *w;
        if w.soldiers.is_null() {
            return Ok(());
        }
        let so = std::slice::from_raw_parts_mut(w.soldiers, 48 * REC);
        if op == 155 {
            panel::copy_slot(&self.panel, &mut self.picture, r as u8);
            return Ok(());
        }
        if !(0..48).contains(&r) {
            return Ok(());
        }
        self.sync_faces()?;
        let c = common(&self.iso)?;
        let d = panel::panel_data(&self.iso, &self.exe)?;
        let mut p = Painter { d: &d, buf: &mut self.panel, table0: self.table0, table29: panel::table29(&c) };
        let rb = r as usize * REC;
        let k = so[rb + 0x17A];
        if op == 154 {
            if panel::energy_bar(&mut p, &so[rb..rb + REC], w.selected).is_some() && copy & 0xFF != 0 {
                panel::copy_slot(&self.panel, &mut self.picture, k);
            }
            return Ok(());
        }
        if w.opt_onscreen >= 2 || r >= 8 {
            return Ok(());
        }
        let t = tileset_data(&self.iso, self.tileset)?;
        let mut ap_warned = [0u8; 8];
        if !w.ap_warned.is_null() {
            ap_warned.copy_from_slice(std::slice::from_raw_parts(w.ap_warned, 8));
        }
        let se = panel::SlotEnv {
            slot: k,
            selected: w.selected,
            combat: w.combat,
            opt_onscreen: w.opt_onscreen,
            speaker: 0xFF,
            hover: 0xFF,
            ap_warned,
            faces: &self.faces,
            tileset: &t,
        };
        match so[rb + 0x17F] {
            0 => panel::draw_slot(&mut p, &se, so),
            1 => panel::draw_switch_view(&mut p, &se, so),
            _ => {}
        }
        if copy & 0xFF != 0 {
            panel::copy_slot(&self.panel, &mut self.picture, r as u8);
        }
        Ok(())
    }

    /// The frame of op 221: the picture with the cursor item (`held`) at the mouse.
    unsafe fn compose(&mut self, w: *mut Ja1World) -> Result<(), i32> {
        self.frame.copy_from_slice(&self.picture);
        let w = &*w;
        if let (Some(now), true) = (self.input.now_ms(), crate::cursor::qol_keys_on()) {
            self.eyes_on_frame(w, now);
        }
        let typ = if w.held.is_null() { 0 } else { *w.held };
        // After a quote the held item has the arrow as its pointer (`speech_arrow`), also on this screen.
        // Insert #15706 part 3 (B10/B12): outside the retail screen window (ui_revamp, Insert #15518 rule 3) the game
        // has no mouse pixel (-1, -1): there the arrow shows and the held item waits for the pointer to come back.
        let (arrow, shown) = pointer_parts(self.ready, held_on_pointer(crate::pointer::held_is_pointer(typ), self.mouse));
        self.input.pointer(arrow);
        if self.progress && crate::progview::on() {
            self.progress_view(w)?;
        }
        if self.tip_polls >= panel::INV_TIP_POLLS {
            self.stat_tip(w)?;
        }
        if shown {
            let c = common(&self.iso)?;
            let d = panel::panel_data(&self.iso, &self.exe)?;
            let id = invdraw::inv_data(&self.iso, &self.exe)?;
            let types = std::slice::from_raw_parts(w.item_types, ja1logic::perks::item_types_len());
            let pic = crate::pointer::held_entry_picture(&id, types, std::slice::from_raw_parts(w.held, 12));
            let mut p = Painter { d: &d, buf: &mut self.frame, table0: self.table0, table29: panel::table29(&c) };
            crate::pointer::held_item(&mut p, &id, pic, self.mouse.0, self.mouse.1);
        }
        Ok(())
    }

    /// Insert #14169: the eyes of the face at (72, 31) as panel.md "Eyes" draws them in the tactical slot (state 0
    /// and 1: eye rows 28 + 2 e of the face, at the merc's eye row +0x1AA), with the state of `EyeBlink`.
    unsafe fn eyes_on_frame(&mut self, w: &Ja1World, now: u64) {
        let rec = self.shown;
        if rec >= 8 || w.soldiers.is_null() {
            return;
        }
        let so = std::slice::from_raw_parts(w.soldiers.add(rec * REC), REC);
        if self.eyes.as_ref().is_none_or(|b| b.slot != rec) {
            self.eyes = Some(EyeBlink::new(rec, so[0x1AC] as i8 as i32, now));
        }
        let e = self.eyes.as_mut().map_or(3, |b| b.at(now));
        let (hp, dying, ap) = (so[0x183] as i8, so[0x189] as i8, so[0x1A5] as i8);
        let e = if dying != 0 { 0 } else if ap == 0 && hp >= 15 { 3 } else { e };
        if e >= 2 {
            return;
        }
        let eye = so[0x1AA] as usize;
        for r in 0..2 {
            for c in 0..28 {
                let (x, y) = (72 + c, 31 + eye + r);
                if let (Some(&v), true) = (self.faces.get(rec * 1024 + (28 + 2 * e as usize + r) * 32 + c), y < 56) {
                    self.frame[y * 320 + x] = v;
                }
            }
        }
    }

    /// #95 mod: the 8 bars of the merc shown as text (g = gold, r = red, e = empty; then the width) for the log.
    unsafe fn bars_text(&self, w: &Ja1World) -> String {
        let rec = self.shown;
        if w.soldiers.is_null() || w.stat_progress.is_null() || rec >= 48 {
            return String::new();
        }
        let r = std::slice::from_raw_parts(w.soldiers.add(rec * REC), REC);
        let table = std::slice::from_raw_parts(w.stat_progress, 8 * 0x12);
        // Insert #15143 part 2c: with the day's blue part (`b<n>`) when the start-of-day row is known.
        let base = crate::progview::day_base(&crate::progview::day_rows(), r);
        crate::progview::progress_of(r, table).map(|p| crate::progview::bars_line(&crate::progview::bars_day(r, &p, base.as_ref())))
            .unwrap_or_default()
    }

    /// #95 mod `stat_progress`: the progress view over the stat box of the frame for the merc shown.
    unsafe fn progress_view(&mut self, w: &Ja1World) -> Result<(), i32> {
        let rec = self.shown;
        if w.soldiers.is_null() || w.stat_progress.is_null() || rec >= 48 {
            return Ok(());
        }
        let r = std::slice::from_raw_parts(w.soldiers.add(rec * REC), REC);
        let table = std::slice::from_raw_parts(w.stat_progress, 8 * 0x12);
        let Some(prog) = crate::progview::progress_of(r, table) else { return Ok(()) };
        let c = common(&self.iso)?;
        let d = panel::panel_data(&self.iso, &self.exe)?;
        let mut p = Painter { d: &d, buf: &mut self.frame, table0: self.table0, table29: panel::table29(&c) };
        let base = crate::progview::day_base(&crate::progview::day_rows(), r);
        let bars = crate::progview::bars_day(r, &prog, base.as_ref());
        crate::progview::draw(&mut p, &bars);
        Ok(())
    }

    /// #73 mod `stat_tips`: the hover tip under the stat box on the frame (panel::draw_inv_tip) for the merc shown.
    unsafe fn stat_tip(&mut self, w: &Ja1World) -> Result<(), i32> {
        let so = std::slice::from_raw_parts(w.soldiers, 48 * REC);
        let rec = self.shown;
        let Some(pen) = crate::screen::stat_penalty_of(w as *const Ja1World as *mut Ja1World, rec) else { return Ok(()) };
        let lost = match self.day_stats.get(rec) {
            Some(d) => crate::screen::lost_of(&so[rec * REC..(rec + 1) * REC], d),
            None => [0; 3],
        };
        let c = common(&self.iso)?;
        let d = panel::panel_data(&self.iso, &self.exe)?;
        // #76 merc_perks display (Insert #14316 todo 1 of 2026-11-28 02:50): the rows of the held stat card here too:
        // a perk part of max AP (AP/TURN blue + its cause row), the TRAIT rows, Larry's DOSE row.
        let r = &so[rec * REC..(rec + 1) * REC];
        crate::screen::sibling_team(so);
        // Insert #15143 part 2b: while the progress view shows, the tip holds only the view's rows (no wound,
        // status, trait, concussion or dose rows); the numbers view keeps them.
        let view = self.progress && crate::progview::on() && !w.stat_progress.is_null();
        let mut rows = if view { Vec::new() } else { panel::stat_rows(&pen, &lost) };
        if !view {
            crate::screen::perk_ap_rows(r, &pen, &mut rows);
            rows.extend(crate::screen::trait_rows(r));
            rows.extend(crate::screen::concussion_row(r, w.day));
            // Insert #15182 part 2: CAMO / CROUCH / COVER while each acts (mod cover)
            rows.extend(crate::screen::cover_rows(r, w.combat != 0, |n| {
                !w.tiles.is_null() && ja1logic::ai::sight::brush_object(*w.tiles.add(n as usize * 8 + 1))
            }));
            let profiles = if w.profiles.is_null() {
                &[][..]
            } else {
                std::slice::from_raw_parts(w.profiles, 0x5A * ja1logic::profile_table())
            };
            if let Some((i, d)) = crate::screen::perk_dose(r, profiles, w.day) {
                rows.push(crate::screen::dose_row(i, d));
            }
        }
        // #95 mod (Insert #14934 todo 4): with stat_progress on, the click row (and in the view the hovered stat's
        // progress) first in the tip.
        if crate::progview::on() && !w.stat_progress.is_null() {
            let table = std::slice::from_raw_parts(w.stat_progress, 8 * 0x12);
            if let Some(prog) = crate::progview::progress_of(r, table) {
                let hover = crate::progview::row_at(self.mouse.0, self.mouse.1);
                let base = crate::progview::day_base(&crate::progview::day_rows(), r);
                let mut add = crate::progview::tip_rows(r, &prog, base.as_ref(), self.progress, hover);
                let line = add.iter().map(|(l, v, _)| format!("{l} {v}")).collect::<Vec<_>>().join(" | ");
                if line != self.prog_tip {
                    crate::elog!("stat progress tip {line}");
                    self.prog_tip = line;
                }
                add.append(&mut rows);
                rows = add;
            }
        }
        let mut p = Painter { d: &d, buf: &mut self.frame, table0: self.table0, table29: panel::table29(&c) };
        let lines = panel::stat_lines(&d.fonts, &rows, panel::STAT_RIGHT_TIP);
        let texts = if view { Default::default() } else { panel::trait_tip_texts(r, w.day) };
        panel::draw_inv_tip(&mut p, &lines, &texts);
        Ok(())
    }

    /// Host op 231 item_info (panel.md "Item info box"): the box on the frame, then the waits of step 7 (both buttons
    /// up, a button down, both up) with that frame shown; the frame without the box after it. Keys during the box do
    /// nothing. SPEC GAP front-end: the mouse does not go back to its kept position (step 7, m ≠ 0).
    unsafe fn item_info(&mut self, w: *mut Ja1World, h: *const Ja1Host, host: &mut crate::play::PlayHost, a: &[i32])
                        -> Result<i32, i32> {
        let arg = |i: usize| a.get(i).copied().unwrap_or(0);
        let quiet = std::mem::take(&mut self.quiet_pick);
        self.compose(w)?;
        let c = common(&self.iso)?;
        let d = panel::panel_data(&self.iso, &self.exe)?;
        let id = invdraw::inv_data(&self.iso, &self.exe)?;
        let mut i = crate::iteminfo::Info {
            profile: arg(0) as u8, t: arg(1) as u8, count: arg(2) as i8, value: arg(3) as i16, numbers: arg(4) == 1,
            opt_info: self.opt_info && !quiet, opt_sub: self.opt_sub, short: crate::iteminfo::short_text_on(),
            entry: ja1logic::ammo::card(),
            stats: crate::iteminfo::item_stats_on().then(|| crate::iteminfo::Stats {
                pal: tileset_data(&self.iso, self.tileset).map_or_else(|_| Default::default(), |t| crate::iteminfo::Pal(t.palette)),
                ..band_stats(w, h, self.shown, arg(1) as u8, self.mouse, arg(6))
            }),
        };
        let mut p = Painter { d: &d, buf: &mut self.frame, table0: self.table0, table29: panel::table29(&c) };
        let shown = crate::iteminfo::draw(&mut p, &id, i);
        if let Some(l) = crate::iteminfo::round_log(&i) {
            crate::elog!("{l}");
        }
        if i.t == 0 {
            return Ok(0);
        }
        // Insert #14242 quiet_pickup: no box (Item Info as off) and no voice; a picture item keeps its picture and
        // its waits, an other item returns at once (no wait for a voice that does not play).
        if quiet {
            crate::elog!("pick up quiet {}", if shown == crate::iteminfo::Shown::Picture { "picture" } else { "no box" });
            if shown == crate::iteminfo::Shown::Nothing {
                return Ok(0);
            }
        }
        // Insert #14610 item_voice off: no voice part; with Item Info off (no box, no picture) nothing shows and
        // nothing plays, so the screen goes on at once as for a quiet pick-up (no wait for a voice that never plays).
        let voiced = crate::iteminfo::item_voice_on();
        if !quiet && !voiced {
            crate::elog!("item voice off");
            if shown == crate::iteminfo::Shown::Nothing {
                return Ok(0);
            }
        }
        // panel.md "The item's voice": the name (and the condition, rounds or amount) while the box shows.
        let snd = &mut host.sound;
        let voice = if quiet { None } else { crate::iteminfo::box_voice(voiced, &i, &id.item_types, arg(5) != 0, &|arc, m| snd.inv_has(arc, m)) };
        self.input.sound_restart();
        let names = snd.item_voice(voice.as_deref().unwrap_or(&[]));
        if host.log && !quiet && voiced {
            crate::elog!("item voice {}", if voice.is_none() { "none".to_string() } else { names.join(" ") });
        }
        if shown == crate::iteminfo::Shown::Nothing {
            // Item Info off (not a picture item): no box; the wait ends when the voice is done (never without a
            // name sample) or a button goes down; then every sound stops.
            for down in [false, true] {
                loop {
                    if down && voice.is_some() && !host.sound.speaking() {
                        break;
                    }
                    let Some(q) = self.input.poll(&self.frame) else {
                        self.ended = true;
                        host.sound.stop_all();
                        return Ok(0);
                    };
                    self.input.sound(&mut host.sound);
                    self.mouse = (q.x, q.y);
                    if (q.buttons & 3 != 0) == down {
                        break;
                    }
                }
            }
            host.sound.stop_all();
            return Ok(0);
        }
        // ItemInfoBox 0x260C6, 0x26BB0: the mouse goes into the box, and back at the end when it stayed there.
        let m = arg(6) != 0;
        let text_box = shown != crate::iteminfo::Shown::Picture;
        let moved = if text_box { crate::iteminfo::mouse_open_for(&i, &id, m, self.mouse) } else { None };
        if let Some(at) = moved {
            crate::elog!("item box mouse {} {}", at.0, at.1);
            self.input.warp(at);
            self.mouse = at;
        }
        let after = self.mouse;
        // up, down, up; the frame stays the box when the input stops (a play script's PNG shows it)
        let t0 = host.sound.ticks();
        for down in [false, true, false] {
            loop {
                let Some(q) = self.input.poll(&self.frame) else {
                    self.ended = true;
                    return Ok(shown.result());
                };
                self.input.sound(&mut host.sound);
                self.mouse = (q.x, q.y);
                let wd = &mut *w;
                (wd.mouse_x, wd.mouse_y, wd.mouse_buttons, wd.key_flags) = (q.x, q.y, 0, q.flags);
                // Insert #14588 item 7 (mod path only): the STEEL preview follows the mouse on the STEEL chip
                if text_box {
                    if let (Some(on), Some(st)) = (crate::iteminfo::steel_hover(&d.fonts, &i, &id, self.mouse), i.stats.as_mut()) {
                        if on != st.steel {
                            st.steel = on;
                            crate::elog!("steel preview {}", if on { "on" } else { "off" });
                            let mut p = Painter { d: &d, buf: &mut self.frame, table0: self.table0, table29: panel::table29(&c) };
                            crate::iteminfo::draw(&mut p, &id, i);
                        }
                    }
                }
                if (q.buttons & 3 != 0) == down {
                    break;
                }
            }
            // the button went down: the voice stops (every sound); stderr: the sound time of the wait
            if down {
                if let Some(at) = crate::iteminfo::mouse_close(m && text_box, after, self.mouse) {
                    crate::elog!("item box mouse back {} {}", at.0, at.1);
                    self.input.warp(at);
                    self.mouse = at;
                }
                if !quiet {
                    crate::elog!("item voice ticks {}", host.sound.ticks() - t0);
                }
                host.sound.stop_all();
            }
        }
        self.compose(w)?;
        Ok(shown.result())
    }

    /// Host op 237 inv_extra (sound, text) (inventory.md "inv_extra", port_api.md op 237): the sound, with Subtitles
    /// on the text in the message box for 1000 ms (or a key / a new click), then a wait while the sound plays until a
    /// button is down. stderr: `inv extra MEMBER TEXT box TICKS`.
    unsafe fn extra(&mut self, w: *mut Ja1World, host: &mut crate::play::PlayHost, snd: i32, txt: i32) -> Result<i32, i32> {
        let (member, text) = extra_names(snd, txt);
        if self.ended {
            return Ok(0);
        }
        self.compose(w)?;
        let start = (*w).mouse_buttons;
        let subtitles = self.opt_sub;
        let mut io = ExtraIo { s: self, sound: &mut host.sound, playing: false, boxed: None, t0: 0, shown: -1, box_ran: false, tail_t0: None, end_at: None };
        let live = crate::invextra::run(&mut io, member, text, subtitles, start)?;
        let (boxed, t0, shown, box_ran, tail_t0, end_at) = (io.boxed.take(), io.t0, io.shown, io.box_ran, io.tail_t0, io.end_at);
        if let Some(t) = tail_t0 {
            crate::elog!("inv extra tail {}", host.sound.ticks() - t);
        }
        // ShowMessage? 0x27CCF: the cursor tile goes to 0xC41 at the end of the box.
        host.marker_clear |= box_ran;
        if let (Some(t), None) = (end_at, host.inv_box_end) {
            host.inv_box_end = Some(t);
        }
        let box_ticks = if boxed.is_some() { (host.sound.ticks() - t0) as i64 } else { shown };
        crate::elog!("inv extra {} {} box {}", if member.is_empty() { "-" } else { member }, if text.is_empty() { "-" } else { text }, box_ticks);
        if !live {
            // the input stopped: in the box, the frame keeps the box (a play script's PNG shows it)
            if let Some(b) = boxed {
                self.frame = b;
            }
            self.ended = true;
        }
        Ok(0)
    }

    /// The host op `op` of the screen, or None when the op is not one of the screen's.
    ///
    /// # Safety
    /// `w`: the world of the running library call; `h`: its host; `a`: the op's arguments.
    pub unsafe fn op(&mut self, w: *mut Ja1World, h: *const Ja1Host, op: i32, a: &[i32]) -> Option<u32> {
        let arg = |i: usize| a.get(i).copied().unwrap_or(0);
        Some(match op {
            221 => {
                if self.ended || self.compose(w).is_err() {
                    return Some(1);
                }
                let Some(p) = self.input.poll(&self.frame) else { return Some(1) };
                let wd = &mut *w;
                wd.mouse_x = p.x;
                wd.mouse_y = p.y;
                wd.mouse_buttons = p.buttons;
                wd.key_flags = p.flags;
                self.mouse = (p.x, p.y);
                self.keys.extend(p.keys);
                // #73 mod: c13842 rules 1 + 2 (no item on the cursor; ~0.3 s on the box before the tip opens).
                let empty = wd.held.is_null() || *wd.held == 0;
                // #95 mod: a left press on the stat box with an empty cursor flips the progress view (1.13b: no
                // target there, the loop only waits for the release; progview.rs).
                let left = p.buttons & 1 != 0;
                if left && !self.left_down && empty && crate::progview::on() && crate::progview::hit(p.x, p.y) {
                    self.progress = !self.progress;
                    crate::elog!("stat progress view {} rec {} bars {}", self.progress as u8, self.shown, self.bars_text(wd));
                }
                self.left_down = left;
                let on = crate::screen::stat_tips_on() && empty && panel::inv_tip_hit(p.x, p.y);
                self.tip_polls = if on { self.tip_polls.saturating_add(1) } else { 0 };
                0
            }
            251 => {
                // MergeItemsPrompt 0x4AA26 from UseInventoryItem?: QuestionBox? over the picture; no window = no.
                let Ok(id) = invdraw::inv_data(&self.iso, &self.exe) else { return Some(0) };
                let items = crate::question::merge_items(&id.item_types, arg(0) as u8, ja1logic::merge_preview_gun());
                self.input.pointer(true);
                crate::question::merge_wait(&self.picture, items, false).unwrap_or(false) as u32
            }
            // SetMouseShape?(g_cursorItem) in UseInventoryItem?: also a move that keeps the same item type ends the arrow of a quote
            // (live, #31: a gun swap with a gun, and a full stack that leaves the item as it was).
            225 | 226 => {
                crate::pointer::shape_from_held();
                return None;
            }
            222 => (!self.keys.is_empty()) as u32,
            223 => self.keys.pop_front().unwrap_or(0) as u32,
            231 => self.item_info(w, h, &mut *((*h).ctx as *mut crate::play::PlayHost), a).unwrap_or(0) as u32,
            237 => self.extra(w, &mut *((*h).ctx as *mut crate::play::PlayHost), arg(0), arg(1)).unwrap_or(0) as u32,
            232 => {
                let rec = (arg(0) as usize).min(47);
                self.draw(w, h, rec).unwrap_or(0) as u32
            }
            238 | 239 | 244 => {
                let _ = self.part(w, op, arg(0), arg(1), arg(2));
                0
            }
            241 => {
                ja1_rest(w, h, arg(0), arg(1), arg(2));
                0
            }
            149 | 154 | 155 => {
                let _ = self.strip_op(w, op, arg(0), arg(1));
                0
            }
            242 => ja1_select_soldier(w, h, arg(0), arg(1), arg(2)) as u32,
            243 => {
                // Op 243 inv_leave_merc = SetViewPose? 0x2B6A0 (UseInventoryItem? 0x5409E / 0x54D09 when the screen
                // leaves a merc): the view range +0x19E from the level byte +0x192 and item 3's type +0x24, so goggles
                // put on or taken off in the screen count at once (before 2026-11-26 the op had no handler here and the
                // range changed only at the next sector start). Under #70 F75 the library writes the range itself.
                let k = arg(0) as usize;
                if k < 48 && !(*w).soldiers.is_null() {
                    let r = std::slice::from_raw_parts_mut((*w).soldiers.add(k * REC), REC);
                    r[0x19E] = ja1logic::sector::view_pose(r[0x192], r[0x24]);
                }
                0
            }
            248 => {
                let g = arg(2) & 0xFF;
                let wd = &*w;
                (g < 200 && !wd.ground_items.is_null() && *wd.ground_items.add(12 * g as usize + 2) as i8 >= 0) as u32
            }
            249 => {
                ja1_pick_up(w, h, arg(0), arg(1), 0);
                0
            }
            250 => {
                let mut item = [0u8; 12];
                for k in 0..3 {
                    item[4 * k..4 * k + 4].copy_from_slice(&arg(1 + k).to_le_bytes());
                }
                ja1_put_item(w, h, arg(0), item.as_ptr(), arg(4), arg(5), arg(6), arg(7));
                0
            }
            _ => return None,
        })
    }
}

/// The host of invextra::run on the inventory screen.
struct ExtraIo<'s, 'a, 'b> {
    s: &'s mut InvScreen<'a>,
    sound: &'b mut crate::sound::Sound,
    playing: bool,
    /// The frame with the box while the box shows.
    boxed: Option<Vec<u8>>,
    t0: u64,
    shown: i64,
    box_ran: bool,
    /// When the box ended (the window's clock; the inventory time model, play.rs inv_ticks).
    end_at: Option<crate::dostime::Instant>,
    /// The sound ticks at the end of the box.
    tail_t0: Option<u64>,
}

impl crate::invextra::Host for ExtraIo<'_, '_, '_> {
    fn start(&mut self, member: &str, _rate: i32, _volume: i32) {
        // Sound::inv_extra plays at these numbers
        self.s.input.sound_restart();
        self.playing = self.sound.inv_extra(member);
    }
    fn show_box(&mut self, text: &str) -> Result<(), i32> {
        self.sound.speech_stall();
        // ShowMessage? 0x27BBE: the pointer goes, and a held item is the pointer: the box lies on the picture.
        self.s.input.pointer_box(true);
        let mut boxed = self.s.picture.clone();
        crate::msgbox::draw_tactical(&self.s.iso, &self.s.exe, self.s.tileset, text.as_bytes(), &mut boxed)?;
        self.boxed = Some(boxed);
        self.t0 = self.sound.ticks();
        Ok(())
    }
    fn box_end(&mut self) {
        self.sound.speech_resume();
        self.tail_t0 = Some(self.sound.ticks());
        self.boxed = None;
        self.s.input.pointer_box(false);
        self.box_ran = true;
        self.end_at = Some(crate::dostime::Instant::now());
        self.shown = (self.sound.ticks() - self.t0) as i64;
    }
    fn poll(&mut self, mode: i32) -> Option<crate::invextra::Poll> {
        let q = match &self.boxed {
            Some(b) => self.s.input.poll(b),
            None => self.s.input.poll(&self.s.frame),
        }?;
        // the box wait: the time of the poll passes here; the sound wait: refill below
        if mode == 0 {
            self.s.input.sound(self.sound);
        }
        self.s.mouse = (q.x, q.y);
        Some(crate::invextra::Poll { buttons: q.buttons, keys: q.keys })
    }
    fn elapsed(&mut self) -> i32 {
        box_ms(self.sound.ticks(), self.t0)
    }
    fn speaking(&mut self) -> bool {
        self.playing && self.sound.speaking()
    }
    fn refill(&mut self) {
        self.s.input.sound(self.sound);
    }
    fn queue(&mut self, key: u8) {
        self.s.keys.push_back(key);
    }
}

/// Host op 237 inv_extra (sound, text) (port_api.md): the member of `INV\EXTRA` and the text ("" = none).
pub fn extra_names(snd: i32, txt: i32) -> (&'static str, &'static str) {
    let member = match snd {
        1 => "EMPTY.8",
        2 => "HMM.8",
        3 => "HUH.8",
        4 => "NOROOM.8",
        _ => "",
    };
    let text = match txt {
        1 => "Empty",
        2 => "Drank...",
        3 => "OK",
        4 => "No Room",
        _ => "",
    };
    (member, text)
}

/// Step 3 "After the screen" (the wrapper 0x54D50): +0x1BB and +0x130 of the 8 mercs = 0, then reserve_ap for the
/// merc that opened the screen (ESI), also when the player switched to another merc inside the screen; the merc
/// shown last keeps its old reserved points (issue #2). The redraw after it sets opt_reload_msg (TacticalRedraw).
///
/// # Safety
/// As `InvScreen::op`.
pub unsafe fn after_screen(w: *mut Ja1World, h: *const Ja1Host, opener: usize) -> Option<u8> {
    let so = std::slice::from_raw_parts_mut((*w).soldiers, 48 * REC);
    if ja1logic::fanfix::on(72) {
        return Some(after_screen_fan(w, h, opener));
    }
    for k in 0..8 {
        so[k * REC + 0x1BB] = 0;
        so[k * REC + 0x130] = 0;
    }
    let slot = so[opener * REC + 0x17A];
    ja1_reserve_ap(w, h, slot as i32);
    // Port fix P11 (#71, #2 row 47): 0x54E7B reserves only for the opener; a merc switched to inside the screen
    // (the selected slot 0x284F11 at the end) keeps its old reserved points. Level `all` reserves for it too.
    let sel = (*w).selected;
    if ja1logic::fanfix::port_on(11) && sel < 8 && sel != slot {
        ja1_reserve_ap(w, h, sel as i32);
    }
    (*w).opt_reload_msg = 1;
    None
}

/// Fan fix F72 (#70 row 31 part, 1.15y "free movement", DarzaR): 1.15m InvScreenRun? 0x54DA6 zeroes +0x1BB and
/// +0x130 of the 8 mercs BEFORE the screen (`before_screen`); this is the end. Merc loop 0x54E79: +0x1BB = 0; a merc
/// in play (+0x182) whose +0x130 is negative (UseInventoryItem? 0x5436D ORs place - 1: place 0, the hand, gives 0xFF)
/// gets +0x177 = 0 unless its hand item is 0x4D, ClearTarget 0x56ED0 (DL 0: the five fields only), AnimStep 0x1F2C4
/// (helper 0x54283) and ReserveAp? 0x17C88. Then helper 0x54D1C calls SelectSoldier?(chosen, 1, 0) instead of the
/// opener's reserve + DrawStripBoxes: chosen = the opener's slot while the busy display 0x92DCE is on, else the
/// selected slot 0x284F11. Returns chosen; the caller runs the select. 1.15m always calls
/// LoadStripPccs?(1, 1) (1.13b only in view modes 0 / 1; strips::inv_end_strip has both rules).
///
/// # Safety
/// As `after_screen`.
unsafe fn after_screen_fan(w: *mut Ja1World, h: *const Ja1Host, opener: usize) -> u8 {
    for k in 0..8 {
        let so = std::slice::from_raw_parts_mut((*w).soldiers, 48 * REC);
        let r = k * REC;
        so[r + 0x1BB] = 0;
        if so[r + 0x182] == 0 || (so[r + 0x130] as i8) >= 0 {
            continue;
        }
        if so[r + 0x177] != 0 && so[r] != 0x4D {
            so[r + 0x177] = 0;
        }
        so[r + 0x1D8] = 0x40;
        so[r + 0x1C2] = 0x40;
        so[r + 0x1BE] = 0;
        so[r + 0xD0..r + 0xD2].copy_from_slice(&0xC41u16.to_le_bytes());
        so[r + 0xDC..r + 0xDE].copy_from_slice(&0xC41u16.to_le_bytes());
        ja1_anim_step(w, h, k as i32);
        ja1_reserve_ap(w, h, k as i32);
    }
    let so = std::slice::from_raw_parts((*w).soldiers, 48 * REC);
    let chosen = if (*w).view_hold != 0 { so[opener * REC + 0x17A] } else { (*w).selected };
    (*w).opt_reload_msg = 1;
    chosen
}

/// Fan fix F72: 1.15m InvScreenRun? 0x54D8D -> 0x54DA6 zeroes +0x1BB and +0x130 of the 8 mercs before DrawMercBody?
/// (`InvScreen::draw`) and the screen, so `InvScreen::draw`'s out-of-range +0x1BB flags are preserved.
///
/// # Safety
/// `w` a valid library world.
pub unsafe fn before_screen(w: *mut Ja1World) {
    if !ja1logic::fanfix::on(72) {
        return;
    }
    let so = std::slice::from_raw_parts_mut((*w).soldiers, 48 * REC);
    for k in 0..8 {
        so[k * REC + 0x1BB] = 0;
        so[k * REC + 0x130] = 0;
    }
}

/// Port fix P28 (#2 row 73): when the inventory screen closes with an item still on the cursor (right-click below
/// y = 181), 1.13b and 1.15m keep `selected` on whatever merc was selected before a pick-up opened another merc's
/// screen, so the bottom strip (and `CursorItemBack?`) belongs to that other merc — allowing a far-away merc to
/// receive the picked-up item. With P28 on, select `shown` (the merc holding the cursor item) instead.
pub fn held_select(chosen: Option<u8>, selected: u8, shown: usize, held: u8) -> Option<u8> {
    if ja1logic::fanfix::port_on(28) && held != 0 && shown < 8 {
        let cur = chosen.unwrap_or(selected);
        if cur != shown as u8 {
            return Some(shown as u8);
        }
    }
    chosen
}

/// panel.md "The small panel in the full view" step 5: after the inventory screen in mode 3 the panel ends.
pub fn wrapper_end(view_mode: u8, panel_ends: &mut u8) {
    if view_mode == 3 {
        *panel_ends = 1;
    }
}

/// What FUN_00054d50 0x54D50 (`screen_ran`) and then CursorItemToSoldier? 0x54EC8 (`picked`) do after the screen with an
/// item left on the cursor: the mouse limit under the panel and the mouse in row 191 (0xBF). The port keeps the limit in
/// the flag `cursor_drop`; only 0x54EC8 sets that flag. Result: the new flag and the position, if the mouse moves.
pub fn cursor_after(held: u8, drop: u8, mouse_x: i32, screen_ran: bool, picked: bool) -> (u8, Option<(i32, i32)>) {
    if held == 0 {
        return (drop, None);
    }
    let late = picked && drop == 0;
    (if late { 1 } else { drop }, (screen_ran || late).then_some((mouse_x, 191)))
}

/// The pointer of the screen: (the arrow, the held item at the mouse). UseInventoryItem? 0x53ACF ShowMouse? does
/// nothing while screen_drawn 0x92DCC is 0 (`ready` false), so neither shows then (#70 row 90, 1.13b).
pub fn pointer_parts(ready: bool, held_is_pointer: bool) -> (bool, bool) {
    (ready && !held_is_pointer, ready && held_is_pointer)
}

/// Insert #15706 part 3 (B10/B12; the maintainer: "pick up an item off the ground: the mouse pointer goes away", "the hand item
/// goes behind the hand box"): the held item is the pointer only while the mouse has a screen pixel. Key I and a
/// pick-up open this screen from the ui_revamp canvas as a retail screen in the floating window (Insert #15518); the
/// desktop pointer often stands outside that window then, where `pixel_of` gives (-1, -1). Before, the item sat
/// clipped at the picture corner and the system pointer was hidden: no pointer showed. Now the arrow shows outside and
/// the item comes back onto the pointer inside; no warp (Insert #15658 B12: the pointer leaves the window freely).
/// The 1.13b screen (and the port without ui_revamp) always has a pixel, so nothing changes there.
pub fn held_on_pointer(held_is_pointer: bool, mouse: (i32, i32)) -> bool {
    held_is_pointer && mouse.0 >= 0 && mouse.1 >= 0
}

/// Key I's rule (section 8): selected < 8, +0x138 ≠ 0, combat = 0 or screen_drawn ≠ 0, hp ≥ 15, +0x188 ≠ 1.
pub fn can_open(soldiers: &[u8], selected: u8, combat: u8, screen_drawn: u8) -> bool {
    if selected >= 8 {
        return false;
    }
    let s = &soldiers[selected as usize * REC..(selected as usize + 1) * REC];
    s[0x138] != 0 && (combat == 0 || screen_drawn != 0) && s[0x183] as i8 >= 15 && s[0x188] != 1
}

use ja1logic::ffi::{
    ja1_anim_step, ja1_max_ap, ja1_pick_up, ja1_put_item, ja1_reserve_ap, ja1_rest, ja1_select_soldier,
    ja1_sight_line,
};

/// #85 item_stats (Insert #14300): the band inputs for item `t` in the inventory of record `rec`. Op 231 passes no
/// place: a mouse on place 0's right-click rect of the inventory table (59..100 x 108..123, inventory.md "Item rects")
/// with entry 0 holding `t` gives entry 0's attachment (+3 type, +5 condition). The box of the cursor item (inventory.md
/// "The loop" step 1, info = 0; a right click passes info = 1) gives the cursor entry's own attachment.
unsafe fn band_stats(w: *mut Ja1World, h: *const Ja1Host, rec: usize, t: u8, mouse: (i32, i32), info: i32)
                     -> crate::iteminfo::Stats {
    if rec >= 48 || (*w).soldiers.is_null() {
        return crate::iteminfo::Stats::default();
    }
    let so = std::slice::from_raw_parts((*w).soldiers.add(rec * REC), REC);
    let merc = crate::iteminfo::merc_of(so, ja1_max_ap(w, h, rec as i32));
    let held = if (*w).held.is_null() { None } else { Some(std::slice::from_raw_parts((*w).held, 12)) };
    crate::iteminfo::Stats { merc: Some(merc), att: band_att(t, mouse, info, so, held), ..Default::default() }
}

/// The attachment (type, condition) the band of item `t` shows: the cursor entry's for the cursor box (info 0), entry
/// 0's for a right click on place 0 (59..100 x 108..123) when entry 0 holds `t`, else none.
fn band_att(t: u8, mouse: (i32, i32), info: i32, so: &[u8], held: Option<&[u8]>) -> (u8, u8) {
    if info == 0 {
        return match held {
            Some(c) if ja1logic::guns::shown(c[0], c[8]) == t => (c[3], c[5]),
            _ => (0, 0),
        };
    }
    let on_hand = (59..=100).contains(&mouse.0) && (108..=123).contains(&mouse.1) && ja1logic::guns::shown(so[0], so[8]) == t;
    if on_hand { (so[3], so[5]) } else { (0, 0) }
}

/// TimerElapsedMs 0x47040 for the remark box: sound ticks since the box showed, 10 ms each.
fn box_ms(now: u64, t0: u64) -> i32 {
    ((now - t0) * 10) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #85 Insert #14300: the band's attachment = the cursor entry's own for the cursor box (info 0), entry 0's for a
    /// right click on place 0, none elsewhere.
    #[test]
    fn band_attachment_source() {
        let mut so = [0u8; 12];
        so[0] = 2;
        so[3] = 0x5B;
        so[5] = 80;
        let mut cur = [0u8; 12];
        cur[0] = 2;
        cur[3] = 0x42;
        cur[5] = 60;
        assert_eq!(band_att(2, (0, 0), 0, &so, Some(&cur)), (0x42, 60), "cursor box: the cursor's attachment");
        assert_eq!(band_att(1, (0, 0), 0, &so, Some(&cur)), (0, 0), "cursor of another type");
        assert_eq!(band_att(2, (0, 0), 0, &so, None), (0, 0), "no cursor");
        assert_eq!(band_att(2, (80, 115), 1, &so, Some(&cur)), (0x5B, 80), "right click on place 0: entry 0's");
        assert_eq!(band_att(2, (80, 130), 1, &so, Some(&cur)), (0, 0), "right click off place 0");
    }

    /// Insert #14169: the inventory face blink counts 0..0x14 as the tactical eye state; states 0..2 last 100 ms.
    #[test]
    fn the_inventory_face_blinks_through_states_0_to_2() {
        let mut b = EyeBlink::new(0, 0x14, 0);
        assert_eq!(b.at(99), 0x14);
        assert_eq!((b.at(100), b.at(199), b.at(200), b.at(300)), (0, 0, 1, 2));
        let mut seen = vec![];
        for t in (300..5000).step_by(10) {
            seen.push(b.at(t));
        }
        assert!(seen.contains(&0) && seen.contains(&0x14), "{:?}", &seen[..20]);
    }

    /// Ledger row d057aca:ja1front:11953: the remark box time counts up from the box's own start, 10 ms per tick.
    #[test]
    fn the_remark_box_time_counts_from_its_start() {
        assert_eq!(box_ms(1000, 1000), 0);
        assert_eq!(box_ms(1250, 1000), 2500);
    }

    /// The remark box host: each poll of the box wait and each refill pass one sound tick of 10 ms (the box time
    /// counts these ticks), and a key read in the wait goes back to the screen's key queue.
    #[test]
    fn extra_box_host_ticks_and_keys() {
        use crate::invextra::Host;
        let mut input = ScriptInput { polls: VecDeque::from(vec![InvPoll { x: 1, y: 2, buttons: 0, flags: 0, keys: vec![] }]) };
        let (mut t0, mut blink) = ([0u8; 256], 0u8);
        let mut s = InvScreen::new("", "", 0, &[], &mut t0, &mut blink, &mut input, 0);
        let mut snd = crate::sound::Sound::with_files("", "");
        let mut io = ExtraIo { s: &mut s, sound: &mut snd, playing: false, boxed: None, t0: 0, shown: -1, box_ran: false, tail_t0: None, end_at: None };
        let t = io.sound.ticks();
        io.refill();
        assert_eq!(io.sound.ticks(), t + 1);
        assert!(io.poll(0).is_some());
        assert_eq!(io.sound.ticks(), t + 2);
        io.queue(0x1C);
        assert_eq!(io.s.keys, VecDeque::from(vec![0x1C]));
    }

    /// Op 243 inv_leave_merc = SetViewPose? 0x2B6A0: goggles put on in the screen set the view range at once.
    #[test]
    fn leave_merc_sets_the_view_range() {
        let mut input = ScriptInput { polls: VecDeque::new() };
        let (mut t0, mut blink) = ([0u8; 256], 0u8);
        let mut s = InvScreen::new("", "", 0, &[], &mut t0, &mut blink, &mut input, 0);
        let mut so = vec![0u8; 48 * REC];
        so[2 * REC + 0x192] = 3;
        so[2 * REC + 0x24] = 0x27;
        let mut w: Ja1World = unsafe { std::mem::zeroed() };
        w.soldiers = so.as_mut_ptr();
        let h: *const Ja1Host = std::ptr::null(); // op 243 needs no host
        assert_eq!(unsafe { s.op(&mut w, h, 243, &[2]) }, Some(0));
        assert_eq!(so[2 * REC + 0x19E], 9);
        so[2 * REC + 0x24] = 0;
        so[2 * REC + 0x192] = 2;
        unsafe { s.op(&mut w, h, 243, &[2]) };
        assert_eq!(so[2 * REC + 0x19E], 7);
    }

    /// Insert #14169 blink timing: a gap above 5000 ms restarts the count at `now` (one step only); states 0..2 last
    /// 100 ms, state 3 and above 100 + random(40) ms.
    #[test]
    fn the_blink_restarts_after_a_long_gap() {
        // next = 100: 5100 is not above 100 + 5000, so every step since 100 runs; 5101 is, so one step from 0x14 to 0.
        let mut b = EyeBlink::new(0, 0x14, 0);
        b.at(5100);
        assert_ne!(b.next, 5200, "no restart at exactly 5000 ms late (a restart gives state 0 up to 5200)");
        let mut b = EyeBlink::new(0, 0x14, 0);
        assert_eq!(b.at(5101), 0, "restart: one step");
        assert_eq!((b.at(5200), b.at(5201)), (0, 1), "state 0 lasts 100 ms after the restart");
        // State 3 gets the random part: from 2 at 100, state 3 starts at 100 and lasts 100 + r ms.
        let mut b = EyeBlink::new(0, 2, 0);
        assert_eq!(b.at(100), 3);
        let r = b.next - 200;
        assert!((1..0x28).contains(&r), "state 3 lasts 100 + r, r = {r}");
        assert_eq!(b.at(199 + r), 3);
        assert_eq!(b.at(200 + r), 4);
    }

    /// Host op 237 inv_extra: the four INV\EXTRA members and the four texts (port_api.md), anything else = none.
    #[test]
    fn extra_names_table() {
        assert_eq!(extra_names(1, 1), ("EMPTY.8", "Empty"));
        assert_eq!(extra_names(2, 2), ("HMM.8", "Drank..."));
        assert_eq!(extra_names(3, 3), ("HUH.8", "OK"));
        assert_eq!(extra_names(4, 4), ("NOROOM.8", "No Room"));
        assert_eq!(extra_names(0, 5), ("", ""));
    }

    /// panel.md step 5: only view mode 3 ends the small panel after the screen.
    #[test]
    fn wrapper_end_only_in_mode_3() {
        let mut e = 0;
        wrapper_end(2, &mut e);
        assert_eq!(e, 0);
        wrapper_end(3, &mut e);
        assert_eq!(e, 1);
    }

    /// 0x54D50 / 0x54EC8: the mouse limit flag and row 191 after the screen with an item on the cursor.
    #[test]
    fn cursor_after_rules() {
        assert_eq!(cursor_after(0, 0, 50, true, true), (0, None), "no item held: nothing");
        assert_eq!(cursor_after(5, 0, 50, false, false), (0, None), "neither step ran");
        assert_eq!(cursor_after(5, 0, 50, false, true), (1, Some((50, 191))), "0x54EC8 sets the limit");
        assert_eq!(cursor_after(5, 1, 50, false, true), (1, None), "limit already set: no move");
        assert_eq!(cursor_after(5, 0, 50, true, false), (0, Some((50, 191))), "0x54D50 moves, no limit");
    }

    /// Key I reads the selected merc's own record (slot 2 here, not slot 0).
    #[test]
    fn can_open_reads_the_selected_record() {
        let mut s = vec![0u8; 48 * REC];
        s[2 * REC + 0x138] = 1;
        s[2 * REC + 0x183] = 15;
        assert!(can_open(&s, 2, 0, 0));
        assert!(!can_open(&s, 1, 0, 0));
        assert!(!can_open(&s, 3, 0, 0));
        s[2 * REC + 0x188] = 1;
        assert!(!can_open(&s, 2, 0, 0));
    }

    #[test]
    fn can_open_rule() {
        let mut s = vec![0u8; 48 * REC];
        s[0x138] = 1;
        s[0x183] = 15;
        assert!(can_open(&s, 0, 0, 0));
        assert!(!can_open(&s, 8, 0, 0));
        assert!(!can_open(&s, 0, 1, 0)); // combat, screen not drawn
        assert!(can_open(&s, 0, 1, 1));
        s[0x183] = 14;
        assert!(!can_open(&s, 0, 0, 0));
        s[0x183] = 15;
        s[0x188] = 1;
        assert!(!can_open(&s, 0, 0, 0));
        s[0x188] = 0;
        s[0x138] = 0;
        assert!(!can_open(&s, 0, 0, 0));
    }
}
