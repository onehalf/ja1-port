//! The inventory screen body (docs/spec/inventory.md "Drawing the screen (body)"): steps 1..14 of `body(S)`.
use crate::iso::Iso;
use crate::panel::{archive_member, pcx, popup_number, Painter, SlotEnv, PH, PW};
use crate::data::Tileset;
use crate::soldier::REC;
use std::collections::HashMap;
use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

/// Files and tables the screen needs besides the panel data (cached per (iso, exe)).
#[derive(Clone)]
pub struct InvData {
    /// DAT/MAIN.DAT in the game directory.
    pub main: Vec<u8>,
    /// The item type table (136 x 12 bytes) from JA.EXE.
    pub item_types: Vec<u8>,
    /// CD DAT/INV.DAT as loaded (offsetbank::load) and the place of every picture in it.
    pub inv: Vec<u8>,
    pub inv_off: Vec<usize>,
    /// EDT/INVQUOTE.EDT beside JA.EXE (the item texts, panel.md "Item info box"); empty when missing.
    pub quotes: Vec<u8>,
    /// The short item names (136 x 15 bytes, space-padded, NUL at byte 14) from JA.EXE (strategic.md "The A.I.M.
    /// screen", gear view).
    pub item_names: Vec<u8>,
    /// #85 item_stats (Insert #14300): JA.EXE weapon table (6 bytes per item), silencer loudness (17 bytes), absorb
    /// words (576 bytes) and the merge table (82 x 4: X, H, result, kind), as world.rs reads them.
    pub weapons: Vec<u8>,
    /// #123 mod `gun_roles`: the tables and the gun texts are the changed ones (Insert #16242).
    pub roles: bool,
    pub silencer: Vec<u8>,
    pub absorb: Vec<u8>,
    pub merge: Vec<u8>,
}

pub(crate) const ITEM_TYPES_AT: usize = 0xDBE9C;
const ITEM_TYPES_LEN: usize = 1632;
const ITEM_NAMES_AT: usize = 0xDDB93;
const ITEM_NAMES_LEN: usize = 136 * 15;

/// Mod merc_perks balls (Insert #14788, #14893 part 2): appends the three ball type rows (the rock row 0x5D with byte
/// 4 = the ball's item number, ja1logic::perks::ball_rows) to a retail item table of 136 rows; the rules read rows
/// 136..138 only with the mod on.
pub(crate) fn add_ball_row(item_types: &mut Vec<u8>) {
    if item_types.len() != ja1logic::perks::RETAIL_ITEM_TYPES * 12 {
        return;
    }
    let r = 12 * ja1logic::perks::ROCK as usize;
    for row in ja1logic::perks::ball_rows(&item_types[r..r + 12]) {
        item_types.extend_from_slice(&row);
    }
}

/// Baseball inventory picture, look A of #76 c14746 (16 x 16, 00 = clear, 0x17 = shadow as in the rock picture).
#[rustfmt::skip]
const BALL_ART: [u8; 256] = [
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x67, 0x67, 0x67, 0x68, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x67, 0x73, 0x67, 0x67, 0x68, 0x68, 0x76, 0x6A, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x67, 0x73, 0x67, 0x68, 0x68, 0x68, 0x76, 0x6A, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x67, 0x67, 0x67, 0x73, 0x68, 0x68, 0x76, 0x69, 0x69, 0x6B, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x67, 0x67, 0x68, 0x73, 0x68, 0x69, 0x76, 0x69, 0x6A, 0x6B, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x67, 0x68, 0x68, 0x76, 0x69, 0x69, 0x76, 0x6A, 0x6A, 0x6B, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x68, 0x68, 0x68, 0x76, 0x69, 0x69, 0x76, 0x6A, 0x6A, 0x6C, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x68, 0x76, 0x69, 0x69, 0x6A, 0x6A, 0x76, 0x6C, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x6A, 0x76, 0x69, 0x6A, 0x6A, 0x6A, 0x76, 0x6C, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x17, 0x17, 0x6B, 0x6B, 0x6B, 0x6C, 0x17, 0x17, 0x17, 0x17, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

/// Worn baseball inventory picture (Insert #14893 part 2), look B of #76 c14746 (grid `B`, 16 x 16, 0x17 = shadow).
#[rustfmt::skip]
const WORN_ART: [u8; 256] = [
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x29, 0x29, 0x29, 0x2A, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x29, 0x75, 0x29, 0x29, 0x2A, 0x2A, 0x77, 0x2C, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x29, 0x75, 0x29, 0x2A, 0x2C, 0x2A, 0x77, 0x2C, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x29, 0x29, 0x29, 0x75, 0x2A, 0x2A, 0x77, 0x2B, 0x2B, 0x2D, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x29, 0x2C, 0x2A, 0x75, 0x2A, 0x2B, 0x77, 0x2B, 0x2C, 0x2D, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x29, 0x2A, 0x2A, 0x77, 0x2B, 0x2B, 0x77, 0x2C, 0x2E, 0x2D, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x2A, 0x2A, 0x2A, 0x77, 0x2B, 0x2B, 0x77, 0x2C, 0x2C, 0x2E, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x2A, 0x77, 0x2B, 0x2D, 0x2C, 0x2C, 0x77, 0x2E, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x2C, 0x77, 0x2B, 0x2C, 0x2E, 0x2C, 0x77, 0x2E, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x17, 0x17, 0x2D, 0x2D, 0x2D, 0x2E, 0x17, 0x17, 0x17, 0x17, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

/// Spiked baseball inventory picture (Insert #14893 part 2), look S1 of #76 c14890 (grid `S1`, 16 x 16).
#[rustfmt::skip]
const SPIKED_ART: [u8; 256] = [
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x67, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x67, 0x00, 0x00, 0x00, 0x6A, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x6A, 0x00, 0x29, 0x6C, 0x29, 0x2A, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x29, 0x6C, 0x29, 0x29, 0x2A, 0x2A, 0x77, 0x2C, 0x00, 0x00, 0x67, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x29, 0x75, 0x29, 0x2A, 0x2C, 0x2A, 0x77, 0x2C, 0x00, 0x6A, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x29, 0x29, 0x29, 0x75, 0x2A, 0x2A, 0x77, 0x2B, 0x2B, 0x6C, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x29, 0x2C, 0x2A, 0x75, 0x2A, 0x2B, 0x77, 0x2B, 0x2C, 0x2D, 0x00, 0x00, 0x00,
    0x00, 0x67, 0x6A, 0x6C, 0x2A, 0x2A, 0x77, 0x2B, 0x2B, 0x77, 0x2C, 0x2E, 0x2D, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x2A, 0x2A, 0x2A, 0x77, 0x2B, 0x2B, 0x77, 0x2C, 0x2C, 0x2E, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x2A, 0x77, 0x2B, 0x2D, 0x2C, 0x2C, 0x77, 0x2E, 0x6C, 0x6A, 0x67, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x2C, 0x77, 0x2B, 0x2C, 0x2E, 0x2C, 0x77, 0x2E, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x17, 0x17, 0x2D, 0x2D, 0x2D, 0x2E, 0x17, 0x17, 0x17, 0x17, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

/// `t` in the +1 encoding of INVQUOTE.EDT (a blank stays), filled with 0 to `n` bytes.
fn enc(t: &str, n: usize) -> Vec<u8> {
    let mut v: Vec<u8> = t.bytes().map(|c| if c == b' ' { 0x20 } else { c + 1 }).collect();
    v.resize(n, 0);
    v
}

/// #123 mod `gun_roles` (Insert #16242): the full card text of each gun whose retail text no longer fits its numbers
/// (our own words, Insert #16326 part 1).
pub(crate) const ROLE_TEXTS: [(u8, &str); 12] = [
    (1, "A small .38 revolver by Smith & Wesson. It is compact, it has a six-cartridge chamber, and it never jams. Its shots are weak, so it is only good at short range."),
    (2, "A .45 pistol by Colt with a six-bullet clip. It hits hard at short range. It shoots faster and a little farther than the .38 revolver."),
    (5, "A Colt .45 with a hand-made barrel extension. It is more accurate than the plain pistol, and it hits much harder. No other gun with .45 ammo hits as hard with one shot."),
    (4, "A .357 combat revolver by Ruger, with a short barrel and a ten-bullet chamber. It never jams, and it hits harder than any other plain handgun."),
    (7, "A Ruger GP100 with a hand-made barrel extension. It is more accurate than the plain gun, it hits harder, and it never jams."),
    (8, "A pump-action shotgun that holds six shells of 12 gauge. One shot fires four pellets that spread out and can hit more than one person. It is made for very short range."),
    (9, "A black combat shotgun that holds six shells of 12 gauge. One shot fires three pellets that spread out. It shoots faster and farther than the Ithaca 37, but each pellet is weaker."),
    (12, "A Mossberg 590 with a hand-made barrel extension. It is more accurate than the plain shotgun, and it hits harder. One shot fires three pellets that spread out."),
    (10, "A 7.62mm rifle, made in China as a copy of the M14. Its clip holds twenty cartridges. It fires slow, hard shots. It takes more time to raise than an M16, but it has a longer range."),
    (11, "A Colt AR-15 rifle in .223-caliber that fires one shot at a time. Its clip holds twenty cartridges. It is fast at middle range, but an M14 hits harder and farther."),
    (13, "An M14 with a hand-made barrel extension. It is more accurate than the plain rifle, it hits harder, and it has a longer range. Its shots are slow and hard."),
    (14, "A Colt AR-15 with a hand-made barrel extension. It is more accurate than the plain rifle, and it hits harder. It is fast at middle range."),
];

/// With `gun_roles` five retail guns have a real name too (Insert #16420 part 2), 14 characters at most: the same name
/// on the card (`quotes`) and in the short table (`item_names`: the A.I.M. gear page, Micky's panel).
pub(crate) const ROLE_NAMES: [(u8, &str); 5] =
    [(4, "Ruger GP100"), (7, "Mod. Ruger"), (8, "Ithaca 37"), (9, "Mossberg 590"), (12, "Mod. Mossberg")];

/// #123 mod `attachments` (Insert #16340 part 2): the Modified Mossberg has a tight barrel then.
pub(crate) const TIGHT_TEXT: (u8, &str) = (ja1logic::guns::MOD_COMBAT, "A Mossberg 590 with a hand-made tight barrel. It is more accurate than the plain shotgun, it hits harder, and it shoots farther. One shot fires three pellets that stay close together.");

/// Put `ROLE_TEXTS` and `ROLE_NAMES` into the item texts (270 bytes per item: name 30, text 240); `tight` = `TIGHT_TEXT`.
fn role_quotes(quotes: &mut [u8], tight: bool) {
    for (t, name) in ROLE_NAMES {
        let at = t as usize * 270;
        if let Some(r) = quotes.get_mut(at..at + 30) {
            r.copy_from_slice(&enc(name, 30));
        }
    }
    for (t, text) in ROLE_TEXTS.into_iter().chain(tight.then_some(TIGHT_TEXT)) {
        let at = t as usize * 270 + 30;
        if let Some(r) = quotes.get_mut(at..at + 240) {
            r.copy_from_slice(&enc(text, 240));
        }
    }
}

/// `ROLE_NAMES` in the short table (15 bytes per item).
fn role_item_names(names: &mut [u8]) {
    for (t, name) in ROLE_NAMES {
        let at = t as usize * 15;
        if let Some(r) = names.get_mut(at..at + 15) {
            r.fill(0);
            r[..name.len()].copy_from_slice(name.as_bytes());
        }
    }
}

/// The three balls (Insert #14788, #14893 part 2): their pictures as INV.DAT pictures 136..138 (BALL_PIC.., picture_size
/// = 16 wide). The CD bank holds 118 pictures: the places 118..135 get an offset past the image (picture() draws
/// nothing there).
pub(crate) fn add_ball_picture(inv: &mut Vec<u8>, inv_off: &mut Vec<usize>) {
    let at = ja1logic::perks::BALL_PIC as usize;
    if inv_off.len() > at {
        return;
    }
    inv_off.resize(at, usize::MAX / 2);
    for art in [&BALL_ART, &WORN_ART, &SPIKED_ART] {
        inv_off.push(inv.len());
        inv.extend_from_slice(art);
    }
}

/// The balls (Insert #14788, #14893 part 2): name and item box text (book words, like the INVQUOTE.EDT rows), in item
/// order 0x88, 0x89, 0x8A.
pub(crate) const BALL_NAME: &str = "Baseball";
pub(crate) const BALL_TEXT: &str = "A baseball. Throws straight and hard.";
pub(crate) const BALL_QUOTES: [(&str, &str); 3] = [(BALL_NAME, BALL_TEXT),
    ("Worn baseball", "Scuffed, the seams torn. Still flies true."),
    ("Spiked baseball", "A baseball with nails driven through it.")];

/// Baseball: appends its INVQUOTE.EDT record (270 bytes: name 30, text 240, +1 encoding, space stored as 0x20) to a
/// retail file of 136 records; an empty or other-sized file stays as it is.
pub(crate) fn add_ball_quote(quotes: &mut Vec<u8>) {
    if quotes.len() != ja1logic::perks::RETAIL_ITEM_TYPES * 270 {
        return;
    }
    for (name, text) in BALL_QUOTES {
        quotes.extend(enc(name, 30));
        quotes.extend(enc(text, 240));
    }
}

/// #123 mod `burst` (Insert #16242 part 3): name and card text of the Uzi (our own words, not the Deadly Games text).
pub(crate) const UZI_TEXT: &str = "An Israeli-made submachine gun with a fifteen-cartridge clip. It takes 9mm ammo. It shoots as far as a Beretta, but its shots are a little weaker. Key B sets it to bursts of three.";

/// #123 mod `more_guns` (Insert #16297 part 3): the card texts of the other guns of ja1logic guns::GUNS, by gun id. Both
/// rows of the Python share one text.
pub(crate) const GUN_TEXTS: [(u8, &str); 9] = [
    (12, "A Belgian battle rifle with a pistol grip and a twenty-cartridge clip. It takes M14 ammo. It hits harder than an M14 and shoots faster, but it has a shorter range. Key B sets it to bursts of three."),
    (1, "An old single-shot rifle that is loaded by hand after each shot, so its shots are slow. It takes .38 ammo, and one box is good for six shots. It is accurate, and it hits hard for a .38."),
    (2, "A lever-action rifle with a brass frame and a six-cartridge magazine. It takes .38 ammo. It shoots farther than any revolver, it is easy to aim, and it takes little time to raise."),
    (3, "A big Colt revolver with a long barrel. It is easy to aim, and it never jams. It takes .38 ammo for six shots, or .357 ammo for ten harder shots."),
    (4, "A heavy submachine gun with two grips and a six-cartridge clip. It takes .45 ammo. Each shot hits hard at short range, and it stays steady in a burst. Key B sets it to bursts of three."),
    (6, "A German submachine gun with a fifteen-cartridge clip, used by police. It takes 9mm ammo. It is easy to aim, it stays steady in a burst, and it is good up to middle range. Key B sets it to bursts of three."),
    (7, "An Ithaca 37 with most of its barrel and stock cut off. It takes 12 gauge ammo. One shot fires four pellets that spread out wide. It is fast to raise, but it is only good at very short range."),
    (8, "A bolt-action rifle with a twenty-cartridge clip. It takes M14 ammo. It is accurate and hits very hard at long range, but it is slow to raise and slow to shoot."),
    (9, "An Austrian rifle with the clip behind the grip. It takes M16 ammo, twenty cartridges. It is as fast as an M16, shoots as far, and one shot hits harder. Key B sets it to bursts of three, which are strong at close range."),
];

/// #123 mod `attachments` (Insert #16340 part 2): the card texts of the Modified guns (guns::MODS), by gun id. The
/// Sawed-off takes no steel.
pub(crate) const MOD_TEXTS: [(u8, &str); 10] = [
    (12, "An FN FAL with a hand-made steel piece at the muzzle and a twenty-cartridge clip. It takes M14 ammo. It has no recoil, so all shots of a burst are as accurate as the first. Key B sets it to bursts of three."),
    (5, "An Uzi with a hand-made steel piece at the muzzle and a fifteen-cartridge clip. It takes 9mm ammo. It has no recoil, so all shots of a burst are as accurate as the first. Key B sets it to bursts of three."),
    (1, "A Sharps with a hand-made barrel extension. It takes .38 ammo, and one box is good for six shots. It hits harder and shoots farther than the plain rifle, but its shots are still slow."),
    (2, "A Winchester 66 with a hand-made barrel extension and a six-cartridge magazine. It takes .38 ammo. It hits harder and shoots farther than the plain rifle, and it takes little time to raise."),
    (3, "A Python with a longer, hand-made barrel. It hits harder and shoots a little farther than the plain gun, and it never jams. It takes .38 ammo for six shots, or .357 ammo for ten harder shots."),
    (4, "A Thompson with a hand-made steel piece at the muzzle and a six-cartridge clip. It takes .45 ammo. It has no recoil, so all shots of a burst are as accurate as the first. Key B sets it to bursts of three."),
    (6, "An MP5 with a hand-made steel piece at the muzzle and a fifteen-cartridge clip. It takes 9mm ammo. It has no recoil, so all shots of a burst are as accurate as the first. Key B sets it to bursts of three."),
    (8, "A Remington 700 with a hand-made barrel extension and a twenty-cartridge clip. It takes M14 ammo. No other gun hits as hard or shoots as far with one shot, but it is slow to raise and slow to shoot."),
    (9, "A Steyr AUG with a hand-made steel piece at the muzzle and a twenty-cartridge clip. It takes M16 ammo. It has no recoil, so all shots of a burst are as accurate as the first. Key B sets it to bursts of three."),
    (10, "An Ithaca 37 with a hand-made tight barrel. It takes 12 gauge ammo. One shot fires four pellets that stay close together, so more of them hit the same person, and it shoots farther than the plain shotgun."),
];

/// A member of DAT/DGGUNS.DAT in the game folder `dir` (dgconvert.rs writes it from the player's own Deadly Games).
pub(crate) fn gun_member(dir: &Path, member: &str) -> Option<Vec<u8>> {
    let f = crate::iso::find_any_case(dir, crate::dgconvert::GUNS_FILE)?;
    archive_member(&crate::datacache::file(&f).ok()?, member).ok()
}

/// The INV.DAT picture of the .38 ammo (item 54 only).
pub(crate) const BOX38_PIC: usize = 39;

/// #123 mod `ammo_art` (Insert #16242 part 7): the .38 box as an open box with rounds and two loose ones (30 x 16, only
/// colours of the retail picture; 00 = clear, 0x17 = shadow).
#[rustfmt::skip]
const BOX38_ART: [u8; 480] = [
    0x00, 0x00, 0x00, 0x00, 0x4C, 0x4C, 0x4B, 0x4C, 0x4C, 0x4C, 0x4C, 0x4C, 0x4B, 0x4C, 0x4C, 0x4C, 0x4C, 0x4B, 0x4C, 0x4C, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x4B, 0x53, 0x53, 0x53, 0x53, 0x53, 0x53, 0x53, 0x53, 0x53, 0x53, 0x53, 0x53, 0x53, 0x53, 0x53, 0x4C, 0x47, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x4C, 0xEC, 0xF0, 0x53, 0xEC, 0xF0, 0x53, 0xEC, 0xF0, 0x53, 0xEC, 0xF0, 0x53, 0xEC, 0xF0, 0x53, 0x4C, 0x47, 0x48, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x4B, 0x53, 0xEF, 0x14, 0x53, 0xEF, 0x14, 0x53, 0xEF, 0x14, 0x53, 0xEF, 0x14, 0x53, 0xEF, 0x14, 0x4C, 0x48, 0x49, 0x48, 0x17, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x4C, 0xEC, 0xF0, 0x53, 0xEC, 0xF0, 0x53, 0xEC, 0xF0, 0x53, 0xEC, 0xF0, 0x53, 0xEC, 0xF0, 0x53, 0x4B, 0x49, 0x48, 0x49, 0x17, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x4B, 0x53, 0xEF, 0x14, 0x53, 0xEF, 0x14, 0x53, 0xEF, 0x14, 0x53, 0xEF, 0x14, 0x53, 0xEF, 0x14, 0x4C, 0x48, 0x49, 0x4A, 0x49, 0x17, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x44, 0x47, 0x46, 0x44, 0x47, 0x46, 0x46, 0x44, 0x47, 0x46, 0x47, 0x46, 0x44, 0x47, 0x46, 0x44, 0x47, 0x48, 0x49, 0x49, 0x48, 0x17, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x48, 0x49, 0x4A, 0x4A, 0x48, 0x49, 0x4A, 0x49, 0x4A, 0x48, 0x49, 0x4A, 0x4A, 0x49, 0x4A, 0x48, 0x49, 0x47, 0x4A, 0x49, 0x4C, 0x17, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x49, 0x4A, 0x49, 0x48, 0x4A, 0x49, 0x49, 0x4A, 0x4A, 0x49, 0x48, 0x49, 0x4A, 0x49, 0x49, 0x4A, 0x4A, 0x47, 0x49, 0x4A, 0x49, 0x17, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x4A, 0x49, 0x4A, 0x49, 0x49, 0x48, 0x49, 0x4A, 0x49, 0x4A, 0x49, 0x49, 0x4A, 0x48, 0x49, 0x49, 0x4A, 0x48, 0x49, 0x4A, 0x4B, 0x17, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x49, 0x4A, 0x48, 0x49, 0x4A, 0x49, 0x4A, 0x49, 0x49, 0x48, 0x4A, 0x49, 0x49, 0x4A, 0x49, 0x4A, 0x49, 0x47, 0x49, 0x4C, 0x17, 0x17, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x4A, 0x49, 0x49, 0x4A, 0x49, 0x4A, 0x48, 0x49, 0x4A, 0x49, 0x4A, 0x49, 0x49, 0x4A, 0x48, 0x49, 0x4A, 0x4B, 0x4C, 0x17, 0x17, 0xF2, 0xEF, 0xEC, 0xF0, 0xF2, 0x00, 0x00, 0x00,
    0x00, 0x49, 0x4A, 0x4A, 0x49, 0x49, 0x4A, 0x4A, 0x49, 0x49, 0x4A, 0x4A, 0x49, 0x4A, 0x49, 0x49, 0x4A, 0x49, 0x48, 0x4C, 0x17, 0xFC, 0xFA, 0xFA, 0xF3, 0xF3, 0xFC, 0x17, 0x00, 0x00,
    0x00, 0x4B, 0x4C, 0x4A, 0x49, 0x4C, 0x4B, 0x4C, 0x49, 0x4A, 0x4C, 0x4B, 0x49, 0x4A, 0x4C, 0x4C, 0x4B, 0x49, 0x4C, 0x17, 0xF2, 0xEF, 0xEC, 0xF0, 0xF2, 0x17, 0x17, 0x17, 0x00, 0x00,
    0x00, 0x50, 0x50, 0x4C, 0x50, 0x50, 0x4C, 0x50, 0x50, 0x4C, 0x50, 0x50, 0x4C, 0x50, 0x50, 0x4C, 0x50, 0x50, 0x50, 0xFC, 0xFA, 0xFA, 0xF3, 0xF3, 0xFC, 0x17, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x17, 0x00, 0x00, 0x00, 0x00,
];

/// Put `BOX38_ART` in the place of the retail .38 picture; a bank that is too short stays as it is.
fn box38_picture(inv: &mut [u8], inv_off: &[usize]) {
    let Some(&at) = inv_off.get(BOX38_PIC) else { return };
    if let Some(r) = inv.get_mut(at..at + BOX38_ART.len()) {
        r.copy_from_slice(&BOX38_ART);
    }
}

/// The guns of ours as item rows 139 and up (ja1logic guns::GUNS), after the balls: the rows of the base gun with their
/// own numbers, name and text. The pictures follow in gunart::add_pictures. Other-sized tables stay as they are.
fn add_guns(d: &mut InvData) {
    use ja1logic::guns::{rows, UZI_TYPE};
    let first = UZI_TYPE as usize;
    if d.item_types.len() != 12 * first || d.weapons.len() < 6 * (first + rows().count()) {
        return;
    }
    let (quotes, names) = (d.quotes.len() == 270 * first, d.item_names.len() == 15 * first);
    for (k, g) in rows().enumerate() {
        let (t, b) = (first + k, g.base as usize);
        d.item_types.extend_from_within(12 * b..12 * b + 12);
        d.item_types[12 * t + 11] = g.range;
        d.weapons.copy_within(6 * b..6 * b + 6, 6 * t);
        (d.weapons[6 * t + 2], d.weapons[6 * t + 3], d.weapons[6 * t + 5]) = (g.extra_ap, g.speed, g.damage);
        if quotes {
            // (the 15-byte name has no room for the space where the card splits a wide name)
            d.quotes.extend(enc(&g.name.replace("Mod.W", "Mod. W"), 30));
            let of = |l: &[(u8, &'static str)]| l.iter().find(|x| x.0 == g.id).map(|x| x.1);
            let steel = of(&MOD_TEXTS).filter(|_| k >= ja1logic::guns::GUNS.len());
            let text = steel.or(of(&GUN_TEXTS)).unwrap_or(UZI_TEXT);
            d.quotes.extend(enc(text, 240));
        }
        if names {
            let mut n = g.name.as_bytes().to_vec();
            n.resize(15, 0);
            d.item_names.extend(n);
        }
    }
}

/// #123 mod `gun_kit` (Insert #16340 part 3): the card text of the gun kit.
pub(crate) const KIT_TEXT: &str = "A green case with a brush, a rag and oil. Put it on a worn or jammed gun in the hand: the condition rises to 75 and the jam clears. It works once, and not during a fight.";

/// The gun kit as item row `guns::KIT_ROW`, after the guns: the rows of the oil can with its own name, text and picture.
fn add_kit(d: &mut InvData) {
    use ja1logic::guns::{KIT_BASE, KIT_ROW};
    let (t, b) = (KIT_ROW as usize, KIT_BASE as usize);
    if d.item_types.len() != 12 * t || d.weapons.len() < 6 * (t + 1) {
        return;
    }
    d.item_types.extend_from_within(12 * b..12 * b + 12);
    d.weapons.copy_within(6 * b..6 * b + 6, 6 * t);
    if d.quotes.len() == 270 * t {
        d.quotes.extend(enc("Gun Kit", 30));
        d.quotes.extend(enc(KIT_TEXT, 240));
    }
    if d.item_names.len() == 15 * t {
        let mut n = b"Gun Kit".to_vec();
        n.resize(15, 0);
        d.item_names.extend(n);
    }
    crate::gunart::add_kit_picture(d);
}

fn bad(m: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, m.to_string())
}

impl InvData {
    fn load(iso: &mut Iso, exe_path: &str, roles: bool, ammo_art: bool, gun_art: bool, tight: bool) -> io::Result<InvData> {
        let dir = Path::new(exe_path).parent().map(|p| p.to_path_buf()).unwrap_or_default();
        let main = crate::datacache::read(crate::config::faces_main(&dir))?;
        let exe = crate::datacache::read(exe_path)?;
        let mut item_types = exe.get(ITEM_TYPES_AT..ITEM_TYPES_AT + ITEM_TYPES_LEN).ok_or_else(|| bad("JA.EXE too short"))?.to_vec();
        add_ball_row(&mut item_types);
        let item_names = exe.get(ITEM_NAMES_AT..ITEM_NAMES_AT + ITEM_NAMES_LEN).ok_or_else(|| bad("JA.EXE too short"))?.to_vec();
        let tab = |at: usize, n: usize| exe.get(at..at + n).map(|b| b.to_vec()).ok_or_else(|| bad("JA.EXE too short"));
        let (mut weapons, silencer, absorb, merge) = (tab(900309, 1536)?, tab(892836, 17)?, tab(892866, 576)?, tab(899918, 328)?);
        let file = iso.read("DAT/INV.DAT")?;
        let loaded = crate::offsetbank::load(Some(&file), crate::offsetbank::INV_MAX)
            .map_err(|_| bad("INV.DAT does not load"))?;
        let (mut inv, mut inv_off) = (loaded.image, loaded.entries);
        if ammo_art {
            box38_picture(&mut inv, &inv_off);
        }
        add_ball_picture(&mut inv, &mut inv_off);
        // SPEC GAP: a missing INVQUOTE.EDT gives empty item texts. The name is tried as given and in lower case.
        let quotes = ["EDT/INVQUOTE.EDT", "edt/invquote.edt", "EDT/invquote.edt", "edt/INVQUOTE.EDT"]
            .iter().find_map(|n| crate::datacache::read(dir.join(n)).ok()).unwrap_or_default();
        let mut quotes = quotes;
        add_ball_quote(&mut quotes);
        if roles {
            ja1logic::guns::apply_roles(&mut item_types, &mut weapons, tight);
            role_quotes(&mut quotes, tight);
        }
        let mut item_names = item_names;
        if item_names.len() == ITEM_NAMES_LEN {
            for (name, _) in BALL_QUOTES {
                let mut n = name.as_bytes().to_vec();
                n.resize(15, 0);
                item_names.extend_from_slice(&n);
            }
        }
        let mut d = InvData { main, item_types, inv, inv_off, quotes, item_names, weapons, roles, silencer, absorb, merge };
        if roles {
            role_item_names(&mut d.item_names);
        }
        add_guns(&mut d);
        crate::gunart::add_pictures(&mut d, ["UZI.PIC", "UZIMOD.PIC"].map(|m| gun_member(&dir, m)), gun_member(&dir, "SNAKE.PIC"));
        add_kit(&mut d);
        if gun_art {
            crate::gunart::redraw_retail(&mut d);
        }
        Ok(d)
    }
}

/// Disc image, JA.EXE, switch `gun_roles`, switch `ammo_art`, switch `gun_art`.
/// and switch `attachments` (the range of the Modified Mossberg).
type InvKey = (String, String, bool, bool, bool, bool);

fn inv_cache() -> &'static Mutex<HashMap<InvKey, Arc<InvData>>> {
    static C: OnceLock<Mutex<HashMap<InvKey, Arc<InvData>>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn inv_data(iso_path: &str, exe_path: &str) -> Result<Arc<InvData>, i32> {
    inv_data_for(iso_path, exe_path, ja1logic::guns::roles_on())
}

/// `inv_data` with the switch `gun_roles` given.
pub fn inv_data_for(iso_path: &str, exe_path: &str, roles: bool) -> Result<Arc<InvData>, i32> {
    use crate::config::read;
    let (ammo, gun) = (read::ammo_art(read::var("JA1_AMMO_ART").as_deref()), read::gun_art(read::var("JA1_GUN_ART").as_deref()));
    inv_data_with(iso_path, exe_path, roles, ammo, gun)
}

/// `inv_data` with the switches `gun_roles`, `ammo_art` and `gun_art` given.
pub(crate) fn inv_data_with(iso_path: &str, exe_path: &str, roles: bool, ammo_art: bool, gun_art: bool) -> Result<Arc<InvData>, i32> {
    let tight = ja1logic::guns::attach_on();
    let key = (iso_path.to_string(), exe_path.to_string(), roles, ammo_art, gun_art, tight);
    if let Some(d) = inv_cache().lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
        return Ok(d.clone());
    }
    let mut iso = Iso::open(iso_path).map_err(|_| crate::E_FILE)?;
    let d = Arc::new(InvData::load(&mut iso, exe_path, roles, ammo_art, gun_art, tight).map_err(|_| crate::E_FILE)?);
    inv_cache().lock().unwrap_or_else(|e| e.into_inner()).insert(key, d.clone());
    Ok(d)
}

/// World and front-end values of one drawing.
pub struct InvEnv<'a> {
    /// Record index of S.
    pub rec: usize,
    pub selected: u8,
    pub combat: u8,
    pub opt: u8,
    pub speaker: u8,
    pub hover: u8,
    pub ap_warned: [u8; 8],
    pub faces: &'a [u8],
    pub tileset: &'a Tileset,
    pub sector: u8,
    pub enemies: u8,
    pub blink: u8,
    pub sight: [u8; 8],
    pub small_panel: i32,
    pub time_w: i32,
    pub tiles: &'a [u8],
    pub ground: &'a [u8],
    /// #73 mod `stat_tips`: agility, dexterity, wisdom points S lost today (red numbers in the stat box); [0; 3] = off.
    pub lost: [i32; 3],
}

pub struct InvOut {
    pub armour: i32,
    pub load_result: i32,
    pub blink: u8,
    pub drawn: u8,
    pub item_rects: [u8; 56],
}

/// The inventory table of the item rects (x, y) (SetItemRects? 0x4AAB0 copies it to 0x949F2).
const RECTS: [(i32, i32); 14] = [
    (59, 108),
    (154, 124),
    (112, 43),
    (59, 66),
    (151, 63),
    (59, 87),
    (208, 53),
    (208, 72),
    (208, 91),
    (208, 110),
    (208, 129),
    (208, 148),
    (59, 128),
    (110, 150),
];

const BOX_X: [i32; 7] = [0, 49, 94, 139, 184, 229, 272];
const PIC_X: [i32; 7] = [1, 49, 94, 139, 184, 229, 273];
const SHOWN: [usize; 7] = [0, 7, 8, 9, 10, 11, 1];
pub(crate) const BUTTONS: [(i32, &[u8]); 6] = [(49, b"done"), (86, b"trav"), (123, b"inv"), (160, b"map"), (197, b"opt"), (234, b"abort")];

fn s8(v: u8) -> i32 {
    v as i8 as i32
}

fn rd16(r: &[u8], o: usize) -> i32 {
    i16::from_le_bytes([r[o], r[o + 1]]) as i32
}

impl InvData {
    pub(crate) fn ib(&self, t: u8, i: usize) -> u8 {
        // SPEC GAP: an item type past the 136-entry table reads 0.
        self.item_types.get(12 * t as usize + i).copied().unwrap_or(0)
    }

    /// The picture of an item entry with type `t` and byte +8 `b8` (an Uzi has its own).
    pub(crate) fn pic(&self, t: u8, b8: u8) -> u8 {
        self.ib(ja1logic::guns::shown(t, b8), 4)
    }
}

/// Load a MAIN.DAT member into the panel buffer at (x, y); 0 = loaded, -1 = no such member.
pub(crate) fn load_pcx(p: &mut Painter, d: &InvData, name: &str, x: i32, y: i32) -> i32 {
    // SPEC GAP: a member that is present but not a readable PCX counts as missing (-1).
    let Ok(m) = archive_member(&d.main, name) else { return -1 };
    let Ok((w, h, px)) = pcx(&m) else { return -1 };
    for r in 0..h as i32 {
        for c in 0..w as i32 {
            p.put(x + c, y + r, px[r as usize * w + c as usize]);
        }
    }
    0
}

/// Copy a w x h block of the sheet to (x, y); all pixels written.
fn copy_sheet(p: &mut Painter, sx: i32, sy: i32, w: i32, h: i32, x: i32, y: i32) {
    for r in 0..h {
        for c in 0..w {
            let v = p.sheet(sx + c, sy + r);
            p.put(x + c, y + r, v);
        }
    }
}

/// A w x h block of the sheet remapped with table 0 (written unless the result is 0).
fn remap_sheet(p: &mut Painter, sx: i32, sy: i32, w: i32, h: i32, x: i32, y: i32) {
    for r in 0..h {
        for c in 0..w {
            let v = p.table0[p.sheet(sx + c, sy + r) as usize];
            if v != 0 {
                p.put(x + c, y + r, v);
            }
        }
    }
}

fn darken_rect(p: &mut Painter, x: i32, y: i32, w: i32, h: i32) {
    for r in 0..h {
        for c in 0..w {
            if let Some(v) = p.get(x + c, y + r) {
                let n = p.table29[v as usize];
                p.put(x + c, y + r, n);
            }
        }
    }
}

pub(crate) fn number(p: &mut Painter, v: i32, digits: usize, x: i32, y: i32, fg: u8, sh: u8, font: usize) {
    let mut s = v.to_string().into_bytes();
    while s.len() < digits {
        s.insert(0, b'^');
    }
    p.text(&s, x, y, false, fg, sh, font);
}

/// Item picture `pic` size class: width and x offset in the 42-column cursor buffer (PictureSize? 0x46AE4: id <= 20
/// -> 42/0, <= 90 -> 30/6, else 16/13).
pub fn picture_size(pic: u8) -> (usize, i32) {
    let w = if pic <= 20 { 42 } else if pic <= 90 { 30 } else { 16 };
    let dx = match w {
        42 => 0,
        30 => 6,
        _ => 13,
    };
    (w, dx)
}

/// `picture_size` with the port's own pictures 139 and up (gunart.rs): the width of a gun.
pub(crate) fn drawn_size(pic: u8) -> (usize, i32) {
    if pic >= ja1logic::guns::UZI_TYPE { (crate::gunart::WIDE, 0) } else { picture_size(pic) }
}

/// Item picture `pic` at (x, y) as the A.I.M. gear view draws it (strategic.md "The A.I.M. screen"): colour 0 is
/// clear, colour 0x17 (the shadow) darkens the pixel under it with `dark`, every other colour goes through table 0.
pub(crate) fn picture_shadow(p: &mut Painter, d: &InvData, pic: u8, x: i32, y: i32, dark: &[u8; 256]) {
    let (w, dx) = drawn_size(pic);
    let Some(&at) = d.inv_off.get(pic as usize) else { return };
    let Some(px) = d.inv.get(at..at + 16 * w) else { return };
    for r in 0..16 {
        for col in 0..w {
            let (cx, cy) = (x + dx + col as i32, y + r as i32);
            match px[r * w + col] {
                0 => {}
                0x17 => {
                    if let Some(v) = p.get(cx, cy) {
                        p.put(cx, cy, dark[v as usize]);
                    }
                }
                c => {
                    let v = p.table0[c as usize];
                    p.put(cx, cy, v);
                }
            }
        }
    }
}

/// Condition bar (value v) at (x, y).
pub(crate) fn cond_bar(p: &mut Painter, v: i32, x: i32, y: i32) {
    let h = 10 - v / 10;
    // h < 0 (v >= 110): a stop point (the original's copy runs off memory); nothing is drawn then.
    if h > 0 {
        copy_sheet(p, 266, 65, 2, h, x, y);
    }
}

/// Item picture `pic` at (x, y) with colour c.
pub(crate) fn picture(p: &mut Painter, d: &InvData, pic: u8, x: i32, y: i32, c: u8) {
    let (w, dx) = drawn_size(pic);
    // SPEC GAP: a picture past the bank, or one cut short by the file end, is not drawn.
    let Some(&at) = d.inv_off.get(pic as usize) else { return };
    let Some(px) = d.inv.get(at..at + 16 * w) else { return };
    let old = p.table0[0x17];
    p.table0[0x17] = c;
    for r in 0..16 {
        for col in 0..w {
            let v = p.table0[px[r * w + col] as usize];
            if v != 0 {
                p.put(x + dx + col as i32, y + r as i32, v);
            }
        }
    }
    p.table0[0x17] = old;
}

pub(crate) fn pocket_missing(s: &[u8], e: usize) -> bool {
    let need = match e {
        7 | 8 => 0x32,
        9 => 0x33,
        10 => 0x34,
        11 => 0x35,
        _ => return false,
    };
    s[0x17A] < 8 && s[0x48] < need
}

/// Armour rating (ai.md "Armour").
pub(crate) fn armour(s: &[u8]) -> i32 {
    let cdiv = |a: i32, b: i32| a / b;
    let mut sum = 0;
    for (o, tab) in [
        (0x3Cusize, &[(0x2Du8, 20), (0x2E, 30), (0x2F, 40), (0x30, 60)][..]),
        (0x18, &[(0x23, 5), (0x24, 7), (0x25, 10), (0x26, 15)][..]),
        (0x48, &[(0x31, 20)][..]),
    ] {
        if let Some(&(_, val)) = tab.iter().find(|&&(t, _)| t == s[o]) {
            sum += cdiv(s8(s[o + 2]) * val, 100);
        }
    }
    sum
}

/// The item place k of the soldier whose record starts at `sb`.
/// `rects` = the current item places table; `tiles` / `ground` are read for place 13 only.
pub(crate) fn item_place(p: &mut Painter, d: &InvData, rects: &[(i32, i32); 14], tiles: &[u8], ground: &[u8],
                         so: &mut [u8], sb: usize, k: usize) {
    item_place_drawn(p, d, rects, tiles, ground, so, sb, k);
    // Extra X10 fixed_perks (Insert #14269 todo 3): the inventory screen hand places of a relentless merc whose lock
    // holds draw dark (the game's darken table, as a missing pocket place); only the inventory screen (RECTS).
    if k < 2 && *rects == RECTS && ja1logic::ai::perk_hands_locked(so, sb / REC) {
        let (x, y) = rects[k];
        darken_rect(p, x, y, HAND_W, HAND_H);
    }
}

/// The size of a hand place box (element 0x30) darkened by the fixed_perks lock.
const HAND_W: i32 = 52;
const HAND_H: i32 = 18;

#[allow(clippy::too_many_arguments)]
fn item_place_drawn(p: &mut Painter, d: &InvData, rects: &[(i32, i32); 14], tiles: &[u8], ground: &[u8],
                    so: &mut [u8], sb: usize, k: usize) {
    let (x, y) = rects[k];
    let (c0, bg, bar_y, dy) = if k < 7 { (10u8, 0x30usize, y + 4, 1) } else { (0xE2u8, 0x31usize, y + 5, 2) };
    let bar_x = x + 46;
    let mut buried = false;
    let mut b8 = 0;
    let mut entry = [0u8; 12]; // mod ammo_types (ammoart.rs)
    let (t, count, mut cond);
    if k == 13 {
        let tile = u16::from_le_bytes([so[sb + 0x114], so[sb + 0x115]]) as usize;
        // SPEC GAP: a tile past the map, or a ground item index past the table, counts as 255 (nothing).
        let mut g = tiles.get(tile * 8 + 6).copied().unwrap_or(255);
        if g != 255 {
            match ground.get(g as usize * 12..g as usize * 12 + 12) {
                Some(it) => {
                    if it[6] == 255 && s8(it[2]) < 0 {
                        g = 255;
                    }
                }
                None => g = 255,
            }
        }
        if g == 255 {
            (t, count, cond) = (0u8, 0u8, 0u8);
        } else {
            let it = &ground[g as usize * 12..g as usize * 12 + 12];
            (t, count, cond) = (it[0], it[1], it[2]);
            b8 = it[8];
            entry.copy_from_slice(it);
            buried = it[6] == 255;
        }
    } else if k == 12 {
        if s8(so[sb + 5]) <= 0 {
            so[sb + 3] = 0;
            so[sb + 4] = 0;
            so[sb + 5] = 0;
        }
        (t, count, cond) = (so[sb + 3], so[sb + 4], so[sb + 5]);
    } else {
        if s8(so[sb + 2]) <= 0 {
            so[sb] = 0;
            so[sb + 1] = 0;
            so[sb + 2] = 0;
        }
        let e = sb + 12 * k;
        (t, count, cond) = (so[e], so[e + 1], so[e + 2]);
        b8 = so[e + 8];
        entry.copy_from_slice(&so[e..e + 12]);
        if t != 0 && d.ib(t, 0xA) == 0 {
            cond = 100;
        }
        let (ax, ay) = rects[12];
        if k == 0 {
            if t == 0 {
                p.element(0x43, ax, ay, None);
            } else {
                p.element(0x31, ax, ay, None);
                cond_bar(p, s8(so[sb + 5]), ax + 46, ay + 5);
            }
        }
        p.element(bg, x, y, None);
    }
    if t == 0 {
        if k <= 11 {
            cond_bar(p, s8(cond), bar_x, bar_y);
        }
        return;
    }
    if k < 13 {
        if !crate::ammoart::bar(p, &entry, bar_x, bar_y, false) {
            cond_bar(p, s8(cond), bar_x, bar_y);
        }
        picture(p, d, d.pic(t, b8), x + 1, y + dy, c0);
    } else {
        picture(p, d, d.pic(t, b8), x + 5, y + dy, 0);
    }
    let n = s8(count);
    if n < 99 && k != 12 {
        if d.ib(t, 6) < 2 || t == 0x6F {
            if k != 13 && t != 0x6F {
                p.text(format!("{:02}", n.abs()).as_bytes(), x + 2, y + dy + 10, false, crate::ammoart::ink(&entry, 0x29), c0, 0);
            }
        } else if k != 3 {
            p.text(format!("{:2}", n.abs()).as_bytes(), x + 35, y + dy + 10, false, crate::ammoart::ink(&entry, 0xED), c0, 0);
        }
    }
    if n < 0 {
        p.text(b"jammed", x + 22, y + dy + 6, true, 0xED, 1, 0);
    }
    if buried {
        p.text(b"buried", x + 22, y + dy + 6, true, 0xED, 1, 0);
    } else if cond < 10 && (d.ib(t, 9) != 0 || d.ib(t, 7) != 0) {
        p.text(b"useless", x + 22, y + dy + 6, true, 0xED, 1, 0);
    }
}

/// Step 2, the time meter (width w).
pub(crate) fn time_meter(p: &mut Painter, time_w: i32, opt: u8) {
    if time_w > 0 && opt < 3 {
        copy_sheet(p, 131, 87, time_w, 8, 286, 3);
    }
}

/// Step 3, the sector box (the blink byte flips while enemies are in the sector).
pub(crate) fn sector_box(p: &mut Painter, opt: u8, sector: u8, enemies: u8, blink: &mut u8) {
    if opt <= 2 {
        let mut e = 100;
        if enemies != 0 {
            *blink ^= 1;
            e = if *blink == 1 { 100 } else { 99 };
        }
        p.element(e, 15, 3, None);
        number(p, sector as i32 + 1, 2, 21, 4, 0xFF, 1, 0);
    }
}

/// Step 4, first half: the label of button i.
pub(crate) fn button_label(p: &mut Painter, i: usize) {
    let (x, label) = BUTTONS[i];
    p.text(label, x + 19, 4, true, 0x2A, 3, 1);
}

/// Step 4, second half: the shade of button i (two remapped pieces).
pub(crate) fn button_shade(p: &mut Painter, i: usize) {
    shade_at(p, BUTTONS[i].0, 1);
}

/// The button shade on a face at (x, y) (#97 menu_bar: the list faces use it at their own y).
pub(crate) fn shade_at(p: &mut Painter, x: i32, y: i32) {
    let old = p.table0[0x1B];
    p.table0[0x1B] = 0x70;
    remap_sheet(p, 242, 2, 19, 12, x, y);
    remap_sheet(p, 242, 2, 18, 12, x + 19, y);
    p.table0[0x1B] = old;
}

/// #76 Body Slam (Insert #14772, mock W3 on #76 c14770): It's empty hand box 0 with the mod = element 0x2E (the
/// open hand, drawn from the game files) with these fist pixels on top: (column, row, palette index), row 0 = screen
/// y 183, column 0 = the box x. Only the fist is front-end art; the stone around it stays the game's own picture.
/// Used only when `perks::fist_hand` holds.
#[rustfmt::skip]
pub(crate) const FIST_PIXELS: [(u8, u8, u8); 211] = [
    (17, 0, 0xB9), (18, 0, 0xBA), (19, 0, 0xBA), (20, 0, 0xBA), (22, 0, 0x0D), (23, 0, 0xBA), (24, 0, 0x0D), (25, 0, 0xBA),
    (26, 0, 0x0C), (27, 0, 0x0C), (31, 0, 0x0D), (32, 0, 0xB3), (33, 0, 0xB3), (34, 0, 0xB3), (19, 1, 0xB9), (20, 1, 0xB9),
    (21, 1, 0x0B), (22, 1, 0x0B), (23, 1, 0x0B), (24, 1, 0x0B), (27, 1, 0x04), (28, 1, 0x04), (29, 1, 0x04), (30, 1, 0x0E),
    (31, 1, 0xB9), (32, 1, 0xB9), (33, 1, 0xB9), (18, 2, 0x0B), (19, 2, 0x0B), (20, 2, 0x0B), (21, 2, 0x0B), (22, 2, 0x0B),
    (23, 2, 0x04), (24, 2, 0x04), (25, 2, 0x0D), (26, 2, 0x04), (27, 2, 0x04), (28, 2, 0x0D), (29, 2, 0x04), (30, 2, 0x0E),
    (34, 2, 0xB9), (19, 3, 0x0B), (20, 3, 0x0B), (22, 3, 0x04), (23, 3, 0x0D), (24, 3, 0x04), (25, 3, 0x09), (26, 3, 0x0D),
    (27, 3, 0x04), (28, 3, 0x04), (29, 3, 0x04), (30, 3, 0x0E), (18, 4, 0x0B), (20, 4, 0x04), (22, 4, 0x04), (23, 4, 0x09),
    (24, 4, 0x04), (25, 4, 0x09), (26, 4, 0x04), (27, 4, 0x04), (28, 4, 0x09), (29, 4, 0x0B), (30, 4, 0x04), (31, 4, 0x0E),
    (18, 5, 0x0B), (19, 5, 0x04), (20, 5, 0x0D), (21, 5, 0x09), (22, 5, 0x04), (23, 5, 0x09), (24, 5, 0x0D), (25, 5, 0x04),
    (26, 5, 0x0E), (27, 5, 0x0A), (28, 5, 0x0A), (29, 5, 0x0B), (30, 5, 0x0B), (31, 5, 0x04), (32, 5, 0x0E), (18, 6, 0x0B),
    (19, 6, 0x04), (22, 6, 0x0D), (23, 6, 0x04), (24, 6, 0x09), (25, 6, 0x04), (26, 6, 0x09), (28, 6, 0x0A), (29, 6, 0x04),
    (30, 6, 0x0E), (31, 6, 0x04), (32, 6, 0x0E), (18, 7, 0xB9), (19, 7, 0x04), (22, 7, 0x0D), (23, 7, 0x04), (24, 7, 0x04),
    (25, 7, 0x04), (26, 7, 0x04), (27, 7, 0x04), (28, 7, 0x04), (29, 7, 0x0E), (30, 7, 0x0B), (31, 7, 0x04), (32, 7, 0x0E),
    (18, 8, 0x0A), (20, 8, 0x0E), (21, 8, 0x04), (22, 8, 0x04), (23, 8, 0x04), (24, 8, 0x04), (25, 8, 0x04), (26, 8, 0x09),
    (27, 8, 0x0B), (28, 8, 0x0B), (29, 8, 0x09), (30, 8, 0x0B), (31, 8, 0x04), (32, 8, 0x0E), (20, 9, 0x0E), (21, 9, 0x09),
    (25, 9, 0x0A), (26, 9, 0x0A), (27, 9, 0x0A), (28, 9, 0x0A), (29, 9, 0x0B), (30, 9, 0x0B), (31, 9, 0x04), (32, 9, 0x0E),
    (18, 10, 0x0B), (19, 10, 0x04), (20, 10, 0x0E), (21, 10, 0x09), (22, 10, 0x09), (23, 10, 0x09), (24, 10, 0x0A), (25, 10, 0x0A),
    (26, 10, 0x0A), (27, 10, 0x0A), (28, 10, 0x0B), (29, 10, 0x0B), (31, 10, 0x09), (17, 11, 0x0B), (18, 11, 0x0B), (19, 11, 0x0B),
    (20, 11, 0x09), (21, 11, 0x09), (22, 11, 0x09), (23, 11, 0x09), (24, 11, 0x0A), (25, 11, 0x0A), (26, 11, 0x0A), (27, 11, 0x0A),
    (29, 11, 0x04), (30, 11, 0x09), (31, 11, 0xB9), (17, 12, 0x0B), (18, 12, 0x0B), (19, 12, 0x0B), (20, 12, 0x04), (21, 12, 0x0E),
    (22, 12, 0x09), (23, 12, 0x09), (24, 12, 0x0A), (25, 12, 0x0A), (26, 12, 0x0A), (27, 12, 0x0B), (28, 12, 0x04), (29, 12, 0x09),
    (30, 12, 0xB9), (31, 12, 0xB9), (32, 12, 0xB9), (17, 13, 0x0B), (20, 13, 0x0B), (22, 13, 0x0E), (23, 13, 0x09), (24, 13, 0x09),
    (25, 13, 0x0A), (27, 13, 0x04), (28, 13, 0x04), (29, 13, 0x0E), (30, 13, 0xB9), (31, 13, 0xB9), (32, 13, 0xB9), (33, 13, 0xB9),
    (22, 14, 0x0E), (23, 14, 0x09), (24, 14, 0x09), (25, 14, 0x0A), (26, 14, 0x0A), (27, 14, 0x0B), (28, 14, 0x04), (29, 14, 0x0E),
    (30, 14, 0xB9), (31, 14, 0xB9), (32, 14, 0xB9), (33, 14, 0xB9), (18, 15, 0xB9), (21, 15, 0x09), (22, 15, 0x09), (23, 15, 0x09),
    (24, 15, 0x09), (25, 15, 0x09), (26, 15, 0x0A), (27, 15, 0x0A), (28, 15, 0x0A), (29, 15, 0x0A), (30, 15, 0x0B), (31, 15, 0x0B),
    (32, 15, 0x09), (33, 15, 0xB9), (34, 15, 0xB9),
];

/// Strip box k of the soldier whose record starts at `sb`; `dark` = with the last darken step.
/// #123 mod `burst` (Insert #16242 part 4): the three cartridges in gun box 0 of the strip = the Uzi is set to burst; dark
/// when the gun has too few rounds for one. Corner of the first, step, and one colour per row.
const CARTRIDGES: (i32, i32, i32) = (36, 194, 3);
const CARTRIDGE: [u8; 5] = [0x60, 0x60, 0xEF, 0xEF, 0xEF];
const CARTRIDGE_DARK: u8 = 7;

fn burst_mark(p: &mut Painter, armed: bool) {
    let (x0, y0, step) = CARTRIDGES;
    for k in 0..ja1logic::guns::BURST_SHOTS as i32 {
        for (j, &c) in CARTRIDGE.iter().enumerate() {
            p.put(x0 + step * k, y0 + j as i32, if armed { c } else { CARTRIDGE_DARK });
            p.put(x0 + step * k + 1, y0 + j as i32, CARTRIDGE_DARK);
        }
    }
}

/// Does (x, y) lie on the place of that mark (1 pixel around it)? The place reacts in single mode too.
pub fn on_burst_mark(x: i32, y: i32) -> bool {
    let (x0, y0, step) = CARTRIDGES;
    (x0 - 1..=x0 + step * ja1logic::guns::BURST_SHOTS as i32).contains(&x) && (y0 - 1..=y0 + CARTRIDGE.len() as i32).contains(&y)
}

pub(crate) fn strip_box(p: &mut Painter, d: &InvData, so: &mut [u8], sb: usize, k: usize, dark: bool) {
    let (x, px, y, e) = (BOX_X[k], PIC_X[k], 183, SHOWN[k]);
    if so[sb + 0x17A] > 7 {
        return;
    }
    let eb = sb + 12 * e;
    if s8(so[eb + 2]) <= 0 {
        for i in 0..3 {
            so[eb + i] = so[eb + 3 + i];
            so[eb + 3 + i] = 0;
        }
    }
    let t = so[eb];
    let missing = pocket_missing(&so[sb..sb + REC], e);
    if k == 0 && t == 0 && ja1logic::perks::fist_hand(sb / REC, so[sb + 0x179], t, false) {
        // Insert #14772: the open hand with the fist pixels on top (same place, same size)
        p.element(0x2E, x, y, None);
        for &(c, r, v) in FIST_PIXELS.iter() {
            p.put(x + c as i32, y + r as i32, v);
        }
    } else if k == 0 && t == 0 {
        p.element(0x2E, x, y, None);
    } else {
        p.element(if k == 0 || k == 6 { 0x69 } else { 0x2F }, x, y, None);
        if missing {
            darken_rect(p, x, y, 42, 16);
        }
    }
    if t != 0 && !missing {
        picture(p, d, d.pic(t, so[eb + 8]), px, y, 8);
        let entry: [u8; 12] = std::array::from_fn(|i| so[eb + i]);
        let n = s8(so[eb + 1]);
        if n < 99 && t != 0x6F {
            if d.ib(t, 6) > 1 {
                p.text(format!("{:2}", n.abs()).as_bytes(), px + 34, y + 11, false, crate::ammoart::ink(&entry, 0xED), 0x0A, 0);
            } else {
                p.text(format!("{:02}", n.abs()).as_bytes(), px + 1, y + 11, false, crate::ammoart::ink(&entry, 0x29), 0x0A, 0);
            }
            if n < 0 {
                p.text(b"jammed", px + 21, y + 6, true, 0xED, 1, 0);
            }
        }
        if s8(so[eb + 2]) < 10 && (d.ib(t, 9) != 0 || d.ib(t, 7) != 0) {
            p.text(b"useless", px + 21, y + 6, true, 0xED, 1, 0);
        }
        if k == 0 && ja1logic::guns::burst_set(t, so[eb + 8]) {
            burst_mark(p, ja1logic::guns::burst_armed(t, so[eb + 1], so[eb + 8]));
        }
    }
    // Extra X10 fixed_perks (Insert #14269 todo 3): boxes 0 and 6 (the hands) draw dark while the relentless lock holds.
    let lock = (k == 0 || k == 6) && ja1logic::ai::perk_hands_locked(so, sb / REC);
    if (dark || lock) && !missing {
        darken_rect(p, x, y, if k == 0 || k == 6 { 46 } else { 42 }, 16);
    }
}

fn tile_dist(a: i32, b: i32) -> i32 {
    let (ra, rb) = (a / 56, b / 56);
    let (ca, cb) = (a - 56 * ra, b - 56 * rb);
    (ra - rb).abs().max((ca - cb).abs())
}

/// Steps 1..14. `soldiers` = 48 x 512 records (in/out), `screen` = 320 x 200.
pub fn draw_inventory(p: &mut Painter, d: &InvData, env: &InvEnv, so: &mut [u8], screen: &mut [u8]) -> InvOut {
    let sb = env.rec * REC;
    let slot = so[sb + 0x17A];
    let opt = env.opt;
    let mut blink = env.blink;
    // 1.
    load_pcx(p, d, "TSTRIP.PCC", 0, 0);
    // 2.
    time_meter(p, env.time_w, opt);
    // 3.
    sector_box(p, opt, env.sector, env.enemies, &mut blink);
    // 4.
    for i in 0..BUTTONS.len() {
        button_label(p, i);
        button_shade(p, i);
    }
    // 5.
    let mut item_rects = [0u8; 56];
    for (i, &(x, y)) in RECTS.iter().enumerate() {
        item_rects[4 * i..4 * i + 2].copy_from_slice(&(x as i16).to_le_bytes());
        item_rects[4 * i + 2..4 * i + 4].copy_from_slice(&(y as i16).to_le_bytes());
    }
    // 6.
    load_pcx(p, d, "INVAMB.PCC", 48, 14);
    load_pcx(p, d, &format!("BODY{}.PCC", so[sb + 0x17C]), 110, 62);
    if so[sb + 0x1B1] != 0 {
        load_pcx(p, d, &format!("CAMO{}.PCC", so[sb + 0x17C]), 110, 77);
    }
    // Each load overwrites the loader result, so the last one (BSTRIP) is what stays.
    let load = load_pcx(p, d, "BSTRIP.PCC", 0, 182);
    // 7.
    let name: Vec<u8> = so[sb + 0x16E..sb + REC].iter().copied().take_while(|&b| b != 0).collect();
    p.text(&name, 112, 27, false, 0x0E, 5, 1);
    // 8.
    if slot < 8 {
        for r in 0..25 {
            for c in 0..28 {
                let v = env.faces[slot as usize * 1024 + (2 + r) * 32 + 2 + c];
                p.put(72 + c as i32, 31 + r as i32, v);
            }
        }
        p.text(b"SALARY:", 112, 36, false, 0xB5, 5, 0);
        number(p, u16::from_le_bytes([so[sb + 0x112], so[sb + 0x113]]) as i32, 5, 140, 36, 0x28, 1, 0);
    }
    // 9.
    let arm = armour(&so[sb..sb + REC]);
    number(p, arm, 3, 125, 88, 0xFF, 1, 0);
    p.text(b"%", 137, 88, false, 0xFF, 1, 1);
    // 10.
    for k in 0..14 {
        if !pocket_missing(&so[sb..sb + REC], k) {
            item_place(p, d, &RECTS, env.tiles, env.ground, so, sb, k);
        }
    }
    // 11. (PopupStatNumbers? 0x3FF0C)
    let rec: Vec<u8> = so[sb..sb + REC].to_vec();
    for n in 2..10 {
        popup_number(p, &rec, n);
    }
    for (i, &l) in env.lost.iter().enumerate() {
        if l > 0 {
            crate::panel::popup_number_in(p, &rec, 2 + i, crate::panel::STAT_RED);
        }
    }
    // 12.
    let s_tile = rd16(&rec, 0x114);
    for k in 0..8usize {
        let ob = k * REC;
        if s8(so[ob + 0x183]) < 15 {
            so[ob + 0x1AC] = 3;
        }
        so[ob + 0x1BB] = 0;
        let o_tile = rd16(&so[ob..ob + REC], 0x114);
        let mut out = so[ob + 0x182] == 0 || so[ob + 0x17E] != 0 || s8(so[ob + 0x183]) < 1 || tile_dist(s_tile, o_tile) > 2;
        if !out && slot as usize != k {
            out = env.sight[k] == 0;
        }
        if out {
            so[ob + 0x1BB] = 1;
        }
        // Slot redraw: +0x17F = 0 the slot, 1 the switch view (panel.md), other values nothing.
        if opt < 2 && so[ob + 0x17F] <= 1 {
            let se = SlotEnv {
                slot: so[ob + 0x17A],
                selected: env.selected,
                combat: env.combat,
                opt_onscreen: env.opt,
                speaker: env.speaker,
                hover: env.hover,
                ap_warned: env.ap_warned,
                faces: env.faces,
                tileset: env.tileset,
            };
            if so[ob + 0x17F] == 0 {
                crate::panel::draw_slot(p, &se, so);
            } else {
                crate::panel::draw_switch_view(p, &se, so);
            }
        }
    }
    // 13.
    if slot < 8 && (opt < 3 || env.small_panel != 0) {
        for k in 0..7 {
            strip_box(p, d, so, sb, k, true);
        }
    }
    // 14.
    let n = (PW * PH) as usize;
    screen[..n].copy_from_slice(&p.buf[..n]);
    InvOut { armour: arm, load_result: load, blink, drawn: 1, item_rects }
}

#[cfg(test)]
mod fist_box_tests {
    use super::*;
    use ja1logic::perks;

    fn game() -> Option<(String, String)> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe) = (root.join("rom/JA1.gog"), root.join("build/game113b/JA.EXE"));
        (iso.exists() && exe.exists()).then(|| (iso.to_string_lossy().into_owned(), exe.to_string_lossy().into_owned()))
    }

    /// Insert #14772: It (profile 57, slot 0) with an empty hand and merc_perks on = box 0 (x 0..46, y 183..199) is
    /// the open hand with FIST_PIXELS on top (211 pixels differ); the mod off, another merc or an item in the hand = element 0x2E / the item box as before.
    #[test]
    fn fist_box_in_its_empty_hand() {
        let Some((iso, exe)) = game() else { return };
        let _g = crate::sound::SCREEN_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let (c, d, inv) = (crate::common(&iso).unwrap(), crate::panel::panel_data(&iso, &exe).unwrap(), inv_data(&iso, &exe).unwrap());
        let shot = |profile: u8, hand: u8| {
            let mut so = vec![0u8; 48 * REC];
            so[0x179] = profile;
            so[0] = hand;
            so[1] = 1;
            so[2] = 100;
            let mut img = vec![0u8; 64000];
            let mut table0 = c.remap[0];
            let mut p = Painter { d: &d, buf: &mut img, table0: &mut table0, table29: crate::panel::table29(&c) };
            strip_box(&mut p, &inv, &mut so, 0, 0, false);
            (0..17).map(|r| img[(183 + r) * 320..(183 + r) * 320 + 47].to_vec()).collect::<Vec<_>>()
        };
        let open_hand = || {
            let mut img = vec![0u8; 64000];
            let mut table0 = c.remap[0];
            let mut q = Painter { d: &d, buf: &mut img, table0: &mut table0, table29: crate::panel::table29(&c) };
            q.element(0x2E, 0, 183, None);
            (0..17).map(|r| img[(183 + r) * 320..(183 + r) * 320 + 47].to_vec()).collect::<Vec<_>>()
        };
        let mut fist = open_hand();
        for &(c, r, v) in FIST_PIXELS.iter() {
            fist[r as usize][c as usize] = v;
        }
        let moved = (0..17).flat_map(|r| (0..47).map(move |c| (r, c))).filter(|&(r, c)| fist[r][c] != open_hand()[r][c]).count();
        assert_eq!(moved, FIST_PIXELS.len(), "every fist pixel differs from the open hand");
        perks::merc_perks_set(true);
        let (on, other, held) = (shot(perks::IT, 0), shot(perks::TEX, 0), shot(perks::IT, 0x5D));
        perks::merc_perks_set(false);
        let off = shot(perks::IT, 0);
        let hand = open_hand();
        assert_eq!(on, fist, "It, empty hand, mod on");
        assert_ne!(hand, fist);
        assert_eq!(off, hand, "mod off");
        assert_eq!(other, hand, "another merc");
        assert_ne!(held, fist, "an item in the hand");
        perks::merc_perks_set(true);
        let held_on = shot(perks::IT, 0x5D);
        perks::merc_perks_set(false);
        assert_eq!(held_on, shot(perks::IT, 0x5D), "item in the hand: mod on = off");
    }
}

#[cfg(test)]
mod ball_tests {
    /// Insert #16242 part 7: `ammo_art` changes the 480 bytes of picture 39 and nothing else, in colours of the retail
    /// picture; only item 54 (.38 Ammo) shows picture 39, and no item text or number changes.
    #[test]
    fn ammo_art_changes_one_picture() {
        let (iso, exe) = (concat!(env!("CARGO_MANIFEST_DIR"), "/../../rom/JA1.gog"), concat!(env!("CARGO_MANIFEST_DIR"), "/../../rom/JA.EXE"));
        if !std::path::Path::new(iso).exists() {
            return;
        }
        let (off, on) = (super::inv_data_with(iso, exe, false, false, false).unwrap(), super::inv_data_with(iso, exe, false, true, false).unwrap());
        let at = off.inv_off[super::BOX38_PIC];
        assert_eq!(super::picture_size(super::BOX38_PIC as u8).0 * 16, super::BOX38_ART.len());
        assert_eq!(&on.inv[at..at + 480], &super::BOX38_ART[..]);
        assert_ne!(&off.inv[at..at + 480], &super::BOX38_ART[..]);
        assert!(off.inv[..at] == on.inv[..at] && off.inv[at + 480..] == on.inv[at + 480..] && off.inv_off == on.inv_off);
        assert!(super::BOX38_ART.iter().all(|c| off.inv[at..at + 480].contains(c)), "a colour that the retail picture does not have");
        let users: Vec<usize> = (0..136).filter(|&t| off.item_types[12 * t + 4] as usize == super::BOX38_PIC).collect();
        assert_eq!(users, [54]);
        assert!(off.item_types == on.item_types && off.quotes == on.quotes && off.item_names == on.item_names && off.weapons == on.weapons);
    }

    /// Insert #14788 + #14893 part 2: the three ball rows = rock row with byte 4 = 136 / 137 / 138, appended once to a
    /// 136-row table; the pictures are INV pictures 136..138 (16 wide: picture_size), the places 118..135 point past
    /// the image; the INVQUOTE records 136..138 read back as the BALL_QUOTES names and texts in the +1 encoding.
    #[test]
    fn ball_row_picture_and_text() {
        let mut t = vec![0u8; 136 * 12];
        t[12 * 0x5D..12 * 0x5D + 12].copy_from_slice(&[0, 0, 0x95, 1, 0x75, 4, 4, 0, 0, 0, 0, 8]);
        super::add_ball_row(&mut t);
        super::add_ball_row(&mut t);
        assert_eq!(t.len(), 139 * 12);
        for (k, b) in [136u8, 137, 138].iter().enumerate() {
            assert_eq!(&t[(136 + k) * 12..(137 + k) * 12], &[0, 0, 0x95, 1, *b, 4, 4, 0, 0, 0, 0, 8]);
        }
        let (mut inv, mut off) = (vec![1u8; 500], vec![0usize; 118]);
        super::add_ball_picture(&mut inv, &mut off);
        assert_eq!((off.len(), off[136], off[137], off[138], inv.len()), (139, 500, 756, 1012, 1268));
        assert_eq!([136, 137, 138].map(|p| super::picture_size(p).0), [16; 3]);
        assert_eq!((&inv[756..1012], &inv[1012..]), (&super::WORN_ART[..], &super::SPIKED_ART[..]));
        assert!(inv.get(off[120]..off[120] + 256).is_none());
        let mut q = vec![0u8; 136 * 270];
        super::add_ball_quote(&mut q);
        let dec = |b: &[u8]| -> String { b.iter().take_while(|&&c| c != 0).map(|&c| if c == 0x20 { ' ' } else { (c - 1) as char }).collect() };
        assert_eq!(q.len(), 139 * 270);
        for (k, (name, text)) in super::BALL_QUOTES.iter().enumerate() {
            let r = (136 + k) * 270;
            assert_eq!((dec(&q[r..r + 30]), dec(&q[r + 30..r + 270])), (name.to_string(), text.to_string()));
        }
    }
}

#[cfg(test)]
mod gun_row_tests {
    use super::*;
    use ja1logic::guns::{self, BURST, GUN_KIT, GUN_ROLES, MORE_GUNS};

    fn on(ids: &[u32]) {
        ja1logic::fanfix::extra_set(ids.iter().fold(0, |m, k| m | 1 << (k - 1)));
    }
    fn game() -> Option<(String, String)> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe) = (root.join("rom/JA1.gog"), root.join("build/game113b/JA.EXE"));
        (iso.exists() && exe.exists()).then(|| (iso.to_string_lossy().into_owned(), exe.to_string_lossy().into_owned()))
    }
    /// Name and text of quote row `t`.
    fn quote(q: &[u8], t: usize) -> (String, String) {
        let dec = |b: &[u8]| -> String { b.iter().take_while(|&&c| c != 0).map(|&c| if c == 0x20 { ' ' } else { (c - 1) as char }).collect() };
        (dec(&q[t * 270..t * 270 + 30]), dec(&q[t * 270 + 30..t * 270 + 270]))
    }

    /// `add_guns` writes one row per gun of ours and no more, and leaves tables of another size as they are.
    #[test]
    fn the_gun_rows_need_tables_of_the_right_size() {
        let Some((iso, exe)) = game() else { return };
        let (first, n) = (guns::UZI_TYPE as usize, guns::rows().count());
        let mut d = inv_data_for(&iso, &exe, false).unwrap().as_ref().clone();
        d.item_types.truncate(12 * first);
        d.quotes.truncate(270 * first);
        d.item_names.truncate(15 * first);
        d.weapons.resize(6 * (first + n), 0);
        let grown = |types: usize, weapons: usize| {
            let mut x = d.clone();
            x.item_types.truncate(types);
            x.weapons.truncate(weapons);
            add_guns(&mut x);
            [x.item_types.len() / 12, x.quotes.len() / 270, x.item_names.len() / 15]
        };
        assert_eq!(grown(12 * first, 6 * (first + n)), [first + n; 3], "just enough room");
        assert_eq!(grown(12 * first, 6 * (first + n) - 1), [first; 3], "weapon table one byte short");
        assert_eq!(grown(12 * (first - 1), 6 * (first + n)), [first - 1, first, first], "another item table");
    }

    /// `gun_roles` changes the short names of the five retail guns and of no other item; off = the names of 1.13b.
    #[test]
    fn the_short_table_has_the_real_names() {
        let Some((iso, exe)) = game() else { return };
        let retail = std::fs::read(&exe).unwrap()[ITEM_NAMES_AT..ITEM_NAMES_AT + ITEM_NAMES_LEN].to_vec();
        let (off, on) = (inv_data_for(&iso, &exe, false).unwrap(), inv_data_for(&iso, &exe, true).unwrap());
        assert_eq!(&off.item_names[..ITEM_NAMES_LEN], &retail[..]);
        let name = |d: &InvData, t: usize| d.item_names[15 * t..15 * t + 15].iter().take_while(|&&c| c != 0).map(|&c| c as char).collect::<String>();
        assert!(ROLE_NAMES.iter().all(|n| n.1.len() <= 14) && guns::rows().all(|g| g.name.len() <= 14));
        for t in 0..off.item_names.len() / 15 {
            match ROLE_NAMES.iter().find(|n| n.0 as usize == t) {
                Some(n) => assert_eq!((name(&on, t).as_str(), quote(&on.quotes, t).0.as_str()), (n.1, n.1)),
                None => assert_eq!(off.item_names[15 * t..15 * t + 15], on.item_names[15 * t..15 * t + 15], "item {t}"),
            }
        }
    }

    /// Insert #16420 tests: each gun of ours in a v1.3.0 save (base type and byte +8 as v1.3.0 wrote them), plain and
    /// Modified, and the gun kit, is the same gun after the rename, with the new name on the card and in the short table,
    /// in a hand and through the team store. The marks come from the v1.3.0 table, not from `guns::GUNS`.
    #[test]
    fn the_guns_of_a_v130_save_have_the_new_names() {
        crate::sidesave::run_alone("invdraw::gun_row_tests::the_guns_of_a_v130_save_have_the_new_names", || {
            let Some((iso, exe)) = game() else { return };
            on(&[GUN_ROLES, BURST, MORE_GUNS, guns::ATTACHMENTS, GUN_KIT]);
            let d = inv_data_for(&iso, &exe, true).unwrap();
            let short = |t: usize| d.item_names[15 * t..15 * t + 15].iter().take_while(|&&c| c != 0).map(|&c| c as char).collect::<String>();
            // v1.3.0 (a1493792): mark = 0x66 + 4 * id (+ 2 = Modified); (id, base, old name, new name, new Modified name)
            let v130: [(u8, u8, &str, &str, &str); 10] = [
                (5, 3, "Uzi 9mm", "Uzi 9mm", "Mod. Uzi 9mm"),
                (1, 1, "Single Shot", "Sharps", "Mod. Sharps"),
                (2, 1, "Lever Rifle", "Winchester 66", "Mod.Winchester"),
                (3, 1, "Watersnake", "Python", "Mod. Python"),
                (3, 4, "Watersnake", "Python", "Mod. Python"),
                (4, 2, ".45 SMG", "Thompson", "Mod. Thompson"),
                (6, 3, "9mm Police SMG", "MP5", "Mod. MP5"),
                (7, 8, "Sawed-off", "Sawed-off", ""),
                (8, 10, "Hunting Rifle", "Remington 700", "Mod. Remington"),
                (9, 11, "Short M16", "Steyr AUG", "Mod. Steyr AUG"),
            ];
            let mut entries: Vec<(u8, u8, &str)> = vec![(guns::KIT_BASE, 0x66 + 4 * 11, "Gun Kit"), (8, 0x66 + 4 * 10 + 2, "Mod. Ithaca")];
            for (id, base, _, plain, modified) in v130 {
                entries.push((base, 0x66 + 4 * id, plain));
                if !modified.is_empty() {
                    entries.push((base, 0x66 + 4 * id + 2, modified));
                }
            }
            // the retail guns keep their bytes; with gun_roles they have the real names
            entries.extend([(4, 0, "Ruger GP100"), (7, 0, "Mod. Ruger"), (8, 0, "Ithaca 37"), (9, 0, "Mossberg 590"), (12, 0, "Mod. Mossberg")]);
            for (base, b8, want) in entries {
                let t = guns::shown(base, b8);
                assert_eq!(short(t as usize), want, "base {base} mark {b8:#x}");
                assert_eq!(quote(&d.quotes, t as usize).0.replace("Mod. W", "Mod.W"), want, "card of base {base} mark {b8:#x}");
                let s = guns::store_type(base, b8);
                assert_eq!((guns::from_store(s), guns::store_shown(s)), ((base, b8), t), "store of base {base} mark {b8:#x}");
            }
        });
    }

    /// The five retail guns with a real name have it in their own rows, and no other row gets a name.
    #[test]
    fn real_names_of_the_retail_guns() {
        for tight in [false, true] {
            let mut q = vec![0u8; 15 * 270];
            role_quotes(&mut q, tight);
            for (t, name) in ROLE_NAMES {
                assert_eq!(quote(&q, t as usize).0, name);
            }
            assert_eq!(quote(&q, TIGHT_TEXT.0 as usize).1 == TIGHT_TEXT.1, tight);
            let named: Vec<usize> = (0..15).filter(|&t| !quote(&q, t).0.is_empty()).collect();
            assert_eq!(named, [4, 7, 8, 9, 12]);
        }
    }

    /// The gun kit is the last item row: the numbers of the oil can with its own name, text and picture.
    #[test]
    fn the_kit_row() {
        crate::sidesave::run_alone("invdraw::gun_row_tests::the_kit_row", || {
            let Some((iso, exe)) = game() else { return };
            on(&[GUN_ROLES, BURST, MORE_GUNS, GUN_KIT]);
            let d = inv_data_for(&iso, &exe, true).unwrap();
            let (t, b) = (guns::KIT_ROW as usize, guns::KIT_BASE as usize);
            let mut can = d.item_types[12 * b..12 * b + 12].to_vec();
            can[4] = guns::KIT_ROW; // its own picture
            assert_eq!(d.item_types[12 * t..], can);
            assert_eq!(d.weapons[6 * t..6 * t + 6], d.weapons[6 * b..6 * b + 6]);
            assert_eq!(quote(&d.quotes, t), ("Gun Kit".to_string(), KIT_TEXT.to_string()));
            assert_eq!((d.quotes.len(), d.item_names.len()), (270 * (t + 1), 15 * (t + 1)));
            assert_eq!(&d.item_names[15 * t..], b"Gun Kit\0\0\0\0\0\0\0\0");
        });
    }

    /// The burst mark: three cartridges in box 0 of the strip while the Uzi is set to burst, dark with too few rounds,
    /// none in single mode, in another box or with the switch off. A click one pixel around the mark hits it.
    #[test]
    fn the_burst_mark_on_the_strip() {
        crate::sidesave::run_alone("invdraw::gun_row_tests::the_burst_mark_on_the_strip", || {
            let Some((iso, exe)) = game() else { return };
            let (c, d) = (crate::common(&iso).unwrap(), crate::panel::panel_data(&iso, &exe).unwrap());
            let shot = |k: usize, rounds: u8, b8: u8| {
                let inv = inv_data_for(&iso, &exe, true).unwrap();
                let mut so = vec![0u8; 48 * REC];
                let at = 12 * SHOWN[k];
                (so[at], so[at + 1], so[at + 2], so[at + 8]) = (3, rounds, 100, b8);
                let (mut img, mut table0) = (vec![0u8; 64000], c.remap[0]);
                strip_box(&mut Painter { d: &d, buf: &mut img, table0: &mut table0, table29: crate::panel::table29(&c) }, &inv, &mut so, 0, k, false);
                img
            };
            on(&[GUN_ROLES, BURST]);
            for (rounds, armed) in [(9, true), (3, true), (2, false)] {
                let (single, burst) = (shot(0, rounds, guns::UZI_MARK), shot(0, rounds, guns::BURST_MARK));
                let mut want = single.clone();
                for x in [36, 39, 42] {
                    for (j, c) in [0x60, 0x60, 0xEF, 0xEF, 0xEF].into_iter().enumerate() {
                        let at = (194 + j) * 320 + x;
                        (want[at], want[at + 1]) = (if armed { c } else { 7 }, 7);
                    }
                }
                assert!(single != burst && burst == want, "{rounds} rounds");
            }
            assert!(shot(1, 9, guns::UZI_MARK) == shot(1, 9, guns::BURST_MARK), "box 1 has no mark");
            on(&[]);
            assert!(shot(0, 9, guns::UZI_MARK) == shot(0, 9, guns::BURST_MARK), "switch off");
        });
        let hit: Vec<(i32, i32)> = (180..200).flat_map(|y| (0..60).map(move |x| (x, y))).filter(|&(x, y)| on_burst_mark(x, y)).collect();
        assert_eq!((hit[0], *hit.last().unwrap(), hit.len()), ((35, 193), (45, 199), 11 * 7));
    }
}
