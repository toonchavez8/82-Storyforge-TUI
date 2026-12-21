# The Shattered Observatory

This public fixture combines named zones, directional visibility, cover, a
hazard, a timed ritual, a companion, a temporary helper, and a boss phase.
The bundled ruleset uses the redistributable 2014 baseline.

Run from the workspace root.

```powershell
cargo run -p storyforge-tui -- validate --pack campaigns/shattered-observatory --strict
cargo run -p storyforge-tui -- play --pack campaigns/shattered-observatory
```

Copy the folder to a temporary location before playing if you want to preserve
the original fixture. Complete character creation. Open Companions with `U` at
the approach and recruit Mira. Choose the open approach, then begin the encounter.
The combat panel shows each actor's zone and the ritual's progress.
The keeper's authored goals prioritize the ritual, damage, and conserving
resources. The transcript records each goal's contribution to legal actions.

To try a keeper that moves to the mirror dais, prepare an isolated copy.

~~~powershell
& ./scripts/prepare-zone-ai-playtest.ps1
cargo run -p storyforge-tui -- validate --pack target/zone-ai-playtest --strict
cargo run -p storyforge-tui -- play --pack target/zone-ai-playtest
~~~

Choose the open approach and enter combat. Spend two turns to watch the keeper
move from the ritual platform to the dais. The combat log records the selected
zone and distance changes. Quit after the first move and reopen the pack to
verify the keeper finishes moving after resume. The script preserves existing
directories. Choose a new destination if the default already exists.

To have the keeper control the dais while pursuing other goals, run
`./scripts/prepare-zone-ai-playtest.ps1 -Destination target/zone-control-playtest -Goal ControlZone`.
Play the new pack with `cargo run -p storyforge-tui -- play --pack target/zone-control-playtest`.
The keeper can act while holding an uncontested zone. If the player enters the
same zone, its control score falls to zero.

1. Align the first mirror to trigger the keeper's phase change and unlock the
   second mirror. The combat panel shows the ritual's completed steps.
2. Move toward the second mirror and align it before the third ritual step.
   The second mirror cannot be used before the first, including by a helper.
   Quit after the first alignment and resume to verify the remaining step.
3. On another run, release the groundskeeper as the optional objective.
4. Try the quiet approach. An approach at least five points above detection
   reaches the high ledge. A margin of zero to four reaches a narrow shelter
   that provides cover only at the entry position. Detection leads to the
   open instrument floor. The log shows both rolls and the outcome.
5. Call the lantern mote and direct it to a mirror within its range. Its
   availability and expiry survive a save and resume. To see expiry, call it,
   spend two more rounds without directing it, and inspect the combat log.
   Choose **Dismiss lantern mote** to end it immediately without spending
   the turn. The mote can be called only once per encounter.

For encounters with multiple helpers, set `max_active_summons: Some(1)` in
the tactical definition to allow one active helper at a time. Dismissal or
expiry frees capacity for another uncalled helper.

Prepare the isolated two-helper route with
`./scripts/prepare-summon-capacity-playtest.ps1`, then run
`cargo run -p storyforge-tui -- play --pack target/summon-capacity-playtest`.
Choose the quiet approach, call the lantern mote, then dismiss it. The mirror
echo becomes available. Choose a fresh destination to repeat the route.

To see an objective affect morale, run
`./scripts/prepare-objective-morale-playtest.ps1`, then
`cargo run -p storyforge-tui -- play --pack target/objective-morale-playtest`.
Choose the quiet approach and align the first mirror. The keeper offers
surrender. Quit and resume to verify the offer remains open.

To test intimidation, run `./scripts/prepare-intimidation-playtest.ps1`, then
`cargo run -p storyforge-tui -- play --pack target/intimidation-playtest`.
Choose the quiet approach and **Intimidate opponent**. The playtest uses DC 1
so the surrender offer is easy to observe. The attempt is available once.
6. Test the surrender route by lowering the keeper's morale, requesting terms,
   and accepting the offer. Let the ritual finish on another run to see defeat.

The deterministic simulation uses an objective-first player policy and the
real combat command handler. It reports exact totals in JSON when requested.

```powershell
cargo run -p storyforge-tui -- simulate combat observatory.encounter.shattered-observatory --pack campaigns/shattered-observatory --runs 1000 --first-seed 1 --max-rounds 30 --output reports/observatory.json
```

Create the output directory first. The simulation is a balance aid. Use the
terminal routes above to evaluate pacing and readability.

To play an opponent escape goal, prepare an isolated Observatory.

```powershell
./scripts/prepare-escape-ai-playtest.ps1
cargo run -p storyforge-tui -- play --pack target/escape-ai-playtest
```

Take the open approach. Choose **Attempt escape** to advance turns. The drill
sets a high player escape difficulty. The keeper moves
toward the mirror dais and escapes from there. Quit after the first move and
relaunch to verify the remaining route. The drill returns to the approach when
the keeper escapes.

## Ask Mira to pursue the mirrors

At the approach, open Companions with `U`, recruit Mira, set her tactic to
**PursueObjective**, and set control to **Suggested**. Choose the open approach
and begin the encounter. Open Companions to confirm the suggested action.
Advance a round with a player action, then return to confirm the next suggestion.
Mira aligns the first mirror, moves toward the second, and can align it when
within reach. Save and resume after the first alignment to check progress.

## Have Mira recover the supplies

Prepare an isolated retrieval drill in a fresh directory.

```powershell
./scripts/prepare-companion-retrieval-playtest.ps1
cargo run -p storyforge-tui -- play --pack target/companion-retrieval-playtest
```

Open Companions with `U`, recruit Mira, and select **PursueObjective**.
Set control to **Suggested**, take the open approach, and begin the
encounter. Confirm the suggested move and advance a round as needed.
Confirm **Recover the rations** when Mira is in range. Her companion panel
lists the recovered item. Continue toward the mirrors and save and resume
after recovery to check that her inventory and ritual progress persist.
