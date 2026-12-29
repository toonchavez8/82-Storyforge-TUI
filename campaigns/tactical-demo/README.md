# The Covered Courtyard

This public fixture demonstrates fixed cover along the duel's distance axis.
The included ruleset uses the 2014 SRD baseline and a partial-cover bonus of 2.
See `ruleset/ATTRIBUTION.md` for attribution.

Run the following command from the workspace root.

```powershell
cargo run -p storyforge-tui -- play --pack campaigns/tactical-demo
```

Finish character creation and choose the partial-cover drill. The combat panel
shows cover and separation. A direct attack against the echo includes the
cover bonus in the target defense. Move away to enter the player's partial
cover, then observe the opponent's attack. Movement can change either actor's
cover. Save and reopen the same pack to check the positions.

Choose **Practice with a courtyard partner** to see an encounter-local ally in
the combat panel. The partner starts at 8 HP and 5 feet from the player, and
the echo targets them with its basic attack. If the partner reaches 0 HP, the
echo targets the player. Save and reopen during the drill; the partner's
position and hit points should stay visible after resume.

Choose the full-cover drill to see direct attacks blocked. Use Move Closer
to enter the echo's shelter and make direct targeting available. An area spell
with an explicitly selected point can still affect a sheltered target when its
area includes that target.

Choose the courtyard ward drill to see the warning and objective. Resolve an
action to trigger the ward's save and damage. Choose Use Ward switch to disable
the ward and win. Moving out of the marked coordinates also avoids activation.
Save during the drill and resume to check the switch and objective state.
The echo selects between its legal attack and Fire Bolt using a recorded
score. The combat log shows its choice. A tied score uses the encounter RNG.
Attack the echo until its morale reaches 12. Request its terms, then accept to
end the drill peacefully or refuse to continue. Save while the offer is open
and resume to check that the decision remains available.

Choose the changing-opponent drill. Reduce the sentinel to 60% of its hit
points. Its Sheltered phase changes its attack bonus and grants partial cover.
Save and resume to confirm the phase remains active. The log records entry once.

To test cumulative boss actions, prepare an isolated copy.

```powershell
& .\scripts\prepare-boss-action-playtest.ps1
cargo run -p storyforge-tui -- play --pack target/boss-action-playtest
```

Choose the changing-opponent drill and damage the sentinel. At the Channeling
phase it can cast Fire Bolt. Continue until the Resolute phase restores its
basic attack. The combat log records each phase and the AI's chosen action.
Quit during Channeling and resume to verify the available actions persist.
Choose a new `-Destination` when preparing another copy.

To test an explicit condition-clearing phase, run
`./scripts/prepare-boss-cleanse-playtest.ps1`, then play
`cargo run -p storyforge-tui -- play --pack target/boss-cleanse-playtest`.
Choose Ray of Sickness during creation. At the courtyard, press `r`, select
Ray of Sickness, and press `r` to finish the long rest. Enter the
changing-opponent drill and cast the spell. Check the combat log for the phase
and its poison-clearing effect. The
isolated drill makes the sentinel's Constitution save very difficult and enters
the phase after its first damage. The isolated pack adds a safe resting
location for spell preparation. Quit and resume to verify the phase remains
active. The script preserves existing destinations.

Choose the counter drill and select Prepare Focus. The caster immediately
starts Fire Bolt. Use Focus in the reaction menu to roll the counter check.
A failed check lets the original spell resolve. Save at the reaction prompt
and resume to verify that the prepared counter remains available.

For a reaction drill, prepare Shield during creation or a long rest. When the
echo hits, open the spellbook with `p` and cast Shield, or press Esc to take the
hit. A reaction consumes its slot and the current round's reaction.

The courtyard holding drill ends after two complete rounds. Use a cantrip or
another turn-consuming action, save after the first round, and resume. The
objective completes when round three begins. In the surrender drill, damage
the challenger and accept its offer to complete the objective.

For a fresh run, copy this folder under `target` and use the copy as `--pack`.
The ruleset is contained in the folder.

To play a named-zone objective, prepare an isolated copy.

```powershell
./scripts/prepare-reach-zone-playtest.ps1
cargo run -p storyforge-tui -- play --pack target/reach-zone-playtest
```

Choose **Practice reaching the shelter**, then **Move away**. Entering the
Courtyard shelter completes the objective. Quit before moving and reopen the
copy to check that the encounter resumes. The simulation command also supports
this drill through `tactics.encounter.survive`.

For an escape objective, run the same preparation script with a new destination.

```powershell
./scripts/prepare-reach-zone-playtest.ps1 -Kind EscapeZone -Destination target/escape-zone-playtest
cargo run -p storyforge-tui -- play --pack target/escape-zone-playtest
```

Choose **Practice escaping through the shelter**, then **Move away**. The
escape route opens after any other required objectives are complete.

To play a timed boss condition, prepare an isolated drill.

```powershell
./scripts/prepare-boss-condition-playtest.ps1
cargo run -p storyforge-tui -- play --pack target/boss-condition-playtest
```

Choose Ray of Sickness during creation and prepare it at the courtyard's long
rest. Enter the changing-opponent drill and cast it. The sentinel's phase
applies Shield for three rounds. Check the log and its Armor Class, then quit
and relaunch to verify the phase and remaining duration.


## Item retrieval playtest

Prepare an isolated courtyard with a supply-retrieval objective.

```powershell
./scripts/prepare-retrieval-playtest.ps1
cargo run -p storyforge-tui -- play --pack target/retrieval-playtest
```

Finish creation, choose **Practice disabling the courtyard ward**, and select
**Retrieve Ward control cache**. The action adds one Rations stack and completes
the objective. Check the inventory with `i`, then quit and resume. The
isolated copy has 12 inventory slots. Choose a new `-Destination` to preserve
an earlier playtest.

## Surrender demand playtest

Prepare an isolated drill with `./scripts/prepare-surrender-demand-playtest.ps1`.
Run `cargo run -p storyforge-tui -- play --pack target/surrender-demand-playtest`.
Finish creation, choose **Practice a surrender demand**, and prepare Focus.
The opponent demands your surrender. Quit and reopen the same copy while the
prompt is open. Accept to take the encounter's defeat route, or refuse to
continue on the next round. The opponent can make the demand only once.

## Protected target playtest

Prepare a fresh drill with `./scripts/prepare-protected-target-playtest.ps1`.
Run `cargo run -p storyforge-tui -- play --pack target/protected-target-playtest`.
Finish creation and choose **Practice protecting a target**. Attempt escape once
and quit. Resume the drill and cast a cantrip. The saboteur reacts to the spell by
disabling the beacon, sending you through the defeat route. In a fresh copy,
avoid casting for two rounds to complete the protection objective. Choose a new
`-Destination` to preserve an earlier playtest.

## Boss entry sequence playtest

Run `./scripts/prepare-boss-sequence-playtest.ps1`, then
`cargo run -p storyforge-tui -- play --pack target/boss-sequence-playtest`.
Choose Ray of Sickness during creation. Prepare it at the courtyard's long rest,
enter the changing-opponent drill, and cast it. The sentinel clears poison,
restores hit points, and gains Shield as it enters the phase. Check the log for
the order, then quit and resume to verify the phase does not trigger again.
