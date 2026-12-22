# Phase 07 tasklist: quests, puzzles, and school life

- Status: Guide 14 has a bundled Academy route covering quests, classes,
  puzzles, and exams. Isolated fixtures cover timed quests and alternate
  schedules. The broader Phase 5 and 6 gaps remain tracked separately.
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
- [x] Add absolute world-clock deadlines, remaining time, region, and last
  transition time. Reevaluate on clock changes and fail at the exact boundary
  before granting rewards. Travel, rest, craft, and wait display deadline
  warnings. The map offers a wait preview with selectable durations and schedule hooks.
- [x] Add a main and side quest to the bundled campaign. Academy 0.1.148
  accepts the exact 0.1.147 fingerprint, preserves existing state, adds the
  inscription stall, and records prior visits to the practice lanes. The
  timed fixture remains an isolated pack addition.
- [x] Add scheduled class invitations, on-time and late attendance, skipping,
  authorized excuses, missed sessions, and typed effects. Attendance advances
  the shared clock and enters the authored scene. Optional `school.ron`
  validates references and intentional overlaps, and contributes to the
  campaign fingerprint. The `K` screen exposes the schedule and actions.
- [x] Add a cohort point ledger. Class outcomes record authored reasons, day,
  source session, and transition sequence. Rankings are derived from the ledger.
  The `H` screen shows standings and recent changes. Replay verifies awards.
- [x] Add training progress and feature unlocks. Attendance awards points to
  validated subjects, and crossing the threshold applies a typed ruleset
  feature once. Excess is retained when configured. `K` shows progress.
- [x] Add seeded sequence puzzles with saved progress, skill and story hints,
  item costs, pressure, bypasses, resets, and a success flag. The `P`
  screen supports answers and shows revealed positions. Optional `puzzles.ron`
  validates references and contributes to the campaign fingerprint. Replay
  regenerates transitions and checks the seed against the game seed.
- [x] Add matching, logic-grid, and rune-translation puzzles. Logic grids
  require exactly one solution. Translation validates every glyph, and the
  terminal shows prompts, clues, and the alphabet. All kinds share saved
  progress, hints, bypasses, and replay checks.
- [x] Add exam preparation and scoring. Optional `exams.ron` combines
  attendance, learned notes, one preparation, a ruleset-aware final check,
  and optional assistance. The terminal previews consequences and shows the
  saved score breakdown. Replay regenerates the check and verifies the score.

The evaluator recognizes story flags, visited scenes, objective states, and
absolute deadlines. Inventory, character, clock-condition, puzzle, school, and
relationship predicates remain deferred to their corresponding Phase 7/8 checkpoints.
The bundled Academy contains the main practice-ring quest and the side-passage
quest. The same pack includes school sessions, cohort points, training, four
puzzle kinds, and the Charms exam. See the README school-route playtest.

The timed quest and alternate school schedules remain isolated fixtures.
When replacing a school fixture in an isolated pack, remove `exams.ron` if the
fixture does not include the class referenced by the bundled exam. The bundled
ruleset already contains rune chalk and the grounds stall. Save schema 11
stores the quest and school state.

For the deadline playtest, copy `academy-timed-quests.ron` over `quests.ron` in
an isolated pack. Open the Side journal and inspect the deadline and region.
Press `m`, `W`, and Enter to confirm the default one-hour wait. The quest fails
at Day 1 01:00. Quit and resume to verify the failed status and last update.
Legacy untimed quest events still replay.

For training play in the bundled route, attend Metamorphosis I at 01:00 and II
at 02:00. The `A` action becomes available after the second session. Resume to
verify the feature remains active. The isolated training fixture uses a shorter
schedule for focused tests.
Verification on 2026-12-02 covered all 610 workspace tests, formatting, locked
check, strict Clippy, Academy and fixture validation, all four ruleset checks,
and Academy doctor. In an isolated 80×24 terminal, Journal Scout discovered
the main and side quests, entered the ring, and saw both under Completed.
Quit and relaunch restored both entries. The save contained one report flag
increment and the Mending Tonic recipe.

## Exam results in Memories - 2026-12-21

- [x] Show the completed assessment in the Keen Mind journal. The isolated
  Academy playtest retained the failed Charms Assessment after resume.

Run scripts/prepare-keen-mind-hints-playtest.ps1 with a fresh destination such
as target/keen-mind-exam-playtest. Play the copy, press m then W, select 30
minutes, and confirm. Press Esc, then X, prepare, and take the exam.
Open the journal with L and move right to Memories. Quit and resume to verify
the recorded result.
