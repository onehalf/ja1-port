# ja1-port: Jagged Alliance (1994) for today's computers

<!-- Copy for ja1-port. Its links to keys.md, README-dev.md, original_bugs.md and ja1.cfg.example work only there. -->

This page is for players. It tells you how to install and start the ja1-port package, what its files are, and
what to do when it does not start.

The package plays Jagged Alliance 1.13b (Sir-tech / Madlab, 1994) with its own program in place of the DOS game.
The game files (maps, pictures, voices, music) come from your own copy of the game.

## What you need

Your own **Jagged Alliance from GOG** (version 1.13).

The official 1.13b patch is **not** needed: the program puts its changes in by itself. If you have the patch
files, you get the same game.

Linux: the release package has SDL2 built in. Only a program that you build yourself without static SDL2 needs
the SDL2 library (Debian / Ubuntu: `libsdl2-2.0-0`. Fedora: `SDL2`. Arch: `sdl2`).

## Install

1. Unpack this package into a folder of its own, where you can write files (not `Program Files`).
2. Give the program your game:
   - **Game installed by GOG in the usual place** (GOG Galaxy, `C:\GOG Games`, `~/GOG Games`, Heroic): nothing to
     do. The program finds it.
   - **Otherwise**: copy the whole GOG game folder (the folder with `JA1.gog` and `JA.EXE`) into the `game` folder
     of this package.
   - **Only the GOG installer** (`setup_jagged_alliance_*.exe`): the program cannot unpack it. Install the game
     with the GOG installer or GOG Galaxy first. On Linux, put the installer into `game/` and run
     `./install-from-gog.sh` (needs `innoextract`).

The program looks for the game in `game/` (also one or two subfolders down), beside the program, and in the usual
GOG folders.

## Start

- **With the setup screen**: start `ja1-port` (Linux) or `ja1-port.exe` (Windows). The setup screen opens first: the
  play settings are on the office switch box. Pull the big red lever to start the game. Esc closes the setup screen.
- **At once**: set the SETUP row "Setup first" to off. Then `ja1-port` starts the game with the saved settings.
  `setup.sh` (Linux) or `setup.bat` (Windows) always opens the setup screen.
- **Fullscreen**: Alt+Enter switches fullscreen on or off while you play. The SETUP row "Fullscreen" sets how the
  game starts.

## Files

| File or folder | What it holds |
| --- | --- |
| `saves/` | Your saved games. With no saved game, the GOG Quickstart save (`QICKSTRT.SAV`) becomes the first save slot. |
| `ja1.cfg` | Your settings. The setup screen writes it. [ja1.cfg.example](../ja1.cfg.example) lists every setting. |
| `ja1.cfg.bak` | A copy of `ja1.cfg`. If `ja1.cfg` is lost, the next start puts the copy back. |
| `GAME.CFG` | In the folder of each game: its RULES and CAMPAIGN settings. |
| `crash.txt` | Beside `ja1.cfg`, only after a crash: the time, the kind of crash and the last log lines. Send it with a bug report. |
| `logs/` | Linux: `logs/setup.log` holds the messages of the last setup start. Send it with a bug report. |
| [keys.md](keys.md) | Every key and click, per screen. |
| [README-dev.md](README-dev.md) | The long project page: all settings and mods in detail. |
| [NEW_TRAITS.md](mods/new_traits.md) | Every rule of the setup row "New traits": the new merc traits and the new trait names. |
| [original_bugs.md](original_bugs.md) | The bugs of the original game that the port keeps, and which fix removes each. |
| [THIRD_PARTY.md](../THIRD_PARTY.md) | Credits and licences, and the list of all fixes. |

## Mods

Every mod is a switch on the setup screen. All mods are off by default, except Quick keys, Help card, Office
save and Item voice. [README-dev.md](README-dev.md) describes each one.

| Group | Setup tab | Mods |
| --- | --- | --- |
| Keys and clicks | CONTROLS | Quick keys, Arrow keys, Turn warning, Restore list, Hand, Quiet pickup, Help card, Office save, Save on quit |
| Tactical view | DISPLAY | Menu bar, Enemy row, Face marks, Hit chance, Item ping, Event log, Noises, Merc looks (each A.I.M. merc has a body, a haircut and colours of his own) |
| Cards and boxes | DISPLAY | A.I.M. grid, Stat costs, Stat bars, Item stats, Short text, Task chance (Item voice is on the MODS page of the H card) |
| Rules | RULES | Fixes (the bug fixes of the 1.15m patch at level 1.15m, plus those of this port at level All), Enemy armor, Map armor, Steady aim, Quiet hits, Gas mask, Rating 100+, Old bandages, OverEnth fix, Cover, Sweep (with Quest items) |
| Campaign | CAMPAIGN | New Game+ (a fourth level), New traits with Joke traits (rules: [NEW_TRAITS.md](mods/new_traits.md)), Traits (how the traits show) |
| Guns & ammo (experimental) | CAMPAIGN | One switch: new guns, bursts (key B), a job for each old gun, attachments, armor piercing and hollow point rounds (Ctrl + click on a stack marks the type that loads next), guns from dead enemies and new pictures. Each campaign hides one of each new gun in the closed crates and cabinets of the island, with ammo. With Deadly Games also the Uzi and Micky, a gun dealer on some mornings, who sells gun kits. |
| Deadly Games | CAMPAIGN | DG mercs, DG voices, DG lines, DG faces |
| More barks | CAMPAIGN | More barks and Barks: extra battle barks. It needs the [voice pack](../README.md#more-barks), a separate download. |
| Games, quick saves, cheats | SETUP, GAME plate | several save folders, kept quick saves and cheats on a quick save |

## Deadly Games (optional)

Four switches on the tab CAMPAIGN add mercs, voices, lines and faces from **Jagged Alliance: Deadly Games**. The Uzi,
the gun dealer and the picture of the Python (Guns & ammo) also need it.

- You need your own GOG copy of Deadly Games, installed.
- Put its folder into `game/`, or leave it where GOG installed it. The setup screen finds it and converts it once
  by itself.
- With only the Deadly Games installer, see `dgconvert.sh` / `dgconvert.bat` (needs Python 3).

## If it does not start

- **"No Jagged Alliance game files found."** The program did not find `JA1.gog` and `JA.EXE`. Copy the GOG game
  folder into the `game` folder of this package, then start again.
- **"This JA.EXE is not Jagged Alliance 1.13 or 1.13b."** The program reads its tables from `JA.EXE`. Use the GOG
  version (1.13) or the official 1.13b patch, not another version or an edited file.
- **"Cannot make the save folder."** The program cannot write `saves/` beside itself. Unpack the package into a
  folder where you can write files (not a read-only or system folder), or remove a file named `saves` there.
