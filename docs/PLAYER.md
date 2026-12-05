# ja1-port: Jagged Alliance (1994) for today's computers

This package plays Jagged Alliance 1.13b (Sir-tech/Madlab, 1994) with its own program in place of the DOS game.
The game files (maps, pictures, voices, music) come from your own copy of the game.

## What you need

- Your own **Jagged Alliance from GOG** (version 1.13). The official 1.13b patch is **not** needed: the program puts
  its changes in by itself. If you have the patch files, you get the same game.
- Linux: the SDL2 library. Debian / Ubuntu: `libsdl2-2.0-0`. Fedora: `SDL2`. Arch: `sdl2`.

## Install

1. Unpack this package into a folder of its own.
2. Leave Jagged Alliance where GOG installed it, or copy the whole GOG game folder (the folder with `JA1.gog` and
   `JA.EXE`) into the `game` folder of this package.
3. The program cannot unpack the GOG installer (`setup_jagged_alliance_*.exe`). Install the game with the GOG
   installer or GOG Galaxy first. On Linux, `innoextract` also unpacks the installer.

The program looks for the game in `game/` (also one or two subfolders down), beside the program, and in the usual
GOG folders (GOG Galaxy, `C:\GOG Games`, `~/GOG Games`, Heroic).

## Start

- `setup.sh` (Linux) or `setup.bat` (Windows) opens the setup: the play settings on the office switch box. Pull the
  big red lever to start the game. Esc closes the setup.
- Start `ja1-port` to play at once with the saved settings.

## Files

- `saves/`: your saved games. With no saved game, the GOG Quickstart save (`QICKSTRT.SAV`) becomes the first save
  slot.
- `ja1.cfg`: your settings (the setup writes it).
- `logs/`: `logs/setup.log` holds the messages of the last setup start. Send it with a bug report.
- `README-dev.md`: the long project page (all settings and mods in detail).
- `NEW_TRAITS.md`: every rule of the setup row "New traits" (new merc traits and the new trait names).

## Mods

All mods are off by default, except Quick keys, Help card and Item voice. `README-dev.md` describes each one. Each line gives the setup tab.

- **Fixes** (RULES): bug fixes of the 1.15m patch (Fixes: 1.15m) and of this port (Fixes: All).
- **Rules** (RULES): Enemy armor, Map armor, Steady aim, Quiet hits, Gas mask, Rating 100+, Old bandages, OverEnth fix, Cover.
- **Campaign** (CAMPAIGN): New Game+ (a fourth level), New traits with Joke traits, Traits (how the traits show). Rules: `NEW_TRAITS.md`.
- **Deadly Games** (CAMPAIGN): DG mercs, DG voices, DG faces.
- **Keys and clicks** (CONTROLS): Quick keys, Arrow keys, Turn warning, Hand, Quiet pickup.
- **Tactical view** (VIEW): UI revamp (experimental), Menu bar, Enemy row, Face marks, Hit chance, Item ping, Event log, Noises.
- **Cards and boxes** (INFO): Help card, A.I.M. grid, Stat costs, Stat bars, Item stats, Short text, Item voice, Task chance.
- **Games, quick saves, cheats** (SETUP, GAME plate): several save folders, kept quick saves and cheats on a quick save.

## Deadly Games (optional)

Three settings (tab CAMPAIGN of the setup) add mercs, voices and faces from **Jagged Alliance: Deadly Games**. You need
your own GOG copy of Deadly Games, installed. Put its folder into `game/`, or leave it where GOG installed it. The
setup finds it and converts it once by itself. With only the Deadly Games installer, see `dgconvert.sh` /
`dgconvert.bat` (needs Python 3).

## If it does not start

- **"No Jagged Alliance game files found."** The program did not find `JA1.gog` and `JA.EXE`. Copy the GOG game
  folder into the `game` folder of this package, then start again.
- **"This JA.EXE is not Jagged Alliance 1.13 or 1.13b."** The program reads its tables from `JA.EXE`. Use the GOG
  version (1.13) or the official 1.13b patch, not another version or an edited file.
- **"Cannot make the save folder."** The program cannot write `saves/` beside itself. Unpack the package into a
  folder where you can write files (not a read-only or system folder), or remove a file named `saves` there.
