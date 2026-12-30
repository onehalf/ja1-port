//! Shooting batches 2 and 3 (docs/spec/shooting.md; C interface in port_api.md): Bullet damage (library op 175), Hit
//! location (op 180), Shot alert (op 173), Interrupt check (op 182), Take damage (library op 110),
//! Hit reaction, Hit alert, Mark seen and Orders bump (BumpOrders, was BumpTrait1). A child module of `ai`: every op goes through `Ai::call` (the
//! host_ops rule); Hit reaction, Hit alert and Mark seen are plain procedures here, never host calls. World data
//! is read again after every host call.
use super::fire::vt;
use super::search::{px, py, s16};
use super::{op, run, Ai, Ja1Host, Ja1World, NONE, NO_SLOT};

pub(super) const DMG_TEXT_LEN: usize = 240;
pub(super) const KNOWLEDGE_LEN: usize = 64;
pub(super) const LAST_SEEN_M_LEN: usize = 16 * 8 * 2;
pub(super) const LAST_SEEN_E_LEN: usize = 8 * 40 * 2;
pub(super) const REMEMBER_M_LEN: usize = 16 * 8;
pub(super) const REMEMBER_E_LEN: usize = 8 * 40;
const SFX_CHANNEL: i32 = 0x2B11;
const WEAPONS_LEN: usize = 256 * 6;
const ABSORB_LEN: usize = 288 * 2;

// SPEC GAP: an index outside a world table (or a null table) reads 0 and is not written.
pub(super) fn get8(p: *const u8, len: usize, i: i64) -> u8 {
    if p.is_null() || i < 0 || i as u64 >= len as u64 {
        return 0;
    }
    unsafe { p.add(i as usize).read() }
}
pub(super) fn put8(p: *mut u8, len: usize, i: i64, v: u8) {
    if p.is_null() || i < 0 || i as u64 >= len as u64 {
        return;
    }
    unsafe { p.add(i as usize).write(v) }
}
/// u16 at byte offset i.
pub(super) fn get16(p: *const u8, len: usize, i: i64) -> u16 {
    get8(p, len, i) as u16 | (get8(p, len, i + 1) as u16) << 8
}
pub(super) fn put16(p: *mut u8, len: usize, i: i64, v: u16) {
    put8(p, len, i, v as u8);
    put8(p, len, i + 1, (v >> 8) as u8);
}

/// The integer part of the square root of d (d ≥ 0), else −0x80000000.
fn isqrt(d: i32) -> i32 {
    if d < 0 {
        return i32::MIN;
    }
    let mut q = (d as f64).sqrt() as i64;
    while q * q > d as i64 {
        q -= 1;
    }
    while (q + 1) * (q + 1) <= d as i64 {
        q += 1;
    }
    q as i32
}

impl Ai {
    fn d_anim(&self, code: i32, keep: i32) {
        self.call(op::SET_ANIM, &[self.slot(), code, keep, 1]);
    }

    // ---- Take damage (op 110) ----
    pub(super) fn take_damage(&self, height: i32, damage: i32, k: u8, a: u8, tile: u16) {
        self.take_damage_x(height, damage, k, a, tile, 1)
    }

    /// `take_damage` with step 5's breath cut `breath` times (1 = the original), or a
    /// fixed cut of -`breath` fatigue points when it is negative (Wink's pitch, perks::PITCH_BREATH).
    pub(super) fn take_damage_x(&self, height: i32, damage: i32, k: u8, a: u8, tile: u16, breath: i32) {
        self.take_damage_r(height, damage, k, a, tile, breath, 0)
    }

    /// `take_damage_x` with a bullet of type `round` (mod ammo_types; 0 = normal).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn take_damage_r(&self, height: i32, damage: i32, k: u8, a: u8, tile: u16, breath: i32, round: u8) {
        let mut k = k;
        let slot = self.slot();
        let mut d = damage;
        let cur = self.cur_anim();
        // 1.
        let mut extra: u8 = 0;
        let pp = (unsafe { (*self.w).path_preview } != 0) as i32;
        self.call(op::UI_REFRESH, &[pp]);
        // 2.
        if self.s8(0xBA) == 4 {
            return;
        }
        crate::trace::roll(crate::trace::Roll::Hurt { to: slot as u8, by: a, kind: k, height, id: crate::trace::attack::now(a) }); // (fight log only)
        // Mod dg_lines: a merc who is hit does not say that a shot missed him.
        if crate::dglines::on() && slot < 8 {
            crate::dglines::hit(slot as usize, crate::trace::attack::now(a));
            self.call(op::DG_LINE, &[slot, crate::dglines::CANCEL]);
        }
        // 3.
        let prev = self.s8(0x184) - self.s8(0x183) - self.s8(0x185);
        self.wr8(0x1BE, 0);
        if unsafe { (*self.w).marked_slot } as i32 == slot {
            unsafe { (*self.w).marked_slot = NO_SLOT };
        }
        // 4.
        if self.rd8(0x1E1) == 0 {
            match cur {
                0x1B => self.wr8(0x1E1, 0x1A),
                0x1F => self.wr8(0x1E1, 0x1E),
                0x23 => self.wr8(0x1E1, 0x22),
                5 => self.wr8(0x1E1, 6),
                0x0E | 0x0F => {
                    let t = s16(self.rd16(0x114) as i32);
                    let (x, y) = (px(t) as u16, py(t) as u16);
                    self.wr16(0x126, x);
                    self.wr16(0x116, x);
                    self.wr16(0x128, y);
                    self.wr16(0x118, y);
                    self.wr8(0x1E1, 0x0E);
                }
                _ => {}
            }
            if self.rd8(0x1E1) != 0 {
                let q = self.rd8(0x1E1);
                let c = self.row_byte(q as i32, 0);
                if c != 0x63 {
                    self.wr8(0x1E3, self.rd8(0x1E3).wrapping_add(c));
                }
            }
        }
        // 5.
        if k == 1 || k == 4 {
            let v = 10000 - s16(self.rd16(0x10C) as i32);
            let r = if breath < 0 {
                -breath
            } else {
                50i32.wrapping_mul(d).wrapping_mul(v).wrapping_div(10000).wrapping_mul(breath)
            };
            self.rest(s16(r).wrapping_neg(), 1);
            if height != 0x1356 {
                d = match round {
                    0 => self.call(op::HIT_LOCATION, &[slot, height, d]),
                    r => self.call(op::HIT_LOCATION, &[slot, height, d, r as i32]),
                } as i32;
            }
        }
        // Mod merc_perks (Insert #14316 slice 6): Biff's hit (Pacifist) stops at the target's death line (12-04: an
        // enemy slot at 15, as step 7c sets an enemy below 15 to 0; the others at health - 1).
        let biff = a < 0x40 && crate::perks::pacifist(a as usize, self.rd8_of(a as usize, 0x179));
        if biff {
            d = crate::perks::pacifist_damage(d, self.s8(0x183), crate::perks::pacifist_floor(slot as usize));
        }
        // 6.
        self.wr8(0x195, 1);
        // 7.
        let dt = unsafe { (*self.w).dmg_text };
        let base = 5 * slot as i64;
        if d != 0 {
            // a.
            let txt = d.wrapping_neg().to_string();
            for (n, c) in txt.bytes().chain(std::iter::once(0)).enumerate() {
                put8(dt, DMG_TEXT_LEN, base + n as i64, c);
            }
            // b.
            self.wr8(0x1D2, 0x28);
            self.wr32(0xC4, 10);
            self.wr16(0xD8, 0xFFFC);
            self.wr16(0xDA, 2);
            // c.
            if self.s8(0x183) < d {
                d = self.s8(0x183);
            }
            self.wr8(0x183, self.rd8(0x183).wrapping_sub(d as u8));
            if slot >= 0x28 && self.s8(0x183) < 15 && self.rd8(0x183) != 0 {
                self.wr8(0x183, 0);
            }
            // d.
            if slot < 8 {
                self.call(op::STAT_PRACTICE, &[slot, 9, s16(d), 0]);
            }
            // e.
            let hp = self.rd8(0x183) as i32;
            self.wr8(0x185, (self.rd8(0x184) as i32).wrapping_sub(hp + prev) as u8);
            let q = self.cdiv(self.s8(0x183), self.s8(0x1F2) + 10) + 1;
            self.wr16(0x1F0, q as u16);
            self.wr8(0x189, 7);
            self.call(op::PORTRAIT, &[slot, 1]);
            // f.
            if self.s8(0x183) < 15 {
                self.wr16(0xD4, 0);
                self.u_forget_attack(false);
                if self.s8(0x186) >= 0 {
                    self.wr8(0x186, 1);
                }
                self.wr8(0x181, 0);
                self.wr8(0x1AC, (self.s8(0x183) < 10) as u8);
                if unsafe { (*self.w).selected } as i32 == slot {
                    self.call(op::CURSOR_RESET, &[]);
                }
            }
            // g.
            self.call(op::WOUND_BAR, &[slot, 1]);
        } else {
            put8(dt, DMG_TEXT_LEN, base, 0);
        }
        // 8.
        self.wr8(0x1C1, 1);
        self.wr16(0xDC, NONE);
        if self.rd8(0x19C) != 3 {
            self.wr16(0xD0, NONE);
        }
        // 9.
        let mut hk = 2;
        let sc = cur as i16 as i32;
        if sc > 0x31 {
            if k == 2 {
                self.wr8(0x1E1, 0);
                self.wr8(0x195, 0);
                self.d_anim(0x3C, 0);
                hk = 3;
            } else if sc <= 0x35 {
                self.d_anim(0x35, 1);
            } else if sc <= 0x38 {
                self.d_anim(0x38, 1);
            } else if sc < 0x40 {
                self.d_anim(0x3B, 1);
            }
        } else if matches!(sc, 0 | 2 | 0x29 | 0x2A | 0x2F) {
            self.wr8(0x1E1, 0);
            if k == 1 {
                self.d_anim(0x2F, 0);
            } else {
                self.d_anim(0x29, 0);
                hk = 3;
            }
        } else if sc == 0x2B {
            hk = 3;
            self.wr8(0x1E1, 0);
        } else if matches!(sc, 1 | 3 | 0x0D) {
            self.wr8(0x1E1, 0);
            if k == 1 {
                self.d_anim(0x30, 0);
            } else {
                self.d_anim(3, 0);
                hk = 3;
            }
        } else {
            if k == 1 {
                // a.
                // Mod merc_perks Body Slam Part B (Insert #14659): It shrugs off the leg-hit knock-down (plain 0x28
                // hit, no extra AP); the flag goes, as after a knock-down.
                let shrug = unsafe { (*self.w).knockdown } != 0 && self.s8(0x183) >= 15
                    && crate::perks::hard_to_drop(slot as usize, self.rd8(0x179), true);
                if shrug {
                    unsafe { (*self.w).knockdown = 0 };
                }
                if unsafe { (*self.w).knockdown } != 0 && self.s8(0x183) >= 15 {
                    // Fan fix F11 (#70 row 3; changelog 1.15m, found by MitchShudlem, fixed by DarzaR; 1.15m TakeDamage
                    // 0x3996B): ReplaceSoldier first, so a crouching merc knocked down by a leg hit falls at once.
                    if crate::fanfix::on(11) {
                        self.call(op::REPLACE, &[slot]);
                    }
                    self.call(op::KNOCKDOWN_ANIM, &[slot, 0x28, 0x2B, 4]);
                    extra = 4;
                    if !crate::fanfix::on(10) {
                        unsafe { (*self.w).knockdown = 0 };
                    }
                } else {
                    if self.s8(0x183) < 15 && a < 0x40 {
                        let ai = a as usize;
                        let g = |o: usize| s16(self.rd16_of(ai, o) as i32);
                        let args = [s16(self.rd16(0x116) as i32), s16(self.rd16(0x118) as i32), g(0x116), g(0x118)];
                        let dir = self.call(op::DIRECTION, &args) as u8;
                        self.wr8(0x1A2, dir);
                    }
                    self.d_anim(0x28, 1);
                }
            } else if k == 3 {
                // b.
                self.wr8(0x195, 0);
            } else {
                // c.
                // Fan fix F08 (#70 row 2; changelog 1.15m, found by MitchShudlem, fixed by DarzaR; 1.15m TakeDamage
                // 0x39A2F..0x39A5D + 0x39A8B): a blast (k 4) of 5 or less damage off the merc's tile turns into
                // k 7, so the fall check below runs (k >= 6 there) and a merc left at 0 health falls; the end of a
                // task then follows the 0x2C / 0x2A pictures for any damage >= 0 instead of damage > 5.
                let small = !(d > 0x28 || tile == self.rd16(0x114) || d > 5);
                // Mod merc_perks Body Slam Part B (Insert #14659): a blast (k 4) gives It the plain 0x28 hit: no 0x2C
                // / 0x2A picture, no extra 4 AP lost, no task end.
                let it = k == 4 && crate::perks::hard_to_drop(slot as usize, self.rd8(0x179), !small);
                if it {
                    if small {
                        self.wr8(0x195, 0);
                        if crate::fanfix::on(8) {
                            k = 7;
                        }
                    } else {
                        self.d_anim(0x28, 1);
                    }
                } else if d > 0x28 || tile == self.rd16(0x114) {
                    self.d_anim(0x2C, 0);
                } else if d > 5 {
                    self.d_anim(0x2A, 0);
                } else {
                    self.wr8(0x195, 0);
                    if k == 4 && crate::fanfix::on(8) {
                        k = 7;
                    }
                }
                if !it {
                    extra = 4;
                }
                let end = if crate::fanfix::on(8) { !small && d >= 0 } else { d > 5 };
                if end && !it && self.rd8(0x1B9) != 0 {
                    self.call(op::END_TASK, &[slot, 0]);
                }
            }
            // d.
            // SPEC GAP: the spec reads as if the fall check (anim 0x2B) ran for every k; the original runs it only
            // when k = 3 or k = 6 (inside the hk = 3 condition).
            let fall_k = if crate::fanfix::on(8) { k as i8 >= 6 } else { k == 6 };
            if k == 3 || fall_k {
                hk = 3;
                // Fan fix F09 (#70 row 24; changelog 1.15z, found by DarzaR; 1.15m TakeDamage 0x39A9B): the fall
                // picture comes below 15 health, not only at 0, so a merc who collapses from bleeding (Bleed? passes
                // k 3) falls.
                let down = if crate::fanfix::on(9) { self.s8(0x183) < 15 } else { self.rd8(0x183) == 0 };
                if down && self.cur_anim() >= 4 || k == 6 && d == 1 {
                    self.d_anim(0x2B, 1);
                    if self.rd8(0x1B9) != 0 {
                        self.call(op::END_TASK, &[slot, 0]);
                    }
                }
            }
        }
        // 10.
        // Fan fix F10 (#70 row 82; changelog 1.15l, found by DarzaR; 1.15m TakeDamage 0x3974D + 0x3998A): the knock-down
        // flag that a leg hit sets is cleared here on every way out, not only after the knock-down picture, so a flag
        // left by a hit that did not knock its target down no longer drops the next merc that takes a bullet.
        if crate::fanfix::on(10) {
            unsafe { (*self.w).knockdown = 0 };
        }
        if k != 3 {
            self.call(op::EFFECT_SLOT, &[slot, hk]);
        }
        // 11.
        let v = isqrt(d).wrapping_sub(self.s8(0x192) / 2) as u8;
        if (v as i8) > 0 {
            self.call(op::MAKE_NOISE, &[slot, s16(self.rd16(0x114) as i32), self.rd8(0x1B3) as i32, v as i8 as i32, 7]);
        }
        // 12.
        if hk == 2 {
            self.call(op::SFX, &[0x20, SFX_CHANNEL, 0x32, 1]);
        }
        // 13.
        self.anim_delay();
        self.wr32(0xB0, s16(self.rd16(0xD2) as i32) as u32);
        // 14.
        let mut ap = (d.wrapping_div(4)).wrapping_add(extra as i32) as u8;
        if (ap as i8 as i32) > self.s8(0x1A5) {
            ap = self.rd8(0x1A5);
        }
        self.call(op::SPEND_AP, &[slot, ap as i8 as i32, 0]);
        // 15.
        if slot < 8 {
            self.call(op::RESERVE_AP, &[slot]);
        }
        // 16.
        if a < 0x40 {
            // Mod merc_perks: Biff's hit leaves no attacker (0x40), so a later death is no one's kill.
            self.wr8(0x1DA, if biff { 0x40 } else { a });
            self.hit_reaction(a, 1, d as u8);
        }
    }

    // ---- Hit reaction ----
    pub(super) fn hit_reaction(&self, a: u8, b: u8, damage: u8) {
        // 1.
        let mine = self.s < 0x28;
        let theirs = self.rd8_of(a as usize, 0x17A) < 0x28;
        if mine == theirs || self.s8(0x183) < 15 || self.rd8(0xBA) == 2 {
            return;
        }
        // 2.
        let base = if mine { 0x112 } else { 0x13A };
        if self.s8(base + a as usize) == 1 {
            return;
        }
        // 3.
        unsafe { (*self.w).hit_scale = damage / 10 };
        self.hit_alert(a as usize, b);
        unsafe { (*self.w).hit_scale = 0 };
    }

    // ---- Hit alert ----
    pub(super) fn hit_alert(&self, i: usize, flag: u8) {
        let slot = self.slot();
        let o = self.rd8_of(i, 0x17A);
        // 1.
        if slot < 8 {
            if flag != 0 {
                self.call(op::FOCUS, &[slot, 0]);
                self.call(op::CRY, &[self.rd8(0x179) as i32, -1, 0, 1, 1]);
                self.call(op::VOICE, &[SFX_CHANNEL, 0x58, 1]);
            }
            self.call(op::STAT_PRACTICE, &[slot, 9, 1, 0]);
        }
        // 2.
        let mine = slot < 0x28;
        if mine == (o < 0x28) {
            return;
        }
        // 3.
        let foff = if mine { 0x112 } else { 0x13A } + o as usize;
        let old = self.rd8(foff);
        let kn = unsafe { (*self.w).knowledge };
        let tell = !(mine && matches!(get8(kn, KNOWLEDGE_LEN, o as i64) as i8, 1 | 2 | -1));
        // 4.
        let g = |off: usize| s16(self.rd16_of(i, off) as i32);
        let mut seen = false;
        if self.call(op::TILE_DIST, &[s16(self.rd16(0x114) as i32), g(0x114)]) as i32 <= 14 {
            let args = [
                slot,
                s16(self.rd16(0x116) as i32) + 2,
                s16(self.rd16(0x118) as i32) + 4,
                g(0x114),
                g(0x116) + 2,
                g(0x118) + 4,
                1,
                0x0E,
                o as i32,
            ];
            seen = self.call(op::SIGHT_LINE, &args) != 0;
        }
        if seen {
            // 5.
            self.mark_seen(i);
            if mine {
                if self.rd8_of(i, 0x9C) as i8 > 0 || unsafe { (*self.w).follow_all } != 0 {
                    unsafe {
                        (*self.w).spotted = o as i32;
                        (*self.w).focus_last = o;
                        (*self.w).focus_slot = o;
                    }
                    self.call(op::FOCUS, &[o as i32, 0]);
                }
                put8(unsafe { (*self.w).knowledge }, KNOWLEDGE_LEN, o as i64, 1);
            }
        } else {
            // 6.
            self.wr8(0x1C1, 1);
            if self.s8(0xBB) < 2 {
                self.wr8(0xBB, 2);
                self.orders_bump();
            }
            if self.rd8(foff) as i8 != 2 {
                self.wr8(foff, 0xFF);
            }
            let t = self.rd16_of(i, 0x114);
            if !mine {
                let idx = (slot as i64 - 0x28) * 0x50 + 2 * o as i64;
                put16(unsafe { (*self.w).last_seen_e }, LAST_SEEN_E_LEN, idx, t);
            } else {
                let idx = slot as i64 * 16 + 2 * (o as i64 - 0x28);
                put16(unsafe { (*self.w).last_seen_m }, LAST_SEEN_M_LEN, idx, t);
                if tell && slot < 8 {
                    put8(unsafe { (*self.w).knowledge }, KNOWLEDGE_LEN, o as i64, 0xFF);
                }
            }
        }
        // 7.
        self.call(op::INTERRUPT_CHECK, &[slot, i as i32, old as i32]);
    }

    /// Orders bump (BumpOrders 0x6F29C; shooting.md "Orders bump").
    pub(super) fn orders_bump(&self) {
        let t = self.rd8(0x1D4);
        if t < 2 && !(self.s8(0xBA) == 3 && t == 0 && self.s8(0x18F) == 99) {
            self.wr8(0x1D4, t + 1);
        }
    }

    // ---- Mark seen ----
    pub(super) fn mark_seen(&self, i: usize) {
        let slot = self.s;
        let b = self.rd8_of(i, 0x17A) as usize;
        // 1.
        let ok = |r: usize| self.rd8_of(r, 0x182) != 0 && self.rd8_of(r, 0x138) != 0 && self.rd8_of(r, 0x183) != 0;
        if !(slot < 0x30 && b < 0x30 && ok(slot) && self.sg_opp_in_play(i) && (slot < 0x28) != (b < 0x28) && self.s8(0xBA) != 2) {
            return;
        }
        // 2.
        // SPEC GAP: the spec indexes by i (the record index); the original takes the opponent's slot b = O +0x17A
        // for the test b < 0x28, j and the table entries (O's tile still comes from record i).
        let (j, rp, rlen, ri, lp, llen, li) = if b < 0x28 {
            (
                b,
                unsafe { (*self.w).remember_e },
                REMEMBER_E_LEN,
                (slot as i64 - 0x28) * 0x28 + b as i64,
                unsafe { (*self.w).last_seen_e },
                LAST_SEEN_E_LEN,
                (slot as i64 - 0x28) * 0x50 + 2 * b as i64,
            )
        } else {
            let j = b - 0x28;
            (
                j,
                unsafe { (*self.w).remember_m },
                REMEMBER_M_LEN,
                slot as i64 * 8 + j as i64,
                unsafe { (*self.w).last_seen_m },
                LAST_SEEN_M_LEN,
                slot as i64 * 16 + 2 * j as i64,
            )
        };
        // 3.
        let old = self.rd8(0x13A + j);
        self.wr8(0x13A + j, 1);
        let last = get16(lp, llen, li);
        let ot = self.rd16_of(i, 0x114);
        put16(lp, llen, li, ot);
        // 4.
        if old != 1 {
            self.wr8(0x1D5, self.rd8(0x1D5).wrapping_add(1));
            if self.s8(0xBB) < 2 {
                self.orders_bump();
            }
            self.wr8(0xBB, 3);
            if old as i8 != 2 || last != self.rd16_of(i, 0x114) {
                self.wr8(0x1C1, 1);
            }
            if matches!(self.rd8(0x1D1), 3 | 4) {
                self.wr8(0x1C1, 1);
            }
        }
        // 5.
        let r = get8(rp, rlen, ri);
        put8(rp, rlen, ri, if r == 0 { 0xFF } else { 1 });
        if (self.rd8_of(i, 0x9C) as i8) <= 0 {
            if let Some(oa) = Ai::new(self.w, self.h, i as i32) {
                oa.wr8(0x9C, 1);
            }
        }
    }

    // ================= Batch 3 =================

    // ---- Bullet damage (op 175) ----
    pub(super) fn bullet_damage(&self) -> i32 {
        // 1.
        let g = self.rd8(0x1F5) as i64;
        if !(1..=14).contains(&g) {
            return 0;
        }
        // 2.
        let it = unsafe { (*self.w).item_types };
        // Mod burst (Insert #16242 part 3): a bullet of a gun of ours has its own range and damage.
        let own = crate::guns::shot_gun(self.s).filter(|x| x.base as i64 == g);
        let range = own.map_or_else(|| get8(it, crate::perks::item_types_len(), 12 * g + 0x0B), |x| x.range);
        let r = s16(range as i32 * 15);
        if r == 0 {
            return 0;
        }
        // 3.
        let fall = s16((s16(self.rd16(0xC8) as i32) * 50).wrapping_div(r));
        let roll = (self.random(0x33) - 0x19) as i8 as i32;
        let m = (self.rd8(0x1FC) / 2) as i8 as i32;
        // 4.
        let wp = unsafe { (*self.w).weapons };
        let b = own.map_or_else(|| get8(wp, WEAPONS_LEN, 6 * g + 5), |x| x.damage);
        let b = crate::guns::fired_damage(self.s, own.map_or(g as u8, |_| crate::guns::shot_row(self.s)), b) as i32;
        let mut f = 100 - fall + roll + m;
        // Mod ammo_types (Insert #16361 part 2)
        match crate::guns::round(self.s) {
            0 => {}
            k => f = f * crate::ammo::damage_percent(k) / 100,
        }
        let d = s16(b.wrapping_mul(f).wrapping_div(100));
        crate::trace::roll(crate::trace::Roll::Dmg { by: self.slot() as u8, base: b, factor: f, dmg: d.max(1), id: crate::trace::attack::flies(self.s) });
        d.max(1)
    }

    // ---- Hit location (op 180) ----
    /// Fan fix F43 (#70 row 93): with the fix on, the entry at `at` works only at condition (byte at + 2) >= 9.
    fn worn_ok(&self, at: usize) -> bool {
        !crate::fanfix::on(43) || self.rd8(at + 2) as i8 >= 9
    }
    /// Armour piece: entry e, absorb byte offsets a_off / w_off; the amount absorbed (d is reduced).
    fn armour_piece(&self, e: usize, helmet: bool, r: i32, d: &mut i32, round: u8) -> i32 {
        let t = self.rd8(12 * e) as i64;
        let ab = unsafe { (*self.w).absorb };
        let (ao, wo) = if helmet { (0x1E + 2 * t, 2 + 2 * t) } else { (2 * t, 2 * t - 10) };
        // SPEC GAP: an absorb offset outside the 576-byte table (e.g. 2 t − 10 < 0 for body armour of type < 5)
        // reads 0.
        let mut a = get16(ab, ABSORB_LEN, ao) as i16 as i32;
        let c = self.rd8(12 * e + 2);
        let o = r - c as i8 as i32;
        if o > 0 {
            a = (a - o).max(0);
        }
        // Mod merc_perks (the maintainer 2026-12-04): Turtle's Dug In Rank II, helmet and body armour on: + 5 % absorb.
        if crate::perks::merc_perks_on() && self.s < 8 {
            let full = self.rd8(0x18) != 0 && self.worn_ok(0x18) && self.rd8(0x3C) != 0 && self.worn_ok(0x3C);
            a = crate::perks::dug_armour(a, self.s, self.rd8(0x179), self.rd8(0x192), full);
        }
        a = crate::ammo::absorbed(round, a).min(*d);
        if a != 0 {
            let wear = get16(ab, ABSORB_LEN, wo) as i16 as i32;
            let loss = wear.wrapping_mul((a.wrapping_mul(50)).wrapping_div(100)).wrapping_div(100);
            self.wr8(12 * e + 2, (c as i32).wrapping_sub(loss) as u8);
            *d -= a;
        }
        a
    }
    /// Stat loss on byte f: Some(n) for a loss.
    fn stat_loss(&self, f: usize, d: i32) -> Option<i32> {
        if self.random(s16(d)) + 1 <= 20 {
            return None;
        }
        let mut n = self.random(s16(d.wrapping_div(2))) + 1;
        let v = self.s8(f);
        if v - n < 1 {
            n = v - 1;
        }
        self.wr8(f, (self.rd8(f) as i32).wrapping_sub(n) as u8);
        Some(n)
    }
    /// The stat-loss message of a hit (MsgMercText 0x15910 "NAME <text>", mercs only: the port emits LOSS_MSG with
    /// the same slot/amount/part; the front-end shows no loss message yet). ai_diff's loss_msg section runs the
    /// original body in the TacticalLoop block and compares its ShowMessage text with the mirror's.
    fn loss_msg(&self, part: i32, amount: i32) {
        if part == 0 || self.s < 8 {
            self.call(op::LOSS_MSG, &[self.slot(), amount as u8 as i32, part]);
        }
    }
    pub(super) fn hit_location(&self, height: i32, damage: i32, round: u8) -> i32 {
        let mut d = damage;
        let mut height = height;
        // 1.
        let r = self.random(100) + 1;
        if d == 0 {
            return 0;
        }
        // 2.
        let a0 = self.cur_anim() as i16 as i32;
        if (a0 <= 3 || a0 >= 0x39) && height <= 1000 {
            height = height.wrapping_mul(6);
        }
        // 3.
        if height > 6000 || height < 0 {
            return 0;
        }
        let dmg_in = d;
        let part: u8;
        let mut took = 0;
        if height >= 5000 {
            part = 1;
            // 7. Head.
            // Fan fix F43 (#70 row 93; 1.15m HitLocationDamage 0x38DF9 / 0x38FA9 / 0x39031 -> tails 0x8ADCC /
            // 0x8ADF0 / 0x8AE29): helmet, item 0x31 and body armour stop a hit only at condition >= 9 (signed).
            let mut a = 0;
            if self.rd8(0x18) != 0 && self.worn_ok(0x18) {
                a = self.armour_piece(2, true, r, &mut d, round);
            }
            took = a;
            if a == 0 {
                d = d.wrapping_add(d.wrapping_mul(50).wrapping_div(100));
                match self.stat_loss(0x18D, d) {
                    Some(n) => self.loss_msg(1, n),
                    None => self.loss_msg(0, 0xFF),
                }
                // Mod merc_perks, Concussed (Insert #14780): one more roll for a merc after the retail wisdom roll.
                if crate::perks::merc_perks_on() && self.s < 8 {
                    let c = crate::perks::concussion_chance(d);
                    if self.random(100) < c {
                        crate::perks::concuss(self.s, self.rd8(0x179), unsafe { (*self.w).day });
                    }
                }
            }
        } else if height >= 2500 {
            // 8. Torso.
            part = 2;
            let mut total = 0;
            if self.rd8(0x48) == 0x31 && self.worn_ok(0x48) {
                total += self.armour_piece(6, false, r, &mut d, round);
            }
            if self.rd8(0x3C) != 0 && self.worn_ok(0x3C) {
                total += self.armour_piece(5, false, r, &mut d, round);
            }
            took = total;
            if total == 0 {
                if let Some(n) = self.stat_loss(0x18C, d) {
                    self.loss_msg(2, n);
                }
            }
        } else {
            // 9. Legs.
            part = 3;
            d = d.wrapping_sub(d.wrapping_mul(50).wrapping_div(100));
            if let Some(n) = self.stat_loss(0x18B, d) {
                self.loss_msg(3, n);
                if (4..0x29).contains(&a0) && a0 != 0x0D {
                    unsafe { (*self.w).knockdown = 1 };
                }
            }
        }
        // 10.
        crate::trace::roll(crate::trace::Roll::Loc { to: self.slot() as u8, part, dmg_in, armour: took, dmg_out: d.max(0) });
        d.max(0)
    }

    // ---- Shot alert (op 173) ----
    pub(super) fn shot_alert(&self, flag: u8) {
        let slot = self.slot();
        let k = self.rd8(0x1D8) as usize;
        // 1.
        if k >= 0x40 {
            return;
        }
        let oa = match Ai::new(self.w, self.h, k as i32) {
            Some(a) => a,
            // SPEC GAP: a target slot 0x30..0x3F (no record) reads as zeros: done (as O +0x182 = 0).
            None => return,
        };
        if oa.rd8(0x182) == 0 || oa.rd8(0x138) == 0 || oa.s8(0x183) < 15 {
            return;
        }
        // 2.
        if oa.s8(0xBA) == 2 {
            oa.wr8(0x1C4, 1);
            return;
        }
        // 3.
        let o = oa.rd8(0x17A) as i32;
        if slot < 0x28 && o < 0x28 || slot >= 0x28 && o > 0x28 {
            return;
        }
        // 4.
        let mut news = true;
        let kn = unsafe { (*self.w).knowledge };
        let foff = if o < 0x28 {
            if matches!(get8(kn, KNOWLEDGE_LEN, slot as i64) as i8, 1 | 2 | -1) {
                news = false;
            }
            0x112 + self.s
        } else {
            0x13A + self.s
        };
        let old = oa.rd8(foff);
        // 5.
        let mut q = NO_SLOT;
        if flag == 0 {
            let t = vt(s16(self.rd16(0xE4) as i32), s16(self.rd16(0xE6) as i32)) as u16;
            q = self.occupant(t);
            if q != NO_SLOT {
                if let Some(qa) = Ai::new(self.w, self.h, q as i32) {
                    qa.wr8(0x1C4, 1);
                }
            }
        }
        // 6.
        let t = s16(oa.rd16(0x114) as i32);
        let dx = (s16(self.rd16(0x116) as i32) + 2 - (px(t) + 2)).abs();
        let dy = (s16(self.rd16(0x118) as i32) + 4 - (py(t) + 4)).abs();
        let near = s16(dx.max(dy));
        if s16(self.rd16(0xC8) as i32) < near - 0x2D || flag == 0 && q != NO_SLOT {
            return;
        }
        // 7.
        oa.wr8(0x1C4, 1);
        let mut seen = false;
        let my = |off: usize| s16(self.rd16(off) as i32);
        if self.call(op::TILE_DIST, &[t, my(0x114)]) as i32 <= 14 {
            let og = |off: usize| s16(oa.rd16(off) as i32);
            let args = [k as i32, og(0x116) + 2, og(0x118) + 4, my(0x114), my(0x116) + 2, my(0x118) + 4, 1, 0x0E, slot];
            seen = self.call(op::SIGHT_LINE, &args) != 0;
        }
        if seen {
            // 8.
            oa.mark_seen(self.s);
            if o < 0x28 {
                self.call(op::SHARE_SIGHTINGS, &[k as i32, 1]);
            }
        } else {
            // 9.
            oa.wr8(0x1C1, 1);
            if oa.s8(0xBB) < 2 {
                oa.wr8(0xBB, 2);
                oa.orders_bump();
            }
            if oa.rd8(foff) as i8 != 2 {
                oa.wr8(foff, 0xFF);
            }
            let me = self.rd16(0x114);
            if o >= 0x28 {
                let idx = (o as i64 - 0x28) * 0x50 + 2 * slot as i64;
                put16(unsafe { (*self.w).last_seen_e }, LAST_SEEN_E_LEN, idx, me);
            } else {
                let idx = o as i64 * 16 + 2 * (slot as i64 - 0x28);
                put16(unsafe { (*self.w).last_seen_m }, LAST_SEEN_M_LEN, idx, me);
                if news && o < 8 {
                    self.call(op::STAT_PRACTICE, &[k as i32, 9, 1, 0]);
                    self.call(op::MERC_SEES, &[o, 1, 0x40]);
                    put8(unsafe { (*self.w).knowledge }, KNOWLEDGE_LEN, slot as i64, 0xFF);
                }
            }
        }
        // Mod dg_lines: an enemy's shot went past merc O, and he did not say DAY 1 (MERC_SEES above).
        if crate::dglines::on() && slot >= 0x28 && o < 8 && (seen || !news)
            && !crate::dglines::was_hit(o as usize, crate::trace::attack::flies(self.s))
        {
            self.call(op::DG_LINE, &[o, crate::dglines::NEAR_MISS]);
        }
        // 10.
        self.call(op::INTERRUPT_CHECK, &[k as i32, slot, old as i32]);
    }

    // ---- Interrupt check (op 182) ----
    pub(super) fn interrupt_check(&self, i: usize, old: u8) {
        let slot = self.slot();
        // 1.
        if self.s8(0xBA) == 2 || self.rd8(0x18A) == 0 || self.cur_anim() < 4 {
            return;
        }
        // 2.
        let o = self.rd8_of(i, 0x17A) as usize;
        let (mine, theirs) = if o >= 0x28 {
            (self.rd8(0x112 + o), self.rd8_of(i, 0x13A + self.s))
        } else {
            (self.rd8(0x13A + o), self.rd8_of(i, 0x112 + self.s))
        };
        // 3.
        let need: u8;
        if mine as i8 == 1 {
            if matches!(old as i8, 1 | 2) {
                return;
            }
            need = self.call(op::MOVE_AP, &[slot]) as u8;
        } else {
            if theirs as i8 != 1 || self.s8(0x1D5) > 0 || old as i8 == -1 {
                return;
            }
            need = 1;
        }
        // 4.
        if self.s8(0x1A5) < need as i32 {
            return;
        }
        // 5.
        unsafe { (*self.w).interrupted = 1 };
        // 6.
        if slot < 0x28 {
            if self.call(op::ASK_MERC_INTERRUPT, &[slot, i as i32]) as u8 == 0 {
                return;
            }
            if unsafe { (*self.w).interrupt_go } != 0 {
                self.call(op::MERC_INTERRUPT, &[]);
                return;
            }
            if unsafe { (*self.w).turn_moves } == 0 {
                return;
            }
        } else {
            if self.call(op::ASK_INTERRUPT, &[slot, i as i32]) as u8 == 0 || unsafe { (*self.w).turn_moves } == 0 {
                return;
            }
            let sel = unsafe { (*self.w).selected };
            if sel < 8 {
                unsafe { (*self.w).kept_merc = sel };
            }
        }
        // 7.
        self.call(op::NEXT_TURN, &[1]);
    }

    // ---- Interrupt contests (combat.md "Interrupt contests, exact steps") ----
    /// sees (r, x) = s8 r +0x13A + x.
    // SPEC GAP: an index past the record (a bad slot byte) reads 0.
    fn sees_of(&self, r: usize, x: u8) -> i8 {
        self.rd8_of(r, 0x13A + x as usize) as i8
    }
    /// BONUS (difficulty): the low byte of (-1, 0, 1).
    // SPEC GAP: another difficulty reads the original's neighbouring data; the port uses 0.
    fn diff_bonus(&self) -> u8 {
        match unsafe { (*self.w).difficulty } {
            0 => 0xFF,
            2 => 1,
            _ => 0,
        }
    }
    /// push (x): itq[itq_len] = x, itq_len + 1 (8-bit).
    /// itq_len ≥ 50: a stop point (port_api.md "Division by zero"; the original writes past the queue).
    fn contest_push(&self, v: u8) {
        unsafe {
            let n = (*self.w).itq_len;
            if n as usize >= 50 {
                self.call(op::DIV_ZERO, &[]);
                return;
            }
            put8((*self.w).itq, 50, n as i64, v);
            (*self.w).itq_len = n.wrapping_add(1);
        }
    }
    /// Grant: s +0x1B0 = 0; selected >= 8 and s8 interrupted = 1: interrupted = 0, push (selected).
    fn contest_grant(&self) {
        self.wr8(0x1B0, 0);
        crate::trace::grant(self.s as u8, unsafe { (*self.w).selected });
        let sel = unsafe { (*self.w).selected };
        if sel >= 8 && unsafe { (*self.w).interrupted } as i8 == 1 {
            unsafe { (*self.w).interrupted = 0 };
            self.contest_push(sel);
        }
    }
    /// The level part both sides share: + 1 if rem = 1; − (+0x1D5 − 1) if s8 +0x1D5 > 1.
    fn contest_level(&self, r: usize, rem: u8) -> u8 {
        let mut a = self.rd8_of(r, 0x192).wrapping_add((rem == 1) as u8);
        let x = self.rd8_of(r, 0x1D5);
        if x as i8 > 1 {
            a = a.wrapping_sub(x.wrapping_sub(1));
        }
        a
    }
    /// Merc contest (library op 128 ask_merc_interrupt): opponent = the enemy's record index. 1 = the merc wins.
    pub(super) fn merc_contest(&self, i: usize) -> u32 {
        let slot = self.slot();
        let m = self.rd8(0x17A);
        let j = self.rd8_of(i, 0x17A).wrapping_sub(0x28);
        // 1.
        self.wr8(0x1C1, 1);
        let need = if self.sees_of(self.s, j) == 1 { self.call(op::MOVE_AP, &[slot]) as u8 } else { 1 };
        // 2.
        if (need as i8) > self.s8(0x1A5) as i8 || unsafe { (*self.w).screen_drawn } != 0 {
            return 0;
        }
        // 3. / 4.
        if self.sees_of(i, m) == 1 {
            let rm = get8(unsafe { (*self.w).remember_m }, REMEMBER_M_LEN, 8 * m as i64 + j as i64);
            let re = get8(unsafe { (*self.w).remember_e }, REMEMBER_E_LEN, 0x28 * j as i64 + m as i64);
            let mut a = self.contest_level(self.s, rm);
            if self.sees_of(self.s, j) == -1 {
                a = a.wrapping_sub(1);
            }
            a = a.wrapping_sub(unsafe { (*self.w).hit_scale });
            let mut b = self.contest_level(i, re).wrapping_add(self.diff_bonus());
            if get8(unsafe { (*self.w).knowledge }, KNOWLEDGE_LEN, m as i64) != 0 {
                b = b.wrapping_add(1);
            }
            if a as i8 <= b as i8 {
                return 0;
            }
        }
        // 5.
        self.contest_grant();
        if (self.rd8_of(i, 0x9C) as i8) > 0 || unsafe { (*self.w).follow_all } != 0 {
            unsafe {
                (*self.w).show_timer = 5000;
                (*self.w).spotted = self.rd8_of(i, 0x17A) as i32;
            }
        }
        // 6.
        unsafe {
            if m < 8 {
                (*self.w).interrupter = m;
                (*self.w).interrupt_go = 1;
                if (*self.w).new_round != 0 && (*self.w).kept_merc < 8 {
                    (*self.w).interrupter = (*self.w).kept_merc;
                }
            } else {
                self.contest_push(m);
                (*self.w).turn_moves = 1;
            }
        }
        1
    }
    /// Enemy contest (library op 116 ask_interrupt): opponent = the merc's (or guard's) record index. 1 = the enemy wins.
    pub(super) fn enemy_contest(&self, i: usize) -> u32 {
        let slot = self.slot();
        let j = self.rd8(0x17A).wrapping_sub(0x28);
        let m = self.rd8_of(i, 0x17A);
        // 1.
        self.wr8(0x1C1, 1);
        let need = if self.sees_of(self.s, m) == 1 { self.call(op::MOVE_AP, &[slot]) as u8 } else { 1 };
        // 2.
        if (need as i8) > self.s8(0x1A5) as i8 {
            return 0;
        }
        // 3. / 4.
        if self.sees_of(i, j) == 1 && self.s8(0xBA) != 4 {
            let rm = get8(unsafe { (*self.w).remember_m }, REMEMBER_M_LEN, 8 * m as i64 + j as i64);
            let re = get8(unsafe { (*self.w).remember_e }, REMEMBER_E_LEN, 0x28 * j as i64 + m as i64);
            let mut a = self.contest_level(self.s, re).wrapping_add(self.diff_bonus());
            if get8(unsafe { (*self.w).knowledge }, KNOWLEDGE_LEN, m as i64) != 0 {
                a = a.wrapping_add(1);
            }
            if self.sees_of(self.s, m) == -1 {
                a = a.wrapping_sub(1);
            }
            a = a.wrapping_sub(unsafe { (*self.w).hit_scale });
            let b = self.contest_level(i, rm);
            if a as i8 <= b as i8 {
                return 0;
            }
        }
        // 5.
        self.no_burst_in_interrupt(); // mod burst
        self.contest_grant();
        self.contest_push(self.rd8(0x17A));
        unsafe { (*self.w).turn_moves = 1 };
        1
    }
}

// ---- entry points (shooting.md batch 2) ----
// SPEC GAP: a slot outside 0..47 (or a null world / host / soldier buffer) does nothing.
#[no_mangle]
pub extern "C" fn ja1_take_damage(
    w: *mut Ja1World,
    h: *const Ja1Host,
    slot: i32,
    height: i32,
    damage: i32,
    kind: i32,
    attacker: i32,
    tile: i32,
) {
    run(w, h, slot, (), |a| a.take_damage(height, damage, kind as u8, attacker as u8, tile as u16))
}
#[no_mangle]
pub extern "C" fn ja1_hit_reaction(w: *mut Ja1World, h: *const Ja1Host, slot: i32, attacker: i32, flag: i32, damage: i32) {
    run(w, h, slot, (), |a| a.hit_reaction(attacker as u8, flag as u8, damage as u8))
}
// SPEC GAP: an opponent index outside 0..47 reads its record as zeros and is never written.
#[no_mangle]
pub extern "C" fn ja1_hit_alert(w: *mut Ja1World, h: *const Ja1Host, slot: i32, opponent: i32, flag: i32) {
    run(w, h, slot, (), |a| a.hit_alert((opponent as u32).min(0xFFFF) as usize, flag as u8))
}
#[no_mangle]
pub extern "C" fn ja1_mark_seen(w: *mut Ja1World, h: *const Ja1Host, slot: i32, opponent: i32) {
    run(w, h, slot, (), |a| a.mark_seen((opponent as u32).min(0xFFFF) as usize))
}

// ---- entry points (shooting.md batch 3) ----
#[no_mangle]
pub extern "C" fn ja1_bullet_damage(w: *mut Ja1World, h: *const Ja1Host, slot: i32) -> i32 {
    run(w, h, slot, 0, |a| a.bullet_damage())
}
#[no_mangle]
pub extern "C" fn ja1_hit_location(w: *mut Ja1World, h: *const Ja1Host, slot: i32, height: i32, damage: i32) -> i32 {
    run(w, h, slot, 0, |a| a.hit_location(height, damage, 0))
}
#[no_mangle]
pub extern "C" fn ja1_shot_alert(w: *mut Ja1World, h: *const Ja1Host, slot: i32, flag: i32) {
    run(w, h, slot, (), |a| a.shot_alert(flag as u8))
}
// SPEC GAP: an opponent index outside 0..47 reads its record as zeros and is never written.
#[no_mangle]
pub extern "C" fn ja1_ask_merc_interrupt(w: *mut Ja1World, h: *const Ja1Host, slot: i32, opponent: i32) -> i32 {
    run(w, h, slot, 0, |a| a.merc_contest((opponent as u32).min(0xFFFF) as usize) as i32)
}
#[no_mangle]
pub extern "C" fn ja1_ask_interrupt(w: *mut Ja1World, h: *const Ja1Host, slot: i32, opponent: i32) -> i32 {
    run(w, h, slot, 0, |a| a.enemy_contest((opponent as u32).min(0xFFFF) as usize) as i32)
}
#[no_mangle]
pub extern "C" fn ja1_interrupt_check(w: *mut Ja1World, h: *const Ja1Host, slot: i32, opponent: i32, old: i32) {
    run(w, h, slot, (), |a| a.interrupt_check((opponent as u32).min(0xFFFF) as usize, old as u8))
}

#[cfg(test)]
mod guard_world_tests {
    use super::*;
    use std::os::raw::c_void;

    unsafe extern "C" fn ops(ctx: *mut c_void, op: i32, _a: *const i32, _n: i32, _o: *mut u8, _os: i32) -> u32 {
        (*(ctx as *mut Vec<i32>)).push(op);
        0
    }

    /// HitLocationDamage 0x38D80: the stat-loss message is armed only for a merc (asm 0x38EE7 cmp +0x17A, 8 / jge
    /// past it); part 0 (head hit, no loss) is for any soldier.
    #[test]
    fn loss_msg_mercs_only() {
        let mut sol = vec![0u8; 48 * 0x200];
        let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
        w.soldiers = sol.as_mut_ptr();
        let mut log: Vec<i32> = vec![];
        let h = Ja1Host { ctx: &mut log as *mut Vec<i32> as *mut c_void, random: None, call: Some(ops), host_ops: !0 };
        let wp: *mut Ja1World = &mut *w;
        Ai { w: wp, h: &h, s: 8 }.loss_msg(1, 2);
        let n8 = log.len();
        Ai { w: wp, h: &h, s: 7 }.loss_msg(1, 2);
        Ai { w: wp, h: &h, s: 8 }.loss_msg(0, 0xFF);
        assert_eq!((n8, log.iter().filter(|&&o| o == op::LOSS_MSG).count()), (0, 2));
    }
}

#[cfg(test)]
mod pitch_breath_tests {
    use super::*;
    use std::os::raw::c_void;

    unsafe extern "C" fn ops(_c: *mut c_void, _op: i32, _a: *const i32, _n: i32, _o: *mut u8, _os: i32) -> u32 {
        0
    }

    /// Fatigue +0x10C of slot 0 (fatigue `f0`) after take_damage_x (height 0x1356 = no hit_location) of damage `d`,
    /// kind `k`, breath times `b`.
    fn fatigue(f0: u16, d: i32, k: u8, b: i32) -> u16 {
        fatigue_of(0, f0, d, k, b)
    }

    /// As fatigue, for a slot 0 record of profile `p`.
    fn fatigue_of(p: u8, f0: u16, d: i32, k: u8, b: i32) -> u16 {
        let mut sol = vec![0u8; 48 * 0x200];
        sol[0x179] = p;
        sol[0x183] = 60;
        sol[0x184] = 60;
        sol[0x10C..0x10E].copy_from_slice(&f0.to_le_bytes());
        let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
        w.soldiers = sol.as_mut_ptr();
        let h = Ja1Host { ctx: std::ptr::null_mut(), random: None, call: Some(ops), host_ops: !0 };
        let wp: *mut Ja1World = &mut *w;
        Ai { w: wp, h: &h, s: 0 }.take_damage_x(0x1356, d, k, 0x40, 0, b);
        u16::from_le_bytes([sol[0x10C], sol[0x10D]])
    }

    /// Insert #14744: breath 2 doubles step 5's cut (50 x d x (10000 - fatigue) / 10000); breath 1 = take_damage;
    /// kind 2 (no step 5) cuts nothing either way.
    #[test]
    fn breath_cut_times() {
        assert_eq!((fatigue(0, 5, 1, 1), fatigue(0, 5, 1, 2)), (250, 500));
        assert_eq!((fatigue(2000, 5, 1, 1), fatigue(2000, 5, 1, 2)), (2200, 2400));
        assert_eq!((fatigue(9900, 5, 1, 1), fatigue(9900, 5, 1, 2)), (9902, 9904), "the cut shrinks near 10000");
        assert_eq!((fatigue(0, 5, 2, 1), fatigue(0, 5, 2, 2)), (0, 0));
        // a negative breath = a fixed cut: no damage or fatigue factor, stops at 10000, kind 1 and 4 only
        assert_eq!((fatigue(0, 5, 1, -3000), fatigue(0, 20, 1, -3000)), (3000, 3000));
        assert_eq!((fatigue(6000, 5, 1, -3000), fatigue(9000, 5, 1, -3000)), (9000, 10000));
        assert_eq!(fatigue(0, 5, 2, -3000), 0);
    }

    /// Insert #15515 part 3: a hit on Sam takes the 1.13b breath (Out of breath is for his steps and actions only).
    #[test]
    fn sam_hit_breath_is_1_13b() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let was = crate::perks::merc_perks_on();
        crate::perks::merc_perks_set(true);
        let got = (fatigue_of(crate::perks::SAM, 0, 5, 1, 1), fatigue_of(crate::perks::SAM, 2000, 5, 1, 1));
        crate::perks::merc_perks_set(was);
        assert_eq!(got, (250, 2200));
    }
}

#[cfg(test)]
mod body_slam_tests {
    use super::*;
    use std::os::raw::c_void;

    unsafe extern "C" fn ops(ctx: *mut c_void, op: i32, a: *const i32, n: i32, _o: *mut u8, _os: i32) -> u32 {
        let args = std::slice::from_raw_parts(a, n.max(0) as usize).to_vec();
        (*(ctx as *mut Vec<(i32, Vec<i32>)>)).push((op, args));
        0
    }

    /// Take damage of slot 0 (profile `p`, health 60, standing anim 4) with damage `d` of kind `k`, the knock-down flag
    /// set; the op log and the flag after it.
    fn hit(p: u8, k: u8, d: i32) -> (Vec<(i32, Vec<i32>)>, u8) {
        let mut sol = vec![0u8; 48 * 0x200];
        sol[0x179] = p;
        sol[0x183] = 60;
        sol[0x184] = 60;
        sol[0x1A5] = 20;
        sol[0x1E8] = 4; // anim 4 (standing) at index 0
        let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
        w.soldiers = sol.as_mut_ptr();
        w.knockdown = 1;
        let mut log: Vec<(i32, Vec<i32>)> = vec![];
        let h = Ja1Host { ctx: &mut log as *mut _ as *mut c_void, random: None, call: Some(ops), host_ops: !0 };
        let wp: *mut Ja1World = &mut *w;
        Ai { w: wp, h: &h, s: 0 }.take_damage(0, d, k, 0x40, 0); // blast on his own tile (+0x114 = 0)
        let kd = w.knockdown;
        (log, kd)
    }

    fn has(log: &[(i32, Vec<i32>)], o: i32, a1: i32) -> bool {
        log.iter().any(|(x, a)| *x == o && a.get(1) == Some(&a1))
    }

    fn ap(log: &[(i32, Vec<i32>)]) -> i32 {
        log.iter().find(|(x, _)| *x == op::SPEND_AP).map(|(_, a)| a[1]).unwrap()
    }

    /// Insert #14659 Part B: a leg hit (bullet, k 1, knock-down flag) knocks another merc down (+4 AP) but not It (plain
    /// 0x28 hit, flag cleared); a blast (k 4, 50 damage) gives another merc the 0x2C picture and +4 AP, It the plain
    /// 0x28 hit and no extra AP; mod off = retail for It.
    #[test]
    fn hard_to_drop_rules() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::perks::merc_perks_set(true);
        let (it_leg, it_kd) = hit(crate::perks::IT, 1, 20);
        let (other_leg, _) = hit(28, 1, 20);
        let (it_blast, _) = hit(crate::perks::IT, 4, 50);
        let (other_blast, _) = hit(28, 4, 50);
        crate::perks::merc_perks_set(false);
        let (off_leg, _) = hit(crate::perks::IT, 1, 20);
        let (off_blast, _) = hit(crate::perks::IT, 4, 50);
        assert!(has(&other_leg, op::KNOCKDOWN_ANIM, 0x28) && has(&off_leg, op::KNOCKDOWN_ANIM, 0x28));
        assert!(!it_leg.iter().any(|(x, _)| *x == op::KNOCKDOWN_ANIM) && has(&it_leg, op::SET_ANIM, 0x28) && it_kd == 0);
        // (the bare world cuts the damage to 0 before step 14: the AP lost = the extra 4 only)
        assert_eq!((ap(&it_leg), ap(&other_leg), ap(&off_leg)), (0, 4, 4));
        assert!(has(&other_blast, op::SET_ANIM, 0x2C) && has(&off_blast, op::SET_ANIM, 0x2C));
        assert!(!has(&it_blast, op::SET_ANIM, 0x2C) && !has(&it_blast, op::SET_ANIM, 0x2A) && has(&it_blast, op::SET_ANIM, 0x28));
        assert_eq!(ap(&other_blast) - ap(&it_blast), 4);
        assert_eq!(ap(&other_blast), ap(&off_blast));
    }

    /// Insert #14659: the helper is It only, mercs only, mod on only.
    #[test]
    fn hard_to_drop_only_it() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        crate::perks::merc_perks_set(true);
        let got = (crate::perks::hard_to_drop(0, 57, false), crate::perks::hard_to_drop(8, 57, false), crate::perks::hard_to_drop(0, 50, false));
        crate::perks::merc_perks_set(false);
        assert_eq!((got, crate::perks::hard_to_drop(0, 57, false)), ((true, false, false), false));
    }
}

#[cfg(test)]
mod concussion_hit_tests {
    use super::*;
    use std::os::raw::c_void;

    struct Log {
        rolls: Vec<i32>,
        ret: i32,
    }
    unsafe extern "C" fn rnd(ctx: *mut c_void, n: i32) -> i32 {
        let l = &mut *(ctx as *mut Log);
        l.rolls.push(n);
        l.ret.min(n - 1).max(0)
    }
    unsafe extern "C" fn ops(_c: *mut c_void, _op: i32, _a: *const i32, _n: i32, _o: *mut u8, _os: i32) -> u32 {
        0
    }

    /// The random() calls of an open head hit (height 5500, damage 10 -> 15) on slot `s` (profile 40, day 3) with
    /// the random results `ret`, the returned damage and whether profile 40 is concussed on day 3.
    fn head_hit(s: usize, ret: i32) -> (Vec<i32>, i32, bool) {
        let mut sol = vec![0u8; 48 * 0x200];
        sol[s * 0x200 + 0x179] = 40;
        sol[s * 0x200 + 0x17A] = s as u8;
        let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
        w.soldiers = sol.as_mut_ptr();
        w.day = 3;
        let mut log = Log { rolls: vec![], ret };
        let h = Ja1Host { ctx: &mut log as *mut Log as *mut c_void, random: Some(rnd), call: Some(ops), host_ops: !0 };
        let wp: *mut Ja1World = &mut *w;
        crate::perks::concussion_set(&[]);
        let d = Ai { w: wp, h: &h, s }.hit_location(5500, 10, 0);
        (log.rolls, d, crate::perks::concussed(40, 3))
    }

    /// Mod ammo_types (Insert #16361 part 2): (damage that passes, condition of the armour after) for a hit of 40 on a
    /// helmet that stops 11 (height 5500), a vest that stops 10 (3000), no armour (head and torso) and the legs.
    #[test]
    fn armour_and_the_type_of_a_round() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let hit = |height: i32, worn: bool, damage: i32, round: u8| {
            let mut sol = vec![0u8; 48 * 0x200];
            let mut ab = vec![0u8; ABSORB_LEN];
            let mut put = |o: usize, v: i16| ab[o..o + 2].copy_from_slice(&v.to_le_bytes());
            (put(0x1E + 2 * 0x2D, 11), put(2 + 2 * 0x2D, 100)); // helmet 0x2D: stops 11
            (put(2 * 0x33, 10), put(2 * 0x33 - 10, 100)); // vest 0x33: stops 10
            let r = &mut sol[0x28 * 0x200..];
            if worn {
                (r[0x18], r[0x1A], r[0x3C], r[0x3E]) = (0x2D, 100, 0x33, 100);
            }
            (r[0x183], r[0x18B], r[0x18C], r[0x18D], r[0x17A]) = (90, 50, 50, 50, 0x28);
            let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
            (w.soldiers, w.absorb) = (sol.as_mut_ptr(), ab.as_ptr());
            let mut log = Log { rolls: vec![], ret: 0 };
            let h = Ja1Host { ctx: &mut log as *mut Log as *mut c_void, random: Some(rnd), call: Some(ops), host_ops: !0 };
            let d = Ai { w: &mut *w, h: &h, s: 0x28 }.hit_location(height, damage, round);
            (d, sol[0x28 * 0x200 + 0x1A], sol[0x28 * 0x200 + 0x3E], log.rolls)
        };
        let [n, ap, hp] = [0, crate::ammo::AP, crate::ammo::HP];
        let got = |h, worn, r| { let x = hit(h, worn, 40, r); (x.0, x.1, x.2) };
        assert_eq!([n, ap, hp].map(|r| got(5500, true, r)), [(29, 95, 100), (34, 97, 100), (18, 89, 100)], "helmet");
        assert_eq!([n, ap, hp].map(|r| got(3000, true, r)), [(30, 100, 95), (35, 100, 98), (20, 100, 90)], "vest");
        for h in [5500, 3000, 1000] {
            assert_eq!(hit(h, false, 40, ap), hit(h, false, 40, n), "height {h}, no armour");
            assert_eq!(hit(h, false, 40, hp), hit(h, false, 40, n), "height {h}, no armour");
        }
        assert_eq!(hit(3000, true, 15, hp).0, 0, "armour never stops more than the damage");
        // take_damage hands the type on (op HIT_LOCATION is a library call here, see `search.rs`)
        assert_eq!(hit(3000, true, 40, 0).3, hit(3000, true, 40, ap).3, "the same random draws");
    }

    /// Insert #14780: mod off = the retail random() stream (the r roll, the wisdom roll); mod on adds one roll of
    /// 100 after the wisdom roll for a merc only; a roll under 2 x 15 = 30 % concusses, 99 does not.
    #[test]
    fn concussion_roll_after_wisdom_roll() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let off = head_hit(2, 0);
        crate::perks::merc_perks_set(true);
        let on = head_hit(2, 0);
        let miss = head_hit(2, 99);
        let enemy = head_hit(10, 0);
        crate::perks::merc_perks_set(false);
        assert_eq!(off, (vec![100, 15], 15, false));
        assert_eq!(on, (vec![100, 15, 100], 15, true));
        assert_eq!((miss.0.len(), miss.2), (3, false));
        assert_eq!(enemy, (vec![100, 15], 15, false));
    }
}
