# Fight event log (`JA1_EVENTS=1`)

This page is for developers and for people who write tools that read the port's event log. It gives the format
of each `ev` line and says where the port writes the lines. Players see the same events in the log window of the
mod **Event log** ([README-dev.md](README-dev.md), section "Event log (mod)"). The test programs that this
page names (`week_normal.py`, `week_events.py`, `record_diff.py` and others) are not all in this repository.

## Where the lines go

| Switch | Output |
|---|---|
| `JA1_EVENTS=1` | `ja1front` (script mode and the window) prints one line per fight event on stderr. Each line starts with `ev `. Without the variable the output does not change. |
| `JA1_RECORD_DIR=DIR` | The recorder writes the same lines to `DIR/events.log`, with day copies and `meta.txt` (see "Recorder"). stderr gets the lines only with `JA1_EVENTS=1`. |
| Event log mod (`event_log` in ja1.cfg, `JA1_EVENT_LOG=1`) and no `JA1_RECORD_DIR` | The recorder writes only `events.log`, into the save folder of the game (see "Recorder"). |

## The log only reads the game

The code is in `port/ja1front/src/events.rs`.

- At each host call, each random number and each end of a library call, the log compares the soldier records and
  the sector table with the copy of the last poll.
- It never writes the world and never draws a random number. A script run gives the same world image, stdout
  and other stderr lines with and without the variable.
- Some records come from outside the world: `port/ja1logic/src/trace.rs` keeps each won interrupt contest, because
  a win and its queue pop can both fall between two polls. The same file keeps the numbers of the attacks and, for
  each damage, the attacker. The game never reads these records.

## Recorder (`JA1_RECORD_DIR=DIR`)

The code is in `port/ja1front/src/record.rs`. The recorder only reads the world: a run with it and a run without
it give the same saves, world, stdout and event lines.

With `JA1_RECORD_DIR=DIR` it keeps three things:

- `DIR/events.log`: the event lines.
- `DIR/day<N>.SAV`: a copy of each day start's DAY.SAV (N = game day). An existing copy is never overwritten: the
  new one gets `-2`, `-3`, ...
- `DIR/meta.txt`: `port_commit`, `exe`, `exe_sha256`, `program_start` (unix seconds), then one
  `start <unix seconds> <mode>` line per game start (`new game`, `continue`, `quick continue`, `save FILE`).

With the event log mod on and no `JA1_RECORD_DIR`, it writes only `events.log`:

- The file goes into the save folder of the game: `saves/<GAME>/` (the game MAIN = `saves/`). A script writes it
  only with `JA1_SAVE_DIR`.
- There are no day copies and no `meta.txt`.
- Lines are only appended.
- The file holds every kind of line (the `ev rnd` lines went out on 2026-12-05). Size, measured before that: about 0.2 MB for a quiet day, 0.7 MB for a day with a
  15-turn fight.

Each time the game opens `events.log`, the first line it writes is `ev session T port C mods M extras X portfix P ver V fmt F`:

- T = unix seconds, C = the port commit.
- M = the fan fixes mask (bit n-1 = fix Fnn, `fanfix::mask()`), X = the extras mask (bit n-1 = Xnn, keys in
  `fanfix::EXTRA_KEYS` in `port/ja1logic/src/fanfix.rs`), P = the port fixes mask (`fanfix::port_mask()`). All three
  are in hex.
- V = the version of the port, F = the format number (see "Format number").
- The line goes to the file only, never to stderr. It is not in the log window.

## Format number

`fmt` at the end of `ev session` = `FMT` in record.rs. It goes up at each change that an old reader gets wrong. No `fmt` = 1.

- 2 (2026-12-30): `ev team` and `ev new`; `sector` and `hash` on `ev load`; `hash` on `ev save`; `ver` and `fmt` on `ev session`.

Rules for a change: a new kind of line, or a new `key value` pair at the line end before ` id N`, needs no new number (a
reader skips what it does not know). Never change the place or the meaning of an old field without one.

## Names

- `merc K`: slot 0..7 (the player's mercs). A slot is no merc for ever: when a merc leaves, the mercs after him move up
  one slot. The newest `ev team` line before a line says who has the slot. A log from before format 2 has no such line.
- `native K`: slot 8..39 (guards, tappers, natives, Santino's people).
- `enemy K`: slot 40..47.
- Tiles are 56 x 56 tile indexes (row = tile / 56, column = tile % 56).

## Lines

A, B = a soldier name as above. The file names in the table (combat.md, ai.md, strategic.md, panel.md) are pages
of [docs/spec/](spec/README.md).

| Line | When |
|---|---|
| `ev combat on sector S` / `ev combat off sector S` | the combat flag of the world turns on or off (S = current sector). The `off` line comes after the wound and kill lines of the same poll |
| `ev turn N side merc` / `ev turn N side enemy` | the selected soldier changes side in combat; N counts up at each merc turn (a merc interrupt in the enemy turn counts as one, so N is not the round number) |
| `ev interrupt A during B tile T` | A won an interrupt contest (combat.md "Interrupts", ai.md Noise interrupt) while B was the selected soldier; T = A's tile. One line per win: a soldier can win more than once in one moment, and a win with `busy` set hands the turn over later |
| `ev door A tile T open` / `ev door tile T open` | the move code of tile T goes from 1500 (closed) to 25400 (open). A = the soldier whose task tile is T, else the selected soldier within 2 tiles; no A = neither. One line per opening: a door that closes and opens again gives a second line. Closing gives no line |
| `ev stance A posture P` | in a fight, the posture value of a merc or an enemy changes to P = the game's table g_animPosture 0x9300D at its anim word (events.rs `posture`): 2 for anims 0..3, 0x29, 0x2F, 0x30, 0x41..0x43; 3 for 0x3A..0x3C, 0x40; 4 for 5 and 0xF; 5 for 0x11; 0 or 1 for 0x44..0x4D; 6 for the rest. The only proved meaning: 6 and up can block a shot aimed at another soldier. No stand / crouch / lie names: nothing proves them (the game has no prone mode). A knock-down and the way up from it also give lines |
| `ev shot A -> B hit D hp X->Y ap P->Q` | a shot of A at B; B lost D health (X before, Y after); A had P AP before the shot and Q after. The P of a gun shot is the P of its `ev fire` line |
| `ev shot A -> B miss ap P->Q` | a shot of A at B that did not wound B (written when its last bullet lands, else at the next shot of A, the end of the turn or of the fight) |
| ... ` n N` / ` n N dmg D+D` at the end of an `ev shot` line | an attack of more than one bullet or pellet (one line for all of them): N = the bullets that left the gun (1 when a burst jams at bullet 2, see `ev held`; a line that comes at the death of B counts the bullets still to come), D = the damage out of each one that hit B, in order. It can be more than the health lost. Pellets that pass a soldier who died are in N only |
| ... ` id N` at the end of `ev fire`, `melee`, `held`, `shot`, `wound`, `hit`, `hurt`, `throw`, `dud`, `blast`, `blasted` and `kill ... by` | the attack ID (trace.rs `attack`): each attack with a gun, each thrown item and each blow has its own number, and every line of its bullets, its explosion or its cloud has the same one. A red drum keeps the ID of the attack that started the chain; bleeding keeps the ID of the wound's attack. No ` id` part = no attack is known (a mine, a bomb, water, or an old log). The numbers start again with the program: an `ev session` line separates the runs. The ID is always the last thing on the line |
| `ev shot A -> tile T miss ap P->Q` | a shot at a tile with no soldier |
| `ev melee A -> B hit\|miss chance C roll R ap P->Q` / `ev melee A -> tile T miss ap P->Q` | a blow of A at B with a knife or a fist (also Body Slam), one line for each (op 77 melee_hit, trace.rs `Blow`); the second form = nobody stands on T any more. C = the chance to hit (99 = a sure blow: B does not see A, or B has less than 15 health). R = the roll 0..99, a hit when R < C (a gun: 1..100, R <= C). P, Q = the AP of A before and after. The line comes before the `ev wound`, `ev hurt` and `ev kill` lines of the blow, which have the same ` id N`. A sure blow gives no `ev wound` line. In the log window: with the shots |
| `ev hit B by A hp X->Y` | the bullet of A wounded B, a soldier that A did not aim at |
| `ev hit B by A hp X->X armor` | armour stopped all of a hit of A on B, and A did not aim at B |
| `ev hurt B hp X->Y [by A]` / `ev hurt B hp X->0 tile T [by A]` | a wound that is no bullet (explosion, bleeding, a blow, a fall, water); a wound to 0 names the tile T. A = who gave the blow or caused the blast; no `by` part = nobody, or bleeding. A thrown item that wounds the soldier it was aimed at gives its `ev shot` line in place of this one |
| `ev health B H M W` | health H, total health M (`hpMax`) or unbandaged wounds W (`wounds`) of B changed; M - H - W is the bandaged part (panel.md "Health bar"). One line per damage: the poll between the health and the wounds byte (take_damage_r) already gives the new W |
| `ev kill B by A tile T` / `ev kill B tile T` | B dies (in play goes to 0 or health to 0); A = the last attacker of B, by a bullet, a blow, a thrown item or a blast (trace.rs record `Hurt`). Bleeding keeps the last attacker, because the wound came from him; a mine, water or a fall has no A. T = B's tile |
| `ev sees A B` / `ev loses A B` | A's knowledge of B becomes "seen now" (1) or stops being it; mercs of enemies, enemies of mercs |
| `ev see A tile F B tile T dist D` | straight after each `ev sees A B`: F and T = the tiles of A and B at that poll, D = their tile distance (the larger of the row and the column distance, 56 tiles a row). Not in the log window |
| `ev drop B item I tile T` | B died; an item of type I in its record (one line per non-empty slot) lies at tile T |
| `ev pickup A item I tile T` | the number of items of type I in A's record went up (an item arrived from the ground or a stash; not a slot-to-slot move); T = A's tile. A gun is one item: rounds that go into it, a jam and a clear give no such line. An item that the player takes out of a pocket of A with the mouse and puts back into A gives no line; one from the ground, a stash or another merc does. The attachment of a gun counts as an item: off the gun into a pocket of A is no line, and a gun from the ground with a silencer gives two |
| `ev ammo A out item I` | the gun in A's main hand (item type I) has no rounds left |
| `ev throw A item I tile T` | A throws an item of type I at tile T (shooting.md "Launch" step 3). Its `ev shot` line comes later and has the word `throw` after the AP. When the item explodes, that line comes with the wound of the soldier it was aimed at, or as a miss after the wounds of the others |
| `ev dud A item I tile T` | the explosive I that A threw did not go off; it lies on tile T (Projectile impact "Explosive") |
| `ev blast tile T kind K by A` / `ev blast tile T kind K` | an explosion starts on T (combat.md "Explosion", every source: thrown, mine, bomb, mission): K = 2 small, 3 big, 4..5 tear gas, 6..7 stun, 8..9 mustard gas; no A = nobody caused it |
| `ev barrel tile T shot by A` / `ev barrel tile T blast [by A]` | a red drum (generated maps) goes off on T: A's bullet hit it, or a blast reached it; A = who started the chain. Its `ev blast` line follows |
| `ev blasted B kind K dmg D stun S item I cond X->Y` | the blast touches B (combat.md "Blast tile"): damage D before armour, stun S, the condition of the item I in B's hand before and after. An explosion wears all 12 items of B the same way. An empty hand: no `item` part. The line comes after the lines of the wound (`ev wound`, `ev hurt`, `ev kill`, `ev drop`), because the stun and the condition are final only then |
| `ev jam A gun I cond C` | the gun in A's hand jams (click.md "Gun jam" step 5): I = its item row (139 and up = our guns), C = its condition |
| `ev unjam A gun I cond C ok` / `... fail` | A tries to clear the jam (click.md "Gun jam" step 3): one line per try. A try does not change the condition |
| `ev found A [item I] tile T` | A finds a mine, a wire, a trap or another explosive on T (a blue flag, or a new entry of the blast list); I = the ground item there. One line per explosive |
| `ev disarm A item I tile T chance C roll R ok` / `... fail` / `... safe` | A tries to disarm the explosive I on T, also the trap of a locked object (combat.md "Disarming an explosive" step 6): it works when R < C. `fail` = it goes off, `safe` = it failed but does not go off (Smart Charges). No line when the player says no, or when A does not see it and sets it off |
| `ev plant A item I tile T` | A arms I on T: a mine (17) or an explosive with a fuse (combat.md "Burying a mine") |
| `ev lockpick A door tile T skill S need N kit X->Y ok` / `ev lockpick A safe ... fail` | A uses the lock kit on a door or the mission safe: it opens when S (with the condition of the kit) >= N; X, Y = the condition of the kit before and after. A key, a crowbar and a bare hand give no such line |
| `ev repair A for B item I cond X->Y points N [unjam]` | the morning after a REPAIR duty: A worked on one item of B (another merc only for Boss): I = its item row (139 and up = our guns), X, Y = the condition of its first unit, N = the repair points used (all units of a stack; a cleared jam takes 2, `unjam`). The line waits for the first `ev enter` line of the day and comes right after it (before a load, or at the end of the program, if no sector comes) |
| `ev gunkit A item I cond X->Y [unjam]` | mod gun_kit: A puts a gun kit on the gun in his hand: I = its item row, X, Y = its condition before and after; `unjam` = the kit cleared a jam |
| `ev reload A rounds N` | the gun in A's main hand got rounds and now has N (Reload: a clip from a pocket); also a gun that was not empty. No line for a jam, a clear, or a change of place with another gun of the same type |
| `ev walk A F -> T` / `ev walk A F -> T water` | at the end of a turn (or of the fight, or of the run): A moved from tile F to tile T; `water` = T has move code 5000 or 3600. Also just before the `ev kill` line of A, before `ev enter`, and when the game ends. A dead soldier does not walk |
| `ev wave sector S enemies N` | the enemy count of sector S (0..60) goes up to N, and no enemies left a sector in the same clock minute |
| `ev team K:P:NAME ...` | the mercs: slot K has profile P and the name NAME (`_` = a blank); an empty slot is not there. It comes before the first line that names a merc after each `ev enter`, `ev day`, `ev load`, `ev new` and program start, and after each change of the team. So a reader that goes back from a merc line finds it before the next of those lines. The log window takes the names and the quote texts from it |
| `ev new day N sector S` | a new game started in this folder. It comes at the first save or the first poll |
| `ev day N sector S` | the day counter of the world changes to N (sunrise); S = current sector (255 = none yet, as at each sunrise before the landing) |
| `ev enter sector S` | a sector entry or traverse setup ran (host.rs enter_sector / setup_sector); S = the new current sector. Written at the next poll. The open `ev shot` and `ev walk` lines of the old sector come before it, then `ev combat off` with the old sector if its fight was on; the change of soldiers gives no line. The combat flag can still be on in the new sector: then `ev combat on` comes again |
| `ev load K day N sector S [hash H]` | a load: K = `quick` (Quick Restore), `day` (Restore Game), `continue` (Continue, Continue last day, Restart Day and Abort Day); N = the loaded world's day. Written at the first poll after the load, or before the first `ev save` line after it. That poll takes a new snapshot and writes no difference line (no kill, drop, walk, wave or sector line of the world before); the open shots and rolls of the world before give no line. A load into a fight writes `ev combat on sector S` after it, and the `ev turn` line comes at the next poll; a fight of the world before ends with no `ev combat off` line |
| `ev save K day N hash H` | a save file was written: K = `quick` (QUICK.SAV), `day` (a Restore Game slot), `continue` (OFFICE.SAV or DAY.SAV, the files that Continue reads); N = the world's day. A failed write gives no line. H = FNV-1a of the save bytes (dayloop.rs `fnv`), 16 hex digits. A reader cuts a replayed part from `ev load` back to the newest `ev save` with the same H; with no H or no such line (an old log, a save that the CHEATS tab changed) back to the newest `ev save K`. Abort Day goes back to the office save of that day (its H), so the day start is cut too. Not in the log window |
| `ev roll hit C R` / `ev roll dmg B F D [P I A O]` / `ev roll loc P I A O` | the numbers of a shot, after its `ev shot` line: C = chance to hit, R = the roll; B = base damage, F = factor, D = damage; P = body part (1 head, 2 torso, 3 legs), I = damage in, A = armour, O = damage out. In the log window only with ROLLS on. A shot of pellets or a burst prints all its `hit` and `dmg` lines under its one `ev shot` line. Pellets that land after that line came (the target died) give no `ev roll dmg` line: their `ev wound` lines have the numbers |
| `ev fire A gun G round R mode M n N aim C chance H from F at T [B] dist D ap P cost X rounds K cond Q` | one attack with a gun by A (merc, native or enemy), written when the shot starts (aim.rs fire_gun, after the chance to hit): G = item row of the gun in hand (139 and up = our guns, the Modified form has its own row), R = the type of its rounds (0 normal, else the ammo_types type), M = `single`, `burst` or `pellets`, N = bullets or pellets, C = aim clicks (0 in a burst), H = the chance of the first bullet (in a burst its own, lower chance), F = A's tile, T = the target tile, B = the soldier on T (none = no soldier there), D = tile distance, P = A's AP before the AP spend of the shot, X = that spend (aim clicks and the burst AP are in it), K and Q = rounds and condition of the gun before the bullets leave. A turn to face the target costs 1 AP earlier (aim posture) and is not in X; raising the gun costs no AP. Not in the log window |
| `ev held A n K` | K bullets of the attack stayed in the gun: a jam, a failed try to clear a jam, or a burst that stops because A is down or changed his item. All bullets held: the attack has no `ev shot` line and no `ev roll` lines. Some held: the bullets in flight still count, and the `ev shot` line comes later; its `ev roll hit` lines also have the rolls of the bullets that stayed. Not in the log window (it shows the jam) |
| `ev wound B [by A] part P in I armor R out O` | one bullet or pellet reaches soldier B (hit location, op 180), written when its record arrives: A = the shooter, for a bullet or pellet only (no `by` part = a blow, a rock or a blast: the `ev hurt` line names the attacker). A bullet that hits a wall or an object gives no `ev wound` and no `ev roll dmg` line, P = body part (1 head, 2 torso, 3 legs), I = damage in, R = damage that armour took, O = damage out (0 = armour stopped it). B need not be the target of A's `ev fire`. Count these lines for hits per bullet: `ev shot` is one line per attack (in logs from before 2026-12-27 it is wrong for pellets and bursts). Not in the log window |
| `ev msg TEXT` | the game asks for a message box with TEXT. The line comes at that moment, not when the box shows after the pass. A box that a later one of the same pass replaces never shows, but it has its line |
| `ev clock H:MM` | the game clock (as the wristwatch shows it, 12-hour) before the first of the day clock lines below in a new clock minute |
| `ev move src S -> D enemies N` | an enemy move (strategic.md Enemy moves): N enemies left S and came into D in the same clock minute (outside a fight and a sector battle) |
| `ev battle sector S guards G tappers T enemies E mines M` | a sector battle (strategic.md Sector battles) of sector S; the counts at its start (op 332 (0)), M = the mines of the sector record (+0xAF); printed at its result message (op 335) |
| `ev battle end sector S guards G tappers T enemies E owned O` | the end of that battle (op 332 (8)): the counts after it and the owned bit |
| `ev gained sector S` / `ev lost sector S` | the owned bit (flags bit 0) of sector S (0..59) turns on or off |
| `ev quit guards N tappers M` | natives quit (strategic.md Natives quit, op 261): N guards (the guard message), M tappers (the drop of the tappers of all sectors; the game's own tapper message shows the guard count: the bug "Tappers quit" of [original_bugs.md](original_bugs.md)) |
| `ev say A quote Q tile T turn N` / `... near D` | host op 54 merc_message: soldier A shows merc message (DAY quote) Q at its tile T; N = the turn count of `ev turn`. Q = 4 (a nervous merc alone, update.rs ActiveFrame step 3) adds `near D` = the op 124 NearestMerc answer that call used. DAY 4 also comes from a sector trigger tile or a sensed mine (FireSectorTrigger 0x19F30, every merc's "this area looks dangerous" line): then `near` is 5 or less (the nervous check asked op 124 and did not fire) or missing (merc not nervous) |
| `ev wage W` | the native wage (Day accounts +0x54) changes to W |

The day clock lines (from `ev day` on) compare the sector table of the first world buffer of the run between polls,
and read the host ops 261, 332 and 335 before the poll of the same call. The day end binds a second world buffer
that it fills from a save: its changes give no lines. An owned bit or an enemy count that a buffer only takes
over (equal to the last line) gives no second line.

A shot runs from Launch (soldier +0x1BF = 3) to its wound: the wound comes after Shot end, in the target's hit
animation. So the hit line can come after other lines of the same moment.

## Week file

The week file and its readers belong to the play bot of the development repo. The scripts `week_normal.py` and
`week_events.py` are not in this public repo. The format stays here for people who read such a file.

`validate/week_normal.py` writes one file per seed: `build/gate/week_normal{TAG}{seed}_events.txt` (TAG = WN_TAG,
mostly empty). Each line starts with `day N ` (the game day), then an `ev` line of the port or a `plan` line of the
script. A run replays from the newest day save, so only the run that reaches the next day save (and the last run
of the seed) is written: each event once. Per day: its `ev day` line, then the `plan` lines, then the other lines in
run order.

`plan` lines (the script's choices, not the port's):

- `plan threat S:N ...`: per owned sector, the enemies in its neighbours.
- `plan attacks S:A/E ...`: WN_OUT -2..-4: per owned sector that the game's enemy move attacks with no guards, the
  attacked runs and the enemies sent per try.
- `plan target S D -> N enemies E (why)` or `plan target none (why)`: the day's attack.
- `plan duties rest [K ...]`: the mercs that rest or take PATIENT.
- `plan guards S:H+A-B ...`: per owned sector the guards it had, the guard clicks and the guards sent back.
- `plan tappers S:H+N ... wage W`: per owned sector the tappers it had and the tappers the clicks add; the wage.
- `plan fight N from S edges D squad K fit F hp [...] medics [...]`: the start of an attack.

## Readers

- `validate/week_normal.py` sets the variable and prints a report per fight: shots, hits, kills, mercs lost, turns,
  mercs out of rounds; it writes the week file.
- `validate/week_events.py SEED [TAG]` prints a per-day summary of a week file: plan, fights, battles, gains and
  losses, quits, wage, enemy moves and waves.
