use ja1front::{palette, print, println};

use crate::{desk_figures, die, exit, fail, guard_window_pic, merc_say_texts, popup_on, save_dir, usage, write_png_wh, SH, SW};

pub(crate) fn parse_i32(s: &str) -> i32 {
    s.parse().unwrap_or_else(|_| usage())
}

/// `--walk SAVE SEED SLOT TILE TICKS OUT`: section 8 "Test command".
pub(crate) fn walk(iso: &str, exe: &str, save: &str, seed: u32, slot: i32, tile: i32, ticks: u32, out: &str) -> ! {
    let mut e = ja1front::enter::enter(iso, exe, save, seed).unwrap_or_else(|m| die(m));
    if !(0..48).contains(&slot) {
        // SPEC GAP: the spec does not limit SLOT; a slot outside the 48 records is refused.
        die(format!("slot {} is not 0..47", slot));
    }
    // SPEC GAP: the random numbers of play go on from the end seed of the entry (one game, one seed).
    let mut host = ja1front::play::PlayHost::new(e.seed);
    let r = ja1front::play::walk(&mut e.world, &mut host, slot, tile, ticks);
    std::fs::write(out, e.world.image()).unwrap_or_else(|m| die(format!("{}: {}", out, m)));
    println!("walk {} at {}", r, ja1front::play::soldier_tile(&e.world, slot as usize));
    exit(0)
}

/// `--script SAVE SEED SCRIPT OUT`: section 8 "Play script".
/// `--serve` (docs/serve.md): the script lines come from stdin, one chunk per `sync` line; each chunk is appended to
/// LOG. Returns false at the end of stdin.
pub(crate) fn serve_chunk(text: &mut String, log: &str) -> bool {
    use std::io::{BufRead, Write};
    let mut chunk = String::new();
    let mut got = false;
    for l in std::io::stdin().lock().lines() {
        let l = l.unwrap_or_else(|m| die(format!("stdin: {}", m)));
        got = true;
        if l.trim() == "sync" {
            break;
        }
        chunk += &l;
        chunk.push('\n');
    }
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(log).unwrap_or_else(|m| die(format!("{}: {}", log, m)));
    f.write_all(chunk.as_bytes()).unwrap_or_else(|m| die(format!("{}: {}", log, m)));
    *text += &chunk;
    got
}

/// `--serve` at a `sync` (docs/serve.md "Output at a sync"): what `--script` prints at its end for the lines so far;
/// the day lines only from `printed` on (the program prints the others at an earlier sync).
pub(crate) fn serve_out(w: &ja1front::world::World, play: &ja1front::play::Play, printed: &mut usize, out: &str, end: bool) {
    use std::io::Write;
    println!("\x01day");
    for l in &play.day.lines[*printed..] {
        println!("{}", l);
    }
    *printed = play.day.lines.len();
    std::fs::write(out, w.image()).unwrap_or_else(|m| die(format!("{}: {}", out, m)));
    // The open shots and walks close as at a script end, on a copy: the run goes on with them open.
    ja1front::elog!("\x01sync");
    play.host.ev.flush_copy();
    ja1front::elog!("\x01end");
    println!("\x01report");
    print!("{}", ja1front::play::script_report(w, play));
    println!("\x01{}", if end { "exit" } else { "end" });
    std::io::stdout().flush().ok();
}

pub(crate) fn script(iso: &str, exe: &str, save: &str, seed: u32, path: &str, out: &str, serve: bool) -> ! {
    let mut text = String::new();
    if serve {
        let _ = std::fs::remove_file(path);
        serve_chunk(&mut text, path);
    } else {
        text = std::fs::read_to_string(path).unwrap_or_else(|m| die(format!("{}: {}", path, m)));
    }
    let mut cmds = ja1front::play::parse_script(&text).unwrap_or_else(|m| die(m));
    // SAVE "menu": the run starts at the main menu (world_load.md section 12).
    let mut menu = (save == "menu").then(|| ja1front::menu::Menu::new(iso, exe, save_dir(None)).unwrap_or_else(|c| fail("menu", c)));
    if menu.is_some() && std::env::var("JA1_TITLE").is_ok_and(|v| v == "1") {
        // ending.md "The title part (program start)" (JA1_TITLE=1; JA1_TITLE_PNG = the last film frame).
        let (lines, (scr, pal)) = ja1front::ending::script_title(iso, exe);
        for l in lines {
            println!("{}", l);
        }
        if let Ok(png) = std::env::var("JA1_TITLE_PNG") {
            write_png_wh(&png, &scr, &pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", png, m)));
        }
    }
    let mut keys = std::collections::VecDeque::new();
    let menu_png = std::env::var("JA1_MENU_PNG").ok();
    let mut menu_stage = |menu: &mut ja1front::menu::Menu, cmds: &[ja1front::play::Cmd]| -> (Option<ja1front::menu::Outcome>, usize) {
        let mut r = (None, cmds.len());
        for (i, c) in cmds.iter().enumerate() {
            if *c == ja1front::play::Cmd::Music {
                menu.lines.push(ja1front::music::with(|m| m.line()));
            }
            if let ja1front::play::Cmd::Menu(x, y, b, k) = c {
                keys.extend(k.iter().copied());
                let o = menu.poll(*x, *y, b & 1 != 0, &mut keys);
                if std::mem::take(&mut menu.intro) && std::env::var("JA1_INTRO").is_ok_and(|v| v == "1") {
                    // ending.md "The new-game intro" (JA1_INTRO=1: the script runs take ~5 s without it otherwise).
                    let dir = std::path::Path::new(exe).parent().map(|p| p.to_path_buf()).unwrap_or_default();
                    let mut io = ja1front::sab::LogIo { dir: dir.clone(), iso: iso.to_string(), lines: Vec::new(), subtitles: false, draw: None, bright: None, films: false };
                    match ja1front::ending::play_intro(&mut io, &dir) {
                        Some((s, r)) => {
                            menu.lines.push(format!("intro island.SAB {} steps {}", r, io.lines.len()));
                            if let Ok(png) = std::env::var("JA1_INTRO_PNG") {
                                let pal: Vec<u8> = (0..256).flat_map(|i| s.dac[4 * i..4 * i + 3].to_vec()).collect();
                                let pal = ja1front::eod::scale_palette(&pal.try_into().unwrap());
                                write_png_wh(&png, &s.screen, &pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", png, m)));
                            }
                        }
                        None => menu.lines.push("intro none".into()),
                    }
                }
                if let Some(o) = o {
                    r = (Some(o), i + 1);
                    break;
                }
            }
        }
        if let Some(png) = menu_png.as_ref() {
            let pal = ja1front::eod::scale_palette(&menu.pal);
            write_png_wh(png, &menu.buf, &pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", png, m)));
        }
        r
    };
    // The world of a menu choice: a new game, or Continue (the world in memory; at the program start the world of
    // world_load.md section 12, World::program_start).
    let new_world = |d: u8, q: u8| ja1front::world::World::new_game(iso, exe, d, q).unwrap_or_else(|m| die(format!("world: {}", m)));
    let mut pos = 0;
    let mut e = match menu.as_mut() {
        None => {
            ja1front::record::start(exe, &format!("save {}", save));
            ja1front::enter::enter(iso, exe, save, seed).unwrap_or_else(|m| die(m))
        }
        Some(m) => {
            let (o, n) = menu_stage(m, &cmds);
            pos = n;
            let w = match o {
                Some(ja1front::menu::Outcome::NewGame(d, q)) => {
                    ja1front::record::start(exe, "new game");
                    ja1front::events::loaded("new", None);
                    let mut n = new_world(d, q);
                    n.sound_cfg_options(exe);
                    n
                }
                Some(ja1front::menu::Outcome::Continue) => {
                    ja1front::record::start(exe, "continue");
                    ja1front::events::loaded("continue", None);
                    ja1front::world::World::program_start(iso, exe).unwrap_or_else(|m| die(format!("world: {}", m)))
                }
                _ if serve => die("serve: sync inside a menu".into()),
                _ => {
                    for l in &m.lines {
                        println!("{}", l);
                    }
                    exit(0)
                }
            };
            ja1front::enter::Entered { loaded: Box::new(w.clone()), world: w, tileset: 0, seed, draws: 0 }
        }
    };
    let mut play = ja1front::play::Play::new(e.seed);
    play.host.replay_events.append(&mut e.world.replay_log);
    play.day.save_dir = save_dir(None);
    ja1front::record::set_game_dir(play.day.save_dir.as_deref());
    // savegame.md "Which loads take Sound FX and Music from the file": at program start both are on (Music: unless
    // JA1_MUSIC=0); the loaded save's two bytes do not count.
    ja1front::ctlpanel::put_sound_switches(&mut e.world, [1, ja1front::music::with(|m| m.on) as u8]);
    if let Some(m) = menu.as_mut() {
        play.day.lines.append(&mut m.lines);
        play.left = true;
        play.day.from_office = true;
    }
    // End-of-day screen (section 8): no window, nothing waits; table 0 as the tactical screen starts with.
    let t0 = ja1front::common(iso).unwrap_or_else(|c| fail("common", c)).remap[0];
    play.host.eod = Some(ja1front::eod::EodHost::new(iso, exe, t0, None));
    // The sunrise screen (section 9 step 3): no window, nothing waits.
    play.host.sunrise = Some(ja1front::sunrise::Sunrise::new(iso, exe, t0));
    // The day loop (section 9): `start` enters the new day's sector from these files.
    play.files = Some((iso.to_string(), exe.to_string()));
    play.host.explode = ja1front::explode_dat(iso, exe);
    play.set_exe(exe).unwrap_or_else(|c| fail("JA.EXE", c));
    play.day.tileset = e.tileset;
    // Before the first day start of the run, "Restart this day" goes back to the world as loaded.
    play.day.day_save = Some(e.loaded.clone());
    play.keep_frame = std::env::var("JA1_SCREEN_PNG").is_ok();
    // Section 9 step 1: JA1_PAY_PNG = the "Not enough funds" picture at its first script poll, JA1_PAY_ASK_PNG = the
    // question box of its first op 275 pd_ask.
    // Op 301 payroll_show: the payroll screen over the replay screen at its end, its sounds on the screen sound and
    // the line `payroll steps N sounds A B`; JA1_PAYROLL_PNG = its screen at the end. The pay pictures use it.
    let pmap = std::rc::Rc::new(std::cell::RefCell::new(None::<ja1front::mapui::MapUi>));
    {
        let (pm, iso, exe, seed) = (pmap.clone(), iso.to_string(), exe.to_string(), e.seed);
        let wp = &e.world as *const ja1front::world::World;
        let png = std::env::var("JA1_PAYROLL_PNG").ok();
        play.host.payroll_show = Some(Box::new(move |under: Option<&[u8]>| {
            // SAFETY: the world stays in place during run_script; the library writes only through its view.
            let w = unsafe { &*wp };
            let mut pm = pm.borrow_mut();
            let map = pm.get_or_insert_with(|| ja1front::mapui::MapUi::new(&iso, &exe, seed));
            map.redraw(w).unwrap_or_else(|c| fail("map", c));
            let steps = map.payroll_steps(w, under).unwrap_or_else(|c| fail("payroll", c));
            let mut names = Vec::new();
            ja1front::sound::screen_main(&iso, &exe);
            for (fx, rate, vol, n) in steps.iter().filter_map(|s| s.sound) {
                ja1front::sound::screen(|x| x.sfx(fx, rate, vol, n));
                names.push(ja1front::sound::main_name(fx));
            }
            if let (Some(p), Some(last)) = (png.as_ref(), steps.last()) {
                write_png_wh(p, &last.screen, &map.pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", p, m)));
                // The first screen: the replay screen still above the flip pictures.
                let p0 = format!("{}_first.png", p.trim_end_matches(".png"));
                write_png_wh(&p0, &steps[0].screen, &map.pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", p0, m)));
            }
            Some(format!("payroll steps {} sounds {}", steps.len(), names.join(" ")))
        }));
    }
    // Ops 282..287, the morning stat changes (strategic.md "The experience count"): the lines `xp count K STAT V D
    // shows N clicks C` and `xp end ...`; nothing waits. JA1_XP_ESC=1: Escape is pressed at the first op 282;
    // JA1_XP_PNG = the screen at op 287.
    {
        let (pm, iso, exe, seed) = (pmap.clone(), iso.to_string(), exe.to_string(), e.seed);
        let wp = &e.world as *const ja1front::world::World;
        let png = std::env::var("JA1_XP_PNG").ok();
        let mut frame_png = std::env::var("JA1_XP_FRAME_PNG").ok();
        // JA1_XP_MSG_PNG = the first op 285 message box (a level change).
        let mut msg_png = std::env::var("JA1_XP_MSG_PNG").ok();
        let mut esc_left = std::env::var("JA1_XP_ESC").map_or(false, |v| v == "1");
        let mut xv: Option<ja1front::xpcount::XpView> = None;
        play.host.xp_op = Some(Box::new(move |op: i32, a: &[i32]| {
            // SAFETY: as for payroll_show above.
            let w = unsafe { &*wp };
            let mut pm = pm.borrow_mut();
            let map = pm.get_or_insert_with(|| ja1front::mapui::MapUi::new(&iso, &exe, seed));
            if xv.is_none() {
                let faces = map.faces(w).unwrap_or_else(|c| fail("faces", c));
                let under = map.payroll.clone().unwrap_or_else(|| vec![0u8; 64000]);
                xv = Some(ja1front::xpcount::XpView::new(&iso, &exe, &w.soldiers[..9 * 0x200], &faces, &w.stat_changed,
                                                         &under).unwrap_or_else(|c| fail("xp", c)));
            }
            let v = xv.as_mut().unwrap();
            let mut esc = || std::mem::take(&mut esc_left);
            // JA1_XP_FRAME_PNG = the first screen of the first count that changes a number (the old number framed).
            let mut first = None;
            let l = v.op(&iso, &exe, op, a, &w.soldiers[..9 * 0x200], &mut esc, &mut |o| match o {
                ja1front::xpcount::Out::Screen(sc) => {
                    if first.is_none() {
                        first = Some(sc.to_vec());
                    }
                }
                ja1front::xpcount::Out::Message(sc, _) => {
                    if let Some(p) = msg_png.take() {
                        write_png_wh(&p, sc, &map.pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", p, m)));
                    }
                }
                _ => {}
            });
            if let (Some(p), Some(sc), true) = (frame_png.as_ref(), first, op == 283 && a.get(3).map_or(false, |&d| d != 0)) {
                write_png_wh(p, &sc, &map.pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", p, m)));
                frame_png = None;
            }
            if op == 287 {
                if let Some(p) = png.as_ref() {
                    write_png_wh(p, &v.screen, &map.pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", p, m)));
                }
                xv = None;
            }
            l
        }));
    }
    let (pay_png, ask_png) = (std::env::var("JA1_PAY_PNG").ok(), std::env::var("JA1_PAY_ASK_PNG").ok());
    // JA1_MERC_SAY_PNG: each box of the morning's merc quotes as a picture (NAME.png, then NAME_<n>.png) and a `merc box` line with its text.
    if let Ok(png) = std::env::var("JA1_MERC_SAY_PNG") {
        let pm = pmap.clone();
        let (iso, exe, seed) = (iso.to_string(), exe.to_string(), e.seed);
        let wp = &e.world as *const ja1front::world::World;
        let mut n = 0;
        play.host.merc_say = Some(Box::new(move |s: ja1front::play::MercSay| {
            // SAFETY: the world stays in place during run_script.
            let w = unsafe { &*wp };
            let mut pm = pm.borrow_mut();
            let map = pm.get_or_insert_with(|| ja1front::mapui::MapUi::new(&iso, &exe, seed));
            if map.payroll.is_none() {
                map.redraw(w).unwrap_or_else(|c| fail("map", c));
            }
            let under = map.payday_img(w, None, &Default::default()).unwrap_or_else(|c| fail("map", c));
            let (boxes, nick) = merc_say_texts(&iso, &exe, s, w);
            for (q, text) in boxes {
                ja1front::elog!("merc box {} quote {} {:?}", s.p, q, String::from_utf8_lossy(&text));
                let (v, _) = ja1front::balloon::text_screens(&iso, &exe, s.x0, s.p as u8, &nick, s.sub, text, &under)
                    .unwrap_or_else(|c| fail("speech balloon", c));
                let f = if n == 0 { png.clone() } else { format!("{}_{}.png", png.trim_end_matches(".png"), n) };
                write_png_wh(&f, &v[if s.sub { 0 } else { 4 }], &map.pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", f, m)));
                n += 1;
            }
        }));
    }
    let (blink_png, end_png, said_png) = (std::env::var("JA1_PAY_BLINK_PNG").ok(), std::env::var("JA1_PAY_END_PNG").ok(),
                                          std::env::var("JA1_PAY_BALLOON_PNG").ok());
    if blink_png.is_some() || end_png.is_some() || said_png.is_some() {
        let pm = pmap.clone();
        let (iso, exe, seed) = (iso.to_string(), exe.to_string(), e.seed);
        let wp = &e.world as *const ja1front::world::World;
        let (mut end_png, mut said_png) = (end_png, said_png);
        let shot = move |png: &str, view: &ja1front::dayloop::PayView, said: Option<(i32, i32, i32, bool)>| {
            // SAFETY: the world stays in place during run_script; the library writes only through its view.
            let w = unsafe { &*wp };
            let mut pm = pm.borrow_mut();
            let map = pm.get_or_insert_with(|| ja1front::mapui::MapUi::new(&iso, &exe, seed));
            if map.payroll.is_none() {
                map.redraw(w).unwrap_or_else(|c| fail("map", c));
            }
            let mut img = map.payday_img(w, None, view).unwrap_or_else(|c| fail("map", c));
            if let Some((_, x0, p, sub)) = said {
                // The balloon at its full size (frame 4 of the slide), as it shows while the merc speaks.
                let nick = ja1front::aimgrid::nick_field(&w.profiles, p);
                let (v, _) = ja1front::balloon::pay_screens(&map.iso, &map.exe, x0, p as u8, nick, sub, &img)
                    .unwrap_or_else(|c| fail("speech balloon", c));
                img = v[if sub { 0 } else { 4 }].clone();
            }
            write_png_wh(png, &img, &map.pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", png, m)));
        };
        let shot = std::rc::Rc::new(shot);
        let s2 = shot.clone();
        play.host.pay_end_shot = Some(Box::new(move |view: &ja1front::dayloop::PayView, said: Option<(i32, i32, i32, bool)>| {
            let png = if said.is_some() { said_png.take() } else { end_png.take() };
            if let Some(p) = png {
                s2(&p, view, said);
            }
        }));
        if let Some(p) = blink_png {
            let mut p = Some(p);
            let s3 = shot.clone();
            play.host.pay_blink_shot = Some(Box::new(move |view: &ja1front::dayloop::PayView| {
                if view.blink {
                    if let Some(p) = p.take() {
                        s3(&p, view, None);
                    }
                }
            }));
        }
    }
    if pay_png.is_some() || ask_png.is_some() {
        let pm = pmap.clone();
        let (iso, exe, seed) = (iso.to_string(), exe.to_string(), e.seed);
        let wp = &e.world as *const ja1front::world::World;
        let (mut pay_png, mut ask_png) = (pay_png, ask_png);
        play.host.pay_shot = Some(Box::new(move |msgs: &[i32], view: &ja1front::dayloop::PayView, ask: Option<(i32, i32)>| {
            // SAFETY: the world stays in place during run_script; the library writes only through its view.
            let w = unsafe { &*wp };
            let mut pm = pm.borrow_mut();
            let map = pm.get_or_insert_with(|| ja1front::mapui::MapUi::new(&iso, &exe, seed));
            if map.payroll.is_none() {
                // The palette of the island map (the assignment screen's).
                map.redraw(w).unwrap_or_else(|c| fail("map", c));
            }
            let text = ja1front::dayloop::pay_box_text(msgs);
            let (png, img) = match ask {
                None => match pay_png.take() {
                    Some(p) => (p, map.payday_img(w, text.as_deref(), view)),
                    None => return,
                },
                Some((k, family)) => match ask_png.take() {
                    Some(p) => (p, map.payday_img(w, None, view)
                        .and_then(|u| map.payday_ask_img(w, &u, k.clamp(0, 7) as usize, family, None))),
                    None => return,
                },
            };
            let img = img.unwrap_or_else(|c| fail("map", c));
            write_png_wh(&png, &img, &map.pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", png, m)));
        }));
    }
    // Op 303 day_ask (panel.md "The travel animation"): JA1_ASK_PNG = the box of the first question with the wait
    // row's frame 1 (frame 0 for kind 0's picture); <JA1_ASK_PNG>_go.png = the box after yes with the go row's last
    // shown frame (kind 1 only).
    if let Ok(png) = std::env::var("JA1_ASK_PNG") {
        let (pm, iso, exe, seed) = (pmap.clone(), iso.to_string(), exe.to_string(), e.seed);
        let wp = &e.world as *const ja1front::world::World;
        let mut png = Some(png);
        play.host.ask_show = Some(Box::new(move |v: [i32; 4]| {
            let Some(png) = png.take() else { return };
            // SAFETY: as pay_shot above.
            let w = unsafe { &*wp };
            let mut pm = pm.borrow_mut();
            let map = pm.get_or_insert_with(|| ja1front::mapui::MapUi::new(&iso, &exe, seed));
            let (text, pic) = ja1front::dayloop::ask_question(v[0]);
            let mut img = map.question_img(w, text, pic, None).unwrap_or_else(|c| fail("map", c));
            let base = map.img.clone();
            if v[0] == 1 {
                let wait = ja1front::sanim::load(&iso, &exe, ja1front::sanim::DAY_ARC, v[1], None).unwrap_or_else(|c| fail("sanim", c));
                let go = ja1front::sanim::load(&iso, &exe, ja1front::sanim::DAY_ARC, v[2], Some(v[3])).unwrap_or_else(|c| fail("sanim", c));
                wait.put(&mut img, 1);
                let mut g = ja1front::question::go_screen(&iso, &exe, &base, &go).unwrap_or_else(|c| fail("sanim", c));
                go.put(&mut g, go.shown().saturating_sub(1));
                let gp = format!("{}_go.png", png.trim_end_matches(".png"));
                write_png_wh(&gp, &g, &map.pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", gp, m)));
            }
            write_png_wh(&png, &img, &map.pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", png, m)));
        }));
    }
    // Section 9 step 2: JA1_OFFICE_PNG = the office picture after the last script poll.
    if let Ok(png) = std::env::var("JA1_OFFICE_PNG") {
        play.host.office_shot = Some(Box::new(move |img: &[u8], pal: &[u8; 768]| {
            let pal = ja1front::eod::scale_palette(pal);
            write_png_wh(&png, img, &pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", png, m)));
        }));
    }
    // JA1_LEDGER_PNG = the team ledger page when a script poll opens it (strategic.md "The team ledger").
    if let Ok(png) = std::env::var("JA1_LEDGER_PNG") {
        play.host.ledger_shot = Some(Box::new(move |img: &[u8], pal: &[u8; 768]| {
            let pal = ja1front::eod::scale_palette(pal);
            write_png_wh(&png, img, &pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", png, m)));
        }));
    }
    // JA1_SWITCHBOX_PNG = the switch box after each of its script polls (strategic.md "The switch box").
    if let Ok(png) = std::env::var("JA1_SWITCHBOX_PNG") {
        play.host.switchbox_shot = Some(Box::new(move |img: &[u8], pal: &[u8; 768]| {
            let pal = ja1front::eod::scale_palette(pal);
            write_png_wh(&png, img, &pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", png, m)));
        }));
    }
    // JA1_SLOTS_PNG = the slot list after each of its script polls (strategic.md "Save Game and Restore Game").
    if let Ok(png) = std::env::var("JA1_SLOTS_PNG") {
        play.host.slots_shot = Some(Box::new(move |img: &[u8], pal: &[u8; 768]| {
            let pal = ja1front::eod::scale_palette(pal);
            write_png_wh(&png, img, &pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", png, m)));
        }));
    }
    // JA1_AIM_PNG = the A.I.M. screen after each of its script polls that does not end it (strategic.md "The A.I.M.
    // screen").
    if let Ok(png) = std::env::var("JA1_AIM_PNG") {
        play.host.aim_shot = Some(Box::new(move |img: &[u8], pal: &[u8; 768]| {
            let pal = ja1front::eod::scale_palette(pal);
            write_png_wh(&png, img, &pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", png, m)));
        }));
    }
    // #107 mod event_log (Insert #15255 slice 1 (c)): with the window shown (JA1_LOG_WINDOW=1), each pass draws it as the
    // window does: Screen::event_log at the base rect and at the ui_revamp size (640 x 360), into a scratch
    // frame. validate/mods_diff.py run c compares the game state with run a (no mod).
    let log_count = std::rc::Rc::new(std::cell::Cell::new((0u32, 0u64)));
    if ja1front::eventlog::shown() {
        let mut wc = e.world.clone();
        let mut sc = ja1front::screen::Screen::new(iso, exe, &mut wc).unwrap_or_else(|c| fail("faces", c));
        let (iso, exe) = (iso.to_string(), exe.to_string());
        let wide = ja1front::uirevamp::log_rect(&ja1front::uirevamp::Layout::new(640, 360));
        let mut buf = vec![0u8; (SW as i32 * wide.3.max(SH as i32)) as usize];
        let n = log_count.clone();
        play.host.log_draw = Some(Box::new(move |w: &ja1front::world::World| {
            for r in [ja1front::eventlog::BASE, (0, 0, wide.2, wide.3)] {
                sc.event_log(&iso, &exe, w, r, &mut buf).unwrap_or_else(|c| fail("event log", c));
            }
            let (k, sum) = n.get();
            n.set((k + 1, buf.iter().fold(sum, |a, &b| a.wrapping_mul(31).wrapping_add(b as u64))));
        }));
    }
    // Key I lines: the tactical screen's faces and table 0 (made at the first one), the polls from the script.
    let mut screen: Option<ja1front::screen::Screen> = None;
    let mut inv = |w: &mut ja1front::world::World, play: &mut ja1front::play::Play, polls: &[ja1front::invscreen::InvPoll]| {
        if screen.is_none() {
            screen = Some(ja1front::screen::Screen::new(iso, exe, w).unwrap_or_else(|c| fail("faces", c)));
        }
        let sc = screen.as_mut().unwrap();
        let mut input = ja1front::invscreen::ScriptInput { polls: polls.iter().cloned().collect() };
        let ts = play.day.tileset;
        play.inventory(w, iso, exe, ts, &sc.faces, &mut sc.table0, &mut input);
    };
    let mut r = Ok(());
    let mut printed = 0;
    loop {
        match ja1front::play::run_script_part(&mut e.world, &mut play, &cmds[pos..], &mut inv) {
            Err(m) => {
                r = Err(m);
                break;
            }
            Ok(n) => pos += n,
        }
        // panel.md "Exit to DOS": the program ends (no menu).
        if std::mem::take(&mut play.host.office_quit) {
            break;
        }
        // docs/serve.md: the lines ran out where `--script` could end; the next chunk goes on from here. Its lines
        // are parsed with all lines before them: the commands that ran must stay the same (a `key I` takes the
        // `inv` lines after it).
        if serve && pos == cmds.len() && !play.day.to_menu {
            serve_out(&e.world, &play, &mut printed, out, false);
            if !serve_chunk(&mut text, path) {
                exit(0);
            }
            let next = ja1front::play::parse_script(&text).unwrap_or_else(|m| die(m));
            if next.len() < pos || next[..pos] != cmds[..] {
                die("serve: the new lines change a command that already ran (sync after a `key I` line?)".into());
            }
            cmds = next;
            continue;
        }
        let Some(m) = menu.as_mut().filter(|_| std::mem::take(&mut play.day.to_menu)) else { break };
        // Section 12: Leave; the menu opens again (C = 1) with the row of the last choice.
        m.reopen();
        let (o, n) = menu_stage(m, &cmds[pos..]);
        pos += n;
        if serve && o.is_none() {
            die("serve: sync inside a menu".into());
        }
        play.day.lines.append(&mut m.lines);
        match o {
            Some(ja1front::menu::Outcome::NewGame(d, q)) => {
                ja1front::record::start(exe, "new game");
                ja1front::events::loaded("new", None);
                // world_load.md section 11: the save name, options, sector order and notes of the game before stay.
                let mut n = ja1front::world::World::new_game_after(iso, exe, d, q, Some(&e.world))
                    .unwrap_or_else(|m| die(format!("world: {}", m)));
                n.replay_carry = e.world.replay_carry;
                e.world = n;
            }
            Some(ja1front::menu::Outcome::Continue) => {
                ja1front::record::start(exe, "continue");
                ja1front::events::loaded("continue", None);
            }
            _ => break,
        }
        play.left = true;
        play.day.from_office = true;
        play.day.map_open = false;
        play.day.game_over = None;
    }
    if serve {
        if r.is_ok() {
            serve_out(&e.world, &play, &mut printed, out, true);
        }
        r.unwrap_or_else(|m| die(m));
        exit(0);
    }
    for l in &play.day.lines {
        println!("{}", l);
    }
    if let Err(m) = r {
        die(m);
    }
    e.tileset = play.day.tileset;
    let ts = e.tileset;
    // ending.md "Game end": JA1_END_PNG = the last screen of the end show, JA1_GAMEOVER_PNG = the game-over screen.
    for (var, pic) in [("JA1_END_PNG", &play.day.end_show), ("JA1_GAMEOVER_PNG", &play.day.over_screen)] {
        if let (Ok(png), Some((buf, pal))) = (std::env::var(var), pic.as_ref()) {
            write_png_wh(&png, buf, pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", png, m)));
        }
    }
    if let (Ok(png), Some((s, pal))) = (std::env::var("JA1_AMAP_PNG"), play.amap_last.as_ref()) {
        write_png_wh(&png, s, pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", png, m)));
    }
    // #103 map desk part 1a (Insert #15075, not wired into the screen yet): JA1_DESK_PNG = the desk frame (960 x 540)
    // with the island map of the last `amap` screen at 2x.
    if let (Ok(png), Some((s, pal))) = (std::env::var("JA1_DESK_PNG"), play.amap_last.as_ref()) {
        let fonts = &ja1front::panel::panel_data(iso, exe).unwrap_or_else(|c| fail("panel data", c)).fonts;
        let sector = (e.world.cur_sector < 60).then_some(e.world.cur_sector as i32 + 1);
        let mut desk = ja1front::mapdesk::compose(s, pal, fonts, 0, sector, ja1front::office::team_size(&e.world));
        desk_figures(&mut desk, pal, fonts, &e.world, false, sector.map(|s| s - 1));
        if let Some(s0) = sector.map(|s| s - 1) {
            ja1front::mapdesk::draw_sector_picture(&mut desk, pal, iso, exe, s0, &e.world.sector_state, e.world.cur_sector, &e.world.ground_items, s);
        }
        let (w, h) = ja1front::mapdesk::SCREEN;
        write_png_wh(&png, &desk, pal, w as u32, h as u32).unwrap_or_else(|m| die(format!("{}: {}", png, m)));
    }
    // #103 guard window part 1 (Insert #15093, not wired into the screen yet): JA1_GUARDWIN_PNG = the window picture
    // (576 x 263 with the outline) with the island map of the last `amap` / `gmap` screen at 1x, GUARDS lit.
    if let (Ok(png), Some((s, pal))) = (std::env::var("JA1_GUARDWIN_PNG"), play.amap_last.as_ref()) {
        let fonts = &ja1front::panel::panel_data(iso, exe).unwrap_or_else(|c| fail("panel data", c)).fonts;
        let art = ja1front::guardwin::ok_art(iso, exe).unwrap_or_else(|c| fail("ok art", c));
        let mode = if std::env::var("JA1_GUARDWIN_MODE").as_deref() == Ok("sector") { ja1front::guardwin::Mode::Sector } else { ja1front::guardwin::Mode::Guards };
        let gm = play.gmap.as_ref();
        let g = gm.and_then(|m| m.guard_state());
        // Rule 5: the sector under the pointer (Hover), else the squad's sector.
        let s0 = g.map(|g| g.hover).filter(|h| (0..60).contains(h)).or((e.world.cur_sector < 60).then_some(e.world.cur_sector as i32));
        // JA1_GUARDWIN_SECTOR (1..60): a test pick in place of the hover (rule 5 lock).
        let s0 = std::env::var("JA1_GUARDWIN_SECTOR").ok().and_then(|v| v.parse::<i32>().ok()).filter(|v| (1..=60).contains(v)).map(|v| v - 1).or(s0);
        // Rule 6: the retail message of the guard screen's box on the status line (JA1_GUARDWIN_STATUS = a test text).
        // Rule 7: no status line in SECTOR mode.
        let status = if mode == ja1front::guardwin::Mode::Sector { String::new() } else {
            std::env::var("JA1_GUARDWIN_STATUS").ok()
                .or_else(|| gm.filter(|m| m.box_shown()).and_then(|m| m.box_text()).map(str::to_string)).unwrap_or_default()
        };
        let mut ov = std::collections::HashMap::new();
        let win = guard_window_pic(iso, exe, fonts, &art, s, gm.map_or(s.as_slice(), |m| m.plain_map()), pal, g, &e.world, mode, s0, None, &status, &mut ov);
        let (w, h) = ja1front::guardwin::PIC;
        write_png_wh(&png, &win, pal, w as u32, h as u32).unwrap_or_else(|m| die(format!("{}: {}", png, m)));
    }
    // panel.md "The guide's and Brenda's balloons": JA1_BALLOON_PNG = the island map at the wait of the script's last
    // guide or Brenda balloon (when no merc or Santino balloon came after it).
    // Subtitles on: the box of the first part.
    if let (Ok(png), Some((op, a, sub))) = (std::env::var("JA1_BALLOON_PNG"), play.last_guide.as_ref()) {
        let mut map = ja1front::mapui::MapUi::new(iso, exe, e.seed);
        map.redraw(&e.world).unwrap_or_else(|c| fail("map", c));
        let shot = if *sub {
            let parts = ja1front::balloon::npc_sub_screens(iso, exe, *op, a, &map.img, "PANEL_P.PCC");
            parts.unwrap_or_else(|c| fail("speech balloon", c)).swap_remove(0).1
        } else {
            let (v, _) = ja1front::balloon::npc_screens(iso, exe, *op, a, &map.img).unwrap_or_else(|c| fail("speech balloon", c));
            v[4].clone()
        };
        write_png_wh(&png, &shot, &map.pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", png, m)));
    }
    if let (Ok(png), Some(f)) = (std::env::var("JA1_INV_PNG"), play.inv_last.as_ref()) {
        let pal = palette(iso, ts as i32).unwrap_or_else(|c| fail("palette", c));
        write_png_wh(&png, f, &pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", png, m)));
    }
    // strategic.md "The replay pictures": the middle picture of the last day replay.
    if let (Ok(png), Some((s, pal))) = (std::env::var("JA1_REPLAY_PNG"), play.host.replay_mid.as_ref()) {
        write_png_wh(&png, s, pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", png, m)));
    }
    // strategic.md "The day's verdict" step 5: the last replay picture with the rating word.
    if let (Ok(png), Some((s, pal))) = (std::env::var("JA1_RATING_PNG"), play.host.replay_last.as_ref()) {
        write_png_wh(&png, s, pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", png, m)));
    }
    if let (Ok(png), Some((s, pal))) = (std::env::var("JA1_EOD_PNG"), play.host.eod.as_ref().and_then(|x| x.last.as_ref())) {
        write_png_wh(&png, s, pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", png, m)));
    }
    if let (Ok(png), Some((s, pal))) = (std::env::var("JA1_SUNRISE_PNG"), play.host.sunrise.as_ref().and_then(|x| x.last.as_ref())) {
        write_png_wh(&png, s, pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", png, m)));
    }
    // sound.md "Output": JA1_WAV = the mix of the whole script run.
    if let (Ok(wp), Some(pcm)) = (std::env::var("JA1_WAV"), play.host.sound.wav.as_ref()) {
        std::fs::write(&wp, ja1front::sound::wav_bytes(pcm)).unwrap_or_else(|m| die(format!("{}: {}", wp, m)));
    }
    std::fs::write(out, e.world.image()).unwrap_or_else(|m| die(format!("{}: {}", out, m)));
    play.host.ev.flush();
    if play.host.log_draw.is_some() {
        let (k, sum) = log_count.get();
        let (ring, count) = ja1front::eventlog::lines();
        let n = |p: &str| ring.iter().filter(|l| l.starts_with(p)).count();
        ja1front::elog!("event log draws {} lines {} sum {:016x} msg {} roll {}", k, count, sum, n("ev msg "), ja1front::eventlog::rolls_pushed());
    }
    print!("{}", ja1front::play::script_report(&e.world, &play));
    // JA1_SCREEN_PNG (section 8 "Play script"): the tactical screen of the last pass, drawn from a copy of the world
    // as the last pass left it (after a leave: the world before the leaving pass).
    if let Ok(png) = std::env::var("JA1_SCREEN_PNG") {
        let (mut wc, ts) = match (play.left, play.frame_world.take()) {
            (true, Some((w, t))) => (*w, t),
            _ => (e.world.clone(), e.tileset),
        };
        // SPEC GAP: the faces come from the copy (a merc who died in the sector shows the dead face, not the last
        // frame of the death morph the window shows).
        let mut sc = ja1front::screen::Screen::new(iso, exe, &mut wc).unwrap_or_else(|c| fail("faces", c));
        let (c0, r0) = ja1front::enter::view_tile(&wc);
        // The script's cursor state (section 8 "Hover"); check aid: JA1_CURSOR=TILE puts the mouse over that map
        // tile (the tile cursor, cursor.md "Drawing").
        sc.cursor = play.cursor;
        sc.cont = play.cont;
        if let (Some(v), Some(d)) = (play.drag_value, play.drag) {
            sc.cursor.value = v;
            sc.cursor.tile = d.loop_.cursor_tile;
        }
        if let Ok(t) = std::env::var("JA1_CURSOR") {
            sc.cursor.over_map = 1;
            sc.cursor.tile = t.parse().unwrap_or_else(|_| usage());
        }
        let (cols, rows, _, _) = ja1front::viewmode::world_window(&wc);
        let ovc = play.ov_cursor(&wc);
        ja1front::enter::view_faces(&sc.faces);
        let view = ja1front::enter::render_world_cursor(iso, exe, &mut wc, ts, c0, r0, cols, rows, Some(&mut sc.cursor), play.host.banner.map(|b| (b.text, b.colour)),
                                                             Some(ovc))
            .unwrap_or_else(|c| fail("render", c));
        let mut blink = play.inv_blink;
        let mut idx = sc.draw(iso, exe, &mut wc, ts, &view, cols * 16, rows * 14, &mut blink, true).unwrap_or_else(|c| fail("panel", c));
        // #20 B: the held item at the mouse (the last strip click's mouse_to, else the script's mouse)
        let (mx, my) = play.host.mouse_to.unwrap_or(play.mouse_px.frame_or_out());
        if ja1front::pointer::held_on_screen(iso, exe, &wc, &mut idx, mx, my).unwrap_or_else(|c| fail("pointer", c)) {
            ja1front::elog!("screen held item {} at {} {}", wc.held[0], mx, my);
        }
        // tactical_map.md "Soldier texts": the hit numbers on the screen (record +0x1D2 set, 5 text bytes per slot).
        for k in 0..48usize {
            let r = &wc.soldiers[k * 512..(k + 1) * 512];
            if r[0x1D2] != 0 && r[0x138] != 0 {
                let t: Vec<u8> = wc.dmg_text.get(5 * k..5 * k + 5).unwrap_or(&[]).iter().copied().take_while(|&b| b != 0).collect();
                let s16 = |o: usize| i16::from_le_bytes([r[o], r[o + 1]]);
                ja1front::elog!("screen hit number {} {:?} at {} {}", k, String::from_utf8_lossy(&t), s16(0xD8), s16(0xDA));
            }
            // DrawProjectilePass? 0x17548: a projectile in flight (+0x1C7) and its shadow sprite +0x1C5.
            if (k < 16 || k >= 40) && r[0x1C7] != 0 {
                ja1front::elog!("screen projectile {} sprite {} at {} {}", k, r[0x1C5], i16::from_le_bytes([r[0xF6], r[0xF7]]), i16::from_le_bytes([r[0x9E], r[0x9F]]));
            }
            // Mod gun_roles: the other pellets of a shotgun shot.
            if (k < 16 || k >= 40) && r[0x1BF] == 3 {
                for (sprite, x, y) in ja1logic::guns::air_sprites(k) {
                    ja1front::elog!("screen pellet {} sprite {} at {} {}", k, sprite, x, y);
                }
            }
        }
        // Mods gun_roles and burst: the light and the smoke at the muzzle (shotpic.rs).
        for x in ja1logic::guns::flashes() {
            ja1front::elog!("screen flash {} at {} {} age {} smoke {}", x.slot, x.at.0, x.at.1, x.age, x.smoke as u8);
        }
        for x in ja1logic::guns::hit_numbers() {
            ja1front::elog!("screen hit part {} -{} lane {} at {} {} age {}", x.to, x.damage, x.lane, x.at.0, x.at.1, x.age);
        }
        let (boxes, word) = ja1front::hitnum::SEEN.with(|s| s.borrow().clone());
        for b in boxes {
            ja1front::elog!("screen hit box {} {} {} {}", b.0, b.1, b.2, b.3);
        }
        if let Some(waits) = word {
            ja1front::elog!("screen hover word {}", if waits { "waits" } else { "shown" });
        }
        // The effect records in use: count, kind (0 = a bullet puff / splash, its look's frame) and look.
        for k in 1..16usize {
            let e = &wc.fx_anims[k * 0x12..(k + 1) * 0x12];
            if e[0] != 0 {
                ja1front::elog!("screen effect {} count {} kind {} look {} at {} {}", k, e[0] as i8, e[0xB], e[0xC],
                          i16::from_le_bytes([e[5], e[6]]), i16::from_le_bytes([e[7], e[8]]));
            }
        }
        let mut pal = palette(iso, ts as i32).unwrap_or_else(|c| fail("palette", c));
        // Op 206 pal_cycle (Pal Cycling): the palette after every rotate of the script.
        if !play.host.pal_rot.is_empty() {
            ja1front::elog!("screen pal cycles {}", play.host.pal_rot.len());
        }
        for (f, l) in play.host.pal_rot.drain(..) {
            ja1front::eod::rotate(&mut pal, f, l);
        }
        write_png_wh(&png, &idx, &pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", png, m)));
        // #98 mod ui_revamp (Insert #15017 slice 1a): JA1_WIDE_PNG=OUT JA1_WIDE_CANVAS="W H" (with JA1_SCREEN_PNG):
        // the mod's canvas of W x H game pixels, its view centred on the 1.13b view's centre.
        if let (Ok(out), Ok(cv)) = (std::env::var("JA1_WIDE_PNG"), std::env::var("JA1_WIDE_CANVAS")) {
            let v: Vec<u32> = cv.split_whitespace().map(|s| s.parse().unwrap_or_else(|_| usage())).collect();
            if v.len() != 2 {
                usage();
            }
            let l = ja1front::uirevamp::Layout::new(v[0], v[1]);
            let (vx, vy, vw, vh) = (wc.view_x, wc.view_y, wc.view_w, wc.view_h);
            // JA1_WIDE_AT="COL ROW": centre on that tile instead (the band tests scroll to the edges).
            let at: Vec<i32> = std::env::var("JA1_WIDE_AT").unwrap_or_default().split_whitespace().map(parse_i32).collect();
            let (cc, cr) = if at.len() == 2 { (at[0], at[1]) } else { ((vx + vw / 2) / 16, (vy + vh / 2) / 14) };
            let sv = l.shown_view(cc, cr);
            let mut wide = ja1front::uirevamp::view_image(iso, exe, &mut wc, ts, sv, Some(&mut sc.cursor), play.host.banner.map(|b| (b.text, b.colour)))
                .unwrap_or_else(|c| fail("wide render", c));
            ja1front::uirevamp::draw_band(iso, exe, ja1front::enter::view_sector(wc.cur_sector) as i32, ts, sv, l.view_at(), &mut wide)
                .unwrap_or_else(|c| fail("wide band", c));
            ja1front::uirevamp::top_over(&mut wide);
            ja1front::elog!("wide view {} {} {} {} logic {} {} {} {}", sv.0, sv.1, sv.2, sv.3, wc.view_x, wc.view_y, wc.view_w, wc.view_h);
            let stone = ja1front::panel::panel_data(iso, exe).map(|d| d.stone.clone()).unwrap_or_default();
            let canvas = ja1front::uirevamp::compose(&l, &idx, &wide, 16 * sv.2, 14 * sv.3, |x, y| ja1front::panel::stone_at(&stone, x, y));
            write_png_wh(&out, &canvas, &pal, v[0], v[1]).unwrap_or_else(|m| die(format!("{}: {}", out, m)));
        }
        // JA1_MSG_PNG (with JA1_SCREEN_PNG): the same screen with the script's last message box on it.
        if let (Ok(mp), Some(t)) = (std::env::var("JA1_MSG_PNG"), play.last_box.as_deref()) {
            let mut boxed = idx.clone();
            ja1front::msgbox::draw_tactical(iso, exe, ts, &ja1front::msgbox::game_bytes(t), &mut boxed).unwrap_or_else(|c| fail("message box", c));
            write_png_wh(&mp, &boxed, &pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", mp, m)));
        }
        // JA1_PAGES_PNG (with JA1_SCREEN_PNG): the script's last debug pages over the same screen, one PNG per page
        // (page 1 = JA1_PAGES_PNG=NAME.png, pages 2..4 = NAME_2.png .. NAME_4.png).
        if let (Ok(pp), Some(k)) = (std::env::var("JA1_PAGES_PNG"), play.last_pages) {
            for (n, page) in ja1front::debugpage::pages_of(&wc, k).iter().enumerate() {
                let mut img = idx.clone();
                ja1front::debugpage::draw_on(iso, exe, page, &mut img).unwrap_or_else(|c| fail("debug page", c));
                let f = if n == 0 { pp.clone() } else { format!("{}_{}.png", pp.trim_end_matches(".png"), n + 1) };
                write_png_wh(&f, &img, &pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", f, m)));
            }
        }
        // JA1_AGAIN_PNG (with JA1_SCREEN_PNG): the same screen with the box of the script's last key L.
        if let (Ok(ap), true) = (std::env::var("JA1_AGAIN_PNG"), play.last_again) {
            if let Some((img, _)) = ja1front::balloon::say_again(iso, exe, &wc, "PANEL_P.PCC", &idx).unwrap_or_else(|c| fail("say again", c)) {
                write_png_wh(&ap, &img, &pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", ap, m)));
            }
        }
        // JA1_POPUP_PNG (with JA1_SCREEN_PNG): the same screen at the end wait of the script's last tile popup.
        if let (Ok(pp), Some(p)) = (std::env::var("JA1_POPUP_PNG"), play.last_popup) {
            sc.cursor.over_map = 0;
            ja1front::enter::view_faces(&sc.faces);
            let view = ja1front::enter::render_world_cursor(iso, exe, &mut wc, ts, c0, r0, cols, rows, Some(&mut sc.cursor), play.host.banner.map(|b| (b.text, b.colour)),
                                                                 Some(ovc))
                .unwrap_or_else(|c| fail("render", c));
            let mut blink = play.inv_blink;
            let clean = sc.draw(iso, exe, &mut wc, ts, &view, cols * 16, rows * 14, &mut blink, true).unwrap_or_else(|c| fail("panel", c));
            let (v, wait) = popup_on(iso, exe, &idx, &clean, &p);
            write_png_wh(&pp, &v[wait], &pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", pp, m)));
        }
        // JA1_HOLD_PNG + JA1_HOLD=K (with JA1_SCREEN_PNG): the same screen with the card of a hold on slot K's bars
        // (the #73 mod grows it; a `stat tips` line gives its numbers).
        if let (Ok(hp), Some(k)) = (std::env::var("JA1_HOLD_PNG"), std::env::var("JA1_HOLD").ok().and_then(|k| k.parse::<u8>().ok())) {
            let mut img = idx.clone();
            sc.popup(iso, exe, &mut wc, k.min(7), true, &mut img).unwrap_or_else(|c| fail("popup", c));
            if let Some(p) = ja1front::screen::stat_penalty(&mut wc, k.min(7) as usize) {
                let l = ja1front::screen::stats_lost(&wc, k.min(7) as usize);
                let (hw, ht) = ja1front::panel::hit_shares(&p);
                println!("stat tips {} ap {} of {} wounds {} {} tired {} {} base {} hit {} {} lost {} {} {}", k, p[0], p[1], p[2],
                         p[4], p[3], p[5], p[6], hw, ht, l[0], l[1], l[2]);
            }
            write_png_wh(&hp, &img, &pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", hp, m)));
        }
        // JA1_STATS_PNG (with JA1_SCREEN_PNG): the same screen with the stat popups of a last `statkey` line on it.
        if let (Ok(sp), Some(ks)) = (std::env::var("JA1_STATS_PNG"), play.stat_shown.as_ref()) {
            let mut img = idx.clone();
            for &k in ks {
                sc.popup(iso, exe, &mut wc, k, false, &mut img).unwrap_or_else(|c| fail("popup", c));
            }
            write_png_wh(&sp, &img, &pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", sp, m)));
        }
        // JA1_BATTLE_PNG (with JA1_SCREEN_PNG): the same screen with the script's last battle box on it.
        if let (Ok(bp), Some((s, n, k))) = (std::env::var("JA1_BATTLE_PNG"), play.last_battle) {
            let mut boxed = idx.clone();
            ja1front::battlebox::draw_tactical(iso, exe, ts, s, n, k, &mut boxed).unwrap_or_else(|c| fail("battle box", c));
            // After the Leave path's fade out the palette is black (strategic.md "The battle show").
            let black = [0u8; 768];
            write_png_wh(&bp, &boxed, if play.last_battle_dark { &black } else { &pal }, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", bp, m)));
        }
        // JA1_PANEL_PNG (with JA1_SCREEN_PNG): the same screen with the script's last Control Panel as its `opt`
        // lines left it (panel.md "The Control Panel").
        if let (Ok(cp), Some(log)) = (std::env::var("JA1_PANEL_PNG"), play.ctl_log.as_ref()) {
            let (c, d) = (ja1front::common(iso).unwrap_or_else(|c| fail("palette", c)),
                          ja1front::panel::panel_data(iso, exe).unwrap_or_else(|c| fail("panel", c)));
            // Opening step 2: the panel lies over the dark view.
            ja1front::enter::darken_next();
            ja1front::enter::view_faces(&sc.faces);
            let dv = ja1front::enter::render_world_cursor(iso, exe, &mut wc, ts, c0, r0, cols, rows, Some(&mut sc.cursor),
                                                          play.host.banner.map(|b| (b.text, b.colour)), Some(ovc))
                .unwrap_or_else(|c| fail("render", c));
            let mut blink = play.inv_blink;
            let under = sc.draw(iso, exe, &mut wc, ts, &dv, cols * 16, rows * 14, &mut blink, true).unwrap_or_else(|c| fail("panel", c));
            let mut img = under.clone();
            let mut table0 = c.remap[0];
            let mut p = ja1front::panel::Painter { d: &d, buf: &mut img, table0: &mut table0, table29: ja1front::panel::table29(&c) };
            ja1front::ctlpanel::paint(&mut p, &under, log);
            write_png_wh(&cp, &img, &pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", cp, m)));
        }
        // JA1_DISARM_PNG (with JA1_SCREEN_PNG): the same screen with the script's last op 345 disarm_ask question
        // (the merc-face question box, PANEL_P.PCC).
        if let (Ok(dp), Some((t, p, n))) = (std::env::var("JA1_DISARM_PNG"), play.host.disarm_last.as_ref()) {
            let v = ja1front::question::face_screens_chance(iso, exe, t, *p, n, "PANEL_P.PCC", &idx, play.host.disarm_chance)
                .unwrap_or_else(|c| fail("question box", c));
            write_png_wh(&dp, &v[0], &pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", dp, m)));
        }
        // JA1_DOOR_PNG (with JA1_SCREEN_PNG): the same screen with every frame of the script's last door film drawn
        // at its place (the film's last frame).
        if let (Ok(dp), Some((_, x, y, data))) = (std::env::var("JA1_DOOR_PNG"), play.last_door_film.as_ref()) {
            let mut img = idx.clone();
            if let Some(mut f) = ja1front::flc::Flc::new(data) {
                while f.next_frame(&mut img, *x, *y) {}
            }
            write_png_wh(&dp, &img, &pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", dp, m)));
        }
        // JA1_ANIMPOP_PNG (with JA1_SCREEN_PNG): the same screen with the last frame of the script's last drown /
        // injection popup on it.
        if let (Ok(ap), Some((slot, flag, selected))) = (std::env::var("JA1_ANIMPOP_PNG"), play.last_anim_popup) {
            if let Ok(f) = ja1front::popup::frames(exe, slot, selected, flag) {
                let mut img = idx.clone();
                if let Some(fr) = f.last() {
                    ja1front::popup::blit(fr, &mut img);
                }
                write_png_wh(&ap, &img, &pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", ap, m)));
            }
        }
        // JA1_BALLOON_PNG (with JA1_SCREEN_PNG): the same screen at the wait of the script's last speech balloon.
        if let (Ok(bp), true) = (std::env::var("JA1_BALLOON_PNG"), play.last_santino) {
            let (v, _) = ja1front::balloon::santino_screens(iso, exe, &ja1front::balloon::santino_text(iso, exe, 0), &idx)
                .unwrap_or_else(|c| fail("speech balloon", c));
            write_png_wh(&bp, &v[4], &pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", bp, m)));
        } else if let (Ok(bp), Some((rec, q, t, nat))) = (std::env::var("JA1_BALLOON_PNG"), play.last_balloon.as_ref()) {
            let (v, _) = ja1front::balloon::reaction_screens(iso, exe, rec, *q, *nat, ja1front::ctlpanel::sub_byte(wc.update.opt_step_text), &idx)
                .unwrap_or_else(|c| fail("speech balloon", c));
            write_png_wh(&bp, &v[4], &pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", bp, m)));
            // PNG_text.png: the same wait with the mouse on the face (panel.md "Speech balloon" step 7: the weapon
            // text over the face) when the merc message has one.
            if let (false, Some(spot)) = (t.is_empty(), ja1front::balloon::last_face()) {
                let mut img = v[4].clone();
                ja1front::balloon::wait_text(iso, exe, &mut img, &spot, t.as_bytes()).unwrap_or_else(|c| fail("speech balloon", c));
                let tp = format!("{}_text.png", bp.trim_end_matches(".png"));
                write_png_wh(&tp, &img, &pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", tp, m)));
            }
        }
    }
    // JA1_CORPSE_PNG: the script's last op 292 corpse_ask question over the island map as the script left it.
    // With the wait row's frame 0 in the box; PNG_go.png = the box of the answer's row (its last shown frame).
    if let (Ok(png), Some((cost, can, yes))) = (std::env::var("JA1_CORPSE_PNG"), play.host.corpse_last) {
        let mut map = ja1front::mapui::MapUi::new(iso, exe, e.seed);
        map.redraw(&e.world).unwrap_or_else(|c| fail("map", c));
        let mut v = ja1front::question::screens(iso, exe, &ja1front::dayloop::corpse_text(cost), None, &map.img)
            .unwrap_or_else(|c| fail("question box", c));
        let (wr, yr, nr) = ja1front::dayloop::corpse_rows(can);
        let arc = ja1front::dayloop::CORPSE_ARC;
        let wait = ja1front::sanim::load(iso, exe, arc, wr, None).unwrap_or_else(|c| fail("sanim", c));
        wait.put(&mut v[0], 0);
        write_png_wh(&png, &v[0], &map.pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", png, m)));
        let go = ja1front::sanim::load(iso, exe, arc, if yes { yr } else { nr }, None).unwrap_or_else(|c| fail("sanim", c));
        let mut g = ja1front::question::go_screen(iso, exe, &map.img, &go).unwrap_or_else(|c| fail("sanim", c));
        go.put(&mut g, go.shown().saturating_sub(1));
        let gp = format!("{}_go.png", png.trim_end_matches(".png"));
        write_png_wh(&gp, &g, &map.pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", gp, m)));
    }
    // JA1_RAISE_PNG: the script's last op 297 salary box over the island map as the script left it, after every
    // press of its line that did not end the box.
    if let (Ok(png), Some((prof, nick, start, keys))) = (std::env::var("JA1_RAISE_PNG"), play.host.raise_last.as_ref()) {
        let mut map = ja1front::mapui::MapUi::new(iso, exe, e.seed);
        map.redraw(&e.world).unwrap_or_else(|c| fail("map", c));
        let mut b = ja1front::salary::Screen::new(iso, exe, *prof, nick, *start, &map.img)
            .unwrap_or_else(|c| fail("salary box", c));
        for &k in keys {
            let mut o = b.offer();
            if matches!(o.press(k), ja1front::salary::Press::End(_)) {
                break;
            }
            b.press(k);
        }
        write_png_wh(&png, &b.img, &map.pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", png, m)));
    }
    // JA1_MICKY_PNG: the gun dealer's panel over the island map as the script's last `micky` line left it.
    if let (Ok(png), Some(s)) = (std::env::var("JA1_MICKY_PNG"), play.micky_last.as_ref()) {
        let mut map = ja1front::mapui::MapUi::new(iso, exe, e.seed);
        map.redraw(&e.world).unwrap_or_else(|c| fail("map", c));
        let art = ja1front::mickyui::Art::load(iso, exe).unwrap_or_else(|| die("no DAT/DGMICK.DAT".into()));
        let img = art.draw(&map.img, &map.pal, &e.world, s, 0, 0, None);
        write_png_wh(&png, &img, &map.pal, SW, SH).unwrap_or_else(|m| die(format!("{}: {}", png, m)));
    }
    // Debug picture of the end state: JA1_SCRIPT_PNG=OUT [JA1_VIEW="COL ROW COLS ROWS"] (default: the whole map).
    if let Ok(png) = std::env::var("JA1_SCRIPT_PNG") {
        let v: Vec<i32> = std::env::var("JA1_VIEW").unwrap_or("0 0 56 56".into()).split_whitespace()
            .map(parse_i32).collect();
        if v.len() != 4 {
            usage();
        }
        let ts = e.tileset;
        let pal = palette(iso, ts as i32).unwrap_or_else(|c| fail("palette", c));
        let idx = ja1front::enter::render_world(iso, exe, &mut e.world, ts, v[0], v[1], v[2], v[3])
            .unwrap_or_else(|c| fail("render", c));
        write_png_wh(&png, &idx, &pal, 16 * v[2] as u32, 14 * v[3] as u32).unwrap_or_else(|m| die(format!("{}: {}", png, m)));
    }
    exit(0)
}
