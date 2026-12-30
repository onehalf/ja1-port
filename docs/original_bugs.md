# Bugs of the original game

This page is for players and for people who work on the port. It lists the bugs of the original game 1.13b that
this project found while it wrote the port. The port keeps these bugs by default. Each row says what happens in
the game, and when.

The unofficial 1.15m patch fixes many more bugs than this page lists. [THIRD_PARTY.md](../THIRD_PARTY.md) has
all of them.

## How to read the tables

**Fix** names the fix that removes the bug. The setup row **Fixes** (tab RULES) turns the fixes on:

- **Off** (default): the game as 1.13b, bugs included.
- **1.15m**: the fixes of the unofficial 1.15m patch, with ids from F01 to F75.
- **All**: 1.15m plus the fixes of the port, with ids from P01 to P32.
- **none**: the bug has no fix.

[THIRD_PARTY.md](../THIRD_PARTY.md) lists every fix: the F ids in the section "Unofficial patch 1.15m", the P ids
in the section "Port fixes".

**Seen** says how sure the bug is:

- **Seen**: it happened in the original game in normal play.
- **Forced**: it happened in the original game after a game state was changed to reach it.
- **Not reachable**: a check of the code and the game data shows that the game never reaches it.
- **Not proved**: not tested.
- **Port**: the port differs from the original on purpose.

## Fights and the tactical screen

| Bug | What happens | Seen | Fix |
|---|---|---|---|
| Key ring | A merc opens a door with a key from a key ring in a pocket (not the first key on the ring). The item in his hand loses the condition of its fourth unit. | Forced | P01 |
| Interrupt marker | An interrupt ends and no soldier waits in the interrupt line. The game marks a spot on the map instead of a soldier, and the ground of one map square can change. | Not proved | none |
| Reserved points | A merc who switches to another merc in the inventory screen and changes that merc's hand item keeps the old reserved action points until something else recalculates them. | Seen | P11 |
| Pointer jump | A merc breaks in on the enemies' turn, or a new fight turn starts. The mouse pointer jumps to where it was when the last box or view slide opened. After the game starts it can jump to the top left corner. | Forced | P19 |
| Item box pointer | Closing the box of a picture item can, in rare cases, throw the pointer to an old place. | Not proved | none |
| Pointer during a quote | A quote of the guide, Brenda or Santino plays while you hold an item. The pointer turns into the plain arrow. You still hold the item. The item picture comes back when you move an item. | Forced | none |
| Health bar frame | The thin frame around the health bars of a merc can stay on screen after the mouse moves fast from the bars onto the map. | Not proved | none |
| End turn at an interrupt | You end your turn after an enemy wins an interrupt but before it acts. The enemy shoots, and then the enemies' turn freezes. Nobody moves and your turn does not come back. | Forced | P21 |
| Item in hand at day end | A day ends while you hold an item with the mouse. The item goes into the main hand of the selected merc and destroys the item that was there. | Seen | P22 |
| Thrown back and Escape | A blast throws a merc back against a wall. You press Escape while he picks a way to fall. The next blast that throws him back can crash the game. | Not proved | none |
| Map view modes | You page through the four map views (normal, wide, full screen, overview) and come back to the normal view. The map has moved three tiles left and one row up. | Seen | P15 |
| Sector 39 to 29 | The squad crosses from sector 39 north into sector 29. It lands in the sea at almost every place on the edge and starts to drown. Only a crossing near the west corner reaches the shore. | Not proved | none |
| Wrong start place | The game sets up a sector with no merc on duty. Mercs placed there get a wrong starting spot. | Not proved | none |
| Last merc and last enemy | Your last merc on duty dies at the same moment as the last enemy. The game looks for a speaker that does not exist and reads map data as a merc. | Not proved | none |
| Last enemies in the home sector | An event in the home sector kills the last enemies, but one enemy is skipped and stays alive. | Not reachable | none |
| Enemy with 255 points | An enemy with exactly 255 action points freezes the game when it plans a throw. | Not reachable | none |
| Looking along the top edge | A merc looks along the top edge of the map. The game can overwrite part of the record of the last enemy in the sector. | Not reachable | none |
| Night healing | A merc bled during the day and gets a night of healing. He can wake up unable to act in combat: every turn he has less than zero action points. | Not proved | none |
| Sector victory quote | After the last enemy falls, the port plays no victory quote to mark the sector as clear. The original reads a speaker that may not exist. | Port | none |
| Lost second shot | You order a second shot while the first shot of the merc still runs. The aim opens and takes the clicks, but no second bullet comes. | Not proved | P30 |
| Enemy at the water | An enemy climbs out of the water, or into it, while another enemy stands on the next tile. The enemy keeps the turn for ever and the fight hangs. | Not proved | P31 |
| Enemy with a knife | An enemy wants to stab from a tile where another enemy stands, whom you do not see. The enemy keeps the turn for ever and the fight hangs. | Not proved | P32 |

## Doors, mines and explosives

| Bug | What happens | Seen | Fix |
|---|---|---|---|
| Strong lock | A crowbar on a door with a very strong lock can give a wrong result: a number gets too big for its storage. | Not reachable | none |
| Crowbar with no strength | A crowbar with no strength used against one kind of lock crashes the game. | Not reachable | none |
| Disarm a pile | You disarm a pile of more than 4 explosives on the ground. The next item on the ground can be damaged. | Not proved | none |
| Bury a mine | Burying a mine can read past the end of a table. The result depends on unrelated data. | Not proved | none |
| Door lock list | The lookup of door locks reads two entries too many. They belong to another list. | Not reachable | none |
| Explosion marks | After an explosion, some of the scorch and rubble marks that the game meant to leave on walls and objects never appear. | Not proved | none |
| Broken charges | Three of the demolition charges in the plant sectors 23 and 26 are broken. When the mission charges go off, each of them makes only a small puff of smoke, does no damage and leaves no crater. | Forced | P16 fixes the charge in sector 26 |
| Item on an empty spot | A certain A.I.M. merc leaves the team with a strobe or a plastic bag in one particular pocket. Later, a merc who uses an item on a spot with nothing on the ground can call the enemies to that spot (strobe) or open and close doors (plastic bag), as if that item lay there. | Forced | P08 |
| Door cursor | The mouse rests on a door while you use a tool, for example the lock pick. The cursor flickers between the door picture and the tool picture. | Not proved | P24 |

## Island map, guards and day end

| Bug | What happens | Seen | Fix |
|---|---|---|---|
| Cut-off sector | Your squad ends the day in a sector you own that is cut off from your home land. Each merc has about a 1 in 100 chance to crash the game. | Forced | none |
| Status reset | At the end of the day the game means to reset a status value for all eight mercs. It resets only the first merc. | Not proved | none |
| Tappers quit | Natives quit in the morning because there are not enough workers. The message about the tappers shows a wrong number (the number of guards who quit, or 0). | Forced | P03 |
| Sector click | On the island map, a click on the far right edge of a sector in the east column picks the first sector of the next row. | Seen | P04 |
| Guards arrive together | Two or more hired guards reach a sector at the same moment. The message names a wrong sector number. | Not reachable | none |
| Guards sent twice | You send guards to a sector while guards sent earlier the same day are still on the way. The earlier guards never arrive, and the sector stays full of guards who do not exist until the day ends. | Forced | F05 |
| Enemy moves one group | When the enemy moves troops out of a sector during the day, it usually sends only one group, even with many soldiers to spare. It sends a second group only by chance. | Not proved | none |
| Replay: enemy flag | In the replay of the day, once a sector with mercs and enemies shows its enemy flag, every later sector with mercs also shows one, even with no enemies there. | Not reachable | none |
| Replay: shifted marks | In the replay of the day, a battle in the top left sector (sector 1) shows a second, shifted copy of the markers of that sector (guards, trees, mercs) while the battle flashes. The copy stays on the replay map. | Forced | P14 |
| Replay: attack flag | You walk into a sector. The replay of the day shows an enemy flag beside your squad, as if the enemy attacked you, also in a sector with no enemy. After you beat attackers in your own sector, their flag stays. | Not proved | P29 |
| Plant capacity (first plant) | Your first repaired processing plant starts to work. The speech of the guide about the new capacity is lost. His face (or an empty caption box) shows with no voice and no words until you press a key or click. | Forced | none |
| Plant capacity (end of day) | On a day when your plant capacity goes up while your home plant does not work yet, the end-of-day remark of the guide is lost. His face shows for less than a second with a short piece of another voice line and no words. | Forced | P20 |
| Extra guard marks | After you send guards from the guard screen, the island map shows extra guard marks on the target sector until you next open the guard screen. | Not reachable | none |
| Scroll after the guard screen | You leave the guard screen with a key while the pointer is over the map. After that, the tactical view does not scroll at the left, right and top edges of the screen. | Seen | P25 |
| Guards on the way | Each guard who walks to a sector shows twice on the island map. A long row of guard marks runs into the next sector or off the map. | Not proved | P27 |

## Mercs, training and stats

| Bug | What happens | Seen | Fix |
|---|---|---|---|
| Explosives training | A merc trains in explosives. The game counts the practice by the experience level of the merc, not by the explosives skill. A skilled expert trains as fast as a beginner. | Forced | F02 |
| Maximum health | A merc starts the morning with less than 15 health. He gets free maximum health (up to 14 points). A wounded merc can grow above 100 maximum health. The cause: the morning update checks the current health, not the maximum health. | Forced | F03 |
| Stat colour | On the assignment screen, a stat that went up this morning shows in white. When the mouse passes over its row, the number turns back to its normal colour, and you lose the mark. | Forced | none |

## Inventory, assignment screen and item store

| Bug | What happens | Seen | Fix |
|---|---|---|---|
| Ctrl-click in the inventory | In the inventory screen, a Ctrl-click on the small attachment box (or the ground box) can scramble much data of that merc, such as where he stands and how he moves. | Seen | P02 |
| Blight cure in the store | The game checks for the blight cure item in the item store without taking it. It does not see the item when it is the last entry of the store list. | Not proved | none |
| Empty store click | On the assignment screen, a click on the first item store slot while the store list shows no items can put a junk item on the mouse or crash the game. | Seen | P05 |
| Empty store click (list view) | On the assignment screen, a click on an empty item store in the list view freezes the game or puts a broken item in your hand. This is the same click as the row above. | Seen | P05 |
| Key E, full store | On the assignment screen, key E (put all items in the store) destroys an item when the store already holds 99 or more of that kind. The item leaves the merc and never reaches the store. | Forced | P06 |
| Store list, first item | In the item store, you take out the only item the store holds. Later, taking out another item can make the items listed after it vanish from the store. | Seen | none |
| Store list, new items | On the assignment screen, the item store was empty and new items were put in. When you take out an item from the middle of the list, an item can vanish from the store. | Seen | none |
| Item across the map | A merc who is not the selected one picks up an item. You leave the inventory screen with a right click on the bottom strip and still hold the item. You can then drop it on the selected merc from across the map. | Not proved | P28 |

## Speech and sound

| Bug | What happens | Seen | Fix |
|---|---|---|---|
| Volume keys | In a fight, the first press of the louder-music key or the louder-sound key makes it quieter. The game starts at full volume, but its own volume number starts lower (music 100 of 127, sounds 70 of 127). | Seen | P17 |
| Quick Restore volume | Quick Restore brings back the saved volume numbers, but the game keeps playing at the old loudness until you press a volume key. | Seen | P09 |
| Merc name late in a quote | With key L (say it again), a quote where the name of a merc comes late in the text loses letters around the name or shows old leftover text. | Not proved | F04 |
| Name with no merc | With key L, a quote that names a merc when no merc is on record shows leftover text from an earlier message in place of the name. | Not reachable | none |
| Grudge name too long | A merc on A.I.M. speaks the name of a merc he holds a grudge against. Some long name samples are too big for their memory space and damage the sound channel list. The game then freezes when the quote box closes. Biff and Moses have such samples. | Forced | none |
| Fox and Lance | The merc Fox holds a grudge against Lance. Her speech says the name of Needle instead, because the name sample of Lance is missing from the disc. | Forced | P18 |
| Line with no recording | A line that has no recording plays a piece of another recording, then the last merc name the game loaded, where you would expect silence. | Forced | none |
| Inventory remark | With Subtitles on, a long remark from the inventory ("No Room", "Empty") stops in the middle while its text box shows. The end of the word plays only after the box goes. | Seen | P12 |
| Battle sound | A battle sound on the map box stops after about 3 seconds, even when the recording is longer. | Forced | P13 |
| Two-part message | With voices off, the second half of a two-part message of the guide or Brenda stays on screen as long as the first half needs, not as long as its own text needs. | Not proved | none |
| Wrong letters in the texts | Ivan's Russian lines have many wrong letters. Five English lines have a double word or a spelling mistake. | Seen | P26 |

## Menus and other screens

| Bug | What happens | Seen | Fix |
|---|---|---|---|
| Save name: keys | When you type a name for a saved game, the arrow keys, Home, End and Delete do not move the cursor. They put the signs < > [ ] or a strange sign into the name. | Seen | P07 |
| Save name: Delete | When you type a name for a saved game, the Delete key can crash the game. The strange sign it puts into the name cannot be drawn. | Seen | P07 |
| A.I.M. money warning | At A.I.M., the warning that an interview leaves you too little money for the helicopter never shows. | Not proved | none |
| A.I.M. name line | On the A.I.M. screen, a thin line above the name of the merc shows a few wrong pixels, taken from the bottom of the screen. | Seen | P10 |
| Item at the top edge | You hold an item with the mouse at the very top of the screen. The game writes a few item pixels into computer memory outside the screen. Nothing visible goes wrong in the port. | Seen | none |
| A.I.M. gear page | You click an item on the gear page of a merc who is on your team, on assignment or dead. Open eyes appear on the dark face. | Not proved | P23 |
