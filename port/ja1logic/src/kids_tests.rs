//! Insert #17197 part 1 (mod merc_perks): the three Roachburn kids (Gary, Larry, Sparky) in one team, tested through the
//! C entry points: the hire, the morning ultimatum, the night leave, the chance to hit and the DAY 2 quote of a kill.
use crate::perks::{self, GARY, LARRY, REUBAN, SPARKY};
use crate::ffi::{Ja1Host, Ja1World};
use std::ffi::c_void;

const SKITZ: u8 = 45;
const REC: usize = 0x200;
const PROF: usize = 0x5A;
type Ops = Vec<(i32, Vec<i32>)>;

unsafe extern "C" fn rnd(ctx: *mut c_void, n: i32) -> i32 {
    let c = &mut *(ctx as *mut (i32, Ops));
    c.0 += 1;
    c.0 % n.max(1)
}
unsafe extern "C" fn call(ctx: *mut c_void, o: i32, a: *const i32, n: i32, _: *mut u8, _: i32) -> u32 {
    let a = if a.is_null() || n <= 0 { vec![] } else { std::slice::from_raw_parts(a, n as usize).to_vec() };
    (*(ctx as *mut (i32, Ops))).1.push((o, a));
    0
}

/// A team (slot = place in the list), with the retail hate bytes (+0x3C) of NEWPROF.EDT.
struct Team {
    w: Box<Ja1World>,
    sol: Vec<u8>,
    prof: Vec<u8>,
    _acc: Vec<u8>,
    _sp: Vec<u8>,
    log: Box<(i32, Ops)>,
}

impl Team {
    fn new(team: &[u8], grudge: bool) -> Team {
        let mut t = Team { w: Box::new(unsafe { std::mem::zeroed() }), sol: vec![0; 48 * REC], prof: vec![0; 100 * PROF],
                           _acc: vec![0; 0x200], _sp: vec![0; 8 * 0x12], log: Box::new((0, vec![])) };
        for p in 0..60 {
            let r = &mut t.prof[p * PROF..(p + 1) * PROF];
            r[0x36..0x3A].fill(100);
            r[0x3A..0x3D].fill(99);
            (r[0x4C], r[0x4D]) = (99, 99);
        }
        for (p, h) in [(GARY, LARRY), (LARRY, REUBAN), (SPARKY, GARY), (SKITZ, SPARKY)] {
            t.prof[p as usize * PROF + 0x3C] = h;
            if grudge {
                t.prof[p as usize * PROF + 0x3A] = h;
            }
        }
        for (k, &p) in team.iter().enumerate() {
            let r = &mut t.sol[k * REC..];
            (r[0x179], r[0x17A], r[0x182], r[0x183], r[0x184], r[0x138], r[0x192]) = (p, k as u8, 1, 50, 50, 1, 1);
        }
        (t.w.soldiers, t.w.profiles) = (t.sol.as_mut_ptr(), t.prof.as_mut_ptr());
        (t.w.accounts, t.w.stat_progress) = (t._acc.as_mut_ptr(), t._sp.as_mut_ptr());
        t
    }

    fn run<T>(&mut self, f: impl FnOnce(*mut Ja1World, *const Ja1Host) -> T) -> T {
        let h = Ja1Host { ctx: &mut *self.log as *mut _ as *mut c_void, random: Some(rnd), call: Some(call), host_ops: !0 };
        f(&mut *self.w, &h)
    }

    fn profiles(&self) -> Vec<u8> {
        (0..8).filter(|k| self.sol[k * REC + 0x182] != 0).map(|k| self.sol[k * REC + 0x179]).collect()
    }

    fn hit(&mut self, me: usize) -> i32 {
        self.run(|w, h| super::Ai::new(w, h, me as i32).unwrap().sibling_hit(me))
    }
}

const ORDERS: [[u8; 3]; 6] = [[GARY, LARRY, SPARKY], [GARY, SPARKY, LARRY], [LARRY, GARY, SPARKY], [LARRY, SPARKY, GARY],
                              [SPARKY, GARY, LARRY], [SPARKY, LARRY, GARY]];

/// A.I.M.: the kids join in every order; the other hates stay (refusal 8); mod off = the retail refusals.
#[test]
fn the_kids_join_in_every_order() {
    let _g = perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let refuse = |team: &[u8], p: u8| Team::new(team, false).run(|w, h| super::aimhire::ja1_aim_refusal_rule(w, h, p as i32));
    for on in [true, false] {
        perks::merc_perks_set(on);
        for o in ORDERS {
            for n in 1..3 {
                let hates = !on && (o[..n].contains(&LARRY) && o[n] == GARY || o[..n].contains(&GARY) && o[n] == SPARKY);
                assert_eq!(refuse(&o[..n], o[n]) & 0xFF, if hates { 8 } else { 0 }, "mod {on}: {:?} then {}", &o[..n], o[n]);
            }
        }
        assert_eq!((refuse(&[REUBAN], LARRY) & 0xFF, refuse(&[SPARKY], SKITZ) & 0xFF), (8, 8), "mod {on}");
    }
    perks::merc_perks_set(false);
}

/// Morning and night with 2 and 3 kids, also with the grudges of an old save already set: no ultimatum, no leave, no
/// new grudge. Larry with Reuban and Skitz with Sparky keep the 1.13b rules; mod off = 1.13b.
#[test]
fn no_kid_quarrels_by_day_or_night() {
    let _g = perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let morning = |team: &[u8]| {
        let mut t = Team::new(team, true);
        t.run(|w, h| super::complain::ja1_hated_check(w, h));
        t.log.1.iter().filter(|x| x.0 == 291).map(|x| team[x.1[0] as usize]).collect::<Vec<_>>()
    };
    let night = |team: &[u8], grudge: bool| {
        let mut t = Team::new(team, grudge);
        t.run(|w, h| super::stratopen::departures(w, h, &super::Ai { w, h, s: 0 }));
        (t.profiles(), t.prof[SPARKY as usize * PROF + 0x3A], t.prof[GARY as usize * PROF + 0x3A])
    };
    perks::merc_perks_set(true);
    let mut teams: Vec<Vec<u8>> = ORDERS.iter().map(|o| o.to_vec()).collect();
    teams.extend([vec![GARY, LARRY], vec![SPARKY, GARY], vec![LARRY, SPARKY]]);
    for t in &teams {
        assert_eq!(morning(t), vec![], "{t:?}");
        assert_eq!(night(t, true).0.len(), t.len(), "{t:?}");
        assert_eq!(night(t, false), (t.clone(), 99, 99), "no new grudge {t:?}");
    }
    let others = |on: bool| {
        perks::merc_perks_set(on);
        // Reuban's own quote here is his Murderer roll (mod only), so only Larry's ultimatum counts.
        let larry = morning(&[LARRY, REUBAN]).into_iter().filter(|&p| p == LARRY).collect::<Vec<_>>();
        (larry, night(&[LARRY, REUBAN], true).0, morning(&[SKITZ, SPARKY]), night(&[SKITZ, SPARKY], true).0)
    };
    assert_eq!(others(true), (vec![LARRY], vec![REUBAN], vec![SKITZ], vec![SPARKY]));
    assert_eq!(others(false), others(true));
    perks::merc_perks_set(false);
    assert_eq!(morning(&[SPARKY, GARY, LARRY]), vec![SPARKY, GARY]);
    assert_eq!((night(&[SPARKY, GARY], true).0, night(&[SPARKY, GARY], false).1), (vec![GARY], GARY));
}

/// The bonus goes by the gap to the best living other kid on the team; a dead kid, an absent kid, a merc who is no kid
/// and the mod off give nothing.
#[test]
fn the_rivalry_counts_the_gap_to_the_leader() {
    let _g = perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    perks::merc_perks_set(true);
    let mut t = Team::new(&[REUBAN, GARY, LARRY, SPARKY], false);
    let kills = |t: &mut Team, k: [u8; 4]| (0..4).for_each(|i| t.sol[i * REC + 0x1D9] = k[i]);
    for (gap, want) in [(0, 0), (1, 5), (2, 5), (3, 10), (5, 10), (6, 15)] {
        for lead in 1..4usize {
            let mut k = [40, 4, 4, 4];
            k[lead] += gap;
            kills(&mut t, k);
            let got: Vec<i32> = (0..4).map(|m| t.hit(m)).collect();
            let all: Vec<i32> = (0..4).map(|m| if m == 0 || m == lead { 0 } else { want }).collect();
            assert_eq!(got, all, "gap {gap}, leader slot {lead}");
        }
    }
    kills(&mut t, [0, 0, 3, 7]);
    assert_eq!((t.hit(1), t.hit(2), t.hit(3)), (15, 10, 0), "the best kid counts");
    t.sol[3 * REC + 0x183] = 0;
    assert_eq!((t.hit(1), t.hit(2)), (10, 0), "a dead kid is no rival");
    t.sol[2 * REC + 0x182] = 0;
    assert_eq!(t.hit(1), 0, "alone");
    t.sol[2 * REC + 0x182] = 1;
    perks::merc_perks_set(false);
    assert_eq!(t.hit(1), 0, "mod off");
}

/// Trait ranks for the tests: the kids start at level 1, so a kid at level 1, 2 or 3 has Rank I, II or III.
fn ranks_on() {
    let mut edt = vec![0u8; 80 * PROF];
    perks::KIDS.iter().for_each(|&p| edt[p as usize * PROF + 0x44] = 1);
    perks::start_levels_set(&edt);
    perks::merc_perks_set(true);
    perks::kids_fired_clear();
}

fn ranks_off() {
    perks::start_levels_set(&[]);
    perks::merc_perks_set(false);
    perks::kids_fired_clear();
}

impl Team {
    fn level(&mut self, slot: usize, level: u8) {
        self.sol[slot * REC + 0x192] = level;
    }

    fn ask<T>(&mut self, me: usize, f: impl FnOnce(&super::Ai) -> T) -> T {
        self.run(|w, h| f(&super::Ai::new(w, h, me as i32).unwrap()))
    }

    fn motel(&mut self) -> u8 {
        self.ask(0, |a| a.motel())
    }

    fn kid_hits(&mut self) -> Vec<i32> {
        (0..4).map(|m| self.ask(m, |a| a.kid_hit(m))).collect()
    }
}

/// Roach Motel (part 2): active only with all three kids on the team and alive; its rank = the lowest rank of the three,
/// and a lost level lowers it. The sector does not matter. Mod off: never.
#[test]
fn the_motel_needs_three_living_kids() {
    let _g = perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    ranks_on();
    for o in ORDERS {
        let mut t = Team::new(&[REUBAN, o[0], o[1], o[2]], false);
        assert_eq!(t.motel(), 1, "{o:?}");
        for low in 1..4 {
            (1..4).for_each(|k| t.level(k, 9));
            assert_eq!(t.motel(), 3);
            t.level(low, 2);
            assert_eq!(t.motel(), 2, "the lowest rank counts, slot {low}");
            t.level(low, 1);
            assert_eq!(t.motel(), 1);
            for (off, gone) in [(0x182, 0), (0x183, 0), (0x179, REUBAN)] {
                let was = std::mem::replace(&mut t.sol[low * REC + off], gone);
                assert_eq!(t.motel(), 0, "slot {low}, byte {off:#x}");
                t.sol[low * REC + off] = was;
            }
            t.sol[low * REC + 0x138] = 0;
            assert_eq!(t.motel(), 1, "a kid in another sector counts");
        }
        t.level(0, 1);
        (1..4).for_each(|k| t.level(k, 9));
        assert_eq!(t.motel(), 3, "another merc's level does not count");
        perks::merc_perks_set(false);
        assert_eq!(t.motel(), 0, "mod off");
        perks::merc_perks_set(true);
    }
    ranks_off();
}

/// Roach Motel: +10 to hit after another living kid in the sector fired: Gary at every rank, Larry and Sparky at Rank
/// III. With the rivalry at most +20. The own shot, another merc's shot and an absent sibling's shot do not count.
#[test]
fn a_siblings_shot_helps() {
    let _g = perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    ranks_on();
    let mut t = Team::new(&[REUBAN, GARY, LARRY, SPARKY], false);
    let levels = |t: &mut Team, l: u8| (1..4).for_each(|k| t.level(k, l));
    let fire = |who: &[u8]| {
        perks::kids_fired_clear();
        who.iter().for_each(|&p| perks::kid_fired(p));
    };
    for (rank, others) in [(1, 0), (2, 0), (3, 10)] {
        levels(&mut t, rank);
        fire(&[]);
        assert_eq!(t.kid_hits(), [0; 4], "nobody fired, rank {rank}");
        fire(&[REUBAN]);
        assert_eq!(t.kid_hits(), [0; 4], "Reuban is no sibling, rank {rank}");
        fire(&[GARY]);
        assert_eq!(t.kid_hits(), [0, 0, others, others], "rank {rank}");
        fire(&[LARRY]);
        assert_eq!(t.kid_hits(), [0, 10, 0, others], "rank {rank}");
        fire(&[SPARKY]);
        assert_eq!(t.kid_hits(), [0, 10, others, 0], "rank {rank}");
        fire(&perks::KIDS);
        assert_eq!(t.kid_hits(), [0, 10, others, others], "rank {rank}: once, not per sibling");
    }
    // The limit: rivalry 5, 10, 15 + 10.
    for (kills, want) in [(1, 15), (3, 20), (6, 20)] {
        t.sol[2 * REC + 0x1D9] = kills;
        assert_eq!(t.kid_hits(), [0, want, 10, want], "Larry leads by {kills}");
    }
    t.sol[2 * REC + 0x1D9] = 0;
    // Larry is the only one who fired: not on this map, he does not help, but the trait stays.
    fire(&[LARRY]);
    t.sol[2 * REC + 0x138] = 0;
    assert_eq!((t.kid_hits()[1], t.motel()), (0, 3), "Larry is away");
    t.sol[2 * REC + 0x138] = 1;
    t.sol[2 * REC + 0x183] = 0;
    fire(&[SPARKY]);
    assert_eq!(t.kid_hits(), [0; 4], "a dead kid ends it");
    t.sol[2 * REC + 0x183] = 50;
    assert_eq!(t.kid_hits()[1], 10);
    perks::merc_perks_set(false);
    assert_eq!(t.kid_hits(), [0; 4], "mod off");
    perks::kids_fired_clear();
    perks::kid_fired(LARRY);
    assert!(!perks::kid_has_fired(LARRY), "mod off: no mark");
    ranks_off();
}

/// Roach Motel: Larry gets +2, +3, +3 max AP, after the floor of 8; nobody else does. He is not Forgetful, but a
/// concussion makes him forget 1 step in 15, not 1 in 8.
#[test]
fn larry_wakes_up_in_the_motel() {
    let _g = perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    ranks_on();
    let mut t = Team::new(&[REUBAN, GARY, LARRY, SPARKY], false);
    let ap = |t: &mut Team| (0..4).map(|m| t.ask(m, |a| a.max_ap(m))).collect::<Vec<_>>();
    for (level, more) in [(1, 2), (2, 3), (3, 3)] {
        (1..4).for_each(|k| t.level(k, level));
        perks::merc_perks_set(false);
        let mut want = ap(&mut t);
        assert_eq!(want[2], 8, "the floor");
        perks::merc_perks_set(true);
        want[2] += more;
        assert_eq!(ap(&mut t), want, "level {level}");
        t.sol[3 * REC + 0x182] = 0;
        want[2] -= more;
        assert_eq!(ap(&mut t), want, "Sparky left");
        t.sol[3 * REC + 0x182] = 1;
    }
    perks::concussion_set(&[]);
    let roll = |motel| [(2, LARRY), (2, GARY), (0, SPARKY)].map(|(pers, p)| perks::forget_roll(pers, p, 6, motel));
    assert_eq!(roll(0), [Some(perks::FORGET_1IN), Some(perks::FORGET_1IN), None]);
    for m in 1..4 {
        assert_eq!(roll(m), [None, Some(perks::FORGET_1IN), None], "rank {m}");
    }
    perks::concuss(3, LARRY, 5);
    assert_eq!((roll(0)[0], roll(1)[0]), (Some(perks::CONC_FORGET_1IN), Some(perks::FORGET_1IN)), "concussed");
    perks::concussion_set(&[]);
    ranks_off();
}

/// Roach Motel: Sparky's repair duty gives x 1.5, 1.75, 2 points by rank (96 points in 1.13b: 144, 168, 192), also when
/// a sibling is in another sector; Gary's repair, two kids and the mod off give 96.
#[test]
fn sparky_repairs_more() {
    let _g = perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let repair = |who: usize, rank: u8, on: bool, set: &[(usize, u8)]| {
        ranks_on();
        perks::merc_perks_set(on);
        let mut t = Team::new(&[GARY, LARRY, SPARKY], false);
        let mut types = vec![0u8; 0x100 * 12];
        types[0x10 * 12 + 9] = 1;
        t.w.item_types = types.as_mut_ptr();
        (0..3).for_each(|k| t.level(k, if k == who { 3 } else { rank }));
        let r = &mut t.sol[who * REC..(who + 1) * REC];
        for (o, v) in [(0x17E, 5u8), (0x18C, 80), (0x190, 80), (0, 0x4B), (1, 1), (2, 100)] {
            r[o] = v;
        }
        for p in [12, 24, 84] {
            (r[p], r[p + 1], r[p + 2]) = (0x10, 1, 1);
        }
        set.iter().for_each(|&(o, v)| t.sol[o] = v);
        t.log.0 = 1;
        t.run(|w, h| super::duties::ja1_morning_duties(w, h));
        let r = &t.sol[who * REC..];
        [12, 24, 84].iter().map(|&p| r[p + 2] as i32 - 1).sum::<i32>()
    };
    let got = [1, 2, 3].map(|rank| repair(2, rank, true, &[]));
    let rest = (repair(2, 3, false, &[]), repair(0, 3, true, &[]), repair(2, 3, true, &[(REC + 0x182, 0)]),
                repair(2, 3, true, &[(REC + 0x183, 0)]), repair(2, 3, true, &[(REC + 0x138, 0)]));
    ranks_off();
    assert_eq!((got, rest), ([144, 168, 192], (96, 96, 96, 96, 192)));
}

/// Roach Motel (part 3): the bonus shares of Larry's doses by his own rank.
#[test]
fn the_motel_halves_the_bad_doses() {
    for (r, (plain, motel)) in [(1u8, (60, 80)), (2, (70, 85)), (3, (80, 90))] {
        assert_eq!((perks::lab_share(r, false), perks::lab_share(r, true)), (plain, motel), "rank {r}");
        assert_eq!((100 - plain) / 2, 100 - motel);
    }
}

/// Lab Rat with Roach Motel (part 3): the dose comes off as it came on when the trait starts or ends, Larry gets a level
/// or the game is saved and loaded between the two mornings. On the day of the test a malus becomes a bonus.
#[test]
fn the_dose_comes_off_as_it_came_on() {
    let _g = perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    ranks_on();
    let day = (1..400).find(|&d| {
        perks::lab_roll_rank(d, 1).is_some_and(|r| !r.2) && perks::lab_roll_rank(d, 2).is_some_and(|r| !r.2)
            && { perks::lab_given_set(d, 80); perks::lab_given(d, 1).is_some_and(|r| r.2) }
    }).unwrap();
    let (i, amount, _) = perks::lab_roll(day).unwrap();
    let (so, po) = perks::LAB_STATS[i];
    let malus = perks::lab_delta(60, amount, false);
    type Change = fn(&mut Team);
    let changes: [(&str, Change); 7] = [
        ("nothing", |_| ()),
        ("Sparky dies", |t| t.sol[2 * REC + 0x183] = 0),
        ("Sparky leaves", |t| t.sol[2 * REC + 0x182] = 0),
        ("Sparky joins", |t| (t.sol[2 * REC + 0x182], t.sol[2 * REC + 0x183]) = (1, 50)),
        ("Larry's level", |t| t.level(1, 3)),
        ("a save and a load", |_| { let b = perks::family_bytes(); perks::family_set(&[]); perks::family_set(&b) }),
        ("mod off and on", |_| { perks::merc_perks_set(false); perks::merc_perks_set(true) }),
    ];
    for with in [true, false] {
        for (what, change) in &changes {
            perks::family_set(&[]);
            let mut t = Team::new(&[GARY, LARRY, SPARKY], false);
            t.sol[2 * REC + 0x182] = with as u8;
            (t.sol[REC + so], t.prof[LARRY as usize * PROF + po]) = (60, 60);
            t.w.day = day;
            t.run(|w, _| super::morning::lab_rat(w, true));
            let dose = if with { amount } else { malus };
            assert_eq!(t.sol[REC + so] as i32, 60 + dose, "with Sparky {with}");
            t.w.day = day + 1;
            let card = perks::lab_dose_now(day + 1, &t.sol[REC..2 * REC], &t.prof[LARRY as usize * PROF..][..PROF]);
            assert_eq!(card, Some((i, dose)), "the card in the day");
            change(&mut t);
            t.run(|w, _| super::morning::lab_rat(w, false));
            assert_eq!(t.sol[REC + so], 60, "with Sparky {with}: {what}");
        }
    }
    // Larry is away on the morning: no dose, so the next morning takes nothing off, also when his stat fell since.
    let mut t = Team::new(&[GARY, LARRY, SPARKY], false);
    (t.sol[REC + so], t.sol[REC + 0x182], t.prof[LARRY as usize * PROF + po]) = (60, 0, 60);
    t.w.day = day;
    t.run(|w, _| super::morning::lab_rat(w, true));
    (t.sol[REC + so], t.sol[REC + 0x182]) = (57, 1);
    t.w.day = day + 1;
    t.run(|w, _| super::morning::lab_rat(w, false));
    assert_eq!(t.sol[REC + so], 57, "no dose, nothing off");
    perks::family_set(&[]);
    ranks_off();
}

/// Roach Motel (part 3): a kid dies while the three are together: the other kids and Leon get -10 to hit on that day and
/// the next, outside the limit of +20; a second death starts the two days again. No grief for another merc's death, with
/// only two kids, for a kid who leaves, or with the mod off.
#[test]
fn a_dead_kid_hurts_the_family() {
    let _g = perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    ranks_on();
    let team = [REUBAN, GARY, LARRY, SPARKY, perks::LEON];
    let new = |day: i32| {
        perks::family_set(&[]);
        perks::kids_fired_clear();
        let mut t = Team::new(&team, false);
        t.w.day = day;
        t
    };
    let die = |t: &mut Team, slot: usize| t.run(|w, h| super::death::ja1_merc_dies(w, h, slot as i32, 1));
    let hits = |t: &mut Team, day: i32| {
        t.w.day = day;
        (0..5).map(|m| t.ask(m, |a| a.kid_hit(m) - a.papa_roach(m).0)).collect::<Vec<_>>()
    };
    for dead in 1..4usize {
        let mut t = new(7);
        assert_eq!(hits(&mut t, 7), [0; 5]);
        // One blast took another kid to 0 too, before the first one is marked dead.
        t.sol[(dead % 3 + 1) * REC + 0x183] = 0;
        die(&mut t, dead);
        t.sol[(dead % 3 + 1) * REC + 0x183] = 50;
        for day in [7, 8] {
            let h = hits(&mut t, day);
            assert!((1..5).filter(|&k| k != dead).all(|k| h[k] == -10) && h[0] == 0, "slot {dead} day {day}: {h:?}");
        }
        assert_eq!(hits(&mut t, 9), [0; 5], "over");
        // The second death in the grief: two days from then. After the grief: nothing.
        for (day, more) in [(8, -10), (9, 0)] {
            let mut t = new(7);
            die(&mut t, dead);
            t.w.day = day;
            die(&mut t, dead % 3 + 1);
            assert_eq!(hits(&mut t, 9)[4], more, "a second death on day {day}");
        }
    }
    // Outside the limit: Larry leads by 6 kills and fired: 15 + 10 = 20 at most, then - 10.
    let mut t = new(7);
    die(&mut t, 3);
    t.sol[3 * REC + 0x183] = 50; // (alive again for this sum only)
    (1..4).for_each(|k| t.level(k, 3));
    t.sol[2 * REC + 0x1D9] = 6;
    perks::kid_fired(LARRY);
    assert_eq!(hits(&mut t, 7), [0, 10, -10, 10, -10]);
    // No grief.
    let quiet = |what: &str, f: &dyn Fn(&mut Team)| {
        let mut t = new(7);
        f(&mut t);
        perks::merc_perks_set(true);
        assert_eq!(hits(&mut t, 7), [0; 5], "{what}");
    };
    quiet("Reuban dies", &|t| die(t, 0));
    quiet("Leon dies", &|t| die(t, 4));
    quiet("two kids", &|t| { t.sol[REC + 0x182] = 0; die(t, 2) });
    quiet("a kid dead before", &|t| { t.sol[REC + 0x188] = 1; die(t, 2) });
    quiet("a kid leaves", &|t| t.sol[REC + 0x182] = 0);
    quiet("mod off", &|t| { perks::merc_perks_set(false); die(t, 2) });
    // Reuban kills a kid in the night (Murderer).
    let mut t = new(7);
    perks::murder_pick_set(Some(SPARKY));
    t.run(|w, h| super::stratopen::departures(w, h, &super::Ai { w, h, s: 0 }));
    perks::murder_set(&[]);
    assert!(!t.profiles().contains(&SPARKY));
    let gary = t.profiles().iter().position(|&p| p == GARY).unwrap();
    assert_eq!(hits(&mut t, 8)[gary], -10, "murdered");
    perks::family_set(&[]);
    ranks_off();
}

/// Papa Roach (part 4): Leon gets +4 to hit for each living kid in his sector and +2 AP with all three; a kid who is away,
/// dead or gone, another merc and the mod off give nothing. The grief for a dead kid comes on top.
#[test]
fn papa_roach_counts_his_kids() {
    let _g = perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    ranks_on();
    perks::family_set(&[]);
    let mut t = Team::new(&[perks::LEON, GARY, LARRY, SPARKY, REUBAN], false);
    let mut got = |t: &mut Team| {
        let hit = t.ask(0, |a| a.kid_hit(0));
        let on = t.ask(0, |a| a.max_ap(0));
        perks::merc_perks_set(false);
        let off = t.ask(0, |a| a.max_ap(0));
        assert_eq!(t.ask(0, |a| a.kid_hit(0)), 0, "mod off");
        perks::merc_perks_set(true);
        (hit, on - off)
    };
    assert_eq!(got(&mut t), (12, 2));
    for (o, gone) in [(0x138usize, 0u8), (0x182, 0), (0x183, 0), (0x179, REUBAN)] {
        let was = std::mem::replace(&mut t.sol[2 * REC + o], gone);
        assert_eq!(got(&mut t), (8, 0), "byte {o:#x}");
        t.sol[2 * REC + o] = was;
    }
    assert_eq!(t.ask(4, |a| a.papa_roach(4)), (0, 0), "Reuban");
    t.sol.copy_within(0..REC, 8 * REC);
    assert_eq!([0, 8].map(|k| t.ask(0, |a| a.papa_roach(k))), [(12, 2), (0, 0)], "the record after the team");
    (1..4).for_each(|k| t.sol[k * REC + 0x138] = 0);
    assert_eq!(got(&mut t), (0, 0), "no kid here");
    (1..4).for_each(|k| t.sol[k * REC + 0x138] = 1);
    t.w.day = 7;
    t.run(|w, h| super::death::ja1_merc_dies(w, h, 3, 1));
    t.sol[3 * REC + 0x183] = 0;
    assert_eq!(got(&mut t), (8 - 10, 0), "two kids and the grief");
    perks::family_set(&[]);
    ranks_off();
}

/// Papa Roach (part 4): Leon says PST 6 (op 291) on one morning per game, when the three kids and he are there; the side
/// file keeps that. No hate byte moves, no random call.
#[test]
fn papa_complains_once() {
    let _g = perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    ranks_on();
    perks::papa_set(&[]);
    let morning = |t: &mut Team| {
        let prof = t.prof.clone();
        t.log.1.clear();
        t.run(|w, h| super::complain::ja1_hated_check(w, h));
        assert!(t.prof == prof && t.log.0 == 0, "a profile byte or a random call");
        t.log.1.iter().filter(|x| x.0 == 291).map(|x| x.1.clone()).collect::<Vec<_>>()
    };
    let none: Vec<Vec<i32>> = vec![];
    assert_eq!(morning(&mut Team::new(&[GARY, LARRY, perks::LEON], false)), none, "two kids");
    assert_eq!(morning(&mut Team::new(&[GARY, LARRY, SPARKY], false)), none, "no Leon");
    let mut t = Team::new(&[GARY, LARRY, perks::LEON, SPARKY], false);
    t.sol[2 * REC + 0x183] = 0;
    assert_eq!(morning(&mut t), none, "Leon is dead");
    t.sol[2 * REC + 0x183] = 50;
    perks::merc_perks_set(false);
    assert_eq!(morning(&mut t).len(), 0, "mod off");
    perks::merc_perks_set(true);
    assert_eq!(morning(&mut t), vec![vec![2, GARY as i32]]);
    assert_eq!(morning(&mut t), none, "once");
    let b = perks::papa_bytes();
    perks::papa_set(&[]);
    assert_eq!(perks::papa_bytes(), [0]);
    perks::papa_set(&b);
    assert_eq!(morning(&mut t), none, "once, over a save");
    perks::papa_set(&[]);
    ranks_off();
}

/// Display (part 4): Roach Motel in place of Sibling Rivalry with the rank of the three, Larry's Forgetful hidden, the cards
/// say the numbers of the rules, and discover needs a rule that acted.
#[test]
fn the_motel_shows() {
    let _g = perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    ranks_on();
    perks::sibling_team_set(perks::KIDS);
    perks::motel_shown_set(0);
    assert_eq!(perks::trait_names(LARRY, 2), ["Lab Rat", "Sibling Rivalry", "Forgetful"]);
    perks::motel_shown_set(2);
    assert_eq!(perks::trait_names(LARRY, 2), ["Lab Rat", "Roach Motel"]);
    assert_eq!(perks::trait_names(GARY, 1), ["Roachburn Blood", "Roach Motel", "Informer"]);
    assert_eq!(perks::trait_names(SPARKY, 5), ["Roach Motel", "Cannot Swim"]);
    assert_eq!(perks::trait_names(REUBAN, 2), ["Murderer", "Forgetful"]);
    assert_eq!(perks::trait_names(perks::LEON, 1), ["Papa Roach", "Informer"]);
    assert_eq!((perks::shown_rank("Roach Motel", 3), perks::shown_rank("Lab Rat", 3)), (2, 3));
    assert_eq!(perks::rank_label("Roach Motel", 2), "Roach Motel II");
    for (r, ap, fix, who) in [(1u8, "+2 AP", "x1.5,", "Gary +10"), (2, "+3 AP", "x1.75,", "Gary +10"), (3, "+3 AP", "x2,", "all +10")] {
        let c = perks::trait_card_rank("Roach Motel", r);
        assert!([ap, fix, who, "Rivalry", "-10"].iter().all(|w| c.contains(w)), "{c}");
    }
    let lab = |m: u8| { perks::motel_shown_set(m); [1, 2, 3].map(|r| perks::trait_card_rank("Lab Rat", r)) };
    for (m, want) in [(0, ["6", "7", "8"]), (1, ["8", "8.5", "9"])] {
        assert!(lab(m).iter().zip(want).all(|(c, w)| c.ends_with(&format!(": up {w} times in 10."))), "Lab Rat, motel {m}");
    }
    let c = perks::trait_card("Papa Roach");
    assert!(c.contains("+4 to hit") && c.contains("+2 AP"), "{c}");
    let pd = perks::perk_display();
    perks::perk_display_set(1);
    let finds: [(&str, fn()); 3] = [("AP", || { perks::motel_ap(LARRY, 1); }), ("hit", || { perks::motel_hit(GARY, 1, true); }),
                                    ("repair", || { perks::motel_repair(SPARKY, 1, 4); })];
    for (what, f) in finds {
        perks::found_clear();
        perks::motel_hit(GARY, 1, false);
        assert_eq!(perks::trait_shown(SPARKY, 5), ["?"], "{what}");
        f();
        assert_eq!(perks::trait_shown(SPARKY, 5), ["Roach Motel", "?"], "{what}");
    }
    perks::found_clear();
    perks::papa_roach(0);
    assert_eq!(perks::trait_shown(perks::LEON, 1), ["?"]);
    perks::papa_roach(1);
    assert_eq!(perks::trait_shown(perks::LEON, 1), ["Papa Roach", "?"]);
    perks::found_clear();
    perks::perk_display_set(pd);
    perks::merc_perks_set(false);
    assert_eq!((perks::motel_shown(LARRY), perks::trait_names(LARRY, 2)), (0, vec!["Forgets"]));
    perks::motel_shown_set(0);
    perks::sibling_team_set([]);
    ranks_off();
}

/// Only the 8 records of the team count: record 8 (another soldier) with the bytes of a kid or of Speck gets nothing.
/// Two shots of a sibling in one turn help as one does.
#[test]
fn the_record_after_the_team_gets_nothing() {
    let _g = perks::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    ranks_on();
    let mut t = Team::new(&[GARY, LARRY, SPARKY], false);
    t.sol[REC + 0x1D9] = 3;
    (0..3).for_each(|k| t.level(k, 9));
    t.sol.copy_within(0..REC, 8 * REC);
    perks::kid_fired(SPARKY);
    let hits = |t: &mut Team| [0, 8].map(|m| t.ask(0, |a| (a.kid_hit(m), a.rival_kills(m))));
    assert_eq!(hits(&mut t), [(20, Some(3)), (0, None)]);
    perks::kid_fired(SPARKY);
    assert_eq!(hits(&mut t)[0].0, 20, "his second shot of the turn");
    let mut edt = vec![0u8; 80 * PROF];
    edt[35 * PROF + 0x44] = 1;
    perks::start_levels_set(&edt);
    for k in [0, 8] {
        (t.sol[k * REC + 0x179], t.sol[k * REC + 0x19C], t.sol[k * REC + 0x192]) = (35, 4, 3);
    }
    assert_eq!([0, 8].map(|m| t.ask(0, |a| a.perk_steady(m))), [true, false]);
    ranks_off();
}
