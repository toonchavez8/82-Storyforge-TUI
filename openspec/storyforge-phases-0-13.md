# Storyforge implementation plan

Status: Phases 0 through 5 complete; Phase 5.2 is active.

## Product rules

1. The game sheet remains the product authority. The engine stays reusable and
   campaign-specific writing remains in content packs.
2. The current keyboard model is intentional: `j/k` changes dashboard focus and
   arrows or `w/a/s/d` move inside the focused panel.
3. Rust changes follow the `ratatui-tui` and `rust-best-practices` skills. Public
   APIs get useful documentation, comments explain non-obvious reasons, and
   reducers are backed by focused tests.
4. npm/npx packaging is explicitly out of scope. Do not implement or prepare an
   npm release unless the product owner first adds it back to OpenSpec.

## Phase 0: contracts and documentation

- [x] Preserve the current keyboard behavior in the game sheet.
- [x] Add Guides 05b and 05c to the documentation index and review ledger.
- [x] Choose one terminal-size matrix and one performance-budget table.
- [x] Define the complete save aggregate before schema 1 is frozen.
- [x] Define the Guide 06 to Guide 09 scene-schema migration.
- [x] Update repository milestone status so it describes the actual runtime.
- [x] Keep `play`, `validate`, and `doctor` command behavior consistent.

## Phase 1: character creation hardening

- [x] Load location and market records through `storyforge-content`.
- [x] Use typed shop kinds instead of shop-ID string matching.
- [x] Pass a campaign catalog into creation command validation.
- [x] Enforce creation-stage prerequisites before advancing.
- [x] Separate background, traits, casting style, study interest, and ability
  scores into distinct creation stages.
- [x] Add deterministic digital 4d6-drop-lowest rolls and point buy.
- [x] Give scores below 8 a reroll action and lock scores at 8 or higher.
- [x] Persist the confirmed character for the next TUI launch.
- [x] Stop the TUI from mutating draft fields outside command/event flow.
- [x] Make every creation option expose a readable selection status.
- [x] Show names and consequences in review instead of debug IDs.
- [x] Add tests for market loading, catalog rejection, stage rejection, and UI
  option-state behavior.
- [x] Connect final creation events to the full game aggregate before calling
  Guide 07 complete.

## Phase 2: save, load, and migrations

- [x] Add crash-recoverable temp-file saves, backups, and corrupt-save recovery.
- [x] Save incomplete creation drafts, completed characters, current game state,
  and the gameplay RNG seed/cursor.
- [x] Add the first legacy migration and temporary-directory tests.
- [x] Add autosave-slot validation, campaign fingerprints, and combat state.
- Deferred: add world, quest, social, and inventory aggregates when those
  systems become authoritative.

## Phase 3: scenes and visible checks

- Status: complete.
- [x] Add conditions, effects, choice visibility, scene history, and checks.
- [x] Add deterministic roll results and fail-forward branches.
- [x] Add content migration from target-only choices to typed outcomes.

## Phase 4: combat MVP and vertical slice

- [x] Add the small cantrip, leveled spell, item, and duel slice.
- [x] Complete the launch-to-save-and-resume MVP route.
- [x] Add headless route fixtures for victory, escape, and defeat.

## Phase 5: world exploration and time

- Status: complete.
- [x] Add location graphs, travel distance, journey state, clocks, events, and
  rest rules.
- [x] Preserve selected travel events across saves.

## Phase 5.2: ruleset and character platform

- Status: active; milestones 5.2.1, 5.2.2, and 5.2.3 complete; configured
  creation steps remain in 5.2.4.
- [x] Load and validate versioned ruleset packs selected by campaigns.
- [x] Replace fixed character assumptions with a generic, ruleset-driven source
  model.
- [x] Compile declarative effects and derive character values from that model.
- [ ] Support versioned 2014/2024 SRD profiles and Wands & Wizards mappings.
- [ ] Support generic multiclass progression while allowing packs to forbid it.

## Phase 6: magic, inventory, economy, and crafting

- [ ] Add item instances, shops, prices, spells, preparation, upcasting,
  flexible casting, metamagic, loot, and crafting.

## Phase 7: quests, puzzles, and school life

- [ ] Add quest objectives, deadlines, journal tabs, classes, cohort points,
  puzzles, hints, bypasses, and exams.

## Phase 8: NPCs, factions, and companions

- [ ] Add memories, relationships, faction ledgers, party capacity, companion
  control, personal quests, and departure rules.

## Phase 9: deeper combat and AI

- [ ] Add companions in combat, cover, hazards, reactions, objectives, morale,
  surrender, boss phases, and explainable deterministic AI.

## Phase 10: three-arc campaign foundation

- [ ] Add arc progress, pressures, decisions, world phases, location packs,
  transition previews, endings, and epilogues.

## Phase 11: ASCII, animation, and accessibility

- [ ] Add ASCII borders, no-color mode, reduced motion, transcript mode, art
  variants, and safe timed animation.

## Phase 12: private content and modding

- [ ] Add explicit pack paths, dependencies, namespaced IDs, safe path checks,
  collision diagnostics, and release audits.

## Phase 13: testing, observability, and performance

- [ ] Add unit, integration, property, snapshot, content, migration, and
  scripted-playthrough coverage.
- [ ] Add structured logs, `doctor`, CI, benchmarks, and terminal recovery tests.

## Definition of done for every phase

- The central rule is enforced in core, not in the renderer.
- Successful commands emit serializable events.
- Rejected commands leave state and resources unchanged.
- Content references validate before play.
- The feature survives a save round trip where applicable.
- The TUI explains the rule at the supported compact size.
- At least one focused test proves the phase's main invariant.
