# New traits

This page is for players of the mod **New traits**. It gives every rule and number of each trait, merc by merc.

**Setup:** tab CAMPAIGN, row **New traits** (`merc_perks = on` in ja1.cfg). Off by default.

With the mod off, the mercs have the traits of 1.13b, as Sir-tech made them. With the mod on:

- 21 mercs get a new trait of their own. Most new traits have a good side and a downside.
- Three 1.13b traits get a new rule, and the others get a clearer name.
- A new rule, **Concussed**, can hit every merc.
- Most traits grow stronger as the merc gains levels (**ranks**, below).

The numbers are not final. A later balance pass can change them.

On this page:

- [How to read this page](#how-to-read-this-page): to hit, AP and ranks.
- [The new traits, merc by merc](#the-new-traits-merc-by-merc): the 21 mercs with a trait of their own, and Leon of the
  DG mercs.
- [1.13b traits with a new rule](#113b-traits-with-a-new-rule): Relentless, Nervous Alone, Native.
- [1.13b traits with a new name only](#113b-traits-with-a-new-name-only).
- [Rules for every merc](#rules-for-every-merc): Concussed and throw practice.
- [Joke traits](#joke-traits): Evil Eye, Murderer, Prankster.
- [How the traits show](#how-the-traits-show): the setup row **Traits**, ranks and colours.

| Merc | Trait | Merc | Trait |
|---|---|---|---|
| Beth | [Eager Student](#eager-student-beth) | Lynx | [Lone Wolf](#lone-wolf-wolf-lynx) |
| Biff | [Pacifist](#pacifist-biff) | Needle | [Lazarus](#lazarus-needle) |
| Boss | [Fix the Unfixable](#fix-the-unfixable-boss) | Raffi | [Knife Surgeon](#knife-surgeon-raffi) |
| Bud | [Brown Noser](#brown-noser-bud) | Sam | [Old Hand](#old-hand-sam) |
| Doc | [Triage](#triage-doc) | Smoke | [Smart Charges](#smart-charges-smoke) |
| Ears | [Big Ears](#big-ears-ears) | Sparky | [Sibling Rivalry](#sibling-rivalry-gary-larry-sparky), [Roach Motel](#roach-motel-gary-larry-sparky) |
| Gary | [Roachburn Blood](#roachburn-blood-gary), [Sibling Rivalry](#sibling-rivalry-gary-larry-sparky), [Roach Motel](#roach-motel-gary-larry-sparky) | Tex | [Quick Draw](#quick-draw-tex) |
| It | [Body Slam](#body-slam-it) | Turtle | [Bastion](#bastion-turtle) |
| Jimmy | [In and Out](#in-and-out-jimmy) | Vicki | [Competent](#competent-vicki) |
| Kaboom | [Blast Proof](#blast-proof-kaboom) | Wink | [Pitcher](#pitcher-wink) |
| Larry | [Lab Rat](#lab-rat-larry), [Sibling Rivalry](#sibling-rivalry-gary-larry-sparky), [Roach Motel](#roach-motel-gary-larry-sparky) | Wolf | [Lone Wolf](#lone-wolf-wolf-lynx) |
| Leon (DG mercs) | [Papa Roach](#papa-roach-leon) | | |

## How to read this page

- **To hit** numbers are added to the chance to hit, before the game limits the chance to 1..99.
- **AP** = action points. "Rounded up" means a cost never drops to 0 by the rule.
- **Rank I** is the trait when the merc joins. **Rank II** comes after 1 level gained, **Rank III** after 2 or
  more. A level lost drops the rank again. On the A.I.M. page, the rank follows the merc's level there.
- "He keeps X" means the merc still has his 1.13b trait X next to the new one.

## The new traits, merc by merc

### Knife Surgeon (Raffi)

Raffi is deadly and quiet with a knife in his hand.

- With a knife in his hand, knife attacks and walking cost 3/4 of the AP (rounded up).
- With a knife in his hand, his steps are 5 points quieter.
- His knife hit chance uses agility x 3 + dexterity.
- **Rank II:** + 10 to hit with a knife in his hand.
- **Rank III:** his steps are 10 points quieter in all.
- With a knife in his main hand and a first aid kit or medical kit in the other hand, his knife hits do 25 % more
  damage.
- With no armour at all (no helmet, no body armour, no Shielded Vest), rough ground costs him the Native price: the
  extra AP over plain ground is halved (rounded up).
- With no vest in the vest place (no pocket vest, no Shielded Vest), each swim step costs half the AP (rounded up, at
  least 1). Body armour and a helmet do not stop this. No other merc swims this fast, but without a vest he has no
  vest pockets.

### Bastion (Turtle)

Turtle turns heavy armour into action, and shoots best when he holds his ground.

- Armour gives him AP: + 1 for any armour, and more for better armour. Examples: no armour 8 AP, basic helmet
  and Kevlar vest 13 AP, a full kit 17 AP.
- **Dug In:** his gun shots cost 1/4 less AP (rounded up) when he did not walk this turn or last turn. Turns,
  posture changes and shots are not walks. A sector entry or the start of a fight counts as a walk.
- **Rank II:** Dug In shots also get + 10 to hit. While he is Dug In with a helmet and body armour both on, each
  armour piece that a hit reaches stops 5 % more (rounded up).
- **Rank III:** Dug In needs only "no walk this turn".
- He keeps Cannot Swim.

### Quick Draw (Tex)

Tex is fast with a pistol on a new target.

- His first pistol shot at a new target costs 2 AP less (at least 1) and gets + 15 to hit.
- A walk order, or a hit that he takes, gives him a new draw.
- **Rank II:** + 20 to hit on the draw shot. **Rank III:** + 25.

### Pacifist (Biff)

Biff hits fresh enemies well, but he never kills.

- + 20 to hit an enemy with full health.
- His chance to hit falls as the enemy loses health. At 15 health it is 0. An enemy at half way between full
  health and 15 gives him half his chance.
- His hits never take an enemy below 15 health (the game kills an enemy below 15). They never take a merc below 1.
  No death counts as his kill.
- This trait takes the place of his 1.13b trait Quits After a Kill: he never gets a kill, so he never quits.
- **Rank II:** + 25 to hit. **Rank III:** + 30.

### Blast Proof (Kaboom)

Kaboom shrugs off explosions.

- A blast does 1/10 of its damage to him (rounded down).
- **Rank I:** a stun grenade takes half the breath. Gas works on him as in 1.13b.
- **Rank II:** gas and stun grenades do half their stun and half their damage.
- **Rank III:** blasts, gas and stun grenades do not affect him at all: no damage, no stun, no cough.
- He keeps Forgetful.

### Pitcher (Wink)

Wink is the team's throwing arm.

- His throws go 3 squares farther and get + 10 to hit.
- A rock or ball throw costs 3/4 of the AP (rounded up), so he can throw twice a turn. A grenade costs the normal AP.
- A thrown item that does not explode hits for 1 to 4 + dexterity / 10.
- A rock that he throws comes back to his empty hand. His rocks and balls aim for the head and knock the wind out of
  the target: each hit takes 30 % of full breath. A helmet does not lower the breath loss.
- He starts with a **baseball**: + 4 damage when he throws it. Any merc can throw a baseball like a rock, and it
  lands as a baseball.
- **Rank II:** throws go 4 squares farther. A rock or ball throw costs 2/3 of the AP. His baseballs become
  **worn baseballs** (+ 4 damage).
- **Rank III:** throws go 5 squares farther. A rock or ball throw costs 1/2 of the AP, so he can throw 3 times a
  turn. His baseballs become **spiked baseballs** (+ 12 damage).

The balls change at the morning when his rank goes up, but only the balls in his hands and vest pockets. A ball on
the ground or with another merc stays as it is.

### Lab Rat (Larry)

Larry's experiments change him from day to day.

- On 1 morning in 3, one of seven stats changes by 5 to 15 points for that day: agility, dexterity, wisdom,
  medical, explosives, mechanical or marksmanship.
- The stat goes up 6 times in 10 (never above 100), else it goes down (never below 85 % of his normal value).
- He says a line about it at his next turn. The changed stat shows in blue.
- **Rank II:** up 7 times in 10. **Rank III:** up 8 times in 10.
- With [Roach Motel](#roach-motel-gary-larry-sparky) the stat goes up more often: 8, 8.5 or 9 times in 10 by his rank.
- He keeps Forgetful, but not while Roach Motel is active.

### Body Slam (It)

It fights with his bare fist, and nothing knocks him down.

- His empty hand fights as a knife with + 15 to hit. A hit knocks a standing target down and stuns it.
- Shots and blasts never knock him down, and a blast stuns him half as much.
- His fist shows in his empty hand box.
- He hits harder the more winded the target is: up to + 50 % on a target with no breath left.
- **Rank II:** + 20 to hit with his fist, and his fist aims at the head (a helmet stops it, a bare head takes
  + 50 %), like Wink's rock. **Rank III:** + 25.
- He keeps Cannot Swim.

### Lone Wolf (Wolf, Lynx)

Wolf and Lynx work best alone.

- Alone (no merc who can act within 5 squares): + 10 to hit with every weapon, and steps 5 points quieter.
- Crowded (a merc who can act within 2 squares): - 5 to hit. Wolf and Lynx next to each other are both crowded.
- **Rank II:** + 15 to hit when alone. **Rank III:** + 20. The crowded - 5 stays at every rank.

### Lazarus (Needle)

Needle does not let a teammate die.

- When a teammate drops to 0 health, he lies **dying** at 1 health instead. This needs Needle in the same sector,
  alive with 15 or more health, and a save left today. Needle says "We won't leave the wounded behind!"
- Needle has 1 save a day.
- A dying merc has 3 bleed ticks to live (in a fight, about 3 turns). First aid from any merc saves him; after that
  the normal bleeding rules hold.
- A new hit on a dying merc kills him.
- Needle cannot save himself. Drowning and deaths of the story are not saved.
- **Rank II:** his first aid gives 1.5 times the points for the same kit use, and on doctor duty he heals 1.5
  times as much with the same supplies.
- **Rank III:** 2 saves a day, and + 15 to hit with every weapon.
- He keeps Poor Shot.

### Roachburn Blood (Gary)

Gary learns fast, but his family name costs money. This trait has no ranks.

- **Learns fast:** the experience that raises his level counts double. A loss counts normally.
- **Family training:** at each new level he gains + 5 marksmanship, + 3 agility, + 3 dexterity and + 2 health
  (never above 100).
- **Downside:** at each new level his pay goes up 1.75 times, not 1.5 times.
- He keeps Informer.

### Sibling Rivalry (Gary, Larry, Sparky)

The three Roachburn kids try to beat each other. This trait has no ranks. It needs two of them on the team, alive.

- Each kid compares his kills this contract with the best other kid. The kids who are behind get a bonus to hit:

  | Kills behind the leader | To hit |
  |---|---|
  | 1 or 2 | + 5 |
  | 3 to 5 | + 10 |
  | 6 or more | + 15 |

  A tie for the lead gives no bonus.
- When a kill makes a kid the only leader, he says a line about the fight.
- The 1.13b hate rules between the kids are off: they do not refuse to join, give ultimatums, fight at night or
  leave because of each other. Larry still hates Reuban, and Skitz still hates Sparky.
- Gary always shows this trait. Larry and Sparky show it only while another kid is on the team. With all three on
  the team, Roach Motel takes the place of its name, and the rivalry goes on.

### Roach Motel (Gary, Larry, Sparky)

The three Roachburn kids together are better than alone. The trait is active while all three are on the team and
alive. They can be in different sectors. Its rank is the lowest rank of the three.

| Rank | Larry | Gary | Sparky |
|---|---|---|---|
| I | + 2 AP | + 10 to hit after a sibling fired this turn | repair duty x 1.5 |
| II | + 3 AP | + 10 to hit | x 1.75 |
| III | + 3 AP | + 10 to hit | x 2 |

- **Rank III** also gives Larry and Sparky the + 10 to hit after a sibling fired this turn. The sibling must be in
  the same sector.
- Larry is not Forgetful. A concussion can still make him forget.
- Larry's [Lab Rat](#lab-rat-larry) goes wrong half as often.
- **Limit:** Roach Motel and Sibling Rivalry together give each kid at most + 20 to hit.
- **Downside:** when one of the three dies, the trait ends. The other kids and Leon get - 10 to hit on that day and
  the next. A kid who is fired or leaves gives no penalty.

### Papa Roach (Leon)

Col. Leon Roachburn is the father of the three. He is a merc of the option **DG mercs**. This trait has no ranks.

- + 4 to hit for each of his living kids in his sector.
- With all three there, also + 2 AP.
- On the first morning with all three on the team, he says what he thinks about it. He does not leave.
- He keeps Informer.

### Old Hand (Sam)

Sam teaches the young mercs and smells a trap, but he gets out of breath. This trait has no ranks.

- **Mentor:** while Sam is in the sector, a teammate with a lower level gets 1.5 times the experience for his
  level.
- **Trap sense:** with no working mine detector, each time he looks around he can find a hidden mine next to him.
  The chance is wisdom / 2 % (Sam: 45 %). A find marks the mine with a blue flag, as a detector does. At his first
  find in a sector he says "This area looks kinda setup to me!"
- **Downside:** steps and actions cost him 1.25 times the breath (rounded up).

### Fix the Unfixable (Boss)

Boss keeps the whole team's gear running, but he wants his pay.

- **Team repair:** on repair duty, the repair points left after his own gear go to the gear of his teammates.
- His tool kit never wears out.
- **Demanding (downside):** when the morning pay is short, Boss leaves first, unpaid, with a parting line.
- **Rank II:** a jam in his gun clears at once, with no roll.
- **Rank III:** his repairs go up to 110 % condition. A gun at 110 % never jams or breaks. A kit merge and a
  sector load still limit items to 100 %.

### Smart Charges (Smoke)

Smoke handles explosives well, but A.I.M. fines him when his blasts hurt the team.

- **Safe disarm:** a failed disarm that misses by less than 15 does not explode. It counts as a stop, and he
  can try again.
- **Salvage:** a mine, detonator or plastic explosive that he disarms comes back at 50 % condition (1.13b: 1 to
  10 %).
- **Never dud:** an explosive that he throws always goes off. An explosive below 10 % condition still does not
  leave his hand, as in 1.13b.
- **Probation (downside):** when his blast hurts a teammate, A.I.M. takes one day of his pay from your money,
  once per explosion.
- **Rank II:** every failed disarm is safe, and disarmed charges come back at 100 %.
- **Rank III:** his explosions reach 1 ring farther (grenade 2 -> 3, big blast 4 -> 5). Gas clouds keep their
  size.

### In and Out (Jimmy)

Jimmy is a thief: fast with locks and loot, and tempted by cash.

- **Lock pick:** his skill is mechanical x dexterity / 100 + level x 5 (1.13b also multiplies by wisdom). A
  failed pick never wears his kit.
- **Pick reward:** when he picks a door lock, he gets half his maximum AP back at once, then + 3 maximum AP for
  2 turns. This works once per door per day.
- **Smash and grab:** picking up an item costs 3 AP (1.13b: 4).
- **Crates:** with a crowbar, a crate lock counts as 3/4 as strong.
- **Honest Criminal (downside):** a merc who carries the team's cash can run off with it. Jimmy does so at 2 days
  of pay ($1,600), not 3.
- **Rank II:** the mission safe also uses his lock formula. Pick-up 2 AP. Crates 2/3 as strong. Pick reward
  + 3 AP and + 10 to hit for 2 turns.
- **Rank III:** pick-up 1 AP. Crates 1/2 as strong. Pick reward + 5 AP and + 10 to hit for 3 turns.

### Triage (Doc)

Doc protects his patients and will not leave the wounded.

- **Cover:** while Doc bandages a teammate, the patient gets the same - 20 to be hit that Doc gets.
- **Improving Shot:** his marksmanship practice counts double.
- **No One Left Behind (downside):** Doc refuses to leave the sector while a teammate there bleeds or has under
  15 health, and someone there carries a first aid kit or a medical kit. (1.13b already refuses under 15 health;
  the new case is a bleeding teammate with 15 or more.)
- **Rank II:** first aid starts for 2 AP (1.13b: 5), and his first aid stops bleeding at any health.
- **Rank III:** Doc and his patient get - 10 more to be hit.

### Eager Student (Beth)

Beth learns from better mercs and follows their lead, but she hates to sit out.

- **Watch and Learn:** after a day ON DUTY with a teammate on duty who is 20 or more points better in medical,
  marksmanship or dexterity, she gets half a training day in that stat.
- **Follow My Lead:** + 10 to hit on an enemy that a teammate shot at since her last turn.
- **Benched (downside):** after a REST day she loses the progress toward her next stat points.
- **Rank II:** a full training day. **Rank III:** + 20 to hit on a teammate's target.
- She keeps Informer.

### Brown Noser (Bud)

Bud is cheap and well connected, but he does not get his hands dirty.

- **Loyal Pay:** at each new level his pay goes up 1.25 times, not 1.5 times ($1,100 -> $1,375 -> $1,700).
- **Inside Track:** + 3 to hit for each other Informer in the sector, at most + 12.
- **Not With My Hands (downside):** he takes no DOCTOR and no REPAIR duty.
- **Rank II:** the other Informers on the team also get the 1.25 pay rise (Gary keeps his 1.75).
- **Rank III:** + 5 to hit for each other Informer, at most + 20.
- He keeps Informer.

### Competent (Vicki)

Vicki shoots better with a seasoned team.

- Each shot gets + 2 to hit for each point of the team's average level, minus 1 for each level 1 merc in the
  sector, at most + 20. The result can be below 0.
- Example: a team at average level 3 with no level 1 merc gives + 6.
- **Rank II:** + 3 per average level. **Rank III:** + 4.

### Big Ears (Ears)

Ears hears everything, but he is a jack of all trades.

- **Hearing:** + 3 hearing (about 3 tiles more hearing range).
- **Master of None (downside):** practice never raises one of his stats above 75. A stat already above 75 keeps
  its value.
- **Rank II:** hearing + 5. **Rank III:** hearing + 7.
- He keeps Informer.

## 1.13b traits with a new rule

### Relentless (1.13b: Over-Enthusiastic) — Screw, Reuban, Fidel, Leech, Skitz

In 1.13b, after he fires at a target he refuses other orders while that target lives.

- With the mod, his shots at the locked target cost 1 AP less (at least 1).
- The lock follows the **OverEnth fix** rules even when that setup row is off: the lock holds only while his gun
  can fire (rounds left, not jammed, not broken) and while he sees the target himself. It follows the soldier,
  not the square. His hand boxes stay closed while it holds. A knife locks him only next to the target.
- **Rank II:** + 5 to hit on the locked target. **Rank III:** + 10.

### Nervous Alone (1.13b: Nervous) — Speck

In 1.13b, with no merc within 5 squares, he gets nervous and says so.

- **Rank I:** after 2 turn ends in a row with no merc who can act within 5 squares, he gets + 5 AP a turn, but he
  tires 1.5 times as fast while he stays alone. A friend who comes near starts the count again.
- **Rank II, Steady Alone:** + 5 AP after 1 turn end alone, with no extra tiring. He also repairs 1.5 times as fast.
- **Rank III, Steady Hands:** also, + 10 to hit with every gun, and a shot with a long gun costs 1 AP less (at least
  1; a burst once). A failed lock pick never wears his kit. This works alone or not, in every sector.
- In a safe sector (yours, with no living enemy) he does not care: no + AP, no extra tiring, no line and no mark.
  Repair and the kit rule work everywhere.
- The start of a fight counts as a turn end.
- He says his "alone" line once a day, when the + AP starts. The ALONE mark on his face shows the same moment.

### Native — the native guides Elio, Hamous, Juan, Wahan

In 1.13b, heat tires him only 1/5 as much, and he takes no pay.

- With the mod, rough ground (brush, swamp, deep grass) costs him less AP: the extra AP over plain ground is
  halved, rounded up (2 more becomes 1 more, 4 becomes 2, 6 becomes 3). The path AP number shows his price.
- A step onto rough ground tires him 3/4 as much. The heat rule stays.
- Hector, the guards and the tappers have the same trait value in the game files, but get no new rule. Native
  has no ranks.

## 1.13b traits with a new name only

| 1.13b name | Name with the mod | Mercs |
|---|---|---|
| Snitch | Informer | Gary, Beth, Bud, Ears, Hurl, Weasel, Lance, Carp |
| Forgets | Forgetful | Larry, Moses, Bernie, Pops, Kaboom |
| Non Swim | Cannot Swim | Hitman, Turtle, Sparky, It |
| Bad Shot | Poor Shot | Needle, Eli, Wally |
| Wimpy Conscience | Quits After a Kill | Biff (with the mod, Pacifist takes its place) |

## Rules for every merc

- **Concussed:** a head hit that the helmet does not stop can give a concussion (2 % per point of damage, at most
  50 %). For 2 days he is Forgetful. A merc who is already Forgetful forgets 1 step in 8, not 1 in 15. A new
  head hit starts the 2 days again. "NAME has a concussion!" shows with the head-hit message, and the stat card
  shows CONCUSSED and the days left in red. Death or dismissal ends it.
- **Throw practice:** a thrown rock or baseball trains dexterity, not explosives. Grenades and other thrown
  explosives train explosives, as in 1.13b.

## Joke traits

**Setup:** tab CAMPAIGN, row **Joke traits** under New traits. Off by default. Joke traits work only with New
traits on. They are not for a fair game.

- Needle gets Evil Eye and Smoke gets Prankster.
- Reuban's Murderer gets its strong numbers. With Joke traits off, Murderer uses the numbers of the Fair column
  below.

### Evil Eye (Needle)

Enemies get - 15 to hit when they shoot, throw at or strike Needle. Enemies may pick other targets because of it.
It shows as a second trait name after Lazarus.

### Murderer (Reuban)

Some mornings Reuban picks a victim on the team and says "I fix NAME tonight!". That night he kills the victim. After
each kill he takes part of every stat in which the victim was better.

| Rule | Fair (Joke traits off) | Joke (Joke traits on) |
|---|---|---|
| Chance each morning | 5 % + 5 % per kill, at most 50 % | 25 % + 15 % per kill, at most 100 % |
| Victim | a live teammate, not a native guide, level no higher than his | any level from Rank III |
| Stat gain per kill | 1/4 of the gap (Rank II 1/3, Rank III 1/2), to the nearest point (half goes up) | the whole gap, + 3 to all 8 stats |
| Level experience | victim level x 500 | victim level x 1000 |
| Top (Reuban only) | stats 100, level 10 | stats 127, level 20 |

The 8 stats are health, agility, dexterity, wisdom, medical, explosives, mechanical and marksmanship. Example (Rank
I, fair, Reuban at level 1 kills Ivan): health 66, agility 56, dexterity 53, wisdom 42, medical 1, explosives 11,
mechanical 3, marksmanship 47.

### Prankster (Smoke)

On 1 morning in 5, Smoke plays a prank on one live teammate. That teammate's first grenade or other explosive throw
of the day lands 2 squares short, toward the thrower. The next morning ends the prank. With UI revamp on, the day log
names the victim.

## How the traits show

**Setup:** tab CAMPAIGN, row **Traits**. Values: Show (default), Find, Hide.

- **Show:** the A.I.M. page has a line "Trait: NAME". The GEAR / BIO button also opens a TRAIT page with a short
  card for each trait. The merc's stat card and inventory tip list his traits. A trait bonus (Larry's dose,
  Bastion or Nervous Alone AP) shows in blue.
- **Find:** the same places show "Trait: ?" until the trait acts once in play. What you saw stays seen in your
  saves.
- **Hide:** no trait line, no TRAIT page and no trait rows, as in 1.13b.

A trait at Rank II or III shows its rank after its name ("Quick Draw II"), and its card gives the numbers of that
rank.

Each trait name has the colour of its kind:

- **Gold** = good: Knife Surgeon, Bastion, Quick Draw, Blast Proof, Pitcher, Body Slam, Native, Informer, Steady
  Alone, Steady Hands, Lazarus, Sibling Rivalry, Roach Motel, Papa Roach.
- **Gray** = mixed: Lab Rat, Lone Wolf, Pacifist, Relentless, Nervous Alone (Rank I), Roachburn Blood, Old Hand,
  Fix the Unfixable, Smart Charges, In and Out, Triage, Eager Student, Brown Noser, Competent, Big Ears.
- **Brick red** = bad: Forgetful, Cannot Swim, Poor Shot, Quits After a Kill, Nervous, Concussed.
- **A colour per letter** = joke: Murderer, Evil Eye, Prankster.

Gold and brick red differ mostly in brightness, so a player with red-green colour blindness still sees two kinds.

The Traits row works with New traits off too. Then it shows only the 1.13b trait, under its strategy guide name
(Snitch, Forgets, Over-Enthusiastic, Nervous, Non Swim, Bad Shot, Wimpy Conscience), with the 1.13b rule.
