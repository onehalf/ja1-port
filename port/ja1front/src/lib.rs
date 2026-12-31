//! ja1front: clean-room front-end, step 3a. Loads one tactical sector from the original files (CD image + JA.EXE)
//! and draws its static scene as docs/spec/tactical_map.md says. Library part with a C interface; the `ja1front`
//! binary (feature `gui`) shows it in an SDL2 window.

// Insert #16326 part 3: the std print macros panic when the write fails (a terminal or a launcher that went away), so
// this crate and the program (main.rs, setupwin.rs) use these under the same names: a failed write is ignored.
#[macro_export]
macro_rules! print {
    ($($t:tt)*) => { $crate::crashlog::out_text(::std::format_args!($($t)*)) };
}
#[macro_export]
macro_rules! println {
    () => { $crate::crashlog::out_text(::std::format_args!("\n")) };
    ($($t:tt)*) => { $crate::crashlog::out_text(::std::format_args!("{}\n", ::std::format_args!($($t)*))) };
}
#[macro_export]
macro_rules! eprint {
    ($($t:tt)*) => { $crate::crashlog::err_text(::std::format_args!($($t)*)) };
}
#[macro_export]
macro_rules! eprintln {
    () => { $crate::crashlog::err_text(::std::format_args!("\n")) };
    ($($t:tt)*) => { $crate::crashlog::err_text(::std::format_args!("{}\n", ::std::format_args!($($t)*))) };
}

pub mod aim;
pub mod datacache;
pub mod tz;
pub mod savewrite;
pub mod exitsave;
pub mod version;
pub mod fix113b;
pub mod dgvoice;
pub mod barks;
pub mod spellfix;
pub mod enemyrow;
pub mod dgconvert;
pub mod aimgrid;
pub mod tactkeys;
pub mod guardopen;
pub mod invextra;
pub mod slotmouse;
pub mod assign;
pub mod balloon;
pub mod debugkeys;
pub mod debugpage;
pub mod battlebox;
pub mod assign_items;
pub mod ctlpanel;
pub mod quicksave;
pub mod quickkeep;
pub mod setupcheat;
pub mod replaypic;
pub mod cursor;
pub mod data;
pub mod dayend;
pub mod confirm;
pub mod config;
pub mod setup;
pub mod gamecfg;
pub mod games;
pub mod drag;
pub mod dayloop;
pub mod daylog;
pub mod dgsave;
pub mod shotkeep;
pub mod sidesave;
pub mod perksave;
pub mod dostime;
pub mod testinput;
pub mod enter;
pub mod events;
pub mod eventlog;
pub mod record;
pub mod restorelist;
pub mod crashlog;
pub mod ending;
pub mod eod;
pub mod faceanim;
pub mod fm;
pub mod sunrise;
pub mod switchbox;
pub mod flc;
pub mod focus;
pub mod host;
pub mod ammoart;
pub mod gunart;
pub mod invdraw;
pub mod invscreen;
pub mod island;
pub mod mappanel;
pub mod mapui;
pub mod menu;
pub mod mickyui;
pub mod mouselimit;
pub mod msgbox;
pub mod office;
pub mod iso;
pub mod iteminfo;
pub mod sanim;
pub mod tilepopup;
pub mod panel;
pub mod progview;
pub mod menubar;
pub mod uirevamp;
pub mod mapdesk;
pub mod guardwin;
pub mod gunsave;
pub mod holdhint;
pub mod glyphs;
pub mod helpcard;
pub mod pause;
pub mod payroll;
pub mod popup;
pub mod question;
pub mod salary;
pub mod sab;
pub mod play;
pub mod pointer;
pub mod dosmouse;
pub mod startup;
pub mod render;
pub mod saveslots;
pub mod screen;
pub mod shotpic;
pub mod hitnum;
pub mod sighting;
pub mod wipe;
pub mod soldier;
pub mod logout;
pub mod looks;
pub mod music;
pub mod mute;
pub mod newpics;
pub mod newtiles;
pub mod sound;
pub mod strips;
pub mod viewmode;
pub mod overview;
pub mod sprite;
pub mod offsetbank;
pub mod travprompt;
pub mod world;
pub mod xpcount;
pub mod ffi;

use data::{load_palette_in, Common, ExeTables, Tileset};
use iso::Iso;
use render::{Scene, MAP, MAX_COLS};
use soldier::SoldierBank;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

// The library's C entry points (ja1_enter_sector) come from this crate.
use ja1logic as _;

pub const E_ARG: i32 = -1;
pub const E_SECTOR: i32 = -2;
pub const E_VIEW: i32 = -3;
pub const E_FILE: i32 = -4;
pub const E_PANIC: i32 = -5;

#[derive(Default)]
struct Cache {
    common: HashMap<String, Arc<Common>>,
    exe: HashMap<String, Arc<ExeTables>>,
    tilesets: HashMap<(String, u8), Arc<Tileset>>,
    soldier_bank: HashMap<String, Arc<SoldierBank>>,
    look_banks: HashMap<(String, looks::Shape, looks::Cut), Arc<SoldierBank>>,
    look_colours: HashMap<String, Arc<looks::Colours>>,
    look_tops: HashMap<(String, looks::Look, Option<looks::Hat>, bool), Arc<looks::HatLayer>>,
    fx_sheets: HashMap<String, Arc<render::FxSheets>>,
    worlds: HashMap<String, Arc<world::World>>,
    world_files: HashMap<String, Arc<(Vec<u8>, Vec<u8>)>>,
}

fn cache() -> &'static Mutex<Cache> {
    static C: OnceLock<Mutex<Cache>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(Cache::default()))
}

fn lock() -> std::sync::MutexGuard<'static, Cache> {
    cache().lock().unwrap_or_else(|e| e.into_inner())
}

/// The JA.EXE of the game folder that this program plays (`set_game_exe`, at the start by main); None = CD files only.
fn game_exe() -> Option<String> {
    GAME_EXE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

static GAME_EXE: Mutex<Option<String>> = Mutex::new(None);

/// The game folder (the folder of `exe`) whose DAT\TERRAIN.DAT and DAT\JAGGED.DAT `common` reads before the CD, as
/// OpenCDFile 0x38304 does: a `./t mapgen --game-folder` map plays in the port.
pub fn set_game_exe(exe: &str) {
    *GAME_EXE.lock().unwrap_or_else(|e| e.into_inner()) = Some(exe.to_string());
}

/// DAT\JAGGED.DAT of the game folder of `exe` (the CD file where the folder has none), as OpenCDFile 0x38304 reads it.
pub fn jagged_dat(iso_path: &str, exe: &str) -> std::io::Result<Vec<u8>> {
    crate::iso::game_file(Some(exe), &mut Iso::open(iso_path)?, "DAT\\JAGGED.DAT")
}

/// DAT\EXPLODE.DAT in the same order (LoadExplodeDat 0x33BD4 opens it with OpenCDFile 0x38304); None = not there.
pub fn explode_dat(iso_path: &str, exe: &str) -> Option<Vec<u8>> {
    crate::iso::game_file(Some(exe), &mut Iso::open(iso_path).ok()?, "DAT\\EXPLODE.DAT").ok()
}

/// TERRAIN.DAT + JAGGED.DAT data of the game folder of `set_game_exe` (CD files where the folder has none).
pub fn common(iso_path: &str) -> Result<Arc<Common>, i32> {
    common_in(iso_path, game_exe().as_deref())
}

/// `common` with the game folder of `exe` (None = CD files only), cached per CD image and folder.
pub fn common_in(iso_path: &str, exe: Option<&str>) -> Result<Arc<Common>, i32> {
    let key = format!("{}\u{0}{}", iso_path, exe.unwrap_or(""));
    if let Some(c) = lock().common.get(&key) {
        return Ok(c.clone());
    }
    let mut iso = Iso::open(iso_path).map_err(|_| E_FILE)?;
    let c = Arc::new(Common::load_in(&mut iso, exe).map_err(|_| E_FILE)?);
    lock().common.insert(key, c.clone());
    Ok(c)
}

/// A world loaded from a save (the `--world` path), cached: the diff tests call it once per case.
pub fn world(iso_path: &str, exe_path: &str, save_path: &str) -> Result<Arc<world::World>, i32> {
    let key = format!("{}\u{0}{}\u{0}{}", iso_path, exe_path, save_path);
    if let Some(w) = lock().worlds.get(&key) {
        return Ok(w.clone());
    }
    let w = Arc::new(world::World::load(iso_path, exe_path, save_path).map_err(|_| E_FILE)?);
    lock().worlds.insert(key, w.clone());
    Ok(w)
}

/// JA.EXE and DAT/JAGGED.DAT, cached: the day-save load test feeds many saves through the same files.
pub(crate) fn world_files(iso_path: &str, exe_path: &str) -> Result<Arc<(Vec<u8>, Vec<u8>)>, i32> {
    let key = format!("{}\u{0}{}", iso_path, exe_path);
    if let Some(f) = lock().world_files.get(&key) {
        return Ok(f.clone());
    }
    let exe = crate::datacache::read(exe_path).map_err(|_| E_FILE)?;
    let jagged = jagged_dat(iso_path, exe_path).map_err(|_| E_FILE)?;
    let f = Arc::new((exe, jagged));
    lock().world_files.insert(key, f.clone());
    Ok(f)
}

pub fn soldier_bank(iso_path: &str) -> Result<Arc<SoldierBank>, i32> {
    if let Some(c) = lock().soldier_bank.get(iso_path) {
        return Ok(c.clone());
    }
    let mut iso = Iso::open(iso_path).map_err(|_| E_FILE)?;
    let b = Arc::new(SoldierBank::load(&mut iso).map_err(|_| E_FILE)?);
    lock().soldier_bank.insert(iso_path.to_string(), b.clone());
    Ok(b)
}

/// The SH.DAT bank of a merc look (looks.rs), built at the first use and then kept. The game body with the short cut is
/// the SH.DAT bank itself.
pub fn look_bank(iso_path: &str, shape: looks::Shape, cut: looks::Cut) -> Result<Arc<SoldierBank>, i32> {
    let game = soldier_bank(iso_path)?;
    if (shape, cut) == (looks::Shape::Average, looks::Cut::Short) {
        return Ok(game);
    }
    let key = (iso_path.to_string(), shape, cut);
    if let Some(b) = lock().look_banks.get(&key) {
        return Ok(b.clone());
    }
    let b = Arc::new(looks::build(&game, shape, cut));
    lock().look_banks.insert(key, b.clone());
    Ok(b)
}

/// The colour maps of the merc looks, from the palette of tileset 0 and the remap tables of the CD (a look keeps its
/// colours with a changed game folder).
pub fn look_colours(iso_path: &str) -> Result<Arc<looks::Colours>, i32> {
    if let Some(c) = lock().look_colours.get(iso_path) {
        return Ok(c.clone());
    }
    let mut iso = Iso::open(iso_path).map_err(|_| E_FILE)?;
    let pal = load_palette_in(&mut iso, 0, None).map_err(|_| E_FILE)?;
    let c = Arc::new(looks::Colours::new(&pal, &common_in(iso_path, None)?.remap));
    lock().look_colours.insert(iso_path.to_string(), c.clone());
    Ok(c)
}

/// The bank and the colour map of a merc look; None = a file does not load, the soldier keeps the game's body.
pub fn look_art(iso_path: &str, want: &soldier::LookWanted) -> Option<soldier::LookArt> {
    let look = want.look;
    let bank = look_bank(iso_path, look.shape, look.cut).ok()?;
    let map = *look_colours(iso_path).ok()?.map(look.skin, look.hair);
    // no merc has both a hat and long hair
    let top = want.hat.is_some() || look.cut == looks::Cut::Long;
    let hat = if top { look_top(iso_path, look, want.hat, want.selected).ok() } else { None };
    Some(soldier::LookArt { bank, map, hat })
}

/// The pixels on top of a merc look over every frame: the hat (looks/hats.rs), or with no hat the soft long hair (looks/hair.rs), built at the first use and then kept: one layer for the
/// outfit table of the merc, one for his table when he is selected (+ 8).
pub fn look_top(iso_path: &str, look: &looks::Look, hat: Option<looks::Hat>, selected: bool) -> Result<Arc<looks::HatLayer>, i32> {
    let key = (iso_path.to_string(), *look, hat, selected);
    if let Some(l) = lock().look_tops.get(&key) {
        return Ok(l.clone());
    }
    let bank = look_bank(iso_path, look.shape, look.cut)?;
    let mut iso = Iso::open(iso_path).map_err(|_| E_FILE)?;
    let pal = load_palette_in(&mut iso, 0, None).map_err(|_| E_FILE)?;
    let table = looks::outfit_table(look.colour) + if selected { 8 } else { 0 };
    let shown = looks::shown_colours(look_colours(iso_path)?.map(look.skin, look.hair), &common_in(iso_path, None)?.remap[table as usize]);
    let l = Arc::new(match hat {
        Some(hat) => looks::hat_layer(&bank, hat, &shown, &pal),
        None => looks::hair_layer(&bank, look.hair, &shown, &pal),
    });
    lock().look_tops.insert(key, l.clone());
    Ok(l)
}

/// The mod `merc_looks` (Insert #16906, live): the A.I.M. mercs have their own bodies, haircuts and colours.
pub fn merc_looks_on() -> bool {
    config::on(config::MERC_LOOKS)
}

/// The effect pictures (combat.md "Drawing the effect records") of the MAIN.DAT beside JA.EXE.
pub fn fx_sheets(exe_path: &str) -> Result<Arc<render::FxSheets>, i32> {
    if let Some(c) = lock().fx_sheets.get(exe_path) {
        return Ok(c.clone());
    }
    let f = Arc::new(render::FxSheets::load(exe_path).map_err(|_| E_FILE)?);
    lock().fx_sheets.insert(exe_path.to_string(), f.clone());
    Ok(f)
}

pub fn exe_tables(exe_path: &str) -> Result<Arc<ExeTables>, i32> {
    if let Some(c) = lock().exe.get(exe_path) {
        return Ok(c.clone());
    }
    let e = Arc::new(ExeTables::load(exe_path).map_err(|_| E_FILE)?);
    lock().exe.insert(exe_path.to_string(), e.clone());
    Ok(e)
}

/// The tile bank, palette and table 28 of `tileset`: the game folder's files first (`set_game_exe`, Insert #16013 part
/// 5: a `./t mapgen --dg` folder), cached per CD image and folder.
pub fn tileset_data(iso_path: &str, tileset: u8) -> Result<Arc<Tileset>, i32> {
    let exe = game_exe();
    let key = (format!("{}\u{0}{}", iso_path, exe.as_deref().unwrap_or("")), tileset);
    if let Some(t) = lock().tilesets.get(&key) {
        return Ok(t.clone());
    }
    let c = common(iso_path)?;
    let mut iso = Iso::open(iso_path).map_err(|_| E_FILE)?;
    let t = Arc::new(Tileset::load_in(&mut iso, &c, tileset, exe.as_deref()).map_err(|_| E_FILE)?);
    lock().tilesets.insert(key, t.clone());
    Ok(t)
}

pub fn sector_tileset(iso_path: &str, sector: i32) -> Result<u8, i32> {
    if !(1..=60).contains(&sector) {
        return Err(E_SECTOR);
    }
    Ok(common(iso_path)?.tileset(sector as usize))
}

/// The 8-bit RGB palette of a tileset (0..9).
pub fn palette(iso_path: &str, tileset: i32) -> Result<[u8; 768], i32> {
    if !(0..=9).contains(&tileset) {
        return Err(E_ARG);
    }
    let exe = game_exe();
    if let Some(t) = lock().tilesets.get(&(format!("{}\u{0}{}", iso_path, exe.as_deref().unwrap_or("")), tileset as u8)) {
        return Ok(t.palette);
    }
    let mut iso = Iso::open(iso_path).map_err(|_| E_FILE)?;
    load_palette_in(&mut iso, tileset as u8, exe.as_deref()).map_err(|_| E_FILE)
}

/// The view with top-left tile (c0, r0): 16*cols x 14*rows palette indexes, row-major.
pub fn render_view(iso_path: &str, exe_path: &str, sector: i32, c0: i32, r0: i32, cols: i32, rows: i32) -> Result<Vec<u8>, i32> {
    if !(1..=60).contains(&sector) {
        return Err(E_SECTOR);
    }
    // SPEC GAP: the spec only describes a 14 x 12 window inside the map. Accepted here: any window that lies on the
    // map and fits the 384 x 854 back buffer (cols 1..22, rows 1..56).
    if cols < 1 || cols > MAX_COLS || rows < 1 || rows > MAP || c0 < 0 || r0 < 0 || c0 + cols > MAP || r0 + rows > MAP {
        return Err(E_VIEW);
    }
    let c = common(iso_path)?;
    let e = exe_tables(exe_path)?;
    let t = tileset_data(iso_path, c.tileset(sector as usize))?;
    let scene = Scene { common: &c, exe: &e, ts: &t, sector: sector as usize, c0, r0, cols, rows, tilemap: None, soldiers: None, cursor: None, lines: Vec::new(), portraits: None, fx: None, shadows: true, roofs: crate::debugkeys::roofs() != 0, dark: None, ground: None };
    Ok(scene.window())
}

pub(crate) fn check_view(c0: i32, r0: i32, cols: i32, rows: i32) -> Result<(), i32> {
    if cols < 1 || cols > MAX_COLS || rows < 1 || rows > MAP || c0 < 0 || r0 < 0 || c0 + cols > MAP || r0 + rows > MAP {
        return Err(E_VIEW);
    }
    Ok(())
}


pub use ffi::*;

#[cfg(test)]
mod tests {
    use super::*;

    /// OpenCDFile 0x38304 order: a game folder TERRAIN.DAT (a `./t mapgen --game-folder` map) wins over the CD
    /// file; without a folder file, or with no folder, the CD data stays.
    #[test]
    fn common_reads_the_game_folder_terrain_first() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let iso = root.join("rom/JA1.gog");
        if !iso.exists() {
            return;
        }
        let iso = iso.to_str().unwrap();
        let cd = common_in(iso, None).unwrap();
        let dir = std::env::temp_dir().join(format!("ja1_common_folder_{}", std::process::id()));
        std::fs::create_dir_all(dir.join("DAT")).unwrap();
        let exe = dir.join("JA.EXE");
        std::fs::write(&exe, b"").unwrap();
        let exe = exe.to_str().unwrap().to_string();
        // No TERRAIN.DAT in the folder: the CD record.
        let none = common_in(iso, Some(&exe)).unwrap();
        assert_eq!(none.tile(39, 10, 20), cd.tile(39, 10, 20));
        let mut terrain = cd.terrain.clone();
        let k = 20 * 56 + 10;
        let at = 38 * data::RECORD + (data::TILES - 1 - k) * 5;
        terrain[at] ^= 0x55;
        terrain[38 * data::RECORD + data::TILES * 5] ^= 1;
        std::fs::write(dir.join("DAT/TERRAIN.DAT"), &terrain).unwrap();
        // A second folder name: the cache key holds the folder.
        let dir2 = dir.join("b");
        std::fs::create_dir_all(dir2.join("DAT")).unwrap();
        std::fs::write(dir2.join("JA.EXE"), b"").unwrap();
        std::fs::write(dir2.join("DAT/TERRAIN.DAT"), &terrain).unwrap();
        let exe2 = dir2.join("JA.EXE").to_str().unwrap().to_string();
        let gen = common_in(iso, Some(&exe2)).unwrap();
        assert_eq!(gen.tile(39, 10, 20)[0], cd.tile(39, 10, 20)[0] ^ 0x55);
        assert_eq!(gen.tileset(39), cd.tileset(39) ^ 1);
        assert_eq!(gen.tile(38, 10, 20), cd.tile(38, 10, 20));
        assert_eq!(gen.tile(40, 10, 20), cd.tile(40, 10, 20));
        assert_eq!(gen.remap, cd.remap);
        assert_eq!(common_in(iso, None).unwrap().tile(39, 10, 20), cd.tile(39, 10, 20));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// OpenCDFile 0x38304 order for DAT\JAGGED.DAT too: the game folder file (any case) wins, else the CD file.
    #[test]
    fn jagged_dat_reads_the_game_folder_first() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let iso = root.join("rom/JA1.gog");
        if !iso.exists() {
            return;
        }
        let iso = iso.to_str().unwrap();
        let cd = Iso::open(iso).unwrap().read("DAT/JAGGED.DAT").unwrap();
        let dir = std::env::temp_dir().join(format!("ja1_jagged_folder_{}", std::process::id()));
        std::fs::create_dir_all(dir.join("dat")).unwrap();
        let exe = dir.join("JA.EXE");
        std::fs::write(&exe, b"").unwrap();
        let exe = exe.to_str().unwrap();
        assert_eq!(jagged_dat(iso, exe).unwrap(), cd);
        let mut own = cd.clone();
        own[184] ^= 0x5A;
        std::fs::write(dir.join("dat/jagged.dat"), &own).unwrap();
        assert_eq!(jagged_dat(iso, exe).unwrap(), own);
        // DAT\EXPLODE.DAT (Insert #16131 part 2): the same order.
        assert_eq!(explode_dat(iso, exe), Iso::open(iso).unwrap().read("DAT/EXPLODE.DAT").ok());
        std::fs::write(dir.join("dat/explode.dat"), b"own table").unwrap();
        assert_eq!(explode_dat(iso, exe).unwrap(), b"own table");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// C callers read any value below 0 as an error and any other value as a result: every error code is negative
    /// and each one is different.
    #[test]
    fn error_codes_are_negative_and_distinct() {
        let codes = [E_ARG, E_SECTOR, E_VIEW, E_FILE, E_PANIC];
        assert!(codes.iter().all(|&c| c < 0));
        for (i, a) in codes.iter().enumerate() {
            assert!(codes[i + 1..].iter().all(|b| b != a));
        }
    }

    /// The view checks come before any file is read: a window off the map is E_VIEW, the whole map height is valid.
    #[test]
    fn view_bounds() {
        assert_eq!(render_view("", "", 1, -1, 0, 14, 12), Err(E_VIEW));
        assert_eq!(render_view("", "", 1, 0, -1, 14, 12), Err(E_VIEW));
        assert_eq!(render_view("", "", 1, 0, 0, 14, 57), Err(E_VIEW));
        assert_eq!(render_view("", "", 1, 43, 0, 14, 12), Err(E_VIEW));
        assert_eq!(check_view(0, 0, 1, 56), Ok(()));
        assert_eq!(check_view(0, 0, MAX_COLS, 56), Ok(()));
        assert_eq!(check_view(0, 1, 1, 56), Err(E_VIEW));
    }

    /// put_fields writes the quick-save field bytes into a buffer of exactly their size; one byte less is E_ARG.
    #[test]
    fn put_fields_fits_an_exact_buffer() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let (iso, exe) = (root.join("rom/JA1.gog"), root.join("build/game113b/JA.EXE"));
        if !iso.exists() || !exe.exists() {
            return;
        }
        let w = world::World::new_game(iso.to_str().unwrap(), exe.to_str().unwrap(), 0, 0).unwrap();
        let n = quicksave::field_bytes(&w).len();
        let mut buf = vec![0u8; n];
        assert_eq!(put_fields(&w, buf.as_mut_ptr(), n), n as i32);
        assert_eq!(&buf[..], &quicksave::field_bytes(&w)[..]);
        assert_eq!(put_fields(&w, buf.as_mut_ptr(), n - 1), E_ARG);
    }
}
