//! The item info box (docs/spec/panel.md "Item info box"): the item's picture, name, numbers and description in
//! the question box's frame, or the full picture of a picture item (letters, photos, map pieces).
use crate::invdraw::{self, load_pcx, InvData};
use crate::panel::{Painter, PW};
use crate::question::BOX;
use ja1logic::ammo;

/// The Control Panel options Item Info and Subtitles where no world gives them (the values in the original's state
/// tac60); the window's inventory and assignment screen read the world's switches 6 and 5 (ctlpanel::get).
pub const OPT_INFO: bool = true;
pub const OPT_SUB: bool = false;

/// Subtitles for the captions of speech (the listening device): OPT_SUB, or on when JA1_SUBTITLES=1.
pub fn subtitles() -> bool {
    OPT_SUB || crate::config::on(crate::config::SUBTITLES)
}

/// The inputs of one box (host op 231 item_info without the mouse flag).
#[derive(Clone, Copy, Debug)]
pub struct Info {
    pub profile: u8,
    pub t: u8,
    pub count: i8,
    pub value: i16,
    /// The numbers flag a.
    pub numbers: bool,
    /// Control Panel option 6 Item Info.
    pub opt_info: bool,
    /// Control Panel option 5 Subtitles.
    pub opt_sub: bool,
    /// #85 mod `short_text` (Insert #14300): one line of docs/help/item_lines.tsv in place of the full text, in a box
    /// 50 pixels high (false = the retail box).
    pub short: bool,
    /// #85 mod `item_stats` (Insert #14300): the stat band's inputs (None = no band, the retail box).
    pub stats: Option<Stats>,
    /// Mod `ammo_types` (ammo::card): the entry of the item, for the rows of the round type; all 0 = none.
    pub entry: [u8; 12],
}

/// Mod `ammo_types` (Insert #16361 part 4): what a round of type `kind` does to a hit (ammo::damage_percent, absorbed).
fn round_effect(kind: u8) -> Option<&'static str> {
    match kind {
        ammo::AP => Some("10% LESS DAMAGE, ARMOR STOPS HALF"),
        ammo::HP => Some("30% MORE DAMAGE, ARMOR STOPS DOUBLE"),
        _ => None,
    }
}

/// Mod `ammo_types`: the text of an ammo box, also without `short_text`. The text of 1.13b names one type for all boxes of
/// a calibre (a 9mm clip is "hollowpoint", a .357 box "silvertip"), which is false beside the TYPE row.
fn plain_line(t: u8) -> Option<&'static str> {
    match t {
        0x36 => Some("A SIX PACK OF .38-CALIBER AMMO"),
        0x39 => Some("TEN BULLETS FOR A .357 MAGNUM"),
        _ => short_line(t, false),
    }
}

/// The rows of the round type, also without `item_stats`: the rounds in a loaded gun, or each type of a stack in the
/// order in which it loads.
fn round_rows(e: &[u8; 12]) -> Vec<Row> {
    let Some(first) = crate::ammoart::shown(e) else { return vec![] };
    let (label, types) = if ammo::is_box(e[0]) { ("TYPE:", ammo::types(e)) } else { ("LOADED:", vec![(first, 0)]) };
    let mut out: Vec<Row> = Vec::new();
    for (k, &(kind, n)) in types.iter().enumerate() {
        let name = match kind {
            ammo::AP => "ARMOR PIERCING",
            ammo::HP => "HOLLOW POINT",
            _ => "NORMAL",
        };
        let mut cell = vec![(name.to_string(), VAL)];
        if types.len() > 1 {
            cell.push((format!("  {n} {}", if n == 1 { "BOX" } else { "BOXES" }), LBL));
            if k == 0 {
                cell.push(("  LOADS NEXT".into(), ON));
            }
        }
        out.push(((label, cell), None));
        out.extend(round_effect(kind).map(|w| -> Row { (("EFFECT:", vec![(w.into(), VAL)]), None) }));
    }
    out
}

/// The round rows of the box of `i` as one line of the log, with the condition that the box shows; None = no round rows.
pub fn round_log(i: &Info) -> Option<String> {
    let rows: Vec<String> = round_rows(&i.entry).iter()
        .map(|r| format!("{} {}", r.0 .0, r.0 .1.iter().map(|p| p.0.as_str()).collect::<String>())).collect();
    (!rows.is_empty()).then(|| format!("item card {}% {}", i.value, rows.join(" / ")))
}

/// All band rows of the box of `i`: `item_stats`, and the round type above its last row (MODS of a gun) or on top of the
/// rows of an ammo box.
fn rows_of(i: &Info, inv: &InvData) -> Vec<Row> {
    let mut rows = i.stats.map(|st| band_rows(inv, shown_t(i), known_cond(i), &st)).unwrap_or_default();
    let at = if ammo::is_box(i.entry[0]) { 0 } else { rows.len().saturating_sub(1) };
    rows.splice(at..at, round_rows(&i.entry));
    rows
}

/// #85 item_stats: what the band needs besides the tables. `merc` = the merc whose inventory is open (None on the
/// A.I.M. hire screen: no AP rows); `att` = the gun's attachment (entry +3 type, +5 condition), 0 = none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub merc: Option<Merc>,
    pub att: (u8, u8),
    /// The 8-bit palette of the screen the box shows on (Insert #14588 item 1: the T3 cells lighten and darken the
    /// leather through it). All 0 = not known: the cells get their edges only.
    pub pal: Pal,
    /// Insert #14588 item 7: the mouse is on the STEEL chip, the band shows the gun after a STEEL merge.
    pub steel: bool,
}

/// A 768-byte 8-bit palette (r, g, b per index).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pal(pub [u8; 768]);

impl Default for Pal {
    fn default() -> Self {
        Pal([0; 768])
    }
}

impl Pal {
    /// A palette of 6-bit VGA values (0..63) at 8 bits (data::load_palette_in's scale).
    pub fn from_vga(p6: &[u8]) -> Pal {
        let mut out = [0u8; 768];
        for (o, &v) in out.iter_mut().zip(p6) {
            *o = crate::data::vga8(v);
        }
        Pal(out)
    }
}

/// The merc numbers of the band: max AP (ja1_max_ap), marksmanship +0x191, agility +0x18B, dexterity +0x18C.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Merc {
    pub ap: i32,
    pub mrk: i32,
    pub agi: i32,
    pub dex: i32,
    /// s8 +0x183 (hp) and s8 +0x18A (energy): the throw reach.
    pub hp: i32,
    pub energy: i32,
    /// Mechanical +0x190 (the merge chance of the STEEL preview).
    pub mech: i32,
}

/// #85 item_stats (JA1_ITEM_STATS, setup page 2 slot 15).
pub fn item_stats_on() -> bool {
    // Insert #14300: a live row on the H card MODS page.
    crate::config::on(crate::config::ITEM_STATS)
}

/// Insert #14588 item 7 (mock 10 c14586, build5.py steel_preview): the band of gun `t2` = gun `t` after a STEEL merge
/// (merge kind 1 changes only the type, so the attachment stays). A number that changes is blue when it is better and
/// orange when it is worse: higher is better for DAMAGE / AT RANGE / RANGE (DAMAGE and AT RANGE compare their high
/// end, the mock), lower is better for AP / FIRST / NOISE; an unchanged number keeps its colour (silenced NOISE blue).
/// The chips = the held gun's chips in their places (STEEL with the hover frame), then the merged gun's new mods (FIT).
fn steel_rows(inv: &InvData, t: u8, t2: u8, cond: Option<i32>, st: &Stats) -> Vec<Row> {
    let plain = Stats { steel: false, ..*st };
    let (old, mut new) = (band_rows(inv, t, cond, &plain), band_rows(inv, t2, cond, &plain));
    let num = |s: &str| -> i32 { s.rsplit('-').next().and_then(|v| v.parse().ok()).unwrap_or(0) };
    // by label: a gun with pellets or a burst has rows of its own between the others
    let find = |label: &str| old.iter().flat_map(|r| [Some(&r.0), r.1.as_ref()]).flatten().find(|c| c.0 == label);
    for cell in new.iter_mut().flat_map(|r| [Some(&mut r.0), r.1.as_mut()]).flatten() {
        let (parts, high_good): (&[usize], bool) = match cell.0 {
            "DAMAGE:" | "AT RANGE:" | "RANGE:" | "PELLETS:" => (&[0], true),
            "AP(FIRST):" | "BURST AP:" => (&[0, 2], false),
            "NOISE:" | "SPREAD:" => (&[0], false),
            "BURST:" => (&[0], true), // NO RECOIL is a gain
            _ => continue,
        };
        let Some(was) = find(cell.0) else { continue };
        for &k in parts {
            let (Some((a, _)), Some(p)) = (was.1.get(k), cell.1.get_mut(k)) else { continue };
            if p.0 == NO_RECOIL && *a != p.0 {
                p.1 = FIT;
                continue;
            }
            let (a, b) = (num(a), num(&p.0));
            if a != b {
                p.1 = if (b > a) == high_good { FIT } else { WORSE };
            }
        }
    }
    // Insert #14677 Part A: the chips of the gun the player holds keep their places (STEEL stays under the mouse,
    // with the hover frame); a mod the merged gun loses = WORSE in place; a mod only the merged gun takes goes after
    // STEEL, FIT (a gain).
    let chips = |r: &[Row]| -> Vec<(String, u8)> {
        r.last().map_or(Vec::new(), |((_, m), _)| m.iter().filter(|p| p.0.trim() != "" && p.1 != NONE_C).cloned().collect())
    };
    let (was, now) = (chips(&old), chips(&new));
    let mut out: Vec<(String, u8)> = was.iter().map(|p| {
        if p.0 == "STEEL" {
            (p.0.clone(), HOVER)
        } else if now.iter().any(|n| n.0 == p.0) {
            p.clone()
        } else {
            (p.0.clone(), WORSE)
        }
    }).collect();
    if !out.iter().any(|p| p.0 == "STEEL") {
        out.push(("STEEL".into(), HOVER));
    }
    out.extend(now.iter().filter(|n| n.0 != "STEEL" && !was.iter().any(|p| p.0 == n.0)).map(|n| (n.0.clone(), FIT)));
    if let Some(((_, mods), _)) = new.last_mut() {
        mods.clear();
        for (k, m) in out.into_iter().enumerate() {
            if k > 0 {
                mods.push((" ".into(), LBL));
            }
            mods.push(m);
        }
    }
    new
}

/// The STEEL line of the preview (Insert #14588 item 7): `STEEL MAKES A <NAME>, CHANCE n%`, n = the merge kind 1
/// chance clamped to 0..100 (inventory.md merge kind 1, #86 action_chance); no merc = no chance part.
pub fn steel_line(inv: &InvData, t: u8, merc: Option<Merc>) -> Vec<(String, u8)> {
    let t2 = merged(inv, STEEL, t);
    let rec = inv.quotes.get(t2 as usize * 270..t2 as usize * 270 + 270).unwrap_or(&[]);
    let name: String = text_of(rec, 0, 30).iter().map(|&b| if (b as i8) > 0x20 { b - 1 } else { b } as char).collect();
    let mut out = vec![("STEEL MAKES A ".to_string(), LBL), (name.to_uppercase(), VAL)];
    if let Some(m) = merc {
        out.push((", CHANCE ".into(), LBL));
        out.push((format!("{}%", ja1logic::merge_chance(m.mech, m.dex).clamp(0, 100)), VAL));
    }
    out
}

/// The band's colours (issue #85 "Design"): labels muted grey, values white, an ON state yellow (the box's
/// "jammed" colour).
const LBL: u8 = 0xB5;
const VAL: u8 = 0xFF;
const ON: u8 = 0xED;
/// #85 Insert #14588 item 1: the value x in a band cell (label x + 45; the labels AP(FIRST) and JAM/BREAK are 40 px).
const VAL_DX: i32 = 45;
/// #85 Insert #14588 item 4: blue = what a fitted attachment changes (the fitted chip, NOISE with a silencer).
const FIT: u8 = 0xA0;
/// #85 Insert #14588 item 5: the NONE of a gun that takes no mod.
const NONE_C: u8 = 0xB6;
/// Insert #14588 item 7: a number the STEEL merge makes worse (orange).
const WORSE: u8 = 0x45;
/// Insert #14588 item 7: the STEEL chip under the mouse (raised, white text, 1 px white frame); never a palette colour
/// on the screen, `band_t3` draws it white.
const HOVER: u8 = 0xFE;
/// The BURST value of a gun with steel: bullets 2 and 3 have the chance of bullet 1 (Insert #16340 part 2).
const NO_RECOIL: &str = "NO RECOIL";
use ja1logic::guns::BURST_SHOTS;
const SILENCER: u8 = 0x5B;
const SCOPE: u8 = 0x42;
const STEEL: u8 = 0x43;

/// One cell of a band row: label, then (text, colour) parts.
pub type Cell = (&'static str, Vec<(String, u8)>);
/// One band row: left cell (x 10) and an optional right cell (x 110).
pub type Row = (Cell, Option<Cell>);

fn cdiv(a: i32, b: i32) -> i32 {
    if b == 0 { 0 } else { a / b }
}

/// The short gun names of the FITS lists.
fn gun_short(t: u8) -> &'static str {
    // #123 mod gun_roles: the real names (invdraw::ROLE_NAMES)
    if ja1logic::guns::roles_on() {
        match t {
            4 => return "RUGER",
            7 => return "MOD RUGER",
            8 => return "ITHACA",
            9 => return "MOSSBERG",
            12 => return "MOD MOSSBERG",
            _ => {}
        }
    }
    ["", ".38", ".45", "9MM", ".357", "MOD .45", "MOD 9MM", "MOD .357", ".12G", ".12G RIFLE", "M14", "M16", "MOD .12G",
     "MOD M14", "MOD M16"].get(t as usize).copied().unwrap_or("")
}

/// The name of ammo box `b` in the AMMO row (Insert #16342 part 3): the words of the game's box names (.38 Ammo(6) ..).
fn ammo_short(b: u8) -> &'static str {
    match b {
        0x36 => ".38",
        0x37 => ".45",
        0x38 => "9MM",
        0x39 => ".357",
        0x3B => "12 GAUGE",
        0x3C => "M14",
        0x3D => "M16",
        _ => "",
    }
}

/// The boxes that gun `t` takes (weapon byte 1 of its base type); a gun of ours with two base types takes both
/// (the Python, as guns::bases).
fn ammo_boxes(inv: &InvData, t: u8) -> Vec<u8> {
    let of = |b: u8| inv.weapons.get(b as usize * 6 + 1).copied().unwrap_or(0);
    let Some(own) = ja1logic::guns::row(t) else { return vec![of(t)] };
    let mut out: Vec<u8> = ja1logic::guns::GUNS.iter().filter(|g| g.id == own.id).map(|g| of(g.base)).collect();
    if out.is_empty() {
        out.push(of(own.base)); // the Modified Ithaca has no plain row of ours
    }
    out
}

/// Where the box splits the name of item `t` into two small lines, None = one line. Only a gun of ours or a retail gun
/// with a real name (gun_roles) is split, and only when its name ends less than 4 pixels before the round count
/// (x 60..138). A Modified gun splits after "Mod.", another gun at its last space.
fn name_split(fonts: &[crate::panel::Font; 3], roles: bool, t: u8, name: &[u8]) -> Option<usize> {
    let ours = ja1logic::guns::row(t).is_some() || roles && invdraw::ROLE_NAMES.iter().any(|n| n.0 == t);
    if !ours || crate::panel::text_width(fonts, 1, name) <= 74 {
        return None;
    }
    if name.starts_with(b"Mod. ") { Some(4) } else { name.iter().rposition(|&b| b == b' ') }
}

/// The FITS rows of our own guns (Insert #16297 part 3), under the retail row: the short names of the guns whose item row
/// and base type `fit` takes (the Python has two rows and one name). `uzi`, `more` = the switches. A row has 32 characters at most.
fn own_fits(uzi: bool, more: bool, fit: impl Fn(u8, u8) -> bool) -> Vec<String> {
    let guns = ja1logic::guns::GUNS.iter().enumerate()
        .filter(|(k, g)| fit(ja1logic::guns::UZI_TYPE + *k as u8, g.base) && if g.name.starts_with("Uzi") { uzi } else { more });
    let mut names: Vec<String> = guns.map(|(_, g)| g.name.trim_end_matches(" 9mm").to_uppercase()).collect();
    names.dedup();
    let mut out: Vec<String> = Vec::new();
    for name in names {
        match out.last_mut() {
            Some(l) if l.len() + 2 + name.len() <= 31 => *l = format!("{l}, {name}"),
            Some(l) => {
                l.push(',');
                out.push(name);
            }
            None => out.push(name),
        }
    }
    out
}

/// `own_fits` with the switches of this game, as band rows.
fn own_fit_rows(fit: impl Fn(u8, u8) -> bool) -> impl Iterator<Item = Row> {
    own_fits(ja1logic::guns::burst_on(), ja1logic::guns::more_guns_on(), fit).into_iter().map(|s| (("", vec![(s, VAL)]), None))
}

/// Does the silencer or the scope `x` go on our gun with item row `t` and base type `b`?
fn own_takes(inv: &InvData, x: u8, t: u8, b: u8) -> bool {
    ja1logic::guns::row_fit(x, t).map_or_else(|| fits(inv, x, b), |r| r == 1)
}

/// The merge table row (X, H) with result 0 (X attaches to H).
fn fits(inv: &InvData, x: u8, h: u8) -> bool {
    inv.merge.chunks_exact(4).take(82).any(|r| r[0] == x && r[1] == h && r[2] == 0)
}

/// The band's merc numbers from soldier record `so` (0x200 bytes) and its max AP.
pub fn merc_of(so: &[u8], ap: i32) -> Merc {
    Merc { ap, mrk: so[0x191] as i32, agi: so[0x18B] as i32, dex: so[0x18C] as i32, hp: so[0x183] as i8 as i32,
           energy: so[0x18A] as i8 as i32, mech: so[0x190] as i32 }
}

/// The result of merging X onto H (0 = none or an attach).
fn merged(inv: &InvData, x: u8, h: u8) -> u8 {
    // Insert #16340 part 2: the guns of ours and the Shotgun have their own steel rule (guns.rs `fit`)
    if let Some(r) = ja1logic::guns::row_fit(x, h) {
        return if r > 1 { r } else { 0 };
    }
    inv.merge.chunks_exact(4).take(82).find(|r| r[0] == x && r[1] == h).map_or(0, |r| r[2])
}

/// "Shot AP" steps 3..7 (attack.rs shot_ap) for gun or knife `t` at a new target, as a pure copy: no world byte.
pub fn shot_ap(inv: &InvData, t: u8, m: &Merc) -> i32 {
    let wb = |i: usize| inv.weapons.get(t as usize * 6 + i).copied().unwrap_or(0) as i32;
    let k = if wb(0) == 4 { ((m.agi + m.dex) / 2) as u8 as i32 } else { m.mrk };
    let d = (k / 2 + 50) * wb(3) / 2;
    let b = (1 + (cdiv(200 * m.ap, d) + 1) / 2) as u8 as i32;
    b.min(m.ap)
}

/// shooting.md "Shot end" 1b + ai.md "Make noise": the loudness of gun `t` (heard out to that many tiles by a
/// listener with no bonus); with a silencer at condition c: cdiv(105 - c, cdiv(100, v - 1)) + 1.
pub fn noise(inv: &InvData, t: u8, silencer: Option<u8>) -> i32 {
    let v = inv.silencer.get(t as usize).copied().unwrap_or(0) as i32;
    match silencer {
        Some(c) => cdiv(105 - c as i32, cdiv(100, v - 1)) + 1,
        None => v,
    }
}

/// The absorb and wear words of armour `t` (damage.rs armour_piece: helmets 0x23..0x26 at 0x1E + 2t / 2 + 2t, body
/// armour at 2t / 2t - 10).
pub fn armour(inv: &InvData, t: u8) -> (i32, i32) {
    let w = |o: i64| if (0..575).contains(&o) { i16::from_le_bytes([inv.absorb[o as usize], inv.absorb[o as usize + 1]]) as i32 } else { 0 };
    let t = t as i64;
    if (0x23..=0x26).contains(&t) { (w(0x1E + 2 * t), w(2 + 2 * t)) } else { (w(2 * t), w(2 * t - 10)) }
}

/// shooting.md "Projectile impact" 2 Roll: a thrown item of condition c that misses a soldier goes off when c >= 10
/// and random(100) - random(50) < c; the percent of the 5000 draw pairs that do not, rounded half up.
pub fn dud_pct(c: i32) -> i32 {
    if c < 10 {
        return 100;
    }
    let off: i32 = (0..100).map(|a: i32| (0..50).filter(|&b| a - b < c).count() as i32).sum();
    ((5000 - off) * 100 + 2500) / 5000
}

/// #85 Insert #14588 item 3: the jam and break chances of a gun at condition c (s8), as (count, out of).
/// JAM (click.md "Gun jam" step 2): the pairs a = random(100), b = random(50) with NOT a < c + b, of 5000.
/// BREAK (click.md "Jam check" step 1): 0 when the item cannot break (item_types byte 7 = 0) or c <= 15, else the
/// r = random(80) with r + 20 > c + 50, of 80.
pub fn jam_break(c: i32, can_break: bool) -> ((i32, i32), (i32, i32)) {
    let c = c as i8 as i32;
    let jam = if c > 0 { (0..100).map(|a: i32| (0..50).filter(|&b| !(a < c + b)).count() as i32).sum() } else { 5000 };
    let brk = if can_break && c > 15 { (0..80).filter(|&r: &i32| r + 20 > c + 50).count() as i32 } else { 0 };
    ((jam, 5000), (brk, 80))
}

/// A chance as whole percent, half up; above 0 but rounds to 0 = "<1%".
pub fn pct_text((n, d): (i32, i32)) -> String {
    let p = (n * 200 + d) / (2 * d);
    if n > 0 && p == 0 { "<1%".into() } else { format!("{p}%") }
}

/// #85 item_stats: the band rows of item `t` at condition `cond` (issue #85 "The rows by item family", mock 2 MODS
/// row). Empty = no band (kits, keys, story items). `cond` None = the condition is not known (Insert #16347, see
/// `known_cond`): no cell, row or note that comes from it.
pub fn band_rows(inv: &InvData, t: u8, cond: impl Into<Option<i32>>, st: &Stats) -> Vec<Row> {
    let cond: Option<i32> = cond.into();
    if st.steel && is_t3(t) {
        let t2 = merged(inv, STEEL, t);
        if t2 != 0 {
            return steel_rows(inv, t, t2, cond, st);
        }
    }
    let v = |s: String| (s, VAL);
    let l = |s: &str| (s.to_string(), LBL);
    let it = |k: usize| inv.item_types.get(t as usize * 12 + k).copied().unwrap_or(0);
    let wb = |i: usize| inv.weapons.get(t as usize * 6 + i).copied().unwrap_or(0) as i32;
    // #123 mod burst (Insert #16242 part 3): the Uzi has the Beretta's noise and attachments; STEEL does not merge
    let own = ja1logic::guns::row(t);
    let g = own.map_or(t, |x| x.base);
    // soldier_update.md step 7: reach = range x 15 + hp - 50, less cdiv((100 - energy) x reach, 200); no merc = range
    let throw_tiles = || match st.merc {
        Some(m) => {
            let reach = it(11) as i32 * 15 + m.hp - 50;
            (reach - cdiv((100 - m.energy) * reach, 200)).max(0) / 15
        }
        None => it(11) as i32,
    };
    let mut r: Vec<Row> = Vec::new();
    match t {
        // Insert #14788: the baseball (mod) has the rock rows.
        _ if ja1logic::perks::is_rock(t) => {
            // shooting.md "Projectile impact" 3d: blast kind 1 hits a soldier for random(4) + 1 and lands as a rock
            // (condition 100); 4a: on an empty tile it only lands; Blast tile does nothing for kind 1
            r.push((("THROW:", vec![v(format!("{} TILES", throw_tiles()))]), None));
            r.push((("DAMAGE:", vec![v("1-4".into()), l(" ON A HIT")]), Some(("BLAST:", vec![l("NONE")]))));
        }
        0x14 | 0x15 => {
            // Smoke Bomb / Eagle Smokeball: blast kind 0 (ExplosiveKind? 0x5AB78). Live in 1.13b (#85 c14444,
            // validate/live_smoke_throw.py): the thrown item vanishes, no cloud, no damage (bug list #2 row 69).
            r.push((("THROW:", vec![v(format!("{} TILES", throw_tiles()))]), None));
            r.push((("CLOUD:", vec![l("NONE")]), Some(("DAMAGE:", vec![l("NONE")]))));
        }
        _ if own.is_some() || (1..=14).contains(&t) => {
            // Insert #14588 item 2 (mock 8 c14581): DAMAGE | AT RANGE, RANGE | AP(FIRST), NOISE | JAM/BREAK, MODS.
            // No CLIP row (the top bar has it), no ON / SILENT words.
            let b = wb(5);
            r.push((("DAMAGE:", vec![v(format!("{}-{}", b * 75 / 100, b * 125 / 100))]),
                    Some(("AT RANGE:", vec![v(format!("{}-{}", b * 25 / 100, b * 75 / 100))]))));
            // #123 mod gun_roles (Insert #16242 part 2): the damage is that of one pellet
            if let Some((n, deg)) = ja1logic::guns::pellets(t).filter(|_| inv.roles) {
                r.push((("PELLETS:", vec![v(n.to_string()), l(" A SHOT")]), Some(("SPREAD:", vec![v(deg.to_string()), l(" DEGREES")]))));
            }
            let range: Cell = ("RANGE:", vec![v(it(11).to_string()), l(" TILES")]);
            let ap = st.merc.map(|m| -> Cell { {
                let ap = shot_ap(inv, t, &m);
                // attack.rs action_ap 4a: the first shot also raises the gun (weapon byte 2)
                ("AP(FIRST):", vec![v(ap.to_string()), l(" ("), v(((ap + wb(2)) & 0xFF).to_string()), l(")")])
            } });
            r.push((range, ap));
            // #123 mod burst (Insert #16242 part 4): the rounds of a burst and its AP
            if let Some(b) = own.and_then(|x| x.burst.as_ref()) {
                let ap = st.merc.map(|m| -> Cell {
                    let ap = shot_ap(inv, t, &m) + b.ap;
                    ("BURST AP:", vec![v(ap.to_string()), l(" ("), v(((ap + wb(2)) & 0xFF).to_string()), l(")")])
                });
                let left = if b.recoil == 0 { vec![v(NO_RECOIL.into())] } else { vec![v(BURST_SHOTS.to_string()), l(" ROUNDS")] };
                r.push((("BURST:", left), ap));
            }
            let sil = (st.att.0 == SILENCER).then_some(st.att.1);
            let nz = vec![(noise(inv, g, sil).to_string(), if sil.is_some() { FIT } else { VAL }), l(" TILES")];
            let pc = |x: (i32, i32)| (pct_text(x), if x.0 * 10 >= x.1 { ON } else { VAL });
            // #123 mod gun_roles: a revolver has its own NEVER JAMS row and only the break chance
            let sure = inv.roles && ja1logic::guns::never_jams(t);
            let jb = cond.map(|c| {
                let (j, k) = jam_break(c, it(7) != 0);
                if sure { ("BREAK:", vec![pc(k)]) } else { ("JAM/BREAK:", vec![pc(j), l(" / "), pc(k)]) }
            });
            r.push((("NOISE:", nz), jb));
            if sure {
                r.push((("", vec![v("NEVER JAMS".into())]), None));
            }
            // Insert #16342 part 3: the ammo, above MODS (the steel preview reads rows 0..2 and the last row by place)
            let mut ammo: Vec<(String, u8)> = Vec::new();
            for b in ammo_boxes(inv, t) {
                if !ammo.is_empty() {
                    ammo.push(l(" OR "));
                }
                ammo.push(v(ammo_short(b).into()));
            }
            r.push((("AMMO:", ammo), None));
            // item 5: one chip per mod the gun takes, SILENCER, SCOPE, STEEL; fitted = blue
            let mut mods: Vec<(String, u8)> = Vec::new();
            for (x, w) in [(SILENCER, "SILENCER"), (SCOPE, "SCOPE")] {
                // a gun of ours with two boxes (the Python) takes what one of its base types takes, with each box in it
                let takes = |b: u8| fits(inv, x, b);
                let any = own.map_or(takes(g), |o| ja1logic::guns::GUNS.iter().any(|k| k.id == o.id && takes(k.base)));
                let any = ja1logic::guns::row_fit(x, t).map_or(any, |r| r == 1);
                if st.att.0 == x || any {
                    mods.push((w.into(), if st.att.0 == x { FIT } else { VAL }));
                }
            }
            if merged(inv, STEEL, t) != 0 {
                mods.push(("STEEL".into(), VAL));
            }
            let mut cell: Vec<(String, u8)> = Vec::new();
            for (k, m) in mods.into_iter().enumerate() {
                if k > 0 {
                    cell.push(l(" "));
                }
                cell.push(m);
            }
            if cell.is_empty() {
                cell.push(("NONE".into(), NONE_C));
            }
            r.push((("MODS:", cell), None));
        }
        15 | 16 => {
            let b = wb(5);
            let ap = st.merc.map(|m| -> Cell { ("AP/BLOW:", vec![v(shot_ap(inv, t, &m).to_string())]) });
            r.push((("DAMAGE:", vec![v(format!("{}-{}", b - 15, b + 15)), l(" X COND")]), ap));
            r.push((("RANGE:", vec![v("NEXT TILE".into())]), Some(("NOISE:", vec![("SILENT".into(), ON)]))));
            // #85: the snake fight in deep water (effect_notes)
            for (text, warn) in effect_notes(t, cond) {
                r.push((("", vec![(text, if warn { ON } else { LBL })]), None));
            }
        }
        0x23..=0x26 | 0x2D..=0x31 => {
            let (a, wear) = armour(inv, t);
            let full = cond.map(|c| ("FULL ON:", vec![v(format!("{}%", c.clamp(0, 100))), l(" HITS")]));
            r.push((("STOPS:", vec![v(a.to_string()), l(" A HIT")]), full));
            let treated = merged(inv, 0x48, t);
            let place = if t <= 0x26 { "HEAD" } else { "BODY" };
            let comp = if treated != 0 { vec![v(format!("STOPS {}", armour(inv, treated).0))] } else { vec![l("NO")] };
            r.push((("WORN ON:", vec![v(place.into())]), Some(("COMP 17:", comp))));
            r.push((("WEARS:", vec![l("COND -"), v((wear * (a * 50 / 100) / 100).to_string()), l(" A FULL HIT")]), None));
        }
        SILENCER => {
            let g: Vec<&str> = (1..=14).filter(|&g| fits(inv, SILENCER, g)).map(gun_short).collect();
            r.push((("FITS:", vec![v(g.join(" "))]), None));
            r.extend(own_fit_rows(|t, b| own_takes(inv, SILENCER, t, b)));
            if let Some(c) = cond {
                r.push((("NOISE:", vec![l(&format!(".45 {} TILES, NOW ", noise(inv, 2, None))), (noise(inv, 2, Some(c as u8)).to_string(), ON),
                                        l(&format!(" AT {c}% COND"))]), None));
            }
        }
        SCOPE => {
            let g: Vec<&str> = (1..=14).filter(|&g| fits(inv, SCOPE, g)).map(gun_short).collect();
            for (k, part) in g.chunks(5).enumerate() {
                r.push(((if k == 0 { "FITS:" } else { "" }, vec![v(part.join(" "))]), None));
            }
            r.extend(own_fit_rows(|t, b| own_takes(inv, SCOPE, t, b)));
        }
        0x36..=0x3D => {
            let g: Vec<&str> = (1..=14).filter(|&g| inv.weapons.get(g * 6 + 1).copied() == Some(t)).map(|g| gun_short(g as u8)).collect();
            r.push((("FITS:", vec![v(g.join(" "))]), None));
            r.extend(own_fit_rows(|_, b| inv.weapons.get(b as usize * 6 + 1).copied() == Some(t)));
        }
        0x11 => {
            // combat.md "Burying a mine" step 2 (armed only at condition 10+), "Using the hand item on a tile" (10 AP),
            // "Springing a ground item" (a set mine explodes with kind 2), Blast tile kind 2 + Effect hit step 5
            r.push((("BURY:", vec![v("NEXT TILE".into())]), Some(("AP:", vec![v("10".into())]))));
            r.push((("DAMAGE:", vec![v("25-50".into())]), Some(("BLAST:", vec![v("2 TILES".into())]))));
            r.push((("", vec![l("20% LESS FOR EACH TILE OUT")]), None));
            if cond.is_some_and(|c| c < 10) {
                r.push((("", vec![("UNDER 10% COND: NOT ARMED".into(), ON)]), None));
            }
        }
        _ if matches!(it(2), 0x95 | 0x9D) && t >= 0x16 && !ja1logic::perks::is_rock(t) => {
            // aim.rs blast_kind (ExplosiveKind? 0x5AB78) and combat.md "Blast tile" / "Effect hit" / "Gas start"
            let k = match t {
                0x16..=0x1B => t - 0x12,
                0x1C | 0x1D => 2,
                _ => 3,
            };
            let first: Cell = if it(2) == 0x95 {
                ("THROW:", vec![v(format!("{} TILES", throw_tiles()))])
            } else {
                ("PLACE:", vec![v("NEXT TILE".into())])
            };
            let radius = match k {
                2 | 4 => 2,
                3 | 5 | 7 | 9 => 4,
                _ => 3,
            };
            let blast: Cell = ("BLAST:", vec![v(format!("{radius} TILES"))]);
            let fall: Row = (("", vec![l("20% LESS FOR EACH TILE OUT")]), None);
            // shooting.md "Projectile impact" 2: a thrown item (+0x1E4 = its condition, LaunchProjectile 0x5927A)
            // goes off off a direct hit only on the Roll; placed charges do not roll
            // placed: UseCost 0x59AE8 kind 0x9D = path AP + 6 (combat.md "Use cost" step 3; the mine's BURY row shows
            // its + 10 the same way)
            let second: Option<Cell> = if it(2) == 0x95 {
                cond.map(|c| ("DUD:", vec![v(format!("{}%", dud_pct(c)))]))
            } else {
                Some(("AP:", vec![v("6".into())]))
            };
            r.push((first, second));
            match k {
                2 | 3 => {
                    let (lo, hi) = if k == 2 { (25, 50) } else { (50, 100) };
                    r.push((("DAMAGE:", vec![v(format!("{lo}-{hi}"))]), Some(blast)));
                }
                4 | 5 => {
                    r.push((("BREATH:", vec![v("20-30".into()), l(" LOST")]), Some(blast)));
                    let (cloud, turns, water) = if k == 4 { (3, "1-2", 3) } else { (5, "3-4", 5) };
                    r.push((("CLOUD:", vec![v(format!("{cloud} TILES"))]),
                            Some(("TURNS:", vec![v(turns.into()), l(&format!(" WATER {water}"))]))));
                }
                6 | 7 => {
                    r.push((("BREATH:", vec![v("50-70".into()), l(" LOST")]), Some(blast)));
                    r.push((("DAMAGE:", vec![v("1".into())]), None));
                }
                _ => {
                    r.push((("DAMAGE:", vec![v("15-30".into())]), Some(blast)));
                    r.push((("BREATH:", vec![v("40-60".into()), l(" LOST")]), None));
                }
            }
            r.push(fall);
        }
        _ => {
            // Insert #15143 part 3 (+ #15153, #15155, #15162, #15164): one note row per rule of a hidden effect
            for (text, warn) in effect_notes(t, cond) {
                r.push((("", vec![(text, if warn { ON } else { LBL })]), None));
            }
        }
    }
    r
}

/// The drinks left in a canteen (0x41) or a beer (0x4F) of condition `c` (inventory.md "Drink"): a sip takes 20
/// while c > 20, else c for beer and c - 1 for the canteen (it keeps the last); a sip of 1 or less = "Empty".
pub fn drinks_left(t: u8, mut c: i32) -> i32 {
    let mut n = 0;
    loop {
        let sip = if c > 20 { 20 } else if t == 0x4F { c } else { c - 1 };
        if sip <= 1 {
            return n;
        }
        c -= sip;
        n += 1;
    }
}

/// Insert #15143 part 3: the note rows of an item whose game effect the band does not show yet (the maintainer's approved
/// lines of #15153 / #15155 / #15162, one row per part; font 0 draws no '+', so "+N" reads as words). The stat words
/// are the progress view's labels (MED, DEX, MEC, WIS: prefixes of the stat box words); BREATH = the band's word for
/// energy. Each pair: (text, true = the red warning colour). A fan fix row "UNDER 10% COND: NO EFFECT" comes with
/// F43 (gas mask, goggles + scope aim) or F75 (goggles view, extended ear); red when the item is under 10% now.
/// `cond` None (not known): no drinks row and no "UNDER 10% COND" row.
pub fn effect_notes(t: u8, cond: Option<i32>) -> Vec<(String, bool)> {
    effect_notes_with(t, cond, ja1logic::fanfix::on(43), ja1logic::fanfix::on(75))
}

/// `effect_notes` with the fan fixes F43 and F75 given.
pub fn effect_notes_with(t: u8, cond: impl Into<Option<i32>>, f43: bool, f75: bool) -> Vec<(String, bool)> {
    let cond: Option<i32> = cond.into();
    let s = |v: &[&str]| v.iter().map(|x| (x.to_string(), false)).collect::<Vec<_>>();
    let mut out = match t {
        // sun goggles (eyes place 3): view range 7 -> 8 tiles (sector.rs armour_bonus_115m, op 243), and the shot
        // distance counts 10% shorter for the hit chance (shooting.md:627)
        0x27 => s(&["SEES 1 TILE FARTHER", "SHOTS: DISTANCE COUNTS 10% LESS"]),
        // gas mask: the gas cut by its condition % (attack.rs:443); the spare-AP breath at the turn start is not
        // skipped on a gas tile (turns.rs:1080-1095)
        0x28 => s(&["CUTS GAS BY ITS COND %", "BREATH COMES BACK IN GAS"]),
        // extended ear: skill bonus 5 - (100 - cond) / 20 (inventory.md "After the loop", sector.rs:1376) adds to
        // the loudness; distance / 15 = tiles (noise.rs:63-67, search.rs:62). Not 0x2A, the radio (sector.rs:1375).
        0x2B => s(&["HEARS 5 TILES FARTHER", "1 LESS PER 20% COND LOST"]),
        // camouflage kit: enemy sight range -30% unless the ground class is 0, 3 (water), 8, 9 (sight.rs:49-52);
        // +3 days a use (inventory.rs:968), -1 each morning (ledger.rs:371)
        0x47 => s(&["ENEMY SIGHT -30%", "NOT IN WATER", "3 DAYS"]),
        // first aid kit: no skill gate; points = AP x ((DEX + 2 x min(charges, 100) + 3 x MED + 10 x level) / 7) / 50
        // (combat.md:1000-1016)
        0x49 => s(&["ANY MERC CAN BANDAGE", "MED AND DEX SET THE SPEED"]),
        // medical kit: half again the points, half the charges (combat.md:1006-1012); doctor duty weight 2 vs 1
        // (strategic.md:326-332)
        0x4A => s(&["HEALS 50% FASTER", "HALF THE SUPPLIES", "DOCTORS COUNT IT DOUBLE"]),
        // tool kit: points a day = cond % x ((MEC x DEX + 5 x (level - 1)) x 3 / 200) / 100 (duties.rs:206-217);
        // places 1 and 7..11 only (duties.rs:226)
        0x4B => s(&["MEC AND DEX SET THE SPEED", "FIXES OTHER HAND AND POCKETS"]),
        // locksmith's kit: opens when cond % x (WIS x MEC x DEX / 10000 + 5 x level) >= the lock (doors.rs:223-237)
        0x4C => s(&["OPENS IF MEC, DEX AND WIS", "BEAT THE LOCK: NO ROLL"]),
        // metal detector in hand: cond % chance to find a mine up to 2 tiles ahead (update.rs:2063-2075)
        0x4D => s(&["WALK WITH IT IN HAND:", "COND % CHANCE TO FIND MINES", "2 TILES AHEAD"]),
        // crowbar: force = energy x ((hp + missing / 2) / 2) / 100, +50% at cond 10+, can break (usetile.rs:134-160)
        0x76 => s(&["FORCE 50% MORE", "BREATH AND HEALTH SET THE FORCE", "CAN BREAK"]),
        // canteen / beer: 5 AP, rest (100 - energy) x n with n <= 20 (inventory.md "Drink"); the canteen refills
        // each night in the sector (strategic.md:1729-1732), the beer does not
        0x41 | 0x4F => {
            let mut out = s(&["5 AP: 20% OF LOST BREATH BACK"]);
            if let Some(n) = cond.map(|c| drinks_left(t, c)) {
                out.push((match n {
                    0 => "EMPTY".to_string(),
                    1 => "1 DRINK".to_string(),
                    _ => format!("{n} DRINKS"),
                }, n == 0));
            }
            out.push(((if t == 0x41 { "REFILLS OVERNIGHT" } else { "NO REFILL" }).into(), false));
            out
        }
        // knife / combat knife: the snake fight in deep water (ReviveRoll? 0x401B4, combat.md "Snake attack in deep
        // water"; the snake: strategy guide p. s013 RK / KS, docs/guide/md/s013.md): a knife in hand gives the
        // fight chance 80% more; from a pocket it comes to the hand when two Random(100) both fall below DEX
        0x0F | 0x10 => s(&["SNAKE IN DEEP WATER:", "80% MORE CHANCE TO LIVE", "IN A POCKET: DEX SETS THE DRAW"]),
        _ => Vec::new(),
    };
    let fix = match t {
        0x27 => f43 || f75,
        0x28 => f43,
        0x2B => f75,
        _ => false,
    };
    if let Some(c) = cond.filter(|_| fix) {
        out.push(("UNDER 10% COND: NO EFFECT".into(), c < 10));
    }
    out
}

/// The band's height: 8 rows per row + 4 for the separator, 0 without rows; the T3 table of a gun (Insert #14588
/// item 1, mock 8 c14581): 10 rows per row + 5.
fn band_h(n: usize, t3: bool) -> i32 {
    match (n, t3) {
        (0, _) => 0,
        (_, true) => n as i32 * 10 + 5,
        _ => n as i32 * 8 + 4,
    }
}

/// Insert #14588: the gun rows (items 1..14) take the T3 table look; Insert #14677 Part C: every item family does
/// (an item with no rows has no band: band_h(0) = 0).
fn is_t3(t: u8) -> bool {
    t != 0
}

/// Insert #14677 Part C: the kind of a T3 row with an empty label: a continuation of the FITS row above (a value
/// well under the value wells, x 50..207) or a note (one full-width well x 8..207). (box x0, x1, text x)
fn t3_free_row(rows: &[Row], k: usize) -> (i32, i32, i32) {
    let cont = rows[..k].iter().rev().find(|r| !r.0 .0.is_empty()).is_some_and(|r| r.0 .0 == "FITS:");
    if cont { (8 + T3_PLATE + 1, 208, 8 + T3_VAL) } else { (8, 208, 11) }
}

/// #85 short_text (JA1_SHORT_TEXT, setup page 2 slot 7): the switch the window's callers put in `Info::short`.
pub fn short_text_on() -> bool {
    // Insert #14300: a live row on the H card MODS page.
    crate::config::on(crate::config::SHORT_TEXT)
}

/// #85 docs/help/item_lines.tsv (Insert #14300): item, name, short line (every word from the item's INVQUOTE.EDT text;
/// FULL = the full text fits one line), and for a changed gun the line with the mod gun_roles on (column 4, words from
/// invdraw::ROLE_TEXTS, Insert #16242).
const ITEM_LINES: &str = include_str!("../../../docs/help/item_lines.tsv");

/// The short line of item `t`, or None (no row, or FULL: the box keeps its full text).
pub fn short_line(t: u8, roles: bool) -> Option<&'static str> {
    ITEM_LINES.lines().filter(|l| !l.starts_with('#')).find_map(|l| {
        let mut f = l.split('\t');
        (f.next()?.parse::<u8>().ok()? == t).then_some(())?;
        let old = f.nth(1)?.trim();
        let line = f.next().map(str::trim).filter(|l| roles && !l.is_empty()).unwrap_or(old);
        (line != "FULL" && !line.is_empty()).then_some(line)
    })
}

/// #85 short_text: what the short box of `i` shows in its one text row.
#[derive(Debug, PartialEq)]
enum ShortRow {
    /// The item's own short line (item_lines.tsv column 3).
    Line(&'static str),
    /// Insert #14742: a FULL row: the full text fits one line, so it takes the short box too.
    Full,
}

/// Insert #14742: the one test for "the box of `i` has a short row", used by `shape()` (rect) and `draw()` so the two
/// can not disagree. None = switch off, no row, or a FULL item whose full text wraps to more than 1 line at 194 (the
/// tall box keeps it).
fn short_row(i: &Info, inv: &InvData) -> Option<ShortRow> {
    if ammo::is_box(i.entry[0]) && !round_rows(&i.entry).is_empty() {
        return plain_line(i.entry[0]).map(ShortRow::Line);
    }
    if !i.short {
        return None;
    }
    let t = shown_t(i);
    if let Some(line) = short_line(t, inv.roles) {
        return Some(ShortRow::Line(line));
    }
    let full = ITEM_LINES.lines().filter(|l| !l.starts_with('#')).any(|l| {
        let mut f = l.split('\t');
        f.next().and_then(|n| n.parse::<u8>().ok()) == Some(t) && f.nth(1).map(str::trim) == Some("FULL")
    });
    (full && crate::msgbox::lines_wrap_enc(&crate::panel::W0, &box_text(i, inv), 194, true).0.len() <= 1)
        .then_some(ShortRow::Full)
}

/// The full text of the box of `i` (INVQUOTE.EDT, +1 encoding); money puts its amount in place of "AMOUNT".
fn box_text(i: &Info, inv: &InvData) -> Vec<u8> {
    let t = shown_t(i);
    let rec = inv.quotes.get(t as usize * 270..t as usize * 270 + 270).unwrap_or(&[]);
    let desc = text_of(rec, 30, 240);
    if t != 0x6F {
        return desc;
    }
    let mut amount = b"$".to_vec();
    if i.value != 0 {
        amount.extend_from_slice(i.value.to_string().as_bytes());
    }
    let amount: Vec<u8> = amount.iter().map(|b| b.wrapping_add(1)).collect();
    match desc.windows(5).position(|w| w == b"BNPVO") {
        Some(k) => [&desc[..k], &amount[..], &desc[k + 5..]].concat(),
        None => desc,
    }
}

/// The box rectangle of `i` (x, y, w, h): `question::BOX`; with a short line H = 50, with a stat band H grows by the
/// band; the box moves by (80 - H) / 2 (Insert #14300 step 5).
pub fn rect(i: &Info, inv: &InvData) -> (i32, i32, i32, i32) {
    let (bx, by, bw, bh) = BOX;
    let (short, band) = shape(i, inv);
    if !short && band == 0 {
        return BOX;
    }
    let h = if short { 50 } else { bh } + band;
    (bx, (by + (bh - h) / 2).max(0), bw, h) // (a box of 155 rows or more starts at the top edge)
}

/// The item a box shows (a passport 0x59 of a merc who is not an A.I.M. merc shows 0x5A).
fn shown_t(i: &Info) -> u8 {
    if i.t == 0x59 && !ja1logic::is_aim_merc(i.profile as i32) { 0x5A } else { i.t }
}

/// Insert #16347: the condition of the item of the box. None with the numbers flag 0: a type of the store list or a kit
/// item of the A.I.M. screen. 1.13b sends the fixed value 20 there and does not show it, so it is no condition.
fn known_cond(i: &Info) -> Option<i32> {
    i.numbers.then_some(i.value as i32)
}

/// Whether the box of `i` takes the short line, and its band height.
fn shape(i: &Info, inv: &InvData) -> (bool, i32) {
    let t = shown_t(i);
    let short = short_row(i, inv).is_some();
    let n = rows_of(i, inv).len();
    (short, band_h(n, is_t3(t)))
}

/// The screen rectangle (x0, y0, x1, y1, end exclusive) of the STEEL chip of the box of `i`; None when the box has no
/// STEEL chip (no band, Item Info off, not a gun that STEEL merges with).
pub fn steel_chip(fonts: &[crate::panel::Font; 3], i: &Info, inv: &InvData) -> Option<(i32, i32, i32, i32)> {
    let st = i.stats?;
    let t = shown_t(i);
    if !i.opt_info || !is_t3(t) || merged(inv, STEEL, t) == 0 {
        return None;
    }
    let rows = rows_of(&Info { stats: Some(st), ..*i }, inv);
    let k = rows.len().checked_sub(1)? as i32;
    let chip = t3_chips(fonts, &rows.last()?.0 .1).into_iter().find(|c| c.2 == "STEEL")?;
    let (bx, ny, _, _) = rect(i, inv);
    let y = ny + 27 + T3_ROW * k;
    Some((bx + chip.0, y, bx + chip.1, y + T3_CELL_H))
}

/// Insert #14588 item 7: the `Stats::steel` the box of `i` wants with the mouse at `m` = the mouse on the normal STEEL
/// chip or on the preview's STEEL chip (the chip may move in the preview; both places count, so it does not flicker).
/// None = the box has no STEEL chip (nothing to redraw).
pub fn steel_hover(fonts: &[crate::panel::Font; 3], i: &Info, inv: &InvData, m: (i32, i32)) -> Option<bool> {
    let st = i.stats?;
    let at = |steel: bool| steel_chip(fonts, &Info { stats: Some(Stats { steel, ..st }), ..*i }, inv);
    let inside = |r: (i32, i32, i32, i32)| (r.0..r.2).contains(&m.0) && (r.1..r.3).contains(&m.1);
    let (a, b) = (at(false)?, at(true)?);
    Some(inside(a) || inside(b))
}

/// What `draw` did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    /// t = 0, or Item Info off for an item that is not a picture item: the screen is as before.
    Nothing,
    /// The box is on the screen (the saved rectangle `question::BOX` goes back after the wait).
    Box,
    /// A picture item's picture is on the screen (result 1: the caller draws the screen again).
    Picture,
}

impl Shown {
    /// The result of the original (1 = draw the screen again).
    pub fn result(self) -> i32 {
        (self == Shown::Picture) as i32
    }
}

fn text_of(rec: &[u8], at: usize, len: usize) -> Vec<u8> {
    let b = rec.get(at..(at + len).min(rec.len())).unwrap_or(&[]);
    b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())].to_vec()
}

/// Steps 1..6 on the screen of `p`.
pub fn draw(p: &mut Painter, inv: &InvData, i: Info) -> Shown {
    if i.t == 0 {
        return Shown::Nothing;
    }
    let t = shown_t(&i);
    let rec = inv.quotes.get(t as usize * 270..t as usize * 270 + 270).unwrap_or(&[]);
    let (name, desc) = (text_of(rec, 0, 30), text_of(rec, 30, 240));
    let it = |k: usize| inv.item_types.get(t as usize * 12 + k).copied().unwrap_or(0);
    let mut scratch = vec![0u8; 64000];
    let mut table0 = *p.table0;
    if matches!(it(4), 0x1A | 0x74 | 0x52) {
        {
            let mut q = Painter { d: p.d, buf: &mut scratch, table0: &mut table0, table29: p.table29 };
            let n = if t == 0x5A { "item89.pcc".to_string() } else { format!("item{}.pcc", t) };
            load_pcx(&mut q, inv, &n, 0, 0);
            if i.opt_sub && (t == 0x59 || t == 0x5A) {
                let (ls, _) = crate::msgbox::lines_wrap_enc(&q.d.fonts[2].widths, &desc, 144, true);
                for (k, l) in ls.iter().enumerate() {
                    q.text(l, 28, 80 + 11 * k as i32, false, 1, 0, 2);
                }
            }
        }
        for y in 0..150 {
            for x in 0..200 {
                let v = scratch[(y * PW + x) as usize];
                if v != 0 {
                    p.put(60 + x, 20 + y, v);
                }
            }
        }
        return Shown::Picture;
    }
    if !i.opt_info {
        return Shown::Nothing;
    }
    let text = box_text(&i, inv);
    let (bx, by, bw, bh) = BOX;
    // Insert #14742: the box shape (short_shape) and the text row (short) come from the same test as rect()
    let row = short_row(&i, inv);
    let short_shape = row.is_some();
    let short = match row { Some(ShortRow::Line(l)) => Some(l), _ => None };
    let rows = rows_of(&i, inv);
    let s_h = band_h(rows.len(), is_t3(t));
    let (_, ny, _, nh) = rect(&i, inv);
    // a tall box does not fit below the retail place: it is built at the top of the scratch picture
    let by = if by + nh > 200 { 0 } else { by };
    {
        let mut q = Painter { d: p.d, buf: &mut scratch, table0: &mut table0, table29: p.table29 };
        load_pcx(&mut q, inv, "PANEL_P.PCC", bx, by);
        for y in 0..68 {
            for x in 0..64 {
                let v = q.buf[((by + 6 + y) * PW + bx + 69 + x) as usize];
                q.buf[((by + 6 + y) * PW + bx + 6 + x) as usize] = v;
            }
        }
        // #85 short box: the top 28 rows (picture, name, numbers) as retail, bare leather rows 40.. of the empty box,
        // the bottom 10 rows of the box. #85 stat band: S bare leather rows after row 28, the rest of the box S rows
        // lower.
        if short_shape || s_h > 0 {
            let bare: Vec<u8> = q.buf[(by * PW) as usize..((by + bh) * PW) as usize].to_vec();
            let row = |y: i32| &bare[(y * PW + bx) as usize..(y * PW + bx + bw) as usize];
            for y in 28..nh {
                let sy = if y < 28 + s_h {
                    40 + (y - 28) % 28
                } else if !short_shape {
                    y - s_h
                } else if y < nh - 10 {
                    40 + (y - 28 - s_h) % 28
                } else {
                    bh - (nh - y)
                };
                let o = ((by + y) * PW + bx) as usize;
                q.buf[o..o + bw as usize].copy_from_slice(row(sy));
            }
        }
        invdraw::picture(&mut q, inv, it(4), bx + 10, by + 10, 0x0A);
        if i.value < 10 && (it(9) != 0 || it(7) != 0) {
            q.text(b"useless", bx + 31, by + 16, true, 0xED, 1, 0);
        } else if i.count < 0 {
            q.text(b"jammed", bx + 31, by + 16, true, 0xED, 1, 0);
        }
        let name: Vec<u8> = name.iter().map(|&b| if (b as i8) > 0x20 { b - 1 } else { b }).collect();
        // #123 mod gun_roles: a wide name does not fit in the place before the ammo count: 2 small lines
        match name_split(&q.d.fonts, inv.roles, t, &name) {
            Some(k) => {
                q.text(&name[..k], bx + 60, by + 10, false, 0xFF, 8, 0);
                q.text(&name[k + 1..], bx + 60, by + 18, false, 0xFF, 8, 0);
            }
            None => q.text(&name, bx + 60, by + 14, false, 0xFF, 8, 1),
        }
        let clip = it(5) as i8;
        if i.numbers && clip != 99 && it(6) == 1 {
            invdraw::number(&mut q, (i.count as i32).abs(), 2, bx + 138, by + 14, 0x28, 8, 1);
            q.text(b"/", bx + 150, by + 14, false, 0x28, 8, 1);
            invdraw::number(&mut q, clip as i32, 2, bx + 156, by + 14, 0x28, 8, 1);
        }
        if i.numbers && it(10) != 0 {
            q.element(0x42, bx + 174, by + 11, None);
            invdraw::cond_bar(&mut q, i.value as u8 as i8 as i32, bx + 176, by + 13);
            invdraw::number(&mut q, i.value as i32, 3, bx + 181, by + 14, 0x28, 8, 1);
            q.text(b"%", bx + 199, by + 14, false, 0x28, 8, 1);
        }
        if is_t3(t) {
            let sh = i.stats.and_then(|st| shades(&st.pal));
            band_t3(&mut q, &rows, bx, by, sh.as_ref());
        } else {
            band(&mut q, &rows, bx, by);
        }
        let steel = i.stats.filter(|st| st.steel && is_t3(t) && merged(inv, STEEL, t) != 0);
        if let Some(st) = steel {
            // Insert #14588 item 7: the text area shows the STEEL line while the mouse is on the STEEL chip
            runs(&mut q, &steel_line(inv, t, st.merc), bx + 10, by + 30 + s_h);
        } else if let Some(line) = short {
            q.text(line.as_bytes(), bx + 10, by + 30 + s_h, false, 0x28, 8, 0);
        } else {
            let (ls, _) = crate::msgbox::lines_wrap_enc(&q.d.fonts[0].widths, &text, 194, true);
            for (k, l) in ls.iter().enumerate() {
                q.text(l, bx + 10, by + 30 + s_h + 8 * k as i32, false, 0x28, 8, 0);
            }
        }
    }
    // the box was built at the retail place; a short or banded box goes to its own rows (rect)
    for y in 0..nh {
        let (o, src) = (((ny + y) * PW + bx) as usize, ((by + y) * PW + bx) as usize);
        p.buf[o..o + bw as usize].copy_from_slice(&scratch[src..src + bw as usize]);
    }
    Shown::Box
}

/// #85 item_stats: the separator (one line 0x07 over 0x29, x 8..207, 3 rows above the band's end) and the rows of
/// the band at box row 28, 8 rows each: label at x 10 (right cell x 110), value 40 pixels after it; font 0, shadow 8.
fn band(q: &mut Painter, rows: &[Row], bx: i32, by: i32) {
    if rows.is_empty() {
        return;
    }
    separator(q, bx, by + 28 + band_h(rows.len(), false) - 3);
    for (k, (left, right)) in rows.iter().enumerate() {
        let y = by + 28 + 8 * k as i32;
        for (col, cell) in [Some(left), right.as_ref()].into_iter().enumerate() {
            let Some((lab, parts)) = cell else { continue };
            let x = bx + 10 + 100 * col as i32;
            q.text(lab.as_bytes(), x, y, false, LBL, 8, 0);
            runs(q, parts, x + VAL_DX, y);
        }
    }
}

/// The band separator: one line 0x07 over 0x29 at row `sy`, x 8..207 of the box.
fn separator(q: &mut Painter, bx: i32, sy: i32) {
    for x in bx + 8..bx + BOX.2 - 8 {
        q.put(x, sy, 0x07);
        q.put(x, sy + 1, 0x29);
    }
}

/// Band text parts from x `cx` at row `y` (font 0, shadow 8); returns the end x. Font 0 has no '<' (a blank glyph)
/// and its '%' reads as an X: the "<1%" of JAM/BREAK and every band '%' take the glyphs.rs extras (Insert #14588
/// items 3 + 6).
fn runs(q: &mut Painter, parts: &[(String, u8)], mut cx: i32, y: i32) -> i32 {
    for (txt, fg) in parts {
        for &ch in txt.as_bytes() {
            let g = if ch == b'%' { crate::glyphs::BAND_PCT } else { ch };
            if ch == b'<' || ch == b'%' {
                for (i, j, ink) in crate::glyphs::pixels(g) {
                    q.put(cx + i, y - 1 + j, if ink { *fg } else { 8 });
                }
                cx += crate::glyphs::W;
            } else {
                q.text(&[ch], cx, y, false, *fg, 8, 0);
                cx += crate::panel::text_width(&q.d.fonts, 0, &[ch]);
            }
        }
    }
    cx
}

/// Insert #14588 item 1: the lighten (x1.18, raised plates) and darken (x0.72, sunken wells) tables of `pal`: each
/// index -> the nearest palette colour (squared RGB distance, lowest index on a tie) of its colour times the factor.
/// None for an unknown (all 0) palette.
pub struct Shades {
    pub light: [u8; 256],
    pub dark: [u8; 256],
    /// The band blue (FIT) on this palette: 0xA0 is blue (81,203,255) in the tactical palettes but green on the
    /// island map's; the nearest colour to it, outside the map's water rotation 0xD7..0xDE.
    pub blue: u8,
    /// The band orange (WORSE) on this palette, the same way.
    pub worse: u8,
}

/// The blue of FIT 0xA0 in the tileset 0 palette.
const FIT_RGB: [i32; 3] = [81, 203, 255];
/// The orange of WORSE 0x45 in the tileset 0 palette.
const WORSE_RGB: [i32; 3] = [227, 121, 60];

pub fn shades(pal: &Pal) -> Option<Shades> {
    if pal.0.iter().all(|&v| v == 0) {
        return None;
    }
    let p = &pal.0;
    let near = |c: [i32; 3]| -> u8 {
        let mut best = (i32::MAX, 0u8);
        for i in (0..256).filter(|i| !(0xD7..=0xDE).contains(i)) {
            let d: i32 = (0..3).map(|k| (p[3 * i + k] as i32 - c[k]).pow(2)).sum();
            if d < best.0 {
                best = (d, i as u8);
            }
        }
        best.1
    };
    let table = |f: f64| -> [u8; 256] {
        std::array::from_fn(|i| near(std::array::from_fn(|k| ((p[3 * i + k] as f64 * f) as i32).min(255))))
    };
    Some(Shades { light: table(1.18), dark: table(0.72), blue: near(FIT_RGB), worse: near(WORSE_RGB) })
}

/// Top / left and bottom / right edge colours of a T3 cell: raised = light top, sunken = dark top.
const EDGE_D: u8 = 0x07;
const EDGE_L: u8 = 0x29;

/// One bevelled T3 cell x0..x1 - 1, y0..y1 - 1 of the screen: the leather through the lighten (raised) or darken
/// (sunken) table, then the edges.
fn well(q: &mut Painter, (x0, y0, x1, y1): (i32, i32, i32, i32), raised: bool, sh: Option<&Shades>) {
    if let Some(sh) = sh {
        let t = if raised { &sh.light } else { &sh.dark };
        for y in y0..y1 {
            for x in x0..x1 {
                let o = (y * PW + x) as usize;
                q.buf[o] = t[q.buf[o] as usize];
            }
        }
    }
    let (hi, lo) = if raised { (EDGE_L, EDGE_D) } else { (EDGE_D, EDGE_L) };
    for x in x0..x1 {
        q.put(x, y0, hi);
        q.put(x, y1 - 1, lo);
    }
    for y in y0..y1 {
        q.put(x0, y, hi);
        q.put(x1 - 1, y, lo);
    }
}

/// T3 row step, cell height, label plate width and value x (Insert #14588 item 1).
const T3_ROW: i32 = 10;
const T3_CELL_H: i32 = 9;
const T3_PLATE: i32 = 41;
const T3_VAL: i32 = 45;

/// The x ranges (box x, end exclusive) of the cells of a T3 row: the left cell 8..107 and the right 109..208, a row
/// with one cell 8..208.
fn t3_cells(two: bool) -> [(i32, i32); 2] {
    if two { [(8, 107), (109, 208)] } else { [(8, 208), (0, 0)] }
}

/// The chips of the MODS cell (Insert #14588 item 5) from box x 51: (box x0, x1, text, colour, fitted).
fn t3_chips(fonts: &[crate::panel::Font; 3], parts: &[(String, u8)]) -> Vec<(i32, i32, String, u8)> {
    let mut x = 51;
    let mut out = Vec::new();
    for (txt, fg) in parts.iter().filter(|p| p.0.trim() != "") {
        let w = crate::panel::text_width(fonts, 0, txt.as_bytes()) + 6;
        out.push((x, x + w, txt.clone(), *fg));
        x += w + 3;
    }
    out
}

/// #85 Insert #14588 item 1 (mock 8 c14581): the gun band as a T3 table at box row 27, one row per 10 rows. Each cell =
/// a raised label plate 41 px wide (label font 0, ink 0x07, no shadow, x + 3, no colon) and a sunken value well to the
/// cell end (value x + 45). The MODS row: a plate x 8..48, then one chip per mod (fitted = sunken, blue text; fits =
/// raised, white text; NONE = the text alone).
fn band_t3(q: &mut Painter, rows: &[Row], bx: i32, by: i32, sh: Option<&Shades>) {
    if rows.is_empty() {
        return;
    }
    let blue = sh.map_or(FIT, |s| s.blue);
    let worse = sh.map_or(WORSE, |s| s.worse);
    let runs = |q: &mut Painter, parts: &[(String, u8)], x: i32, y: i32| {
        let parts: Vec<(String, u8)> = parts.iter().map(|(t, c)| (t.clone(), match *c {
            FIT => blue,
            WORSE => worse,
            c => c,
        })).collect();
        runs(q, &parts, x, y)
    };
    separator(q, bx, by + 28 + band_h(rows.len(), true) - 3);
    for (k, (left, right)) in rows.iter().enumerate() {
        let y = by + 27 + T3_ROW * k as i32;
        let label = |q: &mut Painter, lab: &str, x: i32| {
            q.text(lab.trim_end_matches(':').as_bytes(), x, y + 2, false, EDGE_D, 0, 0);
        };
        if left.0 == "MODS:" {
            well(q, (bx + 8, y, bx + 49, y + T3_CELL_H), true, sh);
            label(q, left.0, bx + 11);
            if left.1.iter().any(|p| p.1 == NONE_C) {
                // Insert #14677 Part B: NONE = a sunken value well x 51..106 (half a cell), text LBL at well x + 3
                // (0xB6 straight on the stone could not be read)
                well(q, (bx + 51, y, bx + 107, y + T3_CELL_H), false, sh);
                let txt: Vec<(String, u8)> = left.1.iter().map(|p| (p.0.clone(), LBL)).collect();
                runs(q, &txt, bx + 54, y + 2);
                continue;
            }
            for (x0, x1, txt, fg) in t3_chips(&q.d.fonts, &left.1) {
                well(q, (bx + x0, y, bx + x1, y + T3_CELL_H), fg != FIT, sh);
                if fg == HOVER {
                    for x in bx + x0..bx + x1 {
                        q.put(x, y, VAL);
                        q.put(x, y + T3_CELL_H - 1, VAL);
                    }
                    for yy in y..y + T3_CELL_H {
                        q.put(bx + x0, yy, VAL);
                        q.put(bx + x1 - 1, yy, VAL);
                    }
                }
                runs(q, &[(txt, if fg == HOVER { VAL } else { fg })], bx + x0 + 3, y + 2);
            }
            continue;
        }
        if left.0.is_empty() && right.is_none() {
            let (x0, x1, tx) = t3_free_row(rows, k);
            well(q, (bx + x0, y, bx + x1, y + T3_CELL_H), false, sh);
            runs(q, &left.1, bx + tx, y + 2);
            continue;
        }
        let cells = t3_cells(right.is_some());
        for (col, cell) in [Some(left), right.as_ref()].into_iter().enumerate() {
            let Some((lab, parts)) = cell else { continue };
            let (x0, x1) = (bx + cells[col].0, bx + cells[col].1);
            well(q, (x0, y, x0 + T3_PLATE, y + T3_CELL_H), true, sh);
            well(q, (x0 + T3_PLATE + 1, y, x1, y + T3_CELL_H), false, sh);
            label(q, lab, x0 + 3);
            runs(q, parts, x0 + T3_VAL, y + 2);
        }
    }
}

/// The right edge of the text of each cell of `rows` (box x), and the edge it may reach: x 106 for a left cell with
/// a right cell, else x 208.
/// A T3 band (`t3`): each label's end against its plate's right edge, each value's end against its well's right
/// edge, the MODS chips' end against x 207.
pub fn band_edges(fonts: &[crate::panel::Font; 3], rows: &[Row], t3: bool) -> Vec<(i32, i32)> {
    let mut out = Vec::new();
    let w = |t: &str| -> i32 { t.bytes().map(|c| if c == b'<' || c == b'%' { crate::glyphs::W } else {
        crate::panel::text_width(fonts, 0, &[c]) }).sum() };
    if t3 {
        for (k, (left, right)) in rows.iter().enumerate() {
            let lab_w = |l: &str| crate::panel::text_width(fonts, 0, l.trim_end_matches(':').as_bytes());
            if left.0 == "MODS:" {
                out.push((11 + lab_w(left.0), 48));
                let chips = t3_chips(fonts, &left.1);
                // NONE: its well x 51..106 (Insert #14677 Part B), text from x 54
                let none: i32 = 54 + left.1.iter().map(|p| w(&p.0)).sum::<i32>();
                out.push((chips.last().map_or(none, |c| c.1 - 1), if chips.is_empty() { 106 } else { 207 }));
                continue;
            }
            if left.0.is_empty() && right.is_none() {
                let (_, x1, tx) = t3_free_row(rows, k);
                out.push((tx + left.1.iter().map(|p| w(&p.0)).sum::<i32>(), x1 - 1));
                continue;
            }
            let cells = t3_cells(right.is_some());
            for (col, cell) in [Some(left), right.as_ref()].into_iter().enumerate() {
                let Some((lab, parts)) = cell else { continue };
                let (x0, x1) = cells[col];
                out.push((x0 + 3 + lab_w(lab), x0 + T3_PLATE - 1));
                out.push((x0 + T3_VAL + parts.iter().map(|p| w(&p.0)).sum::<i32>(), x1 - 1));
            }
        }
        return out;
    }
    for (left, right) in rows {
        for (col, cell) in [Some(left), right.as_ref()].into_iter().enumerate() {
            let Some((lab, parts)) = cell else { continue };
            let x = 10 + 100 * col as i32;
            let lab_end = x + crate::panel::text_width(fonts, 0, lab.as_bytes());
            let end = parts.iter().fold(x + VAL_DX, |cx, (t, _)| cx + w(t));
            out.push((lab_end.max(end), if col == 0 && right.is_some() { 106 } else { 208 }));
        }
    }
    out
}

/// panel.md "The item's voice": the steps of each voice kind (item table byte 3), 7 codes per kind; the code of
/// step 0 is never read.
const STEPS: [[u8; 7]; 7] = [[0; 7], [1, 0, 0, 0, 0, 0, 0], [1, 2, 0, 0, 0, 0, 0], [1, 2, 5, 0, 0, 0, 0], [1, 4, 0, 0, 0, 0, 0],
    [1, 3, 0, 0, 0, 0, 0], [0, 6, 7, 11, 8, 9, 10]];

/// One sample of the item's voice: a member of the archive `INV\<archive>`; `voc` = a VOC member (the cry channel).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoicePart {
    pub archive: &'static str,
    pub member: String,
    pub voc: bool,
}

/// The grade letter of the item's signed count (InvGradeName 0x25BDC, panel.md "The item's voice"): A..F.
pub fn grade_letter(v: i8) -> char {
    match v {
        100.. => 'F',
        76..=99 => 'E',
        51..=75 => 'D',
        26..=50 => 'C',
        11..=25 => 'B',
        _ => 'A',
    }
}

/// InvGradeName 0x25BDC: the voice member name. `code` 2 = C, 3 = L, 4 = U: the prefix replaces `base`; any other
/// code keeps it. Then the grade letter of the signed count and ".8" go at the end of the text.
pub fn inv_grade_name(base: &str, code: u8, v: i8) -> String {
    let mut s = match code {
        2 => "C".to_string(),
        3 => "L".to_string(),
        4 => "U".to_string(),
        _ => base.to_string(),
    };
    s.push(grade_letter(v));
    s.push_str(".8");
    s
}

/// Insert #14610 switch `item_voice` (JA1_ITEM_VOICE, setup SCREENS tab + H card MODS row; default on = 1.13b).
pub fn item_voice_on() -> bool {
    crate::config::on(crate::config::ITEM_VOICE)
}

/// The voice of an item box with switch `item_voice` = `on`: the 1.13b parts (`voice`), or None when off (no part
/// plays; the box, its text and its waits are as with the voice on).
pub fn box_voice(on: bool, i: &Info, item_types: &[u8], b: bool, has: &dyn Fn(&str, &str) -> bool) -> Option<Vec<VoicePart>> {
    if on { voice(i, item_types, b, has) } else { None }
}

/// panel.md "The item's voice": the samples that play in turn for the box of `i` (`b` = the voice flag), in the
/// order of the steps; `has(archive, member)` tells whether the member exists (a missing one plays nothing). None =
/// no name sample: nothing plays and the voice never ends by itself.
pub fn voice(i: &Info, item_types: &[u8], b: bool, has: &dyn Fn(&str, &str) -> bool) -> Option<Vec<VoicePart>> {
    if i.t == 0 {
        return None;
    }
    let t = if i.t == 0x59 && !ja1logic::is_aim_merc(i.profile as i32) { 0x5A } else { i.t };
    let it = |k: usize| item_types.get(t as usize * 12 + k).copied().unwrap_or(0);
    let (kind, class, clip) = (it(3) as usize, it(6), it(5) as i8);
    let (n, v) = (i.count, i.value);
    let name_arc = match t {
        0x6F => "MONEY",
        0..=54 => "1_54",
        55..=81 => "55_81",
        _ => "82_135",
    };
    let mut parts = Vec::new();
    let mut cur = name_arc;
    let push = |parts: &mut Vec<VoicePart>, arc: &'static str, member: String, voc: bool| {
        if has(arc, &member) {
            parts.push(VoicePart { archive: arc, member, voc });
        }
    };
    let and = t == 0x6F && v > 99;
    if t != 0x6F {
        let mut name = t.to_string();
        if class > 1 {
            name += &format!("_{}", if n == 99 { 1 } else { n as i32 });
        }
        name += ".8";
        if !has(name_arc, &name) {
            return None;
        }
        parts.push(VoicePart { archive: name_arc, member: name, voc: false });
    }
    let g = v as i8;
    let mut b = b;
    let mut r = v as i32;
    for s in 1..7 {
        match STEPS.get(kind).map(|row| row[s]).unwrap_or(0) {
            0 | 1 => break,
            2 => {
                if class > 1 && n > 1 {
                    b = false;
                }
                if b && n >= 0 {
                    cur = "EXTRA";
                    push(&mut parts, cur, inv_grade_name("", 2, g), false);
                }
            }
            c @ (3 | 4) => {
                if b && n == 1 {
                    cur = "EXTRA";
                    push(&mut parts, cur, inv_grade_name("", if c == 3 { 3 } else { 4 }, g), false);
                }
            }
            5 => {
                if b {
                    push(&mut parts, cur, format!("b{}.8", if n == 99 { clip as i32 } else { n as i32 }), false);
                }
            }
            c @ (6 | 7 | 8) => {
                let unit = [1000, 100, 10][c as usize - 6];
                let q = r / unit;
                if q > (c == 8) as i32 {
                    push(&mut parts, "MONEY", format!("M{}.8", q * unit), false);
                    r -= q * unit;
                }
            }
            9 => {
                if r > 0 {
                    push(&mut parts, "MONEY", format!("M{}.8", r), false);
                }
            }
            10 => push(&mut parts, "MONEY", "dollars.voc".into(), true),
            11 => {
                if r > 0 && and {
                    push(&mut parts, "MONEY", "and.voc".into(), true);
                }
            }
            _ => {}
        }
    }
    Some(parts)
}

/// ItemInfoBox 0x260C6, for a box with text (Item Info on; a picture item and Item Info off have no mouse step): with the
/// mouse flag `m` the place goes to MouseSavePos2?; a mouse outside the box moves to (237, 102). The answer = the move.
pub fn mouse_open(m: bool, mouse: (i32, i32)) -> Option<(i32, i32)> {
    if m {
        crate::pointer::mouse_save(mouse);
    }
    crate::confirm::open_warp(mouse)
}

/// `mouse_open` for the box of `i`: the retail rule for the retail box; a #85 short box moves the test rectangle and
/// the target (237, 102) with it (the target keeps its place from the box's right and bottom edges).
pub fn mouse_open_for(i: &Info, inv: &InvData, m: bool, mouse: (i32, i32)) -> Option<(i32, i32)> {
    let r = rect(i, inv);
    if r == BOX {
        return mouse_open(m, mouse);
    }
    if m {
        crate::pointer::mouse_save(mouse);
    }
    let (x, y) = mouse;
    let inside = (r.0..r.0 + r.2).contains(&x) && (r.1..r.1 + r.3).contains(&y);
    let (mx, my) = crate::question::MOUSE;
    (!inside).then_some((mx, my - (BOX.1 + BOX.3 - (r.1 + r.3))))
}

/// ItemInfoBox 0x26BB0: at the end the mouse goes back to the saved place when it is less than 10 pixels from `after`,
/// its place after the move, on both axes, and the flag `m` is on. The answer = the place.
pub fn mouse_close(m: bool, after: (i32, i32), now: (i32, i32)) -> Option<(i32, i32)> {
    (m && crate::question::prompt_back(after, now)).then(crate::pointer::mouse_saved)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(t: u8, count: i8, value: i16) -> Info {
        Info { profile: 0, t, count, value, numbers: true, opt_info: true, opt_sub: false, short: false, stats: None, entry: [0; 12] }
    }

    fn names(i: Info, types: &[u8], b: bool) -> Option<Vec<String>> {
        voice(&i, types, b, &|_, m| m != "M31000.8").map(|v| v.into_iter().map(|p| format!("{}\\{}", p.archive, p.member)).collect())
    }

    /// Insert #14610 switch item_voice: on = the 1.13b parts, off = no part (and an empty item plays none either way).
    #[test]
    fn item_voice_switch() {
        let mut types = vec![0u8; 136 * 12];
        types[1 * 12 + 3] = 3;
        types[1 * 12 + 5] = 6;
        let has = |_: &str, _: &str| true;
        let on = box_voice(true, &info(1, 99, 80), &types, true, &has).unwrap();
        assert_eq!(on, voice(&info(1, 99, 80), &types, true, &has).unwrap());
        assert_eq!(on.len(), 3);
        assert!(box_voice(false, &info(1, 99, 80), &types, true, &has).is_none());
        assert!(box_voice(true, &info(0, 1, 30), &types, true, &has).is_none());
    }

    #[test]
    fn voice_steps() {
        let mut types = vec![0u8; 136 * 12];
        types[111 * 12 + 3] = 6;
        types[1 * 12 + 3] = 3;
        types[1 * 12 + 5] = 6;
        types[20 * 12 + 3] = 2;
        types[20 * 12 + 6] = 2;
        types[71 * 12 + 3] = 4;
        let m = |v| names(info(111, 1, v), &types, true).unwrap().join(" ");
        assert_eq!(m(2345), "MONEY\\M2000.8 MONEY\\M300.8 MONEY\\and.voc MONEY\\M40.8 MONEY\\M5.8 MONEY\\dollars.voc");
        assert_eq!(m(15), "MONEY\\M15.8 MONEY\\dollars.voc");
        assert_eq!(m(300), "MONEY\\M300.8 MONEY\\dollars.voc");
        assert_eq!(m(0), "MONEY\\dollars.voc");
        assert_eq!(m(31005), "MONEY\\and.voc MONEY\\M5.8 MONEY\\dollars.voc");
        // a gun: condition grade, then rounds (n = 99: the clip byte); no voice flag: the name only
        assert_eq!(names(info(1, 99, 80), &types, true).unwrap().join(" "), "1_54\\1.8 EXTRA\\CE.8 EXTRA\\b6.8");
        assert_eq!(names(info(1, 3, 10), &types, false).unwrap().join(" "), "1_54\\1.8");
        // a stack of 3 (class 2): the name with _3, and the flag goes off (no condition)
        assert_eq!(names(info(20, 3, 100), &types, true).unwrap().join(" "), "1_54\\20_3.8");
        assert_eq!(names(info(20, 99, 100), &types, true).unwrap().join(" "), "1_54\\20_1.8");
        // kind 4: U + grade only for n = 1
        assert_eq!(names(info(71, 1, 30), &types, true).unwrap().join(" "), "55_81\\71.8 EXTRA\\UC.8");
        assert_eq!(names(info(0, 1, 30), &types, true), None);
        // Ledger row ja1front:13735: without the voice flag kind 4 says the name only, also for n = 1.
        assert_eq!(names(info(71, 1, 30), &types, false).unwrap().join(" "), "55_81\\71.8");
    }

    fn game() -> Option<(String, String)> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe) = (root.join("rom/JA1.gog"), root.join("build/game113b/JA.EXE"));
        (iso.exists() && exe.exists()).then(|| (iso.to_string_lossy().into_owned(), exe.to_string_lossy().into_owned()))
    }

    /// #85 Insert #14300 proof: every word of each short line is a word of the item's INVQUOTE.EDT text, and each line
    /// is 48 characters or less (punctuation . : ; ! ? at a word end does not count as a word).
    #[test]
    fn short_lines_come_from_the_item_text() {
        let _fix = crate::sound::TEST_FIX_MASK.lock().unwrap_or_else(|e| e.into_inner());
        let Some((iso, exe)) = game() else { return };
        for roles in [false, true] {
        let inv = crate::invdraw::inv_data_for(&iso, &exe, roles).unwrap();
        let mut n = 0;
        for t in 1..=255u8 {
            let Some(line) = short_line(t, roles) else { continue };
            n += 1;
            assert!(line.len() <= 48, "item {t}: {} characters", line.len());
            let rec = &inv.quotes[t as usize * 270..t as usize * 270 + 270];
            let desc: String = text_of(rec, 30, 240).iter().map(|&b| match b.wrapping_sub(1) { 0x1F => ' ', c => (c as char).to_ascii_uppercase() }).collect();
            let words: Vec<&str> = desc.split([' ', ',']).map(|w| w.trim_matches(['.', ':', ';', '!', '?'])).collect();
            for w in line.split([' ', ',']).filter(|w| !w.is_empty()) {
                assert!(words.contains(&w.trim_matches(['.', ':', ';', '!', '?'])), "item {t}: word {w} not in its text");
            }
        }
        assert!(n >= 80, "{n} short lines");
        }
        assert_eq!(short_line(111, false), None, "FULL keeps the full text");
        assert_eq!(short_line(2, false), Some("SEMI-AUTOMATIC PISTOL, SIX BULLET CLIP"));
    }

    /// Insert #16326 part 1: our item texts and short lines share no 8 words in a row with INVQUOTE.EDT (read from rom/).
    #[test]
    fn item_texts_are_our_own_words() {
        let _fix = crate::sound::TEST_FIX_MASK.lock().unwrap_or_else(|e| e.into_inner());
        let Some((iso, exe)) = game() else { return };
        let inv = crate::invdraw::inv_data_for(&iso, &exe, false).unwrap();
        let words = |s: &str| s.to_lowercase().split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect::<Vec<_>>();
        let mut retail = std::collections::HashSet::new();
        for t in 0..ja1logic::perks::RETAIL_ITEM_TYPES {
            let rec = &inv.quotes[t * 270..t * 270 + 270];
            let text: String = text_of(rec, 30, 240).iter().map(|&b| if b == b' ' { ' ' } else { b.wrapping_sub(1) as char }).collect();
            retail.extend(words(&text).windows(8).map(|w| w.join(" ")));
        }
        assert!(retail.len() > 1000, "{} runs", retail.len());
        let own = crate::invdraw::ROLE_TEXTS.iter().chain(&crate::invdraw::GUN_TEXTS).chain(&crate::invdraw::MOD_TEXTS).chain([&crate::invdraw::TIGHT_TEXT]).map(|x| x.1)
            .chain([crate::invdraw::UZI_TEXT]).chain(crate::invdraw::BALL_QUOTES.map(|x| x.1))
            .chain(ITEM_LINES.lines().flat_map(|l| l.split('\t')));
        let bad: Vec<String> = own.flat_map(|t| words(t).windows(8).map(|w| w.join(" ")).find(|w| retail.contains(w))).collect();
        assert!(bad.is_empty(), "{} texts: {bad:#?}", bad.len());
    }

    /// #85: the short box is 50 rows at y 52..101, its top 28 rows are the retail box's, the line sits at row 30,
    /// nothing outside it changes; an item with no short line gets the retail box.
    #[test]
    fn short_box_place() {
        let Some((iso, exe)) = game() else { return };
        let _g = crate::sound::SCREEN_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (c, d, inv) = (crate::common(&iso).unwrap(), crate::panel::panel_data(&iso, &exe).unwrap(), crate::invdraw::inv_data(&iso, &exe).unwrap());
        let shot = |i: Info| {
            let mut img = vec![0u8; 64000];
            let mut table0 = c.remap[0];
            let mut p = Painter { d: &d, buf: &mut img, table0: &mut table0, table29: crate::panel::table29(&c) };
            assert_eq!(draw(&mut p, &inv, i), Shown::Box);
            img
        };
        let colt = info(2, 6, 92);
        let (retail, short) = (shot(colt), shot(Info { short: true, ..colt }));
        assert_eq!(rect(&Info { short: true, ..colt }, &inv), (52, 52, 216, 50));
        let at = |b: &[u8], x: i32, y: i32| b[(y * PW + x) as usize];
        for y in 0..200 {
            for x in 0..320 {
                let inside = (52..268).contains(&x) && (52..102).contains(&y);
                assert!(inside || at(&short, x, y) == 0, "pixel outside the short box at {x},{y}");
                if inside && y < 52 + 28 {
                    assert_eq!(at(&short, x, y), at(&retail, x, y - 15), "top rows at {x},{y}");
                }
                if inside && y >= 102 - 10 {
                    assert_eq!(at(&short, x, y), at(&retail, x, y + 15), "bottom frame at {x},{y}");
                }
            }
        }
        // the line: text colour 0x28 in rows 82..89, none below row 90
        let ink = |y0: i32, y1: i32| (y0..y1).flat_map(|y| (62..260).map(move |x| (x, y))).filter(|&(x, y)| at(&short, x, y) == 0x28).count();
        assert!(ink(52 + 29, 52 + 38) > 100 && ink(52 + 38, 102) == 0);
        // no row (112) or the switch off: the retail box
        for i in [Info { short: true, ..info(112, 1, 100) }, info(111, 1, 100), info(0x5D, 1, 100)] {
            assert_eq!(rect(&i, &inv), BOX);
        }
        // Insert #14742: a FULL item (rock) takes the short box with its full text in the line place
        let (rock_r, rock_s) = (shot(info(0x5D, 1, 100)), shot(Info { short: true, ..info(0x5D, 1, 100) }));
        assert_eq!(rect(&Info { short: true, ..info(0x5D, 1, 100) }, &inv), (52, 52, 216, 50));
        let ink_of = |b: &[u8], y0: i32, y1: i32| (y0..y1).flat_map(|y| (62..260).map(move |x| (x, y))).filter(|&(x, y)| at(b, x, y) == 0x28).count();
        assert!(ink_of(&rock_s, 52 + 29, 52 + 38) > 20 && ink_of(&rock_s, 52 + 38, 102) == 0);
        // the same text row as the tall box, 15 rows higher
        for y in 52 + 29..52 + 38 {
            for x in 62..260 {
                assert_eq!(at(&rock_s, x, y) == 0x28, at(&rock_r, x, y - 15) == 0x28, "rock text at {x},{y}");
            }
        }
    }

    /// Insert #14742 step 2: every FULL row of item_lines.tsv wraps to exactly 1 line at 194 (a failure = fix the tsv
    /// row, not the guard), so each FULL item takes the short box.
    #[test]
    fn full_rows_fit_one_line() {
        let _fix = crate::sound::TEST_FIX_MASK.lock().unwrap_or_else(|e| e.into_inner());
        let Some((iso, exe)) = game() else { return };
        let inv = crate::invdraw::inv_data(&iso, &exe).unwrap();
        let full: Vec<u8> = ITEM_LINES.lines().filter(|l| l.contains("\tFULL")).filter_map(|l| l.split('\t').next()?.parse().ok()).collect();
        assert_eq!(full.len(), 15, "{full:?}");
        for t in full {
            let i = Info { short: true, ..info(t, 1, 100) };
            let n = crate::msgbox::lines_wrap_enc(&crate::panel::W0, &box_text(&i, &inv), 194, true).0.len();
            assert_eq!(n, 1, "item {t} wraps to {n} lines");
            assert_eq!(short_row(&i, &inv), Some(ShortRow::Full), "item {t}");
            assert_eq!(short_row(&info(t, 1, 100), &inv), None, "item {t} switch off");
        }
        // the guard: the longest amount (i16::MAX) still fits
        assert_eq!(short_row(&Info { short: true, ..info(111, 1, i16::MAX) }, &inv), Some(ShortRow::Full));
        // step 3: rock with short + stats on = the H of a short-line item with the same band; short off = retail + band
        let st = Some(Stats::default());
        let rock = Info { stats: st, ..info(0x5D, 1, 100) };
        let n = band_rows(&inv, 0x5D, 100, &Stats::default()).len();
        let band = band_h(n, is_t3(0x5D));
        assert!(n > 0, "rock has band rows");
        assert_eq!(rect(&Info { short: true, ..rock }, &inv).3, 50 + band);
        assert_eq!(rect(&rock, &inv).3, 80 + band);
        let twin = (1..=135u8).find(|&t| short_line(t, false).is_some() && is_t3(t) == is_t3(0x5D) && band_rows(&inv, t, 100, &Stats::default()).len() == n)
            .expect("a short-line item with the rock's band rows");
        assert_eq!(rect(&Info { short: true, ..rock }, &inv), rect(&Info { short: true, stats: st, ..info(twin, 1, 100) }, &inv));
    }

    /// #85: the mouse step of the short box tests its own rectangle and moves to (237, 87); the retail box as before.
    #[test]
    fn short_box_mouse() {
        let _fix = crate::sound::TEST_FIX_MASK.lock().unwrap_or_else(|e| e.into_inner());
        let Some((iso, exe)) = game() else { return };
        let inv = crate::invdraw::inv_data(&iso, &exe).unwrap();
        let colt = Info { short: true, ..info(2, 6, 92) };
        assert_eq!(mouse_open_for(&colt, &inv, false, (100, 45)), Some((237, 87)));
        assert_eq!(mouse_open_for(&colt, &inv, false, (100, 60)), None);
        assert_eq!(mouse_open_for(&colt, &inv, false, (100, 101)), None);
        assert_eq!(mouse_open_for(&colt, &inv, false, (100, 102)), Some((237, 87)));
        assert_eq!(mouse_open_for(&info(2, 6, 92), &inv, false, (100, 45)), None);
        assert_eq!(mouse_open_for(&info(2, 6, 92), &inv, false, (10, 45)), Some(crate::question::MOUSE));
    }

    /// The band's words as one text per row: "LABEL value value | LABEL value".
    fn row_text(r: &Row) -> String {
        let cell = |c: &Cell| format!("{} {}", c.0, c.1.iter().map(|p| p.0.as_str()).collect::<String>()).trim().to_string();
        match &r.1 {
            Some(c) => format!("{} | {}", cell(&r.0), cell(c)),
            None => cell(&r.0),
        }
    }

    /// Mod ammo_types (Insert #16361 part 4): the box of a gun tells the rounds in it and the box of a stack each type in
    /// loading order, with and without `item_stats`; the effect text has the numbers of the rule; MODS stays the last row;
    /// each text fits its cell; the tallest box fits the screen. Switch off: the box of before, pixel by pixel.
    #[test]
    fn the_card_tells_the_round() {
        crate::sidesave::run_alone("iteminfo::tests::the_card_tells_the_round", || {
            let Some((iso, exe)) = game() else { return };
            let (d, inv) = (crate::panel::panel_data(&iso, &exe).unwrap(), crate::invdraw::inv_data_for(&iso, &exe, true).unwrap());
            let on = |b: bool| ja1logic::fanfix::extra_set(if b { 1 << (ammo::AMMO_TYPES - 1) } else { 0 });
            let shot = |i: Info| {
                let (mut img, mut t0) = (vec![0u8; 64000], [0u8; 256]);
                draw(&mut Painter { d: &d, buf: &mut img, table0: &mut t0, table29: &[0; 256] }, &inv, i);
                (rect(&i, &inv), img)
            };
            let gun = |t: u8, n: i8, k: u8| { let mut e = [t, n as u8, 92, 0, 0, 0, 0, 0, 0, 0, 0, 0]; e[9] = if k == 0 { 0 } else { ammo::IN_GUN + k }; e };
            let mixed = [0x38, 5, ammo::AP, 0, 0, 0, 0, 0, 100, ammo::HP, ammo::AP, ammo::HP];
            let st = Some(Stats { merc: Some(Merc { ap: 25, mrk: 99, agi: 99, dex: 99, hp: 99, energy: 50, mech: 0 }), ..Default::default() });
            let text = |i: Info| rows_of(&i, &inv).iter().map(row_text).collect::<Vec<_>>();
            on(true);
            let ap = "EFFECT: 10% LESS DAMAGE, ARMOR STOPS HALF";
            let hp = "EFFECT: 30% MORE DAMAGE, ARMOR STOPS DOUBLE";
            assert_eq!([ammo::damage_percent(ammo::AP), ammo::damage_percent(ammo::HP), ammo::absorbed(ammo::AP, 20), ammo::absorbed(ammo::HP, 20)], [90, 130, 10, 40]);
            assert_eq!(text(Info { entry: gun(3, 9, ammo::AP), ..info(3, 9, 92) }), ["LOADED: ARMOR PIERCING", ap]);
            assert_eq!(text(Info { entry: gun(3, -9, ammo::HP), ..info(3, -9, 92) }), ["LOADED: HOLLOW POINT", hp], "a jammed gun");
            assert_eq!(text(Info { entry: gun(3, 9, 0), ..info(3, 9, 92) }), ["LOADED: NORMAL"]);
            assert!(text(Info { entry: gun(3, 0, ammo::AP), ..info(3, 0, 92) }).is_empty(), "an empty gun");
            assert_eq!(text(Info { entry: mixed, ..info(0x38, 5, 100) }),
                       ["TYPE: HOLLOW POINT  2 BOXES  LOADS NEXT", hp, "TYPE: ARMOR PIERCING  2 BOXES", ap, "TYPE: NORMAL  1 BOX"]);
            assert_eq!(text(Info { entry: [0x38, 1, ammo::AP, 0, 0, 0, 0, 0, 0, 0, 0, 0], ..info(0x38, 1, 100) }), ["TYPE: ARMOR PIERCING", ap]);
            let full = text(Info { stats: st, entry: gun(3, 9, ammo::AP), ..info(3, 9, 92) });
            assert!(full.last().unwrap().starts_with("MODS:") && full[full.len() - 3..][..2] == ["LOADED: ARMOR PIERCING", ap], "{full:?}");
            assert!(text(Info { stats: st, entry: mixed, ..info(0x38, 5, 100) }).last().unwrap().contains("9MM"));
            for t in (0x36..=0x39).chain(0x3B..=0x3D) {
                let line = plain_line(t).unwrap();
                assert!(!["HOLLOW", "SILVER", "LEAD", "ARMOR"].iter().any(|w| line.contains(w)), "{line}");
                let i = Info { entry: [t, 1, 100, 0, 0, 0, 0, 0, 0, 0, 0, 0], ..info(t, 1, 100) };
                assert!(short_row(&i, &inv) == Some(ShortRow::Line(line)) && short_row(&Info { entry: [0; 12], ..i }, &inv).is_none());
            }
            let mut tall = 0;
            for t in (1..=14).chain(0x36..=0x39).chain(0x3B..=0x3D).chain((ja1logic::guns::UZI_TYPE..=ja1logic::guns::KIT_ROW).filter(|&t| ja1logic::guns::row(t).is_some())) {
                let mut e = if ammo::is_box(t) { mixed } else { gun(ja1logic::guns::row(t).map_or(t, |g| g.base), 5, ammo::HP) };
                if ammo::is_box(t) { e[0] = t }
                for stats in [None, st] {
                    let i = Info { stats, entry: e, ..info(t, 5, 100) };
                    let rows = rows_of(&i, &inv);
                    for (end, lim) in band_edges(&d.fonts, &rows, true) {
                        assert!(end <= lim, "item {t}: text to x {end}, edge {lim}");
                    }
                    let ((_, y, _, h), _) = shot(i);
                    assert!(y >= 0 && y + h <= 200, "item {t}: box {y} + {h}");
                    tall = tall.max(h);
                }
            }
            assert!(tall > 163, "{tall}: no box is too tall for the retail place");
            on(false);
            for stats in [None, st] {
                assert!(shot(Info { stats, entry: mixed, ..info(0x38, 5, 100) }) == shot(Info { stats, ..info(0x38, 5, 100) }));
                assert!(shot(Info { stats, entry: gun(3, 9, ammo::AP), ..info(3, 9, 92) }) == shot(Info { stats, ..info(3, 9, 92) }));
            }
        });
    }

    /// #85 Insert #14300 proof: the band numbers from the real JA.EXE tables (issue #85 "Where each number comes from").
    #[test]
    fn band_numbers() {
        let _fix = crate::sound::TEST_FIX_MASK.lock().unwrap_or_else(|e| e.into_inner()); // the weapon mods stay off here
        let Some((iso, exe)) = game() else { return };
        let inv = crate::invdraw::inv_data(&iso, &exe).unwrap();
        let rows = |t: u8, cond: i32, att: (u8, u8)| -> Vec<String> {
            band_rows(&inv, t, cond, &Stats { merc: None, att, ..Default::default() }).iter().map(row_text).collect()
        };
        let colt = rows(2, 92, (0, 0));
        assert_eq!(colt[0], "DAMAGE: 16-27 | AT RANGE: 5-16");
        assert_eq!(colt[1], "RANGE: 11 TILES");
        assert_eq!(colt[2], "NOISE: 11 TILES | JAM/BREAK: 1% / 0%");
        assert_eq!(colt[3], "AMMO: .45");
        assert_eq!(colt[4], "MODS: SILENCER STEEL");
        let sil = band_rows(&inv, 2, 92, &Stats { merc: None, att: (SILENCER, 95), ..Default::default() });
        assert_eq!(row_text(&sil[2]), "NOISE: 2 TILES | JAM/BREAK: 1% / 0%");
        assert_eq!(row_text(&sil[4]), "MODS: SILENCER STEEL");
        // item 4: blue = what the fitted attachment changes (NOISE number, the fitted chip); others white
        assert_eq!(((sil[2].0).1[0].1, (sil[4].0).1[0].1, (sil[4].0).1[2].1), (FIT, FIT, VAL));
        assert_eq!(((band_rows(&inv, 2, 92, &Stats { merc: None, att: (0, 0), ..Default::default() })[2].0).1[0].1), VAL);
        assert_eq!(rows(1, 80, (0, 0))[4], "MODS: NONE");
        // JAM/BREAK yellow at 10% and up (Colt 40: 36% / 11%), white under it
        let c40 = band_rows(&inv, 2, 40, &Stats { merc: None, att: (0, 0), ..Default::default() });
        assert_eq!(row_text(&c40[2]), "NOISE: 11 TILES | JAM/BREAK: 36% / 11%");
        let jb = &c40[2].1.as_ref().unwrap().1;
        assert_eq!((jb[0].1, jb[2].1), (ON, ON));
        let jb92 = &band_rows(&inv, 2, 92, &Stats { merc: None, att: (0, 0), ..Default::default() })[2].1.clone().unwrap().1;
        assert_eq!((jb92[0].1, jb92[2].1), (VAL, VAL));
        assert_eq!(rows(0x2D, 70, (0, 0))[0], "STOPS: 10 A HIT | FULL ON: 70% HITS");
        assert_eq!(rows(SILENCER, 95, (0, 0))[0], "FITS: .45 9MM MOD .45 MOD 9MM MOD .357");
        // thrown + placed (combat.md Blast tile / Effect hit / Gas start; reach soldier_update.md step 7)
        let gm = Stats { merc: Some(Merc { ap: 16, mrk: 69, agi: 79, dex: 76, hp: 60, energy: 100, mech: 0 }), ..Default::default() };
        let mrows = |t: u8| -> Vec<String> { band_rows(&inv, t, 90, &gm).iter().map(row_text).collect() };
        assert_eq!((dud_pct(88), dud_pct(40), dud_pct(9), dud_pct(100)), (2, 36, 100, 0), "issue #85 dud numbers");
        assert_eq!(mrows(0x1C), ["THROW: 8 TILES | DUD: 1%", "DAMAGE: 25-50 | BLAST: 2 TILES", "20% LESS FOR EACH TILE OUT"]);
        assert_eq!(band_rows(&inv, 0x1C, 90, &Stats { merc: Some(Merc { hp: 30, energy: 50, ..gm.merc.unwrap() }), att: (0, 0), ..Default::default() })
                       .iter().map(row_text).next().unwrap(), "THROW: 5 TILES | DUD: 1%");
        assert_eq!(mrows(0x16)[1..3], ["BREATH: 20-30 LOST | BLAST: 2 TILES", "CLOUD: 3 TILES | TURNS: 1-2 WATER 3"]);
        assert_eq!(mrows(0x17)[..3], ["PLACE: NEXT TILE | AP: 6", "BREATH: 20-30 LOST | BLAST: 4 TILES", "CLOUD: 5 TILES | TURNS: 3-4 WATER 5"]);
        assert_eq!(mrows(0x18)[1..3], ["BREATH: 50-70 LOST | BLAST: 3 TILES", "DAMAGE: 1"]);
        assert_eq!(mrows(0x1B)[1..3], ["DAMAGE: 15-30 | BLAST: 4 TILES", "BREATH: 40-60 LOST"]);
        assert_eq!(mrows(0x1F)[1], "DAMAGE: 50-100 | BLAST: 4 TILES");
        assert_eq!(rows(0x1C, 90, (0, 0))[0], "THROW: 8 TILES | DUD: 1%", "no merc: the item range");
        assert_eq!(rows(0x11, 90, (0, 0)), ["BURY: NEXT TILE | AP: 10", "DAMAGE: 25-50 | BLAST: 2 TILES", "20% LESS FOR EACH TILE OUT"]);
        assert_eq!(rows(0x11, 9, (0, 0))[3], "UNDER 10% COND: NOT ARMED");
        assert_eq!(rows(0x11, 10, (0, 0)).len(), 3, "a mine of condition 10 is armed");
        assert_eq!(mrows(0x5D), ["THROW: 8 TILES", "DAMAGE: 1-4 ON A HIT | BLAST: NONE"]);
        // #85 c14444: a thrown smoke item vanishes in 1.13b (no cloud, no damage)
        assert_eq!(mrows(0x14), ["THROW: 8 TILES", "CLOUD: NONE | DAMAGE: NONE"]);
        assert_eq!(rows(0x15, 90, (0, 0))[1], "CLOUD: NONE | DAMAGE: NONE");
        // AP/SHOT for a merc = the library's Shot AP steps: Grunty-like numbers (AP 16, MRK 69): 1 + (200*16/(84*speed/2)+1)/2
        let m = Merc { ap: 16, mrk: 69, agi: 79, dex: 76, hp: 60, energy: 100, mech: 0 };
        let r = band_rows(&inv, 2, 92, &Stats { merc: Some(m), att: (0, 0), ..Default::default() });
        let speed = inv.weapons[2 * 6 + 3] as i32;
        let want = (1 + (200 * 16 / ((69 / 2 + 50) * speed / 2) + 1) / 2).min(16);
        assert_eq!(row_text(&r[1]), format!("RANGE: 11 TILES | AP(FIRST): {want} ({})", want + inv.weapons[2 * 6 + 2] as i32));
    }

    /// Insert #14588 item 3: the c14573 table (condition: jam % / break %), and "<1%" for a chance under half a percent.
    #[test]
    fn effect_note_lines() {
        // Insert #15143 part 3 + #15153 / #15155 / #15162 / #15164: the approved lines, one row per part
        let t = |t: u8, c: i32| effect_notes_with(t, c, false, false).into_iter().map(|x| x.0).collect::<Vec<_>>();
        assert_eq!(t(0x27, 100), ["SEES 1 TILE FARTHER", "SHOTS: DISTANCE COUNTS 10% LESS"]);
        assert_eq!(t(0x28, 100), ["CUTS GAS BY ITS COND %", "BREATH COMES BACK IN GAS"]);
        assert_eq!(t(0x2B, 100), ["HEARS 5 TILES FARTHER", "1 LESS PER 20% COND LOST"]);
        assert_eq!(t(0x47, 100), ["ENEMY SIGHT -30%", "NOT IN WATER", "3 DAYS"]);
        assert_eq!(t(0x49, 100), ["ANY MERC CAN BANDAGE", "MED AND DEX SET THE SPEED"]);
        assert_eq!(t(0x4A, 100), ["HEALS 50% FASTER", "HALF THE SUPPLIES", "DOCTORS COUNT IT DOUBLE"]);
        assert_eq!(t(0x4B, 100), ["MEC AND DEX SET THE SPEED", "FIXES OTHER HAND AND POCKETS"]);
        assert_eq!(t(0x4C, 100), ["OPENS IF MEC, DEX AND WIS", "BEAT THE LOCK: NO ROLL"]);
        assert_eq!(t(0x4D, 100), ["WALK WITH IT IN HAND:", "COND % CHANCE TO FIND MINES", "2 TILES AHEAD"]);
        assert_eq!(t(0x76, 100), ["FORCE 50% MORE", "BREATH AND HEALTH SET THE FORCE", "CAN BREAK"]);
        assert_eq!(t(0x41, 100), ["5 AP: 20% OF LOST BREATH BACK", "5 DRINKS", "REFILLS OVERNIGHT"]);
        assert_eq!(t(0x4F, 100), ["5 AP: 20% OF LOST BREATH BACK", "5 DRINKS", "NO REFILL"]);
        assert_eq!(t(0x0F, 100), ["SNAKE IN DEEP WATER:", "80% MORE CHANCE TO LIVE", "IN A POCKET: DEX SETS THE DRAW"]);
        assert_eq!(t(0x10, 100), t(0x0F, 100));
        assert!(t(0x0E, 100).is_empty() && t(0x11, 100).is_empty());
        // no line: the radio (0x2A: no hearing bonus), the camera (0x46), the locator strobe (0x44: a map feature)
        assert!(t(0x2A, 100).is_empty() && t(0x46, 100).is_empty() && t(0x44, 100).is_empty());
        // drinks left (inventory.md "Drink"): cond 100 / 21 / 20 / 2 / 1
        assert_eq!([100, 21, 20, 2, 1].map(|c| drinks_left(0x41, c)), [5, 1, 1, 0, 0]);
        assert_eq!([100, 21, 20, 2, 1].map(|c| drinks_left(0x4F, c)), [5, 1, 1, 1, 0]);
        assert_eq!(effect_notes_with(0x41, 1, false, false)[1], ("EMPTY".to_string(), true));
        assert_eq!(effect_notes_with(0x4F, 20, false, false)[1], ("1 DRINK".to_string(), false));
        // fan fixes: F43 -> goggles + gas mask, F75 -> goggles + ear; red under 10% now
        let fix = |t: u8, c: i32, a: bool, b: bool| effect_notes_with(t, c, a, b).last().cloned().unwrap();
        let row = |w: bool| ("UNDER 10% COND: NO EFFECT".to_string(), w);
        assert_eq!([fix(0x27, 50, true, false), fix(0x27, 50, false, true), fix(0x28, 9, true, false), fix(0x2B, 50, false, true)],
                   [row(false), row(false), row(true), row(false)]);
        assert_eq!(effect_notes_with(0x28, 50, false, true).len(), 2);
        assert_eq!(effect_notes_with(0x2B, 50, true, false).len(), 2);
        assert_eq!(effect_notes_with(0x49, 5, true, true).len(), 2);
        // the band holds them as note rows (label colour, full width)
        let Some((iso, exe)) = game() else { return };
        let (d, inv) = (crate::panel::panel_data(&iso, &exe).unwrap(), crate::invdraw::inv_data(&iso, &exe).unwrap());
        for it in [0x27u8, 0x28, 0x2B, 0x41, 0x47, 0x49, 0x4A, 0x4B, 0x4C, 0x4D, 0x4F, 0x76] {
            let rows = band_rows(&inv, it, 100, &Stats::default());
            assert_eq!(rows.iter().map(row_text).collect::<Vec<_>>(), t(it, 100), "item {it:#x}");
            let mut long = effect_notes_with(it, 5, true, true);
            long.truncate(5);
            let rows: Vec<Row> = long.into_iter().map(|(x, _)| (("", vec![(x, LBL)]), None)).collect();
            for (end, lim) in band_edges(&d.fonts, &rows, is_t3(it)) {
                assert!(end <= lim, "item {it:#x} with the fix row: x {end}, edge {lim}");
            }
        }
        // the knives: the 2 knife rows, then the 3 snake rows
        for it in [0x0Fu8, 0x10] {
            let rows = band_rows(&inv, it, 100, &Stats::default());
            let txt: Vec<String> = rows.iter().map(row_text).collect();
            assert_eq!(txt.len(), 5, "item {it:#x}: {txt:?}");
            assert_eq!(txt[2..], t(it, 100)[..], "item {it:#x}");
            for (end, lim) in band_edges(&d.fonts, &rows, is_t3(it)) {
                assert!(end <= lim, "item {it:#x}: x {end}, edge {lim}");
            }
        }
    }

    #[test]
    fn jam_break_table() {
        let t = |c: i32| { let (j, b) = jam_break(c, true); (pct_text(j), pct_text(b)) };
        let s = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!([t(100), t(92), t(80), t(60), t(40), t(20)],
                   [s("0%", "0%"), s("1%", "0%"), s("4%", "0%"), s("16%", "0%"), s("36%", "11%"), s("56%", "36%")]);
        assert_eq!(pct_text((1, 5000)), "<1%");
        assert_eq!(pct_text((0, 80)), "0%");
        assert_eq!(jam_break(40, false).1, (0, 80), "an item that cannot break");
        assert_eq!(jam_break(16, true).1 .0 > 0, true);
        assert_eq!(jam_break(15, true).1, (0, 80), "c <= 15: no break");
    }

    /// #85: no band text runs past its column, and every character of the band has a glyph in font 0.
    #[test]
    fn band_fits() {
        let _fix = crate::sound::TEST_FIX_MASK.lock().unwrap_or_else(|e| e.into_inner());
        let Some((iso, exe)) = game() else { return };
        for roles in [false, true] {
        let (d, inv) = (crate::panel::panel_data(&iso, &exe).unwrap(), crate::invdraw::inv_data_for(&iso, &exe, roles).unwrap());
        let m = Merc { ap: 25, mrk: 99, agi: 99, dex: 99, hp: 99, energy: 50, mech: 0 };
        let mut n = 0;
        for t in 1..=135u8 {
            for att in [(0, 0), (SILENCER, 100), (SCOPE, 100)] {
                let rows = band_rows(&inv, t, 100, &Stats { merc: Some(m), att, ..Default::default() });
                n += rows.len();
                assert!(rows.len() <= 6, "item {t}: {} rows", rows.len());
                for (end, lim) in band_edges(&d.fonts, &rows, is_t3(t)) {
                    assert!(end <= lim, "item {t}: text to x {end}, edge {lim}");
                }
                for r in &rows {
                    for ch in row_text(r).bytes().filter(|&b| b != b' ' && b != b'|') {
                        // font 0 draws no '+' or '>' (a blank glyph): only these characters (Insert #14588: also the AP(FIRST) parens)
                        assert!(ch.is_ascii_uppercase() || ch.is_ascii_digit() || b".,:%-/()".contains(&ch), "item {t}: {}", ch as char);
                        assert!(crate::panel::text_width(&d.fonts, 0, &[ch]) > 0, "item {t}: no glyph for {}", ch as char);
                    }
                }
            }
        }
        assert!(n > 60, "{n} rows");
        }
    }

    /// Insert #16347: with the numbers flag 0 (a type of the store list, an A.I.M. kit item) the box does not depend on the
    /// condition: rows, height and pixels are the same for value 20 and 100, and no cell or note names a condition. With
    /// flag 1 the Colt keeps its real JAM/BREAK.
    #[test]
    fn unknown_condition_shows_no_condition() {
        let _fix = crate::sound::TEST_FIX_MASK.lock().unwrap_or_else(|e| e.into_inner());
        let Some((iso, exe)) = game() else { return };
        for roles in [false, true] {
            let (d, inv) = (crate::panel::panel_data(&iso, &exe).unwrap(), crate::invdraw::inv_data_for(&iso, &exe, roles).unwrap());
            let st = Stats { merc: Some(Merc { ap: 25, mrk: 60, agi: 60, dex: 60, hp: 80, energy: 90, mech: 40 }), ..Default::default() };
            let shot = |i: Info| {
                let (mut img, mut t0) = (vec![0u8; 64000], [0u8; 256]);
                let mut p = Painter { d: &d, buf: &mut img, table0: &mut t0, table29: &[0; 256] };
                let shown = draw(&mut p, &inv, i);
                (shown, rect(&i, &inv), img)
            };
            let mut fewer = 0;
            for t in (1..=135u8).chain(ja1logic::guns::UZI_TYPE..=ja1logic::guns::KIT_ROW) {
                for steel in [false, true] {
                    let i = |numbers: bool, value: i16| Info { numbers, stats: Some(Stats { steel, ..st }), ..info(t, 1, value) };
                    // (0x6F money: the value is the amount in its text, as in 1.13b)
                    assert!(t == 0x6F || shot(i(false, 20)) == shot(i(false, 100)), "item {t}: the box with flag 0 depends on the value");
                    let text = |i: Info| band_rows(&inv, t, known_cond(&i), &i.stats.unwrap()).iter().map(row_text).collect::<Vec<_>>().join("\n");
                    let (no, yes) = (text(i(false, 20)), text(i(true, 20)));
                    for w in ["BREAK:", "FULL ON:", "DUD:", "DRINK", "EMPTY", "10% COND", "AT 20% COND"] {
                        assert!(!no.contains(w), "item {t}: {no}");
                    }
                    fewer += (no != yes) as i32;
                    // all that stays stands in the full band too
                    for part in no.lines().flat_map(|l| l.split(" | ")) {
                        assert!(yes.contains(part), "item {t}: {part}");
                    }
                }
            }
            assert!(fewer > 60, "{fewer}");
            let colt = |i: Info| band_rows(&inv, 2, known_cond(&i), &st).iter().map(row_text).collect::<Vec<_>>();
            assert_eq!(colt(info(2, 6, 92))[2], "NOISE: 11 TILES | JAM/BREAK: 1% / 0%");
            assert_eq!(colt(Info { numbers: false, ..info(2, 99, 20) })[2], "NOISE: 11 TILES");
        }
    }

    /// Insert #16242 part 1: the cards of the changed guns with gun_roles on say the numbers of ja1logic guns::ROLES; the
    /// revolvers have a NEVER JAMS row; the full text fits 240 bytes and takes no more lines than the longest retail gun
    /// text; off = the retail card; every other gun has the same card on and off.
    #[test]
    fn gun_role_cards() {
        let _fix = crate::sound::TEST_FIX_MASK.lock().unwrap_or_else(|e| e.into_inner());
        let Some((iso, exe)) = game() else { return };
        let (off, on) = (crate::invdraw::inv_data_for(&iso, &exe, false).unwrap(), crate::invdraw::inv_data_for(&iso, &exe, true).unwrap());
        let m = Merc { ap: 25, mrk: 80, agi: 80, dex: 80, hp: 80, energy: 100, mech: 0 };
        let st = Stats { merc: Some(m), ..Default::default() };
        let text = |inv: &InvData, t: u8| band_rows(inv, t, 60, &st).iter().map(row_text).collect::<Vec<_>>().join("\n");
        let lines = |inv: &InvData, t: u8| crate::msgbox::lines_wrap_enc(&crate::panel::W0, &box_text(&info(t, 1, 60), inv), 194, true).0.len();
        let most = (1..=14).map(|t| lines(&off, t)).max().unwrap();
        for t in 1..=14u8 {
            let (a, b) = (text(&off, t), text(&on, t));
            let role = ja1logic::guns::ROLES.iter().find(|r| r.item == t);
            let sure = ja1logic::guns::never_jams(t);
            assert!(!a.contains("NEVER JAMS") && a.contains("JAM/BREAK:"), "item {t} off: {a}");
            assert_eq!((b.contains("NEVER JAMS"), b.contains("JAM/BREAK:")), (sure, !sure), "item {t}: {b}");
            if let Some(r) = role {
                let d = r.damage as i32;
                assert!(b.contains(&format!("{}-{}", d * 75 / 100, d * 125 / 100)), "item {t} damage: {b}");
                assert!(b.contains(&format!("RANGE: {} TILES", r.range)) || b.contains(&format!("RANGE:{} TILES", r.range)), "item {t} range: {b}");
            }
            let shot = ja1logic::guns::pellets(t);
            assert!(!a.contains("PELLETS:") && b.contains("PELLETS:") == shot.is_some(), "item {t} pellets: {b}");
            if let Some((n, deg)) = shot {
                let flat = b.replace(": ", ":");
                assert!(flat.contains(&format!("PELLETS:{n} A SHOT")) && flat.contains(&format!("SPREAD:{deg} DEGREES")), "item {t}: {b}");
            }
            let changed = role.is_some() || sure;
            assert_eq!(a != b, changed, "item {t}: {a} / {b}");
            assert_eq!(box_text(&info(t, 1, 60), &off) != box_text(&info(t, 1, 60), &on), changed, "item {t} text");
            assert_eq!(short_line(t, true) != short_line(t, false), changed, "item {t} short line");
            assert!(lines(&on, t) <= most, "item {t}: {} lines, retail {most}", lines(&on, t));
        }
        assert!(crate::invdraw::ROLE_TEXTS.iter().chain([&crate::invdraw::TIGHT_TEXT]).all(|(_, x)| x.len() < 240));
    }

    /// Insert #16242 part 3: the Uzi's card (type 139) has its own damage, range, name and text, the Beretta's noise and
    /// attachments and no STEEL; item 139 exists behind the balls only, and the Beretta keeps its card.
    #[test]
    fn uzi_card() {
        let _fix = crate::sound::TEST_FIX_MASK.lock().unwrap_or_else(|e| e.into_inner());
        use ja1logic::guns::{BERETTA, UZI_DAMAGE, UZI_RANGE, UZI_TYPE};
        let Some((iso, exe)) = game() else { return };
        for roles in [false, true] {
            let inv = crate::invdraw::inv_data_for(&iso, &exe, roles).unwrap();
            let m = Merc { ap: 25, mrk: 80, agi: 80, dex: 80, hp: 80, energy: 100, mech: 0 };
            let text = |t: u8| band_rows(&inv, t, 60, &Stats { merc: Some(m), att: (SILENCER, 90), ..Default::default() }).iter()
                .map(row_text).collect::<Vec<_>>().join("\n").replace(": ", ":");
            let (u, b) = (text(UZI_TYPE), text(BERETTA));
            let d = UZI_DAMAGE as i32;
            assert!(u.contains(&format!("DAMAGE:{}-{}", d * 75 / 100, d * 125 / 100)), "{u}");
            assert!(u.contains(&format!("RANGE:{UZI_RANGE} TILES")), "{u}");
            assert!(u.contains("SILENCER") && !u.contains("STEEL") && b.contains("STEEL"), "{u} / {b}");
            let ap = shot_ap(&inv, UZI_TYPE, &m) + 2;
            let first = ap + inv.weapons[6 * UZI_TYPE as usize + 2] as i32;
            let row = u.lines().find(|l| l.contains("BURST:")).expect("no burst row");
            assert!(row.contains("BURST:3 ROUNDS") && row.contains(&format!("BURST AP:{ap} ({first})")), "{row}");
            assert!(!b.contains("BURST"), "{b}");
            let noise_of = |s: &str| s.lines().find(|l| l.contains("NOISE:")).unwrap().to_string();
            assert_eq!(noise_of(&u), noise_of(&b));
            assert_eq!(inv.item_types.len(), 12 * (UZI_TYPE as usize + ja1logic::guns::rows().count() + 1), "the guns, then the gun kit");
            assert_eq!(crate::invdraw::drawn_size(UZI_TYPE).0, 42);
            // Insert #16297 part 1: the row of each gun of ours has its name, its numbers and the picture of its base gun
            for (k, g) in ja1logic::guns::GUNS.iter().enumerate() {
                let t = UZI_TYPE + k as u8;
                let (i, w) = (12 * t as usize, 6 * t as usize);
                assert_eq!((inv.item_types[i + 11], &inv.weapons[w + 2..w + 6]), (g.range, &[g.extra_ap, g.speed, inv.weapons[6 * g.base as usize + 4], g.damage][..]), "{}", g.name);
                let name = &inv.item_names[15 * t as usize..15 * t as usize + 15];
                assert_eq!(name.iter().take_while(|&&c| c != 0).map(|&c| c as char).collect::<String>(), g.name);
                let card = text(t);
                let want = [(true, format!("RANGE:{} TILES", g.range)), (g.burst.is_some(), "BURST:3 ROUNDS".into()),
                            (roles && g.pellets.is_some(), "PELLETS:4".into()), (roles && g.never_jams, "NEVER JAMS".into())];
                for (has, line) in want {
                    assert_eq!(card.contains(&line), has, "{} {line}: {card}", g.name);
                }
            }
            // part 3: own text that fits the box, a short line whose words stand in it, the numbers the text names, and the
            // same MODS row for both boxes of the Python
            let wrap = |t: u8| crate::msgbox::lines_wrap_enc(&crate::panel::W0, &box_text(&info(t, 1, 60), &inv), 194, true).0.len();
            let tall = (1..=14).map(wrap).max().unwrap();
            let plain = |t: u8| box_text(&info(t, 1, 60), &inv).iter().map(|&c| if c == b' ' { c } else { c.wrapping_sub(1) } as char).collect::<String>().to_uppercase();
            let words = |s: &str| s.split([' ', ',', ':', '-']).map(|w| w.trim_end_matches('.').to_string()).filter(|w| !w.is_empty()).collect::<Vec<_>>();
            for (k, g) in ja1logic::guns::GUNS.iter().enumerate() {
                let t = UZI_TYPE + k as u8;
                let (full, short) = (plain(t), short_line(t, roles).unwrap_or_else(|| panic!("{}: no short line", g.name)));
                assert!(wrap(t) <= tall, "{}: {} lines", g.name, wrap(t));
                assert_ne!(full, plain(g.base), "{}", g.name);
                assert!(short.len() <= 48 && words(short).iter().all(|w| words(&full).contains(w)), "{}: {short} / {full}", g.name);
                assert_eq!(full.contains("KEY B SETS IT TO BURSTS OF THREE"), g.burst.is_some(), "{full}");
                assert_eq!(full.contains("NEVER JAMS"), g.never_jams, "{full}");
                assert_eq!(full.contains("FOUR PELLETS"), g.pellets.is_some_and(|p| p.0 == 4), "{full}");
                let clip = [(6u8, "SIX"), (10, "TEN"), (15, "FIFTEEN"), (20, "TWENTY")];
                let n = clip.iter().find(|c| c.0 == inv.item_types[12 * t as usize + 5]).map(|c| c.1);
                assert!(g.pellets.is_some() || n.is_some_and(|n| words(&full).contains(&n.to_string())), "{} clip {n:?}: {full}", g.name);
                assert!(crate::invdraw::GUN_TEXTS.iter().chain(&crate::invdraw::MOD_TEXTS).all(|x| x.1.len() < 240));
            }
            let mods = |t: u8| text(t).lines().find(|l| l.contains("MODS:")).unwrap().to_string();
            let snakes: Vec<u8> = (0..ja1logic::guns::GUNS.len() as u8).map(|k| UZI_TYPE + k).filter(|&t| ja1logic::guns::row(t).unwrap().name == "Python").collect();
            assert_eq!(snakes.len(), 2);
            assert!(mods(snakes[0]) == mods(snakes[1]) && mods(snakes[0]).contains("SCOPE"), "{}", mods(snakes[0]));
            let sawed = band_rows(&inv, UZI_TYPE + 8, 60, &Stats::default()).iter().map(row_text).collect::<String>();
            assert!(sawed.contains("NONE") && !sawed.contains("SCOPE"), "{sawed}");
            // without DGGUNS.DAT (build/game113b) the row shows the Beretta's picture
            assert_eq!(inv.ib(UZI_TYPE, 4), inv.ib(BERETTA, 4));
            let most = (1..=14).map(|t| crate::msgbox::lines_wrap_enc(&crate::panel::W0, &box_text(&info(t, 1, 60), &inv), 194, true).0.len()).max();
            assert!(Some(crate::msgbox::lines_wrap_enc(&crate::panel::W0, &box_text(&info(UZI_TYPE, 1, 60), &inv), 194, true).0.len()) <= most);
        }
    }

    /// Insert #16342 part 3: the AMMO row of every gun row names the boxes that a reload takes (guns::bases and weapon
    /// byte 1, the rule of inventory.rs `the_box_sets_the_rounds`), in the words of the game's box names; the text of
    /// each gun of ours says the same ammo, and so does its short line.
    #[test]
    fn ammo_rows() {
        let _fix = crate::sound::TEST_FIX_MASK.lock().unwrap_or_else(|e| e.into_inner());
        let Some((iso, exe)) = game() else { return };
        for roles in [false, true] {
            let inv = crate::invdraw::inv_data_for(&iso, &exe, roles).unwrap();
            let name = |b: u8| -> String {
                let at = 15 * b as usize;
                let n: String = inv.item_names[at..at + 15].iter().take_while(|&&c| c != 0).map(|&c| c as char).collect();
                let n = n.split(" Ammo").next().unwrap().to_uppercase();
                if n == ".12G" { "12 GAUGE".into() } else { n }
            };
            let first = ja1logic::guns::UZI_TYPE;
            let plain = ja1logic::guns::GUNS.len();
            let own = ja1logic::guns::rows().enumerate().map(|(k, g)| (first + k as u8, Some(g)));
            let mut n = 0;
            for (t, g) in (1..=14u8).map(|t| (t, None)).chain(own) {
                let mut bases: Vec<u8> = g.map_or(vec![t], |g| ja1logic::guns::GUNS.iter().filter(|x| x.id == g.id).map(|x| x.base).collect());
                if let (true, Some(g)) = (bases.is_empty(), g) {
                    bases.push(g.base);
                }
                let boxes: Vec<String> = (0x36..=0x3Du8).filter(|&b| bases.iter().any(|&x| inv.weapons[6 * x as usize + 1] == b)).map(name).collect();
                assert!(!boxes.is_empty(), "item {t}: no box");
                let rows: Vec<String> = band_rows(&inv, t, 60, &Stats::default()).iter().map(row_text).collect();
                assert_eq!(rows.iter().filter(|r| r.starts_with("AMMO:")).collect::<Vec<_>>(), [&format!("AMMO: {}", boxes.join(" OR "))], "item {t}");
                n += 1;
                let Some(g) = g.filter(|_| t < first + plain as u8) else { continue };
                let text: String = box_text(&info(t, 1, 60), &inv).iter().map(|&c| if c == b' ' { ' ' } else { c.wrapping_sub(1) as char }).collect::<String>().to_uppercase();
                let line = short_line(t, roles).unwrap();
                assert!(text.contains(&format!("IT TAKES {} AMMO", boxes[0])), "{}: {text}", g.name);
                for b in &boxes {
                    assert!(text.contains(&format!("{b} AMMO")) && line.contains(b.as_str()), "{} {b}: {text} / {line}", g.name);
                }
            }
            assert_eq!(n, 14 + ja1logic::guns::rows().count());
            let row = |t: u8| band_rows(&inv, t, 60, &Stats::default()).iter().map(row_text).find(|r| r.starts_with("AMMO:")).unwrap();
            assert_eq!([2, 3, 8, 13, 14].map(row), ["AMMO: .45", "AMMO: 9MM", "AMMO: 12 GAUGE", "AMMO: M14", "AMMO: M16"]);
            assert_eq!((row(first + 4), row(first + 5)), ("AMMO: .38 OR .357".into(), "AMMO: .38 OR .357".into()));
        }
    }

    /// Insert #16340 part 2 (mod attachments): the card of each Modified gun: its own text and short line that say its
    /// rules, its numbers, no STEEL; the preview of steel on the plain gun gives the rows of the Modified one and colours
    /// what changes; the SILENCER and SCOPE cards name the guns that take them; the Mossberg 590 with a tight barrel.
    #[test]
    fn modified_gun_cards() {
        use ja1logic::guns::{ATTACHMENTS, BURST, GUNS, GUN_ROLES, MODS, MORE_GUNS, MOD_COMBAT, SHOTGUN, STORE_MOD, UZI_TYPE};
        let _fix = crate::sound::TEST_FIX_MASK.lock().unwrap_or_else(|e| e.into_inner());
        let Some((iso, exe)) = game() else { return };
        let mask = ja1logic::fanfix::extra_mask();
        let plain_inv = crate::invdraw::inv_data_for(&iso, &exe, true).unwrap();
        ja1logic::fanfix::extra_set([GUN_ROLES, BURST, MORE_GUNS, ATTACHMENTS].iter().fold(mask, |m, id| m | 1 << (id - 1)));
        let (d, inv) = (crate::panel::panel_data(&iso, &exe).unwrap(), crate::invdraw::inv_data_for(&iso, &exe, true).unwrap());
        let m = Merc { ap: 25, mrk: 99, agi: 99, dex: 99, hp: 99, energy: 50, mech: 60 };
        let st = Stats { merc: Some(m), ..Default::default() };
        let text = |inv: &InvData, t: u8| box_text(&info(t, 1, 60), inv).iter().map(|&c| if c == b' ' { c } else { c.wrapping_sub(1) } as char).collect::<String>().to_uppercase();
        let words = |s: &str| s.split([' ', ',', ':', '-']).map(|w| w.trim_end_matches('.').to_string()).filter(|w| !w.is_empty()).collect::<Vec<_>>();
        let wrap = |t: u8| crate::msgbox::lines_wrap_enc(&crate::panel::W0, &box_text(&info(t, 1, 60), &inv), 194, true).0.len();
        let tall = (1..=14).map(wrap).max().unwrap();
        let rows = |t: u8, steel: bool| band_rows(&inv, t, 60, &Stats { steel, ..st });
        let mut seen = std::collections::HashSet::new();
        for (k, g) in MODS.iter().enumerate() {
            let t = UZI_TYPE + STORE_MOD + k as u8;
            let from = if k < GUNS.len() { UZI_TYPE + k as u8 } else { SHOTGUN };
            let (full, short) = (text(&inv, t), short_line(t, true).unwrap());
            assert!(wrap(t) <= tall && short.len() <= 48 && words(short).iter().all(|w| words(&full).contains(w)), "{}: {short} / {full}", g.name);
            let name: Vec<u8> = inv.quotes[270 * t as usize..270 * t as usize + 30].iter().take_while(|&&c| c != 0).map(|&c| if c > 0x20 { c - 1 } else { c }).collect();
            let at = name_split(&d.fonts, true, t, &name);
            assert!(at.map_or(vec![&name[..]], |p| vec![&name[..p], &name[p + 1..]]).iter().all(|n| crate::panel::text_width(&d.fonts, if at.is_some() { 0 } else { 1 }, n) <= 74), "{}: the name meets the round count", g.name);
            let card = rows(t, false).iter().map(row_text).collect::<Vec<_>>().join("\n").replace(": ", ":");
            for (end, lim) in band_edges(&d.fonts, &rows(t, false), true) {
                assert!(end <= lim, "{}: x {end}, edge {lim}", g.name);
            }
            if k < GUNS.len() && *g == GUNS[k] {
                assert_eq!((full, short), (text(&inv, from), short_line(from, true).unwrap()), "{}: no steel", g.name);
                assert_eq!(merged(&inv, STEEL, from), 0);
                continue;
            }
            assert_ne!(full, text(&inv, from), "{}", g.name);
            seen.insert((full.clone(), g.id));
            assert_eq!(merged(&inv, STEEL, from), t, "{}", g.name);
            assert!(!card.contains("STEEL") && card.contains(&format!("RANGE:{} TILES", g.range)), "{card}");
            assert_eq!(full.contains("NO RECOIL, SO ALL SHOTS OF A BURST ARE AS ACCURATE AS THE FIRST"), g.burst.is_some(), "{full}");
            assert_eq!((card.contains("BURST:NO RECOIL"), full.contains("KEY B SETS IT TO BURSTS OF THREE")), (g.burst.is_some(), g.burst.is_some()), "{card}");
            assert_eq!(full.contains("NEVER JAMS"), g.never_jams, "{full}");
            assert_eq!(full.contains("FARTHER") || full.contains("SHOOTS AS FAR WITH"), g.burst.is_none(), "{full}");
            // the preview: the rows of the Modified gun, the changed numbers blue
            let (old, new, pre) = (rows(from, false), rows(t, false), rows(from, true));
            let cells = |r: &[Row]| r.iter().flat_map(|r| [Some(r.0.clone()), r.1.clone()]).flatten().filter(|c| c.0 != "MODS:").collect::<Vec<_>>();
            let (old, new, pre) = (cells(&old), cells(&new), cells(&pre));
            assert_eq!((old.len(), new.len()), (pre.len(), pre.len()), "{}", g.name);
            let mut blue = vec![];
            for ((o, n), p) in old.iter().zip(&new).zip(&pre) {
                assert_eq!(n.1.iter().map(|x| &x.0).collect::<Vec<_>>(), p.1.iter().map(|x| &x.0).collect::<Vec<_>>(), "{}", g.name);
                for (o, q) in o.1.iter().zip(&p.1) {
                    assert_eq!(q.1 == FIT, o.0 != q.0 && q.1 != LBL, "{} {}: {} -> {}", g.name, p.0, o.0, q.0);
                }
                if p.1[0].1 == FIT {
                    blue.push(p.0);
                }
            }
            let want: &[&str] = if g.burst.is_some() { &["BURST:"] } else if g.pellets.is_some() { &["SPREAD:", "RANGE:"] } else { &["DAMAGE:", "AT RANGE:", "RANGE:"] };
            assert_eq!(blue, want, "{}", g.name);
        }
        assert_eq!(seen.len(), 11 - 1, "ten texts (the two rows of the Python share one)");
        let hunting = UZI_TYPE + STORE_MOD + 9;
        assert!((1..=14).chain(ja1logic::guns::rows().enumerate().map(|(k, _)| UZI_TYPE + k as u8)).filter(|&t| t != hunting)
            .all(|t| inv.item_types[12 * t as usize + 11] < inv.item_types[12 * hunting as usize + 11] && inv.weapons[6 * t as usize + 5] < inv.weapons[6 * hunting as usize + 5]), "no other gun hits as hard or shoots as far");
        let takes = |x: u8| own_fits(true, true, |t, b| own_takes(&inv, x, t, b)).join(" ");
        assert_eq!(takes(SILENCER), "UZI, THOMPSON, MP5, STEYR AUG");
        assert_eq!(takes(SCOPE), "UZI, FN FAL, SHARPS, WINCHESTER 66, PYTHON, REMINGTON 700, STEYR AUG");
        for x in [SILENCER, SCOPE] {
            let r = band_rows(&inv, x, 100, &Stats::default());
            assert!(r.len() <= 6 && band_edges(&d.fonts, &r, true).iter().all(|e| e.0 <= e.1), "item {x:#x}: {} rows", r.len());
        }
        // the Mossberg 590: the retail merge, with the tight barrel
        assert_eq!(merged(&inv, STEEL, 9), MOD_COMBAT);
        let (a, b) = (text(&plain_inv, MOD_COMBAT), text(&inv, MOD_COMBAT));
        assert!(!a.contains("TIGHT") && a.contains("SPREAD OUT") && b.contains("TIGHT BARREL") && b.contains("SHOOTS FARTHER") && !b.contains("SPREAD OUT"), "{a} / {b}");
        assert!(wrap(MOD_COMBAT) <= tall && words(short_line(MOD_COMBAT, true).unwrap()).iter().all(|w| words(&b).contains(w)));
        let pre = rows(9, true);
        assert_eq!((pre[1].1.as_ref().unwrap().1[0].clone(), pre[2].0 .1[0].1), (("5".into(), FIT), FIT));
        ja1logic::fanfix::extra_set(mask);
        assert_eq!(merged(&inv, STEEL, UZI_TYPE), 0, "the switch off: no steel on an Uzi");
    }

    /// Insert #16297 part 3: the ammo, SILENCER and SCOPE cards name the guns of ours that take the item,
    /// only with its switch on; every row fits the band.
    #[test]
    fn own_gun_fits() {
        let _fix = crate::sound::TEST_FIX_MASK.lock().unwrap_or_else(|e| e.into_inner()); // the weapon mods stay off here
        let Some((iso, exe)) = game() else { return };
        let (d, inv) = (crate::panel::panel_data(&iso, &exe).unwrap(), crate::invdraw::inv_data_for(&iso, &exe, true).unwrap());
        let ammo = |t: u8, u: bool, m: bool| own_fits(u, m, |_, b| inv.weapons[b as usize * 6 + 1] == t).join(" ");
        let att = |x: u8, u: bool, m: bool| own_fits(u, m, |t, b| own_takes(&inv, x, t, b)).join(" ");
        assert_eq!((0x36..=0x3D).map(|t| ammo(t, true, true)).collect::<Vec<_>>(),
                   ["SHARPS, WINCHESTER 66, PYTHON", "THOMPSON", "UZI, MP5", "PYTHON", "", "SAWED-OFF", "FN FAL, REMINGTON 700", "STEYR AUG"]);
        assert_eq!((ammo(0x38, true, false), ammo(0x38, false, true), ammo(0x38, false, false)), ("UZI".into(), "MP5".into(), String::new()));
        // the cards with a name in two small lines: each part ends before the round count, and no other name is too wide
        let cards = ja1logic::guns::rows().enumerate().map(|(k, g)| (ja1logic::guns::UZI_TYPE + k as u8, g.name.replace("Mod.W", "Mod. W")))
            .chain(invdraw::ROLE_NAMES.iter().map(|n| (n.0, n.1.to_string())));
        let mut split = vec![];
        for (t, n) in cards {
            let at = name_split(&d.fonts, true, t, n.as_bytes());
            let parts = at.map_or(vec![n.as_str()], |k| vec![&n[..k], &n[k + 1..]]);
            let font = if at.is_some() { 0 } else { 1 };
            assert!(parts.iter().all(|p| crate::panel::text_width(&d.fonts, font, p.as_bytes()) <= 74), "{n}");
            if at.is_some() {
                split.push(parts.join("|"));
            }
        }
        assert_eq!(split, ["Winchester|66", "Remington|700", "Mod.|Winchester", "Mod.|Thompson", "Mod.|Remington", "Mod.|Steyr AUG", "Mod.|Mossberg"]);
        assert_eq!(name_split(&d.fonts, false, 9, b"A very wide retail name"), None, "gun_roles off: one line");
        assert_eq!(att(SILENCER, true, true), "UZI, THOMPSON, MP5");
        assert_eq!(att(SCOPE, true, true), "UZI, FN FAL, PYTHON, MP5, REMINGTON 700, STEYR AUG");
        for t in (0x36..=0x3D).chain([SILENCER, SCOPE]) {
            let own = own_fits(true, true, |r, b| if t < 0x40 { inv.weapons[b as usize * 6 + 1] == t } else { own_takes(&inv, t, r, b) });
            let mut rows = band_rows(&inv, t, 100, &Stats::default());
            let at = rows.iter().rposition(|r| r.0 .0 == "FITS:" || r.0 .0.is_empty()).unwrap() + 1;
            rows.splice(at..at, own.into_iter().map(|s| (("", vec![(s, VAL)]), None)));
            assert!(rows.len() <= if t == SCOPE { 6 } else { 5 }, "item {t:#x}: {} rows", rows.len());
            for (end, lim) in band_edges(&d.fonts, &rows, is_t3(t)) {
                assert!(end <= lim, "item {t:#x}: x {end}, edge {lim}");
            }
        }
    }

    /// #85: the banded box (Colt, 5 T3 rows: S = 55) is 135 rows at y 10..144; top 28 rows = the retail box 27 rows
    /// higher; the rest = the retail box S rows lower; the separator at row 28 + S - 3; the mouse rule follows it.
    #[test]
    fn band_box_place() {
        let Some((iso, exe)) = game() else { return };
        let _g = crate::sound::SCREEN_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (c, d, inv) = (crate::common(&iso).unwrap(), crate::panel::panel_data(&iso, &exe).unwrap(), crate::invdraw::inv_data(&iso, &exe).unwrap());
        let shot = |i: Info| {
            let mut img = vec![0u8; 64000];
            let mut table0 = c.remap[0];
            let mut p = Painter { d: &d, buf: &mut img, table0: &mut table0, table29: crate::panel::table29(&c) };
            assert_eq!(draw(&mut p, &inv, i), Shown::Box);
            img
        };
        let colt = info(2, 6, 92);
        let banded = Info { stats: Some(Stats::default()), ..colt };
        let (retail, b) = (shot(colt), shot(banded));
        assert_eq!(rect(&banded, &inv), (52, 10, 216, 135));
        let at = |img: &[u8], x: i32, y: i32| img[(y * PW + x) as usize];
        for y in 0..200 {
            for x in 0..320 {
                let inside = (52..268).contains(&x) && (10..145).contains(&y);
                assert!(inside || at(&b, x, y) == 0, "pixel outside the banded box at {x},{y}");
                if inside && y < 10 + 27 {
                    assert_eq!(at(&b, x, y), at(&retail, x, y + 27), "top rows at {x},{y}");
                }
                if inside && y >= 10 + 28 + 55 {
                    assert_eq!(at(&b, x, y), at(&retail, x, y - 28), "text and frame at {x},{y}");
                }
            }
        }
        for x in 60..260 {
            assert_eq!((at(&b, x, 10 + 28 + 52), at(&b, x, 10 + 28 + 53)), (0x07, 0x29), "separator at x {x}");
        }
        // values in white in the band rows
        assert!((10 + 27..10 + 27 + 50).flat_map(|y| (62..260).map(move |x| (x, y))).filter(|&(x, y)| at(&b, x, y) == VAL).count() > 100);
        assert_eq!(mouse_open_for(&banded, &inv, false, (100, 20)), None);
        assert_eq!(mouse_open_for(&banded, &inv, false, (100, 5)), Some((237, 130)));
        // an item without a band keeps the retail box with the switch on
        assert_eq!(shot(Info { stats: Some(Stats::default()), ..info(111, 1, 100) }), shot(info(111, 1, 100)));
    }

    /// #85 Insert #14588 items 1 + 5: the T3 cells of the Colt with a silencer (box y 10): raised label plates (light
    /// top / left 0x29), sunken value wells (dark top / left 0x07), the MODS chips from x 51 (SILENCER fitted =
    /// sunken, blue text; STEEL = raised); the cell inside goes through the darken / lighten table of the palette
    /// (tileset 0: darker / lighter colours); 0xA0 stays the blue on tileset 0, the map palette's blue is not 0xA0.
    #[test]
    fn t3_cells_and_chips() {
        let Some((iso, exe)) = game() else { return };
        let _g = crate::sound::SCREEN_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (c, d, inv) = (crate::common(&iso).unwrap(), crate::panel::panel_data(&iso, &exe).unwrap(), crate::invdraw::inv_data(&iso, &exe).unwrap());
        let pal = Pal(crate::palette(&iso, 0).unwrap());
        let shot = |st: Stats| {
            let mut img = vec![0u8; 64000];
            let mut table0 = c.remap[0];
            let mut p = Painter { d: &d, buf: &mut img, table0: &mut table0, table29: crate::panel::table29(&c) };
            assert_eq!(draw(&mut p, &inv, Info { stats: Some(st), ..info(2, 6, 92) }), Shown::Box);
            img
        };
        let st = Stats { merc: None, att: (SILENCER, 95), pal, steel: false };
        let (b, flat) = (shot(st), shot(Stats { pal: Pal::default(), ..st }));
        let at = |img: &[u8], x: i32, y: i32| img[((10 + y) * PW + 52 + x) as usize];
        // row 0 (y 27..35): plate 8..48 raised, well 50..106 sunken; right cell plate 109..149, well 151..207
        assert_eq!((at(&b, 8, 27), at(&b, 48, 35), at(&b, 50, 27), at(&b, 106, 35)), (EDGE_L, EDGE_D, EDGE_D, EDGE_L));
        assert_eq!((at(&b, 109, 27), at(&b, 149, 27), at(&b, 151, 27), at(&b, 207, 35)), (EDGE_L, EDGE_D, EDGE_D, EDGE_L));
        // MODS row (y 67..75): plate 8..48, SILENCER chip from 51 sunken, then STEEL raised 3 px after it
        let sil_w = crate::panel::text_width(&d.fonts, 0, b"SILENCER") + 6;
        assert_eq!((at(&b, 8, 67), at(&b, 51, 67), at(&b, 51 + sil_w - 1, 75)), (EDGE_L, EDGE_D, EDGE_L));
        assert_eq!((at(&b, 51 + sil_w + 3, 67), at(&b, 51 + sil_w + 4, 75)), (EDGE_L, EDGE_D));
        assert!((67..76).any(|y| (51..51 + sil_w).any(|x| at(&b, x, y) == FIT)), "fitted chip text not blue");
        // the shading: a sunken well is darker and a raised plate lighter than the flat render (sum of RGB)
        let rgb = |v: u8| -> i32 { (0..3).map(|k| pal.0[3 * v as usize + k] as i32).sum() };
        let (mut dark, mut light) = (0, 0);
        for y in 28..35 {
            for x in 60..100 {
                dark += (rgb(at(&b, x, y)) < rgb(at(&flat, x, y))) as i32;
            }
            for x in 9..12 {
                light += (rgb(at(&b, x, y)) > rgb(at(&flat, x, y))) as i32;
            }
        }
        assert!(dark > 200 && light > 15, "shading: {dark} darker well pixels, {light} lighter plate pixels");
        assert_eq!(shades(&pal).unwrap().blue, FIT);
        assert_eq!(shades(&pal).unwrap().worse, WORSE);
        assert_eq!(shades(&Pal::default()).map(|s| s.blue), None);
    }


    /// Insert #14588 item 7 (mock 10 c14586): the STEEL preview of a gun = the merged gun's band, each changed number
    /// blue when better and orange when worse, the chips of the merged gun + STEEL (hover), the STEEL line; the chip
    /// place for the hover rule.
    #[test]
    fn steel_preview_rows() {
        let _fix = crate::sound::TEST_FIX_MASK.lock().unwrap_or_else(|e| e.into_inner()); // the weapon mods stay off here
        let Some((iso, exe)) = game() else { return };
        let inv = crate::invdraw::inv_data(&iso, &exe).unwrap();
        let m = Merc { ap: 16, mrk: 69, agi: 79, dex: 76, hp: 60, energy: 100, mech: 40 };
        let st = Stats { merc: Some(m), att: (SILENCER, 95), ..Default::default() };
        let mut changed = [0; 6];
        let mercs = [m, Merc { ap: 9, mrk: 20, dex: 25, ..m }, Merc { ap: 25, mrk: 99, dex: 99, ..m }, Merc { ap: 12, mrk: 45, dex: 90, ..m }, Merc { ap: 20, mrk: 60, ..m }];
        for (t, st) in (1..=14u8).flat_map(|t| mercs.iter().map(move |&m| (t, Stats { merc: Some(m), ..st }))) {
            let m = st.merc.unwrap();
            let t2 = merged(&inv, STEEL, t);
            let pre = band_rows(&inv, t, 92, &Stats { steel: true, ..st });
            let (a, b) = (band_rows(&inv, t, 92, &st), band_rows(&inv, t2.max(1), 92, &st));
            if t2 == 0 {
                assert_eq!(pre, a, "{t}: no STEEL merge, no preview");
                continue;
            }
            assert_eq!(pre.len(), a.len(), "{t}: same box height");
            assert_eq!(pre.iter().map(row_text).take(3).collect::<Vec<_>>(), b.iter().map(row_text).take(3).collect::<Vec<_>>());
            let num = |r: &[Row], k: usize, right: bool, p: usize| -> (i32, u8) {
                let c = if right { r[k].1.as_ref().unwrap() } else { &r[k].0 };
                (c.1[p].0.rsplit('-').next().unwrap().parse().unwrap(), c.1[p].1)
            };
            for (j, (k, right, p, hi)) in [(0, false, 0, true), (0, true, 0, true), (1, false, 0, true), (1, true, 0, false),
                                      (1, true, 2, false), (2, false, 0, false)].into_iter().enumerate() {
                let ((o, oc), (n, nc)) = (num(&a, k, right, p), num(&pre, k, right, p));
                changed[j] += (o != n) as i32;
                let want = if o == n { num(&b, k, right, p).1 } else if (n > o) == hi { FIT } else { WORSE };
                assert_eq!(nc, want, "{t} row {k} right {right} part {p}: {o} -> {n} colour {oc}");
            }
            let mods = &pre.last().unwrap().0 .1;
            assert!(mods.contains(&("STEEL".to_string(), HOVER)));
            assert_eq!(mods.iter().filter(|p| p.0 == "STEEL").count(), 1);
            let line: String = steel_line(&inv, t, Some(m)).iter().map(|p| p.0.as_str()).collect();
            let chance = (m.mech - (100 - m.dex) / 2).clamp(0, 100);
            assert!(line.starts_with("STEEL MAKES A ") && line.ends_with(&format!(", CHANCE {chance}%")), "{line}");
        }
        // AP and FIRST never change in the game's tables (the merged guns keep weapon bytes 2 and 3): a copy of the
        // tables with a slower and a faster MOD .45 (gun 5) checks the lower-is-better rule of both
        for (b2, b3, want) in [(9u8, 2u8, WORSE), (0, 40, FIT)] {
            let mut inv2 = (*inv).clone();
            (inv2.weapons[5 * 6 + 2], inv2.weapons[5 * 6 + 3]) = (b2, b3);
            let m = mercs[1];
            let st = Stats { merc: Some(m), steel: true, ..st };
            let (old, new) = (band_rows(&inv, 2, 92, &Stats { steel: false, ..st }), band_rows(&inv2, 2, 92, &st));
            let (o, n) = (&old[1].1.as_ref().unwrap().1, &new[1].1.as_ref().unwrap().1);
            assert!(o[0].0 != n[0].0 && o[2].0 != n[2].0, "AP {} -> {}, FIRST {} -> {}", o[0].0, n[0].0, o[2].0, n[2].0);
            assert_eq!((n[0].1, n[2].1), (want, want), "AP {} -> {}, FIRST {} -> {}", o[0].0, n[0].0, o[2].0, n[2].0);
            changed[3] += 1;
            changed[4] += 1;
        }
        // every colour rule meets a number that changes (else a flipped rule would pass)
        assert!(changed.iter().all(|&c| c > 0), "numbers that change per rule: {changed:?}");
        let st = Stats { merc: Some(m), ..st };
        // the hover rule: the chip rectangle in the box, on it = preview, off = none; no STEEL merge = None
        let Some((_, d)) = Some(((), crate::panel::panel_data(&iso, &exe).unwrap())) else { return };
        let i = Info { stats: Some(st), ..info(2, 6, 92) };
        let r = steel_chip(&d.fonts, &i, &inv).unwrap();
        assert_eq!(steel_hover(&d.fonts, &i, &inv, (r.0, r.1)), Some(true));
        assert_eq!(steel_hover(&d.fonts, &i, &inv, (r.2 - 1, r.3 - 1)), Some(true));
        assert_eq!(steel_hover(&d.fonts, &i, &inv, (r.0 - 50, r.1)), Some(false));
        assert_eq!(steel_hover(&d.fonts, &Info { stats: None, ..i }, &inv, (r.0, r.1)), None);
    }

    /// Insert #14677 Part A: the STEEL chip keeps its place in the preview (it stays under the mouse); a mod only the
    /// merged gun takes goes after STEEL in FIT; the chips stay inside x 207.
    #[test]
    fn steel_preview_keeps_places() {
        let _fix = crate::sound::TEST_FIX_MASK.lock().unwrap_or_else(|e| e.into_inner());
        let Some((iso, exe)) = game() else { return };
        let inv = crate::invdraw::inv_data(&iso, &exe).unwrap();
        let d = crate::panel::panel_data(&iso, &exe).unwrap();
        let m = Merc { ap: 16, mrk: 69, agi: 79, dex: 76, hp: 60, energy: 100, mech: 40 };
        let mut seen = 0;
        for att in [(0u8, 0u8), (SILENCER, 95), (SCOPE, 90)] {
            for t in 1..=14u8 {
                if merged(&inv, STEEL, t) == 0 {
                    continue;
                }
                let st = Stats { merc: Some(m), att, ..Default::default() };
                let (a, b) = (band_rows(&inv, t, 92, &st), band_rows(&inv, t, 92, &Stats { steel: true, ..st }));
                let chip = |r: &[Row]| t3_chips(&d.fonts, &r.last().unwrap().0 .1).into_iter().find(|c| c.2 == "STEEL").map(|c| (c.0, c.1));
                assert_eq!(chip(&a), chip(&b), "{t} att {att:?}: STEEL moves");
                for (end, lim) in band_edges(&d.fonts, &b, true) {
                    assert!(end <= lim, "{t} att {att:?}: preview edge {end} > {lim}");
                }
                assert!(t3_chips(&d.fonts, &b.last().unwrap().0 .1).iter().all(|c| c.1 <= 207), "{t}: chips past x 207");
                seen += 1;
            }
        }
        assert!(seen > 0);
        let words = |t: u8| -> Vec<(String, u8)> {
            let st = Stats { merc: Some(m), steel: true, ..Default::default() };
            band_rows(&inv, t, 92, &st).last().unwrap().0 .1.iter().filter(|p| p.0.trim() != "").cloned().collect()
        };
        assert_eq!(words(2), vec![("SILENCER".into(), VAL), ("STEEL".into(), HOVER), ("SCOPE".into(), FIT)]);
        assert_eq!(words(4), vec![("SCOPE".into(), VAL), ("STEEL".into(), HOVER), ("SILENCER".into(), FIT)]);
    }

    /// Mutants of 2026-11-28 (item box code): the exact STEEL line, preview chips, STEEL chip rectangle, T3 note rows
    /// and text edges of the Colt (t 2) with a silencer. Chance = mech - (100 - dex) / 2 = 40 - 12 = 28 (merge kind 1).
    /// Chip y = box y 10 + 27 + T3_ROW * 4 (MODS = 5th row).
    #[test]
    fn item_box_exact_values() {
        let _fix = crate::sound::TEST_FIX_MASK.lock().unwrap_or_else(|e| e.into_inner()); // the weapon mods stay off here
        let Some((iso, exe)) = game() else { return };
        let inv = crate::invdraw::inv_data(&iso, &exe).unwrap();
        let d = crate::panel::panel_data(&iso, &exe).unwrap();
        let m = Merc { ap: 16, mrk: 69, agi: 79, dex: 76, hp: 60, energy: 100, mech: 40 };
        let s = |a: &str, c: u8| (a.to_string(), c);
        assert_eq!(steel_line(&inv, 2, Some(m)), vec![s("STEEL MAKES A ", LBL), s("MODIFIED .45", VAL), s(", CHANCE ", LBL), s("28%", VAL)]);
        assert_eq!(steel_line(&inv, 10, None), vec![s("STEEL MAKES A ", LBL), s("MODIFIED M14", VAL)]);
        assert_eq!(steel_line(&inv, 9, Some(m))[1], s("MOD.12G RIFLE", VAL));
        let st = Stats { merc: Some(m), att: (SILENCER, 95), ..Default::default() };
        let pre = band_rows(&inv, 2, 92, &Stats { steel: true, ..st });
        assert_eq!(pre.last().unwrap().0 .1, vec![s("SILENCER", FIT), s(" ", LBL), s("STEEL", HOVER), s(" ", LBL), s("SCOPE", FIT)]);
        let i = Info { stats: Some(st), ..info(2, 6, 92) };
        assert_eq!(steel_chip(&d.fonts, &i, &inv), Some((144, 77, 170, 86)));
        assert_eq!(steel_chip(&d.fonts, &Info { opt_info: false, ..i }, &inv), None);
        assert_eq!(steel_chip(&d.fonts, &Info { stats: Some(Stats::default()), ..info(1, 6, 92) }, &inv), None, "no STEEL merge");
        assert_eq!(steel_chip(&d.fonts, &Info { stats: Some(Stats::default()), ..info(66, 1, 100) }, &inv), None, "no gun");
        let free = |t: u8| {
            let r = band_rows(&inv, t, 100, &Stats::default());
            (1..r.len()).filter(|&k| r[k].0 .0.is_empty() && r[k].1.is_none()).map(|k| t3_free_row(&r, k)).collect::<Vec<_>>()
        };
        assert_eq!(free(66), vec![(50, 208, 53); 2], "FITS continuation rows");
        assert_eq!(free(17), vec![(8, 208, 11)], "note row");
        assert_eq!(band_edges(&d.fonts, &band_rows(&inv, 2, 92, &st), true), vec![(35, 48), (73, 106), (144, 149), (170, 207),
            (31, 48), (85, 106), (148, 149), (174, 207), (31, 48), (81, 106), (148, 149), (182, 207), (27, 48), (65, 207), (27, 48), (117, 207)]);
        let edges = |t: u8| band_edges(&d.fonts, &band_rows(&inv, t, 100, &Stats::default()), true);
        assert_eq!(edges(1), vec![(35, 48), (73, 106), (144, 149), (170, 207), (31, 48), (85, 207), (31, 48), (85, 106), (148, 149),
            (182, 207), (27, 48), (65, 207), (27, 48), (72, 207)], "S&W .38: one-cell row, MODS NONE");
        assert_eq!(edges(17), vec![(27, 48), (89, 106), (120, 149), (162, 207), (35, 48), (73, 106), (132, 149), (182, 207), (115, 207)],
            "note row");
        assert_eq!(edges(66), vec![(27, 48), (185, 207), (193, 207), (81, 207)], "FITS continuation rows");
    }

    /// Insert #14677 Part B: MODS NONE (S&W .38 t 1, t 8) = a sunken well x 51..106 with NONE in LBL inside it, and
    /// no 0xB6 pixel in the well (0xB6 on the stone could not be read; the stone itself holds 0xB6 pixels).
    #[test]
    fn mods_none_well() {
        let Some((iso, exe)) = game() else { return };
        let _g = crate::sound::SCREEN_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _fix = crate::sound::TEST_FIX_MASK.lock().unwrap_or_else(|e| e.into_inner()); // the weapon mods stay off here
        let (c, d, inv) = (crate::common(&iso).unwrap(), crate::panel::panel_data(&iso, &exe).unwrap(), crate::invdraw::inv_data(&iso, &exe).unwrap());
        let pal = Pal(crate::palette(&iso, 0).unwrap());
        for t in [1u8, 8] {
            let st = Stats { merc: None, att: (0, 0), pal, steel: false };
            let rows = band_rows(&inv, t, 92, &st);
            assert_eq!(row_text(rows.last().unwrap()), "MODS: NONE", "{t}");
            let mut img = vec![0u8; 64000];
            let mut table0 = c.remap[0];
            let mut p = Painter { d: &d, buf: &mut img, table0: &mut table0, table29: crate::panel::table29(&c) };
            assert_eq!(draw(&mut p, &inv, Info { stats: Some(st), ..info(t, 6, 92) }), Shown::Box);
            let at = |x: i32, y: i32| img[((rect(&Info { stats: Some(st), ..info(t, 6, 92) }, &inv).1 + y) * PW + 52 + x) as usize];
            let y = 27 + T3_ROW * (rows.len() as i32 - 1);
            assert_eq!((at(51, y), at(51, y + 8), at(106, y), at(106, y + 8)), (EDGE_D, EDGE_D, EDGE_L, EDGE_L), "{t}: well corners");
            let lbl = (y + 1..y + 8).flat_map(|yy| (52..106).map(move |x| (x, yy))).filter(|&(x, yy)| at(x, yy) == LBL).count();
            assert!(lbl > 10, "{t}: NONE text in LBL ({lbl} px)");
            let b6: Vec<(i32, i32)> = (y..y + T3_CELL_H).flat_map(|yy| (51..107).map(move |x| (x, yy))).filter(|&(x, yy)| at(x, yy) == NONE_C).collect();
            assert!(b6.is_empty(), "{t}: 0xB6 pixels in the NONE well {b6:?}");
        }
    }

    /// Insert #14677 Part C: every item family takes the T3 table. Helmet (0x23) row 0: plate 8..48 raised, well
    /// 50..106 sunken; a grenade (0x1C) note row "20% LESS ...": one full-width sunken well 8..207, no plate; the
    /// scope's FITS continuation row: a value well 50..207 under the FITS well, no plate.
    #[test]
    fn t3_every_family() {
        let Some((iso, exe)) = game() else { return };
        let _g = crate::sound::SCREEN_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (c, d, inv) = (crate::common(&iso).unwrap(), crate::panel::panel_data(&iso, &exe).unwrap(), crate::invdraw::inv_data(&iso, &exe).unwrap());
        let pal = Pal(crate::palette(&iso, 0).unwrap());
        let st = Stats { merc: None, att: (0, 0), pal, steel: false };
        let shot = |t: u8| {
            let mut img = vec![0u8; 64000];
            let mut table0 = c.remap[0];
            let mut p = Painter { d: &d, buf: &mut img, table0: &mut table0, table29: crate::panel::table29(&c) };
            assert_eq!(draw(&mut p, &inv, Info { stats: Some(st), ..info(t, 1, 92) }), Shown::Box);
            let (bx, by, _, _) = rect(&Info { stats: Some(st), ..info(t, 1, 92) }, &inv);
            (img, bx, by)
        };
        let at = |s: &(Vec<u8>, i32, i32), x: i32, y: i32| s.0[((s.2 + y) * PW + s.1 + x) as usize];
        let helm = shot(0x23);
        assert_eq!((at(&helm, 8, 27), at(&helm, 48, 35), at(&helm, 50, 27), at(&helm, 106, 35)), (EDGE_L, EDGE_D, EDGE_D, EDGE_L));
        let rows = band_rows(&inv, 0x1C, 92, &st);
        let k = rows.iter().position(|r| r.0 .0.is_empty()).unwrap() as i32;
        let g = shot(0x1C);
        let y = 27 + T3_ROW * k;
        assert_eq!((at(&g, 8, y), at(&g, 207, y + 8)), (EDGE_D, EDGE_L), "note well corners");
        assert!((y + 1..y + 8).all(|yy| at(&g, 48, yy) != EDGE_D && at(&g, 50, yy) != EDGE_D), "no plate in the note row");
        let rows = band_rows(&inv, SCOPE, 92, &st);
        assert_eq!((rows[0].0 .0, rows[1].0 .0), ("FITS:", ""));
        let sc = shot(SCOPE);
        let y = 27 + T3_ROW;
        assert_eq!((at(&sc, 50, y), at(&sc, 207, y + 8), at(&sc, 8, y + 4)), (EDGE_D, EDGE_L, at(&sc, 9, y + 4)), "continuation well");
    }

    /// Mutant hardening 2026-11-29: shot_ap with the real weapon table. Gun = MRK, knife (weapons byte 0 = 4) = the
    /// mean of AGI and DEX; 1 + (cdiv(200 AP, (k / 2 + 50) speed / 2) + 1) / 2, at most the merc's AP.
    #[test]
    fn shot_ap_numbers() {
        let _fix = crate::sound::TEST_FIX_MASK.lock().unwrap_or_else(|e| e.into_inner());
        let Some((iso, exe)) = game() else { return };
        let inv = crate::invdraw::inv_data(&iso, &exe).unwrap();
        let m = Merc { ap: 16, mrk: 20, agi: 79, dex: 76, hp: 60, energy: 100, mech: 0 };
        // Colt (speed 7): d = 60 * 7 / 2 = 210, 3200 / 210 = 15, 1 + 16 / 2 = 9.
        assert_eq!(shot_ap(&inv, 2, &m), 9);
        // Knife (speed 7): k = 155 / 2 = 77, d = 88 * 7 / 2 = 308, 3200 / 308 = 10, 1 + 11 / 2 = 6.
        assert_eq!(shot_ap(&inv, 15, &m), 6);
        assert_eq!(shot_ap(&inv, 2, &Merc { ap: 4, ..m }), 3, "4 AP: 1 + (cdiv(800, 210) + 1) / 2 = 3");
        // Combat knife (speed 6), AGI = DEX = 0, 1 AP: d = 150, 1 + (1 + 1) / 2 = 2, cut to the merc's 1 AP.
        assert_eq!(shot_ap(&inv, 16, &Merc { ap: 1, agi: 0, dex: 0, ..m }), 1);
    }

    /// Mutant hardening: the gun loudness with and without a silencer, cdiv(105 - c, cdiv(100, v - 1)) + 1.
    #[test]
    fn noise_numbers() {
        let _fix = crate::sound::TEST_FIX_MASK.lock().unwrap_or_else(|e| e.into_inner());
        let Some((iso, exe)) = game() else { return };
        let inv = crate::invdraw::inv_data(&iso, &exe).unwrap();
        assert_eq!(noise(&inv, 2, None), 11);
        assert_eq!(noise(&inv, 2, Some(20)), 9, "85 / cdiv(100, 10) + 1");
        assert_eq!(noise(&inv, 8, Some(20)), 13, "85 / cdiv(100, 13) + 1 = 85 / 7 + 1");
    }

    /// Mutant hardening: the absorb and wear words of the four helmets and the body armour (damage.rs armour_piece
    /// offsets).
    #[test]
    fn armour_numbers() {
        let _fix = crate::sound::TEST_FIX_MASK.lock().unwrap_or_else(|e| e.into_inner());
        let Some((iso, exe)) = game() else { return };
        let inv = crate::invdraw::inv_data(&iso, &exe).unwrap();
        let got: Vec<_> = (0x23..=0x2D).map(|t| armour(&inv, t)).collect();
        assert_eq!(got, [(10, 50), (15, 40), (20, 30), (30, 20), (20, 0), (50, 0), (40, 50), (30, 40), (20, 30), (50, 20),
                         (10, 50)]);
    }

    /// Mutant hardening: the condition edges of dud_pct and jam_break (c 10 is armed; c <= 0 always jams, as s8).
    #[test]
    fn dud_and_jam_edges() {
        // c 10: a < b + 10 for b + 10 values of a, sum 1725 of 5000 go off.
        assert_eq!(dud_pct(10), 66);
        assert_eq!(jam_break(0, true).0, (5000, 5000));
        assert_eq!(jam_break(1, true).0 .0, 3725, "c 1: a >= b + 1, 99 - b pairs for each b");
        assert_eq!(jam_break(200, true), ((5000, 5000), (0, 80)), "200 = -56 as s8");
    }

    /// Mutant hardening: the grade letter edges and the InvGradeName prefixes.
    #[test]
    fn grade_edges() {
        let g: String = [127i8, 100, 99, 76, 75, 51, 50, 26, 25, 11, 10, 0, -1].iter().map(|&v| grade_letter(v)).collect();
        assert_eq!(g, "FFEEDDCCBBAAA");
        assert_eq!(inv_grade_name("x", 2, 50), "CC.8");
        assert_eq!(inv_grade_name("x", 3, 50), "LC.8");
        assert_eq!(inv_grade_name("x", 4, 50), "UC.8");
        assert_eq!(inv_grade_name("x", 5, 50), "xC.8");
    }

    /// Mutant hardening: the voice of a passport (0x59; a merc who is not an A.I.M. merc shows 0x5A), class 1 names,
    /// the class/count rule of step 2 and "and" only above 99 dollars.
    #[test]
    fn voice_edges() {
        let mut types = vec![0u8; 136 * 12];
        types[30 * 12 + 3] = 2; // kind 2 (name, grade)
        types[30 * 12 + 6] = 1; // class 1
        types[31 * 12 + 3] = 2;
        types[31 * 12 + 6] = 2; // class 2
        types[111 * 12 + 3] = 6;
        let j = |i: Info| names(i, &types, true).unwrap().join(" ");
        assert_eq!(j(Info { profile: 61, ..info(0x59, 1, 0) }), "82_135\\90.8", "native guide: 0x5A");
        assert_eq!(j(Info { profile: 5, ..info(0x59, 1, 0) }), "82_135\\89.8", "A.I.M. merc: 0x59");
        assert_eq!(j(Info { profile: 61, ..info(0x58, 1, 0) }), "82_135\\88.8", "other items keep their type");
        assert_eq!(j(info(30, 2, 50)), "1_54\\30.8 EXTRA\\CC.8", "class 1: no count in the name, n 2 keeps the grade");
        assert_eq!(j(info(31, 1, 50)), "1_54\\31_1.8 EXTRA\\CC.8", "class 2, n 1: the grade stays");
        assert_eq!(j(info(31, 2, 50)), "1_54\\31_2.8", "class 2, n 2: no grade");
        assert_eq!(j(info(111, 1, 99)), "MONEY\\M90.8 MONEY\\M9.8 MONEY\\dollars.voc", "99: no and");
    }

    /// Mutant hardening: the short box (52, 52, 216, 50) tests x on its own width; the close step needs the flag.
    #[test]
    fn mouse_box_edges() {
        let _fix = crate::sound::TEST_FIX_MASK.lock().unwrap_or_else(|e| e.into_inner());
        let Some((iso, exe)) = game() else { return };
        let inv = crate::invdraw::inv_data(&iso, &exe).unwrap();
        let colt = Info { short: true, ..info(2, 6, 92) };
        assert_eq!(mouse_open_for(&colt, &inv, false, (267, 60)), None);
        assert_eq!(mouse_open_for(&colt, &inv, false, (268, 60)), Some((237, 87)));
        assert_eq!(mouse_open_for(&colt, &inv, false, (51, 60)), Some((237, 87)));
        assert_eq!(mouse_close(false, (100, 100), (100, 100)), None, "flag off: no move back");
        assert_eq!(mouse_close(true, (100, 100), (110, 100)), None, "10 pixels away: no move back");
        assert!(mouse_close(true, (100, 100), (109, 91)).is_some());
    }

    /// #123: a wide gun name stands on the card as two small lines, 10 and 18 rows below the top of the box.
    #[test]
    fn a_wide_gun_name_takes_two_lines() {
        let Some((iso, exe)) = game() else { return };
        let (d, inv) = (crate::panel::panel_data(&iso, &exe).unwrap(), crate::invdraw::inv_data_for(&iso, &exe, true).unwrap());
        let t = ja1logic::guns::UZI_TYPE + 9; // Remington 700
        let i = info(t, 1, 100);
        let paint = |img: &mut Vec<u8>, f: &dyn Fn(&mut Painter)| f(&mut Painter { d: &d, buf: img, table0: &mut [0u8; 256], table29: &[0; 256] });
        let card = |inv: &InvData| {
            let mut img = vec![0u8; 64000];
            paint(&mut img, &|p| assert_eq!(draw(p, inv, i), Shown::Box));
            img
        };
        let mut nameless = inv.as_ref().clone();
        nameless.quotes[t as usize * 270..t as usize * 270 + 30].fill(0);
        let mut want = card(&nameless);
        let y = rect(&i, &inv).1;
        paint(&mut want, &|p| {
            p.text(b"Remington", 112, y + 10, false, 0xFF, 8, 0);
            p.text(b"700", 112, y + 18, false, 0xFF, 8, 0);
        });
        assert!(card(&inv) == want);
    }

    /// The words of the cards with the gun mods: the short names of the retail guns with a real name, the FITS rows of our own guns by
    /// switch and by width, no steel result for a silencer, the note of a broken item, and the log line of a round.
    #[test]
    fn the_words_of_the_gun_mods() {
        crate::sidesave::run_alone("iteminfo::tests::the_words_of_the_gun_mods", || {
            use ja1logic::guns::{self, ATTACHMENTS, BURST, GUN_ROLES, MORE_GUNS, UZI_TYPE};
            let on = |ids: &[u32]| ja1logic::fanfix::extra_set(ids.iter().fold(0, |m, k| m | 1 << (k - 1)));
            on(&[]);
            assert_eq!([9, 12, 8].map(gun_short), [".12G RIFLE", "MOD .12G", ".12G"]);
            on(&[GUN_ROLES]);
            assert_eq!([4, 7].map(gun_short), ["RUGER", "MOD RUGER"]);
            assert_eq!([9, 12, 8].map(gun_short), ["MOSSBERG", "MOD MOSSBERG", "ITHACA"]);

            assert_eq!(own_fits(true, true, |_, _| true),
                       ["UZI, FN FAL, SHARPS,", "WINCHESTER 66, PYTHON, THOMPSON,", "MP5, SAWED-OFF, REMINGTON 700,", "STEYR AUG"]);
            let rows = |t: u8| own_fit_rows(move |k, _| k == t).map(|r| row_text(&r)).collect::<Vec<_>>();
            let (uzi, single) = (UZI_TYPE, UZI_TYPE + 2);
            for (ids, want) in [(&[][..], [0, 0]), (&[GUN_ROLES, BURST], [1, 0]), (&[GUN_ROLES, MORE_GUNS], [0, 1]), (&[GUN_ROLES, BURST, MORE_GUNS], [1, 1])] {
                on(ids);
                assert_eq!([rows(uzi).len(), rows(single).len()], want, "{ids:?}");
            }
            assert_eq!([rows(uzi), rows(single)], [["UZI"], ["SHARPS"]]);

            on(&[GUN_ROLES, BURST, MORE_GUNS, ATTACHMENTS]);
            if let Some((iso, exe)) = game() {
                let inv = crate::invdraw::inv_data_for(&iso, &exe, true).unwrap();
                assert_eq!((guns::row_fit(SILENCER, uzi), merged(&inv, SILENCER, uzi)), (Some(1), 0));
                assert!(merged(&inv, STEEL, uzi) > uzi);
            }

            // the cards of the ammo boxes and the MODS chips of our own guns by the merge table
            on(&[GUN_ROLES, BURST, MORE_GUNS]);
            if let Some((iso, exe)) = game() {
                let inv = crate::invdraw::inv_data_for(&iso, &exe, true).unwrap();
                let card = |t: u8| band_rows(&inv, t, 100, &Stats::default()).iter().map(row_text).collect::<Vec<_>>();
                let own: Vec<_> = (0x36..=0x3D).map(|t| card(t)[1..].join(" ")).collect();
                assert_eq!(own, ["SHARPS, WINCHESTER 66, PYTHON", "THOMPSON", "UZI, MP5", "PYTHON", "", "SAWED-OFF", "FN FAL, REMINGTON 700", "STEYR AUG"]);
                let mods: Vec<_> = (UZI_TYPE..UZI_TYPE + 11).map(|t| card(t).pop().unwrap().replace("MODS: ", "")).collect();
                let (both, none) = ("SILENCER SCOPE", "NONE");
                assert_eq!(mods, [both, "SCOPE", none, none, "SCOPE", "SCOPE", "SILENCER", both, none, "SCOPE", "SCOPE"]);
                // gun_attachments on: the table of c16288 (guns::fit) decides, the Sawed-off takes nothing
                on(&[GUN_ROLES, BURST, MORE_GUNS, ATTACHMENTS]);
                let mods: Vec<_> = (UZI_TYPE..UZI_TYPE + 11).map(|t| card(t).pop().unwrap().replace("MODS: ", "")).collect();
                let (all, scope, silencer) = ("SILENCER SCOPE STEEL", "SCOPE STEEL", "SILENCER STEEL");
                assert_eq!(mods, [all, scope, scope, scope, scope, scope, silencer, silencer, none, scope, all]);
            }

            let last = |c: i32| effect_notes_with(0x28, c, true, false).pop().unwrap();
            assert_eq!([last(9), last(10)].map(|n| (n.0 == "UNDER 10% COND: NO EFFECT", n.1)), [(true, true), (true, false)]);

            on(&[ammo::AMMO_TYPES]);
            let loaded = |k: u8| Info { entry: [3, 9, 92, 0, 0, 0, 0, 0, 0, ammo::IN_GUN + k, 0, 0], ..info(3, 9, 92) };
            assert_eq!(round_log(&loaded(ammo::AP)).unwrap(), "item card 92% LOADED: ARMOR PIERCING / EFFECT: 10% LESS DAMAGE, ARMOR STOPS HALF");
            assert_eq!(round_log(&info(0x5D, 1, 100)), None, "a rock has no round");
            assert_eq!([0x36, 0x39].map(plain_line), [Some("A SIX PACK OF .38-CALIBER AMMO"), Some("TEN BULLETS FOR A .357 MAGNUM")]);
        });
    }
}
