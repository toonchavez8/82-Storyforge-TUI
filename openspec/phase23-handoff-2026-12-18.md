# Phase 23 continuation handoff — 2026-12-18

## Maintainability follow-up — 2026-12-31

`ItemCommand` and `ItemEvent` now live in the documented
`storyforge-core/src/item_command/protocol.rs` module. The handler facade
retains its existing public paths and grouped tests; serialized shapes,
runtime behavior, and save schema are unchanged. Twelve focused tests pass,
including event serialization round trip. Formatting, locked workspace check,
strict Clippy, the all-feature workspace suite, strict Academy and W&W
validation, and Academy doctor all pass. The broader production-file audit
remains active in `maintainability-modularization.md`.

## Maintainability continuation — 2026-12-31

The deterministic headless victory, escape, and defeat routes now live in
`crates/storyforge-tui/src/headless.rs`; the CLI root keeps command parsing and
dispatch. The shared fixture character remains available at its prior crate
path for simulation and TUI tests. Existing checkpoint/resume tests and all
three CLI routes pass. Formatting, locked workspace check, strict Clippy, the
full all-feature workspace suite, strict Academy/W&W validation, and Academy
doctor pass. No game rules, save schema, or content packs changed. The
workspace-wide production-file audit remains active in
`openspec/maintainability-modularization.md`.

Optional campaign catalog readers also moved from `loader.rs` into
`storyforge-content/src/loader/catalogs.rs`. Existing file defaults, parse
errors, load order, fingerprint inputs, and public loader APIs stay stable.
All 2,076 workspace tests passed with 10 ignored, the Academy and W&W strict
validations are clean, and Academy doctor reports `ok`.

Legacy character conversion now has its own
`storyforge-core/src/character_model/migration.rs` module. It retains the
existing public methods, lossless legacy IDs, and migration tests without
changing save data or schema. Sixteen focused character-model tests and the
full 2,076-test all-feature workspace suite pass (11 ignored, including all
108 terminal transcripts). Strict checks pass; Academy and W&W validate cleanly
and Academy doctor reports `ok`.

Crafting commands, replay events, and typed errors now live under
`storyforge-core/src/crafting/protocol.rs`, while the root keeps recipe
resolution and atomic inventory application. Core exports and serialized event
shapes are unchanged. The focused crafting tests and full all-feature
workspace suite pass (2,076 passed, 11 ignored; all 108 transcript tests pass).
Strict validation and Academy doctor pass.

Relationship runtime construction and command transitions now live in
`storyforge-core/src/relationship/runtime.rs`; saved state and command/event
types keep their existing paths. Nine focused relationship tests and the full
all-feature suite pass (2,076 passed, 11 ignored, including all 108 terminal
transcripts). Strict checks, Academy/W&W validation, and Academy doctor pass.

## Continuation update — 2026-12-28

The pause described in this historical handoff has been superseded: the user
resumed the long-term continuation. The current dependency order and goal are
tracked in the [guide continuation](guide-continuation-00-28.md). The active
workspace is `C:\Users\toonc\Dev\82-Storyforge-TUI`, branch
`dev-miguel-system`; repository locations and versions below describe the
earlier handoff state.

## Continuation update — 2026-12-29

Phase 6 / Guide 13 remains active. Shield now reacts to an attack hit or to a
Magic Missile directly targeting the player in the D&D 2014 and 2024 SRD
profiles. The typed trigger names the incoming spell, and Shield's condition
blocks damage from that spell only. Core resolves the defensive cast before
the incoming spell and validates the same damage immunity during replay.

Standalone and embedded SRD rulesets are 2014 `.41` and 2024 `.48`; the Wizard
campaigns are `.1.2` and `.1.14`. Exact `.40` / `.43` predecessor saves are
covered, schema 11 remains current, and older fingerprint mappings are
retained. A disposable terminal fixture is prepared by
`scripts/prepare-2014-shield-magic-missile-playtest.ps1`. Its transcript
playthrough selected Shield, recorded 8 Magic Missile damage as immune, kept
HP at 6, spent a level-one slot, and resumed in round two. Formatting, the
locked workspace check, strict Clippy, and the full all-features workspace
suite pass; the Windows accessibility snapshot also passes. Strict validation
of both Wizard campaigns and both SRD rulesets reports zero diagnostics, and
both current Wizard doctors report `ok`. Detailed results are in the
continuation guide and review ledger.

The December 23 GitHub Actions accessibility snapshot failure is also
accounted for: the snapshot reader normalizes CRLF to LF, and the focused
Windows snapshot regression passes. This does not complete the wider Phase 6
or Guide 13 work; continue the dependency order in the active guide goal.

### Phase 5.3 movement Foresight — 2026-12-31

Additional opponents now offer Foresight before movement-triggered condition
saves. A pending choice retains the active-condition cursor, movement trigger,
save modifier, DC, mode, penalty snapshot, and the already-applied movement.
Stored and ordinary rolls resolve through the same movement-save event. Failure
applies the authored condition and damage, later movement-trigger saves
continue, and the attack/action phase resumes without moving the opponent a
second time. A movement-completion event clears the replay cursor.

The scheduled condition-save timing field keeps its original serialized enum
shape. The new trigger snapshot and movement cursor use serde defaults, so
existing saves remain readable; save schema 13 and content packs are unchanged.
The core suite covers both choices, failure effects, two movement triggers,
replay, save/reload, and legacy prompt deserialization. The 80x24 TUI regression
uses the authored W&W Locomotor Mortis condition and checks the rendered prompt,
resume, and one movement event. The interactive fixture opened on the saved
prompt; after `j`, then `1`, the stored 20 passed and the duel advanced to round
2. Its saved timeline contained one opponent move and a movement-effects
completion event. Review of added-opponent responses found no other active d20
roll outside basic attacks and the covered condition saves; damage dice and
passive checks stay on their existing paths.

Formatting, locked workspace check, strict Clippy, and the all-feature workspace
suite pass. Strict Academy, standalone W&W, local D&D 2014/2024 rulesets, and
both Wizard campaign validation report zero diagnostics; Academy doctor reports
`ok`. Only local W&W rules were used for this slice; the user will provide D&D
2014/2024 sourcebooks later.

### Phase 5.2 Acid Arrow update — 2026-12-29

Acid Arrow is now available in the standalone and embedded SRD 2014/2024
Wizard catalogs. A hit deals 4d4 acid damage immediately and 2d4 at the end
of the target's next turn. A miss rolls the full initial 4d4 and halves the
total, rounding down; it does not apply delayed damage. Every slot above 2nd
adds 1d4 to each damage timing. Same-type upcast dice are grouped into one
roll so resistance and miss halving apply once to the complete damage pool.

Ranged attack effects now hold typed miss effects, half-damage behavior, and
miss-branch upcast steps. The serialized miss snapshot is checked against the
authored effect during replay; invalid non-damage miss effects are rejected.
New fields default when old effects or event snapshots are loaded. Exact
predecessor fingerprints are registered for standalone 2014 `.41` to `.42`,
standalone 2024 `.48` to `.49`, embedded Wizard rulesets 2014 `.41` to `.42`
and 2024 `.44` to `.45`, and Wizard campaigns `.1.2` to `.1.3` and `.1.14` to
`.1.15`. Prior history remains available, and save schema 11 is unchanged.
Current ruleset fingerprints are 2014 standalone/embedded
`6471396b11427f9ace60aa7932d81dd71837f772303519d7228c3ab70bf5ef97` and
2024 standalone `922b0bf89555ebe305359c71afa91b4c96e230a50b38504e21bd7c3eb3c812e3`
/ embedded `92bf05826f8f898a7b0705b398068d7dd405fd47e4db778fe8d0981aaa793205`.
Wizard campaign fingerprints are 2014
`8d475e7f98f43f644128afe43bfdd83924c903638060b152859cf95d009491f6` and 2024
`43b81d36e85d8fdd1db4126237fda2ac1629b4058d4727379ab160657a0d29f8`.

Seven focused core tests cover hit, miss, odd-total rounding, upcasting, delayed
damage, replay tampering, invalid definitions, and backward-compatible
defaults. TUI migration tests cover both campaign editions. Both strict SRD
ruleset checks, both strict Wizard campaign checks, and both Wizard doctor
checks pass. The disposable playtest script and campaign README routes play
the spell in each edition through delayed damage and save/resume in round two.
Formatting, locked workspace check, strict Clippy, and the all-feature
workspace suite pass, including the Windows accessibility snapshot and all
107 terminal transcript playthroughs. Strict validation of both standalone
SRD rulesets and both Wizard campaigns reports zero diagnostics; both Wizard
doctors report `ok`.

Phase 5.2 remains active. The 2024 SRD ruleset is `0.1.40` and its Wizard
campaign is `0.1.9`. Graze, Sap, Slow, and Vex now resolve with replay checks.
Vex grants Advantage on the player's next attack after a selected, equipped
Vex weapon deals positive damage to a living opponent. Its condition is
consumed by the next attack, including a miss, and the TUI regression verifies
the condition through save and resume. Exact `.1.39` / `.1.8` saves migrate;
save schema 11 does not change. Four properties remain open: Cleave, Nick,
Push, and Topple; Fighter entry remains gated.

Formatting, locked workspace check, strict Clippy, and the full all-features
workspace suite pass. Strict 2014 and 2024 SRD and W&W ruleset validation,
strict Academy and 2024 Wizard campaign validation, and both campaign doctors
pass. The CI accessibility snapshot failure shown in the December 23 run was
fixed in `bccf72b`; the focused Windows snapshot test passed again in this
checkout. The run also caught a hard-coded predecessor count, now
updated from 39 to 40 and covered by the focused XP-upgrade regression.

### Phase 5.2 spell-target progress — 2026-12-28

The spellbook's Tab control now cycles through the player, primary opponent,
and additional opponents that the selected spell can legally target. Added
opponents remain keyed by stable `OpponentId`; core validation uses each
opponent's authored target facts and saved combat state. A focused TUI test
casts Rennervate at an added opponent, leaves the primary opponent's condition
alone, and verifies the result after save and resume. No content version or
save schema changed.

`cargo check --workspace --locked`, strict Clippy, the full workspace test
suite, and the focused
`spellbook_cycles_to_and_casts_at_a_stable_additional_opponent` test pass.
Strict Academy and W&W validation and Academy `doctor` also pass. Direct
weapon and unarmed targeting, the live multi-opponent campaign fixture, exact
content fingerprint migration, and a manual terminal playthrough remain open.
Fighter and Cleave stay gated until those Phase 5.2 items are finished.

## Phase 5.2 direct-strike progress — 2026-12-28

Tab now cycles the Story action target for direct unarmed strikes and supported
weapon strikes. Core validates stable identity, living state, reach, cover,
target Armor Class, typed defenses, and HP, then records and replays the target
through combat damage. Focused tests verify an unarmed hit through the TUI and
a weapon hit through core replay; both confirm the primary opponent is
untouched, and both retain the additional opponent's HP through RON
save/resume. Strict Clippy and the full workspace suite pass (821 core, 342
content, 578 TUI, and 107 transcript tests; one TUI test ignored). Strict
Academy and W&W validation pass, and Academy `doctor` reports `ok`.

Weapon mastery event snapshots still identify the primary opponent, so active
mastery weapons cannot select added opponents yet. The live multi-opponent
content fixture, exact fingerprint migration, manual terminal playthrough, and
stable-ID mastery event work remain open. Fighter and Cleave stay gated.
No content version or save schema changed.

## Phase 5.2 stable-ID weapon mastery targets — 2026-12-28

Sap, Slow, Vex, Topple, and Push now retain the selected additional opponent's
stable ID in their effect snapshots and replay. Replay ties each consequence
to the same successful strike and living target. Vex Advantage stays scoped to
the opponent hit, and its target is saved with backward-compatible defaults
for older saves and event snapshots. The focused 25-test weapon-mastery suite,
locked workspace check, strict all-target/all-feature Clippy, and all-features
workspace suite pass. Strict Academy and W&W validation and Academy `doctor`
also pass; the CI accessibility snapshot passes on this checkout.

This does not close the playable multi-opponent slice. The public content
fixture, its exact campaign-fingerprint migration, and a manual terminal
playthrough remain open. Cleave still needs its extra-attack model, and 2024
Fighter remains gated on the fixture and terminal review.

## Goal and stopping point

The original handoff recorded a pause. The user has since resumed and updated
the active goal: continue the required guide work in dependency order, keep
each slice testable and playable in the terminal, maintain the OpenSpec and
guide ledgers, use Conventional Commits with descriptive bodies, and split
large production files by responsibility with useful developer comments.
Advance toward Phase 23 / Guide 23 and version `1.23.1`; npm/npx packaging
remains out of scope. Phase 23 is not complete.

## Repositories

- Rust project: `C:\Users\toonc\Dev\82-Storyforge-TUI`, branch
  `dev-miguel-system`.
- Guide vault: `C:\Users\toonc\Documents\Obsidian-Dnd\Wizarding World\Storyforge-TUI-Docs`,
  branch `main`.
- The guide vault is a separate Git repository under the Obsidian vault.
  Personal `.obsidian` workspace/appearance changes were present and are not
  part of this handoff's intended commit.

## Current phase and versions

Phase 6 / Guide 13 remains active. The current goal is to continue through the
required earlier implementation work and documentation review until Guide 23
is complete, with project version `1.23.1` as the target. Current content is
Academy `0.1.141`, embedded W&W `1.4-storyforge.153`, standalone W&W
`1.4-storyforge.147`, and D&D 2014/2024 SRD `0.1.4`. Save schema 11 remains
current. Do not start Guide 21's npm/npx packaging.

## Work completed and verified

- Character creation is pack-configured for W&W. Wand selection precedes the
  class-appropriate cantrip/spell block, and Review follows that block. A live
  80x24 creation run verified a Technique / Healing / Natural Remedies /
  Potioneer character, the Wand-to-spells order, and the configured sheet
  opened with `c`.
- The W&W Potioneer background matches PDF page 34's skill proficiencies,
  potioneer's-kit Tool proficiency, kit, notebook, and feature name
  `Regular Customer`. Academy `.152` to `.153` save migration backfills the
  kit and proficiency only for saved Potioneer characters; standalone W&W
  `.146` to `.147` is patch-compatible.
- Deterministic recipes can omit a check. Core enforces known-recipe,
  character, location/tool, and ingredient requirements; zero-minute recipes
  are instant, and replay validates the completion without RNG use.
- The W&W Appendix A potion-quality matrix (PDF page 89) is implemented for
  recipes that declare an `IngredientQualityProfile`. The crafting UI accepts
  an HM-assessed Poor/Normal/Superior grade; ruleset-configured skill and tool
  proficiencies determine Flawed/Standard/Exceptional output; the completion
  event records the grade for replay validation. No W&W recipe currently uses
  this profile. Inventory grade storage, harvesting, and mixed-grade handling
  remain open.
- Star Grass Salve remains known from Natural Remedies but has no brew formula:
  the book gives no ingredient list. PDF page 91's star-grass formula is for
  Wound-Cleaning Potion and must not be reused for the salve.
- Ne Ustio is in the W&W source on PDF page 81. Its supported rules include
  typed fire immunity, higher-slot duration scaling, dragon-fire immunity at
  slots 8–9, and no concentration at slots 8–9. The duel currently has no
  Fiendfyre or dragon-fire damage source. The name came from the W&W PDF, not
  from an invented spell.
- Latest workspace verification before these documentation-only handoff edits:
  966 tests passed (177 content, 405 core, 2 character math, 5 creation flow,
  and 377 TUI); formatting, locked check, strict Clippy, doc tests, strict
  Academy/W&W/D&D 2014/D&D 2024 validation, and Academy doctor passed. Doctor
  fingerprints: ruleset
  `308d9457a93f36fb7ef7b1f42b92d0fa66b306e2416b8162692d6b1804b0076f`,
  campaign
  `ccd527d953bcdcdf0b79351e18c6b319a34c1ca0f795a74dede06401b4485e96`.
- The readable W&W source is
  `C:\repos\toonchavez8\Obsidian-Dnd\Wizarding World\World\Wizarding World\Wands & Wizards - Harry Potter 5e - readable.md`;
  the original DMBinder PDF is alongside it. Relevant source pages reviewed
  this turn: 34, 42, 81, 89, and 91.
- Local Rust skills are installed in `.agents/skills`: `rust-best-practices`
  and `ratatui-tui`. `human-writing` was also used for substantial guide edits.
- The latest documentation inventory audit recorded 38 Markdown files and 32
  Guide chapters, 388 local links and 22 external links, zero broken local
  targets, and balanced fences in all 32 Guide chapters. Guide 23 records the
  five-pass matrix review.

## Open work at handoff

1. Phase 6 / Guide 13 still has broad spell, combat, actor, area, and manual
   playtest gaps. Use `openspec/tasklists/phase-06.md` as the authoritative
   active list.
2. PDF page 34 says Regular Customer grants access to unusual apothecary stock
   and a choice of one common and one uncommon potion recipe. The Potioneer
   grants are implemented; the recipe-choice UI and shop access are not. The
   PDF lists common/uncommon potion classifications on page 42 and recipe
   formulas beginning on page 91. The creation engine already records
   `LearnRecipe` effects from selected options as replayable events. Before
   resuming, implement the two recipe choices as background-gated creation
   steps using source-listed recipes. Keep unspecified shop inventory and
   pricing campaign-authored; do not invent prices or stock.
3. No W&W campaign recipe currently exercises the quality profile. Add only
   formulas and effects explicitly supported by the source; keep Star Grass
   Salve open unless its ingredient list is found.
4. Continue updating `openspec/tasklists/phase-06.md`,
   `openspec/storyforge-phases-0-13.md`, `openspec/review-ledger.md`, Guide 13,
   Guide 23, and the vault review ledger as each slice is verified.
5. Do not use npm/npx or mark Phase 23 complete until its guide review passes
   and all required earlier work is resolved.

## OpenSpec references

- [Phase 6 tasklist](tasklists/phase-06.md)
- [Phase 5.3 tasklist](tasklists/phase-05.3.md)
- [Phase and version tracker](storyforge-phases-0-13.md)
- [Review ledger](review-ledger.md)
- Guide 23 is at
  `C:\repos\toonchavez8\Obsidian-Dnd\Wizarding World\Storyforge-TUI-Docs\Guide\23-documentation-review-loop.md`.

## Resume update — 2026-12-28

The account-move pause above is historical. The user resumed the guide-driven
goal. The current workspace is `C:\Users\toonc\Dev\82-Storyforge-TUI`, on
`dev-miguel-system`, at commit `17c71f8`. The worktree was clean when this
checkpoint was written. The guide vault is at
`C:\Users\toonc\Documents\Obsidian-Dnd\Wizarding World\Storyforge-TUI-Docs`.

Current content versions are Academy `0.1.225`, embedded W&W
`1.4-storyforge.241`, standalone W&W `1.4-storyforge.226`, D&D 2014 SRD
`0.1.38`, D&D 2024 SRD `0.1.35`, and the 2024 Wizard campaign `0.1.4`.
Save schema 11 remains current.

Since the handoff date, Phase 5.2 added the four 2024 Fighting Style feats,
two-handed versatile-weapon attacks, critical-die handling, strict replay
checks, and exact predecessor-save compatibility. The latest workspace run
passed 1,793 tests with 3 ignored; formatting, locked check, and strict Clippy
also passed. Academy and 2024 Wizard doctors passed. Strict Academy, W&W, 2024
ruleset, and 2024 Wizard campaign validation passed. The 107 terminal
transcript playthroughs passed. The accessibility snapshot line-ending failure
was fixed and pushed in `3d9f8cf`.

The older handoff's Potioneer recipe-picker recommendation is complete: source
listed common and uncommon choices, deferred choices for existing Potioneers,
Academy special stock, and the Murtlap Essence quality-profile route are now
tracked as completed in the Phase 5.3 and Phase 6 tasklists. Do not repeat these
slices.

## Active continuation order

1. Continue Phase 5.2/5.3 from `tasklists/phase-05.2.md` and
   `tasklists/phase-05.3.md`. The standalone 2024 SRD now has a separate
   level-one Fighter creation route for the modeled choices. Remaining SRD
   styles, weapon masteries, class features, edition adapters, source-defined
   feats, school progression, and spell data stay open; do not call the broader
   class profile complete from this route.
2. Continue Phase 6 / Guide 13 from `tasklists/phase-06.md`. Its latest dated
   slice is Beautification Potion. Keep unsupported source details explicit;
   do not infer ingredients, targets, or effects that the source omits.
3. Review Guides 14–20 and the Guide 22–23 gates in dependency order using
   `guide-continuation-00-28.md`, their phase tasklists, and the five-pass
   review procedure. Guide 21 npm/npx packaging remains out of scope.
4. The Guide 24–28 tasklist records completed implementation slices, but the
   final continuation audit must still verify its release evidence after the
   earlier active work is closed.

Keep Conventional Commit subjects and descriptive bodies per coherent OpenSpec
slice. Stage only attributable changes, preserve vault work, and keep large
production files split by responsibility with useful comments and module
documentation. Every delivered slice needs deterministic tests, strict content
validation, applicable migration/resume checks, and a documented terminal
route.

## Phase 5.2 continuation update — 2026-12-29

Topple now resolves for a selected 2024 weapon mastery. On hit, the target
makes a Constitution save at DC 8 + the attack ability modifier + proficiency
bonus. A failed save applies the typed Prone condition, which updates follow-up
attack modes and the opponent response. Core replay tests cover the save DC,
the failed condition, same-action Advantage, enemy Disadvantage, unselected
weapons, and zero damage from immunity. The TUI regression saves and resumes a
duel with Prone intact. The isolated maul fixture passes strict validation and
doctor; manual controls are in the generic character playtest guide.

The 2024 ruleset is `0.1.41`, the Wizard campaign is `0.1.10`, and exact
`0.1.40` / `0.1.9` saves are registered without changing schema 11. The current
fingerprints are `5e79a5d26304bf26aa9ee7628b7f442d34a9d96d5556799b83c0cf97d8292301`
and `c4d68cf68e27a65b97be281dfb1098390187166f662148240121c1563e1007f1`.
The accessibility snapshot issue shown in the pasted CI log was already fixed
in `3d9f8cf` and its focused test passes. Cleave, Nick, and Push remain open;
the 2024 Fighter gate stays closed. Formatting, locked check, strict Clippy,
the full all-features workspace suite, strict ruleset and campaign validation,
and both campaign doctors pass. The suite's predecessor-count regression now
expects 41 exact 2024 releases. Continue the guide-driven plan above after
this slice is committed.

## Phase 5.2 continuation update — 2026-12-29

Push now resolves for a selected 2024 Greatclub mastery. A hit moves a known
Large-or-smaller opponent 10 feet away, including a hit whose damage is zero.
Unknown-size and Huge-or-larger opponents do not move. The replay validator
checks the selected and equipped weapon, attack slot, hit, target size, and
exact distance change. The combat projection carries the new distance into
follow-up reach checks and the opponent response.

The 2024 SRD is `0.1.42` and the Wizard campaign is `0.1.11`. Exact `.41` /
`.10` saves migrate with schema 11 unchanged. Current fingerprints are
`013d8536a716c914b0b94a47deb6f1272c3a5913b7394df2424fef9abd517ea3` and
`b3fc04f5366f481d8d0c2abd5894c5383b4fbb78b8255b25e2151abf113a1cdd`.
Core and content tests cover eligibility, zero damage, replay, and catalog
validation. The TUI regression saves and resumes at the pushed distance. The
isolated Greatclub pack passes strict validation and doctor; manual terminal
steps are in the generic character playtest guide.

Formatting, locked workspace check, strict Clippy, and the full all-features
workspace suite pass. The suite includes the 107 terminal transcript
playthroughs and the accessibility snapshot regression. Strict 2014 and 2024
SRD/W&W ruleset validation, strict Academy and Wizard campaign validation, and
both campaign doctors pass. Cleave and Nick remain open, so 2024 Fighter entry
stays gated. Continue Phase 5.2 with those properties before advancing to the
next dependency-gated guide work.

## Phase 5.2 continuation update — 2026-12-28

Nick now resolves for the selected, equipped Light offhand Sickle in the
standalone and Wizard catalogs. Its extra attack is part of the Attack action
and does not consume a Bonus Action. The action remains available after the
Bonus Action has already been spent. Replay preserves the existing offhand
attack marker and derives its action cost from the selected Nick weapon.

Ruleset `0.1.43` and campaign `0.1.12` accept exact `.42` / `.11` saves with
schema 11 unchanged. Current fingerprints are
`094c118ed4b7695a8b64673525cfad6eabdd29d342ad757051cd86d37dd7bbb4` and
`56493c3e4009ac860cf8e68e87a45d93548169567fd1af7b815604375fedcc55`. Core,
content, save migration, and terminal resume tests cover the rule. The
isolated playtest script passes strict validation and doctor. The rules source
is the [2024 SRD Nick mastery rule on page 90](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=90).
Cleave remains open because the duel currently models one opponent. Continue
the guide-ordered Phase 5.2/5.3 and Phase 6 work before proceeding to the later
guide releases.

Formatting, locked workspace check, strict Clippy, and all-features tests pass.
The suite includes 572 passing unit tests, 107 passing transcript playthroughs,
and the accessibility snapshot test. Strict 2014/2024 SRD and W&W ruleset
validation, strict Academy/Wizard campaign validation, and both doctors pass.

## 2014 Two-Weapon Fighting prompt follow-up — 2026-12-28

The 2014 offhand bonus attack now appears after the main Light-weapon Attack
resolves. The choice survives save/resume; taking it spends the Bonus Action,
while ending the turn declines it. A regression exposed that the core pending
choice gate rejected keyboard selection commands, causing the stale End Turn
choice to be confirmed. Choice navigation now passes through both pending
combat choice gates while unrelated actions remain rejected. Core replay and
TUI save/resume tests cover the flow, including old snapshots defaulting to no
pending prompt. The isolated 2014 Wizard duel passes strict content validation
and doctor. Save schema 11 remains current. Thrown weapon choices and recovery
after a throw remain open.

Formatting, locked workspace check, strict Clippy, and the all-features
workspace tests pass, including 107 terminal transcript playthroughs. Strict
Academy campaign and W&W ruleset validation and the Academy doctor pass. The
playtest commands and both terminal choices are recorded in the generic
character guide.

## Phase 6 Veela Charm live Academy review - 2026-12-28

The isolated Academy `.225` / W&W `.241` terminal run now covers the previously
open eligible-target check. A visible, attracted hostile Humanoid at 30 feet
rolled Wisdom with Advantage: 18 kept, 6 discarded, modifier -20, total -2
against DC 10. The synthetic modifier is only in the disposable fixture. The
failed save spent the use and applied Veela Charmed for 600 rounds. The opponent
moved to 5 feet without attacking; after the round advanced, quit and resume
restored the condition at 599 rounds with Charm unavailable. Schema 11 remains
current. The script, commands, and manual observations are in
`openspec/guide-05f-generic-character-playtest.md`.

The focused hostile-save/replay core test passes, and the isolated campaign
passes strict validation and doctor. Social follow-up and the non-duel one-hour
timer remain unsupported by the current duel model. Continue the open Phase
5.3 and Phase 6 / Guide 13 work before moving to the later guide releases.

## Phase 5.2 thrown weapons — 2026-12-29

The 2014 SRD and Wizard campaign now include Javelin (30/120 feet) and Handaxe
(20/60 feet) thrown profiles. The duel offers a throw when an eligible weapon
is equipped and in range, applies normal/long range modes, and drops the exact
item instance on either outcome. Pickup is offered within five feet and
preserves that instance through replay and save/resume. Quest-protected and
attuned items are rejected. The 2014 ruleset is `.39`; exact `.38` saves are
registered for migration with save schema 11 unchanged.

Core tests cover throw range, event replay, and exact-instance recovery;
content tests cover both profiles and invalid ranges; the TUI test covers the
visible action, recovery, and two save/resume boundaries. The isolated terminal
route is `scripts/prepare-2014-thrown-weapon-playtest.ps1` and is documented in
the generic character playtest guide. Strict ruleset and campaign validation
report no warnings or errors; doctor reports `ok`. In transcript play, the
Javelin hit at 30 feet, the opponent closed to 5 feet and missed, pickup
restored the exact instance, and quit/resume retained it in inventory with no
weapon equipped. Exact `.38` migration passes. Continue Phase 5.2/5.3 and Phase
6 work in guide order. Formatting, locked workspace check, strict Clippy,
all-features workspace tests, strict validation of both SRD editions, Wands &
Wizards, Academy, and all three campaign doctors pass. The suite includes 107
transcript playthroughs and the accessibility snapshot regression.

## Phase 5.2 multi-opponent Cleave design — 2026-12-29

The official 2024 SRD 5.2.1 page 90 confirms that Cleave allows one extra
melee attack per turn after a hit, against a different creature within 5 feet
of the first target and within the weapon's reach. The extra hit omits a
positive ability modifier from damage but keeps a negative one. The player
currently attacks only the primary opponent, so 2024 Fighter remains gated.

OpenSpec defines a defaulted stable-ID opponent roster while retaining the
legacy primary-opponent fields for old saves and content. Roster setup, saved
HP/life state, stable battlefield positions, target-specific attack/damage
event identity, and replayable HP changes are now in place. Older attack logs
infer their target from the attacker. Movement identity, independent response
turns in authored order, live fixture fingerprint migration, and terminal
target selection remain open. Cleave stays gated, as does 2024 Fighter.

## Phase 5.2 stable-ID attack and damage replay — 2026-12-29

`CombatAttackResolved` now records an optional explicit target. New player and
opponent attack events write their target; older events omit the field and
resolve through attacker-based inference (player attacks target the primary
opponent, opponent attacks target the player). Weapon and unarmed damage replay
checks that a recorded attack target matches its damage target.

`CombatTarget::AdditionalOpponent(id)` now flows through HP lookup, damage
replay, life-state updates, authored save modifiers, armor class, creature
kind, battlefield cover, and area position checks. Unsupported exhaustion
state remains rejected for added opponents. The new replay test damages one
stable ID, downs it, and confirms the primary opponent is unchanged. RON
coverage confirms old attack events retain their legacy meaning and explicit
IDs round-trip.

Formatting, locked workspace check, strict all-target/all-feature Clippy, and
all-features workspace tests pass: 810 core, 342 content, 575 TUI, and 107
terminal transcript tests, plus the release audit. The accessibility snapshot
regression passes. All three bundled rulesets and eleven campaigns pass strict
validation; Academy and both Wizard doctors report `ok`. Remaining Phase 5.2
work: ordered opponent response turns, a content fixture and fingerprint
migration, then a playable terminal target picker and Cleave test.

## Phase 5.2 additional-opponent state foundation — 2026-12-28

Added a defaulted additional-opponent roster while preserving the legacy
primary-opponent fields. Each record has an authored nonzero `u16` ID, name,
HP/AC/basic attack, movement speed, attack range, signed initial position,
target facts, and saving throw modifiers. The authored vector is the response
order. Content validation rejects duplicate or zero IDs, invalid profiles,
missing primary target facts, inconsistent positions, and unknown saving-throw
abilities.

`CombatState` now initializes per-opponent HP and life state and saves their
positions as `BattlefieldActor::AdditionalOpponent(id)`. Legacy saves decode
with an empty roster, and a new two-opponent state round-trips through RON.
Focused core roster tests and the content duplicate-ID test pass. Stable-ID
attack, damage, and movement replay are now recorded in later handoff entries.
Individual target selection, authored-order response turns, a live content
fingerprint migration, and terminal playtest remain open. Do not enable 2024
Fighter until those paths are complete.

Verification for this slice: `cargo fmt --all`, locked workspace check, strict
all-target/all-feature Clippy, and the all-features workspace tests pass. The
suite includes 575 TUI tests, the accessibility snapshot regression, and 107
transcript playthroughs. Strict 2014/2024 SRD and Wands & Wizards ruleset
validation, strict validation for every bundled campaign, and the Academy plus
2014/2024 Wizard doctors all pass without warnings or errors.

## Phase 5.2 stable-ID opponent movement replay - 2026-12-28

Added `CombatOpponentMoved`, which stores an added opponent's stable ID and
absolute before/after position. Replay accepts only a known, conscious opponent
whose prior battlefield position matches and whose movement stays within its
authored Speed. It updates the saved position and target distance. Existing
player and primary-opponent movement now refreshes added opponents' distances
too. The focused core tests cover nonnumeric roster order, RON round-trip,
unknown IDs, stale snapshots, over-speed and defeated-opponent rejection, and
legacy movement distance refresh. A moved `GameState` and its event log also
round-trip through RON with the updated position intact.

The focused four-test core set and locked workspace check pass. The event model
is ready for the response loop, but there is still no terminal movement action
for added opponents. Continue with ordered response turns, then add the live
fixture and its exact fingerprint migration before building the terminal
target picker and Cleave path. Keep 2024 Fighter gated.

## Phase 5.2 authored-order opponent response turns - 2026-12-29

Living additional opponents now resolve after the legacy primary response in
the authored roster order. Each added opponent processes its own condition
turn start, movement toward authored attack reach, movement-triggered saves,
action restrictions, basic attack, and condition turn end. Basic attack and
damage events use the stable opponent ID. Downed opponents are skipped without
ending the duel. Full cover prevents the basic attack, and individual cover
sets the player's effective AC.

An attack that offers a player reaction saves the attack roll and stable
attacker ID in `PendingEnemyAttack`. Reaction resolution applies that attack
once and resumes at the next authored roster member. The optional ID defaults
to `None`, preserving old pending attack saves and the primary opponent flow.
The terminal reaction prompt uses the added opponent's content name and the
combat log names the stable ID.

Six focused core tests cover authored movement/attack order, replay equality,
rejection of damage from unknown or downed attackers, downed-opponent skipping,
stable reaction continuation, and pending attack RON round-trip plus
missing-field compatibility, including continuation while the primary
opponent is down. A focused TUI test checks the new attack line.
Manual playthrough still needs the isolated multi-opponent content fixture and
its exact fingerprint migration; player-facing targeting and Cleave remain
blocked on that fixture and target picker.

Verification passes: `cargo fmt --all -- --check`, `cargo check --workspace
--locked`, strict workspace Clippy, and `cargo test --workspace --all-features
--locked`. The run reports 820 core, 342 content, 576 TUI (one ignored), one
terminal lifecycle, and 107 transcript tests, plus the release audit. Strict
Academy and Wands & Wizards validation and the Academy doctor also pass. The
CI accessibility snapshot passes with its CRLF normalization.

## Phase 5.2 paired-echo fixture and exact migration — 2026-12-29

Campaign `srd-2024-wizard` is now version `0.1.13` and offers a paired-echo
practice choice. The primary Practice Echo begins at +30 feet; an additional
Practice Echo with stable ID 1 begins at -30 feet. Both have independent HP,
AC, attack, movement, and save profiles. The existing single-echo choice and
legacy encounter fields remain unchanged.

The exact `0.1.12` campaign fingerprint
`56493c3e4009ac860cf8e68e87a45d93548169567fd1af7b815604375fedcc55` now
migrates to campaign `0.1.13` only under the current 2024 SRD `0.1.43` ruleset
fingerprint. Unknown prior content is rejected. Save schema 11 remains current.
The published `.1.42` ruleset / `.1.11` campaign migration test now resolves to
the current campaign version.

`prepare-2024-multi-opponent-playtest.ps1` builds an isolated copy from the
memorize fixture with an equipped Greatclub and selected mastery. Strict pack
validation and doctor pass. A real TUI launch showed the pair choice; the
transcript playthrough started the encounter, recorded both signed positions,
resolved both authored-order responses, offered a reaction from stable ID 1,
and wrote a migrated save containing the extra opponent state. Reopening the
real TUI resumed the saved `Second Practice Echo hit (21 vs AC 10)` reaction
with Shield available. The paired encounter test and exact migration /
unknown-fingerprint test both pass.

Remaining Phase 5.2 work is the Cleave extra attack and its playtest. Keep 2024
Fighter entry gated until Cleave is modeled and verified. The paired fixture,
exact fingerprint migration, and response playthrough are complete.

## Phase 5.2 Cleave mastery completion — 2026-12-29

Cleave now offers one extra melee attack per turn after a qualifying hit with
the selected, equipped weapon. It targets a different living opponent within
5 feet of the original target, inside the same weapon's reach, and not behind
full cover. The extra attack keeps its source target, weapon, equipment slot,
and selected stable target through replay. Positive ability damage is omitted;
negative ability modifiers remain. The pending choice and used-round marker
default in older saves, so schema 11 remains current.

The isolated 2024 Wizard playtest uses a disposable copy of the paired-echo
fixture with Greatclub assigned Cleave and temporary 10-foot reach. Its
5-foot-grid positions put the second echo 5 feet from the first target. Strict
validation and doctor pass, and the transcript route hit the first echo,
offered Cleave, resumed the saved target choice, and resolved attack and damage
against `AdditionalOpponent(1)`. Bundled SRD Greatclub content remains Push with
its authored 5-foot reach.

The negative Strength modifier regression caught and fixed a refactor bug that
had mixed proficiency into the damage modifier. Verification now passes:
`cargo fmt --all -- --check`, locked workspace check, strict all-target and
all-feature Clippy, and `cargo test --workspace --all-features --locked` (829
core, 342 content, and 582 TUI tests; one TUI test is ignored; 107 transcript
tests and the release audit also pass). Strict Academy validation, all three
bundled ruleset validations, and Academy doctor pass with no diagnostics.
The GitHub Actions accessibility snapshot also passes on Windows after its
existing line-ending normalization. Cleave and the paired-echo playtest are
complete. The Fighter level-one creation route is now a separate delivered
slice; remaining class choices and broader profile coverage stay open.

## 2024 Fighter creation and equipment — 2026-12-29

The dedicated `campaigns/srd-2024-fighter` route selects Fighter skills,
currently modeled Fighting Styles and Weapon Masteries, and SRD equipment
packages A/B/C. Package currency is granted through the event log. Its
`CharacterAggregate.starting_money` field defaults to zero for older saves, so
schema 11 remains current. The optional creation-only category maximum lets
level-one creation select three Weapon Masteries while progression keeps its
six-choice maximum. The existing `srd-2024-wizard` pack remains Wizard-only.

Core tests cover creation grants, event round-trip/replay, overflow rejection,
and old-save defaults. Content tests cover package grants and validation of
creation bounds. The focused TUI regression passes. A transcript terminal run
completed the Fighter path with package A, recorded a 4-GP wallet event, wrote
the save, and resumed at the Observatory. Run the focused commands and manual
playtest listed in Guide 05f. The new path covers the supported level-one
subset; full SRD class coverage remains active work.

The standalone 2024 ruleset is `0.1.44`, with its exact `0.1.43`
fingerprint recorded as a predecessor. The Wizard campaign remains `0.1.13`
with embedded ruleset `0.1.43`; its exact campaign migration remains covered.
Workspace tests caught a missing predecessor campaign fingerprint during this
change; both migration paths now pass, as do locked workspace checks, strict
Clippy, all-features tests, strict campaign/ruleset validation, and Academy
doctor. Continue with the remaining source-defined Fighter choices and wider
SRD profile coverage rather than treating the playable subset as completion.

## 2024 Fighter package A mastery choices — 2026-12-29

The standalone SRD and embedded Fighter ruleset are now `0.1.45`. The creation
category exposes ten currently modeled weapon masteries, including Flail/Sap
and Javelin/Slow for package A. Both catalog copies are aligned. The content
test checks option-to-item references and confirms the weapon profile carries
the selected mastery; the terminal regression selects Greatsword, Flail, and
Javelin and continues with package A.

The exact standalone `.1.44` predecessor fingerprint
`ed805c99fee09e8a83aac15fc63c5e37268753da72161c2100e33b8bef73cf7c` is
registered for `.1.45`. The Wizard campaign remains at `.1.13`; its older
campaign fingerprint list now safely falls back when no published Wizard
release exists for a standalone ruleset version. Save schema 11 remains
current. Flail/Sap and Javelin/Slow are documented in the
[SRD 5.2.1 weapon table, page 90](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=90).

Run focused content, creation, and migration tests, then strict Fighter
campaign and standalone ruleset validation. Broader 2024 Fighter choices and
the wider SRD profile remain open.

## Phase 6 Draught of Peace restoration — 2026-12-29

Draught of Peace now records the exact charm and fear conditions it removes
and restores them when its one-hour suppressor expires. Remaining duration and
condition provenance are preserved. The suppression records persist through
serialization, save/resume, and event replay. Save schema 11 remains current;
legacy saves default the new suppression list to empty. Academy `.225` /
embedded W&W `.241` migrate to `.226` / `.242`, while standalone W&W `.226`
advances to `.227`.

The isolated terminal route brewed and used the Draught, waited one hour, saw
Frightened return with 60 minutes remaining, quit, and confirmed the same
condition after resuming. Focused core, content-validation, and exact migration
tests passed. Strict Academy and standalone W&W validation and Academy doctor
passed. Formatting, locked workspace check, strict Clippy, and the complete
all-features workspace test suite also pass.
Temporary indifference and its attack, spell-harm, and witnessed friend-harm
break triggers remain open; Phase 6 / Guide 13 and the broader continuation goal
remain active.

## Phase 6 Draught of Peace indifference — 2026-12-29

The Draught now applies its temporary indifference as a secondary timed
condition, separate from the one-hour saving ward and its pending restoration
of suppressed charm/fear conditions. Indifference ends on an incoming attack
(including a miss), positive spell damage to the drinker, or positive damage
to a modeled encounter ally (including spell damage). The replay event records
and validates its trigger and cause. Ending indifference leaves the base ward
active. Save schema 11 is unchanged because both conditions use the existing
serialized timed-condition state. Academy `.226` / embedded W&W `.242` migrate
to `.227` / `.243`; standalone W&W `.227` advances to `.228`.

Runtime limits: ally harm is tracked for authored encounter allies and
currently modeled damaging spell effects. General social attitudes, ally
visibility, and non-damaging harm are not represented. Focused tests cover the
trigger events, replay, content validation, and exact Academy predecessor
fingerprints. The isolated transcript playthrough entered the Rain Wraith
practice ring, observed an attack miss end indifference, confirmed the one-hour
ward remained, and resumed the same save with the ward intact. See the [Phase
6 tasklist](tasklists/phase-06.md) for the repeatable terminal steps and
workspace verification results.

## 2024 Fighter Tactical Mind — 2026-12-29

The standalone 2024 SRD and isolated Fighter ruleset advance to `0.1.46` with
the level-two Tactical Mind feature. A failed active check can receive a
replayable 1d10 bonus; Second Wind is charged only if the new total succeeds.
The terminal binds `T` and displays the option while the latest active check
has failed. Save schema 11 is unchanged, and the exact `.1.45` predecessor
fingerprint is registered and covered by a Fighter campaign migration test.

Core tests cover success and failure, replay, forged resource spending, and
rejection without RNG or resource mutation. Strict standalone/Fighter
validation and Fighter doctor report no errors. The isolated level-two
terminal route failed its DC 100 chart check at 18, added a Tactical Mind roll
of 5 for a new total of 23, and retained both Second Wind uses. After quitting
and reopening the same pack, the failed check and resource count resumed;
doctor reported `ok` with save schema 11. The repeatable route is in the
[Fighter campaign README](../campaigns/srd-2024-fighter/README.md). Phase
5.2/5.3 and Phase 6 remain active.

## 2024 Fighter Action Surge — 2026-12-29

Action Surge is implemented as a typed Fighter feature in standalone SRD and
isolated Fighter ruleset `.1.47`. It grants one use at levels 2–16, two at 17,
recovers on a Short or Long Rest, and can be used once per turn. The replayable
combat phase lets the first normal action resolve without an opponent response,
then allows one additional non-Magic action. End Turn can close either active
phase; the response proceeds once afterward. Older schema-11 saves default the
new fields, and exact `.1.46` saves migrate using their registered fingerprint.

Verification passed: formatting, `cargo check --workspace --locked`, strict
all-target/all-feature Clippy, and `cargo test --workspace --all-features
--locked`. The run includes the Windows accessibility snapshot, 589 TUI unit
tests, and 107 transcript playthroughs. Strict 2014/2024 SRD and Wands & Wizards
ruleset validation, strict Academy/Fighter campaign validation, and Academy and
Fighter doctor checks pass. The isolated Fighter route saved after its first
action, resumed the additional-action window, and ended the turn; the opponent
responded once and the encounter advanced to round 2. Reproduction steps and
focused test commands are in Guide 05f and the Fighter campaign README.

The broad Phase 5.2/5.3, Phase 6, and Guides 14–28 continuation remains active.

## Core engine modularization — 2026-12-29

The production engine facade was split by responsibility while the existing
event and replay paths stayed intact. Public `GameEngine` construction and
inspection methods now live in `engine/api.rs`; runtime command adapters and
campaign/shop gates live in `engine/command_dispatch.rs`; and shared borrowed
spell request/resolution contexts live in `engine/spell_contexts.rs`. Existing
public command exports are preserved. `engine.rs` now has 964 lines before its
grouped test module, which remains together with its shared fixtures.

Verification on the final layout passed formatting, locked workspace check,
strict all-target/all-feature Clippy, and all-feature workspace tests (1,924
passed, 3 existing ignored). Strict Academy, Wands & Wizards, D&D 2014, and
D&D 2024 validation reported no diagnostics; Academy doctor reported `ok`.
All 107 terminal transcript playthroughs passed. No save schema or content
version changed. Core rustdoc generated without warnings after seven stale
intra-doc links were corrected. The production-file audit continues with
other large modules.

## Creation protocol modularization — 2026-12-29

The serializable creation commands and events now live in
`storyforge-core/src/creation/protocol.rs`. The existing `creation` module
re-exports `CreationCommand` and `CreationEvent`, preserving their public paths
and serialized variant/field representation. Draft state, configured-choice
validation, event application, completion, and the engine facade remain in
their existing responsibilities. No runtime or save behavior changed.

Formatting, 16 focused creation tests, locked workspace check, strict Clippy,
and the full all-feature workspace suite (1,924 passed, 3 existing ignored)
passed. Strict Academy (20 scenes), Wands & Wizards (271 options), D&D 2014
(53 options), and D&D 2024 (122 options) checks reported no diagnostics;
Academy doctor reported `ok`. The wider maintainability audit and the
Phase 5.2/5.3, Phase 6, and Guides 14–28 work remain active.

Core rustdoc generated without warnings after correcting the two links that
moved with the event documentation.

The production roots `magic.rs` and `rules.rs` were also reviewed. Casting,
profiles, validation, scaling, replay, and rule definitions already live in
focused child modules; neither short facade benefits from another layer. The
review of child modules and other workspace production files remains open.

## Campaign progress modularization — 2026-12-29

Campaign definitions, saved progress, and replayable command/event models now
live in `storyforge-core/src/campaign_progress/models.rs`; validation and
runtime transitions live in `campaign_progress/rules.rs`. The root re-exports
the same public model paths and the existing crate-visible condition helper.
Field serialization, event ordering, and campaign/save schema remain unchanged.

The focused campaign tests passed (2/2), including RON save/resume and event
replay. Formatting, locked workspace check, strict Clippy, and the all-feature
workspace suite passed (1,924 passed, 3 existing ignored), including all 107
terminal transcripts. Strict Academy, Wands & Wizards, D&D 2014, and D&D 2024
validation reported no diagnostics; Academy doctor reported `ok`; core rustdoc
generated without warnings. The broad guide and maintainability goals remain
active.

## 2024 Wizard catalog capacity audit — 2026-12-29

At the time of the audit, the embedded 2024 Wizard pack contained 28 spell
entries: four cantrips and 24 leveled spells. Darkness and Longstrider later
raised that count to 30 entries, with 26 leveled spells. Wizard progression
still requires 40 known leveled spells at level 18 and 44 at level 20, so the
synthetic capstone fixtures do not demonstrate natural progression. Phase 5.2
requires learning six spells at level 1 and two per level through 20 from
source-backed, tier-eligible entries, followed by Spell Mastery and Signature
Spells, save, and resume checks. The catalog work remains open.

## 2024 Wizard Darkness — 2026-12-29

Darkness is now authored in the standalone 2024 SRD ruleset `0.1.50` and the
embedded Wizard ruleset `0.1.46`; the campaign is `0.1.16`. Catalog and content
fingerprints are standalone ruleset
`1c763acba356b1dee9efd8d3cabd32f8aab500da52c001dfe754d2c69db69ea6`, embedded
ruleset `23f4f6305d81974415f2ef34524dc9f2512113aec7da74df5aeb4d0e00fc2ced`,
and campaign `a3110eae5306088c5e50ec5105c34278271ac0582a44b8d65b3d84692dfb24c6`.
Exact previous fingerprints remain registered and save schema 11 is unchanged.

The spell creates a 15-foot heavy-obscurement area at a point within 60 feet
for up to 100 rounds under concentration. It is a Wizard grant and a level-two
Spell Mastery option. The isolated practice-duel playtest cast it, saved the
area and spent slot, then resumed the save. Object-mounted darkness, opaque
covering, and dispelling overlapping magical light remain open. The natural
level-20 spellbook-capacity gate also remains open; the updated Phase 5.2
tasklist and continuation guide record both boundaries.

## 2024 Wizard Longstrider — 2026-12-29

Longstrider is now authored in the standalone 2024 SRD `0.1.51` and embedded
Wizard ruleset `0.1.47`; the campaign is `0.1.17`. Its 600-round timed
condition adds 10 feet to movement speed. Wizard spell grants and the level-one
Spell Mastery category include it. Exact predecessor fingerprints are
registered: standalone ruleset `54197c555b3e70488844450a7d8e6e0955f609f8032507c5446329f45e3aa421`,
embedded ruleset `60c8b1a55e819390f8ea552da23015d9d9f383581db78ee19d11684064c0228f`,
and campaign `a9bfa5b91bd41b9887e6ab5625315179ea40b69532692863d238f946e1b9968e`.
Save schema 11 is unchanged. The model supports one creature per cast;
higher-slot extra targets remain unmodeled. The natural Wizard spellbook
progression gate remains open.

## 2024 Wizard Longstrider upcast targets — 2026-12-29

Longstrider's higher-slot target count now follows SRD 5.2.1: one additional
creature for each slot level above 1st. A cast uses one slot and applies the
condition to each distinct selected creature. The spellbook uses Tab to move
between legal targets and Space to add or remove the highlighted creature.
Core validates and replays the full target/effect sequence, including slot
spending. Additional-target support is limited to condition-only spells and
does not combine with free casts, Metamagic, or other slot adjustments.

The standalone 2024 SRD advances to `.1.52`, embedded Wizard ruleset to `.1.48`,
and Wizard campaign to `.1.18`. Exact predecessors `.1.51`, `.1.47`, and `.1.17`
remain migratable. Save schema 12 stores extra target IDs; schema-11 cast events
deserialize with no extra targets. Focused core and TUI tests cover duplicate
rejection, one-slot spending, both timed conditions, replay, schema migration,
and save/resume. The manual terminal route moved the Practice Echo from 30 feet
to 5, added Ada as the second target, spent one second-level slot, and resumed
with both 600-round conditions and the remaining slot count intact.

## 2024 Wizard Grease — 2026-12-29

Grease is now in the standalone and embedded 2024 catalogs, Wizard spell grants,
initial spellbook choices, and the level-one Spell Mastery category. A cast
records a point-centered Dexterity save, applies Prone on failure, and creates
one minute of difficult terrain. The rules and runtime now accept a
condition-only area save; existing shared-damage validation remains in place.
The duel does not model repeat saves on entry or at turn end.

Standalone 2024 SRD `.1.53` fingerprint is
`204a909d8c6fd5b4bc92a5488f208c9cc89ef17e8a751b4c6f647ff4281f9792`;
embedded Wizard ruleset `.1.49` fingerprint is
`92b00127adc226fd891d8938d0bea6ddbf850ae6d0d92caf441cd0cedb6036fc`; campaign
`.1.19` fingerprint is
`298578567ed9b3f4bf109eb86bb516e2f2e40ad3da2114ba120a58ef81144a54`. Exact
predecessor migration coverage is added and save schema 12 remains unchanged.
Focused content and TUI save/resume tests pass. The isolated terminal route is
documented in the Wizard README and has been played: the Practice Echo saved
against the initial Dexterity save, the first-level slot was spent, and the
area resumed in round 2 with nine rounds remaining. The natural spellbook
progression gate still needs 13 more leveled spells for level 18 and 17 for
level 20, with tier eligibility and capstone resume coverage. Formatting,
locked workspace check, strict Clippy, and all-feature workspace tests pass;
the accessibility snapshot and 107 terminal transcripts pass. Strict standalone
SRD and Wizard campaign validation report zero diagnostics, and Wizard doctor
reports `ok`.

## 2024 Wizard Freezing Sphere — 2026-12-29

Freezing Sphere is now in the standalone and embedded 2024 SRD catalogs and in
the Wizard spell grant. The typed effect resolves a point-centered 60-foot
radius explosion within 300 feet. A Constitution save applies 10d6 cold damage
with half damage on success; each slot above 6 adds 1d6. The model covers the
immediate explosion. It does not represent the optional held globe or frozen
water effects.

Standalone SRD `.1.54` fingerprint is
`7f23f47118730ef90a7d9b9af6201af50aeba66243ef07c12fe648759ed7046b`; embedded
Wizard ruleset `.1.50` fingerprint is
`381eb1952179efe1346cdbc5a89e3ec956419e7b176cecc32704c7abac1eef75`; campaign
`.1.20` fingerprint is
`2b12aa19d5c490e9a0917afa27af5b77be61082a689b37e8562285182de9521f`. Exact
`.1.53`, `.1.49`, and `.1.19` predecessor mappings remain covered; save schema
12 is unchanged.

Focused tests validate both catalogs, slot-six casting, the resolved save
application, resource spending, and save/resume. The isolated terminal route
cast at the Practice Echo from 30 feet, spent the sixth-level slot, then
resumed at the saved Shield reaction with the slot still spent. Strict content
validation reports zero diagnostics and Wizard doctor reports `ok`. The
natural progression gate now has 28 leveled Wizard spells: 12 more are needed
for level 18 and 16 for level 20. Level 12 requires 28 known spells and allows
spells through level 6, so the current pool can meet its count. Level 13
requires 30 spells and adds a level-7 slot; the catalog is two spells short at
that level and has no level-7 choice yet. Formatting, locked
workspace check, strict Clippy, and the all-feature workspace suite pass,
including the Windows accessibility snapshot and 107 terminal transcripts.

## 2024 Wizard progression correction — 2026-12-29

The earlier capacity note counted level-8 Sunburst and level-9 Meteor Swarm as
available at level 12. That was incorrect. The tier-aware pool had 26 choices
through level 6 before this slice. Chill Touch, Disintegrate, and Finger of
Death raised the level-7-eligible pool to only 28; Circle of Death and Sunbeam
complete the actual level-12/13 gate.

The standalone SRD is now `.1.55`, embedded Wizard ruleset `.1.51`, and Wizard
campaign `.1.21`. Current fingerprints are standalone ruleset
`5276293a6ba90c7afd59c891b920b7e4d43a3736bfabf8a6d3fa0c9dca7c79e9`, embedded
ruleset `d25e2b34c12906b3ae490445be6081e79cebcb9ca3372fd625a02eb73824745f`,
and campaign `6fe5daca8f1d1d6ea45f6f1bde7dd91462cdea59a8a685a7cda59c6c91f25cab`.
Exact predecessors `.1.54`, `.1.50`, and `.1.20` are registered; save schema
12 is unchanged.

The grant now has five cantrips and 32 leveled spells. At level 12, 29 leveled
choices are eligible for 28 required spells. At level 13, exactly 30 eligible
choices are available for 30 required spells, with Finger of Death as the
single level-7 choice. Content tests validate both catalogs and the chooser;
TUI tests cast and save/resume all five new spells. Strict standalone
ruleset validation and Wizard doctor pass. The isolated terminal script
prepares all five spells. Finger of Death was cast through the line-oriented
terminal; its failed Constitution save and seventh-level slot spend were
visible, and the same copy resumed in round 2. Manual checks for the other
four spell routes remain open. Natural progression still needs eight more
leveled spells for level 18 and twelve for level 20, followed by a full
level-by-level capstone save/resume run.

Final verification for this slice passed `cargo fmt --all`, locked workspace
check, strict all-target/all-feature Clippy, and the all-feature workspace
test suite. Strict Academy, Wands & Wizards, D&D 2014, D&D 2024, and Wizard
campaign validation report zero diagnostics; Academy and Wizard doctor report
`ok`. The Windows accessibility snapshot and all 107 transcript playthroughs
pass.

## Phase 5.2 Wizard spellbook terminal playthroughs — 2026-12-29

The four remaining manual routes from the level-13 spellbook slice now pass.
Circle of Death resolved against the player and Practice Echo, halved the
player's successful-save damage, and spent a sixth-level slot. Disintegrate
failed the Echo's Dexterity save and dealt force damage. Sunbeam failed the
Echo's Constitution save, dealt radiant damage, applied Blinded for one round,
and spent a sixth-level slot. Chill Touch hit the Echo from 5 feet and rolled
three d10 damage dice at Wizard level 15 without a slot. Every fixture saved
and resumed at round 2 with the spellbook available. Finger of Death's
seventh-level cast and resume were recorded in the previous entry. All five
manual routes for this spell slice are now covered. The level-14 through
level-20 natural progression and capstone save/resume gate remain open.

## Phase 5.2 Greater Invisibility — 2026-12-29

The 2024 Wizard catalogs now include Greater Invisibility, a level-four spell
that applies a one-minute concentration condition to the caster. Attacks by
the caster have Advantage, and attacks against the caster have Disadvantage.
The duel targets only the caster and does not represent sight-based detection
or other visibility interactions. The isolated terminal route cast the spell,
spent a fourth-level slot, and resumed at round 2 with 9 condition rounds
remaining after the Practice Echo response.

Standalone ruleset `.1.56`, embedded Wizard ruleset `.1.52`, and campaign
`.1.22` register exact `.1.55`, `.1.51`, and `.1.21` migrations. Save schema 12
is unchanged. The Wizard grant has five cantrips and 33 leveled spells, with 30
choices through level 6 and 31 through level 7. Level 14 remains one choice
short; levels 18 and 20 remain seven and eleven short. Formatting, locked
workspace check, strict Clippy, and the all-feature workspace suite pass with
1,963 tests passed and 3 ignored, including the Windows accessibility snapshot
and 107 terminal transcripts. Strict content validation reports zero
diagnostics; Academy and Wizard doctor report `ok`. Continue Phase 5.2 natural
progression and the active Guide 14–28 gates after this slice.

## Phase 5.2 Blindness/Deafness — 2026-12-29

Both 2024 SRD catalogs now include the Wizard's level-two Blindness/Deafness.
The duel supports the Blinded choice with a Constitution save, an end-of-turn
repeat save, and one extra target per slot level above 2. The Deafened choice
and noncombat sight-check consequences remain outside the duel model. The spell
is eligible for level-two Spell Mastery.

Standalone ruleset `.1.57`, embedded Wizard ruleset `.1.53`, and campaign
`.1.23` record exact predecessor history. Save schema 12 is unchanged. The
grant has 34 leveled spells, with 31 choices eligible at level 12, 32 at level
13, and 33 at level 14. Levels 18 and 20 remain six and ten choices short.
Content validation and the TUI cast/save-resume test pass. The isolated
terminal route failed the Echo's Constitution save, spent a second-level slot,
and resumed in round 2 with Blinded active for 9 rounds after the Echo's
end-of-turn repeat save also failed. The all-feature workspace suite passes
with 1,965 tests passed and 3 ignored, including the Windows accessibility
snapshot and all 107 terminal transcripts. Formatting, locked check, strict
Clippy, strict pack/ruleset validation, and Academy/Wizard doctor pass.

Sources: [SRD 5.2.1, Wizard spell list (page 80)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=80)
and [Blindness/Deafness (page 113)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=113).

## Phase 5.2 Hideous Laughter — 2026-12-29

Hideous Laughter is in the standalone and embedded 2024 SRD catalogs, the
Wizard grant, initial spellbook choices, and level-one Spell Mastery. The duel
models a Wisdom save, Prone and Incapacitated, reaction prevention, one-minute
concentration, an end-of-turn repeat save, and one extra target per slot above
level one. Damage-triggered repeat saves with Advantage, laughter behavior,
and the complete movement and condition-removal rules remain unsupported.

The isolated transcript route used the spellbook hotkey `p`, cast with `z`,
and confirmed the target. The Practice Echo failed its Wisdom save and the
repeat save at turn end; a first-level slot was spent. After quitting and
relaunching, the duel resumed in round 2 at 15 feet with Hideous Laughter
active. The resumed save uses schema 12 and the current `.1.54` embedded
ruleset and `.1.24` campaign fingerprints.

Standalone SRD `.1.58` fingerprint
`53679eda1f8da3b794a91cb283bd5500816fdc78e7f31d2f8d1a8c2597e5093f`
accepts exact `.1.57` predecessor
`412dfdaf68a7f1373b749a440e11354ccb7feaa8a00b926508b4059815c78438`.
Embedded Wizard `.1.54` fingerprint
`a1b873ae61ed1a267cbd886333110919689a22c1f3b6e7c862e29eb6098eedcd`
accepts `.1.53`
`f41366ea36c0d16bf148a58a68c41197fe5011ea9ac392e29e2fef241b332e61`.
Campaign `.1.24` fingerprint
`ff33a7e44da218e2d94c61c9f6af2293cfddd14dcd73205ced8cf3fdb86ddf39`
accepts `.1.23`
`6b38f91185ab76ccac9840efb6615647f30fe236da4962712b8d2c111492a9cb`.

The Wizard grant now has five cantrips and 35 leveled spells. Levels 12, 13,
and 14 have 32, 33, and 33 choices within their slot tiers. Levels 18 and 20
remain five and nine choices short. Formatting, locked workspace check, strict
Clippy, all-feature workspace tests, strict pack and ruleset validation, and
Academy/Wizard doctor checks pass. The TUI has 607 passing unit tests and all
107 transcript playthroughs pass, including the Windows accessibility snapshot.

## Phase 5.2 Power Word Stun — 2026-12-29

Power Word Stun is now granted to Wizards in the standalone 2024 SRD and the
embedded Wizard catalog. Its typed conditional HP effect checks the target's
current HP against 150: at or below, the target is Stunned and repeats a
Constitution save at the end of each turn; above 150, Speed 0 prevents movement
through the target's response. Cast events include the HP snapshot and selected
branch. Replay accepts the exact application and rejects a forged HP snapshot.

The standalone ruleset `.1.59` fingerprint is
`b04d65264bc5114c2aa39b833038721de4c09abad69a1975f42967129eb480d5`; it
accepts exact `.1.58`
`53679eda1f8da3b794a91cb283bd5500816fdc78e7f31d2f8d1a8c2597e5093f`.
Embedded ruleset `.1.55` fingerprint is
`0987f467324ee671435e9649a1b791575ab5b659b50a170191742657460e04fd`; it
accepts `.1.54`
`a1b873ae61ed1a267cbd886333110919689a22c1f3b6e7c862e29eb6098eedcd`.
Campaign `.1.25` fingerprint is
`d5b5a3f21928c32b83a13cad1942ba0bb80702c25e4b68089afb881ecfbbf99a`; it
accepts exact `.1.24`
`ff33a7e44da218e2d94c61c9f6af2293cfddd14dcd73205ced8cf3fdb86ddf39`.
Save schema 12 remains unchanged.

The grant has five cantrips and 36 leveled spells. The eligible pool reaches
32 through slot 6, 33 through slot 7, 35 through slot 8, and 36 through slot
9. This meets the known spell counts through level 15; level 16 remains one
choice short, level 17 two short, level 18 four short, and level 20 eight
short. Level 18/20 Spell Mastery, Signature Spells, and capstone save/resume
remain open.

Focused content, core replay-tampering, campaign migration, spell preview,
cast, and save/resume tests pass. The isolated 150-HP terminal route applied
Stunned, recorded a failed repeat save, and resumed in round 2 with the
condition active and slot 8 spent. The 151-HP route recorded Speed 0, kept the
Echo at 30 feet through its response, and resumed in round 2 with slot 8 spent.
Formatting, locked workspace check, strict Clippy, and the all-feature workspace
test suite pass. The TUI suite passes with 612 unit tests and all 107 terminal
transcripts. Strict validation reports zero diagnostics for Academy, Wands &
Wizards, D&D 2014/2024, and the Wizard campaign; Academy and Wizard doctor both
report `ok`.

## Continuation update — Phase 5.2 Foresight — 2026-12-29

The 2024 Wizard catalogs now contain SRD 5.2.1 Foresight as a level-nine
Divination spell. Its typed condition grants Advantage on attacks, all six
ability checks, and saving throws, and imposes Disadvantage on incoming
attacks. Save-roll composition keeps the advantage and disadvantage factors
separate through final modifier combination. The terminal integration route
casts it on the level-17 Wizard, spends a ninth-level slot, persists the
eight-hour condition, and resumes the duel with that condition active.

Standalone `.1.61`, embedded Wizard `.1.57`, and campaign `.1.27` record exact
`.1.60`, `.1.56`, and `.1.26` predecessors. Save schema 12 is unchanged. The
grant has 38 leveled spells; 38 are available at levels 17, 18, and 20, leaving
two choices at level 18 and six at level 20. Foresight is modeled as
self-targeted and resolves in one combat action; replacing an already active
Foresight effect is not modeled. The isolated terminal playthrough spent slot
9, advanced the duel to round 2, and resumed with 4,799 rounds remaining.
Formatting, the locked workspace check, strict all-target/all-feature Clippy,
and the all-feature workspace suite pass. The Windows accessibility snapshot
and all 107 terminal transcripts pass. Strict Academy, Wands & Wizards, D&D
2014/2024, Wizard campaign, and fixture validation report zero diagnostics;
Academy and Wizard doctor report `ok`.

## Phase 5.2 Power Word Kill — 2026-12-30

The 2024 Wizard's Power Word Kill is in both 2024 SRD catalogs and the Wizard
spell grant. The typed HP branch checks the exact 100-HP boundary, records the
snapshot and selected branch for replay, and either reduces the primary duel
opponent to zero HP or applies 12d12 Psychic damage. Permanent player-death
state is not represented; a player target is rejected without spending a slot.

The standalone 2024 SRD, embedded Wizard ruleset, and campaign are `.1.62`,
`.1.58`, and `.1.28`. Exact `.1.61`, `.1.57`, and `.1.27` predecessors are
registered; save schema 12 is unchanged. Current fingerprints are standalone
`b8ba0ceeb9df805209ca01e34b13ea76fb49bef76433266b2c04a096e540ca42`,
embedded `fb8591188c6037582272a79e0e057e9be5431fbce5aba15b2b136e1135fd2a83`,
and campaign `a2ca6a57d39944a774104a59add2bd144ab1613d08c0ab1d2cc4c6db5cf0412c`. The Wizard grant has five cantrips
and 39 leveled spells. At levels 12–17, the eligible pool is 33, 34, 34, 36,
36, and 39; level 18 remains one choice short and level 20 five short.

Focused deterministic core, catalog, and terminal save/resume coverage checks
both threshold branches and forged-snapshot rejection. In the isolated
transcript at 100 HP, the target was killed, victory was recorded, and the
saved campaign resumed at the return scene. At 101 HP, the seeded 12d12 Psychic
roll dealt 78 damage, leaving 23 HP; the saved duel resumed in round 2 with the
ninth-level slot spent. Both fixture doctors reported `ok`. The locked
workspace check and strict all-target/all-feature Clippy pass. The complete
all-feature workspace suite passes; the TUI suite has 618 passing tests and
one ignored test, and all 107 terminal transcripts pass, including the
Windows accessibility snapshot. Academy, Wands & Wizards, both D&D SRDs, and
the Wizard campaign pass strict validation with zero diagnostics. Academy and
Wizard doctor report `ok`.

## Phase 5.2 Darkness dispels overlapping spell light — 2026-12-30

Darkness now removes level-two-or-lower spell-created light when the source's
bright or dim reach overlaps its 15-foot area, even when the emitting
combatant stands outside Darkness. The duel-axis check uses each condition's
authored light reach and remains symmetric because combat facing is not
persisted. Object-centered Darkness and opaque coverings remain open.

Core tests cover outside-source overlap, a nearby source with no overlap, the
level-three light threshold, event replay, and serialized combat state. The
terminal spellbook test seeds an outside Lumos cone at 40 feet, casts Darkness
at the player, saves, and resumes with the light condition removed and the
area active. The documented manual terminal route also casts Darkness in a
disposable campaign copy, spends the level-two slot, then quits and relaunches
with the area still active. Save schema 12 is unchanged. Standalone SRD `.1.67`, embedded
Wizard `.1.63`, and campaign `.1.33` accept exact `.1.66`, `.1.62`, and `.1.32`
predecessors.

Current fingerprints are standalone
`f161e7208b851a749ed25189403b0253fa24a79014ce93d196f097c9b03e206d`, embedded
`0b36225a798237b3c89853396f9551784cea1a1da2d243899fc5fa09b4c627cb`, and
campaign `672cc3a966128b8cfe1485768749f718228c8e968f2a8f0eaaff7bf8059795b7`.
Formatting, locked workspace check, strict Clippy, and the full all-feature
suite pass, including 627 TUI unit tests and all 107 terminal transcripts. All
12 campaigns and three rulesets pass strict validation with zero diagnostics;
Academy and Wizard doctor report `ok`. The source rules are in [SRD 5.2.1,
Darkness, page 122](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=122).

## Phase 5.2 Wizard Mind Blank — 2026-12-30

Mind Blank is now a level-eight Abjuration spell in both 2024 Wizard catalogs
and grants the 24-hour Psychic-damage and Charmed-condition immunities through
the active Mind Blank condition. Condition spell planning and event replay use
the same previous-snapshot immunity check; core tests verify both prevented and
unprevented Charmed applications and replay of the prevented no-op. Active
conditions already persist, so save schema 12 remains unchanged. Mental
detection, emotion and thought reading, remote observation, and control
protections are documented as unsupported by the current engine.

The standalone ruleset `.1.63`, embedded ruleset `.1.59`, and Wizard campaign
`.1.29` register exact `.1.62`, `.1.58`, and `.1.28` predecessors. Current
fingerprints are standalone
`63780960f7835132d4b9a961766ea020d37a4ca9306c19875a87e8c46a990a86`, embedded
`621747b7be55f5e4cc2ce079340353e192f45b7f5b5755ca180f3d2faa3c2fbe`, and
campaign `a5b7c71f25231a25e79df9fbdd6651f9e0dce34d91d3a26016226bd75b1222ca`.
The Wizard spell grant has 40 leveled spells. Tier eligibility at levels 12–17
is 33, 34, 34, 37, 37, and 40. Level 18 has 40 choices for 40 known spells;
level 20 still lacks four eligible spells.

Focused core, content, exact-migration, and terminal save/resume tests pass. An
isolated level-17 transcript cast Mind Blank, spent the eighth-level slot,
saved 14,400 rounds, and resumed at round 2 with 14,399 rounds remaining.
Strict validation reports zero diagnostics for all bundled campaigns and
rulesets. Academy and Wizard doctor report `ok`. `cargo fmt --all`, locked
workspace check, strict Clippy, and the full all-feature workspace suite pass;
the TUI suite passes 619 tests with one ignored, and all 107 terminal
transcripts pass.

Source: [SRD 5.2.1 Mind Blank (page 149)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=149)
and [Wizard spell list (page 81)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=81).
Source: [SRD 5.2.1 Power Word Kill (page 153)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=153).

## Phase 5.2 Wizard Disguise Self — 2026-12-30

The 2024 Wizard catalogs add source-backed Disguise Self as a level-one
Illusion. The spell applies its one-hour self condition and supports a player
description through the existing terminal appearance editor. Authored scene
observers can investigate against the captured spell DC; physical inspection
and touch remain outside the current model. Starting spellbook choices and
level-one Spell Mastery now include it.

Standalone `.1.64`, embedded `.1.60`, and campaign `.1.30` accept exact `.1.63`,
`.1.59`, and `.1.29` saves. Current fingerprints are standalone
`b1a4fdfe19f9c005370b3f978e27f49812e2937e02d7e164794ba0c82fd65ab1`, embedded
`3c1bdea518cc23a9bb4ef7baaff3c042917690b70b922a364babd456d77e6a57`, and
campaign `33d5a90b703b34540b2a9fd96317b96f0b0142669c46d075bee2404e361e1b60`.
Save schema 12 is unchanged. The Wizard grant now has 41 leveled spells. The
level-18 pool has 41 choices for 40 known spells; level 20 remains three
choices short.

Cross-pack content validation and focused terminal cast/edit/save/resume tests
pass. Strict fixture validation reports zero diagnostics and doctor reports
`ok`. The isolated transcript spent the first-level slot, reached round two
with 599 rounds remaining, and showed “A silver-haired academy archivist” after
resuming. The current code also strips carriage returns before accessibility
snapshot comparison; `accessibility_layout_snapshots` passes on this Windows
checkout. `cargo fmt --all`, locked workspace check, strict all-target and
all-feature Clippy, and the full all-feature workspace suite pass. The TUI
suite has 621 passing tests and one ignored test; all 107 terminal transcripts
pass. Strict validation reports zero diagnostics for all 12 campaigns and all
three rulesets; Academy and Wizard doctor report `ok`.

Source: [SRD 5.2.1 Wizard spell list (page 80)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=80)
and [Disguise Self (page 124)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=124).

## Phase 5.2 Wizard Charm and Phantasmal Killer — 2026-12-30

Charm Person, Charm Monster, and Phantasmal Killer are now present in both
2024 SRD catalogs and the Wizard grant. Charm Person is offered at character
creation and as level-one Spell Mastery. Charm spells use Wisdom saves, give
fighting targets Advantage, scale to extra targets, and suppress a charmed
opponent's hostile response. Phantasmal Killer applies initial 4d10 Psychic
damage (half on a successful save) and a Frightened condition that imposes
attack Disadvantage and repeats its Wisdom save at the end of the target's
turn. The packs describe unsupported social charm behavior and the remaining
Phantasmal Killer repeat-save, check, and movement effects.

Standalone `.1.65`, embedded Wizard `.1.61`, and campaign `.1.31` register
exact `.1.64`, `.1.60`, and `.1.30` predecessors. Current fingerprints are
standalone `3e518060fe725bf5bb3e7ef5d8eae2ed9d90dede92422f4e04c37987036ef525`,
embedded `ee2e6bd62eb838f4d7f672a3949cf76e2fe2667eb0f071ec55bf452cf1eef0e5`,
and campaign `0a75f0352cbfbed69979c86f187492ad7c9b9584de34044688c325d2cf80fc3b`.
Schema 12 is unchanged. The exact predecessor fingerprints are standalone
`b1a4fdfe19f9c005370b3f978e27f49812e2937e02d7e164794ba0c82fd65ab1`, embedded
`3c1bdea518cc23a9bb4ef7baaff3c042917690b70b922a364babd456d77e6a57`, and
campaign `33d5a90b703b34540b2a9fd96317b96f0b0142669c46d075bee2404e361e1b60`.

The catalog contains five cantrips and 44 leveled spells. Eligibility at
levels 12–20 is 37, 38, 38, 41, 41, 44, 44, 44, and 44. Focused content, core,
TUI cast/save-resume, and migration tests pass. Full workspace tests, formatting,
locked check, and strict Clippy pass; 624 TUI tests and all 107 terminal
transcripts pass, including the Windows accessibility snapshot. All 12
campaigns and three rulesets validate strictly with zero diagnostics. Academy,
Wizard, and the three isolated spell fixture doctors report `ok`. The manual
three-spell route remained open at the original spell milestone; natural
sequential level-one-to-twenty spellbook acceptance is complete.

## Follow-up: end Charm after player spell damage — 2026-12-30

The manual Charm Person route found that a positive Fire Bolt hit left the
target Charmed. Spell damage is nested in `TargetedSpellCast`, so it bypassed
the top-level `CombatConditionsEndedByDamage` path. A harm-specific core
transition now clears conditions whose authored definitions set
`ends_when_harmed_by_player`; spell replay uses it only after positive damage.
The generic helper used by condition application and grapple resolution keeps
its earlier behavior.

Core coverage checks positive damage, fire immunity, and event replay. The
terminal regression casts Charm Person, then Fire Bolt, saves, and reloads the
post-damage combat state. The manual three-spell route now passes: Charm Person
and Charm Monster resume with Charmed active; Fire Bolt's positive damage ends
Charm Person, and that state resumes without Charmed; Phantasmal Killer resumes
with its active condition. All three fixture packs pass strict validation and
doctor. Current content versions remain standalone SRD `.1.66`, embedded
Wizard `.1.62`, and campaign `.1.32`; save schema 12 is unchanged. Formatting,
locked workspace check, and strict Clippy pass. The all-feature workspace suite
passes 2,009 tests with three ignored, including 627 TUI tests, the Windows
accessibility snapshot, and 107 terminal transcripts. All 12 campaigns and
three rulesets validate with zero diagnostics; Academy and Wizard doctor report
`ok`.

## Phase 5.2 2024 Fighter Tactical Shift — 2026-12-30

Tactical Shift is modeled as a typed level-five Fighter feature in the
standalone 2024 SRD and both embedded catalogs. Using that Fighter's Second
Wind grants half of effective Speed as a separately saved movement pool. The
engine spends ordinary movement first, replays both pools deterministically,
and clears the extra pool at turn advance. Saves default the new pool to zero;
schema 12 is unchanged. Feature validation checks the Fighter and Second Wind
references.

Exact migrations register standalone `.1.68` to `.1.69`, Wizard embedded
`.1.64` to `.1.65` and campaign `.1.34` to `.1.35`, plus Fighter ruleset `.1.47`
to `.1.48` and campaign `.1.0` to `.1.1`. The SRD fingerprint ledger was split
into edition-specific modules to keep the migration histories readable.

Focused core and content tests cover level eligibility, the full-speed move
before Second Wind, the extra movement, serialization, replay, and all three
catalog grants. The isolated terminal route moved 30 feet, used Second Wind,
saved and reopened with 15 feet available, then spent those 15 feet. Fixture
validation and doctor pass. All 12 campaigns and three rulesets pass strict
validation with zero warnings or errors; Academy, Wizard, Fighter, and the
isolated fixture pass doctor. `cargo fmt --all --check`, locked workspace
check, strict all-target/all-feature Clippy, and the full all-feature workspace
suite pass (2,032 passed, three ignored; 632 TUI unit tests and 107 terminal
transcripts). The one-opponent fixture does not resolve Opportunity Attacks,
so the feature's exception cannot yet be observed in play. Phase 5.2 remains
active for its other open requirements.

## Phase 5.3 Keen Mind potion deconstruction recall — 2026-12-30

Keen Mind Memories now includes recipes learned through successful potion
deconstruction, provided the saved character knows the recipe. Recall
deduplicates this with ordinary recipe-learning events and excludes missing,
failed, or unverified results. The core timeline split places reconstruction in
`memory/trace.rs`, event-derived knowledge in `memory/trace/knowledge.rs`, and
keeps aura reconstruction isolated. There is no save schema change.

Formatting, locked workspace check, strict Clippy, and the full all-feature
workspace suite pass (2,034 passed, three ignored; 633 TUI unit tests and 107
terminal transcripts). Strict Academy validation passes with zero diagnostics.
The tasklist records a manual terminal route; it was not run interactively for
this slice. The broad Phase 5.3 recall requirement remains open for other
recorded information delivered outside scenes and conversations. No external
D&D rules material was used for this slice.

## Phase 5.3 Keen Mind Monster Hunting recall — 2026-12-30

The Memories journal now recalls the latest validated creature track study and
latest in-range sensed location per creature. Study facts are dated at the end
of the ten-minute study; sensed locations retain their scene, direction,
distance, and observed time. Out-of-range or invalid locations are omitted.
Event-derived reconstruction adds no save fields. `memory/trace/hunting.rs`
owns tracking recall and `memory/trace/school.rs` owns quest/class recorders;
`ui/journal/memories.rs` orders the entries, and its `memories/world.rs` and
`memories/character.rs` modules format their respective entry groups.
Formatting, locked check, strict Clippy, and the all-feature
workspace suite pass (2,036 passed, three ignored; 634 TUI unit tests and 107
terminal transcripts). Strict Academy validation has zero diagnostics. The
manual route is recorded in the Phase 5.3 tasklist but was not run
interactively. Phase 5.3 remains open for other recorded information outside
scenes and conversations.

## Phase 5.3 Keen Mind residence invitation recall — 2026-12-30

Memories now includes the latest accepted residence invitation per residence
when its inviter is an authorized occupant and the saved invitation still
matches. The entry records the occupant, residence ID, and received time. The
event timeline supplies the detail; no save schema changed. Core tests cover
latest invitation, invalid inviters, recall expiry, feature gating, and
serialization. A TestBackend journal test checks the entry text and rendered
screen. Formatting, locked check, strict Clippy, and the full all-feature suite
pass (2,038 passed, three ignored; 635 TUI unit tests and 107 terminal
transcripts). Strict Academy validation reports zero diagnostics. The manual
Vampirism route is recorded in the tasklist but was not run interactively.
Phase 5.3 remains open for other recorded information outside scenes and
conversations.

## Phase 5.3 Keen Mind disguise inspection recall — 2026-12-30

`DisguiseInspected` events now contribute the newest result per disguise
condition and observer to Keen Mind Memories. Recall preserves the event's
observer name, DC, Investigation roll, outcome, and event-time clock value
within the existing window. Core serialization and feature/expiry tests, a
TestBackend rendering test, and the Academy terminal resume route cover the
behavior. A focused interactive 80x24 route started at the authored disguise-
study checkpoint, cast Crinus Muto, recorded Investigation 9 vs DC 10 with no
recognition, then quit and resumed into the same Memories entry. No save fields
or content versions changed. No external D&D rules were consulted for this
slice; edition-specific work waits for the sources the user will provide.
Phase 5.3 still has broader recall and NPC-memory work open. Formatting, locked
workspace check, strict Clippy, and the full all-feature workspace suite pass
(2,040 passed, three ignored; 636 TUI unit tests and 107 terminal transcripts).
Strict Academy and isolated playtest validation report zero diagnostics, strict
W&W ruleset validation passes, and Academy doctor reports `ok`.

## Phase 5.3 Keen Mind active scene-check recall — 2026-12-30

The Memories journal now reconstructs the latest ordinary active check per
authored scene choice from the saved event timeline. It retains the ability,
selected d20, modifier, DC, total, outcome, optional dice record, and event-time
clock value. Passive checks, unlinked check events, and opposed stealth checks
with a separate outcome event stay out of this generic entry. No save field or
migration changed.

Core coverage checks latest-per-choice selection, repeated attempts, multiple
choices, omission cases, expiry, feature gating, and event-log serialization.
The TUI TestBackend checks the choice label and check details. An Academy
terminal transcript performs the Arrival check, exits, resumes, and opens
Memories. `cargo fmt --all --check`, locked workspace check, strict Clippy, and
the full all-feature workspace suite pass (2,043 passed, three ignored; 637 TUI
unit tests and 108 terminal transcripts). Strict Academy `0.1.228` and
standalone W&W `1.4-storyforge.229` validation report zero warnings and errors;
Academy doctor reports `ok`. The interactive 80x24 route resolved the choice
as Intelligence 18 +2 = 20 vs DC 12, then quit and resumed into the same
Memories entry. No external D&D rules material was used; edition-specific work
waits for the sources the user will provide.

## Continuation update — 2026-12-30: shared-clock simulation

Schedule resolution, calendar occurrences, restock rules, living-world
transitions, boundary ordering, and shared errors now have named modules under
`storyforge-core/src/simulation/`. The existing facade retains public
`simulation::*` imports and keeps the grouped simulation tests. Rumor
definitions and saved knowledge, deterministic planning, and event replay now
live in `simulation/rumors/` behind the existing `Rumor*` re-exports.

The event variants, serde fields, save shapes, content versions, and save
schema remain unchanged. Formatting, locked check, strict Clippy, and the
all-feature workspace suite pass (2,043 passed, three ignored; 637 TUI unit
tests and 108 terminal transcripts). Strict Academy, W&W, D&D 2014/2024
ruleset, and Wizard campaign validation pass with zero diagnostics; Academy
doctor reports `ok`. The living-world wait/resume transcript passes. This
source-independent architecture slice uses no external D&D rules material.
The broader guide sequence and workspace file audit remain open.

## Phase 5.3 Keen Mind companion return recall — 2026-12-30

Keen Mind Memories now reconstructs a companion return report after the player
reads it in the Guide 27 planner. The transition is accepted only when the
saved event records the matching unread-to-read summary at the event-time
clock, for the matching completed or interrupted assignment. Activity, result,
optional d20 roll, and read time remain event-derived; save fields and schema
were unchanged.

Focused core tests cover valid reconstruction, mismatched and unread events,
feature gating, expiry, and RON round-trip. A TestBackend journal test checks
the Iona / Survey the ward result. The Guide 27 terminal transcript reads the
real report and confirms the acknowledged state after resume. Interactive
recall in a combined Keen Mind and Guide 27 campaign remains open because the
current Guide 27 demo does not expose Keen Mind. No external D&D rules material
was used. `cargo fmt --all --check`, locked workspace check, strict
all-target/all-feature Clippy, and the full all-feature suite pass (2,047
passed, three ignored; 899 core tests, 638 TUI unit tests, and all 108 terminal
transcripts). Strict Academy and W&W validation report zero diagnostics;
Academy doctor reports `ok`.

## Phase 6 W&W area spells and additional opponents — 2026-12-30

Confringo and Expulso now include authored additional opponents whose
duel-axis positions fall inside the selected area. Expulso pushes a failed-save
non-center opponent away from the selected center, updates the saved position
and targeting distance, and replays the same snapshot. A primary opponent
whose center lies beyond its position moves toward the player when that is the
direction away from the center. The one-dimensional model rejects a push when
the target and center have the same coordinate.

Academy advanced from `.1.228` / embedded W&W `.244` to `.1.229` / `.245`;
standalone W&W advanced from `.229` to `.230`. Exact Academy predecessor
fingerprints and standalone adjacent-patch compatibility are covered. No save
field changed; schema 12 remains current. Focused core tests check the
stable-ID additional target, failed-save push direction, event replay, and RON
resume. The Academy spellbook integration test casts Expulso with an
additional opponent, persists the save, reloads it, and verifies the pushed
position.

`cargo fmt --all --check`, `cargo check --workspace --locked`, strict
all-target/all-feature Clippy, and
`cargo test --workspace --all-features --locked` pass (2,053 passed, five
ignored; 902 core tests, 644 TUI tests with 641 passed and three ignored, and
108 terminal transcripts). Strict Academy, W&W, D&D 2014/2024 ruleset,
and both Wizard campaign validations report zero diagnostics. Academy doctor
reports `ok`; its current ruleset fingerprint is
`44b12a8e0068db43368dff816b979a39c4fc7736a055822d58ab231fe80cdf35` and
campaign fingerprint is
`aa8a45b3973b587e4ba8fb13bd3b973641ad82f0f2246c4063985c97c6dbf376`.

The isolated 80x24 Expulso route passed. The reusable fixture is created by
running the ignored `prepare_expulso_additional_opponent_terminal_fixture`
TUI test, then launching the isolated copy:

```powershell
cargo test -p storyforge-tui --bin storyforge-tui --all-features --locked prepare_expulso_additional_opponent_terminal_fixture -- --ignored
cargo run -p storyforge-tui -- play --pack target/expulso-additional-opponent-playtest
```

The cast spent one 3rd-level slot. With the primary opponent at 30 feet and
the additional shade at 25, both failed their Constitution saves; the center
did not push itself, and the shade moved to 15 feet. Its response moved it to
10 feet. After quit and relaunch, the duel resumed in round 2 with the slot
spent. The save event log contains both the 25-to-15 push snapshot and the
15-to-10 response movement.

The analogous Confringo fixture is prepared with:

```powershell
cargo test -p storyforge-tui --bin storyforge-tui --all-features --locked prepare_confringo_additional_opponent_terminal_fixture -- --ignored
cargo run -p storyforge-tui -- play --pack target/confringo-additional-opponent-playtest
```

At 80x24, the primary opponent at 30 feet and the additional shade at 25 feet
both failed Dexterity saves (13 - 20 = -7 against DC 11). The shared 8d6 roll
totaled 29 and both targets took 29 fire damage. After quit and relaunch, the
duel resumed in round 2 with the 3rd-level slot spent. The serialized event
contains both stable target IDs and the same damage roll for each.

Manual Confringo verification against an added opponent is complete. Vertical
position, co-located push direction, unattended flammable-object ignition,
and Expulso's unattended-object displacement and audible boom remain
unsupported. This change used the local W&W source only; no external D&D rules
material was consulted. The user will provide the 2014 and 2024 D&D sources
later.

## Phase 6 W&W visible-opponent targeting — 2026-12-30

Melofors uses the typed `VisibleOpponentWithin` target policy. This keeps the
one visible duel opponent target separate from self-targetable spells while
the player is Blinded. During Obscuro, Conjunctivia remains targetable and
Melofors stays known but has no legal target. The player can remove Obscuro
with a duel action; replay and the opponent's response use the resulting
condition state.

Academy advanced from `.1.229` / embedded W&W `.245` to `.1.230` / `.246`;
standalone W&W advanced from `.230` to `.231`. Academy migration requires
exact predecessor fingerprints `44b12a8e0068db43368dff816b979a39c4fc7736a055822d58ab231fe80cdf35`
and `aa8a45b3973b587e4ba8fb13bd3b973641ad82f0f2246c4063985c97c6dbf376`.
Standalone adjacent-patch migration passes. No save field changed; schema 12
remains current.

The isolated 80x24 playtest staged Conjunctivia while Obscuro was active and
did not stage Melofors. Removing Obscuro advanced the encounter to round 2.
Melofors staged against the opponent, then quit/resume preserved the cleared
condition, round, and remaining slot. The resumed Melofors cast staged again.
The all-feature suite passes (2,055 passed, six ignored; 902 core, 643 TUI,
108 transcripts); formatting, locked check, strict Clippy, strict Academy,
W&W, local D&D ruleset and Wizard campaign validation, and Academy doctor
pass. Current Academy doctor fingerprints are `4e2136767be383a4deacd54f17899121ea43594e9ec640cc99aead529c08d82b`
and `890cf782d70ecea89ae53bf6f6618120082b371d1691be652b20526bdbaf2303`.
This change used local W&W source material only; the user will provide
2014/2024 D&D books later.


## Phase 6 W&W Aguamenti flame-dousing — 2026-12-31

Aguamenti now follows the local W&W PDF page 66 as a self-originating forward
30-foot cone for ten combat rounds. Its tagged exposed-flame effect clears
tracked combatants covered at cast time, suppresses a later application while
the active cone covers that combatant, and clears a flame that enters coverage
when upkeep is maintained. The area follows caster movement. Skipping upkeep
removes the dedicated area. Coverage currently uses the duel's one-dimensional
axis; unattended scenery fires are not modeled.

Academy advanced from .1.230 / embedded W&W .246 to .1.231 / .247;
standalone W&W advanced from .231 to .232. Exact Academy predecessor
fingerprints are 4e2136767be383a4deacd54f17899121ea43594e9ec640cc99aead529c08d82b
and 890cf782d70ecea89ae53bf6f6618120082b371d1691be652b20526bdbaf2303.
Standalone adjacent-patch migration passes. Save schema 12 is unchanged.
Core replay/upkeep tests, W&W content tests, spellbook save/resume coverage,
and the exact migration tests pass. The area engine was split into focused
effect, condition, push, and targeting modules.

The 80x24 isolated terminal route selected Aguamenti from the spellbook,
cleared the seeded player and opponent flames, and resumed in round 2 with
nine rounds remaining. The fixture accepts
STORYFORGE_AGUAMENTI_PLAYTEST_DESTINATION for fresh copies.

Formatting, cargo check --workspace --locked, strict all-target/all-feature
Clippy, and cargo test --workspace --all-features --locked pass: 2,061
passed and seven ignored (906 core, 644 TUI, and 108 terminal transcripts).
Strict Academy, W&W, local D&D 2014/2024 SRD, and both Wizard campaign
validations report zero diagnostics. Doctor reports ok on the disposable
playtest copy. This slice used local W&W only; the user will provide the
2014/2024 D&D sources later.

## Phase 5.3 Foresight on an additional opponent's save — 2026-12-31

The spellbook can replace a targeted saving throw for a visible, stable-ID
additional opponent with one stored Foresight result. The core test verifies
the selected face and target, replay state, unchanged RNG stream, and rejection
of a forged result. The TUI test exercises target cycling, numbered selection,
pool consumption, and save resume. No persistent field or save migration was
added.

Use the isolated terminal fixture prepared by
`prepare_foresight_additional_opponent_terminal_fixture`:

```powershell
cargo test -p storyforge-tui --bin storyforge-tui --all-features --locked prepare_foresight_additional_opponent_terminal_fixture -- --ignored --nocapture
cargo run -p storyforge-tui -- play --pack target/foresight-additional-opponent-playtest
```

The steps are also in `openspec/phase-05.3-wands-wizards-level-one.md`. The
fixture-preparation test passes and the application launches at 80x24. Manual
cast input could not be verified in this session: the shell PTY stopped
reflecting input after the spellbook opened, and computer control found no
desktop terminal window. The TUI integration test does exercise the cast via
the same spellbook target and numbered-roll application actions. Re-run the
documented keystrokes in a direct terminal when one is available.

Formatting, locked workspace check, strict Clippy, and the all-feature
workspace test suite pass (2,063 passed, 8 ignored; 907 core, 645 TUI, 108
terminal transcripts). Academy, W&W, local D&D 2014/2024 SRD, and both Wizard
campaigns pass strict validation with zero diagnostics. Academy doctor reports
`ok`. The additional opponent's visible basic attack now has a pre-roll
Foresight choice. Other active automatic d20 rolls and condition saves during
an additional opponent's response remain open; passive checks have no roll to
replace. No external D&D rules sources were used; the user will provide the
2014/2024 books later.

## Phase 5.3 Foresight before an additional opponent's attack — 2026-12-31

Local W&W page 23 supports using one stored result on a visible creature's
roll. The duel now pauses before a visible additional opponent's basic attack
and lets the player spend a stored d20 or roll normally. The offer is gated by
opponent visibility, player sight, range, and the once-per-round Foresight
limit. The existing post-hit reaction flow still follows a hit. Other active
d20 checks and condition saves during automatic additional-opponent responses
remain open.

The pending attack stores its stable opponent ID, modifier, roll mode, and
target AC. Core replay verifies the choice, pool index, stored face, and
resulting resolution. Invalid indices leave combat, the pool, and RNG intact.
The prompt survives save/resume. Save schema is 13; schemas 12 and 11 upgrade
through the decoder. W&W content versions and fingerprints did not change.

At 80x24, the prepared isolated Academy fixture opened directly on the
additional opponent's attack prompt. After `j`, key `1` used the stored 20 and
the log showed the hit at 20 vs AC 10. The normal Protego reaction prompt
appeared; Esc declined it. Quit and relaunch resumed at round 2. The TUI test
also verifies that roll 3 remains after spending 20 and that both prompt and
resolved state persist across save/resume. The fixture uses
`STORYFORGE_FORESIGHT_ADDITIONAL_OPPONENT_ATTACK_PLAYTEST_DESTINATION` to
choose a fresh isolated path.

`cargo fmt --all --check`, locked workspace check, strict all-target/all-feature
Clippy, and the all-feature workspace suite pass (2,068 passed, 9 ignored;
909 core, 380 content, 648 TUI, and 108 terminal transcripts). Academy,
standalone W&W, local D&D 2014/2024 SRD, and both Wizard campaigns pass strict
validation with zero warnings or errors. Academy and the isolated playtest
copy pass doctor with save schema 13. This work used local W&W only; the user
will provide the 2014 and 2024 D&D books later.

## Phase 5.3 Foresight before an added opponent's condition save — 2026-12-31

The pre-roll choice now covers an added opponent's start-of-turn,
spend-action, and end-of-turn condition saves. The saved prompt captures the
opponent, condition index, timing, save ability and DC, modifier, roll mode,
automatic failure, and any penalty roll already made. A stored result or a
normal roll continues the same turn without replaying earlier movement or
saves. Replay validates the choice and resulting save. The optional combat
field defaults absent when older saves are loaded; save schema 13 and content
fingerprints are unchanged.

Core coverage verifies all three save timings, stored and normal rolls, the
invalid index path, replay, condition removal, response continuation, and
reuse of the already-rolled penalty after the pause. TUI coverage verifies
the visible prompt, save/resume while the choice is pending, spending the
stored 20, and save/resume after resolution. The isolated 80x24 route starts
at this prompt; press `j` then `1` to clear Unconscious, quit and relaunch, and
verify that only the stored 3 remains and the duel resumes in round 2. Set
`STORYFORGE_FORESIGHT_ADDITIONAL_OPPONENT_CONDITION_PLAYTEST_DESTINATION` to
choose a fresh fixture path.

`cargo fmt --all --check`, locked workspace check, strict all-target/all-feature
Clippy, and all-feature workspace tests pass (2,072 passed, 10 ignored; 912
core unit, 391 content, 649 TUI, and 108 terminal transcript tests, plus the
other workspace integration suites). Academy, W&W, local D&D 2014/2024 SRD,
and both Wizard campaigns pass strict validation; Academy doctor reports
`ok`. Only the local W&W guide was used for this slice. Movement-triggered
condition saves and any other active automatic d20 rolls in added-opponent
responses remain open; passive checks have no die to replace.

## Phase 6 Orbis manual upcast and save mode — 2026-12-31

The two remaining manual Orbis checks in `tasklists/phase-06.md` are complete.
In a fresh isolated Academy copy at 80x24, the player focused Actions with
`j`, entered the practice ring, and cast Orbis using a third-level slot. The
terminal showed the Rain Wraith Restrained in round 2 with one third-level
slot spent. The saved cast event records `slot_level: Some(3)` and 4d6 damage.

A separate disposable copy recorded a subsequent Diffindo Dexterity save
while Orbis was active. The save mode is Disadvantage and the saved roll has
two d20 results. The fixture is reproducible with
`scripts/prepare-orbis-playtest.ps1`; it only modifies a copy under ignored
`target/`. The bundled campaign and source fixture are unchanged.

Only local W&W material was used. The user will provide the 2014 and 2024 D&D
sourcebooks later. Phase 6 / Guide 13 remains active for other open spell,
combat, and unsupported-source clauses; later guides remain in dependency
order.

Formatting, locked workspace check, strict Clippy, and all-feature workspace
tests pass. Academy and the isolated fixture pass strict validation; standalone
W&W passes strict ruleset validation; doctor reports `ok` for the fixture.

## Phase 6 social Veela Charm timer — 2026-12-31

This slice extends Veela Charm outside a duel. Campaign `relationships.ron`
can now explicitly name eligible actors and their Wisdom save modifier. The
active ruleset still supplies the feature, long-rest resource, save DC, and
condition; hostile or adversarial attitude grants Advantage when the feature
says so. A failed save consumes the use and stores a defaulted record with an
absolute one-hour expiry on the shared world clock. While active, relationship
queries return Warm. After natural expiry, the saved record continues to show
that the actor knows the charm was used. Existing saves load with no charm
history; save schema 13 is unchanged.

The Relationships screen now offers the action only for an eligible present
actor with an available feature use. Core tests cover target profile validation,
normal and hostile-Advantage saves, resource spending and repeat rejection,
deterministic replay and forged-event rejection, save/resume, active attitude,
expiry, and legacy actor-state defaults. Content loader coverage rejects a
profile that references an unknown actor. The 80x24 TUI test covers selection,
resolution, status rendering, and save/resume.

An isolated route is prepared by
`scripts/prepare-veela-charm-social-playtest.ps1`. It copies the Academy pack,
adds a synthetic target profile for Iren with a -20 Wisdom modifier only in the
disposable copy, refreshes the copied save fingerprint, and runs strict
validation. Live terminal verification used `target/veela-charm-social-playtest-2026-12-31-retry`:
press `O`, Down, Enter; Iren showed Warm and 60 minutes remaining. After quit
and relaunch, opening Relationships showed the same saved status. The source
campaign and its attraction data were not changed.

The linked-duel harm ending was completed in the next Phase 6 entry below.
Only local W&W material was used; the user will provide the 2014 and 2024 D&D
books later. Phase 6 / Guide 13 and the later guide sequence remain active.

Final verification for this slice: `cargo fmt --all -- --check`, locked
workspace check, strict all-target/all-feature Clippy, and
`cargo test --workspace --all-features --locked` pass. The full suite reports
zero failures, including 651 TUI unit tests and 108 transcript playthroughs.
Strict validation passes for Academy, standalone W&W, the 2014 and 2024 SRD
rulesets, and the 2014 Wizard, 2024 Wizard, and 2024 Fighter campaign packs.
Academy doctor reports `ok`. The isolated social Veela fixture also passed
strict validation and a live terminal save/resume playthrough.

## Phase 6 linked Veela Charm harm ending — 2026-12-31

This closes the last open subtask in the social Veela Charm extension above
and supersedes its earlier note that harm ending and actor-linked duels were
unsupported. `DuelSetup.enemy_relationship_actor` optionally links the
primary opponent to an authored campaign Veela Charm target. Content
validation rejects both missing actors and existing actors that are not
configured as Charm targets. The optional field defaults absent for old duel
saves; save schema 13 remains unchanged.

When the player or an active companion deals positive damage to that linked
opponent, core emits a relationship event that ends active charm records at
the current world minute. The shared damage-evidence check covers direct
combat damage and nested targeted, delayed, or deflected spell applications.
Replay checks the encounter link, source actor, positive damage evidence, and
the full previous/current record snapshots before applying the change. Charm
history remains available to show that the actor remembers being charmed.
The event derivation lives in `engine/social_events.rs`; replay checks live in
`engine/replay/social_harm.rs`.

The focused core tests cover a player strike and replay, rejection of a forged
timestamp, companion damage and replay, and nested spell damage. Content
validation covers both an unknown actor ID and an authored actor that is not
in the target profile.

The isolated terminal route was prepared at
`target/veela-charm-social-harm-playtest-final` by
`scripts/prepare-veela-charm-social-playtest.ps1`. Its route DC is 1, and its
copied practice ring links Iren as the primary opponent. At 80x24, `O`, Down,
Enter applied Charm and showed Warm with 60 minutes remaining. Esc, Down,
Enter, Enter entered the practice ring. Opening `p`, selecting Diffindo, then
pressing `z` and Enter dealt spell damage; Iren then showed Neutral and
`Remembers being charmed.` in Relationships. After quitting and relaunching,
the duel and remembered status persisted. Only the disposable fixture was
changed; the Academy source campaign remains unchanged.

Only local W&W material was used. The user will provide the 2014 and 2024 D&D
books later. Phase 6 / Guide 13 and the later guide sequence remain active.

## Guide 23 TUI navigation-state split — 2026-12-31

The screen, journal-tab, identity-field, and dashboard-focus identifiers now
live in `crates/storyforge-tui/src/app/navigation.rs`, a focused module shared
by input routing and rendering. `app.rs` re-exports the public `Screen`,
`IdentityField`, and `Focus` types at their existing paths and retains the
crate-visible `JournalTab` path. The module documents that these are
application-local identifiers, separate from the serializable gameplay state.

This is a structural change only: input behavior, rendering, event ordering,
save data, and save schema are unchanged. Workspace formatting, check, strict
Clippy, and the all-feature tests pass, including 651 TUI unit tests and 108
terminal transcripts. Academy and standalone W&W pass strict validation, and
Academy doctor reports `ok`. The remaining workspace production-file review
stays open.

## Phase 5.3 Vampirism checklist correction — 2026-12-31

Reviewed the Vampirism checklist against the implementation and dated test
sections. Sunlight checks and turn-start damage, age immunity and magical aging,
residence invitations, and garlic aversion have typed runtime effects and
Academy verification. Blood-tagged provisions cover long-rest exhaustion
recovery. The open items are the interval and quantity for other sustenance
needs, which the checked-in source does not define, and general old-age
mortality only if a rules profile supplies thresholds. No rule was inferred,
and no D&D sourcebook material was used.

## Guide 23 workflow-state split — 2026-12-31

Moved transient draft and view-model types for rest, inventory, shop, level-up,
and Flexible Casting out of `app.rs` into their owning workflow modules. The
app root re-exports the types at the existing crate paths. No gameplay state,
save representation, input handling, or rendering changed. All-feature
workspace tests pass (2,084 passed, 11 ignored), including 651 TUI unit tests
and all 108 terminal transcripts. Strict Academy and W&W validation and Academy
doctor pass. The workspace-wide production-file review remains open.

## Guide 23 save-type split — 2026-12-31

Moved save envelopes, payload types, the legacy save format, load results,
compatibility inputs, and schema constants into `app/save_types.rs`. Existing
app module paths remain available to decode, migration, fingerprint, save I/O,
and test modules. Field names, serde defaults, save schema 13, and migration
behavior were not changed. Formatting, workspace check, strict Clippy, and the
all-feature suite pass (2,084 passed, 11 ignored), including 651 TUI unit tests
and all 108 terminal transcripts. Strict Academy and W&W validation report zero
diagnostics; Academy doctor reports `ok`.

## Guide 23 rest workflow split — 2026-12-31

Separated short-rest recovery and spell exchange state from long-rest spell,
cantrip, and mastery preparation in `app/rest/short.rs` and
`app/rest/long.rs`. `app/rest.rs` re-exports the existing draft and mode types;
the TUI command and save behavior remain the same. Formatting, workspace check,
strict Clippy, and all-feature tests pass (2,084 passed, 11 ignored), including
651 TUI unit tests and all 108 terminal transcripts. Strict Academy and W&W
validation report zero diagnostics; Academy doctor reports `ok`.

## Guide 23 rendering layout split — 2026-12-31

Kept main frame selection and compact/standard body placement in `ui/layout.rs`;
moved header/footer to `ui/layout/chrome.rs`, dice-tray presentation to
`dice_tray.rs`, and shared pane wrapping and scrolling to `panes.rs`. Existing
UI module imports and layout snapshots remain intact. Formatting, workspace
check, strict Clippy, and all-feature tests pass (2,084 passed, 11 ignored),
including 651 TUI unit tests and all 108 transcripts. Strict Academy and W&W
validation report zero diagnostics; Academy doctor reports `ok`.

## Guide 23 world screen rendering split — 2026-12-31

Kept focused-screen dispatch and shared world text helpers in `ui/world.rs`;
moved relationship, companion, region, investigation, campaign, and school
screen rendering to named child modules. Existing helper and dispatcher paths
remain stable. Formatting, locked workspace check, strict Clippy, and
all-feature tests pass (2,084 passed, 11 ignored), including 651 TUI unit tests
and all 108 transcripts. Strict Academy and standalone W&W validation report
zero diagnostics; Academy doctor reports `ok`. No save or interaction behavior
changed. Guide 23 and the workspace-wide module review remain open.

## Guide 23 campaign replay split — 2026-12-31

Moved Heroic Inspiration and Foresight batch replay to
`engine/replay/campaign/inspiration.rs`, preserving campaign dispatcher order
and invalid-batch stopping behavior. The serialized `GameEvent` variants and
save schema are unchanged. Formatting, locked workspace check, strict Clippy,
and the all-feature suite pass (2,084 passed, 11 ignored), including 921 core
tests, 651 TUI unit tests, and all 108 transcripts. Strict Academy and W&W
validation report zero diagnostics; Academy doctor reports `ok`. Guide 23
remains open.

## Guide 23 campaign social replay split — 2026-12-31

Moved companion, relationship, companion-world, regional, and faction event
replay to `engine/replay/campaign/social.rs`. The campaign dispatcher retains
its original event order and invalid-batch stopping behavior through a shared
typed replay context. Formatting, locked workspace check, strict Clippy, and
the all-feature suite pass (2,084 passed, 11 ignored), including 921 core
tests, 651 TUI unit tests, and all 108 transcripts. Strict Academy and W&W
validation report zero diagnostics; Academy doctor reports `ok`. No gameplay,
event serialization, or save schema changed.

## Guide 23 campaign combat and rest replay split — 2026-12-31

Moved delayed spell checks, reaction decisions, short and long-rest batches,
combat actions, and targeted spell casts into
`engine/replay/campaign/combat.rs`. The ordered handlers preserve consumed
batch lengths and rejection behavior. Formatting, locked workspace check,
strict Clippy, and all-feature tests pass (2,084 passed, 11 ignored), including
921 core tests, 651 TUI unit tests, and all 108 transcripts. Strict Academy and
W&W validation report zero diagnostics; Academy doctor reports `ok`. Event and
save serialization are unchanged.

## Guide 23 campaign item and world replay split — 2026-12-31

Moved item use, crafting, potion deconstruction, and magic-item identification
replay into `engine/replay/campaign/items.rs`. Moved scene-authorized
observations and tracking, aging and substance checks, residence invitations,
sunlight damage, and additional-opponent validation into `world.rs`. The
dispatcher preserves its prior event order and invalid-batch stopping
behavior. No gameplay rule, `GameEvent` variant, serialized field, or save
schema changed.

Formatting, locked workspace check, strict Clippy, and all-feature tests pass
(2,084 passed, 11 ignored), including 921 core tests, 651 TUI unit tests, and
all 108 terminal transcripts. Strict Academy and W&W validation report zero
diagnostics; Academy doctor reports `ok`. Guide 23 remains open.

## Guide 23 quest evaluation split — 2026-12-31

Moved deterministic quest start, deadline, objective, reward, and saved-progress
validation into `engine/quest/evaluation.rs`. The parent module keeps quest
definitions, catalogs, and command/event models and re-exports `evaluate_quest`
at the same public path. Event and save serialization are unchanged.

Formatting, locked workspace check, strict Clippy, and all-feature tests pass
(2,084 passed, 11 ignored), including 921 core tests, 651 TUI unit tests, and
all 108 terminal transcripts. Strict Academy and W&W validation report zero
diagnostics; Academy doctor reports `ok`. Guide 23 remains open.

## Guide 23 ruleset validation split — 2026-12-31

Moved ordered cross-catalog validation and travel-check modifier validation
into `ruleset/validation.rs`. The parent retains pack loading, manifest types,
and the same public `validate_ruleset` entrypoint. Diagnostic codes, severity,
and ordering are unchanged; no pack or runtime rules changed.

Formatting, locked workspace check, strict Clippy, and all-feature tests pass
(2,084 passed, 11 ignored), including 381 content tests, 921 core tests, 651
TUI tests, and all 108 terminal transcripts. Strict Academy and W&W validation
report zero diagnostics; Academy doctor reports `ok`. Guide 23 remains open.

## Guide 23 economy module split — 2026-12-31

Moved integer currency arithmetic and price modifiers into
`economy/money.rs`, and shop products, revisioned quotes, and atomic purchase
and sale behavior into `economy/shop.rs`. The facade keeps the established
`economy::*` paths, shared `EconomyError`, and grouped tests. No economy
behavior, serialized shape, or save schema changed.

Eight focused economy tests and the full all-feature workspace suite pass
(2,084 passed, 11 ignored; all 108 transcripts pass). Formatting, locked
workspace check, strict Clippy, strict Academy/W&W validation, and Academy
doctor pass. Guide 23 remains open.

## Guide 23 Heroic Inspiration module split — 2026-12-31

Moved cipher, exam, and investigation check preview, reroll planning, and
replay into named children of `heroic_inspiration.rs`. Shared resource
eligibility, die reroll behavior, scene-choice handling, and the existing
engine-facing paths remain in the parent. Event order, replay checks, and
serialized data are unchanged.

Formatting, locked workspace check, strict all-target/all-feature Clippy, and
all-feature tests pass (2,084 passed, 11 ignored, including all 108 terminal
transcripts). Strict Academy and W&W validation report zero diagnostics;
Academy doctor reports `ok`. Guide 23 remains open.

## Guide 23 scene check modules — 2026-12-31

Moved configured check modifiers and intimidation request planning into
`scene_checks/modifiers.rs`, final exam handling into `exams.rs`, and authored
active/passive, travel, stealth, and secret checks into `resolution.rs`. The
parent preserves its engine-facing paths. No rules, event ordering, or saved
data changed.

Formatting, locked workspace check, strict all-target/all-feature Clippy, and
all-feature tests pass (2,084 passed, 11 ignored, including all 108 terminal
transcripts). Strict Academy and W&W validation report zero diagnostics;
Academy doctor reports `ok`. Guide 23 remains open.

## Guide 23 save migration modules — 2026-12-31

Separated exact published compatibility and campaign-version updates,
configured character-creation draft migration, and idempotent save backfills
into named child modules under `app/save_migrations/`. The parent facade keeps
all application and test paths stable. Migration order, fingerprints, saved
fields, and schema 13 are unchanged.

Formatting, `cargo check --workspace --locked`, strict all-target/all-feature
Clippy, and all-feature workspace tests pass (2,084 passed, 11 ignored),
including all 108 terminal transcripts. Strict Academy and W&W validation
report zero diagnostics, and Academy doctor reports `ok`. Guide 23 and the
workspace production-file audit remain open.

## Guide 23 spellbook cast modules — 2026-12-31

Moved staged cast initialization, target and effect choices, and command
confirmation into separate children under `app/spellbook/casting/`. Spell-list
movement and preparation feedback now live with spellbook options. All 26
moved method bodies match the pre-split source. No App state, key binding,
command order, rule ownership, or save behavior changed.

Formatting, the locked workspace check, strict Clippy, all-feature workspace
tests (2,084 passed, 11 ignored), strict Academy and W&W validation, and Academy
doctor pass. The TUI suite includes all 108 terminal transcripts. Guide 23 and
the workspace production-file audit remain open.

## Guide 23 combat workflow modules — 2026-12-31

Split legal combat-action availability and target selection from pending
reaction choices and dispatch. The two focused children preserve all method
source lines, with only crate-app visibility added to the shared target-name
helper. App state, command order, key bindings, and event serialization are
unchanged.

Formatting, locked workspace check, strict Clippy, all-feature tests (2,084
passed, 11 ignored), Academy and W&W strict validation, and Academy doctor
pass. All 108 terminal transcripts pass. Guide 23 and the production-file
audit remain open.

## Guide 23 creation rendering modules — 2026-12-31

Split character-creation presentation into structured option details, the
stage summary, and selectable/action rows with ability editors. The facade
preserves parent-UI entry points. Rendering method bodies are preserved;
selection validation and draft changes remain in their owners.

Formatting, locked workspace check, strict Clippy, all-feature tests (2,084
passed, 11 ignored), strict Academy and W&W validation, and Academy doctor
pass. All 108 terminal transcripts pass. Guide 23 and the production-file
audit remain open.

## Guide 23 combat renderer audit — 2026-12-31

Reviewed the combat rendering facade and its children. Battle panels, action
labels and lists, reaction prompts, recent updates, and status text already
have focused modules ranging from 144 to 454 lines. No further rendering split
was justified. The production-file audit remains open for the other workspace
modules.

## Guide 23 story rendering modules — 2026-12-31

Split narrative panel, scene art, and detail-grid rendering from action lists
and contextual hints. The story facade preserves entry points used elsewhere
in `ui`. Both children remain read-only, and the original method bodies are
preserved. No command or gameplay state moved into rendering.

Formatting, locked check, strict Clippy, all-feature tests (2,084 passed, 11
ignored), strict Academy and W&W validation, Academy doctor, and all 108
terminal transcripts pass. The Guide 23 production-file audit remains open.

## Guide 13 Incarcerous terminal fixture — 2026-12-31

Added `scripts/prepare-incarcerous-playtest.ps1`. It copies the Academy pack,
updates save fingerprints from the current campaign, adds Incarcerous to the
isolated character, and configures the practice-ring opponent's Strength save.
The default modifier guarantees failure; `-StrengthSaveModifier 20` guarantees
success. The prepared copies pass strict validation and doctor.

Transcript play verified the failed and successful saves. On failure, the
condition lasts into the saved round, the opponent attacks with Disadvantage,
and a resumed Diffindo cast makes its Dexterity save with Disadvantage before
removing the condition. On success, the slot is spent and the condition is not
applied. Interactive 80x24 keyboard review remains open.

## Guide 13 Tarantallegra movement playtest — 2026-12-31

Added `scripts/prepare-tarantallegra-playtest.ps1`, which reuses the isolated
Academy duel setup and configures the practice-ring opponent for a deterministic
spell hit and selectable Wisdom-save outcome. Strict validation and doctor
pass. Failure transcript spends 30 feet of movement at unchanged separation,
then makes one Wisdom save using the target's action without an attack. The
one-round dance marker expires, while the longer condition survives resume;
later responses do not spend movement dancing again. Success transcript ends
the condition on the action save. Interactive 80x24 keyboard review remains
open.

## Guide 13 Impedimenta terminal playtest — 2026-12-31

Added `scripts/prepare-impedimenta-playtest.ps1` with configurable Wisdom-save
outcomes. Strict Academy validation and doctor pass. Failure transcript play
records the initial failed Wisdom save, the opponent response, and its failed
end-of-turn save. Impedimenta remains active across resume and after another
failed end-of-turn save. The target AC shown in the resumed attack is reduced
from 12 to 10. A successful initial save spends the third-level slot without
applying the condition. Successful end-of-turn removal and live interactive
80x24 keyboard review remain open.

## Guide 13 Infirma Cerebra playtest — 2026-12-31

Added `scripts/prepare-infirma-cerebra-playtest.ps1`, which prepares an
Infirma Cerebra attack plus Incarcerous as the first-save follow-up. Strict
Academy validation and doctor pass. The level-five hit transcript deals two
d6 and applies the short penalty condition; after resume, the Incarcerous
Strength save records a separate d4 penalty and consumes it. A second save has
no penalty. The AC-30 fixture misses and applies no condition. Level 11/17
scaling and live interactive 80x24 keyboard review remain open.

## Guide 13 Obscuro transcript playtest — 2026-12-31

Added `scripts/prepare-obscuro-playtest.ps1`, which prepares a visible duel
target and configurable Dexterity-save outcome. Strict Academy validation and
doctor pass. The failure transcript applies Obscuro Blindfold, then records
the opponent spending its response to remove the condition without attacking.
The success transcript applies no condition and the opponent attack resolves.
Because this action batch removes the failed-save condition before another
attack, it cannot expose a separate attack roll with the blindfold modifiers.
Live interactive 80x24 keyboard review remains open.

## Guide 13 Colloshoo transcript playtest — 2026-12-31

Added `scripts/prepare-colloshoo-playtest.ps1` to prepare a shoe-wearing duel
target and configurable Dexterity and Strength-check outcomes. Strict Academy
validation and doctor pass for four isolated variants. A failed Dexterity save
totals -2 against DC 10, applies Colloshoo and Prone, and the failed Strength
escape check spends the response without an attack. Both conditions survive
quit/resume; Colloshoo has 9 rounds remaining. A successful Strength check
removes Colloshoo, and the no-check variant removes it by action. A successful
Dexterity save applies no condition and allows the opponent attack. Live
interactive 80x24 keyboard review remains open.

## Guide 13 Accelerated Recovery terminal playtest — 2026-12-31

Added `scripts/prepare-accelerated-recovery-playtest.ps1`. Strict validation
and doctor pass. In the transcript terminal, level 6 records the Healing
School's Accelerated Recovery feature. A 3rd-level Incendio lowers the partner
from 40 to 24 HP; 1st-level Episkey records `2d4 + 3` and heals to 30. A fresh
run with a 2nd-level slot records `3d4 + 4` and heals to 32. A separate
full-HP cast records the +3 modifier and leaves the target at 40/40. Quit and
resume restores round 2, partner HP, and Episkey in the spellbook. The focused
transcript diagnostic test passes. Live interactive 80x24 keyboard review
remains open.

## Guide 13 Monster Hunting transcript recheck — 2026-12-31

Ran `scripts/prepare-monster-hunting-playtest.ps1` into a fresh isolated
Academy copy. Studying and marking the mooncalf emitted the ten-minute clock
event. Following it recorded a Wisdom check with Advantage: 18 kept over 6,
modifier -1, total 17 against DC 12, with the authored northeast 20-foot
observation. After quitting and resuming the same copy, recall recorded
Intelligence with Advantage: 19 kept over 5, modifier +2, total 21 against DC
12. Hunted and tracking state remained in the save. Strict validation reports
zero warnings and errors; `doctor` reports `ok`. This rerun used transcript
input; the earlier interactive 80x24 route and Memories resume are documented
in the Phase 5.3 tasklist and review ledger. No new D&D rules material was
used.

## Guide 13 Target Practice transcript playtest — 2026-12-31

Added `scripts/prepare-target-practice-playtest.ps1` to grant the feature in
an isolated Academy save and use the known Devicto spell in the practice-ring
duel. The baseline fixture without Target Practice records a +2 spell attack
modifier. With Target Practice and Dexterity 16 (+3), the attack modifier is
+4, including the feature's +2 rounded-up bonus; the recorded d20 roll of 18
totals 22 against AC 12. Quit/resume preserves the attack event and the
character sheet shows Target Practice and Dexterity +3. Strict Academy
validation reports zero warnings and errors; `doctor` reports `ok`. This
fixture seeds the feature directly, so the normal level-up selection path and
live interactive keyboard review remain open. No new D&D source material was
used.

## Guide 13 Phoenix Song check playtest — 2026-12-31

Added `scripts/fixtures/phoenix-song-checks.ron` and
`scripts/prepare-phoenix-song-playtest.ps1`. The script prepares the same four
typed Charisma (Persuasion) checks in an isolated Academy copy, with an option
to omit Phoenix Song for a baseline. In the feature fixture, the feature and
its Persuasion proficiency are seeded directly. The `EasePain` and
`MaintainComposure` checks roll with Advantage and modifier +2; the tagged
Disadvantage check resolves as Normal, while the untagged check remains Normal.
The no-feature baseline leaves Persuasion at -1, rolls the two tagged checks
normally, retains Disadvantage on the pressured check, and leaves the untagged
check normal. Quit/resume restores the check events; the character sheet shows
Persuasion +2 and Phoenix Song. The focused core test
`phoenix_song_grants_persuasion_and_tagged_charisma_advantage` passes. Strict
validation reports zero warnings and errors and `doctor` reports `ok` for both
fixtures. Level-up selection and live interactive keyboard review remain open.
No D&D source material was used.

## Guide 13 Folio Bruti transcript playtest — 2026-12-31

Added `scripts/fixtures/folio-bruti-checks.ron` and
`scripts/prepare-folio-bruti-playtest.ps1`. The script prepares isolated Academy
copies for Folio Bruti, a no-feature baseline, and an untrained Magical
Creatures case. The checks compare Intelligence and Wisdom Magical Creatures
rolls with a proficient Investigation control. With Folio Bruti, the modifiers
were +7, +4, and +5. Without the feature they were +5, +2, and +5. Without
Magical Creatures proficiency, the two Magical Creatures modifiers were +2 and
-1. The deterministic d20 rolls were 18, 6, and 5 in each fixture.

After quit/resume, the Character screen still listed Folio Bruti, Investigation
+5, and Magical Creatures +2 from its ordinary Wisdom proficiency. The focused
core test `folio_bruti_adds_intelligence_only_to_proficient_magical_creatures_checks`
passed. Strict validation reported zero warnings and errors, and `doctor`
reported `ok` for all three fixtures. The feature and proficiencies are seeded
directly in these disposable saves, so normal level-up selection and live
interactive keyboard review remain open. No new D&D source material was used.

## Guide 13 Dark Traces transcript playtest — 2026-12-31

Added `scripts/fixtures/dark-traces-checks.ron` and
`scripts/prepare-dark-traces-playtest.ps1`. The isolated Academy feature fixture
checks Investigation, Insight, and Perception against the `DetectDarkMagic` or
`DetectDarkWizard` tags, then checks Persuasion with a detection tag and
Investigation with an unrelated tag. The three matching checks rolled with
Advantage; both controls stayed Normal. In the no-feature baseline all five
checks stayed Normal. The Character screen after quit/resume still listed Dark
Traces. The focused core test
`dark_traces_grants_advantage_for_tagged_detection_checks_by_skill` passed.
Strict validation reported zero warnings and errors, and `doctor` reported
`ok` for both fixtures. The feature is seeded directly in the disposable save,
so normal level-up selection and live interactive keyboard review remain open.
No new D&D source material was used.

## Guide 13 Survivalist record reconciliation — 2026-12-31

The Phase 6 Survivalist summary and the initial Phase 5.3 item still described
terrain travel, watch protection, and Hit Die rerolls as unsupported. Later
Phase 5.3 entries and the continuation guide already record those features and
their terminal playchecks. The remaining system gap is shared group short-rest
processing. The level-10 Herbology-or-Survival and Expertise sequence has a
focused TUI test for its conditional requirements and candidate filtering, but
there is no documented terminal transcript through the normal level-up flow.
The tasklists now distinguish that playcheck from the completed Survivalist
travel, watch, and Hit Die work. No gameplay code changed in this reconciliation.
