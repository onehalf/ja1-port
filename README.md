# ja1-port: a Rust port of Jagged Alliance (1994)

![Outside a walled fort: three mercs fire over a clearing and drop three enemies with a rifle, a Thompson burst and a shotgun](docs/shots/readme/gate.gif)

Play Sir-tech / Madlab's **Jagged Alliance** (DOS, 1994) on today's Linux and Windows. This is a rewrite in Rust,
made by reverse engineering the original `JA.EXE`. By default it plays exactly as version 1.13b does, bugs
included. Fixes, new guns and other mods are optional. The whole game runs, but expect bugs: see [Status](#status).

**You need your own copy of the game.** The port reads its data from your GOG install. This repository holds no
game files.

**[Download](https://github.com/onehalf/ja1-port/releases)** · [How to install](#play) · [Mods](#mods) · [Keys](docs/keys.md)

| ![Hut village: a rifle shot and a Thompson burst drop two enemies](docs/shots/readme/village.gif) | ![A Thompson burst up a town street drops an enemy, a rifle shot drops the next](docs/shots/readme/burst.gif) |
|:---:|:---:|
| Hut village, sector 16 | Town street, sector 32: a burst is three rounds, a roll for each |

## Mods

**[All mods in detail](docs/README-dev.md)** · [Every new trait, merc by merc](docs/mods/new_traits.md) · [Deadly Games setup](docs/PLAYER.md)

Every mod is a switch on the [setup screen](#setup-screen). All are off by default, except Quick keys, Help card and
Item voice.

### Guns & ammo (experimental)

New guns, bursts on key B, attachments, armor piercing and hollow point rounds. Each old gun gets a job of its own,
and dead enemies can drop theirs.

| ![Eighteen gun pictures. New guns: Sharps, Winchester 66, Python, Thompson, MP5, Sawed-off, FN FAL, Remington 700, Steyr AUG, Uzi. Old guns, drawn again: S&W .38, Ruger GP100, Colt .45, Beretta, Ithaca 37, Mossberg 590, M14, M16](docs/shots/readme/new_guns.png) | ![The full item card of the Uzi: damage, range, action points, burst, noise, ammo, attachments](docs/shots/readme/item_card.png) |
|:---:|:---:|
| **New guns** (yellow) and the old guns with new pictures (white) | **Item stats** |

![Micky O'Brien, the gun dealer, over the island map: his face, his talk, a Thompson and a Remington 700 for sale](docs/shots/readme/micky.png)

**Micky**, the gun dealer, visits on some mornings. He sells guns, ammo and gear, and buys what you do not need. He needs
the files of [Deadly Games](docs/PLAYER.md).

### See more of the fight

| ![A hit chance of 58 percent under the aim box of a rifle shot](docs/shots/readme/hit_chance.png) | ![Red eye marks on the faces of Mike and Hitman, and busts of the two enemies in the top bar](docs/shots/readme/face_marks.png) | ![The event log: Hitman shoots two enemies dead, the fight ends](docs/shots/readme/event_log.png) |
|:---:|:---:|:---:|
| **Hit chance** under the aim box | **Face marks** and **Enemy row** | **Event log**, key J |

Also here: Menu bar, Item ping, Noises, Stat costs, Stat bars, Short text, Task chance.

### Mercs with more character

![The seven bodies of Merc looks, side by side, walking and turning: average, strong, tall and slim, tall woman, short, short and wide, short and slim](docs/shots/readme/merc_bodies.gif)

**Merc looks**: seven bodies, with the hair and skin of each merc.

| ![Larry's stat card with the traits Lab Rat and Forgetful, and a dose of dexterity +12](docs/shots/readme/traits.png) | ![The A.I.M. grid: 24 faces with prices, sort and filter](docs/shots/mods/aim_grid.png) | ![Faces of the nine added mercs: Malice, Mouse, Postie, Nails, Scope, Leon, Dyno, Buzz, Spam](docs/shots/readme/dg_mercs.png) |
|:---:|:---:|:---:|
| **New traits**: Larry is a Lab Rat | **A.I.M. grid**: 24 mercs a page | **Deadly Games**: nine more mercs to hire, with their voices |

The Deadly Games rows need your own copy of **Jagged Alliance: Deadly Games**: [docs/PLAYER.md](docs/PLAYER.md) tells
you how to add it.

### More barks

New battle barks for 73 mercs, and strained ones when a merc is hurt or out of breath. AI voices speak them. The voice
pack is a separate download:

1. Download `ja1-port-voices-*.zip` from the [Releases page](https://github.com/onehalf/ja1-port/releases).
2. Unzip it into the folder of `ja1-port`, or into your game folder. It adds one folder, `BARKS`.
3. Set **More barks** to on (CAMPAIGN tab). The row **Barks** picks what plays: Orig (the 1994 barks), Mixed (both) or
   New (only the new barks).

### All switches

| Setup tab | Group | Mods |
| --- | --- | --- |
| CONTROLS | Keys and clicks | Quick keys, Arrow keys, Turn warning, Restore list (the last quick saves on Alt+R), Hand, Quiet pickup, Help card |
| DISPLAY | Tactical view | Menu bar, Enemy row, Face marks, Hit chance, Item ping, Event log, Noises, Merc looks |
| DISPLAY | Cards and boxes | A.I.M. grid, Stat costs, Stat bars, Item stats, Short text, Task chance; Item voice (key H, MODS page) |
| RULES | Rules | Enemy armor, Map armor, Steady aim, Quiet hits, Gas mask, Rating 100+, Old bandages, OverEnth fix, Cover, Sweep (loose items go to the team store after a won day) |
| CAMPAIGN | Campaign | New Game+ (a fourth level), New traits and Joke traits, Traits (how the traits show) |
| CAMPAIGN | Guns & ammo | one switch for all of it; with Deadly Games also the Uzi and the gun dealer Micky |
| CAMPAIGN | Deadly Games | DG mercs, DG voices, DG lines, DG faces |
| CAMPAIGN | More barks | More barks and Barks: extra battle barks; needs the [voice pack](#more-barks) |
| SETUP, GAME plate | Games, quick saves, cheats | several save folders, kept quick saves, cheats on a quick save |

## Play

1. Download the archive for your system from the [Releases page](https://github.com/onehalf/ja1-port/releases)
   (Windows `.zip`, Linux `.tar.gz`) and unpack it into a folder you can write to (not `Program Files`). Saves go
   to `saves/` beside the program.
2. Give it your GOG copy of Jagged Alliance:
   - **Windows, game installed by GOG in the default place** (`C:\GOG Games\Jagged Alliance` or GOG Galaxy):
     nothing to do. The port finds it.
   - **Otherwise**: copy your GOG "Jagged Alliance" folder (the one with `JA1.gog` and `JA.EXE`) into the `game`
     folder of the unpacked archive. A subfolder is fine: `game/Jagged Alliance/JA1.gog` works.
   - **Linux with only the GOG installer** (`setup_jagged_alliance_*.exe`): put it into `game/` and run
     `./install-from-gog.sh` (needs `innoextract`: `sudo apt install innoextract`).
3. Start `ja1-port.exe` (Windows) or `ja1-port` (Linux). The [setup screen](#setup-screen) opens. Pull the red lever:
   the title films play, then the main menu opens.

The port does not start or does not find the game? See [docs/PLAYER.md](docs/PLAYER.md). All keys and clicks, per
screen: [docs/keys.md](docs/keys.md).

## Setup screen

The setup screen is a switch box in the style of the game's office. It opens at each start:

- Click a switch to change it. Right click goes back.
- Pull the red lever or press Enter to play. Esc quits.

To skip it, set the SETUP row "Setup first" to off. `setup.bat` (Windows), `setup.sh` (Linux) and
`ja1-port --setup` still open it. The settings go to `ja1.cfg` beside the program, a text file that you can also
edit by hand: [ja1.cfg.example](ja1.cfg.example) lists them.

The screen has 5 tabs: SETUP, CONTROLS, DISPLAY, RULES and CAMPAIGN. The SETUP tab holds the play settings:

| Switch | What it does |
| --- | --- |
| Grab mouse, Speed | take the mouse as the original did in DOS (Ctrl+F10 frees it), and its speed; off = the desktop pointer, the map still scrolls at the window edge |
| Fullscreen, Window | full screen with black bars, or a window at 2x to 5x (640 x 400 to 1600 x 1000) |
| Soft pixels, Scanlines | smooth scaling; dark lines as on an old monitor |
| Music, Mute away | music on or off; no sound while another window has the focus |
| Sound | smooth sound effects (Clean, default), or DOS for the original 1.13b mix |
| Subtitles | always show the text of speech |
| Title films, Intro film | Sir-tech logo, title and credits at the start; the island film at a new game |

The other tabs hold the [fixes](#fixes) (top of the RULES tab) and the [mods](#mods).

## Fixes

The **Fixes** switch (RULES tab, or `fixes` in `ja1.cfg`) has three levels:

- **Off** (default): the game as Sir-tech made it, [bugs included](docs/original_bugs.md).
- **1.15m**: 75 fixes (F01..F75) that copy the unofficial **Jagged Alliance 1.15m** patch by **DarzaR**, with bugs
  found by DarzaR and **MitchShudlem** ([GOG forum thread](https://www.gog.com/forum/jagged_alliance_series/ja1_unofficial_115_patch)).
  Examples: bandages help a wounded merc instead of hurting him, timed explosives work in compressed time, unseen
  enemies no longer block or show through a move order, and several lock-ups in the enemies' turn are gone.
- **All**: 1.15m plus 32 fixes of this project (P01..P32) for bugs that 1.15m leaves, found in the reverse
  engineering. Examples: a Ctrl-click in the inventory screen no longer scrambles a merc, the save name line no
  longer crashes on arrow keys, the End-turn key can no longer freeze the enemies' turn.

The port ships no file of the 1.15m patch. Each 1.15m fix is our own code, written from the patch's changelog and
checked against the patch's exe in a diff test (or by a code read). Each port fix is checked against the original
with the same fix as a small byte patch. [THIRD_PARTY.md](THIRD_PARTY.md) lists every fix in plain words, with its
credit.

## The 1.13b patch is built in

The GOG release is version 1.13. The official 1.13b patch (Sir-tech, September 1995) changes only game data: a few
bytes of `DAT/XRA.DAT` and `DAT/QUESTS.DAT`. The code of `JA.EXE` stays the same. The port applies these changes
itself when it reads the GOG 1.13 files, so you play 1.13b with no patch files. If you put the patch files into
the game folder, you get the same game. No file of the patch ships here.

## Status

- **The whole game runs**: main menu, office, A.I.M., the island map, sector fights, the day loop, saves, the
  endings. A scripted campaign bot (from an early-game save, with cheats) played to the win ending.
- **Most of the code is diff-tested**: 941 of the 1,030 game functions in `JA.EXE` (91.4 %; 96.9 % of the game
  code bytes). The original function runs in an emulator (Unicorn) and its results are compared with the port's
  on generated inputs.
- **Expect bugs**: no person played a full campaign on the port from start to end. Compare with the original in
  DOSBox when something looks wrong.
- **Original bugs stay on purpose**: [docs/original_bugs.md](docs/original_bugs.md) lists them.

## Build

You need Rust (stable, [rustup.rs](https://rustup.rs)) and the SDL2 development files.

```sh
# Debian/Ubuntu: sudo apt install libsdl2-dev     Fedora: sudo dnf install SDL2-devel
# macOS (untested): brew install sdl2
cd port/ja1front
cargo build --release
./target/release/ja1-port /path/to/JA1.gog /path/to/JA.EXE --menu
```

The crate is `ja1front`. The program it builds is `ja1-port`.

- **Static SDL2**: `cargo build --release --features sdl2/bundled,sdl2/static-link` builds SDL2 from source and
  links it into the program (needs CMake and a C compiler). The release builds use it.
- **Release archives**: `scripts/build-release.sh linux|windows` makes them (Windows as a cross build).
- **Tests**: `cargo test` runs the port's tests. The tests that read game files run only when `rom/` holds them
  (see [CONTRIBUTING.md](CONTRIBUTING.md)).
- **Command-line modes**: `--menu`, `--setup`, `--play SAVE`, and modes without a window for tests (`--script`,
  `--serve`, `--world`, `--enter`, `--png`). `ja1-port` with a bad argument lists them. See
  [port/ja1front/README.md](port/ja1front/README.md) and [docs/serve.md](docs/serve.md).

## Repository layout

| Path | What it holds |
| --- | --- |
| [`port/ja1logic/`](port/ja1logic/README.md) | the game logic: Rust library with a C interface (`include/ja1logic.h`); `src/fanfix.rs` holds the fix switches |
| [`port/ja1front/`](port/ja1front/README.md) | the front end: window, screens, input, sound, music, file reads from the CD image; `src/setup.rs` + `src/config.rs` the setup screen and `ja1.cfg`, `src/aimgrid.rs` the A.I.M. grid |
| [`docs/spec/`](docs/spec/README.md) | how the original works, per system (combat, AI, strategic day, panels, saves ...), with `JA.EXE` addresses |
| [`REVERSE.md`](REVERSE.md) | the reverse-engineering notes: binary layout, memory map, findings per game system |
| [`labels.csv`](labels.csv), [`defs/`](defs) | names and comments for `JA.EXE` addresses; struct layouts, typed globals, function signatures |
| [`tools/`](tools), `t` | the RE tools: LE loader, disassembler, Ghidra project builder, Unicorn emulator, live bridge to DOSBox-X, and Python copies of original routines for the diff tests (not the port) |
| [`validate/`](validate/README.md) | the diff tests (original in Unicorn vs Python copy vs Rust port; `--fan` against the 1.15m exe, `--pfix` against the original with a port fix patched in) and the DOSBox-X scripts that make their memory dumps |
| [`docs/`](docs) | [original bugs](docs/original_bugs.md), [keys](docs/keys.md), [player page](docs/PLAYER.md), [all mods in detail](docs/README-dev.md), [new traits](docs/mods/new_traits.md), [story bytes](docs/story_map.md), [fight event log](docs/events.md) |

## Contributing

Development happens in a private repository, and this repository gets the changes in batches. Issues and pull
requests are welcome, but may get a slow answer. You can also fork the project and take it further.

Read [CONTRIBUTING.md](CONTRIBUTING.md) first. It explains the rules of the port (keep the original's
behavior and bugs, cite addresses), the setup of the reverse-engineering tools, and the diff tests.

Numbers such as `#24` or "issue #2" in code comments point to the private development tracker. The facts they
carry are in the comment or in `docs/`.

## Credits

Most of the reverse engineering, code and tests were written by AI coding agents:

- **Claude** (Anthropic, via Claude Code): reverse engineering, the Rust port, the diff tests, the play bot.
- **Codex** (OpenAI): scoping, code review, bug fixes.
- **DeepSeek** (run locally): agent runs on the local loop.

The 1.15m fixes and the New Game+ level (1.15m's GO AHEAD) copy the work of **DarzaR** (author of the unofficial
1.15 patch) and **MitchShudlem** (bug finder for 1.15m): see [THIRD_PARTY.md](THIRD_PARTY.md).

## Legal

Jagged Alliance is a trademark of its owner (THQ Nordic). This project is not affiliated with or endorsed by the
owner or by Sir-tech / Madlab. It ships no game files: no sound, music, maps or speech. One mod has edited game art:
six picture sheets of Merc looks in [`port/ja1front/art/`](port/ja1front/art), made from the soldier pictures of the
game. They will be removed if an owner of the game asks. The source holds
some short interface messages and small rule tables that the port needs and that it does not read from `JA.EXE`.
Everything else comes from the files of a copy you own.

The code is licensed under the [GNU General Public License v3.0](LICENSE). Third-party parts: [THIRD_PARTY.md](THIRD_PARTY.md).
