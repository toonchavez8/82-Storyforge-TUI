# The Glass Observatory: Fighter Trial

This isolated campaign exercises 2024 Fighter creation, the three SRD starting
equipment packages, weapon mastery, and a practice duel. Its embedded SRD pack
comes from `rulesets/dnd-5e-2024-srd`. The Wizard campaign keeps its own
Wizard-only creation route.

From the workspace root, prepare a fresh test directory and start the game:

```powershell
./scripts/prepare-2024-fighter-creation-playtest.ps1
cargo run -p storyforge-tui -- validate --pack target/2024-fighter-creation-playtest --strict
cargo run -p storyforge-tui -- doctor --pack target/2024-fighter-creation-playtest
cargo run -p storyforge-tui -- play --pack target/2024-fighter-creation-playtest
```

Choose Human and Criminal, then Fighter. Select two Fighter skills, a Fighting
Style, three distinct weapon masteries, and equipment package A, B, or C. Finish
the shared Human skill, Skilled feat, languages, identity, and ability steps.
Confirm Review and inspect `c` for the class and proficiencies. Check the
starting wallet and inventory: A grants 4 GP and its listed gear, B grants 11
GP and its listed gear, and C grants 155 GP without equipment. Enter the
practice duel and make a weapon attack with one of the selected mastered
weapons. Quit and relaunch the same directory to verify the character, wallet,
and claimed starting items resume.

The packages follow the Fighter starting equipment list in SRD 5.2.1, page 47.
The route includes the Fighter styles and masteries currently modeled by the
ruleset. Remaining class features, weapon masteries, and broader 2024 catalog
work remain open in OpenSpec.

## Tactical Mind terminal check

Prepare a disposable level-two Fighter save and run the isolated check:

```powershell
./scripts/prepare-2024-tactical-mind-playtest.ps1
cargo run --locked -p storyforge-tui -- validate --pack target/2024-tactical-mind-playtest --strict
cargo run --locked -p storyforge-tui -- doctor --pack target/2024-tactical-mind-playtest
cargo run --locked -p storyforge-tui -- play --pack target/2024-tactical-mind-playtest --transcript
```

Choose `Examine the star chart` (option 2), then enter `:keys T` to use
Tactical Mind. The helper raises the chart DC to 100 only in the disposable
copy, so the adjusted check stays failed and Second Wind remains available.
Enter `:quit`, launch the same pack again, and confirm the chart result and
resource count resume. The bundled campaign keeps its authored DC of 12.

## Action Surge terminal check

Prepare an isolated level-two Fighter save with Action Surge available:

```powershell
./scripts/prepare-2024-action-surge-playtest.ps1
cargo run --locked -p storyforge-tui -- validate --pack target/2024-action-surge-playtest --strict
cargo run --locked -p storyforge-tui -- doctor --pack target/2024-action-surge-playtest
cargo run --locked -p storyforge-tui -- play --pack target/2024-action-surge-playtest --transcript
```

Select `Enter the practice circle` (option 1), then use `:keys Q` to activate
Action Surge. Resolve a normal action from the combat list. The duel should
remain in the same round and offer one additional non-Magic action. Use
`:quit`, reopen the same pack, and confirm that the extra-action window resumes;
resolve an action or choose `End turn` to let the Practice Echo respond once.
The shortcut and phase hint are also available in the interactive terminal.

Action Surge follows the [SRD 5.2.1 Fighter rules, page 48](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=48): one use before a Short or Long Rest through Fighter level 16, two uses from level 17, and no Magic action as the extra action.

## Tactical Shift terminal check

Prepare a disposable level-five Fighter save with Tactical Shift:

```powershell
./scripts/prepare-2024-action-surge-playtest.ps1 `
  -TacticalShift `
  -Destination target/2024-tactical-shift-playtest
cargo run --locked -p storyforge-tui -- validate --pack target/2024-tactical-shift-playtest --strict
cargo run --locked -p storyforge-tui -- doctor --pack target/2024-tactical-shift-playtest
cargo run --locked -p storyforge-tui -- play --pack target/2024-tactical-shift-playtest --transcript
```

Enter the practice circle. End a turn until the Practice Echo damages the
Fighter, then on the next turn move the full 30 feet and use Second Wind. The
combat update should report 15 feet of Tactical Shift movement. Quit and reopen
the same pack, then spend that remaining 15 feet with another Move Away action.
The core tests also cover the order with 30 feet of movement spent before
Second Wind and replay the extra movement after save round-trip.

Combat does not resolve Opportunity Attacks. This fixture has one opponent, so
Tactical Shift's exception has no modeled attack to suppress yet.
