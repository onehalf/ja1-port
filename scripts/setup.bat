@echo off
rem Setup of the ja1-port package: the play settings on the office switch box, saved into
rem ja1.cfg beside this file. The big red lever starts the game; Esc closes the setup.
rem The game folder: the program finds your own GOG Jagged Alliance (the folder with JA1.gog and
rem JA.EXE) in game\ beside this file (also a whole GOG folder copied into game\, two subfolder levels down), beside
rem the program, or in the usual GOG install folders (GOG Galaxy, C:\GOG Games); JA1_GAME_DIR names another folder.
cd /d "%~dp0"
if not exist logs mkdir logs
if not exist saves mkdir saves
start "" ja1-port.exe --setup
