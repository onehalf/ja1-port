//! Mod `micky` (#123, Insert #16297 part 8, Insert #16340 part 4): the rules of the gun dealer, not in 1.13b. He comes to
//! the morning screen every 2 to 4 days with four goods at set prices, and pays 15 % of a price for a thing from the team
//! store. Days and goods come from the campaign seed (guns::campaign), so a reload changes nothing and the game's random
//! numbers are not drawn. His panel, face and voice are the front-end's.
//!
//! A good is a store type (guns::store_type): a retail item type, or a row of ours (guns::UZI_TYPE and up, guns::KIT_ROW).
use crate::guns::{self, campaign, campaign_draw, KIT_ROW, SCOPE, SILENCER, STEEL, STORE_MOD, UZI_TYPE};
use std::sync::Mutex;

/// The extra id of `micky`. Setup tab CAMPAIGN; JA1_MICKY=1 or JA1_EXTRAS=X19.
pub const MICKY: u32 = 19;

/// Is mod `micky` on?
#[inline]
pub fn micky_on() -> bool {
    crate::fanfix::extra_on(MICKY)
}

/// The first day of each price tier: to day 10 up to $1500, to day 20 up to $3000, then all.
pub const TIERS: [i32; 3] = [1, 11, 21];

/// What a good is: the two guns of a visit, an ammo box, or another thing.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Kind {
    Gun,
    Box,
    Gear,
}
use Kind::{Box as Ammo, Gear, Gun};

/// Item row of gun k of guns::GUNS.
const fn new(k: u8) -> u8 {
    UZI_TYPE + k
}

/// Store type, price, tier (index in `TIERS`), kind.
pub const PRICES: [(u8, i32, u8, Kind); 46] = [
    (1, 400, 0, Gun),       // S & W .38
    (new(1), 3500, 2, Gun), // FN FAL
    (2, 700, 0, Gun),       // Colt .45
    (new(3), 900, 0, Gun),  // Winchester 66
    (3, 1000, 0, Gun),      // Beretta 9mm
    (new(8), 1000, 0, Gun), // Sawed-off
    (4, 1200, 0, Gun),      // .357 Magnum
    (8, 1200, 0, Gun),      // Shotgun
    (new(2), 1400, 0, Gun), // Sharps
    (new(4), 1500, 0, Gun), // Python, .38 in it
    (KIT_ROW, 200, 0, Gear),
    (0x49, 100, 0, Gear),   // First Aid Kit
    (0x4B, 400, 0, Gear),   // Tool Kit
    (0x4A, 500, 0, Gear),   // Medical Kit
    (0x23, 300, 0, Gear),   // Helmet
    (0x24, 500, 0, Gear),   // Trt. Helmet
    (0x25, 900, 0, Gear),   // Kevlar Helmet
    (0x26, 1300, 0, Gear),  // Trt. Kevlar Helmet
    (0x32, 200, 0, Gear),   // 2 Pocket Vest
    (0x33, 350, 0, Gear),
    (0x34, 500, 0, Gear),
    (0x35, 700, 0, Gear),
    (0x2D, 800, 0, Gear),   // Kevlar Vest
    (0x2E, 1200, 0, Gear),  // Trt. Kevlar Vest
    (0x36, 60, 0, Ammo),    // .38
    (0x37, 80, 0, Ammo),    // .45
    (0x3B, 80, 0, Ammo),    // .12g
    (0x38, 100, 0, Ammo),   // 9mm
    (0x39, 100, 0, Ammo),   // .357
    (new(0), 2000, 1, Gun), // Uzi
    (new(6), 2200, 1, Gun), // Thompson
    (new(7), 2400, 1, Gun), // MP5
    (9, 2500, 1, Gun),      // Mossberg 590
    (11, 2800, 1, Gun),     // M16
    (new(9), 3000, 1, Gun), // Remington 700
    (SILENCER, 600, 1, Gear),
    (SCOPE, 900, 1, Gear),
    (STEEL, 1200, 1, Gear),
    (0x2F, 2000, 1, Gear),  // Spectra Shield
    (0x30, 2600, 1, Gear),  // Trt. Spectra Shield
    (0x3C, 200, 1, Ammo),   // M14
    (0x3D, 200, 1, Ammo),   // M16
    (new(10), 3400, 2, Gun), // Steyr AUG
    (10, 3600, 2, Gun),     // M14
    (0x31, 3500, 2, Gear),  // Ultra Shield Vest
    // never a good of a visit: he only buys it (the tier is past the last one)
    (new(5), 1500, 3, Gun), // Python, .357 in it
];

/// A Modified gun costs the plain gun + this. He sells none.
pub const MODIFIED: i32 = 1000;
/// He pays this many percent of a price. The condition does not count.
pub const PAYS: i32 = 15;

/// The plain gun of a retail Modified gun.
const fn plain(t: u8) -> Option<u8> {
    match t {
        5 => Some(2),
        6 => Some(3),
        7 => Some(4),
        12 => Some(9),
        13 => Some(10),
        14 => Some(11),
        _ => None,
    }
}

/// The price of store type `t`; None = he does not deal in it.
pub fn price(t: u8) -> Option<i32> {
    let list = |t: u8| PRICES.iter().find(|p| p.0 == t).map(|p| p.1);
    let ours = UZI_TYPE + STORE_MOD..KIT_ROW;
    // the rows of guns::MODS: the guns of guns::GUNS in their order, then the Modified Ithaca
    let base = if ours.contains(&t) { Some(if t + 1 == KIT_ROW { guns::SHOTGUN } else { t - STORE_MOD }) } else { plain(t) };
    match base {
        Some(b) => list(b).map(|p| p + MODIFIED),
        None => list(t),
    }
}

/// What he pays for store type `t` with box type `kind`; None = he does not take it.
pub fn pays(t: u8, kind: u8) -> Option<i32> {
    price_of(t, kind).map(|p| p * PAYS / 100)
}

/// The ammo box of a retail gun type.
pub(crate) fn box_of(gun: u8) -> Option<u8> {
    Some(match gun {
        1 => 0x36,
        2 | 5 => 0x37,
        3 | 6 => 0x38,
        4 | 7 => 0x39,
        8 | 9 | 12 => 0x3B,
        10 | 13 => 0x3C,
        11 | 14 => 0x3D,
        _ => return None,
    })
}

/// Insert #16361 part 5 (mod `ammo_types`): from this day his ammo box is a special one, at twice the price.
pub const SPECIAL_DAY: i32 = TIERS[1];
/// A campaign has at most 24 special boxes: those of the two crates (ammo::CRATE_BOXES) and these of his.
pub const SPECIAL_BOXES: u8 = 24 - crate::ammo::CRATE_BOXES;

/// The price of a thing of store type `t` whose box type is `kind` (0 = normal, and each thing that is no box).
pub fn price_of(t: u8, kind: u8) -> Option<i32> {
    price(t).map(|p| if kind != 0 { 2 * p } else { p })
}

/// Insert #17130 part 5: with `more_guns` too, his ammo boxes go three at a time.
pub const BOXES: u8 = 3;

/// How many of a thing of store type `t` he sells at once.
pub fn amount(t: u8) -> u8 {
    if guns::more_guns_on() && crate::ammo::is_box(t) { BOXES } else { 1 }
}

/// What the player pays for good `t` with box type `kind`: all of `amount`.
pub fn cost(t: u8, kind: u8) -> Option<i32> {
    price_of(t, kind).map(|p| p * amount(t) as i32)
}

/// The type of the ammo box among the goods of `day` (0 = normal, or no box), when he sold `sold` special ones before.
/// Too few special boxes left for one sale = normal ones.
fn box_kind(day: i32, goods: &[u8; 4], sold: u8) -> u8 {
    let Some(&b) = goods.iter().find(|&&t| crate::ammo::is_box(t)) else { return 0 };
    if !crate::ammo::ammo_types_on() || day < SPECIAL_DAY || sold.saturating_add(amount(b)) > SPECIAL_BOXES {
        return 0;
    }
    [crate::ammo::AP, crate::ammo::HP][campaign_draw(campaign(), PLACE + (1 << 16) + 8 * day as u32 + 6, 2) as usize]
}

/// The places of campaign_draw that are his: above those of the maps and the crates.
const PLACE: u32 = 1 << 29;

/// Does he come on the morning of `day` in this campaign? The first visit is on day 3, 4 or 5 (day 1 has no morning), the
/// next ones 2 to 4 days apart.
pub fn comes(day: i32) -> bool {
    let (mut d, mut n) = (1, 0);
    while d < day {
        d += 2 + campaign_draw(campaign(), PLACE + n, 3) as i32;
        n += 1;
    }
    micky_on() && day > 1 && d == day
}

/// The goods of the visit on `day`: two guns, then two other things. The last one is an ammo box in about 1 of 2 visits,
/// and only a box that a gun of the `team` (type, byte +8 of each entry) takes. From day 11 the first gun is none of the
/// first tier. A gun whose switch is off, or a gun kit without `gun_kit`, is no good.
///
/// Insert #17130 part 5, with `more_guns` on: from day 11 the first gun is a gun of ours above the first tier that neither
/// the `team` nor the team `store` (its store types) has; a Modified one counts as its plain gun. When they have each one
/// that is open, the rule above. And the last good is an ammo box in each visit, when one for the team is open.
pub fn goods(day: i32, team: &[(u8, u8)], store: &[u8]) -> [u8; 4] {
    let tier = |t: u8| TIERS.get(t as usize).is_some_and(|&first| day >= first);
    let there = |t: u8| {
        let (base, mark) = guns::from_store(t);
        guns::shown(base, mark) == t
    };
    let draw = |k: u32, n: usize| campaign_draw(campaign(), PLACE + (1 << 16) + 8 * day as u32 + k, n as u32) as usize;
    let boxes: Vec<u8> = team.iter().flat_map(|&(t, b8)| guns::bases(t, b8)).filter_map(box_of).collect();
    let sure = guns::more_guns_on();
    let have = |t: u8| {
        let row = guns::from_store(t);
        let row = guns::plain_row(row.0, row.1);
        team.iter().copied().chain(store.iter().map(|&s| guns::from_store(s))).any(|(i, b8)| guns::plain_row(i, b8) == row)
    };
    let mut out = [0u8; 4];
    for k in 0..out.len() {
        let list = |kind: Kind, low: u8| -> Vec<u8> {
            let fit = |t: u8| kind != Ammo || boxes.contains(&t);
            PRICES.iter().filter(|p| p.3 == kind && p.2 >= low && tier(p.2) && there(p.0) && fit(p.0) && !out.contains(&p.0)).map(|p| p.0).collect()
        };
        let mut v = match k {
            0 => {
                let all = list(Gun, (day >= TIERS[1]) as u8);
                let new: Vec<u8> = all.iter().copied().filter(|&t| sure && day >= TIERS[1] && t >= UZI_TYPE && !have(t)).collect();
                if new.is_empty() { all } else { new }
            }
            1 => list(Gun, 0),
            3 if sure || draw(7, 2) == 0 => list(Ammo, 0),
            _ => vec![],
        };
        if v.is_empty() {
            v = list(Gear, 0);
        }
        out[k] = v[draw(k as u32, v.len())];
    }
    out
}

/// The store record (type, count, condition) of a new thing of store type `t`: a full gun in condition 100, as a merc
/// brings it (join.rs). A special ammo box has its type `kind` there. `item_types` = g_itemTable.
pub fn fresh(t: u8, kind: u8, item_types: &[u8]) -> [u8; 3] {
    let e = 12 * guns::from_store(t).0 as usize;
    [t, if item_types[e + 6] == 1 { item_types[e + 5] } else { 1 }, if kind != 0 { kind } else { 100 }]
}

/// The visit of a day: what is left of its goods (0 = sold). It is made once, so a gun that the player buys or sells does
/// not change the ammo box, and it goes with the save (gunsave.rs), so a reload does not fill the stock again.
#[derive(Debug, PartialEq, Clone, Copy, Default)]
pub struct Visit {
    pub day: u16,
    pub goods: [u8; 4],
    /// The type of his ammo box (ammo::AP, ammo::HP, 0 = normal), and the special boxes that he sold in this campaign.
    pub kind: u8,
    pub sold: u8,
}

impl Visit {
    /// The box type of good `k`: 0 for each other thing, and with `ammo_types` off.
    pub fn kind_of(&self, k: usize) -> u8 {
        self.goods.get(k).map_or(0, |&t| crate::ammo::kind(t, self.kind))
    }
}
static VISIT: Mutex<Option<Visit>> = Mutex::new(None);

fn lock() -> std::sync::MutexGuard<'static, Option<Visit>> {
    VISIT.lock().unwrap_or_else(|e| e.into_inner())
}

/// The visit as it stands, for the save and for a copy of the world.
pub fn visit() -> Option<Visit> {
    *lock()
}
/// The visit of a loaded game (None = a new game, or a save with no visit).
pub fn visit_set(v: Option<Visit>) {
    *lock() = v;
}

/// The visit of the morning of `day`: the one that stands when it is of this day, else a new one. None = he does not come.
pub fn open(day: i32, team: &[(u8, u8)], store: &[u8]) -> Option<Visit> {
    if !comes(day) {
        return None;
    }
    let mut v = lock();
    if v.is_none_or(|v| v.day as i32 != day) {
        let (goods, sold) = (goods(day, team, store), v.map_or(0, |v| v.sold));
        *v = Some(Visit { day: day as u16, goods, kind: box_kind(day, &goods, sold), sold });
    }
    *v
}

/// The player buys good `k` of the visit with `balance` dollars: its store type, its box type and what it costs (all of
/// `amount`), and the place is empty. None = nothing there, or too little money; then nothing changes.
pub fn buy(k: usize, balance: i32) -> Option<(u8, u8, i32)> {
    let mut v = lock();
    let v = v.as_mut()?;
    let kind = v.kind_of(k);
    let g = v.goods.get_mut(k).filter(|t| **t != 0)?;
    let p = cost(*g, kind).filter(|&p| p <= balance)?;
    let t = std::mem::take(g);
    v.sold = v.sold.saturating_add(if kind != 0 { amount(t) } else { 0 });
    Some((t, kind, p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guns::{ATTACHMENTS, BURST, GUNS, GUN_KIT, GUN_ROLES, MODS, MORE_GUNS};
    use std::collections::BTreeSet;

    const ALL: [u32; 6] = [GUN_ROLES, BURST, MORE_GUNS, ATTACHMENTS, GUN_KIT, MICKY];
    const TEAM: [(u8, u8); 3] = [(1, 0), (10, 0), (15, 0)];

    fn with(f: impl FnOnce(&dyn Fn(&[u32]))) {
        let _g = crate::perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old = (crate::fanfix::extra_mask(), campaign(), visit());
        f(&|x| {
            crate::fanfix::extra_set(x.iter().fold(0, |m, x| m | 1 << (x - 1)));
        });
        crate::fanfix::extra_set(old.0);
        guns::campaign_set(old.1);
        visit_set(old.2);
    }

    /// The price table of Insert #16297, by the names that the guns have, and what he pays.
    #[test]
    fn prices() {
        assert_eq!(crate::fanfix::EXTRA_KEYS[MICKY as usize - 1], "micky");
        let want = [("Uzi 9mm", 2000), ("FN FAL", 3500), ("Sharps", 1400), ("Winchester 66", 900), ("Python", 1500), ("Python", 1500),
                    ("Thompson", 2200), ("MP5", 2400), ("Sawed-off", 1000), ("Remington 700", 3000), ("Steyr AUG", 3400)];
        for (k, g) in GUNS.iter().enumerate() {
            let t = new(k as u8);
            assert_eq!((g.name, price(t)), (want[k].0, Some(want[k].1)));
            assert_eq!((MODS[k].id, price(t + STORE_MOD)), (g.id, Some(want[k].1 + 1000)), "Modified {}", g.name);
        }
        assert_eq!((MODS[11].base, price(KIT_ROW - 1), price(KIT_ROW)), (8, Some(2200), Some(200)));
        // the retail guns 1..14, then a knife; nothing, a key, an oil can, a camouflage kit
        let retail = [400, 700, 1000, 1200, 1700, 2000, 2200, 1200, 2500, 3600, 2800, 3500, 4600, 3800];
        for (i, p) in retail.into_iter().enumerate() {
            assert_eq!(price(i as u8 + 1), Some(p), "gun {}", i + 1);
        }
        assert!([0, 15, 86, 71, 137, 138, 163, 255].into_iter().all(|t| price(t).is_none() && pays(t, 0).is_none()));
        assert_eq!([1, new(0), 5, 0x36, KIT_ROW, 0x49].map(|t| pays(t, 0)), [60, 300, 255, 9, 30, 15].map(Some));
        // one row per thing, and the tiers keep their top price
        let ids: BTreeSet<u8> = PRICES.iter().map(|p| p.0).collect();
        assert_eq!(ids.len(), PRICES.len());
        assert_eq!([0, 1, 2].map(|t| PRICES.iter().filter(|p| p.2 == t).map(|p| p.1).max().unwrap()), [1500, 3000, 3600]);
    }

    /// His days: 2 to 4 apart, the same for one seed, others for another. Switch off: never.
    #[test]
    fn days() {
        with(|on| {
            on(&[MICKY]);
            let days = |seed| {
                guns::campaign_set(seed);
                (-3..200).filter(|&d| comes(d)).collect::<Vec<i32>>()
            };
            let (mut gaps, mut first) = (BTreeSet::new(), BTreeSet::new());
            for seed in 1..40 {
                let v = days(seed);
                first.insert(v[0]);
                gaps.extend(v.windows(2).map(|w| w[1] - w[0]));
                assert_eq!(v, days(seed));
            }
            assert_eq!((gaps, first), (BTreeSet::from([2, 3, 4]), BTreeSet::from([3, 4, 5])));
            assert_ne!(days(1), days(2));
            on(&ALL[..5]);
            assert!(days(1).is_empty());
        });
    }

    /// The goods of many visits: four different ones, two guns first, the tier of the day, no Modified gun, an ammo box
    /// only in the last place and only for a gun of the team. Each good of a tier comes up.
    #[test]
    fn goods_of_the_visits() {
        with(|on| {
            on(&ALL);
            let row = |t: u8| PRICES.iter().find(|p| p.0 == t).unwrap();
            for (day, tier) in [(1, 0u8), (10, 0), (11, 1), (20, 1), (21, 2), (60, 2)] {
                let (mut seen, mut boxes) = (BTreeSet::new(), 0);
                for seed in 0..2000 {
                    guns::campaign_set(seed);
                    let g = goods(day, &TEAM, &[]);
                    assert_eq!(g, goods(day, &TEAM, &[]));
                    assert_eq!(BTreeSet::from(g).len(), 4, "{g:?}");
                    let k = g.map(|t| row(t).3);
                    assert!(k[..3] == [Gun, Gun, Gear] && k[3] != Gun, "{g:?}");
                    assert!(g.iter().all(|&t| row(t).2 <= tier) && (day < 11 || row(g[0]).2 > 0), "day {day} {g:?}");
                    boxes += (k[3] == Ammo) as i32;
                    seen.extend(g);
                }
                let want = PRICES.iter().filter(|p| p.2 <= tier && (p.3 != Ammo || [0x36, 0x3C].contains(&p.0))).map(|p| p.0).collect();
                assert_eq!(seen, want, "day {day}");
                assert_eq!(boxes, 2000, "day {day}: a box in each visit");
                // without `more_guns` a box comes in about 1 of 2 visits
                on(&ALL.map(|x| if x == MORE_GUNS { MICKY } else { x }));
                let boxes = (0..2000).filter(|&seed| {
                    guns::campaign_set(seed);
                    row(goods(day, &TEAM, &[])[3]).3 == Ammo
                });
                let n = boxes.count();
                assert!((900..1100).contains(&n), "day {day}: {n} boxes of 2000");
                on(&ALL);
            }
            // the boxes of one gun: the Python takes two, a knife none
            let of = |team: &[(u8, u8)]| {
                let all = (0..500).map(|s| {
                    guns::campaign_set(s);
                    goods(30, team, &[])[3]
                });
                all.filter(|&t| row(t).3 == Ammo).collect::<BTreeSet<u8>>()
            };
            let snake = guns::mark_of(3, false);
            assert_eq!(of(&[(1, snake)]), BTreeSet::from([0x36, 0x39]));
            for (gun, b) in [(1, 0x36), (2, 0x37), (3, 0x38), (4, 0x39), (5, 0x37), (6, 0x38), (7, 0x39), (8, 0x3B), (9, 0x3B), (10, 0x3C), (11, 0x3D), (12, 0x3B), (13, 0x3C), (14, 0x3D)] {
                assert_eq!(of(&[(gun, 0)]), BTreeSet::from([b]), "gun {gun}");
            }
            assert!(of(&[(15, 0)]).is_empty() && of(&[]).is_empty());
            // the switches of the other mods: no new gun and no kit without them
            on(&[MICKY]);
            for s in 0..500 {
                guns::campaign_set(s);
                assert!([5, 15, 25].iter().all(|&d| goods(d, &TEAM, &[]).iter().all(|&t| t < 136)), "seed {s}");
            }
        });
    }

    /// Insert #17130 part 5: from day 11 his first gun is one of ours that neither the team nor its store has. A Modified
    /// gun and one set to burst count; a gun of the first tier, a retail gun and another item do not. All there = the rule
    /// of before, and so is `more_guns` off.
    #[test]
    fn the_first_gun_is_new() {
        with(|on| {
            on(&ALL);
            let first = |day: i32, team: &[(u8, u8)], store: &[u8]| -> BTreeSet<u8> {
                (0..600).map(|s| {
                    guns::campaign_set(s);
                    goods(day, team, store)[0]
                }).collect()
            };
            let set = |k: &[u8]| k.iter().map(|&k| new(k)).collect::<BTreeSet<u8>>();
            let entry = |k: u8, modified: bool, burst: u8| {
                let g = &GUNS[k as usize];
                (g.base, guns::mark_of(g.id, modified) + burst)
            };
            // 0 Uzi, 1 FN FAL, 6 Thompson, 7 MP5, 9 Remington 700, 10 Steyr AUG
            assert_eq!(first(11, &TEAM, &[]), set(&[0, 6, 7, 9]));
            assert_eq!(first(20, &TEAM, &[]), set(&[0, 6, 7, 9]));
            assert_eq!(first(21, &TEAM, &[11, 10, 0x36, KIT_ROW]), set(&[0, 1, 6, 7, 9, 10]));
            // some: a plain gun, one set to burst and a Modified one with the team; a plain and a Modified one in the store
            assert_eq!(first(21, &[entry(0, false, 1), entry(6, true, 0)], &[]), set(&[1, 7, 9, 10]));
            assert_eq!(first(21, &TEAM, &[new(7), new(9) + STORE_MOD]), set(&[0, 1, 6, 10]));
            assert_eq!(first(21, &[entry(0, false, 0), entry(1, false, 0), entry(3, false, 0)], &[new(6), new(7), new(9)]), set(&[10]));
            assert_eq!(first(11, &[entry(0, false, 0), entry(6, false, 0)], &[new(7), new(8)]), set(&[9]));
            // all that are open: the guns above the first tier, as before
            let above = |top: u8| PRICES.iter().filter(|p| p.3 == Gun && (1..=top).contains(&p.2)).map(|p| p.0).collect::<BTreeSet<u8>>();
            assert_eq!(first(11, &TEAM, &[new(0), new(6), new(7), new(9)]), above(1));
            assert_eq!(first(30, &TEAM, &[0, 1, 6, 7, 9, 10].map(new)), above(2));
            // before day 11 each gun of the first tier
            let low = first(10, &TEAM, &[]);
            assert_eq!(low, PRICES.iter().filter(|p| p.3 == Gun && p.2 == 0).map(|p| p.0).collect());
            on(&ALL.map(|x| if x == MORE_GUNS { MICKY } else { x }));
            let retail = first(30, &TEAM, &[]);
            assert!(retail.contains(&9) && retail.contains(&10) && retail.contains(&11), "{retail:?}");
        });
    }

    /// Three boxes at three times the price with `more_guns`, one without; every other thing alone.
    #[test]
    fn boxes_go_three_at_a_time() {
        with(|on| {
            on(&ALL);
            for p in &PRICES {
                let n = if p.3 == Ammo { 3 } else { 1 };
                assert_eq!((amount(p.0), cost(p.0, 0)), (n, Some(p.1 * n as i32)), "{}", p.0);
            }
            assert_eq!((cost(0x36, crate::ammo::AP), price_of(0x36, 0), pays(0x36, 0), cost(0, 0)), (Some(360), Some(60), Some(9), None));
            on(&[MICKY]);
            assert_eq!((amount(0x36), cost(0x36, 0)), (1, Some(60)));
        });
    }

    /// A visit stands for its day: a bought good is gone, also when the team changes; the next visit is full again.
    #[test]
    fn a_visit_keeps_its_stock() {
        with(|on| {
            on(&ALL);
            guns::campaign_set(7);
            visit_set(None);
            let d: Vec<i32> = (1..60).filter(|&d| comes(d)).collect();
            assert_eq!((open(d[0] + 1, &TEAM, &[]), visit(), buy(0, 99_999)), (None, None, None));
            let v = open(d[0], &TEAM, &[]).unwrap();
            assert_eq!((v.day as i32, v.goods), (d[0], goods(d[0], &TEAM, &[])));
            let p = cost(v.goods[1], 0).unwrap();
            assert_eq!((buy(1, p - 1), buy(4, 99_999), visit()), (None, None, Some(v)));
            assert_eq!((buy(1, p), buy(1, 99_999)), (Some((v.goods[1], 0, p)), None));
            let left = [v.goods[0], 0, v.goods[2], v.goods[3]];
            assert_eq!(open(d[0], &[(14, 0)], &[]).unwrap().goods, left);
            assert_eq!(open(d[1], &TEAM, &[]).unwrap().goods, goods(d[1], &TEAM, &[]));
        });
    }

    /// Insert #16361 part 5: from day 11 his box is a special one of either type at twice the price, at most 16 in a campaign
    /// (15 in sales of three); the count goes from visit to visit. Switch off: the box, the price and the goods of before.
    #[test]
    fn special_boxes() {
        for more in [false, true] {
            special_boxes_by(more);
        }
    }

    fn special_boxes_by(more: bool) {
        with(|on| {
            let n = if more { 3u8 } else { 1 };
            let base = ALL.map(|x| if x == MORE_GUNS && !more { MICKY } else { x });
            let all = |ammo: bool| on(&[&base[..], if ammo { &[crate::ammo::AMMO_TYPES] } else { &[] }].concat());
            assert_eq!((SPECIAL_DAY, SPECIAL_BOXES + crate::ammo::CRATE_BOXES), (11, 24));
            let (mut kinds, mut early) = (BTreeSet::new(), 0);
            for seed in 0..60 {
                guns::campaign_set(seed);
                visit_set(None);
                all(true);
                let mut sold = 0u8;
                for d in (1..260).filter(|&d| comes(d)) {
                    all(false);
                    let plain = goods(d, &TEAM, &[]);
                    all(true);
                    let v = open(d, &TEAM, &[]).unwrap();
                    assert_eq!((v.goods, v.sold), (plain, sold));
                    assert!((0..3).all(|k| v.kind_of(k) == 0));
                    let t = v.goods[3];
                    let special = crate::ammo::is_box(t) && d >= 11 && sold + n <= 16;
                    assert_eq!(v.kind != 0, special, "seed {seed} day {d} {v:?}");
                    early += (d < 11 && crate::ammo::is_box(t)) as i32;
                    kinds.insert(v.kind);
                    let p = cost(t, 0).unwrap() * if special { 2 } else { 1 };
                    if special {
                        // too little money by one dollar; with the switch off the same box is a normal one
                        assert_eq!((buy(3, p - 1), visit()), (None, Some(v)));
                        all(false);
                        assert_eq!((v.kind_of(3), buy(3, p / 2), visit().unwrap().sold), (0, Some((t, 0, p / 2)), sold));
                        all(true);
                        visit_set(Some(v));
                    }
                    assert_eq!(buy(3, p), Some((t, v.kind, p)));
                    sold += if special { n } else { 0 };
                    assert_eq!(visit().unwrap().sold, sold);
                }
                assert_eq!(sold, if more { 15 } else { 16 }, "seed {seed}: he sells out");
            }
            assert_eq!(kinds, BTreeSet::from([0, crate::ammo::AP, crate::ammo::HP]));
            assert!(early > 20);
            assert_eq!((pays(0x36, 0), pays(0x36, 11), price_of(0x3C, 12), price_of(0, 11)), (Some(9), Some(18), Some(400), None));
            assert_eq!([0, 11, 12].map(|k| fresh(0x36, k, &[0; 12 * 136])), [[0x36, 1, 100], [0x36, 1, 11], [0x36, 1, 12]]);
        });
    }

    /// A new thing: a gun with a full box, gear as one piece.
    #[test]
    fn fresh_things() {
        let mut types = vec![0u8; 12 * 136];
        for (t, n, stack) in [(1usize, 6u8, 1u8), (3, 15, 1), (0x56, 99, 1), (0x36, 6, 4)] {
            (types[12 * t + 5], types[12 * t + 6]) = (n, stack);
        }
        assert_eq!([1, 3, new(0), KIT_ROW, 0x36].map(|t| fresh(t, 0, &types)), [[1, 6, 100], [3, 15, 100], [new(0), 15, 100], [KIT_ROW, 99, 100], [0x36, 1, 100]]);
    }
}
