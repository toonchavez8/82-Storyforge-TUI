# The Quiet Observatory

This short campaign exercises 2014 SRD Wizard creation, spell preparation,
and a practice duel. The ruleset in `ruleset/` matches
`rulesets/dnd-5e-2014-srd`. The content test checks their fingerprints.

From the workspace root, make a disposable copy and play it in a terminal.
Use a fresh destination name for each playtest.

```powershell
Copy-Item -LiteralPath campaigns/srd-2014-wizard -Destination target/observatory-playtest -Recurse
cargo run -p storyforge-tui -- play --pack target/observatory-playtest
```

Choose Human, Acolyte, and Wizard. Select two available Wizard skills, three
additional languages, a pack, and spellcasting supplies. Enter a name and
pronouns, confirm ability scores, and choose three cantrips and six spellbook
spells. Finish Review.

At the reading desk, press `r` for a long rest and select spells to prepare.
With Intelligence 14 or 15, a level-one Wizard can prepare three spells.
Open `c` for the sheet and `p` for the spellbook. Return to the story, enter
the practice circle, and cast a prepared spell. Quit and run the same command
again to check the saved character and remaining slots.

After casting a leveled spell, press `R` to begin a short rest. Select an
expended slot with Enter, then press `R` to finish. Backspace removes a
selection, and Esc cancels the rest. Arcane Recovery can be used once per
world day. The clock changes days at midnight.

The fixture covers one species, background, and class, with a limited set of
spells and equipment. The duel represents one opponent. Some spell details,
including Shield's Magic Missile immunity, remain unmodeled. Higher-level
class features and the full SRD catalogs remain open.

The embedded ruleset contains the SRD source and license credit in
`ruleset/ATTRIBUTION.md`.
After taking damage in the practice circle, return to the library and press
`R`. Roll a Hit Die with Enter. Check the healing and roll another if
available, then press `R` to finish the short rest. Quit after a roll to
resume the unfinished rest.
Open `c` to check the remaining Hit Dice. A long rest restores half the pool,
rounded down with a minimum of one die. Quit and relaunch to verify resume.

For a focused level-three damage spell playtest, prepare an isolated copy.

```powershell
./scripts/prepare-2014-level-three-spells-playtest.ps1
cargo run -p storyforge-tui -- play --pack target/2014-level-three-spells-playtest
```

Enter the practice circle and press `p` to select **Fireball**. Press `z`
to start casting, then `o` to change the center. Confirm to resolve the spell.
For **Lightning Bolt**, use a fresh destination with `-Destination` and select
it in the spellbook. Quit and relaunch to check the saved duel. The duel models
one opponent and does not track corners or unattended object ignition.

For Acid Arrow, prepare a fresh level-three Wizard save in either SRD edition.

```powershell
./scripts/prepare-acid-arrow-playtest.ps1 -Edition 2014 -Destination target/2014-acid-arrow-playtest
cargo run -p storyforge-tui -- play --pack target/2014-acid-arrow-playtest
```

Press `p`, select **Acid Arrow**, press `z`, and confirm the cast. Inspect the
combat log for immediate and end-of-turn acid damage. Quit and reopen the same
directory to check the saved character and duel. Core tests cover the miss and
half-damage branch deterministically.

To playtest the 2014 level-two additions and Fog Cloud, prepare a fresh copy.

```powershell
./scripts/prepare-2014-level-two-spells-playtest.ps1
cargo run -p storyforge-tui -- play --pack target/2014-level-two-spells-playtest
```

Enter the practice circle and press `p`. Select **Blur**, **Scorching Ray**,
**Shatter**, or **Fog Cloud**. Press `z` and confirm. For Shatter, press `o`
to move the center. Use a fresh copy for each spell and relaunch to verify
the saved duel.

To playtest 2014 Stoneskin, prepare an isolated duel.

```powershell
./scripts/prepare-2014-stoneskin-playtest.ps1
cargo run -p storyforge-tui -- play --pack target/2014-stoneskin-playtest
```

Press `p` to open the spellbook, select **Stoneskin**, then press `z` and
confirm. The practice echo's slashing attack is reduced while you concentrate.
Quit and relaunch to check the saved duel. The duel models the caster.
Other willing targets and costly material components are untracked.

To playtest 2014 travel pace, prepare an isolated Observatory route.

```powershell
./scripts/prepare-2014-travel-pace-playtest.ps1
cargo run -p storyforge-tui -- play --pack target/2014-travel-pace-playtest
```

After creating a character, press `m` for the map. Press `x` to cycle through
Fast, Slow, and Normal. Start the route and press `n` to advance. Return to the
story and watch the keeper's signal. Fast travel reduces passive Perception by
5. Quit and relaunch while traveling to check the saved pace. Use a fresh
destination for another playtest.

At Slow pace, the roadside scene also offers a stealth approach through cover.

To playtest 2014 Chain Lightning, prepare an isolated duel.

```powershell
./scripts/prepare-2014-chain-lightning-playtest.ps1
cargo run -p storyforge-tui -- play --pack target/2014-chain-lightning-playtest
```

Press `p`, select **Chain Lightning**, press `z`, and confirm. The initial
target makes a Dexterity save for half lightning damage. Quit and relaunch
to verify the saved duel. The duel does not model additional arcs or objects.
Use a fresh destination to repeat the playtest.

To playtest 2014 Blight, prepare an isolated duel.

```powershell
./scripts/prepare-2014-blight-playtest.ps1
cargo run -p storyforge-tui -- play --pack target/2014-blight-playtest
```

Press `p`, select **Blight**, press `z`, and confirm. The living target makes
a Constitution save for half necrotic damage. Quit and relaunch to verify
the saved duel. Plant and noncreature effects remain untracked. Use a fresh
destination to repeat the playtest.

## Meteor Swarm playtest

Run `./scripts/prepare-meteor-swarm-playtest.ps1 -Edition 2014`, then
`cargo run -p storyforge-tui -- play --pack target/2014-meteor-swarm-playtest`.
Open the spellbook with `p`, select Meteor Swarm, and confirm. The opponent
makes one Dexterity save against fire and bludgeoning damage. Quit and resume
the same copy to check the spent ninth-level slot. The duel models one visible
opponent and one sphere. Other spheres and object ignition remain unmodeled.

## Sunburst playtest

Run `./scripts/prepare-sunburst-playtest.ps1 -Edition 2014`, then
`cargo run -p storyforge-tui -- play --pack target/2014-sunburst-playtest`.
Open the spellbook with `p`, select Sunburst, and confirm the target point.
The practice opponent is Undead, so its initial Constitution save has
Disadvantage. A failed save applies Blinded and allows another save at the end
of the turn. Quit and resume the same copy to check the spent eighth-level
slot. Dispelling magical darkness is unmodeled.


## Ice Storm playtest

Run `./scripts/prepare-ice-storm-playtest.ps1 -Edition 2014`, then
`cargo run -p storyforge-tui -- play --pack target/2014-ice-storm-playtest`.
Open the spellbook with `p`, select Ice Storm, press `z`, and confirm the
target point. Check the Dexterity save and the bludgeoning and cold damage.
Quit and resume the same copy to check the spent fourth-level slot.
Ground movement through the area costs an extra foot per foot traveled until
the end of the caster's next turn. Flight bypasses the terrain. The duel
projects the cylinder onto its distance line.

## Fighter multiclass playtest

Run `./scripts/prepare-2014-fighter-entry-playtest.ps1`, then
`cargo run -p storyforge-tui -- play --pack target/2014-fighter-entry-playtest`.
Use `u` to open level-up, select Fighter, and confirm Defense in Review.
Open inventory with `I` and equip Leather Armor. The character sheet (`c`)
shows AC 12 and lists the equipped armor. Unequip the armor to see AC 10, then
equip it again. Quit with
`q` and relaunch the same pack to verify both classes and AC 12. Choose a new
destination with `-Destination` to repeat the playtest without overwriting a save.

## Dueling playtest

Run `./scripts/prepare-2014-dueling-playtest.ps1`, then
`cargo run -p storyforge-tui -- play --pack target/2014-dueling-playtest`.
Open level-up with `u`, select Fighter and choose Dueling. Open inventory with
`I` and equip the Longsword. Enter the practice circle, focus Actions with
`j` or `k`, and select Move closer until the opponent is 5 feet away. Select
Weapon Strike. The damage roll includes 2 from Dueling. Quit and relaunch the
same copy to check the style and equipped item. Use `-Destination` for a fresh copy.

## Archery playtest

Run `./scripts/prepare-2014-archery-playtest.ps1`, then
`cargo run -p storyforge-tui -- play --pack target/2014-archery-playtest`.
Open level-up with `u`, select Fighter and choose Archery. Open inventory with
`I` and equip the Shortbow. Enter the practice circle and select Weapon Strike
from Actions. At five feet the ranged attack has Disadvantage while the hostile
opponent can act and see the player. Move farther away to compare the roll.
Quit and relaunch the same copy to check the style and equipment. Use
`-Destination` with a new directory to repeat the playtest.

## Two-Weapon Fighting playtest

Run `./scripts/prepare-2014-two-weapon-fighting-playtest.ps1`, then
`cargo run -p storyforge-tui -- play --pack target/2014-two-weapon-fighting-playtest`.
Open level-up with `u`, choose Fighter, and select Two-Weapon Fighting.
Open inventory with `I`, equip one Shortsword with Enter, then select the other
and press `B`. Enter the practice circle and move closer to five feet. Focus
Actions with `j` or `k` and select Weapon strike · offhand bonus attack.
The second strike adds the ability modifier to damage. Quit and resume to
check the style and both equipped items. Use `-Destination` with a new directory
to repeat the playtest.

The shortbow uses an 80-foot normal range and a 320-foot maximum range.
Ammunition consumption and recovery remain unmodeled.

## Protection playtest

Prepare a fresh save containing a Shield, then start the campaign:

```powershell
./scripts/prepare-2014-shield-playtest.ps1 -Destination target/2014-protection-playtest
cargo run -p storyforge-tui -- play --pack target/2014-protection-playtest
```

Press `u` to level up as a Fighter and choose Protection. Open inventory with
`I` and equip the Shield. Enter the practice circle and cast a cantrip at the
Practice Echo. It moves into range and attacks the partner, then pauses before
the attack roll and offers Protection. Use it to impose Disadvantage, then
check the partner's HP and combat log. Relaunch the same copy while the
reaction prompt is open to check that the choice resumes. Use a fresh
destination for a second run and let the attack proceed to check the original
roll mode and damage.

## Great Weapon Fighting playtest

Run `./scripts/prepare-2014-great-weapon-fighting-playtest.ps1`, then
`cargo run -p storyforge-tui -- play --pack target/2014-great-weapon-fighting-playtest`.
Open level-up with `u`, select Fighter, and choose Great Weapon Fighting.
Open inventory with `I` and equip the Greatsword. Enter the practice circle,
move closer to five feet, and select Weapon strike · reroll low damage dice.
A damage die showing 1 or 2 receives one replacement roll. The replacement
stands even if it is 1 or 2. The ordinary Weapon strike remains available.
Quit and resume to check the equipment and repeat the action. Use
`-Destination` with a new directory to repeat the playtest.

## Shield equipment playtest

Run `./scripts/prepare-2014-shield-playtest.ps1`, then
`cargo run -p storyforge-tui -- play --pack target/2014-shield-playtest`.
Open level-up with `u`, select Fighter, and confirm a fighting style. Open
inventory with `I` and equip the Shortsword and Shield with Enter. The character
sheet (`c`) shows both items and an increase of 2 Armor Class. Try equipping the
Greatsword while the Shield is held. Unequip the Shield before equipping it.
Quit and resume to check the equipment. Use `-Destination` with a new directory
to repeat the playtest.

## Offhand equipment playtest

Run `./scripts/prepare-2014-offhand-playtest.ps1`, then
`cargo run -p storyforge-tui -- play --pack target/2014-offhand-equipment-playtest`.
Open inventory with `I`. Equip one Shortsword with Enter, select the other,
and press `B` to equip it in the off hand. Both slots appear in inventory
details. Quit and resume to check that both items remain equipped. Use
`-Destination` with a new directory to repeat the playtest.

## Nonproficient shield playtest

Run `./scripts/prepare-2014-shield-playtest.ps1 -Destination target/shield-penalties`, then
`cargo run -p storyforge-tui -- play --pack target/shield-penalties`.
Keep the Wizard's initial class and equip the Shortsword and Shield in inventory
(`I`). The character sheet (`c`) shows 2 additional Armor Class. Enter the
practice circle and move closer. A weapon strike rolls with disadvantage.
Open the spellbook (`p`) and cast (`z`) to see the proficiency restriction.
Unequip the Shield and cast again. Quit and resume to check the saved equipment.
Choose a new destination for each isolated playtest.

## Leather Armor and Defense playtest

Run ./scripts/prepare-2014-defense-playtest.ps1 with a new -Destination,
then play that pack with cargo run -p storyforge-tui -- play --pack <destination>.
Equip Leather Armor in inventory and try casting as a Wizard. Open level-up
with u, select Fighter, choose Defense, press Tab for Review, and confirm.
The character sheet shows 12 Armor Class with Leather Armor. Equip the Shield
to reach 14, then remove the armor to see 12. Equip it again and resume to
verify both items and the Armor Class.

## Light armor and Stealth playtest

Run ./scripts/prepare-2014-light-armor-playtest.ps1 with -Armor Padded,
Leather, or Studded and a new -Destination. Play that directory with
cargo run -p storyforge-tui -- play --pack <destination>.

Equip the armor with I. Use u to add Fighter and select Defense, then press
Tab and confirm. Choose Cross the gallery quietly to check Stealth. Padded Armor
rolls with disadvantage. Remove it and repeat for a normal roll. Studded Leather
also rolls normally and adds 2 Armor Class before Defense. Quit and resume to
verify the equipment. The script adds the gallery check to the isolated copy.

## Medium armor playtest

Run ./scripts/prepare-2014-medium-armor-playtest.ps1 with -Armor ScaleMail,
Breastplate, Hide, ChainShirt, or HalfPlate and a new -Destination. Set
-Dexterity 18 to see the cap. Play the destination with
cargo run -p storyforge-tui -- play --pack <destination>.

Equip the armor with I. Add Fighter with u, select Defense, press Tab and
confirm. With Dexterity 18, Scale Mail and Breastplate each give 17 Armor Class
with Defense. Cross the gallery quietly to check Stealth. Scale Mail imposes
disadvantage and Breastplate rolls normally. Quit and resume to check the
equipped armor.

## Heavy armor playtest

Run ./scripts/prepare-2014-heavy-armor-playtest.ps1 with -Armor Plate,
-Strength 12, and a new -Destination. Play the destination with
cargo run -p storyforge-tui -- play --pack <destination>.

Equip Plate in inventory with I and Enter. The character sheet (c) shows Armor
Class 18 and speed 20 feet. Cross the gallery quietly to see Stealth
disadvantage. Repeat with a new destination and -Strength 15 to see speed
30 feet. Quit and resume each pack to verify its saved equipment and speed.
RingMail, ChainMail, and Splint are also available through -Armor.

## Fighter creation playtest

Run `./scripts/prepare-2014-fighter-creation-playtest.ps1 -Destination target/fighter-creation-playtest`,
then `cargo run -p storyforge-tui -- play --pack target/fighter-creation-playtest`.
Choose Fighter, select Defense and two available skills, and finish creation.
Open inventory with `I`, select Chain Mail, and press Enter to equip it. The
character sheet (`c`) shows Armor Class 17. Quit and resume the same pack to
verify the equipment and Armor Class. Use a new destination for another run.

The weapon portion of the starting loadout is fixed for now. Additional
weapon choices remain open. The Protection reaction playtest is documented
above.

## Fighter armor and pack choices

In the Fighter creation route, choose Chain Mail or Leather Armor with a
Longbow and 20 Arrows. Choose a Dungeoneer's Pack or an Explorer's Pack on
the next step. Check the selections on the review screen, then open
inventory to equip the chosen armor. Quit and resume to verify it remains
equipped. Use a new destination when preparing a second playtest.

## Dispel Magic playtest

Run ./scripts/prepare-2014-dispel-magic-playtest.ps1, then play the isolated
pack at target/2014-dispel-magic-playtest. Enter the practice duel. Open the
spellbook with p and cast Blur, then Mage Armor. Open the spellbook again,
select Dispel Magic, and cycle the target to yourself with Tab before confirming.
The duel should show both conditions removed. Quit and resume to verify the
result persists.
