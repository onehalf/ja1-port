# ja1-port: the long project page

This page describes every setup option and mod in detail. It also tells developers how the project works. It
comes from the development repo. For a short start, read the [README](../README.md) first.

For developers:

- [Status](#status), [Run the port](#run-the-port), [Inside](#inside), [How it works](#how-it-works),
  [Work on it](#work-on-it)

For players:

- **Start**: [Starting the port](#starting-the-port) (setup screen, defaults, games, quick saves and cheats),
  [Game version](#game-version)
- **Fixes**: [Fan fixes](#fan-fixes), [Port fixes](#port-fixes)
- **Keys and clicks** (tab CONTROLS): [Quick keys](#quick-keys), [Turn warning](#turn-warning),
  [Restore list](#restore-list), [Hand](#hand),
  [Quiet pickup](#quiet-pickup), [Help card](#help-card-mod), [Office save](#office-save),
  [Save on quit](#save-on-quit)
- **Rules and campaign** (tabs RULES, CAMPAIGN): [Extras](#extras-115m-switches) (with Arrow keys and New
  Game+), [OverEnth fix](#overenth-fix-mod), [Cover](#cover-mod), [Sweep](#sweep-mod), [New traits](#new-traits-mod),
  [Guns & ammo](#guns--ammo-mod-experimental), [Deadly Games mods](#deadly-games-mods),
  [More barks](#more-barks-mod-voice-pack)
- **Tactical view** (tab DISPLAY): [Menu bar](#menu-bar-mod), [Enemy row](#enemy-row-mod),
  [Face marks](#face-marks-mod), [Hit chance](#hit-chance-mod), [Item ping](#item-ping-mod),
  [Event log](#event-log-mod), [Noises](#noises-mod); [UI revamp](#ui-revamp-mod-experimental) has only a line in
  `ja1.cfg`
- **Cards and boxes** (tab DISPLAY): [A.I.M. grid](#aim-grid-mod), [Stat costs](#stat-costs-mod),
  [Stat bars](#stat-bars-mod), [Item box mods](#item-box-mods) (Item stats, Short text, Item voice),
  [Task chance](#task-chance-mod), [Merc looks](#merc-looks-mod)

Questions and bug reports: https://github.com/onehalf/ja1-port/issues

## The project

This project reverse engineers Sir-tech's **Jagged Alliance** (DOS, 1994) from its binary and ports it to Rust.
The target is version 1.13b: GOG v1.13 plus the official 1.13b patch files. No source code or source port of JA1
exists (the 2004 source release and Stracciatella are JA2 only). Behaviour comes from the asm, the Ghidra decomp
and live checks in the running original, not from guesses.

- **You need your own copy.** The repo holds no game files. Six mod picture sheets are edited game art (see
  [Legal](#legal)). Extract the GOG installer into `rom/` (see [Work on it](#work-on-it)).
- **The port is not finished.** It aims to be "faithful-ish": the original's behaviour and bugs stay, the internal
  structure may differ.
- **AI agents do most of the work.** Claude Code and other models write most of the code. The maintainer makes
  the decisions.

## Status

<!-- status:start -->
As of 2026-12-27 (`./t status`):

```
game functions    1030   named 508 + tentative 522, unnamed 0
diff-tested        941   91.4% of game functions (96.9% of game code bytes)
signatures         333   verified 120, traced 213
```
<!-- status:end -->

Original bugs that the port keeps: [docs/original_bugs.md](original_bugs.md).

## Run the port

```sh
cd port/ja1front
cargo build --release
./target/release/ja1-port ../../rom/JA1.gog ../../build/game113b/JA.EXE --menu   # window, starts at the main menu
```

`build/game113b/` comes from `validate/patch113b.sh` (`./t check` runs it). The window needs SDL2 dev files. Other
modes (`--play SAVE`, `--script`, `--serve`, `--png`): [port/ja1front/README.md](../port/ja1front/README.md),
[docs/serve.md](serve.md).

## Inside

| Path | What it holds |
| --- | --- |
| [`port/ja1logic/`](../port/ja1logic/README.md) | the port's game logic: Rust library with a C interface (`include/ja1logic.h`) |
| [`port/ja1front/`](../port/ja1front/README.md) | the port's front end: window, screens, input, file reads from the CD image |
| [`tools/`](../tools) | RE tools behind `./t` (LE loader, disassembler, Unicorn emulator, live bridge), and Python analysis copies of original routines used by the diff tests (not the port) |
| [`validate/`](../validate/README.md) | checks against the original: diff tests, coverage gates, DOSBox-X scripts, the list of save states |
| [`defs/`](../defs) | struct layouts, typed globals and function signatures (`types.toml` is the single source of truth) |
| [`labels.csv`](../labels.csv) | names and comments for addresses in `JA.EXE` |
| [`docs/`](.) | behaviour notes (`spec/`), the player pages ([keys](keys.md), [original bugs](original_bugs.md), [new traits](mods/new_traits.md)), mode notes ([serve](serve.md), [fight event log](events.md)) |
| [`REVERSE.md`](../REVERSE.md) | the RE notes: binary layout, memory map, findings per game system |
| [`THIRD_PARTY.md`](../THIRD_PARTY.md) | credits for third-party work the port uses (libraries, the 1.15m fan fixes) and the list of all fixes |
| [`scripts/`](../scripts) | player launchers that the ja1-port packages carry (`setup.sh` / `setup.bat`, `dgconvert.sh` / `dgconvert.bat`, `install-from-gog.sh`) and `build-release.sh` (the release archives; no game data) |
| `t` | the command entry point: `./t <name>` runs `tools/<name>.py` |

Not in git (regenerate or supply): `rom/` (game files), `analysis/` (Ghidra output), `build/`, `gfx/`,
`validate/shots/`, `patch113b/` (1.13b patch files), `third_party/` (Watcom libs, 1.15m files).

## How it works

1. `./t le` reads the DOS/4GW LE executable. `./t le2elf` writes `build/JA.elf` for Ghidra.
2. `./t ghidra` builds a headless Ghidra project with Watcom register calls, the types from `defs/` and the
   names from `labels.csv`. It writes pseudocode to `analysis/decomp/`.
3. `./t emu` runs single original functions in Unicorn. The diff tests in `validate/diff/` compare them with the
   Python copies in `tools/` and with the Rust port.
4. `./t jactl` reads and drives the running original in DOSBox-X (live memory, save states, clicks). Gate and live
   tests (not in this repository) compare whole play sessions of the original and the port.
5. `./t check` runs every automated check. `./t status` prints the progress numbers.

## Work on it

Setup from scratch:

```sh
innoextract -e 'setup_jagged_alliance_1.13_(28044).exe' -d rom    # then delete DOSBOX/ __redist/ app/ commonappdata/
python3 -m venv .venv && .venv/bin/pip install capstone unicorn
./t ghidra && ./t strings_dump --write && ./t inventory
```

Optional library signatures: Watcom 11.0c `clib_d32.zip` + `clib_a32.zip` from the open-watcom/open-watcom-1.9
GitHub release `w11.0c-zips`, unzipped into `third_party/watcom11c/libs`.

Common commands:

```sh
./t disas 0x66F6C 30   # disassemble (linear addresses)
./t xref 0x9BBDC       # who references an address
./t emu <addr> args…   # run an original function in Unicorn
./t jactl state        # live view of the running original (validate/run_x.sh first)
./t check              # all automated checks
```

Read first: [CONTRIBUTING.md](../CONTRIBUTING.md) and [REVERSE.md](../REVERSE.md) (binary layout, memory map, findings).

## Starting the port

![Setup tab DISPLAY: Menu bar, Enemy row, Face marks, Hit chance, A.I.M. grid, Item stats](shots/mods/setup_tabs.png)

*The setup screen, tab DISPLAY.*

- **Play**: start `ja1-port` with no arguments. It plays the game found next to the program (or in the folder
  that `JA1_GAME_DIR` names). First the setup screen opens; its lever starts the game: the title films, then the
  main menu. Set the SETUP row "Setup first" to off and a start goes straight to the game.
- **Setup screen**: `ja1-port --setup` (or `setup.sh` / `setup.bat` in the package) always opens the setup screen.
- **Fullscreen**: Alt+Enter switches borderless fullscreen on or off while you play (this session only).

Each option has one row on one of 5 tabs:

- **SETUP**: window, mouse, sound, films and the GAME plate.
- **CONTROLS**: keys and clicks.
- **DISPLAY**: what the view, the cards and the boxes show.
- **RULES**: fixes and rule changes, mostly 1.15m switches.
- **CAMPAIGN**: the level of a new game, merc traits, guns and Deadly Games.

How the setup screen works (all keys: [keys.md](keys.md)):

- Click a tab, or press Tab / Shift+Tab, to change the tab. The tab and the row under the pointer light up.
- A tab with many rows has more than one sheet. It shows a SHEET plate left of PULL TO PLAY. PgDn / PgUp show the
  next sheet or the sheet before.
- A row with the └ mark depends on the row above it. It is dim while that row is off.

The tabs RULES and CAMPAIGN belong to the picked game: each game keeps its own in `GAME.CFG` in its save folder. The
tabs SETUP, CONTROLS and DISPLAY are one set for all games, in ja1.cfg. A game without `GAME.CFG` plays with the lines
of ja1.cfg. A change to a RULES or CAMPAIGN line in ja1.cfg does nothing for a game that has `GAME.CFG`.

The setup also keeps a second copy, `ja1.cfg.bak`. When ja1.cfg is missing, the next start puts the copy back and the
setup says so. To go back to the defaults, delete both files.

The music and sound volume (volume keys, VOLUME gauges on the H card) is also
kept there for the next start. With no volume line, the game starts at the 1.13b volume. The game changes only an
existing ja1.cfg.

If the game crashes, it adds a report to `crash.txt` beside ja1.cfg: the time, the kind of crash and the last 32 log
lines. Each crash adds one more report. Above 256 KB, the old file becomes `crash.old.txt`. Send `crash.txt` with a
bug report.

### Defaults

Each setup row is also a line in `ja1.cfg`. `ja1.cfg.example` in the package lists every key, its values and its
default.

Every mod is off by default, except **Quick keys**, **Help card**, **Office save** and **Item voice**. UI revamp is experimental.

| Tab | Rows |
| --- | --- |
| SETUP | window and sound options, GAME plate |
| CONTROLS | Quick keys, Arrow keys, Turn warning, Restore list, Hand, Quiet pickup, Help card, Office save, Save on quit |
| DISPLAY | Menu bar, Enemy row, Face marks, Hit chance, Item ping, Event log, Noises, A.I.M. grid, Stat costs, Stat bars, Item stats, Short text, Task chance, Merc looks |
| RULES | Fixes (with Old bandages), OverEnth fix, Enemy armor, Map armor, Steady aim, Quiet hits, Gas mask, Rating 100+, Cover, Sweep (with Quest items) |
| CAMPAIGN | New Game+, New traits (with Joke traits), Traits, Guns & ammo, DG mercs, DG voices, DG lines, DG faces, More barks (with Barks) |

Some options have no setup row. You change them on the MODS page of the H card in play: Face, Rsv AP, Unseen enemy,
Place, Show marks, Last seen, Item voice, Sector intel, Edge scroll, Middle, Pan. UI revamp and its Scale have only a line in `ja1.cfg` for now.

### Games, quick saves and cheats

The plate `GAME: NAME` on tab SETUP picks the **game**. The port has this, the original does not.

- A game is one folder of save files. The files in `saves/` are the game MAIN. Game N lives in `saves/N/`.
- The picked game goes to ja1.cfg (no line = MAIN).
- The office Save / Restore list, Quick Save and "Continue last day in progress?" work as in 1.13b inside the
  picked folder.

The `<` and `>` buttons of the plate step through the games. A click on the name opens the GAMES page. It has the
sheets GAMES, QUICK SAVES and CHEATS.

- **GAMES**: one row per game. A click on a row picks the game.
  - NEW makes an empty game with the switches that are set now. Type its name: 1 to 8 letters or digits. The setup refuses a bad or reserved name and says why.
  - COPY copies the picked game, with its settings, under a new name.
  - DELETE asks `Delete?` and moves the game to `TRASH`.
- **QUICK SAVES**: row 1 is QUICK SAVE, then the kept sets, newest first. A kept set holds QUICK.SAV, QUICK.STS, DAY.SAV,
  OFFICE.SAV and their side files, in `<game>/KEPT/`. Click a row to frame it. The buttons act on the framed row:
  - KEEP keeps the set.
  - USE puts the set back in place of the game's day files.
  - COPY copies the set.
  - DELETE deletes the set.
- **CHEATS**: each button changes QUICK.SAV of the picked game at once.
  - ADD adds money (slider: 5000, 10000, 25000, 50000).
  - HEAL ALL heals every merc who lives.
  - MEDKITS puts a medical kit in pocket 7 of every merc who lives (a full pocket is skipped).
  - BEST ARMOR gives each merc who lives the best helmet and body armour at condition 100.
  - AIM adds to marksmanship (slider: 5, 10, 20, 30; at most 100).
  - REVIVE is always grey: a quick save is a fight, and a merc who died has no body to give back.

The port also keeps an AUTO set before each step that writes over or deletes QUICK.SAV: a Quick Save, USE, the start of
a day or of a new game, a declined Continue, Exit to DOS. The newest 5 AUTO sets of a Quick Save or of USE stay. The other
AUTO sets stay until you delete them. A game that another port holds open (`GAME.LCK`) cannot USE or DELETE.

Before the first cheat, the port keeps the old QUICK.SAV as a set named `CHEAT hh:mm`. UNDO goes back to it. A cheat that
would change any other byte writes no file. A button is grey when there is nothing to do, when there is no QUICK.SAV or
when another port holds the game.

## Game version

The port plays version 1.13b. You need only the GOG game (1.13). The official 1.13b patch of Sir-tech changes 208 bytes
of game data (`DAT/XRA.DAT`, `DAT/QUESTS.DAT`). Its `JA.EXE` changes only the version text. The port puts these bytes
in as it reads a GOG 1.13 file, so a plain GOG folder plays the same game as a patched one. The 1.13b patch files
(`JA113B.ZIP`) are optional: copied over the GOG files, they give the same game.

At each start the port checks `JA.EXE`, `DAT/XRA.DAT` and `DAT/QUESTS.DAT` (SHA-256). Any other `JA.EXE` stops the start
with a box that names the file. The save folder `saves/` beside the program is made at each start. If it cannot be made,
the start stops with a box that names it.

## Fan fixes

Setup tab RULES, row **Fixes**. Values: Off (default), 1.15m, All.

- **Off**: the game as Sir-tech made it (1.13b).
- **1.15m**: the bug fixes of the unofficial 1.15m patch.
- **All**: 1.15m plus our own port fixes (see [Port fixes](#port-fixes)).

We wrote the fix code ourselves, from the 1.15m changelog, and checked each fix against the 1.15m exe. No 1.15m file
ships with the port. One fix (sneak practice once per step) has no changelog line: we found it in the 1.15m exe.

**DarzaR**, the author of the unofficial 1.15 patch, found and documented the bugs. The 1.15m release fixes bugs that
**MitchShudlem** found. Forum thread: https://www.gog.com/forum/jagged_alliance_series/ja1_unofficial_115_patch

Not included: 1.15m drops ordinary items in a leaving merc's last two inventory places. The port keeps the 1.13b rule:
they go to the team store.

Details: [THIRD_PARTY.md](../THIRD_PARTY.md).

## Port fixes

Fixes level **All** adds our own fixes for bugs that this project found in 1.13b and that 1.15m leaves. Examples:

- a key ring that damaged the hand item
- a crash on the save name line
- an empty inventory pool that could crash the game
- voices and battle sounds that stopped too early
- an enemies' turn that could freeze

One line per fix: [THIRD_PARTY.md](../THIRD_PARTY.md) "Port fixes".

## Quick keys

Setup tab CONTROLS, row **Quick keys**. Default: on. Keys that 1.13b does not have. It changes input only, no game rules.

- Key I closes the inventory screen (as Escape).
- Escape or M closes the guard screen that key M or the map button opened.
- A middle click on a portrait selects the merc and centres the view on them, also when they are on the screen.
- The face on the inventory screen blinks.
- The mouse wheel scrolls lists. One notch = one click on the arrow of the assignment screen's inventory pool and of the
  A.I.M. grid pages. On the setup screen and the H card the wheel moves the row mark. Shift + wheel shows the next or
  the previous page. The wheel does nothing in the tactical view or on the island map.

Row **Face** (under Quick keys; H card MODS page only). Values: Select (default), Center. Select: the middle click selects
the merc and centres the view. Center: it centres the view only, and the selected merc stays.

## Turn warning

Setup tab CONTROLS, row **Turn warning**. Default: off.

In a turn-based fight, the first end-turn order (key D or DONE) does not end the turn while a merc has the AP for a step or
a shot. It shows `N MERCS CAN STILL ACT`. A second order ends the turn.

Row **Rsv AP** (H card MODS page only). Values: Keep (default), Use.

- Keep: a merc counts only when his AP above his reserve (the red AP number on his face) pays a step or a shot.
- Use: the port counts all his AP.

## Restore list

Setup tab CONTROLS, row **Restore list**. Default: off.

Alt+R (and Quick Restore of the Control Panel) shows a list in place of the question `Quick Restore?`. Row 1 is the quick
save. Below it are the kept sets of the game, newest first, 6 rows at most.

- Each row shows the day, the game time, the sector and the real time of the save. A red sector plate = enemies were there.
- Up, Down or a click picks a row. OK, Y or Enter restores it. NO, N, Esc or the right button closes the list.
- A kept set also brings back its own day files, so Restart this day and Abort this day belong to that set. The quick
  save of before goes into an AUTO set.
- A save that does not load shows a message, and the game goes on as it was.
- The list also opens when only kept sets are there, for example after a new day deleted the quick save.

## Hand

Setup tab CONTROLS, row **Hand**. Values: Now (default, as 1.13b), Wait, Off.

It sets when the pick-up hand shows over an item on the ground in walk mode.

- Now: as in 1.13b.
- Wait: the hand shows after half a second on the same tile.
- Off: the hand never shows.

With every value, Ctrl still gives the hand at once.

## Quiet pickup

Setup tab CONTROLS, row **Quiet pickup**. Default: off.

A pick-up from the ground opens the inventory screen without the item's voice and without the item box. A picture item
(letter, photo, map piece) still shows its picture.

## Extras (1.15m switches)

The rows below change the rules more than a bug fix does. The 1.15m patch has them as command-line switches. The port has
one setup row for each, and all start off. They do not depend on the Fixes row. The code is our own, checked against the
1.15m exe. **DarzaR** made the idea and analysis of the 1.15m switches.

| Row (tab) | 1.15m switch | What it does |
|---|---|---|
| Enemy armor (RULES) | GEAR | Enemies placed on the map at the sector start get the helmet and vest that their armor level allows. In 1.13b almost all of them got none. The game gets much harder. |
| Map armor (RULES) | INV | Those enemies keep the helmet and vest of the map file instead of a random roll. Use it with Enemy armor. |
| Steady aim (RULES) | AIM | The hit chance penalty for a moving target uses the AP the target had when it entered the sector, so saved AP no longer make it jump. A shot at an enemy that the shooter does not see himself gets 23 points less. |
| Quiet hits (RULES) | IMPACT | A bullet that hits makes no noise at the hit tile, so the soldier who is hit does not first hear it as a nearby noise. Fewer interrupts. |
| Gas mask (RULES) | AIR | A gas mask in good condition (10 or more, 20 for the strong gas) also cuts mustard gas damage by its condition, and the mask wears out. |
| Old bandages (RULES, under Fixes) | HEALTHY | Bandages lower a merc's AP and aim again, as in 1.13b. It turns off that one rule of Fixes. With Fixes off it changes nothing. |
| Rating 100+ (RULES) | none | The overall performance rating can go above 100 % (on the A.I.M. statistics page and at the game end). 1.15 has it always on. |
| Arrow keys (CONTROLS) | none | On the assignment screen, with a merc selected: Left / Right pick the merc before / after. Up / Down scroll the inventory pool (as the panel buttons, without their click). 1.15y has it always on. |
| New Game+ (CAMPAIGN) | none | See below. |

**New Game+.** Set Difficulty gets a fourth level, GO AHEAD (1.15m).

- Hard level, 8 enemies in every sector, starting money 7777.
- A camouflage kit lasts 2 days instead of 3.
- The enemy may go for your home sector from day 1.
- The native guide drops two of its tip conditions.
- The team ledger names the level GO AHEAD.
- The enemy also sends waves from day 1 and moves out of sector 1 every 4 hours.
- Guards in a sector you do not own fight a little worse in auto-resolved battles.
- A stepped-on mine blasts harder.
- Two doors in sector 23 get their proper locks.
- A.I.M. success points follow the day rating (bad days take points away).

The rules belong to the saved game, not to this switch.

## OverEnth fix (mod)

Setup tab RULES, row **OverEnth fix**. Default: off (1.13b).

It fixes the Relentless and Nervous traits.

- A Relentless merc stays locked on a target only while his gun can fire (rounds left, not jammed, not broken) and while he sees that soldier himself.
- The lock follows the soldier he shot at, not the square.
- While the lock holds, his two hand boxes (strip and inventory screen) are dark. They refuse any move with his "not done yet" line.
- A knife locks him only while the target is next to him. 1.13b never locks a knife.
- A nervous merc counts only mercs who can act as company. 1.13b also counts dying mercs.

With the row off, a jammed or broken gun keeps the lock, and anybody on the old square holds it.

## Cover (mod)

Setup tab RULES, row **Cover**. Default: off.

A crouched soldier on or next to brush or a tree on the sight line is seen 15 % less far (40 % with camouflage).

## Guns & ammo (mod, experimental)

Setup tab CAMPAIGN, row **Guns & ammo** (`guns` in ja1.cfg). Default: off. One switch turns on all the parts in the next sections: Gun roles, Uzi + burst, New guns, Gun kit, Micky, Ammo types, Attachments, Gun drop and the new pictures.

The Uzi and Micky need the files of Jagged Alliance: Deadly Games (section "Deadly Games mods"). Without them the other parts work, but no one sells a gun kit.

## Gun roles (part of Guns & ammo)

Each old gun gets one job.

| Gun | Damage | Range | Speed | Extra AP needed for the first shot |
|---|---|---|---|---|
| Colt .45 | 26 (22) | 11 | 7 | 1 |
| Modified .45 | 34 (26) | 14 (13) | 7 | 1 |
| M14 | 42 (34) | 28 (20) | 8 (9) | 3 (2) |
| Modified M14 | 46 (38) | 33 (25) | 8 (9) | 3 (2) |
| M16 | 36 | 20 (25) | 10 | 2 |
| Modified M16 | 40 | 25 (30) | 10 | 2 |
| Ithaca 37 (the Shotgun) | 4 pellets of 24 | 9 | 5 | 2 |
| Mossberg 590 (the .12g Rifle) | 3 pellets of 22 | 12 | 7 | 2 |
| Mod. Mossberg (the Mod.12g Rifle) | 3 pellets of 24 | 14 | 7 | 2 |

The last column is only a test: a merc needs these AP on top of the shot to raise the gun and fire. The game then takes 2 AP to raise a long gun and 1 AP to raise a handgun, as in 1.13b.

The numbers in brackets are from 1.13b. Two revolvers also have a real name here: the .357 Magnum is the **Ruger GP100**, and the Modified .357 is the **Mod. Ruger**. The recorded item voice still says the old names.

The .38 revolver, the Ruger GP100 and the Mod. Ruger never jam. Enemies use the same numbers, and the item cards show them.

The pellets of one shot leave together in a cone of 8 degrees. Each pellet has its own roll to hit, and it can hit anyone in its way. One shot uses one round. The pellets have short pale trails, and some smoke stays at the muzzle. Each pellet that hits shows its own damage number over the target. The bullets of a burst do the same.

The pellets of an **enemy** are weaker: 16 for the Ithaca 37, 14 for the Mossberg 590, 16 for the Mod. Mossberg and 18 for the Sawed-off. All other numbers are the same. The shooter counts, not the gun: a merc who picks up the gun has the numbers of the table.

## Uzi + burst (part of Guns & ammo)

This part needs Deadly Games: the setup takes the picture and the sound from your own copy.

The Uzi is a 9mm gun with a clip of 15, damage 22 and range 12. It takes a silencer and a scope like the Beretta. One Beretta on the maps (sector 17) is an Uzi in a mid or high sector; sector 28 is low and keeps its Beretta. The supply crate of day 17 holds one in place of its .357 Magnum in a mid or high sector. An enemy of level 3 and up with a Beretta has an Uzi 1 time in 4. A low sector keeps the retail guns, and so does a map or crate that the game already set up.

- **Key B** sets the Uzi in the hand of the selected merc to bursts, and back to single shots. A click on the lower right corner of the gun box does the same. Both also work while you aim: the target stays, and the AP number and the hit chances change. With too few AP for a burst the gun stays on single shots.
- Three cartridges on the gun box mean burst. They are dark when fewer than 3 rounds are left, and then the gun fires one.
- A burst fires 3 bullets and costs 2 AP more than a shot. It has no aim clicks.
- The recoil lowers the chance of each bullet, more so at a distance. With **Hit chance** on, the cursor shows three numbers, one per bullet.
- Each bullet rolls its own hit, also at the next tile. A single shot at the next tile always hits, as in 1.13b.
- Each bullet can jam the gun. A jam ends the burst.
- Each bullet of a burst has a light trail and a flash at the muzzle. A single shot looks as in 1.13b.
- An enemy with an Uzi fires a burst at range 5 or less. This happens once per turn, and never in an interrupt.

## New guns (part of Guns & ammo)

Nine more guns use the ammo of the old guns:

| Gun | Ammo | Rounds | Damage | Range | Note |
|---|---|---|---|---|---|
| Sharps | .38 | 6 | 34 | 20 | accurate, slow |
| Winchester 66 | .38 | 6 | 24 | 18 | |
| Python | .38 or .357 | 6 or 10 | 22 or 31 | 14 or 15 | never jams |
| Thompson | .45 | 6 | 30 | 12 | bursts |
| MP5 | 9mm | 15 | 24 | 16 | accurate, bursts |
| Sawed-off | 12g | 6 | 4 pellets of 28 | 6 | wide cone, hard close up |
| Remington 700 | M14 | 20 | 46 | 30 | accurate, slow |
| FN FAL | M14 | 20 | 48 | 25 | hits harder than an M14, bursts |
| Steyr AUG | M16 | 20 | 40 | 20 | bursts |

- In a mid or high sector, 2 of 5 guns on the map and in the crates can be a better gun with the same ammo. A Colt .45 becomes a Thompson, a Ruger GP100 a Python and a Beretta an MP5. In a high sector an M14 also becomes an FN FAL, and an M16 a Steyr AUG. Each campaign picks other ones. The number of guns stays. In a low sector the guns on the ground and in the crates stay as in 1.13b. The home sector and most of the east are low.
- The retail maps hold no .38 gun. The Sharps and the Winchester 66 come from A.I.M. mercs, from enemies, from **Micky** and from a search.
- **Each campaign hides one of each new gun on the island**, with a full clip, a condition of 70 to 90 and three boxes of its ammo. So a search of closed crates and cabinets pays. The lighter guns lie nearer to home, and the best ones lie in the far west. The places are different in each campaign, and a reload changes nothing.
  - The gun is not in view on the ground: put the hand on the container to search it.
  - The boxes lie in a second container of the sector, or on the floor beside the gun's container.
  - A sector with no free container shows nothing. With **Sweep** on, you get its gun too.
  - The Uzi is not one of these guns. The section "Uzi + burst" tells where it lies.
- 13 A.I.M. mercs bring a new gun in place of the old one, with the same ammo. For example, Kelly has the Remington 700 and Ivan has the Winchester 66. Mike has the Uzi when the Deadly Games files are there. The gear page at A.I.M. shows the gun. A merc who is on the team already keeps his gun.
- 1 in 4 enemies of level 3 and up has a new gun. The SMGs, the Remington 700 and the Sawed-off are included. Enemies of level 1 and 2 keep the retail gun. No enemy has a Steyr AUG or an FN FAL.
- **Key B** sets a gun with bursts to bursts of 3, as for the Uzi. A burst costs 3 AP more than a shot, 2 AP more with the Thompson, and 4 AP more with the FN FAL.
- The Sharps, the Winchester 66 and the two SMGs are held and fired as long guns. They keep the sound of the old gun.
- Each new gun has its own picture, also on the ground. The Python needs the files of Jagged Alliance: Deadly Games for its picture; without them it shows the Mod. Ruger. All of them but the Sawed-off take steel (section "Attachments").
- The team store takes the new guns and the Uzi. They stand at the end of its list, after the old item types. The save file itself holds the old gun; the file `.GUN` beside it says which new gun it is. Keep the two files together.

## Gun kit (part of Guns & ammo)

Put the kit on the gun in the hand of a merc, in the box where a scope goes.

- A condition below 75 rises to 75. A jam clears. The rounds and the attachment stay.
- A kit works once, and not in a fight. It does not go on a gun that needs nothing.
- The gun dealer sells it (**Micky**). No sector or crate holds one.
- With the mod off, a kit in a save is an oil can. It is a gun kit again when the mod is on.

## Micky (part of Guns & ammo)

This part needs the files of Jagged Alliance: Deadly Games (section "Deadly Games mods"). A gun dealer comes to the island map on some mornings.

- His first visit is on the morning of day 3, 4 or 5. The next ones come 2 to 4 days apart. A reload changes neither the days nor the goods.
- He brings four goods, one of each: two guns and two other things. One of them can be ammo for a gun of your team. From day 11 one of the guns is always a better one.
- With **New guns** on, that better gun is a new one that neither your team nor the team store has, until you have them all. One of the other goods is then always ammo for a gun of your team, when he has such a box on that day. He sells three boxes at once, for three times the price of one.
- What you buy goes to the team store. The money goes from the balance of the team.
- He buys things from the team store for 15 percent of his own price. The condition does not count, so he takes the worst one of its type.
- Mouse: BUY and SELL choose the side, a click marks a thing, the button at the right does the trade. Keys: B, S, Left, Right, Enter, and Escape to end the visit.
- He comes once each morning. What is left of his goods goes into the file `.GUN` beside the save.

## Ammo types (part of Guns & ammo)

An ammo box is normal, armor piercing or hollow point. Two supply crates and the gun dealer have the two special types.

| Type | Number and bar | Damage | What armor stops |
|---|---|---|---|
| Normal | number as in 1.13b, yellow bar | as in 1.13b | as in 1.13b |
| Armor piercing | blue | 10% less | half |
| Hollow point | orange | 30% more | double |

- All types of a caliber lie in one stack. The bar beside the stack has one color per box. The box on top loads next.
- The color of the number on a gun shows the type in the gun. The color of the number on a stack shows the type that loads next.
- **Ctrl + click** on a stack marks the next type in it. This is free. A reload takes the marked type. If that type is gone, it takes another one.
- A box of another type on a loaded gun changes the type now. This costs 4 AP in a fight and nothing outside.
- The rounds that were in the gun stay with that gun. They load first when the gun goes back to their type. The file `.GUN` beside the save keeps them.
- The item box tells the type and its effect, also with **Item stats** off. The box of an ammo stack has a short text then, because the 1.13b text calls each 9mm clip hollow point.
- A campaign has at most 24 special boxes, or 23 with **New guns** on:
  - The supply crate of day 17 (sector 18) holds 3 armor piercing boxes for the M14.
  - The supply crate of day 26 (sector 43) holds 3 armor piercing and 2 hollow point boxes for the M16.
  - From day 11 the ammo box of **Micky** is a special one, at twice the price. He sells at most 16, one at a time. With **New guns** on he sells three at once, and at most 15. Without Deadly Games only the two crates have special boxes.
- Pellets and the bullets of a burst have the type in the gun. Enemies always have normal rounds.
- With the mod off, every box and every round is normal. The types come back when the mod is on.

## Attachments (part of Guns & ammo)

This part acts on the guns that **Gun roles**, **Uzi + burst** and **New guns** bring. A gun holds a silencer or a scope, not both. Steel makes a Modified gun with its own name, picture and card.

| Gun | Silencer | Scope | Steel |
|---|---|---|---|
| Sawed-off | no | no | no |
| Sharps, Winchester 66, Remington 700 | no | yes | damage +4, range +5 |
| Python | no | yes | damage +4, range +2 |
| Thompson, MP5 | yes | no | no recoil |
| Uzi, Steyr AUG | yes | yes | no recoil |
| FN FAL | no | yes | no recoil |
| Ithaca 37 | no | no | tight barrel |
| Mossberg 590 | no | yes | tight barrel |

- **No recoil:** bullets 2 and 3 of a burst have the chance of bullet 1.
- **Tight barrel:** range +3, and the pellets leave in a cone of 5 degrees, not 8.
- The work with steel can fail, as in 1.13b.
- With the mod off, a Modified gun in a save acts as the plain gun. It is Modified again when the mod is on.

## Gun drop (part of Guns & ammo)

A dead enemy can drop the gun in his hand. In 1.13b an enemy drops only what is in his pockets.

- An old gun drops 1 time in 10. Its condition is 20 to 50 %.
- A gun of **New guns** or an Uzi drops 1 time in 3. Its condition is 40 to 70 %, and one box of its ammo lies with it.
- The gun is empty.
- A new gun drops as itself. It is not set to bursts.
- An enemy with a gun in a pocket drops only that one, as in 1.13b.
- Guards, allies and mercs follow 1.13b.
- With **Sweep** on, the gun and the box go to the team store like any other loose item.

## Sweep (mod)

Setup tab RULES, row **Sweep**. Default: off. At the end of the day, the loose items of each sector that you won that day go to the team store. The next morning you find them there.

An item goes to the store only when all of this is true:

- A merc saw it.
- It lies on open ground or floor, not in a crate or other furniture.
- A merc with 15 health or more can walk to it. A closed door or deep water stops the walk.
- It has no trap. A trapped item stays, also when nobody found the trap yet.
- It is not a mine, a live charge, a baseball, money, a key, a note or a story item. An Uzi and the guns of New guns do
  go to the store.
- The store has room for it.

The sweep takes every sector that you won that day and still hold. All of it happens at the end of the day, so you can come back for an item until then. In a sector that you left, the walk starts at the map edge where the squad left. It does not touch a sector that you won on an older day.

The one exception is the hidden guns of **New guns**. Each day end brings the hidden gun and its three boxes from every sector that you hold with no enemy in it, also from a sector of an older day. They come out of the container, also when it is locked, far away or not searched. A hidden gun that has no place on the map comes to the store in the same way.

Row **Quest items**, under Sweep. Default: off. With it on, the sweep also takes a quest item, by the same rules.
The item goes into the second hand or a vest pocket of the first merc in the sector with room, not to the store, so
the day end counts the quest. It counts as a pickup, but the merc says nothing. When no merc has room, the item stays
on the floor. Keys and notes stay.

## .38 box (part of Guns & ammo)

The .38 ammo gets a new picture: an open box with rounds and two loose ones. You see it in the inventory, on the strip, in the team store, on the cursor and in the item box. Only the picture changes. The picture on the ground stays.

## Gun pictures (part of Guns & ammo)

The 14 guns of 1.13b get redrawn pictures in the inventory, on the strip, in the team store, at A.I.M. and in the item box. On the ground the two shotguns and their Modified forms get a new picture too. Only the pictures change.

## New traits (mod)

Setup tab CAMPAIGN, row **New traits**. Default: off (1.13b).

- 21 mercs get a new trait of their own. Examples: Knife Surgeon, Bastion, Quick Draw, Pacifist, Blast Proof, Pitcher, Lab Rat, Body Slam, Lone Wolf, Lazarus, Big Ears, Competent.
- Relentless, Nervous Alone and Native get a new rule.
- A head hit can give any merc a concussion.
- Every trait but Native gets a new name.

All rules: [docs/mods/new_traits.md](mods/new_traits.md).

Row **Traits** (tab CAMPAIGN) picks how the traits show. Values: Show (default), Find, Hide.

- Show: always.
- Find: after the trait acts.
- Hide: never.

It works with New traits off too. Then it shows the 1.13b trait under its strategy guide name.

Row **Joke traits** (under New traits; counts only with New traits on). Default: off. Reuban's Murderer gets its strong numbers,
Needle gets Evil Eye and Smoke gets Prankster. Not for a fair game. Rules: [docs/mods/new_traits.md](mods/new_traits.md).

## A.I.M. grid (mod)

![A.I.M. grid with 24 faces, sort and filter](shots/mods/aim_grid.png)

*The A.I.M. grid: 24 faces per page, the filter on CAN HIRE.*

A page of A.I.M. with all mercs on one grid.

- Setup tab DISPLAY, row **A.I.M. grid**. Default: off.
- A.I.M. shows all mercs as 6 x 4 faces per page.
- A sort and a filter (ALL / NOT AWAY / CAN HIRE) help you find a merc. The filter uses the same refusal rule as the game.
- The merc page has BACK, not EXIT. You leave A.I.M. from the grid only (its EXIT or Escape).
- Saves stay the same.

## Hit chance (mod)

![Combat aim step with 23% under the red reticule](shots/mods/hit_chance.png)

*Hit chance: 23 % in yellow under the reticule (trees lower the line of fire).*

The chance of a shot, under the aim cursor.

- Setup tab DISPLAY, row **Hit chance**. Default: off.
- The combat aim step shows the chance under the red reticule: Chance to hit x the chance that the bullet gets there.
- The number stops at 99 % before trees and mercs lower it. So more aim clicks can show the same number.
- A shotgun shows its pellets and the chance of each one: `4x50%`.
- At the next tile a single shot always hits, so the label shows 100 %. A burst keeps its own numbers there.
  - White: a clear path.
  - Yellow: trees, a window or a merc close to the shooter lower the chance.
  - Red `--`: a wall or a merc farther away blocks the shot.
- Soldiers that you cannot see count as empty squares.
- A knife shows the chance of the blow at the soldier on the tile, in white. It is 99 when the target does not see the
  attacker or has less than 15 health. Else it is the game's melee chance. No label shows when no seen soldier stands there.
- A thrown item shows the chance that it lands on the square (white). With Fixes 1.15m or All, a red `--` shows when the square is too far to reach.
- Punch and rocket weapons show nothing: 1.13b has no punch (the empty hand picks up) and no rocket weapon.
- Saves and replays stay the same.

## Stat costs (mod)

| Stat card | Inventory |
| --- | --- |
| ![Stat card with AP/TURN, HEAD HIT, WOUNDS and BREATH rows](shots/mods/stat_tips_card.png) | ![Inventory stat box with a red wisdom value](shots/mods/stat_tips_inventory.png) |
| *The card: AP per turn, the red row of a critical hit to the head, and the AP and hit chance that wounds and low breath cost.* | *The inventory: wisdom lost today to that hit shows red.* |

What wounds and low breath cost a merc.

- Setup tab DISPLAY, row **Stat costs**. Default: off.
- A held click on a merc's bars grows the stat card by these rows:
  - AP/TURN: AP per turn of max AP.
  - WOUNDS and BREATH: the AP and the hit chance that wounds and low breath cost. Example: `AP-2 HIT-14%` means the merc hits 14 % less often than when fit (a share of the chance, not points).
  - A red row for a stat lost today to a critical hit.
- The inventory stat box shows the same rows under the pointer.
- Saves stay the same.

## Stat bars (mod)

| Progress view | Hover tip |
| --- | --- |
| ![Inventory stat box with a gold bar per stat](shots/mods/stat_progress_view.png) | ![Larry's red bars and the tip AGI: -1/100 LOSING](shots/mods/stat_progress_larry.png) |
| *Grunty: a gold bar per stat shows the practice toward the next point.* | *Larry: red bars show what is left before he loses a point; the tip gives the number.* |

A bar for each stat in the inventory stat box (the progress view).

- Setup tab DISPLAY, row **Stat bars**. Default: off.
- A left click on the inventory stat box (no item on the pointer) shows a bar per stat in place of the numbers. Another click shows the numbers again.
- Gold: practice toward the next point (for the level: toward the next level).
- Red (Larry, Moses, Pops): what is left before a point is lost.
- Empty bar: this merc does not learn by practice.
- With Stat costs on too, the stat box tip in the view starts with the number of the stat under the pointer (`85/100`, or `30/100 LOSING`) and says how the stat grows.
- Saves stay the same.

## Menu bar (mod)

| Strip | MENU list |
| --- | --- |
| ![Top strip with DONE, INV and MENU](shots/mods/menu_bar_strip.png) | ![The MENU list open under MENU, MAP lit](shots/mods/menu_bar_list.png) |
| *The top strip keeps DONE and INV; MENU takes the place of ABORT; the well between them holds the enemy busts.* | *MENU opens a list: MAP, TRAV, OPT, HELP, MODS and, after a gap, ABORT.* |

A top strip with three buttons in place of six.

- Setup tab DISPLAY, row **Menu bar**. Default: off.
- The top strip of the tactical screen shows DONE, INV and MENU.
- A click on MENU opens a list under it: MAP, TRAV, OPT, HELP, MODS and ABORT.
  - A click on an item does what its 1.13b button does.
  - HELP and MODS open the help card (MODS on its MODS page).
  - TRAV is grey when the 1.13b TRAV button greys or does not react.
  - HELP and MODS are grey with the help card off.
- The keys M, T, F10, H and A also pick their item while the list shows.
- A click outside the list, a right click, Escape or a second click on MENU closes the list. That click does nothing else.
- The game stands still while the list shows.
- Between INV and MENU the strip has a recessed well.
- With Enemy row on too, the row of enemy busts moves from the map corner into that well.
  - The well holds at most 9 busts (enemies in sight first). Enter still steps through all of them.
  - A click on a bust moves the view to that enemy (or to where your mercs last saw it).
  - Half a second on a bust shows its card under the strip.

## More barks (mod, voice pack)

Setup tab CAMPAIGN, row "More barks" (`more_barks`), with the row "Barks" (`bark_pack`) under it. Mercs get extra
battle barks, and strained ones when hurt or winded. Hurt means open wounds above half of the merc's max health: a low
max and bandaged health do not count. Winded means breath at 40 or below. The row "Barks" picks what plays:

- Orig: the 1994 barks.
- Mixed (at the start): the 1994 barks and the new ones.
- New: only the new ones. A bark that the pack does not have stays the 1994 one.

"Barks" is also live on the MODS page of the H card while "More barks" is on.

- The [voice pack](../README.md#more-barks) `ja1-port-voices-*.zip` is a separate download (about 25 MB). Unzip it into the folder of
  `ja1-port`: it adds one folder, `BARKS/`. A `BARKS/` in the game folder or one folder under the program also works.
- Without the pack the row is dead (off and dim, cannot be switched on) and the game keeps `more_barks` off.
- To remove the pack, delete `BARKS/`.
- Missing profiles or kinds fall back to the original bark. It uses its own RNG and never changes game state.

## UI revamp (mod, experimental)

UI revamp is experimental. The work is not finished, and parts of the screens change from release to release.

A much bigger map view in a big window.

- No setup row while the mod is on hold: write `ui_revamp = on` in ja1.cfg. Default: off.
- It needs a window of at least 1280 x 720.
- The tactical screen fills the window at a whole scale. The top strip is in the middle at the top. The 8 merc faces are in one row at the bottom. The hand item box is in the left corner. The map view is much bigger round them.
- Line `ui_scale` in ja1.cfg. Values: Auto (default), 2x to 8x. Auto picks the biggest scale with 540 game pixels of height (else 360). 2x to 8x pick that scale, or the biggest smaller one that fits.
- Past a sector edge the map shows the next sector's ground under a black checker. A click there does nothing.
- A click anywhere else on the map reaches the game at its tile. The tile cursor shows there.
- The mouse wheel over the map moves it one step up or down. Shift + wheel moves it left or right. Ctrl + wheel zooms the map (so do PgUp and PgDn).
- Other screens (office, A.I.M., island map, guard screen) show at the largest whole scale in the middle of the window, with stone round them.
- A merc on the map part you see counts as on the screen. An arrow at a sector edge moves the map on past the edge.
- When the view jumps (a new sector, a load, a merc select), it moves on if a merc would stand under the top strip or the slot row. After a sector entry the whole squad shows above the slot row.
- Saves stay 1.13b saves, so they load with the switch off.

| Action bar | Minimap and log | Cards on the big view |
| --- | --- | --- |
| ![The ACT bar open over the slot row: CROUCH to LOOK, CAMO grey](shots/mods/ui_revamp_act.png) | ![The minimap under MAP and the log window under LOG](shots/mods/ui_revamp_map_log.png) | ![Mark card above a slot, enemy card under the strip, help card in the middle, hold hint](shots/mods/ui_revamp_cards.png) |
| *960 x 540: the ACT tab open; CAMO is grey because Grunty carries no camouflage kit.* | *640 x 360: MAP opens the minimap, LOG opens the log window (with Event log on).* | *640 x 360: the cards of the other mods open on the big view.* |

Three tabs open and close parts of the big view. The setup keeps which tabs are open.

- **ACT** (left, over the slot row) opens the action bar: CROUCH / STAND, SNEAK, SWAP, DRINK, CAMO, MAX AIM, RSV PTS, NEXT, ENEMY and LOOK. Each button does what its 1.13b key or click does, at the same AP cost. A grey button cannot act now (for example DRINK with no canteen in the merc's hands or pack).
- **MAP** (top right) opens a minimap of the sector at 1 pixel per tile. It shows your mercs, the enemies they see and a frame round the shown part. A click on it moves the view there.
- **LOG** shows with Event log on. It opens the log window under the minimap.

The cards of the other mods (mark card, enemy card, hold hint, help card, enemy row) open on the big view at their own places.

Options under UI revamp. None has a setup row: you change them in play. All are off by default except Edge scroll.

- **Minimap**: shows the minimap at the top right of the big view. The MAP tab switches it.
- **Action bar**: shows the action bar above the merc faces. The ACT tab switches it.
- **Sector intel** (H card MODS page only): the guard screen (key M), in its SECTOR mode, shows how many enemies hold a sector next to a sector you own. NONE (0), FEW (1 - 2), SOME (3 - 5) or MANY (6 - 8). Every other sector shows UNKNOWN. The screen never shows the exact count.
- **Edge scroll** (H card MODS page only; on by default): the mouse at the window edge moves the map, as in 1.13b. Off: it does not.
- **Middle** (H card MODS page only). Values: Drag (default), Auto. Hold the middle button on the map. Drag: the map follows the mouse. Auto: the map moves toward the mouse, faster when it is far.
- **Pan** (H card MODS page only). Values: Step (default), Smooth. Step: the map jumps one tile per step, as in 1.13b. Smooth: the map glides to each step (the game still moves in whole steps).

## Face marks (mod)

![Merc portraits with a red eye on seven mercs and an amber eye on Hector](shots/mods/spotted_eye.png)

*Left: an enemy sees seven mercs (red eye); IT stands far away (no mark). Right: Hector walked away and the turn
ended: the enemies saw him before (amber eye).*

Small marks on each merc portrait that show what the enemies know of the merc.

- Setup tab DISPLAY, row **Face marks**. Default: off. With it off the panel is the same as in 1.13b.
- Top-right corner: what the enemies know of that merc. Spotting is per merc, not per squad.
  - **Red eye**: an enemy sees the merc now.
  - **Amber eye**: enemies saw the merc before and know the last place.
  - **Grey ear**: enemies only heard the merc.
  - No mark: they know nothing.
- Top-left corner: the merc's own state (one mark, highest first).
  - **Full red drop**: heavy bleeding.
  - **Outlined red drop**: bleeding.
  - **Blue waves**: a merc who cannot swim is in deep water.
  - **White figure**: a nervous merc has no friend within 5 squares.
- Each mark sits in a small dark socket in the colours of the health bar frame.
- The marks change no game rule and use no dice.
- Key **B** moves the marks: portrait corners, a row beside the portrait, or only in the card. Shift+B hides them. Both choices stay for the next start.
- Rest the mouse half a second on a mark. A card opens beside the portrait with the merc's name and one line per mark (SEEN NOW, BLEEDING HEAVY, LOCKED ON TARGET ...).
  - The mouse off the mark, a click or a key closes the card.
  - A click on a mark selects the merc, as a click on the portrait does.
  - In the row beside the portrait the marks are display only: the mouse and clicks go to the map. Rest the mouse on the portrait to open the card.
- The marks show on the plain tactical screen only. A right click on a portrait (the switch view) hides them.
- With place "only in the card" (key B), the mark words in the stat card are yellow, apart from the stat rows.

Rows under Face marks (H card MODS page only):

- **Place** (Face, Row, Card). The same choice as key B.
- **Show marks** (on by default). The same choice as Shift+B.
- **Unseen enemy** (on by default). On: an enemy that you do not see can give a merc the eye too. Off: only an enemy your mercs see now gives the eye.

## Event log (mod)

![The log window under the map: fight start, turn heads, interrupts and a hit](shots/mods/event_log.png)

*The log window on the base screen: turn heads, INTERRUPT! lines and an enemy shot with its damage.*

A window that lists what happens in a fight.

- Setup tab DISPLAY, row **Event log**. Default: off. Off = 1.13b.
- Key **J** shows or hides the log window over the lower part of the map. Row **Log window** (under Event log) is the same choice.
- It lists the turn heads, interrupts, kills, each shot with HIT and its damage or MISS, and what the mercs say.
- The mouse wheel over the window scrolls back.
- The window is a hole in the map. A click there does nothing in the game, and the pointer is the arrow. A hold that starts on the map keeps its map point when the mouse goes over the window.
- With UI revamp on, the window stands at the right side of the big view.
- The log only reads the game. No game rule and no dice change.

The help card gets a LOG tab after MODS. The choices stay for the next start.

- **SHOW**: FIGHT, SHOTS, ROLLS, SPEECH, MESSAGES.
  - MESSAGES puts the text of each message box into the log.
  - ROLLS (off by default) shows the numbers of each shot under its shot line: the chance to hit and the roll (1 to 100, a hit at or below the chance), and the gun's damage times its factor, the body part, armour and the result.
- **LOG WINDOW**: the same choice as key J.
- **DEBUG**: more kinds (WALK, SIGHT, AP, HP, RANDOM, ITEMS, AI). DEBUG + RANDOM lists every random draw of the game.
- **SPAN**: how far back the window goes.
  - TURN: this turn and the 2 turns before.
  - SECTOR: from the sector entry (default).
  - DAY: from the day start.
  - ALL.

The game writes every log line to `events.log` in its save folder. The window reads back from that file when the span reaches past the newest 200 lines.

A thin bar at the window's right edge shows which part of the span is on screen. A click on the bar above or below its light part goes one window up or down. When the view is scrolled back and new lines come, a yellow `N NEW` line shows at the bottom. A click on it goes to the newest line.

![The log window with ROLLS on: an enemy shot with its to-hit roll and damage lines](shots/mods/event_log_rolls.png)

## Enemy row (mod)

A row of enemy busts at the top of the map view.

- Setup tab DISPLAY, row **Enemy row**. Default: off. Off = 1.13b.
- The row sits in the top strip with Menu bar on.
- One bust for each enemy that your side saw in this sector and did not see die.
  - Red bust: the enemy is in sight now.
  - Grey bust: out of sight, with the last health that your side saw.
- The bust fills from the bottom by the health level, from 0 DYING to 6 EXCELLENT (hit points / 15).
- A click on a bust moves the view to that enemy (or to where your mercs last saw it).
- Half a second on a bust shows its card.
- The row draws only what your side knows. No game rule, no dice and no save data.

Row **Last seen** (under Enemy row; H card MODS page only; off by default): also puts a grey bust on the map where an enemy was last seen.

## Item ping (mod)

Setup tab DISPLAY, row **Item ping**. Default: off.

Key **R** puts a ring on every tile in the view that holds an item that your mercs saw. The rings stay 2 seconds (longer while R is held). With the row off, key R does nothing.

## Noises (mod)

Setup tab DISPLAY, row **Noises**. Values: Box (default, as 1.13b), View, Log.

It sets where the line "NAME hears a ... noise" goes.

- Box: the 1.13b status box (the game waits).
- View: a short line in the INTERRUPT! place for 3 seconds.
- Log: no text on the screen.

Every value also writes the full line to the event log.

## Help card (mod)

Setup tab CONTROLS, row **Help card**. Default: on. Off = no card (1.13b has no help screen).

Key **H** in the tactical view opens a card over the map with the keys and the mouse of the screen.

- Pages: KEYS, MOUSE, MERCS and MODS (and LOG with Event log on).
- The MODS page holds the live switches of the mods and the volume gauges. A row of a mod shows only while that mod is on.
- The game clock stands still while the card shows.

## Office save

Setup tab CONTROLS, row **Office save**. Default: on.

- On: a game that ends in the office (window closed, Alt+X, Exit to DOS, Leave) is saved by itself. After the next
  start, Continue Game opens the office with that game. If the game ended after Sleep with no quick save, Continue Game
  opens the office of that evening.
- Off: as in 1.13b. After a restart, Continue Game opens the office with no team, and Restore Game loads a save slot.

The save slots do not change. The file is `EXIT.SAV` in the folder of the game; Sleep deletes it.

## Save on quit

Setup tab CONTROLS, row **Save on quit**. Default: off.

On: closing the window in a sector makes a quick save, with no question. The next start asks "Continue last day in
progress?". The quick save of before goes to the kept saves. No save is made in a fight when the game has "No Quick-Save
in Combat", and none while the enemies move.

## Item box mods

Three rows change the item box (the box that an item opens in the inventory screen, at A.I.M. and on the assignment screen). They change the picture only, no game rule. Item stats and Short text are on setup tab DISPLAY; Item voice is on the MODS page of the H card.

- **Item stats** (default: off). A band of stat rows under the item text.
  - A gun shows RANGE, AP/SHOT, DAMAGE, CLIP, NOISE and MODS.
  - A knife shows DAMAGE, AP/BLOW, NEXT TILE and SILENT.
  - A helmet or body armour shows STOPS, FULL ON, WORN ON, COMP 17 and WEARS.
  - A silencer, a sniper scope and ammo list what they fit.
  - Thrown items, placed items, mines and smoke have no band yet.
  - The AP rows show only where the merc is known.
- **Short text** (default: off). One line in place of the full 1.13b text, in a smaller box. An item with no short line keeps its full text. The lines are in `docs/help/item_lines.tsv`.
- **Item voice** (default: on). On: the item box says the item name (1.13b). Off: the box is silent. Its text and its waits stay.

## Merc looks (mod)

Setup tab DISPLAY, row **Merc looks**. Default: off. The H card (page MODS) switches it during the game.

- Each of the 60 A.I.M. mercs gets an own body in the sector: 7 body shapes, 5 haircuts, 4 skin colours and 7 hair colours.
- Fidel wears a beret and Ivan wears a fur hat.
- The game builds the pictures from the `SH.DAT` of your own copy. The short, fat, strong and tall bodies are the exception: their pictures ship with the port (`port/ja1front/art/`), made from the soldier pictures of the game.
- Enemies, guards, natives and the Deadly Games mercs keep the 1.13b body.
- It changes the picture only, no game rule and no save.

## Task chance (mod)

Setup tab DISPLAY, row **Task chance**. Default: off (1.13b).

- The disarm question shows `CHANCE n%` (0 to 100).
- The merge question shows `CHANCE n% FAIL: UP TO -N` (the worst loss; no loss line at 100).
- An explosives merge shows the range of the new condition.

The numbers come from the same formulas as the roll.

## Deadly Games mods

Four mods take mercs, voices, faces and the gun dealer Micky from **Jagged Alliance: Deadly Games** (Sir-tech, 1995) into the port. You need your own copy of Deadly Games (the GOG version). No Deadly Games file ships with the port. A converter makes the mod files from your copy, once.

### What you need

- the port with its Jagged Alliance game folder (the GOG folder with `JA1.gog` and `JA.EXE`);
- Deadly Games from GOG, installed (the folder with `DG.EXE` and `jadg.gog`).

### The main way: the setup converts by itself

Put the GOG Deadly Games folder in the `game` folder beside the program (or leave it where GOG installed it: `C:\GOG Games\Jagged Alliance - Deadly Games`, the GOG Galaxy games folder, `~/GOG Games` or the Heroic games folder). Then open the setup (`setup.sh` / `setup.bat`).

When a DG row has no files yet, the setup finds Deadly Games and converts it into the Jagged Alliance game folder. It says `Deadly Games found: 9 mercs, voices and faces added.` There is no question and no Python.

- It reads `DG.EXE`, `EDT/` and the CD image `jadg.gog` of Deadly Games.
- It writes 295 files beside `JA.EXE`.
- It saves the 7 original files that it changes in `DGMOD-BACKUP/` there.
- The next start of the setup does not convert again. A newer port converts again by itself.

Open the tab CAMPAIGN and switch the DG rows on. Each mod is off by default. With the mods off, the port plays as before.

### By hand (only the installer, or a converter run of your own)

The port cannot unpack the GOG installer `setup_jagged_alliance_-_deadly_games_*.exe`. With only the installer, install Deadly Games with it (or with GOG Galaxy) first, or use the converter script. It needs Python 3 (Linux: the `python3` package; Windows: python.org or the `py` launcher).

- Windows: double-click `dgconvert.bat` beside `ja1-port.exe`.
- Linux: `./dgconvert.sh` beside `ja1-port`.

It searches the same places as the setup. Give another place with `--dg DIR` (and `--ja DIR` for Jagged Alliance). On Linux, with only the Deadly Games installer in `game/` or `~/Downloads`, it first unpacks the installer (with `innoextract`) into `game/Deadly-Games`. `--remove` puts the game folder back as it was. If you also play the DOS original from the same folder, run `--remove` first: nobody tested the DOS original with the mod files.

### The four mods

All four are on setup tab CAMPAIGN and off by default.

| Setup row | What you see |
| --- | --- |
| DG mercs | 9 more mercs at A.I.M.: Malice, Mouse, Postie, Nails, Scope, Leon, Dyno, Buzz and Spam, with their Deadly Games faces, stats, voices and first gear set. Hamous stays the Jagged Alliance guide only: he is not at A.I.M. A save that holds one of these mercs gets a side file `.DGM`. |
| DG voices | The Deadly Games takes of about 730 A.I.M., day and morning lines of the 60 Jagged Alliance mercs, and of 95 combat voices. Each line plays either the old or the Deadly Games take, with its own text, by a pick that changes each day. The game's random numbers, saves and replays stay the same. |
| DG lines | A trial: three Deadly Games lines for moments that Jagged Alliance has no line for, for all 69 mercs: a merc kills an enemy, a merc's wound bleeds, a shot goes past a merc. An event brings its line half of the time, and each merc says each line once per day at most. The line waits until nobody talks. It is a voice with no balloon: the view does not move, and the event log shows the words. The game's random numbers and saves stay the same. |
| DG faces | The 8 faces that Deadly Games painted again (older looks): Gary, Snake, Leech, Hitman, Skitz, Static, It and Vinny. |

| DG mercs | DG voices off / on | DG faces off / on |
| --- | --- | --- |
| ![A.I.M. page of Malice](shots/mods/dg_mercs_malice.png) | ![Hurl's report with the JA1 line](shots/mods/dg_voices_off.png) ![Hurl's report with the Deadly Games line](shots/mods/dg_voices_on.png) | ![Gary with the JA1 face](shots/mods/dg_faces_off.png) ![Gary with the Deadly Games face](shots/mods/dg_faces_on.png) |
| *Malice, one of the 9 Deadly Games mercs, at A.I.M.* | *The same report of Hurl: the JA1 line, then the Deadly Games line on a day that picks it.* | *Gary: the JA1 face, then the older Deadly Games face (stubble).* |

Lines that Deadly Games does not have for its 9 mercs (Brenda and Fallow story remarks, payday, quit, raise and informer lines) show a short neutral text with no voice.

**Files missing.** When the converted files are not in the game folder, the port keeps the mod off and writes one line on the console, for example `dg_mercs off: no DAT/DGEYES.DAT in the game folder`. The setup shows the same: a dim DG row that stays OFF and does not move means the setup found no Deadly Games to convert. Point at the row: its help names the missing file and what to do. Then open the setup again. The row comes back with the value you set.

**Remove the mods.** Switch the rows off, or run `dgconvert.bat --remove` / `./dgconvert.sh --remove`. That deletes the converted files and puts the originals back from `DGMOD-BACKUP/`. Load a save with a Deadly Games merc only while DG mercs is on. With it off the port refuses that save.

Developer notes: `./t dgconvert --check` builds the files from `third_party/deadly_games` and tests every rule and the player route. The record layouts and mapping rules are in the `tools/dgconvert.py` docstring.

## Issues

Questions and bug reports: https://github.com/onehalf/ja1-port/issues

## Legal

This is an independent reverse engineering project for research, preservation and compatibility. Jagged Alliance
and its assets belong to their owners. The repo holds no game files, and the Ghidra output (`analysis/`) stays local.
Six files are edited game art: `short_body.png`, `short_fat_body.png`, `short_slim_body.png`, `strong_body.png`,
`tall_slim_body.png` and `tall_woman_body.png` in `port/ja1front/art/`,
bodies of the mod Merc looks. They will be removed if an owner of the game asks. You need a legal copy of the game to
use any of it.

The full statement and the licence: [README, "Legal"](../README.md#legal).
