# The Glass Observatory

This campaign exercises 2024 Human Criminal Wizard creation, long-rest
preparation, and a practice duel. The embedded ruleset matches
`rulesets/dnd-5e-2024-srd`. A content test checks their fingerprints.

From the workspace root, copy the campaign to a fresh test directory.

```powershell
Copy-Item -LiteralPath campaigns/srd-2024-wizard -Destination target/glass-playtest -Recurse
cargo run -p storyforge-tui -- play --pack target/glass-playtest
```

Choose Human size, Criminal, and Wizard. Select the background ability
increases, two Wizard skills, one Human skill, three Skilled feat skills,
and two languages. Enter an identity, assign abilities, and finish the
cantrip and spellbook choices. Confirm Review.

Press `r` at the reading desk. Select up to four leveled spells and press
`r` again to finish the long rest. Press `x` to exchange one known cantrip.
Choose the old cantrip and its replacement with Enter. Backspace clears the
staged exchange, and Esc returns from the selection. Open `c` for the sheet or `p` for the
spellbook. Enter the practice circle and cast a prepared spell. Quit and
relaunch the same directory to verify the save.

After spending a leveled slot, return to the reading desk and press `R`.
Use Up and Down to choose a slot level, then Enter to add one slot.
Backspace removes a selection at that level. Press `R` to finish the short
rest, or Esc to cancel. At level 1 the recovery budget is one. A long rest
refreshes the feature.

The fixture uses Skilled as the Human origin feat and offers skill choices
for it. Additional Heroic Inspiration uses, initiative swaps, additional
species and backgrounds, and higher-level features remain open. The spell
catalog and duel geometry are limited. Shield's Magic Missile immunity is
also unmodeled.

Ray of Frost offers a fourth cantrip for the long-rest exchange. A hit deals
cold damage and reduces the target's speed by 10 feet for one duel round.

The ruleset source and license credit are in `ruleset/ATTRIBUTION.md`.

To test travel pace, prepare a fresh copy of the Glass Observatory route.

```powershell
./scripts/prepare-2024-travel-pace-playtest.ps1
cargo run -p storyforge-tui -- play --pack target/2024-travel-pace-playtest
```

After creation, press `m` for the map and `x` to cycle paces. Start the route,
press `n` to advance, and return to the story. The keeper's signal offers
passive and active Perception, Survival, and Stealth checks. Quit while
traveling and relaunch to verify the saved pace.
After taking damage in the practice circle, return to the library and press
`R`. Roll a Hit Die with Enter. Check the healing and roll another if
available, then press `R` to finish the short rest. Quit after a roll to
resume the unfinished rest.
Open `c` to check the remaining Hit Dice. A long rest restores the full pool.
Quit and relaunch to verify resume.

For a focused level-five Memorize Spell playtest, prepare an isolated copy.

```powershell
./scripts/prepare-memorize-spell-playtest.ps1
cargo run -p storyforge-tui -- play --pack target/memorize-spell-playtest
```

The fixture starts with a reduced spellbook, two prepared spells, damaged
Hit Points, and expended slots. Press `R` in the library. You can select Hit
Dice, recover slots, and choose **Memorize Spell** during the same rest.
Select the prepared spell and its replacement, then press `R` to finish.
Select **Memorize Spell** and press Backspace to clear the staged exchange.
Quit and resume the same copy to check the new preparation. A new destination
can be passed with `-Destination`.

After the practice circle, choose **Record your practice** at the reading
desk. This grants 300 XP once. Press `u` in the library to open Level Up.
Choose two new spellbook spells and select an eligible Scholar skill.
Review and confirm, then press `c` to check the doubled proficiency bonus.
The spellbook includes Color Spray as another level-one option.

An older level-two or higher Wizard save receives Scholar on upgrade.
Press `E` in the library to open Pending Choices and select the skill.
Quit and relaunch to verify the choice persists.

For a focused level-two spell playtest, prepare an isolated copy.

```powershell
./scripts/prepare-level-two-spells-playtest.ps1
cargo run -p storyforge-tui -- play --pack target/level-two-spells-playtest
```

Enter the practice circle, press `p`, and select **Scorching Ray**. Press `z`
and confirm to resolve the three attacks. For Shatter, prepare a fresh copy
with `-Destination` pointing to a new directory. Select **Shatter** in the
spellbook and confirm. The Practice Echo is a construct, so its Constitution
save rolls with Disadvantage. Quit and relaunch to check the saved preparation.

The duel represents the player and one opponent. Scorching Ray directs its
rays at that opponent, and Shatter excludes unattended objects.

For a focused Darkness playtest, prepare an isolated level-three Wizard save.

```powershell
./scripts/prepare-darkness-playtest.ps1 -Destination target/darkness-playtest
cargo run -p storyforge-tui -- play --pack target/darkness-playtest
```

Enter the practice circle, press `p`, select **Darkness**, and press `z`.
Press `o` to cycle point centers, or `]` to select the uncovered Practice
Lantern on the duel axis. Confirm the cast. The 15-foot area blocks sight while
concentration lasts. It dispels level-two-or-lower spell-created light when any
part of the light's bright or dim reach overlaps Darkness, even if its emitting
combatant is outside the area. The current combat axis treats light reach
symmetrically because facing is not persisted. Quit and relaunch the same copy
to verify the saved object-centered area. Opaque coverings prevent selecting an
object as the source; locations outside the duel's one-dimensional axis remain
unsupported.

For a focused Longstrider playtest, prepare an isolated level-three Wizard save.

```powershell
./scripts/prepare-longstrider-playtest.ps1 -Destination target/longstrider-playtest
cargo run -p storyforge-tui -- play --pack target/longstrider-playtest
```

Enter the practice circle. In the Actions panel, press Down until **Move
closer (to 5 ft)** is selected, then press Enter. This spends 25 feet of
movement and brings the Practice Echo from 30 feet to touch range. Open the
spellbook with `p`, select **Longstrider**, and press `z`. Use the right arrow
to choose a second-level slot. Press Tab to highlight Ada, then Space to add
her to the cast. Confirm the preview names both creatures and press Enter.
Check that the combat panel shows Longstrider on the Practice Echo and Ada and
that one second-level slot was spent. Quit and reopen the same directory; both
conditions and the slot count should resume.

The current terminal flow supports the player and in-range duel opponents for
this condition spell. Additional-target casts do not combine with free casts,
Metamagic, or other slot adjustments.

For a focused Grease playtest, prepare an isolated level-three Wizard save.

```powershell
./scripts/prepare-grease-playtest.ps1 -Destination target/grease-playtest
cargo run -p storyforge-tui -- play --pack target/grease-playtest
```

Enter the practice circle, press `p`, select **Grease**, press `z`, and confirm.
The center starts at the Practice Echo. Check the Dexterity save in the combat
log and the difficult-terrain area in the combat panel; a failed save also
shows Prone. Quit and reopen the same directory to check that the terrain
persists. This duel models the initial save and area only. Re-entry and
end-of-turn saves are not modeled.

For a focused Freezing Sphere playtest, prepare an isolated level-eleven
Wizard save with a sixth-level slot:

```powershell
./scripts/prepare-freezing-sphere-playtest.ps1 -Destination target/freezing-sphere-playtest
cargo run -p storyforge-tui -- play --pack target/freezing-sphere-playtest
```

Enter the practice circle, press `p`, select **Freezing Sphere**, press `z`,
and confirm the point centered on the Practice Echo. Check the Constitution
save, cold damage, and spent sixth-level slot. Quit and reopen the same
directory to confirm the cast remains in the combat log. The duel models the
immediate explosion; it has no water state or throwable spell globe.

To play Acid Arrow, prepare a fresh level-three Wizard save:

```powershell
./scripts/prepare-acid-arrow-playtest.ps1 -Edition 2024 -Destination target/2024-acid-arrow-playtest
cargo run -p storyforge-tui -- play --pack target/2024-acid-arrow-playtest
```

Press `p`, select **Acid Arrow**, press `z`, and confirm the cast. Inspect the
combat log for immediate and end-of-turn acid damage. Quit and reopen the same
directory to check the saved character and duel. Core tests cover the miss and
half-damage branch deterministically. If the Practice Echo offers Shield after
its response, press `Esc` to decline and let the delayed damage resolve.

For a focused Blur playtest, prepare an isolated copy.

```powershell
./scripts/prepare-blur-playtest.ps1
cargo run -p storyforge-tui -- play --pack target/blur-playtest
```

Enter the practice circle, press `p`, select **Blur**, press `z`, and confirm.
The Practice Echo attacks with Disadvantage. Quit and resume to check that
concentration persists. Choose **Release concentration/dedication**, then use
the restorative to see a normal attack roll. The duel does not model
Blindsight or Truesight.

For a focused level-three damage spell playtest, prepare an isolated copy.

```powershell
./scripts/prepare-level-three-spells-playtest.ps1
cargo run -p storyforge-tui -- play --pack target/level-three-spells-playtest
```

Enter the practice circle, press `p`, and select **Fireball**. Press `z` to
start casting. The center begins at the Practice Echo. Press `o` to cycle
five-foot points, then confirm. A center close to you can also affect you.
For **Lightning Bolt**, start with a fresh destination using `-Destination`,
select it in the spellbook, and confirm. The duel represents the opponent in
the line. Quit and relaunch to check the saved duel.

For a focused Hold Person playtest, prepare an isolated copy.

```powershell
./scripts/prepare-hold-person-playtest.ps1
cargo run -p storyforge-tui -- play --pack target/hold-person-playtest
```

The save starts in a duel with a humanoid Practice Echo. Press `p`, select
**Hold Person**, press `z`, and confirm. The target fails its initial and
first repeat save in this playtest. Quit and resume, then release concentration
to let the opponent act again.

For a focused Hold Monster playtest, prepare a fresh copy.

```powershell
./scripts/prepare-hold-monster-playtest.ps1
cargo run -p storyforge-tui -- play --pack target/hold-monster-playtest
```

The level-nine Wizard begins in the practice circle. Press `p`, select
**Hold Monster**, press `z`, and confirm. The Practice Echo repeats its Wisdom
save at the end of its turn. Quit and relaunch to check concentration, then
choose **Release concentration**. The duel represents one target.

For a focused Cone of Cold playtest, prepare a fresh copy.

```powershell
./scripts/prepare-cone-of-cold-playtest.ps1
cargo run -p storyforge-tui -- play --pack target/cone-of-cold-playtest
```

Press `p` in the practice circle, select **Cone of Cold**, press `z`, and
confirm. Check the Constitution save and cold damage in the combat log. Quit
and relaunch to verify the resulting scene or duel.

For a focused Stoneskin playtest, prepare a fresh copy.

```powershell
./scripts/prepare-stoneskin-playtest.ps1
cargo run -p storyforge-tui -- play --pack target/stoneskin-playtest
```

Press `p`, select **Stoneskin**, press `z`, and confirm. Quit and relaunch at
the Shield reaction. Decline the reaction with `Esc` to see the slashing damage
halved and the Stoneskin concentration save. The duel models self-protection.
Other willing targets and costly material components are not tracked.

To playtest Blight in a fresh copy, run
`./scripts/prepare-blight-playtest.ps1`, then
`cargo run -p storyforge-tui -- play --pack target/blight-playtest`.
Press `p`, select **Blight**, press `z`, and confirm. Check the Constitution
save and necrotic damage, then quit and relaunch. The duel does not model
plants.

To playtest 2024 Chain Lightning, prepare an isolated duel.

```powershell
./scripts/prepare-2024-chain-lightning-playtest.ps1
cargo run -p storyforge-tui -- play --pack target/chain-lightning-playtest
```

Press `p`, select **Chain Lightning**, press `z`, and confirm. Check the
Dexterity save and lightning damage, then quit and relaunch. The duel
models the initial target. Additional arcs and objects remain untracked.

## Meteor Swarm playtest

Run `./scripts/prepare-meteor-swarm-playtest.ps1 -Edition 2024`, then
`cargo run -p storyforge-tui -- play --pack target/2024-meteor-swarm-playtest`.
Open the spellbook with `p`, select Meteor Swarm, and confirm. The opponent
makes one Dexterity save against fire and bludgeoning damage. Quit and resume
the same copy to check the spent ninth-level slot. The duel models one visible
opponent and one sphere. Other spheres and object ignition remain unmodeled.

## Sunburst playtest

Run `./scripts/prepare-sunburst-playtest.ps1 -Edition 2024`, then
`cargo run -p storyforge-tui -- play --pack target/2024-sunburst-playtest`.
Open the spellbook with `p`, select Sunburst, and confirm the target point.
Check the Constitution save and radiant damage. A failed save also applies
Blinded with a repeat save at the end of each turn. Quit and resume the same
copy to check the spent eighth-level slot. Sunburst-driven dispelling of
Darkness is unmodeled.


## Ice Storm playtest

Run `./scripts/prepare-ice-storm-playtest.ps1 -Edition 2024`, then
`cargo run -p storyforge-tui -- play --pack target/2024-ice-storm-playtest`.
Open the spellbook with `p`, select Ice Storm, press `z`, and confirm the
target point. Check the Dexterity save and the bludgeoning and cold damage.
Quit and resume the same copy to check the spent fourth-level slot.
Ground movement through the area costs an extra foot per foot traveled until
the end of the caster's next turn. Flight bypasses the terrain. The duel
projects the cylinder onto its distance line.

## Heroic Inspiration playtest

Run `./scripts/prepare-heroic-inspiration-playtest.ps1`, then
`cargo run -p storyforge-tui -- play --pack target/heroic-inspiration-playtest`.
Press `r` and confirm the long rest. Select **Examine the star chart** and
press Enter. The preview shows both dice and the DC. Press Enter to keep
the result or press `1` or `2` to reroll one die. Esc cancels the preview.
Return to the observatory, quit, and relaunch to check the saved result.


## Spell Mastery playtest

Run the commands from the workspace root.

~~~powershell
./scripts/prepare-spell-mastery-playtest.ps1
cargo run -p storyforge-tui -- play --pack target/spell-mastery-playtest
~~~

The isolated fixture starts a synthetic level-18 Wizard with a reduced
spellbook. Press E in the library to open Pending Choices. Select one spell
from each Spell Mastery group. Mage Armor and Blur are available in the
fixture. Press p to open the spellbook. In a duel, select Mage Armor and press
z to cast it without a slot. Use the left and right arrows to switch to a
normal slot cast. Finish a long rest and check that both mastered spells
remain prepared. Quit and relaunch the same copy to check the saved choices.

During a long rest, press y to exchange one mastered spell for a known spell
of the same level with an action casting time. Press x to stage a cantrip
exchange during the same rest. Backspace clears staged exchanges. Finish with
r and check the spellbook after resume. The line-oriented terminal also lists
these actions when run with `--transcript`.

The fixture exercises the feature directly. The bundled Wizard grant now has
44 leveled spells. A sequential chooser regression verifies all 19 level-ups,
the spell-tier ceiling, level-18 Spell Mastery, level-20 Signature Spells, and
save resume with the complete spellbook:

~~~powershell
cargo test -p storyforge-tui --bin storyforge-tui wizard_learns_the_full_spellbook_through_level_twenty_and_resumes_capstones --locked
~~~

The test sets each authored XP threshold to focus on the level-up chooser and
does not exercise XP awards.

## Signature Spells playtest

Run the commands from the workspace root.

~~~powershell
./scripts/prepare-signature-spells-playtest.ps1 -Destination target/signature-spells-playtest
cargo run -p storyforge-tui -- play --pack target/signature-spells-playtest
~~~

The isolated fixture starts a synthetic level-20 Wizard. Use a fresh destination
for each run. Press E in the library to open Pending Choices. Select Fireball
and Lightning Bolt under Signature Spells. Other unfilled features can remain
in Pending Choices.

Open the spellbook with p to see both spells prepared. In the practice circle,
select Fireball and press z to cast it at level 3 without a slot. Confirm the
target point. A short rest with R restores that spell's free cast. A long rest
with r also restores it. Each spell has its own use. Quit and relaunch the
same pack to check that both spells remain prepared.

The fixture exercises the capstone's terminal casting and recovery route
directly. Natural spell acquisition and capstone selection are covered by the
sequential chooser regression above.

## Dispel Magic playtest

Run the commands from the workspace root.

~~~powershell
./scripts/prepare-dispel-magic-playtest.ps1 -Destination target/dispel-magic-playtest
cargo run -p storyforge-tui -- play --pack target/dispel-magic-playtest
~~~

Choose a fresh destination. Enter the practice circle and open the spellbook
with p. Cast Mage Armor with z and Enter. Press Esc to return to the duel.
Open p again and cast Blur. Return with Esc, then select Dispel Magic in the
spellbook. Press z, use Tab to target yourself, and confirm. Both spell
conditions should disappear. Quit and relaunch the copy to check the result.

The fixture omits Shield so a reaction prompt does not interrupt the sequence.
The duel tracks ongoing spell conditions on creatures. Object and free-standing
magical-effect targets remain outside this playtest.

## Versatile weapon playtest

Run the commands from the workspace root.

~~~powershell
./scripts/prepare-2024-versatile-weapon-playtest.ps1
cargo run -p storyforge-tui -- play --pack target/2024-versatile-weapon-playtest
~~~

The fixture lowers the opponent's Armor Class so both attacks reliably reach
their damage rolls. In the practice duel, use **Weapon strike** and check that
damage rolls one d8.
Then choose **Weapon strike · two-handed grip** and check for one d10. The
fixture grants Great Weapon Fighting so low dice are raised to 3 on the
two-handed attack, including both dice on a critical hit. The two-handed action
is unavailable while a shield or offhand weapon is equipped. Quit and relaunch
the same copy to confirm the save resumes with the Longsword equipped.

## Wizard spellbook progression playtest

Prepare an isolated level-fifteen Wizard save for one of the new catalog
choices, then run the copied campaign:

~~~powershell
./scripts/prepare-wizard-spellbook-progression-playtest.ps1 -Spell CircleOfDeath
cargo run -p storyforge-tui -- play --pack target/2024-wizard-circle-of-death-playtest
~~~

The script also accepts `ChillTouch`, `Disintegrate`, `FingerOfDeath`,
`Sunbeam`, `GreaterInvisibility`, `BlindnessDeafness`, `HideousLaughter`, and
`DisguiseSelf`, `CharmPerson`, `CharmMonster`, and `PhantasmalKiller`. For Disguise Self, cast on yourself, press `L` in the story
view, and describe the appearance; the description and condition persist on
resume. Authored observers can investigate against the saved spell DC. The
source's touch and physical inspection interaction is not modeled.
In the practice duel, open the spellbook with `p`, select the named spell,
press `z`, then confirm the cast and target. The isolated opponent has high
Hit Points, a reliable failed save, and no effective attack. Chill Touch starts
at 5 feet and tests its level-fifteen 3d10 damage. Disintegrate, Finger of
Death, Circle of Death, and Sunbeam use the matching failed save and base
damage. The fixture supplies level-six and level-seven slots for the casts.
Circle of Death can be upcast one level to check its additional 2d8. Sunbeam applies
Blinded and begins concentration. Blindness/Deafness applies Blinded after a
failed Constitution save and permits a repeat save at the end of the Echo's
turn. Greater Invisibility grants its attack benefits to the caster. Hideous
Laughter fails the Echo's Wisdom save, applies Prone and Incapacitated, and
repeats the save at the end of the Echo's turn. Damage-triggered saves with
Advantage and laughter behavior are not modeled. Its first-level spell can
target one additional creature per slot level above 1. Blindness/Deafness
follows the
[SRD 5.2.1 spell entry (page 113)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=113).
Hideous Laughter follows the [Wizard spell list, page 80](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=80)
and [spell entry, page 140](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=140).
Disguise Self follows the [Wizard spell list, page 80](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=80)
and [spell entry, page 124](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=124).

Chill Touch uses the current spell-attack effect in the duel. Melee-specific
attack interactions and preventing Hit Point recovery are not modeled.

Quit and relaunch the same copied pack. Check the recorded spell cast and the
spent slot after resume. This route demonstrates the level-thirteen choices
and individual casts. Blindness/Deafness resumes with 9 rounds of Blinded
remaining after the Echo's repeat save. Hideous Laughter failed the Echo's
Wisdom save and end-of-turn repeat save, spent a first-level slot, and resumed
in round 2 at 15 feet with the condition active. The grant has 44 leveled
spells. Tier eligibility at levels 12–20 is 37, 38, 38, 41, 41, 44, 44, 44,
and 44. The sequential progression and capstone save/resume acceptance are
covered by the regression documented above.
Charm Person and Charm Monster model a Wisdom save, Advantage for targets fighting the caster or allies, the one-hour Charmed condition, and higher-slot targets. The duel suppresses hostile responses and ends the condition when the player harms the target. Friendly behavior, later recognition, and ally-caused harm are outside the current model. Phantasmal Killer models initial 4d10 Psychic damage, half damage on a successful save, Frightened, attack Disadvantage, and a repeated end-of-turn Wisdom save. Repeat-save damage, ability-check Disadvantage, and fear-based movement limits are not modeled.

Source: [SRD 5.2.1 Charm Person and Charm Monster (page 114)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=114), [Phantasmal Killer (page 152)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=152), and [Wizard spell list (page 80)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=80).
