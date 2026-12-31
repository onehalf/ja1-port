//! The play settings file `ja1.cfg` (port option, not in the original): `key = value` lines, `#` comments. The game
//! reads it at the start and gives each value to its environment variable; a variable that the environment already
//! sets wins (the tests set them). `--setup` (setup.rs) shows the same options as switches and writes the file.

/// One option: the file key, the environment variable (empty = only the setup reads it), the values as
/// (file value, variable value, setup label), the default value index, the setup row label and its help line.
pub struct Opt {
    pub key: &'static str,
    /// Insert #14391 (#87): the setup tab of the option.
    pub cat: Cat,
    /// The option this one depends on (a child row, └ on the setup screen).
    pub parent: Option<&'static str>,
    /// The help card's MODS page flips it while the game runs (config::live).
    pub live: bool,
    /// Insert #15947 part 1: what the option changes; validate/mods_diff.py and mods_campaign.py build their runs
    /// from it (`ja1-port --list-opts`).
    pub kind: Kind,
    /// Insert #15947 part 1: the value index that plays as 1.13b (with the parent off, any value does: then 0 or the
    /// default).
    pub b113: usize,
    /// Insert #15947 later item: where a player changes it (setup row, H card MODS row, LOG tab, tab bar).
    pub ui: Ui,
    pub env: &'static str,
    pub values: &'static [(&'static str, &'static str, &'static str)],
    pub default: usize,
    pub label: &'static str,
    pub help: &'static str,
}

/// Insert #15947 part 1: what an option changes. Setup = the window, mouse, sound and films (no game state); Display =
/// what the screens draw; Input = what a key or a click does; Rule = the results of play; Content = which game data
/// loads (the Deadly Games mercs, voices and faces).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Setup,
    Display,
    Input,
    Rule,
    Content,
}

impl Kind {
    pub fn name(self) -> &'static str {
        ["setup", "display", "input", "rule", "content"][self as usize]
    }
}

/// Insert #15947 part 1: `ja1-port --list-opts`, one TSV row per option: key, variable, kind, 1.13b value index,
/// default index, the variable values (comma list), the parent key (`-` = none), the ja1.cfg values (comma list; part
/// 2: scripts/package.sh writes ja1.cfg.example from them) and the setup label.
pub fn list_opts() -> String {
    let mut out = String::from("key\tenv\tkind\tb113\tdefault\tvalues\tparent\tcfg\tlabel\n");
    for o in OPTS.iter() {
        let v: Vec<&str> = o.values.iter().map(|v| v.1).collect();
        let c: Vec<&str> = o.values.iter().map(|v| v.0).collect();
        out += &format!("{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n", o.key, o.env, o.kind.name(), o.b113, o.default, v.join(","),
                        o.parent.unwrap_or("-"), c.join(","), o.label);
    }
    out
}

/// Insert #14391 (#87), tabs of Insert #15806 part 2: the setup tabs, in strip order. The question each one answers:
/// SETUP the window, mouse, sound and films; CONTROLS what a key or a click does; DISPLAY what the view, the cards and
/// the boxes show (2026-12-16: VIEW and INFO are one tab); RULES the results of play (Fixes and the 1.15m
/// switches); CAMPAIGN the new game's level, merc traits, the guns and the Deadly Games content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cat {
    Setup,
    Controls,
    Display,
    Rules,
    Campaign,
}

impl Cat {
    /// The tabs in strip order.
    pub const ALL: [Cat; 5] = [Cat::Setup, Cat::Controls, Cat::Display, Cat::Rules, Cat::Campaign];

    /// The tab name on the strip.
    pub fn name(self) -> &'static str {
        ["SETUP", "CONTROLS", "DISPLAY", "RULES", "CAMPAIGN"][self as usize]
    }

    /// The help head of the tab.
    pub fn head(self) -> &'static str {
        ["Setup", "Controls", "Display", "Rules", "Campaign"][self as usize]
    }

    /// The idle help of the tab: the question that it answers (#87).
    pub fn question(self) -> &'static str {
        [
            "Pull the lever to play. Esc or the door quits. Tabs or Tab key: the mods, by what they change.",
            "What a key or a click does. Off = as 1.13b.",
            "What the view, the cards and the boxes show. Off = as 1.13b.",
            "Rules change the results of play. Most are switches of the 1.15m fan patch (DarzaR).",
            "The level of a new game, merc traits, guns and Deadly Games content. Off = as 1.13b.",
        ][self as usize]
    }
}

/// Insert #14391 (#87 mock 1), Insert #15806 part 2, Insert #16295 (Steady aim moved to the left column for Quest items): the options that start the right column of their tab (the rows
/// above fill the left column; a column also ends after 7 rows).
pub const RIGHT_TOP: [&str; 5] = ["music", "item_hand", "aim_browser", "air", "dg_mercs"];

/// Where a player changes an option (Insert #15947 later item: one field in place of the lists MODS_ONLY, LOG_ONLY,
/// NOT_ON_MODS and TAB_ONLY).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ui {
    /// A setup row; a live option also has an H card MODS row (when its parent is off in the setup).
    Both,
    /// Insert #14531 item 7 (the maintainer 2026-11-28: "Place/Shown/Hidden Eyes/Enemy Marks belong on the H screen"): a live
    /// option with no setup row; only the H card MODS page (and its keys) change it. Its ja1.cfg key and variable stay.
    /// Insert #15806 part 3: also the 6 sub-settings that a player changes in play (Face, Rsv AP, and the UI revamp
    /// rows Sector intel, Edge scroll, Middle, Pan); the MODS page shows them (helpcard::mods_alone opens it with the
    /// help card off).
    Mods,
    /// #107: a setup row and no H card MODS row (the MODS page stays one sheet with its volume rows): the setup
    /// TACTICAL row turns `event_log` on.
    Setup,
    /// #107 Insert #15255: no setup row and no MODS row; the H card LOG tab (and key J) change it.
    Log,
    /// #98 Insert #15263 part 2c: no setup row and no MODS row; a tab of the ui_revamp tab bar changes it.
    Tab,
    /// the maintainer 2026-12-16: no row on any screen while the mod is on hold (#98 UI revamp); only its ja1.cfg line and its
    /// variable change it.
    File,
}

impl Opt {
    /// #139: each game keeps its own value (GAME.CFG, gamecfg.rs): the tabs RULES and CAMPAIGN. The other tabs are one
    /// set for all games.
    pub fn per_game(&self) -> bool {
        matches!(self.cat, Cat::Rules | Cat::Campaign)
    }

    /// The setup screen has a row for it.
    pub fn setup_row(&self) -> bool {
        matches!(self.ui, Ui::Both | Ui::Setup)
    }

    /// Live, but never an H card MODS row (#107: the LOG tab, the tab bar or the setup row change it).
    pub fn not_on_mods(&self) -> bool {
        matches!(self.ui, Ui::Setup | Ui::Log | Ui::Tab | Ui::File)
    }

    /// A lever switch: two values, off then on.
    pub fn lever(&self) -> bool {
        self.values.len() == 2 && self.values[0].0 == "off" && self.values[1].0 == "on"
    }
}

const ONOFF: &[(&str, &str, &str)] = &[("off", "0", "Off"), ("on", "1", "On")];

/// Index of option `key` in OPTS (compile time; a wrong key does not build).
const fn idx(key: &str) -> usize {
    let mut i = 0;
    while i < OPTS.len() {
        let (a, b) = (OPTS[i].key.as_bytes(), key.as_bytes());
        if a.len() == b.len() {
            let mut j = 0;
            while j < a.len() && a[j] == b[j] {
                j += 1;
            }
            if j == a.len() {
                return i;
            }
        }
        i += 1;
    }
    panic!("no such option key")
}

/// Index of option `key` in OPTS at run time (panics on a wrong key).
pub fn idx_rt(key: &str) -> usize {
    OPTS.iter().position(|o| o.key == key).expect("no such option key")
}

pub const FULLSCREEN: usize = idx("fullscreen");
pub const SOFT_PIXELS: usize = idx("soft_pixels");
pub const SCANLINES: usize = idx("scanlines");
pub const MOUSE: usize = idx("capture_mouse");
pub const MUSIC: usize = idx("music");
pub const SOUND_QUALITY: usize = idx("sound_quality");
pub const MUTE_WHEN_AWAY: usize = idx("mute_when_away");
pub const SUBTITLES: usize = idx("subtitles");
pub const TITLE_FILMS: usize = idx("title_films");
pub const INTRO: usize = idx("intro");
pub const UI_REVAMP: usize = idx("ui_revamp");
pub const MENU_BAR: usize = idx("menu_bar");
pub const START_SETUP: usize = idx("start_setup");
pub const ENEMY_ROW: usize = idx("enemy_row");
pub const POINTER_SPEED: usize = idx("pointer_speed");
pub const FIXES: usize = idx("fixes");
pub const QOL_KEYS: usize = idx("qol_keys");
pub const MIDDLE_CLICK: usize = idx("middle_click");
pub const TURN_WARN: usize = idx("turn_warn");
pub const TURN_WARN_RESERVE: usize = idx("turn_warn_reserve");
pub const RESTORE_LIST: usize = idx("restore_list");
pub const ITEM_HAND: usize = idx("item_hand");
pub const QUIET_PICKUP: usize = idx("quiet_pickup");
pub const HELP_CARD: usize = idx("help_card");
pub const OFFICE_SAVE: usize = idx("office_save");
pub const QUIT_SAVE: usize = idx("quit_save");
pub const SECTOR_INTEL: usize = idx("sector_intel");
pub const EDGE_SCROLL: usize = idx("edge_scroll");
pub const MIDDLE_BUTTON: usize = idx("middle_button");
pub const VIEW_SCROLL: usize = idx("view_scroll");
pub const MINI_MAP: usize = idx("mini_map");
pub const ACT_BAR: usize = idx("act_bar");
pub const ENEMY_MARKS: usize = idx("enemy_marks");
pub const SPOTTED_EYE: usize = idx("spotted_eye");
pub const MARKS_PLACE: usize = idx("marks_place");
pub const MARKS_SHOWN: usize = idx("marks_shown");
pub const HIDDEN_SPOTTER: usize = idx("hidden_spotter");
pub const AIM_BROWSER: usize = idx("aim_browser");
pub const AIM_CHANCE: usize = idx("aim_chance");
pub const ITEM_PING: usize = idx("item_ping");
pub const EVENT_LOG: usize = idx("event_log");
pub const LOG_WINDOW: usize = idx("log_window");
pub const NOISE_MSGS: usize = idx("noise_msgs");
pub const STAT_TIPS: usize = idx("stat_tips");
pub const STAT_PROGRESS: usize = idx("stat_progress");
pub const ITEM_STATS: usize = idx("item_stats");
pub const SHORT_TEXT: usize = idx("short_text");
pub const ITEM_VOICE: usize = idx("item_voice");
pub const ACTION_CHANCE: usize = idx("action_chance");
pub const MERC_LOOKS: usize = idx("merc_looks");
pub const COVER: usize = idx("cover");
pub const MERC_PERKS: usize = idx("merc_perks");
pub const JOKE_TRAITS: usize = idx("joke_traits");
pub const PERK_DISPLAY: usize = idx("perk_display");
pub const DG_MERCS: usize = idx("dg_mercs");
pub const DG_VOICES: usize = idx("dg_voices");
pub const DG_FACES: usize = idx("dg_faces");
pub const DG_LINES: usize = idx("dg_lines");
pub const MORE_BARKS: usize = idx("more_barks");
pub const BARK_PACK: usize = idx("bark_pack");
pub const GEAR: usize = idx("gear");
pub const INV: usize = idx("inv");
pub const AIM: usize = idx("aim");
pub const IMPACT: usize = idx("impact");
pub const AIR: usize = idx("air");

pub const GUNS: usize = idx("guns");

/// The parts of the mod `guns` (#123): the ja1.cfg key that each one had before 2026-12-16 and its variable. They have no
/// row and no ja1.cfg line now. A test or a launcher can still set one variable; it wins over JA1_GUNS.
pub const GUN_PARTS: [(&str, &str); 10] = [
    ("gun_roles", "JA1_GUN_ROLES"), ("burst", "JA1_BURST"), ("more_guns", "JA1_MORE_GUNS"), ("attachments", "JA1_ATTACHMENTS"),
    ("gun_drop", "JA1_GUN_DROP"), ("gun_kit", "JA1_GUN_KIT"), ("micky", "JA1_MICKY"), ("ammo_types", "JA1_AMMO_TYPES"),
    ("gun_art", "JA1_GUN_ART"), ("ammo_art", "JA1_AMMO_ART"),
];
/// The parts that only change pictures: an old ja1.cfg line with one of them does not turn the mod on.
const GUN_PICTURES: [&str; 2] = ["gun_art", "ammo_art"];

/// The variables that `guns` = `v` (JA1_GUNS) gives: each part that `is_set` does not report, on; nothing with the mod off.
pub fn guns_pairs(v: Option<&str>, is_set: impl Fn(&str) -> bool) -> Vec<(&'static str, &'static str)> {
    if index_of(&OPTS[GUNS], v) != 1 {
        return vec![];
    }
    GUN_PARTS.iter().filter(|(_, e)| !is_set(e)).map(|&(_, e)| (e, "1")).collect()
}

/// The game start, after load_into_env: JA1_GUNS sets the variables of its parts.
pub fn guns_into_env() {
    for (k, val) in guns_pairs(std::env::var("JA1_GUNS").ok().as_deref(), |k| std::env::var_os(k).is_some()) {
        std::env::set_var(k, val);
    }
}

pub const OPTS: [Opt; 75] = [
    // ---- tab SETUP ----
    Opt { key: "fullscreen", cat: Cat::Setup, parent: None, live: false, kind: Kind::Setup, b113: 0, ui: Ui::Both, env: "JA1_FULLSCREEN", values: ONOFF, default: 0,
          label: "Fullscreen", help: "ON: the whole screen; the picture keeps its shape. OFF: a window." },
    Opt { key: "window_size", cat: Cat::Setup, parent: None, live: false, kind: Kind::Setup, b113: 0, ui: Ui::Both, env: "JA1_WINDOW_SCALE",
          values: &[("2", "2", "2x"), ("3", "3", "3x"), ("4", "4", "4x"), ("5", "5", "5x")], default: 2,
          label: "Window", help: "From 640 x 400 (2x) up to 1600 x 1000 (5x)." },
    Opt { key: "soft_pixels", cat: Cat::Setup, parent: None, live: false, kind: Kind::Setup, b113: 0, ui: Ui::Both, env: "JA1_PIXELS", values: &[("off", "sharp", "Off"), ("on", "smooth", "On")],
          default: 0, label: "Soft pixels", help: "Soft edges, not square pixels." },
    Opt { key: "scanlines", cat: Cat::Setup, parent: None, live: false, kind: Kind::Setup, b113: 0, ui: Ui::Both, env: "JA1_SCANLINES", values: ONOFF, default: 0,
          label: "Scanlines", help: "Dark lines on the 320 x 200 screens, as an old monitor." },
    Opt { key: "capture_mouse", cat: Cat::Setup, parent: None, live: false, kind: Kind::Setup, b113: 0, ui: Ui::Both, env: "JA1_MOUSE", values: &[("off", "desktop", "Off"), ("on", "dos", "On")], default: 1,
          label: "Grab mouse", help: "The window holds the mouse. Ctrl+F10 frees it." },
    Opt { key: "pointer_speed", cat: Cat::Setup, parent: Some("capture_mouse"), live: false, kind: Kind::Setup, b113: 0, ui: Ui::Both, env: "JA1_POINTER_SPEED",
          values: &[("slow", "0.5", "Slow"), ("original", "1", "Same"), ("fast", "2", "Fast")], default: 1,
          label: "Speed", help: "Pointer speed. Same = as in DOS." },
    Opt { key: "music", cat: Cat::Setup, parent: None, live: false, kind: Kind::Setup, b113: 0, ui: Ui::Both, env: "JA1_MUSIC", values: ONOFF, default: 1,
          label: "Music", help: "ON: the music starts on. OFF: it starts off (the Control Panel switches it)." },
    // #130 (Insert #16557 part 2): Clean = the band-limited read of the samples (sound.rs `clean_sound`), Classic = the
    // nearest byte of 1.13b.
    Opt { key: "sound_quality", cat: Cat::Setup, parent: None, live: false, kind: Kind::Setup, b113: 0, ui: Ui::Both, env: "JA1_SOUND_QUALITY",
          values: &[("classic", "classic", "DOS"), ("clean", "clean", "Clean")], default: 1,
          label: "Sound", help: "CLEAN: smooth effects, no false high tones. DOS: as in the DOS game." },
    Opt { key: "mute_when_away", cat: Cat::Setup, parent: None, live: false, kind: Kind::Setup, b113: 0, ui: Ui::Both, env: "JA1_MUTE_UNFOCUSED", values: ONOFF, default: 1,
          label: "Mute away", help: "No sound while another window has the focus." },
    Opt { key: "subtitles", cat: Cat::Setup, parent: None, live: false, kind: Kind::Setup, b113: 0, ui: Ui::Both, env: "JA1_SUBTITLES", values: ONOFF, default: 0,
          label: "Subtitles", help: "Always show the text of speech." },
    Opt { key: "title_films", cat: Cat::Setup, parent: None, live: false, kind: Kind::Setup, b113: 0, ui: Ui::Both, env: "JA1_TITLE_FILMS", values: ONOFF, default: 1,
          label: "Title films", help: "Logo, title and credits at the start." },
    Opt { key: "intro", cat: Cat::Setup, parent: None, live: false, kind: Kind::Setup, b113: 0, ui: Ui::Both, env: "JA1_INTRO", values: ONOFF, default: 1,
          label: "Intro film", help: "The island film at a new game." },
    // The maintainer 2026-12-06: players went to the game and missed the setup; a plain start (a double-click, no arguments)
    // opens the setup screen first (main.rs), its lever starts the game. OFF = the #13506 start (title films, menu).
    Opt { key: "start_setup", cat: Cat::Setup, parent: None, live: false, kind: Kind::Setup, b113: 0, ui: Ui::Both, env: "JA1_START_SETUP", values: ONOFF, default: 1,
          label: "Setup first", help: "ON: a double-click opens this setup screen, the lever starts the game. OFF: the game starts at once." },
    // ---- tab CONTROLS ----
    // Insert #14169 + #14170 (page 1 slot 15): keys and clicks that 1.13b does not have; input only, no game rules.
    Opt { key: "qol_keys", cat: Cat::Controls, parent: None, live: true, kind: Kind::Input, b113: 0, ui: Ui::Both, env: "JA1_QOL_KEYS", values: ONOFF, default: 1,
          label: "Quick keys",
          help: "ON: I closes the inventory, Escape or M the Map Screen; the wheel and the face middle click work. OFF: only the 1.13b keys." },
    // Insert #14362 (child of qol_keys on tab CONTROLS; live switch, a row on the H card MODS page): what a middle
    // click on a face does (with qol_keys on).
    Opt { key: "middle_click", cat: Cat::Controls, parent: Some("qol_keys"), live: true, kind: Kind::Input, b113: 0, ui: Ui::Mods, env: "JA1_MIDDLE_CLICK", values: &[("select", "0", "Select"), ("center", "1", "Center")], default: 0,
          label: "Face",
          help: "Middle click on a merc face. SELECT: selects the merc and centers the view. CENTER: centers the view only." },
    // X08 ARROWS (#70 row 40): no switch in 1.15m (always on there).
    Opt { key: "arrows", cat: Cat::Controls, parent: None, live: false, kind: Kind::Input, b113: 0, ui: Ui::Both, env: "JA1_ARROWS", values: ONOFF, default: 0,
          label: "Arrow keys",
          help: "Assignment screen: with a merc selected, arrows pick the merc and scroll the inventory pool." },
    // #92 Insert #15217 (mock 3 variant A c14720): in a turn-based fight the first end-turn order (key D, DONE) shows
    // "N MERCS CAN STILL ACT" while a merc has the AP for a step or a shot; a second one ends the turn (play.rs).
    Opt { key: "turn_warn", cat: Cat::Controls, parent: None, live: true, kind: Kind::Input, b113: 0, ui: Ui::Both, env: "JA1_TURN_WARN", values: ONOFF, default: 0,
          label: "Turn warning",
          help: "In a fight, D or DONE with a merc that has AP for a step or a shot shows how many can act. A second D ends the turn." },
    // Insert #15649 part 2 T1: KEEP = a merc counts only when his AP left minus his reserve (the red AP number on the
    // face, +0xEF) pays a step or a shot; SPEND = the reserve is not read (the rule of Insert #15217).
    Opt { key: "turn_warn_reserve", cat: Cat::Controls, parent: Some("turn_warn"), live: true, kind: Kind::Input, b113: 0, ui: Ui::Mods, env: "JA1_TURN_WARN_RESERVE", values: &[("keep", "0", "Keep"), ("spend", "1", "Use")], default: 0,
          label: "Rsv AP",
          help: "KEEP: counts a merc only when his AP above the reserve pays a step or a shot. USE: counts his whole AP." },
    // #91 (mock v3 c17074): Alt+R shows the quick save and the kept sets as a list (restorelist.rs). Setup only: one
    // more H card MODS row moves its groups to a second sheet.
    Opt { key: "restore_list", cat: Cat::Controls, parent: None, live: false, kind: Kind::Input, b113: 0, ui: Ui::Both, env: "JA1_RESTORE_LIST", values: ONOFF, default: 0,
          label: "Restore list",
          help: "ON: Alt+R shows the quick save and the last kept saves in a list. Pick one to go back to it. OFF: only the quick save." },
    // Insert #14260 (replaces the Shift part of #14178; no setup row, page 0): when the pick-up hand shows over an
    // item on the ground in walk mode. Ctrl (the 1.13b hand cursor) picks up at once with every value.
    Opt { key: "item_hand", cat: Cat::Controls, parent: None, live: false, kind: Kind::Input, b113: 0, ui: Ui::Both, env: "JA1_ITEM_HAND", values: &[("1.13b", "0", "Now"), ("slow", "1", "Wait"), ("off", "2", "Off")], default: 0,
          label: "Hand",
          help: "The pick-up hand over an item in walk mode. NOW: as 1.13b. WAIT: half a second later. OFF: never. Ctrl still gives it." },
    // Insert #14242 (page 2 slot 13; page 1 has no free row): a ground pick-up opens the inventory without the item's
    // voice and info box (picture items still show their picture). Off = 1.13b.
    Opt { key: "quiet_pickup", cat: Cat::Controls, parent: None, live: false, kind: Kind::Input, b113: 0, ui: Ui::Both, env: "JA1_QUIET_PICKUP", values: ONOFF, default: 0,
          label: "Quiet pickup",
          help: "No voice and no box at a pick-up." },
    // #82 Insert #14228 (page 1 slot 16, under Fixes beside Quick keys): key H opens the help card (helpcard.rs).
    Opt { key: "help_card", cat: Cat::Controls, parent: None, live: false, kind: Kind::Display, b113: 0, ui: Ui::Both, env: "JA1_HELP_CARD", values: ONOFF, default: 1,
          label: "Help card",
          help: "Key H: keys, mouse and mods on one card." },
    // #150: a game that ends in the office goes on there (exitsave.rs).
    Opt { key: "office_save", cat: Cat::Controls, parent: None, live: false, kind: Kind::Input, b113: 0, ui: Ui::Both, env: "JA1_OFFICE_SAVE", values: ONOFF, default: 1,
          label: "Office save",
          help: "ON: quit in the office and Continue Game goes on there next time. OFF: use Restore Game to load a save." },
    // #150 (2026-12-30: off by default): a close of the window in a sector makes a quick save (exitsave.rs).
    Opt { key: "quit_save", cat: Cat::Controls, parent: None, live: false, kind: Kind::Input, b113: 0, ui: Ui::Both, env: "JA1_QUIT_SAVE", values: ONOFF, default: 0,
          label: "Save on quit",
          help: "ON: closing the window in a sector makes a quick save. Not in a fight if the game has No Quick-Save in Combat." },
    // ---- tab DISPLAY ----
    // #98 Insert #15017 rule 0 (Tactical, right column under Menu bar): the tactical screen fills a big window with a
    // big map view (uirevamp.rs).
    Opt { key: "ui_revamp", cat: Cat::Display, parent: None, live: false, kind: Kind::Display, b113: 0, ui: Ui::File, env: "JA1_UI_REVAMP", values: ONOFF, default: 0,
          label: "UI revamp",
          help: "Experimental. ON: in a big window the tactical screen shows a much bigger map; the strip and the merc faces stay at the edges. OFF: the 1.13b screen." },
    // #98 Insert #15017 rule 1 (Tactical, under UI revamp): the canvas scale (uirevamp::scale; Ctrl + wheel steps it).
    Opt { key: "ui_scale", cat: Cat::Display, parent: Some("ui_revamp"), live: false, kind: Kind::Display, b113: 0, ui: Ui::File, env: "JA1_UI_SCALE",
          values: &[("auto", "0", "Auto"), ("2", "2", "2x"), ("3", "3", "3x"), ("4", "4", "4x"), ("5", "5", "5x"), ("6", "6", "6x"),
                    ("7", "7", "7x"), ("8", "8", "8x")], default: 0,
          label: "Scale",
          help: "Auto: the biggest scale with 540 game pixels of height (else 360). 2x..8x: that scale, or the biggest smaller one that fits." },
    // #103 Insert #15093 rule 8 (Tactical, under Scale; H -> MODS live row): the guard window's SECTOR mode shows an
    // enemy band for a sector next to an owned one (guardwin::enemy_band).
    Opt { key: "sector_intel", cat: Cat::Display, parent: Some("ui_revamp"), live: true, kind: Kind::Display, b113: 0, ui: Ui::Mods, env: "JA1_SECTOR_INTEL", values: ONOFF, default: 0,
          label: "Sector intel",
          help: "ON: the guard screen shows how many enemies hold a sector next to yours (none, few, some, many). OFF: unknown." },
    // #98 Insert #15017 rule 7 (CONTROLS; Insert #15466: Tactical, child of ui_revamp): the 1.13b mouse-edge scroll in the 2 px band at the wide canvas edge.
    Opt { key: "edge_scroll", cat: Cat::Display, parent: Some("ui_revamp"), live: true, kind: Kind::Input, b113: 0, ui: Ui::Mods, env: "JA1_EDGE_SCROLL", values: ONOFF, default: 1,
          label: "Edge scroll",
          help: "ON: the mouse at the window edge moves the map, as in 1.13b. OFF: the window edge does not move the map." },
    // #98 Insert #15017 rule 7 (CONTROLS; Insert #15466: Tactical, child of ui_revamp): what a held middle button over the wide map does.
    Opt { key: "middle_button", cat: Cat::Display, parent: Some("ui_revamp"), live: true, kind: Kind::Input, b113: 0, ui: Ui::Mods, env: "JA1_MIDDLE_BUTTON", values: &[("drag", "0", "Drag"), ("autoscroll", "1", "Auto")], default: 0,
          label: "Middle",
          help: "Hold the middle button on the map. DRAG: the map follows the mouse. AUTO: the map moves toward the mouse, faster when it is far." },
    // #98 Insert #15017 rule 7 (CONTROLS; Insert #15466: Tactical, child of ui_revamp): tile = the 1.13b steps; smooth = a short pixel pan of the wide map.
    Opt { key: "view_scroll", cat: Cat::Display, parent: Some("ui_revamp"), live: true, kind: Kind::Input, b113: 0, ui: Ui::Mods, env: "JA1_VIEW_SCROLL", values: &[("tile", "0", "Step"), ("smooth", "1", "Smooth")], default: 0,
          label: "Pan",
          help: "STEP: the map jumps one tile per step, as in 1.13b. SMOOTH: the map glides to each step (the game still moves in tile steps)." },
    // #98 Insert #15263 part 2c: whether the minimap of the ui_revamp tab bar shows (the MAP tab; Ui::Tab).
    Opt { key: "mini_map", cat: Cat::Display, parent: Some("ui_revamp"), live: true, kind: Kind::Display, b113: 0, ui: Ui::Tab, env: "JA1_MINI_MAP", values: ONOFF, default: 0,
          label: "Minimap",
          help: "ON: the minimap of the sector shows at the top right of the big view. The MAP tab switches it." },
    // #98 Insert #15263 part 2c (b): whether the action bar of the ui_revamp tab bar shows (the ACT tab; Ui::Tab).
    Opt { key: "act_bar", cat: Cat::Display, parent: Some("ui_revamp"), live: true, kind: Kind::Display, b113: 0, ui: Ui::Tab, env: "JA1_ACT_BAR", values: ONOFF, default: 0,
          label: "Action bar",
          help: "ON: the action bar shows above the merc faces of the big view. The ACT tab switches it." },
    // #97 Insert #14949 (Tactical, right column under Item ping): the top strip keeps DONE and INV and puts the other
    // buttons in one MENU list (menubar.rs).
    Opt { key: "menu_bar", cat: Cat::Display, parent: None, live: false, kind: Kind::Display, b113: 0, ui: Ui::Both, env: "JA1_MENU_BAR", values: ONOFF, default: 0,
          label: "Menu bar",
          help: "ON: the top strip shows DONE, INV and MENU; MENU opens MAP, TRAV, OPT, HELP, MODS and ABORT. OFF: six buttons, as 1.13b." },
    // #83 Insert #14253 (page 2 slot 14): a row of sockets at the top of the map view, one per enemy seen in this
    // sector (enemyrow.rs; draw only, reads the side knowledge).
    Opt { key: "enemy_row", cat: Cat::Display, parent: None, live: false, kind: Kind::Display, b113: 0, ui: Ui::Both, env: "JA1_ENEMY_ROW", values: ONOFF, default: 0,
          label: "Enemy row",
          help: "A bust per enemy seen in this sector, at the top of the view (in the top strip with Menu bar on)." },
    // #83 Insert #14253 item 5 (no setup row, page 0; acts only with enemy_row on): the gray bust on the map at the
    // last known place of each enemy out of sight.
    Opt { key: "enemy_marks", cat: Cat::Display, parent: Some("enemy_row"), live: true, kind: Kind::Display, b113: 0, ui: Ui::Mods, env: "JA1_ENEMY_MARKS", values: ONOFF, default: 0,
          label: "Last seen",
          help: "ON: a gray bust on the map where an enemy was last seen. OFF: no busts on the map." },
    // #80 hold_actions (Up / Right release actions of a right hold) left the table: Insert #14531 item 5 (the maintainer
    // 2026-11-28: "back to the oven with the hold menu"; RETIRED; holdhint.rs keeps the code, only the test variable
    // JA1_HOLD_ACTIONS=1 turns it on).
    // #80 hold_hint (the hint box of a right hold) left the table: Insert #14397 todo 5 put it back in the wishlist
    // (RETIRED; holdhint.rs keeps the code, only the test variable JA1_HOLD_HINT=1 turns it on).
    // #79 (Insert #14172 + #14200; page 2 slot 3): a mark on each merc's face for what the enemies know of the merc
    // (panel::draw_spotted; reads the side knowledge only).
    Opt { key: "spotted_eye", cat: Cat::Display, parent: None, live: true, kind: Kind::Display, b113: 0, ui: Ui::Both, env: "JA1_SPOTTED_EYE", values: ONOFF, default: 0,
          label: "Face marks",
          help: "ON: marks on each merc face. Red eye = an enemy sees him now, amber = seen before, gray = only heard. Also bleeding, swim, alone and lock marks." },
    // #79 Insert #14203 item 7: the place of the merc marks (key B in the tactical screen) and show / hide (Shift+B).
    // No setup row (setup.rs PAGE 0): the keys change them and write this file.
    Opt { key: "marks_place", cat: Cat::Display, parent: Some("spotted_eye"), live: true, kind: Kind::Display, b113: 0, ui: Ui::Mods, env: "JA1_MARKS_PLACE", values: &[("a", "0", "Face"), ("b", "1", "Row"), ("c", "2", "Card")], default: 0,
          label: "Place",
          help: "FACE: in the corners of the face. ROW: in a row beside the face. CARD: as words on the held stat card." },
    Opt { key: "marks_shown", cat: Cat::Display, parent: Some("spotted_eye"), live: true, kind: Kind::Display, b113: 0, ui: Ui::Mods, env: "JA1_MARKS_SHOWN", values: ONOFF, default: 1,
          label: "Show marks",
          help: "ON: the marks show. OFF: they hide. Shift+B switches it in the sector." },
    // #79 Insert #14397 todo 3.4 (live switch, child of spotted_eye, on by default): whether an enemy the squad does
    // not see can give a merc its eye mark (panel::spotted_level).
    Opt { key: "hidden_spotter", cat: Cat::Display, parent: Some("spotted_eye"), live: true, kind: Kind::Display, b113: 0, ui: Ui::Mods, env: "JA1_HIDDEN_SPOTTER", values: ONOFF, default: 1,
          label: "Unseen enemy",
          help: "ON: an enemy you do not see also gives the eye or ear mark. OFF: only an enemy you see gives them." },
    // #74 (Insert #13869 todo 1): the combat aim step shows the hit chance under the reticule (cursor.rs aim_label).
    Opt { key: "aim_chance", cat: Cat::Display, parent: None, live: true, kind: Kind::Display, b113: 0, ui: Ui::Both, env: "JA1_AIM_CHANCE", values: ONOFF, default: 0,
          label: "Hit chance", help: "ON: the chance to hit shows under the aim cursor. OFF: no number, as 1.13b." },
    // #81 Insert #14210 (page 2 slot 6): key R rings the seen items on the ground in the view (cursor::ping_tiles).
    Opt { key: "item_ping", cat: Cat::Display, parent: None, live: true, kind: Kind::Display, b113: 0, ui: Ui::Both, env: "JA1_ITEM_PING", values: ONOFF, default: 0,
          label: "Item ping",
          help: "ON: key R puts a ring on every item your mercs saw. OFF: key R does nothing." },
    // #107 Insert #15255 slice 1: the event log window (eventlog.rs; read only: no random number, no world write).
    Opt { key: "event_log", cat: Cat::Display, parent: None, live: true, kind: Kind::Display, b113: 0, ui: Ui::Setup, env: "JA1_EVENT_LOG", values: ONOFF, default: 0,
          label: "Event log",
          help: "ON: key J shows a window with the turns, shots, hits, kills and speech of the sector. OFF: no window." },
    // #107: whether the log window shows (key J; Ui::Log: no setup row and no MODS row).
    Opt { key: "log_window", cat: Cat::Display, parent: Some("event_log"), live: true, kind: Kind::Display, b113: 0, ui: Ui::Log, env: "JA1_LOG_WINDOW", values: ONOFF, default: 0,
          label: "Log window",
          help: "ON: the log window shows in the sector. Key J switches it." },
    // #109 Insert #15515 part 12 (design c15414): where "NAME hears a ... noise" goes. BOX = the 1.13b status box (25 s,
    // play waits); VIEW = a short line in the INTERRUPT! place for 3 s; LOG = no screen text. Each value logs the line.
    Opt { key: "noise_msgs", cat: Cat::Display, parent: None, live: false, kind: Kind::Display, b113: 0, ui: Ui::Both, env: "JA1_NOISE_MSGS", values: &[("1.13b", "0", "Box"), ("view", "1", "View"), ("log", "2", "Log")], default: 0,
          label: "Noises",
          help: "Where a merc's 'hears a noise' line goes: the 1.13b box, a short line on the view for 3 s, or the event log only." },
    // #42 (Insert #13454), the first mod of the port: A.I.M. opens on a grid of all mercs (aimgrid.rs).
    Opt { key: "aim_browser", cat: Cat::Display, parent: None, live: false, kind: Kind::Display, b113: 0, ui: Ui::Both, env: "JA1_AIM_BROWSER", values: ONOFF, default: 0,
          label: "A.I.M. grid", help: "A.I.M. opens on a grid of all mercs (24 faces a page), with sort and filter." },
    // #73 (Insert #13869 todo 2, slice 4c; Insert #13896 page 2 slot 2): the stat card and the inventory stat box show
    // what wounds and low energy cost (panel::stat_rows).
    Opt { key: "stat_tips", cat: Cat::Display, parent: None, live: true, kind: Kind::Display, b113: 0, ui: Ui::Both, env: "JA1_STAT_TIPS", values: ONOFF, default: 0,
          label: "Stat costs", help: "ON: the stat card shows what wounds and low breath cost. OFF: as 1.13b." },
    // #95 Insert #14934 (+ #14940): a click on the inventory stat box flips the numbers and a bar per stat toward its
    // next point (progview.rs; drawing only, no save data).
    Opt { key: "stat_progress", cat: Cat::Display, parent: None, live: true, kind: Kind::Display, b113: 0, ui: Ui::Both, env: "JA1_STAT_PROGRESS", values: ONOFF, default: 0,
          label: "Stat bars",
          help: "ON: a click on the inventory stats shows bars toward the next point. OFF: as 1.13b." },
    // #85 Insert #14300 (page 2 slot 15): a band of stat rows on the item box (iteminfo::band_rows; drawing only).
    Opt { key: "item_stats", cat: Cat::Display, parent: None, live: true, kind: Kind::Display, b113: 0, ui: Ui::Both, env: "JA1_ITEM_STATS", values: ONOFF, default: 0,
          label: "Item stats",
          help: "ON: a band of stat rows on the item box (damage, range, AP, noise and more). OFF: as 1.13b." },
    // #85 Insert #14300 (page 2 slot 7): one line from docs/help/item_lines.tsv in place of the item box's full text
    // (iteminfo::rect / draw; drawing only).
    Opt { key: "short_text", cat: Cat::Display, parent: None, live: true, kind: Kind::Display, b113: 0, ui: Ui::Both, env: "JA1_SHORT_TEXT", values: ONOFF, default: 0,
          label: "Short text",
          help: "ON: one line of text on the item box. OFF: the full 1.13b text." },
    // Insert #14610: the item box without its voice (iteminfo::box_voice); on = 1.13b.
    Opt { key: "item_voice", cat: Cat::Display, parent: None, live: true, kind: Kind::Display, b113: 1, ui: Ui::Mods, env: "JA1_ITEM_VOICE", values: ONOFF, default: 1,
          label: "Item voice",
          help: "On: the item box says the item name. Off: the item box is silent." },
    // #86 Insert #14343 (page 2 slot 16, the last free one): the success chance on the disarm question (drawing only).
    Opt { key: "action_chance", cat: Cat::Display, parent: None, live: false, kind: Kind::Display, b113: 0, ui: Ui::Both, env: "JA1_ACTION_CHANCE", values: ONOFF, default: 0,
          label: "Task chance",
          help: "The success chance on the disarm and merge questions. An explosives merge shows the range of the new condition." },
    // #41 Insert #16906 part 2: a body shape, haircut, skin and hair colour for each A.I.M. merc in the sector (looks.rs,
    // soldier::draw_soldier; drawing only).
    Opt { key: "merc_looks", cat: Cat::Display, parent: None, live: true, kind: Kind::Display, b113: 0, ui: Ui::Both, env: "JA1_MERC_LOOKS", values: ONOFF, default: 0,
          label: "Merc looks",
          help: "ON: each A.I.M. merc has an own body, haircut, skin and hair color in the sector. OFF: one body for all, as 1.13b." },
    // ---- tab RULES ----
    // #71 (was #70 fan_fixes): off = 1.13b as Sir-tech made it, 1.15m = the fan patch fixes (ja1logic::fanfix F ids),
    // all = 1.15m + our own port fixes (P ids). An old `fan_fixes = on` line reads as 1.15m.
    Opt { key: "fixes", cat: Cat::Rules, parent: None, live: false, kind: Kind::Rule, b113: 0, ui: Ui::Both, env: "JA1_FIXES", values: &[("off", "off", "Off"), ("1.15m", "1.15m", "1.15m"), ("all", "all", "All")],
          default: 0, label: "Fixes",
          help: "Bug fixes. 1.15m = the 1.15m fan patch (DarzaR). All = 1.15m + port fixes." },
    // Agy audit 2026-12-04: a child of Fixes (fanfix f06 = on(6) && !extra_on(6): no effect with Fixes off).
    // X06 HEALTHY (#70 row 55): F06 acts only with this off.
    Opt { key: "healthy", cat: Cat::Rules, parent: Some("fixes"), live: false, kind: Kind::Rule, b113: 0, ui: Ui::Both, env: "JA1_HEALTHY", values: ONOFF, default: 0,
          label: "Old bandages",
          help: "Bandages cost AP and aim again, as 1.13b. (1.15m HEALTHY)" },
    // Insert #14269 (page 3 slot 7, extra X10): perk rule fixes; relentless first (ja1logic ai::relentless_lock_mod).
    Opt { key: "fixed_perks", cat: Cat::Rules, parent: None, live: false, kind: Kind::Rule, b113: 0, ui: Ui::Both, env: "JA1_FIXED_PERKS", values: ONOFF, default: 0,
          label: "OverEnth fix",
          help: "Fixes 1.13b: an OverEnth merc stays locked only while his gun can fire and he sees his target; Nervous counts only mercs who can act." },
    // Insert #14004 extras (page 3 Extras): the 1.15m switches as opt-ins, default off (ja1logic::fanfix X ids; main.rs
    // builds the mask from these keys). X01 GEAR (#70 row 44), X02 INV (#70 row 45).
    Opt { key: "gear", cat: Cat::Rules, parent: None, live: false, kind: Kind::Rule, b113: 0, ui: Ui::Both, env: "JA1_GEAR", values: ONOFF, default: 0,
          label: "Enemy armor",
          help: "Start enemies roll the armor that their level allows. Harder. (1.15m GEAR)" },
    Opt { key: "inv", cat: Cat::Rules, parent: None, live: false, kind: Kind::Rule, b113: 0, ui: Ui::Both, env: "JA1_INV", values: ONOFF, default: 0,
          label: "Map armor",
          help: "Start enemies wear the map's armor, no dice. (1.15m INV)" },
    // X03 AIM (#70 row 56).
    Opt { key: "aim", cat: Cat::Rules, parent: None, live: false, kind: Kind::Rule, b113: 0, ui: Ui::Both, env: "JA1_AIM", values: ONOFF, default: 0,
          label: "Steady aim",
          help: "Aim on moving targets does not jump; a shot at a target the shooter does not see gets -23. (1.15m AIM)" },
    // X04 IMPACT (#70 row 29).
    Opt { key: "impact", cat: Cat::Rules, parent: None, live: false, kind: Kind::Rule, b113: 0, ui: Ui::Both, env: "JA1_IMPACT", values: ONOFF, default: 0,
          label: "Quiet hits",
          help: "A hit makes no noise: fewer interrupts. (1.15m IMPACT)" },
    // X05 AIR (#70 row 57).
    Opt { key: "air", cat: Cat::Rules, parent: None, live: false, kind: Kind::Rule, b113: 0, ui: Ui::Both, env: "JA1_AIR", values: ONOFF, default: 0,
          label: "Gas mask",
          help: "A gas mask cuts mustard gas damage by its condition, and wears out. (1.15m AIR)" },
    // X07 RATING (#70 row 98): no switch in 1.15m (always on there).
    Opt { key: "rating", cat: Cat::Rules, parent: None, live: false, kind: Kind::Rule, b113: 0, ui: Ui::Both, env: "JA1_RATING", values: ONOFF, default: 0,
          label: "Rating 100+",
          help: "The overall rating can go above 100%. (1.15)" },
    // #76 Insert #15182 (RULES, under Traits): a crouched soldier with brush or a tree next to it on the sight line is
    // seen from fewer tiles (ja1logic ai::sight cover_extra_steps).
    Opt { key: "cover", cat: Cat::Rules, parent: None, live: false, kind: Kind::Rule, b113: 0, ui: Ui::Both, env: "JA1_COVER", values: ONOFF, default: 0,
          label: "Cover",
          help: "A crouched soldier on or next to brush or a tree on the sight line is seen 15% less far (40% with camo)." },
    // #123 Insert #16242 part 6 (ja1logic sweep.rs, extra X13).
    Opt { key: "sweep", cat: Cat::Rules, parent: None, live: false, kind: Kind::Rule, b113: 0, ui: Ui::Both, env: "JA1_SWEEP", values: ONOFF, default: 0,
          label: "Sweep",
          help: "At the end of the day, in each sector won that day, loose items that a merc saw and can walk to go to the team's shared items." },
    // #123 Insert #16295 (ja1logic sweep.rs, extra X14): a story item goes to a merc, so the quest counts it.
    Opt { key: "sweep_story", cat: Cat::Rules, parent: Some("sweep"), live: false, kind: Kind::Rule, b113: 0, ui: Ui::Both, env: "JA1_SWEEP_STORY", values: ONOFF, default: 0,
          label: "Quest items",
          help: "The sweep also takes quest items. Each goes into a free hand or vest pocket of a merc in the sector, not to the shared items." },
    // ---- tab CAMPAIGN ----
    // X09 GOAHEAD (#70 row 54): 1.15m always offers the level; the rules follow the save, not this switch.
    Opt { key: "goahead", cat: Cat::Campaign, parent: None, live: false, kind: Kind::Rule, b113: 0, ui: Ui::Both, env: "JA1_GOAHEAD", values: ONOFF, default: 0,
          label: "New Game+",
          help: "A 4th, harder level GO AHEAD at a new game. (1.15m, DarzaR)" },
    // #76 Insert #14316 (page 3 slot 12 until #87 places it): merc traits get new rules (ja1logic perks.rs).
    Opt { key: "merc_perks", cat: Cat::Campaign, parent: None, live: false, kind: Kind::Rule, b113: 0, ui: Ui::Both, env: "JA1_MERC_PERKS", values: ONOFF, default: 0,
          label: "New traits",
          help: "WIP. 21/60 mercs have a new trait. Old traits get new names. Rules: NEW_TRAITS.md." },
    // #76 Insert #15349 part 1: group switch of the joke traits (Murderer first); only with merc_perks on. Insert #15806
    // part 1: it stands right under New traits (its parent), Traits after it.
    Opt { key: "joke_traits", cat: Cat::Campaign, parent: Some("merc_perks"), live: false, kind: Kind::Rule, b113: 0, ui: Ui::Both, env: "JA1_JOKE_TRAITS", values: ONOFF,
          default: 0,
          label: "Joke traits",
          help: "WIP. 3/60 mercs. Multicolor: strong Murderer (Reuban), Evil Eye (Needle), Prankster (Smoke). Not for a fair game." },
    // #76 Insert #14316 (page 3 slot 13): how the traits show (also with merc_perks off: then the 1.13b trait names).
    Opt { key: "perk_display", cat: Cat::Campaign, parent: None, live: false, kind: Kind::Display, b113: 2, ui: Ui::Both, env: "JA1_PERK_DISPLAY", values: &[("show", "0", "Show"), ("discover", "1", "Find"), ("off", "2", "Hide")],
          default: 0,
          label: "Traits",
          help: "Show = always, Find = after the trait acts, Hide = never." },
    // the maintainer 2026-12-16: one row for the whole gun and ammo mod (#123). It sets the variables of GUN_PARTS (guns_into_env).
    Opt { key: "guns", cat: Cat::Campaign, parent: None, live: false, kind: Kind::Rule, b113: 0, ui: Ui::Both, env: "JA1_GUNS", values: ONOFF, default: 0,
          label: "Guns & ammo",
          help: "Experimental. New guns, bursts (key B), gun roles, attachments, ammo types and new pictures. The Uzi and the gun dealer Micky need Deadly Games." },
    // #43 (Insert #13869 todo 3; page 2 slot 10): 9 Deadly Games mercs as profiles 67, 69..76 (ja1logic::is_aim_merc; 68 empty, Insert #13986).
    // It needs a game folder made by `./t dgconvert` (main.rs turns it off without DAT/DGEYES.DAT there).
    Opt { key: "dg_mercs", cat: Cat::Campaign, parent: None, live: false, kind: Kind::Content, b113: 0, ui: Ui::Both, env: "JA1_DG_MERCS", values: ONOFF, default: 0,
          label: "DG mercs", help: "9 Deadly Games mercs at A.I.M. Needs Deadly Games (the setup converts it)." },
    // #43 c13866 (Insert #13869 todo 4; page 2 slot 11): the Deadly Games lines of the 60 A.I.M. mercs as alternates
    // (dgvoice.rs). It needs DGALT/ in the game folder (`./t dgconvert`; main.rs turns it off without it).
    Opt { key: "dg_voices", cat: Cat::Campaign, parent: None, live: false, kind: Kind::Content, b113: 0, ui: Ui::Both, env: "JA1_DG_VOICES", values: ONOFF, default: 0,
          label: "DG voices", help: "Mercs sometimes say their Deadly Games line. Needs Deadly Games (the setup converts it)." },
    // #137 c17363 (a trial): three Deadly Games lines for events with no JA1 line (dgvoice.rs LINES, ja1logic dglines.rs).
    Opt { key: "dg_lines", cat: Cat::Campaign, parent: None, live: false, kind: Kind::Content, b113: 0, ui: Ui::Both, env: "JA1_DG_LINES", values: ONOFF, default: 0,
          label: "DG lines", help: "Mercs say a Deadly Games line at a kill, a bleeding wound or a near miss, each once per day. Needs Deadly Games (the setup converts it)." },
    // #43 c13935 (Insert #13990; page 2 slot 12): the 8 faces that Deadly Games painted again (older looks) from
    // DAT/DGFACES.DAT of the game folder (`./t dgconvert`; main.rs turns it off without it). Off: DAT/MAIN.DAT as before.
    Opt { key: "dg_faces", cat: Cat::Campaign, parent: None, live: false, kind: Kind::Content, b113: 0, ui: Ui::Both, env: "JA1_DG_FACES", values: ONOFF, default: 0,
          label: "DG faces", help: "8 mercs get their Deadly Games faces. Needs Deadly Games (the setup converts it)." },
    // Extra merc barks (regular and strained when hurt or winded) from BARKS/<p> of the voice pack, a separate
    // download (barks.rs; main.rs turns it off and the setup row is dead without it, dg_missing).
    Opt { key: "more_barks", cat: Cat::Campaign, parent: None, live: false, kind: Kind::Content, b113: 0, ui: Ui::Both, env: "JA1_MORE_BARKS", values: ONOFF, default: 0,
          label: "More barks", help: "Extra merc barks, regular and strained when hurt or winded. Needs the voice pack." },
    // Live choice for more_barks: the 1994 barks, both, or the voice pack only (2026-12-30, #137). An old value
    // (the name of an AI voice) reads as the default.
    Opt { key: "bark_pack", cat: Cat::Campaign, parent: Some("more_barks"), live: true, kind: Kind::Content, b113: 0, ui: Ui::Both, env: "JA1_BARK_PACK",
          values: &[("orig", "orig", "Orig"), ("mixed", "mixed", "Mixed"), ("new", "new", "New")],
          default: 1,
          label: "Barks", help: "Which barks play. ORIG: the 1994 barks. MIXED: 1994 and new barks. NEW: new barks only." },
];

/// Insert #14013: the game-folder files that each Deadly Games mod reads (`./t dgconvert` writes them); other keys need
/// none. dg_voices = the three alternates of dgvoice.rs FILES.
pub fn dg_files(key: &str) -> &'static [&'static str] {
    match key {
        "dg_mercs" => &["DAT/DGEYES.DAT"],
        "dg_voices" => &["DGALT/AIMQUOTE.EDT", "DGALT/DAYQUOTE.EDT", "DGALT/PSTQUOTE.EDT"],
        "dg_faces" => &["DAT/DGFACES.DAT"],
        "dg_lines" => &["DGALT/LINES.EDT"],
        "burst" => &["DAT/DGGUNS.DAT"],
        "micky" => &["DAT/DGMICK.DAT"],
        _ => &[],
    }
}

/// Insert #14013: the first file of mod `key` that the game folder `dir` lacks (any letter case), or None. main.rs (the
/// mod turns off) and the setup (the row is dead) both ask this, so the two never disagree.
pub fn dg_missing(key: &str, dir: &std::path::Path) -> Option<&'static str> {
    if key == "more_barks" {
        return (!crate::barks::installed(dir)).then_some(VOICE_PACK);
    }
    dg_files(key).iter().copied().find(|f| crate::iso::find_any_case(dir, f).is_none_or(|p| !p.is_file()))
}

/// What `dg_missing("more_barks")` names: the voice pack (`BARKS/`, barks.rs), not a game-folder file.
pub const VOICE_PACK: &str = "voice pack";

/// The fix line that the help of a dead row names when it is not the Deadly Games one (the setup's dg_fix).
pub fn missing_fix(key: &str) -> Option<&'static str> {
    match key {
        "more_barks" => Some("Unzip ja1-port-voices beside ja1-port and open setup again."),
        _ => None,
    }
}

/// The #43 `dg_faces` setting (JA1_DG_FACES = 1), read once per process.
pub fn dg_faces_on() -> bool {
    on(DG_FACES)
}

/// The MAIN.DAT that holds the faces in the game folder `dir`: DAT/DGFACES.DAT (a copy of MAIN.DAT with the 8 Deadly
/// Games faces, `./t dgconvert`) with the mod `dg_faces` on and the file there, else DAT/MAIN.DAT.
pub fn faces_main(dir: &std::path::Path) -> std::path::PathBuf {
    let dg = crate::iso::any_case(&dir.join("DAT").join("DGFACES.DAT"));
    if dg_faces_on() && dg.is_file() {
        dg
    } else {
        dir.join("DAT").join("MAIN.DAT")
    }
}

/// The #43 `dg_mercs` setting (JA1_DG_MERCS = 1), read once.
pub fn dg_mercs_on() -> bool {
    // One switch for the front end and the library rules (ja1logic::is_aim_merc); read::dg_mercs = the same rule.
    ja1logic::dg_mercs_on()
}

/// The file name, beside the launchers (the working folder); JA1_CONFIG names another file.
/// #79 Insert #14203 item 7: set option `key` to value `val` in the file (the other lines as the file has them; a
/// missing file gets the defaults). A key in the play window, not the setup screen.
/// #139: a per-game option goes to the GAME.CFG of the running game when that folder has one.
pub fn set_in_file(key: &str, val: &str) -> std::io::Result<()> {
    if let Some(d) = crate::gamecfg::active_for(key) {
        let i = idx_rt(key);
        return match OPTS[i].values.iter().position(|x| x.0 == val) {
            Some(j) => crate::gamecfg::set(d, i, j),
            None => Ok(()),
        };
    }
    let p = path();
    let text = std::fs::read_to_string(&p).unwrap_or_default();
    let mut v = parse(&text, &mut vec![]);
    if let Some(i) = OPTS.iter().position(|o| o.key == key) {
        if let Some(j) = OPTS[i].values.iter().position(|x| x.0 == val) {
            v[i] = j;
        }
    }
    std::fs::write(&p, keep_volumes(&text, write(&v)))
}

/// The setup tab parent of option i (its index in OPTS).
/// Agy audit 2026-12-04 (build/audit/needs_1204/agy.md finding 4): rows that do nothing while another switch (not
/// their parent) is on: (row, switch). frame.rs dos_mode = capture_mouse && !uirevamp::on(), and pointer_speed acts
/// only in dos_mode. The setup screen draws such a row dim, refuses its click, and its help starts "No effect with
/// <switch> on.".
pub const NO_EFFECT_WITH: [(&str, &str); 2] = [("capture_mouse", "ui_revamp"), ("pointer_speed", "ui_revamp")];

/// The switch of NO_EFFECT_WITH for option i.
pub fn no_effect_with(i: usize) -> Option<usize> {
    NO_EFFECT_WITH.iter().find(|(k, _)| *k == OPTS[i].key).and_then(|(_, b)| OPTS.iter().position(|o| o.key == *b))
}

pub fn parent_index(i: usize) -> Option<usize> {
    OPTS[i].parent.and_then(|p| OPTS.iter().position(|o| o.key == p))
}

/// The switch that must be on for option i to act: its parent.
pub fn needs_index(i: usize) -> Option<usize> {
    parent_index(i)
}

/// The help of option i: the SETUP screen help and the H card MODS help well (Insert #14629, one source). While its
/// parent is off, "Needs <parent> on." comes first (the maintainer 2026-12-04: "Needs New traits." read as a description).
pub fn opt_help(i: usize, parent_off: bool) -> String {
    match needs_index(i) {
        Some(p) if parent_off => format!("Needs {} on. {}", OPTS[p].label, OPTS[i].help),
        _ => OPTS[i].help.to_string(),
    }
}

/// The merc total of the trait helps ("21/60 mercs"): the 60 A.I.M. mercs, with the switch `dg_mercs` on also its 9
/// mercs (2026-12-16).
pub fn merc_total(help: String, dg_on: bool) -> String {
    // Leon's Papa Roach (Insert #17197 part 4) is one more merc with a new trait.
    if dg_on { help.replace("21/60 mercs", "22/60 mercs").replace("/60 mercs", "/69 mercs") } else { help }
}

#[cfg(test)]
thread_local! {
    /// Unit tests: the config file of this test thread (no set_var: test threads run in parallel).
    static TEST_PATH: std::cell::RefCell<Option<std::path::PathBuf>> = const { std::cell::RefCell::new(None) };
}

pub fn path() -> std::path::PathBuf {
    #[cfg(test)]
    if let Some(p) = TEST_PATH.with(|t| t.borrow().clone()) {
        return p;
    }
    std::env::var_os("JA1_CONFIG").map(Into::into).unwrap_or_else(|| "ja1.cfg".into())
}

/// The value index of each option in `text`; a missing key or an unknown value gives the default (one line in
/// `bad` for each unknown key or value).
pub fn parse(text: &str, bad: &mut Vec<String>) -> [usize; OPTS.len()] {
    let mut v = OPTS.each_ref().map(|o| o.default);
    let (mut guns_line, mut old_guns) = (false, false);
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let Some((k, val)) = line.split_once('=') else {
            bad.push(format!("config: no '=' in {:?}", line));
            continue;
        };
        let (k, mut val) = (k.trim(), val.trim());
        // Insert #14629 part 2: the face value was written "centre" before the US spelling; old files still load.
        if k == "middle_click" && val.eq_ignore_ascii_case("centre") {
            val = "center";
        }
        // #71: the old fan_fixes switch is the fixes setting: on = 1.15m, off = off.
        let k = if k == "fan_fixes" {
            val = match val.to_ascii_lowercase().as_str() { "on" | "1" => "1.15m", "off" | "0" => "off", _ => val };
            "fixes"
        } else {
            k
        };
        // the maintainer 2026-12-16: the switches of the gun mod are one switch. An old file with one of its rules on (and no `guns`
        // line) turns the whole mod on.
        if GUN_PARTS.iter().any(|(p, _)| *p == k) {
            old_guns |= !GUN_PICTURES.contains(&k) && (val.eq_ignore_ascii_case("on") || val == "1");
            continue;
        }
        guns_line |= k == "guns";
        // The old start switch (test saves on the lever) left the setup for the release: its line is skipped.
        // The kept volume numbers (Insert #14709 part 2) are no setup option: kept_volumes reads them.
        // #93: the picked game folder is no setup option either: kept_game reads it.
        // #107: the LOG tab switches are no setup option: kept_log_filter reads them.
        if k == "start" || RETIRED.contains(&k) || VOLUME_KEYS.contains(&k) || k == GAME_KEY || k == LOG_FILTER_KEY || k == LOG_SPAN_KEY || k == MAP_ZOOM_KEY {
            continue;
        }
        match OPTS.iter().position(|o| o.key == k) {
            Some(i) => match OPTS[i].values.iter().position(|x| x.0.eq_ignore_ascii_case(val)) {
                Some(j) => v[i] = j,
                None => bad.push(format!("config: {} = {:?} is not a value (default {})", k, val,
                                         OPTS[i].values[OPTS[i].default].0)),
            },
            None => bad.push(format!("config: unknown key {:?}", k)),
        }
    }
    if old_guns && !guns_line {
        v[GUNS] = 1;
    }
    v
}

/// Insert #14709 part 2: the music and sound volume numbers that the game keeps between starts (not setup options;
/// no line = the 1.13b start numbers).
pub const VOLUME_KEYS: [&str; 2] = ["music_volume", "sound_volume"];

/// The kept (music, sound) volume numbers in `text`; None for a missing line or a value that is not a number.
pub fn kept_volumes(text: &str) -> (Option<i32>, Option<i32>) {
    let mut r = [None, None];
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        if let Some((k, val)) = line.split_once('=') {
            if let Some(i) = VOLUME_KEYS.iter().position(|v| *v == k.trim()) {
                r[i] = val.trim().parse().ok();
            }
        }
    }
    (r[0], r[1])
}

/// `new` (a text from `write`) with the kept volume lines and the game line (#93) of `old` added at its end (the
/// setup save and set_in_file write the whole file again).
pub fn keep_volumes(old: &str, new: String) -> String {
    let new = match kept_volumes(old) {
        (None, None) => new,
        (m, d) => new + &volume_lines(m, d),
    };
    let new = match kept_log_filter(old) {
        Some(f) => new + &log_filter_line(&f),
        None => new,
    };
    let new = match kept_log_span(old) {
        Some(s) => new + &log_span_line(&s),
        None => new,
    };
    let new = match kept_map_zoom(old) {
        Some(z) => new + &map_zoom_line(z),
        None => new,
    };
    match kept_game(old) {
        Some(g) => new + &game_line(&g),
        None => new,
    }
}

/// #107 Insert #15255 slice 1 step 5: the H card LOG tab switches that are on (eventlog::Filter words, comma list);
/// no line = the defaults.
pub const LOG_FILTER_KEY: &str = "log_filter";
const LOG_FILTER_HEAD: &str = "# The event log switches that are on (H card LOG tab, #107)";

/// The LOG tab line in `text` (the value as written; eventlog::Filter::from_words reads it).
pub fn kept_log_filter(text: &str) -> Option<String> {
    text.lines().rev().find_map(|line| {
        let line = line.split('#').next().unwrap_or("").trim();
        let (k, v) = line.split_once('=')?;
        (k.trim() == LOG_FILTER_KEY).then(|| v.trim().to_string())
    })
}

fn log_filter_line(f: &str) -> String {
    format!("\n{}\n{} = {}\n", LOG_FILTER_HEAD, LOG_FILTER_KEY, f)
}

/// The LOG tab line of the file at `path()` (None: no file or no line).
pub fn log_filter() -> Option<String> {
    std::fs::read_to_string(path()).ok().and_then(|t| kept_log_filter(&t))
}

/// `text` with its LOG tab line (and the comment above it) replaced by `log_filter = f` at the end.
pub fn with_log_filter(text: &str, f: &str) -> String {
    let rest: String = text.lines()
        .filter(|l| l.split('#').next().unwrap_or("").split('=').next().unwrap_or("").trim() != LOG_FILTER_KEY
                && !l.starts_with(LOG_FILTER_HEAD))
        .map(|l| format!("{}\n", l)).collect();
    rest.trim_end().to_string() + "\n" + &log_filter_line(f)
}

/// Writes the LOG tab line into the file at `path()`, the other lines as the file has them (a missing file gets the
/// defaults first, as a live switch flip).
pub fn set_log_filter_in_file(f: &str) -> std::io::Result<()> {
    let p = path();
    let text = std::fs::read_to_string(&p).unwrap_or_else(|_| write(&parse("", &mut vec![])));
    std::fs::write(&p, with_log_filter(&text, f))
}

/// #107 Insert #15332 part 4: the event log span (`turn`, `sector`, `day` or `all`; eventlog::Span::from_word reads
/// it); no line = SECTOR. Not a setup option: the H card LOG tab sets it.
pub const LOG_SPAN_KEY: &str = "log_span";
const LOG_SPAN_HEAD: &str = "# The event log span: turn, sector, day or all (H card LOG tab, #107)";

/// The span line in `text` (the value as written).
pub fn kept_log_span(text: &str) -> Option<String> {
    text.lines().rev().find_map(|line| {
        let line = line.split('#').next().unwrap_or("").trim();
        let (k, v) = line.split_once('=')?;
        (k.trim() == LOG_SPAN_KEY).then(|| v.trim().to_string())
    })
}

fn log_span_line(s: &str) -> String {
    format!("\n{}\n{} = {}\n", LOG_SPAN_HEAD, LOG_SPAN_KEY, s)
}

/// The span line of the file at `path()` (None: no file or no line).
pub fn log_span() -> Option<String> {
    std::fs::read_to_string(path()).ok().and_then(|t| kept_log_span(&t))
}

/// `text` with its span line (and the comment above it) replaced by `log_span = s` at the end.
pub fn with_log_span(text: &str, s: &str) -> String {
    let rest: String = text.lines()
        .filter(|l| l.split('#').next().unwrap_or("").split('=').next().unwrap_or("").trim() != LOG_SPAN_KEY
                && !l.starts_with(LOG_SPAN_HEAD))
        .map(|l| format!("{}\n", l)).collect();
    rest.trim_end().to_string() + "\n" + &log_span_line(s)
}

/// Writes the span line into the file at `path()` (a missing file gets the defaults first).
pub fn set_log_span_in_file(s: &str) -> std::io::Result<()> {
    let p = path();
    let text = std::fs::read_to_string(&p).unwrap_or_else(|_| write(&parse("", &mut vec![])));
    std::fs::write(&p, with_log_span(&text, s))
}

/// #98 Insert #15468 rule 8: the map zoom of the ui_revamp big view (window pixels per map pixel, 1..8; 0 = follow
/// the UI scale). No setup row (as `mini_map`): each zoom step (PgUp / PgDn, Ctrl + wheel) writes it.
pub const MAP_ZOOM_KEY: &str = "map_zoom";
const MAP_ZOOM_HEAD: &str = "# The map zoom of the big view, kept by the game (PgUp / PgDn, Ctrl + wheel; 0 = the UI scale, #98)";

/// The map zoom in `text` (None: no line or no number 0..8).
pub fn kept_map_zoom(text: &str) -> Option<u32> {
    text.lines().rev().find_map(|line| {
        let line = line.split('#').next().unwrap_or("").trim();
        let (k, v) = line.split_once('=')?;
        (k.trim() == MAP_ZOOM_KEY).then(|| v.trim().parse().ok().filter(|z: &u32| *z <= 8))?
    })
}

fn map_zoom_line(z: u32) -> String {
    format!("\n{}\n{} = {}\n", MAP_ZOOM_HEAD, MAP_ZOOM_KEY, z)
}

/// The map zoom of the file at `path()` (0: no file, no line or a bad value).
pub fn map_zoom() -> u32 {
    std::fs::read_to_string(path()).ok().and_then(|t| kept_map_zoom(&t)).unwrap_or(0)
}

/// `text` with its map zoom line (and the comment above it) replaced by `map_zoom = z` at the end.
pub fn with_map_zoom(text: &str, z: u32) -> String {
    let rest: String = text.lines()
        .filter(|l| l.split('#').next().unwrap_or("").split('=').next().unwrap_or("").trim() != MAP_ZOOM_KEY
                && !l.starts_with(MAP_ZOOM_HEAD))
        .map(|l| format!("{}\n", l)).collect();
    rest.trim_end().to_string() + "\n" + &map_zoom_line(z)
}

/// Writes the map zoom line into the file at `path()`. Only an existing file is changed (as the volumes): a run in a
/// folder without ja1.cfg (a test) leaves no file behind.
pub fn set_map_zoom_in_file(z: u32) -> std::io::Result<()> {
    let p = path();
    let Ok(text) = std::fs::read_to_string(&p) else { return Ok(()) };
    std::fs::write(&p, with_map_zoom(&text, z))
}

/// #93 (Insert #14813): the key of the picked game folder (games.rs); no line = the game MAIN.
pub const GAME_KEY: &str = "game";
const GAME_HEAD: &str = "# The game the lever plays (#93): MAIN = the saves folder itself, NAME = saves/NAME";

/// The picked game in `text` (the value as written; games::dir checks the name).
pub fn kept_game(text: &str) -> Option<String> {
    text.lines().rev().find_map(|line| {
        let line = line.split('#').next().unwrap_or("").trim();
        let (k, v) = line.split_once('=')?;
        (k.trim() == GAME_KEY).then(|| v.trim().to_string())
    })
}

fn game_line(g: &str) -> String {
    format!("\n{}\n{} = {}\n", GAME_HEAD, GAME_KEY, g)
}

/// The picked game of the file at `path()` ("" = MAIN).
pub fn game() -> String {
    std::fs::read_to_string(path()).ok().and_then(|t| kept_game(&t)).unwrap_or_default()
}

/// The folder of the picked game under `saves` (games::dir of `game()`).
pub fn game_dir(saves: &std::path::Path) -> std::path::PathBuf {
    crate::games::dir(saves, &game())
}

/// Writes the picked game into the file at `path()`, the other lines as the file has them (a missing file gets the
/// defaults first).
pub fn set_game_in_file(g: &str) -> std::io::Result<()> {
    let p = path();
    let text = std::fs::read_to_string(&p).unwrap_or_else(|_| write(&parse("", &mut vec![])));
    std::fs::write(&p, with_game(&text, g))
}

/// `text` with its game line (and the comment above it) replaced by `game = g` at the end.
pub fn with_game(text: &str, g: &str) -> String {
    let rest: String = text.lines()
        .filter(|l| l.split('#').next().unwrap_or("").split('=').next().unwrap_or("").trim() != GAME_KEY && !l.starts_with(GAME_HEAD))
        .map(|l| format!("{}\n", l)).collect();
    rest.trim_end().to_string() + "\n" + &game_line(g)
}

fn volume_lines(m: Option<i32>, d: Option<i32>) -> String {
    let mut s = String::from("\n# Music and sound volume, kept by the game (the H card VOLUME gauges and the volume keys)\n");
    for (k, v) in VOLUME_KEYS.iter().zip([m, d]) {
        if let Some(v) = v {
            s += &format!("{} = {}\n", k, v);
        }
    }
    s
}

/// Writes the kept volume numbers into the file at `path()`, the other lines as the file has them. Only an existing
/// file is changed (the setup screen makes it): a run in a folder without ja1.cfg (a test) leaves no file behind.
pub fn set_volumes_in_file(music: i32, sound: i32) -> std::io::Result<()> {
    let p = path();
    let Ok(text) = std::fs::read_to_string(&p) else { return Ok(()) };
    let rest: String = text.lines()
        .filter(|l| !VOLUME_KEYS.contains(&l.split('#').next().unwrap_or("").split('=').next().unwrap_or("").trim())
                && !l.starts_with("# Music and sound volume, kept by the game"))
        .map(|l| format!("{}\n", l)).collect();
    std::fs::write(&p, rest.trim_end().to_string() + "\n" + &volume_lines(Some(music), Some(sound)))
}

/// The file text for the value indexes `v`.
pub fn write(v: &[usize; OPTS.len()]) -> String {
    let mut s = String::from("# JA1 port play settings. ja1front --setup writes this file; you can edit it by hand.\n\
                              # An environment variable of the same option wins over the file.\n\
                              # Each game keeps its own RULES and CAMPAIGN settings in GAME.CFG in its save folder; those\n\
                              # lines here count only for a folder without that file.\n");
    s += &option_lines(v, |_| true);
    s
}

/// The file lines (help, values, `key = value`) of the options that `pick` takes.
pub fn option_lines(v: &[usize; OPTS.len()], pick: impl Fn(&Opt) -> bool) -> String {
    let mut s = String::new();
    for (o, &i) in OPTS.iter().zip(v).filter(|(o, _)| pick(o)) {
        let all: Vec<&str> = o.values.iter().map(|x| x.0).collect();
        s += &format!("\n# {} ({})\n{} = {}\n", o.help.replace('\n', ", "), all.join(" | "), o.key, o.values[i.min(o.values.len() - 1)].0);
    }
    s
}

/// The environment pairs for `v`: each option with a variable that `is_set` does not report.
pub fn env_pairs(v: &[usize; OPTS.len()], is_set: impl Fn(&str) -> bool) -> Vec<(&'static str, &'static str)> {
    OPTS.iter().zip(v).filter(|(o, _)| !o.env.is_empty() && !is_set(o.env)).map(|(o, &i)| (o.env, o.values[i].1)).collect()
}

/// #82 addendum #14250: the switches the help card's MODS page flips while the game runs. Each is read at draw or
/// input time only and is front-end state (no world byte, no random number): a flip takes effect at the next frame.
/// Keys of options that left the table (Insert #14397 todo 5): an old ja1.cfg line with one is skipped, no warning.
pub const RETIRED: [&str; 2] = ["hold_hint", "hold_actions"];

/// Insert #15947 part 3: the value index of each option (OPTS order), read once: UNREAD until the first read, which
/// takes the variable (load_into_env put ja1.cfg there at the start; tests set variables later, so the fill stays
/// lazy). live::set_value writes the same table. Free-form options (pointer_speed, window_size, ui_scale, fixes) keep
/// their own readers.
const UNREAD: u8 = 0xFF;
static VAL: [std::sync::atomic::AtomicU8; OPTS.len()] = [const { std::sync::atomic::AtomicU8::new(UNREAD) }; OPTS.len()];

/// The value index that variable value `v` gives option `o`: the value whose variable value it is; none or another
/// value = the default (as the read:: readers of the switches).
pub fn index_of(o: &Opt, v: Option<&str>) -> u8 {
    v.and_then(|v| o.values.iter().position(|x| x.1 == v)).unwrap_or(o.default) as u8
}

/// The value index of option `i` (`config::val(config::UI_REVAMP)`): one atomic load after the first read, no
/// environment lock per frame.
pub fn val(i: usize) -> u8 {
    use std::sync::atomic::Ordering;
    match VAL[i].load(Ordering::Relaxed) {
        UNREAD => {
            let v = index_of(&OPTS[i], std::env::var(OPTS[i].env).ok().as_deref());
            let _ = VAL[i].compare_exchange(UNREAD, v, Ordering::Relaxed, Ordering::Relaxed);
            VAL[i].load(Ordering::Relaxed)
        }
        v => v,
    }
}

/// Whether 2-value option `i` (`0 = off, 1 = on`) is on; multi-value or index-0-active options (such as
/// `TURN_WARN_RESERVE`) use `val(i)`.
pub fn on(i: usize) -> bool {
    val(i) == 1
}

/// Tests only: value index `v` for option `i`, in this process only (no file). Call it inside `sidesave::run_alone`.
#[cfg(test)]
pub(crate) fn set_for_test(i: usize, v: u8) {
    VAL[i].store(v, std::sync::atomic::Ordering::Relaxed);
}

pub mod live {
    use super::{idx_rt, OPTS, VAL};
    use std::sync::atomic::Ordering;

    /// The live option keys: the options with the `live` flag, in OPTS order (Insert #15947 part 3: the flag is the
    /// only source).
    pub fn keys() -> impl Iterator<Item = &'static str> {
        OPTS.iter().filter(|o| o.live).map(|o| o.key)
    }

    /// Whether option `key` is live (the MODS page flips it); every other option needs the setup screen.
    pub fn is_live(key: &str) -> bool {
        OPTS.iter().any(|o| o.live && o.key == key)
    }

    /// Sets live switch `key`. The file gets the new value unless the user's environment set the switch (then the
    /// flip holds for this run only). Ok(true) = the file was written.
    pub fn set(key: &str, on: bool) -> std::io::Result<bool> {
        set_value(key, on as u8)
    }

    /// Sets live option `key` to value index `v` (the file gets that value's name: off / on, select / center, a / b / c).
    pub fn set_value(key: &str, v: u8) -> std::io::Result<bool> {
        assert!(is_live(key), "a live key");
        VAL[idx_rt(key)].store(v, Ordering::Relaxed);
        let Some(name) = file_value(key, v) else { return Ok(false) };
        super::set_in_file(key, name)?;
        Ok(true)
    }

    /// The ja1.cfg value name that set_value writes for value index `v` of `key`; None = the user's environment set
    /// the switch (the file stays as it is).
    pub(super) fn file_value(key: &str, v: u8) -> Option<&'static str> {
        let o = super::OPTS.iter().find(|o| o.key == key);
        if super::user_env(o.map_or("", |o| o.env)) {
            return None;
        }
        Some(o.map_or(if v == 1 { "on" } else { "off" }, |o| o.values[v as usize].0))
    }
}

/// The option variables that the user's environment set before the file was read (they win over the file).
static USER_ENV: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();

/// Whether the user's environment (not ja1.cfg) set variable `env`.
pub fn user_env(env: &str) -> bool {
    USER_ENV.get_or_init(|| OPTS.iter().map(|o| o.env).filter(|e| !e.is_empty() && std::env::var_os(e).is_some()).collect())
        .contains(&env)
}

/// start_setup before the start (main.rs, a plain start): the variable if set, else ja1.cfg, else the default. Not
/// `val()`: load_into_env has not run yet. Reads only this key; the env stays clean, because the setup lever starts the game as a child that reads ja1.cfg itself.
pub fn start_setup_on() -> bool {
    let v = std::env::var("JA1_START_SETUP").ok().or_else(|| {
        let v = parse(&std::fs::read_to_string(path()).unwrap_or_default(), &mut vec![]);
        Some(OPTS[START_SETUP].values[v[START_SETUP]].1.to_string())
    });
    index_of(&OPTS[START_SETUP], v.as_deref()) == 1
}

/// The game start: reads the file (if any) and the GAME.CFG of the game folder `dir` (#139), and sets the variables
/// they give; stderr gets one line per bad entry.
pub fn load_into_env(dir: Option<&std::path::Path>) {
    user_env("");
    let p = path();
    let text = std::fs::read_to_string(&p).ok();
    let own = dir.filter(|d| crate::gamecfg::has(d));
    if text.is_none() && own.is_none() {
        return;
    }
    let mut bad = vec![];
    let mut v = parse(text.as_deref().unwrap_or(""), &mut bad);
    if let Some(d) = own {
        v = crate::gamecfg::values(d, &v, &mut bad);
        crate::gamecfg::set_active(d);
    }
    for b in bad {
        crate::elog!("{}", b);
    }
    for (k, val) in env_pairs(&v, |k| std::env::var_os(k).is_some()) {
        std::env::set_var(k, val);
    }
    if text.is_some() {
        crate::elog!("config {} read", p.display());
    }
    if let Some(d) = own {
        crate::elog!("config {} read", d.join(crate::gamecfg::FILE).display());
    }
}

/// Readers for free-form and non-table option variables; discrete `OPTS` options use `config::val` / `config::on`.
pub mod read {
    pub fn var(env: &str) -> Option<String> {
        std::env::var(env).ok()
    }
    /// pointer_speed (JA1_POINTER_SPEED): the factor, 0.25..4.
    pub fn pointer_speed(v: Option<&str>) -> f32 {
        v.and_then(|v| v.parse().ok()).filter(|f: &f32| (0.25..=4.0).contains(f)).unwrap_or(1.0)
    }
    /// window_size (JA1_WINDOW_SCALE): 1..8.
    pub fn window_size(v: Option<&str>) -> u32 { v.and_then(|v| v.parse().ok()).filter(|s| (1..=8).contains(s)).unwrap_or(4) }
    pub fn fixes(v: Option<&str>) -> String { v.unwrap_or("off").to_string() }
    /// #123 ammo_art (JA1_AMMO_ART), a part of `guns`: the new .38 box picture.
    pub fn ammo_art(v: Option<&str>) -> bool { v == Some("1") }
    /// #123 gun_art (JA1_GUN_ART), a part of `guns`: the redrawn pictures of the retail guns.
    pub fn gun_art(v: Option<&str>) -> bool { v == Some("1") }
    /// #80 hold_hint (JA1_HOLD_HINT): the right hold hint box; no setup row since Insert #14397 todo 5 (tests only).
    pub fn hold_hint(v: Option<&str>) -> bool { v == Some("1") }
    /// #80 hold_actions (JA1_HOLD_ACTIONS): the Up / Right release actions; no setup row since Insert #14531 item 5 (tests only).
    pub fn hold_actions(v: Option<&str>) -> bool { v == Some("1") }
    /// #98 ui_scale (JA1_UI_SCALE): None = auto (default), Some(2..=8) = the picked canvas scale.
    pub fn ui_scale(v: Option<&str>) -> Option<u32> { v.and_then(|v| v.parse().ok()).filter(|s| (2..=8).contains(s)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Insert #14610 todo 2: the help box starts with "[Name]", so no help starts with its own label (case-blind,
    /// with a colon or a space after it).
    #[test]
    fn no_help_repeats_its_label() {
        for o in OPTS.iter() {
            let (h, l) = (o.help.to_lowercase(), o.label.to_lowercase());
            let rest = h.strip_prefix(&l);
            assert!(!matches!(rest.and_then(|r| r.chars().next()), Some(':') | Some(' ')), "{}: {}", o.key, o.help);
        }
    }

    /// Insert #15947 part 1: the 1.13b index is a value of the option; the SETUP tab holds exactly the Setup kind
    /// (no game state); a Rules-tab option is a Rule; --list-opts has one row per option.
    #[test]
    fn kinds_and_113b_values() {
        for o in OPTS.iter() {
            assert!(o.b113 < o.values.len(), "{}", o.key);
            assert_eq!(o.cat == Cat::Setup, o.kind == Kind::Setup, "{}", o.key);
            if o.cat == Cat::Rules {
                assert_eq!(o.kind, Kind::Rule, "{}", o.key);
            }
        }
        assert_eq!(OPTS[idx("item_voice")].b113, 1);
        assert_eq!(OPTS[idx("noise_msgs")].values[OPTS[idx("noise_msgs")].b113].0, "1.13b");
        assert_eq!(OPTS[idx("item_hand")].values[OPTS[idx("item_hand")].b113].0, "1.13b");
        assert_eq!(list_opts().lines().count(), OPTS.len() + 1);
    }

    /// Insert #15947 later item: the `ui` field holds the old lists (11 MODS-only, event_log on the setup alone,
    /// log_window on the LOG tab, mini_map + act_bar on the tab bar); every not-Both option is live.
    #[test]
    fn ui_field_counts() {
        let keys = |u: Ui| OPTS.iter().filter(|o| o.ui == u).map(|o| o.key).collect::<Vec<_>>();
        let mut mods = keys(Ui::Mods);
        mods.sort();
        assert_eq!(mods, ["edge_scroll", "enemy_marks", "hidden_spotter", "item_voice", "marks_place", "marks_shown", "middle_button",
                          "middle_click", "sector_intel", "turn_warn_reserve", "view_scroll"]);
        assert_eq!(keys(Ui::Setup), ["event_log"]);
        assert_eq!(keys(Ui::Log), ["log_window"]);
        assert_eq!(keys(Ui::Tab), ["mini_map", "act_bar"]);
        assert_eq!(keys(Ui::File), ["ui_revamp", "ui_scale"]);
        assert!(OPTS.iter().all(|o| matches!(o.ui, Ui::Both | Ui::File) || o.live), "a not-Both option that is not live");
        assert_eq!(OPTS.iter().filter(|o| o.setup_row()).count(), OPTS.len() - 16);
    }

    /// Insert #15947 part 2: each option with a setup row (not on the SETUP tab: the game settings, README "Settings")
    /// has a row in docs/help/switches.tsv (the help page) whose name is its setup label + " (".
    #[test]
    fn setup_rows_have_switch_rows() {
        let tsv = include_str!("../../../docs/help/switches.tsv");
        let names: Vec<&str> = tsv.lines().filter_map(|l| l.split('\t').nth(1)).collect();
                let missing: Vec<&str> = OPTS.iter()
            .filter(|o| o.cat != Cat::Setup && o.setup_row())
            .filter(|o| !names.iter().any(|n| n.to_lowercase().starts_with(&format!("{} (", o.label.to_lowercase()))))
            .map(|o| o.key)
            .collect();
        assert!(missing.is_empty(), "no switches.tsv row: {:?}", missing);
    }

    /// Insert #16326 part 9: a switch of the tab bar (no setup row) has a switches.tsv row too, found by its key; the
    /// Sweep texts name what stays (a Uzi goes to the store since 6fe2e18f, a baseball stays); one version in both crates.
    #[test]
    fn help_texts_are_up_to_date() {
        let tsv = include_str!("../../../docs/help/switches.tsv");
        let missing: Vec<&str> = OPTS.iter().filter(|o| o.ui == Ui::Tab)
            .filter(|o| !tsv.lines().any(|l| l.starts_with("setup\t") && l.contains(&format!("({}, ", o.key))))
            .map(|o| o.key).collect();
        assert!(missing.is_empty(), "no switches.tsv row: {:?}", missing);
        let row = tsv.lines().find(|l| l.starts_with("setup\tSweep (")).unwrap();
        let readme = include_str!("../../../docs/README-dev.md");
        let stays = readme.lines().find(|l| l.starts_with("- It is not a mine, ")).unwrap();
        for t in [row.split(" stay. ").next().unwrap(), stays.split(". ").next().unwrap()] {
            assert!(t.contains("baseball") && !t.contains("Uzi"), "{t}");
        }
        let logic = include_str!("../../ja1logic/Cargo.toml");
        assert!(logic.contains(&format!("\nversion = \"{}\"\n", env!("CARGO_PKG_VERSION"))), "two versions");
    }

    /// Insert #14391 (#87): every option has one tab; a parent is an option of the same tab that comes before its
    /// child in OPTS, and is no child itself; SETUP holds exactly the 12 game settings of #87.
    /// #130 check 7 (Insert #16557 part 2): the Sound row is Clean by default, ja1.cfg keeps it, the variable wins
    /// over the file, and `classic` is the 1.13b value.
    #[test]
    fn sound_quality_row() {
        let k = idx_rt("sound_quality");
        let mut v = OPTS.each_ref().map(|o| o.default);
        assert_eq!(v[k], 1);
        assert!(write(&v).contains("\nsound_quality = clean\n"));
        v[k] = 0;
        let t = write(&v);
        assert!(t.contains("\nsound_quality = classic\n"));
        assert_eq!(parse(&t, &mut vec![])[k], 0);
        assert_eq!(parse("sound_quality = clean\n", &mut vec![])[k], 1);
        let d = OPTS.each_ref().map(|o| o.default);
        assert!(env_pairs(&d, |_| false).contains(&("JA1_SOUND_QUALITY", "clean")));
        assert!(!env_pairs(&d, |e| e == "JA1_SOUND_QUALITY").iter().any(|p| p.0 == "JA1_SOUND_QUALITY"));
        assert_eq!(OPTS[k].values[OPTS[k].b113].1, "classic");
        assert!(index_of(&OPTS[k], None) == 1 && index_of(&OPTS[k], Some("clean")) == 1 && index_of(&OPTS[k], Some("classic")) == 0);
    }

    #[test]
    fn tabs_and_parents() {
        for (i, o) in OPTS.iter().enumerate() {
            if let Some(p) = o.parent {
                let j = OPTS.iter().position(|q| q.key == p).unwrap_or_else(|| panic!("{}: no parent {p}", o.key));
                assert!(j < i, "{}: parent {p} comes after it", o.key);
                assert_eq!(OPTS[j].cat, o.cat, "{}: parent {p} in another tab", o.key);
                assert!(OPTS[j].parent.is_none(), "{}: parent {p} is a child", o.key);
            }
        }
        let mut setup: Vec<&str> = OPTS.iter().filter(|o| o.cat == Cat::Setup).map(|o| o.key).collect();
        setup.sort();
        assert_eq!(setup, ["capture_mouse", "fullscreen", "intro", "music", "mute_when_away", "pointer_speed",
                           "scanlines", "soft_pixels", "sound_quality", "start_setup", "subtitles", "title_films", "window_size"]);
        // OPTS order = row order: the rows of one tab stand together, the tabs in strip order.
        assert!(OPTS.windows(2).all(|w| w[0].cat as u8 <= w[1].cat as u8), "OPTS not in tab order");
        let n = |c| OPTS.iter().filter(|o| o.cat == c).count();
        assert_eq!([n(Cat::Controls), n(Cat::Display), n(Cat::Rules), n(Cat::Campaign)], [11, 28, 12, 11]);
    }

    /// Insert #14391, new form of Insert #15947 part 3: the live keys = the options with the `live` flag, in OPTS
    /// order; is_live says the same for every key.
    #[test]
    fn live_keys_follow_the_table() {
        let want: Vec<&str> = OPTS.iter().filter(|o| o.live).map(|o| o.key).collect();
        assert_eq!(live::keys().collect::<Vec<_>>(), want);
        assert_eq!(want.len(), 26);
        for o in OPTS.iter() {
            assert_eq!(live::is_live(o.key), o.live, "{}", o.key);
        }
        assert!(!live::is_live("nope"));
    }

    /// Insert #15947 part 3: index_of gives the default with no variable or a strange value, else the value's index;
    /// val() / on() of non-live discrete options match index_of of their environment variable.
    #[test]
    fn cached_values_match_the_readers() {
        for (i, o) in OPTS.iter().enumerate() {
            assert_eq!(index_of(o, None) as usize, o.default, "{}", o.key);
            assert_eq!(index_of(o, Some("no such value")) as usize, o.default, "{}", o.key);
            for (j, v) in o.values.iter().enumerate() {
                assert_eq!(index_of(o, Some(v.1)) as usize, j, "{} {}", o.key, v.1);
            }
            if !o.live && !matches!(o.key, "window_size" | "pointer_speed" | "ui_scale" | "fixes") {
                assert_eq!(val(i), index_of(o, std::env::var(o.env).ok().as_deref()), "{}", o.key);
                if o.values.len() == 2 {
                    assert_eq!(on(i), val(i) == 1, "{}", o.key);
                }
            }
        }
    }

    /// Insert #14362: middle_click is a live switch; its file values are select / center, old files "centre" (live::set writes the name).
    #[test]
    fn middle_click_values() {
        let o = OPTS.iter().find(|o| o.key == "middle_click").unwrap();
        assert!(live::is_live("middle_click"));
        assert_eq!((o.values[0].0, o.values[1].0, o.default), ("select", "center", 0));
        assert_eq!(parse("middle_click = centre", &mut vec![])[OPTS.iter().position(|o| o.key == "middle_click").unwrap()], 1);
        assert_eq!((index_of(o, Some("1")) == 1, index_of(o, Some("0")) == 1, index_of(o, None) == 1), (true, false, false));
    }

    #[test]
    fn a_written_file_reads_back_the_same() {
        let mut v = OPTS.each_ref().map(|o| o.default);
        v[MOUSE] = 0;
        v[idx("window_size")] = 0;
        v[FIXES] = 2;
        let mut bad = vec![];
        assert_eq!(parse(&write(&v), &mut bad), v);
        assert!(bad.is_empty(), "{:?}", bad);
    }

    #[test]
    fn bad_lines_give_the_default_and_a_note() {
        let mut bad = vec![];
        let v = parse("capture_mouse = maybe\nwindow_size=3 # three\nnope = 1\njunk\n", &mut bad);
        assert_eq!(v[MOUSE], 1);
        assert_eq!(v[idx("window_size")], 1);
        assert_eq!(bad.len(), 3, "{:?}", bad);
    }

    #[test]
    fn the_environment_wins_over_the_file() {
        let v = OPTS.each_ref().map(|o| o.default);
        let pairs = env_pairs(&v, |k| k == "JA1_MOUSE");
        assert!(!pairs.iter().any(|(k, _)| *k == "JA1_MOUSE"));
        assert!(pairs.contains(&("JA1_MUSIC", "1")));
        assert!(!pairs.iter().any(|(k, _)| k.is_empty()), "an option with no variable");
    }

    /// Insert #15806 part 2: the renames change only the shown words. A ja1.cfg written before them loads with equal
    /// values (every key and file value stays), and writing it again gives the same lines.
    #[test]
    fn an_old_cfg_loads_equal_after_the_renames() {
        let old = "fixes = 1.15m\nperk_display = off\nview_scroll = tile\nmiddle_click = center\nturn_warn_reserve = spend\n\
                   item_hand = slow\nturn_warn = on\nspotted_eye = on\nmarks_place = b\nstat_tips = on\nstat_progress = on\n\
                   goahead = on\ndg_mercs = on\nquiet_pickup = off\nnoise_msgs = view\n";
        let mut bad = vec![];
        let v = parse(old, &mut bad);
        assert!(bad.is_empty(), "{:?}", bad);
        let at = |k: &str| v[idx_rt(k)];
        assert_eq!([at("fixes"), at("perk_display"), at("view_scroll"), at("middle_click"), at("turn_warn_reserve"), at("item_hand")],
                   [1, 2, 0, 1, 1, 1]);
        assert_eq!([at("turn_warn"), at("spotted_eye"), at("marks_place"), at("stat_tips"), at("stat_progress"), at("goahead"),
                    at("dg_mercs"), at("quiet_pickup"), at("noise_msgs")], [1, 1, 1, 1, 1, 1, 1, 0, 1]);
        // the shown words of the renamed values; the file values stay
        let w = |k: &str| OPTS[idx_rt(k)].values.iter().map(|x| (x.0, x.2)).collect::<Vec<_>>();
        assert_eq!(w("fixes"), [("off", "Off"), ("1.15m", "1.15m"), ("all", "All")]);
        assert_eq!(w("perk_display")[2], ("off", "Hide"));
        assert_eq!(w("view_scroll")[0], ("tile", "Step"));
        assert_eq!(w("middle_click")[1], ("center", "Center"));
        assert_eq!(w("turn_warn_reserve")[1], ("spend", "Use"));
        let again = parse(&write(&v), &mut bad);
        assert_eq!(again, v);
        let labels: Vec<&str> = ["turn_warn", "turn_warn_reserve", "spotted_eye", "marks_place", "stat_tips", "stat_progress", "item_hand"]
            .iter().map(|k| OPTS[idx_rt(k)].label).collect();
        assert_eq!(labels, ["Turn warning", "Rsv AP", "Face marks", "Place", "Stat costs", "Stat bars", "Hand"]);
    }

    /// Insert #15806 part 2: the New traits help gives the number of mercs with a trait of their own (perks::mod_trait;
    /// Murderer is the joke trait, not counted), the UI revamp help starts "Experimental.".
    #[test]
    fn help_numbers_follow_the_code() {
        let count = |last: u8| (0..=last).filter(|&p| ja1logic::perks::mod_trait(p).is_some_and(|t| t.0 != "Murderer")).count();
        let n = count(59);
        assert!(merc_total(opt_help(idx_rt("merc_perks"), false), true).contains(&format!(" {}/69 mercs", count(255))));
        assert!(OPTS[idx_rt("merc_perks")].help.starts_with(&format!("WIP. {n}/60 mercs have a new trait")), "{n}");
        // the maintainer 2026-12-16: the joke count = Murderer + the joke traits beside a mod trait (Needle, Smoke).
        let dg = (0..256).filter(|&p| ja1logic::dg_merc_id(p)).count();
        for k in ["merc_perks", "joke_traits"] {
            let h = opt_help(idx_rt(k), false);
            assert!(merc_total(h.clone(), true).contains(&format!("/{} mercs", 60 + dg)), "{k}: {dg} DG mercs");
            assert_eq!(merc_total(h.clone(), false), h);
        }
        let _g = crate::sound::SCREEN_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ja1logic::perks::merc_perks_set(true);
        ja1logic::perks::joke_traits_set(true);
        let j = 1 + (0..=255u8).filter(|&p| ja1logic::perks::joke_trait(p).is_some()).count();
        ja1logic::perks::joke_traits_set(false);
        ja1logic::perks::merc_perks_set(false);
        assert!(OPTS[idx_rt("joke_traits")].help.starts_with(&format!("WIP. {j}/60 mercs. ")), "{j}");
        assert!(OPTS[idx_rt("ui_revamp")].help.starts_with("Experimental. "));
        // Insert #16304 part B item 6: the weapon mods are experimental in the release
        assert!(OPTS[GUNS].help.starts_with("Experimental. "));
        assert!(OPTS.iter().filter(|o| o.parent == Some("ui_revamp")).all(|o| !o.help.contains("Experimental")));
    }

    /// Insert #16304 part B item 5: each switch that is new since v1.2.2 is off and 1.13b on a fresh config, and stays so
    /// when a ja1.cfg of v1.2.2 (no line for it) is read.
    #[test]
    fn switches_new_since_v122_start_off() {
        for k in ["guns", "sweep", "sweep_story"] {
            let i = idx_rt(k);
            assert_eq!((OPTS[i].values[OPTS[i].default].0, OPTS[i].default), ("off", OPTS[i].b113), "{k}");
            let mut bad = vec![];
            assert_eq!(parse("", &mut bad)[i], OPTS[i].default, "{k}");
            let old: String = write(&parse("", &mut bad)).lines().filter(|l| l.split('=').next().map(str::trim) != Some(k))
                .map(|l| format!("{l}\n")).collect();
            assert_eq!(parse(&old, &mut bad)[i], OPTS[i].default, "{k}");
            assert!(bad.is_empty(), "{bad:?}");
        }
    }

    /// the maintainer 2026-12-16: one switch for the gun mod. An old file with a rule part on turns it on, with no bad line; a
    /// picture part or a part that is off does not; a `guns` line wins, also before the old lines; a new file has no
    /// part line.
    #[test]
    fn old_gun_lines_read_as_guns() {
        let mut bad = vec![];
        for (k, _) in GUN_PARTS {
            let rule = k != "gun_art" && k != "ammo_art";
            assert_eq!(parse(&format!("{k} = on\n"), &mut bad)[GUNS], rule as usize, "{k}");
            assert_eq!(parse(&format!("{k} = off\n"), &mut bad)[GUNS], 0, "{k}");
            assert!(!OPTS.iter().any(|o| o.key == k), "{k} has a row");
        }
        assert_eq!(parse("gun_roles = on\nmicky = off\n", &mut bad)[GUNS], 1);
        assert_eq!(parse("guns = off\ngun_roles = on\n", &mut bad)[GUNS], 0);
        assert_eq!(parse("gun_roles = off\nguns = on\n", &mut bad)[GUNS], 1);
        assert!(bad.is_empty(), "{bad:?}");
        let t = write(&parse("burst = on\n", &mut bad));
        assert!(t.contains("\nguns = on\n") && !t.contains("\nburst"), "{t}");
    }

    /// JA1_GUNS sets each part; a variable that is set stays; off or not set gives nothing (1.13b).
    #[test]
    fn guns_gives_its_parts() {
        assert_eq!(guns_pairs(Some("1"), |_| false), GUN_PARTS.map(|(_, e)| (e, "1")));
        let p = guns_pairs(Some("1"), |k| k == "JA1_MICKY");
        assert!(p.len() == GUN_PARTS.len() - 1 && !p.iter().any(|(k, _)| *k == "JA1_MICKY"));
        assert!(guns_pairs(Some("0"), |_| false).is_empty() && guns_pairs(None, |_| false).is_empty());
        // every rule part is an extra of the same name, which main.rs reads as JA1_<KEY>
        for (k, e) in GUN_PARTS {
            assert_eq!(e, format!("JA1_{}", k.to_ascii_uppercase()));
            assert_eq!(ja1logic::fanfix::EXTRA_KEYS.contains(&k), !GUN_PICTURES.contains(&k), "{k}");
        }
    }

    #[test]
    fn the_old_fan_fixes_line_reads_as_fixes() {
        let mut bad = vec![];
        assert_eq!(parse("fan_fixes = on\n", &mut bad)[FIXES], 1, "on = 1.15m");
        assert_eq!(parse("fan_fixes = off\n", &mut bad)[FIXES], 0);
        assert_eq!(parse("fixes = all\n", &mut bad)[FIXES], 2);
        assert!(bad.is_empty(), "{:?}", bad);
        assert_eq!(OPTS[FIXES].values[1].1, "1.15m");
    }

    #[test]
    fn the_old_start_line_is_skipped() {
        let mut bad = vec![];
        assert_eq!(parse("start = fight\n", &mut bad), OPTS.each_ref().map(|o| o.default));
        assert!(bad.is_empty(), "{:?}", bad);
        assert!(!OPTS.iter().any(|o| o.key == "start"));
    }

    #[test]
    fn the_aim_grid_is_off_by_default() {
        let mut bad = vec![];
        assert_eq!(OPTS[AIM_BROWSER].key, "aim_browser");
        assert_eq!(parse("", &mut bad)[AIM_BROWSER], 0);
        assert_eq!(parse("aim_browser = on\n", &mut bad)[AIM_BROWSER], 1);
        assert!(bad.is_empty(), "{:?}", bad);
        assert!(OPTS[AIM_BROWSER].lever());
    }

    #[test]
    fn every_default_is_a_value() {
        for o in &OPTS {
            assert!(o.default < o.values.len(), "{}", o.key);
            assert!(o.label.len() <= 13, "{} label too long for a switch row", o.key);
        }
    }

    /// Insert #13554 item 3: for each option with a variable, index_of (and the 4 free-form readers) with no variable
    /// set gives what the option's default value gives, and each listed value maps distinctly.
    #[test]
    fn readers_default_to_the_config_default() {
        for o in OPTS.iter().filter(|o| !o.env.is_empty()) {
            assert_eq!(index_of(o, None) as usize, o.default, "{}", o.key);
            let got: std::collections::BTreeSet<u8> = o.values.iter().map(|(_, v, _)| index_of(o, Some(v))).collect();
            assert_eq!(got.len(), o.values.len(), "{}: two values read the same", o.key);
        }
        let check_free = |key: &str, f: &dyn Fn(Option<&str>) -> String| {
            let o = &OPTS[idx_rt(key)];
            assert_eq!(f(None), f(Some(o.values[o.default].1)), "{key}");
            let got: std::collections::BTreeSet<String> = o.values.iter().map(|(_, v, _)| f(Some(v))).collect();
            assert_eq!(got.len(), o.values.len(), "{key}: two values read the same");
        };
        check_free("window_size", &|v| read::window_size(v).to_string());
        check_free("pointer_speed", &|v| read::pointer_speed(v).to_string());
        check_free("ui_scale", &|v| format!("{:?}", read::ui_scale(v)));
        check_free("fixes", &read::fixes);
    }

    /// The tab strip texts (#87 mock): names, heads and idle questions in strip order.
    #[test]
    fn tab_texts() {
        let names: Vec<&str> = Cat::ALL.iter().map(|c| c.name()).collect();
        assert_eq!(names, ["SETUP", "CONTROLS", "DISPLAY", "RULES", "CAMPAIGN"]);
        assert_eq!((Cat::Setup.head(), Cat::Campaign.head()), ("Setup", "Campaign"));
        assert!(Cat::Setup.question().starts_with("Pull the lever"));
        assert!(Cat::Campaign.question().contains("Deadly Games"));
        assert!(Cat::ALL.iter().all(|c| !c.question().is_empty() && c.head() != c.name()));
    }

    /// A lever = exactly the two values off, on (in that order).
    #[test]
    fn lever_rows() {
        let o = |k: &str| &OPTS[idx_rt(k)];
        assert!(o("fullscreen").lever());
        assert!(!o("middle_click").lever(), "select / center");
        assert!(!o("fixes").lever(), "three values");
        assert!(!o("marks_place").lever(), "three values");
        assert!(OPTS.iter().any(|o| o.values.len() == 2 && !o.lever()), "a two-value row that is no lever");
        let row = |values| Opt { key: "k", cat: Cat::Rules, parent: None, live: false, kind: Kind::Rule, b113: 0, ui: Ui::Both, env: "", values, default: 0,
                                 label: "K", help: "" };
        assert!(row(&[("off", "0", "Off"), ("on", "1", "On")]).lever());
        assert!(!row(&[("off", "0", "Off"), ("slow", "1", "Slow")]).lever(), "off + another word");
        assert!(!row(&[("now", "0", "Now"), ("on", "1", "On")]).lever(), "another word + on");
        assert!(!row(&[("off", "0", "Off"), ("on", "1", "On"), ("all", "2", "All")]).lever(), "three values");
    }

    /// Each lever: the file value "off" reads as index 0 and "on" as index 1 (a reversed reader would flip the setting
    /// the player chose; the default test above cannot see that).
    #[test]
    fn lever_readers_read_on_as_on() {
        for o in OPTS.iter().filter(|o| !o.env.is_empty() && o.lever()) {
            assert_eq!(index_of(o, Some(o.values[0].1)), 0, "{} off", o.key);
            assert_eq!(index_of(o, Some(o.values[1].1)), 1, "{} on", o.key);
        }
        assert_eq!((index_of(&OPTS[MARKS_PLACE], Some("1")), index_of(&OPTS[MARKS_PLACE], Some("2")), index_of(&OPTS[MARKS_PLACE], None)), (1, 2, 0));
        assert_eq!((read::hold_hint(Some("1")), read::hold_hint(None)), (true, false));
        assert_eq!((read::hold_actions(Some("1")), read::hold_actions(None)), (true, false));
        assert_eq!((read::ammo_art(Some("1")), read::ammo_art(None)), (true, false));
        assert_eq!((read::gun_art(Some("1")), read::gun_art(None)), (true, false));
    }

    /// Guard against regressions back to raw `std::env::var` reads for discrete `OPTS` options (Section 4.3).
    #[test]
    fn no_raw_env_var_for_discrete_opts() {
        let discrete: std::collections::BTreeSet<&str> = OPTS.iter()
            .filter(|o| !o.env.is_empty() && !matches!(o.key, "window_size" | "pointer_speed" | "ui_scale" | "fixes"))
            .map(|o| o.env)
            .collect();
        let allow = [
            ("sound.rs", "JA1_SOUND_QUALITY"),
            ("setupwin.rs", "JA1_MOUSE"),
            ("app/script.rs", "JA1_INTRO"),
            ("main.rs", "JA1_DG_MERCS"),
            ("main.rs", "JA1_DG_VOICES"),
            ("main.rs", "JA1_DG_FACES"),
            ("main.rs", "JA1_DG_LINES"),
        ];
        fn visit(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for ent in std::fs::read_dir(dir).unwrap() {
                let p = ent.unwrap().path();
                if p.is_dir() {
                    visit(&p, out);
                } else if p.extension().and_then(|e| e.to_str()) == Some("rs") {
                    out.push(p);
                }
            }
        }
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = vec![];
        visit(&src, &mut files);
        for p in files {
            let rel = p.strip_prefix(&src).unwrap().to_str().unwrap().replace('\\', "/");
            if rel == "config.rs" {
                continue;
            }
            for (n, line) in std::fs::read_to_string(&p).unwrap().lines().enumerate() {
                if !line.contains("env::var(") && !line.contains("env::var_os(") {
                    continue;
                }
                for env in &discrete {
                    let quoted = format!("\"{env}\"");
                    if line.contains(&quoted) {
                        assert!(allow.contains(&(rel.as_str(), *env)), "{rel}:{} reads {env} directly instead of config::val/on", n + 1);
                    }
                }
            }
        }
    }

    #[test]
    fn the_old_fan_fixes_numbers() {
        let mut bad = vec![];
        assert_eq!(parse("fixes = all\nfan_fixes = 0\n", &mut bad)[FIXES], 0);
        assert_eq!(parse("fan_fixes = 1\n", &mut bad)[FIXES], 1);
        assert!(bad.is_empty(), "{:?}", bad);
    }

    fn test_file(name: &str, text: Option<&str>) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("ja1cfg_{}_{}.cfg", name, std::process::id()));
        match text {
            Some(t) => std::fs::write(&p, t).unwrap(),
            None => { let _ = std::fs::remove_file(&p); }
        }
        TEST_PATH.with(|t| *t.borrow_mut() = Some(p.clone()));
        p
    }

    /// #79 set_in_file: one key changes, the other lines keep their values; a missing file gets the defaults; an
    /// unknown value or key changes nothing.
    #[test]
    fn set_in_file_changes_one_key() {
        let p = test_file("set", Some("window_size = 2\nmusic = off\n"));
        set_in_file("fullscreen", "on").unwrap();
        let v = parse(&std::fs::read_to_string(&p).unwrap(), &mut vec![]);
        let mut want = OPTS.each_ref().map(|o| o.default);
        want[idx_rt("window_size")] = OPTS[idx_rt("window_size")].values.iter().position(|x| x.0 == "2").unwrap();
        want[idx_rt("music")] = 0;
        want[idx_rt("fullscreen")] = 1;
        assert_eq!(v, want);
        set_in_file("fullscreen", "maybe").unwrap();
        set_in_file("nope", "on").unwrap();
        assert_eq!(parse(&std::fs::read_to_string(&p).unwrap(), &mut vec![]), want);
        let p2 = test_file("set_new", None);
        set_in_file("music", "off").unwrap();
        let mut d = OPTS.each_ref().map(|o| o.default);
        d[idx_rt("music")] = 0;
        assert_eq!(parse(&std::fs::read_to_string(&p2).unwrap(), &mut vec![]), d);
        let _ = (std::fs::remove_file(&p), std::fs::remove_file(&p2));
    }

    /// Insert #14709 part 2: the kept volume lines are read, survive set_in_file and the setup write, are written
    /// only into an existing file, and are no "unknown key" for parse.
    #[test]
    fn kept_volume_lines() {
        assert_eq!(kept_volumes("music_volume = 40\nsound_volume=7 # x\n"), (Some(40), Some(7)));
        assert_eq!(kept_volumes("music_volume = loud\n"), (None, None));
        assert_eq!(kept_volumes(&write(&OPTS.each_ref().map(|o| o.default))), (None, None));
        let mut bad = vec![];
        let _ = parse("music_volume = 40\nsound_volume = 7\n", &mut bad);
        assert!(bad.is_empty(), "{:?}", bad);
        let p = test_file("vol", Some("music = off\n"));
        set_volumes_in_file(55, 66).unwrap();
        set_volumes_in_file(50, 60).unwrap();
        let t = std::fs::read_to_string(&p).unwrap();
        assert_eq!(kept_volumes(&t), (Some(50), Some(60)));
        assert_eq!(t.matches("music_volume").count(), 1, "{}", t);
        assert_eq!(parse(&t, &mut vec![])[idx_rt("music")], 0);
        set_in_file("fullscreen", "on").unwrap();
        let t = std::fs::read_to_string(&p).unwrap();
        assert_eq!(kept_volumes(&t), (Some(50), Some(60)));
        assert_eq!(parse(&t, &mut vec![])[idx_rt("fullscreen")], 1);
        assert_eq!(keep_volumes(&t, write(&OPTS.each_ref().map(|o| o.default))).matches("sound_volume = 60").count(), 1);
        let p2 = test_file("vol_none", None);
        set_volumes_in_file(1, 2).unwrap();
        assert!(!p2.exists());
        let _ = std::fs::remove_file(&p);
    }

    /// #93: the game line is no "unknown key", survives set_in_file, the volume write and the setup write, and
    /// set_game_in_file keeps one line.
    #[test]
    fn kept_game_line() {
        let mut bad = vec![];
        let _ = parse("game = RUN2\n", &mut bad);
        assert!(bad.is_empty(), "{:?}", bad);
        assert_eq!(kept_game("game = RUN2 # x\n"), Some("RUN2".into()));
        assert_eq!(kept_game(&write(&OPTS.each_ref().map(|o| o.default))), None);
        let p = test_file("game", Some("music = off\n"));
        set_game_in_file("IRON").unwrap();
        set_game_in_file("RUN2").unwrap();
        set_volumes_in_file(5, 6).unwrap();
        set_in_file("fullscreen", "on").unwrap();
        let t = std::fs::read_to_string(&p).unwrap();
        assert_eq!((kept_game(&t).as_deref(), t.matches("game =").count()), (Some("RUN2"), 1), "{}", t);
        assert_eq!(game(), "RUN2");
        assert_eq!(kept_volumes(&t), (Some(5), Some(6)));
        assert_eq!(parse(&t, &mut vec![])[idx_rt("music")], 0);
        assert_eq!(kept_game(&with_game(&t, "MAIN")).as_deref(), Some("MAIN"));
        let _ = std::fs::remove_file(&p);
    }

    /// live::set_value writes the value name of the index (not the variable value); none when the user's
    /// environment set the switch. (Tests do not call set_value: the live values are shared by every test thread.)
    #[test]
    fn live_file_value_names() {
        for k in live::keys() {
            let o = &OPTS[idx_rt(k)];
            for (j, val) in o.values.iter().enumerate() {
                let want = if user_env(o.env) { None } else { Some(val.0) };
                assert_eq!(live::file_value(k, j as u8), want, "{} {}", k, j);
            }
        }
        assert_eq!((live::file_value("nope", 1), live::file_value("nope", 0)), (Some("on"), Some("off")));
        let p = test_file("live", Some("marks_place = a\n"));
        set_in_file("marks_place", live::file_value("marks_place", 2).unwrap_or("c")).unwrap();
        let v = parse(&std::fs::read_to_string(&p).unwrap(), &mut vec![]);
        assert_eq!(v[idx_rt("marks_place")], 2);
        let _ = std::fs::remove_file(&p);
    }

    /// user_env: true only for a variable that the process environment holds.
    #[test]
    fn user_env_needs_a_set_variable() {
        assert!(!user_env(""));
        assert!(!user_env("JA1_NO_SUCH_VARIABLE"));
        for o in OPTS.iter().filter(|o| !o.env.is_empty()) {
            assert_eq!(user_env(o.env), std::env::var_os(o.env).is_some(), "{}", o.env);
        }
    }

    /// #107 LOG tab: the log_filter line is no setup option (no bad-entry line), a setup save keeps it, and
    /// with_log_filter replaces it.
    #[test]
    fn log_filter_line_kept() {
        let t = write(&OPTS.each_ref().map(|o| o.default));
        assert_eq!(kept_log_filter(&t), None);
        let t2 = with_log_filter(&t, "fight,debug");
        assert_eq!(kept_log_filter(&t2).as_deref(), Some("fight,debug"));
        let mut bad = vec![];
        assert_eq!(parse(&t2, &mut bad), parse(&t, &mut vec![]));
        assert!(bad.is_empty(), "{:?}", bad);
        let t3 = with_log_filter(&t2, "none");
        assert_eq!((kept_log_filter(&t3).as_deref(), t3.matches("log_filter =").count()), (Some("none"), 1));
        let kept = keep_volumes(&with_game(&t3, "RUN2"), t.clone());
        assert_eq!((kept_log_filter(&kept).as_deref(), kept_game(&kept).as_deref()), (Some("none"), Some("RUN2")));
    }

    /// #107 Insert #15332 part 4: the log_span line is no setup option, a setup save keeps it beside log_filter, and
    /// with_log_span replaces it.
    #[test]
    fn log_span_line_kept() {
        let t = write(&OPTS.each_ref().map(|o| o.default));
        assert_eq!(kept_log_span(&t), None);
        let t2 = with_log_span(&with_log_filter(&t, "fight"), "day");
        assert_eq!(kept_log_span(&t2).as_deref(), Some("day"));
        let mut bad = vec![];
        assert_eq!(parse(&t2, &mut bad), parse(&t, &mut vec![]));
        assert!(bad.is_empty(), "{:?}", bad);
        let t3 = with_log_span(&t2, "all");
        assert_eq!((kept_log_span(&t3).as_deref(), t3.matches("log_span =").count()), (Some("all"), 1));
        let kept = keep_volumes(&t3, t.clone());
        assert_eq!((kept_log_span(&kept).as_deref(), kept_log_filter(&kept).as_deref()), (Some("all"), Some("fight")));
    }

    /// #98 Insert #15468 rule 8: the map_zoom line is no setup option, a setup save keeps it, with_map_zoom replaces
    /// it, a bad value reads as no line, and the file setter changes only an existing file.
    #[test]
    fn map_zoom_line_kept() {
        let t = write(&OPTS.each_ref().map(|o| o.default));
        assert_eq!(kept_map_zoom(&t), None);
        let t2 = with_map_zoom(&with_log_span(&t, "day"), 3);
        assert_eq!(kept_map_zoom(&t2), Some(3));
        let mut bad = vec![];
        assert_eq!(parse(&t2, &mut bad), parse(&t, &mut vec![]));
        assert!(bad.is_empty(), "{:?}", bad);
        let t3 = with_map_zoom(&t2, 1);
        assert_eq!((kept_map_zoom(&t3), t3.matches("map_zoom =").count()), (Some(1), 1));
        let kept = keep_volumes(&t3, t.clone());
        assert_eq!((kept_map_zoom(&kept), kept_log_span(&kept).as_deref()), (Some(1), Some("day")));
        assert_eq!(kept_map_zoom("map_zoom = 9\n"), None);
        assert_eq!(kept_map_zoom("map_zoom = x\n"), None);
        assert_eq!(kept_map_zoom("map_zoom = 0\n"), Some(0));
        let d = std::env::temp_dir().join(format!("ja1_mapzoom_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("ja1.cfg");
        let _ = std::fs::remove_file(&f);
        TEST_PATH.with(|p| *p.borrow_mut() = Some(f.clone()));
        set_map_zoom_in_file(2).unwrap();
        assert!(!f.exists(), "a zoom step made a ja1.cfg");
        std::fs::write(&f, &t).unwrap();
        set_map_zoom_in_file(2).unwrap();
        set_map_zoom_in_file(4).unwrap();
        assert_eq!(map_zoom(), 4);
        TEST_PATH.with(|p| *p.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Insert #15649 part 2 T2: turn_warn and turn_warn_reserve are live MODS rows of the H card. A flip there changes
    /// what the next D reads (play::turn_warn_switches) at once and writes ja1.cfg; a second flip goes back.
    #[test]
    fn turn_warn_rows_flip_live() {
        let d = std::env::temp_dir().join(format!("ja1_turnwarn_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("ja1.cfg");
        std::fs::write(&f, "turn_warn = off\n").unwrap();
        TEST_PATH.with(|p| *p.borrow_mut() = Some(f.clone()));
        let keys = crate::helpcard::mod_keys();
        let row = |k: &str| keys.iter().position(|x| *x == k).expect("a MODS row");
        assert_eq!(crate::play::turn_warn_switches(), (false, true), "start: off, KEEP");
        assert_eq!(crate::helpcard::flip(row("turn_warn")), Some((1, true)));
        assert_eq!(crate::play::turn_warn_switches(), (true, true));
        assert_eq!(crate::helpcard::flip(row("turn_warn_reserve")), Some((1, true)));
        assert_eq!(crate::play::turn_warn_switches(), (true, false), "SPEND");
        let text = std::fs::read_to_string(&f).unwrap();
        assert!(text.contains("turn_warn = on") && text.contains("turn_warn_reserve = spend"), "{text}");
        // Agy audit 2026-12-04: a child flips only while its parent is on: the child first, then the parent;
        // with the parent off the child refuses.
        crate::helpcard::flip(row("turn_warn_reserve"));
        crate::helpcard::flip(row("turn_warn"));
        assert_eq!(crate::play::turn_warn_switches(), (false, true), "back");
        assert_eq!(crate::helpcard::flip(row("turn_warn_reserve")), None, "a dim child does not flip");
        assert_eq!(crate::play::turn_warn_switches(), (false, true));
        assert!(std::fs::read_to_string(&f).unwrap().contains("turn_warn = off"));
        TEST_PATH.with(|p| *p.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn bark_pack_row() {
        let k = idx_rt("bark_pack");
        let o = &OPTS[k];
        assert_eq!(o.cat, Cat::Campaign);
        assert_eq!(o.parent, Some("more_barks"));
        assert!(o.live);
        assert_eq!(o.kind, Kind::Content);
        assert_eq!(o.b113, 0);
        assert_eq!(o.default, 1);
        assert_eq!(o.env, "JA1_BARK_PACK");
        let mut v = OPTS.each_ref().map(|x| x.default);
        assert!(write(&v).contains("\nbark_pack = mixed\n"));
        for (j, name) in ["orig", "mixed", "new"].iter().enumerate() {
            v[k] = j;
            let t = write(&v);
            assert!(t.contains(&format!("\nbark_pack = {name}\n")), "{t}");
            assert_eq!(parse(&t, &mut vec![])[k], j);
            assert_eq!(index_of(o, Some(name)), j as u8);
        }
        assert_eq!(index_of(o, None), 1);
        // The values of v1.3.1 were the names of the AI voices.
        assert_eq!(parse("bark_pack = voxcpm2\n", &mut vec![])[k], 1);
    }
}
