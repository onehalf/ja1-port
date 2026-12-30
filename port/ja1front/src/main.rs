//! `ja1-port <JA1.gog> <JA.EXE> [sector] [--png OUT]`: the static tactical view (14 x 12 tiles) in a 4x window.
//! `ja1-port <JA1.gog> <JA.EXE> --world SAVE OUT`: the world from the files (docs/spec/world_load.md sections 1-3)
//! written as the section 6 world image.
//! `ja1-port <JA1.gog> <JA.EXE> --enter SAVE SEED OUT`: load, enter the save's sector (section 4, the front-end as
//! host: section 7), write the world image to OUT and print `seed S draws D`.
//! `ja1-port <JA1.gog> <JA.EXE> --play SAVE [SEED] [--png OUT]`: enter the sector and show it with its soldiers;
//! the window runs the sector (section 8: 10 ms ticks; per pass frame, update end, fuses; left click = shoot or
//! walk, keys 1..8 = choose a merc, D = end turn, I = the inventory screen).
//! `ja1-port <JA1.gog> <JA.EXE> --walk SAVE SEED SLOT TILE TICKS OUT`: section 8 "Test command".
//! `ja1-port <JA1.gog> <JA.EXE> --script SAVE SEED SCRIPT OUT`: section 8 "Play script" (no window, no real time).
//! `ja1-port <JA1.gog> <JA.EXE> --save-copy SAVE OUT`: the world from the files, written at once as a day save
//! (section 10); OUT equals SAVE except the sector reset.
//! `--png`, `--world`, `--enter`, `--walk` and `--script` need no SDL; the window needs the `gui` feature.
// Insert #14709 part 4 (#38): a double click on ja1-port.exe opens no console window. The CLI words still print:
// `attach_console` joins the console of the shell that started the program, when there is one.
#![cfg_attr(windows, windows_subsystem = "windows")]
use ja1front::{eprint, print, println}; // a failed write is ignored (lib.rs)
use ja1front::{palette, render_view, sector_tileset};
/// The game ends: the open lines of the event log (#143) and a changed volume (ja1.cfg, Insert #14709 part 2) go out
/// first, then the process exits.
pub(crate) fn exit(code: i32) -> ! {
    ja1front::events::exit_flush(code);
    ja1front::sound::save_kept_volumes();
    ja1front::logout::exit(code)
}

pub(crate) const COLS: i32 = 14;
pub(crate) const ROWS: i32 = 12;
pub(crate) const W: u32 = 16 * COLS as u32;
pub(crate) const H: u32 = 14 * ROWS as u32;
/// The tactical screen (panel.md).
pub(crate) const SW: u32 = 320;
pub(crate) const SH: u32 = 200;
#[cfg(feature = "gui")]
pub(crate) const SCALE: u32 = 4;
#[cfg(feature = "gui")]
mod frame;
#[cfg(feature = "gui")]
mod setupwin;
mod app;
#[cfg(feature = "gui")]
pub(crate) use app::gfx::{blit, gfx, screen_pixel, wheel_down, Gfx};
#[cfg(feature = "gui")]
use app::modals::{menu_loop, menu_window, window};
#[cfg(feature = "gui")]
pub(crate) use app::play_state::play_window;
use app::script::{parse_i32, script, walk};
pub use app::gfx::grab_last;

pub(crate) fn usage() -> ! {
    ja1front::elog!("usage: ja1-port <JA1.gog> <JA.EXE> [sector 1..60] [--png OUT]");
    ja1front::elog!("       ja1-port <JA1.gog> <JA.EXE> --world SAVE OUT");
    ja1front::elog!("       ja1-port <JA1.gog> <JA.EXE> --save-copy SAVE OUT");
    ja1front::elog!("       ja1-port <JA1.gog> <JA.EXE> --new-game D Q OUT");
    ja1front::elog!("       ja1-port <JA1.gog> <JA.EXE> --enter SAVE SEED OUT");
    ja1front::elog!("       ja1-port <JA1.gog> <JA.EXE> --play SAVE [SEED] [--png OUT]");
    ja1front::elog!("       ja1-port <JA1.gog> <JA.EXE> --walk SAVE SEED SLOT TILE TICKS OUT");
    ja1front::elog!("       ja1-port <JA1.gog> <JA.EXE> --script SAVE|menu SEED SCRIPT OUT");
    ja1front::elog!("       ja1-port <JA1.gog> <JA.EXE> --serve SAVE|menu SEED LOG OUT");
    ja1front::elog!("       ja1-port <JA1.gog> <JA.EXE> --menu [SAVE_DIR]");
    ja1front::elog!("       ja1-port <JA1.gog> <JA.EXE> --setup        (play settings in ja1.cfg, then the game)");
    ja1front::elog!("       ja1-port                  (no arguments: the game found next to the program, main menu)");
    ja1front::elog!("       ja1-port --setup          (the setup screen of that game)");
    exit(2)
}

pub(crate) fn fail(what: &str, code: i32) -> ! {
    ja1front::elog!("ja1-port: {} failed (error {})", what, code);
    exit(1)
}

fn frame(iso: &str, exe: &str, sector: i32, c0: i32, r0: i32) -> (Vec<u8>, [u8; 768]) {
    let idx = render_view(iso, exe, sector, c0, r0, COLS, ROWS).unwrap_or_else(|e| fail("render", e));
    let ts = sector_tileset(iso, sector).unwrap_or_else(|e| fail("tileset", e));
    let pal = palette(iso, ts as i32).unwrap_or_else(|e| fail("palette", e));
    (idx, pal)
}

fn write_png(path: &str, idx: &[u8], pal: &[u8; 768]) -> std::io::Result<()> {
    write_png_wh(path, idx, pal, W, H)
}

pub(crate) fn write_png_wh(path: &str, idx: &[u8], pal: &[u8; 768], w: u32, h: u32) -> std::io::Result<()> {
    let f = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut enc = png::Encoder::new(f, w, h);
    enc.set_color(png::ColorType::Indexed);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_palette(pal.to_vec());
    let mut w = enc.write_header().map_err(std::io::Error::other)?;
    w.write_image_data(idx).map_err(std::io::Error::other)?;
    Ok(())
}

/// `--world SAVE OUT`: load the world (no sector entry) and write its image.
fn world(iso: &str, exe: &str, save: &str, out: &str) -> ! {
    let w = ja1front::world::World::load(iso, exe, save).unwrap_or_else(|e| {
        ja1front::elog!("ja1-port: world: {}", e);
        exit(1)
    });
    std::fs::write(out, w.image()).unwrap_or_else(|e| {
        ja1front::elog!("ja1-port: {}: {}", out, e);
        exit(1)
    });
    exit(0)
}

/// `--save-copy SAVE OUT`: load the world (no sector entry) and write it as a day save (section 10).
fn save_copy(iso: &str, exe: &str, save: &str, out: &str) -> ! {
    let w = ja1front::world::World::load(iso, exe, save).unwrap_or_else(|e| die(format!("world: {}", e)));
    std::fs::write(out, w.save_bytes()).unwrap_or_else(|e| die(format!("{}: {}", out, e)));
    exit(0)
}

/// Where the day loop writes its day saves (section 10): `JA1_SAVE_DIR`, else the directory of the loaded save
/// (`None` in the play script: it writes only when `JA1_SAVE_DIR` is set).
pub(crate) fn save_dir(save: Option<&str>) -> Option<std::path::PathBuf> {
    save_dir_of(std::env::var("JA1_SAVE_DIR").ok(), save)
}

/// `save_dir` with the value of `JA1_SAVE_DIR` given.
pub(crate) fn save_dir_of(env: Option<String>, save: Option<&str>) -> Option<std::path::PathBuf> {
    match (env, save) {
        (Some(d), _) if !d.is_empty() => Some(d.into()),
        (_, Some(s)) => Some(std::path::Path::new(s).parent().map(|p| p.to_path_buf()).filter(|p| !p.as_os_str().is_empty()).unwrap_or(".".into())),
        _ => None,
    }
}

/// The game folder of a start with no paths. Searched in this order, each with its subfolders two levels down (so a
/// whole GOG folder dropped in works): JA1_GAME_DIR, the `game` folder beside the program, the program's folder, the
/// working folder; then the program's parent folder; then the usual GOG install folders (GOG Galaxy and the GOG
/// installer on Windows, Heroic and `~/GOG Games` elsewhere). A folder counts when it holds the CD image JA1.gog and
/// JA.EXE (any letter case), as a GOG install does.
fn find_game() -> Result<(String, String), String> {
    use std::path::PathBuf;
    let mut roots: Vec<(PathBuf, u32)> = Vec::new();
    // Insert #14698 B2: every found path is absolute (the no-argument start changes folder after this search).
    let cwd = std::env::current_dir().ok();
    if let Some(d) = std::env::var_os("JA1_GAME_DIR") {
        let d = PathBuf::from(d);
        roots.push((match &cwd {
            Some(c) if d.is_relative() => c.join(d),
            _ => d,
        }, 2));
    }
    let me = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf()));
    if let Some(d) = &me {
        roots.push((d.join("game"), 2));
        roots.push((d.clone(), 2));
    }
    if let Some(d) = cwd {
        roots.push((d, 2));
    }
    if let Some(p) = me.as_ref().and_then(|d| d.parent()) {
        roots.push((p.to_path_buf(), 0));
    }
    for v in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Some(d) = std::env::var_os(v) {
            roots.push((PathBuf::from(d).join("GOG Galaxy").join("Games"), 1));
        }
    }
    let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    roots.push((PathBuf::from(format!("{}\\", drive)).join("GOG Games"), 1));
    if let Some(h) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        let h = PathBuf::from(h);
        roots.push((h.join("GOG Games"), 1));
        roots.push((h.join("Games").join("Heroic"), 1));
    }
    let mut seen = std::collections::HashSet::new();
    roots.retain(|(d, _)| seen.insert(d.clone()));
    for (d, depth) in &roots {
        if let Some(found) = scan_game(d, *depth) {
            return Ok(found);
        }
    }
    let list: Vec<String> = roots.iter().filter(|(_, n)| *n == 2).map(|(d, _)| format!("  {}", d.display())).collect();
    Err(format!(
        "No Jagged Alliance game files found.\n\nCopy your GOG Jagged Alliance folder (the one with JA1.gog and JA.EXE) \
         into the \"game\" folder beside this program, then start it again.\n\nOther ways: set JA1_GAME_DIR to that \
         folder, or start\n  ja1-port <JA1.gog> <JA.EXE> --menu\n\nFolders searched (with their subfolders):\n{}",
        list.join("\n")
    ))
}

/// `dir` or a subfolder down to `depth` levels (sorted by name) that holds JA1.gog and JA.EXE.
fn scan_game(dir: &std::path::Path, depth: u32) -> Option<(String, String)> {
    if let (Some(iso), Some(exe)) = (find_file(dir, "ja1.gog"), find_file(dir, "ja.exe")) {
        return Some((iso, exe));
    }
    if depth == 0 {
        return None;
    }
    let mut subs: Vec<std::path::PathBuf> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    subs.sort();
    subs.iter().find_map(|s| scan_game(s, depth - 1))
}

/// The path of the file `name` (lower case) in `dir`, in any letter case.
fn find_file(dir: &std::path::Path, name: &str) -> Option<String> {
    std::fs::read_dir(dir).ok()?.flatten().find_map(|e| {
        let p = e.path();
        (p.is_file() && e.file_name().to_string_lossy().to_lowercase() == name).then(|| p.to_string_lossy().into_owned())
    })
}

/// No game files: the message on stderr and, with a window, in a message box (a double-click has no terminal).
fn no_game(msg: String) -> ! {
    ja1front::elog!("ja1-port: {}", msg);
    #[cfg(feature = "gui")]
    {
        use sdl2::messagebox::{show_simple_message_box, MessageBoxFlag};
        let _ = show_simple_message_box(MessageBoxFlag::ERROR, "JA1 port", &msg, None);
    }
    exit(1)
}

/// Insert #14698 B1: an unknown JA.EXE stops the start with a box that names the file; GOG 1.13 starts with one stderr
/// line (Insert #14729: the 1.13b data fix applies as the files are read, the setup screen shows no note).
fn version_gate(exe: &str) {
    // OpenCDFile 0x38304: the game folder of this JA.EXE comes before the CD for TERRAIN.DAT / JAGGED.DAT too.
    ja1front::set_game_exe(exe);
    match ja1front::version::check(std::path::Path::new(exe)) {
        ja1front::version::Version::Unknown(t) => no_game(t),
        ja1front::version::Version::Gog113 => ja1front::elog!("version 1.13: 1.13b data fix applied"),
        ja1front::version::Version::B113b => {}
    }
}

pub(crate) fn die(msg: String) -> ! {
    ja1front::elog!("ja1-port: {}", msg);
    exit(1)
}

fn parse_seed(s: &str) -> u32 {
    s.parse().unwrap_or_else(|_| usage())
}

/// `--enter SAVE SEED OUT`: world_load.md section 7 "Test command".
fn enter(iso: &str, exe: &str, save: &str, seed: u32, out: &str) -> ! {
    let e = ja1front::enter::enter(iso, exe, save, seed).unwrap_or_else(|m| die(m));
    std::fs::write(out, e.world.image()).unwrap_or_else(|m| die(format!("{}: {}", out, m)));
    println!("seed {} draws {}", e.seed, e.draws);
    exit(0)
}

/// `--play SAVE [SEED] [--png OUT]`: section 7 "Viewer", in the tactical screen (panel.md: the 8 merc slots and the
/// map view at (48, 14)).
fn play(iso: &str, exe: &str, save: &str, seed: u32, png_out: Option<String>) -> ! {
    ja1front::record::start(exe, &format!("save {}", save));
    let mut e = ja1front::enter::enter(iso, exe, save, seed).unwrap_or_else(|m| die(m));
    let (c0, r0) = ja1front::enter::view_tile(&e.world);
    let ts = e.tileset;
    let title = format!("ja1front: sector {} (cur_sector {})", e.world.cur_sector as i32 + 1, e.world.cur_sector);
    let pal = palette(iso, ts as i32).unwrap_or_else(|c| fail("palette", c));
    let mut screen = ja1front::screen::Screen::new(iso, exe, &mut e.world).unwrap_or_else(|c| fail("faces", c));
    if let Some(out) = png_out {
        // Check aid: JA1_HOLD=K shows the screen while the left button is held on the bar area of slot K.
        let mut hold = None;
        if let Ok(k) = std::env::var("JA1_HOLD") {
            use ja1front::screen::{popup_press, slot_origin, spot, Spot};
            let k: usize = k.parse().unwrap_or_else(|_| usage());
            let (sx, sy) = slot_origin(k.min(7));
            let (bx, by) = if ja1front::panel::slot_column(e.world.soldiers[k.min(7) * ja1front::soldier::REC + 0x180]) == 0 { (3, 4) } else { (35, 4) };
            let at = spot(&e.world.soldiers, sx + bx, sy + by, W as i32, H as i32, e.world.opt_onscreen);
            screen.hover = if let Spot::Bars(h) = at { h } else { 0xFF };
            hold = Some(popup_press(&e.world.soldiers, screen.hover, at).unwrap_or_else(|| die(format!("no popup for slot {}", k))));
        }
        let mut idx = screen_frame(iso, exe, &mut e, &mut screen, c0, r0, &mut 0, true, None);
        if let Some(k) = hold {
            screen.popup(iso, exe, &mut e.world, k, true, &mut idx).unwrap_or_else(|c| fail("popup", c));
            if ja1front::screen::stat_tips_on() {
                // #73 mod: the numbers of the card's penalty rows (ja1_stat_penalty out[0..7]).
                if let Some(p) = ja1front::screen::stat_penalty(&mut e.world, k as usize) {
                    let l = ja1front::screen::stats_lost(&e.world, k as usize);
                    let (hw, ht) = ja1front::panel::hit_shares(&p);
                    println!("stat tips {} ap {} of {} wounds {} {} tired {} {} base {} hit {} {} lost {} {} {}", k, p[0], p[1], p[2],
                             p[4], p[3], p[5], p[6], hw, ht, l[0], l[1], l[2]);
                }
            }
        }
        write_png_wh(&out, &idx, &pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", out, m)));
        exit(0)
    }
    #[cfg(feature = "gui")]
    {
        let (end, g) = play_window(iso, exe, &title, &mut e, &mut screen, &pal, c0, r0, save_dir(Some(save)), gfx(&title, iso, exe), false, false);
        if end != app::play_state::PlayEnd::Closed {
            // ending.md "Game end" step 4 (and Leave): the main menu opens.
            menu_loop(iso, exe, save_dir(Some(save)), g, Some(e.world), ja1front::world::start_seed(), end == app::play_state::PlayEnd::Resume);
        }
    }
    #[cfg(not(feature = "gui"))]
    play_window(iso, exe, &title, &mut e, &mut screen, &pal, c0, r0, save_dir(Some(save)));
    exit(0)
}

/// The cursor state to draw: during an edge drag its value and tile (cursor.md "Drag to an edge": the arrow or "no"
/// cursor shows while the left button is held).
#[cfg(feature = "gui")]
pub(crate) fn drag_cursor(mut c: ja1front::cursor::CursorState, play: &ja1front::play::Play) -> ja1front::cursor::CursorState {
    if let (Some(v), Some(d)) = (play.drag_value, play.drag) {
        c.value = v;
        c.tile = d.loop_.cursor_tile;
    }
    c
}

/// screen_frame with the play loop's blink byte, banner and overview cursor.
#[cfg(feature = "gui")]
#[allow(clippy::too_many_arguments)]
pub(crate) fn play_frame(iso: &str, exe: &str, e: &mut ja1front::enter::Entered, screen: &mut ja1front::screen::Screen, c0: i32, r0: i32,
              play: &mut ja1front::play::Play, blink_step: bool) -> Vec<u8> {
    screen.ov_cursor = Some(play.ov_cursor(&e.world));
    // cursor.md "Drag to an edge": the drag's arrow (or "no") cursor shows while the left button is held.
    let value = screen.cursor.value;
    let tile = screen.cursor.tile;
    screen.cursor = drag_cursor(screen.cursor, play);
    screen.cont = play.cont;
    let mut img = screen_frame(iso, exe, e, screen, c0, r0, &mut play.inv_blink, blink_step, play.host.banner.map(|b| (b.text, b.colour)));
    screen.cursor.value = value;
    screen.cursor.tile = tile;
    // #20 B: panel.md "Clicks on the bottom strip" step 3: a held item is the pointer (its picture and the hand).
    // HideMouse? 0x67368 takes the held item away in a hold (`held_gone`).
    // Insert #15513 part 2 (fault a): on the ui_revamp canvas the held item follows the canvas pointer (frame.rs
    // `set_wide_held`), not the 1.13b mouse pixel of the 320 x 200 frame.
    let wide_held = frame::wide_src_layout().is_some();
    if wide_held {
        let px = if play.held_off { None } else { ja1front::pointer::held_picture_px(iso, exe, &e.world).unwrap_or_else(|c| fail("pointer", c)) };
        frame::set_wide_held(px);
    } else {
        frame::set_wide_held(None);
        if !play.held_off {
            // Plan D part 4 (a): no held item in the 1.13b frame for a map point outside the 1.13b view.
            if let Some((hx, hy)) = play.mouse_px.frame() {
                ja1front::pointer::held_on_screen(iso, exe, &e.world, &mut img, hx, hy)
                    .unwrap_or_else(|c| fail("pointer", c));
            }
        }
    }
    img
}

/// The start or the end of a hold for the held item: a held item is the pointer, so HideMouse? 0x67368 (mouse off the map)
/// restores the picture under it, and the frames of the hold do not show it. stderr `held gone N` with an item on the cursor.
#[cfg(feature = "gui")]
pub(crate) fn held_gone(play: &mut ja1front::play::Play, w: &ja1front::world::World, gone: bool) {
    if ja1front::pointer::held_is_pointer(w.held[0]) && play.held_off != gone {
        ja1front::elog!("held gone {}", gone as u8);
    }
    play.held_off = gone;
}

/// cursor.md "Tile popups": the popup's screens over the screen as it is now (the cursor's 16 x 14 block from the
/// same screen with no tile cursor) and the index of the end wait's screen.
#[cfg(feature = "gui")]
#[allow(clippy::too_many_arguments)]
pub(crate) fn popup_screens(iso: &str, exe: &str, e: &mut ja1front::enter::Entered, screen: &mut ja1front::screen::Screen, c0: i32, r0: i32,
                 play: &mut ja1front::play::Play, p: &ja1front::tilepopup::Popup) -> (Vec<Vec<u8>>, usize) {
    let base = play_frame(iso, exe, e, screen, c0, r0, play, false);
    let over = screen.cursor.over_map;
    screen.cursor.over_map = 0;
    let clean = play_frame(iso, exe, e, screen, c0, r0, play, false);
    screen.cursor.over_map = over;
    popup_on(iso, exe, &base, &clean, p)
}

/// Plan D part 3 (#98 Insert #15658): the tile point of a popup in its wide window (see `popup_wide`); the item box
/// (42 x 16 from x - 16) and the sign box (94 x 55 from x - 42, y - 24) lie inside the 320 x 200 window there.
#[cfg(feature = "gui")]
const POPUP_WIDE_AT: (i32, i32) = (100, 80);

/// Plan D part 3 (#98 Insert #15658): on the ui_revamp canvas the popup draws on the wide map itself: the same
/// screens (`tilepopup::screens`, same saved 16 x 14 block from `clean`) on the shown view's 320 x 200 window with the
/// tile at POPUP_WIDE_AT, not through the old view patch. A box over the old view's edge shows whole on the wide map.
/// Returns the window's frame point and the screens (one per screen of `popup_on`); None = no wide source.
#[cfg(feature = "gui")]
pub(crate) fn popup_wide(iso: &str, exe: &str, clean: &[u8], p: &ja1front::tilepopup::Popup) -> Option<((i32, i32), Vec<Vec<u8>>)> {
    use ja1front::tilepopup::Popup;
    let (sx, sy) = match *p {
        Popup::Item { sx, sy, .. } | Popup::Sign { sx, sy, .. } => (sx, sy),
    };
    let (ax, ay) = POPUP_WIDE_AT;
    let org = (sx - ax, sy - ay);
    let win = frame::wide_view_window(org)?;
    let q = match *p {
        Popup::Item { raised, pic, count, .. } => Popup::Item { sx: ax, sy: ay, raised, pic, count },
        Popup::Sign { sector, .. } => Popup::Sign { sx: ax, sy: ay, sector },
    };
    // Insert #15732 B21 (the maintainer: "zooming into the item (z key) at higher zoom levels leaves a black background on the
    // item"): the block under the cursor comes from the clean wide view window at the popup's place (ax, ay), as 1.13b
    // takes it from its clean screen. The 320 x 200 frame `clean` holds the tile only when the tile is on the old
    // screen; off it (the usual case on the wide map) its 16 x 14 block was all 0 = a black box round the item.
    let _ = clean;
    let save = popup_save(&win, ax, ay);
    let (v, _) = ja1front::tilepopup::screens(iso, exe, &q, &win, &save).unwrap_or_else(|c| fail("tile popup", c));
    Some((org, v))
}

/// The 16 x 14 block of `clean` at (sx, sy) under the popup; a pixel off the 320 x 200 screen saves 0.
pub(crate) fn popup_save(clean: &[u8], sx: i32, sy: i32) -> Vec<u8> {
    let mut save = vec![0u8; 224];
    for r in 0..14 {
        for c in 0..16 {
            let (x, y) = (sx + c, sy + r);
            if (0..320).contains(&x) && (0..200).contains(&y) {
                save[16 * r as usize + c as usize] = clean[(320 * y + x) as usize];
            }
        }
    }
    save
}

/// The popup's screens over `base`, the saved block taken from `clean` at the tile's screen point.
pub(crate) fn popup_on(iso: &str, exe: &str, base: &[u8], clean: &[u8], p: &ja1front::tilepopup::Popup) -> (Vec<Vec<u8>>, usize) {
    let (sx, sy) = match *p {
        ja1front::tilepopup::Popup::Item { sx, sy, .. } | ja1front::tilepopup::Popup::Sign { sx, sy, .. } => (sx, sy),
    };
    let save = popup_save(clean, sx, sy);
    ja1front::tilepopup::screens(iso, exe, p, base, &save).unwrap_or_else(|c| fail("tile popup", c))
}

/// One picture of the tactical screen: the map view at (c0, r0) and the 8 slots.
#[allow(clippy::too_many_arguments)]
pub(crate) fn screen_frame(iso: &str, exe: &str, e: &mut ja1front::enter::Entered, screen: &mut ja1front::screen::Screen, c0: i32, r0: i32,
                blink: &mut u8, blink_step: bool, banner: Option<(&str, u8)>) -> Vec<u8> {
    // panel.md "View modes": the mode's window (mode 0: the overview picture, 224 x 168 like the 14 x 12 view).
    let (cols, rows, _, _) = ja1front::viewmode::world_window(&e.world);
    // The faces first: the portraits over the full view use them (TacticalRedraw 0x17759).
    screen.update_faces(iso, exe, &e.world).unwrap_or_else(|c| fail("faces", c));
    ja1front::enter::view_faces(&screen.faces);
    let view = ja1front::enter::render_world_cursor(iso, exe, &mut e.world, e.tileset, c0, r0, cols, rows, Some(&mut screen.cursor), banner,
                                                         screen.ov_cursor)
        .unwrap_or_else(|c| fail("render", c));
    screen.draw(iso, exe, &mut e.world, e.tileset, &view, cols * 16, rows * 14, blink, blink_step).unwrap_or_else(|c| fail("panel", c))
}

/// The view's size in pixels in the world's view mode (panel.md "View modes").
#[cfg(feature = "gui")]
pub(crate) fn vw_now(w: &ja1front::world::World) -> (i32, i32) {
    let (cols, rows, _, _) = ja1front::viewmode::world_window(w);
    (cols * 16, rows * 14)
}


/// The tile under view pixel (vx, vy): 16 x 14 px tiles from view column / row (c0, r0); in mode 0 the overview's
/// 4 x 3 px tiles of the whole map (panel.md "The overview mouse step").
#[cfg(feature = "gui")]
pub(crate) fn map_tile(w: &ja1front::world::World, c0: i32, r0: i32, vx: i32, vy: i32) -> i32 {
    if w.opt_onscreen == 0 {
        ja1front::viewmode::overview_tile(vx + 48, vy + 14)
    } else {
        ja1front::viewmode::tactical_tile(c0, r0, vx, vy)
    }
}

/// Insert #14698 part A5: set once the play window is open; a panic then shows a message box (a double-click start
/// has no terminal). JA1_CRASH_BOX=0 (the tests) = no box.
#[cfg(feature = "gui")]
pub(crate) static WINDOW_OPEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Insert #14698 part A5 + Insert #15893 part 2: after the normal panic output, one record APPENDED to `crash.txt`
/// beside ja1.cfg (crashlog.rs: the same head as a signal record, then the message with its place and the
/// backtrace), then (window open) one box. Insert #15893 part 1 + 3: the signal / exception catch layer.
fn crash_hook() {
    let cfg = ja1front::config::path();
    let out = cfg.parent().map(|d| d.join("crash.txt")).unwrap_or_else(|| "crash.txt".into());
    ja1front::crashlog::install(&out);
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        default(info);
        let bt = std::backtrace::Backtrace::force_capture().to_string();
        let _out = ja1front::crashlog::panic_record(&info.to_string(), &bt);
        #[cfg(feature = "gui")]
        if ja1front::crashlog::box_due(WINDOW_OPEN.load(std::sync::atomic::Ordering::Relaxed),
                                       std::env::var("JA1_CRASH_BOX").ok().as_deref(), std::thread::current().name()) {
            use sdl2::messagebox::{show_simple_message_box, MessageBoxFlag};
            let msg = ja1front::crashlog::box_text(_out.as_deref());
            let _ = show_simple_message_box(MessageBoxFlag::ERROR, "JA1 port", &msg, None);
        }
    }));
}

/// Insert #14709 part 4: with the "windows" subsystem the program has no console of its own; started from cmd or
/// PowerShell it writes into that console (kernel32 AttachConsole, ATTACH_PARENT_PROCESS). No parent console = no change.
#[cfg(windows)]
fn attach_console() {
    #[link(name = "kernel32")]
    extern "system" {
        fn AttachConsole(pid: u32) -> i32;
    }
    unsafe {
        AttachConsole(u32::MAX);
    }
}

#[cfg(not(windows))]
fn attach_console() {}

// The live window draws without the test lines of the PNG dump.
thread_local! { pub(crate) static GW_QUIET: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }

/// #103 Insert #15093: the guard window's picture (guardwin::PIC, palette `pal`) with the island map `map` (the 320 x
/// 200 guard / strategic screen), `plain` (the same without a box, rule 9 cell), the library state `g` (GUARDS mode
/// rows and arrows), the shown sector `s0` (0..59), the SECTOR mode lock frame and the status line. `ov` caches the
/// overview pictures by sector.
#[allow(clippy::too_many_arguments)]
pub(crate) fn guard_window_pic(iso: &str, exe: &str, fonts: &[ja1front::panel::Font; 3], art: &[u8], map: &[u8], plain: &[u8], pal: &[u8; 768],
                    g: Option<&ja1front::mapui::guard::GuardScreen>, w: &ja1front::world::World, mode: ja1front::guardwin::Mode, s0: Option<i32>,
                    lock: Option<i32>, status: &str, ov: &mut std::collections::HashMap<i32, Option<(Vec<u8>, [u8; 768])>>) -> Vec<u8> {
    let mut win = ja1front::guardwin::compose(map, pal, fonts, art, mode, s0.map(|s| s + 1), status);
    let st = &w.sector_state;
    let connected = |c: u8| ja1front::mappanel::connected_home(st, c);
    if let (Some(g), Some(s0), ja1front::guardwin::Mode::Guards) = (g, s0, mode) {
        let pairs = ja1front::guardwin::move_pairs(g);
        ja1front::guardwin::draw_guards(&mut win, pal, fonts, g, &pairs, st, s0, &connected);
        ja1front::guardwin::draw_arrows(&mut win, pal, &pairs);
        if !GW_QUIET.with(|q| q.get()) {
            ja1front::elog!("guardwin pairs {:?} pick {} {} hover {}", pairs, g.pick, g.pick_n, g.hover);
        }
    }
    // Rules 5 + 9: the picture of the shown sector in both modes; visited = the sector record's hasTmp byte.
    let visited = s0.is_some_and(|s0| ja1front::guardwin::visited(&w.sectors, s0));
    if let Some(s0) = s0 {
        let ov = if visited {
            ov.entry(s0).or_insert_with(|| {
                ja1front::mapdesk::sector_overview(iso, exe, s0, None).map_err(|c| ja1front::elog!("guardwin overview {} error {}", s0 + 1, c)).ok()
            }).as_ref()
        } else {
            None
        };
        let dark = ja1front::guardwin::dark_table(pal);
        let cell = ja1front::guardwin::cell_7x(plain, s0, &dark);
        ja1front::guardwin::draw_picture(&mut win, pal, ov.map(|(p, q)| (p.as_slice(), q)), &cell);
    }
    if let (Some(s0), ja1front::guardwin::Mode::Sector) = (s0, mode) {
        let log = ja1front::daylog::get();
        let intel = ja1front::guardwin::intel_on();
        ja1front::guardwin::draw_sector(&mut win, pal, fonts, &log, st, s0, w.cur_sector, visited, intel, &connected);
        let rows = ja1front::guardwin::sector_rows(st, s0, visited, intel, &connected);
        if !GW_QUIET.with(|q| q.get()) { ja1front::elog!("guardwin sector {} intel {} visited {} rows {:?} log {:?}", s0 + 1, intel, visited,
                  rows.iter().map(|r| format!("{}={}", r.label, r.value)).collect::<Vec<_>>(), ja1front::guardwin::log_rows(&log, s0)); }
        if let Some(l) = lock {
            ja1front::guardwin::draw_lock(&mut win, pal, l);
        }
    }
    win
}

/// #103 map desk part 3 (Insert #15075 rules 7, 11, 13): the BUDGET / ISLAND numbers and the START bar line.
pub(crate) fn desk_figures(pic: &mut [u8], pal: &[u8; 768], fonts: &[ja1front::panel::Font; 3], w: &ja1front::world::World, raise_lit: bool,
                sector: Option<i32>) {
    let log = ja1front::daylog::get();
    let fig = ja1front::mapdesk::Figures { acc: &w.accounts, sector_state: &w.sector_state, plants: &w.plants, price_stage: w.story.get(0x27).copied().unwrap_or(0), day: w.day, difficulty: w.difficulty, raise_lit,
        sector, cur_sector: w.cur_sector, squad: ja1front::office::team_size(w), first_day: w.cur_sector == 0xFF && w.team_on_duty != 0, log: &log };
    ja1front::mapdesk::draw_figures(pic, pal, fonts, &fig, &|c| ja1front::mappanel::connected_home(&w.sector_state, c));
}

/// What the desk numbers read (a change redraws the desk).
#[cfg(feature = "gui")]
pub(crate) fn desk_numbers_key(w: &ja1front::world::World) -> (Vec<u8>, Vec<u8>, Vec<u8>, Vec<u8>, i32) {
    (w.accounts.clone(), w.sector_state.clone(), w.plants.clone(), {
        // The SQUAD places (rule 12): name, salary, duty and the hp / energy bytes of the 8 merc records.
        let mut v = vec![w.story.get(0x27).copied().unwrap_or(0), w.cur_sector, (w.team_on_duty != 0) as u8];
        for r in w.soldiers.chunks(0x200).take(8) {
            v.extend_from_slice(&r[0x16E..0x1A0]);
            v.extend_from_slice(&r[0x100..0x114]);
        }
        // Rule 10: the DAY LOG (a load or a sunrise changes it).
        v.extend_from_slice(&ja1front::daylog::get().bytes(&[]));
        v
    }, w.day * 4 + w.difficulty as i32)
}

fn main() {
    attach_console();
    crash_hook();
    ja1front::logout::start(); // the log lines go out in a thread of their own
    // Insert #14698 A5 check: smoke step crash_file plants a panic here.
    if std::env::var("JA1_PANIC_TEST").as_deref() == Ok("1") {
        panic!("JA1_PANIC_TEST planted panic");
    }
    let mut pos: Vec<String> = Vec::new();
    let mut words = 0;
    let mut png_out: Option<String> = None;
    let mut world_args: Option<(String, String)> = None;
    let mut copy_args: Option<(String, String)> = None;
    let mut new_args: Option<(u8, u8, String)> = None;
    let mut enter_args: Option<(String, u32, String)> = None;
    let mut play_args: Option<(String, u32)> = None;
    let mut walk_args: Option<(String, u32, i32, i32, u32, String)> = None;
    let mut script_args: Option<(String, u32, String, String, bool)> = None;
    let mut menu_dir: Option<Option<String>> = None;
    // config.rs: `ISO EXE --setup` = the settings screen; every start reads ja1.cfg (an environment variable wins).
    let mut argv: Vec<String> = std::env::args().skip(1).collect();
    // Insert #14014: `--dgconvert install JA_DIR DG_DIR` / `--dgconvert remove JA_DIR` = the converter the setup runs
    // (dgconvert.rs), for `dgconvert --check` and by hand.
    if argv.first().map(|a| a.as_str()) == Some("--dgconvert") {
        let p = |k: usize| std::path::PathBuf::from(argv.get(k).cloned().unwrap_or_else(|| usage()));
        let r = match argv.get(1).map(|a| a.as_str()) {
            Some("install") => ja1front::dgconvert::install(&p(2), &p(3)).map(|n| format!("dgconvert: wrote {} files", n)),
            Some("remove") => ja1front::dgconvert::remove(&p(2)).map(|b| format!("dgconvert: removed: {}", b)),
            _ => usage(),
        };
        match r {
            Ok(m) => {
                println!("{}", m);
                exit(0)
            }
            Err(e) => {
                ja1front::elog!("dgconvert: {}", e);
                exit(1)
            }
        }
    }
    // Insert #15947 part 1: the option table as TSV for the parity tests (validate/mods_diff.py).
    if argv.first().map(|a| a.as_str()) == Some("--list-opts") {
        print!("{}", ja1front::config::list_opts());
        exit(0)
    }
    // No game paths (a double-click, `ja1-port --setup` or `ja1-port --menu`): find the game folder, work in the
    // program's folder. Insert #13506: a plain start (no arguments) is the game: title films, then the main menu
    // (`--menu saves`). `ja1-port --setup` opens the setup screen. The maintainer 2026-12-06: start_setup (default on) makes a
    // plain start open the setup screen first; its lever starts the game with `--menu`, so it does not come back here.
    if argv.first().map_or(true, |a| a.starts_with("--")) {
        let (iso, exe) = find_game().unwrap_or_else(|m| no_game(m));
        let me = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf()));
        if let Some(d) = &me {
            let _ = std::env::set_current_dir(d);
        }
        ja1front::gamecfg::start_file(); // (before start_setup_on and game_dir read ja1.cfg)
        if argv.is_empty() && ja1front::config::start_setup_on() {
            argv.push("--setup".into());
        } else if argv.is_empty() {
            // #93: the folder of the game that ja1.cfg picks (MAIN = saves/ itself).
            let saves = ja1front::config::game_dir(&me.map_or_else(|| "saves".into(), |d| d.join("saves"))).to_string_lossy().into_owned();
            argv.extend(["--menu".into(), saves]);
        }
        argv.splice(0..0, [iso, exe]);
    }
    ja1front::gamecfg::start_file(); // #139: a missing ja1.cfg comes back from its copy
    if argv.iter().any(|a| a == "--setup") {
        let p: Vec<&String> = argv.iter().filter(|a| *a != "--setup").collect();
        if p.len() != 2 {
            usage();
        }
        version_gate(p[1]);
        setup(p[0], p[1]);
    }
    ja1front::config::load_into_env(ja1front::gamecfg::start_dir(&argv).as_deref());
    ja1front::config::guns_into_env(); // before the Deadly Games test below, which turns off the parts without files
    // #43 dg_mercs / dg_voices / dg_faces: each mod reads its files from the game folder (beside JA.EXE, made by
    // `./t dgconvert`); without them it stays off, before anything reads the switch (ja1logic::dg_mercs_on reads it
    // once). Insert #14013: config::dg_missing is the one rule (the setup page dims the same rows).
    for (key, env) in [("dg_mercs", "JA1_DG_MERCS"), ("dg_voices", "JA1_DG_VOICES"), ("dg_faces", "JA1_DG_FACES"),
                       ("dg_lines", "JA1_DG_LINES"),
                       ("burst", "JA1_BURST"), ("micky", "JA1_MICKY"), ("more_barks", "JA1_MORE_BARKS")] {
        if std::env::var(env).is_ok_and(|v| v == "1") {
            let dir = argv.get(1).and_then(|e| std::path::Path::new(e).parent().map(|d| d.to_path_buf()));
            let miss = match &dir {
                Some(d) => ja1front::config::dg_missing(key, d),
                None => ja1front::config::dg_files(key).first().copied(),
            };
            if let Some(f) = miss.filter(|_| key == "more_barks") {
                ja1front::elog!("{key} off: no {f} (BARKS/ beside ja1-port or in the game folder, README \"More barks\")");
                std::env::set_var(env, "0");
            } else if let Some(f) = miss {
                ja1front::elog!("{key} off: no {f} in the game folder (run dgconvert.sh / dgconvert.bat, README \"Deadly Games mods\")");
                std::env::set_var(env, "0");
            }
        }
    }
    // #71: fixes (ja1.cfg) / JA1_FIXES = off (1.13b) | 1.15m (the #70 fan fixes) | all (+ the port fixes); old
    // fan_fixes = 1 reads as 1.15m. JA1_FAN_FIXES (F ids, tests) replaces the F part when set.
    let fixes = ja1front::config::read::fixes(std::env::var("JA1_FIXES").ok().as_deref());
    let (mut f, p) = ja1logic::fanfix::parse_fixes(&fixes).unwrap_or_else(|e| die(e));
    if let Ok(v) = std::env::var("JA1_FAN_FIXES") {
        f = ja1logic::fanfix::parse(&v).unwrap_or_else(|e| die(e));
    }
    ja1logic::fanfix::set(f);
    ja1logic::fanfix::port_set(p);
    // Insert #14004 extras: one ja1.cfg key each (setup page 3, env JA1_<KEY>); JA1_EXTRAS (X ids, tests) replaces them.
    let mut x = 0u64;
    for (k, key) in ja1logic::fanfix::EXTRA_KEYS.iter().enumerate() {
        if std::env::var(format!("JA1_{}", key.to_ascii_uppercase())).is_ok_and(|v| v == "1") {
            x |= 1 << k;
        }
    }
    if let Ok(v) = std::env::var("JA1_EXTRAS") {
        x = ja1logic::fanfix::parse_extras(&v).unwrap_or_else(|e| die(e));
    }
    ja1logic::fanfix::extra_set(x);
    // #76 merc_perks (setup page 3): the trait rules of ja1logic perks.rs.
    ja1logic::perks::merc_perks_set(ja1front::config::on(ja1front::config::MERC_PERKS));
    ja1logic::perks::perk_display_set(ja1front::config::val(ja1front::config::PERK_DISPLAY));
    // #76 Insert #15349 joke_traits (RULES tab): the joke presets of the new traits (perks::joke_traits_on).
    ja1logic::perks::joke_traits_set(ja1front::config::on(ja1front::config::JOKE_TRAITS));
    // #76 Insert #15182 cover (setup RULES tab): the crouch-behind-brush cut of the Sight line (ja1logic ai::sight).
    ja1logic::ai::sight::cover_set(ja1front::config::on(ja1front::config::COVER));
    if x != 0 {
        ja1front::elog!("extras on (mask {:#x})", x);
    }
    ja1front::sound::start_volumes();
    if f != 0 || std::env::var("JA1_FAN_FIXES").is_ok_and(|v| v == "1" || v.eq_ignore_ascii_case("on")) {
        ja1front::elog!("fan fixes on (mask {:#x})", f);
    }
    if p != 0 {
        ja1front::elog!("port fixes on (mask {:#x})", p);
    }
    let mut args = argv.into_iter();
    while let Some(a) = args.next() {
        if a == "--png" {
            png_out = Some(args.next().unwrap_or_else(|| usage()));
        } else if a == "--world" {
            let save = args.next().unwrap_or_else(|| usage());
            let out = args.next().unwrap_or_else(|| usage());
            world_args = Some((save, out));
        } else if a == "--new-game" {
            let d = args.next().and_then(|v| v.parse().ok()).unwrap_or_else(|| usage());
            let q = args.next().and_then(|v| v.parse().ok()).unwrap_or_else(|| usage());
            let out = args.next().unwrap_or_else(|| usage());
            new_args = Some((d, q, out));
        } else if a == "--save-copy" {
            let save = args.next().unwrap_or_else(|| usage());
            let out = args.next().unwrap_or_else(|| usage());
            copy_args = Some((save, out));
        } else if a == "--enter" {
            let save = args.next().unwrap_or_else(|| usage());
            let seed = parse_seed(&args.next().unwrap_or_else(|| usage()));
            let out = args.next().unwrap_or_else(|| usage());
            enter_args = Some((save, seed, out));
        } else if a == "--walk" {
            let mut next = || args.next().unwrap_or_else(|| usage());
            let save = next();
            let seed = parse_seed(&next());
            let slot = parse_i32(&next());
            let tile = parse_i32(&next());
            let ticks = parse_seed(&next());
            let out = next();
            walk_args = Some((save, seed, slot, tile, ticks, out));
        } else if a == "--sab" {
            // `--sab ARCHIVE MEMBER` (ending.md): play one SAB script and print the test log of sab_diff.py.
            let arc = args.next().unwrap_or_else(|| usage());
            let mem = args.next().unwrap_or_else(|| usage());
            if pos.len() != 2 {
                usage();
            }
            let (iso, exe): (String, String) = (pos[0].clone(), pos[1].clone());
            let dir = std::path::Path::new(&exe).parent().map(|p| p.to_path_buf()).unwrap_or_default();
            let subtitles = std::env::var("JA1_SAB_SUBTITLES").is_ok_and(|v| v == "1");
            let (i2, e2) = (iso.clone(), exe.clone());
            let draw: Box<dyn FnMut(&mut [u8], &[u8], u8, u8)> = Box::new(move |scr, rec, fg, sh| {
                let (Ok(c), Ok(d)) = (ja1front::common(&i2), ja1front::panel::panel_data(&i2, &e2)) else { return };
                let mut t0 = c.remap[0];
                let mut p = ja1front::panel::Painter { d: &d, buf: scr, table0: &mut t0, table29: ja1front::panel::table29(&c) };
                ja1front::sab::draw_subtitle(&mut p, rec, fg, sh);
            });
            let mut io = ja1front::sab::LogIo { dir, iso, lines: Vec::new(), subtitles, draw: Some(draw), bright: None, films: false };
            let mut s = ja1front::sab::Sab::new();
            if let Ok(p) = std::env::var("JA1_SAB_DAC") {
                if let Ok(d) = std::fs::read(&p) {
                    s.set_dac_copy(&d);
                }
            }
            let r = s.play_script(&mut io, &arc, &mem);
            if std::env::var("JA1_SAB_DAC").is_ok() {
                io.lines.push(format!("dac {:08x}", ja1front::sab::crc32(0, &s.dac)));
            }
            io.lines.push(format!("end {}", r));
            println!("{}", io.lines.join("\n"));
            exit(0);
        } else if a == "--effect-slot" {
            // `--effect-slot CASES` (sound.md op 65 effect_slot): per case line `K C TIMER B16C HP ENERGY B1E0` (the
            // fields of record K) print `sfx EFFECT RATE VOL` or `none`, then `timer T` (u32 +0xC0 of record K).
            let path = args.next().unwrap_or_else(|| usage());
            let text = std::fs::read_to_string(&path).unwrap_or_else(|m| die(format!("{}: {}", path, m)));
            for l in text.lines() {
                let v: Vec<i64> = l.split_whitespace().map(|x| x.parse().unwrap_or(0)).collect();
                let mut sol = vec![0u8; 48 * 512];
                let r = (v[0] as usize) * 512;
                sol[r + 0xC0..r + 0xC4].copy_from_slice(&(v[2] as u32).to_le_bytes());
                sol[r + 0x16C] = v[3] as u8;
                sol[r + 0x183] = v[4] as u8;
                sol[r + 0x18A] = v[5] as u8;
                sol[r + 0x1E0] = v[6] as u8;
                match ja1front::sound::effect_slot(&mut sol, v[0] as i32, v[1] as i32) {
                    Some((e, rate, vol)) => println!("sfx {} {} {}", e, rate, vol),
                    None => println!("none"),
                }
                println!("timer {}", u32::from_le_bytes(sol[r + 0xC0..r + 0xC4].try_into().unwrap()) as i32);
            }
            return;
        } else if a == "--face-anim" {
            // `--face-anim CASES` (panel.md "Face animation"): per line `eye E D B V..` / `mouth M S V..` (V = the
            // random numbers in order; R(n) = V mod n) print the new state and the count of numbers used;
            // `face E M HEX` (the 148 x 69 sheet) prints the 56 x 50 face in hex; `scan K HEX` (the samples) prints
            // the silences and the ticks (of K) at which the lip-sync clock changes; `parts S E HEX` prints the
            // silences of the lip view of a voice whose cry sample part is bytes S..E.
            let path = args.next().unwrap_or_else(|| usage());
            let text = std::fs::read_to_string(&path).unwrap_or_else(|m| die(format!("{}: {}", path, m)));
            let hex = |h: &str| (0..h.len() / 2).map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap_or(0)).collect::<Vec<u8>>();
            for l in text.lines() {
                let w: Vec<&str> = l.split_whitespace().collect();
                let num = |i: usize| w[i].parse::<i64>().unwrap_or(0);
                match w[0] {
                    "eye" | "mouth" => {
                        let first = if w[0] == "eye" { 4 } else { 3 };
                        let vals: Vec<i64> = (first..w.len()).map(|i| num(i)).collect();
                        let mut k = 0usize;
                        let mut r = |n: i32| {
                            let v = vals.get(k).copied().unwrap_or(0);
                            k += 1;
                            (v.rem_euclid(n.max(1) as i64)) as i32
                        };
                        let out = if w[0] == "eye" {
                            ja1front::faceanim::eye_step(num(1) as i32, num(2) != 0, num(3) as i32, &mut r)
                        } else {
                            ja1front::faceanim::mouth_step(num(1) as i32, num(2) != 0, &mut r)
                        };
                        println!("{} {} {}", w[0], out, k);
                    }
                    "face" => {
                        let f = ja1front::faceanim::face(&hex(w[3]), num(1) as i32, num(2) as i32);
                        println!("face {}", f.iter().map(|b| format!("{:02x}", b)).collect::<String>());
                    }
                    "scan" => {
                        let sil = ja1front::faceanim::silences(&hex(w[2]));
                        let mut c = ja1front::faceanim::LipClock::default();
                        let mut ch = Vec::new();
                        for t in 0..num(1) {
                            let was = c.silent;
                            c.tick(&sil);
                            if c.silent != was {
                                ch.push(t.to_string());
                            }
                        }
                        let s: Vec<String> = sil.iter().map(|(a, b)| format!("{},{}", a, b)).collect();
                        println!("scan {} | {}", s.join(" "), ch.join(" "));
                    }
                    "parts" => {
                        // `parts S E HEX`: a quote voice with the cry sample part at bytes S..E (PlayQuote modes 1..3):
                        // the silences of the port's lip view, in ms from the voice start.
                        let v = ja1front::sound::lip_view(&hex(w[3]), num(1) as usize..num(2) as usize);
                        let s: Vec<String> = ja1front::faceanim::silences(&v).iter().map(|(a, b)| format!("{},{}", a, b)).collect();
                        println!("parts {}", s.join(" "));
                    }
                    _ => println!("?"),
                }
            }
            return;
        } else if a == "--film-cue" {
            // `--film-cue CASES` (ending.md "Film cues"): per case line `RATE VOL HEX320 C,C,..` (C = -1: the cue
            // index goes back to 0, as after a ring frame) print the cue steps for filmcue_diff.py.
            let path = args.next().unwrap_or_else(|| usage());
            if pos.len() != 2 {
                usage();
            }
            let (iso, exe): (String, String) = (pos[0].clone(), pos[1].clone());
            let dir = std::path::Path::new(&exe).parent().map(|p| p.to_path_buf()).unwrap_or_default();
            let text = std::fs::read_to_string(&path).unwrap_or_else(|m| die(format!("{}: {}", path, m)));
            let mut io = ja1front::sab::LogIo { dir, iso, lines: Vec::new(), subtitles: false, draw: None, bright: None, films: false };
            let snd = ja1front::sab::SabIo::file(&mut io, "INTRO\\INTROSP");
            io.lines.clear();
            for l in text.lines() {
                let w: Vec<&str> = l.split_whitespace().collect();
                let mut s = ja1front::sab::Sab::new();
                s.set_sound_archive(snd.clone());
                s.cue_rate = w[0].parse().unwrap_or(0);
                s.cue_vol = w[1].parse().unwrap_or(0);
                for (k, b) in s.cues.iter_mut().enumerate() {
                    *b = u8::from_str_radix(&w[2][2 * k..2 * k + 2], 16).unwrap_or(0);
                }
                for c in w[3].split(',').map(|c| c.parse::<i32>().unwrap_or(0)) {
                    if c == -1 {
                        s.cue_i = 0;
                        continue;
                    }
                    let cue = s.film_cue(&mut io, c);
                    let what = match &cue {
                        ja1front::sab::Cue::Clear => "clear 48636 0 320 35 320".to_string(),
                        ja1front::sab::Cue::Voice(n, _) => format!("voice {}", n),
                        ja1front::sab::Cue::Subtitle(q, fg) => format!("subtitle {} {} 0", q, fg),
                        _ => String::new(),
                    };
                    if !what.is_empty() {
                        io.lines.insert(io.lines.len() - matches!(cue, ja1front::sab::Cue::Voice(_, true)) as usize, what);
                    }
                    io.lines.push(format!("cue {} {} {}", c, s.cue_i, s.cue_j));
                }
                io.lines.push("case".into());
            }
            println!("{}", io.lines.join("\n"));
            exit(0);
        } else if a == "--credits" {
            // `--credits` (ending.md "The credits (after the win)"): print the test log of credits_diff.py.
            if pos.len() != 2 {
                usage();
            }
            let (iso, exe): (String, String) = (pos[0].clone(), pos[1].clone());
            let dir = std::path::Path::new(&exe).parent().map(|p| p.to_path_buf()).unwrap_or_default();
            let mut io = ja1front::sab::LogIo { dir, iso: iso.clone(), lines: Vec::new(), subtitles: false, draw: None, bright: None, films: false };
            let mut s = ja1front::sab::Sab::new();
            let stop = ja1front::ending::credits(&mut io, &mut s, false, &mut ja1front::ending::credits_draw(&iso, &exe));
            io.lines.push(format!("end {}", stop as i32));
            println!("{}", io.lines.join("\n"));
            exit(0);
        } else if a == "--title" {
            // `--title` (ending.md "The title part (program start)"): print the test log of credits_diff.py --title.
            if pos.len() != 2 {
                usage();
            }
            let (iso, exe): (String, String) = (pos[0].clone(), pos[1].clone());
            let dir = std::path::Path::new(&exe).parent().map(|p| p.to_path_buf()).unwrap_or_default();
            let mut io = ja1front::sab::LogIo { dir, iso: iso.clone(), lines: Vec::new(), subtitles: false, draw: None, bright: None, films: false };
            let mut s = ja1front::sab::Sab::new();
            let stop = ja1front::ending::title(&mut io, &mut s, &mut ja1front::ending::credits_draw(&iso, &exe));
            io.lines.push(format!("end {}", stop as i32));
            io.lines.push(format!("cue_state {} {} {:08x}", s.cue_rate, s.cue_vol, ja1front::sab::crc32(0, &s.cues[..200])));
            println!("{}", io.lines.join("\n"));
            exit(0);
        } else if a == "--menu" {
            // `--menu [SAVE_DIR]` (world_load.md section 12): the window starts at the main menu.
            menu_dir = Some(None);
        } else if a == "--script" || a == "--serve" {
            let mut next = || args.next().unwrap_or_else(|| usage());
            let save = next();
            let seed = parse_seed(&next());
            let path = next();
            let out = next();
            script_args = Some((save, seed, path, out, a == "--serve"));
        } else if a == "--play" {
            let save = args.next().unwrap_or_else(|| usage());
            let mut rest: Vec<String> = args.by_ref().collect();
            // No seed on the command line: the clock, as main_ 0x10150 (SrandTime? 0x53564).
            let seed = if rest.first().is_some_and(|s| !s.starts_with("--")) {
                parse_seed(&rest.remove(0))
            } else {
                ja1front::world::start_seed()
            };
            let mut it = rest.into_iter();
            while let Some(b) = it.next() {
                if b == "--png" {
                    png_out = Some(it.next().unwrap_or_else(|| usage()));
                } else {
                    usage();
                }
            }
            play_args = Some((save, seed));
        } else {
            // main_ 0x10150: the first 3 words go to ParseCmdArg 0x1008C. The port's own arguments are paths: a word
            // is a known word, or letters only that name no file behind the two paths.
            let w = ja1front::world::cmd_word(a.as_bytes());
            let unknown = matches!(w, ja1front::world::CmdWord::Unknown(_));
            let letters = a.bytes().all(|c| c.is_ascii_alphabetic());
            if takes_cmd_word(unknown, pos.len(), letters, || std::path::Path::new(&a).exists()) {
                if ja1front::world::first_word(&mut words) {
                    ja1front::world::run_cmd_word(&w);
                }
            } else {
                pos.push(a);
            }
        }
    }
    // world_load.md "The program option allow save": the notice at program start (the front-end has no text
    // screen and does not wait for a key).
    if ja1front::world::allow_save() {
        eprint!("{}", ja1front::world::ALLOW_SAVE_NOTICE);
    }
    if pos.len() < 2 || pos.len() > 3 {
        usage();
    }
    if menu_dir.is_some() && pos.len() == 3 {
        menu_dir = Some(pos.pop());
    }
    let (iso, exe) = (pos[0].clone(), pos[1].clone());
    version_gate(&exe);
    if let Some(d) = menu_dir {
        // Insert #14698 B3: the save folder exists on every start path; an error names the folder in the start box.
        let dir: std::path::PathBuf = d.map(|d| d.into()).or_else(|| save_dir(None)).unwrap_or_else(|| ".".into());
        if let Err(e) = std::fs::create_dir_all(&dir) {
            no_game(format!("Cannot make the save folder\n  {}\n({}).", dir.display(), e));
        }
        // #93 slice 2 item 7: one copy of the port per game folder (an OS lock, released at the program end).
        let _lock = ja1front::games::lock(&dir).unwrap_or_else(|m| no_game(m));
        menu_window(&iso, &exe, Some(dir));
    }
    if let Some((save, out)) = world_args {
        if pos.len() != 2 || png_out.is_some() {
            usage();
        }
        world(&iso, &exe, &save, &out);
    }
    if let Some((d, q, out)) = new_args {
        if pos.len() != 2 || png_out.is_some() {
            usage();
        }
        // world_load.md section 11 test command: the new game's day save. JA1_NEW_GAME_OLD=SAVE: the new game after
        // the game in that day save (new_game_after; newgame_diff --fan 31).
        let old = std::env::var("JA1_NEW_GAME_OLD").ok().filter(|v| !v.is_empty()).map(|v| {
            ja1front::world::World::load(&iso, &exe, &v).unwrap_or_else(|e| die(format!("{}: {}", v, e)))
        });
        let w = ja1front::world::World::new_game_after(&iso, &exe, d, q, old.as_ref())
            .unwrap_or_else(|e| die(format!("world: {}", e)));
        std::fs::write(&out, w.save_bytes()).unwrap_or_else(|e| die(format!("{}: {}", out, e)));
        exit(0);
    }
    if let Some((save, out)) = copy_args {
        if pos.len() != 2 || png_out.is_some() {
            usage();
        }
        save_copy(&iso, &exe, &save, &out);
    }
    if let Some((save, seed, out)) = enter_args {
        if pos.len() != 2 || png_out.is_some() || play_args.is_some() {
            usage();
        }
        enter(&iso, &exe, &save, seed, &out);
    }
    if let Some((save, seed, slot, tile, ticks, out)) = walk_args {
        if pos.len() != 2 || png_out.is_some() || play_args.is_some() {
            usage();
        }
        walk(&iso, &exe, &save, seed, slot, tile, ticks, &out);
    }
    if let Some((save, seed, path, out, serve)) = script_args {
        if pos.len() != 2 || png_out.is_some() || play_args.is_some() {
            usage();
        }
        ja1front::crashlog::test_point(); // Insert #15893 tests (--script)
        script(&iso, &exe, &save, seed, &path, &out, serve);
    }
    if let Some((save, seed)) = play_args {
        if pos.len() != 2 {
            usage();
        }
        play(&iso, &exe, &save, seed, png_out);
    }
    let sector: i32 = pos.get(2).map(|s| s.parse().unwrap_or_else(|_| usage())).unwrap_or(1);
    if !(1..=60).contains(&sector) {
        usage();
    }
    if let Some(out) = png_out {
        let (idx, pal) = frame(&iso, &exe, sector, 0, 0);
        write_png(&out, &idx, &pal).unwrap_or_else(|e| {
            ja1front::elog!("ja1-port: {}: {}", out, e);
            exit(1)
        });
        return;
    }
    let mut draw = |s: i32, c0: i32, r0: i32| frame(&iso, &exe, s, c0, r0);
    window("ja1front", &mut draw, sector, 0, 0, true);
}

#[cfg(feature = "gui")]
fn setup(iso: &str, exe: &str) -> ! {
    setupwin::run(iso, exe)
}

#[cfg(not(feature = "gui"))]
fn setup(_iso: &str, _exe: &str) -> ! {
    ja1front::elog!("ja1-port: built without the gui feature: no --setup");
    exit(2)
}

pub(crate) type Draw<'a> = dyn FnMut(i32, i32, i32) -> (Vec<u8>, [u8; 768]) + 'a;

#[cfg(not(feature = "gui"))]
#[allow(clippy::too_many_arguments)]
fn play_window(_iso: &str, _exe: &str, _title: &str, _e: &mut ja1front::enter::Entered, _screen: &mut ja1front::screen::Screen, _pal: &[u8; 768], _c0: i32, _r0: i32, _save_dir: Option<std::path::PathBuf>) {
    ja1front::elog!("ja1-port: built without the gui feature: use --play SAVE [SEED] --png OUT, --walk or --script");
    exit(2)
}

#[cfg(not(feature = "gui"))]
fn window(_title: &str, _draw: &mut Draw, _sector: i32, _c0: i32, _r0: i32, _sectors: bool) {
    ja1front::elog!("ja1-port: built without the gui feature: use --png OUT, --world or --enter");
    exit(2)
}


/// Section 8: the window runs the sector. Each pass (`Play::pass`, the same code as `--script`): the inputs, the due
/// 10 ms ticks (at most 10), `ja1_frame`, `ja1_update_end`, `ja1_fuses`; then the draw. Left click on a tile =
/// shoot or walk, keys 1..8 = choose a merc, D = end turn, arrow keys move the view.
#[cfg(not(feature = "gui"))]
fn menu_window(_iso: &str, _exe: &str, _dir: Option<std::path::PathBuf>) -> ! {
    ja1front::elog!("ja1-port: built without the gui feature: use --script menu SEED SCRIPT OUT");
    exit(2)
}

/// Plan D part 3 (Insert #15658): #83 enemy_row item 5 on the ui_revamp shown view by its own path: the grey busts of
/// the out-of-sight enemies at their tiles over the whole shown view (Screen::draw draws them only in the 1.13b view
/// of the frame). Same switches and view modes as Screen::draw.
#[cfg(feature = "gui")]
pub(crate) fn wide_marks(screen: &ja1front::screen::Screen, w: &ja1front::world::World, wd: &ja1front::uirevamp::Wide, view: &mut [u8]) -> Vec<(i32, i32)> {
    if !(ja1front::enemyrow::on() && ja1front::enemyrow::marks_on() && matches!(w.opt_onscreen, 1 | 2)) {
        return Vec::new();
    }
    let (pw, ph) = (16 * wd.sv.2, 14 * wd.sv.3);
    let rows = screen.enemy_track.entries(&w.soldiers);
    let o = wd.view_origin();
    ja1front::enemyrow::draw_marks_in(view, pw, ph, &rows, &w.soldiers, &w.tiles, o).iter().map(|&(x, y)| (x + o.0, y + o.1)).collect()
}

/// The boxes of a merc's morning quote (`MercSay`) as (quote, decoded text), and the nicknames of p and m.
pub(crate) fn merc_say_texts(iso: &str, exe: &str, s: ja1front::play::MercSay, w: &ja1front::world::World) -> (Vec<(i32, Vec<u8>)>, Vec<u8>) {
    let nick = |p: i32| ja1front::balloon::profile_nick(&w.profiles, p);
    // Insert #15349: Reuban's Murderer warning about another merc replaces the retail quote 6 text.
    let boxes = match ja1front::balloon::murder_warning(s.p, s.m, &nick(s.m)).filter(|_| s.q == 6) {
        Some(t) => vec![(6, t)],
        None => ja1front::balloon::say_boxes(iso, exe, s.p as u8, s.q, &nick(s.m), s.first),
    };
    (boxes, nick(s.p))
}

/// main_ 0x10150 in the port: a word goes to ParseCmdArg when it is known, or when the two paths are given and it is
/// letters only and names no file.
pub(crate) fn takes_cmd_word(unknown: bool, paths: usize, letters: bool, exists: impl FnOnce() -> bool) -> bool {
    !unknown || (paths >= 2 && letters && !exists())
}
