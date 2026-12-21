# Living world and deeper tactics

## Guide 24

- [x] Add weekly schedules, recurring activities, shop hours, and resource restocking.
- [x] Expose the planner and world-clock controls in the terminal.
- [x] Verify the integrated save and resume route.

## Guide 25

- [x] Add authored attitudes, gifts, cooldowns, milestones, and rumor knowledge.
- [x] Support evidence-based rumor disproof through the living-world rules.
- [x] Verify the integrated terminal route and replay tests.

## Guide 26

- [x] Add regional control, influence, faction reactions, and bounded income.
- [x] Apply regional access, pricing, travel, and skill modifiers in core.
- [x] Verify regional content, replay, and terminal resume.

## Guide 27

- [x] Add staged companion goals, deadlines, and authored arc transitions.
- [x] Schedule downtime, travel, recall, and return summaries.
- [x] Deliver bounded effects and authored rumors on return.
- [x] Verify seven-day skips, save compatibility, and terminal play.

## Guide 28

- [x] Add named zones, visibility links, and cover to tactical encounters.
- [x] Add timed opposing objectives and temporary helpers.
- [x] Connect the Shattered Observatory to the terminal.
- [x] Add deterministic combat simulation reports through the real handler.
- [x] Verify winning, losing, surrender, stealth, and objective routes.
- [x] Resolve undetected, partial, and detected openings with opposed rolls.
- [x] Resolve explicit boss priorities by stable ID and preserve entered phases
  across replay and resume. Existing ordered definitions retain their behavior.
- [x] Score supported legal actions with authored public goals for damage,
  survival, protection, objectives, and resource conservation.
- [x] Add target-validated ReachZone goals and speed-limited movement. Verify
  the isolated Observatory playtest and resume.
- [x] Score uncontested zone control while allowing attacks and objectives.
- [x] Complete authored player objectives on entering a named zone. Verify
  validation, terminal play, replay, and objective-first simulation.
- [x] Support escape through a named zone after required objectives are met.
  Verify the escape outcome, terminal route, and simulation.
- [x] Apply an authored condition-clearing boss entry effect once, with
  ruleset validation and replay coverage.
- [x] Add AI actions for escape and surrender. Review boss phase effects and
  support ordered typed entry effects.

## Verification — 2026-12-19

The workspace suite covers calendar skips and resume, rumor evidence and
disproof, regional control and replay, and companion return after time skips.
`transcript_playthrough` exercises the living-world, regional, companion,
and observatory fixtures through the terminal command handler. Observatory
victory, ritual defeat, stealth, helper resume, and surrender terms followed
by acceptance or refusal after resume pass. Remaining boss and AI requirements
still need review.

All 1,165 workspace tests, formatting, locked checks, strict Clippy, strict
validation of the ten campaign fixtures and three rulesets, and the Academy
doctor pass. An objective-first simulation completed 1,000 runs with 1,000
victories in two rounds each. This measures that policy only.

## Timed boss conditions — 2026-12-21

- [x] Support validated, timed condition application on boss phase entry.
  Verify the isolated tactical drill, replay, and resume.

## Opponent escape goals — 2026-12-21

- [x] Add a named-zone escape goal and a distinct opponent escape outcome.
  Verify the isolated Observatory route and resume.
- [x] Support inventory-backed retrieval objectives with terminal and replay
  coverage in the isolated courtyard drill.
- [x] Add an opt-in Force Surrender goal with a saved player response. Verify
  visibility, boss restrictions, replay, and terminal resume.
- [x] Add Disable Target for protected interactions, with range checks,
  required-objective failure, replay, and terminal play.

- [x] Enforce authored ritual step order for the player and temporary helpers.
  Verify the Observatory sequence, replay, save upgrade, and terminal resume.
