//! Weapon variety, package A (design #123, Insert #16242). Our own rules, not 1.13b: each switch is off by default, and
//! off = the 1.13b tables and the same random draws.
//!
//! `gun_roles` (extra X11, ja1.cfg `gun_roles`): each old gun gets one job. The front-end changes its copies of the gun
//! tables at load (`apply_roles`), so the shot rules, the AI, the cursor and the item cards read the same numbers.

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// The extra id of `gun_roles` (fanfix::EXTRA_KEYS, X01 first).
pub const GUN_ROLES: u32 = 11;

/// Is `gun_roles` on?
#[inline]
pub fn roles_on() -> bool {
    crate::fanfix::extra_on(GUN_ROLES)
}

/// The extra id of `burst` (parts 3 to 5). Setup row "Uzi + burst"; JA1_BURST=1 or JA1_EXTRAS=X12 turns it on.
pub const BURST: u32 = 12;
/// Part 3: the Uzi is a Beretta (item 3) with this mark in byte +8 of its item entry. 1.13b uses byte +8 only for the
/// condition (100 at most) of the second unit of a stack, so no 1.13b entry holds this value. Switch off = a Beretta.
pub const BERETTA: u8 = 3;
pub const UZI_MARK: u8 = 0x7A;
/// The mark of an Uzi that is set to burst (part 4). The mode lies in the same byte, so it goes where the mark goes:
/// other hands, the ground and the saves.
pub const BURST_MARK: u8 = 0x7B;
/// One burst: bullets, rounds and time between two bullets (ms), AP on top of a shot, the cone in degrees.
pub const BURST_SHOTS: u8 = 3;
pub const BURST_GAP: i32 = 150;
pub const BURST_AP: i32 = 2;
pub const BURST_SPREAD: u8 = 10;
/// Where the Uzi differs from the Beretta (24). Clip 15, range 12, speed 9, extra AP 1 and tracking 8 are the same.
pub const UZI_DAMAGE: u8 = 22;
pub const UZI_RANGE: u8 = 12;

/// Is `burst` on?
#[inline]
pub fn burst_on() -> bool {
    crate::fanfix::extra_on(BURST)
}

/// The extra id of `more_guns` (Insert #16297, package B). Setup tab CAMPAIGN, row "New guns"; JA1_MORE_GUNS=1 or
/// JA1_EXTRAS=X11,X15. Needs `gun_roles`.
pub const MORE_GUNS: u32 = 15;

/// Is `more_guns` on?
#[inline]
pub fn more_guns_on() -> bool {
    crate::fanfix::extra_on(MORE_GUNS) && roles_on()
}

/// Can a gun of ours fire bursts (key B, the help row, a queued burst)?
#[inline]
pub fn bursts_on() -> bool {
    burst_on() || more_guns_on()
}

/// The extra id of `attachments` (Insert #16340 part 2, table of #123 c16288). Setup tab CAMPAIGN, row "Attachments";
/// JA1_ATTACHMENTS=1 or JA1_EXTRAS=X17. It acts on the guns that the other switches bring: the Uzi (`burst`), the new
/// guns (`more_guns`), the two shotguns (`gun_roles`).
pub const ATTACHMENTS: u32 = 17;

/// Is `attachments` on?
#[inline]
pub fn attach_on() -> bool {
    crate::fanfix::extra_on(ATTACHMENTS)
}

/// The burst of a gun: extra AP, what the first bullet loses, what each later bullet loses per tile, the cone in degrees.
#[derive(Debug, PartialEq, Clone, Copy)]
pub struct Burst {
    pub ap: i32,
    pub first: i32,
    pub recoil: i32,
    pub spread: u8,
}

/// A gun of our own. Its item entry = a retail gun with the same box (`base`) and a mark in byte +8.
#[derive(Debug, PartialEq, Clone, Copy)]
pub struct Gun {
    pub id: u8,
    pub base: u8,
    pub name: &'static str,
    pub damage: u8,
    pub range: u8,
    pub speed: u8,
    pub extra_ap: u8,
    /// Added to the hit chance.
    pub aim: i32,
    pub burst: Option<Burst>,
    /// Pellets of a shot and the spread in degrees.
    pub pellets: Option<(u8, u8)>,
    pub never_jams: bool,
}

/// Byte +8 of gun `id` = `MARK_FIRST` + 4 x id, + 1 when it is set to burst, + 2 for the Modified gun. All marks are above
/// the 1.13b conditions (100 at most) and below those of trapped items (156 = -100 and up), so one byte holds
/// everything and byte +9 stays free.
pub const MARK_FIRST: u8 = 0x66;
pub const MARK_IDS: u8 = 13;
/// Id 0 was the Snub (Insert #16420 took it out). Old saves hold its marks (`retire`), so never use this id again.
const ID_SNUB: u8 = 0;
const ID_SHARPS: u8 = 1;
const ID_WINCHESTER: u8 = 2;
const ID_PYTHON: u8 = 3;
const ID_THOMPSON: u8 = 4;
const ID_UZI: u8 = 5;
const ID_MP5: u8 = 6;
const ID_SAWED: u8 = 7;
const ID_REMINGTON: u8 = 8;
const ID_STEYR: u8 = 9;
/// The Modified Ithaca: the plain gun is the retail Shotgun, so this id has only the Modified mark.
const ID_SHOTGUN: u8 = 10;
/// Id 11 is the mark of the gun kit (`KIT_MARK`).
const ID_FAL: u8 = 12;

const fn gun(id: u8, base: u8, name: &'static str, n: [u8; 4], aim: i32) -> Gun {
    Gun { id, base, name, damage: n[0], range: n[1], speed: n[2], extra_ap: n[3], aim, burst: None, pellets: None, never_jams: false }
}
const fn burst(ap: i32, first: i32, recoil: i32, spread: u8) -> Option<Burst> {
    Some(Burst { ap, first, recoil, spread })
}

/// Damage, range, speed, extra AP; aim. Row k is item row `UZI_TYPE` + k of the front-end. The Python has a row per
/// box: the base type of its entry says which box is in it.
pub const GUNS: [Gun; 11] = [
    Gun { burst: burst(BURST_AP, 0, 1, BURST_SPREAD), ..gun(ID_UZI, BERETTA, "Uzi 9mm", [UZI_DAMAGE, UZI_RANGE, 9, 1], 0) },
    Gun { burst: burst(4, 5, 2, 8), ..gun(ID_FAL, 10, "FN FAL", [48, 25, 9, 2], 0) },
    gun(1, 1, "Sharps", [34, 20, 5, 6], 20),
    gun(2, 1, "Winchester 66", [24, 18, 7, 1], 10),
    Gun { never_jams: true, ..gun(3, 1, "Python", [22, 14, 6, 2], 10) },
    Gun { never_jams: true, ..gun(3, MAGNUM, "Python", [31, 15, 6, 2], 10) },
    Gun { burst: burst(2, 0, 1, 10), ..gun(4, 2, "Thompson", [30, 12, 7, 1], 0) },
    Gun { burst: burst(3, 0, 1, 10), ..gun(6, BERETTA, "MP5", [24, 16, 8, 2], 5) },
    Gun { pellets: Some((4, 22)), ..gun(7, 8, "Sawed-off", [28, 6, 7, 0], 0) },
    gun(8, 10, "Remington 700", [46, 30, 5, 6], 15),
    Gun { burst: burst(3, 5, 1, 6), ..gun(9, 11, "Steyr AUG", [40, 20, 10, 2], 0) },
];

/// The Modified guns, in the order of `GUNS`, then the Modified Ithaca: row k is item row `UZI_TYPE` + `STORE_MOD` + k.
/// The Sawed-off takes no steel, so nothing makes its row; it is there for the order.
pub const MODS: [Gun; 12] = [
    modified(0, "Mod. Uzi 9mm"),
    modified(1, "Mod. FN FAL"),
    modified(2, "Mod. Sharps"),
    modified(3, "Mod.Winchester"),
    modified(4, "Mod. Python"),
    modified(5, "Mod. Python"),
    modified(6, "Mod. Thompson"),
    modified(7, "Mod. MP5"),
    GUNS[8],
    modified(9, "Mod. Remington"),
    modified(10, "Mod. Steyr AUG"),
    Gun { pellets: Some((4, TIGHT_SPREAD)), ..gun(ID_SHOTGUN, SHOTGUN, "Mod. Ithaca", [24, 9 + TIGHT_RANGE, 5, 2], 0) },
];
/// What steel does. A shotgun gets a tight barrel (range, spread in degrees); a gun with a burst loses its recoil; a rifle
/// and the Python hit harder and shoot farther.
pub const TIGHT_RANGE: u8 = 3;
pub const TIGHT_SPREAD: u8 = 5;
const STEEL_DAMAGE: u8 = 4;
const STEEL_RANGE: u8 = 5;
const STEEL_RANGE_PYTHON: u8 = 2;
/// The two retail shotguns whose barrel steel can make tight, and the Modified form of the second.
pub const SHOTGUN: u8 = 8;
pub const MOD_COMBAT: u8 = 12;

const fn modified(k: usize, name: &'static str) -> Gun {
    let mut g = GUNS[k];
    g.name = name;
    match g.burst {
        Some(b) => g.burst = Some(Burst { recoil: 0, ..b }),
        None => {
            g.damage += STEEL_DAMAGE;
            g.range += if g.id == ID_PYTHON { STEEL_RANGE_PYTHON } else { STEEL_RANGE };
        }
    }
    g
}

/// The items that go on a gun.
pub const SCOPE: u8 = 0x42;
pub const STEEL: u8 = 0x43;
pub const SILENCER: u8 = 0x5B;

/// The extra id of `gun_kit` (Insert #16340 part 3). Setup tab CAMPAIGN, row "Gun kit"; JA1_GUN_KIT=1 or
/// `gun_kit = on` in ja1.cfg; default off.
pub const GUN_KIT: u32 = 18;
/// The gun kit is an oil can with the mark of gun id 11, which no gun has: no rule of 1.13b reads the oil can outside the
/// merge table. With the switch off it is that oil can, and the save keeps the mark.
pub const KIT_BASE: u8 = 0x56;
pub const KIT_MARK: u8 = MARK_FIRST + 4 * 11;
/// Its item row and store type: after the rows of the guns (`rows`). It is no gun, so `row` and `of` give None.
pub const KIT_ROW: u8 = UZI_TYPE + (GUNS.len() + MODS.len()) as u8;
/// The condition that a kit gives a gun.
pub const KIT_CONDITION: u8 = 75;

/// Is mod `gun_kit` on?
#[inline]
pub fn gun_kit_on() -> bool {
    crate::fanfix::extra_on(GUN_KIT)
}

/// Is the entry a gun kit, whatever the switches are?
#[inline]
pub fn is_kit(item: u8, b8: u8) -> bool {
    item == KIT_BASE && b8 == KIT_MARK
}

/// Rounds (negative = jammed) and condition of the gun `item` after a gun kit. None = the kit does not go on it: no gun,
/// a fight, or a gun that needs nothing (so no kit is lost).
pub fn kit_on_gun(item: u8, rounds: u8, cond: u8, fight: bool) -> Option<(u8, u8)> {
    let (n, c) = (rounds as i8, cond as i8);
    let worn = c < KIT_CONDITION as i8;
    if fight || !(1..=14).contains(&item) || (n >= 0 && !worn) {
        return None;
    }
    Some((n.unsigned_abs(), if worn { KIT_CONDITION } else { cond }))
}

/// What an item does on a gun with `attachments` on.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Fit {
    /// The merge table of 1.13b decides.
    Retail,
    No,
    /// It goes on the gun (a silencer, a scope).
    On,
    /// Steel: after the merge byte +8 of the gun has this value.
    Steel(u8),
}

/// What item `x` does on the gun of an entry (its type, byte +8): the table of c16288 for the guns of ours and the steel
/// of the Shotgun.
pub fn fit(x: u8, item: u8, b8: u8) -> Fit {
    if !attach_on() || !matches!(x, SCOPE | STEEL | SILENCER) {
        return Fit::Retail;
    }
    let Some(g) = of(item, b8) else {
        // a marked gun whose own switch is off acts as its base gun, but it keeps its mark
        let shotgun = x == STEEL && item == SHOTGUN && roles_on() && kept_mark(item, b8) == 0;
        return if shotgun { Fit::Steel(mark_of(ID_SHOTGUN, true)) } else { Fit::Retail };
    };
    let on = match x {
        SILENCER => matches!(g.id, ID_THOMPSON | ID_MP5 | ID_UZI | ID_STEYR),
        SCOPE => matches!(g.id, ID_SHARPS | ID_WINCHESTER | ID_REMINGTON | ID_FAL | ID_PYTHON | ID_UZI | ID_STEYR),
        _ => return if matches!(g.id, ID_SAWED | ID_SHOTGUN) || is_modified(item, b8) { Fit::No } else { Fit::Steel(b8 + 2) },
    };
    if on { Fit::On } else { Fit::No }
}

/// The same for an item row (the cards): 1 = `x` goes on it, the row of the Modified gun for steel, 0 = it does not fit.
/// None = the merge table of 1.13b decides.
pub fn row_fit(x: u8, shown: u8) -> Option<u8> {
    let (item, b8) = row(shown).map_or((shown, 0), |g| (g.base, mark_of(g.id, shown >= UZI_TYPE + STORE_MOD)));
    match fit(x, item, b8) {
        Fit::Retail => None,
        Fit::No => Some(0),
        Fit::On => Some(1),
        Fit::Steel(m) => Some(self::shown(item, m)),
    }
}

/// Every item row of ours: `GUNS`, then `MODS`. Row k is item row `UZI_TYPE` + k.
pub fn rows() -> impl Iterator<Item = &'static Gun> {
    GUNS.iter().chain(&MODS)
}

/// Gun id, burst, Modified of a mark.
fn mark(b8: u8) -> Option<(u8, bool, bool)> {
    let m = b8.checked_sub(MARK_FIRST).filter(|&m| m < 4 * MARK_IDS)?;
    let (id, set, modified) = (m / 4, m & 1 != 0, m & 2 != 0);
    let on = match id {
        ID_UZI => burst_on(),
        ID_SHOTGUN => roles_on() && attach_on() && modified,
        _ => more_guns_on(),
    };
    (on && rows().any(|g| g.id == id && (!set || g.burst.is_some()))).then_some((id, set, modified))
}

/// Byte +8 of a new entry of gun `id`.
pub fn mark_of(id: u8, modified: bool) -> u8 {
    MARK_FIRST + 4 * id + if modified { 2 } else { 0 }
}

/// The front-end's item row of an entry: the type whose picture, name, text and numbers it shows. A retail item (and
/// every item with the switches off) = its own type. The rules take their numbers from the same row (`row`).
pub fn shown(item: u8, b8: u8) -> u8 {
    if is_kit(item, b8) && gun_kit_on() {
        return KIT_ROW;
    }
    let Some((id, _, modified)) = mark(b8) else { return item };
    let at = |rows: &[Gun]| rows.iter().position(|g| g.id == id && g.base == item).map(|k| UZI_TYPE + k as u8);
    // with `attachments` off a Modified gun acts as the plain one
    let k = if modified && attach_on() { at(&MODS).map(|k| k + STORE_MOD) } else { at(&GUNS) };
    k.unwrap_or(item)
}

/// The gun of an item row (None = a retail item).
pub fn row(shown: u8) -> Option<&'static Gun> {
    rows().nth(shown.checked_sub(UZI_TYPE)? as usize)
}

/// The gun of an item entry with type `item` and byte +8 `b8` (None = a retail item).
#[inline]
pub fn of(item: u8, b8: u8) -> Option<&'static Gun> {
    row(shown(item, b8))
}

/// The base types that an entry can have, its own type first (Insert #16297 part 2): a reload takes a box that fits one of
/// them, and the entry becomes that base type. So the box sets the rounds (the clip byte of the base type), the damage
/// and the range. Only the Python has two (.38 and .357); every other item has its own type alone.
pub fn bases(item: u8, b8: u8) -> impl Iterator<Item = u8> {
    let id = of(item, b8).map(|g| g.id);
    std::iter::once(item).chain(GUNS.iter().filter(move |g| Some(g.id) == id && g.base != item).map(|g| g.base))
}

/// The team store (Insert #16297 part 5). A store record has no byte +8, so the store knows a gun of ours by its own type:
/// the item row (`shown`), and for the Modified gun the row + `STORE_MOD`. It stands after the retail types in the list. The
/// count of the base type (`stash_counts`, 136 bytes of the save) includes it, and the save holds the record of the base
/// gun; the marks go into the side file (gunsave.rs). The burst setting is not kept.
pub const STORE_MOD: u8 = GUNS.len() as u8;
/// All types that a store record can have: 0..STORE_TYPES.
pub const STORE_TYPES: usize = KIT_ROW as usize + 1;

/// The store's type of an item entry (its own type for a retail item and with the switches off).
pub fn store_type(item: u8, b8: u8) -> u8 {
    let t = shown(item, b8);
    if t != item && t < UZI_TYPE + STORE_MOD && is_modified(item, b8) { t + STORE_MOD } else { t }
}

/// The base type and byte +8 of an entry that comes out of the store as type `t`. Whatever the switches are.
pub fn from_store(t: u8) -> (u8, u8) {
    if t == KIT_ROW {
        return (KIT_BASE, KIT_MARK);
    }
    row(t).map_or((t, 0), |g| (g.base, mark_of(g.id, t >= UZI_TYPE + STORE_MOD)))
}

/// The item row (picture, name, card) of the store's type `t`.
pub fn store_shown(t: u8) -> u8 {
    if attach_on() || t < UZI_TYPE + STORE_MOD || row(t).is_none() {
        return t;
    }
    if t - STORE_MOD < UZI_TYPE + STORE_MOD { t - STORE_MOD } else { from_store(t).0 }
}

/// Is the entry a Modified gun of ours?
pub fn is_modified(item: u8, b8: u8) -> bool {
    of(item, b8).is_some() && mark(b8).is_some_and(|m| m.2)
}

/// The row in `GUNS` of an entry; a Modified gun has the row of its plain gun. None = a retail item, or the Modified
/// form of a retail shotgun.
pub fn plain_row(item: u8, b8: u8) -> Option<usize> {
    let k = shown(item, b8).checked_sub(UZI_TYPE)? as usize;
    let k = k.checked_sub(STORE_MOD as usize).unwrap_or(k);
    (k < GUNS.len()).then_some(k)
}

/// Is the gun of this entry set to burst (with any number of rounds)?
pub fn burst_set(item: u8, b8: u8) -> bool {
    of(item, b8).is_some() && mark(b8).is_some_and(|m| m.1)
}

/// Does the next attack with this item entry fire a burst? With fewer than 3 rounds the gun fires single; a jammed gun
/// has a count below 0.
#[inline]
pub fn burst_armed(item: u8, count: u8, b8: u8) -> bool {
    count as i8 >= BURST_SHOTS as i8 && burst_set(item, b8)
}

/// Key B: byte +8 of the entry after a change between single and burst (None = this item has no burst).
pub fn mode_flip(item: u8, b8: u8) -> Option<u8> {
    of(item, b8)?.burst.as_ref()?;
    Some(if burst_set(item, b8) { b8 - 1 } else { b8 + 1 })
}

/// The chances of the 3 bullets. `ch` = the normal chance with no aim clicks, `same` = it holds the +10 of a second shot
/// at the same tile, which only the first bullet gets. The recoil grows with the distance in tiles. No chance at all (0) stays 0.
pub fn burst_chances(b: &Burst, ch: i32, same: bool, tiles: i32) -> [i32; BURST_SHOTS as usize] {
    std::array::from_fn(|k| {
        let k = k as i32;
        if ch <= 0 {
            return 0;
        }
        // a gun with no recoil (steel) gives all bullets the chance of the first one
        (ch - b.first - b.recoil * k * tiles - if same && k > 0 && b.recoil > 0 { 10 } else { 0 }).max(1)
    })
}

/// The front-end's item row of the Uzi, after the balls; the other guns of `GUNS` follow. No item entry holds such a type.
pub const UZI_TYPE: u8 = 139;
/// The shot of an Uzi: op SFX with this effect (sound.rs loads UZI.8 there) and volume (DG.EXE effect 0x35).
pub const UZI_SFX: i32 = 0x7F;
pub const UZI_VOLUME: i32 = 0x50;

/// Must a place that 1.13b clears only in part lose this byte +8 too? Yes for a mark: a later retail gun in the place must
/// not become one of ours. Switch off = the byte stays, as in 1.13b.
#[inline]
pub fn stale_mark(b8: u8) -> bool {
    mark(b8).is_some() || (b8 == KIT_MARK && gun_kit_on())
}

/// The guns of the A.I.M. start kits (Insert #16302, table final by Insert #16303): profile, base type, gun id. The box
/// stays, so the ammo of the kit fits. All other mercs keep the retail gun.
pub const KITS: [(u8, u8, u8); 13] = [
    (22, 10, ID_REMINGTON),       // Kelly
    (31, BERETTA, ID_UZI),      // Mike (his M14 stays)
    (9, BERETTA, ID_MP5),    // Lynx
    (30, BERETTA, ID_MP5),   // Sidney
    (39, 2, ID_THOMPSON),          // Hitman
    (38, 2, ID_THOMPSON),          // Cliff
    (11, MAGNUM, ID_PYTHON), // Vicki
    (51, MAGNUM, ID_PYTHON), // Magic
    (18, 1, ID_WINCHESTER),          // Ivan
    (34, 1, ID_WINCHESTER),          // Ice
    (33, 1, ID_SHARPS),         // Snake
    (10, 1, ID_SHARPS),         // Bud
    (48, 1, ID_SHARPS),         // Turtle
];

/// The place and byte +8 of the new gun in the start kit `kit` of profile `p` (None = the retail kit): the first gun with
/// the base type of his row. The Uzi needs its own switch too (`burst_on`: no Deadly Games = the Beretta).
pub fn kit_gun(p: i32, kit: &[u8]) -> Option<(usize, u8)> {
    if !more_guns_on() {
        return None;
    }
    let &(_, base, id) = KITS.iter().find(|k| k.0 as i32 == p)?;
    let b8 = mark_of(id, false);
    of(base, b8)?;
    Some((kit.iter().position(|&t| t == base)?, b8))
}

/// The marks of the guns that each merc took along when he left the team (Insert #16326 part 12): profile, byte +8 for the
/// places 0..9 of his kit (0 = a retail item). His profile keeps only the types. None until the front-end starts or loads
/// a game (gunsave.rs): the rules alone then do what 1.13b does.
static LEFT: std::sync::Mutex<Option<Vec<(u8, [u8; 10])>>> = std::sync::Mutex::new(None);

pub(crate) fn left_lock() -> std::sync::MutexGuard<'static, Option<Vec<(u8, [u8; 10])>>> {
    LEFT.lock().unwrap_or_else(|e| e.into_inner())
}

/// The table for the side file.
pub fn left() -> Vec<(u8, [u8; 10])> {
    left_lock().clone().unwrap_or_default()
}

/// The table of a new or a loaded game.
pub fn left_set(v: Vec<(u8, [u8; 10])>) {
    *left_lock() = Some(v);
}

/// Merc `p` leaves with the kit `kit` (type and byte +8 of each place).
pub fn merc_left(p: u8, kit: &[(u8, u8); 10]) {
    if let Some(v) = left_lock().as_mut() {
        v.retain(|e| e.0 != p);
        v.push((p, kit.map(|(t, b8)| kept_mark(t, b8))));
    }
}

/// Byte +8 of an entry when it is the mark of a gun of ours, whatever the switches are, without the burst setting; else 0.
pub fn kept_mark(item: u8, b8: u8) -> u8 {
    if crate::ammo::is_box(item) {
        return crate::ammo::kept(item, b8);
    }
    if is_kit(item, b8) {
        return b8;
    }
    match b8.checked_sub(MARK_FIRST).filter(|&m| m < 4 * MARK_IDS) {
        Some(m) if rows().any(|g| g.id == m / 4 && g.base == item && (g.id != ID_SHOTGUN || m & 2 != 0)) => b8 - (m & 1),
        _ => 0,
    }
}

/// Is `b8` a mark of the Snub, a gun that is not in the game any more?
pub fn retired(b8: u8) -> bool {
    (MARK_FIRST + 4 * ID_SNUB..MARK_FIRST + 4 * ID_SNUB + 4).contains(&b8)
}

/// Each .38 with a Snub mark in the item entries `e` (12 bytes each) of an old save becomes a plain S & W .38, whatever
/// the switches are. Returns the number of changed entries.
pub fn retire(e: &mut [u8]) -> usize {
    let old = e.chunks_exact_mut(12).filter(|e| e[0] == 1 && retired(e[8]));
    old.map(|e| e[8] = 0).count()
}

/// Byte +8 for the places 0..9 of the kit `kit` that merc `p` brings (0 = nothing to mark). A merc who was on the team
/// before brings the guns that he took along, so no start gun replaces one of them. Else his start kit (`kit_gun`).
pub fn kit_marks(p: i32, kit: &[u8; 10]) -> [u8; 10] {
    if let Some(e) = left_lock().iter().flatten().find(|e| e.0 as i32 == p) {
        return std::array::from_fn(|i| kept_mark(kit[i], e.1[i]));
    }
    let mut m = [0; 10];
    if let Some((i, b8)) = kit_gun(p, kit) {
        m[i] = b8;
    }
    m
}

/// Supply of the Uzi (Insert #16242 part 3; Insert #16608 part 1): the Beretta of sector 17 (cur_sector 16), which is
/// more than one sector from the home sector, becomes an Uzi in a mid or high load. Sector 28 (cur_sector 27) is low,
/// so its Beretta stays a Beretta.
pub const MAP_UZIS: [usize; 1] = [16];
/// The crate of day 17: the file number is the sector, not the day (cur_sector 17 = sector 18, MISC\ITEM17.BIN). Its
/// .357 Magnum becomes an Uzi in a mid or high load, with the same rounds and condition; a low load keeps the .357.
pub const CRATE_UZI: i32 = 17;
pub const MAGNUM: u8 = 4;
/// From this enemy level (+0x192) 1 in `UZI_ONE_IN` enemies has a new gun (or an Uzi with a Beretta, `burst`).
pub const NEW_GUN_LEVEL: u8 = 3;
pub const UZI_ONE_IN: i32 = 4;

/// The value tier of a sector load (Insert #16608 part 1, rule of Insert #16600 part 2): the mean level (+0x192) of
/// the enemy templates whose start tile (+0x114) is below 3136.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    Low,
    Mid,
    High,
}

/// `levels` = the level (+0x192) of each template with a start tile (+0x114) below 3136. Whole numbers: mean below
/// 2.5 (2 x sum < 5 x n) = low, above 5 (sum > 5 x n) = high, else mid. No template = low.
pub fn tier(levels: impl IntoIterator<Item = u8>) -> Tier {
    let (mut sum, mut n) = (0u32, 0u32);
    for l in levels {
        sum += l as u32;
        n += 1;
    }
    if n == 0 || 2 * sum < 5 * n {
        Tier::Low
    } else if sum > 5 * n {
        Tier::High
    } else {
        Tier::Mid
    }
}

/// The ground entry (12 bytes each, as XRA.DAT gives them) that becomes an Uzi when `sector` loads for the first time.
/// A low load or the switch off: none.
pub fn map_uzi(sector: usize, tier: Tier, ground: impl Iterator<Item = u8>) -> Option<usize> {
    let mut ground = ground;
    if burst_on() && tier != Tier::Low && MAP_UZIS.contains(&sector) {
        ground.position(|t| t == BERETTA)
    } else {
        None
    }
}

/// An item record of a supply crate (`number` = the file number = cur_sector, so `CRATE_UZI` 17 = sector 18, the crate
/// of day 17): the .357 Magnum becomes an Uzi in a mid or high load. A low load or the switch off: unchanged.
pub fn crate_uzi(number: i32, item: &mut [u8; 12], tier: Tier) {
    if burst_on() && tier != Tier::Low && number == CRATE_UZI && item[0] == MAGNUM {
        (item[0], item[8]) = (BERETTA, UZI_MARK);
    }
}

/// Does the enemy of `level` (+0x192) who got `gun` have an Uzi? Levels below `NEW_GUN_LEVEL` never do. `random` is
/// drawn only when the answer can be yes.
pub fn enemy_uzi(level: u8, gun: u8, random: impl FnOnce(i32) -> i32) -> bool {
    burst_on() && level >= NEW_GUN_LEVEL && gun == BERETTA && random(UZI_ONE_IN) == 0
}

/// The campaign seed (Insert #16297 part 3): it picks which guns on the maps are new ones, so a reload changes nothing.
/// The front-end sets it at a new game and after a load (gunsave.rs).
static CAMPAIGN: AtomicU32 = AtomicU32::new(0);
pub fn campaign() -> u32 {
    CAMPAIGN.load(Relaxed)
}
pub fn campaign_set(seed: u32) {
    CAMPAIGN.store(seed, Relaxed);
}

/// A number 0..n for `place` in the campaign `seed` (no draw of the game's random numbers).
pub(crate) fn campaign_draw(seed: u32, place: u32, n: u32) -> u32 {
    let mut x = seed ^ place.wrapping_mul(0x9E37_79B9);
    for m in [0x85EB_CA6B, 0xC2B2_AE35] {
        x = (x ^ x >> 15).wrapping_mul(m);
    }
    (x ^ x >> 16) % n
}

/// On the maps and in the crates, `MAP_NEW` in `MAP_OF` guns with a new gun for the same box are that gun. The number of
/// guns stays, and the ammo that lies there fits.
pub const MAP_NEW: u32 = 2;
pub const MAP_OF: u32 = 5;
/// `place` of entry `i` of sector `s` (0..59), and of the item at tile `t` of crate file `n`.
pub fn map_place(s: usize, i: usize) -> u32 {
    (s * 64 + i) as u32
}
pub fn crate_place(n: i32, t: i32) -> u32 {
    (1 << 24) + ((n as u32) << 12) + t as u32
}

/// Insert #17130 part 3: the place of draw k of the sure find `f` (0..9): k 0 = which free sector of its zone, 1 = which
/// candidate container (sector.rs `cache_tiles`), 2 = the condition of the gun, 3 = the condition of the boxes. Above
/// every map and crate place.
pub fn find_place(f: usize, k: u32) -> u32 {
    (2 << 24) + (f as u32) * 16 + k
}

/// A sure find: the gun, its base type (which names the ammo too), and the sectors (numbers as the player sees them) of its
/// zone. The finds of one zone stand together. The Insert names sectors 7 and 52 too, but the only container there is the
/// one of the Blight cure (sector.rs `QUEST_CACHE_SKIP`), so they can never hold a find.
pub struct Find {
    pub id: u8,
    pub base: u8,
    pub zone: &'static [u8],
}
const NEAR_HOME: &[u8] = &[19, 28, 30, 39, 47, 48, 49, 50, 58, 59];
const LOWER_MIDDLE: &[u8] = &[26, 45, 46];
const MIDDLE: &[u8] = &[17, 34, 44];
const FAR_WEST: &[u8] = &[1, 2, 12, 13, 21, 23, 33, 51];

/// Each new gun lies hidden one time in a campaign (Insert #17130 part 3). The order is that of the bits of `finds_done`,
/// which the side file keeps: do not change it. The Python takes the .357 (its first row in `GUNS` is the .38). The Uzi
/// has no find: the Beretta of sector 17 is one (`map_uzi`).
pub const FINDS: [Find; 9] = [
    Find { id: ID_WINCHESTER, base: 1, zone: NEAR_HOME },
    Find { id: ID_SAWED, base: 8, zone: NEAR_HOME },
    Find { id: ID_THOMPSON, base: 2, zone: LOWER_MIDDLE },
    Find { id: ID_SHARPS, base: 1, zone: LOWER_MIDDLE },
    Find { id: ID_PYTHON, base: MAGNUM, zone: LOWER_MIDDLE },
    Find { id: ID_MP5, base: BERETTA, zone: MIDDLE },
    Find { id: ID_REMINGTON, base: 10, zone: FAR_WEST },
    Find { id: ID_STEYR, base: 11, zone: FAR_WEST },
    Find { id: ID_FAL, base: 10, zone: FAR_WEST },
];
/// The number of ammo boxes that lie with the gun, in one ground entry.
pub const FIND_BOXES: u8 = 3;
/// The condition of the gun and of its boxes (the retail guns on objects in mid and high sectors have 66 to 98).
pub const FIND_CONDITION: std::ops::RangeInclusive<u8> = 70..=90;

/// The sector (cur_sector) of find `f` in this campaign: the finds of a zone go to different sectors of it.
pub fn find_sector(f: usize) -> usize {
    let zone = FINDS[f].zone;
    let first = FINDS.iter().position(|x| x.zone == zone).unwrap_or(f);
    let mut free = zone.to_vec();
    (first..f).for_each(|g| {
        free.remove(campaign_draw(campaign(), find_place(g, 0), free.len() as u32) as usize);
    });
    free[campaign_draw(campaign(), find_place(f, 0), free.len() as u32) as usize] as usize - 1
}

/// The find of sector `s` (cur_sector) in this campaign. None with the switch off.
pub fn find_in(s: usize) -> Option<usize> {
    (0..FINDS.len()).find(|&f| more_guns_on() && find_sector(f) == s)
}

fn find_condition(f: usize, k: u32) -> u8 {
    let (lo, hi) = (*FIND_CONDITION.start(), *FIND_CONDITION.end());
    lo + campaign_draw(campaign(), find_place(f, k), (hi - lo + 1) as u32) as u8
}

/// The ground entry of the gun of find `f`; `clip` = the rounds of a full clip of its base type.
pub fn find_gun(f: usize, clip: u8) -> [u8; 12] {
    let mut e = [0; 12];
    (e[0], e[1], e[2], e[8]) = (FINDS[f].base, clip, find_condition(f, 2), mark_of(FINDS[f].id, false));
    e
}

/// The ground entry of the ammo boxes of find `f`: normal boxes, so no unit byte is 11 or 12.
pub fn find_boxes(f: usize) -> Option<[u8; 12]> {
    let (mut e, c) = ([0; 12], find_condition(f, 3));
    (e[0], e[1], e[2]) = (crate::micky::box_of(FINDS[f].base)?, FIND_BOXES, c);
    e[8..8 + FIND_BOXES as usize - 1].fill(c);
    Some(e)
}

/// What this campaign put on a map or gave already: bit f = the gun of find f, bit f + 9 = its boxes. The side file
/// `.GUN` keeps it (gunsave.rs). A new game starts with 0.
static FINDS_DONE: AtomicU32 = AtomicU32::new(0);
pub const FIND_BITS: u32 = (1 << (2 * FINDS.len())) - 1;
pub fn finds_done() -> u32 {
    FINDS_DONE.load(Relaxed)
}
pub fn finds_set(bits: u32) {
    FINDS_DONE.store(bits & FIND_BITS, Relaxed);
}
pub fn find_bit(f: usize, boxes: bool) -> u32 {
    1 << (f + if boxes { FINDS.len() } else { 0 })
}

/// The new guns (not the Uzi, which has its own supply) whose base type is `gun`.
fn siblings(gun: u8) -> impl Iterator<Item = &'static Gun> + Clone {
    GUNS.iter().filter(move |g| g.base == gun && g.id != ID_UZI)
}

/// The new gun that can lie in the place of the retail `gun` (Insert #17130 part 2: a find is a step up): the Colt .45
/// = Thompson, the Beretta = MP5, the Ruger = Python in a mid or high load; the M14 = FN FAL and the M16 = Steyr AUG
/// in a high load only. The .38 and the two shotguns stay, and so does each gun of a low load.
fn step_up(gun: u8, tier: Tier) -> Option<u8> {
    match (gun, tier) {
        (_, Tier::Low) => None,
        (2, _) => Some(ID_THOMPSON),
        (BERETTA, _) => Some(ID_MP5),
        (MAGNUM, _) => Some(ID_PYTHON),
        (10, Tier::High) => Some(ID_FAL),
        (11, Tier::High) => Some(ID_STEYR),
        _ => None,
    }
}

/// Byte +8 of the gun at `place` when it is a new gun in this campaign: 2 in 5 of the guns that `step_up` names, the
/// same draw for the same place. Else, or with the switch off: None (the retail gun stays).
pub fn placed_gun(place: u32, gun: u8, tier: Tier) -> Option<u8> {
    if !more_guns_on() || campaign_draw(campaign(), place, MAP_OF) >= MAP_NEW {
        return None;
    }
    step_up(gun, tier).map(|id| mark_of(id, false))
}

/// Byte +8 of the gun of an enemy of `level` (+0x192) who got `gun` (None = the retail gun): an Uzi (`enemy_uzi`),
/// or 1 time in `UZI_ONE_IN` a new gun for the same box, every gun of the box (the SMGs, the Remington 700 and the
/// Sawed-off included). Levels below `NEW_GUN_LEVEL`: None, with no draw. The FN FAL and the Steyr AUG are never an
/// enemy's (Insert #17130 part 2).
/// `random` is drawn only when the answer can be yes.
pub fn enemy_gun(level: u8, gun: u8, mut random: impl FnMut(i32) -> i32) -> Option<u8> {
    if level < NEW_GUN_LEVEL {
        return None;
    }
    if enemy_uzi(level, gun, &mut random) {
        return Some(UZI_MARK);
    }
    let fit = siblings(gun).filter(|g| g.id != ID_STEYR && g.id != ID_FAL);
    let n = fit.clone().count() as i32;
    if !more_guns_on() || n == 0 || random(UZI_ONE_IN) != 0 {
        return None;
    }
    let k = if n > 1 { random(n) } else { 0 };
    fit.clone().nth(k as usize).map(|g| mark_of(g.id, false))
}

/// The extra id of `gun_drop` (Insert #16340 part 1). Setup tab CAMPAIGN, row "Gun drop"; JA1_GUN_DROP=1 or
/// JA1_EXTRAS=X16. Needs no other switch.
pub const GUN_DROP: u32 = 16;
/// 1 dead enemy in `DROP_ONE_IN` drops the retail gun in his hand, in this condition.
pub const DROP_ONE_IN: i32 = 10;
pub const DROP_CONDITION: std::ops::RangeInclusive<i32> = 20..=50;
/// The same for a gun of ours (Insert #17130 part 2), and the condition of the ammo box that comes with it.
pub const DROP_NEW_ONE_IN: i32 = 3;
pub const DROP_NEW_CONDITION: std::ops::RangeInclusive<i32> = 40..=70;
pub const DROP_BOX_CONDITION: std::ops::RangeInclusive<i32> = 70..=100;

/// The ground entries of the gun that a dead enemy drops: the gun in his `hand` (its 12 bytes), empty, worn, with its
/// mark but not set to burst, and for a gun of ours one normal ammo box that fits it. None when the hand holds no gun,
/// when one of his `pockets` (7, 8, 9) holds a gun, which 1.13b drops, and when the draw says no. `random` is drawn
/// only when the answer can be yes.
pub fn dropped_gun(hand: &[u8; 12], pockets: [u8; 3], mut random: impl FnMut(i32) -> i32) -> Option<([u8; 12], Option<[u8; 12]>)> {
    let gun = |t: u8| (1..=14).contains(&t);
    if !crate::fanfix::extra_on(GUN_DROP) || !gun(hand[0]) || pockets.into_iter().any(gun) {
        return None;
    }
    let ours = of(hand[0], hand[8]).is_some();
    let (one_in, worn) = if ours { (DROP_NEW_ONE_IN, DROP_NEW_CONDITION) } else { (DROP_ONE_IN, DROP_CONDITION) };
    if random(one_in) != 0 {
        return None;
    }
    let mut cond = |r: std::ops::RangeInclusive<i32>| (r.start() + random(r.end() - r.start() + 1)) as u8;
    let mut e = [0u8; 12];
    (e[0], e[2], e[8]) = (hand[0], cond(worn), kept_mark(hand[0], hand[8]));
    let ammo = crate::micky::box_of(hand[0]).filter(|_| ours).map(|t| {
        let mut b = [0u8; 12];
        (b[0], b[1], b[2]) = (t, 1, cond(DROP_BOX_CONDITION));
        b
    });
    Some((e, ammo))
}

/// Is the gun of this item row a pistol or a revolver (Tex's Quick Draw)? The Uzi counts as one, the other guns with a
/// burst and the rifles for .38 boxes do not.
pub fn is_pistol(shown: u8) -> bool {
    (1..=7).contains(&shown) || row(shown).is_some_and(|g| matches!(g.id, ID_UZI | ID_PYTHON))
}

/// A handgun item type for `pose`: each of 1..=7 gives the same aim and fire poses.
const HANDGUN_POSE: u8 = 1;

/// The item type whose poses (aim, fire) a hand entry uses: 1..=7 a handgun, 8..=0xE a long gun. The retail rule looks at
/// the type alone. The four long guns of ours with a handgun as base type, plain or Modified, pose as the Shotgun
/// (Insert #16342 part 2); the sound stays that of the base type. The Sawed-off, a short gun on the Shotgun type, poses
/// as a handgun (2026-12-17); its sound stays the Shotgun's.
pub fn pose(item: u8, b8: u8) -> u8 {
    match of(item, b8) {
        Some(g) if matches!(g.id, ID_SHARPS | ID_WINCHESTER | ID_THOMPSON | ID_MP5) => SHOTGUN,
        Some(g) if g.id == ID_SAWED => HANDGUN_POSE,
        _ => item,
    }
}

/// Slice 3 of part 4: an enemy with an Uzi fires a burst at this many tiles or less, on every day, once per turn.
pub const ENEMY_BURST_TILES: i32 = 5;

/// May an enemy's shot be a burst? `own_turn` = the enemies' turn runs, not an interrupt; `ap` = his AP, `cost` = the AP
/// of one shot. The AI plans a single shot with aim clicks; a burst takes the place of the aim.
pub fn enemy_bursts(item: u8, count: u8, b8: u8, own_turn: bool, tiles: i32, ap: i32, cost: i32) -> bool {
    let Some(b) = of(item, b8).and_then(|g| g.burst.as_ref()) else { return false };
    count as i8 >= BURST_SHOTS as i8 && own_turn && tiles <= ENEMY_BURST_TILES && ap >= cost + b.ap
}

/// The new numbers of a gun: item type, damage, range, speed, extra AP (to raise the gun).
pub struct Role {
    pub item: u8,
    pub damage: u8,
    pub range: u8,
    pub speed: u8,
    pub extra_ap: u8,
}

/// Insert #16242: part 1 = M14, Modified M14, M16, Modified M16; part 2 = Shotgun, Mossberg 590 (".12g Rifle") and
/// Modified Mossberg ("Mod.12g Rifle"), damage per pellet. Insert #16342 part 4: Colt .45 and Modified .45; the
/// damage of the two M16s = 1.13b (#16348). Insert #17130 part 1: the shotguns are as strong as in 1.13b again. Clip and tracking stay.
pub const ROLES: [Role; 9] = [
    Role { item: 8, damage: 24, range: 9, speed: 5, extra_ap: 2 },
    Role { item: 9, damage: 22, range: 12, speed: 7, extra_ap: 2 },
    Role { item: 12, damage: 24, range: 14, speed: 7, extra_ap: 2 },
    Role { item: 2, damage: 26, range: 11, speed: 7, extra_ap: 1 },
    Role { item: 5, damage: 34, range: 14, speed: 7, extra_ap: 1 },
    Role { item: 10, damage: 42, range: 28, speed: 8, extra_ap: 3 },
    Role { item: 13, damage: 46, range: 33, speed: 8, extra_ap: 3 },
    Role { item: 11, damage: 36, range: 20, speed: 10, extra_ap: 2 },
    Role { item: 14, damage: 40, range: 25, speed: 10, extra_ap: 2 },
];

/// Put the numbers of `ROLES` into a copy of the item table (12 bytes per type, +11 range) and of the weapon table
/// (6 bytes per type: +2 extra AP, +3 speed, +5 damage). `tight` = `attachments` is on: the Modified Mossberg has
/// the range of a tight barrel.
pub fn apply_roles(item_types: &mut [u8], weapons: &mut [u8], tight: bool) {
    for r in &ROLES {
        let (i, w) = (r.item as usize * 12, r.item as usize * 6);
        if let Some(e) = item_types.get_mut(i..i + 12) {
            e[11] = r.range;
        }
        if let Some(e) = weapons.get_mut(w..w + 6) {
            (e[2], e[3], e[5]) = (r.extra_ap, r.speed, r.damage);
        }
    }
    if let Some(e) = item_types.get_mut(MOD_COMBAT as usize * 12 + 11).filter(|_| tight) {
        *e = ROLES[1].range + TIGHT_RANGE;
    }
}

/// With `gun_roles` on a revolver never jams: .38, .357 Magnum, Modified .357. (A revolver that an old save holds
/// jammed still clears by the 1.13b roll.) `shown` = the item row: a new gun has its own rule, not that of its base.
pub fn never_jams(shown: u8) -> bool {
    matches!(shown, 1 | 4 | 7) || row(shown).is_some_and(|g| g.never_jams)
}

/// Part 2: the pellets of one shot and the spread of the cone in degrees (None = one bullet). `shown` = the item row.
pub fn pellets(shown: u8) -> Option<(u8, u8)> {
    match shown {
        8 => Some((4, 8)),
        MOD_COMBAT if attach_on() => Some((3, TIGHT_SPREAD)),
        9 | MOD_COMBAT => Some((3, 8)),
        _ => row(shown)?.pellets,
    }
}

/// The damage of a bullet or pellet that soldier `slot` fires from the gun of item row `shown`; `table` = the number of the gun.
/// Insert #17281 part 1: a pellet of an enemy (slot 40 to 47) keeps the damage from before Insert #17130. The rule belongs
/// to the shooter: a merc with the gun of an enemy has the number of the gun. The real damage (`bullet_damage`) and the
/// damage that the AI expects (`gun_damage`) both come from here.
pub(crate) fn fired_damage(slot: usize, shown: u8, table: u8) -> u8 {
    if !(40..48).contains(&slot) || !roles_on() {
        return table;
    }
    match (shown, row(shown).map(|g| g.id)) {
        (SHOTGUN | MOD_COMBAT, _) | (_, Some(ID_SHOTGUN)) => 16,
        (9, _) => 14,
        (_, Some(ID_SAWED)) => 18,
        _ => table,
    }
}

/// The record bytes of a bullet in flight (offset, length); each pellet has its own copy.
pub const SNAP: [(usize, usize); 12] = [
    (0x9E, 2), (0xC8, 8), (0xDC, 16), (0xF2, 2), (0xF6, 16), (0x1BC, 1), (0x1BF, 1), (0x1C5, 3), (0x1CB, 1), (0x1E6, 2),
    (0x1FB, 2), (0x1FF, 1),
];
pub const SNAP_LEN: usize = 55;
pub type Pellet = [u8; SNAP_LEN];

/// A pellet between Fire gun and Launch: its end point, the roll (hit or not) and the margin of the roll.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aim {
    pub x: u16,
    pub y: u16,
    pub hit: bool,
    pub margin: u8,
}

/// The shot of one soldier, beside the record. It stays after the last pellet until his next Launch.
#[derive(Default)]
struct Volley {
    /// Fire gun's other pellets, for Launch: the gun, is it a burst, and the aims.
    next: Option<(u8, bool, Vec<Aim>)>,
    /// Bullets of a burst that did not leave the gun yet, and the time to the next one (ms).
    queue: Vec<Pellet>,
    wait: i32,
    /// A launched pellet shot: the pellets in flight that the record does not hold.
    air: Option<Vec<Pellet>>,
    others: usize,
    once: u8,
    /// Part 5, for the drawing.
    muzzle: Option<Muzzle>,
    dealt: Vec<(usize, i32)>,
}

/// Part 5, for the drawing only: the light and the smoke at the muzzle of a pellet shot or of one bullet of a burst.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flash {
    pub slot: usize,
    /// The muzzle in world pixels, and the direction of the shot (not scaled).
    pub at: (i32, i32),
    pub dir: (i32, i32),
    /// Buckshot smokes, a burst does not.
    pub smoke: bool,
    /// Game time since the shot (ms).
    pub age: i32,
}
/// Part 5, for the drawing: the gun tip (world pixels), how far it is from the line of the bullets, and is the shot a burst.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Muzzle {
    pub at: (i32, i32),
    pub off: (i32, i32),
    pub burst: bool,
}
/// The gun tip from the pixel point (+0x116, +0x118) of a standing soldier who faces 1..8: the middle of the white flash
/// in the 1.13b shot animation, for a handgun and for a long gun (by `pose`).
pub const TIPS: [[(i32, i32); 8]; 2] = [
    [(0, -15), (7, -14), (10, -10), (4, -1), (-5, 1), (-13, -5), (-13, -11), (-7, -17)],
    [(-1, -15), (3, -14), (5, -10), (3, -5), (-4, -3), (-10, -7), (-11, -11), (-8, -15)],
];
/// The time of each of the two pictures of the spark, and the time until the smoke is gone (ms).
pub const SPARK_MS: i32 = 50;
pub const SMOKE_MS: i32 = 450;

/// For the drawing only: the number of one pellet or one bullet of a burst that hit a soldier (the maintainer 2026-12-27: each hit has
/// its own number). The game state keeps the 1.13b number, there the sum of the attack.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitNumber {
    pub to: usize,
    pub damage: i32,
    /// The sum of the attack on this soldier up to this hit.
    pub sum: i32,
    /// The pixel point (+0x116, +0x118) of the soldier at the hit: the number stays there when he falls or walks.
    pub at: (i32, i32),
    /// The place in the group over the soldier, the first free one from 0.
    pub lane: usize,
    /// Game time since the hit (ms).
    pub age: i32,
}
/// How long a number of a pellet or a burst bullet stays (ms).
pub const NUMBER_MS: i32 = 800;

thread_local! {
    static NUMBERS: std::cell::RefCell<Vec<HitNumber>> = const { std::cell::RefCell::new(Vec::new()) };
    static FLASHES: std::cell::RefCell<Vec<Flash>> = const { std::cell::RefCell::new(Vec::new()) };
    /// The item row of the gun that the slot fired last. (The record keeps only the item type, +0x1F5.)
    static SHOT: std::cell::Cell<[u8; 48]> = const { std::cell::Cell::new([0; 48]) };
    /// Mod ammo_types: the type of the round that the slot fired last (0 = normal).
    static ROUND: std::cell::Cell<[u8; 48]> = const { std::cell::Cell::new([0; 48]) };
    /// The enemies (bit = slot - 40) who may not burst any more in this turn.
    static BURST_DONE: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
    static VOLLEYS: std::cell::RefCell<Vec<Volley>> = std::cell::RefCell::new((0..48).map(|_| Volley::default()).collect());
}

fn volley<T: Default>(slot: usize, f: impl FnOnce(&mut Volley) -> T) -> T {
    VOLLEYS.with(|v| v.borrow_mut().get_mut(slot).map(f).unwrap_or_default())
}

pub(crate) fn shot_set(slot: usize, shown: u8) {
    SHOT.with(|u| {
        let mut v = u.get();
        if let Some(x) = v.get_mut(slot) {
            *x = shown;
        }
        u.set(v);
    });
}
/// The type of the rounds of this shot. An enemy (slot 40 and up) always has normal rounds.
pub(crate) fn round_set(slot: usize, kind: u8) {
    ROUND.with(|u| {
        let mut v = u.get();
        if let Some(x) = v.get_mut(slot) {
            *x = if slot < 40 { kind } else { 0 };
        }
        u.set(v);
    });
}
pub(crate) fn round(slot: usize) -> u8 {
    ROUND.with(|u| u.get().get(slot).copied()).unwrap_or(0)
}
/// The item row of the gun that `slot` fired last.
pub(crate) fn shot_row(slot: usize) -> u8 {
    SHOT.with(|u| u.get().get(slot).copied()).unwrap_or(0)
}
/// The gun of ours that fired the bullet of `slot` (None = a retail gun).
pub(crate) fn shot_gun(slot: usize) -> Option<&'static Gun> {
    row(shot_row(slot))
}

/// An enemy fired his burst of this turn, or he won an interrupt against a merc.
pub(crate) fn burst_done_set(slot: usize) {
    if (40..48).contains(&slot) {
        BURST_DONE.with(|d| d.set(d.get() | 1 << (slot - 40)));
    }
}
pub(crate) fn burst_done(slot: usize) -> bool {
    !(40..48).contains(&slot) || BURST_DONE.with(|d| d.get()) >> (slot - 40) & 1 != 0
}
/// A new turn of the enemies.
pub(crate) fn burst_done_clear() {
    BURST_DONE.with(|d| d.set(0));
}

pub fn flash_add(f: Flash, off: (i32, i32)) {
    volley(f.slot, |v| v.muzzle = Some(Muzzle { at: f.at, off, burst: !f.smoke }));
    FLASHES.with(|l| l.borrow_mut().push(f));
}
pub(crate) fn number_add(to: usize, damage: i32, sum: i32, at: (i32, i32)) {
    NUMBERS.with(|l| {
        let mut l = l.borrow_mut();
        let lane = (0..).find(|&k| !l.iter().any(|n| n.to == to && n.lane == k)).unwrap_or(0);
        l.push(HitNumber { to, damage, sum, at, lane, age: 0 });
    });
}
/// For the drawing: the numbers of the pellets and burst bullets now, oldest first.
pub fn hit_numbers() -> Vec<HitNumber> {
    NUMBERS.with(|l| l.borrow().clone())
}
/// Timer tick: the sparks, the smoke and the hit numbers run on the clock of the effect pictures.
pub(crate) fn flash_tick(step: i32) {
    NUMBERS.with(|l| {
        l.borrow_mut().retain_mut(|n| {
            n.age += step;
            n.age < NUMBER_MS
        })
    });
    FLASHES.with(|l| {
        l.borrow_mut().retain_mut(|f| {
            f.age += step;
            f.age < if f.smoke { SMOKE_MS } else { 2 * SPARK_MS }
        })
    });
}
/// For the drawing: the sparks and the smoke now.
pub fn flashes() -> Vec<Flash> {
    FLASHES.with(|l| l.borrow().clone())
}
/// For the drawing: the muzzle of the last shot of `slot`; None for a retail bullet.
pub fn muzzle(slot: usize) -> Option<Muzzle> {
    volley(slot, |v| v.muzzle)
}

/// Forget every pellet: another game is loaded.
pub fn volleys_clear() {
    crate::ai::barrels::clear();
    crate::trace::attack::clear();
    FLASHES.with(|l| l.borrow_mut().clear());
    NUMBERS.with(|l| l.borrow_mut().clear());
    burst_done_clear();
    SHOT.with(|u| u.set([0; 48]));
    ROUND.with(|u| u.set([0; 48]));
    VOLLEYS.with(|v| v.borrow_mut().iter_mut().for_each(|x| *x = Volley::default()));
}
pub(crate) fn volley_aim(slot: usize, item: u8, burst: bool, aims: &[Aim]) {
    volley(slot, |v| v.next = Some((item, burst, aims.to_vec())));
}
/// Launch: the old shot of the slot is over; is the new one a burst, and its other pellets (none = a
/// retail bullet).
pub(crate) fn volley_take(slot: usize, item: u8) -> (bool, Vec<Aim>) {
    volley(slot, |v| {
        let next = std::mem::take(v).next.filter(|n| n.0 == item && if n.1 { bursts_on() } else { roles_on() })
            .map(|n| (n.1, n.2)).unwrap_or_default();
        v.air = (!next.1.is_empty()).then(Vec::new);
        next
    })
}
/// Is the last launched shot of the slot a pellet shot?
pub(crate) fn is_volley(slot: usize) -> bool {
    volley(slot, |v| v.air.is_some())
}
/// The pellets of the shot beside the one in the record: in flight, or still in the gun (a burst).
pub(crate) fn others(slot: usize) -> usize {
    volley(slot, |v| v.others + v.queue.len())
}
/// The bullets of a burst that did not leave the gun yet.
pub fn queued(slot: usize) -> usize {
    volley(slot, |v| v.queue.len())
}
pub(crate) fn queue_set(slot: usize, queue: Vec<Pellet>) {
    volley(slot, |v| (v.queue, v.wait) = (queue, BURST_GAP));
}
/// Timer tick: the time between two bullets runs on the clock of a bullet in flight.
pub(crate) fn queue_tick(slot: usize, step: i32) {
    volley(slot, |v| v.wait -= if v.queue.is_empty() { 0 } else { step });
}
/// The next bullet of a burst, when its time came.
pub(crate) fn queue_due(slot: usize) -> bool {
    volley(slot, |v| !v.queue.is_empty() && v.wait <= 0)
}
pub(crate) fn queue_pop(slot: usize) -> Option<Pellet> {
    volley(slot, |v| {
        v.wait = BURST_GAP;
        (!v.queue.is_empty()).then(|| v.queue.remove(0))
    })
}
pub(crate) fn others_set(slot: usize, n: usize) {
    volley(slot, |v| v.others = n);
}
pub(crate) fn air_set(slot: usize, air: Vec<Pellet>) {
    volley(slot, |v| {
        v.others = air.len();
        v.air = Some(air);
    });
}
pub(crate) fn air_take(slot: usize) -> Vec<Pellet> {
    volley(slot, |v| v.air.as_mut().map(std::mem::take).unwrap_or_default())
}
/// True the first time for `bit` in a pellet shot (stat practice counts once for a shot), always true for a bullet.
pub(crate) fn once(slot: usize, bit: u8) -> bool {
    volley(slot, |v| {
        let first = v.air.is_none() || v.once & bit == 0;
        v.once |= bit;
        Some(first)
    })
    .unwrap_or(true)
}
/// Add `d` to the damage that the shot did to soldier `to`; the sum.
pub(crate) fn dealt(slot: usize, to: usize, d: i32) -> i32 {
    volley(slot, |v| {
        if let Some(e) = v.dealt.iter_mut().find(|e| e.0 == to) {
            e.1 += d;
            return e.1;
        }
        v.dealt.push((to, d));
        d
    })
}
/// For the drawing: sprite (+0x1C5) and place (+0xF6, +0x9E) of each shown pellet (+0x1C7) that the record of `slot`
/// does not hold. The caller checks that the record flies (+0x1BF = 3).
pub fn air_sprites(slot: usize) -> Vec<(u8, i16, i16)> {
    let at = |p: &Pellet, want: usize| -> u8 {
        SNAP.iter().flat_map(|&(o, n)| o..o + n).position(|o| o == want).map_or(0, |k| p[k])
    };
    volley(slot, |v| {
        v.air.iter().flatten().filter(|p| at(p, 0x1C7) != 0)
            .map(|p| (at(p, 0x1C5), i16::from_le_bytes([at(p, 0xF6), at(p, 0xF7)]), i16::from_le_bytes([at(p, 0x9E), at(p, 0x9F)])))
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{Ja1Host, Ja1World};
    use std::ffi::c_void;

    /// Insert #16242 part 1: only the nine guns of ROLES change, and only damage, range, speed and extra AP; a short table is
    /// not read past its end.
    #[test]
    fn roles_change_nine_guns() {
        let (mut it, mut wp) = (vec![7u8; 136 * 12], vec![7u8; 256 * 6]);
        apply_roles(&mut it, &mut wp, false);
        for t in 0..136usize {
            let want = match t {
                2 => Some([26, 11, 7, 1]),
                5 => Some([34, 14, 7, 1]),
                10 => Some([42, 28, 8, 3]),
                13 => Some([46, 33, 8, 3]),
                8 => Some([24, 9, 5, 2]),
                9 => Some([22, 12, 7, 2]),
                12 => Some([24, 14, 7, 2]),
                11 => Some([36, 20, 10, 2]),
                14 => Some([40, 25, 10, 2]),
                _ => None,
            };
            let (i, w) = (&it[t * 12..t * 12 + 12], &wp[t * 6..t * 6 + 6]);
            assert!(i[..11].iter().all(|&b| b == 7) && [w[0], w[1], w[4]] == [7; 3], "item {t}: another byte changed");
            assert_eq!([w[5], i[11], w[3], w[2]], want.unwrap_or([7; 4]), "item {t}");
        }
        apply_roles(&mut [0; 20], &mut [0; 20], false);
    }

    /// Insert #16342 part 4 (with #16344, #16348): the numbers of the changed guns, and each Modified gun is better than its
    /// plain gun and nowhere worse.
    #[test]
    fn numbers_of_the_burst_guns() {
        let b = |ap, first, recoil, spread| Some(Burst { ap, first, recoil, spread });
        for (id, n, aim, want) in [
            (ID_UZI, [22, 12, 9, 1], 0, b(2, 0, 1, 10)),
            (ID_THOMPSON, [30, 12, 7, 1], 0, b(2, 0, 1, 10)),
            (ID_MP5, [24, 16, 8, 2], 5, b(3, 0, 1, 10)),
            (ID_STEYR, [40, 20, 10, 2], 0, b(3, 5, 1, 6)),
            (ID_FAL, [48, 25, 9, 2], 0, b(4, 5, 2, 8)),
            (ID_SAWED, [28, 6, 7, 0], 0, None),
        ] {
            let g = GUNS.iter().find(|g| g.id == id).unwrap();
            assert_eq!(([g.damage, g.range, g.speed, g.extra_ap], g.aim, g.burst), (n, aim, want), "{}", g.name);
        }
        for (g, m) in GUNS.iter().zip(&MODS).filter(|(g, m)| g != m) {
            assert!(m.damage >= g.damage && m.range >= g.range && (m.speed, m.extra_ap, m.aim) == (g.speed, g.extra_ap, g.aim), "{}", m.name);
            let less = matches!((g.burst, m.burst), (Some(a), Some(b)) if b.recoil < a.recoil && b == Burst { recoil: b.recoil, ..a });
            assert!(less || (g.burst.is_none() && m.damage > g.damage && m.range > g.range), "{} is not better", m.name);
        }
        let role = |t: u8| ROLES.iter().find(|r| r.item == t).unwrap();
        for (plain, steel) in [(2, 5), (9, 12), (10, 13), (11, 14)] {
            let (p, m) = (role(plain), role(steel));
            assert!(m.damage > p.damage && m.range > p.range && (m.speed, m.extra_ap) == (p.speed, p.extra_ap), "item {steel}");
        }
    }

    /// Insert #16608 part 1: the tier from the level lists of sectors 49 (low), 17 (mid), 43 (high), 25 (15 templates)
    /// and an empty list; the limits 2.5 and 5 are mid.
    #[test]
    fn tier_from_levels() {
        assert_eq!(tier([1u8; 16]), Tier::Low, "sector 49");
        assert_eq!(tier([3, 3, 3, 3, 3, 3, 3, 2, 3, 3, 3, 3, 3, 3, 3, 2]), Tier::Mid, "sector 17");
        assert_eq!(tier([5, 6, 6, 6, 6, 5, 5, 5, 5, 6, 6, 6, 6, 5, 5, 5]), Tier::High, "sector 43");
        assert_eq!(tier([3, 2, 1, 3, 2, 2, 3, 3, 2, 1, 3, 2, 2, 2, 3]), Tier::Low, "sector 25");
        assert_eq!(tier([]), Tier::Low, "no template");
        assert_eq!(tier([2, 3]), Tier::Mid, "mean 2.5");
        assert_eq!(tier([5, 5]), Tier::Mid, "mean 5");
        assert_eq!(tier([5, 6]), Tier::High, "mean 5.5");
        assert_eq!(tier([2, 2, 3]), Tier::Low, "mean 2.33");
        assert_eq!(tier([2, 3, 3]), Tier::Mid, "mean 2.67");
    }

    /// Insert #16242 part 3 and #16608 part 1: the first Beretta of sector 17 (cur_sector 16) is an Uzi in a mid or
    /// high load; a low load, another sector, no Beretta or the switch off: none.
    #[test]
    fn one_map_beretta_is_an_uzi() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old = crate::fanfix::extra_mask();
        crate::fanfix::extra_set(1 << (BURST - 1));
        for (tier, want) in [(Tier::Mid, vec![(16, 2)]), (Tier::High, vec![(16, 2)]), (Tier::Low, vec![])] {
            let got: Vec<_> = (0..60)
                .filter_map(|s| map_uzi(s, tier, [0u8, 4, 3, 3].into_iter()).map(|i| (s, i)))
                .collect();
            assert_eq!(got, want, "tier {tier:?}");
        }
        assert_eq!(map_uzi(16, Tier::Mid, [1u8, 4].into_iter()), None);
        crate::fanfix::extra_set(0);
        assert_eq!(map_uzi(16, Tier::Mid, [0u8, 4, 3, 3].into_iter()), None, "switch off");
        crate::fanfix::extra_set(old);
    }

    /// Insert #16297 part 3, #16608 part 1 and #17130 part 2: a place gives the same gun for one seed; about 2 of 5 guns
    /// of a mid or high load are the step up of the table, another seed gives another map. A low load, a gun that is not
    /// in the table of its tier, or the switch off: none.
    #[test]
    fn campaign_seed_picks_the_map_guns() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old = (crate::fanfix::extra_mask(), campaign());
        crate::fanfix::extra_set(1 << (GUN_ROLES - 1) | 1 << (MORE_GUNS - 1));
        let map = |seed: u32, gun: u8, tier| {
            campaign_set(seed);
            (0..60)
                .flat_map(|s| (0..50).map(move |i| map_place(s, i)))
                .map(|p| placed_gun(p, gun, tier))
                .collect::<Vec<_>>()
        };
        for gun in 0..=15u8 {
            for tier in [Tier::Mid, Tier::High] {
                let want = match gun {
                    2 => Some(ID_THOMPSON),
                    3 => Some(ID_MP5),
                    4 => Some(ID_PYTHON),
                    10 if tier == Tier::High => Some(ID_FAL),
                    11 if tier == Tier::High => Some(ID_STEYR),
                    _ => None,
                }
                .map(|id| mark_of(id, false));
                let a = map(1234, gun, tier);
                let n = a.iter().flatten().count();
                assert!(a.iter().flatten().all(|&m| Some(m) == want), "{tier:?}, gun {gun}");
                assert!(if want.is_none() { n == 0 } else { (1080..1320).contains(&n) }, "{tier:?}, gun {gun}: {n} of 3000");
                assert_eq!(a, map(1234, gun, tier));
                assert!(want.is_none() || a != map(1235, gun, tier), "{tier:?}, gun {gun}");
                assert!(a.iter().flatten().all(|&m| of(gun, m).is_some_and(|g| g.base == gun)));
                // one place, 2000 campaigns: only this pair
                let seeds = (0..2000).filter_map(|k| { campaign_set(k); placed_gun(map_place(33, 4), gun, tier) }).collect::<Vec<_>>();
                assert!(seeds.iter().all(|&m| Some(m) == want), "{tier:?}, gun {gun}, 2000 seeds");
                assert!(if want.is_none() { seeds.is_empty() } else { (700..900).contains(&seeds.len()) }, "{tier:?}, gun {gun}: {}", seeds.len());
            }
            assert!(map(1234, gun, Tier::Low).iter().all(Option::is_none), "low, gun {gun}");
        }
        for off in [1 << (GUN_ROLES - 1), 1 << (MORE_GUNS - 1), 0] {
            crate::fanfix::extra_set(off);
            assert!((0..15).all(|g| map(1234, g, Tier::High).iter().all(Option::is_none)), "mask {off:#x}");
        }
        crate::fanfix::extra_set(old.0);
        campaign_set(old.1);
    }

    /// Insert #16420: the FN FAL came in and the Snub went out, and the guns at the places of the other boxes stay: the
    /// sums (FNV of 3000 places) come from a1493792, before the change. Not in the list: the .38 (1) and the M14 (10).
    /// Insert #16608 part 1: the tier is mid. Insert #17130 part 2 kept the places of the .45, the 9 mm and the .357, which
    /// have one new gun each; the Shotgun (8) and, in a mid load, the M16 (11) stay retail now, as the 9 always did.
    #[test]
    fn the_other_boxes_keep_their_map_guns() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old = (crate::fanfix::extra_mask(), campaign());
        crate::fanfix::extra_set(1 << (GUN_ROLES - 1) | 1 << (MORE_GUNS - 1));
        let sum = |seed: u32, gun: u8| {
            campaign_set(seed);
            let places = (0..60).flat_map(|s| (0..50).map(move |i| map_place(s, i)));
            places.fold(0xCBF2_9CE4_8422_2325u64, |h, p| {
                (h ^ placed_gun(p, gun, Tier::Mid).unwrap_or(0) as u64).wrapping_mul(0x100_0000_01B3)
            })
        };
        let got = [2u8, 3, 4, 8, 9, 11].map(|g| (g, [7, 1234].map(|s| sum(s, g))));
        crate::fanfix::extra_set(old.0);
        campaign_set(old.1);
        let want = [
            (2, [15303717035554803461, 11658040773145440851]),
            (3, [1984891123130130565, 7311232716600889851]),
            (4, [2679639802760234757, 3218617551860574503]),
            (8, [1049713259462413189, 1049713259462413189]),
            (9, [1049713259462413189, 1049713259462413189]),
            (11, [1049713259462413189, 1049713259462413189]),
        ];
        assert_eq!(got, want);
    }

    /// Insert #17130 part 3: in each campaign the 9 guns lie in 9 different sectors, each in its zone, and each sector of
    /// a zone comes up. The same seed gives the same sectors. The gun is full, in condition 70 to 90, with its mark; 3
    /// normal boxes fit it. The switch off gives none. No place of a find meets a map or crate place.
    #[test]
    fn each_new_gun_has_one_sure_find() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old = (crate::fanfix::extra_mask(), campaign());
        crate::fanfix::extra_set(1 << (GUN_ROLES - 1) | 1 << (MORE_GUNS - 1));
        let zone = |id: u8| -> &[u8] {
            match id {
                ID_WINCHESTER | ID_SAWED => &[19, 28, 30, 39, 47, 48, 49, 50, 58, 59],
                ID_THOMPSON | ID_SHARPS | ID_PYTHON => &[26, 45, 46],
                ID_MP5 => &[17, 34, 44],
                ID_REMINGTON | ID_STEYR | ID_FAL => &[1, 2, 12, 13, 21, 23, 33, 51],
                _ => panic!("gun {id}"),
            }
        };
        let mut seen = std::collections::BTreeSet::new();
        let mut conditions = std::collections::BTreeSet::new();
        for seed in 0..500 {
            campaign_set(seed);
            let at: Vec<usize> = (0..9).map(find_sector).collect();
            let finds: Vec<(usize, usize)> = (0..60).filter_map(|s| find_in(s).map(|f| (s, f))).collect();
            assert_eq!(finds.len(), 9, "seed {seed}: two guns in one sector: {at:?}");
            assert!(finds.iter().all(|&(s, f)| at[f] == s && zone(FINDS[f].id).contains(&(s as u8 + 1))), "seed {seed}: {at:?}");
            seen.extend(finds.iter().map(|&(s, f)| (FINDS[f].id, s)));
            for f in 0..9 {
                let (g, b) = (find_gun(f, 6), find_boxes(f).unwrap());
                assert_eq!(of(g[0], g[8]).map(|x| x.id), Some(FINDS[f].id));
                let ammo = match FINDS[f].id {
                    ID_WINCHESTER | ID_SHARPS => 0x36,
                    ID_THOMPSON => 0x37,
                    ID_MP5 => 0x38,
                    ID_PYTHON => 0x39,
                    ID_SAWED => 0x3B,
                    ID_REMINGTON | ID_FAL => 0x3C,
                    _ => 0x3D,
                };
                conditions.extend([g[2], b[2]]);
                assert_eq!((g, b), ([g[0], 6, g[2], 0, 0, 0, 0, 0, g[8], 0, 0, 0], [ammo, 3, b[2], 0, 0, 0, 0, 0, b[2], b[2], 0, 0]));
            }
        }
        let all: std::collections::BTreeSet<_> = FINDS.iter().flat_map(|x| zone(x.id).iter().map(|&s| (x.id, s as usize - 1))).collect();
        assert_eq!((seen, FINDS.iter().map(|x| x.id).collect::<std::collections::BTreeSet<_>>().len()), (all, 9), "each gun in each sector of its zone");
        assert!(conditions.iter().copied().eq(70..=90), "each condition from 70 to 90 comes up: {conditions:?}");
        campaign_set(1234);
        let a: Vec<usize> = (0..9).map(find_sector).collect();
        campaign_set(1);
        campaign_set(1234);
        assert_eq!(a, (0..9).map(find_sector).collect::<Vec<_>>());
        for off in [1 << (GUN_ROLES - 1), 1 << (MORE_GUNS - 1), 0] {
            crate::fanfix::extra_set(off);
            assert!((0..60).all(|s| find_in(s).is_none()), "mask {off:#x}");
        }
        assert_eq!((0..9).flat_map(|f| [find_bit(f, false), find_bit(f, true)]).fold(0, |a, b| { assert_eq!(a & b, 0); a | b }), FIND_BITS);
        // A save keeps only the seed, so these numbers must stay: another number moves the guns of a running campaign.
        assert_eq!([map_place(3, 5), crate_place(2, 7), find_place(2, 3)], [0xC5, 0x100_2007, 0x200_0023]);
        // Places: map (s < 60, i < 64), crate (n < 100, t < 3136) and find (f < 9, k < 4), each and + (1 << 28).
        let mut all = std::collections::BTreeSet::new();
        for p in (0..60).flat_map(|s| (0..64).map(move |i| map_place(s, i)))
            .chain((0..100).flat_map(|n| (0..3136).map(move |t| crate_place(n, t))))
            .chain((0..9).flat_map(|f| (0..4).map(move |k| find_place(f, k))))
        {
            let (a, b) = (all.insert(p), all.insert(p + (1 << 28)));
            assert!(a && b, "place {p:#x} meets another");
        }
        crate::fanfix::extra_set(old.0);
        campaign_set(old.1);
    }

    /// Insert #16297 part 3 and #16608 part 2: which guns enemies get, by level (+0x192) (pick 0, 1, .. after a first
    /// draw of 0). Level 2: none and no draw for every gun. Level 3: every gun of the box except the
    /// FN FAL and the Steyr AUG (Insert #17130 part 2), which no level has.
    #[test]
    fn enemies_get_new_guns() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old = crate::fanfix::extra_mask();
        let more = 1u64 << (GUN_ROLES - 1) | 1 << (MORE_GUNS - 1);
        let ids = |level: u8, gun: u8| -> Vec<u8> {
            let mut v = vec![];
            for k in 0..8 {
                let mut n = 0;
                let m = enemy_gun(level, gun, |max| { n += 1; if n == 1 { 0 } else { k.min(max - 1) } });
                v.extend(m.map(|m| (m - MARK_FIRST) / 4));
            }
            v.dedup();
            v
        };
        crate::fanfix::extra_set(more);
        let want3: [&[u8]; 8] = [&[1, 2, 3], &[4], &[6], &[3], &[7], &[], &[8], &[]];
        for (gun, w) in [1, 2, 3, 4, 8, 9, 10, 11].into_iter().zip(want3) {
            assert_eq!(ids(3, gun), w, "level 3, gun {gun}");
            assert_eq!(ids(2, gun), Vec::<u8>::new(), "level 2, gun {gun}");
            assert_eq!(enemy_gun(2, gun, |_| panic!("a draw for a level 2 enemy, gun {gun}")), None, "level 2, gun {gun}");
            assert_eq!(enemy_gun(1, gun, |_| panic!("a draw for a level 1 enemy, gun {gun}")), None, "level 1, gun {gun}");
        }
        for (level, gun) in (0..=255u8).flat_map(|l| (0..=15u8).map(move |g| (l, g))) {
            assert!(ids(level, gun).iter().all(|i| ![ID_FAL, ID_STEYR].contains(i)), "level {level}, gun {gun}");
        }
        assert_eq!(enemy_gun(3, 1, |_| 1), None, "1 in 4");
        // Insert #16427 and #16608 part 2: the Sawed-off is the only new gun of the 12 gauge box at level 3 (no second
        // draw); at level 2 a Shotgun stays, with no draw.
        assert_eq!(enemy_gun(3, 8, |_| 0), Some(mark_of(ID_SAWED, false)), "level 3");
        crate::fanfix::extra_set(more | 1 << (BURST - 1));
        assert_eq!(enemy_gun(3, 3, |_| 0), Some(UZI_MARK), "level 3, Beretta, burst");
        assert_eq!(enemy_gun(2, 3, |_| panic!("a draw for a level 2 Beretta")), None, "level 2, Beretta, burst");
        crate::fanfix::extra_set(1 << (GUN_ROLES - 1));
        assert_eq!(enemy_gun(20, 1, |_| panic!("a draw with the switch off")), None);
        crate::fanfix::extra_set(1 << (BURST - 1));
        assert_eq!(enemy_gun(20, 1, |_| panic!("a draw with more_guns off, burst on")), None, "burst alone");
        assert_eq!(enemy_gun(3, 3, |_| 0), Some(UZI_MARK), "burst alone, Beretta");
        crate::fanfix::extra_set(old);
    }

    /// The pistols of Quick Draw: the retail ones, the Uzi and the Python.
    #[test]
    fn pistols() {
        assert_eq!((0..=255).filter(|&t| is_pistol(t)).collect::<Vec<_>>(), [1, 2, 3, 4, 5, 6, 7, 139, 143, 144, 150, 154, 155]);
    }

    /// Insert #16342 part 2: the Sharps, the Winchester 66, the Thompson and the MP5 pose as a long gun, plain,
    /// set to burst or Modified. Every other gun, and all of them with their switch off, poses by its type.
    #[test]
    fn poses() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old = crate::fanfix::extra_mask();
        let all = [GUN_ROLES, BURST, MORE_GUNS, ATTACHMENTS].iter().fold(0, |m, k| m | 1u64 << (k - 1));
        for (mask, long) in [(all, true), (all & !(1 << (ATTACHMENTS - 1)), true), (all & !(1 << (MORE_GUNS - 1)), false), (0, false)] {
            crate::fanfix::extra_set(mask);
            for g in rows() {
                let want = match g.id {
                    ID_SHARPS | ID_WINCHESTER | ID_THOMPSON | ID_MP5 if long => SHOTGUN,
                    ID_SAWED if long => HANDGUN_POSE,
                    _ => g.base,
                };
                for b in 0..4 {
                    if b & 1 == 0 || g.burst.is_some() {
                        assert_eq!(pose(g.base, MARK_FIRST + 4 * g.id + b), want, "{}, bits {b}, mask {mask:#x}", g.name);
                    }
                }
            }
            for t in 0..UZI_TYPE {
                assert_eq!((pose(t, 0), pose(t, 100)), (t, t));
            }
        }
        crate::fanfix::extra_set(old);
    }

    /// The host of the jam test: every draw is the worst one, and counted.
    #[derive(Default)]
    struct Log {
        draws: u32,
    }
    unsafe extern "C" fn worst(ctx: *mut c_void, n: i32) -> i32 {
        (*(ctx as *mut Log)).draws += 1;
        if n == 100 { 99 } else { 0 }
    }
    unsafe extern "C" fn call(_: *mut c_void, _: i32, _: *const i32, _: i32, _: *mut u8, _: i32) -> u32 {
        0
    }

    /// Gun jam (op 68) at the worst draws: with the switch on the .38, the .357 and the Modified .357 do not jam (and
    /// draw nothing), every other gun does; off: all 14 jam. A revolver that is jammed still rolls to clear.
    #[test]
    fn revolvers_never_jam() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let jam = |on: bool, item: u8, rounds: i8| -> (i8, u32) {
            let mut sol = vec![0u8; 48 * 0x200];
            (sol[0], sol[1], sol[2]) = (item, rounds as u8, 20);
            let types = vec![0u8; crate::perks::item_types_len()];
            let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
            w.soldiers = sol.as_mut_ptr();
            w.item_types = types.as_ptr();
            let mut log = Log::default();
            let host = Ja1Host { ctx: &mut log as *mut Log as *mut c_void, random: Some(worst), call: Some(call), host_ops: !0 };
            let old = crate::fanfix::extra_mask();
            crate::fanfix::extra_set(if on { 1 << (GUN_ROLES - 1) } else { 0 });
            crate::ai::click::ja1_gun_jam(&mut *w, &host, 0);
            crate::fanfix::extra_set(old);
            (sol[1] as i8, log.draws)
        };
        for item in 1..=14u8 {
            let sure = matches!(item, 1 | 4 | 7);
            assert_eq!(jam(false, item, 5), (-5, 2), "off, item {item}");
            assert_eq!(jam(true, item, 5), if sure { (5, 0) } else { (-5, 2) }, "on, item {item}");
            assert_eq!(jam(true, item, -5).1, jam(false, item, -5).1, "jammed item {item}: the clear roll changed");
            assert!(jam(true, item, -5).1 > 0);
        }
    }

    /// The event log records of Gun jam: a jam, a failed try, a good try (`ev jam`, `ev unjam`). No try changes the
    /// condition, and the log changes no draw. Slot 7: other tests use other slots.
    #[test]
    fn jam_records() {
        use crate::trace::{set_rolls, take_rolls, Roll};
        unsafe extern "C" fn best(_: *mut c_void, _: i32) -> i32 {
            0
        }
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old = crate::fanfix::extra_mask();
        crate::fanfix::extra_set(1 << (BURST - 1));
        let run = |rounds: i8, good: bool| {
            let mut sol = vec![0u8; 48 * 0x200];
            let e = 7 * 0x200;
            (sol[e], sol[e + 1], sol[e + 2], sol[e + 8]) = (BERETTA, rounds as u8, 20, UZI_MARK);
            let types = vec![0u8; crate::perks::item_types_len()];
            let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
            w.soldiers = sol.as_mut_ptr();
            w.item_types = types.as_ptr();
            let mut log = Log::default();
            let host = Ja1Host { ctx: &mut log as *mut Log as *mut c_void, random: Some(if good { best } else { worst }), call: Some(call), host_ops: !0 };
            take_rolls();
            crate::ai::click::ja1_gun_jam(&mut *w, &host, 7);
            let got: Vec<Roll> = take_rolls().into_iter().filter(|r| matches!(r, Roll::Jam { by: 7, .. } | Roll::Unjam { by: 7, .. } | Roll::Held { by: 7, .. })).collect();
            (sol[e + 1] as i8, sol[e + 2], got)
        };
        set_rolls(true);
        let held = Roll::Held { by: 7, n: 0xFF, id: 0 }; // (no bullet left the gun)
        assert_eq!(run(5, false), (-5, 20, vec![Roll::Jam { by: 7, gun: UZI_TYPE, cond: 20 }, held]), "a jam");
        assert_eq!(run(5, true), (5, 20, vec![]), "no jam");
        assert_eq!(run(-5, false), (-5, 20, vec![Roll::Unjam { by: 7, gun: UZI_TYPE, cond: 20, ok: false }, held]), "a failed try");
        assert_eq!(run(-5, true), (5, 20, vec![Roll::Unjam { by: 7, gun: UZI_TYPE, cond: 20, ok: true }]), "a good try");
        set_rolls(false);
        assert_eq!(run(5, false), (-5, 20, vec![]), "off: no record");
        crate::fanfix::extra_set(old);
    }

    /// The tip of the gun lies in the direction that the soldier faces (1 = north, then clockwise), from the middle of the
    /// eight tips: at most 30 degrees off.
    #[test]
    fn tips_follow_the_facing() {
        for tips in TIPS {
            let sum = tips.iter().fold((0, 0), |a, t| (a.0 + t.0, a.1 + t.1));
            for (k, t) in tips.iter().enumerate() {
                let (x, y) = (t.0 as f64 - sum.0 as f64 / 8.0, t.1 as f64 - sum.1 as f64 / 8.0);
                let off = (x.atan2(-y).to_degrees() - 45.0 * k as f64 + 540.0).rem_euclid(360.0) - 180.0;
                assert!(off.abs() <= 30.0, "facing {}: {t:?} is {off:.0} degrees off", k + 1);
            }
        }
    }

    /// The marks of one slot: set twice is set, and no other slot changes.
    #[test]
    fn marks_belong_to_one_slot() {
        volleys_clear();
        for _ in 0..2 {
            shot_set(5, UZI_TYPE);
            burst_done_set(43);
        }
        shot_set(47, UZI_TYPE);
        assert_eq!((0..48).filter(|&s| shot_gun(s).is_some()).collect::<Vec<_>>(), [5, 47]);
        assert_eq!((40..48).filter(|&s| burst_done(s)).collect::<Vec<_>>(), [43]);
        shot_set(5, BERETTA);
        shot_set(5, BERETTA);
        assert_eq!((0..48).filter(|&s| shot_gun(s).is_some()).collect::<Vec<_>>(), [47]);
        volleys_clear();
    }

    /// The spark of a burst lives 100 ms, buckshot smoke 450 ms.
    #[test]
    fn spark_is_short_and_smoke_is_long() {
        volleys_clear();
        for smoke in [false, true] {
            flash_add(Flash { slot: 1, at: (0, 0), dir: (1, 0), smoke, age: 0 }, (0, 0));
        }
        let left = || flashes().iter().map(|f| f.smoke).collect::<Vec<_>>();
        flash_tick(99);
        assert_eq!(left(), [false, true]);
        flash_tick(1);
        assert_eq!(left(), [true]);
        flash_tick(349);
        assert_eq!(left(), [true]);
        flash_tick(1);
        assert!(left().is_empty());
        volleys_clear();
    }

    /// The pellets that fly beside the one in the record: sprite, column and row of each shown one, nothing of another slot.
    #[test]
    fn shown_pellets_reach_the_drawing() {
        let pellet = |shown: u8, sprite: u8, x: i16, y: i16| {
            let mut p = [0xEEu8; SNAP_LEN];
            for (o, b) in [(0x9E, y.to_le_bytes()), (0xF6, x.to_le_bytes()), (0x1C5, [sprite, 0xEE])] {
                for (i, v) in b.into_iter().enumerate() {
                    p[SNAP.iter().flat_map(|&(o, n)| o..o + n).position(|q| q == o + i).unwrap()] = v;
                }
            }
            p[SNAP.iter().flat_map(|&(o, n)| o..o + n).position(|q| q == 0x1C7).unwrap()] = shown;
            p
        };
        volleys_clear();
        air_set(5, vec![pellet(1, 9, 700, -3), pellet(0, 8, 600, 40), pellet(2, 7, -2, 500)]);
        assert_eq!(air_sprites(5), [(9, 700, -3), (7, -2, 500)]);
        assert!(air_sprites(6).is_empty());
        volleys_clear();
    }

    /// Insert #16297 part 1: each gun of the table, each of its marks. Every mark is above a condition and below a trap
    /// (-100), no two guns share an entry, a gun without burst has no burst mark, Modified keeps the gun, key B changes only
    /// the mode, and the entry is a retail gun with its switch off. The Python follows the base type (its box).
    #[test]
    fn one_mark_per_gun() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old = crate::fanfix::extra_mask();
        let bit = |id: u32| 1u64 << (id - 1);
        let all = bit(GUN_ROLES) | bit(BURST) | bit(MORE_GUNS);
        let mut seen = std::collections::HashSet::new();
        for (k, g) in GUNS.iter().enumerate() {
            let own = if k == 0 { bit(BURST) } else { bit(GUN_ROLES) | bit(MORE_GUNS) };
            for modified in [false, true] {
                crate::fanfix::extra_set(own);
                let m = mark_of(g.id, modified);
                let case = format!("{} mark {m:#x}", g.name);
                assert!((101..=154).contains(&m), "{case}");
                assert!(seen.insert((g.base, m)), "{case}: two guns");
                assert_eq!((shown(g.base, m), of(g.base, m)), (UZI_TYPE + k as u8, Some(g)), "{case}");
                assert_eq!((is_modified(g.base, m), burst_set(g.base, m), stale_mark(m)), (modified, false, true), "{case}");
                assert_eq!(mode_flip(g.base, m), g.burst.as_ref().map(|_| m + 1), "{case}: key B");
                assert_eq!(of(g.base, m + 1).is_some(), g.burst.is_some(), "{case}: burst mark");
                if g.burst.is_some() {
                    assert_eq!((mode_flip(g.base, m + 1), shown(g.base, m + 1)), (Some(m), UZI_TYPE + k as u8), "{case}");
                    assert_eq!((is_modified(g.base, m + 1), burst_set(g.base, m + 1)), (modified, true), "{case}");
                    assert_eq!([2, 3].map(|n| burst_armed(g.base, n, m + 1)), [false, true], "{case}: rounds");
                }
                assert_eq!(of(12, m), None, "{case}: on another base type");
                // Each switch that it needs, off.
                for off in [BURST, GUN_ROLES, MORE_GUNS] {
                    crate::fanfix::extra_set(all & !bit(off));
                    let on = own & bit(off) == 0;
                    assert_eq!((of(g.base, m).is_some(), stale_mark(m)), (on, on), "{case}: X{off} off");
                }
            }
        }
        crate::fanfix::extra_set(all);
        assert_eq!((mark_of(ID_UZI, false), UZI_MARK + 1), (UZI_MARK, BURST_MARK), "saves of package A");
        let free = (0..=255u8).filter(|&b| stale_mark(b)).all(|b| (101..=154).contains(&b));
        assert!(free && [0, 100, 101, 156, 255].iter().all(|&b| (1..=14).all(|t| shown(t, b) == t)));
        assert!(row(138).is_none() && row(STORE_TYPES as u8).is_none());
        crate::fanfix::extra_set(old);
    }

    /// Insert #16297 part 2: only a marked Python takes a second box, and its own box comes first.
    #[test]
    fn only_the_watersnake_takes_two_boxes() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old = crate::fanfix::extra_mask();
        let all = 1u64 << (GUN_ROLES - 1) | 1 << (BURST - 1) | 1 << (MORE_GUNS - 1);
        for on in [all, 0] {
            crate::fanfix::extra_set(on);
            for g in &GUNS {
                for m in [mark_of(g.id, false), mark_of(g.id, true)] {
                    let want = match (g.name, g.base) {
                        ("Python", 1) if on != 0 => vec![1, MAGNUM],
                        ("Python", MAGNUM) if on != 0 => vec![MAGNUM, 1],
                        _ => vec![g.base],
                    };
                    assert_eq!(bases(g.base, m).collect::<Vec<_>>(), want, "{} {m:#x}, switches {on:#x}", g.name);
                }
            }
            assert!((0..UZI_TYPE).all(|t| bases(t, 0).eq([t])), "retail items");
        }
        crate::fanfix::extra_set(old);
    }

    /// A new gun has its own jam rule and pellets, not those of its base gun.
    #[test]
    fn jams_and_pellets_of_the_row() {
        let of_name = |n: &str| UZI_TYPE + GUNS.iter().position(|g| g.name == n).unwrap() as u8;
        let sure: Vec<_> = GUNS.iter().enumerate().filter(|(k, _)| never_jams(UZI_TYPE + *k as u8)).map(|(_, g)| g.name).collect();
        assert_eq!(sure, ["Python", "Python"]);
        assert_eq!((pellets(of_name("Sawed-off")), pellets(of_name("Uzi 9mm")), pellets(8)), (Some((4, 22)), None, Some((4, 8))));
        // Insert #16427: the Sawed-off hits hard close up
        let g = GUNS.iter().find(|g| g.name == "Sawed-off").unwrap();
        assert_eq!((g.id, g.base, g.damage, g.range, g.speed, g.extra_ap), (ID_SAWED, 8, 28, 6, 7, 0));
    }

    /// Insert #16420 part 1: the FN FAL (row 1, id 12): its marks, its numbers beside the M14, its Modified form.
    #[test]
    fn the_fn_fal() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old = crate::fanfix::extra_mask();
        crate::fanfix::extra_set([GUN_ROLES, MORE_GUNS, ATTACHMENTS].iter().fold(0, |m, x| m | 1 << (x - 1)));
        assert_eq!((mark_of(12, false), mark_of(12, true)), (0x96, 0x98));
        let (g, m) = (of(10, 0x96).unwrap(), of(10, 0x98).unwrap());
        assert_eq!((g.name, [g.damage, g.range, g.speed, g.extra_ap], g.aim, g.burst, g.pellets, g.never_jams), ("FN FAL", [48, 25, 9, 2], 0, burst(4, 5, 2, 8), None, false));
        assert_eq!((m.name, [m.damage, m.range, m.speed, m.extra_ap], m.burst, m.never_jams), ("Mod. FN FAL", [48, 25, 9, 2], burst(4, 5, 0, 8), false));
        assert_eq!((shown(10, 0x96), shown(10, 0x98), pose(10, 0x96), is_pistol(140)), (140, 151, 10, false));
        assert!(KITS.iter().all(|k| k.2 != ID_FAL && k.2 != ID_SNUB) && GUNS.iter().all(|g| g.id != ID_SNUB));
        crate::fanfix::extra_set(old);
    }

    /// Insert #16420 part 1: an old save's Snub is a plain .38 with every set of switches, also before `retire` ran; only
    /// a .38 with one of its 4 marks changes. Every other gun of ours, plain, Modified or set to burst, and the gun kit stay.
    #[test]
    fn the_snub_is_gone() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old = crate::fanfix::extra_mask();
        for mask in [0, u64::MAX >> 1] {
            crate::fanfix::extra_set(mask);
            for b8 in 0x66..=0x69 {
                assert_eq!((shown(1, b8), store_type(1, b8), kept_mark(1, b8), stale_mark(b8), never_jams(shown(1, b8))), (1, 1, 0, false, true), "{b8:#x}");
            }
        }
        for t in 0..=255u8 {
            for b8 in 0..=255u8 {
                let mut e = [7u8; 24];
                (e[0], e[8], e[12], e[20]) = (t, b8, t, b8);
                let snub = t == 1 && (0x66..=0x69).contains(&b8);
                let want = if snub { 0 } else { b8 };
                assert_eq!((retire(&mut e), e[8], e[20]), (2 * snub as usize, want, want), "{t} {b8:#x}");
                assert!(e.iter().enumerate().all(|(i, &x)| [0, 8, 12, 20].contains(&i) || x == 7) && (e[0], e[12]) == (t, t));
            }
        }
        crate::fanfix::extra_set(old);
    }

    /// An Uzi shows as type 139; a plain Beretta, another gun with the same byte and the switch off show their own type.
    #[test]
    fn an_uzi_shows_as_its_own_type() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old = crate::fanfix::extra_mask();
        for (on, want) in [(true, [UZI_TYPE, 3, 5]), (false, [3, 3, 5])] {
            crate::fanfix::extra_set(if on { 1 << (BURST - 1) } else { 0 });
            assert_eq!([shown(3, UZI_MARK), shown(3, 0), shown(5, UZI_MARK)], want, "on {on}");
        }
        crate::fanfix::extra_set(old);
    }

    /// Insert #16340 part 3: the gun kit is a row of its own for the cards and the store, and no gun. Its mark is no mark of
    /// a gun, only an oil can with it is a kit, and the mark stays in a save with the switch off.
    #[test]
    fn gun_kit_is_a_marked_oil_can() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old = crate::fanfix::extra_mask();
        let all = [GUN_ROLES, BURST, MORE_GUNS, ATTACHMENTS, GUN_KIT].iter().fold(0u64, |m, &x| m | 1 << (x - 1));
        assert_eq!((KIT_ROW, KIT_MARK, STORE_TYPES, crate::fanfix::EXTRA_KEYS[GUN_KIT as usize - 1]), (162, 0x92, 163, "gun_kit"));
        assert!(rows().all(|g| (0..4).all(|k| mark_of(g.id, false) + k != KIT_MARK)), "a gun has the mark");
        for (mask, on) in [(all, true), (1 << (GUN_KIT - 1), true), (all & !(1 << (GUN_KIT - 1)), false), (0, false)] {
            crate::fanfix::extra_set(mask);
            let row = if on { KIT_ROW } else { KIT_BASE };
            assert_eq!((shown(KIT_BASE, KIT_MARK), store_type(KIT_BASE, KIT_MARK), stale_mark(KIT_MARK)), (row, row, on), "{mask:#x}");
            assert_eq!((from_store(KIT_ROW), kept_mark(KIT_BASE, KIT_MARK), kept_mark(KIT_BASE, 0)), ((KIT_BASE, KIT_MARK), KIT_MARK, 0));
            assert_eq!((store_shown(KIT_ROW), row_fit(STEEL, KIT_ROW).is_some()), (KIT_ROW, false));
            assert!(of(KIT_BASE, KIT_MARK).is_none() && self::row(KIT_ROW).is_none());
            for (t, m) in [(KIT_BASE, 0u8), (KIT_BASE, 100), (KIT_BASE, KIT_MARK + 1), (0x55, KIT_MARK), (1, KIT_MARK)] {
                assert_eq!((shown(t, m), kept_mark(t, m)), (t, 0), "type {t:#x} mark {m:#x}");
            }
        }
        crate::fanfix::extra_set(old);
    }

    /// Insert #16340 part 1: the rules of the gun that a dead enemy drops. Insert #17130 part 2: a gun of ours
    /// drops 1 time in 3, less worn, with one ammo box.
    #[test]
    fn gun_drop_rules() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old = crate::fanfix::extra_mask();
        let hand = |t: u8, mark: u8| [t, 13, 91, 1, 2, 3, 4, 5, mark, 6, 7, 8];
        let on = 1u64 << (GUN_DROP - 1);
        // the answer and the ranges drawn; the draws are 0 (he drops) and then `c`
        let get = |mask: u64, h: [u8; 12], p: [u8; 3], first: i32, c: i32| {
            crate::fanfix::extra_set(mask);
            let mut log = vec![];
            let e = dropped_gun(&h, p, |n| { log.push(n); if log.len() == 1 { first } else { c } });
            (e, log)
        };
        // every gun, and only a gun; worn 20..50, empty, the other bytes 0
        for t in 0..=255u8 {
            for (c, cond) in [(0, 20), (30, 50)] {
                let want = if (1..=14).contains(&t) { (Some(([t, 0, cond, 0, 0, 0, 0, 0, 0, 0, 0, 0], None)), vec![10, 31]) } else { (None, vec![]) };
                assert_eq!(get(on, hand(t, 0), [0; 3], 0, c), want, "item {t}");
            }
        }
        // 9 in 10 keep it
        for first in 1..10 {
            assert_eq!(get(on, hand(3, 0), [0; 3], first, 0), (None, vec![10]));
        }
        // a gun in pocket 7, 8 or 9 drops anyway: no second one; another item there does not matter
        for k in 0..3 {
            for t in [1, 14] {
                let mut p = [0x36, 0x42, 0x63];
                p[k] = t;
                assert_eq!(get(on, hand(3, 0), p, 0, 0), (None, vec![]), "pocket {}", 7 + k);
            }
        }
        assert!(get(on, hand(3, 0), [0x36, 0x42, 15], 0, 0).0.is_some());
        // the mark goes with the gun, the burst setting does not; a mark of another box is no mark. With the guns off it
        // counts as the retail gun; with them on it is less worn and has its box.
        let guns = on | [GUN_ROLES, BURST, MORE_GUNS, ATTACHMENTS].iter().fold(0, |m, k| m | 1u64 << (k - 1));
        for g in &GUNS {
            let ammo = [(1, 0x36), (2, 0x37), (3, 0x38), (4, 0x39), (8, 0x3B), (10, 0x3C), (11, 0x3D)].into_iter().find(|b| b.0 == g.base).unwrap().1;
            for (m, b) in [(0, 0), (0, 1), (2, 0), (2, 1)] {
                let k = mark_of(g.id, false) + m;
                let gun = |c| [g.base, 0, c, 0, 0, 0, 0, 0, k, 0, 0, 0];
                let what = format!("{} +{}", g.name, m + b);
                assert_eq!(get(on, hand(g.base, k + b), [0; 3], 0, 30), (Some((gun(50), None)), vec![10, 31]), "{what}, guns off");
                crate::fanfix::extra_set(guns);
                if of(g.base, k + b).is_some() {
                    for (c, worn, whole) in [(0, 40, 70), (30, 70, 100)] {
                        let want = Some((gun(worn), Some([ammo, 1, whole, 0, 0, 0, 0, 0, 0, 0, 0, 0])));
                        assert_eq!(get(guns, hand(g.base, k + b), [0; 3], 0, c), (want, vec![3, 31, 31]), "{what}");
                    }
                    for first in [1, 2] {
                        assert_eq!(get(guns, hand(g.base, k + b), [0; 3], first, 0), (None, vec![3]), "{what}");
                    }
                    assert_eq!(get(guns, hand(g.base, k + b), [0, 1, 0], 0, 0), (None, vec![]), "{what}, a gun in a pocket");
                    assert_eq!(get(guns & !on, hand(g.base, k + b), [0; 3], 0, 0), (None, vec![]), "{what}, gun drop off");
                }
            }
        }
        for t in 1..=14 {
            assert_eq!(get(guns, hand(t, 0), [0; 3], 0, 0), (Some(([t, 0, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0], None)), vec![10, 31]), "retail {t}, guns on");
        }
        assert_eq!(get(on, hand(5, UZI_MARK), [0; 3], 0, 0).0.unwrap().0[8], 0);
        // off: nothing is drawn, whatever the other switches are
        assert_eq!(get(!on, hand(3, 0), [0; 3], 0, 0), (None, vec![]));
        // the rate and the range with a real sequence
        for (mark, rate, worn) in [(0, 1850..2150, (20, 50)), (mark_of(ID_MP5, false), 6400..6930, (40, 70))] {
            crate::fanfix::extra_set(guns);
            let mut x = 1u64;
            let mut rnd = |n: i32| { x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); ((x >> 33) % n as u64) as i32 };
            let got: Vec<_> = (0..20000).filter_map(|_| dropped_gun(&hand(3, mark), [0; 3], &mut rnd)).collect();
            assert!(rate.contains(&got.len()), "mark {mark}: {} of 20000", got.len());
            let span = |v: Vec<u8>| (v.iter().min().copied(), v.iter().max().copied());
            assert_eq!(span(got.iter().map(|e| e.0[2]).collect()), (Some(worn.0), Some(worn.1)), "mark {mark}");
            let want = if mark == 0 { (None, None) } else { (Some(70), Some(100)) };
            assert_eq!(span(got.iter().filter_map(|e| e.1).map(|b| b[2]).collect()), want, "mark {mark}");
        }
        crate::fanfix::extra_set(old);
    }

    /// Insert #16340 part 2, the table of c16288: what each gun takes, and what steel does. With the switch off a Modified
    /// mark acts as the plain gun, and the store keeps it.
    #[test]
    fn attachments_table() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old = crate::fanfix::extra_mask();
        let all = [GUN_ROLES, BURST, MORE_GUNS].iter().fold(0u64, |m, &x| m | 1 << (x - 1));
        let on = all | 1 << (ATTACHMENTS - 1);
        // silencer, scope, steel: damage, range (plus), no recoil
        let want = [(1, 1, Some((0, 0))), (0, 1, Some((0, 0))), (0, 1, Some((4, 5))), (0, 1, Some((4, 5))), (0, 1, Some((4, 2))), (0, 1, Some((4, 2))),
            (1, 0, Some((0, 0))), (1, 0, Some((0, 0))), (0, 0, None), (0, 1, Some((4, 5))), (1, 1, Some((0, 0)))];
        for (k, (g, w)) in GUNS.iter().zip(want).enumerate() {
            let m = mark_of(g.id, false);
            crate::fanfix::extra_set(all);
            assert!([SILENCER, SCOPE, STEEL].iter().all(|&x| fit(x, g.base, m) == Fit::Retail), "{}", g.name);
            assert_eq!((of(g.base, m + 2), store_type(g.base, m + 2)), (Some(g), UZI_TYPE + k as u8 + STORE_MOD), "{}", g.name);
            crate::fanfix::extra_set(on);
            let yes = |n| if n == 1 { Fit::On } else { Fit::No };
            assert_eq!((fit(SILENCER, g.base, m), fit(SCOPE, g.base, m)), (yes(w.0), yes(w.1)), "{}", g.name);
            let Some((damage, range)) = w.2 else {
                assert_eq!(fit(STEEL, g.base, m), Fit::No, "{}", g.name);
                continue;
            };
            let set = g.burst.is_some() as u8; // the burst setting stays
            assert_eq!(fit(STEEL, g.base, m + set), Fit::Steel(m + set + 2), "{}", g.name);
            assert_eq!(fit(STEEL, g.base, m + 2), Fit::No, "{} twice", g.name);
            let n = of(g.base, m + 2).unwrap();
            assert_eq!((n.damage, n.range, n.speed, n.extra_ap, n.aim), (g.damage + damage, g.range + range, g.speed, g.extra_ap, g.aim), "{}", g.name);
            assert_eq!(n.burst, g.burst.map(|b| Burst { recoil: 0, ..b }), "{}", g.name);
            assert!(n.name.starts_with("Mod.") && n.name.len() <= 14, "{}", n.name);
            assert_eq!(store_type(g.base, m + 2), shown(g.base, m + 2));
        }
        // the shotguns: a tight barrel
        let m = mark_of(ID_SHOTGUN, true);
        assert_eq!(fit(STEEL, SHOTGUN, 0), Fit::Steel(m));
        let t = of(SHOTGUN, m).unwrap();
        assert_eq!((pellets(shown(SHOTGUN, m)), t.damage, t.range, pellets(MOD_COMBAT)), (Some((4, 5)), 24, 12, Some((3, 5))));
        assert_eq!((fit(STEEL, SHOTGUN, m), fit(STEEL, 9, 0), fit(STEEL, 10, 0), fit(SCOPE, SHOTGUN, 0)), (Fit::No, Fit::Retail, Fit::Retail, Fit::Retail));
        assert_eq!(from_store(store_type(SHOTGUN, m)), (SHOTGUN, m));
        assert_eq!(of(SHOTGUN, mark_of(ID_SHOTGUN, false)), None);
        crate::fanfix::extra_set(all);
        assert_eq!((shown(SHOTGUN, m), pellets(MOD_COMBAT), fit(STEEL, SHOTGUN, 0)), (SHOTGUN, Some((3, 8)), Fit::Retail));
        crate::fanfix::extra_set(1 << (ATTACHMENTS - 1));
        assert_eq!((fit(STEEL, SHOTGUN, 0), fit(STEEL, SHOTGUN, mark_of(ID_SAWED, false))), (Fit::Retail, Fit::Retail), "no gun_roles");
        let b = MODS[0].burst.unwrap();
        assert_eq!((burst_chances(&b, 80, true, 9), burst_chances(&b, 0, true, 9)), ([80; 3], [0; 3]));
        crate::fanfix::extra_set(old);
    }

    /// Launch takes the other pellets one time, only for the gun that fired, and only while the mod of the shot is on: a
    /// burst needs the burst switch, a shotgun shot needs gun_roles.
    #[test]
    fn launch_takes_the_pellets_of_its_own_shot() {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old = crate::fanfix::extra_mask();
        let (b, r) = (1u64 << (BURST - 1), 1u64 << (GUN_ROLES - 1));
        let aims = [Aim { x: 1, y: 2, hit: true, margin: 3 }];
        for (mask, burst, item, taken) in [
            (b, true, 3, true), (r, true, 3, false), (b | r, true, 3, true), (0, true, 3, false),
            (r, false, 3, true), (b, false, 3, false), (b | r, false, 3, true), (0, false, 3, false),
            (b | r, true, 5, false), (b | r, false, 5, false),
        ] {
            crate::fanfix::extra_set(mask);
            volleys_clear();
            volley_aim(7, 3, burst, &aims);
            let want = if taken { (burst, aims.to_vec()) } else { (false, vec![]) };
            assert_eq!((volley_take(7, item), is_volley(7)), (want, taken), "mask {mask:x} burst {burst} item {item}");
            assert_eq!((volley_take(7, 3), is_volley(7)), ((false, vec![]), false), "a second launch");
        }
        volleys_clear();
        crate::fanfix::extra_set(old);
    }
}
