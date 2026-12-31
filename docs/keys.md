# Keys and mouse

This page is for players. It lists every key and click of the game, screen by screen, for version 1.4 of the
port. The keys are those of the original game 1.13b, plus the keys that the port's mods add.

- A key or click with "(mod: Name)" exists only in the port. It works only while the setup row "Name" is on. A mod
  that is off leaves the key as 1.13b has it.
- Quick keys, Help card and Item voice are on by default. All other mods are off.
- In the tactical view, key H opens a help card with the keys and clicks of that screen (setup row "Help card").

On this page: [Tactical](#tactical) · [Tactical (fight)](#tactical-fight) · [Inventory](#inventory) ·
[Control Panel](#control-panel) · [Guard screen](#guard-screen) · [Island map](#island-map) ·
[Assignment screen](#assignment-screen) · [Office](#office) · [A.I.M.](#aim) · [Payroll](#payroll) ·
[Day end](#day-end) · [Main menu](#main-menu) · [Message / question box](#message--question-box) ·
[Day replay](#day-replay) · [Any screen](#any-screen) · [Setup screen](#setup-screen-port-only) ·
[Debug keys](#debug-keys-hidden-feature-of-113b) · [Control Panel switches](#control-panel-switches-f10)

## Tactical

| Key / click | What it does |
|---|---|
| F1 to F8 (or Alt+F1 to Alt+F8) | Choose merc 1 to 8. The merc must be alive and in the sector. |
| Left click on a merc portrait (portrait columns) | Chooses that merc, the same as its key F1 to F8. |
| Left click on a tile | Walk cursor. The first click marks the tile and shows the path and AP cost. With Safety Move on, a second click on the same tile starts the walk. |
| Left click on another merc | Chooses that merc. If the click fails, the status line shows "Not available!". |
| Alt + left click on the selected merc | Changes the posture of the selected merc at once, with no confirm click. |
| Left click with the door or hand cursor | The merc uses the door or object on the tile. For some objects the hand cursor needs a second click on the same tile. |
| Right click on a tile | Switches the cursor between the walk cursor and the weapon cursor, if the merc holds an item in the main hand. |
| Shift + left click on a tile | The merc sneaks to the tile. The step AP cost can differ from a normal walk. |
| Right click on the selected merc | Asks to change the posture. Left click on the same tile to confirm, Escape to cancel. |
| Hold right button + left click | The selected merc turns toward the mouse tile. A fight turn costs 1 AP. |
| Hold right button, move the mouse down, release | Look mode. The game shows the automap of the whole sector. |
| Right click on a sign, or with the hand cursor | Zooms the ground item or shows the sign text. Any key or click ends it. |
| Right click on a merc portrait | Opens the switch view of that merc: max aim, rsv pts (stop at low AP) and mute (no voice; his quotes show as text). Left click a switch to flip it. Right click closes the view. |
| Hold left button on a merc bar area | Shows the stat numbers of that merc while you hold the button. |
| Left drag from the map toward an edge | Leaves the sector over that edge if the squad can. An arrow shows while you hold the button. A "?" cursor means you cannot leave there. |
| Hold left button + right click | ALL-move. The whole squad walks to the mouse tile. Not available in a fight. |
| Rest the mouse on a tile | The status line shows the AP cost and, with Show Paths on, path marks show. |
| Click on a button of the top strip (DONE, TRAV, INV, MAP, OPT, ABORT) | Does the same as the key D, T, I, M, F10 or A. DONE works only in a fight on your turn. |
| Click on the sector box of the top strip | Pauses the game, like the key P. |
| Left click on a bottom strip box | Takes the item from the box, or puts the cursor item into it. Ctrl takes one item from a stack. |
| Right click on a bottom strip box | First box: the gun goes to a free box. Last box: swaps the two hands. Other boxes: opens the inventory screen. |
| Escape | Stops the selected merc on the next tile. Also cancels an open aim or walk confirm. It never quits the game. |
| Arrow keys | Move the map view one tile. A second press within 70 ms waits; with the Fast Scroll switch there is no wait. |
| Mouse at a screen edge | Move the map view one tile in that direction after 200 ms, then one tile every 70 ms while the mouse stays at the edge. |
| C | Time compression on or off, outside a fight. In a fight the status line shows "Can't compress time, there are enemies nearby!". |
| Any key or mouse click during time compression | Turns time compression off. The key or click does nothing else. |
| I | Opens the inventory screen of the selected merc. The merc needs at least 15 health. |
| M | Opens the guard screen (island map with the guard panel). |
| T | Traverse popup. Pick NORTH, WEST, EAST or SOUTH (keys N, W, E, S; Escape cancels). The squad must stand together at that map edge. |
| A | Asks "ABORT this day?". Yes asks "RESTART this day?". Yes restarts the day, No goes back to the office. |
| S | Shows the stat numbers of all mercs at once. Any key or click ends it. |
| L | Shows the text of the last quote again. No voice plays. |
| Space | Selects the next merc (wraps from the last to the first). In a fight it shows the path of its open walk order. Not with an item on the cursor. |
| Enter | In a fight: the view goes to the next enemy in sight (the next one each press). With none in sight it shows "No enemies visible!". |
| X | The selected merc swaps places with the merc or guard under the mouse, next to it. Both pay the step AP. Too far, too weak or too few AP shows a message. |
| + and - | Music volume up or down by 1 (0 to 100, start 100). The first press sets the volume, so the music can get quieter even with +. Port: also while the H card is open; a changed volume is kept in ja1.cfg for the next start. |
| . and , | Sound volume up or down by 1 (0 to 100, start 70). The first press sets the volume, so the sounds can get quieter even with ".". Port: also while the H card is open; a changed volume is kept in ja1.cfg for the next start. |
| V | Shows the version text "Release  v1.13b  Sep 07-95" in the message box. |
| P | Pause. A wristwatch with the time shows at the map corner. Any key or click ends the pause. |
| Z | Zooms the item or sign on the tile under the mouse. Any key or click ends it. |
| F9 | Shows or hides the line "how many enemies each merc sees". |
| F10 | Opens the Control Panel with the 16 switches. |
| PgUp | Next view mode: normal, wide map, full-screen map, automap. |
| PgDn | Previous view mode. |
| Insert | Automap of the whole sector. |
| Tab | Switches between the normal screen and the last wide view. In the automap it switches the merc filter. |
| Left click in the automap | Walks the selected merc there, or selects a merc. Right click jumps to that place in the normal view. |
| Alt+S | Quick Save, then Y to confirm. Not in a fight. |
| Alt+R | Quick Restore, then Y to confirm. Needs a quick save file. |
| Alt+R (mod: Restore list) | Shows a list of the quick save and the kept saves. Up, Down or a click picks a row. OK, Y or Enter restores it. NO, N, Esc or a right click closes the list. |
| Alt+X | Asks "Exit to DOS?". Yes asks "Save day in progress?" (yes saves the quick save), then the game ends with a farewell line. |

### Tactical: keys of the mods

| Key / click | What it does |
|---|---|
| Mouse wheel (mod: Quick keys) | On the help card (H): one notch moves the MODS row mark; Shift + wheel shows the next or the previous page (MODS: sheet). |
| Middle click on a merc portrait (mod: Quick keys) | Chooses that merc and centers the view on them, also when they are on the screen (H card row "Face" = Center: centers the view only, the selected merc stays). |
| B (mod: Face marks) | Moves the merc marks: portrait corners, then a row beside the portrait, then only in the card. The choice stays after a restart. With a burst gun in the hand (mod: Guns & ammo), B sets bursts instead. |
| B (mod: Guns & ammo, burst gun in the hand) | Sets the gun of the selected merc (Uzi, Thompson, MP5, Steyr AUG or FN FAL) to bursts of 3 shots, or back to single shots. A burst costs 3 AP more than a shot, 2 AP more with the Thompson, and 4 AP more with the FN FAL. Three cartridges on the gun box mean burst; they are dark when fewer than 3 rounds are left, and then the gun fires one. Also works while you aim. |
| Left click on the three cartridges of a burst gun (mod: Guns & ammo) | The same as key B: the lower right corner of the gun box at the bottom left. A click on the rest of the box picks the gun up, as in 1.13b. |
| R (mod: Item ping) | A ring pulses on every item on the ground in the view that your mercs saw, for 2 seconds; longer while R is down. |
| Shift+Enter (mod: Enemy row) | The view moves to the next gray bust of the enemy row (where your mercs last saw that enemy) and its bust gets a gold frame for 2 s; the next press takes the next gray bust. No gray bust = nothing. Enter with the row on also puts the gold frame on the bust of the enemy it goes to. In 1.13b Shift+Enter is Enter. |
| Left click on an enemy bust in the top strip (mod: Enemy row, Menu bar) | The view moves to that enemy (red bust) or to the place where your mercs last saw it (gray bust). Rest the mouse half a second on a bust: its card shows under the strip. With Menu bar off the row stands on the map and takes no click. |
| Left click on MENU (mod: Menu bar) | Opens the MENU list: MAP, TRAV, OPT, HELP, MODS, ABORT. A click on an item does what its 1.13b button does; a click outside, a right click or Escape closes the list. M, T, F10, H and A pick their item while the list shows. |
| Shift+B (mod: Face marks) | Hides or shows the merc marks. The choice stays after a restart. |
| Rest the mouse on a merc mark (mod: Face marks) | After half a second a card opens beside the portrait: the merc's name and one line per mark (SEEN NOW, BLEEDING ...). The mouse off the mark, a click or a key closes it. |
| H (mod: Help card) | Opens the help card over the sector. The game clock stands still while it shows. Its pages are listed under this table. |
| Left, Right, or a click on a tab (help card) | Changes the page. H opens the card again on the page it showed last. |
| Up, Down + Enter, or a click on a row (help card, MODS page) | Switches that row. ja1.cfg keeps the choice. The other options change on the setup screen. |
| H, Escape, or a click outside the card (help card) | Closes the card. A click inside the card does nothing else. |
| H with Help card off | Opens the MODS page alone while Quick keys, Turn warning, UI revamp, Face marks or Enemy row is on, or Item voice is off, so their MODS-only rows stay in reach. MENU, MODS (mod: Menu bar) does the same. |
| Ctrl + mouse wheel (mod: UI revamp) | One notch up shows the map one zoom step closer, down one step farther, kept on the map spot under the mouse. The strip, faces and windows keep their size. The port keeps the zoom for the next start. |
| PgUp, PgDn (mod: UI revamp) | PgUp shows the map one zoom step farther (more of the sector), PgDn one step closer, kept on the map spot in the middle; from 1x to 8x, never past the sector and its border band. The strip, faces and windows keep their size, the view modes of 1.13b do not change. The port keeps the zoom for the next start. |
| Mouse wheel over the map (mod: UI revamp) | One notch moves the map one step up or down, the same as an arrow key; Shift + wheel moves it left or right. |
| Hold the middle button on the map (mod: UI revamp) | H card row "Middle" = Drag: the map follows the mouse while the button is down. Auto: the map moves toward the mouse, faster when the mouse is farther from the press point. |
| J (mod: Event log) | Shows or hides the event log window over the lower part of the map. The log lists the turns, interrupts, shots and speech of a fight. The mouse wheel over the window scrolls back. |

The pages of the help card:

- **KEYS** and **MOUSE**: the keys and clicks of the tactical screen. The keys of the mods that are on show under
  MODS ON.
- **MERCS**: the selected merc's panel, the bar colors and the portrait marks.
- **MODS**: the switches that change while you play, under their setup tab names.
- **LOG** (only with Event log on): the choices of the event log.

## Tactical (fight)

| Key / click | What it does |
|---|---|
| D | Ends your turn. |
| Left click on an enemy with the weapon cursor | Starts the aim. The AP number shows. Left click again fires. With Fast Firing on, the first click fires. |
| Right click while aiming | Adds one more aim step (up to 4 extra AP). After the maximum it goes back to the lowest aim. |
| Escape while aiming | Cancels the shot. |
| Hold left button + right click | Shows "ALL-MOVE not available during Turn-based". The squad does not move. |
| C | Shows "Can't compress time, there are enemies nearby!". |

## Inventory

| Key / click | What it does |
|---|---|
| Left click on an item | Picks the item up, or puts the cursor item down in that place. Shift swaps the cursor item and the place item. |
| Ctrl + left click on a stack | Takes one item from a stack of two or more. |
| Ctrl + click on an ammo stack (mod: Guns & ammo) | Marks the next ammo type in the stack. This costs no AP. A reload takes the marked type; if that type is gone, it takes another one. |
| Right click on an item | Shows the item info box and plays the item name. |
| Left click on the mouth | The merc drinks the item on the cursor. Costs 5 AP. |
| Left click on the body | The merc uses a camouflage kit. Costs 10 AP. |
| Left click on a merc panel at the screen side | Shows that merc. |
| T | Turns the Subtitles option on or off and shows "Text ". |
| Escape | Closes the inventory screen. With an item on the cursor it shows "Better put that down first!". |
| I (mod: Quick keys) | Closes the inventory screen, the same as Escape. |

## Control Panel

| Key / click | What it does |
|---|---|
| Left click on a switch | Turns the switch ON or OFF. Sound FX and Subtitles cannot both be off. |
| Left click on Continue Game | Closes the panel and goes back to the game. |
| Left click on Quick Save or Quick Restore | Closes the panel and does the quick save or restore. Quick Save shows only when allowed; Quick Restore only with a quick save file. |
| Escape | Closes the panel. |

## Guard screen

| Key / click | What it does |
|---|---|
| Right click on a sector you own | Takes one guard into the hand. "Awaiting dest" counts the guards in the hand. |
| Left click on a linked sector | Sends the guard in the hand there. The travel hours show while the mouse rests on a sector. |
| Left click on the sector the guard came from | Puts the guard back. |
| Ctrl + right click on a sector | Calls the last guard sent to that sector back home. |
| Enter | Leaves the screen and the guards set off. With guards still in the hand it shows "There are Guards without destinations!". |
| Escape or M (mod: Quick keys) | Closes the guard screen, the same as Enter. |

## Island map

| Key / click | What it does |
|---|---|
| Left click on a sector | Depends on the tab. Team tab: sets the starting sector for the team. Tappers tab: adds 3 tappers. Guards tab: adds a guard. |
| Right click on a sector | Depends on the tab. Team tab: clears the starting sector. Tappers tab: removes 3 tappers. Guards tab: removes a guard. |
| T | Subtitles switch on or off, with the message "Text on" or "Text off". The guard screen does the same. |
| Enter | Starts the day after the checks. A box asks for the answer (Y, O or Enter = yes; N or Escape = no). |
| Click on the start (OK) button (bottom right) | Starts the day, like Enter. |
| Click on the field box at the bottom left | Opens the assignment screen. |
| L | Shows the text of the last quote again. |
| Alt+X | Asks "Exit to DOS?". Yes ends the game with a farewell line. With no quick save, the saves of the current day are deleted. |
| 1 / 2 / 3 (mod: UI revamp) | Pick the SQUAD / TAPPERS / GUARDS tool: a click on a sector then does what that tab does on the 1.13b map. |
| Escape (mod: UI revamp) | Pick the SELECT tool: a click on a sector only shows it on the SECTOR plate. |
| Left click on ASSIGN (SQUAD plate) (mod: UI revamp) | Opens the assignment screen, the same as the box at the bottom left of the 1.13b map. |

## Assignment screen

| Key / click | What it does |
|---|---|
| Click on a merc portrait | Shows the items of that merc. |
| Left click on an item, then on a free place | The item sticks to the mouse, then goes into the place. |
| Right click on an item | Shows the item info box. Any click closes it. |
| Click on the duty name above a portrait | Opens the duty menu. FIRE asks "Fire <name>?" with Y or N. |
| E | Puts all items of the selected merc into the inventory pool. |
| L | Shows the text of the last quote again. |
| Enter or the exit button | Leaves the screen. With nobody on duty a question asks to confirm. |
| Alt+X | Asks "Exit to DOS?". Yes ends the game with a farewell line. With no quick save, the saves of the current day are deleted. |
| Mouse wheel (mod: Quick keys) | With a merc selected: one notch scrolls the inventory pool one step, the same as a click on its up or down arrow. |

## Office

| Key / click | What it does |
|---|---|
| Click on the bed | Sleep. With no team the box says "You try to sleep, but ...". |
| Click on the top half of the calendar | Save Game: click a slot row, type a name, Enter saves. Right click or Escape cancels. |
| Click on the bottom half of the calendar | Restore Game: click a row to load that game. |
| Click on the papers on the desk | View Team: the team ledger. Any click, Enter, Escape or Space closes it. |
| Click on the laptop | Opens the A.I.M. screen. It works only when the A.I.M. link is on for the day. |
| Click on the door | Leave: back to the main menu. |
| Click on the box on the wall | Opens the Control Panel switch box. Click a lever to flip a switch. |
| V | Shows the message box "Release  v1.13b  Sep 07-95" (the text of JA.EXE). |
| Alt+X | Ends the game at once (no question, no save slot). With Office save on, Continue Game goes on there after the next start. |
| L (on the View Team page) | Shows the text of the last quote again over the page. (Not tested in the port.) |

## A.I.M.

| Key / click | What it does |
|---|---|
| Left, Up, PgUp | Shows the previous merc. |
| Right, Down, PgDn | Shows the next merc. |
| Right click on the portrait | Shows the next merc. Hold the button to repeat. |
| Click on the portrait | Starts the interview and the hire. |
| Mouse wheel (mod: Quick keys, A.I.M. grid) | On the merc grid: one notch shows the next or the previous page, the same as a click on the page arrows. |
| Click on INFO or GEAR (BIO) (mod: Traits) | INFO opens the statistics page. GEAR and BIO switch the text panel between gear and biography. Traits shown (setup row Traits): the button goes BIO -> GEAR -> TRAIT, and the TRAIT page shows the trait cards. |
| Escape or click on EXIT | Leaves the screen. Pending hires are paid with the helicopter charge. |
| V | Shows the version message. |
| L | 1.13b shows the text of the last quote again. The port does not do this. |
| T | Turns the Subtitles option on or off and shows "Text  on" or "Text  off". |
| Alt+X | Asks "Exit to DOS?". Yes ends the game with a farewell line. With no quick save, the saves of the current day are deleted. |

## Payroll

| Key / click | What it does |
|---|---|
| Click on a portrait (Not enough funds) | Asks "Don't pay <name>?". Y sends the merc away unpaid. |
| Click on a portrait (after OK on the day replay) | Asks "Fire <name>?". Y fires the merc; the team closes up. The mouse on a portrait shows the "fire" tooltip. |
| Escape during the stat count | Counts the rest of the stats without the pauses and the clicks. |

## Day end

| Key / click | What it does |
|---|---|
| L, T, Alt+X (day replay and payroll screens) | L repeats the last quote, T switches the subtitles, Alt+X asks "Exit to DOS?". |

## Main menu

| Key / click | What it does |
|---|---|
| Up, Down | Moves the lit row. The mouse jumps to the row. |
| Enter | Picks the lit row: Start New Game, Continue Game, or Exit. |
| Left click on a row | Picks that row. |
| Up, Down, Enter on the difficulty and quick-save screens | Moves the lit row and picks it. The choice cannot change later. |
| Y or N at "Continue last day in progress?" | Y continues from the quick save. N asks again; Y deletes the quick save and day files. |

## Message / question box

| Key / click | What it does |
|---|---|
| Y, O or Enter | Answers yes. |
| N or Escape | Answers no. |
| Any key or click (message box) | Closes the message box. |

## Day replay

| Key / click | What it does |
|---|---|
| Escape | Stops the replay animation and skips the rest of the replay. |

## Any screen

| Key / click | What it does |
|---|---|
| Escape (film or credits) | Stops the film, the intro or the credits. |
| Alt+Enter | Port only: fullscreen on or off (borderless, the picture keeps its shape). For this session only: the setup row "Fullscreen" stays the start value. The game does not see the key. |
| Alt+P | Port only: saves a screenshot of the window as a PNG in the screenshots folder (ja1_DATE_TIME.png, local time). The game does not see the key. |

## Setup screen (port only)

The setup screen opens with `setup.sh` or `setup.bat`, or with `ja1-port --setup`. It has 5 tabs: SETUP, CONTROLS,
DISPLAY, RULES and CAMPAIGN. A tab with many rows has more than one sheet, and then shows a SHEET plate.

| Key / click | What it does |
|---|---|
| Up, Down | Choose a row on the shown sheet. |
| Space, Right, Left | Change the chosen row to the next value (Right, Space) or the value before (Left). |
| Left click, right click on a row | The next value, the value before. |
| Tab, Shift+Tab | Show the next tab, the tab before. |
| PgDn, PgUp | Show the next sheet, the sheet before. After the last sheet of a tab comes the next tab. |
| Left click on a tab | Shows that tab. |
| Enter or P | Pulls the lever: starts the game. |
| Left click on the lever | Starts the game. |
| Escape | Closes the setup without the game. |
| Left click on the door | Closes the setup without the game. The sign EXIT shows under the pointer. |
| Mouse wheel (mod: Quick keys) | One notch moves the row mark, like Up and Down. Shift + wheel shows the next or the previous sheet. |
| Left click on the `<` or `>` plate of the GAME plate (tab SETUP) | Picks the game before or the next game. A game is one folder of saved games. |
| Left click on the name of the GAME plate | Opens the GAMES page. |

### GAMES page

The GAMES page has the sheets GAMES, QUICK SAVES and CHEATS. Each row below names the sheet where the key works.

| Key / click | What it does |
|---|---|
| Up, Down | GAMES: pick the game before or the next game. QUICK SAVES: frame the row before or the next row. |
| N, C, Delete | GAMES: make a new game, copy the picked game, delete the picked game (asks first). Type a name of 1 to 8 letters or digits, then Enter. |
| K, U, C, Delete | QUICK SAVES: keep, use, copy or delete the framed row. |
| U | CHEATS: undo the last cheat. |
| Left, Right | CHEATS: the AIM slider down or up. |
| PgDn, PgUp | GAMES and QUICK SAVES: the next or the previous page. CHEATS: the ADD money slider down or up. |
| - and + | QUICK SAVES and CHEATS: pick the game before or the next game. |
| Tab, Q | GAMES: open QUICK SAVES. CHEATS: Q opens QUICK SAVES. |
| Tab, G | QUICK SAVES and CHEATS: go back to GAMES. |
| Escape or Enter | Closes the GAMES page and goes back to the setup tab. |

## Debug keys (hidden feature of 1.13b)

The original game has these keys for its authors. The game shows nothing about them. They work in the port as in
1.13b. They are not for normal play: they change the game and can break a saved game.

| Key / click | What it does |
|---|---|
| Ctrl+B, Ctrl+A, Ctrl+L, Ctrl+D (in this order) | Turns debug level 4 on. A wrong key in the chain sets the level to 0. Ctrl+D at level 4 turns it off. Nothing shows. |
| Ctrl+R | Gives every merc full clips. |
| Alt+L | Heals the selected merc fully. |
| K | Kills the soldier on the tile under the mouse. |
| @ (Shift+2) | Breaks the object (door) on the tile under the mouse. |
| Ctrl+T | Teleports the selected merc to the tile under the mouse. |
| Ctrl+F1 | Turns Alt+S quick save in a fight on or off. |
| Alt+Q | Shows or hides roofs. |
| Alt+E | Shows or hides all enemies. |
| E, F, G | Show tile numbers (overlay, struc, gridno) of the tile under the mouse in message boxes. |
| Ctrl+P | Centers the view on the selected merc and shows four pages of soldier data. |
| Ctrl+O | Shows the opponent lists of the soldier under the mouse in message boxes. |
| Shift + left click on a soldier | Opens the inventory screen of that soldier (also an enemy), then the four data pages. |

## Control Panel switches (F10)

The 16 switches of the original game's Control Panel (key F10, or the box on the office wall), and the program
option ALLOWSAVE.

| Switch | What it does |
|---|---|
| Sound FX | ON: sound effects play (shots, steps, doors). OFF: no sound effect starts, but speech and music still play. |
| Music | ON: the music plays, and turning it ON starts the theme at once. OFF: the music stops. |
| Fast Scroll | ON: the map view scrolls on every arrow key at once. OFF: after one scroll step the next waits 70 ms. |
| Alt Scroll | ON: a waiting scroll step runs only while Alt is held. OFF: it runs when Alt is up and the 200 ms hover time is over. The mouse-edge scroll uses the same rule. |
| Shadows | ON: the map draws shadows under soldiers and objects. OFF: no shadows. |
| Subtitles | ON: speech shows as text, and step noises show as words such as "clunk". OFF: a face slides in for speech and the texts stay away. |
| Item Info | ON: a right click on an item shows the item info box. OFF: you only hear the item name, except for picture items such as letters. |
| Show Paths | ON: the walk cursor marks the path tiles on the map. OFF: no path marks show. |
| Pal Cycling | ON: water colours cycle and random ambient sounds play. OFF: the colours stay still and no ambient sound plays. |
| Fast Anims | ON: walking animations run at half the frame delay, so mercs move faster on screen. OFF: normal delay. |
| Follow move | ON: in a fight the view follows your selected merc while it moves. OFF: the view follows only the enemies you see. |
| Step Sounds | ON: you hear footstep sounds of soldiers you can see. OFF: no footstep sounds. |
| Day Replays | ON: after sunset the game replays the day on the island map. OFF: no replay. |
| Fast Firing | ON: a left click with the weapon cursor fires at once, also in a fight. OFF: in a fight the first click starts the aim. |
| Safety Move | ON: a walk needs a second left click on the same tile. OFF: one click starts the walk. |
| Merc OKs | ON: a merc answers with a spoken "OK" when you give a move order with a marker. OFF: no answer. |
| Allow save (ALLOWSAVE) | Program option. ON: a loaded game from before v1.14 with no quick-save mode set gets quick save in a fight. The original prints a notice and waits for a key; the port prints it to stderr. |
