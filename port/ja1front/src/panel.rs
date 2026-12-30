//! The merc panel (docs/spec/panel.md): loading the panel sheet, fonts and faces, and drawing one slot.
use crate::data::{Common, Tileset};
use crate::iso::Iso;
use crate::soldier::REC;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

pub const PW: i32 = 320;
pub const PH: i32 = 200;
/// The stat popup picture (panel.md "Stat popup").
pub const POP_W: i32 = 100;
pub const POP_H: i32 = 42;
pub const POP_X: i32 = 173;
pub const POP_Y: i32 = 18;
const SHEET_H: usize = 160;

fn bad(msg: String) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}

// ---------------------------------------------------------------------------------------------------------------
// Files

/// A member of a Sir-tech archive (speech.md "Archives"), by name (case-insensitive); the original's ArcSeek
/// 0x534A4 (directory at +0x14, records of 0x20).
pub fn archive_member(arc: &[u8], name: &str) -> io::Result<Vec<u8>> {
    let (off, size) =
        crate::sab::find_member(arc, name).ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, name.to_string()))?;
    arc.get(off..off + size).map(|s| s.to_vec()).ok_or_else(|| bad(format!("member {} past the end", name)))
}

/// An 8-bit PCX image: (width, height, pixels row-major at pitch = width).
// SPEC GAP: the spec names the files as PCX but does not describe the format; this is the common ZSoft PCX
// (128-byte header, RLE: a byte >= 0xC0 gives count = byte & 0x3F of the next byte), one plane of 8 bits.
pub fn pcx(data: &[u8]) -> io::Result<(usize, usize, Vec<u8>)> {
    if data.len() < 128 {
        return Err(bad("PCX header truncated".into()));
    }
    let w16 = |a: usize| u16::from_le_bytes([data[a], data[a + 1]]) as usize;
    let (x0, y0, x1, y1) = (w16(4), w16(6), w16(8), w16(10));
    if x1 < x0 || y1 < y0 {
        return Err(bad("PCX bad size".into()));
    }
    let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
    let planes = data[65].max(1) as usize;
    let bpl = w16(66).max(w);
    let total = bpl * planes * h;
    let mut raw = Vec::with_capacity(total);
    let mut p = 128;
    while raw.len() < total && p < data.len() {
        let b = data[p];
        p += 1;
        if b >= 0xC0 {
            let v = *data.get(p).ok_or_else(|| bad("PCX data truncated".into()))?;
            p += 1;
            for _ in 0..(b & 0x3F) {
                raw.push(v);
            }
        } else {
            raw.push(b);
        }
    }
    if raw.len() < total {
        return Err(bad("PCX data short".into()));
    }
    let mut out = vec![0u8; w * h];
    for y in 0..h {
        let s = y * bpl * planes;
        out[y * w..(y + 1) * w].copy_from_slice(&raw[s..s + w]);
    }
    Ok((w, h, out))
}

fn game_dir(exe_path: &str) -> PathBuf {
    Path::new(exe_path).parent().map(|p| p.to_path_buf()).unwrap_or_default()
}

/// One font: raw sheet, pitch, glyph height and the 131 widths.
pub struct Font {
    pub sheet: Vec<u8>,
    pub pitch: usize,
    pub height: usize,
    pub widths: &'static [u8; 131],
}

/// A byte at `off` of font sheet `font`. The original holds the three files one after the other (0x22570C), and a
/// glyph at x < 0 with w enlarged reads past its sheet into the next one. Past the third file the original reads the
/// pointers 0x229790 (only with x below about -470, longer than any text); that gives 0 here.
fn font_byte(fonts: &[Font; 3], font: usize, off: i64) -> u8 {
    let mut off = off.max(0) as usize;
    for f in &fonts[font..] {
        match f.sheet.get(off) {
            Some(&b) => return b,
            None => off -= f.sheet.len(),
        }
    }
    0
}

/// The bytes that TextWidth 0x35880 reads as a width for byte 0x00..0x1F in font 0: every third byte below the char
/// table (0x944E0.., code bytes of the data block and the name "JA_big.fnt").
const WIDTH_BELOW: [u8; 32] = [
    52, 255, 14, 5, 52, 255, 15, 25, 52, 255, 16, 5, 52, 255, 17, 30, 52, 255, 74, 115, 108, 102, 0, 95, 69, 46, 116, 65,
    105, 102, 0, 1,
];
/// The same for byte 0xA3..0xFF in font 2: every third byte above the char table (0x949D7.., the font sizes and the
/// box tables after them).
const WIDTH_ABOVE: [u8; 93] = [
    1, 147, 0, 11, 0, 0, 0, 11, 0, 108, 0, 89, 0, 108, 0, 28, 0, 1, 0, 37, 1, 1, 0, 94, 1, 108, 0, 115, 0, 29, 0, 97, 0,
    59, 0, 124, 0, 59, 0, 63, 0, 208, 0, 72, 0, 208, 0, 129, 0, 59, 0, 150, 0, 203, 0, 8, 0, 200, 0, 52, 1, 1, 0, 56, 1,
    1, 0, 113, 0, 159, 0, 0, 115, 115, 0, 135, 2, 91, 0, 0, 6, 91, 0, 0, 4, 66, 0, 0, 11, 66, 0, 0, 7,
];

/// The width of byte `b` in TextWidth 0x35880. The function does not test the range: a byte outside 0x20..0xA2 reads
/// the table of the font before or after, or the data around the three tables. The byte is signed.
/// The width of the text `s` in font `font` (the sum of TextWidth 0x35880 over its bytes).
pub fn text_width(fonts: &[Font; 3], font: usize, s: &[u8]) -> i32 {
    s.iter().map(|&b| text_width_of(fonts, font, b)).sum()
}

fn text_width_of(fonts: &[Font; 3], font: usize, b: u8) -> i32 {
    let i = font as i32 * 131 + b as i32 - 0x20;
    let w = match i {
        i if i < 0 => WIDTH_BELOW[(i + 32) as usize],
        i if i >= 393 => WIDTH_ABOVE[(i - 393) as usize],
        i => fonts[i as usize / 131].widths[i as usize % 131],
    };
    w as i8 as i32
}

pub(crate) const W0: [u8; 131] = {
    let mut w = [4u8; 131];
    let mut i = 91;
    while i < 111 {
        w[i] = 0;
        i += 1;
    }
    w
};
const W1: [u8; 131] = [
    5, 6, 6, 6, 6, 6, 7, 5, 4, 4, 6, 6, 6, 5, 5, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 5, 6, 6, 6, 6, 6, 6, //
    6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, //
    6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 0, 0, 0, 0, 0, 0, 0, 0, //
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6,
];
const W2: [u8; 131] = [
    3, 3, 5, 8, 6, 7, 6, 3, 4, 4, 7, 6, 3, 5, 3, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 3, 3, 5, 6, 5, 6, 6, //
    6, 6, 6, 6, 5, 5, 6, 6, 3, 6, 6, 5, 8, 6, 6, 6, 6, 6, 6, 7, 6, 6, 9, 6, 7, 6, 9, 6, 5, 6, 6, 3, 6, //
    6, 6, 6, 6, 5, 6, 6, 3, 5, 6, 3, 9, 6, 6, 6, 6, 5, 6, 5, 6, 6, 9, 6, 6, 5, 9, 7, 6, 6, 7, 7, 9, 8, //
    7, 9, 10, 6, 9, 8, 7, 10, 7, 7, 9, 6, 6, 6, 6, 6, 6, 6, 7, 6, 6, 6, 6, 4, 6, 6, 6, 6, 6, 4, 6, 5,
];

impl Font {
    pub fn x_of(&self, c: usize) -> usize {
        self.widths[..c].iter().map(|&w| w as usize).sum()
    }
}

/// Everything the panel loads from the hard disk and the CD (cached per (iso, exe)).
pub struct PanelData {
    /// PANELS.PCC, 320 x 160, pitch 320.
    pub sheet: Vec<u8>,
    pub fonts: [Font; 3],
    /// FACES.PCX, 320 x 200.
    pub faces: Vec<u8>,
    /// DEADFACE.PCC, 28 x 25.
    pub deadface: Vec<u8>,
    /// POPINV.PCC, 100 x 42 (the stat popup picture).
    pub popinv: Vec<u8>,
    /// Insert #15143 part 2a: the inventory stat box area of INVAMB.PCC (drawn at (48, 14), inventory.md step 6) as
    /// STAT_GROUND (x0, y0, w, h) on the screen: its ground and engraved words; empty when the picture is missing.
    pub stat_ground: Vec<u8>,
    /// Insert #14737: the stone patch of the inventory tip fill (STONE_W x STONE_H, `stone_patch` of INVAMB.PCC);
    /// empty when the picture is missing.
    pub stone: Vec<u8>,
    /// CD DAT/JAGGED.DAT (the eye rows are its first bytes).
    pub jagged: Vec<u8>,
    /// The game folder (the folder of JA.EXE).
    pub dir: PathBuf,
    /// #43 mod `dg_mercs`: the eye rows of faces 67..76 (game folder DAT/DGEYES.DAT, 10 bytes; JAGGED.DAT cannot
    /// grow: its byte 64 on is sector data). Empty when the mod is off or the file is absent.
    pub dg_eyes: Vec<u8>,
}

/// #43 mod `dg_mercs`: the face sheet rows the converter writes (tools/dgconvert.py: row 6 of cells ends at 6 * 29 + 29).
pub const FACE_ROWS_DG: usize = 203;

impl PanelData {
    /// The eye row of face n (LoadMercFace 0x286C4 reads JAGGED.DAT byte n); #43 mod `dg_mercs`: faces 67..76 take
    /// DGEYES.DAT when it is there.
    pub fn eye_row(&self, n: usize) -> Option<&u8> {
        match n.checked_sub(67).and_then(|i| self.dg_eyes.get(i)) {
            Some(e) if n <= 76 => Some(e),
            _ => self.jagged.get(n),
        }
    }

    pub fn load(iso: &mut Iso, exe_path: &str) -> io::Result<PanelData> {
        let dir = game_dir(exe_path);
        let main = crate::datacache::read(crate::config::faces_main(&dir))?;
        let (w, h, sheet) = pcx(&archive_member(&main, "PANELS.PCC")?)?;
        if w != 320 || h < SHEET_H {
            return Err(bad(format!("PANELS.PCC is {} x {}", w, h)));
        }
        let sheet = sheet[..320 * SHEET_H].to_vec();
        let (w, fh, faces) = pcx(&archive_member(&main, "FACES.PCX")?)?;
        if w != 320 || fh < 200 {
            return Err(bad(format!("FACES.PCX is {} x {}", w, fh)));
        }
        let (w, h, dead) = pcx(&archive_member(&main, "DEADFACE.PCC")?)?;
        if w < 28 || h < 25 {
            return Err(bad(format!("DEADFACE.PCC is {} x {}", w, h)));
        }
        let mut deadface = vec![0u8; 28 * 25];
        for y in 0..25 {
            deadface[y * 28..y * 28 + 28].copy_from_slice(&dead[y * w..y * w + 28]);
        }
        let (w, h, pop) = pcx(&archive_member(&main, "POPINV.PCC")?)?;
        if w < POP_W as usize || h < POP_H as usize {
            return Err(bad(format!("POPINV.PCC is {} x {}", w, h)));
        }
        let mut popinv = vec![0u8; (POP_W * POP_H) as usize];
        for y in 0..POP_H as usize {
            popinv[y * POP_W as usize..(y + 1) * POP_W as usize].copy_from_slice(&pop[y * w..y * w + POP_W as usize]);
        }
        let amb = archive_member(&main, "INVAMB.PCC").ok().and_then(|m| pcx(&m).ok());
        let stone = amb.as_ref().map(|(w, h, px)| stone_patch(*w, *h, px)).unwrap_or_default();
        let stat_ground = amb.as_ref().map(|(w, h, px)| stat_ground_of(*w, *h, px)).unwrap_or_default();
        let font = |name: &str, pitch: usize, height: usize, widths: &'static [u8; 131]| -> io::Result<Font> {
            let sheet = crate::datacache::read(dir.join(name))?;
            if sheet.len() < pitch * height {
                return Err(bad(format!("{} is {} bytes", name, sheet.len())));
            }
            Ok(Font { sheet, pitch, height, widths })
        };
        let fonts = [font("JA_SMALL.FNT", 442, 7, &W0)?, font("JA_M_ENG.FNT", 659, 6, &W1)?, font("JA_BIG.FNT", 789, 11, &W2)?];
        let jagged = crate::iso::game_file(Some(exe_path), iso, "DAT\\JAGGED.DAT")?;
        let dg_eyes = if crate::config::dg_mercs_on() {
            crate::iso::read_any_case(&dir, "DAT\\DGEYES.DAT").unwrap_or_default()
        } else {
            Vec::new()
        };
        // #43 mod `dg_mercs`: faces 67..76 are cells 1..10 of sheet row 6 (y 174..202), so a converted sheet keeps 203
        // rows; the original cut (200 rows, face 66 and up refused) stays with the mod off.
        let rows = if crate::config::dg_mercs_on() && fh >= FACE_ROWS_DG { FACE_ROWS_DG } else { 200 };
        Ok(PanelData { sheet, fonts, faces: faces[..320 * rows].to_vec(), deadface, popinv, stone, stat_ground, jagged, dir, dg_eyes })
    }
}

fn panel_cache() -> &'static Mutex<HashMap<(String, String), Arc<PanelData>>> {
    static C: OnceLock<Mutex<HashMap<(String, String), Arc<PanelData>>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn panel_data(iso_path: &str, exe_path: &str) -> Result<Arc<PanelData>, i32> {
    let key = (iso_path.to_string(), exe_path.to_string());
    if let Some(d) = panel_cache().lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
        return Ok(d.clone());
    }
    let mut iso = Iso::open(iso_path).map_err(|_| crate::E_FILE)?;
    let d = Arc::new(PanelData::load(&mut iso, exe_path).map_err(|_| crate::E_FILE)?);
    panel_cache().lock().unwrap_or_else(|e| e.into_inner()).insert(key, d.clone());
    Ok(d)
}

/// The two frame pictures of a face buffer: `5` no light, `0xC` the selected merc (table 0x93732).
pub const LIGHT_OFF: u8 = 5;
pub const LIGHT_ON: u8 = 0xC;

thread_local! {
    /// The frame changes since the last `take_face_lights` (0 = no change). The library's selection code runs in
    /// host callbacks, and the face buffers belong to `Screen`.
    static FACE_LIGHTS: std::cell::Cell<[u8; 8]> = const { std::cell::Cell::new([0; 8]) };
}

/// Note that slot k gets frame picture `e` (callers of 0x46A4C in the host).
pub fn note_face_light(k: usize, e: u8) {
    if k < 8 {
        FACE_LIGHTS.with(|c| {
            let mut v = c.get();
            v[k] = e;
            c.set(v);
        });
    }
}

/// The frame changes since the last `take_face_lights`, per slot (0 = no change); the notes stay.
pub fn peek_face_lights() -> [u8; 8] {
    FACE_LIGHTS.with(|c| c.get())
}

/// The frame changes since the last call, per slot (0 = no change).
pub fn take_face_lights() -> [u8; 8] {
    FACE_LIGHTS.with(|c| c.replace([0; 8]))
}

thread_local! {
    /// Insert #14823 A: the slots whose death op 186 death_show reported since the last `take_dead_faces` (bit k).
    static DEAD_FACES: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}

/// Op 186 death_show (MercDies? 0x3A4A4) for slot k: its face becomes the last death-morph frame (the morph of a loud
/// death in the window overwrites it frame by frame first, see `Screen::morph_frame`).
pub fn note_dead_face(k: usize) {
    if k < 8 {
        DEAD_FACES.with(|c| c.set(c.get() | 1 << k));
    }
}

/// Clear slot k's pending dead face (its morph frames now fill the buffer).
pub fn drop_dead_face(k: usize) {
    if k < 8 {
        DEAD_FACES.with(|c| c.set(c.get() & !(1 << k)));
    }
}

/// The pending dead faces since the last call (bit k = slot k).
pub fn take_dead_faces() -> u8 {
    DEAD_FACES.with(|c| c.replace(0))
}

/// 0x46A4C: the 32 x 28 sheet area of frame picture `e` over a face buffer. BlitRemap 0x522E4 with table 0 and key 0,
/// and table byte 0x1B = 0 during the call (colour 0x1B in the selected frame's middle leaves the face).
pub fn face_light(d: &PanelData, table0: &[u8; 256], face: &mut [u8], e: u8) {
    let (sx, sy) = if e == LIGHT_ON { (0xF0, 0) } else { (0xC0, 0) };
    let mut t = *table0;
    t[0x1B] = 0;
    for r in 0..28usize {
        for c in 0..32usize {
            let v = t[d.sheet[(sy + r) * 320 + sx + c] as usize];
            if v != 0 {
                face[r * 32 + c] = v;
            }
        }
    }
}

/// LoadMercFace 0x286C4: fill a face buffer (32 x 32) for face number n: kind 0 alive (returns the eye row), 1 dead,
/// 2 after the death morph (frame 9). Only the bytes the loading writes change.
pub fn load_face(iso_path: &str, d: &PanelData, n: i32, kind: i32, out: &mut [u8]) -> Result<Option<u8>, i32> {
    if n < 0 || out.len() < 1024 {
        return Err(crate::E_ARG);
    }
    let n = n as usize;
    match kind {
        0 => {
            let (cx, cy) = (28 * (n % 11), 29 * (n / 11));
            if cy + 29 > d.faces.len() / 320 {
                return Err(crate::E_ARG);
            }
            for r in 0..29 {
                let src = &d.faces[(cy + r) * 320 + cx..(cy + r) * 320 + cx + 28];
                let at = if r < 25 { (2 + r) * 32 + 2 } else { (28 + r - 25) * 32 };
                out[at..at + 28].copy_from_slice(src);
            }
            let eye = *d.eye_row(n).ok_or(crate::E_FILE)?;
            Ok(Some(eye))
        }
        1 => {
            for r in 0..25 {
                out[(2 + r) * 32 + 2..(2 + r) * 32 + 30].copy_from_slice(&d.deadface[r * 28..r * 28 + 28]);
            }
            Ok(None)
        }
        2 => {
            // The 10 frames play in order into (2, 2); only frame 9 stays.
            Morph::load(iso_path, Some(&d.dir), n as i32)?.frame(9, out)?;
            Ok(None)
        }
        _ => Err(crate::E_ARG),
    }
}

/// Face n's death morph `MORF<n>.PCC` (CD DAT/MF1.DAT for n < 30, else DAT/MF2.DAT): 10 frames of 28 x 25 side by side.
pub struct Morph {
    w: usize,
    px: Vec<u8>,
}

impl Morph {
    /// The game folder `dir` first (OpenCDFile 0x38304 order; the GOG folder copies equal the CD files; #43: a mod's mixed
    /// archive goes there). The only disk access of a morph (Insert #17281 part 2: it was once per frame).
    pub fn load(iso_path: &str, dir: Option<&Path>, n: i32) -> Result<Morph, i32> {
        if n < 0 {
            return Err(crate::E_ARG);
        }
        let name = if n < 30 { "DAT\\MF1.DAT" } else { "DAT\\MF2.DAT" };
        let arc = match dir.and_then(|d| crate::iso::read_any_case(d, name)) {
            Some(a) => a,
            None => Iso::open(iso_path).and_then(|mut iso| iso.read(name)).map_err(|_| crate::E_FILE)?,
        };
        let m = archive_member(&arc, &format!("MORF{}.PCC", n)).map_err(|_| crate::E_FILE)?;
        let (w, h, px) = pcx(&m).map_err(|_| crate::E_FILE)?;
        if w < 280 || h < 25 {
            return Err(crate::E_FILE);
        }
        Ok(Morph { w, px })
    }

    /// Frame i (0..9) into a face buffer at (2, 2).
    pub fn frame(&self, i: usize, out: &mut [u8]) -> Result<(), i32> {
        if i > 9 || out.len() < 1024 {
            return Err(crate::E_ARG);
        }
        for r in 0..25 {
            let s = r * self.w + 28 * i;
            out[(2 + r) * 32 + 2..(2 + r) * 32 + 30].copy_from_slice(&self.px[s..s + 28]);
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Drawing

/// Elements of the panel sheet: (x, y, w, h).
pub(crate) fn element(e: usize) -> (i32, i32, i32, i32) {
    match e {
        0 => (0, 0, 48, 42),
        7 => (0, 42, 48, 42),
        // panel.md "The switch view": open / close frames and the switch faces
        1 => (48, 0, 48, 42),
        2 => (96, 0, 48, 42),
        3 => (144, 0, 48, 42),
        8 => (48, 42, 48, 42),
        9 => (96, 42, 48, 42),
        10 => (144, 42, 48, 42),
        0x45 => (155, 84, 9, 8),
        0x46 => (164, 84, 9, 8),
        0x47 => (173, 84, 9, 8),
        0x48 => (182, 84, 9, 8),
        0x49 => (172, 110, 9, 8),
        0x4A => (181, 110, 9, 8),
        0x4B => (190, 110, 9, 8),
        0x4C => (199, 110, 9, 8),
        4 => (229, 0, 11, 27),
        11 => (209, 29, 11, 27),
        17 => (242, 2, 28, 25),
        // 0x21198: the name strip under a face on the A.I.M. screen
        0x18 => (272, 34, 28, 6),
        80 => (105, 117, 3, 1),
        81 => (105, 116, 3, 1),
        82 => (108, 117, 3, 1),
        83 => (108, 116, 3, 1),
        84 => (111, 117, 3, 1),
        85 => (111, 116, 3, 1),
        86 => (155, 95, 3, 1),
        87 => (155, 96, 3, 1),
        88 => (230, 1, 3, 25),
        89 => (233, 1, 3, 25),
        90 => (236, 1, 3, 25),
        91 => (210, 30, 3, 25),
        92 => (213, 30, 3, 25),
        93 => (216, 30, 3, 25),
        104 => (242, 2, 24, 22),
        0x12 => (192, 77, 38, 16),
        0x3C => (272, 83, 48, 49),
        0x28 => (115, 98, 57, 20),
        0x29 => (161, 118, 57, 20),
        0x2A => (104, 118, 57, 21),
        0x3B => (0, 84, 42, 62),
        0x2D => (240, 49, 20, 16),
        0x38 => (219, 65, 13, 9),
        0x39 => (232, 65, 12, 8),
        0x2C => (220, 49, 20, 16),
        0x19 => (192, 67, 14, 10),
        0x1A => (206, 67, 12, 10),
        0x1B => (192, 56, 10, 11),
        0x1C => (202, 56, 9, 11),
        0x35 => (91, 119, 13, 13),
        0x32 => (272, 0, 44, 17),
        0x34 => (78, 119, 13, 13),
        0x36 => (78, 132, 13, 7),
        0x37 => (91, 132, 13, 7),
        0x41 => (78, 107, 37, 9),
        0x13 => (230, 77, 38, 16),
        0x16 => (268, 65, 25, 18),
        0x17 => (293, 65, 25, 18),
        0x75 => (300, 133, 16, 16),
        0x78 => (198, 147, 37, 12),
        0x79 => (235, 147, 37, 12),
        34 => (42, 114, 36, 10),
        35 => (42, 104, 36, 10),
        36 => (42, 94, 36, 10),
        39 => (42, 84, 36, 10),
        43 => (42, 134, 36, 10),
        37 => (162, 140, 36, 10),
        38 => (42, 124, 36, 10),
        // strategic.md "The day-end screen": the OK buttons' faces (element table 0x93732)
        0x65 => (52, 144, 26, 16),
        0x66 => (134, 139, 26, 16),
        20 => (260, 49, 26, 16),
        21 => (286, 49, 26, 16),
        58 => (245, 65, 16, 9),
        114 => (238, 131, 14, 7),
        115 => (238, 138, 14, 7),
        0x2E => (172, 93, 47, 17),
        0x2F => (276, 17, 43, 17),
        0x30 => (221, 93, 51, 18),
        0x31 => (220, 29, 52, 19),
        0x43 => (220, 111, 52, 20),
        0x42 => (312, 49, 5, 13),
        0x69 => (272, 17, 47, 17),
        103 => (272, 132, 28, 25),
        95 => (131, 87, 20, 8),
        99 => (78, 149, 20, 8),
        // strategic.md "Salary raise": the dollar field of the salary box
        0x7B => (240, 77, 28, 16),
        100 => (98, 149, 20, 8),
        // panel.md "The mouse pointer"
        61 => (218, 131, 18, 16),
        62 => (38, 146, 11, 11),
        63 => (192, 29, 12, 15),
        78 => (27, 146, 11, 11),
        97 => (0, 146, 11, 11),
        98 => (11, 146, 11, 11),
        _ => unreachable!("element {}", e),
    }
}

/// Side offsets (face, pair 1, health, energy, AP) per column.
const SIDE: [[(i32, i32); 5]; 2] = [
    [(14, 3), (16, 5), (3, 4), (7, 5), (10, 5)],
    [(3, 3), (5, 5), (35, 4), (39, 5), (42, 5)],
];

/// The offsets of a slot's parts for column byte +0x180: [0] the face, [2] the bar area.
pub fn slot_side(column: u8) -> &'static [(i32, i32); 5] {
    &SIDE[if slot_column(column) == 0 { 0 } else { 1 }]
}

/// Plan D part 4 (b) (Insert #15658; B4 of Insert #15647, the maintainer: "they should all be facing the same way"): the
/// column byte +0x180 as the slot drawing and the slot hit tests read it. With `ui_revamp` on every slot uses the
/// left layout (0): the slot art (elements 0/7 and 4/11) is the same picture in both columns, only the face and bar
/// places differ by this byte, so the right slots draw the left layout through their own draw calls. The soldier
/// record keeps its 1.13b byte (saves, logic). Mod off = the byte as it is.
pub fn slot_column(column: u8) -> u8 {
    slot_column_in(crate::uirevamp::on(), column)
}

/// `slot_column` with the mod setting given.
pub fn slot_column_in(revamp: bool, column: u8) -> u8 {
    if revamp { 0 } else { column }
}
const DYING_TINT: [u8; 4] = [112, 118, 117, 116];
const ASSIGN: [&[u8]; 8] = [b"ON DUTY", b"REST", b"TRAIN", b"DOCTOR", b"PATIENT", b"REPAIR", b"FIRE", b"ESCORT"];

pub struct Painter<'a> {
    pub d: &'a PanelData,
    pub buf: &'a mut [u8],
    pub table0: &'a mut [u8; 256],
    pub table29: &'a [u8; 256],
}

impl<'a> Painter<'a> {
    #[inline]
    pub(crate) fn put(&mut self, x: i32, y: i32, v: u8) {
        // SPEC GAP: the spec does not clip; a pixel outside the 320 x 200 buffer is dropped here.
        let off = y as i64 * PW as i64 + x as i64;
        if off >= 0 && (off as usize) < self.buf.len() {
            self.buf[off as usize] = v;
        }
    }
    #[inline]
    pub(crate) fn get(&self, x: i32, y: i32) -> Option<u8> {
        let off = y as i64 * PW as i64 + x as i64;
        if off >= 0 && (off as usize) < self.buf.len() {
            Some(self.buf[off as usize])
        } else {
            None
        }
    }
    #[inline]
    pub(crate) fn sheet(&self, x: i32, y: i32) -> u8 {
        // SPEC GAP: reads past the 320 x 160 sheet are not described (an AP bar with apLeft far below 0 has an empty
        // part of up to 153 rows and reaches past row 159); they give 0 here, the original reads other bytes.
        let off = y as i64 * 320 + x as i64;
        if off >= 0 && (off as usize) < self.d.sheet.len() {
            self.d.sheet[off as usize]
        } else {
            0
        }
    }

    /// Element e at (x, y), optional row count; sheet pixel 0 is not written (DrawPanelElem 0x469F0; with a row count
    /// DrawPanelElemRows 0x46990).
    pub fn element(&mut self, e: usize, x: i32, y: i32, rows: Option<i32>) {
        let (sx, sy, w, h) = element(e);
        for r in 0..rows.unwrap_or(h) {
            for c in 0..w {
                let p = self.sheet(sx + c, sy + r);
                if p != 0 {
                    self.put(x + c, y + r, p);
                }
            }
        }
    }

    /// The 3 pixels at the element's sheet position to rows y .. y + n - 1 (all written): PanelBarRows? 0x1F660.
    pub fn bar_rows(&mut self, e: usize, x: i32, y: i32, n: i32) {
        let (sx, sy, _, _) = element(e);
        for r in 0..n {
            for c in 0..3 {
                let p = self.sheet(sx + c, sy);
                self.put(x + c, y + r, p);
            }
        }
    }

    /// Element e remapped with table 0 (BlitRemap 0x522E4, key 0).
    pub(crate) fn remapped0(&mut self, e: usize, x: i32, y: i32) {
        let (sx, sy, w, h) = element(e);
        for r in 0..h {
            for c in 0..w {
                let v = self.table0[self.sheet(sx + c, sy + r) as usize];
                if v != 0 {
                    self.put(x + c, y + r, v);
                }
            }
        }
    }

    pub fn text(&mut self, s: &[u8], x: i32, y: i32, centred: bool, fg: u8, shadow: u8, font: usize) {
        self.text_mode(s, x, y, centred, fg, shadow, font, 300);
    }

    /// Text with mode `mode`: 300 = normal; else "Text with a background" (glyph pixel 0 -> colour `mode`). The glyphs go
    /// through BlitRemapKey 0x5232D (DrawText 0x358D0).
    #[allow(clippy::too_many_arguments)]
    pub fn text_mode(&mut self, s: &[u8], mut x: i32, mut y: i32, centred: bool, fg: u8, shadow: u8, font: usize,
                     mode: i32) {
        let f = &self.d.fonts[font];
        if centred {
            let sum: i32 = s
                .iter()
                .map(|&b| text_width_of(&self.d.fonts, font, b))
                .sum();
            x -= sum / 2;
        }
        if font == 0 {
            y -= 1;
        }
        let (s_ff, s_fe) = (self.table0[0xFF], self.table0[0xFE]);
        self.table0[0xFF] = fg;
        self.table0[0xFE] = shadow;
        for &b in s {
            let c = b as i32 - 0x20;
            if !(0..131).contains(&c) {
                return; // the two table bytes stay changed
            }
            let mut w = f.widths[c as usize] as i32;
            if (x as u32).wrapping_add(w as u32) > 320 {
                w = 320 - x;
            }
            if w == 0 {
                // A copy of 0 columns runs 2^32 columns in the original (strategic.md, glyph 0x7F).
                crate::elog!("stop point: the original game crashes here (text glyph of width 0)");
            }
            let gx = f.x_of(c as usize) as i32;
            if mode != 300 {
                self.table0[0] = mode as u8;
            }
            for j in 0..f.height as i32 {
                for i in 0..w {
                    let off = j as i64 * f.pitch as i64 + (gx + i) as i64;
                    let p = font_byte(&self.d.fonts, font, off);
                    if shadow != 0 && mode == 300 {
                        if p != 0 {
                            let v = self.table0[p as usize];
                            self.put(x + i, y + j, v);
                        }
                    } else {
                        let v = self.table0[p as usize];
                        if v != 0 {
                            self.put(x + i, y + j, v);
                        }
                    }
                }
            }
            if mode != 300 {
                self.table0[0] = 0;
            }
            x += w;
            // Signed here, unsigned in the original (`ja`): the same, because the clip above keeps x + w at 0 or more.
            if x > 319 {
                break;
            }
        }
        self.table0[0xFF] = s_ff;
        self.table0[0xFE] = s_fe;
    }

    pub fn number2(&mut self, v: i32, x: i32, y: i32, fg: u8, shadow: u8, font: usize) {
        let mut s = v.to_string().into_bytes();
        while s.len() < 2 {
            s.insert(0, b'^');
        }
        self.text(&s, x, y, false, fg, shadow, font);
    }

    pub fn frame(&mut self, x0: i32, y0: i32, mut x1: i32, mut y1: i32, colour: u8) {
        self.table0[1] = colour;
        // Frames wider than 194 or higher than 83: the rest e (8-bit signed) is drawn as a second part.
        let (mut ew, mut eh) = (0, 0);
        if x1 - x0 > 0xC2 {
            ew = (x1 - x0 - 0xC2) as i8 as i32;
            x1 = x0 + 0xC2;
        }
        if y1 - y0 > 0x53 {
            eh = (y1 - y0 - 0x53) as i8 as i32;
            y1 = y0 + 0x53;
        }
        self.frame_row(x0, y0, x1 - x0);
        self.frame_row(x0, y1 + eh, x1 - x0 + 1);
        if ew > 0 {
            self.frame_row(x1, y0, ew);
            self.frame_row(x1, y1 + eh, ew + 1);
        }
        self.frame_column(x0, y0, y1 - y0);
        self.frame_column(x1 + ew, y0, y1 - y0);
        if eh > 0 {
            self.frame_column(x0, y1, eh);
            self.frame_column(x1 + ew, y1, eh);
        }
        self.table0[1] = 1;
    }

    fn frame_row(&mut self, x: i32, y: i32, n: i32) {
        for i in 0..n {
            let v = self.table0[self.sheet(78 + i, 159) as usize];
            if v != 0 {
                self.put(x + i, y, v);
            }
        }
    }

    fn frame_column(&mut self, x: i32, y: i32, n: i32) {
        for j in 0..n {
            let v = self.table0[self.sheet(319, j) as usize];
            if v != 0 {
                self.put(x, y + j, v);
            }
        }
    }

    /// PortraitTint? 0x31C0C.
    pub fn tint(&mut self, x: i32, y: i32, c: u8) {
        let old = self.table0[0x1B];
        self.table0[0x1B] = c;
        self.remapped0(17, x + 2, y + 2);
        self.table0[0x1B] = old;
    }

    pub fn darken(&mut self, x: i32, y: i32) {
        for r in 0..25 {
            for c in 0..28 {
                if let Some(p) = self.get(x + 2 + c, y + 2 + r) {
                    let v = self.table29[p as usize];
                    self.put(x + 2 + c, y + 2 + r, v);
                }
            }
        }
    }

    pub(crate) fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, v: u8) {
        for r in 0..h {
            for c in 0..w {
                self.put(x + c, y + r, v);
            }
        }
    }
}

/// World and front-end values for one slot drawing.
pub struct SlotEnv<'a> {
    pub slot: u8,
    pub selected: u8,
    pub combat: u8,
    pub opt_onscreen: u8,
    pub speaker: u8,
    pub hover: u8,
    pub ap_warned: [u8; 8],
    /// 8 x 1024 face buffers.
    pub faces: &'a [u8],
    pub tileset: &'a Tileset,
}

fn s8(r: &[u8], o: usize) -> i32 {
    r[o] as i8 as i32
}
fn u16_at(r: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([r[o], r[o + 1]])
}

/// "Drawing one slot". `soldiers` = 48 x 512 records (the eye state +0x1AC is written).
/// SlotMouse 0x118F3: "cont" over the face of slot `slot` (font 0, centred at face + (15, 12), fg 0x27, shadow 1).
pub fn draw_cont(p: &mut Painter, slot: u8, soldiers: &[u8]) {
    if let Some((x, y)) = cont_at(slot, soldiers) {
        p.text(b"cont", x, y, true, 0x27, 1, 0);
    }
}

// ---- #79 mod `spotted_eye` (Insert #14172 + #14200; port mod, not in the original, default off) ----
/// The `spotted_eye` setting (JA1_SPOTTED_EYE = 1), read once.
/// #79 Insert #14397 todo 3.4 `hidden_spotter` (live switch, default on).
pub fn hidden_spotter_on() -> bool {
    crate::config::on(crate::config::HIDDEN_SPOTTER)
}

pub fn spotted_eye_on() -> bool {
    crate::config::on(crate::config::SPOTTED_EYE)
}

/// The freshness rank of a sight level (ai.md "Share sightings": 1 > 2 > -1 > 3 > -2 > 4 > -3 > 0).
fn spot_rank(v: i8) -> u8 {
    match v {
        1 => 7,
        2 => 6,
        -1 => 5,
        3 => 4,
        -2 => 3,
        4 => 2,
        -3 => 1,
        _ => 0,
    }
}

/// What the enemies know of merc `slot`: the freshest of the side knowledge byte and the sight flags (+0x13A + slot)
/// of the enemies in play (slots 0x28..0x2F, in the sector, in play, health 15 or more). The side byte alone is not
/// enough: an enemy's flag goes to 1 when it sees the merc, but the side byte follows only at a Share sightings of an
/// enemy (seen 2026-11-27 in DAY_fight48d: enemy 43 sees all mercs and shoots, knowledge[0..7] stays 0).
/// Insert #14397 todo 3.4: with `hidden_spotter` off only enemies the squad sees now (side knowledge byte of the
/// enemy = 1) count, and the merc's own side byte (no single enemy behind it) does not.
pub fn spotted_level(soldiers: &[u8], knowledge: &[u8], slot: usize) -> i8 {
    spotted_level_with(soldiers, knowledge, slot, hidden_spotter_on())
}

/// spotted_level with `hidden_spotter` = `hidden`.
/// Insert #15793: the side byte counts only while an enemy is in the sector and in play (+0x182, +0x138, +0x183 not 0).
/// Nothing clears it when the last enemy dies, so after a won fight it would keep the eye / ear mark (display only).
pub fn spotted_level_with(soldiers: &[u8], knowledge: &[u8], slot: usize, hidden: bool) -> i8 {
    let live = (0x28..0x30usize).any(|e| {
        soldiers.get(e * REC..(e + 1) * REC).is_some_and(|s| s[0x182] != 0 && s[0x138] != 0 && s[0x183] != 0)
    });
    let mut best = if hidden && live { knowledge.get(slot).copied().unwrap_or(0) as i8 } else { 0 };
    for e in 0x28..0x30usize {
        let Some(s) = soldiers.get(e * REC..(e + 1) * REC) else { break };
        if s[0x182] == 0 || s[0x138] == 0 || (s[0x183] as i8) < 15 {
            continue;
        }
        if !hidden && knowledge.get(e).copied() != Some(1) {
            continue;
        }
        let f = s[0x13A + slot] as i8;
        if spot_rank(f) > spot_rank(best) {
            best = f;
        }
    }
    best
}

/// The mark of a sight level: 1 = red eye (an enemy sees the merc now), 2..4 = amber eye (seen before), -1..-3 = grey
/// ear (heard only), else none.
pub fn spotted_mark(level: i8) -> Option<u8> {
    match level {
        1 => Some(SPOT_RED),
        2..=4 => Some(SPOT_AMBER),
        -3..=-1 => Some(SPOT_GREY),
        _ => None,
    }
}

/// Mark colours (tactical palette, the nearest entries to the mock colours of #79 c14202 / build2.py): red, amber,
/// grey, blue, white, orange; pupil = 0xFF.
pub const SPOT_RED: u8 = 0x72;
pub const SPOT_AMBER: u8 = 0x12;
pub const SPOT_GREY: u8 = 0xE6;
const MARK_BLUE: u8 = 0xA1;
const MARK_WHITE: u8 = 0x68;
const MARK_ORANGE: u8 = 0x9C;
const SPOT_PUPIL: u8 = 0xFF;
/// The icons of the mock on #79 (c14199 eye / ear, c14202 the own-state marks): 1 = colour, 2 = pupil.
const EYE: [&[u8]; 5] = [b"0011100", b"0100010", b"1002001", b"0100010", b"0011100"];
const EAR: [&[u8]; 6] = [b"01100", b"10010", b"10100", b"10100", b"01000", b"10000"];
const DROP: [&[u8]; 6] = [b"00100", b"00100", b"01110", b"11111", b"11111", b"01110"];
const DROP1: [&[u8]; 6] = [b"00100", b"00100", b"01010", b"10001", b"10001", b"01110"];
const LOCK: [&[u8]; 7] = [b"0001000", b"0111110", b"0101010", b"1112111", b"0101010", b"0111110", b"0001000"];
const SWIM: [&[u8]; 6] = [b"0000000", b"0100100", b"1011011", b"0000000", b"0100100", b"1011011"];
const ALONE: [&[u8]; 7] = [b"00100", b"01110", b"00100", b"01110", b"10101", b"01010", b"01010"];

/// #79 own-state marks (Insert #14203), highest priority first: place A shows the first active one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Own {
    /// Heavy bleed: the bleeding mark +0x186 = 1 and the bleed runs (combat.md "Bleeding").
    BleedHeavy,
    /// Light bleed: wounds +0x185 > 12, no mark, the bleed runs.
    Bleed,
    /// Relentless lock: MoveMercTo step 2 refuses a move order now (DAY quote 8, personality.md row 3).
    Lock,
    /// Cannot swim (+0x19C = 5) in a swim animation: the tire step 5 test.
    NoSwim,
    /// Nervous (+0x19C = 4), health 15 or more, no merc within 5 tiles: the ActiveFrame step 3 test. With merc_perks
    /// the trait must be active (perks::alone_active).
    Alone,
}

/// The own-state marks of merc `slot` that are active now, priority order. Each test is the game code's own (shared
/// with ja1logic): bleed = turns.rs bleed step 1, swim = tire step 5, alone = update.rs ActiveFrame step 3 with the
/// NearestMerc EDX 0x63, lock = MoveMercTo step 2 (ai::relentless_lock, on the map `tiles`, 8 bytes per tile).
/// `safe` = World::sector_safe.
pub fn own_marks(soldiers: &[u8], tiles: &[u8], safe: bool, slot: usize) -> Vec<Own> {
    let mut v = Vec::new();
    let Some(s) = soldiers.get(slot * REC..(slot + 1) * REC) else { return v };
    let (wounds, mark) = (s[0x185] as i8, s[0x186] as i8);
    if ja1logic::ai::bleed_runs(wounds, mark, s[0x1B9]) {
        v.push(if mark == 1 { Own::BleedHeavy } else { Own::Bleed });
    }
    let tile5 = |t: i32| if (0..3136).contains(&t) { tiles.get(t as usize * 8 + 5).copied().unwrap_or(0) } else { 0 };
    let hp_of = |o: usize| soldiers.get(o * REC + 0x183).map_or(0, |&h| h as i8 as i32);
    let tile_of = |o: usize| soldiers.get(o * REC + 0x114..o * REC + 0x116).map_or(-1, |b| i16::from_le_bytes([b[0], b[1]]) as i32);
    if ja1logic::ai::relentless_lock_now(s, slot, tile5, hp_of, tile_of, ja1logic::ai::tile_distance) {
        v.push(Own::Lock);
    }
    if ja1logic::ai::swim_tired(s[0x19C], ja1logic::ai::rec_anim(s)) {
        v.push(Own::NoSwim);
    }
    // Mod merc_perks (Insert #17212): the mark = the trait is active, the same test as his + AP.
    let alone = || if ja1logic::perks::merc_perks_on() {
        ja1logic::perks::alone_active(soldiers, slot, safe)
    } else {
        ja1logic::ai::nearest_merc_now(soldiers, slot, 0x63) > 5
    };
    if s[0x19C] == 4 && s[0x183] as i8 >= 15 && alone() {
        v.push(Own::Alone);
    }
    v
}

/// The icon and colour of an own-state mark.
fn own_icon(m: Own) -> (&'static [&'static [u8]], u8) {
    match m {
        Own::BleedHeavy => (&DROP, SPOT_RED),
        Own::Bleed => (&DROP1, SPOT_RED),
        Own::Lock => (&LOCK, MARK_ORANGE),
        Own::NoSwim => (&SWIM, MARK_BLUE),
        Own::Alone => (&ALONE, MARK_WHITE),
    }
}

/// Insert #14238 item 9: the 9 x 9 socket of a mark (build2.py `socket()`, recessed): top and left edge 2 (top row
/// x 1, 2, 7 = 84), bottom and right edge 42 (bottom-left and top-right corner 2), fill 84, the icon centred in the
/// 7 x 7 fill. Colours = PANELS.PCC element 4 (the bar frame).
pub fn socket(icon: &[&[u8]], col: u8) -> [[u8; 9]; 9] {
    let mut g = [[84u8; 9]; 9];
    for i in 0..9 {
        g[0][i] = if matches!(i, 1 | 2 | 7) { 84 } else { 2 };
        g[i][0] = 2;
        g[8][i] = if i > 0 { 42 } else { 2 };
        g[i][8] = if i > 0 { 42 } else { 2 };
    }
    let (w, h) = (icon[0].len(), icon.len());
    let (ox, oy) = (1 + (7 - w) / 2, 1 + (7 - h) / 2);
    for (y, row) in icon.iter().enumerate() {
        for (x, &c) in row.iter().enumerate() {
            match c {
                b'1' => g[oy + y][ox + x] = col,
                b'2' => g[oy + y][ox + x] = SPOT_PUPIL,
                _ => {}
            }
        }
    }
    g
}

fn put_socket(p: &mut Painter, x0: i32, y0: i32, g: &[[u8; 9]; 9]) {
    for (y, row) in g.iter().enumerate() {
        for (x, &c) in row.iter().enumerate() {
            p.put(x0 + x as i32, y0 + y as i32, c);
        }
    }
}

/// #79 Insert #14203 item 7: the place of the marks (0 = A corners, 1 = B row beside the face, 2 = C card only) and
/// show / hide (ja1.cfg marks_place / marks_shown through their variables). Insert #14531 item 7: live options (the H
/// card MODS page and keys B / Shift+B change them).
pub fn marks_place() -> u8 {
    crate::config::val(crate::config::MARKS_PLACE)
}

pub fn marks_shown() -> bool {
    crate::config::on(crate::config::MARKS_SHOWN)
}

/// Key B (`shift` false): the next place A -> B -> C -> A; Shift+B: show / hide (the place stays). The choice goes to
/// ja1.cfg (it stays after a restart). 1.13b reads neither key on the tactical screen (#79 c14249). The script line.
pub fn marks_key(shift: bool) -> String {
    let (place, shown) = if shift { (marks_place(), !marks_shown()) } else { ((marks_place() + 1) % 3, marks_shown()) };
    let (pv, sv) = (["a", "b", "c"][place as usize], if shown { "on" } else { "off" });
    let r = if shift { crate::config::live::set("marks_shown", shown) } else { crate::config::live::set_value("marks_place", place) };
    format!("marks place {} shown {}{}", pv, sv, if r.is_err() { " (config not written)" } else { "" })
}

/// #79 one mark of a merc: an enemy-knowledge mark (its colour: red = seen now, amber = seen before, grey = heard)
/// or an own-state mark.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mark {
    Seen(u8),
    Own(Own),
}

/// The icon and colour of a mark.
fn mark_icon(m: Mark) -> (&'static [&'static [u8]], u8) {
    match m {
        Mark::Seen(col) => (if col == SPOT_GREY { &EAR } else { &EYE }, col),
        Mark::Own(o) => own_icon(o),
    }
}

/// #82 help card MERCS page: every mark this build draws, in the card's order (the enemy marks, then the own-state
/// marks by priority).
pub const ALL_MARKS: [Mark; 8] = [Mark::Seen(SPOT_RED), Mark::Seen(SPOT_AMBER), Mark::Seen(SPOT_GREY),
    Mark::Own(Own::BleedHeavy), Mark::Own(Own::Bleed), Mark::Own(Own::Lock), Mark::Own(Own::NoSwim), Mark::Own(Own::Alone)];

/// One mark's socket (9 x 9) at (x, y), as on a face.
pub fn draw_mark(p: &mut Painter, x: i32, y: i32, m: Mark) {
    let (shape, col) = mark_icon(m);
    put_socket(p, x, y, &socket(shape, col));
}

/// The card word of a mark (Insert #14203 / #14238 item 10).
pub fn mark_word(m: Mark) -> &'static str {
    match m {
        Mark::Seen(SPOT_RED) => "SEEN NOW",
        Mark::Seen(SPOT_AMBER) => "SEEN BEFORE",
        Mark::Seen(_) => "HEARD",
        Mark::Own(Own::BleedHeavy) => "BLEEDING HEAVY",
        Mark::Own(Own::Bleed) => "BLEEDING",
        Mark::Own(Own::Lock) => "LOCKED ON TARGET",
        Mark::Own(Own::NoSwim) => "CAN'T SWIM",
        Mark::Own(Own::Alone) => "ALONE",
    }
}

/// Every active mark of merc `slot` (the enemy mark first, then the own-state marks by priority); none for a merc
/// out of the current sector or out of play.
pub fn slot_marks(soldiers: &[u8], knowledge: &[u8], tiles: &[u8], safe: bool, slot: usize) -> Vec<Mark> {
    let Some(s) = soldiers.get(slot * REC..(slot + 1) * REC) else { return Vec::new() };
    if slot >= 8 || s[0x182] == 0 || s[0x138] == 0 {
        return Vec::new();
    }
    let seen = spotted_mark(spotted_level(soldiers, knowledge, slot)).map(Mark::Seen);
    seen.into_iter().chain(own_marks(soldiers, tiles, safe, slot).into_iter().map(Mark::Own)).collect()
}

/// One mark socket on the screen: merc `slot`, top-left corner (x, y), the mark.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MarkSocket {
    pub slot: usize,
    pub x: i32,
    pub y: i32,
    pub mark: Mark,
}

/// #79 the sockets on the screen (Insert #14203 + #14238). Place A: the top-right corner of the face picture
/// (31 x 28) gets the enemy mark, the top-left corner the first own-state mark (Insert #14397 todo 3.1, the maintainer's go on
/// #79 c14529: the bottom-right corner hid the AP number). Place B: every mark in a row
/// beside the face over the view (the enemy mark first), 10 pixels apart: the left column grows right from x 50, the
/// right column grows left from x 261 (2 pixels from the panel on both sides; SPEC GAP: #79 c14202 says "from x 263"
/// for the right column). Place C (card only), Shift+B hidden and a switch view up: none.
pub fn mark_sockets(soldiers: &[u8], knowledge: &[u8], tiles: &[u8], safe: bool) -> Vec<MarkSocket> {
    let mut v = Vec::new();
    let place = marks_place();
    if !marks_shown() || place == 2 {
        return v;
    }
    // Insert #14397 todo 3.2 (the maintainer: "mark icons should disappear when right clicking on merc icon"): sockets show on the
    // plain tactical screen only, so none while any slot shows the switch view (view byte +0x17F not 0).
    if (0..8usize).any(|j| soldiers.len() >= (j + 1) * REC && soldiers[j * REC + 0x17F] != 0) {
        return v;
    }
    for slot in 0..8usize {
        if soldiers.len() < (slot + 1) * REC {
            break;
        }
        let marks = slot_marks(soldiers, knowledge, tiles, safe, slot);
        if marks.is_empty() {
            continue;
        }
        let s = &soldiers[slot * REC..(slot + 1) * REC];
        let (bx, by) = (if slot < 4 { 0 } else { 272 }, 14 + 42 * (slot as i32 % 4));
        let side = slot_side(s[0x180]);
        let (fx, fy) = (bx + side[0].0, by + side[0].1);
        if place == 1 {
            for (i, &mark) in marks.iter().enumerate() {
                let x = if slot < 4 { 50 + 10 * i as i32 } else { 261 - 10 * i as i32 };
                v.push(MarkSocket { slot, x, y: fy, mark });
            }
            continue;
        }
        if let Some(&mark) = marks.iter().find(|m| matches!(m, Mark::Seen(_))) {
            v.push(MarkSocket { slot, x: fx + 31 - 9, y: fy, mark });
        }
        if let Some(&mark) = marks.iter().find(|m| matches!(m, Mark::Own(_))) {
            v.push(MarkSocket { slot, x: fx, y: fy, mark });
        }
    }
    v
}

/// The socket under screen pixel (x, y), if any.
pub fn mark_socket_at(sockets: &[MarkSocket], x: i32, y: i32) -> Option<MarkSocket> {
    sockets.iter().copied().find(|m| (m.x..m.x + 9).contains(&x) && (m.y..m.y + 9).contains(&y))
}

/// The long hover of the marks: the mod is on, and the faces show (not in the full-screen view, On Screen 2).
pub fn mark_hover_runs(eye: bool, onscreen: u8) -> bool {
    eye && onscreen < 2
}

/// The long-hover target under screen pixel (x, y) (Insert #14410 todo 3). Place A: the socket on the face. Place B:
/// the row over the view is display only (the mouse goes to the map); the merc's face picture (31 x 28) is the target
/// and gives that merc's first row socket (its card and frame).
pub fn mark_hover_at(sockets: &[MarkSocket], soldiers: &[u8], x: i32, y: i32) -> Option<MarkSocket> {
    if marks_place() != 1 {
        return mark_socket_at(sockets, x, y);
    }
    sockets.iter().copied().find(|m| {
        let s = &soldiers[m.slot * REC..(m.slot + 1) * REC];
        let (bx, by) = (if m.slot < 4 { 0 } else { 272 }, 14 + 42 * (m.slot as i32 % 4));
        let side = slot_side(s[0x180]);
        let (fx, fy) = (bx + side[0].0, by + side[0].1);
        (fx..fx + 31).contains(&x) && (fy..fy + 28).contains(&y)
    })
}

/// #79 the marks on the faces (and over "cont"): every socket of `mark_sockets`. Nothing with the mod off.
pub fn draw_spotted(p: &mut Painter, soldiers: &[u8], knowledge: &[u8], tiles: &[u8], safe: bool) {
    for m in mark_sockets(soldiers, knowledge, tiles, safe) {
        let (shape, col) = mark_icon(m.mark);
        put_socket(p, m.x, m.y, &socket(shape, col));
    }
}

/// Insert #14238 item 10: real time on one socket before the card opens.
pub const MARK_CARD_MS: u128 = 500;
/// The card's colours: the name (yellow), the words (tan), the glyph shadow; the hover frame (panel.md step 9).
const CARD_YELLOW: u8 = 237;
const CARD_TAN: u8 = 41;
const CARD_SHADOW: u8 = 8;
const CARD_HOVER: u8 = 0x27;

/// The card rectangle (x, y, w, h) of merc `slot` with `rows` marks whose longest word has `longest` letters: at the
/// stat card's place (slot x + 48 left column, slot x - width right column, top = slot top; raised to stay on the
/// screen). Width 20 + 4 x longest, height 16 + 11 x rows.
pub fn mark_card_rect(slot: usize, rows: usize, longest: usize) -> (i32, i32, i32, i32) {
    let (w, h) = (20 + 4 * longest as i32, 16 + 11 * rows as i32);
    let (ox, oy) = slot_origin(slot as u8);
    let x = if slot < 4 { ox + 48 } else { ox - w };
    (x, oy.min(PH - h), w, h)
}

/// The card rectangle of merc `slot` now (`mark_card_rect` of its marks), or None when it has no mark (no card).
pub fn mark_card_box(soldiers: &[u8], knowledge: &[u8], tiles: &[u8], safe: bool, slot: usize) -> Option<(i32, i32, i32, i32)> {
    let marks = slot_marks(soldiers, knowledge, tiles, safe, slot);
    let longest = marks.iter().map(|&k| mark_word(k).len()).max()?;
    Some(mark_card_rect(slot, marks.len(), longest))
}

/// POPINV's frame is 3 px (top / left: light, dark, texture; bottom / right: dark, light, rim). Insert #14372 (#79
/// c14367 option B): the card frame is a 9-slice of it. The POPINV pixel (x, y) of card pixel (xx, yy) of a w x h
/// card, or None inside: the 4 corners = POPINV's 3 x 3 corners as they are; top edge = column 10 rows 0..2, bottom
/// = column 60 rows 39..41, left = row 25 columns 0..2, right = row 25 columns 97..99. An edge never covers a corner.
pub(crate) fn frame9(xx: i32, yy: i32, w: i32, h: i32) -> Option<(i32, i32)> {
    const E: i32 = 3;
    let fx = if xx < E { Some(xx) } else if xx >= w - E { Some(POP_W - (w - xx)) } else { None };
    let fy = if yy < E { Some(yy) } else if yy >= h - E { Some(POP_H - (h - yy)) } else { None };
    match (fx, fy) {
        (Some(x), Some(y)) => Some((x, y)),
        (None, Some(y)) => Some((if yy < E { 10 } else { 60 }, y)),
        (Some(x), None) => Some((x, 25)),
        (None, None) => None,
    }
}

/// POPINV leather over (x0, y0, w, h): 16 x 16 blocks from the card's blank areas (x 33..48 / 77..96, rows 2..38),
/// a fixed choice per block (no random numbers), framed by `frame9`.
pub(crate) fn leather(p: &mut Painter, x0: i32, y0: i32, w: i32, h: i32) {
    const B: i32 = 16;
    for yy in 0..h {
        for xx in 0..w {
            let (bi, bj) = (xx / B, yy / B);
            let sx = if (bi + bj) % 2 == 0 { 33 } else { 77 + (bi * 3 + bj) % 5 };
            let sy = 2 + (bi * 7 + bj * 11) % 22;
            let (i, j) = (xx % B, yy % B);
            let i = if (bi + 2 * bj) % 3 == 0 { B - 1 - i } else { i };
            let j = if (2 * bi + bj) % 2 == 1 { B - 1 - j } else { j };
            let v = match frame9(xx, yy, w, h) {
                Some((fx, fy)) => p.d.popinv[(fy * POP_W + fx) as usize],
                None => p.d.popinv[((sy + j) * POP_W + sx + i) as usize],
            };
            p.put(x0 + xx, y0 + yy, v);
        }
    }
}

/// The merc's name as the card shows it (+0x16E nickname, first byte +0x20 as slot_name; upper case).
pub(crate) fn card_name(s: &[u8]) -> Vec<u8> {
    let mut name: Vec<u8> = s[0x16E..].iter().copied().take_while(|&b| b != 0).collect();
    if let Some(b) = name.first_mut() {
        *b = b.wrapping_add(0x20);
    }
    name.iter().map(|b| b.to_ascii_uppercase()).collect()
}

/// Insert #14238 item 10: the long-hover card of socket `m` over the drawn frame: the hover frame (colour 0x27, 1 px
/// round the socket), then the card (POPINV leather): row 1 the merc name (font 0, yellow), then one 11 px row per
/// active mark (socket at x + 4, word at x + 16, font 0, tan, shadow 8). The caller draws it on the frame copy only, so
/// the screen under it comes back when it closes.
pub fn draw_mark_card(p: &mut Painter, soldiers: &[u8], knowledge: &[u8], tiles: &[u8], safe: bool, m: &MarkSocket) {
    let marks = slot_marks(soldiers, knowledge, tiles, safe, m.slot);
    if marks.is_empty() {
        return;
    }
    for i in -1..10 {
        p.put(m.x + i, m.y - 1, CARD_HOVER);
        p.put(m.x + i, m.y + 9, CARD_HOVER);
        p.put(m.x - 1, m.y + i, CARD_HOVER);
        p.put(m.x + 9, m.y + i, CARD_HOVER);
    }
    let (x, y, w, h) = mark_card_box(soldiers, knowledge, tiles, safe, m.slot).unwrap_or_default();
    leather(p, x, y, w, h);
    let name = card_name(&soldiers[m.slot * REC..(m.slot + 1) * REC]);
    p.text(&name, x + 5, y + 5, false, CARD_YELLOW, CARD_SHADOW, 0);
    for (i, &k) in marks.iter().enumerate() {
        let ry = y + 14 + 11 * i as i32;
        let (shape, col) = mark_icon(k);
        put_socket(p, x + 4, ry, &socket(shape, col));
        p.text(mark_word(k).as_bytes(), x + 16, ry + 2, false, CARD_TAN, CARD_SHADOW, 0);
    }
}

/// The centre of `draw_cont`'s "cont" (None for no slot): face corner of the slot's side + (15, 12).
pub fn cont_at(slot: u8, soldiers: &[u8]) -> Option<(i32, i32)> {
    let slot = slot as usize;
    if slot >= 8 || soldiers.len() < (slot + 1) * REC {
        return None;
    }
    let (bx, by) = (if slot < 4 { 0 } else { 272 }, 14 + 42 * (slot as i32 % 4));
    let side = slot_side(soldiers[slot * REC + 0x180]);
    Some((bx + side[0].0 + 15, by + side[0].1 + 12))
}

pub fn draw_slot(p: &mut Painter, env: &SlotEnv, soldiers: &mut [u8]) {
    if env.opt_onscreen >= 2 || env.slot > 7 {
        return;
    }
    let slot = env.slot as usize;
    // SPEC GAP: "the merc in the slot" is taken as soldier record number `slot` (records 0..7 are the mercs).
    let s = &mut soldiers[slot * REC..(slot + 1) * REC];
    let (bx, by) = (if slot < 4 { 0 } else { 272 }, 14 + 42 * (slot as i32 % 4));
    let sel = env.slot == env.selected;
    let k = if sel { 7 } else { 0 };
    // SPEC GAP: a column byte +0x180 other than 0/1 is not described; any non-zero value is taken as right.
    let side = slot_side(s[0x180]);
    let (fx, fy) = (bx + side[0].0, by + side[0].1);
    let (hx, hy) = (bx + side[2].0, by + side[2].1);
    let in_cur = s[0x182] != 0;
    let in_play = s[0x138] != 0;

    // 1.
    p.element(k, bx, by, None);
    p.element(k + 4, hx, hy, None);
    // 2. Name.
    slot_name(p, s, bx, by, sel);
    // 3. Bars (DrawEnergyBar? 0x32610).
    if in_cur {
        health_bar(p, s, hx, hy, if sel { 3 } else { 0 });
        let kh = if sel { 3 } else { 0 };
        if in_play {
            energy_shape(p, s, bx, by, kh);
            let v = s8(s, 0x1A5).min(25);
            bar_shape(p, v, 90 + kh, 85, 84, bx + side[4].0, by + side[4].1);
        }
    }
    // 4.
    let speaker = env.speaker == env.slot;
    if s[0x194] == 0 || !speaker {
        portrait(p, env, s, fx, fy, bx, by);
    }
    // 5. Shade (ShadeSlot? 0x552F8).
    if s[0x194] != 0 || s[0x1BB] != 0 {
        let old = p.table0[0x1B];
        p.table0[0x1B] = 0x70;
        for (dx, dy) in [(0, 0), (24, 0), (0, 20), (24, 20)] {
            p.remapped0(104, bx + dx, by + dy);
        }
        p.table0[0x1B] = old;
        if speaker {
            portrait(p, env, s, fx, fy, bx, by);
        }
    }
}

/// Health, health max and wounds as the 25-row health bars draw them (panel + assignment). Insert #15349 part 3:
/// Reuban's joke top lets health max go above 100 (up to 127), and the bars' formulas then draw past their box. Above
/// 100 the three values shrink to the scale of 100 (round down), so the bar fills its box at full health; the
/// numbers on the card stay real. Only with joke_traits on (the one way above 100); else the values as they are, so a
/// record above 100 draws as retail does (the assignment / ledger diff tests feed such records).
pub(crate) fn bar_health(hp: i32, hp_max: i32, wounds: i32) -> (i32, i32, i32) {
    if hp_max > 100 && ja1logic::perks::joke_traits_on() {
        (hp * 100 / hp_max, 100, wounds * 100 / hp_max)
    } else {
        (hp, hp_max, wounds)
    }
}

fn health_bar(p: &mut Painter, s: &[u8], hx: i32, hy: i32, kh: usize) {
    let (x, mut y) = (hx + 1, hy + 1);
    let (hp, hp_max, wounds) = bar_health(s8(s, 0x183), s8(s, 0x184), s8(s, 0x185));
    let gap = (100 - hp_max) / 4;
    let mut nh = if hp == 0 { 0 } else { (hp - 1) / 4 + 1 };
    let nw = if wounds == 0 { 0 } else { (wounds - 1) / 4 + 1 };
    if (100 - hp_max) % 4 < (100 - (hp_max - hp)) % 4 && nh > 1 {
        nh -= 1;
    }
    let rest = 25 - gap - nh - nw;
    if gap > 0 {
        p.element(88 + kh, x, y, Some(gap));
    }
    y += gap;
    if nw > 0 {
        p.bar_rows(87, x, y, nw);
    }
    y += nw;
    if rest > 0 {
        p.bar_rows(86, x, y, rest);
    }
    y += rest;
    if nh > 0 {
        p.element(81, x, y, None);
        p.bar_rows(80, x, y + 1, nh - 1);
    }
}

/// The energy bar of record `s` at slot origin (bx, by); `kh` = 3 for the selected slot (element 0x59 + kh).
fn energy_shape(p: &mut Painter, s: &[u8], bx: i32, by: i32, kh: usize) {
    let side = slot_side(s[0x180]);
    let energy = s8(s, 0x18A);
    let mut v = energy / 4;
    if v == 0 && energy > 0 {
        v = 1;
    }
    bar_shape(p, v, 89 + kh, 83, 82, bx + side[3].0, by + side[3].1);
}

/// DrawEnergyBar? 0x32610 without its copy: the energy bar of record `s` into the panel buffer when its strip slot
/// +0x17A is below 8 and it is in play (+0x138); the selected slot (0x284F11) takes the bright empty element. Returns
/// the strip slot drawn.
pub fn energy_bar(p: &mut Painter, s: &[u8], selected: u8) -> Option<u8> {
    let k = s[0x17A];
    if k >= 8 || s[0x138] == 0 {
        return None;
    }
    let (bx, by) = slot_origin(k);
    energy_shape(p, s, bx, by, if k == selected { 3 } else { 0 });
    Some(k)
}

/// CopySlotToScreen 0x33204 (its blit only): the 48 x 42 block of strip slot k from the panel buffer to the screen.
pub fn copy_slot(panel: &[u8], screen: &mut [u8], k: u8) {
    if k >= 8 {
        return;
    }
    let (x, y) = slot_origin(k);
    for r in y as usize..(y + 42) as usize {
        let o = r * PW as usize + x as usize;
        screen[o..o + 48].copy_from_slice(&panel[o..o + 48]);
    }
}

fn bar_shape(p: &mut Painter, v: i32, empty: usize, top: usize, body: usize, x: i32, mut y: i32) {
    let gap = 25 - v;
    if gap > 0 {
        p.element(empty, x, y, Some(gap));
    }
    if v > 0 {
        y += gap;
        p.element(top, x, y, None);
        if v > 1 {
            p.bar_rows(body, x, y + 1, v - 1);
        }
    }
}

/// The inputs of the slot portraits over the full view (TacticalRedraw 0x17759, DrawSlotPortrait? 0x320A0).
pub struct ViewPortraits<'a> {
    pub d: &'a PanelData,
    pub table0: [u8; 256],
    pub table29: &'a [u8; 256],
    pub tileset: &'a Tileset,
    /// 8 x 1024 face buffers.
    pub faces: &'a [u8],
    pub mode: u8,
    pub lit: u8,
    pub combat: u8,
    pub ap_warned: [u8; 8],
}

impl ViewPortraits<'_> {
    /// View modes 2 and 3: for each of the 8 mercs, the lit slot's portrait, then the merc's own when it is dying
    /// (+0x189) or its counter +0x1DC is above 0. They go over the map, before the view texts. `bb` = the back buffer
    /// (pitch 384); `soldiers`: the eye state +0x1AC is written.
    pub fn draw(&mut self, bb: &mut [u8], soldiers: &mut [u8]) {
        if self.mode < 2 || self.faces.len() < 8 * 1024 || soldiers.len() < 8 * REC {
            return;
        }
        // The panel coordinates of a face: back buffer x - 32, y - 14 (mode 2) or y - 28 (mode 3).
        let top = if self.mode == 2 { 14usize } else { 28 };
        let mut buf = vec![0u8; (PW * PH) as usize];
        let rows = |y: usize| ((y + top) * 384 + 32, y * PW as usize);
        let mut any = false;
        for k in 0..8usize {
            let r = &soldiers[k * REC..(k + 1) * REC];
            let own = r[0x189] != 0 || i32::from_le_bytes([r[0x1DC], r[0x1DD], r[0x1DE], r[0x1DF]]) > 0;
            if self.lit >= 0x40 && !own {
                continue;
            }
            if !any {
                any = true;
                for y in 0..PH as usize {
                    let (b, t) = rows(y);
                    if let Some(src) = bb.get(b..b + PW as usize) {
                        buf[t..t + PW as usize].copy_from_slice(src);
                    }
                }
            }
            if self.lit < 8 {
                self.one(&mut buf, soldiers, self.lit as usize);
            }
            if own {
                self.one(&mut buf, soldiers, k);
            }
        }
        if any {
            for y in 0..PH as usize {
                let (b, t) = rows(y);
                if let Some(dst) = bb.get_mut(b..b + PW as usize) {
                    dst.copy_from_slice(&buf[t..t + PW as usize]);
                }
            }
        }
    }

    /// DrawSlotPortrait? 0x320A0 with DL = 0. It lacks the steps of 0x31C98 for the darkening, the assignment text
    /// and the coloured frames: the frame is always white.
    fn one(&mut self, buf: &mut [u8], soldiers: &mut [u8], slot: usize) {
        let s = &mut soldiers[slot * REC..(slot + 1) * REC];
        let (bx, by) = (if slot < 4 { 0 } else { 272 }, 14 + 42 * (slot as i32 % 4));
        let side = slot_side(s[0x180]);
        let (fx, fy) = (bx + side[0].0, by + side[0].1);
        let mut table0 = self.table0;
        let mut p = Painter { d: self.d, buf, table0: &mut table0, table29: self.table29 };
        let face = slot * 1024;
        for r in 1..28 {
            for c in 1..31 {
                p.put(fx + c, fy + r, self.faces[face + r as usize * 32 + c as usize]);
            }
        }
        let (hp, dying, ap) = (s8(s, 0x183), s8(s, 0x189), s8(s, 0x1A5));
        if dying != 0 {
            s[0x1AC] = 0;
        } else if ap == 0 && hp >= 15 {
            s[0x1AC] = 3;
        }
        let e = s8(s, 0x1AC);
        if e < 2 {
            let row = 28 + 2 * e;
            let eye_y = fy + 2 + s[0x1AA] as i32;
            for r in 0..2 {
                for c in 0..28 {
                    let off = face as i64 + (row + r) as i64 * 32 + c as i64;
                    let v = if off >= 0 { self.faces.get(off as usize).copied().unwrap_or(0) } else { 0 };
                    p.put(fx + 2 + c, eye_y + r, v);
                }
            }
        }
        if dying != 0 || hp < 15 {
            if let Some(&c) = DYING_TINT.get(dying as usize).filter(|_| dying >= 0) {
                p.tint(fx + 1, fy + 1, c);
            }
        }
        let icon = s[0x181];
        if icon != 0 {
            if let Some(px) = self.tileset.sprites.get(413 + icon as usize) {
                for q in px {
                    p.put(fx + 3 + q.col, fy + 13 + q.row, q.val);
                }
            }
        }
        if self.combat != 0 && hp >= 15 {
            let (fg, sh) = if ap < s8(s, 0xEF) {
                (0x72, 1)
            } else {
                (if self.ap_warned.get(s[0x17A] as usize).copied().unwrap_or(0) != 0 { 0x16 } else { 0xFF }, 0xFE)
            };
            if fg != 0xFF {
                if ap < 10 {
                    p.fill(fx + 25, fy + 20, 5, 7, 0);
                } else {
                    p.fill(fx + 22, fy + 20, 8, 7, 0);
                }
            }
            p.number2(ap, fx + 22, fy + 21, fg, sh, 0);
        }
        p.frame(fx + 1, fy + 1, fx + 30, fy + 27, 0xFF);
    }
}

/// DrawMercPortraitPanel? 0x31C98.
fn portrait(p: &mut Painter, env: &SlotEnv, s: &mut [u8], fx: i32, fy: i32, bx: i32, by: i32) {
    if env.opt_onscreen > 1 || env.slot > 7 {
        return;
    }
    let slot = env.slot as usize;
    let face = slot * 1024;
    // 1. Face buffer, 31 x 28, all pixels.
    for r in 0..28 {
        for c in 0..31 {
            p.put(fx + c, fy + r, env.faces[face + r as usize * 32 + c as usize]);
        }
    }
    let (hp, dying, ap) = (s8(s, 0x183), s8(s, 0x189), s8(s, 0x1A5));
    let in_cur = s[0x182] != 0;
    let in_play = s[0x138] != 0;
    // 2. Eyes.
    if dying != 0 {
        s[0x1AC] = 0;
    } else if ap == 0 && hp >= 15 {
        s[0x1AC] = 3;
    }
    let e = s8(s, 0x1AC);
    if e < 2 {
        let row = 28 + 2 * e;
        let eye_y = fy + 2 + s[0x1AA] as i32;
        for r in 0..2 {
            for c in 0..28 {
                // SPEC GAP: a negative eye state reads rows above the face buffer; taken from the 8 x 1024 face
                // array at that offset (0 outside it).
                let off = face as i64 + (row + r) as i64 * 32 + c as i64;
                let v = if off >= 0 { env.faces.get(off as usize).copied().unwrap_or(0) } else { 0 };
                p.put(fx + 2 + c, eye_y + r, v);
            }
        }
    }
    // 3. Tint.
    if dying != 0 || hp < 15 {
        // SPEC GAP: a dying state outside 0..3 has no tint colour; no tint is drawn then.
        if let Some(&c) = DYING_TINT.get(dying as usize).filter(|_| dying >= 0) {
            p.tint(fx, fy, c);
        }
    } else if in_cur && !in_play {
        p.tint(fx, fy, 2);
    }
    // 4. Icon.
    let icon = s[0x181];
    if icon != 0 {
        if let Some(px) = env.tileset.sprites.get(413 + icon as usize) {
            for q in px {
                p.put(fx + 2 + q.col, fy + 13 + q.row, q.val);
            }
        }
    }
    // 5. AP number.
    if hp >= 15 && env.combat != 0 && in_play {
        let a = ap;
        let (fg, sh) = if a < s8(s, 0xEF) {
            (0x72, 1)
        } else {
            (if env.ap_warned[slot] != 0 { 0x16 } else { 0xFF }, 0xFE)
        };
        if fg != 0xFF {
            if a < 10 {
                p.fill(fx + 25, fy + 20, 5, 7, 0);
            } else {
                p.fill(fx + 22, fy + 20, 8, 7, 0);
            }
        }
        p.number2(a, fx + 22, fy + 21, fg, sh, 0);
    }
    // 6. Darken.
    let assign = s[0x17E];
    if assign != 0 || ap == 0 {
        p.darken(fx, fy);
    }
    // 7. Assignment text.
    if (1..=7).contains(&assign) {
        p.text(ASSIGN[assign as usize], fx + 16, fy + 12, true, 0x27, 1, 0);
    }
    // 8. Frames.
    slot_frames(p, env, s, fx, fy, bx, by);
    // 9. Hover frame. ClearStripHover? 0x1CB58 (SlotMouse, TacticalKeyHandler): strip hover 0x93448 = 0x40 and
    // RedrawMercSlot 0x331A4(old, 1) at once. The window sets its strip hover from the mouse at every motion (0xFF =
    // none, main.rs) and draws the whole frame each pass, so the old slot's frame goes in the same frame.
    if env.hover == env.slot && hp > 0 {
        let side = slot_side(s[0x180]);
        let (hx, hy) = (bx + side[2].0, by + side[2].1);
        p.frame(hx, hy, hx + 10, hy + 26, 0x27);
    }
}

/// "Drawing one slot" step 8, the frames (also the switch view's last step): DrawSlotFrames? 0x333B8, DrawSlotFrame?
/// 0x335F8, DrawFaceFrame? 0x3341C.
fn slot_frames(p: &mut Painter, env: &SlotEnv, s: &[u8], fx: i32, fy: i32, bx: i32, by: i32) {
    let in_cur = s[0x182] != 0;
    let in_play = s[0x138] != 0;
    if in_cur && in_play {
        if env.speaker == env.slot {
            p.frame(fx + 1, fy + 1, fx + 30, fy + 27, 0xFF);
        } else {
            let anim = u16_at(s, 0x1E8 + 2 * s[0x1F3] as usize);
            let pairs_differ = u16_at(s, 0x114) != u16_at(s, 0x124)
                || u16_at(s, 0x116) != u16_at(s, 0x126)
                || u16_at(s, 0x118) != u16_at(s, 0x128);
            // SPEC GAP: +0x1B9 < 5 compared as an unsigned byte (its type is u8).
            let at_waypoint = !(s[0x1B9] < 5 && anim >= 4 && pairs_differ);
            if (!at_waypoint || (u16_at(s, 0x120) as i16 as i32) < 0xC41) && env.opt_onscreen < 2 {
                let colour = if s[0x1A8] == 0 { 0xA2 } else { 0x16 };
                if s[0x17F] == 0 {
                    p.frame(fx + 1, fy + 1, fx + 30, fy + 27, colour);
                } else {
                    p.frame(bx + 1, by + 1, bx + 46, by + 40, colour);
                }
            }
        }
    }
}

/// "Drawing one slot" step 2, the name (also drawn by the switch view): DrawMercName? 0x32DB8, NameColours? 0x35830.
fn slot_name(p: &mut Painter, s: &[u8], bx: i32, by: i32, sel: bool) {
    // SPEC GAP: the nickname is taken as a C string from +0x16E up to its NUL (at most to the record's end).
    let mut name: Vec<u8> = s[0x16E..].iter().copied().take_while(|&b| b != 0).collect();
    if let Some(b) = name.first_mut() {
        *b = b.wrapping_add(0x20);
        if *b == 0 {
            name.clear();
        }
    }
    let (fg, sh) = if sel { (0x16, 0x15) } else { (0x0E, 0xFE) };
    p.text(&name, bx + 3, by + 32, false, fg, sh, 1);
}

/// The slot origin (X, Y) of slot k.
pub fn slot_origin(k: u8) -> (i32, i32) {
    (if k < 4 { 0 } else { 272 }, 14 + 42 * (k as i32 % 4))
}

/// The three switch labels of the switch view (panel.md "The switch view").
const SWITCH_LABELS: [&[u8]; 3] = [b"max aim", b"rsv pts", b"mute"];

/// panel.md "The switch view", drawing: the slot of merc `env.slot` with its three switches.
pub fn draw_switch_view(p: &mut Painter, env: &SlotEnv, soldiers: &[u8]) {
    if env.opt_onscreen >= 2 || env.slot > 7 {
        return;
    }
    let slot = env.slot as usize;
    let s = &soldiers[slot * REC..(slot + 1) * REC];
    let (bx, by) = slot_origin(env.slot);
    let sel = env.slot == env.selected;
    p.element(if sel { 7 } else { 0 }, bx, by, None);
    // The label colours: the original's 0x35858 looks +0x17A (selected slot 0x284F11) and gives 0x1E,0x15 or 0x0D,0x07.
    let (fg, sh) = if sel { (0x1E, 0x15) } else { (0x0D, 0x07) };
    for (i, label) in SWITCH_LABELS.iter().enumerate() {
        let y = by + 5 + 9 * i as i32;
        p.text(label, bx + 3, y, false, fg, sh, 0);
        switch_face(p, env.slot, env.selected, i, s[0x16A + i] != 0, false);
    }
    slot_name(p, s, bx, by, sel);
    let side = slot_side(s[0x180]);
    slot_frames(p, env, s, bx + side[0].0, by + side[0].1, bx, by);
}

/// Switch i's face: on / off, pressed or not (panel.md "The switch view").
pub fn switch_face(p: &mut Painter, slot: u8, selected: u8, i: usize, on: bool, pressed: bool) {
    let (bx, by) = slot_origin(slot);
    let base = match (pressed, on) {
        (false, false) => 0x45,
        (false, true) => 0x48,
        (true, false) => 0x46,
        (true, true) => 0x47,
    };
    let e = base + if slot == selected { 4 } else { 0 };
    p.element(e, bx + 0x23, by + 5 + 9 * i as i32 - 1, None);
}

/// The view byte stored at +0x17F, as SetSlotView 0x332E4 keeps it: the value the slot mouse wrote (+1 per right
/// click, 0x11714) when it is 0 or 1; a larger value is the close, 0 (panel.md "The switch view").
pub fn set_slot_view(view: u8) -> u8 {
    if view > 1 { 0 } else { view }
}

/// The three frame elements SetSlotView 0x332E4 draws for view byte `view`: the open frames 1..3 for 1, else the
/// close frames 3..1; and the draw after them: true = the switch view, false = the slot again.
pub fn slot_view_frames(view: u8) -> ([u8; 3], bool) {
    if set_slot_view(view) == 1 { ([1, 2, 3], true) } else { ([3, 2, 1], false) }
}

/// Each frame of the open / close animation stays this long (BusyWait? 0x67250 in SetSlotView 0x332E4).
pub const SLOT_VIEW_MS: u32 = 20;

/// The frame element of the animation for view byte `view`, `ms` after its start; None = the frames are over.
pub fn slot_view_frame(view: u8, ms: u128) -> Option<u8> {
    slot_view_frames(view).0.get(ms as usize / SLOT_VIEW_MS as usize).copied()
}

/// SetSlotView 0x332E4 runs its animation only with g_redrawOff (`opt_onscreen`) < 2.
pub fn slot_view_runs(redraw_off: u8) -> bool {
    redraw_off < 2
}

/// One step of the animation in order (the callees of SetSlotView 0x332E4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotViewCall {
    /// the slot background with this frame element
    Back(u8),
    /// the slot to the screen
    Copy,
    /// a wait of this many ms
    Wait(u32),
    /// the slot again
    Slot,
    /// the switch view
    Switch,
}

/// What SetSlotView 0x332E4 does for view byte `view`: the byte it keeps at +0x17F and the steps.
pub fn slot_view_calls(view: u8, redraw_off: u8) -> (u8, Vec<SlotViewCall>) {
    if !slot_view_runs(redraw_off) {
        return (view, Vec::new());
    }
    let mut calls = Vec::new();
    let mut ms = 0;
    while let Some(f) = slot_view_frame(view, ms) {
        calls.extend([SlotViewCall::Back(f), SlotViewCall::Copy, SlotViewCall::Wait(SLOT_VIEW_MS)]);
        ms += SLOT_VIEW_MS as u128;
    }
    calls.push(if slot_view_frames(view).1 { SlotViewCall::Switch } else { SlotViewCall::Slot });
    calls.push(SlotViewCall::Copy);
    (set_slot_view(view), calls)
}

/// One frame of the open / close animation: slot background element e (+7 for the selected slot).
pub fn switch_frame(p: &mut Painter, slot: u8, selected: u8, e: usize) {
    let (bx, by) = slot_origin(slot);
    p.element(e + if slot == selected { 7 } else { 0 }, bx, by, None);
}

/// The switch under screen pixel (x, y) in slot k's switch view: 8 x 5 at (X + 0x23, Y + 5 + 9 i) (inclusive
/// rectangle (X + 0x23, Y + 5 + 9 i) .. (X + 0x2B, Y + 10 + 9 i)).
pub fn switch_at(k: u8, x: i32, y: i32) -> Option<usize> {
    let (bx, by) = slot_origin(k);
    (0..3).find(|&i| {
        let y0 = by + 5 + 9 * i as i32;
        (bx + 0x23..=bx + 0x2B).contains(&x) && (y0..=y0 + 5).contains(&y)
    })
}

/// Table 29 as the panel uses it.
pub fn table29(c: &Common) -> &[u8; 256] {
    &c.remap[29]
}

/// Number n of the stat popup: (record offset, signed, dx, dy, colour).
const POPUP: [(usize, bool, i32, i32, u8); 10] = [
    (0x112, false, 77, 32, 237),
    (0x183, true, 28, 32, 237),
    (0x18B, true, 28, 4, 237),
    (0x18C, true, 28, 11, 41),
    (0x18D, true, 28, 18, 237),
    (0x18E, true, 28, 25, 41),
    (0x18F, true, 72, 4, 237),
    (0x190, true, 72, 11, 41),
    (0x191, true, 72, 18, 237),
    (0x192, true, 72, 25, 41),
];

/// "Stat popup" steps 1 and 2: the picture and the 10 numbers of record `k` go into the panel buffer at (173, 18).
pub fn draw_popup(p: &mut Painter, soldiers: &[u8], k: usize) {
    let r = &soldiers[k * REC..(k + 1) * REC];
    for y in 0..POP_H {
        for x in 0..POP_W {
            p.put(POP_X + x, POP_Y + y, p.d.popinv[(y * POP_W + x) as usize]);
        }
    }
    for n in 0..POPUP.len() {
        popup_number(p, r, n);
    }
}

/// Number n of the stat popup of record `r` (shadow pass, then colour pass) at the picture corner (173, 18).
pub fn popup_number(p: &mut Painter, r: &[u8], n: usize) {
    let (o, signed, dx, dy, colour) = POPUP[n];
    let v = if signed { r[o] as i8 as i32 } else { u16_at(r, o) as i32 };
    let mut s = v.to_string().into_bytes();
    while s.len() < 4 {
        s.insert(0, b'^');
    }
    let (x, y) = (POP_X + dx, POP_Y + dy);
    p.text(&s, x + 1, y + 1, false, 7, 0, 0);
    p.text(&s, x, y, false, colour, 0, 0);
}

/// Step 3: the 100 x 42 block at (173, 18) of `panel` goes to `screen` next to the slot origin (sx, sy) of slot k.
pub fn popup_to_screen(panel: &[u8], screen: &mut [u8], k: usize, sx: i32, sy: i32) {
    let (x0, _) = popup_corner(k, sx, sy, 0);
    for y in 0..POP_H {
        for x in 0..POP_W {
            let off = ((sy + y) * PW + x0 + x) as i64;
            if off >= 0 && (off as usize) < screen.len() && (x0 + x) >= 0 && (x0 + x) < PW {
                screen[off as usize] = panel[((POP_Y + y) * PW + POP_X + x) as usize];
            }
        }
    }
}

// ---- #73 mod `stat_tips` (Insert #13869 todo 2; port mod, not in the original, default off) ----
/// Rows the quick card grows by for n text rows (#73 mock: 4 rows = 31 picture rows of the card's own texture).
pub fn stat_ext(n: usize) -> i32 {
    7 * n as i32 + 3
}

/// #79 place C (Insert #14397 todo 3.3, the maintainer: "a different font color"): the mark words on the stat card in the
/// yellow of a selected merc's strip name (slot_name fg 0x16), a colour no stat row uses.
pub const MARK_WORD: u8 = 0x16;

/// Red of the #73 mock (tactical palette 194): a stat lost for good today and its cause row.
pub const STAT_RED: u8 = 194;
/// Insert #15420: the trait name colours on the tactical palette (Good, Mixed, Bad); a Joke name takes JOKE_ROW, a
/// row colour that stat_text draws as ja1logic::perks::JOKE_INK_TAC per letter.
pub const TRAIT_INK_TAC: [u8; 3] = [CARD_YELLOW, 231, 94];
pub const JOKE_ROW: u8 = 0xFF;

/// Insert #15420: the colour of a shown trait label (any case, rank number and ':' allowed) on the tactical palette;
/// `old` = the colour for a label that is no trait name (the discover "?").
pub fn trait_ink_tac(label: &str, old: u8) -> u8 {
    use ja1logic::perks::TraitKind::*;
    match ja1logic::perks::trait_kind_label(label) {
        Some(Good) => TRAIT_INK_TAC[0],
        Some(Mixed) => TRAIT_INK_TAC[1],
        Some(Bad) => TRAIT_INK_TAC[2],
        Some(Joke) => JOKE_ROW,
        None => old,
    }
}
/// #76 Insert #14330: blue = a stat above its base from a perk today (tactical palette 160 = (81, 195, 251): the
/// light blue that reads on the card leather next to red 194 and the yellow 237 numbers).
pub const STAT_BLUE: u8 = 160;

/// The text rows of the card extension from the `ja1_stat_penalty` numbers `pen` (out[0..6]) and the stats lost
/// today `lost` (agility, dexterity, wisdom points): (label, value, value colour). AP per turn in the card's yellow
/// (237); one red cause row per lost stat (leg = agility, arm = dexterity, head = wisdom: HitLocationDamage's parts
/// and the game's own "critical ... injury, losing" message); the cut rows in the second number colour (41); a cut
/// row with no cut says NONE.
pub fn stat_rows(pen: &[i32; 7], lost: &[i32; 3]) -> Vec<(&'static str, String, u8)> {
    // Insert #13903: a chance cut shows as a share of the chance before it (the game applies it so), not as points:
    // wound cut / c1, energy cut / (c1 - wound cut). Round half up; a cut that rounds to 0 shows 1.
    let cut = |ap: i32, hit: i32, of: i32| {
        let mut v = Vec::new();
        if ap != 0 {
            v.push(format!("AP-{}", ap));
        }
        if let Some(n) = hit_share(hit, of) {
            v.push(format!("HIT{}{}%", if hit < 0 { '+' } else { '-' }, n));
        }
        if v.is_empty() { "NONE".to_string() } else { v.join(" ") }
    };
    let mut r = vec![("AP/TURN:", format!("{} OF {}", pen[0], pen[1]), 237)];
    for (i, (label, stat)) in [("LEG HIT:", "AGILITY"), ("ARM HIT:", "DEXTERITY"), ("HEAD HIT:", "WISDOM")].iter().enumerate().rev() {
        if lost[i] > 0 {
            r.push((*label, format!("{} -{}", stat, lost[i]), STAT_RED));
        }
    }
    r.push(("WOUNDS :", cut(pen[2], pen[4], pen[6]), 41));
    r.push(("BREATH :", cut(pen[3], pen[5], pen[6] - pen[4]), 41));
    r
}

/// The percent of chance cut `hit` of chance `of`: round(100 x |hit| / of), half up, at least 1; None = no cut or
/// no chance to cut (of <= 0). A negative cut (the chance grows: odd stat bytes) shows its size with a `+`.
pub fn hit_share(hit: i32, of: i32) -> Option<i32> {
    if hit == 0 || of <= 0 {
        return None;
    }
    let a = hit.unsigned_abs() as i64;
    Some(((200 * a + of as i64) / (2 * of as i64)).max(1) as i32)
}

/// The (WOUNDS, TIRED) HIT shares of `ja1_stat_penalty` numbers `pen` as the card shows them (0 = no HIT part).
pub fn hit_shares(pen: &[i32; 7]) -> (i32, i32) {
    (hit_share(pen[4], pen[6]).unwrap_or(0), hit_share(pen[5], pen[6] - pen[4]).unwrap_or(0))
}

/// The card's top-left corner on the screen for slot k with slot origin (sx, sy): the original's place, raised
/// so a card grown by `ext` rows (42 + ext rows) stays on the 200-row screen.
pub fn popup_corner(k: usize, sx: i32, sy: i32, ext: i32) -> (i32, i32) {
    let x0 = if k < 4 { sx + 48 } else { sx - 100 };
    (x0, sy.min(PH - POP_H - ext))
}

/// Stat number n of the card (POPUP index) again in `colour` (the #73 red of a stat lost today): the same two
/// passes as popup_number, so only the glyph pixels change colour.
pub fn popup_number_in(p: &mut Painter, r: &[u8], n: usize, colour: u8) {
    let (o, signed, dx, dy, _) = POPUP[n];
    let v = if signed { r[o] as i8 as i32 } else { u16_at(r, o) as i32 };
    let mut s = v.to_string().into_bytes();
    while s.len() < 4 {
        s.insert(0, b'^');
    }
    p.text(&s, POP_X + dx, POP_Y + dy, false, colour, 0, 0);
}

/// The card extension on the screen card at (x0, y0): picture rows 0..38 stay; row 39 = the frame line, then
/// stat_ext - 1 rows of the picture's texture (rows 37, 38, 30, 31 in turn for x 2..97, row 30 outside), then the
/// picture's bottom rows 39..41. Text rows y0 + 42 + 7 i: engraved label at x 5 (shadow 8 at +1,+1, colour 181),
/// value at x 45 (number style: shadow 7 at +1,+1).
pub fn draw_stat_ext(p: &mut Painter, x0: i32, y0: i32, rows: &[StatLine]) {
    const TEX: [i32; 4] = [37, 38, 30, 31];
    let ext = stat_ext(rows.len());
    for i in 0..ext + 3 {
        for x in 0..POP_W {
            let r = if i == 0 {
                39
            } else if i < ext {
                if (2..=97).contains(&x) { TEX[(i % 4) as usize] } else { 30 }
            } else {
                39 + i - ext
            };
            if (0..PW).contains(&(x0 + x)) && (0..PH).contains(&(y0 + 39 + i)) {
                p.put(x0 + x, y0 + 39 + i, p.d.popinv[(r * POP_W + x) as usize]);
            }
        }
    }
    stat_text(p, x0, y0, rows);
}

/// Gap in pixels between a card row's label and its value (Insert #14397 todo 4, the maintainer: "remove some of the spaces after
/// the column ... similar spacing as the rest of the stat card"): one font 0 character.
pub const STAT_GAP: i32 = 4;
/// Last pixel column (shadow included) a value may use, from the card's left edge: the screen card's texture ends at
/// x 97; the inventory tip's inner frame ends at screen x 262 (its text origin is POP_X).
pub const STAT_RIGHT_CARD: i32 = 97;
pub const STAT_RIGHT_TIP: i32 = 262 - POP_X;

/// One text row of the card extension: the label (empty on a wrapped row), the value's x from the card's left edge.
#[derive(Clone, Debug, PartialEq)]
pub struct StatLine {
    pub label: String,
    pub vx: i32,
    pub value: String,
    pub colour: u8,
}

/// The rows (label, value, colour) as card lines (Insert #14397 todo 4): the label loses its padding before the colon
/// ("BREATH :" -> "BREATH:"), the value starts STAT_GAP after its own label, and a value that would pass column `right`
/// goes on at a space onto the next line (same x, no label). A single word wider than the room stays on one line.
pub fn stat_lines(fonts: &[Font; 3], rows: &[(&str, String, u8)], right: i32) -> Vec<StatLine> {
    let mut out = Vec::new();
    for (label, value, colour) in rows {
        let label = match label.strip_suffix(':') {
            Some(t) => format!("{}:", t.trim_end()),
            None => label.to_string(),
        };
        let vx = 5 + text_width(fonts, 0, label.as_bytes()) + STAT_GAP;
        let mut parts: Vec<String> = Vec::new();
        let mut cur = String::new();
        for word in value.split(' ') {
            let cand = if cur.is_empty() { word.to_string() } else { format!("{} {}", cur, word) };
            if !cur.is_empty() && vx + stat_value_width(fonts, &cand) - 1 > right {
                parts.push(std::mem::replace(&mut cur, word.to_string()));
            } else {
                cur = cand;
            }
        }
        parts.push(cur);
        for (i, v) in parts.into_iter().enumerate() {
            out.push(StatLine { label: if i == 0 { label.clone() } else { String::new() }, vx, value: v, colour: *colour });
        }
    }
    out
}

/// The text rows of the card extension for a card at (x0, y0): row i at y0 + 42 + 7 i, engraved label at x0 + 5
/// (shadow 8 at +1,+1, colour 181), value at x0 + vx (number style: shadow 7 at +1,+1).
fn stat_text(p: &mut Painter, x0: i32, y0: i32, rows: &[StatLine]) {
    for (i, StatLine { label, vx, value, colour }) in rows.iter().enumerate() {
        let y = y0 + 42 + 7 * i as i32;
        p.text(label.as_bytes(), x0 + 6, y + 1, false, 8, 0, 0);
        // A row with a label only and a colour (the #79 place C mark words) draws its label in that colour.
        let lc = if value.is_empty() && *colour != 0 { *colour } else { 181 };
        p.text(label.as_bytes(), x0 + 5, y, false, lc, 0, 0);
        // A trailing `%` is the shared 4 x 7 glyph of #74 (font 0 has none that reads as one), top row = the font's top
        // row (font 0 text draws one row above its y), shadow and colour as the value text.
        let (txt, pct) = match value.strip_suffix('%') {
            Some(t) => (t, true),
            None => (value.as_str(), false),
        };
        // Insert #14656: any other glyphs.rs extra (`+` of the perk rows) through its pixels (ink in the value colour,
        // the baked shadow pixel 7), as helpcard::mod_text; the rest from the sheet.
        let mut cx = x0 + vx;
        let mut step = 0;
        for b in txt.bytes() {
            // Insert #15420: a joke trait name takes the next joke colour per letter.
            let colour = &if *colour == JOKE_ROW {
                let (c, n) = ja1logic::perks::joke_ink(&ja1logic::perks::JOKE_INK_TAC, b, step);
                step = n;
                c.unwrap_or(CARD_TAN)
            } else {
                *colour
            };
            if b != b'%' && crate::glyphs::has(b) {
                for (i, j, ink) in crate::glyphs::pixels(b) {
                    p.put(cx + i, y - 1 + j, if ink { *colour } else { 7 });
                }
                cx += crate::glyphs::W;
            } else {
                p.text(&[b], cx + 1, y + 1, false, 7, 0, 0);
                p.text(&[b], cx, y, false, *colour, 0, 0);
                cx += text_width_of(&p.d.fonts, 0, b);
            }
        }
        if pct {
            let gx = cx;
            for (d, c) in [(1, 7u8), (0, *colour)] {
                for (i, j) in crate::cursor::pct_pixels() {
                    p.put(gx + i + d, y - 1 + j + d, c);
                }
            }
        }
    }
}

/// Width in pixels of a card value text (font 0, a trailing `%` = the 4-wide glyph), shadow column included.
pub fn stat_value_width(fonts: &[Font; 3], value: &str) -> i32 {
    let (txt, pct) = match value.strip_suffix('%') {
        Some(t) => (t, crate::cursor::PCT_W),
        None => (value, 0),
    };
    txt.bytes().map(|b| if b != b'%' && crate::glyphs::has(b) { crate::glyphs::W } else { text_width_of(fonts, 0, b) })
        .sum::<i32>() + pct + 1
}

/// #73 inventory hover tip (c13842 mock ~/scratch/ja1-statmock/build_inv3.py): the stat box of the inventory
/// screen, x 171..267, y 18..52 (its frame; rows 50..52 = its bottom edge).
pub const INV_TIP_L: i32 = 171;
pub const INV_TIP_R: i32 = 267;
const INV_TIP_TOP: i32 = 18;
const INV_TIP_Y: i32 = 50;
/// Polls of 10 ms with the mouse on the stat box before the tip opens (c13842 rule 2: about 0.3 s).
pub const INV_TIP_POLLS: u32 = 30;

/// True when screen pixel (x, y) is on the inventory stat box.
pub fn inv_tip_hit(x: i32, y: i32) -> bool {
    (INV_TIP_L..=INV_TIP_R).contains(&x) && (INV_TIP_TOP..=INV_TIP_Y + 2).contains(&y)
}

/// Insert #14737: the stone patch = the clean value columns of the stat box in INVAMB.PCC (drawn at 48, 14): screen x
/// 207..221 and 249..262, y 21..48, side by side. A pixel that is not stone (10, 11, 185) becomes 11.
pub const STONE_W: i32 = 15 + 14;
pub const STONE_H: i32 = 28;
const STONE_COLS: [(i32, i32); 2] = [(207, 221), (249, 262)];
/// The screen point where the stone tiling starts (the stat box's inside, so the fill runs on from it).
const STONE_AT: (i32, i32) = (176, 21);

/// The stone patch of INVAMB.PCC (`w` x `h` pixels); empty when the picture is too small.
pub fn stone_patch(w: usize, h: usize, px: &[u8]) -> Vec<u8> {
    if (w as i32) < STONE_COLS[1].1 - 48 + 1 || (h as i32) < 21 + STONE_H - 14 || px.len() < w * h {
        return vec![];
    }
    let mut v = Vec::with_capacity((STONE_W * STONE_H) as usize);
    for y in 21..21 + STONE_H {
        for &(x0, x1) in &STONE_COLS {
            for x in x0..=x1 {
                let c = px[(y - 14) as usize * w + (x - 48) as usize];
                v.push(if matches!(c, 10 | 11 | 185) { c } else { 11 });
            }
        }
    }
    v
}

/// #98 ui_revamp rule 2 (Insert #15017 slice 1d): the stone patch in RGB (3 bytes a pixel, STONE_W x STONE_H), from
/// the palette at the end of INVAMB.PCC (0x0C + 768 bytes of 8-bit colours): the frame round the other screens keeps
/// its colours whatever palette the screen inside uses. Empty when the picture or its palette is missing.
pub fn stone_rgb(patch: &[u8], pcc: &[u8]) -> Vec<u8> {
    if pcc.len() < 769 || pcc[pcc.len() - 769] != 0x0C {
        return vec![];
    }
    let pal = &pcc[pcc.len() - 768..];
    patch.iter().flat_map(|&c| pal[3 * c as usize..3 * c as usize + 3].iter().copied()).collect()
}

/// `stone_rgb` of the game's INVAMB.PCC (the same file as `PanelData::stone`).
pub fn stone_rgb_of(iso: &str, exe: &str) -> Vec<u8> {
    let Ok(d) = panel_data(iso, exe) else { return vec![] };
    let Ok(main) = crate::datacache::read(crate::config::faces_main(&d.dir)) else { return vec![] };
    archive_member(&main, "INVAMB.PCC").map(|m| stone_rgb(&d.stone, &m)).unwrap_or_default()
}

/// Insert #15518 rule 2: the card frame round a `w` x `h` retail screen window in RGB, (w + 6) x (h + 6) pixels: the
/// POPINV 9-slice edge of the slice 2 cards (`frame9`), coloured by the palette at the end of POPINV.PCC (`pcc`) so
/// it keeps its colours whatever palette the screen uses. The inside stays black. Empty when the palette is missing.
pub fn card_frame_rgb(popinv: &[u8], pcc: &[u8], w: i32, h: i32) -> Vec<u8> {
    if pcc.len() < 769 || pcc[pcc.len() - 769] != 0x0C || popinv.len() < (POP_W * POP_H) as usize {
        return vec![];
    }
    let pal = &pcc[pcc.len() - 768..];
    let (fw, fh) = (w + 6, h + 6);
    let mut v = vec![0u8; (3 * fw * fh) as usize];
    for yy in 0..fh {
        for xx in 0..fw {
            if let Some((x, y)) = frame9(xx, yy, fw, fh) {
                let c = popinv[(y * POP_W + x) as usize] as usize;
                let o = (3 * (yy * fw + xx)) as usize;
                v[o..o + 3].copy_from_slice(&pal[3 * c..3 * c + 3]);
            }
        }
    }
    v
}

/// `card_frame_rgb` of the game's POPINV.PCC round a `w` x `h` screen.
pub fn card_frame_rgb_of(iso: &str, exe: &str, w: i32, h: i32) -> Vec<u8> {
    let Ok(d) = panel_data(iso, exe) else { return vec![] };
    let Ok(main) = crate::datacache::read(crate::config::faces_main(&d.dir)) else { return vec![] };
    archive_member(&main, "POPINV.PCC").map(|m| card_frame_rgb(&d.popinv, &m, w, h)).unwrap_or_default()
}

/// The stat box area of the inventory screen: screen x, y, width, height (progview HIT).
pub const STAT_GROUND: (i32, i32, i32, i32) = (172, 18, 95, 31);

/// The STAT_GROUND crop of INVAMB.PCC (w x h pixels `px`), placed at (48, 14) on the screen.
fn stat_ground_of(w: usize, h: usize, px: &[u8]) -> Vec<u8> {
    let (x0, y0, gw, gh) = STAT_GROUND;
    let (u0, v0) = ((x0 - 48) as usize, (y0 - 14) as usize);
    if w < u0 + gw as usize || h < v0 + gh as usize || px.len() < w * h {
        return vec![];
    }
    (0..gh as usize).flat_map(|v| px[(v0 + v) * w + u0..(v0 + v) * w + u0 + gw as usize].iter().copied()).collect()
}

/// The stone colour at screen (x, y): the patch tiled from STONE_AT, every second tile mirrored in x and in y (no seam
/// between tiles, no row loop). An empty patch gives 11.
pub fn stone_at(patch: &[u8], x: i32, y: i32) -> u8 {
    if patch.len() < (STONE_W * STONE_H) as usize {
        return 11;
    }
    let fold = |d: i32, n: i32| {
        let u = d.rem_euclid(n);
        if d.div_euclid(n) % 2 != 0 { n - 1 - u } else { u }
    };
    let (u, v) = (fold(x - STONE_AT.0, STONE_W), fold(y - STONE_AT.1, STONE_H));
    patch[(v * STONE_W + u) as usize]
}

/// The tip on the inventory frame `p.buf` (the picture as drawn): the stat box grows stat_ext rows down from its
/// bottom edge (row 50). Row 50 = the frame line (50) for x 174..264; the side columns (x <= 175, x >= 263) repeat
/// the picture's row 49; the inside takes the quick card's texture (POPINV rows 37, 38, 30, 31 in turn, column
/// x - 171); the old bottom rows 50..52 follow under it. Text rows as on the card (label x 178, value x 218,
/// y 53 + 7 i). Only the frame changes: the tip goes when the mouse leaves.
pub fn draw_inv_tip(p: &mut Painter, rows: &[StatLine], traits: &[TraitText]) {
    let (left, texts) = trait_tip_place(rows.len(), traits);
    let under: Vec<&(String, usize)> = if left { vec![] } else { texts.iter().flatten().collect() };
    let base = stat_ext(rows.len());
    // Insert #14651 todo 2: the trait texts under the rows: a separator row (colour 50, x 174..264), 7 px rows from
    // 3 rows under it, 2 rows of fill under the last line
    let ext = if under.is_empty() { base } else { base + trait_text_h(under.len()) };
    let at = |y: i32, x: i32| (y * PW + x) as usize;
    let side: Vec<u8> = (INV_TIP_L..=INV_TIP_R).map(|x| p.buf[at(INV_TIP_Y - 1, x)]).collect();
    let bottom: Vec<Vec<u8>> =
        (0..3).map(|i| (INV_TIP_L..=INV_TIP_R).map(|x| p.buf[at(INV_TIP_Y + i, x)]).collect()).collect();
    let top: Vec<Vec<u8>> =
        (0..3).map(|i| (INV_TIP_L..=INV_TIP_R).map(|x| p.buf[at(INV_TIP_TOP + i, x)]).collect()).collect();
    // Insert #14737: the fill is the stone of the stat box above (INVAMB.PCC), tiled in 2D from (176, 21).
    let fill = |p: &Painter, i: i32, c: usize| stone_at(&p.d.stone, INV_TIP_L + c as i32, INV_TIP_Y + i);
    for i in 0..ext + 3 {
        let y = INV_TIP_Y + i;
        if y >= PH {
            break;
        }
        for x in INV_TIP_L..=INV_TIP_R {
            let c = (x - INV_TIP_L) as usize;
            let v = if i >= ext {
                bottom[(i - ext) as usize][c]
            } else if (i == 0 || (i == base && !under.is_empty())) && (174..=264).contains(&x) {
                50
            } else if x <= 175 || x >= 263 {
                side[c]
            } else {
                fill(p, i, c)
            };
            p.put(x, y, v);
        }
    }
    stat_text(p, POP_X, INV_TIP_Y + 3 - 42, rows);
    trait_lines(p, &under, 178, INV_TIP_Y + base + 3);
    if !left || texts.is_empty() {
        return;
    }
    // Insert #14651 todo 3 (mock D): the texts that do not fit under the tip go in a box of the same look left of the
    // stat box (x 72..168): the stat box's top edge rows 18..20, side columns and fill, the tip's bottom rows
    let lines: Vec<&(String, usize)> = texts.iter().flatten().collect();
    let dx = TRAIT_BOX_L - INV_TIP_L;
    let h = trait_text_h(lines.len());
    for i in 0..h + 3 {
        let y = INV_TIP_TOP + i;
        for x in INV_TIP_L..=INV_TIP_R {
            let c = (x - INV_TIP_L) as usize;
            let v = if i < 3 {
                top[i as usize][c]
            } else if i >= h {
                bottom[(i - h) as usize][c]
            } else if x <= 175 || x >= 263 {
                side[c]
            } else {
                fill(p, y - INV_TIP_Y, c)
            };
            p.put(x + dx, y, v);
        }
    }
    trait_lines(p, &lines, 178 + dx, INV_TIP_TOP + 4);
}

/// One trait's text in the inventory tip: its lines (text, length of the yellow "NAME:" part at the line start).
pub type TraitText = Vec<(String, usize)>;

/// The tip's wrap (Insert #14651 todo 2): 21 JA_SMALL cells per line (x 178..262).
pub const TRAIT_CELLS: usize = 21;
/// The last screen row a tip or the left box may use (the bottom strip starts under it).
pub const TRAIT_LAST_ROW: i32 = 179;
/// The left box's left column (Insert #14651 todo 3: x 72..168, the tip's 97 px, 2 px left of it).
pub const TRAIT_BOX_L: i32 = 72;

/// Rows a block of n text lines adds: the separator / top 3 rows, 7 px per line, 2 rows of fill.
fn trait_text_h(n: usize) -> i32 {
    3 + 7 * n as i32 + 2
}

/// Insert #14651 todo 2: the texts of the shown traits of record `r` for the inventory tip, in `trait_shown` order
/// ("?" has none): "NAME: text" in capitals, wrapped at spaces to TRAIT_CELLS characters; empty with perk_display off.
/// Insert #14780: on day `day` a concussed merc gets the "Concussed" text last (screen::concussion_row).
pub fn trait_tip_texts(r: &[u8], day: i32) -> Vec<TraitText> {
    if ja1logic::perks::perk_display() == 2 || r.len() < REC {
        return vec![];
    }
    let conc = ja1logic::perks::concussed(r[0x179], day).then_some("Concussed");
    // Insert #14891: the rank of the hired merc (record level +0x192) names and numbers his card.
    let rank = ja1logic::perks::rank_rec(r);
    ja1logic::perks::trait_shown(r[0x179], r[0x19C]).into_iter().filter(|&t| t != "?").chain(conc)
        .map(|t| (t, ja1logic::perks::shown_rank(t, rank)))
        .map(|(t, r)| (ja1logic::perks::rank_label(t, r), ja1logic::perks::trait_card_rank(t, r))).filter(|(_, c)| !c.is_empty())
        .map(|(l, c)| trait_text(&l, &c)).collect()
}

/// One trait's tip text: "NAME: text" upper case, wrapped to TRAIT_CELLS characters (mock C wrap).
pub fn trait_text(name: &str, text: &str) -> TraitText {
    let head = format!("{}:", name.to_uppercase());
    let all = format!("{} {}", head, text.to_uppercase());
    let mut out: Vec<String> = Vec::new();
    let mut line = String::new();
    for w in all.split_whitespace() {
        if !line.is_empty() && line.len() + 1 + w.len() > TRAIT_CELLS {
            out.push(std::mem::take(&mut line));
        }
        line = if line.is_empty() { w.to_string() } else { format!("{line} {w}") };
    }
    out.push(line);
    out.into_iter().enumerate().map(|(i, l)| {
        let n = if i == 0 { head.len().min(l.len()) } else { 0 };
        (l, n)
    }).collect()
}

/// Insert #14651 todos 3 + 4: where the trait texts go for a tip of `n` stat rows: under the tip when all of them fit
/// above TRAIT_LAST_ROW, else in the left box (true); a trait whose whole text does not fit is left out (never half
/// a text). The answer = (left, the texts shown).
pub fn trait_tip_place(n: usize, traits: &[TraitText]) -> (bool, Vec<TraitText>) {
    let lines: usize = traits.iter().map(|t| t.len()).sum();
    if lines == 0 {
        return (false, vec![]);
    }
    if INV_TIP_Y + stat_ext(n) + trait_text_h(lines) + 2 <= TRAIT_LAST_ROW {
        return (false, traits.to_vec());
    }
    let mut kept: Vec<TraitText> = Vec::new();
    let mut used = 0;
    for t in traits {
        if INV_TIP_TOP + trait_text_h(used + t.len()) + 2 <= TRAIT_LAST_ROW {
            used += t.len();
            kept.push(t.clone());
        }
    }
    (true, kept)
}

/// The text lines at x, from row y (7 px each): the "NAME:" part in CARD_YELLOW, the rest in CARD_TAN, shadow 7,
/// through the glyphs.rs extras (`+ ; %`), as helpcard::mod_text.
fn trait_lines(p: &mut Painter, lines: &[&(String, usize)], x: i32, y: i32) {
    for (i, (l, n)) in lines.iter().enumerate() {
        let y = y + 7 * i as i32;
        // Insert #15420: the "NAME:" part in the colour of its kind (Good = CARD_YELLOW as before); ':' in CARD_TAN
        // for a joke name, whose letters take the joke colours.
        let head = &l[..*n];
        let cx = match trait_ink_tac(head, CARD_YELLOW) {
            JOKE_ROW => {
                let (mut cx, mut step) = (x, 0);
                for b in head.bytes() {
                    let (c, s) = ja1logic::perks::joke_ink(&ja1logic::perks::JOKE_INK_TAC, b, step);
                    step = s;
                    cx = crate::helpcard::mod_text(p, std::str::from_utf8(&[b]).unwrap_or(" "), cx, y, c.unwrap_or(CARD_TAN), 7);
                }
                cx
            }
            ink => crate::helpcard::mod_text(p, head, x, y, ink, 7),
        };
        crate::helpcard::mod_text(p, &l[*n..], cx, y, CARD_TAN, 7);
    }
}

#[cfg(test)]
mod spotted_tests {
    use super::*;

    /// Insert #15349 part 3: a health max above 100 (Reuban's joke top 127) shrinks to the scale of 100, so both
    /// 25-row bars stay in their box (rows of health + wounds <= 25, the gap >= 0); 100 and less = the real values.
    #[test]
    fn health_bar_stays_in_box() {
        let _g = crate::sound::SCREEN_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ja1logic::perks::merc_perks_set(true);
        ja1logic::perks::joke_traits_set(false);
        assert_eq!(bar_health(127, 127, 0), (127, 127, 0), "joke off: retail values");
        ja1logic::perks::joke_traits_set(true);
        assert_eq!(bar_health(57, 94, 10), (57, 94, 10), "retail record");
        assert_eq!(bar_health(100, 100, 0), (100, 100, 0));
        assert_eq!(bar_health(127, 127, 0), (100, 100, 0), "joke top, full health");
        assert_eq!(bar_health(60, 120, 30), (50, 100, 25));
        for mh in 1..=127 {
            for hp in 0..=mh {
                for wo in 0..=(mh - hp) {
                    let (h, m, w) = bar_health(hp, mh, wo);
                    assert!(m <= 100 && h <= m && h + w <= m, "{hp}/{mh} w{wo} -> {h}/{m} w{w}");
                    // panel bar: gap + health rows <= 25
                    let nh = if h == 0 { 0 } else { (h - 1) / 4 + 1 };
                    assert!((100 - m) / 4 >= 0 && (100 - m) / 4 + nh <= 25, "{hp}/{mh}");
                }
            }
        }
        ja1logic::perks::joke_traits_set(false);
        ja1logic::perks::merc_perks_set(false);
    }

    /// Insert #14397 todo 3.4: hidden_spotter on = any enemy's flag and the merc's side byte count; off = only an
    /// enemy the squad sees now (knowledge[e] = 1), and the side byte does not.
    #[test]
    fn hidden_spotter_both_ways() {
        let mut so = vec![0u8; 0x30 * REC];
        let mut kn = vec![0u8; 0x30];
        let e = 0x29 * REC;
        so[e + 0x182] = 1;
        so[e + 0x138] = 1;
        so[e + 0x183] = 40;
        so[e + 0x13A + 2] = 1;          // enemy 0x29 sees merc 2 now
        assert_eq!((spotted_level_with(&so, &kn, 2, true), spotted_level_with(&so, &kn, 2, false)), (1, 0));
        kn[0x29] = 2;                   // seen before, out of sight now: still hidden
        assert_eq!(spotted_level_with(&so, &kn, 2, false), 0);
        kn[0x29] = 1;                   // the squad sees it
        assert_eq!(spotted_level_with(&so, &kn, 2, false), 1);
        kn[0x29] = 0;
        kn[2] = 3;                      // the side byte alone: amber with the switch on, nothing with it off
        assert_eq!((spotted_level_with(&so, &kn, 3, true), spotted_level_with(&so, &kn, 3, false)), (0, 0));
        assert_eq!((spotted_level_with(&so, &kn, 2, true), spotted_level_with(&so, &kn, 2, false)), (1, 0));
        so[e + 0x13A + 2] = 0;
        assert_eq!((spotted_level_with(&so, &kn, 2, true), spotted_level_with(&so, &kn, 2, false)), (3, 0));
    }

    /// Insert #15793: after a won fight (every enemy dead: +0x182 = 0, +0x138 = 0) the side byte gives no mark; with
    /// one enemy still in play it counts as before.
    #[test]
    fn side_byte_needs_a_live_enemy() {
        let mut so = vec![0u8; 0x30 * REC];
        let mut kn = vec![0u8; 0x30];
        kn[1] = (-2i8) as u8;
        kn[2] = 2;
        for e in 0x28..0x30 {
            so[e * REC + 0x186] = 0xFF;    // dead
        }
        assert_eq!((spotted_level_with(&so, &kn, 1, true), spotted_level_with(&so, &kn, 2, true)), (0, 0));
        let e = 0x2C * REC;
        so[e + 0x182] = 1;
        so[e + 0x138] = 1;
        so[e + 0x183] = 0;                 // +0x183 = 0: not in play
        assert_eq!((spotted_level_with(&so, &kn, 1, true), spotted_level_with(&so, &kn, 2, true)), (0, 0));
        so[e + 0x138] = 0;
        so[e + 0x183] = 5;                 // +0x138 = 0: not in play
        assert_eq!((spotted_level_with(&so, &kn, 1, true), spotted_level_with(&so, &kn, 2, true)), (0, 0));
        so[e + 0x138] = 1;
        so[e + 0x183] = 5;                 // in play (too weak for its own flags to count)
        assert_eq!((spotted_level_with(&so, &kn, 1, true), spotted_level_with(&so, &kn, 2, true)), (-2, 2));
    }

    /// #79: the freshest level of the side byte and the in-play enemies' flags gives the mark.
    #[test]
    fn level_and_mark() {
        let mut so = vec![0u8; 0x30 * REC];
        let mut kn = vec![0u8; 64];
        let enemy = |so: &mut Vec<u8>, e: usize, hp: u8, flags: &[i8]| {
            let s = &mut so[e * REC..(e + 1) * REC];
            s[0x182] = 1;
            s[0x138] = 1;
            s[0x183] = hp;
            for (j, f) in flags.iter().enumerate() {
                s[0x13A + j] = *f as u8;
            }
        };
        enemy(&mut so, 0x2B, 60, &[1, 3, 0, -1, 0]);
        enemy(&mut so, 0x29, 60, &[0, 2, 0, 0, 0]);
        enemy(&mut so, 0x2A, 10, &[0, 0, 1, 0, 0]);       // dying: does not count
        kn[4] = (-2i8) as u8;
        let lv: Vec<i8> = (0..5).map(|k| spotted_level(&so, &kn, k)).collect();
        assert_eq!(lv, [1, 2, 0, -1, -2]);
        let marks: Vec<Option<u8>> = lv.iter().map(|&v| spotted_mark(v)).collect();
        assert_eq!(marks, [Some(SPOT_RED), Some(SPOT_AMBER), None, Some(SPOT_GREY), Some(SPOT_GREY)]);
        assert_eq!(spotted_mark(4), Some(SPOT_AMBER));
        assert_eq!(spotted_mark(5), None);
        assert_eq!(spotted_mark(-4), None);
    }

    /// Insert #14203 item 5: each own-state test on and off on a record set up for it, and the priority order.
    #[test]
    fn own_marks_each_test() {
        let _g = crate::sound::SCREEN_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ja1logic::perks::merc_perks_set(false);
        let mut so = vec![0u8; 8 * REC];
        for (k, t) in [(0usize, 2000i16), (1, 2002)] {
            let s = &mut so[k * REC..(k + 1) * REC];
            s[0x182] = 1;
            s[0x138] = 1;
            s[0x183] = 60;
            s[0x17A] = k as u8;
            s[0x114..0x116].copy_from_slice(&t.to_le_bytes());
        }
        let r = |so: &mut Vec<u8>, off: usize, v: u8| so[off] = v;
        assert_eq!(own_marks(&so, &[], false, 0), []);
        // Light bleed: wounds 13 (12 = none); first aid (+0x1B9 4 or 6) stops it.
        r(&mut so, 0x185, 12);
        assert_eq!(own_marks(&so, &[], false, 0), []);
        r(&mut so, 0x185, 13);
        assert_eq!(own_marks(&so, &[], false, 0), [Own::Bleed]);
        r(&mut so, 0x1B9, 4);
        assert_eq!(own_marks(&so, &[], false, 0), []);
        r(&mut so, 0x1B9, 0);
        // Heavy bleed: the mark +0x186 = 1, with no wounds too.
        r(&mut so, 0x185, 0);
        r(&mut so, 0x186, 1);
        assert_eq!(own_marks(&so, &[], false, 0), [Own::BleedHeavy]);
        r(&mut so, 0x1B9, 6);
        assert_eq!(own_marks(&so, &[], false, 0), []);
        r(&mut so, 0x1B9, 0);
        // Cannot swim: +0x19C 5 in the swim animation 0x39 (the current word +0x1E8 + 2 x +0x1F3).
        r(&mut so, 0x19C, 5);
        assert_eq!(own_marks(&so, &[], false, 0), [Own::BleedHeavy]);
        r(&mut so, 0x1F3, 1);
        r(&mut so, 0x1EA, 0x39);
        assert_eq!(own_marks(&so, &[], false, 0), [Own::BleedHeavy, Own::NoSwim]);
        r(&mut so, 0x19C, 4);
        // Nervous: merc 1 two tiles away = not alone; far away = alone; health 14 = no mark.
        assert_eq!(own_marks(&so, &[], false, 0), [Own::BleedHeavy]);
        so[REC + 0x114..REC + 0x116].copy_from_slice(&3000i16.to_le_bytes());
        assert_eq!(own_marks(&so, &[], false, 0), [Own::BleedHeavy, Own::Alone]);
        r(&mut so, 0x186, 0);
        assert_eq!(own_marks(&so, &[], false, 0), [Own::Alone]);
        r(&mut so, 0x183, 14);
        assert_eq!(own_marks(&so, &[], false, 0), []);

        // Mod merc_perks (Insert #17212): the mark = the trait is active. Profile 35 without start levels = Rank I or
        // more by level; 2 turn ends are enough for each rank. Mid-turn (count 0) and a safe sector: no mark.
        r(&mut so, 0x183, 60);
        ja1logic::perks::merc_perks_set(true);
        ja1logic::perks::alone_set(&[0]);
        let mid = own_marks(&so, &[], false, 0);
        ja1logic::perks::alone_set(&[2]);
        let (on, safe) = (own_marks(&so, &[], false, 0), own_marks(&so, &[], true, 0));
        r(&mut so, 0x183, 14);
        let low = own_marks(&so, &[], false, 0);
        ja1logic::perks::alone_set(&[]);
        ja1logic::perks::merc_perks_set(false);
        assert_eq!((mid, on, safe, low), (vec![], vec![Own::Alone], vec![], vec![]));
    }

    /// Insert #14203 item 5: the relentless lock = MoveMercTo step 2 on the merc's record and the map: target tile
    /// +0xD0 holds a living soldier (tile byte 5), hand item 1..0x10 with +0x01 set, a move left (+0x1D5 > 0).
    #[test]
    fn own_mark_relentless_lock() {
        // The 1.13b rule: other tests switch merc_perks on (it picks the mod rule); they hold this lock while they do.
        let _g = crate::sound::SCREEN_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ja1logic::perks::merc_perks_set(false);
        let mut so = vec![0u8; 0x30 * REC];
        let mut tiles = vec![0u8; 3136 * 8];
        let s = &mut so[..REC];
        (s[0x182], s[0x138], s[0x183], s[0x19C], s[0x1D5], s[0x00], s[0x01]) = (1, 1, 60, 3, 1, 5, 1);
        s[0x114..0x116].copy_from_slice(&1000i16.to_le_bytes());
        s[0xD0..0xD2].copy_from_slice(&1010i16.to_le_bytes());
        tiles[1010 * 8 + 5] = 0x2A;
        so[0x2A * REC + 0x183] = 40;
        so[REC + 0x114..REC + 0x116].copy_from_slice(&1001i16.to_le_bytes());
        assert_eq!(own_marks(&so, &tiles, false, 0), [Own::Lock]);
        so[0x2A * REC + 0x183] = 0;                 // the target died
        assert_eq!(own_marks(&so, &tiles, false, 0), []);
        so[0x2A * REC + 0x183] = 40;
        so[0x19C] = 2;                              // not relentless
        assert_eq!(own_marks(&so, &tiles, false, 0), []);
        so[0x19C] = 3;
        so[0x00] = 0x11;                            // no gun in hand
        assert_eq!(own_marks(&so, &tiles, false, 0), []);
        so[0x00] = 5;
        so[0x1D5] = 0;                              // no move left
        assert_eq!(own_marks(&so, &tiles, false, 0), []);
        so[0x1D5] = 1;
        so[0x185] = 20;                             // a bleed comes first
        assert_eq!(own_marks(&so, &tiles, false, 0), [Own::Bleed, Own::Lock]);
    }

    /// Insert #14238 item 10: the card sits where the stat card opens (slot x + 48 left, slot x - width right, slot
    /// top, raised to stay on the screen); width 20 + 4 x longest word, height 16 + 11 x rows; the words of #14203.
    #[test]
    fn mark_card_place_and_words() {
        assert_eq!(mark_card_rect(1, 1, 8), (48, 56, 52, 27));
        assert_eq!(mark_card_rect(4, 2, 16), (272 - 84, 14, 84, 38));
        assert_eq!(mark_card_rect(7, 5, 16), (272 - 84, 200 - 71, 84, 71));
        let w: Vec<&str> = [Mark::Seen(SPOT_RED), Mark::Seen(SPOT_AMBER), Mark::Seen(SPOT_GREY), Mark::Own(Own::BleedHeavy),
                            Mark::Own(Own::Bleed), Mark::Own(Own::Lock), Mark::Own(Own::NoSwim), Mark::Own(Own::Alone)]
            .iter().map(|&m| mark_word(m)).collect();
        assert_eq!(w, ["SEEN NOW", "SEEN BEFORE", "HEARD", "BLEEDING HEAVY", "BLEEDING", "LOCKED ON TARGET", "CAN'T SWIM", "ALONE"]);
    }

    /// Insert #17281 part 5: the long-hover card of a slot is `mark_card_rect` of its mark count and its longest word; a
    /// merc without marks has no card, and the picture changes only inside the card and the 11 x 11 hover frame.
    #[test]
    fn mark_card_box_of_a_slot() {
        let _g = crate::sound::SCREEN_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ja1logic::perks::merc_perks_set(false);
        let mut so = vec![0u8; 48 * REC];
        for (k, t) in [(1usize, 2000i16), (6, 3000)] {
            let s = &mut so[k * REC..(k + 1) * REC];
            (s[0x182], s[0x138], s[0x183], s[0x17A]) = (1, 1, 60, k as u8);
            s[0x114..0x116].copy_from_slice(&t.to_le_bytes());
        }
        let card = |so: &[u8], k: usize| mark_card_box(so, &[0; 512], &[], false, k);
        assert_eq!((card(&so, 1), card(&so, 6)), (None, None));
        so[REC + 0x186] = 1;
        assert_eq!(card(&so, 1), Some((48, 56, 76, 27)), "BLEEDING HEAVY");
        so[6 * REC + 0x185] = 13;
        so[6 * REC + 0x19C] = 4;
        assert_eq!(card(&so, 6), Some((272 - 52, 98, 52, 38)), "BLEEDING, ALONE");
    }

    /// Nervous (1.13b): alone = the nearest merc is more than 5 tiles away.
    #[test]
    fn alone_mark_starts_at_6_tiles() {
        let _g = crate::sound::SCREEN_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ja1logic::perks::merc_perks_set(false);
        let mut so = vec![0u8; 8 * REC];
        for k in 0..2 {
            let s = &mut so[k * REC..(k + 1) * REC];
            (s[0x182], s[0x138], s[0x183], s[0x17A], s[0x19C]) = (1, 1, 60, k as u8, 4);
            s[0x114..0x116].copy_from_slice(&2000i16.to_le_bytes());
        }
        let mut seen = [false; 2];
        for t in 2000..2012i16 {
            so[REC + 0x114..REC + 0x116].copy_from_slice(&t.to_le_bytes());
            let near = ja1logic::ai::nearest_merc_now(&so, 0, 0x63);
            assert_eq!(own_marks(&so, &[], false, 0).contains(&Own::Alone), near >= 6, "{near}");
            if near == 5 || near == 6 {
                seen[near as usize - 5] = true;
            }
        }
        assert_eq!(seen, [true; 2]);
    }

    /// Insert #14651: the inventory tip has one text per shown trait, "NAME: ..." in capitals; none for "?", none with
    /// perk_display off.
    #[test]
    fn trait_tip_has_a_text_per_trait() {
        use ja1logic::perks;
        let _g = crate::sound::SCREEN_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut r = vec![0u8; REC];
        r[0x179] = perks::TEX;
        perks::merc_perks_set(true);
        perks::perk_display_set(0);
        let names = perks::trait_shown(perks::TEX, 0);
        let tips = trait_tip_texts(&r, 3);
        perks::perk_display_set(1);
        perks::found_clear();
        let hidden = (perks::trait_shown(perks::TEX, 0), trait_tip_texts(&r, 3).len());
        perks::perk_display_set(2);
        let off = trait_tip_texts(&r, 3).len();
        perks::perk_display_set(0);
        perks::merc_perks_set(false);
        assert!(!names.is_empty());
        assert_eq!(tips.len(), names.len());
        for (t, n) in tips.iter().zip(&names) {
            assert!(format!("{t:?}").contains(&n.to_uppercase()), "{t:?}");
        }
        assert_eq!((hidden, off), ((vec!["?"], 0), 0));
    }

    /// Insert #14238 item 9: a socket's 81 pixels equal build2.py's `socket()` (#79 c14237) for each mark.
    #[test]
    fn sockets_equal_the_mock() {
        let want = |t: &str| t.split(',').map(|v| v.parse::<u8>().unwrap()).collect::<Vec<u8>>();
        let got = |g: [[u8; 9]; 9]| g.iter().flatten().copied().collect::<Vec<u8>>();
        let o = own_icon;
        assert_eq!(got(socket(&EYE, SPOT_RED)), want("2,84,84,2,2,2,2,84,2,2,84,84,84,84,84,84,84,42,2,84,84,114,114,114,84,84,42,2,84,114,84,84,84,114,84,42,2,114,84,84,255,84,84,114,42,2,84,114,84,84,84,114,84,42,2,84,84,114,114,114,84,84,42,2,84,84,84,84,84,84,84,42,2,42,42,42,42,42,42,42,42"));
        assert_eq!(got(socket(&EAR, SPOT_GREY)), want("2,84,84,2,2,2,2,84,2,2,84,84,230,230,84,84,84,42,2,84,230,84,84,230,84,84,42,2,84,230,84,230,84,84,84,42,2,84,230,84,230,84,84,84,42,2,84,84,230,84,84,84,84,42,2,84,230,84,84,84,84,84,42,2,84,84,84,84,84,84,84,42,2,42,42,42,42,42,42,42,42"));
        let (sh, c) = o(Own::BleedHeavy);
        assert_eq!(got(socket(sh, c)), want("2,84,84,2,2,2,2,84,2,2,84,84,84,114,84,84,84,42,2,84,84,84,114,84,84,84,42,2,84,84,114,114,114,84,84,42,2,84,114,114,114,114,114,84,42,2,84,114,114,114,114,114,84,42,2,84,84,114,114,114,84,84,42,2,84,84,84,84,84,84,84,42,2,42,42,42,42,42,42,42,42"));
        let (sh, c) = o(Own::Bleed);
        assert_eq!(got(socket(sh, c)), want("2,84,84,2,2,2,2,84,2,2,84,84,84,114,84,84,84,42,2,84,84,84,114,84,84,84,42,2,84,84,114,84,114,84,84,42,2,84,114,84,84,84,114,84,42,2,84,114,84,84,84,114,84,42,2,84,84,114,114,114,84,84,42,2,84,84,84,84,84,84,84,42,2,42,42,42,42,42,42,42,42"));
        let (sh, c) = o(Own::Lock);
        assert_eq!(got(socket(sh, c)), want("2,84,84,2,2,2,2,84,2,2,84,84,84,156,84,84,84,42,2,84,156,156,156,156,156,84,42,2,84,156,84,156,84,156,84,42,2,156,156,156,255,156,156,156,42,2,84,156,84,156,84,156,84,42,2,84,156,156,156,156,156,84,42,2,84,84,84,156,84,84,84,42,2,42,42,42,42,42,42,42,42"));
        let (sh, c) = o(Own::NoSwim);
        assert_eq!(got(socket(sh, c)), want("2,84,84,2,2,2,2,84,2,2,84,84,84,84,84,84,84,42,2,84,161,84,84,161,84,84,42,2,161,84,161,161,84,161,161,42,2,84,84,84,84,84,84,84,42,2,84,161,84,84,161,84,84,42,2,161,84,161,161,84,161,161,42,2,84,84,84,84,84,84,84,42,2,42,42,42,42,42,42,42,42"));
        let (sh, c) = o(Own::Alone);
        assert_eq!(got(socket(sh, c)), want("2,84,84,2,2,2,2,84,2,2,84,84,84,104,84,84,84,42,2,84,84,104,104,104,84,84,42,2,84,84,84,104,84,84,84,42,2,84,84,104,104,104,84,84,42,2,84,104,84,104,84,104,84,42,2,84,84,104,84,104,84,84,42,2,84,84,104,84,104,84,84,42,2,42,42,42,42,42,42,42,42"));
    }
}

#[cfg(test)]
mod stat_ext_tests {
    use super::*;

    /// #73 mock (Grunty, 46 of 82 health, energy 70, F06 on, wisdom 72 -> 66; c1 69, c9 59, c10 57): AP/TURN 12 OF 16,
    /// HEAD HIT WISDOM -6, WOUNDS AP-2 HIT-14% (10 of 69), TIRED AP-2 HIT-3% (2 of 59); a fit merc shows NONE. A grown
    /// card of slot 3 / 7 rises (bottom row 199).
    #[test]
    fn rows_and_corner() {
        let rows = |pen: &[i32; 7], lost: &[i32; 3]| -> Vec<(String, String, u8)> {
            stat_rows(pen, lost).into_iter().map(|(l, v, c)| (l.to_string(), v, c)).collect()
        };
        let t = |v: &[(&str, &str, u8)]| -> Vec<(String, String, u8)> {
            v.iter().map(|(l, v, c)| (l.to_string(), v.to_string(), *c)).collect()
        };
        assert_eq!(rows(&[12, 16, 2, 2, 10, 2, 69], &[0, 0, 6]),
                   t(&[("AP/TURN:", "12 OF 16", 237), ("HEAD HIT:", "WISDOM -6", 194), ("WOUNDS :", "AP-2 HIT-14%", 41),
                       ("BREATH :", "AP-2 HIT-3%", 41)]));
        let v = |pen: &[i32; 7]| rows(pen, &[0, 0, 0]).into_iter().skip(1).map(|x| x.1).collect::<Vec<_>>();
        // Fixes off: 30 of 69 = 43.5 % -> 43; the energy cut is a share of c9 = 39 (1 -> 2.6 % -> 3), not of c1 (1.4 %).
        assert_eq!(v(&[8, 16, 7, 1, 30, 1, 69]), ["AP-7 HIT-43%", "AP-1 HIT-3%"]);
        assert_eq!(v(&[16, 16, 0, 0, 30, 10, 60]), ["HIT-50%", "HIT-33%"]);
        // Round half up; a cut that rounds to 0 shows 1; no HIT part without a cut or a chance; a negative cut grows.
        assert_eq!(v(&[16, 16, 0, 0, 1, 1, 200]), ["HIT-1%", "HIT-1%"]);
        assert_eq!(v(&[16, 16, 0, 0, 1, 0, 250]), ["HIT-1%", "NONE"]);
        assert_eq!(v(&[16, 16, 0, 0, 1, 1, 8]), ["HIT-13%", "HIT-14%"]);
        assert_eq!(v(&[16, 16, 0, 0, 5, 0, 0]), ["NONE", "NONE"]);
        assert_eq!(v(&[16, 16, 0, 0, 0, -2, 40]), ["NONE", "HIT+5%"]);
        assert_eq!(hit_shares(&[12, 16, 2, 2, 10, 2, 69]), (14, 3));
        let r = rows(&[14, 14, 0, 0, 0, 3, 50], &[2, 1, 0]);
        assert_eq!(r.iter().map(|x| x.1.as_str()).collect::<Vec<_>>(), ["14 OF 14", "DEXTERITY -1", "AGILITY -2", "NONE", "HIT-6%"]);
        assert_eq!(stat_ext(4), 31);
        assert_eq!(popup_corner(3, 0, 140, 31), (48, 127));
        assert_eq!(popup_corner(3, 0, 140, 24), (48, 134));
        assert_eq!(popup_corner(7, 272, 140, 0), (172, 140));
        assert_eq!(popup_corner(1, 0, 56, 31), (48, 56));
    }

    /// Insert #14397 todo 4: every row the card can show fits the card (value up to x 97) and the inventory tip
    /// (up to screen x 262): the widest cut rows (AP-12 HIT-100%, HIT+100%), every trait name (all profiles and
    /// personalities), every DOSE word, BASTION / ALONE and DRAW rows; a long value wraps at a space onto a line with
    /// no label and the same x. Labels lose their padding: "BREATH :" -> "BREATH:", value 4 px after its own label.
    #[test]
    fn every_stat_row_fits() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe) = (root.join("rom/JA1.gog"), root.join("build/game113b/JA.EXE"));
        if !iso.exists() || !exe.exists() {
            return;
        }
        let d = panel_data(iso.to_str().unwrap(), exe.to_str().unwrap()).unwrap();
        let mut rows: Vec<(&str, String, u8)> = vec![("AP/TURN:", "25 OF 25".into(), 237), ("HEAD HIT:", "WISDOM -99".into(), 194),
            ("WOUNDS :", "AP-12 HIT-100%".into(), 41), ("BREATH :", "AP-12 HIT+100%".into(), 41),
            ("BASTION:", "AP +17".into(), STAT_BLUE), ("ALONE  :", "AP +9".into(), STAT_BLUE),
            ("DRAW   :", "SPENT".into(), 41)];
        for w in ja1logic::perks::LAB_WORDS {
            rows.push(("DOSE   :", format!("{} +99", w), STAT_BLUE));
            rows.push(("DOSE   :", format!("{} -99", w), STAT_RED));
        }
        // every trait name, mod on and off (Insert #14622)
        let mods = (0..=255u8).filter_map(|p| ja1logic::perks::mod_trait(p).map(|t| t.0));
        for t in ja1logic::perks::RETAIL_TRAITS.iter().chain(ja1logic::perks::MOD_RETAIL_NAMES.iter()).copied().chain(mods) {
            rows.push(("TRAIT  :", ja1logic::perks::short_name(t).to_uppercase(), 41));
        }
        assert!(rows.iter().any(|r| r.1 == "QUITS AFTER A KILL"), "trait names not found");
        for right in [STAT_RIGHT_CARD, STAT_RIGHT_TIP] {
            for l in stat_lines(&d.fonts, &rows, right) {
                let w = stat_value_width(&d.fonts, &l.value);
                assert!(l.vx + w - 1 <= right, "{:?} is {} px wide at x {} (room to {})", l, w, l.vx, right);
                assert!(5 + text_width(&d.fonts, 0, l.label.as_bytes()) <= l.vx, "{:?}", l);
            }
        }
        let l = stat_lines(&d.fonts, &[("BREATH :", "AP-2 HIT-3%".to_string(), 41), ("TRAIT  :", "QUITS AFTER A KILL".to_string(), 41)],
                           STAT_RIGHT_TIP);
        assert_eq!(l.iter().map(|l| (l.label.as_str(), l.vx, l.value.as_str())).collect::<Vec<_>>(),
                   [("BREATH:", 5 + 28 + 4, "AP-2 HIT-3%"), ("TRAIT:", 33, "QUITS AFTER A"), ("", 33, "KILL")]);
    }
}

#[cfg(test)]
mod cont_tests {
    use super::*;

    /// Ledger rows c2aea50:ja1front:15485/15492/15499/15500: "cont" of slot k sits on its own strip face (rows 42
    /// apart, left strip slots 0..3, right strip 4..7) at the face side of its own record +0x180.
    #[test]
    fn cont_sits_on_the_slot_face() {
        let mut sol = vec![0u8; 48 * REC];
        sol[6 * REC + 0x180] = 1;
        assert_eq!(cont_at(0, &sol), Some((14 + 15, 14 + 3 + 12)));
        assert_eq!(cont_at(2, &sol), Some((14 + 15, 14 + 84 + 3 + 12)));
        assert_eq!(cont_at(6, &sol), Some((272 + 3 + 15, 14 + 84 + 3 + 12)));
        assert_eq!(cont_at(7, &sol), Some((272 + 14 + 15, 14 + 126 + 3 + 12)));
        assert_eq!(cont_at(8, &sol), None);
        assert_eq!(cont_at(1, &sol[..REC]), None);
        // Ledger row c2aea50:ja1front:15483: slot 2 needs 3 records.
        assert_eq!(cont_at(2, &sol[..2 * REC]), None);
    }
}

#[cfg(test)]
mod morph_tests {
    fn load_morph(iso: &str, dir: Option<&std::path::Path>, n: i32, i: usize, out: &mut [u8]) -> Result<(), i32> {
        super::Morph::load(iso, dir, n)?.frame(i, out)
    }

    /// The death morph frames differ one from the next, and frame 9 is the face that load_face kind 2 leaves.
    #[test]
    fn morph_frames() {
        let iso = concat!(env!("CARGO_MANIFEST_DIR"), "/../../rom/JA1.gog");
        if !std::path::Path::new(iso).exists() {
            return;
        }
        let mut frames = vec![];
        for i in 0..10 {
            let mut f = vec![0u8; 1024];
            load_morph(iso, None, 5, i, &mut f).unwrap();
            frames.push(f);
        }
        assert!(frames.windows(2).filter(|p| p[0] != p[1]).count() >= 5);
        // each frame is its own 28 x 25 cell of the picture in the archive
        let arc = crate::iso::Iso::open(iso).unwrap().read("DAT/MF1.DAT").unwrap();
        let (w, _, px) = super::pcx(&super::archive_member(&arc, "MORF5.PCC").unwrap()).unwrap();
        for (i, f) in frames.iter().enumerate() {
            assert!((0..25).all(|y| (0..28).all(|x| f[(y + 2) * 32 + x + 2] == px[y * w + i * 28 + x])), "frame {i}");
        }
        let mut nine = vec![0u8; 1024];
        load_morph(iso, None, 5, 9, &mut nine).unwrap();
        assert_eq!(nine, frames[9]);
        assert!(load_morph(iso, None, 5, 10, &mut nine).is_err());
        // ReplayDeathAnim 0x65FB0 takes MF1.DAT for a face below 30 (`c < 0x1e`), MF2.DAT from face 30 on: each
        // archive holds only its own faces, so both sides of the limit must load.
        load_morph(iso, None, 29, 0, &mut nine).unwrap();
        load_morph(iso, None, 30, 0, &mut nine).unwrap();
    }

    /// `load_face` kind 2 = frame 9; the arguments out of range; a picture that is too small for 10 frames.
    #[test]
    fn morph_bad_arguments() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe) = (root.join("rom/JA1.gog"), root.join("build/game113b/JA.EXE"));
        if !iso.exists() || !exe.exists() {
            return;
        }
        let iso = iso.to_str().unwrap();
        let (mut nine, mut face) = (vec![0u8; 1024], vec![0u8; 1024]);
        load_morph(iso, None, 0, 9, &mut nine).unwrap();
        let d = super::panel_data(iso, exe.to_str().unwrap()).unwrap();
        assert_eq!(super::load_face(iso, &d, 0, 2, &mut face), Ok(None));
        assert_eq!(face, nine);
        assert_eq!(load_morph(iso, None, -1, 0, &mut nine), Err(crate::E_ARG));
        assert_eq!(load_morph(iso, None, 0, 0, &mut nine[..1023]), Err(crate::E_ARG));
        load_morph(iso, None, 0, 0, &mut [0u8; 2048]).unwrap();
        // MORF30.PCC with a header one column (at 8) or one row (at 10) smaller
        let arc = crate::iso::Iso::open(iso).unwrap().read("DAT/MF2.DAT").unwrap();
        let m = super::archive_member(&arc, "MORF30.PCC").unwrap().to_vec();
        let at = arc.windows(m.len()).position(|w| w == &m[..]).unwrap();
        let (w, h, _) = super::pcx(&m).unwrap();
        for (o, max) in [(8, 278u16), (10, 23)] {
            let mut a = arc.clone();
            a[at + o..at + o + 2].copy_from_slice(&max.to_le_bytes());
            let mut b = m.clone();
            b[o..o + 2].copy_from_slice(&max.to_le_bytes());
            let small = super::pcx(&b).unwrap();
            assert!(if o == 8 { small.0 == 279 && small.1 == h } else { small.1 == 24 && small.0 == w }, "{} {}", small.0, small.1);
            // (a folder of its own: the file cache keeps a file of the same path and size)
            let dir = std::env::temp_dir().join(format!("ja1_morph_bad{o}_{}", std::process::id()));
            std::fs::create_dir_all(dir.join("DAT")).unwrap();
            std::fs::write(dir.join("DAT/MF2.DAT"), &a).unwrap();
            let got = load_morph(iso, Some(&dir), 30, 0, &mut nine);
            let _ = std::fs::remove_dir_all(&dir);
            assert_eq!(got, Err(crate::E_FILE), "{o}");
        }
    }

    /// #43 read hook: an MF2.DAT in the game folder (any case) wins over the CD archive; an empty folder falls back
    /// to the CD, so the GOG folder (same bytes as the CD) gives the same frames.
    #[test]
    fn morph_game_folder_first() {
        let iso = concat!(env!("CARGO_MANIFEST_DIR"), "/../../rom/JA1.gog");
        if !std::path::Path::new(iso).exists() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("ja1_morph_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("dat")).unwrap();
        let (mut cd, mut fold) = (vec![0u8; 1024], vec![0u8; 1024]);
        load_morph(iso, None, 31, 4, &mut cd).unwrap();
        load_morph(iso, Some(&dir), 31, 4, &mut fold).unwrap();
        assert_eq!(cd, fold, "empty folder: the CD archive");
        // A folder archive whose MORF31.PCC is frame 0..9 of MORF30: frame 4 is MORF30's frame 4.
        let mut arc = crate::iso::Iso::open(iso).unwrap().read("DAT/MF2.DAT").unwrap();
        let at = arc.windows(10).position(|w| w == b"MORF30.PCC").unwrap();
        let bt = arc.windows(10).position(|w| w == b"MORF31.PCC").unwrap();
        arc[bt..bt + 10].copy_from_slice(b"MORFXX.PCC");
        arc[at..at + 10].copy_from_slice(b"MORF31.PCC");
        std::fs::write(dir.join("dat").join("mf2.dat"), &arc).unwrap();
        let mut thirty = vec![0u8; 1024];
        load_morph(iso, None, 30, 4, &mut thirty).unwrap();
        load_morph(iso, Some(&dir), 31, 4, &mut fold).unwrap();
        assert_eq!(fold, thirty, "the folder archive wins");
        assert_ne!(fold, cd);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod eye_row_tests {
    /// #43: faces 67..76 take DGEYES.DAT when it is there; every other face (and 67..76 with no table) JAGGED.DAT.
    #[test]
    fn dg_eye_rows() {
        let jag: Vec<u8> = (0..100u8).collect();
        let mut d = super::PanelData { sheet: vec![], fonts: std::array::from_fn(|_| super::Font { sheet: vec![], pitch: 0, height: 0, widths: &super::W0 }),
                                       faces: vec![], deadface: vec![], popinv: vec![], stone: vec![], stat_ground: vec![], jagged: jag, dir: Default::default(), dg_eyes: vec![] };
        assert_eq!(d.eye_row(67), Some(&67));
        d.dg_eyes = (200..210u8).collect();
        assert_eq!((d.eye_row(66), d.eye_row(67), d.eye_row(76), d.eye_row(77)), (Some(&66), Some(&200), Some(&209), Some(&77)));
        d.dg_eyes.truncate(3);
        assert_eq!((d.eye_row(69), d.eye_row(70)), (Some(&202), Some(&70)));
    }

    /// #43 slice 2: a 200-row sheet (the original cut, mod off) refuses faces 66 and up; the converter's 203-row sheet
    /// gives face 67 = cell 1 of row 6 (y 174) and face 76 = cell 10; face 77 (row 7) stays refused.
    #[test]
    fn dg_face_rows() {
        let mut d = super::PanelData { sheet: vec![], fonts: std::array::from_fn(|_| super::Font { sheet: vec![], pitch: 0, height: 0, widths: &super::W0 }),
                                       faces: vec![0; 320 * 200], deadface: vec![], popinv: vec![], stone: vec![], stat_ground: vec![], jagged: (0..100u8).collect(), dir: Default::default(), dg_eyes: vec![] };
        let mut out = [0u8; 1024];
        assert!(super::load_face("", &d, 65, 0, &mut out).is_ok());
        assert_eq!(super::load_face("", &d, 66, 0, &mut out), Err(crate::E_ARG));
        assert_eq!(super::load_face("", &d, 67, 0, &mut out), Err(crate::E_ARG));
        d.faces = (0..320 * super::FACE_ROWS_DG).map(|i| (i / 320) as u8 ^ (i % 320) as u8).collect();
        d.dg_eyes = (200..210u8).collect();
        assert_eq!(super::load_face("", &d, 67, 0, &mut out), Ok(Some(200)));
        assert_eq!(out[2 * 32 + 2], (174 ^ 28) as u8);
        assert_eq!(super::load_face("", &d, 76, 0, &mut out), Ok(Some(209)));
        assert_eq!(out[2 * 32 + 2], (174 ^ 280) as u8);
        assert_eq!(super::load_face("", &d, 77, 0, &mut out), Err(crate::E_ARG));
    }
}

#[cfg(test)]
mod gap_minor_tests {
    use super::*;

    fn pcx_file(w: u16, h: u16, planes: u8, raw: &[u8]) -> Vec<u8> {
        let mut d = vec![0u8; 128];
        d[8..10].copy_from_slice(&(w - 1).to_le_bytes());
        d[10..12].copy_from_slice(&(h - 1).to_le_bytes());
        d[65] = planes;
        d[66..68].copy_from_slice(&w.to_le_bytes());
        d.extend_from_slice(raw);
        d
    }

    /// Ledger rows ja1front:14165 + c2aea50:ja1front:14842: a short PCX is an error (no panic), and row y starts at
    /// y * bytes-per-line * planes (only the first plane is kept).
    #[test]
    fn pcx_short_data_and_plane_rows() {
        assert!(pcx(&pcx_file(2, 2, 1, &[1, 2, 3])).is_err());
        let (w, h, px) = pcx(&pcx_file(2, 2, 2, &[1, 2, 9, 9, 3, 4, 9, 9])).unwrap();
        assert_eq!((w, h, px), (2, 2, vec![1, 2, 3, 4]));
    }

    /// Ledger rows ja1front:14281/14283: slots 0..7 note their frame picture, slot 8 and above are ignored.
    #[test]
    fn face_light_note_only_for_8_slots() {
        take_face_lights();
        note_face_light(3, 5);
        note_face_light(8, 9);
        assert_eq!(take_face_lights(), [0, 0, 0, 5, 0, 0, 0, 0]);
    }

    fn rom() -> Option<(Arc<Common>, Arc<PanelData>)> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe) = (root.join("rom/JA1.gog"), root.join("build/game113b/JA.EXE"));
        if !iso.exists() || !exe.exists() {
            return None;
        }
        let (iso, exe) = (iso.to_str().unwrap(), exe.to_str().unwrap());
        Some((crate::common(iso).unwrap(), panel_data(iso, exe).unwrap()))
    }

    /// Ledger rows c2aea50:ja1front:15297/15308: a read one past the end of the 320 x 200 buffer or the 320 x 160
    /// sheet gives None / 0 (no panic).
    #[test]
    fn painter_reads_past_the_end() {
        let Some((c, pd)) = rom() else { return };
        let mut buf = vec![7u8; 64000];
        let mut table0 = c.remap[0];
        let p = Painter { d: &pd, buf: &mut buf, table0: &mut table0, table29: table29(&c) };
        assert_eq!(p.get(319, 199), Some(7));
        assert_eq!(p.get(0, 200), None);
        assert_eq!(p.sheet(0, 160), 0);
    }

    /// Ledger rows ja1front:15489/15501 + c2aea50:ja1front:16168: the stat popup copy drops the rows below the
    /// screen and the columns right of x 319 (no wrap into the next row).
    #[test]
    fn popup_clips_bottom_and_right() {
        let panel = vec![0x44u8; 64000];
        let mut screen = vec![0u8; 64000];
        popup_to_screen(&panel, &mut screen, 0, 250, 170);
        // x0 = 298: columns 298..319 of rows 170..199 only.
        for y in 0..200usize {
            for x in 0..320usize {
                let want = if y >= 170 && x >= 298 { 0x44 } else { 0 };
                assert_eq!(screen[y * 320 + x], want, "({x},{y})");
            }
        }
        let mut screen = vec![0u8; 64000];
        popup_to_screen(&panel, &mut screen, 0, -48, 159);
        assert_eq!(screen[199 * 320], 0x44);
    }

    fn view<'a>(pd: &'a PanelData, c: &'a Common, ts: &'a Tileset, faces: &'a [u8], mode: u8) -> ViewPortraits<'a> {
        ViewPortraits {
            d: pd,
            table0: c.remap[0],
            table29: table29(c),
            tileset: ts,
            faces,
            mode,
            lit: 0,
            combat: 1,
            ap_warned: [0; 8],
        }
    }

    /// Ledger rows ja1front:14997/15004/15135: view modes below 2 and a face buffer short of 8 x 1024 draw nothing;
    /// DrawSlotPortrait 0x320A0 (`cmp ecx, 0xa; jl` at 0x322E8) clears 8 x 7 at face x + 22 for 10 AP and more.
    #[test]
    fn view_portraits_mode_size_and_ap_box() {
        let Some((c, pd)) = rom() else { return };
        let ts = Tileset {
            sprites: vec![],
            items: vec![],
            bank: vec![],
            offsets: vec![],
            palette: [0; 768],
            table0: [0; 256],
            table28: [0; 256],
            decode_errors: 0,
        };
        let faces = vec![0x33u8; 8 * 1024];
        let mut sol = vec![0u8; 8 * REC];
        sol[0x183] = 50; // hp
        sol[0x1A5] = 10; // ap
        sol[0xEF] = 20;
        let bb0 = vec![0x11u8; 384 * 240];
        for (mode, f) in [(0u8, &faces[..]), (1, &faces[..]), (2, &faces[..8 * 1024 - 1])] {
            let mut bb = bb0.clone();
            view(&pd, &c, &ts, f, mode).draw(&mut bb, &mut sol.clone());
            assert!(bb == bb0, "mode {mode} len {}", f.len());
        }
        // A soldier table short of 8 records draws nothing either.
        let mut bb = bb0.clone();
        view(&pd, &c, &ts, &faces, 2).draw(&mut bb, &mut sol.clone()[..7 * REC]);
        assert!(bb == bb0);
        let mut bb = bb0.clone();
        view(&pd, &c, &ts, &faces, 2).draw(&mut bb, &mut sol);
        // Slot 0 face corner (14, 17); mode 2 puts panel (x, y) at back buffer (x + 32, y + 14).
        let at = |x: i32, y: i32| bb[((y + 14) * 384 + x + 32) as usize];
        assert_eq!(at(14 + 10, 17 + 10), 0x33);
        for x in 22..30 {
            assert_eq!(at(14 + x, 17 + 20), 0, "x {x}");
        }
    }
}

#[cfg(test)]
mod frame9_tests {
    use super::*;

    /// #98 ui_revamp rule 2: the stone patch in RGB from the palette at the end of a PCC file.
    #[test]
    fn stone_rgb_from_the_pcc_palette() {
        let mut pcc = vec![0u8; 100];
        pcc.push(0x0C);
        let mut pal = vec![0u8; 768];
        pal[30..33].copy_from_slice(&[116, 84, 60]);
        pal[555..558].copy_from_slice(&[132, 100, 76]);
        pcc.extend_from_slice(&pal);
        assert_eq!(stone_rgb(&[10, 185, 10], &pcc), vec![116, 84, 60, 132, 100, 76, 116, 84, 60]);
        let n = pcc.len();
        pcc[n - 769] = 0;
        assert!(stone_rgb(&[10], &pcc).is_empty(), "no 0x0C palette mark");
        assert!(stone_rgb(&[10], &[0x0C; 100]).is_empty(), "too short");
    }

    /// Insert #14737: the inventory tip fill under the stat box is INVAMB stone: only colours 10 / 11 / 185, and no
    /// 4-row loop (the old POPINV rows 37, 38, 30, 31 repeated every 4 rows), in every 8-row span of the fill.
    #[test]
    fn inv_tip_fill_is_stone() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe) = (root.join("rom/JA1.gog"), root.join("build/game113b/JA.EXE"));
        if !iso.exists() || !exe.exists() {
            return;
        }
        let (iso, exe) = (iso.to_str().unwrap(), exe.to_str().unwrap());
        let (c, d) = (crate::common(iso).unwrap(), panel_data(iso, exe).unwrap());
        assert_eq!(d.stone.len(), (STONE_W * STONE_H) as usize, "INVAMB.PCC stone patch");
        let mut buf = vec![0u8; (PW * PH) as usize];
        let mut t0 = c.remap[0];
        {
            let mut p = Painter { d: &d, buf: &mut buf, table0: &mut t0, table29: table29(&c) };
            // five empty text lines: a tall fill with no glyphs (separator at row 53, fill rows 54..92)
            draw_inv_tip(&mut p, &[], &[vec![(String::new(), 0); 5]]);
        }
        let px = |x: i32, y: i32| buf[(y * PW + x) as usize];
        let (y0, y1) = (54, 92);
        for y in y0..=y1 {
            for x in 176..=262 {
                assert!(matches!(px(x, y), 10 | 11 | 185), "colour {} at {x} {y}", px(x, y));
            }
        }
        for y in y0..=y1 - 8 {
            assert!((y..y + 4).any(|yy| (176..=262).any(|x| px(x, yy) != px(x, yy + 4))), "4-row loop at rows {y}..{}", y + 8);
        }
        // the tiling runs on from the stat box: the patch starts at (176, 21) and every second tile is mirrored
        assert_eq!(stone_at(&d.stone, 176, 21), d.stone[0]);
        assert_eq!(stone_at(&d.stone, 176 + 2 * STONE_W - 1, 21), d.stone[0]);
        assert_eq!(stone_at(&d.stone, 176, 21 + 2 * STONE_H - 1), d.stone[0]);
        assert_eq!(stone_at(&d.stone, 176 + STONE_W, 21 + STONE_H), d.stone[(STONE_W * STONE_H - 1) as usize]);
        assert_eq!(stone_at(&[], 0, 0), 11);
    }

    /// Insert #14372: a 52 x 27 `leather` card has POPINV's 3 x 3 corners as they are and the 9-slice edges (top =
    /// column 10 rows 0..2, bottom = column 60 rows 39..41, left = row 25 columns 0..2, right = row 25 columns 97..99).
    #[test]
    fn leather_frame_is_popinv_9_slice() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe) = (root.join("rom/JA1.gog"), root.join("build/game113b/JA.EXE"));
        if !iso.exists() || !exe.exists() {
            return;
        }
        let (iso, exe) = (iso.to_str().unwrap(), exe.to_str().unwrap());
        let (c, d) = (crate::common(iso).unwrap(), panel_data(iso, exe).unwrap());
        let mut buf = vec![0u8; (PW * PH) as usize];
        let mut t0 = c.remap[0];
        let (x0, y0, w, h) = (100, 50, 52, 27);
        {
            let mut p = Painter { d: &d, buf: &mut buf, table0: &mut t0, table29: table29(&c) };
            leather(&mut p, x0, y0, w, h);
        }
        let got = |xx: i32, yy: i32| buf[((y0 + yy) * PW + x0 + xx) as usize];
        let pop = |x: i32, y: i32| d.popinv[(y * POP_W + x) as usize];
        for k in 0..3 {
            for j in 0..3 {
                assert_eq!(got(k, j), pop(k, j), "TL {k} {j}");
                assert_eq!(got(w - 3 + k, j), pop(97 + k, j), "TR {k} {j}");
                assert_eq!(got(k, h - 3 + j), pop(k, 39 + j), "BL {k} {j}");
                assert_eq!(got(w - 3 + k, h - 3 + j), pop(97 + k, 39 + j), "BR {k} {j}");
            }
            assert_eq!(got(20, k), pop(10, k), "top row {k}");
            assert_eq!(got(20, h - 3 + k), pop(60, 39 + k), "bottom row {k}");
            assert_eq!(got(k, 12), pop(k, 25), "left column {k}");
            assert_eq!(got(w - 3 + k, 12), pop(97 + k, 25), "right column {k}");
        }
        // the frame rows differ from the old 2 px frame (top from column 50, no dark bottom row 39)
        assert_ne!((0..3).map(|k| pop(10, k)).collect::<Vec<_>>(), (0..3).map(|k| pop(50, k)).collect::<Vec<_>>());
    }
}

#[cfg(test)]
mod trait_tip_tests {
    use super::*;

    /// Every trait name a player can see (guide names, mod names of the retail traits, the mod traits; Native is never
    /// a merc's and has no text).
    fn all_names() -> Vec<&'static str> {
        let mods = (0..=255u8).filter_map(|p| ja1logic::perks::mod_trait(p).map(|t| t.0));
        let mut v: Vec<&'static str> = ja1logic::perks::RETAIL_TRAITS.iter().chain(ja1logic::perks::MOD_RETAIL_NAMES.iter())
            .copied().chain(mods).filter(|n| !n.is_empty() && *n != "Native").collect();
        v.push("Roach Motel"); // no trait of one merc (Insert #17197 part 4)
        v.sort();
        v.dedup();
        v
    }

    const TRAIT_MAX_LINES: usize = 7;

    fn text(name: &str) -> TraitText {
        trait_text(name, &ja1logic::perks::trait_card(name))
    }

    /// Insert #14651 todo 4 length guard: every trait text wraps to at most TRAIT_MAX_LINES lines of TRAIT_CELLS
    /// characters, the first line starts with the yellow "NAME:" part. The Insert said 6, but its own mock D wraps
    /// KNIFE SURGEON to 7 lines (the text stays, Insert #14653), so the guard is 7.
    #[test]
    fn trait_text_length_guard() {
        for n in all_names() {
            let t = text(n);
            assert!(!ja1logic::perks::trait_card(n).is_empty(), "{n} has no text");
            assert!(t.len() <= TRAIT_MAX_LINES, "{n}: {} lines", t.len());
            assert!(t.iter().all(|(l, _)| l.len() <= TRAIT_CELLS), "{n}: {t:?}");
            assert_eq!(t[0].1, n.len() + 1, "{n}");
            assert!(t.iter().skip(1).all(|l| l.1 == 0));
            // Insert #14891: the Rank II / III name and card keep the same limits.
            for rank in [2u8, 3] {
                let label = ja1logic::perks::rank_label(n, rank);
                let t = trait_text(&label, &ja1logic::perks::trait_card_rank(n, rank));
                assert!(t.len() <= TRAIT_MAX_LINES, "{label}: {} lines", t.len());
                assert!(t.iter().all(|(l, _)| l.len() <= TRAIT_CELLS), "{label}: {t:?}");
                assert_eq!(t[0].1, label.len() + 1, "{label}");
            }
        }
    }

    /// Insert #14651 todo 4 test guard: for every profile and retail personality, merc_perks on (mod trait + mod name,
    /// Pacifist replaces) and off (guide name), perk_display show, with the most stat rows the tip can have (penalty
    /// rows, the AP cause row, a TRAIT row per trait, a DRAW or DOSE row), every text is kept (none dropped today)
    /// and the block ends at or above TRAIT_LAST_ROW, under the tip or in the left box.
    #[test]
    fn trait_tip_place_guard() {
        let base = stat_rows(&[9, 20, 5, 5, -30, 30, 60], &[1, 1, 1]).len();
        let mut lefts = 0;
        for p in 0..=255u8 {
            for pers in (1..9usize).filter(|&k| k != 7) {
                for on in [true, false] {
                    let m = if on { ja1logic::perks::mod_trait(p) } else { None };
                    let mut names: Vec<&str> = m.iter().map(|t| t.0).collect();
                    let r = if on { ja1logic::perks::MOD_RETAIL_NAMES[pers] } else { ja1logic::perks::RETAIL_TRAITS[pers] };
                    if !m.map(|t| t.1).unwrap_or(false) {
                        names.push(r);
                    }
                    let traits: Vec<TraitText> = names.iter().map(|n| text(n)).collect();
                    let rows = base + 1 + names.len() + 1;
                    let (left, kept) = trait_tip_place(rows, &traits);
                    assert_eq!(kept, traits, "profile {p} personality {pers} on {on}: a text dropped");
                    let lines: usize = kept.iter().map(|t| t.len()).sum();
                    let end = if left { INV_TIP_TOP + trait_text_h(lines) + 2 } else { INV_TIP_Y + stat_ext(rows) + trait_text_h(lines) + 2 };
                    assert!(end <= TRAIT_LAST_ROW, "profile {p} personality {pers} on {on}: ends at {end}");
                    lefts += left as usize;
                }
            }
        }
        assert!(lefts > 0, "the left box never opens with the most rows");
    }

    /// Insert #14651 todo 4 draw guard: a trait whose whole text does not fit is left out (never half a text), the
    /// others stay; a short tip keeps the texts under it.
    #[test]
    fn trait_tip_drops_whole_texts() {
        let t = |n: usize| -> TraitText { (0..n).map(|i| (format!("L{i}"), 0)).collect() };
        assert_eq!(trait_tip_place(2, &[t(2)]), (false, vec![t(2)]));
        assert_eq!(trait_tip_place(2, &[]), (false, vec![]));
        // left box: 18 + 3 + 7 n + 2 + 2 <= 179 -> n <= 22
        assert_eq!(trait_tip_place(10, &[t(20), t(3), t(2)]), (true, vec![t(20), t(2)]));
        assert_eq!(trait_tip_place(10, &[t(23)]), (true, vec![]));
    }

    /// Insert #14653: every trait text uses only glyphs JA_SMALL.FNT draws or the glyphs.rs extras; each line fits
    /// the tip's text width (x 178..262).
    #[test]
    fn trait_text_glyph_guard() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe) = (root.join("rom/JA1.gog"), root.join("build/game113b/JA.EXE"));
        if !iso.exists() || !exe.exists() {
            return;
        }
        let (iso, exe) = (iso.to_str().unwrap(), exe.to_str().unwrap());
        let (c, d) = (crate::common(iso).unwrap(), panel_data(iso, exe).unwrap());
        let mut t0 = c.remap[0];
        let mut bad = Vec::new();
        for n in all_names() {
            for (l, _) in text(n) {
                for b in l.bytes().filter(|&b| b != b' ') {
                    let mut buf = vec![0u8; (PW * PH) as usize];
                    let mut p = Painter { d: &d, buf: &mut buf, table0: &mut t0, table29: table29(&c) };
                    crate::helpcard::mod_text(&mut p, &[b as char].iter().collect::<String>(), 20, 20, CARD_TAN, 0);
                    if !buf.contains(&CARD_TAN) {
                        bad.push(format!("{n}: '{}'", b as char));
                    }
                }
                let mut buf = vec![0u8; (PW * PH) as usize];
                let mut p = Painter { d: &d, buf: &mut buf, table0: &mut t0, table29: table29(&c) };
                let end = crate::helpcard::mod_text(&mut p, &l, 178, 60, CARD_TAN, 7);
                assert!(end <= 263, "{n}: '{l}' ends at {end}");
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    /// Plan D part 4 (b): with ui_revamp every slot reads the left layout; mod off = the record's byte.
    #[test]
    fn slot_column_left_with_the_mod() {
        assert_eq!([slot_column_in(true, 0), slot_column_in(true, 1), slot_column_in(true, 7)], [0, 0, 0]);
        assert_eq!([slot_column_in(false, 0), slot_column_in(false, 1), slot_column_in(false, 7)], [0, 1, 7]);
        assert_eq!(slot_side(0)[0], (14, 3));
    }
}

#[cfg(test)]
mod mark_hover_tests {
    /// Insert #17281 part 5: the marks answer the mouse with the mod on, not in the full-screen view.
    #[test]
    fn the_marks_hover_only_beside_the_faces() {
        let runs = |eye| [0, 1, 2, 3].map(|o| super::mark_hover_runs(eye, o));
        assert_eq!((runs(true), runs(false)), ([true, true, false, false], [false; 4]));
    }
}
