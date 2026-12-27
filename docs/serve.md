# Live script mode: `ja1-port --serve`

`--serve` is the play-script mode of the port (`--script`) with the script lines read from stdin, in chunks. It is
for people who write test players that drive the port without a window. For the other command-line modes see
[port/ja1front/README.md](../port/ja1front/README.md).

```
ja1-port JA1.gog JA.EXE --script SAVE|menu SEED SCRIPT OUT     # the whole script from the file SCRIPT
ja1-port JA1.gog JA.EXE --serve  SAVE|menu SEED LOG OUT        # the script lines from stdin
```

Both run the same play loop (`fn script` in `port/ja1front/src/app/script.rs`). With `--script`, each run of a test
replays all lines of the day from the start. With `--serve`, the test player keeps one process per start save and
sends only the lines that are new since its last run.

The test player of the original project is not in this repository (see
[CONTRIBUTING.md](../CONTRIBUTING.md#what-is-not-in-this-repository)): `validate/gate_campaign.py` (`Run` with
`LIVE`) and `validate/week_normal.py` (`WN_LIVE=1`). This page calls it "the test player".

## Input

- Stdin carries script lines. The syntax is that of `--script`: see the "Play script" paragraphs of
  [spec/world_load.md](spec/world_load.md), sections 8, 9 and 12.
- A line `sync` ends a chunk. The end of stdin ends the program (exit 0, no output).
- Each chunk is appended to LOG (the file is new at the start), so LOG always holds every line that ran.
- After each chunk the program parses LOG's whole text again. The commands that already ran must come out the same:
  a `key I` line takes the `inv` lines after it, so a `sync` between them is refused (see [Errors](#errors)).
- Every command of `--script` is accepted. A chunk may be empty (only `sync`): the output repeats.

## Where a sync is legal

A sync is legal where `--script` could end with these lines and give the same state as a longer script at that
point: after a command finished, outside a menu stage. Two places are refused:

- **Inside a menu stage** (the main menu at the start with `menu`, or the menu after Leave): the chunk ends before
  the menu gives an outcome (New Game, Continue). `--script` would end there; a longer script goes on in the menu.
- **After a `key I` line** whose `inv` lines come in the next chunk (the parse of the earlier commands changes).

Not a sync point but an end: when the play loop stops for good (Exit to DOS, Leave without a menu, a game end that
leaves the loop), the output ends with `\x01exit` and the program ends. Later chunks are not read.

## Output at a sync

At each sync the program prints what `--script` prints at its end for all lines so far, in parts with marks.
Each mark is a line of its own; `\x01` = byte 1.

1. stdout: the lines the run printed while it ran (the same as with `--script`, e.g. the office texts).
2. stdout `\x01day`, then the day lines (map, start, day morning, msgbox ...) that are new since the last sync.
   Each day line comes out once; the reader keeps the lines of the earlier syncs.
3. OUT gets the world image (as `--script` writes it at its end).
4. stderr `\x01sync`, then the lines of the open shots and walks closed as at a script end
   ([events.md](events.md)), then `\x01end`. These close on a copy of the event log: the run goes on with them
   open, as a longer script does. So the lines between these two marks count for this sync only.
5. stdout `\x01report`, then the script report (`slot` lines ...), then `\x01end` (or `\x01exit`, see above).

How the parts add up to the `--script` output for the same lines:

- **stdout** = all lines of part 1 so far + all day lines so far + the report.
- **stderr** = all stderr lines outside the sync marks so far + the lines inside the newest marks.

Two differences from `--script`:

- **No pictures**: the `JA1_*_PNG` outputs of `--script` are not written. The test player replays with `--script`
  when a run asks for pictures.
- **The save directory** (`JA1_SAVE_DIR`) belongs to the process. The test player gives each process its own
  directory and copies it to the run's directory after each sync.

## Errors

A refused sync or a failed command prints the error on stderr (`ja1-port: serve: ...`) and exits with code 1,
without the sync output. The test player then replays the run with `--script` (which shows the real error, if any)
and starts a new process for the next run.

## Proof

`validate/diff/serve_diff.py` (part of `./t check` in the original project; not in this repository) runs the
`week_normal.py` seeds with `WN_LIVE=1`. At every sync it replays the same lines with `--script` from the same
start save and compares stdout, stderr, the world image and every file of the save directory byte for byte. The
day saves are compared at each sync, and each next day starts from the live day save, so a state that differs only
later still shows at a later sync.
