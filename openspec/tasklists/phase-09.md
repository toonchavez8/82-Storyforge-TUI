# Phase 09 tasklist: deeper combat and AI

## Named-zone AI checkpoint — 2026-12-20

- [x] Score target-validated ReachZone goals using speed-limited movement.
- [x] Test movement, replay, resume, and isolated terminal play.
- [x] Score zone control for actions that hold or approach an uncontested zone.
- [x] Allow a boss phase to clear a specified opponent condition on entry.
  Validate its ruleset reference and replay the effect once.

- [x] Add cover, hazards, and interactables. See Fixed cover and Reaction and
  objective checkpoints below.
- [x] Add the supported reaction prompts and prepared counters. See Reaction
  and objective and Boss and prepared-counter checkpoints below; remaining
  Guide 16 trigger types are tracked at the end of this tasklist. The 2014
  Protection route already covers an ally-targeted attack.
- [x] Add the currently modeled combat objectives and surrender. See the
  objective checkpoints below. `ProtectInteractable` covers an
  interactable-backed object; general actor and object targets remain open.
- [x] Add boss phases. See the boss checkpoints below.
- [x] Add legal-action AI scoring and replay details. See the Legal-action
  scoring and Guide 28 checkpoints below.
- [x] Add multi-actor snapshots for the player, opponent, companions, and
  authored encounter allies. See the dated checkpoints below; multi-enemy
  action resolution remains open.

## Fixed cover checkpoint — 2026-12-19

- [x] Add opt-in fixed cover and actor coordinates to the duel battlefield.
- [x] Test pairwise distances, movement, partial defense and Dexterity saves,
  full-cover targeting, validation, and save replay.
- [x] Validate the [public tactical fixture](../../campaigns/tactical-demo/README.md).
- [x] Play the partial-cover drill at 80×24, move into cover, and resume with
  the saved positions.
- [x] Add hazards and interactables to the battlefield.

## Reaction and objective checkpoints — 2026-12-20

- [x] Give each reaction window a saved, increasing prompt ID. Validate the
  trigger and selected command before resolving the existing spell reaction.
- [x] Cover decline, spell interruption, resource use, stale prompts, and replay.
- [x] Add timed, visible hazards, range-checked interactions, and required or
  optional objectives for disabling an interaction or reaching a coordinate.
- [x] Test hazard saves, one-use save penalties, conscious interaction, objective
  victory, movement, replay, and save compatibility.
- [x] Play the ward drill at 80×24 and resume the prior courtyard save.
- [x] Add prepared counters, surrender and morale, the authored objective kinds,
  boss phases, legal-action scoring, and multi-actor snapshots. The dated
  checkpoints below record the supported scope and terminal evidence.

## Legal-action scoring checkpoint — 2026-12-20

- [x] Score legal basic attacks and authored spells using a restricted view of
  public battlefield facts, observed actions, and the opponent's own state.
- [x] Provide six personality packages and bounded authored weights.
- [x] Record scores, the selected index, and encounter RNG tie breaks. Test
  replay, forged decisions, and resume.
- [x] Include spell range and visibility in the legal candidate boundary.
- [x] Add damage-based morale and a saved surrender offer with terms, acceptance,
  and refusal. Test the threshold, blocked actions, and replay.
- [x] Expand legal candidates to the authored objectives, movement, surrender,
  and companion support covered by the Guide 28 checkpoints below.

## Boss and prepared-counter checkpoint — 2026-12-20

- [x] Add ordered boss phases triggered by hit points or completed objectives.
  Apply one phase per event batch and save the active phase.
- [x] Apply phase-specific attack bonuses and cover. Test validation, ordering,
  replay, and resume.
- [x] Add an action to prepare an encounter-authorized counter. Match its spell
  and feature requirements, then resolve the reaction with a ruleset ability
  check. A failed check allows the original spell to resolve.
- [x] Test both counter outcomes and replay, including a save at the prompt.
- [x] Play the sentinel through its Sheltered phase at 80×24 and resume with
  its phase and partial cover intact.
- [x] Play the prepared-counter drill at 80×24. Resume the open prompt and
  verify that a failed check lets the original spell resolve.
- [x] Add the authored objective kinds, phase effects and action changes,
  multi-actor snapshots, and resource-aware companion choices. See the dated
  checkpoints below for each implemented behavior.

## Companion position and resource checkpoint — 2026-12-20

- [x] Expose stable combatant snapshots for the player, opponent, and active
  companions. Record companion movement independently on the battlefield.
- [x] Validate companion aid costs, spend and restore slots, and let Protect
  Player conserve the last slot when a strike is available.
- [x] Test movement, resource use, replay, save round trips, and older social
  save migration. The [Lantern Council](../../campaigns/social-demo/README.md)
  playtest moved Iona to 25 feet and resumed with her position and turn intact.
- [x] Add the currently authored objective kinds, boss effects, and legal
  choices for supported combatants. Keep further phase effects and AI choices
  gated on additional authored scenarios and player evidence.

## Encounter ally snapshot foundation — 2026-12-28

- [x] Add stable encounter-local ally IDs, authored Armor Class, starting hit
  points, and position. Keep these profiles separate from social companions.
- [x] Save current ally hit points and battlefield positions. Older combat
  saves default to an empty ally roster.
- [x] Include living encounter allies in combatant snapshots and show their
  name, hit points, and position in the terminal combat panel.
- [x] Test duplicate IDs, save/resume, and the 120×36 terminal render.
- [x] Publish the ally-target drill as tactical-demo 0.1.8. Accept the exact
  0.1.7 predecessor fingerprint and update saved campaign versions after
  migration. Strict validation reports no warnings or errors.
- [x] Play the Courtyard partner route and resume it manually.
  A fresh tactical-demo `0.1.8` copy was played at 120x30 on 2026-12-29.
  After completing Eli Wren's character creation, the partner drill entered
  combat and a cantrip advanced it to round 2. Quit and reopening restored
  round 2 with the partner at 8 HP and 5 feet. Strict validation reported zero
  warnings and errors; `doctor` passed. The copy stayed under `target`.

## Ally-targeted attacks and 2014 Protection — 2026-12-28

- [x] Add stable-ID ally attack targets through attack validation, damage,
  replay, and save/resume. Keep the player and opponent paths unchanged.
- [x] Add the 2014 Protection Fighting Style to both 2014 SRD catalogs. Offer
  its reaction only with a shield, a visible attacker, and another ally within
  5 feet; resolve the attack with the correct combined d20 mode and spend the
  player's reaction once.
- [x] Add an authored terminal attack on the courtyard partner and verify the
  stable-ID HP update in the rendered combat panel. Register exact content
  predecessors for tactical-demo 0.1.8.
- [x] Add reaction decline, Protection use, and save/resume coverage at the
  pending reaction prompt.
- [x] Play the shield-equipped 2014 Protection route in the Observatory
  practice circle and verify the partner attack is paused and resolved with
  Disadvantage after choosing Protection.
- [x] Run deterministic core and TUI tests, strict content validation, and the
  locked workspace verification suite.

## Survival and surrender objectives — 2026-12-20

- [x] Complete survival objectives after the specified number of full rounds.
- [x] Complete surrender objectives after acceptance, with morale required in
  the encounter definition.
- [x] Test event replay and save round trips. Play both tactical drills,
  including a resumed survival round and a migrated prior tactical save.

## Named-zone objectives — 2026-12-20

- [x] Allow a required or optional objective to reference a named tactical zone.
  Validate the reference and complete the objective when the player enters it.
- [x] Guide the simulation policy toward the zone using legal movement. Test
  validation, completion, replay, terminal play, and simulation in an isolated
  courtyard drill.

## Escape-zone objectives — 2026-12-20

- [x] Complete an escape through a named zone after the other required
  objectives are satisfied. Route the encounter through its escape target.
- [x] Verify ordering, replay, terminal play, and simulation of the escape.

## Timed boss conditions — 2026-12-21

- [x] Allow a boss phase to apply a ruleset condition to its opponent for a
  bounded number of rounds. Validate references and duration.
- [x] Record the effect once, verify replay and forged events, and play the
  isolated Shield drill through resume.

## Opponent escape goals — 2026-12-21

- [x] Score an authored escape goal toward a named zone, then let the
  opponent escape from that zone. Respect boss action restrictions.
- [x] Validate the optional escape scene route and verify movement, outcome,
  replay, resume, and isolated terminal play.

## Boss action changes — 2026-12-21

- [x] Allow phases to add and remove opponent actions. Retain the resulting
  action set across later phases and save resume.
- [x] Validate changes and require an AI profile. Test phase ordering, replay,
  save compatibility, and the isolated terminal drill.

## Temporary helper expiry — 2026-12-21

- [x] Emit an expiry event at the authored round boundary and remove the
  active helper while preserving its used call for the encounter.
- [x] Verify replay, forged early expiry, save/resume, and the isolated
  Observatory terminal route. Legacy saved helpers expire on the next round
  advance after their deadline.

## Caster dismissal — 2026-12-21

- [x] Let the player dismiss an active helper without spending a turn. Record
  the dismissal and prevent another call in the same encounter.
- [x] Verify event validation, save compatibility, and terminal dismissal
  after resume.

## Summon capacity — 2026-12-21

- [x] Validate an optional encounter limit on active helpers. Count only
  helpers still within their lifetime and reject calls beyond the limit.
- [x] Verify replay, save/resume, and the Observatory route where dismissal
  frees capacity for a different helper.

## Objective morale — 2026-12-21

- [x] Allow specific completed objectives to reduce opponent morale once.
  Validate objective references and preserve the accounted set in saves.
- [x] Verify surrender thresholds, replay, and the isolated Observatory route.

## Intimidation — 2026-12-21

- [x] Add an optional once-per-encounter ability and skill check that can reduce
  morale. Validate the skill against the active ruleset.
- [x] Verify success, failure, forged results, save/resume, and terminal surrender.


## Item retrieval objectives

- [x] Add an authored retrieval objective that awards one stackable inventory
  item through a nearby player or helper interaction.
- [x] Validate the interaction and item references. Reject duplicate retrievals
  and inventory failures before consuming the interaction.
- [x] Test inventory changes, replay, save round trips, and the isolated
  courtyard terminal route.

## Companion terrain movement

- [x] Charge companions for difficult terrain along their movement path,
  including when the player and opponent have crossed.
- [x] Verify movement, replay, save resume, and the isolated Lantern Council
  terminal drill.

## Opponent surrender demands

- [x] Score an opt-in Force Surrender goal when the opponent can communicate,
  within range and subject to boss action restrictions.
- [x] Save the pending response. Accept through the defeat route or refuse and
  advance the round. Verify replay, invalid actions, and terminal resume.

## Protected targets

- [x] Add a timed protection objective and an opt-in Disable Target AI goal.
  Validate target references and prevent conflicts with player interactions.
- [x] Require the opponent to be in range and respect boss restrictions. Route
  failure of a required objective through defeat and preserve the result.
- [x] Test protection, failure, replay, and the isolated terminal drill.

## Ordered boss entry effects

- [x] Apply a bounded sequence of typed healing and condition effects on phase
  entry. Preserve the existing single-effect form.
- [x] Validate condition references and effect bounds. Verify ordered replay,
  reject forged effects, and resume the isolated terminal drill.

## Ordered ritual objectives — 2026-12-21

- [x] Add an ordered sequence of distinct, validated interactions to a
  required or optional objective. Enforce prerequisites for players and helpers.
- [x] Show ritual progress and update the Observatory route and simulation.
  Test rejection, replay, and save restoration. Preserve existing progress
  when upgrading Observatory 0.1.2 saves with the exact prior fingerprints.

## Companion ritual participation — 2026-12-21

- [x] Apply the same reach and ordering checks to companion interactions.
  Show authored interaction names in the companion menu.
- [x] Test objective completion, replay, and resume. Observatory 0.1.4
  enables Mira's Pursue Objective tactic and upgrades exact prior saves.

## Companion retrieval objectives - 2026-12-21

- [x] Let companions pursue and retrieve required items when their inventory
  has room. Show carried items on the companion screen.
- [x] Verify direct rejection, suggested movement, replay, and resume.
  The isolated Observatory drill exercises the retrieval route.

  The 80x24 Observatory drill verified recovery, carried inventory after
  resume, and completion of the remaining mirror.

## Companion resource choices - 2026-12-21

- [x] Add a slot-conserving companion tactic to the legal-action scorer.
  Verify strike, approach, urgent aid, exhausted slots, replay, and resume.
  The Lantern Council drill demonstrates the decision at half hit points.

## Further Guide 16 and 28 tactical choices

- [ ] Add the remaining Guide 16 reaction triggers for moving away from an
  engaged actor, an enemy beginning concentration, and hazard activation, plus
  ally-damage reactions beyond the 2014 Protection route. Preserve prompt
  identity, replay checks, and resource costs for each supported trigger.
- [ ] Add general protect-actor and protect-object objectives beyond the
  existing interactable-backed object route.
- [ ] Extend action resolution for the Guide 16 level-five party-versus-three-
  enemies balance fixture after the user supplies source-backed character and
  encounter rules.
- [x] Add deterministic simulation options for an authored support companion
  and a player with exactly one first-level slot before cantrip-only actions.
  The combat-only fixture records player slot use, companion actions, aid, and
  companion slot use; a repeated-seed test verifies deterministic output.
- [ ] Add further boss phase effects or combatant AI actions only when an
  authored scenario and player evidence establish the behavior to support.
  The currently supported objective, phase, and action set is recorded above
  and in the Guide 28 tasklist.
