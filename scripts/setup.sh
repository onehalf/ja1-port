#!/bin/sh
# Setup of the ja1-port package: the play settings on the office switch box, saved into
# ja1.cfg beside this file. The big red lever starts the game; Esc closes the setup.
# The game folder: the program finds your own GOG Jagged Alliance (the folder with JA1.gog and JA.EXE)
# in game/ beside this file (also a whole GOG folder copied into game/, two subfolder levels down), beside the
# program, or in the usual GOG install folders (~/GOG Games, Heroic); JA1_GAME_DIR names another folder.
cd "$(dirname "$0")" || exit 1
mkdir -p logs saves
exec ./ja1-port --setup >"logs/setup.log" 2>&1
