# Guide 05f: generic character playtest

This guide covers the ruleset-aware character paths added during Phase 5.2.
It assumes commands are run from the repository root.

## Validate Bundled Packs

Run standalone validation for all bundled profiles:

```text
cargo run -p storyforge-tui -- validate-ruleset --ruleset rulesets/dnd-5e-2014-srd --strict
cargo run -p storyforge-tui -- validate-ruleset --ruleset rulesets/dnd-5e-2024-srd --strict
cargo run -p storyforge-tui -- validate-ruleset --ruleset rulesets/wands-wizards --strict
```

Each command should report zero warnings and zero errors.

## Play The Campaign

1. Run `cargo run -p storyforge-tui -- play --pack campaigns/academy-demo`.
2. Complete the existing creation flow and confirm the character.
3. Press `c` to open the character view.
4. Confirm that the title and sections come from the active ruleset sheet.
5. Check that abilities, saving throws, skills, resources, spellcasting, and
   configured choices are rendered without a hard-coded Wands & Wizards sheet.
6. Close the sheet with `c`, resolve a story choice, and reopen it to confirm
   that gameplay and sheet navigation remain independent.
7. Quit and relaunch the same command to verify ruleset metadata and the
   generic aggregate survive save/resume.

## Character RON Import And Export

Use a serialized `CharacterAggregate` document as the input to the character
commands:

```text
cargo run -p storyforge-tui -- character validate --ruleset rulesets/wands-wizards --input character.ron --strict
cargo run -p storyforge-tui -- character import --ruleset rulesets/wands-wizards --input character.ron --output imported.ron
cargo run -p storyforge-tui -- character export --ruleset rulesets/wands-wizards --input imported.ron --output exported.ron
```

The validator should report all discoverable missing abilities, unknown options,
invalid resources, ruleset mismatches, and derivation failures in one run.
Import and export must refuse documents with errors and write canonical RON only
after validation succeeds.

## Expected Failure Checks

- Change `ruleset_id` in a character document and confirm validation reports a
  ruleset mismatch.
- Remove one configured ability and confirm validation reports the missing ID.
- Set a resource current value above its maximum and confirm validation rejects
  the document.
- Point two derived definitions at one another and confirm derivation reports a
  cycle instead of recursing indefinitely.

## 2024 weapon mastery exchange

Prepare the isolated Wizard save with three mastered weapons:

```powershell
./scripts/prepare-2024-weapon-mastery-playtest.ps1
cargo run -p storyforge-tui -- validate --pack target/2024-weapon-mastery-playtest --strict
cargo run -p storyforge-tui -- doctor --pack target/2024-weapon-mastery-playtest
cargo run -p storyforge-tui -- play --pack target/2024-weapon-mastery-playtest
```

Press `r` to start a long rest. Choose the weapon mastery exchange, select
Greatsword, then select Rapier. Finish the rest with `r`. The selected mastery
list should now contain Rapier, Longsword, and Longbow. Reopen the character
sheet with `c`, quit, and relaunch the same isolated pack to confirm the choice
survived resume. The terminal exchange does not change the spellbook.

Core tests verify that a mastered Greatsword's Graze applies the Strength
modifier on a miss and that replay accepts the event. An unmastered Graze
weapon deals no miss damage. All eight 2024 mastery properties now resolve at
runtime, including Cleave's extra attack against a distinct nearby opponent.
Core saves added opponents by stable ID, replays target-specific damage and
life-state changes, and resolves their movement and response turns in authored
order while preserving the legacy primary opponent. The terminal supports
stable-ID spell, direct-strike, and weapon-mastery targets. The paired-echo
content fixture, exact campaign fingerprint migration, and a terminal response
run are complete. Cleave has a separate synthetic terminal run below. The
source rules are in the [Fighter progression on page
47](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=47),
[mastery rules on page 90](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=90),
and [weapon table on page 91](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=91).

## 2024 Sap weapon mastery combat run

Create a disposable Wizard save with a selected Sap Longsword and a practice
duel:

```powershell
./scripts/prepare-2024-sap-playtest.ps1
cargo run -p storyforge-tui -- validate --pack target/2024-sap-playtest --strict
cargo run -p storyforge-tui -- doctor --pack target/2024-sap-playtest
cargo run -p storyforge-tui -- play --pack target/2024-sap-playtest
```

Scroll the Actions list to `Weapon strike` and press Enter. The seeded attack
hits the Practice Echo for 6 damage. Its next attack uses Disadvantage; the
saved combat event log contains `CombatWeaponMasterySapApplied` followed by the
enemy's two-die attack roll with one die dropped. Quit and reopen the same
isolated pack to confirm the schema-11 save resumes at round two. The script
refuses to replace an existing destination, so choose another destination for
an additional run.

## 2024 Slow weapon mastery combat run

Create a disposable Wizard save with a selected Slow Longbow and a live duel
that starts at 30 feet:

```powershell
./scripts/prepare-2024-slow-playtest.ps1
cargo run -p storyforge-tui -- validate --pack target/2024-slow-playtest --strict
cargo run -p storyforge-tui -- doctor --pack target/2024-slow-playtest
cargo run -p storyforge-tui -- play --pack target/2024-slow-playtest
```

Scroll the Actions list to `Weapon strike` and press Enter. The seeded hit
should deal damage and the Practice Echo should move from 30 feet to 10 feet,
because its Speed is reduced from 30 feet to 20 feet. Inspect the saved event
log for `CombatWeaponMasterySlowApplied` and the enemy `CombatMoved` event.
Quit and reopen the same isolated pack; confirm the schema-11 save resumes at
the next round. The script refuses to replace an existing destination, so use
a new destination for another run.

## 2024 Vex weapon mastery combat run

Create a disposable Wizard save with a selected Vex Rapier and a live duel:

```powershell
./scripts/prepare-2024-vex-playtest.ps1
cargo run -p storyforge-tui -- validate --pack target/2024-vex-playtest --strict
cargo run -p storyforge-tui -- doctor --pack target/2024-vex-playtest
cargo run -p storyforge-tui -- play --pack target/2024-vex-playtest
```

Select `Weapon strike` from the Actions list and confirm. The Rapier hit
records `CombatWeaponMasteryVexApplied`; after the Practice Echo responds,
quit and resume the same copy. Select Weapon Strike again and confirm that its
attack roll uses Advantage. A damaging hit refreshes Vex for one later attack;
the condition expires when the next attack misses or when its turn window ends.

## 2024 Topple weapon mastery combat run

Create a disposable Wizard save with a selected Topple maul and a live duel:

```powershell
./scripts/prepare-2024-topple-playtest.ps1
cargo run -p storyforge-tui -- validate --pack target/2024-topple-playtest --strict
cargo run -p storyforge-tui -- doctor --pack target/2024-topple-playtest
cargo run -p storyforge-tui -- play --pack target/2024-topple-playtest
```

Scroll the Actions list to `Weapon strike` and press Enter. The seeded hit
records `CombatWeaponMasteryToppleResolved` at DC 12. Its failed Constitution
save applies `srd2024.condition.prone`; inspect the saved event log for the
condition and the Practice Echo's disadvantaged attack. Quit and reopen the
same isolated pack, then confirm the Prone condition remains in the duel. The
script refuses to replace an existing destination, so choose another path for
an additional run.

## 2024 Push weapon mastery combat run

Create a disposable Wizard save with a selected Push Greatclub and a live duel:

```powershell
./scripts/prepare-2024-push-playtest.ps1
cargo run -p storyforge-tui -- validate --pack target/2024-push-playtest --strict
cargo run -p storyforge-tui -- doctor --pack target/2024-push-playtest
cargo run -p storyforge-tui -- play --pack target/2024-push-playtest
```

Select `Weapon strike` from the Actions list and confirm. The seeded hit records
`CombatWeaponMasteryPushApplied`, moving the authored Medium Practice Echo from
5 to 15 feet. Its Speed is zero in this fixture so the displacement remains
visible after its response. Inspect the event in the combat log, save, quit,
and reopen the same isolated pack to confirm the opponent remains at 15 feet.
Unknown-size and Huge-or-larger targets do not receive Push movement, while a
hit whose damage is zero still triggers it. The script refuses to replace an
existing destination, so choose another path for an additional run.

## 2024 Nick weapon mastery combat run

Prepare the isolated Wizard save with two equipped Light Sickles, selected Nick
mastery, and an already spent Bonus Action:

```powershell
./scripts/prepare-2024-nick-playtest.ps1
cargo run -p storyforge-tui -- validate --pack target/2024-nick-playtest --strict
cargo run -p storyforge-tui -- doctor --pack target/2024-nick-playtest
cargo run -p storyforge-tui -- play --pack target/2024-nick-playtest
```

Choose `Weapon strike · Nick extra attack (Attack action)` from the Actions
list and confirm. The action should remain available despite the spent Bonus
Action and resolve two player attacks. Inspect the combat log, save, quit, and
reopen the same pack. The log should retain the offhand Light attack marker.
The script refuses to replace an existing destination, so choose a fresh path
for another run. The terminal can target added opponents and resolve their
response turns; Cleave's distinct-target extra attack is covered below.

## 2024 paired-echo multi-opponent run

Prepare and validate an isolated Wizard campaign with a stable-ID second echo:

```powershell
./scripts/prepare-2024-multi-opponent-playtest.ps1 -Destination target/2024-multi-opponent-playtest
cargo run -p storyforge-tui -- validate --pack target/2024-multi-opponent-playtest --strict
cargo run -p storyforge-tui -- doctor --pack target/2024-multi-opponent-playtest
cargo run -p storyforge-tui -- play --pack target/2024-multi-opponent-playtest
```

In the arrival scene, choose `Practice against a pair of echoes.`. The circle
should start with the primary Practice Echo at 30 feet and the second echo at
-30 feet with stable ID 1. On the first player action, both living echoes take
their response in authored order. The transcript playtest recorded the first
echo closing to 5 feet, then the second echo moving from -30 to -5 feet and
offering its attack as a reaction. Save and quit, then reopen the isolated
campaign to confirm the roster, positions, and pending response survive resume.
The reviewed resume screen showed a pending reaction from Second Practice Echo
(`21 vs AC 10`) with Shield available.
The exact `.1.12` campaign fingerprint migrates to `.1.13` without changing
save schema 11. The preparation script refuses an existing destination.

During combat, press Tab before a supported spell or direct strike to cycle
through its legal living targets and confirm the selected target name. The
focused spell, direct-strike, and mastery tests cover target-specific replay and
save/resume. For a fresh line-oriented response check, prepare another copy and
run:

```powershell
./scripts/prepare-2024-multi-opponent-playtest.ps1 -Destination target/2024-multi-opponent-transcript
@('3', ':confirm', ':quit') | cargo run -p storyforge-tui -- play --pack target/2024-multi-opponent-transcript --transcript
```

The migrated campaign fingerprint is
`df6c22cd4618d5f120bf643d839bf891cc5ac99ccf536285c0d7da1c1c19def9`; its
embedded ruleset remains at `0.1.43`. Focused tests verify the authored stable
opponent setup, exact predecessor migration, and rejection of an unknown prior
fingerprint. The existing direct-target and spell-target suites cover target
cycling and save/resume. Cleave's extra attack now has its own replay and
save/resume coverage. The Wizard pack's starting class category still offers
Wizard only, so Fighter creation remains a separate release gate.

## Manual character creation and spell-order run (2026-12-02)

In an isolated 80x24 copy of Academy, completed a new level-one character through Review and entered the arrival scene. The wizard presented starting cantrips and level-one known spells after the Wand and other required selections, directly before Review. The character had four cantrips, three known level-one spells, and two first-level slots. After quitting and relaunching the same copy, the character resumed at the arrival scene and the spellbook retained those spells under the W&W known-spell policy. Save schema 11 remained in use. This run verifies creation order and resume behavior; it does not complete the separate Stupefy combat checklist because Stupefy is a level-2 spell.

## End-to-end W&W creation and spellbook resume (2026-12-11)

In a fresh isolated copy of Academy 0.1.125 with embedded W&W 1.4-storyforge.137, completed Merlin's level-one creation from House through Review at 80x24. The order kept Wand and every required choice before the final four cantrips and three known spells, with Review last. After quit and relaunch, `c` showed the saved identity, House, Casting Style, Armor Class, hit points, and equipment. `p` retained the four cantrips and three level-one spells and displayed the W&W spells-known policy with no rest-time preparation. Save schema 11 remained current. The production campaign and save were untouched.

## 2014 Two-Weapon Fighting prompt and resume

Prepare a fresh isolated duel with two equipped Shortswords:

```powershell
./scripts/prepare-2014-two-weapon-fighting-playtest.ps1 -Destination target/2014-offhand-prompt-playtest
cargo run -p storyforge-tui -- validate --pack target/2014-offhand-prompt-playtest --strict
cargo run -p storyforge-tui -- doctor --pack target/2014-offhand-prompt-playtest
cargo run -p storyforge-tui -- play --pack target/2014-offhand-prompt-playtest
```

In the Actions list, choose `Weapon strike`. After the main attack resolves,
the screen should offer `Offhand bonus attack` and `End turn`, without letting
the opponent respond first. Move the selection to `Offhand bonus attack` and
confirm; the offhand attack should resolve and the opponent should then take
its turn. Repeat with a fresh destination and choose `End turn` to decline the
attack. The pending choice is saved and resumes with the same two choices. The
app's line-oriented regression selects the main attack and the resumed offhand
choice through the same choice navigation path. Core replay tests cover both
resolution and decline, and confirm unrelated actions remain blocked while
navigation still works. Save schema 11 is unchanged; older combat snapshots
load with no pending prompt.

## 2014 thrown weapon and recovery

Prepare an isolated Javelin duel and validate the copied campaign:

```powershell
./scripts/prepare-2014-thrown-weapon-playtest.ps1 -Destination target/2014-thrown-weapon-playtest
cargo run -p storyforge-tui -- validate --pack target/2014-thrown-weapon-playtest --strict
cargo run -p storyforge-tui -- doctor --pack target/2014-thrown-weapon-playtest
cargo run -p storyforge-tui -- play --pack target/2014-thrown-weapon-playtest --transcript
```

The fixture starts with a Javelin equipped and the Practice Echo 30 feet away.
Choose `Throw equipped weapon`. The Javelin is dropped at the opponent's feet;
the opponent response closes the distance. If the terminal shows an attack
reaction prompt, press Esc to let the response resolve. On the next player
turn, choose `Pick up Javelin` once it is within five feet. Enter `:quit`,
reopen the same pack, and confirm the Javelin remains in inventory and is no
longer equipped.
The save keeps schema 11. The preparation script copies campaign content into
the destination and refuses to replace an existing directory.

The core tests cover normal and long range, exact dropped instance identity,
recovery replay, distant recovery rejection, and save/resume. Content tests
cover both catalog profiles and invalid ranges. A TUI test covers the action
list and recovery across two saves. Ruleset `.39` accepts exact `.38` saves.

## Veela Charm live Academy check (2026-12-28)

Prepare a disposable Academy duel with a visible, attracted Humanoid at 30 feet:

```powershell
./scripts/prepare-veela-charm-playtest.ps1 -Destination target/veela-charm-playtest
cargo run -p storyforge-tui -- validate --pack target/veela-charm-playtest --strict
cargo run -p storyforge-tui -- doctor --pack target/veela-charm-playtest
cargo run -p storyforge-tui -- play --pack target/veela-charm-playtest --transcript
```

Choose `Charm eligible humanoid`. The fixture's synthetic Wisdom modifier of
-20 guarantees failure even with the hostile target's Advantage. The reviewed
run kept an 18, discarded a 6, and totaled -2 against DC 10. Veela Charm spent
its one use and applied the 600-round Charmed condition. The opponent moved
from 30 feet to 5 feet without making an attack, then the round advanced.
Enter `:quit`, reopen the same pack with the transcript command, and confirm
the opponent is still Charmed at 599 rounds and the Charm action is no longer
available. The save stays at schema 11. The script only modifies a disposable
copy under `target`; the synthetic Wisdom modifier is not campaign content.
The preparation script refuses an existing destination, so pick another path
if `target/veela-charm-playtest` already exists.
Core tests cover the successful-save branch and the other eligibility and
replay cases. Social follow-up and a non-duel one-hour clock remain unsupported.

## Stable-ID opponent movement replay (2026-12-28)

The core replay event `CombatOpponentMoved` records an added opponent's stable
ID and its absolute position before and after movement. Replay checks that the
ID belongs to the encounter, the opponent is conscious, the prior position
matches, and the move stays within authored Speed. It then updates the saved
battlefield position and current target distance. Existing player and primary
opponent movement also refreshes added-opponent distances.

This movement replay slice did not add a player-controlled movement action.
Added-opponent movement now runs automatically during the response phase. The
paired-echo fixture exercises it in the terminal, including the added
opponent's saved position and stable-ID reaction. Run the focused movement
replay coverage with
`cargo test -p storyforge-core --lib combat_opponent_movement_tests --locked`.

## Authored-order opponent response turns (2026-12-29)

Each living added opponent now moves toward its authored attack reach and
resolves its basic attack after the legacy primary opponent. Conditions use the
opponent's stable ID. A successful attack pauses for the player's available
reaction, then resumes at the next roster ID after the attack resolves. The TUI
transcript names the attacker, and the reaction prompt uses its authored name.

Run the automated response and save coverage with:

```powershell
cargo test -p storyforge-core additional_opponent_turn_tests -- --nocapture
cargo test -p storyforge-tui combat_log_names_stable_additional_opponent_attacks -- --nocapture
```

The paired-echo fixture, exact fingerprint migration, and terminal response
run are complete. The separate Cleave run below verifies its extra attack and
stable-ID target selection.

## 2024 Cleave weapon mastery combat run

Prepare an isolated 2024 Wizard campaign with Greatclub mastery selected and
equipped, plus a paired-echo encounter positioned for a Cleave choice:

```powershell
./scripts/prepare-2024-cleave-playtest.ps1 -Destination target/2024-cleave-playtest
cargo run -p storyforge-tui -- validate --pack target/2024-cleave-playtest --strict
cargo run -p storyforge-tui -- doctor --pack target/2024-cleave-playtest
cargo run -p storyforge-tui -- play --pack target/2024-cleave-playtest
```

The script copies the Wizard campaign, seeds its Greatclub mastery save, and
updates only the copy: Greatclub is assigned Cleave with a temporary 10-foot
reach, the primary echo starts 5 feet away, and the second echo starts 10 feet
away. The extra target is 5 feet from the primary and inside the same weapon's
reach. This keeps the authored positions on the encounter's 5-foot grid; the
bundled SRD content remains Greatclub Push with 5-foot reach. The script
refreshes the temporary save's campaign and ruleset metadata from `doctor`.

At arrival, choose `Practice against a pair of echoes.`. Choose `Weapon strike`;
the seeded attack hits the primary Practice Echo. The action list then offers
`Cleave extra attack · same weapon`. Confirm it and check the event log for
`CombatCleaveAttackStarted` against `AdditionalOpponent(1)` and its damage. If
the prompt lists more than one legal opponent, press Tab to cycle the target
name before confirming. Quit while the Cleave choice is pending and reopen the
same pack to check that the choice and stable target resume.

The automated TUI regression covers a save taken with Cleave pending, resume,
Tab selection between two stable IDs, and attack resolution. Core regressions
cover one extra attack per round, adjacency and reach, replay equality, and
omitting positive while preserving negative Strength modifiers. The public
rule is in the [2024 SRD 5.2.1, page 90](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=90).

Run the focused Cleave regression tests with:

```powershell
cargo test -p storyforge-core --lib cleave_ --locked
cargo test -p storyforge-tui terminal_cycles_and_resumes_a_saved_cleave_target_by_stable_id --locked
```

## 2024 Fighter creation and starting equipment (2026-12-29)

Prepare a fresh copy for each package run. The script refuses to overwrite an
existing playtest directory.

```powershell
./scripts/prepare-2024-fighter-creation-playtest.ps1 -Destination target/2024-fighter-creation-playtest
cargo run -p storyforge-tui -- validate --pack target/2024-fighter-creation-playtest --strict
cargo run -p storyforge-tui -- doctor --pack target/2024-fighter-creation-playtest
cargo run -p storyforge-tui -- play --pack target/2024-fighter-creation-playtest
```

Choose a Human, Criminal, and Fighter. Pick two Fighter skills, one of the
modeled Fighting Styles, three distinct modeled weapon masteries, and one
starting equipment package. Finish the background ability increase, Human
skill, Skilled feat, languages, identity, and ability scores. Confirm Review.

For packages A and B, press `I` to inspect the starting gear and claim it, then
press `c` to check the Fighter profile and wallet. Package A grants Chain Mail,
Greatsword, Flail, eight Javelins, a Dungeoneer's Pack, and 4 GP. Package B
grants Studded Leather, Scimitar, Shortsword, Longbow, 20 Arrows, a Quiver, a
Dungeoneer's Pack, and 11 GP. Package C grants 155 GP and no equipment. After
claiming and equipping a weapon, enter the practice duel and make an attack.
Quit and reopen the same directory; the character, wallet, and claimed items
should remain saved.

The isolated terminal route completed Fighter creation with package A, wrote a
save with a 4-GP wallet, and resumed at the Observatory. The event log recorded
`CharacterStartingMoneyGranted(amount: 4, previous: 0, current: 4)`. The wallet
grant is a serializable event; the new character aggregate field defaults to
zero in older schema-11 saves. Focused tests cover grant replay, overflow
rejection, old-save defaults, package contents, invalid creation bounds, and
the terminal step that advances after the third mastery.

The route exposes the four Fighting Styles and ten weapon masteries that the
ruleset currently models. Remaining 2024 Fighter choices and the wider class
catalog stay open in Phase 5.2.

Package A's Flail and Javelins can now be selected in the mastery step with
Sap and Slow respectively. For a deterministic creation regression, choose
Greatsword, Flail, and Javelin, then choose package A. The content test verifies
those option-to-weapon references and typed mastery properties.

The standalone SRD ruleset is `0.1.45` and accepts its exact `0.1.44`
predecessor fingerprint
(`ed805c99fee09e8a83aac15fc63c5e37268753da72161c2100e33b8bef73cf7c`). The
Wizard campaign stays
at `0.1.13` with its embedded `0.1.43` ruleset. Verify the ruleset predecessor
and unknown-fingerprint rejection with:

```powershell
cargo test -p storyforge-tui --bin storyforge-tui srd_xp_upgrade_requires_unchanged_campaign_files --locked
```

The all-features workspace suite, strict Academy/Fighter pack validation,
strict 2014/2024/Wands & Wizards ruleset validation, and Academy doctor pass.

Run its focused checks from the workspace root:

```powershell
cargo test -p storyforge-core --lib starting_money --locked
cargo test -p storyforge-content --lib starting_equipment --locked
cargo test -p storyforge-tui --bin storyforge-tui terminal_creation_advances_after_three_fighter_masteries --locked
```

## 2024 Fighter Action Surge terminal run (2026-12-29)

Prepare a fresh isolated Fighter save with Action Surge available:

```powershell
./scripts/prepare-2024-action-surge-playtest.ps1
cargo run --locked -p storyforge-tui -- validate --pack target/2024-action-surge-playtest --strict
cargo run --locked -p storyforge-tui -- doctor --pack target/2024-action-surge-playtest
cargo run --locked -p storyforge-tui -- play --pack target/2024-action-surge-playtest --transcript
```

At the Observatory, choose `Enter the practice circle.` (choice 1). Press
`:keys Q` to activate Action Surge. In the seeded duel, use `Use Practice
restorative` (choice 3) as the first action. The terminal should remain in
round 1 and offer the additional action. Enter `:quit`, reopen the same pack,
and choose `End turn` (choice 8). Confirm that the Practice Echo responds once
and the duel advances to round 2. The disposable save begins with Action Surge
available and does not alter the bundled campaign.

Core regression coverage verifies that a Magic action cannot be used as the
additional action and does not change resources or RNG. It also covers level
17's second use, once-per-turn use, declining the window, rest recovery,
serialization, and event replay. The TUI shortcut and exact `.1.46` to `.1.47`
save migration are covered by:

```powershell
cargo test --locked -p storyforge-core action_surge_tests
cargo test --locked -p storyforge-tui --bin storyforge-tui srd_2024_fighter_action_surge
cargo test --locked -p storyforge-tui --bin storyforge-tui exact_srd_2024_predecessor_saves_migrate_to_action_surge_ruleset
```

The source rule is in the [SRD 5.2.1 Fighter rules, page 48](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=48).

## 2024 Wizard Power Word Stun threshold route (2026-12-29)

Prepare both isolated level-fifteen fixtures. They set the Practice Echo to
150 and 151 HP so the 150-HP boundary can be checked directly:

```powershell
./scripts/prepare-wizard-spellbook-progression-playtest.ps1 -Spell PowerWordStun -OpponentHitPoints 150 -Destination target/2024-wizard-power-word-stun-150
./scripts/prepare-wizard-spellbook-progression-playtest.ps1 -Spell PowerWordStun -OpponentHitPoints 151 -Destination target/2024-wizard-power-word-stun-151
cargo run --locked -p storyforge-tui -- validate --pack target/2024-wizard-power-word-stun-150 --strict
cargo run --locked -p storyforge-tui -- validate --pack target/2024-wizard-power-word-stun-151 --strict
```

For each copy, run:

```powershell
cargo run --locked -p storyforge-tui -- play --pack target/2024-wizard-power-word-stun-150 --transcript
```

Enter `:keys p` to open the spellbook, then `:keys z Enter` to cast the
selected Power Word Stun with its eighth-level slot. At 150 HP the cast event
records the at-or-below branch, applies Stunned, and the Echo fails the
end-of-turn Constitution save. Quit with `:quit`, reopen the same pack, and
confirm round 2 resumes with Stunned and the slot still spent. Repeat with the
151-HP pack. The event records the above-threshold Speed 0 branch; the Echo
stays at 30 feet through its response, and the resumed duel is in round 2 with
the eighth-level slot spent.

The condition application records target HP, threshold, and selected branch.
Core replay tests accept the recorded 150-HP application and reject a forged
HP snapshot. Content tests reject zero thresholds and non-condition branches.
Focused checks:

```powershell
cargo test -p storyforge-content power_word_stun --locked
cargo test -p storyforge-content wizard_catalog_reports_eligible_spells_at_each_available_tier --locked
cargo test -p storyforge-core conditional_hp_branch_replays_and_rejects_a_forged_hp_snapshot --locked
cargo test -p storyforge-tui srd_2024_power_word_stun --locked
cargo test -p storyforge-tui srd_2024_campaign_fixture --locked
```

Source: [SRD 5.2.1 Power Word Stun (page 154)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=154).

## 2024 Wizard Power Word Kill terminal route (2026-12-30)

Prepare isolated level-seventeen Wizard fixtures at the exact 100/101 HP
boundary. The fixture grants a ninth-level slot and keeps the Practice Echo
from interrupting the cast:

```powershell
./scripts/prepare-wizard-spellbook-progression-playtest.ps1 -Spell PowerWordKill -OpponentHitPoints 100 -Destination target/2024-wizard-power-word-kill-100
./scripts/prepare-wizard-spellbook-progression-playtest.ps1 -Spell PowerWordKill -OpponentHitPoints 101 -Destination target/2024-wizard-power-word-kill-101
cargo run --locked -p storyforge-tui -- validate --pack target/2024-wizard-power-word-kill-100 --strict
cargo run --locked -p storyforge-tui -- validate --pack target/2024-wizard-power-word-kill-101 --strict
```

For each fixture, run:

```powershell
cargo run --locked -p storyforge-tui -- play --pack target/2024-wizard-power-word-kill-100 --transcript
```

Open the spellbook with `:keys p` and cast Power Word Kill with `:keys z
Enter`. At 100 HP, confirm the event records the at-or-below branch and the
Practice Echo reaches zero HP. At 101 HP, confirm the event records the
above-threshold branch and a 12d12 Psychic damage application. Quit with
`:quit`, reopen the same pack, and confirm the HP state and spent ninth-level
slot survive resume.

Core tests cover the 100/101 boundary, deterministic damage, valid replay, and
rejection of a forged HP snapshot without spending the slot. Content tests
check both SRD catalogs, the Wizard grant, and threshold validation. The
permanent-death state for player targets is not modeled; the instant-death
effect rejects a player target without mutation.

```powershell
cargo test -p storyforge-content power_word_kill --locked
cargo test -p storyforge-core power_word_kill --locked
cargo test -p storyforge-tui srd_2024_power_word_kill --locked
```

Source: [SRD 5.2.1 Power Word Kill (page 153)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=153).

## 2024 Wizard Mind Blank terminal route (2026-12-30)

Prepare an isolated level-seventeen Wizard fixture. The level-eight slot is
restored by the script and the Practice Echo is prevented from interrupting
the cast:

```powershell
./scripts/prepare-wizard-spellbook-progression-playtest.ps1 -Spell MindBlank -Destination target/2024-wizard-mind-blank
cargo run --locked -p storyforge-tui -- validate --pack target/2024-wizard-mind-blank --strict
cargo run --locked -p storyforge-tui -- doctor --pack target/2024-wizard-mind-blank
cargo run --locked -p storyforge-tui -- play --pack target/2024-wizard-mind-blank --transcript
```

Open the spellbook with `:keys p`, cast Mind Blank with `:keys z Enter`, and
confirm the player receives a 14,400-round condition and the eighth-level slot
is spent. Save with `:quit`, reopen the same fixture, and confirm the condition
and remaining duration resume. The active condition grants Psychic-damage
immunity and blocks modeled effects that apply a Charmed-tagged condition.
Mental detection, thought and emotion reading, remote observation, and control
effects are not resolved by this engine.

```powershell
cargo test -p storyforge-content mind_blank --locked
cargo test -p storyforge-core mind_blank --locked
cargo test -p storyforge-tui srd_2024_mind_blank --locked
```

Source: [SRD 5.2.1 Mind Blank (page 149)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=149)
and [Wizard spell list (page 81)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=81).

## 2024 Wizard Disguise Self terminal route (2026-12-30)

Prepare an isolated level-fifteen Wizard fixture with Disguise Self prepared:

```powershell
./scripts/prepare-wizard-spellbook-progression-playtest.ps1 -Spell DisguiseSelf -Destination target/2024-wizard-disguise-self
cargo run --locked -p storyforge-tui -- validate --pack target/2024-wizard-disguise-self --strict
cargo run --locked -p storyforge-tui -- doctor --pack target/2024-wizard-disguise-self
cargo run --locked -p storyforge-tui -- play --pack target/2024-wizard-disguise-self --transcript
```

Open the spellbook with `:keys p`, choose Disguise Self, then cast with
`:keys z Enter`. Confirm the self-targeted condition is active and the
first-level slot is spent. Close the spellbook with `:keys Esc`, open the
appearance screen with `:keys L`, choose the condition, and enter edit mode.
Type a description with `:type A silver-haired academy archivist`, then press
Enter to save it. Quit with `:quit`, reopen the same fixture, and confirm
the description resumes with the active condition. Authored scene observers can
Study the illusion against the saved spell DC. The source's touch and physical
inspection interaction is not represented.

```powershell
cargo test -p storyforge-content disguise_self_is_a_granted_level_one_wizard_spell_with_describable_illusion --locked
cargo test -p storyforge-tui disguise_self_casts_edits_appearance_and_resumes --locked
```

Source: [SRD 5.2.1 Wizard spell list (page 80)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=80)
and [Disguise Self (page 124)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=124).

## 2024 Wizard Charm and Phantasmal Killer terminal route

Prepare each isolated level-fifteen Wizard copy. These test fixtures set the
Practice Echo's Wisdom save modifier to `-128`, so the recorded save fails; the
Charm spells still roll with Advantage because the Echo is fighting the caster.

```powershell
./scripts/prepare-wizard-spellbook-progression-playtest.ps1 -Spell CharmPerson -Destination target/2024-wizard-charm-person
./scripts/prepare-wizard-spellbook-progression-playtest.ps1 -Spell CharmMonster -Destination target/2024-wizard-charm-monster
./scripts/prepare-wizard-spellbook-progression-playtest.ps1 -Spell PhantasmalKiller -Destination target/2024-wizard-phantasmal-killer
cargo run -p storyforge-tui -- validate --pack target/2024-wizard-charm-person --strict
cargo run -p storyforge-tui -- doctor --pack target/2024-wizard-charm-person
cargo run -p storyforge-tui -- play --pack target/2024-wizard-charm-person
```

Use the same validate, doctor, and play commands for the other two fixture
directories. In each terminal, open the spellbook with `p`, select the spell,
and cast with `z` then Enter. Charm Person accepts only a visible Humanoid;
Charm Monster accepts any visible creature. Check the Charm save shows
Advantage, then confirm the failed save applies Charmed and suppresses the
opponent's hostile response. Quit and reopen the same copy. The Charmed
condition remains active, and damaging the target ends it in the duel. Reopen
the spellbook, cast Fire Bolt, and confirm that positive damage removes Charmed.
Save and reopen the same fixture; Charmed must remain ended. The core regression
also checks that fire immunity leaves Charmed active when damage is zero.

Phantasmal Killer should deal 4d10 Psychic damage on the failed initial Wisdom
save and apply Frightened with attack Disadvantage. At the end of the target's
turn, check that the Wisdom save repeats. The current duel does not deal the
spell's repeat-save damage, apply ability-check Disadvantage, or restrict
movement away from the caster. Those limits are listed in the spell summary.
Quit and reopen the copy to check the save-ended condition resumes.

Manual rerun on 2026-12-30: Charm Person applied Charmed for 600 rounds, then
Fire Bolt dealt 13 damage. The Echo attempted an attack and missed at -121
against AC 10, showing that the player-damage transition had cleared Charmed.
After quitting and reopening, the duel resumed at round 3 with the unarmed
action available and no Charmed condition. Charm Monster resumed at round 2
with Charmed at 599 rounds. Phantasmal Killer resumed at round 2 with its
condition at 9 rounds. Each isolated pack passed strict validation and doctor.
Automated core replay and TUI save/resume tests cover the zero-damage immunity
case and spell details that the terminal summary does not show in detail.

```powershell
cargo test -p storyforge-content charm_phantasmal_killer --locked
cargo test -p storyforge-core fighting_opponents_have_advantage_only_against_configured_spells --locked
cargo test -p storyforge-core player_harm_condition_tests --locked
cargo test -p storyforge-tui srd_2024_charm_phantasmal_killer --locked
```

Source: [SRD 5.2.1 Charm Person and Charm Monster (page 114)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=114),
[Phantasmal Killer (page 152)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=152),
and [Wizard spell list (page 80)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=80).
