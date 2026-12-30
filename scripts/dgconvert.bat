@echo off
rem Deadly Games mods (dg_mercs, dg_voices, dg_lines, dg_faces): convert YOUR OWN GOG "Jagged Alliance: Deadly Games" into
rem the Jagged Alliance game folder of the port. Needs Python 3 (python.org). No Deadly Games file ships with the port.
rem   dgconvert.bat              find both games (C:\GOG Games\... is the GOG default), convert
rem   dgconvert.bat --dg DIR     Deadly Games folder (the one with DG.EXE and jadg.gog); --ja DIR = Jagged Alliance
rem   dgconvert.bat --remove     put the original files back (they wait in <game>\DGMOD-BACKUP)
setlocal
set "BASE=%~dp0."
if exist "%~dp0..\tools\dgconvert.py" set "BASE=%~dp0.."
set "P=%BASE%\dgconvert\dgconvert.py"
if not exist "%P%" set "P=%BASE%\tools\dgconvert.py"
set "MODE=--install"
echo %* | find /i "--remove" >nul && set "MODE="
where py >nul 2>nul
if errorlevel 1 (python "%P%" %MODE% --base "%BASE%" %*) else (py -3 "%P%" %MODE% --base "%BASE%" %*)
pause
