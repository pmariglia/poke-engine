# Fuzzing poke-engine against Pokemon Showdown (gen 9 random battles and gen9ou)

How to run it, and how to fix a divergence, is in `README.md`.

## What is checked

For every step of a Showdown battle with random choices, Showdown's state is converted to a
poke-engine state, `generate_instructions_from_move_pair` is called with the same choices, and one
of the generated branches must produce Showdown's next state. Every step restarts from Showdown's
state. The damage of each hit, the number of hits, confusion damage and Future Sight damage are
taken from Showdown (`src/fuzz_hooks.rs`, only compiled with the `fuzz` feature). The engine's own
damage calculation is checked separately, within 2% + 1.5 HP of the same roll.

Also checked: generating and reversing instructions restores the state, and percentages sum to 100.

Not checked: branch probabilities, the kill/crit damage split (`branch_on_damage`), and the
engine's approximated hit counts.
- **The damage check allows for Showdown's rounding steps.** On top of 2% + 1 HP it accepts one lost point of base damage, multiplied by STAB and type effectiveness (2 x effectiveness, or 3 x for a critical hit or a 4x weakness, where a weak move can lose a point in two places). Triple Axel compares the average hit, because poke-engine uses one power for all three. Fickle Beam may deal double damage (see Unresolved).
- **Triple Axel's damage is only checked when all three hits land.** Known gaps are omitted, see below.
- **Teams are seeded.** Before this fix the battle was seeded but the random teams were not, so a seed gave different teams on every run. Divergences found before this point cannot be replayed from their seed.
- **No Retreat's extra `trapped` volatile in Showdown is ignored**, because poke-engine derives it from No Retreat itself.
- **Chilly Reception's volatile in Showdown is ignored**, because it only prints a message.
- **Steps where Imposter activates are skipped**, and the damage number is not checked for Beat Up or for Triple Axel into Stamina.
- **Truant is ignored while its user has to recharge**, because the recharge turn ends both.
- **Lash Out, Magnet Rise ending, and Lum Berry curing Outrage's confusion are omitted.** See Unresolved.
- **Multi-hit moves into Disguise or Ice Face are omitted.** See Unresolved.
- **Cute Charm, Alluring Voice's confusion, and confusion ending on wake-up are omitted.** See Unresolved.
- **Differences that only last until the end of the turn are omitted**: the Protect counter, the end of Outrage's lock and its confusion, and trapping after the trapper left.
- **The Speed of both active Pokemon is compared before every step**, after abilities, items, weather and boosts.
- **Dancer with damaging dances, a reflected Whirlwind, and Anger Shell with a Sitrus Berry are omitted.** See Unresolved.
- **Fake Out after a turn in which its user could not move is omitted.** See Unresolved.
- **The damage check allows one more rounding step for 4x weaknesses.** Mach Punch from a Guts user into Bastiodon was 12 HP off, because Showdown rounds the boosted attack stat down.
- **Supreme Overlord after Revival Blessing, and Power Herb without a target, are omitted.** See Unresolved. Critical hits also get one more rounding step.
- **Fire moves in sun and Water moves in rain get one more rounding step**, like critical hits. Torch Song in sun into a Thick Fat Mamoswine did 158 instead of 166, only from rounding.
- **The rounding allowance is doubled when Fickle Beam deals double damage**, because the checker doubles the calculated damage and its rounding error with it.
- **A Pokemon that still has to recharge when its opponent pivots is converted as already recharged.** The engine ends `MUSTRECHARGE` before the replacement comes in, which gives the same state once the turn continues.
- **A sleeping Pokemon that tries to dance is omitted with the other Dancer cases.** Showdown counts the failed dance as a turn asleep. See Unresolved.
- **Whether an empty move slot is disabled is not compared.** A Choice item disables the empty slots of a Ditto that did not transform.
- **The fuzzer can also play a folder of teams** with `--teams`, by default as gen9ou. Red Card, Eject Button, Eject Pack and Sticky Barb are not in the item enum, so steps with them are skipped.
- **Shell Side Arm ties, Seed Sower after Future Sight, and Future Sight missing are omitted.** See Unresolved.
- **Hazard order, berries after Unnerve leaves, and Soul-Heart at -5 are omitted.** See Unresolved. The damage check also uses the real effectiveness of Freeze-Dry against Water.
- **A Pokemon stays trapped until the fainted trapper is replaced or the turn ends**, as in the engine. The converter removed Whirlpool and similar as soon as the trapper fainted.
- **Damage into Fluffy that is less than 10% off, and resisted damage with Tinted Lens that is less than 10% too low, are omitted.** See Unresolved.

## Result

`fuzz/run.sh --seed 210 --games 1000` finished with no divergence, on the final code.
It had 47742 steps: 46891 matched, 467 were skipped and 384 were omitted. The fixes made for it
(everything after 66c6096) made the search benchmark about 2% slower in total. Five `perf:` commits
and `lto = "fat"` in the release profile won that back.

Seeds 211 and 212 also finished 1000 games each with no divergence, after the fixes for Future Sight
without a target and Queenly Majesty. Seed 213 had one divergence in 1000 games, the rounding of
Technician, which is fixed.

After that, seeds 214 to 280 ran 1000 games each to look for 10000 games in a row without a
divergence. That was not reached before the run was stopped: 25 of the 67 seeds were clean on the
first run, and the longest streak was 4 (274 to 277). Every divergence found is fixed or omitted. The
search benchmark was then about 2% faster than 66c6096, or about 1% slower if 66c6096 was also built
with LTO.

Then gen9ou was played with a folder of 228 teams (`--teams`). Seeds 1 to 8 finish 1000 games each
with no divergence on the final code, after fixing or omitting what they found. Only seed 7 was clean
on the first run, so a new seed will probably still find something. About 5% of the steps are skipped,
nearly all because of Red Card, Eject Button, Eject Pack and Sticky Barb. The search benchmark is now
about as fast as 66c6096, or about 2% slower if 66c6096 is also built with LTO.

Before that, `fuzz/run.sh --seed 27 --games 100` finished with no divergence, on a seed that was not used before.
It had 5159 steps: 5038 matched, 69 were skipped and 52 were omitted (see Omitted from the fuzzer).

The fixes made the search benchmark about 14% slower. No single batch of fixes measured above 3%.
Later `perf:` commits won that back: it is now about 3% faster than before the fixes, with fewer
allocations. The same 100 games still have no divergence and the same counts.

## Fixed

- **HP rounding.** Recover-style moves, drain and recoil round to nearest (recoil and drain at least 1); Morning Sun, Moonlight, Synthesis and Shore Up use Showdown's 4096-based modifier; Steel Beam, Chloroblast and Mind Blown round up; Rocky Helmet is exactly 1/6; Strength Sap heals exactly the Attack stat. Gen 4 floors everything.
- **End-of-turn order.** Weather, Future Sight, Wish, Grassy Terrain, Hydration/Shed Skin, Leftovers, Leech Seed, poison/burn, trapping, field counters, then other abilities and orbs. Previously Leftovers healed after poison damage and a fresh Flame Orb burn was cured or dealt damage at the wrong time. Also: toxic damage is a multiple of `floor(maxhp / 16)` and stops growing at 15; Solar Power works at full HP; Black Sludge deals 1/8; Dry Skin is hurt by sun; Ice Body heals in snow. Benchmark: +1.6%.
- **Sturdy / Focus Sash** took 1 HP off every hit at full HP. They now only trigger on a lethal hit, the sash is consumed, Mold Breaker ignores Sturdy, and gen 4 Sturdy does not prevent KOs.
- **Heal Block, Throat Chop and partial trapping have durations.** Psychic Noise lasts 2 turns, Heal Block 5, Throat Chop 2, trapping 5 (4 in gen 4; Showdown rolls 5 or 6, or 3 to 6 in gen 4). They were permanent. Heal Block now stops drain, Leech Seed, Wish, Leftovers, terrain, weather and berry healing; Throat Chop blocks sound moves; both remove moves from the legal options. Trapping ends when the trapper faints and Magic Guard blocks its damage. `VolatileStatusDurations` gained `healblock`, `throatchop` and `partiallytrapped` (serialized as three extra fields; the old six-field form still parses, and a trapping duration of 0 means unknown and never expires). The Python bindings have the same fields. Benchmark: +0.9%.
- **Moves blocked by Protect or an ability no longer run their special effects.** Defog and Rapid Spin cleared hazards through Protect, absorbing abilities (Sap Sipper, Water Absorb, ...) triggered through Protect, and a failed Sucker Punch or Thunderclap could still trigger Lightning Rod. Prankster moves that target the user were blocked by Dark types. `Choice` gained a `blocked` flag. Benchmark: +0.3%.
- **Sheer Force boosted moves no longer take Life Orb recoil** (gen 5+). Moves without a secondary effect still do.
- **Defog lowers the target's evasion**, unless it is behind a Substitute, and lowered evasion now makes moves more accurate. Raised evasion is still ignored, because the engine stores moves that never miss as 100% accurate.
- **Rest fails at full HP** and when an ability (Insomnia, Vital Spirit, Sweet Veil, Purifying Salt, ...) or a terrain under a grounded user prevents sleep. Electric Terrain used to block it for ungrounded users too.
- **Curse.** Non-Ghost users only get the boosts (they also received the CURSE volatile). Ghost users pay half their HP to curse the target, which then loses 1/4 of its HP every turn. Gens 1-3 are unchanged.
- **Justified, Rattled, Water Compaction, Steam Engine and Thermal Exchange only trigger on damaging moves.** Taunt used to raise Justified's Attack.
- **Speed Boost does not activate, and Slow Start does not count down, on the turn the Pokemon switches in.** After an opponent's pivot this relies on `last_used_move` being tracked (`use_last_used_move`).
- **PP is no longer spent when the Pokemon is asleep, frozen, fully paralyzed or hits itself in confusion**, and a move called by Sleep Talk does not lose PP.
- **Double switches resolve in speed order** (reversed by Trick Room) instead of side one always going first. When both sides replace a fainted Pokemon, both enter before hazards and abilities run.
- **Losing or swapping a Choice item (Knock Off, Trick, Switcheroo) re-enables the locked moves.** They used to stay disabled until switching.
- **Moves disabled by Outrage and similar are re-enabled when the lock ends**, unless a Choice item keeps them locked.
- **A pivot move that knocks out the target no longer saves the target's move** for after the switch.
- **Taunt lasts one turn less on a Pokemon that switched in the same turn**, like Showdown's `activeTurns` rule.
- **Clear Body, Full Metal Body and similar only block stat drops.** They used to block Weakness Policy boosts caused by the opponent's move.
- **Sticky Web counts as a drop caused by the opponent**: it triggers Defiant and Competitive and is blocked by Clear Body and Clear Amulet.
- **Soul-Heart raises Special Attack when the holder knocks out the opponent.** Opponents fainting to residual damage still do not trigger it.
- **Strength Sap fails against a Substitute.**
- **Knock Off does not remove Rocky Helmet when its damage knocks out the user.**
- **Protean and Libero also activate for a dual-type Pokemon using a move of one of its types**, leaving it with that single type.
- **A move forced by Encore keeps its position in the turn.** An encored Protect used by the slower Pokemon now fails.
- **Supercell Slam and other crash moves hurt the user when an ability absorbs them.**
- **Wind Rider raises Attack when Tailwind starts and when switching in while it is active.**
- **Mirror Armor reflects stat drops caused by the opponent**, including Intimidate, Defog and Sticky Web, even if the opponent has a Substitute.
- **Alluring Voice confuses and Burning Jealousy burns a target that raised its own stats earlier in the turn.** Boosts from items or abilities in the same turn are not tracked.
- **Cheek Pouch heals 1/3 of max HP after eating a Sitrus, Lum or single-status berry.**
- **Shields Down changes Minior's forme on switching in and out**, not only at the end of the turn, and knows the base stats of every colour. The core forme always returns as `MINIOR`, so the fuzzer ignores the colour.
- **Yawn checks for terrains and abilities that prevent sleep when it triggers**, and it can be applied to a Comatose Pokemon without effect.
- **Status moves of a Pokemon with Mycelium Might go last in their priority bracket.**
- **Double Shock and Burn Up do not remove the user's type while it is Terastallized.**
- **Defog from an Infiltrator user lowers evasion through a Substitute.**
- **Order inside a move.** A Choice item, Gorilla Tactics or Outrage no longer locks moves when the user is fully paralyzed or hits itself in confusion, and Outrage does not lock when the target is immune. PP is used when a repeated Protect fails and when the target has already fainted.
- **Unburden activates when the holder loses its item**, and only doubles Speed while no item is held. The engine never set the volatile before.
- **Sitrus, Lum and single-status berries are eaten as soon as a move triggers them** instead of before the holder's next move or at the end of the turn. This matters when the opponent pivots out.
- **Natural Cure resets the sleep and Rest counters.**
- **Salt Cure and other volatile statuses from attacks do not affect a Pokemon whose Substitute took the hit.**
- **Dancer copies Swords Dance, Dragon Dance, Quiver Dance, Victory Dance and Feather Dance.** Damaging dances are not copied.
- **Shed Tail costs half of max HP rounded up.**
- **Pain Split does not heal above max HP.**
- **Synchronize gives the attacker the same status** (Toxic becomes regular poison in gen 4).
- **Oblivious blocks Attract and (gen 6+) Taunt. Own Tempo blocks confusion.**
- **Glaive Rush makes the user take double damage and be hit by every move until it moves again.** The volatile existed but was never applied.
- **Trace does not copy abilities that cannot be traced**, and activates later when a Pokemon with a traceable ability switches in.
- **Safeguard and Mist expire after 5 turns.** They used to last forever.
- **Light Clay and Scope Lens exist.** They were silently turned into no item. Light Clay makes Reflect, Light Screen and Aurora Veil last 8 turns and Scope Lens raises the crit chance used by damage branches. The item enum is now exactly full at 256 entries: one more needs a wider type, which would grow `Instruction` past its 6 bytes. Leppa Berry is still missing for that reason (gen 9 random battles only give it to Pawmot with Nuzzle).
- **Yawn can make a Pokemon drowsy while a teammate is asleep.** The sleep clause is only checked when it would fall asleep.
- **Anger Shell exists**, and Berserk also activates when HP lands exactly on half.
- **Sparkling Aria cures the target's burn** and no longer leaves a volatile status behind.
- **Rocky Helmet, Gooey, Flame Body and other contact effects trigger against Dragon Tail and Circle Throw.**
- **Relic Song switches Meloetta between its two formes.**
- **Electromorphosis and Wind Power apply Charge**, and in gen 9 an Electric move uses Charge up.
- **A sleeping Pokemon can wake up on a turn when Taunt, Heal Block or Throat Chop stops its move.**
- **Dauntless Shield, Intrepid Sword and Battle Bond activate once per battle in gen 9.** State format: each Pokemon has a new last field, `ability_triggered`. States without it still parse. The Python bindings have the same field, defaulting to `False`.
- **Confusion ends.** It used to last until the Pokemon switched out. The `confusion` duration counts the moves attempted while confused; the chance to snap out before the next one is 0, 1/4, 1/3, 1/2, then 1.
- **Protean, Gulp Missile, gems and other effects that react to using a move no longer trigger** when the user stays asleep, is fully paralyzed, hits itself, or has no target left. Guts also no longer counts a sleep that just ended.
- **Take Heart raises Special Attack and Special Defense and cures status.** It did nothing before.
- **A Pokemon that faints to entry hazards no longer activates its ability or item**, and a grounded Poison type absorbs Toxic Spikes even with Heavy-Duty Boots.
- **Knock Off does not remove the item when the user faints to Rough Skin or Iron Barbs.**
- **Ice Face and Disguise stay intact when the move fails or is blocked by Protect.**
- **Ogerpon changes forme and gets Embody Aspect's boost when it Terastallizes.**
- **Falling asleep ends Outrage and similar moves** without confusing the user.
- **Encore and Taunt no longer count down twice** in a turn where the opponent pivots out first.
- **Taunt and Encore count down at the end of the turn** instead of when the target moves (gen 5+). The stored counter is the same between turns; while a turn is in progress it can be -1, when the target had already moved. Encore also ends when the move has no PP left, and a Choice lock survives the end of Taunt.
- **Belly Drum fails when Attack is already at +6.**
- **Lum Berry cures confusion**, also the confusion at the end of Outrage, and resets the Rest and Toxic counters.
- **Unaware ignores the opponent's accuracy and evasion changes.**
- **Draining from a Substitute rounds up**, and Liquid Ooze damage is rounded instead of cut off.
- **The 60 power minimum for Terastallized STAB moves is applied after Sheer Force, Technician and similar abilities, after terrain, and after doubling moves such as Acrobatics.** Grassy Terrain also halves Bulldoze and Magnitude.
- **Rapid Spin and Mortal Spin remove Leech Seed and partial trapping from the user.**
- **Poison Puppeteer confuses a target that its user poisons.**
- **Yawn does not put a second Pokemon to sleep.**
- **Outrage and similar moves end early, without confusion, when they miss, are blocked, hit an immune target, or when the user is fully paralyzed, flinches or hits itself in confusion.**
- **Damp prevents Aftermath's damage.**
- **Shell Side Arm becomes physical and makes contact when that deals more damage.**
- **Disguise no longer breaks on moves Mimikyu is immune to or that hit its Substitute**, and the other effects of a move that breaks it, such as U-turn's switch or Knock Off's item removal, still happen.
- **Move data, found by comparing both move tables:** Armor Cannon lowers the user's defenses, Fickle Beam no longer boosts Sp. Atk, Blizzard is a wind move that never misses in snow, Salt Cure is a secondary effect, and Spirit Shackle traps.
- **Encore fails if the target's last move was Encore, Struggle, Transform or a similar move, or has no PP left.**
- **Slow Start's counter and Speed Boost do not advance on the turn a Pokemon is dragged in.**
- **Grassy Terrain heals a Flying type that used Roost that turn.**
- **Life Orb damages the user when its move breaks Ice Face**, and Knock Off removes the item.
- **Truant makes the user loaf after any move**, including misses, blocked moves and status moves.
- **Synchronize also copies a status from abilities such as Flame Body and Static.**
- **Supercell Slam's user takes crash damage against a Ground type.**
- **Soul-Heart activates when the opponent faints at the end of the turn or to entry hazards.**
- **Meloetta returns to its Aria forme when it switches out**, and the Protect counter resets at the switch instead of at the end of the turn.
- **Lightning Rod, Motor Drive and Volt Absorb activate on Ground types.**
- **Magic Bounce reflects moves that lower stats, including Strength Sap.**
- **Slow Start and Speed Boost do not advance on the turn their Pokemon switched in, even if the opponent pivots.** Teams with these abilities now track the last used move.
- **Lum Berry is eaten as soon as Yawn puts its holder to sleep.**
- **Damaging Fire moves thaw the target, and so do Scald, Steam Eruption, Scorching Sands, Hydro Steam and Matcha Gotcha** (the latter group since gen 6).
- **Future Sight damages a Substitute** instead of going through it.
- **Liquid Ooze turns Leech Seed's healing into damage.**
- **Beat Up hits once per healthy party member.** It did nothing before in gen 5+. The state has no base stats, so each member's base Attack is worked out from its Attack stat.
- **Encore fails against Sleep Talk, Metronome and other moves that call moves** (gen 5+).
- **The charging turn of a move such as Meteor Beam is not blocked by Protect.**
- **Beak Blast burns a Pokemon that makes contact before the move is used**, even if its user is asleep or frozen.
- **Protosynthesis and Quark Drive activate when sun or Electric Terrain starts while their Pokemon is already in battle.**
- **Download does not activate when the opponent has fainted.**
- **Parting Shot does not switch its user out when it fails to lower a stat** (gen 7+).
- **Cramorant does not catch prey when Surf is absorbed or blocked.**
- **A pivot move does not start a switch if its user faints**, and Soul-Heart activates when the attacker faints to its own move, item or the target's ability.
- **A Pokemon still has to recharge after knocking out its target.** Replacing the fainted Pokemon used to end the recharge.
- **Charge is used up by an Electric move even if the target is a Ground type.**
- **A berry that Heal Block prevented is eaten as soon as Heal Block ends.**
- **Substitute frees its user from Magma Storm, Whirlpool and similar moves.**
- **Shed Tail fails if its user is the last Pokemon.**
- **Defog does not remove Reflect, Light Screen or Aurora Veil from the user's own side.**
- **Unnerve and As One stop the opponent from eating Sitrus, Lum and status berries.**
- **White Herb restores stats as soon as Intimidate or Sticky Web lowers them on a switch-in**, not after the next move.
- **Parting Shot and other sound moves lower stats through a Substitute** (gen 6+), and so does Sticky Web after Shed Tail.
- **Gooey's Speed drop counts as coming from the opponent**, so Clear Body blocks it and Defiant reacts. Weak Armor activates for every hit.
- **A frozen Pokemon gets its chance to thaw even if it flinches.**
- **Sleeping and frozen Pokemon do not use up their Truant turn**, and their sleep counter keeps going.
- **Pickpocket steals the item of a Pokemon that hits it with a contact move.** It used to steal from the target of its own moves, like Magician.
- **A Pokemon locked into Outrage stays locked when it loses its Choice item.**
- **Weather, terrain and Trick Room moves no longer target the opponent**, so Flash Fire, Water Absorb and similar abilities cannot absorb them.
- **Intimidate raises the Speed of a Pokemon with Rattled** (gen 8+).
- **Rocky Helmet damages the attacker once per hit**, and not at all with Magic Guard.
- **Dark types do not stop hazards from a Prankster user.**
- **Curse from a Pokemon that is not a Ghost type uses 1 PP against Pressure.**
- **A reflected Encore fails**, because the user's last move is Encore itself.
- **Ice Face and Disguise block moves whose power depends on weight or speed**, such as Heavy Slam.
- **Drain moves heal before Rough Skin, Rocky Helmet and similar effects do damage.**
- **U-turn does not start a switch if Life Orb makes its user faint.**
- **Overcoat and Safety Goggles do not block Leech Seed.**
- **Life Orb does no damage after Pickpocket steals it.**
- **Speed Boost activates when the opponent pivots on the turn after its Pokemon switched in.**
- **Hyperspace Fury, Hyperspace Hole and Feint remove Protect**, so the next Protect cannot fail.
- **Truant makes its user loaf next turn even if it flinched, was fully paralyzed or hit itself in confusion.**
- **Outrage ends without confusion if its target has already fainted.**
- **Own Tempo prevents the confusion after Outrage and Petal Dance.**
- **Encore fails against Dynamax Cannon.**
- **Justified and Rattled activate for every hit of a multi-hit move.**
- **When both Pokemon are seeded, the faster one loses HP first**, no matter who moved first.
- **Slush Rush doubles Speed in Snow.** It only worked in Hail, so the turn order was wrong in gen 9.
- **Taunt reflected by Magic Bounce does not count the turn it was used**, because its user has already moved.
- **Status moves aimed at the opponent, such as Strength Sap, fail if it has already fainted.**
- **Protect blocks Seismic Toss, Night Shade, Super Fang, Ruination and other fixed damage moves.** They used to do full damage.
- **The minimum of 60 power for Terastallized moves applies to moves that get priority from an ability**, such as Draining Kiss with Triage.
- **Weakness Policy is not activated by fixed damage moves** such as Ruination and Night Shade.
- **Roost does not affect the type of a Terastallized Pokemon.**
- **Trick between two Pokemon with the same Choice item unlocks their moves.**
- **Sleep Talk uses 1 PP on the turn its user wakes up**, although it fails.
- **Charge is used up even if the Electric move is stopped by sleep, freeze, paralysis or flinching.**
- **Healing Wish and Lunar Dance fail if their user is the last Pokemon.**
- **Toxic damage starts from 1/16 again if the first poisoning was cured**, for example by Rest and a Chesto Berry.
- **Psychic Terrain blocks Encore from a Prankster user.**
- **Good as Gold does not block Haze**, because Haze does not target the opponent.
- **Pressure has no effect after its Pokemon has fainted.**
- **Throat Spray is not used up when Clangorous Soul fails** because its user has too little HP.
- **Bad Dreams damages a Pokemon with Comatose.**
- **Magic Bounce reflects Defog**, so the original user loses evasion and its screens.
- **A powder move reflected by Magic Bounce does not affect a Grass type or a Pokemon with Overcoat.**
- **Truant ends when its Pokemon would have moved, not while the opponent is still choosing a replacement** after Parting Shot or U-turn.
- **Destiny Bond ends if its user is stopped by sleep, freeze, paralysis, confusion or flinching.**
- **The power of Eruption, Water Spout and Dragon Energy is rounded down**, with a minimum of 1.
- **Earth Eater does not absorb Spikes.**
- **Bug Bite and Pluck eat the target's berry**, and the user gets its effect. Status, healing and stat berries are covered.
- **Hyperspace Hole and Hyperspace Fury go through Substitute.**
- **Truant makes a Pokemon loaf after a move whose target had already fainted.**
- **The later turns of Outrage and the second turn of Solar Beam do not use PP.**
- **Mold Breaker's secondary effects lower stats through Clear Body** and similar abilities.
- **Clear Smog resets boosts before abilities such as Stamina activate**, and does nothing to a Pokemon behind a Substitute.
- **Giga Impact and Hyper Beam make their user recharge after breaking Ice Face or Disguise.**
- **A move that goes through Substitute also applies its secondary status**, for example Relic Song and Infiltrator moves.
- **Weather Ball and Solar Beam ignore weather that Cloud Nine or Air Lock suppresses.**
- **A Pokemon whose Choice item is stolen by Magician or Thief can use its other moves again.**
- **Booster Energy raises the stat that is highest when the terrain or sun ends**, not the one raised before.
- **Ice Face is restored when snow or hail starts while Eiscue is active**, not only when it switches in.
- **The slower Pokemon still moves when Dragon Tail, Whirlwind or Roar did not force it out**, for example after a miss, full paralysis, or with no Pokemon left to switch to.
- **Cloud Nine and Air Lock stop the speed boost of Swift Swim, Chlorophyll, Sand Rush and Slush Rush.**
- **Synthesis, Moonlight and Morning Sun heal half under Cloud Nine and Air Lock**, whatever the weather is.
- **Psychic Fangs and Brick Break remove Reflect, Light Screen and Aurora Veil before they do damage.** They did half damage and left the screens up. Raging Bull now ignores the screens too, instead of doubling its power.
- **Rapid Spin, Mortal Spin, Ice Spinner, Stone Axe and Ceaseless Edge have no effect on hazards or terrain if their user faints**, for example to Rocky Helmet. Gen 4 Rapid Spin still clears hazards.
- **Ice Face blocks moves that become physical**, such as Tera Blast from a Terastallized Pokemon with a higher Attack than Sp. Atk.
- **Status moves from a Pokemon with Infiltrator, and status moves that are sounds, go through Substitute** (gen 6+), for example Toxic and Leech Seed.
- **Early Bird halves the time its Pokemon sleeps**, also after Rest. The sleep counters still count turns spent asleep.
- **Charge is used up by an Electric move whose target has already fainted.**
- **Custap Berry is eaten at the start of the turn, at exactly 1/4 HP too, even if the opponent switches or uses a move with another priority.** Unnerve prevents it. In gen 4 it is not eaten if the opponent switches.
- **Electro Drift and Collision Course are 1.333x as strong when super effective**, not 1.3x. Hadron Engine and Orichalcum Pulse use the same exact multiplier.
- **Multiscale and Shadow Shield only halve the hits of a multi-hit move that land at full HP.** The damage number of Triple Axel is not checked against them, because it is compared as the average of all hits. The same goes for Triple Axel into Beak Blast, which burns its user after the first hit.
- **Pain Split, Strength Sap and Trick from a Pokemon with Infiltrator go through Substitute** (gen 6+).
- **A Pokemon that was dragged in by a Dragon Tail or Whirlwind called by Sleep Talk does not move that turn.**
- **Abilities such as Sap Sipper do not activate on the charging turn of a move** like Solar Beam.
- **Seed Sower, Sand Spit, Stamina, Cotton Down, Electromorphosis, Berserk and Anger Shell activate when Future Sight hits.**
- **Sitrus, Lum and status berries are eaten before their holder is dragged out** by Dragon Tail or Circle Throw.
- **Unburden remembers that its item was swapped by Trick**, so it activates when the new item is lost. It still has no effect while the Pokemon holds an item.
- **Fur Coat halves the damage of Psyshock, Psystrike and Secret Sword**, because they target Defense.
- **Explosion, Self-Destruct and Misty Explosion make their user faint even if the target has already fainted** (gen 5+).
- **Protosynthesis and Quark Drive end as soon as another weather or terrain replaces theirs**, for example by Drizzle or Ice Spinner. They only ended when the turns ran out.
- **Psyshock, Psystrike and Secret Sword use the Defense modifiers of the target** (Protosynthesis, Quark Drive, Marvel Scale, Grass Pelt, Sword of Ruin) and not the Special Defense ones (Beads of Ruin).
- **Cloud Nine and Air Lock stop suppressing the weather once their Pokemon has fainted.**
- **Charge doubles the base power instead of the final damage**, which was up to 4% too high.
- **The 60 base power floor of a terastallized Pokemon includes boosting items.** Earthquake in Grassy Terrain from a holder of Earth Plate did 20% too much damage.
- **Moves with a charging turn start charging even if the target has fainted.**
- **Gulp Missile activates when Surf hits a substitute.**
- **Psychic Terrain does not block entry hazards from a Prankster user**, because they target the side and not the Pokemon.
- **Trace does not copy Gulp Missile**, which cannot be suppressed.
- **The turn order uses the speed after terastallizing or mega evolving** (gen 7+), such as the boost from Embody Aspect.
- **A Parting Shot reflected by Magic Bounce switches out the Pokemon that reflected it.**
- **Air Lock and Cloud Nine end Protosynthesis when they switch in.**
- **Pressure takes a second PP from Sleep Talk when the called move targets it.**
- **A Pokemon with Magnet Rise is not affected by Grassy Terrain healing, or by the immunities of Misty, Electric and Psychic Terrain.**
- **A Pokemon that switches out because it reflected Parting Shot does not use its own move.**
- **Future Sight can be used when the target has already fainted.**
- **Queenly Majesty, Dazzling and Armor Tail block the same moves**: every priority move that targets the Pokemon, but not entry hazards from a Prankster user. Armor Tail let status moves through, and the other two blocked hazards.
- **Technician rounds the base power**, so Bullet Seed has 37 and not 37.5. It did up to 7% too much damage.
- **Guts only boosts physical moves.** It also made special moves 50% stronger.
- **Berserk and Anger Shell do not activate when hit by a move that Sheer Force boosts.**
- **A Sitrus Berry is eaten after the damage of Bad Dreams.**
- **Volt Absorb, Sap Sipper, Flash Fire and similar abilities absorb a status move that Magic Bounce reflects.** The heal is rounded down.
- **Motor Drive, Volt Absorb, Magic Bounce and similar abilities activate on a Prankster move even if their Pokemon is a Dark type.**
- **Mold Breaker and similar abilities ignore Sticky Hold** when Knock Off, Thief, Trick or Bug Bite removes the item.
- **A draining move does not heal its user if Destiny Bond made it faint.**
- **Good as Gold does not block Court Change, Perish Song, Chilly Reception or Burning Bulwark**, because they do not target the Pokemon.
- **Dancer does not copy a dance that failed**, such as Swords Dance at +6.
- **Counter, Mirror Coat, Metal Burst and Comeuppance activate abilities and Rocky Helmet** of the Pokemon they hit, such as Electromorphosis.
- **Sleep Talk checks the Pressure of the Pokemon that just switched in**, not of the one that left.
- **Confusion can end when a sleeping Pokemon uses Sleep Talk.**
- **Berries are eaten as soon as entry hazards damage or poison a Pokemon that switches in**, before an opponent with Unnerve switches in.
- **Magic Guard blocks the damage of Bad Dreams, Rough Skin, Iron Barbs, Aftermath, Innards Out, Gulp Missile, Black Sludge and Spiky Shield, and the recoil and crash damage of moves**, including Steel Beam, Chloroblast and Mind Blown.
- **Entry hazards ignore the ability of a Pokemon dragged in by Mold Breaker** and similar abilities (gen 5+), so Spikes damage a Pokemon with Levitate.
- **Mold Breaker and similar abilities make a Pokemon with Inner Focus flinch.**
- **Focus Punch uses no PP and does not lock a Choice item when its user loses focus** (gen 5+).
- **Mold Breaker and similar abilities ignore Aroma Veil**, so Encore and Taunt work.
- **Ceaseless Edge, Stone Axe, Rapid Spin, Mortal Spin and Ice Spinner still affect hazards and terrain if their user faints from Destiny Bond.**
- **Counter, Mirror Coat, Metal Burst and Comeuppance hit the Substitute of their target.**
- **Water Absorb, Dry Skin and similar abilities activate once when they absorb a multi-hit move.**
- **Toxic Spikes do not poison Steel types, and Poison types remove them, when the opponent has Corrosion.**
- **A move forced by Encore has the priority of the move that was chosen**, so Psychic Terrain does not block an encored Jet Punch.
- **Destiny Bond ends when its user attacks after the target has fainted.**
- **Minior and Palafin have the weight of their current forme**, which matters for moves like Grass Knot.
- **A Substitute blocks status moves that Magic Bounce reflects**, also if its user has Infiltrator.
- **Mold Breaker, Mycelium Might and similar abilities inflict status through Purifying Salt, Sweet Veil and Leaf Guard.**
- **Gulp Missile does not activate if the attacker has fainted**, for example after Explosion.
- **A status move forced by Encore works on a Dark type if a Pokemon with Prankster had chosen an attack.**
- **Fusion Bolt does double damage after the opponent hits with Fusion Flare in the same turn**, and the reverse.
- **Shields Down prevents status as long as Minior is in its Meteor forme**, also after it drops below half HP during the turn.
- **A speed tie between two switches keeps both orders if Intimidate hits a Pokemon at +2 Attack.** The two outcomes were taken for the same one.
- **Dancer does not copy a dance while a Choice item locks its Pokemon into another move.**
- **Mirror Armor reflects the stat drops from Gulp Missile and Cotton Down**, and the attacker's own Substitute does not block them.
- **Unnerve prevents Lum Berry and Chesto Berry from curing a status right when it is inflicted.**
- **A traced Intimidate activates once when both sides replace a fainted Pokemon.**
- **Double Shock, Burn Up, Thief, Bug Bite, Ice Spinner and Glaive Rush have their effect when they break Disguise or Ice Face.**
- **Berries are eaten on a switch before entry hazards activate**, also by the opponent if a Pokemon with Unnerve or As One switched out (gen 5+).
- **Counter, Mirror Coat, Metal Burst and Comeuppance only break Disguise or Ice Face if they have damage to return**, and then do no further damage.
- **Freeze-Dry counts as super effective against Water for Solid Rock, Filter, Expert Belt, Weakness Policy and similar effects.**
- **Sleep Talk uses one PP against Pressure when it calls Curse** and its user is not a Ghost type.
- **Soul-Heart activates when the attacker faints to crash damage**, such as from High Jump Kick.
- **Knock Off's boosted power is rounded down** from 97.5 to 97.
- **Air Balloon pops when its holder's Substitute is hit.**
- **Eiscue and Mimikyu take damage when they switch in without Ice Face or Disguise and the Pokemon they replace changed its forme**, such as Meloetta or Cramorant.
- **Bad Dreams hurts a Pokemon that falls asleep to Yawn before its Chesto Berry or Lum Berry wakes it up.**
- **A Sitrus Berry is eaten between damage from Rocky Helmet or Rough Skin and recoil damage.**
- **Soul-Heart activates when the opponent knocks itself out in confusion or with Curse.**
- **Magic Bounce does not reflect entry hazards after its Pokemon fainted.**
- **Sitrus, Lum and status berries are eaten between the hits of a multi-hit move.**
- **Air Balloon and Weakness Policy activate when their holder is hit by Future Sight.**
- **Water Compaction activates on every hit of a multi-hit move.**
- **A Sitrus Berry is eaten before Magician can steal it.**
- **Endure, Baneful Bunker, Spiky Shield, Silk Trap and Burning Bulwark fail when the opponent switches**, like Protect.
- **Smack Down and Thousand Arrows only ground a Flying type or a Pokemon with Levitate or Magnet Rise.**
- **Air Balloon pops as soon as its holder is hit**, so Pickpocket can steal an item and Magician can not steal the balloon.
- **Protean and Libero do not change type when Sucker Punch, Thunderclap or Upper Hand fails.**
- **Neutralizing Gas also stops the abilities of the target when its holder attacks**, such as Magic Bounce.
- **Steel Beam costs half of max HP when it misses or is blocked by Protect.**
- **Focus Sash and Sturdy survive Future Sight.**
- **Soak makes its target a pure Water type.** It did nothing.
- **Skill Swap swaps the abilities and activates them.** It did nothing.
- **Defog from a Neutralizing Gas holder is not reflected by Magic Bounce or blocked by Good as Gold.**
- **Resist berries are only eaten against calculated damage.** Spikes used up a Shuca Berry, and Ruination a Colbur Berry.
- **Knock Off is still boosted when its target eats a Colbur Berry**, because Showdown applies the boost first.
- **Covert Cloak only stops secondary effects on its holder.** Rapid Spin and Fiery Dance did not boost their user.
- **Guard Dog raises Attack instead of losing it to Intimidate.**
- **A Rocky Helmet stolen by Pickpocket does not hurt the attacker it was stolen from.**
- **Magician does not steal the item that Knock Off removes.**
- **Status moves miss a target that is in the middle of Fly, Dig, Phantom Force and similar.** Taunt hit a Pokemon using Phantom Force.
- **Salac, Petaya and Liechi Berries are eaten as soon as HP is low enough**, not only before the next move of their holder.
- **Neutralizing Gas also stops the boosts of Protosynthesis and Quark Drive and abilities that change Speed**, and it ends when its holder faints.
- **The opponent's ability activates again when the holder of Neutralizing Gas leaves or faints**, such as Grassy Surge, Dauntless Shield and Quark Drive with a Booster Energy.
- **A Pokemon grounded by Smack Down is hit by Ground moves and affected by terrain.**
- **Payback through Sleep Talk is doubled when moving last.**
- **Terrain seeds activate whenever their terrain starts**, not only when their holder switches in.
- **Neutralizing Gas stops Magic Guard**, so its holder takes damage from status, hazards, weather and items.
- **Embody Aspect does not boost again when Neutralizing Gas ends.** The engine does not know if it already activated, so it checks whether the stat is raised.
- **Endure survives Future Sight.**
- **Neutralizing Gas stops abilities that prevent status conditions, flinching or Taunt**, such as Purifying Salt.
- **Custap Berry is also eaten on the turn its holder recharges.**
- **Magician activates after the abilities of the target**, so it steals back an item taken by Pickpocket.
- **Focus Sash, Sturdy and Endure survive Counter, Mirror Coat, Metal Burst and Comeuppance.** Sturdy does not work against the holder of Neutralizing Gas.
- **Rock Head and Magic Guard prevent recoil when the hit knocks out the holder of Neutralizing Gas.**
- **Pickpocket and Magician steal items after the whole move**, so not between the hits of Triple Axel, and after Knock Off removed an item.
- **Neutralizing Gas stops abilities that change or prevent stat changes**, such as Contrary, Clear Body and Defiant, **and Heatproof's halved burn damage**.
- **Confusion does not end on a turn in which Taunt or Heal Block prevents the move.**
- **A frozen Pokemon that flinches is not thawed by its own move.**
- **Leech Seed, trapping moves, Salt Cure and Curse deal damage in speed order**, not in the order in which the Pokemon moved.

## Existing tests that were changed

- `test_shoreup_in_sand`, `test_morningsun_in_sun`: 66 to 67 HP outside gen 4 (`modify(100, 0.667)` in Showdown's `sim/battle.ts`).
- `test_blacksludge_damage_as_non_poison_type`: 6 to 12 damage (1/8 of max HP).
- `test_switching_into_neutralizinggas_pokemon_when_other_side_has_toxic_count_and_poison_heal`: 56 to 54 damage (`floor(maxhp / 16) * stage`).
- `test_shedskin_end_of_turn`, `test_hydration_end_of_turn`: a status cured at the end of the turn deals no damage that turn.
- `test_protect_in_psychicterrain`, `test_icespinner_does_not_remove_terrain_if_protected`: the terrain counter now ticks last.
- `test_cannot_ohko_versus_sash`: the sash is consumed.
- `test_cannot_ohko_versus_study`: skipped in gen 4, where Sturdy only blocks OHKO moves.
- `test_healblock_*`: now expect the turn counter instructions.
- `test_defog_clears_terrain`, `test_defog_clears_terrain_and_side_conditions`, `test_defog_does_not_change_terrain_if_terrain_is_none`: Defog now lowers evasion first.
- Four `test_*sleeptalk*` tests: a non-Ghost Curse no longer applies the CURSE volatile.
- `test_slowstart_activates_on_switch_in`: starts at 5 and does not tick on the turn of switching in.
- `test_outrage_fatigue_causing_confusion`: moves are re-enabled when the lock ends.
- `test_faster_uturn_knocking_out_opponent`: the fainted target has no move to save.
- `test_protean_does_not_change_type_if_already_has_type`: uses a single-type user, because a dual-type one does change.
- `test_outrage_locking`: the other moves are locked after the hit, when the volatile is applied.
- `test_sitrus_berry_activate_after_taking_damage_when_faster`: the holder starts at half HP, so the berry is eaten after the first move.
- `test_gen9_battlebond_boost`, `test_battlebond_gen9_does_not_overboost`, `test_dauntlessshield`, `test_intrepidsword`: the ability is marked as used in gen 9.
- Four confusion unit tests in `src/genx/generate_instructions.rs`: each confused move increments the counter.
- `test_encore_expires_at_2_turns`, `test_encore_counter_increment`, `test_fast_encore_into_using_a_different_move_from_lum`: Encore's counter now changes at the end of the turn (`onResidualOrder: 16`), so the same instructions come in a different order.
- `test_encore_slow`, `test_encore_slow_into_substitute`, `test_slow_taunt_gets_applied_and_duration_does_not_increment`, `test_justified_not_activated_by_status_move`: the target had already moved, so the counter gets an extra -1 and +1. The end result is the same.
- `test_charge_is_used_up_by_an_electric_move`: 96 to 94 damage, because Charge doubles the base power (120) and not the final damage.
- `test_gigaimpact_with_truant_only_sets_mustrecharge`: a missed Giga Impact now also makes a Truant user loaf.
- `test_defog_clears_terrain_and_side_conditions`: Defog no longer removes the user's own Reflect.
- `test_partingshot_into_substitute_causes_switchout`: Parting Shot now lowers stats through the Substitute (gen 6+).
- `test_contact_multi_hit_move_versus_rockyhelmet`, `test_triple_multihit_move_versus_substitute_and_rockyhelmet`: Rocky Helmet now activates for every hit.
- `test_move_that_goes_through_protect`, `test_bypassing_protect_does_not_inflict_burn_against_burning_bulwark`: Hyperspace moves now remove the protecting effect.
- `test_cannot_lose_tera_flying_type_with_roost`: Roost no longer applies its type change to a Terastallized Pokemon at all.
- `test_drag_move_as_second_move_exits_early_if_opponent_used_drag_move`: the incoming instructions now contain the forced switch. A drag move that did not force a switch no longer ends the turn of its target.

## Reverted for slowdown

Nothing was reverted.

## Unresolved / needs input

Each of these needs a design decision or new state, so I left the engine as it is.

- **Harvest and Cud Chew** need the last eaten berry in the state. Harvest also needs a 50% branch at the end of the turn, where the engine cannot branch.
- **Disable and Cursed Body**: the DISABLE volatile exists, but it does not know which move is disabled or for how long. Cursed Body does nothing.
- **Shed Skin** always cures instead of 33% of the time (existing comment in the code). A real chance needs branching at the end of the turn.
- **Rage Fist** needs the number of times the user was hit.
- **Stomping Tantrum and Temper Flare** need to know whether the user's previous move failed.
- **Fluffy** and other modifiers of the final damage (Multiscale, Filter, Life Orb) are applied to the base power. The formula adds 2 to the damage before these modifiers, so a weak move does up to about 10% too much into Fluffy: Shadow Sneak did 93 and not 86. Tinted Lens is the opposite: with Life Orb, a resisted Sucker Punch did 90 and not 94. A fix needs a separate modifier in `Choice`.
- **Eviolite** boosts every holder, because the engine does not know which Pokemon can still evolve. It only matters when Trick gives it to a fully evolved Pokemon.
- **Lash Out** doubles when the user's stats were lowered this turn, which is not tracked.
- **Magnet Rise** never ends, because it has no duration.
- **Outrage's lock and confusion** change at the end of the turn. In Showdown the lock ends and the confusion starts right after the last use, so a Lum Berry is gone before the opponent moves, and the user is already free if the opponent then uses a move like U-turn. If the opponent then gives it a Choice item with Trick, the user should choose any move next turn, but the engine keeps the other moves disabled. An interrupted lock, such as when the user hits itself in confusion, is the reverse: the engine ends it right away, and Showdown at the end of the turn.
- **Multi-hit moves that break Disguise or Ice Face** do no damage with their later hits.
- **Cute Charm** does nothing, because Attract is not implemented.
- **Alluring Voice and Burning Jealousy** do not confuse or burn a target whose stats rose this turn.
- **Confusion** cannot end on the turn its Pokemon wakes up.
- **Encore** works on a Pokemon that has not moved yet because of paralysis, sleep or flinching. The engine records the chosen move even if it was not used. For the same reason Encore can fail when it should work: a sleeping Sableye that chose Encore was encored into its last used move.
- **Dancer** does not copy dances that do damage, such as Revelation Dance. A copied dance also always works, while confusion or paralysis can stop it in Showdown. That needs a branch after the move of the opponent.
- **Magic Bounce** does not reflect Whirlwind and Roar.
- **Anger Shell** should not activate if a multi-hit move triggers a Sitrus Berry that heals above half HP.
- **Fake Out and First Impression** should fail if the user was already active for a turn in which it could not move. The engine only stores the last move used.
- **Supreme Overlord** should still count a Pokemon that fainted and was revived by Revival Blessing.
- **Power Herb** should be used up, with Meteor Beam's boost, when the target has already fainted.
- **Hazards** activate in the order they were set in Showdown. A Poison type that faints from Spikes or Stealth Rock does not absorb Toxic Spikes that were set later.
- **Unnerve and As One**: a berry should be eaten as soon as the Pokemon with the ability faints. If it switches out this works.
- **Soul-Heart, Moxie** and similar abilities should activate after the stat drop of the move that knocked out the target. This only matters at -5, -6 and +6: Fleur Cannon at +6 should end at +5, and the engine ends at +4. Weak Armor has the same problem when Pounce hits a Pokemon at +6 Speed.
- **Terapagos**: Tera Shift and Terastallizing raise max HP, and there is no instruction for that. Tera Shell, Teraform Zero and the Stellar type are missing too.
- **Protean and Libero** should still activate after Soak changed the type of their holder. The engine has one marker for both, so it thinks they already activated.
- **The Stellar Tera type** should boost one move of each type once: 2x with STAB, 1.2x without. The engine never applies it, and would need to know which types were already used.
- **Disguise and Ice Face** break even when the move misses (existing comment in the code).
- **Fickle Beam** always deals normal damage. Showdown doubles it 30% of the time.
- **Shell Side Arm** is special if both categories would do the same damage. Showdown picks one at random. The physical version makes contact, so it also takes damage from Rocky Helmet and Rough Skin.
- **Future Sight** can miss when the accuracy of its user was lowered. The engine always hits, because it does not branch at the end of the turn.
- **Seed Sower activated by Future Sight** starts Grassy Terrain at the end of the turn. The engine heals and counts down on that same turn, and Showdown waits for the next one.
- **Protosynthesis and Quark Drive from a used Booster Energy** should stay when sun or Electric Terrain ends. The state does not say where the boost came from, so the engine removes it if the item is gone. This needs new state.
- **Leppa Berry** does not exist, because the item enum is full.

## Omitted from the fuzzer

These steps are counted as `omitted` in the summary, never as matches. The rules are in `fuzz/omissions.cjs`.

- Steps where Harvest, Cud Chew or Cursed Body activates, or where a Pokemon has Disable.
- Steps where Shed Skin fails to cure.
- The damage numbers of Rage Fist, Stomping Tantrum and Temper Flare. The rest of the step is still checked.
- Steps with Terapagos active, or dragged out in the turn it switched in.
- Missed moves against Disguise or Ice Face.
