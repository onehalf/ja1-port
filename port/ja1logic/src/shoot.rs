//! Shooting batch 1 (docs/spec/shooting.md; C interface in port_api.md): Launch (library op 81), Projectile step
//! (library op 136), Fire now (library op 39), Shot end, Projectile impact and Throw one. A child module of `ai`:
//! every op goes through `Ai::call` (the host_ops rule); Shot end, Projectile impact and Throw one are plain
//! procedures here, never host calls. World data is read again after every host call.
use super::fire::vt;
use super::search::{px, py, s16, step};
use super::{op, run, Ai, Ja1Host, Ja1World, KIND_THROW, NONE, NO_SLOT};

const NONE_I: i32 = NONE as i32;
const WEAPONS_LEN: usize = 256 * 6;
const SILENCER_LEN: usize = 17;
const SHOT_SOUND_LEN: usize = 34;
const IMPACT_NOISE_LEN: usize = 33;
pub(super) const SHOT_RANGE_LEN: usize = 9;
const CLASS_LEN: usize = 256;
const SILENCER: u8 = 0x5B;
const SFX_CHANNEL: i32 = 0x2B11;

/// Byte i of a world table of `len` bytes; null or out of range reads as 0.
// SPEC GAP: an index outside a table (e.g. shot_range[s8 facing] with a facing above 8 or below 0, an item above
// the table) reads 0.
pub(super) fn tbl(p: *const u8, len: usize, i: i64) -> u8 {
    if p.is_null() || i < 0 || i as u64 >= len as u64 {
        return 0;
    }
    unsafe { p.add(i as usize).read() }
}

impl Ai {
    fn sh_item_type(&self, item: u8, b: usize) -> u8 {
        tbl(unsafe { (*self.w).item_types }, crate::perks::item_types_len(), item as i64 * 12 + b as i64)
    }
    fn sh_weapon(&self, item: u8, b: usize) -> u8 {
        tbl(unsafe { (*self.w).weapons }, WEAPONS_LEN, item as i64 * 6 + b as i64)
    }
    fn sh_silencer(&self, i: u8) -> u8 {
        tbl(unsafe { (*self.w).silencer }, SILENCER_LEN, i as i64)
    }
    fn sh_t0_class(&self, t: i32) -> u8 {
        tbl(unsafe { (*self.w).t0_class }, CLASS_LEN, self.tb(t, 0) as i64)
    }
    fn sh_story(&self, i: usize) -> u8 {
        let p = unsafe { (*self.w).story };
        if p.is_null() { 0 } else { unsafe { p.add(i).read() } }
    }

    /// The thrown rock lands (op 176 LAND_ITEM, item 0x5D, condition 100). Mod merc_perks (Insert #14316 slice 8b,
    /// c14294 "rocks never run out"): Wink's rock comes back to his empty main hand (count 1, condition 100) and does
    /// not land.
    fn rock_lands(&self, slot: i32, t: i32, x: i32, y: i32) {
        // Insert #14788: the baseball (mod item 0x88) lands and comes back as the baseball.
        let item = crate::perks::landed_rock(self.rd8(0x1F5));
        if crate::perks::pitcher(slot as usize, self.rd8(0x179)) && self.rd8(0) == 0 {
            self.wr8(0, item);
            self.wr8(1, 1);
            self.wr8(2, 100);
            if unsafe { (*self.w).selected } as i32 == slot {
                self.call(op::ITEM_COND, &[0, slot, 0, 1]);
            }
            return;
        }
        self.call(op::LAND_ITEM, &[slot, t, item as i32, 100, x, y]);
    }

    // ---- Throw one (the entry at record offset e) ----
    pub(super) fn throw_one(&self, e: usize) {
        let c = self.s8(e + 1);
        if c <= 0 {
            return;
        }
        if self.sh_item_type(self.rd8(e), 6) == 1 || c == 1 {
            for k in 0..12 {
                self.wr8(e + k, 0);
            }
            return;
        }
        self.wr8(e + 2, self.rd8(e + 8));
        for k in 1..=(c - 2).max(0) as usize {
            self.wr8(e + 7 + k, self.rd8(e + 8 + k));
        }
        self.wr8(e + c as usize + 6, 0);
        self.wr8(e + 1, self.rd8(e + 1).wrapping_sub(1));
    }

    /// The silenced loudness u8(cdiv(100 − s8 +5, cdiv(100, v − 1)) + 1) (div_zero when a divisor is 0).
    fn silenced(&self, v: u8) -> u8 {
        let q = self.cdiv(100, v as i32 - 1);
        (self.cdiv(100 - self.s8(5), q) + 1) as u8
    }

    // ---- Launch (op 81) ----
    /// A silencer on the gun. Fan fix F43 (#70 row 93; 1.15m LaunchProjectile 0x59187 / ShotEnd 0x56E05 ->
    /// tail 0x8AD5A): it works only at condition >= 10 (signed byte +5).
    fn silencer_on(&self) -> bool {
        self.rd8(3) == SILENCER && (!crate::fanfix::on(43) || self.s8(5) >= 10)
    }

    fn slope(&self, d: i32, n: i32) -> i32 {
        self.cdiv((if d < 0 { -1 } else { 1 }) + self.cdiv(2 * d, n), 2)
    }
    /// Launch step 4 for a gun: the start height and the height step of a bullet that flies `dist` pixels to its end.
    pub(super) fn bullet_height(&self, dist: i32) {
        self.wr16(0xCA, 0);
        self.wr32(0xCC, 15);
        let h = self.random(1001) + 4500;
        self.wr16(0xF2, h as u16);
        let g = |o: usize| s16(self.rd16(o) as i32);
        let e8 = self.slope(g(0xE2) - g(0xF2), dist);
        self.wr16(0xE8, e8 as u16);
    }
    /// Launch step 5: the pixel line from (+0xE4, +0xE6) to (+0xDE, +0xE0).
    pub(super) fn line_start(&self) {
        let mut dx = self.rd16(0xDE).wrapping_sub(self.rd16(0xE4));
        let mut dy = self.rd16(0xE0).wrapping_sub(self.rd16(0xE6));
        self.wr8(0x1FB, 1);
        self.wr16(0xFA, if (dx as i16) < 0 { 0xFFFF } else { 1 });
        if (dx as i16) < 0 {
            dx = dx.wrapping_neg();
        }
        self.wr16(0xFC, if (dy as i16) < 0 { 0xFFFF } else { 1 });
        if (dy as i16) < 0 {
            dy = dy.wrapping_neg();
        }
        let (major, minor);
        if (dx as i16) < (dy as i16) {
            self.wr16(0xFE, 0);
            self.wr16(0x100, self.rd16(0xFC));
            major = dy;
            minor = dx;
        } else {
            self.wr16(0x100, 0);
            self.wr16(0xFE, self.rd16(0xFA));
            major = dx;
            minor = dy;
        }
        self.wr16(0x104, minor.wrapping_mul(2));
        self.wr16(0xF8, minor.wrapping_mul(2).wrapping_sub(major));
        self.wr16(0x102, minor.wrapping_mul(2).wrapping_sub(major.wrapping_mul(2)));
    }

    pub(super) fn launch(&self) {
        let slot = self.slot();
        // Mod gun_roles (Insert #16242 part 2): the other pellets of this shot (none = one retail bullet).
        let (burst, pellets) = crate::guns::volley_take(slot as usize, self.rd8(0));
        crate::trace::attack::launch(self.s);
        // 1.
        if self.s8(1) < 0 {
            return;
        }
        // 2.
        self.wr16(0xE4, (s16(self.rd16(0x116) as i32) + 2) as u16);
        self.wr16(0xE6, (s16(self.rd16(0x118) as i32) + 4) as u16);
        let g = |o: usize| s16(self.rd16(o) as i32);
        let dist = (g(0xE4) - g(0xDE)).abs().max((g(0xE6) - g(0xE0)).abs());
        self.wr16(0xC8, 0);
        if dist < 2 {
            return;
        }
        // 3.
        self.wr8(0x1BF, 3);
        self.wr8(0x1F5, self.rd8(0));
        crate::guns::shot_set(self.s, self.hand_row(self.s));
        // Mod ammo_types (Insert #16361 part 2): every pellet and every bullet of a burst has the type in the gun.
        crate::guns::round_set(self.s, crate::ammo::in_gun(self.rd8(0), self.rd8(9)));
        self.wr16(0x1E6, self.rd16(0xDC));
        if self.sh_item_type(self.rd8(0), 2) == KIND_THROW {
            let id = crate::trace::attack::throw(self.s);
            crate::trace::roll(crate::trace::Roll::Throw { by: slot as u8, item: self.rd8(0), tile: s16(self.rd16(0xDC) as i32), id });
        }
        self.wr8(0x1C6, self.rd8(0x1A1));
        self.wr8(0x1BE, 0);
        if self.rd8(0x1C2) == 0xFE {
            self.wr8(0x1C2, 0x40);
        }
        if self.rd8(0x1C3) != 0 {
            self.wr8(0x1C3, 0);
            self.wr8(0x1C2, 0x40);
        }
        // 4.
        let slope = |d: i32, n: i32| self.slope(d, n);
        let it = self.rd8(0x1F5);
        if self.sh_item_type(it, 2) == KIND_THROW {
            self.wr16(0xF2, 8500);
            self.wr16(0xCA, if self.rd8(0x1B3) == 3 { 9000 } else { 22000 });
            let half = self.cdiv(dist, 2);
            let e8 = slope(g(0xCA) - g(0xF2), half);
            self.wr16(0xE8, e8 as u16);
            let ea = slope(g(0xE2) - g(0xCA), half);
            self.wr16(0xEA, ea as u16);
            self.wr8(0x1CB, 2);
            if slot < 8 {
                self.call(op::STAT_PRACTICE, &[slot, 3, 2, 0]);
                // Mod merc_perks (Insert #14915): a thrown rock or ball trains dexterity (3), not explosives (6).
                // Mod off and every other thrown item (grenades) = retail stat 6.
                let second = if crate::perks::merc_perks_on() && crate::perks::is_rock(it) { 3 } else { 6 };
                self.call(op::STAT_PRACTICE, &[slot, second, 2, 0]);
            }
        } else {
            self.bullet_height(dist);
            self.wr8(0x1CB, self.sh_weapon(self.rd8(0), 4));
            if slot < 8 {
                self.call(op::STAT_PRACTICE, &[slot, 8, 1, 0]);
            }
        }
        // 5.
        self.line_start();
        if !pellets.is_empty() {
            self.launch_pellets(&pellets, burst);
            self.muzzle_light(!burst);
        }
        // 6.
        unsafe {
            (*self.w).busy = (*self.w).busy.wrapping_add(1);
            (*self.w).busy_timer = 5000;
        }
        // 7., 8.
        self.shot_sound(it);
        self.spend_round();
        // 9.
        if crate::guns::is_volley(slot as usize) {
            self.volley_run(|a| {
                let g = |o: usize| s16(a.rd16(o) as i32);
                a.near_impact((g(0xE4) - g(0xDE)).abs().max((g(0xE6) - g(0xE0)).abs()));
            });
        } else {
            self.near_impact(dist);
        }
    }

    /// Launch step 7: the sound of a shot with item `it`.
    pub(super) fn shot_sound(&self, it: u8) {
        if it < 17 {
            if self.silencer_on() {
                let q = self.cdiv(100, self.sh_silencer(it) as i32 - 1);
                let v = ((self.cdiv(100 - self.s8(5), q) + 1) as u8).wrapping_mul(10).wrapping_add(20);
                self.call(op::SFX, &[0x17, SFX_CHANNEL, v.min(120) as i32, 1]);
            } else if crate::guns::shot_gun(self.s).is_some_and(|g| g.id == crate::guns::GUNS[0].id) {
                self.call(op::SFX, &[crate::guns::UZI_SFX, SFX_CHANNEL, crate::guns::UZI_VOLUME, 1]);
            } else {
                let p = unsafe { (*self.w).shot_sound };
                let snd = tbl(p, SHOT_SOUND_LEN, 2 * it as i64);
                if snd < 0x63 {
                    let vol = tbl(p, SHOT_SOUND_LEN, 2 * it as i64 + 1) as i8 as i32;
                    self.call(op::SFX, &[snd as i32, SFX_CHANNEL, vol, 1]);
                }
            }
        }
    }

    /// Launch step 8: the wear roll and the round of a shot.
    pub(super) fn spend_round(&self) {
        let slot = self.slot();
        if slot < 8 || self.sh_item_type(self.rd8(0), 2) == KIND_THROW {
            // a.
            if self.rd8(0) <= 0x0E {
                let n = (self.sh_item_type(self.rd8(0), 5) as i8 as i32) * 2;
                if self.random(s16(n)) == 0 {
                    self.wr8(2, self.rd8(2).wrapping_sub(1));
                }
            }
            // b.
            self.wr8(0x1E4, self.rd8(2));
            // c.
            if self.sh_item_type(self.rd8(0), 2) == KIND_THROW {
                self.throw_one(0);
            } else {
                self.wr8(1, self.rd8(1).wrapping_sub(1));
            }
            // d.
            if self.rd8(1) == 0 {
                if self.rd8(0x1F5) <= 0x0E {
                    self.wr8(0x1CD, 0);
                    self.wr32(0xB4, 2000);
                } else {
                    for k in 0..12 {
                        self.wr8(k, 0);
                    }
                }
            }
            // e.
            if unsafe { (*self.w).selected } as i32 == slot {
                self.call(op::ITEM_COND, &[0, slot, 0, 1]);
            }
        }
    }

    /// Launch step 9: an end point at most 20 pixels away is hit at once.
    pub(super) fn near_impact(&self, dist: i32) {
        if dist <= 20 {
            self.wr16(0xC8, dist as u16);
            self.wr16(0xE4, self.rd16(0xDE));
            self.wr16(0xE6, self.rd16(0xE0));
            // SPEC GAP: the spec says only that t is read before Shot end; x and y must be read before it too
            // (Shot end sets +0xE4 / +0xE6 to NONE; reading them after gives x = 3129, y = 3133, which the
            // original never passes: ai_diff --only launch --port).
            let t = s16(self.rd16(0xDC) as i32);
            let x = s16(self.rd16(0xE4) as i32) - 8;
            let y = s16(self.rd16(0xE6) as i32) - 4;
            self.shot_end(0, 0);
            self.projectile_impact(t, x, y, 1);
        }
    }

    // ---- Shot end ----
    pub(super) fn shot_end(&self, silent: u8, notify: u8) {
        let slot = self.slot();
        // Mod gun_roles: while other pellets of the shot fly, only the record fields of this one end (no alert, no
        // noise, the attack goes on).
        let part = crate::guns::others(slot as usize) > 0;
        // 1.
        if silent == 0 && !part {
            if self.rd8(0x1D8) < 0x30 {
                self.call(op::SHOT_ALERT, &[slot, notify as i32]);
            }
            let it = self.rd8(0x1F5);
            if it <= 0x0E {
                let mut v = self.sh_silencer(it);
                if self.silencer_on() {
                    v = self.silenced(v);
                }
                let tile = s16(self.rd16(0x114) as i32);
                self.call(op::MAKE_NOISE, &[slot, tile, self.rd8(0x1B3) as i32, v as i32, 5]);
            }
        }
        // 2.
        for o in [0xDC, 0xDE, 0xE0, 0xE4, 0xE6, 0x1E6] {
            self.wr16(o, NONE);
        }
        self.wr8(0x1BF, 0);
        self.wr8(0x1C7, 0);
        self.wr8(0x1FF, 0);
        self.wr8(0x1BC, 1);
        // 3.
        unsafe {
            if (*self.w).busy > 0 && !part {
                (*self.w).busy -= 1;
            }
        }
    }

    // ---- Projectile step (op 136) ----
    pub(super) fn projectile_step(&self) {
        // Mod gun_roles: the pellets of a shot all step on the record's timer.
        if self.rd8(0x1BF) == 3 && crate::guns::others(self.s) > 0 {
            if self.rd32(0xCC) as i32 <= 0 {
                self.volley_run(|a| {
                    a.wr32(0xCC, 0);
                    a.bullet_step();
                });
            }
            return;
        }
        self.bullet_step();
    }

    fn bullet_step(&self) {
        let slot = self.slot();
        let g = |o: usize| s16(self.rd16(o) as i32);
        // 1.
        if self.rd32(0xCC) as i32 > 0 {
            return;
        }
        self.wr32(0xCC, 15);
        // 2.
        let mut prev = vt(g(0xE4), g(0xE6));
        let mut n: u8 = 0;
        let me = g(0x114);
        // 3.
        let mut t;
        loop {
            // a.
            if g(0xF8) < 0 {
                self.wr16(0xE4, self.rd16(0xE4).wrapping_add(self.rd16(0xFE)));
                self.wr16(0xE6, self.rd16(0xE6).wrapping_add(self.rd16(0x100)));
                self.wr16(0xF8, self.rd16(0xF8).wrapping_add(self.rd16(0x104)));
            } else {
                self.wr16(0xE4, self.rd16(0xE4).wrapping_add(self.rd16(0xFA)));
                self.wr16(0xE6, self.rd16(0xE6).wrapping_add(self.rd16(0xFC)));
                self.wr16(0xF8, self.rd16(0xF8).wrapping_add(self.rd16(0x102)));
            }
            // b.
            t = vt(g(0xE4), g(0xE6));
            self.wr16(0xC8, self.rd16(0xC8).wrapping_add(1));
            self.wr16(0xF2, self.rd16(0xF2).wrapping_add(self.rd16(0xE8)));
            if g(0xF2) < 0 {
                self.wr16(0xF2, 0);
            }
            if g(0xCA) != 0 && g(0xF2) > g(0xCA) {
                self.wr16(0xF2, self.rd16(0xCA));
                self.wr16(0xE8, if self.rd8(0x1C9) != 0 { self.rd16(0xEA) } else { 0 });
            }
            // c.
            if t != prev && t != me {
                self.wr8(0x1FB, self.rd8(0x1FB).wrapping_add(1));
                if step(prev, t.wrapping_sub(prev)) != t {
                    self.shot_end(0, 1);
                    if crate::guns::is_volley(self.s) {
                        // Mod gun_roles: the frame ends the attack (One frame step 4) when no pellet flies and no
                        // person still reacts to a hit.
                        unsafe { (*self.w).active_slot = slot as u8 };
                    } else {
                        self.call(op::FIRE, &[slot]);
                    }
                    self.wr16(0xE2, 0);
                    return;
                }
                prev = t;
            }
            // d.
            if t != me {
                let skip = self.rd8(0x1FF);
                if skip != 0 && skip as u16 <= self.rd16(0xC8) {
                    self.wr8(0x1FF, 0);
                }
                // The out record starts as skip = the skip argument, chance = 0 (shooting.md batch 5).
                let mut out = [self.rd8(0x1FF), 0, 0, 0, 0, 0, 0, 0];
                let args = [
                    g(0xF2),
                    g(0xE4),
                    g(0xE6),
                    g(0xC8),
                    self.rd8(0x1C6) as i32,
                    self.rd8(0x1FF) as i32,
                    g(0xCA),
                    g(0xDC),
                    self.s8(0x1BC),
                ];
                let r = self.call_out(op::HIT_TEST, &args, &mut out);
                self.wr8(0x1FF, out[0]);
                if r != 0 && !(crate::guns::is_volley(self.s) && self.pellet_passes(t)) {
                    let x = g(0xE4) - 8;
                    let y = g(0xE6) - 6 - self.cdiv(g(0xF2), 600);
                    self.shot_end(0, 0);
                    self.projectile_impact(t, x, y, r as i32);
                    return;
                }
            }
            // e.
            n = n.wrapping_add(1);
            if !((n as i32) < self.s8(0x1CB) || t == me) {
                break;
            }
        }
        // 4.
        if self.rd8(0x1C9) == 0
            && (g(0xE4) == NONE_I
                || tbl(unsafe { (*self.w).shot_range }, SHOT_RANGE_LEN, self.s8(0x1A1) as i64) as i8 as i32 >= g(0xC8)
                || self.tb(t, 1) >= 0x27
                || self.tb(t, 2) >= 0x10)
        {
            self.wr8(0x1C7, 0);
            return;
        }
        // 5.
        self.wr8(0x1C7, 1);
        self.wr16(0xF6, self.rd16(0xE4));
        let h = g(0xF2);
        let thrown = self.rd8(0x1C9) != 0;
        if thrown && h > 18000 {
            self.wr16(0x9E, self.rd16(0xE6).wrapping_sub(18));
        } else {
            let v = g(0xE6) - self.cdiv(h, if thrown { 1000 } else { 400 });
            self.wr16(0x9E, v as u16);
        }
        // 6.
        let q = self.cdiv(h, 1000);
        if q <= 2 {
            self.wr8(0x1C5, 0);
        } else if q <= 22 {
            self.wr8(0x1C5, (0xD2 + (q - 3) / 2) as u8);
        }
    }

    // ---- Fire now (op 39) ----
    pub(super) fn fire_now(&self) {
        // Mod gun_roles: the attack ends when the last pellet stops; the frame asks again.
        if (self.rd8(0x1BF) == 3 || crate::guns::queued(self.s) > 0) && crate::guns::is_volley(self.s) {
            return;
        }
        // Insert #16389: nor while a red drum waits; the frame asks again for the active slot.
        if super::barrels::waiting() {
            unsafe { (*self.w).active_slot = self.slot() as u8 };
            return;
        }
        // 1.
        if self.rd8(0x1D6) != 0 && matches!(self.rd8(0x1D1), 0x0B | 0x0C | 0x0E | 0x10) {
            self.wr8(0x1D1, 0);
            self.wr16(0x132, NONE);
            self.wr8(0x1D6, 0);
        }
        crate::trace::roll(crate::trace::Roll::Done { by: self.slot() as u8, id: crate::trace::attack::flies(self.s) }); // (fight log only)
        // 2.
        self.wr16(0xDC, NONE);
        unsafe { (*self.w).active_slot = NO_SLOT };
        // 3.
        if unsafe { (*self.w).turn_moves } != 0 {
            self.call(op::NEXT_TURN, &[1]);
        } else if unsafe { (*self.w).interrupt_go } != 0 {
            self.call(op::MERC_INTERRUPT, &[]);
        }
    }

    // ---- Projectile impact ----
    fn roll_explode(&self, c: i32) -> bool {
        c >= 10 && self.random(100) - self.random(50) < c
    }
    fn impact_effect(&self, t: i32) {
        let r = self.random(6500);
        let f = self.random(2);
        let combat = unsafe { (*self.w).combat } as i8 as i32;
        self.call(op::EFFECT, &[t, self.rd8(0x1C9) as i32, f, r - 2000 * combat, self.slot(), 0]);
    }
    /// "Explosive" of Projectile impact step 2. Returns the tile the caller's later steps use: `t`, or under fan
    /// fix F52 the tile the landed item really went to (1.15m ProjectileImpact keeps LandItem's EAX in EDI).
    fn explosive(&self, t: i32, x: i32, y: i32, hit: i32, it: u8, c: i32) -> i32 {
        let slot = self.slot();
        // SPEC GAP: Roll is evaluated where it is used (not when hit = −1; again for "then if Roll").
        // Mod merc_perks, Smoke's Never dud (Insert #15515 part 5): his throw goes off with no roll.
        if hit == -1 || crate::perks::never_dud(self.rd8(0x179)) || self.roll_explode(c) {
            self.call(op::EXPLODE, &[slot, t, self.s8(0x1C9), hit]);
            return t;
        }
        let landed = self.call(op::LAND_ITEM, &[slot, t, it as i32, c, x, y]) as i32;
        let t = if crate::fanfix::on(52) { s16(landed) } else { t };
        crate::trace::roll(crate::trace::Roll::Dud { by: slot as u8, item: it, tile: t, id: crate::trace::attack::flies(self.s) });
        if self.roll_explode(c) {
            crate::trace::attack::fuse(t, slot);
            self.impact_effect(t);
        }
        t
    }
    fn set_tile_effect(&self, t: i32) {
        unsafe { (*self.w).effect_tile = t as i16 };
        self.call(op::TILE_EFFECT, &[t, 0]);
    }

    pub(super) fn projectile_impact(&self, t: i32, x: i32, y: i32, hit: i32) {
        // (fight log only: the attack of this bullet or item, and the end of an item with no explosion)
        let (id, thrown) = (crate::trace::attack::flies(self.s), self.rd8(0x1C9) != 0);
        let _run = crate::trace::attack::run(id);
        self.impact(t, x, y, hit);
        if thrown && id != 0 && !crate::trace::attack::explodes(id) {
            crate::trace::roll(crate::trace::Roll::ThrowEnd { id });
        }
    }
    fn impact(&self, t: i32, x: i32, y: i32, hit: i32) {
        let slot = self.slot();
        let t = s16(t);
        let (mut x, mut y) = (x, y);
        // 1.
        unsafe { (*self.w).active_slot = slot as u8 };
        let it = self.rd8(0x1F5);
        let mut vol = 0x58;
        // Extra X04 IMPACT (#70 row 29; 1.15m 0x57159 -> cave 0x48AF7, switch bit 0x20): no hit noise (and no
        // Random(3) for it).
        if !crate::fanfix::extra_on(4) {
            let loud = if it < 33 {
                tbl(unsafe { (*self.w).impact_noise }, IMPACT_NOISE_LEN, it as i64) as i32
            } else {
                self.random(3)
            };
            self.call(op::MAKE_NOISE, &[slot, t, self.sh_t0_class(t) as i32, loud as u8 as i32, 4]);
        }
        // 2. / 3.
        let o = self.occupant(t as u16);
        let c = self.s8(0x1E4);
        if o != NO_SLOT {
            let o = o as usize;
            // a.
            if unsafe { (*self.w).combat } != 0 {
                self.set_tile_effect(t);
            }
            // b.
            unsafe { (*self.w).in_flight = (*self.w).in_flight.wrapping_add(1) };
            // c.
            if self.rd8_of(o, 0x17A) >= 0x28 || slot >= 0x28 {
                if unsafe { (*self.w).replay_m } == 0 {
                    unsafe { (*self.w).replay_m = 1 };
                    let cs = unsafe { (*self.w).cur_sector } as i8 as i32;
                    self.call(op::REPLAY_EVENT, &[cs, cs, 0x4D]);
                }
                if self.rd8_of(o, 0x17A) >= 0x28 && unsafe { (*self.w).first_hit } as i8 == 1 {
                    unsafe { (*self.w).first_hit = 2 };
                }
            }
            // d.
            if self.rd8(0x1C9) != 0 {
                if self.s8(0x1C9) > 1 {
                    let _ = self.explosive(t, x, y, hit, it, c);
                } else {
                    let mut d = self.random(4) + 1;
                    // Mod merc_perks (Insert #14316 slice 8b): Wink's Pitcher adds dexterity / 10 (c14451).
                    // Insert #14744: his rock hits the head (PITCH_HEIGHT) and takes PITCH_BREATH fatigue points (arg 6 < 0
                    // of op 110; other throwers pass 6 args as the original).
                    if crate::perks::pitcher(slot as usize, self.rd8(0x179)) {
                        d += crate::perks::pitch_damage_of(it, self.rd8(0x18C) as i32);
                        let (ph, pb) = (crate::perks::PITCH_HEIGHT, crate::perks::PITCH_BREATH);
                        self.call(op::TAKE_DAMAGE, &[o as i32, ph, d, 1, slot, NONE_I, -pb]);
                    } else {
                        self.call(op::TAKE_DAMAGE, &[o as i32, 2500, d, 1, slot, NONE_I]);
                    }
                    self.rock_lands(slot, t, x, y);
                }
                return;
            }
            // e.
            let d = s16(self.call(op::BULLET_DAMAGE, &[slot]) as i32);
            let h = s16(self.rd16(0xF2) as i32);
            match crate::guns::round(self.s) {
                0 => self.call(op::TAKE_DAMAGE, &[o as i32, h, d, 1, slot, NONE_I]),
                // Mod ammo_types: the 8th argument = the type of the round, for the armour
                k => self.call(op::TAKE_DAMAGE, &[o as i32, h, d, 1, slot, NONE_I, 1, k as i32]),
            };
            if crate::guns::is_volley(self.s) {
                self.pellet_text(o);
            }
            if slot < 8 && crate::guns::once(self.s, 1) {
                self.call(op::STAT_PRACTICE, &[slot, 8, 1, 0]);
            }
            return;
        }
        // 4.
        let st = self.tile_standable(t);
        // a.
        if self.s8(0x1C9) > 0 {
            if self.s8(0x1C9) > 1 {
                let t = self.explosive(t, x, y, hit, it, c);
                if unsafe { (*self.w).combat } != 0 {
                    self.set_tile_effect(t);
                }
            } else {
                self.rock_lands(slot, t, x, y);
            }
            return;
        }
        // Insert #16389: a red drum waits for the end of the attack and keeps its tile until then.
        super::barrels::hit(self.w, t, slot);
        // b.
        if slot >= 0x28 && self.rd8(0x1D8) < 8 && crate::guns::once(self.s, 2) {
            self.call(op::STAT_PRACTICE, &[self.rd8(0x1D8) as i32, 2, 1, 0]);
        }
        // c.
        if unsafe { (*self.w).cur_sector } as i32 == self.sh_story(0x17) as i8 as i32
            && self.sh_story(0x15) == 0
            && self.sh_story(0x16) == 0
            && self.tb(t, 1) == 0xAE
        {
            self.call(op::STORY_HIT, &[]);
        }
        // d.
        if self.tb(t, 2) >= 0x10 && s16(self.rd16(0x116) as i32) <= 0 {
            unsafe { (*self.w).fx_id = 0 };
        } else {
            let (r, sound);
            if self.tb(t, 1) == 0 && self.sh_t0_class(t) >= 8 {
                r = self.call(op::PUFF, &[t, x, y, 0, 5, self.s8(0x1C9), 1]) as u8;
                sound = 0x11;
            } else {
                if st < 0 {
                    x = px(t) - 8;
                    y = py(t) - 7;
                }
                r = self.call(op::PUFF, &[t, x, y, 1, 5, 0, 1]) as u8;
                if self.tb(t, 1) != 0 {
                    sound = self.random(3) + 0x14;
                    vol = 0x28;
                } else {
                    sound = 0x13;
                }
            }
            unsafe {
                (*self.w).fx_id = r;
                (*self.w).anim_signal = r as i8 as i32;
            }
            self.call(op::SFX, &[sound, SFX_CHANNEL, vol, 1]);
        }
        // e.
        if st < 0 {
            let mut v = self.call(op::DOOR_LOOKUP, &[t]) as i32;
            if v > 100 {
                v -= 70;
            }
            if v < s16(self.call(op::BULLET_DAMAGE, &[slot]) as i32) && self.random(3) == 0 {
                self.call(op::BREAK_OBJECT, &[t, self.tb(t, 1) as i32, 1]);
                self.wr8(0x9D, 1);
                self.call(op::STAT_PRACTICE, &[slot, 8, 2, 0]);
            }
        }
    }
}

// ---- entry points (shooting.md) ----
/// UseThrow? 0x535E8 on the item entry at record offset `entry` (0..0x84) of record `slot`.
/// SPEC GAP: a slot outside 0..47, an entry offset past 0x84 or a null world / host does nothing.
#[no_mangle]
pub extern "C" fn ja1_use_throw(w: *mut Ja1World, h: *const Ja1Host, slot: i32, entry: i32) {
    if (0..=0x84).contains(&entry) {
        run(w, h, slot, (), |a| a.throw_one(entry as usize))
    }
}
// SPEC GAP: a slot outside 0..47 (or a null world / host / soldier buffer) does nothing.
#[no_mangle]
pub extern "C" fn ja1_launch(w: *mut Ja1World, h: *const Ja1Host, slot: i32) {
    run(w, h, slot, (), |a| a.launch())
}
#[no_mangle]
pub extern "C" fn ja1_projectile_step(w: *mut Ja1World, h: *const Ja1Host, slot: i32) {
    run(w, h, slot, (), |a| a.projectile_step())
}
#[no_mangle]
pub extern "C" fn ja1_fire_now(w: *mut Ja1World, h: *const Ja1Host, slot: i32) {
    run(w, h, slot, (), |a| a.fire_now())
}
#[no_mangle]
pub extern "C" fn ja1_shot_end(w: *mut Ja1World, h: *const Ja1Host, slot: i32, silent: i32, notify: i32) {
    run(w, h, slot, (), |a| a.shot_end(silent as u8, notify as u8))
}
#[no_mangle]
pub extern "C" fn ja1_projectile_impact(w: *mut Ja1World, h: *const Ja1Host, slot: i32, tile: i32, x: i32, y: i32, hit: i32) {
    run(w, h, slot, (), |a| a.projectile_impact(s16(tile), x, y, hit))
}

#[cfg(test)]
mod guard_tests {
    use super::*;

    unsafe extern "C" fn seq(ctx: *mut std::os::raw::c_void, _n: i32) -> i32 {
        let v = &mut *(ctx as *mut Vec<i32>);
        v.remove(0)
    }

    /// Roll of Projectile impact (0x5713C: Random(100) - Random(50), cmp with the condition, jge 0x572D3 = no roll):
    /// true only when the difference is below c.
    #[test]
    fn roll_explode_strict_below() {
        let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
        let mut vals: Vec<i32> = vec![30, 0, 29, 0, 9, 0];
        let h = Ja1Host { ctx: &mut vals as *mut Vec<i32> as *mut std::os::raw::c_void, random: Some(seq), call: None,
                          host_ops: 0 };
        let ai = Ai { w: &mut *w, h: &h, s: 0 };
        assert!(!ai.roll_explode(30));
        assert!(ai.roll_explode(30));
        assert!(!ai.roll_explode(9));
        assert_eq!(vals, vec![9, 0]);
    }

    #[test]
    fn guard_tbl_range() {
        // Port rule (SPEC GAP): an index outside the table or a null table reads 0; the byte past the end is 9.
        let buf = [7u8, 1, 2, 3, 4, 9];
        let p = buf[1..].as_ptr();
        assert_eq!(tbl(p, 4, 3), 4);
        assert_eq!(tbl(p, 4, 4), 0);
        assert_eq!(tbl(std::ptr::null(), 4, 4), 0);
        assert_eq!(tbl(p, 4, -1), 0);
    }

    unsafe extern "C" fn log_ops(ctx: *mut std::os::raw::c_void, op: i32, a: *const i32, n: i32, _o: *mut u8,
                                 _os: i32) -> u32 {
        let args = std::slice::from_raw_parts(a, n.max(0) as usize).to_vec();
        (*(ctx as *mut Vec<(i32, Vec<i32>)>)).push((op, args));
        0
    }

    /// Rock lands of slot 2 (profile `p`, main hand `hand`, selected slot `sel`) at tile 300, x 5, y 6: the host ops
    /// and the main hand entry (item, count, condition) after it.
    fn land(p: u8, hand: u8, sel: u8) -> (Vec<(i32, Vec<i32>)>, [u8; 3]) {
        let mut sol = vec![0u8; 48 * 0x200];
        let b = 2 * 0x200;
        sol[b + 0x179] = p;
        sol[b] = hand;
        sol[b + 1] = 7;
        sol[b + 2] = 9;
        let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
        w.soldiers = sol.as_mut_ptr();
        w.selected = sel as _;
        let mut log: Vec<(i32, Vec<i32>)> = vec![];
        let h = Ja1Host { ctx: &mut log as *mut _ as *mut std::os::raw::c_void, random: None, call: Some(log_ops),
                          host_ops: !0 };
        let ai = Ai { w: &mut *w, h: &h, s: 2 };
        ai.rock_lands(2, 300, 5, 6);
        drop(ai);
        (log, [sol[b], sol[b + 1], sol[b + 2]])
    }

    /// Mod merc_perks (Insert #14316 slice 8b): Wink's rock comes back to his empty main hand (count 1, condition 100)
    /// and does not land; the hand picture redraws (ITEM_COND) only when he is the selected merc. A full hand, another
    /// merc or mod off = retail op 176 LAND_ITEM (slot, tile, 0x5D, 100, x, y) with the hand untouched.
    #[test]
    fn rock_comes_back_to_wink() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let wink = crate::perks::WINK;
        let retail = vec![(op::LAND_ITEM, vec![2, 300, 0x5D, 100, 5, 6])];
        crate::perks::merc_perks_set(true);
        let back_sel = land(wink, 0, 2);
        let back = land(wink, 0, 3);
        let full = land(wink, 4, 2);
        let other = land(50, 0, 2);
        crate::perks::merc_perks_set(false);
        let off = land(wink, 0, 2);
        assert_eq!(back_sel, (vec![(op::ITEM_COND, vec![0, 2, 0, 1])], [crate::perks::ROCK, 1, 100]));
        assert_eq!(back, (vec![], [crate::perks::ROCK, 1, 100]));
        assert_eq!(full, (retail.clone(), [4, 7, 9]));
        assert_eq!(other, (retail.clone(), [0, 7, 9]));
        assert_eq!(off, (retail, [0, 7, 9]));
    }

    unsafe extern "C" fn r0(_ctx: *mut std::os::raw::c_void, _n: i32) -> i32 {
        0
    }

    /// The damage (op TAKE_DAMAGE argument 3) of a thrown rock (+0x1C9 = 1) from slot 0 (profile `p`, dexterity
    /// `dex`) that hits slot 1 on tile 100, with Random = 0 (base damage 1).
    fn rock_damage(p: u8, dex: u8) -> Option<i32> {
        rock_args(p, dex).map(|a| a[2])
    }

    /// The op TAKE_DAMAGE arguments of the rock of `rock_damage`.
    fn rock_args(p: u8, dex: u8) -> Option<Vec<i32>> {
        let mut sol = vec![0u8; 48 * 0x200];
        sol[0x179] = p;
        sol[0x18C] = dex;
        sol[0x1C9] = 1;
        sol[0x1F5] = crate::perks::ROCK;
        sol[0x200 + 0x17A] = 1;
        let mut tiles = vec![0u8; 3136 * 8];
        tiles[100 * 8 + 5] = 1;
        let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
        w.soldiers = sol.as_mut_ptr();
        w.tiles = tiles.as_mut_ptr();
        let mut log: Vec<(i32, Vec<i32>)> = vec![];
        let h = Ja1Host { ctx: &mut log as *mut _ as *mut std::os::raw::c_void, random: Some(r0), call: Some(log_ops),
                          host_ops: !0 };
        ja1_projectile_impact(&mut *w, &h, 0, 100, 5, 6, 1);
        ROCK_HIT_PRACTICE.with(|v| {
            *v.borrow_mut() = log.iter().filter(|(x, _)| *x == op::STAT_PRACTICE).map(|(_, a)| a[1]).collect()
        });
        log.iter().find(|(x, _)| *x == op::TAKE_DAMAGE).map(|(_, a)| a.clone())
    }
    thread_local!(static ROCK_HIT_PRACTICE: std::cell::RefCell<Vec<i32>> = const { std::cell::RefCell::new(vec![]) });

    /// Insert #14914 (cause checked 2026-11-29): a rock or ball HIT gives the thrower no stat practice at all (Impact
    /// step d calls TAKE_DAMAGE only; blast kinds 8 / 9 are mustard gas, not a rock), so the launch (#14915) is the
    /// only explosives source of a rock; mod on or off, Wink or another merc.
    #[test]
    fn rock_hit_trains_nothing() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        for on in [true, false] {
            crate::perks::merc_perks_set(on);
            for p in [crate::perks::WINK, 50] {
                assert!(rock_args(p, 75).is_some());
                assert_eq!(ROCK_HIT_PRACTICE.with(|v| v.borrow().clone()), Vec::<i32>::new(), "mod {on}, profile {p}");
            }
        }
        crate::perks::merc_perks_set(false);
    }

    /// The STAT_PRACTICE stats of Launch (slot 0) of thrown item `it` (its type row kind 0x95 = KIND_THROW).
    fn launch_practice(it: u8) -> Vec<i32> {
        let mut sol = vec![0u8; 48 * 0x200];
        sol[0] = it;
        sol[0x116] = 100; // x: launch from (102, 4) to (0, 0) = distance 102
        let mut types = vec![0u8; 0x8B * 12]; // room for the mod balls; the rules read item_types_len() bytes
        for t in [crate::perks::ROCK, 0x88, 0x89, 0x8A, 0x1A] {
            types[t as usize * 12 + 2] = KIND_THROW;
        }
        let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
        w.soldiers = sol.as_mut_ptr();
        w.item_types = types.as_mut_ptr();
        let mut log: Vec<(i32, Vec<i32>)> = vec![];
        let h = Ja1Host { ctx: &mut log as *mut _ as *mut std::os::raw::c_void, random: Some(r0), call: Some(log_ops),
                          host_ops: !0 };
        ja1_launch(&mut *w, &h, 0);
        log.iter().filter(|(x, _)| *x == op::STAT_PRACTICE).map(|(_, a)| a[1]).collect()
    }

    /// Insert #14915: with merc_perks on, the launch of a rock or ball trains dexterity twice (3, 3); mod off and a
    /// thrown grenade (0x1A) keep retail dexterity then explosives (3, 6).
    #[test]
    fn rock_launch_trains_dexterity() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::perks::merc_perks_set(true);
        let (rock, ball, grenade) = (launch_practice(crate::perks::ROCK), launch_practice(0x88), launch_practice(0x1A));
        crate::perks::merc_perks_set(false);
        let off = launch_practice(crate::perks::ROCK);
        assert_eq!(rock, vec![3, 3], "rock, mod on");
        assert_eq!(ball, vec![3, 3], "baseball, mod on");
        assert_eq!(grenade, vec![3, 6], "grenade, mod on");
        assert_eq!(off, vec![3, 6], "rock, mod off");
    }

    /// Mod merc_perks Pitcher (Insert #14316 slice 8b, c14451): Wink's thrown rock does Random(4) + 1 + dexterity / 10;
    /// another merc or mod off = retail Random(4) + 1.
    #[test]
    fn pitcher_rock_damage() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let wink = crate::perks::WINK;
        crate::perks::merc_perks_set(true);
        let (on, low, other) = (rock_damage(wink, 75), rock_damage(wink, 9), rock_damage(50, 75));
        crate::perks::merc_perks_set(false);
        let off = rock_damage(wink, 75);
        assert_eq!(on, Some(8), "Wink, dexterity 75");
        assert_eq!(low, Some(1), "Wink, dexterity 9");
        assert_eq!(other, Some(1), "another merc");
        assert_eq!(off, Some(1), "mod off");
    }

    /// The rock_damage of a thrown item `thrown` (+0x1F5).
    fn thrown_damage(p: u8, dex: u8, thrown: u8) -> Option<i32> {
        thrown_damage_lv(p, dex, thrown, 0)
    }

    /// thrown_damage with the thrower's level +0x192 = `level`.
    fn thrown_damage_lv(p: u8, dex: u8, thrown: u8, level: u8) -> Option<i32> {
        let mut sol = vec![0u8; 48 * 0x200];
        sol[0x179] = p;
        sol[0x192] = level;
        sol[0x18C] = dex;
        sol[0x1C9] = 1;
        sol[0x1F5] = thrown;
        sol[0x200 + 0x17A] = 1;
        let mut tiles = vec![0u8; 3136 * 8];
        tiles[100 * 8 + 5] = 1;
        let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
        w.soldiers = sol.as_mut_ptr();
        w.tiles = tiles.as_mut_ptr();
        let mut log: Vec<(i32, Vec<i32>)> = vec![];
        let h = Ja1Host { ctx: &mut log as *mut _ as *mut std::os::raw::c_void, random: Some(r0), call: Some(log_ops),
                          host_ops: !0 };
        ja1_projectile_impact(&mut *w, &h, 0, 100, 5, 6, 1);
        let d = log.iter().find(|(x, _)| *x == op::TAKE_DAMAGE).map(|(_, a)| a[2]);
        let landed = log.iter().find(|(x, _)| *x == op::LAND_ITEM).map(|(_, a)| a[2]);
        d.map(|d| d * 1000 + landed.unwrap_or(-1))
    }

    /// Insert #14788: Wink's baseball = his rock damage + BALL_DMG and it comes back as the ball (his hand is empty:
    /// no LAND_ITEM); another merc's ball = rock damage 1 and lands as the ball 0x88; mod off = rock 0x5D lands.
    #[test]
    fn baseball_damage_and_landing() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (wink, ball) = (crate::perks::WINK, crate::perks::BALL);
        crate::perks::merc_perks_set(true);
        let (w_ball, w_rock, other) = (thrown_damage(wink, 75, ball), thrown_damage(wink, 75, 0x5D), thrown_damage(50, 75, ball));
        crate::perks::merc_perks_set(false);
        let off = thrown_damage(50, 75, ball);
        assert_eq!(w_ball, Some((8 + crate::perks::BALL_DMG) * 1000 - 1), "Wink: ball back in hand");
        assert_eq!(w_rock, Some(8000 - 1));
        assert_eq!(other, Some(1000 + ball as i32), "another merc: the ball lands");
        assert_eq!(off, Some(1000 + 0x5D), "mod off: retail rock lands");
    }

    /// Insert #14744 Pitcher round 2: Wink's rock hits at PITCH_HEIGHT (head) and takes PITCH_BREATH breath (arg 6 < 0);
    /// another merc or mod off = the retail 6 args (height 2500, torso).
    #[test]
    fn pitcher_rock_head_breath() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let wink = crate::perks::WINK;
        crate::perks::merc_perks_set(true);
        let (on, other) = (rock_args(wink, 75), rock_args(50, 75));
        crate::perks::merc_perks_set(false);
        let off = rock_args(wink, 75);
        assert_eq!(on, Some(vec![1, crate::perks::PITCH_HEIGHT, 8, 1, 0, NONE_I, -crate::perks::PITCH_BREATH]));
        assert_eq!(other, Some(vec![1, 2500, 1, 1, 0, NONE_I]));
        assert_eq!(off, Some(vec![1, 2500, 1, 1, 0, NONE_I]));
        assert_eq!((crate::perks::PITCH_HEIGHT, crate::perks::PITCH_BREATH), (5000, 3000));
    }

    /// Insert #14893 part 2: Wink's ball damage follows the ball (+ 2 baseball / + 2 worn / + 4 spiked over his rock
    /// damage), not his rank: level 3 over start level 3 / 1 = Rank I / III give the same numbers.
    #[test]
    fn baseball_damage_by_rank() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let wink = crate::perks::WINK;
        crate::perks::merc_perks_set(true);
        let mut got = vec![];
        for start in [3u8, 1] {
            let mut edt = vec![0u8; 64 * 0x5A];
            edt[wink as usize * 0x5A + 0x44] = start;
            crate::perks::start_levels_set(&edt);
            got.push(crate::perks::BALLS.map(|b| thrown_damage_lv(wink, 75, b, 3).map(|d| (d + 1) / 1000)));
        }
        let rock3 = thrown_damage_lv(wink, 75, 0x5D, 3).map(|d| (d + 1) / 1000);
        crate::perks::start_levels_set(&[]);
        crate::perks::merc_perks_set(false);
        let s = Some;
        assert_eq!(got, vec![[s(12), s(12), s(20)]; 2], "ball / worn / spiked: rock 8 + 4 / 4 / 12 at Rank I and III");
        assert_eq!(rock3, Some(8), "rock: no rank step");
    }
}
