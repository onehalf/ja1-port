//! Morning duties (docs/spec/strategic.md "Morning duties"; C interface in docs/spec/port_api.md "Strategic
//! entry points"): `ja1_morning_duties`. A child module of `ai`; host op 281 `practice` and the host random go
//! through `Ai`. Bytes are unsigned unless stated; sums are i32 with wrap-around; divisions truncate toward 0.
use super::damage::{get16, get8, put16, put8};
use super::{Ai, Ja1Host, Ja1World, REC};

const SOLDIERS_LEN: usize = 48 * REC;
const ITEM: i64 = 12;
const PRACTICE: i32 = 281;

// soldier record offsets (defs/types.toml "soldier").
const SLOT: usize = 0x17A;
const DUTY: usize = 0x17E;
const IN_CUR_SECTOR: usize = 0x182;
const HP: usize = 0x183;
const HP_MAX: usize = 0x184;
const B188: usize = 0x188;
const AGILITY: usize = 0x18B;
const DEXTERITY: usize = 0x18C;
const WISDOM: usize = 0x18D;
const MEDICAL: usize = 0x18E;
const MECHANICAL: usize = 0x190;
const MARKSMANSHIP: usize = 0x191;
const EXPLOSIVES: usize = 0x18F;
const LEVEL: usize = 0x192;
const TRAIN_WHAT: usize = 0x199;
const HEALED: usize = 0x19A;

struct Ctx {
    w: *mut Ja1World,
    ai: Option<Ai>,
}

impl Ctx {
    fn sol(&self) -> *mut u8 {
        unsafe { (*self.w).soldiers }
    }
    fn rd(&self, abs: i64) -> u8 {
        get8(self.sol(), SOLDIERS_LEN, abs)
    }
    fn wr(&self, abs: i64, v: u8) {
        put8(self.sol(), SOLDIERS_LEN, abs, v)
    }
    fn s(&self, k: i32, off: usize) -> u8 {
        self.rd(k as i64 * REC as i64 + off as i64)
    }
    fn si(&self, k: i32, off: usize) -> i32 {
        self.s(k, off) as i8 as i32
    }
    fn sput(&self, k: i32, off: usize, v: u8) {
        self.wr(k as i64 * REC as i64 + off as i64, v)
    }
    /// Offset of place i of soldier k.
    fn pl(k: i32, i: usize) -> i64 {
        k as i64 * REC as i64 + i as i64 * ITEM
    }
    fn random(&self, n: i32) -> i32 {
        self.ai.as_ref().map_or(0, |a| a.random(n))
    }
    fn practice(&self, k: i32, stat: i32, amount: i32, flag: i32) {
        if let Some(a) = &self.ai {
            a.call(PRACTICE, &[k, stat, amount as i16 as i32, flag]);
        }
    }
    fn itype(&self, t: u8, off: i64) -> u8 {
        get8(unsafe { (*self.w).item_types }, crate::perks::item_types_len(), t as i64 * 12 + off)
    }

    fn need(&self, k: i32) -> i32 {
        self.si(k, HP_MAX).wrapping_sub(self.si(k, HP).wrapping_add(self.s(k, HEALED) as i32))
    }
    fn healed_inc(&self, k: i32) {
        self.sput(k, HEALED, self.s(k, HEALED).wrapping_add(1));
    }

    fn weight(t: u8) -> i32 {
        match t {
            0x49 => 1,
            0x4A => 2,
            _ => 0,
        }
    }

    fn med_points(&self, k: i32) -> i32 {
        let mut sum = 0i32;
        for i in 0..12 {
            let b = Self::pl(k, i);
            let m = Self::weight(self.rd(b));
            if m == 0 {
                continue;
            }
            let n = self.rd(b + 1) as i8 as i32;
            for j in 0..n.max(0) {
                let cond = if j == 0 { self.rd(b + 2) } else { self.rd(b + 7 + j as i64) } as i8 as i32;
                sum = sum.wrapping_add(cond.wrapping_mul(m));
            }
        }
        sum
    }

    fn budget(&self, k: i32) -> i32 {
        let med = self.med_points(k);
        let t = (100i32.wrapping_sub(self.si(k, DEXTERITY))).wrapping_mul(20) / 100;
        let cap = (self.si(k, WISDOM).wrapping_sub(t).wrapping_mul(self.si(k, MEDICAL)) / 100).wrapping_mul(2);
        med.min(cap)
    }

    /// Doctor duty of merc k: the medical supply points used.
    fn doctor(&self, k: i32) -> i32 {
        // Mod merc_perks (Insert #15515 part 1, Lazarus Rank II): Needle heals 3/2 of the points for the same
        // supplies; (n, d) = (1, 1) for any other merc and with the mod off.
        let (n, d) = crate::perks::lazarus_aid_scale(k as usize, self.s(k, 0x179), self.s(k, LEVEL));
        let healed = self.doctor_heal(k, n, d);
        if n == d { healed } else { (healed * d + n - 1) / n }
    }

    /// Doctor duty of merc k: the health points healed (budget x n / d).
    fn doctor_heal(&self, k: i32, n: i32, d: i32) -> i32 {
        let mut a = self.budget(k);
        if a == 0 {
            return 0;
        }
        if a > 0 {
            a = a * n / d;
        }
        let mut own = 0i32;
        if a < 0 && self.si(k, HP_MAX) < self.si(k, HP) {
            // Need never reaches 0 (healed is a byte): the original runs about 2^32 rounds.
            self.stop_point();
            return 0;
        }
        while self.need(k) != 0 && a != 0 {
            a = a.wrapping_sub(1);
            own += 1;
            self.healed_inc(k);
        }
        if own != 0 {
            self.practice(k, 5, own / 3, 0);
        }
        if a == 0 {
            return own;
        }
        let me = self.s(k, SLOT) as i32;
        let patients: Vec<i32> =
            (0..8).filter(|&j| j != me && matches!(self.s(j, DUTY), 3 | 4)).collect();
        if patients.is_empty() {
            return own;
        }
        let per = a / patients.len() as i32;
        let mut done = 0i32;
        for &p in &patients {
            let mut n = 0i32;
            while a != 0 && self.need(p) != 0 && n < per {
                a = a.wrapping_sub(1);
                done += 1;
                n += 1;
                self.healed_inc(p);
            }
        }
        if a != 0 {
            for &p in &patients {
                if a != 0 && self.need(p) != 0 {
                    a = a.wrapping_sub(1);
                    done += 1;
                    self.healed_inc(p);
                }
            }
        }
        if done != 0 {
            self.practice(k, 5, done / 3, 0);
        }
        own + done
    }

    fn use_supplies(&self, k: i32, used: i32, total: i32) {
        let mut used = used.min(total);
        for i in 0..12 {
            let b = Self::pl(k, i);
            let m = Self::weight(self.rd(b));
            if m == 0 {
                continue;
            }
            let n = self.rd(b + 1) as i8 as i32;
            let mut c = n - 1;
            while c >= 0 {
                if c == 0 {
                    let v = self.rd(b + 2) as i8 as i32;
                    if v.wrapping_mul(m) <= used {
                        (0..ITEM).for_each(|x| self.wr(b + x, 0));
                        used = used.wrapping_sub(v.wrapping_mul(m));
                    } else {
                        self.wr(b + 2, v.wrapping_sub(used / m) as u8);
                        used = 0;
                    }
                } else {
                    let o = b + 7 + c as i64;
                    let v = self.rd(o) as i8 as i32;
                    if v.wrapping_mul(m) <= used {
                        self.wr(b + 1, self.rd(b + 1).wrapping_sub(1));
                        used = used.wrapping_sub(v.wrapping_mul(m));
                        self.wr(o, 0);
                    } else {
                        self.wr(o, v.wrapping_sub(used / m) as u8);
                        used = 0;
                    }
                }
                c -= 1;
            }
        }
    }

    /// A loop that the original runs about 2^32 times (strategic.md "Repair"): host call 47, the step stops.
    fn stop_point(&self) {
        if let Some(ai) = &self.ai {
            ai.call(47, &[]);
        }
    }

    fn repair(&self, k: i32) {
        let mech = self.si(k, MECHANICAL);
        let dex = self.si(k, DEXTERITY);
        let lvl = self.si(k, LEVEL);
        let v = mech
            .wrapping_mul(dex)
            .wrapping_add(lvl.wrapping_sub(1).wrapping_mul(5))
            .wrapping_mul(3)
            / 200;
        let b0 = Self::pl(k, 0);
        let t = if self.rd(b0) == 0x4B { self.rd(b0 + 2) as i8 as i32 } else { 0 };
        let mut p = t.wrapping_mul(v) / 100;
        // Mod merc_perks (#76 Insert #14891): Speck repairs x 3 / 2 from Rank II (Insert
        // #17216), after the tool kit factor.
        if crate::perks::steady_alone(self.si(k, 0x179) as u8, self.si(k, 0x19C) as u8, lvl as u8) {
            p = p * crate::perks::HANDS_REPAIR.0 / crate::perks::HANDS_REPAIR.1;
        }
        // Mod merc_perks (Insert #17197 part 2): Sparky's Roach Motel, x 1.5 / 1.75 / 2 (the team counts, not the sector).
        if self.s(k, 0x179) == crate::perks::SPARKY {
            p = crate::perks::motel_repair(crate::perks::SPARKY, crate::perks::motel_rank(|j, o| self.s(j as i32, o)), p);
        }
        if p == 0 {
            return;
        }
        let mut done = 0i32;
        // Fix the Unfixable Rank III: Boss's repair goes to condition 110 (own and team places), never past it.
        let top = crate::perks::repair_top(self.s(k, 0x179), lvl as u8);
        if !self.fix_places(k, k, &mut p, &mut done, top) {
            return self.stop_point();
        }
        // Mod merc_perks, Boss's Fix the Unfixable (Insert #15515 part 4, design #109 c15387): the points left go to
        // the places of the other team mercs, team order, same place order and steps.
        let boss = crate::perks::team_repair(self.s(k, 0x179));
        if boss {
            for j in (0..8).filter(|&j| j != k && self.si(j, HP) > 0) {
                if !self.fix_places(k, j, &mut p, &mut done, top) {
                    return self.stop_point();
                }
            }
        }
        if done == 0 {
            return;
        }
        self.practice(k, 7, done, 0);
        // Fix the Unfixable: Boss's tool kit does not wear (step 4 skipped, no random drawn).
        if boss {
            return;
        }
        let r = self.random(100);
        if r < done && self.rd(b0 + 2) as i8 as i32 > 10 {
            let x = self.random(done / 15 + 1);
            let c = self.rd(b0 + 2).wrapping_sub(x.wrapping_add(1) as u8);
            self.wr(b0 + 2, c);
            if (c as i8) < 0 {
                (0..ITEM).for_each(|j| self.wr(b0 + j, 0));
            }
        }
    }

    /// Repair steps 2a..2c of soldier k on places 1, 7..11 of soldier j with the points p (strategic.md "Repair"); false = a
    /// stop point (n and p both negative). `top` = the condition the main item goes to: 100 (1.13b) or Boss's
    /// Rank III 110; with the mod on a condition already past `top` stays as it is (no wrap past 127).
    fn fix_places(&self, k: i32, j: i32, p: &mut i32, done: &mut i32, top: i32) -> bool {
        for i in [1usize, 7, 8, 9, 10, 11] {
            let b = Self::pl(j, i);
            let ty = self.rd(b);
            if self.itype(ty, 9) == 0 {
                continue;
            }
            let q = self.rd(b + 1) as i8 as i32;
            let (points, cond, jam) = (*done, self.rd(b + 2) as i8 as i32, q < 0 && *p >= 2);
            if q < 0 && *p >= 2 {
                self.wr(b + 1, q.wrapping_neg() as u8);
                *done += 2;
                *p -= 2;
            }
            let mut n = top - self.rd(b + 2) as i8 as i32;
            if n < 0 && *p < 0 {
                return false;
            }
            // Rank III items above 100 exist only with the mod on: then no merc's repair wraps them (1.13b adds points
            // past 127, strategic.md "Repair"). Mod off: the 1.13b loop.
            if n < 0 && crate::perks::merc_perks_on() {
                n = 0;
            }
            while n != 0 && *p != 0 {
                n -= 1;
                *done += 1;
                *p -= 1;
                self.wr(b + 2, self.rd(b + 2).wrapping_add(1));
            }
            if self.itype(ty, 6) > 1 && self.rd(b + 1) as i8 as i32 > 1 {
                let last = self.rd(b + 1) as i8 as i32 - 2;
                for c in 0..=last {
                    let o = b + 8 + c as i64;
                    let mut n = 100 - self.rd(o) as i8 as i32;
                    if n < 0 && *p < 0 {
                        return false;
                    }
                    while n != 0 && *p != 0 {
                        self.wr(o, self.rd(o).wrapping_add(1));
                        n -= 1;
                        *done += 1;
                        *p -= 1;
                    }
                }
            }
            if *done != points {
                crate::trace::roll(crate::trace::Roll::Repair {
                    by: k as u8, to: j as u8, item: crate::guns::shown(ty, self.rd(b + 8)),
                    cond: (cond, self.rd(b + 2) as i8 as i32), points: *done - points, jam,
                });
            }
        }
        true
    }

    fn train(&self, k: i32) {
        let amt = |f: usize, m: i32| (100 - self.si(k, f)).wrapping_mul(m);
        match self.s(k, TRAIN_WHAT) {
            0 => {
                self.practice(k, 1, amt(HP_MAX, 4), 1);
                self.practice(k, 2, amt(AGILITY, 4), 1);
                self.practice(k, 3, amt(DEXTERITY, 4), 1);
            }
            1 => self.practice(k, 5, amt(MEDICAL, 12), 1),
            3 => self.practice(k, 7, amt(MECHANICAL, 12), 1),
            4 => self.practice(k, 8, amt(MARKSMANSHIP, 12), 1),
            // 1.13b: the explosives practice count comes from the experience level (#2 row 14). Fan fix F02 (#70;
            // changelog 1.15z "Fixed Explosives training's erroneous use of ExpLevel value", found by DarzaR;
            // 1.15m 0x4B614: +0x192 -> +0x18F) takes it from the explosives skill.
            2 => self.practice(k, 6, amt(if crate::fanfix::on(2) { EXPLOSIVES } else { LEVEL }, 12), 1),
            _ => {}
        }
    }

    /// Mod merc_perks (Insert #15515 part 8): Beth's Eager Student, Watch and Learn. After her day ON DUTY (duty 0, in
    /// the team) each of MED, MRK and DEX in which a teammate ON DUTY (duty 0, in the team, alive) has WATCH_GAP more
    /// gets TRAIN practice (flag 1), half at Rank I (perks::watch_learn).
    fn watch_and_learn(&self, k: i32) {
        let p = self.s(k, 0x179);
        if !crate::perks::merc_perks_on() || p != crate::perks::BETH || self.s(k, IN_CUR_SECTOR) == 0 {
            return;
        }
        for (stat, off, m) in crate::perks::WATCH_STATS {
            let teacher = (0..8).filter(|&j| {
                j != k && self.s(j, IN_CUR_SECTOR) != 0 && self.s(j, DUTY) == 0 && self.si(j, HP) > 0
            }).map(|j| self.si(j, off)).max();
            let n = crate::perks::watch_learn(p, self.s(k, LEVEL), self.si(k, off), teacher, m);
            if n > 0 {
                self.practice(k, stat, n, 1);
            }
        }
    }

    /// Mod merc_perks (Insert #15515 part 8): Beth's Eager Student, downside Benched. After her day on REST duty her
    /// positive progress in AGI..MRK goes to 0 (perks::benched); the stat changes run later in the morning.
    fn bench(&self, k: i32) {
        let row = self.s(k, SLOT) as i64;
        if !crate::perks::merc_perks_on() || row > 7 {
            return;
        }
        let (prog, len) = (unsafe { (*self.w).stat_progress }, 8 * 0x12);
        let mut v = [0i16; 9];
        for (i, x) in v.iter_mut().enumerate() {
            *x = get16(prog, len, row * 0x12 + 2 * i as i64) as i16;
        }
        if crate::perks::benched(self.s(k, 0x179), self.s(k, DUTY), &mut v) {
            for (i, x) in v.iter().enumerate() {
                put16(prog, len, row * 0x12 + 2 * i as i64, *x as u16);
            }
        }
    }

    fn morning(&self) {
        for k in 0..8 {
            let d = self.si(k, HP_MAX) - self.si(k, HP);
            if d == 0 || !matches!(self.s(k, DUTY), 1 | 4) {
                continue;
            }
            let n = (self.si(k, HP_MAX) / 10) as u8 as i32;
            if n == 0 {
                continue;
            }
            let a = self.random(n);
            let a = a.wrapping_add(1);
            let b = self.random(n);
            let mut r = a.wrapping_add(b).wrapping_add(1) as u8;
            if r as i32 > d {
                r = d as u8;
            }
            self.sput(k, HEALED, self.s(k, HEALED).wrapping_add(r));
        }
        for k in 0..8 {
            match self.s(k, DUTY) {
                0 | 7 => {
                    self.practice(k, 1, 100 - self.si(k, HP_MAX), 0);
                    if self.s(k, DUTY) == 0 {
                        self.watch_and_learn(k);
                    }
                }
                1 => self.bench(k),
                2 => self.train(k),
                3 => {
                    let total = self.med_points(k);
                    let used = self.doctor(k);
                    self.use_supplies(k, used, total);
                }
                5 => self.repair(k),
                _ => {}
            }
            if self.s(k, IN_CUR_SECTOR) != 0 && self.s(k, B188) == 0 && self.si(k, HP) >= 15 {
                self.practice(k, 9, 0x19, 0);
            }
        }
    }
}

// SPEC GAP: a null world or soldier buffer does nothing. A null host skips the host calls (random gives 0).
#[no_mangle]
pub extern "C" fn ja1_morning_duties(w: *mut Ja1World, h: *const Ja1Host) {
    if w.is_null() || unsafe { (*w).soldiers.is_null() } {
        return;
    }
    let c = Ctx { w, ai: Ai::new(w, h, 0) };
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| c.morning()));
}
