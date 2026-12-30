//! #91 mod `restore_list` (port only, default off): Alt+R shows the quick save and the kept sets (quickkeep.rs) as a
//! list, up to ROWS rows, in the place of the 1.13b question "Quick Restore?". Row 1 = QUICK.SAV, then the kept sets,
//! newest first. The look is mock v3 (#91 comment 17074). Off = the 1.13b question.
use crate::panel::{archive_member, pcx, text_width, Painter, PW};
use crate::quickkeep::{self, Kept};
use std::path::{Path, PathBuf};

/// The most rows of the list.
pub const ROWS: usize = 6;
/// The left edge, the width and the row below the last one of the box; it grows upward.
const X: i32 = 52;
const W: i32 = 216;
const BOTTOM: i32 = 169;
/// The height of the box with no row, and of one row.
const FRAME: i32 = 58;
const STEP: i32 = 14;
/// NO and OK: screen x, y and label. They stay in one place.
pub const BUTTONS: [(i32, i32, &[u8]); 2] = [(74, BOTTOM - 25, b"NO"), (208, BOTTOM - 25, b"OK")];

/// The `restore_list` switch (JA1_RESTORE_LIST).
pub fn on() -> bool {
    crate::config::on(crate::config::RESTORE_LIST)
}

/// One row of the list.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// None = QUICK.SAV of the game folder, else the kept set.
    pub kept: Option<Kept>,
    pub day: u16,
    pub hour: u8,
    pub minute: u8,
    /// The sector number 1..60 (None = no sector).
    pub sector: Option<u8>,
    /// Enemies in that sector at the save: the red plate.
    pub enemies: u8,
    /// Real time of the save, nanoseconds since 1970 (UTC).
    pub time_ns: u128,
}

/// The rows of the game folder `dir`: QUICK.SAV, then the kept sets, newest first, ROWS at most. A save that cannot be
/// read has no row; a set with the bytes of QUICK.SAV does not show twice.
pub fn rows(dir: &Path) -> Vec<Row> {
    let read = |d: &Path| -> Option<(Vec<u8>, PathBuf)> {
        let p = crate::iso::any_case(&d.join("QUICK.SAV"));
        std::fs::read(&p).ok().map(|b| (b, p))
    };
    let row = |b: &[u8], p: &Path, kept: Option<Kept>| {
        let s = crate::quicksave::summary(b, true)?;
        Some(Row { day: s.day, hour: s.hour, minute: s.minute, sector: s.sector, enemies: s.enemies,
                   time_ns: quickkeep::file_ns(p).or(kept.as_ref().map(|k| k.time_ns)).unwrap_or(0), kept })
    };
    let quick = read(dir);
    let mut v: Vec<Row> = quick.iter().filter_map(|(b, p)| row(b, p, None)).collect();
    for k in quickkeep::list(dir) {
        if v.len() == ROWS {
            break;
        }
        let Some((b, p)) = read(&k.folder) else { continue };
        if quick.as_ref().is_some_and(|q| q.0 == b) {
            continue;
        }
        v.extend(row(&b, &p, Some(k)));
    }
    v
}

/// Alt+R and the Quick Restore button of the Control Panel work: 1.13b = QUICK.SAV is there; with the list on also when
/// only kept sets are there (a new day deletes QUICK.SAV).
pub fn can_restore(dir: Option<&Path>) -> bool {
    dir.is_some_and(|d| crate::iso::any_case(&d.join("QUICK.SAV")).exists() || on() && !rows(d).is_empty())
}

/// The message for a save that does not load; `e` = the error (the log has it in full).
pub fn error_text(e: &str) -> &'static [u8] {
    if e.contains("dg_mercs") { b"This save needs DG mercs." } else { b"This save does not load." }
}

/// `7:10 AM`.
fn clock(h: u8, m: u8) -> String {
    let h12 = if h % 12 == 0 { 12 } else { h % 12 };
    format!("{}:{:02} {}", h12, m, if h % 24 < 12 { "AM" } else { "PM" })
}

/// `12-25 14:11` in local time.
fn date(ns: u128) -> String {
    quickkeep::date_time(ns).chars().skip(5).take(11).collect()
}

/// The box with `n` rows: x, y, w, h.
pub fn frame(n: usize) -> (i32, i32, i32, i32) {
    let h = FRAME + STEP * n as i32;
    (X, BOTTOM - h, W, h)
}

/// The row under (x, y) in a list of `n` rows.
pub fn row_at(n: usize, x: i32, y: i32) -> Option<usize> {
    let top = frame(n).1 + 24;
    if !(X + 11..X + W - 11).contains(&x) || y < top {
        return None;
    }
    Some(((y - top) / STEP) as usize).filter(|&i| i < n)
}

/// The button (0 = NO, 1 = OK) under (x, y): the hit area of the 1.13b question box.
pub fn button_at(x: i32, y: i32) -> Option<usize> {
    BUTTONS.iter().position(|&(bx, by, _)| (bx..=bx + 37).contains(&x) && (by..=by + 15).contains(&y))
}

/// The list over the screen `base` (320 x 200) with row `sel` picked and button `pressed` down.
pub fn draw(iso: &str, exe: &str, base: &[u8], rows: &[Row], sel: usize, pressed: Option<usize>) -> Result<Vec<u8>, i32> {
    let (c, d, inv) = (crate::common(iso)?, crate::panel::panel_data(iso, exe)?, crate::invdraw::inv_data(iso, exe)?);
    let (pw, ph, pic) = archive_member(&inv.main, "PANEL_P.PCC").and_then(|b| pcx(&b)).map_err(|_| crate::E_FILE)?;
    let (pw, ph) = (pw as i32, ph as i32);
    let mut img = base.to_vec();
    let (bx, by, bw, bh) = frame(rows.len());
    // PANEL_P.PCC with its picture frame covered by the plain right part, its middle rows repeated for the height.
    const CAP: i32 = 30;
    for y in 0..bh {
        let sy = if y < CAP {
            y
        } else if y >= bh - CAP {
            ph - (bh - y)
        } else {
            let k = (y - CAP) % 40;
            20 + if k < 20 { k } else { 39 - k }
        };
        for x in 0..bw.min(pw) {
            let sx = if (6..77).contains(&x) { 153 - x } else { x };
            img[((by + y) * PW + bx + x) as usize] = pic[(sy * pw + sx) as usize];
        }
    }
    let mut table0 = c.remap[0];
    let mut p = Painter { d: &d, buf: &mut img, table0: &mut table0, table29: crate::panel::table29(&c) };
    p.text(crate::quicksave::RESTORE_ASK.0, bx + bw / 2, by + 10, true, 0xED, 8, 2);
    // the sunken dark panel of the rows
    let (l, t, r, b) = (bx + 10, by + 23, bx + bw - 11, by + 26 + STEP * rows.len() as i32);
    for y in t..=b {
        for x in l..=r {
            p.buf[(y * PW + x) as usize] = if y == b || x == r { 0x2C } else if y == t || x == l { 0x30 } else { 0x33 };
        }
    }
    for (i, row) in rows.iter().enumerate() {
        let y = by + 28 + STEP * i as i32;
        let on = i == sel;
        let (fg, sh) = if on { (0xFF, 8) } else { (0x28, 1) };
        if on {
            for yy in y - 4..y + 10 {
                p.buf[(yy * PW + bx + 11) as usize..(yy * PW + bx + bw - 11) as usize].fill(0x0A);
            }
        }
        p.text(format!("DAY {}", row.day).as_bytes(), bx + 15, y, false, fg, sh, 1);
        let time = clock(row.hour, row.minute);
        p.text(time.as_bytes(), bx + 99 - text_width(&d.fonts, 1, time.as_bytes()), y, false, fg, sh, 1);
        // the sector plate of the top left corner: element 100 green, 99 red (21 x 8)
        if let Some(s) = row.sector {
            p.element(if row.enemies > 0 { 99 } else { 100 }, bx + 108, y - 1, None);
            p.text(s.to_string().as_bytes(), bx + 118, y, true, 0xFF, 1, 1);
        }
        let real = date(row.time_ns);
        p.text(real.as_bytes(), bx + bw - 15 - text_width(&d.fonts, 1, real.as_bytes()), y, false, if on { fg } else { 0x2B }, sh, 1);
    }
    for (k, &(x, y, label)) in BUTTONS.iter().enumerate() {
        let down = pressed == Some(k);
        let o = down as i32;
        p.element(if down { 0x13 } else { 0x12 }, x, y, None);
        p.text(label, x + 19 - o, y + 5 - o, true, 0x2A + o as u8, 3 - o as u8, 1);
    }
    Ok(img)
}

/// What a key or a mouse button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    None,
    /// Draw the list again.
    Show,
    /// The list closes: the row to restore, None = no.
    Done(Option<usize>),
}

/// The state of the open list.
#[derive(Clone, Copy, Debug, Default)]
pub struct List {
    pub n: usize,
    pub sel: usize,
    /// The button that the left button holds down.
    pub down: Option<usize>,
}

impl List {
    pub fn new(n: usize) -> List {
        List { n, ..Default::default() }
    }

    /// Up (-1) or Down (1): the next row; the ends stop. Nothing while a button is held.
    pub fn step(&mut self, d: i32) -> Act {
        if self.down.is_some() {
            return Act::None;
        }
        let to = (self.sel as i32 + d).clamp(0, self.n as i32 - 1) as usize;
        if to == self.sel {
            return Act::None;
        }
        self.sel = to;
        Act::Show
    }

    /// The answer of a key (question::key_answer).
    pub fn answer(&self, yes: bool) -> Act {
        Act::Done(yes.then_some(self.sel))
    }

    /// A left press: a button goes down, a row is picked.
    pub fn press(&mut self, x: i32, y: i32) -> Act {
        if self.down.is_some() {
            return Act::None;
        }
        self.down = button_at(x, y);
        match row_at(self.n, x, y) {
            _ if self.down.is_some() => Act::Show,
            Some(i) if i != self.sel => {
                self.sel = i;
                Act::Show
            }
            _ => Act::None,
        }
    }

    /// The left button goes up: a held button answers (as the 1.13b box, wherever the mouse is).
    pub fn release(&mut self) -> Act {
        match self.down.take() {
            Some(k) => self.answer(k == 1),
            None => Act::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quickkeep::{keep, Reason};

    fn game(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ja1_restorelist_{}_{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// A QUICK.SAV with only the fields of a row: day, 15:05, sector 28, enemies.
    fn quick(day: u8, enemies: u8) -> Vec<u8> {
        let mut q = vec![0u8; 121752];
        q[0] = day;
        (q[0xA0B2 + 342], q[0xA0B2 + 341], q[0xA0B2 + 153]) = (15, 5, 27);
        q[0x751A + 9 * 27 + 1] = enemies;
        q
    }

    /// QUICK.SAV first, then the sets, newest first; no row for the same bytes or for a set that cannot be read; six
    /// rows at most; the sets alone when there is no QUICK.SAV.
    #[test]
    fn rows_order_and_limit() {
        let d = game("rows");
        let put = |b: &[u8]| std::fs::write(d.join("QUICK.SAV"), b).unwrap();
        assert!(rows(&d).is_empty());
        for k in 1..=7u8 {
            put(&quick(k, 0));
            keep(&d, &format!("S{k}"), "SET", Reason::Own, false, k as u128).unwrap();
        }
        put(&[1, 2, 3]);
        keep(&d, "SHORT", "SHORT", Reason::Own, false, 90).unwrap();
        put(&quick(7, 0)); // the bytes of S7
        let days = |v: &[Row]| v.iter().map(|r| (r.day, r.kept.is_some())).collect::<Vec<_>>();
        assert_eq!(days(&rows(&d)), [(7, false), (6, true), (5, true), (4, true), (3, true), (2, true)]);
        put(&quick(9, 4));
        let v = rows(&d);
        assert_eq!(days(&v), [(9, false), (7, true), (6, true), (5, true), (4, true), (3, true)]);
        assert_eq!((v[0].hour, v[0].minute, v[0].sector, v[0].enemies), (15, 5, Some(28), 4));
        assert_eq!(Some(v[0].time_ns), quickkeep::file_ns(&d.join("QUICK.SAV")));
        std::fs::remove_file(d.join("QUICK.SAV")).unwrap();
        assert_eq!(days(&rows(&d)), [(7, true), (6, true), (5, true), (4, true), (3, true), (2, true)]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_deadly_games_save_names_the_switch() {
        assert_eq!(error_text("QUICK.SAV: 5 bytes"), b"This save does not load.");
        assert_eq!(error_text("slot 1 holds a Deadly Games merc: turn on dg_mercs to load it"), b"This save needs DG mercs.");
    }

    #[test]
    fn clock_is_12_hours() {
        assert_eq!([clock(0, 5), clock(7, 10), clock(12, 0), clock(23, 59)], ["12:05 AM", "7:10 AM", "12:00 PM", "11:59 PM"]);
        assert_eq!(date(1_764_459_900_000_000_000), quickkeep::date_time(1_764_459_900_000_000_000)[5..16]);
    }

    /// The box grows upward and stays on the screen; the hit areas of the rows and of the buttons.
    #[test]
    fn hit_boxes() {
        for n in 1..=ROWS {
            let (x, y, w, h) = frame(n);
            assert!(x >= 0 && y >= 0 && x + w <= 320 && y + h == BOTTOM, "{n} rows");
            let top = y + 24;
            assert_eq!((row_at(n, 100, top - 1), row_at(n, 100, top)), (None, Some(0)));
            assert_eq!((row_at(n, 100, top + STEP * n as i32 - 1), row_at(n, 100, top + STEP * n as i32)), (Some(n - 1), None));
            assert_eq!((row_at(n, 62, top), row_at(n, 63, top), row_at(n, 256, top), row_at(n, 257, top)), (None, Some(0), Some(0), None));
        }
        assert_eq!([button_at(74, 144), button_at(111, 159), button_at(208, 144), button_at(245, 159)], [Some(0), Some(0), Some(1), Some(1)]);
        assert_eq!([button_at(73, 144), button_at(112, 144), button_at(208, 143), button_at(208, 160)], [None; 4]);
    }

    #[test]
    fn keys_and_mouse() {
        let mut l = List::new(3);
        assert_eq!((l.answer(true), l.answer(false)), (Act::Done(Some(0)), Act::Done(None)));
        assert_eq!([l.step(-1), l.step(1), l.step(1), l.step(1)], [Act::None, Act::Show, Act::Show, Act::None]);
        assert_eq!(l.answer(true), Act::Done(Some(2)));
        let top = frame(3).1 + 24;
        assert_eq!((l.press(100, top + STEP), l.sel, l.release()), (Act::Show, 1, Act::None), "a click picks and restores nothing");
        assert_eq!(l.press(100, top + STEP), Act::None);
        // OK held: the keys and another press do nothing; the release answers with the picked row
        assert_eq!((l.press(210, 150), l.down), (Act::Show, Some(1)));
        assert_eq!((l.step(1), l.press(100, top), l.sel), (Act::None, Act::None, 1));
        assert_eq!((l.release(), l.down), (Act::Done(Some(1)), None));
        l.press(80, 150);
        assert_eq!(l.release(), Act::Done(None));
    }

    /// The picture changes only inside the box; the picked row has the bar; a sector with enemies has the red plate; a
    /// held button shows its other face.
    #[test]
    fn picture() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe) = (root.join("rom/JA1.gog"), root.join("build/game113b/JA.EXE"));
        if !iso.exists() || !exe.exists() {
            return;
        }
        let row = |enemies| Row { kept: None, day: 12, hour: 23, minute: 59, sector: Some(28), enemies, time_ns: 0 };
        let base = vec![0xEEu8; 64000];
        let show = |rows: &[Row], sel, down| draw(iso.to_str().unwrap(), exe.to_str().unwrap(), &base, rows, sel, down).unwrap();
        for n in 1..=ROWS {
            let img = show(&vec![row(0); n], n - 1, None);
            let (x, y, w, h) = frame(n);
            for (i, &p) in img.iter().enumerate() {
                let (px, py) = (i as i32 % 320, i as i32 / 320);
                assert!((x..x + w).contains(&px) && (y..y + h).contains(&py) || p == 0xEE, "{n} rows: pixel {px} {py}");
            }
            let bar = |i: i32| img[((y + 24 + STEP * i) * 320 + x + 12) as usize] == 0x0A;
            assert_eq!((0..n as i32).filter(|&i| bar(i)).collect::<Vec<_>>(), [n as i32 - 1]);
        }
        let diff = |a: &[u8], b: &[u8]| {
            let v: Vec<(i32, i32)> = (0..64000).filter(|&i| a[i] != b[i]).map(|i| (i as i32 % 320, i as i32 / 320)).collect();
            let (xs, ys) = (v.iter().map(|p| p.0), v.iter().map(|p| p.1));
            (xs.clone().min().unwrap(), ys.clone().min().unwrap(), xs.max().unwrap(), ys.max().unwrap())
        };
        let green = show(&[row(0), row(0)], 0, None);
        let (l, t, r, b) = diff(&green, &show(&[row(0), row(4)], 0, None));
        let y2 = frame(2).1 + 27 + STEP;
        assert!(l >= 160 && r <= 180 && t >= y2 && b < y2 + 8, "plate {l} {t} {r} {b}");
        let (l, t, r, b) = diff(&green, &show(&[row(0), row(0)], 0, Some(1)));
        assert!(l >= 208 && r <= 246 && t >= 144 && b <= 160, "OK {l} {t} {r} {b}");
    }

    /// Alt+R and the Control Panel button: QUICK.SAV alone is enough, mod on or off; with no QUICK.SAV a kept set counts
    /// only when the mod is on; a kept set that cannot be read never counts; no save folder = nothing to restore.
    #[test]
    fn what_can_be_restored() {
        crate::sidesave::run_alone("restorelist::tests::what_can_be_restored", || {
            let d = game("can");
            let q = d.join("QUICK.SAV");
            // mod off, mod on
            let can = || {
                [0, 1].map(|v| {
                    crate::config::set_for_test(crate::config::RESTORE_LIST, v);
                    can_restore(Some(&d))
                })
            };
            assert_eq!(can(), [false, false], "an empty folder");
            std::fs::write(&q, [1, 2, 3]).unwrap();
            assert_eq!(can(), [true, true], "QUICK.SAV is there (1.13b does not look inside)");
            keep(&d, "SHORT", "SHORT", Reason::Own, false, 1).unwrap();
            std::fs::remove_file(&q).unwrap();
            assert_eq!(can(), [false, false], "only a set that cannot be read");
            std::fs::write(&q, quick(3, 0)).unwrap();
            keep(&d, "GOOD", "GOOD", Reason::Own, false, 2).unwrap();
            std::fs::remove_file(&q).unwrap();
            assert_eq!(can(), [false, true], "only a kept set");
            assert!(!can_restore(None));
            let _ = std::fs::remove_dir_all(&d);
        });
    }

    /// The sha256 over seven whole pictures of the list, one to six rows, each picked row, both buttons up and down.
    /// The pictures of 898fb6a4 (mock v3, #91). A wanted change of the look needs a new number: look at the pictures
    /// of the smoke step window_restore_list first.
    #[test]
    fn picture_is_the_reference() {
        crate::sidesave::run_alone("restorelist::tests::picture_is_the_reference", picture_case);
    }

    fn picture_case() {
        std::env::set_var("TZ", ""); // UTC: the rows show the local time
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe) = (root.join("rom/JA1.gog"), root.join("build/game113b/JA.EXE"));
        if !iso.exists() || !exe.exists() {
            return;
        }
        let (iso, exe) = (iso.to_str().unwrap(), exe.to_str().unwrap());
        let row = |day, hour, sector, enemies, days: u128| Row {
            kept: None, day, hour, minute: 5 * hour, sector, enemies, time_ns: (1_764_459_900 + days * 86400) * 1_000_000_000,
        };
        let all = [row(12, 11, Some(28), 1, 0), row(3, 0, Some(60), 0, 1), row(105, 7, None, 0, 12), row(1, 10, Some(7), 12, 40),
                   row(9, 9, Some(1), 0, 200), row(44, 2, Some(44), 2, 364)];
        let base: Vec<u8> = (0..64000).map(|i| (i % 251) as u8).collect();
        let mut bytes = vec![];
        for (n, sel, down) in [(1, 0, None), (2, 1, Some(0)), (3, 0, Some(1)), (4, 2, None), (5, 4, None), (6, 3, Some(1)), (6, 5, None)] {
            let img = draw(iso, exe, &base, &all[..n], sel, down).unwrap();
            bytes.extend(img);
        }
        let got: String = crate::record::sha256(&bytes).iter().map(|x| format!("{:02x}", x)).collect();
        assert_eq!(got, "d03493ea05b09176afdac10807babefa285e8cae832d354af545e4fc05ac1dee");
    }
}
