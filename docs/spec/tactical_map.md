# Tactical map: data files and how the static scene is drawn

The tactical map is 56 × 56 tiles. A tile is 16 px wide and 14 px tall (top-down view, no isometry), so a whole
map is 896 × 784 px. The play window shows 14 × 12 tiles (224 × 168 px) and always starts on a tile boundary.

## Files

**TERRAIN.DAT**: 60 records of 15681 bytes, one per sector (sector n = record n − 1).
Each record = 3136 tiles × 5 bytes (t0 t1 t2 t3 t4, meaning below), stored **from the last tile to the first**
(the first 5 bytes are tile 3135), then 1 byte: the record's **tileset** (0..9). Tile index = row · 56 + column.
When loading, the game also sets each tile's occupant to "none", its ground item to "none" and a flags byte to 0.

**TILES*n*.DAT** (one per tileset): a sprite bank.
- u32 count N (1327 in every tileset), then N u32 offsets, each relative to the end of the offset table.
- Entries 0..1292 are **compiled sprites**: 32-bit x86 machine code that writes the sprite's opaque pixels.
  A sprite is drawn at (x, y) of a buffer with pitch P by calling it with EDI = buffer + y·P + x and EBX = P.
  The code uses only `mov byte/word/dword [edi + k], imm` (k = column offset), `add edi, ebx` (next row) and `ret`;
  a 5-byte trailer (`nop`, u16 width, u16 height) usually follows the `ret` but is not needed for drawing.
  A port can translate each entry once at load time into a run list (row, column, bytes) by interpreting these three
  instructions (or by executing it in an emulator, which is how the reference renderer checks itself).
  Pixels never written are transparent; there is no transparent colour.
  New art of ours (no retail sprite) may start with `sub edi, ebx` (29 DF, a row up), only before the first pixel: a
  sprite taller than its tile. The original runs it as it is (DrawCompiledSprite 0x52DC8 restores EDI).
- Entries 1293..1326 are **raw 16 × 14 bitmaps** (224 bytes, row-major): shadow masks.
- Groups: 0..156 ground (t0), 157 + t1 objects, 413 + v overlays and roofs (v = t2 or t3), 1293 + k shadows.
  The bank also holds ~450 4 × 3 pixel tiles and UI icons (not used by the map drawing below).

**MISC\\TILE*n*.PAL**: 256 × RGB, 6-bit VGA values (0..63).

**MISC\\TILESET*n*.LST**: 256 bytes, replaces colour remap table 28 (below); a value 255 keeps the table's own byte
(and the overrides below are then not applied to that entry). Fixed overrides applied to each value taken from the
file, in this order, chosen by the ENTRY NUMBER i (the position 0..255 in the file), not by the value: if i is 0xA2
or 0xA3 the value becomes 0xA3; tileset 7: if i is 0xB9 the value becomes 0xBD; tileset 9: if i is 0xF9 the value
becomes 0xFA, and if i is 0xB9 it becomes 0xBD; then if i is 0x2E the value becomes 0x2F; then if i is 0xF5, 0xF7 or
0xF9 the value becomes 0xF9 (so tileset 9's entry 0xF9 ends as 0xF9). Remap table 29 gets
[0x27] = 0x2B, [0xF1] = 0xF2, [0x1B] = 0xC6.

**JAGGED.DAT**, after the sector tables, from byte 13424: 34 colour remap tables × 256 bytes, then three class tables:
157 bytes per t0 value, 256 bytes per t1 value (*t1 class*), 155 bytes per t2 value (*t2 class*, missing values = 0).

Two more per-value tables are fixed in the game (not in a file; the port needs them as data):
*ground-visible-by-t1* and *ground-visible-by-t3* (256 bytes each), the *shadow table* (per shadow id: raw bitmap
number, dx, dy as signed bytes) and the *2 × 2 composite table* (per t1 value from 0x27: three overlay numbers for the
tile above-left, above and left). The port reads them from the user's JA.EXE (v1.13) at these file offsets:

| table | JA.EXE file offset | layout |
|---|---|---|
| ground-visible-by-t1 | 0xDABF0 | 256 bytes, by t1 |
| ground-visible-by-t3 | 0xDACF0 | 256 bytes, by t3 |
| 2 × 2 composite | 0xDAE04 | 3 bytes per t1 value, starting at t1 = 0x27: above-left, above, left (overlay numbers) |
| shadow | 0xDCF08 | 3 bytes per shadow id 0..98: raw bitmap number (1293 + it), dx, dy (signed) |

## Where the files are (for a front-end)

The GOG install holds the CD image `JA1.gog` (ISO 9660, volume label JAGGED113; plain 8.3 upper-case names, a ";1"
version suffix may follow) and `JA.EXE`. Paths inside the image: `DAT/TERRAIN.DAT`, `DAT/TILES0.DAT` ..
`DAT/TILES9.DAT`, `DAT/JAGGED.DAT`, `MISC/TILE0.PAL` .. `MISC/TILE9.PAL`, `MISC/TILESET0.LST` ..
`MISC/TILESET9.LST`. JAGGED.DAT's remap tables start at byte 13424 (0x3470); the t0 class table follows the 34
tables (157 bytes), then the t1 class table (256 bytes), then the t2 class table (155 bytes; values 155..255 = 0).
The overrides of remap table 29 apply after loading, whatever the tileset.

**Palette**: each 6-bit value v of TILE*n*.PAL becomes the 8-bit value min(255, v × 4 + v / 16) (v << 2 | v >> 4).

**Back buffer**: one byte per pixel (a palette index), pitch 384, height 28 + 14 × 57 + 28 = 854 rows, all 0
before a redraw. A sprite pixel at buffer position (x, y) goes to offset y × 384 + x; a pixel whose offset is
outside 0 .. 384 × 854 − 1 is dropped (there is no other clipping: a pixel with x ≥ 384 lands on the next row).
Shadows use the same offsets. The view window is the 16 × cols by 14 × rows block starting at (32, 28).

## Tile bytes

| byte | meaning for drawing |
|---|---|
| t0 | ground sprite number |
| t1 | object (0 = none): sprite 157 + t1; the t1 class decides the layer |
| t2 | overlay (0 = none): sprite 413 + t2 |
| t3 | roof / interior: above 0x50 (except 0x73) = roof sprite 413 + t3; also hides what is under it |
| t4 | shadow: id = t4 & 0x7F, drawn when id < 99; ids below 0x40 cover 2 × 2 tiles |

## Drawing order (static scene)

Positions are relative to the window: tile (c, r) of the window has its top-left corner at (16c, 14r). "Window
tiles" means c = 0..13, r = 0..11. For another window size cols × rows, 13 means cols − 1, 14 means cols, 11 means
rows − 1 and 12 means rows. Later steps paint over earlier ones. **Roofs** is a game flag: 1 at program start, changed only by the debug key
Alt+Q (cursor.md "Debug keys (level 4)"), kept in the quick save (savegame.md) and loaded back with it. Shadows are
on. With roofs off (flag 0): step 1 draws every ground sprite t0, step 3 draws every tall object (and its ground
item) whatever *ground-visible-by-t3*[t3] is, and step 4 draws no roof sprite.

1. **Ground**, window tiles, row by row:
   - ground sprite t0 if (*ground-visible-by-t1*[t1] ≠ 0 and *ground-visible-by-t3*[t3] ≠ 0) or t3 = 0x73 or
     roofs are off;
   - object 157 + t1 if t1 ≠ 0, t1 class < 6 and t3 ≠ 0x73;
   - overlay 413 + t2 if t2 ≠ 0 and t2 class < 12;
   - the **ground item** of the tile (see "Ground items" below) if t1 < 0x75, at the tile corner;
   - the **path marks** of tile byte 7 (select.md): n = byte 7 >> 4: if n ≠ 0, sprite 644 + n when n < 10, else
     sprite 595; m = byte 7 & 0x0F: if m ≠ 0, sprite 652 + m. (Evidence: DrawGroundPass 0x16B42..0x16BAB, tables
     0xA9658, 0xA9594, 0xA9678 in the sprite pointer table 0xA8C48.)
2. **Shadows** (only while the Control Panel switch Shadows, save byte 21542, is on; off = no pass 2), for rows −1..12 and columns −1..13 (row −1 / column −1 only when the view is not at the map's top /
   left edge; row 12 only when it is on the map): id = t4 & 0x7F; if id < 99:
   - id < 0x40: shadow id at (+2, −2) from the tile corner, then ids id−1, id−2, id−3 at (−16, 0), (0, −14),
     (−16, −14) from that point (each only if its position is not left of / above the back buffer origin);
   - otherwise: shadow id at the tile corner.

   A shadow = raw bitmap (1293 + table bitmap number) placed at its table offset (dx, dy). Per pixel: 0 = leave the
   destination; 0x17 = darken: destination ← table28[destination]; other values v: destination ← table0[v].
   Quirk: if the shadow starts above the buffer top, the rows above are skipped but 14 rows are still drawn, reading
   on into the next bitmap.
3. **Objects and soldiers**, for rows −1..12 and columns −1..14 (only tiles on the map): if the tile's occupant
   byte (t5 & 0x7F) is below 0x30: the soldier of that slot (see "Soldiers" below, whether or not it is drawn),
   then, only for c ≥ 0 and r ≥ 0, if the up-right neighbour tile (map index − 55, plain linear index; nothing when
   it is below 0) has t1 = 0x41 or 0x60, that tile's object 157 + t1 again at (+16, −14) from this tile's corner
   (a wall piece in front of the soldier). A tile without a soldier gets no redraw. Then the object:
   - t1 class ≥ 7 (tall objects, e.g. trees), for c ≥ 0 and r ≥ 0 (window tiles AND column 14 / row 12; not
     column −1 / row −1): if *ground-visible-by-t3*[t3] ≠ 0 or roofs are off, sprite 157 + t1 at the tile corner, or at (−2, −1) for
     t1 > 0x82; then, only when t1 ≥ 0x75, the tile's ground item at (−3, −3) from where the object went (so
     (−3, −3) or (−5, −4) from the tile corner). An item on a tile with t1 ≥ 0x75 and a class below 7 is not drawn;
   - t1 class = 6 (any tile of the range): 2 × 2 composite: sprite 157 + t1 at (+2, −2), then from that point the
     composite table's overlays: "above" at (0, −14), "above-left" at (−16, −14), "left" at (−16, 0) (each skipped when
     its position would be left of or above the back buffer origin).
4. **Overlays and roofs**, window tiles: overlay 413 + t2 if t2 > 0x3F; roof 413 + t3 if t3 > 0x50, t3 ≠ 0x73 and roofs are on
   (evidence: g_roofsOn 0x92DDB tests at 0x16A67, 0x16F39, 0x17160).

**Ground items**: tile byte 6 = g. The tile shows an item when g < 200 and byte 6 of ground item entry g (12 bytes
per entry, 200 entries, the `ground_items` of the world) is above 0 as a signed byte (1 = seen; 0 = not yet seen by
a merc, soldier_update.md "Spotted item"; 0xFF = buried or in combat: hidden). The picture is compiled sprite
s of **DAT/SINV.DAT** (on the CD; same container as TILES*n*.DAT, 118 entries), s = byte 4 of the item type entry
(`item_types`[12 t + 4], t = byte 0 of the ground item entry). Drawn with the tileset's palette, no remap. *Evidence
(2026-10-27): DrawGroundPass 0x16B02..0x16B3A, DrawTileObjects 0x16FA6..0x16FD9; the bank 0xA6C48 is loaded by
LoadOffsetBank("DAT\\SINV.DAT", 0xA6C48, 0x1E98) in LoadTacticalSector? 0x2AD94.*

**Animated tiles** (t3 = 1..9, the front-end's tile animations, soldier_update.md "The front-end's part of the
update pass"): in pass 1, after the path marks of byte 7, a window tile with 1 ≤ t3 ≤ 9 draws tile animation k = t3:
if its count (s8) is above 0, sprite 413 + frames[count] (the animation's frame table, indexed by the count) at the
tile corner; else nothing is drawn and the tile's t3 becomes 0. *Evidence (2026-10-25): DrawGroundPass 0x16BAF..0x16BF4
(tile animations 0x229E24, 11 bytes each: s8 count, +7 frame table).*

**Picture records** (port only, new map content; Insert #16151; tools/newpics.py, ja1front newpics.rs). A game folder
can hold DAT\NEWPICS.DAT: "JAPC", u16 pictures, u16 records; per picture u16 + u16 code lengths, then the tile sprite and
the mini sprite (compiled, the forms of TILES*n*.DAT and `sub edi, ebx` = 29 DF); per record u8 sector (1..60), u16 map
index, u8 base t1, u16 picture. Where pass 3 draws a t1 of class 9 and the tile has a record with that t1 as its base,
the picture is drawn at the tile corner (x, y) in place of sprite 157 + t1, without the (−2, −1) shift. A ground item on
the tile stays at its place. The overview draws the mini in place of mini 826 + t1. When the tile holds another t1 (a blast
changed it) the record does nothing. Game rules, saves and the original game see only the base t1. No file = no change; a
damaged file is an error at load.

**Props** (Insert #16204 part 1) are version 2 of the same file, magic "JAP2"; version 1 files still load. A prop is a
*loop* (its frames run round and round) or a *gate* (a post and 1 or more lane tiles in one direction; frame 0 = closed,
last frame = open). u16 sprites, u16 props, u16 records. Per sprite u16 length + code. Per prop u8 kind (0 loop, 1 gate),
u8 direction (0 N, 1 E, 2 S, 3 W), u8 lane tiles, u8 frames; per frame u16 milliseconds, u8 slices; per slice u16 sprite,
i16 x, i16 y (pixels from the anchor's tile corner), i8 column, i8 row (the **sort tile** from the anchor); then u16 mini
sprites (loop 1; gate: closed post, each closed lane tile, open post). Per record u8 sector, u16 anchor tile, u8 base t1,
u8 open t1 (loop 0), u16 prop, u16 phase in milliseconds (gate 0). The base t1 is the object of the anchor, and of each
lane tile of a closed gate. The load refuses: a pixel more than 64 from its sort tile's corner, a frame of 0 ms, a gate of
one frame, a sort tile or lane tile off the map, two props on one tile, a phase of a whole round or more. A version 1
picture = a loop of one frame with one slice at (0, 0).
Kind 2 = a *turn* (Insert #16222 part 3): one half of a cow. Its direction byte says where the other half is, its third byte
counts the frames of the first loop (the cow stands, the tile holds the base t1); the other frames are the second loop (it
lies, the tile holds the open t1). 2 minis, one per state. The phase counts in both loops. The load refuses a turn without a
frame for a state, and a half without the other half (same sector, t1 pair and phase, opposite direction).
Kind 3 = a *red drum* (Insert #16389): direction 0, third byte 0, one frame of 1 ms with one slice at (0, 0) on the anchor, 1
mini. Its records have open t1 0, phase 0 and the drum object as base t1: 0xEF (tileset 0) or 0xE7 (tileset 1). The load refuses
anything else. It is drawn as a loop of one frame. Its own kind is for the rules: the port makes it explode.

Draw rule (part 2, render.rs, overview.rs). A prop shows while its anchor holds the base t1 (a loop, a closed gate) or the
open t1 (an open gate), class 9 in both cases. The bank sprite is left out on the anchor, and on each lane tile of a closed
gate that holds the base t1. Pass 3 draws the slices in the row order of their sort tiles. A slice on the anchor takes the
place of the anchor's object, so an item on the tile lies over it. Each other slice comes after the soldier, the object
and the item of its sort tile. Slices of tiles outside the range of pass 3 are drawn too, in the same order, and no
pixel leaves the buffer at a side. A roof over the sort tile hides the slice, as it hides a tall object. Pass 4 (high
overlays and roofs) still paints over all slices. The overview draws the minis. 

Draw clock (part 3, newpics.rs `PropClock`). It counts 10 ms in each step of the tile animation timers, so it stands still
when they do (a round lock). It starts at 0 at each sector entry and quick restore. It is in no save and uses no random
number. A loop shows the frame at clock + phase. A gate swings when its post changed since the last draw: opening shows the
frames after the first one, each for its time, then the last frame; closing shows the same frames back. The times of the
first and the last frame are not used. A swing that turns back goes on from the place of the arm. A gate that is drawn for
the first time after an entry, a load or a restore stands at its end. mapgen maps (`newpics.map_file`, Insert #16222 part 1):
cows and saucers are loops from `tools/newtiles/frames.json` (a list of [milliseconds, PNG] per tile). A cow that stands
also grazes (round 16620 ms) and flicks its tail, a lying cow flicks its tail (11680 ms). Both halves have one phase and no
two cows of one pose have the same. Saucer tiles all have phase 0: their lights and the smoke have a round of 3600 ms, the
dome of the landed one (tile N) 7200 ms. No prop art uses the colours 0xA5..0xB2, because the game rotates them. The gate is
drawn for the directions E and S only.

Gate rules (part 4, ja1logic gates.rs; port only, 1.13b has no such gate). The front-end gives the gates of the file to the
rules when it reads the game folder. A gate is known by its record (sector and tiles), so a sandbag that is no gate keeps
every 1.13b rule. Closed: the post and each lane tile hold the base t1. Open: the post holds the open t1 and the lane tiles
hold 0. The state is only in the tiles: the saves keep it, and each written tile gets the move code that a sector start
would give it.
1. Click: a merc (slot 0..7) who uses an empty hand on the post (op 74, the 5 AP of 1.13b) opens or closes the gate at once,
   with the door sound (op 60, 0x18). No random number. A close does nothing while a lane tile holds an object or a soldier
   with health above 0. A dead soldier keeps byte 5 of his tile until his fall ends (animation step 0x1F2, op 82), so his
   health is tested. Items on the ground stay. A lane tile of a closed gate (it holds the base t1) works as the post does;
   an open gate closes by its post only.
   Pointer: in walk mode (cursor mode 1) the X 0xB5 is drawn as the hand 0x94 on each tile where such a click moves the gate,
   and no soldier stands there. Only the picture changes: the cursor value stays 0xB5, so the click steps are as in 1.13b.
2. Bullet (hit test, between step 4 and step 5): on a tile of a closed gate it stops when 2500 ≤ height < 5000 and it is at
   most 2 pixels from the line of the arm and it has flown 30 pixels or more. Else it goes on. No step after 4 runs. The
   line is the pixel row (gate to the east or west) or pixel column (north or south) of the tile centre, as wide as the
   tile. Line of fire uses the same test, so the hit estimate and the enemies see the arm.
3. Blast (after op 336): when a tile of a closed gate changed, or the post of an open one, the gate is destroyed: the post
   gets t1 6, each other tile that still holds the base t1 gets 0.

Red drum rules (Insert #16389 part 2, ja1logic barrels.rs; port only, 1.13b has no red drum). A red drum is a tile with a red
drum record (kind 3) whose t1 is still the drum object of the record. Moves, sight and cover are those of the brown drum.
1. Bullet (hit test, between step 4 and step 5): it stops when height < 3000 and it is at most 5 px from the tile centre in
   x and y. A thrown item in flight keeps the 2 px test of 1.13b.
2. A bullet, pellet or burst round that stops there (Projectile impact step 4) makes the drum wait. It goes off in the first
   frame in which no soldier has a bullet in flight and no burst round waits in a gun.
3. An explosion of kind 2 or 3 makes each red drum wait whose tile it visits (Blast tile). The object block of a drum is 0
   (objects 0x83 and up, except 0xE2 and 0xE3), so a ray does not stop at a drum; a wall stops it. Kinds 4..9 do nothing.
4. The waiting drums go off one by one, 250 ms apart, for one blast the nearest to its centre first: Explode kind 2 with the
   soldier who started it. The tile changes to 6 at that moment. No blast changes the tile of a drum that still waits.
5. While a drum waits: Fire now does not end the attack, no soldier hands over the turn, the enemies do not think, End turn
   does nothing, and a Next turn comes after the last drum.
6. The queue is in no save. A sector start or a load forgets it, and the drum stays whole.
Prefab fuelyard (map gen_free0_fuel) has 3: a pair that chains, and one alone. Game test: `validate/mapgen_port.py --check --reds`.

Gate on a map (part 5, tools). A picture key "gate E3" (newpics.py) = the arm to the east over 3 lane tiles (1..3). The tool
draws the post and the arm in 7 steps of 15 degrees, 80 ms each. The sort tile of an arm pixel is the tile of the ground
point under it. mapgen and prefab make and check a map with the arm up; the written folder holds it closed. Closed =
sandbag piece S (8F on tileset 0, 93 on 1), open post = piece VN (A5, 9F). The lane needs ground of class 1..7, and no roof
or high overlay (t2 > 0x3F) lies where the arm swings. Prefab armgate (row, column) = a fenced yard with the gate as the only
way in; maps gen_free0_gate (row) and gen_free1_gate (column, tileset 1); the game test of both is `validate/mapgen_port.py --check --gate`.

Cow rule (Insert #16222 part 3, ja1logic gates.rs `Cow`; port only). A merc who uses an empty hand on either tile of a cow
(op 74, 5 AP) turns both tiles at once: standing = sandbag piece S (93), lying = piece VN (9F) on tileset 1. No sound, no
random number. Both tiles must hold the same of the two objects: half a cow does not turn, and it stays after a blast. Both
objects have class 9, so moves, cover, shots and blasts do not change. The pointer is the hand as on a gate. A map may start a
cow in either state; saves keep it, because the state is only in the tiles. Game test: `validate/mapgen_port.py --check --cows`.

Not covered yet (drawn by the game but not specified): soldier names and floating numbers (text),
tile flag marks, projectiles, cursors and banners. (Since written: soldier names and numbers in "Soldier texts"
below, cursors and tile marks in cursor.md.)

## Soldiers

Soldier sprites are the raw bitmaps of `DAT/SH.DAT` (an offset bank like TILES*n*.DAT: u32 count = 1456, then the
offsets relative to the end of the offset table). Bitmap number = (facing − 1) × 182 + frame. A frame below 0x43
is 20 × 20 pixels, anchor (9, 12); a frame 0x43..0xB5 is 32 × 28 pixels, anchor (15, 16). Rows are stored top
down, the row length is the width.

Inputs: the soldier record (fields by name from defs/types.toml `soldier`), its **script word** (the animation
script word the soldier's script position points at: the frame it shows), and five game values: **show all**
(a flag: draw soldiers the player does not see), **sight viewer** v (0..255) and the **sight table** seen[v][slot]
(bytes), the **selected merc** slot, and the **shade table** number. Drawing one soldier:

1. If deadAndRemoved = 1 (dead), draw nothing.
2. f = (s8 facing − 1) as an unsigned 16-bit value. frame = script word.
3. If s8 `visible` (+0x9C) ≤ 0 and show all is off, draw nothing.
4. If slot ≥ 0x28 and v < 0x40 and seen[v][slot] ≠ 1, draw nothing.
5. If frameOverride ≠ 0, frame = frameOverride.
6. If frame ≥ 0x43: if frame ≥ 0xB6 draw nothing, else size 32 × 28, anchor (15, 16); otherwise size 20 × 20,
   anchor (9, 12). Write the anchor to drawAnchorX / drawAnchorY (the record keeps it).
7. x = s16 x2 − anchor x − view x + 32; y = s16 y2 − anchor y − view y + 28 (view x, view y = the view's top-left
   pixel on the map, 16 × c0 and 14 × r0). Plain 32-bit integer arithmetic from here on: x and y do not wrap
   at 16 bits.
8. code = anim[animIdx] (u16, the current animation code). If code is 1..3, 0xD or 0x2B and frame > 0x30:
   x + 1, y + 4.
9. If x < 32 − width, x > 16 × cols + 32, y < 28 − height or y > 14 × rows + 28: draw nothing.
10. Colour table k: 0x1B if shaded ≠ 0; else colour + 8 (8-bit) if slot < 8 and slot = selected merc; else colour.
11. If frame is 0x48 or 0x50: frame = frame + frameAdd (16 bits).
12. Draw bitmap f × 182 + frame at (x, y), width × height pixels: 0x18 = leave the destination; 0x1C = darken:
    destination ← shade table[destination]; other values v: destination ← table k [v] (k as a signed byte). Both
    table numbers name the remap tables 0..33 exactly as the static scene uses them: table 28 is the tileset's
    table 28 (TILESET*n*.LST overrides applied) and table 29 has its overrides. The shade table is usually 28.
    Same buffer rules as the static scene.

### Merc looks (port-only mod `merc_looks`, not 1.13b)

Off by default (#41, Insert #16906). With the mod on, a soldier with slot < 8 and profile 0..59 has a **look**: a body
shape, a haircut, a skin and a hair colour (`port/ja1front/src/looks/roster.rs`). Every other soldier keeps the steps
above. The look changes steps 10 and 12 only; place, size, anchor and frame number stay.

- Step 12 reads bitmap f × 182 + frame from the merc's look bank. The port builds that bank from SH.DAT. Average is the game
  body. Six shapes (#138) have finished frames in `port/ja1front/art/`: `short_body.png`, `short_fat_body.png` (the short body with
  a round belly), `short_slim_body.png` (the short body, slim, with a soft chest: Beth and Sparky), `strong_body.png` (wide shoulders),
  `tall_slim_body.png` and `tall_woman_body.png` (tall slim with a soft chest: Vicki and Fox): 161 of the 182 frames (157 in NE, SE, SW, NW), the rest are the game's (swimmers, 54).
- A short fat, short slim, strong or tall slim bitmap has an edge of 4 pixels on each side, for body pixels outside the bitmap of the game (a tall head
  is up to 2 pixels above it). The bitmap of the game stays at its place; the edge draws around it.
- The gun tip of a short body is 1 right and 2 down, of a tall one 1 left and 2 up, so the light and the start of the trail of the
  mods gun_roles and burst move with it. The path of a bullet does not change.
- Long hair: soft pixels on top of the sprite, placed by quarter pixels on the path of the head, as the hats (`looks/hair.rs`). In
  deep water and on the ground the hair is hard pixels in the bank.
- Colour of a pixel v:
  1. 0x18 and 0x1C: as in step 12.
  2. +0x1AD (`shaded`) ≠ 0: table 0x1B for every v, no look colour.
  3. v is hair (0x01..0x0A) or skin (0x3D..0x4F, 0x57..0x66): the look colour is the final value, no table after it.
  4. Any other v: table k of step 10, with colour 1 in place of 7 and 8 (these two also darken the skin shades).

### Soldier texts

After step 12 (also when the bitmap is missing), with x, y after step 8 and the width w of step 6. Text = panel.md
"Text" into the back buffer, clip width 384, fg 0xFF, shadow 1, mode 300 (cursor.md "Text"):
1. If +0x1D2 = 0: when slot = lit or slot = named (cursor.md "Hover"): label_y = y + 8 when u16 tile (+0x114) is
   below 0x38 (the top tile row), else y − 3; label_x = x + w / 2 (C division). The cursor pass draws the label
   there (cursor.md "Drawing"; the full redraw set label_x = −1 before, so a soldier not drawn shows no label).
2. Else (a **hit number**, shooting.md TakeDamage step 7): hx = x + s16 +0xD8, hy = y + s16 +0xDA; when hy <
   14 × rows + 28, hx > 32 and hy > 28: Text (dmg_text[5 × slot], zero-ended, hx, hy, not centred, font 1). The
   soldier update moves it (soldier_update.md: +0xD8 and +0xDA − 1 every 4 counts of +0x1D2).
3. If slot < 8 and +0x195 ≠ 0: Text (the nickname +0x16E, x + w / 2, y + 0x12, centred, font 0).

Evidence (2026-10-29, asm DrawSoldier? 0x165E8 at 0x168BC..0x16990: lit 0x284F0E, named 0x95E0C, label_x / label_y
0x22A480 / 0x22A482, dmg_text 0x10E290 + 5 × slot (written by TakeDamage 0x392FC with itoa at 0x3951A)).

The back buffer has a margin: the window starts at (32, 28) inside a 384-pixel-wide buffer, so objects of the
border tiles may stick into the window by a few pixels (composites and shadows of column −1 reach 2 px in).
A port with a different buffer must keep that margin or clip the same way.

## Front-end test interface

The front-end library exports one call that draws a view with soldiers from a given game state (the tests feed it
states taken from the original):

```c
typedef struct Ja1fScene {
    const uint8_t  *tilemap;       /* 3136 tiles x 8 bytes (map index = row * 56 + column): t0, t1, t2, t3, t4,
                                      occupant t5 (slot | flag 0x80; 0x40 = none), t6 ground item, t7 marks */
    uint8_t        *soldiers;      /* 48 records x 512 bytes, layout "soldier"; drawAnchorX / drawAnchorY written */
    const uint16_t *script_words;  /* 48: each soldier's script word */
    const uint8_t  *seen;          /* sight table, 64 x 512 bytes: seen[v][slot] at v * 512 + slot */
    uint8_t show_all, viewer, selected, shade;
    const uint8_t  *ground_items;  /* 200 x 12 bytes (the world's ground_items) or NULL = no ground items drawn */
} Ja1fScene;

int32_t ja1f_render_scene(const char *iso_path, const char *exe_path, int32_t tileset, const Ja1fScene *scene,
                          int32_t c0, int32_t r0, int32_t cols, int32_t rows, uint8_t *out);
```

It draws steps 1..4 from `scene->tilemap` (not from TERRAIN.DAT) with tileset `tileset`'s files and tables, the
soldiers included, and writes the window like `ja1f_render_view` (same return codes; −2 = tileset not 0..9).

## Evidence

Soldiers: DrawSoldier 0x165E8 (its text calls: "Soldier texts"), bitmap table 0xA5588 (built by 0x381C0), SH.DAT
loaded by LoadTacticalSector 0x2AD8A; verified by `validate/diff/soldier_diff.py` (the original object pass with
soldiers on vs tools/sectormap.py, fuzzed soldier fields, 5 dumps).

Traced in the original: TacticalRedraw 0x176C8 and its passes 0x169E8, 0x16C48 (returns at once when g_shadowsOn 0x1163BC = 0, 0x16C54), 0x17028/0x16E3C, 0x17098; loaders
0x2A9FC, 0x36EA0/0x52E00, 0x371BC; tables 0x93B4C, 0x93C4C, 0x95E64, 0x93D60. Verified 2026-10-18 by
`validate/diff/tiles_diff.py`: the reference renderer `tools/sectormap.py` equals the original passes (run in
Unicorn on a tactical memory snapshot, soldiers stubbed) byte for byte on 600 random windows covering all 60 sectors
and all 10 tilesets.
