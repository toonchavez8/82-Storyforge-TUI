# Phase 07 tasklist: quests, puzzles, and school life

- Status: Partial prework only. Phase 6 / Guide 13 remains the active project
  phase until Guide 13 is complete. Guide 14 checkpoint 1 now has core quest
  evaluation, root command/event replay, and save migration; content loading
  and all player-facing school, puzzle, and journal flows remain open.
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
- [ ] Load and validate campaign quest definitions, objective references,
  start/failure conditions, and typed rewards.
- [ ] Add deadlines and journal tabs.
- [ ] Add class attendance and school time.
- [ ] Add cohort point ledger.
- [ ] Add stateful puzzles and hints.
- [ ] Add exam preparation and scoring.

The evaluator currently recognizes story flags, visited scenes, and other
objective states. Campaign definition loading and cross-reference validation
are still open. Inventory, character, clock, puzzle, school, and relationship
predicates remain deferred to their corresponding Phase 7/8 checkpoints.
