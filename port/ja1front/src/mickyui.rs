//! Mod `micky` (#123, Insert #16340 part 4, slice 3): the panel of the gun dealer over the island map of the morning, not
//! in 1.13b. His goods, prices and days are ja1logic's micky.rs; his panel, face strip, text and voice come from
//! `DAT/DGMICK.DAT` (dgconvert.rs, the player's own Deadly Games). The window and the script run the same `Shop`.
use crate::dgconvert::{MICK_FILE, MICK_LINES};
use crate::mapdesk::nearest;
use crate::panel::{archive_member, pcx, Painter};
use crate::world::World;
use ja1logic::{ammo, guns, micky};
use std::path::Path;

/// The panel on the screen (x, y, w, h).
pub const BOX: (i32, i32, i32, i32) = (52, 12, 216, 120);
/// His face in the panel.
const FACE: (i32, i32) = (BOX.0 + 4, BOX.1 + 6);
/// g_balance in the day accounts.
const BALANCE: usize = 0x24;
/// The rows of his text that fit over the goods; a longer line shows in pages.
const ROWS: usize = 4;
/// The goods that show at one time.
const CARDS: usize = 2;
const SOLDIER: usize = 0x200;
/// Pixels per screen row.
const PW: usize = 320;

/// What a press can hit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Buy,
    Sell,
    Card(usize),
    Left,
    Right,
    Ok,
    Cancel,
}

/// The buttons: key, x, y, w, h on the screen.
const BUTTONS: [(Key, i32, i32, i32, i32); 8] = [
    (Key::Buy, BOX.0 + 6, BOX.1 + 75, 26, 12),
    (Key::Sell, BOX.0 + 35, BOX.1 + 75, 28, 12),
    (Key::Card(0), BOX.0 + 75, BOX.1 + 38, 62, 46),
    (Key::Card(1), BOX.0 + 142, BOX.1 + 38, 62, 46),
    (Key::Left, BOX.0 + 62, BOX.1 + 97, 20, 15),
    (Key::Right, BOX.0 + 133, BOX.1 + 97, 20, 15),
    (Key::Ok, BOX.0 + 166, BOX.1 + 97, 44, 15),
    (Key::Cancel, BOX.0 + 7, BOX.1 + 97, 44, 15),
];

/// The button at screen pixel (x, y).
pub fn button_at(x: i32, y: i32) -> Option<Key> {
    BUTTONS.iter().find(|b| (b.1..b.1 + b.3).contains(&x) && (b.2..b.2 + b.4).contains(&y)).map(|b| b.0)
}

/// A button of the script line `micky WORD..`.
pub fn key_of(word: &str) -> Option<Key> {
    Some(match word {
        "buy" => Key::Buy,
        "sell" => Key::Sell,
        "card1" => Key::Card(0),
        "card2" => Key::Card(1),
        "left" => Key::Left,
        "right" => Key::Right,
        "ok" => Key::Ok,
        "cancel" => Key::Cancel,
        _ => return None,
    })
}

/// One row of the panel: store type, how many, its worst condition, the price (what the player pays for all of them, or
/// gets for one).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Good {
    pub t: u8,
    pub n: usize,
    pub cond: i8,
    pub price: i32,
    /// The type of an ammo box (mod `ammo_types`): 0 = normal.
    pub kind: u8,
    /// The place in the visit (BUY side).
    place: usize,
}

/// His visit of this morning as the player sees it.
pub struct Shop {
    pub sell: bool,
    pub sel: usize,
    /// The line that he speaks (record of MICKY.EDT).
    pub line: usize,
    /// Trades of this visit.
    pub deals: usize,
    /// The line moments used so far: the next line of a moment is another one.
    pub said: usize,
    day: i32,
}

fn balance(w: &World) -> i32 {
    i32::from_le_bytes(w.accounts[BALANCE..BALANCE + 4].try_into().unwrap())
}

/// The items (type, byte +8) of the team.
fn team_items(w: &World) -> Vec<(u8, u8)> {
    (0..8).map(|k| &w.soldiers[k * SOLDIER..(k + 1) * SOLDIER]).filter(|s| s[0x182] != 0)
        .flat_map(|s| s[..144].chunks(12)).filter(|e| e[0] != 0).map(|e| (e[0], e[8])).collect()
}

/// The count of the team store for store type `t` is that of its base type, at most 99 (pay.rs stash_item).
fn count_at(t: u8) -> usize {
    guns::from_store(t).0 as usize
}

/// The record of type `t` and box type `kind` with the lowest condition, then the fewest rounds (both signed: a jam is below 0).
fn worst(records: &[[u8; 3]], t: u8, kind: u8) -> Option<usize> {
    (0..records.len()).filter(|&i| records[i][0] == t && ammo::kind(t, records[i][2]) == kind).min_by_key(|&i| (records[i][2] as i8, records[i][1] as i8))
}

impl Shop {
    /// He comes this morning: his panel. None = mod off, or another day.
    pub fn open(w: &World) -> Option<Shop> {
        let day = w.day as i32;
        let before = micky::visit();
        let store: Vec<u8> = w.stash_records.iter().map(|r| r[0]).collect();
        micky::open(day, &team_items(w), &store)?;
        let moment = match before {
            None => "first",
            Some(v) if v.goods.contains(&0) => "again",
            Some(v) if v.day as i32 == day => "first",
            Some(_) => "looker",
        };
        let mut s = Shop { sell: false, sel: 0, line: 0, deals: 0, said: 0, day };
        s.say(moment);
        crate::elog!("micky comes day {} goods {:?}", day, micky::visit().map(|v| v.goods).unwrap_or_default());
        Some(s)
    }

    /// The next line of a moment. It draws no random number of the game.
    fn say(&mut self, moment: &str) {
        let l = MICK_LINES.iter().find(|m| m.0 == moment).map_or(&[0][..], |m| m.1);
        self.line = l[(self.day as usize + self.said) % l.len()];
        self.said += 1;
        crate::elog!("micky says {} {}", moment, self.line);
    }

    /// The rows of the side that shows.
    pub fn goods(&self, w: &World) -> Vec<Good> {
        if !self.sell {
            let v = micky::visit().unwrap_or_default();
            return v.goods.iter().enumerate().filter(|g| *g.1 != 0)
                .map(|(place, &t)| {
                    let kind = v.kind_of(place);
                    Good { t, n: micky::amount(t) as usize, cond: 100, price: micky::cost(t, kind).unwrap_or(0), kind, place }
                }).collect();
        }
        let mut out: Vec<Good> = Vec::new();
        for &[t, _, c] in &w.stash_records {
            let kind = ammo::kind(t, c);
            let (Some(price), c) = (micky::pays(t, kind), ammo::whole(t, c as i8 as i32)) else { continue };
            match out.iter_mut().find(|g| (g.t, g.kind) == (t, kind)) {
                Some(g) => (g.n, g.cond) = (g.n + 1, g.cond.min(c as i8)),
                None => out.push(Good { t, n: 1, cond: c as i8, price, kind, place: 0 }),
            }
        }
        out
    }

    /// Can the marked row change hands: enough money and room in the store (BUY), or a row at all (SELL).
    pub fn ok(&self, w: &World) -> bool {
        self.goods(w).get(self.sel).is_some_and(|g| self.sell || (g.price <= balance(w) && w.stash_counts[count_at(g.t)] as usize + g.n <= 99))
    }

    /// A press of `k`. true = the panel closes (after his last line).
    pub fn press(&mut self, w: &mut World, item_types: &[u8], k: Key) -> bool {
        let n = self.goods(w).len();
        match k {
            Key::Buy | Key::Sell => {
                let sell = k == Key::Sell;
                if sell != self.sell {
                    (self.sell, self.sel) = (sell, 0);
                    if sell {
                        let moment = if self.goods(w).is_empty() { "refuse" } else { "sell" };
                        self.say(moment);
                    }
                }
            }
            Key::Card(c) => {
                let at = self.top() + c;
                if at < n {
                    self.sel = at;
                }
            }
            Key::Left => self.sel = self.sel.saturating_sub(1),
            Key::Right => self.sel = (self.sel + 1).min(n.saturating_sub(1)),
            Key::Ok if self.ok(w) => self.trade(w, item_types),
            Key::Ok => {}
            Key::Cancel => {
                self.say(if self.deals == 0 { "leave" } else { "bye" });
                return true;
            }
        }
        false
    }

    /// The marked row changes hands: the store, its count and the money.
    fn trade(&mut self, w: &mut World, item_types: &[u8]) {
        let g = self.goods(w)[self.sel];
        let money = if self.sell {
            // the worst one of the type goes, with the fewest rounds in it: he pays the same for each
            let Some(at) = worst(&w.stash_records, g.t, g.kind) else { return };
            ammo::take_back(w.stash_records.remove(at)); // (the rounds that are stored with the gun go with it)
            w.stash_counts[count_at(g.t)] = w.stash_counts[count_at(g.t)].saturating_sub(1);
            g.price
        } else {
            let Some((t, kind, price)) = micky::buy(g.place, balance(w)) else { return };
            let [t, q, c] = micky::fresh(t, kind, item_types);
            for _ in 0..g.n {
                crate::play::stash_put(&mut w.stash_records, t, q, c);
                w.stash_counts[count_at(t)] += 1;
            }
            -price
        };
        let new = balance(w) + money;
        w.accounts[BALANCE..BALANCE + 4].copy_from_slice(&new.to_le_bytes());
        crate::mapui::count_accounts(w);
        self.deals += 1;
        crate::elog!("micky {} type {} for {} balance {}", if self.sell { "gets" } else { "sells" }, g.t, g.price, new);
        self.say(if self.sell { "sold" } else { "bought" });
        self.sel = self.sel.min(self.goods(w).len().saturating_sub(1));
    }

    /// The first row that shows: the rows come in pairs.
    fn top(&self) -> usize {
        self.sel / CARDS * CARDS
    }
}

/// One spoken line in the window: the page of its text and the mouth, by the time since it began. The mouth has random
/// numbers of its own, so a visit draws none of the game.
pub struct Talk {
    /// The length of the line in ms: that of the voice, or a time to read it when no voice plays.
    pub ms: u64,
    silences: Vec<(u32, u32)>,
    voiced: bool,
    pages: Vec<usize>,
    mouth: i32,
    next: u64,
    rng: crate::faceanim::AnimRng,
}

/// The time to read one letter when no voice plays, and the least time of a line.
const READ_MS: u64 = 60;
const LEAST_MS: u64 = 1500;

impl Talk {
    fn new(voice: &[u8], pages: Vec<usize>, seed: u32) -> Talk {
        let ms = match voice.len() as u64 {
            0 => (pages.iter().sum::<usize>() as u64 * READ_MS).max(LEAST_MS),
            n => n * 1000 / crate::sound::RATE as u64,
        };
        Talk { ms, silences: crate::faceanim::silences(voice), voiced: !voice.is_empty(), pages, mouth: 0, next: 0,
               rng: crate::faceanim::AnimRng::new(seed) }
    }

    /// The page at `ms`: each page stays for its part of the letters, and the last one stays at the end.
    pub fn page(&self, ms: u64) -> usize {
        let all = self.pages.iter().sum::<usize>().max(1) as u64;
        let mut upto = 0;
        for (k, &n) in self.pages.iter().enumerate() {
            upto += n as u64;
            if ms * all < upto * self.ms {
                return k;
            }
        }
        self.pages.len().saturating_sub(1)
    }

    /// The mouth state at `ms`: shut in a silence, after the voice and without one.
    pub fn mouth(&mut self, ms: u64) -> i32 {
        if !self.voiced || ms >= self.ms {
            self.mouth = 0;
        } else if ms >= self.next {
            let quiet = self.silences.iter().any(|s| (s.0 as u64..=s.1 as u64).contains(&ms));
            let rng = &mut self.rng;
            self.mouth = crate::faceanim::mouth_step(self.mouth, quiet, &mut |n| rng.random(n));
            self.next = ms + 50 + rng.random(100) as u64;
        }
        self.mouth
    }

    pub fn over(&self, ms: u64) -> bool {
        ms >= self.ms
    }
}

/// The key of the keyboard (its SDL name) for a button.
pub fn key_named(name: &str) -> Option<Key> {
    Some(match name {
        "B" => Key::Buy,
        "S" => Key::Sell,
        "Left" => Key::Left,
        "Right" => Key::Right,
        "Return" | "Keypad Enter" => Key::Ok,
        "Escape" => Key::Cancel,
        _ => return None,
    })
}

/// His pictures, text and voice (`DAT/DGMICK.DAT` of the game folder), and the data for the goods.
pub struct Art {
    file: Vec<u8>,
    panel: Vec<u8>,
    panel_pal: Vec<u8>,
    strip: Vec<u8>,
    text: Vec<u8>,
    common: std::sync::Arc<crate::data::Common>,
    data: std::sync::Arc<crate::panel::PanelData>,
    inv: std::sync::Arc<crate::invdraw::InvData>,
}

/// The text of a card at `(x, y)`, `cw` wide: the name, the type of a special ammo box (else empty) and the price, each
/// with the middle of its row.
fn card_text(g: &Good, name: &str, sell: bool, (x, y, cw): (i32, i32, i32)) -> [(String, i32, i32); 3] {
    let kind = match g.kind {
        ammo::AP => "ARMOR PIERCING",
        ammo::HP => "HOLLOW POINT",
        _ => "",
    };
    let (name_at, price_at) = if kind.is_empty() { (26, 35) } else { (24, 38) };
    let price = match g.n {
        1 => format!("${}", g.price),
        n if sell => format!("${} X{}", g.price, n),
        n => format!("{} FOR ${}", n, g.price),
    };
    let mid = x + cw / 2;
    [(name.to_uppercase(), mid, y + name_at), (kind.into(), mid, y + 31), (price, mid, y + price_at)]
}

impl Art {
    /// None = a file or member is missing or has another size: he stays away.
    pub fn load(iso: &str, exe: &str) -> Option<Art> {
        let f = crate::iso::find_any_case(Path::new(exe).parent()?, MICK_FILE)?;
        let file = crate::datacache::file(&f).ok()?.to_vec();
        let pic = |m: &str, size: (usize, usize)| -> Option<(Vec<u8>, Vec<u8>)> {
            let raw = archive_member(&file, m).ok()?;
            let (w, h, px) = pcx(&raw).ok()?;
            ((w, h) == size && raw.len() > 768).then(|| (px, raw[raw.len() - 768..].to_vec()))
        };
        let (panel, panel_pal) = pic("MICK.PCC", (BOX.2 as usize, BOX.3 as usize))?;
        let (strip, _) = pic("96", (148, 69))?;
        let text = archive_member(&file, "MICKY.EDT").ok()?;
        Some(Art { panel, panel_pal, strip, text, common: crate::common(iso).ok()?, data: crate::panel::panel_data(iso, exe).ok()?,
                   inv: crate::invdraw::inv_data(iso, exe).ok()?, file })
    }

    pub fn item_types(&self) -> &[u8] {
        &self.inv.item_types
    }

    /// The text of his line `n` (the records hold each letter + 1).
    pub fn text(&self, n: usize) -> String {
        let r = self.text.get(200 * n..200 * n + 200).unwrap_or(&[]);
        let s: String = r.iter().take_while(|&&c| c != 0).map(|&c| if c == 0x20 { c } else { c.wrapping_sub(1) } as char).collect();
        s.trim().trim_matches('"').trim().to_string()
    }

    /// His voice for line `n`: 8-bit samples, 22050 Hz. Empty when there is none.
    pub fn voice(&self, n: usize) -> Vec<u8> {
        archive_member(&self.file, &format!("MIC{n}.8")).unwrap_or_default()
    }

    /// The letters on each page of his line `n`: the window turns the pages with his voice.
    pub fn pages(&self, n: usize) -> Vec<usize> {
        wrap(&self.text(n), &self.data.fonts).chunks(ROWS).map(|c| c.iter().map(|l| l.len()).sum()).collect()
    }

    /// His line `n` as the window plays it. `sounds` = his voice plays (Sound FX on).
    pub fn talk(&self, n: usize, sounds: bool, seed: u32) -> Talk {
        Talk::new(&if sounds { self.voice(n) } else { Vec::new() }, self.pages(n), seed)
    }

    /// The name of store type `t`.
    fn name(&self, t: u8) -> String {
        let at = 15 * guns::store_shown(t) as usize;
        let s = self.inv.item_names.get(at..at + 15).unwrap_or(&[]);
        String::from_utf8_lossy(&s[..s.iter().position(|&b| b == 0).unwrap_or(s.len())]).trim().to_string()
    }

    /// The panel over `under` (320 x 200, palette `pal`): the rows, page `page` of his line, mouth
    /// state `mouth`, the button `down` pressed.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&self, under: &[u8], pal: &[u8; 768], w: &World, s: &Shop, page: usize, mouth: i32, down: Option<Key>) -> Vec<u8> {
        let mut img = under.to_vec();
        let map: Vec<u8> = self.panel_pal.chunks(3).map(|c| nearest(pal, (c[0], c[1], c[2]))).collect();
        let (bx, by, bw, bh) = BOX;
        for (r, row) in self.panel.chunks(bw as usize).enumerate() {
            for (c, &v) in row.iter().enumerate() {
                img[(by as usize + r) * PW + bx as usize + c] = map[v as usize];
            }
        }
        let mouth = mouth.clamp(0, 3);
        if mouth > 0 {
            let mut face = crate::faceanim::face(&self.strip, 0, mouth);
            face.iter_mut().for_each(|v| *v = map[*v as usize]);
            for r in 30..50usize {
                let (d, f) = ((FACE.1 as usize + r) * PW + FACE.0 as usize + 5, r * crate::faceanim::FACE_W + 5);
                img[d..d + 46].copy_from_slice(&face[f..f + 46]);
            }
        }
        debug_assert!(by + bh <= 200);
        let col = |r: u8, g: u8, b: u8| nearest(pal, (r, g, b));
        let (ink, dark, yellow, grey) = (col(236, 220, 180), col(44, 30, 18), col(248, 216, 88), col(140, 120, 90));
        let mut table0 = self.common.remap[0];
        let mut p = Painter { d: &self.data, buf: &mut img, table0: &mut table0, table29: crate::panel::table29(&self.common) };
        let rect = |p: &mut Painter, x: i32, y: i32, w: i32, h: i32, c: u8| (y..y + h).for_each(|j| (x..x + w).for_each(|i| p.put(i, j, c)));
        let frame = |p: &mut Painter, x: i32, y: i32, w: i32, h: i32, a: u8, b: u8| {
            rect(p, x, y, w, h, b);
            rect(p, x, y, w - 1, 1, a);
            rect(p, x, y, 1, h - 1, a);
        };
        for (k, l) in wrap(&self.text(s.line), &self.data.fonts).iter().skip(page * ROWS).take(ROWS).enumerate() {
            p.text(l.as_bytes(), bx + 73, by + 8 + 7 * k as i32, false, ink, dark, 0);
        }
        // the two sides: plates where the picture has his name
        rect(&mut p, bx + 6, by + 73, 58, 18, col(92, 78, 58));
        for (k, word, on) in [(Key::Buy, "BUY", !s.sell), (Key::Sell, "SELL", s.sell)] {
            let b = place(k);
            let (a, c) = if on { (yellow, yellow) } else { (dark, col(140, 120, 90)) };
            frame(&mut p, b.0, b.1, b.2, b.3, a, c);
            rect(&mut p, b.0 + 1, b.1 + 1, b.2 - 2, b.3 - 2, if on { col(112, 86, 58) } else { col(92, 78, 58) });
            p.text(word.as_bytes(), b.0 + b.2 / 2, b.1 + 3, true, if on { ink } else { grey }, dark, 0);
        }
        let goods = s.goods(w);
        for c in 0..CARDS {
            let Some(g) = goods.get(s.top() + c) else { continue };
            let (x, y, cw, ch) = place(Key::Card(c));
            let on = s.top() + c == s.sel;
            let (a, b) = if on { (yellow, yellow) } else { (col(70, 50, 32), col(176, 146, 104)) };
            frame(&mut p, x, y, cw, ch, a, b);
            rect(&mut p, x + 1, y + 1, cw - 2, ch - 2, col(112, 86, 58));
            let t = guns::store_shown(g.t);
            crate::invdraw::picture(&mut p, &self.inv, self.inv.ib(t, 4), x + 6, y + 5, 8);
            rect(&mut p, x + 54, y + 6, 4, 16, col(40, 24, 14));
            let h = (14 * g.cond.clamp(0, 100) as i32 + 50) / 100;
            rect(&mut p, x + 55, y + 21 - h, 2, h, col(208, 24, 16));
            for (i, (text, tx, ty)) in card_text(g, &self.name(g.t), s.sell, (x, y, cw)).iter().enumerate() {
                p.text(text.as_bytes(), *tx, *ty, true, if i == 2 { yellow } else { ink }, dark, 0);
            }
        }
        if goods.is_empty() {
            let word = if s.sell { "NOTHING THAT HE BUYS" } else { "ALL SOLD" };
            p.text(word.as_bytes(), bx + 141, by + 56, true, ink, dark, 0);
        }
        // the field between the arrows: the place in the list and the money of the team
        let at = if goods.is_empty() { "-".into() } else { format!("{}/{}", s.sel + 1, goods.len()) };
        p.text(at.as_bytes(), bx + 107, by + 99, true, ink, dark, 0);
        p.text(format!("${}", balance(w)).as_bytes(), bx + 107, by + 106, true, yellow, dark, 0);
        // the panel's last button has another word: a plate with ours
        let ok = place(Key::Ok);
        frame(&mut p, ok.0, ok.1, ok.2, ok.3, col(196, 176, 130), col(60, 48, 32));
        rect(&mut p, ok.0 + 1, ok.1 + 1, ok.2 - 2, ok.3 - 2, col(140, 118, 82));
        let live = s.ok(w);
        let word: &[u8] = if s.sell { b"SELL" } else { b"BUY" };
        p.text(word, ok.0 + ok.2 / 2, ok.1 + 5, true, if live { ink } else { col(104, 86, 58) }, if live { dark } else { 0 }, 0);
        if let Some(k) = down.filter(|k| !matches!(k, Key::Card(_) | Key::Buy | Key::Sell) && (*k != Key::Ok || live)) {
            // pressed: the face one pixel down and right, a dark edge at the top and the left
            let (x, y, bw, bh) = place(k);
            for j in (y + 1..y + bh).rev() {
                for i in (x + 1..x + bw).rev() {
                    let v = p.buf[(j - 1) as usize * PW + (i - 1) as usize];
                    p.buf[j as usize * PW + i as usize] = v;
                }
            }
            rect(&mut p, x, y, bw, 1, dark);
            rect(&mut p, x, y, 1, bh, dark);
        }
        img
    }
}

/// The place of a button: x, y, w, h.
pub fn place(k: Key) -> (i32, i32, i32, i32) {
    BUTTONS.iter().find(|b| b.0 == k).map(|b| (b.1, b.2, b.3, b.4)).unwrap_or_default()
}

/// His line in rows of the panel's text field.
fn wrap(text: &str, fonts: &[crate::panel::Font; 3]) -> Vec<String> {
    let mut out = vec![String::new()];
    for word in text.split_whitespace() {
        let l = out.last_mut().unwrap();
        let t = if l.is_empty() { word.to_string() } else { format!("{l} {word}") };
        if l.is_empty() || crate::panel::text_width(fonts, 0, t.as_bytes()) <= 132 {
            *l = t;
        } else {
            out.push(word.to_string());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each button answers on its four corners and on no pixel outside, and no two places overlap.
    #[test]
    fn buttons_hit_their_own_place() {
        for (i, &(k, x, y, w, h)) in BUTTONS.iter().enumerate() {
            for (px, py) in [(x, y), (x + w - 1, y), (x, y + h - 1), (x + w - 1, y + h - 1)] {
                assert_eq!(button_at(px, py), Some(k));
            }
            assert!([(x - 1, y), (x, y - 1), (x + w, y), (x, y + h)].iter().all(|p| button_at(p.0, p.1) != Some(k)));
            assert!(x >= BOX.0 && y >= BOX.1 && x + w <= BOX.0 + BOX.2 && y + h <= BOX.1 + BOX.3, "{k:?} leaves the panel");
            for &(_, a, b, c, d) in &BUTTONS[i + 1..] {
                assert!(x + w <= a || a + c <= x || y + h <= b || b + d <= y, "{k:?} overlaps");
            }
        }
    }

    /// The rows of a card: a special box has its type between the name and the price; a stack that he buys shows its
    /// count, three boxes that he sells show the price of the three.
    #[test]
    fn a_card_tells_name_type_and_price() {
        let row = |n, kind, sell| {
            let v = card_text(&Good { t: 0x36, n, cond: 100, price: 180, kind, place: 0 }, "9mm ammo", sell, (100, 50, 61));
            assert!(v.iter().all(|r| r.1 == 130) && v[0].0 == "9MM AMMO" && v[1].2 == 81, "{v:?}");
            (v[1].0.clone(), v[2].0.clone(), v[0].2, v[2].2)
        };
        let want = |a: &str, b: &str, c, d| (a.to_string(), b.to_string(), c, d);
        assert_eq!(row(1, 0, false), want("", "$180", 76, 85));
        assert_eq!(row(1, 0, true), want("", "$180", 76, 85));
        assert_eq!(row(3, 0, false), want("", "3 FOR $180", 76, 85));
        assert_eq!(row(3, ammo::AP, true), want("ARMOR PIERCING", "$180 X3", 74, 88));
        assert_eq!(row(3, ammo::HP, false), want("HOLLOW POINT", "3 FOR $180", 74, 88));
    }

    #[test]
    fn the_worst_of_a_type_goes() {
        let r = [[1, 5, 10], [2, 6, 100], [2, 6, 40], [2, 0xFB, 40], [2, 1, 41], [3, 0, 0]];
        assert_eq!((worst(&r, 2, 0), worst(&r, 1, 0), worst(&r, 9, 0)), (Some(3), Some(0), None));
        // mod ammo_types: the box of the type that he pays for
        let _g = crate::sound::TEST_FIX_MASK.lock().unwrap_or_else(|e| e.into_inner());
        let old = ja1logic::fanfix::extra_mask();
        let r = [[0x38, 1, 100], [0x38, 1, 12], [0x38, 1, 11], [0x38, 1, 90]];
        ja1logic::fanfix::extra_set(1 << (ammo::AMMO_TYPES - 1));
        let on = [0, ammo::AP, ammo::HP].map(|k| worst(&r, 0x38, k));
        ja1logic::fanfix::extra_set(0);
        let off = worst(&r, 0x38, 0);
        ja1logic::fanfix::extra_set(old);
        assert_eq!((on, off), ([Some(3), Some(2), Some(1)], Some(2)));
    }

    /// Insert #17130 part 5: he sees the guns in the team store, and three boxes go into it for three times the price. One
    /// dollar short, or room for two only: nothing changes.
    #[test]
    fn three_boxes_and_the_guns_of_the_store() {
        let _g = crate::sound::TEST_FIX_MASK.lock().unwrap_or_else(|e| e.into_inner());
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
        let (iso, exe) = (format!("{root}/rom/JA1.gog"), format!("{root}/rom/JA.EXE"));
        if !Path::new(&iso).exists() {
            return;
        }
        let old = (ja1logic::fanfix::extra_mask(), guns::campaign(), micky::visit());
        ja1logic::fanfix::extra_set([micky::MICKY, guns::GUN_ROLES, guns::MORE_GUNS, guns::BURST].iter().fold(0, |m, x| m | 1 << (x - 1)));
        let mut w = World::new_game(&iso, &exe, 0, 0).unwrap();
        let ours = [0u8, 6, 7, 9].map(|k| guns::UZI_TYPE + k);
        w.day = 12;
        w.stash_records = ours[..3].iter().map(|&t| [t, 1, 100]).collect();
        let seeds: Vec<u32> = (0..200).filter(|&s| {
            guns::campaign_set(s);
            micky::comes(12)
        }).collect();
        assert!(seeds.len() > 20);
        for &s in &seeds {
            guns::campaign_set(s);
            micky::visit_set(None);
            Shop::open(&w).unwrap();
            assert_eq!(micky::visit().unwrap().goods[0], ours[3], "seed {s}: the gun that the store does not have");
        }

        let types = vec![0u8; 12 * 137];
        for (n, less, sold) in [(96u8, 0, true), (0, 0, true), (97, 0, false), (99, 0, false), (0, 1, false)] {
            micky::visit_set(Some(micky::Visit { day: 12, goods: [0, 0, 0, 0x36], kind: 0, sold: 0 }));
            w.stash_records = vec![[0x36, 1, 50]; n as usize];
            w.stash_counts.fill(0);
            w.stash_counts[0x36] = n;
            w.accounts[BALANCE..BALANCE + 4].copy_from_slice(&(180i32 - less).to_le_bytes());
            let mut shop = Shop { sell: false, sel: 0, line: 0, deals: 0, said: 0, day: 12 };
            assert_eq!((shop.goods(&w)[0].n, shop.goods(&w)[0].price, shop.ok(&w)), (3, 180, sold), "{n} {less}");
            assert!(!shop.press(&mut w, &types, Key::Ok));
            let got = if sold { 3 } else { 0 };
            assert_eq!((w.stash_counts[0x36], w.stash_records.len(), shop.deals), (n + got, (n + got) as usize, sold as usize));
            assert_eq!(w.stash_records.iter().filter(|r| **r == [0x36, 1, 100]).count(), got as usize);
            assert_eq!((balance(&w), micky::visit().unwrap().goods[3]), (if sold { 0 } else { 180 - less }, if sold { 0 } else { 0x36 }));
        }
        ja1logic::fanfix::extra_set(old.0);
        guns::campaign_set(old.1);
        micky::visit_set(old.2);
    }

    /// The pages share the time of the line by their letters; the last one stays.
    #[test]
    fn pages_turn_with_the_voice() {
        let voice = vec![0u8; 22050 * 4];
        let t = Talk::new(&voice, vec![60, 20], 1);
        assert_eq!(t.ms, 4000);
        assert_eq!([0, 2999, 3000, 3999, 4000, 90000].map(|ms| t.page(ms)), [0, 0, 1, 1, 1, 1]);
        assert_eq!([3999, 4000].map(|ms| t.over(ms)), [false, true]);
        // no voice: 60 ms per letter, at least 1500 ms
        assert_eq!([vec![60, 20], vec![10], vec![]].map(|p| Talk::new(&[], p, 1).ms), [4800, 1500, 1500]);
        assert_eq!(Talk::new(&[], vec![], 1).page(0), 0);
    }

    /// The mouth moves while he speaks, and is shut in a silence, at the end, and without a voice.
    #[test]
    fn mouth_follows_the_voice() {
        // 1 s of sound, 1 s of silence, 1 s of sound
        let mut v = vec![0u8; 22050];
        v.extend(vec![0x80u8; 22050]);
        v.extend(vec![0u8; 22050]);
        let mut t = Talk::new(&v, vec![10], 7);
        let m: Vec<i32> = (0..3200u64).map(|ms| t.mouth(ms)).collect();
        let open = |a: usize, b: usize| m[a..b].iter().filter(|&&v| v != 0).count();
        assert!(open(0, 950) > 300 && open(2200, 3000) > 250, "{} {}", open(0, 950), open(2200, 3000));
        assert_eq!((open(1200, 1900), open(3000, 3200)), (0, 0));
        assert!(m[0..950].windows(2).filter(|w| w[0] != w[1]).count() >= 5);
        let mut q = Talk::new(&[], vec![40], 7);
        assert!((0..2400u64).all(|ms| q.mouth(ms) == 0));
    }

    /// Each side, arrow, OK and CANCEL has a key; the cards go by the arrows.
    #[test]
    fn keys_reach_the_buttons() {
        let k = ["B", "S", "Left", "Right", "Return", "Keypad Enter", "Escape"].map(key_named);
        assert_eq!(k, [Key::Buy, Key::Sell, Key::Left, Key::Right, Key::Ok, Key::Ok, Key::Cancel].map(Some));
        assert_eq!(key_named("M"), None);
    }

    /// The script words name every button.
    #[test]
    fn words_name_the_buttons() {
        let keys: Vec<_> = ["buy", "sell", "card1", "card2", "left", "right", "ok", "cancel"].iter().filter_map(|w| key_of(w)).collect();
        assert_eq!(keys, BUTTONS.map(|b| b.0));
        assert_eq!(key_of("yes"), None);
    }
}
