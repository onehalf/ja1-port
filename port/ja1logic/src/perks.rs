//! Mod `merc_perks` (#76, Insert #14316; set LOCKED in #76 c14294, numbers #76 c14451 = provisional claude pick).
//! Off (the default) = the retail rules. Each number of the set lives in one constant here.

use std::sync::atomic::{AtomicI32, AtomicU64, AtomicU8, Ordering};

/// 0 = off, 1 = on (ja1.cfg `merc_perks`, env JA1_MERC_PERKS).
static MERC_PERKS: AtomicU8 = AtomicU8::new(0);
/// 0 = show, 1 = discover, 2 = off (ja1.cfg `perk_display`, env JA1_PERK_DISPLAY); only matters with merc_perks on.
/// The library starts at 2 (off = the 1.13b screens) so that a caller that sets nothing (the diff tests of the A.I.M.
/// page against the original) sees the 1.13b look; the game sets it from ja1.cfg at the start (default show).
static PERK_DISPLAY: AtomicU8 = AtomicU8::new(2);

/// Relentless (+0x19C = 3): the shot AP cut at the locked target (c14451: ShotApCost - 1, at least 1).
pub const RELENTLESS_SHOT_CUT: i32 = 1;
/// Relentless: the Chance to hit bonus of a shot at the locked target (the lock holds, at its tile) by rank I / II /
/// III (Insert #14891: + 5 / + 10 from Rank II; Rank I = none).
pub const RELENTLESS_HIT_RANK: [i32; 3] = [0, 5, 10];

/// Nervous alone (+0x19C = 4, Speck): "alone" = the nearest merc that can act is more than this many tiles away
/// (the DAY 4 test of ActiveFrame 0x1B9D4, with the fixed_perks count: ai::nearest_merc_mod).
pub const ALONE_DIST: i32 = 5;
/// Nervous alone: extra max AP while alone (c14451: +2; the maintainer 2026-12-04: +5, "+2 is hardly anything for him").
pub const ALONE_AP: i32 = 5;
/// Nervous alone: the fatigue of each AP spend while alone x 3 / 2 (c14451).
pub const ALONE_TIRE: (i32, i32) = (3, 2);
/// Nervous alone (Insert #14657): the bonus comes only after this many turn ends alone in a row (Rank I).
pub const ALONE_TURNS: u8 = 2;
/// Speck's ranks (Insert #14891): from this rank his Nervous Alone is Steady Alone: + ALONE_AP after STEADY_TURNS turn
/// end alone (Insert #17212), no ALONE_TIRE, and repair duty points x HANDS_REPAIR (after the tool kit factor; Insert
/// #17216, before it from Rank III).
pub const STEADY_RANK: u8 = 2;
pub const STEADY_TURNS: u8 = 1;
/// Speck's Rank III (Insert #14891): Steady Hands = Steady Alone + a failed lock pick never wears the kit (door pick
/// and mission safe; the Random call stays).
pub const HANDS_RANK: u8 = 3;
pub const HANDS_REPAIR: (i32, i32) = (3, 2);
/// Steady Hands (Insert #17220): to hit with every gun, and the AP a shot of a long gun (guns::pose 8..=0xE) costs less
/// (at least 1; a burst: once, on the shot part).
pub const HANDS_HIT: i32 = 10;
pub const HANDS_AP: i32 = 1;

/// Is a merc with profile `profile`, personality `personality` and level `level` nervous at Rank II or III (Steady
/// Alone / Steady Hands)? Mod off: false (rank 1).
pub fn steady_alone(profile: u8, personality: u8, level: u8) -> bool {
    personality == 4 && rank_of(profile, level) >= STEADY_RANK
}

/// Is a merc with profile `profile`, personality `personality` and level `level` Steady Hands (nervous, Rank III)?
/// Mod off: false (rank 1).
pub fn steady_hands(profile: u8, personality: u8, level: u8) -> bool {
    personality == 4 && rank_of(profile, level) >= HANDS_RANK
}

/// Nervous alone (Insert #14657): per merc slot 0..7, the turn ends in a row that the merc ended alone (0..ALONE_TURNS).
/// Port state (no save of the original has room): a save keeps it in its side file `<save>.FND` (ja1front
/// perksave.rs), an old save loads with 0, a new game clears it.
static ALONE_COUNT: [AtomicU8; 8] = [const { AtomicU8::new(0) }; 8];

/// The alone count of merc slot `slot` (0 for slots 8 and up).
pub fn alone_turns(slot: usize) -> u8 {
    ALONE_COUNT.get(slot).map_or(0, |c| c.load(Ordering::Relaxed))
}

/// The 8 alone counts (the side file of a save).
pub fn alone_bytes() -> [u8; 8] {
    std::array::from_fn(alone_turns)
}

/// Sets the 8 alone counts (a load; each held to 0..ALONE_TURNS).
pub fn alone_set(b: &[u8]) {
    for (i, c) in ALONE_COUNT.iter().enumerate() {
        c.store(b.get(i).copied().unwrap_or(0).min(ALONE_TURNS), Ordering::Relaxed);
    }
}

/// Dug In (Turtle's Bastion, Insert #14879): per merc slot 0..7, bit DUG_STEP_NOW = he took a step this turn, bit
/// DUG_STEP_LAST = he took one in his last turn. Port state like ALONE_COUNT (side file `<save>.FND`, version 4); an
/// old save, a new game and a sector entry or fight start count as "stepped".
static DUG_STEPS: [AtomicU8; 8] = [const { AtomicU8::new(DUG_STEP_NOW | DUG_STEP_LAST) }; 8];
pub const DUG_STEP_NOW: u8 = 1;
pub const DUG_STEP_LAST: u8 = 2;
/// Dug In: Turtle's gun shot cost x 3 / 4, rounded up (at least 1).
pub const DUG_IN_AP: (i32, i32) = (3, 4);

/// The 8 Dug In step bytes (the side file of a save).
pub fn dug_bytes() -> [u8; 8] {
    std::array::from_fn(|i| DUG_STEPS[i].load(Ordering::Relaxed))
}

/// Sets the 8 Dug In step bytes (a load; a missing byte = stepped).
pub fn dug_set(b: &[u8]) {
    for (i, c) in DUG_STEPS.iter().enumerate() {
        c.store(b.get(i).map_or(DUG_STEP_NOW | DUG_STEP_LAST, |&v| v & (DUG_STEP_NOW | DUG_STEP_LAST)), Ordering::Relaxed);
    }
}

/// Dug In: the New turn of the mercs' side (turn based and the real-time New turns): last = this, this = no step.
/// Mod off: no change.
pub fn dug_turn_end() {
    if !merc_perks_on() {
        return;
    }
    for c in &DUG_STEPS {
        let v = c.load(Ordering::Relaxed);
        c.store(if v & DUG_STEP_NOW != 0 { DUG_STEP_LAST } else { 0 }, Ordering::Relaxed);
    }
}

/// Dug In: merc slot `slot` took a step that paid Step AP (a tile change). Mod off: no change.
pub fn dug_step(slot: usize) {
    if merc_perks_on() {
        if let Some(c) = DUG_STEPS.get(slot) {
            c.fetch_or(DUG_STEP_NOW, Ordering::Relaxed);
        }
    }
}

/// Dug In: a sector entry or a fight start: every merc arrived on foot (last = stepped). Mod off: no change.
pub fn dug_arrive() {
    if merc_perks_on() {
        for c in &DUG_STEPS {
            c.fetch_or(DUG_STEP_LAST, Ordering::Relaxed);
        }
    }
}

/// Dug In: does a gun shot of merc slot `slot` (profile `profile` at level `level`, `knife` = the item's weapon class
/// is 4) get the cut? Turtle with the mod on, no step this turn and (below Rank III, Insert #14891) none in his last
/// turn.
pub fn dug_in(slot: usize, profile: u8, level: u8, knife: bool) -> bool {
    if !merc_perks_on() || profile != TURTLE || knife {
        return false;
    }
    let need = if rank_of(profile, level) >= 3 { DUG_STEP_NOW } else { DUG_STEP_NOW | DUG_STEP_LAST };
    DUG_STEPS.get(slot).is_some_and(|c| c.load(Ordering::Relaxed) & need == 0)
}

/// Dug In: the Chance to hit bonus of a Dug In shot by rank I / II / III (Insert #14891).
pub const DUG_HIT_RANK: [i32; 3] = [0, 10, 10];
/// Dug In (the maintainer 2026-12-04): from this rank, while Dug In with a helmet and body armour both on, each armour piece
/// that a hit reaches absorbs DUG_ARMOUR_PCT % more (rounded up, so any absorb gains at least 1).
pub const DUG_ARMOUR_RANK: u8 = 2;
pub const DUG_ARMOUR_PCT: i32 = 5;

/// Dug In armour: the absorb `a` of one armour piece on hit target slot `slot` (profile, level; `full` = helmet and
/// body armour both worn). Turtle Dug In at DUG_ARMOUR_RANK and up with `full`: a + DUG_ARMOUR_PCT % rounded up.
/// Else (and mod off): a.
pub fn dug_armour(a: i32, slot: usize, profile: u8, level: u8, full: bool) -> i32 {
    if a <= 0 || !full || slot >= 8 || !dug_in(slot, profile, level, false) || rank_of(profile, level) < DUG_ARMOUR_RANK {
        return a;
    }
    find(profile, FOUND_MOD);
    a + (a * DUG_ARMOUR_PCT + 99) / 100
}

/// Dug In: the shot cost `b` with the cut.
pub fn dug_ap(b: i32) -> i32 {
    ((b * DUG_IN_AP.0 + DUG_IN_AP.1 - 1) / DUG_IN_AP.1).max(1)
}

fn nervous(soldiers: &[u8], slot: usize) -> bool {
    soldiers.get(slot * 0x200 + 0x19C) == Some(&4)
}

/// The turn end of the mercs' side (New turn, before the AP refill that reads Max AP): a nervous merc alone now
/// counts + 1 (at most ALONE_TURNS), any other merc goes to 0. `safe` (alone_safe): all go to 0. Mod off: no change.
pub fn alone_turn_end(soldiers: &[u8], safe: bool) {
    if !merc_perks_on() {
        return;
    }
    for (slot, c) in ALONE_COUNT.iter().enumerate() {
        let n = if !safe && alone_now(soldiers, slot) { (c.load(Ordering::Relaxed) + 1).min(ALONE_TURNS) } else { 0 };
        c.store(n, Ordering::Relaxed);
    }
}

/// An AP spend of any merc: each nervous merc that is not alone now goes to 0 at once (a friend who walks past him
/// mid-turn resets the count), and so does each one in a `safe` sector. Mod off: no change.
pub fn alone_spend(soldiers: &[u8], safe: bool) {
    if !merc_perks_on() {
        return;
    }
    for (slot, c) in ALONE_COUNT.iter().enumerate() {
        if nervous(soldiers, slot) && (safe || !alone_now(soldiers, slot)) {
            c.store(0, Ordering::Relaxed);
        }
    }
}

/// Bastion (Turtle, profile 48; #76 c14278/c14280/c14284): extra max AP after the floor of 8 = 1 if any armour item is
/// worn (any condition) + isqrt(armour x BASTION_CURVE.0 / BASTION_CURVE.1) (armour 0..95: strength.rs armour; Insert
/// #14879 curve: the basic kit of armour 25 gives 13 max AP at the floor of 8, the full kit 17).
pub const TURTLE: u8 = 48;
pub const BASTION_CURVE: (i32, i32) = (64, 95);

/// The integer square root of `v` (0 for v <= 0).
fn isqrt(v: i32) -> i32 {
    let mut r = 0;
    while (r + 1) * (r + 1) <= v {
        r += 1;
    }
    r
}

/// Knife Surgeon (Raffi, profile 28; c14276/c14277): with a knife 0x0F/0x10 in hand his knife blow AP = ShotAP x 3 / 4
/// rounded up, at least 1 (c14451), and his MeleeChance attacker term uses agility x 3 + dexterity.
pub const RAFFI: u8 = 28;
pub const KNIFE_AP: (i32, i32) = (3, 4);

/// Blast Proof (Kaboom, profile 50; c14285): blast damage (BlastTile step 6, fx 4 = kinds 2 / 3) / 10, rounded down,
/// before TakeDamage (c14451: 30 -> 3). Stun and gas stay retail.
pub const KABOOM: u8 = 50;
pub const BLAST_DIV: i32 = 10;
/// Blast Proof (the maintainer 2026-12-04): a stun grenade (blast kinds 6 / 7) takes his breath / STUN_NADE_DIV from Rank I.
pub const STUN_NADE_DIV: i32 = 2;

/// Pacifist (Biff, profile 26; c14285): Chance to hit + 20; the damage of his hit stops at the target's death line
/// (PACIFIST_ENEMY_FLOOR for an enemy slot, health - 1 for the others), and his hit sets the target's last attacker
/// +0x1DA to 0x40 (no one), so no later death counts as his kill (c14451). the maintainer 12-04: the old stop at health - 1
/// killed every enemy, because 1.13b sets an enemy below 15 health to 0 (take_damage step 7c); and his chance to hit
/// falls with the target's health above that line, to 0 at the line (pacifist_aim), so he tags fresh enemies.
pub const BIFF: u8 = 26;
pub const PACIFIST_HIT: i32 = PACIFIST_HIT_RANK[0];
/// Pacifist: the hit bonus by rank I / II / III at a target with full health (Insert #14891; raised 12-04 with the
/// health rule).
pub const PACIFIST_HIT_RANK: [i32; 3] = [20, 25, 30];
/// Pacifist: an enemy slot (0x28 and up) dies below this health (1.13b take_damage step 7c), so Biff stops at it.
pub const PACIFIST_ENEMY_FLOOR: i32 = 15;

/// Quick Draw (Tex, profile 23; c14285): the first pistol shot (items 1..7) of a draw costs DRAW_AP less (at least 1)
/// and gets Chance to hit + DRAW_HIT (c14451). A draw = a shot at a tile other than the last target +0xD0: the retail
/// "new target" of ShotApCost step 2, which a walk order (op 29), a hit taken or a forgotten attack clear.
pub const TEX: u8 = 23;
pub const DRAW_AP: i32 = 2;
/// Quick Draw: the Chance to hit bonus at Rank I (the card text) ...
pub const DRAW_HIT: i32 = DRAW_HIT_RANK[0];
/// ... and by rank I / II / III (Insert #14891: + 15 / + 20 / + 25).
pub const DRAW_HIT_RANK: [i32; 3] = [15, 20, 25];

/// Trait ranks (#76 Insert #14891): rank = 1 + clamp(level - start level, 0, RANK_MAX - 1), the start level = profile
/// +0x44 of EDT\NEWPROF.EDT (the new-game table; the front-end sets it at each world load, START_LEVELS). The rank
/// follows the current level (a level drop drops it). Mod off, or no start level known (0): Rank I. No save data.
static START_LEVELS: [AtomicU8; START_LEVEL_COUNT] = [const { AtomicU8::new(0) }; START_LEVEL_COUNT];
const START_LEVEL_COUNT: usize = 80;
pub const RANK_MAX: u8 = 3;

/// Sets the start levels from the bytes of EDT\NEWPROF.EDT (records of 0x5A; a missing record = 0 = unknown).
pub fn start_levels_set(newprof: &[u8]) {
    for (p, c) in START_LEVELS.iter().enumerate() {
        c.store(newprof.get(p * 0x5A + 0x44).copied().unwrap_or(0), Ordering::Relaxed);
    }
}

/// The start level of profile `p` (0 = unknown).
pub fn start_level(p: u8) -> u8 {
    START_LEVELS.get(p as usize).map_or(0, |c| c.load(Ordering::Relaxed))
}

/// The trait rank 1..=RANK_MAX of profile `profile` at level `level` (soldier +0x192 when hired, profile +0x44 on the
/// A.I.M. page). Mod off or an unknown start level: 1.
pub fn rank_of(profile: u8, level: u8) -> u8 {
    let s = start_level(profile);
    if !merc_perks_on() || s == 0 {
        return 1;
    }
    1 + (level as i32 - s as i32).clamp(0, RANK_MAX as i32 - 1) as u8
}

/// The trait rank of the soldier record `rec` (0x200 bytes: profile +0x179, level +0x192).
pub fn rank_rec(rec: &[u8]) -> u8 {
    match (rec.get(0x179), rec.get(0x192)) {
        (Some(&p), Some(&l)) => rank_of(p, l),
        _ => 1,
    }
}

/// The rank-`rank` number of a per-rank table (rank 1..=RANK_MAX; outside = clamped).
pub fn by_rank(t: &[i32; 3], rank: u8) -> i32 {
    t[(rank.clamp(1, RANK_MAX) - 1) as usize]
}

/// Quick Draw: the Chance to hit bonus of a merc at rank `rank`.
pub fn draw_hit(rank: u8) -> i32 {
    by_rank(&DRAW_HIT_RANK, rank)
}

/// Pitcher (Wink, profile 7; c14285 / c14286 / c14288): throw reach + 30 world units (2 tiles), ThrowChance + 10; a
/// non-explosive throw (blast kind 1) deals Random(4) + 1 + dexterity / 10 (pitch_damage, shoot.rs projectile impact
/// step d); a thrown rock 0x5D comes back to his empty main hand when it lands (shoot.rs rock_lands).
pub const WINK: u8 = 7;
pub const PITCH_REACH: i32 = PITCH_REACH_RANK[0];
/// Pitcher: the extra throw reach by rank I / II / III (Insert #15906 part 1: + 3 / + 4 / + 5 tiles of 15 world units;
/// Insert #14891 had + 2 / + 3 / + 4).
pub const PITCH_REACH_RANK: [i32; 3] = [45, 60, 75];
pub const PITCH_HIT: i32 = 10;
/// Pitcher (Insert #15906 part 1; by rank since the maintainer 2026-12-16): Wink's pitch (a rock or a ball, not a grenade) costs
/// the 1.13b throw AP x 3 / 4, x 2 / 3, x 1 / 2 at rank I / II / III, rounded up, at least 1. Wink (NEWPROF dexterity
/// 68) at levels 1..6 has max AP 17..19 and a throw AP of 10..11: 8, 7, 6 AP = 2, 2, 3 pitches a turn (PITCH_THROWS).
pub const PITCH_AP_BY_RANK: [(i32, i32); 3] = [(3, 4), (2, 3), (1, 2)];
pub const PITCH_THROWS: [i32; 3] = [2, 2, 3];
pub const ROCK: u8 = 0x5D;
/// Pitcher round 2 (Insert #14744, #76): Wink's rock hits at height 5000 (hit_location step 7 = head: helmet absorb if
/// worn, else damage + 50 % and the wisdom roll) instead of 2500 (torso, body armour), and take_damage step 5 takes
/// PITCH_BREATH fatigue points (of 10000 = 30 % of full breath) at every rank, whatever the damage and the helmet
/// (2026-12-16; before: 2 x the 1.13b cut, too small to matter before the target died).
pub const PITCH_HEIGHT: i32 = 5000;
pub const PITCH_BREATH: i32 = 3000;

/// Baseball (Insert #14788, #76): mod item 136 = 0x88, one past the retail item table (items 0..135; 135 = the
/// sector 0xB safe item). Its type row is the rock row (0x5D) with the picture / sprite index (byte 4) = BALL_PIC.
/// Any merc throws it as a rock; Wink starts with one; in his hand it deals BALL_DMG more than a rock.
pub const BALL: u8 = 0x88;
/// Baseball: the picture index (INV.DAT picture / SINV.DAT sprite) of item type row byte 4; the front-end draws its
/// own art for it (one past the retail pictures).
pub const BALL_PIC: u8 = 0x88;
/// Baseball: damage added to Wink's Pitcher damage when he throws the baseball or the worn baseball.
pub const BALL_DMG: i32 = 4;
/// Worn baseball (Insert #14893 part 2, look B of #76 c14746): mod item 137 = 0x89; picture / sprite index 137.
pub const WORN_BALL: u8 = 0x89;
/// Spiked baseball (Insert #14893 part 2, look S1 of #76 c14890): mod item 138 = 0x8A; picture / sprite index 138.
pub const SPIKED_BALL: u8 = 0x8A;
/// Spiked baseball: damage added to Wink's Pitcher damage (instead of BALL_DMG).
pub const SPIKED_DMG: i32 = 12;
/// The three mod balls in item order (each row = the rock row with byte 4 = its own item number).
pub const BALLS: [u8; 3] = [BALL, WORN_BALL, SPIKED_BALL];
/// Retail item types (rows of 12 bytes in g_itemTable).
pub const RETAIL_ITEM_TYPES: usize = 136;
/// Baseball (Insert #14788, places fixed by Insert #14895): the places tried for Wink's ball, in order: the second
/// hand, then the vest pockets 7..11 (each only when the vest has it: BALL_VEST_NEED). Places 2..6 (head, eyes, ear,
/// body, vest) take only their own item kinds (inventory.md "May it go"), so the ball never goes there.
pub const BALL_PLACES: [usize; 6] = [1, 7, 8, 9, 10, 11];
/// Baseball: the vest type (place 6) that vest pockets 7..11 need (inventory.md "missing").
pub const BALL_VEST_NEED: [u8; 5] = [0x32, 0x32, 0x33, 0x34, 0x35];

/// Insert #14895 item 4: an old save (before the fix) may hold Wink's ball in a place 2..6 (the eyes place 3 as a
/// rule). With merc_perks on, each team soldier (slots 0..7) whose profile is WINK gets such a ball (whole 12-byte
/// entry) moved to the first free place of BALL_PLACES; no free place = it stays. Returns the count of moved balls.
pub fn ball_place_fix(soldiers: &mut [u8]) -> usize {
    const REC: usize = 0x200;
    if !merc_perks_on() {
        return 0;
    }
    let mut moved = 0;
    for k in 0..8 {
        let Some(s) = soldiers.get_mut(k * REC..(k + 1) * REC) else { break };
        if s[0x179] != WINK {
            continue;
        }
        for from in 2..7 {
            if s[12 * from] != BALL {
                continue;
            }
            let free = |s: &[u8], e: usize| s[12 * e] == 0 && (e < 7 || s[12 * 6] >= BALL_VEST_NEED[e - 7]);
            if let Some(to) = BALL_PLACES.iter().copied().find(|&e| free(s, e)) {
                s.copy_within(12 * from..12 * from + 12, 12 * to);
                s[12 * from..12 * from + 12].fill(0);
                moved += 1;
            }
        }
    }
    moved
}

/// One of the three mod balls (0x88..0x8A) with `merc_perks` on.
pub fn is_ball(t: u8) -> bool {
    merc_perks_on() && BALLS.contains(&t)
}

/// A thrown rock: item 0x5D, or a mod ball 0x88..0x8A with `merc_perks` on.
pub fn is_rock(t: u8) -> bool {
    t == ROCK || is_ball(t)
}

/// The item types the rules know: 139 with `merc_perks` on (the three balls), else the retail 136.
pub fn item_type_count() -> usize {
    if merc_perks_on() { RETAIL_ITEM_TYPES + BALLS.len() } else { RETAIL_ITEM_TYPES }
}

/// Bytes of the item type table the rules read (item_type_count rows of 12). A host that turns `merc_perks` on gives
/// a table of 139 rows (ball_rows appended).
pub fn item_types_len() -> usize {
    item_type_count() * 12
}

/// The baseball's type row from the rock row of the retail table `rock` (12 bytes): the same with byte 4 = BALL_PIC.
pub fn ball_row(rock: &[u8]) -> [u8; 12] {
    let mut r = [0u8; 12];
    for (d, s) in r.iter_mut().zip(rock) {
        *d = *s;
    }
    r[4] = BALL_PIC;
    r
}

/// The three ball type rows (0x88, 0x89, 0x8A) from the rock row: ball_row with byte 4 = the ball's item number.
pub fn ball_rows(rock: &[u8]) -> [[u8; 12]; 3] {
    BALLS.map(|b| {
        let mut r = ball_row(rock);
        r[4] = b;
        r
    })
}

/// Wink's ball swap (Insert #14893 part 2 item 4): the item a ball `t` in his hands or pockets becomes when his rank
/// goes from `old` to `new` at the morning stat changes: at Rank II a baseball becomes the worn baseball; at Rank III
/// a baseball or a worn baseball becomes the spiked baseball. No swap back on a rank drop; mod off: `t`.
pub fn ball_swap(t: u8, old: u8, new: u8) -> u8 {
    if !merc_perks_on() || new <= old {
        return t;
    }
    match t {
        BALL | WORN_BALL if new >= 3 => SPIKED_BALL,
        BALL if new >= 2 => WORN_BALL,
        _ => t,
    }
}

/// The places Wink's balls swap in (hands 0 / 1 and the vest pockets 7..11).
pub const BALL_SWAP_PLACES: [usize; 7] = [0, 1, 7, 8, 9, 10, 11];

/// The item a thrown rock `thrown` lands as: each ball lands as itself (mod on), anything else is the rock 0x5D
/// (retail LAND_ITEM always passes 0x5D).
pub fn landed_rock(thrown: u8) -> u8 {
    if is_ball(thrown) { thrown } else { ROCK }
}

/// Concussed (Insert #14780, every merc): a head hit that the helmet does not stop gives a concussion with this
/// chance per point of damage (the damage after the head + 50 %), in percent ...
pub const CONC_PCT_PER_DMG: i32 = 2;
/// ... at most this many percent.
pub const CONC_MAX: i32 = 50;
/// Concussed: the days it holds (it ends at the second morning after the hit).
pub const CONC_DAYS: i32 = 2;
/// Concussed: a merc who is already Forgetful (+0x19C = 2) forgets 1 in this many steps (retail 1 in 15).
pub const CONC_FORGET_1IN: i32 = 8;
/// Concussed: the retail Forgetful step roll, 1 in 15 (WalkStep step 7).
pub const FORGET_1IN: i32 = 15;

/// Concussed: per PROFILE (hire and dismiss move slots), the day on which the concussion ends (0 = none). Port state
/// in the side file `<save>.FND` (ja1front perksave.rs version 3); an old side file loads with none.
static CONC_END: [AtomicI32; 128] = [const { AtomicI32::new(0) }; 128];
/// Concussed: bit k = merc slot k got a concussion since the front-end last showed its message.
static CONC_NEW: AtomicU8 = AtomicU8::new(0);

/// Concussed: the chance in percent of a head hit with damage `d` (d already + 50 %).
pub fn concussion_chance(d: i32) -> i32 {
    d.saturating_mul(CONC_PCT_PER_DMG).clamp(0, CONC_MAX)
}

/// Concussed: merc `slot` (profile `profile`) got a concussion on day `day`: it ends on day + CONC_DAYS (a new one
/// while one holds sets the end again, no stack) and the message of slot waits for the front-end.
pub fn concuss(slot: usize, profile: u8, day: i32) {
    if let Some(e) = CONC_END.get(profile as usize) {
        e.store(day.saturating_add(CONC_DAYS), Ordering::Relaxed);
    }
    if slot < 8 {
        CONC_NEW.fetch_or(1 << slot, Ordering::Relaxed);
    }
}

/// Concussed: with `merc_perks` on, does profile `profile` have a concussion on day `day`?
pub fn concussed(profile: u8, day: i32) -> bool {
    concussion_days(profile, day).is_some()
}

/// Concussed: the days left (1..CONC_DAYS) of profile `profile` on day `day`; None without one or with the mod off.
pub fn concussion_days(profile: u8, day: i32) -> Option<i32> {
    if !merc_perks_on() {
        return None;
    }
    let e = CONC_END.get(profile as usize).map_or(0, |e| e.load(Ordering::Relaxed));
    (e > day).then(|| e - day)
}

/// Concussed: the concussion of profile `profile` ends (death, dismiss).
pub fn concussion_clear(profile: u8) {
    if let Some(e) = CONC_END.get(profile as usize) {
        e.store(0, Ordering::Relaxed);
    }
}

/// Concussed: takes the waiting message of merc slot `slot` (true once per concussion).
pub fn concussion_new_take(slot: usize) -> bool {
    if slot >= 8 {
        return false;
    }
    CONC_NEW.fetch_and(!(1u8 << slot), Ordering::Relaxed) & (1 << slot) != 0
}

/// Concussed: every profile's end day (128 x u16 LE): the side file of a save (ja1front perksave.rs version 3).
pub fn concussion_bytes() -> Vec<u8> {
    CONC_END.iter().flat_map(|e| (e.load(Ordering::Relaxed).clamp(0, 0xFFFF) as u16).to_le_bytes()).collect()
}

/// Concussed: sets every profile's end day from `b` (concussion_bytes of a side file; short or empty: none).
pub fn concussion_set(b: &[u8]) {
    for (i, e) in CONC_END.iter().enumerate() {
        let v = b.get(2 * i..2 * i + 2).map_or(0, |x| u16::from_le_bytes([x[0], x[1]]) as i32);
        e.store(v, Ordering::Relaxed);
    }
    CONC_NEW.store(0, Ordering::Relaxed);
}

/// Concussed: the step roll of the Forgetful rule (WalkStep step 7) for a merc with personality `pers`, profile
/// `profile` on day `day`: Some(n) = roll random(n) == 0, None = no roll. Mod off or no concussion = retail
/// (personality 2: 1 in 15). Concussed: 1 in 15, or 1 in CONC_FORGET_1IN for a Forgetful merc.
/// `motel` = the rank of Roach Motel (motel_rank): while it is active, Larry is not Forgetful.
pub fn forget_roll(pers: u8, profile: u8, day: i32, motel: u8) -> Option<i32> {
    match (pers == 2 && !(profile == LARRY && motel > 0), concussed(profile, day)) {
        (true, true) => Some(CONC_FORGET_1IN),
        (true, false) | (false, true) => Some(FORGET_1IN),
        (false, false) => None,
    }
}

#[cfg(test)]
mod concussion_tests {
    use super::*;

    /// Chance: 2 % per point, at most 50 %; end day = hit day + 2, a re-hit sets it again; keyed by profile; mod off
    /// = none; the bytes round-trip and an empty side file part loads as none; the message comes once.
    #[test]
    fn concussion_rules() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!([concussion_chance(0), concussion_chance(10), concussion_chance(25), concussion_chance(90)],
                   [0, 20, 50, 50]);
        merc_perks_set(true);
        concussion_set(&[]);
        concuss(3, 40, 5);
        assert_eq!([concussion_days(40, 5), concussion_days(40, 6), concussion_days(40, 7)], [Some(2), Some(1), None]);
        assert!(!concussed(41, 5), "keyed by profile");
        assert!(concussion_new_take(3) && !concussion_new_take(3) && !concussion_new_take(2));
        concuss(8, 41, 5);
        assert!(concussed(41, 5) && (0..8).all(|s| !concussion_new_take(s)), "slot 8+: end day, no message bit");
        concussion_clear(41);
        concuss(5, 40, 6);
        assert_eq!(concussion_days(40, 7), Some(1), "re-hit: end = day 8");
        assert_eq!(concussion_days(40, 8), None, "no stack");
        assert_eq!(forget_roll(2, 40, 6, 0), Some(CONC_FORGET_1IN));
        assert_eq!((forget_roll(0, 40, 6, 0), forget_roll(2, 41, 6, 0), forget_roll(0, 41, 6, 0)), (Some(15), Some(15), None));
        let b = concussion_bytes();
        assert_eq!(b.len(), 256);
        concussion_clear(40);
        assert!(!concussed(40, 6));
        concussion_set(&b);
        assert!(concussed(40, 6) && !concussion_new_take(5), "a load sets the end days, no message");
        merc_perks_set(false);
        assert!(!concussed(40, 6), "mod off");
        assert_eq!(forget_roll(0, 40, 6, 0), None);
        merc_perks_set(true);
        concussion_set(&[]);
        assert!(!concussed(40, 6), "old side file: none");
        merc_perks_set(false);
    }
}

/// Tests that flip the global switch hold this lock.
#[cfg(test)]
mod concussion_card_tests {
    use super::*;

    /// Insert #14910 Part B: the Concussed card says the code's numbers: CONC_DAYS days (the days left on the hit day),
    /// and "Forgetful" = the retail Forgetful step roll (1 in FORGET_1IN) for a merc who is not Forgetful; the card
    /// is the same at every rank.
    #[test]
    fn concussed_card_says_the_rule() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        merc_perks_set(true);
        concussion_set(&[]);
        concuss(0, 40, 9);
        let (days, roll, retail) = (concussion_days(40, 9), forget_roll(0, 40, 9, 0), forget_roll(2, 41, 9, 0));
        concussion_set(&[]);
        merc_perks_set(false);
        let card = trait_card("Concussed");
        assert_eq!(card, format!("Forgetful for {} days after a head hit.", CONC_DAYS));
        assert_eq!(days, Some(CONC_DAYS), "days left on the hit day = the card's days");
        assert_eq!((roll, retail), (Some(FORGET_1IN), Some(FORGET_1IN)), "concussed = Forgetful's roll");
        assert!((1..=3).all(|r| trait_card_rank("Concussed", r) == card));
    }
}

/// 0 = off, 1 = on (ja1.cfg `joke_traits`, env JA1_JOKE_TRAITS; #76 Insert #15349): the joke presets of the new
/// traits. Counts only with merc_perks on (joke_traits_on).
static JOKE_TRAITS: AtomicU8 = AtomicU8::new(0);

/// Murderer (Insert #15349): Reuban, and Ivan = his retail toHate (docs/spec/personality.md "Hate and the night").
pub const REUBAN: u8 = 20;
pub const IVAN: u8 = 18;
/// Murderer: the night chance in percent = base + step x kills, top (fair; joke = MURDER_CHANCE_JOKE).
pub const MURDER_CHANCE: (i32, i32, i32) = (5, 5, 50);
pub const MURDER_CHANCE_JOKE: (i32, i32, i32) = (25, 15, 100);
/// Murderer: the part of each stat gap he takes by rank I / II / III (fair; joke = the whole gap + MURDER_JOKE_ALL).
pub const MURDER_TAKE_RANK: [(i32, i32); 3] = [(1, 4), (1, 3), (1, 2)];
/// Murderer, joke preset: + this to each of the 8 stats after each kill.
pub const MURDER_JOKE_ALL: i32 = 3;
/// Murderer: level progress per victim level (fair / joke).
pub const MURDER_PROGRESS: (i32, i32) = (500, 1000);
/// Murderer: Reuban's top stat and level (fair = the retail 100 / 10; joke = 127 / 20: every stat read is a signed
/// byte, so 128+ breaks the game, #76 c15348).
pub const MURDER_TOP: (i32, i32) = (100, 10);
pub const MURDER_TOP_JOKE: (i32, i32) = (127, 20);
/// Murderer, joke preset: from this rank a victim may have any level.
pub const MURDER_ANY_LEVEL_RANK: u8 = 3;
/// Murderer: the first profile that is no A.I.M. merc (60..63 = the native guides) cannot be a victim.
pub const MURDER_PROFILES: u8 = 60;

/// Are the joke presets on (`joke_traits` AND `merc_perks`)?
pub fn joke_traits_on() -> bool {
    merc_perks_on() && JOKE_TRAITS.load(Ordering::Relaxed) != 0
}

pub fn joke_traits_set(on: bool) {
    JOKE_TRAITS.store(on as u8, Ordering::Relaxed);
}

/// Murderer: the chance in percent that Reuban picks a victim this morning, after `kills` kills.
pub fn murder_chance(kills: u8) -> i32 {
    let (base, step, top) = if joke_traits_on() { MURDER_CHANCE_JOKE } else { MURDER_CHANCE };
    (base + step * kills as i32).min(top)
}

/// Murderer: Reuban's top stat and top level now.
pub fn murder_top() -> (i32, i32) {
    if joke_traits_on() { MURDER_TOP_JOKE } else { MURDER_TOP }
}

/// Murderer: can team merc `profile` (level `level`, alive or not) be Reuban's victim? Reuban has level `own_level`
/// and Murderer rank `rank`.
pub fn murder_victim_ok(profile: u8, level: u8, alive: bool, own_level: u8, rank: u8) -> bool {
    let any = joke_traits_on() && rank >= MURDER_ANY_LEVEL_RANK;
    profile != REUBAN && profile < MURDER_PROFILES && alive && (any || level <= own_level)
}

/// Murderer: Reuban's 8 stats (health, agility, dexterity, wisdom, medical, explosives, mechanical, marksmanship) after
/// he kills a merc with `victim`'s stats. Fair: + round(gap x part of the rank) where the victim is higher (half up).
/// Joke: + the whole gap where the victim is higher, then + MURDER_JOKE_ALL to all 8. Each stat stops at murder_top.
pub fn murder_absorb(own: [i32; 8], victim: [i32; 8], rank: u8) -> [i32; 8] {
    let joke = joke_traits_on();
    let (num, den) = MURDER_TAKE_RANK[(rank.clamp(1, RANK_MAX) - 1) as usize];
    let top = murder_top().0;
    std::array::from_fn(|i| {
        let gap = (victim[i] - own[i]).max(0);
        let take = if joke { gap + MURDER_JOKE_ALL } else { (2 * gap * num + den) / (2 * den) };
        (own[i] + take).min(top.max(own[i]))
    })
}

/// Murderer: the level progress Reuban gets for a victim of level `level`.
pub fn murder_progress(level: u8) -> i32 {
    level as i32 * if joke_traits_on() { MURDER_PROGRESS.1 } else { MURDER_PROGRESS.0 }
}

/// Murderer joke preset (Insert #15349 part 3 trap): the level and dexterity Reuban brings into the two cuts of the
/// hit chance (op 48 chance_cuts: wound cut `100 - (level - 1) x 10`, tired cut `100 - (dexterity - 10)`). His joke
/// top is 127 / level 20, and above level 11 or dexterity 110 the term turns negative, so a wound or a tired merc
/// would RAISE the chance. Joke on + Reuban: level counts at most 10 and dexterity at most 100 there (docs/mods/
/// new_traits.md "Joke traits"). Everyone else, and the mod off: the values as they are (retail bytes).
pub fn murder_cut_terms(profile: u8, level: i32, dex: i32) -> (i32, i32) {
    if profile == REUBAN && joke_traits_on() {
        (level.min(MURDER_TOP.1), dex.min(MURDER_TOP.0))
    } else {
        (level, dex)
    }
}

/// Murderer: "no victim picked" in MURDER_PICK and in the side file.
pub const MURDER_NONE: u8 = 99;
/// Murderer state of the game (Insert #15349 save rule): Reuban's kills and the profile he picked this morning
/// (MURDER_NONE = none). The side file of a save keeps both (ja1front perksave.rs version 5).
static MURDER_KILLS: AtomicU8 = AtomicU8::new(0);
static MURDER_PICK: AtomicU8 = AtomicU8::new(MURDER_NONE);

/// Murderer: Reuban's kills so far.
pub fn murder_kills() -> u8 {
    MURDER_KILLS.load(Ordering::Relaxed)
}

/// Murderer: the victim Reuban picked (a profile), None = no pick.
pub fn murder_pick() -> Option<u8> {
    Some(MURDER_PICK.load(Ordering::Relaxed)).filter(|&p| p != MURDER_NONE)
}

/// Murderer: set (Some) or clear (None) the picked victim.
pub fn murder_pick_set(p: Option<u8>) {
    MURDER_PICK.store(p.unwrap_or(MURDER_NONE), Ordering::Relaxed);
}

/// Murderer: count one more kill (stops at 255).
pub fn murder_kill_count() {
    MURDER_KILLS.store(murder_kills().saturating_add(1), Ordering::Relaxed);
}

/// Murderer state as side file bytes: [kills, pick] (pick MURDER_NONE = none).
pub fn murder_bytes() -> [u8; 2] {
    [murder_kills(), MURDER_PICK.load(Ordering::Relaxed)]
}

/// Set the Murderer state from side file bytes [kills, pick]; missing bytes = 0 kills, no pick (a new game, an old
/// side file, no side file).
pub fn murder_set(b: &[u8]) {
    MURDER_KILLS.store(b.first().copied().unwrap_or(0), Ordering::Relaxed);
    MURDER_PICK.store(b.get(1).copied().unwrap_or(MURDER_NONE), Ordering::Relaxed);
}

/// Lazarus + Evil Eye (Insert #15515 part 1, design #76 c15356): Needle, A.I.M. profile 0.
pub const NEEDLE: u8 = 0;
/// Lazarus Rank III: + this to Needle's chance to hit with every weapon (gun shots, throws, knife and fist blows).
pub const LAZARUS_HIT_RANK: [i32; 3] = [0, 0, 15];
/// Lazarus: the turns a dying merc lies at 1 health before he dies (counted on the bleed tick).
pub const LAZARUS_TURNS: u8 = 3;
/// Lazarus: the saves per day by rank.
pub const LAZARUS_SAVES_RANK: [i32; 3] = [1, 1, 2];
/// Lazarus Rank II and III: Needle's first aid gives num/den of the points (stacks with the medical kit).
pub const LAZARUS_AID: (i32, i32) = (3, 2);
/// Lazarus: from this rank the first aid rule counts.
pub const LAZARUS_AID_RANK: u8 = 2;
/// Evil Eye (joke trait): - this to an enemy's chance to hit when the target is Needle (shots, throws, blows).
pub const EVIL_EYE_HIT: i32 = 15;

/// Lazarus (Rank III) and Evil Eye: the change to the chance to hit of shooter slot `a` (profile `a_prof`, level
/// `a_lvl`) at target `t` = (slot, profile) or None (no soldier on the target tile). The caller adds it before the
/// final 1..99 clamp. Mod off: 0. A change sets Needle's FOUND_MOD bit.
pub fn needle_hit(a: usize, a_prof: u8, a_lvl: u8, t: Option<(usize, u8)>) -> i32 {
    let mut c = 0;
    if merc_perks_on() && a < 8 && a_prof == NEEDLE {
        c += by_rank(&LAZARUS_HIT_RANK, rank_of(NEEDLE, a_lvl));
    }
    if joke_traits_on() && a >= 0x28 && matches!(t, Some((s, NEEDLE)) if s < 8) {
        c -= EVIL_EYE_HIT;
    }
    if c != 0 {
        find(NEEDLE, FOUND_MOD);
    }
    c
}

/// Lazarus: per PROFILE the bleed ticks a dying merc has left (0 = not dying). Port state in the side file (ja1front
/// perksave.rs version 6); an old side file loads with no dying merc.
static LAZ_TIMER: [AtomicU8; 128] = [const { AtomicU8::new(0) }; 128];
/// Lazarus: the day of Needle's last save and the saves he used on that day.
static LAZ_DAY: AtomicI32 = AtomicI32::new(0);
static LAZ_USED: AtomicU8 = AtomicU8::new(0);

/// Lazarus: the bleed ticks left of dying profile `profile`; 0 = not dying (and always 0 with the mod off).
pub fn lazarus_dying(profile: u8) -> u8 {
    if !merc_perks_on() {
        return 0;
    }
    LAZ_TIMER.get(profile as usize).map_or(0, |t| t.load(Ordering::Relaxed))
}

/// Lazarus: the saves Needle (level `level`) has left on day `day`.
pub fn lazarus_saves_left(level: u8, day: i32) -> i32 {
    let used = if LAZ_DAY.load(Ordering::Relaxed) == day { LAZ_USED.load(Ordering::Relaxed) as i32 } else { 0 };
    (by_rank(&LAZARUS_SAVES_RANK, rank_of(NEEDLE, level)) - used).max(0)
}

/// Lazarus at the fall end (anim word 0x1EC) of merc slot `slot` (profile `profile`) with health 0 or less. `needle` =
/// Needle's level when he is on the team, in the sector and able to act (health 15+), else None; `day` = the day now.
/// True = the merc lies dying (the caller sets health 1 and the bleeding mark and Needle says DAY 17): counts the save
/// and starts the timer. False (mod off, an enemy, Needle himself, a dying merc hit again, no save left) = he dies.
pub fn lazarus_save(slot: usize, profile: u8, needle: Option<u8>, day: i32) -> bool {
    let Some(level) = needle else { return false };
    if !merc_perks_on() || slot >= 8 || profile == NEEDLE || profile as usize >= LAZ_TIMER.len()
        || lazarus_dying(profile) != 0 || lazarus_saves_left(level, day) == 0 {
        return false;
    }
    let used = if LAZ_DAY.load(Ordering::Relaxed) == day { LAZ_USED.load(Ordering::Relaxed) } else { 0 };
    LAZ_DAY.store(day, Ordering::Relaxed);
    LAZ_USED.store(used.saturating_add(1), Ordering::Relaxed);
    LAZ_TIMER[profile as usize].store(LAZARUS_TURNS, Ordering::Relaxed);
    find(NEEDLE, FOUND_MOD);
    true
}

/// Lazarus on a bleed tick of profile `profile`: None = not dying (the 1.13b bleed); Some(false) = dying, the tick
/// deals no damage and the timer counts 1 down; Some(true) = the timer ran out: he dies now (the dying ends).
pub fn lazarus_bleed(profile: u8) -> Option<bool> {
    let t = lazarus_dying(profile);
    if t == 0 {
        return None;
    }
    LAZ_TIMER[profile as usize].store(t - 1, Ordering::Relaxed);
    Some(t == 1)
}

/// Lazarus: the dying of profile `profile` ends (first aid starts on him, he dies, he leaves).
pub fn lazarus_end(profile: u8) {
    if let Some(t) = LAZ_TIMER.get(profile as usize) {
        t.store(0, Ordering::Relaxed);
    }
}

/// Lazarus: the first aid point scale (num, den) of medic slot `slot` (profile `profile`, level `level`): LAZARUS_AID
/// for Needle from LAZARUS_AID_RANK (more points for the same charges), else (1, 1).
pub fn lazarus_aid_scale(slot: usize, profile: u8, level: u8) -> (i32, i32) {
    if merc_perks_on() && slot < 8 && profile == NEEDLE && rank_of(NEEDLE, level) >= LAZARUS_AID_RANK {
        find(NEEDLE, FOUND_MOD);
        LAZARUS_AID
    } else {
        (1, 1)
    }
}

/// Lazarus state as side file bytes: the save day (i32 LE), the saves used on it, the 128 dying timers.
pub fn lazarus_bytes() -> Vec<u8> {
    let mut v = LAZ_DAY.load(Ordering::Relaxed).to_le_bytes().to_vec();
    v.push(LAZ_USED.load(Ordering::Relaxed));
    v.extend(LAZ_TIMER.iter().map(|t| t.load(Ordering::Relaxed)));
    v
}

/// The length of lazarus_bytes.
pub const LAZARUS_BYTES: usize = 4 + 1 + 128;

/// Set the Lazarus state from side file bytes (lazarus_bytes); missing bytes = no save used, no dying merc.
pub fn lazarus_set(b: &[u8]) {
    let g = |i: usize| b.get(i).copied().unwrap_or(0);
    LAZ_DAY.store(i32::from_le_bytes([g(0), g(1), g(2), g(3)]), Ordering::Relaxed);
    LAZ_USED.store(g(4), Ordering::Relaxed);
    for (k, t) in LAZ_TIMER.iter().enumerate() {
        t.store(g(5 + k), Ordering::Relaxed);
    }
}

/// The joke trait a merc has besides his mod trait (Insert #15515: Needle's Evil Eye); None with `joke_traits` off.
pub fn joke_trait(profile: u8) -> Option<&'static str> {
    if !joke_traits_on() {
        return None;
    }
    match profile {
        NEEDLE => Some("Evil Eye"),
        SMOKE => Some("Prankster"),
        _ => None,
    }
}

/// Roachburn Blood (Insert #15515 part 2, design #109/#76 c15365): Gary, A.I.M. profile 1.
pub const GARY: u8 = 1;
/// Megan "Sparky" Roachburn, A.I.M. profile 53 (rom/EDT/NEWPROF.EDT).
pub const SPARKY: u8 = 53;
/// Roachburn Blood: his level points count num/den (stat 9 practice and the level share of each stat practice).
pub const ROACH_POINTS: (i32, i32) = (2, 1);
/// Roachburn Blood: (stat, points) added at each new level: health, agility, dexterity, marksmanship (stat numbers
/// of the morning stat changes, docs/spec/strategic.md). The stat top (100) still holds.
pub const ROACH_TRAIN: [(u8, i32); 4] = [(1, 2), (2, 3), (3, 3), (8, 5)];
/// Roachburn Blood: his salary step factor at a new level (1.13b 1.5; a level loss keeps 2/3).
pub const ROACH_SALARY: f64 = 1.75;

/// Roachburn Blood: the level points of a practice gain `delta` of merc row `row` (0..7), profile `profile`. A gain
/// counts ROACH_POINTS for Gary with the mod on; a loss and every other merc keep `delta` (pick: gains only).
pub fn roach_points(row: u8, profile: u8, delta: i32) -> i32 {
    if merc_perks_on() && row < 8 && profile == GARY && delta > 0 {
        find(GARY, FOUND_MOD);
        delta * ROACH_POINTS.0 / ROACH_POINTS.1
    } else {
        delta
    }
}

/// Roachburn Blood: the points stat `stat` of profile `profile` gains per new level (0 = none; mod off = 0).
pub fn roach_train(profile: u8, stat: u8) -> i32 {
    if !merc_perks_on() || profile != GARY {
        return 0;
    }
    ROACH_TRAIN.iter().find(|t| t.0 == stat).map_or(0, |t| t.1)
}

/// Roachburn Blood: the salary step factor of profile `profile` at a new level (mod off or another merc: 1.5).
pub fn roach_salary(profile: u8) -> f64 {
    if merc_perks_on() && profile == GARY {
        find(GARY, FOUND_MOD);
        ROACH_SALARY
    } else {
        1.5
    }
}

pub const SAM: u8 = 2;
/// Old Hand (Insert #15515 part 3, design #76 c15425), Mentor: the level points of a gain of a merc in Sam's sector with
/// a lower level count num/den (stat 9 practice and the level share of each stat practice, as Roachburn Blood).
pub const MENTOR_POINTS: (i32, i32) = (3, 2);
/// Mentor: per team row the remainder (in 1/2 points) that the x 1.5 left. Port state, not saved (pick: a load drops
/// at most half a point).
static MENTOR_REST: [AtomicU8; 8] = [const { AtomicU8::new(0) }; 8];

/// Mentor: the level points of a practice gain `lp` (after Roachburn Blood) of team row `row` with level `level`, when
/// Sam is in the sector at level `sam` (None = not there). A gain of a merc below Sam's level counts x 1.5 (the half
/// points carry to the next gain of the row); a loss, Sam himself and every other case keep `lp`. Mod off: `lp`.
pub fn mentor_points(row: u8, profile: u8, level: u8, sam: Option<u8>, lp: i32) -> i32 {
    let Some(sl) = sam else { return lp };
    if !merc_perks_on() || row >= 8 || profile == SAM || lp <= 0 || level >= sl {
        return lp;
    }
    find(SAM, FOUND_MOD);
    let r = &MENTOR_REST[row as usize];
    let c = lp * MENTOR_POINTS.0 + r.load(Ordering::Relaxed) as i32;
    r.store((c % MENTOR_POINTS.1) as u8, Ordering::Relaxed);
    c / MENTOR_POINTS.1
}

/// Old Hand, Out of breath (downside): Sam's breath cost of a step or an action counts num/den, rounded up.
pub const SAM_BREATH: (i32, i32) = (5, 4);

/// Out of breath: the breath cost `t` (op 31 tire, after the 1.13b scale; > 0 = a cost) of merc `profile`. Sam with
/// the mod on: x 5/4 rounded up (a run step 10 -> 13); a gain (t <= 0), another merc, the mod off: `t`.
pub fn sam_breath(profile: u8, t: i32) -> i32 {
    if !merc_perks_on() || profile != SAM || t <= 0 {
        return t;
    }
    find(SAM, FOUND_MOD);
    (t * SAM_BREATH.0 + SAM_BREATH.1 - 1) / SAM_BREATH.1
}

/// Old Hand, Trap sense: Sam with no working detector in hand finds a hidden armed mine on a tile next to him (the first
/// step of each view ray) with chance wisdom * num / den %.
pub const TRAP_SENSE: (i32, i32) = (1, 2);
/// Trap sense: the sector where Sam said DAY 4 for a found mine (0xFF = none). Port state, not saved (pick: after a
/// load he may say it once more in the same sector).
static TRAP_SENSE_SECTOR: AtomicU8 = AtomicU8::new(0xFF);

/// Trap sense: the find chance (%) of merc `profile` with wisdom `wisdom`; None = no second path (the mod off, another
/// merc, a working detector in hand: the 1.13b detector path rules then).
pub fn trap_sense_chance(profile: u8, wisdom: u8, detector: bool) -> Option<i32> {
    if !merc_perks_on() || profile != SAM || detector {
        return None;
    }
    Some(wisdom as i32 * TRAP_SENSE.0 / TRAP_SENSE.1)
}

/// Trap sense: true when Sam's find in sector `sector` plays DAY 4 (once per sector; a new sector plays it again).
pub fn trap_sense_quote(sector: u8) -> bool {
    find(SAM, FOUND_MOD);
    TRAP_SENSE_SECTOR.swap(sector, Ordering::Relaxed) != sector
}

pub const BOSS: u8 = 3;

/// Fix the Unfixable (Insert #15515 part 4, design #109 c15387), Rank I: true when repair merc `profile` is Boss with
/// the mod on. Then the repair points left after his own places go to the places of the other team mercs (team order,
/// same steps), and his tool kit does not wear. Mod off or another merc: false (the 1.13b repair).
pub fn team_repair(profile: u8) -> bool {
    if !merc_perks_on() || profile != BOSS {
        return false;
    }
    find(BOSS, FOUND_MOD);
    true
}

/// Fix the Unfixable Rank II: from this rank a jam in Boss's hand clears at once (1.13b: roll 0..99 < 20 + mech / 2).
pub const BOSS_UNJAM_RANK: u8 = 2;

/// Fix the Unfixable Rank II: true when merc `profile` at level `level` clears a jam with no roll (Boss at Rank II+,
/// the mod on). Else false: the 1.13b roll.
pub fn boss_unjam(profile: u8, level: u8) -> bool {
    if !merc_perks_on() || profile != BOSS || rank_of(profile, level) < BOSS_UNJAM_RANK {
        return false;
    }
    find(BOSS, FOUND_MOD);
    true
}

/// Fix the Unfixable, Demanding (Rank I): true when merc `profile` is Boss with the mod on. At the morning pay, when the
/// 1.13b "Not enough funds" dialog would open, a live Boss leaves first with PST quote 4, paid nothing (non-payments + 1,
/// as a dismiss in the dialog). Mod off or another merc: false (1.13b).
pub fn boss_demanding(profile: u8) -> bool {
    if !merc_perks_on() || profile != BOSS {
        return false;
    }
    find(BOSS, FOUND_MOD);
    true
}

/// Demanding: Boss's PST quote about the people who leave without pay.
pub const BOSS_LEAVE_QUOTE: i32 = 4;

/// Fix the Unfixable Rank III: from this rank Boss repairs a condition up to `BOSS_TOP`.
pub const BOSS_TOP_RANK: u8 = 3;
/// Fix the Unfixable Rank III: the top condition of Boss's repair (ruled 110, Insert #15515 table).
pub const BOSS_TOP: i32 = 110;

/// The top condition of the repair by merc `profile` at level `level`: `BOSS_TOP` for Boss at Rank III+ with the mod
/// on, else 100 (1.13b).
pub fn repair_top(profile: u8, level: u8) -> i32 {
    if !merc_perks_on() || profile != BOSS || rank_of(profile, level) < BOSS_TOP_RANK {
        return 100;
    }
    find(BOSS, FOUND_MOD);
    BOSS_TOP
}

pub const SMOKE: u8 = 4;

/// Smart Charges Rank I: a failed disarm that misses the chance by less than this cancels (no blast).
pub const SMART_MARGIN: i32 = 15;
/// Smart Charges: from this rank every failed disarm cancels.
pub const SMART_SAFE_RANK: u8 = 2;
/// Smart Charges: the condition of a disarmed Mine / Detonator / Plastic Explosive by rank (I, II, III); 1.13b 1..10.
pub const SMART_SALVAGE: [i32; 3] = [50, 100, 100];

/// Smart Charges (Insert #15515 part 5, design #109 c15389): true when the failed disarm roll `roll` (random(100) >=
/// `chance`) of merc `profile` at level `level` cancels: no blast, he can try again. Smoke at Rank I: a miss by less
/// than `SMART_MARGIN`; Rank II+: every fail. Mod off or another merc: false (1.13b: a fail sets it off).
pub fn smart_cancel(profile: u8, level: u8, roll: i32, chance: i32) -> bool {
    if !merc_perks_on() || profile != SMOKE {
        return false;
    }
    let cancel = rank_of(profile, level) >= SMART_SAFE_RANK || roll - chance < SMART_MARGIN;
    if cancel {
        find(SMOKE, FOUND_MOD);
    }
    cancel
}

/// Smart Charges: the condition of a Mine, Detonator or Plastic Explosive that merc `profile` at level `level` gets
/// back from a disarm (`SMART_SALVAGE` by rank), or None (1.13b: the random 1..9 / 1..10 stays).
pub fn smart_salvage(profile: u8, level: u8) -> Option<u8> {
    if !merc_perks_on() || profile != SMOKE {
        return None;
    }
    find(SMOKE, FOUND_MOD);
    Some(by_rank(&SMART_SALVAGE, rank_of(profile, level)) as u8)
}

/// Smart Charges, Never dud (Rank I): true when thrower `profile` is Smoke with the mod on: his thrown explosive goes off
/// at impact with no dud roll (1.13b: condition >= 10 and random(100) - random(50) < condition). Else false.
pub fn never_dud(profile: u8) -> bool {
    if !merc_perks_on() || profile != SMOKE {
        return false;
    }
    find(SMOKE, FOUND_MOD);
    true
}

pub const JIMMY: u8 = 5;
/// In and Out: from this rank the mission safe uses his lock skill too.
pub const IN_OUT_SAFE_RANK: u8 = 2;

/// In and Out (Insert #15515 part 6, design #109 c15393): the lock skill of merc `profile` at level `level` with
/// mechanical `mech` and dexterity `dex`: mech x dex / 100 + level x 5 (wisdom drops out) for Jimmy with the mod on, at
/// a door (`safe` false, every rank) or at the mission safe (`safe` true, Rank II+). None: the 1.13b skill stays.
pub fn in_out_skill(profile: u8, level: u8, mech: i32, dex: i32, safe: bool) -> Option<i32> {
    if !merc_perks_on() || profile != JIMMY || (safe && rank_of(profile, level) < IN_OUT_SAFE_RANK) {
        return None;
    }
    find(JIMMY, FOUND_MOD);
    Some(mech * dex / 100 + level as i32 * 5)
}

/// In and Out: the first ground pick-up AP of a screen by rank (I, II, III); 1.13b 4.
pub const IN_OUT_PICKUP: [i32; 3] = [3, 2, 1];
/// In and Out: a crate's lock value x num / den by rank (I, II, III) before the force test.
pub const IN_OUT_CRATE: [(i32, i32); 3] = [(3, 4), (2, 3), (1, 2)];

/// In and Out (the smash and grab): the AP of the first ground pick-up in a screen of merc `profile` at level `level`
/// (`IN_OUT_PICKUP` for Jimmy with the mod on, else the 1.13b 4).
pub fn in_out_pickup_ap(profile: u8, level: u8) -> i32 {
    if !merc_perks_on() || profile != JIMMY {
        return 4;
    }
    find(JIMMY, FOUND_MOD);
    by_rank(&IN_OUT_PICKUP, rank_of(profile, level))
}

/// In and Out: the crate lock value `v` that the force test of merc `profile` at level `level` uses (v x
/// `IN_OUT_CRATE` for Jimmy with the mod on and v > 0, else v).
pub fn in_out_crate(profile: u8, level: u8, v: i32) -> i32 {
    if !merc_perks_on() || profile != JIMMY || v <= 0 {
        return v;
    }
    find(JIMMY, FOUND_MOD);
    let (a, b) = IN_OUT_CRATE[(rank_of(profile, level).clamp(1, RANK_MAX) - 1) as usize];
    (v * a / b).max(1)
}

/// Honest Criminal (In and Out's downside): Jimmy's greed at the morning pay (1.13b: 3).
pub const HONEST_GREED: i32 = 2;

/// Honest Criminal: the greed (days of pay he may carry before he runs off) of merc `profile` whose greed byte is
/// `greed`: `HONEST_GREED` for Jimmy with the mod on when his byte is higher, else `greed`.
pub fn honest_greed(profile: u8, greed: i32) -> i32 {
    if !merc_perks_on() || profile != JIMMY || greed <= HONEST_GREED {
        return greed;
    }
    find(JIMMY, FOUND_MOD);
    HONEST_GREED
}

/// In and Out: true when a failed lock pick of merc `profile` does not wear his kit (Jimmy with the mod on; the
/// Random call stays). Else false.
pub fn in_out_no_wear(profile: u8) -> bool {
    merc_perks_on() && profile == JIMMY
}

/// In and Out, the buff after a picked lock: extra max AP while it runs, by rank (I, II, III).
pub const IN_OUT_BUFF_AP: [i32; 3] = [3, 3, 5];
/// In and Out: + to hit while the buff runs, by rank.
pub const IN_OUT_BUFF_HIT: [i32; 3] = [0, 10, 10];
/// In and Out: the mercs' turn refills that get the buff AP, by rank.
pub const IN_OUT_BUFF_TURNS: [i32; 3] = [2, 2, 3];
/// In and Out: door tiles a day that can give the AP back (more picks that day give nothing).
pub const IN_OUT_TILE_MAX: usize = 32;
/// In and Out: side file bytes (turns left, tile count, IN_OUT_TILE_MAX x [sector, tile u16 LE]).
pub const IN_OUT_BYTES: usize = 2 + 3 * IN_OUT_TILE_MAX;
/// In and Out: turn refills left of the buff (0: none). Port state, side file version 8.
static IN_OUT_TURNS: AtomicU8 = AtomicU8::new(0);
/// In and Out: (sector, tile) of the doors that gave the AP back today.
static IN_OUT_TILES: std::sync::Mutex<Vec<(u8, u16)>> = std::sync::Mutex::new(Vec::new());

/// In and Out (design #109 c15393): merc `profile` at level `level` picked the lock of door `tile` in sector `sector`
/// with `ap` AP left and max AP `max`. Jimmy with the mod on and a door that did not give it today: the door goes in
/// today's list, the buff restarts (no stacking) and the result is his new AP left = ap + max / 2, never above max
/// (an AP left above max stays). Else None (no change).
pub fn in_out_picked(profile: u8, level: u8, sector: u8, tile: i32, ap: i32, max: i32) -> Option<i32> {
    if !merc_perks_on() || profile != JIMMY {
        return None;
    }
    let mut t = IN_OUT_TILES.lock().ok()?;
    let key = (sector, tile as u16);
    if t.contains(&key) || t.len() >= IN_OUT_TILE_MAX {
        return None;
    }
    t.push(key);
    IN_OUT_TURNS.store(by_rank(&IN_OUT_BUFF_TURNS, rank_of(profile, level)) as u8, Ordering::Relaxed);
    find(JIMMY, FOUND_MOD);
    Some(if ap >= max { ap } else { (ap + max / 2).min(max) })
}

/// In and Out: the extra max AP of merc `profile` at level `level` (the buff runs: IN_OUT_BUFF_AP; else 0).
pub fn in_out_buff_ap(profile: u8, level: u8) -> i32 {
    if !merc_perks_on() || profile != JIMMY || IN_OUT_TURNS.load(Ordering::Relaxed) == 0 {
        return 0;
    }
    by_rank(&IN_OUT_BUFF_AP, rank_of(profile, level))
}

/// In and Out: the + to hit of merc `profile` at level `level` (the buff runs: IN_OUT_BUFF_HIT; else 0).
pub fn in_out_buff_hit(profile: u8, level: u8) -> i32 {
    if !merc_perks_on() || profile != JIMMY || IN_OUT_TURNS.load(Ordering::Relaxed) == 0 {
        return 0;
    }
    by_rank(&IN_OUT_BUFF_HIT, rank_of(profile, level))
}

/// In and Out: the mercs' turn refill is done (turns.rs New turn after step 12): one buff turn less.
pub fn in_out_turn_end() {
    let v = IN_OUT_TURNS.load(Ordering::Relaxed);
    IN_OUT_TURNS.store(v.saturating_sub(1), Ordering::Relaxed);
}

/// In and Out: a new day (dawn.rs) or a new game: the buff ends and every door can give the AP back again.
pub fn in_out_morning() {
    IN_OUT_TURNS.store(0, Ordering::Relaxed);
    if let Ok(mut t) = IN_OUT_TILES.lock() {
        t.clear();
    }
}

/// In and Out: the buff turns left (for the front-end and the tests).
pub fn in_out_turns() -> u8 {
    IN_OUT_TURNS.load(Ordering::Relaxed)
}

/// In and Out: the side file bytes (IN_OUT_BYTES).
pub fn in_out_bytes() -> Vec<u8> {
    let t = IN_OUT_TILES.lock().map(|t| t.clone()).unwrap_or_default();
    let mut v = vec![IN_OUT_TURNS.load(Ordering::Relaxed), t.len() as u8];
    for (s, k) in &t {
        v.push(*s);
        v.extend(k.to_le_bytes());
    }
    v.resize(IN_OUT_BYTES, 0);
    v
}

/// In and Out: set the state from side file bytes (short or none: no buff, no door used today).
pub fn in_out_set(b: &[u8]) {
    in_out_morning();
    if b.len() < IN_OUT_BYTES {
        return;
    }
    IN_OUT_TURNS.store(b[0], Ordering::Relaxed);
    if let Ok(mut t) = IN_OUT_TILES.lock() {
        for i in 0..(b[1] as usize).min(IN_OUT_TILE_MAX) {
            let o = 2 + 3 * i;
            t.push((b[o], u16::from_le_bytes([b[o + 1], b[o + 2]])));
        }
    }
}

pub const DOC: u8 = 6;
/// Triage Rank I: the patient of a bandaging Doc gets this to be hit (the 1.13b bandage animation term on Doc).
pub const TRIAGE_COVER: i32 = -20;
/// Triage: from this rank first aid starts for TRIAGE_START_AP and his first point stops the bleeding.
pub const TRIAGE_FAST_RANK: u8 = 2;
/// Triage Rank II: the AP of a first aid start (1.13b 5).
pub const TRIAGE_START_AP: i32 = 2;
/// Triage: from this rank Doc and his patient get TRIAGE_EXTRA more to be hit while he bandages.
pub const TRIAGE_EXTRA_RANK: u8 = 3;
pub const TRIAGE_EXTRA: i32 = -10;

/// Triage (Insert #15515 part 7, design #109 c15406): true when medic `profile` with item `hand` in his hand and
/// animation `anim` bandages (task `task` 5 = a teammate, 6 = himself): Doc with the mod on, a first aid kit (0x49) or a
/// medical kit (0x4A), animation 14..16 (start 0xE, loop 0xF).
pub fn triage_bandages(profile: u8, task: u8, hand: u8, anim: u16) -> bool {
    merc_perks_on() && profile == DOC && matches!(task, 5 | 6) && matches!(hand, 0x49 | 0x4A) && (14..=16).contains(&anim)
}

/// Triage: the to-be-hit term of a target while Doc (level `level`) bandages. `patient` true = the target is the merc on
/// his task tile (task 5), false = Doc himself. `anim_term` = the target's own 1.13b animation term (-20) applied.
/// Patient: TRIAGE_COVER when his own term did not apply; Rank III: TRIAGE_EXTRA more for Doc and the patient.
pub fn triage_hit(level: u8, patient: bool, anim_term: bool) -> i32 {
    let rank = rank_of(DOC, level);
    let mut c = if patient && !anim_term { TRIAGE_COVER } else { 0 };
    if rank >= TRIAGE_EXTRA_RANK {
        c += TRIAGE_EXTRA;
    }
    if c != 0 {
        find(DOC, FOUND_MOD);
    }
    c
}

/// Triage Rank II: the AP that medic `profile` at level `level` pays to start first aid (1.13b 5).
pub fn triage_start_ap(profile: u8, level: u8) -> i32 {
    if !merc_perks_on() || profile != DOC || rank_of(profile, level) < TRIAGE_FAST_RANK {
        return 5;
    }
    find(DOC, FOUND_MOD);
    TRIAGE_START_AP
}

/// Triage Rank II: true when the first aid points of medic `profile` at level `level` stop the patient's bleeding
/// (+0x186 / +0x187 cleared) at any health (1.13b: only once the patient is at 15 health).
pub fn triage_stops_bleed(profile: u8, level: u8) -> bool {
    let on = merc_perks_on() && profile == DOC && rank_of(profile, level) >= TRIAGE_FAST_RANK;
    if on {
        find(DOC, FOUND_MOD);
    }
    on
}

/// Triage, Improving Shot (every rank): the marksmanship progress `delta` of a practice of merc `profile`: x 2 for a
/// gain of Doc with the mod on; a loss and any other merc stay.
pub fn improving_shot(profile: u8, delta: i32) -> i32 {
    if !merc_perks_on() || profile != DOC || delta <= 0 {
        return delta;
    }
    find(DOC, FOUND_MOD);
    delta * 2
}

/// Triage, downside No One Left Behind: a teammate under this health holds Doc in the sector.
pub const LEFT_BEHIND_HP: i8 = 15;

/// One merc of the team in the current sector (slots 0..7 with in-sector and alive set), for No One Left Behind.
#[derive(Clone, Copy)]
pub struct SectorMerc {
    pub profile: u8,
    pub hp: i8,
    /// +0x186 = 1 (the bleeding mark).
    pub bleeding: bool,
    /// A first aid kit (0x49) or a medical kit (0x4A) in one of his 12 places.
    pub kit: bool,
}

/// Triage, downside No One Left Behind (every rank; design #109 c15406): the index in `team` of Doc when he refuses
/// the sector exit: Doc is in the sector, another merc there bleeds or has under LEFT_BEHIND_HP health, and someone
/// there carries a kit. None = the leave goes on (mod off, no Doc, no kit, nobody hurt: 1.13b).
pub fn left_behind(team: &[SectorMerc]) -> Option<usize> {
    if !merc_perks_on() {
        return None;
    }
    let d = team.iter().position(|m| m.profile == DOC && m.hp > 0)?;
    let hurt = team.iter().enumerate().any(|(i, m)| i != d && m.hp > 0 && (m.bleeding || m.hp < LEFT_BEHIND_HP));
    if !hurt || !team.iter().any(|m| m.kit) {
        return None;
    }
    find(DOC, FOUND_MOD);
    Some(d)
}

pub const BETH: u8 = 8;
/// Eager Student, Watch and Learn: a teammate on duty with this much more in a stat teaches it.
pub const WATCH_GAP: i32 = 20;
/// Eager Student: from this rank Watch and Learn gives the full TRAIN amount (Rank I half).
pub const WATCH_FULL_RANK: u8 = 2;
/// Eager Student, Watch and Learn: (practice stat number, duty offset, TRAIN multiplier) of MED, MRK and DEX
/// (duties.rs train: MED / MRK x 12, DEX x 4).
pub const WATCH_STATS: [(i32, usize, i32); 3] = [(5, 0x18E, 12), (8, 0x191, 12), (3, 0x18C, 4)];

/// Eager Student, Watch and Learn (Insert #15515 part 8, design #109 c15408): the practice rolls (flag 1) that merc
/// `profile` at level `level` with `mine` in a stat gets in the morning after a day ON DUTY, when `teacher` is the best
/// value of that stat among her teammates ON DUTY that day (None = no such teammate) and `m` the TRAIN multiplier of
/// the stat. Beth with the mod on and a teacher WATCH_GAP+ better: (100 - mine) x m, half at Rank I. Else 0.
pub fn watch_learn(profile: u8, level: u8, mine: i32, teacher: Option<i32>, m: i32) -> i32 {
    if !merc_perks_on() || profile != BETH || teacher.map_or(true, |t| t < mine + WATCH_GAP) {
        return 0;
    }
    find(BETH, FOUND_MOD);
    let n = (100 - mine).max(0) * m;
    if rank_of(BETH, level) >= WATCH_FULL_RANK { n } else { n / 2 }
}

/// Eager Student, downside Benched: the duty value of REST (strategic.md duty table: ON DUTY 0, REST 1).
pub const BENCH_DUTY: u8 = 1;
/// Eager Student, Benched: the progress row indices (stat number - 1) that lose their gains: AGI, DEX, WIS, MED, EXPL,
/// MECH, MRK. Health (0) and level (8) stay.
pub const BENCH_STATS: std::ops::RangeInclusive<usize> = 1..=7;

/// Eager Student, downside Benched (every rank; design #109 c15416): in the morning after a day on REST duty, before
/// the stat changes, each progress value of Beth in BENCH_STATS above 0 becomes 0 (a value below 0 stays). `row` = her
/// 9 progress values. True = the rule ran (Beth, mod on, REST); false = the row is unchanged (1.13b).
pub fn benched(profile: u8, duty: u8, row: &mut [i16; 9]) -> bool {
    if !merc_perks_on() || profile != BETH || duty != BENCH_DUTY {
        return false;
    }
    find(BETH, FOUND_MOD);
    for i in BENCH_STATS {
        row[i] = row[i].min(0);
    }
    true
}

/// Eager Student, Follow My Lead: + to hit by rank (I, II, III).
pub const FOLLOW_HIT: [i32; 3] = [10, 10, 20];
/// Follow My Lead: the targets (bit = soldier slot 0..47, not a merc slot) that a merc other than Beth shot at since
/// the last mercs' turn refill (CUR) and in the turn before it (OLD). Port state, side file version 9.
static FOLLOW_CUR: AtomicU64 = AtomicU64::new(0);
static FOLLOW_OLD: AtomicU64 = AtomicU64::new(0);
/// Follow My Lead: side file bytes (CUR u64 LE, OLD u64 LE).
pub const FOLLOW_BYTES: usize = 16;

/// Follow My Lead (design #109 c15408): merc slot `shooter` (profile `profile`) fires at the soldier in slot `target`
/// (Fire gun step 4, the tile's occupant). A merc other than Beth on a target that is no merc: the target gets the mark.
pub fn follow_mark(shooter: usize, profile: u8, target: usize) {
    if !merc_perks_on() || shooter >= 8 || profile == BETH || !(8..48).contains(&target) {
        return;
    }
    FOLLOW_CUR.fetch_or(1u64 << target, Ordering::Relaxed);
}

/// Follow My Lead: the + to hit of merc `profile` at level `level` against the soldier in slot `target` (Beth with the
/// mod on and a marked target: FOLLOW_HIT by rank; else 0).
pub fn follow_hit(profile: u8, level: u8, target: usize) -> i32 {
    if !merc_perks_on() || profile != BETH || !(8..48).contains(&target) {
        return 0;
    }
    if (FOLLOW_CUR.load(Ordering::Relaxed) | FOLLOW_OLD.load(Ordering::Relaxed)) >> target & 1 == 0 {
        return 0;
    }
    find(BETH, FOUND_MOD);
    by_rank(&FOLLOW_HIT, rank_of(profile, level))
}

/// Follow My Lead: the mercs' turn refill is done (turns.rs New turn after step 12): the marks of the turn before go,
/// this turn's marks become the old ones. So a mark holds through the enemies' turn and the next mercs' turn: "since
/// her last turn" (claude pick: one turn more than her last action, as the team moves together).
pub fn follow_turn_end() {
    FOLLOW_OLD.store(FOLLOW_CUR.swap(0, Ordering::Relaxed), Ordering::Relaxed);
}

/// Follow My Lead: a new day (dawn.rs) or a new game: no marks.
pub fn follow_clear() {
    FOLLOW_CUR.store(0, Ordering::Relaxed);
    FOLLOW_OLD.store(0, Ordering::Relaxed);
}

/// Follow My Lead: the side file bytes (FOLLOW_BYTES).
pub fn follow_bytes() -> Vec<u8> {
    let mut v = FOLLOW_CUR.load(Ordering::Relaxed).to_le_bytes().to_vec();
    v.extend(FOLLOW_OLD.load(Ordering::Relaxed).to_le_bytes());
    v
}

/// Follow My Lead: set the marks from side file bytes (short or none: no marks).
pub fn follow_set(b: &[u8]) {
    follow_clear();
    if b.len() >= FOLLOW_BYTES {
        FOLLOW_CUR.store(u64::from_le_bytes(b[..8].try_into().unwrap()), Ordering::Relaxed);
        FOLLOW_OLD.store(u64::from_le_bytes(b[8..16].try_into().unwrap()), Ordering::Relaxed);
    }
}

pub const BUD: u8 = 10;
/// Brown Noser, Loyal Pay: the factor of a level step up (1.13b 1.5).
pub const LOYAL_RISE: f64 = 1.25;
/// Brown Noser, Teacher's Pets: from this rank the other Informers get Loyal Pay too.
pub const PETS_RANK: u8 = 2;
/// Brown Noser, Inside Track: + to hit per other Informer by rank (I, II, III) and the cap.
pub const TRACK_HIT: [i32; 3] = [3, 3, 5];
pub const TRACK_CAP: [i32; 3] = [12, 12, 20];
/// The 1.13b Informer personality (soldier +0x19C, NEWPROF.EDT +0x2F).
pub const INFORMER: u8 = 1;

/// The factor of one level step up of the salary (stats.rs stat changes 6a) of merc `profile` with personality
/// `personality`, when `bud_level` is the level of a live Bud in the team (None: no Bud). Mod off: 1.5 (1.13b). Gary:
/// roach_salary (his Roachburn Blood stays, design #109 c15411). Bud: LOYAL_RISE (Loyal Pay, every rank). Another
/// Informer with Bud at Rank II+ in the team: LOYAL_RISE (Teacher's Pets).
pub fn level_rise(profile: u8, personality: u8, bud_level: Option<u8>) -> f64 {
    if !merc_perks_on() || profile == GARY {
        return roach_salary(profile);
    }
    let pet = personality == INFORMER && bud_level.is_some_and(|l| rank_of(BUD, l) >= PETS_RANK);
    if profile == BUD || pet {
        find(BUD, FOUND_MOD);
        return LOYAL_RISE;
    }
    1.5
}

/// Brown Noser, Inside Track: the + to hit of merc `profile` at level `level` when `informers` other Informers (in the
/// sector, alive) are in the team: TRACK_HIT each, up to TRACK_CAP, by rank. Not Bud or the mod off: 0.
pub fn inside_track(profile: u8, level: u8, informers: i32) -> i32 {
    if !merc_perks_on() || profile != BUD || informers <= 0 {
        return 0;
    }
    find(BUD, FOUND_MOD);
    let r = rank_of(profile, level);
    (informers * by_rank(&TRACK_HIT, r)).min(by_rank(&TRACK_CAP, r))
}

/// Brown Noser, downside Not With My Hands (every rank): merc `profile` cannot take DOCTOR (3) or REPAIR (5) duty: the
/// duty menu leaves the two out (as 1.13b does for a merc with no kit). True = Bud with the mod on.
pub fn no_hands(profile: u8) -> bool {
    if !merc_perks_on() || profile != BUD {
        return false;
    }
    find(BUD, FOUND_MOD);
    true
}

pub const VICKI: u8 = 11;
/// Competent: the most it adds to the hit chance (= the old Pacifist Rank III).
pub const COMPETENT_CAP: i32 = 20;

/// Competent (Insert #15515 part 10, design #109 c15412): the + to hit of merc `profile` at level `level` when `levels`
/// are the levels of the team in the sector (alive, Vicki included): floor((rank + 1) x average level - level-1 mercs),
/// at most COMPETENT_CAP; below 0 is a malus. Not Vicki, the mod off or an empty set: 0.
pub fn competent(profile: u8, level: u8, levels: &[u8]) -> i32 {
    if !merc_perks_on() || profile != VICKI || levels.is_empty() {
        return 0;
    }
    find(VICKI, FOUND_MOD);
    let (n, sum) = (levels.len() as i32, levels.iter().map(|&l| l as i32).sum::<i32>());
    let ones = levels.iter().filter(|&&l| l == 1).count() as i32;
    let m = rank_of(profile, level) as i32 + 1;
    (m * sum - ones * n).div_euclid(n).min(COMPETENT_CAP)
}

pub const EARS: u8 = 13;
/// Big Ears: the hearing bonus (+0x1D0) it adds by rank (I, II, III); 1 point = about 1 tile of hearing range.
pub const BIG_EARS: [i32; 3] = [3, 5, 7];
/// Master of None: practice raises none of his stats 1..8 above this (a stat already above keeps its value).
pub const NONE_TOP: i32 = 75;

/// Big Ears (Insert #15515 part 11, design #109 c15413): the hearing bonus that merc `profile` at level `level` adds to
/// +0x1D0 at each place that sets it (sector start, inventory change, 1.15m wear). Not Ears or the mod off: 0.
pub fn big_ears(profile: u8, level: u8) -> u8 {
    if !merc_perks_on() || profile != EARS {
        return 0;
    }
    find(EARS, FOUND_MOD);
    by_rank(&BIG_EARS, rank_of(profile, level)) as u8
}

/// Big Ears, downside Master of None (every rank): the top of a stat now at `v` that practice can reach for merc
/// `profile`: NONE_TOP, or `v` when it is already above. Not Ears or the mod off: None (the caller's top holds).
pub fn none_top(profile: u8, v: i32) -> Option<i32> {
    if !merc_perks_on() || profile != EARS {
        return None;
    }
    find(EARS, FOUND_MOD);
    Some(NONE_TOP.max(v))
}

/// Smart Charges Rank III: from this rank his explosions reach one ring farther.
pub const SMART_RING_RANK: u8 = 3;

/// Smart Charges Rank III: the extra blast rings of an explosion whose blaster is merc `profile` at level `level`: 1
/// for Smoke at Rank III+ with the mod on, else 0 (1.13b radius).
pub fn smart_ring(profile: u8, level: u8) -> i32 {
    if !merc_perks_on() || profile != SMOKE || rank_of(profile, level) < SMART_RING_RANK {
        return 0;
    }
    find(SMOKE, FOUND_MOD);
    1
}

/// Probation: set when the current explosion already cost Smoke his fine (cleared at each new explosion).
static PROBATION_FINED: AtomicU8 = AtomicU8::new(0);
/// Probation: fines taken and not yet logged by the front-end (profile, amount).
static PROBATION_LOG: std::sync::Mutex<Vec<(u8, i32)>> = std::sync::Mutex::new(Vec::new());

/// Probation: a new explosion starts (Explode step 8 sets its blaster): the next teammate hit may cost a fine again.
pub fn probation_reset() {
    PROBATION_FINED.store(0, Ordering::Relaxed);
}

/// Smart Charges downside Probation (Insert #15515 part 5, design #109 c15389): the blast of merc slot `blaster`
/// (profile `profile`, daily salary `salary`) did damage to merc slot `hit`. When the blaster is Smoke with the mod on,
/// both are merc slots (< 8), `hit` is not Smoke himself and this explosion has no fine yet: A.I.M. fines one day of his
/// pay. Returns the fine (the caller takes it from the balance), else None. The fine waits in a queue for the day log.
pub fn probation_fine(profile: u8, blaster: u8, hit: u8, salary: i32) -> Option<i32> {
    if !merc_perks_on() || profile != SMOKE || blaster >= 8 || hit >= 8 || hit == blaster || salary <= 0 {
        return None;
    }
    if PROBATION_FINED.swap(1, Ordering::Relaxed) != 0 {
        return None;
    }
    find(SMOKE, FOUND_MOD);
    if let Ok(mut q) = PROBATION_LOG.lock() {
        q.push((profile, salary));
    }
    Some(salary)
}

/// Prankster (joke trait of Smoke, Insert #15515 part 5, design #109 c15389): one morning in PRANK_ODDS picks a victim.
pub const PRANK_ODDS: u64 = 5;
/// Prankster: the squares his marked teammate's first thrown explosive of the day lands short (toward the thrower).
pub const PRANK_SHORT: i32 = 2;
/// Prankster: "no marked teammate" in PRANK_MARK and in the side file.
pub const PRANK_NONE: u8 = 0xFF;
/// Prankster: the profile of today's marked teammate (PRANK_NONE: none, or his throw is used up).
static PRANK_MARK: AtomicU8 = AtomicU8::new(PRANK_NONE);
/// Prankster: set by the morning pick, taken by the front-end for the day log line.
static PRANK_NEW: AtomicU8 = AtomicU8::new(PRANK_NONE);

/// Prankster: the roll of day `day`: None on 4 mornings in 5, else Some(index) into a team of `n` (n > 0). Its own
/// splitmix64 seed (day and Smoke's id, salt "PRNK"): the game random does not move, and Lab Rat (Larry's id, no salt)
/// rolls other days.
pub fn prank_roll(day: i32, n: usize) -> Option<usize> {
    if n == 0 {
        return None;
    }
    let mut z = (day as u32 as u64) ^ ((SMOKE as u64) << 32) ^ (0x4B4E_5250u64 << 40);
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z % PRANK_ODDS == 0).then(|| ((z >> 8) % n as u64) as usize)
}

/// Prankster, the morning of day `day`: `team` = (profile, alive) of the team mercs. Yesterday's mark ends. With
/// joke_traits on and Smoke alive in the team, prank_roll picks one live teammate who is not Smoke; the mark and the
/// day log flag are set. Returns the marked profile.
pub fn prank_morning(day: i32, team: &[(u8, bool)]) -> Option<u8> {
    PRANK_MARK.store(PRANK_NONE, Ordering::Relaxed);
    if !joke_traits_on() || !team.iter().any(|&(p, a)| p == SMOKE && a) {
        return None;
    }
    let v: Vec<u8> = team.iter().filter(|&&(p, a)| a && p != SMOKE).map(|&(p, _)| p).collect();
    let m = v[prank_roll(day, v.len())?];
    find(SMOKE, FOUND_MOD);
    PRANK_MARK.store(m, Ordering::Relaxed);
    PRANK_NEW.store(m, Ordering::Relaxed);
    Some(m)
}

/// Prankster: today's marked teammate (None: no mark, or his short throw is used up).
pub fn prank_mark() -> Option<u8> {
    Some(PRANK_MARK.load(Ordering::Relaxed)).filter(|&p| p != PRANK_NONE)
}

/// Prankster: the morning's new mark for the day log (taken once).
pub fn prank_take_new() -> Option<u8> {
    Some(PRANK_NEW.swap(PRANK_NONE, Ordering::Relaxed)).filter(|&p| p != PRANK_NONE)
}

/// Prankster: merc `profile` throws an explosive from tile `me` at tile `t` (tiles of the 56 x 56 map). When he is
/// today's mark (joke_traits on): the mark is used up and the target moves PRANK_SHORT squares toward `me` (one step
/// on each axis at a time, never past `me`). Else `t`.
pub fn prank_throw(profile: u8, me: i32, t: i32) -> i32 {
    if !joke_traits_on() || prank_mark() != Some(profile) || !(0..56 * 56).contains(&me) || !(0..56 * 56).contains(&t) {
        return t;
    }
    PRANK_MARK.store(PRANK_NONE, Ordering::Relaxed);
    find(SMOKE, FOUND_MOD);
    let (mx, my) = (me % 56, me / 56);
    let (mut x, mut y) = (t % 56, t / 56);
    for _ in 0..PRANK_SHORT {
        x -= (x - mx).signum();
        y -= (y - my).signum();
    }
    y * 56 + x
}

/// Prankster: the side file byte (the mark).
pub fn prank_bytes() -> [u8; 1] {
    [PRANK_MARK.load(Ordering::Relaxed)]
}

/// Prankster: set the mark from side file bytes (none: no mark). The day log flag is cleared.
pub fn prank_set(b: &[u8]) {
    PRANK_MARK.store(b.first().copied().unwrap_or(PRANK_NONE), Ordering::Relaxed);
    PRANK_NEW.store(PRANK_NONE, Ordering::Relaxed);
}

/// Probation: the fines since the last call (the front-end writes the day log line).
pub fn probation_take() -> Vec<(u8, i32)> {
    PROBATION_LOG.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default()
}

/// Mentor: clear the carried half points (a new game, a load).
pub fn mentor_clear() {
    for r in &MENTOR_REST {
        r.store(0, Ordering::Relaxed);
    }
    TRAP_SENSE_SECTOR.store(0xFF, Ordering::Relaxed);
}

/// Sibling Rivalry (Insert #17197 part 1, design #76 c17196; first Insert #15515 part 2): the three Roachburn kids.
pub const KIDS: [u8; 3] = [GARY, LARRY, SPARKY];
/// Sibling Rivalry: (kills behind the leader, chance to hit), the last row that is reached counts.
pub const SIBLING_STEPS: [(u8, i32); 3] = [(1, 5), (3, 10), (6, 15)];
/// Sibling Rivalry: the quote of a kid whose kill makes him the only leader (DAY 2).
pub const SIBLING_QUOTE: i32 = 2;

/// Is merc `profile` one of the Roachburn kids (Gary, Larry, Sparky)? Mod off: false.
pub fn is_kid(profile: u8) -> bool {
    merc_perks_on() && KIDS.contains(&profile)
}

/// Sibling Rivalry: does the 1.13b hate rule of merc `profile` against `hated` skip (two different kids: A.I.M.
/// refusal 8, the morning ultimatum, the night leave)? Mod off: false.
pub fn sibling_pair(profile: u8, hated: u8) -> bool {
    let skip = profile != hated && is_kid(profile) && is_kid(hated);
    if skip {
        find(GARY, FOUND_MOD);
    }
    skip
}

/// Sibling Rivalry: the chance to hit change of a kid with `mine` kills when the best other kid on the team has
/// `best`; None = no other kid. The step of SIBLING_STEPS by the gap; a tie or more kills: 0.
pub fn sibling_hit(mine: u8, best: Option<u8>) -> i32 {
    let gap = best.map_or(0, |t| t.saturating_sub(mine));
    match SIBLING_STEPS.iter().rev().find(|s| gap >= s.0) {
        Some(s) => {
            find(GARY, FOUND_MOD);
            s.1
        }
        None => 0,
    }
}

/// Sibling Rivalry: does a kill that takes a kid from `before` to `after` kills make him the only leader over the best
/// other kid with `best`? Pick: from a tie counts (he was not ahead, now he is).
pub fn sibling_passes(before: u8, after: u8, best: u8) -> bool {
    before <= best && after > best
}

/// Roach Motel (Insert #17197 part 2, design #76 c17196): Larry's extra max AP by rank.
pub const MOTEL_AP: [i32; 3] = [2, 3, 3];
/// Roach Motel: the chance to hit after a sibling fired this turn (Gary at every rank, Larry and Sparky from
/// MOTEL_ALL_RANK).
pub const MOTEL_HIT: i32 = 10;
pub const MOTEL_ALL_RANK: u8 = 3;
/// Roach Motel: Sparky's repair duty points x n / 4 by rank (x 1.5, 1.75, 2).
pub const MOTEL_REPAIR: [i32; 3] = [6, 7, 8];
pub const MOTEL_REPAIR_DEN: i32 = 4;
/// Roach Motel + Sibling Rivalry together give a kid at most this much to hit.
pub const KIDS_HIT_CAP: i32 = 20;
/// Roach Motel (part 3): the bonus share (%) of Larry's Lab Rat doses by his own rank while it is active (a bad dose is
/// half as likely: 40 / 30 / 20 % -> 20 / 15 / 10 %).
pub const MOTEL_LAB: [i32; 3] = [80, 85, 90];
/// Roach Motel (part 3): a kid dies while it is active: the other kids and Leon get this to hit, outside KIDS_HIT_CAP,
/// on GRIEF_DAYS days (the day of the death counts, as Concussed).
pub const GRIEF_HIT: i32 = -10;
pub const GRIEF_DAYS: i32 = 2;
/// Col. Leon Roachburn, the father of the kids (mod dg_mercs).
pub const LEON: u8 = 73;
/// Roach Motel: the day on which the grief ends (0 = none).
static GRIEF_END: AtomicI32 = AtomicI32::new(0);

/// Roach Motel: is anybody in grief on day `day`? Mod off: no.
fn grief(day: i32) -> bool {
    merc_perks_on() && day < GRIEF_END.load(Ordering::Relaxed)
}

/// Roach Motel: a merc of profile `profile` dies on day `day`. If he is a kid and the three kids were together (on the
/// team, none of them dead before: +0x188), or the family is in grief already, the grief starts (again). `rd` as in
/// motel_rank. Not by health: one blast can take two kids to 0 before the first of them dies.
pub fn kid_dies(profile: u8, day: i32, rd: impl Fn(usize, usize) -> u8) {
    if !merc_perks_on() || !is_kid(profile) {
        return;
    }
    let here = |p: u8| p == profile || (0..8).any(|k| rd(k, 0x182) != 0 && rd(k, 0x179) == p && rd(k, 0x188) == 0);
    if grief(day) || KIDS.iter().all(|&p| here(p)) {
        GRIEF_END.store(day.saturating_add(GRIEF_DAYS), Ordering::Relaxed);
    }
}

/// Roach Motel: the grief part of the chance to hit of merc `profile` on day `day` (the kids and Leon).
pub fn grief_hit(profile: u8, day: i32) -> i32 {
    if (is_kid(profile) || profile == LEON) && grief(day) { GRIEF_HIT } else { 0 }
}

/// The family state in the side file of a save (ja1front perksave.rs): the day of the last dose, u16 LE, its bonus
/// share, the end day of the grief, u16 LE.
pub const FAMILY_BYTES: usize = 5;
pub fn family_bytes() -> Vec<u8> {
    let day = |d: &AtomicI32| (d.load(Ordering::Relaxed).clamp(0, 0xFFFF) as u16).to_le_bytes();
    let (a, b) = (day(&LAB_DAY), day(&GRIEF_END));
    vec![a[0], a[1], LAB_SHARE.load(Ordering::Relaxed), b[0], b[1]]
}

/// Sets the family state from family_bytes; other bytes (none, an older side file): no dose known, no grief.
pub fn family_set(b: &[u8]) {
    let b: [u8; FAMILY_BYTES] = b.try_into().unwrap_or_default();
    lab_given_set(u16::from_le_bytes([b[0], b[1]]) as i32, b[2] as i32);
    GRIEF_END.store(u16::from_le_bytes([b[3], b[4]]) as i32, Ordering::Relaxed);
}
// Roach Motel: the kids (bit k = KIDS[k]) who made a gun attack since the last refill of the mercs' AP. Port state, by
// profile and not by slot, so a team move needs nothing. Not saved: a load starts with none. Per thread (as the drum
// queue of barrels.rs): a sector test on another thread does not clear it.
thread_local! {
    static KIDS_FIRED: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}

/// Roach Motel: its rank now, 0 = not active. Active while all three kids are on the team (+0x182) and alive (+0x183);
/// the rank = the lowest rank of the three. `rd(slot, offset)` reads the team records 0..7. Mod off: 0, no read.
/// Every rule of the trait asks this function.
pub fn motel_rank(rd: impl Fn(usize, usize) -> u8) -> u8 {
    if !merc_perks_on() {
        return 0;
    }
    KIDS.iter().map(|&p| {
        (0..8).find(|&k| rd(k, 0x182) != 0 && rd(k, 0x179) == p && rd(k, 0x183) as i8 > 0)
            .map_or(0, |k| rank_of(p, rd(k, 0x192)))
    }).min().unwrap_or(0)
}

/// Roach Motel: extra max AP of merc `profile` at trait rank `motel` (Larry only).
pub fn motel_ap(profile: u8, motel: u8) -> i32 {
    if profile == LARRY && motel > 0 { motel_found(by_rank(&MOTEL_AP, motel)) } else { 0 }
}

/// Roach Motel: the chance to hit of kid `profile` at trait rank `motel` when a sibling in his sector fired this turn.
pub fn motel_hit(profile: u8, motel: u8, fired: bool) -> i32 {
    if fired && motel > 0 && (profile == GARY || motel >= MOTEL_ALL_RANK) { motel_found(MOTEL_HIT) } else { 0 }
}

/// Roach Motel: the repair duty points `p` of merc `profile` at trait rank `motel` (Sparky only).
pub fn motel_repair(profile: u8, motel: u8, p: i32) -> i32 {
    if profile == SPARKY && motel > 0 { motel_found(p * by_rank(&MOTEL_REPAIR, motel) / MOTEL_REPAIR_DEN) } else { p }
}

/// Roach Motel: a rule of it acts (perk_display discover). The mark is Sparky's FOUND_MOD bit for all three kids: she
/// has no mod trait of her own.
fn motel_found(v: i32) -> i32 {
    find(SPARKY, FOUND_MOD);
    v
}

/// Papa Roach (Insert #17197 part 4, design #76 c17196): Leon's chance to hit for each living kid in his sector.
pub const PAPA_HIT: i32 = 4;
/// Papa Roach: Leon's extra max AP with all three kids there.
pub const PAPA_AP: i32 = 2;
/// Papa Roach: has Leon said his line about the kids (PST 6) in this game? Side file chunk 11.
static PAPA_SAID: AtomicU8 = AtomicU8::new(0);

/// Papa Roach: Leon's (chance to hit, extra max AP) with `kids` living kids in his sector. No ranks.
pub fn papa_roach(kids: usize) -> (i32, i32) {
    if kids > 0 {
        find(LEON, FOUND_MOD);
    }
    (kids as i32 * PAPA_HIT, if kids >= KIDS.len() { PAPA_AP } else { 0 })
}

/// Papa Roach: does Leon say his line this morning? Once per game, when he and the three kids are on the team, alive.
/// `rd` as in motel_rank. Some(his slot) = he says it now (and never again). Mod off: None.
pub fn papa_says(rd: impl Fn(usize, usize) -> u8) -> Option<usize> {
    if motel_rank(&rd) == 0 || PAPA_SAID.load(Ordering::Relaxed) != 0 {
        return None;
    }
    let k = (0..8).find(|&k| rd(k, 0x182) != 0 && rd(k, 0x179) == LEON && rd(k, 0x183) as i8 > 0)?;
    PAPA_SAID.store(1, Ordering::Relaxed);
    Some(k)
}

/// Papa Roach: the state in the side file of a save, and back (none, an older side file: not said).
pub fn papa_bytes() -> Vec<u8> {
    vec![PAPA_SAID.load(Ordering::Relaxed)]
}
pub fn papa_set(b: &[u8]) {
    PAPA_SAID.store(b.first().map_or(0, |&v| (v != 0) as u8), Ordering::Relaxed);
}

/// Roach Motel: merc `profile` makes a gun attack (Fire gun, after this shot's own chance). No kid: nothing.
pub fn kid_fired(profile: u8) {
    if let Some(k) = KIDS.iter().position(|&p| p == profile).filter(|_| merc_perks_on()) {
        KIDS_FIRED.with(|c| c.set(c.get() | 1 << k));
    }
}

/// Roach Motel: did kid `profile` make a gun attack this turn?
pub fn kid_has_fired(profile: u8) -> bool {
    KIDS.iter().position(|&p| p == profile).is_some_and(|k| KIDS_FIRED.with(|c| c.get()) >> k & 1 != 0)
}

/// Roach Motel: the mercs' turn starts, a sector is set up, or a save is loaded: nobody fired yet.
pub fn kids_fired_clear() {
    KIDS_FIRED.with(|c| c.set(0));
}

/// Sibling Rivalry display (Insert #15515 part 2 rest): which kids are on the team now (bit k = KIDS[k])? The front-end
/// sets it from the team records before it draws a trait name.
static KIDS_ON_TEAM: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Sibling Rivalry display: set from the profile bytes (+0x179) of the living mercs on the team.
pub fn sibling_team_set(team: impl IntoIterator<Item = u8>) {
    let bits = team.into_iter().filter_map(|p| KIDS.iter().position(|&q| q == p)).fold(0u8, |m, k| m | 1 << k);
    KIDS_ON_TEAM.store(bits, Ordering::Relaxed);
}

/// Roach Motel display: its rank now (motel_rank), 0 = not active. The front-end sets it beside sibling_team_set.
static MOTEL_SHOWN: AtomicU8 = AtomicU8::new(0);
pub fn motel_shown_set(rank: u8) {
    MOTEL_SHOWN.store(rank, Ordering::Relaxed);
}

/// Roach Motel display: the rank that kid `profile` shows, 0 = he does not show it. Mod off: 0.
pub fn motel_shown(profile: u8) -> u8 {
    if is_kid(profile) { MOTEL_SHOWN.load(Ordering::Relaxed) } else { 0 }
}

/// The rank that trait `name` of a merc at his own rank `rank` shows: Roach Motel has the rank of the three kids.
pub fn shown_rank(name: &str, rank: u8) -> u8 {
    if name == "Roach Motel" { MOTEL_SHOWN.load(Ordering::Relaxed).max(1) } else { rank }
}

/// Sibling Rivalry display: does merc `profile` show the trait name now? Gary always; Larry and Sparky while another
/// kid is on the team. Mod off: no.
pub fn sibling_shown(profile: u8) -> bool {
    let Some(k) = KIDS.iter().position(|&q| q == profile) else { return false };
    merc_perks_on() && (profile == GARY || KIDS_ON_TEAM.load(Ordering::Relaxed) & !(1 << k) != 0)
}

#[cfg(test)]
mod roach_tests {
    use super::*;

    /// Insert #15515 part 2: Gary's level points x 2 (gains only), the level training stats, the pay factor; another
    /// merc, an enemy row, a loss and the mod off keep the 1.13b numbers.
    #[test]
    fn roach_rules() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let was = merc_perks_on();
        merc_perks_set(true);
        assert_eq!(roach_points(0, GARY, 3), 6);
        assert_eq!(roach_points(7, GARY, 1), 2);
        assert_eq!(roach_points(0, GARY, -2), -2, "a loss stays");
        assert_eq!(roach_points(0, LARRY, 3), 3, "another merc");
        assert_eq!(roach_points(8, GARY, 3), 3, "no team row");
        assert_eq!([1, 2, 3, 4, 5, 6, 7, 8, 9].map(|s| roach_train(GARY, s)), [2, 3, 3, 0, 0, 0, 0, 5, 0]);
        assert_eq!(roach_train(LARRY, 8), 0);
        assert_eq!((roach_salary(GARY), roach_salary(LARRY)), (1.75, 1.5));
        // Sibling Rivalry
        for (a, b) in [(GARY, LARRY), (GARY, SPARKY), (LARRY, SPARKY)] {
            assert!(sibling_pair(a, b) && sibling_pair(b, a) && !sibling_pair(a, a));
        }
        assert!(!sibling_pair(GARY, REUBAN) && !sibling_pair(REUBAN, LARRY) && !sibling_pair(LARRY, REUBAN));
        assert!(!sibling_pair(45, SPARKY) && !sibling_pair(SPARKY, 45) && !sibling_pair(SPARKY, 99));
        assert_eq!([0, 1, 2, 3, 4, 5, 6, 200].map(|gap| sibling_hit(4, Some(4 + gap))), [0, 5, 5, 10, 10, 10, 15, 15]);
        assert_eq!((sibling_hit(4, Some(3)), sibling_hit(0, None)), (0, 0));
        assert!(sibling_passes(3, 4, 3) && sibling_passes(2, 4, 3) && !sibling_passes(4, 5, 3) && !sibling_passes(2, 3, 3));
        // Gary always shows Sibling Rivalry; Larry and Sparky only while another kid is on the team; nobody else.
        assert_eq!(trait_names(GARY, 0), vec!["Roachburn Blood", "Sibling Rivalry"]);
        sibling_team_set([LARRY, REUBAN]);
        assert!(!trait_names(LARRY, 0).contains(&"Sibling Rivalry") && sibling_shown(GARY) && !sibling_shown(REUBAN));
        sibling_team_set([REUBAN, GARY]);
        assert!(trait_names(LARRY, 0).contains(&"Sibling Rivalry") && !trait_names(REUBAN, 0).contains(&"Sibling Rivalry"));
        sibling_team_set([SPARKY]);
        assert!(sibling_shown(LARRY) && !sibling_shown(SPARKY));
        sibling_team_set([SPARKY, LARRY]);
        assert!(sibling_shown(LARRY) && trait_names(SPARKY, 5) == vec!["Sibling Rivalry", "Cannot Swim"]);
        merc_perks_set(false);
        assert!(!KIDS.iter().any(|&p| is_kid(p) || sibling_shown(p) || sibling_pair(p, GARY)));
        merc_perks_set(true);
        // discover: found once a rule fired (Gary's mod bit), for all the kids
        let pd = perk_display();
        perk_display_set(1);
        found_clear();
        assert!(!trait_shown(LARRY, 0).contains(&"Sibling Rivalry"));
        find(GARY, FOUND_MOD);
        assert!(trait_shown(LARRY, 0).contains(&"Sibling Rivalry") && trait_shown(GARY, 0).contains(&"Sibling Rivalry"));
        found_clear();
        perk_display_set(pd);
        sibling_team_set([]);
        let card = trait_card("Sibling Rivalry");
        for (gap, hit) in SIBLING_STEPS {
            assert!(card.contains(&format!("+{hit}")) && card.contains(&gap.to_string()), "{card}");
        }
        let card = trait_card("Roachburn Blood");
        // Insert #15929: plain words; the numbers stay in docs/mods/new_traits.md.
        for n in ["twice as fast", "marksmanship, agility, dexterity, health", "Pay rises fast"] {
            assert!(card.contains(n), "card text: {} in {:?}", n, card);
        }
        merc_perks_set(false);
        assert_eq!((roach_points(0, GARY, 3), roach_train(GARY, 8), roach_salary(GARY)), (3, 0, 1.5));
        assert!(!is_kid(GARY) && !sibling_pair(GARY, LARRY));
        assert_eq!(trait_names(GARY, 0), Vec::<&str>::new());
        sibling_team_set([GARY]);
        assert!(!sibling_shown(LARRY) && !sibling_shown(GARY));
        sibling_team_set([]);
        merc_perks_set(was);
    }
}

#[cfg(test)]
mod sam_tests {
    use super::*;

    /// Insert #15515 part 3: Sam's Old Hand. Out of breath: a cost x 5/4 rounded up for Sam only, a gain unchanged;
    /// Mentor: x 1.5 with the half point carried, only below Sam's level and with Sam there; mod off = 1.13b.
    #[test]
    fn old_hand_rules() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let was = merc_perks_on();
        merc_perks_set(true);
        assert_eq!((sam_breath(SAM, 10), sam_breath(SAM, 4), sam_breath(SAM, 1), sam_breath(SAM, -50), sam_breath(SAM, 0)),
                   (13, 5, 2, -50, 0));
        assert_eq!((sam_breath(GARY, 10), sam_breath(NEEDLE, 4)), (10, 4));
        mentor_clear();
        assert_eq!((mentor_points(0, IVAN, 1, Some(4), 1), mentor_points(0, IVAN, 1, Some(4), 1)), (1, 2), "half carried");
        assert_eq!((mentor_points(1, IVAN, 3, Some(4), 4), mentor_points(1, IVAN, 4, Some(4), 4)), (6, 4));
        assert_eq!((mentor_points(2, SAM, 1, Some(4), 4), mentor_points(2, IVAN, 1, None, 4), mentor_points(2, IVAN, 1, Some(4), -3)),
                   (4, 4, -3));
        assert!(trait_card("Old Hand").contains("1.5 times") && trait_card("Old Hand").contains("Tires faster"));
        assert!(trait_card("Old Hand").contains("find mines"), "card names Trap sense");
        assert_eq!(trait_names(SAM, 0), vec!["Old Hand"]);
        // Trap sense: wisdom / 2 for Sam without a working detector only; DAY 4 once per sector.
        assert_eq!((trap_sense_chance(SAM, 91, false), trap_sense_chance(SAM, 91, true), trap_sense_chance(GARY, 91, false)),
                   (Some(45), None, None));
        assert_eq!((trap_sense_quote(59), trap_sense_quote(59), trap_sense_quote(60), trap_sense_quote(59)),
                   (true, false, true, true));
        mentor_clear();
        assert!(trap_sense_quote(60), "a load / new game clears the sector");
        merc_perks_set(false);
        mentor_clear();
        assert_eq!(trap_sense_chance(SAM, 91, false), None);
        assert_eq!((sam_breath(SAM, 10), mentor_points(0, IVAN, 1, Some(4), 4)), (10, 4));
        assert!(trait_names(SAM, 0).is_empty());
        merc_perks_set(was);
    }
}

#[cfg(test)]
mod boss_tests {
    use super::*;

    /// Insert #15515 part 4: Fix the Unfixable. Team repair for Boss with the mod only; the jam clear needs no roll
    /// from Rank II (NEWPROF level 3 -> level 4), not at Rank I, not for another merc, not with the mod off.
    #[test]
    fn boss_rules() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let was = merc_perks_on();
        let mut edt = vec![0u8; 0x5A * 70];
        edt[BOSS as usize * 0x5A + 0x44] = 3;
        edt[SAM as usize * 0x5A + 0x44] = 3;
        start_levels_set(&edt);
        merc_perks_set(true);
        assert!(team_repair(BOSS) && !team_repair(SAM));
        assert_eq!((boss_unjam(BOSS, 3), boss_unjam(BOSS, 4), boss_unjam(BOSS, 9), boss_unjam(SAM, 9)), (false, true, true, false));
        assert!(boss_demanding(BOSS) && !boss_demanding(SAM));
        assert_eq!((repair_top(BOSS, 3), repair_top(BOSS, 4), repair_top(BOSS, 5), repair_top(BOSS, 9), repair_top(SAM, 9)),
                   (100, 100, 110, 110, 100));
        assert!(trait_card_rank("Fix the Unfixable", 1).contains("Leaves first") && !trait_card_rank("Fix the Unfixable", 2).contains("110"));
        assert!(trait_card_rank("Fix the Unfixable", 3).contains("110%"));
        assert_eq!((rank_label("Fix the Unfixable", 2), rank_label("Fix the Unfixable", 3)),
                   ("Fix the Unfixable II".to_string(), "Unfixable III".to_string()));
        assert!(!trait_card_rank("Fix the Unfixable", 1).contains("jams") && trait_card_rank("Fix the Unfixable", 2).contains("His jams clear"));
        assert_eq!(trait_names(BOSS, 0), vec!["Fix the Unfixable"]);
        assert_eq!(short_name("Fix the Unfixable"), "Unfixable");
        merc_perks_set(false);
        assert!(!team_repair(BOSS) && !boss_unjam(BOSS, 9) && trait_names(BOSS, 0).is_empty());
        assert!(!boss_demanding(BOSS) && repair_top(BOSS, 9) == 100);
        start_levels_set(&[]);
        merc_perks_set(was);
    }
}

#[cfg(test)]
mod smoke_tests {
    use super::*;

    /// Insert #15515 part 5: Smart Charges. Smoke (NEWPROF level 1) at Rank I: a fail roll that misses the chance by
    /// less than 15 cancels, 15+ sets it off; Rank II (level 2) and III: every fail cancels. Salvage 50 / 100 / 100.
    /// Another merc or the mod off: no cancel, no salvage (1.13b).
    #[test]
    fn smoke_rules() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let was = merc_perks_on();
        let mut edt = vec![0u8; 0x5A * 70];
        edt[SMOKE as usize * 0x5A + 0x44] = 1;
        edt[BOSS as usize * 0x5A + 0x44] = 1;
        start_levels_set(&edt);
        merc_perks_set(true);
        // chance 69 (combat.md: Smoke at level 1): rolls 69..83 cancel, 84..99 set off at Rank I
        assert_eq!((smart_cancel(SMOKE, 1, 69, 69), smart_cancel(SMOKE, 1, 83, 69), smart_cancel(SMOKE, 1, 84, 69)),
                   (true, true, false));
        assert!(smart_cancel(SMOKE, 2, 99, 0) && smart_cancel(SMOKE, 3, 99, -20) && !smart_cancel(BOSS, 1, 69, 69));
        assert_eq!((smart_salvage(SMOKE, 1), smart_salvage(SMOKE, 2), smart_salvage(SMOKE, 3), smart_salvage(BOSS, 3)),
                   (Some(50), Some(100), Some(100), None));
        assert_eq!(trait_names(SMOKE, 0), vec!["Smart Charges"]);
        assert_eq!(trait_kind("Smart Charges", 1), Some(TraitKind::Mixed));
        let (c1, c2) = (trait_card_rank("Smart Charges", 1), trait_card_rank("Smart Charges", 2));
        assert!(c1.contains("Most failed") && c1.contains("50%") && c2.contains("never") && c2.contains("100%"), "{c1} / {c2}");
        assert_eq!(rank_label("Smart Charges", 3), "Smart Charges III");
        assert!(never_dud(SMOKE) && !never_dud(BOSS) && c1.contains("No duds"));
        assert_eq!((smart_ring(SMOKE, 1), smart_ring(SMOKE, 2), smart_ring(SMOKE, 3), smart_ring(BOSS, 9)), (0, 0, 1, 0));
        assert!(!c2.contains("Bigger blasts") && trait_card_rank("Smart Charges", 3).contains("Bigger blasts"));
        // Probation: Smoke's blast hurts a teammate: his salary once per explosion; not himself, not an enemy slot, not
        // another blaster, not with salary 0; a new explosion fines again.
        probation_take();
        probation_reset();
        assert_eq!((probation_fine(SMOKE, 0, 0, 560), probation_fine(SMOKE, 0, 8, 560), probation_fine(BOSS, 0, 1, 560)),
                   (None, None, None));
        assert_eq!((probation_fine(SMOKE, 8, 1, 560), probation_fine(SMOKE, 0, 1, 0)), (None, None));
        assert_eq!((probation_fine(SMOKE, 0, 1, 560), probation_fine(SMOKE, 0, 2, 560)), (Some(560), None));
        probation_reset();
        assert_eq!(probation_fine(SMOKE, 3, 7, 600), Some(600));
        assert_eq!(probation_take(), vec![(SMOKE, 560), (SMOKE, 600)]);
        assert!(probation_take().is_empty() && c1.contains("Fined if he hurts a mate"));
        merc_perks_set(false);
        probation_reset();
        assert!(!smart_cancel(SMOKE, 3, 70, 69) && smart_salvage(SMOKE, 3).is_none() && trait_names(SMOKE, 0).is_empty());
        assert!(!never_dud(SMOKE) && smart_ring(SMOKE, 9) == 0 && probation_fine(SMOKE, 0, 1, 560).is_none());
        start_levels_set(&[]);
        merc_perks_set(was);
    }
}

#[cfg(test)]
mod prank_tests {
    use super::*;

    /// Insert #15515 part 6: In and Out. Jimmy's lock skill = mech x dex / 100 + level x 5 at a door from Rank I, at
    /// the safe from Rank II; other mercs and the mod off: None; his kit never wears; the card names the rules by rank.
    #[test]
    fn in_out_rules() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut edt = vec![0u8; 64 * 0x5A];
        edt[JIMMY as usize * 0x5A + 0x44] = 2;
        start_levels_set(&edt);
        merc_perks_set(true);
        assert_eq!(in_out_skill(JIMMY, 2, 92, 73, false), Some(77));
        assert_eq!(in_out_skill(JIMMY, 2, 92, 73, true), None, "Rank I: no safe rule");
        assert_eq!(in_out_skill(JIMMY, 3, 92, 73, true), Some(82));
        assert_eq!(in_out_skill(SMOKE, 3, 92, 73, false), None);
        assert!(in_out_no_wear(JIMMY) && !in_out_no_wear(SMOKE));
        assert_eq!(trait_names(JIMMY, 0), vec!["In and Out"]);
        assert_eq!(trait_kind("In and Out", 1), Some(TraitKind::Mixed));
        assert_eq!(rank_label("In and Out", 2), "In and Out II");
        let (c1, c2, c3) = (trait_card_rank("In and Out", 1), trait_card_rank("In and Out", 2), trait_card_rank("In and Out", 3));
        assert!(c1.starts_with("Picks locks well.") && c2.starts_with("Picks locks and safes well."), "{c1}");
        assert!(c1.contains("AP back and more AP for 2 turns.") && c2.contains("more AP and +10 to hit for 2 turns."), "{c2}");
        assert!(c3.contains("+10 to hit for 3 turns.") && c3.contains("Fast pick-up."), "{c3}");
        assert!(c1.contains("Fast pick-up.") && c1.ends_with("May run off with cash.") && c3.ends_with("May run with cash."));
        assert_eq!([2u8, 3, 4, 9].map(|l| in_out_pickup_ap(JIMMY, l)), [3, 2, 1, 1]);
        assert_eq!(in_out_pickup_ap(SMOKE, 4), 4);
        assert_eq!((honest_greed(JIMMY, 3), honest_greed(JIMMY, 1), honest_greed(SMOKE, 3)), (2, 1, 3));
        assert_eq!([2u8, 3, 4].map(|l| in_out_crate(JIMMY, l, 66)), [49, 44, 33]);
        assert_eq!((in_out_crate(JIMMY, 4, 0), in_out_crate(JIMMY, 4, 1), in_out_crate(SMOKE, 4, 66)), (0, 1, 66));
        merc_perks_set(false);
        assert_eq!(in_out_skill(JIMMY, 3, 92, 73, false), None);
        start_levels_set(&[]);
    }

    /// Insert #15515 part 7: Triage. Doc (start level 2) bandages with either kit in animations 14..16 only; the
    /// patient gets -20 unless his own animation term applied; Rank III -10 more for both; Rank II first aid start 2
    /// AP and the bleeding stop; marksmanship gains x 2 at every rank; another merc and the mod off: 1.13b.
    #[test]
    fn triage_rules() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut edt = vec![0u8; 64 * 0x5A];
        edt[DOC as usize * 0x5A + 0x44] = 2;
        start_levels_set(&edt);
        merc_perks_set(true);
        assert!(triage_bandages(DOC, 5, 0x49, 0xE) && triage_bandages(DOC, 6, 0x4A, 0xF) && triage_bandages(DOC, 5, 0x4A, 16));
        assert!(!triage_bandages(DOC, 4, 0x49, 0xF) && !triage_bandages(DOC, 5, 0x48, 0xF));
        assert!(!triage_bandages(DOC, 5, 0x49, 13) && !triage_bandages(DOC, 5, 0x49, 17) && !triage_bandages(JIMMY, 5, 0x49, 0xF));
        // (level, patient, own animation term) -> term
        assert_eq!([(2u8, true, false), (2, true, true), (2, false, true), (3, true, false), (3, false, true)]
                       .map(|(l, p, a)| triage_hit(l, p, a)), [-20, 0, 0, -20, 0]);
        assert_eq!([(4u8, true, false), (4, true, true), (4, false, true), (9, true, false)].map(|(l, p, a)| triage_hit(l, p, a)),
                   [-30, -10, -10, -30]);
        assert_eq!([2u8, 3, 4].map(|l| triage_start_ap(DOC, l)), [5, 2, 2]);
        assert_eq!([2u8, 3, 4].map(|l| triage_stops_bleed(DOC, l)), [false, true, true]);
        assert_eq!((triage_start_ap(JIMMY, 4), triage_stops_bleed(JIMMY, 4)), (5, false));
        assert_eq!((improving_shot(DOC, 3), improving_shot(DOC, 0), improving_shot(DOC, -2), improving_shot(JIMMY, 3)),
                   (6, 0, -2, 3));
        assert_eq!(trait_names(DOC, 0), vec!["Triage"]);
        assert_eq!(trait_kind("Triage", 1), Some(TraitKind::Mixed));
        let (c1, c2, c3) = (trait_card_rank("Triage", 1), trait_card_rank("Triage", 2), trait_card_rank("Triage", 3));
        assert!(c1.contains("-20") && c1.contains("x2") && !c1.contains("2 AP") && !c1.contains("-10"), "{c1}");
        assert!(c2.contains("2 AP") && c2.contains("bleeding") && !c2.contains("-10"), "{c2}");
        assert!(c3.contains("He and his patient get -30") && c3.contains("2 AP"), "{c3}");
        assert!([&c1, &c2, &c3].iter().all(|c| c.contains("Won't leave the hurt")));
        merc_perks_set(false);
        start_levels_set(&[]);
    }

    /// Insert #15515 part 9: Brown Noser. Bud (start level 2): Loyal Pay x1.25 at every rank, Teacher's Pets for other
    /// Informers from Rank II, Gary keeps x1.75; Inside Track +3 / +5 per Informer, capped; Not With My Hands.
    #[test]
    fn brown_noser_rules() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut edt = vec![0u8; 64 * 0x5A];
        edt[BUD as usize * 0x5A + 0x44] = 2;
        start_levels_set(&edt);
        merc_perks_set(true);
        assert_eq!(level_rise(BUD, INFORMER, None), LOYAL_RISE);
        assert_eq!(level_rise(BETH, INFORMER, Some(2)), 1.5, "Rank I: no Teacher's Pets");
        assert_eq!(level_rise(BETH, INFORMER, Some(3)), LOYAL_RISE, "Rank II: Teacher's Pets");
        assert_eq!(level_rise(DOC, 0, Some(4)), 1.5, "not an Informer");
        assert_eq!(level_rise(GARY, INFORMER, Some(4)), ROACH_SALARY, "Gary keeps Roachburn Blood");
        assert_eq!([0, 1, 3, 4, 5].map(|n| inside_track(BUD, 2, n)), [0, 3, 9, 12, 12]);
        assert_eq!([1, 4, 5].map(|n| inside_track(BUD, 4, n)), [5, 20, 20]);
        assert_eq!((inside_track(BUD, 3, 2), inside_track(BETH, 4, 3)), (6, 0));
        assert!(no_hands(BUD) && !no_hands(BETH));
        assert_eq!(trait_names(BUD, 0), vec!["Brown Noser"]);
        assert_eq!(trait_kind("Brown Noser", 1), Some(TraitKind::Mixed));
        let (c1, c2, c3) = (trait_card_rank("Brown Noser", 1), trait_card_rank("Brown Noser", 2),
                            trait_card_rank("Brown Noser", 3));
        assert!(c1.contains("pay rises slowly") && !c1.contains("Informers' pay") && c1.contains("+3 to hit") && c1.contains("+12"));
        assert!(c2.contains("Informers' pay") && c3.contains("+5 to hit") && c3.contains("+20"), "{c3}");
        assert!([&c1, &c2, &c3].iter().all(|c| c.contains("No doctor or repair duty")));
        assert_eq!(rank_label("Brown Noser", 3), "Brown Noser III");
        merc_perks_set(false);
        assert_eq!((level_rise(BUD, INFORMER, Some(4)), level_rise(BETH, INFORMER, Some(4))), (1.5, 1.5));
        assert_eq!((inside_track(BUD, 4, 3), no_hands(BUD)), (0, false));
        assert_eq!(trait_names(BUD, 0), Vec::<&str>::new());
        start_levels_set(&[]);
    }

    /// Insert #15515 part 11: Big Ears. Ears (start level 1): hearing +3 / +5 / +7 by rank; Master of None: top 75,
    /// a stat above 75 keeps its value; others and the mod off: nothing.
    #[test]
    fn big_ears_rules() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut edt = vec![0u8; 64 * 0x5A];
        edt[EARS as usize * 0x5A + 0x44] = 1;
        edt[VICKI as usize * 0x5A + 0x44] = 3;
        start_levels_set(&edt);
        merc_perks_set(true);
        assert_eq!([1u8, 2, 3, 9].map(|lv| big_ears(EARS, lv)), [3, 5, 7, 7]);
        assert_eq!((big_ears(VICKI, 5), big_ears(BUD, 1)), (0, 0));
        assert_eq!((none_top(EARS, 40), none_top(EARS, 74), none_top(EARS, 75), none_top(EARS, 79)),
                   (Some(75), Some(75), Some(75), Some(79)));
        assert_eq!(none_top(VICKI, 40), None);
        assert_eq!(trait_names(EARS, 1), vec!["Big Ears", "Informer"]);
        assert_eq!(trait_kind("Big Ears", 1), Some(TraitKind::Mixed));
        let (c1, c3) = (trait_card_rank("Big Ears", 1), trait_card_rank("Big Ears", 3));
        assert!(c1.contains("hearing +3") && c3.contains("hearing +7") && c1.contains("75"), "{c1}");
        assert_eq!(rank_label("Big Ears", 3), "Big Ears III");
        merc_perks_set(false);
        assert_eq!((big_ears(EARS, 3), none_top(EARS, 40)), (0, None));
        assert_eq!(trait_names(EARS, 1), vec!["Snitch"]);
        start_levels_set(&[]);
    }

    /// Insert #15515 part 10: Competent. Vicki (start level 3): floor((rank + 1) x average level - level-1 mercs), max
    /// +20, a malus below 0; the design's tables and examples (#109 c15412).
    #[test]
    fn competent_rules() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut edt = vec![0u8; 64 * 0x5A];
        edt[VICKI as usize * 0x5A + 0x44] = 3;
        start_levels_set(&edt);
        merc_perks_set(true);
        // the table: average level 2..6 at Rank I / II / III (levels 3 / 4 / 5)
        for (avg, want) in [(2u8, [4, 6, 8]), (3, [6, 9, 12]), (4, [8, 12, 16]), (5, [10, 15, 20]), (6, [12, 18, 20])] {
            assert_eq!([3u8, 4, 5].map(|lv| competent(VICKI, lv, &[avg, avg])), want, "average {avg}");
        }
        // the examples
        assert_eq!(competent(VICKI, 3, &[3, 1, 1, 1, 2, 2]), 0);
        assert_eq!(competent(VICKI, 3, &[3, 3, 3, 3, 3]), 6);
        assert_eq!(competent(VICKI, 5, &[5, 4, 4, 5, 3, 3]), 16);
        assert_eq!(competent(VICKI, 8, &[8; 6]), COMPETENT_CAP);
        // malus, round down below 0: Vicki 3 with four level 1 mates: 2 x 7/5 - 4 = -1.2 -> -2
        assert_eq!(competent(VICKI, 3, &[3, 1, 1, 1, 1]), -2);
        assert_eq!((competent(VICKI, 3, &[]), competent(BUD, 5, &[5, 5])), (0, 0));
        assert_eq!(trait_names(VICKI, 0), vec!["Competent"]);
        assert_eq!(trait_kind("Competent", 1), Some(TraitKind::Mixed));
        let (c1, c3) = (trait_card_rank("Competent", 1), trait_card_rank("Competent", 3));
        assert!(c1.contains("+2 to hit") && c3.contains("+4 to hit") && c1.contains("at most +20") && c1.contains("-1"), "{c1}");
        assert_eq!(rank_label("Competent", 2), "Competent II");
        merc_perks_set(false);
        assert_eq!(competent(VICKI, 5, &[5, 5]), 0);
        assert_eq!(trait_names(VICKI, 0), Vec::<&str>::new());
        start_levels_set(&[]);
    }

    /// Insert #15515 part 8: Eager Student, Watch and Learn. Beth (start level 1) with a teacher 20+ better: half the
    /// TRAIN rolls at Rank I, full from Rank II; no teacher, a teacher 19 better, another merc, the mod off: 0.
    #[test]
    fn eager_student_rules() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut edt = vec![0u8; 64 * 0x5A];
        edt[BETH as usize * 0x5A + 0x44] = 1;
        start_levels_set(&edt);
        merc_perks_set(true);
        assert_eq!([1u8, 2, 3].map(|l| watch_learn(BETH, l, 44, Some(64), 12)), [336, 672, 672]);
        assert_eq!(watch_learn(BETH, 1, 36, Some(56), 4), 128);
        assert_eq!((watch_learn(BETH, 2, 44, Some(63), 12), watch_learn(BETH, 2, 44, None, 12)), (0, 0));
        assert_eq!(watch_learn(DOC, 2, 44, Some(90), 12), 0);
        assert_eq!(trait_names(BETH, 0), vec!["Eager Student"]);
        assert_eq!(trait_kind("Eager Student", 1), Some(TraitKind::Mixed));
        let (c1, c2) = (trait_card_rank("Eager Student", 1), trait_card_rank("Eager Student", 2));
        assert!(c1.contains("better mate on duty") && c1.contains("half a day of training"), "{c1}");
        assert!(c2.contains("a day of training") && !c2.contains("half"), "{c2}");
        assert_eq!(rank_label("Eager Student", 2), "Eager Student II");
        let c3 = trait_card_rank("Eager Student", 3);
        assert!(c1.contains("+10 to hit") && c2.contains("+10 to hit") && c3.contains("+20 to hit"), "{c3}");
        assert!([&c1, &c2, &c3].iter().all(|c| c.contains("Rest days undo her progress")));
        // Benched: REST (duty 1) zeroes AGI..MRK gains; losses, health and level stay; another duty or merc: no change.
        let row0: [i16; 9] = [90, 90, 0, -40, 55, 99, 1, 12, 300];
        let mut r = row0;
        assert!(benched(BETH, BENCH_DUTY, &mut r));
        assert_eq!(r, [90, 0, 0, -40, 0, 0, 0, 0, 300]);
        for (p, duty) in [(BETH, 0u8), (BETH, 2), (DOC, BENCH_DUTY)] {
            let mut r = row0;
            assert!(!benched(p, duty, &mut r) && r == row0, "{p} {duty}");
        }
        // Follow My Lead: a teammate's shot marks the target; Beth's own shot and a shot at a merc do not.
        follow_clear();
        follow_mark(0, BETH, 0x28);
        follow_mark(1, JIMMY, 3);
        assert_eq!((follow_hit(BETH, 1, 0x28), follow_hit(BETH, 1, 3)), (0, 0), "own shot / merc target");
        follow_mark(1, JIMMY, 0x28);
        follow_mark(9, JIMMY, 0x29);
        assert_eq!([1u8, 2, 3].map(|l| follow_hit(BETH, l, 0x28)), [10, 10, 20]);
        assert_eq!((follow_hit(BETH, 3, 0x29), follow_hit(DOC, 3, 0x28)), (0, 0), "no merc shooter / not Beth");
        let saved = follow_bytes();
        follow_turn_end();
        assert_eq!(follow_hit(BETH, 1, 0x28), 10, "the next turn keeps the mark");
        follow_turn_end();
        assert_eq!(follow_hit(BETH, 1, 0x28), 0, "two refills later: gone");
        follow_set(&saved);
        assert_eq!(follow_hit(BETH, 1, 0x28), 10, "side file bytes bring it back");
        follow_set(&[]);
        assert_eq!(follow_hit(BETH, 1, 0x28), 0, "old side file: no marks");
        follow_mark(1, JIMMY, 0x28);
        merc_perks_set(false);
        assert_eq!(follow_hit(BETH, 3, 0x28), 0, "mod off");
        merc_perks_set(true);
        follow_clear();
        assert_eq!(rank_label("Triage", 3), "Triage III");
        // No One Left Behind: (profile, hp, bleeding, kit)
        let m = |profile, hp, bleeding, kit| SectorMerc { profile, hp, bleeding, kit };
        assert_eq!(left_behind(&[m(JIMMY, 40, false, false), m(DOC, 50, false, true), m(SAM, 30, true, false)]), Some(1));
        assert_eq!(left_behind(&[m(DOC, 50, false, false), m(SAM, 14, false, true)]), Some(0));
        assert_eq!(left_behind(&[m(DOC, 50, false, false), m(SAM, 15, false, true)]), None);
        assert_eq!(left_behind(&[m(DOC, 50, false, false), m(SAM, 30, true, false)]), None, "no kit");
        assert_eq!(left_behind(&[m(DOC, 10, true, true), m(SAM, 30, false, false)]), None, "Doc himself hurt");
        assert_eq!(left_behind(&[m(JIMMY, 50, false, true), m(SAM, 30, true, false)]), None, "no Doc");
        assert_eq!(left_behind(&[m(DOC, 0, false, true), m(SAM, 30, true, false)]), None, "Doc dead");
        merc_perks_set(false);
        assert_eq!(left_behind(&[m(DOC, 50, false, true), m(SAM, 30, true, false)]), None, "mod off");
        assert_eq!(trait_names(DOC, 0), Vec::<&str>::new());
        start_levels_set(&[]);
    }

    /// Insert #15515 part 6: In and Out AP back + buff. A picked lock gives max / 2 back (never above max), once per
    /// door tile a day (sector + tile); a new door restarts the buff (no stacking); the buff gives + AP and + hit by
    /// rank for 2 / 2 / 3 refills; the morning ends it and frees the doors; other mercs and the mod off: nothing.
    #[test]
    fn in_out_buff() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut edt = vec![0u8; 64 * 0x5A];
        edt[JIMMY as usize * 0x5A + 0x44] = 2;
        start_levels_set(&edt);
        merc_perks_set(true);
        in_out_morning();
        assert_eq!((in_out_buff_ap(JIMMY, 2), in_out_buff_hit(JIMMY, 3)), (0, 0), "no pick: no buff");
        assert_eq!(in_out_picked(JIMMY, 2, 11, 797, 7, 17), Some(15), "7 + 17 / 2");
        assert_eq!((in_out_turns(), in_out_buff_ap(JIMMY, 2), in_out_buff_hit(JIMMY, 2)), (2, 3, 0), "Rank I");
        assert_eq!(in_out_picked(JIMMY, 2, 11, 797, 0, 17), None, "same door, same day");
        assert_eq!(in_out_picked(JIMMY, 2, 12, 797, 12, 17), Some(17), "other sector, same tile: capped at max");
        assert_eq!(in_out_picked(JIMMY, 2, 11, 798, 19, 17), Some(19), "AP left above max stays");
        assert_eq!(in_out_picked(SMOKE, 2, 11, 900, 0, 17), None, "other merc");
        assert_eq!((in_out_buff_ap(SMOKE, 4), in_out_buff_hit(SMOKE, 4)), (0, 0));
        assert_eq!((in_out_buff_ap(JIMMY, 3), in_out_buff_hit(JIMMY, 3)), (3, 10), "Rank II");
        assert_eq!((in_out_buff_ap(JIMMY, 4), in_out_buff_hit(JIMMY, 4)), (5, 10), "Rank III");
        in_out_turn_end();
        assert_eq!(in_out_buff_ap(JIMMY, 2), 3, "one refill given, one left");
        assert_eq!(in_out_picked(JIMMY, 2, 11, 799, 0, 17), Some(8), "new door: restart, no stacking");
        assert_eq!((in_out_turns(), in_out_buff_ap(JIMMY, 2)), (2, 3));
        in_out_turn_end();
        in_out_turn_end();
        assert_eq!((in_out_turns(), in_out_buff_ap(JIMMY, 2)), (0, 0), "2 refills at Rank I");
        in_out_turn_end();
        assert_eq!(in_out_turns(), 0);
        assert!(in_out_picked(JIMMY, 4, 11, 800, 0, 20).is_some());
        assert_eq!(in_out_turns(), 3, "3 refills at Rank III");
        // the side file bytes round-trip; short bytes = no buff, no door
        let b = in_out_bytes();
        assert_eq!((b.len(), b[0], b[1]), (IN_OUT_BYTES, 3, 5));
        in_out_morning();
        assert_eq!((in_out_turns(), in_out_picked(JIMMY, 2, 11, 797, 0, 17)), (0, Some(8)), "morning frees the doors");
        in_out_set(&b);
        assert_eq!((in_out_turns(), in_out_picked(JIMMY, 2, 11, 797, 0, 17)), (3, None), "loaded list");
        in_out_set(&[]);
        assert_eq!((in_out_turns(), in_out_bytes()[1]), (0, 0));
        // the day's door list is full: no more AP back today
        for t in 0..IN_OUT_TILE_MAX as i32 {
            assert!(in_out_picked(JIMMY, 2, 1, t, 0, 17).is_some());
        }
        assert_eq!(in_out_picked(JIMMY, 2, 1, 999, 0, 17), None, "list full");
        in_out_morning();
        merc_perks_set(false);
        assert_eq!(in_out_picked(JIMMY, 2, 11, 797, 0, 17), None, "mod off");
        assert_eq!(in_out_turns(), 0);
        start_levels_set(&[]);
    }

    /// Insert #15515 part 5: Prankster. 1 morning in 5 (own seed, not Lab Rat's days); the mark goes to a live
    /// teammate who is not Smoke, only with Smoke alive on the team and joke_traits on; the next morning ends it; his
    /// first thrown explosive lands 2 squares short (toward him, never past him), then the mark is used up.
    #[test]
    fn prank_rules() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (was, joke) = (merc_perks_on(), joke_traits_on());
        let days: Vec<i32> = (1..=400).filter(|&d| prank_roll(d, 3).is_some()).collect();
        assert!((60..=100).contains(&days.len()), "about 1 in 5: {}", days.len());
        let lab: Vec<i32> = (1..=400).filter(|&d| lab_roll(d).is_some()).collect();
        assert_ne!(days.iter().take(10).collect::<Vec<_>>(), lab.iter().take(10).collect::<Vec<_>>());
        assert!((1..=400).all(|d| prank_roll(d, 3).map_or(true, |i| i < 3)) && prank_roll(days[0], 0).is_none());
        let d = days[0];
        let team = [(SMOKE, true), (BOSS, true), (SAM, false), (GARY, true)];
        merc_perks_set(true);
        joke_traits_set(true);
        prank_set(&[]);
        let m = prank_morning(d, &team);
        assert!(m == Some(BOSS) || m == Some(GARY), "{m:?}");
        assert_eq!((prank_mark(), prank_take_new(), prank_take_new()), (m, m, None));
        assert_eq!(prank_bytes(), [m.unwrap()]);
        // no roll on a quiet day: yesterday's mark ends
        let quiet = (d + 1..d + 50).find(|&q| prank_roll(q, 2).is_none()).unwrap();
        assert_eq!((prank_morning(quiet, &team), prank_mark()), (None, None));
        // no Smoke, a dead Smoke, a team of Smoke alone: no mark
        assert_eq!(prank_morning(d, &[(BOSS, true), (GARY, true)]), None);
        assert_eq!(prank_morning(d, &[(SMOKE, false), (BOSS, true), (GARY, true)]), None);
        assert_eq!(prank_morning(d, &[(SMOKE, true), (SAM, false)]), None);
        // the short throw: 2 squares toward the thrower on each axis, never past him; once
        prank_set(&[BOSS]);
        assert_eq!(prank_throw(GARY, 10 * 56 + 10, 10 * 56 + 20), 10 * 56 + 20, "not the marked merc");
        assert_eq!(prank_throw(BOSS, 10 * 56 + 10, 15 * 56 + 20), 13 * 56 + 18);
        assert_eq!((prank_mark(), prank_throw(BOSS, 10 * 56 + 10, 15 * 56 + 20)), (None, 15 * 56 + 20), "used up");
        prank_set(&[BOSS]);
        assert_eq!(prank_throw(BOSS, 10 * 56 + 10, 11 * 56 + 10), 10 * 56 + 10, "never past him");
        prank_set(&[BOSS]);
        assert_eq!(prank_throw(BOSS, 20 * 56 + 30, 20 * 56 + 25), 20 * 56 + 27);
        assert_eq!(joke_trait(SMOKE), Some("Prankster"));
        assert_eq!(trait_kind("Prankster", 1), Some(TraitKind::Joke));
        assert!(trait_card("Prankster").contains("1 morning in 5") && trait_card("Prankster").contains("2 squares short"));
        // joke_traits off (merc_perks on): no mark, no short throw
        joke_traits_set(false);
        prank_set(&[BOSS]);
        assert_eq!((prank_morning(d, &team), prank_mark()), (None, None));
        prank_set(&[BOSS]);
        assert_eq!(prank_throw(BOSS, 10 * 56 + 10, 15 * 56 + 20), 15 * 56 + 20);
        assert_eq!(joke_trait(SMOKE), None);
        // merc_perks off: none either
        joke_traits_set(true);
        merc_perks_set(false);
        assert_eq!((prank_morning(d, &team), prank_throw(BOSS, 10 * 56 + 10, 15 * 56 + 20)), (None, 15 * 56 + 20));
        prank_set(&[]);
        merc_perks_set(was);
        joke_traits_set(joke);
    }
}

#[cfg(test)]
mod needle_tests {
    use super::*;

    /// Insert #17212: a safe sector is owned with no living enemy, by the row of the asked sector (9 bytes each).
    #[test]
    fn a_safe_sector_by_its_own_row() {
        let mut st = vec![0u8; 60 * 9];
        for (cur, own, foes, want) in [(0, 1, 0, true), (5, 3, 0, true), (59, 1, 0, true), (5, 1, 1, false), (5, 2, 0, false)] {
            st.fill(0);
            (st[9 * cur], st[9 * cur + 1]) = (own, foes);
            let got: Vec<usize> = (0..61).filter(|&c| alone_safe(&st, c)).collect();
            assert_eq!(got, if want { vec![cur] } else { vec![] }, "sector {cur}, bytes {own} {foes}");
        }
    }

    /// Insert #17212: the rank comes from the record of the asked slot: Speck in slot 2 at Rank II needs 1 turn end alone, at
    /// Rank I 2, whatever slot 0 holds.
    #[test]
    fn alone_rank_of_his_own_record() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut edt = vec![0u8; 0x5A * 70];
        edt[35 * 0x5A + 0x44] = 2;
        start_levels_set(&edt);
        merc_perks_set(true);
        let mut got = vec![];
        for (first, his) in [(0, 3), (3, 2)] {
            let mut so = vec![0u8; 48 * 0x200];
            for (k, level) in [(0, first), (2, his)] {
                (so[k * 0x200 + 0x179], so[k * 0x200 + 0x19C], so[k * 0x200 + 0x192]) = (35, 4, level);
            }
            so[2 * 0x200 + 0x17A] = 2;
            (so[2 * 0x200 + 0x182], so[2 * 0x200 + 0x183], so[2 * 0x200 + 0x138]) = (1, 50, 1);
            for turns in 0..3 {
                alone_set(&[0, 0, turns]);
                got.push(alone_active(&so, 2, false));
            }
        }
        alone_set(&[]);
        merc_perks_set(false);
        start_levels_set(&[]);
        assert_eq!(got, [false, true, true, false, false, true]);
    }

    /// Insert #15515 part 1: Lazarus + 15 only at Rank III and only for Needle on the team; Evil Eye - 15 only for an
    /// enemy shooter at Needle and only with joke_traits; mod off = 0.
    #[test]
    fn needle_hit_rules() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut edt = vec![0u8; 0x5A * 70];
        edt[NEEDLE as usize * 0x5A + 0x44] = 2;
        edt[1 * 0x5A + 0x44] = 2;
        start_levels_set(&edt);
        merc_perks_set(false);
        joke_traits_set(true);
        assert_eq!(needle_hit(0, NEEDLE, 4, None), 0, "mod off: no Lazarus");
        assert_eq!(needle_hit(0x28, 3, 1, Some((0, NEEDLE))), 0, "mod off: no Evil Eye");
        merc_perks_set(true);
        joke_traits_set(false);
        assert_eq!([needle_hit(0, NEEDLE, 2, None), needle_hit(0, NEEDLE, 3, None), needle_hit(0, NEEDLE, 4, None)],
                   [0, 0, 15], "Rank I / II / III");
        assert_eq!(needle_hit(0, 1, 4, None), 0, "another merc at his Rank III");
        assert_eq!(needle_hit(0x28, NEEDLE, 9, None), 0, "an enemy record with profile 0");
        assert_eq!(needle_hit(0x28, 3, 1, Some((0, NEEDLE))), 0, "joke off: no Evil Eye");
        assert_eq!(joke_trait(NEEDLE), None);
        joke_traits_set(true);
        assert_eq!(joke_trait(NEEDLE), Some("Evil Eye"));
        assert_eq!(joke_trait(1), None);
        assert_eq!(needle_hit(0x28, 3, 1, Some((0, NEEDLE))), -15, "enemy at Needle");
        assert_eq!(needle_hit(0x30, 3, 1, Some((5, NEEDLE))), -15, "enemy at Needle in slot 5");
        assert_eq!(needle_hit(0x28, 3, 1, Some((0, 1))), 0, "enemy at another merc");
        assert_eq!(needle_hit(2, 1, 1, Some((0, NEEDLE))), 0, "a merc at Needle");
        assert_eq!(needle_hit(0x28, 3, 1, Some((0x29, NEEDLE))), 0, "enemy at an enemy record with profile 0");
        assert_eq!(needle_hit(0x28, 3, 1, None), 0, "no target soldier");
        assert_eq!(needle_hit(0x27, 3, 1, Some((0, NEEDLE))), 0, "a slot below 0x28 (no enemy) at Needle");
        assert_eq!(needle_hit(0, NEEDLE, 4, Some((0x28, 3))), 15, "Needle Rank III at an enemy");
        joke_traits_set(false);
        merc_perks_set(false);
        start_levels_set(&[]);
    }
}

#[cfg(test)]
mod lazarus_tests {
    use super::*;

    /// Insert #15515 part 1: who can be saved, saves per day by rank, the timer, the end, the point scale, the side
    /// file bytes (round trip; old file = nothing).
    #[test]
    fn lazarus_rules() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut edt = vec![0u8; 0x5A * 70];
        edt[NEEDLE as usize * 0x5A + 0x44] = 2;
        start_levels_set(&edt);
        lazarus_set(&[]);
        merc_perks_set(true);
        // who
        assert!(!lazarus_save(1, 5, None, 3), "Needle away / down: no save");
        assert!(!lazarus_save(0x28, 5, Some(2), 3), "an enemy");
        assert!(!lazarus_save(0, NEEDLE, Some(2), 3), "Needle cannot save himself");
        assert!(lazarus_save(1, 5, Some(2), 3), "Rank I: 1 save");
        assert_eq!(lazarus_dying(5), LAZARUS_TURNS);
        assert!(!lazarus_save(1, 5, Some(2), 3), "Rank I: no second save");
        assert!(!lazarus_save(1, 5, Some(4), 3), "a dying merc hit again dies (Rank III has a save left)");
        assert!(!lazarus_save(2, 6, Some(3), 3), "Rank II: still 1 save a day, used");
        assert!(lazarus_save(2, 6, Some(3), 4), "a new day: a new save");
        assert!(lazarus_save(3, 7, Some(4), 4), "Rank III: 2 saves a day");
        assert!(!lazarus_save(4, 8, Some(4), 4), "Rank III: no third save");
        assert_eq!(lazarus_saves_left(4, 4), 0);
        assert_eq!(lazarus_saves_left(4, 5), 2);
        // timer: 3 ticks, the third kills
        assert_eq!((lazarus_bleed(5), lazarus_bleed(5), lazarus_bleed(5), lazarus_bleed(5)),
                   (Some(false), Some(false), Some(true), None));
        assert_eq!(lazarus_dying(5), 0);
        // first aid ends the dying
        assert_eq!(lazarus_bleed(6), Some(false));
        lazarus_end(6);
        assert_eq!((lazarus_dying(6), lazarus_bleed(6)), (0, None));
        assert_eq!(lazarus_bleed(1), None, "a merc who never fell");
        // side file
        let b = lazarus_bytes();
        assert_eq!(b.len(), LAZARUS_BYTES);
        lazarus_set(&[]);
        assert_eq!((lazarus_dying(7), lazarus_saves_left(4, 4)), (0, 2), "old side file: nothing");
        lazarus_set(&b);
        assert_eq!((lazarus_dying(7), lazarus_saves_left(4, 4)), (LAZARUS_TURNS, 0), "round trip");
        // point scale: Needle from Rank II
        assert_eq!([lazarus_aid_scale(0, NEEDLE, 2), lazarus_aid_scale(0, NEEDLE, 3), lazarus_aid_scale(0, 5, 9),
                    lazarus_aid_scale(0x28, NEEDLE, 9)], [(1, 1), (3, 2), (1, 1), (1, 1)]);
        // card numbers
        assert!(trait_card_rank("Lazarus", 1).contains(&format!("dying {LAZARUS_TURNS} turns")));
        assert!(trait_card_rank("Lazarus", 1).contains("1 save a day.") && !trait_card_rank("Lazarus", 1).contains("heals more"));
        assert!(trait_card_rank("Lazarus", 2).contains("His aid heals more.") && !trait_card_rank("Lazarus", 2).contains("to hit"));
        assert!(trait_card_rank("Lazarus", 3).contains("2 saves a day") && trait_card_rank("Lazarus", 3).ends_with("+15 to hit."));
        lazarus_set(&[]);
        merc_perks_set(false);
        assert!(!lazarus_save(1, 5, Some(4), 9), "mod off");
        start_levels_set(&[]);
    }
}

#[cfg(test)]
mod murder_tests {
    use super::*;

    /// Insert #15349 parts 2 + 3: chance by kills (fair top 50, joke top 100), the victim rule, the absorb by rank with
    /// the NEWPROF numbers of Reuban (L1) and Ivan (L2) (#76 c15348: HLT 66 AGI 56 MRK 47 WIS 42 DEX 53), the tops.
    #[test]
    fn murder_rules() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        merc_perks_set(true);
        joke_traits_set(false);
        assert_eq!([0u8, 1, 5, 9, 10, 40].map(murder_chance), [5, 10, 30, 50, 50, 50]);
        assert_eq!(murder_progress(3), 1500);
        assert_eq!(murder_top(), (100, 10));
        // order: health, agility, dexterity, wisdom, medical, explosives, mechanical, marksmanship
        let reuban = [57, 45, 39, 28, 0, 1, 0, 32];
        let ivan = [94, 90, 95, 83, 5, 40, 10, 91];
        assert_eq!(murder_absorb(reuban, ivan, 1), [66, 56, 53, 42, 1, 11, 3, 47], "1/4, half up (mech 2.5 -> 3)");
        assert_eq!(murder_absorb(reuban, ivan, 2), [69, 60, 58, 46, 2, 14, 3, 52], "1/3");
        assert_eq!(murder_absorb(reuban, ivan, 3), [76, 68, 67, 56, 3, 21, 5, 62], "1/2");
        assert_eq!(murder_absorb(ivan, reuban, 3), ivan, "a weaker victim gives nothing");
        assert_eq!(murder_absorb([99; 8], [100; 8], 3), [100; 8], "fair top 100");
        assert!(murder_victim_ok(IVAN, 2, true, 2, 1) && !murder_victim_ok(IVAN, 2, true, 1, 3), "level <= his");
        assert!(!murder_victim_ok(REUBAN, 1, true, 1, 1) && !murder_victim_ok(60, 1, true, 5, 1), "not he, no natives");
        assert!(!murder_victim_ok(IVAN, 1, false, 5, 1), "alive only");
        joke_traits_set(true);
        assert_eq!([0u8, 1, 5, 9].map(murder_chance), [25, 40, 100, 100]);
        assert_eq!((murder_top(), murder_progress(3)), ((127, 20), 3000));
        assert_eq!(murder_absorb(reuban, ivan, 1), [97, 93, 98, 86, 8, 43, 13, 94], "joke: whole gap + 3 to all");
        assert_eq!(murder_absorb([126; 8], [127; 8], 1), [127; 8], "joke top 127");
        assert!(murder_victim_ok(IVAN, 9, true, 1, 3) && !murder_victim_ok(IVAN, 9, true, 1, 2), "joke Rank III: any level");
        merc_perks_set(false);
        assert!(!joke_traits_on(), "joke needs merc_perks");
        assert_eq!((murder_chance(1), murder_top()), (10, (100, 10)));
        joke_traits_set(false);
    }

    /// Insert #15420: every name trait_names can give (profiles 0..76, each personality, merc_perks on and off), its
    /// rank labels and short forms, and Concussed have a kind; the table rows of the Insert; an unknown name has none.
    #[test]
    fn trait_kind_every_name() {
        use TraitKind::*;
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        for on in [true, false] {
            merc_perks_set(on);
            for p in 0..=76u8 {
                for pers in 0..9u8 {
                    for t in trait_names(p, pers) {
                        for rank in 1..=RANK_MAX {
                            assert!(trait_kind(t, rank).is_some(), "{t} has no kind");
                            let l = rank_label(short_name(t), rank);
                            assert!(trait_kind_label(&l.to_uppercase()).is_some(), "label {l} has no kind");
                            assert!(trait_kind_label(&format!("{l}:")).is_some(), "label {l}: has no kind");
                        }
                    }
                }
            }
        }
        merc_perks_set(false);
        assert!(TRAIT_NAMES_ALL.iter().all(|n| trait_kind(n, 1).is_some()));
        assert_eq!(trait_kind("Concussed", 1), Some(Bad));
        assert_eq!(trait_kind("Made Up", 1), None, "a new trait must state its kind");
        assert_eq!(trait_kind_label("MADE UP II:"), None);
        assert_eq!([trait_kind("Body Slam", 1), trait_kind("Lab Rat", 3), trait_kind("Cannot Swim", 1),
                    trait_kind("Murderer", 3)], [Some(Good), Some(Mixed), Some(Bad), Some(Joke)]);
        assert_eq!((trait_kind("Nervous Alone", 1), trait_kind("Nervous Alone", STEADY_RANK)), (Some(Mixed), Some(Good)));
        assert_eq!([trait_kind_label("LAB RAT II:"), trait_kind_label("OVERENTH"), trait_kind_label("WIMPCON"),
                    trait_kind_label("MURDERER III:"), trait_kind_label("STEADY HANDS:")],
                   [Some(Mixed), Some(Mixed), Some(Bad), Some(Joke), Some(Good)]);
        // the joke cycle: a colour per letter, spaces and ':' keep the text colour and do not step
        let mut step = 0;
        let inks: Vec<Option<u8>> = b"AB C:D".iter().map(|&b| { let (c, n) = joke_ink(&JOKE_INK_TAC, b, step); step = n; c }).collect();
        assert_eq!(inks, vec![Some(66), Some(22), None, Some(135), None, Some(160)]);
    }

    /// Insert #15349 part 2: the trait, its rank label and card (kills + chance from the game state), the state bytes.
    #[test]
    fn murder_card_state() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        merc_perks_set(true);
        joke_traits_set(false);
        assert_eq!(mod_trait(REUBAN), Some(("Murderer", false)));
        assert!(trait_names(REUBAN, 0).contains(&"Murderer"));
        assert_eq!(rank_label("Murderer", 3), "Murderer III");
        murder_set(&[]);
        assert_eq!((murder_kills(), murder_pick(), murder_bytes()), (0, None, [0, MURDER_NONE]), "no bytes: none");
        assert_eq!(trait_card_rank("Murderer", 1), "Some nights he kills a merc (his level or lower) and takes 1/4 of \
                                                    each better stat. Kills: 0. Tonight: 5%.");
        murder_kill_count();
        murder_kill_count();
        murder_pick_set(Some(IVAN));
        assert_eq!((murder_bytes(), murder_pick()), ([2, IVAN], Some(IVAN)));
        assert!(trait_card_rank("Murderer", 2).contains("takes 1/3 of") && trait_card_rank("Murderer", 3).contains("1/2"));
        assert!(trait_card_rank("Murderer", 3).ends_with("Kills: 2. Tonight: 15%."));
        joke_traits_set(true);
        assert_eq!(trait_card_rank("Murderer", 3), "Some nights he kills a merc (any level) and takes each better stat, \
                                                    +3 to all. Kills: 2. Tonight: 55%.");
        assert!(trait_card_rank("Murderer", 2).contains("his level or lower"));
        murder_set(&[255, 7]);
        murder_kill_count();
        assert_eq!(murder_bytes(), [255, 7], "kills stop at 255");
        murder_set(&[]);
        joke_traits_set(false);
        merc_perks_set(false);
        assert_eq!(mod_trait(REUBAN).is_some() && trait_names(REUBAN, 0).contains(&"Murderer"), false, "mod off: no trait");
    }
}

#[cfg(test)]
pub static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Is mod `merc_perks` on?
#[inline]
pub fn merc_perks_on() -> bool {
    MERC_PERKS.load(Ordering::Relaxed) != 0
}

pub fn merc_perks_set(on: bool) {
    MERC_PERKS.store(on as u8, Ordering::Relaxed);
}

/// The `perk_display` value (0 show, 1 discover, 2 off).
pub fn perk_display() -> u8 {
    PERK_DISPLAY.load(Ordering::Relaxed)
}

pub fn perk_display_set(v: u8) {
    PERK_DISPLAY.store(v.min(2), Ordering::Relaxed);
}

/// `perk_display` discover (Insert #14316 todo 4): per profile, bit 0 = its mod trait fired once, bit 1 = its retail
/// trait fired once. Player knowledge: a load keeps it, a new game clears it (World::new_game_after); a save writes it
/// into its side file `<save>.FND` and a load ORs that file in (ja1front perksave.rs), so it outlives the program.
static FOUND: [AtomicU8; 128] = [const { AtomicU8::new(0) }; 128];
/// FOUND bit of a mod trait.
pub const FOUND_MOD: u8 = 1;
/// FOUND bit of a retail trait.
pub const FOUND_RETAIL: u8 = 2;

/// The FOUND bits of `profile`.
pub fn found(profile: u8) -> u8 {
    FOUND.get(profile as usize).map_or(0, |f| f.load(Ordering::Relaxed))
}

/// Trait `bit` of `profile` fired (with `merc_perks` on, or with `perk_display` discover: Insert #15947 part 2, so
/// Find shows the 1.13b traits that acted with New traits off too; the bits change only what the trait line shows).
pub fn find(profile: u8, bit: u8) {
    if merc_perks_on() || perk_display() == 1 {
        if let Some(f) = FOUND.get(profile as usize) {
            f.fetch_or(bit, Ordering::Relaxed);
        }
    }
}

/// Every profile's FOUND bits (128 bytes): the side file of a save (ja1front perksave.rs).
pub fn found_bytes() -> Vec<u8> {
    FOUND.iter().map(|f| f.load(Ordering::Relaxed)).collect()
}

/// ORs the FOUND bits `b` (found_bytes of a side file) into the bits of this run: what the player saw stays seen.
pub fn found_merge(b: &[u8]) {
    for (f, &x) in FOUND.iter().zip(b) {
        f.fetch_or(x & (FOUND_MOD | FOUND_RETAIL), Ordering::Relaxed);
    }
}

/// Clears every FOUND bit, the alone counts and the concussions (a new game).
pub fn found_clear() {
    for f in &FOUND {
        f.store(0, Ordering::Relaxed);
    }
    alone_set(&[]);
    concussion_set(&[]);
}

/// A merc of profile `profile` with personality `personality` says merc message `q` (host op 54, the radio test
/// passed): the quote of a trait fires it. Retail (docs/spec/personality.md table): forgetful DAY 13 (stops a walk),
/// relentless DAY 8 (refuses to leave his target), nervous alone DAY 4, cannot swim DAY 10. Mod: Larry's dose lines
/// DAY 29 / 30. Informer, poor shot and quits after a kill have no own quote (todo: their rule sites).
pub fn found_quote(profile: u8, personality: u8, q: i32) {
    if matches!((personality, q), (2, 13) | (3, 8) | (4, 4) | (5, 10)) {
        find(profile, FOUND_RETAIL);
    }
    if profile == LARRY && (q == LAB_LINE_BONUS as i32 || q == LAB_LINE_MALUS as i32) {
        find(profile, FOUND_MOD);
    }
}

/// C interface: set `merc_perks` (tests).
#[no_mangle]
pub extern "C" fn ja1_merc_perks_set(on: i32) {
    merc_perks_set(on != 0);
}

/// The relentless lock rule of extra X10 `fixed_perks` (ai::relentless_lock_mod, perk_target, perk_hands_locked).
/// Insert #14316: with `merc_perks` on, relentless uses the same rule even when `fixed_perks` is off (one lock rule).
#[inline]
pub fn lock_rule_mod() -> bool {
    crate::fanfix::extra_on(10) || merc_perks_on()
}

/// Relentless shot cut (Insert #14316 slice 1): the shot AP `b` (ShotAP, at least 1) of a relentless merc whose
/// lock holds, at the tile `tile` of his locked target. `locked_at` = Some(target tile) while the lock holds.
pub fn relentless_shot_ap(b: i32, attitude: u8, locked_at: Option<i32>, tile: i32) -> i32 {
    if merc_perks_on() && attitude == 3 && locked_at == Some(tile) {
        (b - RELENTLESS_SHOT_CUT).max(1)
    } else {
        b
    }
}

/// Nervous alone (Insert #14316 slice 2): is merc `slot` (0..7) of the 48 records `soldiers` a nervous merc that is
/// alone now? Mod off = never.
pub fn alone_now(soldiers: &[u8], slot: usize) -> bool {
    const REC: usize = 0x200;
    merc_perks_on()
        && slot < 8
        && nervous(soldiers, slot)
        && soldiers.len() >= 8 * REC
        && crate::ai::nearest_merc_mod(soldiers, slot) > ALONE_DIST
}

/// Nervous alone (Insert #17212): is sector `cur` safe? = the row of sector_state (9 bytes per sector) is owned (byte 0
/// bit 0) and has no living enemy (byte 1). The trait is off there.
pub fn alone_safe(sector_state: &[u8], cur: usize) -> bool {
    sector_state.get(cur * 9..cur * 9 + 2).is_some_and(|r| r[0] & 1 != 0 && r[1] == 0)
}

/// Nervous alone (Insert #14657, #17212): the trait is active = the sector is not `safe`, alone now AND enough turn ends
/// alone in a row (ALONE_TURNS, STEADY_TURNS from Rank II). The ONE test for Max AP + ALONE_AP, the tire x ALONE_TIRE,
/// the DAY 4 line and the ALONE mark.
pub fn alone_active(soldiers: &[u8], slot: usize, safe: bool) -> bool {
    if safe || !alone_now(soldiers, slot) {
        return false;
    }
    let b = |o: usize| soldiers[slot * 0x200 + o];
    alone_turns(slot) >= if steady_alone(b(0x179), b(0x19C), b(0x192)) { STEADY_TURNS } else { ALONE_TURNS }
}

/// Nervous alone: the tire amount `t` (scaled, Spend AP step 3) while alone.
pub fn alone_tire(t: i32) -> i32 {
    t * ALONE_TIRE.0 / ALONE_TIRE.1
}

/// Lone Wolf (#76 Insert #14826): Wolf (profile 44) and Lynx (profile 9). Numbers provisional (claude pick).
pub const WOLF: u8 = 44;
pub const LYNX: u8 = 9;
/// Lone Wolf: "alone" = no merc that can act within this many squares (ai::nearest_merc_mod, as Nervous Alone).
pub const LONE_DIST: i32 = 5;
/// Lone Wolf: chance to hit + this while alone (every weapon).
pub const LONE_HIT: i32 = LONE_HIT_RANK[0];
/// Lone Wolf: the alone bonus by rank I / II / III (Insert #14891; the crowded cut stays at every rank).
pub const LONE_HIT_RANK: [i32; 3] = [10, 15, 20];
/// Lone Wolf: "crowded" = a merc that can act within this many squares.
pub const CROWD_DIST: i32 = 2;
/// Lone Wolf: chance to hit - this while crowded.
pub const CROWD_HIT: i32 = 5;
/// Lone Wolf: the walk noise value + this while alone (quieter steps, as KNIFE_QUIET; at most 255).
pub const LONE_QUIET: i32 = 5;

/// Native (#76 Insert #14868): the 4 native guides Elio, Hamous, Juan, Wahan (profiles 60..63, personality 7 from
/// NEWPROF.EDT). Guards and tappers carry 7 too (by code) and get no new rule; the DG mercs of mod dg_mercs (67..76)
/// are not guides. Numbers provisional (claude pick, Insert #14868).
pub const GUIDES: std::ops::RangeInclusive<u8> = 60..=63;
/// Native: rough ground (step extra above 2) costs a guide 2 + ceil((extra - 2) x 1 / 2) AP.
pub const NATIVE_ROUGH: (i32, i32) = (1, 2);
/// Native: the tire of a step onto rough ground x 3 / 4 for a guide (before Fatigue scale).
pub const NATIVE_TIRE: (i32, i32) = (3, 4);

/// Native: is a soldier with personality `personality` and profile `profile` a native guide with the mod on?
pub fn native_guide(personality: u8, profile: u8) -> bool {
    merc_perks_on() && personality == 7 && GUIDES.contains(&profile)
}

/// Native: the ground extra AP of a step for a guide (`extra` = lib.rs step_extra; 2 and less unchanged).
pub fn native_extra(extra: i32) -> i32 {
    if extra > 2 {
        2 + ((extra - 2) * NATIVE_ROUGH.0 + NATIVE_ROUGH.1 - 1) / NATIVE_ROUGH.1
    } else {
        extra
    }
}

/// Native: the tire `t` of a step with ground extra `extra` for a guide (truncated toward 0).
pub fn native_tire(extra: i32, t: i32) -> i32 {
    if extra > 2 { t * NATIVE_TIRE.0 / NATIVE_TIRE.1 } else { t }
}

/// Lone Wolf: is soldier `slot` with profile `profile` Wolf or Lynx with the mod on? (No record read.)
pub fn lone_wolf(slot: usize, profile: u8) -> bool {
    merc_perks_on() && slot < 8 && (profile == WOLF || profile == LYNX)
}

/// Lone Wolf: the chance-to-hit change of merc `slot` among the 8 merc records `soldiers`: + LONE_HIT alone,
/// - CROWD_HIT crowded, 0 between (3..5 squares), for another merc and with the mod off. A change sets FOUND_MOD.
pub fn lone_wolf_hit(soldiers: &[u8], slot: usize) -> i32 {
    const REC: usize = 0x200;
    if slot >= 8 || soldiers.len() < 8 * REC || !lone_wolf(slot, soldiers[slot * REC + 0x179]) {
        return 0;
    }
    let d = crate::ai::nearest_merc_mod(soldiers, slot);
    let v = if d > LONE_DIST {
        by_rank(&LONE_HIT_RANK, rank_rec(&soldiers[slot * REC..(slot + 1) * REC]))
    } else if d <= CROWD_DIST {
        -CROWD_HIT
    } else {
        0
    };
    if v != 0 {
        find(soldiers[slot * REC + 0x179], FOUND_MOD);
    }
    v
}

/// Lone Wolf: does merc `slot` walk quieter now (alone)?
pub fn lone_wolf_quiet(soldiers: &[u8], slot: usize) -> bool {
    const REC: usize = 0x200;
    slot < 8
        && soldiers.len() >= 8 * REC
        && lone_wolf(slot, soldiers[slot * REC + 0x179])
        && crate::ai::nearest_merc_mod(soldiers, slot) > LONE_DIST
}

/// Bastion (Insert #14316 slice 3): the extra max AP of a merc with profile `profile`, `worn` = an armour item in the
/// body armour, helmet or vest pocket entry, `armour` = the armour value (strength.rs armour). Mod off or another
/// merc: 0.
pub fn bastion_ap(profile: u8, worn: bool, armour: i32) -> i32 {
    if !merc_perks_on() || profile != TURTLE {
        return 0;
    }
    let ap = worn as i32 + isqrt(armour.max(0) * BASTION_CURVE.0 / BASTION_CURVE.1);
    if ap > 0 {
        find(profile, FOUND_MOD);
    }
    ap
}

/// Knife Surgeon (Insert #14316 slice 4): is merc `slot` with profile `profile` and hand item `item` Raffi with a knife?
pub fn knife_surgeon(slot: usize, profile: u8, item: u8) -> bool {
    let on = merc_perks_on() && slot < 8 && profile == RAFFI && (0x0F..=0x10).contains(&item);
    if on {
        find(profile, FOUND_MOD);
    }
    on
}

/// Knife Surgeon (Insert #15906 part 2, rule 1): the knife blow damage x 5 / 4 (truncated) with a first aid kit
/// (0x49) or a medical kit (0x4A) in the other hand (entry 1) and the knife in the main hand.
pub const KNIFE_MED_DMG: (i32, i32) = (5, 4);

/// Knife Surgeon rule 1: does merc `slot` (profile `profile`, main hand `hand`, other hand `other`) get KNIFE_MED_DMG?
pub fn knife_med(slot: usize, profile: u8, hand: u8, other: u8) -> bool {
    matches!(other, 0x49 | 0x4A) && knife_surgeon(slot, profile, hand)
}

/// Knife Surgeon rule 1: the blow damage `d` (after the 1.13b floor of 1) with the kit.
pub fn knife_med_damage(d: i32) -> i32 {
    d * KNIFE_MED_DMG.0 / KNIFE_MED_DMG.1
}

/// Knife Surgeon (Insert #15906 part 2, rule 2): Raffi with no armour (`armoured` = strength.rs armour_worn: no
/// helmet, no body armour, no Shielded Vest) pays the Native price on rough ground (native_extra). Any hand item.
pub fn bare_surgeon(slot: usize, profile: u8, armoured: bool) -> bool {
    let on = merc_perks_on() && slot < 8 && profile == RAFFI && !armoured;
    if on {
        find(profile, FOUND_MOD);
    }
    on
}

/// Knife Surgeon (Insert #15906 part 2, rule 3 as addendum #15919): Raffi with an empty vest place (entry 6 item
/// `vest` = 0; a pocket vest 0x32..0x35 or the Shielded Vest 0x31 stops it) pays half the AP of a swim step.
pub fn swim_surgeon(slot: usize, profile: u8, vest: u8) -> bool {
    let on = merc_perks_on() && slot < 8 && profile == RAFFI && vest == 0;
    if on {
        find(profile, FOUND_MOD);
    }
    on
}

/// Knife Surgeon rule 3: the swim step price `c` halved, rounded up, at least 1.
pub fn swim_ap(c: i32) -> i32 {
    ((c + 1) / 2).max(1)
}

/// Knife Surgeon: the knife blow AP from the retail ShotAP `b` (x 3 / 4 rounded up, at least 1).
pub fn knife_ap(b: i32) -> i32 {
    ((b * KNIFE_AP.0 + KNIFE_AP.1 - 1) / KNIFE_AP.1).max(1)
}

/// Knife Surgeon move AP (c14451): Raffi with a knife in hand pays the walk total x 3 / 4, rounded up. A 2-AP step
/// x 3 / 4 per step would round back to 2, so each slot keeps a credit in quarter AP (0..3) since its walk order.
pub const KNIFE_QUIET: i32 = KNIFE_QUIET_RANK[0];
/// Knife Surgeon: the walk noise step by rank I / II / III (Insert #14891: Rank III walks 5 more quiet, 10 in all).
pub const KNIFE_QUIET_RANK: [i32; 3] = [5, 5, 10];
/// Knife Surgeon: the knife Chance to hit bonus (MeleeChance, after the 1..99 clamp, at most 99) by rank I / II / III
/// (Insert #14891: + 10 from Rank II).
pub const KNIFE_HIT_RANK: [i32; 3] = [0, 10, 10];
static WALK_CREDIT: [AtomicU8; 8] = [const { AtomicU8::new(0) }; 8];

/// Knife Surgeon: the path price `c` (sum of the step costs) as Raffi pays it with the credit reset (x 3 / 4 up).
pub fn knife_walk_total(c: i32) -> i32 {
    if c <= 0 {
        return c;
    }
    (c * KNIFE_AP.0 + KNIFE_AP.1 - 1) / KNIFE_AP.1
}

/// Knife Surgeon: a new walk order for `slot` (op 29 Walk to) starts the credit at 0.
pub fn knife_walk_reset(slot: usize) {
    if let Some(c) = WALK_CREDIT.get(slot) {
        c.store(0, Ordering::Relaxed);
    }
}

/// Knife Surgeon: the AP that Raffi (`slot`) pays for one step of retail cost `raw`. `commit` = the step is paid now
/// (the credit moves on); else a look at the price (step start AP test).
pub fn knife_step_ap(slot: usize, raw: i32, commit: bool) -> i32 {
    let Some(cell) = WALK_CREDIT.get(slot) else { return raw };
    if raw <= 0 {
        return raw;
    }
    let credit = cell.load(Ordering::Relaxed) as i32;
    let q = raw * KNIFE_AP.0 - credit;
    let pay = ((q + KNIFE_AP.1 - 1) / KNIFE_AP.1).max(0);
    if commit {
        cell.store((pay * KNIFE_AP.1 - q) as u8, Ordering::Relaxed);
    }
    pay
}

/// The team closes up (pay.rs team_shift: the record of slot `from` moves to slot `to`): the per-slot port state of
/// the merc moves with his record (alone count, Dug In bits, knife walk credit), and slot `from` starts clean (0,
/// stepped, 0). Insert #14910 Part B found that the state stayed at the old slot, so a merc took the count of the
/// one who left. Mod off: no change.
pub fn slot_move(to: usize, from: usize) {
    if !merc_perks_on() || to >= 8 || from >= 8 {
        return;
    }
    let mv = |c: &[AtomicU8; 8], clean: u8| {
        c[to].store(c[from].load(Ordering::Relaxed), Ordering::Relaxed);
        c[from].store(clean, Ordering::Relaxed);
    };
    mv(&ALONE_COUNT, 0);
    mv(&DUG_STEPS, DUG_STEP_NOW | DUG_STEP_LAST);
    mv(&WALK_CREDIT, 0);
}

/// A merc joins in slot `slot` (join.rs): the per-slot port state starts clean (alone 0, stepped, credit 0), not as
/// the merc who left that slot had it. Mod off: no change.
pub fn slot_join(slot: usize) {
    if !merc_perks_on() || slot >= 8 {
        return;
    }
    ALONE_COUNT[slot].store(0, Ordering::Relaxed);
    DUG_STEPS[slot].store(DUG_STEP_NOW | DUG_STEP_LAST, Ordering::Relaxed);
    WALK_CREDIT[slot].store(0, Ordering::Relaxed);
}

#[cfg(test)]
mod slot_state_tests {
    use super::*;

    /// Insert #14910 Part B edge "hired mid-day / owner gone": a merc who leaves slot 2 makes slot 3 move to 2; his
    /// alone count, Dug In bits and walk credit move with him and slot 3 starts clean; a merc who joins slot 5 gets a
    /// clean state, not the count of the merc before him; slot 8 does nothing; mod off: no change.
    #[test]
    fn per_slot_state_follows_the_record() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let st = || (alone_bytes(), dug_bytes(), std::array::from_fn::<u8, 8, _>(|i| WALK_CREDIT[i].load(Ordering::Relaxed)));
        let set = |a: [u8; 8], d: [u8; 8], w: [u8; 8]| {
            alone_set(&a);
            dug_set(&d);
            for (i, c) in WALK_CREDIT.iter().enumerate() {
                c.store(w[i], Ordering::Relaxed);
            }
        };
        let (a0, d0, w0) = ([1, 0, 0, 2, 0, 2, 0, 0], [3, 3, 3, 0, 3, 0, 3, 3], [0, 0, 0, 2, 0, 3, 0, 0]);
        merc_perks_set(true);
        set(a0, d0, w0);
        slot_move(2, 3);
        let moved = st();
        slot_join(5);
        let joined = st();
        slot_move(8, 1);
        slot_move(1, 8);
        slot_join(8);
        let guard = st();
        set(a0, d0, w0);
        merc_perks_set(false);
        slot_move(2, 3);
        slot_join(5);
        let off = st();
        merc_perks_set(true);
        set([0; 8], [3; 8], [0; 8]);
        merc_perks_set(false);
        assert_eq!(moved, ([1, 0, 2, 0, 0, 2, 0, 0], [3, 3, 0, 3, 3, 0, 3, 3], [0, 0, 2, 0, 0, 3, 0, 0]));
        assert_eq!(joined, ([1, 0, 2, 0, 0, 0, 0, 0], [3, 3, 0, 3, 3, 3, 3, 3], [0, 0, 2, 0, 0, 0, 0, 0]));
        assert_eq!(guard, joined, "slot 8 and up: no change");
        assert_eq!(off, (a0, d0, w0), "mod off: no change");
    }
}

#[cfg(test)]
mod knife_walk_tests {
    use super::*;

    /// c14451: 4 steps of 2 AP = 8 -> 6 AP; per step the payments sum to the rounded-up total.
    #[test]
    fn knife_walk_sums_to_the_total() {
        assert_eq!(knife_walk_total(8), 6);
        assert_eq!(knife_walk_total(2), 2);
        assert_eq!(knife_walk_total(7), 6);
        for steps in [&[2, 2, 2, 2][..], &[2, 3, 4, 2, 5], &[3], &[2, 2], &[7, 2, 6, 8, 2, 2, 3]] {
            knife_walk_reset(7);
            let paid: i32 = steps.iter().map(|&s| knife_step_ap(7, s, true)).sum();
            assert_eq!(paid, knife_walk_total(steps.iter().sum()), "{steps:?}");
        }
        knife_walk_reset(7);
        assert_eq!(knife_step_ap(7, 2, false), 2);
        assert_eq!(knife_step_ap(7, 2, false), 2, "a look does not move the credit");
        assert_eq!((knife_step_ap(7, 2, true), knife_step_ap(7, 2, true)), (2, 1));
    }
}

/// Body Slam (It, profile 57; Insert #14659 + #14664): manual "A once-heralded professional wrestler, Carl Goodman
/// ... "It", because of his size and manner". Part B, Hard to drop (any item in hand): a leg hit does not knock him
/// down, a blast plays the plain 0x28 hit (no 0x2C / 0x2A picture, no extra 4 AP lost), and the blast stun (BlastTile
/// step 7, after the gas mask cut; also the hit reaction's stun / 300) is / SLAM_STUN_DIV. He keeps Cannot Swim.
pub const IT: u8 = 57;
pub const SLAM_STUN_DIV: i32 = 2;

/// Body Slam Part B (Insert #14659): is soldier `slot` with profile `profile` It (merc_perks on)? `found` = the rule
/// acts now (a knock-down or a blast picture shrugged off): sets his FOUND bit.
pub fn hard_to_drop(slot: usize, profile: u8, found: bool) -> bool {
    let on = merc_perks_on() && slot < 8 && profile == IT;
    if on && found {
        find(profile, FOUND_MOD);
    }
    on
}

/// Body Slam Part A (Insert #14664): It's bare hand fights as a Knife (0x0F, condition 100) with SLAM_HIT more chance;
/// a fist hit knocks a standing target (hp 15+ after the hit) down and stuns it Random(SLAM_STUN.0) + SLAM_STUN.1
/// through Rest(o, -stun, 1). The record keeps the empty hand (no knife written, no wear roll).
pub const SLAM_HIT: i32 = SLAM_HIT_RANK[0];
/// Body Slam: the bare-hand hit bonus by rank I / II / III (Insert #14891).
pub const SLAM_HIT_RANK: [i32; 3] = [15, 20, 25];
pub const SLAM_STUN: (i32, i32) = (1001, 2000);
/// Body Slam (Insert #15906 part 3): from rank SLAM_HEAD_RANK It's fist hits the head (height PITCH_HEIGHT: helmet
/// absorb if worn, else damage + 50 %), as Wink's rock; a "sure" blow (no hit_location) stays as it was.
pub const SLAM_HEAD_RANK: u8 = 2;
/// Body Slam (Insert #15906 part 3), every rank: the fist damage d gets d x (100 - target energy) / SLAM_WIND_DIV
/// more (energy +0x18A = 100 - fatigue / 100 before the hit; + 50 % on a target with no breath left).
pub const SLAM_WIND_DIV: i32 = 200;
/// Body Slam (Insert #15906 part 3): the hit height of It's fist blow at rank `rank` (`height` = the 1.13b roll,
/// 2500..4999 = torso): PITCH_HEIGHT (the head) from SLAM_HEAD_RANK. Call only for a fist blow that rolls a height.
pub fn slam_height(rank: u8, height: i32) -> i32 {
    if rank >= SLAM_HEAD_RANK { PITCH_HEIGHT } else { height }
}

/// Body Slam (Insert #15906 part 3): fist damage `d` against a target with energy `energy` (0..100, before the hit):
/// d + d x (100 - energy) / SLAM_WIND_DIV. Call only for a fist blow.
pub fn slam_wind(d: i32, energy: i32) -> i32 {
    d + d * (100 - energy.clamp(0, 100)) / SLAM_WIND_DIV
}

/// The Knife (item type 0x0F; JA.EXE item names 0x96BD0) that It's empty hand counts as.
pub const FIST_AS: u8 = 0x0F;

/// Body Slam Part A (Insert #14664): does soldier `slot` (profile `profile`, main hand type `item`) fight with a fist
/// as a knife? merc_perks on, a merc (slot < 8), It, hand type 0. `found` = a fist blow lands now: sets the FOUND bit.
pub fn fist_hand(slot: usize, profile: u8, item: u8, found: bool) -> bool {
    let on = merc_perks_on() && slot < 8 && profile == IT && item == 0;
    if on && found {
        find(profile, FOUND_MOD);
    }
    on
}

/// Blast Proof (Insert #14316 slice 5): the blast damage `dmg` (fx 4) that soldier `slot` with profile `profile` takes.
pub fn blast_proof(slot: usize, profile: u8, dmg: i32) -> i32 {
    if merc_perks_on() && slot < 8 && profile == KABOOM {
        find(profile, FOUND_MOD);
        dmg / BLAST_DIV
    } else {
        dmg
    }
}

/// Blast Proof ranks (Insert #14891 + #14893 part 1): the gas rank of soldier `slot` with profile `profile` at level
/// `level`: 1 = gas as in 1.13b, 2 = gas stun and damage x 1/2 (rounded down, before the gas mask cut), 3 = gas has
/// no effect on him at all (BlastTile returns before the practice, the turn, the damage, the stun, the cough, the
/// gassed / underFire flags and the hit reaction). Blast damage / BLAST_DIV stays at every rank. Mod off: 1.
pub fn gas_rank(slot: usize, profile: u8, level: u8) -> u8 {
    if merc_perks_on() && slot < 8 && profile == KABOOM {
        let r = rank_of(profile, level);
        if r >= 2 {
            find(profile, FOUND_MOD);
        }
        r
    } else {
        1
    }
}

/// Blast Proof by rank (the maintainer 2026-12-04) on blast `kind` with effect `fx` (4 = blast, 6 = gas / stun) at soldier `slot`
/// with profile `profile` and level `level`: the (damage, stun) he takes, or None = no effect at all (BlastTile
/// returns before step 4: no practice, turn, damage, wear, stun or hit reaction). Rank I: a stun grenade (kinds 6 / 7)
/// takes half the breath. Rank II: gas and stun grenades (fx 6) do half their stun and damage (Insert #14893 part 1).
/// Rank III: blasts (fx 4) and fx 6 do nothing. The fx 4 damage / BLAST_DIV of Ranks I / II stays in blast_proof.
/// Another soldier, other kinds or the mod off: (dmg, stun).
pub fn blast_rank_cut(slot: usize, profile: u8, level: u8, fx: u8, kind: u32, dmg: i32, stun: i32) -> Option<(i32, i32)> {
    if !(fx == 4 || fx == 6) || !(merc_perks_on() && slot < 8 && profile == KABOOM) {
        return Some((dmg, stun));
    }
    match (gas_rank(slot, profile, level), fx) {
        (r, _) if r >= 3 => None,
        (2, 6) => Some((dmg / 2, stun / 2)),
        (1, 6) if kind == 6 || kind == 7 => {
            find(profile, FOUND_MOD);
            Some((dmg, stun / STUN_NADE_DIV))
        }
        _ => Some((dmg, stun)),
    }
}

#[cfg(test)]
mod blast_proof_tests {
    use super::*;

    /// c14451: 30 -> 3; 9 -> 0 (no TakeDamage); another merc, an enemy record or the mod off: retail.
    #[test]
    fn blast_proof_tenth() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        merc_perks_set(true);
        let got = (blast_proof(0, KABOOM, 30), blast_proof(7, KABOOM, 9), blast_proof(0, 28, 30), blast_proof(8, KABOOM, 30));
        merc_perks_set(false);
        let off = blast_proof(0, KABOOM, 30);
        assert_eq!((got, off), ((3, 0, 30, 30), 30));
    }

    /// The maintainer 2026-12-04: Rank I halves a stun grenade's stun (kinds 6 / 7, not tear gas 4 or mustard 8); Rank II halves
    /// every fx 6; Rank III: no blast (fx 4) or fx 6 effect; another merc, slot 8 or the mod off: unchanged.
    #[test]
    fn blast_rank_cut_by_rank() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        merc_perks_set(true);
        let mut edt = vec![0u8; (KABOOM as usize + 1) * 0x5A];
        edt[KABOOM as usize * 0x5A + 0x44] = 1;
        start_levels_set(&edt);
        let lvl = |r: u8| (1..=10u8).find(|&l| rank_of(KABOOM, l) == r).expect("rank level");
        let (l1, l2, l3) = (lvl(1), lvl(2), lvl(3));
        let c = |l, fx, k| blast_rank_cut(0, KABOOM, l, fx, k, 30, 6000);
        assert_eq!((c(l1, 6, 6), c(l1, 6, 7), c(l1, 6, 4), c(l1, 6, 8), c(l1, 4, 2)),
                   (Some((30, 3000)), Some((30, 3000)), Some((30, 6000)), Some((30, 6000)), Some((30, 6000))));
        assert_eq!((c(l2, 6, 6), c(l2, 6, 8), c(l2, 4, 3)), (Some((15, 3000)), Some((15, 3000)), Some((30, 6000))));
        assert_eq!((c(l3, 4, 2), c(l3, 4, 3), c(l3, 6, 6), c(l3, 6, 8)), (None, None, None, None));
        assert_eq!((blast_rank_cut(8, KABOOM, l3, 4, 2, 30, 0), blast_rank_cut(0, KABOOM + 1, l3, 6, 6, 30, 6000)),
                   (Some((30, 0)), Some((30, 6000))));
        merc_perks_set(false);
        assert_eq!(c(l3, 4, 2), Some((30, 6000)));
        start_levels_set(&[]);
        found_clear();
    }
}

/// Pacifist (Insert #14316 slice 6): is attacker record `a` (slot) with profile `profile` Biff?
pub fn pacifist(a: usize, profile: u8) -> bool {
    let on = merc_perks_on() && a < 8 && profile == BIFF;
    if on {
        find(profile, FOUND_MOD);
    }
    on
}

/// Pacifist: the lowest health Biff's hit leaves on target slot `slot` (an enemy slot dies below 15, others at 0).
pub fn pacifist_floor(slot: usize) -> i32 {
    if slot >= 0x28 { PACIFIST_ENEMY_FLOOR } else { 1 }
}

/// Pacifist: the damage `d` of Biff's hit on a target with health `hp` (at most hp - floor, at least 0).
pub fn pacifist_damage(d: i32, hp: i32, floor: i32) -> i32 {
    d.min(hp - floor).max(0)
}

/// Pacifist: Biff's chance to hit `c` at a target with health `hp` of `max`: c x (hp - floor) / (max - floor), rounded
/// down; 0 at or below the floor (he cannot hurt it any more), c at full health.
pub fn pacifist_aim(c: i32, hp: i32, max: i32, floor: i32) -> i32 {
    if hp <= floor || max <= floor {
        return 0;
    }
    c * (hp.min(max) - floor) / (max - floor)
}

#[cfg(test)]
mod pacifist_tests {
    use super::*;

    #[test]
    fn pacifist_rules() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        merc_perks_set(true);
        let on = (pacifist(3, BIFF), pacifist(3, 28), pacifist(8, BIFF));
        merc_perks_set(false);
        assert_eq!((on, pacifist(3, BIFF)), ((true, false, false), false));
        assert_eq!((pacifist_damage(30, 50, 1), pacifist_damage(30, 20, 1), pacifist_damage(5, 1, 1), pacifist_damage(5, 0, 1)), (30, 19, 0, 0));
        // An enemy slot stops at 15: 1.13b sets an enemy below 15 to 0, so health - 1 was a kill.
        assert_eq!((pacifist_floor(7), pacifist_floor(0x27), pacifist_floor(0x28), pacifist_floor(0x2F)), (1, 1, 15, 15));
        assert_eq!((pacifist_damage(30, 40, 15), pacifist_damage(30, 15, 15), pacifist_damage(5, 50, 15)), (25, 0, 5));
        // The chance falls with the target's health: full, half way, at the line, a weak enemy, health over max.
        assert_eq!((pacifist_aim(80, 45, 45, 15), pacifist_aim(80, 30, 45, 15), pacifist_aim(80, 15, 45, 15),
                    pacifist_aim(80, 14, 14, 15), pacifist_aim(80, 50, 45, 15)), (80, 40, 0, 0, 80));
    }
}

/// Quick Draw (Insert #14316 slice 7): is a shot of merc `slot` (profile `profile`, hand item row `item` = `guns::shown`) at `tile` with last
/// target `last` (+0xD0, signed; 0xFFFF = none) a fresh draw of Tex's?
pub fn quick_draw(slot: usize, profile: u8, item: u8, last: i32, tile: i32) -> bool {
    let on = merc_perks_on() && slot < 8 && profile == TEX && crate::guns::is_pistol(item) && (last != tile || last == -1);
    if on {
        find(profile, FOUND_MOD);
    }
    on
}

#[cfg(test)]
mod quick_draw_tests {
    use super::*;

    #[test]
    fn quick_draw_rules() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        merc_perks_set(true);
        let got = (
            quick_draw(0, TEX, 3, -1, 500),
            quick_draw(0, TEX, 3, 400, 500),
            quick_draw(0, TEX, 3, 500, 500),
            quick_draw(0, TEX, 9, -1, 500),
            quick_draw(0, 26, 3, -1, 500),
            quick_draw(8, TEX, 3, -1, 500),
            // Insert #16297 part 3: the Python is a pistol, the Sharps is not
            (quick_draw(0, TEX, 143, -1, 500), quick_draw(0, TEX, 141, -1, 500)),
        );
        merc_perks_set(false);
        assert_eq!(got, (true, true, false, false, false, false, (true, false)));
        assert!(!quick_draw(0, TEX, 3, -1, 500), "mod off");
    }
}

/// Pitcher (Insert #14316 slice 8): is merc `slot` with profile `profile` Wink?
pub fn pitcher(slot: usize, profile: u8) -> bool {
    let on = merc_perks_on() && slot < 8 && profile == WINK;
    if on {
        find(profile, FOUND_MOD);
    }
    on
}

/// Pitcher: the extra damage of Wink's non-explosive throw (dexterity / 10, at least 0).
pub fn pitch_damage(dexterity: i32) -> i32 {
    (dexterity / 10).max(0)
}

/// Pitcher damage of Wink's throw of item `thrown`: pitch_damage, + BALL_DMG for the baseball and the worn baseball,
/// + SPIKED_DMG for the spiked one (Insert #14893 part 2: the damage follows the ball; his rank swaps the balls).
pub fn pitch_damage_of(thrown: u8, dexterity: i32) -> i32 {
    pitch_damage(dexterity) + match thrown {
        SPIKED_BALL if merc_perks_on() => SPIKED_DMG,
        BALL | WORN_BALL if merc_perks_on() => BALL_DMG,
        _ => 0,
    }
}

/// Pitcher: the AP of a throw of item `thrown` that costs `ap` in 1.13b, by Wink at rank `rank` (a pitch = the rock or
/// a ball; PITCH_AP_BY_RANK). Call only for Wink (pitcher true).
pub fn pitch_ap(thrown: u8, rank: u8, ap: i32) -> i32 {
    if thrown == ROCK || BALLS.contains(&thrown) {
        let (n, d) = PITCH_AP_BY_RANK[rank.clamp(1, 3) as usize - 1];
        ((ap * n + d - 1) / d).max(1)
    } else {
        ap
    }
}

/// Pitcher: Wink's extra throw reach (world units) at rank `rank`.
pub fn pitch_reach(rank: u8) -> i32 {
    by_rank(&PITCH_REACH_RANK, rank)
}

#[cfg(test)]
mod pitcher_tests {
    use super::*;

    /// c14288: dexterity 68 -> + 6 (7..10 with Random(4) + 1).
    #[test]
    fn pitcher_rules() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        merc_perks_set(true);
        let on = (pitcher(2, WINK), pitcher(2, 23), pitcher(9, WINK));
        merc_perks_set(false);
        assert_eq!((on, pitcher(2, WINK)), ((true, false, false), false));
        assert_eq!((pitch_damage(68), pitch_damage(9), pitch_damage(-5)), (6, 0, 0));
    }
}

/// Lab Rat (Larry, profile 12; c14286 / c14288 / c14451, slice 9a): on 1 morning in 3 one random stat of the seven
/// (agility, dexterity, wisdom, medical, explosives, mechanical, marksmanship) moves by Random(11) + 5, a bonus in 60 %
/// of the doses, else a malus that stops at 85 % of the base (rounded up); a bonus stops at 100. The dose comes after
/// the morning's profile sync (so the profile holds the base) and goes at the start of the next morning, before the
/// morning duties and the stat changes (so practice works on the base). The roll is a hash of the day number (no game
/// Random call: the retail random sequence stays the same), so a save needs no extra bytes for it.
pub const LARRY: u8 = 12;
pub const LAB_ODDS: u64 = 3;
pub const LAB_MIN: i32 = 5;
pub const LAB_SPAN: u64 = 11;
pub const LAB_BONUS: u64 = LAB_BONUS_RANK[0] as u64;
/// Lab Rat: the bonus share (%) of the doses by rank I / II / III (Insert #14891: 60 / 70 / 80).
pub const LAB_BONUS_RANK: [i32; 3] = [60, 70, 80];
pub const LAB_FLOOR: (i32, i32) = (85, 100);
/// (soldier offset, profile offset) of the seven stats (morning.rs COPY order of the profile sync).
pub const LAB_STATS: [(usize, usize); 7] =
    [(0x18B, 0x2C), (0x18C, 0x42), (0x18D, 0x2E), (0x18E, 0x40), (0x18F, 0x43), (0x190, 0x41), (0x191, 0x2D)];

/// Lab Rat: the dose of day `day` at rank I: Some((index into LAB_STATS, amount, bonus)) on 1 morning in 3, else None.
pub fn lab_roll(day: i32) -> Option<(usize, i32, bool)> {
    lab_roll_rank(day, 1)
}

/// Lab Rat: the dose of day `day` for Larry at rank `rank` without Roach Motel (the bonus share LAB_BONUS_RANK).
pub fn lab_roll_rank(day: i32, rank: u8) -> Option<(usize, i32, bool)> {
    lab_roll_share(day, lab_share(rank, false))
}

/// Lab Rat: the bonus share (%) of a dose that Larry gets at his rank `rank`; `motel` = Roach Motel is active.
pub fn lab_share(rank: u8, motel: bool) -> i32 {
    by_rank(if motel { &MOTEL_LAB } else { &LAB_BONUS_RANK }, rank)
}

/// Lab Rat: the last morning's dose (Insert #17197 part 3): the day of that morning (0 = none known) and the bonus share
/// that gave the dose (0 = no dose that day). Roach Motel, the rank and the team can change before the next morning takes
/// the dose off, so the share is kept, also in the side file of a save.
static LAB_DAY: AtomicI32 = AtomicI32::new(0);
static LAB_SHARE: AtomicU8 = AtomicU8::new(0);

/// Lab Rat: the morning of day `day` gave Larry a dose at bonus share `share` (0 = he got none).
pub fn lab_given_set(day: i32, share: i32) {
    LAB_DAY.store(day, Ordering::Relaxed);
    LAB_SHARE.store(share.clamp(0, 100) as u8, Ordering::Relaxed);
}

/// Lab Rat: the dose that the morning of day `day` gave, as lab_roll. A day without a note (a save from before Insert
/// #17197 part 3): the dose of rank `rank`.
pub fn lab_given(day: i32, rank: u8) -> Option<(usize, i32, bool)> {
    if LAB_DAY.load(Ordering::Relaxed) != day {
        return lab_roll_rank(day, rank);
    }
    Some(LAB_SHARE.load(Ordering::Relaxed) as i32).filter(|&s| s > 0).and_then(|s| lab_roll_share(day, s))
}

/// Lab Rat: the dose of day `day` at bonus share `share` %: the day, stat and amount do not depend on the share, and a
/// higher share turns only some maluses into bonuses.
fn lab_roll_share(day: i32, share: i32) -> Option<(usize, i32, bool)> {
    // splitmix64 of the day number and Larry's profile id
    let mut z = (day as u32 as u64) ^ ((LARRY as u64) << 32);
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    if z % LAB_ODDS != 0 {
        return None;
    }
    let stat = ((z >> 8) % LAB_STATS.len() as u64) as usize;
    let amount = LAB_MIN + ((z >> 16) % LAB_SPAN) as i32;
    Some((stat, amount, ((z >> 24) % 100) < share as u64))
}

/// Lab Rat: the change of a stat with base `base` for a dose (amount, bonus): a bonus up to 100, a malus down to
/// 85 % of the base rounded up.
pub fn lab_delta(base: i32, amount: i32, bonus: bool) -> i32 {
    if bonus {
        amount.min(100 - base).max(0)
    } else {
        let floor = (base * LAB_FLOOR.0 + LAB_FLOOR.1 - 1) / LAB_FLOOR.1;
        -amount.min(base - floor).max(0)
    }
}

/// Lab Rat (slice 9b, c14288): Larry's line for today's dose, said at his next turn start in a sector
/// (turns.rs start_turn): DAY 29 (he wants a beer) for a bonus (the base
/// fallback: with the converter files dgvoice.rs serves DG DAY 31 for it), DAY 30 "I'm fried, man..." for a malus. 0xFF = no line.
/// Process state only (not in a save): a reload before his turn drops the line.
pub const LAB_LINE_BONUS: u8 = 29;
pub const LAB_LINE_MALUS: u8 = 30;
static LAB_LINE: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0xFFFF);

/// Lab Rat: set (Some((slot, quote))) or clear (None) the line that Larry says at his next turn start.
pub fn lab_line_set(v: Option<(u8, u8)>) {
    LAB_LINE.store(v.map_or(0xFFFF, |(s, q)| (s as u16) << 8 | q as u16), Ordering::Relaxed);
}

/// Lab Rat: the DAY quote that merc `slot` says now (once), if the mod is on and his line waits.
pub fn lab_line_take(slot: usize) -> Option<u8> {
    let v = LAB_LINE.load(Ordering::Relaxed);
    if !merc_perks_on() || v == 0xFFFF || (v >> 8) as usize != slot {
        return None;
    }
    LAB_LINE.store(0xFFFF, Ordering::Relaxed);
    Some(v as u8)
}

#[cfg(test)]
mod lab_rat_tests {
    use super::*;

    /// c14451 numbers: amounts 5..15, floor 85 % (60 -> 51), cap 100; about 1 day in 3, about 60 % bonus doses.
    #[test]
    fn lab_rat_rules() {
        assert_eq!((lab_delta(60, 9, true), lab_delta(95, 9, true), lab_delta(60, 15, false), lab_delta(60, 5, false)), (9, 5, -9, -5));
        assert_eq!((lab_delta(100, 5, true), lab_delta(0, 5, false), lab_delta(20, 15, false)), (0, 0, -3));
        let rolls: Vec<_> = (1..=3000).filter_map(lab_roll).collect();
        assert!((900..1100).contains(&rolls.len()), "doses {}", rolls.len());
        let bonus = rolls.iter().filter(|r| r.2).count() * 100 / rolls.len();
        assert!((55..66).contains(&bonus), "bonus {bonus} %");
        assert!(rolls.iter().all(|r| (5..=15).contains(&r.1) && r.0 < 7));
        assert!((0..7).all(|s| rolls.iter().any(|r| r.0 == s)));
        assert_eq!(lab_roll(5), lab_roll(5));
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        merc_perks_set(true);
        lab_line_set(Some((7, LAB_LINE_MALUS)));
        let got = (lab_line_take(6), lab_line_take(7), lab_line_take(7));
        lab_line_set(Some((7, LAB_LINE_BONUS)));
        merc_perks_set(false);
        let off = lab_line_take(7);
        lab_line_set(None);
        assert_eq!((got, off), ((None, Some(30), None), None));
    }
}

/// Larry's dose that his record holds now (#76 display, Insert #14330): Some((index into LAB_STATS, points)) when the
/// morning before day `day` gave a dose (the morning runs before the sunrise, so its day is `day` - 1) and soldier record `rec` differs from Larry's profile record `prof` on that stat by exactly the
/// dose (lab_delta of the base); None otherwise (no dose today, a capped dose of 0, or no dose applied).
pub fn lab_dose_now(day: i32, rec: &[u8], prof: &[u8]) -> Option<(usize, i32)> {
    let (i, amount, bonus) = lab_given(day.wrapping_sub(1), rank_rec(rec))?;
    let (so, po) = LAB_STATS[i];
    let (r, p) = (*rec.get(so)? as i32, *prof.get(po)? as i32);
    let d = lab_delta(p, amount, bonus);
    (d != 0 && r - p == d).then_some((i, d))
}

/// The card words of the seven LAB_STATS (the #73 card's own stat labels).
pub const LAB_WORDS: [&str; 7] = ["AGILITY", "DEXTERITY", "WISDOM", "MEDICAL", "EXPLOSIVES", "MECHANICAL", "MARKSMANSHIP"];

/// Trait names (Insert #14316 todo 4, #76 c14290; Insert #14616 / #14622). RETAIL_TRAITS = the strategy guide names
/// (docs/guide s012 legend + s015 Trait column; the two short forms OverEnth / WimpCon spelled out from their legend),
/// shown with `merc_perks` off. MOD_RETAIL_NAMES = the maintainer's names (#76 c14294), shown with `merc_perks` on (the new-traits
/// mod is the only thing that renames a trait). Value 7 (native) is on Hector (A.I.M. profile 32) and the 4 native guides
/// (profiles 60..63, NEWPROF.EDT +0x2F; Insert #14866), and the code sets it on guards and tappers. One name per trait,
/// never both.
pub const RETAIL_TRAITS: [&str; 9] =
    ["", "Snitch", "Forgets", "Over-Enthusiastic", "Nervous", "Non Swim", "Bad Shot", "Native", "Wimpy Conscience"];
pub const MOD_RETAIL_NAMES: [&str; 9] =
    ["", "Informer", "Forgetful", "Relentless", "Nervous Alone", "Cannot Swim", "Poor Shot", "Native", "Quits After a Kill"];

/// The name for a narrow row (the `TRAIT  :` stat row): the strategy guide's own short form (s015 Trait column) of
/// the two guide names that do not fit; every other name as it is.
pub fn short_name(name: &'static str) -> &'static str {
    match name {
        "Over-Enthusiastic" => "OverEnth",
        "Wimpy Conscience" => "WimpCon",
        // Insert #15515 part 2 rest: one tactical row each, and Gary's three names fit the A.I.M. header.
        "Roachburn Blood" => "Roachburn",
        "Sibling Rivalry" => "Rivalry",
        // Insert #15515 part 4: 17 letters, as long as Over-Enthusiastic.
        "Fix the Unfixable" => "Unfixable",
        n => n,
    }
}

/// The name of retail personality `personality` as the player sees it now (guide name; mod name with `merc_perks` on).
pub fn retail_name(personality: u8) -> &'static str {
    let t = if merc_perks_on() { &MOD_RETAIL_NAMES } else { &RETAIL_TRAITS };
    t.get(personality as usize).copied().unwrap_or("")
}

/// The mod trait of a profile (#76 c14294), and whether it replaces the retail trait (Biff: Pacifist in effect
/// replaces "quits after a kill"; Turtle, Kaboom and Larry keep theirs).
pub fn mod_trait(profile: u8) -> Option<(&'static str, bool)> {
    Some(match profile {
        RAFFI => ("Knife Surgeon", false),
        TURTLE => ("Bastion", false),
        TEX => ("Quick Draw", false),
        BIFF => ("Pacifist", true),
        KABOOM => ("Blast Proof", false),
        WINK => ("Pitcher", false),
        LARRY => ("Lab Rat", false),
        IT => ("Body Slam", false),
        WOLF | LYNX => ("Lone Wolf", false),
        // Insert #15349: he keeps Over-Enthusiastic (the retail Ivan kill).
        REUBAN => ("Murderer", false),
        // Insert #15515 part 1: he keeps Poor Shot.
        NEEDLE => ("Lazarus", false),
        // Insert #15515 part 2: he keeps Informer.
        GARY => ("Roachburn Blood", false),
        // Insert #15515 part 3: Sam has no retail trait.
        SAM => ("Old Hand", false),
        // Insert #15515 part 4: Boss has no retail trait.
        BOSS => ("Fix the Unfixable", false),
        // Insert #15515 part 5: Smoke has no retail trait.
        SMOKE => ("Smart Charges", false),
        // Insert #15515 part 6: Jimmy has no retail trait.
        JIMMY => ("In and Out", false),
        // Insert #15515 part 7: Doc has no retail trait.
        DOC => ("Triage", false),
        // Insert #15515 part 8: she keeps Informer.
        BETH => ("Eager Student", false),
        // Insert #15515 part 9: he keeps Informer.
        BUD => ("Brown Noser", false),
        // Insert #15515 part 10: Vicki has no retail trait.
        VICKI => ("Competent", false),
        // Insert #15515 part 11: he keeps Informer.
        EARS => ("Big Ears", false),
        // Insert #17197 part 4: he keeps Informer. A merc of the mod dg_mercs.
        LEON => ("Papa Roach", false),
        _ => return None,
    })
}

/// The trait names of a merc (mod trait first, then the retail one from profile +0x2F `personality`). With
/// `merc_perks` off only the retail trait, under its guide name (the mod traits do not exist then).
pub fn trait_names(profile: u8, personality: u8) -> Vec<&'static str> {
    let m = if merc_perks_on() { mod_trait(profile) } else { None };
    let mut v: Vec<&'static str> = m.iter().map(|t| t.0).collect();
    // Insert #17197 part 4: Roach Motel takes the place of Sibling Rivalry (its card names both), and Larry is not
    // Forgetful while it is active.
    let motel = motel_shown(profile) > 0;
    if motel {
        v.push("Roach Motel");
    } else if sibling_shown(profile) {
        v.push("Sibling Rivalry");
    }
    v.extend(joke_trait(profile));
    let r = if motel && profile == LARRY && personality == 2 { "" } else { retail_name(personality) };
    if !r.is_empty() && !m.map(|t| t.1).unwrap_or(false) {
        v.push(r);
    }
    v
}

/// The A.I.M. merc page line (Insert #14316 todo 4): "Trait: NAME" / "Traits: A, B"; None with `perk_display` off
/// or a merc with no trait (Insert #14622: it works with `merc_perks` off too, retail trait only). `perk_display` discover shows a name only once its FOUND bit is set
/// (trait_shown), "?" for the others.
pub fn trait_line(profile: u8, personality: u8) -> Option<String> {
    if perk_display() == 2 {
        return None;
    }
    let n = trait_shown(profile, personality);
    match n.len() {
        0 => None,
        1 => Some(format!("Trait: {}", n[0])),
        _ => Some(format!("Traits: {}", n.join(", "))),
    }
}

/// The trait names as `perk_display` shows them: show = trait_names; discover = each trait whose FOUND bit is set,
/// "?" for the others (one "?" for two unknown traits, so the count stays hidden too).
pub fn trait_shown(profile: u8, personality: u8) -> Vec<&'static str> {
    let names = trait_names(profile, personality);
    if perk_display() != 1 || names.is_empty() {
        return names;
    }
    let f = found(profile);
    let m = mod_trait(profile).map(|t| t.0);
    let j = joke_trait(profile);
    let mut v: Vec<&'static str> = names
        .into_iter()
        // Sibling Rivalry: found when a rule of it fired once (Gary's FOUND_MOD bit, for all the kids).
        // Roach Motel: the same with Sparky's bit (motel_found).
        .filter(|&t| if t == "Sibling Rivalry" { found(GARY) & FOUND_MOD != 0 }
            else if t == "Roach Motel" { found(SPARKY) & FOUND_MOD != 0 } else {
            f & if Some(t) == m || Some(t) == j { FOUND_MOD } else { FOUND_RETAIL } != 0 })
        .collect();
    let all = trait_names(profile, personality).len();
    if v.len() < all {
        v.push("?");
    }
    v
}

/// The traits whose rules step up by rank and show a rank number (Insert #14891; Blast Proof by Insert #14893). Speck's
/// trait shows its rank by a new name (rank_label); Native has none.
pub const RANKED_TRAITS: [&str; 21] = ["Knife Surgeon", "Bastion", "Quick Draw", "Pacifist", "Pitcher", "Lab Rat",
                                       "Body Slam", "Lone Wolf", "Relentless", "Blast Proof", "Murderer", "Lazarus",
                                       "Fix the Unfixable", "Smart Charges", "In and Out", "Triage",
                                       "Eager Student", "Brown Noser", "Competent", "Big Ears", "Roach Motel"];

/// The shown name of trait `name` at rank `rank` (Insert #14891 part 3): "Quick Draw II" / "Quick Draw III" for a
/// ranked trait at Rank II / III, else the plain name (Rank I, an unranked trait, "?").
pub fn rank_label(name: &str, rank: u8) -> String {
    // Speck's trait names a weakness, so his rank renames it (no number).
    if name == "Nervous Alone" && rank >= HANDS_RANK {
        return "Steady Hands".into();
    }
    if name == "Nervous Alone" && rank >= STEADY_RANK {
        return "Steady Alone".into();
    }
    match rank.clamp(1, RANK_MAX) {
        // Insert #15515 part 4: "FIX THE UNFIXABLE III:" passes the 21 cells of a trait tip line: the short name.
        3 if name == "Fix the Unfixable" => "Unfixable III".into(),
        r @ 2..=3 if RANKED_TRAITS.contains(&name) => format!("{} {}", name, if r == 2 { "II" } else { "III" }),
        _ => name.to_string(),
    }
}

/// The kind of a trait (Insert #15420): what its name colour tells the player at a glance. Good = it helps, Mixed = it
/// helps and hurts, Bad = it hurts, Joke = a joke trait (`joke_traits`, a colour per letter).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TraitKind {
    Good,
    Mixed,
    Bad,
    Joke,
}

/// Every trait name a merc can show (mod names, the retail guide names, the two guide short forms, the rank names of
/// Speck's trait, the Concussed state). trait_kind_label reads labels against this list; the unit test
/// trait_kind_every_name checks that each one has a kind.
pub const TRAIT_NAMES_ALL: [&str; 48] = [
    "Knife Surgeon", "Bastion", "Quick Draw", "Pacifist", "Blast Proof", "Pitcher", "Lab Rat", "Body Slam", "Lone Wolf",
    "Murderer", "Informer", "Forgetful", "Relentless", "Nervous Alone", "Cannot Swim", "Poor Shot", "Native",
    "Quits After a Kill", "Snitch", "Forgets", "Over-Enthusiastic", "Nervous", "Non Swim", "Bad Shot",
    "Wimpy Conscience", "OverEnth", "WimpCon", "Steady Alone", "Steady Hands", "Lazarus", "Evil Eye",
    "Roachburn Blood", "Sibling Rivalry", "Roachburn", "Rivalry", "Old Hand", "Fix the Unfixable", "Unfixable", "Smart Charges",
    "Prankster", "In and Out", "Triage", "Eager Student", "Brown Noser", "Competent", "Big Ears",
    "Roach Motel", "Papa Roach",
];

/// Insert #15420: the kind of trait `name` at rank `rank` (each name by itself, no default: None = a name with no
/// kind, which the unit test fails). Speck's Nervous Alone is Mixed at Rank I and Good from STEADY_RANK (Steady Alone,
/// Steady Hands).
pub fn trait_kind(name: &str, rank: u8) -> Option<TraitKind> {
    use TraitKind::*;
    Some(match name {
        "Knife Surgeon" | "Bastion" | "Quick Draw" | "Blast Proof" | "Pitcher" | "Body Slam" | "Native" | "Informer"
        | "Snitch" | "Steady Alone" | "Steady Hands" | "Lazarus" | "Sibling Rivalry" | "Rivalry"
        | "Roach Motel" | "Papa Roach" => Good,
        "Nervous Alone" if rank >= STEADY_RANK => Good,
        "Lab Rat" | "Roachburn Blood" | "Roachburn" | "Old Hand" | "Fix the Unfixable" | "Unfixable" | "Smart Charges" | "In and Out" | "Triage" | "Eager Student" | "Brown Noser" | "Competent" | "Big Ears" | "Lone Wolf" | "Pacifist" | "Relentless" | "Over-Enthusiastic" | "OverEnth" | "Nervous Alone" => Mixed,
        "Forgetful" | "Forgets" | "Cannot Swim" | "Non Swim" | "Poor Shot" | "Bad Shot" | "Quits After a Kill"
        | "Wimpy Conscience" | "WimpCon" | "Nervous" | "Concussed" => Bad,
        "Murderer" | "Evil Eye" | "Prankster" => Joke,
        _ => return None,
    })
}

/// Insert #15420: the kind of a shown trait label in any case, with or without its rank number and a trailing ':'
/// ("LAB RAT II:", "OVERENTH", "Murderer III"); None = not a trait name.
pub fn trait_kind_label(label: &str) -> Option<TraitKind> {
    let l = label.trim_end_matches(':').trim();
    let base = l.strip_suffix(" III").or_else(|| l.strip_suffix(" II")).unwrap_or(l);
    TRAIT_NAMES_ALL.iter().chain(["Concussed"].iter()).find(|n| n.eq_ignore_ascii_case(base))
        .and_then(|n| trait_kind(n, if base.len() < l.len() { 2 } else { 1 }))
}

/// Insert #15420: the colours of joke trait letters, A.I.M. palette and tactical palette; each letter takes the next
/// colour, spaces and ':' keep the text colour and do not step the cycle.
pub const JOKE_INK_AIM: [u8; 4] = [0x42, 0x16, 0x91, 0x17];
pub const JOKE_INK_TAC: [u8; 4] = [66, 22, 135, 160];

/// Insert #15420: the colour of letter `i` (byte `b`) of a joke name in palette `inks`, and the cycle step after it;
/// a space or ':' = None (the text colour), the step stays.
pub fn joke_ink(inks: &[u8; 4], b: u8, step: usize) -> (Option<u8>, usize) {
    if b == b' ' || b == b':' {
        (None, step)
    } else {
        (Some(inks[step % inks.len()]), step + 1)
    }
}

/// The trait card text of trait `name` at rank I (trait_card_rank).
pub fn trait_card(name: &str) -> String {
    trait_card_rank(name, 1)
}

/// The trait card text of trait `name` at rank `rank` (Insert #14316 todo 4: upside, cost, numbers; Insert #14891:
/// the numbers of the rank), from the constants above and the retail rules of docs/spec/personality.md. Empty for an
/// unknown name.
pub fn trait_card_rank(name: &str, rank: u8) -> String {
    let rank = rank.clamp(1, RANK_MAX);
    let knife_hit = by_rank(&KNIFE_HIT_RANK, rank);
    let dug_hit = by_rank(&DUG_HIT_RANK, rank);
    match name {
        // Insert #14784 (#76 c14782): short cards, one "+N to hit" form; the full rules live in NEW_TRAITS.md.
        // Insert #15906 part 2: three more rules; the tip holds 7 lines of 21 letters, so the card is short (the
        // full rules: docs/mods/new_traits.md).
        // Insert #15929 (#76 c15928): plain-word cards, 1 to 3 main rules; numbers only where the rank changes them.
        "Knife Surgeon" => format!("Knife: cheap stabs and steps, {}quiet{}. Plus a kit: +{}% damage. Light gear: fast \
                                    in water{} brush.", if rank >= 3 { "very " } else { "" },
                                   if knife_hit > 0 { format!(", +{knife_hit} to hit") } else { String::new() },
                                   100 * (KNIFE_MED_DMG.0 - KNIFE_MED_DMG.1) / KNIFE_MED_DMG.1,
                                   if rank >= 3 { "," } else { " and" }),
        // The maintainer 2026-12-04: the Dug In armour line from DUG_ARMOUR_RANK.
        // (Card order "If ...: shots ..." so that Rank II fits the 7 card lines.)
        "Bastion" => format!("Armor gives him AP, up to +{}. No walk this turn{}: shots cost {}/{} less AP{}{}.",
            1 + isqrt(95 * BASTION_CURVE.0 / BASTION_CURVE.1),
            if rank >= 3 { "" } else { " or last" }, DUG_IN_AP.1 - DUG_IN_AP.0, DUG_IN_AP.1,
            if dug_hit > 0 { format!(", +{dug_hit} to hit") } else { String::new() },
            if rank >= DUG_ARMOUR_RANK { ", armor stops more" } else { "" }),
        "Quick Draw" => format!("First pistol shot at a new target: {} AP less, +{} to hit.", DRAW_AP, draw_hit(rank)),
        "Pacifist" => format!("+{} to hit a healthy enemy, less as it weakens; his hits never kill.", by_rank(&PACIFIST_HIT_RANK, rank)),
        // Insert #14893 part 1: gas by rank.
        // The maintainer 2026-12-04: stun grenades at Rank I, blasts too at Rank III.
        "Blast Proof" => match rank {
            1 => format!("Blasts do 1/{BLAST_DIV} damage to him. Stun grenades take 1/{STUN_NADE_DIV} the breath."),
            2 => format!("Blasts do 1/{BLAST_DIV} damage to him. Gas and stun grenades do half."),
            _ => "Blasts, gas and stun grenades do not affect him.".to_string(),
        },
        // Insert #14788: the baseball line.
        // Insert #14893 part 2: the ball by rank (worn at II, spiked at III).
        "Pitcher" => format!("Throws {} squares farther, +{} to hit, {} throws a turn. Hits the head, -{}% breath. Rock comes back. \
                              {}: +{} damage.", pitch_reach(rank) / 15, PITCH_HIT,
                             PITCH_THROWS[rank as usize - 1], PITCH_BREATH / 100,
                             ["Baseball", "Worn ball", "Spiked ball"][rank as usize - 1],
                             if rank >= 3 { SPIKED_DMG } else { BALL_DMG }),
        "Body Slam" => format!("His fist hits like a knife{}, +{} to hit. Knocks down, hits winded ones harder. \
                                Never knocked down.", if rank >= SLAM_HEAD_RANK { " at the head" } else { "" },
                               by_rank(&SLAM_HIT_RANK, rank)),
        "Lone Wolf" => format!("No merc within {LONE_DIST} squares: +{} to hit, quiet steps. A merc within {CROWD_DIST} \
                                squares: -{CROWD_HIT} to hit.", by_rank(&LONE_HIT_RANK, rank)),
        "Lab Rat" => format!("1 morning in {}, one stat moves {} to {} points for the day: up {} times in 10.",
                             LAB_ODDS, LAB_MIN, LAB_MIN + LAB_SPAN as i32 - 1,
                             lab_share(rank, motel_shown(LARRY) > 0) as f64 / 10.0),
        "Relentless" => format!("Stays on his last target while it lives. Shots at it cost {} AP less{}.",
                                RELENTLESS_SHOT_CUT, match by_rank(&RELENTLESS_HIT_RANK, rank) {
                                    0 => String::new(),
                                    h => format!(", +{h} to hit"),
                                }),
        // Insert #15349 part 2 rule 6 (joke: part 3): data only, the kills and the chance of the next morning.
        "Murderer" => {
            let take = if joke_traits_on() {
                format!("takes each better stat, +{MURDER_JOKE_ALL} to all")
            } else {
                let (n, d) = MURDER_TAKE_RANK[rank as usize - 1];
                format!("takes {n}/{d} of each better stat")
            };
            let lvl = if joke_traits_on() && rank >= MURDER_ANY_LEVEL_RANK { "any level" } else { "his level or lower" };
            format!("Some nights he kills a merc ({lvl}) and {take}. Kills: {}. Tonight: {}%.", murder_kills(),
                    murder_chance(murder_kills()))
        }
        // Insert #15515 part 1 (design #76 c15356).
        "Lazarus" => {
            let n = by_rank(&LAZARUS_SAVES_RANK, rank);
            format!("A mate who drops in his sector lies dying {} turns. First aid saves him. {} save{} a day.{}{}",
                    LAZARUS_TURNS, n, if n == 1 { "" } else { "s" },
                    if rank >= LAZARUS_AID_RANK { " His aid heals more." } else { "" },
                    match by_rank(&LAZARUS_HIT_RANK, rank) { 0 => String::new(), h => format!(" +{h} to hit.") })
        }
        "Evil Eye" => format!("Enemies get -{EVIL_EYE_HIT} to hit him."),
        "Prankster" => format!("1 morning in {PRANK_ODDS} a teammate's first throw lands {PRANK_SHORT} squares short."),
        "Old Hand" => "Lower mercs near him get 1.5 times the level points. Can find mines next to him. Tires \
                       faster.".into(),
        // Insert #15515 part 4 (design #109 c15387): Rank I, II and III.
        "Fix the Unfixable" if rank >= BOSS_TOP_RANK => format!("Repairs the team's gear too, up to {BOSS_TOP}%. \
                                        Kit never wears out. Jams clear at once. Leaves first if pay is short."),
        "Fix the Unfixable" => format!("Repair duty fixes the team's gear too. His kit never wears out.{} Leaves first if \
                                        pay is short.", if rank >= BOSS_UNJAM_RANK { " His jams clear at once." } else { "" }),
        // Insert #15515 part 5 (design #109 c15389): the disarm rules, Never dud, Probation, Rank III ring.
        "Smart Charges" => format!("{} Disarmed charges come back at {}%.{} No duds. Fined if he hurts a mate.",
                                   if rank >= SMART_SAFE_RANK { "Failed disarms never blow." } else {
                                       "Most failed disarms do not blow." },
                                   by_rank(&SMART_SALVAGE, rank),
                                   if rank >= SMART_RING_RANK { " Bigger blasts." } else { "" }),
        // Insert #15515 part 6 (design #109 c15393): lock skill, kit wear, Rank II safe, AP back + buff, pick-up, crates.
        "In and Out" => {
            let hit = by_rank(&IN_OUT_BUFF_HIT, rank);
            format!("Picks locks{} well. A picked lock gives AP back{} more AP{} for {} turns. Fast pick-up. May run {}with \
                     cash.", if rank >= IN_OUT_SAFE_RANK { " and safes" } else { "" },
                    if hit > 0 { "," } else { " and" },
                    if hit > 0 { format!(" and +{hit} to hit") } else { String::new() },
                    by_rank(&IN_OUT_BUFF_TURNS, rank), if rank >= IN_OUT_SAFE_RANK { "" } else { "off " })
        }
        // Insert #15515 part 7 (design #109 c15406): patient cover, Rank II start + bleeding, Rank III, Improving Shot.
        // Insert #15515 part 9 (design #109 c15411): Loyal Pay, Inside Track, Teacher's Pets, Not With My Hands.
        "Brown Noser" => format!("{} rise{} slowly. +{} to hit for each Informer near him, at most +{}. No doctor or \
                                  repair duty.",
                                 if rank >= PETS_RANK { "His pay and Informers' pay" } else { "His pay" },
                                 if rank >= PETS_RANK { "" } else { "s" },
                                 by_rank(&TRACK_HIT, rank), by_rank(&TRACK_CAP, rank)),
        // Insert #15515 part 10 (design #109 c15412): Competent.
        "Competent" => format!("+{} to hit for each average team level, -1 for each level 1 mate, at most \
                                +{COMPETENT_CAP}.", rank as i32 + 1),
        // Insert #15515 part 11 (design #109 c15413): hearing bonus, Master of None.
        "Big Ears" => format!("Hears noises from farther away (hearing +{}). His stats stop growing at {NONE_TOP}.",
                              by_rank(&BIG_EARS, rank)),
        // Insert #15515 part 8 (design #109 c15408): Watch and Learn.
        "Eager Student" => format!("Learns {}a day of training from a better mate on duty. +{} to hit a mate's \
                                    target. Rest days undo her progress.",
                                   if rank >= WATCH_FULL_RANK { "" } else { "half " },
                                   by_rank(&FOLLOW_HIT, rank)),
        "Triage" => format!("{} -{} to be hit.{} Shot practice x2. Won't leave the hurt.",
                            if rank >= TRIAGE_EXTRA_RANK { "He and his patient get" } else { "His patient gets" },
                            -(TRIAGE_COVER + if rank >= TRIAGE_EXTRA_RANK { TRIAGE_EXTRA } else { 0 }),
                            if rank >= TRIAGE_FAST_RANK { format!(" First aid starts for {TRIAGE_START_AP} AP, stops \
                                                                  bleeding.") } else { String::new() }),
        "Sibling Rivalry" => {
            let [(a, x), (b, y), (c, z)] = SIBLING_STEPS;
            format!("+{x}, +{y} or +{z} to hit when {a}, {b} or {c} kills behind a sibling. No quarrels.")
        }
        // Insert #17197 part 4: what each kid gets, the rivalry that goes on, the downside.
        "Roach Motel" => format!("Larry +{} AP, Sparky repairs x{}, {} +{MOTEL_HIT} to hit after a sibling shot. \
                                  Rivalry too. If one dies: {GRIEF_HIT} to hit.", by_rank(&MOTEL_AP, rank),
                                 by_rank(&MOTEL_REPAIR, rank) as f64 / MOTEL_REPAIR_DEN as f64,
                                 if rank >= MOTEL_ALL_RANK { "all" } else { "Gary" }),
        "Papa Roach" => format!("+{PAPA_HIT} to hit for each of his kids near him (Gary, Larry, Sparky). All three: \
                                 +{PAPA_AP} AP."),
        "Roachburn Blood" => "Gains levels twice as fast. Each level adds marksmanship, agility, dexterity, \
                              health. Pay rises fast.".into(),
        "Over-Enthusiastic" => "Stays on his last target while it lives.".into(),
        "Nervous Alone" if rank >= HANDS_RANK => format!("Guns +{HANDS_HIT} to hit, long guns -{HANDS_AP} AP. Turn ends alone: \
                                                         +{} AP, not in a safe sector. Repairs x{}. Picks never wear his kit.",
                                                        ALONE_AP, HANDS_REPAIR.0 as f64 / HANDS_REPAIR.1 as f64),
        "Nervous Alone" if rank >= STEADY_RANK => format!("Turn ends with no merc within {} squares: +{} AP. Off in a safe \
                                                          sector. Repairs {} times as fast.", ALONE_DIST, ALONE_AP,
                                                         HANDS_REPAIR.0 as f64 / HANDS_REPAIR.1 as f64),
        "Nervous Alone" => format!("Alone {} turns (no merc within {} squares): +{} AP a turn, but he tires faster. \
                                    Off in a safe sector.", ALONE_TURNS, ALONE_DIST, ALONE_AP),
        "Nervous" => format!("Gets nervous with no merc within {} squares.", ALONE_DIST),
        // Insert #14868: "Native" is the same name in both lists; the text follows merc_perks.
        "Native" if merc_perks_on() => format!("Knows Metavira: rough ground costs him less AP and tires him less. Heat \
                                                tires him 1/5 as much."),
        "Native" => "Heat tires him 1/5 as much, and he works for free.".into(),
        "Informer" | "Snitch" => "Reports the team's complaints.".into(),
        "Forgetful" | "Forgets" => "Can stop in the middle of a walk; in combat the stop costs AP.".into(),
        // Insert #14780: a state of any merc (not a trait of a profile); the tip shows it while it holds. Insert
        // #14784: the short card; the full rule is in NEW_TRAITS.md.
        "Concussed" => format!("Forgetful for {} days after a head hit.", CONC_DAYS),
        "Cannot Swim" | "Non Swim" => "Takes double damage when he drowns, and swimming tires him five times as fast."
            .into(),
        "Poor Shot" | "Bad Shot" => "His marksmanship improves at 1/5 of the normal rate.".into(),
        "Quits After a Kill" | "Wimpy Conscience" => "Leaves the team the morning after he kills.".into(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod dug_in_tests {
    use super::*;

    /// Insert #14879: the Dug In cost table; the cut needs Turtle, a gun, the mod on, no step this turn and none last
    /// turn; a New turn moves the bits; a sector entry / fight start and an old save count as stepped.
    #[test]
    fn dug_in_rules() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let t: Vec<i32> = (1..=8).map(dug_ap).collect();
        assert_eq!(t, [1, 2, 3, 3, 4, 5, 6, 6]);
        merc_perks_set(true);
        dug_set(&[0; 8]);
        assert!(dug_in(2, TURTLE, 2, false));
        assert!(!dug_in(2, TURTLE, 2, true) && !dug_in(2, TURTLE - 1, 2, false) && !dug_in(8, TURTLE, 2, false));
        dug_step(2);
        assert!(!dug_in(2, TURTLE, 2, false), "step this turn");
        dug_turn_end();
        assert!(!dug_in(2, TURTLE, 2, false), "step last turn");
        dug_turn_end();
        assert!(dug_in(2, TURTLE, 2, false), "one full turn with no step");
        dug_arrive();
        assert!(!dug_in(2, TURTLE, 2, false), "sector entry");
        dug_turn_end();
        assert!(dug_in(2, TURTLE, 2, false));
        // Insert #14891 Rank III (Turtle's start level 2, level 4): only "no step this turn"; Rank II (level 3): both
        let mut edt = vec![0u8; 64 * 0x5A];
        edt[TURTLE as usize * 0x5A + 0x44] = 2;
        start_levels_set(&edt);
        dug_set(&[DUG_STEP_LAST; 8]);
        let (r2, r3) = (dug_in(2, TURTLE, 3, false), dug_in(2, TURTLE, 4, false));
        dug_step(2);
        let r3_now = dug_in(2, TURTLE, 4, false);
        start_levels_set(&[]);
        assert_eq!((r2, r3, r3_now), (false, true, false), "Rank III ignores the last-turn step only");
        assert_eq!([1, 2, 3].map(|r| by_rank(&DUG_HIT_RANK, r)), [0, 10, 10]);
        dug_set(&[]);
        assert_eq!(dug_bytes(), [3; 8]);
        dug_set(&[0; 8]);
        merc_perks_set(false);
        assert!(!dug_in(2, TURTLE, 2, false), "mod off");
        dug_step(3);
        dug_turn_end();
        assert_eq!(dug_bytes(), [0; 8], "mod off: no change");
        dug_set(&[]);
    }

    /// The maintainer 2026-12-04: Dug In Rank II and up with helmet and body armour on: absorb + 5 % rounded up; Rank I, not
    /// Dug In, not full, another merc, an absorb of 0 or the mod off: unchanged.
    #[test]
    fn dug_armour_rule() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        merc_perks_set(true);
        let mut edt = vec![0u8; 64 * 0x5A];
        edt[TURTLE as usize * 0x5A + 0x44] = 2;
        start_levels_set(&edt);
        dug_set(&[0; 8]);
        let got = [dug_armour(20, 1, TURTLE, 3, true), dug_armour(10, 1, TURTLE, 4, true), dug_armour(40, 1, TURTLE, 3, true),
                   dug_armour(20, 1, TURTLE, 2, true), dug_armour(20, 1, TURTLE, 3, false), dug_armour(20, 1, TURTLE - 1, 3, true),
                   dug_armour(0, 1, TURTLE, 3, true), dug_armour(20, 8, TURTLE, 3, true)];
        assert_eq!(got, [21, 11, 42, 20, 20, 20, 0, 20]);
        dug_step(1);
        assert_eq!(dug_armour(20, 1, TURTLE, 3, true), 20, "walked this turn: not Dug In");
        merc_perks_set(false);
        dug_set(&[0; 8]);
        assert_eq!(dug_armour(20, 1, TURTLE, 3, true), 20, "mod off");
        start_levels_set(&[]);
        dug_set(&[]);
        found_clear();
    }
}

#[cfg(test)]
mod native_tests {
    use super::*;

    /// Insert #14868: the rough ground table, the tire cut, who is a guide, and both card texts.
    #[test]
    fn native_rules_and_card() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let cut: Vec<i32> = (0..=8).map(native_extra).collect();
        assert_eq!(cut, [0, 1, 2, 3, 3, 4, 4, 5, 5]);
        assert_eq!((native_tire(2, 20), native_tire(3, 10), native_tire(8, 75), native_tire(4, 1)), (20, 7, 56, 0));
        merc_perks_set(false);
        assert!(!native_guide(7, 60));
        let off_card = trait_card("Native");
        merc_perks_set(true);
        let who: Vec<bool> = [(7, 60), (7, 63), (7, 59), (7, 64), (7, 67), (0, 61), (7, 32)]
            .iter().map(|&(p, f)| native_guide(p, f)).collect();
        let on_card = trait_card("Native");
        merc_perks_set(false);
        assert_eq!(who, [true, true, false, false, false, false, false]);
        assert_eq!(off_card, "Heat tires him 1/5 as much, and he works for free.");
        assert!(on_card.starts_with("Knows Metavira: rough ground costs him less AP") && on_card.ends_with("1/5 as much."));
    }
}

#[cfg(test)]
mod lone_wolf_tests {
    use super::*;

    /// 8 merc records, all able to act, record k at column `cols[k]` of row 10 (None = out of play).
    fn team(cols: [Option<i32>; 8], p0: u8) -> Vec<u8> {
        let mut s = vec![0u8; 8 * 0x200];
        for (k, c) in cols.iter().enumerate() {
            let r = k * 0x200;
            s[r + 0x17A] = k as u8;
            if let Some(c) = c {
                s[r + 0x182] = 1;
                s[r + 0x183] = 50;
                s[r + 0x138] = 1;
                s[r + 0x114..r + 0x116].copy_from_slice(&((10 * 56 + c) as i16).to_le_bytes());
            }
        }
        s[0x179] = p0;
        s
    }

    /// Bands: nearest merc 6+ squares = alone (+10, quiet), 3..5 = no change, 0..2 = crowded (-5); a merc below 15
    /// health does not count; Lynx too; another profile and the mod off = 0. Wolf and Lynx side by side: both crowded.
    #[test]
    fn lone_wolf_bands() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let far = |d: i32| { let mut c = [None; 8]; c[0] = Some(10); c[1] = Some(10 + d); c };
        merc_perks_set(true);
        let hit = |d: i32, p: u8| lone_wolf_hit(&team(far(d), p), 0);
        let got: Vec<i32> = [6, 5, 3, 2, 1].iter().map(|&d| hit(d, WOLF)).collect();
        let quiet: Vec<bool> = [6, 5].iter().map(|&d| lone_wolf_quiet(&team(far(d), WOLF), 0)).collect();
        let mut hurt = team(far(1), LYNX);
        hurt[0x200 + 0x183] = 14;
        let (lynx_hurt, other) = (lone_wolf_hit(&hurt, 0), hit(6, 50));
        let mut pair = team(far(1), WOLF);
        pair[0x200 + 0x179] = LYNX;
        let both = (lone_wolf_hit(&pair, 0), lone_wolf_hit(&pair, 1));
        merc_perks_set(false);
        let off = (hit(6, WOLF), lone_wolf_quiet(&team(far(6), WOLF), 0));
        assert_eq!(got, vec![LONE_HIT, 0, 0, -CROWD_HIT, -CROWD_HIT]);
        assert_eq!(quiet, vec![true, false]);
        assert_eq!((lynx_hurt, other, both, off), (LONE_HIT, 0, (-CROWD_HIT, -CROWD_HIT), (0, false)));
        assert_eq!(mod_trait(WOLF), Some(("Lone Wolf", false)));
        assert_eq!(mod_trait(LYNX), Some(("Lone Wolf", false)));
    }

    /// Insert #14910 Part B edges: a merc 1 square away who is dead (in play 0), out of the sector or below 15 health
    /// does not count, so Wolf is alone (+ hit, quiet) and a nervous merc counts an alone turn end; an owner who cannot
    /// act himself reads as alone (no merc near him counts), which no shot or step of his can use.
    #[test]
    fn owner_and_neighbour_out_of_action() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let near = { let mut c = [None; 8]; c[0] = Some(10); c[1] = Some(11); c };
        merc_perks_set(true);
        let mut got = vec![];
        for (off, v) in [(0x138, 0u8), (0x182, 0), (0x183, 14), (0x183, 15)] {
            let mut t = team(near, WOLF);
            t[0x200 + off] = v;
            t[0x19C] = 4; // Wolf is nervous too here: one record for both rules
            alone_set(&[]);
            alone_turn_end(&t, false);
            got.push((lone_wolf_hit(&t, 0), lone_wolf_quiet(&t, 0), alone_now(&t, 0), alone_turns(0)));
        }
        let mut me = team(near, WOLF);
        me[0x183] = 10;
        let owner_down = lone_wolf_hit(&me, 0);
        alone_set(&[]);
        merc_perks_set(false);
        let alone = (LONE_HIT, true, true, 1);
        assert_eq!(got, vec![alone, alone, alone, (-CROWD_HIT, false, false, 0)]);
        assert_eq!(owner_down, LONE_HIT);
    }

    #[test]
    fn lone_wolf_guards_and_found_mark() {
        // Mutants 2026-11-29: the record of slot 1 (not 0), slot 8, a short record slice and the FOUND_MOD mark.
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let far = |d: i32| { let mut c = [None; 8]; c[0] = Some(10); c[1] = Some(10 + d); c };
        merc_perks_set(true);
        let mut t = team(far(6), 50);
        t[0x200 + 0x179] = WOLF;
        found_clear();
        let second = (lone_wolf_hit(&t, 1), lone_wolf_quiet(&t, 1), found(WOLF) & FOUND_MOD);
        let w = team(far(6), WOLF);
        let slot8 = (lone_wolf(8, WOLF), lone_wolf_hit(&w, 8), lone_wolf_quiet(&w, 8));
        let short = (lone_wolf_hit(&w[..8 * 0x200 - 1], 0), lone_wolf_quiet(&w[..8 * 0x200 - 1], 0));
        found_clear();
        let between = lone_wolf_hit(&team(far(4), WOLF), 0);
        let found_between = found(WOLF) & FOUND_MOD;
        let alone = lone_wolf_hit(&w, 0);
        let found_alone = found(WOLF) & FOUND_MOD;
        found_clear();
        merc_perks_set(false);
        assert_eq!(second, (LONE_HIT, true, FOUND_MOD));
        assert_eq!(slot8, (false, 0, false));
        assert_eq!(short, (0, false));
        assert_eq!((between, found_between), (0, 0));
        assert_eq!((alone, found_alone), (LONE_HIT, FOUND_MOD));
    }
}

#[cfg(test)]
mod trait_name_tests {
    use super::*;

    #[test]
    fn trait_lines() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        family_set(&[]); // no dose note of another test: the rank gives the dose
        // Insert #14622: mod off = guide names, no mod trait; mod on = mod names + mod traits
        merc_perks_set(false);
        let names_off = (trait_names(TURTLE, 5), trait_names(BIFF, 8), trait_names(35, 4), trait_names(TEX, 0));
        merc_perks_set(true);
        let names_on = (trait_names(TURTLE, 5), trait_names(BIFF, 8), trait_names(35, 4), trait_names(14, 0));
        merc_perks_set(false);
        assert_eq!(names_off, (vec!["Non Swim"], vec!["Wimpy Conscience"], vec!["Nervous"], vec![]));
        assert_eq!(names_on, (vec!["Bastion", "Cannot Swim"], vec!["Pacifist"], vec!["Nervous Alone"], vec![]));
        perk_display_set(0);
        let off = trait_line(TURTLE, 5);
        merc_perks_set(true);
        let on = (trait_line(TURTLE, 5), trait_line(TEX, 0), trait_line(14, 0));
        perk_display_set(1);
        found_clear();
        let find = trait_line(TEX, 0);
        let turtle0 = trait_line(TURTLE, 5);
        super::find(TEX, FOUND_MOD);
        found_quote(TURTLE, 5, 10);
        found_quote(TURTLE, 5, 13);
        let found1 = (trait_line(TEX, 0), trait_line(TURTLE, 5));
        found_quote(LARRY, 2, LAB_LINE_BONUS as i32);
        let larry = trait_line(LARRY, 2);
        found_clear();
        perk_display_set(2);
        let hide = trait_line(TEX, 0);
        perk_display_set(0);
        merc_perks_set(false);
        assert_eq!(off, Some("Trait: Non Swim".into()));
        assert_eq!(on, (Some("Traits: Bastion, Cannot Swim".into()), Some("Trait: Quick Draw".into()), None));
        assert_eq!((find, hide, turtle0), (Some("Trait: ?".into()), None, Some("Trait: ?".into())));
        assert_eq!(found1, (Some("Trait: Quick Draw".into()), Some("Traits: Cannot Swim, ?".into())));
        assert_eq!(larry, Some("Traits: Lab Rat, ?".into()));
        // day 3: dexterity +12 (smoke merc_perks_larry: 54 -> 66); prof = profile record, rec = soldier record
        let (i, a, b) = lab_roll(3).unwrap();
        assert_eq!((i, lab_delta(54, a, b)), (1, 12));
        let mut prof = vec![0u8; 0x5A];
        let mut rec = vec![0u8; 0x200];
        prof[0x42] = 54;
        rec[0x18C] = 54;
        let base = lab_dose_now(4, &rec, &prof);
        rec[0x18C] = 66;
        assert_eq!((base, lab_dose_now(4, &rec, &prof), lab_dose_now(3, &rec, &prof)), (None, Some((1, 12)), None));
        // a malus day: the record below the base by the dose = a negative dose (red on the card)
        let (day, (i, a, _)) = (1..200).find_map(|d| lab_roll(d).filter(|r| !r.2).map(|r| (d, r))).unwrap();
        let (so, po) = LAB_STATS[i];
        prof[po] = 80;
        rec[so] = (80 + lab_delta(80, a, false)) as u8;
        assert_eq!(lab_dose_now(day + 1, &rec, &prof), Some((i, lab_delta(80, a, false))));
        assert!(lab_delta(80, a, false) < 0);
        // every merc trait has a card, mod on and off; the retail card never names the mod
        for on in [false, true] {
            merc_perks_set(on);
            for p in 0..70u8 {
                for per in 0..9u8 {
                    for t in trait_names(p, per) {
                        assert!(!trait_card(t).is_empty(), "{t}");
                        assert!(on || !trait_card(t).contains("mod"), "{t}");
                    }
                }
            }
        }
        merc_perks_set(false);
    }
}

#[cfg(test)]
mod edge_tests {
    use super::*;

    /// 8 soldier records: every merc acts (hp 50, +0x182, +0x138), +0x17A = its slot; merc 0 nervous (+0x19C = 4) at
    /// tile 1000, merc 1 at tile `other`, the rest out of play (+0x138 = 0).
    fn squad(other: i16) -> Vec<u8> {
        let mut s = vec![0u8; 8 * 0x200];
        for (k, t) in [(0usize, 1000i16), (1, other)] {
            let r = &mut s[k * 0x200..(k + 1) * 0x200];
            r[0x183] = 50;
            r[0x182] = 1;
            r[0x138] = 1;
            r[0x17A] = k as u8;
            r[0x114..0x116].copy_from_slice(&t.to_le_bytes());
        }
        s[0x19C] = 4;
        s
    }

    /// Mutant hardening (2026-11-30): Blast Proof's gas rank needs the mod, a team slot (0..7) and Kaboom; Rank II and
    /// up finds the trait (FOUND_MOD), Rank I does not. Rank names: only a ranked trait gets II / III; Speck's names
    /// only for "Nervous Alone".
    #[test]
    fn gas_rank_slots_and_rank_names() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        merc_perks_set(true);
        let mut edt = vec![0u8; (KABOOM as usize + 1) * 0x5A];
        edt[KABOOM as usize * 0x5A + 0x44] = 3;
        start_levels_set(&edt);
        let (low, high) = ((1..=10u8).find(|&l| rank_of(KABOOM, l) == 1), (1..=10u8).find(|&l| rank_of(KABOOM, l) >= 2));
        let (low, high) = (low.expect("no rank I level"), high.expect("no rank II level"));
        found_clear();
        assert_eq!(gas_rank(7, KABOOM, low), 1);
        assert_eq!(found(KABOOM) & FOUND_MOD, 0, "Rank I finds nothing");
        assert_eq!(gas_rank(7, KABOOM, high), rank_of(KABOOM, high));
        assert_ne!(found(KABOOM) & FOUND_MOD, 0, "Rank II finds the trait");
        found_clear();
        assert_eq!((gas_rank(8, KABOOM, high), gas_rank(0, KABOOM + 1, high)), (1, 1), "slot 8 / another merc");
        assert_eq!(found(KABOOM), 0);
        merc_perks_set(false);
        assert_eq!(gas_rank(0, KABOOM, high), 1);
        found_clear();
        start_levels_set(&[]);
        assert_eq!((rank_label("Bastion", 2), rank_label("Bastion", 3), rank_label("Bastion", 1)),
                   ("Bastion II".to_string(), "Bastion III".to_string(), "Bastion".to_string()));
        assert_eq!((rank_label("Native", 3), rank_label("Nervous Alone", 1)), ("Native".to_string(), "Nervous Alone".to_string()));
        assert_eq!((rank_label("Nervous Alone", STEADY_RANK), rank_label("Nervous Alone", HANDS_RANK)),
                   ("Steady Alone".to_string(), "Steady Hands".to_string()));
    }

    /// Insert #14910 Part B (audit gap 1): with `merc_perks` off every rule of every trait owner gives the 1.13b value
    /// (no AP, hit, damage, rank, item or name change), at each level and in each case that turns the rule on.
    #[test]
    fn mod_off_every_rule_is_1_13b() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let was = merc_perks_on();
        merc_perks_set(false);
        found_clear();
        for p in [RAFFI, TURTLE, TEX, BIFF, KABOOM, WINK, LARRY, IT, WOLF, LYNX, 60, 63, 0, 5, GARY, SAM, BOSS, SMOKE, JIMMY, DOC, BETH, BUD, VICKI, EARS] {
            for level in [1u8, 2, 5, 10] {
                assert_eq!(rank_of(p, level), 1, "rank {} {}", p, level);
                assert_eq!(gas_rank(0, p, level), 1);
                assert!(!dug_in(0, p, level, false));
            }
            for armour in [0, 20, 100] {
                assert_eq!(bastion_ap(p, true, armour), 0);
            }
            assert!(!knife_surgeon(0, p, 0x0F) && !knife_surgeon(0, p, 0x10));
            assert!(!hard_to_drop(0, p, true) && !fist_hand(0, p, 0, true));
            assert_eq!(blast_proof(0, p, 30), 30);
            assert!(!pacifist(0, p) && !pitcher(0, p) && !lone_wolf(0, p));
            assert!(!quick_draw(0, p, 1, -1, 5) && !quick_draw(0, p, 7, 3, 5));
            assert!(!native_guide(7, p));
            assert_eq!(concussion_days(p, 3), None);
            // Insert #15515 part 1: no Lazarus save, timer, point scale or hit change; no Evil Eye.
            assert!(!lazarus_save(1, p, Some(9), 3) && lazarus_dying(p) == 0 && lazarus_bleed(p).is_none());
            assert_eq!((lazarus_aid_scale(0, p, 9), needle_hit(0, p, 9, None), needle_hit(0x28, 3, 1, Some((0, p)))),
                       ((1, 1), 0, 0));
            assert_eq!((roach_points(0, p, 3), roach_train(p, 8), roach_salary(p)), (3, 0, 1.5));
            // Insert #15515 parts 3 + 4: no Old Hand rule, no Boss team repair.
            assert_eq!((sam_breath(p, 10), mentor_points(0, p, 1, Some(9), 4), trap_sense_chance(p, 91, false)), (10, 4, None));
            assert!(!team_repair(p) && !boss_unjam(p, 9));
            // Insert #15515 part 5: no Smart Charges rule, no Probation fine.
            probation_reset();
            assert!(!smart_cancel(p, 9, 70, 69) && smart_salvage(p, 9).is_none() && !never_dud(p) && smart_ring(p, 9) == 0);
            assert!(in_out_skill(p, 3, 92, 73, false).is_none() && in_out_skill(p, 3, 92, 73, true).is_none() && !in_out_no_wear(p));
            assert!(in_out_pickup_ap(p, 4) == 4 && in_out_crate(p, 4, 66) == 66);
            assert_eq!(honest_greed(p, 3), 3);
            // Insert #15515 part 7: no Triage rule.
            assert!(!triage_bandages(p, 5, 0x49, 0xF) && !triage_stops_bleed(p, 9));
            assert_eq!((triage_start_ap(p, 9), improving_shot(p, 3)), (5, 3));
            let lb = |profile, bleeding| SectorMerc { profile, hp: 50, bleeding, kit: true };
            assert_eq!(left_behind(&[lb(p, false), lb(JIMMY, true)]), None);
            // Insert #15515 part 9: no Brown Noser rule.
            assert_eq!((level_rise(p, INFORMER, Some(9)), inside_track(p, 9, 4), no_hands(p)), (1.5, 0, false));
            assert_eq!((competent(p, 3, &[3, 3]), competent(p, 9, &[1, 1, 1])), (0, 0));
            assert_eq!((big_ears(p, 1), big_ears(p, 9), none_top(p, 74), none_top(p, 79)), (0, 0, None, None));
            // Insert #15515 part 8: no Eager Student rule.
            assert_eq!(watch_learn(p, 9, 44, Some(90), 12), 0);
            let mut r = [50i16; 9];
            assert!(!benched(p, BENCH_DUTY, &mut r) && r == [50; 9]);
            follow_mark(1, JIMMY, 0x28);
            assert_eq!(follow_hit(p, 9, 0x28), 0);
            assert_eq!(probation_fine(p, 0, 1, 560), None);
            assert_eq!(joke_trait(p), None);
            assert_eq!(mod_trait(p).is_some() && trait_names(p, 0).contains(&mod_trait(p).unwrap().0), false, "name {}", p);
        }
        for t in [BALL, WORN_BALL, SPIKED_BALL] {
            assert!(!is_ball(t));
            assert_eq!(pitch_damage_of(t, 80), pitch_damage(80), "no ball extra (the base is gated by pitcher)");
            assert_eq!(ball_swap(t, 1, 3), t);
        }
        assert_eq!(item_type_count(), RETAIL_ITEM_TYPES);
        assert_eq!(relentless_shot_ap(9, 3, Some(40), 40), 9);
        assert!(!alone_now(&squad(1001 + ALONE_DIST as i16), 0));
        assert_eq!(lab_line_take(0), None);
        assert!((0..8u8).all(|k| retail_name(k) == RETAIL_TRAITS.get(k as usize).copied().unwrap_or("")));
        assert_eq!(found(RAFFI) | found(KABOOM) | found(IT), 0, "mod off: no trait is found");
        merc_perks_set(was);
    }

    #[test]
    fn edges_of_the_mod_rules() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        merc_perks_set(true);
        found_clear();
        // Nervous alone: a merc ALONE_DIST squares away is still near; one more square = alone. Slot 8+ never.
        let alone = (alone_now(&squad(1000 + ALONE_DIST as i16), 0), alone_now(&squad(1001 + ALONE_DIST as i16), 0),
                     alone_now(&squad(1001 + ALONE_DIST as i16)[..7 * 0x200], 0), alone_now(&squad(1006), 8));
        let not_nervous = {
            let mut s = squad(1006);
            s[0x19C] = 3;
            alone_now(&s, 0)
        };
        // Bastion: worn armour 1 AP, + armour x 8 / 95; nothing worn and armour 0 = 0 AP and no FOUND bit.
        let b0 = (bastion_ap(TURTLE, false, 0), found(TURTLE));
        let b1 = (bastion_ap(TURTLE, true, 0), found(TURTLE));
        let b2 = (bastion_ap(TURTLE, false, 95), bastion_ap(TURTLE, true, 190), bastion_ap(RAFFI, true, 95));
        // Knife Surgeon: knife types 0x0F..0x10 only, mercs only; AP x 3 / 4 rounded up, at least 1.
        let ks = (knife_surgeon(7, RAFFI, 0x0F), knife_surgeon(8, RAFFI, 0x0F), knife_surgeon(0, RAFFI, 0x11));
        let kap = (knife_ap(8), knife_ap(5), knife_ap(1), knife_ap(0));
        // Body Slam fist: It with an empty hand, mercs only; `found` sets the FOUND bit.
        found_clear();
        let f0 = (fist_hand(7, IT, 0, false), found(IT), fist_hand(8, IT, 0, true), found(IT));
        let f1 = (fist_hand(0, IT, 3, true), found(IT), fist_hand(0, IT, 0, true), found(IT));
        let pit = (pitcher(7, WINK), pitcher(8, WINK), quick_draw(7, TEX, 1, -1, 5), quick_draw(8, TEX, 1, -1, 5));
        // FOUND bits: a side file only brings the two trait bits; Larry's dose lines; retail quotes per personality.
        found_clear();
        found_merge(&[0xFF, FOUND_MOD, 0]);
        let merged = (found(0), found(1), found(2));
        found_clear();
        found_quote(LARRY, 0, LAB_LINE_MALUS as i32);
        found_quote(TEX, 4, 4);
        found_quote(TURTLE, 4, 5);
        let quotes = (found(LARRY), found(TEX), found(TURTLE));
        found_clear();
        alone_set(&[1, 2, 9]);
        let counts = alone_bytes();
        found_clear();
        merc_perks_set(false);
        let off = (found_bytes().iter().all(|&b| b == 0), lock_rule_mod() == crate::fanfix::extra_on(10));
        ja1_merc_perks_set(1);
        let c_on = merc_perks_on();
        ja1_merc_perks_set(0);
        assert_eq!(alone, (false, true, false, false));
        assert!(!not_nervous);
        assert_eq!((b0, b1, b2), ((0, 0), (1, FOUND_MOD), (8, 12, 0))); // Insert #14879 curve: armour 190 -> 1 + isqrt(128)
        assert_eq!((ks, kap), ((true, false, false), (6, 4, 1, 1)));
        assert_eq!((f0, f1), ((true, 0, false, 0), (false, 0, true, FOUND_MOD)));
        assert_eq!(pit, (true, false, true, false));
        assert_eq!(merged, (FOUND_MOD | FOUND_RETAIL, FOUND_MOD, 0));
        assert_eq!(quotes, (FOUND_MOD, FOUND_RETAIL, 0));
        assert_eq!(counts, [1, 2, ALONE_TURNS, 0, 0, 0, 0, 0]);
        assert_eq!(off, (true, true));
        assert!(c_on && !merc_perks_on());
        assert_eq!(alone_tire(10), 15);
        // names: the guide's short forms, the 8 mod traits, a card text
        assert_eq!((short_name("Over-Enthusiastic"), short_name("Wimpy Conscience"), short_name("Bastion")),
                   ("OverEnth", "WimpCon", "Bastion"));
        let mods: Vec<_> = [RAFFI, TURTLE, TEX, BIFF, KABOOM, WINK, LARRY, IT, 14].iter().map(|&p| mod_trait(p)).collect();
        assert_eq!(mods, vec![Some(("Knife Surgeon", false)), Some(("Bastion", false)), Some(("Quick Draw", false)),
                              Some(("Pacifist", true)), Some(("Blast Proof", false)), Some(("Pitcher", false)),
                              Some(("Lab Rat", false)), Some(("Body Slam", false)), None]);
        assert_eq!(trait_card("Nervous"), format!("Gets nervous with no merc within {} squares.", ALONE_DIST));
        assert_eq!(found_bytes().len(), FOUND.len());
        merc_perks_set(true);
        // merc 1 nervous and alone (merc 0 far away); a 9th record nervous in slot 8 is not a merc
        let mut s = squad(1006);
        s[0x19C] = 0;
        s[0x200 + 0x19C] = 4;
        let one = alone_now(&s, 1);
        s.resize(9 * 0x200, 0);
        s[8 * 0x200 + 0x19C] = 4;
        let eight = alone_now(&s, 8);
        // a draw with no last target at the tile -1; a dose line number from another merc fires nothing
        let draw = quick_draw(0, TEX, 1, -1, -1);
        found_clear();
        found_quote(TEX, 0, LAB_LINE_BONUS as i32);
        let tex = found(TEX);
        merc_perks_set(false);
        assert_eq!((one, eight, draw, tex), (true, false, true, 0));
        // It's rule with `found`: only It gets the bit
        merc_perks_set(true);
        found_clear();
        let it = (hard_to_drop(0, TEX, true), found(TEX), hard_to_drop(0, IT, false), found(IT), hard_to_drop(8, IT, true));
        merc_perks_set(false);
        assert_eq!(it, (false, 0, true, 0, false));
        // Lab Rat: the dose days 1..30 stay as players saw them (day 3 = smoke merc_perks_larry)
        let doses: Vec<_> = (1..31).filter_map(|d| lab_roll(d).map(|(i, a, b)| (d, i, a, b))).collect();
        assert_eq!(doses, vec![(3, 1, 12, true), (4, 5, 10, true), (9, 2, 8, true), (13, 6, 7, true), (14, 6, 15, true),
                               (20, 0, 6, true), (22, 5, 15, true), (23, 1, 10, true), (24, 6, 15, false),
                               (28, 2, 10, false), (30, 4, 10, false)]);
    }
}

#[cfg(test)]
mod ball_tests {
    use super::*;

    /// Insert #15906 part 3: It's fist hits the head from Rank II (Rank I keeps the 1.13b torso roll) and gets
    /// d x (100 - energy) / 200 more (0 at full breath, + 50 % at none; energy outside 0..100 is clamped).
    #[test]
    fn slam_head_and_wind() {
        assert_eq!([1, 2, 3].map(|r| slam_height(r, 3100)), [3100, PITCH_HEIGHT, PITCH_HEIGHT]);
        assert_eq!((slam_wind(20, 100), slam_wind(20, 50), slam_wind(20, 0), slam_wind(21, 0), slam_wind(20, -5)),
                   (20, 25, 30, 31, 30));
        assert_eq!((SLAM_HEAD_RANK, SLAM_WIND_DIV), (2, 200));
    }

    /// Insert #15906 parts 1 + 2 edges (mutant run 2026-12-05): the Raffi rules hold for merc slots 0..7 only (slot 8
    /// = not a merc); the pitch AP rounds up, also at an AP that is a multiple of 4 (8 -> 6, 12 -> 9); Rank I and
    /// another item keep the 1.13b AP; the result is at least 1.
    #[test]
    fn surgeon_slots_and_pitch_rounding() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        merc_perks_set(true);
        let got = (bare_surgeon(7, RAFFI, false), bare_surgeon(8, RAFFI, false), swim_surgeon(7, RAFFI, 0),
                   swim_surgeon(8, RAFFI, 0));
        merc_perks_set(false);
        found_clear();
        assert_eq!(got, (true, false, true, false));
        assert_eq!([8, 9, 11, 12, 1].map(|a| pitch_ap(ROCK, 2, a)), [6, 6, 8, 8, 1]);
        assert_eq!((pitch_ap(BALL, 3, 8), pitch_ap(ROCK, 1, 8), pitch_ap(0x1F, 2, 8)), (4, 6, 8));
    }

    /// Insert #14788 + #14893 part 2: the balls 0x88..0x8A are rocks only with the mod on; the table has 139 rows on,
    /// 136 off; each ball row copies the rock row but byte 4 (its own item number); Wink's baseball / worn baseball do
    /// rock Pitcher damage + BALL_DMG, the spiked one + SPIKED_DMG; a thrown ball lands as itself (mod on) and as the
    /// rock 0x5D (mod off).
    #[test]
    fn baseball_rules() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        merc_perks_set(true);
        let on = (BALLS.map(is_rock), is_rock(ROCK), is_rock(0x87), is_rock(0x8B), item_type_count(), item_types_len());
        let dmg_on = (BALLS.map(|b| pitch_damage_of(b, 75)), pitch_damage_of(ROCK, 75));
        let land_on = (BALLS.map(landed_rock), landed_rock(ROCK), landed_rock(0));
        merc_perks_set(false);
        let off = (BALLS.map(is_rock), is_rock(ROCK), is_rock(0x87), is_rock(0x8B), item_type_count(), item_types_len());
        let dmg_off = BALLS.map(|b| pitch_damage_of(b, 75));
        let land_off = BALLS.map(landed_rock);
        assert_eq!(on, ([true; 3], true, false, false, 139, 139 * 12));
        assert_eq!(off, ([false; 3], true, false, false, 136, 136 * 12));
        assert_eq!(dmg_on, ([7 + BALL_DMG, 7 + BALL_DMG, 7 + SPIKED_DMG], 7));
        assert_eq!((BALL_DMG, SPIKED_DMG), (4, 12));
        assert_eq!([1, 2, 3, 9].map(pitch_reach), [45, 60, 75, 75], "Pitcher reach + 3 / + 4 / + 5 tiles");
        assert_eq!((pitch_ap(ROCK, 2, 10), pitch_ap(BALL, 3, 11), pitch_ap(SPIKED_BALL, 2, 1), pitch_ap(ROCK, 1, 10),
                    pitch_ap(0x18, 3, 10)), (7, 6, 1, 8, 10), "pitch AP x 3 / 4, 2 / 3, 1 / 2 by rank, rock and balls only");
        assert_eq!(dmg_off, [7; 3]);
        assert_eq!(land_on, (BALLS, ROCK, ROCK));
        assert_eq!(land_off, [ROCK; 3]);
        let rock = [0, 0, 0x95, 1, 0x75, 4, 4, 0, 0, 0, 0, 8];
        assert_eq!(ball_row(&rock), [0, 0, 0x95, 1, BALL_PIC, 4, 4, 0, 0, 0, 0, 8]);
        assert_eq!(ball_rows(&rock).map(|r| (r[4], r[2], r[11])), [(0x88, 0x95, 8), (0x89, 0x95, 8), (0x8A, 0x95, 8)]);
        assert_eq!(BALL as usize, RETAIL_ITEM_TYPES, "the ball is the first row past the retail table");
    }

    /// Insert #14893 part 2 item 4: the swap by rank step: I->II 0x88 -> 0x89; I->III 0x88 -> 0x8A; II->III 0x89 ->
    /// 0x8A; a spiked ball, a rock or another item stays; a rank drop or no change: no swap; mod off: no swap.
    #[test]
    fn ball_swap_by_rank() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        merc_perks_set(true);
        let up = [(BALL, 1, 2), (BALL, 1, 3), (WORN_BALL, 2, 3), (WORN_BALL, 1, 2), (SPIKED_BALL, 2, 3), (ROCK, 1, 3),
                  (0, 1, 3)].map(|(t, a, b)| ball_swap(t, a, b));
        let still = [(BALL, 2, 2), (SPIKED_BALL, 3, 2), (WORN_BALL, 3, 1)].map(|(t, a, b)| ball_swap(t, a, b));
        merc_perks_set(false);
        let off = ball_swap(BALL, 1, 3);
        assert_eq!(up, [WORN_BALL, SPIKED_BALL, SPIKED_BALL, WORN_BALL, SPIKED_BALL, ROCK, 0]);
        assert_eq!(still, [BALL, SPIKED_BALL, WORN_BALL]);
        assert_eq!(off, BALL);
    }
}

#[cfg(test)]
mod ball_place_fix_tests {
    use super::*;

    /// Insert #14895 item 4: Wink's ball in the eyes place 3 moves to the second hand (whole entry); hand full + vest
    /// 0x32 = pocket 7; no free place = it stays; another merc or mod off: nothing moves.
    #[test]
    fn old_save_ball_leaves_the_eyes_place() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let make = |prof: u8, hand1: u8, vest: u8, pockets: u8| {
            let mut s = vec![0u8; 8 * 0x200];
            s[0x179] = prof;
            s[36..39].copy_from_slice(&[BALL, 1, 100]);
            s[12] = hand1;
            s[72] = vest;
            (7..12).for_each(|e| s[12 * e] = pockets);
            s
        };
        merc_perks_set(true);
        let mut a = make(WINK, 0, 0x32, 0);
        let mut b = make(WINK, 5, 0x32, 0);
        let mut c = make(WINK, 5, 0, 0);
        let mut d = make(8, 0, 0x32, 0);
        let n = [ball_place_fix(&mut a), ball_place_fix(&mut b), ball_place_fix(&mut c), ball_place_fix(&mut d)];
        merc_perks_set(false);
        let mut e = make(WINK, 0, 0x32, 0);
        let off = ball_place_fix(&mut e);
        assert_eq!((n, off), ([1, 1, 0, 0], 0));
        assert_eq!((&a[12..15], &a[36..39]), (&[BALL, 1, 100][..], &[0u8; 3][..]));
        assert_eq!((b[84], b[36]), (BALL, 0));
        assert_eq!((c[36], d[36], e[36]), (BALL, BALL, BALL));
    }
}

#[cfg(test)]
mod rank_tests {
    use super::*;

    /// Insert #14891: rank by levels gained over the NEWPROF start level (clamped to 3; below start = 1), mod off or
    /// an unknown start level = 1; Quick Draw's hit bonus by rank.
    #[test]
    fn rank_by_levels_gained() {
        let _g = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut edt = vec![0u8; 64 * 0x5A];
        edt[TEX as usize * 0x5A + 0x44] = 1;
        edt[TURTLE as usize * 0x5A + 0x44] = 2;
        start_levels_set(&edt);
        merc_perks_set(true);
        let tex: Vec<u8> = [1, 2, 3, 6, 0].iter().map(|&l| rank_of(TEX, l)).collect();
        let turtle: Vec<u8> = [1, 2, 3, 4, 5].iter().map(|&l| rank_of(TURTLE, l)).collect();
        let unknown = rank_of(70, 5);
        let mut rec = vec![0u8; 0x200];
        rec[0x179] = TEX;
        rec[0x192] = 2;
        let r = rank_rec(&rec);
        merc_perks_set(false);
        let off = rank_of(TEX, 3);
        start_levels_set(&[]);
        assert_eq!(tex, [1, 2, 3, 3, 1]);
        assert_eq!(turtle, [1, 1, 2, 3, 3]);
        assert_eq!((unknown, r, off), (1, 2, 1));
        assert_eq!([draw_hit(1), draw_hit(2), draw_hit(3)], [15, 20, 25]);
        assert_eq!([0, 1, 2, 3, 9].map(|r| by_rank(&PACIFIST_HIT_RANK, r)), [20, 20, 25, 30, 30]);
    }
}

#[cfg(test)]
mod rank_card_tests {
    use super::*;

    /// Insert #14910 Part A item 5 (TEST PASS of Insert #14891): the card of each ranked trait says the numbers of the
    /// rank table the rules use, and those numbers are the ones of docs/mods/new_traits.md "Ranks" (literal here, so a
    /// table change without a doc change goes red). Rank I cards keep the pre-rank numbers.
    #[test]
    fn rank_cards_say_rank_numbers() {
        let rows: [(&str, [&str; 3]); 10] = [
            ("Blast Proof", ["Stun grenades take 1/2 the breath.", "Gas and stun grenades do half.",
                             "Blasts, gas and stun grenades do not affect him."]),
            ("Quick Draw", ["+15 to hit", "+20 to hit", "+25 to hit"]),
            ("Pacifist", ["+20 to hit a healthy", "+25 to hit a healthy", "+30 to hit a healthy"]),
            ("Body Slam", ["like a knife, +15 to hit.", "like a knife at the head, +20 to hit.", "like a knife at the head, +25 to hit."]),
            ("Lone Wolf", ["+10 to hit", "+15 to hit", "+20 to hit"]),
            ("Bastion", ["up to +9. No walk this turn or last: shots cost 1/4 less AP.",
                         "walk this turn or last: shots cost 1/4 less AP, +10 to hit, armor stops more.",
                         "walk this turn: shots cost 1/4 less AP, +10 to hit, armor stops more."]),
            ("Knife Surgeon", ["steps, quiet. Plus a kit: +25% damage.", "steps, quiet, +10 to hit. Plus a kit: +25% damage.",
                               "very quiet, +10 to hit. Plus a kit: +25% damage."]),
            ("Pitcher", ["Throws 3 squares farther, +10 to hit, 2 throws a turn.", "Throws 4 squares farther, +10 to hit, 2 throws a turn.",
                         "Throws 5 squares farther, +10 to hit, 3 throws a turn."]),
            ("Lab Rat", ["up 6 times in 10", "up 7 times in 10", "up 8 times in 10"]),
            ("Relentless", ["cost 1 AP less.", "cost 1 AP less, +5 to hit.", "cost 1 AP less, +10 to hit."]),
        ];
        for (name, want) in rows {
            for r in 1..=3u8 {
                let c = trait_card_rank(name, r);
                assert!(c.contains(want[r as usize - 1]), "{name} rank {r}: {c:?} lacks {:?}", want[r as usize - 1]);
            }
        }
        for (r, ball) in [(1u8, "Baseball: +4 damage"), (2, "Worn ball: +4 damage"),
                          (3, "Spiked ball: +12 damage")] {
            assert!(trait_card_rank("Pitcher", r).contains(ball), "Pitcher rank {r}");
        }
        // The rule tables say the same numbers (the rules read these tables, the unit tests of each rule run them).
        assert_eq!([1, 2, 3].map(draw_hit), [15, 20, 25]);
        assert_eq!(PACIFIST_HIT_RANK, [20, 25, 30]);
        assert_eq!(SLAM_HIT_RANK, [15, 20, 25]);
        assert_eq!(LONE_HIT_RANK, [10, 15, 20]);
        assert_eq!(DUG_HIT_RANK, [0, 10, 10]);
        assert_eq!((KNIFE_HIT_RANK, KNIFE_QUIET_RANK), ([0, 10, 10], [5, 5, 10]));
        assert_eq!([1, 2, 3].map(|r| pitch_reach(r) / 15), [3, 4, 5]);
        assert_eq!((BALL_DMG, SPIKED_DMG), (4, 12));
        assert_eq!(LAB_BONUS_RANK, [60, 70, 80]);
        assert_eq!(RELENTLESS_HIT_RANK, [0, 5, 10]);
        // Speck: the card follows the rename and says the Steady Hands numbers.
        let speck = [1, 2, 3].map(|r| trait_card_rank("Nervous Alone", r));
        assert!(speck[0].contains("Alone 2 turns") && speck[0].contains("tires faster"));
        assert!(!speck[1].contains("tires") && speck[1].contains(&format!("+{ALONE_AP} AP")));
        assert!(speck[..2].iter().all(|t| t.contains("Off in a safe sector")) && speck[2].contains("not in a safe sector"));
        assert!(speck[1].contains("Repairs 1.5 times as fast") && !speck[1].contains("kit"));
        assert!(speck[2].contains("Repairs x1.5") && speck[2].contains("never wear his kit"));
        assert!(speck[2].contains("Guns +10 to hit, long guns -1 AP") && !speck[1].contains("Guns"));
        assert_eq!((HANDS_HIT, HANDS_AP), (10, 1));
        assert_eq!((HANDS_REPAIR, STEADY_RANK, STEADY_TURNS, HANDS_RANK), ((3, 2), 2, 1, 3));
    }
}
