# Phase 07 tasklist: quests, puzzles, and school life

- Status: Guide 14 has playable quest prework. Phase 6 / Guide 13 remains the
  active project phase. An isolated Academy fixture covers a main quest and a
  side quest through discovery, completion, rewards, journal, and resume.
- [x] Add serializable quest/objective definitions and deterministic core
  evaluation for activation, ordered objective transitions, failure,
  completion, and reward-once events. `QuestProgress` supports old payloads
  with defaulted fields. Focused coverage is in `crates/storyforge-core/src/quest.rs`.
- [x] Persist quest progress in `GameState` and integrate replay-checked root
  commands/events. Replay regenerates the ordered transition list and typed
  rewards from the installed `QuestRules` before applying either. Save schema
  11 migrates schema-10 saves with an empty quest map. Core replay, forged
  reward rejection, unmet-start rejection without progress or RNG mutation,
  current save round-trip, and schema-10 migration tests pass.
- [x] Load optional campaign `quests.ron` and include it in the campaign
  fingerprint. Validate unique quest IDs, scoped objective references,
  scenes in start and failure conditions, and recipe and XP reward IDs.
- [x] Install loaded quest rules into the game. Reevaluate after character
  installation and changes to scene history or flags. Apply rewards once,
  including quest progress triggered by another quest's reward.
- [x] Show tracked quests in the journal via `l`. Main, Side, Companion,
  Faction, Class, and Completed use the same saved progress. Locked objectives
  stay hidden. The story tracker lists active quest titles.
- [ ] Add deadlines, remaining-time previews, and journal region and last
  update details. Add quests to the bundled campaign with a save compatibility
  decision for its new fingerprint.
- [ ] Add class attendance and school time.
- [ ] Add cohort point ledger.
- [ ] Add stateful puzzles and hints.
- [ ] Add exam preparation and scoring.

The evaluator currently recognizes story flags, visited scenes, and other
objective states. Inventory, character, clock, puzzle, school, and relationship
predicates remain deferred to their corresponding Phase 7/8 checkpoints.
The two playable quests are in
`crates/storyforge-content/tests/fixtures/academy-quests.ron`. Copy them into
an isolated pack as `quests.ron` before starting a new character. Campaigns
without that file still load and generate the same fingerprint. Replacing a
quest catalog changes the campaign fingerprint. Save schema 11 already
stores the quest state and events.

Verification on 2026-12-02 covered all 610 workspace tests, formatting, locked
check, strict Clippy, Academy and fixture validation, all four ruleset checks,
and Academy doctor. In an isolated 80×24 terminal, Journal Scout discovered
the main and side quests, entered the ring, and saw both under Completed.
Quit and relaunch restored both entries. The save contained one report flag
increment and the Mending Tonic recipe.
