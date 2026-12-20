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
