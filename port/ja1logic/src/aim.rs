//! Shooting batch 5 (docs/spec/shooting.md "Batch 5"; C interface in port_api.md): Start attack (library op 79) with
//! Aim posture, Attack go (library op 80), Fire gun, Chance to hit (library op 46), Hit test (library op 48) and
//! Blast kind. A child module of `ai`: every op goes through `Ai::call` (the host_ops rule). World data is read
//! again after every host call.
use super::damage::{get16, get8};
use super::fire::vt;
use super::search::{px, py, s16, world_dist};
use super::{op, run, Ai, Ja1Host, Ja1World, NONE, NO_SLOT};

const POSTURE_LEN: usize = 256;
/// The item place of hand and pockets 1..6 (0x93D59 = 0 7 8 9 10 11 1).
const POCKETS: [usize; 7] = [0, 7, 8, 9, 10, 11, 1];
const WINDOW_LEN: usize = 2056;
const ATTACK_SOUND_LEN: usize = 10;
const DIFF_MOD_LEN: usize = 6;
const WEAPONS_LEN: usize = 256 * 6;
const CLASS_LEN: usize = 256;

/// Blast kind of an item type t (ExplosiveKind? 0x5AB78).
pub(super) fn blast_kind(t: u8) -> u8 {
    match t {
        0..=0x15 => 0,
        0x16..=0x1B => t - 0x12,
        0x1C | 0x1D => 2,
        _ if crate::perks::is_rock(t) => 1, // Insert #14788: 0x5D, or the baseball (mod)
        _ => 3,
    }
}

/// Water tile (t0, t1) (soldier_update.md).
fn water_tile(t0: u8, t1: u8) -> bool {
    t0 >= 0x6C && t1 != 0x1C && t1 != 0x1F
}

impl Ai {
    /// The current animation word of record r.
    pub(super) fn a_anim_of(&self, r: usize) -> u16 {
        self.rd16_of(r, 0x1E8 + 2 * self.rd8_of(r, 0x1F3) as usize)
    }
    /// Mod merc_perks (Insert #15515 part 7): Triage's to-be-hit term of target record `t` on tile `tile` (step 8 b;
    /// `anim_term` = the target's own -20 applied). Doc = a merc record 0..7 in the sector that bandages
    /// (perks::triage_bandages); his patient = the merc on his task 5 tile (+0xD6). 0 for anyone else.
    fn triage_term(&self, t: usize, tile: i32, anim_term: bool) -> i32 {
        let bandages = |k: usize| self.rd8_of(k, 0x182) != 0
            && crate::perks::triage_bandages(self.rd8_of(k, 0x179), self.rd8_of(k, 0x1B9), self.rd8_of(k, 0),
                                             self.a_anim_of(k));
        if t < 8 && bandages(t) {
            return crate::perks::triage_hit(self.rd8_of(t, 0x192), false, anim_term);
        }
        match (0..8).find(|&k| k != t && self.rd8_of(k, 0x1B9) == 5 && s16(self.rd16_of(k, 0xD6) as i32) == tile
                          && bandages(k)) {
            Some(k) => crate::perks::triage_hit(self.rd8_of(k, 0x192), true, anim_term),
            None => 0,
        }
    }
    fn a_s16_of(&self, r: usize, off: usize) -> i32 {
        self.rd16_of(r, off) as i16 as i32
    }
    fn a_wr8_of(&self, r: usize, off: usize, v: u8) {
        if let Some(o) = Ai::new(self.w, self.h, r as i32) {
            o.wr8(off, v);
        }
    }
    fn a_weapon(&self, item: u8, b: usize) -> u8 {
        get8(unsafe { (*self.w).weapons }, WEAPONS_LEN, item as i64 * 6 + b as i64)
    }
    // SPEC GAP: off the map (e.g. the tile of a missed shot after Throw scatter, read by Attack go) the original
    // reads past the tile map; the port reads byte 5 as 0 there (occupant 0), as the other tile reads do.
    pub(super) fn a_occupant(&self, t: i32) -> u8 {
        let o = self.tb(t, 5) & 0x7F;
        if o >= 0x30 { NO_SLOT } else { o }
    }
    fn a_t1_class(&self, b: u8) -> u8 {
        get8(unsafe { (*self.w).t1_class }, CLASS_LEN, b as i64)
    }
    /// Aim direction from the soldier's tile to `tile`: (direction, the u16 for +0x10A).
    pub(super) fn aim_dir(&self, tile: i32) -> (u8, u16) {
        let me = s16(self.rd16(0x114) as i32);
        super::update::aim_dir(px(me), py(me), px(tile), py(tile))
    }

    // ---- Start attack (op 79) ----
    pub(super) fn start_attack(&self, tile: i32) {
        let slot = self.slot();
        let tile = s16(tile);
        // 1.
        if self.rd8(0x1BE) != 1 {
            return;
        }
        // 2.
        let (d, word) = self.aim_dir(tile);
        self.wr16(0x10A, word);
        self.wr8(0x1A2, d);
        // 3.
        self.aim_posture(tile);
        // 4.
        let occ = self.a_occupant(tile);
        // 5. (Body Slam Part A, Insert #14664: It's fist = the Knife with count 1.)
        let (hand, count) = (self.hand_item(), self.hand_count());
        if count != 0 {
            self.wr8(0x1BE, 2);
            self.wr16(0xDC, tile as u16);
        }
        // 6.
        if hand as i8 <= 0xE && count == 0 && self.call(op::RELOADED, &[slot]) != 0 {
            self.shot_end(1, 0);
            self.u_forget_attack(true);
            return;
        }
        // 7.
        self.wr8(0x1C9, blast_kind(hand));
        // 8.
        if occ == NO_SLOT || slot >= 8 || occ >= 8 {
            return;
        }
        // 9.
        let o = occ as usize;
        if self.rd8(0x162 + o) == 0 && self.rd8(0x19C) != 3 {
            self.call(op::MERC_MESSAGE, &[slot, 8, occ as i32, 0, 1]);
        }
        // 10.
        self.wr8(0x162 + o, 1);
        self.a_wr8_of(o, 0x162 + self.s, 1);
        self.wr8(0x1D8, NO_SLOT);
    }

    /// Aim posture (slot, tile).
    pub(super) fn aim_posture(&self, tile: i32) {
        // 1.
        let a = self.a_anim_of(self.s) as i16 as i32;
        if self.anim_col(a as u16, 1) == 0 || !(0..256).contains(&a) || water_tile(self.rd8(0x1B2), self.rd8(0x1B4)) {
            return;
        }
        // 2.
        // Body Slam Part A (Insert #14664): It's empty hand takes the Knife's aim posture.
        let it = if self.rd8(1) != 0 { self.rd8(0) } else if self.hand_item() != self.rd8(0) { self.hand_item() } else { 0 };
        let (d, word) = self.aim_dir(tile);
        self.wr16(0x10A, word);
        // 3.
        let mut code = 0;
        let si = crate::guns::pose(it, self.rd8(8)) as i8 as i32;
        if it != 0 && si <= 0x10 {
            if si >= 0xF {
                if !(0x22..=0x24).contains(&a) {
                    code = 0x22;
                }
            } else if si >= 8 {
                if !(0x1E..=0x20).contains(&a) {
                    code = 0x1E;
                }
            } else if !(0x1A..=0x1C).contains(&a) {
                code = 0x1A;
            }
        }
        // 4.
        if code != 0 {
            self.call(op::SET_ANIM, &[self.slot(), code, 0, 1]);
        }
        // 5.
        if d != self.rd8(0x1A2) {
            if self.hand_item() < 0xF && code == 0 {
                self.call(op::SPEND_AP, &[self.slot(), 1, 0xA]);
            }
            self.wr8(0x1A2, d);
        }
    }

    // ---- Attack go (op 80) ----
    pub(super) fn attack_go(&self) {
        let slot = self.slot();
        let g = |o: usize| s16(self.rd16(o) as i32);
        // 1.
        if self.rd8(0x1BE) != 2 {
            return;
        }
        // #70 F32 (row 23): 1.15m 0x5AD6A waits while something still animates (busy 0x92E38 > 0).
        if crate::fanfix::on(32) && unsafe { (*self.w).busy } > 0 {
            return;
        }
        if !matches!(self.a_anim_of(self.s), 0x1B | 0x1F | 0x23) || g(0xDC) == NONE as i32 {
            return;
        }
        // 2.
        self.fire_gun(g(0xDC));
        // 3.
        let t = g(0xDC);
        let occ = self.a_occupant(t);
        let (x, y, ex, ey) = (g(0x116), g(0x118), g(0xDE), g(0xE0));
        // 4.
        if occ >= 0x30 || (occ < 0x28 && slot < 0x28) {
            let last = if occ >= 0x30 { 0x40 } else { occ as i32 };
            if self.call(op::SIGHT_LINE, &[slot, x + 2, y + 4, t, ex, ey, 0x58, 14, last]) != 0 {
                self.wr8(0x1FF, (x - ex).abs().max((y - ey).abs()) as u8);
            }
        } else {
            let i = if occ >= 0x28 { occ - 0x28 } else { occ } as usize;
            if self.s8(0x13A + i) == 1 {
                let (ox, oy) = (self.a_s16_of(occ as usize, 0x116), self.a_s16_of(occ as usize, 0x118));
                self.wr8(0x1FF, (x - ox).abs().max((y - oy).abs()) as u8);
            }
        }
        // 5.
        let it = self.hand_item(); // Body Slam Part A (Insert #14664): the fist stabs as the Knife
        let it = crate::guns::pose(it, self.rd8(8));
        let code = if it <= 7 {
            let near = self.call(op::TILE_DIST, &[t, g(0x114)]) as i32;
            if near < 2 && (occ >= 0x30 || self.a_anim_of(occ as usize) < 4) {
                0x2D
            } else {
                0x1C
            }
        } else if it <= 0xE {
            0x20
        } else if it <= 0x10 {
            if unsafe { (*self.w).combat } != 0 && slot >= 8 {
                self.call(op::FOCUS, &[slot, 0]);
            }
            0x24
        } else {
            return;
        };
        // 6.
        self.call(op::SET_ANIM, &[slot, code, 0, 1]);
    }

    // ---- Fire gun ----
    pub(super) fn fire_gun(&self, tile: i32) {
        let slot = self.slot();
        let tile = s16(tile);
        let g = |o: usize| s16(self.rd16(o) as i32);
        // 1.
        if unsafe { (*self.w).combat } != 0 {
            if slot >= 8 && self.s8(0x9C) > 0 {
                self.call(op::FOCUS, &[slot, 0]);
            }
            unsafe { (*self.w).effect_tile = tile as i16 };
        }
        // 2. (Body Slam Part A, Insert #14664: It's fist is the Knife, no shot.)
        let it = self.hand_item() as i8 as i32;
        if it == 0xF || it == 0x10 {
            return;
        }
        // 3.
        let c = self.call(op::SHOT_AP, &[slot, tile]) as u8 as i32;
        let class = self.a_weapon(it as u8, 0);
        let snd = get16(unsafe { (*self.w).attack_sound }, ATTACK_SOUND_LEN, 2 * class as i64) as i16 as i32;
        // Mod burst (Insert #16242 part 4): a burst has no aim clicks (Shot AP holds its extra AP).
        // Slice 3: an enemy's burst takes the place of the AI's aim clicks.
        let foe = self.enemy_burst(tile, c);
        if foe {
            crate::guns::burst_done_set(self.s);
        }
        let burst = foe || self.burst_mode();
        let aim = if burst { 0 } else { self.s8(0x1FD) };
        let amount = (c + aim + if foe { self.burst_ap() } else { 0 }) as i8 as i32;
        let ap_before = self.s8(0x1A5); // (fight log only, Insert #16426 part 2)
        self.call(op::SPEND_AP, &[slot, amount, snd]);
        // 4.
        let occ = self.a_occupant(tile);
        if occ < NO_SLOT {
            let o = occ as usize;
            // a.
            self.wr16(0xDE, self.rd16_of(o, 0x116).wrapping_add(2));
            self.wr16(0xE0, self.rd16_of(o, 0x118).wrapping_add(4));
            // b.
            let r = self.random(20) as i8 as i32;
            let e2 = if r < 16 {
                self.random(2500) + 2500
            } else if r < 19 {
                self.random(1001) + 5000
            } else {
                self.random(2500)
            };
            self.wr16(0xE2, e2 as u16);
            // c.
            let a = self.a_anim_of(o);
            if a <= 3 || a >= 0x39 {
                let v = self.cdiv(g(0xE2), 6);
                self.wr16(0xE2, v as u16);
            }
        } else {
            // a.
            self.wr16(0xDE, px(tile) as u16);
            self.wr16(0xE0, py(tile) as u16);
            match self.rd8(0x1A2) {
                1 | 2 | 8 => self.wr16(0xE0, self.rd16(0xE0).wrapping_add(5)),
                4 | 5 | 6 => self.wr16(0xE0, self.rd16(0xE0).wrapping_sub(5)),
                _ => {}
            }
            // b.
            let e2 = self.empty_end(tile) as u16;
            self.wr16(0xE2, e2);
        }
        // 5.
        let ch = self.call(op::CHANCE_TO_HIT, &[slot, tile, aim as u8 as i32]) as i8 as i32;
        // Mod merc_perks (Insert #15515 part 8): a merc's shot marks its target for Beth's Follow My Lead (after this
        // shot's chance).
        if occ < NO_SLOT && (slot as usize) < 8 {
            crate::perks::follow_mark(slot as usize, self.rd8(0x179), occ as usize);
        }
        // Mod merc_perks (Insert #17197 part 2): a kid's gun attack helps his siblings (Roach Motel), after this
        // shot's chance.
        if (slot as usize) < 8 {
            crate::perks::kid_fired(self.rd8(0x179));
        }
        // Mod gun_roles (Insert #16242 part 2): a shotgun fires pellets, each with its own roll.
        let pellets = crate::guns::pellets(self.hand_row(self.s)).filter(|_| crate::guns::roles_on());
        // The fight log's record of this attack (Insert #16426 part 2): reads only, no op call, no random draw.
        let fired = |mode: u8, n: usize, chance: i32| {
            let id = crate::trace::attack::aim(self.s);
            if crate::trace::rolls_on() {
                let from = g(0x114);
                crate::trace::roll(crate::trace::Roll::Fire {
                    by: slot as u8,
                    gun: self.hand_row(self.s),
                    round: crate::ammo::in_gun(self.rd8(0), self.rd8(9)),
                    mode,
                    n: n as u8,
                    aim,
                    chance,
                    from,
                    at: tile,
                    target: if occ < NO_SLOT { occ } else { 0xFF },
                    dist: crate::ai::tile_distance(tile, from),
                    ap: ap_before,
                    cost: amount,
                    rounds: self.s8(1),
                    cond: self.s8(2),
                    id,
                });
            }
        };
        if burst {
            let chances = self.burst_chances(tile, ch);
            fired(1, chances.len(), chances[0]);
            self.fire_pellets(tile, &chances, self.hand_gun(self.s).and_then(|g| g.burst.as_ref()).map_or(0, |b| b.spread), true);
        } else if let Some((count, spread)) = pellets {
            fired(2, count as usize, ch);
            self.fire_pellets(tile, &vec![ch; count as usize], spread, false);
        } else {
            fired(0, 1, ch);
            self.fire_bullet(tile, ch);
        }
        // 8.
        self.wr16(0xD0, tile as u16);
        // Extra X10 fixed_perks (Insert #14271 todo 1): a relentless merc locks on the soldier he aims at.
        if crate::perks::lock_rule_mod() && self.s < 8 && self.rd8(0x19C) == 3 {
            let o = (self.tb(tile, 5) & 0x7F) as usize;
            crate::ai::perk_target_set(self.s as usize, (o < 0x30).then_some(o));
        }
    }

    /// Fire gun step 4, no soldier on `tile`, part b: the end height of the bullet by the object there.
    pub(super) fn empty_end(&self, tile: i32) -> i32 {
        let b = self.tb(tile, 1);
        let k = self.a_t1_class(b);
        if (6..=8).contains(&k) || (k == 9 && matches!(b, 0xE2 | 0xE3)) {
            5000
        } else if k == 9 {
            2000
        } else {
            0
        }
    }

    /// Fire gun steps 5 (the roll) to 7 of one bullet.
    fn fire_bullet(&self, tile: i32, ch: i32) {
        let g = |o: usize| s16(self.rd16(o) as i32);
        let r = (self.random(100) + 1) as i8 as i32;
        crate::trace::roll(crate::trace::Roll::Hit { by: self.slot() as u8, chance: ch, roll: r, id: crate::trace::attack::aimed(self.s) });
        if r <= ch {
            // 6.
            self.wr8(0x1BC, 1);
            self.wr16(0xDC, tile as u16);
            self.wr8(0x1FC, (ch - r) as u8);
        } else {
            // 7.
            self.wr8(0x1BC, 0);
            let m = (r - ch) as u8;
            self.wr8(0x1FC, 0);
            let d = world_dist(g(0x116), g(0x118), g(0xDE), g(0xE0));
            self.throw_scatter(m, s16(d));
            let mut v = self.cdiv(g(0xE2) * (m as i8 as i32), 100);
            if self.random(2) != 0 {
                v = -v;
            }
            self.wr16(0xE2, (self.rd16(0xE2) as i32 + v - d) as u16);
            if g(0xE2) < 0 {
                self.wr16(0xE2, 0);
            }
        }
    }

    // ---- Chance to hit (op 46) ----
    pub(super) fn chance_to_hit(&self, tile: i32, aim: u8) -> i32 {
        let slot = self.slot();
        let tile = s16(tile);
        let aim = aim as i32;
        let g = |o: usize| s16(self.rd16(o) as i32);
        let u = |r: usize, o: usize| self.rd8_of(r, o) as i32;
        let s = |r: usize, o: usize| self.rd8_of(r, o) as i8 as i32;
        let me = self.s;
        // 1.
        let mut c = self.chance_base(me);
        // 2.
        if tile == g(0xD0) {
            c += 10;
        }
        c += 10 * aim;
        // 3.
        if slot >= 0x28 {
            let dif = unsafe { (*self.w).difficulty } as i8 as i64;
            c += get16(unsafe { (*self.w).diff_mod }, DIFF_MOD_LEN, 2 * dif) as i16 as i32;
        }
        // 4.
        if u(me, 0x1B9) == 4 {
            c = (c - 20).max(1);
        }
        // 5.
        let mut d = world_dist(g(0x116), g(0x118), px(tile), py(tile));
        // 6.
        // Fan fix F43 (#70 row 93; 1.15m 0x566F7 -> tail 0x8AD3A, 0x5671D -> tail 0x8AD4D): sun goggles need
        // condition >= 10 and the scope condition > 9 (signed bytes), else they give nothing.
        let worn = crate::fanfix::on(43);
        if u(me, 0x24) == 0x27 && (!worn || s(me, 0x26) >= 10) {
            d -= self.cdiv(d, 10);
        }
        if u(me, 3) == 0x42 && (!worn || s(me, 5) > 9) && d > 150 && aim != 0 {
            let q = s16(self.cdiv((d - 150) * aim * 15, 100));
            d -= self.cdiv(q * s(me, 5), 100);
        }
        // 7.
        c += self.cdiv(75 - d, 3);
        // 8.
        let o = self.a_occupant(tile);
        if o < NO_SLOT {
            let t = o as usize;
            let a = self.a_anim_of(t) as u8 as i32;
            // a.
            if (a <= 3 || a >= 0x39) && d > 20 {
                c -= self.cdiv(d - 20, 3);
            }
            // b.
            let anim_term = (5..=7).contains(&a) || (14..=16).contains(&a);
            if anim_term {
                c -= 20;
            }
            // Mod merc_perks (Insert #15515 part 7, Triage): Doc's patient (the merc on his task 5 tile) gets the same
            // -20 while he bandages (not on top of his own animation term); Rank III: -10 more for Doc and patient.
            if crate::perks::merc_perks_on() {
                c += self.triage_term(t, tile, anim_term);
            }
            // c.
            if d > 75 && u(t, 0x1B1) != 0 && matches!(u(t, 0x1B3), 1 | 2 | 4 | 5 | 6 | 7) {
                c -= 5;
            }
            // d.
            if s(t, 0x183) >= 15 {
                // Extra X03 AIM (#70 row 56; 1.15m 0x56831 -> cave 0x21141 -> 0x3528D): the target's AP at sector
                // entry +0x139, and -23 when the sides differ and the shooter does not see the target now.
                let p = if crate::fanfix::extra_on(3) {
                    let (si, ti) = (u(me, 0x17A), u(t, 0x17A));
                    let seen = if si < 0x28 && ti >= 0x28 {
                        u(me, 0x112 + ti as usize)
                    } else if si >= 0x28 && ti < 0x28 {
                        u(me, 0x13A + ti as usize)
                    } else {
                        1
                    };
                    if seen != 1 {
                        c -= 0x17;
                    }
                    u(t, 0x139)
                } else {
                    self.max_ap(t)
                };
                let used = if p > s(t, 0x1A5) { (p - u(t, 0x1A5)) as u8 as u32 } else { 0 };
                let mut m = if used != 0 {
                    ((p.wrapping_mul(u(t, 0x1F2)) as u32) / used) as u8 as i32
                } else {
                    u(t, 0x1F2)
                };
                if s(t, 0x1D5) > 0 {
                    let f = if u(t, 0x17A) >= 0x28 {
                        u(t, 0x13A + me)
                    } else if slot >= 0x28 {
                        u(t, 0x112 + me)
                    } else {
                        0
                    };
                    if f == 1 {
                        m = (m + self.cdiv(s(t, 0x18B), 20) + self.cdiv(s(t, 0x192), 2)) as u8 as i32;
                    }
                }
                let tr = self.a_weapon(u(me, 0) as u8, 4) as i32;
                if m > tr {
                    c -= (m - tr) * 5;
                }
            }
        }
        // 9., 10.
        c = self.chance_cuts(me, c).1;
        // 11.
        let range = self.gun_range(me);
        if d > range * 15 {
            c = self.cdiv(c, 2);
        }
        // Mod more_guns (Insert #16297): the aim bonus of the gun.
        c += self.hand_gun(me).map_or(0, |g| g.aim);
        // Mod merc_perks (Insert #14316 slice 6): Biff's Pacifist aims better (+ 10; Insert #14891: + 15 / + 20 at
        // Rank II / III).
        if crate::perks::pacifist(me, self.rd8_of(me, 0x179)) {
            c += crate::perks::by_rank(&crate::perks::PACIFIST_HIT_RANK,
                                       crate::perks::rank_of(self.rd8_of(me, 0x179), self.rd8_of(me, 0x192)));
        }
        // Mod merc_perks (Insert #14316 slice 7): Tex's first pistol shot of a draw (+ 15; Insert #14891: + 20 / + 25
        // at Rank II / III).
        if crate::perks::quick_draw(me, self.rd8_of(me, 0x179), crate::guns::shown(self.rd8_of(me, 0), self.rd8_of(me, 8)), g(0xD0), tile) {
            c += crate::perks::draw_hit(crate::perks::rank_of(self.rd8_of(me, 0x179), self.rd8_of(me, 0x192)));
        }
        // Mod merc_perks (#76 Insert #14891): Turtle's Dug In shot gets + 10 at Rank II and III.
        if self.dug_in_shot() {
            c += crate::perks::by_rank(&crate::perks::DUG_HIT_RANK,
                                       crate::perks::rank_of(self.rd8_of(me, 0x179), self.rd8_of(me, 0x192)));
        }
        // Mod merc_perks (#76 Insert #17220): Speck's Steady Hands (Rank III), + 10 with every gun.
        if self.hands_shot() {
            c += crate::perks::HANDS_HIT;
        }
        // Mod merc_perks (Insert #15515 part 6): Jimmy's In and Out buff after a picked lock (+ 10 at Rank II / III).
        if me < 8 {
            c += crate::perks::in_out_buff_hit(self.rd8_of(me, 0x179), self.rd8_of(me, 0x192));
        }
        // Mod merc_perks (Insert #15515 part 9): Bud's Inside Track, + 3 (+ 5 at Rank III) per other Informer in the
        // sector (alive, personality 1), up to + 12 (+ 20).
        if me < 8 && crate::perks::merc_perks_on() && self.rd8_of(me, 0x179) == crate::perks::BUD {
            let n = (0..8).filter(|&j| j != me && self.rd8_of(j, 0x182) != 0 && self.rd8_of(j, 0x183) != 0
                                     && self.rd8_of(j, 0x19C) == crate::perks::INFORMER).count() as i32;
            c += crate::perks::inside_track(self.rd8_of(me, 0x179), self.rd8_of(me, 0x192), n);
        }
        // Mod merc_perks (Insert #15515 part 10): Vicki's Competent, (rank + 1) x the average level of the team in the
        // sector (alive, Vicki included) - 1 per level 1 merc there, up to + 20; it can be below 0.
        if me < 8 && crate::perks::merc_perks_on() && self.rd8_of(me, 0x179) == crate::perks::VICKI {
            let levels: Vec<u8> = (0..8).filter(|&j| self.rd8_of(j, 0x182) != 0 && self.rd8_of(j, 0x183) != 0)
                .map(|j| self.rd8_of(j, 0x192)).collect();
            c += crate::perks::competent(self.rd8_of(me, 0x179), self.rd8_of(me, 0x192), &levels);
        }
        // Mod merc_perks (Insert #15515 part 8): Beth's Follow My Lead (+ 10, + 20 at Rank III) at a target that another
        // merc shot at since her last turn.
        if me < 8 {
            let o = self.a_occupant(tile);
            if o < NO_SLOT {
                c += crate::perks::follow_hit(self.rd8_of(me, 0x179), self.rd8_of(me, 0x192), o as usize);
            }
        }
        // Mod merc_perks (#76 Insert #14891): a relentless merc at Rank II / III gets + 5 / + 10 at his locked
        // target (the lock holds and the shot goes to its tile, as the Relentless shot AP cut). Rank I: no lock test.
        if crate::perks::merc_perks_on() && me < 8 && self.rd8_of(me, 0x19C) == 3 {
            let h = crate::perks::by_rank(&crate::perks::RELENTLESS_HIT_RANK,
                                          crate::perks::rank_of(self.rd8_of(me, 0x179), self.rd8_of(me, 0x192)));
            if h > 0 && self.relentless_locked()
                && crate::ai::perk_target(me).map(|o| s16(self.rd16_of(o, 0x114) as i32)) == Some(tile) {
                c += h;
            }
        }
        // Mod merc_perks (#76 Insert #14826): Wolf's and Lynx's Lone Wolf (+ 10 alone, - 5 crowded).
        c += self.lone_hit(me);
        // Mod merc_perks (Insert #15515 part 1): Needle's Lazarus Rank III (+ 15) and his joke trait Evil Eye (- 15
        // for an enemy who aims at him).
        let o = self.a_occupant(tile);
        c += crate::perks::needle_hit(me, self.rd8_of(me, 0x179), self.rd8_of(me, 0x192),
                                      (o < NO_SLOT).then(|| (o as usize, self.rd8_of(o as usize, 0x179))));
        // Mod merc_perks (Insert #17197): Sibling Rivalry (+ 5 to + 15) and Roach Motel (+ 10), at most + 20.
        c += self.kid_hit(me);
        // 12.
        let c = c.clamp(1, 99);
        // Mod merc_perks (the maintainer 12-04): Biff's Pacifist chance falls with the target's health, to 0 at the health his
        // hit stops at, so he tags fresh enemies and cannot finish one.
        if o < NO_SLOT && crate::perks::pacifist(me, self.rd8_of(me, 0x179)) {
            let t = o as usize;
            return crate::perks::pacifist_aim(c, self.rd8_of(t, 0x183) as i8 as i32, self.rd8_of(t, 0x184) as i8 as i32,
                                              crate::perks::pacifist_floor(t));
        }
        c
    }

    /// Chance to hit step 1 for record me: marksmanship, or its mean with the weapon condition +2 when that is lower.
    fn chance_base(&self, me: usize) -> i32 {
        let mk = self.rd8_of(me, 0x191) as i8 as i32;
        let cond = self.rd8_of(me, 2) as i32;
        if cond >= mk {
            mk
        } else {
            self.cdiv(mk + cond, 2)
        }
    }

    /// Chance to hit steps 9 (wounds) and 10 (energy) on chance c of record me: (c after step 9, c after step 10).
    fn chance_cuts(&self, me: usize, c: i32) -> (i32, i32) {
        let u = |o: usize| self.rd8_of(me, o) as i32;
        let s = |o: usize| self.rd8_of(me, o) as i8 as i32;
        let mut c = c;
        // Insert #15349: Reuban's joke top (level 20, stats 127) would turn both cut terms negative.
        let (lvl, dex) = crate::perks::murder_cut_terms(self.rd8_of(me, 0x179), s(0x192), s(0x18C));
        // 9.
        let (hp, mh) = (s(0x183), s(0x184));
        if hp < mh {
            let half = ((u(0x184) - u(0x183) - u(0x185)) as u8 as i32) / 2;
            // Fan fix F06 (#70 row 88, switch HEALTHY; 1.15m 0x5698F -> 0x3BFCF): bandages lower the loss.
            let lost = if crate::fanfix::f06() { (mh - hp) - half } else { half + (mh - hp) };
            let part = self.cdiv(c * 2 * lost, mh * 3) as u8 as i32;
            c -= self.cdiv(part * (100 - (lvl - 1) * 10), 100);
        }
        let c9 = c;
        // 10.
        let e = s(0x18A);
        if e < 100 {
            let part = self.cdiv((100 - e) * c, 200) as u8 as i32;
            c -= self.cdiv((100 - (dex - 10)) * part, 100);
        }
        (c9, c)
    }

    // ---- Hit test (op 48) ----
    /// Returns (result, out skip, out chance); out_skip and chance are the out record's starting values.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn hit_test(
        &self,
        h: i32,
        x: i32,
        y: i32,
        flown: i32,
        dir: u8,
        skip: u8,
        cap: i32,
        target: i32,
        roll: i32,
        out_skip: u8,
        chance: i32,
    ) -> (i32, u8, i32) {
        let target = s16(target);
        // 1.
        if h < 1 {
            return (1, out_skip, chance);
        }
        // 2.
        let t = vt(x, y);
        let b = self.tb(t, 1);
        let k = self.a_t1_class(b);
        let mut ob = match k {
            6 => 9000,
            7 | 8 => 10000,
            9 => {
                if matches!(b, 0xE2 | 0xE3) {
                    7000
                } else {
                    3000
                }
            }
            _ => 0,
        };
        // 3.
        if cap > 9000
            && get8(unsafe { (*self.w).t0_class }, CLASS_LEN, self.tb(t, 0) as i64) == 3
            && self.tb(t, 3) >= 0x52
        {
            ob = 10001;
        }
        // 4.
        let o = self.a_occupant(t);
        if o < NO_SLOT {
            let r = o as usize;
            let ttile = self.rd16_of(r, 0x114);
            let a = self.a_anim_of(r);
            // a.
            if target as u16 != ttile && flown < 0x4B {
                // SPEC GAP: an animation word of 256 and up reads posture 0.
                if self.random(30) != 0 || (get8(unsafe { (*self.w).posture }, POSTURE_LEN, a as i64) as i8) < 6 {
                    return (0, out_skip, chance);
                }
            }
            // b.
            ob += if a < 4 || a > 0x37 { 1000 } else { 6000 };
            // c.
            let dx = (x - (self.a_s16_of(r, 0x116) + 2)).abs();
            let dy = (y - (self.a_s16_of(r, 0x118) + 4)).abs();
            if ob >= h && dx.max(dy) <= 1 {
                return (1, out_skip, chance);
            }
            // d.
            let skip = if target as u16 == ttile { 0 } else { out_skip };
            return (0, skip, chance);
        }
        // Insert #16204: the arm of a closed checkpoint gate (gates.rs) has a height test of its own.
        if let Some(stop) = super::gates::stops(self.w, t, x, y, h, flown) {
            return (stop as i32, out_skip, chance);
        }
        // Insert #16389: a red drum (barrels.rs). A thrown item in flight keeps the test of the brown drum (a line of fire
        // enters with chance 100).
        if chance != 0 || self.rd8(0x1C9) == 0 {
            if let Some(stop) = super::barrels::stops(self.w, t, x, y, h) {
                return (stop as i32, out_skip, chance);
            }
        }
        // 5.
        if ob < h {
            return (0, out_skip, chance);
        }
        // 6.
        if ob == 9000 {
            if flown >= 30 || t == target {
                let n = (25 - self.cdiv(flown, 15)).max(1);
                if self.random(s16(n)) == 0 && chance == 0 {
                    return (1, out_skip, chance);
                }
                return (0, out_skip, 100 - self.cdiv(100, n));
            } else if roll != 0 {
                return (0, out_skip, 100);
            } else if self.random(100) == 0 && chance == 0 {
                return (1, out_skip, chance);
            }
            return (0, out_skip, 99);
        }
        // 7.
        if ob < 10000 {
            let r = if (x - px(t)).abs().max((y - py(t)).abs()) <= 2 { 1 } else { 0 };
            return (r, out_skip, chance);
        }
        // 8.
        if skip != 0 {
            return (0, out_skip, chance);
        }
        // 9.
        // SPEC GAP: an index 8 × object + direction past the 2056-byte table reads 0.
        let wi = 8 * b as i64 + dir as i64;
        let wn = crate::fanfix::window_byte(wi, get8(unsafe { (*self.w).window }, WINDOW_LEN, wi)) as i8 as i32;
        if wn >= 0x62 && h < 9000 {
            let p = 100 - self.cdiv(flown - 15, 5);
            // (0x57AB7..0x57AC0: only a call that enters with chance 0 can stop here. Line of fire enters with 100.)
            if self.random(100) >= p && chance == 0 {
                return (1, out_skip, chance);
            }
            return (0, out_skip, p);
        }
        // 10.
        if wn < 4 && cap <= 9000 {
            return (0, out_skip, chance);
        }
        // 11.
        if cap <= 9000 || ob <= 10000 {
            (1, out_skip, chance)
        } else {
            (-1, out_skip, chance)
        }
    }

    /// Hit test with the host-op argument list (height, x, y, flown, byte direction, byte skip, cap, target, roll);
    /// the out record (+0 skip, +4 chance i32) gives the starting values and receives the new ones.
    pub(super) fn hit_test_op(&self, args: &[i32], out: &mut [u8]) -> i32 {
        let g = |k: usize| args.get(k).copied().unwrap_or(0);
        let skip0 = out.first().copied().unwrap_or(0);
        let ch0 = if out.len() >= 8 { i32::from_le_bytes([out[4], out[5], out[6], out[7]]) } else { 0 };
        let (r, skip, ch) = self.hit_test(g(0), g(1), g(2), g(3), g(4) as u8, g(5) as u8, g(6), g(7), g(8), skip0, ch0);
        if !out.is_empty() {
            out[0] = skip;
        }
        if out.len() >= 8 {
            out[4..8].copy_from_slice(&ch.to_le_bytes());
        }
        r
    }
}

// ================= Melee hit (shooting.md batch 6, op 77 as a library op) =================
impl Ai {
    fn m_story(&self, i: usize) -> u8 {
        let p = unsafe { (*self.w).story };
        if p.is_null() { 0 } else { unsafe { p.add(i).read() } }
    }

    pub(super) fn melee_hit(&self) {
        let slot = self.slot();
        // 1.
        unsafe {
            (*self.w).active_slot = slot as u8;
            (*self.w).anim_signal = -2;
        }
        let t = s16(self.rd16(0xDC) as i32);
        // #70 F59 (row 49): 1.15m 0x3523F refuses a target tile >= 0xC40 (signed) and goes straight to step 6;
        // 1.13b reads the occupant past the tile map, which can hit a wrong soldier.
        let off_map = crate::fanfix::on(59) && t >= 0xC40;
        let occ = if off_map { NO_SLOT } else { self.a_occupant(t) };
        // The fight log's records of this blow (Insert #17185 part 5): reads only, no op call, no random draw.
        let id = crate::trace::attack::blow();
        let log = |to: u8, chance: i32, roll: i32| {
            crate::trace::roll(crate::trace::Roll::Blow { by: slot as u8, to, tile: t, chance, roll, ap: self.s8(0x1A5), id })
        };
        if occ >= NO_SLOT {
            log(0xFF, 0, 0);
            // 2.
            if !off_map
                && unsafe { (*self.w).cur_sector } as i8 as i32 == self.m_story(0x17) as i8 as i32
                && self.m_story(0x15) == 0
                && self.m_story(0x16) == 0
                && self.tb(t, 1) == 0xAE
            {
                self.call(op::STORY_HIT, &[]);
            }
        } else {
            // 3.
            let o = match Ai::new(self.w, self.h, occ as i32) {
                Some(o) => o,
                None => return,
            };
            o.wr8(0x1C4, 1);
            if slot < 8 {
                self.call(op::STAT_PRACTICE, &[slot, 3, 1, 0]);
            }
            let mut sure = false;
            if occ < 0x28 && slot >= 0x28 {
                sure = o.s8(0x112 + slot as usize) != 1;
            } else if occ >= 0x28 && slot < 0x28 {
                sure = o.s8(0x13A + slot as usize) != 1;
            }
            if o.s8(0x183) < 15 {
                sure = true;
            }
            let (mut height, chance) = if sure {
                (0x1356, 99)
            } else {
                let c = self.melee_hit_chance(occ as usize, self.rd8(0x1FD)) & 0xFF;
                (s16(self.random(2500) + 2500), c)
            };
            // 4.
            let roll = self.random(100) & 0xFF;
            log(occ as u8, chance, roll);
            // Body Slam Part A (Insert #14664): It's empty hand = the Knife at condition 100, no wear roll, the slam.
            let fist = crate::perks::fist_hand(slot as usize, self.rd8(0x179), self.rd8(0), false);
            // Insert #15906 part 3: from Rank II It's fist hits the head (a sure blow keeps no hit_location).
            if fist && !sure {
                height = crate::perks::slam_height(crate::perks::rank_of(self.rd8(0x179), self.rd8(0x192)), height);
            }
            if roll < chance {
                let it = if fist { crate::perks::FIST_AS } else { self.rd8(0) };
                let mut d = s16(self.a_weapon(it, 5) as i32 + self.random(31) - 15);
                d = s16(d + (self.s8(0x192) - 1) * 2);
                let lost = (self.rd8(0x184) as i32 - self.rd8(0x183) as i32 - self.rd8(0x185) as i32) & 0xFF;
                d = s16(d + self.cdiv(lost / 2 + self.s8(0x183) - 50, 5));
                d = s16(d + self.cdiv(chance - roll, 5));
                d = s16(self.cdiv(if fist { 100 } else { self.s8(2) } * d, 100));
                if d < 1 {
                    d = 1;
                }
                // Insert #15906 part 3: It's fist hits harder the less breath the target has left.
                if fist {
                    d = s16(crate::perks::slam_wind(d, o.s8(0x18A)));
                }
                // Mod merc_perks (Insert #15906 part 2 rule 1): Raffi's knife with a kit in the other hand hits x 5 / 4.
                if !fist && crate::perks::knife_med(slot as usize, self.rd8(0x179), it, self.rd8(0x0C)) {
                    d = crate::perks::knife_med_damage(d);
                }
                // The slam reads the posture before TakeDamage starts the hit picture.
                let stood = o.standing();
                let run = crate::trace::attack::run(id);
                self.call(op::TAKE_DAMAGE, &[occ as i32, height, d, 1, slot, NONE as i32]);
                drop(run);
                if slot < 8 {
                    self.call(op::STAT_PRACTICE, &[slot, 3, 1, 0]);
                }
                if fist {
                    crate::perks::fist_hand(slot as usize, self.rd8(0x179), 0, true);
                    o.body_slam(stood);
                }
                let c = if fist { 0 } else { self.s8(2) };
                if c > 10 {
                    let mut q = self.cdiv(d, 10) & 0xFF;
                    if it == 0x10 {
                        q >>= 1;
                    }
                    let cap = self.cdiv(c, 10);
                    if q > cap {
                        q = cap & 0xFF;
                    }
                    if q > 1 {
                        self.wr8(2, self.rd8(2).wrapping_sub(self.random(q) as u8));
                    }
                }
            } else {
                // 5.
                if sure && o.s8(0x183) >= 15 && o.s8(0xBA) != 2 {
                    o.hit_alert(slot as usize, 1);
                }
                // #70 F30 (row 20): 1.15m 0x35517 rolls the target's practice only when the attacker is an enemy
                // (slot >= 0x28), so a merc missed by his own side gets no roll.
                if occ < 8 && (slot >= 0x28 || !crate::fanfix::on(30)) {
                    self.call(op::STAT_PRACTICE, &[occ as i32, 2, 1, 0]);
                }
            }
        }
        // 6.
        let c = self.call(op::SHOT_AP, &[slot, t]) as u8 as i32;
        let class = self.a_weapon(self.hand_item(), 0);
        let snd = get16(unsafe { (*self.w).attack_sound }, ATTACK_SOUND_LEN, 2 * class as i64) as i16 as i32;
        self.call(op::SPEND_AP, &[slot, (c + self.s8(0x1FD)) as i8 as i32, snd]);
        crate::trace::roll(crate::trace::Roll::BlowEnd { id, ap: self.s8(0x1A5) });
        self.wr8(0x1BE, 0);
        // #70 F33 (row 25): 1.15m 0x355C2 also clears the queued action +0x1A6 (the knife of a walk-to-stab), so
        // the next click with no one on the tile does not say "No one there".
        if crate::fanfix::on(33) {
            self.wr8(0x1A6, 0);
        }
    }
}

impl Ai {
    /// Body Slam Part A (Insert #14664) on the target of a fist hit: a standing target with hp 15+ falls (host op 181
    /// knockdown_anim (slot, 0x28, 0x2B, 4), as a leg hit's knock-down; standing before the hit = the leg rule's anims 4..0x28
    /// except 0x0D), then Rest(-stun, 1) with stun Random(SLAM_STUN.0) + SLAM_STUN.1 takes its breath.
    fn standing(&self) -> bool {
        let a = self.cur_anim() as i16 as i32;
        (4..0x29).contains(&a) && a != 0x0D
    }

    fn body_slam(&self, stood: bool) {
        if stood && self.s8(0x183) >= 15 {
            self.call(op::KNOCKDOWN_ANIM, &[self.slot(), 0x28, 0x2B, 4]);
        }
        let stun = self.random(crate::perks::SLAM_STUN.0) + crate::perks::SLAM_STUN.1;
        self.rest(-stun, 1);
    }
}

// ---- #74 mod (aim_chance setting): hit chance preview in the combat aim step ----
impl Ai {
    /// The fatigue that the shot costs before its roll (issue #74 "Energy fix"): the Aim posture turn (step 5: 1 AP,
    /// tire 0xA when the soldier turns while already in an aim posture) and Fire gun step 3 (tire = the attack
    /// table word of the weapon class), on this record.
    pub(super) fn preview_shot_tire(&self, tile: i32) {
        let a = self.a_anim_of(self.s) as i16 as i32;
        let posture_ok =
            self.anim_col(a as u16, 1) != 0 && (0..256).contains(&a) && !water_tile(self.rd8(0x1B2), self.rd8(0x1B4));
        if posture_ok {
            // (Body Slam Part A: It's fist = the Knife with count 1, as in Fire gun.)
            let (hand, count) = (self.hand_item(), self.hand_count());
            let it = if count != 0 { hand } else { 0 };
            let si = crate::guns::pose(it, self.rd8(8)) as i8 as i32;
            let code = if it != 0 && si <= 0x10 {
                if si >= 0xF {
                    !(0x22..=0x24).contains(&a)
                } else if si >= 8 {
                    !(0x1E..=0x20).contains(&a)
                } else {
                    !(0x1A..=0x1C).contains(&a)
                }
            } else {
                false
            };
            let (d, _) = self.aim_dir(tile);
            if d != self.rd8(0x1A2) && hand < 0xF && !code {
                self.preview_tire(0xA);
            }
        }
        let class = self.a_weapon(self.hand_item(), 0);
        let tire = get16(unsafe { (*self.w).attack_sound }, ATTACK_SOUND_LEN, 2 * class as i64) as i16 as i32;
        self.preview_tire(tire);
    }
}

/// #74: the chance of an aimed shot at `tile` with `aim` aim points, without a change to the game. Result: -1 = no
/// preview (no shooter, no gun or knife in hand; a knife with no seen soldier on `tile`: knife_preview), else (roll << 8) | path: roll = Chance
/// to hit (1..99) as Fire gun step 5 sees it after the shot's fatigue, 100 = a sure hit at the next tile, path = the chance that
/// the real bullet reaches the tile (fire.rs bullet_path, 0..100). Soldiers that the player does not see (byte +0x9C
/// <= 0) count as empty tiles, the target too. The world bytes that the preview changes (the shooter record, tile
/// byte 5 of hidden soldiers) are put back before the return, also after a panic.
#[no_mangle]
pub extern "C" fn ja1_aim_preview(w: *mut Ja1World, h: *const Ja1Host, slot: i32, tile: i32, aim: i32) -> i32 {
    if w.is_null() || h.is_null() || !(0..super::SLOTS as i32).contains(&slot) {
        return -1;
    }
    let (soldiers, tiles) = unsafe { ((*w).soldiers, (*w).tiles) };
    if soldiers.is_null() || tiles.is_null() {
        return -1;
    }
    let host = unsafe { Ja1Host { ctx: (*h).ctx, random: Some(super::fire::preview_random), call: (*h).call, host_ops: (*h).host_ops } };
    let Some(ai) = Ai::new(w, &host, slot) else { return -1 };
    let it = ai.hand_item(); // Body Slam Part A: It's fist previews as the Knife
    // #78 slice 1 (Insert #14312 todo 1): knives 0x0F / 0x10 = the chance of the blow as MeleeHit? 0x3521C step 3
    // sees it now (no fatigue before the blow: Aim posture tires only items below 0xF, and FireGun does not run).
    if it == 0xF || it == 0x10 {
        return knife_preview(&ai, slot, tile, aim);
    }
    // #78 slice 3: thrown items (item kind 0x95, the ThrowAim 0x59364 test).
    if it != 0 && ai.item_kind(it) == 0x95 {
        return throw_preview(&ai, soldiers, slot, tile, aim);
    }
    // Guns (items 1..14); items above 0x10 have no weapon table entry (FireGun would read its fatigue word past
    // the 5-word attack table 0x92E66; issue #75).
    if it == 0 || it >= 0xF {
        return -1;
    }
    let rec = super::REC;
    let me = slot as usize * rec;
    let saved: Vec<u8> = unsafe { std::slice::from_raw_parts(soldiers.add(me), rec).to_vec() };
    let mut hidden: Vec<(usize, u8)> = Vec::new();
    for t in 0..super::TILES {
        let b = unsafe { *tiles.add(8 * t + 5) };
        let o = (b & 0x7F) as usize;
        if o < super::SLOTS && o != slot as usize && (ai.rd8_of(o, 0x9C) as i8) <= 0 {
            hidden.push((t, b));
            unsafe { *tiles.add(8 * t + 5) = (b & 0x80) | 0x40 };
        }
    }
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        ai.preview_shot_tire(tile);
        let roll = ai.chance_to_hit(tile, aim.clamp(0, 255) as u8);
        if ai.sure_shot(tile) {
            return 100 << 8 | 100;
        }
        let path = ai.bullet_path(tile);
        (roll.clamp(0, 99) << 8) | path
    }))
    .unwrap_or(-1);
    unsafe {
        std::ptr::copy_nonoverlapping(saved.as_ptr(), soldiers.add(me), rec);
        for (t, b) in hidden {
            *tiles.add(8 * t + 5) = b;
        }
    }
    r
}

/// #78 knife preview: the soldier on `tile` (a soldier the player does not see, an empty tile or the knife holder's
/// own tile = -1, no label). The blow cannot miss (99) when the target is a merc or guard (slot < 0x28) and the
/// attacker an enemy that it does not see (+0x112 + slot != 1), or the reverse (+0x13A + slot != 1), or when the
/// target has less than 15 hp; else MeleeChance 0x56A78 with `aim` aim points. Path = 100 (a blow has no line of
/// fire). Reads only: no world byte changes.
fn knife_preview(ai: &Ai, slot: i32, tile: i32, aim: i32) -> i32 {
    if !(0..super::TILES as i32).contains(&tile) {
        return -1;
    }
    let occ = ai.a_occupant(tile);
    if occ >= NO_SLOT || occ as i32 == slot || (ai.rd8_of(occ as usize, 0x9C) as i8) <= 0 {
        return -1;
    }
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let Some(o) = Ai::new(ai.w, ai.h, occ as i32) else { return -1 };
        let mut sure = false;
        if occ < 0x28 && slot >= 0x28 {
            sure = o.s8(0x112 + slot as usize) != 1;
        } else if occ >= 0x28 && slot < 0x28 {
            sure = o.s8(0x13A + slot as usize) != 1;
        }
        if o.s8(0x183) < 15 {
            sure = true;
        }
        let chance = if sure { 99 } else { ai.melee_hit_chance(occ as usize, aim.clamp(0, 255) as u8) & 0xFF };
        (chance << 8) | 100
    }))
    .unwrap_or(-1)
}

/// #78 throw preview: the chance as ThrowAim 0x59364 rolls it (Random(100) + 1 <= chance lands on the tile, else
/// ThrowScatter). ThrowAim first spends the AP of the throw with fatigue 0 (SpendAP? 0x329BC: energy +0x18A comes
/// again from fatigue +0x10C), then ThrowChance 0x58BB0 with the aim points +0x1FD. A throw has no line of fire
/// (path 100); with fan fix F58 on, a tile more than reach + 16 away shows `--` (path 0). The thrower record is put
/// back.
fn throw_preview(ai: &Ai, soldiers: *mut u8, slot: i32, tile: i32, aim: i32) -> i32 {
    if !(0..super::TILES as i32).contains(&tile) {
        return -1;
    }
    let (rec, me) = (super::REC, slot as usize * super::REC);
    let saved: Vec<u8> = unsafe { std::slice::from_raw_parts(soldiers.add(me), rec).to_vec() };
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        ai.preview_tire(0);
        let (c, far) = ai.throw_chance_far(tile, aim.clamp(0, 255) as u8);
        (c.clamp(0, 99) << 8) | if far && crate::fanfix::on(58) { 0 } else { 100 }
    }))
    .unwrap_or(-1);
    unsafe { std::ptr::copy_nonoverlapping(saved.as_ptr(), soldiers.add(me), rec) };
    r
}

// ---- #73 mod (stat_tips setting): the penalty rows of the quick card and the inventory stat box ----
/// The AP and aim cuts of soldier `slot` that wounds and low energy make, from the game's own rules (no change to
/// the world). out[0..6] = AP per turn (Max AP), Max AP step 2 (before the cuts), the step 3 wound cut, the step 4
/// energy cut (the three AP parts with the step 5 floor of 8 applied to each step: out[2] + out[3] = out[1] - out[0]), the Chance to hit step 9 wound cut and the step 10 energy cut; out[6] = the step 1 base itself (Insert #13903: the
/// card shows each cut as a share of the chance before it, c1 for the wound cut, c1 - out[4] for the energy cut). The aim cuts apply to the step 1 base
/// (marksmanship against weapon condition), as the target terms of steps 2..8 differ per shot: the #73 mock (Grunty,
/// 46 of 82 health, energy 70) shows AP 12 of 16, AP-2 and AP-2. Result 0; -1 = no soldier (all 0). `out` holds 7 i32.
#[no_mangle]
pub extern "C" fn ja1_stat_penalty(w: *mut Ja1World, h: *const Ja1Host, slot: i32, out: *mut i32) -> i32 {
    if out.is_null() {
        return -1;
    }
    let out = unsafe { std::slice::from_raw_parts_mut(out, 7) };
    out.fill(0);
    if w.is_null() || h.is_null() || !(0..super::SLOTS as i32).contains(&slot) || unsafe { (*w).soldiers }.is_null() {
        return -1;
    }
    let Some(ai) = Ai::new(w, h, slot) else { return -1 };
    let r = slot as usize;
    if ai.rd8_of(r, 0x183) == 0 {
        return -1;
    }
    let (ap2, ap3, ap4) = ai.max_ap_parts(r);
    let c1 = ai.chance_base(r);
    let (c9, c10) = ai.chance_cuts(r, c1);
    // Insert #13906: the AP parts take the Max AP step 5 floor (8), so the two cuts add up to the gap between Max AP
    // before the cuts and AP per turn, and show only AP the merc really loses.
    let f = |x: i32| x.max(8);
    out.copy_from_slice(&[ai.max_ap(r), f(ap2), f(ap2) - f(ap3), f(ap3) - f(ap4), c1 - c9, c9 - c10, c1]);
    0
}

// ---- entry points (shooting.md batch 5) ----
// SPEC GAP: a slot outside 0..47 (or a null world / host / soldier buffer) does nothing.
#[no_mangle]
pub extern "C" fn ja1_start_attack(w: *mut Ja1World, h: *const Ja1Host, slot: i32, tile: i32) {
    run(w, h, slot, (), |a| a.start_attack(tile))
}
#[no_mangle]
pub extern "C" fn ja1_attack_go(w: *mut Ja1World, h: *const Ja1Host, slot: i32) {
    run(w, h, slot, (), |a| a.attack_go())
}
#[no_mangle]
pub extern "C" fn ja1_fire_gun(w: *mut Ja1World, h: *const Ja1Host, slot: i32, tile: i32) {
    run(w, h, slot, (), |a| a.fire_gun(tile))
}
#[no_mangle]
pub extern "C" fn ja1_chance_to_hit(w: *mut Ja1World, h: *const Ja1Host, slot: i32, tile: i32, aim: i32) -> i32 {
    run(w, h, slot, 0, |a| a.chance_to_hit(tile, aim as u8))
}
/// The out record (8 bytes) is written as host op 48's: +0 the new skip byte, +4 the chance (i32); its old
/// contents are the starting values ("unchanged unless written").
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn ja1_hit_test(
    w: *mut Ja1World,
    h: *const Ja1Host,
    height: i32,
    x: i32,
    y: i32,
    flown: i32,
    direction: i32,
    skip: i32,
    cap: i32,
    target: i32,
    roll: i32,
    out: *mut u8,
) -> i32 {
    run(w, h, 0, 0, |a| {
        let mut rec = [0u8; 8];
        if !out.is_null() {
            unsafe { std::ptr::copy_nonoverlapping(out, rec.as_mut_ptr(), 8) };
        }
        let r = a.hit_test_op(&[height, x, y, flown, direction, skip, cap, target, roll], &mut rec);
        if !out.is_null() {
            unsafe { std::ptr::copy_nonoverlapping(rec.as_ptr(), out, 8) };
        }
        r
    })
}
#[no_mangle]
pub extern "C" fn ja1_melee_hit(w: *mut Ja1World, h: *const Ja1Host, slot: i32) {
    run(w, h, slot, (), |a| a.melee_hit())
}

impl Ai {
    /// ReviveRoll? 0x401B4 (animation word 0x1EA; combat.md "Getting up after a collapse"): a collapsed soldier rolls
    /// to get up. In game terms (strategy guide docs/guide/md/s013.md RK / KS): a water snake attacked it in deep water,
    /// and a knife (0x0F knife, 0x10 combat knife) in hand helps it win; a loss kills it.
    /// Every path that passes the first test sets a new animation or kills the soldier, so the script
    /// never steps past word 0x1EA (script 0x3E, the only script with it, ends with word 999 = SET_ANIM 499).
    pub(super) fn revive_roll(&self) {
        let slot = self.slot();
        // 1.
        if self.s8(0x183) <= 0 || self.rd8(0x182) == 0 || self.rd8(0x138) == 0 || self.rd8(0x188) != 0 {
            return;
        }
        // 2.
        self.call(op::MAKE_NOISE, &[self.rd8(0x17A) as i32, s16(self.rd16(0x114) as i32), self.rd8(0x1B3) as i32, 7, 3]);
        // 3.
        let mut knife = false;
        if (0xF..=0x10).contains(&self.rd8(0)) {
            knife = true;
        } else {
            for i in 1..7 {
                if (0xF..=0x10).contains(&self.rd8(12 * POCKETS[i])) {
                    let dex = self.s8(0x18C);
                    if (self.random(100) < dex && self.random(100) < dex)
                        || !crate::is_aim_merc(self.rd8(0x179) as i32)
                        || self.s8(0xBA) == 1
                    {
                        knife = true;
                        self.call(op::SWAP_HAND, &[slot, 0, i as i32]);
                    }
                }
            }
        }
        // 4.
        if self.random(5) == 0 {
            self.call(op::SET_ANIM, &[slot, 0x3D, 1, 1]);
            return;
        }
        // 5.
        let lost = (self.rd8(0x184) as i32 - self.rd8(0x183) as i32 - self.rd8(0x185) as i32) & 0xFF;
        let mut c = (lost / 2 + self.s8(0x183)) * self.s8(0x18A);
        c = self.cdiv(c, 100) - self.cdiv(100 - self.s8(0x18C), 4);
        if knife {
            c += self.cdiv(c * 80, 100);
        }
        if !crate::is_aim_merc(self.rd8(0x179) as i32) || self.s8(0xBA) == 1 {
            c += self.cdiv(c * 40, 100);
        }
        if c > 0x5F {
            c = 0x5F;
        }
        // 6.
        if self.random(100) >= c {
            self.call(op::KILL, &[slot, 0]);
            return;
        }
        // 7.
        self.call(op::SET_ANIM, &[slot, 0x3F, 0, 1]);
        for stat in [4, 3, 2] {
            self.call(op::STAT_PRACTICE, &[slot, stat, if knife { 0x19 } else { 0xA }, 0]);
        }
        if knife {
            self.call(op::SET_ANIM, &[slot, 0x3F, 0, 1]);
            return;
        }
        self.call(op::TAKE_DAMAGE, &[slot, 0x1356, self.random(30), 2, 0x40, NONE as i32]);
        self.call(op::ANIM_STEP, &[slot]);
        self.call(op::STOP_WALK, &[slot, 0]);
    }
}

/// ReviveRoll? 0x401B4 (library op 76 revive_roll; the byte argument is not used).
#[no_mangle]
pub extern "C" fn ja1_revive_roll(w: *mut Ja1World, h: *const Ja1Host, slot: i32) {
    run(w, h, slot, (), |a| a.revive_roll())
}

#[cfg(test)]
mod fist_tests {
    use super::*;
    use std::os::raw::c_void;

    unsafe extern "C" fn ops(ctx: *mut c_void, op: i32, a: *const i32, n: i32, _o: *mut u8, _os: i32) -> u32 {
        let args = std::slice::from_raw_parts(a, n.max(0) as usize).to_vec();
        (*(ctx as *mut Vec<(i32, Vec<i32>)>)).push((op, args));
        0
    }
    unsafe extern "C" fn r0(_ctx: *mut c_void, _n: i32) -> i32 {
        0
    }
    /// 0 for the rolls (hit, damage, height, stun); n - 1 for the small wear roll (n <= 10).
    unsafe extern "C" fn r_wear(_ctx: *mut c_void, n: i32) -> i32 {
        if n <= 10 { n - 1 } else { 0 }
    }

    /// Melee hit of slot 0 (profile `p`, hand type `hand` at condition `cond`) on slot 1 (hp 60, standing anim 4) next
    /// to him: the op log, slot 0's hand bytes (+0x00, +0x02) and slot 1's fatigue +0x10C.
    fn blow(p: u8, hand: u8, cond: u8) -> (Vec<(i32, Vec<i32>)>, (u8, u8), u16) {
        blow_at(p, hand, cond, 4, 60)
    }

    /// `blow` with slot 1 at anim `anim` and hp `hp`.
    fn blow_at(p: u8, hand: u8, cond: u8, anim: u8, hp: u8) -> (Vec<(i32, Vec<i32>)>, (u8, u8), u16) {
        blow_full(p, hand, cond, anim, hp, 0)
    }

    /// `blow_at` with item `other` in slot 0's other hand (entry 1, +0x0C).
    fn blow_full(p: u8, hand: u8, cond: u8, anim: u8, hp: u8, other: u8) -> (Vec<(i32, Vec<i32>)>, (u8, u8), u16) {
        blow_tile(p, hand, cond, anim, hp, other, 100)
    }

    /// `blow_full` at tile `tile` (slot 1 stands on 100).
    fn blow_tile(p: u8, hand: u8, cond: u8, anim: u8, hp: u8, other: u8, tile: u8) -> (Vec<(i32, Vec<i32>)>, (u8, u8), u16) {
        let mut sol = vec![0u8; 48 * 0x200];
        sol[0x179] = p;
        sol[0] = hand;
        sol[0x0C] = other;
        sol[2] = cond;
        sol[0xDC] = tile; // target tile
        sol[0x183] = 60;
        sol[0x184] = 60;
        let t = 0x200;
        sol[t + 0x183] = hp;
        sol[t + 0x184] = 60;
        sol[t + 0x1E8] = anim; // anim 4 = standing (index 0)
        let mut tiles = vec![0u8; 3136 * 8];
        tiles[100 * 8 + 5] = 1;
        tiles[200 * 8 + 5] = 0x7F; // nobody
        let mut weapons = vec![0u8; WEAPONS_LEN];
        weapons[6 * 0x0F + 5] = 60; // Knife damage (60: a blow of 58, so the wear roll comes)
        let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
        w.soldiers = sol.as_mut_ptr();
        w.tiles = tiles.as_mut_ptr();
        w.weapons = weapons.as_mut_ptr();
        let mut log: Vec<(i32, Vec<i32>)> = vec![];
        let h = Ja1Host { ctx: &mut log as *mut _ as *mut c_void, random: Some(r_wear), call: Some(ops), host_ops: !0 };
        ja1_melee_hit(&mut *w, &h, 0);
        let fat = u16::from_le_bytes([sol[t + 0x10C], sol[t + 0x10D]]);
        (log, (sol[0], sol[2]), fat)
    }

    fn dmg(log: &[(i32, Vec<i32>)]) -> Option<i32> {
        log.iter().find(|(x, _)| *x == op::TAKE_DAMAGE).map(|(_, a)| a[2])
    }

    /// Insert #17185 part 5 (#143): a blow gives one `Blow` record before its damage op and one `BlowEnd` after its AP op;
    /// each blow has a new ID. (Another test can record too: only the records of this ID and the next one count.)
    #[test]
    fn a_blow_is_recorded() {
        use crate::trace::Roll;
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::trace::set_rolls(true);
        let mut ids = vec![];
        for (tile, to) in [(100, 1), (200, 0xFF)] {
            crate::trace::take_rolls();
            let (ops, ..) = blow_tile(0, 0x0F, 100, 4, 60, 0, tile);
            assert_eq!(dmg(&ops).is_some(), to == 1);
            let r: Vec<Roll> = crate::trace::take_rolls().into_iter().filter(|r| matches!(r, Roll::Blow { .. } | Roll::BlowEnd { .. })).collect();
            let [Roll::Blow { by: 0, to: t, tile: at, chance, roll: 0, ap: 0, id }, Roll::BlowEnd { id: end, ap: 0 }] = r[..] else { panic!("{r:?}") };
            assert_eq!((t, at, id), (to, tile as i32, end));
            assert_eq!(chance > 0, to == 1);
            ids.push(id);
        }
        crate::trace::set_rolls(false);
        assert!(ids[0] != 0 && ids[1] > ids[0], "{ids:?}");
    }

    /// Mod merc_perks (Insert #15906 part 2 rule 1): Raffi's knife (blow 55 at condition 100) with a first aid kit
    /// 0x49 or a medical kit 0x4A in the other hand: 55 x 5 / 4 = 68. No kit, another item, another profile, the mod
    /// off: 55.
    #[test]
    fn knife_surgeon_kit_damage() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let d = |p: u8, other: u8| dmg(&blow_full(p, 0x0F, 100, 4, 60, other).0);
        let r = crate::perks::RAFFI;
        crate::perks::merc_perks_set(true);
        let on = (d(r, 0x49), d(r, 0x4A), d(r, 0), d(r, 0x48), d(r + 1, 0x4A));
        crate::perks::merc_perks_set(false);
        let off = d(r, 0x4A);
        assert_eq!(on, (Some(68), Some(68), Some(55), Some(55), Some(55)));
        assert_eq!(off, Some(55));
    }

    /// Start attack (op 79) of slot 0 (profile `p`, empty hand, +0x1BE = 1) at tile 100: slot 0's +0x1BE after it,
    /// and whether it asked for a reload (op RELOADED).
    fn start(p: u8) -> (u8, bool) {
        let mut sol = vec![0u8; 48 * 0x200];
        sol[0x179] = p;
        sol[0x1BE] = 1;
        let mut tiles = vec![0u8; 3136 * 8];
        tiles[100 * 8 + 5] = 1;
        let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
        w.soldiers = sol.as_mut_ptr();
        w.tiles = tiles.as_mut_ptr();
        let mut log: Vec<(i32, Vec<i32>)> = vec![];
        let h = Ja1Host { ctx: &mut log as *mut _ as *mut c_void, random: Some(r0), call: Some(ops), host_ops: !0 };
        ja1_start_attack(&mut *w, &h, 0, 100);
        (sol[0x1BE], log.iter().any(|(x, _)| *x == op::RELOADED))
    }

    /// Insert #14664 Part A in the window: Start attack takes It's fist as the Knife with count 1 (the attack goes to
    /// stage 2, no reload); another merc's empty hand and mod off = retail (stage 1 stays, reload asked).
    #[test]
    fn fist_starts_the_attack() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::perks::merc_perks_set(true);
        let (it, other) = (start(crate::perks::IT), start(50));
        crate::perks::merc_perks_set(false);
        let off = start(crate::perks::IT);
        assert_eq!(it, (2, false), "It's fist");
        assert_eq!(other, (1, true), "another merc's empty hand");
        assert_eq!(off, (1, true), "mod off");
    }

    /// Insert #14664 Part A: It's empty hand hits as the Knife at condition 100 (a real Knife at 100 + the SLAM_HIT share),
    /// knocks the standing target down and stuns it 2000 (Random 0); the hand stays empty, no wear. Another merc's
    /// empty hand and mod off = retail (no blow: chance 0). A real knife in It's hand = no slam.
    #[test]
    fn fist_counts_as_knife() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::perks::merc_perks_set(true);
        let (fist, hand, fat) = blow(crate::perks::IT, 0, 50);
        let (knife, khand, kfat) = blow(crate::perks::IT, 0x0F, 100);
        let other = blow(50, 0, 0);
        crate::perks::merc_perks_set(false);
        let off = blow(crate::perks::IT, 0, 0);
        assert_eq!(dmg(&fist), Some(87), "fist blow lands: 58, + 29 winded (the zeroed target has energy 0; Insert #15906 part 3)");
        // MeleeHit? step 4 adds (chance - roll) / 5: the fist's SLAM_HIT gives 15 / 5 = 3 more than the real Knife.
        assert_eq!(dmg(&knife), Some(55), "Knife at condition 100");
        assert!(fist.iter().any(|(x, a)| *x == op::KNOCKDOWN_ANIM && a[0] == 1), "slam knock-down");
        assert_eq!((hand, fat), ((0, 50), 2000), "empty hand kept (no wear), stun 2000");
        assert!(!knife.iter().any(|(x, _)| *x == op::KNOCKDOWN_ANIM), "a real knife: no slam");
        assert_eq!((khand, kfat), ((0x0F, 96), 0), "a real knife wears (58 / 10 = 5, roll 4)");
        assert!(dmg(&other.0).is_none() && dmg(&off.0).is_none(), "retail empty hand: no blow");
    }

    /// Body Slam knock-down rule: only a standing target (anims 4..0x28, not 0x0D) with hp 15+ falls; every fist
    /// blow still stuns 2000 (Random 0).
    #[test]
    fn slam_knockdown_needs_standing_and_hp() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::perks::merc_perks_set(true);
        let falls = |anim: u8, hp: u8| {
            let (log, _, fat) = blow_at(crate::perks::IT, 0, 50, anim, hp);
            assert!(dmg(&log).is_some(), "anim {anim:#x} hp {hp}: the blow lands");
            (log.iter().any(|(x, a)| *x == op::KNOCKDOWN_ANIM && a[0] == 1), fat)
        };
        let got: Vec<_> = [(4, 15), (0x28, 60), (0x0D, 60), (3, 60), (0x29, 60), (4, 14)].map(|(a, h)| falls(a, h)).into();
        crate::perks::merc_perks_set(false);
        assert_eq!(got, vec![(true, 2000), (true, 2000), (false, 2000), (false, 2000), (false, 2000), (false, 2000)]);
    }

    /// Melee hit chance with the fist = the Knife's chance + SLAM_HIT, capped at 99.
    #[test]
    fn fist_chance_plus_slam_hit() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut sol = vec![0u8; 48 * 0x200];
        sol[0x179] = crate::perks::IT;
        for r in [0usize, 0x200] {
            for b in 0x180..0x1A0 {
                sol[r + b] = if r == 0 { 1 } else { 30 };
            }
        }
        sol[0x192] = 3; // level 3 (the rank cases below)
        let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
        w.soldiers = sol.as_mut_ptr();
        let h = Ja1Host { ctx: std::ptr::null_mut(), random: Some(r0), call: None, host_ops: 0 };
        crate::perks::merc_perks_set(true);
        let fist = Ai { w: &mut *w, h: &h, s: 0 }.melee_hit_chance(1, 50);
        // Insert #14891: level 3 over start level 2 = Rank II, over 1 = Rank III (the same level: the same knife)
        let mut ranked = vec![];
        for start in [2u8, 1] {
            let mut edt = vec![0u8; 64 * 0x5A];
            edt[crate::perks::IT as usize * 0x5A + 0x44] = start;
            crate::perks::start_levels_set(&edt);
            ranked.push(Ai { w: &mut *w, h: &h, s: 0 }.melee_hit_chance(1, 50));
        }
        crate::perks::start_levels_set(&[]);
        sol[0] = 0x0F;
        let knife = Ai { w: &mut *w, h: &h, s: 0 }.melee_hit_chance(1, 50);
        crate::perks::merc_perks_set(false);
        sol[0] = 0;
        let off = Ai { w: &mut *w, h: &h, s: 0 }.melee_hit_chance(1, 50);
        assert!(knife > 1 && knife + crate::perks::SLAM_HIT_RANK[2] < 99, "knife chance {knife}");
        assert_eq!((fist, off), (knife + crate::perks::SLAM_HIT, 0));
        assert_eq!(ranked, [knife + crate::perks::SLAM_HIT_RANK[1], knife + crate::perks::SLAM_HIT_RANK[2]]);
    }

    /// #76 Insert #14826: Lone Wolf on a knife blow: Wolf alone = the retail chance + LONE_HIT, next to a merc that
    /// can act = - CROWD_HIT; another merc and the mod off = retail.
    #[test]
    fn lone_wolf_knife_chance() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut sol = vec![0u8; 48 * 0x200];
        sol[0] = 0x0F;
        for r in [0usize, 0x200, 40 * 0x200] {
            for b in 0x180..0x1A0 {
                sol[r + b] = 30;
            }
            sol[r + 0x138] = 1;
        }
        sol[0x200 + 0x17A] = 1;
        let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
        w.soldiers = sol.as_mut_ptr();
        let h = Ja1Host { ctx: std::ptr::null_mut(), random: Some(r0), call: None, host_ops: 0 };
        let mut got = vec![];
        for (on, p, hp1) in [(false, crate::perks::WOLF, 30u8), (true, 50, 30), (true, crate::perks::WOLF, 30),
                             (true, crate::perks::WOLF, 10), (true, crate::perks::LYNX, 10)] {
            crate::perks::merc_perks_set(on);
            sol[0x179] = p;
            sol[0x200 + 0x183] = hp1; // record 1 on the same tile: below 15 health it does not count
            got.push(Ai { w: &mut *w, h: &h, s: 0 }.melee_hit_chance(40, 50)); // the defender: enemy record 40
        }
        // Insert #14891: Wolf alone at level 30 over start 29 = Rank II (+ 15), over 1 = Rank III (+ 20, capped at 99); crowded
        // stays - CROWD_HIT at Rank III
        for (start, hp1) in [(29u8, 10u8), (1, 10), (1, 30)] {
            let mut edt = vec![0u8; 64 * 0x5A];
            edt[crate::perks::WOLF as usize * 0x5A + 0x44] = start;
            crate::perks::start_levels_set(&edt);
            sol[0x179] = crate::perks::WOLF;
            sol[0x200 + 0x183] = hp1;
            got.push(Ai { w: &mut *w, h: &h, s: 0 }.melee_hit_chance(40, 50));
        }
        crate::perks::start_levels_set(&[]);
        crate::perks::merc_perks_set(false);
        let base = got[0];
        assert!(base > 10 && base + crate::perks::LONE_HIT_RANK[1] < 99, "retail chance {base}");
        assert_eq!(got, vec![base, base, base - crate::perks::CROWD_HIT, base + crate::perks::LONE_HIT,
                             base + crate::perks::LONE_HIT, base + crate::perks::LONE_HIT_RANK[1],
                             (base + crate::perks::LONE_HIT_RANK[2]).min(99), base - crate::perks::CROWD_HIT]);
    }
}

#[cfg(test)]
mod murder_cut_tests {
    use super::*;
    use std::os::raw::c_void;

    unsafe extern "C" fn r0(_ctx: *mut c_void, _n: i32) -> i32 {
        0
    }
    unsafe extern "C" fn ops(_ctx: *mut c_void, _op: i32, _a: *const i32, _n: i32, _o: *mut u8, _os: i32) -> u32 {
        0
    }

    /// ja1_stat_penalty of slot 0 (profile `p`, marksmanship 120, hp 60 of 120, level `lvl`, dexterity `dex`,
    /// energy 50): (wound cut, tired cut) of the hit chance.
    fn cuts(p: u8, lvl: u8, dex: u8) -> (i32, i32) {
        let mut sol = vec![0u8; 48 * 0x200];
        sol[0x179] = p;
        sol[0x191] = 120;
        sol[2] = 120;
        sol[0x183] = 60;
        sol[0x184] = 120;
        sol[0x192] = lvl;
        sol[0x18C] = dex;
        sol[0x18A] = 50;
        let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
        w.soldiers = sol.as_mut_ptr();
        let h = Ja1Host { ctx: std::ptr::null_mut(), random: Some(r0), call: Some(ops), host_ops: !0 };
        let mut out = [0i32; 7];
        assert_eq!(ja1_stat_penalty(&mut *w, &h, 0, out.as_mut_ptr()), 0);
        (out[4], out[5])
    }

    /// Insert #15349 part 3 trap: at Reuban's joke top (level 20, dexterity 127) the retail terms turn negative, so a
    /// wound and low energy would RAISE his hit chance. Joke on: his terms count as level 10 / dexterity 100 (the cuts
    /// equal those of a level 10, dexterity 100 merc, never below 0). Joke off, or another merc: the retail formula.
    #[test]
    fn murder_joke_cuts_stay_cuts() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::perks::merc_perks_set(true);
        crate::perks::joke_traits_set(false);
        let raw = cuts(crate::perks::REUBAN, 20, 127);
        assert!(raw.0 < 0 && raw.1 < 0, "retail terms at level 20 / dexterity 127 raise the chance: {raw:?}");
        assert_eq!(cuts(50, 20, 127), raw, "another merc: retail");
        crate::perks::joke_traits_set(true);
        let joke = cuts(crate::perks::REUBAN, 20, 127);
        assert_eq!(joke, cuts(crate::perks::REUBAN, 10, 100), "joke: level 10, dexterity 100");
        assert!(joke.0 >= 0 && joke.1 >= 0, "joke: cuts stay cuts {joke:?}");
        assert_eq!(cuts(50, 20, 127), raw, "joke, another merc: retail");
        assert_eq!(cuts(crate::perks::REUBAN, 6, 80), {
            crate::perks::joke_traits_set(false);
            cuts(crate::perks::REUBAN, 6, 80)
        }, "inside the retail tops nothing changes");
        crate::perks::merc_perks_set(false);
        crate::perks::joke_traits_set(true);
        assert_eq!(cuts(crate::perks::REUBAN, 20, 127), raw, "New traits off: retail");
        crate::perks::joke_traits_set(false);
    }
}

#[cfg(test)]
mod triage_tests {
    use super::*;
    use std::os::raw::c_void;

    unsafe extern "C" fn r0(_ctx: *mut c_void, _n: i32) -> i32 {
        0
    }
    unsafe extern "C" fn ops(_ctx: *mut c_void, _op: i32, _a: *const i32, _n: i32, _o: *mut u8, _os: i32) -> u32 {
        0
    }

    /// Hit chance of enemy record 40 (tile 269, marksmanship 90) at tile `at`. Record 0 = Doc (profile `doc`, level
    /// `lvl`, item `hand`, task `task` on tile 101, animation `anim`) on tile 100; record 1 = his patient on tile 101
    /// (animation `panim`, hp 60).
    fn chance(doc: u8, lvl: u8, hand: u8, task: u8, anim: u8, panim: u8, at: i32) -> i32 {
        let mut sol = vec![0u8; 48 * 0x200];
        let (d, p, e) = (0usize, 0x200usize, 40 * 0x200usize);
        for (r, t, a) in [(d, 100u16, anim), (p, 101, panim), (e, 269, 4)] {
            sol[r + 0x114..r + 0x116].copy_from_slice(&t.to_le_bytes());
            sol[r + 0x116..r + 0x118].copy_from_slice(&(px(t as i32) as u16).to_le_bytes());
            sol[r + 0x118..r + 0x11A].copy_from_slice(&(py(t as i32) as u16).to_le_bytes());
            sol[r + 0x1E8] = a;
            sol[r + 0x182] = 1;
            sol[r + 0x183] = 60;
            sol[r + 0x184] = 60;
            sol[r + 0x191] = 90;
            sol[r + 0x18C] = 80;
            sol[r + 0x18A] = 100;
        }
        sol[d + 0x179] = doc;
        sol[d + 0x192] = lvl;
        sol[d] = hand;
        sol[d + 0x1B9] = task;
        sol[d + 0xD6..d + 0xD8].copy_from_slice(&101u16.to_le_bytes());
        sol[p + 0x179] = 20;
        sol[p + 0x1B9] = 4;
        sol[e + 0x179] = 0xFF;
        sol[e + 0x17A] = 40;
        sol[e] = 3;
        let mut tiles = vec![0u8; 3136 * 8];
        tiles[100 * 8 + 5] = 0x80;
        tiles[101 * 8 + 5] = 0x81;
        tiles[269 * 8 + 5] = 0x80 | 40;
        let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
        w.soldiers = sol.as_mut_ptr();
        w.tiles = tiles.as_mut_ptr();
        // item 3: range 20 (no halving at this distance)
        let mut types = vec![0u8; crate::perks::item_types_len()];
        types[12 * 3 + 11] = 20;
        w.item_types = types.as_mut_ptr();
        let h = Ja1Host { ctx: std::ptr::null_mut(), random: Some(r0), call: Some(ops), host_ops: !0 };
        ja1_chance_to_hit(&mut *w, &h, 40, at, 0)
    }

    /// Insert #15515 part 7 (Triage): Doc bandaging with a first aid kit or a medical kit (animation 14..16): his patient
    /// gets the same -20 as Doc (not on top of his own animation term); Rank III -10 more for both. No kit, another
    /// medic, another task, Doc not in a bandage animation or the mod off: the 1.13b chance.
    #[test]
    fn triage_cover_in_hit_chance() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut edt = vec![0u8; 64 * 0x5A];
        edt[crate::perks::DOC as usize * 0x5A + 0x44] = 2;
        crate::perks::start_levels_set(&edt);
        let doc = crate::perks::DOC;
        crate::perks::merc_perks_set(false);
        let (base_p, base_d) = (chance(doc, 2, 0x49, 5, 0xF, 4, 101), chance(doc, 4, 0x49, 5, 0xF, 4, 100));
        let (own_p, r3_off) = (chance(doc, 4, 0x49, 5, 0xF, 0xF, 101), chance(doc, 4, 0x49, 5, 0xF, 4, 101));
        assert!(base_p > 35 && base_p < 70, "a mid chance to compare: {base_p}");
        crate::perks::merc_perks_set(true);
        // patient: Rank I / II -20, Rank III -30; with his own animation term: Rank III -10 only
        assert_eq!([2u8, 3, 4].map(|l| chance(doc, l, 0x49, 5, 0xF, 4, 101)), [base_p - 20, base_p - 20, r3_off - 30]);
        assert_eq!(chance(doc, 2, 0x4A, 5, 0xE, 4, 101), base_p - 20, "medical kit, start animation");
        assert_eq!((chance(doc, 2, 0x49, 5, 0xF, 0xF, 101), chance(doc, 4, 0x49, 5, 0xF, 0xF, 101)), (own_p, own_p - 10));
        // Doc himself: Rank III -10 (task 5 and his own task 6)
        assert_eq!((chance(doc, 2, 0x49, 5, 0xF, 4, 100), chance(doc, 4, 0x49, 5, 0xF, 4, 100)), (
            chance_off(|| chance(doc, 2, 0x49, 5, 0xF, 4, 100)), base_d - 10));
        assert_eq!(chance(doc, 4, 0x49, 6, 0xF, 4, 100), base_d - 10);
        // no cover: another item, another medic, task 6 (the patient tile is not his), not bandaging (animation 4)
        for (p, hand, task, anim) in [(doc, 0x48u8, 5u8, 0xFu8), (5, 0x49, 5, 0xF), (doc, 0x49, 6, 0xF), (doc, 0x49, 5, 4)] {
            let off = chance_off(|| chance(p, 2, hand, task, anim, 4, 101));
            assert_eq!(chance(p, 2, hand, task, anim, 4, 101), off, "{p} {hand:#x} {task} {anim}");
        }
        assert_eq!(base_p, chance_off(|| chance(doc, 2, 0x49, 5, 0xF, 4, 101)));
        crate::perks::merc_perks_set(false);
        crate::perks::start_levels_set(&[]);
    }

    fn chance_off(f: impl Fn() -> i32) -> i32 {
        crate::perks::merc_perks_set(false);
        let c = f();
        crate::perks::merc_perks_set(true);
        c
    }
}
