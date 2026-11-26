# Storyforge implementation plan

Status: Phase 6 / Guide 13 is active. Earlier phases and remaining 5.2.5/5.3
data-adapter work stay tracked at their recorded completion states.
Phase 6 core checkpoints 1 (inventory), 2 (integer economy), 3 (magic), and
4 (crafting) pass. Root item commands now add and remove stacks and unique
items, and equip or unequip owned instances. Checkpoint 5 validates optional
item profiles and enforces minimum-level, option, and feature equipment
requirements during commands and event replay. Item definitions carry
namespaced tags and pack-configured attunement limits and requirements are
available through commands and replay. Save schema 10 migrates schemas 2–9,
including defaults for attunement, loot claims, recipe knowledge, and duel
conditions. Equipped
formula modifiers feed the `c` sheet, checks, combat,
and rest recovery without persisting derived bonuses. Optional tag-aware
equipment incompatibilities are validated and enforced on equip and replay.
Root purchases and sales now apply revision-bound quotes atomically to saved
currency, inventory, and shop stock. Sale events reject quest items and unique
items that are equipped or attuned; shops buy back only products with an
explicit policy. The core loot table validates entry weights and IDs and
selects deterministically from the seeded stream. Root loot claims now grant
typed rewards atomically, replay-check the selected entry and snapshots, and
persist collected container IDs. Optional `loot.ron` campaign content is
fingerprinted and validates scene, table, item, inventory-profile, and reward-
kind references. Root magic commands now travel through serializable events;
the engine resolves validated class profiles and grants from the ruleset,
rechecks event batches against the same profile and spell catalog, and permits
preparation only when both the profile and world location allow it. Root
exploration casts apply and replay-check typed `SceneFlag` effects. Targeted
casts apply typed damage, healing, resource, condition, and story-flag effects
through replay-checked events in exploration and one-opponent duels. The `p`
spellbook stages casts with `z`, shows the target, cast mode, and effects, and
waits for Enter before dispatch; Tab switches duel targets, left/right cycles between
Signature free casts and available slots, and Esc cancels. `R` performs a
one-hour short rest and restores configured short-rest resources without
restoring HP or slots. Conditions are visible and expire by round, with
configured effects for the supported opponent response and Advantage behavior.
A typed single-target saving throw with save-for-half is implemented for
Diffindo; other save-effect variants, resistances, and area targets remain
unsupported. Rictusempra now makes a ranged spell attack that incapacitates an
opponent through its next duel response; its source speed-halving clause is
not modeled. Flipendo now uses a Strength save for 1d10 bludgeoning damage on
failure and half on success, pushing 5 feet per spellcasting modifier on
failure or 5 feet on success; nonpositive modifiers push 0 feet. Prone remains
open until standing actions exist. Deprimo now uses
a Strength save for 5d8 bludgeoning damage against visible creatures within
120 feet, with half damage on success and one additional d8 per slot above 3rd.
Upcast dice join the selected save branch's base roll before damage is halved.
Ritual casting, prone, and flat-surface collapse remain open. Episkey is playable in both W&W
catalogs. It heals with
2d4 plus the casting ability modifier, gains a d4 per higher cast level, and
uses the duel's bonus action. Opponents must be visible, within 10 feet, and
neither undead nor constructs. Optional
`shops.ron` and `recipes.ron` catalogs now load, affect campaign fingerprints,
validate world/item/inventory references, and build core runtime rules. No
prices or potion recipes have been invented for Academy or Wands & Wizards.
New-game `GameState` seeds its shop stock from the loaded catalog, and resume
preserves saved stock. Scene `LearnRecipe` effects persist known recipe IDs,
and campaign validation rejects missing recipe references. Root `CraftRecipe`
now requires a known recipe and the configured location, tool, character, and
ingredients; it resolves the declared check, commits the deterministic result,
advances the clock and schedule hooks, and regenerates the event batch during
replay. Content validation checks skill/ability, location, and tool references.
The `b` Crafting screen now previews learned recipes and confirms available
crafts with Enter, including check details, ingredients, projected time, and
due schedule hooks. Academy demo now includes the Mending Tonic sample recipe;
W&W still has no authored potion recipe. The `I` inventory screen now shows grouped
character-creation grants separately from runtime inventory, with item details
and profile-backed equipment actions; lowercase `i` shows the live compact
sidebar. The `S` shop screen supports buy and eligible sell offers with
quantity quotes, root commands, and location checks in both command handling
and replay. Academy's Lantern Row Apothecary sells potion supplies and a Ward
Pin, and buys crafted Mending Tonic. A tonic can also be drunk from inventory
for quality-based healing. A Flawed dose leaves the player Nauseous until the
next scene. The `p` spellbook lists catalog-backed
known-spell details, exposes preparation only for prepared-spell profiles, and
uses the W&W known-spell policy. Remaining W&W spells still need typed effects.
The Academy demo Mending Tonic is an original sample;
no recipe values have been added to standalone W&W. Root spell learning is now gated to a replay-checked
`GameCommand::LevelUp` that uses configured single-class progression rows for
spell gains, replacement limits, slots, and Sorcery Point maxima while
preserving spent uses. Long rests restore configured resources and spell slots
through recovery snapshots in `Rested`; schema 9 reads schema-8 HP-only events
with empty snapshots. The `u` screen now stages configured level-up spell gains
and optional replacements, then dispatches the core command from Review. It
also selects profile-defined Metamagic options when a class progression row
adds them; choices stay staged until Review and replay validates the result.
Metamagic option costs and pair compatibility are now typed rules validated in
both W&W catalogs. Generic per-level class and school choice grants can be
validated, staged until Review, applied through option effects, and checked
during replay. Both W&W catalogs now declare 49 school-feature choices across
class levels 6, 10, 14, and 18, filtered by the selected school and prior
feature requirements. Intellect's level-3 Diverse Studies grant now stages both
level-one features for its selected School, plus the required Auror Training or
Natural Remedies proficiency choices. Willpower's level-20 Signature Spell
selection now records two already-known third-level spells; the 22 page-65
third-level spells are cataloged, and only the 18 unstarred general spells are
class-granted. Each selected Signature Spell now has one free level-three cast
that recharges on a short or long rest. Willpower's page-11 Fierce Spell is
profile-backed at level 3 and raises effective cast level by one or two for two
Sorcery Points per level, without using another learned Metamagic option.
W&W level-up Review offers the fixed hit point gain or a replayable hit die roll.
Ruleset-configured XP thresholds now gate single-class level-up; named XP awards
apply through replay-checked events, and the Academy brass-seal route grants 300
XP. Academy and the standalone 2014/2024 SRD profiles use the common 5e level
threshold curve. W&W uses that same curve by inference because the supplied PDF
does not specify one. Stupefy and Rennervate now use typed spell attacks and
condition effects in the supported one-opponent duel: Unconscious skips the
opponent response and grants Advantage to attacks against it, while Rennervate
removes it from a visible target within 10 feet. Natural-20 ranged spell
attacks double only their on-hit damage dice, and replay reconstructs that
damage from the attack roll. Other condition rules,
individual feature mechanics, Resistant Spell, other Metamagic transformations,
broader spell targeting, and multiclass progression remain open. Extended
Spell now doubles supported condition durations of at least one minute up to
24 hours; mapping that time to six-second combat rounds is an implementation
inference. Reparifors now heals 1d8 plus one additional d8 per slot level above
first in both W&W catalogs. Touch is represented as five feet, an implementation
mapping; targets are visible creatures without an undead or construct exclusion.
Ferula also supports its source-backed healing in both packs: twice the
spellcasting ability modifier to a visible target within 30 feet at or below
half HP. Bandaging and Medicine stabilization benefits remain open; additive
effect defaults keep save schema 10 unchanged.
The source's disease and condition cures remain unsupported.
Flexible
Casting is configured for all three W&W Casting Styles at level 2, with profile-backed creation
costs and a spellbook conversion flow. Core rechecks Sorcery Point and slot
snapshots during replay, temporary slots are consumed before permanent slots
and expire on long rest, and duel bonus actions reset each round. Defaulted
save fields preserve schema 10. Core also validates learned Metamagic choices
and pairings, calculates typed Sorcery Point costs, and consumes points on
replay-checked direct and targeted casts.
Checkpoint 6's craft, inventory, shop, and spellbook panels are implemented. Save
migration preserves matching
campaign fingerprints;
optional buyback defaults off.
The current work remains at Guide 13 / Phase 6. Continue through the guides in
order; reaching Guide 23 will complete Phase 23 / version `1.23.1`. npm/npx
packaging stays out of scope.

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
5. The current guide-sequence target is to advance through Guide 23 and track
   that endpoint as Phase 23 / target version `1.23.1`. OpenSpec tasklists still
   record implementation evidence; Guide 21's npm/npx release work stays out
   of scope.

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
- [x] Add conditions, effects, choice visibility, scene history, and checks;
  the root choice command rechecks hidden, disabled, and flag-condition gates.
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

- Status: active; milestones 5.2.1 through 5.2.4 are complete. Academy
  level-one creation now includes ruleset-driven cantrip and spell picks with
  W&W's class counts, and both W&W packs carry numeric level 1–20 Casting
  Style magic tables. Full baseline adapters, complete spell data, school
  progression, and cross-profile creation fixtures remain in 5.2.5.
- [x] Load and validate versioned ruleset packs selected by campaigns.
- [x] Replace fixed character assumptions with a generic, ruleset-driven source
  model.
- [x] Compile declarative effects and derive character values from that model.
- [ ] Support versioned 2014/2024 SRD profiles and Wands & Wizards mappings.
- [ ] Support generic multiclass progression while allowing packs to forbid it.

## Phase 6: magic, inventory, economy, and crafting

- [x] Add deterministic item instances, stack/capacity rules, protected quest
  items, equipment slots, and schema-3 persistence with legacy save migration.
- [x] Add non-negative integer currency, basis-point pricing, revisioned shop
  quotes, and atomic purchase validation.
- [x] Add a standalone core magic rules module for learning, level-up
  replacement, known/prepared profiles, slot progression, cantrip scaling,
  upcasting, and typed effect plans.
- [x] Add core recipe definitions and an atomic ingredient-to-result
  transaction with deterministic unique outputs.
- [x] Validate optional ruleset item inventory profiles for positive slot
  costs and valid stack limits.
- [x] Wire stack additions and removals through serializable root commands and
  events, preserving atomic rejection and refusing stale inventory events.
- [x] Add unique-item root commands and serializable events with deterministic
  IDs, content-rule checks, and stale-event protection.
- [x] Connect stack additions and removals to root command/event handling with
  loaded inventory rules and stale-event protection.
- [x] Wire equip/unequip commands through root item events with ownership and
  content-defined slot validation.
- [x] Enforce content-driven minimum-level, option, and feature requirements
  before equipping; validate references and recheck requirements during event
  application.
- [x] Add typed item formula modifiers, validate their targets and references,
  and recalculate the ruleset-driven character sheet from equipped instances.
- [x] Add namespaced item tags, optional pack-configured attunement limits and
  eligibility, equipment-derived values in engine checks and combat, and
  tag-aware compatibility checks with strict content validation.
- [x] Persist currency and shop stock; wire revision-bound purchases and
  opt-in buyback sales through atomic root commands/events.
- [x] Add the validated core weighted-loot table and unbiased seeded selector,
  recording random-stream consumption for later event replay.
- [x] Wire one-time loot claims and typed item/currency grants through root
  events, persist claimed containers in schema 6, and load/validate optional
  campaign `loot.ron` content.
- [x] Route typed magic commands through root `GameCommand`/`GameEvent` batches;
  resolve per-class policies and spell grants from ruleset content (with
  explicit profile fallback), recheck replay against current spell state, and
  require both a prepared profile and a rest-safe location for preparation.
- [x] Open spell learning only during the root level-up command. The interactive
  `u` screen stages configured gains and replacements until Review.
- [x] Resolve typed target spell effects in exploration and one-opponent duels;
  check application snapshots and following enemy turns during replay.
  Unconscious skips the duel opponent's response and grants Advantage to attacks
  against it. Natural-20 ranged spell attacks double only on-hit damage dice,
  with replay deriving the effect from the recorded attack roll. Other
  condition mechanics remain open.
- [x] Let level-up select profile-configured Metamagic options. Core cast
  commands validate learned options and pair compatibility, calculate typed
  Sorcery Point costs, and consume points through replay-checked direct and
  targeted casts. Flexible Casting and cast-time Metamagic selection now use
  the existing spellbook. Extended Spell applies its pack-configured duration
  transformation to eligible typed condition effects after upcasting; other
  transformations remain open.
- [x] Implement Willpower's PDF page-11 Fierce Spell independently of its
  learned Metamagic options, with a class-level unlock, typed Sorcery Point
  costs, an effective-level cap against the highest available slot, direct and
  targeted command replay, and a staged `h` spellbook control. Save schema 10
  remains unchanged.
- [x] Apply W&W class hit die progression to maximum HP. Level-up Review
  offers a fixed gain or a recorded roll. Keep existing damage and derive
  earlier levels at their fixed gains when loading older saves.
- [x] Allow W&W level-up exchanges for cantrips and leveled spells under a
  shared limit. The picker filters by the original spell's category and the
  next level's slot limit. Core checks the result during dispatch and replay.
- [x] Add ruleset-configured XP thresholds and named scene awards. Gate level-up
  in core and the TUI, replay-check award claims, prevent duplicate claims, and
  render XP through configured character-sheet fields. Academy grants 300 XP
  for the brass seal. The W&W threshold curve is an explicit 5e inference from
  the supplied PDF, which defines no separate XP table. Supported pack upgrades
  preserve prior saves without changing schema 10.
- [ ] Add remaining class/school feature mechanics, condition rules, saving
  throws, resistances, area-target spell resolution, and multiclass progression.
- [x] Complete shop/recipe content validation and build the required TUI screens.
- [x] Connect crafting to root commands, content loading, check/time handling,
  and TUI; add full content validation.
- [x] Add inventory, shop, spellbook, and craft screens.
- [x] Verify the Academy route from recipe choice to Lantern Row purchase,
  equipment bonus, brewing, resale, return travel, and save resume.
- [x] Use the Academy Mending Tonic in exploration or a duel. Apply healing
  and the scene status from the dose's quality. Check the dose and the entire
  dice and enemy response batch before replay writes any changes.

## Phase 7: quests, puzzles, and school life

- Preparatory work exists for Guide 14 checkpoint 1: quest evaluation, root
  command/event replay, and schema-11 save migration. This does not advance the
  project phase; Phase 6 / Guide 13 remains active until its open runtime work
  is complete.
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
