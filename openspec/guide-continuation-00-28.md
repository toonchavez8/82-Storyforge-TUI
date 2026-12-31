# Storyforge guide continuation

## Goal

Continue the updated guides in dependency order, starting from the work recorded
in the [December 18 handoff](phase23-handoff-2026-12-18.md). A milestone is ready
when its rules are covered by deterministic tests, its content validates, and
its player-facing path works in the terminal. Record save compatibility and
manual playtest evidence for changes that affect saves or interaction.

Commit continuously as each coherent OpenSpec change is completed, patched,
fixed, or removed. Use Conventional Commit subjects and descriptive bodies
identifying the OpenSpec, the change, and its verification. Group shared files
with the specs they serve. Check history for work already committed and include
completed OpenSpec deletions that remain uncommitted. Preserve unrelated work
and private content.

Keep production files focused on cohesive responsibilities across the workspace.
Split large files into meaningful modules and document ownership, invariants,
compatibility decisions, and subtle control flow for future developers. Tests
may remain large when their shared fixtures and scenarios are easier to read
together. Track the audit and migrations in
[Maintainability and modularization](maintainability-modularization.md).
Save file recovery and atomic writes now have a dedicated
`storyforge-tui/src/app/save_io.rs` module; the workspace-wide audit continues
as other responsibilities change.

The earlier target remains Guide 23 / Phase 23 / planning version `1.23.1`.
The updated vault also contains Guides 24–28. Their release labels describe the
living-world and deeper-tactics sequence. Guide 21's npm/npx packaging remains
outside the project scope until the user changes OpenSpec. Guide 22's candidate
ideas need player evidence and an explicit design decision before implementation.

## Work order

| Work | Current evidence | Exit gate |
| --- | --- | --- |
| [Guides 00–12](storyforge-phases-0-13.md) | Foundation, first playable route, persistence, and exploration have implemented slices. | Preserve the existing route and migration regressions as later work lands. |
| [Phase 5.2](tasklists/phase-05.2.md) and [5.3](tasklists/phase-05.3.md) / Guide 07 | Ruleset-driven creation works, including the 2014 Great Weapon Fighting flow, a dedicated level-one 2024 Fighter route, level-two Tactical Mind, Action Surge, and level-five Tactical Shift movement with replay and save coverage. All eight 2024 weapon mastery properties, including Cleave, have runtime and replay paths. Stable-ID spellbook, direct weapon, unarmed, and mastery targeting can select added opponents. Acid Arrow has typed hit/miss outcomes, delayed damage, upcasting, replay checks, exact migration, and playable 2014/2024 Wizard routes. Hideous Laughter, Power Word Stun, Foresight, Power Word Kill, Mind Blank, Disguise Self, Charm Person, Charm Monster, and Phantasmal Killer are in both 2024 Wizard catalogs. Current standalone SRD, embedded Wizard, and Wizard campaign versions are `.1.69`, `.1.65`, and `.1.35`; the Fighter campaign is `.1.1` with embedded ruleset `.1.48`. Darkness can target an uncovered unattended object on the duel axis and rejects an opaque-covered source before spending a slot. The Wizard grant has five cantrips and 44 leveled spells. Tests show 37, 38, 38, 41, 41, 44, 44, 44, and 44 tier-eligible choices at levels 12–20. Sequential chooser acceptance reaches level 20 with 44 distinct leveled spells, checks per-level ceilings and cantrip totals, completes both capstones, and verifies prepared choices after save reload. Charm and Phantasmal Killer have terminal cast/save-resume evidence. Positive player spell damage now ends Charmed; deterministic replay and save/resume checks cover the transition. Phantasmal Killer's repeat-save damage and some fear interactions remain unsupported and documented. Tactical Shift's extra movement passes save/replay and terminal playthrough checks; the one-opponent combat fixture does not yet resolve Opportunity Attacks. Keen Mind Memories now reconstructs the latest ordinary scene check per authored choice, preserving its roll and outcome while excluding passive, unlinked, and opposed stealth checks. A deterministic Academy transcript and an interactive 80x24 Academy run perform the Arrival check, quit, resume, and verify Memories. Full baseline adapters and remaining class/school rules remain open. | Complete source-backed rules and edition fixtures; validate and resume characters for the affected profiles. |
| [Phase 6](tasklists/phase-06.md) / Guide 13 | Inventory, commerce, crafting, spellbook, many duel effects, and individual short-rest Hit Dice work. Draught of Peace restores suppressed charm/fear conditions after its hour and ends its indifference overlay on a player attack, positive spell damage to the player, or positive damage to a modeled encounter ally. Shield reacts to hits and direct Magic Missile targets in both SRD profiles. Protego Totalum blocks attacks and qualifying spells from outside its fixed self-centered barrier; Omnifracto can dispel it. Social Veela Charm uses campaign-authored eligible targets, expires on the shared world clock, and ends after player or companion damage to its linked duel opponent. Broader actors, areas, spells, brewing, and manual checks remain open. | Finish the remaining supported source-backed rules and playable checks. Potioneer recipe choices, special stock, deferred choices, Murtlap Essence brewing, Draught restoration/indifference, Shield's typed reaction, Protego Totalum, and the linked Veela Charm timer and harm ending are covered. Continue with remaining source-backed Phase 5.2/5.3 and Phase 6 rules. |
| [Phase 7](tasklists/phase-07.md) / Guide 14 | The bundled Academy route connects quests, classes, training, cohort standings, four puzzle kinds, and a weighted exam. Timed quests retain an isolated fixture. | The integrated route and its prior-release save have automated and terminal coverage. Review the remaining guide requirements alongside the active Phase 5 and 6 work. |
| [Phase 8](tasklists/phase-08.md) / Guide 15 | The Lantern Council fixture connects memories, factions, recruitment, approval, departure, testimony, companion conversations, movement, and limited aid resources. Arc previews also offer companion conversations. | Broader companion actions remain in Guide 16. |
| [Phase 9](tasklists/phase-09.md) / Guide 16 | The tactical duel supports cover, movement, reaction prompts, counters, hazards, reach or disable objectives, legal-action scoring, surrender, boss phases with cumulative action changes, and companion snapshots and resources. Encounter allies now have stable IDs, saved hit points and positions, terminal snapshots, primary-opponent attack targeting, and a tested 2014 Protection reaction. | The tactical-demo Courtyard partner route was played and resumed manually; round 2 and the partner's 8 HP / 5-foot position returned. Remaining Guide 16 work is reaction triggers for movement, concentration, and hazards plus ally-damage reactions beyond Protection; general protect-actor/object objectives; and multi-enemy action and balance fixtures. |
| [Phase 10](tasklists/phase-10.md) / Guide 17 | A public three-watch fixture crosses three arcs with decisions, pressure, faction continuity, protected saves, and three ending families. | Preserve the fixture's save and validation checks as later world systems land. |
| [Phase 11](tasklists/phase-11.md) / Guide 18 | Accessibility settings, validated art, timed reveals, and transcript play are implemented. | Preserve the layout snapshots and transcript route. Verify a second terminal manually. |
| [Phase 12](tasklists/phase-12.md) / Guide 19 | Explicit mod selection, safe paths, provenance scaffolding, and staged-content auditing are implemented. | Preserve the isolation and save-recovery checks. |
| [Phase 13](tasklists/phase-13.md) / Guide 20 | Route tests, snapshots, migrations, diagnostics, CI, terminal restoration, and release performance probes cover the initial budgets on the target PC. | Preserve the opt-in performance checks and repeat them when hot paths change. |
| Guides 22–23 | The vault records the five-pass review loop; TUI screen and focus identifiers now live in `app/navigation.rs` with their existing public paths re-exported. Guide 21 packaging is excluded. | Continue the workspace-wide production-file review, record evidence for each required guide, review documented limits, and keep the ledgers current. |
| Guide 24 / living world | The shared clock drives weekly NPC locations, recurring activities, the discovery-filtered planner, shop hours, and resource replenishment. The [Morning Exchange](../campaigns/living-world-demo/README.md) exercises these systems. | Verify the integrated schedule, stock, and resume playthrough. |
| Guide 25 / relationships | Authored attitudes, gifts, cooldowns, memories, once-only milestones, and scheduled rumor transmission are implemented. | Verify evidence-based disproof and the integrated terminal route. |
| Guide 26 / regions | Regional control, influence, faction reactions, income, access, and travel modifiers are implemented in the [regional fixture](../campaigns/regional-demo/README.md). | Verify strict validation, replay, and terminal resume. |
| Guide 27 / companion goals | [Companion downtime](../campaigns/companion-world-demo/README.md) supports staged goals, scheduled assignments, return travel, recall, deadlines, and arc rules. | Verify seven-day skips, save/resume, and the terminal route. |
| Guide 28 / deeper tactics | [The Shattered Observatory](../campaigns/shattered-observatory/README.md) combines named zones, visibility, timed ritual, objectives, a companion, a temporary helper, boss phases, and three stealth outcomes. A simulation command uses the combat handler. | Representative terminal routes and simulation reports have automated coverage. Additional phase effects and AI choices remain evidence-gated; the remaining Guide 16 multi-actor requirements are tracked in its tasklist. |

The living-world and tactics verification tasks are tracked in
[Guides 24–28](tasklists/guide-24-28.md).
The [growth and review gates](growth-and-review-gates.md) record the Guide 22
decisions and Guide 23 review procedure.

### Phase 5.3 source-independent status — 2026-12-31

The Vampirism checklist was checked against its later implementation sections.
Sunlight checks and turn-start damage, aging, residence invitations, and garlic
aversion have typed runtime effects and Academy verification. Blood-tagged
provisions cover long-rest exhaustion recovery. The checked-in source does not
define timing or quantity for other sustenance, and no profile currently gives
a general old-age mortality threshold. Those two rules remain open without
blocking completed traits.

### Guide 23 workflow-state split — 2026-12-31

Moved transient rest, inventory, shop, level-up, and Flexible Casting types
from `app.rs` into the modules that own those workflows. The root retains its
existing crate-visible paths through re-exports. No save field or interaction
changed. Formatting, locked workspace check, strict Clippy, and the all-feature
workspace suite pass with 2,084 tests passed and 11 ignored, including 651 TUI
unit tests and all 108 terminal transcripts. Strict Academy and standalone W&W
validation report zero diagnostics, and Academy doctor reports `ok`.

### Guide 23 save-type split — 2026-12-31

Moved the serializable save envelope, payload, legacy format, and compatibility
inputs to `app/save_types.rs`. Decode, migration, fingerprints, save I/O, and
tests keep the established app module paths. No serde field, default, save
schema, or migration behavior changed. Formatting, the locked workspace check,
strict Clippy, and the all-feature suite pass (2,084 passed, 11 ignored),
including save/migration tests and 108 terminal transcripts. Strict Academy
and W&W validation report zero diagnostics; Academy doctor reports `ok`.

### Guide 23 rest workflow split — 2026-12-31

Moved short-rest Hit Die and slot-recovery flows to `app/rest/short.rs`, and
long-rest preparation and exchange flows to `app/rest/long.rs`. The `rest.rs`
facade preserves existing app paths. Formatting, the locked workspace check,
strict Clippy, and all-feature tests pass (2,084 passed, 11 ignored), including
651 TUI unit tests and 108 terminal transcripts. Strict Academy and W&W
validation report zero diagnostics; Academy doctor reports `ok`.

### Guide 23 rendering layout split — 2026-12-31

Separated application chrome, dice-tray rendering, and shared pane wrapping and
scrolling into focused `ui/layout/` modules. `ui/layout.rs` retains frame
selection and body placement; existing UI imports still resolve through its
facade. Formatting, locked check, strict Clippy, and all-feature tests pass
(2,084 passed, 11 ignored), including the accessibility layout snapshots and
108 terminal transcripts. Strict Academy and W&W validation report zero
diagnostics; Academy doctor reports `ok`.

### Guide 23 world screen rendering split — 2026-12-31

Kept focused-screen dispatch and shared world text helpers in `ui/world.rs`.
Moved the relationship, companion, region, investigation, campaign, and school
screen renderers into named `ui/world/` modules. Existing dispatcher, helper,
and UI import paths remain stable. Formatting, locked workspace check, strict
Clippy, and all-feature tests pass (2,084 passed, 11 ignored), including 651
TUI unit tests and all 108 transcripts. Strict Academy and W&W validation
report zero diagnostics; Academy doctor reports `ok`.

### Guide 23 campaign replay split — 2026-12-31

Moved Heroic Inspiration and Foresight replay into
`engine/replay/campaign/inspiration.rs`. The campaign dispatcher retains its
event order and stops on the same invalid batches. Event variants, save shape,
and replay behavior are unchanged. Formatting, locked workspace check, strict
Clippy, and all-feature tests pass (2,084 passed, 11 ignored), including all
108 terminal transcripts. Strict Academy and W&W validation report zero
diagnostics; Academy doctor reports `ok`.

### Guide 23 campaign social replay split — 2026-12-31

Moved companion, relationship, companion-world, regional, and faction event
replay into `engine/replay/campaign/social.rs`. The handler order and
stop-on-invalid behavior stay the same through a shared typed replay context.
Formatting, locked workspace check, strict Clippy, and all-feature tests pass
(2,084 passed, 11 ignored), including all 108 terminal transcripts. Strict
Academy and W&W validation report zero diagnostics; Academy doctor reports
`ok`.

### Guide 23 campaign combat and rest replay split — 2026-12-31

Moved delayed spells, reactions, short and long rests, combat actions, and
targeted spell replay to `engine/replay/campaign/combat.rs`. Its focused
handlers keep the original event order and stop on invalid batches. Formatting,
locked workspace check, strict Clippy, and all-feature tests pass (2,084
passed, 11 ignored), including all 108 terminal transcripts. Strict Academy
and W&W validation report zero diagnostics; Academy doctor reports `ok`.

## Phase 6 Draught of Peace restoration and indifference — 2026-12-29

When Draught of Peace expires, the conditions it removed return with their
original remaining durations and provenance. The suppression records survive
save/resume and event replay. Save schema 11 remains compatible through a
serde-default empty list; exact Academy `.225` / embedded W&W `.241` saves
migrate to `.226` / `.242`, and standalone W&W `.226` advances to `.227`.

The Draught applies a distinct temporary indifference condition alongside its
one-hour saving ward. The overlay ends when the drinker is attacked (a miss
counts), takes positive spell damage, or a modeled encounter ally takes
positive damage, including from spell effects. Replay checks the trigger and
the exact cause. Ending the overlay leaves the ward and pending condition
restoration active. The runtime tracks authored encounter allies and damaging
spell effects; it does not model general social attitudes, ally visibility, or
non-damaging harm.

Focused tests cover the three trigger classes, spell damage to a tracked ally,
replay, condition separation, exact save migration, and content validation.
An isolated transcript playthrough brewed and used the Draught, entered the
Rain Wraith practice ring, and confirmed that the opponent's miss ended
indifference while the ward remained at 599 rounds. Reopening the same fixture
resumed round 2 with the ward intact and indifference absent. See the [Phase 6
tasklist](tasklists/phase-06.md) for the repeatable terminal steps.

## Phase 6 Shield reaction — 2026-12-29

Both bundled D&D SRD profiles now let Shield react when an attack hits or a
Magic Missile directly targets the player. The incoming spell ID is explicit,
and the Shield condition grants +5 AC while blocking force damage only from
that Magic Missile. Core validates the pending cast, reaction, preparation,
and slot, applies Shield before resolving the incoming damage, and checks the
same immunity during replay. Mismatched spell reactions reject without changing
gameplay state.

Standalone and embedded D&D 2014 rulesets advanced to `.41`; D&D 2024 advanced
to `.48`. Wizard campaigns advanced to `.1.2` and `.1.14`. Exact predecessor
fingerprints migrate without changing save schema 11. A repeatable isolated
playtest is available through
[`prepare-2014-shield-magic-missile-playtest.ps1`](../scripts/prepare-2014-shield-magic-missile-playtest.ps1).
Its transcript run entered the practice ring, selected Shield when the Practice
Echo cast Magic Missile, recorded spell-specific immunity at 8 damage, kept HP
at 6, spent one level-one slot, and resumed in round two. The detailed route
and focused coverage are in the [Phase 6 tasklist](tasklists/phase-06.md).

## Phase 6 Protego Totalum barrier — 2026-12-30

Protego Totalum creates a fixed 10-foot barrier around its caster for ten duel
rounds and requires concentration. From outside, it blocks attacks and spells
through base level 5; each slot above level 6 raises that ceiling by one. A
lower-level spell upcast into a slot the barrier blocks still fails to cross.
Area spells omit creatures inside the barrier from an outside caster's target
snapshot. Omnifracto removes the barrier when cast on a creature it protects.

Both W&W catalogs validate. Core covers attack and spell blocking, upcasting,
area filtering, replay, and save round trips. TUI coverage casts each spell,
blocks hostile Impedimenta, and saves and resumes before and after the dispel.
The checked-in standalone `.228` ruleset fingerprint is
`630fab6cbfb332e53f279247fa0aa3f0d10ca892589a6ad2773ed40fda9cf8ff`; standalone
`.229` is `42278115e32fa2d96126da0287dfd83a47d971d09c9a68448487eba7c0b276c0`.
Academy `.243` migrates only from ruleset fingerprint
`9bb737c86300e826a7b79edd619167f5f3da8b5602b3e52ef7ba8bf0397c5fba` and
campaign fingerprint
`96c77f1d6b9f804f990fcf27bd95367ea389aad9cc8c9c372d29828a294bbd16` to
`.244` / `.228`. Save schema 12 is unchanged.

The isolated transcript route entered the practice ring, cast Protego Totalum,
and saved at round 2 with the hostile Impedimenta blocked. After resuming, Tab
selected Mira as Omnifracto's target and the event recorded the barrier removal.
The Rain Wraith then cast Impedimenta again; Mira saved, and the next resume
opened round 3. `doctor` reported `ok`. The one-opponent duel still has no
object geometry or complete battlefield map. See the
[Phase 6 tasklist](tasklists/phase-06.md) for the repeatable route.
The full workspace suite passed with 630 TUI unit tests and 107 terminal
transcripts; formatting, the locked workspace check, strict Clippy, and both
strict content validations passed as well.

## Delivery checklist

- [x] Review the updated guide inventory, handoffs, current OpenSpec tasklists,
  and workspace boundaries.
- [ ] Close the active Phase 5.2/5.3 and Phase 6 gaps, retaining explicit limits
  where the source supplies no rule or formula.
- [ ] Complete the remaining Guide 14–20 gates in dependency order.
- [ ] Complete the Guide 22–23 decisions and five-pass documentation review.
- [ ] Implement and verify Guides 24–27 in order on the shared game clock.
- [ ] Complete the remaining Guide 28 tactical choices and verify their
  terminal playthroughs. Named-zone movement has an isolated playtest.

## SRD Wizard preparation — 2026-12-19

Phase 5.2 now resolves Wizard preparation capacity from the edition's
formula or class table. The 2014 Human Acolyte Wizard fixture supports
configured creation, long-rest preparation, a practice duel, and resume.
The 2024 Human Criminal Wizard fixture adds edition-specific background
increases, skill selections, the Alert initiative modifier, a long-rest
cantrip exchange, and short-rest Arcane Recovery. The 2014 Wizard's recovery
refreshes at the world-day boundary. Both
profiles have focused creation and save tests. Full SRD catalogs, remaining
class features, and the complete range of creation choices remain open.
See the [review ledger](review-ledger.md) and the
[2014](../campaigns/srd-2014-wizard/README.md) and
[2024](../campaigns/srd-2024-wizard/README.md) playtests.

For each slice, update the relevant tasklist and guide status, record the
source and test evidence in the review ledgers, and document terminal steps.
Run formatting, locked checks, strict Clippy, workspace tests, strict pack
validation, and `doctor`. Run migration and resume tests when save behavior or
content fingerprints change. Record manual checks only after performing them.

## Verified slice — 2026-12-19

Potioneer creation offers one common and one uncommon potion recipe from W&W
PDF page 42. The isolated 80x24 run selected both, reached Review, entered the
Arrival Hall, and resumed with the recipe IDs saved. Strict validation and all
970 workspace tests pass. Academy `.153` draft migration preserves progress
and routes Potioneers to the new choices. Completed characters retain their
existing selections. The source supplies names for these choices, and brewing
still requires an authored formula. Special stock access and a choice path for
older completed Potioneers remain open.

To repeat the playtest, run `cargo run -p storyforge-tui -- play --pack <isolated-copy>`.
Choose Potioneer at Background, select one recipe from each list, and finish
creation. Confirm the spell choices remain immediately before Review. Quit,
relaunch the same copy, and inspect its save for both `ww.recipe` IDs.

The Academy also demonstrates campaign-authored special stock. A Potioneer can
buy Concentrated Mending Tonic at Lantern Row. Core validates the source choice
when buying and replaying the purchase. The 80x24 check migrated an earlier save,
bought the tonic, and resumed with stock 1 and wallet 4. Existing stock is
preserved. The optional saved requirement defaults to absent on older products.

Completed Potioneers can press `E` in the story view to select missing recipes.
The ruleset opts in to recipe-only deferred choices. An isolated synthetic
`.153` save migrated, selected both recipes, and saved their events. All 976
workspace tests and the verification suite pass. Repeat the check by opening
`E`, selecting one option from each category, quitting, and resuming.


## Gate-snake language interaction

The Academy gate offers a language-gated snake conversation. A fresh 80x24
Parseltongue character completed the interaction and resumed at the service
stair. Core tests cover rejection without the language, content tests cover
unknown language references, and the .155 to .156 migration checks exact
fingerprints. All 979 workspace tests and the verification suite pass.


## Metamorph Magic follow-up — 2026-12-19

Guide 07 now exposes the source-backed Metamorph Magic feat. Guide 13
demonstrates its action cost and swimming speed in an authored flooded
duel. The isolated 80x24 run saved and resumed the appearance, adaptation,
and separation. Focused replay and migration tests pass. All 984 workspace
tests and the verification suite pass. Guide 13 remains active for the
remaining source effects and playtests.


## Size and carrying follow-up — 2026-12-19

Guide 07 now derives Goblin Cunning's Small size and Giant's Blood's
carrying limits from the active features. Guide 13 uses size for grapple
eligibility and the sheet displays the limits. The isolated 80x24 creation
and resume check showed 480 lb carrying and 960 lb push/drag/lift at
Strength 16. All 989 workspace tests and the verification suite pass.

Occupied-space movement against a larger duel opponent is covered below.
Phase 6 now covers optional weight enforcement. Continue the source-backed feat
and spell work before closing the active gates.

The Phase 6 weight fixture verifies purchase rejection and terminal resume.
Rulesets opt in with complete weights for their runtime inventory profiles.

## Timed quests — 2026-12-19

Guide 14's isolated timed quest fixture uses absolute world minutes. Core
expires active quests at the deadline and checks replayed transitions. The
journal shows region, due time, remaining time, and the last transition.
Travel, rest, craft, and wait previews show deadline risks. The map offers
  selectable waits with normal schedule processing.

An 80x24 run opened the Side journal, waited an hour from the map, and
resumed with the quest failed at Day 1 01:00. All 996 workspace tests and
the verification suite pass. The isolated fixture leaves the bundled pack
fingerprints unchanged. Save schema 11 remains current. School sessions,
cohort points, puzzles, exams, and bundled quest migration remain open.

## Scheduled school sessions — 2026-12-19

Guide 14 now supports scheduled invitations, attendance within the grace
period, skipping, authorized excuses, and missed sessions. Attendance enters
the authored scene and advances the shared clock. The map wait preview offers
5, 15, 30, 60, and 120 minutes.

An 80x24 run attended Charms, waited 30 minutes, skipped Field study, and
resumed with both results visible. The isolated school catalog passes strict
validation. All 1,003 workspace tests and the verification suite pass. The
bundled campaign fingerprints and save schema 11 remain unchanged. Training,
cohort points, puzzles, exams, and bundled school content remain open.

## Cohort ledger — 2026-12-19

Guide 14 records signed, attributable point changes when a class is resolved.
The standings are derived from the ledger, with stable ID ordering for ties.
The H screen shows rankings and recent reasons with their source events.

An isolated 80x24 run attended Charms, displayed Ember at 5 points and River
at 0, and resumed with the same entry. All 1,007 workspace tests, formatting,
locked check, strict Clippy, strict validations, and Academy doctor pass.
Save schema 11 and the bundled campaign fingerprints remain unchanged.
Training, puzzles, exams, and bundled school content remain open.


## Training progress — 2026-12-19

Guide 14 classes can award points toward a validated training subject.
Crossing its threshold applies a typed ruleset feature once. Definitions
control whether excess points are retained. Replay checks the transitions.
The K screen shows the subject and current progress.

An isolated 80x24 run attended two sessions, waited 30 minutes between them,
unlocked Metamorph Magic, and resumed with its action available. All 1,011
workspace tests, formatting, locked check, strict Clippy, strict validations,
and Academy doctor pass. Save schema 11 and bundled fingerprints are unchanged.
Bundled school content remains open.


## Lumos and Nox — 2026-12-19

The W&W light persists across world and duel time and can be dismissed
with a bonus action. The Academy gate offers a choice while the light is
active. The isolated terminal run selected it, resumed with the light
active, and dismissed it. Migration preserves exact .158 Academy saves.

The sheet reports the light dimensions. Directed visibility and opaque
coverings remain open. See [Phase 06](tasklists/phase-06.md) and the README
for the verification boundary and playtest steps.


## Laboratory permission — 2026-12-19

Optional recipe permissions let a campaign grant access to a laboratory through
a story flag. Preview, execution, and replay check the permission. The isolated
fixture passed strict validation and an 80x24 brew and resume check. The
bundled recipes and save schema remain unchanged. See the README for play steps.

## Potion analysis — 2026-12-19

An optional recipe profile enables the source-described analysis action.
The core validates the laboratory, tool, permission, spell slot, and skill.
The terminal previews the check and records the result. Both outcomes consume
the potion and slot. The isolated terminal checks covered failure at DC 12
and success at a test DC of 1, followed by save and resume.

## Magic consumable identification — 2026-12-19

Specialis Revelio can identify an authored unique consumable from the inventory.
The cast spends a slot and records the instance. Details include properties,
usage, authored spell provenance, charges, and attunement where configured.
The isolated 80x24 run rejected an unavailable slot, identified the tonic,
and resumed with its properties and the spent slot. The README contains the
playtest setup. Area scanning and dynamic spell provenance remain open.

## Companion movement and resources — 2026-12-20

The Lantern Council now records companion positions and action use in the
practice duel. Iona spends a first-level slot on aid, and Protect Player can
save the last slot while the player is healthy. A long rest restores slots.
The isolated terminal run migrated the prior social save, moved Iona to
25 feet, and resumed with her position and turn intact.

All 1,101 workspace tests, formatting, locked checks, strict Clippy, strict
validations, and Academy, social, and tactical doctor checks pass. Additional
objective kinds, boss effects, and broader multi-actor choices remain open.

## Survival and surrender objectives — 2026-12-20

The tactical fixture now supports holding for a set number of complete rounds
and accepting an opponent's surrender. Surrender objectives require morale
rules. The isolated terminal run migrated an earlier tactical save, resumed
after the first holding round, and completed both drills.

All 1,103 workspace tests, formatting, locked checks, strict Clippy, tactical
validation, and tactical doctor pass. Additional objective kinds, boss effects,
and broader multi-actor actions remain open.

## Magical hazard resistance — 2026-12-20

Giant's Blood now covers authored non-spell magical hazard conditions in the
current duel. The [Phase 6 playtest](tasklists/phase-06.md) prepares an isolated
Academy encounter and describes the terminal path.

## Goblin Cunning occupied-space movement — 2026-12-20

Phase 5.3 now supports crossing an explicitly larger duel opponent's space.
The movement cost includes the occupied space, and fixed areas retain their
positions when the player crosses. The isolated playtest covers the terminal
action and resume. Companion traversal and multi-creature movement remain open.

## Aerial Combatant — 2026-12-20

Authored broomstick-flight duels now apply attack Disadvantage. Aerial Combatant
grants broomstick proficiency and removes the flight penalty. Other attack
modifiers remain active. Mounting, landing, and general flight remain open.

## Wandless Magic — 2026-12-20

Phase 5.3 adds the source's seven-spell component exception in both W&W
catalogs. Core checks wand and somatic restrictions during casting and replay.
The exception cannot use a higher-level slot. Individual spell effects remain
subject to Phase 6 implementation.

## Held blue flame — 2026-12-20

Phase 6 now resolves Incendio Glacia and Pereo for a flame held by a
character. Both spells can be exercised with Wandless Magic in the isolated
Academy playtest. Object placement and environmental flames remain open.

## Skilled — 2026-12-20

Phase 5.3 now offers three distinct skill or tool proficiencies through the
Skilled feat. Creation checks direct and feature-granted proficiencies, and
the character sheet lists tools. Academy and standalone W&W save compatibility
remain covered. Continue with the other source-backed feats and Phase 6 rules.

## Tough — 2026-12-20

Phase 5.3 now applies Tough's hit point increase at creation and as levels
increase. Existing Academy characters who chose the placeholder receive the
feature on upgrade while retaining their damage. Continue with the remaining
source-backed feats and Phase 6 rules.

## Actor — 2026-12-20

Phase 5.3 now offers Actor in both W&W catalogs. Its Charisma increase and
impersonation Advantage are ruleset-driven. An Academy rehearsal exercises the
feature after an authored minute of listening. General voice memory remains open.

## Athlete — 2026-12-20

Phase 5.3 now offers Athlete with a constrained Strength or Dexterity increase
and a five-foot standing cost in duels. Creation, replay, save migration, and
terminal play cover the supported effects. Climbing and running jumps remain
open pending traversal support.

## Observant — 2026-12-20

Phase 5.3 now offers Observant with a constrained ability increase and passive
Perception and Investigation bonuses. The Academy signal scene exercises
passive checks and lip-reading. The terminal and migration tests cover the
new content and save compatibility.

## Dungeon Delver — 2026-12-20

Phase 5.3 now supports secret-door detection and trap protection in the
W&W catalogs. The Academy gate and isolated duel exercise the effects.
Travel pace and its passive Perception penalty remain open.

## Durable and Hit Dice — 2026-12-20

Phase 5.3 now offers Durable in both W&W catalogs. Phase 6 supports spending
class Hit Dice during a short rest, with Durable applying its healing minimum
to each die. The terminal can stage dice and spell-slot recovery together.
## SRD Hit Dice — 2026-12-20

The 2014 and 2024 Wizard profiles now provide Hit Dice on the character sheet
and in the short-rest flow. The profiles retain their respective healing
minimums and long-rest recovery rates. The Wizard campaign saves upgrade from
exact prior fingerprints. Multiclass pools and sequential spending remain open.

## Linguist language choices — 2026-12-20

Phase 5.3 now grants Linguist's Intelligence increase and three language
choices in both W&W catalogs. The Academy creation flow filters known
languages and restores unfinished creation saves. The bundled language menu
is limited to eight options. Written ciphers remain open.

## Keen Mind direction knowledge — 2026-12-20

Phase 5.3 now offers Keen Mind's Intelligence increase and direction knowledge.
The sheet uses the campaign clock and configured solar boundaries. A campaign
without solar boundaries reports that timing is unconfigured. Accurate recall
of things seen or heard during the preceding month remains open.

## Keen Mind scene recall — 2026-12-20

Phase 5.3 now provides a Memories journal tab for Keen Mind. It recalls visited
scene narratives within 30 campaign days using the saved event history.
Information delivered outside scene narratives remains open.

## Linguist cipher writing — 2026-12-20

Phase 5.3 now lets Linguist characters write and review ciphers in the
terminal. The saved difficulty uses the Intelligence score and proficiency
bonus at writing time. Deciphering, teaching, and magical access remain open.

## Linguist deciphering — 2026-12-20

Phase 5.3 now supports discovering another writer's cipher and attempting an
Intelligence check from the terminal. The Academy includes a note and a lesson
from Iren. Authored effects can grant access through teaching or magic.
Teaching another character and connecting a specific magical effect remain open.

## Teaching written ciphers — 2026-12-20

Phase 5.3 now lets a Linguist teach a written code to a present campaign
character. The recipient is recorded on the cipher and restored on resume.
The Academy offers a lesson for Iren. A specific magical deciphering spell
remains unconfigured.

## Keen Mind heard reports — 2026-12-20

The Memories journal now recalls the version of a report personally heard
during the feature's window. The Academy includes a report from Iren.
Other information delivered outside scenes and conversations remains open.

## 2024 Wizard Scholar — 2026-12-20

The Glass Observatory now awards practice experience once and supports the
level-two Scholar choice. Select an eligible proficient skill for Expertise
in Level Up. Older saves can select it from Pending Choices after migration.
The full 2024 baseline and later class features remain open.

## 2024 Wizard Memorize Spell — 2026-12-20

At level 5, the Wizard can exchange one prepared spell at the end of a short
rest. The terminal combines the exchange with Hit Dice and Arcane Recovery.
The isolated level-five playtest uses a reduced spellbook. Full spell data and
natural progression through later levels remain open.

## 2024 Wizard level-two spells — 2026-12-20

The 2024 SRD Wizard spellbook now includes Scorching Ray and Shatter.
Scorching Ray resolves independent attacks and scales by one ray per higher
slot. Shatter shares its damage roll across the duel and imposes Disadvantage
on construct saves. The current duel models two creatures and excludes
unattended objects.

The [SRD 5.2.1 spell descriptions](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=158)
are reflected in both packs. Version 0.1.11 accepts exact published predecessor
fingerprints. The [isolated playtest](../campaigns/srd-2024-wizard/README.md)
exercises both spells in the terminal. Additional higher-level spell content
and natural progression remain open.

## 2024 Wizard Blur — 2026-12-20

Blur is available in both 2024 SRD Wizard spellbooks. It uses the existing
concentration and attack-roll systems. The duel does not model Blindsight or
Truesight, which can bypass the spell in the source rules. Version 0.1.12
accepts exact published predecessor fingerprints.

The [isolated playtest](../campaigns/srd-2024-wizard/README.md) demonstrates
Disadvantage and releasing concentration. Further spell content remains open.

## 2024 Wizard level-three damage spells

Fireball and Lightning Bolt are available in both 2024 SRD packs. Fireball
supports selectable five-foot points within 150 feet and can affect the caster.
Lightning Bolt represents the opponent in its line. Both spells scale by slot
and allow Dexterity saves for half damage. The duel does not track unattended
object ignition or additional creatures. The isolated terminal playtest covers
casting and resume. Version 0.1.13 migrates exact 0.1.12 saves.

## 2014 Wizard level-three damage spells

Fireball and Lightning Bolt are also available in both 2014 SRD packs.
The terminal playtest covers casting, point selection, and resume. The duel
does not model corners or object ignition. Version 0.1.8 migrates exact 0.1.7
saves.

## Wizard spellbook parity and Shatter targeting

The 2014 packs add Blur, Scorching Ray, Shatter, and Fog Cloud. Shatter now
selects a point within range in both editions. The terminal playtests cover
casting and resume. The duel represents construct saves and excludes unattended
objects and corners. Versions 0.1.9 and 0.1.14 migrate exact predecessors.

## Wizard advancement through level five

Hold Person adds humanoid targeting, concentration, and repeated Wisdom saves
to both SRD spellbooks. The 2014 profile also gains Ray of Frost. The bundled
choices support advancement through level five. The duel represents one target
and does not automate close-range critical hits against paralyzed creatures.
Versions 0.1.10 and 0.1.15 migrate exact predecessors.

## Revelio cipher access — 2026-12-20

Phase 5.3 links the Academy's magically sealed note to Revelio. The terminal
checks spell access and components, spends a slot, and saves the revealed text.
The isolated playtest covers casting and resume. Authored reveal spells must
use standard casting and have no separate effects. Academy 0.1.182 accepts
the exact 0.1.181 predecessor.

## Keen Mind cipher recall — 2026-12-20

The Memories journal now includes cipher messages personally learned through
an Intelligence check, a lesson, or a spell. The existing recall window and
saved timeline determine availability. Academy 0.1.183 migrates exact 0.1.182
saves. Other information delivered outside scenes and conversations remains
under review.

## SRD Hold Monster — 2026-12-20

Both Wizard spellbooks include Hold Monster with edition-specific undead
targeting, concentration, and repeated Wisdom saves. The terminal playtest
covers casting and resume. Versions 0.1.11 and 0.1.16 accept exact predecessor
saves. Higher-slot additional targets remain outside the single-opponent duel.

## SRD Cone of Cold — 2026-12-20

Both Wizard packs include Cone of Cold with Constitution saves, half damage,
and slot scaling. The terminal playtest covers casting and resume. The duel
represents one opponent and leaves frozen statues unmodeled. Versions 0.1.12
and 0.1.17 accept exact predecessor saves.

## 2024 Wizard Stoneskin — 2026-12-20

The 2024 spellbook offers Stoneskin in the duel. The caster concentrates to
resist physical damage, and the terminal fixture verifies a slashing hit and
resume. Other willing targets and costly components remain unmodeled.
Version 0.1.18 accepts exact 0.1.17 saves.

## 2014 Wizard Stoneskin — 2026-12-20

The 2014 spell protects the caster against nonmagical physical damage.
Condition resistance distinguishes spell damage and authored magical weapons
from ordinary attacks. The terminal playtest verifies casting and resume.
Other willing targets and costly components remain unmodeled. Version 0.1.13
accepts exact 0.1.12 saves.

## 2024 Wizard Blight — 2026-12-20

The 2024 Wizard can cast Blight against a visible duel opponent. Constitution
saves halve necrotic damage, and higher slots add 1d8. Plants remain
unmodeled. Version 0.1.19 accepts exact 0.1.18 saves.

## Keen Mind investigation testimony — 2026-12-20

The Memories journal recalls personally received investigation accounts with
their original confidence and time. An unsuccessful check contributes its
authored fallback when one exists. The Academy gate-seal source demonstrates
the route with terminal recall and resume. Academy 0.1.184 accepts exact
0.1.183 saves, and standalone W&W advances to 1.4-storyforge.182. Other
authored information remains under review.

## Dungeon Delver travel pace — 2026-12-20

W&W journeys offer Fast, Normal, and Slow durations. Passive Wisdom
(Perception) takes the fast-pace penalty unless the character has Dungeon
Delver. The isolated Academy route compares the results and resumes the active
journey. Older saves default to Normal, and exact Academy 0.1.184 saves migrate
to 0.1.185. An authored roadside stealth approach is available at Slow pace.

## Companion objective checkpoint — 2026-12-21

Phase 8 and Phase 9 now share ordered interaction checks. The Observatory
provides a suggested companion route for the required mirrors. Continue the
remaining source-backed Phase 5 and 6 work and the outstanding Guide 28
multi-actor checks using the same test, playtest, and commit workflow.

## Companion retrieval checkpoint - 2026-12-21

Companions can collect an authored retrieval objective into their own
inventory. Required interactions are proposed only when the companion has
space and the item fits its stack limit. The companion screen lists carried
items. Continue the remaining Phase 5 and 6 work and Guide 28 multi-actor
checks with deterministic tests, terminal playtests, and descriptive commits.

## 2014 Fighter entry - 2026-12-21

Phase 5.2 supports multiclass entry with Defense, Second Wind, and the 2014
proficiencies. The isolated terminal route verifies the armor bonus and resume.
Other Fighter styles, 2024 mastery choices, and combined spellcasting remain
tracked. Continue each coherent OpenSpec change with a Conventional Commit and
a descriptive body recording the behavior and verification.

The configured character sheet also lists runtime inventory and marks equipped
items. This keeps the sheet consistent with the AC shown during Fighter entry.

The sheet and dashboard now show the authoritative wallet balance. The
Academy purchase and sale route verifies the displayed amount and resume.

## Save protection - 2026-12-21

An incompatible save opens a recovery screen before play. The primary and
backup remain unchanged on exit while the matching content is restored.

## 2014 Dueling style - 2026-12-21

Fighter entry now offers Defense and Dueling. A tagged one-handed melee
profile receives the Dueling damage bonus, and replay checks the modifier.
Other styles and 2024 mastery choices remain open.
The isolated terminal route verified the bonus, equipped item, and resume.

## Companion spell-slot conservation - 2026-12-21

Guide 15's Conserve Spell Slots tactic is available to companions with a
slot-based aid and a strike. It favors a legal strike or approach while the
player has more than half their hit points and prioritizes aid at or below
half. The isolated Lantern Council drill verified the suggestion, slot spend,
and resume. Guide 28's broader multi-actor choices remain open.

## Cipher Foresight - 2026-12-21

Phase 5.3 lets a discovered cipher use a stored Foresight result for its active
check. Replay validates the selected value and preserves the random stream.
The Academy terminal deciphered the sealed note with 18 and resumed with 6
remaining. Other modeled checks remain under review.

## Crafting Foresight - 2026-12-21

Phase 5.3 allows a checked recipe to use a stored Foresight result. The preview
shows available rolls at terminal size, and replay verifies the chosen result.
Deterministic ingredient-quality recipes retain their existing flow. The Academy
terminal brewed Mending Tonic with 18 and resumed with 6 remaining.

## Potion analysis Foresight - 2026-12-21

Phase 5.3 and Guide 13 now support stored rolls for active potion analysis.
The isolated Academy terminal learned the tonic recipe with 18, spent one
spell slot and the potion, and resumed with 6 remaining.

## Added-opponent movement Foresight - 2026-12-31

Guide 07 / Phase 5.3 now offers Foresight before an added opponent's
movement-triggered condition save. The pending choice retains the trigger,
condition cursor, save modifier, DC, mode, and any already-rolled penalty die.
On resolution, Storyforge applies the configured failure condition and damage,
continues later movement triggers, and resumes the opponent's action without
moving it a second time. Replay records a movement cursor and clears it with a
completion event after the trigger sequence. Both are serde-defaulted; save
schema 13 and content pack versions remain unchanged.

The core tests cover a stored d20, ordinary failure and damage, two sequential
movement triggers, replay, old pending-prompt deserialization, and save/reload.
The 80x24 TUI regression uses the W&W Locomotor Mortis trigger and verifies the
prompt, save/reload, selected stored roll, and exactly one movement event. The
interactive route opened on the saved prompt; after `j`, then `1`, the stored
20 passed, the duel advanced to round 2, and its saved timeline had one movement
event followed by movement-effects completion. The ignored fixture builder
accepts a workspace-relative destination and prints the matching launch path.
Review confirms that added-opponent attacks and scheduled condition saves
already have Foresight paths; damage dice and passive checks do not need this
choice.

Formatting, locked workspace check, strict Clippy, and the all-feature workspace
suite pass. Strict Academy, standalone W&W, local D&D 2014/2024 rulesets, and
both Wizard campaigns report zero warnings or errors; Academy doctor reports
`ok`. This slice used only local W&W rules; the user will provide D&D 2014/2024
sourcebooks later.

## Heroic Inspiration scene checks

Guide 05B's active check contract now supports the 2024 Human's Resourceful
feature. The terminal previews the dice and lets the player accept or reroll
one. The core records the replacement and validates replay. The Observatory
provides a chart check for the isolated terminal playtest.

## Heroic Inspiration investigations

Guide 05B's roll preview also supports active investigations. The terminal
and line-oriented interface offer acceptance, one die reroll, and cancellation.
The core records the final testimony and validates the resource spend on replay.

## Heroic Inspiration cipher checks

Guide 05B's preview now covers active cipher checks. The core validates the
replacement and final access result during replay. Spell-based access and
explicit Foresight selections retain their existing flows.

## Heroic Inspiration final exams

Guide 05B's preview covers active final exams. The core recalculates check
points from the replacement while retaining the other score components.
Replay validates the resource spend and complete transition.

## Heroic Inspiration checked crafting

Guide 05B's preview covers active crafting checks. Phase 06 applies the final
outcome with one ingredient consumption and one time advance. Replay verifies
the complete transition. Recipes without a check retain their existing flow.

## Heroic Inspiration potion analysis

Guide 05B's preview covers the Phase 06 potion analysis check. The final
result determines recipe learning. Replay validates the resource, potion, and
spell slot together.

## Keen Mind exam recall

The Memories journal reconstructs completed exam results from the saved
timeline. It preserves the assessment and selected preparation and assistance.
Unfinished exams and results outside the recall window stay hidden.

## Keen Mind identified magic items - 2026-12-21

Memories retains the definition of an item the character identified, including
after the item leaves inventory. Older events recover a still-carried item.
The current ruleset supplies its description and properties.

## Extended Assistance - 2026-12-21

Healing spells use the active feature's doubled range. Explicit touch ranges
become 60 feet. The isolated Academy fixture demonstrates a ranged Reparifors
cast and save resume. Existing character choices and save schema 11 are retained.

## Defensive Arts - 2026-12-21

The Jinxes feature raises the effective level of Defensive spells by two,
up to the highest available slot. Source tags are recorded in both catalogs.
The cast event retains the increase for replay and level-dependent effects.

Prepare the isolated fixture with
`./scripts/prepare-defensive-arts-playtest.ps1`. Play
`target/defensive-arts-playtest`, take the service stair, and enter the
practice ring. Open the spellbook with `p`, select Protego, and cast it.
The fixture grants the feature early. Quit and resume to check the saved cast.

## Dark Duelist - 2026-12-21

Dark Duelist grants Advantage against Dark spells and raises the effective
level of Dark spells by one within the caster's slot limit. Repeated saves
retain the originating spell classification.

Prepare the isolated fixture with
`./scripts/prepare-dark-duelist-playtest.ps1`. Play
`target/dark-duelist-playtest`, take the service stair, and enter the
Incendio echo route. Use a leveled spell to end the turn and let the echo cast
Incendio. Inspect the dice tray with `v` for the Advantage roll. Quit and resume
to check the saved duel.

## Beast Whisperer - 2026-12-21

Guide 13 now supports the Magizoology action against a selected living, visible
hostile beast, including an additional opponent selected by stable ID. Both
catalogs use a Wisdom (Magical Creatures) check at configured DC 15 and recover
the use on a short or long rest. Authored identity links group identical beasts;
player damage or a player-applied condition on any linked beast ends the calm.
The terminal cycles among legal targets, and old saves and event logs default
to the original primary-opponent behavior. Positive companion-strike damage
now ends calm across the same identity links; companion condition effects
remain open until such actions are modeled.

For a terminal playtest, run `./scripts/prepare-beast-whisperer-identical-playtest.ps1`,
then `cargo run --locked -p storyforge-tui -- play --pack target/beast-whisperer-identical-playtest`.
Take the service stair, enter the practice ring, choose Beast Whisperer, press
Tab until `Second practice beast` is selected, and confirm. Inspect the roll
with `v`; on success, that beast skips its response. Quit and relaunch to check
the saved duel and spent use.

### Companion harm to a calmed beast — 2026-12-30

Positive damage from a direct companion strike now ends Beast Whisperer calm
on the damaged beast and on an explicitly linked identical beast. The event
records the companion, stable target, damage, and condition snapshots so replay
can validate the transition. Companion actions currently have no condition
application; that part remains open.

Prepare an isolated companion route with
`./scripts/prepare-beast-whisperer-companion-playtest.ps1`, then run
`cargo run --locked -p storyforge-tui -- play --pack target/beast-whisperer-companion-playtest`.
At the Rain Gate, press `U` and recruit Iren. Take the service stair, enter the
practice ring, choose Beast Whisperer, press Tab until `Second practice beast`
is selected, and confirm. Press `U`, choose Iren's strike, and confirm. The
primary beast takes damage and the linked second beast loses its calm. Quit and
resume the same copy to confirm the condition stays ended.

The isolated 80×24 route passed. Iren's direct strike dealt 3 damage to the
linked primary beast, and the replay-checked
`CombatConditionsEndedByCompanionDamage` event removed the second beast's
calm. After the next quit and resume, the round-2 save showed Iren as acted
and no remaining conditions. Strict validation reported zero warnings and
errors; `doctor` reported `ok`. Companion-applied condition effects remain
open because no companion duel action currently applies a condition.

## Monster Hunting track study - 2026-12-21

Guide 13 gains a playable Academy track-study route. A Magizoology character
with Monster Hunting can spend ten minutes identifying the mooncalf and choose
whether to mark it Hunted. The mark persists until the next study. Tagged
tracking and recall checks require the matching Hunted creature. Direction and
distance sensing remain open.

## Monster Hunting sensing - 2026-12-22

The Academy route now reports the Hunted mooncalf's direction and distance
while tracking. Both W&W catalogs supply the 30-foot range. Scene-authored
locations provide observations, with the active result cleared on a new
choice, scene change, travel, rest, or duel. Older saves default to no active
observation. Live creature movement remains a future world-position task.

Prepare a fresh isolated copy with
`./scripts/prepare-monster-hunting-playtest.ps1 -Destination target/monster-hunting-sensing-playtest`.
Play that pack, take the service stair, study and mark the mooncalf, then
follow its tracks. Quit and resume to see the northeast, 20-foot observation.
Choose another action to clear the observation.

## Survivalist Hit Dice - 2026-12-22

The resting Survivalist automatically rerolls each Hit Die whose face is below
their proficiency bonus and uses the higher result. The solo flow records both
rolls and preserves them through replay. Shared group rests remain open.

Run `./scripts/prepare-survivalist-playtest.ps1` with a fresh destination.
Play the isolated pack, press `R`, and spend Hit Dice until a low face triggers
a reroll. Finish the short rest with `R`. Quit and resume to inspect the sheet.

## Survivalist difficult terrain - 2026-12-22

The Academy map includes a difficult route from the grounds to Ash Grove.
Survivalist removes its travel-time penalty. Regional and pace modifiers
still apply. The chosen duration is saved at departure.

Prepare a fresh pack with `./scripts/prepare-survivalist-playtest.ps1`.
Play it, open the map with `m`, and select Ash Grove. The route shows 120
minutes at normal pace. Advance one segment with `n`, quit, and resume.
Advance again to reach the grove. Without Survivalist, the route takes
240 minutes at normal pace.

## Keen Mind travel recall - 2026-12-22

Phase 5.3 recalls triggered travel events in the Memories journal, including
their original descriptions and times. The map retains the last event on
arrival. The isolated Academy terminal route and save resume pass. The
existing event log supplies recall without a save migration.

## Detecting Traces - 2026-12-22

Phase 5.3 now supports scene-local concentration, range and barrier checks, and
visible aura inspection. The Academy route verifies terminal play and resume.
Moving sources and concentration across scene transitions or duels remain open.

## Vampirism vision and proficiency - 2026-12-22

Phase 5.3 adds Persuasion proficiency and 120-foot darkvision in both Wands &
Wizards catalogs. The Academy's dark alcove verifies grayscale observation,
sight-based Perception, and resume. Other Vampirism traits remain open.

## Vampirism provisions - 2026-12-22

Phase 5.3 now uses a ruleset-defined inventory tag to replace food and drink
during exhaustion recovery. The Academy rest playtest checks blood consumption,
ordinary supplies, and resume. A general sustenance schedule remains open
because the source gives no interval or quantity.

## Vampirism sunlight checks - 2026-12-22

Phase 5.3 now applies source-defined sunlight Disadvantage to sight checks and
attacks. Authored tactical zones distinguish direct sunlight from shade.
The Academy route verifies the checks and zone save/resume. Turn-start damage
and the other remaining Vampirism traits stay open.

## Vampirism turn-start damage - 2026-12-22

Phase 5.3 applies one damage at the start of an exposed combat turn. Academy
play verifies the initial turn, shade, concentration, defeat, and resume.
Aging, invitations, and garlic remain open.

## Vampirism residence invitations - 2026-12-22

Phase 5.3 now gates residence entry using a ruleset feature and an invitation
from an authored occupant. The Academy threshold lets the player ask Iren,
enter, and resume with the invitation intact. Content validation checks
references and direct routes around the gate. Older saves begin without
invitations. Aging and garlic remain open.

## Vampirism garlic aversion - 2026-12-22

Phase 5.3 now resolves the source's garlic reactions through a ruleset feature.
The Academy study exercises repulsion, contact, and eating. Replay checks the
reaction and prevents a repelled approach from entering the alcove. Pain is
reported without an invented damage amount. Aging remains open.

## Vampirism aging - 2026-12-22

Phase 5.3 now records optional age, advances natural age on the campaign clock,
and prevents natural and magical aging for Vampirism. The Academy study
demonstrates the Aging Potion's four doses and one-hour duration. The sheet,
replay, and save path preserve the effect. General old-age mortality and
penalties remain open pending a rules profile with thresholds.

## Keen Mind class recall - 2026-12-22

Phase 5.3 extends the Memories journal to attended classes. The journal
reconstructs nested class time and shows the session title and completion
time. Missed and skipped classes remain absent. Further information received
outside scenes remains open.

## Scene light and sight - 2026-12-22

Phase 6 applies the light properties of active conditions to authored scene
observations and sight checks. The Academy markers exercise bright, dim, and
unseen ranges after casting and resume. Persistent facing, coverings, and
lighting between combatants remain open.

## Survivalist rest watch - 2026-12-22

Phase 5.3 now resolves Survivalist's watch benefit in authored interrupted
rests. The Academy offers a watched and unwatched interruption. Elapsed time
is recorded without long-rest recovery, and the opening is replay-checked.

## Crinus Muto appearance - 2026-12-22

Phase 5.3 now applies Crinus Muto to the caster for one hour. Phase 6 lets
players describe an active appearance change and shows it on the configured
character sheet. The description follows the condition through saves and expires
with it. Recognition of a drastic change through an observer's Investigation
action remains open.

## Densaugeo and the next attack - 2026-12-22

Phase 6 now removes Densaugeo's disadvantage after the affected creature makes
one attack. Subsequent attacks in a multiattack action use their own roll mode.
The player retains the condition through their next turn when an enemy
applies it. Both Wands & Wizards catalogs use the shared condition tag.

## Wands & Wizards ritual tags - 2026-12-22

Phase 6 now records the source's ritual tags for all 18 matching catalog
spells. The spellbook checks that a ritual has supported effects and a valid
player target outside a duel. The Intellect feature can cast the supported
initial Incendio effect without a slot, advancing the clock by one minute.
Other source effects, targets, and concentration work remain tracked in Phase 6.

## Crinus Muto recognition - 2026-12-22

An authored Academy observer can use an Investigation action against the
caster's spell DC after the player identifies a drastic change. New casts
capture the DC. Older active changes use the player's current spell DC.
Autonomous combatant actions and persistent observer memory remain open.

## Riddikulus and boggart form - 2026-12-22

Phase 6 now restricts Riddikulus to visible boggarts within 30 feet and
records the instantaneous comic transformation in the duel. The Academy
practice encounter exposes the result in the terminal. The source supplies no
separate saving throw or combat outcome. World transformations remain open.

The isolated terminal route and save resume show Comical form in round 2.
All 1,666 workspace tests and the required verification commands passed.

## 2014 Archery style - 2026-12-22

Fighter entry offers Archery. The tagged Shortbow gains 2 on attack rolls and
uses normal and long ranges. The strike and replay paths check the same bonus
and Disadvantage rules. Ammunition remains unmodeled. Other styles and 2024
mastery choices remain open.

## 2014 Great Weapon Fighting - 2026-12-22

Fighter entry offers Great Weapon Fighting with a tagged Greatsword.
An optional strike action rerolls each low weapon damage die once and uses
the replacement. Replay checks both sets of dice. The current menu selects
the policy before the strike. Individual after-roll choices remain open.

## 2014 offhand equipment - 2026-12-22

Inventory can equip a second light melee weapon with `B`. Both instances must
qualify and ordinary equipment requirements still apply. Dueling stops adding
damage while the second weapon is equipped. Ruleset 0.1.28 accepts exact
0.1.27 saves. The bonus attack and Two-Weapon Fighting style remain open.

The isolated terminal run equipped two Shortswords and showed both slots
after resume. All 1,680 workspace tests, formatting, locked checks, strict
Clippy, strict content validations, and doctor passed.

## 2014 Two-Weapon Fighting - 2026-12-22

Fighter entry now offers Two-Weapon Fighting. With two light melee weapons,
the optional strike spends a bonus action for an offhand attack. Replay checks
both profiles and the ability modifier. A negative modifier applies by default.
The style also adds a positive modifier.

The isolated terminal run recorded a +1 offhand damage modifier and resumed
with both Shortswords. Ruleset 0.1.29 accepts exact 0.1.28 saves.
Thrown choices and an after-attack prompt remain open. All 1,682 workspace
tests and the strict verification gates passed.

## 2014 shield equipment - 2026-12-22

Phase 5.2 supports a shield slot, its Armor Class bonus, and conflicts with
offhand and two-handed weapons. The terminal run raised Armor Class from 10 to
12, rejected an incompatible equip, and resumed with both items. Ruleset
0.1.30 accepts exact 0.1.29 saves. The fixture requires shield proficiency.
Nonproficient penalties and Protection's ally reaction remain open. All 1,685
workspace tests and the strict verification gates passed.

## 2014 nonproficient shields - 2026-12-22

The SRD 5.1 shield can be equipped without proficiency. Pack-authored armor
proficiency determines disadvantage on Strength and Dexterity checks, saves,
and attacks, and whether spellcasting is available. Other armor items need their
own proficiency metadata before these penalties apply to them.

The isolated terminal run showed Armor Class 12, a disadvantaged weapon strike,
blocked casting, and a successful cast after removing the shield. Ruleset
0.1.31 accepts exact 0.1.30 saves. All 1,687 workspace tests and the strict
verification gates passed. Protection's ally reaction remains open.

## 2014 Leather Armor and Defense - 2026-12-22

Leather Armor now requires light armor proficiency for unpenalized rolls and
spellcasting. The existing Defense style adds 1 Armor Class while the armor is
worn. A shield alone does not activate the style.

The terminal run equipped Leather Armor on a Wizard and confirmed blocked
casting. After selecting Fighter and Defense, Armor Class reached 12 with armor
and 14 with a shield. Removing the armor left Armor Class at 12 with the shield.
Both items and Armor Class 14 survived resume. Ruleset 0.1.32 accepts exact
0.1.31 saves. All 1,688 workspace tests and strict verification gates passed.

## 2014 light armor options - 2026-12-22

The SRD fixture now includes Padded Armor and Studded Leather alongside Leather
Armor. Padded Armor grants 11 plus Dexterity Armor Class and imposes disadvantage
on Stealth checks. Studded Leather grants 12 plus Dexterity. All three use the
light armor proficiency and activate Defense while worn.

The isolated terminal runs confirmed Padded Armor's Stealth disadvantage with
Fighter proficiency, a normal roll after removal, and normal Stealth with
Studded Leather. Studded Leather and Armor Class 13 survived resume. Ruleset
0.1.33 accepts exact 0.1.32 saves. All 1,690 workspace tests and strict
verification gates passed.

## 2014 medium armor - 2026-12-22

Hide Armor, Chain Shirt, Scale Mail, Breastplate, and Half Plate use the
SRD 5.1 base Armor Class and a Dexterity modifier capped at 2. Scale Mail and
Half Plate impose Stealth disadvantage. Each requires medium armor proficiency
for unpenalized use.

Tests cover negative, zero, capped, and above-cap Dexterity in both 2014 packs.
The terminal run used Dexterity 18 and Defense. Scale Mail and Breastplate each
gave Armor Class 17. Scale Mail imposed Stealth disadvantage, while Breastplate
rolled normally. Scale Mail and its Armor Class survived resume. Ruleset
0.1.34 accepts exact 0.1.33 saves. All 1,691 workspace tests and strict gates
passed.

## 2014 heavy armor - 2026-12-22

Ring Mail, Chain Mail, Splint, and Plate use their SRD 5.1 Armor Class without
Dexterity and impose Stealth disadvantage. Chain Mail requires Strength 13 and
Splint and Plate require Strength 15 to avoid a 10-foot speed reduction. Ring
Mail has no Strength requirement. Heavy armor proficiency controls the usual
armor penalties. A typed feature can exempt a wearer from the speed reduction.

The isolated terminal runs equipped Plate at Strength 12 and 15. Both showed
Armor Class 18 and Stealth disadvantage. Speed was 20 and 30 feet respectively,
and both values survived resume. The fixture currently offers Fighter as a
multiclass, which grants light and medium armor and shields. Starting as a
Fighter with heavy armor proficiency remains open. The exemption is covered by
an authored test feature.

Ruleset 0.1.35 accepts exact 0.1.34 saves. All 1,693 workspace tests and strict
verification gates passed.

## 2014 Fighter creation - 2026-12-22

Phase 5.2 now offers initial Fighter creation with class skills, a Fighting
Style, starting proficiencies, Second Wind, and an SRD starter loadout. Starting
armor and weapons can be transferred to runtime inventory and equipped.
The isolated terminal route checks Defense, Chain Mail, Armor Class, and resume.
The 2014 equipment choice catalog, Protection, and 2024 Fighter entry remain
open.

## 2014 Fighter armor and packs - 2026-12-22

Phase 5.2 now offers both SRD starting armor combinations and both starting
packs for Fighter creation. The weapon choices remain to be completed.
The terminal route and save migration cover the new choices.

## Keen Mind quest journal recall - 2026-12-22

Phase 5.3 now recalls visible quest and objective updates in Memories.
Locked objectives and reward effects remain private. The broader recall
work continues with other recorded information.

## Keen Mind class training recall - 2026-12-22

Phase 5.3 now includes the original training progress and learned feature
in attended-class memories. The broader recall work remains open.

## Keen Mind class cohort points - 2026-12-22

Phase 5.3 now shows the original cohort point changes and their reasons in
attended-class memories. The broader recall work remains open.

## True Alchemist natural aging - 2026-12-22

Phase 5.3 applies the level-18 Transfiguration feature's reduced natural aging
rate. Unique Stone and Elixir creation and natural-cause mortality remain open.


## 2024 Wizard Spell Mastery - 2026-12-22

Phase 5.2 now supports the level-18 selections, always-prepared spells, and
slot-free casts. A synthetic terminal fixture exercises the feature. The
long-rest exchange and additional spellbook content remain open.

## 2024 Wizard Spell Mastery exchanges - 2026-12-22

Phase 5.2 supports one same-level mastery exchange after a long rest, including
rests that also exchange a cantrip. The terminal exposes both choices and
restores them from saves. The spell catalog still needs expansion for natural
level-18 progression.

## 2024 Wizard Signature Spells - 2026-12-22

Phase 5.2 now supports the level-20 selections, always-prepared spells, and
independent slot-free casts that recover on a short or long rest. The terminal
fixture exercises selection and resume. The full spell catalog for natural
level-20 progression remains open.

## 2024 Wizard natural spellbook progression audit - 2026-12-29

The audit measured 24 leveled spells and four cantrips against the 40 and 44
known-spell targets at Wizard levels 18 and 20. Subsequent Darkness and
Longstrider slices raised the embedded catalog to 26 leveled spells. The
reduced capstone fixtures still do not prove natural progression. The OpenSpec
requires a source-backed, tier-eligible path with six spells at level 1 and two
at each later level,
ending with both capstone choices and save/resume checks. Source spell data is
grounded in the [SRD 5.2.1](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf).

## 2024 Wizard Darkness - 2026-12-30

Darkness is a level-two point-targeted Wizard spell that creates a 15-foot
heavy-obscurement area within 60 feet for up to 100 rounds while concentration
lasts. It is selectable for level-two Spell Mastery. The isolated terminal
route casts Darkness at the Practice Echo and resumes with the area and spent
slot saved. The 2026-12-30 release advances the standalone SRD, embedded Wizard
ruleset, and campaign to `.1.67`, `.1.63`, and `.1.33`, accepting exact
`.1.66`, `.1.62`, and `.1.32` predecessors. Darkness removes level-two-or-lower
spell-created light when its bright or dim emission overlaps the Darkness
area, including when the emitter is outside it. Replay validates the removed
condition snapshot, and deterministic tests cover overlap and non-overlap.
Save schema 12 remains unchanged. Object-centered Darkness and opaque
coverings remain open; the duel treats cone reach symmetrically because it does
not persist facing.

## 2024 Wizard Longstrider - 2026-12-29

Longstrider is now in the standalone 2024 SRD and embedded Wizard catalogs as
a level-one Transmutation spell. A typed timed condition adds 10 feet to the
target's speed for 600 duel rounds. Wizard spellbooks and level-one Spell
Mastery can select it. Rulesets are `.1.52` and `.1.48`; the campaign is
`.1.18`. Exact predecessor migration is covered, and save schema 12 stores the
per-cast target list while defaulting schema-11 events to one target. Longstrider
gains one additional target per slot above 1st. The spellbook selects distinct
legal targets for one cast; core validates and replays each condition and spends
one slot. The TUI test casts on two targets, saves, resumes, and confirms both
conditions. The manual terminal route moved the Practice Echo from 30 feet to
5, cast on the Echo and Ada with one second-level slot, then quit and resumed
with both 600-round conditions and the slot count intact. The natural level-20
spellbook gate remains open.

## 2024 Wizard Dispel Magic - 2026-12-22

Phase 5.2 now resolves Dispel Magic against all modeled ongoing spell conditions
on one creature. Separate checks and replay cover higher-level spells. The
terminal fixture dispels Mage Armor and Blur. Object and independent magical
effect targets remain open.

## 2014 Wizard Dispel Magic - 2026-12-22

Phase 5.2 now includes Dispel Magic in the 2014 Wizard catalog. The terminal
playtest removes Mage Armor and Blur from the caster and verifies the result
after resume. Object and independent magical-effect targets remain open.

## Wound-Cleaning Potion - 2026-12-22

Phase 6 adds the source's ten-dose potion and four ingredients to both Wands &
Wizards catalogs. The Academy provides the formula, laboratory, kit, and
ingredient stock. The terminal playtest brews the potion and stabilizes a
prepared downed opponent. The bottle retains nine doses after resume.

The current duel supports one opponent within five feet. The Star Grass Salve
formula remains open because the source does not list its ingredients.

## Wiggenweld Potion - 2026-12-22

Phase 6 adds Wiggenweld brewing and a typed spell-condition remedy. The
Academy supplies the source's ingredients and a recovery practice partner.
The terminal playtest casts Stupefy, uses the potion, and resumes with the
dose spent. Exact Academy .229 saves upgrade without resetting shop stock.

The current duel supports one visible opponent within five feet. Other
allies and spell-free sleep remain open.


## Fire Protection Potion - 2026-12-22

Phase 6 adds Fire Protection Potion brewing and a one-hour typed fire
resistance. The Academy supplies Bursting Mushroom, Powdered Wartcap, and a
Vial of Salamander Blood. Brew at the Potions Laboratory with a Potioneer's
Kit. Use the dose from inventory and inspect the character sheet for its
remaining duration.

The terminal playtest covers brewing, use, and resume. Other damage types
remain unaffected.


## Memory Potion - 2026-12-22

Phase 6 adds Memory Potion brewing and ten minutes of advantage on the
source's three Intelligence skills. Brew with Galanthus Nivalis, Sneezewort,
and a Jobberknoll Feather at the Potions Laboratory.

The terminal route travels to Academy Grounds before drinking and taking
the Charms Assessment. Restoring lost memories remains open until the game
models reversible memory loss.


## Draught of Peace - 2026-12-22

Phase 6 adds Draught of Peace brewing with a Porcupine Quill, Powdered
Moonstone, and Syrup of Hellebore. A dose removes the user's charm and fear
conditions and grants advantage on saves against them for one hour.

The isolated terminal playtest starts with fear and checks its removal.
Temporary indifference and the possible return of suppressed conditions
remain open.

## Strengthening Solution playtest - 2026-12-22

Phase 6 adds Strengthening Solution with its source ingredients and a
one-hour Strength minimum of 21. The configured character sheet shows the
effective score. Source scores remain unchanged, and an already sufficient
score consumes the dose without extending the effect.

The isolated terminal route brews, drinks, and resumes. Use
`./scripts/prepare-strengthening-solution-playtest.ps1` to repeat it.

## Befuddlement Draught - 2026-12-22

The Phase 6 potion route now brews, uses, and resumes the draught. The
Charms Assessment shows disadvantage while the condition lasts. Core tests
cover the fear-save exception and the world and duel clocks. Specialized
casting checks outside the shared check paths remain open.

## Elixir to Induce Euphoria - 2026-12-22

The Phase 6 route brews and uses the elixir, resumes with its timed
condition, and checks Deception with disadvantage. Core tests cover
skill matching, psychic resistance, and expiry.

## Befuddlement and dispel checks - 2026-12-22

The shared dispel resolver now applies the caster's ability-check penalties.
The terminal route verifies disadvantage with Finite Incantatem and resumes
the saved duel. A current-code audit found that higher-level dispels and
Langlock interruptions are the specialized checks matching the Wands & Wizards
condition modifiers; both use the shared roll and replay checks. Depulso's
Strength (Athletics) contest has no matching Strength modifier in either W&W
catalog. The audit is recorded in the [Phase 6 review](review-ledger.md).

## Draught of Peace antidote - 2026-12-23

The Draught removes Elixir to Induce Euphoria and prevents another dose from
applying its condition while the Draught lasts. A blocked dose is consumed.
The isolated terminal route brews both potions, uses the Draught, and confirms
the Elixir has no effect. Temporary indifference and other suppressed
conditions remain open.

## Wit-Sharpening Potion - 2026-12-23

Phase 6 now supports the source's two ability minimums and its antidote to
Befuddlement Draught. The Academy provides the formula and ingredients. Exact
Academy .237 saves upgrade to .238 with existing stock preserved. The
[Phase 6 tasklist](tasklists/phase-06.md) records the terminal route.

## Baruffio's Brain Elixir - 2026-12-23

Phase 6 supports one hour of Intelligence check advantage and the elixir's
antidote to Befuddlement Draught. The Academy sells a finished dose because
the source does not supply a formula. Other listed antidote targets remain
open. The [Phase 6 tasklist](tasklists/phase-06.md) records the terminal route.

## Infirma Cerebra antidotes - 2026-12-23

Phase 6 now covers the source-listed Infirma Cerebra antidote for Baruffio's
Brain Elixir and Wit-Sharpening Potion. Both terminal routes remove the
matching active spell condition and resume successfully. Other listed
antidote targets remain open.

## Beautification Potion - 2026-12-23

Phase 6 covers the source's ten-minute Charisma skill bonus. The isolated
terminal route used the potion, rolled Deception with a d4, and resumed with
the condition active. The [Phase 6 tasklist](tasklists/phase-06.md) records the
playtest and exact .240 save upgrade. The broader Phase 6 work remains open.

## 2024 Fighting Style feats - 2026-12-23

Phase 5.2 now records the four SRD Fighting Style feats. An isolated terminal
route demonstrates the Great Weapon Fighting damage minimum and resumes the
duel. Fighter entry still requires weapon mastery and style replacement.
Versatile grips and additional damage dice remain open. See the
[Phase 5.2 tasklist](tasklists/phase-05.2.md) for the playtest.

## 2024 Fighter style replacement - 2026-12-23

The 2024 Fighter may optionally replace its existing Fighting Style feat at
each later Fighter level. Only styles with uniquely owned, reversible runtime
effects qualify for removal. Skipping the optional choice keeps the current
style. An isolated terminal route replaces Defense with Archery, advances to
level 2, and resumes with the upgraded save passing doctor. Exact `.35`
ruleset / `.1.4` campaign saves upgrade to `.36` / `.1.5`; the save schema is
unchanged. Fighter entry remains gated on weapon mastery. See the [Phase 5.2
tasklist](tasklists/phase-05.2.md) for the playtest script and controls.

## 2024 weapon mastery choices, Graze, and Sap - 2026-12-28

Phase 5.2 now stores six typed 2024 weapon mastery options and the Fighter's
3/4/5/6-choice progression at levels 1, 4, 10, and 16. A long rest can replace
one selected weapon while retaining the other choices. Graze applies the
nonnegative attack ability modifier on a miss with a mastered weapon, and
replay checks the result. Sap applies Disadvantage to a target's next attack
after a mastered weapon hits; replay checks the selected weapon and condition.
The other six mastery properties still need runtime support, so 2024 Fighter
entry remains gated. The 2024 SRD ruleset and Wizard campaign are now 0.1.38
and 0.1.7; exact 0.1.37 / 0.1.6 saves are recognized without a schema change.

The disposable terminal playtest equipped a mastered Longsword, selected
Weapon Strike from the scrollable Actions list, and hit the Practice Echo for
6 damage. The saved combat log records Sap and the enemy's next attack roll
with Disadvantage; relaunch resumed at round two. Focused core, content,
save-migration, and TUI action-list tests pass. Formatting, locked workspace
check, strict Clippy, the full all-features workspace test suite, strict
2014/2024 SRD and W&W ruleset validation, strict Academy and 2024 Wizard
campaign validation, and both campaign doctors pass. The [Phase 5.2 tasklist](tasklists/phase-05.2.md)
records the six remaining properties. The [generic character exchange playtest](guide-05f-generic-character-playtest.md#2024-weapon-mastery-exchange)
and [Sap combat run](guide-05f-generic-character-playtest.md#2024-sap-weapon-mastery-combat-run)
document both terminal workflows.

## 2024 Slow weapon mastery - 2026-12-28

The 2024 ruleset catalogs now include a dedicated Slow condition that reduces
Speed by 10 feet. A mastered Slow weapon applies it only after a successful
hit deals positive damage and the target remains alive; the existing movement
restriction model caps overlapping reductions at 10 feet and expires the
condition at the wielder's next turn. Replay checks the declared weapon action,
selected and equipped weapon, attack slot, positive damage, and authored
condition. No saved field was added; save schema 11 remains current.

Ruleset `0.1.39` and campaign `0.1.8` accept exact `0.1.38` / `0.1.7` saves.
The current fingerprints are `8100f74dd85d9974fe5390c8f427a70522b0f6a239e1deffa6d67ce566c5ac4d`
and `da5722cb804c0dfb66a9c0bc98add6c126bff9a8697e500b24192555c059b959`.
Focused core tests cover the 30-to-10-foot approach, an unmastered weapon, and
zero damage; content validation rejects a missing Slow condition. The TUI
resume regression offers Weapon Strike, executes the saved Longbow duel,
persists and reloads the event log, and confirms the Practice Echo remains at
10 feet in round two. The disposable fixture script and manual terminal steps
are in the [generic character playtest](guide-05f-generic-character-playtest.md#2024-slow-weapon-mastery-combat-run).

The full all-features workspace suite, formatting, locked check, strict Clippy,
strict 2014/2024 SRD and W&W ruleset validation, strict Academy and 2024 Wizard
campaign validation, and Academy/Wizard doctors pass. Four properties remain:
Cleave, Nick, Push, and Topple. 2024 Fighter entry stays gated.

## 2024 Vex weapon mastery - 2026-12-28

Vex applies after a selected weapon deals positive damage to a living opponent.
Its typed one-attack condition grants Advantage to the player's next attack.
Replay checks the selected and equipped weapon, slot, hit, damage, and authored
condition. A two-attack core regression proves that a Vex hit can benefit the
next attack in the same action; another verifies that a miss consumes it. The
isolated Rapier route saves and resumes with Vex pending, then confirms the
resumed attack uses Advantage. Cleave, Nick, Push, and Topple remain open, so
2024 Fighter entry remains gated.

## 2024 Topple weapon mastery - 2026-12-29

Topple now resolves after a selected weapon hit with a Constitution save at
DC 8 + the attack ability modifier + proficiency bonus. A failed save applies
the typed Prone condition. Core tests verify replay, same-action melee
Advantage, the opponent's disadvantaged response, an unselected weapon, and a
hit whose damage is reduced to zero by immunity. The TUI regression loads a
selected maul, confirms Weapon Strike is available, then saves and resumes the
duel with Prone intact.

Ruleset `0.1.41` and Wizard campaign `0.1.10` accept exact `0.1.40` / `0.1.9`
saves without changing schema 11. Their fingerprints are
`5e79a5d26304bf26aa9ee7628b7f442d34a9d96d5556799b83c0cf97d8292301` and
`c4d68cf68e27a65b97be281dfb1098390187166f662148240121c1563e1007f1`. The
isolated Topple script passes strict campaign validation and doctor. The
[generic character playtest](guide-05f-generic-character-playtest.md#2024-topple-weapon-mastery-combat-run)
documents the terminal controls. Cleave, Nick, and Push remain open; 2024
Fighter entry stays gated. Formatting, locked check, strict Clippy, and the
full all-features workspace suite pass, including the accessibility snapshot
test. Strict 2014/2024 SRD and W&W validation, strict Academy and Wizard
campaign validation, and both doctors pass. The 2024 predecessor regression
now covers 41 exact releases.

## 2024 Push weapon mastery - 2026-12-29

Push is implemented for the selected Greatclub in both 2024 catalogs. A hit
moves a known Large-or-smaller target 10 feet away, even if damage is zero;
unknown-size and Huge-or-larger targets are not moved. Replay checks the hit,
weapon, selected mastery, slot, size, and distance. The projection affects
follow-up reach and the opponent response. Ruleset `.41` / campaign `.10`
saves migrate to `.42` / `.11` without a schema change. The TUI test preserves
the push after save and resume, and the isolated playtest fixture passes strict
validation and doctor. See the [Push terminal run](guide-05f-generic-character-playtest.md#2024-push-weapon-mastery-combat-run).

Workspace formatting, locked check, strict Clippy, and all-features tests pass.
All 107 terminal transcript playthroughs and the accessibility snapshot test
pass. Strict bundled ruleset and campaign validation and both campaign doctors
pass. Cleave is the remaining 2024 mastery property; Fighter entry stays gated
until it can resolve against a multi-opponent combat model.

## 2024 Nick weapon mastery - 2026-12-28

Nick is implemented for the selected, equipped Light Sickle in the standalone
and Wizard catalogs. Its Light extra attack is part of the Attack action and
does not consume a Bonus Action; the attack remains available after the Bonus
Action was spent. Replay uses the selected offhand mastery to preserve the
existing combat event shape. Content validation rejects Nick on a weapon that
is not Light and melee. Core tests cover replay and Bonus Action accounting;
the TUI regression checks terminal availability and save/resume.

Ruleset `0.1.43` and Wizard campaign `0.1.12` accept exact `.42` / `.11` saves
without changing schema 11. Fingerprints are
`094c118ed4b7695a8b64673525cfad6eabdd29d342ad757051cd86d37dd7bbb4` and
`56493c3e4009ac860cf8e68e87a45d93548169567fd1af7b815604375fedcc55`. The
isolated playtest pack passes strict validation and doctor; see the [Nick
terminal run](guide-05f-generic-character-playtest.md#2024-nick-weapon-mastery-combat-run).
Cleave remains open because the duel currently supports only one opponent.
Formatting, locked check, strict Clippy, and the all-features workspace suite
pass. Strict bundled ruleset/campaign validation and both campaign doctors
also pass; the suite includes 107 transcript playthroughs and the accessibility
snapshot regression.

## Stable-ID opponent movement replay - 2026-12-28

Added replayable movement events keyed by additional-opponent ID. Replay checks
the prior position, authored speed, and conscious state, then updates the saved
position and target distance. Legacy player and primary-opponent movement also
refreshes added-opponent distances. Four focused core tests and the locked
workspace check pass. Ordered response turns, a live multi-opponent fixture and
fingerprint migration, and the terminal target picker remain open; Cleave and
2024 Fighter stay gated.

## Authored-order opponent response turns - 2026-12-29

Living additional opponents now take independent response turns in authored
roster order after the primary opponent. Their movement, basic attacks, damage,
condition turn processing, defeat, and paused-reaction continuation use stable
IDs. A defaulted pending attacker field preserves old pending attack saves. The
TUI transcript and reaction prompt identify the added attacker. Six focused
core tests cover response order, movement and replay, invalid-attacker replay,
downed-opponent skipping, primary-down continuation, reaction continuation,
and pending-attack RON save/resume. A focused TUI test covers the attack
transcript. The live fixture and exact content-fingerprint migration, manual
terminal playthrough, and player target picker remain open.

## Stable-ID direct strike targeting - 2026-12-28

The terminal can cycle Tab through legal targets for direct weapon and unarmed
strikes. Core commands retain the selected target through attack rolls, damage,
typed defenses, replay, and save/resume; the primary opponent remains untouched
when an added opponent is selected. Focused tests cover an unarmed strike in
the TUI and a weapon strike in core. Existing weapon mastery snapshots still
target the primary opponent, so mastered weapons stay on that route until
those event contracts support stable IDs. A content fixture, exact fingerprint
migration, and manual terminal playthrough remain open; Fighter and Cleave stay
gated until they are complete. Formatting, locked check, strict Clippy, the
all-features suite (821 core, 342 content, 578 TUI, and 107 transcript tests),
strict Academy and W&W validation, and Academy `doctor` pass.

## 2024 paired-echo fixture and campaign migration - 2026-12-29

The Wizard campaign now offers a paired-echo encounter with one stable-ID
additional opponent at the opposite signed battlefield position. Campaign
version 0.1.13 registers the exact 0.1.12 fingerprint as its direct campaign
predecessor; unknown predecessor content is rejected and save schema 11 is
unchanged. The published ruleset migration test now lands on campaign 0.1.13.

The isolated playtest script prepares a Greatclub character and copied pack.
Strict campaign validation and doctor pass. The terminal shows the pair choice;
the transcript run starts combat, records both positions, resolves the primary
response, then moves the added echo and records its stable-ID reaction. The
real TUI resumes on the saved reaction prompt with Shield available. The saved
campaign carries the 0.1.13 fingerprint and additional-opponent state.

Focused TUI tests cover the authored encounter and exact migration/unknown
fingerprint rejection. The fixture, migration, and response route are complete.
Cleave's distinct-target extra attack remains the Phase 5.2 blocker for 2024
Fighter entry.

## 2024 Fighter Tactical Mind — 2026-12-29

The standalone 2024 SRD and the isolated Fighter ruleset are now `0.1.46`.
Fighter level 2 grants Tactical Mind. After a failed active ability check, the
terminal offers `T` to roll 1d10 and add it to that result. Second Wind is spent
only if the updated check succeeds; a failed adjusted check keeps its use.
Event replay verifies the check and resource values, and the exact `.1.45`
predecessor fingerprint migrates with save schema 11 unchanged.

Focused core tests cover both outcomes, replay, forged spending, and rejection
without RNG or resource changes. The terminal action and exact save migration
have focused tests, and strict Fighter ruleset validation and doctor pass. The
isolated level-two terminal route failed its DC 100 chart check with 18, then
used Tactical Mind for a 5-point increase to 23. The check stayed failed, both
Second Wind uses remained, and the same scene and check resumed after relaunch.
Phase 5.2 and the broader guide continuation remain active.

## 2014 Protection reaction — 2026-12-28

Both 2014 SRD catalogs expose Protection as a typed Fighting Style feature.
When the player has a shield and reaction, a visible primary opponent targeting
a living encounter ally within 5 feet pauses before the attack roll. The
player may impose disadvantage or let the original attack mode resolve. If
the pending state is saved and resumed, the same choice remains available;
using Protection spends the reaction once. Focused tests cover eligibility,
decline, disadvantage, save/resume, replay, and content validation. The
shield-equipped 2014 Wizard terminal route leveled into Fighter, chose
Protection, equipped the Shield, and triggered the Practice Echo's attack on
the partner. The prompt offered use or decline; using it recorded
`CombatProtectionReactionUsed` and resolved the attack with Disadvantage.
Exact `.1.39` and `.1.23` save fingerprints migrate to ruleset `.1.40` and
campaign `.1.1`; altered fingerprints are rejected. The distinct tactical-demo
Courtyard partner route remains an open manual check.

## 2024 Fighter Action Surge — 2026-12-29

The standalone SRD and isolated Fighter ruleset advance from `.1.46` to `.1.47`.
Fighter levels 2–16 receive one Action Surge use, and level 17 receives two;
uses recover on a Short or Long Rest, with at most one use per turn. The
evented combat phase defers the opponent response after the first action,
rejects Magic actions in the additional phase, and closes when the extra action
resolves or the player ends the turn. Saved phase fields default for older
schema-11 saves, and the exact `.1.46` fingerprint migrates.

Focused core tests cover use limits, rest recovery, serialization, replay, and
rejection without RNG/resource mutation. The isolated terminal run activates
Action Surge, resolves a first action, saves and resumes the extra-action
window, then ends the turn and observes one opponent response. The all-features
workspace suite, locked check, strict Clippy, strict campaign/ruleset
validation, and Academy/Fighter doctor checks pass. Phase 5.2/5.3, Phase 6, and
the Guide 00–28 continuation remain active.

## 2024 Wizard Grease — 2026-12-29

Grease is now authored in both 2024 catalogs as a level-one point-targeted
spell. Its area save applies Prone on failure and creates one minute of
difficult terrain. The duel does not model repeat saves when a creature enters
the area or ends a turn there. A condition-only area save now passes typed
validation and runtime resolution without changing the shared-damage checks
used by damage spells. The spell is in Wizard grants, initial spellbook
choices, and level-one Spell Mastery. Exact predecessor migrations preserve
save schema 12. The isolated terminal route cast Grease on the Practice Echo.
Its save succeeded, and the area plus the spent first-level slot were still
present after quit and relaunch. Formatting, locked workspace check, strict
Clippy, and all-feature workspace tests pass, including the accessibility
snapshot and 107 terminal transcripts. Strict campaign/ruleset validation
reports no diagnostics, and Wizard doctor reports `ok`. The natural spellbook
progression gate remains open.

## 2024 Wizard Freezing Sphere — 2026-12-29

Both 2024 catalogs now include source-backed Freezing Sphere as a level-six
Wizard spell. The duel resolves a 60-foot-radius cold burst centered within
300 feet, a Constitution save for 10d6 damage (half on success), and one extra
d6 per slot level above 6. Optional held-globe and frozen-water effects are
not modeled. Exact migration mappings preserve schema 12. Current standalone,
embedded, and campaign fingerprints are listed in the Phase 23 handoff. The
focused catalog and level-eleven cast/resume tests pass, as do strict pack
validation and Wizard doctor. In the isolated terminal playtest the Practice
Echo was targeted at 30 feet, the sixth-level slot was spent, and relaunch
resumed at the saved Shield reaction with the slot still spent. The catalog
now has 28 leveled spells; 12 are still needed for level 18 and 16 for level
20. Level 12 requires 28 known spells and allows spells through level 6, so
the pool can meet its count. Level 13 requires 30 spells and adds a level-7
slot; the catalog is two spells short at that level and has no level-7 choice
yet. The all-feature workspace suite, formatting, locked check, strict Clippy,
and strict content validation pass, including the Windows accessibility
snapshot and 107 terminal transcripts.

## 2024 Wizard progression correction — 2026-12-29

The earlier capacity note counted level-8 Sunburst and level-9 Meteor Swarm as
choices at level 12. They are above that level's slots. The corrected catalog
has five cantrips and 32 leveled Wizard spells. It supplies 29 eligible leveled
spells through level 6 for the level-12 requirement of 28, and exactly 30
eligible spells through level 7 for the level-13 requirement of 30. Finger of
Death is the sole level-7 choice. The full pool is still short by eight spells
at level 18 and twelve at level 20, so natural capstone progression remains
open.

The standalone SRD `.1.55`, embedded Wizard ruleset `.1.51`, and campaign
`.1.21` preserve exact predecessor migrations with save schema 12 unchanged.
Both catalogs validate. Six content tests verify the five choices and counts;
six TUI tests verify the level-13 chooser and spell casts through save/resume.
The isolated script prepares all five terminal fixtures. Finger of Death was
cast through the line-oriented terminal and resumed in round 2 with the
seventh-level slot spent. Manual checks for the other four spells remain open.
Formatting, locked check, strict Clippy, and the all-feature workspace suite
pass; the accessibility snapshot and 107 transcript playthroughs pass. Strict
Academy, Wands & Wizards, both SRD rulesets, and Wizard campaign validation
report zero diagnostics. Academy and Wizard doctor report `ok`.

## 2024 Wizard spellbook terminal playthroughs — 2026-12-29

The remaining four manual routes from the level-13 progression slice now pass.
Circle of Death affected the player and Practice Echo in its modeled area,
halved damage on the player's successful save, and spent its sixth-level slot.
Disintegrate dealt its failed-save force damage and spent a sixth-level slot.
Sunbeam dealt radiant damage, applied one round of Blinded on the failed save,
and spent a sixth-level slot. Chill Touch hit at 5 feet and rolled three
separate d10 damage dice at character level 15 without spending a slot. All
four isolated copies saved and resumed at round 2 with the spellbook available.
Together with the earlier Finger of Death route, all five manual spell
fixtures are now covered. Natural level-14 through level-20 spellbook
progression and the level-18/20 capstone resume path remain open.

## 2024 Wizard Greater Invisibility — 2026-12-29

The standalone and embedded 2024 SRD catalogs add Greater Invisibility as a
level-four Wizard spell. Its source is the [SRD 5.2.1 entry, page 137](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=137).
Its one-minute concentration applies the Invisible combat condition to the
caster, granting Advantage on the caster's attacks and
Disadvantage on attacks against the caster. The duel targets only the caster;
sight-based detection and other visibility interactions are not represented.

Standalone ruleset `.1.56`, embedded ruleset `.1.52`, and Wizard campaign `.1.22`
register exact `.1.55`, `.1.51`, and `.1.21` predecessors. The terminal fixture
spent a fourth-level slot, left 9 rounds after the Practice Echo responded,
and resumed in round 2 with the condition active. Level 14 remains one eligible
spell short; the level-18 and level-20 catalog gaps are seven and eleven.
Formatting, the locked workspace check, strict Clippy, and the all-feature
workspace suite pass with 1,963 tests passed and 3 ignored. This includes the
Windows accessibility snapshot and all 107 terminal transcripts. Strict
Academy, Wands & Wizards, D&D 2014/2024, and Wizard campaign validation report
zero diagnostics; Academy and Wizard doctor report `ok`.

## 2024 Wizard Power Word Stun — 2026-12-29

Power Word Stun is in both 2024 SRD catalogs and the Wizard grant. Its typed
conditional effect checks the target's current HP against 150, records the HP
snapshot and selected branch in the cast event, and replay rejects a forged
snapshot. At or below the threshold, Stunned repeats a Constitution save at
the end of the target's turns. Above it, Speed 0 prevents movement through the
target's response. The cast preview shows the threshold and both outcomes.

Standalone `.1.59`, embedded Wizard `.1.55`, and campaign `.1.25` accept exact
`.1.58`, `.1.54`, and `.1.24` predecessors with schema 12 unchanged. The grant
contains 36 leveled spells: 32, 33, 33, 35, 35, and 36 are eligible through
the respective level-12 through level-17 slot tiers. Level 18 still needs four
choices and level 20 needs eight. Both isolated terminal fixtures validated.
At 150 HP the Echo failed its repeat save, then resumed in round 2 with
Stunned active and the level-eight slot spent. At 151 HP Speed 0 kept it at 30
feet through its response; the duel resumed in round 2 with the slot spent.
Formatting, the locked workspace check, strict Clippy, and the all-feature
workspace suite pass. The TUI suite passes 612 unit tests and all 107 terminal
transcripts, including the accessibility snapshot. Strict Academy, Wands &
Wizards, D&D 2014/2024, and Wizard campaign validation report zero diagnostics;
Academy and Wizard doctor report `ok`.

## Keen Mind potion deconstruction recall — 2026-12-30

Memories now includes a recipe learned through successful potion
deconstruction when the saved character knows that recipe. It deduplicates
the result with ordinary recipe learning and excludes failed, missing, or
unverified recipe results. The parent recall item remains open for other
recorded information delivered outside scenes and conversations.

## Keen Mind Monster Hunting recall — 2026-12-30

Memories now includes the latest validated track study and latest in-range
sensed location for each creature within the recall window. Track facts use
the ten-minute study completion time; sensed locations retain the scene,
direction, distance, and observation time. Invalid, out-of-range, and
scene-mismatched tracking results are omitted. The event timeline supplies
these entries without new saved fields. An isolated 80×24 run studied and
marked the mooncalf, followed its tracks, saved, and resumed. Memories showed
the Day 1 00:20 track facts and the northeast, 20-foot observation at A Narrow
Route, along with the successful Wisdom check. Strict validation reported zero
warnings and errors; `doctor` reported `ok`. Other recorded information
delivered outside scenes and conversations remains open.

## Keen Mind residence invitation recall — 2026-12-30

Memories now retains the latest accepted invitation per residence when its
occupant is authorized and the invitation remains active. The journal shows
the occupant, residence ID, and received time. The event timeline provides the
record without a save-schema change. A manual Vampirism route is documented in
the Phase 5.3 tasklist; it was not run interactively for this slice. Other
recorded information delivered outside scenes and conversations remains open.

## Keen Mind disguise inspection recall — 2026-12-30

Memories now includes the latest validated disguise inspection for each
condition and observer. It retains the observer name, saved spell DC,
Investigation roll, recognition result, and event-time clock value. The entry
uses the existing Keen Mind window and event log, so no save fields or
migration were added. A TestBackend check verifies journal text, and the
Academy terminal transcript casts Crinus Muto, asks Iren to inspect the
disguise, resumes the save, and opens Memories. A focused 80x24 inspection
from the authored disguise-study checkpoint resolved Investigation 9 vs DC 10
as unrecognized; after quit and resume, the same result and event time remained
in Memories. Autonomous inspections and persistent NPC knowledge remain open.

## Shared-clock simulation and rumor split — 2026-12-30

The simulation facade now keeps its established `simulation::*` paths while
schedule, calendar, restock, living-world, boundary, and error code live in
focused modules. Rumor definitions and saved knowledge, deterministic
transmission planning, and replay validation are also separate. Event variants
and serialized fields did not change, and no save migration or content version
was needed.

Formatting, locked workspace check, strict Clippy, and the all-feature
workspace suite pass (2,043 passed, three ignored). All 108 terminal transcript
playthroughs pass, including the living-world wait/resume route. Strict Academy,
W&W, D&D 2014 and 2024 ruleset, and Wizard campaign validation report zero
diagnostics; Academy doctor reports `ok`. See the
[maintainability ledger](maintainability-modularization.md) for the module
map. Additional edition-specific rules work waits for the user's source
materials; source-independent guide work continues.

## Keen Mind companion return recall — 2026-12-30

Keen Mind Memories now includes companion return summaries after the player
reads them in the Guide 27 planner. The event timeline preserves the activity,
outcome, optional d20 result, and read time. Core checks reject unread, stale,
or mismatched transitions and cover feature gating, expiry, and save
reconstruction; a TestBackend journal test checks the rendered entry. The
companion-world transcript reads the summary and verifies the acknowledged
state after resume. The combined Keen Mind and Guide 27 interactive route
remains pending because the current Guide 27 demo does not expose Keen Mind.
No D&D source material or save-schema changes were used.
`cargo fmt --all --check`, locked workspace check, strict all-target/all-feature
Clippy, and the full all-feature test suite pass (2,047 passed, three ignored;
899 core tests, 638 TUI unit tests, and all 108 terminal transcripts). Strict
Academy and W&W validation report zero warnings and errors; Academy doctor
reports `ok`.

## Guide 16 support and limited-resource simulation — 2026-12-30

The combat simulator can now run an authored support companion and a player
with one first-level slot before the policy falls back to cantrips. Its
`--combat-only` mode keeps the encounter's duel attacks but disables objective,
boss, threat, AI-goal, and hazard behavior for a damage-race fixture. The JSON
report records player slot use, companion actions, aid, and companion slot use.

```powershell
cargo run -p storyforge-tui --locked -- simulate combat observatory.encounter.shattered-observatory --pack campaigns/shattered-observatory --runs 2 --first-seed 1 --max-rounds 30 --combat-only --limited-resources --support-companion observatory.actor.keeper
```

The deterministic Observatory check uses seed 2 twice. Both runs end in
victory, spend one player slot, and record three keeper aid actions; the
keeper's aid is free in this authored content. Seeds 1–2 produce victories in
9–12 rounds and three aid actions total. The Guide 16 level-five party versus
three-enemy fixture, general protection objectives, and additional reaction
triggers remain open. No new edition rules or save fields were added.

## Keen Mind residence invitation recall playtest — 2026-12-30

The Vampirism isolated-playtest helper now provisions Keen Mind as well, which
makes the Memories tab available for this route. At 80×24, the residence
invitation was recorded for Iren at the threshold. After resuming, Memories
showed `Residence invitation · Iren [Day 1 04:00]` and
`academy.residence.iren`; a second quit and resume preserved the entry. The
fresh helper copy passed strict validation with zero warnings or errors, and
`doctor` reported `ok`. No save schema or D&D rules changed.

## Phase 6 hostile Sagittario modifier playtest — 2026-12-30

Added `prepare-hostile-sagittario-playtest.ps1`, which builds a disposable
Academy copy with a synthetic hostile Sagittario action. At 80×24, the Rain
Wraith rolled 25 against AC 16, then rolled 1d8+4 for 11 damage; Mira went
from 49 to 38 HP. After quitting and relaunching, the terminal resumed the
same duel at round 3 with 38 HP. The saved event records the attack modifier
and damage modifier as +20 and +4. Strict validation reported zero warnings
and errors, and `doctor` reported `ok`. The fixture values are test setup,
not new W&W rules or save fields. Other Phase 6 effect families and duel gaps
remain open.

## Phase 6 Spell Deflection playtest — 2026-12-30

The hostile Sagittario fixture now adds the spell to both disposable saved
known-spell lists, which satisfies the feature's eligibility check. At 80×24,
the Rain Wraith's no-save spell prompted `Deflect without redirection` for 2
Sorcery Points. The saved event has no effect applications and records Sorcery
Points falling from 5/5 to 3/5; Mira stayed at 49 HP. After quit and relaunch,
the terminal resumed the duel at round 2 with 49 HP, and the save retained the
three-point pool. Strict validation reported zero warnings and errors, and
`doctor` reported `ok`. This verifies the no-save deflection path; redirected
spells and other reaction types remain open.

## Guide 23 campaign item and world replay split — 2026-12-31

Moved item use, crafting, potion deconstruction, and magic-item identification
replay into `engine/replay/campaign/items.rs`. Moved scene-authorized
observations and tracking, aging and substance checks, residence invitations,
sunlight damage, and additional-opponent validation into `world.rs`, split
between observation and living-world handlers. The dispatcher keeps the same
event order and stops at the same invalid batches. No gameplay rule, event
serialization, or save schema changed.

Formatting, locked workspace check, strict all-target/all-feature Clippy, and
all-feature tests pass (2,084 passed, 11 ignored), including 921 core tests,
651 TUI unit tests, and all 108 terminal transcripts. Strict Academy and W&W
validation report zero warnings or errors; Academy doctor reports `ok`. Guide
23 and the workspace-wide production-module review remain open.

## Guide 23 quest evaluation split — 2026-12-31

Moved deterministic quest start, deadline, objective, reward, and saved-progress
validation into `engine/quest/evaluation.rs`. `quest.rs` re-exports
`evaluate_quest` at its existing public path and retains quest definitions,
catalogs, and command/event models. The existing quest tests still cover stable
objective ordering, exact deadlines, and one-time rewards. No serialized quest
or save shape changed.

Formatting, locked workspace check, strict all-target/all-feature Clippy, and
all-feature tests pass (2,084 passed, 11 ignored), including 921 core tests,
651 TUI unit tests, and all 108 terminal transcripts. Strict Academy and W&W
validation report zero warnings or errors; Academy doctor reports `ok`. Guide
23 and the workspace-wide production-module review remain open.

## Guide 23 ruleset validation split — 2026-12-31

Moved the ordered cross-catalog validation pass and travel-check modifier
validation into `ruleset/validation.rs`. `ruleset.rs` keeps pack loading,
manifest types, and the existing public `validate_ruleset` path. Diagnostic
codes, severity, and order remain unchanged. No pack content or runtime rule
changed.

Formatting, locked workspace check, strict all-target/all-feature Clippy, and
all-feature tests pass (2,084 passed, 11 ignored), including 381 content tests,
921 core tests, 651 TUI tests, and all 108 terminal transcripts. Strict Academy
and W&W validation report zero warnings or errors; Academy doctor reports
`ok`. Guide 23 and the workspace-wide module review remain open.

## Guide 23 economy module split — 2026-12-31

Moved `Money` and `PriceModifiers` into `economy/money.rs`, and shop product,
quote, receipt, opening-hour, and atomic transaction logic into
`economy/shop.rs`. The `economy.rs` facade retains the existing public API,
shared `EconomyError`, and grouped tests. Price arithmetic, stock behavior,
serialization, and saves are unchanged.

Eight focused economy tests and the full all-feature suite pass (2,084 passed,
11 ignored, including all 108 terminal transcripts). Formatting, locked
workspace check, strict Clippy, strict Academy and W&W validation, and Academy
doctor pass. Guide 23 and the workspace-wide production-module review remain
open.

## Guide 23 Heroic Inspiration module split — 2026-12-31

Moved cipher, exam, and investigation preview, planning, and replay handlers
into named `heroic_inspiration/` children. The parent keeps shared eligibility,
resource lookup, reroll behavior, scene-choice handling, and the same engine
entrypoints. Event order and replay validation are unchanged.

The full all-feature suite passes (2,084 passed, 11 ignored, including all 108
terminal transcripts). Formatting, locked workspace check, strict all-target/
all-feature Clippy, strict Academy and W&W validation, and Academy doctor pass.
Guide 23 and the workspace-wide module review remain open.

## Guide 23 scene check modules — 2026-12-31

Moved check modifier logic, final exam handling, and authored check resolution
into `scene_checks/{modifiers,exams,resolution}.rs`. The parent preserves the
engine-facing function paths. No check rules, event ordering, or serialized
data changed.

The full all-feature suite passes (2,084 passed, 11 ignored, including all 108
terminal transcripts). Formatting, locked workspace check, strict all-target/
all-feature Clippy, strict Academy and W&W validation, and Academy doctor pass.
Guide 23 and the workspace-wide production-module review remain open.
