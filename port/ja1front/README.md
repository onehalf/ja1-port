# ja1front (program: ja1-port)

The front end of the port: window, screens, input, sound, music and the file reads from the CD image. The crate is
`ja1front`; the program it builds is `ja1-port`. This page is for developers: build, command-line modes, C
interface and source layout. It links the game logic, [`port/ja1logic`](../ja1logic/README.md), as a path
dependency.

How to port: see "How the port was written" in [CONTRIBUTING.md](../../CONTRIBUTING.md#how-the-port-was-written).

## Build and run

    cargo build --release && cargo test
    ./target/release/ja1-port ../../rom/JA1.gog ../../build/game113b/JA.EXE --menu [SAVE_DIR]   # the game

- `--menu` opens the window at the main menu ([world_load.md](../../docs/spec/world_load.md) section 12). Day saves
  go to SAVE_DIR (or `JA1_SAVE_DIR`).
- `build/game113b/` comes from `validate/patch113b.sh` (`./t check` runs it).
- The window needs the `gui` feature (default; SDL2 development files). `--no-default-features` builds without
  SDL; then the modes without a window still work.
- Read at run time: the CD image `rom/JA1.gog` (own ISO 9660 reader, `src/iso.rs`) and the game folder
  (`build/game113b`, then the CD; `iso::game_file`). Nothing from `rom/` is copied into the repo.

## Command-line modes

`ja1-port` with a bad argument prints the usage list. The two paths `<JA1.gog> <JA.EXE>` come first. Without them
(no arguments, or the first argument starts with `--`) the program finds the game folder itself
([docs/PLAYER.md](../../docs/PLAYER.md)).

Modes with a window:

| Mode | What it does |
|---|---|
| (no arguments) | the game: finds the game folder, opens the setup screen (unless "Setup first" is off), then the title films and the main menu |
| `--setup` | the setup screen (play settings in `ja1.cfg`), then the game |
| `--menu [SAVE_DIR]` | the window at the main menu |
| `--play SAVE [SEED] [--png OUT]` | the window from a day save; no SEED = the clock, as the original |
| `[sector 1..60] [--png OUT]` | the first viewer: one sector's static scene |

Modes without a window (tests):

| Mode | What it does |
|---|---|
| `--script SAVE\|menu SEED SCRIPT OUT` | runs a play script (world_load.md section 8) |
| `--serve SAVE\|menu SEED LOG OUT` | the same, script lines from stdin ([docs/serve.md](../../docs/serve.md)) |
| `--world SAVE OUT` | the world image of a day save |
| `--enter SAVE SEED OUT` | sector entry, then the world image |
| `--walk SAVE SEED SLOT TILE TICKS OUT` | one walk (diff tests) |
| `--save-copy SAVE OUT` | a save round trip (diff tests) |
| `--new-game D Q OUT` | a new-game day save (world_load.md section 11; diff tests) |
| `--sab ARCHIVE MEMBER`, `--credits`, `--title`, `--film-cue CASES`, `--effect-slot CASES`, `--face-anim CASES` | test logs for single diff tests; not in the usage list |
| `--dgconvert install JA_DIR DG_DIR`, `--dgconvert remove JA_DIR` | the Deadly Games converter that the setup screen runs; must be the first argument, no game paths |

### The first viewer (`[sector]`)

Arrows scroll one tile (clamped to the map). PageUp / PageDown = previous / next sector (1..60). Escape quits.

### `--world`

    ./target/release/ja1-port ../../rom/JA1.gog ../../rom/JA.EXE --world SAVE OUT

writes the world built from JA.EXE, JAGGED.DAT and the day save SAVE ([world_load.md](../../docs/spec/world_load.md)
sections 1-3, no sector entry) to OUT as the section 6 world image (94,042 bytes) and exits 0. Loader: `src/world.rs`.

### `--enter`

    ./target/release/ja1-port ../../rom/JA1.gog ../../rom/JA.EXE --enter SAVE SEED OUT

enters the save's sector (world_load.md section 4: map from TERRAIN.DAT, `ja1_enter_sector` of `port/ja1logic`
with the front end as host, one draw of the view), writes the world image to OUT and prints `seed S draws D` (end
seed, count of random numbers drawn). SEED = start seed (decimal u32). Works without the `gui` feature.

### `--play`

    ./target/release/ja1-port ../../rom/JA1.gog ../../rom/JA.EXE --play SAVE [SEED] [--png OUT]

enters the sector the same way (no SEED = the clock) and plays the game in the window from there
([keys.md](../../docs/keys.md)), or writes the screen to OUT. The first view is the world's view_x / view_y.

### The host at sector entry

The host (`src/host.rs`, world_load.md section 7) answers these ops:

- 86 open_patch, 87 read, 88 close, 96 seek: from the CD image.
- 92 open_tmp: the kept sector file of that sector, else -1.
- 89 / 93 / 94 / 95 / 198 / 315 = 0.
- Any other op (and 47 div_zero) stops with an error that names the op.

A sector with a saved sector file (sectors row byte 0xA9 != 0) is refused when no such file is kept.
`host_ops` = 0. Random numbers: section 5 (Watcom rand).

## C interface (`libja1front.so`)

    int32_t ja1f_render_view(const char *iso_path, const char *exe_path, int32_t sector,
                             int32_t c0, int32_t r0, int32_t cols, int32_t rows, uint8_t *out);
    int32_t ja1f_palette(const char *iso_path, int32_t tileset, uint8_t *out768);  /* 8-bit RGB */
    int32_t ja1f_tileset(const char *iso_path, int32_t sector);                    /* 0..9 */
    int32_t ja1f_island_map(const char *iso, const char *exe, const uint8_t *sectors /*60x9*/,
                            const int8_t *marks /*60*/, uint8_t *screen /*320x200*/, uint8_t *palette /*768, 6-bit*/);
    int32_t ja1f_map_sector(int32_t x, int32_t y);          /* sector under the mouse, -1 when y >= 141 */
    int32_t ja1f_map_frame(const char *iso, const char *exe, int32_t sector /*0..59*/, int32_t colour,
                           uint8_t *screen /*320x200, in/out*/);   /* 0 = done, < 0 = error */

**`ja1f_render_view`** writes 16*cols x 14*rows palette indexes (row-major) for the view with top-left tile
(c0, r0). Loaded data is cached per CD image, JA.EXE and tileset. Errors:

| Code | Meaning |
|---|---|
| -1 | bad argument |
| -2 | sector not 1..60 |
| -3 | view off the map or wider than the buffer (cols 1..22, rows 1..56) |
| -4 | missing / bad file |
| -5 | internal panic |

**`ja1f_island_map`** draws the island map picture (strategic.md "The island map picture", `src/island.rs`). In
the `--play` window, key M opens the guard screen on this map ([keys.md](../../docs/keys.md#guard-screen)).

The map view (`src/mapui.rs`; strategic.md "Sector click on the island map" and "Mouse over the island map"):

- The mouse frames the sector under it.
- Left or right click = `ja1_map_click` with the map mode.
- Outside the day loop, keys T / P / G = mode 0 / 1 / 2 (mode 0, process warning flag 0 each time the view opens),
  Enter = `ja1_map_start` (0 leaves the view, else the message shows), and M or Escape leaves the view.
- On the day loop's map the tabs pick the mode, Enter starts the day, and key T is the Subtitles switch.
- The message text shows at the bottom (y >= 170, wrapped) until the next click.
- Host op 302 (the guide speaks) plays the voice, shows the face balloon and prints "guide says quote 47" to stderr.
- The world's `accounts` and `sector_order` come from the day save (game state block at 0x50CC, 0xA8 bytes; sector
  order at 0x5436).
- With env `JA1_MAP_PNG=OUT` the picture is written as PNG while the view shows.

## Layout

The crate has about 145 source files, most of them one screen, box or mod each. The files of the first steps:

- `src/iso.rs`: ISO 9660 (primary volume descriptor, directory records, ";1" suffix ignored).
- `src/sprite.rs`: compiled sprite x86 code (mov byte/word/dword [edi+k], imm; add edi, ebx; ret) to pixel lists.
- `src/data.rs`: TERRAIN.DAT, JAGGED.DAT tables, TILES*n*.DAT, TILE*n*.PAL, TILESET*n*.LST, JA.EXE tables.
- `src/render.rs`: the 384 x 854 back buffer and the four drawing steps.
- `src/world.rs`: the library's world from JA.EXE, JAGGED.DAT and a day save; the world image.
- `src/host.rs`: `Ja1World` / `Ja1Host` (repr(C), port_api.md) over a `World`, the random numbers, the host ops.
- `src/looks.rs`, `src/looks/`: the mod `merc_looks` (#41): body shapes and haircuts built from the player's SH.DAT
  (finished pictures: `art/short_body.png`, `art/short_fat_body.png`, `art/short_slim_body.png`, `art/strong_body.png`, `art/tall_slim_body.png`, `art/tall_woman_body.png`), the look
  of each A.I.M. merc and the colour maps; `soldier.rs` draws them.
- `src/enter.rs`: sector entry (map, `ja1_enter_sector`, first draw) and the world view with soldiers.
- `src/island.rs`: the island map picture (cells and markers), sector under the mouse, sector frame.
- `src/mapui.rs`: the map view of the play window (mouse, click, keys, status line).
- `src/lib.rs` + `src/ffi/`: cache and C entry points; `src/play/`: host and tactical loop.
- `src/main.rs`: the command line. `src/app/`: the SDL2 window (`play_*.rs` = the play window and its steps, `modals.rs` = boxes and
  lists, `script.rs` = `--script` and `--serve`).
- `src/config.rs`: the table of all options (ja1.cfg, setup rows, MODS page). `src/setup*.rs`: the setup screen.
- Each other file starts with a comment that says which screen, mod or side file it holds.

Spec gaps are marked `// SPEC GAP:` in the code.

## History

The first steps (to 2026-10-29) were written only from `docs/spec/` (clean room): step 3a drew one sector's static
scene, later steps added the library world, sector entry and play. See
[docs/spec/README.md](../../docs/spec/README.md#history-to-2026-10-29).
