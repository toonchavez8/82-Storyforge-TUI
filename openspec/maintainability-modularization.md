# Maintainability and modularization

## Scope

This rule applies across the Rust workspace from December 22, 2026 onward.
Keep production modules focused on a clear responsibility. Split large files
where the resulting names and boundaries make the code easier to navigate.
Tests may remain grouped when shared setup and scenarios make them readable.
Keep public interfaces, save compatibility, and runtime behavior stable during
structural changes.

Document module responsibilities and explain ownership, invariants, legacy
compatibility, and subtle control flow where the code alone leaves questions.
Maintain comments alongside the code they describe. Public APIs retain useful
documentation.

## Work list

- [x] Record the rule in the project instructions and continuation goal.
- [ ] Review production files across all crates and record their responsibilities.
- [x] Split `storyforge-tui/src/app.rs` into focused modules for application
  state, saves, spellbook, level-up, world interactions, and input as appropriate.
- [x] Move durable save loading, backup rotation, compatibility recovery, and
  atomic writes from the application root into `app/save_io.rs`.
- [x] Split `storyforge-core/src/engine.rs` around coherent command and rule
  responsibilities while preserving event replay boundaries. Shared spell
  contexts, the public `GameEngine` API, and command adapters now live in
  focused child modules; the root retains shared state and test wiring.
- [x] Split `storyforge-tui/src/ui.rs` by rendering responsibility.
- [x] Split ruleset loading, catalog inspection, and validation helpers into
  focused modules.
- [x] Split `storyforge-content/src/validation.rs`.
- [x] Split core combat setup, persistent area, and runtime state models while
  preserving the public combat facade and save schemas.
- [x] Review the core `magic.rs` and `rules.rs` roots. Magic casting,
  validation, profiles, replay, scaling, and event models already live in
  focused children; `rules.rs` is a short public facade over typed definition
  modules. No extra root split improves those boundaries.
- [x] Move `CreationCommand` and `CreationEvent` into the documented
  `creation/protocol.rs` boundary while preserving their public re-exports.
- [x] Split campaign progress models and replayable event types from campaign
  validation and runtime transition planning, preserving public re-exports.
- [ ] Continue reviewing large production files across all crates and split
  where distinct responsibilities benefit from named modules.
- [x] Split the shared-clock simulation root into schedule, calendar, restock,
  living-world, and boundary modules while preserving public imports and saved
  data shapes.
- [x] Separate rumor models, deterministic transmission planning, and event
  replay while preserving the existing `Rumor*` imports.
- [x] Split the TUI combat simulator's CLI/reporting layer from its encounter
  policy and deterministic fixture runner.
- [x] Extract the headless combat route fixtures from `storyforge-tui/src/main.rs`
  into `headless.rs`, preserving CLI arguments and the shared test character
  helper path.
- [x] Move optional campaign catalog readers from
  `storyforge-content/src/loader.rs` into `loader/catalogs.rs` while preserving
  load order and fingerprint inputs.
- [x] Move lossless legacy character conversion from
  `storyforge-core/src/character_model.rs` into `character_model/migration.rs`,
  preserving public conversion methods and their test coverage.
- [x] Move crafting requests, replay events, and typed errors into
  `storyforge-core/src/crafting/protocol.rs` while preserving serialized
  event shapes and the established crate-level API.
- [x] Move item requests and replay events into
  `storyforge-core/src/item_command/protocol.rs` while preserving their
  serialized event shapes and established module and crate APIs.
- [x] Move relationship rule construction, command planning, and state
  application into `storyforge-core/src/relationship/runtime.rs` while keeping
  saved state and protocol types at their existing paths.
- [x] Run formatting, locked checks, strict Clippy, workspace tests, and
  relevant terminal and save-resume checks after each structural migration.

## Initial inventory

The December 22 review found approximately 32,000 production lines before the
test module in `engine.rs`, 17,700 in `app.rs`, and 10,800 in `ui.rs`.
The corresponding counts for content `ruleset.rs` and `validation.rs` were
4,900 and 3,200. Core `rules.rs`, `magic.rs`, and `creation.rs` also merit a
responsibility review. These counts guide prioritization. Module boundaries
follow the code's responsibilities.

## Application split verification

The application workflows now live in focused modules under
`storyforge-tui/src/app/`. Save decoding, migrations, and published Academy
fingerprints are separated from input, routing, world interactions, creation,
level-up, spellbook, inventory, and terminal workflows. The application root
retains shared state and the existing test scenarios.

Formatting, locked workspace checks, strict Clippy, and all 1,757 workspace
tests passed. Strict Academy, Wands & Wizards, and 2014 and 2024 SRD validation
and the campaign doctors passed. An isolated Befuddlement and Finite Incantatem
terminal playtest and subsequent resume passed.

## Rendering split verification

The TUI rendering modules separate layout, transcript, character sheets,
combat, inventory, spellbook, journal, school, and world screens. The root
keeps the public rendering entry points and existing snapshot tests.

Formatting, locked checks, strict Clippy, all 1,757 workspace tests, strict
content validation, and campaign doctors passed. The isolated dispel terminal
route and its subsequent resume passed.

## Event replay split

Event replay now has separate modules for campaign batches, crafting, spell
casts, magic, and state transitions. Transition handlers cover world state,
combat, time, inventory, quests, and encounters. An exhaustive dispatcher
preserves event order and distinguishes a skipped event from a stopped batch.
The engine still contains command and rule resolution code that needs further
separation.

Focused tests cover replay after a skipped award and stopping at an invalid
paired event.

Formatting, locked checks, strict Clippy, all 1,761 workspace tests, strict
content validation, and campaign doctors passed. The isolated Academy Lumos
route displayed the observed marker in Memories before and after resume.

## Follow-up inventory

The production portions below were reviewed after the replay split. The
boundaries describe candidates for extraction, with shared types retained
where ownership is clear.

| File | Responsibilities to separate |
| --- | --- |
| Core `engine.rs` | Shared state and module wiring; command dispatch, spell contexts, and public API are split into child modules |
| Core `engine/replay/campaign.rs` | Ordered campaign-aware dispatcher; Inspiration / Foresight, social, combat / rest, item / crafting, and world handlers live in focused child modules |
| Core `engine/replay/campaign/social.rs` | Companion conversations and turns, relationship interactions, companion goals, regional transitions, and faction replay |
| Core `engine/replay/campaign/combat.rs` | Delayed spells, reactions, short and long rests, combat actions, and targeted spell batch replay |
| Core `engine/replay/campaign/items.rs` | Item use, crafting, potion deconstruction, and magic-item identification batch replay |
| Core `engine/replay/campaign/world.rs` | Scene-authorized observation and tracking checks, living-world event validation, and direct aging, residence, and sunlight application |
| Core `quest.rs` | Quest definitions, registries, and command/event models; deterministic state evaluation lives in `quest/evaluation.rs` |
| Core `economy.rs` | Stable currency and shop API facade, shared transaction errors, and grouped economy tests |
| Core `economy/money.rs` | Non-negative currency arithmetic and deterministic integer price modifiers |
| Core `economy/shop.rs` | Revisioned product stock, quote validation, opening hours, and atomic buy/sell transactions |
| Core `engine/scene_checks.rs` | Stable engine-facing facade for check modifiers, exam actions, and check resolution |
| Core `engine/scene_checks/{modifiers,exams,resolution}.rs` | Configured check modifiers; exam actions; active/passive, travel, stealth, and secret check resolution |
| Core `heroic_inspiration.rs` | Shared feature eligibility and reroll logic, scene-choice planning/replay, and the stable engine-facing facade |
| Core `heroic_inspiration/{cipher,exam,investigation}.rs` | Domain-specific preview, reroll command planning, and event replay for each check family |
| Core `state/events.rs` | Serializable `GameEvent` protocol; keep variants centralized because nested event families would change the saved RON shape without an explicit compatibility design |
| Content `ruleset.rs` | Manifest and loaded-pack types, filesystem loading, and the stable public validation entrypoint |
| Content `ruleset/validation.rs` | Ordered cross-catalog diagnostics; focused spell, effect, profile, condition, and character-catalog checks remain in named children |
| Core `rules.rs` | Typed definitions for abilities, items, spells, features and progression |
| Content `validation.rs` | Campaign references, scene effects, quests, social and encounter validation |
| Core `magic.rs` | Spell preparation, casting, metamagic and effect scaling |
| Core `creation.rs` | Draft/stage state and engine facade; protocol types in `creation/protocol.rs`; configured validation and completion in sibling modules |
| Core `state.rs` | Game state, event definitions and scene rules |
| Core `character_model.rs` | Character sources, derived values, formulas and grants |
| Core `companion_world.rs` | Goals, downtime assignments, commands and replay |
| Core `campaign_progress.rs` | Arc, pressure, decision and saved progress models; validation and runtime transitions now live in `campaign_progress/rules.rs` |
| Core `simulation.rs` | Stable facade; schedule, calendar, restock, living-world, boundary, and rumor model/planning/replay responsibilities live in named children |
| TUI `ui/character.rs` | Character sheet layout, dynamic fields and display formatting |
| TUI `ui/creation.rs` | Creation presentation facade; catalog details, stage summaries, selectable rows, and ability editors live in `creation/{details,story,actions}.rs` |
| TUI `ui/story.rs` | Story facade; narrative panel and detail-grid rendering live in `story/panel.rs`, while action lists and contextual shortcuts live in `story/actions.rs` |
| Core `combat/` modules | Continue reviewing action, AI, battlefield, objective, and reaction boundaries |
| Core `inventory.rs` | Item instances, equipment, capacity and validation |
| TUI `ui/combat.rs` | Combat-rendering facade; battle panels, actions, pending reactions, combat updates, and status render in `ui/combat/{battle,actions,reactions,updates,status}.rs` |
| TUI `ui/layout.rs` | Main frame selection and compact/standard body layout; chrome, dice-tray, and shared pane rendering live in `ui/layout/{chrome,dice_tray,panes}.rs` |
| TUI `ui/world.rs` | Focused-screen dispatch and shared world text helpers; screen renderers live in `ui/world/{campaign,companions,investigations,regions,relationships,school}.rs` |
| TUI `app.rs` | Shared application state and workflow coordination; save-file operations live in `app/save_io.rs`, save envelope models in `app/save_types.rs`, rest selection flows in `app/rest/{short,long}.rs`, and navigation and transient workflow types in their owning app modules |
| TUI `app/save_migrations.rs` | Compatibility facade; `save_migrations/published.rs` owns exact release gates and version updates, `creation.rs` owns configured-draft step migrations, and `backfills.rs` owns idempotent missing-state repairs |
| TUI `app/combat_ui.rs` | Combat workflow facade; `combat_ui/actions.rs` owns legal action and target selection, while `combat_ui/reactions.rs` owns pending reaction choices and command dispatch |
| TUI `app/spellbook/casting.rs` | Staged-cast facade; setup, target/area/condition choices, and confirmation live in `casting/{setup,targets,resolution}.rs`, while spell-list movement and preparation feedback live in `options.rs` |
| TUI `app/rest.rs` | Module facade that re-exports short-rest and long-rest draft types from focused child modules |
| TUI `app/routing.rs` | Keyboard routing and screen transitions; navigation types are re-exported by `app.rs` |
| Core `companion.rs` | Companion definitions, commands, actions and replay |
| Core `level_up.rs` | Plan validation, spell choices and resource grants |
| Core `regions.rs` | Regional definitions, influence, income and travel |
| TUI `app/creation_ui.rs` | Creation screen input and navigation |

Continue reviewing the smaller production modules as each related change is
made. A line count alone does not determine a module boundary.

## Creation protocol split — 2026-12-29

The serializable `CreationCommand` and `CreationEvent` enums now live in
`storyforge-core/src/creation/protocol.rs`, which documents their role as the
creation and replay protocol. `creation.rs` retains the draft and stage state,
creation results, and engine facade, and re-exports both enums at their existing
public paths. The enum variants, fields, serde names, save representation, and
event ordering are unchanged. Configured validation, command handling,
completion, and event application remain in their existing focused siblings.

Formatting, the focused creation tests (16 passed), locked workspace check,
strict all-target/all-feature Clippy, and the all-feature workspace suite
(1,924 passed, 3 existing ignored) passed. Strict Academy validation reported
20 scenes with no diagnostics. Wands & Wizards, D&D 2014, and D&D 2024 strict
ruleset validation reported zero warnings or errors; Academy doctor reported
`ok`. Core rustdoc generated without warnings after correcting the two links
that moved with the event docs. The broader production-file audit remains open
for their children and other responsibilities across the workspace.

The adjacent root review found `magic.rs`'s 465 production lines centered on
the `MagicRules` aggregate and command facade; casting, costs, profiles,
validation, scaling, replay, and event models already have named children.
`rules.rs` has 33 production lines before its grouped tests and re-exports the
typed definition modules. Neither root needs another layer; review of their
children remains part of the workspace audit.

## Campaign progress model and rules split — 2026-12-29

Campaign definitions, saved progress, commands, changes, and campaign events
now live in `storyforge-core/src/campaign_progress/models.rs`. Validation,
command planning, transition application, and condition evaluation live in
`campaign_progress/rules.rs`. The root re-exports the same public types and
retains a crate-visible re-export for `condition_met`, so existing callers keep
their paths. Serialized fields and event order did not change. The grouped
tests still cover RON save/resume, replay, rejected transitions, and exact
campaign changes.

Formatting, the focused campaign tests (2 passed), locked workspace check,
strict all-target/all-feature Clippy, and all-feature workspace tests (1,924
passed, 3 existing ignored) passed. All 107 terminal transcript playthroughs
passed. Strict Academy (20 scenes), Wands & Wizards (271 options), D&D 2014
(53 options), and D&D 2024 (122 options) validation reported no diagnostics;
Academy doctor reported `ok`. Core rustdoc generated without warnings. No
campaign content or save schema changed.

## Ruleset validation split

Ruleset validation now separates spell inspection, condition and spell checks,
magic profiles, character catalog checks, references, formulas, and typed effect
validation. The root retains loading and the ordering of diagnostics. Shared
reference sets are passed to the validators without changing pack formats.
The large typed effect validator remains a focused follow-up.

Formatting, locked checks, strict Clippy, all 1,761 workspace tests, strict
content validation, and campaign doctors passed. The isolated Academy save
loaded and displayed its remembered observation in the terminal.

## Campaign validation split

Campaign validation now coordinates separate modules for scene indexing,
progression, inventory, creation markets, world routes, and scene choices.
Social checks are grouped by factions, companions, secrets, and relationships.
Scene checks separate perception, hostile spell actions, encounter setup,
effects, and navigation. Recipe checks separate requirements from item
references. The public validation entry point retains deterministic ordering.

Formatting, locked checks, strict Clippy, all 1,763 workspace tests, strict
content validation, and campaign doctors passed. An isolated Academy save
resumed with its inspected aura visible in Memories.

## Core rules definitions split

The rules module now separates editions and abilities, creation, items,
features, spell definitions and validation, casting and targeting, effects,
conditions, classes, the catalog, and sheet definitions. The root reexports
the existing public names. Tests remain grouped with their shared fixtures.
Serialized names and runtime behavior remain unchanged.

## Character creation split

Creation command handling, ruleset-configured choices, event application, and
character completion now have separate modules. The root retains the shared
draft and command types and reexports the existing entry points. Event order
and the saved draft format remain unchanged.

## Magic rules split

Magic casting, scaling, class profiles, costs, validation, replay, and
serializable models now live in separate modules. The root retains the rules
interface and reexports the existing types and functions. Saved event names
and spell resolution order remain unchanged.

## Spell application replay split

The engine delegates replay to modules for attacks, saves, areas, restoration,
conditions, dispels, movement, interruptions, and state changes. The dispatcher
selects the typed effect family. Each family validates its recorded snapshot
and retains the original event ordering and rejection behavior.

## Character model split

The character model now separates ability adjustments, transactional grants,
derived values, and formula evaluation. The aggregate and its serialized fields
remain in the model root. Public entry points retain their existing names.

Formatting, locked checks, strict Clippy, all 1,765 workspace tests, strict
pack validation, and campaign doctors passed. The isolated character sheet
displayed the derived values and features after save resume.

## State and event schema split

Session state, authored scene rules, and serialized events now live in separate
modules. The event variants remain together to preserve their public names and
save representation. The large event enum is a schema boundary.

Formatting, locked checks, strict Clippy, all 1,765 workspace tests, strict
validation, and campaign doctors passed. The isolated Langlock route and its
saved duel resumed successfully.

## Character and combat rendering split

Character sheets now separate panel rendering, field selection, formatting, and
canvas composition. Combat rendering separates the board, actions, updates,
status, and reaction prompts. Existing UI entry points and layout behavior remain
unchanged.

Formatting, locked checks, strict Clippy, all 1,765 workspace tests, strict
validation, and campaign doctors passed. An interactive terminal displayed the
character sheet and restored the combat board on exit.

## Saving throws and check modifiers split

The engine separates spell saving throws from shared ability, armor, and
exhaustion modifiers. Tests retain access to the same rule boundaries.

Formatting, locked checks, strict Clippy, all 1,765 workspace tests, strict
validation, and campaign doctors passed. The isolated Finite Incantatem
playtest rolled with disadvantage and resumed the duel.

## Inventory, world, and terminal routing split - 2026-12-23

Inventory now separates storage, equipment, content rules, and errors. Companion
planning separates validation, schedules, goals, assignments, planning, and
application. Combat actions and hostile spell validation live alongside the
combat models. Level-up and regional operations have focused modules.

The engine separates rest actions, recovery, magical adrenaline, spell targeting,
and world condition eligibility. Terminal action routing is grouped by workflow.
The dispatcher retains the original priority for overlapping actions and active
panels. Event display is grouped by spell, combat, and other events.

Public names and serialized models remain unchanged. Tests stay with shared
fixtures where that improves readability. Continue the production-file audit
for the remaining large modules.

Formatting, locked checks, strict Clippy, all 1,770 workspace tests, strict
content validation, and campaign doctors passed. The isolated interactive
terminal opened the character sheet, crafting, inventory, and spellbook,
returned to the story, and exited cleanly.

## Spell resolution and command split - 2026-12-23

The engine now separates spell target requirements, ordered targeted effects,
area resolution, crafting commands, and scene checks. Shared state and command
dispatch remain in the engine. The module boundaries preserve the public
interfaces, event order, and saved representation.

Formatting, locked checks, strict Clippy, all 1,774 workspace tests, strict
pack validation, and campaign doctors passed. The isolated terminal transcript
cast Finite Incantatem with Befuddlement active, recorded disadvantage, and
resumed the duel with the remaining conditions intact. The production-file
review remains active.

## Combat and spell resolution split - 2026-12-23

The engine separates combat maneuvers, saving-throw penalties, social actions,
and action resolution. The duel dispatcher shares prepared state with focused
weapon, unarmed, spell, maneuver, and miscellaneous action resolvers. Immediate
actions retain their original checks and event ordering.

Spell dice, damage, condition, movement, and resource planning have separate
modules. Scene choices, quests, school commands, class events, and magical
transformations also have focused modules. The remaining engine production
code and other large modules stay on the review list.

Formatting, locked checks, strict Clippy, all 1,778 workspace tests, strict
validation of the Academy, Wands & Wizards, both SRD profiles and wizard
campaigns, and campaign doctors passed. The isolated Finite Incantatem
terminal route recorded disadvantage and resumed the duel.

## Engine workflow split - 2026-12-23

The engine separates inventory, magic, targeted casting, condition turns,
sustained actions, dispels, journeys, world time, and tactical turns.
Weapon attacks, damage, hostile casting, reactions, and movement have focused
modules. Shared state and command routing retain their existing interfaces.

Formatting, locked checks, strict Clippy, all 1,781 workspace tests, strict
pack validation, and campaign doctors passed. The isolated Finite Incantatem
route recorded disadvantage and resumed the duel. The production-file
review remains active for the engine and other large modules.

## Engine methods and command routing - 2026-12-23

Duel, world, crafting, and rest previews have focused modules. Dispatch,
sunlight, spell effects, hit points, movement, and encounter setup are also
separated. Command routing delegates to the relevant workflow and preserves
early exits before postprocessing. The engine retains shared state and schemas.

Formatting, locked checks, strict Clippy, all 1,781 workspace tests, strict
pack validation, and campaign doctors passed. The isolated Finite Incantatem
terminal route recorded disadvantage and resumed the duel. Continue reviewing
other large production files.

## Content effect validation split - 2026-12-23

The content validator routes atomic effects to focused modules for passive
traits, checks, spells, combat, travel, and grants. The shared reference set
retains sibling effects for validations that check resource grants. The root
match remains exhaustive so new effects require an explicit routing decision.

Formatting, locked checks, strict Clippy, all 1,786 workspace tests, strict
pack validation, and campaign doctors passed. The isolated Deception bonus
and potion resume route also passed.

## Character creation UI split - 2026-12-23

The TUI separates catalog options and descriptions, creation events, step
confirmation, and ability controls. The same application methods retain their
visibility and route decisions through the existing core commands.

The production-file review remains active for the remaining large modules.

Formatting, locked checks, strict Clippy, all 1,791 workspace tests, strict
pack validation, and campaign doctors passed. An isolated terminal session
selected Species, Background, Class, and ability increases, then resumed at
Wizard Skills. The split preserves the original method bodies.

## Companion rules split - 2026-12-23

Companion models remain in the public module. Definition validation,
conversation offers, command planning, and event application now live in
focused modules. The conversation availability check is shared with planning.
The serialized models and public interfaces retain their existing names.

## Combat model split - 2026-12-23

Encounter setup and targeting models now live in `combat/setup.rs`, persistent
spatial areas in `combat/area.rs`, and active duel state and saved pending
effects in `combat/state.rs`. The `combat` root remains the public facade and
reexports the existing types. Combat tests remain grouped with their shared
fixtures. Serialized model names and fields are unchanged.

Formatting, locked workspace checks, strict Clippy, and all 1,791 workspace
tests passed; three tests were ignored by their existing annotations. Strict
Academy campaign and Wands & Wizards ruleset validation passed, as did the
Academy campaign doctor. The terminal transcript suite passed all 107
playthroughs, including save and resume routes.

## Spellbook workflow split - 2026-12-28

The TUI's 959-line `app/spellbook/options.rs` combined Flexible Casting,
Metamagic staging and cast previews, and spell catalog/preparation helpers.
Moved those responsibilities into `flexible_casting.rs`, `metamagic.rs`, and
the smaller `options.rs`, respectively. Each module now documents its role.
The existing `App` method visibility and gameplay event and save models stay
unchanged; the shared application tests remain grouped in `app.rs`.

Formatting, locked workspace check, strict Clippy, all 1,793 workspace tests
(3 ignored), strict Academy and Wands & Wizards validation, and the Academy
doctor passed. The transcript suite includes 107 terminal playthroughs with
spellbook casting and resume coverage. No campaign content or save schema
changed.

## Core engine module split - 2026-12-29

The core engine now places the public `GameEngine` construction and inspection
methods in `engine/api.rs`, deterministic command adapters and campaign gates
in `engine/command_dispatch.rs`, and borrowed spell request/resolution contexts
in `engine/spell_contexts.rs`. The `engine.rs` root retains the shared engine
state, cross-cutting type facade, module wiring, and grouped tests. It has 964
lines before the main test module; that test module remains together because
its fixtures and scenarios share setup. New cross-module items are limited to
`pub(super)`, and public command functions keep their existing re-export path.

No gameplay events, serialized fields, save schema, or content versions
changed. Verification on this layout passed formatting, locked workspace
check, strict all-target/all-feature Clippy, and the all-feature workspace
suite: 1,924 passed and 3 existing ignored tests. Strict Academy validation
reported 20 scenes with zero diagnostics; Wands & Wizards, D&D 2014, and D&D
2024 ruleset validation reported zero warnings or errors. Academy doctor
reported `ok`; the full suite includes all 107 transcript terminal
playthroughs. `cargo doc --locked -p storyforge-core --all-features --no-deps`
also passed after repairing seven broken intra-doc links in replay, magic, and
typed damage-rule documentation. The wider production-file audit remains open
for `magic.rs`, `rules.rs`, `creation.rs`, and other large responsibilities.

## TUI save-file recovery module — 2026-12-29

Save paths, backup rotation, corrupt-file archiving, exact-fingerprint recovery,
migration-aware load coordination, and recoverable writes now live in
`storyforge-tui/src/app/save_io.rs`. The application root keeps the save
envelope and migration types and imports the same internal entry points, so
save serialization and behavior stay unchanged. The module documents that
ownership boundary; filesystem helpers needed by existing tests remain scoped
to the application module.

Formatting, locked workspace check, strict all-target/all-feature Clippy, and
the all-feature workspace suite passed. This includes the Windows accessibility
snapshot, save migration and backup recovery tests, and all 107 terminal
transcripts. Strict Academy, Wands & Wizards, D&D 2014, D&D 2024, and Wizard
campaign validation reported zero diagnostics. Academy and Wizard doctor
reported `ok`. No save schema, content version, or serialized field changed.

## Spellbook object-target workflow split — 2026-12-30

Unattended and opponent-held object selection, preview summaries, and
object-centered Darkness positioning now live in
`storyforge-tui/src/app/spellbook/object_targets.rs`. The general cast setup,
slot, target, and confirmation flow stays in `casting.rs`; `spellbook.rs` owns
the module wiring. The split keeps the UI behavior cohesive while preserving
the existing spellbook state and input actions. The new module documents its
responsibility and the one-axis object-position limit.

The TUI save/resume test and isolated line-oriented terminal playthrough cover
the new object target. Final workspace checks and content validation are
recorded in the Phase 5.2 Darkness review entry.

## Edition-specific SRD save history — 2026-12-30

Split the long SRD fingerprint ledger into `save_fingerprints/srd/dnd_2014.rs`
and `save_fingerprints/srd/dnd_2024.rs`. Each file owns its edition's published
ruleset and campaign history; `save_fingerprints/srd.rs` routes lookups and
keeps the existing call sites unchanged. The migration data remains exact and
edition-specific. The split stays covered by the full workspace suite and
strict Clippy; the new Tactical Shift ruleset and campaign predecessor mappings
also pass the focused migration regression and strict content validation.

## Core memory timeline split — 2026-12-30

Moved timeline reconstruction out of the core `memory.rs` API and type module
into `memory/trace.rs`. Event-specific remembered knowledge now lives in
`memory/trace/knowledge.rs`, while visible aura reconstruction remains isolated
in `memory/aura.rs`. This separates the growing event walk from public memory
types and keeps each event recorder near its related logic. Tests remain in the
existing core module. No serialized state or save schema changed.

## Monster Hunting memory modules — 2026-12-30

Added `memory/trace/hunting.rs` for track-study and sensed-location
reconstruction from the event log; `memory/trace/school.rs` owns the quest and
class recorders. `ui/journal/memories.rs` coordinates entry ordering, while
`memories/world.rs` owns scene, travel, and tracking formats and
`memories/character.rs` owns progress and learned-content formats. `journal.rs`
keeps journal tab routing and shared screen rendering. The split keeps
deterministic recall in core and campaign-title resolution in the TUI, with no
persistent-state or save-schema changes. Module docs and comments explain
study timing, why an out-of-range result cannot provide a location, and the
active invitation check used during event reconstruction.

## Disguise inspection memory module — 2026-12-30

`memory/trace/inspections.rs` owns latest-per-condition-and-observer
reconstruction for validated disguise checks. The timeline coordinator routes
the event, and `memories/world.rs` formats the saved result for the journal.
This keeps event-derived recall in core and presentation in the TUI. The
event's exact DC and roll remain the source of truth; no persistent state or
save schema changed.

## Active scene-check memory module — 2026-12-30

Added `memory/trace/checks.rs` for reconstructing the latest active check per
authored scene choice. The event-walk coordinator routes `AbilityCheckRolled`
events and the core public memory type remains in `memory.rs`. The TUI's
`memories/world.rs` resolves the authored choice label and formats the saved
result. Passive checks and check events without a linked scene choice are not
recorded. Event history remains authoritative, with no serialized state or
save-schema change. The line-oriented terminal transcript and interactive
80x24 route exercise the authored Arrival check, quit, resume, and verify
Memories. The full all-feature suite passes with 2,043 tests and three ignored,
including all 108 terminal transcripts, and strict Clippy passes.

## Shared-clock simulation split — 2026-12-30

`simulation.rs` now re-exports its established public types and keeps the
existing grouped simulation tests. Schedule resolution, calendar occurrences,
restock policy, living-world transitions, boundary ordering, and simulation
errors live in focused children under `simulation/`. Existing resource and
rumor code stays behind the same facade.

The 787-line rumor module also had separate model, planning, and replay
responsibilities. `simulation/rumors/model.rs` owns authored definitions and
saved knowledge, `planning.rs` owns deterministic hearing and transmission
plans, and `replay.rs` validates knowledge events. `rumors.rs` retains the
existing `Rumor*` re-exports and grouped tests.

The public paths, event variants, serde fields, and saved living-world shapes
are unchanged; no migration or content version changed. Formatting, locked
workspace check, strict all-target/all-feature Clippy, and all-feature tests
pass (2,043 passed, three ignored; 637 TUI unit tests and 108 terminal
transcripts). Strict Academy, W&W, D&D 2014 and 2024 ruleset, and Wizard
campaign validation report zero diagnostics. Academy doctor reports `ok`.
The living-world wait/resume terminal transcript passed.

## Combat simulation runner split — 2026-12-30

`simulate.rs` owns CLI options, campaign setup, and report output.
`simulate/runner.rs` owns event accounting, the encounter loop, and the
repeatable fixture. Its `runner/policy.rs` module owns player action selection
and support-companion choices. This leaves the simulator's responsibilities
in named modules while preserving its CLI behavior and keeping all encounter
resolution in the existing core handler.
The support and one-slot simulation test, strict Clippy, and full workspace
suite pass. No save data changed.

## Headless route fixture module — 2026-12-31

Moved the deterministic victory, escape, and defeat route fixture from
`storyforge-tui/src/main.rs` into `headless.rs`. The module owns its route
selection, authored-choice conversion, fixture character, engine setup, and
checkpoint/resume path. `main.rs` retains the Clap command shape and dispatch.
The fixture character remains re-exported at the crate root because simulation
and existing TUI tests use the same valid character setup.

The refactor preserves command-line arguments, route outcomes, RNG behavior,
and save serialization. The three existing checkpoint/resume tests pass, and
all three `headless --route` CLI paths return their expected campaign endings.
Formatting, locked workspace check, strict all-target/all-feature Clippy, the
all-feature workspace suite, strict Academy and W&W validation, and Academy
doctor all pass. The suite includes all 108 terminal transcript tests.

## Optional campaign catalog loader split — 2026-12-31

Moved optional quest, school, puzzle, exam, relationship, faction, companion,
secret, progression, loot, shop, and recipe file readers into
`storyforge-content/src/loader/catalogs.rs`. The campaign loader retains scene
discovery, load ordering, market files, source path collection, and fingerprint
assembly. Public `load_campaign` and `LoadedCampaign` paths remain unchanged.

Missing-file defaults, typed parse errors, catalog order, and fingerprint input
ordering are unchanged. The content crate's 380 unit tests and 11 integration
tests pass. `cargo fmt --all --check`, locked workspace check, strict Clippy,
and the all-feature workspace suite pass (2,076 passed, 10 ignored, including
all 108 terminal transcripts). Strict Academy and W&W validation report zero
diagnostics; Academy doctor reports `ok`.

## Character aggregate legacy migration module — 2026-12-31

Moved `CharacterAggregate::from_legacy`, `from_legacy_with_catalog`, and the
private legacy-choice helper into
`storyforge-core/src/character_model/migration.rs`. The adapter remains
lossless under `legacy.*` IDs and applies pack-defined options only through
the existing catalog path. Public method paths and the co-located migration
tests are unchanged. No serialized field or save schema changed.
The 16 focused `character_model::tests` pass. Formatting, locked workspace
check, strict Clippy, and the all-feature workspace suite pass (2,076 passed,
11 ignored, including all 108 terminal transcripts). Strict Academy and W&W
validation report zero diagnostics; Academy doctor reports `ok`.

## Crafting protocol module — 2026-12-31

Moved `CraftingCommand`, `CraftingEvent`, and `CraftingError` into
`storyforge-core/src/crafting/protocol.rs`. The core-level exports and
serialized command and event variants remain unchanged; recipe definitions,
resolution, and atomic inventory application stay in `crafting.rs`. No save
field or schema changed.
The 10 focused crafting tests pass. Formatting, locked workspace check, strict
Clippy, and the all-feature workspace suite pass (2,076 passed, 11 ignored,
including all 108 terminal transcripts). Strict Academy and W&W validation
report zero diagnostics; Academy doctor reports `ok`.

## Relationship runtime module — 2026-12-31

Moved relationship catalog validation, command planning, state application,
visible aura construction, and the event-to-command adapter into
`storyforge-core/src/relationship/runtime.rs`. `RelationshipRules`, saved
relationship state, command/event definitions, and gift/milestone model
modules retain their existing paths. No saved shape or gameplay behavior
changed.
The 9 focused relationship tests pass. Formatting, locked workspace check,
strict Clippy, and the all-feature workspace suite pass (2,076 passed, 11
ignored, including all 108 terminal transcripts). Strict Academy and W&W
validation report zero diagnostics; Academy doctor reports `ok`.

## Item command protocol module — 2026-12-31

Moved `ItemCommand` and `ItemEvent` into
`storyforge-core/src/item_command/protocol.rs`. The parent retains validation,
event application, and grouped command tests, and re-exports both types at the
same module and crate paths. The serialized variants and fields are unchanged;
no save schema or runtime behavior changed.

All 12 focused item-command tests pass, including the existing event
serialization round trip. `cargo fmt --all --check`, locked workspace check,
strict all-target/all-feature Clippy, and the all-feature workspace suite pass,
including all 108 terminal transcripts. Strict Academy and W&W validation
report zero diagnostics, and Academy doctor reports `ok`.

## TUI navigation-state module — 2026-12-31

Moved the screen identifier, journal tab, identity field, and dashboard focus
types from the application root to `storyforge-tui/src/app/navigation.rs`.
The module documents their UI-local ownership: routing and rendering share
these values, while serializable gameplay state remains in `storyforge-core`.
`app.rs` re-exports `Screen`, `IdentityField`, and `Focus` at their existing
public paths and keeps `JournalTab` crate-visible at its existing path.

No input behavior, rendering, event ordering, saved data, or save schema
changed. Formatting, locked workspace check, strict all-target/all-feature
Clippy, and the all-feature workspace suite pass, including 651 TUI unit tests
and all 108 terminal transcripts. Strict Academy and standalone W&W validation
report zero diagnostics; Academy doctor reports `ok`. The broader production
module review remains open.

## TUI workflow-state types — 2026-12-31

Moved rest drafts and selection modes to `app/rest.rs`, inventory entry view
models to `app/inventory.rs`, shop modes and entries to `app/shop_ui.rs`,
level-up workflow state to `app/level_up/workflow.rs`, and Flexible Casting
draft types to `app/spellbook/flexible_casting.rs`. `app.rs` retains the same
crate-visible re-exports, so callers and tests keep their existing paths. The
new types describe unsaved UI workflow state; serialized gameplay state stays
in core and the save schema is unchanged.

Formatting, the locked workspace check, strict Clippy, and the all-feature
workspace suite pass with 2,084 tests passed and 11 ignored, including 651 TUI
unit tests and all 108 terminal transcripts. Strict Academy and standalone W&W
validation report no diagnostics, and Academy doctor reports `ok`. No manual
terminal route was needed because this extraction changes neither input nor
rendering.

## Save document types — 2026-12-31

Moved save envelopes and payloads, the legacy envelope, load results,
compatibility inputs, prior-SRD fingerprints, and recognized schema constants
to `app/save_types.rs`. Decode, migration, save I/O, fingerprint, and test code
still resolve the types through the existing `app::` module aliases. Field
names, serde defaults, save schema 13, and migration behavior are unchanged.

The focused TUI check, formatting, locked workspace check, strict Clippy, and
all-feature workspace tests pass (2,084 passed, 11 ignored), including 651 TUI
unit tests and all 108 terminal transcripts. Strict Academy and standalone W&W
validation report zero diagnostics, and Academy doctor reports `ok`. Save and
migration tests pass. No manual route was needed because the extraction does
not change terminal behavior.

## Rest workflow split — 2026-12-31

Split the mixed rest-selection workflow into `app/rest/short.rs` for Hit Die,
slot-recovery, and short-rest spell-exchange choices, and `app/rest/long.rs`
for spell preparation, cantrip exchange, and mastery exchange. `app/rest.rs`
remains the compatibility facade for the existing draft and mode paths. The
command dispatch, event handling, and save behavior are unchanged.

Formatting, the locked workspace check, strict all-target/all-feature Clippy,
and the all-feature workspace suite pass (2,084 passed, 11 ignored), including
651 TUI unit tests and all 108 terminal transcripts. Strict Academy and
standalone W&W validation report zero diagnostics, and Academy doctor reports
`ok`. No manual route was needed because the refactor changes no interaction.

## Rendering layout split — 2026-12-31

Kept top-level size selection, start-menu, and compact/standard body placement
in `ui/layout.rs`. Moved header/footer and derived character status into
`ui/layout/chrome.rs`, dice animation and history into `dice_tray.rs`, and
bordered pane wrapping and scrolling into `panes.rs`. The root re-exports the
names used by existing UI modules and tests; rendered layouts and input behavior
are unchanged.

Formatting, locked workspace check, strict all-target/all-feature Clippy, and
all-feature workspace tests pass (2,084 passed, 11 ignored), including 651 TUI
unit tests and all 108 terminal transcripts. Strict Academy and standalone W&W
validation report zero diagnostics, and Academy doctor reports `ok`. Layout
snapshots passed; no manual route was needed for the structural split.

## World screen rendering split — 2026-12-31

Kept focused-screen dispatch and shared world text helpers in `ui/world.rs`.
Moved the relationship, companion, region, investigation, campaign, and school
screen renderers into `ui/world/` modules named for each responsibility. The
dispatcher and shared helper paths remain stable for the rest of the UI.
Rendering and input behavior are unchanged.

Formatting, locked workspace check, strict all-target/all-feature Clippy, and
the all-feature workspace suite pass (2,084 passed, 11 ignored), including 651
TUI unit tests and all 108 terminal transcripts. Strict Academy and standalone
W&W validation report zero diagnostics; Academy doctor reports `ok`. No manual
route was needed because the refactor does not change an interaction or layout.

## Campaign replay split — 2026-12-31

Moved Heroic Inspiration spending and Foresight selection replay into
`engine/replay/campaign/inspiration.rs`. The campaign dispatcher still checks
the same variants in the same order. The helper distinguishes unhandled events,
valid applied batches, and invalid batches so replay still stops at the first
altered event. No event variant, serialized field, save schema, or command
behavior changed.

The 2,084 passing all-feature workspace tests include 921 core tests, 651 TUI
unit tests, and all 108 terminal transcripts; 11 tests remain ignored.
Formatting, locked workspace check, strict all-target/all-feature Clippy,
strict Academy and standalone W&W validation, and Academy doctor all pass.
No manual terminal route was needed for this replay-only structural split.

The same review found that `state/events.rs` is primarily the one serializable
`GameEvent` enum. Splitting its variants into nested event enums would change
RON variant tags, so it remains centralized pending an explicit compatibility
design; this is a format constraint, not an unfinished extraction.

## Campaign social replay split — 2026-12-31

Moved companion, relationship, companion-world, regional, and faction replay
handlers into `engine/replay/campaign/social.rs`. A shared `ReplayContext`
supplies the already validated runtime rules and catalogs. The dispatcher still
checks event groups in their original order, and invalid batches still stop at
their first event. No gameplay rule, `GameEvent` variant, serialized field, or
save schema changed.

Formatting, locked workspace check, strict all-target/all-feature Clippy, and
all-feature tests pass (2,084 passed, 11 ignored), including 921 core tests,
651 TUI unit tests, and all 108 terminal transcripts. Strict Academy and
standalone W&W validation report zero diagnostics; Academy doctor reports
`ok`. No manual terminal route was needed for this replay-only structural split.

## Campaign combat and rest replay split — 2026-12-31

Moved delayed spell checks, combat reactions, short-rest recovery and
exchanges, long-rest preparation and exchanges, combat actions, and targeted
spell batches into `engine/replay/campaign/combat.rs`. Its focused helpers run
in the original order and preserve each event batch's consumed count and
stop-on-invalid behavior. No command rule, `GameEvent` variant, serialized
field, or save schema changed.

Formatting, locked workspace check, strict all-target/all-feature Clippy, and
all-feature tests pass (2,084 passed, 11 ignored), including 921 core tests,
651 TUI unit tests, and all 108 terminal transcripts. Strict Academy and
standalone W&W validation report zero diagnostics; Academy doctor reports
`ok`. No manual terminal route was needed for this replay-only structural split.

## Campaign item and world replay split — 2026-12-31

Moved item-use, crafting, potion-deconstruction, and magic-item-identification
batch replay into `engine/replay/campaign/items.rs`. Moved scene-authorized
observations and tracking plus aging, substance, residence, sunlight, and
additional-opponent checks into `world.rs`. Observation and living-world
handlers keep direct application separate from events that still pass through
the generic event applier. The dispatcher retains event order and rejection
behavior; no event or save format changed.

Formatting, locked workspace check, strict all-target/all-feature Clippy, and
all-feature tests pass (2,084 passed, 11 ignored), including 921 core tests,
651 TUI unit tests, and all 108 terminal transcripts. Strict Academy and
standalone W&W validation report zero diagnostics; Academy doctor reports
`ok`. No manual terminal route was needed for this replay-only structural split.

## Quest evaluation split — 2026-12-31

Moved deterministic quest transitions and saved-progress validation into
`quest/evaluation.rs`. Quest start, deadlines, objective convergence, terminal
state, and one-time rewards remain one ordered evaluator. `quest.rs` re-exports
the same public `evaluate_quest` path. Definitions, command/event models,
serialized fields, and save compatibility stay unchanged.

All 2,084 all-feature workspace tests pass with 11 ignored, including 921 core
tests and all 108 terminal transcripts. Formatting, locked workspace check,
strict all-target/all-feature Clippy, strict Academy and standalone W&W
validation, and Academy doctor pass. Existing quest tests cover deadline,
reward, and objective-order behavior; no manual terminal route was needed for
this core-only structural split.

## Heroic Inspiration module split — 2026-12-31

Moved cipher, exam, and investigation preview, command planning, and replay
handlers into named children under `heroic_inspiration/`. The parent retains
shared feature eligibility and resource checks, die reroll behavior, scene
choice planning/replay, existing `heroic_inspiration::*` entrypoints, and the
grouped tests. Invalid batch handling and event order are unchanged.

Formatting, locked workspace check, strict all-target/all-feature Clippy, and
all-feature tests pass (2,084 passed, 11 ignored), including all 108 terminal
transcripts. Strict Academy and W&W validation report zero warnings or errors;
Academy doctor reports `ok`. No manual terminal route was needed for this
core-only structural split.

## Ruleset validation split — 2026-12-31

Moved the ordered cross-catalog validation pass and travel-check modifier
validation into `ruleset/validation.rs`. `ruleset.rs` retains pack loading,
manifest types, and the same public `validate_ruleset` entrypoint. Diagnostic
codes, severity, and order are unchanged; no pack content or runtime rule
changed.

All 2,084 all-feature workspace tests pass with 11 ignored, including 381
content tests and all 108 terminal transcripts. Formatting, locked workspace
check, strict all-target/all-feature Clippy, strict Academy and standalone W&W
validation, and Academy doctor pass. The OpenSpec review does not add or alter
edition rules.

## Economy module split — 2026-12-31

Moved `Money` and `PriceModifiers` into `economy/money.rs`, and the shop
products, revisioned quotes, receipts, opening-hour checks, and atomic purchase
and sale operations into `economy/shop.rs`. `economy.rs` preserves the
established public paths and shared `EconomyError`; grouped economy tests stay
at the facade. No price, stock, serialization, or save behavior changed.

The eight focused economy tests and all 2,084 all-feature workspace tests pass
(11 ignored, including all 108 terminal transcripts). Formatting, locked
workspace check, strict all-target/all-feature Clippy, strict Academy and W&W
validation, and Academy doctor pass. No manual terminal route was needed for
this core-only structural split.

## Scene check modules — 2026-12-31

Moved configured ability/proficiency and feature modifiers into
`scene_checks/modifiers.rs`, final exam handling into `exams.rs`, and authored
check, travel, stealth, and secret resolution into `resolution.rs`. The parent
retains the existing engine-facing function paths through re-exports. No check
rules, event ordering, or serialized data changed.

Formatting, locked workspace check, strict all-target/all-feature Clippy, and
all-feature tests pass (2,084 passed, 11 ignored, including all 108 terminal
transcripts). Strict Academy and W&W validation report zero warnings or errors;
Academy doctor reports `ok`. No manual route was needed for this structural
core split.

## Save migration module split — 2026-12-31

Moved published fingerprint acceptance and campaign version updates to
`app/save_migrations/published.rs`, configured character-draft migration to
`creation.rs`, and idempotent character and world backfills to `backfills.rs`.
The `save_migrations.rs` facade preserves the paths used by save decoding,
Academy upgrades, and migration tests. App-level visibility is restricted to
the existing internal callers; test-only helpers remain test-only re-exports.
Migration order, fingerprint gates, saved fields, and save schema 13 are
unchanged.

Formatting, the locked workspace check, strict Clippy, and all-feature workspace
tests pass (2,084 passed, 11 ignored), including 651 TUI unit tests and all 108
terminal transcripts. Strict Academy and standalone W&W validation report zero
diagnostics; Academy doctor reports `ok`. No terminal behavior changed, so no
manual interaction test was needed.

## Spellbook cast workflow split — 2026-12-31

Moved cast initialization and ritual setup to `casting/setup.rs`, staged target,
area, cure, held-object direction, and slot choices to `casting/targets.rs`, and
Foresight checks and command confirmation to `casting/resolution.rs`. Spell-list
movement and preparation feedback now live with the existing list and slot
policy helpers in `spellbook/options.rs`. `casting.rs` remains a small module
facade. App state, command ordering, key bindings, and rule ownership are
unchanged; all 26 moved method bodies match the pre-split source.

Formatting, the locked workspace check, strict Clippy, and all-feature workspace
tests pass (2,084 passed, 11 ignored), including 651 TUI unit tests and all 108
terminal transcripts. Strict Academy and standalone W&W validation report zero
diagnostics; Academy doctor reports `ok`. The existing terminal transcripts
exercise cast selection, confirmation, save, and resume.

## Combat action and reaction modules — 2026-12-31

Moved legal combat-action availability, target selection, surrender responses,
and choice counts to `app/combat_ui/actions.rs`. Moved added-opponent
Foresight, hostile-spell and condition-resistance prompts, Protection choices,
reaction dispatch, and their option helpers to `app/combat_ui/reactions.rs`.
`combat_ui.rs` remains a small facade. All method source lines are preserved;
the target-name helper is crate-app-visible so both sibling responsibilities
can use the same display lookup. App state, command order, key bindings, and
serialized events are unchanged.

Formatting, the locked workspace check, strict Clippy, and all-feature workspace
tests pass (2,084 passed, 11 ignored), including all 108 terminal transcripts.
Strict Academy and Wands & Wizards validation report zero diagnostics; Academy
doctor reports `ok`. No interaction path changed, so the transcript suite
continues to exercise combat action and reaction routes.

## Creation rendering modules — 2026-12-31

Moved structured option details to `ui/creation/details.rs`, stage guidance
and character review to `story.rs`, and selectable rows and ability editors to
`actions.rs`. `creation.rs` keeps the names used by the parent UI through a
small facade. Method bodies are preserved, and parent-UI visibility remains
bounded by the facade. Rendering does not move selection validation or draft
mutation from App and core.

Formatting, the locked workspace check, strict Clippy, and all-feature workspace
tests pass (2,084 passed, 11 ignored), including all 108 terminal transcripts.
Strict Academy and Wands & Wizards validation report zero diagnostics; Academy
doctor reports `ok`.

## Combat renderer audit — 2026-12-31

Reviewed `ui/combat.rs` and its children. The root is already a facade;
`battle.rs` owns duel panels, `actions.rs` owns player-facing action labels
and lists, `reactions.rs` owns pending prompts, `updates.rs` owns recent
combat summaries and health presentation, and `status.rs` owns condition,
exhaustion, and separation text. The children range from 144 to 454 lines and
each has one clear rendering responsibility, so no additional split is needed.

## Story panel and actions modules — 2026-12-31

Moved narrative text, scene art, and the standard-mode detail grid into
`ui/story/panel.rs`. The actions pane, map and story action lists, and
contextual shortcut hints now live in `ui/story/actions.rs`. The parent facade
keeps the functions used by the rest of `ui`; both children remain read-only
renderers. Method bodies are preserved, with the existing parent-UI visibility
boundary retained.

Formatting, locked workspace check, strict Clippy, all-feature tests (2,084
passed, 11 ignored), and all 108 terminal transcripts pass. Strict Academy and
Wands & Wizards validation report zero diagnostics; Academy doctor reports
`ok`.
