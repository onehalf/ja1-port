//! The inventory screen (docs/spec/inventory.md; C interface in docs/spec/port_api.md "Inventory screen entry
//! point"): `ja1_inventory_screen`. A child module of `ai`: every op goes through `Ai::call` (the host_ops rule;
//! spend_ap 31 and reserve_ap 58 are library ops). World data is read again after every host call; the only
//! value kept across calls is the screen's armour value (a local of the loop, not world data).
//! Every poll ("poll", "wait up") is op 221 inv_poll; when it returns 1 the screen returns 1 at once.
use super::{op, Ai, Ja1Host, Ja1World, ITEM_TYPES, NO_SLOT, REC, SLOTS, TILES};

const INV_POLL: i32 = 221;
const KEY_PRESSED: i32 = 222;
const GET_KEY: i32 = 223;
const MOUSE_SHOW: i32 = 224;
const CURSOR_PIC: i32 = 225;
const CURSOR_PIC2: i32 = 226;
const INV_CLICK: i32 = 227;
const INV_BEGIN: i32 = 228;
const INV_END: i32 = 229;
const ITEM_VALUE: i32 = 230;
const ITEM_INFO: i32 = 231;
const INV_BODY: i32 = 232;
const TIP_ITEM: i32 = 233;
const TIP_MERC: i32 = 234;
const DROP_ANSWER: i32 = 235;
const TEXT_TOGGLE: i32 = 236;
const INV_EXTRA: i32 = 237;
const DRAW_SLOT: i32 = 238;
const VESTMAP: i32 = 239;
const REST: i32 = 241;
const INV_SELECT: i32 = 242;
const INV_LEAVE_MERC: i32 = 243;
const INV_MOVED: i32 = 244;
const INV_VEST_BEGIN: i32 = 245;
const INV_VEST_END: i32 = 246;
const MINE_SPOTTED: i32 = 247;
const DISARM: i32 = 248;
const PICK_UP: i32 = 249;
const INV_PUT_ITEM: i32 = 250;
const MERGE_PROMPT: i32 = 251;
const MERGE_QUOTE: i32 = 252;
const MERGE_YES_NO: i32 = 253;

// inv_extra sounds / texts (port_api.md op 237)
const SND_EMPTY: i32 = 1;
const SND_HMM: i32 = 2;
const SND_HUH: i32 = 3;
const SND_NOROOM: i32 = 4;
const TXT_NONE: i32 = 0;
const TXT_EMPTY: i32 = 1;
const TXT_DRANK: i32 = 2;
const TXT_OK: i32 = 3;
const TXT_NOROOM: i32 = 4;
// message texts (op 125)
const MSG_PUT_DOWN: i32 = 7;
const MSG_ONE_DRINK: i32 = 8;
const MSG_ONE_KIT: i32 = 9;
const MSG_VEST_NOT_EMPTY: i32 = 10;

// soldier record offsets (defs/types.toml struct.soldier; inventory.md)
const S_ITEMS: usize = 0x000;
const S_VEST: usize = 0x048; // entry 6 type
const S_B4: usize = 0x0B4;
const S_D0: usize = 0x0D0;
const S_TILE: usize = 0x114;
const S_130: usize = 0x130;
const S_SLOT: usize = 0x17A;
const S_PROFILE: usize = 0x179;
const S_HP: usize = 0x183;
const S_ENERGY: usize = 0x18A;
const S_DEX: usize = 0x18C;
const S_EXPLOSIVES: usize = 0x18F;
const S_MECHANICAL: usize = 0x190;
const S_LEVEL: usize = 0x192;
const S_AP_LEFT: usize = 0x1A5;
const S_CAMO: usize = 0x1B1;

/// Camouflage days of one kit: 3, 2 in a Go Ahead game (#70 row 51, extra X09; 1.15m 0x49275 / 0x53E23:
/// `mov bl,2; call 0x54A70; adc [s+0x1B1], bl`, the carry = save byte 21286 < 2).
fn camo_days() -> u8 {
    if crate::fanfix::go_ahead() {
        2
    } else {
        3
    }
}
const S_OUT: usize = 0x1BB;
const S_SKILL_BONUS: usize = 0x1D0;
const S_1D5: usize = 0x1D5;
const S_AP_RESERVE: usize = 0x1E2;

const SECTOR_ROWS: usize = 60;
const SECTOR_ROW: usize = 0xB1;
const WEAPONS: usize = 256;
const MERGE_ROWS: usize = 82;

/// inventory.md "Merge kinds" kind 1 (MergeApply 0x4A4DC, EDX at the roll compare 0x4A577): the success chance from
/// the signed stat bytes mechanical S[0x190] and dexterity S[0x18C]: mech - (100 - dex) / 2 (rounds toward zero). The
/// merge works when random(100) < chance; a fail costs the items up to random(100) - chance condition.
pub fn merge_chance(mech: i32, dex: i32) -> i32 {
    mech - (100 - dex) / 2
}

/// #86 action_chance: the merge kind of the newest merge ask (the table row's kind byte; -1 = no ask yet) and the
/// kind 1 chance of its soldier at that moment. Front-end state only: no world byte, not saved.
pub static MERGE_PREVIEW_KIND: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
/// See `MERGE_PREVIEW_KIND`.
pub static MERGE_PREVIEW_CHANCE: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

/// #86 slice 3: the raw kind 3 condition base of the newest merge ask (((h + x) / 2 + h * x / 100) / 2 + explosives,
/// before the roll; the merge sets condition = clamp(base - random(100), 10, 100)).
pub static MERGE_PREVIEW_BASE: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

/// The item row (guns::shown) of entry 0 at the newest merge ask: the question box draws our gun, not its base gun.
pub static MERGE_PREVIEW_GUN: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// The kind 3 (explosive merge) condition: ((h + x) / 2 + h * x / 100) / 2 + explosives - roll, clamped 10..100
/// (MergeApply 0x4A757..0x4A7AC; h = entry 0 condition, x = swap condition, all divisions round toward zero).
pub fn merge_cond_base(h: i32, x: i32, expl: i32) -> i32 {
    ((h + x) / 2 + h * x / 100) / 2 + expl
}

/// The condition kind 3 writes for a base and a roll (0..99).
pub fn merge_cond(base: i32, roll: i32) -> i32 {
    (base - roll).clamp(10, 100)
}

/// The kind 3 condition base (raw) of the newest merge ask; the range shown is merge_cond(base, 99)..merge_cond(base, 0).
#[no_mangle]
pub extern "C" fn ja1_merge_preview_base() -> i32 {
    MERGE_PREVIEW_BASE.load(std::sync::atomic::Ordering::Relaxed)
}

/// The merge kind of the newest merge ask (-1 = none).
#[no_mangle]
pub extern "C" fn ja1_merge_preview_kind() -> i32 {
    MERGE_PREVIEW_KIND.load(std::sync::atomic::Ordering::Relaxed)
}

/// The kind 1 chance (raw, may be below 0 or above 100) of the newest merge ask.
#[no_mangle]
pub extern "C" fn ja1_merge_preview_chance() -> i32 {
    MERGE_PREVIEW_CHANCE.load(std::sync::atomic::Ordering::Relaxed)
}

const MONEY: u8 = 0x6F;

/// op 221 said stop: the screen returns 1 at once.
struct Stop;
type R<T> = Result<T, Stop>;

/// How one poll of the loop ends.
#[derive(PartialEq)]
enum Flow {
    Next,
    Leave,
}

/// An item entry: the cursor, the swap item, or entry `e` of soldier `s` (bytes at +12 e of the record).
#[derive(Clone, Copy)]
enum Loc {
    Cursor,
    Swap,
    Sol(usize, usize),
}

struct Inv {
    w: *mut Ja1World,
    h: *const Ja1Host,
    a: Ai,
}

fn in_rect(x: i32, y: i32, x1: i32, y1: i32, x2: i32, y2: i32) -> bool {
    x1 <= x && x <= x2 && y1 <= y && y <= y2
}

fn rd(p: *const u8, len: usize, i: usize) -> u8 {
    if p.is_null() || i >= len {
        0
    } else {
        unsafe { p.add(i).read() }
    }
}
fn wr(p: *mut u8, len: usize, i: usize, v: u8) {
    if !p.is_null() && i < len {
        unsafe { p.add(i).write(v) }
    }
}

impl Inv {
    // ---- host ----
    fn call(&self, opc: i32, args: &[i32]) -> u32 {
        self.a.call(opc, args)
    }
    fn random(&self, n: i32) -> i32 {
        self.a.random(n)
    }
    fn wd(&self) -> &mut Ja1World {
        unsafe { &mut *self.w }
    }
    /// One poll (op 221); then shift / ctrl from the keyboard flags.
    fn poll(&self) -> R<()> {
        self.poll_raw()?;
        let w = self.wd();
        w.key_shift = (w.key_flags & 3 != 0) as u8;
        w.key_ctrl = (w.key_flags & 0x104 != 0) as u8;
        Ok(())
    }
    /// One poll (op 221) that leaves shift / ctrl alone (the polls inside a wait).
    fn poll_raw(&self) -> R<()> {
        if self.call(INV_POLL, &[]) == 1 {
            return Err(Stop);
        }
        Ok(())
    }
    /// Poll at least once, then again while the mouse button `bit` is down.
    fn wait_btn(&self, bit: u8) -> R<()> {
        loop {
            self.poll_raw()?;
            if self.wd().mouse_buttons & bit == 0 {
                return Ok(());
            }
        }
    }
    fn wait_up(&self) -> R<()> {
        self.wait_btn(1)
    }
    fn mouse(&self) -> (i32, i32) {
        let w = self.wd();
        (w.mouse_x, w.mouse_y)
    }

    // ---- soldier records ----
    fn sb(&self, s: usize, off: usize) -> u8 {
        if s >= SLOTS || off >= REC {
            return 0;
        }
        rd(self.wd().soldiers, SLOTS * REC, s * REC + off)
    }
    fn ss(&self, s: usize, off: usize) -> i32 {
        self.sb(s, off) as i8 as i32
    }
    fn sw(&self, s: usize, off: usize, v: u8) {
        if s >= SLOTS || off >= REC {
            return;
        }
        wr(self.wd().soldiers, SLOTS * REC, s * REC + off, v)
    }
    /// Extra X10 fixed_perks (Insert #14269 todo 2): entry `p` (0 = main hand, 1 = second hand) of merc `s` is held
    /// by his relentless lock: true after his DAY 8 refusal (the same quote as a refused walk); the caller does
    /// nothing else.
    fn hand_refused(&self, s: usize, p: usize) -> bool {
        if p > 1 || s >= 8 || !crate::perks::lock_rule_mod() {
            return false;
        }
        let so: Vec<u8> = (0..SLOTS * REC).map(|i| self.sb(i / REC, i % REC)).collect();
        crate::ai::perk_sight_refresh(self.w, self.h); // Insert #15215: own sight, checked now
        if !crate::ai::perk_hands_locked(&so, s) {
            return false;
        }
        self.call(op::MERC_MESSAGE, &[s as i32, 8, 0x40, 0, 1]);
        true
    }
    fn tile_of(&self, s: usize) -> i32 {
        (self.sb(s, S_TILE) as u16 | (self.sb(s, S_TILE + 1) as u16) << 8) as i16 as i32
    }

    // ---- item entries ----
    fn gb(&self, l: Loc, i: usize) -> u8 {
        match l {
            Loc::Cursor => rd(self.wd().inv_cursor, 12, i),
            Loc::Swap => rd(self.wd().inv_swap, 12, i),
            Loc::Sol(s, e) => self.sb(s, S_ITEMS + 12 * e + i),
        }
    }
    fn pb(&self, l: Loc, i: usize, v: u8) {
        match l {
            Loc::Cursor => wr(self.wd().inv_cursor, 12, i, v),
            Loc::Swap => wr(self.wd().inv_swap, 12, i, v),
            Loc::Sol(s, e) => self.sw(s, S_ITEMS + 12 * e + i, v),
        }
    }
    /// Like pb, but the byte index may be negative (before the entry, inside the soldier record).
    fn pb_signed(&self, l: Loc, i: i32, v: u8) {
        match l {
            Loc::Sol(s, e) => {
                let o = (S_ITEMS + 12 * e) as i32 + i;
                if o >= 0 {
                    self.sw(s, o as usize, v);
                }
            }
            _ => {
                if i >= 0 {
                    self.pb(l, i as usize, v);
                }
            }
        }
    }
    /// MsgVestNotEmpty 0x4A7BC with DL = 0 (1.15m silent cave 0x19A1E): AL = the merc's slot byte +0x17A, the
    /// record comes from the slot table 0x100958 (not the caller's record); slot >= 0x40 = empty, else entries
    /// 7..11 of that record all hold no item.
    fn vest_pockets_empty(&self, s: usize) -> bool {
        let slot = self.sb(s, S_SLOT) as usize;
        slot >= 0x40 || (7..12).all(|k| self.typ(Loc::Sol(slot, k)) == 0)
    }

    /// The type that the item box and the merge question show for `l` (guns.rs `shown`).
    fn shown(&self, l: Loc) -> u8 {
        crate::guns::shown(self.gb(l, 0), self.gb(l, 8))
    }
    /// A gun of ours (guns.rs `of`): the merge table of 1.13b makes no other gun from it.
    fn own_gun(&self, l: Loc) -> bool {
        crate::guns::of(self.gb(l, 0), self.gb(l, 8)).is_some()
    }
    fn typ(&self, l: Loc) -> u8 {
        self.gb(l, 0)
    }
    fn count(&self, l: Loc) -> i32 {
        self.gb(l, 1) as i8 as i32
    }
    fn cond(&self, l: Loc) -> i32 {
        self.gb(l, 2) as i8 as i32
    }
    fn get12(&self, l: Loc) -> [u8; 12] {
        let mut b = [0u8; 12];
        for (i, v) in b.iter_mut().enumerate() {
            *v = self.gb(l, i);
        }
        b
    }
    fn put12(&self, l: Loc, b: &[u8; 12]) {
        for (i, v) in b.iter().enumerate() {
            self.pb(l, i, *v);
        }
    }
    fn copy(&self, dst: Loc, src: Loc) {
        let b = self.get12(src);
        self.put12(dst, &b);
    }
    fn clear(&self, l: Loc) {
        self.put12(l, &[0u8; 12]);
    }
    /// Exchange: cursor = entry, entry = swap.
    fn exchange(&self, e: Loc) {
        self.copy(Loc::Cursor, e);
        self.copy(e, Loc::Swap);
    }

    // ---- tables ----
    fn item_type(&self, t: u8, i: usize) -> u8 {
        rd(self.wd().item_types, crate::perks::item_types_len(), t as usize * 12 + i)
    }
    fn max_stack(&self, t: u8) -> u8 {
        self.item_type(t, 6)
    }
    fn stacks(&self, t: u8) -> bool {
        self.max_stack(t) > 1
    }
    fn clip(&self, t: u8) -> u8 {
        self.item_type(t, 5)
    }
    fn ammo_of(&self, t: u8) -> u8 {
        rd(self.wd().weapons, WEAPONS * 6, 6 * t as usize + 1)
    }
    /// The base type of gun entry `e` after the box on the cursor (one unit) goes into it; None = it does not fit.
    fn box_fits(&self, e: Loc) -> Option<u8> {
        let (gt, c) = (self.typ(e), Loc::Cursor);
        if !(1..=14).contains(&gt) || self.count(c) != 1 {
            return None;
        }
        if self.gb(e, 1) != 0 {
            // Mod ammo_types: a box of another type changes the type of a gun with rounds.
            let fits = self.gb(e, 1) as i8 > 0 && self.ammo_of(gt) == self.typ(c);
            return (fits && crate::ammo::changes(gt, self.gb(e, 9), &self.get12(c))).then_some(gt);
        }
        crate::guns::bases(gt, self.gb(e, 8)).find(|&b| self.ammo_of(b) == self.typ(c))
    }
    /// The box sets the base type (only a Python changes it) and the rounds. The cursor is empty after it, but mod
    /// ammo_types loads the rounds of that type that are stored with the gun first: then the box stays.
    fn load_box(&self, e: Loc, base: u8) {
        if base != self.typ(e) {
            self.pb(e, 0, base);
        }
        let box_ = self.get12(Loc::Cursor);
        let mut b = self.gun_bytes(e);
        let stored = crate::ammo::load(&mut b, self.gb(e, 1), box_[0], crate::ammo::next(&box_));
        self.pb(e, 1, stored.unwrap_or(self.clip(base)));
        if crate::ammo::ammo_types_on() {
            self.set_gun_bytes(e, b);
        }
        if stored.is_none() {
            self.clear(Loc::Cursor);
        }
    }
    /// Bytes +9..+11 of entry `e`: mod ammo_types keeps the type of the rounds in a gun and its number there.
    fn gun_bytes(&self, e: Loc) -> [u8; 3] {
        [9, 10, 11].map(|o| self.gb(e, o))
    }
    fn set_gun_bytes(&self, e: Loc, b: [u8; 3]) {
        (0..3).for_each(|k| self.pb(e, 9 + k, b[k]));
    }
    /// Mod ammo_types: the type that stack `e` loads next stays marked when boxes join it. None = nothing to keep.
    fn marked(&self, e: Loc) -> Option<u8> {
        (crate::ammo::ammo_types_on() && crate::ammo::is_box(self.typ(e)) && self.count(e) > 0)
            .then(|| crate::ammo::next(&self.get12(e)))
    }
    fn mark_again(&self, e: Loc, kind: Option<u8>) {
        if let Some(k) = kind {
            let mut stack = self.get12(e);
            crate::ammo::mark(&mut stack, k);
            self.put12(e, &stack);
        }
    }
    fn give(&self, i: usize) -> u8 {
        rd(self.wd().inv_give, 2, i)
    }
    fn set_give(&self, i: usize, v: u8) {
        wr(self.wd().inv_give, 2, i, v)
    }
    fn set_picked(&self, s: usize, v: u8) {
        wr(self.wd().inv_picked, 8, s, v)
    }
    fn picked(&self, s: usize) -> u8 {
        rd(self.wd().inv_picked, 8, s)
    }
    fn rect(&self, p: *const u8, k: usize) -> (i32, i32) {
        let g = |i: usize| (rd(p, 64, i) as u16 | (rd(p, 64, i + 1) as u16) << 8) as i16 as i32;
        (g(4 * k), g(4 * k + 2))
    }
    fn tile_ground(&self, t: i32) -> u8 {
        if !(0..TILES as i32).contains(&t) {
            return 0;
        }
        rd(self.wd().tiles, TILES * 8, t as usize * 8 + 6)
    }
    /// Byte i of ground entry g; entries g of 200 or more read past the 200 entries (`shared::ground_byte`).
    fn ground(&self, g: u8, i: usize) -> u8 {
        super::shared::ground_byte(self.w, g as usize * 12 + i)
    }
    fn set_ground(&self, g: u8, i: usize, v: u8) {
        super::shared::ground_byte_put(self.w, g as usize * 12 + i, v)
    }
    fn mine_count_down(&self) {
        let c = self.wd().cur_sector as usize;
        if c >= SECTOR_ROWS {
            return;
        }
        let p = self.wd().sectors;
        let i = c * SECTOR_ROW + 0xAF;
        let v = rd(p, SECTOR_ROWS * SECTOR_ROW, i);
        wr(p, SECTOR_ROWS * SECTOR_ROW, i, v.wrapping_sub(1));
    }

    // ---- front-end ----
    fn show(&self) {
        self.call(MOUSE_SHOW, &[]);
    }
    fn hide(&self) {
        self.call(op::MOUSE_OFF, &[]);
    }
    fn click(&self) {
        self.call(INV_CLICK, &[]);
    }
    fn cursor_pic(&self) {
        let t = self.typ(Loc::Cursor) as i32;
        self.call(CURSOR_PIC, &[t]);
    }
    fn cursor_pic2(&self) {
        let t = self.typ(Loc::Cursor) as i32;
        self.call(CURSOR_PIC2, &[t]);
    }
    fn message(&self, t: i32) {
        self.call(op::MESSAGE, &[t]);
    }
    fn extra(&self, snd: i32, txt: i32) {
        self.call(INV_EXTRA, &[snd, txt]);
    }
    fn body(&self, s: usize) -> i32 {
        self.call(INV_BODY, &[s as i32]) as i32
    }
    fn draw_slot(&self, s: usize, p: usize) {
        self.call(DRAW_SLOT, &[s as i32, p as i32]);
    }
    fn slot_redraw(&self, s: usize) {
        self.call(op::PORTRAIT_REFRESH, &[s as i32, 1]);
    }
    fn spend_ap(&self, s: usize, ap: i32, fatigue: i32) {
        self.call(op::SPEND_AP, &[s as i32, ap, fatigue]);
    }
    fn stat_practice(&self, s: usize, stat: i32, amount: i32) {
        self.call(op::STAT_PRACTICE, &[s as i32, stat, amount, 0]);
    }
    fn put_item(&self, tile: i32, l: Loc) {
        let b = self.get12(l);
        let d = |k: usize| u32::from_le_bytes([b[4 * k], b[4 * k + 1], b[4 * k + 2], b[4 * k + 3]]) as i32;
        self.call(INV_PUT_ITEM, &[tile, d(0), d(1), d(2), 2, 0, 0, 0]);
    }
    /// `e` = the entry of the item (mod ammo_types: the box tells the type of the rounds), 0 for an attachment.
    fn item_info(&self, s: usize, e: [u8; 12], t: u8, count: i32, v: i32, info: i32) -> u32 {
        crate::ammo::show(e);
        let v = crate::ammo::whole(t, v);
        let prof = self.sb(s, S_PROFILE) as i32;
        self.call(ITEM_INFO, &[prof, t as i32, count, v, 1, 1, info])
    }
    fn armour_rating(&self, s: usize) -> i32 {
        self.a.armour(s)
    }

    // ---- rules ----
    /// Not enough AP (flag 99: the check applies to any merc): true = refused (the merc says so).
    fn refused(&self, s: usize, c: i32) -> bool {
        if self.wd().combat != 0 && self.ss(s, S_AP_LEFT) + self.ss(s, S_AP_RESERVE) < c {
            self.call(op::MERC_TEXT, &[s as i32, 1, 1200]);
            return true;
        }
        false
    }
    fn missing(&self, s: usize, k: usize) -> bool {
        let need = match k {
            7 | 8 => 0x32,
            9 => 0x33,
            10 => 0x34,
            11 => 0x35,
            _ => return false,
        };
        self.sb(s, S_SLOT) < 8 && self.sb(s, S_VEST) < need
    }
    /// The skill bonus (+0x1D0) of S.
    fn skill_bonus(&self, s: usize) {
        if crate::fanfix::on(75) {
            // #70 F75: 1.15m UseInventoryItem? 0x54040 / 0x54CAF jump to `call ArmorBonus?` 0x5409E / 0x54D09 in place of
            // this inline copy and SetViewPose? 0x2B6A0 (op INV_LEAVE_MERC): view range +0x19E and skill bonus together.
            let it = |k: usize, o: usize| self.sb(s, 12 * k + o);
            let (view, bonus) = crate::sector::armour_bonus_115m(self.sb(s, S_LEVEL), it(3, 0), it(3, 2), it(4, 0), it(4, 2));
            self.sw(s, 0x19E, view);
            self.sw(s, S_SKILL_BONUS, bonus);
        } else {
            self.sw(s, S_SKILL_BONUS, (self.ss(s, S_LEVEL) > 3) as u8);
            let ear = Loc::Sol(s, 4);
            if self.typ(ear) == 0x2B {
                let v = self.ss(s, S_SKILL_BONUS) + 5 - (100 - self.cond(ear)) / 20;
                self.sw(s, S_SKILL_BONUS, v as u8);
            }
        }
        // Mod merc_perks (Insert #15515 part 11): Ears' Big Ears adds +3 / +5 / +7 by rank on top.
        let ears = crate::perks::big_ears(self.sb(s, S_PROFILE), self.sb(s, S_LEVEL));
        if ears > 0 {
            self.sw(s, S_SKILL_BONUS, self.sb(s, S_SKILL_BONUS).wrapping_add(ears));
        }
    }
    /// Gave an item (slot n): GaveItem? 0x53958.
    fn gave(&self, n: usize) {
        let b = self.give(1);
        if b == NO_SLOT {
            return;
        }
        let a = self.give(0);
        if n as u8 != a && n as u8 != b {
            for k in [b as usize, n] {
                if self.ss(k, S_HP) >= 15 {
                    self.spend_ap(k, 6, 20);
                    self.set_picked(k, 1);
                    self.slot_redraw(k);
                }
            }
            let b = self.give(1);
            self.set_give(0, b);
            self.set_give(1, NO_SLOT);
        } else {
            if n as u8 == a {
                self.set_give(0, NO_SLOT);
            }
            self.set_give(1, NO_SLOT);
        }
    }
    /// Stack join (dst, src).
    fn stack_join(&self, dst: Loc, src: Loc) {
        let (n, kind) = (self.count(src), self.marked(dst));
        for i in 0..n.max(0) as usize {
            let c = if i == 0 { self.gb(src, 2) } else { self.gb(src, 7 + i) };
            let dc = self.count(dst);
            if i == 0 && dc == 0 {
                self.pb(dst, 2, c);
            } else {
                self.pb_signed(dst, 7 + dc, c);
            }
            self.pb(dst, 1, (dc + 1) as u8);
        }
        self.mark_again(dst, kind);
    }
    /// inventory.md "No room" (entry, cursor): the entry is full = inv_extra("noroom.8", "No Room"); else units go from
    /// the end of the cursor's stack to the end of the entry's stack until the entry is full.
    fn no_room(&self, dst: Loc, src: Loc) {
        let n = self.max_stack(self.typ(dst)) as i32 - self.count(dst);
        if n < 1 {
            self.extra(SND_NOROOM, TXT_NOROOM);
            return;
        }
        let kind = self.marked(dst);
        for _ in 0..n {
            let sc = self.count(src);
            let si = 6 + sc;
            let b = if (0..12).contains(&si) { self.gb(src, si as usize) } else { 0 };
            if (0..12).contains(&si) {
                self.pb(src, si as usize, 0);
            }
            self.pb(src, 1, (sc - 1) as u8);
            let dc = self.count(dst) + 1;
            self.pb(dst, 1, dc as u8);
            // a soldier entry: offsets outside the 12 bytes reach the next entries (as the original)
            self.pb_signed(dst, 6 + dc, b);
        }
        self.mark_again(dst, kind);
    }
    /// Take one (entry).
    fn take_one(&self, e: Loc) {
        let c = self.count(e);
        if c <= 0 {
            return;
        }
        if !self.stacks(self.typ(e)) || c == 1 {
            self.clear(e);
            return;
        }
        self.pb(e, 2, self.gb(e, 8));
        for k in 1..(c - 1).max(1) as usize {
            self.pb(e, 7 + k, self.gb(e, 8 + k));
        }
        self.pb(e, (6 + c) as usize, 0);
        self.pb(e, 1, (c - 1) as u8);
    }
    /// Unstack (ctrl): true when it acted.
    fn unstack(&self, e: Loc) -> bool {
        let c = self.count(e);
        if self.max_stack(self.typ(e)) == 1 || c == 99 || c < 2 {
            return false;
        }
        let mut stack = self.get12(e);
        if crate::ammo::mark_next(&mut stack) {
            self.put12(e, &stack); // mod ammo_types: the next type of a mixed stack
            return true;
        }
        let first = self.gb(e, 2);
        self.take_one(e);
        let c = self.count(e) + 1;
        self.pb(e, 1, c as u8);
        self.pb(e, (6 + c).max(0) as usize, first);
        true
    }

    /// May it go (X = the swap item onto place p of S): 1 go on, 0 not allowed, -1 cancelled.
    fn may_go(&self, s: usize, p: usize) -> i32 {
        self.may_go_x(s, p, Loc::Swap)
    }
    /// May it go with item X (the bottom strip asks with the cursor item itself).
    fn may_go_x(&self, s: usize, p: usize, x: Loc) -> i32 {
        let t = self.typ(x);
        if t == 0 {
            return 1;
        }
        if (0x31..=0x35).contains(&t) {
            return match p {
                6 => 1,
                0 | 1 => {
                    let o = self.wd().vest_owner;
                    if o >= NO_SLOT {
                        return 1;
                    }
                    if (7..12).all(|k| self.typ(Loc::Sol(o as usize, k)) == 0) {
                        1
                    } else {
                        self.message(MSG_VEST_NOT_EMPTY);
                        0
                    }
                }
                _ => 0,
            };
        }
        let r = |ok: bool| ok as i32;
        match p {
            2 => r((0x23..=0x26).contains(&t)),
            3 => r((0x27..=0x28).contains(&t) && !(t == 0x27 && self.count(x) >= 2)),
            4 => r((0x2A..=0x2B).contains(&t)),
            5 => r((0x2D..=0x30).contains(&t)),
            6 => 0,
            12 => self.may_merge(s),
            _ => 1,
        }
    }
    /// May it go, p = 12: onto the item in entry 0.
    fn may_merge(&self, s: usize) -> i32 {
        let x = Loc::Swap;
        let hl = Loc::Sol(s, 0);
        let xt = self.typ(x);
        let ht = self.typ(hl);
        if self.gb(x, 3) != 0
            || (self.stacks(xt) && self.count(x) >= 2)
            || (self.stacks(ht) && self.count(hl) >= 2)
        {
            return 0;
        }
        // Insert #16340 part 3 (mod gun_kit): the kit goes on a gun alone, without a question; answer 2 = it is used up and
        // the attachment of the gun stays.
        if crate::guns::gun_kit_on() {
            if crate::guns::is_kit(xt, self.gb(x, 8)) {
                let Some((n, c)) = crate::guns::kit_on_gun(ht, self.gb(hl, 1), self.gb(hl, 2), self.wd().combat != 0) else { return 0 };
                crate::trace::roll(crate::trace::Roll::GunKit {
                    by: s as u8, item: crate::guns::shown(ht, self.gb(hl, 8)), cond: (self.gb(hl, 2) as i8 as i32, c as i8 as i32), jam: (self.gb(hl, 1) as i8) < 0,
                });
                self.pb(hl, 1, n);
                self.pb(hl, 2, c);
                return 2;
            }
            if crate::guns::is_kit(ht, self.gb(hl, 8)) {
                return 0;
            }
        }
        let fit = crate::guns::fit(xt, ht, self.gb(hl, 8));
        match fit {
            crate::guns::Fit::On => return 1,
            crate::guns::Fit::No => return 0,
            _ => {}
        }
        let tab = self.wd().attach;
        // Insert #16297 part 3: a Python takes what one of its two base types takes; every other item has one type.
        let find = |ht: u8| (0..MERGE_ROWS).find(|&k| rd(tab, MERGE_ROWS * 4, 4 * k) == xt && rd(tab, MERGE_ROWS * 4, 4 * k + 1) == ht);
        // Insert #16340 part 2: steel on a gun of ours or on the Shotgun is the gun merge (kind 1) and changes the mark.
        let steel = if let crate::guns::Fit::Steel(m) = fit { Some(m) } else { None };
        let (result, kind) = if steel.is_some() {
            (ht, 1)
        } else {
            let Some(k) = crate::guns::bases(ht, self.gb(hl, 8)).find_map(find) else { return 0 };
            (rd(tab, MERGE_ROWS * 4, 4 * k + 2), rd(tab, MERGE_ROWS * 4, 4 * k + 3))
        };
        // Insert #16242 part 3: no item changes an Uzi (or another gun of ours) into another gun.
        if steel.is_none() && result != 0 && (self.own_gun(hl) || self.own_gun(x)) {
            return 0;
        }
        if result == 0 {
            return 1;
        }
        // #86 action_chance (Insert #14343 slice 2): the preview of this ask for the front-end's box (no world byte).
        MERGE_PREVIEW_KIND.store(kind as i32, std::sync::atomic::Ordering::Relaxed);
        MERGE_PREVIEW_CHANCE.store(merge_chance(self.ss(s, S_MECHANICAL), self.ss(s, S_DEX)), std::sync::atomic::Ordering::Relaxed);
        MERGE_PREVIEW_BASE.store(merge_cond_base(self.cond(hl), self.cond(x), self.ss(s, S_EXPLOSIVES)), std::sync::atomic::Ordering::Relaxed);
        MERGE_PREVIEW_GUN.store(crate::guns::shown(ht, self.gb(hl, 8)), std::sync::atomic::Ordering::Relaxed);
        if self.call(MERGE_PROMPT, &[xt as i32, ht as i32]) != 1 {
            return -1;
        }
        let r = self.merge(s, kind);
        if r < 2 {
            return r;
        }
        self.pb(hl, 0, result);
        if let Some(m) = steel {
            self.pb(hl, 8, m);
        }
        if self.clip(result) == 99 {
            self.pb(hl, 1, 99);
        }
        r
    }
    /// The merge by kind (X = swap, H = entry 0 of S).
    fn merge(&self, s: usize, kind: u8) -> i32 {
        let x = Loc::Swap;
        let hl = Loc::Sol(s, 0);
        match kind {
            0 => {
                self.stat_practice(s, 4, 2);
                3
            }
            1 => {
                let skill = merge_chance(self.ss(s, S_MECHANICAL), self.ss(s, S_DEX));
                let roll = self.random(100);
                if roll < skill {
                    self.stat_practice(s, 7, 10);
                    return 2;
                }
                let u = self.random(3);
                let d = roll - skill;
                let lose = |l: Loc, n: i32| self.pb(l, 2, (self.cond(l) - n) as u8);
                match u {
                    0 => {
                        lose(hl, d / 2);
                        lose(x, d / 2);
                    }
                    1 => lose(hl, d),
                    2 => lose(x, d),
                    _ => {}
                }
                for l in [x, hl] {
                    if self.cond(l) <= 0 {
                        self.pb(l, 0, 0);
                        self.pb(l, 1, 0);
                        self.pb(l, 2, 0);
                        if crate::guns::stale_mark(self.gb(l, 8)) {
                            self.pb(l, 8, 0); // the place must not turn a later gun into one of ours
                        }
                        if let Some(b) = crate::ammo::cleared(self.gun_bytes(l)) {
                            self.set_gun_bytes(l, b);
                        }
                    }
                }
                self.hide();
                self.call(CURSOR_PIC, &[0]);
                self.call(INV_VEST_BEGIN, &[0, 0x34, 0x25]);
                self.show();
                self.wd().voice_test = 1;
                let prof = self.sb(s, S_PROFILE) as i32;
                self.call(MERGE_QUOTE, &[prof]);
                self.call(MERGE_YES_NO, &[s as i32]);
                self.call(INV_VEST_END, &[0x25]);
                self.stat_practice(s, 7, 5);
                1
            }
            2 => {
                let _ = self.random(100);
                self.stat_practice(s, 7, 10);
                2
            }
            3 => {
                let skill = self.ss(s, S_EXPLOSIVES);
                let roll = self.random(100);
                self.stat_practice(s, 6, 10);
                let v = merge_cond(merge_cond_base(self.cond(hl), self.cond(x), skill), roll);
                self.pb(hl, 2, v as u8);
                2
            }
            4 => {
                let h = self.cond(hl);
                let xc = self.cond(x);
                if h + xc <= 100 {
                    self.pb(hl, 2, (h + xc) as u8);
                    self.pb(x, 2, 0);
                } else {
                    let rest = h + xc - 100;
                    self.pb(x, 2, rest as u8);
                    self.pb(hl, 2, 100);
                    let ht = self.typ(hl);
                    self.pb(hl, 3, ht);
                    self.pb(hl, 4, if self.stacks(ht) { 1 } else { 99 });
                    self.pb(hl, 5, rest as u8);
                }
                4
            }
            _ => 0,
        }
    }

    // ---- the screen ----
    fn run(&self, slot: usize, redraw: bool) -> R<i32> {
        let mut s = slot;
        let mut redraw = redraw;
        // Start.
        self.set_give(0, NO_SLOT);
        self.set_give(1, NO_SLOT);
        for k in 0..8 {
            self.set_picked(k, 0);
        }
        self.show();
        let mut armour = self.armour_rating(s);
        for i in 0..6 {
            self.pb(Loc::Swap, i, 0);
        }
        self.call(INV_BEGIN, &[0]);
        loop {
            if self.frame(&mut s, &mut redraw, &mut armour)? == Flow::Leave {
                break;
            }
        }
        // After the loop.
        self.skill_bonus(s);
        if !crate::fanfix::on(75) {
            self.call(INV_LEAVE_MERC, &[s as i32]);
        }
        self.call(INV_END, &[]);
        Ok(0)
    }

    /// One pass of the loop (steps 1..5).
    fn frame(&self, s: &mut usize, redraw: &mut bool, armour: &mut i32) -> R<Flow> {
        // 1.
        if *redraw {
            let c = Loc::Cursor;
            let v = if self.typ(c) == MONEY {
                self.call(ITEM_VALUE, &[-1, 0]) as u16 as i32
            } else {
                self.cond(c)
            };
            if self.item_info(*s, self.get12(c), self.shown(c), self.count(c), v, 0) != 0 {
                *armour = self.body(*s);
            }
            *redraw = false;
        }
        // 2.
        self.poll()?;
        // 3.
        if self.call(KEY_PRESSED, &[]) != 0 {
            let mut k = self.call(GET_KEY, &[]) as u8;
            if k == 0 {
                self.call(GET_KEY, &[]);
            } else {
                if k.is_ascii_lowercase() {
                    k -= 0x20;
                }
                if k == 0x1B {
                    if self.typ(Loc::Cursor) == 0 {
                        return Ok(Flow::Leave);
                    }
                    self.message(MSG_PUT_DOWN);
                } else if k == b'T' {
                    self.call(TEXT_TOGGLE, &[]);
                }
            }
        }
        let btn = self.wd().mouse_buttons;
        // 4.
        if btn & 1 == 0 {
            if btn & 2 != 0 {
                return self.right_click(*s, armour);
            }
            let (x, y) = self.mouse();
            if in_rect(x, y, 72, 31, 100, 55) {
                let n = self.wd().selected as i32 + 1;
                self.call(TIP_MERC, &[n]);
            } else {
                let t = self.wd().tip_item as i32;
                self.call(TIP_ITEM, &[t]);
            }
            return Ok(Flow::Next);
        }
        // 5.
        // Fan fix F72 (#70 row 31 part, 1.15m UseInventoryItem? 0x53C5E / 0x53DD6): the click sound and the cursor
        // type test come first, the AP check only for a drink / camouflage kit; a refusal ends the click (0x53DAB:
        // WaitLeftUp) where 1.13b goes on to the next rectangle. So a wrong item gives no "not enough AP" text.
        let fan = crate::fanfix::on(72);
        let (x, y) = self.mouse();
        if in_rect(x, y, 108, 62, 156, 86) && fan {
            self.click();
            let t = self.typ(Loc::Cursor);
            if (t == 0x41 || t == 0x4F) && !self.refused(*s, 5) {
                self.drink_item(*s, t);
            }
            self.wait_up()?;
            return Ok(Flow::Next);
        }
        if in_rect(x, y, 108, 62, 156, 86) && !self.refused(*s, 5) {
            self.drink(*s);
            self.wait_up()?;
            return Ok(Flow::Next);
        }
        let (x, y) = self.mouse();
        if in_rect(x, y, 112, 82, 150, 118) && fan {
            self.click();
            if self.typ(Loc::Cursor) == 0x47 && !self.refused(*s, 10) {
                self.camouflage_item(*s, armour);
            }
            self.wait_up()?;
            return Ok(Flow::Next);
        }
        if in_rect(x, y, 112, 82, 150, 118) && !self.refused(*s, 10) {
            self.camouflage(*s, armour);
            self.wait_up()?;
            return Ok(Flow::Next);
        }
        let (x, y) = self.mouse();
        if in_rect(x, y, 70, 28, 102, 56) {
            self.click();
            if self.typ(Loc::Cursor) == 0 {
                self.wait_up()?;
                self.wd().tip_item = 0;
                self.hide();
                self.wd().face_left = 1;
                return Ok(Flow::Leave);
            }
            self.message(MSG_PUT_DOWN);
            self.wait_up()?;
            return Ok(Flow::Next);
        }
        let (x, _) = self.mouse();
        if !(48..=271).contains(&x) {
            return self.merc_slot_click(s, armour);
        }
        self.item_click(*s, armour)
    }

    /// Step 4, right button down.
    fn right_click(&self, s: usize, armour: &mut i32) -> R<Flow> {
        let (x, y) = self.mouse();
        let rects = self.wd().item_rects;
        let hit = (0..13).find(|&k| {
            let (rx, ry) = self.rect(rects, k);
            in_rect(x, y, rx, ry, rx + 41, ry + 15)
        });
        if let Some(p) = hit {
            self.click();
            let e0 = Loc::Sol(s, 0);
            let (e, t, n, v) = if p == 12 {
                let t = self.gb(e0, 3);
                let c = self.gb(e0, 5) as i8 as i32;
                ([0; 12], t, self.gb(e0, 4) as i8 as i32, if t == MONEY { c * 10 } else { c })
            } else {
                let e = Loc::Sol(s, p);
                let v = self.call(ITEM_VALUE, &[s as i32, p as i32]) as u16 as i32;
                let v = if v == 0 { self.cond(e) } else { v };
                (self.get12(e), self.shown(e), self.count(e), v)
            };
            if self.item_info(s, e, t, n, v, 1) == 1 {
                *armour = self.body(s);
            }
            self.wait_btn(2)?;
        }
        self.wait_btn(2)?;
        let w = self.wd();
        if w.mouse_y.wrapping_add(w.panel_dy) > 181 {
            if self.typ(Loc::Cursor) != 0 {
                self.wd().cursor_drop = 1;
                let a = self.call(DROP_ANSWER, &[1, 190, 318, 197]) as i32;
                self.wd().drop_answer = a;
            }
            return Ok(Flow::Leave);
        }
        Ok(Flow::Next)
    }

    fn drink(&self, s: usize) {
        self.click();
        let c = Loc::Cursor;
        let t = self.typ(c);
        if t != 0x41 && t != 0x4F {
            return;
        }
        self.drink_item(s, t);
    }

    /// `drink` from the item count test on (0x53C91): the cursor holds type `t` (0x41 or 0x4F).
    fn drink_item(&self, s: usize, t: u8) {
        let c = Loc::Cursor;
        if t == 0x41 && self.count(c) != 1 {
            self.message(MSG_ONE_DRINK);
        } else {
            self.click();
            let cv = self.cond(c);
            let n = if cv > 20 {
                20
            } else if t == 0x4F {
                cv
            } else {
                cv - 1
            };
            if n <= 1 {
                self.extra(SND_EMPTY, TXT_EMPTY);
            } else {
                self.spend_ap(s, 5, 0);
                self.slot_redraw(s);
                let amount = (100 - self.ss(s, S_ENERGY)) * n;
                self.call(REST, &[s as i32, amount, 1]);
                self.call(op::RESERVE_AP, &[s as i32]);
                self.extra(SND_HMM, TXT_DRANK);
                let v = self.cond(c) - n;
                self.pb(c, 2, v as u8);
            }
            if self.cond(c) <= 0 {
                if t == 0x4F {
                    self.call(op::DELAY, &[1000]);
                }
                self.clear(c);
                self.extra(SND_EMPTY, TXT_EMPTY);
            }
        }
        self.cursor_pic2();
    }

    fn camouflage(&self, s: usize, armour: &mut i32) {
        self.click();
        let c = Loc::Cursor;
        if self.typ(c) != 0x47 {
            return;
        }
        self.camouflage_item(s, armour);
    }

    /// `camouflage` from the item count test on (0x53E00): the cursor holds a camouflage kit.
    fn camouflage_item(&self, s: usize, armour: &mut i32) {
        let c = Loc::Cursor;
        if self.count(c) != 1 {
            self.message(MSG_ONE_KIT);
        } else {
            self.click();
            self.sw(s, S_CAMO, self.sb(s, S_CAMO).wrapping_add(camo_days()));
            self.spend_ap(s, 10, 0);
            self.slot_redraw(s);
            *armour = self.body(s);
            self.extra(SND_HMM, TXT_OK);
            let v = self.cond(c) - 20;
            self.pb(c, 2, v as u8);
            if self.cond(c) <= 0 {
                self.clear(c);
                self.extra(SND_EMPTY, TXT_EMPTY);
            }
        }
        self.cursor_pic2();
    }

    fn merc_slot_click(&self, s: &mut usize, armour: &mut i32) -> R<Flow> {
        let (x, y) = self.mouse();
        let rects = self.wd().slot_rects;
        let hit = (0..8).find(|&k| {
            let (rx, ry) = self.rect(rects, k);
            in_rect(x, y, rx, ry, rx + 47, ry + 41)
        });
        let Some(k) = hit else {
            self.wait_up()?;
            return Ok(Flow::Next);
        };
        let cur = *s;
        if self.sb(k, S_OUT) != 0 || k == cur || (self.ss(k, S_HP) < 15 && self.ss(cur, S_HP) < 15) {
            if k != cur {
                self.wait_up()?;
                return Ok(Flow::Next);
            }
            if self.typ(Loc::Cursor) != 0 {
                self.message(MSG_PUT_DOWN);
                self.wait_up()?;
                return Ok(Flow::Next);
            }
            self.wait_up()?;
            return Ok(Flow::Leave);
        }
        if self.typ(Loc::Cursor) != 0 && k as u8 != self.give(0) {
            if self.ss(cur, S_HP) >= 15 && self.refused(cur, 6) {
                self.wait_up()?;
                return Ok(Flow::Next);
            }
            if self.ss(k, S_HP) >= 15 && self.refused(k, 6) {
                self.wait_up()?;
                return Ok(Flow::Next);
            }
        }
        if self.call(INV_SELECT, &[k as i32, 0, 0]) == 0 {
            self.wait_up()?;
            return Ok(Flow::Next);
        }
        if self.typ(Loc::Cursor) != 0 && self.give(1) == NO_SLOT {
            self.set_give(1, cur as u8);
        }
        self.skill_bonus(cur);
        if !crate::fanfix::on(75) {
            self.call(INV_LEAVE_MERC, &[cur as i32]);
        }
        *s = k;
        *armour = self.body(k);
        self.wait_up()?;
        Ok(Flow::Next)
    }

    fn item_click(&self, s: usize, armour: &mut i32) -> R<Flow> {
        let (x, y) = self.mouse();
        let rects = self.wd().item_rects;
        let mut hit = (0..14).find(|&k| {
            let (rx, ry) = self.rect(rects, k);
            in_rect(x, y, rx - 4, ry - 4, rx + 45, ry + 19)
        });
        if let Some(p) = hit {
            if self.wd().key_ctrl != 0 {
                // Port fix P02 (#71, #2 row 10): rects 12 / 13 (attachment, ground) hold no item entry; the original
                // unstacks soldier bytes +0x90 / +0x9C there. With P02 the click is still used, nothing moves.
                if !(crate::fanfix::port_on(2) && p >= 12) && !self.hand_refused(s, p) && self.unstack(Loc::Sol(s, p)) {
                    self.hide();
                    self.draw_slot(s, p);
                    self.show();
                }
                hit = None;
            }
        }
        let Some(p) = hit else {
            self.wait_up()?;
            return Ok(Flow::Next);
        };
        if p == 13 {
            return if self.typ(Loc::Cursor) == 0 { self.pick_up(s, armour) } else { self.put_down(s, armour) };
        }
        let c = Loc::Cursor;
        if self.hand_refused(s, p) {
            self.wait_up()?;
            return Ok(Flow::Next);
        }
        // Reload.
        if p < 12 {
            let e = Loc::Sol(s, p);
            if let Some(gt) = self.box_fits(e) {
                if self.gb(e, 1) != 0 {
                    if self.refused(s, crate::ammo::CHANGE_AP) {
                        self.wait_up()?;
                        return Ok(Flow::Next);
                    }
                    self.spend_ap(s, crate::ammo::CHANGE_AP, 0);
                }
                self.load_box(e, gt);
                if self.ss(s, S_1D5) > 0 {
                    self.stat_practice(s, 3, 1);
                }
                self.call(op::SFX, &[if gt < 8 { 15 } else { 14 }, 0x2B11, 50, 1]);
                self.hide();
                self.draw_slot(s, p);
                if p == 0 {
                    self.draw_slot(s, 12);
                }
                self.cursor_pic();
                self.show();
                if self.wd().opt_step_text != 0 {
                    self.call(op::MERC_TEXT, &[s as i32, 2, 800]);
                }
                self.wait_up()?;
                return Ok(Flow::Next);
            }
        }
        self.copy(Loc::Swap, c);
        let ans = self.may_go(s, p);
        if ans == -1 {
            self.wait_up()?;
            return Ok(Flow::Next);
        }
        if ans == 0 {
            self.extra(SND_HUH, TXT_NONE);
            self.wait_up()?;
            return Ok(Flow::Next);
        }
        for (i, b) in 2000i32.to_le_bytes().iter().enumerate() {
            self.sw(s, S_B4 + i, *b);
        }
        self.sw(s, S_D0, 0x41);
        self.sw(s, S_D0 + 1, 0x0C);
        if crate::fanfix::on(72) {
            // #70 F72 (row 31 part): 1.15m 0x5436D `dec eax; or [esi+0x130], al`: place 0 (the hand) marks 0xFF, the
            // mark the 1.15m InvScreenRun? merc loop reads (negative = hand changed); places 1..12 OR p - 1.
            let v = self.sb(s, S_130) | (p as i32 - 1) as u8;
            self.sw(s, S_130, v);
        } else {
            self.sw(s, S_130, 1);
        }
        let mut skip = false;
        let ct = self.typ(c);
        if p == 6 && (0x32..=0x35).contains(&ct) {
            let o = self.wd().vest_owner;
            if o < NO_SLOT && o as usize != s {
                let own_empty = self.vest_pockets_empty(s);
                for k in 7..12 {
                    let a = Loc::Sol(s, k);
                    let b = Loc::Sol(o as usize, k);
                    let ab = self.get12(a);
                    self.copy(a, b);
                    self.put12(b, &ab);
                }
                // #70 F71: 1.15m 0x543AA -> cave 0x19A20 (silent MsgVestNotEmpty) forgets the owner when the
                // pockets that went to it were empty.
                if crate::fanfix::on(71) && own_empty {
                    self.wd().vest_owner = NO_SLOT;
                }
            } else {
                if o < NO_SLOT {
                    self.wd().vest_owner = NO_SLOT;
                }
                if self.sb(s, S_VEST) > self.typ(c) {
                    self.call(INV_VEST_BEGIN, &[0, 0x34, 0x25]);
                    self.copy(c, Loc::Sol(s, 6));
                    self.copy(Loc::Sol(s, 6), Loc::Swap);
                    for k in 7..12 {
                        if self.missing(s, k) && self.typ(Loc::Sol(s, k)) != 0 {
                            // Original 0x538FC drops occupied pockets from a vest that no longer fits.
                            let t = self.tile_of(s);
                            self.put_item(t, Loc::Sol(s, k));
                            self.clear(Loc::Sol(s, k));
                        }
                    }
                    self.call(INV_VEST_END, &[0x25]);
                    if crate::fanfix::on(72) {
                        // #70 F72 (row 31 part): 1.15m 0x54414 -> cave 0x19A45 draws the merc body again after
                        // the vest swap (DrawMercBody?; its result is not kept).
                        let _ = self.body(s);
                    }
                    self.gave(s);
                    skip = true;
                }
            }
        } else if p == 6 && !(crate::fanfix::on(71) && self.vest_pockets_empty(s)) {
            // #70 F71: 1.15m 0x5442E -> cave 0x19A20: a vest with empty pockets gets no owner (0x92E40 kept).
            self.wd().vest_owner = s as u8;
        }
        if p < 12 && !skip && !self.missing(s, p) {
            self.pocket_move(s, p);
        }
        if p == 12 && self.typ(Loc::Sol(s, 0)) != 0 {
            self.gave(s);
            let e0 = Loc::Sol(s, 0);
            self.pb(c, 0, self.gb(e0, 3));
            self.pb(c, 1, self.gb(e0, 4));
            self.pb(c, 2, self.gb(e0, 5));
            for i in [3, 4, 5, 8, 9, 10, 11] {
                self.pb(c, i, 0);
            }
            if ans == 1 {
                for i in 0..3 {
                    self.pb(e0, 3 + i, self.gb(Loc::Swap, i));
                }
            } else {
                self.extra(SND_HMM, TXT_NONE);
                if ans == 4 {
                    for i in 3..6 {
                        self.pb(e0, i, 0);
                    }
                } else {
                    for i in 0..3 {
                        self.pb(c, i, 0);
                    }
                }
            }
        }
        self.clear(Loc::Swap);
        // Redraw.
        if p == 6 {
            self.hide();
            self.draw_slot(s, 6);
            self.cursor_pic();
            self.show();
            self.call(VESTMAP, &[s as i32]);
            self.click();
        } else {
            self.hide();
            if !self.missing(s, p) {
                self.draw_slot(s, p);
                self.click();
            }
            if p == 0 || p == 12 {
                self.draw_slot(s, 0);
                self.draw_slot(s, 12);
            }
            self.cursor_pic();
            self.show();
        }
        self.call(INV_MOVED, &[s as i32, 1, 1]);
        if self.armour_rating(s) != *armour {
            *armour = self.body(s);
        }
        self.wait_up()?;
        Ok(Flow::Next)
    }

    /// Pocket move (p = 0..11).
    fn pocket_move(&self, s: usize, p: usize) {
        let c = Loc::Cursor;
        let e = Loc::Sol(s, p);
        let shift = self.wd().key_shift != 0;
        let et = self.typ(e);
        if self.typ(c) == et && self.stacks(et) && p != 3 {
            self.click();
            if shift {
                self.exchange(e);
                self.gave(s);
            } else if (self.max_stack(et) as i32) < self.count(e) + self.count(c) || p == 3 {
                if (2..=6).contains(&p) {
                    self.extra(SND_NOROOM, TXT_NOROOM);
                } else {
                    self.no_room(e, c);
                }
            } else {
                self.stack_join(e, c);
                self.clear(c);
                self.gave(s);
            }
        } else if self.count(e) <= 1 || !self.stacks(et) {
            if p == 3 && self.typ(c) == 0x27 && self.count(c) >= 2 {
                self.extra(SND_NOROOM, TXT_NOROOM);
            } else {
                self.exchange(e);
                self.gave(s);
            }
        } else if self.typ(c) == 0 {
            if shift {
                self.exchange(e);
            } else {
                self.copy(c, e);
                self.pb(c, 1, 1);
                for i in 8..12 {
                    self.pb(c, i, 0);
                }
                self.take_one(e);
            }
        } else {
            self.exchange(e);
            self.gave(s);
        }
    }

    /// Put down (p = 13, an item on the cursor).
    fn put_down(&self, s: usize, armour: &mut i32) -> R<Flow> {
        self.gave(s);
        self.set_picked(s, 1);
        self.click();
        let c = Loc::Cursor;
        if (0x32..=0x35).contains(&self.typ(c)) {
            let o = self.wd().vest_owner;
            if o < NO_SLOT {
                for k in 7..12 {
                    let t = self.tile_of(s);
                    self.put_item(t, Loc::Sol(o as usize, k));
                    self.clear(Loc::Sol(o as usize, k));
                }
            }
            self.wd().vest_owner = NO_SLOT;
        }
        let t = self.tile_of(s);
        self.put_item(t, c);
        self.clear(c);
        *armour = self.body(s);
        self.cursor_pic2();
        self.wait_up()?;
        Ok(Flow::Next)
    }

    /// Pick up (p = 13, empty cursor).
    fn pick_up(&self, s: usize, armour: &mut i32) -> R<Flow> {
        let tile = self.tile_of(s);
        let mut g = self.tile_ground(tile);
        if g != 0xFF && self.ground(g, 6) == 0xFF && (self.ground(g, 2) as i8) < 0 {
            g = 0xFF;
        }
        if self.picked(s) == 0 {
            // Mod merc_perks (Insert #15515 part 6): Jimmy's In and Out pick-up AP (1.13b 4).
            let ap = crate::perks::in_out_pickup_ap(self.sb(s, 0x179), self.sb(s, 0x192));
            if g == 0xFF || self.refused(s, ap) {
                self.wait_up()?;
                return Ok(Flow::Next);
            }
            self.spend_ap(s, ap, 0);
            self.set_picked(s, 1);
        }
        let spotted = self.call(MINE_SPOTTED, &[s as i32, tile, g as i32]) as u8 as i8;
        let mine = spotted != 0;
        // F56 (found by DarzaR): 1.15m UseInventoryItem? 0x54A4D jle: a negative MineSpotted? answer counts no mine down.
        let down = mine && (spotted > 0 || !crate::fanfix::on(56));
        let r = self.call(DISARM, &[s as i32, tile, g as i32, 0, 0]) as i32;
        if r > 0 {
            self.body(s);
            self.call(PICK_UP, &[s as i32, tile, 0]);
            if down {
                self.mine_count_down();
            }
            self.cursor_pic();
            *armour = self.body(s);
            self.wait_up()?;
            return Ok(Flow::Next);
        }
        if self.tile_ground(tile) >= 200 {
            self.mine_count_down();
            self.call(op::FOCUS, &[s as i32, 1]);
            return Ok(Flow::Leave);
        }
        *armour = self.body(s);
        if mine {
            let g = self.tile_ground(tile);
            let v = self.ground(g, 2) as i8;
            self.set_ground(g, 2, v.wrapping_neg() as u8);
        }
        self.wait_up()?;
        Ok(Flow::Next)
    }
}

/// inventory.md: the screen loop for the merc in `slot`. 0 = the player left the screen, 1 = op 221 said stop.
pub(super) fn inventory_screen(w: *mut Ja1World, h: *const Ja1Host, slot: i32, redraw: i32) -> i32 {
    // Any soldier 0..47 (cursor.md "Debug keys (level 4)": Shift + left click opens it also for an enemy).
    // SPEC GAP: a slot outside 0..47 or a null world / host / soldier buffer does nothing (0).
    let Some(a) = Ai::new(w, h, slot) else { return 0 };
    let inv = Inv { w, h, a };
    let _ = inv.h;
    match inv.run(slot as usize, redraw != 0) {
        Ok(v) => v,
        Err(Stop) => 1,
    }
}

// ---- the bottom strip (panel.md "Clicks on the bottom strip (item boxes)") ----
const INV_OPEN: i32 = 349;
const MOUSE_TO: i32 = 350;
const WAIT_UP: i32 = 351;
const WEAPON_CURSOR: i32 = 352;
/// Left edges of the 7 boxes and the item entry each box shows.
const STRIP_EDGES: [i32; 7] = [0, 49, 94, 139, 184, 229, 272];
const STRIP_ENTRY: [usize; 7] = [0, 7, 8, 9, 10, 11, 1];

impl Inv {
    /// The strip click for S (steps 1..8); `mode` = the cursor mode.
    fn strip_click(&self, s: usize, mode: i32) {
        if (self.sb(s, S_HP) as i8) < 15 || self.sb(s, 0x138) == 0 {
            return;
        }
        // Mods burst, gun_roles, more_guns: two guns of one base type are two guns (switches off = the type).
        let gun = || crate::guns::store_type(self.sb(s, 0), self.sb(s, 8));
        let gun0 = gun();
        let mut changed = false;
        let x = self.wd().mouse_x;
        let k = (0..7).rev().find(|&k| x >= STRIP_EDGES[k] - 1).map_or(-1, |k| k as i32);
        let entry = |k: i32| if k < 0 { 0 } else { STRIP_ENTRY[k as usize] };
        let buttons = self.wd().mouse_buttons;
        if buttons & 1 != 0 && self.hand_refused(s, entry(k)) {
            self.call(WAIT_UP, &[1]);
            return;
        }
        if buttons & 2 != 0 && (k == 0 || k == 6) && self.hand_refused(s, if k == 6 { 1 } else { 0 }) {
            self.call(WAIT_UP, &[2]);
            return;
        }
        if buttons & 1 != 0 {
            let p = entry(k);
            let e = Loc::Sol(s, p);
            if self.may_go_x(s, p, Loc::Cursor) != 0 && !self.missing(s, p) {
                if self.wd().key_ctrl != 0 {
                    changed = self.unstack(e);
                } else {
                    let c = self.get12(Loc::Cursor);
                    self.copy(Loc::Cursor, e);
                    self.put12(e, &c);
                    changed = true;
                }
            }
            if self.typ(Loc::Cursor) != 0 && self.wd().cursor_drop == 0 {
                self.wd().drop_answer = self.call(DROP_ANSWER, &[1, 190, 318, 197]) as i32;
                let mx = self.wd().mouse_x;
                self.wd().drop_answer = self.call(MOUSE_TO, &[mx, 191, 318]) as i32;
                self.wd().cursor_drop = 1;
                self.wd().strip_box = k as u8;
            }
            self.hide();
            self.cursor_pic();
            self.call(INV_MOVED, &[s as i32, 0, 1]);
            self.show();
            self.call(WAIT_UP, &[1]);
        } else if buttons & 2 != 0 {
            changed = true;
            let mut open = false;
            if k == 0 {
                if self.typ(Loc::Sol(s, 0)) == 0 {
                    open = true;
                } else {
                    let free = (1..7).rev().map(|j| STRIP_ENTRY[j]).find(|&e| {
                        self.typ(Loc::Sol(s, e)) == 0 && !self.missing(s, e)
                    });
                    match free {
                        Some(e) => {
                            self.copy(Loc::Sol(s, e), Loc::Sol(s, 0));
                            self.clear(Loc::Sol(s, 0));
                        }
                        None => open = true,
                    }
                }
            } else if k == 6 && self.typ(Loc::Sol(s, 1)) != 0 {
                let b = self.get12(Loc::Sol(s, 1));
                self.copy(Loc::Sol(s, 1), Loc::Sol(s, 0));
                self.put12(Loc::Sol(s, 0), &b);
            } else {
                open = true;
            }
            if open {
                self.call(INV_OPEN, &[s as i32]);
            } else {
                self.call(INV_MOVED, &[s as i32, 0, 1]);
                self.call(WAIT_UP, &[2]);
            }
        }
        if self.typ(Loc::Cursor) == 0 && self.wd().cursor_drop != 0 {
            self.wd().drop_answer = self.call(DROP_ANSWER, &[0, 0, 319, 199]) as i32;
            self.wd().cursor_drop = 0;
        }
        if mode == 2 && self.wd().cursor_drop == 0 {
            self.call(WEAPON_CURSOR, &[s as i32]);
        }
        let h = self.sb(s, 0);
        if gun() != gun0 {
            if self.sb(s, 0x177) != 0 && h != 0x4D {
                self.sw(s, 0x177, 0);
            }
            // sector_start.md Clear target
            self.sw(s, 0x1D8, 0x40);
            self.sw(s, 0x1C2, 0x40);
            self.sw(s, 0x1BE, 0);
            for off in [0xD0, 0xDC] {
                self.sw(s, off, 0x41);
                self.sw(s, off + 1, 0x0C);
            }
            self.call(op::ANIM_STEP, &[s as i32]);
        }
        if changed {
            self.call(op::RESERVE_AP, &[s as i32]);
            let slot = self.sb(s, S_SLOT) as i32;
            self.call(op::PORTRAIT_REFRESH, &[slot, 1]);
        }
    }
}

/// panel.md "Clicks on the bottom strip (item boxes)": the strip click for the merc in `slot` (mode = cursor mode).
pub(super) fn strip_click(w: *mut Ja1World, h: *const Ja1Host, slot: i32, mode: i32) {
    // SPEC GAP: a slot outside 0..47 or a null world / host does nothing.
    if !(0..SLOTS as i32).contains(&slot) {
        return;
    }
    let Some(a) = Ai::new(w, h, slot) else { return };
    Inv { w, h, a }.strip_click(slot as usize, mode);
}

/// #98 ui_revamp action bar DRINK (`kind` 0) and CAMO (`kind` 1) for the merc in `slot`, as the player does it on the
/// inventory screen: the first entry (0..11) that holds a canteen or water (0x41 / 0x4F; CAMO: a camouflage kit 0x47)
/// goes onto the item cursor, the mouth (DRINK) or body (CAMO) click runs (the AP test of 5 / 10 AP, `drink_item` /
/// `camouflage_item`: the count-1 rule, the texts, the AP, the energy or camouflage days), and what is left on the
/// cursor goes back into the same entry. The cursor bytes the call found come back at the end.
/// Answer: -1 = no such item (the button is grey), 0 = refused for AP (the merc said so), 1 = the click ran.
pub(super) fn act_item(w: *mut Ja1World, h: *const Ja1Host, slot: i32, kind: i32) -> i32 {
    if !(0..SLOTS as i32).contains(&slot) || !(0..=1).contains(&kind) {
        return -1;
    }
    let Some(a) = Ai::new(w, h, slot) else { return -1 };
    let inv = Inv { w, h, a };
    let s = slot as usize;
    let fits = |t: u8| if kind == 0 { t == 0x41 || t == 0x4F } else { t == CAMO_KIT };
    let Some(e) = (0..12).find(|&e| fits(inv.typ(Loc::Sol(s, e)))) else { return -1 };
    if inv.refused(s, if kind == 0 { 5 } else { 10 }) {
        return 0;
    }
    let held = inv.get12(Loc::Cursor);
    inv.copy(Loc::Cursor, Loc::Sol(s, e));
    inv.clear(Loc::Sol(s, e));
    inv.click();
    if kind == 0 {
        let t = inv.typ(Loc::Cursor);
        inv.drink_item(s, t);
    } else {
        let mut armour = 0;
        inv.camouflage_item(s, &mut armour);
    }
    inv.copy(Loc::Sol(s, e), Loc::Cursor);
    inv.put12(Loc::Cursor, &held);
    1
}

#[no_mangle]
pub extern "C" fn ja1_act_item(w: *mut Ja1World, h: *const Ja1Host, slot: i32, kind: i32) -> i32 {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| act_item(w, h, slot, kind))).unwrap_or(-1)
}

#[no_mangle]
pub extern "C" fn ja1_strip_click(w: *mut Ja1World, h: *const Ja1Host, slot: i32, mode: i32) {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| strip_click(w, h, slot, mode))).unwrap_or(())
}

#[no_mangle]
pub extern "C" fn ja1_inventory_screen(w: *mut Ja1World, h: *const Ja1Host, slot: i32, redraw: i32) -> i32 {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| inventory_screen(w, h, slot, redraw))).unwrap_or(0)
}

// ---- the assignment screen (strategic.md "Item moves on the item panel") ----
const ASSIGN_PANEL: i32 = 321;
const DISCARD_ASK: i32 = 322;
const STASH_TAKE_REC: i32 = 323;
const STORE_PLACE: i32 = 324;
/// Op 324 answer bit: store view 0 with no current record.
const NO_RECORD: u32 = 1 << 26;
const STORE_AGAIN: i32 = 325;
const CAMO_KIT: u8 = 0x47;

impl Inv {
    fn is_pocket_vest(t: u8) -> bool {
        (0x32..=0x35).contains(&t)
    }
    /// Store an item with the 12 bytes at `l` (strategic.md "Store an item"): true when it passed its first tests.
    fn stash(&self, l: Loc) -> bool {
        let mut b = self.get12(l);
        let r = super::pay::stash_buf(self.w, self.h, &mut b);
        self.put12(l, &b);
        r
    }
    fn count_of(&self, t: u8) -> u8 {
        rd(self.wd().stash_counts, ITEM_TYPES, t as usize)
    }

    /// One right-button press of the assignment screen (strategic.md "Right button on the item panel").
    fn assign_right(&self, s: usize) -> R<()> {
        let (x, y) = self.mouse();
        let rects = self.wd().item_rects;
        let prof = self.sb(s, S_PROFILE) as i32;
        let info = |e: [u8; 12], t: i32, n: i32, v: i32, ab: i32| {
            crate::ammo::show(e); // mod ammo_types: the type of the rounds
            let v = crate::ammo::whole(t as u8, v);
            if self.call(ITEM_INFO, &[prof, t, n, v, ab, ab, 1]) != 0 {
                self.call(ASSIGN_PANEL, &[s as i32]);
            }
        };
        let hit = (0..13).find(|&k| {
            let (rx, ry) = self.rect(rects, k);
            in_rect(x, y, rx, ry, rx + 41, ry + 15)
        });
        if let Some(p) = hit {
            self.click();
            let e = Loc::Sol(s, if p == 12 { 0 } else { p });
            let o = if p == 12 { 3 } else { 0 };
            let t = if o == 0 { self.shown(e) } else { self.gb(e, o) };
            info(if p == 12 { [0; 12] } else { self.get12(e) }, t as i32, self.gb(e, o + 1) as i8 as i32, self.gb(e, o + 2) as i8 as i32, 1);
            self.wait_btn(2)?;
            return self.wait_btn(2);
        }
        if let Some(j) = (0..4).find(|&j| in_rect(x, y, 29, 59 + 19 * j, 70, 74 + 19 * j)) {
            let v = self.call(STORE_PLACE, &[j, 1]);
            if v & NO_RECORD != 0 {
                // No current record: the original reads machine memory here (strategic.md): a stop point. Port fix
                // P05 (#2 row 19): no info box, nothing else.
                if !crate::fanfix::port_on(5) {
                    self.call(op::DIV_ZERO, &[]);
                }
            } else if v & 1 << 25 != 0 {
                let [t, q, c, _] = v.to_le_bytes();
                let mut e = [crate::guns::from_store(t).0, q, c, 0, 0, 0, 0, 0, 0, 0, 0, 0];
                e[9] = crate::ammo::store_byte([t, q, c]).unwrap_or(0);
                info(e, crate::guns::store_shown(v as u8) as i32, (v >> 8) as u8 as i8 as i32, (v >> 16) as u8 as i8 as i32, 1);
            } else if v != 0 {
                info([0; 12], crate::guns::store_shown(v as u8) as i32, 99, 20, 0);
            }
        }
        self.wait_btn(2)
    }

    /// One item press of the assignment screen.
    fn assign_press(&self, s: usize, armour: &mut i32) -> R<()> {
        let (x, y) = self.mouse();
        let c = Loc::Cursor;
        // 1. Body.
        if in_rect(x, y, 161, 48, 199, 84) {
            self.click();
            if self.typ(c) == CAMO_KIT {
                self.click();
                self.sw(s, S_CAMO, self.sb(s, S_CAMO).wrapping_add(camo_days()));
                self.call(ASSIGN_PANEL, &[s as i32]);
                self.extra(SND_HMM, TXT_NONE);
                let v = self.gb(c, 2).wrapping_sub(20);
                self.pb(c, 2, v);
                if (v as i8) < 1 {
                    self.clear(c);
                    self.extra(SND_EMPTY, TXT_NONE);
                }
                self.cursor_pic();
            }
            return self.wait_up();
        }
        // 2. Item places.
        let rects = self.wd().item_rects;
        let mut hit = (0..14).find(|&k| {
            let (rx, ry) = self.rect(rects, k);
            in_rect(x, y, rx - 4, ry - 4, rx + 45, ry + 19)
        });
        if let Some(p) = hit {
            if self.wd().key_ctrl != 0 {
                // Port fix P02 (#71, #2 row 10): rects 12 / 13 (attachment, ground) hold no item entry; the original
                // unstacks soldier bytes +0x90 / +0x9C there. With P02 the click is still used, nothing moves.
                if !(crate::fanfix::port_on(2) && p >= 12) && self.unstack(Loc::Sol(s, p)) {
                    self.hide();
                    self.draw_slot(s, p);
                    self.show();
                }
                hit = None;
            }
        }
        let mut acted = false;
        match hit {
            // 3. Discard.
            Some(13) => {
                if self.typ(c) != 0 {
                    self.click();
                    if self.call(DISCARD_ASK, &[self.typ(c) as i32]) != 0 {
                        if Self::is_pocket_vest(self.typ(c)) {
                            let o = self.wd().vest_owner;
                            if o < NO_SLOT {
                                for k in 7..12 {
                                    self.clear(Loc::Sol(o as usize, k));
                                }
                                self.wd().vest_owner = NO_SLOT;
                            }
                        }
                        self.clear(c);
                        self.cursor_pic();
                    }
                }
            }
            // 4. Places 0..12.
            Some(p) => acted = self.assign_place(s, p, armour),
            None => {}
        }
        // 5. Store.
        if !acted && in_rect(x, y, 25, 60, 72, 132) {
            if self.typ(c) != 0 {
                self.click();
                let o = self.wd().vest_owner;
                if Self::is_pocket_vest(self.typ(c)) && o < NO_SLOT {
                    for k in 7..12 {
                        self.stash(Loc::Sol(o as usize, k));
                    }
                    self.wd().vest_owner = NO_SLOT;
                }
                if self.stash(c) {
                    self.cursor_pic();
                    self.call(STORE_AGAIN, &[0]);
                }
                return self.wait_up();
            }
            if let Some(j) = (0..4).find(|&j| in_rect(x, y, 29, 59 + 19 * j, 70, 74 + 19 * j)) {
                self.click();
                let v = self.call(STORE_PLACE, &[j]);
                if v & NO_RECORD != 0 {
                    // No current record: the original reads machine memory here (strategic.md): a stop point. Port
                    // fix P05 (#2 row 19): nothing is taken (the empty cursor picture, then wait up).
                    if !crate::fanfix::port_on(5) {
                        self.call(op::DIV_ZERO, &[]);
                    }
                } else if v & 1 << 24 != 0 {
                    // A gun of ours has its own type in the store; the cursor gets the base type and the mark.
                    let (t, q, cd) = (v as u8, (v >> 8) as u8, (v >> 16) as u8);
                    let base = crate::guns::from_store(t).0;
                    if v & 1 << 25 != 0 {
                        self.pb(c, 0, base);
                        self.pb(c, 1, q);
                        self.pb(c, 2, cd);
                        if t != 0 {
                            self.take(t, q, cd, true);
                        }
                    } else if t != 0 {
                        self.pb(c, 0, base);
                        self.take(t, 0, 0, false);
                    }
                }
                self.cursor_pic();
            }
        }
        self.wait_up()
    }

    /// Take (strategic.md "Item moves on the item panel"): records out of the store onto the cursor. `t` = the store's type
    /// (guns.rs `store_type`).
    fn take(&self, t: u8, q: u8, cd: u8, exact: bool) {
        let c = Loc::Cursor;
        let (base, mark) = crate::guns::from_store(t);
        let n = if !exact && self.wd().key_shift != 0 { self.max_stack(base).min(self.count_of(base)) } else { 1 };
        let mut took = 0u8;
        for i in 0..n as usize {
            let r = self.call(STASH_TAKE_REC, &[t as i32, q as i32, cd as i32, exact as i32]);
            if r == 0 {
                break;
            }
            let (rq, rc) = ((r >> 8) as u8, r as u8);
            if i == 0 {
                self.pb(c, 1, rq);
                self.pb(c, 2, rc);
                for k in [3, 4, 5, 8, 9, 10, 11] {
                    self.pb(c, k, 0);
                }
                if mark != 0 {
                    self.pb(c, 8, mark);
                }
                if let Some(b) = crate::ammo::take_back([t, rq, rc]) {
                    self.set_gun_bytes(c, b); // mod ammo_types: the rounds of this gun
                }
            } else {
                self.pb(c, 1, self.gb(c, 1).wrapping_add(1));
                self.pb(c, 7 + i, rc);
            }
            took += 1;
        }
        if took == 0 {
            return;
        }
        let sc = self.wd().stash_counts;
        wr(sc, ITEM_TYPES, base as usize, self.count_of(base).wrapping_sub(n));
        self.call(STORE_AGAIN, &[1]);
    }

    /// Step 4 of the item press, place p = 0..12: true when it acted (the store is not tested then).
    fn assign_place(&self, s: usize, p: usize, armour: &mut i32) -> bool {
        let c = Loc::Cursor;
        if p < 12 {
            let e = Loc::Sol(s, p);
            if let Some(gt) = self.box_fits(e) {
                self.load_box(e, gt);
                self.call(op::SFX, &[if gt < 8 { 0x19 } else { 0x1A }, 0x2B11, 50, 1]);
                self.hide();
                self.draw_slot(s, p);
                if p == 0 {
                    self.draw_slot(s, 12);
                }
                self.cursor_pic();
                self.show();
                if self.wd().opt_step_text != 0 {
                    self.call(op::MERC_TEXT, &[s as i32, 2, 800]);
                }
                return true;
            }
        }
        self.copy(Loc::Swap, c);
        let a = self.may_go(s, p);
        if a == 0 {
            self.extra(SND_HUH, TXT_NONE);
        }
        if a <= 0 {
            return false;
        }
        let mut skip = false;
        if p == 6 && Self::is_pocket_vest(self.typ(c)) {
            let o = self.wd().vest_owner;
            if o < NO_SLOT && o != self.sb(s, S_SLOT) {
                let own_empty = self.vest_pockets_empty(s);
                for k in 7..12 {
                    let a = Loc::Sol(s, k);
                    let b = Loc::Sol(o as usize, k);
                    let ab = self.get12(a);
                    self.copy(a, b);
                    self.put12(b, &ab);
                }
                // #70 F71: 1.15m AssignScreen 0x49825 -> cave 0x19A1E, same rule as item_click.
                if crate::fanfix::on(71) && own_empty {
                    self.wd().vest_owner = NO_SLOT;
                }
            } else {
                if o < NO_SLOT {
                    self.wd().vest_owner = NO_SLOT;
                }
                if self.typ(c) < self.sb(s, S_VEST) {
                    self.copy(c, Loc::Sol(s, 6));
                    self.copy(Loc::Sol(s, 6), Loc::Swap);
                    for k in 7..12 {
                        if self.missing(s, k) && self.typ(Loc::Sol(s, k)) != 0 {
                            self.stash(Loc::Sol(s, k));
                        }
                    }
                    skip = true;
                    self.call(STORE_AGAIN, &[0]);
                }
            }
        } else if p == 6 && !(crate::fanfix::on(71) && self.vest_pockets_empty(s)) {
            // #70 F71: 1.15m AssignScreen 0x49891 -> cave 0x19A1E: no owner for a vest with empty pockets.
            self.wd().vest_owner = self.sb(s, S_SLOT);
        }
        if p < 12 && !skip && !self.missing(s, p) {
            self.assign_pocket_move(s, p);
        }
        if p == 12 && self.typ(Loc::Sol(s, 0)) != 0 {
            let e0 = Loc::Sol(s, 0);
            self.pb(c, 0, self.gb(e0, 3));
            self.pb(c, 1, self.gb(e0, 4));
            self.pb(c, 2, self.gb(e0, 5));
            for i in [3, 4, 5, 8, 9, 10, 11] {
                self.pb(c, i, 0);
            }
            if a == 1 {
                for i in 0..3 {
                    self.pb(e0, 3 + i, self.gb(Loc::Swap, i));
                }
            } else {
                self.extra(SND_HMM, TXT_NONE);
                if a == 4 {
                    for i in 3..6 {
                        self.pb(e0, i, 0);
                    }
                } else {
                    for i in 0..3 {
                        self.pb(c, i, 0);
                    }
                }
            }
        }
        self.clear(Loc::Swap);
        if p == 6 {
            self.hide();
            self.draw_slot(s, 6);
            self.cursor_pic();
            self.show();
            self.call(VESTMAP, &[s as i32]);
            self.click();
        } else {
            self.hide();
            if !self.missing(s, p) {
                self.draw_slot(s, p);
                self.click();
            }
            if p == 0 || p == 12 {
                self.draw_slot(s, 0);
                self.draw_slot(s, 12);
            }
            self.cursor_pic();
            self.show();
        }
        let ar = self.armour_rating(s);
        if ar != *armour {
            *armour = ar;
            self.call(ASSIGN_PANEL, &[s as i32]);
        }
        true
    }

    /// Pocket move of the assignment screen (p = 0..11).
    fn assign_pocket_move(&self, s: usize, p: usize) {
        let c = Loc::Cursor;
        let e = Loc::Sol(s, p);
        let shift = self.wd().key_shift != 0;
        let et = self.typ(e);
        if self.typ(c) == et && self.stacks(et) && p != 3 {
            if shift {
                self.exchange(e);
            } else if (self.max_stack(et) as i32) < self.count(e) + self.count(c) {
                if (2..=6).contains(&p) {
                    self.extra(SND_NOROOM, TXT_NOROOM);
                } else {
                    self.no_room(e, c);
                }
            } else {
                self.stack_join(e, c);
                self.clear(c);
            }
        } else if self.count(e) <= 1 || !self.stacks(et) {
            if p == 3 && self.typ(c) == 0x27 && self.count(c) > 1 {
                self.extra(SND_NOROOM, TXT_NOROOM);
            } else {
                self.exchange(e);
            }
        } else if self.typ(c) == 0 && !shift {
            self.copy(c, e);
            self.pb(c, 1, 1);
            for i in 8..12 {
                self.pb(c, i, 0);
            }
            self.take_one(e);
            if self.gb(e, 1) == 0 {
                self.clear(e);
            }
        } else {
            self.exchange(e);
        }
    }
}

/// strategic.md "Item moves on the item panel": one item press of the assignment screen for merc `slot`.
pub(super) fn assign_item_press(w: *mut Ja1World, h: *const Ja1Host, slot: i32, armour: *mut i32) -> i32 {
    // SPEC GAP: a slot outside 0..7 or a null armour pointer does nothing (0).
    if !(0..8).contains(&slot) || armour.is_null() {
        return 0;
    }
    let Some(a) = Ai::new(w, h, slot) else { return 0 };
    let inv = Inv { w, h, a };
    let mut ar = unsafe { *armour };
    let r = match inv.assign_press(slot as usize, &mut ar) {
        Ok(()) => 0,
        Err(Stop) => 1,
    };
    unsafe { *armour = ar };
    r
}

/// strategic.md "Right button on the item panel": one right-button press for merc `slot`.
pub(super) fn assign_right_press(w: *mut Ja1World, h: *const Ja1Host, slot: i32) -> i32 {
    // SPEC GAP: a slot outside 0..7 does nothing (0).
    if !(0..8).contains(&slot) {
        return 0;
    }
    let Some(a) = Ai::new(w, h, slot) else { return 0 };
    let inv = Inv { w, h, a };
    match inv.assign_right(slot as usize) {
        Ok(()) => 0,
        Err(Stop) => 1,
    }
}

#[no_mangle]
pub extern "C" fn ja1_assign_right_press(w: *mut Ja1World, h: *const Ja1Host, slot: i32) -> i32 {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| assign_right_press(w, h, slot))).unwrap_or(0)
}

/// strategic.md "Key E: all items into the store".
pub(super) fn assign_key_e(w: *mut Ja1World, h: *const Ja1Host, slot: i32) {
    store_all(w, h, slot, true)
}

/// All items of team slot `slot` into the store; `redraw` = the item panel again (key E; FIRE passes false).
pub(super) fn store_all(w: *mut Ja1World, h: *const Ja1Host, slot: i32, redraw: bool) {
    // SPEC GAP: a slot outside 0..7 does nothing.
    if !(0..8).contains(&slot) {
        return;
    }
    let Some(a) = Ai::new(w, h, slot) else { return };
    let inv = Inv { w, h, a };
    let s = slot as usize;
    for p in (0..12).rev() {
        let l = Loc::Sol(s, p);
        // Insert #14788: the store refuses the baseball (pay.rs stash_item); key E leaves it with the merc.
        if inv.typ(l) != 0 && !crate::perks::is_ball(inv.typ(l)) {
            // Port fix P06 (#2 row 20): the entry is cleared only when the store took it (Store an
            // item clears its copy then); 1.13b clears it always, so an item of a type with 99+ in the store is lost.
            let mut c = inv.get12(l);
            super::pay::stash_buf(w, h, &mut c);
            if !crate::fanfix::port_on(6) || c[0] == 0 {
                for i in 0..6 {
                    inv.pb(l, i, 0);
                }
                if crate::guns::stale_mark(inv.gb(l, 8)) {
                    inv.pb(l, 8, 0);
                }
                if let Some(b) = crate::ammo::cleared(inv.gun_bytes(l)) {
                    inv.set_gun_bytes(l, b);
                }
            }
        }
    }
    if redraw {
        inv.call(ASSIGN_PANEL, &[slot]);
    }
}

#[no_mangle]
pub extern "C" fn ja1_assign_key_e(w: *mut Ja1World, h: *const Ja1Host, slot: i32) {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| assign_key_e(w, h, slot)));
}

#[no_mangle]
pub extern "C" fn ja1_assign_item_press(w: *mut Ja1World, h: *const Ja1Host, slot: i32, armour: *mut i32) -> i32 {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| assign_item_press(w, h, slot, armour))).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::raw::c_void;

    struct Host {
        calls: Vec<(i32, Vec<i32>)>,
        polls: Vec<(i32, i32, u8, u16)>,
        w: *mut Ja1World,
    }
    unsafe extern "C" fn rnd(_c: *mut c_void, _n: i32) -> i32 {
        0
    }
    unsafe extern "C" fn call(c: *mut c_void, opc: i32, a: *const i32, n: i32, _o: *mut u8, _s: i32) -> u32 {
        let h = &mut *(c as *mut Host);
        let args = std::slice::from_raw_parts(a, n as usize).to_vec();
        h.calls.push((opc, args));
        if opc == INV_POLL {
            if h.polls.is_empty() {
                return 1;
            }
            let (x, y, b, f) = h.polls.remove(0);
            (*h.w).mouse_x = x;
            (*h.w).mouse_y = y;
            (*h.w).mouse_buttons = b;
            (*h.w).key_flags = f;
        }
        0
    }

    fn rects() -> Vec<u8> {
        let pts: [(i16, i16); 14] = [
            (108, 73), (203, 89), (161, 8), (108, 31), (200, 28), (108, 52), (257, 18),
            (257, 37), (257, 56), (257, 75), (257, 94), (257, 113), (108, 92), (159, 115),
        ];
        pts.iter().flat_map(|(x, y)| [x.to_le_bytes(), y.to_le_bytes()].concat()).collect()
    }

    #[test]
    fn stop_and_put_down() {
        let mut sold = vec![0u8; SLOTS * REC];
        let items = vec![0u8; ITEM_TYPES * 12];
        let mut cursor = [0u8; 12];
        let mut swap = [0u8; 12];
        let mut picked = [0u8; 8];
        let mut give = [0u8; 2];
        let ir = rects();
        sold[0x114] = 10; // tile 10
        cursor[0] = 0x10;
        cursor[1] = 1;
        let mut w: Ja1World = unsafe { std::mem::zeroed() };
        w.soldiers = sold.as_mut_ptr();
        w.item_types = items.as_ptr();
        w.inv_cursor = cursor.as_mut_ptr();
        w.inv_swap = swap.as_mut_ptr();
        w.inv_picked = picked.as_mut_ptr();
        w.inv_give = give.as_mut_ptr();
        w.item_rects = ir.as_ptr();
        w.vest_owner = NO_SLOT;
        let mut host = Host { calls: vec![], polls: vec![(160, 116, 1, 0), (160, 116, 0, 0)], w: &mut w };
        let h = Ja1Host { ctx: &mut host as *mut Host as *mut c_void, random: Some(rnd), call: Some(call), host_ops: !0 };
        let r = ja1_inventory_screen(&mut w, &h, 0, 0);
        assert_eq!(r, 1);
        let ops: Vec<i32> = host.calls.iter().map(|c| c.0).collect();
        assert_eq!(
            ops,
            vec![MOUSE_SHOW, INV_BEGIN, INV_POLL, KEY_PRESSED, INV_CLICK, INV_PUT_ITEM, INV_BODY, CURSOR_PIC2, INV_POLL,
                 INV_POLL]
        );
        assert_eq!(host.calls[5].1, vec![10, 0x0110, 0, 0, 2, 0, 0, 0]);
        assert_eq!(cursor, [0u8; 12]);
        assert_eq!(picked[0], 1);
        assert_eq!(give, [0x40, 0x40]);
    }

    /// Insert #16297 part 2: the box sets the rounds in every gun, and in the Python also the gun numbers. Three ways
    /// to load: the reload of a fight, the box dropped on the gun in the inventory and on the assignment screen. (gun
    /// type, mark, pocket boxes) -> type and rounds after it, boxes left.
    #[test]
    fn the_box_sets_the_rounds() {
        use crate::guns::{mark_of, BURST, GUNS, GUN_ROLES, MORE_GUNS};
        const BOX: [(u8, u8); 14] = [(0x36, 6), (0x37, 6), (0x38, 15), (0x39, 10), (0x37, 6), (0x38, 15), (0x39, 10), (0x3B, 6),
                                     (0x3B, 6), (0x3C, 20), (0x3D, 20), (0x3B, 6), (0x3C, 20), (0x3D, 20)];
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old = crate::fanfix::extra_mask();
        let on = 1u64 << (BURST - 1) | 1 << (GUN_ROLES - 1) | 1 << (MORE_GUNS - 1);
        let mut types = vec![0u8; crate::perks::item_types_len()];
        let mut weapons = vec![0u8; WEAPONS * 6];
        (0..ITEM_TYPES).for_each(|t| types[12 * t + 6] = 1);
        for (k, (ammo, clip)) in BOX.iter().enumerate() {
            (types[12 * (k + 1) + 5], weapons[6 * (k + 1) + 1]) = (*clip, *ammo);
            types[12 * *ammo as usize + 6] = 5;
        }
        let mut ir = rects();
        ir[..4].copy_from_slice(&[59, 0, 108, 0]); // the hand, away from the mouth and the body
        // mod ammo_types: the byte of each box, and byte +9 of the gun before and after
        let (byte, b9) = (std::cell::Cell::new(100u8), std::cell::Cell::new(0u8));
        // way 0 = reload in the fight, 1 = inventory, 2 = assignment screen
        let load = |way: i32, gun: (u8, u8), boxes: &[(u8, u8)]| {
            let mut sold = vec![0u8; SLOTS * REC];
            let (mut cursor, mut swap, mut picked, mut give) = ([0u8; 12], [0u8; 12], [0u8; 8], [0u8; 2]);
            (sold[0], sold[2], sold[8], sold[9]) = (gun.0, 90, gun.1, b9.get());
            if way == 0 {
                for (k, b) in boxes.iter().enumerate() {
                    sold[12 * (7 + k)..12 * (7 + k) + 3].copy_from_slice(&[b.0, b.1, byte.get()]);
                }
            } else {
                cursor[..3].copy_from_slice(&[boxes[0].0, boxes[0].1, byte.get()]);
            }
            let mut w: Ja1World = unsafe { std::mem::zeroed() };
            (w.soldiers, w.item_types, w.weapons, w.item_rects) = (sold.as_mut_ptr(), types.as_ptr(), weapons.as_ptr(), ir.as_ptr());
            (w.inv_cursor, w.inv_swap, w.inv_picked, w.inv_give) =
                (cursor.as_mut_ptr(), swap.as_mut_ptr(), picked.as_mut_ptr(), give.as_mut_ptr());
            w.vest_owner = NO_SLOT;
            let mut host = Host { calls: vec![], polls: vec![(70, 112, 1, 0), (70, 112, 0, 0)], w: &mut w };
            let h = Ja1Host { ctx: &mut host as *mut Host as *mut c_void, random: Some(rnd), call: Some(call), host_ops: !0 };
            match way {
                0 => assert!(crate::ai::doors::ja1_reload(&mut w, &h, 0) <= 1),
                1 => assert!(ja1_inventory_screen(&mut w, &h, 0, 0) <= 1),
                _ => {
                    let inv = Inv { w: &mut w, h: &h, a: Ai::new(&mut w, &h, 0).unwrap() };
                    inv.assign_place(0, 0, &mut 0);
                }
            }
            let left: Vec<u8> = if way == 0 { (0..boxes.len()).map(|k| sold[12 * (7 + k) + 1]).collect() } else { vec![cursor[1]] };
            assert_eq!(sold[8], gun.1, "the mark stays, way {way} {gun:?}");
            b9.set(sold[9]);
            (sold[0], sold[1], left)
        };
        crate::fanfix::extra_set(on);
        for way in 0..3 {
            for (k, &(ammo, clip)) in BOX.iter().enumerate() {
                let t = k as u8 + 1;
                assert_eq!(load(way, (t, 0), &[(ammo, 1)]), (t, clip, vec![0]), "retail gun {t}, way {way}");
                for g in GUNS.iter().filter(|g| g.base == t) {
                    for m in [mark_of(g.id, false), mark_of(g.id, true)] {
                        assert_eq!(load(way, (t, m), &[(ammo, 1)]), (t, clip, vec![0]), "{}, way {way}", g.name);
                    }
                }
            }
            let snake = mark_of(3, true);
            assert_eq!(load(way, (1, snake), &[(0x39, 1)]), (4, 10, vec![0]), ".357 into the Python, way {way}");
            assert_eq!(load(way, (4, snake), &[(0x36, 1)]), (1, 6, vec![0]), ".38 into the Python, way {way}");
        }
        // The fight: the kind that it held last comes first, also from a later pocket; one box of the stack goes.
        assert_eq!(load(0, (1, mark_of(3, false)), &[(0x39, 2), (0x36, 3)]), (1, 6, vec![2, 2]));
        assert_eq!(load(0, (4, mark_of(3, false)), &[(0x36, 3), (0x39, 2)]), (4, 10, vec![3, 1]));
        // No other gun takes a second kind, and with the switch off the Python is its base gun.
        assert_eq!(load(0, (1, 0), &[(0x39, 1)]), (1, 0, vec![1]));
        assert_eq!(load(0, (1, mark_of(2, false)), &[(0x39, 1)]), (1, 0, vec![1]));
        // Mod ammo_types: each way gives the gun the type of the box; a normal box takes the old type away; off = no change.
        for (sw, want) in [(1u64 << (crate::ammo::AMMO_TYPES - 1), [211, 212, 0, 0]), (0, [212, 211, 212, 100])] {
            crate::fanfix::extra_set(sw);
            for way in 0..3 {
                for ((cond, old), want) in [(11, 212), (12, 211), (100, 212), (100, 100)].into_iter().zip(want) {
                    let want = if old == 100 { 100 } else { want };
                    (byte.set(cond), b9.set(old));
                    assert_eq!(load(way, (3, 0), &[(0x38, 1)]), (3, 15, vec![0]));
                    assert_eq!(b9.get(), want, "switch {sw}, way {way}, box {cond}, old {old}");
                }
            }
        }
        (byte.set(100), b9.set(0));
        crate::fanfix::extra_set(0);
        assert_eq!(load(0, (1, mark_of(3, false)), &[(0x39, 1)]), (1, 0, vec![1]));
        crate::fanfix::extra_set(old);
    }

    /// Mod ammo_types: a box of another type on a gun with rounds. The old rounds stay with the gun and load first when it
    /// goes back to that type; then the box stays. 4 AP in a fight. With no box left the reload takes the stored rounds.
    /// The same type, another calibre, a jammed gun and the switch off: the box does not go in, as in 1.13b.
    #[test]
    fn a_box_of_another_type_changes_the_gun() {
        use crate::ammo::{table, table_set, Kept, Stored, AMMO_TYPES, CHANGE_AP};
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old = crate::fanfix::extra_mask();
        let mut types = vec![0u8; crate::perks::item_types_len()];
        let mut weapons = vec![0u8; 256 * 6];
        (0..ITEM_TYPES).for_each(|t| types[12 * t + 6] = 1);
        (types[12 * 3 + 5], types[12 * 4 + 5], weapons[6 * 3 + 1], weapons[6 * 4 + 1]) = (15, 10, 0x38, 0x39);
        (types[12 * 0x38 + 6], types[12 * 0x39 + 6]) = (5, 5);
        let mut ir = rects();
        ir[..4].copy_from_slice(&[59, 0, 108, 0]);
        // way 0 = reload, 1 = inventory, 2 = assignment screen; the gun, the box (type, condition; 0 = none), AP left (99 = no
        // fight) -> the gun, the box that is left, the AP
        let go = |way: i32, gun: [u8; 12], (ammo, cond): (u8, u8), ap: u8| {
            let mut sold = vec![0u8; SLOTS * REC];
            let (mut cursor, mut swap, mut picked, mut give) = ([0u8; 12], [0u8; 12], [0u8; 8], [0u8; 2]);
            sold[..12].copy_from_slice(&gun);
            sold[S_AP_LEFT] = ap;
            let box_ = if way == 0 { &mut sold[12 * 7..] } else { &mut cursor[..] };
            box_[..3].copy_from_slice(&[ammo, (ammo != 0) as u8, cond]);
            let mut w: Ja1World = unsafe { std::mem::zeroed() };
            (w.soldiers, w.item_types, w.weapons, w.item_rects) = (sold.as_mut_ptr(), types.as_ptr(), weapons.as_ptr(), ir.as_ptr());
            (w.inv_cursor, w.inv_swap, w.inv_picked, w.inv_give) =
                (cursor.as_mut_ptr(), swap.as_mut_ptr(), picked.as_mut_ptr(), give.as_mut_ptr());
            (w.vest_owner, w.combat) = (NO_SLOT, (ap != 99) as u8);
            let mut host = Host { calls: vec![], polls: vec![(70, 112, 1, 0), (70, 112, 0, 0)], w: &mut w };
            let h = Ja1Host { ctx: &mut host as *mut Host as *mut c_void, random: Some(rnd), call: Some(call), host_ops: !0 };
            match way {
                0 => assert!(crate::ai::doors::ja1_reload(&mut w, &h, 0) <= 1),
                1 => assert!(ja1_inventory_screen(&mut w, &h, 0, 0) <= 1),
                _ => {
                    let inv = Inv { w: &mut w, h: &h, a: Ai::new(&mut w, &h, 0).unwrap() };
                    inv.assign_place(0, 0, &mut 0);
                }
            }
            let spent: i32 = host.calls.iter().filter(|c| c.0 == op::SPEND_AP).map(|c| c.1[1]).sum();
            let left: [u8; 3] = if way == 0 { sold[84..87].try_into().unwrap() } else { cursor[..3].try_into().unwrap() };
            (<[u8; 12]>::try_from(&sold[..12]).unwrap(), left, spent)
        };
        let gun = |rounds: u8, b: [u8; 3]| [3, rounds, 90, 0, 0, 0, 0, 0, 0, b[0], b[1], b[2]];
        let row = |num, kind, n| Stored { num, ammo: 0x38, kind, n };
        crate::fanfix::extra_set(1 << (AMMO_TYPES - 1));
        for way in [1, 2] {
            let other = Kept { stored: vec![row(0, 0, 1)], away: vec![] }; // (the rounds of another gun)
            table_set(other);
            // 9 normal rounds, an armour piercing box: 15 in the gun, 9 stored, the box is used
            let (g, left, ap) = go(way, gun(9, [100, 100, 100]), (0x38, 11), 20);
            assert_eq!((g, left, ap), (gun(15, [211, 201, 1]), [0; 3], if way == 1 { CHANGE_AP } else { 0 }), "way {way}");
            assert_eq!(table().stored, [row(0, 0, 1), row(1, 0, 9)]);
            // 6 of them are left, a hollow point box
            let (g, left, _) = go(way, gun(6, [211, 201, 1]), (0x38, 12), 99);
            assert_eq!((g, left), (gun(15, [212, 201, 1]), [0; 3]));
            assert_eq!(table().stored, [row(0, 0, 1), row(1, 0, 9), row(1, 11, 6)]);
            // back to normal: the 9 stored rounds load, the box stays
            let (g, left, _) = go(way, gun(15, [212, 201, 1]), (0x38, 100), 99);
            assert_eq!((g, left), (gun(9, [0, 201, 1]), [0x38, 1, 100]));
            assert_eq!(table().stored, [row(0, 0, 1), row(1, 11, 6), row(1, 12, 15)]);
            // an empty gun: the stored rounds of the type of the box first, then the box
            let (g, left, ap) = go(way, gun(0, [0, 201, 1]), (0x38, 11), 0);
            assert_eq!((g, left, ap), (gun(6, [211, 201, 1]), [0x38, 1, 11], 0));
            let (g, left, _) = go(way, gun(0, [211, 201, 1]), (0x38, 11), 99);
            assert_eq!((g, left), (gun(15, [211, 201, 1]), [0; 3]));
            // the last stored rounds: the gun loses its number
            let (g, left, _) = go(way, gun(0, [211, 201, 1]), (0x38, 12), 99);
            assert_eq!((g, left, table().stored), (gun(15, [212, 0, 0]), [0x38, 1, 12], vec![row(0, 0, 1)]));
        }
        // the fight: 3 AP are not enough, 4 are
        table_set(Kept::default());
        assert_eq!(go(1, gun(9, [0; 3]), (0x38, 11), 3), (gun(9, [0; 3]), [0x38, 1, 11], 0));
        assert_eq!(table(), Kept::default());
        assert_eq!(go(1, gun(9, [0; 3]), (0x38, 11), 4).2, 4);
        // the reload: stored rounds of the marked type first; no box: the stored rounds; nothing stored: no reload
        table_set(Kept { stored: vec![row(5, 11, 4), row(5, 12, 7)], away: vec![] });
        assert_eq!(go(0, gun(0, [0, 201, 5]), (0x38, 12), 99), (gun(7, [212, 201, 5]), [0x38, 1, 12], 0));
        assert_eq!(go(0, gun(0, [212, 201, 5]), (0x38, 12), 99), (gun(15, [212, 201, 5]), [0; 3], 0));
        assert_eq!(go(0, gun(0, [212, 201, 5]), (0x39, 11), 99), (gun(4, [211, 0, 0]), [0x39, 1, 11], 0));
        assert_eq!(go(0, gun(0, [211, 0, 0]), (0, 0), 99), (gun(0, [211, 0, 0]), [0; 3], 0));
        // no change: the same type, another calibre, a jammed gun, the switch off (then the two change places)
        let rows = Kept { stored: vec![row(5, 11, 4)], away: vec![] };
        for (sw, rounds, b, box_) in [(true, 9, [211, 0, 0], (0x38, 11)), (true, 9, [0; 3], (0x38, 100)), (true, 9, [0; 3], (0x39, 11)),
                                      (true, 0xFF, [0; 3], (0x38, 11)), (false, 9, [0; 3], (0x38, 11)), (false, 9, [212, 201, 5], (0x38, 100))] {
            crate::fanfix::extra_set(if sw { 1 << (AMMO_TYPES - 1) } else { 0 });
            table_set(rows.clone());
            for way in [1, 2] {
                let (g, left, ap) = go(way, gun(rounds, b), box_, 20);
                assert_eq!((g[0], g[2], left, ap), (box_.0, box_.1, [3, rounds, 90], 0), "way {way} {rounds} {b:?} {box_:?}");
            }
            assert_eq!(table(), rows);
        }
        // the switch off: the reload does not see the stored rounds
        assert_eq!(go(0, gun(0, [0, 201, 5]), (0, 0), 99).0[1], 0);
        assert_eq!(go(0, gun(0, [0, 201, 5]), (0x38, 11), 99), (gun(15, [0, 201, 5]), [0; 3], 0));
        table_set(Kept::default());
        crate::fanfix::extra_set(old);
    }

    /// Insert #16326 part 10 a: a strip click that puts another gun in the hand clears the aim bonus and the target, also
    /// when both guns have one base type. The burst setting is no other gun; with the switches off the mark says nothing.
    #[test]
    fn a_strip_swap_of_two_guns_drops_the_target() {
        use crate::guns::{mark_of, BURST, GUN_ROLES, MORE_GUNS};
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old = crate::fanfix::extra_mask();
        let types = vec![0u8; crate::perks::item_types_len()];
        // (type, mark) in the hand and (type, mark) on the cursor (left click) or in the other hand (right click)
        let swap = |right: bool, a: (u8, u8), b: (u8, u8)| {
            let mut sold = vec![0u8; SLOTS * REC];
            let (mut cursor, mut picked, mut give) = ([0u8; 12], [0u8; 8], [0u8; 2]);
            (sold[S_HP], sold[0x138], sold[0x1BE], sold[0x1D8]) = (80, 1, 3, 12);
            (sold[0x1C2], sold[0xD0], sold[0xDC]) = (12, 99, 99);
            (sold[0], sold[1], sold[2], sold[8]) = (a.0, 5, 90, a.1);
            let there = if right { &mut sold[12..24] } else { &mut cursor[..] };
            (there[0], there[1], there[2], there[8]) = (b.0, 5, 90, b.1);
            let mut w: Ja1World = unsafe { std::mem::zeroed() };
            (w.soldiers, w.item_types, w.inv_cursor) = (sold.as_mut_ptr(), types.as_ptr(), cursor.as_mut_ptr());
            (w.inv_picked, w.inv_give, w.vest_owner) = (picked.as_mut_ptr(), give.as_mut_ptr(), NO_SLOT);
            (w.mouse_x, w.mouse_buttons) = if right { (300, 2) } else { (10, 1) };
            let mut host = Host { calls: vec![], polls: vec![], w: &mut w };
            let h = Ja1Host { ctx: &mut host as *mut Host as *mut c_void, random: Some(rnd), call: Some(call), host_ops: !0 };
            ja1_strip_click(&mut w, &h, 0, 0);
            assert_eq!((sold[0], sold[8]), b, "the guns change places, right {right}");
            let s = (sold[0x1BE], sold[0x1D8], sold[0x1C2], sold[0xD0], sold[0xDC]);
            assert!(s == (3, 12, 12, 99, 99) || s == (0, 0x40, 0x40, 0x41, 0x41), "{s:?}");
            s.0 == 0
        };
        let snake = mark_of(3, false);
        for right in [false, true] {
            crate::fanfix::extra_set(1u64 << (BURST - 1) | 1 << (GUN_ROLES - 1) | 1 << (MORE_GUNS - 1));
            assert!(swap(right, (1, 0), (2, 0)), "two types");
            assert!(!swap(right, (1, 0), (1, 0)), "one type");
            assert!(swap(right, (1, 0), (1, snake)), "the .38 and the Python");
            assert!(swap(right, (1, snake), (1, 0)));
            assert!(swap(right, (1, snake), (1, mark_of(2, false))), "the Python and the Winchester 66");
            assert!(swap(right, (1, snake), (1, mark_of(3, true))), "the Modified gun is another gun");
            assert!(!swap(right, (3, crate::guns::UZI_MARK), (3, crate::guns::BURST_MARK)), "two Uzis");
            crate::fanfix::extra_set(0);
            assert!(swap(right, (1, 0), (2, 0)));
            assert!(!swap(right, (1, 0), (1, snake)), "switches off = the type alone, as in 1.13b");
        }
        crate::fanfix::extra_set(old);
    }

    /// A box goes only into an empty gun, and only one box, not a stack. Item 15 and up is no gun.
    #[test]
    fn a_box_needs_an_empty_gun() {
        let mut sold = vec![0u8; SLOTS * REC];
        let (mut cursor, weapons) = ([0u8; 12], [0x36u8; WEAPONS * 6]);
        let mut w: Ja1World = unsafe { std::mem::zeroed() };
        (w.soldiers, w.weapons, w.inv_cursor) = (sold.as_mut_ptr(), weapons.as_ptr(), cursor.as_mut_ptr());
        let mut host = Host { calls: vec![], polls: vec![], w: &mut w };
        let h = Ja1Host { ctx: &mut host as *mut Host as *mut c_void, random: Some(rnd), call: Some(call), host_ops: !0 };
        let inv = Inv { w: &mut w, h: &h, a: Ai::new(&mut w, &h, 0).unwrap() };
        let gun = Loc::Sol(0, 0);
        for (t, rounds, boxes, want) in
            [(1, 0, 1, Some(1)), (14, 0, 1, Some(14)), (1, 1, 1, None), (1, 0xFF, 1, None), (1, 0, 2, None), (1, 0, 0, None), (0, 0, 1, None), (15, 0, 1, None)]
        {
            (inv.pb(gun, 0, t), inv.pb(gun, 1, rounds));
            (inv.pb(Loc::Cursor, 0, 0x36), inv.pb(Loc::Cursor, 1, boxes));
            assert_eq!(inv.box_fits(gun), want, "item {t}, {rounds} rounds, {boxes} boxes");
        }
    }

    /// Mod ammo_types: each stack move of the inventory keeps the type of each box: one box up, all boxes together, no
    /// room for all, one box from the top to the end. No switch: these moves copy the bytes of 1.13b.
    #[test]
    fn the_stack_moves_keep_the_type_of_a_box() {
        const BOX: u8 = 0x38;
        let mut sold = vec![0u8; SLOTS * REC];
        let mut items = vec![0u8; ITEM_TYPES * 12];
        items[12 * BOX as usize + 6] = 5;
        let (mut cursor, mut swap, mut give, ir) = ([0u8; 12], [0u8; 12], [0u8; 2], rects());
        let mut w: Ja1World = unsafe { std::mem::zeroed() };
        (w.soldiers, w.item_types, w.inv_cursor) = (sold.as_mut_ptr(), items.as_ptr(), cursor.as_mut_ptr());
        (w.inv_swap, w.inv_give, w.item_rects) = (swap.as_mut_ptr(), give.as_mut_ptr(), ir.as_ptr());
        let mut host = Host { calls: vec![], polls: vec![], w: &mut w };
        let h = Ja1Host { ctx: &mut host as *mut Host as *mut c_void, random: Some(rnd), call: Some(call), host_ops: !0 };
        let inv = Inv { w: &mut w, h: &h, a: Ai::new(&mut w, &h, 0).unwrap() };
        let (cur, hand) = (Loc::Cursor, Loc::Sol(0, 1));
        let set = |l: Loc, v: &[u8]| {
            let mut e = [0u8; 12];
            if !v.is_empty() {
                (e[0], e[1], e[2]) = (BOX, v.len() as u8, v[0]);
                e[8..7 + v.len()].copy_from_slice(&v[1..]);
            }
            inv.put12(l, &e);
        };
        let get = |l: Loc| {
            let e = inv.get12(l);
            (0..e[1] as usize).map(|i| e[if i == 0 { 2 } else { 7 + i }]).collect::<Vec<u8>>()
        };
        // (cursor, hand) before and after one click on the hand
        type Case = (&'static [u8], &'static [u8], &'static [u8], &'static [u8]);
        let cases: [Case; 4] = [
            (&[], &[11, 12, 100, 11], &[11], &[12, 100, 11]),
            (&[11, 100], &[100, 12], &[], &[11, 100, 100, 12]), // the mark of the stack stays the last box
            (&[12, 100, 11], &[100, 11, 12], &[12], &[11, 100, 100, 11, 12]),
            (&[12], &[11], &[], &[12, 11]),
        ];
        // switch off: the order of 1.13b
        let off: [&[u8]; 4] = [&[12, 100, 11], &[100, 12, 11, 100], &[100, 11, 12, 11, 100], &[11, 12]];
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old = crate::fanfix::extra_mask();
        let on = 1u64 << (crate::ammo::AMMO_TYPES - 1);
        for (sw, k) in [(0, 0), (0, 1), (0, 2), (0, 3), (on, 0), (on, 1), (on, 2), (on, 3)] {
            crate::fanfix::extra_set(sw);
            let (c, e, c2, e2) = cases[k];
            let e2 = if sw == 0 { off[k] } else { e2 };
            (set(cur, c), set(hand, e));
            inv.pocket_move(0, 1);
            assert_eq!((get(cur), get(hand)), (c2.to_vec(), e2.to_vec()), "{c:?} on {e:?}");
        }
        set(hand, &[11, 12, 100]);
        assert!(inv.unstack(hand));
        assert_eq!(get(hand), [12, 100, 11]);
        set(hand, &[11, 100, 90]);
        assert!(inv.unstack(hand));
        assert_eq!(get(hand), [100, 90, 11], "from normal to armour piercing in one click");
        crate::fanfix::extra_set(0);
        set(hand, &[11, 100, 90]);
        assert!(inv.unstack(hand));
        assert_eq!(get(hand), [100, 90, 11], "1.13b: one box");
        set(hand, &[100, 11, 90]);
        assert!(inv.unstack(hand));
        assert_eq!(get(hand), [11, 90, 100], "1.13b: one box");
        crate::fanfix::extra_set(on);
        set(hand, &[100, 11, 90]);
        assert!(inv.unstack(hand));
        assert_eq!(get(hand), [90, 100, 11], "two boxes, to the next type");
        crate::fanfix::extra_set(old);
    }

    /// act_item (#98 DRINK / CAMO): run `kind` for slot 0 with item entries `items` (entry, type, count, cond);
    /// answer, the host op list, the soldier record and the cursor after.
    fn act(kind: i32, items: &[(usize, u8, u8, u8)], combat: u8, ap: u8) -> (i32, Vec<(i32, Vec<i32>)>, Vec<u8>, [u8; 12]) {
        let mut sold = vec![0u8; SLOTS * REC];
        let items_t = vec![0u8; ITEM_TYPES * 12];
        let mut cursor = [7u8; 12];
        let mut swap = [0u8; 12];
        for &(e, t, n, c) in items {
            sold[S_ITEMS + 12 * e] = t;
            sold[S_ITEMS + 12 * e + 1] = n;
            sold[S_ITEMS + 12 * e + 2] = c;
        }
        sold[S_ENERGY] = 50;
        sold[S_AP_LEFT] = ap;
        let mut w: Ja1World = unsafe { std::mem::zeroed() };
        w.soldiers = sold.as_mut_ptr();
        w.item_types = items_t.as_ptr();
        w.inv_cursor = cursor.as_mut_ptr();
        w.inv_swap = swap.as_mut_ptr();
        w.vest_owner = NO_SLOT;
        w.combat = combat;
        let mut host = Host { calls: vec![], polls: vec![], w: &mut w };
        let h = Ja1Host { ctx: &mut host as *mut Host as *mut c_void, random: Some(rnd), call: Some(call), host_ops: !0 };
        let r = ja1_act_item(&mut w, &h, 0, kind);
        (r, host.calls, sold[..REC].to_vec(), cursor)
    }

    /// Insert #16242 part 3: steel (a row of the attach table with a result) asks for a Beretta, not for an Uzi; an
    /// item that only attaches goes on both. Key E stores both, and the place keeps no mark (Insert #16297 part 5).
    #[test]
    fn uzi_takes_no_steel() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old = crate::fanfix::extra_mask();
        crate::fanfix::extra_set(1 << (crate::guns::BURST - 1) | 1 << (crate::ammo::AMMO_TYPES - 1));
        let mut attach = vec![0u8; MERGE_ROWS * 4];
        attach[..8].copy_from_slice(&[0x50, 3, 6, 1, 0x51, 3, 0, 0]);
        for (mark, steel) in [(0u8, -1), (crate::guns::UZI_MARK, 0)] {
            let mut sold = vec![0u8; SLOTS * REC];
            let items = vec![0u8; ITEM_TYPES * 12];
            let (mut cursor, mut swap) = ([0u8; 12], [0u8; 12]);
            (sold[0], sold[1], sold[2], sold[8], sold[9]) = (3, 15, 90, mark, 211);
            let mut w: Ja1World = unsafe { std::mem::zeroed() };
            (w.soldiers, w.item_types, w.attach) = (sold.as_mut_ptr(), items.as_ptr(), attach.as_ptr());
            (w.inv_cursor, w.inv_swap) = (cursor.as_mut_ptr(), swap.as_mut_ptr());
            let mut host = Host { calls: vec![], polls: vec![], w: &mut w };
            let h = Ja1Host { ctx: &mut host as *mut Host as *mut c_void, random: Some(rnd), call: Some(call), host_ops: !0 };
            let go = |x: u8| {
                let inv = Inv { w: &mut w, h: &h, a: Ai::new(&mut w, &h, 0).unwrap() };
                inv.pb(Loc::Swap, 0, x);
                inv.may_merge(0)
            };
            let mut go = go;
            assert_eq!((go(0x50), go(0x51)), (steel, 1), "mark {mark}");
            store_all(&mut w, &h, 0, false);
            assert_eq!((sold[0], sold[8], sold[9]), (0, 0, 0), "key E, mark {mark}");
            // The switch off: the store gets a Beretta, byte +8 stays as in 1.13b.
            crate::fanfix::extra_set(0);
            (sold[0], sold[8], sold[9]) = (3, mark, 211);
            store_all(&mut w, &h, 0, false);
            assert_eq!((sold[0], sold[8], sold[9]), (0, mark, 211), "key E, switch off, mark {mark}");
            crate::fanfix::extra_set(1 << (crate::guns::BURST - 1) | 1 << (crate::ammo::AMMO_TYPES - 1));
        }
        crate::fanfix::extra_set(old);
    }

    /// Insert #16340 part 2 (mod attachments): the merge itself. Steel makes the Modified gun and keeps the base type, the
    /// rounds and the burst setting; a scope attaches; NO changes nothing; a failed merge that destroys the gun clears its
    /// mark, one that only wears it keeps it; with the switch off the guard of the Uzi stays.
    #[test]
    fn steel_makes_a_modified_gun() {
        use crate::guns::{ATTACHMENTS, BURST, GUN_ROLES, MORE_GUNS, SCOPE, STEEL};
        unsafe extern "C" fn yes(c: *mut c_void, opc: i32, a: *const i32, n: i32, o: *mut u8, s: i32) -> u32 {
            if opc == MERGE_PROMPT { 1 } else { call(c, opc, a, n, o, s) }
        }
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old = crate::fanfix::extra_mask();
        let mut attach = vec![0u8; MERGE_ROWS * 4];
        attach[..12].copy_from_slice(&[STEEL, 3, 6, 1, STEEL, 9, 12, 1, SCOPE, 3, 0, 0]);
        let guns = [GUN_ROLES, BURST, MORE_GUNS, crate::ammo::AMMO_TYPES].iter().fold(0u64, |m, &x| m | 1 << (x - 1));
        let on = guns | 1 << (ATTACHMENTS - 1);
        // mask, item on the cursor, gun (type, mark), its condition, skill, answer -> result, the gun (type, condition, mark)
        let good = 100u8;
        for (mask, x, (t, mark), cond, skill, ok, want, gun) in [
            (on, STEEL, (3u8, 0x7Au8), 90u8, good, true, 2, (3u8, 90u8, 0x7Cu8)), // the Uzi
            (on, STEEL, (3, 0x7B), 90, good, true, 2, (3, 90, 0x7D)),             // set to burst
            (on, STEEL, (1, 0x6A), 90, good, true, 2, (1, 90, 0x6C)),             // the Sharps
            (on, STEEL, (4, 0x72), 90, good, true, 2, (4, 90, 0x74)),             // the Python with .357
            (on, STEEL, (8, 0), 90, good, true, 2, (8, 90, 0x90)),                // the Shotgun
            (on, STEEL, (9, 0), 90, good, true, 2, (12, 90, 0)),                  // the Mossberg 590: the retail row
            (on, STEEL, (10, 0x96), 90, good, true, 2, (10, 90, 0x98)),           // the FN FAL
            (on, SCOPE, (10, 0x96), 90, good, true, 1, (10, 90, 0x96)),
            (on, STEEL, (8, 0x82), 90, good, true, 0, (8, 90, 0x82)),             // the Sawed-off
            (on, STEEL, (3, 0x7C), 90, good, true, 0, (3, 90, 0x7C)),             // steel twice
            (on, SCOPE, (1, 0x6A), 90, good, true, 1, (1, 90, 0x6A)),
            (on, SCOPE, (3, 0x7E), 90, good, true, 0, (3, 90, 0x7E)),             // the MP5: not as its Beretta
            (guns, SCOPE, (3, 0x7E), 90, good, true, 1, (3, 90, 0x7E)),
            (on, STEEL, (3, 0x7B), 90, good, false, -1, (3, 90, 0x7B)),           // the answer NO
            (on, STEEL, (3, 0x7B), 20, 0, true, 1, (0, 0, 0)),                    // a failed merge destroys the gun
            (on, STEEL, (3, 0x7B), 90, 0, true, 1, (3, 65, 0x7B)),                // a failed merge wears it
            (guns, STEEL, (3, 0x7A), 90, good, true, 0, (3, 90, 0x7A)),           // the switch off
            (guns, STEEL, (3, 0), 90, good, true, 2, (6, 90, 0)),                 // a plain Beretta
            (guns, STEEL, (8, 0), 90, good, true, 0, (8, 90, 0)),
        ] {
            crate::fanfix::extra_set(mask);
            let mut sold = vec![0u8; SLOTS * REC];
            let items = vec![0u8; ITEM_TYPES * 12];
            let (mut cursor, mut swap) = ([0u8; 12], [0u8; 12]);
            (sold[0], sold[1], sold[2], sold[8], sold[9]) = (t, 5, cond, mark, 211);
            (sold[S_MECHANICAL], sold[S_DEX]) = (skill, skill);
            let mut w: Ja1World = unsafe { std::mem::zeroed() };
            (w.soldiers, w.item_types, w.attach) = (sold.as_mut_ptr(), items.as_ptr(), attach.as_ptr());
            (w.inv_cursor, w.inv_swap) = (cursor.as_mut_ptr(), swap.as_mut_ptr());
            let mut host = Host { calls: vec![], polls: vec![], w: &mut w };
            let h = Ja1Host { ctx: &mut host as *mut Host as *mut c_void, random: Some(rnd), call: Some(if ok { yes } else { call }), host_ops: !0 };
            let inv = Inv { w: &mut w, h: &h, a: Ai::new(&mut w, &h, 0).unwrap() };
            inv.pb(Loc::Swap, 0, x);
            inv.pb(Loc::Swap, 1, 1);
            inv.pb(Loc::Swap, 2, 100);
            let r = inv.may_merge(0);
            if want == 2 {
                assert_eq!(MERGE_PREVIEW_GUN.load(std::sync::atomic::Ordering::Relaxed), crate::guns::shown(t, mark), "the question's picture");
            }
            let what = format!("item {x:#x} on gun {t} mark {mark:#x} condition {cond}, skill {skill}, mask {mask:#x}");
            assert_eq!((r, (sold[0], sold[2], sold[8])), (want, gun), "{what}");
            assert_eq!(sold[9], if sold[0] == 0 { 0 } else { 211 }, "a destroyed gun leaves no type of rounds");
            assert_eq!(sold[1], if gun.0 == 0 { 0 } else { 5 }, "rounds: {what}");
        }
        crate::fanfix::extra_set(old);
    }

    /// Insert #16340 part 3 (mod gun_kit), through the click on the attachment box: the kit brings a worn gun to 75, clears
    /// a jam and is used up; the rounds, the mark and the attachment stay. It stays on the cursor, and nothing changes, in
    /// a fight, on a gun that needs nothing and on another item. Nothing goes on a kit. Off: it is an oil can.
    #[test]
    fn gun_kit_cleans_a_gun() {
        use crate::guns::{GUN_KIT, KIT_BASE, KIT_MARK, MORE_GUNS};
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old = crate::fanfix::extra_mask();
        let on = 1u64 << (GUN_KIT - 1);
        let guns = on | 1 << (crate::guns::GUN_ROLES - 1) | 1 << (MORE_GUNS - 1);
        let mut attach = vec![0u8; MERGE_ROWS * 4];
        attach[..8].copy_from_slice(&[KIT_BASE, 0x54, 0x7D, 3, 0x42, KIT_BASE, 0, 0]);
        let (kit, can) = ((KIT_BASE, KIT_MARK), (KIT_BASE, 0u8));
        // mask, fight, item on the cursor, hand (type, rounds, condition, mark) -> answer, rounds, condition
        for (mask, fight, (x, xm), (t, n, c, m), want) in [
            (on, 0u8, kit, (1u8, 6i8, 20u8, 0u8), (2, 6i8, 75u8)),
            (on, 0, kit, (14, 0, 74, 0), (2, 0, 75)),
            (on, 0, kit, (1, -5, 20, 0), (2, 5, 75)),
            (on, 0, kit, (1, -5, 90, 0), (2, 5, 90)),
            (guns, 0, kit, (1, -4, 30, 0x6C), (2, 4, 75)), // our gun keeps its mark
            (on, 0, kit, (1, 6, 75, 0), (0, 6, 75)),
            (on, 1, kit, (1, -5, 20, 0), (0, -5, 20)),
            (on, 0, kit, (15, 1, 20, 0), (0, 1, 20)),
            (on, 0, kit, (0x54, 1, 20, 0), (0, 1, 20)), // no oil in the jar
            (on, 0, can, (1, 6, 20, 0), (0, 6, 20)),
            (on, 0, (0x42, 0), (KIT_BASE, 99, 100, KIT_MARK), (0, 99, 100)),
            (on, 0, (0x42, 0), (KIT_BASE, 99, 100, 0), (1, 99, 100)),
            (0, 0, kit, (1, -5, 20, 0), (0, -5, 20)),
            (0, 0, kit, (0x54, 1, 20, 0), (-1, 1, 20)), // off: the merge question of the oil can
        ] {
            crate::fanfix::extra_set(mask);
            let mut sold = vec![0u8; SLOTS * REC];
            let items = vec![0u8; ITEM_TYPES * 12];
            let (mut cursor, mut swap) = ([0u8; 12], [0u8; 12]);
            (sold[0], sold[1], sold[2], sold[8]) = (t, n as u8, c, m);
            (sold[3], sold[4], sold[5]) = (0x42, 1, 60);
            let mut w: Ja1World = unsafe { std::mem::zeroed() };
            (w.soldiers, w.item_types, w.attach, w.combat) = (sold.as_mut_ptr(), items.as_ptr(), attach.as_ptr(), fight);
            (w.inv_cursor, w.inv_swap) = (cursor.as_mut_ptr(), swap.as_mut_ptr());
            let mut host = Host { calls: vec![], polls: vec![], w: &mut w };
            let h = Ja1Host { ctx: &mut host as *mut Host as *mut c_void, random: Some(rnd), call: Some(call), host_ops: !0 };
            let inv = Inv { w: &mut w, h: &h, a: Ai::new(&mut w, &h, 0).unwrap() };
            (cursor[0], cursor[1], cursor[2], cursor[8]) = (x, 99, 100, xm);
            let mut armour = 0;
            let went = inv.assign_place(0, 12, &mut armour);
            let what = format!("item {x:#x} mark {xm:#x} on {t:#x} rounds {n} condition {c} mark {m:#x}, fight {fight}, mask {mask:#x}");
            assert_eq!((went, sold[0], sold[1] as i8, sold[2], sold[8]), (want.0 > 0, t, want.1, want.2, m), "{what}");
            let used = want.0 == 2;
            assert_eq!((cursor[0], cursor[8]), if used { (0, 0) } else if went { (0x42, 0) } else { (x, xm) }, "cursor: {what}");
            assert_eq!(sold[3..6], if went && !used { [x, 99, 100] } else { [0x42, 1, 60] }, "attachment: {what}");
        }
        crate::fanfix::extra_set(old);
    }

    /// Insert #16297 part 3: the Python takes the scope with each box in it, though only its .357 base type has a row;
    /// a plain .38 and the other .38 guns do not.
    #[test]
    fn watersnake_takes_a_scope_with_each_box() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old = crate::fanfix::extra_mask();
        let mut attach = vec![0u8; MERGE_ROWS * 4];
        attach[..4].copy_from_slice(&[0x42, 4, 0, 0]);
        for (on, base, mark, want) in [(true, 1u8, 0x72u8, 1), (true, 4, 0x72, 1), (true, 1, 0, 0), (true, 1, 0x66, 0), (false, 1, 0x72, 0), (false, 4, 0x72, 1)] {
            crate::fanfix::extra_set(if on { 1 << (crate::guns::GUN_ROLES - 1) | 1 << (crate::guns::MORE_GUNS - 1) } else { 0 });
            let mut sold = vec![0u8; SLOTS * REC];
            let items = vec![0u8; ITEM_TYPES * 12];
            let (mut cursor, mut swap) = ([0u8; 12], [0u8; 12]);
            (sold[0], sold[1], sold[2], sold[8]) = (base, 6, 90, mark);
            let mut w: Ja1World = unsafe { std::mem::zeroed() };
            (w.soldiers, w.item_types, w.attach) = (sold.as_mut_ptr(), items.as_ptr(), attach.as_ptr());
            (w.inv_cursor, w.inv_swap) = (cursor.as_mut_ptr(), swap.as_mut_ptr());
            let mut host = Host { calls: vec![], polls: vec![], w: &mut w };
            let h = Ja1Host { ctx: &mut host as *mut Host as *mut c_void, random: Some(rnd), call: Some(call), host_ops: !0 };
            let inv = Inv { w: &mut w, h: &h, a: Ai::new(&mut w, &h, 0).unwrap() };
            inv.pb(Loc::Swap, 0, 0x42);
            assert_eq!(inv.may_merge(0), want, "on {on}, base {base}, mark {mark:#x}");
        }
        crate::fanfix::extra_set(old);
    }

    #[test]
    fn act_drink_runs_the_mouth_click() {
        // canteen in entry 3 (count 1, cond 50): 20 sips, 5 AP, rest (100 - 50) * 20, "Drank", cond 30 back in entry 3
        let (r, calls, rec, cur) = act(0, &[(1, 0x47, 1, 100), (3, 0x41, 1, 50)], 1, 20);
        assert_eq!(r, 1);
        let ops: Vec<i32> = calls.iter().map(|c| c.0).collect();
        assert_eq!(ops, vec![INV_CLICK, INV_CLICK, op::SPEND_AP, op::PORTRAIT_REFRESH, REST, op::RESERVE_AP, INV_EXTRA, CURSOR_PIC2]);
        assert_eq!(calls[2].1, vec![0, 5, 0]);
        assert_eq!(calls[4].1, vec![0, 1000, 1]);
        assert_eq!(calls[6].1, vec![SND_HMM, TXT_DRANK]);
        assert_eq!(&rec[36..39], &[0x41, 1, 30]);
        assert_eq!(&rec[12..15], &[0x47, 1, 100], "the kit stays");
        assert_eq!(cur, [7u8; 12], "the cursor comes back");
        // water (0x4F) cond 3: all 3 sips; the cond 0 entry is cleared after the delay
        let (r, calls, rec, _) = act(0, &[(0, 0x4F, 1, 3)], 0, 0);
        assert_eq!(r, 1);
        assert!(calls.iter().any(|c| c.0 == op::DELAY));
        assert_eq!(&rec[0..3], &[0, 0, 0]);
    }

    #[test]
    fn act_drink_count_and_ap_rules() {
        // two canteens in one entry: the count-1 text, nothing spent, the entry stays
        let (r, calls, rec, _) = act(0, &[(2, 0x41, 2, 50)], 0, 0);
        assert_eq!(r, 1);
        assert_eq!(calls.iter().map(|c| c.0).collect::<Vec<_>>(), vec![INV_CLICK, op::MESSAGE, CURSOR_PIC2]);
        assert_eq!(calls[1].1, vec![MSG_ONE_DRINK]);
        assert_eq!(&rec[24..27], &[0x41, 2, 50]);
        // in a fight with 4 AP: refused (the merc says so), nothing moves
        let (r, calls, rec, cur) = act(0, &[(2, 0x41, 1, 50)], 1, 4);
        assert_eq!(r, 0);
        assert_eq!(calls, vec![(op::MERC_TEXT, vec![0, 1, 1200])]);
        assert_eq!((&rec[24..27], cur), (&[0x41u8, 1, 50][..], [7u8; 12]));
        // 5 AP is enough
        assert_eq!(act(0, &[(2, 0x41, 1, 50)], 1, 5).0, 1);
        // no canteen: -1, no host call
        let (r, calls, ..) = act(0, &[(1, 0x47, 1, 100)], 0, 0);
        assert_eq!((r, calls.len()), (-1, 0));
    }

    #[test]
    fn act_camo_runs_the_body_click() {
        let (r, calls, rec, cur) = act(1, &[(0, 0x41, 1, 50), (5, 0x47, 1, 100)], 1, 10);
        assert_eq!(r, 1);
        let ops: Vec<i32> = calls.iter().map(|c| c.0).collect();
        assert_eq!(ops, vec![INV_CLICK, INV_CLICK, op::SPEND_AP, op::PORTRAIT_REFRESH, INV_BODY, INV_EXTRA, CURSOR_PIC2]);
        assert_eq!(calls[2].1, vec![0, 10, 0]);
        assert_eq!(calls[5].1, vec![SND_HMM, TXT_OK]);
        assert_eq!(rec[S_CAMO], camo_days());
        assert_eq!(&rec[60..63], &[0x47, 1, 80]);
        assert_eq!(cur, [7u8; 12]);
        // 9 AP in a fight: refused
        assert_eq!(act(1, &[(5, 0x47, 1, 100)], 1, 9).0, 0);
        // the last 20: the kit is used up
        let (_, calls, rec, _) = act(1, &[(5, 0x47, 1, 20)], 0, 0);
        assert_eq!(&rec[60..63], &[0, 0, 0]);
        assert_eq!(calls.iter().filter(|c| c.0 == INV_EXTRA).last().unwrap().1, vec![SND_EMPTY, TXT_EMPTY]);
        // two kits: the count-1 text
        let (_, calls, _, _) = act(1, &[(5, 0x47, 2, 100)], 0, 0);
        assert_eq!(calls[1], (op::MESSAGE, vec![MSG_ONE_KIT]));
    }
}

#[cfg(test)]
mod guard_tests {
    use super::*;

    #[test]
    fn guard_rd_range() {
        // Port rule (SPEC GAP): an index outside the table or a null table reads 0; the byte past the end is 9.
        let buf = [7u8, 1, 2, 3, 4, 9];
        let p = buf[1..].as_ptr();
        assert_eq!(rd(p, 4, 3), 4);
        assert_eq!(rd(p, 4, 4), 0);
        assert_eq!(rd(std::ptr::null(), 4, 4), 0);
    }

    #[test]
    fn guard_wr_range() {
        // Port rule (SPEC GAP): a write outside the table or to a null table is dropped.
        let mut buf = [0u8; 6];
        let p = unsafe { buf.as_mut_ptr().add(1) };
        wr(p, 4, 3, 5);
        wr(p, 4, 4, 6);
        wr(std::ptr::null_mut(), 4, 4, 6);
        assert_eq!(buf, [0, 0, 0, 0, 5, 0]);
    }
}

#[cfg(test)]
mod guard_world_tests {
    use super::*;

    /// Port rule (SPEC GAP): a soldier byte of slot 48 and up or past the 512-byte record reads 0.
    #[test]
    fn guard_sb_range() {
        let mut sol = vec![0u8; SLOTS * REC];
        sol[REC - 1] = 3;
        sol[REC] = 5;
        sol[(SLOTS - 1) * REC] = 6;
        let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
        w.soldiers = sol.as_mut_ptr();
        let h = Ja1Host { ctx: std::ptr::null_mut::<std::os::raw::c_void>(), random: None, call: None, host_ops: 0 };
        let wp: *mut Ja1World = &mut *w;
        let inv = Inv { w: wp, h: &h, a: Ai { w: wp, h: &h, s: 0 } };
        assert_eq!(inv.sb(0, REC - 1), 3);
        assert_eq!(inv.sb(0, REC), 0);
        assert_eq!(inv.sb(SLOTS - 1, 0), 6);
        assert_eq!(inv.sb(SLOTS, 0), 0);
    }

    /// Port rule (SPEC GAP): a slot outside 0..7 or a null armour pointer does nothing (0).
    #[test]
    fn guard_assign_item_press_args() {
        let mut sol = vec![0u8; SLOTS * REC];
        let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
        w.soldiers = sol.as_mut_ptr();
        let h = Ja1Host { ctx: std::ptr::null_mut::<std::os::raw::c_void>(), random: None, call: None, host_ops: 0 };
        assert_eq!(assign_item_press(&mut *w, &h, 0, std::ptr::null_mut()), 0);
        let mut ar = 0i32;
        assert_eq!(assign_item_press(&mut *w, &h, 8, &mut ar), 0);
    }
}
