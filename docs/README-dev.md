# ja1-port — the long project page

This page comes from the development repo. It describes every setup option and mod in detail. Issue numbers
(#NN) and Insert numbers point to the development tracker. Questions and bug reports: https://github.com/onehalf/ja1-port/issues


This project reverse engineers Sir-tech's **Jagged Alliance** (DOS, 1994) from its binary and ports it to Rust.
The target is version 1.13b: GOG v1.13 plus the official 1.13b patch files. No source code or source port of JA1
exists (the 2004 source release and Stracciatella are JA2 only). Behaviour comes from the asm, the Ghidra decomp
and live checks in the running original, not from guesses.

- **You need your own copy.** The repo holds no game files. Extract the GOG installer into `rom/` (see Setup).
- **The port is not finished.** It aims to be "faithful-ish": the original's behaviour and bugs stay, the internal
  structure may differ.
- **AI agents do most of the work.** Claude Code and other models write most of the code. The maintainer makes
  the decisions.

## Status

<!-- status:start -->
As of 2026-12-03 (`./t status`):

```
game functions    1030   named 508 + tentative 522, unnamed 0
diff-tested        941   91.4% of game functions (96.9% of game code bytes)
signatures         333   verified 120, traced 213
```
<!-- status:end -->

Original bugs that the port keeps: [docs/original_bugs.md](docs/original_bugs.md).

## Run the port

```sh
cd port/ja1front
~/.cargo/bin/cargo build --release
./target/release/ja1-port ../../rom/JA1.gog ../../build/game113b/JA.EXE --menu   # window, starts at the main menu
```

`build/game113b/` comes from `validate/patch113b.sh` (`./t check` runs it). The window needs SDL2 dev files. Other
modes (`--play SAVE`, `--script`, `--serve`, `--png`): [port/ja1front/README.md](port/ja1front/README.md),
[docs/serve.md](docs/serve.md).

## Inside

| Path | What it holds |
| --- | --- |
| [`port/ja1logic/`](port/ja1logic/README.md) | the port's game logic: Rust library with a C interface (`include/ja1logic.h`) |
| [`port/ja1front/`](port/ja1front/README.md) | the port's front end: window, screens, input, file reads from the CD image |
| [`tools/`](tools) | RE tools behind `./t` (LE loader, disassembler, Unicorn emulator, live bridge), and Python analysis copies of original routines used by the diff tests (not the port) |
| [`validate/`](validate/README.md) | checks against the original: diff tests, gate tests, live checks in DOSBox-X, save states |
| [`defs/`](defs) | struct layouts, typed globals and function signatures (`types.toml` is the single source of truth) |
| [`labels.csv`](labels.csv) | names and comments for addresses in `JA.EXE` |
| [`docs/`](docs/README.md) | behaviour notes (`spec/`), the strategy guide pages, mode notes |
| [`REVERSE.md`](REVERSE.md) | the RE notes: binary layout, memory map, findings per game system |
| [`THIRD_PARTY.md`](THIRD_PARTY.md) | credits for third-party work the port uses (the 1.15m fan fixes, #70) |
| [`scripts/`](scripts) | player launchers that the ja1-port packages carry (`setup.sh` / `setup.bat`, `dgconvert.sh` / `dgconvert.bat`) and `package.sh` (the package folder, default build/pkg; no game data) |
| `t` | the command entry point: `./t <name>` runs `tools/<name>.py` |

Not in git (regenerate or supply): `rom/` (game files), `analysis/` (Ghidra output), `build/`, `gfx/`,
`validate/shots/`, `third_party/` (Watcom libs, 1.13b/1.15m files).

## How it works

1. `./t le` reads the DOS/4GW LE executable. `./t le2elf` writes `build/JA.elf` for Ghidra.
2. `./t ghidra` builds a headless Ghidra project with Watcom register calls, the types from `defs/` and the
   names from `labels.csv`. It writes pseudocode to `analysis/decomp/`.
3. `./t emu` runs single original functions in Unicorn. The diff tests in `validate/diff/` compare them with the
   Python copies in `tools/` and with the Rust port.
4. `./t jactl` reads and drives the running original in DOSBox-X (live memory, save states, clicks). Gate and live
   tests compare whole play sessions of the original and the port.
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
./t check              # all automated checks; run before a commit
```

Read first: [CONTRIBUTING.md](CONTRIBUTING.md) and [REVERSE.md](REVERSE.md) (binary layout, memory map, findings).

## Starting the port

![Setup tab VIEW: Face marks, Hit chance, Enemy row, Item ping](docs/shots/mods/setup_tabs.png)

*The setup screen, tab VIEW. Each option has one row on one of 6 tabs: SETUP (window, mouse, sound, films), CONTROLS (keys and
clicks), VIEW (what the tactical view draws), INFO (cards, boxes and numbers off the map), RULES (fixes and results of
play, mostly 1.15m switches) and CAMPAIGN (the level of a new game, merc traits, Deadly Games). A click on a tab, Tab / Shift+Tab or PgDn / PgUp change the tab. The
tab and the row under the pointer light up. A row with the └ mark depends on the row above it and is dim while that row
is off. A tab with more than one page shows a SHEET plate left of PULL TO PLAY.*

The program `ja1-port` (crate `port/ja1front`) with no arguments starts the game found next to the program (or in
`JA1_GAME_DIR`): the title films, then the main menu. `ja1-port --setup` opens the setup screen (the settings of ja1.cfg on the office switch box); its lever
opens the main menu.
The music and sound volume (volume keys, H card VOLUME gauges) is kept in ja1.cfg (`music_volume`, `sound_volume`) for the
next start; with no such line the game starts at the 1.13b volume. The game changes only an existing ja1.cfg.

### Games, quick saves and cheats (setup)

The setup plate `[<] GAME: NAME [>]` on tab SETUP picks the **game** (issue #93; port only, not in the original). A game is one folder of
save files. The files in `saves/` itself are the game MAIN; game N lives in `saves/N/`. ja1.cfg names the picked game
(`game = N`; no line = MAIN). The office Save / Restore list, Quick Save and "Continue last day in progress?" work as in 1.13b
inside the picked folder. The `<` and `>` plates step through the games. A click on the name opens the GAMES sheet, with tabs
GAMES, QUICK SAVES and CHEATS.

- **GAMES**: one row per game; a row click picks the game. NEW makes an empty game (type its name: 1 to 8 letters or digits; the
  setup refuses a bad or reserved name and says why). COPY copies the picked game under a new name. DELETE asks `Delete?` and moves the game to `TRASH`.
- **QUICK SAVES**: row 1 is QUICK SAVE, then the kept sets, newest first. A kept set holds QUICK.SAV, QUICK.STS, DAY.SAV,
  OFFICE.SAV and their side files, in `<game>/KEPT/`. Click a row to frame it; the buttons act on the framed row: KEEP, USE (puts the
  set back in place of the game's day files), COPY, DELETE. The port also keeps an AUTO set before each step that writes over or deletes
  QUICK.SAV: a Quick Save, USE, the start of a day or of a new game, a declined Continue, Exit to DOS. The newest 5 AUTO sets of a
  Quick Save or of USE stay; the other AUTO sets stay until you delete them. A game that another port holds open (`GAME.LCK`) cannot
  USE or DELETE.
- **CHEATS**: each button changes QUICK.SAV of the picked game at once. ADD adds money (slider: 5000, 10000, 25000, 50000). HEAL ALL
  heals every merc who lives. MEDKITS puts a medical kit in pocket 7 of every merc who lives (a full pocket is skipped). BEST ARMOR gives
  each merc who lives the best helmet and body armour at condition 100. AIM adds to marksmanship (slider: 5, 10, 20, 30; at most 100).
  REVIVE is always grey: a quick save is a fight, and a merc who died has no body to give back. Before the first cheat the port keeps the old
  QUICK.SAV as a set named `CHEAT hh:mm`; UNDO goes back to it. A cheat that would change any other byte writes no file. A button is grey when
  there is nothing to do, when there is no QUICK.SAV or when another port holds the game.

## Setup tabs and defaults

Every mod is off by default, except **Quick keys**, **Help card** and **Item voice** (on). Hand is Now (as 1.13b) and Quiet pickup is off.

| Tab | Rows |
| --- | --- |
| SETUP | window and sound options, GAME plate |
| CONTROLS | Quick keys, Arrow keys, Turn warning, Hand, Quiet pickup |
| VIEW | UI revamp (with Scale), Menu bar, Enemy row, Face marks, Hit chance, Item ping, Event log, Noises |
| INFO | Help card, A.I.M. grid, Stat costs, Stat bars, Item stats, Short text, Item voice, Task chance |
| RULES | Fixes (with Old bandages), OverEnth fix, Enemy armor, Map armor, Steady aim, Quiet hits, Gas mask, Rating 100+, Cover |
| CAMPAIGN | New Game+, New traits (with Joke traits), Traits, DG mercs, DG voices, DG faces |

Some rows have no setup row: the H card MODS page changes them in play (Face, Rsv AP, Unseen enemy, Last seen, Sector intel, Edge scroll, Middle, Pan).

## Game version

The port plays version 1.13b. You need only the GOG game (1.13). The official 1.13b patch of Sir-tech changes 208 bytes
of game data (`DAT/XRA.DAT`, `DAT/QUESTS.DAT`; its `JA.EXE` changes only the version text). The port puts these bytes
in as it reads a GOG 1.13 file, so a plain GOG folder plays the same game as a patched one. The 1.13b patch files
(`JA113B.ZIP`) are optional: copied over the GOG files, they give the same game. At each start the port checks
`JA.EXE`, `DAT/XRA.DAT` and `DAT/QUESTS.DAT` (SHA-256). Any other `JA.EXE` stops the start with a box that names the
file: the port reads its tables from `JA.EXE`. The save folder `saves/` beside the program is made at each start; if it
cannot be made, the start stops with a box that names it.

## Fan fixes

The port has a `fixes` setting (ja1.cfg `fixes = off | 1.15m | all`, setup row "Fixes", `JA1_FIXES`; off by
default; an old `fan_fixes = on` line reads as `1.15m`). `off` is the game as Sir-tech made it (1.13b). `1.15m` turns
on bug fixes of the unofficial 1.15m patch. `all` adds our own port fixes for the bugs of issue #2 that 1.15m leaves
(issue #71). The fix code is our own code: we wrote it from the 1.15m
changelog and checked each fix against the 1.15m exe. **DarzaR**, the author of the unofficial 1.15 patch, found
and documented the bugs; the 1.15m release fixes bugs that **MitchShudlem** found. Forum thread:
https://www.gog.com/forum/jagged_alliance_series/ja1_unofficial_115_patch. No 1.15m file ships with the port.
One fix (F70, sneak practice once per step) has no changelog line: we found it in the 1.15m exe bytes.
Not included: 1.15m drops ordinary items in a leaving merc's last two inventory places; the port keeps the 1.13b
rule (they go to the team store).
Details: [THIRD_PARTY.md](THIRD_PARTY.md), issue #70.

## Port fixes

Level `all` adds our own fixes P01..P27 for bugs that this project found in 1.13b (issue #2) and that 1.15m leaves:
for example a key ring that damaged the hand item, a crash on the save name line, an empty inventory pool that could
crash the game, voices and battle sounds that stopped too early, and an enemies' turn that could freeze. Each fix is checked against the original game
with the same fix as a small patch. One line per fix: [THIRD_PARTY.md](THIRD_PARTY.md) "Port fixes", issue #71.

## Quick keys

Setup row "Quick keys" (ja1.cfg `qol_keys = on | off`, `JA1_QOL_KEYS`; **on** by default) adds keys that 1.13b does
not have (Insert #14169). It changes input only, no game rules:

- Key I closes the inventory screen (as Escape).
- Escape or M closes the guard screen that key M or the map button opened.
- A middle click on a portrait selects the merc and centres the view on them, also when they are on the screen.
  Row "Face" (under Quick keys; no setup row, only on the H card MODS page; ja1.cfg `middle_click = select | center`, `JA1_MIDDLE_CLICK`; **select** by default): `center` centres the view only, and the selected merc stays.
- The face on the inventory screen blinks (its own random numbers, so the game's numbers stay the same).
- The mouse wheel scrolls lists (Insert #14709 part 3): one notch = one click on the arrow of the assignment
  screen's inventory pool and of the A.I.M. grid pages; on the setup screen and the H card it moves the row mark,
  and Shift + wheel shows the next or the previous page. No wheel in the tactical view or on the island map.

## Turn warning, Hand and Quiet pickup (mods)

**Turn warning** (`turn_warn = off | on`, setup tab CONTROLS, row "Turn warning", `JA1_TURN_WARN`; off by default; issue #92). In a
turn-based fight, the first end-turn order (key D or DONE) while a merc has the AP for a step or a shot does not end the turn: it
shows `N MERCS CAN STILL ACT`. A second order ends the turn. Row "Rsv AP" (`turn_warn_reserve = keep | spend`, `JA1_TURN_WARN_RESERVE`;
KEEP by default; H card MODS page only): KEEP counts a merc only when his AP above his reserve (the red AP number on his face) pays a step
or a shot; USE counts all his AP. Off = 1.13b.

**Hand** (`item_hand = 1.13b | slow | off`, row "Hand" with the values Now, Wait and Off, `JA1_ITEM_HAND`; **Now** = 1.13b by default).
It sets when the pick-up hand shows over an item on the ground in walk mode. NOW: as in 1.13b. WAIT: the hand shows after half a
second (500 ms of game time) on the same tile. OFF: the hand never shows. With every value, Ctrl still gives the hand at once.

**Quiet pickup** (`quiet_pickup = off | on`, row "Quiet pickup", `JA1_QUIET_PICKUP`; off by default). A pick-up from the ground opens the inventory
screen without the item's voice and without the item box. A picture item (letter, photo, map piece) still shows its picture. Off = 1.13b.

## Extras (1.15m switches)

The setup tab RULES holds rule changes of the 1.15m fan patch that change the game more than a bug fix does. In
1.15m they are command-line switches; in the port each one has its own ja1.cfg key and setup row, and all start off.
They do not depend on the `fixes` setting. Like the fixes, the code is our own code, checked against the 1.15m exe
(issue #70, kind `extra`; idea and analysis by **DarzaR**; the setup row New Game+ names DarzaR in its help line).

| Row | ja1.cfg | 1.15m switch | What it does |
|---|---|---|---|
| Enemy armor | `gear = on` | GEAR | Enemies placed on the map at the sector start get the helmet and vest that their armor level allows. In 1.13b almost all of them got none. The game gets much harder. |
| Map armor | `inv = on` | INV | Those enemies keep the helmet and vest of the map file instead of a random roll. Use it with Enemy armor. |
| Steady aim | `aim = on` | AIM | The hit chance penalty for a moving target uses the AP the target had when it entered the sector, so saved AP no longer make it jump. A shot at an enemy that the shooter does not see himself gets 23 points less. |
| Quiet hits | `impact = on` | IMPACT | A bullet that hits makes no noise at the hit tile, so the soldier who is hit does not first hear it as a nearby noise. Fewer interrupts. |
| Gas mask | `air = on` | AIR | A gas mask in good condition (10 or more, 20 for the strong gas) also cuts mustard gas damage by its condition, and the mask wears out. |
| Old bandages | `healthy = on` | HEALTHY | Bandages lower a merc's AP and aim again, as in 1.13b: it turns off that one rule of Fixes (it changes nothing with Fixes off). |
| Rating 100+ | `rating = on` | (none) | The overall performance rating can go above 100 % (on the A.I.M. statistics page and at the game end). 1.15 has it always on. |
| Arrow keys | `arrows = on` | (none) | On the assignment screen, with a merc selected: Left / Right pick the merc before / after, Up / Down scroll the inventory pool (as the panel buttons, without their click). 1.15y has it always on. |
| New Game+ | `goahead = on` | (none) | Set Difficulty gets a fourth level GO AHEAD: Hard, 8 enemies in every sector, starting money 7777, a camouflage kit lasts 2 days instead of 3, the enemy may go for your home sector from day 1, the native guide drops two of its tip conditions, and the team ledger names the level GO AHEAD (1.15m). The enemy also sends waves from day 1 and moves out of sector 1 every 4 hours, guards in a sector you do not own fight a little worse in auto-resolved battles, a stepped-on mine blasts harder, two doors in sector 23 get their proper locks, and A.I.M. success points follow the day rating (bad days take points away). The rules belong to the saved game, not to this switch. |
| OverEnth fix | `fixed_perks = on` | (none) | Port mod (Insert #14269, #14271). A relentless merc stays locked on a target only while his gun can fire (rounds left, not jammed, not broken) and while he sees that soldier himself; the lock follows the soldier he shot at, not the square. While the lock holds, his two hand boxes (strip and inventory screen) are dark and refuse any move with his "not done yet" line. A knife locks him only while the target is next to him (1.13b never locks a knife). A nervous merc counts only mercs who can act as company (1.13b also counts dying mercs). Off = 1.13b: a jammed or broken gun keeps the lock, and anybody on the old square holds it. |
| Cover | `cover = on` | (none) | Port mod (#76, Insert #15182). A crouched soldier on or next to brush or a tree on the sight line is seen 15 % less far (40 % with camouflage). |
| New traits | `merc_perks = on` | (none) | Port mod (#76, Insert #14316; numbers provisional, #76 c14451). 21 mercs get a new trait of their own (for example Knife Surgeon, Bastion, Quick Draw, Pacifist, Blast Proof, Pitcher, Lab Rat, Body Slam, Lone Wolf, Lazarus, Big Ears, Competent); Relentless, Nervous Alone and Native get a new rule; a head hit can give any merc a concussion; every trait but Native gets a new name. All rules: [docs/mods/new_traits.md](docs/mods/new_traits.md). Off = 1.13b. Row **Traits** (`perk_display = show / discover / off`) picks how the traits show and works with New traits off too (then the 1.13b trait under its strategy guide name). |
| Joke traits | `joke_traits = on` | (none) | Port mod, a child of New traits (counts only with New traits on). Reuban's Murderer gets its strong numbers, Needle gets Evil Eye and Smoke gets Prankster. Not for a fair game. Rules: [docs/mods/new_traits.md](docs/mods/new_traits.md). |

## A.I.M. grid (mod)

![A.I.M. grid with 24 faces, sort and filter](docs/shots/mods/aim_grid.png)

*The A.I.M. grid: 24 faces per page, the filter on CAN HIRE.*

The first mod of the port (issue #42): ja1.cfg `aim_browser = off | on` (setup row "A.I.M. grid",
`JA1_AIM_BROWSER`; off by default). With it on, A.I.M. shows all mercs as 6 x 4 faces per page with a sort and a
filter (ALL / NOT AWAY / CAN HIRE). The list rules and the picture are in port/ja1front/src/aimgrid.rs; the filter
reads the refusal rule `ja1_aim_refusal_rule` (no voice remark). The view state is not saved: saves stay the same.
The merc page has BACK, not EXIT: you leave A.I.M. from the grid only (its EXIT or Escape).

## Hit chance (mod)

![Combat aim step with 23% under the red reticule](docs/shots/mods/hit_chance.png)

*Hit chance: 23 % in yellow under the reticule (trees lower the line of fire).*

The second mod (issue #74): ja1.cfg `aim_chance = off | on` (setup row "Hit chance", `JA1_AIM_CHANCE`; off by
default). With it on, the combat aim step shows the chance of the shot under the red reticule: Chance to hit x Line
of fire, white for a clear path, yellow when trees or a window lower it, red `--` when a wall blocks it. Soldiers that
you cannot see count as empty squares. A knife (issue #78) shows the chance of the blow at the soldier on the tile in
white: 99 when the target does not see the attacker or has less than 15 health, else the game's melee chance; no label
when no seen soldier stands there. A thrown item shows the chance that it lands on the square (white; red `--` with
the 1.15m fixes when the square is too far to reach). 1.13b has no punch (the empty hand picks up) and no rocket
weapon, so they show nothing. The preview `ja1_aim_preview` (port/ja1logic/src/aim.rs) uses its own random
function and puts back every byte it changes, so saves and replays stay the same.

## Wound costs (mod, setup row "Stat costs", was "Stat tips")

| Stat card | Inventory |
| --- | --- |
| ![Stat card with AP/TURN, HEAD HIT, WOUNDS and BREATH rows](docs/shots/mods/stat_tips_card.png) | ![Inventory stat box with a red wisdom value](docs/shots/mods/stat_tips_inventory.png) |
| *The card: AP per turn, the red row of a critical hit to the head, and the AP and hit chance that wounds and low breath cost.* | *The inventory: wisdom lost today to that hit shows red.* |

The third mod (issue #73): ja1.cfg `stat_tips = off | on` (setup tab INFO, row "Stat costs", `JA1_STAT_TIPS`; off
by default). With it on, a held click on a merc's bars grows the stat card by the rows AP/TURN (AP per turn of max
AP), WOUNDS and BREATH (the AP and the hit chance that wounds and low breath cost, for example `AP-2 HIT-14%`: the
merc hits 14 % less often than when fit, a share of the chance, not points), and a red row for a stat lost today to a
critical hit. The inventory stat box shows the same rows under the pointer. Quick Save writes QUICK.STS beside
QUICK.SAV for the start-of-day stats; the save files themselves stay the same. The setup screen has two pages:
Setup (port options) and Mods; the plate left of PULL TO PLAY or PgDn / PgUp flips them.

## Progress view (mod, setup row "Stat bars")

| Progress view | Hover tip |
| --- | --- |
| ![Inventory stat box with a gold bar per stat](docs/shots/mods/stat_progress_view.png) | ![Larry's red bars and the tip AGI: -1/100 LOSING](docs/shots/mods/stat_progress_larry.png) |
| *Grunty: a gold bar per stat shows the practice toward the next point.* | *Larry: red bars show what is left before he loses a point; the tip gives the number.* |

The fourth stat mod (issue #95): ja1.cfg `stat_progress = off | on` (setup tab INFO, row "Stat bars",
`JA1_STAT_PROGRESS`; off by default). With it on, a left click on the inventory stat box (no item on the pointer) shows
a bar per stat in place of the numbers; another click shows the numbers again. Gold = practice toward the next point
(level: toward the next level); red (Larry, Moses, Pops) = what is left before a point is lost; an empty bar = this
merc does not learn by practice. With Wound costs on too, the stat box tip in the view starts with the hovered stat's
number (`85/100`, or `30/100 LOSING`) and how the stat grows. No save data; off = 1.13b.

## Menu bar (mod)

| Strip | MENU list |
| --- | --- |
| ![Top strip with DONE, INV and MENU](docs/shots/mods/menu_bar_strip.png) | ![The MENU list open under MENU, MAP lit](docs/shots/mods/menu_bar_list.png) |
| *The top strip keeps DONE and INV; MENU takes the place of ABORT; the well between them holds the enemy busts.* | *MENU opens a list: MAP, TRAV, OPT, HELP, MODS and, after a gap, ABORT.* |

Issue #97: ja1.cfg `menu_bar = off | on` (setup tab VIEW, row "Menu bar", `JA1_MENU_BAR`; off by default). With
it on, the top strip of the tactical screen shows three buttons: DONE, INV and MENU. A click on MENU opens a list under
it. A click on an item does what its 1.13b button does; HELP and MODS open the help card (MODS on its MODS page). A
click outside the list, a right click, Escape or a second click on MENU closes the list, and that click does nothing
else. The game stands still while the list shows. The keys M, T, F10, H and A also pick their item while the list
shows. TRAV is grey when the 1.13b TRAV button greys or does not react; HELP and MODS are grey with the help card off.
Between INV and MENU the strip has a recessed well, and INV has the same shadow on its right side as MENU.
With Enemy row on too, the row of enemy busts moves from the map corner into that well. The well holds at most 9
busts (enemies in sight first; Enter still steps through all of them). There a click on a bust moves the view to that enemy (or to where your mercs last saw it), and half a second on a bust shows
its card under the strip. No save data; off = 1.13b.

## UI revamp (mod, experimental, in progress)

UI revamp is experimental: the work is not finished, and parts of the screens change from release to release. It is off by default.

Issue #98: ja1.cfg `ui_revamp = off | on` (setup tab VIEW, row "UI revamp", `JA1_UI_REVAMP`; off by default) and
`ui_scale = auto | 2..8` (setup row "Scale" under it, `JA1_UI_SCALE`). With it on and a window of at least 1280 x 720, the
tactical screen fills the window at a whole scale: the top strip in the middle at the top, the 8 merc faces in one row
at the bottom, the hand item box in the left corner, and a much bigger map view round them. Past a sector edge the map
shows the next sector's ground under a black checker; a click there does nothing. A click anywhere else on the map
reaches the game at its tile, and the tile cursor shows there. The mouse wheel over the map moves it one step up or
down (Shift + wheel: left or right); Ctrl + wheel changes the scale. Row "Edge scroll" (`edge_scroll`, on by
default; H card MODS page only) turns the mouse-edge scroll off. Row "Middle" (`middle_button = drag | autoscroll`): hold the
middle button on the map and the map follows the mouse (Drag) or moves toward it (Auto). Other screens (office, A.I.M.,
island map, guard screen ...) show at the largest whole scale in the middle of the window, with strip stone round them.
The game's own view is the whole map part you see (clamped in the sector): a merc on it counts as on the screen, and
an arrow at a sector edge moves the map on into the edge band. When the view jumps (a new sector, a load, a merc
select), it moves on into the band if a merc would stand under the top strip or the slot row: after a sector entry
the whole squad shows above the slot row. Saves stay 1.13b saves (a 14 x 12 tile view round the
centre), so they load with the switch off. Row "Pan" (`view_scroll = tile | smooth`; H card MODS page only): Smooth lets the map
glide to each step (the game still moves in whole steps).

| Action bar | Minimap and log | Cards on the big view |
| --- | --- | --- |
| ![The ACT bar open over the slot row: CROUCH to LOOK, CAMO grey](docs/shots/mods/ui_revamp_act.png) | ![The minimap under MAP and the log window under LOG](docs/shots/mods/ui_revamp_map_log.png) | ![Mark card above a slot, enemy card under the strip, help card in the middle, hold hint](docs/shots/mods/ui_revamp_cards.png) |
| *960 x 540: the ACT tab open; CAMO is grey because Grunty carries no camouflage kit.* | *640 x 360: MAP opens the minimap, LOG opens the log window (with Event log on).* | *640 x 360: the cards of the other mods open on the big view, not in the old 320 x 200 frame.* |

Three tabs open and close parts of the big view; ja1.cfg keeps which tabs are open. **ACT** (left, over the slot
row) opens the action bar: CROUCH / STAND, SNEAK, SWAP, DRINK, CAMO, MAX AIM, RSV PTS, NEXT, ENEMY and LOOK. Each
button does what its 1.13b key or click does, at the same AP cost; a grey button cannot act now (for example DRINK
with no canteen in the merc's hands or pack). **MAP** (top right) opens a minimap of the sector at 1 pixel per tile
with your mercs, the enemies they see and a frame round the shown part; a click on it moves the view there. **LOG**
shows with Event log on and opens the log window under the minimap. The cards of the other mods (mark card, enemy
card, hold hint, help card, enemy row) open on the big view at their own places.

Rows of UI revamp (children of the switch; all off by default except Edge scroll):

- **Minimap** (`mini_map = off | on`, `JA1_MINI_MAP`): shows the minimap at the top right of the big view. The MAP tab switches it. No setup row.
- **Action bar** (`act_bar = off | on`, `JA1_ACT_BAR`): shows the action bar above the merc faces. The ACT tab switches it. No setup row.
- **Sector intel** (`sector_intel = off | on`, `JA1_SECTOR_INTEL`; H card MODS page only): the guard screen (key M), in its SECTOR mode, shows how many enemies hold a sector next to a sector you own: NONE (0), FEW (1 - 2), SOME (3 - 5) or MANY (6 - 8). Every other sector shows UNKNOWN. The screen never shows the exact count.

## Seen marks (mod, setup row "Face marks", was "Merc marks")

![Merc portraits with a red eye on seven mercs and an amber eye on Hector](docs/shots/mods/spotted_eye.png)

*Left: an enemy sees seven mercs (red eye); IT stands far away (no mark). Right: Hector walked away and the turn
ended: the enemies saw him before (amber eye).*

Issue #79: ja1.cfg `spotted_eye = off | on` (setup tab VIEW, row "Face marks", `JA1_SPOTTED_EYE`; off by
default). Each merc portrait in the tactical panel gets a small mark in its top-right corner for what the enemies know
of that merc: a **red eye** = an enemy sees the merc now, an **amber eye** = enemies saw the merc before and know the
last place, a **grey ear** = enemies only heard the merc, no mark = they know nothing. Spotting is per merc, not per
squad. The top-left corner shows the merc's own state (Insert #14203, one mark, highest first): a **full red
drop** = heavy bleeding, an **outlined red drop** = bleeding, **blue waves** = a merc who cannot swim is in deep
water, a **white figure** = a nervous merc has no friend within 5 squares. Each mark sits in a small dark socket in the
colours of the health bar frame. The marks read the same tests as the game rules; they change no game rule and use no
dice. Key **B** moves the marks (portrait corners, a row beside the portrait, only in the card) and **Shift+B** hides them; both
choices go to ja1.cfg (`marks_place`, `marks_shown`). Rest the mouse half a second on a mark: a card opens beside
the portrait with the merc's name and one line per mark (SEEN NOW, BLEEDING HEAVY, LOCKED ON TARGET ...); the mouse off
the mark, a click or a key closes it, and a click on a mark selects the merc as a click on the portrait does. In the
row beside the portrait the marks are display only (the mouse and clicks go to the map): rest the mouse on the portrait to
open the card.
The marks show on the plain tactical screen only: a right click on a portrait (the switch view) hides them. Mark words in
the stat card (key B, place "only in the card") are yellow, apart from the stat rows. Row **Unseen enemy** under Face
marks (`hidden_spotter`, on by default, also on the H card MODS page): ON = an enemy that you do not see can give a
merc the eye too; OFF = only an enemy your mercs see now gives the eye.
With the mod off the panel is the same as in 1.13b.

## Event log (mod, in progress)

![The log window under the map: fight start, turn heads, interrupts and a hit](docs/shots/mods/event_log.png)

*The log window on the base screen: turn heads, INTERRUPT! lines and an enemy shot with its damage.*

Issue #107: ja1.cfg `event_log = off | on` (setup tab VIEW, row "Event log", `JA1_EVENT_LOG`; off by default).
With it on, key **J** shows or hides a log window over the lower part of the map (`log_window` in ja1.cfg). It lists
what happens in a fight: the turn heads, interrupts, kills, each shot with HIT and its damage or MISS, and what the
mercs say. The mouse wheel over the window scrolls back. The window is a hole in the map: a click there does nothing in
the game and the pointer is the arrow; a hold that starts on the map keeps its map point when the mouse goes over the
window. With UI revamp on, the window stands at the right side of the big view. The help card gets a LOG tab after
MODS: SHOW (FIGHT, SHOTS, ROLLS, SPEECH, MESSAGES), LOG WINDOW, and DEBUG with more kinds (WALK, SIGHT, AP, HP,
RANDOM, ITEMS, AI); the choice goes to ja1.cfg (`log_filter`). SPAN sets how far back the window goes: TURN (this
turn and the 2 turns before), SECTOR (from the sector entry, the default), DAY (from the day start) or ALL (ja1.cfg
`log_span`). The game writes every log line to `events.log` in its save folder; the window reads back from that file
when the span reaches past the newest 200 lines. A thin bar at the window's right edge shows which part of the span
is on screen; a click on the bar above or below its light part goes one window up or down. When the view is scrolled
back and new lines come, a yellow `N NEW` line shows at the bottom; a click on it goes to the newest line. MESSAGES puts the text of each message box into the
log. ROLLS (off by default) shows the numbers of each shot under its shot line: the chance to hit and the roll
(1..100, a hit at or below the chance), and the gun's damage times its factor, the body part, armour and the result.
DEBUG + RANDOM lists every random draw of the game. The log only reads the game: no game rule and no dice change
(validate/mods_diff.py). Off = 1.13b.

![The log window with ROLLS on: an enemy shot with its to-hit roll and damage lines](docs/shots/mods/event_log_rolls.png)

## Enemy row (mod)

Issue #83: ja1.cfg `enemy_row = off | on` (setup tab VIEW, row "Enemy row", `JA1_ENEMY_ROW`; off by default). A row of busts at the top
of the map view (in the top strip with Menu bar on), one per enemy that your side saw in this sector and did not see die. A red bust =
the enemy is in sight now; a grey bust = out of sight, with the last health that your side saw. The bust fills from the bottom by the
health level (hp / 15: 0 DYING to 6 EXCELLENT). A click on a bust moves the view to that enemy (or to where your mercs last saw it); half
a second on a bust shows its card. Row "Last seen" (`enemy_marks = off | on`, `JA1_ENEMY_MARKS`; off by default; H card MODS page only; acts only
with Enemy row on) also puts a grey bust on the map where an enemy was last seen. The row only draws what the side knows: no game rule,
no dice and no save data. Off = 1.13b.

## Item ping (mod)

Issue #81: ja1.cfg `item_ping = off | on` (setup tab VIEW, row "Item ping", `JA1_ITEM_PING`; off by default). Key **R** puts a ring on
every tile in the view that holds an item that your mercs saw. The rings stay 2 seconds (longer while R is held). Off = key R does nothing.
It writes no world byte.

## Noises (mod)

ja1.cfg `noise_msgs = 1.13b | view | log` (setup tab VIEW, row "Noises" with the values Box, View and Log, `JA1_NOISE_MSGS`; **Box** = 1.13b by
default). It sets where the line "NAME hears a ... noise" goes. BOX: the 1.13b status box (the game waits). VIEW: a short line in the
INTERRUPT! place for 3 seconds. LOG: no text on the screen. Every value also writes the full line to the event log.

## Help card (mod)

Issue #82: ja1.cfg `help_card = on | off` (setup tab INFO, row "Help card", `JA1_HELP_CARD`; **on** by default). Key **H** in the
tactical view opens a card over the map with the keys and the mouse of the screen. Its pages are KEYS, MOUSE, MERCS and MODS (and LOG with
Event log on). The MODS page holds the live switches of the mods and the volume gauges. A row of a mod shows only while that mod is on. The game
clock stands still while the card shows. Off = no card (1.13b has no help screen).

## Item box mods (Item stats, Short text, Item voice)

Three switches change the item box (the box that an item opens in the inventory screen, at A.I.M. and on the assignment screen). They
change the picture only, no game rule.

- **Item stats** (`item_stats = off | on`, setup tab INFO, row "Item stats", `JA1_ITEM_STATS`; off by default; issue #85). A band of stat rows under the
  item text. A gun shows RANGE, AP/SHOT, DAMAGE, CLIP, NOISE and MODS; a knife DAMAGE, AP/BLOW, NEXT TILE and SILENT; a helmet or body armour
  STOPS, FULL ON, WORN ON, COMP 17 and WEARS; a silencer, a sniper scope and ammo list what they fit. Thrown items, placed items, mines and smoke have
  no band yet. The AP rows show only where the merc is known.
- **Short text** (`short_text = off | on`, row "Short text", `JA1_SHORT_TEXT`; off by default; issue #85). One line from `docs/help/item_lines.tsv` in
  place of the full 1.13b text, in a smaller box. An item with no short line keeps its full text.
- **Item voice** (`item_voice = on | off`, row "Item voice", `JA1_ITEM_VOICE`; **on** by default). On: the item box says the item name (1.13b). Off: the
  box is silent; its text and its waits stay.

## Task chance (mod)

Issue #86: ja1.cfg `action_chance = off | on` (setup tab INFO, row "Task chance", `JA1_ACTION_CHANCE`; off by default). The disarm question shows
`CHANCE n%` (0 to 100). The merge question shows `CHANCE n% FAIL: UP TO -N` (the worst loss; no loss line at 100), and an explosives merge shows the
range of the new condition. The numbers come from the same formulas as the roll. Off = 1.13b.

## Hold actions (retired)

The Hold actions mod went back to the wishlist with the hold menu (Insert #14531 item 5, 2026-11-28): no setup row,
no ja1.cfg key, no help card row. Its code stays for tests only (`JA1_HOLD_ACTIONS=1`).

## Deadly Games mods

Three mods take mercs, voices and faces from **Jagged Alliance: Deadly Games** (Sir-tech, 1995) into the port
(issue #43). You need your own copy of Deadly Games (the GOG version). No Deadly Games file ships with the port: a
converter makes the mod files from your copy, once.

**What you need**

- the port with its Jagged Alliance game folder (the GOG folder with `JA1.gog` and `JA.EXE`);
- Deadly Games from GOG, installed (the folder with `DG.EXE` and `jadg.gog`).

**The main way: the setup converts by itself**

Put the GOG Deadly Games folder in the `game` folder beside the program (or leave it where GOG installed it:
`C:\GOG Games\Jagged Alliance - Deadly Games`, the GOG Galaxy games folder, `~/GOG Games` or the Heroic games
folder). Then open the setup (`setup.sh` / `setup.bat`). When a DG row has no files yet, the setup finds Deadly Games,
converts it into the Jagged Alliance game folder and says `Deadly Games found: 9 mercs, voices and faces added.`
There is no question and no Python. It reads `DG.EXE`, `EDT/` and the CD image `jadg.gog` of Deadly Games, and writes
about 220 files beside `JA.EXE`. It saves the 7 original files that it changes in `DGMOD-BACKUP/` there. The next
start of the setup does not convert again; a newer port converts again by itself. With the mods off, the port plays as
before. Open the tab CAMPAIGN and switch the DG rows on. Each mod is off by default.

**By hand (only the installer, or a converter run of your own)**

The port cannot unpack the GOG installer `setup_jagged_alliance_-_deadly_games_*.exe`. With only the installer,
install Deadly Games with it (or with GOG Galaxy) first, or use the converter script (needs Python 3: Linux the
`python3` package, Windows python.org or the `py` launcher):

- Windows: double-click `dgconvert.bat` beside `ja1-port.exe`.
- Linux: `./dgconvert.sh` beside `ja1-port`.

It searches the same places as the setup. Give another place with `--dg DIR` (and `--ja DIR` for Jagged Alliance). On
Linux, with only the Deadly Games installer in `game/` or `~/Downloads`, it unpacks the installer (with `innoextract`)
into `game/Deadly-Games` first. `--remove` puts the game folder back as it was. If you also play the DOS original from
the same folder, run `--remove` first: nobody tested the DOS original with the mod files.

**The three mods**

| Mod | ja1.cfg key | Setup tab CAMPAIGN row | What you see |
| --- | --- | --- | --- |
| Deadly Games mercs | `dg_mercs = on` | DG mercs | 9 more mercs at A.I.M.: Malice, Mouse, Postie, Nails, Scope, Leon, Dyno, Buzz and Spam, with their Deadly Games faces, stats, voices and first gear set. Hamous stays the Jagged Alliance guide only: he is not at A.I.M. A save that holds one of these mercs gets a side file `.DGM`. |
| Deadly Games voices | `dg_voices = on` | DG voices | The Deadly Games takes of about 730 A.I.M., day and morning lines of the 60 Jagged Alliance mercs, and of 95 combat voices. Each line plays either the old or the Deadly Games take, with its own text, by a pick that changes each day. The game's random numbers, saves and replays stay the same. |
| Deadly Games faces | `dg_faces = on` | DG faces | The 8 faces that Deadly Games painted again (older looks): Gary, Snake, Leech, Hitman, Skitz, Static, It and Vinny. |

| DG mercs | DG voices off / on | DG faces off / on |
| --- | --- | --- |
| ![A.I.M. page of Malice](docs/shots/mods/dg_mercs_malice.png) | ![Hurl's report with the JA1 line](docs/shots/mods/dg_voices_off.png) ![Hurl's report with the Deadly Games line](docs/shots/mods/dg_voices_on.png) | ![Gary with the JA1 face](docs/shots/mods/dg_faces_off.png) ![Gary with the Deadly Games face](docs/shots/mods/dg_faces_on.png) |
| *Malice, one of the 9 Deadly Games mercs, at A.I.M.* | *The same report of Hurl: the JA1 line, then the Deadly Games line on a day that picks it.* | *Gary: the JA1 face, then the older Deadly Games face (stubble).* |

Lines that Deadly Games does not have for its 9 mercs (Brenda and Fallow story remarks, payday, quit, raise and
informer lines) show a short neutral text with no voice.

**Files missing:** when the converted files are not in the game folder, the port keeps the mod off and writes one line
on the console, for example `dg_mercs off: no DAT/DGEYES.DAT in the game folder`. The setup shows the same: a dim
DG row that stays OFF and does not move means the setup found no Deadly Games to convert. Point at the row: its help
names the missing file and what to do. Then open the setup again; the row comes back with the value you set.

**Remove the mods:** switch the rows off, or run `dgconvert.bat --remove` / `./dgconvert.sh --remove`. That deletes
the converted files and puts the originals back from `DGMOD-BACKUP/`. Load a save with a Deadly Games merc only while
`dg_mercs` is on: with it off the port refuses that save.

Developer notes: `./t dgconvert --check` builds the files from `third_party/deadly_games` and tests every rule and the
player route; the record layouts and mapping rules are in the `tools/dgconvert.py` docstring.

## Issues

- https://github.com/onehalf/ja1-port/issues

## Legal

This is an independent reverse engineering project for research, preservation and compatibility. Jagged Alliance
and its assets belong to their owners. The repo holds no game files, no game art and no output derived from the
binary (`analysis/` stays local). You need a legal copy of the game to use any of it.
