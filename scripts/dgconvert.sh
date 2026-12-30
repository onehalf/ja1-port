#!/bin/sh
# Deadly Games mods (dg_mercs, dg_voices, dg_lines, dg_faces): convert YOUR OWN GOG "Jagged Alliance: Deadly Games" into the
# Jagged Alliance game folder of the port. Needs Python 3. No Deadly Games file ships with the port.
#   ./dgconvert.sh                 find both games, convert (replaced originals go to <game>/DGMOD-BACKUP/)
#   ./dgconvert.sh --dg DIR        Deadly Games folder (the one with DG.EXE and jadg.gog); --ja DIR = Jagged Alliance
#   ./dgconvert.sh --remove        put the original files back
# With only the GOG Deadly Games installer (setup_jagged_alliance_-_deadly_games_*.exe in game/ or ~/Downloads), it
# unpacks it into game/Deadly-Games first (needs innoextract: sudo apt install innoextract).
set -e
HERE=$(cd "$(dirname "$0")" && pwd)
BASE=$HERE
[ "$(basename "$HERE")" = scripts ] && BASE=$(dirname "$HERE")
P=""
for C in "$BASE/dgconvert/dgconvert.py" "$BASE/tools/dgconvert.py"; do [ -f "$C" ] && P=$C && break; done
[ -n "$P" ] || { echo "dgconvert: dgconvert.py not found beside this script" >&2; exit 1; }
PY=$(command -v python3 || true)
[ -n "$PY" ] || { echo "dgconvert: python3 is missing (Debian/Ubuntu: sudo apt install python3)" >&2; exit 1; }
case " $* " in
  *" --remove "*|*" --dg "*) ;;
  *) if ! "$PY" "$P" --find-dg --base "$BASE" >/dev/null; then
       SETUP=$(ls "$BASE"/game/setup_jagged_alliance_-_deadly_games_*.exe "$HOME"/Downloads/setup_jagged_alliance_-_deadly_games_*.exe 2>/dev/null | head -1)
       if [ -n "$SETUP" ]; then
         command -v innoextract >/dev/null || { echo "dgconvert: innoextract is missing (sudo apt install innoextract)" >&2; exit 1; }
         echo "dgconvert: unpacking $SETUP"
         mkdir -p "$BASE/game/Deadly-Games"
         innoextract -s -e "$SETUP" -d "$BASE/game/Deadly-Games"
       fi
     fi;;
esac
case " $* " in
  *" --remove "*) exec "$PY" "$P" --base "$BASE" "$@";;
  *) exec "$PY" "$P" --install --base "$BASE" "$@";;
esac
