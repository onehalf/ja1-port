# Game system notes

One page per game system: what the original game does, in plain language, with formulas, tables and file layouts,
and how each point was checked (diff test, live session, save comparison). The pages are for people who change the
port or want to know a rule of the game. They cite `JA.EXE` addresses in the notation of
[CONTRIBUTING.md](../../CONTRIBUTING.md#how-the-port-was-written).

Rules for these pages:

- Port code may be written straight from the asm and the decompiler output (CONTRIBUTING.md "How the port was
  written"). A port change needs no page change first, but a page that is wrong gets fixed.
- Nothing from `rom/` goes into git.
- These pages are carried from the private work repository. A script that they name but that is not here (bots, gate, smoke, live
  and map tests, `build/probe/` probes, the guide text) is only the proof of a point: see
  [CONTRIBUTING.md](../../CONTRIBUTING.md#what-is-not-in-this-repository).

## Pages

| Page | System |
| --- | --- |
| [port_api.md](port_api.md) | the C interface of the library `ja1logic` |
| [world_load.md](world_load.md) | the world from the game files, sector entry, play, the day loop, new game, main menu, the play script |
| [frontend_requests.md](frontend_requests.md) | front-end requests (draft) |
| [savegame.md](savegame.md) | save files |
| [tactical_map.md](tactical_map.md) | tactical map: data files and the static scene |
| [sector_start.md](sector_start.md) | sector start |
| [soldier_update.md](soldier_update.md) | soldier update per frame |
| [combat.md](combat.md) | combat: action points, movement, shot cost, chance to hit, damage |
| [shooting.md](shooting.md) | a projectile from the launch to the impact |
| [turns.md](turns.md) | the end of the mercs' turn, the enemies' turn, the mercs' turn again |
| [ai.md](ai.md) | enemy and guard AI |
| [click.md](click.md) | the tactical click: a soldier uses an item on a tile |
| [select.md](select.md) | selecting a merc |
| [cursor.md](cursor.md) | the tactical cursor |
| [panel.md](panel.md) | merc panel (tactical view) |
| [inventory.md](inventory.md) | inventory screen |
| [strategic.md](strategic.md) | strategic map: territory, the island map, the day |
| [speech.md](speech.md) | speech, quote text and merc profiles |
| [personality.md](personality.md) | merc personality (soldier byte +0x19C) |
| [sound.md](sound.md), [music.md](music.md) | sound effects, cries and voices; music |
| [ending.md](ending.md) | end of the game and the SAB script player |

## Accepted differences

The port may differ from the original at these two points, by a ruling of the maintainer. The original's bugs
that the port keeps are in [../original_bugs.md](../original_bugs.md).

- **Item store list** (2026-10-29): the port keeps a plain list and never loses a store item. See
  [strategic.md](strategic.md), the "Accepted difference" note just above "Key E: all items into the store".
- **Key repeat rate** (2026-11-07): the port uses the player's system key repeat rate (SDL key events with the
  repeat flag). It does not copy the key timer of the DOS original. At the same rate, a held Space gives the same
  merc changes in the same order at the same speed (a live check, not in this repository: 78 changes in 3.03 s,
  original and port).

## History (to 2026-10-29)

Until 2026-10-29 the project kept a clean-room split:

- The analysis side ([REVERSE.md](../../REVERSE.md), labels, `tools/`) read the original.
- These pages held only verified behaviour.
- The port side read only these pages. A test that failed against the original meant the page was incomplete or
  wrong. The analysis side fixed the page (not the port code), then the port was rewritten from the page.

What the split found:

- The pilot (movement) found 9 such gaps in "Finding the path" and 0 in the move-code and AP rules.
- Slice 2a (the AI decision layer, [port_api.md](port_api.md)) failed on all 9 entry points at first: the old
  ai.md text described the decisions but not the order of calls, the widths of values and the record bytes
  written. The sections One tick .. Engaged and "Starting the chosen action" were rewritten as exact procedures.
  After that only 2 gaps remained (pixel arguments of `direction`, an unsigned AP byte in Engaged).

Places where a page was silent are marked `// SPEC GAP:` in the port code.
