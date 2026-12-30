# Merc personality (soldier byte +0x19C)

Soldier byte `+0x19C` is a per-merc **personality** value. InitSoldierFromProfile? 0x21B74 copies it from profile
byte `+0x2F` (rom/EDT/NEWPROF.EDT, 90-byte records). InitGuard? 0x2B7DC and InitTapper 0x2BB90 set 7 (the profiles of Hector and the 4 native guides carry 7 too); EnemyWalkIn?
0x306BC sets 0. Every value has one or more rules in the code and proof in the game's own text.

Proof sources (read 2026-11-06):
- **Bio** = rom/EDT/BIOQUOTE.EDT, 60 records of 320 bytes, record = profile id, bytes - 1, 0-terminated (the A.I.M.
  file text). Read: `python3 -c` over `d[p*320:(p+1)*320]`, each byte - 1.
- **DAY n** = merc message n (DAYQUOTE.EDT, `./t speech text DAY | awk '$3==n'`).
- **PST n** = PSTQUOTE.EDT quote n (`./t speech text PST`).

Code users found by `objdump -d build/JA.elf | grep '0x19c\]'` (soldier records only; 0x366B9 and 0x717F8 hits are
stack slots) and `grep field_0x2f analysis/decomp/*.c` (profile byte).

| Value | Name | Mercs (profile +0x2F) | Rules in the code | Proof |
|---|---|---|---|---|
| 0 | none | the other 32 mercs; walk-in enemies (0x306BC) | none | - |
| 1 | **informer** | Gary, Beth, Bud, Ears, Hurl, Weasel, Lance, Carp | ComplainPick? 0x45010 picks only a value-1 merc to tell you the other mercs' A.I.M. rate complaints (PST 7 intro, PST 8..11 "MEMBER is thinking about leaving..."). PayMercs? 0x44740 skips values 1 and 7: they never run off with the team's cash. | Bio Gary: he reports what the rest of the team thinks and plans; Beth: informs on teammates without guilt; Hurl: he cannot keep a secret; Carp: he passes on all the team gossip. PST 7 has text only for these mercs (the speaker asks you to keep the source secret). |
| 2 | **forgetful** | Larry, Moses, Bernie, Pops, Kaboom | StepStart 0x1A46C (step 7): the merc can stop a walk and say DAY 13; in combat the stop costs Random(AP) + 1 AP. PlaceMercOnTile 0x2B380: AI attitude = Random(5) (like 6). | DAY 13: the merc forgot the order, or where the walk was to end. Bio Moses: poor health and a bad memory; Kaboom: needs somebody to look after him more than he needs a leader. |
| 3 | **relentless** (strategy guide trait **OverEnth**) | Screw, Reuban, Fidel, Leech, Skitz | MoveMercTo 0x1C608 and UseItemAt 0x1D9B8: while the last target (+0xCE) is alive (and +0x1D5 > 0, loaded gun, for the move) the merc refuses the new order with DAY 8. TakeDamage 0x392FC keeps the last target (+0xCE) when hit. StartAttack? 0x5ABE0: no friendly-fire DAY 8 from it. StepNoise 0x19A6C: quietness - 10 (louder steps; enemies with attitude 5 too). PlaceMercOnTile: attitude = 5. Profile +0x2F = 3: never picked by CorpseGrudge? 0x46548 or FireGrudge 0x50B50; AimScreen 0x2011C answer 8 hires it anyway; DayEndMercUpdate? 0x43F54: the night kill of the hated merc (Hate and the night, below). | DAY 8: the merc refuses, because the fight with the present target is not over (five wordings; one merc thinks the target still breathes). Other mercs' DAY 8 is the friendly-fire line, e.g. Needle wants the accident kept out of his file. Bio Screw: he holds a medal for persistence; Leech: he is hard to get rid of. |
| 4 | **nervous alone** | Speck | ActiveFrame 0x1B9D4: when the nearest merc is more than 5 tiles away and flag 0x22A0FF (`alone_warned`) is clear: DAY 4 once. PlaceMercOnTile: attitude = 0. DAY 4 is not only the alone line: FireSectorTrigger 0x19F30 (asm 0x19F49 `mov edx, 4`; sector trigger tiles, CheckSectorTileTriggers 0x19FA0) and the mine sense of StepStart send DAY 4 for any merc (they suspect the place or a trap), so Speck says his "vulnerable" line next to the team on such a tile (#84, original behaviour; smoke trap_sense). | DAY 4 (Speck): he feels exposed and asks for support. Bio: a nervous merc from Manhattan. |
| 5 | **cannot swim** | Hitman, Turtle, Sparky, It | Drown? 0x3843C: drowning damage x2. FatigueScale? 0x32AD8: fatigue x5 when swimming. | DAY 10: each of the four says that he cannot swim, or calls for help as he sinks. Bio Sparky: he cannot swim; Hitman: he does not float well; It: his nickname in the water is a stone. |
| 6 | **poor shot** | Needle, Eli, Wally | StatPractice 0x62A68: marksmanship gain chance x 1/5. PlaceMercOnTile: attitude = Random(5). | Bio Eli: he shoots badly and will not get better; Needle: an eye that drifts stops his progress with guns; Wally: he had enough time to become a better shot, but did not. |
| 7 | **native** | Hector (A.I.M. profile 32) and the 4 native guides Elio, Hamous, Juan, Wahan (profiles 60..63), all by profile byte; guards 0x2B7DC and tappers 0x2BB90 by code | PayMercs? skips it. FatigueScale? divides the factor by 5. | Profile byte: `python3 -c "b=open('rom/EDT/NEWPROF.EDT','rb').read(); print([p for p in range(64) if b[p*90+0x2F]==7])"` prints [32, 60, 61, 62, 63] (rom and the 1.13b file are equal; Insert #14866). Bio Hector: he comes from Venezuela, so he knows this kind of land. Guide records 60..63 hold "Native # 1..4". |
| 8 | **quits after a kill** | Biff | RaiseReason 0x44634 returns 3 when the merc has a kill (+0x1D9 != 0): the morning prompt has him leave with PST 3. RaiseSalaryPrompt? 0x448A8: when he leaves with a kill, his wisdom becomes 0. PlaceMercOnTile: attitude = 0. | PST 3 (Biff): he killed a person today, cannot go on, and leaves A.I.M. for ever. Bio: he is nervous and does not want to be a mercenary. |

Notes:
- PlaceMercOnTile 0x2B380 uses the value only when medical <= marksmanship (orders = 4); the attitude rules above are for that case.
- RaiseReason reason 3 is also the bad-day reason; the quote shown is PST 3 for every merc.
- The names are player words for the proved behaviour. A new rule found later goes into the row of its value.
- Names on screen (Insert #14616 / #14622, the maintainer 2026-11-28): the port shows the strategy guide names (s012 legend,
  s015 Trait column): 1 Snitch, 2 Forgets, 3 Over-Enthusiastic (guide OverEnth), 4 Nervous, 5 Non Swim, 6 Bad Shot,
  8 Wimpy Conscience (guide WimpCon). Only the new-traits mod `merc_perks` renames them: Informer, Forgetful,
  Relentless, Nervous Alone, Cannot Swim, Poor Shot, Quits After a Kill. One name at a time (perks.rs RETAIL_TRAITS,
  MOD_RETAIL_NAMES, retail_name; the TRAIT stat row uses the guide short forms OVERENTH / WIMPCON: perks::short_name).
- Row 3, port mod `fixed_perks` (extra X10, Insert #14269 / #14271, default off): retail trap 1 = a jammed (+0x01 < 0) or
  broken (+0x02 < 10) gun keeps the lock until the target dies; trap 2 = a swap to a non-gun item ends it at once; the
  target is the tile +0xD0, so any soldier on that tile (an own merc too) holds it. The mod lock (ai::relentless_lock_mod)
  needs a gun that fires, follows the soldier shot at and needs the merc's own sight; while it holds, hand entries 0/1
  refuse every strip and inventory screen move with DAY 8 and draw dark (ai::perk_hands_locked). Own sight (Insert
  #15215, the maintainer 2026-11-30): the Sight check steps 1-4 from the merc to the target now (sightings.rs `perk_sees_now`:
  the merc sighting's range table, old flag, distance and Sight line arguments; walls, brush and range count, a
  friend's sight does not), cached per merc each frame and at each move gate / hand click (ai::perk_sight_refresh:
  one Sight line per merc with a target). Before: sight byte +0x112 + target = 1 AND the team "visible" count +0x9C
  > 0, which held behind a wall when a friend saw the target.
- Row 3, Knife / Combat Knife (types 0x0F / 0x10, JA.EXE item names 0x96BD0): MoveMercTo 0x1C6F9 locks them only at
  TileDistance 1 AND the same TileColPx AND TileRowPx (= the same tile), so never. `fixed_perks`: a knife locks while
  the target is next to him (distance 1 or less, diagonal too). Not proved: the coder may have meant "next to in a
  straight line" (col OR row); the mod takes the plain reading.
- Row 4, `fixed_perks` (Insert #14274 fault 1): NearestMerc 0x1AAF0 makes its hp 15+ / +0x182 / +0x138 tests on the
  nervous merc himself, never on the other merc, so a dying merc (hp < 15) or an out-of-play / dead slot (tile 0xC41)
  counts as company. The mod (ai::nearest_merc_mod) counts only mercs that pass those tests, never the own slot.
- Row 8 (Insert #14274 fault 3, finding, no change): RaiseReason step 3 (bad days >= p+0x38; Biff's limit is 5 in
  NEWPROF.EDT) also returns 3, and raise_ask shows PST quote = reason, so Biff with 5 bad days and no kill says PST 3
  "I KILLED A MAN today!". PSTQUOTE.EDT has no bad-day line for Biff (0..6: 1 deaths, 2 turnover, 3 kill, 4 pay,
  5 grudge, 6 hate) and no generic merc row, so `fixed_perks` keeps it. RaiseSalaryPrompt wisdom = 0 at his leave:
  he leaves, harmless.
- `defs/types.toml` keeps the field name `b19C` (Ghidra, tools and the port use it); its comment points here.

## Mod `merc_perks` (#76, Insert #14316)

Default off (off = the retail rules). Set: #76 c14294 (LOCKED); numbers: #76 c14451 (provisional claude pick), each
one constant in port/ja1logic/src/perks.rs.
- Relentless (row 3, slice 1, built 2026-11-28): with `merc_perks` on, the lock uses the `fixed_perks` rule
  (ai::relentless_lock_mod, perk_target, perk_hands_locked) even when `fixed_perks` is off: `perks::lock_rule_mod`.
  ShotAP (attack.rs shot_ap, library op 45) of a relentless merc whose lock holds, at the tile of the locked soldier
  = retail value - 1 (RELENTLESS_SHOT_CUT), at least 1. Proof: ai.rs test relentless_shot_cut, smoke step merc_perks
  (DAY_fight48d: second shot 5 AP with the mod, 6 AP without).
- Nervous alone (row 4, Speck, slice 2, built 2026-11-28): "alone" = ai::nearest_merc_mod > 5 (ALONE_DIST; the DAY 4
  distance, only mercs who can act count). While alone: Max AP (strength.rs max_ap, after the floor of 8) + 2
  (ALONE_AP); Spend AP step 3 (and the aim preview's preview_tire) scaled tire x 3 / 2 (ALONE_TIRE). Proof: ai.rs test
  nervous_alone_ap_and_tire, smoke step merc_perks_alone.
  Insert #14657 (2026-11-28): the bonus needs 2 turn ends alone in a row (ALONE_TURNS). perks.rs keeps a count per
  merc slot (0..2): at each New turn before step 12 (the AP refill that reads Max AP) a nervous merc alone now gets
  + 1, else 0; at every AP spend of any merc each nervous merc not alone now goes to 0 (a friend who walks past resets
  it). Bonus = alone now AND count 2 (perks::alone_active; perks::alone_now = the distance test). Real time: the same
  rule on the turn clock's New turn (every 20 s, 100 x faster under Time compression), so 2 turns = about 40 s. The
  DAY 4 line and alone_warned stay retail (instant); the ALONE mark keeps "no friend within 5 squares now". Save:
  the side file `<save>.FND` version 2 (perksave.rs) holds the 8 counts; an old save or no side file loads 0; a new
  game clears them. Proof: ai.rs test nervous_alone_count, perksave side_round_trip, smoke merc_perks_alone (AP 16 /
  18 after 1 / 2 key D vs 16; step fatigue 5 after 1 turn, 10 vs 7 after 2 Time compression turns; QUICK.FND restart).
  Insert #17212 (2026-12-27) replaces the instant Rank II, the line and the mark of the lines above: perks::alone_active
  (sector not safe, alone now, count >= 2 at Rank I or 1 = STEADY_TURNS from Rank II) is the one test for Max AP, tire,
  DAY 4 (update.rs ActiveFrame step 3) and the ALONE mark (panel.rs own_marks). Safe = perks::alone_safe:
  sector_state byte 0 bit 0 set and byte 1 = 0; New turn and an AP spend there set the counts to 0. The New turn that
  starts a fight counts as a turn end (it refills AP). alone_warned: mod on = cleared at the day start
  (sector.rs enter_sector), not at each hour (clock.rs step 3). A trap-sense DAY 4 does not touch the flag. Proof: units
  nervous_alone_safe_sector_and_line, alone_line_once_a_day, own_marks_each_test; smoke merc_perks_alone, _speck.
- Bastion (Turtle, profile +0x179 = 48, slice 3, built 2026-11-28): Max AP after the floor of 8 (and after the alone
  bonus) + 1 if a body armour 0x2D..0x30, helmet 0x23..0x26 or vest pocket 0x31 is worn (any condition) + armour x 8 /
  95 (strength.rs armour, 0..95). Floor case: 8 / 9 / 17 (bare / helmet at condition 0 / full kit). Proof: ai.rs test
  bastion_max_ap, smoke step merc_perks_bastion (full kit + 9 AP after key D, bare + 0).
  Insert #14879 (2026-11-29): curve = worn + isqrt(armour x BASTION_CURVE.0 / BASTION_CURVE.1) (64 / 95): armour 0 / 5
  / 20 / 25 / 50 / 75 / 95 -> Max AP 8 / 10 / 12 / 13 / 14 / 16 / 17 at the floor of 8. Dug In: perks DUG_STEPS, 2
  bits per merc slot (stepped this turn / last turn); update.rs walk step 3a (the SPEND_AP of a tile change) sets
  this turn's bit; turns.rs New turn (turn based and real time) moves it to last; ja1_enter_sector and the combat
  start (update.rs) set last. shot_ap (op 45, after Quick Draw): Turtle, weapon class not 4, no bit set = ceil(b x 3
  / 4), at least 1 (throw_ap is apart). Side file `.FND` version 4 keeps the bits; older files load as stepped.
  Proof: ai test bastion_max_ap (basic kit 13), perks test dug_in_rules, perksave side_round_trip; smoke
  merc_perks_bastion (basic kit + 5 AP), smoke merc_perks_dug_in (aim number at enemy 43: 7 stood still vs 9 after a
  step, a .FND with Dug In bytes 0 / 3; another merc's walk keeps the cut; one step of his own = full cost). The aim
  number also holds the turn AP when he must turn first.
- Knife Surgeon (Raffi, profile 28, slice 4 part 1, built 2026-11-28): with a knife 0x0F/0x10 in hand, ShotAP (the
  blow AP) x 3 / 4 rounded up, at least 1 (KNIFE_AP; 6 -> 5, 7 -> 6), and MeleeChance's attacker term (attack.rs
  skill) = (agility x 3 + dexterity + maxhp + level x 10) / 6 instead of dexterity x 3 + agility. Proof: ai.rs test
  knife_surgeon_ap_and_chance, smoke step merc_perks_knife (dexterity 20: 51 % vs 41 % at Larry).
- Knife Surgeon part 2 (built 2026-11-28): with the knife in hand the walk costs the step total x 3 / 4 rounded up.
  Path AP (update.rs path_ap_marks: the price, and walk_ap = the first step) uses perks::knife_walk_total; each step
  pays perks::knife_step_ap, which keeps a credit in quarter AP per slot (0..3, side data, not in the save) from the
  walk order (op 29 Walk to resets it), so the steps sum to the rounded total; the step start AP test looks at the
  same price without moving the credit. StepNoise: quietness + 5 (KNIFE_QUIET, at most 255) after the relentless cut.
  Proof: perks test knife_walk_sums_to_the_total, update test step_noise_knife_surgeon_quiet, smoke merc_perks_knife
  (1317 -> 1093: 7 AP vs 9).
- Blast Proof (Kaboom, profile 50, slice 5, built 2026-11-28): BlastTile step 6, fx 4 (kinds 2 / 3: grenades, mines,
  charges): a merc record (slot < 8) with profile 50 takes damage / 10 rounded down (BLAST_DIV; 42 -> 4) before
  TakeDamage and the armour wear; a damage of 0 skips TakeDamage, so step 9 gives the hit reaction with stun 0. Stun
  and gas (fx 6) stay retail at Rank I. Proof: perks test blast_proof_tenth, smoke merc_perks_kaboom (grenade: 4 vs 42).
  Ranks (Insert #14893 part 1, perks::gas_rank): on fx 6 (kinds 4..9), after step 3 (ring cut), Rank II halves dmg
  and stun (rounded down, before the mask cuts of steps 6 / 7); Rank III returns there (no practice, turn, damage,
  stun, cough, +0x1DB / +0x1C1 / +0x1C4, hit reaction). Proof: ai test kaboom_gas_by_rank, smoke merc_perks_kaboom.
- Pacifist (Biff, profile 26, slice 6, built 2026-11-28): Chance to hit (aim.rs chance_to_hit, before the clamp of
  step 12) + 10 (PACIFIST_HIT) for a merc record with profile 26. TakeDamage with attacker a = Biff: after step 5 (hit
  location) the damage is at most health - 1, at least 0; step 16 writes the last attacker +0x1DA = 0x40, so Death
  step 13 adds no kill to anyone. The retail rule of step 7c stays: an enemy record below 15 health drops to 0, so a
  hit of his can still end an enemy, but that death is no one's kill. Proof: perks test pacifist_rules, smoke
  merc_perks_biff (chance 83 vs 73; enemy at health 5 dies: kill count 0 vs 1).
- Quick Draw (Tex, profile 23, slice 7, built 2026-11-28): a pistol (items 1..7) shot at a tile other than the last
  target +0xD0 (the retail "new target" of ShotApCost step 2) is a fresh draw: ShotApCost - 2 (DRAW_AP, at least 1)
  and Chance to hit + 15 (DRAW_HIT, before the clamp). A walk order (op 29), a hit taken (TakeDamage step 8) or a
  forgotten attack clear +0xD0, so they start a new draw too; a new turn alone does not. Proof: perks test
  quick_draw_rules, smoke merc_perks_tex (Beretta: 3 AP and 88 % vs 5 AP and 73 %).
- Pitcher (Wink, profile 7, slices 8a + 8b, built 2026-11-28): ThrowChance step 3 and Throw aim step 7: reach + 30
  world units (PITCH_REACH) after the energy cut; ThrowChance + 10 (PITCH_HIT) before the clamp. A rock that hits a
  soldier (projectile impact step d, blast kind 1) deals Random(4) + 1 + dexterity / 10 (perks::pitch_damage). When
  his rock lands (step d or step 4a) and his main hand is empty, it goes back to the hand (item 0x5D, count 1,
  condition 100) instead of op 176 LAND_ITEM (shoot.rs rock_lands). Proof: perks test pitcher_rules, smoke
  merc_perks_wink (rock at enemy 43: 99 % vs 85 %; at enemy 41: 10 damage at dexterity 76, rock back in the hand).
  Round 2 (Insert #14744, #76): his rock calls op 110 with height 5000 (PITCH_HEIGHT; hit_location step 7 = head:
  helmet absorbs if worn, else damage + 50 % and the wisdom roll) in place of 2500 (torso, body armour), and with a
  7th argument -PITCH_BREATH = -3000: take_damage step 5 adds a fixed 3000 to +0x10C (30 % of full breath; not by d,
  so armour does not lower it; the maintainer 2026-12-16, before: 2 x the 1.13b cut). Pitch AP (rock or ball): the 1.13b throw
  AP x 3 / 4, 2 / 3, 1 / 2 at Rank I / II / III, rounded up (PITCH_AP_BY_RANK, same date). Other throwers and mod off pass the retail 6 arguments. Proof: tests
  pitcher_rock_head_breath, breath_cut_times; smoke merc_perks_wink at enemy 41: 15 health (head, d 10) vs 3 mod off;
  a Kevlar vest does not change the head hit; a Kevlar helmet stops it (condition 100 -> 99); breath +3370 vs +438.
  Baseball (Insert #14788, #76): mod item 136 = 0x88 (item 135 is the sector 0xB safe item), type row = the rock row
  with picture / sprite 136 (perks::ball_row; front-end art look A of c14746 appended to INV.DAT / SINV.DAT, text
  appended to INVQUOTE.EDT). perks::is_rock (0x5D, or 0x88 with the mod on) replaces the item tests of 0x5D (blast
  kind x2, flight kind 8, click throw branch x2, strength value, item box rows); the tile object 0x5D tests stay. The
  rules read 137 rows with the mod on (perks::item_types_len). Wink joins with one ball (join.rs give_ball, perks::BALL_PLACES since
  Insert #14895: the second hand 1, then the open vest pockets 7..11; never places 2..6, which take only their own
  item kinds; an old save with the ball in places 2..6 moves it there at load, perks::ball_place_fix); in his hand it deals pitch damage + BALL_DMG 2 and comes back as 0x88; another
  merc's ball lands as 0x88 (perks::landed_rock). The store (136 counts) refuses it; key E leaves it with the merc.
  Proof: tests baseball_rules, baseball_damage_and_landing, wink_joins_with_a_baseball,
  old_save_ball_leaves_the_eyes_place; smoke merc_perks_wink_ball, merc_perks_wink_join.
- Lab Rat (Larry, profile 12, slice 9a, built 2026-11-28): perks::lab_roll(day) = a splitmix64 hash of the day
  number (no game Random call); 1 day in 3 a dose: one of agility, dexterity, wisdom, medical, explosives, mechanical,
  marksmanship by Random(11) + 5 (hash bits), 60 % bonus (up to 100), else malus down to 85 % of the base rounded up
  (lab_delta). ja1_morning: the dose of day - 1 goes first (before PAYROLL_SHOW, so duties and stat changes see the
  base), the dose of today comes after the profile sync, only for Larry in the sector (his profile = his base then).
  No save bytes: the record holds the dose and the next morning takes it off by the same hash (record - dose keeps a
  critical-hit loss; a record equal to its profile byte holds no dose). Limits: a morning skipped between two days
  (an abort to the office) leaves the dose; a mod-off morning does not take a dose off. Proof: perks test
  lab_rat_rules, morning test lab_rat_dose_and_reset, smoke merc_perks_larry (DAY3 day 3: dexterity 54 -> 66).
  Slice 9b: the dose sets a line (process state, not saved) that he says at his next turn start in a sector
  (turns.rs start_turn after step 7, merc_message): DAY 29 for a bonus (base fallback; DG DAY 31 needs the DG text),
  DAY 30 "I'm fried, man..." for a malus; the next morning clears it. Smoke merc_perks_larry: sector 58, DAY 29.
  DG line (built 2026-11-28): `./t dgconvert` VERSION 2 writes DGALT/PERKS.EDT (Larry's DG DAY 31 record "Everything's
  A - O.K., man!") and DGALT/PERKS/12 (its DG voice as member 12DAY29.8); not DGALT slot 29, which holds the
  dg_voices map JA1 29 <- DG 20. With merc_perks on and those files in the game folder, dgvoice.rs overlay +
  voice_archive serve them for Larry's DAY 29, ahead of a dg_voices pick and whatever dg_voices says. Retail says
  DAY 29 only at the campaign end (won_quote): with the mod on, Larry says the DG line there too. Proof: unit
  larry_perk_line_from_the_converter_files, dgconvert --check, smoke merc_perks_larry (hand-written PERKS.EDT).
- Body Slam (It, profile 57, Insert #14659 + #14661 + #14664; Part B built 2026-11-28): perks::hard_to_drop.
  Take damage k 1 with the knock-down flag: It plays the plain 0x28 hit, no extra 4 AP, the flag goes (FOUND bit).
  k 4 (blast): no 0x2C / 0x2A picture (plain 0x28), no extra 4 AP, no END_TASK. BlastTile step 7: stun / 2 after the
  gas mask cut; step 9 hit reaction gets the cut stun / 300. Part A (bare hand as a knife, #14664) built 2026-11-28:
  perks::fist_hand + Ai::hand_item / hand_count (rules). Pictures (2026-11-28, grabs #76 c14686): the knife cursor
  pictures 150 / 118 / 169 become a front-end fist (cursor.rs FIST, fill colour of hand picture 148 / 119 / 167, edge
  0x6F); the knife frames 0x72..0x76 skip the blade (soldier.rs blade_mask: 8-connected groups of 2+ pixels 0xE3,
  0xE4, 0xE6..0xE8 that hold a 0xE6..0xE8; lone pixels stay, e.g. facing 1 frame 0x73 leg 0xE4).
- Lone Wolf (Wolf, profile 44, and Lynx, profile 9; both have no 1.13b trait, +0x2F = 0; Insert #14826, built
  2026-11-29): perks::lone_wolf_hit / lone_wolf_quiet with ai::nearest_merc_mod (the Nervous Alone distance: nearest
  merc that can act, health 15+, in play). Nearest > LONE_DIST (5) = alone: chance to hit + LONE_HIT (10) on every
  weapon (Chance to hit step 12, melee chance, throw chance; before the clamp, after Pacifist / Quick Draw / Pitcher)
  and walk noise value + LONE_QUIET (5, at most 255, next to KNIFE_QUIET). Nearest <= CROWD_DIST (2) = crowded: - CROWD_HIT
  (5). 3..5 squares: no change. Wolf next to Lynx: both crowded. No AP, morale or hate rule. Source of the name: the
  bios (Wolf "tracking down the enemy", Lynx "track down endangered species"); a mod name, not a 1.13b trait. Proof:
  perks test lone_wolf_bands, aim test lone_wolf_knife_chance, smoke merc_perks_lone_wolf.
- Native (row 7, the 4 native guides Elio, Hamous, Juan, Wahan = profiles 60..63 with +0x19C = 7; Insert #14868, built
  2026-11-29): perks::native_guide (mod on, personality 7, profile in GUIDES). Hector (profile 32), guards and tappers
  carry 7 too and get no new rule. Rule 1: the ground part of StepApCost (lib.rs step_extra; 2 = plain ground) above 2
  becomes 2 + ceil((extra - 2) x NATIVE_ROUGH) (1/2): 3->3, 4->3, 5->4, 6->4, 7->5, 8->5; base, doors, the wall 100 and
  the F68 water price stay (update.rs step_cost_of: the AP paid, Path AP = the cursor number, swap places, move_ap).
  SPEC GAP (not seen: a mod rule, the original has no guide cut): Find path keeps the retail prices, so the guide's route is the 1.13b route. Rule 2: the tire of a walk step
  onto a tile with extra > 2 x NATIVE_TIRE (3/4, truncated) before Fatigue scale; the 1.13b heat cut (weather_tire / 5)
  stays. Card text by merc_perks (the name "Native" is the same in both lists). Proof: perks test
  native_rules_and_card, update test native_guide_step_cost, smoke merc_perks_native (DAY_fight48d, brush path to
  1266: Path AP 15 vs 16, AP left 2 vs 1, fatigue 50 vs 72; plain ground equal).
- Display slice 1 (built 2026-11-28, perks::trait_names / trait_line): trait names = the mod name (table above) and the
  retail name of this table (Biff: Pacifist replaces "quits after a kill"; Turtle, Kaboom, Larry keep theirs). A.I.M.
  merc page: "Trait: NAME" / "Traits: A, B" at (81, 80), font 2, colour 0x29, the free row between the stats box and
  the text panel. Held quick card (#73 grow card): one `TRAIT  :` row per name. `perk_display` discover = "Trait: ?" /
  one "?" row until the trait fired (Discover below), off = nothing. Proof: perks test trait_lines, smoke merc_perks_aim and
  merc_perks_card.
- Display slice 2, colour rule of Insert #14330 (built 2026-11-28, held card only): blue = tactical palette 160
  (81, 195, 251; panel::STAT_BLUE beside red 194). Larry's dose (perks::lab_dose_now: today's lab_roll stat where the
  record differs from his profile by exactly the dose): the stat number blue (bonus) or red (malus) and a row
  `DOSE   :` "DEXTER UP 12" / "DEXTER -9" (font 0 has no '+' glyph). With `stat_tips` on, a perk part of max AP
  (AP per turn - the floored step 4 of ja1_stat_penalty) makes the AP/TURN number blue and adds `BASTION:` (Turtle)
  or `ALONE  :` "AP UP n". Base: the dose is read against the profile, so the #73 morning copy (taken after the
  morning, dose included) needs no change. Proof: perks test trait_lines, smoke merc_perks_card (Larry 54 -> 66
  blue, Turtle in armour AP 16 -> 20 blue).
- Display slice 3 (built 2026-11-28; layout Insert #14873 + #14881, 2026-11-29): the trait header "Trait:" /
  "Traits:" (0x29) + the names (0x27) is line 1 of the A.I.M. text panel (8, 93), font 2, on the BIO and TRAIT
  views; the bio moves to y 104 (no header = the 1.13b y 93). The GEAR / BIO button cycles BIO -> GEAR -> TRAIT ->
  BIO (labels GEAR / TRAIT / BIO = the next page) when the merc has a TRAIT page (aim.rs has_trait_page: header
  shown and a name other than "?"); else 1.13b's BIO <-> GEAR. AIM_VIEW keeps view 2 across mercs (a merc with no
  TRAIT page shows BIO, label GEAR). TRAIT page: per trait "Name:" (0x27) + perks::trait_card (0x29) from y 104,
  4 px between cards, rows to y 158. The 500 ms hover card is gone. Proof: aim tests view_cycle +
  trait_header_fits, smoke merc_perks_aim.
- Discover (built 2026-11-28, perks::FOUND): per profile a mod bit and a retail bit, set once the trait fired
  with the mod on. Sites: each mod rule predicate; the trait quotes (sighting merc_message: forgetful DAY 13,
  relentless DAY 8, nervous alone DAY 4, cannot swim DAY 10, Larry DAY 29 / 30); informer = ComplainPick tells a
  complaint (complain.rs pick, PST 7..11 said); poor shot = the marksmanship practice cut ran (practice.rs step 4,
  claude pick: no quote of its own); quits after a kill needs no site (Biff's Pacifist replaces it with the mod on).
  A load ORs in the bits of the save's side file `<save>.FND` (ja1front perksave.rs: `JA1FND`, version, FNV-1a of
  the save bytes, 128 FOUND bytes; written by every save writer beside the .DGM file), a new game clears them.
  Proof: units poor_shot_found, informer_found, perksave side_round_trip; smoke merc_perks_larry (QUICK.FND keeps
  LAB RAT over a program restart).
- Tex's draw row (built 2026-11-28, screen::trait_rows): once Quick Draw shows by name, a `DRAW   :` row on the held
  card and the inventory tip: READY when +0xD0 = 0xFFFF (no last target), SPENT when a last target is held (a shot
  at it gets no draw bonus). No colour (a cost cut). Proof: unit tex_draw_row, smoke merc_perks_tex.
- Trait card on the held stat card: built 2026-11-28 (b0c0563e). Larry's DG DAY 31 bonus line: built 2026-11-28.
- Concussed (Insert #14780, built 2026-11-29, every merc): HitLocationDamage step 7 (head, height >= 5000), when the
  helmet did not stop the hit (`a == 0`) and the target is a merc (slot < 8): after the retail wisdom roll
  (`stat_loss(0x18D, d)` and its message) one more roll `random(100) < min(2 x d, 50)` (d after the + 50 %;
  CONC_PCT_PER_DMG, CONC_MAX). A hit sets the end day of the PROFILE (+0x179) to today + 2 (CONC_DAYS): the state
  holds while `day < end` (gone at the second morning); a re-hit sets it again (no stack). Death (MercDies step 2)
  and FIRE clear it. +0x19C is not written (one personality byte: Nervous etc. stay). WalkStep step 7 (Forgetful):
  `perks::forget_roll`: personality 2 or concussed runs the rule; roll 1 in 15, a Forgetful merc concussed 1 in 8
  (CONC_FORGET_1IN); quote, stop and AP loss retail. Mod off: the same random() stream (no extra roll, the Forgetful
  test order is the retail one). Port state in the side file `<save>.FND` version 3 (128 end days, u16 LE; an
  older file loads as none). Show: the head-hit box (loss_pass) gets " NAME has a concussion!" after its text (at
  least 2000 ms); card + inventory tip: red rows `TRAIT  : CONCUSSED`, `DAYS   : N` (show and discover; off: none);
  the tip text "Concussed". Proof: units concussion_rules, concussion_roll_after_wisdom_roll, side_round_trip;
  smoke merc_perks_concussion.

- Trait ranks (Insert #14891, slice 1 built 2026-11-29): perks::rank_of(profile, level) = 1 + clamp(level - start,
  0, RANK_MAX - 1), start = profile +0x44 of EDT\NEWPROF.EDT (perks::start_levels_set at each world load,
  world.rs edt_records; 0 = unknown = Rank I); mod off = 1; rank_rec reads soldier +0x179 / +0x192. Per-rank tables:
  DRAW_HIT_RANK (aim.rs chance_to_hit), PACIFIST_HIT_RANK (same place), SLAM_HIT_RANK (attack.rs melee_hit_chance,
  fist), LONE_HIT_RANK (perks::lone_wolf_hit, the alone value only), Bastion: DUG_HIT_RANK (aim.rs, Ai::dug_in_shot
  = hand item 1..0x10 not class 4) and perks::dug_in(slot, profile, level, knife) with only DUG_STEP_NOW at Rank III.
  Proof: units rank_by_levels_gained,
  trait_start_levels_from_newprof (ja1front: the 16 start levels of the Insert), fist_chance_plus_slam_hit and
  lone_wolf_knife_chance (rank cases); smoke merc_perks_tex and merc_perks_biff (level poked to 2 and 3), dug_in_rules (Rank III), smoke
  merc_perks_dug_in (Rank II + 10).
  Slice 2 (2026-11-29): PITCH_REACH_RANK (perks::pitch_reach: attack.rs throw_chance_far step 3 and update.rs throw
  aim step 7), BALL_DMG_RANK (pitch_damage_of, shoot.rs projectile impact), KNIFE_HIT_RANK (attack.rs
  melee_hit_chance after the 1..99 clamp, at most 99), KNIFE_QUIET_RANK (update.rs step_noise), LAB_BONUS_RANK
  (perks::lab_roll_rank; morning.rs lab_rat takes the rank per Larry record: the level step comes after the
  start-of-morning take-off, so a dose comes off with the rank that gave it). Display: perks::rank_label (RANKED_TRAITS
  only) + trait_card_rank on screen.rs trait_rows, panel.rs trait_tip_texts (rank_rec) and the A.I.M. TRAIT page
  (rank_of(profile, profile +0x44)). Proof: units pitcher_reach_by_rank, baseball_damage_by_rank, knife_surgeon_ap_and_chance
  (rank part), step_noise_knife_surgeon_rank, lab_rat_bonus_by_rank, trait_page_fits_every_rank, trait_text_length_guard
  (ranks II / III); smoke merc_perks_tex (Rank II tip text). RELENTLESS_HIT_RANK (aim.rs chance_to_hit before the
  Lone Wolf term: merc slot, attitude 3, rank >= 2 first, then relentless_locked + perk_target tile == shot tile; Rank I
  makes no lock test and no TILE_DIST call); unit relentless_hit_by_rank. A smoke cannot read it: the `aim chance`
  line prints once per run and the lock needs an earlier shot.
  Speck (personality 4, profile 35 only): STEADY_RANK 2 = perks::steady_alone (count STEADY_TURNS 1, repair p x HANDS_REPAIR, Insert #17216;
  turns.rs spend AP skips alone_tire), HANDS_RANK 3 = perks::steady_hands (duties.rs repairs after
  the tool kit factor): doors.rs door_fx lock pick and usetile.rs use_special keep their Random call but skip the wear.
  rank_label renames "Nervous Alone" (Steady Alone / Steady Hands, no number). Units steady_alone_by_rank,
  steady_hands_kit_wear (door and safe), steady_hands_repair. Insert #17220 (Rank III, alone or not): attack.rs hands_shot
  (merc slot, weapon item 1..0x10 of class not 4) = + HANDS_HIT 10 in chance_to_hit before the clamp, and one_shot_ap -
  HANDS_AP 1 (at least 1) when guns::pose gives 8..=0xE; burst_ap stays. Unit pellets.rs steady_hands_shots, smoke
  merc_perks_speck.

## OverEnth = relentless (the strategy guide's name)

The 1995 strategy guide (docs/guide/md/s012.md, not in this repository; Chart 1 legend) names value 3 **OverEnth**: "Merc refuses to move
once he has fired at a target until that target is dead. He may also threaten to kill another merc or attempt to
during the night if they remain on the same team." Chart 1 (s015.md) gives OverEnth to the same five mercs as
profile `+0x2F` = 3 (Fidel, Screw, Leech, Skitz, Reuban). The first sentence is the MoveMercTo / UseItemAt rule of
row 3 (DAY 8). The second sentence is the night rule below. the maintainer saw the first rule in the port with Fidel
(issue #26, comment 11028).

## Hate and the night

Profile bytes `hates` `+0x3A` and `toHate` `+0x3C` (99 = none). Initial values (rom/EDT/NEWPROF.EDT): Beth, Fox,
Wolf hate Pops; Lynx hates Smoke; Vicki hates Lance; Rusty hates Weasel; Stella hates Hurl; Wally hates Fox; Skitz
hates Sparky. Screw will hate Bob, Reuban Ivan, Fidel Hurl, Leech Skitz. LoadGame and FixNewProfiles? 0x503F8
give Stella (41) `hates` = Hurl when it is 99.

1. Night (DayEndMercUpdate? 0x43F54, strategic.md Strategic screen opening step 4b), each team merc in random
   order: when `hates` = 99 and the `toHate` merc is in the team: `hates` = `toHate`.
2. Morning (HatedCheck? 0x44C10, strategic.md A disliked merc in the team): when the `hates` merc is in the team:
   `toHate` = `hates` and the merc says PST 6, an ultimatum: the hated merc leaves the island before
   the next morning, or the speaker leaves the team (Vicki). The OverEnth mercs threaten to kill the hated merc:
   Screw (about Bob, with midnight as the limit), Reuban (Ivan, tonight), Fidel (Hurl), Leech (Skitz) and Skitz
   (Sparky).
3. Next night: when `hates` = `toHate` and that merc is still in the team: an OverEnth merc (profile `+0x2F` = 3)
   kills that merc: the hated merc leaves the team with `hpMax` 0 and counts as a merc death (accounts +0x00). Any other
   merc leaves the team instead (accounts +0xA0, resignations). The guide (s012.md, Hates) says a "*" after the name means he "will kill him". Both show the
   status line "<nickname> seems to have disappeared!" after guide speech 0x98.
4. Merc leaves 0x50618: when `toHate` ≠ 99 and `toHate` = `hates`: `hates` = 99 (the ultimatum is forgotten; on a
   new hire step 1 starts again).
5. A.I.M.: MercRefusalReason 0x219CC answers refusal 8 while the `toHate` merc is in the team (guide "To Hate":
   "If not already on the team, they will not hire on").

The guide chart's Hates / To Hate columns do not match the NEWPROF bytes for every merc (the chart puts Fidel's Hurl
under Hates and Skitz's Sparky under To Hate); the game uses the bytes. Diff test: stratopen_diff (fuzzes `+0x2F`,
`+0x3A`, `+0x3C`; mirror and --port), complain_diff (HatedCheck?). Asm check 2026-11-17: 0x4402A
`cmp byte [ebx+0x2f], 3` picks the kill branch; 0x4408B..0x44099 g_mercDeathsTotal + 1.
