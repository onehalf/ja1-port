//! Fight event log (#25 item 5; line format in docs/events.md): with `JA1_EVENTS=1` the front-end prints one
//! `ev ...` line on stderr per fight event. The log only reads the world: it compares the soldier records and the
//! sector table with the copy of the last poll (each host call, each random number, each session end). It never
//! writes the world and never draws a random number, so a run gives the same world with and without the variable.
//! The day clock lines (day, clock, battle, gained / lost, quit, wage, move; #25 comment 11052) come from the same
//! comparison and from the host ops 261, 332 and 335 that the library sends (`host_op`).
use crate::host::Ja1World;

const SLOTS: usize = 48;
const REC: usize = 0x200;
const SECTORS: usize = 80;
const OFF_MAP: u16 = 3136;

#[derive(Clone, Copy)]
struct Snap {
    tile: u16,
    hp_max: u8,
    wounds: u8,
    hp: u8,
    in_play: u8,
    shot: u8,
    target: u16,
    ap: u8,
    gun: u8,
    rounds: u8,
    sees: [u8; 40],
    wet: bool,
    /// Task tile (+0x134): the door effect clears it after the door opens, so the line reads the poll before.
    task: u16,
    /// The anim word (u16 at +0x1E8 + 2 x +0x1F3; cursor.md "Weapon cursor").
    pose: u16,
    /// The 12 inventory slots as (type, qty) pairs (#11186: a type's total rising = a pickup, falling = a loss).
    items: [u8; 24],
    /// The attachments of the 12 slots as (type, qty) pairs (entry +3, +4).
    attached: [u8; 24],
}

/// A bullet that reached the soldier its attack aimed at: the damage after armour, the health before and after.
#[derive(Clone, Copy)]
struct Wound {
    dmg: i32,
    armour: bool,
    hp: (u8, u8),
}

/// One attack with a gun, from its `Fire` record to its `Done` record (or the next attack of the shooter, the end of
/// the turn or of the fight). All its bullets or pellets give one `ev shot` line.
#[derive(Clone)]
struct Volley {
    /// The attack ID (#143 part 4): its wounds, rolls and records have the same one.
    id: u32,
    by: usize,
    target: u16,
    victim: Option<usize>,
    /// The bullets or pellets that the attack has, and those of them that left the gun (`Held` takes some off).
    fired: usize,
    n: usize,
    /// AP before the shot (its record) and, when the next attack closes it, after it.
    ap: u8,
    ap_end: Option<u8>,
    wounds: Vec<Wound>,
    /// The `ev shot` line is out (every bullet hit, or the target died): a later wound gives an `ev hit` line.
    told: bool,
    done: bool,
    /// The poll that read its record: a turn that starts in the same poll does not close it.
    born: u64,
}

/// A thrown item from Launch (+0x1BF = 3) until its result: the target's health drops (the wound comes after Shot end),
/// or the thrower throws again, the turn or the fight ends (a miss). A gun has a `Volley`.
#[derive(Clone, Copy)]
struct Shot {
    id: u32,
    by: usize,
    target: u16,
    victim: Option<usize>,
    hp: u8,
    ap: u8,
    /// A thrown item, not a bullet: the line ends with `throw`.
    thrown: bool,
    /// The turn of the throw: the line waits for the wounds, at most to the end of the next turn.
    turn: i32,
    /// The item landed or exploded, and all its wounds are told.
    over: bool,
}

/// The source of a damage (record `Hurt`): the attacker (None = nobody) and whether it was a bullet.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Cause {
    by: Option<usize>,
    bullet: bool,
    id: u32,
}

/// The item on the mouse at the last poll, and how many of it came out of the pockets of each merc (Insert #17281
/// part 3): the ones that go back to the same merc are no pickup.
#[derive(Clone, Copy, Default)]
struct Hand {
    ty: u8,
    n: u32,
    own: [u32; 8],
}

impl Hand {
    /// The poll with `ty` x `q` on the mouse: the number of items that each merc got back (of the type that the mouse
    /// had before). `lost(k, ty)` / `got(k, ty)` = how far the total of a type in merc k's record fell / rose.
    fn moved(&mut self, ty: u8, q: u8, lost: impl Fn(usize, u8) -> u32, got: impl Fn(usize, u8) -> u32) -> [u32; 8] {
        let n = units(ty, q);
        let same = ty == self.ty;
        let (mut left, mut more) = if same { (self.n.saturating_sub(n), n.saturating_sub(self.n)) } else { (self.n, n) };
        let mut back = [0; 8];
        for k in 0..8 {
            back[k] = got(k, self.ty).min(self.own[k]).min(left);
            left -= back[k];
            self.own[k] = if same { self.own[k] - back[k] } else { 0 };
        }
        for k in 0..8 {
            let take = lost(k, ty).min(more);
            more -= take;
            self.own[k] = (self.own[k] + take).min(n);
        }
        (self.ty, self.n) = (ty, n);
        back
    }
}

#[derive(Clone, Default)]
pub struct EvLog {
    pub on: bool,
    snap: Option<Vec<Snap>>,
    /// The item on the mouse, and the attachment on it.
    hand: [Hand; 2],
    /// The health line that a damage gives before the game wrote its wounds byte (#143): (health, total, wounds).
    foretold: Vec<Option<(u8, u8, u8)>>,
    enemies: Vec<u8>,
    combat: u8,
    turn: i32,
    side: Option<bool>,
    shots: Vec<Shot>,
    volleys: Vec<Volley>,
    /// The gun wounds of this poll (shooter, soldier, damage out, armour took some, attack ID); `gun_wounds` empties it.
    fresh: Vec<(usize, usize, i32, bool, u32)>,
    /// The last attacker of each soldier and his attack ID: the `by` and `id` of his `ev kill` line.
    hit_by: Vec<Option<(usize, u32)>>,
    walk_from: Vec<Option<u16>>,
    dead: Vec<bool>,
    ap_mark: Vec<u8>,
    /// The day clock: the sector table at the last poll (9 bytes per sector), day, native wage, last printed clock.
    st: Vec<u8>,
    day: Option<i32>,
    wage: Option<i32>,
    clock: Option<(u8, u8)>,
    /// Enemies taken out of a sector at this clock minute (sector, count, day, minute): the next increases are moves.
    took: Vec<(usize, u8, i32, i32)>,
    /// A sector battle (op 332 (0) .. (8)): the sector table and the mines at its start; its sector (op 335).
    battle: Option<(Vec<u8>, Vec<u8>, Option<usize>)>,
    /// Guards who quit this morning (op 261 kinds 0 / 1) and the tappers of the table at that moment.
    quit: Option<(i32, u32, u64)>,
    /// The last op 124 nearest_merc answer (slot, distance): the `near` of the DAY 4 `say` line that follows it.
    near: Option<(i32, i32)>,
    polls: u64,
    /// #107 slice 2 ROLLS: the roll records of the open shots (attack ID, record).
    rolls: Vec<(u32, ja1logic::trace::Roll)>,
    /// #143: the newest bullet damage record (shooter, record) until the next record: a `Hurt` record of the same
    /// shooter = the bullet reached a soldier; any other = it hit a wall or an object, so it is no part of the log.
    bullet: Option<(usize, ja1logic::trace::Roll)>,
    /// #143: the soldier of the newest `Hurt` record, until his hit location record.
    hurt: Option<usize>,
    /// #143: per soldier, where the damage comes from that his next health drop shows (his newest `Hurt` record).
    cause: Vec<Option<Cause>>,
    /// #143 part 5: the blow that does its work now (record `Blow`), until its `BlowEnd`.
    blow: Option<ja1logic::trace::Roll>,
    /// The throwers of this poll and their attack IDs: their new open shot is a throw.
    thrown: Vec<(usize, u32)>,
    /// Insert #15712: hits that armour stopped whole since the last poll (attacker; victim; attack ID): each closes the
    /// attacker's open shot at that victim as `hit 0 ... armor` (no health drop shows it).
    armour: Vec<(usize, usize, u32)>,
    st_ptr: usize,
    /// The owned bit of each sector as the last gained / lost line (or the first poll) gave it: a second world
    /// buffer that takes over a change gives no second line.
    owned: Vec<u8>,
    /// The first world buffer of the run: the day clock runs in it. The day end binds a second buffer that it fills
    /// from a save; its changes give no day clock lines.
    first_st: usize,
    /// The move codes and their sector at the last poll.
    codes: Vec<u8>,
    code_sector: Option<u8>,
    /// The sector of the fight (`combat`): the world's sector can change before the entry's poll.
    fight: u8,
}

/// The guns of g_itemTable (kind 0x92): their quantity byte is the rounds in them, negative = jammed. Our own guns
/// (guns.rs) have the type of their base gun.
fn is_gun(ty: u8) -> bool {
    (1..=14).contains(&ty)
}

/// The most roll records that wait for their shot line: more than the bullets of any turn.
const ROLLS_WAIT: usize = 8192;

/// The soldier got rounds into the gun in his main hand: the rounds went up, from no jam (a jam and a clear only change
/// the sign), and it is not a change of place with another gun of the same type.
fn reloaded(p: &Snap, c: &Snap) -> bool {
    let guns = |s: &Snap| {
        let mut v: Vec<u8> = (0..12).filter(|&i| s.items[2 * i] == c.gun).map(|i| s.items[2 * i + 1]).collect();
        v.sort_unstable();
        v
    };
    let (a, b) = (p.rounds as i8, c.rounds as i8);
    is_gun(c.gun) && c.gun == p.gun && a >= 0 && b > a && guns(p) != guns(c)
}

/// The items in one (type, qty) slot: a gun is one item, and its second byte is its rounds.
fn units(ty: u8, q: u8) -> u32 {
    match ty {
        0 => 0,
        _ if is_gun(ty) => 1,
        _ => (q as u32).max(1),
    }
}

/// The total number of items of each type in the 12 slots of a record, with the attachments on them (#143: a silencer
/// that goes from a gun into a pocket is no new item); type 0 is Nothing. A gun is one item.
fn item_totals(s: &Snap) -> [u32; 256] {
    let mut t = [0u32; 256];
    for v in [&s.items, &s.attached] {
        for i in 0..12 {
            t[v[2 * i] as usize] += units(v[2 * i], v[2 * i + 1]);
        }
    }
    t
}

/// Where the event lines go: stderr with `JA1_EVENTS=1`, and events.log of the recorder (record.rs) with
/// `JA1_RECORD_DIR`.
static TO_STDERR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the event lines run (JA1_EVENTS, the recorder or the event log; EvLog::new / log_switch).
static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether `out` writes anything now (callers outside events.rs test it before they format a line).
pub fn on() -> bool {
    ON.load(std::sync::atomic::Ordering::Relaxed)
}

thread_local! {
    /// #143 part 5: the lines that come while a blow does its damage. Its `ev melee` line needs the AP after the blow
    /// and comes before them.
    static HOLD: std::cell::RefCell<Option<Vec<String>>> = const { std::cell::RefCell::new(None) };
}

thread_local! {
    /// The repair lines of the morning duties: they wait for the first sector entry of the day, so the SECTOR and DAY
    /// spans of the log window have them.
    static MORNING: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(vec![]) };
}

/// The repair lines that wait.
fn morning_lines() {
    for l in MORNING.with(|m| std::mem::take(&mut *m.borrow_mut())) {
        out(&l);
    }
}

/// One event line to stderr (JA1_EVENTS=1), the recorder's events.log
/// and the event log ring (Insert #15332 part 1: the one source of every log line).
pub fn out(line: &str) {
    if HOLD.with(|h| h.borrow_mut().as_mut().map(|v| v.push(line.to_string())).is_some()) {
        return;
    }
    if let Some(t) = team_first(line) {
        out(&t);
    }
    #[cfg(test)]
    tests::LINES.with(|l| l.borrow_mut().push(line.to_string()));
    if !on() {
        return;
    }
    if TO_STDERR.load(std::sync::atomic::Ordering::Relaxed) {
        crate::elog!("{}", line);
    }
    crate::record::event(line);
    crate::eventlog::push(line);
}

/// Who stands in the merc slots 0..7: `now` = the `ev team` line of the last poll, `out` = the last one written since
/// the newest scope line (eventlog::scope).
#[derive(Default)]
struct Team {
    now: String,
    out: String,
    /// The event log mod at the last poll: its file has no team line from the time it was off.
    log: bool,
}

thread_local! {
    static TEAM: std::cell::RefCell<Team> = std::cell::RefCell::new(Team::default());
}

/// The `ev team` line that must come before `line`: a slot number is no merc for ever (team_compact moves the mercs up
/// when one leaves), so the first line with a merc after each scope line and after each change of the team gets one.
fn team_first(line: &str) -> Option<String> {
    TEAM.with(|t| {
        let mut t = t.borrow_mut();
        if crate::eventlog::scope(line) {
            t.out.clear();
        }
        if t.now.is_empty() || t.now == t.out || !crate::eventlog::names_merc(line) {
            return None;
        }
        t.out = t.now.clone();
        Some(t.now.clone())
    })
}

/// `ev team SLOT:PROFILE:NAME ...` of the soldier records (a blank in a name = `_`); empty = no merc.
fn team_line(sol: &[u8]) -> String {
    let mut l = String::new();
    for k in 0..8 {
        let r = &sol[k * REC..(k + 1) * REC];
        let name: String = r[0x16E..0x16E + 9].iter().take_while(|&&b| b != 0)
            .map(|&b| if b.is_ascii_graphic() && b != b':' { b.to_ascii_uppercase() as char } else { '_' }).collect();
        if !name.is_empty() && r[0x179] != 99 {
            l += &format!(" {}:{}:{}", k, r[0x179], name);
        }
    }
    if l.is_empty() { l } else { format!("ev team{l}") }
}

macro_rules! ev_out {
    ($($a:tt)*) => {{
        out(&format!($($a)*));
    }};
}

/// "merc 2", "native 12" or "enemy 41".
/// The posture value of an anim word: the game's own table g_animPosture 0x9300D (256 bytes, Ja1World posture), the
/// only proved meaning of which is "6 and up can block a shot at another soldier" (ProjectileHitTest, aim.rs). Values in
/// the table: 2 (anims 0..3, 0x29, 0x2F, 0x30, 0x41..0x43), 3 (0x3A..0x3C, 0x40), 4 (5, 0xF), 5 (0x11), 0/1 (0x44..0x4D),
/// 6 the rest. No names (stand / crouch / lie): nothing proves them, and the game has no prone mode (the maintainer, Insert #12054).
/// An anim word of 256 and up reads 0, as in aim.rs.
fn posture(w: &Ja1World, anim: u16) -> u8 {
    if w.posture.is_null() || anim >= 256 {
        return 0;
    }
    unsafe { *w.posture.add(anim as usize) }
}

/// The `say` line of host op 54 merc_message (slot, message q): T = the soldier's tile, N = the turn count; DAY 4 (the
/// nervous merc's "alone" quote, update.rs ActiveFrame step 3) adds ` near D` = the op 124 answer that call used.
pub fn say_line(slot: usize, q: i32, tile: u16, turn: i32, near: Option<i32>) -> String {
    let mut l = format!("ev say {} quote {} tile {} turn {}", who(slot), q, tile, turn);
    if let (4, Some(d)) = (q, near) {
        l += &format!(" near {d}");
    }
    l
}

/// ` id N` at the end of a line (#143 part 4); nothing when no attack is known.
fn id_tag(id: u32) -> String {
    if id == 0 { String::new() } else { format!(" id {id}") }
}

/// #107 slice 2 ROLLS: the ring lines of attack `id` (a damage record joins the hit location record right after it),
/// taken out of `rolls`.
fn shot_rolls(rolls: &mut Vec<(u32, ja1logic::trace::Roll)>, id: u32) -> Vec<String> {
    use ja1logic::trace::Roll;
    let mut mine = vec![];
    rolls.retain(|r| {
        if r.0 == id {
            mine.push(r.1);
        }
        r.0 != id
    });
    let mut out: Vec<String> = vec![];
    for r in mine {
        match r {
            Roll::Hit { chance, roll, .. } | Roll::Pellet { chance, roll, .. } => out.push(format!("ev roll hit {} {}", chance, roll)),
            Roll::Dmg { base, factor, dmg, .. } => out.push(format!("ev roll dmg {} {} {}", base, factor, dmg)),
            Roll::Loc { part, dmg_in, armour, dmg_out, .. } => {
                let t = format!("{} {} {} {}", part, dmg_in, armour, dmg_out);
                match out.last_mut() {
                    Some(l) if l.starts_with("ev roll dmg ") && l.split(' ').count() == 6 => *l += &format!(" {}", t),
                    _ => out.push(format!("ev roll loc {}", t)),
                }
            }
            _ => {} // (take_rolls writes the other lines at once: event_line)
        }
    }
    out
}

/// The line of a record that is an event of its own: jams, throws, blasts (None = a number of a shot).
fn event_line(r: &ja1logic::trace::Roll) -> Option<String> {
    use ja1logic::trace::Roll;
    match *r {
        Roll::Jam { by, gun, cond } => Some(format!("ev jam {} gun {} cond {}", who(by as usize), gun, cond)),
        Roll::Unjam { by, gun, cond, ok } => {
            Some(format!("ev unjam {} gun {} cond {} {}", who(by as usize), gun, cond, if ok { "ok" } else { "fail" }))
        }
        Roll::Throw { by, item, tile, id } => Some(format!("ev throw {} item {} tile {}{}", who(by as usize), item, tile, id_tag(id))),
        Roll::Dud { by, item, tile, id } => Some(format!("ev dud {} item {} tile {}{}", who(by as usize), item, tile, id_tag(id))),
        Roll::Blast { by, tile, kind, id } => {
            let by = if (by as usize) < SLOTS { format!(" by {}", who(by as usize)) } else { String::new() };
            Some(format!("ev blast tile {} kind {}{}{}", tile, kind, by, id_tag(id)))
        }
        Roll::Found { by, item, tile } => {
            let item = if item != 0 { format!(" item {}", item) } else { String::new() };
            Some(format!("ev found {}{} tile {}", who(by as usize), item, tile))
        }
        Roll::Disarm { by, item, tile, chance, roll, res } => {
            let res = ["ok", "fail"].get(res as usize).copied().unwrap_or("safe");
            Some(format!("ev disarm {} item {} tile {} chance {} roll {} {}", who(by as usize), item, tile, chance, roll, res))
        }
        Roll::Plant { by, item, tile } => Some(format!("ev plant {} item {} tile {}", who(by as usize), item, tile)),
        Roll::Lock { by, tile, safe, skill, need, kit } => Some(format!(
            "ev lockpick {} {} tile {} skill {} need {} kit {}->{} {}",
            who(by as usize), if safe { "safe" } else { "door" }, tile, skill, need, kit.0, kit.1, if skill >= need { "ok" } else { "fail" }
        )),
        Roll::GunKit { by, item, cond, jam } => Some(format!(
            "ev gunkit {} item {} cond {}->{}{}", who(by as usize), item, cond.0, cond.1, if jam { " unjam" } else { "" }
        )),
        Roll::Repair { by, to, item, cond, points, jam } => Some(format!(
            "ev repair {} for {} item {} cond {}->{} points {}{}",
            who(by as usize), who(to as usize), item, cond.0, cond.1, points, if jam { " unjam" } else { "" }
        )),
        Roll::Barrel { by, tile, shot } => {
            let by = if (by as usize) < SLOTS { format!(" by {}", who(by as usize)) } else { String::new() };
            Some(format!("ev barrel tile {} {}{}", tile, if shot { "shot" } else { "blast" }, by))
        }
        Roll::Fire { by, gun, round, mode, n, aim, chance, from, at, target, dist, ap, cost, rounds, cond, id } => {
            let mode = ["single", "burst", "pellets"].get(mode as usize).copied().unwrap_or("single");
            let on = if (target as usize) < SLOTS { format!(" {}", who(target as usize)) } else { String::new() };
            Some(format!(
                "ev fire {} gun {} round {} mode {} n {} aim {} chance {} from {} at {}{} dist {} ap {} cost {} rounds {} cond {}{}",
                who(by as usize), gun, round, mode, n, aim, chance, from, at, on, dist, ap, cost, rounds, cond, id_tag(id)
            ))
        }
        Roll::Blasted { to, kind, dmg, stun, item, cond, id } => {
            let hand = if item != 0 { format!(" item {} cond {}->{}", item, cond.0, cond.1) } else { String::new() };
            Some(format!("ev blasted {} kind {} dmg {} stun {}{}{}", who(to as usize), kind, dmg, stun, hand, id_tag(id)))
        }
        _ => None,
    }
}

/// Insert #16426 part 2: the `ev wound` line of a hit location record (one per bullet that reaches a soldier); `by` =
/// the shooter of the damage record just before it (None = no gun damage before it: no `by` part).
fn wound_line(r: &ja1logic::trace::Roll, by: Option<usize>, id: u32) -> Option<String> {
    let ja1logic::trace::Roll::Loc { to, part, dmg_in, armour, dmg_out } = *r else { return None };
    let by = by.map(|b| format!(" by {}", who(b))).unwrap_or_default();
    Some(format!("ev wound {}{} part {} in {} armor {} out {}{}", who(to as usize), by, part, dmg_in, armour, dmg_out, id_tag(id)))
}

/// #143 part 5: the `ev melee` line of a `Blow` record; `after` = the AP of its `BlowEnd`.
fn melee_line(r: &ja1logic::trace::Roll, after: i32) -> Option<String> {
    let ja1logic::trace::Roll::Blow { by, to, tile, chance, roll, ap, id } = *r else { return None };
    let what = if (to as usize) < SLOTS {
        format!("{} {} chance {} roll {}", who(to as usize), if roll < chance { "hit" } else { "miss" }, chance, roll)
    } else {
        format!("tile {tile} miss")
    };
    Some(format!("ev melee {} -> {} ap {}->{}{}", who(by as usize), what, ap, after, id_tag(id)))
}

/// The `ev shot` line of a volley with AP `ap` before and after. An attack of more than one bullet: ` n N`, the bullets that left the gun, and for a hit ` dmg D+D..`,
/// the damage out of each bullet that hit.
fn volley_line(v: &Volley, ap: (u8, u8)) -> String {
    let to = v.victim.map_or(format!("tile {}", v.target), who);
    let mut l = format!("ev shot {} -> {}", who(v.by), to);
    match (v.wounds.first(), v.wounds.last()) {
        (Some(a), Some(b)) => {
            let lost: u32 = v.wounds.iter().map(|w| (w.hp.0 - w.hp.1) as u32).sum();
            l += &format!(" hit {} hp {}->{}", lost, a.hp.0, b.hp.1);
            if lost == 0 && v.wounds.iter().all(|w| w.armour) {
                l += " armor";
            }
        }
        _ => l += " miss",
    }
    l += &format!(" ap {}->{}", ap.0, ap.1);
    if v.fired > 1 {
        l += &format!(" n {}", v.n);
        if !v.wounds.is_empty() {
            l += &format!(" dmg {}", v.wounds.iter().map(|w| w.dmg.to_string()).collect::<Vec<_>>().join("+"));
        }
    }
    l + &id_tag(v.id)
}

fn who(k: usize) -> String {
    match k {
        0..=7 => format!("merc {}", k),
        8..=39 => format!("native {}", k),
        _ => format!("enemy {}", k),
    }
}

/// The kind of the last load (Insert #15332 part 2): `quick` (Quick Restore), `day` (Restore Game), `continue`
/// (Continue, Continue last day), `new` (a new game); the next poll writes `ev load <kind> day <N> sector <S>` with the
/// loaded world's day and sector, then ` hash <H>` when the save bytes are known.
struct Loaded {
    kind: &'static str,
    hash: Option<u64>,
    /// The line is out already (a save came before the poll).
    out: bool,
}

impl Loaded {
    fn line(&self, day: i32, sector: u8) -> String {
        if self.kind == "new" {
            return format!("ev new day {} sector {}", day, sector);
        }
        let h = self.hash.map_or(String::new(), |h| format!(" hash {:016x}", h));
        format!("ev load {} day {} sector {}{}", self.kind, day, sector, h)
    }
}

static LOADED: std::sync::Mutex<Option<Loaded>> = std::sync::Mutex::new(None);

/// The hashes of the saves that the kept worlds of "Abort this day" (OFFICE.SAV) and "Restart this day" (DAY.SAV) equal.
static KEPT: std::sync::Mutex<[Option<u64>; 2]> = std::sync::Mutex::new([None; 2]);

/// The save file `name` holds the bytes with hash `h` (other names: nothing).
pub fn keep_hash(name: &str, h: Option<u64>) {
    if let (Some(i), Ok(mut g)) = (["OFFICE.SAV", "DAY.SAV"].iter().position(|n| *n == name), KEPT.lock()) {
        g[i] = h;
    }
}

/// The hash of the kept world: OFFICE.SAV or DAY.SAV.
pub fn kept_hash(office: bool) -> Option<u64> {
    KEPT.lock().ok().and_then(|g| g[!office as usize])
}

/// Whether a pending line (load, sector entry) will be written: the lines run or will run (before EvLog::new).
fn wanted() -> bool {
    on() || crate::record::on() || crate::eventlog::on() || std::env::var("JA1_EVENTS").is_ok_and(|v| v == "1")
}

/// A load happened (the last call before a poll wins: Continue last day = a Quick Restore + `continue`).
/// `hash` = dayloop::fnv of the save bytes (None: not known): it names the `ev save` line that this load goes back to.
pub fn loaded(kind: &'static str, hash: Option<u64>) {
    if !wanted() {
        return;
    }
    if let Ok(mut g) = LOADED.lock() {
        *g = Some(Loaded { kind, hash, out: false });
    }
    // #143 part 3: the records of the world before the load give no line.
    ja1logic::trace::take_rolls();
    ja1logic::trace::take_grants();
}

thread_local! {
    /// The log of the open game window: `exit_flush` writes its open lines when the program ends inside the window.
    static OPEN: std::cell::Cell<*mut EvLog> = const { std::cell::Cell::new(std::ptr::null_mut()) };
}

/// The game window opens (`ev` = its log) or ends (null).
///
/// # Safety
/// `ev` keeps its place until the call with null.
pub unsafe fn window_log(ev: *mut EvLog) {
    OPEN.with(|o| o.set(ev));
}

/// #143 part 3: the program ends normally (`code` 0): the open lines of the window's log, once.
pub fn exit_flush(code: i32) {
    if code != 0 {
        return;
    }
    let p = OPEN.with(|o| o.replace(std::ptr::null_mut()));
    if !p.is_null() {
        // SAFETY: window_log. The program ends after this call, so no other code uses the log again.
        unsafe { (*p).flush() };
    }
}

/// The `ev load` line of a pending load, taken (empty = it is out already).
fn load_line(day: i32, sector: u8) -> Option<String> {
    LOADED.lock().ok()?.take().map(|l| if l.out { String::new() } else { l.line(day, sector) })
}

/// Insert #16426 part 1: a save file was written: `ev save <kind> day <N> hash <H>`, the kind words of `ev load` (`quick` =
/// QUICK.SAV, `day` = a Restore Game slot, `continue` = OFFICE.SAV and DAY.SAV). A failed write gives no line.
/// The line of a load before it comes first: a reader cuts from the load back to the newest save before it (#143).
/// `sector` = the world's sector, `hash` = dayloop::fnv of the save bytes.
pub fn saved(kind: &str, day: i32, sector: u8, hash: u64) {
    if on() {
        let load = LOADED.lock().ok().and_then(|mut g| {
            g.as_mut().filter(|l| !l.out).map(|l| {
                l.out = true;
                l.line(day, sector)
            })
        });
        if let Some(l) = load {
            out(&l);
        }
    }
    ev_out!("ev save {} day {} hash {:016x}", kind, day, hash);
}

/// A sector entry (Insert #15332 part 3): the library's sector entry or traverse setup ran (host.rs); the next poll
/// writes `ev enter sector S` with the world's current sector.
static ENTERED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A sector entry happened.
pub fn entered() {
    if wanted() {
        ENTERED.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Each interrupt contest that a soldier won since the last poll (a won contest can come and go between two polls).
fn interrupts(cur: &[Snap]) {
    for (a, sel) in ja1logic::trace::take_grants() {
        let a = a as usize;
        if a < SLOTS {
            ev_out!("ev interrupt {} during {} tile {}", who(a), who(sel as usize), cur[a].tile);
        }
    }
}

impl EvLog {
    pub fn new() -> EvLog {
        let err = std::env::var("JA1_EVENTS").is_ok_and(|v| v == "1");
        TO_STDERR.store(err, std::sync::atomic::Ordering::Relaxed);
        let on = err || crate::record::on() || crate::eventlog::on();
        ja1logic::trace::set_on(on);
        crate::eventlog::keep(crate::eventlog::on());
        ja1logic::trace::set_rolls(on);
        ON.store(on, std::sync::atomic::Ordering::Relaxed);
        TEAM.with(|t| *t.borrow_mut() = Team::default());
        EvLog { on, ..Default::default() }
    }

    /// #107 mod event_log is live (the H card MODS page): switched on in a run, the lines start at the next poll (a
    /// fresh compare, as at a new world buffer); switched off, the ring keeps no more lines.
    fn log_switch(&mut self) {
        let log = crate::eventlog::on();
        crate::eventlog::keep(log);
        TEAM.with(|t| {
            let mut t = t.borrow_mut();
            if log && !std::mem::replace(&mut t.log, log) {
                t.out.clear();
            }
            t.log = log;
        });
        if log && !self.on {
            self.on = true;
            self.snap = None;
            ja1logic::trace::set_on(true);
            ja1logic::trace::set_rolls(true);
            ON.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }

    /// Compares the world `w` with the last poll and prints the events between them.
    ///
    /// # Safety
    /// `w` is null or a bound library world whose buffers have the sizes of world.rs.
    pub unsafe fn poll(&mut self, w: *const Ja1World) {
        self.log_switch();
        if !self.on || w.is_null() || (*w).soldiers.is_null() || (*w).sector_state.is_null() {
            return;
        }
        let w = &*w;
        self.compare(w, load_line(w.day, w.cur_sector), ENTERED.swap(false, std::sync::atomic::Ordering::Relaxed));
    }

    /// `poll` with the line of a load and the flag of a sector entry since the last one.
    ///
    /// # Safety
    /// As in `poll`; `w.soldiers` and `w.sector_state` are not null.
    unsafe fn compare(&mut self, w: &Ja1World, load: Option<String>, entered: bool) {
        if load.is_some() {
            morning_lines(); // (they belong to the world before the load)
            self.blow_cut(); // (`loaded` drops records: the end of a blow can be one of them)
        }
        if let Some(l) = load.as_ref().filter(|l| !l.is_empty()) {
            out(l);
        }
        if load.is_some() {
            self.forget();
        }
        let sol = std::slice::from_raw_parts(w.soldiers as *const u8, SLOTS * REC);
        if entered {
            self.leave_sector();
            ev_out!("ev enter sector {}", w.cur_sector);
        }
        // (after the last lines of the old sector or world: they belong to the team before)
        TEAM.with(|t| t.borrow_mut().now = team_line(sol));
        if entered {
            morning_lines();
        }
        self.take_rolls();
        let st = std::slice::from_raw_parts(w.sector_state as *const u8, SECTORS * 9);
        let codes = if w.move_codes.is_null() { None } else { Some(std::slice::from_raw_parts(w.move_codes as *const u8, 2 * 3136)) };
        let water = |t: u16| {
            codes.is_some_and(|c| t < OFF_MAP && matches!(u16::from_le_bytes([c[2 * t as usize], c[2 * t as usize + 1]]), 5000 | 3600))
        };
        let cur: Vec<Snap> = (0..SLOTS)
            .map(|k| {
                let r = &sol[k * REC..(k + 1) * REC];
                let mut sees = [0; 40];
                sees.copy_from_slice(&r[0x13A..0x13A + 40]);
                let tile = u16::from_le_bytes([r[0x114], r[0x115]]);
                Snap {
                    tile,
                    hp: r[0x183],
                    hp_max: r[0x184],
                    wounds: r[0x185],
                    in_play: r[0x138],
                    shot: r[0x1BF],
                    target: u16::from_le_bytes([r[0x1E6], r[0x1E7]]),
                    ap: r[0x1A5],
                    gun: r[0],
                    rounds: r[1],
                    sees,
                    wet: water(tile),
                    task: u16::from_le_bytes([r[0x134], r[0x135]]),
                    pose: {
                        let a = 0x1E8 + 2 * r[0x1F3] as usize;
                        r.get(a..a + 2).map_or(0, |b| u16::from_le_bytes([b[0], b[1]]))
                    },
                    items: {
                        let mut it = [0u8; 24];
                        for i in 0..12 {
                            it[2 * i] = r[i * 12];
                            it[2 * i + 1] = r[i * 12 + 1];
                        }
                        it
                    },
                    attached: {
                        let mut it = [0u8; 24];
                        for i in (0..12).filter(|i| r[i * 12] != 0) {
                            it[2 * i] = r[i * 12 + 3];
                            it[2 * i + 1] = r[i * 12 + 4];
                        }
                        it
                    },
                }
            })
            .collect();
        let enemies: Vec<u8> = (0..SECTORS).map(|s| st[s * 9 + 1]).collect();
        let hand = if w.held.is_null() || *w.held == 0 {
            [(0, 0); 2]
        } else {
            [(*w.held, *w.held.add(1)), (*w.held.add(3), *w.held.add(4))]
        };
        self.polls += 1;
        // Another world buffer (the day end and the morning bind a second copy): a new start, no lines.
        if self.st_ptr != w.sector_state as usize {
            self.st_ptr = w.sector_state as usize;
            self.snap = None;
        }
        if self.quit.is_some_and(|q| self.polls > q.2 + 1) {
            self.flush_quit();
        }
        if entered && self.snap.is_some() {
            // #143 part 3: the soldiers of the new sector against themselves: no soldier line, but the fight, day,
            // sector and wage lines of this poll still come.
            self.snap = Some(cur.clone());
            self.foretold.clear();
            self.ap_mark = cur.iter().map(|s| s.ap).collect();
            self.dead = cur.iter().map(|c| c.in_play == 0 || c.hp == 0).collect();
        }
        let Some(prev) = self.snap.take() else {
            // (no poll before it to compare with: the item on the mouse keeps its owner, a new one has none)
            self.hand_moved(hand, &cur, &cur);
            if self.owned.is_empty() || load.is_some() {
                self.owned = (0..60).map(|s| st[s * 9] & 1).collect();
            }
            self.st = st.to_vec();
            self.day = self.day.or(Some(w.day));     // (a day that changes across a new buffer still gets its line)
            self.took.clear();
            self.foretold.clear();
            self.ap_mark = cur.iter().map(|s| s.ap).collect();
            self.dead = cur.iter().map(|c| c.in_play == 0 || c.hp == 0).collect();
            self.snap = Some(cur);
            if self.enemies.is_empty() || load.is_some() {
                self.enemies = enemies;
            }
            // Insert #16426 part 1: a load into a fight starts it with a line (its `ev turn` comes at the next poll);
            // a fight of the world before the load ends with no line.
            if load.is_some() {
                self.day = Some(w.day);
                self.wage = None;
                self.side = None;
                if w.combat != 0 {
                    ev_out!("ev combat on sector {}", w.cur_sector);
                }
            }
            self.combat = w.combat;
            self.fight = w.cur_sector;
            self.hit_by = vec![None; SLOTS];
            self.cause = vec![None; SLOTS];
            self.walk_from = vec![None; SLOTS];
            self.thrown.clear();
                return;
        };
        let by_gun = self.gun_wounds(&prev, &cur);
        // Fight start and end. (The end line comes after the wound and kill lines of this poll, #143.)
        let mut fight_over = false;
        if w.combat != self.combat {
            self.close_all(&cur);
            if w.combat != 0 {
                ev_out!("ev combat on sector {}", w.cur_sector);
            } else {
                fight_over = true;
            }
            self.combat = w.combat;
            self.fight = w.cur_sector;
            self.side = None;
        }
        self.interrupts_doors_stances(w, &prev, &cur, codes);
        // Turns: the side of the selected soldier.
        if w.combat != 0 {
            let side = match w.selected as usize {
                0..=7 => Some(true),
                40..=47 => Some(false),
                _ => None,
            };
            if side.is_some() && side != self.side {
                self.close_all(&cur);
                if side == Some(true) || self.side.is_none() {
                    self.turn += 1;
                }
                ev_out!("ev turn {} side {}", self.turn, if side == Some(true) { "merc" } else { "enemy" });
                self.side = side;
                for (m, s) in self.ap_mark.iter_mut().zip(cur.iter()) {
                    *m = s.ap;
                }
            }
        }
        // Insert #15712: a hit that armour stopped whole (hit_location gave 0) closes the attacker's open shot at that
        // soldier as a hit for 0, before a new Launch of its shooter closes it as a miss. When the
        // attack aimed at another soldier, it gives an `ev hit` line.
        for (by, j, id) in std::mem::take(&mut self.armour) {
            if let Some(i) = self.shots.iter().position(|s| s.victim == Some(j) && (s.by, s.id) == (by, id)) {
                let mut s = self.shots.remove(i);
                s.hp = cur[j].hp; // the health line "x->x": nothing came off
                self.result(&s, Some(cur[j].hp), &cur);
            } else if self.shots.iter().any(|s| (s.by, s.id) == (by, id)) {
                ev_out!("ev hit {} by {} hp {}->{} armor{}", who(j), who(by), cur[j].hp, cur[j].hp, id_tag(id));
            }
        }
        self.close_volleys(&cur);
        // Throws: a new Launch closes the thrower's open one. (A gun attack has its volley.)
        for k in 0..SLOTS {
            let (p, c) = (&prev[k], &cur[k]);
            if p.shot != 3 && c.shot == 3 && !self.volleys.iter().any(|v| v.by == k) {
                if let Some(i) = self.shots.iter().position(|s| s.by == k && !s.thrown) {
                    let s = self.shots.remove(i);
                    self.result(&s, None, &cur);
                }
                let victim = (0..SLOTS).find(|&j| j != k && cur[j].in_play != 0 && cur[j].tile == c.target);
                let hp = victim.map_or(0, |v| prev[v].hp);
                let id = self.thrown.iter().rfind(|t| t.0 == k).map(|t| t.1);
                self.shots.push(Shot {
                    id: id.unwrap_or(0), by: k, target: c.target, victim, hp, ap: self.ap_mark[k], thrown: id.is_some(), turn: self.turn, over: false,
                });
            }
        }
        self.thrown.clear();
        let from = self.hand.map(|h| h.ty);
        let back = self.hand_moved(hand, &prev, &cur);
        // Health: one line per change, so a reader keeps health, its total and the unbandaged wounds of each soldier without sums.
        // #143: take_damage_r writes the health, then calls the host (a poll), then writes the wounds. The bandaged part
        // stays the same in a damage, so the first poll can give the wounds; the second one then has nothing new.
        self.foretold.resize(SLOTS, None);
        for j in 0..SLOTS {
            let of = |s: &Snap| (s.hp, s.hp_max, s.wounds);
            let (was, now) = (of(&prev[j]), of(&cur[j]));
            if now == was {
                continue;
            }
            let told = self.foretold[j].take().unwrap_or(was);
            let mut line = now;
            if self.cause[j].is_some() && now.0 < was.0 && now.1 == told.1 {
                line.2 = told.2.wrapping_add(told.0.wrapping_sub(now.0));
                self.foretold[j] = Some(line);
            }
            if line != told {
                ev_out!("ev health {} {} {} {}", who(j), line.0, line.1, line.2);
            }
        }
        // Wounds of no gun attack: the attacker's open throw at this soldier, else a line with the attacker, if any (#143).
        for j in 0..SLOTS {
            let (p, c) = (&prev[j], &cur[j]);
            if by_gun[j] {
                self.cause[j] = None;
                continue;
            }
            if c.hp >= p.hp {
                continue; // (the drop can come in a later poll than its record)
            }
            let cause = self.cause[j].take();
            let (by, id) = (cause.and_then(|c| c.by), cause.map_or(0, |c| c.id));
            if let Some(i) = self.shots.iter().position(|s| s.victim == Some(j) && (Some(s.by), s.id) == (by, id)) {
                let s = self.shots.remove(i);
                self.result(&s, Some(c.hp), &cur);
            } else if let Some(Cause { by: Some(by), bullet: true, .. }) = cause {
                // (a bullet whose attack is not in the log: the log was off when it started)
                ev_out!("ev hit {} by {} hp {}->{}{}", who(j), who(by), p.hp, c.hp, id_tag(id));
            } else {
                // (#11186 item 2) a wound to 0 with no shot: the tile, so a death far away is found in the log.
                let tile = if c.hp == 0 { format!(" tile {}", c.tile) } else { String::new() };
                let by = by.map(|b| format!(" by {}", who(b))).unwrap_or_default();
                ev_out!("ev hurt {} hp {}->{}{}{}{}", who(j), p.hp, c.hp, tile, by, id_tag(id));
            }
        }
        // #143 part 4: a throw that is over did not wound the soldier it was aimed at.
        for s in self.shots.extract_if(.., |s| s.over).collect::<Vec<_>>() {
            self.result(&s, None, &cur);
        }
        for k in 0..SLOTS {
            let (p, c) = (&prev[k], &cur[k]);
            // Sightings: merc k of an enemy, enemy k of a merc.
            if c.in_play != 0 && c.tile < OFF_MAP {
                let range = if k < 8 { 40..48 } else if k >= 40 { 0..8 } else { 0..0 };
                for j in range {
                    let i = if k < 8 { j - 0x28 } else { j };
                    if p.sees[i] != 1 && c.sees[i] == 1 {
                        ev_out!("ev sees {} {}", who(k), who(j));
                        // Insert #16426 part 4: the tiles of both at this poll and their tile distance.
                        let t = cur[j].tile;
                        ev_out!("ev see {} tile {} {} tile {} dist {}", who(k), c.tile, who(j), t, ja1logic::ai::tile_distance(c.tile as i32, t as i32));
                    } else if p.sees[i] == 1 && c.sees[i] != 1 {
                        ev_out!("ev loses {} {}", who(k), who(j));
                    }
                }
            }
            // A new turn's AP: the base of the next shot line.
            if c.ap > p.ap {
                self.ap_mark[k] = c.ap;
            }
            // Rounds: the gun in the main hand is empty.
            if is_gun(c.gun) && c.gun == p.gun && p.rounds > 0 && c.rounds == 0 {
                ev_out!("ev ammo {} out item {}", who(k), c.gun);
            }
            if reloaded(p, c) {
                ev_out!("ev reload {} rounds {}", who(k), c.rounds);
            }
            // Walks: from the first step to the end of the turn, or to his death. A dead soldier does not walk.
            let alive = c.in_play != 0 && c.hp > 0 || !self.dead[k];
            if alive && p.tile != c.tile && p.tile < OFF_MAP && c.tile < OFF_MAP && self.walk_from[k].is_none() {
                self.walk_from[k] = Some(p.tile);
            }
            // (one line per death: the in-play byte and the health can drop to 0 in different polls)
            if c.in_play != 0 && c.hp > 0 {
                self.dead[k] = false;
            }
            // (#11186 item 3) a type's total in a merc's record rising = an item arrived (ground, stash or another merc);
            // his own item that comes back from the mouse is none.
            if k < 8 && c.in_play != 0 && (c.items, c.attached) != (p.items, p.attached) {
                let (pt, ct) = (item_totals(p), item_totals(c));
                for ty in 1..256 {
                    let own: u32 = (0..2).filter(|&h| ty == from[h] as usize).map(|h| back[h][k]).sum();
                    if ct[ty] > pt[ty] + own {
                        ev_out!("ev pickup {} item {} tile {}", who(k), ty, c.tile);
                    }
                }
            }
            if ((p.in_play != 0 && c.in_play == 0) || (p.hp > 0 && c.hp == 0)) && !self.dead[k] {
                self.dead[k] = true;
                self.walk(k, if c.tile < OFF_MAP { c } else { p });
                match self.hit_by[k] {
                    Some((a, id)) => ev_out!("ev kill {} by {} tile {}{}", who(k), who(a), c.tile, id_tag(id)),
                    None => ev_out!("ev kill {} tile {}", who(k), c.tile),
                }
                // (#11186 item 3) the items the dead soldier's record held at the poll before it died.
                for i in 0..12 {
                    let ty = p.items[2 * i];
                    if ty != 0 {
                        ev_out!("ev drop {} item {} tile {}", who(k), ty, p.tile);
                    }
                }
                self.hit_by[k] = None;
            }
        }
        if fight_over {
            ev_out!("ev combat off sector {}", w.cur_sector);
        }
        self.day_clock(w, st, &enemies);
        self.snap = Some(cur);
    }

    /// `Hand::moved` for the item `hand[0]` on the mouse, its attachment `hand[1]` and the records of two polls.
    fn hand_moved(&mut self, hand: [(u8, u8); 2], prev: &[Snap], cur: &[Snap]) -> [[u32; 8]; 2] {
        let total = |s: &[Snap], k: usize, ty: u8| item_totals(&s[k])[ty as usize];
        let mut back = [[0; 8]; 2];
        for ((h, (ty, q)), back) in self.hand.iter_mut().zip(hand).zip(&mut back) {
            if ty != 0 || h.ty != 0 {
                *back = h.moved(
                    ty,
                    q,
                    |k, ty| total(prev, k, ty).saturating_sub(total(cur, k, ty)),
                    |k, ty| total(cur, k, ty).saturating_sub(total(prev, k, ty)),
                );
            }
        }
        back
    }

    /// `ev interrupt`, `ev door` and `ev stance` (docs/events.md). All three read the world only.
    fn interrupts_doors_stances(&mut self, w: &Ja1World, prev: &[Snap], cur: &[Snap], codes: Option<&[u8]>) {
        interrupts(cur);
        // Doors: move code 1500 (closed) -> 25400 (open) at a tile (combat.md "Doors"); a new sector changes many tiles, so it gives no line.
        if let Some(c) = codes {
            let same = self.code_sector == Some(w.cur_sector) && self.codes.len() == c.len();
            if same && self.codes != c {
                let opened: Vec<usize> = (0..c.len() / 2)
                    .filter(|&t| {
                        let (a, b) = (&self.codes[2 * t..2 * t + 2], &c[2 * t..2 * t + 2]);
                        u16::from_le_bytes([a[0], a[1]]) == 1500 && u16::from_le_bytes([b[0], b[1]]) == 25400
                    })
                    .collect();
                if opened.len() <= 4 {
                    for t in opened {
                        let beside = |k: usize| {
                            let (a, b) = (cur[k].tile as i32, t as i32);
                            (a / 56 - b / 56).abs() <= 2 && (a % 56 - b % 56).abs() <= 2
                        };
                        let sel = w.selected as usize;
                        let by = (0..SLOTS).find(|&k| prev[k].task == t as u16).or((sel < SLOTS && beside(sel)).then_some(sel));
                        match by {
                            Some(k) => ev_out!("ev door {} tile {} open", who(k), t),
                            None => ev_out!("ev door tile {} open", t),
                        }
                    }
                }
            }
            if !same || self.codes != c {
                self.codes = c.to_vec();
                self.code_sector = Some(w.cur_sector);
            }
        }
        // Stances: a change of a living soldier on the map, in a fight.
        if w.combat != 0 {
            for k in (0..8).chain(40..SLOTS) {
                let (p, c) = (&prev[k], &cur[k]);
                if posture(w, p.pose) != posture(w, c.pose) && c.in_play != 0 && c.hp > 0 && c.tile < OFF_MAP {
                    ev_out!("ev stance {} posture {}", who(k), posture(w, c.pose));
                }
            }
        }
    }

    /// `ev clock H:MM` before the first day clock line of a new clock minute.
    fn stamp(&mut self, w: &Ja1World) {
        if self.clock != Some((w.clock_hour, w.clock_minute)) {
            self.clock = Some((w.clock_hour, w.clock_minute));
            ev_out!("ev clock {}:{:02}", w.clock_hour, w.clock_minute);
        }
    }

    /// The day clock lines between two polls: day, wage, gained / lost, enemy moves and waves.
    fn day_clock(&mut self, w: &Ja1World, st: &[u8], enemies: &[u8]) {
        // SAFETY: `accounts` is null or the world's Day accounts (more than 0x58 bytes).
        let wage = if w.accounts.is_null() { None } else { Some(unsafe { (w.accounts.add(0x54) as *const i32).read_unaligned() }) };
        if self.day.is_some_and(|d| d != w.day) {
            ev_out!("ev day {} sector {}", w.day, w.cur_sector);
            self.clock = None;
            self.took.clear();
        }
        self.day = Some(w.day);
        let now = (w.day, w.day_minutes);
        if self.first_st == 0 {
            self.first_st = w.sector_state as usize;
        }
        if self.first_st != w.sector_state as usize {
            self.wage = wage;
            self.st = st.to_vec();
            self.took.clear();
            return;
        }
        if self.wage.is_some() && wage.is_some() && wage != self.wage {
            self.stamp(w);
            ev_out!("ev wage {}", wage.unwrap());
        }
        self.wage = wage;
        let prev = std::mem::replace(&mut self.st, st.to_vec());
        if prev.len() == st.len() {
            for s in 0..60 {
                let (a, b) = (prev[s * 9] & 1, st[s * 9] & 1);
                if a != b && self.owned[s] != b {
                    self.owned[s] = b;
                    self.stamp(w);
                    ev_out!("ev {} sector {}", if b != 0 { "gained" } else { "lost" }, s);
                }
            }
        }
        // Enemy moves (op 311): a take and the puts of the same clock minute; an increase with no take is a wave.
        // Losses in a fight or a sector battle are no takes.
        let calm = w.combat == 0 && self.battle.is_none();
        self.took.retain(|t| (t.2, t.3) == now);
        // (records 0..60: the island and Santino's sector 60; the other records are no sectors.) A count that
        // changed in this buffer, against the count of the last line (a buffer filled with a copy gives none).
        let mut ups = Vec::new();
        for s in 0..61 {
            let (a, b) = (self.enemies[s], enemies[s]);
            if prev.len() != st.len() || prev[s * 9 + 1] == b || a == b {
                continue;
            }
            self.enemies[s] = b;
            if b < a && calm {
                self.took.push((s, a - b, now.0, now.1));
            } else if b > a {
                ups.push((s, a, b));
            }
        }
        for (s, a, b) in ups {
            {
                self.stamp(w);
                match self.took.iter_mut().find(|t| t.1 > 0) {
                    Some(t) => {
                        let n = (b - a).min(t.1);
                        t.1 -= n;
                        ev_out!("ev move src {} -> {} enemies {}", t.0, s, n);
                    }
                    None => ev_out!("ev wave sector {} enemies {}", s, b),
                }
            }
        }
    }

    /// The host ops of the day clock that the log reads (called before the poll of the same call): 261 natives_quit_msg,
    /// 332 battle_ui (0 = a sector battle starts, 8 = it ends) and 335 battle_msg (its sector).
    ///
    /// # Safety
    /// As in `poll`; `args` holds `nargs` values.
    /// Op 124 nearest_merc answered `d` for `slot` (play.rs cb_call): kept for the next DAY 4 `say` line.
    pub fn nearest(&mut self, slot: i32, d: i32) {
        self.near = Some((slot, d));
    }

    pub unsafe fn host_op(&mut self, w: *const Ja1World, op: i32, args: *const i32, nargs: i32) {
        self.log_switch();
        if !self.on || w.is_null() || (*w).sector_state.is_null() || nargs < 2 {
            return;
        }
        let w = &*w;
        if op == 54 && !w.soldiers.is_null() {
            let (slot, q) = ((*args).clamp(0, 47) as usize, *args.add(1) & 0xFF);
            let t = w.soldiers.add(slot * 0x200 + 0x114);
            let tile = u16::from_le_bytes([*t, *t.add(1)]);
            let near = self.near.take().filter(|n| n.0 as usize == slot).map(|n| n.1);
            ev_out!("{}", say_line(slot, q, tile, self.turn, near));
            return;
        }
        let st = std::slice::from_raw_parts(w.sector_state as *const u8, SECTORS * 9);
        let (a0, a1) = (*args, *args.add(1));
        let taps = |st: &[u8]| (0..60).map(|s| st[s * 9 + 3] as u32).sum::<u32>();
        let mines = |s: usize| if w.sectors.is_null() { 0 } else { *w.sectors.add(s * 0xB1 + 0xAF) };
        match op {
            261 if a1 <= 1 => {
                self.flush_quit();
                self.quit = Some((a0, taps(st), self.polls));
            }
            261 => {
                let (g, before) = self.quit.take().map(|q| (q.0, q.1)).unwrap_or((0, if self.st.len() == st.len() { taps(&self.st) } else { taps(st) }));
                self.stamp(w);
                ev_out!("ev quit guards {} tappers {}", g, before.saturating_sub(taps(st)));
            }
            332 if a0 == 0 => {
                self.battle = Some((st.to_vec(), (0..60).map(mines).collect(), None));
            }
            335 if a0 != 0 => {
                if let Some(b) = self.battle.as_mut() {
                    let s = (a1 - 1).clamp(0, 59) as usize;
                    b.2 = Some(s);
                    let t = &b.0[s * 9..s * 9 + 9];
                    let line = format!("ev battle sector {} guards {} tappers {} enemies {} mines {}", s, t[4], t[3], t[1], b.1[s]);
                    self.stamp(w);
                    ev_out!("{}", line);
                }
            }
            332 if a0 == 8 => {
                if let Some((_, _, Some(s))) = self.battle.take() {
                    let t = &st[s * 9..s * 9 + 9];
                    ev_out!("ev battle end sector {} guards {} tappers {} enemies {} owned {}", s, t[4], t[3], t[1], t[0] & 1);
                }
            }
            _ => {}
        }
    }

    /// Guards who quit with no tapper message after them.
    fn flush_quit(&mut self) {
        if let Some((g, _, _)) = self.quit.take() {
            ev_out!("ev quit guards {} tappers 0", g);
        }
    }

    /// The line of shot `s`: a hit (the target's health now `hp`) or a miss; the shooter's AP before and now.
    fn result(&mut self, s: &Shot, hp: Option<u8>, cur: &[Snap]) {
        let mut line = format!("ev shot {} -> ", who(s.by));
        match (s.victim, hp) {
            // Insert #15712: no health drop = armour took the whole hit (only `armour` closes a shot so).
            (Some(v), Some(h)) if h >= s.hp => line += &format!("{} hit 0 hp {}->{} armor", who(v), s.hp, h),
            (Some(v), Some(h)) => line += &format!("{} hit {} hp {}->{}", who(v), s.hp.saturating_sub(h), s.hp, h),
            (Some(v), None) => line += &format!("{} miss", who(v)),
            (None, _) => line += &format!("tile {} miss", s.target),
        }
        ev_out!("{} ap {}->{}{}{}", line, s.ap, cur[s.by].ap, if s.thrown { " throw" } else { "" }, id_tag(s.id));
        self.ap_mark[s.by] = cur[s.by].ap;
        for l in shot_rolls(&mut self.rolls, s.id) {
            out(&l);
        }
    }

    /// The gun wounds of this poll: each takes its part of the health its soldier lost. A wound of the soldier aimed at
    /// goes into its volley, one of another soldier gives an `ev hit` line. Returns the soldiers whose health change is so explained.
    fn gun_wounds(&mut self, prev: &[Snap], cur: &[Snap]) -> [bool; SLOTS] {
        let mut seen = [false; SLOTS];
        let fresh = std::mem::take(&mut self.fresh);
        let mut hp: Vec<u8> = prev.iter().map(|s| s.hp).collect();
        for (i, &(by, to, dmg, armour, id)) in fresh.iter().enumerate() {
            seen[to] = true;
            let was = hp[to];
            // (the last wound takes the rest: an enemy below 15 health falls to 0)
            hp[to] = if fresh[i + 1..].iter().any(|f| f.1 == to) {
                was.saturating_sub(dmg.clamp(0, 255) as u8).max(cur[to].hp.min(was))
            } else {
                cur[to].hp.min(was)
            };
            let now = hp[to];
            match self.volleys.iter_mut().find(|v| v.id == id) {
                Some(v) if v.victim == Some(to) && !v.told => v.wounds.push(Wound { dmg, armour, hp: (was, now) }),
                _ => ev_out!("ev hit {} by {} hp {}->{}{}{}", who(to), who(by), was, now, if now == was && armour { " armor" } else { "" }, id_tag(id)),
            }
        }
        seen
    }

    /// The volleys that end in this poll, and those whose line can come now: every bullet hit, or the target died (its
    /// line comes before the `ev kill` line).
    fn close_volleys(&mut self, cur: &[Snap]) {
        let mut open = vec![];
        for mut v in std::mem::take(&mut self.volleys) {
            let dead = v.victim.is_some_and(|j| cur[j].hp == 0);
            if v.done || !v.wounds.is_empty() && (v.wounds.len() >= v.n || dead) {
                self.tell(&mut v, cur);
            }
            if !v.done {
                open.push(v);
            }
        }
        self.volleys = open;
    }

    /// The `ev shot` line of a volley, with its roll lines: one per attack. The rolls that come after an early line (the
    /// target died, other pellets still fly) go: their `ev wound` lines have the numbers.
    fn tell(&mut self, v: &mut Volley, cur: &[Snap]) {
        if v.told {
            self.rolls.retain(|r| r.0 != v.id);
            return;
        }
        let ap = (v.ap, v.ap_end.unwrap_or(cur[v.by].ap));
        out(&volley_line(v, ap));
        if v.ap_end.is_none() {
            self.ap_mark[v.by] = ap.1; // (else the next attack set it)
        }
        for l in shot_rolls(&mut self.rolls, v.id) {
            out(&l);
        }
        v.told = true;
    }

    /// #143 part 2: `n` bullets of attack `id` of `by` stay in the gun (0xFF = all): its `ev held` line. An attack with no
    /// bullet out is no shot: no `ev shot` line, and its roll records go. Else it stays open until `Done`.
    fn held(&mut self, by: usize, n: usize, id: u32) {
        let Some(i) = self.volleys.iter().position(|v| v.id == id && !v.done) else { return };
        let v = &mut self.volleys[i];
        let n = n.min(v.n);
        if n == 0 {
            return;
        }
        v.n -= n;
        let all = v.n == 0;
        ev_out!("ev held {} n {}{}", who(by), n, id_tag(id));
        if all {
            self.volleys.remove(i);
            self.rolls.retain(|r| r.0 != id);
        }
    }

    /// #143: a `Hurt` record: the attacker of soldier `to`. Bleeding keeps the last attacker, because the wound came
    /// from him; other damage from nobody (a mine, water, a fall) clears it.
    fn hurt(&mut self, to: usize, by: u8, kind: u8, height: i32, id: u32) {
        let bullet = self.bullet.take().filter(|b| b.0 == by as usize && kind == 1).map(|b| (id, b.1));
        let by = Some(by as usize).filter(|&b| b < SLOTS);
        if to >= SLOTS {
            return;
        }
        let bleeding = by.is_none() && kind == 3 && height == 0x1356;
        if !bleeding {
            self.set_attacker(to, by.map(|b| (b, id)));
        }
        self.set_cause(to, Some(Cause { by, bullet: bullet.is_some(), id }));
        self.hurt = Some(to);
        self.rolls_push(bullet);
    }

    fn set_attacker(&mut self, to: usize, by: Option<(usize, u32)>) {
        self.hit_by.resize(SLOTS, None);
        self.hit_by[to] = by;
    }

    fn set_cause(&mut self, to: usize, c: Option<Cause>) {
        self.cause.resize(SLOTS, None);
        self.cause[to] = c;
    }

    fn rolls_push(&mut self, r: Option<(u32, ja1logic::trace::Roll)>) {
        if let Some(r) = r {
            if self.rolls.len() == ROLLS_WAIT {
                self.rolls.remove(0);
            }
            self.rolls.push(r);
        }
    }

    /// #107 slice 2 ROLLS: the library's roll records since the last poll.
    fn take_rolls(&mut self) {
        self.records(ja1logic::trace::take_rolls());
    }

    fn records(&mut self, records: Vec<ja1logic::trace::Roll>) {
        use ja1logic::trace::Roll;
        for r in records {
            if let Roll::Hurt { to, by, kind, height, id } = r {
                self.hurt(to as usize, by, kind, height, id);
                continue;
            }
            self.bullet = None;
            match r {
                Roll::Fire { by, n, at, target, ap, cost, id, .. } if (by as usize) < SLOTS => {
                    let by = by as usize;
                    // (the older attack goes on: its last bullet can still fly, and its `Done` comes)
                    for v in self.volleys.iter_mut().filter(|v| v.by == by && v.ap_end.is_none()) {
                        v.ap_end = Some(ap.clamp(0, 255) as u8);
                    }
                    let victim = Some(target as usize).filter(|&t| t < SLOTS);
                    self.ap_mark.resize(SLOTS, 0);
                    self.ap_mark[by] = (ap - cost).clamp(0, 255) as u8; // (the base of a throw after it)
                    self.volleys.push(Volley {
                        id, by, target: at as u16, victim, fired: n as usize, n: n as usize, ap: ap.clamp(0, 255) as u8, ap_end: None, wounds: vec![], told: false,
                        done: false, born: self.polls,
                    });
                }
                Roll::Held { by, n, id } => {
                    self.held(by as usize, n as usize, id);
                    continue;
                }
                Roll::Done { by, id } => {
                    for v in self.volleys.iter_mut().filter(|v| v.by == by as usize && v.id <= id) {
                        v.done = true;
                    }
                    continue;
                }
                Roll::Blow { .. } => {
                    self.blow_cut();
                    self.blow = Some(r);
                    HOLD.with(|h| *h.borrow_mut() = Some(vec![]));
                    continue;
                }
                Roll::BlowEnd { ap, .. } => {
                    self.end_blow(ap);
                    continue;
                }
                Roll::ThrowEnd { id } => {
                    for s in self.shots.iter_mut().filter(|s| s.id == id) {
                        s.over = true;
                    }
                    continue;
                }
                _ => {}
            }
            if let Some(l) = event_line(&r) {
                if matches!(r, Roll::Repair { .. }) {
                    MORNING.with(|m| m.borrow_mut().push(l));
                    continue;
                }
                out(&l);
                if let Roll::Throw { by, id, .. } = r {
                    self.thrown.push((by as usize, id));
                }
                continue;
            }
            match r {
                Roll::Hit { id, .. } | Roll::Pellet { id, .. } => self.rolls_push(Some((id, r))),
                Roll::Dmg { by, .. } => self.bullet = Some((by as usize, r)),
                Roll::Loc { to, .. } if (to as usize) < SLOTS => self.location(r, to as usize),
                _ => {} // (event_line wrote it)
            }
        }
    }

    /// #143 part 5: the open blow, if any, is over with AP `ap`: its `ev melee` line, then the lines of its damage.
    fn end_blow(&mut self, ap: i32) {
        let Some(b) = self.blow.take() else { return };
        let held = HOLD.with(|h| h.borrow_mut().take()).unwrap_or_default();
        for l in melee_line(&b, ap).into_iter().chain(held) {
            out(&l);
        }
        if let ja1logic::trace::Roll::Blow { by, .. } = b {
            if let Some(m) = self.ap_mark.get_mut(by as usize) {
                *m = ap.clamp(0, 255) as u8; // (the base of a throw after it)
            }
        }
    }

    /// A hit location record of soldier `to`: its `ev wound` line, and the hit for the shot lines. With no `Hurt` record
    /// before it (the shots at a squad that leaves the sector, leave.rs) nobody is the attacker.
    fn location(&mut self, r: ja1logic::trace::Roll, to: usize) {
        let ja1logic::trace::Roll::Loc { armour, dmg_out, .. } = r else { return };
        let cause = self.hurt.take().filter(|&h| h == to).and_then(|h| self.cause[h]);
        if cause.is_none() {
            self.set_attacker(to, None);
            self.set_cause(to, None);
        }
        let (by, id) = (cause.and_then(|c| c.by), cause.map_or(0, |c| c.id));
        let gun = by.filter(|_| cause.is_some_and(|c| c.bullet));
        if let Some(l) = wound_line(&r, gun, id) {
            out(&l);
        }
        self.rolls_push(gun.map(|_| (id, r)));
        if let Some(b) = gun.filter(|_| self.volleys.iter().any(|v| v.id == id)) {
            self.fresh.push((b, to, dmg_out, armour > 0, id));
        } else if let (Some(b), 0, true) = (by, dmg_out, armour > 0) {
            self.armour.push((b, to, id));
        }
        if dmg_out == 0 {
            self.set_cause(to, None); // (no health drop comes)
        }
    }

    /// The end of a turn or a fight: the open shots are misses; the walk lines of the turn.
    fn close_all(&mut self, cur: &[Snap]) {
        for s in std::mem::take(&mut self.shots) {
            // (#143 part 4: an interrupt can change the side while the item flies or explodes: its wounds still come)
            if s.thrown && !s.over && self.turn < s.turn + 2 {
                self.shots.push(s);
            } else {
                self.result(&s, None, cur);
            }
        }
        // (a volley whose record came in this poll belongs to the turn that starts now)
        let (new, old): (Vec<_>, Vec<_>) = std::mem::take(&mut self.volleys).into_iter().partition(|v| v.born + 1 == self.polls && !v.done);
        for mut v in old {
            self.tell(&mut v, cur);
        }
        self.rolls.retain(|r| new.iter().any(|v| v.id == r.0));
        self.volleys = new;
        self.armour.clear();
        for (k, c) in cur.iter().enumerate() {
            self.walk(k, c);
        }
    }

    /// The open `ev walk` line of soldier `k`, who stands at `c`.
    fn walk(&mut self, k: usize, c: &Snap) {
        if let Some(f) = self.walk_from.get_mut(k).and_then(|f| f.take()) {
            if c.tile != f && c.tile < OFF_MAP {
                ev_out!("ev walk {} {} -> {}{}", who(k), f, c.tile, if c.wet { " water" } else { "" });
            }
        }
    }

    /// An open blow whose end record does not come: the AP of its start.
    fn blow_cut(&mut self) {
        if let Some(ja1logic::trace::Roll::Blow { ap, .. }) = self.blow {
            self.end_blow(ap);
        }
    }

    /// Every open line, also of an attack whose record came in the last poll.
    fn end_all(&mut self, cur: &[Snap]) {
        self.blow_cut();
        for v in self.volleys.iter_mut() {
            v.done = true;
        }
        for s in self.shots.iter_mut() {
            s.over = true;
        }
        self.close_all(cur);
    }

    /// #143 part 3: the squad goes into another sector: the open lines of the old one, from its last snapshot; nothing
    /// of its soldiers (walks, attackers, wounds) goes on.
    fn leave_sector(&mut self) {
        self.take_rolls();
        if let Some(old) = self.snap.take() {
            interrupts(&old);
            self.end_all(&old);
            self.snap = Some(old);
        }
        // (a fight of the old sector ends there; one that goes on in the new sector gets its own `ev combat on`)
        if self.combat != 0 {
            ev_out!("ev combat off sector {}", self.fight);
            self.combat = 0;
            self.side = None;
        }
        self.fresh.clear();
        self.rolls.clear();
        self.thrown.clear();
        (self.bullet, self.hurt) = (None, None);
        self.hit_by = vec![None; SLOTS];
        self.cause = vec![None; SLOTS];
        self.walk_from = vec![None; SLOTS];
    }

    /// Insert #16426 part 1: a load replaces the world. The next poll takes a new snapshot with no difference lines;
    /// the open shots, rolls, armour hits, sector battle and enemy takes of the world before give no line.
    fn forget(&mut self) {
        self.snap = None;
        self.hand = Default::default();
        self.shots.clear();
        self.volleys.clear();
        self.fresh.clear();
        self.rolls.clear();
        self.bullet = None;
        self.hurt = None;
        self.cause.clear();
        self.armour.clear();
        self.thrown.clear();
        self.took.clear();
        self.battle = None;
        self.quit = None;
        self.combat = 0;
        self.first_st = 0; // (a load gives the world new buffers: the day clock runs in the new one)
    }

    /// The open shots and walks at the end of a run.
    pub fn flush(&mut self) {
        self.take_rolls();
        morning_lines();
        self.flush_quit();
        if let Some(cur) = self.snap.clone() {
            self.end_all(&cur);
        }
    }

    /// `flush` of a copy, at a `--serve` sync: the run goes on, so its next merc line still gets its team line.
    pub fn flush_copy(&self) {
        let out = TEAM.with(|t| t.borrow().out.clone());
        self.clone().flush();
        TEAM.with(|t| t.borrow_mut().out = out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ja1logic::trace::Roll;

    thread_local! {
        /// The lines that `out` got in this test.
        pub static LINES: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(vec![]) };
    }

    /// A world of 48 soldiers (health 75, in play, tile 100 + slot) with its log; `step` = records, then changes of the
    /// health, then a poll: the lines it gave.
    struct Scene {
        w: Box<Ja1World>,
        sol: Vec<u8>,
        st: Vec<u8>,
        e: EvLog,
    }

    impl Scene {
        fn new() -> Scene {
            let (mut sol, mut st) = (vec![0u8; SLOTS * REC], vec![0u8; SECTORS * 9]);
            for k in 0..SLOTS {
                let r = &mut sol[k * REC..(k + 1) * REC];
                (r[0x138], r[0x183], r[0x184], r[0x114]) = (1, 75, 75, 100 + k as u8);
            }
            // SAFETY: a plain C struct of pointers and numbers; null pointers = not there.
            let mut w: Box<Ja1World> = Box::new(unsafe { std::mem::zeroed() });
            w.soldiers = sol.as_mut_ptr() as *mut _;
            w.sector_state = st.as_mut_ptr() as *mut _;
            let mut s = Scene { w, sol, st, e: EvLog { on: true, ..Default::default() } };
            s.step(vec![], &[]);
            s
        }

        fn step(&mut self, records: Vec<Roll>, hp: &[(usize, u8)]) -> Vec<String> {
            self.step_at(records, hp, None, false)
        }

        /// `step` with a load (its line) or a sector entry before the poll.
        /// The lines without their ` id N` (most tests are not about it).
        fn step_at(&mut self, records: Vec<Roll>, hp: &[(usize, u8)], load: Option<&str>, entered: bool) -> Vec<String> {
            let l = self.step_ids(records, hp, load, entered);
            l.into_iter().map(|x| x.rsplit_once(" id ").map_or(x.clone(), |c| c.0.into())).collect()
        }
        fn step_ids(&mut self, records: Vec<Roll>, hp: &[(usize, u8)], load: Option<&str>, entered: bool) -> Vec<String> {
            LINES.with(|l| l.borrow_mut().clear());
            self.e.records(records);
            for &(k, h) in hp {
                self.sol[k * REC + 0x183] = h;
            }
            self.w.soldiers = self.sol.as_mut_ptr() as *mut _;
            self.w.sector_state = self.st.as_mut_ptr() as *mut _;
            unsafe { self.e.compare(&self.w, load.map(|l| l.into()), entered) };
            LINES.with(|l| l.borrow().iter().filter(|x| !x.starts_with("ev health")).cloned().collect())
        }
    }

    impl Scene {
        fn put(&mut self, k: usize, at: usize, v: &[u8]) {
            self.sol[k * REC + at..k * REC + at + v.len()].copy_from_slice(v);
        }
        fn tile(&mut self, k: usize, t: u16) {
            self.put(k, 0x114, &t.to_le_bytes());
        }
        /// The lines of a poll with no record and no health change.
        fn look(&mut self) -> Vec<String> {
            self.step(vec![], &[])
        }
    }

    /// `ev team`: before the first merc line after a scope line and after a change of the team, and at no other time.
    #[test]
    fn the_team_line_comes_before_a_merc_line() {
        let mut s = Scene::new();
        let hire = |s: &mut Scene, k: usize, p: u8, n: &[u8]| {
            s.put(k, 0x16E, &[0; 9]);
            s.put(k, 0x16E, n);
            s.put(k, 0x179, &[p]);
        };
        hire(&mut s, 0, 12, b"Fox");
        hire(&mut s, 1, 7, b"Dr. Q");
        assert!(s.look().is_empty(), "no merc line, no team line");
        let old = "ev team 0:12:FOX 1:7:DR._Q";
        assert_eq!(s.step(vec![], &[(0, 70)]), [old, "ev hurt merc 0 hp 75->70"]);
        assert_eq!(s.step(vec![], &[(0, 65), (42, 60)]), ["ev hurt merc 0 hp 70->65", "ev hurt enemy 42 hp 75->60"]);
        // A sync writes the open lines of a copy: the run's own next line gets its team line all the same.
        s.step_at(vec![], &[], None, true);
        s.tile(0, 150);
        s.look();
        for _ in 0..2 {
            LINES.with(|l| l.borrow_mut().clear());
            s.e.flush_copy();
            assert_eq!(LINES.with(|l| l.borrow().clone()), [old, "ev walk merc 0 100 -> 150"]);
        }
        // Fox leaves (team_compact): Dr. Q has slot 0. The open lines of the old sector keep the old team.
        s.tile(0, 200);
        hire(&mut s, 0, 7, b"Dr. Q");
        hire(&mut s, 1, 99, b"");
        assert_eq!(s.step_at(vec![], &[], None, true), [old, "ev walk merc 0 100 -> 150", "ev enter sector 0"]);
        assert_eq!(s.step(vec![], &[(0, 60)]), ["ev team 0:7:DR._Q", "ev hurt merc 0 hp 65->60"]);
        // A load: again, also with the same team.
        assert_eq!(s.step_at(vec![], &[], Some("ev load quick day 1 sector 0"), false), ["ev load quick day 1 sector 0"]);
        assert_eq!(s.step(vec![], &[(0, 50)]), ["ev team 0:7:DR._Q", "ev hurt merc 0 hp 60->50"]);
    }

    #[test]
    fn load_lines() {
        let l = |kind, hash| Loaded { kind, hash, out: false }.line(3, 49);
        assert_eq!(l("quick", Some(0xAB)), "ev load quick day 3 sector 49 hash 00000000000000ab");
        assert_eq!(l("continue", None), "ev load continue day 3 sector 49");
        assert_eq!(l("new", None), "ev new day 3 sector 49");
    }

    /// #143 part 3: rounds that go into a gun are a reload, never a pickup; a jam, a clear and a change of hands are none.
    #[test]
    fn a_reload_is_no_pickup() {
        let mut s = Scene::new();
        let mut gun = |v: &[u8], more: &[u8]| {
            s.put(0, 0, v);
            s.put(0, 12, more);
            s.look()
        };
        assert_eq!(gun(&[3, 0], &[0, 0]), ["ev pickup merc 0 item 3 tile 100"]);
        assert_eq!(gun(&[3, 6], &[0, 0]), ["ev reload merc 0 rounds 6"], "an empty gun");
        assert_eq!(gun(&[3, 10], &[0, 0]), ["ev reload merc 0 rounds 10"], "a gun with 6 rounds");
        assert!(gun(&[3, 246], &[0, 0]).is_empty(), "a jam");
        assert!(gun(&[3, 10], &[0, 0]).is_empty(), "a clear");
        assert!(gun(&[3, 9], &[0, 0]).is_empty(), "a shot");
        assert_eq!(gun(&[3, 0], &[0, 0]), ["ev ammo merc 0 out item 3"]);
        assert_eq!(gun(&[3, 0], &[3, 12]), ["ev pickup merc 0 item 3 tile 100"], "a second gun of the type");
        assert!(gun(&[3, 12], &[3, 0]).is_empty(), "the two guns change places");
        // Ammo and other stacks keep their count, and are no gun in the hand.
        assert_eq!(gun(&[56, 1], &[3, 0]), ["ev pickup merc 0 item 56 tile 100"]);
        assert_eq!(gun(&[56, 3], &[3, 0]), ["ev pickup merc 0 item 56 tile 100"]);
    }

    /// Insert #17281 part 3: an item that goes from a merc to the mouse and back is no pickup; one from the ground or
    /// from another merc is.
    #[test]
    fn an_item_drag_is_no_pickup() {
        let mut s = Scene::new();
        let mut hand = vec![0u8; 12];
        s.w.held = hand.as_mut_ptr();
        // merc 0: entries 0 and 1; merc 1: entry 0; then the mouse (type, number).
        let mut go = |a: [u8; 2], b: [u8; 2], other: [u8; 2], m: [u8; 2]| {
            s.put(0, 0, &a);
            s.put(0, 12, &b);
            s.put(1, 0, &other);
            hand[..2].copy_from_slice(&m);
            s.w.held = hand.as_mut_ptr();
            s.look()
        };
        const NO: [u8; 2] = [0, 0];
        let line = |k: u8, ty: u8| vec![format!("ev pickup merc {k} item {ty} tile {}", 100 + k)];
        let none: Vec<String> = vec![];
        assert_eq!(go([3, 9], [56, 5], NO, NO).len(), 2, "the start");
        // A gun out, some polls, and back into another pocket.
        assert_eq!(go(NO, [56, 5], NO, [3, 9]), none);
        assert_eq!(go(NO, [56, 5], NO, [3, 9]), none);
        assert_eq!(go([3, 9], [56, 5], NO, NO), none, "the gun back");
        // The gun out; it changes places with the stack; the stack goes into the free pocket.
        assert_eq!(go(NO, [56, 5], NO, [3, 9]), none);
        assert_eq!(go(NO, [3, 9], NO, [56, 5]), none, "a change of places");
        assert_eq!(go([56, 5], [3, 9], NO, NO), none);
        // Two of the stack one by one, back one by one.
        assert_eq!(go([56, 4], [3, 9], NO, [56, 1]), none);
        assert_eq!(go([56, 3], [3, 9], NO, [56, 2]), none);
        assert_eq!(go([56, 4], [3, 9], NO, [56, 1]), none);
        assert_eq!(go([56, 5], [3, 9], NO, NO), none);
        // To another merc, and back from him: each is a pickup.
        assert_eq!(go([56, 5], NO, NO, [3, 9]), none);
        assert_eq!(go([56, 5], NO, [3, 9], NO), line(1, 3), "a trade");
        assert_eq!(go([56, 5], NO, NO, [3, 9]), none);
        assert_eq!(go([56, 5], [3, 9], NO, NO), line(0, 3), "a trade back");
        // To the ground, and up again over the mouse.
        assert_eq!(go([56, 5], NO, NO, [3, 9]), none);
        assert_eq!(go([56, 5], NO, NO, NO), none, "a drop");
        assert_eq!(go([56, 5], NO, NO, [3, 9]), none);
        assert_eq!(go([56, 5], [3, 9], NO, NO), line(0, 3), "from the ground");
        // 1 of his own and 2 from the ground on the mouse: his record gets 3, so 2 are new.
        assert_eq!(go([56, 4], [3, 9], NO, [56, 1]), none);
        assert_eq!(go([56, 4], [3, 9], NO, [56, 3]), none);
        assert_eq!(go([56, 7], [3, 9], NO, NO), line(0, 56), "a mixed stack");
        // His item stays on the mouse, and the same type comes straight into his record.
        assert_eq!(go([56, 6], [3, 9], NO, [56, 1]), none);
        assert_eq!(go([56, 7], [3, 9], NO, [56, 1]), line(0, 56), "a direct pickup");
    }

    /// Insert #17281 part 5: the count per owner over two mercs, and over a stack that is part his and part from the ground.
    #[test]
    fn the_owners_of_a_mixed_stack() {
        // (`t` = the number of merc 0 and 1 before and after; the mouse has `n` of type 56 after it)
        fn go(h: &mut Hand, n: u8, t: [(u32, u32); 2]) -> [u32; 2] {
            let v = |k: usize| t.get(k).copied().unwrap_or((0, 0));
            let b = h.moved(56, n, |k, ty| if ty == 56 { v(k).0.saturating_sub(v(k).1) } else { 0 },
                            |k, ty| if ty == 56 { v(k).1.saturating_sub(v(k).0) } else { 0 });
            assert_eq!(b[2..], [0; 6]);
            [b[0], b[1]]
        }
        // One of each merc; one goes down while both rise: only the first is a put-back.
        let mut h = Hand::default();
        go(&mut h, 1, [(3, 2), (3, 3)]);
        go(&mut h, 2, [(2, 2), (3, 2)]);
        assert_eq!(h.own[..2], [1, 1]);
        assert_eq!(go(&mut h, 1, [(2, 3), (2, 3)]), [1, 0]);
        // His one and two of the ground: he gets his one back, and the rest is new for him.
        let mut h = Hand::default();
        go(&mut h, 1, [(3, 2), (0, 0)]);
        go(&mut h, 3, [(2, 2), (0, 0)]);
        assert_eq!(go(&mut h, 2, [(2, 3), (0, 0)]), [1, 0]);
        assert_eq!(h.own[0], 0);
        // Both lose one, and the mouse gets one: it has one owner.
        let mut h = Hand::default();
        go(&mut h, 1, [(3, 2), (3, 2)]);
        assert_eq!(h.own[..2], [1, 0]);
        assert_eq!([units(0, 5), units(3, 9), units(56, 0), units(56, 5)], [0, 1, 1, 5]);
    }

    /// The repairs of the morning wait for the sector entry; a load or the end of the program writes them before.
    #[test]
    fn morning_repairs_come_at_the_sector_start() {
        let fix = || vec![Roll::Repair { by: 0, to: 0, item: 3, cond: (10, 44), points: 34, jam: false }];
        let line = "ev repair merc 0 for merc 0 item 3 cond 10->44 points 34";
        let mut s = Scene::new();
        assert!(s.step(fix(), &[]).is_empty(), "the line waits");
        assert!(s.look().is_empty());
        assert_eq!(s.step_at(vec![], &[], None, true), ["ev enter sector 0", line]);
        assert_eq!(s.step_at(vec![], &[], None, true), ["ev enter sector 0"], "once");
        s.step(fix(), &[]);
        assert_eq!(s.step_at(vec![], &[], Some("ev load day day 1"), false), [line, "ev load day day 1"]);
        s.step(fix(), &[]);
        LINES.with(|l| l.borrow_mut().clear());
        s.e.flush();
        assert_eq!(LINES.with(|l| l.borrow().clone()), [line]);
    }

    /// #143: an attachment that goes from a gun into a pocket, and a gun with its attachment over the mouse, are no pickup;
    /// a gun from the ground brings both.
    #[test]
    fn an_attachment_is_an_item() {
        let mut s = Scene::new();
        let mut hand = vec![0u8; 12];
        s.w.held = hand.as_mut_ptr();
        // merc 0: entries 0 and 1, then the mouse, each (type, number, condition, attachment, its number).
        let mut go = |a: [u8; 5], b: [u8; 5], m: [u8; 5]| {
            s.put(0, 0, &a);
            s.put(0, 12, &b);
            hand[..5].copy_from_slice(&m);
            s.w.held = hand.as_mut_ptr();
            s.look()
        };
        const NO: [u8; 5] = [0; 5];
        const GUN: [u8; 5] = [3, 9, 90, 0, 0];
        const WITH: [u8; 5] = [3, 9, 90, 60, 1];
        const PART: [u8; 5] = [60, 1, 80, 0, 0];
        let none: Vec<String> = vec![];
        let got = |ty: &[u8]| ty.iter().map(|t| format!("ev pickup merc 0 item {t} tile 100")).collect::<Vec<_>>();
        assert_eq!(go(WITH, NO, NO), got(&[3, 60]), "the start");
        assert_eq!(go(GUN, NO, PART), none, "off the gun");
        assert_eq!(go(GUN, PART, NO), none, "into a pocket");
        assert_eq!(go(GUN, NO, PART), none);
        assert_eq!(go(WITH, NO, NO), none, "on the gun again");
        assert_eq!(go(NO, NO, WITH), none, "the gun with it on the mouse");
        assert_eq!(go(NO, WITH, NO), none, "into a pocket");
        assert_eq!(go(NO, NO, WITH), none);
        assert_eq!(go(NO, NO, NO), none, "a drop");
        assert_eq!(go(NO, NO, WITH), none);
        assert_eq!(go(WITH, NO, NO), got(&[3, 60]), "from the ground");
        assert_eq!(go(GUN, NO, NO), none);
        assert_eq!(go(GUN, NO, PART), none);
        assert_eq!(go(WITH, NO, NO), got(&[60]), "a part from the ground, onto the gun");
        // Bytes that stay behind in an empty entry are no item.
        assert_eq!(go([0, 0, 0, 60, 1], NO, NO), none);
        assert_eq!(go(NO, NO, NO), none);
        assert_eq!(go([0, 0, 0, 60, 1], NO, NO), none);
    }

    /// #143: one health line per damage: the poll between the health and the wounds byte gives the full line.
    #[test]
    fn one_health_line_per_wound() {
        let mut s = Scene::new();
        s.put(6, 0x185, &[5]); // (health 75 of 75: the wounds byte alone, for a bandaged part that is not 0)
        s.look();
        let mut go = |records: Vec<Roll>, hp: u8, wounds: u8| {
            s.put(6, 0x185, &[wounds]);
            s.step(records, &[(6, hp)]);
            LINES.with(|l| l.borrow().iter().filter(|x| x.starts_with("ev health")).cloned().collect::<Vec<_>>())
        };
        let hit = || vec![hurt(6, 41, 3, 0)];
        let none: Vec<String> = vec![];
        assert_eq!(go(hit(), 65, 5), ["ev health merc 6 65 75 15"]);
        assert_eq!(go(vec![], 65, 5), none, "a second poll inside the damage");
        assert_eq!(go(vec![], 65, 15), none, "the wounds byte comes");
        assert_eq!(go(vec![], 65, 9), ["ev health merc 6 65 75 9"], "a bandage");
        // Two damages, the second before the poll that shows the wounds of the first.
        assert_eq!(go(hit(), 60, 9), ["ev health merc 6 60 75 14"]);
        assert_eq!(go(hit(), 50, 14), ["ev health merc 6 50 75 24"]);
        assert_eq!(go(vec![], 50, 24), none);
        // Other wounds than the sum: the world is right.
        assert_eq!(go(hit(), 40, 24), ["ev health merc 6 40 75 34"]);
        assert_eq!(go(vec![], 40, 0), ["ev health merc 6 40 75 0"]);
        // No damage record: the line has the world's bytes.
        assert_eq!(go(vec![], 30, 0), ["ev health merc 6 30 75 0"]);
    }

    /// #143: a kill that ends the fight comes before the end of the fight.
    #[test]
    fn the_fight_ends_after_its_last_kill() {
        let mut s = Scene::new();
        s.w.combat = 1;
        s.look();
        s.w.combat = 0;
        let l = s.step(vec![hurt(43, 2, 3, 0)], &[(43, 0)]);
        let at = |t: &str| l.iter().position(|x| x.starts_with(t)).unwrap_or_else(|| panic!("no {t}: {l:?}"));
        assert!(at("ev hurt enemy 43") < at("ev kill enemy 43") && at("ev kill enemy 43") < at("ev combat off"), "{l:?}");
        assert_eq!(l.iter().filter(|x| x.starts_with("ev combat off")).count(), 1);
        assert!(s.look().is_empty());
    }

    /// Insert #17281 part 3: a load forgets the owner of the item on the mouse; a new world buffer does not.
    #[test]
    fn the_mouse_item_over_a_load() {
        for (load, lines) in [(Some("ev load day day 1"), 1), (None, 0)] {
            let mut s = Scene::new();
            let mut hand = vec![0u8; 12];
            s.w.held = hand.as_mut_ptr();
            s.put(0, 0, &[3, 9]);
            s.look();
            s.put(0, 0, &[0, 0]);
            hand[..2].copy_from_slice(&[3, 9]);
            s.w.held = hand.as_mut_ptr();
            assert!(s.look().is_empty());
            s.e.st_ptr = 1; // another buffer
            s.step_at(vec![], &[], load, false);
            s.put(0, 0, &[3, 9]);
            hand[0] = 0;
            s.w.held = hand.as_mut_ptr();
            assert_eq!(s.look().len(), lines, "{load:?}");
        }
    }

    /// #143 part 3: a sector entry ends the old sector's lines, and the change of soldiers gives none; the sector table,
    /// the day and the wage of the same poll keep theirs.
    #[test]
    fn a_sector_entry() {
        let mut s = shot_first();
        s.tile(1, 110);
        s.step(vec![fire(1, 42, 1)], &[]);
        s.tile(0, 2000);
        s.tile(1, 2001);
        s.put(0, 0, &[3, 9]);
        s.st[9] = 1;
        s.w.day += 1;
        s.w.cur_sector = 7;
        s.e.combat = 1;
        let l = s.step_at(vec![], &[(41, 0), (43, 20)], None, true);
        assert_eq!(l, ["ev shot merc 1 -> enemy 42 miss ap 20->0", "ev walk merc 1 101 -> 110", "ev combat off sector 0", "ev enter sector 7", "ev day 1 sector 7",
                       "ev clock 0:00", "ev gained sector 1"]);
        // Nothing of the old sector goes on: no walk, no attacker, no dead soldier.
        assert_eq!(s.step(vec![], &[(41, 75)]), Vec::<String>::new());
        assert_eq!(s.step(vec![], &[(41, 0)]), ["ev hurt enemy 41 hp 75->0 tile 141", "ev kill enemy 41 tile 141"]);
        s.tile(0, 2002);
        s.look();
        s.e.flush();
        LINES.with(|l| assert_eq!(l.borrow().last().unwrap(), "ev walk merc 0 2000 -> 2002"));
    }

    /// #143 part 3: a load drops the open lines; with a sector entry after it, both lines come and nothing else. The day
    /// clock runs on in the buffer of the loaded world.
    #[test]
    fn a_load_then_an_entry() {
        let mut s = shot_first();
        s.tile(1, 110);
        s.step(vec![fire(1, 42, 1)], &[]);
        s.st = vec![0u8; SECTORS * 9];
        s.tile(1, 3000);
        let l = s.step_at(vec![], &[(42, 0)], Some("ev load continue day 0"), true);
        assert_eq!(l, ["ev load continue day 0", "ev enter sector 0"]);
        assert!(s.look().is_empty());
        s.st[9] = 1;
        assert_eq!(s.look(), ["ev clock 0:00", "ev gained sector 1"]);
        s.e.flush();
        assert!(!LINES.with(|l| l.borrow().iter().any(|x| x.starts_with("ev walk") || x.starts_with("ev shot"))));
    }

    /// #143 part 3: a soldier's walk line comes before his kill line; a dead soldier does not walk.
    #[test]
    fn a_walk_ends_at_the_death() {
        let mut s = Scene::new();
        s.tile(41, 142);
        s.tile(42, 150);
        assert!(s.look().is_empty());
        s.tile(41, 143);
        let l = s.step(vec![hurt(41, 0, 1, 1500)], &[(41, 0)]);
        assert_eq!(l[l.len() - 2..], ["ev walk enemy 41 141 -> 143", "ev kill enemy 41 by merc 0 tile 143"]);
        s.tile(41, 144);
        assert!(s.look().is_empty());
        LINES.with(|l| l.borrow_mut().clear());
        s.e.flush();
        LINES.with(|l| assert_eq!(*l.borrow(), ["ev walk enemy 42 142 -> 150"]));
    }

    /// #143 part 3: the end of the window writes the open lines once, also those of the last poll.
    #[test]
    fn the_window_end_writes_the_open_lines_once() {
        let mut s = Scene::new();
        s.tile(0, 105);
        s.step(vec![fire(0, 41, 1)], &[]);
        LINES.with(|l| l.borrow_mut().clear());
        unsafe { window_log(&mut s.e) };
        exit_flush(1);
        LINES.with(|l| assert!(l.borrow().is_empty()));
        exit_flush(0);
        let want = ["ev shot merc 0 -> enemy 41 miss ap 20->0 id 1", "ev walk merc 0 100 -> 105"];
        LINES.with(|l| assert_eq!(*l.borrow(), want));
        exit_flush(0);
        s.e.flush();
        LINES.with(|l| assert_eq!(l.borrow().len(), 2));
    }

    /// #143 part 3: a turn with more roll records than the old limit of 64 keeps the first ones.
    #[test]
    fn a_long_turn_keeps_its_rolls() {
        let mut s = Scene::new();
        let mut v = vec![fire(0, 41, 90), hit(0, 50)];
        v.extend((0..89).map(|_| Roll::Pellet { by: 0, chance: 50, roll: 60, id: 1 }));
        s.step(v, &[]);
        let l = s.step(vec![Roll::Done { by: 0, id: 1 }], &[]);
        assert_eq!(l.iter().filter(|x| x.starts_with("ev roll hit")).count(), 90);
    }

    const NOBODY: u8 = 0x40;
    fn fire(by: u8, target: u8, n: u8) -> Roll {
        Roll::Fire { by, gun: 3, round: 0, mode: 0, n, aim: 0, chance: 50, from: 1, at: 100 + target as i32, target, dist: 5,
                     ap: 20, cost: 5, rounds: 9, cond: 90, id: by as u32 + 1 }
    }
    /// The record as one of attack `id`. (The helpers give each soldier one attack, his slot + 1.)
    fn of(id: u32, r: Roll) -> Roll {
        let mut r = r;
        match &mut r {
            Roll::Fire { id: i, .. } | Roll::Hit { id: i, .. } | Roll::Pellet { id: i, .. } | Roll::Dmg { id: i, .. } | Roll::Hurt { id: i, .. } => *i = id,
            _ => panic!("{r:?}"),
        }
        r
    }
    fn dmg(by: u8, d: i32) -> Roll {
        Roll::Dmg { by, base: d, factor: 100, dmg: d, id: by as u32 + 1 }
    }
    fn hurt(to: u8, by: u8, kind: u8, height: i32) -> Roll {
        Roll::Hurt { to, by, kind, height, id: if by < 48 { by as u32 + 1 } else { 0 } }
    }
    fn loc(to: u8, d: i32) -> Roll {
        Roll::Loc { to, part: 2, dmg_in: d, armour: 0, dmg_out: d }
    }
    fn kills(l: &[String]) -> Vec<&str> {
        l.iter().map(|x| x.as_str()).filter(|x| x.starts_with("ev kill")).collect()
    }
    /// Merc 0 shoots enemy 41 for 25: 75 -> 50.
    fn shot_first() -> Scene {
        let mut s = Scene::new();
        let l = s.step(vec![fire(0, 41, 1), dmg(0, 25), hurt(41, 0, 1, 1500), loc(41, 25)], &[(41, 50)]);
        assert!(l.contains(&"ev wound enemy 41 by merc 0 part 2 in 25 armor 0 out 25".into()), "{l:?}");
        assert!(l.iter().any(|x| x.starts_with("ev shot merc 0 -> enemy 41 hit 25 hp 75->50 ap ")), "{l:?}");
        assert!(l.contains(&"ev roll dmg 25 100 25 2 25 0 25".into()), "{l:?}");
        s.step(vec![Roll::Done { by: 0, id: 1 }], &[]);
        s
    }

    /// #143 part 4: a second shot starts while the bullet of the first flies: each wound goes to its own attack, and each
    /// attack gives one line.
    #[test]
    fn a_second_shot_while_the_first_flies() {
        let mut s = Scene::new();
        let l = s.step_ids(vec![fire(0, 41, 1), hit(0, 40), of(9, fire(0, 42, 1)), of(9, hit(0, 41))], &[], None, false);
        assert!(l.len() == 2 && l[0].ends_with(" id 1") && l[1].ends_with(" id 9"), "{l:?}");
        let l = s.step_ids(vec![dmg(0, 25), hurt(41, 0, 1, 1500), loc(41, 25), Roll::Done { by: 0, id: 1 }], &[(41, 50)], None, false);
        assert_eq!(l, ["ev wound enemy 41 by merc 0 part 2 in 25 armor 0 out 25 id 1", "ev shot merc 0 -> enemy 41 hit 25 hp 75->50 ap 20->20 id 1",
                       "ev roll hit 40 50", "ev roll dmg 25 100 25 2 25 0 25"]);
        let l = s.step_ids(vec![of(9, dmg(0, 75)), of(9, hurt(42, 0, 1, 1500)), loc(42, 75), Roll::Done { by: 0, id: 9 }], &[(42, 0)], None, false);
        assert_eq!(l, ["ev wound enemy 42 by merc 0 part 2 in 75 armor 0 out 75 id 9", "ev shot merc 0 -> enemy 42 hit 75 hp 75->0 ap 20->0 id 9",
                       "ev roll hit 41 50", "ev roll dmg 75 100 75 2 75 0 75", "ev kill enemy 42 by merc 0 tile 142 id 9"]);
        assert!(s.e.rolls.is_empty() && s.e.volleys.is_empty());
    }

    /// #143 part 4: the target dies at pellet 1; pellet 2 hits a wall and pellet 3 another soldier. One `ev shot` line,
    /// and the next attack gets none of the late rolls.
    #[test]
    fn pellets_after_the_death_of_the_target() {
        let mut s = Scene::new();
        let l = s.step_ids(vec![fire(0, 41, 3), hit(0, 40), dmg(0, 75), hurt(41, 0, 1, 1500), loc(41, 75)], &[(41, 0)], None, false);
        assert_eq!(l.iter().filter(|x| x.starts_with("ev shot ")).count(), 1, "{l:?}");
        let l = s.step_ids(vec![dmg(0, 31), dmg(0, 20), hurt(42, 0, 1, 1500), loc(42, 20)], &[(42, 55)], None, false);
        assert_eq!(l, ["ev wound enemy 42 by merc 0 part 2 in 20 armor 0 out 20 id 1", "ev hit enemy 42 by merc 0 hp 75->55 id 1"]);
        let l = s.step_ids(vec![Roll::Done { by: 0, id: 1 }, of(9, fire(0, 42, 1)), of(9, hit(0, 41)), Roll::Done { by: 0, id: 9 }], &[], None, false);
        assert_eq!(l[1..], ["ev shot merc 0 -> enemy 42 miss ap 20->0 id 9", "ev roll hit 41 50"]);
        assert!(s.e.rolls.is_empty(), "the late roll of attack 1 is gone: {:?}", s.e.rolls);
    }

    /// #143 part 4: a grenade at enemy 41: the turn changes while it explodes, then it wounds 42 and 43, not 41. Its miss
    /// line comes after the wounds. The second grenade wounds 41 and 42.
    #[test]
    fn a_throw_waits_for_its_explosion() {
        let throw = |id| Roll::Throw { by: 0, item: 28, tile: 141, id };
        let blast = |id| Roll::Blast { by: 0, tile: 141, kind: 2, id };
        let hurt = |id, to| of(id, hurt(to, 0, 4, 2500));
        let mut s = Scene::new();
        s.put(0, 0x1E6, &141u16.to_le_bytes());
        s.put(0, 0x1BF, &[3]);
        assert_eq!(s.step_ids(vec![throw(5)], &[], None, false), ["ev throw merc 0 item 28 tile 141 id 5"]);
        // The fight starts while it flies, then the side changes while it explodes.
        s.w.combat = 1;
        assert_eq!(s.look(), ["ev combat on sector 0", "ev turn 1 side merc"]);
        s.put(0, 0x1BF, &[0]);
        s.w.selected = 41;
        let l = s.step_ids(vec![blast(5)], &[], None, false);
        assert!(l[0] == "ev blast tile 141 kind 2 by merc 0 id 5" && !l.iter().any(|x| x.starts_with("ev shot")), "{l:?}");
        let l = s.step_ids(vec![hurt(5, 42), hurt(5, 43), Roll::ThrowEnd { id: 5 }], &[(42, 70), (43, 0)], None, false);
        assert_eq!(l[..3], ["ev hurt enemy 42 hp 75->70 by merc 0 id 5", "ev hurt enemy 43 hp 75->0 tile 143 by merc 0 id 5", "ev shot merc 0 -> enemy 41 miss ap 0->0 throw id 5"]);
        assert_eq!(l[3], "ev kill enemy 43 by merc 0 tile 143 id 5");
        s.put(0, 0x1BF, &[3]);
        s.step(vec![throw(6)], &[]);
        let l = s.step_ids(vec![blast(6), hurt(6, 41), hurt(6, 42), Roll::ThrowEnd { id: 6 }], &[(41, 60), (42, 60)], None, false);
        assert_eq!(l[1..], ["ev shot merc 0 -> enemy 41 hit 15 hp 75->60 ap 0->0 throw id 6", "ev hurt enemy 42 hp 70->60 by merc 0 id 6"]);
        assert!(s.e.shots.is_empty());
    }

    /// #143 part 1: merc 0 shoots, merc 2 kills with a knife.
    #[test]
    fn a_blow_after_a_shot_has_its_own_attacker() {
        let mut s = shot_first();
        assert_eq!(s.step(vec![hurt(41, 2, 1, 1500), loc(41, 20)], &[(41, 30)]),
                   ["ev wound enemy 41 part 2 in 20 armor 0 out 20", "ev hurt enemy 41 hp 50->30 by merc 2"]);
        // (a sure hit has no hit location record)
        assert_eq!(s.step(vec![hurt(41, 2, 1, 0x1356)], &[(41, 0)]),
                   ["ev hurt enemy 41 hp 30->0 tile 141 by merc 2", "ev kill enemy 41 by merc 2 tile 141"]);
    }

    fn blow(by: u8, to: u8, roll: i32) -> Roll {
        Roll::Blow { by, to, tile: 141, chance: 60, roll, ap: 20, id: 9 }
    }

    /// #143 part 5: one `ev melee` line for each blow, before the lines of its damage, with the same ID.
    #[test]
    fn a_blow_gives_one_line_before_its_wounds() {
        let mut s = Scene::new();
        // (the polls of the damage: no line until the blow is over)
        assert!(s.step_ids(vec![blow(2, 41, 59), of(9, hurt(41, 2, 1, 1500)), loc(41, 20)], &[], None, false).is_empty());
        assert!(s.step_ids(vec![], &[(41, 0)], None, false).is_empty());
        assert_eq!(s.step_ids(vec![Roll::BlowEnd { id: 9, ap: 13 }], &[], None, false),
                   ["ev melee merc 2 -> enemy 41 hit chance 60 roll 59 ap 20->13 id 9", "ev wound enemy 41 part 2 in 20 armor 0 out 20 id 9",
                    "ev hurt enemy 41 hp 75->0 tile 141 by merc 2 id 9", "ev kill enemy 41 by merc 2 tile 141 id 9"]);
        let end = Roll::BlowEnd { id: 9, ap: 20 };
        assert_eq!(s.step(vec![blow(41, 3, 60), end], &[]), ["ev melee enemy 41 -> merc 3 miss chance 60 roll 60 ap 20->20"]);
        assert_eq!(s.step(vec![blow(2, 0xFF, 0), end], &[]), ["ev melee merc 2 -> tile 141 miss ap 20->20"]);
        assert_eq!(s.e.ap_mark[2], 20);
    }

    /// A load, a second blow and the window end write an open blow; nothing stays held after it.
    #[test]
    fn an_open_blow_holds_no_line_for_ever() {
        let line = "ev melee merc 2 -> enemy 41 hit chance 60 roll 1 ap 20->20";
        let mut s = Scene::new();
        s.step(vec![blow(2, 41, 1)], &[]);
        assert_eq!(s.step_at(vec![], &[], Some("ev load quick day 1"), false), [line, "ev load quick day 1"]);
        let mut s = Scene::new();
        s.step(vec![blow(2, 41, 1)], &[]);
        assert_eq!(s.step(vec![blow(2, 41, 70), Roll::BlowEnd { id: 9, ap: 12 }], &[]), [line, "ev melee merc 2 -> enemy 41 miss chance 60 roll 70 ap 20->12"]);
        s.step(vec![blow(2, 41, 1)], &[]);
        LINES.with(|l| l.borrow_mut().clear());
        s.e.flush();
        assert_eq!(LINES.with(|l| l.borrow().clone()), [format!("{line} id 9")]);
    }

    /// A blow does not close the open attack of another soldier.
    #[test]
    fn a_blow_leaves_an_open_attack_of_another() {
        let mut s = Scene::new();
        s.step(vec![fire(0, 41, 3)], &[]);
        s.e.shots.push(Shot { id: 4, by: 3, target: 141, victim: Some(41), hp: 75, ap: 9, thrown: true, turn: 0, over: false });
        assert_eq!(s.step(vec![hurt(41, 2, 1, 0x1356)], &[(41, 60)]), ["ev hurt enemy 41 hp 75->60 by merc 2"]);
        assert_eq!((s.e.volleys.len(), s.e.shots.len()), (1, 1));
        // (armour takes all of the blow: no line of the open throw of merc 3)
        let l = s.step(vec![hurt(41, 2, 1, 1500), Roll::Loc { to: 41, part: 2, dmg_in: 5, armour: 5, dmg_out: 0 }], &[]);
        assert_eq!((l.len(), s.e.shots.len(), s.e.cause[41]), (1, 1, None), "{l:?}");
    }

    /// One grenade of merc 1 wounds two enemies and kills the one that merc 0 shot before.
    #[test]
    fn a_grenade_names_its_thrower_for_each_victim() {
        let mut s = shot_first();
        let l = s.step(vec![hurt(41, 1, 4, 2500), loc(41, 60)], &[(41, 0)]);
        assert_eq!(kills(&l), ["ev kill enemy 41 by merc 1 tile 141"]);
        let l = s.step(vec![hurt(42, 1, 4, 2500), loc(42, 30)], &[(42, 45)]);
        assert_eq!(l, ["ev wound enemy 42 part 2 in 30 armor 0 out 30", "ev hurt enemy 42 hp 75->45 by merc 1"]);
    }

    /// A mine, water and the shots at a squad that leaves have no attacker; bleeding keeps the last one.
    #[test]
    fn nobody_and_bleeding() {
        for (r, want) in [
            (vec![hurt(41, NOBODY, 4, 2500), loc(41, 60)], "ev kill enemy 41 tile 141"),
            (vec![hurt(41, NOBODY, 2, 0x1356)], "ev kill enemy 41 tile 141"),
            (vec![loc(41, 60)], "ev kill enemy 41 tile 141"),
            (vec![hurt(41, NOBODY, 3, 0x1356)], "ev kill enemy 41 by merc 0 tile 141"),
            (vec![hurt(41, NOBODY, 3, 2500)], "ev kill enemy 41 tile 141"),
        ] {
            let l = shot_first().step(r.clone(), &[(41, 0)]);
            assert_eq!(kills(&l), [want], "{r:?}");
            assert!(l.contains(&"ev hurt enemy 41 hp 50->0 tile 141".into()), "{l:?}");
        }
    }

    fn hit(by: u8, chance: i32) -> Roll {
        Roll::Hit { by, chance, roll: 50, id: by as u32 + 1 }
    }

    /// #143 part 2: the AP before a shot are those of its `ev fire` line, also after a walk; those after it are the AP now.
    #[test]
    fn a_shot_starts_with_the_ap_of_its_fire_record() {
        let mut s = Scene::new();
        s.sol[0x1A5] = 22;
        s.step(vec![], &[]);
        s.sol[0x1A5] = 15;
        let l = s.step(vec![fire(0, 41, 1), hit(0, 40), Roll::Done { by: 0, id: 1 }], &[]);
        assert_eq!(l[1..], ["ev shot merc 0 -> enemy 41 miss ap 20->15", "ev roll hit 40 50"]);
        assert_eq!(s.e.ap_mark[0], 15);
    }

    /// #143 part 2: a jam or a failed clear holds every bullet: no `ev shot` line and no roll line, now or at the next
    /// shot. The shot before it keeps its line and its rolls.
    #[test]
    fn an_attack_with_no_bullet_out_is_no_shot() {
        for n in [1, 3] {
            let mut s = Scene::new();
            let l = s.step(vec![fire(0, 41, 1), hit(0, 40), of(9, fire(0, 41, n)), of(9, hit(0, 41)), Roll::Pellet { by: 0, chance: 42, roll: 9, id: 9 },
                                hit(3, 60), Roll::Held { by: 0, n: 0xFF, id: 9 }, Roll::Done { by: 0, id: 1 }], &[]);
            assert_eq!(l[2..], [format!("ev held merc 0 n {n}"), "ev shot merc 0 -> enemy 41 miss ap 20->20".into(), "ev roll hit 40 50".into()]);
            assert!(s.e.volleys.is_empty() && s.e.rolls == [(4, hit(3, 60))] && s.e.ap_mark[0] == 15, "{:?}", s.e.rolls);
            assert!(s.step(vec![Roll::Done { by: 0, id: 1 }], &[]).is_empty());
            // (a gun that is made ready with no attack: no line)
            assert!(s.step(vec![Roll::Held { by: 0, n: 0xFF, id: 0 }], &[]).is_empty());
        }
    }

    /// #143 part 2: bullet 1 of a burst flies when bullet 2 jams: the line waits for it, and its N is 1.
    #[test]
    fn a_burst_that_stops_counts_the_bullets_that_left() {
        let mut s = Scene::new();
        s.step(vec![fire(0, 41, 3), hit(0, 40)], &[]);
        assert_eq!(s.step(vec![Roll::Held { by: 0, n: 2, id: 1 }], &[]), ["ev held merc 0 n 2"]);
        let l = s.step(vec![dmg(0, 25), hurt(41, 0, 1, 1500), loc(41, 25)], &[(41, 50)]);
        assert_eq!(l[1], "ev shot merc 0 -> enemy 41 hit 25 hp 75->50 ap 20->0 n 1 dmg 25");
        assert!(s.step(vec![Roll::Done { by: 0, id: 1 }], &[]).is_empty());

        // The hit comes first, or bullet 1 misses.
        let mut s = Scene::new();
        let l = s.step(vec![fire(0, 41, 3), dmg(0, 25), hurt(41, 0, 1, 1500), loc(41, 25)], &[(41, 50)]);
        assert_eq!(l.len(), 2, "{l:?}");
        assert!(s.step(vec![Roll::Held { by: 0, n: 2, id: 1 }], &[])[1].ends_with(" n 1 dmg 25"));
        let mut s = Scene::new();
        s.step(vec![fire(0, 41, 3), Roll::Held { by: 0, n: 2, id: 1 }], &[]);
        assert_eq!(s.step(vec![Roll::Done { by: 0, id: 1 }], &[]), ["ev shot merc 0 -> enemy 41 miss ap 20->0 n 1"]);
    }

    /// A bullet of merc 0 breaks a wall, then merc 2 gives a blow: no damage roll for the wall, no wound for merc 0. The
    /// same when a poll comes between the damage record and the `Hurt` record of a bullet that does hit.
    #[test]
    fn a_wall_hit_gives_no_roll_and_no_attacker() {
        let mut s = Scene::new();
        s.step(vec![fire(0, 41, 1), Roll::Hit { by: 0, chance: 40, roll: 90, id: 1 }, dmg(0, 31)], &[]);
        let l = s.step(vec![Roll::Done { by: 0, id: 1 }], &[]);
        assert!(l[0].starts_with("ev shot merc 0 -> enemy 41 miss ") && l[1..] == ["ev roll hit 40 90".to_string()], "{l:?}");
        let l = s.step(vec![hurt(41, 2, 1, 1500), loc(41, 75)], &[(41, 0)]);
        assert_eq!(l[0], "ev wound enemy 41 part 2 in 75 armor 0 out 75");
        assert_eq!(kills(&l), ["ev kill enemy 41 by merc 2 tile 141"]);

        let mut s = Scene::new();
        s.step(vec![fire(0, 41, 1), dmg(0, 31)], &[]);
        s.step(vec![], &[]);
        s.step(vec![hurt(41, 0, 1, 1500)], &[]);
        let l = s.step(vec![loc(41, 31)], &[(41, 44)]);
        assert_eq!(l[0], "ev wound enemy 41 by merc 0 part 2 in 31 armor 0 out 31");
        assert!(l[1].starts_with("ev shot merc 0 -> enemy 41 hit 31 hp 75->44"), "{l:?}");
    }

    /// #107 slice 2 ROLLS: each attack takes its own records; damage joins the hit location right after it; the records
    /// of other attacks, also of the same shooter, stay.
    #[test]
    fn shot_roll_lines() {
        use ja1logic::trace::Roll;
        let mut r = vec![
            (1, Roll::Hit { by: 0, chance: 58, roll: 31, id: 1 }),
            (2, Roll::Hit { by: 41, chance: 40, roll: 90, id: 42 }),
            (1, Roll::Dmg { by: 0, base: 36, factor: 87, dmg: 31, id: 1 }),
            (1, Roll::Loc { to: 41, part: 2, dmg_in: 31, armour: 10, dmg_out: 21 }),
            (3, Roll::Hit { by: 0, chance: 50, roll: 70, id: 1 }),
            (3, Roll::Loc { to: 41, part: 3, dmg_in: 9, armour: 0, dmg_out: 5 }),
        ];
        assert_eq!(shot_rolls(&mut r, 1), vec!["ev roll hit 58 31", "ev roll dmg 36 87 31 2 31 10 21"]);
        assert_eq!(r.len(), 3);
        assert_eq!(shot_rolls(&mut r, 3), vec!["ev roll hit 50 70", "ev roll loc 3 9 0 5"]);
        assert_eq!(shot_rolls(&mut r, 2), vec!["ev roll hit 40 90"]);
        assert!(r.is_empty() && shot_rolls(&mut r, 1).is_empty());
    }

    fn snaps(hp: &[(usize, u8)]) -> Vec<Snap> {
        let s = Snap { attached: [0; 24], tile: 9, hp_max: 75, wounds: 0, hp: 75, in_play: 1, shot: 0, target: 0, ap: 6, gun: 8, rounds: 5,
                       sees: [0; 40], wet: false, task: 0, pose: 0, items: [0; 24] };
        let mut v = vec![s; SLOTS];
        for &(k, h) in hp {
            v[k].hp = h;
        }
        v
    }

    fn volley(by: usize, n: usize) -> Volley {
        Volley { id: 0, by, target: 9, victim: Some(41), fired: n, n, ap: 22, ap_end: None, wounds: vec![], told: false, done: false, born: 0 }
    }

    fn log_of(volleys: Vec<Volley>) -> EvLog {
        EvLog { volleys, hit_by: vec![None; SLOTS], ap_mark: vec![22; SLOTS], polls: 9, ..Default::default() }
    }

    /// the maintainer 2026-12-27: the Ithaca kill (36, then 45 on 39 health) is one line with both pellets, and no miss after it.
    #[test]
    fn pellets_give_one_line() {
        let mut e = log_of(vec![volley(3, 4)]);
        e.fresh = vec![(3, 41, 36, false, 0)];
        let (a, b, c) = (snaps(&[]), snaps(&[(41, 39)]), snaps(&[(41, 0)]));
        assert!(e.gun_wounds(&a, &b)[41]);
        e.close_volleys(&b);
        assert!(!e.volleys[0].told, "the line waits for the other pellets");
        e.fresh = vec![(3, 41, 45, false, 0)];
        e.gun_wounds(&b, &c);
        assert_eq!(volley_line(&e.volleys[0], (22, 6)), "ev shot merc 3 -> enemy 41 hit 75 hp 75->0 ap 22->6 n 4 dmg 36+45");
        e.close_volleys(&c);
        assert!(e.volleys[0].told, "told at the death");
        e.volleys[0].done = true;
        e.close_volleys(&c);
        assert!(e.volleys.is_empty());
    }

    /// Two shooters at one soldier, in one poll: each wound goes to its own shooter.
    #[test]
    fn wounds_go_to_their_shooter() {
        let mut e = log_of(vec![Volley { id: 1, ..volley(0, 1) }, Volley { id: 3, ..volley(2, 3) }]);
        e.fresh = vec![(2, 41, 16, false, 3), (0, 41, 10, false, 1), (2, 41, 24, false, 3), (2, 42, 5, false, 3)];
        e.gun_wounds(&snaps(&[(41, 40)]), &snaps(&[(41, 0), (42, 70)]));
        assert_eq!(volley_line(&e.volleys[0], (9, 2)), "ev shot merc 0 -> enemy 41 hit 10 hp 24->14 ap 9->2 id 1");
        assert_eq!(volley_line(&e.volleys[1], (9, 2)), "ev shot merc 2 -> enemy 41 hit 30 hp 40->0 ap 9->2 n 3 dmg 16+24 id 3");
    }

    #[test]
    fn volley_miss_armour_and_tile() {
        let mut v = volley(3, 3);
        assert_eq!(volley_line(&v, (9, 2)), "ev shot merc 3 -> enemy 41 miss ap 9->2 n 3");
        v.wounds = vec![Wound { dmg: 0, armour: true, hp: (75, 75) }];
        assert_eq!(volley_line(&v, (9, 2)), "ev shot merc 3 -> enemy 41 hit 0 hp 75->75 armor ap 9->2 n 3 dmg 0");
        let v = Volley { victim: None, ..volley(3, 1) };
        assert_eq!(volley_line(&v, (9, 2)), "ev shot merc 3 -> tile 9 miss ap 9->2");
    }

    /// Insert #17281 part 5: the last wound of a soldier takes the rest of his health, also when it is the first record or
    /// has the wound of another soldier after it.
    #[test]
    fn the_last_wound_takes_the_rest() {
        let mut e = log_of(vec![volley(3, 2)]);
        e.fresh = vec![(3, 41, 8, false, 0), (3, 42, 5, false, 0)];
        e.gun_wounds(&snaps(&[(41, 20)]), &snaps(&[(41, 0), (42, 70)]));
        assert_eq!(e.volleys[0].wounds[0].hp, (20, 0));
        assert!(!volley_line(&Volley { wounds: vec![Wound { dmg: 9, armour: true, hp: (20, 11) }], ..volley(3, 1) }, (9, 2)).contains("armor"));
    }

    /// Insert #17281 part 5: a damage roll goes only to the bullet wound of its shooter.
    #[test]
    fn a_damage_roll_needs_its_wound() {
        let dmgs = |h: Roll| {
            let mut s = Scene::new();
            s.e.records(vec![fire(0, 41, 1), dmg(0, 25), h]);
            s.e.rolls.iter().filter(|r| matches!(r.1, Roll::Dmg { .. })).count()
        };
        assert_eq!([dmgs(hurt(41, 0, 1, 1500)), dmgs(hurt(41, 0, 2, 1500)), dmgs(hurt(41, 2, 1, 1500))], [1, 0, 0]);
    }

    /// Insert #17281 part 5: armour that stops everything, from a bullet and from a blow; without armour there is no such line.
    #[test]
    fn armour_that_stops_a_wound() {
        for (bullet, armour, out, fresh, held) in [(true, 5, 0, vec![true], 0), (true, 0, 0, vec![false], 0), (true, 5, 9, vec![true], 0),
                                                   (false, 5, 0, vec![], 1), (false, 0, 0, vec![], 0), (false, 5, 9, vec![], 0)] {
            let mut s = Scene::new();
            if bullet {
                s.e.records(vec![fire(0, 41, 1), dmg(0, 25)]);
            }
            s.e.records(vec![hurt(41, 0, if bullet { 1 } else { 2 }, 1500), Roll::Loc { to: 41, part: 2, dmg_in: 25, armour, dmg_out: out }]);
            assert_eq!(s.e.fresh.iter().map(|f| f.3).collect::<Vec<_>>(), fresh, "bullet {bullet} armour {armour} out {out}");
            assert_eq!(s.e.armour.len(), held, "bullet {bullet} armour {armour} out {out}");
        }
    }

    /// Insert #17281 part 5: the slot after the last soldier is nobody, and the shot of one merc leaves the volley of another open.
    #[test]
    fn slots_that_are_no_soldier() {
        let mut s = Scene::new();
        let end = SLOTS as u8;
        s.e.records(vec![fire(end, 41, 1), Roll::Loc { to: end, part: 2, dmg_in: 1, armour: 0, dmg_out: 1 }]);
        assert!(s.e.volleys.is_empty() && s.e.fresh.is_empty());
        s.e.records(vec![fire(0, end, 1), fire(2, 41, 1)]);
        assert_eq!(s.e.volleys.iter().map(|v| (v.victim, v.ap_end)).collect::<Vec<_>>(), [(None, None), (Some(41), None)]);
        s.e.records(vec![of(9, fire(0, 41, 1))]);
        assert_eq!(s.e.volleys.iter().map(|v| v.ap_end).collect::<Vec<_>>(), [Some(20), None, None]);
        assert_eq!(event_line(&Roll::Blast { by: end, tile: 9, kind: 3, id: 0 }).unwrap(), "ev blast tile 9 kind 3");
        assert!(!melee_line(&Roll::Blow { by: 0, to: end, tile: 9, chance: 50, roll: 40, ap: 9, id: 1 }, 5).unwrap().contains("chance"));
        let mut s = Scene::new();
        assert_eq!(kills(&s.step(vec![hurt(41, end, 1, 1500)], &[(41, 0)])), ["ev kill enemy 41 tile 141"]);
    }

    /// Insert #17281 part 5: at the turn end only a throw waits, for one more turn and until its wounds are told.
    #[test]
    fn the_shots_that_wait_over_a_turn_end() {
        for (thrown, over, turn, stays) in [(true, false, 5, true), (true, false, 4, true), (true, false, 3, false), (true, true, 5, false), (false, false, 5, false)] {
            let mut e = log_of(vec![]);
            e.turn = 5;
            e.shots = vec![Shot { id: 1, by: 0, target: 9, victim: None, hp: 75, ap: 20, thrown, turn, over }];
            e.close_all(&snaps(&[]));
            assert_eq!(e.shots.len() == 1, stays, "thrown {thrown} over {over} turn {turn}");
        }
        // The rolls of the volley that stays, and no others.
        let mut e = log_of(vec![Volley { id: 7, born: 8, ..volley(41, 1) }]);
        e.rolls = vec![(3, hit(0, 40)), (7, hit(41, 40))];
        e.close_all(&snaps(&[]));
        assert_eq!(e.rolls.iter().map(|r| r.0).collect::<Vec<_>>(), [7]);
    }

    /// Insert #17281 part 5: a walk line needs another tile, on the map.
    #[test]
    fn a_walk_line_needs_another_tile() {
        for (from, to, want) in [(5, 6, 1), (6, 6, 0), (5, OFF_MAP, 0), (5, OFF_MAP + 9, 0), (OFF_MAP, OFF_MAP, 0)] {
            LINES.with(|l| l.borrow_mut().clear());
            let mut e = log_of(vec![]);
            e.walk_from = vec![Some(from)];
            e.walk(0, &Snap { tile: to, ..snaps(&[]).remove(0) });
            assert_eq!(LINES.with(|l| l.borrow().len()), want, "{from} -> {to}");
        }
    }

    /// A turn that starts in the poll of a new attack does not close it; an older attack ends as a miss.
    #[test]
    fn a_new_turn_keeps_a_new_volley() {
        let mut e = log_of(vec![volley(3, 1), Volley { born: 8, ..volley(41, 1) }]);
        e.walk_from = vec![None; SLOTS];
        e.close_all(&snaps(&[]));
        assert_eq!(e.volleys.iter().map(|v| v.by).collect::<Vec<_>>(), [41]);
    }

    #[test]
    fn event_lines() {
        use ja1logic::trace::Roll;
        let l = |r| event_line(&r);
        assert_eq!(l(Roll::Jam { by: 2, gun: 139, cond: 75 }).unwrap(), "ev jam merc 2 gun 139 cond 75");
        assert_eq!(l(Roll::Unjam { by: 2, gun: 139, cond: 75, ok: true }).unwrap(), "ev unjam merc 2 gun 139 cond 75 ok");
        assert_eq!(l(Roll::Unjam { by: 2, gun: 3, cond: 75, ok: false }).unwrap(), "ev unjam merc 2 gun 3 cond 75 fail");
        assert_eq!(l(Roll::Throw { by: 42, item: 28, tile: 1748, id: 7 }).unwrap(), "ev throw enemy 42 item 28 tile 1748 id 7");
        assert_eq!(l(Roll::Dud { by: 2, item: 28, tile: 9, id: 7 }).unwrap(), "ev dud merc 2 item 28 tile 9 id 7");
        assert_eq!(l(Roll::Blast { by: 42, tile: 1748, kind: 2, id: 7 }).unwrap(), "ev blast tile 1748 kind 2 by enemy 42 id 7");
        assert_eq!(l(Roll::Blast { by: 0x40, tile: 1748, kind: 3, id: 0 }).unwrap(), "ev blast tile 1748 kind 3");
        assert_eq!(l(Roll::Barrel { by: 2, tile: 1748, shot: true }).unwrap(), "ev barrel tile 1748 shot by merc 2");
        assert_eq!(l(Roll::Barrel { by: 0x40, tile: 1748, shot: false }).unwrap(), "ev barrel tile 1748 blast");
        assert_eq!(l(Roll::Found { by: 2, item: 17, tile: 9 }).unwrap(), "ev found merc 2 item 17 tile 9");
        assert_eq!(l(Roll::Found { by: 2, item: 0, tile: 9 }).unwrap(), "ev found merc 2 tile 9");
        for (res, t) in [(0, "ok"), (1, "fail"), (2, "safe")] {
            assert_eq!(l(Roll::Disarm { by: 2, item: 17, tile: 9, chance: 57, roll: 60, res }).unwrap(), format!("ev disarm merc 2 item 17 tile 9 chance 57 roll 60 {t}"));
        }
        assert_eq!(l(Roll::Plant { by: 2, item: 17, tile: 9 }).unwrap(), "ev plant merc 2 item 17 tile 9");
        let k = |safe, skill| Roll::Lock { by: 2, tile: 9, safe, skill, need: 40, kit: (80, 79) };
        assert_eq!(l(k(false, 39)).unwrap(), "ev lockpick merc 2 door tile 9 skill 39 need 40 kit 80->79 fail");
        assert_eq!(l(k(true, 40)).unwrap(), "ev lockpick merc 2 safe tile 9 skill 40 need 40 kit 80->79 ok");
        let r = |jam| Roll::Repair { by: 2, to: 3, item: 139, cond: (10, 44), points: 36, jam };
        assert_eq!(l(r(true)).unwrap(), "ev repair merc 2 for merc 3 item 139 cond 10->44 points 36 unjam");
        let g = |jam| Roll::GunKit { by: 2, item: 139, cond: (20, 75), jam };
        assert_eq!(l(g(true)).unwrap(), "ev gunkit merc 2 item 139 cond 20->75 unjam");
        assert_eq!(l(g(false)).unwrap(), "ev gunkit merc 2 item 139 cond 20->75");
        assert_eq!(l(r(false)).unwrap(), "ev repair merc 2 for merc 3 item 139 cond 10->44 points 36");
        let b = |item| Roll::Blasted { to: 2, kind: 2, dmg: 12, stun: 0, item, cond: (82, 75), id: if item == 3 { 7 } else { 0 } };
        assert_eq!(l(b(3)).unwrap(), "ev blasted merc 2 kind 2 dmg 12 stun 0 item 3 cond 82->75 id 7");
        assert_eq!(l(b(0)).unwrap(), "ev blasted merc 2 kind 2 dmg 12 stun 0");
        assert_eq!(l(Roll::Hit { by: 0, chance: 1, roll: 1, id: 1 }), None);
        // Insert #16426 part 2
        let f = |mode, target| Roll::Fire { by: 1, gun: 143, round: 0, mode, n: 3, aim: 0, chance: 85, from: 1822, at: 1539, target, dist: 9, ap: 18, cost: 9, rounds: 12, cond: 87, id: 7 };
        assert_eq!(
            l(f(1, 41)).unwrap(),
            "ev fire merc 1 gun 143 round 0 mode burst n 3 aim 0 chance 85 from 1822 at 1539 enemy 41 dist 9 ap 18 cost 9 rounds 12 cond 87 id 7"
        );
        assert_eq!(
            l(f(0, 0xFF)).unwrap(),
            "ev fire merc 1 gun 143 round 0 mode single n 3 aim 0 chance 85 from 1822 at 1539 dist 9 ap 18 cost 9 rounds 12 cond 87 id 7"
        );
        assert!(l(f(2, 9)).unwrap().contains(" mode pellets n 3 ") && l(f(2, 9)).unwrap().contains(" at 1539 native 9 dist "));
        let loc = Roll::Loc { to: 41, part: 2, dmg_in: 23, armour: 0, dmg_out: 23 };
        assert_eq!(wound_line(&loc, Some(1), 7).unwrap(), "ev wound enemy 41 by merc 1 part 2 in 23 armor 0 out 23 id 7");
        assert_eq!(wound_line(&loc, None, 0).unwrap(), "ev wound enemy 41 part 2 in 23 armor 0 out 23");
        assert_eq!(wound_line(&Roll::Dmg { by: 1, base: 1, factor: 1, dmg: 1, id: 1 }, Some(1), 1), None);
    }

    /// Insert #14308 todo 1: the `say` line of a merc message, and the DAY 4 line with the NearestMerc answer.
    #[test]
    fn say_lines() {
        assert_eq!(say_line(2, 13, 1371, 3, None), "ev say merc 2 quote 13 tile 1371 turn 3");
        assert_eq!(say_line(2, 13, 1371, 3, Some(7)), "ev say merc 2 quote 13 tile 1371 turn 3", "near only on DAY 4");
        assert_eq!(say_line(5, 4, 900, 0, Some(6)), "ev say merc 5 quote 4 tile 900 turn 0 near 6");
    }
}
