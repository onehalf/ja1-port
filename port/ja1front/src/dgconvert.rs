//! Insert #14014 (#43): the Deadly Games converter of the port. A port option, not in the original: it makes the files
//! of the mods dg_mercs / dg_voices / dg_faces (config::dg_files) from the player's own GOG Deadly Games install and
//! writes them into the Jagged Alliance game folder, beside JA.EXE. tools/dgconvert.py `--install` / `--remove` is the
//! reference: `dgconvert --check` compares the bytes this module writes with it. The setup runs it by itself
//! (setup.rs `auto`), so a player needs no Python and no shell.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::iso::Iso;

/// The converter version in DGMOD-BACKUP/FILES.TXT (`version` row): a folder made by an older one converts again.
pub const VERSION: u32 = 6;
pub const BACKUP: &str = "DGMOD-BACKUP";
/// #147: the lock file in the game folder. It stays there, empty: its lock is the operating system's and ends with the
/// process, so a stopped run blocks nobody (tools/dgconvert.py takes the same lock).
pub const LOCK: &str = "DGMOD.LCK";
const LOCK_WAIT: std::time::Duration = std::time::Duration::from_secs(60);
pub const GOG_DG: &str = "Jagged Alliance - Deadly Games";

const SHIFT: usize = 7;
const DG_SKIP: usize = 61;
const EMPTY: usize = DG_SKIP + SHIFT;
const DG_IDS: std::ops::Range<usize> = 60..70;
const FACE_BIG: [usize; 7] = [1, 33, 37, 39, 45, 47, 58];
const FACE_SMALL: [usize; 8] = [1, 33, 37, 39, 45, 47, 57, 58];
const FACE_ROWS: usize = 203;
const SWAPS: [(&str, &str); 2] = [("Letter Opener", "Knife"), ("Leather Vest", "Shielded Vest")];
const NO_SOURCE: [usize; 10] = [0x30, 0x31, 0x32, 0x33, 0x34, 0x35, 0x38, 0x39, 0x46, 0x47];
const PROF_MAP: [(usize, usize); 17] = [(0x2A, 0x44), (0x2C, 0x45), (0x2D, 0x48), (0x2E, 0x47), (0x2F, 0x4D), (0x36, 0x53),
    (0x37, 0x54), (0x3A, 0x57), (0x3C, 0x58), (0x40, 0x49), (0x41, 0x4A), (0x42, 0x46), (0x43, 0x4B), (0x44, 0x43),
    (0x48, 0x41), (0x49, 0x42), (0x4A, 0x4C)];
const AIM_MAP: &[(usize, usize)] = &[(0, 0), (1, 1), (2, 2), (3, 3), (7, 7), (8, 8), (10, 10)];
const DAY_MAP: &[(usize, usize)] = &[(0, 1), (1, 41), (2, 2), (3, 3), (4, 4), (5, 5), (6, 6), (7, 7), (8, 8), (9, 9), (10, 10),
    (12, 21), (13, 13), (14, 14), (15, 15), (16, 16), (19, 19), (22, 22), (23, 23), (29, 20), (30, 30), (32, 32)];
const PST_MAP: &[(usize, usize)] = &[(1, 1), (2, 2), (3, 3), (6, 6), (12, 12)];
const AIM_TEXT: &[(usize, &str)] = &[(1, "Too many of your people come home in a box. No thanks!"),
    (2, "You go through mercs too fast. I want steady work."),
    (3, "Things are going badly for you. Call me when you start winning."),
    (7, "Somebody on your team and I don't get along. Not while he's with you!"),
    (4, "I checked your line of credit. Nobody would vouch for you. No deal!"),
    (5, "MEMBER is calling you the terminator! You want me, you pay me double!"),
    (6, "Not you! Poor MEMBER! I don't want to end up like that."),
    (9, "Fine. Just don't ever call me again!"),
    (11, "You still owe me! Pay three times what you owe and we'll call it even."),
    (12, "Go back there and look for MEMBER? No, thank you!"),
    (13, "I said we'd call it even. I never said I'd work for you!")];
const DAY_TEXT: &[(usize, &str)] = &[(11, "No... We came too late. Brenda is dead!"), (12, "This is bad!"),
    (17, "Nobody gets left behind. We take the wounded with us!"), (18, "Jack wants this piece. I'll hold on to it."),
    (20, "It's Brenda... She's dead. They left her body here."), (21, "This could be Brenda's."),
    (24, "Brenda! She's alive!"), (25, "We have to get her back to the compound now."),
    (26, "I'll carry her. She needs a doctor."), (27, "I have the Fallow sapling!"), (28, "Time to go!"),
    (31, "This has to go back to the compound fast.")];
const PST_TEXT: &[(usize, &str)] = &[(0, "That's not what you owe me! Don't think I didn't notice."),
    (1, "Too many of us die here. I'm going home while I still can!"),
    (2, "You change the team every day. I want no part of it. I'm leaving!"),
    (3, "Another bad day? That's enough for me. I quit!"),
    (4, "You don't pay the people you owe. I'm leaving before you stiff me too!"),
    (5, "After what you did to MEMBER, I'm out of here!"),
    (6, "There is somebody here I can't work with. Get rid of him by morning, or I go!"),
    (7, "Keep this between us, okay?"), (8, "MEMBER wants to leave. Too many mercs are dying."),
    (9, "MEMBER wants to quit. You keep changing the team."), (10, "MEMBER might go. Says you're losing this war!"),
    (11, "MEMBER says your plans are bad and too many mercs don't get paid."),
    (12, "I'll take the money, thanks. I'm going home."), (13, "Okay. I'll take it."), (14, "No way! Not for that money.")];
/// #76 merc_perks Lab Rat (c14288): Larry (profile 12) says DG DAY 31 for a bonus dose; the port asks for JA1 DAY 29.
pub const PERK_LARRY: usize = 12;
const PERK_DG_Q: usize = 31;
const PERK_JA_Q: usize = 29;
/// Mod dg_lines: the DG DAY lines at a kill, a bleeding wound and a near miss (dgvoice.rs LINES, the same order).
const LINES: [usize; 3] = [40, 28, 18];
/// Insert #16242 part 3: the Uzi of Deadly Games (its item 11) for the mod `burst`, as members of `DAT/DGGUNS.DAT`:
/// UZI.PIC = picture 25 of INV.DAT (42 x 16, the width of every gun), UZI.SPR = ground sprite 25 of SINV.DAT (compiled),
/// UZI.8 = its shot sound from FX/OVER. SNAKE.PIC = picture 23 of INV.DAT (its item 9): gunart.rs makes the Python
/// of the mod `more_guns` from it (Insert #16297 part 9).
pub const GUNS_FILE: &str = "DAT/DGGUNS.DAT";
const UZI_PIC: usize = 25;
/// The Uzi with a piece at the muzzle: the picture of our Modified Uzi (UZIMOD.PIC, Insert #16340 part 2).
const UZIMOD_PIC: usize = 26;
const SNAKE_PIC: usize = 23;
const GUN_PIC_LEN: usize = 42 * 16;
/// Insert #16340 part 4: the gun dealer of Deadly Games for the mod `micky`, as members of `DAT/DGMICK.DAT`, each byte as
/// in Deadly Games: MICK.PCC (the panel, 216 x 120), MICKBOX.PCC (the box, 140 x 81), 96 (his face strip, 148 x 69),
/// MICKY.EDT (all his lines, 200 bytes each) and MIC<n>.8, the voice of each line n of `MICK_LINES`.
pub const MICK_FILE: &str = "DAT/DGMICK.DAT";
const MICK_PICS: [(&str, usize, usize); 3] = [("MICK.PCC", 216, 120), ("MICKBOX.PCC", 140, 81), ("96", 148, 69)];
/// The voice archives of the CD with whole lines (96M1 and 96M2 hold the numbers of his offers: we have set prices).
const MICK_VOICES: [&str; 3] = ["MIC/96A", "MIC/96B", "MIC/96C"];
/// His lines by the moment that they fit, chosen by their words (MICKY.EDT). His lines about offers, bids and the
/// number of goods stay out: our Micky has four goods at set prices.
#[rustfmt::skip]
pub const MICK_LINES: [(&str, &[usize]); 9] = [
    ("first", &[0, 1, 2, 3, 4]), // the first visit
    ("again", &[8, 9, 19, 20, 25]), // a later visit, the player bought before
    ("looker", &[5, 6, 21, 22]), // a later visit, the player did not buy
    ("sell", &[105, 106, 107, 108]), // the SELL side opens
    ("bought", &[152, 153, 155, 156]), // the player buys a thing
    ("sold", &[157, 158, 159, 160]), // the player sells a thing
    ("refuse", &[116, 173, 175]), // a thing that he does not take
    ("leave", &[74, 76, 77]), // the player leaves without a deal
    ("bye", &[162, 163, 164]), // the player leaves after a deal
];
const SNDS_ALT: [&str; 9] = ["ATT.8", "OK.8", "HIT.8", "DIE.8", "BAD.VOC", "GOOD.VOC", "EMPTY.VOC", "NOTHING.VOC", "HMM.VOC"];

/// One quote category: (CD folder, JA1 file, JA1 slots, DG file, DG slots, JA1 slot -> DG slot, DG member name suffix,
/// the neutral lines).
struct Cat {
    cat: &'static str,
    jf: &'static str,
    js: usize,
    df: &'static str,
    ds: usize,
    map: &'static [(usize, usize)],
    suffix: &'static str,
    text: &'static [(usize, &'static str)],
}

const CATS: [Cat; 3] = [
    Cat { cat: "AIM", jf: "AIMQUOTE.EDT", js: 14, df: "AIM.EDT", ds: 33, map: AIM_MAP, suffix: "", text: AIM_TEXT },
    Cat { cat: "DAY", jf: "DAYQUOTE.EDT", js: 33, df: "DAY.EDT", ds: 44, map: DAY_MAP, suffix: "_B", text: DAY_TEXT },
    Cat { cat: "PST", jf: "PSTQUOTE.EDT", js: 15, df: "POST.EDT", ds: 15, map: PST_MAP, suffix: "", text: PST_TEXT },
];

fn err(m: String) -> io::Error {
    io::Error::other(m)
}

/// A game as the port reads it: files of a folder first (any letter case), then its CD image.
pub struct Src {
    folder: Option<PathBuf>,
    iso: Option<Iso>,
}

impl Src {
    fn new(folder: Option<&Path>, iso: Option<&Path>) -> io::Result<Src> {
        let iso = match iso {
            Some(p) => Some(Iso::open(&p.to_string_lossy())?),
            None => None,
        };
        Ok(Src { folder: folder.map(|f| f.to_path_buf()), iso })
    }

    fn read(&mut self, rel: &str) -> io::Result<Vec<u8>> {
        if let Some(f) = &self.folder {
            if let Some(p) = crate::iso::find_any_case(f, rel) {
                if p.is_file() {
                    return fs::read(p);
                }
            }
        }
        match &mut self.iso {
            Some(i) => i.read(rel),
            None => Err(io::Error::new(io::ErrorKind::NotFound, rel.to_string())),
        }
    }
}

/// File `name` in `folder` (any letter case, the first in name order), or None.
pub fn find_file(folder: &Path, name: &str) -> Option<PathBuf> {
    let mut e: Vec<PathBuf> = fs::read_dir(folder).ok()?.flatten().map(|e| e.path()).collect();
    e.sort();
    e.into_iter().find(|p| p.is_file() && p.file_name().is_some_and(|f| f.to_string_lossy().eq_ignore_ascii_case(name)))
}

/// n byte strings of `size` at linear address `at` of a DOS/4G LE executable (tools/le.py LEImage.read).
fn le_read(d: &[u8], at: usize, len: usize) -> io::Result<Vec<u8>> {
    let u32_ = |o: usize| -> usize { d.get(o..o + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize) };
    let bad = || err("not a DOS/4G LE executable".into());
    // the LE header whose MZ stub (inner MZ of a bound DOS/4G file) points at it
    let mut le = None;
    let mut s = 0;
    while let Some(k) = d[s..].windows(4).position(|w| w == b"LE\0\0") {
        let h = s + k;
        let mut i = h;
        while let Some(m) = d[..i].windows(2).rposition(|w| w == b"MZ") {
            if m + u32_(m + 0x3C) == h {
                le = Some((h, m));
                break;
            }
            i = m;
        }
        if le.is_some() {
            break;
        }
        s = h + 1;
    }
    let (h, mz) = le.ok_or_else(bad)?;
    let (npages, ps, last) = (u32_(h + 0x14), u32_(h + 0x28), u32_(h + 0x2C));
    let (obj_tab, nobjs, page_map, data_pages) = (u32_(h + 0x40), u32_(h + 0x44), u32_(h + 0x48), u32_(h + 0x80) + mz);
    for o in 0..nobjs {
        let e = h + obj_tab + 24 * o;
        let (vsize, base, page_idx, np) = (u32_(e), u32_(e + 4), u32_(e + 12), u32_(e + 16));
        if at < base || at + len > base + vsize {
            continue;
        }
        let mut data = vec![0u8; vsize];
        for k in 0..np {
            let pidx = page_idx + k;
            let pm = h + page_map + 4 * (pidx - 1);
            let b = d.get(pm..pm + 4).ok_or_else(bad)?;
            let (num, fl) = (((b[0] as usize) << 16) | ((b[1] as usize) << 8) | b[2] as usize, b[3]);
            let size = if pidx == npages { last } else { ps };
            let off = k * ps;
            let size = if off < vsize { size.min(vsize - off) } else { 0 };
            if fl == 0 && size > 0 {
                let fo = data_pages + (num - 1) * ps;
                let src = d.get(fo..fo + size).ok_or_else(bad)?;
                data[off..off + size].copy_from_slice(src);
            }
        }
        return Ok(data[at - base..at - base + len].to_vec());
    }
    Err(err(format!("0x{:X} not in the executable", at)))
}

fn names(exe: &[u8], at: usize, size: usize, n: usize) -> io::Result<Vec<String>> {
    let b = le_read(exe, at, size * n)?;
    Ok(b.chunks(size).map(|c| latin1(c.split(|&x| x == 0).next().unwrap_or(&[])).trim().to_string()).collect())
}

fn latin1(b: &[u8]) -> String {
    b.iter().map(|&c| c as char).collect()
}

/// The members of a Sir-tech archive (tools/datarc.py members): (name, bytes), empty names skipped.
pub fn arc_read(d: &[u8]) -> Vec<(String, Vec<u8>)> {
    let u = |o: usize| d.get(o..o + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let mut out = vec![];
    for i in 0..u(20) {
        let e = 0x20 + 0x20 * i;
        if e + 0x20 > d.len() {
            break;
        }
        let name = latin1(d[e..e + 16].split(|&x| x == 0).next().unwrap_or(&[]));
        let (off, size) = (u(e + 16), u(e + 20));
        if !name.is_empty() {
            let a = off.min(d.len());
            out.push((name, d[a..(off + size).min(d.len())].to_vec()));
        }
    }
    out
}

/// Entry `n` of an offset bank (offsetbank.rs: count, offsets from the end of the table, data), up to the next offset.
fn bank_entry(b: &[u8], n: usize) -> Option<&[u8]> {
    let word = |k: usize| b.get(4 * k..4 * k + 4).map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]) as usize);
    let count = word(0)?;
    if n >= count {
        return None;
    }
    let data = b.get(4 + 4 * count..)?;
    let end = if n + 1 < count { word(n + 2)? } else { data.len() };
    data.get(word(n + 1)?..end)
}

/// A Sir-tech archive (tools/dgswap.py arc_write): header (name, cap, members + 1), entries, data at cap * 0x20.
pub fn arc_write(name: &[u8], items: &[(String, Vec<u8>)], cap: usize) -> Vec<u8> {
    let cap = cap.max(items.len() + 1);
    let mut head = vec![0u8; 16];
    let k = name.len().min(16);
    head[..k].copy_from_slice(&name[..k]);
    head.extend((cap as u32).to_le_bytes());
    head.extend(((items.len() + 1) as u32).to_le_bytes());
    head.extend([0u8; 8]);
    let data_at = cap * 0x20;
    let mut body = vec![];
    for (n, b) in items {
        let mut nm: Vec<u8> = n.chars().map(|c| c as u8).collect();
        if nm.len() < 16 {
            nm.resize(16, 0);
        }
        head.extend(nm);
        head.extend(((data_at + body.len()) as u32).to_le_bytes());
        head.extend((b.len() as u32).to_le_bytes());
        head.extend([0u8; 8]);
        body.extend_from_slice(b);
    }
    head.resize(data_at.max(head.len()), 0);
    head.extend(body);
    head
}

/// (w, h, pixels, the last 769 bytes) of a PCX picture (tools/dgswap.py pcx_decode).
fn pcx_decode(b: &[u8]) -> io::Result<(usize, usize, Vec<u8>, Vec<u8>)> {
    let h16 = |o: usize| u16::from_le_bytes([b[o], b[o + 1]]) as usize;
    if b.len() < 128 + 769 {
        return Err(err("short PCX".into()));
    }
    let (w, h, pitch) = (h16(8) - h16(4) + 1, h16(10) - h16(6) + 1, h16(66));
    let mut out = Vec::with_capacity(pitch * h);
    let mut i = 128;
    while out.len() < pitch * h {
        let c = *b.get(i).ok_or_else(|| err("PCX ends early".into()))?;
        i += 1;
        if c >= 0xC0 {
            let v = *b.get(i).ok_or_else(|| err("PCX ends early".into()))?;
            i += 1;
            out.extend(std::iter::repeat_n(v, (c & 0x3F) as usize));
        } else {
            out.push(c);
        }
    }
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        px.extend_from_slice(&out[y * pitch..y * pitch + w]);
    }
    Ok((w, h, px, b[b.len() - 769..].to_vec()))
}

fn pcx_encode(w: usize, h: usize, px: &[u8], pal: &[u8], hdr: &[u8]) -> Vec<u8> {
    let mut o = hdr[..128].to_vec();
    for (k, v) in [0usize, 0, w - 1, h - 1].iter().enumerate() {
        o[4 + 2 * k..6 + 2 * k].copy_from_slice(&(*v as u16).to_le_bytes());
    }
    o[66..68].copy_from_slice(&(w as u16).to_le_bytes());
    for y in 0..h {
        let row = &px[y * w..(y + 1) * w];
        let mut x = 0;
        while x < w {
            let (c, mut n) = (row[x], 1);
            while x + n < w && row[x + n] == c && n < 63 {
                n += 1;
            }
            if n > 1 || c >= 0xC0 {
                o.extend([0xC0 | n as u8, c]);
            } else {
                o.push(c);
            }
            x += n;
        }
    }
    o.extend_from_slice(pal);
    o
}

/// EDT record bytes decoded (+1 encoding, the space stays).
fn edt_decode(raw: &[u8]) -> Vec<u8> {
    raw.iter().map(|&c| if c == 0x20 { c } else { c.wrapping_sub(1) }).collect()
}

fn edt_encode(t: &str) -> Vec<u8> {
    t.bytes().map(|c| if c == 0x20 { c } else { c + 1 }).collect()
}

/// DG's unwritten lines: "Member <digits> Bug " at the start (decoded).
fn placeholder(raw: &[u8]) -> bool {
    let t = edt_decode(raw);
    let Some(r) = t.strip_prefix(b"Member ") else { return false };
    let n = r.iter().take_while(|c| c.is_ascii_digit()).count();
    n > 0 && r[n..].starts_with(b" Bug ")
}

fn alt_norm(raw: &[u8]) -> Vec<u8> {
    edt_decode(raw).iter().map(|c| c.to_ascii_lowercase()).filter(|c| c.is_ascii_lowercase()).collect()
}

fn rec(t: &[u8], at: usize) -> &[u8] {
    let a = at.min(t.len());
    &t[a..(at + 200).min(t.len())]
}

fn first(r: &[u8]) -> &[u8] {
    r.split(|&x| x == 0).next().unwrap_or(&[])
}

fn put(t: &mut [u8], at: usize, b: &[u8]) {
    t[at..at + b.len()].copy_from_slice(b);
}

/// EYE RULE for face cell n of a 320 wide sheet: the row with the best score (the first on a tie).
fn eye_row(px: &[u8], w: usize, n: usize) -> u8 {
    let (cx, cy) = (28 * (n % 11), 29 * (n / 11));
    let g = |r: usize| &px[(cy + r) * w + cx..(cy + r) * w + cx + 28];
    let mut best = (0usize, 0usize);
    for y in 0..24 {
        let s: usize = [25, 27].iter().flat_map(|&st| [0, 1].map(|k| (st, k)))
            .map(|(st, k)| g(y + k).iter().zip(g(st + k)).filter(|(a, b)| a == b).count()).sum();
        if y == 0 || s > best.0 {
            best = (s, y);
        }
    }
    best.1 as u8
}

type Files = std::collections::BTreeMap<String, Vec<u8>>;

struct Conv {
    game: Src,
    dg_hd: PathBuf,
    dg_cd: Src,
    prof: Vec<u8>,
    ja_prof: Vec<u8>,
    ja_greed: Vec<u8>,
    item: HashMap<u8, u8>,
    dg_items: Vec<String>,
}

fn read_any(dir: &Path, rel: &str) -> io::Result<Vec<u8>> {
    crate::iso::read_any_case(dir, rel).ok_or_else(|| err(format!("no {} in {}", rel, dir.display())))
}

impl Conv {
    fn new(mut game: Src, dg: &Path) -> io::Result<Conv> {
        let (dg_hd, dg_cd) = if dg.join("rom").is_dir() && dg.join("cd").is_dir() {
            (dg.join("rom"), Src::new(Some(&dg.join("cd")), None)?)
        } else {
            let iso = find_file(dg, "jadg.gog").ok_or_else(|| err(format!("no jadg.gog in {}", dg.display())))?;
            (dg.to_path_buf(), Src::new(None, Some(&iso))?)
        };
        let prof = read_any(&dg_hd, "EDT/PROF.EDT")?;
        let ja_prof = game.read("EDT/NEWPROF.EDT")?;
        let dn = names(&read_any(&dg_hd, "DG.EXE")?, 0x10BD27, 17, 126)?;
        let ja_exe = game.read("JA.EXE")?;
        let jn = names(&ja_exe, 0x96AEF, 15, 80)?;
        let ja_greed = le_read(&ja_exe, 0x955ED, 64)?;
        let mut item = HashMap::new();
        for (i, n) in dn.iter().enumerate() {
            let m = SWAPS.iter().find(|(a, _)| a == n).map_or(n.as_str(), |(_, b)| b);
            if let Some(j) = jn.iter().position(|x| x == m) {
                item.insert(i as u8, j as u8);
            }
        }
        item.insert(0, 0);
        Ok(Conv { game, dg_hd, dg_cd, prof, ja_prof, ja_greed, item, dg_items: dn })
    }

    fn profile(&self, d: usize) -> io::Result<(Vec<u8>, usize)> {
        let src = self.prof.get(12 + 144 * d..12 + 144 * (d + 1)).ok_or_else(|| err("short PROF.EDT".into()))?;
        let ja = &self.ja_prof;
        let mut r = vec![0u8; 90];
        r[0..0x28].copy_from_slice(&src[0x18..0x40]);
        let sal = u32::from_le_bytes([src[0x14], src[0x15], src[0x16], src[0x17]]).min(0xFFFF);
        r[0x28..0x2A].copy_from_slice(&(sal as u16).to_le_bytes());
        for (jo, dof) in PROF_MAP {
            r[jo] = src[dof];
        }
        for jo in [0x3A, 0x3C] {
            let v = r[jo] as usize;
            r[jo] = if DG_IDS.contains(&v) && v != DG_SKIP { (v + SHIFT) as u8 } else if v < 60 { v as u8 } else { 99 };
        }
        if r[0x2F] > 8 || r[0x2F] == 7 {
            r[0x2F] = 0;
        }
        let sals: Vec<u32> = (0..60).map(|i| u16::from_le_bytes([ja[90 * i + 0x28], ja[90 * i + 0x29]]) as u32).collect();
        let tmpl = (0..60).min_by_key(|&i| (sals[i].abs_diff(sal), i)).unwrap_or(0);
        for o in 0x2A..0x50 {
            if PROF_MAP.iter().any(|(j, _)| *j == o) {
                continue;
            }
            let v0 = ja[o];
            if (0..60).all(|i| ja[90 * i + o] == v0) {
                r[o] = v0;
            } else if NO_SOURCE.contains(&o) {
                r[o] = ja[90 * tmpl + o];
            } else {
                return Err(err(format!("profile byte 0x{:X} has no source", o)));
            }
        }
        let mut kit: Vec<u8> = src[0x60..0x6C].to_vec();
        if kit[10] != 0 || kit[11] != 0 {
            return Err(err(format!("DG merc {}: gear set 1 places 10/11 not empty", d)));
        }
        kit.truncate(10);
        kit.swap(0, 1);
        for (k, v) in kit.iter().enumerate() {
            r[0x50 + k] = *self.item.get(v).ok_or_else(|| {
                err(format!("DG merc {}: item {:?} has no JA1 item", d, self.dg_items.get(*v as usize)))
            })?;
        }
        Ok((r, tmpl))
    }

    fn dg_arc(&mut self, rel: &str) -> io::Result<Vec<(String, Vec<u8>)>> {
        Ok(arc_read(&self.dg_cd.read(rel)?))
    }

    fn alternates(&mut self, files: &mut Files) -> io::Result<()> {
        for c in &CATS {
            let t = self.game.read(&format!("EDT/{}", c.jf))?;
            let dt = read_any(&self.dg_hd, &format!("EDT/{}", c.df))?;
            let mut out = vec![0u8; 200 * c.js * 60];
            for n in 0..60 {
                let Ok(items) = self.dg_arc(&format!("{}/{}{}", c.cat, n, c.suffix)) else { continue };
                let items: HashMap<String, Vec<u8>> = items.into_iter().map(|(m, b)| (m.to_ascii_uppercase(), b)).collect();
                let mut new = vec![];
                let mut map = c.map.to_vec();
                map.sort();
                for (jq, dq) in map {
                    let raw = first(rec(&dt, 200 * (c.ds * n + dq)));
                    if raw.is_empty() || placeholder(raw) {
                        continue;
                    }
                    let ja = first(rec(&t, 200 * (c.js * n + jq)));
                    if ja.is_empty() || placeholder(ja) || alt_norm(raw) == alt_norm(ja) {
                        continue;
                    }
                    let mut parts: Vec<(&str, &Vec<u8>)> = ["", "A", "B"].iter()
                        .filter_map(|s| items.get(&format!("{}{}{}{}.8", n, c.cat, dq, s)).map(|b| (*s, b))).collect();
                    if parts.is_empty() {
                        continue;
                    }
                    if parts[0].0.is_empty() {
                        parts.truncate(1);
                    }
                    put(&mut out, 200 * (c.js * n + jq), raw);
                    new.extend(parts.into_iter().map(|(s, b)| (format!("{}{}{}{}.8", n, c.cat, jq, s), b.clone())));
                }
                if !new.is_empty() {
                    files.insert(format!("DGALT/{}/{}", c.cat, n), arc_write(n.to_string().as_bytes(), &new, 80));
                }
            }
            files.insert(format!("DGALT/{}", c.jf), out);
        }
        for n in 0..60 {
            let Ok(dg) = self.dg_arc(&format!("SNDS/{}", n)) else { continue };
            let Ok(ja) = self.game.read(&format!("SNDS/{}", n)) else { continue };
            let ja: HashMap<String, Vec<u8>> = arc_read(&ja).into_iter().map(|(m, b)| (m.to_ascii_uppercase(), b)).collect();
            let new: Vec<(String, Vec<u8>)> = dg.into_iter().filter(|(m, b)| {
                let u = m.to_ascii_uppercase();
                SNDS_ALT.contains(&u.as_str()) && ja.get(&u).is_some_and(|j| j != b)
            }).collect();
            if !new.is_empty() {
                files.insert(format!("DGALT/SNDS/{}", n), arc_write(n.to_string().as_bytes(), &new, 80));
            }
        }
        // #76 merc_perks Lab Rat: Larry's bonus line DG DAY 31 in its own files (DGALT slot 29 is the dg_voices map
        // JA1 29 <- DG 20): DGALT/PERKS.EDT = the one 200-byte record, DGALT/PERKS/12 = its voice as member 12DAY29.8.
        let dt = read_any(&self.dg_hd, "EDT/DAY.EDT")?;
        let raw = first(rec(&dt, 200 * (44 * PERK_LARRY + PERK_DG_Q))).to_vec();
        let voice = self.dg_arc(&format!("DAY/{}_B", PERK_LARRY)).ok().and_then(|items| {
            items.into_iter().find(|(m, _)| m.eq_ignore_ascii_case(&format!("{}DAY{}.8", PERK_LARRY, PERK_DG_Q))).map(|(_, b)| b)
        });
        if let (false, Some(v)) = (raw.is_empty(), voice) {
            let mut r = vec![0u8; 200];
            put(&mut r, 0, &raw);
            files.insert("DGALT/PERKS.EDT".into(), r);
            let member = vec![(format!("{}DAY{}.8", PERK_LARRY, PERK_JA_Q), v)];
            files.insert(format!("DGALT/PERKS/{}", PERK_LARRY), arc_write(PERK_LARRY.to_string().as_bytes(), &member, 80));
        }
        // Mod dg_lines (#137): three lines with no JA1 slot, of the 60 and of the 9 mercs, under their DG numbers.
        let mut out = vec![0u8; 200 * LINES.len() * (DG_IDS.end + SHIFT)];
        for d in (0..DG_IDS.end).filter(|&d| d != DG_SKIP) {
            let n = if d < DG_IDS.start { d } else { d + SHIFT };
            let Ok(items) = self.dg_arc(&format!("DAY/{}_B", d)) else { continue };
            let items: HashMap<String, Vec<u8>> = items.into_iter().map(|(m, b)| (m.to_ascii_uppercase(), b)).collect();
            let mut new = vec![];
            for (k, q) in LINES.iter().enumerate() {
                let raw = first(rec(&dt, 200 * (44 * d + q)));
                let Some(v) = items.get(&format!("{}DAY{}.8", d, q)).filter(|_| !raw.is_empty() && !placeholder(raw)) else { continue };
                put(&mut out, 200 * (LINES.len() * n + k), raw);
                new.push((format!("{}DAY{}.8", n, q), v.clone()));
            }
            if !new.is_empty() {
                files.insert(format!("DGALT/LINES/{}", n), arc_write(n.to_string().as_bytes(), &new, 80));
            }
        }
        files.insert("DGALT/LINES.EDT".into(), out);
        Ok(())
    }

    /// `MICK_FILE` from the members `main` of the Deadly Games DAT/MAIN.DAT, his text and his voice archives.
    fn micky(&mut self, main: &HashMap<String, Vec<u8>>) -> io::Result<Vec<u8>> {
        let mut out = vec![];
        for (m, w, h) in MICK_PICS {
            let b = main.get(m).ok_or_else(|| err(format!("no {} in DG DAT/MAIN.DAT", m)))?;
            let (pw, ph, ..) = pcx_decode(b)?;
            if (pw, ph) != (w, h) {
                return Err(err(format!("DG picture {}: {} x {}", m, pw, ph)));
            }
            out.push((m.to_string(), b.clone()));
        }
        let text = self.dg_cd.read("EDT/MICKY.EDT")?;
        let mut voice = HashMap::new();
        for a in MICK_VOICES {
            voice.extend(self.dg_arc(a)?.into_iter().map(|(n, b)| (n.to_ascii_uppercase(), b)));
        }
        let mut lines: Vec<usize> = MICK_LINES.iter().flat_map(|(_, l)| l.iter().copied()).collect();
        lines.sort_unstable();
        let voices = lines.iter().map(|&n| {
            let m = format!("MIC{}.8", n);
            let b = voice.remove(&m).filter(|b| !b.is_empty() && !first(rec(&text, 200 * n)).is_empty());
            b.map(|b| (m, b)).ok_or_else(|| err(format!("DG Micky line {} has no text or no voice", n)))
        }).collect::<io::Result<Vec<_>>>()?;
        out.push(("MICKY.EDT".into(), text));
        out.extend(voices);
        // one empty entry at the end: the readers take `members + 1` entries, and the data starts with no zero byte
        Ok(arc_write(b"dgmick", &out, out.len() + 2))
    }

    fn build(&mut self) -> io::Result<Files> {
        let mut files = Files::new();
        let dg_in: Vec<usize> = DG_IDS.filter(|&d| d != DG_SKIP).collect();
        // 1. profiles
        let mut prof = self.ja_prof.clone();
        if prof.len() % 90 != 0 || prof.len() > 90 * 67 {
            return Err(err("NEWPROF.EDT size".into()));
        }
        prof.resize(90 * 67, 0);
        let mut templates = HashMap::new();
        for d in DG_IDS {
            if d == DG_SKIP {
                prof.extend([0u8; 90]);
                continue;
            }
            let (r, t) = self.profile(d)?;
            templates.insert(d + SHIFT, t);
            prof.extend(r);
        }
        files.insert("EDT/NEWPROF.EDT".into(), prof);
        files.insert("DAT/DGGREED.DAT".into(),
                     DG_IDS.map(|d| templates.get(&(d + SHIFT)).map_or(0, |&t| self.ja_greed[t])).collect());
        // 2. text + voices
        for c in &CATS {
            let mut t = self.game.read(&format!("EDT/{}", c.jf))?;
            let rl = 200 * c.js;
            if t.len() % rl != 0 || t.len() > rl * 67 {
                return Err(err(format!("{} size", c.jf)));
            }
            t.resize(rl * 67, 0);
            let dt = read_any(&self.dg_hd, &format!("EDT/{}", c.df))?;
            for d in DG_IDS {
                let mut blk = vec![0u8; rl];
                if d == DG_SKIP {
                    t.extend(blk);
                    continue;
                }
                for &(jq, dq) in c.map {
                    let r = rec(&dt, 200 * (c.ds * d + dq)).to_vec();
                    blk[200 * jq..200 * jq + r.len()].copy_from_slice(&r);
                }
                for jq in 0..c.js {
                    if placeholder(first(&blk[200 * jq..200 * (jq + 1)])) {
                        blk[200 * jq..200 * (jq + 1)].fill(0);
                    }
                }
                for &(jq, text) in c.text {
                    if blk[200 * jq..200 * (jq + 1)].iter().all(|&b| b == 0) {
                        put(&mut blk, 200 * jq, &edt_encode(&format!("\"{}\" ", text)));
                    }
                }
                t.extend(blk);
                let items: HashMap<String, Vec<u8>> = self.dg_arc(&format!("{}/{}{}", c.cat, d, c.suffix))?
                    .into_iter().map(|(m, b)| (m.to_ascii_uppercase(), b)).collect();
                let mut map = c.map.to_vec();
                map.sort();
                let mut new = vec![];
                for (jq, dq) in map {
                    for s in ["", "A", "B"] {
                        if let Some(b) = items.get(&format!("{}{}{}{}.8", d, c.cat, dq, s)) {
                            new.push((format!("{}{}{}{}.8", d + SHIFT, c.cat, jq, s), b.clone()));
                        }
                    }
                }
                files.insert(format!("{}/{}", c.cat, d + SHIFT), arc_write((d + SHIFT).to_string().as_bytes(), &new, 80));
            }
            files.insert(format!("EDT/{}", c.jf), t);
        }
        self.alternates(&mut files)?;
        let mut b = self.game.read("EDT/BIOQUOTE.EDT")?;
        if b.len() % 320 != 0 || b.len() > 320 * 67 {
            return Err(err("BIOQUOTE.EDT size".into()));
        }
        b.resize(320 * 67, 0);
        let bio = read_any(&self.dg_hd, "EDT/BIO.EDT")?;
        for d in DG_IDS {
            if d == DG_SKIP {
                b.extend([0u8; 320]);
            } else {
                b.extend_from_slice(&bio[(320 * d).min(bio.len())..(320 * (d + 1)).min(bio.len())]);
            }
        }
        files.insert("EDT/BIOQUOTE.EDT".into(), b);
        // 3. barks
        for &d in &dg_in {
            let items = self.dg_arc(&format!("SNDS/{}", d))?;
            files.insert(format!("SNDS/{}", d + SHIFT), arc_write((d + SHIFT).to_string().as_bytes(), &items, 80));
        }
        // 4. faces, death morphs, eye rows
        let main = self.game.read("DAT/MAIN.DAT")?;
        let (items, name) = (arc_read(&main), first(&main[..16]).to_vec());
        let cap = u32::from_le_bytes([main[16], main[17], main[18], main[19]]) as usize;
        let dmain: HashMap<String, Vec<u8>> = self.dg_arc("DAT/MAIN.DAT")?.into_iter().collect();
        let get = |m: &HashMap<String, Vec<u8>>, k: &str| m.get(k).cloned().ok_or_else(|| err(format!("no {} in DG MAIN.DAT", k)));
        let (dw, _, dpx, _) = pcx_decode(&get(&dmain, "FACES.PCX")?)?;
        let cell = |px: &mut [u8], w: usize, s: usize, t: usize| {
            let (sx, sy, tx, ty) = (28 * (s % 11), 29 * (s / 11), 28 * (t % 11), 29 * (t / 11));
            for rr in 0..29 {
                px[(ty + rr) * w + tx..(ty + rr) * w + tx + 28].copy_from_slice(&dpx[(sy + rr) * dw + sx..(sy + rr) * dw + sx + 28]);
            }
        };
        let mut new = vec![];
        let mut sheet = vec![];
        for (n, data) in items {
            let mut data = data;
            if n == "FACES.PCX" {
                let (w, h, mut px, pal) = pcx_decode(&data)?;
                if w != 320 || h > FACE_ROWS {
                    return Err(err("FACES.PCX size".into()));
                }
                px.resize(w * FACE_ROWS, 0);
                for &d in &dg_in {
                    cell(&mut px, w, d, d + SHIFT);
                }
                data = pcx_encode(w, FACE_ROWS, &px, &pal, &data);
                sheet = px;
            }
            new.push((n, data));
        }
        for &d in &dg_in {
            new.push(((d + SHIFT).to_string(), get(&dmain, &d.to_string())?));
        }
        files.insert("DAT/MAIN.DAT".into(), arc_write(&name, &new, cap));
        let mut faces = vec![];
        for (n, data) in &new {
            let mut data = data.clone();
            if n == "FACES.PCX" {
                let (w, h, mut px, pal) = pcx_decode(&data)?;
                for &d in &FACE_SMALL {
                    cell(&mut px, w, d, d);
                }
                data = pcx_encode(w, h, &px, &pal, &data);
            } else if FACE_BIG.iter().any(|d| d.to_string() == *n) {
                data = get(&dmain, n)?;
            }
            faces.push((n.clone(), data));
        }
        files.insert("DAT/DGFACES.DAT".into(), arc_write(&name, &faces, cap));
        let mf = self.game.read("DAT/MF2.DAT")?;
        let mut items = arc_read(&mf);
        let mcap = u32::from_le_bytes([mf[16], mf[17], mf[18], mf[19]]) as usize;
        let dmf: HashMap<String, Vec<u8>> = self.dg_arc("DAT/MF2.DAT")?.into_iter().map(|(m, b)| (m.to_ascii_uppercase(), b)).collect();
        for &d in &dg_in {
            items.push((format!("MORF{}.PCC", d + SHIFT), get(&dmf, &format!("MORF{}.PCC", d))?));
        }
        files.insert("DAT/MF2.DAT".into(), arc_write(first(&mf[..16]), &items, mcap));
        files.insert("DAT/DGEYES.DAT".into(),
                     DG_IDS.map(|d| if d + SHIFT == EMPTY { 0 } else { eye_row(&sheet, 320, d + SHIFT) }).collect());
        // 5. the Uzi (Insert #16242 part 3)
        let mut uzi = vec![];
        for (bank, member) in [("DAT/INV.DAT", "UZI.PIC"), ("DAT/SINV.DAT", "UZI.SPR")] {
            let b = self.dg_cd.read(bank)?;
            let e = bank_entry(&b, UZI_PIC).filter(|e| if member == "UZI.PIC" { e.len() == GUN_PIC_LEN } else { !e.is_empty() });
            uzi.push((member.to_string(), e.ok_or_else(|| err(format!("no Uzi picture in DG {}", bank)))?.to_vec()));
        }
        let shot = self.dg_arc("FX/OVER")?.into_iter().find(|(n, _)| n.eq_ignore_ascii_case("UZI.8"));
        uzi.push(("UZI.8".into(), shot.ok_or_else(|| err("no UZI.8 in DG FX/OVER".into()))?.1));
        let inv = self.dg_cd.read("DAT/INV.DAT")?;
        let snake = bank_entry(&inv, SNAKE_PIC).filter(|e| e.len() == GUN_PIC_LEN);
        uzi.push(("SNAKE.PIC".into(), snake.ok_or_else(|| err("no revolver picture in DG DAT/INV.DAT".into()))?.to_vec()));
        let steel = bank_entry(&inv, UZIMOD_PIC).filter(|e| e.len() == GUN_PIC_LEN);
        uzi.push(("UZIMOD.PIC".into(), steel.ok_or_else(|| err("no picture 26 in DG DAT/INV.DAT".into()))?.to_vec()));
        files.insert(GUNS_FILE.into(), arc_write(b"dgguns", &uzi, 5));
        files.insert(MICK_FILE.into(), self.micky(&dmain)?);
        Ok(files)
    }
}

/// The JA1 rule of tools/dgconvert.py `install` folder parts: an existing folder in any case, else a new one.
fn dir_for(ja: &Path, p: &mut PathBuf, part: &str, rows: &mut Vec<(String, String)>) -> io::Result<()> {
    let mut hit: Vec<PathBuf> = fs::read_dir(&*p)?.flatten().map(|e| e.path())
        .filter(|q| q.is_dir() && q.file_name().is_some_and(|f| f.to_string_lossy().eq_ignore_ascii_case(part))).collect();
    hit.sort();
    match hit.first() {
        Some(h) => *p = h.clone(),
        None => {
            *p = p.join(part);
            fs::create_dir(&*p)?;
            rows.push(("dir".into(), rel(ja, p)));
        }
    }
    Ok(())
}

fn rel(ja: &Path, p: &Path) -> String {
    p.strip_prefix(ja).unwrap_or(p).components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/")
}

/// The rows of DGMOD-BACKUP/FILES.TXT in `ja` (kind, path), or None without the file.
pub fn backup_rows(ja: &Path) -> Option<Vec<(String, String)>> {
    let t = fs::read_to_string(ja.join(BACKUP).join("FILES.TXT")).ok()?;
    Some(t.lines().filter_map(|l| l.split_once('\t')).map(|(a, b)| (a.to_string(), b.to_string())).collect())
}

/// True when `ja` holds a whole conversion of this converter version (FILES.TXT: `version` = VERSION, `done` row).
pub fn done(ja: &Path) -> bool {
    backup_rows(ja).is_some_and(|r| {
        r.iter().any(|(k, v)| k == "version" && v == &VERSION.to_string()) && r.iter().any(|(k, _)| k == "done")
    })
}

/// #147: one conversion or removal at a time per game folder. Waits up to `wait` for another process; true = it had to
/// wait. A file system with no locks gives no error: the work goes on without one.
fn lock(ja: &Path, wait: std::time::Duration) -> io::Result<(fs::File, bool)> {
    let f = fs::OpenOptions::new().create(true).truncate(false).write(true).open(ja.join(LOCK))?;
    let t = std::time::Instant::now();
    let mut waited = false;
    while let Err(fs::TryLockError::WouldBlock) = f.try_lock() {
        if t.elapsed() >= wait {
            return Err(io::Error::new(io::ErrorKind::WouldBlock, "another setup converts the files now; close it and start again"));
        }
        waited = true;
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    Ok((f, waited))
}

/// Undo an install (`remove_files`) under the lock.
pub fn remove(ja: &Path) -> io::Result<bool> {
    if !ja.join(BACKUP).is_dir() {
        return Ok(false);
    }
    let _lock = lock(ja, LOCK_WAIT)?;
    remove_files(ja)
}

/// Undo an install (tools/dgconvert.py remove): delete the written files, put the originals back, delete the new
/// folders and the backup. Ok(false) when there was nothing to remove. Insert #14698 C: every backup is checked first
/// (a missing or unreadable one = an error that names it, and nothing changes); each original goes back by a copy to
/// a temp name and a rename over the installed file; the backup folder goes only after every file is back.
fn remove_files(ja: &Path) -> io::Result<bool> {
    let Some(rows) = backup_rows(ja) else { return Ok(false) };
    let bk = ja.join(BACKUP);
    let path = |r: &str| r.split('/').fold(ja.to_path_buf(), |p, s| p.join(s));
    let saved = |r: &str| r.split('/').fold(bk.clone(), |p, s| p.join(s));
    for (kind, r) in &rows {
        if kind == "old" && fs::File::open(saved(r)).and_then(|f| f.metadata()).map_or(true, |m| !m.is_file()) {
            return Err(io::Error::new(io::ErrorKind::NotFound, format!(
                "the backup {} is missing or unreadable: nothing was removed, {} is kept", rel(ja, &saved(r)), BACKUP)));
        }
    }
    for (kind, r) in &rows {
        let p = path(r);
        if kind == "new" && p.is_file() {
            fs::remove_file(&p)?;
        }
        if kind == "old" {
            let mut t = p.clone().into_os_string();
            t.push(".dgtmp");
            let t = PathBuf::from(t);
            fs::copy(saved(r), &t)?;
            if let Err(e) = fs::rename(&t, &p) {
                let _ = fs::remove_file(&t);
                return Err(e);
            }
        }
    }
    let mut dirs: Vec<&(String, String)> = rows.iter().filter(|(k, _)| k == "dir").collect();
    dirs.sort_by_key(|(_, r)| std::cmp::Reverse(r.matches('/').count()));
    for (_, r) in dirs {
        let p = path(r);
        if p.is_dir() && fs::read_dir(&p).is_ok_and(|mut e| e.next().is_none()) {
            fs::remove_dir(&p)?;
        }
    }
    fs::remove_dir_all(&bk)?;
    Ok(true)
}

/// Convert (`install_locked`) under the lock.
pub fn install(ja: &Path, dg: &Path) -> io::Result<usize> {
    let _lock = lock(ja, LOCK_WAIT)?;
    install_locked(ja, dg)
}

/// Convert the DG install `dg` into the JA1 game folder `ja` (tools/dgconvert.py install): an older conversion goes
/// first; each replaced original goes to DGMOD-BACKUP/, FILES.TXT lists what was written (before the write, so a
/// stopped run can be removed). Returns the number of files. On an error the folder is put back as it was.
fn install_locked(ja: &Path, dg: &Path) -> io::Result<usize> {
    remove_files(ja)?;
    let r = install_files(ja, dg);
    if let Err(e) = &r {
        if let Err(e2) = remove_files(ja) {
            return Err(io::Error::new(e.kind(), format!("{}; putting the folder back failed too: {}", e, e2)));
        }
    }
    r
}

fn install_files(ja: &Path, dg: &Path) -> io::Result<usize> {
    let iso = find_file(ja, "ja1.gog");
    let mut c = Conv::new(Src::new(Some(ja), iso.as_deref())?, dg)?;
    let files = c.build()?;
    let bk = ja.join(BACKUP);
    fs::create_dir_all(&bk)?;
    let list = bk.join("FILES.TXT");
    let log = |rows: &[(String, String)]| -> io::Result<()> {
        use std::io::Write;
        let mut f = fs::OpenOptions::new().create(true).append(true).open(&list)?;
        for (k, r) in rows {
            writeln!(f, "{}\t{}", k, r)?;
        }
        Ok(())
    };
    log(&[("version".into(), VERSION.to_string())])?;
    for (r, data) in &files {
        let parts: Vec<&str> = r.split('/').collect();
        let mut p = ja.to_path_buf();
        let mut rows = vec![];
        for part in &parts[..parts.len() - 1] {
            dir_for(ja, &mut p, part, &mut rows)?;
        }
        let name = parts[parts.len() - 1];
        let old = find_file(&p, name);
        let dst = old.clone().unwrap_or_else(|| p.join(name));
        let rr = rel(ja, &dst);
        if let Some(o) = &old {
            let b = rr.split('/').fold(bk.clone(), |q, s| q.join(s));
            if let Some(par) = b.parent() {
                fs::create_dir_all(par)?;
            }
            fs::copy(o, &b)?;
        }
        rows.push((if old.is_some() { "old" } else { "new" }.into(), rr));
        log(&rows)?;
        fs::write(&dst, data)?;
    }
    log(&[("done".into(), files.len().to_string())])?;
    Ok(files.len())
}

/// The folders to search for an install of `gog` (tools/dgconvert.py search_roots): (folder, depth).
pub fn search_roots(base: &Path, gog: &str) -> Vec<(PathBuf, usize)> {
    let mut r = vec![(base.join("game"), 2), (base.to_path_buf(), 2)];
    let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    r.push((PathBuf::from(format!("{}{}", drive, std::path::MAIN_SEPARATOR)).join("GOG Games").join(gog), 0));
    for v in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Ok(p) = std::env::var(v) {
            if !p.is_empty() {
                r.push((PathBuf::from(p).join("GOG Galaxy").join("Games").join(gog), 0));
            }
        }
    }
    if let Some(h) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        let h = PathBuf::from(h);
        r.push((h.join("GOG Games").join(gog), 0));
        r.push((h.join("Games").join("Heroic").join(gog), 0));
    }
    r
}

/// `folder` or a subfolder down to `depth` levels (in name order) that holds every file of `need`.
pub fn scan(folder: &Path, depth: usize, need: &[&str]) -> Option<PathBuf> {
    if need.iter().all(|n| find_file(folder, n).is_some()) {
        return Some(folder.to_path_buf());
    }
    if depth == 0 || !folder.is_dir() {
        return None;
    }
    let mut e: Vec<PathBuf> = fs::read_dir(folder).ok()?.flatten().map(|e| e.path()).collect();
    e.sort();
    e.into_iter().filter(|p| p.is_dir() && p.file_name().is_some_and(|f| f != BACKUP))
        .find_map(|p| scan(&p, depth - 1, need))
}

/// The Deadly Games install (DG.EXE + jadg.gog) beside the program `base`, else in the GOG folders.
pub fn find_dg(base: &Path) -> Option<PathBuf> {
    search_roots(base, GOG_DG).iter().find_map(|(f, d)| scan(f, *d, &["jadg.gog", "DG.EXE"]))
}

/// A GOG Deadly Games installer beside the program (only that: the port cannot unpack it).
pub fn dg_installer(base: &Path) -> bool {
    [base.join("game"), base.to_path_buf()].iter().any(|d| {
        fs::read_dir(d).is_ok_and(|e| e.flatten().any(|e| {
            let n = e.file_name().to_string_lossy().to_ascii_lowercase();
            n.starts_with("setup_jagged_alliance_-_deadly_games") && n.ends_with(".exe")
        }))
    })
}

/// What the setup start did about the Deadly Games files (setup.rs `auto_convert`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Auto {
    /// Nothing to do: no DG row lacks its files, and the folder holds no older or broken conversion.
    Nothing,
    /// Converted: the number of files written.
    Converted(usize),
    /// No Deadly Games install found; true when only its GOG installer is there.
    NotFound(bool),
    /// The conversion failed (the folder is as it was).
    Failed(String),
}

/// Insert #14014 item 3: convert at setup start when `need` (a DG row lacks its files) or when the game folder `ja`
/// holds a conversion of another version or a stopped one (item 5). The install is searched from `base`.
pub fn auto(ja: &Path, base: &Path, need: bool) -> Auto {
    let stale = backup_rows(ja).is_some() && !done(ja);
    if !need && !stale {
        return Auto::Nothing;
    }
    match find_dg(base) {
        None => Auto::NotFound(dg_installer(base)),
        Some(dg) => {
            let r = lock(ja, LOCK_WAIT).and_then(|(_lock, waited)| {
                // #147: a second setup start waited while the first one converted: its files are there now.
                if waited && done(ja) { Ok(None) } else { install_locked(ja, &dg).map(Some) }
            });
            match r {
                Ok(None) => Auto::Nothing,
                Ok(Some(n)) => Auto::Converted(n),
                Err(e) => Auto::Failed(e.to_string()),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The PCX coder round trip and the archive writer layout (header, entry, data at cap * 0x20).
    #[test]
    fn pcx_and_archive_round_trip() {
        let px: Vec<u8> = (0..4 * 3).map(|i| if i < 6 { 0xC5 } else { i as u8 }).collect();
        let mut hdr = vec![0u8; 128];
        hdr[0] = 10;
        let b = pcx_encode(4, 3, &px, &[7u8; 769], &hdr);
        let (w, h, got, pal) = pcx_decode(&b).unwrap();
        assert_eq!((w, h, got, pal), (4, 3, px, vec![7u8; 769]));
        let a = arc_write(b"X", &[("A.8".into(), vec![1, 2]), ("B".into(), vec![3])], 2);
        assert_eq!(a.len(), 3 * 0x20 + 3);
        assert_eq!(arc_read(&a), vec![("A.8".to_string(), vec![1, 2]), ("B".to_string(), vec![3])]);
        assert!(placeholder(&edt_encode("Member 12 Bug 3")) && !placeholder(&edt_encode("Member Bug ")));
    }

    /// #147: a second conversion waits for the first, gives up after its time, and a lock file left behind blocks nobody.
    #[test]
    fn one_conversion_at_a_time() {
        use std::time::Duration;
        let d = std::env::temp_dir().join(format!("ja1_dglock_{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join(LOCK), "").unwrap();
        let (first, waited) = lock(&d, Duration::ZERO).unwrap();
        assert!(!waited, "an old lock file with no owner blocks");
        assert_eq!(lock(&d, Duration::from_millis(60)).unwrap_err().kind(), io::ErrorKind::WouldBlock);
        let d2 = d.clone();
        let t = std::thread::spawn(move || lock(&d2, Duration::from_secs(20)).unwrap().1);
        std::thread::sleep(Duration::from_millis(200));
        assert!(!t.is_finished(), "the second one did not wait");
        drop(first);
        assert!(t.join().unwrap(), "it waited and does not say so");
        fs::remove_dir_all(&d).unwrap();
    }

    /// Insert #16242 part 3: an entry of an offset bank ends at the next offset, the last one at the file end.
    #[test]
    fn bank_entries_end_at_the_next_offset() {
        let mut b = vec![];
        for w in [3u32, 0, 2, 5] {
            b.extend(w.to_le_bytes());
        }
        b.extend([1, 2, 3, 4, 5, 6]);
        assert_eq!([0, 1, 2, 3].map(|n| bank_entry(&b, n).map(|e| e.to_vec())),
                   [Some(vec![1, 2]), Some(vec![3, 4, 5]), Some(vec![6]), None]);
        assert_eq!(bank_entry(&b[..9], 1), None, "a table past the file end");
    }

    /// Insert #16340 part 4: Micky's file from a made-up CD folder: each member unchanged, the voices in line order, and an
    /// error that names the fault for a picture of another size, a line with no voice and a line with no text.
    #[test]
    fn micky_file_members_and_faults() {
        let cd = std::env::temp_dir().join(format!("ja1_dgmick_{}", std::process::id()));
        let _ = fs::remove_dir_all(&cd);
        for d in ["MIC", "EDT"] {
            fs::create_dir_all(cd.join(d)).unwrap();
        }
        let mut lines: Vec<usize> = MICK_LINES.iter().flat_map(|(_, l)| l.iter().copied()).collect();
        lines.sort_unstable();
        assert!(lines.windows(2).all(|w| w[0] < w[1]) && lines[lines.len() - 1] < 211, "a line twice, or past the text");
        let write = |skip: Option<usize>| {
            for (k, a) in MICK_VOICES.iter().enumerate() {
                let m: Vec<_> = lines.iter().rev().filter(|&&n| (n > 78) as usize + (n > 151) as usize == k && Some(n) != skip)
                    .map(|n| (format!("mic{}.8", n), vec![*n as u8; 3])).collect();
                fs::write(cd.join(a), arc_write(b"96", &m, 0)).unwrap();
            }
        };
        write(None);
        let mut text = vec![b'B'; 200 * 211];
        fs::write(cd.join("EDT/MICKY.EDT"), &text).unwrap();
        let mut main: HashMap<String, Vec<u8>> = MICK_PICS.iter()
            .map(|&(m, w, h)| (m.to_string(), pcx_encode(w, h, &vec![m.len() as u8; w * h], &[7; 769], &[10; 128]))).collect();
        let mut c = Conv { game: Src::new(None, None).unwrap(), dg_hd: cd.clone(), dg_cd: Src::new(Some(&cd), None).unwrap(),
                           prof: vec![], ja_prof: vec![], ja_greed: vec![], item: HashMap::new(), dg_items: vec![] };
        let got = arc_read(&c.micky(&main).unwrap());
        let mut want: Vec<(String, Vec<u8>)> = MICK_PICS.iter().map(|(m, ..)| (m.to_string(), main[*m].clone())).collect();
        want.push(("MICKY.EDT".into(), text.clone()));
        want.extend(lines.iter().map(|&n| (format!("MIC{}.8", n), vec![n as u8; 3])));
        assert!(got == want, "members {:?}", got.iter().map(|(n, b)| (n, b.len())).collect::<Vec<_>>());
        write(Some(107));
        assert!(c.micky(&main).unwrap_err().to_string().contains("line 107 "));
        write(None);
        text[200 * 19..200 * 20].fill(0);
        fs::write(cd.join("EDT/MICKY.EDT"), &text).unwrap();
        assert!(c.micky(&main).unwrap_err().to_string().contains("line 19 "));
        main.insert("96".into(), pcx_encode(148, 68, &vec![1; 148 * 68], &[7; 769], &[0; 128]));
        assert!(c.micky(&main).unwrap_err().to_string().contains("picture 96: 148 x 68"));
        main.remove("MICK.PCC");
        assert!(c.micky(&main).unwrap_err().to_string().contains("no MICK.PCC"));
        let _ = fs::remove_dir_all(&cd);
    }

    /// Insert #14698 C: a synthetic two-file install (one replaced original each in DAT/ and EDT/, one new file,
    /// one new folder) as install_files leaves it.
    fn fake_install(tag: &str) -> PathBuf {
        let ja = std::env::temp_dir().join(format!("ja1_dgremove_{}_{}", tag, std::process::id()));
        let _ = fs::remove_dir_all(&ja);
        for d in ["DAT", "EDT", "DGALT", "DGMOD-BACKUP/DAT", "DGMOD-BACKUP/EDT"] {
            fs::create_dir_all(ja.join(d)).unwrap();
        }
        fs::write(ja.join("DAT/MAIN.DAT"), b"dg main").unwrap();
        fs::write(ja.join("EDT/NEWPROF.EDT"), b"dg prof").unwrap();
        fs::write(ja.join("DAT/DGEYES.DAT"), b"eyes").unwrap();
        fs::write(ja.join("DGALT/AIMQUOTE.EDT"), b"alt").unwrap();
        fs::write(ja.join("DGMOD-BACKUP/DAT/MAIN.DAT"), b"orig main").unwrap();
        fs::write(ja.join("DGMOD-BACKUP/EDT/NEWPROF.EDT"), b"orig prof").unwrap();
        fs::write(ja.join("DGMOD-BACKUP/FILES.TXT"), "version\t1\nold\tDAT/MAIN.DAT\nold\tEDT/NEWPROF.EDT\n\
            new\tDAT/DGEYES.DAT\ndir\tDGALT\nnew\tDGALT/AIMQUOTE.EDT\ndone\t3\n".replace("            ", "")).unwrap();
        ja
    }

    #[test]
    fn remove_missing_backup_changes_nothing() {
        let ja = fake_install("miss");
        fs::remove_file(ja.join("DGMOD-BACKUP/EDT/NEWPROF.EDT")).unwrap();
        let e = remove(&ja).unwrap_err();
        assert!(e.to_string().contains("DGMOD-BACKUP/EDT/NEWPROF.EDT"), "{}", e);
        assert_eq!(fs::read(ja.join("DAT/MAIN.DAT")).unwrap(), b"dg main");
        assert_eq!(fs::read(ja.join("EDT/NEWPROF.EDT")).unwrap(), b"dg prof");
        assert!(ja.join("DAT/DGEYES.DAT").is_file() && ja.join("DGMOD-BACKUP/FILES.TXT").is_file());
        assert!(ja.join("DGMOD-BACKUP/DAT/MAIN.DAT").is_file());
        let _ = fs::remove_dir_all(&ja);
    }

    #[test]
    fn remove_puts_the_originals_back() {
        let ja = fake_install("good");
        assert!(remove(&ja).unwrap());
        assert_eq!(fs::read(ja.join("DAT/MAIN.DAT")).unwrap(), b"orig main");
        assert_eq!(fs::read(ja.join("EDT/NEWPROF.EDT")).unwrap(), b"orig prof");
        assert!(!ja.join("DAT/DGEYES.DAT").exists() && !ja.join("DGALT").exists() && !ja.join(BACKUP).exists());
        let mut left: Vec<String> = fs::read_dir(ja.join("DAT")).unwrap().flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        left.sort();
        assert_eq!(left, ["MAIN.DAT"]);
        // a folder of a "dir" row that holds a player's own file stays
        let ja2 = fake_install("keep");
        fs::write(ja2.join("DGALT/MINE.TXT"), b"mine").unwrap();
        assert!(remove(&ja2).unwrap());
        assert_eq!(fs::read(ja2.join("DGALT/MINE.TXT")).unwrap(), b"mine");
        let _ = (fs::remove_dir_all(&ja), fs::remove_dir_all(&ja2));
    }
}
