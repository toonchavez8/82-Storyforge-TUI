# The Lantern Council

This public fixture demonstrates NPC memories, faction leadership, companion
control, and testimony. It uses the shared 2014 SRD ruleset. Run it from the
workspace root with the following command.

```powershell
cargo run -p storyforge-tui -- play --pack campaigns/social-demo
```

For a fresh run, copy the folder to a new directory under `target` and use that
path with `--pack`. The relative ruleset path remains valid at that depth.

## Relationships and factions

Finish character creation. In the hall, press `O`, help Iona trim the lantern,
and select the discussion of that memory. The keeper's request completes.
Press `F` and use the arrow keys to inspect both factions. Supply the watch and
support Mutual Aid leadership to open the council choice in the hall.

## Companions

Press `U` in the hall after discussing the lantern. Recruit Iona. Her personal
quest starts. Use the arrow keys and Enter to select an approval action, change
control or tactics, or move her to reserve. Keeping the watch promise completes
the quest. Breaking it enables the departure review and farewell scene.

New conversations appear in `U` without revealing their subject. Recruit Iona
in the hall to see the hub and personal-quest offers. Complete a short rest
with `R` in the hall for the rest offer. Enter the courtyard for the major
scene offer. Select a new conversation to enter its scene. Started offers stay
consumed after saving and resuming. A rest offer expires when world time moves.

Hall choices also respond to Iona's attitude, the emotion of a memory, and the
number of times the lantern help was remembered. Help again after 60 minutes
to unlock the repeated-help choice.

To try duel control, return to the hall with Iona active. Enter the courtyard
and choose the practice circle. Press `U` during the duel. Suggested mode
shows an action and its reason for confirmation. Direct mode offers legal
actions. Autonomous mode acts when the next round begins. Quit and reopen the
same pack to check the saved party and quest progress.

The practice circle records each active companion's position. Choose MoveToward
in direct control to move Iona toward the echo, then inspect her position in
the combat panel. Movement uses her action for the round.

## Difficult terrain playtest

Prepare a fresh copy with `./scripts/prepare-companion-terrain-playtest.ps1`.
Run `cargo run -p storyforge-tui -- play --pack target/companion-terrain-playtest`.
Choose Wizard and include Frost Path in the spellbook. Help Iona trim the
lantern through `O`, discuss the memory, and recruit her through `U`. Set her
control to Direct. Press `r` for a long rest and prepare Frost Path.

Enter the courtyard and the practice circle. Open `p`, select Frost Path, and
begin casting. Cycle the target point with `o` until it reads 0 feet, then
confirm. Return to the duel, open `U`, and choose MoveToward. Iona travels
25 feet because the first 5 feet cost extra. Quit and reopen the same pack to
verify that her turn remains spent. The isolated practice opponent stays put.

Iona's aid costs one first-level slot. Suggested and autonomous choices skip
aid when no slots remain. Protect Player preserves the last slot while you
have more than half your hit points and a strike is available. A long rest
restores active companions' slots.

## Conserve Spell Slots playtest

Prepare a fresh copy with `./scripts/prepare-companion-conservation-playtest.ps1`.
Run `cargo run -p storyforge-tui -- play --pack target/companion-conservation-playtest`.
Help Iona trim the lantern with `O`, discuss the memory, and recruit her with `U`.
In `U`, select **Tactic · ConserveSpellSlots**. Enter the courtyard and practice
circle. Suggested control offers a strike while your injured character has more
than half their hit points. Confirm it and check that Iona retains both slots.

To advance rounds in this drill, select Attempt escape and decline the Shield
reaction with Esc if prompted. The high escape difficulty and fixed opponent
damage make the threshold easy to reach. At half hit points or less, open `U`
and confirm the Aid player suggestion. Check that one slot remains, then quit
and reopen the same pack to verify the saved tactic and slot count.

## Investigations

Press `V` in the hall to ask Rowan or, after the lantern discussion, Iona about
the route. The journal's Secrets tab preserves each source's confidence and
account. Rowan's check may yield a rumor. Iona can provide a confirmed account.
