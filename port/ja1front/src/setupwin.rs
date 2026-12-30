//! The window of `ja1front ISO EXE --setup` (setup.rs, config.rs; port option, not in the original). The big lever
//! starts the game as a new process with the chosen start, so every option takes effect from ja1.cfg.

use ja1front::config;
use ja1front::setup::{Act, Setup};
use ja1front::switchbox::Step;
use ja1front::println; // a failed write is ignored (lib.rs)

/// The setup screen until Esc (exit 0) or the lever (the game runs, then its exit code).
pub fn run(iso: &str, exe: &str) -> ! {
    let path = config::path();
    let mut bad = vec![];
    let v = config::parse(&std::fs::read_to_string(&path).unwrap_or_default(), &mut bad);
    for b in &bad {
        ja1front::elog!("{}", b);
    }
    let mut s = Setup::new(iso, exe, v).unwrap_or_else(|c| super::fail("setup", c));
    if std::env::var_os("JA1_SETUP_WIDTHS").is_some() {
        // Test lines: the pixel width of every row label with every value.
        for line in s.label_widths() {
            println!("{}", line);
        }
        ja1front::logout::exit(0);
    }
    // Insert #14014: convert Deadly Games by itself (dgconvert.rs). JA1_DG_AUTO=0 = off (tests); JA1_DG_BASE = the
    // folder searched in place of the program's own (tests).
    if std::env::var("JA1_DG_AUTO").as_deref() != Ok("0") {
        let base = std::env::var_os("JA1_DG_BASE").map(std::path::PathBuf::from).or_else(|| {
            std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf()))
        });
        if let Some(b) = base {
            let a = s.auto_convert(exe, &b);
            if a != ja1front::dgconvert::Auto::Nothing {
                ja1front::elog!("setup dg auto {:?}", a);
            }
        }
    }
    s.note_start(ja1front::gamecfg::start_file());
    if let Ok(png) = std::env::var("JA1_SETUP_PNG") {
        // Test picture: JA1_SETUP_TAB=RULES shows that tab (=RULES:2 its sheet 2); JA1_SETUP_HOVER=i lights row i,
        // =plate the plate, =tab:K tab K.
        if let Ok(t) = std::env::var("JA1_SETUP_TAB") {
            let (name, sheet) = t.split_once(':').unwrap_or((&t, "1"));
            if let Some(k) = config::Cat::ALL.iter().position(|c| c.name().eq_ignore_ascii_case(name)) {
                s.tab = k;
                s.sheet = sheet.parse::<usize>().unwrap_or(1).clamp(1, ja1front::setup::sheets(k)) - 1;
            }
        }
        match std::env::var("JA1_SETUP_HOVER").as_deref() {
            Ok("plate") => s.plate = true,
            // =door: the pointer on the wood door (lit, EXIT sign).
            Ok("door") => s.door = true,
            // =tab:K: the pointer on tab K (Insert #14547 smoke).
            Ok(h) if h.starts_with("tab:") => s.tab_hover = h[4..].parse().ok(),
            Ok(h) => s.hover = h.parse().ok(),
            Err(_) => {}
        }
        // JA1_SETUP_PRESS=x,y: one left press there first (Insert #14013 smoke: a dead row does not move); prints the act,
        // the sounds and the values.
        if let Ok(xy) = std::env::var("JA1_SETUP_PRESS") {
            let n: Vec<i32> = xy.split(',').filter_map(|t| t.trim().parse().ok()).collect();
            if n.len() == 2 {
                let mut steps = vec![];
                let act = s.press(n[0], n[1], false, &mut steps);
                let sfx = steps.iter().filter(|st| matches!(st, ja1front::switchbox::Step::Sfx(..))).count();
                println!("setup press {:?} sfx {} v {:?} dead {:?}", act, sfx, s.v, s.dead);
                if let Some(i) = s.hover {
                    println!("setup help {}", s.help(i));
                }
            }
        }
        // #93: JA1_SETUP_GAMES=1 opens the GAMES sheet; JA1_SETUP_KEYS=N,T,Return: keys in turn (the act of each key
        // and the picked game are printed); JA1_SETUP_MOVE=x,y: the pointer there last; =game for the GAME plate.
        if std::env::var("JA1_SETUP_GAMES").as_deref() == Ok("1") {
            s.open_games(&mut vec![]);
        }
        // Insert #14904: JA1_SETUP_QUICK=1 opens the QUICK SAVES sheet of the picked game (after the keys: the rows,
        // the framed row and the help note are printed); JA1_SETUP_DOWN=USE draws that button pressed.
        if std::env::var("JA1_SETUP_QUICK").as_deref() == Ok("1") {
            s.open_quick(&mut vec![]);
        }
        // Insert #15210: JA1_SETUP_CHEATS=1 opens the CHEATS sheet (its state is printed after the keys and clicks).
        if std::env::var("JA1_SETUP_CHEATS").as_deref() == Ok("1") {
            s.open_cheats(&mut vec![]);
        }
        if let Ok(keys) = std::env::var("JA1_SETUP_KEYS") {
            for k in keys.split(',').filter(|k| !k.is_empty()) {
                let act = s.key(k, &mut vec![]);
                println!("setup key {} {:?} game {}", k, act, s.game);
            }
            println!("setup start {:?}", s.start_args());
            if let Some(q) = s.games.as_ref().and_then(|g| g.quick.as_ref()) {
                let rows: Vec<String> = q.rows.iter().map(|r| format!("{}={}", r.name, r.cell)).collect();
                println!("setup quick rows {:?} sel {} note {:?}", rows, q.sel, q.note);
            }
        }
        // JA1_SETUP_CLICK=x,y: a left press there after the keys (the QUICK SAVES COPY game list); prints the act
        // and the help note. More presses: x,y;x,y.
        for xy in std::env::var("JA1_SETUP_CLICK").unwrap_or_default().split(';') {
            let n: Vec<i32> = xy.split(',').filter_map(|t| t.trim().parse().ok()).collect();
            if n.len() == 2 {
                let act = s.press(n[0], n[1], false, &mut vec![]);
                let note = s.games.as_ref().and_then(|g| g.quick.as_ref()).and_then(|q| q.note.clone());
                println!("setup click {:?} game {} note {:?}", act, s.game, note);
            }
        }
        if let Some(c) = s.games.as_ref().and_then(|g| g.cheat.as_ref()) {
            println!("setup cheats save {:?} can {:?} aim_can {:?} cells {:?} money {} aim {} held {} undo {} note {:?} err {:?}",
                     c.save, c.can, c.aim_can, c.cells, c.money, c.aim, c.held, c.undo, c.note, c.err);
        }
        if let Ok(xy) = std::env::var("JA1_SETUP_MOVE") {
            let n: Vec<i32> = xy.split(',').filter_map(|t| t.trim().parse().ok()).collect();
            if n.len() == 2 {
                s.hover_at(n[0], n[1]);
            }
        }
        if let (Ok(b), Some(q)) = (std::env::var("JA1_SETUP_DOWN"), s.games.as_mut().and_then(|g| g.quick.as_mut())) {
            use ja1front::setup::QBtn;
            q.down = [("KEEP", QBtn::Keep), ("USE", QBtn::Use), ("COPY", QBtn::Copy), ("DELETE", QBtn::Delete)].into_iter().find(|x| x.0 == b).map(|x| x.1);
        }
        if let (Ok(b), Some(c)) = (std::env::var("JA1_SETUP_DOWN"), s.games.as_mut().and_then(|g| g.cheat.as_mut())) {
            use ja1front::setup::CRow;
            c.down = [("ADD", CRow::Add), ("HEAL", CRow::Heal), ("MEDKITS", CRow::Medkits), ("AIM", CRow::Aim)].into_iter().find(|x| x.0 == b).map(|x| x.1);
            c.undo_down = b == "UNDO";
        }
        // =game / =minus / =plus: the pointer on that SETUP footer button (#93 mock 2).
        use ja1front::setup::GBtn;
        match std::env::var("JA1_SETUP_HOVER").as_deref() {
            Ok("game") => (s.game_plate, s.hover) = (Some(GBtn::Name), None),
            Ok("minus") => (s.game_plate, s.hover) = (Some(GBtn::Minus), None),
            Ok("plus") => (s.game_plate, s.hover) = (Some(GBtn::Plus), None),
            _ => {}
        }
        s.draw();
        let pal = ja1front::eod::scale_palette(&s.pal);
        super::write_png_wh(&png, &s.buf, &pal, 320, 200).unwrap_or_else(|m| super::die(format!("{}: {}", png, m)));
        ja1front::logout::exit(0);
    }
    ja1front::gamecfg::keep_copy(&path);
    // The setup window uses the desktop pointer; the game process gets the environment as it was.
    let mouse_env = std::env::var_os("JA1_MOUSE");
    std::env::set_var("JA1_MOUSE", "desktop");
    let act = window(iso, exe, &mut s, &path);
    if act != Act::Play {
        ja1front::logout::exit(0);
    }
    let me = std::env::current_exe().unwrap_or_else(|e| super::die(format!("setup: {}", e)));
    let mut cmd = std::process::Command::new(me);
    cmd.arg(iso).arg(exe).args(s.start_args());
    match mouse_env {
        Some(m) => cmd.env("JA1_MOUSE", m),
        None => cmd.env_remove("JA1_MOUSE"),
    };
    ja1front::elog!("setup start {:?}", s.start_args());
    ja1front::logout::flush(); // the lines so far come before those of the game
    // Insert #15893 part 2: a signal ends the setup with 128 + N and a log line (crashlog::child_end).
    let code = cmd.status().map(|st| ja1front::crashlog::child_end(&st)).unwrap_or_else(|e| super::die(format!("setup: game: {}", e)));
    ja1front::logout::exit(code)
}

fn save(s: &mut Setup, path: &std::path::Path) {
    // #139: the game's own file first; ja1.cfg then holds the same values for folders without one.
    if let Err(e) = s.save_game() {
        ja1front::elog!("setup: {}: {}", ja1front::gamecfg::FILE, e);
        s.note = Some(format!("Cannot save the settings of {}.", s.game));
        s.draw();
    }
    let old = std::fs::read_to_string(path).unwrap_or_default();   // (the kept volume lines stay, Insert #14709 part 2)
    let mut text = config::keep_volumes(&old, config::write(&s.v));
    // #93: the picked game (no line while MAIN is picked and the file had none: an old file stays as it was).
    if !s.game.eq_ignore_ascii_case(ja1front::games::MAIN) || config::kept_game(&old).is_some() {
        text = config::with_game(&text, &s.game);
    }
    match std::fs::write(path, text) {
        Ok(()) => {
            ja1front::elog!("setup saved {}", path.display());
            ja1front::gamecfg::keep_copy(path);
        }
        Err(e) => {
            ja1front::elog!("setup: {}: {}", path.display(), e);
            s.note = Some(format!("Cannot save {}.", path.display()));
            s.draw();
        }
    }
}

fn window(iso: &str, exe: &str, s: &mut Setup, path: &std::path::Path) -> Act {
    use sdl2::event::Event;
    use sdl2::mouse::MouseButton;
    let mut g = super::gfx("JA1 Setup", iso, exe);
    let tc = g.canvas.texture_creator();
    let mut tex = super::app::gfx::streaming_tex(&tc, 320, 200);
    let pal = ja1front::eod::scale_palette(&s.pal);
    let show = |g: &mut super::Gfx, tex: &mut sdl2::render::Texture, img: &[u8]| {
        super::blit(tex, img, &pal, 320, 200);
        g.canvas.draw(tex);
        g.canvas.present();
    };
    show(&mut g, &mut tex, &s.buf);
    loop {
        let Some(ev) = g.events.wait_event_timeout(100) else {
            show(&mut g, &mut tex, &s.buf);
            continue;
        };
        let mut steps: Vec<Step> = vec![];
        let act = match ev {
            Event::Quit { .. } => Act::Quit,
            Event::MouseMotion { x, y, .. } => {
                let (px, py) = super::screen_pixel(&g.canvas, x, y);
                if s.hover_at(px, py) {
                    steps.push(Step::Show(s.buf.clone(), 0));
                }
                Act::None
            }
            Event::MouseButtonDown { x, y, mouse_btn, .. } if matches!(mouse_btn, MouseButton::Left | MouseButton::Right) => {
                let (px, py) = super::screen_pixel(&g.canvas, x, y);
                s.press(px, py, mouse_btn == MouseButton::Right, &mut steps)
            }
            Event::MouseWheel { y: dy, direction, .. } if dy != 0 => {
                let shift = super::frame::shift_down();
                s.wheel(super::wheel_down(dy, direction), shift, &mut steps)
            }
            Event::KeyDown { keycode: Some(k), keymod, repeat: false, .. } => {
                let shift = keymod.intersects(sdl2::keyboard::Mod::LSHIFTMOD | sdl2::keyboard::Mod::RSHIFTMOD);
                let name = if shift && k == sdl2::keyboard::Keycode::Tab { "Shift+Tab".to_string() } else { k.name() };
                s.key(&name, &mut steps)
            }
            _ => Act::None,
        };
        for st in &steps {
            match st {
                Step::Show(img, ms) => {
                    show(&mut g, &mut tex, img);
                    if *ms > 0 {
                        std::thread::sleep(std::time::Duration::from_millis(*ms as u64));
                    }
                }
                Step::Sfx(fx, rate, vol, _) => ja1front::sound::screen(|x| x.sfx(*fx, *rate, *vol, 1)),
                Step::Music(..) => {}
            }
        }
        match act {
            Act::Changed | Act::Game => save(s, path),
            Act::Play => {
                save(s, path);
                // the lever sound ends before the window closes
                std::thread::sleep(std::time::Duration::from_millis(250));
                return Act::Play;
            }
            Act::Quit => return Act::Quit,
            Act::None => {}
        }
    }
}
