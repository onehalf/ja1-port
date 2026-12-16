# ja1-port: a Rust port of Jagged Alliance (1994)

A reimplementation of Sir-tech / Madlab's **Jagged Alliance** (DOS, 1994) in Rust, built by reverse engineering
the original `JA.EXE`. It plays as version 1.13b does (the GOG release plus the official 1.13b patch), the
original's bugs included. It runs on Linux and Windows with SDL2.

**You need your own copy of the game.** This repository holds no game files. The port reads the data from your
GOG install (the CD image `JA1.gog` and `JA.EXE`).

On this page: [How complete is it](#how-complete-is-it) · [Play](#play) · [Setup screen](#setup-screen) ·
[Fixes](#fixes) · [Mods](#mods) · [The 1.13b patch is built in](#the-113b-patch-is-built-in) · [Build](#build) ·
[Inside](#inside) · [Continue the work](#continue-the-work) · [Credits](#credits) · [Legal](#legal)

<!-- SCREENSHOTS -->
![A sector fight with the new guns: a rifle kill in an interrupt, a sawed-off shot, an Uzi burst, a grenade that hits two enemies](docs/shots/game/fight.gif)

| | | |
|---|---|---|
| ![Eight of the new guns: Snub .38, Single Shot, Lever Rifle, Hunting Rifle, Sawed-off, .45 SMG, 9mm Police SMG, Short M16](docs/shots/mods/new_guns.png) | ![Item stats card of the Uzi: damage, range, burst and AP](docs/shots/mods/guns_uzi_card.png) | ![Ivan's inventory with the Watersnake revolver in his hand](docs/shots/mods/guns_inventory.png) |
| New guns (experimental) | Item stats | Inventory |
| ![Hit chance: 99% under the aim box over an enemy, in an interrupt](docs/shots/mods/hit_chance_fight.png) | ![The island map of a campaign in progress: the east coast is taken, 55 guards hold it](docs/shots/game/island_map.png) | ![A.I.M. grid with 24 faces, sort and filter](docs/shots/mods/aim_grid.png) |
| Hit chance | Island map | A.I.M. grid |
| ![New traits: Larry's trait card in the inventory](docs/shots/mods/new_traits_card.png) | ![Deadly Games merc Malice on the A.I.M. page](docs/shots/mods/dg_mercs_malice.png) | ![UI revamp (experimental): a town building by a river in the wide tactical view, merc row at the bottom](docs/shots/mods/ui_revamp_wide.png) |
| New traits | Deadly Games mercs | UI revamp (experimental) |

The port is faithful by default. These additions are optional:

- **[Setup screen](#setup-screen)** for the play settings: mouse, window size, fullscreen, scanlines, sound,
  subtitles, films.
- **[Fixes](#fixes)**: the 75 bug fixes of the unofficial 1.15m fan patch, rewritten as port code, plus 27 fixes
  of our own.
- **[Mods](#mods)**: new merc traits, New Game+, an event log, item and stat cards, an experimental wide UI, quick
  save folders and cheats, Deadly Games mercs from your own copy, and more.

## How complete is it

- **The whole game runs**: main menu, office, A.I.M., the island map, sector fights, the day loop, saves, the
  endings. A scripted campaign bot (from an early-game save, with cheats) played to the win ending.
- **Most of the code is diff-tested**: 941 of the 1,030 game functions in `JA.EXE` (91.4 %; 96.9 % of the game
  code bytes). The original function runs in an emulator (Unicorn) and its results are compared with the port's
  on generated inputs.
- **Expect bugs**: no person played a full campaign on the port from start to end. Compare with the original in
  DOSBox when something looks wrong.
- **Original bugs stay on purpose**: [docs/original_bugs.md](docs/original_bugs.md) lists them.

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
3. Start `ja1-port.exe` (Windows) or `ja1-port` (Linux). The title films play, then the main menu opens.

More help:

- [docs/PLAYER.md](docs/PLAYER.md): where the port looks for the game.
- [docs/keys.md](docs/keys.md): keys and mouse per screen.

## Setup screen

Start `ja1-port` (or `ja1-port.exe`): the setup screen opens first. `setup.bat` (Windows), `setup.sh` (Linux) and
`ja1-port --setup` always open it; the SETUP row "Setup first" set to off makes a plain start go straight to the game.
The setup screen is a switch box in the style of the game's office:

- Click a switch to change it. Right click goes back.
- Pull the red lever or press Enter to play. Esc quits.

The settings go to `ja1.cfg` beside the program. You can also edit that file by hand:
[ja1.cfg.example](ja1.cfg.example) lists the settings.

The switches sit on 6 tabs: SETUP, CONTROLS, VIEW, INFO, RULES and CAMPAIGN. The SETUP tab holds the play
settings:

| Switch | What it does |
| --- | --- |
| Grab mouse, Speed | take the mouse as the original did in DOS (Ctrl+F10 frees it), and its speed; off = the desktop pointer, the map still scrolls at the window edge |
| Fullscreen, Window | full screen with black bars, or a window at 2x to 5x (640 x 400 to 1600 x 1000) |
| Soft pixels, Scanlines | smooth scaling; dark lines as on an old monitor |
| Music, Mute away | music on or off; no sound while another window has the focus |
| Subtitles | always show the text of speech |
| Title films, Intro film | Sir-tech logo, title and credits at the start; the island film at a new game |

The other tabs hold the [mods](#mods). The [Fixes](#fixes) switch is at the top of the RULES tab.

## Fixes

By default the port plays 1.13b exactly, bugs included ([docs/original_bugs.md](docs/original_bugs.md)). The
**Fixes** switch (`fixes` in `ja1.cfg`) has three levels:

- **Off**: the game as Sir-tech made it.
- **1.15m**: 75 fixes (F01..F75) that copy the unofficial **Jagged Alliance 1.15m** patch by **DarzaR**, with bugs
  found by DarzaR and **MitchShudlem** ([GOG forum thread](https://www.gog.com/forum/jagged_alliance_series/ja1_unofficial_115_patch)).
  Examples: bandages help a wounded merc instead of hurting him, timed explosives work in compressed time, unseen
  enemies no longer block or show through a move order, and several lock-ups in the enemies' turn are gone.
- **All**: 1.15m plus 27 fixes of this project (P01..P27) for bugs that 1.15m leaves, found in the reverse
  engineering. Examples: a Ctrl-click in the inventory screen no longer scrambles a merc, the save name line no
  longer crashes on arrow keys, the End-turn key can no longer freeze the enemies' turn.

The port ships no file of the 1.15m patch. Each 1.15m fix is our own code, written from the patch's changelog and
checked against the patch's exe in a diff test (or by a code read). Each port fix is checked against the original
with the same fix as a small byte patch. [THIRD_PARTY.md](THIRD_PARTY.md) lists every fix in plain words, with its
credit.

## Mods

Every mod is a setup switch. All are off by default, except Quick keys, Help card and Item voice.

| Group | Setup tab | Mods |
| --- | --- | --- |
| Keys and clicks | CONTROLS | Quick keys, Arrow keys, Turn warning, Hand, Quiet pickup |
| Tactical view | VIEW | UI revamp (experimental), Menu bar, Enemy row, Face marks, Hit chance, Item ping, Event log, Noises |
| Cards and boxes | INFO | Help card, A.I.M. grid (all mercs on one page, with sort and filter), Stat costs, Stat bars, Item stats, Short text, Item voice, Task chance |
| Rules | RULES | Fixes, Enemy armor, Map armor, Steady aim, Quiet hits, Gas mask, Rating 100+, Old bandages, OverEnth fix, Cover |
| Campaign | CAMPAIGN | New Game+ (a fourth level), New traits and Joke traits (new rules for 21 mercs), Traits |
| Deadly Games | CAMPAIGN | DG mercs, DG voices and DG faces, from your own copy of Jagged Alliance: Deadly Games |
| Games, quick saves, cheats | SETUP, GAME plate | several save folders, kept quick saves and cheats on a quick save |

Details:

- [docs/README-dev.md](docs/README-dev.md) (`README-dev.md` in the package): each mod.
- [docs/mods/new_traits.md](docs/mods/new_traits.md) (`NEW_TRAITS.md` in the package): each trait.

## The 1.13b patch is built in

The GOG release is version 1.13. The official 1.13b patch (Sir-tech, September 1995) changes only game data: a few
bytes of `DAT/XRA.DAT` and `DAT/QUESTS.DAT`. The code of `JA.EXE` stays the same. The port applies these changes
itself when it reads the GOG 1.13 files, so you play 1.13b with no patch files. If you put the patch files into
the game folder, you get the same game. No file of the patch ships here.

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

## Inside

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

## Continue the work

Development happens in a private repository, and this repository gets the changes in batches. Issues and pull
requests are welcome, but may get a slow answer. You can also fork the project and take it further.

Read [CONTRIBUTING.md](CONTRIBUTING.md) first. It tells you how the port was written (keep the original's
behaviour and bugs, cite addresses), how to set up the RE tools, and how the diff tests work.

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
owner or by Sir-tech / Madlab. It ships no game files: no art, sound, music, maps or speech. The source holds
some short interface messages and small rule tables that the port needs and that it does not read from `JA.EXE`.
Everything else comes from the files of a copy you own.

The code is licensed under the [GNU General Public License v3.0](LICENSE). Third-party parts: [THIRD_PARTY.md](THIRD_PARTY.md).
