# Review ledger

## Item command protocol module — 2026-12-31

Moved `ItemCommand` and `ItemEvent` into
`storyforge-core/src/item_command/protocol.rs`; handler and replay logic remain
in `item_command.rs`. Both existing re-export paths and the serialized event
shape are preserved, with no save schema change. Twelve focused item-command
tests pass, including event serialization round trip. Formatting, locked
workspace check, strict Clippy, and the all-feature suite pass, including all
108 terminal transcripts. Strict Academy and W&W validation are clean, and
Academy doctor reports `ok`.

## Relationship runtime module — 2026-12-31

Moved relationship catalog validation, command planning, state application,
visible-aura construction, and the event-to-command adapter into
`storyforge-core/src/relationship/runtime.rs`. Saved state and command/event
types retain their existing module paths, and gift/milestone modules remain
independent. Nine focused relationship tests pass, alongside formatting,
locked workspace check, strict Clippy, and all-feature workspace tests
(2,076 passed, 11 ignored, all 108 terminal transcripts passed). Strict
Academy and W&W validation are clean; Academy doctor reports `ok`.

## Crafting protocol module — 2026-12-31

Moved the serializable `CraftingCommand` and `CraftingEvent` types and typed
`CraftingError` into `storyforge-core/src/crafting/protocol.rs`. The root
crafting module re-exports them through the established public paths; variant
and field shapes are unchanged. Ten focused crafting tests pass, as do
formatting, locked workspace check, strict Clippy, and the all-feature suite
(2,076 passed, 11 ignored, all 108 transcript tests passed). Strict Academy
and W&W validation are clean and Academy doctor reports `ok`.

## Character aggregate legacy migration module — 2026-12-31

Moved legacy `PlayerCharacter` conversion and optional ruleset-option
application into `storyforge-core/src/character_model/migration.rs`. The
existing `CharacterAggregate` method paths, lossless `legacy.*` projection,
and migration tests remain intact. No rules, serialized fields, or save schema
changed. The focused 16-test character-model run, locked workspace check,
strict Clippy, and all-feature workspace suite pass (2,076 passed, 11
ignored, including all 108 terminal transcripts). Strict Academy and W&W
validation report zero diagnostics, and Academy doctor reports `ok`.

## Optional campaign catalog loader module — 2026-12-31

Moved optional campaign file readers for progression, social, school, puzzle,
exam, loot, shop, and recipe catalogs from `loader.rs` into
`loader/catalogs.rs`. The campaign coordinator retains deterministic load
order, scene and market discovery, source-path collection, and fingerprint
assembly. Public loader and `LoadedCampaign` APIs remain unchanged; no content
format, save field, or schema changed.

The content crate's 380 unit and 11 integration tests pass. Formatting, locked
workspace check, strict all-target/all-feature Clippy, and the full all-feature
workspace suite pass (2,076 passed, 10 ignored, including 108 terminal
transcripts). Strict Academy and W&W validation report zero warnings/errors;
Academy doctor reports `ok`.

## TUI headless route module — 2026-12-31

Moved the CLI's deterministic victory, escape, and defeat route fixtures into
`storyforge-tui/src/headless.rs`. `main.rs` retains Clap parsing and dispatch;
the module owns fixture setup, authored-choice conversion, and its
serialization checkpoint. The shared fixture character stays re-exported at
the existing crate path for simulation and TUI test setup. No runtime behavior,
RNG behavior, save shape, content version, or save schema changed.

The three headless checkpoint/resume unit tests pass, and all three CLI routes
return their expected outcomes. `cargo fmt --all --check`, locked workspace
check, strict all-target/all-feature Clippy, and the full all-feature workspace
suite pass, including 108 terminal transcripts. Strict Academy and W&W
validation report zero warnings/errors; Academy doctor reports `ok`.

## Phase 5.3 Foresight before added-opponent movement saves — 2026-12-31

Additional opponents now pause for Foresight before authored movement-triggered
condition saves. The prompt retains the trigger, active-condition index, save
inputs, and any penalty roll already made. A stored or ordinary roll applies
the same movement-save event and failure effects. Later movement triggers and
the action phase resume without moving the opponent again. Replay uses a
serde-defaulted movement cursor and a completion event; save schema 13 and
content fingerprints remain unchanged.

Core regressions cover stored and normal rolls, failure condition and damage,
two sequential triggers, replay, save/reload, and compatibility with older
serialized prompts. The TUI regression covers the visible choice and resume.
The 80x24 terminal route reopened the saved Locomotor Mortis prompt; `j`, then
`1` used the stored 20, passed the save, and advanced to round 2. Its saved
event history contained exactly one opponent move and the movement-effects
completion event.

`cargo fmt --all --check`, `cargo check --workspace --locked`, strict Clippy,
and `cargo test --workspace --all-features --locked` pass. TUI unit and terminal
transcript suites report 650 and 108 passing tests. Strict Academy, standalone
W&W, local D&D 2014/2024 rulesets, and both Wizard campaigns report zero
warnings or errors; Academy doctor reports `ok`. This slice used the local W&W
guide only; the user will provide D&D 2014/2024 sourcebooks later.

## Phase 5.2 Foresight — 2026-12-29

Added SRD 5.2.1 Foresight to standalone and embedded 2024 catalogs and the
Wizard spell grant. It grants typed Advantage for attacks, all six ability
checks, and saves, and incoming attacks have Disadvantage. A core regression
checks cancellation across multiple save-roll sources. The self-targeting
level-17 terminal test casts with a ninth-level slot, saves, and resumes with
the eight-hour condition active. Exact `.1.60` / `.1.56` / `.1.26` migration
predecessors are registered; schema 12 is unchanged. Eligible spell counts
remain 38 at levels 17–20, leaving deficits of two choices at level 18 and six
at level 20. The isolated terminal cast spent slot 9 and resumed in round 2
with 4,799 rounds remaining. Formatting, locked check, strict Clippy, and the
all-feature workspace suite pass, including the Windows accessibility snapshot
and all 107 terminal transcripts. Strict Academy, Wands & Wizards, D&D 2014/2024,
Wizard campaign, and fixture validation report zero diagnostics; Academy and
Wizard doctor report `ok`.

## Phase 5.2 Darkness overlapping light area — 2026-12-30

The previous Darkness dispel check required the light-emitting combatant to
sit inside the new area. It now checks overlap between the area radius and the
emitter's authored bright-plus-dim reach, so a source outside can still be
dispelled. Light conditions above the authored level-two threshold remain
active. The duel uses its one-dimensional encounter axis and treats cone reach
symmetrically because it does not persist facing. Object-centered targeting and
opaque coverings are implemented in the follow-up recorded below.

Core tests cover overlap from a 40-foot source, the 50-foot non-overlap edge,
the level-three exception, event replay, and state serialization. The TUI
spellbook test casts Darkness at the player with the light source on the
outside opponent, saves, and resumes with the area active and source condition
removed. The documented disposable-campaign terminal playtest also casts
Darkness, spends its slot, and resumes with the area active. Content releases
are standalone SRD `.1.67`, embedded Wizard `.1.63`,
and campaign `.1.33`, with exact `.1.66`, `.1.62`, and `.1.32` predecessors;
save schema 12 is unchanged. Current fingerprints are standalone
`f161e7208b851a749ed25189403b0253fa24a79014ce93d196f097c9b03e206d`, embedded
`0b36225a798237b3c89853396f9551784cea1a1da2d243899fc5fa09b4c627cb`, and
campaign `672cc3a966128b8cfe1485768749f718228c8e968f2a8f0eaaff7bf8059795b7`.
Formatting, locked check, strict Clippy, and the all-feature workspace suite
pass, including 627 TUI unit tests and all 107 terminal transcripts. All 12
campaigns and three rulesets pass strict validation with zero diagnostics;
Academy and Wizard doctor report `ok`.

## Phase 6 Protego Totalum barrier — 2026-12-30

Protego Totalum from W&W page 84 creates a fixed, concentration-bound 10-foot
barrier around the caster for ten duel rounds. It blocks attacks and spells
through base level 5 from outside; slots above level 6 raise the ceiling by
one. Upcasting a lower-level spell does not bypass the barrier. Outside area
casts filter protected creatures from their target snapshot. Omnifracto from
page 82 removes the ward when its chosen target is inside it. The existing
one-opponent duel uses a line-distance model and does not include object
geometry or a complete battlefield map.

Both W&W catalogs validate. Six core tests cover attack and spell blocking,
upcasting, area filtering, replay, and a save round trip. The content test
checks both catalogs, and three TUI tests cover spellbook casts, hostile spell
blocking, and saves before and after the dispel. Standalone W&W `.228` and
`.229` fingerprints are
`630fab6cbfb332e53f279247fa0aa3f0d10ca892589a6ad2773ed40fda9cf8ff` and
`42278115e32fa2d96126da0287dfd83a47d971d09c9a68448487eba7c0b276c0`.
Academy `.243` migration accepts only predecessor fingerprints
`9bb737c86300e826a7b79edd619167f5f3da8b5602b3e52ef7ba8bf0397c5fba` and
`96c77f1d6b9f804f990fcf27bd95367ea389aad9cc8c9c372d29828a294bbd16` before
upgrading to `.244` / campaign `.228`. Save schema 12 remains current.

In the isolated transcript playthrough, Protego Totalum blocked the Rain
Wraith's round-two Impedimenta and saved the barrier. After resume, Tab changed
Omnifracto's target to Mira and the spell removed the ward. Impedimenta then
resolved again; Mira saved, and another resume opened round 3. Academy and
standalone W&W strict validation pass. The full workspace suite passed with
630 TUI unit tests and 107 terminal transcripts; formatting, the locked
workspace check, and strict Clippy passed. Academy and the isolated fixture's
`doctor` checks report `ok`.

Source: [SRD 5.2.1, Darkness (page
122)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=122).

## Phase 5.2 2024 Fighter Tactical Shift — 2026-12-30

Added the typed Fighter Tactical Shift feature at class level 5 to the
standalone 2024 SRD and both embedded 2024 catalogs. Using the same class's
Second Wind grants half of effective Speed as a separate saved movement pool.
Ordinary movement is spent first; replay validates the bonus movement and turn
advance clears its remainder. Old saves default to zero and schema 12 remains
unchanged. Feature and resource references are content-validated.

Exact standalone `.1.68` → `.1.69`, Wizard embedded `.1.64` → `.1.65`, Wizard
campaign `.1.34` → `.1.35`, Fighter ruleset `.1.47` → `.1.48`, and Fighter
campaign `.1.0` → `.1.1` mappings are covered by migration tests. The long SRD
fingerprint ledger was split by edition into focused modules.

The focused core/content regressions pass. The isolated terminal playthrough
moved 30 feet, used Second Wind, saved and reopened with 15 extra feet, and
spent the remaining movement. `cargo fmt --all --check`, locked workspace
check, strict Clippy, and the full all-feature suite pass (2,032 passed, three
ignored; 632 TUI unit tests and 107 terminal transcripts). All 12 campaigns and
three rulesets pass strict validation with zero diagnostics; Academy, Wizard,
Fighter, and the isolated fixture pass doctor. Opportunity Attack resolution
is not implemented in the one-opponent fixture, so Tactical Shift's exception
remains unobservable there.

## 2024 Wizard spellbook terminal playthroughs — 2026-12-29

The five level-13 spell fixtures were played through the public line-oriented
terminal and resumed from their isolated saves. Chill Touch hit at 5 feet for
three d10 at character level 15. Disintegrate, Circle of Death, and Sunbeam
spent sixth-level slots and resolved their failed-save or area effects;
Finger of Death's failed Constitution save and seventh-level slot spend were
verified in the earlier route. Each resumed duel returned in round 2 with its
spellbook available. Level-14 through level-20 natural progression remains
open.

## Spell application replay modules — 2026-12-22

Typed spell replay is separated by effect family. The dispatcher preserves the
existing snapshot checks and recursive application order. No save fields or
content formats changed.

## Magic rules modules — 2026-12-22

Casting, scaling, profiles, costs, validation, replay, and serialized models
now have separate modules. The public magic interface and saved formats remain
unchanged.

## Character creation modules — 2026-12-22

Legacy commands, configured choices, replay, and completion are separated.
The public creation entry points and serialized draft remain unchanged.

## Core rules definitions split — 2026-12-22

The core rules definitions now live in modules named for their responsibilities.
The root preserves the public exports and the existing test fixtures. The
split leaves content formats, spell validation, and sheet behavior unchanged.

## Langlock casting checks — 2026-12-22

Langlock uses the shared casting ability, condition, armor, and exhaustion
checks. Foresight can replace the interruption roll. Older saved interruptions
retain their historical unmodified check through the defaulted snapshot flag.
The same resolver continues to handle dispels and Reparifarge.

The transcript now lists pending hostile-spell reactions in menu order. An
isolated Academy route cast Langlock while Befuddlement was active, recorded
Disadvantage, and resumed the resulting duel. Focused tests cover forged
rolls, legacy snapshots, and Foresight. All 1,765 workspace tests, formatting,
locked checks, strict Clippy, strict pack validation, and campaign doctors
passed.

## Individual short-rest Hit Dice — 2026-12-21

The terminal commits each Hit Die as it is rolled. The player can inspect
healing and spend another die while eligible. The unfinished rest is saved,
and other gameplay waits until the rest is completed. Time and other
short-rest recovery resolve once at completion.

The optional saved count defaults to absent for older saves. The existing
bulk command remains compatible. Tests cover replay, rejection, save resume,
and the 2014 and 2024 Wizard terminal routes.

## Boss action changes — 2026-12-21

Boss phases can add and remove actions from the previous phase's action set.
An explicit action list replaces that set before changes apply. A boss that
uses changes retains the effective actions in its battlefield save. Existing
bosses retain their phase-specific action lists and unrestricted defaults.

The action changes require an AI profile. Validation rejects empty changes,
duplicates, and actions listed for both addition and removal. Tests cover
replay, a save between phases, and the isolated Courtyard drill. Older saves
default the optional action state to absent.

## Companion conversations before arc transitions — 2026-12-21

An authored conversation can open when a player previews its destination arc.
The offer is available in the safe scene while that preview remains open.
Cancelling the preview invalidates it. A started conversation can satisfy a
transition condition, and the player can return to the safe scene and preview
again to refresh the blockers.

Content validation checks that the destination has a preceding arc. Core tests
cover cancellation, replay, and save resume. The isolated Three Watches
playtest exercises the terminal route.

## Tactical AI reaches named zones — 2026-12-20

An authored ReachZone goal selects legal movement toward a named interval.
Movement respects speed, conditions, creature clearance, and boss action
restrictions. The duel stays on its current side of the player. A selected move
uses the opponent's action, and movement-triggered saves still apply. Encounters
without zone goals retain their existing automatic approach.

Validation rejects missing or unknown zone targets. Tests cover scoring,
movement, replay, altered events, and resume. The isolated Observatory
playtest makes the keeper move to the dais.

Zone control also scores actions taken while the opponent holds an uncontested
zone. A player in the same zone removes that contribution. The Observatory
playtest supports a separate control-goal fixture.

## Boss condition clearing — 2026-12-20

A boss phase can explicitly clear a named condition from the opponent on
entry. Other conditions and the player's conditions remain in place. The
ruleset must define the condition. Replay checks the entered phase and rejects
repeated or forged entry effects. Existing phases retain their current behavior.
The effect and event are additive variants. Existing saves need no new fields
or migration. The isolated courtyard drill exercises a poisoned sentinel.

## Inventory weight limits

Rulesets can enable weight limits by providing a complete item-weight map in
half pounds. Acquisitions use the active character's derived carrying limit.
Slot limits and required quest rewards retain their existing behavior. Item
replay checks the same limit, and the inventory screen shows the current weight.
Weights cover runtime inventory profiles. Starting-kit descriptions remain
separate until their items have runtime inventory profiles.

An isolated Academy fixture assigns a 100 lb training kit for the playtest.
The terminal bought one kit, rejected the second, and resumed with one kit.
The bundled packs and save schema remain unchanged.
All 1,238 workspace tests, formatting, locked checks, strict Clippy, strict
Academy and W&W validation, and Academy doctor pass.

## Lycanthropy transformation

The W&W feat is selectable. Full-moon nights project Chaotic Evil alignment and
place gameplay decisions under Headmaster control. The terminal identifies this
mode and records Headmaster choices. Waiting and resting stop at a transformation
boundary, with no rest benefits on interruption. Recovery continues after sunrise.
Exact Academy `.174` saves upgrade to `.175` with schema 11 unchanged.
The isolated 80x24 terminal run reached sunset, resumed under Headmaster
control, and returned control at sunrise. All 1,235 workspace tests, formatting,
locked checks, strict Clippy, strict validations, and Academy doctor pass.
Doctor reports ruleset `c95ec0a6d9aaf65cad415fbbf409d11a41ccbdac8b0ed3775baf0492eb4ade08`
and campaign `01ef83ea5540f89fc70bc6c482777a1f67a996f3f771d0ebc5d81965b88bc931`.

## Lycanthropy recovery

The W&W catalogs now define the recovery penalty as a typed feature effect.
Recovery begins at sunset and ends at midnight after the third following day.
The effective sheet and saving throws use the penalty, and long rests only
remove stored exhaustion. Clock changes clamp hit points to the new maximum.
The feat remains outside default creation until transformation control is ready.
Exact Academy `.173` saves upgrade to `.174` with schema 11 unchanged.

All 1,232 workspace tests, formatting, locked check, strict Clippy, strict
Academy and W&W validation, and Academy doctor pass. The current Academy
fingerprints are `eba44e5a33166580a838cfce41e29fa1c854afbeb55becc36cc17f4fbc059c8d`
and `6e290912f422b710ce287b9fc3a92d17cdfdf916775792945c620d528f3d0a36`.

## Full-moon calendar

Campaigns can configure the cycle length, full-moon day, sunset, and sunrise.
The Academy uses an illustrative 28-day cycle. The planner shows the active or
next night, and the calendar is restored with the world installation on migration.
Full-moon transformation and recovery penalties remain open. Exact Academy
`.172` saves upgrade to `.173` with schema 11 unchanged.

All 1,225 workspace tests, formatting, locked check, strict Clippy, strict
Academy and W&W validation, and Academy doctor pass. The current Academy
fingerprints are `3b9159c2893470bdae56bf09ac317b33182e55c6c9a0ce000dfd6c45d2a7b63a`
and `6629d4562a47604d41bfcd132616f74301fc5c5fd04e828bb2c68601713a5efa`.

## Lycanthropy benefits

W&W PDF pages 54–55 define capped Strength and Constitution increases and
Advantage on smell-based Perception checks. Both catalogs include the typed
benefits. The feat remains outside the default creation choices until the
full-moon transformation and recovery penalties are supported. An opt-in
terminal fixture checks the benefit and resume. Exact Academy `.171` saves
upgrade to `.172` with schema 11 unchanged.

All 1,220 workspace tests, formatting, locked check, strict Clippy, strict
Academy and W&W validation, and Academy doctor pass. The current Academy
fingerprints are `12c5bf5cd2725b4b76252d38c508c2f61fef37db5fa424b5c77890c9ea0a5047`
and `96605017f17697beaa978327ab382e3c7b6e5bddf679df5620648ce3d6ae40cf`.

## Martial Artist Disarm

The held-object profile can link to an inventory item. Martial Artist Disarm
uses a grapple contest and offers a drop or a transfer on success. Taking the
item ends the grapple and removes linked restraints. Capacity and item profiles
are checked before the roll. Replay checks the complete transfer batch.

The isolated terminal route resumes a grapple and takes the echo's Ward Pin.
Exact Academy `.170` saves upgrade to `.171` with schema 11 unchanged.

All 1,216 workspace tests, formatting, locked check, strict Clippy, strict
Academy and W&W validation, and Academy doctor pass. The current Academy
fingerprints are `a9fce4d596d3e02d96b70c2caa742a299c4b3e205edb1de2b3210b6a81ce30d9`
and `3efa20f5b2c62615647cdbc3285d136392f848fe5d1ec77b7693efbdcae2993c`.

## Martial Artist Takedown

Takedown uses a grapple contest while the character holds the opponent.
Success makes one unarmed strike and applies Prone even if the strike misses.
Failed contests make no strike. Replay checks the contest, damage, and
condition. The isolated terminal route resumes into Takedown and Pin.

Exact Academy `.169` saves upgrade to `.170` with schema 11 unchanged.
Disarm remains open.

All 1,211 workspace tests, formatting, locked check, strict Clippy, strict
Academy and W&W validation, and Academy doctor pass. The current Academy
fingerprints are `1d175d5406ff50ff2e039c8075884bfff1115e801a5d7c4a2eaebb50e833571e`
and `5ac571a9baee6d7830bb0be959740446c30b5ef73cd82be7a4dc576df4425033`.

## Martial Artist Pin

Pin spends an action on a second grapple contest. Success applies the
ruleset's linked restraint to both participants. Releasing the grapple or
the opponent's successful escape removes both restraints. The isolated
terminal route covers Pin, resume, and release. Core tests cover failed
contests and forged replay results.

Exact Academy `.168` saves upgrade to `.169` with schema 11 unchanged.
Takedown and Disarm remain open.

All 1,208 workspace tests, formatting, locked check, strict Clippy, strict
Academy and W&W validation, and Academy doctor pass. The current Academy
fingerprints are `6637e1f9fa2f5a4ec6dc327b85588ff7f5e2a3c3823e4e95ad6b7b3e395669d8`
and `f9bfaca028874ac727e98c0cc3275916c6a81685b1a87fd7e1b9656b61940c88`.

## Martial Artist bonus-action grapple

A successful unarmed strike offers a grapple before the enemy responds when
the feature, target, and bonus action are available. The player can accept or
end the turn. The pending choice survives a save and resume. Core replays the
offer and choice and rejects other commands while the choice is pending.
The exact Academy `.167` fingerprints migrate to `.168`, and schema 11 stays
current. Pin, Takedown, and Disarm remain open.

All 1,204 workspace tests, formatting, locked check, strict Clippy, strict
Academy and W&W validation, and Academy doctor pass. The current Academy
fingerprints are `9f322cf3009957d92c8811af476abbb03966d27bc93096239e85192cd7272923`
and `592f9822b3f16c61fed6505c6c5e3ae7c6f0e497ceb1ba71c9f613679f744f74`.

## Martial Artist grapple advantage

The typed feature grants the player Advantage on attacks against an opponent
grappled by the player. Other sources of the Grappled condition do not qualify.
Disadvantage cancels the Advantage. The isolated terminal route checks a grapple,
resume, and an advantaged strike. The exact Academy `.166` fingerprints
migrate to `.167`; save schema 11 remains current. Bonus-action grappling and
the three maneuvers remain open.

All 1,202 workspace tests, formatting, locked check, strict Clippy, strict
Academy and W&W validation, and Academy doctor pass. The current Academy
fingerprints are `7905b8ce36559f0b414b19cada00cfe5d025cf35b881604cd0bf1c64e0bde9b2`
and `3cd33a01689ada4c5cb6c0d7ed25e518e09c423ccaf125de11d7edc61dfd0643`.

## Martial Artist unarmed damage

W&W PDF page 55 grants a d6 for unarmed strikes. Both catalogs expose the
feat and grant a typed damage die. Core rolls on a hit, doubles the dice on
a critical hit, and checks the roll during replay. Other unarmed damage
bonuses remain applicable. The exact Academy `.165` fingerprints migrate to
`.166`, with save schema 11 unchanged. The isolated terminal test creates the
character, resumes, and strikes a practice target. Grapple follow-ups and
maneuvers remain open.

All 1,199 workspace tests, formatting, locked check, strict Clippy, strict
Academy and W&W validation, and Academy doctor pass. The current Academy
fingerprints are `58f963e108d6f5d7587b7532cd7961ef379504899640248ee4e6f86914b6f306`
and `aff1d913a73e6793b5795c988530d6062cadc0f99dd4529659b425b9e3930f40`.

## Impedimenta hostile spell delay

Hostile encounter spells now use the same casting-delay check as player
spells. A delayed spell completes on the next enemy turn if the enemy can
act. A missed completion expires. The saved pending cast preserves the
original verbal-save outcome and allows normal reactions on completion.
Focused tests cover both rolls, replay, expiry, deflection, and a verbal save
that ends before completion. An isolated Academy terminal fixture exercises
the enemy delay and resume path. Save schema 11 remains current.

## Impedimenta player spell delay

Academy 0.1.153 records the d20 casting check for action spells while
Impedimenta is active. A roll of 11 or higher spends the resources and defers
the effects until the player's next turn. Completion consumes that turn's
action. Choosing another action lets the spell expire. Pending casts survive
save and resume. Hostile encounter casting remains open.

All 1,190 workspace tests pass, including the Academy terminal completion
playthrough, replay, resource accounting, expiry, and the exact .164 save
upgrade. Formatting, locked check, strict Clippy, strict Academy and W&W
validation, and Academy doctor pass. The save schema remains 11. The doctor
reports ruleset fingerprint `728cf22a949e702a7165bfb5cf147ce0281ae02a4bb8691e52b371acf02e421d`
and campaign fingerprint `62f5e31a0dce229c977c61bdf41105c2ec3fd889f80a55f8900eeaaf9ba41e3a`.

## Impedimenta attack limit

Academy 0.1.152 limits attack actions and multi-attack spells to one attack
while Impedimenta is active. The authored spell record retains its full
effects, and replay derives the same permitted attack plan. Focused tests
cover upcast Sagittario, Extra Attack, replay, and the exact 0.1.151 save
migration. Delayed casting remains open.

## Impedimenta action economy

Academy 0.1.151 applies the action or bonus action restriction through a
typed condition tag. Action spells and combat actions are rejected after a
bonus action. Movement and concentration release remain available, and End
turn advances the duel. The exact 0.1.150 save fingerprints migrate to the
new release. The one-attack limit and delayed casting remain open.

## Wands & Wizards reaction blocking

Academy 0.1.150 includes an Impedimenta practice echo. Devicto and Impedimenta
share a typed reaction restriction. The player cannot use a reaction while it
is active. The existing one-opponent duel resolves duration at round boundaries.
Impedimenta's action and bonus action restriction and delayed casting remain
open. Hostile condition effects now
capture the caster's authored save DC, including on replay. Exact Academy
0.1.149 saves migrate to the current release. Tests cover reaction expiry,
condition snapshot validation, content, and terminal resume.

## Wands & Wizards cover and Remarkable Aim

Academy 0.1.149 exposes a covered practice lane. The ranged spell feat ignores
half cover and reduces three-quarters cover to half cover. Other attacks and
Dexterity saves retain their cover bonuses. The exact Academy 0.1.148 save
fingerprints migrate to the new release. Core replay, content validation,
and terminal resume tests cover both feat and ordinary attacks.

The shared cover bonuses follow the [2014 basic rules](https://www.dndbeyond.com/sources/dnd/basic-rules-2014/combat).

## Living world and deeper tactics

The Observatory's quiet approach now rolls against detection and routes to
three openings. An undetected approach retains ledge cover, a partial approach
has cover at the entry position, and detection leads to the open floor. Tests
cover the margin boundaries, seeded routes, replay, invalid destinations, and
the exact 0.1.0 to 0.1.1 save migration. The campaign README describes the
terminal playtest.

Boss definitions also support explicit priorities. When several phases are
ready, the lowest priority value enters first and the stable ID breaks ties.
Each prioritized phase enters once, including after a save and resume. Ordered
definitions retain their earlier behavior. Focused tests cover ties, replay,
resume, and rejection of mixed priority styles.

Observatory 0.1.2 adds authored AI goals for the ritual, damage, and resource
use. The duel scores legal actions using public information and records each
goal's contribution. Tests cover conditional goals and the terminal log.
The exact 0.1.0 and 0.1.1 Observatory saves migrate to 0.1.2. Further movement,
zone control, escape, and surrender candidates remain open.

Guides 24–27 use the shared world clock. Regional effects are applied in core
and validated against campaign references. Companion assignments retain their
return time and deliver authored rewards after arrival. The regional and
companion fixtures remain separate from the Academy baseline.

Guide 28 adds named intervals with explicit visibility, a timed opposing
objective, and temporary helpers. The Shattered Observatory combines these
with the existing reaction, morale, and boss systems. Its simulation uses the
same command handler as terminal play.

The workspace suite covers calendar skips and resume, evidence-based rumor
disproof, regional control and replay, and companion return after time skips.
Terminal transcripts verify the living-world, regional, companion, and
observatory fixtures, including observatory victory, ritual defeat, stealth,
and helper resume. A focused transcript also verifies surrender terms,
acceptance, and refusal after resuming. All 1,165 baseline tests, formatting, locked checks, strict Clippy,
strict fixture and ruleset validation, and the Academy doctor pass. The
objective-first simulation won 1,000 of 1,000 runs in two rounds each. Its
results apply to that policy. Remaining boss and AI requirements remain open
in [the tasklist](tasklists/guide-24-28.md).

## 2024 Wizard Arcane Recovery — 2026-12-19

SRD 5.2.1 page 78 allows a Wizard to recover expended slots after a short
rest. The combined slot levels cannot exceed half the Wizard level, rounded
up, and each slot must be level 5 or lower. The feature refreshes on a long
rest. The ruleset declares the resource and budget, and core validates the
selection and complete rest during execution and replay. The terminal stages
the choice before spending the feature.

The exact 2024 SRD 0.1.6 fingerprint migrates to 0.1.7. Existing Wizard saves
receive the feature and its resource once, while an existing spent use stays
spent. Save schema 11 remains current. The new ruleset fingerprint is
`d593a85d2afe8798084e3686c0e9cdcc9dc02914629b064525f1a33f0bea62fa`.
Focused tests cover budget limits, unavailable slots, unsafe rest, replay,
terminal selection, validation, and migration. All 1,054 workspace tests pass.
Formatting, locked check, strict Clippy, strict pack validations, and Academy
doctor pass. An isolated 80x24 run migrated a 0.1.6 save, cast Magic Missile
twice, recovered one slot during a short rest, and resumed with the feature
spent and the recovered slot intact.

## 2024 Wizard cantrip exchange — 2026-12-19

SRD 5.2.1 permits a Wizard to exchange one class cantrip at the end of a
long rest. The class profile enables this choice. Core validates both cantrips,
the class grant, and the rest before recording the exchange and preparation
as one replay-checked batch. Existing saves retain schema 11. The exact
2024 SRD 0.1.5 fingerprint migrates to 0.1.6.

The isolated 80x24 run resumed a 0.1.5 save, exchanged Fire Bolt for Ray of
Frost, quit, and resumed with the new cantrip. Casting it in the practice
circle recorded its speed-reduction condition. Focused tests cover rejected
choices, incomplete replay, speed restrictions, and the terminal selection.
All 1,049 workspace tests, formatting, locked checks, strict Clippy, strict
campaign and ruleset validation, and all three doctors pass.

The 0.1.6 ruleset fingerprint is
`cde05e0bc7ae1ca9e5875c0d45e77c177a9d4dfa7f74e338e3663d03300b0f6e`.
The full SRD catalogs and remaining Wizard features remain open.

## SRD Wizard preparation and creation — 2026-12-19

The 2014 and 2024 Wizard tables provide slot progression and preparation
capacity. The 2014 profile adds a Human Acolyte Wizard creation route with a
limited spell selection. A content test checks the embedded ruleset against
the standalone fingerprint, character creation, serialization, and both
preparation policies. A core test checks damage scaling within saving-throw
branches at levels 1, 5, 11, and 17.

An 80x24 terminal run created the Wizard, prepared three spells at a long
rest, cast Magic Missile in the practice circle, and resumed the save. The
character sheet now resolves class titles, and the SRD sheet names its actual
background category. The 2014 fixture uses a single-opponent duel and a
limited catalog. Both full SRD adapters remain open.

The 2024 Human Criminal Wizard fixture now covers the background's selectable
ability increases, class and Human skill choices, and the Skilled feat's
skill choices. Alert adds proficiency to the derived Initiative value.
The 80x24 run created a Small Human, prepared four spells, cast Magic Missile,
and resumed with the prepared list intact. Focused tests check both ruleset
copies, skill and ability totals, size, Initiative, and serialization.
The fixture offers a limited spell list and a fixed origin feat. Heroic
Inspiration use, initiative swaps, Arcane Recovery, and further progression
remain open.

## Bundled Academy school route — 2026-12-19

Academy 0.1.148 connects the main and side quests to class attendance,
cohort standings, training, four puzzle kinds, and the Charms exam. The
grounds stall sells rune chalk. The scene offers notes and Iren's help.
Save migration accepts the exact 0.1.147 fingerprints, preserves shop stock,
adds the stall, and recognizes earlier practice-lane visits. Loading also
evaluates newly installed quests and class invitations.

An 80x24 playthrough migrated a 0.1.147 save, attended Charms, bought chalk,
solved the logic grid and side passage, completed the exam with Iren's help,
and entered the practice ring. Both quests completed and the duel resumed.
An integrated terminal-action test checks the saved quest, puzzle, exam, and
cohort results. All 1,039 workspace tests, formatting, locked check, strict
Clippy, strict Academy and three standalone ruleset validations, and Academy
doctor passed.

The current campaign fingerprint is
`a723993aab01e1e7705457650f5bc01a89b964c0f8f62d996771055f1c5b6876`.
The embedded ruleset fingerprint is
`76813e4aafccb086676ef31fa9a63b1aa44cf1cf4c9e9eeb8fa4d45e78f4e6a0`.

## Matching, logic grids, and rune translation — 2026-12-19

Authored puzzles support matching, a uniquely solvable logic grid, and
translation from a supplied alphabet. Validation checks references, clue
consistency, and glyphs. Preview and replay check saved solutions.

An isolated 80x24 run solved all three kinds and resumed with the results.
All 1,037 workspace tests, strict checks, pack validations, and Academy
doctor passed. Bundled school content remains open.

## Exam preparation and scoring — 2026-12-19

Optional exams combine attendance, learned notes, one preparation, a
ruleset-aware final check, and optional assistance. Consequential choices
show their effect before confirmation. Replay regenerates the check and score.

The isolated 80x24 run attended Charms, studied notes, practiced, and used a
forbidden note after viewing its warning. The result showed 17 points and
resumed with the same breakdown. Tests cover both check outcomes, invalid
requirements, forged results, and save round trips. The full workspace checks,
strict validations, and Academy doctor passed across 1,033 workspace tests.

Other puzzle kinds and bundled school content remain open.

## Rune sequences — 2026-12-19

An optional puzzle catalog defines a seeded rune sequence, hints, item costs,
pressure, and a success flag. Core validates each transition and its replay.
The terminal shows the sequence, hints, bypasses, and current answer.

An isolated 80x24 run failed a submission, requested hints, bought chalk,
bypassed a position, solved the sequence, and resumed with the result saved.
All 1,029 workspace tests and the required formatting, locked checks, strict
Clippy, pack validations, and Academy doctor passed. Other puzzle kinds,
exams, and bundled puzzle content remain open.

## Earlier reviews


| Date | Scope | Result | Evidence | Follow-up |
| --- | --- | --- | --- | --- |
| 2026-12-19 | Phase 5.3 deferred Potioneer recipes / Guides 07 and 13 | Verified | Rulesets explicitly opt recipe-only categories into deferred selection. Core verifies prerequisites, count, and the recipe on replay. A synthetic `.153` completed Potioneer migrated and selected both recipes through `E` in an isolated 80x24 run. The save retained both events and recipe IDs. All 976 workspace tests, formatting, locked check, strict Clippy, strict validation, and doctor pass. Current Academy fingerprints are ruleset `5bdb01bc275bb396c77d8d1fee2d69b156d0eb79c0f30283b13f3d2d9cd14077` and campaign `dcc41c948f387b87be99e857ae0fac6c6e35370d513d6ca24b55d72e3f87bde7`. | Recipes without source-backed formulas remain unavailable for brewing. |
| 2026-12-19 | Phase 6 Regular Customer special stock / Guides 13 and 23 | Verified | Campaign-authored product requirements are checked in core purchase and replay, validated against source options, and filtered in the shop screen. The Academy example adds Concentrated Mending Tonic for Potioneers. An isolated 80x24 run migrated a `.154` save, bought the tonic at Lantern Row, and resumed with stock 1 and wallet 4. Exact migration fingerprints and preservation of existing stock are tested. All 973 workspace tests and required checks pass. | Older completed Potioneers still need a recipe-choice path. Unlisted formulas remain unavailable. |
| 2026-12-19 | Phase 5.3 Regular Customer recipe choices / Guides 07 and 13 | Verified for new characters and draft migration | W&W PDF pages 34 and 42 support one common and one uncommon choice. Both packs validate. Core selection and replay tests, content gating tests, and exact Academy `.153` to `.154` draft migration tests pass. An isolated 80x24 run created Mira Wren, chose Antidote of Common Poisons and Aging Potion, entered the Arrival Hall, and resumed with both recipe IDs saved. All 970 workspace tests and the required checks pass. | Special shop stock access and a way for older completed Potioneers to choose recipes remain open. Unlisted formulas are still unavailable. |
| 2026-12-18 | Phase 6 W&W potion-quality matrix / Guides 13 and 23 | Verified by core proficiency-matrix tests, engine replay/forgery tests, content-reference validation, TUI preview tests, and full workspace checks | W&W PDF page 89 leaves ingredient quality assessment to the HM and defines outcomes for Poor, Normal, or Superior ingredients with Wisdom (Potion-Making) and potioneer's-kit proficiency. RecipeDefinition can opt into that table by referencing configured skill/tool proficiency IDs. The crafting preview shows the assessed grade; the completion event records the grade and replay verifies the resulting tier. No W&W recipe currently uses the profile. Star Grass Salve's formula is absent, and page 91's star-grass ingredients belong to Wound-Cleaning Potion. Inventory grade tracking, harvesting, and mixed-grade stacks remain open. Save schema and content versions are unchanged. All 966 workspace tests, fmt, locked check, strict Clippy, strict pack validation, and Academy doctor pass; current doctor fingerprints are ruleset `308d9457a93f36fb7ef7b1f42b92d0fa66b306e2416b8162692d6b1804b0076f` / campaign `ccd527d953bcdcdf0b79351e18c6b319a34c1ca0f795a74dede06401b4485e96`. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`; keep npm/npx out of scope. |
| 2026-12-18 | Phase 6 current-version character creation order and Potioneer sheet / Guides 07, 13, and 23 | Verified manually at 80x24; strict isolated fixture validation | A fresh Academy 0.1.141 / embedded W&W 1.4-storyforge.153 run created Mira Wren with Technique, Healing/Natural Remedies, and Potioneer. Wand preceded four cantrip and four known-spell choices; Review followed. In the Arrival Hall, c opened the configured sheet, which showed Herbology and Potion-making, Potioneer's Kit under Tool Proficiencies, and the kit/notebook in inventory. The save records those grants. A separate fresh Artist run confirms the same Wand-to-spells-to-Review order with that style's four cantrips and three known spells. Strict validation reported zero warnings and errors. No gameplay code or save schema changed. | Continue the open Phase 6 potion-quality and spell-effect work toward Phase 23 / Guide 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-12-17 | Phase 5.3 Giant's Blood condition resistance / Guides 07 and 23 | Verified by core replay tests, TUI rendering/selection test, and manual 80x24 encounter | W&W PDF page 53 defines a once-per-long-rest reaction to resist one condition caused by a spell or other magical effect. Both W&W packs now grant a typed long-rest resource and feature effect. A live Rain Wraith encounter in disposable Academy `.137` / embedded W&W `.149` confirmed the hostile Incarcerous prompt; accepting removed the condition and changed the resource from 1 to 0. The save recorded `CombatConditionResisted`, retained the spent use, and had no active Incarcerous condition after relaunch. The first save exposed a movement-enabled replay gap: the event log advanced to round 2 while the snapshot stayed at round 1. Core now replays the complete ResistCombatCondition batch; a regression verifies round 2 and reaction reset. A clean TUI follow-up resumed in Round 2 with empty conditions and the resource still spent. Declining is covered by core replay tests. The reaction shares the per-round limit with modeled spell and hit reactions. Academy `.148` to `.149` migration accepts only exact prior fingerprints `4a5c5271b3e788a08eed538267aa0ff67199fa959c165c1a816084af4a41a1c3` / `6d638ad1de8f299ee4cdc6b9ff4845e164c1cb4423791c1403a2d93656060627`; standalone W&W `.142` to `.143` patch compatibility is covered. Save schema 11 remains. All 941 workspace tests pass; formatting, locked check, strict Clippy, strict Academy/W&W/D&D validation, and Academy doctor pass. The disposable fixture also passed strict validation and doctor. Size-based carrying and conditions from non-spell magical effects remain unsupported; the fixture stayed under `target` and production saves were untouched. | Continue Phase 5.3 / Phase 6 toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-17 | Phase 5.3 character creation order and Giant's Blood / Guides 07 and 23 | Verified (manual 80x24, isolated fixture) | A fresh Academy 0.1.136 / embedded W&W 1.4-storyforge.148 creation selected Gryffindor, Intellect, and Giant's Blood. Intellect skipped the level-one School Feature step; Wand and other choices came before the contiguous six-cantrip/six-spell block, and Review followed directly. Confirmation saved the character; quit/resume returned to Academy story, `c` opened the configured sheet, and the saved aggregate retained Giant's Blood and Strength 10 after House and feat adjustments. Strict fixture validation and doctor passed. The fixture and save remained under `target`; the existing 2026-12-16 Strength-16 Slytherin check remains separate evidence. This did not manually exercise Ritual Casting. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`; finish the live ritual-casting review and remaining Phase 5.3/6 gaps. npm/npx remains out of scope. |
| 2026-12-17 | Phase 6 Ritual Casting / Guide 13 | Verified by focused core/TUI tests and full workspace checks; manual TUI open | W&W PDF pages 15 and 81 source Intellect-only Ritual Casting and the Novum Spirare ritual tag. Both W&W packs now declare the passive feature and default-false ritual spell metadata. The time-aware command checks access and target limits, advances one world minute with scheduled events, casts at base level, and spends no slot. Replay verifies the time marker and spell result together. The spellbook stages with y and previews the time/resource rules. Academy is 0.1.136, embedded W&W is 1.4-storyforge.148, standalone W&W is 1.4-storyforge.142, and save schema 11 remains. Academy .147-to-.148 migration accepts only the exact prior ruleset/campaign fingerprints; existing XP and market backfills pass at the new target version. All 937 workspace tests pass with formatting, locked check, strict Clippy, doc tests, strict Academy/W&W/D&D validation, and doctor. Current doctor fingerprints are 4a5c5271b3e788a08eed538267aa0ff67199fa959c165c1a816084af4a41a1c3 / 6d638ad1de8f299ee4cdc6b9ff4845e164c1cb4423791c1403a2d93656060627. Environmental hazards, willing allies, other rituals, and live 80x24 review remain open; Novum Spirare is 3rd level, so the live fixture must be an Intellect character at level 3 with it known. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-12-16 | Phase 5.3 W&W spell order and Phase 6 Ritual Casting source review / Guides 07 and 13 | Verified (content regression and source/config review) | The passing `academy_spell_choices_should_be_the_last_creation_choices_before_review` regression checks Wand and all other required steps before the contiguous spell block, Review directly after it, and each Casting Style's picker hidden until Wand is selected. W&W PDF page 15 grants Ritual Casting to Intellect only; a known ritual-tagged spell takes one extra minute, spends no slot, and cannot be upcast. Novum Spirare is tagged on page 81. Both catalogs already grant the feature only to Intellect, but the runtime has no ritual mode and timed spell conditions require an active duel. Updated local status/tasklists and external Guide 13. No Rust/content/save-version change; npm/npx remains excluded. | Keep ritual execution open until persistent noncombat effects and world-time expiry are supported; continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`. |
| 2026-12-16 | Phase 6 Novum Spirare breathing ward / Guide 13 | Verified manually at 80x24 (synthetic fixture) | W&W PDF page 81 defines a 3rd-level Charm that lets the target breathe underwater and in a vacuum for 24 hours, grants immunity to inhaled poison damage, and can be dismissed with an action; it also has ritual casting. Both W&W catalogs now use a typed 14,400-round condition with action removal and immunity to `ww.damage.inhaled-poison`. A focused test confirms ordinary poison damage is not covered; the content test checks both catalogs. In a disposable synthetic level-17 Academy `.131` / embedded W&W `.143` save, the TUI cast Novum Spirare using a level-3 slot; the condition and spent slot returned after relaunch. The action list offered “Remove Bubble-Head Charm (Novum Spirare)”; using it removed the condition and that result returned after a second relaunch. The fixture's spell access and -100 opponent attack modifier stayed under `target`. Academy `.131` / `.143` advances to `.132` / `.144` only from exact fingerprints `6b1652dc03cf637e05401892747d098d62d1f7ab5d70eb61b868e651a5e07385` / `991fc62cdd83703c102e878f8ab48fcf164782c6ca04e2712205ca0b83c2ae41`; standalone W&W `.137` to `.138` patch compatibility is covered. Schema 11 remains current. All 915 workspace tests, formatting, locked check, strict Clippy, strict Academy/W&W/D&D validation, and Academy doctor pass. Environmental hazards, willing allies, and ritual casting are unsupported. | Keep environmental hazards, willing-ally targeting, and ritual casting for a later ruleset decision. Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-15 | Phase 6 W&W Brackium exhaustion on both targets / Guide 13 | Verified manually at 80x24 (partial) | In a disposable synthetic level-17 Academy fixture, Brackium Emendo at slot 4 healed the player from 11 to 39 HP on a 5d10 total of 27 plus 1 Charisma and raised exhaustion from 0 to 1. After relaunch, the TUI showed 39/123 HP and exhaustion 1. At five feet, a second cast rolled 36 + 1, healed Rain Wraith from 10 to 16/16 HP, and raised opponent exhaustion from 0 to 1. After relaunch, the UI showed enemy HP 16/16 and exhaustion 1. The fixture and its -100 enemy attack bonus were confined to `target`; no code, content version, or save schema changed. | Complete the D&D 2014 profile penalties and provision-rest check with save/relaunch; continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`. npm/npx remains out of scope. |
| 2026-12-15 | Phase 6 W&W long-rest provision gate and recovery / Guide 13 | Verified manually at 80x24 (partial) | In one disposable Academy `.130` / embedded W&W `.142` fixture with exhaustion 1 and no provisions, `Rested` kept exhaustion at 1 and consumed nothing; quit/relaunch restored the sheet's Exhaustion 1 status. In a second copy, Ari bought one Clean Water and one Packed Lunch at Lantern Row, returned to rest-enabled Academy Grounds, and rested. The event consumed both tagged provisions and recovered exhaustion 1→0; after relaunch the character sheet no longer showed Exhaustion, and the inventory was empty. Both copies remained under `target`; production data was untouched, and no Rust code, content version, or save schema changed. | Verify D&D 2014 profile penalties and provision-rest behavior plus D&D 2024 level-six death; continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`. npm/npx remains out of scope. |
| 2026-12-15 | Phase 6 D&D 2024 exhaustion penalty and rest recovery / Guide 13 | Verified manually at 80x24 (partial; profile-data fixtures) | Disposable Academy copies used D&D 2024 exhaustion values while retaining W&W campaign content. At exhaustion 1, the WIS check rolled 18 and 6 at Disadvantage, kept 6, and recorded modifier +1 (base +3 minus 2), total 7 vs. DC 12. A long rest recovered 1→0 with no provisions; quit/relaunch restored the scene and the sheet no longer showed Exhaustion. A synthetic level-17 duel at 30 feet offered Move Away to 55 feet; the event recorded 25 feet spent. After relaunch, the TUI showed 55 feet and 25 feet spent. The fixtures and altered profiles stayed under `target`; production files were untouched. No Rust code, content version, or save schema changed. | Verify the D&D 2014 profile penalties at levels 1–5 and provision-rest behavior; continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`. npm/npx remains out of scope. |
| 2026-12-15 | Phase 6 W&W level-six exhaustion death / Guide 13 | Verified manually at 80x24 (partial; seeded synthetic character) | In a disposable synthetic level-17 duel with player exhaustion seeded at 5, a 4th-level Brackium Emendo cast rolled 5d10 for 25 plus 1 Charisma and healed HP 11→37, then recorded exhaustion 5→6. The runtime set HP to 0 and ended combat as Defeat. After quit/relaunch, the defeat scene showed 0/123 HP and the character sheet showed Exhaustion 6. The synthetic save and spell access stayed under `target`; no production data or code changed. | Verify the D&D 2014 profile penalties at levels 1–5 and provision-rest behavior; continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`. npm/npx remains out of scope. |
| 2026-12-15 | Phase 6 D&D 2024 level-six exhaustion death / Guide 13 | Verified manually at 80x24 (partial; profile-data fixture) | A disposable Academy `.131` / embedded W&W `.143` copy used D&D 2024 exhaustion values and a synthetic level-17 duel. With exhaustion 5 and Brackium known, a 4th-level cast rolled 5d10 for 27 plus 1 Charisma and healed HP 11→39 before exhaustion 5→6 set HP to 0 and ended combat as Defeat. After quit/relaunch, the defeat scene showed HP 0/123 and the character sheet showed Exhaustion 6. The altered profile and seeded spell access stayed under `target`; production files were untouched. Strict fixture validation and doctor passed; no code, content version, or save schema changed. | Verify the D&D 2014 profile penalties at levels 1–5 and provision-rest behavior; continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`. npm/npx remains out of scope. |
| 2026-12-15 | Phase 6 Ne Ustio with Fierce Spell / Guide 13 | Verified manually at 80x24 (partial) | Disposable synthetic level-17 Academy fixtures verified Fierce Spell +1 with Ne Ustio at actual slots 7 and 8. Slot 7 recorded effective source level 8 but remained concentration-bound, so a later Nebulus cast replaced it. Slot 8 recorded effective source level 9, spent 2 Sorcery Points and one slot, and preserved the active Nebulus area through the opponent response (598 rounds remained). The save bypassed ordinary level progression; production saves and content were untouched. No code, content version, or save schema changed; the current code revision retains 911 passing workspace tests and the recorded strict checks. | Test ordinary level-up progression and review fire/dragon-fire damage sources when the duel models them; continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`. npm/npx remains out of scope. |
| 2026-12-15 | Phase 6 Langlock nonverbal resolution order / Guide 13 | Verified (automated) | W&W PDF page 78 says the nonverbal spell resolves before its caster is gagged. Core now plans the incoming spell from pre-reaction state, validates Langlock without immediately adding the condition, resolves `CombatHostileSpellCast`, then applies the deferred condition. The existing event record order (reaction snapshot before cast) remains unchanged for replay compatibility; schema 11 and content versions are unchanged. A focused regression checks state before the cast, after the cast, and after condition application; the replay regression remains green. All 911 workspace tests, formatting, locked check, strict Clippy, strict Academy/W&W/D&D 2014/D&D 2024 validation, Academy doctor, and diff check pass. | Continue the remaining Phase 6 / Guide 13 work toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-15 | Phase 6 Ne Ustio concentration threshold / Guide 13 | Partial (automated fix; manual base-slot fixture) | The supplied W&W PDF page 81 says slot-8+ Ne Ustio waives concentration and adds dragon-fire immunity. Both W&W catalogs set the cutoff through slot 7; validation rejects invalid cutoffs. The isolated synthetic level-17 TUI fixture verified base-slot 7 versus 8–9, slot 8 preserving an active Nebulus area, and upcast duration/dragon-fire effects; it bypassed normal level progression and did not test Fierce Spell. Follow-up core review found persistent conditions reused effective source level for later concentration checks, although dispel logic needs that level. Core now persists a defaulted actual-slot override only when those levels land on opposite sides of the cutoff. Tests cover replay application, slot-8 nonreplacement, slot-7 replacement, RON round trip, and legacy field defaults. Schema 11 remains current; the combined Fierce TUI cast, ordinary level progression, and fire-source damage remain open. | Verify Fierce Spell at slots 7 and 8 in the TUI, then review unmodeled fire-damage sources; continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`. npm/npx remains out of scope. |
| 2026-12-15 | Phase 6 Langlock targeting and higher-level reactions / Guide 13 | Partial (automated and manual 80x24) | Core filters Langlock offers by range, visibility, and sight obstruction; the regression checks a visible target and rejects invisibility, 61 feet, and persistent fog. Disposable 4th-level verbal fixtures recorded 9 + 1 = 10 vs. DC 14 (failed check; spell resolved) and 13 + 5 = 18 (successful check; spell interrupted and one-round Langlock applied; synthetic Charisma 20). A separate nonverbal fixture recorded no check, the cast event, and the condition. A seeded follow-up fixture recorded a failed Intelligence save of 13 - 5 = 8 vs. DC 19, no Stupefy applications, one remaining round, and natural expiry after the Rain Wraith's next end-of-turn. The event stream still places the reaction before `CombatHostileSpellCast`, so strict cast-before-condition ordering is open. All 910 tests and strict checks pass; content versions and schema 11 are unchanged. | Review strict nonverbal event ordering; continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`. npm/npx remains out of scope. |
| 2026-12-15 | Phase 6 Nebulus 2nd-level radius and player movement / Guide 13 | Partial (manual 80x24) | In the isolated synthetic level-17 fixture, a slot-2 cast created a 40-foot area centered 15 feet from the player; the event and save recorded the cast, and the area retained 599 rounds after the opponent response. Move Away changed the opponent separation from 30 to 60 feet and moved the saved area center from 15 to 45 feet relative to the player. The opponent stayed 15 feet from the center, inside the area. This confirms slot-2 scaling and player-relative tracking in encounter space. The TUI does not move the opponent, so an actor crossing the boundary remains unverified. The fixture reused an isolated save with a -100 opponent attack bonus; production saves and content were untouched. The slot-2 manual run itself made no code changes; the later Ne Ustio fix is covered by the final 910-test and strict-check result recorded above. Academy `.131` / embedded W&W `.143`, standalone W&W `.137`, and schema 11 remain current. | Verify opponent entry/exit across an area boundary when the TUI supports opponent movement; keep wind dispersal and general heavy-obscurement attack rules open. Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-15 | Phase 6 Nebulus persistent fog area / Guide 13 | Verified (automated; partial manual at 80x24) | W&W readable PDF page 81 defines a 20-foot heavily obscured radius, point within 120 feet, concentration up to one hour, dispersal at wind of at least 10 mph, and +20 feet radius per slot above 1st. Both catalogs declare a typed area effect. Core and TUI tests cover point selection, replay, range rejection, upcasting, concentration, visibility, and save/resume. Manual review confirmed a 1st-level cast at 15 feet, a 20-foot area, a blocked Diffindo cast after reload with state and slot unchanged, and concentration loss after a failed save (8 vs DC 10). The active-area fixture forced an enemy miss with a -100 attack bonus in its disposable save. Manual concentration release is verified. Slot-2 radius and player-relative area tracking now have a separate manual check; actor boundary crossing, general obscurement attack rules, and wind remain open. Academy `.141` to `.142` accepts only exact fingerprints `65da299d465f084788da90845a7c74bb20329195d63e34bcf8c9cfe5fc3960ac` / `29ff490f5136b69c7a780f420c5f26f70ef8bf5428f85db3d098d9d2b797e92a`; embedded W&W `.141` to `.142`, standalone `.135` to `.136`; schema 11 remains current. All 903 tests, formatting, locked check, strict Clippy, strict Academy/W&W/D&D 2014/D&D 2024 validation, and doctor pass. Doctor fingerprints `a41172ae1c881b941eedfabb6c325e7cf6c3e0a7ecaa1befef86272c1a8ee9b2` / `5713027c9e1d2b47f209d45418df9f5f5c813f82c102208f84013edac26a92ec`. | Verify an opponent entering or leaving an area once TUI movement supports it; finish remaining Phase 6/Guide 13 work before advancing toward Phase 23/Guide 23/version `1.23.1`. npm/npx remains out of scope. |
| 2026-12-10 | Phase 5.3 Veela Charm skill-choice prerequisite repair | Verified | W&W PDF page 54 defines Veela Charm as a level-one Innate Feat. Both packs offer it; Academy conditionally requires one untrained Charisma skill. Core now evaluates each option's prerequisite without its own effects, while still rejecting a duplicate granted by another choice; the TUI keeps the selected option visible when revisiting the step. In an isolated 80x24 run, Deception was hidden after it was granted by Casting Style, Intimidation advanced to Identity, and a completed character reached Review. The configured sheet displayed Intimidation at +6; quit/relaunch restored the character and proficiency. Starting spell picks remained after Wand and directly before Review. Two core and one TUI regression tests cover retention, final draft validation, and duplicate rejection. The 843-test workspace suite, formatting, locked check, strict Clippy, strict Academy/embedded and standalone W&W validation, and Academy doctor pass. Content remains Academy 0.1.123 / embedded W&W 1.4-storyforge.131 / standalone W&W 1.4-storyforge.125; save schema 11 and content fingerprints are unchanged by this code-only fix. | Veela's once-per-long-rest action, Wisdom save, Advantage when the target is hostile, timed Charmed condition, and recharge remain Phase 6 work. Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-12-10 | Phase 6 live creation spell-picker scrolling / Guide 13 | Verified | In an isolated 80×24 creation draft with 26 spell options, moving to option 26 (Episkey) scrolled the Actions pane and kept the highlighted row visible. The run exited before confirming the choice; no production data changed. Full workspace tests, formatting, strict Clippy, locked check, strict Academy/W&W validation, and Academy doctor pass. | Continue the separate Episkey cast/save-resume checks and remaining Phase 6 work toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-10 | Phase 6 creation picker scrolling and Episkey manual review / Guide 13 | Partial | The creation list test builds 26 options and confirms that option 26 scrolls into a 9-row viewport. Formatting, locked workspace check, all-feature workspace tests, strict Clippy, strict Academy/W&W validation, and Academy doctor pass. In a disposable Academy fixture, Episkey was selected after the wand, appeared in the spellbook after relaunch, healed the player from 5/12 to 12/12, and spent one level-1 slot. Resume restored 12/12 HP and 1/2 slots. The manual cast happened after victory. The automated active-duel TUI test checks the 4d4 level-3 upcast, slot spending, round 1, and bonus-action flag; it rebuilds the engine from the saved game snapshot. | Complete manual active-combat TUI relaunch and higher-slot checks, plus the separate Reparifors flow. Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-11 | Phase 6 Langlock reaction / Guide 13 | Verified (automated; manual TUI open) | W&W PDF page 78: both W&W catalogs define the typed 60-foot reaction and Langlock condition. Verbal spells at or below the spent slot are interrupted; higher-level verbal spells require a spellcasting ability check against 10 + spell level. Success or an incoming nonverbal spell applies the one-turn condition; subsequent verbal casting requires an Intelligence save against the captured spell DC. Core records and replay-checks the pending cast, slot, check result, condition application, and resulting enemy spell event. The standalone duplicate placeholder was removed. No persistent field changed; schema 11 remains current. Academy `.135` to `.136` migration requires prior fingerprints `fa52bc21d2250da17912a9167af27f84dd1490cb64bb29697fb723a1d322c7e4` / `ad52409f40a3c8209d061e7c4aaad4908163facdd3230b4d558caedb2cc62080`; standalone `.129` to `.130` compatibility is tested. All 871 workspace tests pass; format, check, strict Clippy, strict Academy/W&W/D&D 2014/D&D 2024 validation, and doctor pass. Current doctor fingerprints: `bb3cca7580764bad3153ba5975ad69f0a3362cfbdec8693bde1d00ca8e8f9427` / `49e46a0606eccb5c53d1c5bc0a5d6caa917f405ced245fc86006c4b1c6631f51`. | Complete the manual 80x24 reaction, failed-check, nonverbal, and save/resume review. Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-09-17 | Phase 0 contracts | Accepted | Guides 05b/05c, CLI contract, terminal matrix, performance budgets, save boundary, and migration map. | Automate performance benchmarks in Phase 13. |
| 2026-09-17 | Phases 1-2 | Accepted | Creation aggregate, catalog validation, versioned crash-recoverable autosave, fingerprint validation, migration, and multi-die RNG resume tests. | Add future aggregates only when their systems become authoritative. |
| 2026-09-17 | Phases 3-4 | Accepted | Typed scenes/checks, deterministic combat, three outcome fixtures, serialized headless checkpoint, and combat resume tests. | Expand actor collections and AI in Phase 9. |
| 2026-09-18 | Phase 5 | Accepted | Serializable world clock and journey state, deterministic event selection, route validation, rest/schedule hooks, map controls, and interrupted-travel resume coverage. | Extend travel consequences with later quest and inventory systems. |
| 2026-09-18 | Phase 5.2.1 | Accepted | Versioned core rules schema, deterministic pack loader/fingerprints, standalone validation CLI, campaign linkage, three initial profiles, and focused cross-reference tests. | Implement the generic character aggregate and save migration in 5.2.2. |
| 2026-09-18 | Phase 5.2.2 | Accepted | Ruleset-aware `CharacterAggregate`, class-level and multiclass prerequisite validation, typed source selections/proficiencies/resources/extensions, schema 2 save metadata, schema 1 migration, and legacy provenance tests. | Compile effects and derive character values in 5.2.3. |
| 2026-11-12 | Phase 5.2.3–5.2.4 | Accepted | Declarative effects and formula derivation, configured creation steps, dynamic sheets, character import/export, campaign selection, and UI artwork stream are implemented; workspace checks, strict Clippy, all tests, and doc tests pass. | Complete redistributable 2014/2024 baseline adapters and all-profile fixtures in 5.2.5. |
| 2026-11-12 | Phase 5.2.5 / 5.3 | Active | Academy level-one W&W creation includes six Schools of Magic, conditional Willpower/Technique school-feature choices, Intellect's level-3 school-feature rule, nested Auror Training/Natural Remedies skill choices, typed kits, and prerequisite cleanup. The 36-case House/Casting Style/Student's Pack fixture and Intellect-switch cleanup test pass. Manual 80×24 Intellect creation was completed through confirmation, `c` sheet inspection, quit, and resume; a separate Willpower/Auror pass confirmed its feature and two skill choices. Blood remains descriptive per the supplied source. | Finish in-play school-feature effects, class/school progression and spell data, and 2014/2024 SRD adapters; keep profile-conditional rest-time selections in Phase 6. |
| 2026-11-12 | Phase 5.3 spell choices | Verified | Academy character creation replaces fixed starter bundles with conditional spell categories. The ruleset offers eight cantrips and eight first-level options; Willpower selects 4/3, Technique 4/4, and Intellect 6/6. Two regression tests check source levels and counts; the 36-case creation fixture passes and class changes remove stale spell picks. Academy campaign version is 0.1.3; both W&W packs are 1.4-storyforge.5. | Complete source spell data, higher-level choices, school-granted spells, and the class/school progression adapter. |
| 2026-11-12 | Phase 6 / Guide 13 core slices | Active | Core inventory and schema-2-to-3 migration pass; integer economy uses revision-bound quotes and atomic purchase checks. Magic covers source-granted learning, level-up replacement, known/prepared policies, slot progression, cantrip scaling, upcasting, and typed effect plans. Crafting validates recipes and applies ingredient/output changes atomically with deterministic unique instances and outcome-matched quality. Ruleset item profiles validate positive capacity and stack limits. Root item commands now add/remove stacks and unique instances and equip/unequip owned items. Unique-item events recheck loaded content, capacity, quest status, ownership, equipped status, the deterministic ID counter, and stale state before applying. Seven focused tests pass for magic and seven for crafting, with four new unique-item command/event tests. Formatting, locked workspace check, strict Clippy, 151 workspace tests, strict Academy/campaign and W&W ruleset validation, and `doctor` pass with stable Rust 1.99.1. | Add level/tag/attunement eligibility and equipment modifiers; wire magic and crafting through root commands and loaded content, apply effects/checks/time in play, add metamagic, shops, and deterministic loot, finish pack validation, and build the TUI panels. Guide 13 remains open. |
| 2026-11-12 | Phase 6 equipment eligibility / Guide 13 | Active | Equipment profiles now accept typed level, option, and feature requirements. Ruleset validation checks predicate references; root command handling and event replay both enforce the character's current eligibility. Tests cover minimum level, missing/present features, invalid feature references, and replay rejection after a character drops below the required level. Formatting, locked workspace check, strict Clippy, all 154 workspace tests, strict Academy/campaign and W&W ruleset validation, and `doctor` pass with stable Rust 1.99.1. No persistent field was added, so this slice requires no save migration. | Add item-tag and attunement requirements, equipment modifiers and derived-stat recalculation; finish the remaining Guide 13 integrations and TUI. Keep the current endpoint at Phase 23 / target version `1.23.1`; do not start npm/npx work. |
| 2026-11-12 | Phase 6 equipment modifiers / Guide 13 | Active | Item definitions now support typed formula modifiers. Ruleset validation checks modifier targets, class/ability/derived references, nonempty formulas, and that modified items have unique equipment profiles. Core recalculates values from equipped instances without mutating the character, and the ruleset-configured `c` sheet uses those values. Focused tests cover modifier provenance, removal after unequip, invalid content references, and sheet display. Formatting, locked workspace check, strict Clippy, all 157 workspace tests, strict Academy/campaign and W&W ruleset validation, and `doctor` pass with stable Rust 1.99.1. This slice adds no persistent state and needs no save migration. | Add item tags and attunement; connect equipment-derived values to engine checks and combat; finish the remaining Guide 13 integrations and TUI. Keep the endpoint at Phase 23 / target version `1.23.1`; npm/npx remains out of scope. |
| 2026-11-12 | Phase 6 attunement and equipment resolution / Guide 13 | Active | Item definitions now expose namespaced tags. Attunement limits and per-item requirements are pack-configured; attune/unattune commands emit serializable events, replay rechecks ownership and eligibility, and unique-item removal protects attuned instances. W&W keeps attunement unset because the supplied rulebook does not define a limit or process. Save schema 4 migrates schema-2 and schema-3 saves with empty attunement state. Equipped formula modifiers now feed scene checks, spell attack bonus, defense, rest recovery, and the dynamic sheet. Formatting, locked workspace check, strict Clippy, 163 workspace tests, strict Academy and W&W validation, and `doctor` pass with stable Rust 1.99.1. Tag-aware equipment compatibility and the remaining Guide 13 integrations remain open. | Finish tag-aware eligibility, magic and crafting root wiring, runtime effects, metamagic, shops, loot, validators, and UI panels. Continue toward Guide 23 / Phase 23 / version `1.23.1`; keep npm/npx out of scope. |
| 2026-11-12 | Phase 6 equipment compatibility / Guide 13 | Active | Equippable item profiles can reject namespaced tags on other equipped items. Runtime checks both items' rules, ignores the item being replaced in the same slot, and rejects atomically. Ruleset validation rejects compatibility references with no equippable item tag. Formatting, locked workspace check, strict Clippy, 167 workspace tests, strict Academy and W&W validation, and `doctor` pass with stable Rust 1.99.1. No persistent character or save field was added. | Continue Guide 13 root wiring for magic, commerce, loot, and crafting, then complete content validation, effects, metamagic, and UI. Keep the current phase at 6 until Guide 13 is complete; target Guide 23 / Phase 23 / version `1.23.1`, with npm/npx out of scope. |
| 2026-11-12 | Phase 6 root shop purchases / Guide 13 | Active | `GameState` now persists integer currency and shop stock. A revision-bound `BuyItem` quote flows through the root item command/event path; replay verifies previous inventory, shop, and balance, then recomputes the purchase before committing. Stack and unique purchases, insufficient funds, capacity rejection, stale quotes, stale-event rejection, save schema-5 defaults, schema-4 migration, and current save round-trip are covered. Formatting, locked workspace check, strict Clippy, 174 workspace tests, strict Academy and W&W validation, and `doctor` pass with stable Rust 1.99.1. Older saves retain their fingerprints. | Add selling and loot, shop/recipe/loot content validation, magic and crafting root wiring, effects, metamagic, and the Phase 6 panels. Keep Phase 6 active until Guide 13 is complete; target Guide 23 / Phase 23 / version `1.23.1`, with npm/npx out of scope. |
| 2026-11-13 | Phase 6 root shop sales / Guide 13 | Active | `SellStack` and `SellUniqueItem` use revision-bound buyback quotes and replayable root events. Sales atomically update inventory, money, and shop stock; optional buyback prices default off. Quest stacks and quest unique items remain protected, and equipped or attuned unique items cannot be sold. Stale snapshots, rejection atomicity, and successful stack/unique sales are covered. No new persistent state was added; schema-5's optional buyback field defaults to `None`. Formatting, locked workspace check, strict Clippy, 182 workspace tests, strict Academy and W&W validation, and `doctor` pass with stable Rust 1.99.1 using an isolated target directory for CLI validation while the standard executable is locked by a running user process. | Add deterministic loot, shop/recipe/loot content loading and validation, magic and crafting root wiring, runtime effects, metamagic, and the Phase 6 panels. Keep Phase 6 active until Guide 13 is complete; target Guide 23 / Phase 23 / version `1.23.1`, with npm/npx out of scope. |
| 2026-11-13 | Phase 6 weighted loot core / Guide 13 | Active | Added a validated core weighted table with positive unique entry IDs, checked totals, unbiased seeded selection, and recorded `u32` stream consumption. Tests cover reproducibility, malformed tables, overflow, and random-stream alignment. Formatting, locked workspace check, strict Clippy, and all 185 workspace tests pass with stable Rust 1.99.1. Root claims, reward grants, persisted claim tracking, campaign loading, and content reference validation remain open. | Wire loot tables through campaign loading and root command/event handling, persist claimed containers, and grant selected rewards atomically. Keep Phase 6 active until Guide 13 is complete; target Guide 23 / Phase 23 / version `1.23.1`, with npm/npx out of scope. |
| 2026-11-13 | Phase 6 root loot claims and campaign catalog / Guide 13 | Active | `TakeLoot` now emits a serializable claim event with table selection, exact reward entry, random-stream cost, created unique IDs, and before/after inventory and balance snapshots. Stack, unique, currency, and required quest rewards apply atomically; invalid or stale events are rejected without state or RNG changes. Claimed container IDs persist in save schema 6, which migrates schemas 2–5. Optional campaign `loot.ron` content is fingerprinted and validates table structure, duplicate IDs, scenes, item inventory profiles, and reward kinds. Formatting, locked workspace check, strict Clippy, all 193 workspace tests, strict Academy and W&W validation, and `doctor` pass with stable Rust 1.99.1. No W&W loot values were added because the supplied PDF does not define them. | Complete the remaining Guide 13 work: magic and crafting root flows, runtime effects and checks/time, shop/recipe data validation, metamagic, and inventory/shop/spell/craft panels. Keep Phase 6 active until Guide 13 is complete; target Guide 23 / Phase 23 / version `1.23.1`; npm/npx stays out of scope. |
| 2026-11-13 | Phase 5.3 spell order | Verified | Academy Casting Style spell picks now follow wand, identity, abilities, and House adjustments, directly before Review. W&W level-one class tables require these initial counts; spell replacement stays in level-up progression. Regression test passes. Formatting, locked workspace check, strict Clippy, all 194 workspace tests, strict Academy and W&W validation, and `doctor` pass. Academy is 0.1.4 with embedded ruleset 1.4-storyforge.6; standalone W&W is 1.4-storyforge.5. | Continue unfinished Phase 5.3 work, then complete Guide 13 / Phase 6 before advancing guide-by-guide toward Guide 23 / Phase 23 / version 1.23.1. npm/npx remains out of scope. |
| 2026-11-13 | Phase 6 root magic commands / Guide 13 | Active | `GameCommand::Magic` now routes typed magic commands through serializable `GameEvent::Magic` batches. Class-specific preparation policy, source spell grants, and slot progression load from validated ruleset profiles; the engine retains an explicit fallback for legacy profiles and rechecks the chosen profile during event replay. W&W profiles use known spells and reject preparation. Learning stays closed until level-up context is wired. | Complete level-up learning, runtime effect application, metamagic, crafting root/check-time wiring, shop/recipe content, and inventory/shop/spell/craft panels before advancing toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-11-13 | Phase 6 class magic profiles / Guide 13 | Active | Added validated per-class spell preparation policies, source grants, and slot progression to ruleset catalogs; the root engine resolves profiles from the installed class and reuses the same profile during replay. Academy W&W exposes the current 8-cantrip/8-first-level selection subset, and the standalone pack exposes its current cantrip and first-level definitions. W&W uses known spells and two first-level slots at level 1. Content versions advanced to Academy 0.1.5 / embedded ruleset 1.4-storyforge.7 and standalone W&W 1.4-storyforge.6; save schema remains 6. Formatting, workspace check, strict Clippy, 200 workspace tests, strict Academy and standalone W&W validation, and doctor pass. | Wire level-up learning, runtime effects, metamagic, further spell progression, shop/recipe content, crafting root/check-time, and the remaining Guide 13 panels before advancing toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-11-13 | Phase 6 exploration spell effects / Guide 13 | Active | Root exploration casts now apply typed `SceneFlag` effects from the replay-checked spell resolution. The engine rejects target-based effects that have no exploration target context, active-combat casts that bypass combat actions, and flag arithmetic overflow before slot use; replay applies supported flags only when the magic event batch validates. Focused tests cover successful set/add behavior and replay, unsupported effects, and overflow rejection. | Add explicit level-up progression data and learning context, combat-target effects, the remaining spell effect types, metamagic, crafting root/check-time, shop/recipe content, and the Guide 13 panels. Keep Phase 6 active until Guide 13 is complete; target Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-11-13 | Phase 6 optional shop and recipe catalogs / Guide 13 | Active | Optional `shops.ron` and `recipes.ron` load into `LoadedCampaign`, are included in campaign fingerprints, validate shop locations, products, item inventory profiles, recipe structure and ingredient/output references, and build the existing core `Shop` and `CraftingRules` types. No priced shop stock or potion recipe was invented for the Academy or Wands & Wizards packs. Formatting, workspace check, strict Clippy, all 207 workspace tests, strict campaign and embedded/standalone W&W ruleset validation, and `doctor` pass with stable Rust 1.99.1. Save schema remains 6. | Connect loaded catalogs to root shop/crafting state, add recipe knowledge and craft check/time handling, and build the Guide 13 panels. Keep Phase 6 active until Guide 13 is complete; target Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-11-13 | Phase 6 new-game shop initialization / Guide 13 | Active | New-game `GameState` now seeds its persistent shop map from validated `shops.ron` catalog records; resume continues to use the saved state and stock. A focused TUI test verifies loaded stock and quote pricing. No persistent fields or save migrations were added. Formatting, locked workspace check, strict Clippy, all 208 workspace tests, strict campaign and embedded/standalone W&W ruleset validation, and `doctor` pass with stable Rust 1.99.1. | Connect loaded `CraftingRules` to root commands, add recipe knowledge and craft check/time handling, and build the Guide 13 panels. Keep Phase 6 active until Guide 13 is complete; target Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-11-13 | Phase 6 recipe knowledge / Guide 13 | Active | Added persistent `GameState.known_recipes`; campaign scene `LearnRecipe` effects grant recipe IDs once, and content validation rejects references to undefined recipes. Save schema 7 migrates schema-2 through schema-6 saves with legacy defaults. Formatting, locked workspace check, strict Clippy, all 212 workspace tests, strict Academy and embedded/standalone W&W validation, and `doctor` pass with stable Rust 1.99.1. No Academy or W&W recipes were invented. | Connect loaded recipe rules to root craft commands with content-defined checks and clock costs, then build craft, inventory, and shop panels. Phase 6 / Guide 13 remains active; target Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-11-13 | Phase 6 root crafting check and clock / Guide 13 | Active | Loaded `CraftingRules` now drive `GameCommand::CraftRecipe`. The command requires a known recipe, character, required location/tool, and sufficient ingredients; it resolves the recipe's configured ability or skill check from the deterministic RNG, applies the corresponding result tier atomically, records consumed items and created instances, then advances the world clock and schedule hooks by the recipe duration. Replay regenerates the craft and following clock events from the saved RNG and rejects altered/truncated batches without mutation. Campaign validation checks skill/ability, location, and unique-tool references. No Academy or W&W recipe values were invented. Formatting, locked workspace check, strict Clippy, all 214 workspace tests, strict Academy, standalone W&W, `doctor`, and spell-order regression pass with stable Rust 1.99.1. | Add the preview/confirmation flow and crafting panel, inventory and shop screens, then continue the remaining Guide 13 magic/progression work. Keep Phase 6 active until Guide 13 is complete; target Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-11-13 | Phase 6 craft preview and confirmation / Guide 13 | Active | Added a core read-only preview with check modifier, ingredient availability, projected completion minute, and schedule hooks. The `b` TUI screen lists only known recipes, shows the preview and blocked reason, and dispatches `CraftRecipe` only when Enter confirms an available operation. Tests cover preview purity, learned-recipe gating, screen navigation, and the no-known-recipes empty state. No recipe content was invented for Academy or W&W. Formatting, locked workspace check, strict Clippy, all 217 workspace tests, strict Academy and standalone W&W validation, and `doctor` pass with stable Rust 1.99.1. | Build the inventory and shop screens and spellbook UI, continue level-up learning and target effects, and keep Guide 13 active until its remaining checkpoints pass. Target Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-11-13 | Phase 6 inventory screen / Guide 13 | Active | Added the `I` full inventory screen and live lowercase `i` sidebar. The screen groups character-creation grants separately from runtime inventory, shows item details and profile/capacity/ownership information, and routes eligible runtime equipment actions through root commands. W&W creation gear with no runtime profile stays visible but has no profile-dependent actions. Six focused inventory screen tests pass. Formatting, locked workspace check, strict Clippy, all 223 workspace tests, strict Academy and standalone W&W validation, and `doctor` pass with stable Rust 1.99.1. | Build the shop screen and spellbook UI, continue level-up learning and target effects, and keep Guide 13 active until its remaining checkpoints pass. Target Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-11-13 | Phase 6 shop screen / Guide 13 | Active | Added the `S` shop screen with buy/sell modes, quantity controls, quote totals, modifier details, and empty states. Shop offers come only from authored `shops.ron` content at the current location; the root engine and event replay both reject transactions away from that location or while traveling. A fixture test buys three items for 15 and sells one back for 2. Academy and W&W contain no runtime shop stock or prices. Verified W&W spell choices remain after the wand and other creation choices, immediately before Review; level-one known spells belong in creation, while level-up learning and spellbook UI remain open. Formatting, locked workspace check, strict Clippy, all 229 workspace tests, strict Academy and standalone W&W validation, and `doctor` pass with stable Rust 1.99.1. | Continue the remaining Guide 13 spell progression, target effects, metamagic, and spellbook work. Keep the endpoint at Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-11-13 | Phase 6 spellbook screen / Guide 13 | Active | Added the `p` spellbook screen with catalog-backed known-spell details. Prepared-spell profiles can toggle leveled spells through root magic commands; cantrips cannot be prepared. W&W known-spell profiles remain view-only. W&W starting spell choices stay the final contiguous creation block after the wand and other choices, immediately before Review. Formatting, locked workspace check, strict Clippy, all 233 workspace tests, doc tests, strict Academy and standalone W&W validation, and `doctor` pass with stable Rust 1.99.1. | Continue level-up learning windows, target-based spell effects, and metamagic. Keep Phase 6 active until Guide 13 is complete; target Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-11-13 | Phase 5.3 W&W class magic progression | Active | Added source-backed level 1–20 numeric casting tables for Willpower, Technique, and Intellect to the standalone W&W and Academy packs. Tables cover proficiency, cantrips known, spells known, slot maxima, Sorcery Points, Metamagic counts, and two known-spell replacements on levels 2–20. Validation rejects mixed legacy and complete tables, invalid or decreasing rows, duplicate levels, and gaps. Starting spell choices remain the last contiguous creation block after Wand and before Review; the order regression passes. Formatting, locked workspace check, strict Clippy, all 235 tests, strict Academy and both W&W validations, and `doctor` pass with stable Rust 1.99.1. Pack versions are standalone W&W `1.4-storyforge.7`, Academy embedded W&W `1.4-storyforge.8`, and Academy `0.1.6`; no save schema changed. | School feature effects, full spell data, and the level-up learning window remain open. Then continue Guide 13 / Phase 6 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-11-13 | Phase 5.3 W&W page-65 spell catalog | Active | Both W&W catalogs now include all 40 indexed cantrips and 28 indexed first-level spells. Academy offers 40 cantrip and 29 first-level choices per Casting Style; tests enforce those counts, source levels and schools, Casting Style prerequisites, and Anapneo's Healing prerequisite. Calvorio remains a documented page-65/page-71 source mismatch. Engorgio, Expelliarmus, and Stupefy are second-level Charms. Versions are standalone W&W `1.4-storyforge.8`, Academy embedded W&W `1.4-storyforge.9`, and Academy `0.1.7`; no save schema changed. Formatting, locked check, strict Clippy, full workspace tests, strict Academy and standalone W&W validation, and `doctor` pass with stable Rust 1.99.1. | Complete full spell rules text, higher-level entries, school-granted level-up learning, and remaining school-feature effects; then continue Guide 13 / Phase 6 toward Guide 23 / Phase 23 / version `1.23.1`. Keep npm/npx out of scope. |
| 2026-11-13 | Phase 6 root level-up spell learning / Guide 13 | Active | Added atomic `GameCommand::LevelUp` spell learning for one class. It checks known-spell totals against the prior progression row, requires exact cantrip/spell gains from the next row, caps replacements to that row, recalculates slots while preserving spent uses, rejects multiclass progression, and emits a replay-checked `CharacterLeveledUp` event. Ordinary magic learning/replacement remain closed. Save schema 8 supports the event and migrates schemas 2–7; no gameplay state field was added. Formatting, locked workspace check, strict Clippy, all 240 workspace tests and doc tests, strict Academy and standalone W&W validation, and `doctor` pass with stable Rust 1.99.1. The creation-order regression confirms W&W starting spells remain after the wand and immediately before Review. | Add the interactive level-up flow and non-spell progression, then continue target-based effects and metamagic. Keep Phase 6 / Guide 13 active; target Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-11-13 | Phase 6 class resource progression and long rest / Guide 13 | Active | Added `ClassMagicProgression` formulas for Sorcery Point maxima and used them in both W&W catalogs. Atomic level-up now applies the new maximum while preserving spent points. Long rest restores configured `long-rest` resources and current spell slots in a serialized `Rested` event; replay updates aggregate and legacy character views. Save schema 9 accepts schema-8 HP-only rest events with default empty snapshots and migrates schemas 2–8. Standalone W&W is `1.4-storyforge.9`, Academy is `0.1.8`, and embedded W&W is `1.4-storyforge.10`. Formatting, locked workspace check, strict Clippy, 243 workspace tests plus doc tests, strict Academy and W&W validation, and `doctor` pass with stable Rust 1.99.1. | Add the interactive level-up flow and Metamagic choices, then continue target-based spell effects. Keep Phase 6 / Guide 13 active and the endpoint at Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-11-17 | Phase 6 interactive level-up and Metamagic selection / Guide 13 | Active | The transient `u` screen stages configured single-class spell gains, bounded replacements, and profile-defined Metamagic choices until Review. Core requires the exact class-row increase, checks unique IDs against the active option category, stores choices in `CharacterAggregate.selections`, and regenerates them during event replay. W&W starting spells remain the final creation block after Wand and other choices, immediately before Review; the order regression passes. A defaulted `LevelUpSelection` field keeps old events readable, so save schema 9 stays unchanged. Standalone W&W is `1.4-storyforge.10`, Academy is `0.1.9`, and embedded W&W is `1.4-storyforge.11`. Formatting, locked workspace check, strict Clippy, 246 workspace tests plus doc tests, strict Academy validation (9 scenes, 0 warnings/errors), standalone W&W validation (76 options, 0 warnings/errors), and Academy `doctor` pass with stable Rust 1.99.1. | Add Metamagic spending, compatibility and cast transformations; other class/school choices, HP increases, XP thresholds, and target-based effects also remain open. Keep Phase 6 / Guide 13 active; target Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-11-17 | Phase 6 targeted spell effects and spellbook cast flow / Guide 13 | Active | Root spell casts now apply typed damage, healing, resource restoration, round-limited condition records, and story flags to a selected player target or the single duel opponent. The engine groups applications with cast and dice events, replays the command before mutation, and leaves slot/RNG unchanged on rejection. The `p` spellbook uses `z` to stage a target and slot preview, Enter to cast, Tab to switch duel targets, arrows to change slots, and Esc to cancel. Schema 10 defaults duel conditions when loading schema-9 saves. Conditions have no defined mechanical behavior; saves, resistances, area targets, and effect data for the bundled W&W spells remain open. No campaign or ruleset versions changed. Formatting, locked workspace check, strict Clippy, all 260 workspace tests, strict Academy and W&W validation, and Academy `doctor` pass. Guide 13 / Phase 6 remains active; Guide 23 / Phase 23 / version `1.23.1` is still the endpoint, and npm/npx remains out of scope. | Complete the remaining class/school advancement choices, HP/XP advancement, Metamagic spending and transformations, condition rules, and spell data before closing Guide 13. |
| 2026-11-17 | Phase 6 typed Metamagic costs and pairing / Guide 13 | Active | Both W&W catalogs declare typed Metamagic point costs and compatible-option IDs. Twinned Spell costs the spell's base level, with cantrips costing one; Empowered Spell lists its seven allowed pairs. Validation rejects missing or zero fixed costs, self/duplicate pairings, and references outside the same Metamagic category. The field defaults when absent, so no save migration or schema bump was needed. Runtime point spending, cast-time compatibility enforcement, and transformations remain open. Standalone W&W is `1.4-storyforge.11`, Academy is `0.1.10`, and embedded W&W is `1.4-storyforge.12`. Formatting, locked workspace check, strict Clippy, all 264 workspace tests plus doc-test targets, strict Academy and standalone W&W validation, and Academy `doctor` pass. Guide 13 / Phase 6 remains active toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. | Add atomic cast-time resource spending and transformations, then complete remaining feature, condition, HP/XP, and source-backed spell work. |
| 2026-11-17 | Phase 6 generic level-up feature choices / Guide 13 | Active | Class progression rows can declare category/count grants for selectable features. The `u` flow stages options until Review; core validates category, count, availability, uniqueness, and option prerequisites, applies typed option effects after the class level changes, and regenerates the result during event replay. A defaulted `LevelUpSelection` field preserves old events without a save schema bump. Focused core, content-validator, and TUI staging tests pass. The W&W catalogs have not received source-backed class/school progression data; HP/XP gains, Metamagic spending and transformations, condition mechanics, saves, resistances, area targets, and W&W spell effects remain open. Guide 13 / Phase 6 remains active toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. | Source the W&W level-up grants from the supplied rules document, then implement HP/XP and cast-time Metamagic rules. |
| 2026-11-17 | Phase 6 W&W school-feature progression choices / Guide 13 | Active | Both W&W catalogs now define 49 school-filtered feature options at levels 6, 10, 14, and 18, with selected-school and prior-feature prerequisites. All three casting styles receive one choice in the matching progression row. The generic level-up flow persists the feature option and rechecks it during replay. The choices are recorded but their individual mechanics remain open. Starting spell picks remain at the end of creation after the wand and before Review; school-granted spells are automatic at their listed slot level. Standalone W&W is 1.4-storyforge.12, Academy is 0.1.11, and embedded W&W is 1.4-storyforge.13; save schema 10 is unchanged. Formatting, locked workspace check, strict Clippy, all 268 workspace tests plus doc-test targets, strict Academy validation (9 scenes, 0 warnings/errors), standalone W&W validation (125 options, 0 warnings/errors), and Academy doctor pass. | Add the level-3 Intellect school feature grants, level-20 Signature Spell selection, and source-backed feature mechanics. Continue Guide 13 / Phase 6 toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-11-17 | Phase 6 Intellect level-three Diverse Studies / Guide 13 | Active | Intellect level 3 now stages both level-one features from its selected School. Auror Training adds two proficiency choices and Natural Remedies adds one; those groups are conditional on the selected feature and replay checks them in order. The creation category allows zero level-one picks while its level-up grant requires both choices. Starting spells remain at the end of character creation, after Wand and immediately before Review. No save schema changed. Standalone W&W is 1.4-storyforge.13, Academy is 0.1.12, and embedded W&W is 1.4-storyforge.14. Formatting, locked workspace check, strict Clippy, 269 workspace tests plus doc tests, strict Academy validation (9 scenes, 0 warnings/errors), strict standalone W&W validation (137 options, 0 warnings/errors), and Academy doctor pass. | Add level-20 Willpower Signature Spells and continue with the remaining source-backed feature mechanics, HP/XP advancement, and runtime Metamagic work. Guide 13 / Phase 6 stays active toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope. |

| 2026-11-17 | Phase 6 Willpower Signature Spell selection / Guide 13 | Active | At class level 20, Willpower now selects two already-known third-level spells. Both W&W catalogs contain the 22 third-level entries from PDF page 65; the 18 unstarred entries are general class grants, while four starred entries remain school/feature-only and may be selected only if already known. Content validation checks the spell-choice category and level; the TUI filters to known third-level spells; core rejects unknown/wrong-level picks and new or replacement spells above the next class row's highest slot level. Starting level-one spell picks remain after Wand and directly before Review; Signature Spells are a later level-up choice. No save schema change. Verification: formatting, locked workspace check, strict Clippy, 273 workspace tests plus doc tests, strict Academy validation (9 scenes, 0 warnings/errors), standalone W&W validation (159 options, 0 warnings/errors), and Academy doctor pass. Versions: standalone W&W 1.4-storyforge.14, Academy 0.1.13, embedded W&W 1.4-storyforge.15. | Implement Signature Spell free casting and short/long-rest recharge, then continue source-backed feature mechanics, HP/XP advancement, and runtime Metamagic. Guide 13 / Phase 6 remains active toward Guide 23 / Phase 23 / version 1.23.1; npm/npx stays out of scope. |

| 2026-11-17 | Phase 6 Academy Mending Tonic sample recipe / Guide 13 | Active | Academy demo now loads an original Mending Tonic recipe learned through the arrival scene. It uses Common Herb and Clean Water, a unique Brewing Kit, a Wisdom/Potion-making DC 11 check, a 30-minute duration, one Flawed or Standard output, and two Exceptional-quality outputs on an exceptional check. The sample is Academy-only and is not sourced from W&W; healing and Nauseous item-use effects remain unimplemented. Save schema 10 is unchanged. Verification: formatting, locked workspace check, strict Clippy, 273 workspace tests plus doc tests, strict Academy validation (9 scenes, 0 warnings/errors), standalone W&W validation (159 options, 0 warnings/errors), and Academy doctor pass. Versions: standalone W&W 1.4-storyforge.14, Academy 0.1.14, embedded W&W 1.4-storyforge.16. | Continue Guide 13 work on Signature Spell free casting/recharge, source-backed feature mechanics, HP/XP advancement, and runtime Metamagic. Guide 13 / Phase 6 remains active toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-11-17 | Phase 6 Signature Spell free cast and short rest / Guide 13 | Active | Each selected Willpower Signature Spell now grants one level-three cast without a slot; selected use counts persist in existing character resources, replay rejects reuse, and short/long rests restore them. `R` advances one hour, fires schedule hooks, and restores only configured short-rest resources, not HP or spell slots. Narrow backfill upgrades prior W&W patch saves while preserving spent uses; schema 10 remains unchanged. Creation spell steps now require a selected Casting Style and Wand in both visibility and core availability; regression covers all six styles and verifies spells directly precede Review. Formatting, locked workspace check, strict Clippy, all 277 workspace tests/doc-test targets, strict Academy validation (9 scenes, 0 warnings/errors), strict standalone W&W validation (159 options, 0 warnings/errors), and Academy doctor pass. Versions: standalone W&W `1.4-storyforge.15`, Academy `0.1.15`, embedded W&W `1.4-storyforge.17`. | Continue the remaining source-backed feature mechanics, HP/XP advancement, runtime Metamagic, condition rules, and bundled spell effects. Guide 13 / Phase 6 remains active toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-11-17 | Phase 6 runtime Metamagic cost enforcement / Guide 13 | Active | Core now accepts cast commands with learned Metamagic choices, rejects unknown, repeated, or unpaired options, computes typed fixed and Twinned Spell base-level costs, and consumes Sorcery Points for direct and targeted casts. Replay regenerates the cast and rechecks resource state; insufficient points reject without changing spell slots, resources, or RNG. Existing cast command variants remain intact, while new variants carry choices; defaulted resolution fields preserve older events. Three focused core tests cover cost calculation, direct casts, targeted casts, rejection, and replay. No content or save schema changed; versions remain standalone W&W `1.4-storyforge.15`, Academy `0.1.15`, and embedded W&W `1.4-storyforge.17`, with save schema 10. Verification: formatting, locked workspace check, strict Clippy, all 280 workspace tests/doc-test targets, strict Academy validation (9 scenes, 0 warnings/errors), strict standalone W&W validation (159 options, 0 warnings/errors), and Academy doctor pass. Cast-time TUI selection, spell transformations, flexible casting, and other source-backed mechanics remain open. Guide 13 / Phase 6 remains active toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-11-17 | Phase 6 Flexible Casting / Guide 13 | Active | Source-backed Flexible Casting is configured only for Willpower at class level 2 with the PDF's level 1–5 slot costs. The spellbook `f` flow stages slot creation or conversion; core validates Sorcery Points, slot level, the derived resource cap, and one bonus action per duel round, and replay checks the before/after resource and slot snapshots. Temporary slots are consumed before permanent slots and expire on a long rest. New character, rest-event, and combat fields default for older payloads; save schema 10 remains unchanged. Starting spell choices remain the final creation block after Wand and before Review, with content and core gating each spell step on its prerequisites. Verification: formatting, locked workspace check, strict Clippy, all 291 workspace tests plus doc-test targets, strict Academy validation (9 scenes, 0 warnings/errors), standalone W&W validation (159 options, 0 warnings/errors), and Academy doctor pass. Versions: standalone W&W `1.4-storyforge.16`, Academy `0.1.16`, embedded W&W `1.4-storyforge.18`. | Continue Guide 13 with cast-time Metamagic selection, spell transformations, remaining source-backed feature mechanics, HP/XP advancement, conditions, and bundled W&W spell effects. Guide 13 / Phase 6 remains active toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-11-18 | Phase 6 cast-time Metamagic chooser / Guide 13 | Active | The spellbook g chooser stages up to two learned options for a pending cast, previews their Sorcery Point cost, and submits them through the existing core cast commands only on final confirmation. Core continues to enforce learned-option ownership, pair compatibility, costs, and atomic spending; spell transformations remain open. No save schema or pack versions changed. | Formatting, locked workspace check, strict Clippy, all 293 workspace tests, strict Academy validation (9 scenes, 0 warnings/errors), standalone W&W validation (159 options, 0 warnings/errors), Academy doctor, and git diff --check pass. Versions: standalone W&W 1.4-storyforge.16, Academy 0.1.16, embedded W&W 1.4-storyforge.18; save schema 10. | Continue Guide 13 work toward Guide 23 / Phase 23 / version 1.23.1. npm/npx remains out of scope. |
| 2026-11-18 | Phase 6 Willpower Fierce Spell / Guide 13 | Active | The supplied W&W page 11 rule is profile-backed for Willpower at class level 3: spend 2 Sorcery Points per added spell level to raise a leveled cast by one or two levels, capped at the highest available spell-slot level. The spellbook `h` control stages the adjustment; core applies upcast effects at the effective level and atomically spends points on successful direct or targeted casts. Rejected casts do not consume resources; legacy resolution payloads default the increase to zero. No save schema change. | Formatting, locked workspace check, strict Clippy, all 302 workspace tests and doc tests, strict Academy validation (9 scenes, 0 warnings/errors), standalone W&W validation (159 options, 0 warnings/errors), Academy doctor, and git diff --check pass. Versions: standalone W&W 1.4-storyforge.17, Academy 0.1.17, embedded W&W 1.4-storyforge.19; save schema 10. | Continue Guide 13 work toward Guide 23 / Phase 23 / version 1.23.1. Spell transformations, remaining source-backed feature mechanics, HP/XP advancement, condition mechanics, and typed effects for bundled W&W spells remain open; npm/npx remains out of scope. |
| 2026-11-18 | Phase 6 class hit point progression / Guide 13 | Active | W&W uses each class's hit die and Constitution. Review offers the fixed gain or a seeded roll. Core preserves damage and rejects altered rolls during replay. Earlier levels without rolls use the fixed gain. All 306 workspace tests passed, including disk resume from the previous Academy pack. Formatting, locked check, strict Clippy, strict pack validation, and Academy doctor passed. Versions are Academy 0.1.18, embedded W&W 1.4-storyforge.20, and standalone W&W 1.4-storyforge.18. | Continue Guide 13 with XP advancement and open spell and class rules. |
| 2026-11-18 | Phase 6 W&W spell exchanges and Flexible Casting / Guide 13 | Active | The W&W Casting Styles share one limit of two optional level-up exchanges. Cantrips exchange for cantrips. Leveled spells exchange within the next level's slot limit. Review and replay checks pass. Both W&W packs give all three Casting Styles the printed Flexible Casting costs from level 2. All 310 workspace tests, locked check, strict Clippy, both strict pack validations, and Academy doctor passed. Academy is 0.1.19, embedded W&W is 1.4-storyforge.21, and standalone W&W is 1.4-storyforge.19. | Continue the remaining Guide 13 spell effects and class features. |
| 2026-11-18 | Phase 6 Academy shop and crafting route / Guide 13 | Active | New Academy games have a 12-unit purse and 12 inventory slots. The Lantern Row Apothecary sells brewing supplies and a Ward Pin and buys crafted tonic. Tests drive recipe learning, travel, purchases, the armor class change, crafting time, sale, return travel, and disk resume. The supported 0.1.19 migration adds the shop while preserving saved item IDs and rejecting unknown fingerprints. All 313 workspace tests and both strict pack validations passed. Academy 0.1.20 embeds W&W 1.4-storyforge.22. | Continue remaining Guide 13 spell and item effects and character progression. |
| 2026-11-18 | Phase 6 Academy Mending Tonic use / Guide 13 | Active | The inventory can consume a dose. Flawed heals 1d4 and applies Nauseous until scene entry. Standard and Exceptional heal 1d6 + 1 per dose. Core caps healing at maximum HP and rechecks the dice and enemy response before replay applies a duel use. Older saves default to no scene statuses. All 319 workspace tests, strict Clippy, both strict pack validations, and Academy doctor passed. Academy 0.1.21 embeds W&W 1.4-storyforge.23. | Continue remaining Guide 13 spell effects and character advancement. |
| 2026-11-18 | Phase 6 W&W Episkey / Guide 13 | Active | Both catalogs implement the PDF page 73 heal, casting-ability modifier, extra d4 per higher effective cast level, 10-foot visible creature targeting, and bonus-action timing. Core replays casts and checks the original roll. The Academy spellbook records healing in the dice tray and resumes the spent slot and bonus action. Formatting, locked check, strict Clippy, all 323 workspace tests, both strict validations, and Academy doctor passed. Academy 0.1.22 embeds W&W 1.4-storyforge.24. Standalone W&W is 1.4-storyforge.20. Save schema remains 10. | Continue the remaining source-backed spell effects and character advancement in Guide 13. |
| 2026-11-25 | Phase 6 XP thresholds and named awards / Guide 13 | Active | Ruleset-configured XP thresholds gate single-class level-up in core and the TUI. Named scene awards emit replay-checked events, reject duplicate claims, and render through configured character-sheet fields. The Academy brass-seal choice grants 300 XP. Academy and standalone D&D 2014/2024 SRD profiles use the common 5e threshold curve; the supplied W&W PDF specifies no separate XP table, so applying that curve to W&W is an implementation inference. Exact supported Academy and SRD upgrades preserve XP and backfill the seal reward once when save history proves it was claimed. Save schema 10 is unchanged. Formatting, locked workspace check, strict Clippy, 330 workspace tests, strict Academy/W&W/SRD validation, Academy doctor, and git diff check passed. Academy is 0.1.23, embedded W&W 1.4-storyforge.25, standalone W&W 1.4-storyforge.20, and SRDs 0.1.1. | Continue remaining class/school feature mechanics, condition rules, W&W spell effects, saving throws, resistances, area targeting, and multiclass progression. Guide 13 / Phase 6 remains active toward Guide 23 / Phase 23 / version 1.23.1; npm/npx stays out of scope. |
| 2026-11-25 | Phase 6 Stupefy, Rennervate, and ranged spell criticals / Guide 13 | Active | Both W&W catalogs define Stupefy as a 60-foot ranged spell attack that applies Unconscious only on a hit for 100 rounds, with on-hit durations of 600 rounds at slot 3 and 4,800 at slot 4; Rennervate removes that condition from a visible target within 10 feet. In the supported one-opponent duel, Unconscious skips the opponent response and gives attacks against it Advantage. Natural-20 spell attacks double only on-hit damage dice; conditions are not doubled. Replay derives this from the attack roll and rejects a forged single-die damage snapshot. Tests cover hit, miss, upcast duration, range rejection, turn skip, Advantage, counterspell removal, natural-20 damage, replay, and forged payload rejection. The PDF duration-to-round conversion uses six seconds per round; optional beast targeting and broader Unconscious rules remain open. Save schema 10 is unchanged. Content versions are Academy 0.1.24, embedded W&W 1.4-storyforge.26, standalone W&W 1.4-storyforge.21; SRDs remain 0.1.1. Formatting, locked check, strict Clippy, all 334 workspace tests, strict Academy and all ruleset validations, Academy doctor, and diff check pass. | Continue Guide 13 / Phase 6 toward Guide 23 / Phase 23 / version 1.23.1. Broader spell effects and conditions, saving throws, resistances, area targeting, feature mechanics, and multiclass progression remain open; npm/npx stays out of scope. |
| 2026-11-25 | Phase 6 Extended Spell condition-duration transformation / Guide 13 | Active | Added typed `MetamagicTransformation::DoubleConditionDuration` rules to the pack schema and configured Extended Spell in both W&W catalogs for conditions lasting at least 10 six-second rounds, doubled up to 14,400 rounds (24 hours). Core applies the transformation after slot/Fierce upcasting, including ranged-attack on-hit effects, rejects casts with no eligible typed condition before spending resources, and validates the resolved event during replay. The six-second round conversion is an implementation inference; duration-bearing effects outside conditions are not represented. The additive metadata defaults for older content; save schema 10 is unchanged. Academy 0.1.25 / embedded W&W 1.4-storyforge.27 and standalone W&W 1.4-storyforge.22; an exact Academy 1.4-storyforge.26 save upgrade preserves prior state. 337 workspace tests pass. Formatting, locked workspace check, strict Clippy, strict Academy/W&W/2014/2024 validation, Academy doctor, and diff check pass. | Guide 13 / Phase 6 remains active toward Guide 23 / Phase 23 / version 1.23.1. Resistant Spell, broader spell durations/effects, conditions, feature mechanics, saves, resistances, area targeting, and multiclass progression remain open; npm/npx stays out of scope. |
| 2026-11-25 | Phase 6 Reparifors healing / Guide 13 | Active | Both W&W catalogs now implement Reparifors healing as 1d8 plus one additional d8 for each slot level above first. The supplied spell entry gives touch range and no creature-type exclusion; the current numeric target model represents touch as visible within 5 feet, an implementation mapping. Review found and corrected an initial target rule that had wrongly excluded undead and constructs. Disease and named-condition cures remain unsupported; Academy spell-choice summaries now describe the healing supported by this release. Academy 0.1.26 embeds W&W 1.4-storyforge.28; standalone W&W is 1.4-storyforge.23. Save schema 10 is unchanged. The exact supported migration from Academy 0.1.25 with embedded W&W 1.4-storyforge.27 fingerprints preserves prior character state. All 340 workspace tests pass; formatting, locked check, strict Clippy, strict Academy/W&W/2014/2024 validation, Academy doctor, and diff check pass. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1. Most W&W spells, general cure mechanics, conditions, saves, resistances, area targets, feature mechanics, and multiclass progression remain open; npm/npx stays out of scope. |
| 2026-11-25 | Phase 6 Ferula healing / Guide 13 | Active | Both W&W catalogs implement Ferula as twice the spellcasting ability modifier to a visible target within 30 feet at or below half its maximum HP. Core rejects healthier targets atomically, records a modifier-only healing roll, and rechecks the HP threshold and modifier during event replay. Added defaults preserve prior ability-healing events as one modifier with no threshold; save schema 10 is unchanged. Bandaging and Medicine advantage/stabilization benefits remain open. Academy 0.1.27 embeds W&W 1.4-storyforge.29; standalone W&W is 1.4-storyforge.24. The exact Academy 1.4-storyforge.28 to .29 upgrade preserves prior state. All 347 workspace tests pass; formatting, locked check, strict Clippy, strict Academy/W&W/2014/2024 validation, Academy doctor, and diff check pass. Current doctor fingerprints: ruleset 8fe60c913d5e6eb5ba06f73d05ac916989a5a56f077baed3bfc30301fe8fb871; campaign 9abad1c283c74acd6b235f1a9de5d1e5b8457a24159ac292a768c18689af0b10. | Continue Guide 13 / Phase 6 toward Guide 23 / Phase 23 / version 1.23.1; the broader W&W spell list and remaining rule systems stay open. npm/npx remains out of scope. |
| 2026-11-25 | Phase 6 W&W recipe source audit / Guide 13 | Active | Rendered PDF pages 47 and 91–92 confirm Star Grass Salve restores 2d4+2 HP, but the listed potion recipe appendix does not provide its ingredients. Natural Remedies advertises this recipe; no runtime or recipe data was invented. | Keep the recipe unlock open until source or campaign content provides the missing recipe inputs. Continue Guide 13 / Phase 6 toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope. |

| 2026-11-25 | Phase 6 Technique Sorcerous Restoration / Guide 13 | Active | The supplied W&W PDF page 15 says Technique regains four expended Sorcery Points after a short rest at class level 20. A typed resource recovery rule now gates this amount by class and level, caps restoration at the maximum, and leaves full long-rest recovery intact. Both W&W catalogs validate the setting. No saved field changed; schema 10 remains unchanged. All 351 workspace tests pass; formatting, locked check, strict Clippy, strict Academy/W&W/2014/2024 validation, Academy doctor, and diff check pass. Academy is 0.1.28, embedded W&W is 1.4-storyforge.30, standalone W&W is 1.4-storyforge.25; the doctor fingerprints are ruleset `81748828f3838d9e59419915dccc20c6bfba2d479dfebbbfcd873aacdc05346e` and campaign `0b2ba797bc84bd930708d4b1fc0b396fc0e54077a35c202347ea46967b4160bb`. | Continue Guide 13 / Phase 6 toward Guide 23 / Phase 23 / version `1.23.1`; broader rules remain open and npm/npx remains out of scope. |

| 2026-11-25 | Phase 6 Bombarda cantrip / Guide 13 | Active | The W&W PDF page 67 defines Bombarda as one ranged attack within 60 feet for 1d10 bludgeoning damage, gaining one die at character levels 5, 11, and 17. `RangedSpellAttack` now supports typed, ordered on-hit cantrip scaling; core resolves the added damage into the single attack, applies it only on a hit, and replays the recorded effects. The serde-defaulted field keeps earlier spell events readable; save schema 10 is unchanged. Both W&W catalogs validate the source behavior. Academy 0.1.29 / embedded W&W 1.4-storyforge.31 and standalone W&W 1.4-storyforge.26. The exact .30-to-.31 Academy save upgrade preserves state. All 358 workspace tests pass; formatting, locked check, strict Clippy, strict Academy/W&W/2014/2024 validation, Academy doctor, and diff check pass. Doctor fingerprints: ruleset `1354712a15e4975769e48db025e2283328cd70443d087d280283081cdcbb38e9`; campaign `8d20c7e6ee0d0ae74d6a9ae810f51530fac1b140fbbcbcca08e46146c9725cb1`. | Continue Guide 13 / Phase 6 toward Guide 23 / Phase 23 / version `1.23.1`; remaining spells and mechanics stay open. npm/npx remains out of scope. |
| 2026-11-25 | Phase 6 Furnunculus cantrip / Guide 13 | Active | The W&W PDF page 67 defines one ranged spell attack within 60 feet for 1d4 psychic damage, plus Disadvantage on the target's next attack roll; damage gains one d4 at levels 5, 11, and 17. Both W&W catalogs now contain the typed attack, scaling, and ruleset-configured `attack_rolls_by` condition. In the supported one-opponent duel, a hit applies Disadvantage to the opponent response and the one-round condition expires after that response. Ruleset fields use serde defaults; save schema 10 is unchanged. Academy is 0.1.30 / embedded W&W 1.4-storyforge.32; standalone W&W is 1.4-storyforge.27. Exact Academy .31-to-.32 migration and resume pass. All 361 workspace tests and doc-test targets pass; formatting, locked check, strict Clippy, strict Academy/W&W/2014/2024 validation, Academy doctor, and diff check pass. Doctor fingerprints: ruleset `ff50808dec20469facad01dd33723ee3bf93f0b7b5ebf50030f623c510cb75de`; campaign `b341622698b0914b13f8dad4be906d79814ada61647cd19d1d7bd7a416691f85`. Manual TUI playtest remains to be performed. | Continue Guide 13 / Phase 6 toward Guide 23 / Phase 23 / version `1.23.1`; broader spell support and rules remain open. npm/npx remains out of scope. |
| 2026-11-25 | Phase 3 hidden-choice validation / Guide 09 review | Active | Guide 23 continuity review found that TUI filtering hid choices, but the root selection payload omitted the `hidden` state. `SceneChoiceSelection.hidden` now defaults false for older command payloads and the core resolver rejects hidden choices alongside disabled or unsatisfied-condition choices. Focused tests `unavailable_scene_choice_is_rejected_without_side_effects` and `old_scene_choice_payload_defaults_hidden_to_false` pass; the latest full workspace run passes all 361 tests. The rejection preserves gameplay state and RNG; save schema is unchanged. Guide 09 now documents the implemented root command, typed scene content and check events, and marks relationship/proficiency extensions as design-only. Manual UI verification remains pending. | Continue the active Guide 13 / Phase 6 work toward Guide 23 / Phase 23 / version `1.23.1`; do not start npm/npx packaging. |
| 2026-11-25 | Phase 6 Brackium Emendo healing / Guide 13 | Active | The W&W PDF page 67 defines Brackium Emendo as a 4th-level Healing spell: 5d10 plus the spellcasting ability modifier, with +1d10 per slot level above 4th. Both catalogs now include it in all three Casting Style grants. Touch maps to a visible target within five feet, matching the numeric target model. Only healing is implemented; the source's exhaustion level remains explicitly unsupported. Academy 0.1.31 / embedded W&W 1.4-storyforge.33; standalone W&W 1.4-storyforge.28. The exact .32-to-.33 migration preserves save state; schema 10 is unchanged. The content, spellbook preview/cast/save/resume, and version-32 migration tests pass. All 363 workspace tests pass; formatting, locked workspace check, strict Clippy, doc tests, strict Academy/W&W/2014/2024 validation, Academy doctor, and diff check pass. Doctor fingerprints: ruleset `52efbb421bb194125af836e49a46b47f4bf4665fabd3d4c0d2fdbbd1adb0f88d`; campaign `6711243af12d30794dc7b769b8b1b371bec95da18f3781facc5d9679db88e15e`. Manual spellbook playtest remains pending. | Continue Guide 13 / Phase 6 toward Guide 23 / Phase 23 / version `1.23.1`; remaining spell effects and mechanics stay open. npm/npx remains out of scope. |

| 2026-11-25 | Phase 6 Densaugeo attack and upcasting / Guide 13 | Active | The W&W PDF page 70 defines Densaugeo as a first-level Curse with a 60-foot ranged spell attack; a hit deals 2d8 psychic damage and gives the target Disadvantage on its next attack, with +1d8 per slot above first. Both W&W catalogs now use the typed ranged attack, `attack_rolls_by` condition, and on-hit slot scaling through 9th level. In the one-opponent duel the one-round condition applies to the opponent response and expires after it. Content and spellbook tests cover both packs, level-2 scaling, disadvantage, slot spending, and save/resume. The exact Academy .34-to-.35 migration preserves state; save schema 10 is unchanged. Academy 0.1.33 / embedded W&W 1.4-storyforge.35; standalone W&W 1.4-storyforge.30. All 369 workspace tests pass; formatting, locked check, strict Clippy, doc tests, strict Academy/W&W/2014/2024 validation, Academy doctor, and diff check pass. Doctor fingerprints: ruleset `90bcd764d17c866291d259435c046bebcc106a379735062daa14c13ad988f5a2`; campaign `f0361e7a00fe13abbd79bd4023c8af571ed4f16e2012f2c2ceb35ee954b7eef7`. Manual spellbook playtest remains pending. | Continue Guide 13 / Phase 6 toward Guide 23 / Phase 23 / version `1.23.1`; remaining W&W spells and mechanics stay open. npm/npx remains out of scope. |
| 2026-11-25 | Phase 23 documentation review loop / Guide 23 | Active | Re-ran the Guide 23 documentation checks after the Densaugeo update. The docs set has 38 Markdown files and all have ledger rows; every Guide file has an even code-fence count; local links pass; scans found no mana references outside Guide 23, private-pack launch paths, or unresolved implementation markers. Reviewed the Guide 06 Create: matches as Before examples that identify exact files; future-work matches remain marked as early tutorial scaffolds or explicit open rules, including Guide 13. External Guide 13 and REVIEW-LEDGER now record Densaugeo, current pack versions, 369 tests, and doctor fingerprints. Runtime work remains Phase 6; Guide 13 is still partial. Guide 21 npm/npx remains out of scope. | Continue source-backed Phase 6 implementation toward Guide 23 / Phase 23 / version 1.23.1; do not advance the phase until the required guides and runtime checkpoints are complete. |
| 2026-11-25 | Phase 6 Diffindo creature save / Guide 13 | Active | The W&W PDF page 70 defines Diffindo's creature effect as a Dexterity save within 30 feet: failure takes 4d4 slashing and success halves it. Both W&W catalogs use typed `SavingThrow` branches. Core records/replays the d20, DC, target modifier, branch effects, and half-damage flag. Opponent bonuses are authored per duel; the Academy Rain Wraith uses Dexterity +2 as demo content (not a PDF stat). Missing opponent bonuses reject without slot/RNG use. Academy .35-to-.36 migration backfills that value; standalone W&W is .31; Academy is .34; schema 10 is unchanged. A core test covers both outcomes, replay, forged snapshots, and rejection; content validates both packs and missing abilities; the TUI spellbook test checks preview, cast, and save/resume. All 374 workspace tests pass; formatting, locked check, strict Clippy, doc tests, strict validations, doctor, and diff check pass. Doctor fingerprints: ruleset `f1ebf871b1b91995a8c23f2bb411096ccca880c38546406307d3390af5fe61e3`; campaign `23d4132b04aa7bd3ee05362dc7e9dc85b3b68ec1f59d0cc84ff2e7e36eec3a3a`. Manual TUI playtest remains pending. | Continue Guide 13 / Phase 6 toward Guide 23 / Phase 23 / version `1.23.1`; Diffindo object cutting, upcast effects, and remaining broader spell rules remain open. npm/npx remains out of scope. |
| 2026-11-25 | Phase 23 documentation review loop / Guide 23 | Active | Applied Guide 23 to the Diffindo work: reconciled source behavior, typed effect/content contracts, migration, focused test commands, manual spellbook steps, and open clauses across OpenSpec and external Guide 13. Runtime documentation reports 374 workspace tests and the current pack versions/fingerprints. Guide 13 remains partial; Guide 21 npm/npx stays out of scope. | Continue source-backed Phase 6 work; do not mark Phase 23 / version `1.23.1` complete until the required runtime and guide checkpoints pass. |
| 2026-11-25 | Phase 6 Rictusempra incapacitation / Guide 13 | Active | The W&W PDF page 86 defines Rictusempra as a 1st-level Charm with a 60-foot ranged spell attack; a hit incapacitates the target and halves its speed until the start of the caster's next turn. Both W&W catalogs now implement the attack and an incapacitating condition. In the supported one-opponent duel the opponent skips its response, which realizes incapacitation; speed reduction is not modeled because combat has no movement-speed actions, and both pack descriptions disclose this. Academy 0.1.35 / embedded W&W 1.4-storyforge.37; standalone W&W 1.4-storyforge.32. The exact Academy .36-to-.37 upgrade preserves state; schema 10 is unchanged. All 376 workspace tests pass, alongside formatting, locked check, strict Clippy, doc tests, strict Academy/W&W/2014/2024 validation, doctor, and diff check. Doctor fingerprints: ruleset `bfac48c6404793a289e8d6bdd3c4c46d3c8874a6c7db4af72313e84aba538b52`; campaign `093977f7935da559638ca8c7835563216d74303937d546f946fa1684b7dd1d8d`. Manual TUI playtest remains pending. | Continue Guide 13 / Phase 6 toward Guide 23 / Phase 23 / version `1.23.1`; speed reduction and broader spell mechanics remain open. Starting spell picks stay after Wand and immediately before Review. npm/npx remains out of scope. |
| 2026-11-25 | Phase 23 documentation review loop / Guide 23 | Active | Applied the Guide 23 review loop after Rictusempra: reconciled the PDF clause, both pack definitions, duel limit, version migration, focused tests, and manual check across OpenSpec, Guide 13, and REVIEW-LEDGER. Current runtime status is Academy 0.1.35 / embedded W&W .37 / standalone W&W .32, with 376 passing workspace tests and current doctor fingerprints recorded. The documentation set remains 38 Markdown files; all files have ledger rows, Guide fences are balanced, local links resolve, and the prescribed scans found no mana references outside Guide 23, private-pack launch paths, or unresolved implementation markers. Guide 13 remains runtime-partial in Phase 6. Guide 21 npm/npx remains out of scope. | Continue source-backed Phase 6 implementation toward Guide 23 / Phase 23 / version `1.23.1`; do not advance the phase until the required guides and runtime checkpoints are complete. |
| 2026-11-25 | Phase 6 Flipendo save and damage / Guide 13 | Active | The W&W PDF page 74 defines Flipendo as a visible creature within 60 feet making a Strength save: failure deals 1d10 bludgeoning and knocks the target back and prone; success deals half damage and a shorter push, without prone. Both W&W catalogs now implement the source Strength save and full/half damage branches. Knockback and prone remain open because movement and standing actions are not modeled, and pack spell descriptions disclose the limit. The Academy Rain Wraith Strength +1 is demo-authored, not a PDF stat. Academy 0.1.36 / embedded W&W 1.4-storyforge.38; standalone W&W 1.4-storyforge.33. Exact .37-to-.38 migration adds Strength while preserving Dexterity +2; schema 10 is unchanged. All 378 workspace tests pass; formatting, locked check, strict Clippy, doc tests, strict Academy/W&W/2014/2024 validation, Academy doctor, and diff check pass. Doctor fingerprints: ruleset `d68706f97e15dea27a5d5e08fc3b204a27a1cec64b736e55ebf32cb903399f7a`; campaign `d5746881903beadb801b639007e791fff0b5caba2daa42c6a5c0f35c38d3e68c`. Manual TUI playtest remains pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; Flipendo push/prone, Rictusempra speed reduction, and broader spell mechanics remain open. Spell choices stay after Wand and immediately before Review. npm/npx remains out of scope. |
| 2026-11-25 | Phase 23 documentation review loop / Guide 23 | Active | Reapplied the review loop after Flipendo. All 38 Markdown files have ledger rows; the 32 Guide files have balanced code fences; local Markdown links resolve; the prescribed scans report no terminology hits, private-pack launch paths, or unfinished implementation markers. Guide 13 and the external ledger now record Academy 0.1.36 / embedded W&W .38 / standalone W&W .33, 378 passing tests, and current doctor fingerprints. Guide 13 remains runtime-partial in Phase 6; spell choice stays after Wand and before Review. Guide 21 npm/npx stays out of scope. | Continue Phase 6 toward Guide 23 / Phase 23 / version `1.23.1`; advance the phase only when its guide and runtime checkpoints are complete. |
| 2026-11-25 | Phase 6 Deprimo save and upcasting / Guide 13 | Active | The W&W PDF page 70 defines Deprimo's visible creature target within 120 feet, Strength save, 5d8 bludgeoning on failure, half damage on success, and +1d8 per slot above 3rd. Both W&W catalogs implement the creature branch and disclose that ritual casting, prone, and flat-surface collapse are unsupported. SavingThrow now supports defaulted nested upcast steps; same-type bonus dice combine with base damage inside both branches, preserving a single damage roll for save halving. Academy 0.1.37 / embedded W&W 1.4-storyforge.39; standalone W&W 1.4-storyforge.34. Exact .38-to-.39 compatibility preserves schema-10 saves. All 384 workspace tests pass, including the Deprimo spellbook preview/cast test; fmt, locked check, strict Clippy, doc tests, strict campaign and ruleset validation, doctor, and diff check pass. Doctor fingerprints: ruleset `c080cbfe4418f366276516928632971c6fc46aaa37c79c8f71db21010ea48ac2`; campaign `b27778eb9b12856fb14d3f22450577da8f2bc16535d587c476a3c2e582b4bf8c`. Manual TUI playtest remains pending; starting spell selection stays after Wand and before Review. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-11-25 | Phase 23 documentation review loop / Guide 23 | Active | Applied the five-pass Guide 23 review to Guide 13's Deprimo runtime slice. The chapter records destinations, spell/effect data, validation and replay behavior, tests, manual play steps, exact pack versions, and current verification. Runtime remains partial in Phase 6; current statuses are Academy 0.1.37 / embedded W&W .39 / standalone W&W .34 with 384 passing tests. Existing spell choices remain after Wand and before Review. npm/npx packaging remains excluded. | Continue reviewing and completing sequential guide/runtime checkpoints; do not mark Phase 23 / version `1.23.1` complete until its required work is done. |
| 2026-11-25 | Phase 7 quest core foundation / Guide 14 | Active | Added serializable quest/objective definitions, progress, conditions, and transition events in `storyforge-core/src/quest.rs`. The deterministic evaluator supports flag, visited-scene, and objective-state predicates; processes objective chains in a bounded loop; fails required objectives; and emits typed reward events once. Five tests cover legacy progress defaults, pre-discovery progress, completion/reward deduplication, failure, objective chains, and invalid references. All 389 workspace tests pass; formatting, locked workspace check, strict Clippy, doc tests, Academy strict validation, standalone W&W strict validation, Academy doctor, and diff check pass. This is the core foundation only: progress is not yet wired into `GameState`, root commands/events, loaded content, or UI, and save-schema impact remains deferred to that integration. | Continue Guide 14 with replay-checked state integration and campaign loading/validation before deadlines, journal, classes, puzzles, and exams. Keep the goal at Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-11-26 | Phase 7 quest root integration / Guide 14 | Active | `GameState.quests` persists progress; `StartQuest` and `ReevaluateQuests` dispatch typed events, and replay regenerates transitions from registered rules before applying authored rewards. Tests cover unmet-start rejection without progress/RNG mutation, forged reward rejection, current save round-trip, and schema-10-to-11 migration. Quest definitions with no required objectives are rejected. All 394 workspace tests pass; formatting, locked check, strict Clippy, doc tests, strict Academy/W&W/2014/2024 validation, Academy doctor, and diff check pass. Guide 14 remains partial: campaign loading/validation, deadlines, journal, school, puzzles, and exams are open. Phase 6 / Guide 13 remains the active project phase. | Continue source-backed Guide 13 work, then proceed through guides in order toward Guide 23 / Phase 23 / version `1.23.1`; keep npm/npx out of scope. |
| 2026-11-26 | Phase 23 documentation review loop / Guide 23 | Active | Applied the five review passes to Guide 14. It now names exact files and current commands/events, distinguishes implemented runtime from planned school/puzzle/exam work, records save schema 11, migration, tests, and verification. The docs set has 38 Markdown files and 32 guides; all files have ledger rows, fences are balanced, local links resolve, and the prescribed scans have no matches. | Continue Guide 13 / Phase 6 until required runtime work is complete; do not advance to Phase 23 / version `1.23.1` until the intervening guides are complete. npm/npx remains out of scope. |
| 2026-11-26 | Phase 6 Conjunctivia / Guide 13 | Active | The W&W PDF page 69 defines Conjunctivia as a 90-foot ranged spell attack for 4d8 necrotic damage, with blindness for up to 1 minute, an end-of-turn Constitution save against the caster's DC, vulnerability for magically resistant creatures, and +1d8 per slot above 3rd. Both W&W packs now use typed effects; core records/replays the damage multiplier and condition save. Missing save modifiers reject without spending a slot or RNG. Added fields default for old payloads, so save schema 11 needs no bump. Academy 0.1.38 / embedded W&W 1.4-storyforge.40; standalone W&W 1.4-storyforge.35. Exact .39-to-.40 save migration passes. All 402 workspace tests pass; fmt, locked check, strict Clippy, strict Academy/W&W/2014/2024 validation, Academy doctor, and diff check pass. Doctor fingerprints: ruleset `f9f71e16fc547656b316a8f7f5b9de57cf569f95da5c301c3596693458fc2fd3`; campaign `f34af9ecfcc97df442f662f947e5895af0b4befb7d2d90cb339cc6480f4239e6`. The manual playtest remains pending. | Continue Phase 6 / Guide 13; general resistance, area effects, and remaining W&W rules are open. Keep the target at Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-11-26 | Phase 6 Sagittario arrows and upcasting / Guide 13 | Active | The W&W PDF page 86 defines Sagittario as a 150-foot ranged spell attack for 1d8 piercing damage plus the casting ability modifier; each slot above 1st adds one separately rolled arrow, with arrows selectable against one or multiple targets. Both W&W catalogs now use typed casting-modifier damage and per-slot attack metadata. The current duel sends all arrows to its one selected opponent; multi-target splitting remains open. Core records and replays each attack and damage roll; the spellbook preview and save/resume show the upcast flow. Added fields default for old events, so schema 11 remains current. Academy 0.1.39 / embedded W&W 1.4-storyforge.41; standalone W&W 1.4-storyforge.36. Exact .40-to-.41 save migration passes. All 409 workspace tests pass; formatting, locked check, strict Clippy, strict Academy/W&W/2014/2024 validation, Academy doctor, and diff check pass. Doctor fingerprints: ruleset `0012299836291da88a318c01732d2f0303d72c92bbd6d0591024c2415aa5fdf8`; campaign `c897d4f828e051d4f442b50adf28244df8e4e73e9df0694f1c42423f6561e240`. Manual TUI playtest remains pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; multi-target splitting and remaining W&W spell effects remain open. npm/npx stays out of scope. |
| 2026-11-26 | Phase 6 Petrificus Totalus / Guide 13 | Active | The W&W PDF page 83 defines a 60-foot ranged spell attack that knocks a being prone and paralyzes it on a hit for up to one minute; slot level 3 permits beast targets. Both W&W packs now use typed target and condition rules. Paralysis blocks the one-opponent duel response and forces Strength/Dexterity saves to fail; replay verifies forced outcomes. The spellbook retains a beast target at lower slots, and rejected casts spend neither slot nor RNG. Concentration break handling and melee critical-hit behavior remain open. Defaulted condition/save fields keep schema 11. Academy 0.1.40 / embedded W&W 1.4-storyforge.42; standalone W&W 1.4-storyforge.37. Exact .41-to-.42 save migration and .36-to-.37 standalone compatibility pass. All 417 workspace tests pass; formatting, locked check, strict Clippy, strict Academy/W&W/2014/2024 validation, Academy doctor, and diff check pass. Doctor fingerprints: ruleset `0bb4ecb203e172e5e46ea3fc306b2a628c9ca92bbd49c4393315c891214610d0`; campaign `4309794f36438c7ada0b4c54612e52a7edecfa6146eb622430fce3aeec365b84`. Manual TUI playtest remains pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; broader W&W spell effects remain open. npm/npx stays out of scope. |
| 2026-11-26 | Phase 6 Flipendo knockback / Guide 13 | Active | The W&W PDF page 74 defines full damage and a push of 5 feet per spellcasting modifier on a failed Strength save, versus half damage and a fixed 5-foot push on success. Both W&W packs use typed `Knockback` effects; current duel distance is updated and event replay checks pushed feet and before/after snapshots. Nonpositive modifiers yield zero push; prone remains open until standing actions exist. Academy 0.1.42 / embedded W&W 1.4-storyforge.44; standalone W&W 1.4-storyforge.39. Exact .43-to-.44 Academy save migration and .38-to-.39 standalone compatibility pass; schema 11 is unchanged. All 422 tests pass with fmt, locked check, strict Clippy, strict Academy/W&W/2014/2024 validation, doctor, and diff check. Doctor fingerprints: ruleset `f64d89a95f90d28b78deb7781b44498672da1315d2be6cf6b19c83803c7c2593`; campaign `4b9a97e3c394441060e96c7f4ec5791db7b25171fc1c90ffeabeb00d48837940`. Manual playtest remains pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; starting spell choice stays after Wand and before Review. npm/npx remains out of scope. |
| 2026-11-26 | Phase 6 Reparifors character-choice summaries / Guide 13 | Active | The three Academy Reparifors choices now describe healing, upcasting, and the optional removal of one active Blinded, Deafened, Paralyzed, or Poisoned condition; they also disclose that disease cure is not modeled. Runtime cure behavior is unchanged. Academy 0.1.43 / embedded W&W 1.4-storyforge.45; standalone W&W remains 1.4-storyforge.39 because no parallel creation options exist. Exact .44-to-.45 Academy save migration passes; schema 11 is unchanged. All 423 tests pass with fmt, locked check, strict Clippy, strict Academy/W&W/2014/2024 validation, doctor, and diff check. Doctor fingerprints: ruleset 82bf0fca076fc4f8cd64d05de7c4278d0b15e810a2a62df01199992f0312e9e1; campaign bad2043bf88f1818a5030f925e6cced44631e2e3fb3867e2164feb295d8aba1b. Manual playtest remains pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; starting spell choice stays after Wand and before Review. npm/npx remains out of scope. |
| 2026-11-26 | Phase 5.3 school bonus-spell grants / Guide 07 | Verified | Both W&W catalogs now model the School of Magic spell tables and the Legilimens and Secret-Keeper feature grants. Creation and level-up automatically learn eligible bonus spells from their active source and slot threshold; provenance replays from serializable events, bonus spells do not consume class known-spell capacity, and class replacement cannot remove them. The Academy `.45` to `.46` content migration preserves existing known spells as legacy choices and backfills only missing grants. Academy 0.1.44 / embedded W&W 1.4-storyforge.46; standalone W&W 1.4-storyforge.40; save schema 11 unchanged. All 423 workspace tests pass. Formatting, locked check, strict Clippy, strict Academy/W&W/2014/2024 validation, Academy doctor, and diff check pass. Doctor fingerprints: ruleset `0ed9bea0443da8026662ed543d60cd56f9312be4d9f82056ee7f0a109b5b64fc`; campaign `cd4937ea27fb38fb0ea85a83eb9edc286193803f23adf77a211aa40fc933613a`. | Full spell text, complete higher-level class spell options, and remaining school-feature effects remain open. Guide 13 / Phase 6 remains active; continue toward Guide 23 / Phase 23 / version `1.23.1`. npm/npx remains out of scope. |
| 2026-11-26 | Phase 23 documentation review / Guide 23 | Active | Reconciled Guide 07, Guide 13, Guide 23, this ledger, and OpenSpec with automatic School of Magic and feature spell learning, bonus-spell provenance/count/replacement rules, and the exact Academy `.45` to `.46` compatibility behavior. The spell selector remains at the end of creation after Wand and before Review; these school grants are automatic and do not add a manual selection step. Verification and current fingerprints are recorded in the Phase 5.3 guide and Guide 13. | Guide 13 remains active in Phase 6. Continue sequential implementation and Guide 23 review through version `1.23.1`, without npm/npx packaging. |
| 2026-11-26 | Phase 5.3 manual character creation playtest / Guide 07 | Verified | Completed an Academy character in an isolated 80x24 TUI copy, inspected the configured sheet and spellbook, then quit and resumed. The visible flow placed Wand before the final class spell choices and Review immediately after them. Mara Vale's name, HP 8/8, AC 15, two first-level slots, four cantrips, and three known spells persisted after resume. Existing ignored campaign saves and backups were not used. | The 36-case creation fixture covers the other House/Casting Style/Student's Pack combinations. Continue active Phase 6 / Guide 13 work toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-11-26 | Phase 6 Sectumsempra / Guide 13 | Active | The W&W PDF page 86 defines a 60-foot ranged spell attack followed by a Constitution save. Both W&W catalogs now apply 10d6 slashing plus 5d6 at the end of the target's next turn on failure; success halves both rolls. Upcasting adds 2d6 to the immediate damage per slot above 4th, while delayed damage remains 5d6. Core persists and replays the scheduled trigger; save schema 11 stays unchanged. Standalone W&W `.40` to `.41` and Academy `.46` to `.47` compatibility pass, including exact prior Academy fingerprints `0ed9bea0443da8026662ed543d60cd56f9312be4d9f82056ee7f0a109b5b64fc` / `cd4937ea27fb38fb0ea85a83eb9edc286193803f23adf77a211aa40fc933613a`. Academy 0.1.44, embedded W&W 1.4-storyforge.47, standalone W&W 1.4-storyforge.41. All 428 workspace tests pass; formatting, locked check, strict Clippy, strict Academy/W&W validation, Academy doctor, and diff check pass. Current fingerprints: ruleset `5807fc671ab51ffb7b027b5e0714b8081bff718393e92dada936b4c17e56d8cf`; campaign `9a4e178668596efa39cf40ea95564a1e4f6d51fd616b8f3ec8c036f66bbce6d4`. Manual TUI playtest remains pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; remaining spell effects and broader resistance/area mechanics remain open. npm/npx stays out of scope. |
| 2026-11-26 | Phase 6 Melofors / Guide 13 | Active | PDF page 80's Melofors now has matching typed definitions in standalone and Academy W&W packs: a visible opponent within 60 feet makes a Wisdom save, and failure applies a 10-round blinded/deafened condition with repeat Wisdom saves at the end of its turns. In the current duel, blinded attacks grant Advantage against the target and Disadvantage to its attacks. Reparifors can remove this condition as an active blinded/deafened effect. Core verifies both catalogs, success/failure, expiry on a later save, replay, and rejection when the save modifier is missing. The extra targets at higher slots remain unsupported until multi-target casting exists. Save schema 11 is unchanged. Academy 0.1.44 / embedded W&W 1.4-storyforge.48; standalone W&W 1.4-storyforge.42. Migration from Academy .47 accepts its exact published fingerprints `5807fc671ab51ffb7b027b5e0714b8081bff718393e92dada936b4c17e56d8cf` / `9a4e178668596efa39cf40ea95564a1e4f6d51fd616b8f3ec8c036f66bbce6d4`; standalone .41-to-.42 compatibility passes. All 438 workspace tests pass; formatting, locked check, strict Clippy, strict Academy/W&W/2014/2024 validation, doctor, and diff check pass. Current doctor fingerprints: ruleset `c0f90d6728d60225d7ba3b7f411cdf566b401554587e52616a94c30c83e3929e`; campaign `7c862f80082d68f1595079332b9bd8f75225b5f52251e9c062d83e491bbaa78c`. Manual TUI playtest remains pending. | Continue Phase 6 / Guide 13 with source-backed spell slices; additional targets, broader conditions, and other W&W effects remain open. Guide 23 / Phase 23 / version `1.23.1` is still the goal; npm/npx stays out of scope. |
| 2026-11-26 | Phase 23 documentation review / Guide 23 | Active | Applied all five review passes to the Guide 13 Melofors entry. The source description, target range, save branches, condition duration, end-turn save, attack modifiers, Reparifors cure interaction, limitation on higher-slot additional targets, content versions, exact save compatibility, test evidence, and manual play instructions are documented. Markdown inventory, links, and code fences are checked in the external review ledger. | Continue sequential guides after the active Phase 6 / Guide 13 runtime scope is complete; do not advance to Guide 23 / version `1.23.1` yet. npm/npx remains out of scope. |
| 2026-11-26 | Phase 6 Confringo / Guide 13 | Active | PDF page 69 defines a 90-foot point-targeted blast: each creature in a 10-foot-radius sphere makes a Dexterity save, taking 8d6 fire damage on failure or half on success; slots above 3rd add 1d6 and increase radius by 5 feet. Both W&W packs implement the typed save/damage/upcast slice against the duel's single selected opponent. The blast radius, additional creatures, and ignition of unattended flammable objects remain open. Academy 0.1.44 / embedded W&W 1.4-storyforge.49; standalone W&W 1.4-storyforge.43. Exact Academy .48-to-.49 fingerprint migration and standalone .42-to-.43 compatibility pass. Save schema 11 is unchanged. Content, spellbook cast/preview, migration, strict validation, and save/resume checks pass; all 441 workspace tests pass. Current doctor fingerprints: ruleset `21a0fb4ae9acbc8a2e323c88f52a48da90dcaeb1daefc1a18ee016347ecefa44`; campaign `cbcceef130dc65268dfa559bc90486d784272e40b2b678b7b2c107a276658e80`. Manual TUI playtest remains pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; area targeting and other W&W spell effects remain open. npm/npx remains out of scope. |
| 2026-11-27 | Phase 23 documentation review / Guide 23 | Active | Applied all five passes to the Confringo entry in Guide 13. The external reference was converted to searchable private Markdown with original PDF page markers, and PDF page 69 was visually checked for the two-column layout. Guide 13 documents source mechanics, the single-opponent boundary, exact version/migration behavior, focused checks, and manual expectations. The external ledger now reports 38 Markdown files, 32 Guide files, 38 file rows, balanced guide fences, 52 local links with none broken, and clean prescribed scans. Runtime remains Phase 6 / Guide 13; the manual Confringo playtest is still pending. | Continue the sequential guide work toward Guide 23 / Phase 23 / version `1.23.1`; do not start npm/npx packaging. |
| 2026-11-27 | Phase 6 Confringo duel-local area / Guide 13 | Active | Typed Area resolution now centers on a visible combatant; the player and the one duel opponent each save when within radius, using one shared damage roll. PDF scaling adds 1d6 damage and 5 feet per slot above 3rd. Free-space centers, more actors, and flammable-object ignition remain open. Academy .49-to-.50 exact fingerprint migration and standalone .43-to-.44 compatibility pass; save schema 11 is unchanged. All 444 workspace tests pass, with formatting, locked check, strict Clippy, strict pack validation, doctor, and diff check. Doctor fingerprints: ruleset 632faae48fe45b854998c70349b4656696f64c315233f78502877e87705f682e; campaign 4e91b2463667ffab2f37b64d1671c98611044aa2354d9115fed36029463fa94f. Manual TUI playtest remains pending. | Continue remaining Phase 6 spell, condition, and resistance work toward Guide 23 / Phase 23 / version 1.23.1; npm/npx stays out of scope. |
| 2026-11-27 | Phase 23 documentation review / Confringo follow-up | Active | Guide 13 and Guide 23 now state the source radius, duel-local target geometry, separate saves, shared damage roll, upcast growth, exact versions and migration, automated evidence, and pending manual check. The private searchable PDF extraction retains original page anchors. Docs validation confirms 38 Markdown files, 32 Guide files, 38 ledger rows, balanced fences, 52 resolving local links, and no matches in the three prescribed scans. | Continue sequential guide reviews after required Phase 6 runtime work; keep npm/npx packaging out of scope. |
| 2026-11-27 | Phase 6 Expulso duel-local area / Guide 13 | Active | PDF page 73 defines a 90-foot point-targeted 10-foot sphere. Both W&W catalogs now model a selected visible combatant as center, per-creature Constitution saves, one shared 4d8 thunder roll, half damage on success, and a 10-foot push of a failed-save non-center creature. Upcasting adds 1d8 per slot above 3rd. Free-space centers, the center displacement, more actors, unsecured objects, and the audible boom remain unsupported. Defaulted fields keep save schema 11. Academy .50 to .51 exact migration and standalone .44 to .45 compatibility pass. All 448 workspace tests pass; formatting, locked check, strict Clippy, strict Academy/W&W/2014/2024 validation, doctor, and diff check pass. Current doctor fingerprints: ruleset 8bab1e27b73d02262c68dd1f3444b06becdd56352670df52da9c2918e40a7b6a; campaign d1c5178b90e7d1f59f2e302a221f888d21c1d0ab3216304608d2e76a2ddf4f5a. Manual TUI playtest remains pending. | Continue remaining Phase 6 spell, condition, and resistance work toward Guide 23 / Phase 23 / version 1.23.1; npm/npx stays out of scope. |
| 2026-11-27 | Phase 23 documentation review / Expulso | Active | Applied the five Guide 23 passes to the Expulso record in external Guide 13. The source rule, typed area push, replay snapshot, serialization default, exact compatibility, focused verification, documented limitations, and manual playtest are recorded. The external inventory has 38 Markdown files, 32 Guide files, and 38 file-status rows; Guide fences are balanced, 52 local links resolve, and all three prescribed scans return no matches. Runtime remains Phase 6 / Guide 13 and the manual TUI playtest is pending. | Continue Guide 13 runtime work toward Guide 23 / Phase 23 / version 1.23.1; npm/npx packaging remains out of scope. |
| 2026-11-27 | Phase 6 Heightened Spell / Guide 13 | Active | W&W PDF page 11 Heightened Spell now uses a typed transformation: a selected target has Disadvantage on its first save against the cast. In the current area model, that is the selected center; other targets and later saves remain normal. Spells without a save reject the option. Cast and save snapshots default for old events, so schema 11 remains current. Academy embedded W&W .51 to .52 accepts exact prior fingerprints 8bab1e27b73d02262c68dd1f3444b06becdd56352670df52da9c2918e40a7b6a / d1c5178b90e7d1f59f2e302a221f888d21c1d0ab3216304608d2e76a2ddf4f5a; standalone .45 to .46 compatibility passes. All 450 workspace tests pass; formatting, locked check, strict Clippy, strict Academy/W&W/2014/2024 validation, doctor, and diff check pass. Current doctor fingerprints: ruleset e57c5470087b8bb341812ef94efea97abf295a96d7ab6aad1971d4475fb2ae4c; campaign 1506bf6a95f68e262a14f4e7e72e5f4291b84b09f6153511a3bafe07f4e66e75. Manual TUI playtest remains pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; Resistant Spell, other Metamagic, broader spell targeting, and remaining class features are still open. npm/npx stays out of scope. |
| 2026-11-27 | Phase 6 Quickened Spell / Guide 13 | Active | W&W PDF page 11 Quickened Spell is now a typed transformation costing 2 Sorcery Points. It changes a one-action spell to a bonus action for that cast; spells with other casting times reject before resource use. Core records and replay-checks the cast and turn state. The bonus-action spell restriction allows only a cantrip for the following action spell. Cast snapshots default for earlier events, so save schema 11 remains current. Academy 0.1.45 / embedded W&W 1.4-storyforge.53; standalone W&W 1.4-storyforge.47. Exact Academy .52-to-.53 migration accepts prior ruleset fingerprint e57c5470087b8bb341812ef94efea97abf295a96d7ab6aad1971d4475fb2ae4c and campaign fingerprint 1506bf6a95f68e262a14f4e7e72e5f4291b84b09f6153511a3bafe07f4e66e75; standalone .46-to-.47 compatibility passes. All 453 workspace tests pass. Formatting, locked check, strict Clippy, strict Academy/W&W/2014/2024 validation, Academy doctor, and diff check pass. Doctor fingerprints: ruleset 2554b2b82e669bca4bbf05fb932133e42933c8d0985c6639febab5d2c7bc0f05; campaign 22c27e0911d2f76d8551dc58e233c3135442da93f48c9d0f148de98e745dbc95. Manual TUI playtest remains pending; the separate Lightning-Fast Wand class feature is still open. | Continue Phase 6 / Guide 13 through the remaining source-backed work toward Guide 23 / Phase 23 / version 1.23.1. npm/npx remains out of scope. |
| 2026-11-27 | Phase 6 Quickened Spell and Lightning-Fast Wand / Guide 13 | Active | W&W PDF pages 11 and 16 define the base Quickened Spell transformation and Charms exception. Quickened costs 2 Sorcery Points and changes a one-action spell to a bonus action; the normal follow-up action is cantrip-only. Typed Lightning-Fast Wand effects grant Quickened Spell without using a learned-option pick and allow a leveled action spell afterward. Both W&W catalogs validate the grant and exception; core derives behavior from the active feature, and cast resolution, replay, TUI preview, and save checks cover it. Defaulted event fields keep schema 11 current. Academy 0.1.46 / embedded W&W 1.4-storyforge.54; standalone W&W 1.4-storyforge.48. Exact Academy .53-to-.54 migration accepts previous ruleset fingerprint `2554b2b82e669bca4bbf05fb932133e42933c8d0985c6639febab5d2c7bc0f05` and campaign fingerprint `22c27e0911d2f76d8551dc58e233c3135442da93f48c9d0f148de98e745dbc95`; standalone .47-to-.48 compatibility passes. All 457 workspace tests pass. Formatting, locked check, strict Clippy, strict Academy/W&W/2014/2024 validation, Academy doctor, and diff check pass. Current doctor fingerprints: ruleset `f19665e1e4dd8248bdcd271d0458a9aa8d73a13e28c4ea9dba9fdf7dd3394e66`; campaign `f99521d15163875b915f2f07b326610e98ba3a52373879a2b915864adc31b0c9`. Manual TUI playtest remains pending. | Continue Phase 6 / Guide 13 through the remaining source-backed work toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |

| 2026-11-27 | Phase 6 Finite Incantatem / Guide 13 | Active | W&W PDF page 74 defines a 30-foot, 2nd-level dispel. Both packs use typed DispelSpell; active conditions retain source spell and effective level, selection is explicit or seeded random, Transfiguration and legacy conditions without source metadata are excluded, and spells at or below the cast slot end automatically. Higher-level spells require a spellcasting check against DC 10 + source level unless the caster has Jinxes level-18 Unravelling Magic, a validated feature reference that guarantees success and is verified during replay. Objects, non-condition magical effects, and targets outside the single-opponent duel remain unsupported. Defaulted fields keep save schema 11 unchanged. Academy 0.1.48 / embedded W&W 1.4-storyforge.56; standalone W&W 1.4-storyforge.50. Exact Academy .55-to-.56 migration accepts previous fingerprints ddb15bb050aa79d38ff2476304365ecf080a1b4aa2e326d4817a78cd4c0369f2 / 4ec676f73d5b08d05316518a2b554ec7341504fd0bc4c7a3088d13b630394be9; standalone .49-to-.50 compatibility passes. All 469 workspace tests pass; formatting, locked check, strict Clippy, strict Academy/embedded/standalone W&W and D&D 2014/2024 validation, Academy doctor, and diff check pass. Doctor fingerprints: ruleset 3f6d4d6e8fc228678f959e4c6d8d4bb0621ddf0dad3efb3393345b0771a8e17c; campaign 43e1cfd947c3621176f43fb394d992a507131681bfff9df5ac4041b60c4080c8. Manual TUI playtest remains pending. | Continue Phase 6 / Guide 13 through Resistant Spell and remaining source-backed runtime work, then proceed guide by guide toward Guide 23 / Phase 23 / target 1.23.1; keep npm/npx out of scope. |
| 2026-11-27 | Phase 23 documentation review loop / Finite Incantatem | Active | Applied the five Guide 23 review passes to the updated Guide 13 implementation record, including Unravelling Magic, feature-reference validation/replay, `.56` / `.50` pack versions, migration hashes, 469 tests, and manual playtest steps. The private page-marked Markdown extraction remains a search aid. External documentation checks report 38 Markdown files, 32 Guide files, 38 file-status rows, 45 resolving local links, balanced Guide fences, and no matches in the three prescribed scans. Runtime remains Phase 6 / Guide 13; continue sequentially toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-11-27 | Phase 6 Resistant Spell / Guide 13 | Active | Willpower's PDF page-11 feature now stages a defensive-only increase at 1 Sorcery Point per level, caps it at the highest available slot, records it on condition source levels for Finite Incantatem, and leaves normal upcast effects unchanged. The spellbook `r` control previews cost and spends only on confirmation. Direct/targeted commands and event replay carry the defaulted value; save schema 11 remains current. Spell Deflection still needs reactions, and Reparifors has no source-level comparison yet. Academy 0.1.49 / embedded W&W 1.4-storyforge.57; standalone W&W 1.4-storyforge.51. Exact Academy .56-to-.57 fingerprints: `3f6d4d6e8fc228678f959e4c6d8d4bb0621ddf0dad3efb3393345b0771a8e17c` / `43e1cfd947c3621176f43fb394d992a507131681bfff9df5ac4041b60c4080c8`; standalone .50-to-.51 compatibility is covered. All 476 workspace tests pass; formatting, locked check, strict Clippy, strict Academy/embedded/standalone W&W and 2014/2024 SRD validation, and Academy doctor pass. Doctor fingerprints: `cbb9185d64ad561f4fbdbb94d29fd4e43abecdceb3de0cd8e105899761001bab` / `b12ef6c6a82cad8e68fbcc6c5c63c784217bdb55f0f1c65f3d93320e93582076`. Manual TUI playtest remains pending. | Continue Phase 6 / Guide 13 through remaining source-backed runtime work toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx stays out of scope. |
| 2026-11-27 | Phase 23 documentation review loop / Resistant Spell | Active | Reviewed the Guide 13 Resistant Spell entry against the page-marked W&W Markdown reference and the original PDF layout. The record separates implemented Finite Incantatem resistance checks from unsupported Spell Deflection reactions and Reparifors source-level checks. Updated source mechanics, class unlock, cost, cap, TUI control, compatibility, tests, and manual play notes. The refreshed external docs inventory has 38 Markdown files, 32 Guide files, and 38 file-status rows; all 45 local Markdown links resolve, Guide fences are balanced, and the three prescribed scans return no matches. | Continue guide-by-guide review toward Guide 23 / Phase 23 / version `1.23.1`; do not start npm/npx packaging. |

| 2026-11-27 | Phase 6 Reparifors source-level threshold / Guide 13 | Active | Reparifors now checks its effective cure level against each matching condition's recorded source level. The equal-or-higher threshold is an implementation inference from PDF pages 11 and 85; source-less legacy conditions remain eligible. The spellbook filters overlevel conditions, healing works without a cure pick, targeted rejection precedes resource/RNG changes, and replay recomputes eligibility. Save schema 11 remains current. Academy 0.1.50 / embedded W&W 1.4-storyforge.58; standalone W&W 1.4-storyforge.52. Academy .57-to-.58 exact migration and standalone .51-to-.52 compatibility pass. All 478 workspace tests pass; formatting, locked check, strict Clippy, strict Academy/embedded/standalone W&W and D&D 2014/2024 validation, doctor, and diff check pass. Doctor fingerprints: 3b802ecbb7de8a44f9e7d4f1721c2cd16c183d169e8c70192a618128f0249c6a / 4edd5ec580c73a4dceceb0207b1bd269eb60e67fcb7f6446a1c608d30bac7222. Manual TUI playtest remains pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; npm/npx stays out of scope. |
| 2026-11-27 | Phase 23 documentation review loop / Reparifors | Active | Applied the five Guide 23 passes to the new Reparifors threshold record. External scans find no mana, private-pack path, or unfinished-implementation hits. Inventory: 38 Markdown files, 32 Guide files, 38 file-status rows, 52 resolving local links, and 32 guides with balanced fences. Staged and unstaged external diff checks pass. The readable page-marked Markdown extraction remains the search aid, with the original PDF used where layout affects meaning. Manual TUI playtest remains pending. | Continue sequentially through the remaining OpenSpec work toward Guide 23 / Phase 23 / version 1.23.1; do not start npm/npx packaging. |
| 2026-11-27 | Phase 6 Depulso creature push / Guide 13 | Active | W&W PDF page 70 Depulso now uses typed Knockback in both packs: one visible creature within 60 feet is pushed 5 feet plus five times the casting ability modifier, with 10 more feet per spell level above 3rd. Replay recomputes the distance; the defaulted upcast field keeps save schema 11 current. Object targets, the worn/carried Strength contest, and additional actors remain unsupported. Academy 0.1.51 / embedded W&W .59; standalone W&W .53. Academy .58-to-.59 migration checks prior fingerprints 3b802ecbb7de8a44f9e7d4f1721c2cd16c183d169e8c70192a618128f0249c6a / 4edd5ec580c73a4dceceb0207b1bd269eb60e67fcb7f6446a1c608d30bac7222; standalone .52-to-.53 compatibility passes. All 475 workspace tests pass; formatting, locked check, strict Clippy, strict Academy/embedded/standalone W&W and D&D 2014/2024 validation, Academy doctor, and diff check pass. Doctor fingerprints: 89958f1ae9f4e20785266d9d2d476e4b60a6377705746bc38b83150c371f82b5 / 00da0ff77eb4202e6c6f104b7f1799d06890c1e75714ccbedff5961bb97faef7. Manual TUI playtest remains pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; broader actor/target and spell support remain open; npm/npx stays out of scope. |
| 2026-11-27 | Phase 23 documentation review loop / Depulso | Active | Applied all five Guide 23 passes to the Depulso entry. A private 118-page Markdown edition now preserves PDF page headings, fixed-width columns, and page links; rendered page 70 was checked for the two-column wording. Guide 13 records the typed effect, duel boundary, upcast arithmetic, replay and save defaults, exact compatibility, focused evidence, full verification, and manual steps. The PDF's worn/carried contest remains unsupported. External inventory: 38 Markdown files, 32 Guide files, 38 file-status rows, 48 resolving local links, and balanced fences. The three prescribed scans return no matches. The external working-tree diff check passes; its cached diff reports pre-existing whitespace in unrelated staged files, which were left untouched. Manual TUI playtest remains pending. | Continue sequentially toward Guide 23 / Phase 23 / version 1.23.1; do not start npm/npx packaging. |
| 2026-11-27 | Phase 6 Digitus Wibbly start-of-turn save / Guide 13 | Active | W&W PDF page 71 Digitus Wibbly is implemented in both packs as a 60-foot ranged spell attack that applies Disadvantage on attack rolls for up to ten duel rounds and allows a Dexterity save at the start of each target turn. Core projects newly applied conditions before the opponent response, resolves the start save first, applies Disadvantage on failure, and removes the condition on success. Replay validates timing and outcome. The target remains the one modeled duel opponent; mapping one minute to ten six-second rounds is an implementation assumption. Defaulted timing fields keep schema 11 current. Academy 0.1.52 / embedded W&W 1.4-storyforge.60; standalone W&W 1.4-storyforge.54. Academy .59-to-.60 checks prior fingerprints 89958f1ae9f4e20785266d9d2d476e4b60a6377705746bc38b83150c371f82b5 / 00da0ff77eb4202e6c6f104b7f1799d06890c1e75714ccbedff5961bb97faef7; standalone .53-to-.54 compatibility passes. All 486 workspace tests pass; formatting, locked check, strict Clippy, strict pack/profile validation, and doctor pass. Manual TUI playtest remains pending. | Continue Phase 6 / Guide 13 through the remaining source-backed work toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-11-27 | Phase 23 documentation review loop / Digitus Wibbly | Active | Applied all five Guide 23 passes to the Guide 13 Digitus Wibbly record. The page-indexed private Markdown copy supports page lookup; the original PDF page 71 was checked for its two-column wording. The entry records range, attack, start-of-turn Dexterity save, duration, one-opponent boundary, the six-second round assumption, replay/save compatibility, focused evidence, and manual play steps. The external audit reports 38 Markdown files, 32 Guide files, 38 file-status rows, 50 resolving local links, balanced Guide fences, and no matches in the three prescribed scans. Manual TUI playtest remains pending. | Continue sequentially toward Guide 23 / Phase 23 / version 1.23.1; npm/npx packaging stays out of scope. |
| 2026-11-27 | Phase 6 Exhilaro fear-save ward / Guide 13 | Active | W&W PDF page 72 Exhilaro now grants Advantage only on saving throws whose failure branch applies a condition tagged Frightened. The visible 30-foot target and ten-minute ward are supported within the one-opponent duel; ten minutes maps to 100 six-second rounds. Unrelated saves remain normal, and Advantage cancels Disadvantage. Ritual casting and the concentration-based laughter, incapacitation, repeat-save, and low-Intelligence rules remain unsupported. Both W&W packs use defaulted typed condition tags, so save schema 11 is unchanged. Academy 0.1.53 / embedded W&W 1.4-storyforge.61; standalone W&W 1.4-storyforge.55. Exact Academy .60-to-.61 prior fingerprints: 9f456986b82e65c4ee1d0161437ce12309a8eb3fd06e187a7c6a2b8924cf6fa4 / 9b82a196f3b1e0f9c10f658f52c394604d88265c2abec7b8b75fb36fc90f833b; standalone .54-to-.55 compatibility passes. All 490 workspace tests pass; formatting, locked check, strict Clippy, strict pack/profile validation, and Academy doctor pass. Doctor fingerprints: 7eeae96194bb5c8c9b238d21d2322b98900f34a492f0318d1a67745806426ead / 63465227a7666f441cb4b819087160a8d39da20e714fc91d2f9b14955bc2adbb. Manual TUI playtest remains pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; remaining Exhilaro mechanics and broader W&W spell support remain open; npm/npx stays out of scope. |
| 2026-11-27 | Phase 23 documentation review loop / Exhilaro | Active | Reviewed the Exhilaro record against page-indexed Markdown and the original PDF page 72. The five passes distinguish its supported ten-minute fear-save ward from ritual casting and concentration-based laughter/incapacitation rules that the current duel does not model. The external documentation sweep reports 38 Markdown files, 32 Guide files, 38 file-status rows, 51 resolving local Markdown links, balanced Guide fences, and no matches in the three prescribed scans. Manual TUI playtests remain pending. | Continue sequentially toward Guide 23 / Phase 23 / version 1.23.1; do not start npm/npx packaging. |
| 2026-11-27 | Phase 6 Unshakable Nerves / Guide 13 | Active | W&W PDF page 22 defines Unshakable Nerves as Advantage on saves against becoming frightened. Both packs now declare typed `GrantSaveAdvantageAgainst(frightened)` on the existing Healing School feature. Core applies it only when the player is the save target and the failure branch would apply a frightened-tagged condition; unrelated effects and opponent saves are unchanged. Validation requires a matching condition tag and rejects using the passive directly on an option. No saved fields changed, so schema 11 remains current. Academy 0.1.54 / embedded W&W 1.4-storyforge.62; standalone W&W 1.4-storyforge.56. Exact Academy .61-to-.62 fingerprints: `7eeae96194bb5c8c9b238d21d2322b98900f34a492f0318d1a67745806426ead` / `63465227a7666f441cb4b819087160a8d39da20e714fc91d2f9b14955bc2adbb`; standalone .55-to-.56 compatibility passes. All 492 workspace tests pass; formatting, locked check, strict Clippy, strict pack/profile validation, and doctor pass. Doctor fingerprints: `025677c7c9e21ac406523a4da17cd9162567f90a18afd025f22b480ed824cdbf` / `0fe9fbe4af77ac2172216ee98df2a0376f6f7513616c78282271ae5537e833b5`. Manual feature creation/save-resume checks remain pending; UI testing of hostile incoming saves awaits that combat action. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-11-27 | Phase 23 documentation review loop / Unshakable Nerves | Active | Applied the five Guide 23 passes to the feature implementation record. Source PDF page 22 was checked against the page-indexed private Markdown edition. The entry distinguishes the feature's typed active effect from unsupported incoming-save UI, records target and failure-branch behavior, catalog validation, migration and save compatibility, test evidence, and manual feature/save-resume steps. | Continue sequentially toward Guide 23 / Phase 23 / version `1.23.1`; do not start npm/npx packaging. |
| 2026-11-27 | Phase 6 Incendio initial save and damage / Guide 13 | Active | W&W PDF page 78 supports Incendio's 90-foot range, initial Dexterity save, 3d6 fire damage with half on success, and 2d6 per slot above 2nd. Both packs now encode this one-creature initial save with typed effects. Concentration, free-ground placement, additional creatures, repeat saves and damage, ignition, and continued burning remain open. Academy 0.1.55 / embedded W&W 1.4-storyforge.63; standalone W&W 1.4-storyforge.57. Exact Academy .62-to-.63 prior fingerprints: `025677c7c9e21ac406523a4da17cd9162567f90a18afd025f22b480ed824cdbf` / `0fe9fbe4af77ac2172216ee98df2a0376f6f7513616c78282271ae5537e833b5`; standalone .56-to-.57 compatibility passes. All 494 workspace tests pass; formatting, locked check, strict Clippy, strict Academy/W&W/2014/2024 validation, and Academy doctor pass. Doctor fingerprints: `aa57b041f3f1c37929e9f37c649b3df5214f3ac9fcd506ac3ae366df869da38b` / `22750a644b59e45391125dc01123748d652f5807c2a2a44d92556df536f81cf1`. Manual TUI playtest remains pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; keep npm/npx out of scope. |
| 2026-11-30 | Phase 6 Orbis initial effect / Guide 13 | Active | W&W PDF page 82 Orbis now requires a visible, known-grounded opponent of known size Large or smaller within 60 feet. Failure on a Dexterity save deals 3d6 bludgeoning and applies the modeled restrained attack modifiers for ten six-second rounds; each slot above 2nd adds 1d6. Unknown, airborne, too-large, hidden, and out-of-range targets reject before resource or RNG mutation. Concentration, repeat crushing, Strength save/check escapes, extra creatures, movement prevention, and Dexterity-save disadvantage remain open. Academy Rain Wraith size/ground facts are fixture assumptions; .63-to-.64 migration backfills them for active Rain Wraith encounters. Defaulted fields keep schema 11; standalone .57-to-.58 compatibility passes. All 500 workspace tests pass; formatting, locked check, strict Clippy, strict pack/profile validation, and Academy doctor pass. Doctor fingerprints: ruleset `6819f2ed3ac4e6de7d71d0a4fd43d9441486014b81c93bb7c80a4353e0515949`, campaign `b1bf281ebf5e4fe3cb9123613da94424cdcd68dcee82e6877628d8272a7d9da2`. Manual TUI playtest remains pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-11-30 | Phase 23 documentation review loop / Orbis | Active | Applied the five review passes to the Guide 13 Orbis entry. PDF page 82 was checked against the reflowed page-indexed Markdown edition. The record covers grounded/size target facts, the initial-save effect, round conversion, defaults and migration, unsupported clauses, evidence, and manual steps. Character-creation spell order remains Wand, starting spell picks, then Review. External inventory: 38 Markdown files, 32 Guides, 38 file-status rows, 56 resolving local links; Guide fences balance and prescribed scans are clean. Manual TUI playtest remains pending. | Continue sequentially toward Guide 23 / Phase 23 / version `1.23.1`; do not start npm/npx packaging. |
| 2026-11-30 | Phase 6 Orbis Dexterity saves / Guide 13 | Active | W&W page 82 applies restraint. Both W&W catalogs now set typed `disadvantage_on_saves` for Dexterity, following the [5e SRD Restrained condition](https://media.wizards.com/2023/downloads/dnd/SRD_CC_v5.1.pdf#page=359). Core applies it to spell saves and repeat saves, accounts for earlier removals in a turn, and validates roll mode during replay. Content rejects unknown and duplicate ability IDs. Academy 0.1.57 embeds W&W 1.4-storyforge.65. Standalone W&W is 1.4-storyforge.59. Academy .64-to-.65 preserves active restraint in save schema 11. All 503 workspace tests pass. Formatting, locked check, strict Clippy, strict Academy and ruleset validation, doctor, and focused save checks pass. Doctor fingerprints: `efa71f52c07ba3f13de4be417f07099b7b1ac42345ce446cbffbabcdf8f929ec` / `8c068a0d67f6bdb64fa0e0b2726470e99c7cc7b3d41de2691c16da9bfb3eb36a`. | Live terminal playtest pending. Concentration, repeat crushing, Strength escape, and movement remain open. |
| 2026-11-30 | Guide 23 review of Orbis Dexterity saves | Active | The five passes cover source, ruleset contract, replay and save continuity, terminal steps, and verification. All 57 local links resolve across 38 Markdown files, 32 guides have balanced code fences, the 38 matrix rows cover the inventory, and all three prescribed scans are clear. | Phase 6 / Guide 13 remains active toward Guide 23 / Phase 23 / 1.23.1. |
| 2026-11-30 | Phase 6 Orbis concentration / Guide 13 | Active | W&W page 82 requires concentration. Both catalogs mark Orbis as a concentration cast. The duel ends the previous effect before resolving a new concentration spell. Damage to the caster records a Constitution save at DC max(10, half damage). A failed save drops the linked effects. Core tests cover enemy damage, self-inflicted spell damage, lapse before an enemy strike, recasting, invalid content, and altered replay. Academy 0.1.58 embeds W&W 1.4-storyforge.66. Standalone W&W is 1.4-storyforge.60. The Academy .65-to-.66 fingerprint upgrade retains active restraint in schema 11. All 508 tests, strict Clippy, locked check, pack and profile validation, doctor, and focused migration checks pass. Doctor fingerprints: `ba24e888f582d09e01708e36bfe9f23221927eafb7f4291b54b456658b2fc011` / `79f3d61b8e4efb9da7141fab9ff925cffc101486d57ea37b260c533d301e9d72`. | Live terminal playtest pending. Voluntary release, repeat crush, the Strength escape check, and movement remain open. |
| 2026-11-30 | Guide 23 review of Orbis concentration | Active | Reviewed source, spell and damage contracts, persistence, terminal steps, and verification. All 58 local links resolve across 38 Markdown files covered by 38 status rows. All 32 guides have balanced fences and the three prescribed scans pass. | Continue from Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1. |
| 2026-11-30 | Orbis repeat actions / Phase 6 Guide 13 | Active | Both catalogs add the sustained crush action, a Strength save for half damage, and a distinct Strength ability check to escape. The Academy Rain Wraith spends its turn attempting escape. The player can release concentration without a turn. New casts capture original effective level and DC. Old saves recover those values from their cast record or use base damage and current DC when the record is absent. Academy .66-to-.67 backfills the Rain Wraith check. Standalone .60-to-.61 is compatible. Academy 0.1.59 embeds W&W 1.4-storyforge.67. Save schema 11 remains current. All 514 tests pass, including menu keyboard actions, altered replay rejection, and save migration. Strict Clippy, locked check, strict content validation, and doctor pass. Current fingerprints are `9475594ec4ef7069ef49eacea41d8d6500a357ccf83cf97c025bf07f8808fe9c` / `50137964d0a8bd3bdee7a019221c5b48e131bde58199a7495e90d234f9d26358`. | Live terminal playtest and movement remain open. |
| 2026-11-30 | Guide 23 review of Orbis repeat actions | Active | Reviewed page 82, action and damage contracts, event replay, the schema 11 save path, and the duel menu and manual steps. 59 local links resolve across 38 Markdown files. The 32 Guides have balanced code fences and the three prescribed scans pass. | Continue from Phase 6 / Guide 13 toward Guide 23 / Phase 23 / 1.23.1. |
| 2026-11-30 | Phase 6 authored one-opponent movement / Guide 13 | Active | Optional encounter-authored exact feet movement is validated in core and content. The player moves once per round using derived speed without spending an action or resources; the opponent approaches before its response and cannot attack beyond its authored range. Typed Halved/Stopped condition restrictions implement Rictusempra, Orbis, paralysis, and Unconscious movement. Distance and move-use state are replay-checked and saved. Academy .67-to-.68 checks prior fingerprints `9475594ec4ef7069ef49eacea41d8d6500a357ccf83cf97c025bf07f8808fe9c` / `50137964d0a8bd3bdee7a019221c5b48e131bde58199a7495e90d234f9d26358`; standalone .61-to-.62 compatibility passes. Schema 11 remains current. All 519 workspace tests pass; formatting, locked check, strict Clippy, strict campaign/ruleset/profile validation, and Academy doctor pass. Current doctor fingerprints: `7b8b4c627e773b1d372a9773f9fa1feded9c250b1e1562cbeb190a74bc8740fe` / `6c1c3abcf7c09094abaa197eaf6f17d26f0264d471ce4ca0f359217e34cee17a`. Manual terminal playtest remains pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; maps, terrain, other combatants, reactions, remaining W&W rules, and npm/npx packaging remain open or out of scope. |
| 2026-11-30 | Guide 23 documentation review / authored movement | Active | Applied the five review passes to Guides 10 and 13. The external inventory has 38 Markdown files, 32 Guides, 38 file-status rows, 61 resolving local links, balanced Guide fences, and no matches in the three prescribed scans. PDF pages 82 and 86 were checked against the private searchable Markdown edition. | Phase 6 / Guide 13 remains active toward Guide 23 / Phase 23 / version `1.23.1`; do not start npm/npx packaging. |
| 2026-11-30 | Phase 6 Protego action defense / Guide 13 | Active | W&W PDF pages 60 and 84 were checked. Protego targets only the caster and applies +5 AC for 100 duel rounds using a typed condition; distinct condition AC bonuses stack and same-target instances refresh. This is a partial action-cast approximation: dedication upkeep and its break conditions, reaction timing, shield facing/redirection, and the low-level enemy spell-attack ward remain open. Academy 0.1.62 / embedded W&W 1.4-storyforge.70; standalone W&W 1.4-storyforge.64. Academy .69-to-.70 compatibility checks prior fingerprints `f9c104039d9b80b78797a518f4aef62674c1c7d27a1ef09284e845a6f5118d83` / `8af6e130ce74f92f9f75289ab7113804044af118e445691b1e176c7ff14ca5b0`; standalone .63-to-.64 compatibility passes. Save schema 11 remains current. All 526 workspace tests, fmt, locked check, strict Clippy, strict Academy/embedded/standalone W&W and 2014/2024 SRD validation pass; doctor is ok with fingerprints `deb37293a43ace3831f9af4dd1d73b96bf1d46d7452732bb3651806498c7a7f9` / `88e6deb70d8cf7031e0bb7e99ec342013588defd547857d414b4d4aef9194a2d`. Manual TUI playtest remains pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; keep npm/npx out of scope. |
| 2026-11-30 | Phase 6 Protego dedication upkeep / Guide 13 | Active | The typed `SpellCasting.dedication` marker now configures Protego in both W&W packs. `MaintainDedication`, `DedicationMaintained`, and `DedicationEnded` are replay-checked; upkeep consumes the player's action, missed upkeep removes the AC condition before the opponent response, and spell casts, failed damage concentration saves, or incapacitation end supported dedications. Movement stays free. `CombatState.dedication_upkeep_due` defaults true for legacy saves; schema 11 remains current. Academy .70-to-.71 compatibility checks prior fingerprints `deb37293a43ace3831f9af4dd1d73b96bf1d46d7452732bb3651806498c7a7f9` / `88e6deb70d8cf7031e0bb7e99ec342013588defd547857d414b4d4aef9194a2d`; standalone .64-to-.65 patch compatibility passes. Academy is 0.1.63 / embedded W&W .71; standalone W&W is .65. All 533 workspace tests, formatting, locked check, strict Clippy, strict Academy/embedded/standalone W&W and 2014/2024 SRD validation pass. Doctor is ok with fingerprints `c5efbdfeb356f3b8c6d6403d0ca3919ecb2fcf369107cd5ad4aee72b480157a0` / `5bae3abbffb739b27558a7c84c37eb9feb37ceb2ffeb3751b89af6370f3ba42a`. An isolated 80×24 smoke run created Mara Vale through Review and confirmed Wand before starting spells. Saved events show Protego targeting the player, AC 19 (base 14 plus 5), a failed Constitution save ending one cast, and a later cast active at 99 rounds. Full maintenance-menu selection and save/resume playtesting remain pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; keep npm/npx out of scope. |
| 2026-11-30 | Phase 23 documentation review loop / Protego | Active | Rechecked the W&W PDF's dedication definition on page 60 against Protego on page 84. Updated both pack descriptions and the project status; the final five-pass audit covers implemented upkeep, supported breaks, compatibility, verification, and manual steps. The external inventory has 38 Markdown files, 32 Guides, 38 status rows, and 62 resolving local links; Guide fences balance and the prescribed scans return no matches. An isolated TUI smoke run partially verified creation and Protego; full maintenance selection and save/resume remain pending. | Continue sequentially toward Phase 23 / version `1.23.1`; do not start npm/npx packaging. |
| 2026-11-30 | Phase 6 Petrificus dedication upkeep / Guide 13 | Active | PDF page 83 defines Petrificus Totalus as a dedication; the general upkeep and break clauses are on page 60. Both W&W catalogs now set the typed dedication marker for the existing ranged attack and prone/paralysis effects. The shared action upkeep, missed-upkeep expiration, spell-cast break, Constitution damage save, and incapacitation handling apply. Constitution validation and pack-definition tests cover both catalogs. Academy .71-to-.72 compatibility checks prior fingerprints `c5efbdfeb356f3b8c6d6403d0ca3919ecb2fcf369107cd5ad4aee72b480157a0` / `5bae3abbffb739b27558a7c84c37eb9feb37ceb2ffeb3751b89af6370f3ba42a`; standalone .65-to-.66 is compatible. Academy is 0.1.64 / embedded W&W .72; standalone W&W is .66. Save schema 11 remains current. The workspace passes 535 tests, formatting, locked check, strict Clippy, strict Academy/embedded/standalone W&W and 2014/2024 SRD validation. Doctor is ok with fingerprints `45e561dbdeb07754c9d2bdac4b02d5ed8f88424f82d3e68f63402a4be7979e58` / `10e8d0761f860187b5a06d852b41cf64e8a0be09196ddf53b5cd7c3976d5dd7b`. Full manual upkeep selection and save/resume remain pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; keep npm/npx out of scope. |
| 2026-11-30 | Phase 6 Protego Maxima / Guide 13 | Active | PDF page 84 defines the 2nd-level Charm's +3 AC dedication. Both W&W catalogs grant it to all three Casting Styles and use the shared replay-checked upkeep engine for the self-only action cast. Reaction casting, triggering-attack timing, shield direction/redirection, and the Strength/Dexterity save damage clause remain open. Academy .72-to-.73 checks prior fingerprints `45e561dbdeb07754c9d2bdac4b02d5ed8f88424f82d3e68f63402a4be7979e58` / `10e8d0761f860187b5a06d852b41cf64e8a0be09196ddf53b5cd7c3976d5dd7b`; standalone .66-to-.67 compatibility passes. Academy 0.1.65 / embedded W&W .73; standalone W&W .67. Save schema 11 remains current. All 538 tests, formatting, locked check, strict Clippy, strict Academy/embedded/standalone W&W and 2014/2024 SRD validation pass. Doctor is ok with fingerprints `b881f19f85a84f32619c53f0d949bc9a9259b839a42c4f335dec3f407c3f435a` / `b7bc31f39b3f873973a9702a2e06d4c5fd797c19d72c226f3ab91bca0a041af8`. Manual UI and save/resume checks remain pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; keep npm/npx out of scope. |
| 2026-11-30 | Phase 6 Protego Maxima save damage / Guide 13 | Active | W&W PDF page 84 save damage is modeled in typed condition metadata: an active Protego Maxima condition prevents immediate and save-attached delayed damage on a successful Strength/Dexterity save and halves damage on failure. Core resolution and replay share the outcome; content validation requires unique known save abilities. Reaction casting, triggering-attack protection, shield direction/redirection, and hostile spellcasting against the player remain unsupported. Academy 0.1.66 / embedded W&W 1.4-storyforge.74; standalone W&W 1.4-storyforge.68. Academy .73-to-.74 exact compatibility and standalone .67-to-.68 patch compatibility pass; schema 11 remains current. All 541 workspace tests, formatting, locked check, strict Clippy, strict pack/profile validation, and doctor pass. Doctor fingerprints: `4f1d330cfc9dba535b6ef8ebd460ce87ec8c556d7b00b953aa667e2aafa1e36a` / `6855257b765c58e8bc808d984dd3db91c0fecfdd281e21f950cb2eac747f14fe`. Core fixture tests cover the rule; manual TUI upkeep and save/resume remain pending. | Continue sequentially from Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; keep npm/npx packaging out of scope. |

| 2026-11-30 | Phase 6 manual creation, movement, and Orbis TUI follow-up | Active | Full level-one creation reached Review with spells after Wand and the other required selections. On an isolated 80x24 copy, movement from 30 to 5 feet survived save/resume with its used flag, advanced after the round, then moved to 35 feet; selection auto-scroll now keeps the chosen action visible. Orbis success and controlled failure paths were exercised, including restraint save/resume, failed escape, crush, and release. Ruleset-derived HP and spell-slot counts now agree between the Character pane and footer. All 543 workspace tests pass; formatting, locked check, strict Clippy, strict Academy, embedded/standalone W&W, D&D 2014/2024 validation, and Academy doctor pass. Footer and selected-row behavior have focused UI tests. | Phase 6 / Guide 13 remains active. Protego/Petrificus upkeep-menu resume, the interactive Diffindo repeat-save comparison, remaining authored movement cases, and broader W&W rules remain open; npm/npx stays out of scope. |
| 2026-11-30 | Phase 6 manual Protego upkeep, skip, and resume | Active | In an isolated current-ruleset 80x24 copy, Elara cast Protego; the first DC 10 Constitution save totaled 9 and ended it. A recast survived the opponent response. MaintainDedication spent the action and kept Protego through the next response at AC 20. After quit and resume, Protego remained active with upkeep due; maintaining it again preserved the condition. Choosing Use Ember tonic instead emitted DedicationEnded before CombatItemConsumed, healing, and the enemy response; the enemy attack then used AC 15. The verified run covers cast, concentration break, successful upkeep, save/resume, and skipped upkeep. | Protego spell-cast break, Petrificus and Protego Maxima specific TUI upkeep, and manual Diffindo repeated-save comparison remain pending; Phase 6 / Guide 13 stays active. |
| 2026-11-30 | Phase 6 Bravehearted fear exception / Guide 07 | Active | W&W PDF page 4 verified. Both W&W packs grant Gryffindor a typed save-advantage exception: Frightened applies unless the same condition has DementorFear. Core and content tests cover ordinary fear, Dementor fear, unrelated saves, both pack declarations, and invalid self-exclusion. Academy .74-to-.75 exact compatibility and standalone .68-to-.69 compatibility pass; schema 11 is unchanged. All 546 tests, fmt, locked check, strict Clippy, strict Academy/embedded/standalone W&W and D&D 2014/2024 validation, and doctor pass. Current doctor fingerprints: 7cf574a0231ce3f7d7fed6291b936e9caa4eb9bb6a7b27e6aa737ad7db67684f / f67dad3a2d678a592adb4ffe7b2bc70609ff249941d103cfa97fc71ad585554d. Manual hostile-save TUI play and source-authored Dementor content remain pending. | Continue sequentially toward Guide 23 / Phase 23 / version 1.23.1; keep npm/npx packaging out of scope. |
| 2026-11-30 | Phase 6 Ravenclaw In-Depth Knowledge / Guide 07 | Active | W&W PDF page 5 verified. Proficient named skill checks add the derived skill bonus. Ravenclaw's typed feature floors each d20 at 6 for proficient Intelligence/Wisdom checks, before mode selection; dice-tray text shows the floor. Old content and roll payloads default new optional fields; schema 11 remains current. Academy .75-to-.76 exact fingerprint compatibility and standalone W&W .69-to-.70 compatibility pass. All 556 tests, fmt, locked check, strict Clippy, strict Academy/embedded/standalone W&W and D&D 2014/2024 validation, and doctor pass. Doctor fingerprints: `ae36188bdbb9db13133a188f586ccfb4c5560588521030c24be62ff29566f929` / `c2f8ed1e059981e215e1fd6b2e7a8b96fd824f6a840f5f49da6c00cde40e8889`. Dice-tray low-roll and save/resume TUI playtest remain pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx packaging remains out of scope. |
| 2026-12-01 | Phase 6 Ravenclaw manual TUI follow-up / Guide 07 | Active | In an isolated Academy copy, a proficient Investigation route displayed `1d20 advantage (d20 floor 6): 18 + 6x + 4 = 22`; after quit and resume, the same floor and roll remained in the dice tray. A second Ravenclaw without Perception proficiency took the Wisdom bell route: WIS 8 vs DC 12, modifier +2, `d20_floor: None`, and no Perception proficiency in the saved character. Its Disadvantage roll kept 6 and discarded 18. Original campaign save was not read or changed. The already-passing 556 workspace tests and strict checks remain the latest code verification. | Ravenclaw manual UI check is complete. Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; keep npm/npx out of scope. |
| 2026-12-01 | Phase 6 typed encounter spell resistance / Guide 13 | Active | `DuelSetup.enemy_damage_resistances` now accepts distinct namespaced damage-type IDs. Enemy-targeted spell damage with a matching type is halved after save-based reduction; duplicate IDs fail campaign validation. Spell damage snapshots record and replay-check the resistance result. Conjunctivia's single magical-resistance doubling cancels with a matching typed resistance. Old encounter and effect payloads default the new fields; schema 11 and bundled content versions stay unchanged. A manual comparison in isolated 80x24 copies used the same pre-duel Ravenclaw save: Diffindo produced the same failed Dexterity save and 4d4 total of 8 in each run. The Wraith lost 8 HP with no resistance, 8 with fire resistance, and 4 with matching slashing resistance. Quit/resume restored all three results and their resistance flags. The spellbook success message now reports when target resistance halved damage. General player-side damage, untyped enemy attacks, immunity, general vulnerability, and multi-actor combat remain open. All 557 workspace tests, formatting, locked check, strict Clippy, strict Academy/embedded/standalone W&W and D&D 2014/2024 validation, and doctor pass. Doctor fingerprints: `ae36188bdbb9db13133a188f586ccfb4c5560588521030c24be62ff29566f929` / `c2f8ed1e059981e215e1fd6b2e7a8b96fd824f6a840f5f49da6c00cde40e8889`. | Phase 6 / Guide 13 remains active toward Guide 23 / Phase 23 / version `1.23.1`; keep npm/npx out of scope. |

| 2026-12-01 | Phase 6 Locomotor Mortis initial curse / Guide 13 | Active | W&W PDF page 79 verified against the readable page-indexed Markdown. Both packs now model a visible creature within 90 feet making a Wisdom save; failure applies a ten-round condition that halves speed and imposes Disadvantage on Dexterity saves. The movement-triggered Dexterity save, prone, and 2d4 bludgeoning rider remain unsupported. Academy 0.1.69 / embedded W&W 1.4-storyforge.77; standalone W&W 1.4-storyforge.71. Academy .76-to-.77 exact compatibility uses prior fingerprints `ae36188bdbb9db13133a188f586ccfb4c5560588521030c24be62ff29566f929` / `c2f8ed1e059981e215e1fd6b2e7a8b96fd824f6a840f5f49da6c00cde40e8889`; standalone .70-to-.71 compatibility passes. Save schema 11 stays current. All 560 tests, fmt, locked check, strict Clippy, strict Academy/embedded/standalone W&W and D&D 2014/2024 validation, and doctor pass. Doctor fingerprints `9efd18c97c0963982c09730cf42bbb3272d9ed925b89ef7d56120bac757c8162` / `7b62f2666e8444720582ec06c894ef6dc173424f3cdfdb0d40ee7712816d98c7`. Manual TUI and save/resume checks remain pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx packaging stays out of scope. |
| 2026-12-01 | Phase 6 Genu Recurvatum / Guide 13 | Active | W&W PDF page 79 verified. Both W&W packs now make Genu Recurvatum a 60-foot ranged spell attack; a hit applies a ten-round typed half-speed condition. Academy spellbook coverage verifies the hit, condition, 60-to-45-foot opponent movement, and saved duel state. Academy 0.1.70 / embedded W&W 1.4-storyforge.78; standalone W&W 1.4-storyforge.72. Academy .77-to-.78 exact fingerprints and standalone .71-to-.72 patch compatibility pass. Schema 11 remains current. All 564 tests, formatting, locked check, strict Clippy, strict pack/profile validation, and doctor pass. Doctor fingerprints: `7ee3b4610a82dffc8c16881cac0474ac3bd43d3160d2a0a0064fd71e5763344b` / `14f999c3293c4c1846c9ee766486fb1584d468c5c54056c99609f232c248f5ec`. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; keep npm/npx out of scope. |
| 2026-12-01 | Phase 6 Locomotor Mortis movement trigger / Guide 13 | Active | Both W&W catalogs now configure the movement-triggered Dexterity save, Prone failure effect, and 2d4 bludgeoning damage. Core resolves the save after actual opponent movement, excludes this curse's own Dexterity-save Disadvantage, uses the stored initial spell DC (with a fallback for older active conditions), applies typed resistance, and records replay-checked results. Academy 0.1.71 / embedded W&W 1.4-storyforge.79; standalone W&W 1.4-storyforge.73. Academy .78-to-.79 uses the exact previous fingerprints `7ee3b4610a82dffc8c16881cac0474ac3bd43d3160d2a0a0064fd71e5763344b` / `14f999c3293c4c1846c9ee766486fb1584d468c5c54056c99609f232c248f5ec`; standalone .72-to-.73 compatibility is covered. Save schema 11 remains current. All 568 workspace tests, formatting, locked check, strict Clippy, strict Academy/embedded/standalone W&W and D&D 2014/2024 validation, and doctor pass. Doctor fingerprints: `4c35476c42965e2b8f379a3127b2fc9e3d63094a3ae4d60d66e68ad1228a8b51` / `d4cb3de32f0d15a18e6ee8cd629d914f2df3546a17a7620ff4f23dc91e002d51`. Manual TUI/save-resume remains pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-01 | Guide 13 status reconciliation / Guide 23 | Active | Corrected stale external Guide 13 status to current 0.1.71 / embedded W&W .79 / standalone .73 and 568-test/doctor evidence; Guide 23 now records the five-pass review and pending TUI gaps. No runtime code or save schema changed. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; keep npm/npx out of scope. |
| 2026-12-01 | Phase 6 Locomotor Wibbly / Guide 13 | Active | W&W PDF page 79 defines a 60-foot ranged spell attack that knocks the target Prone on a hit. Both W&W packs encode the typed attack and reuse the existing one-round Prone condition; the Academy spellbook test checks the hit and recorded condition. Standing movement and full range-specific Prone attack modifiers remain unsupported. Academy 0.1.72 / embedded W&W 1.4-storyforge.80; standalone W&W 1.4-storyforge.74. Academy .79-to-.80 checks exact prior fingerprints `4c35476c42965e2b8f379a3127b2fc9e3d63094a3ae4d60d66e68ad1228a8b51` / `d4cb3de32f0d15a18e6ee8cd629d914f2df3546a17a7620ff4f23dc91e002d51`; standalone .73-to-.74 compatibility passes. Save schema 11 remains unchanged. All 572 workspace tests, formatting, locked check, strict Clippy, strict pack/profile validation, and Academy doctor pass. Doctor fingerprints `e45bd92b1ae25d25687f5fffd66aacac66798343a0d964fd4785457d27f1f283` / `6564ed3b6856486719ccf29f5b1ae015b8ef5fd8b87e90559a500f31977362f`. Manual TUI playtesting remains pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |

| 2026-12-01 | Phase 6 Omnifracto / Guide 13 | Active | W&W PDF page 82 verified against the readable page-indexed Markdown. Both W&W packs configure a 90-foot target and a typed defensive_magic dispel effect. Protego and Protego Maxima are tagged; the replay-checked event removes all conditions for every tagged source spell on the target and preserves unrelated effects and other targets. Protego Totalum, Repello Inimicum, and temporary-HP shields are not yet represented as target conditions. Academy 0.1.73 / embedded W&W 1.4-storyforge.81; standalone W&W 1.4-storyforge.75. Academy .80-to-.81 exact compatibility and standalone .74-to-.75 patch compatibility pass. Save schema 11 remains current. All 577 tests, formatting, locked check, strict Clippy, strict Academy/embedded/standalone W&W and D&D 2014/2024 validation, and doctor pass. Doctor fingerprints: 7e3adfda55f41a64478539f566d5048c307ec50ce78b39fc9019ebd6643f677e / 6425a0c0c84c6fef968f107184f41287d956044adb3fe313c7f6ae2d51bb8b99. Manual TUI playtesting remains pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; npm/npx stays out of scope. |
| 2026-12-01 | Phase 6 Point Me / Guide 13 | Active | W&W PDF page 83 checked against the readable page-indexed Markdown. Both W&W packs define Point Me as a self-only Divination cantrip with a typed targetless `PointWandNorth` effect; successful cast feedback says the wand points north without changing scene flags. The source's situational Advantage on Wisdom (Survival) checks remains a DM ruling. Academy 0.1.74 / embedded W&W 1.4-storyforge.82; standalone W&W 1.4-storyforge.76. Academy .81-to-.82 exact fingerprint compatibility and standalone .75-to-.76 patch compatibility pass. Save schema 11 remains current. All 582 tests, fmt, locked check, strict Clippy, strict pack/profile validation, and Academy doctor pass. Doctor fingerprints: aaed7f8b5707cbc6599601483df2b1e911fab4e923255d12d316b2a751e0623f / c28cd7797cd727f69b2943f45a5e0b9c2cb5ac4d9473582f777247373a251bab. In an isolated 80x24 TUI run, Northfinder selected Point Me after Wand and the other required choices, cast it, and saw "Your wand points north." Quit/resume preserved the known spell and serialized SpellCastResolved with PointWandNorth; terminal restoration worked on exit. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; keep npm/npx out of scope. |
| 2026-12-01 | Phase 6 Prior Incantato / Guide 13 | Active | W&W PDF page 84 checked against the page-anchored Markdown. Both W&W packs configure a self-only Divination cantrip with typed `PriorIncantato`. Core derives the revealed spell from saved cast events, skips prior detection casts while selecting the three most recent spells, records the reveal in `SpellCastResolution`, and rejects a fourth consecutive cast before resource mutation. TUI feedback uses the catalog title or reports an empty history. The new optional resolution field defaults when absent; save schema 11 is unchanged. Academy 0.1.75 / embedded W&W 1.4-storyforge.83; standalone W&W 1.4-storyforge.77. Academy .82-to-.83 exact prior fingerprints `aaed7f8b5707cbc6599601483df2b1e911fab4e923255d12d316b2a751e0623f` / `c28cd7797cd727f69b2943f45a5e0b9c2cb5ac4d9473582f777247373a251bab`; standalone .76-to-.77 patch compatibility passes. All 588 workspace tests, fmt, locked check, strict Clippy, strict campaign/profile validation, and doctor pass. Current doctor fingerprints `a6cf164db8b88aa5716bd14396e10c2dfa2bcec908db818f004f04534beee47d` / `3fc0108b8bb7177c22f1d1f179e5ceb066fa20affc34cc3bf76f2c47a30f6f8e`. Manual TUI/save-resume playtest remains pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; keep npm/npx out of scope. |

| 2026-12-01 | Phase 6 Reparifarge / Guide 13 | Active | W&W PDF page 85 checked against the readable Markdown. Both packs define a 90-foot OpponentWithin spell that filters active dispel candidates to Transfiguration. Core reuses slot-level automatic dispels and higher-level spellcasting checks; replay validates the same filter. Object targets and non-condition effects are outside the one-opponent duel model. The optional required_school defaults for old cast events; save schema 11 remains current. Academy 0.1.76 / embedded W&W 1.4-storyforge.84; standalone W&W 1.4-storyforge.78. Academy .83-to-.84 accepts exact previous fingerprints a6cf164db8b88aa5716bd14396e10c2dfa2bcec908db818f004f04534beee47d / 3fc0108b8bb7177c22f1d1f179e5ceb066fa20affc34cc3bf76f2c47a30f6f8e; standalone .77-to-.78 patch compatibility passes. All 595 workspace tests, formatting, locked check, strict Clippy, strict campaign/ruleset/profile validation, and doctor pass. Current doctor fingerprints da3760e734f25807a6dad2bc2a56c1849786ee8e65d7dfa3d61dc320fa9eaa32 / 12ff286b6ac265d2c4ad4f2ef584de472b40d4b00c540dcb0df39004e34ce978. Manual Reparifarge TUI/save-resume check remains pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; keep npm/npx out of scope. |
| 2026-12-01 | Phase 6 Tarantallegra / Guide 13 | Active | W&W PDF page 87 checked against the page-indexed readable Markdown. Both W&W packs add a 2nd-level Jinx with a 60-foot ranged spell attack; on hit, it applies attack-roll disadvantage, grants Advantage to other attackers, and imposes Dexterity-save disadvantage. The duel opponent spends its action on the Wisdom save, forfeiting its attack; no free end-of-turn save occurs. The source's forced dance movement remains unmodeled. Academy 0.1.78 / embedded W&W 1.4-storyforge.86; standalone W&W 1.4-storyforge.80. Academy .85-to-.86 exact fingerprint migration and standalone .79-to-.80 patch compatibility pass; schema 11 remains current. All 601 workspace tests, fmt, locked check, strict Clippy, strict pack/profile validation, and doctor pass. Doctor fingerprints `367b708b89673ff652b626b389cee6d6f40e5fc4239daffc3985824a727d5159` / `6d006d76935af06980f55b257a059058e1709fc6c934c090e30c9ac3a3307d5c`. Manual TUI/save-resume check remains pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; keep npm/npx out of scope. |

| 2026-12-01 | Phase 6 Slugulus Eructo / Guide 13 | Active | W&W PDF page 87 checked against the page-indexed readable Markdown. Both W&W packs model the 60-foot ranged spell attack, 3d8 psychic hit, and +1d8 per slot level above 2nd; all three Casting Styles grant the spell. The one-round slug-vomiting status, exhaustion and its five-level cap, and the Constitution save that may interrupt verbal casting remain unsupported. No gameplay/save fields changed; schema 11 remains current. Academy 0.1.79 / embedded W&W 1.4-storyforge.87; standalone W&W 1.4-storyforge.81. Academy .86-to-.87 checks exact prior fingerprints 367b708b89673ff652b626b389cee6d6f40e5fc4239daffc3985824a727d5159 / 6d006d76935af06980f55b257a059058e1709fc6c934c090e30c9ac3a3307d5c; standalone .80-to-.81 patch compatibility passes. All 604 workspace tests, fmt, locked check, strict Clippy, strict Academy/embedded/standalone W&W and D&D 2014/2024 validation, and doctor pass. Doctor fingerprints dcb576f7ccd6e27c499059fb9c83434bb14db0138c4635c00fb3824c8c106671 / cfe250a73eb3704adb59ce5cbe5e7344ff61cbabe9a088eeb4bcab9f14f288eb. Manual spellbook/save-resume check remains pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; keep npm/npx out of scope. |
| 2026-12-02 | Phase 6 Stupefy beast targeting / Guide 13 | Active | W&W PDF page 87 checked against the page-indexed readable Markdown. Both W&W packs allow Stupefy to target beasts from slot 4, with beast durations of 10 minutes at slot 4, 1 hour at slot 5, and 8 hours at slot 6+. Being durations remain 10 minutes at base, 1 hour at slot 3, and 8 hours at slot 4+. Typed duration overrides are validated, replayed, previewed, and default for old saves; schema 11 remains current. Academy 0.1.80 / embedded W&W 1.4-storyforge.88; standalone W&W 1.4-storyforge.82. Academy .87-to-.88 checks exact prior fingerprints dcb576f7ccd6e27c499059fb9c83434bb14db0138c4635c00fb3824c8c106671 / cfe250a73eb3704adb59ce5be5e7344ff61cbabe9a088eeb4bcab9f14f288eb8; standalone .81-to-.82 patch compatibility passes. All 607 workspace tests, fmt, locked check, strict Clippy, strict campaign/ruleset and D&D 2014/2024 validation, and doctor pass. Doctor fingerprints af9336e514d14a76da0d631ecf25977174996df343b2b55f661190f506ee1b33 / d239ca298e80c4dac2c2e739003d0e57eae7e6bed1d88ef7604f445c6bb4060a. Manual 80x24 run confirms slot-2 Beast rejection, slot-4 cast, and save/resume; being slots 2/3/4 and beast slots 3/5/6 plus selected-target preview remain open. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; keep npm/npx out of scope. |

| 2026-12-02 | Phase 23 manual TUI follow-up / character creation and spell order | Complete | In an isolated 80x24 Academy copy, completed a level-one character from House through Review. The flow showed Wand before required equipment/familiar/identity choices, then starting cantrips and level-one known spells immediately before Review. Confirmed into the arrival scene, quit, and resumed the same character with schema 11; the spellbook retained four cantrips and three known spells under the W&W known-spell policy. Stupefy is level 2 and was not available in this level-one creation pick. A separate slot-2 Beast rejection, slot-4 cast, and save/resume check has since passed; other target and slot tiers remain open. Original campaign/save untouched. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope. |

| 2026-12-02 | Phase 7 prework / Guide 14 quest catalog and journal | Verified | An optional quests.ron contributes to the campaign fingerprint and supplies the core quest rules. Validation reports duplicate IDs, missing objective or scene references, and invalid recipe and XP rewards. Character creation and story changes update the journal through replayable events. In an isolated 80×24 Academy fixture, Journal Scout discovered the main and side quests, entered the ring, and resumed with both completed and the Mending Tonic recipe saved. All 610 workspace tests, strict Clippy, strict campaign and profile validation, and Academy doctor pass. | Phase 6 / Guide 13 is active. Guide 14 still requires deadlines, the bundled quest pack, school, puzzles, and exam work. |

| 2026-12-02 | Phase 6 / Guide 13 long rest spell preparation | Verified | Prepared casters change their spell list through the long-rest screen. Core checks the list and replays it with clock, schedule, and recovery events. Configured creation leaves the prepared list empty for prepared profiles. Schema 11 still reads older preparation events. In an isolated 80×24 Academy copy configured for preparation, Rest Scout rejected an over-capacity list, cancelled at 00:00, then prepared Diffindo and advanced to 08:00. The prepared marker persisted after relaunch. All 611 workspace tests and strict checks passed. | Phase 6 / Guide 13 remains active for the remaining spell and combat mechanics. |
| 2026-12-02 | Phase 6 Prone movement and spell follow-up / Guide 13 | Verified | Tagged Prone now persists until standing and drives the supported distance-sensitive attack rules, crawling at double movement cost, and standing for half speed rounded up. Split movement records exact feet spent; `CombatStoodUp` and movement event replay validate costs, and legacy movement batches without explicit costs replay with the previous full-budget behavior. Locomotor Wibbly and Deprimo failure now use tagged Prone in both W&W packs; Locomotor Mortis's existing Prone rider gains the shared rules. Defaulted state/event fields keep save schema 11. Academy 0.1.81 / embedded W&W 1.4-storyforge.89; standalone W&W 1.4-storyforge.83. Academy .80-to-.81 checks predecessor fingerprints d239ca298e80c4dac2c2e739003d0e57eae7e6bed1d88ef7604f445c6bb4060a / af9336e514d14a76da0d631ecf25977174996df343b2b55f661190f506ee1b33; standalone .82-to-.83 compatibility passes. All 620 tests, fmt, locked check, strict Clippy, strict campaign/ruleset validation, D&D 2014/2024 profile validation, and Academy doctor pass. Doctor fingerprints 708b959798ed2221645f4e764fce5db474c545b352ee1e3eebda66c631fcffc9 / 9313bf1515733e1d10be2c523f9df05774ea05e8c10fbfa1a17bdc8e5b5eebe6. Manual TUI casting, stand/crawl, distance modifier, and save/resume playtesting remains pending. | Phase 6 / Guide 13 remains active toward Guide 23 / Phase 23 / version 1.23.1; keep npm/npx out of scope. |
| 2026-12-02 | Phase 6 W&W Prone description reconciliation / Guide 13 | Verified | Updated both W&W catalogs so Locomotor Mortis no longer claims Prone is limited to one round or that standing and distance modifiers are unsupported. The shared Prone description now states the supported duel behavior and its attack-type, close-range, terrain, and multi-combatant limits; Deprimo states that its success branch avoids Prone. Academy 0.1.82 / embedded W&W 1.4-storyforge.90; standalone W&W 1.4-storyforge.84. Academy .81-to-.82 checks prior fingerprints 708b959798ed2221645f4e764fce5db474c545b352ee1e3eebda66c631fcffc9 / 9313bf1515733e1d10be2c523f9df05774ea05e8c10fbfa1a17bdc8e5b5eebe6; standalone .83-to-.84 compatibility passes. Schema 11 remains current. All 623 tests, fmt, locked check, strict Clippy, strict campaign/ruleset validation, D&D 2014/2024 profiles, and Academy doctor pass. Doctor fingerprints c3df4493474ae1ca2c32e5a2112161d41f32ec40c3db7403b78909c93f99e326 / 628746ad46dc81327bcc297206beeae3aefd3d9b56f28acbbbe8aa75e6879be2. | Phase 6 / Guide 13 remains active toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope. |

| 2026-12-02 | Phase 6 Slugulus Eructo exhaustion tracking / Guide 13 | Verified | W&W PDF page 87 was checked against the page-indexed Markdown. Both W&W packs now record one opponent exhaustion level after a successful hit, capped at five, display the duel count, and replay-check the effect; hit, miss, cap, forged replay, old combat payload, and pack tests pass. The count is opponent-only and ends with the duel; exhaustion penalties and carryover, slug-vomiting status, and verbal-casting interruption remain open. Save schema 11 defaults the added combat field. Academy 0.1.83 / embedded W&W 1.4-storyforge.91; standalone W&W 1.4-storyforge.85. Academy .90-to-.91 migration checks exact prior fingerprints c3df4493474ae1ca2c32e5a2112161d41f32ec40c3db7403b78909c93f99e326 / 628746ad46dc81327bcc297206beeae3aefd3d9b56f28acbbbe8aa75e6879be2; standalone .84-to-.85 compatibility passes. All 628 workspace tests, formatting, locked check, strict Clippy, strict campaign/ruleset and D&D 2014/2024 validation, and Academy doctor pass. Doctor fingerprints 09a59fd043619b8f4db0e91f53f5d4a5c57abbecf75fcb678a1948e0366bf732 / 974c46a2d7bd33326b3433619b1b1c5cb93735e42ef74f634993e31eaa2e207c. Manual TUI attack, exhaustion display, upcast, and save/resume checks remain pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; keep npm/npx out of scope. |

| 2026-12-02 | Phase 6 Slugulus one-round condition / Guide 13 | Verified | Both W&W packs now apply typed ApplyCondition for a one-round slug-vomiting status only after a successful hit. Replay checks the condition snapshot, and the TUI log names it as `Opponent gained Slug-vomiting (1 round)` during the opponent response; it expires when that response ends. The verbal-casting Constitution save remains open until opponents have spell-casting actions. Save schema 11 remains current. Academy 0.1.84 / embedded W&W 1.4-storyforge.92; standalone W&W 1.4-storyforge.86. Academy .91-to-.92 migration checks predecessor fingerprints 09a59fd043619b8f4db0e91f53f5d4a5c57abbecf75fcb678a1948e0366bf732 / 974c46a2d7bd33326b3433619b1b1c5cb93735e42ef74f634993e31eaa2e207c; standalone .85-to-.86 compatibility passes. All 631 workspace tests, fmt, locked check, strict Clippy, strict campaign/ruleset validation, D&D 2014/2024 validation, and Academy doctor pass. Current doctor fingerprints c37dc738b39f91ba158c2314e036b94e0b42c0a5c32a65bf3105345900a3b09f / bce99954a1533ed8b94d6f2553ad89bfed62f426e27ef1405551b27654dfca22. Manual TUI testing remains pending; npm/npx remains out of scope. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`. |
| 2026-12-02 | Phase 6 Diffindo target-size upcast / Guide 13 | Verified | W&W PDF page 70 allows either another target or a 5-foot increase to its cube per slot above 1st. Both catalogs now encode the creature-only branch as a visible, known-size target within 30 feet: Medium at slot 1, one size category larger per slot, capped at Gargantuan. Unknown or oversized opponents reject before slot/RNG mutation; event replay checks the selected slot policy. Cube-to-category mapping is an explicit implementation convention. Objects, additional creatures, and ending Incarcerous remain unsupported. Academy 0.1.85 / embedded W&W 1.4-storyforge.93; standalone W&W 1.4-storyforge.87. Academy .92-to-.93 checks prior fingerprints c37dc738b39f91ba158c2314e036b94e0b42c0a5c32a65bf3105345900a3b09f / bce99954a1533ed8b94d6f2553ad89bfed62f426e27ef1405551b27654dfca22; standalone .86-to-.87 compatibility passes. The spellbook previews the selected slot's maximum size, and its TUI integration test covers rejection before mutation and a successful slot-2 cast. All 635 tests, fmt, locked check, strict Clippy, strict pack/profile validation, and Academy doctor pass. Doctor fingerprints 17ff4684fc9500ecf19d3725831e0a5415d96f9cc31b01c8195ad029fd2682d0 / 79649f49dd89bebaddcff03799676ecbcd2a3adb55a2fc62723ed4ecc70f8874. Manual TUI size and save/resume checks remain pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; npm/npx stays out of scope. |
| 2026-12-02 | Phase 6 Diffindo counterspell marker / Guide 13 | Verified | W&W PDF page 70 says Diffindo immediately ends Incarcerous. Both W&W catalogs now remove the modeled `ww.condition.incarcerous` marker after the saving throw and damage; replay checks the before/after condition snapshots. The full Incarcerous spell and binding behavior remain unmodeled. Save schema 11 remains current. Academy 0.1.86 / embedded W&W 1.4-storyforge.94 checks exact .93 predecessor fingerprints b241d607b5796c3559cc060609693754df3f2a0666ea78847e8bfdbe05c6e807 / 357ae5ee839033ac2f69ef1239ed43347e33b0079c37d01f85f0df52ee5820da; standalone .87-to-.88 compatibility passes. All 637 workspace tests, fmt, locked check, strict Clippy, strict Academy/embedded/standalone W&W and D&D 2014/2024 validation, and Academy doctor pass. Manual TUI counterspell/save-resume check remains pending. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-12-02 | Phase 6 Incarcerous condition and spell / Guide 13 | Verified | W&W PDF page 78 defines Incarcerous as a 2nd-level Transfiguration ritual: a visible target within 30 feet makes a Strength save or is restrained for 24 hours. Both W&W packs expose the spell to all Casting Styles at level-up and apply the failed-save condition with speed 0, Advantage on attacks against the target, and Disadvantage on its attacks and Dexterity saves. Diffindo removes that same condition. Ritual casting, anchored external movement, and noncombat targets remain unsupported. Save schema 11 is unchanged. Academy .94-to-.95 checks exact prior fingerprints b241d607b5796c3559cc060609693754df3f2a0666ea78847e8bfdbe05c6e807 / 357ae5ee839033ac2f69ef1239ed43347e33b0079c37d01f85f0df52ee5820da; standalone .88-to-.89 patch compatibility passes. All 641 workspace tests, formatting, locked check, strict Clippy, strict campaign/ruleset and D&D 2014/2024 validation, and Academy doctor pass. Doctor fingerprints d3f1880dac36be0f3633b089eb5acf06a24a830e20222943c1a195ba3aa923ff / bbda273cad60dc1e855accac894310a3e0d0ca15d4ca3d9c6a65b6cb50496985. The TUI integration test checks the failed save, restrained attack response, and save/resume; manual playtesting remains pending. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-12-02 | Phase 6 Tarantallegra one-turn dance movement / Guide 13 | Verified | W&W PDF page 87 limits forced dance movement to the end of the caster's next turn. Both W&W packs apply a separate one-round dancing condition alongside the longer action-save condition. In movement-configured duels the opponent spends movement without changing separation; a replay-checked CombatMoved event records the cost and the TUI log says it danced in place. The short condition expires after the first response. No save field changed; schema 11 remains current. Academy 0.1.88 / embedded W&W 1.4-storyforge.96 accepts exact .95 saves with prior fingerprints d3f1880dac36be0f3633b089eb5acf06a24a830e20222943c1a195ba3aa923ff / bbda273cad60dc1e855accac894310a3e0d0ca15d4ca3d9c6a65b6cb50496985; standalone .89-to-.90 patch compatibility passes. All 645 tests, fmt, locked check, strict Clippy, strict pack/profile validation, and Academy doctor pass. Doctor fingerprints 6d675514596cf9574cf6b3537fa26e177507f790ceb5343d1a5e3dd39e90ed94 / 7eece12703558520a852e6d29501a93e57e9114c9c36829129aed243c7ce67cd. Manual TUI/save-resume remains pending. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-12-02 | Phase 6 Impedimenta signed condition modifiers / Guide 13 | Verified | W&W PDF page 77 defines Impedimenta as a 3rd-level curse with a failed Wisdom save, 1-minute duration, half speed, -2 AC, -2 Dexterity saves, an end-of-turn Wisdom save, reaction lockout, and a d20 delay for one-action spells. Both catalogs implement the modeled save, condition, speed, AC, Dexterity-save penalty, and repeat save. Reactions and delayed spell casting remain unsupported in duels. Condition AC and save modifiers are signed, validated by ability ID, and read from ruleset content. Save schema 11 is unchanged. Academy .96-to-.97 checks exact prior fingerprints 6d675514596cf9574cf6b3537fa26e177507f790ceb5343d1a5e3dd39e90ed94 / 7eece12703558520a852e6d29501a93e57e9114c9c36829129aed243c7ce67cd; standalone .90-to-.91 patch compatibility passes. All 649 tests, fmt, locked check, strict Clippy, strict Academy/W&W and D&D 2014/2024 validation, and Academy doctor pass. Doctor fingerprints a73119ba0802691eab3ad876894298adfd28850c6d6d74a5ec5ed809eb1d6c28 / cfd10b95841ad34724c580fe521c8a1d07d21a3b54c0f0a0b78a0166f3c95193. Manual TUI and save-resume checks remain pending. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-12-03 | Phase 6 Infirma Cerebra first-save penalty / Guide 13 | Verified | W&W PDF page 78 defines Infirma Cerebra as a curse cantrip, ranged spell attack, 1d6 psychic damage, and a d4 penalty to the next save before the caster's next turn ends; damage scales at character levels 5/11/17. Both W&W packs encode the first-save penalty as a typed condition. Spell saves, turn-timed condition saves, and movement-trigger saves record the penalty die and consume the condition; replay validates the recorded result. The two-round duration models the source timing in the one-player-action/opponent-response duel. No save field changed; schema 11 remains current. Academy .97-to-.98 checks predecessor fingerprints a73119ba0802691eab3ad876894298adfd28850c6d6d74a5ec5ed809eb1d6c28 / cfd10b95841ad34724c580fe521c8a1d07d21a3b54c0f0a0b78a0166f3c95193; standalone .91-to-.92 patch compatibility passes. All 653 tests, fmt, locked check, strict Clippy, strict Academy/W&W and D&D 2014/2024 validation, and Academy doctor pass. Doctor fingerprints 6092361b331fa0857bffb36b44f411b6c5a20198643eefdea364efd5e807650d / c694e2321ed573c888801741f415993fbe624fa467b417d54d5f86081994df4f. Manual TUI casting and save-resume checks remain pending. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-12-03 | Phase 6 Obscuro action-removable blindfold / Guide 13 | Verified | W&W PDF page 82 defines Obscuro as a 1st-level Transfiguration ritual with a visible 60-foot target's Dexterity save, a blindfold lasting until dispelled on failure, and action removal. Both packs apply attack Disadvantage by the blinded opponent and Advantage against it; the next opponent response spends its action to remove the blindfold and skips its attack. `action_removable` prevents round countdown; a serializable removal event carries prior/remaining conditions and replay rejects a forged title/snapshot. Ritual casting and multi-opponent targeting remain unsupported. No persistent save field changed; schema 11 remains current. Academy .98-to-.99 checks exact predecessor fingerprints 6092361b331fa0857bffb36b44f411b6c5a20198643eefdea364efd5e807650d / c694e2321ed573c888801741f415993fbe624fa467b417d54d5f86081994df4f; standalone W&W .92-to-.93 compatibility passes. All 658 workspace tests, fmt, locked check, strict Clippy, strict Academy/W&W, D&D 2014/2024 validation, and Academy doctor pass. Current doctor fingerprints 93930bf8db09cd73a75a6aa4d90eb2ed0b610ba55c70b180ebf51fe074391e8b / d44dc6eab7d51bddf6281c34d6409be183fb0e83f37d57de7fe584253bfe6d9a. Content, core replay, TUI log, and save migration tests pass; manual TUI casting and opponent-response checks remain pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-12-03 | Phase 6 Colloshoo and finite action-removable durations / Guide 13 | Verified | W&W PDF page 68 is recorded in the readable Markdown source. Both W&W packs define a visible shod target within 90 feet, a failed Dexterity save, 1-minute restraint, and Prone on a failure by 5; the opponent can remove its shoes with the original caster DC Strength check or spend its action taking them off when no check modifier is authored. Unknown shoe status rejects. `UntilDispelled` now carries indefinite effects separately from `ActionRemovable`, so finite effects expire on schedule. Academy .99-to-.100 uses exact prior fingerprints 56f58aa6b1e9c62ad213b515254c39daf4901d70dfa80479bf75a77374f57301 / 4b1a64cc3eed6d82d4acdc552242eebcb0cd5e1ae8c8edbd69ccf53de7dd9ea7; standalone .93-to-.94 patch compatibility passes. Save schema 11 remains current because old saves default shoe status to unknown. All 665 workspace tests, formatting, locked check, strict Clippy, strict Academy and standalone W&W validation, D&D 2014/2024 validation, and Academy doctor pass. Current doctor fingerprints e5cec6d5c416683c43f3534b8985ee68cee0835ac81e946494b467569ee88339 / f14777b7c7d57784eeaa822066965c7e8d7b1d06a99fe1690021fa331f0e0040. | Manual TUI playtest remains; continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1, with npm/npx out of scope. |
| 2026-12-03 | Phase 6 Accelerated Recovery / Guide 13 | Verified | W&W PDF page 22 defines the Healing School's Accelerated Recovery: a leveled healing spell restores 2 plus the spell's level additional hit points. Both W&W packs now declare typed `BonusSpellHealing` with a +2 base and +1 per effective spell level. Core applies it to `Healing` and `CastingAbilityHealing`; replay recomputes and validates the roll modifier. Content validation keeps the passive feature-only and caps its level and maximum bonus. Academy .100-to-.101 requires exact prior ruleset/campaign fingerprints e5cec6d5c416683c43f3534b8985ee68cee0835ac81e946494b467569ee88339 / f14777b7c7d57784eeaa822066965c7e8d7b1d06a99fe1690021fa331f0e0040; standalone W&W .94-to-.95 accepts adjacent patch saves. The Academy migration and resume test preserves the character; save schema 11 is unchanged. All 670 workspace tests, formatting, locked check, strict Clippy, strict Academy and standalone W&W validation, D&D 2014/2024 validation, and Academy doctor pass. Current fingerprints are 851362778b8c241aa12b1e00d893569cbce9e2e875ca69f3743109b2c9281e19 / d32edbc76df1b937d62d52b2312fa53934ea361630994bb40d7158dea0f26a0a. | Manual TUI playtesting remains; continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-12-03 | Phase 6 Charms Target Practice / Guide 13 | Verified | W&W PDF page 17 defines Charms level-6 Target Practice: add half the Dexterity modifier, rounded up, to qualifying spell attack rolls. Both W&W packs declare typed `BonusHalfDexterityToSpellAttack`; core recomputes it during replay and keeps spell save DCs unchanged. Content validation restricts it to atomic features. No persistent field changed; save schema 11 remains current. Academy .101-to-.102 requires exact prior fingerprints 851362778b8c241aa12b1e00d893569cbce9e2e875ca69f3743109b2c9281e19 / d32edbc76df1b937d62d52b2312fa53934ea361630994bb40d7158dea0f26a0a; standalone .95-to-.96 accepts adjacent patch saves. The Academy migration/resume test preserves character state. All 674 tests, formatting, locked check, strict Clippy, strict Academy/W&W, D&D 2014/2024 validation, and Academy doctor pass. Current fingerprints 99c7c3aa0e2770fc92b11268ff99dab37841458ddce738d0045c8999d5d7c7b9 / 5ad6dc950d2427bd2e3c584341f5c9e00e031800674f5c3131fe8d189489e5b2. Manual TUI playtesting remains pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope. |

| 2026-12-03 | Phase 6 Healing School Phoenix Song / Guide 13 | Verified | W&W PDF page 22 defines Phoenix Song: Persuasion proficiency and Advantage on Charisma checks made to ease pain or maintain composure. Both W&W packs declare a typed feature effect; authored ability checks use typed `EasePain` and `MaintainComposure` tags, defaulting empty for old content. Core applies Advantage only to matching Charisma checks and combines it with existing mode; option application grants Persuasion proficiency. Content validation rejects empty/duplicate tags and disallows this passive outside atomic features. No save field changed; schema 11 is unchanged. Academy .102-to-.103 requires exact prior ruleset/campaign fingerprints 99c7c3aa0e2770fc92b11268ff99dab37841458ddce738d0045c8999d5d7c7b9 / 5ad6dc950d2427bd2e3c584341f5c9e00e031800674f5c3131fe8d189489e5b2; standalone W&W .96-to-.97 accepts adjacent patch saves. The Academy migration/resume test preserves character state and rejects mismatched fingerprints. All 677 tests, formatting, locked check, strict Clippy, strict Academy/W&W, D&D 2014/2024 validation, and Academy doctor pass. Current fingerprints c90a9ff5bb6f78435ee41cd0e87c20c56505cce80c37e2a387f29aeb31a225df / dbe7acab5fa03f90102a869b4686c04fc579d835b3e9f42ad3d7db3ef6e79dda. Manual TUI playtesting remains pending. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version 1.23.1; npm/npx remains out of scope. |

| 2026-12-03 | Phase 6 Magizoology Folio Bruti / Guide 13 | Verified | Both W&W packs implement Folio Bruti as a typed `AddAbilityModifierToProficientSkillCheck`: it adds Intelligence only when a check names the Magical Creatures skill and the character has proficiency. The core retains the check's ordinary ability modifier and proficiency bonus. Content validation checks skill references and restricts the passive to atomic features. No persistent save field changed; schema 11 is unchanged. Academy .103-to-.104 requires exact prior ruleset/campaign fingerprints c90a9ff5bb6f78435ee41cd0e87c20c56505cce80c37e2a387f29aeb31a225df / dbe7acab5fa03f90102a869b4686c04fc579d835b3e9f42ad3d7db3ef6e79dda; standalone W&W .97-to-.98 accepts adjacent patch saves. The migration/resume test preserves character state and rejects mismatched fingerprints. All 680 tests, formatting, locked check, strict Clippy, strict Academy/W&W, D&D 2014/2024 validation, and Academy doctor pass. Current fingerprints 088e23a36e72984c6c505fa343327281da8fa084354def13bcb4a789fc2972cc / f838b973e2d981b516bdce27aefe60e7700d548d6868db6a026f1f56980f4d44. Manual TUI playtesting remains pending. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-12-03 | Phase 6 Magizoology Monster Hunting tagged checks / Guide 13 | Verified | W&W PDF page 25 grants Advantage on Wisdom checks to track a Hunted creature and Intelligence checks to recall information about it. Both packs implement these passives with typed `TrackHuntedCreature` and `RecallHuntedCreature` check tags; the effect matches both the tag and ability. Track study, automatic identification, persistent Hunted state, and direction/distance sensing remain open pending world-creature facts. No persistent save field changed; schema 11 is unchanged. Academy .104-to-.105 requires exact predecessor ruleset/campaign fingerprints 088e23a36e72984c6c505fa343327281da8fa084354def13bcb4a789fc2972cc / f838b973e2d981b516bdce27aefe60e7700d548d6868db6a026f1f56980f4d44; standalone W&W .98-to-.99 accepts adjacent patch saves. Migration/resume preserves character state and rejects mismatched fingerprints. All 683 tests, formatting, locked check, strict Clippy, strict Academy/W&W, D&D 2014/2024 validation, and Academy doctor pass. Current fingerprints 9d33849686af1e4cb42b86299c83e57e0a50ddf405211ce7d5078a29b066d11a / 352871df58ff16cfdc02f8d1d6454e4f8f5feb21d35d0c1951e77b0cbb05ed44. Manual TUI checks remain pending. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-12-03 | Phase 6 Jinxes Dark Traces / Guide 13 | Verified | W&W PDF page 18 grants Advantage on Investigation, Insight, or Perception checks involved with detecting Dark magic or a Dark wizard. Both W&W packs declare a typed `GrantSkillCheckAdvantage` effect with `DetectDarkMagic` and `DetectDarkWizard` tags; core requires a matching listed skill and tag. Content validation checks references and empty/duplicate skills or tags, and restricts the effect to atomic features. Authored tags represent the scene situation; their narrative truth remains the content author's responsibility. No persistent field changed; schema 11 is unchanged. Academy .105-to-.106 requires exact prior ruleset/campaign fingerprints 9d33849686af1e4cb42b86299c83e57e0a50ddf405211ce7d5078a29b066d11a / 352871df58ff16cfdc02f8d1d6454e4f8f5feb21d35d0c1951e77b0cbb05ed44; standalone .99-to-.100 accepts adjacent patch saves. The migration/resume test preserves character state and rejects fingerprint mismatches. All 686 tests, formatting, locked check, strict Clippy, strict Academy/W&W, D&D 2014/2024 validation, and Academy doctor pass. Current fingerprints 8d054c5d6eca0a71a5c7def15a8c7c9a80dd0f352801a411c2dcacd86765b6c9 / da7ac2821bf1ebb02cc33217a9e62dc05a7009f75377ef53c0f8ead1d9401896. Manual TUI checks remain pending. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-12-03 | Phase 6 Magizoology Survivalist skill choices / Guide 13 | Verified | W&W PDF page 25 gives Survivalist proficiency in Herbology or Survival, then doubles proficiency for one of those skills the character is proficient in. Both W&W packs define sequential level-10 choices gated by Magizoology's Survivalist feature. Expertise is filtered by skill proficiency after the earlier pick; choosing a different school feature leaves both dependent picks optional. Party travel, resting watch, and Hit Dice benefits remain unsupported until party/rest-group state exists. No save field changed; schema 11 is unchanged. Academy .106-to-.107 requires exact prior ruleset/campaign fingerprints 8d054c5d6eca0a71a5c7def15a8c7c9a80dd0f352801a411c2dcacd86765b6c9 / da7ac2821bf1ebb02cc33217a9e62dc05a7009f75377ef53c0f8ead1d9401896; standalone .100-to-.101 accepts adjacent patch saves. The migration/resume test preserves and resumes a character. All 690 workspace tests, formatting, locked check, strict Clippy, strict Academy/W&W validation, and Academy doctor pass. Current doctor fingerprints d33183a2f0f29573ec15c6867260b97d057b39e938c141fde87bc5751224926d / 5ac36ea272190f06c484ea376473c1efe11b9b699690a11bf44cabb8b695db5b. Manual TUI review remains pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-12-03 | Phase 6 Caretaker Healing spell targets / Guide 13 | Verified | `VisibleBeingWithin` restricts Rennervate to a visible being within 10 feet. Caretaker's typed `AllowHealingSpellsOnBeasts` effect lets known Healing spells with that target policy affect a visible Beast within range; core cast validation and spellbook target selection share the same permission query. Both W&W packs match. Anapneo remains open: its 0-HP stabilization and range need dying/stable state support. No save field changed; schema 11 remains current. Academy .107-to-.108 checks exact prior ruleset/campaign fingerprints d33183a2f0f29573ec15c6867260b97d057b39e938c141fde87bc5751224926d / 5ac36ea272190f06c484ea376473c1efe11b9b699690a11bf44cabb8b695db5b; standalone .101-to-.102 accepts adjacent patch saves. Caretaker engine, pack, TUI target-choice, and migration tests pass. All 695 tests, fmt, locked check, strict Clippy, strict Academy/W&W validation, and Academy doctor pass. Current doctor fingerprints 5ca13e94cb8ca095b90c6e0b2757dca4784e4607c39a8aab8752aa43a5f43b97 / bb2bcd96aa7549116aff0e650f9d404ec3c1d669120380fac8bc09bcbf3d1041. Manual TUI playtesting remains open. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope. |

| 2026-12-03 | Phase 6 Flipendo Prone rider / Guide 13 | Verified | W&W PDF page 74 Flipendo now applies the typed Prone condition on a failed Strength save in both W&W packs, alongside existing damage and modifier-scaled knockback. Success retains half damage and a five-foot push without Prone; existing duel stand-up behavior removes the condition. The one-opponent limit remains. No save field changed; schema 11 is current. Academy .111-to-.112 requires exact prior ruleset/campaign fingerprints 5c4b5b9b806f1a1240044dfc75ce79618052976ae8f3fc95e7606b66e6a29ce3 / 9dc19a419ebdc7f863c702603ccda7227de4c95cac57f997737988dc77ddf584; standalone .105-to-.106 patch compatibility passes. All 711 workspace tests, formatting, locked check, strict Clippy, strict Academy/W&W validation, and Academy doctor pass. Doctor fingerprints 6722c088c3ef33fff0338737712353dbc4d5bdd4549040fab504aa682500a5cb / 57ccd0c6128140bcfaabbd23a64eb2410c259cbe51732a589fc6d278bf153c11. Manual TUI cast, stand-up, and save/resume checks remain pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope. |

| 2026-12-04 | Phase 6 Anapneo stabilization / Guide 13 | Verified | W&W PDF page 66: Anapneo targets a visible living being within 30 feet and applies typed Stabilize at 0 HP. New enemy damage to 0 HP leaves the duel active and Downed; a later Anapneo event sets Stable and finishes the duel as Victory. Replay checks both casts and outcomes; spellbook selection rejects conscious, out-of-range, and self targets. Optional serde-default life-state fields infer older saves from HP; schema 11 remains current. Academy .112-to-.113 requires exact prior fingerprints 6722c088c3ef33fff0338737712353dbc4d5bdd4549040fab504aa682500a5cb / 57ccd0c6128140bcfaabbd23a64eb2410c259cbe51732a589fc6d278bf153c11; standalone .106-to-.107 accepts adjacent patch saves. Save migration/resume and TUI spellbook tests pass. All 716 workspace tests, formatting, locked check, strict Clippy, strict Academy/W&W/2014/2024 validation, and Academy doctor pass. Current fingerprints ffa847a223c87c2577eda7dbac56f4808b58303ef97b4fe60ab72548d6d8c1ba / 3aee006aa8ed55e599bf91b7db24774598f30697857de778dfded35cd121b8c2. Manual TUI playtest remains open; player death saves and recovery are not part of the current duel model. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-12-04 | Phase 5.3 Parseltongue Innate Feat and Languages field | Verified | W&W PDF page 54 defines Parseltongue as an Innate Feat available at level 1 through House traits. Both W&W packs offer it in the House feat category. Its feature records the language with typed `ProficiencyDomain::Language`; the generic configured `Languages` sheet field resolves and displays the language name, while the Features field shows the description. Academy `.114` / campaign `0.1.106` upgrades to `.115` / `0.1.107` only with exact predecessor fingerprints 51b9db01e16458a1fb899d8cd5956d1f6f669ccef8e35ae8ab14fb15aeabbff6 / 6a12e397ef303d56c8d9676807bf3300e711e4c927dc61ab4992dbf60692461f; standalone `.108` to `.109` accepts adjacent patch saves. Save schema 11 is unchanged. Content, configured-renderer, exact-fingerprint migration/resume, and standalone compatibility tests pass. All 722 workspace tests, formatting, locked check, strict Clippy, strict Academy/embedded and standalone W&W, D&D 2014/2024 validation, and Academy doctor pass. Current doctor fingerprints faf42e1cb7e7fac44f02b4dcb4c3c59e0b0801d908d385be22361befff3b0bed / 40bd4735b758ee3a7d9cda64bddec988beb8a8cd4bff6ea35745ea5590f49dab. Manual TUI review, other feat effects, and language-aware dialogue remain open. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-12-04 | Phase 6 Protego reaction trigger declaration / Guide 13 | Verified | W&W PDF page 84 permits Protego and Protego Maxima as an action or as a reaction when hit by an attack; the reaction's AC applies to that attack. Both W&W packs now declare typed `WhenHitByAttack` metadata. Content validation requires the spell to target the caster and apply a condition; tests cover both valid catalog definitions and malformed target/effect data. This change does not pause combat or cast the reaction. Academy `.115` / `0.1.107` upgrades to `.116` / `0.1.108` only with exact previous fingerprints `faf42e1cb7e7fac44f02b4dcb4c3c59e0b0801d908d385be22361befff3b0bed` / `40bd4735b758ee3a7d9cda64bddec988beb8a8cd4bff6ea35745ea5590f49dab`; standalone `.109` to `.110` accepts the adjacent patch. Save schema 11 is unchanged. The focused save-migration and content-validation tests pass; all 725 workspace tests, formatting, locked check, strict Clippy, strict Academy/embedded and standalone W&W, D&D 2014/2024 validation, and Academy doctor pass. Current doctor fingerprints `d9f84469354ee94b185acfaa54a7669f1b499aed016a9974dc8299515141a793` / `b78875aa0dbfc1d3aefbccd5266cc8d6310d35ed963aa74c67695a2a15c63066`. The runtime reaction pause, choice, attack reassessment, and manual TUI playtest remain open. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-12-04 | Phase 6 Protego reaction runtime / Guide 13 | Verified | Core now records a pending enemy attack, uses the saved roll for a spell or decline, recalculates AC before damage, and rejects unrelated actions while pending. The TUI shows eligible reactions, opens a filtered spellbook with `p`, declines with `Esc`, and restores the prompt from saved combat state. Optional pending data preserves schema-11 compatibility. Tests cover eligible and unavailable spells/resources, slot spending, reassessment to a miss, rejected-action immutability, event replay, pending-save round trip, old saves, and TUI filtering. `cargo fmt --all -- --check`, workspace check, strict Clippy, workspace tests, strict Academy/W&W validation, and Academy doctor pass. Doctor fingerprints remain `d9f84469354ee94b185acfaa54a7669f1b499aed016a9974c67695a2a15c63066` / `b78875aa0dbfc1d3aefbccd5266cc8d6310d35ed963aa74c67695a2a15c63066`. Manual 80x24 playtesting remains open. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope. |


| 2026-12-04 | Phase 6 Protego reaction descriptions and pack compatibility / Guide 13 | Verified | Corrected the embedded and standalone Protego and Protego Maxima descriptions to match the implemented pause, filtered spellbook, saved-roll reassessment, and decline behavior. Academy `.108` / embedded `.116` upgrades to `.109` / `.117` only with exact predecessor fingerprints `d9f84469354ee94b185acfaa54a7669f1b499aed016a9974dc8299515141a793` / `b78875aa0dbfc1d3aefbccd5266cc8d6310d35ed963aa74c67695a2a15c63066`; standalone `.110` to `.111` accepts adjacent patch saves. Save schema 11 is unchanged. Exact-fingerprint migration/resume and mismatch rejection, standalone patch compatibility, the full workspace suite, formatting, locked check, strict Clippy, strict Academy/W&W validation, and Academy doctor pass. Current doctor fingerprints are `4230b27ae94a232c092e39fd592d05114fd6c7fdcf94ed63ce0c6956258f88bd` / `5b371b5a60499bdebafcf45a859ab271185b3e18956e571281c448b21d2ae3da`. In an isolated 80×24 run, casting Protego rechecked the saved 20-vs-AC-16 hit against AC 21 and prevented HP loss. Manual decline and pending-save resume remain open. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-12-04 | Phase 6 hostile spell action content contract / Guide 13 | Verified | Added optional serde-defaulted `DuelHostileSpellAction` data for ruleset spell ID, cast level, save DC, directly targeted combatants, and area members. Campaign validation checks the catalog reference, cast level and DC, unique affected-combatant membership including the player, area membership, and enemy save modifiers required by the effect DSL. Legacy combat payloads default the action to absent; save schema 11 remains current. Core (289 tests) and content (145 tests) pass, including focused catalog-validation coverage. No campaign content or package version changed. The action does not yet execute; spell resolution, reaction eligibility/spending, save success, redirection, and TUI support remain open. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-12-04 | Phase 6 hostile spell pending-state persistence / Guide 13 | Verified | Added serde-defaulted pending hostile-spell state and a replayable offer event. A focused core test confirms event application and save/resume; legacy combat data continues to load without pending spell state. Save schema 11 and content versions remain unchanged. Enemy-turn casting, reaction eligibility and cost, save resolution, redirection, decline/use commands, and TUI choice remain open. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-04 | Phase 6 hostile spell caster DC plumbing / Guide 13 | Verified | Spell effect resolution now accepts a validated explicit caster DC, and event application rechecks the same DC. The focused core test verifies that the override is used and a forged DC snapshot is rejected. Ordinary player casts continue deriving their DC from the player. This is internal resolver plumbing only; enemy-turn execution, reaction choice, resource costs, automatic success, redirection, and TUI behavior remain open. No persistent fields or content versions changed. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-04 | Phase 6 Spell Deflection automatic success plumbing / Guide 13 | Verified | Added a serializable `SavingThrowAutomaticallySucceeded` application. The resolver skips the save roll and one-use saving-throw penalty, selects the success branch, and records the caster DC; replay requires the explicit DC and internal designated target. The focused core test checks no save RNG consumption, penalty preservation, RON round-trip, and rejection of altered-DC or unauthorized events without mutation. This is resolver plumbing only; hostile-turn casting, feature-based trigger authorization, reaction/Sorcery Point costs, redirection, decline/use, and TUI support remain open. No persistent field, save schema, or content version changed; schema 11 remains current. All 742 workspace tests, formatting, locked check, strict Clippy, strict Academy/W&W validation, and Academy doctor pass. Doctor fingerprints remain `c8efc6987cdd609c5d41a9b71e14eee1e8b3a5225594ee1ba5b6243827c2a8b1` / `9124cdad1b2e55cd4dc8aca9be7c5b8a1858c36c81b005ddaf8407e01ba8d4a1`. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-04 | Phase 6 Spell Deflection eligibility query / Guide 13 | Verified | Added public `spell_deflection_options` and `SpellDeflectionOptions`. The query requires an active typed deflection feature, knowledge of a pending save-based spell, player membership in its direct or area targets, and sufficient class-configured Sorcery Points. It returns cost/range and excludes redirect targets in the original membership or beyond range. It is read-only: no points are spent and no spell is resolved. Tests cover missing save, feature, known spell, points, original membership, and range. No persistent field, save schema, or content version changed. All 743 workspace tests pass with formatting, locked check, strict Clippy, strict Academy/W&W validation, and Academy doctor; fingerprints remain `c8efc6987cdd609c5d41a9b71e14eee1e8b3a5225594ee1ba5b6243827c2a8b1` / `9124cdad1b2e55cd4dc8aca9be7c5b8a1858c36c81b005ddaf8407e01ba8d4a1`. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-04 | Phase 6 Spell Deflection no-save eligibility correction / Guide 13 | Verified | Readable W&W PDF page 13 confirms a spell without a saving throw remains deflectable and has no effect on the player. The core query now accepts known no-save spells and reports has_saving_throw separately, so automatic success is only applicable when a save exists. Focused eligibility coverage checks both spell forms plus feature, known-spell, resource, original-membership, and range gates. All 743 workspace tests pass with formatting, locked check, strict Clippy, strict Academy and standalone W&W validation, and Academy doctor. Doctor fingerprints remain c8efc6987cdd609c5d41a9b71e14eee1e8b3a5225594ee1ba5b6243827c2a8b1 / 9124cdad1b2e55cd4dc8aca9be7c5b8a1858c36c81b005ddaf8407e01ba8d4a1. No save schema or content version changed. Runtime casting, reaction spending, effect resolution/redirection, and TUI choice remain open. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-12-04 | Phase 6 Spell Deflection cast-level effect classification / Guide 13 | Verified | The read-only eligibility query now classifies the actual effect plan at the authored hostile cast level, including slot upcasting and caster-level cantrip scaling. `DuelHostileSpellAction` records caster level, validates 1–20, and defaults an omitted legacy field to level 1. Focused tests cover upcast and scaled-cantrip saves, invalid levels, and legacy deserialization. Full workspace tests (744), format check, locked check, strict Clippy, strict Academy/W&W validation, and Academy doctor pass. Save schema 11, content versions, and doctor fingerprints remain unchanged. Enemy-turn casting, reaction spending, save/redirection outcomes, and TUI choice remain open. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-12-04 | Phase 6 hostile spell cast-level content validation / Guide 13 | Verified | Campaign validation now calls the documented core cast-plan expansion for each action's authored slot and caster levels. It requires area facts and opponent save modifiers only when those effects are active; focused tests cover an upcast-only area/save and a level-scaled cantrip save. The public helper is shared with core eligibility logic to prevent rule drift. No campaign content/version or save schema changed. All 745 workspace tests, format check, locked check, strict Clippy, strict Academy/standalone W&W validation, and Academy doctor pass; fingerprints remain unchanged. Enemy-turn execution, reaction handling, spell outcomes/redirection, and TUI support remain open. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-12-07 | Phase 6 hostile spell enemy-turn resolution / Guide 13 | Partial | The enemy turn now resolves the authored hostile spell once per duel for the supported typed effect subset and records ordered applications in `CombatHostileSpellCast`. Runtime and replay share cast-level expansion and target/area validation; altered cast facts are rejected without mutation. Direct damage, conditions, saving throws, and the existing single shared-damage area-save shape are supported. Ranged spell attacks and effects requiring unmodeled enemy spell-attack or casting-ability values remain unsupported. The cast currently resolves immediately instead of opening Spell Deflection, so eligibility, Sorcery Point spending, save/redirection outcomes, decline/use, and TUI choice remain open. Workspace tests (748), format, locked check, strict Clippy, strict Academy/W&W validation, and Academy doctor pass. Schema 11 and content versions remain unchanged; current doctor fingerprints are `c8efc6987cdd609c5d41a9b71e14eee1e8b3a5225594ee1ba5b6243827c2a8b1` / `9124cdad1b2e55cd4dc8aca9be7c5b8a1858c36c81b005ddaf8407e01ba8d4a1`. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-12-07 | Phase 6 hostile spell reaction and Spell Deflection / Guide 13 | Partial | The enemy now resolves its authored hostile spell once per duel for the supported effect subset. Eligible Willpower characters can spend twice the spell's cast level in Sorcery Points to deflect; saves succeed automatically, effects may be redirected to a legal creature within 10 feet, and spells without saves have no effect unless redirected. Declining resolves the spell normally. Core replay checks exact resource snapshots, targets, and applications, while content validation checks saves for legal redirect targets. The TUI offers the reaction choices and persists the result. Ranged hostile spell attacks and effects needing unmodeled enemy casting statistics remain unsupported. All 753 workspace tests, format check, locked check, strict Clippy, strict Academy/W&W validation, and Academy doctor pass. Save schema 11 and content versions remain current; doctor fingerprints are `c8efc6987cdd609c5d41a9b71e14eee1e8b3a5225594ee1ba5b6243827c2a8b1` / `9124cdad1b2e55cd4dc8aca9be7c5b8a1858c36c81b005ddaf8407e01ba8d4a1`. Manual 80x24 playtesting remains open. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-07 | Phase 6 hostile spell reaction 80x24 viewport coverage / Guide 13 | Partial | Added an 80x24 TUI regression check for the reaction prompt and selection scrolling: initial deflection and legal redirect options render, and moving to decline scrolls that choice into view. This verifies automated viewport behavior only. Manual testing of reaction outcomes, resource cost, redirection, and save/resume while pending remains open. All 754 workspace tests, formatting, locked check, strict Clippy, strict Academy/W&W validation, and Academy doctor pass. Schema 11, content versions, and doctor fingerprints remain unchanged (`c8efc6987cdd609c5d41a9b71e14eee1e8b3a5225594ee1ba5b6243827c2a8b1` / `9124cdad1b2e55cd4dc8aca9be7c5b8a1858c36c81b005ddaf8407e01ba8d4a1`). | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-07 | Phase 6 hostile ranged spell attacks / Guide 13 | Partial | Hostile `RangedSpellAttack` plans now resolve with an encounter-authored optional spell attack bonus. Content validation requires the bonus only when the active cast plan contains a ranged attack. Runtime and replay use the enemy attacker, condition-based roll mode, target AC, and typed on-hit effects; Spell Deflection can redirect a no-save attack. A missing bonus defaults to absent for older actions, preserving save schema 11 and content versions. Effects needing an enemy casting-ability modifier and unsupported duel geometry remain open. All 754 workspace tests, formatting, locked check, strict Clippy, strict Academy/W&W validation, and Academy doctor pass; doctor fingerprints remain unchanged. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-07 | Phase 6 hostile enemy casting modifier / Guide 13 | Partial | `DuelHostileSpellAction` can now carry an optional enemy spellcasting-ability modifier in the valid -5..=10 range. Validation requires it when the active cast plan needs it; runtime and replay use it for `CastingAbilityDamage` and `Knockback`. Focused coverage checks Sagittario-shaped attack damage, Depulso-shaped push distance, legacy action deserialization, and forged-modifier rejection. The optional field defaults absent, keeping save schema 11 and content versions unchanged. All 755 workspace tests, format check, locked check, strict Clippy, strict Academy/W&W validation, Academy doctor, and `git diff --check` pass. Doctor fingerprints remain `c8efc6987cdd609c5d41a9b71e14eee1e8b3a5225594ee1ba5b6243827c2a8b1` / `9124cdad1b2e55cd4dc8aca9be7c5b8a1858c36c81b005ddaf8407e01ba8d4a1`. Manual 80x24 reaction playtesting and broader spell/targeting support remain open. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-07 | Phase 6 player-side typed resistance / Guide 13 | Partial | Added feature-only `ResistDamageType` to the typed rules DSL. Typed spell and movement-trigger damage aimed at the player now halves after save adjustments; replay recomputes resistance from active character features and rejects a forged marker. Basic attacks remain untyped, and timed or condition-granted resistance remains open. No save field, campaign content, or pack version changed. All 757 workspace tests, format check, locked check, strict Clippy, strict Academy/W&W validation, Academy doctor, and `git diff --check` pass. Doctor fingerprints remain `c8efc6987cdd609c5d41a9b71e14eee1e8b3a5225594ee1ba5b6243827c2a8b1` / `9124cdad1b2e55cd4dc8aca9be7c5b8a1858c36c81b005ddaf8407e01ba8d4a1`. Manual reaction outcomes are recorded in later verified entries; broader Phase 6 spell and duel gaps remain open. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-07 | Phase 6 typed blindness and visible-target eligibility / Guide 13 | Partial | Added `ConditionTag::Blinded`; visible-opponent spell policies now reject a blinded player in the shared spellbook, runtime, and replay target query. Conjunctivia, Melofors, and Obscuro declare the tag in both W&W catalogs; Melofors uses `VisibleCreatureWithin` per PDF p. 80. General darkness, cover, obstacles, and line-of-sight geometry remain open. Save schema 11 remains unchanged. Academy `.118` to `.119` checks exact fingerprints `c8efc6987cdd609c5d41a9b71e14eee1e8b3a5225594ee1ba5b6243827c2a8b1` / `9124cdad1b2e55cd4dc8aca9be7c5b8a1858c36c81b005ddaf8407e01ba8d4a1`; standalone `.112` to `.113` accepts adjacent patch saves. All 760 workspace tests, formatting, locked check, strict Clippy, strict Academy/embedded/standalone W&W and D&D 2014/2024 validation pass. Doctor fingerprints are `5b468ccc494f08597f6ac895c2899ebe68bfcb479c99acacc091fb669287735e` / `54a3063b619085c7f82cd746c064aa7421f9080b7f2b193d9236ca69646d02d5`. Manual 80x24 review remains open: use a W&W test duel/save with Melofors and Conjunctivia known and `ww.condition.obscuro` active on the player. Confirm Melofors is unavailable while Conjunctivia remains available. Save and reload while blinded to verify persistence, then remove blindness and confirm Melofors returns. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-07 | Phase 6 hostile spell reaction manual review / Guide 13 | Verified | At 80x24 in isolated temporary fixtures, Incendio auto-succeeded on the save and applied half of 9 rolled damage (4); Rictusempra deflection without redirect recorded no applications; redirection at 10 feet recorded the enemy target. Each deflection spent 2 Sorcery Points. Declining at 30 feet resolved the attack normally (9 vs. AC 15; miss) without spending points. Quit/resume restored a pending reaction. The fixture exposed the level-3 feature at level 1 only for this manual review; no shipped progression or production content changed. Broad Phase 6 spell coverage remains open; Protego manual review is recorded in its own verified entry. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-07 | Phase 6 Protego reaction manual review / Guide 13 | Verified | At 80x24 in a fresh isolated character fixture, Protego was offered for a Rain Wraith attack (21 vs. AC 14). Quit/resume restored the pending prompt; Esc declined, the hit resolved for 2 damage (HP 12 to 10), and first-level slots remained 2/2. The earlier Protego acceptance run rechecked 20 vs. AC 16 against AC 21, missed, and caused no HP loss. Production content was unchanged. The broader typed-spell umbrella and separate dedication break/repeat-save checks remain open. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-07 | Phase 6 player action removal for Obscuro / Guide 13 | Verified | The player can spend a duel action to remove an active `ActionRemovable` condition without a configured ability-check escape. The ruleset title appears in the menu; core replay validates the selected condition and before/after snapshots, and the enemy response uses the updated condition list. Focused core and TUI tests cover selection, escape-check exclusion, replay, forged-index rejection, and the player log line. All 762 workspace tests pass with formatting, locked check, strict Clippy, strict Academy/W&W validation, and Academy doctor. Doctor fingerprints remain `5b468ccc494f08597f6ac895c2899ebe68bfcb479c99acacc091fb669287735e` / `54a3063b619085c7f82cd746c064aa7421f9080b7f2b193d9236ca69646d02d5`. Save schema 11, content versions, and pack contents are unchanged. Manual 80x24 testing with a level-5-or-higher caster and save/resume remains open. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-07 | Phase 6 typed opponent basic-attack resistance / Guide 13 | Partial | Encounters can optionally type the opponent's basic attack. A matching player `ResistDamageType` feature halves the roll, rounding down. The damage event records type, pre-resistance roll, and resistance result; replay and event application validate them against encounter setup and the active feature. Missing fields preserve old untyped saves and event batches; save schema 11 and pack versions are unchanged. Focused core coverage verifies reduction, replay, and forged-marker rejection. All 763 workspace tests, formatting, locked check, strict Clippy, strict Academy/W&W validation, and Academy doctor pass. Doctor fingerprints are `5b468ccc494f08597f6ac895c2899ebe68bfcb479c99acacc091fb669287735e` / `54a3063b619085c7f82cd746c064aa7421f9080b7f2b193d9236ca69646d02d5`. Player weapon attacks, untyped damage, and timed/condition-granted resistance remain open; Phase 6 / Guide 13 remains active toward Guide 23 / Phase 23 / version `1.23.1`, with npm/npx out of scope. |
| 2026-12-07 | Phase 6 condition-based typed resistance / Guide 13 | Partial | Rulesets can map an active combat condition to a damage type; resistance applies only while that condition has remaining rounds and targets either duel combatant in supported typed damage paths. Feature and condition resistance combine into one half-damage adjustment. Content validation rejects missing condition references and duplicate pairs, and replay recomputes the resisted result from the active condition. The existing condition save lifecycle is reused; no character save field, schema, or pack version changed. Focused core/content tests pass, as do all 764 workspace tests, formatting, locked check, strict Clippy, strict Academy/W&W validation, and Academy doctor. Doctor fingerprints remain `5b468ccc494f08597f6ac895c2899ebe68bfcb479c99acacc091fb669287735e` / `54a3063b619085c7f82cd746c064aa7421f9080b7f2b193d9236ca69646d02d5`. Untyped attacks and player weapon attacks remain open. At 80x24, save/resume restored active Incarcerous and a typed fire hit was reduced from 2 to 1 (`resisted: true`); the condition then expired. A full-damage hit after expiry remains unverified. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-07 | Phase 6 untyped opponent basic-attack damage / Guide 13 | Verified | A core replay test gives the player Fire Resistance while the encounter leaves `enemy_basic_attack_damage_type` absent. The opponent's attack applies its full recorded roll with no `damage_adjustment`; replay reproduces the damage and rejects forged fire-resistance metadata. Typed resistance is only applied when content authors a type. Player weapon attacks and broader Phase 6 spell/actor/area gaps remain open. No save schema or content version changed. All 765 workspace tests, formatting, locked check, strict Clippy, strict Academy/W&W validation, Academy doctor, and `git diff --check` pass. Doctor fingerprints remain `5b468ccc494f08597f6ac895c2899ebe68bfcb479c99acacc091fb669287735e` / `54a3063b619085c7f82cd746c064aa7421f9080b7f2b193d9236ca69646d02d5`. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-07 | Phase 6 Protego low-level spell-attack ward / Guide 13 | Verified | The W&W PDF page 84 rule is implemented through a typed ward tag on Protego in both W&W catalogs; Protego Maxima does not carry it. An active ward stops a hostile ranged spell attack when its effective cast level is at most half the player's proficiency bonus, rounded down, before attack or on-hit rolls. Replay validates the active ward, target, spell level, and proficiency bonus; redirected attacks resolve against their new target. The combat log reports the blocked spell. Save schema 11 remains current. Academy is 0.1.112, embedded W&W is 1.4-storyforge.120, standalone W&W is 1.4-storyforge.114. Academy predecessor fingerprints and adjacent standalone patches remain compatible. All 769 workspace tests, formatting, locked check, strict Clippy, strict Academy/W&W validation, Academy doctor, and git diff --check pass. Doctor fingerprints are f1001d7afca80a4d1359791e539d495487f9c499ff9780ddefa975629d788255 / afe03869f0edfedaeb0b2d4b1de94174d936955d56e6d5b5e867e6af77f44200. Manual 80x24 ward testing and broader Phase 6 combat gaps remain open. Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-12-07 | Phase 6 player unarmed strike / Guide 13 | Partial | The one-opponent duel offers an unarmed strike only at exact authored separation of five feet or less, with Strength plus proficiency to hit and max(0, 1 + Strength modifier) bludgeoning damage. It uses the current condition-based attack mode and opponent AC; typed resistance halves damage, rounding down. Replay checks the RNG-derived attack roll, target AC, damage, and resistance facts. The TUI exposes the action only in reach. All 764 workspace tests pass (149 content, 310 core, 305 TUI); formatting, locked check, strict Clippy, strict Academy and standalone W&W validation, doctor, and git diff --check pass. Academy 0.1.112 / embedded W&W 1.4-storyforge.120 / standalone W&W 1.4-storyforge.114; schema 11. Doctor fingerprints: f1001d7afca80a4d1359791e539d495487f9c499ff9780ddefa975629d788255 / afe03869f0edfedaeb0b2d4b1de94174d936955d56e6d5b5e867e6af77f44200. Manual 80x24 playthrough, item-backed weapons, the level-10 Duelist bonus, Extra Attack, and attacks without exact separation remain open. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-12-07 | Phase 6 Muggle Dueling unarmed damage / Guide 13 | Partial | Charms level-10 Muggle Dueling declares a typed passive in both W&W catalogs; core adds the character proficiency bonus after the baseline unarmed damage minimum and replay recomputes it from the active feature and total level before resistance. Focused core/content tests, exact Academy `.120` fingerprint migration, and standalone `.114` adjacency pass. All 768 workspace tests pass (150 content, 311 core, 307 TUI), along with formatting, locked check, strict Clippy, strict Academy/W&W validation, doctor, and git diff --check. Academy 0.1.113 / embedded W&W 1.4-storyforge.121 / standalone W&W 1.4-storyforge.115; schema 11. Doctor fingerprints: 9eee639b77f8133f0ca4a6f7ee89e2363a50c59b333949635e3911f9efce7f56 / 34f020aba091e00e52eecdcdaaf03be8c0e9b9b2ad3d5d7dc2be0fb1cf9ed96c. Grappling/disarming checks, the unarmed 80x24 manual playthrough, item-backed weapons, Extra Attack, and broader Phase 6 gaps remain open. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-12-07 | Phase 6 unarmed-strike manual review / Guide 13 | Verified | In an isolated 80x24 Academy copy, character creation placed wand selection before cantrip and known-spell selection. At the Practice Ring's 30-foot separation, Unarmed strike was absent; after reaching five feet, it appeared. The recorded attack hit at 21 vs. AC 12 and dealt 1 damage. Quit/resume restored Round 3 at five feet, HP 8/10, enemy HP 10/16, and the “Attempted unarmed strike” combat-log entry. The original Academy save was excluded from the copy and remained untouched. Current packages are Academy 0.1.113, embedded W&W 1.4-storyforge.121, and standalone W&W 1.4-storyforge.115; save schema 11. This verifies the baseline action only. Muggle Dueling's level-10 damage bonus still needs its own manual check; item-backed weapons, Extra Attack, and broader Phase 6 gaps remain open. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-12-07 | Phase 6 item-backed weapon strikes / Guide 13 | Partial | Ruleset items can define an attack ability, damage dice/type, reach, and proficiency ID, equip into a dedicated Weapon slot, and strike the one-opponent duel target only in reach. Proficiency applies only when owned; critical hits double damage dice; typed resistance and roll facts are replay-checked. Content validation rejects malformed profiles. The optional equipment field defaults empty for legacy saves, so schema 11 remains current. Focused core/content coverage and all 780 workspace tests pass; formatting, locked check, strict Clippy, strict Academy/W&W validation, and Academy doctor pass. Academy 0.1.113 / embedded W&W 1.4-storyforge.121 / standalone W&W 1.4-storyforge.115; no pack content changed. No W&W weapon statistics were invented. Manual 80x24 playtesting with a pack-authored weapon, Extra Attack, and wider Phase 6 rules remain open. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-08 | Phase 6 Muggle Dueling tagged Strength checks / Guide 13 | Partial | Muggle Dueling adds proficiency bonus to authored Strength checks tagged Grapple or Disarm through typed `AddProficiencyBonusToAbilityCheck`. The passive requires the active feature and matching ability/tag, but no skill proficiency. Content validation rejects empty or duplicate tags and non-feature placement. Core tests cover both tags and nonmatching cases. Actual grapple/disarm combat commands remain open. Academy 0.1.114 / embedded W&W 1.4-storyforge.122 / standalone W&W 1.4-storyforge.116; save schema 11. The Academy `.121` predecessor is fingerprint-checked; standalone `.115` to `.116` and `.114` to `.116` migrations pass. All 783 workspace tests, formatting, locked check, strict Clippy, strict Academy/W&W validation, and doctor pass. Doctor fingerprints: 01a341bb324510f13e21e186e1c119eefcd4b75e597cc3bd5629c4f0b9d2af58 / 222c21d1d12a182f8da2ffb683e5e4b3ff9b1147346ac568f5108389fa7042e9. Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-12-08 | Phase 6 W&W 2014 Grapple contest / Guide 13 | Partial | The one-opponent duel offers Grapple only at five feet or less when opponent size is known and at most Large, the opponent can act, and the W&W Grappled condition declares the `GrappleContest` opt-in. The player rolls Strength (Athletics), applying proficiency and the typed Muggle Dueling Grapple bonus where applicable; the opponent contests with its stronger authored Strength or Dexterity check. Strictly winning applies the replay-checked Grappled condition; ties and losses do not. The opponent's turn uses a fresh escape contest against a fresh player Strength (Athletics) check; a tie leaves it grappled, and the enemy gives up its attack to escape. Content validation requires the contest condition to also be Grappled, ActionRemovable, UntilDispelled, have an escape ability, and stop movement. Focused core/content/TUI tests pass, including replay and migration coverage. Academy 0.1.115 / embedded W&W 1.4-storyforge.123 / standalone W&W 1.4-storyforge.117; schema 11. Academy `.122` compatibility uses exact predecessor fingerprints 9eee639b77f8133f0ca4a6f7ee89e2363a50c59b333949635e3911f9efce7f56 / 34f020aba091e00e52eecdcdaaf03be8c0e9b9b2ad3d5d7dc2be0fb1cf9ed96c; standalone `.116` and `.114` patches upgrade to `.117`. All 791 workspace tests, formatting, locked check, strict Clippy, strict Academy/W&W validation, Academy doctor, and `git diff --check` pass. Doctor fingerprints are 1f877ddd92863788530ee3c1e91d84c5070434995c09d73bb6f12552b4fb7e13 / 26ce814342a7ea906ab031c72bb317b3b6dd205d60fda0248a6d2dcd4371c297. Player size is assumed Medium and free-hand availability is not modeled; disarm actions and broader Phase 6 combat gaps remain open. The isolated 80x24 TUI test remains pending. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-08 | Phase 6 Expelliarmus / Guide 13 | Partial | Both W&W catalogs add the page-73 Expelliarmus ranged attack and typed `DropHeldObject` on-hit effect. It drops one authored held object 10 feet in a random direction; slot 3+ adds 10 feet per slot and allows a chosen direction. TUI object selection, random/selected direction, replay validation, and empty-hand no-op are implemented. Serde-defaulted held/dropped object lists preserve save schema 11. Academy `.115` migration checks exact fingerprints 1f877ddd92863788530ee3c1e91d84c5070434995c09d73bb6f12552b4fb7e13 / 26ce814342a7ea906ab031c72bb317b3b6dd205d60fda0248a6d2dcd4371c297; standalone `.117 -> .118` and `.114 -> .118` compatibility pass. All 796 workspace tests, `cargo fmt --all -- --check`, locked workspace check, strict Clippy, strict Academy and standalone W&W validation, and Academy doctor pass. Doctor fingerprints: 1b5419d4e5da049facd985a4a70ea9b6ab704c4f462fd5e1546a85b08cca1a3e / ffd89717111da3e55e685bd718354a920c7ce6c0bf432681e177de85ca1f3698. Manual 80x24 selection/drop/save-resume playtest remains open. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |

| 2026-12-08 | Phase 6 Expelliarmus spellbook preview / Guide 13 | Partial | The spellbook now reports the computed drop distance for the selected slot. A TUI regression cycles from no object to a second held item, advances from a 2nd-level to a 3rd-level slot, chooses North, and confirms the 20-foot preview. All 797 workspace tests, formatting, locked check, strict Clippy, strict Academy/W&W validation, and Academy doctor pass; content versions and fingerprints are unchanged. Manual 80x24 playtesting remains open. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |

| 2026-12-08 | Phase 6 Grapple manual TUI follow-up / Guide 13 | Partial | In an isolated 80x24 Academy copy, Grapple was absent at 30 feet and appeared at five feet. A winning player contest (20 vs. 7) applied Grappled to the authored Medium Rain Wraith. Its turn spent the action on a fresh escape check; the opponent's 6 lost to the player's 21, and the condition remained. Quit/relaunch restored the active condition. After the player moved to 35 feet, the opponent spent its next response escaping instead of closing the distance; that escape succeeded and separation remained 35 feet. Initial tie/loss and tied escape outcomes were not forced manually; automated coverage now includes initial loss, initial tie, and tied escape replay. The source campaign save remained untouched. Two focused core regression tests were added; gameplay behavior, content versions, fingerprints, and schema 11 remain unchanged. All 799 workspace tests pass with formatting, locked check, strict Clippy, strict Academy/W&W validation, and Academy doctor; fingerprints remain 1b5419d4e5da049facd985a4a70ea9b6ab704c4f462fd5e1546a85b08cca1a3e / ffd89717111da3e55e685bd718354a920c7ce6c0bf432681e177de85ca1f3698. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-08 | Phase 6 empty-point area spells / Guide 13 | Partial | `CastSpellAtAreaPoint` accepts a legal 5-foot point strictly between the player and the single opponent. Confringo and Expulso resolve only represented combatants within the radius; replay validates the point and shared damage/push snapshots. The spellbook `o` action cycles between actor-centered casts and legal empty points. A serde-defaulted event field preserves schema 11; the old-event test confirms missing fields decode as `None`. Core geometry tests cover player-only, opponent-only, both, no target, and invalid points. The Confringo TUI regression checks the selected point, rejected-point state preservation, replay, and save/resume. All 801 workspace tests pass; formatting, locked check, strict Clippy, strict Academy/W&W validation, and Academy doctor pass. Content versions and fingerprints are unchanged. | Manual 80x24 spellbook review remains open; broader creature, object, and map geometry work remains open. Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-08 | Phase 6 Expelliarmus availability and manual review / Guide 13 | Verified | Review found the unstarred 2nd-level Charm in the spell catalog and effect definitions but absent from all three Casting Style spell grants in both W&W catalogs. It is now selectable by Willpower, Technique, and Intellect. Academy `.116` to `.117` checks exact predecessor fingerprints `1b5419d4e5da049facd985a4a70ea9b6ab704c4f462fd5e1546a85b08cca1a3e` / `ffd89717111da3e55e685bd718354a920c7ce6c0bf432681e177de85ca1f3698`; standalone `.118` to `.119` patch compatibility is covered. In an isolated 80x24 Academy run, a slot-2 hit dropped the selected Practice Wand 10 feet South. Quit/relaunch restored the round, slot use, drop, and remaining Field Guide. A slot-3 hit dropped the selected Field Guide 20 feet North. A further hit with no held objects still resolved and recorded `HeldObjectDropHadNoTargetObject` without adding a dropped object. The production campaign/save remained untouched. All 803 workspace tests pass (154 content, 325 core, 2 character-math, 5 creation-flow, 317 TUI); formatting, locked check, strict Clippy, strict Academy/W&W validation, and Academy doctor pass. Current Academy fingerprints: ruleset `adb819aa40038754809c5d390d5594f383e7228f60c477b73e166e5d607c7a52` / campaign `c498ef3632f0873f828d8d500ee401624e465258540a71e0fd39b4bcf81e80ac`. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-08 | Phase 6 Expelliarmus availability and manual review / Guide 13 | Verified | Review found the unstarred 2nd-level Charm in the spell catalog and effect definitions but absent from all three Casting Style spell grants in both W&W catalogs. It is now selectable by Willpower, Technique, and Intellect. Academy `.116` to `.117` checks exact predecessor fingerprints `1b5419d4e5da049facd985a4a70ea9b6ab704c4f462fd5e1546a85b08cca1a3e` / `ffd89717111da3e55e685bd718354a920c7ce6c0bf432681e177de85ca1f3698`; standalone `.118` to `.119` patch compatibility is covered. In an isolated 80x24 Academy run, a slot-2 hit dropped the selected Practice Wand 10 feet South. Quit/relaunch restored the round, slot use, drop, and remaining Field Guide. A slot-3 hit dropped the selected Field Guide 20 feet North. A further hit with no held objects still resolved and recorded `HeldObjectDropHadNoTargetObject` without adding a dropped object. The production campaign/save remained untouched. All 803 workspace tests pass (154 content, 325 core, 2 character-math, 5 creation-flow, 317 TUI); formatting, locked check, strict Clippy, strict Academy/W&W validation, and Academy doctor pass. Current Academy fingerprints: ruleset `adb819aa40038754809c5d390d5594f383e7228f60c477b73e166e5d607c7a52` / campaign `c498ef3632f0873f828d8d500ee401624e465258540a71e0fd39b4bcf81e80ac`. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-08 | Phase 6 Grapple manual edge completion / Guide 13 | Verified | In isolated 80x24 Academy copies, a forced initial loss was 7 vs. 139, applied no Grappled condition, and was followed by a 10-vs.-AC-12 miss. A seed-53 fixture with RNG counter 0 and opponent Strength modifier -4 produced a player win of 22 vs. 10, then a tied escape at 10 vs. 10. The tie left Grappled active in round 5 and after save/relaunch. Only disposable temporary saves were adjusted; source campaign/save remained untouched. No gameplay, content version, fingerprint, or save schema changed. The latest workspace verification remains 803 passing tests. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |

| 2026-12-08 | Phase 6 area-center spell descriptions and manual review / Guide 13 | Partial | Corrected Confringo and Expulso descriptions in both W&W catalogs to explain that the spellbook supports a legal empty 5-foot point between the player and opponent; other creatures and specified object effects remain unsupported. Academy .125 to .126 accepts only the prior ruleset/campaign fingerprints adb819aa40038754809c5d390d5594f383e7228f60c477b73e166e5d607c7a52 / c498ef3632f0873f828d8d500ee401624e465258540a71e0fd39b4bcf81e80ac; standalone .119 to .120 patch compatibility is covered. Save schema 11 is unchanged. In a disposable 80x24 Academy copy, a 3rd-level Confringo empty-point cast recorded center Some(5), one shared 8d6 roll (28), both represented Dexterity saves, and slot use; HP and slot state returned after relaunch. Full/half branches, slot-4 scaling, and Expulso push cases remain manual. All 805 workspace tests pass (154 content, 325 core, 2 character-math, 5 creation-flow, 319 TUI); formatting, locked check, strict Clippy, strict Academy/W&W validation, doctor, and diff check pass. Current doctor fingerprints: ruleset 6e21e4f6505c0881fe1315e1f61a42e5d6cb8a4a278d470e446de87bba137e89; campaign 3032a643da425404f7a0411780ae082a516b0f65bf30b3df34f0c016fef38039. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; complete the remaining manual area checks before advancing. npm/npx remains out of scope. |
| 2026-12-08 | Phase 6 Expulso save branches and push / Guide 13 | Partial | In separate disposable 80x24 Academy copies, an empty center 5 feet from the player and opponent 10 feet away produced both Constitution-save outcomes. Failure applied the shared 4d8 roll (18 damage) and replay recorded the non-center push from 10 to 20 feet; success halved the same roll to 9 damage and recorded no push. Both casts spent a 3rd-level slot, and quitting/relaunching restored HP and slot use. No production pack or save changed. This verifies the Expulso failure/success branches for one non-center opponent. Confringo full/half branches, slot-4 scaling, and a center creature's push behavior remain open; no content version, fingerprint, or save schema changed. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |

| 2026-12-09 | Phase 6 area spell branches and upcasts / Guide 13 | Verified | Disposable TUI fixtures verify Confringo 3rd-level failed/successful save damage (24/12 on one shared 8d6 roll of 24), 4th-level 15-foot radius and shared 9d6 roll (27), Expulso 3rd-level failure push and success/no-push branches, and a 4th-level failed-save centered target taking 28 from a shared 5d8 roll without self-push. HP, positions, and slot use returned after relaunch. Synthetic temporary 4th-level slots were used only in test fixtures; production saves and campaign content were untouched. Broader actors, object effects, and map geometry remain open. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |

| 2026-12-09 | Phase 6 Ferula bandaging and Medicine stabilization / Guide 13 | Partial | W&W PDF page 74: both catalogs implement Ferula healing plus a 100-round bandaging condition. A downed duel target enables Wisdom (Medicine) DC 10 with Advantage, restoring 1 HP on success. Outside-duel healing remains supported; its event explicitly records that duel-round condition timing is unavailable. Academy 0.1.118 to 0.1.119, embedded W&W 1.4-storyforge.126 to .127, and standalone W&W .120 to .121 compatibility pass; save schema remains 11. Core replay/forgery, Academy spellbook, and all 809 workspace tests pass. Formatting, locked check, strict Clippy, strict Academy and standalone W&W validation, doctor, and diff check pass. Doctor fingerprints: ruleset 925f06ba41f047db6d27214baf5066086b92e73045e7898cee55d64047229c2a; campaign c415bb60c9ef1875a07ee13da99f1dd70f11141dcbbf31ec90f6d408bd0a94c3. | Manual 80x24 Ferula duel/save-resume review remains pending. Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version 1.23.1; npm/npx remains out of scope. |

| 2026-12-09 | Phase 6 Disarm / Guide 13 | Partial | The one-opponent duel now offers Disarm for each authored opponent-held object at five feet or less. The player rolls Strength (Athletics), including typed feature bonuses; the opponent contests with its higher authored Strength or Dexterity modifier. A strict win drops the selected object at the opponent's feet; ties and losses leave it held. Core replay regenerates the action batch and validates the object and held/dropped snapshots; tests cover success, failure, invalid no-roll attempts, replay, and forged locations. TUI regression verifies both choices at five feet and none at ten feet. No content version or save schema change: Academy 0.1.119 / embedded W&W 1.4-storyforge.127 / standalone W&W 1.4-storyforge.121; schema 11. All 811 workspace tests, formatting, locked check, strict Clippy, strict Academy/W&W validation, doctor, and diff check pass. Doctor fingerprints: 925f06ba41f047db6d27214baf5066086b92e73045e7898cee55d64047229c2a / c415bb60c9ef1875a07ee13da99f1dd70f11141dcbbf31ec90f6d408bd0a94c3. Manual 80x24 playtest and save/resume remain pending; current encounter data does not model grip, two-handed use, or Capto protection. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-09 | Phase 6 Disarm manual TUI follow-up / Guide 13 | Partial | In an isolated 80x24 Academy copy, Disarm Practice Wand resolved at five feet: Strength (Athletics) 21 beat the opponent's 7, the wand dropped at the opponent's feet, and Field Guide remained held. Quit/relaunch restored Round 2, the dropped wand, the held Field Guide, and a visible Disarm Field Guide action. The production campaign and save were untouched. Manual tie/loss, 10-foot, and empty-handed cases remain open; Capto protection, grip status, and two-handed use remain unsupported by encounter data. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |

| 2026-12-09 | Phase 6 Capto protection / Guide 13 | Partial | W&W PDF page 68: both W&W catalogs define Capto as a cantrip targeting an opponent-held object within five feet; it grants Advantage against nonmagical Disarm for 100 duel rounds. Core persists the exclusive expiry round on the held object, defaults that field for old schema-11 saves, and records/validates the Disarm roll mode during replay. The spellbook previews and selects one object; unrelated spells reject an injected object selection. Tests cover application to only the chosen object, ambiguous selection rejection, save serialization and old-payload decoding, Advantage through expiry, replay, and forged expiry. Academy 0.1.119 / embedded W&W 1.4-storyforge.127 exact-fingerprint migration and standalone W&W .121-to-.122 patch compatibility pass; current versions are Academy 0.1.120 / embedded .128 / standalone .122. All 821 workspace tests, formatting, locked check, strict Clippy, strict Academy/W&W validation, doctor, and diff check pass. Doctor fingerprints: ruleset `1dcf39c34544e0c4079387ec5d71e6aa547b78db89345eeeadcc8e971ba64024`; campaign `dd8d25dae2b3c746e8f00bdcba47129a6044c8bfbd437797f951630a5254f368`. Manual 80x24 casting and save/resume remain open; grip and two-handed encounter data are still unsupported. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope. |

| 2026-12-09 | Phase 6 Capto manual TUI follow-up / Guide 13 | Verified | In an isolated 80x24 campaign copy with Practice Wand and Field Guide authored as opponent-held objects, the player created Capto Qa with Capto selected after Wand, moved from 30 to five feet, and cast Capto on Practice Wand. The saved cast records that exact object and round-101 expiry. Quit/relaunch restored Round 2 at five feet with the protection still active and Disarm Practice Wand labeled with opponent Advantage. The next Disarm roll recorded Advantage (19 and 13, keeping 19); the opponent total 20 defeated the player's 8, leaving the wand held. The source campaign/save remained untouched. Manual Disarm tie/loss and 10-foot cases remain open; the empty-handed action list was also checked at five feet and offered no Disarm. Grip and two-handed encounter data are not represented. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope. |

| 2026-12-09 | Phase 6 Disarm empty-handed manual TUI follow-up / Guide 13 | Verified | An isolated 80x24 Academy copy with no authored held objects resumed at five feet. The action list offered Unarmed strike, Grapple, and Move away and contained no Disarm action. Only the disposable copy/save changed; the source campaign/save remained untouched. Tie/loss and ten-foot manual checks remain open. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-12-09 | Phase 6 Depulso contest, push, and drop / Guide 13 | Partial | W&W PDF page 70: Depulso's +8 Strength check contests a creature's Strength (Athletics) check, with Advantage against a Medium-or-smaller target; a strict win pushes a creature or throws the selected carried object the same computed distance. Both W&W catalogs use the typed contest effect. Core replay validates check dice, outcomes, positions, and held-object snapshots; content validation requires opponent Athletics data. Tests cover creature Advantage/win and tie, plus held-object success/tie and invalid/replay cases. Academy 0.1.120 to 0.1.121 requires exact predecessor ruleset/campaign fingerprints `1dcf39c34544e0c4079387ec5d71e6aa547b78db89345eeeadcc8e971ba64024` / `dd8d25dae2b3c746e8f00bdcba47129a6044c8bfbd437797f951630a5254f368`; standalone W&W .122 to .123 patch compatibility is covered. Current content: Academy .121 / embedded W&W .129 / standalone W&W .123; save schema 11. All 830 workspace tests, formatting, locked check, strict Clippy, strict validators, and doctor pass. Doctor fingerprints `b8bcf68b78557b2e9f5822d4391254cc37e78bac1f1aacca3ea0a262c03e4ace` / `bd2f796a1a99478e3031309b333e0fea4fdcd86368fa6278f3946dc159641bee`. Manual 80x24 creature-target casting/save-resume is verified in the next entry; held-object target TUI/save-resume review is verified in the following entry. Worn gear and broader map/actor targets are unsupported. Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-12-09 | Phase 6 Intus Sunt / Guide 13 | Partial | W&W PDF page 78: both W&W catalogs now model the 3rd-level Healing spell with a failed initial Constitution save, temporary exhaustion, end-of-turn saves, concentration, and 6th/7th/8th+ slot thresholds. Temporary state returns to its baseline on a successful save or effect ending; exhaustion gained while active remains. Serde defaults preserve schema 11. Academy `.129` to `.130` migration requires exact predecessor fingerprints `b8bcf68b78557b2e9f5822d4391254cc37e78bac1f1aacca3ea0a262c03e4ace` / `bd2f796a1a99478e3031309b333e0fea4fdcd86368fa6278f3946dc159641bee`; standalone W&W `.123` to `.124` patch compatibility is covered. Current versions: Academy `.122`, embedded W&W `.130`, standalone W&W `.124`. All 835 tests pass (158 content, 342 core, 2 character math, 5 creation flow, 328 TUI); formatting, locked check, strict Clippy, strict Academy and W&W validation, and doctor pass. Doctor fingerprints: ruleset `46b8dc826ac8fb8964abfc8547b772abffe42043bc07c9151a89e1654b0c8361` / campaign `89e73cf5f7b4324a4a55463eb62e909144fb7e941fac8113998d4281befe739a`. Ritual casting, poison removal, and general exhaustion penalties remain open; the manual cast/save-resume review is verified in the next entry. Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-09 | Phase 6 pack-authored weapon strike manual review / Guide 13 | Verified | In an isolated 80x24 Academy copy, the player bought and equipped a temporary Practice Sword with a pack-authored Strength, 1d6 slashing, 10-foot reach profile. Weapon strike was absent at 30 feet and appeared after moving to five feet. A roll of 11 + 2 hit AC 12 and dealt 6 slashing damage (1d6 roll 4 + Strength 2); the Rain Wraith's response missed. Quit/resume restored Round 5 at five feet, player HP 8/12, enemy HP 10/16, and the Weapon strike action. The source pack/save were untouched. Extra Attack remains open; no W&W weapon statistics were added. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-09 | Phase 6 Intus Sunt manual TUI cast/save-resume review / Guide 13 | Verified | In an isolated 80x24 Academy copy, a synthetic level-5 character cast 3rd-level Intus Sunt from 30 feet at a temporary Living opponent. Constitution save 13 - 20 = -7 against DC 11 failed and applied two exhaustion levels; the end-of-turn save 11 - 20 = -9 also failed. Quit/relaunch restored Round 5 with 9 rounds remaining, Intus Sunt active, and enemy exhaustion 2. The disposable save seeded the test character access/slot and opponent type/modifiers; production pack/save were untouched. Ritual casting, ingested-poison removal, and general exhaustion penalties remain unsupported. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-09 | Phase 6 Depulso creature-target manual TUI cast/save-resume review / Guide 13 | Verified | In an isolated 80x24 Academy copy, the spellbook showed Level 3 Depulso and the cast targeted the opponent at 30 feet. The +8 Strength check rolled 18 with Advantage (6 discarded), totaling 26 against the target Athletics roll 5 - 20 = -15. The strict win pushed the Medium opponent from 30 to 35 feet; its turn spent 5 feet moving back to 30. Quit/relaunch restored Round 2 at 30 feet with the 3rd-level slot at 1/2. The test seeded only the disposable level-5 save spell access/slot and encounter modifiers; the production pack/save were untouched. Manual held-object target selection, worn items, and broader geometry remain outside this manual check. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-09 | Phase 6 Depulso carried-object target manual TUI cast/save-resume / Guide 13 | Verified | In an isolated 80x24 Academy copy, the spellbook selected Field Guide from two opponent-held objects during a Level 3 Depulso cast. The caster's +8 Strength check rolled 11 with Advantage (9 discarded), total 19; the holder rolled 2 - 20 = -18. Field Guide dropped at the opponent's feet with a computed 0-foot throw because the test caster's casting modifier was -1, while Practice Wand remained held. The level-3 slot changed from 2/2 to 1/2; quit/relaunch restored Round 3 and the object/slot snapshots. Only the disposable save's test spell access/slot and encounter modifier were seeded; the production pack/save were untouched. Worn gear and broader targets remain unsupported. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-09 | Phase 6 Depulso 5th-level creature upcast manual TUI cast/save-resume / Guide 13 | Verified | In an isolated 80x24 Academy copy, a synthetic level-5 character with Charisma 17 (+3) cast 3rd-level Depulso using the only available 5th-level slot at a Medium target 30 feet away. The +8 Strength check rolled 18 with Advantage (6 discarded) = 26; the target rolled 5 - 20 = -15. The spell pushed the target 40 feet (5 + 5×3 + 10×2), from 30 to 70 feet. The fixture set enemy movement to 0 to isolate the push. The level-5 slot changed from 1/1 to 0/1; quit/relaunch restored Round 2 at 70 feet with the slot spent. Only the disposable save's character access/slot and encounter modifiers were seeded; the production campaign/save were untouched. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-09 | Phase 6 Digitus Wibbly manual TUI save branches / Guide 13 | Verified | In an isolated 80x24 Academy fixture, the spellbook detail showed a 60-foot ranged spell attack, attack-roll Disadvantage for up to one minute, and a Dexterity save at the start of each target turn. The level-1 character was created in the UI; one known spell was replaced with Digitus only in the disposable save. With seed 42, the hit was followed by a save of 6 against DC 13; Digitus remained at 9 rounds in Round 2 and the opponent attacked with Disadvantage. Quit/relaunch restored the condition, duration, and slot at 1/2. From the precombat save with seed 5, the target saved 15 against DC 13; the effect ended before its attack, which used a normal d20 (8 + 2 = 10 vs. AC 12). Round 2 had no condition and the level-1 slot at 1/2. The test seeded only the disposable spell choice/RNG seed and encounter AC/save/movement; production campaign/save were untouched. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-10 | Phase 6 Veela Charm duel action / Guide 07, 13 | Verified | The readable W&W Markdown at PDF page 54 defines the Innate Feat; both W&W packs now provide a typed action for an authored visible, attracted Humanoid within 30 feet. The target makes a Wisdom save against 8 + proficiency bonus + Charisma modifier (the source does not print a separate DC); hostile targets roll with Advantage. Failure applies a 600-round Charmed condition that skips hostile responses until positive player damage removes it. The single use recovers on a long rest. Replay rejects a forged DC; eligibility, success/failure, hostility modes, damage removal, and recovery are tested. Opponent and condition flags default for older data; save schema 11 is unchanged. Academy `.131` to `.132` requires fingerprints `95d00eadcc6c5d18040d6bb92dee8a17b9cc137223637551819449d14d57a8a9` / `a7918be3bdb1d2245250d4b258822a7cb3df3907da73889cd2457ea07df7c339`; standalone `.125` to `.126` compatibility is tested. Current versions are Academy `.124`, embedded W&W `.132`, and standalone W&W `.126`; doctor fingerprints are `6e6a6ff9b643bf841f0a6f7f0258bc37fec5e782d96647d129a78e4ffb7eb6d1` / `47f73028ae6700fdef1cbebf060bc371fbb1ec88d3288b1e9a90e70a3532cab7`. All 849 tests pass with formatting, locked check, strict Clippy, strict Academy/W&W and D&D 2014/2024 validation, and doctor. Manual TUI review remains open because Academy has no eligible Humanoid encounter. Social follow-up and a non-duel one-hour clock remain unsupported. | Continue Phase 6 / Guide 13 toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-10 | Phase 6 Fighter Extra Attack / Guide 13 | Verified | Both D&D 2014/2024 SRD packs grant Fighter Extra Attack at levels 5/11/20 through typed atomic features; each pack is now 0.1.3. Exact-fingerprint migrations from 0.1.0, 0.1.1, and 0.1.2 require unchanged campaign files; schema 11 stays current. In disposable 80x24 fixtures, Fighters 5/11/20 resolved 2/3/4 strikes and one opponent response per action; the level-5 save resumed at Round 2 with HP 49/49 and migrated to 0.1.3, while the level-11 header showed `PLAYER // FIGHTER` and HP 99/103. Both SRD profiles derive Fighter HP from d10 progression and Constitution: at CON 16, max HP is 13/49/103/184 for levels 1/5/11/20. W&W was not changed. All 853 workspace tests (163 content, 348 core, 2 character math, 5 creation flow, 335 TUI), formatting, locked check, strict Clippy, strict Academy/W&W/D&D 2014/D&D 2024 validation, and Academy doctor pass. SRD fingerprints: 2014 `992498e690cc2d55c0e4e6d47f796af8be134ad34d60a9e1eb14f8c4bb042bcb`; 2024 `2daba6e9e022bda99a19dfe15eef61820067dc89c1b6b5d9fd2537e1d40c22a0`. Doctor fingerprints: `6e6a6ff9b643bf841f0a6f7f0258bc37fec5e782d96647d129a78e4ffb7eb6d1` / `47f73028ae6700fdef1cbebf060bc371fbb1ec88d3288b1e9a90e70a3532cab7`. Disposable fixture contents and saves were not used as production data. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-10 | Phase 6 Ferula manual duel success/save-resume / Guide 13 | Partial | In an isolated 80x24 Academy fixture, Ferula bandaged a downed 0/1 living Rain Wraith at five feet. Medicine rolled 18 with Advantage (6 discarded) against DC 10 and restored 1 HP. Quit/relaunch restored Round 3, HP 1/8, the 1st-level slot at 1/2, and Ferula Bandaging at 98 rounds. The production campaign/save were untouched. Manual failure, above-half rejection, and outside-duel TUI checks remain open; automated core/TUI coverage exercises the success/failure, threshold, and outside-duel branches. The page-indexed W&W Markdown edition is usable for rule lookup; its extraction notes identify the garbled cover/contents pages and retain the PDF for layout-sensitive tables. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-10 | Phase 6 Cantis verbal casting restriction / Guide 13 | Verified (automated; manual TUI open) | W&W PDF page 66: both W&W catalogs define the 60-foot ranged spell attack and one-round singing condition. A typed `VerbalSpellSave` tag makes encounter-authored verbal spells trigger an Intelligence save against the captured condition DC; failure records the attempt with no effects, success proceeds, and nonverbal spells bypass the check. The result is retained through pending reactions/save-resume, replay rejects forged results, and serde defaults keep schema 11 readable. Academy `.132` to `.133` requires exact prior fingerprints `6e6a6ff9b643bf841f0a6f7f0258bc37fec5e782d96647d129a78e4ffb7eb6d1` / `47f73028ae6700fdef1cbebf060bc371fbb1ec88d3288b1e9a90e70a3532cab7`; standalone `.126` to `.127` patch compatibility is tested. All 860 tests (163 content, 352 core, 2 character math, 5 creation flow, 338 TUI), formatting, locked check, strict Clippy, strict Academy/W&W/D&D 2014/D&D 2024 validation, doctor, and diff check pass. Doctor fingerprints are ruleset `02cbe7a0e5de111e6e9526d05089af6fca00103f999717971adb8428bd571756` / campaign `583664b77d0b3f8029087ee8a0a9c2ada9075fca73a421a0f5f1963d2ab1c413`. Player-driven nonverbal spell choice and multi-opponent casting remain unsupported; manual TUI cast/save-resume review is open. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-10 | Phase 6 Slugulus Eructo verbal-spell interruption / Guide 13 | Verified (automated; manual TUI open) | W&W PDF page 87: both W&W catalogs now attach a typed Constitution verbal-save tag to Slug-vomiting. The existing 60-foot spell attack, 3d8 psychic damage, per-slot +1d8, one-level exhaustion gain capped at five, and one-round condition remain. Before the target's next turn ends, a verbal opponent spell requires a Constitution save against the captured spell DC; failure wastes the spell with no effects and nonverbal spells bypass the check. Core reuses the Cantis save/replay path. Save schema 11 is unchanged. Academy `.133` to `.134` requires exact prior fingerprints `02cbe7a0e5de111e6e9526d05089af6fca00103f999717971adb8428bd571756` / `583664b77d0b3f8029087ee8a0a9c2ada9075fca73a421a0f5f1963d2ab1c413`; standalone `.127` to `.128` compatibility is covered. All 863 tests (163 content, 353 core, 2 character math, 5 creation flow, 340 TUI), formatting, locked check, strict Clippy, strict Academy/W&W/D&D 2014/D&D 2024 validation, doctor, and diff check pass. Current doctor fingerprints `b626a188e256c75f130bd909bb06dca53627a8c24ae5eb152d3ed740ab598514` / `ac9b75210ca628249465b63ed7d83fe87545666409f6f2cdfad36b909e43a682`. Manual cast/save-resume review remains open. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-10 | Phase 6 Mimblewimble verbal-spell interruption / Guide 13 | Verified (automated; manual TUI open) | W&W PDF page 80: both W&W catalogs define the 1st-level, 90-foot Jinx and a one-round condition with a typed Dexterity verbal-save tag. Before the target's next turn ends, a failed save wastes its attempted verbal spell; nonverbal spells bypass the check. Core reuses the replay-checked spell interruption path. No persistent field changed; save schema 11 remains current. Academy `.134` to `.135` requires exact prior fingerprints `b626a188e256c75f130bd909bb06dca53627a8c24ae5eb152d3ed740ab598514` / `ac9b75210ca628249465b63ed7d83fe87545666409f6f2cdfad36b909e43a682`; standalone `.128` to `.129` patch compatibility is covered. All 867 workspace tests, formatting, locked check, strict Clippy, strict pack validation, Academy doctor, and diff check pass. Current doctor fingerprints `77128f381d7ebf95473c0e45e509bc3963ee9501946104845f36bc3150eb64d5` / `dc1defa7e0bff2feabca2c1b73ffb91a96b76ca2a532cda2dc118343ca125818`. Manual 80x24 cast/save-resume review remains open. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope. |

| 2026-12-11 | Phase 6 typed damage immunity / Guide 13 | Verified (automated; manual TUI open) | Encounter-authored opponents and player feature passives can grant typed immunity. It prevents damage in supported spell, movement-trigger, weapon, unarmed, and typed enemy basic-attack paths; it overrides resistance and magical-resistance vulnerability. Damage events serialize an immunity marker and replay recomputes it. Duplicate encounter types fail validation. Serde defaults preserve schema-11 saves, and no content version changed. All 875 tests (165 content, 359 core, 2 character math, 5 creation flow, 344 TUI), formatting, locked check, strict Clippy, strict Academy/W&W/D&D 2014/D&D 2024 validation, and doctor pass. Current doctor fingerprints bb3cca7580764bad3153ba5975ad69f0a3362cfbdec8693bde1d00ca8e8f9427 / 49e46a0606eccb5c53d1c5bc0a5d6caa917f405ced245fc86006c4b1c6631f51. Manual 80x24 immunity and save/resume review remains open. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version 1.23.1; npm/npx remains out of scope. |

| 2026-12-11 | Phase 6 typed damage vulnerability / Guide 13 | Verified (automated; manual TUI open) | Encounter lists, player feature passives, and active-condition metadata can grant typed vulnerability. One matching vulnerability doubles once; one matching resistance halves once after save adjustments, so both together preserve post-save damage. Immunity overrides both. Spell, movement-trigger, weapon, unarmed, and typed enemy basic-attack paths record vulnerability and replay recomputes it; duplicate encounter and condition entries fail validation. Defaulted event/setup fields preserve save schema 11, and no content version changed. All 879 tests pass (167 content, 361 core, 2 character math, 5 creation flow, 344 TUI), along with formatting, locked check, strict Clippy, strict Academy/W&W/D&D 2014/D&D 2024 validation, and doctor. Doctor fingerprints remain bb3cca7580764bad3153ba5975ad69f0a3362cfbdec8693bde1d00ca8e8f9427 / 49e46a0606eccb5c53d1c5bc0a5d6caa917f405ced245fc86006c4b1c6631f51. Manual 80x24 damage and save/resume checks remain open. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope. |

| 2026-12-11 | Phase 6 profile-defined exhaustion and Brackium Emendo / Guide 13 | Verified (automated; manual TUI open) | Player exhaustion is a serde-defaulted character field, so earlier schema-11 saves load at level zero. Separate ruleset profiles implement the 2014/W&W disadvantage, speed, maximum-HP, death, and food/drink rest rules and the 2024 per-level d20 and speed penalties. Supported checks, attacks, saves, movement, hit points, player and opponent death, and rest recovery use profile effects. Brackium Emendo adds one exhaustion level to supported healed player or opponent targets while retaining healing and upcasting; replay recomputes the effects and rejects forged snapshots. Tagged provisions are consumed only when required for recovery. Academy .124 to .125 uses exact predecessor fingerprints `8a8b47b9d75171ce6141a54777b26eb4d52fb26d7b264912ee92331618349562` / `0f4d0ada6b49e5d607c6879a19c602999178cc452068fa8247c90b37d862bb4c`; embedded W&W is .137, standalone W&W .131, and D&D 2014/2024 are .1.4. Save schema 11 remains current. All 889 workspace tests pass (168 content, 369 core, 2 character math, 5 creation flow, 345 TUI), along with formatting, locked check, strict Clippy, strict Academy/W&W/D&D 2014/D&D 2024 validation, and Academy doctor. Doctor fingerprints are `621df74abf2c5e455b179b2ce9e450eb01c8d7e994f08de71a9117564e9be118` / `1eee975ea6847fb4ae932a2affda18f4752adc7b4223997fa8167b273798224d`. The manual 80x24 exhaustion, Brackium, level-six death, and rest save/resume review remains open. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope. |

| 2026-12-11 | Phase 5.3 full W&W character creation and save/resume / Guide 07 | Verified manually at 80x24 | A fresh isolated Academy 0.1.125 / embedded W&W 1.4-storyforge.137 copy completed a Willpower character from House through Review. Wand and all required choices preceded four cantrips and three known spells. After quit and relaunch, the configured sheet showed the saved identity and equipment; the spellbook retained all seven spells under the spells-known policy. Schema 11 and content versions stayed current, and the production campaign/save were untouched. The 889-test suite, formatting, locked check, strict Clippy, strict pack validation, and Academy doctor pass. Other Innate Feats, class/School effects, full spell text, and higher-level spell options remain open. | Continue Phase 5.3 and Phase 6 sequentially toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-11 | Phase 6 Immobulus shared HP budget / Guide 13 | Verified (automated; manual TUI open) | W&W readable Markdown pages 76–77 define Immobulus as one shared HP pool: roll 7d10, check creatures nearest-first against the remaining pool, then deduct each creature’s current HP before checking the next. The typed area event records the roll, target order, HP snapshots, remaining budget, and nested paralysis applications; replay rejects a forged pool. A deterministic 1-point pool test confirms HP is deducted even when it does not fit, and leaves the remaining pool negative. Upcasting adds 2d10 per slot above 2nd and one round per two slot levels above 2nd. The supported duel treats the caster as area origin and includes only the sole opponent on a one-dimensional 15-foot line; extra creatures, objects, and cube geometry remain unsupported. Academy .125 to .126 / embedded W&W .137 to .138 and standalone W&W .131 to .132; exact prior Academy fingerprints are 621df74abf2c5e455b179b2ce9e450eb01c8d7e994f08de71a9117564e9be118 / 1eee975ea6847fb4ae932a2affda18f4752adc7b4223997fa8167b273798224d. Schema 11 stays current. All 894 tests pass (168 content, 372 core, 2 character math, 5 creation flow, 347 TUI), with formatting, locked check, strict Clippy, strict Academy/W&W/D&D 2014/D&D 2024 validation, and Academy doctor. Current doctor fingerprints are af00eb8cb3f189b6871594ed8a010144fa8fe65a99b65ce6a9c27d40f24f2b52 / 712e22c1a8c8fc9361a2914b4f1744901dc6c090f130935d87887cf4228606d5. Manual 80x24 cast/save-resume review remains open. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-12-11 | Phase 6 Melofors Deafened condition tag / Guide 13 | Verified (automated; manual TUI open) | W&W PDF p. 80 defines Melofors as blinding and deafening one creature on a failed Wisdom save; a later Wisdom save at each turn end ends both effects. `ConditionTag::Deafened` now accompanies `Blinded` on the typed Melofors condition in both W&W packs. Hearing-dependent checks and higher-slot additional targets remain outside the duel model. Academy `.126` to `.127` requires predecessor fingerprints `af00eb8cb3f189b6871594ed8a010144fa8fe65a99b65ce6a9c27d40f24f2b52` / `712e22c1a8c8fc9361a2914b4f1744901dc6c090f130935d87887cf4228606d5`; embedded W&W `.138` to `.139` and standalone `.132` to `.133` patch compatibility are covered; schema 11 is unchanged. Doctor reports ruleset `58482c8330a983749f4772de7f60739f959bd4c1f8e4d947409c76269017ba76` and campaign `b5bb9dc51cc5d35f4c2efc497045c6c3ee5e67cdd0d2919ae31f4390e9ec298a`. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-11 | Phase 6 Ne Ustio school bonus spell access / Guide 13 | Verified (automated; manual TUI open) | W&W PDF page 81 confirms Ne Ustio as a 5th-level Charm. Both catalogs keep its typed fire immunity, slot-6–9 duration doubling, slot-8–9 dragon-fire immunity, and Charm school bonus grant; it is excluded from generic Casting Style spell lists. The duel still requires concentration at slot 8+ and has no Fiendfyre/dragon-fire sources. Academy `.140` to `.141` migrates only from exact fingerprints `4622518e2be46262be4ddf6bc96fde0f8f1b9815f18b1912a06d58070f0d5764` / `59f7d24dca43c4454d210a245425b25278bae2c83c5326ddfba62e71ffe17b4f`; standalone W&W `.134` to `.135` is covered. All 898 tests pass (170 content, 372 core, 2 character math, 5 creation flow, 349 TUI); formatting, locked check, strict Clippy, strict Academy/W&W/D&D 2014/D&D 2024 validation, and doctor pass. Current doctor fingerprints: `65da299d465f084788da90845a7c74bb20329195d63e34bcf8c9cfe5fc3960ac` / `29ff490f5136b69c7a780f420c5f26f70ef8bf5428f85db3d098d9d2b797e92a`. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-15 | Phase 6 classic exhaustion thresholds and HP display / Guide 13 | Verified (automated and manual 80x24) | The D&D 2014 exhaustion profile block matches the standalone and embedded W&W blocks exactly. Core threshold checks cover levels 1–5; speed application is 30→15 feet at level 2 and 30→0 at level 5. A disposable Academy `.131` / W&W `.143` level-4 fixture showed HP 11/61 in the footer and sheet; after relaunch both still showed 11/61. A fresh-turn Academy `.130` / W&W `.142` level-5 fixture showed HP 5/5 and no movement action at 30 feet before and after relaunch. Earlier W&W checks cover level-1 disadvantage and both food/drink rest branches with save/relaunch. The level-4 review found that core capped gameplay HP but the TUI still showed the stored base maximum; `ExhaustionRules::maximum_hit_points_at_level` now feeds all TUI HP displays, with a focused rendering regression. All 912 workspace tests pass (171 content, 381 core, 2 character math, 5 creation flow, 353 TUI), as do formatting, locked check, strict Clippy, strict pack validation, Academy doctor, and `git diff --check`. No content version or save schema changed. Standalone D&D 2014 character creation was not part of these checks. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope. |

| 2026-12-16 | Phase 5.3 Steady Caster concentration feat / Guide 07 | Verified manually at 80x24 for creation/save-resume; automated for concentration roll | W&W PDF page 55 defines Advantage on Constitution saves to maintain concentration when damaged. Both W&W packs offer Steady Caster with a typed concentration-save effect. Core tests cover Advantage, event replay, and cancellation by Disadvantage. In an isolated Academy .133 / W&W .145 run, Mira Wren selected the feat at House creation, completed Review, and entered the Arrival Hall. The configured sheet showed AC 15, HP 11/11, and five features; after quit/relaunch the same identity and stats returned. The saved aggregate contains ww.feature.feat.steady-caster. The live duel concentration roll remains open. Academy .144 to .145 uses exact prior fingerprints 208b68162bde88d313a9d866680f2d0ffadc05949c1dd4cdd596490362ed40ed / 7e9c1bdc390ea610b391c5f012bc722b1e2997d094c6dc0e877309a66e3c8962; standalone W&W .138 to .139 patch compatibility is covered. Schema 11 remains current. All 920 workspace tests and strict verification pass. | Test the live concentration save and save/resume in a disposable duel fixture; continue Phase 5.3 / Phase 6 toward Phase 23 / Guide 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-12-16 | Phase 5.3 Goblin Cunning source-backed feat slice / Guides 07 and 23 | Verified with focused tests and an isolated 80x24 creation/save-resume run | W&W PDF page 53 defines the Goblin Cunning language and magical-save benefits. Both W&W packs offer the feat with typed Gobbledegook proficiency and Advantage on Intelligence/Wisdom saves through the supported spell-effect resolver. The generic configured sheet now derives the language label from its namespaced ID, so it shows Gobbledegook instead of the granting feature title. In an isolated Academy `.134` / embedded W&W `.146` run, Mira Wren selected Goblin Cunning in House Feats, completed Review, and entered the Arrival Hall. After quit/relaunch, the sheet showed Gobbledegook and the saved aggregate retained `ww.feature.feat.goblin-cunning` plus `ww.language.gobbledegook`. Core/content/UI tests cover the save ability filter, both packs, aggregate round-trip, and the language panel. Academy `.145` to `.146` accepts only predecessor fingerprints `3e2c7c6d2d485e90e1cca8470b26d8084fb5f27deceeaa95d844cb667f2dc3e6` / `3c2f2df2383d1bd4eb5f2dd1013bb89038244aa03e38a07035bcdd12a1c07e36`; standalone `.139` to `.140` patch compatibility is covered. Save schema 11 remains current. All 923 workspace tests pass; formatting, locked check, strict Clippy, strict Academy/W&W/D&D 2014/D&D 2024 validation, and both Academy doctors pass. Current fingerprints are `71cc0e3dbbc31fc754c6b04c6a958c3fd9a22224544429a6dd16f83de6dfe4d1` / `5fd57fc12b5117b0bda663619efe1b642237a593f4464027bb5e3cc0a3f73067`. Size and occupied-space movement still need a character-size/space model; do not close the wider feat backlog. | Continue Phase 5.3 / Phase 6 toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx packaging remains excluded. |
| 2026-12-16 | Phase 5.3 Giant's Blood Strength effect / Guide 07 | Verified with focused tests and an isolated 80x24 creation/save-resume run | W&W PDF page 53 grants +1 Strength to a maximum of 20 and describes a size-based carrying benefit plus a once-per-long-rest reaction to resist a magical condition. Both W&W packs offer Giant's Blood through the House feat choice and use the existing typed ability-adjustment effect for Strength +1, capped at 20. A focused content test verifies the option and cap in both packs. In an isolated Academy .135 / embedded W&W .147 run, Borin Stone selected the feat, completed Review, and entered the Arrival Hall. After quit/relaunch, the save retained Strength 16, the Slytherin House and feat provenance, and the Giant's Blood feature ID. Academy .146 to .147 uses exact predecessor fingerprints f7b5c30b7a0abdaf9c00e88decd5cd4427eee499ac86bba9b482bc2344b9ad42 / d065671c152f705b003750561a1980f06f3b2ec7da21c639ca7e76f6a9dfe679; standalone W&W .140 to .141 patch compatibility is covered. Save schema 11 remains current. All 926 workspace tests pass with formatting, locked check, strict Clippy, doc tests, strict Academy/W&W/D&D 2014/D&D 2024 validation, and Academy doctor. Size-based carrying capacity and the magical-condition reaction remain unsupported. | Continue Phase 5.3 / Phase 6 toward Phase 23 / Guide 23 / version 1.23.1; npm/npx remains out of scope. |

| 2026-12-16 | Phase 6 Nebulus area boundary / Guide 13 | Verified manually in an isolated 80x24 fixture with save/resume | The current workspace runtime loaded an isolated Academy .130 / embedded W&W .142 fixture. Ari cast Nebulus at 15 feet while the Rain Wraith stood 60 feet away. The area had a 20-foot radius; the opponent was outside it before the response, then the encounter movement closed the distance to 30 feet and placed it inside. After quit/relaunch, Round 4, separation 30 feet, the 599-round area, and the spent slot were retained. Strict validation reported 9 scenes with zero warnings/errors; doctor passed. No production save, content version, or save schema changed. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version 1.23.1; full map geometry, extra actors, general obscurement rules, live wind, and ritual casting remain open. npm/npx remains out of scope. |
| 2026-12-16 | Phase 6 finite world conditions and clock expiry / Guide 13 | Verified by focused core and TUI tests plus full workspace checks | Finite player conditions with supported world behavior now persist in WorldState, age ten rounds per ClockAdvanced minute, transfer into and out of duels, and display their ruleset title and remaining rounds on the generic sheet. Focused tests cover replay snapshots, RON save/resume, 9-minute/10-minute expiry, one duel round, legacy field defaults, and TUI rendering. Schema 11 and content versions remain unchanged. Full verification passes: 928 workspace tests (175 content, 386 core, 2 character math, 5 creation flow, 360 TUI), formatting, locked check, strict Clippy, doc tests, strict Academy/W&W/D&D 2014/D&D 2024 validation, and Academy doctor. World-menu action dismissal, ritual casting, hazards, willing targets, and broader duel-only effects remain open. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope. |

| 2026-12-16 | Phase 6 world-condition action dismissal / Guide 13 | Verified by focused core replay and TUI flow/render tests plus full workspace checks | The TUI opens a Conditions screen from Story with `x`, lists only active finite player conditions whose supported world behavior is tagged `action_removable`, and dismisses the selected condition with Enter. Core emits `WorldConditionDismissed` with before/after snapshots, validates it again during replay, and rejects unsupported IDs or active-duel attempts. The noncombat action leaves the minute-granularity world clock and RNG unchanged. No save field, schema 11, or content version changed. All 931 workspace tests pass (175 content, 387 core, 2 character math, 5 creation flow, 362 TUI); formatting, locked check, strict Clippy, doc tests, strict Academy/W&W/D&D 2014/D&D 2024 validation, Academy doctor, and diff check pass. Doctor fingerprints remain `f7b5c30b7a0abdaf9c00e88decd5cd4427eee499ac86bba9b482bc2344b9ad42` / `d065671c152f705b003750561a1980f06f3b2ec7da21c639ca7e76f6a9dfe679`. A live 80x24 menu playtest remains open. Ritual metadata/casting, hazards, willing targets, broader spell support, and the remaining Guide 13 checks stay open; npm/npx remains out of scope. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope. |

| 2026-12-17 | Phase 6 ritual preview and world-condition menu manual review / Guides 13 and 23 | Verified manually at 80x24 with current content and save/resume | A disposable Academy .137 / embedded W&W .149 fixture used a synthetic level-3 Intellect save migrated from .136 / .148. The ritual preview appeared before confirmation and showed the extra minute, no slot, and base level. Two Novum Spirare casts advanced the world clock from minute 0 to 2, preserved 1st-level slots at 4/4 and 2nd-level slots at 2/2, and left the 14,400-round breathing ward. Save/resume restored the spellbook and condition. Pressing x opened Conditions; Enter dismissed Bubble-Head Charm, did not advance the clock, and the absence persisted after another resume. The preview was moved above the long description; no content version or schema 11 change. Current verification passed all 941 tests (175 content, 392 core, 2 character math, 5 creation flow, 367 TUI), formatting, locked check, strict Clippy, strict Academy/W&W/D&D validation, and doctor. Current doctor fingerprints are 87c850099bd1556952f31ba0054c7e24266e34da048551a94e5a4c0e89180df / 27dca8986b5a0aebf29976df9e43a626d860d97b8aa4fc5982ed02e29d4f895a. Fixture stayed under 	arget; production saves were untouched. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version 1.23.1; npm/npx remains out of scope. |

| 2026-12-17 | Phase 6 Exhilaro ritual ward / Guides 13 and 23 | Verified by focused tests, full workspace checks, and manual 80x24 TUI save/resume | W&W PDF page 72 defines Exhilaro's frightened-save advantage and concentration-based laughter/incapacitation clause. Both W&W catalogs mark Exhilaro as a 1st-level Charm ritual and describe the supported 10-minute typed fear-save ward; the secondary clause remains unmodeled. Core permits typed save-advantage conditions to persist in world time. Academy `.149` to `.150` accepts only prior ruleset/campaign fingerprints `b87c850099bd1556952f31ba0054c7e24266e34da048551a94e5a4c0e89180df` / `27dca8986b5a0aebf29976df9e43a626d860d97b8aa4fc5982ed02e29d4f895a`; standalone W&W `.143` to `.144` patch compatibility is tested. Schema 11 remains current. All 943 workspace tests pass (175 content, 393 core, 2 character math, 5 creation flow, 368 TUI), as do formatting, locked check, strict Clippy, strict Academy and standalone W&W validation, and Academy doctor. Current fingerprints: ruleset `39db422caa056fdeadd15431212c18dd9a089d51f5fa3edf35e3c45e3c5555e8`; campaign `8a82ecec3d60b53d21d9877997929fc7375f7f57f1823cb6bb1fec3a0abb062b`. A disposable `.149` save migrated to `.150`; casting Exhilaro advanced the clock from minute 2 to 3, kept 1st-level slots at 4/4, and saved a 100-round condition that reappeared on the configured sheet after relaunch. Fixture stayed under `target`; production saves were untouched. The other 25 source-tagged rituals, willing allies, environmental hazards, and Exhilaro's laughter/incapacitation effect remain open. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-17 | Phase 5.3 current-content full character creation and save/resume / Guides 07 and 23 | Manually verified at 80x24 in a disposable fixture | Fresh Academy 0.1.138 / embedded W&W 1.4-storyforge.150 creation completed House, Casting Style, School, Background, Wand, equipment, familiar, Blood, feat, skills, identity, abilities, six cantrips, and six level-one spells. Wand preceded the spell block and Review followed it. Confirmation entered the Arrival Hall; after quit/relaunch the same character resumed there. The p Spellbook listed all twelve choices and showed the spells-known policy. The save retained the identity, source selections, all twelve spell IDs, equipment, and two level-one slots. The configured c sheet displayed identity, House, Casting Style, equipment, and features. Save schema 11 remains current. The isolated fixture stayed under target; production content and saves were untouched. This confirms creation and serialization, not the runtime behavior of every selected spell. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version 1.23.1; npm/npx remains out of scope. |
| 2026-12-17 | Phase 6 Carpe Retractum source-backed duel effect / Guide 13 | Verified by focused core/content/TUI tests and full workspace checks | W&W PDF page 66 defines a visible target within 60 feet, a Strength save, both actors moving 10 feet closer on failure (or one actor moving 20 feet when the other cannot), and a 20-foot caster pull on success. Both W&W packs now use typed Strength-save branches and `PullTogether`; slot casts add 5 feet to range and pull distance per level above the cantrip, while the ordinary cantrip remains available without a slot. The spellbook offers slot casts for this source-defined cantrip upcast, and replay checks the recorded distance. Movement restrictions are respected. The one-opponent duel cannot retain the one-round light tether or target non-creature objects. Academy campaign `0.1.138` / embedded W&W `1.4-storyforge.150` upgrades to campaign `0.1.139` / embedded W&W `1.4-storyforge.151` only with exact prior fingerprints `39db422caa056fdeadd15431212c18dd9a089d51f5fa3edf35e3c45e3c5555e8` / `8a82ecec3d60b53d21d9877997929fc7375f7f57f1823cb6bb1fec3a0abb062b`; standalone W&W `1.4-storyforge.144` to `1.4-storyforge.145` accepts adjacent patch saves. Save schema 11 is unchanged. All 950 workspace tests pass (176 content, 397 core, 2 character math, 5 creation flow, 370 TUI); formatting, locked check, strict Clippy, strict Academy/W&W/D&D 2014/D&D 2024 validation, Academy doctor, and `git diff --check` pass. Current doctor fingerprints are ruleset `069a1ed6b8a061dd91b53b6704ebd0575bc13c9aab6b205963d35e67aee4bcf8` / campaign `876b465fedcd6fed734218031251a57099d23861fcdb72bf0ffcce83efb89e65`. Automated TUI coverage verifies slot selection and pull logging; a live Carpe spellbook/duel playtest remains open. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-17 | Phase 5.3 Casting Style spell-grant enforcement at level-up / Guides 07 and 23 | Verified by focused core regression and full workspace checks | `ClassMagicProfile.spell_grants` already constrains both the level-up spell picker and core command handling. Added `root_level_up_rejects_spells_not_granted_to_the_class`, covering a forged new spell and an ungranted replacement. Both are rejected without changing the character or RNG. No game behavior, pack content, content version, or save schema changed. All 951 workspace tests pass (176 content, 398 core, 2 character math, 5 creation flow, 370 TUI); formatting, locked check, strict Clippy, strict Academy, embedded and standalone W&W, D&D 2014/2024 validation, and Academy doctor pass. Doctor fingerprints remain ruleset `069a1ed6b8a061dd91b53b6704ebd0575bc13c9aab6b205963d35e67aee4bcf8` / campaign `876b465fedcd6fed734218031251a57099d23861fcdb72bf0ffcce83efb89e65`. Manual level-up TUI review remains open; full spell text and higher-level spell coverage remain open. | Continue Phase 5.3 / Phase 6 toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-17 | Phase 5.3 Natural Remedies recipe acquisition / Guides 07 and 23 | Verified by core event replay, content assertion, exact save migration test, and full workspace checks | W&W PDF page 22 grants the Star Grass Salve recipe with Natural Remedies. Both W&W catalogs now declare `LearnRecipe("ww.recipe.star-grass-salve")`; core appends the existing `RecipeLearned` event when the feature is installed at creation or gained at level-up. Replayed state retains the recipe ID, with no save-schema change. Academy `.151` migration also backfills the recipe ID and event for existing characters with the feature active. Academy `.139` / embedded W&W `.151` to `.140` / `.152` accepts only prior ruleset/campaign fingerprints `069a1ed6b8a061dd91b53b6704ebd0575bc13c9aab6b205963d35e67aee4bcf8` / `876b465fedcd6fed734218031251a57099d23861fcdb72bf0ffcce83efb89e65`; standalone W&W `.145` to `.146` patch compatibility is tested. Current doctor fingerprints are `413fb7b7c88852a0e62fe3ee703487ccfcc12f01a8fb413651743183bcdd93c0` / `0838e8730823c50c1d84dc9fa4d72d7b6edbd80132ac750baaa4a1f6554e661e`. All 955 tests pass (176 content, 400 core, 2 character math, 5 creation flow, 372 TUI), plus formatting, locked check, strict Clippy, strict Academy and embedded/standalone W&W, D&D 2014/2024 validation, and Academy doctor. The book's Appendix A says potion brewing uses a lab, kit, known recipe, and ingredients without a roll, but gives no Star Grass ingredient list. Recipe execution remains open because the current root craft command requires a check; no ingredient or DC was invented. No UI changed, so this slice has no manual TUI result. | Continue Phase 5.3 / Phase 6 toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope. |
| 2026-12-17 | Phase 6 deterministic crafting / Guides 13 and 23 | Verified by core execution/replay, content validation, TUI preview regression, full workspace checks, and strict pack validation | RecipeDefinition.check = None now represents deterministic crafting. The root command enforces recipe knowledge, a character, authored location/tool requirements, and ingredients; it selects the standard result, emits CraftCompleted with no check result, advances only authored recipe time, and leaves RNG unchanged. Forged flawed/exceptional outcomes are rejected. The preview states that no roll is made; check-based recipes retain their existing check/result tiers. No persistent field, save schema, content pack, or content version changed. W&W Appendix A (PDF page 89) provides the no-roll lab/kit/known-recipe/ingredient requirements and says recipes without time restrictions brew instantly. Its proficiency and ingredient-quality matrix remains open because ingredient grades are not modeled. Star Grass Salve ingredients are not listed; page 91's star-grass formula is for Wound-Cleaning Potion, so the salve formula remains open. All 958 workspace tests pass (176 content, 402 core, 2 character math, 5 creation flow, 373 TUI), along with formatting, locked workspace check, strict Clippy, strict Academy, embedded/standalone W&W, D&D 2014/2024 validation, Academy doctor, and git diff --check. Current doctor fingerprints are ruleset 413fb7b7c88852a0e62fe3ee703487ccfcc12f01a8fb413651743183bcdd93c0 / campaign 0838e8730823c50c1d84dc9fa4d72d7b6edbd80132ac750baaa4a1f6554e661e. A TestBackend regression verifies the no-roll preview copy; a live TUI run awaits a source-backed W&W recipe. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23 / version 1.23.1; npm/npx remains out of scope. |

| 2026-12-18 | Phase 5.3 Potioneer source grants / Guides 07, 13, and 23 | Verified by cross-pack content, exact migration, and TestBackend sheet tests, 961 workspace tests, strict pack validation, and doctor | W&W PDF page 34 defines the Potioneer background grants. Both W&W packs grant Herbology, Potion-making, Potioneer's-kit Tool proficiency, the kit, and Muggle notebook, and rename the feature to Regular Customer. Academy .152 to .153 migration requires exact predecessor fingerprints 413fb7b7c88852a0e62fe3ee703487ccfcc12f01a8fb413651743183bcdd93c0 / 0838e8730823c50c1d84dc9fa4d72d7b6edbd80132ac750baaa4a1f6554e661e and backfills the kit/proficiency only for selected Potioneer backgrounds. Standalone W&W .146 to .147 patch compatibility passes; save schema 11 is unchanged. Current doctor fingerprints are 308d9457a93f36fb7ef7b1f42b92d0fa66b306e2416b8162692d6b1804b0076f / ccd527d953bcdcdf0b79351e18c6b319a34c1ca0f795a74dede06401b4485e96. The source's shop/recipe-choice benefits, ingredient grades, and potion-quality table remain open. See Guide 07, Guide 13, and Guide 23. | Continue Phase 5.3 / Phase 6 toward Phase 23 / Guide 23 / version 1.23.1; npm/npx remains out of scope. |


## Parseltongue scene interaction — 2026-12-19

W&W PDF page 54 describes spoken communication with snakes and snake-like
beasts. The Academy arrival scene now offers a conversation gated by the
character's typed language proficiency. Core rejects unavailable choices and
content validation rejects languages no option or feature grants. A fresh
80x24 playthrough selected Parseltongue, answered the snake, took the service
stair, and resumed with the scene and flag saved. Academy 0.1.144 / embedded W&W
1.4-storyforge.156 accepts the exact .155 predecessor fingerprints. Save schema
11 remains current. Other encounters require authored scenes.

All 979 workspace tests, formatting, locked check, strict Clippy, strict
Academy/W&W/D&D 2014/D&D 2024 validation, and Academy doctor pass. Doctor
fingerprints are ruleset 56107d2378ff89e5c9bcc7210df47320153f1166cf514bc10cfd1285dc7543a3
and campaign dea73f7f311748283adf6695d840f23fd531900d09127757b2c3dda421a87820.


## Metamorph Magic — 2026-12-19

The W&W page 54 feat is selectable in both packs. A typed effect authorizes
appearance changes and aquatic adaptation. Core spends a duel action,
applies water movement costs, and revalidates the event batch on replay.
The Academy adds a flooded practice lane after the existing route choices.

The isolated 80x24 playthrough changed appearance, toggled adaptation in
combat, moved 25 feet, and resumed with the saved transformation and
distance. Core, content, TUI, and migration tests pass. All 984 workspace
tests, formatting, locked check, strict Clippy, strict pack validations,
and Academy doctor pass. Academy .156 to .157 checks the exact prior
fingerprints. Save schema 11 remains current.

Doctor fingerprints are ruleset
98634fd1d36bb1b2c82e1c30a5880945fdff553315fcae0d2381991d2032cfc9 and campaign
296bfb3f5e656678c1dbbd77027d593b61aa30c70196115663811163584d7256.
Goblin Cunning's size and occupied-space movement and Giant's Blood's
carrying benefit remain open.


## Innate feat size and carrying — 2026-12-19

W&W PDF page 53 defines Small size for Goblin Cunning and Medium size with
one larger carrying category for Giant's Blood. Both W&W packs grant typed
effects. Core derives size and fifth-edition carrying limits, rejects
conflicting sizes, and uses active size for grapple eligibility. The
[2014 Basic Rules](https://www.dndbeyond.com/sources/dnd/basic-rules-2014/using-ability-scores)
provide the carrying calculation.

An isolated 80x24 Giant's Blood creation showed Strength 16, Medium size,
480 lb carrying, and 960 lb push/drag/lift after resume. Inventory weight
enforcement and occupied-space movement remain open. Academy .157 to .158
checks exact prior fingerprints. Save schema 11 remains current.

All 989 workspace tests, formatting, locked check, strict Clippy, strict
pack validations, and Academy doctor pass. Doctor fingerprints are ruleset
`718d3aee2a6583c1c173f33174d8dc8342febec7853f2db91be5304d3a3d40f5` and
campaign `0fe4fb985c1fab4307b6b090334a9f031c1d26cc51403d353cf672a1b3798321`.

## Guide 14 timed quests — 2026-12-19

The isolated fixture validates a region and absolute deadline. Core tests
cover completion before expiry, failure at the exact minute, missing clocks,
legacy event replay, and resumed waiting. The TUI displays time risks and the
journal's last update. An 80x24 run waited one hour and resumed the failed
quest. All 996 workspace tests and the verification suite pass. The bundled
campaign remains unchanged. Class attendance, points, puzzles, exams, and
bundled quest migration remain open.

## Guide 14 school sessions — 2026-12-19

The school catalog validates time windows, intentional overlaps, locations,
scenes, and typed effects. Core checks attendance, grace, skip, excuse, and
missed transitions. Replayed attendance validates its scene and clock events.

The 80x24 fixture attended Charms, previewed a 30-minute wait, skipped Field
study, and resumed with both results. All 1,003 workspace tests, formatting,
locked check, strict Clippy, strict pack validation, and Academy doctor pass.
Training, cohort points, puzzles, exams, and bundled school content remain open.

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
Puzzles, exams, and bundled school content remain open.


## Lumos and Nox — 2026-12-19

The W&W source describes a persistent narrow cone with 15 feet of bright
light and 15 feet of dim extension. Nox ends it as a bonus action. Both
catalogs use the same typed condition. Tests cover persistence, bonus-action
replay, invalid light profiles, unknown scene conditions, and Academy save
migration. The 80x24 playthrough cast the spell, read the gate inscription,
resumed, and dismissed the light.

The dimensions are visible on the sheet. Directed visibility and opaque
coverings remain open.

All 1,015 workspace tests, formatting, locked checks, strict Clippy, strict
Academy and standalone ruleset validations, and Academy doctor pass.


## Laboratory permission — 2026-12-19

The W&W brewing source allows a laboratory to require permission. The optional
recipe field connects that permission to a story flag. Tests cover invalid
permission definitions, blocked previews and commands, authorized replay, and
rejection of forged replay. The isolated 80x24 run obtained permission,
bought supplies, brewed, and resumed. The fixture uses an Academy tonic.

All 1,017 workspace tests, formatting, locked checks, strict Clippy, strict
pack validations, and Academy doctor pass.

## Potion analysis — 2026-12-19

The source describes a Potion-Making check after casting Specialis Revelio.
An optional recipe profile supplies the unspecified difficulty. Tests cover
access, slot expenditure, both outcomes, and forged or incomplete replay.
An isolated 80x24 run failed at DC 12. A second run used DC 1, learned the
recipe, and resumed with the spell slot spent. The bundled recipes remain
unchanged.

All 1,021 workspace tests, formatting, locked checks, strict Clippy, strict
pack validations, and Academy doctor pass.

## Magic consumable identification — 2026-12-19

The source describes identifying carried magic items with Specialis Revelio.
An optional ruleset profile reveals authored details for unique consumables.
Validation checks item and spell references. Core verifies the spell cast and
applies identification and slot expenditure together during replay.
The isolated 80x24 run rejected an unavailable slot, identified the tonic,
and resumed with its details and the slot spent. Area scanning and dynamic
spell provenance remain open. Existing saves default to no identified items.
## Wizard Arcane Recovery — 2026-12-19

The 2024 profile recovers selected slots during a short rest once per long
rest. The 2014 profile uses its daily allowance, which resets at the world
day boundary. Both profiles validate the recovery budget and preserve spent
resources when migrating the preceding catalog fingerprint.

The isolated 80×24 2014 run created a Wizard, cast Magic Missile twice,
recovered one first-level slot, and saved the recovery event. The 2024 run
also resumed with the recovered slot and spent allowance. Exact fingerprint
migrations are covered by automated tests. An unrelated older 2014 save was
correctly rejected because its fingerprint did not match the migration.

All 1,056 workspace tests, formatting, locked checks, strict Clippy, strict
pack validations, and Academy doctor pass.

## Lantern Council social systems — 2026-12-20

Guide 15 now has a public two-NPC, two-faction fixture. Relationship actions
record individual memories. Faction actions update a reputation ledger and
leadership. Quest conditions respond to memories, membership, reputation, and
leadership. Companions retain their resources in reserve and use direct,
suggested, or autonomous control in the existing duel. Authored approval and
departure conditions determine when a companion leaves.

Investigations retain each source's knowledge and confidence in the journal.
The content validator checks social references and companion capabilities.
New save fields default empty for existing saves. Focused tests cover capacity,
replay validation, rejected commands, confidence, quest progress, and resume.

The isolated 80×24 Lantern Council run recruited Iona, confirmed a suggested
action, used direct and autonomous control, saved and resumed during the duel,
completed the personal quest, and reached the departure scene. The journal
retained both sources' accounts. Faction leadership was also changed in play.
The [fixture guide](../campaigns/social-demo/README.md) contains the steps.

All 1,076 workspace tests, formatting, locked checks, strict Clippy, strict
campaign and ruleset validation, and Academy and social doctor checks pass.
Resource-aware companion tactics and additional conversation windows remain open.

## Dialogue and conversation windows — 2026-12-20

Dialogue can require a memory count, emotional context, discussion, or an
authored attitude band. The same evaluation governs choices, recruitment,
departure, and investigations. Companion offers are recorded at hubs, safe
short rests, major scenes, and personal quest updates. Offers and started
conversations survive saves. Rest offers expire when the clock advances.
Arc-transition offers and resource-aware tactics remain open.

An isolated 80×24 run opened and resumed the Lantern Council fixture after
starting all four conversation types. The menu showed generic offers and
suppressed started conversations after resume. See the fixture README for
manual steps. All 1,080 workspace tests, formatting, locked checks, strict
Clippy, strict validations, and both doctor checks pass.

## Tactical cover, reactions, and ward objectives — 2026-12-20

The public tactical fixture supports fixed cover, movement, visible ward
hazards, and a switch that completes a required objective. Reaction prompts
carry a saved identifier and validate the chosen trigger. Hazard saves consume
one-use penalties and preserve concentration checks through the existing damage
rules. The prior courtyard fingerprint migrates to the ward release.

An isolated 80×24 run moved into cover, resumed the earlier courtyard save,
observed a ward activation, and ended the encounter by using the switch.
Another run confirmed repeated hazard damage can defeat the player. The
[fixture guide](../campaigns/tactical-demo/README.md) records the play steps.
All 1,089 workspace tests, formatting, locked checks, strict Clippy, strict
campaign and ruleset validation, and Academy, social, and tactical doctor
checks pass. Prepared counters, surrender, boss phases, and multi-actor combat
remain open.


## Tactical scoring, surrender, counters, and boss phases — 2026-12-20

The tactical fixture scores legal attacks and spells from a limited view of
the battlefield. The combat log records the selected action. Damage can lower
morale and open a surrender offer with terms, acceptance, and refusal.
A prepared counter spends an action and can interrupt a matching spell with
a ruleset ability check. A failed check resolves the original spell. Boss
phases enter in order and can change attack bonuses and cover.

Isolated 80x24 runs resumed an open surrender offer, requested terms, and
accepted. The sentinel entered Sheltered at 12/20 hit points and resumed with
partial cover. The counter drill resumed at the reaction prompt; its failed
check allowed Fire Bolt to resolve. Focused tests cover successful counters,
replay, invalid definitions, and one-time phase transitions.

All 1,098 workspace tests, formatting, locked checks, strict Clippy, strict
Academy, Wands & Wizards, social and tactical validation, and the corresponding
doctor checks pass. Multi-actor play, additional objective kinds, and richer
boss effects remain open.

## Companion movement and resources — 2026-12-20

The [Lantern Council](../campaigns/social-demo/README.md) records independent
companion movement and action use. Aid spends an authored slot, and Protect
Player can conserve the last slot. Long rest restores active companion slots.
Focused tests cover legality, replay, resource restoration, save round trips,
and migration of the previous social release.

An isolated terminal run migrated the old save, moved Iona to 25 feet, and
resumed with her position and turn intact. All 1,101 workspace tests,
formatting, locked checks, strict Clippy, strict validations, and Academy,
social, and tactical doctor checks pass. Additional objectives and broader
multi-actor actions remain open.

## Survival and surrender objectives — 2026-12-20

The tactical fixture adds a two-round holding drill and an objective for
accepting surrender. The core checks objective timing and requires morale for
the surrender objective. Tests cover replay and save round trips.

The terminal run migrated the previous tactical save, resumed after the first
holding round, and completed both drills. All 1,103 workspace tests, formatting,
locked checks, strict Clippy, tactical validation, and tactical doctor pass.

## Magical hazard resistance — 2026-12-20

The Phase 6 hazard profile can impose a ruleset condition on a failed save.
Giant's Blood offers its once-per-long-rest reaction and resumes the enemy turn
after the choice. Tests cover validation, acceptance, decline, saved prompts,
replay, and terminal rendering. The playtest script creates an isolated
Academy copy with a binding ward. Existing packs and saves retain their defaults.

## Goblin Cunning occupied-space movement — 2026-12-20

Both W&W catalogs now grant the typed movement feature. Core charges the extra
cost of crossing a larger opponent's space and preserves battlefield positions
and fixed areas. Tests cover insufficient movement, target size, replay, and
the exact Academy `.175` to `.176` save upgrade. Standalone W&W advances to
`.166`, with save schema 11 unchanged.

An isolated 80×24 terminal run selected Goblin Cunning, crossed the Rain Wraith,
and resumed with 5 feet of separation and 20 feet of movement spent. The saved
battlefield positions placed the player at 15 feet and the opponent at 10 feet.
The [Phase 5.3 guide](phase-05.3-wands-wizards-level-one.md) gives the playtest
steps. Companion traversal and multi-creature spaces remain open.
All 1,244 workspace tests, formatting, locked checks, strict Clippy, strict
Academy and Wands & Wizards validation, and Academy doctor pass. The isolated
playtest pack also passes strict validation.

## Aerial Combatant — 2026-12-20

W&W PDF page 54 grants broomstick proficiency and removes attack Disadvantage
caused by flying. Both catalogs now grant the typed feature. An authored duel
can place the player in continuous broomstick flight. Other attack modifiers
remain active. Mounting and landing remain open.

Two isolated 80×24 runs made an unarmed attack. Aerial Combatant rolled
normally, while the Goblin Cunning control rolled with Disadvantage. The
first save retained the feature, broomstick proficiency, and flight context
after relaunch. Tests cover modifier interaction, replay, and exact Academy
`.176` to `.177` migration. The [Phase 5.3 guide](phase-05.3-wands-wizards-level-one.md)
documents the playtest.
All 1,247 workspace tests, formatting, locked checks, strict Clippy, strict
pack validation, Academy doctor, and isolated playtest validation pass.

## Wandless Magic — 2026-12-20

The W&W source lists seven known cantrips for casting without a wand or
somatic components. Both catalogs now grant the typed exception. Core checks
the active restrictions before spending resources and during replay. Exact
Academy `.177` saves upgrade to `.178`, and standalone W&W advances to
`.168`. Individual spell effects remain open for Phase 6.

Verification passed all 1,254 workspace tests, formatting, locked checks,
strict Clippy, strict Academy and W&W validation, and Academy doctor. The
Academy fingerprints are ruleset `ea1b55609caa8f6f7ccbf251b995486f59f1971d2dc3134e98b49822ccd2a27b`
and campaign `a61cc6691b8431f04946334cd96cc3d1918d9c06065282ae337627ffa9be537a`.

## Held blue flame — 2026-12-20

W&W PDF pages 78 and 83 describe Incendio Glacia and Pereo. Both catalogs
now support the caster's held blue flame, its light radius, duration, bonus
action dismissal, and extinguishing it with Pereo. The current model covers
flames held by creatures. Object placement and environmental fire remain open.

An isolated terminal run triggered the wand ward, cast both spells with
Wandless Magic, and resumed the duel in the full-screen interface. A reusable
playtest fixture now lowers the opponent's attack bonus. Exact Academy
`.178` saves upgrade to `.179`, and standalone W&W advances to `.169`.
Save schema 11 remains current.


All 1,256 workspace tests, formatting, locked checks, strict Clippy, strict
Academy and W&W validation, Academy doctor, and isolated fixture validation
and doctor pass. The Academy fingerprints are ruleset
`7a63706d1a9e0fdee3c06ca3d52eb2cc628e3cd3134e98b49822ccd2a27b` and
campaign `046de789fd076c7230e2327e3c763eb9b19e8ccc04321bb9242b8c4aaea039e8`.

## SRD Hit Dice and Linguist — 2026-12-20

Phase 5.2 and Phase 6 now cover the 2014 and 2024 Wizard Hit Dice pools.
Both sheets show the pool. Short-rest healing follows each edition's minimum,
and long rests restore the appropriate number of dice. Exact predecessor
fingerprints permit Wizard saves to upgrade. The terminal regression creates,
injures, rests, and resumes both characters. Multiclass pools and sequential
spending remain open. The social and relationship demos retain their earlier
2014 ruleset revision.

Phase 5.3 now offers Linguist's Intelligence increase and three language
choices in both W&W catalogs. The Academy creation flow excludes known
languages and the sheet displays the selected proficiencies. An unfinished
creation save keeps its place after the new step is inserted. The W&W list on
PDF page 55 names the feat. The 2014 Player's Handbook, page 167, supplies
the legacy mechanics. Written ciphers and deciphering remain open.

The Academy terminal regression creates a Linguist and resumes its sheet.
Academy `0.1.175` uses ruleset `1.4-storyforge.187`. Doctor fingerprints are
ruleset `b6534064690cfa54fe6de7ade9c77657d5cf20b02fb67355c075b7ef1ef26abf`
and campaign `d394335c2d97bcc5bd6bb759579650738fb8a8618363bbff34c4d4790a4d18e0`.
The previous Academy release requires exact fingerprints for migration.

## Keen Mind direction knowledge — 2026-12-20

Both W&W catalogs now offer Keen Mind's Intelligence increase and direction
knowledge. The configured character sheet shows north and the time until the
next solar boundary. Campaigns without a solar schedule display that timing as
unconfigured. The 2014 Player's Handbook, page 167, supplies the mechanics.
The W&W list on PDF page 55 names the feat. Recall of things seen or heard
during the preceding month remains open.

The boundary tests, catalog checks, terminal creation and resume, and exact
Academy predecessor migration pass. All 1,307 workspace tests pass with
formatting, locked checks, strict Clippy, strict Academy and W&W validation,
and doctor. Save schema 11 remains current. Academy `0.1.176` uses ruleset
`1.4-storyforge.188`. Doctor fingerprints are ruleset
`f986f650a85edcd39067069ff33472addf4c922064b697bd796b6e7f4f9e4deb` and campaign
`d178a3514e4fc085461671aee9dc29f86474fa11c2c0b09d6e055c8a62e36cfe`.
The [Phase 5.3 playtest](phase-05.3-wands-wizards-level-one.md) covers the
manual path.

## Keen Mind scene recall — 2026-12-20

The Memories journal tab now recalls scene narratives for characters with
Keen Mind. It uses the saved event history and world clock to find the most
recent presence in each scene within 30 campaign days. Nested ritual clock
events are included. Inconsistent and replaced timelines stop reconstruction.
The tab follows current accessibility preferences. Recall of information
delivered outside scene narratives remains open.

Both W&W catalogs grant the typed feature. Tests cover the time boundary,
revisits, incomplete timelines, feature gating, content validation, terminal
navigation and resume, and exact Academy predecessor migration. All 1,312
workspace tests pass with formatting, locked checks, strict Clippy, strict
Academy and W&W validation, and doctor. Save schema 11 remains current.
Academy `0.1.177` uses ruleset `1.4-storyforge.189`. Doctor fingerprints are
ruleset `21c869844b9ecfb4b2d4cbce8869409fc3bae116e3b403d27f6ceead30fbc2f4`
and campaign `4b19b8b84a203c76adaa3f5cc2a63c4eca53cf9256ec94f480eb9e1d16a4791f`.
The [Phase 5.3 playtest](phase-05.3-wands-wizards-level-one.md) covers the
manual path.

## Linguist cipher writing — 2026-12-20

Linguist now lets the player write a titled cipher and review it in the
terminal. The game saves the original, deterministic substitution text, and
difficulty calculated from the writer's current Intelligence score and
proficiency bonus. The configured feature names both values. Invalid writes
leave state unchanged, and replay verifies the recorded result.

The 2014 Player's Handbook, page 167, supplies the difficulty rule. The W&W
feat list names Linguist on PDF page 55. Teaching, deciphering another
author's work, and magical access remain open. The substitution is a game
representation of a written code.

The terminal playthrough and 80x24 screen test cover writing, viewing,
scrolling, and resume. Exact Academy predecessor fingerprints permit the
save upgrade. All 1,319 workspace tests pass with formatting, locked checks,
strict Clippy, strict Academy and W&W validation, and doctor. Save schema 11
remains current. Academy `0.1.178` uses ruleset `1.4-storyforge.190`. Doctor
fingerprints are ruleset `94633ee594255602481fae5a16ea07f565391d8da5a71982a5f094ea63d9b59b`
and campaign `e7ec02dbdda8f0a77a6a44180036d5152ebf4afbb9c64c6f57626317f35a870b`.
The [Phase 5.3 playtest](phase-05.3-wands-wizards-level-one.md) covers the
manual path.

## Linguist deciphering — 2026-12-20

A discovered cipher retains its author's difficulty and encoded message.
Any character can attempt an Intelligence check. Success reveals the text,
while failure records the roll and leaves the text encoded. An authored lesson
or magical effect can grant access. The Academy demonstrates the lesson.
The 2014 Player's Handbook, page 167, supplies the rule. The W&W list names
Linguist on PDF page 55.

The terminal playthrough covers discovery, a failed check, teaching, and resume.
The exact Academy `.190` fingerprints permit migration to `.191`. Save schema
11 remains current because the new state field defaults to an empty map.
Teaching another character and a specific magical spell integration remain open.

All 1,324 workspace tests pass with formatting, locked checks, strict Clippy,
strict Academy and W&W validation, and doctor. Academy `0.1.179` uses
ruleset `1.4-storyforge.191`. Doctor fingerprints are ruleset
`a5f38be79a6ca0b8be7b5faf71c64c3447d257730a5fa19ffe17e091d0af8255`
and campaign
`fdbde4224778f4dc36e48783d72fd01203174410e80e56a4be429f82bace73ab`.

## Teaching written ciphers — 2026-12-20

The writer can teach a code to a present campaign character. The lesson
records the recipient on the written cipher. Core rejects unknown, absent,
or already taught recipients and checks the result during replay. The Academy
provides Iren at the Rain Gate. The 2014 Player's Handbook, page 167, describes
teaching the code to another creature.

The terminal playthrough covers writing, teaching, and resume. Save schema 11
remains current because the recipient list defaults to empty. A specific
magical deciphering spell remains unconfigured.

All 1,327 workspace tests pass with formatting, locked checks, strict Clippy,
strict Academy and W&W validation, and doctor. Academy `0.1.180` uses
ruleset `1.4-storyforge.192`. Doctor fingerprints are ruleset
`1bb4989388b62c6b7f61fecc38a63ab45636e0c47fe4c268838d759f9130b86e`
and campaign
`db608662ba8836a1cac99fc9e5f654c3a3dc96577f264c56e9e690a97092ac22`.

## Keen Mind heard reports — 2026-12-20

Keen Mind now recalls a report the player personally heard, ordered by the
time of the conversation. The original version remains visible even if later
evidence changes its status. Private NPC transmissions and seeded reports
remain hidden. The 2014 Player's Handbook, page 167, supplies the recall rule.
The W&W source lists Keen Mind on PDF page 55.

The Academy introduces a report from Iren at the grounds. Exact Academy
`.192` fingerprints allow migration to `.193`. Existing saves past the
seed time receive Iren's knowledge without granting it to the player.
Save schema 11 remains current.

All 1,330 workspace tests pass with formatting, locked checks, strict Clippy,
strict Academy and W&W validation, and doctor. Academy `0.1.181` uses
ruleset `1.4-storyforge.193`. Doctor fingerprints are ruleset
`de92c90114dd78ba3d8a57f97722b648940ba9e2a483933575fc9f7d00bd85dd`
and campaign
`b14948c2be800474f6f218c5d104bd2563d9782c701a8c46cbf4984c8a551061`.

## 2024 Wizard Scholar — 2026-12-20

The [SRD 5.2.1 Wizard](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=78)
grants Expertise in one proficient Arcana, History, Investigation, Medicine,
Nature, or Religion skill at level 2. Both 2024 ruleset copies encode the
choice. The selected modifier follows the character's proficiency bonus.

The Glass Observatory awards 300 XP once when practice is recorded. Its
0.1.1 release accepts the exact published 0.1.0 campaign fingerprints and
backfills Scholar for eligible characters. A pending choice preserves the
player's selection. Save schema 11 remains current.

The terminal tests cover the level-up, eligible options, scaling, save/resume,
and the migrated choice. See the [playtest](../campaigns/srd-2024-wizard/README.md).

All 1,333 workspace tests pass with formatting, locked checks, strict Clippy,
strict Academy, W&W, and 2024 validation, and doctor. A live terminal run
created a Wizard, recorded practice, selected History for Scholar, and
resumed at level 2 with History at +6.

The ruleset fingerprint is
`d21ffd77729f52a6f8b86d80d73144e36e34d5ea1092ceb91a6f4586117c329f`.
The campaign fingerprint is
`6d42ed26ab55ce35dc76ad78f145cdd63015936dd30269a01c0d531e64a940ad`.

## 2024 Wizard Memorize Spell — 2026-12-20

The [SRD 5.2.1 Wizard](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=78)
grants one prepared-spell exchange at the end of a short rest from level 5.
The ruleset sets the minimum level and the engine checks the class spellbook,
current preparation, and available slot levels. The terminal stages the choice
with Hit Dice and Arcane Recovery.

The replay batch includes the complete rest and the preparation change.
Invalid choices, unsafe rests, and truncated or altered batches are covered by
tests. The 0.1.10 ruleset backfills the feature in eligible published saves.
The [isolated playtest](../campaigns/srd-2024-wizard/README.md) uses a reduced
spellbook. Full higher-level spell content and natural progression remain open.

The ruleset fingerprint is
`ed17c8ccc2a8587ce1791584dd5f739be0c72f715ac0061b1f772c4efd894469`.
The campaign fingerprint is
`e3e41b3ca8b8baafdb06438246148beed8da41693c25b475f5ee29256df8444b`.

All 1,337 workspace tests pass with formatting, locked checks, strict Clippy,
strict Academy, W&W, and 2024 validation, and doctor. An isolated terminal
transcript spent one Hit Die, recovered one slot, and exchanged Magic Missile
for Mage Armor in one rest. Relaunching showed Mage Armor prepared.

## 2024 Wizard level-two spells — 2026-12-20

The [SRD 5.2.1 Scorching Ray](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=158)
uses independent ranged spell attacks and one additional ray per higher slot.
[Shatter](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=160)
uses a Constitution save for half of 3d8 thunder damage, with Disadvantage for
constructs and an additional d8 per higher slot.

Both published packs expose the spells to Wizards. Focused tests check scaling
through level 9, creature-specific save modes, advantage cancellation, replay,
and terminal casting and resume. The duel represents two creatures and excludes
unattended objects. Version 0.1.11 migrates exact 0.1.10 saves.

Formatting, locked checks, strict Clippy, and all 1,342 workspace tests pass.
Strict Academy, Wands & Wizards, and both SRD validations pass with doctor.
Terminal transcripts cast both spells and resume the prepared spellbook.

The ruleset fingerprint is
`5fbc91d37e147d8274dc16ca81fc5e9889cb4c9f45f19f784eb9899a608ee7ac`.
The campaign fingerprint is
`ddc7efd6bffc5e8f44252f7b55558c5b3d21150c584b10e8da6a5ec9e370fe2d`.

## 2024 Wizard Blur — 2026-12-20

[SRD 5.2.1 Blur](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=113)
requires a verbal component and concentration for up to one minute. Attacks
against the caster have Disadvantage. The duel has no Blindsight or Truesight
model, so those exceptions remain open.

Both packs grant Blur to Wizards. Content tests check the spell and condition.
A terminal transcript casts it, resumes concentration, releases it, and verifies
that the next attack uses a normal roll. Version 0.1.12 accepts 0.1.11 saves.

Formatting, locked checks, strict Clippy, and all 1,344 workspace tests pass.
Strict Academy, Wands & Wizards, and both SRD validations pass with doctor.
The terminal transcript verifies the attack roll before and after release.

The ruleset fingerprint is
`1fe3c322eaba7b2369779548710c4d591afa4db92804173fdd7eb9de2b3b276d`.
The campaign fingerprint is
`d555810776ac619ad585b5e864952a38f3d8e2941f3598a8520215774ec80930`.

## 2024 Wizard level-three damage spells

[Fireball](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=130)
and [Lightning Bolt](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=143)
use Dexterity saves for half damage and add one d6 per higher slot. Fireball
uses a selectable point and shared area damage. The duel represents Lightning
Bolt as a line aimed at its single opponent. Object ignition and other creatures
remain outside the duel model.

Both packs have source and scaling tests. The terminal transcript selects a
Fireball point, casts each spell, and resumes. Version 0.1.13 accepts exact
0.1.12 fingerprints. The
[isolated playtest](../campaigns/srd-2024-wizard/README.md) covers both spells.

Ruleset fingerprint
`a4fd20548534e2a85aab5ac2326815e23595543606f22d13f0adae69c8c4cc8c`.
Campaign fingerprint
`99ae06379873fafb55d39079c425d7df612c7f896ac8b962fd0343dafb4d6017`.

## 2014 Wizard level-three damage spells

[Fireball](https://media.wizards.com/2023/downloads/dnd/SRD_CC_v5.1.pdf#page=144)
and [Lightning Bolt](https://media.wizards.com/2023/downloads/dnd/SRD_CC_v5.1.pdf#page=159)
use Dexterity saves for half damage and add one d6 per higher slot. Both 2014
packs have source and scaling checks. The duel does not model Fireball spreading
around corners or ignition of unattended objects.

The [isolated playtest](../campaigns/srd-2014-wizard/README.md) exercises both
spells and resume. Version 0.1.8 accepts exact 0.1.7 fingerprints.

Ruleset fingerprint
`c4eea8ead7774b81feaf983a80b8307513eea39a3676ac9cb40983a91d50f2f7`.
Campaign fingerprint
`3a8edecf70c17e2658b7ee877922bdf70804064af3d801869eb918455e8d8e7a`.

## Wizard spellbook parity and Shatter targeting

The 2014 packs add [Blur](https://media.wizards.com/2023/downloads/dnd/SRD_CC_v5.1.pdf#page=123),
[Scorching Ray](https://media.wizards.com/2023/downloads/dnd/SRD_CC_v5.1.pdf#page=176),
[Shatter](https://media.wizards.com/2023/downloads/dnd/SRD_CC_v5.1.pdf#page=178),
and [Fog Cloud](https://media.wizards.com/2023/downloads/dnd/SRD_CC_v5.1.pdf#page=146).
The 2024 Shatter definition now also follows its
[point targeting](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=161).
The 2014 inorganic-creature rule is represented for constructs. Corners,
unattended objects, and special sight remain outside the duel model.

Source checks cover the four packs and slot scaling. Terminal transcripts
exercise the 2014 spells and point selection in both editions. Versions
0.1.9 and 0.1.14 accept exact published predecessors.

2014 ruleset fingerprint
`3910e65c3d36a140d5cbc04eb4537345c646808e419593bd0f99144963c158e0`.
2014 campaign fingerprint
`b26dcaf5139e9f61206ba41e8848f227c7af193bf6fb95c988a522b4a4e42aa8`.
2024 ruleset fingerprint
`2fd3a501b6109347c3d170652175acb5e2ce7d273085b888a7337c22cddc7986`.
2024 campaign fingerprint
`a751b9bc02fa639f4064e2bdae347db402c20782a37659eb18afead1ef50d9fc`.

## Wizard advancement through level five

[Hold Person](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=141)
requires a visible humanoid and concentration. The target repeats its Wisdom
save at the end of each turn. The 2014 rule is in
[SRD 5.1](https://media.wizards.com/2023/downloads/dnd/SRD_CC_v5.1.pdf#page=154).
The duel models one target and leaves automatic close-range critical hits
unmodeled. The 2014 [Ray of Frost](https://media.wizards.com/2023/downloads/dnd/SRD_CC_v5.1.pdf#page=174)
provides the fourth cantrip.

Content tests check available choices through level five in both editions.
The [Hold Person playtest](../campaigns/srd-2024-wizard/README.md) checks
concentration, repeated saves, and resume. Versions 0.1.10 and 0.1.15 accept
exact published predecessors.

2014 ruleset fingerprint
`1a7e03dfab1fe39b2afb048947c57f6b0b7a07ce9be18e5e4c2a07ac05ce9f50`.
2014 campaign fingerprint
`394967a5934db455b3ee773a48e9de24c8625e400cf2845e06bb822d7a08c161`.
2024 ruleset fingerprint
`79b31930eefeb3dafb062b8d3aff70860d3940f8c6060af14a4b02ddb5995f05`.
2024 campaign fingerprint
`72c302b3122793ed29a4deb741b2728dfdb177332beb5120bc1fd73dd5619bbd`.

## Revelio cipher access — 2026-12-20

The Academy's sealed note names Revelio as its reveal spell. The core validates
the cast and applies its slot expenditure and cipher access together. Content
validation rejects unknown reveal spells and direct magical grants. Focused
tests cover missing access, empty slots, forged events, and save migration.
The [playtest](phase-05.3-wands-wizards-level-one.md#revelio-cipher-playtest--2026-12-20)
uses an isolated level-five fixture and verifies terminal resume.

Academy ruleset fingerprint
`c03587f65f687aee6ff66548272ad5441a61a83a50fba884b7fdc7a6091b13f5`.
Academy content fingerprint
`f7e745767a8ced05cb9e84a20f6a0af20380badba3bdd4598e9bd4f85226b3ca`.

## Keen Mind cipher recall — 2026-12-20

The journal reconstructs personally learned cipher messages from the same
timeline as scenes and heard reports. Unread messages stay hidden. Tests cover
the 30-day boundary, feature gating, save restoration, and terminal recall.
The Academy and standalone W&W descriptions now list the supported memories.

Academy ruleset fingerprint
`6a40368e30e3a966336aa8f9e921816fa9fe5d58ac8a96e7e4b86d94c451e239`.
Academy content fingerprint
`f0ddcadf214e4e26a6395654f78a4f7f220f534c6e4d59e4de721792eab20fa0`.

## SRD Hold Monster — 2026-12-20

The 2014 and 2024 Wizard packs include the fifth-level spell. The 2014 target
policy excludes undead. The 2024 policy permits any visible creature in range.
Both reuse the paralyzed condition and repeat Wisdom saves while concentration
lasts. The isolated terminal playtest verifies casting, a repeat save, resume,
and release. The single-opponent duel cannot select additional upcast targets.

2014 ruleset fingerprint
`4d896749fe4c77b1f4006a151cc3a5f7ad9676ff9f80e4fe99503c1bcf304acb`.
2014 campaign fingerprint
`abbb4b556da47dab28d10072a8d8649622afbb3137f5cee492418dc10d69c995`.
2024 ruleset fingerprint
`d6ee310e1aceed82f4a1df260e0dc9d9af859330849714885852f68c987ada09`.
2024 campaign fingerprint
`6e38d97be5c1c3ec7511286d4c0cfee146d557fa1f7f95c136bdad4b12bd6e82`.

## SRD Cone of Cold — 2026-12-20

Both editions add the 60-foot cone, Constitution saves, 8d8 cold damage, and
one extra d8 per higher slot. The single-opponent duel does not track frozen
statues. Catalog tests cover the base and higher slots, and the isolated
terminal playtest verifies casting and resume.

2014 ruleset fingerprint
`f8d54f98735101d37d5236daf3ed12067f94f90e6bf54b0693e987fd139924a3`.
2014 campaign fingerprint
`9a6be92fdc31a4e0fe525b9099e27c17e010ac81355dbc92c2b24cfdc1530dc4`.
2024 ruleset fingerprint
`000a674862213b897b4c971edc11379813c4e6d0c07290f4c74f1ce5d1312415`.
2024 campaign fingerprint
`84358b408d182f96e25b79bd80d11d16485bc574fd9a16bdc543c70da99f0b58`.

## Terminal restoration tests — 2026-12-20

Phase 13 / Guide 20 now exercises the shared interactive terminal lifecycle in
an isolated pseudo-terminal. Normal return and a caught panic both restore
raw mode and leave the alternate screen. The panic also reaches the local
diagnostic log. The test runs in a child process and supplies cursor-position
replies to the terminal. Performance budget measurements remain open.

## Performance measurements — 2026-12-20

Phase 13 / Guide 20 adds opt-in release measurements for application
initialization, frame rendering, keyboard handling, and save and load. A
pseudo-terminal probe launches the real executable at 80×24 and 160×48 and
checks idle output. The probe measures the last output chunk before a 20 ms
quiet interval. See [verification](../docs/verification.md) for commands and
measurement boundaries.

On Windows 11 Home 26100, Intel Core i3-N305, and Rust 1.96.0, the release
Academy load and validation p95 were 20.685 ms and 4.528 ms. In-process
initialization was 23.865 ms. Frame p95 was 0.276 ms at 80×24 and 0.433 ms at
160×48. Character-sheet input through rendering was 0.696 ms and 1.246 ms.
Saving with recovery took 3.125 ms and loading the representative save took
1.599 ms at p95. The application timing used 30 samples per operation.

The release pseudo-terminal probe measured startup p95 at 81.039 ms and
86.634 ms for 80×24 and 160×48. Input through terminal output measured
15.812 ms and 16.024 ms at p95. Each size used ten launches and thirty
navigation inputs. The probe confirmed 200 ms of idle silence. These results
meet the initial budgets on this PC. Other terminal hosts and machines can
run the same opt-in checks.

## 2024 Wizard Stoneskin — 2026-12-20

Both 2024 catalogs grant Stoneskin to Wizards. The duel models the caster's
concentration and resistance to bludgeoning, piercing, and slashing damage for
up to one hour. Other willing targets and costly components remain unmodeled.
The 2014 rule requires a distinction between magical and nonmagical damage.
The terminal fixture casts the spell, resumes at a reaction, and verifies
resistance and the concentration save. Exact 0.1.17 saves migrate to 0.1.18.

2024 ruleset fingerprint
`312879f001dbfad050896f92b67983873cb845fa0845dfb5ac877965d949e396`.
2024 campaign fingerprint
`e63103522387d0d91818fd4ae6d76eb03bd77641298e5471b7a2c24174646a3c`.

## 2014 Wizard Stoneskin — 2026-12-20

Both 2014 catalogs grant Stoneskin. Its concentration condition resists
nonmagical bludgeoning, piercing, and slashing damage. Spells bypass this
restriction, as do weapons and enemy attacks marked magical. Replay checks
the same source facts. The terminal fixture verifies a slashing hit and
concentration after resume. Other willing targets and costly components
remain unmodeled.

Version 0.1.13 accepts exact 0.1.12 saves. The 2014 ruleset fingerprint is
`8a1188527d528bf7175136f8d4f6dda377ddd8020c4bce0cd107e5ca85576776`.
The campaign fingerprint is
`a2335331894284d4c5f62c340a68fa6eea32a590f036655b51848b30fc151662`.

## 2024 Wizard Blight — 2026-12-20

Both 2024 catalogs grant Blight, with a Constitution save, half damage on
success, and one additional d8 per higher slot. The duel omits plant creatures
and noncreature plants. The terminal fixture verifies casting and resume.

Version 0.1.19 accepts exact 0.1.18 saves. The ruleset fingerprint is
`f32631ad20dbb1c370861009e17a0f88dbcb8e303c0e656c7a8af51615fbf04f`.
The campaign fingerprint is
`9b9c4849dc757d2ab454b8946187bed34e5fdbb4f034405216753a236eabda77`.

## Keen Mind investigation testimony — 2026-12-20

Phase 5.3 now recalls accounts personally received through investigations,
including authored fallback testimony. The saved event provides the original
text and confidence. Recall deduplicates sources and respects the 30-day
window. The Academy gate-seal playthrough verifies the journal and resume.
The exact Academy predecessor migrates without changing the save schema.

## Dungeon Delver travel pace — 2026-12-20

Both W&W packs configure travel durations and passive Perception penalties.
Dungeon Delver removes the fast-pace penalty. The Academy travel-watch
fixture exercises the difference and resumes a saved journey. Core tests
cover duration, replay, and feature gating. Exact predecessor saves migrate
with Normal as the default for older journeys. Slow-pace stealth remains open.

## 2014 SRD travel pace — 2026-12-20

Both 2014 packs use the shared travel pace rules. An isolated Observatory
route verifies each duration and passive Perception in the terminal. Version
0.1.14 accepts exact 0.1.13 saves. Slow-pace stealth remains open.

## 2024 SRD travel pace — 2026-12-20

Both 2024 packs configure skill-check modes by pace. The Glass Observatory
route verifies active and passive Perception, Survival, and Stealth in the
terminal. Version 0.1.20 accepts exact 0.1.19 saves.

## Slow-travel stealth — 2026-12-20

The isolated Academy and 2014 Observatory routes offer a covered stealth
approach at Slow pace. `TravelPaceIs` checks the active journey before the
choice can resolve. Terminal tests cover availability and the stealth roll.

## Keen Mind recipe recall — 2026-12-20

The Memories journal includes authored recipe-learning events within the
recall window. The Academy terminal route copies Iren's Mending Tonic recipe
and resumes its journal entry. Core tests cover expiry and save restoration.
The current pack supplies ingredient names and quantities.

## Named-zone objectives — 2026-12-20

Phase 9 can complete a player objective on entering an authored tactical zone.
The isolated courtyard drill covers movement, completion, resume, and the
simulation policy. Invalid zone references are rejected during validation.

## Escape-zone objectives — 2026-12-20

The escape objective waits for other required objectives and uses the
encounter's escape route. Core tests cover ordering and replay. The isolated
courtyard terminal route and simulation cover the escape outcome.

## 2014 Wizard Chain Lightning — 2026-12-21

Both 2014 catalogs grant Chain Lightning with a Dexterity save and half
lightning damage on success. Tests cover the initial target, slot levels,
terminal casting and resume, and exact 0.1.14 save migration. Additional
arcs and objects remain unmodeled. The isolated duel is available through
`scripts/prepare-2014-chain-lightning-playtest.ps1`. The
[2014 SRD](https://media.dndbeyond.com/compendium-images/srd/5.1/SRD_OGL_V5.1.pdf#page=124)
provides the source rule.

## 2024 Wizard Chain Lightning — 2026-12-21

Both 2024 catalogs grant Chain Lightning with a Dexterity save and half
lightning damage on success. Tests cover the initial target, slot levels,
terminal casting and resume, and exact 0.1.20 save migration. Additional
arcs and objects remain unmodeled. The isolated duel is available through
`scripts/prepare-2024-chain-lightning-playtest.ps1`. The
[2024 SRD](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=114)
provides the source rule.

## Timed boss conditions — 2026-12-21

Phase 9 and Guide 28 support an authored condition on boss phase entry.
The condition uses the ruleset definition and replaces the same condition
on the opponent. Replay validates the phase, condition, and duration.
The isolated tactical drill applies Shield for three rounds and verifies
terminal resume. Existing saves retain their active conditions.

## Opponent escape goals — 2026-12-21

Phase 9 and Guide 28 let an opponent pursue an authored exit zone and escape.
The outcome uses the optional opponent-escape scene or the victory route.
The isolated Observatory drill verifies movement, escape, and resume.

## Temporary helper expiry — 2026-12-21

Guide 28 requires temporary helpers to leave combat when their duration ends.
The round transition now emits `CombatSummonExpired` and removes the active
helper. A saved set prevents a second call. Older saves retain their existing
helper records until the next round transition. Core tests verify replay and
reject early expiry. The Observatory transcript checks expiry after resume.

## Caster dismissal — 2026-12-21

Guide 28 now offers an explicit dismissal for an active helper. The action
keeps the current round and retires the helper for the encounter. Replay
requires the matching declared action. The retired set reads the earlier
`expired_summons` field. The Observatory transcript dismisses a saved helper
and verifies the next resume.

## Summon capacity — 2026-12-21

Guide 28 supports an authored maximum of simultaneous helpers, bounded
by the number of definitions. Existing encounters without a limit retain
their previous behavior. Core validates calls and replay against capacity.
An isolated Observatory transcript verifies that dismissal makes the next
helper available.

## Objective morale — 2026-12-21

Guide 28 permits objective loss to affect morale. Encounters can name objectives
and their morale penalties. Core applies each loss once, records the event,
and offers surrender at the configured threshold. Tests cover invalid references,
replay, duplicate events, save/resume, and the isolated Observatory route.

## Intimidation — 2026-12-21

Guide 28 supports an authored intimidation check with an ability, optional
ruleset skill, DC, and morale loss. An attempt spends the action and is available
once per encounter. Success can trigger the existing surrender offer. Replay
validates the roll and result. The isolated Observatory route uses a low DC for
playtesting and verifies the saved offer.

## 2014 Wizard Blight — 2026-12-21

Both 2014 catalogs grant Blight with a Constitution save, half necrotic
damage on success, and 1d8 per higher slot. Tests cover living targets,
terminal casting and resume, and exact 0.1.15 save migration. Plant and
noncreature effects remain unmodeled. Prepare the isolated duel with
`scripts/prepare-2014-blight-playtest.ps1`. The [2014 SRD](https://media.dndbeyond.com/compendium-images/srd/5.1/SRD_CC_v5.1.pdf#page=122)
provides the source rule.

## Athlete climbing - 2026-12-21

The duel's authored climbing environment charges one extra foot per foot.
Athlete removes the climbing cost. Crawling adds its own cost. Core tests
verify movement and replay, and the isolated Academy transcript verifies
the movement option after resume. Academy 0.1.186 accepts exact 0.1.185 saves.
The [playtest](phase-05.3-wands-wizards-level-one.md) documents the remaining
running-jump limitation.

## SRD Wizard Meteor Swarm - 2026-12-21

Both SRD Wizard catalogs grant the ninth-level spell. A Dexterity save halves
fire and bludgeoning damage. The isolated terminal fixtures verify casting
and resume. Exact predecessor saves remain compatible. The duel represents
one visible opponent and omits additional spheres and object ignition.

## 2024 Wizard Sunburst

Both 2024 catalogs grant Sunburst. Core tests cover shared damage, successful
and failed Constitution saves, repeat-save blindness, and replay. The
[isolated playtest](../campaigns/srd-2024-wizard/README.md) covers terminal
casting and resume. Dispelling Darkness remains unmodeled.

## 2014 Wizard Sunburst

Both 2014 catalogs grant Sunburst. Core tests cover the Undead and Ooze
Disadvantage, normal saves for other kinds, and replay. The isolated
[terminal playtest](../campaigns/srd-2014-wizard/README.md) checks the initial
Disadvantage and the normal end-of-turn save. Magical darkness remains
unmodeled.


## Wizard Ice Storm

Both editions include Ice Storm with separate shared bludgeoning and cold
rolls, Dexterity saves, and edition-specific bludgeoning upcasts. Core replay,
catalog validation, and terminal cast and resume have focused tests. Temporary
difficult terrain affects ground movement through the end of the caster's next
turn. Overlapping areas count once, and flight bypasses the terrain. The duel
projects the cylinder onto its distance line.


## Tactical item retrieval

A retrieval objective awards one stackable inventory item when its interaction
is used. The content validator checks the item and interaction references.
Capacity and stack-limit failures leave the interaction and objective untouched.
Both player and helper interactions use the same award checks.

The [courtyard playtest](../campaigns/tactical-demo/README.md) covers retrieval
and resume. Existing saves retain their prior objective types. The new
objective is stored in the encounter definition when present.

## Companion terrain movement

Companions walking through difficult terrain spend the same extra movement as
the duel combatants. Tests cover both axis directions, event replay, and save
resume. The [Lantern Council drill](../campaigns/social-demo/README.md) uses
an isolated Frost Path spell and a stationary opponent to show the 25-foot move.

## Opponent surrender demands

An authored Force Surrender goal can prompt the player when the opponent is
visible and within 30 feet. Full cover, blocked sight, and boss restrictions
prevent the demand. The player can accept the defeat route or refuse and begin
the next round. The opponent makes at most one demand per encounter.

The optional saved status defaults to absent in older saves. Core tests cover
goal conditions, visibility, boss restrictions, replay, and both responses.
The [courtyard drill](../campaigns/tactical-demo/README.md) exercises the prompt
and terminal resume.

## Protected interactions

A protected interaction stays intact for its authored number of full rounds.
An opponent with a matching Disable Target goal can disable it within reach,
subject to boss action restrictions. Failure of a required protection objective
uses the encounter's defeat route. Optional protection remains marked failed.

Protected interactions cannot also be used by the player or a helper, disable a
hazard, or satisfy another interaction objective. The optional saved target set
defaults to empty for older saves. The isolated courtyard drill demonstrates
the failure route, and core tests cover protection, range, validation, and replay.

## Ordered boss entry effects

Boss phases accept a bounded sequence of typed healing, condition clearing,
and condition application effects. Each effect resolves in authored order on
entry. The existing single-effect form remains valid. Condition references are
checked against the ruleset, and replay accepts each generated effect once in
sequence.

The isolated courtyard drill clears poison, restores hit points, and applies
Shield. Its terminal test resumes after the phase change. Core tests cover
effect order, missing references, nested sequences, and forged events.

## Sensing Danger initiative

The W&W Divination feature adds half the proficiency bonus, rounded down, to
the configured initiative value. Both packs show initiative on the character
sheet. Tests cover the two selection paths, proficiency progression, and save
restoration. An authored surprised duel skips the player's opening turn unless
the character is conscious and has the protection. The encounter author supplies
awareness. The duel uses its existing player-first order. Tests cover the opening,
replay, and terminal resume. The [2014 combat rules](https://www.dndbeyond.com/sources/dnd/basic-rules-2014/combat#Surprise)
describe the first-turn restriction.

## Aura Reading

The W&W Divination feature reveals a present social actor's broad attitude in
the story pane. Hostile and adversarial bands read as hostile, cold and neutral
as neutral, and warm and devoted as friendly. The view follows schedules and
current relationship changes. Social actors are omitted during travel and combat.
Visible intelligent duel opponents show an authored aura. Humanoids default to
hostile or neutral using their hostility. Sight restrictions prevent sensing.
Focused tests cover both catalogs, presence, feature gating, duel visibility,
terminal rendering, and save resume.

## Palmistry

Wands & Wizards page 23 requires 30 seconds of observation followed by an
action. The duel tracks consecutive visible six-second rounds and clears the
progress when sight or consciousness is lost. The action records the opponent's
current hit points. The normal duel view shows a health bar and damage without
exact opponent hit points. Both catalogs, replay, migration, and terminal
rendering have focused checks.

## Foresight scene checks

Both W&W catalogs grant a saved pool of two d20 results after a long rest,
with three at casting-style level 10. A scene choice can spend a recorded
result before its active ability check. Replay verifies the rest rolls and
preserves the random stream when a result is spent. The terminal displays the
pool and accepts numbered choices. Other combat uses, visible creatures,
and opposed checks remain open. Academy 0.1.191 accepts exact 0.1.190 saves.

## Foresight duel attacks

The first weapon or unarmed strike in a duel can use a recorded d20 result.
The player selects the result before rolling and can confirm the action in the
terminal. A saved round marker prevents a second use in that round. Replay
regenerates the command and checks the attack and damage. Other attacks,
saving throws, and visible creatures remain open.

## Foresight stealth approaches

The player can spend a stored result on an opposed stealth approach. The
observer's detection roll still advances the random stream. Replay checks the
spent result and preserves the outcome. The isolated playtest supports this path.

## Foresight basic spell attacks

The duel's cantrip and leveled attack actions accept stored results before
rolling. Replay verifies the attack and damage, and the leveled action still
spends its slot. Named spellbook attacks remain pending.

## Foresight named spell attacks

Ordinary targeted spell casts can use a stored result for their first attack
against the visible duel opponent. Replay regenerates the cast and checks its
attack, effects, and resource spending. The spellbook stages the choice and
shows the numbered input. Adjusted casts and saving throws remain open.

## Foresight adjusted spell attacks

Targeted casts retain Metamagic, free-cast resources, and other selected
adjustments when a stored result replaces the first attack. The engine replays
the original cast and checks resource costs. Saving throws remain open.

## Foresight spell saving throws

Targeted spells can replace the visible duel opponent's saving throw. Tests
cover successful and failed saves, normalizing advantage or disadvantage to
the stored result, slot spending, replay, and forged events. The spellbook
offers the choice before casting. Other visible creatures remain open.

## Foresight companion strikes

Active companions can spend a visible player's stored result on a duel strike.
The engine checks sight, the action, and the round limit. Replay checks the
strike and advances the random stream for damage alone. Direct and suggested
actions offer the stored results in the Companions screen.
The combat log and dice tray show the resolved strike and damage.

The isolated Lantern Council playtest grants the Wizard the feature at level
one. Its pack passes strict validation. Core tests cover blocked sight, repeat
use, and forged events. An 80x24 playtest and a terminal test cover selection
and save resume. All 1,497 workspace tests and the full verification suite pass.

## Foresight player contest checks

Grapple and disarm actions can use a stored result for the player's Strength
check. The opponent's defense still uses the independent random stream.
Martial contests use the same path, including the first check of Takedown.

Focused tests cover both stored results, both contests, replay, forged rolls,
and terminal confirmation. An 80x24 Academy playtest entered the Ward Pin
encounter, spent a stored result on Grapple, and resumed the saved duel.
All 1,499 workspace tests and the full verification suite pass. The isolated
playtest pack passes strict validation.

## Foresight opponent contest checks

A visible opponent's grapple or disarm defense can use a stored result.
The player's check still rolls normally. The terminal offers keys 4–6 for
the opponent, with the same confirmation and round limit.

Tests cover both contests, sight restrictions, independent rolls, forged
events, and replay. The isolated Academy playtest spent a result on the
opponent's grapple defense and resumed the saved duel.
All 1,500 workspace tests and the full verification suite pass.

## Foresight sustained spell saves

The visible opponent's save against a sustained spell can use a stored result.
The action retains the original cast DC and damage rules. Foresight events
also preserve enemy movement and round advancement in movement-enabled duels.

Focused tests cover both save outcomes, forged rolls, and replay. An isolated
Academy playtest cast Orbis, used the remaining stored result on its follow-up,
and resumed the duel in the 80x24 terminal. The playtest pack passes strict
validation. All 1,502 workspace tests and the full verification suite pass.

## Foresight duel escape checks

The player's Dexterity escape check accepts a stored result through the duel
action controls. Focused tests cover both outcomes, replay, forged rolls, and
terminal confirmation. An isolated Academy playtest used a stored result to
escape and resumed in the escape scene at 80x24. Strict validation passed.
All 1,503 workspace tests and the full verification suite pass.

## Foresight stabilization and intimidation

The player's Medicine stabilization and authored intimidation checks accept a
stored result. Focused tests cover both outcomes, replay, and altered events.
An isolated 80x24 Academy playtest stabilized a downed opponent with a stored
roll, then resumed at the next round with the remaining result. Its pack
passed strict validation. Intimidation's encounter rule remains author supplied.

## Foresight dispel checks

A stored result can replace the caster's ability check against higher-level
magic on a visible opponent or the caster. Automatic dispels do not spend a
result. Focused tests cover both outcomes, self-targeting without a visible
opponent, replay, and terminal selection. An isolated 80x24 Academy playtest
used Finite Incantatem on an Impedimenta effect and resumed the duel with the
remaining result. The playtest passed strict validation.

## Multiclass hit-point derivation

The first class receives the maximum die at character level one. A secondary
class uses its fixed gain or recorded roll from its first class level. Tests
cover both classes, invalid rolls, and serialization. The save shape is
unchanged. Existing multiclass characters recalculate their derived maximum
using the corrected formula, with current resources clamped to that maximum.
The next slice adds advancement for existing classes.

## Existing multiclass advancement

The manifest controls multiclass permission and the total level cap. The
terminal can advance an existing casting or noncasting class. XP uses total
character level, and a noncasting level preserves the other class's spells
and slots. Combined casting and adding classes during play remain open.

An isolated 80x24 2024 SRD playtest advanced Fighter and Wizard separately.
Fighter gained 6 hit points and retained its spent Wizard slot. The resumed
sheet showed Wizard 1 and Fighter 2. Wizard advancement selected two spells
and Scholar, then saved at 13/16 hit points. Focused tests cover selection,
staged-choice clearing, XP gates, replay, and resume.

## Multiclass Hit Dice

Short rests now offer each available class die size and commit the chosen die
before the rest ends. The pooled resource remains the sheet's total. Older
characters assign previously spent dice in class order when first used.
Long-rest recovery updates the tracked sizes. The half-pool profile restores
smaller dice first, while the full-pool profile restores all dice.

Focused tests cover selection, rejected dice, replay, save and resume, and
half-pool recovery. The isolated multiclass playtest script accepts
`-HitPoints 2` to make both die choices available for terminal review.

## Multiclass prerequisites

The 2014 and 2024 SRD packs now require Fighter's Strength or Dexterity
threshold and Wizard's Intelligence threshold when entering a new class.
Validation checks every current class as well as the proposed class.
Initial class selection and existing-class advancement retain their rules.

The versioned packs retain exact predecessor fingerprints for save upgrades.
Class-entry grants and the terminal entry workflow were open at this milestone.

## Multiclass Wizard entry

The level-up picker now offers Wizard to eligible noncasting characters when
the ruleset declares its multiclass grants. Entry adds the spellbook, casting
ability, and first-level features. The player chooses starting cantrips and
spellbook spells. Both SRD editions pass entry and replay tests.

An isolated 80x24 2024 SRD run entered Wizard from Fighter, chose three
cantrips and six spells, prepared spells on a long rest, and resumed with
Fighter 1 and Wizard 1 at 14/14 hit points. Use
`scripts/prepare-multiclass-entry-playtest.ps1` with a fresh destination to
repeat the test. Fighter entry and combined casting remain open.


## Fighter Second Wind

Both SRD editions now grant a typed bonus-action healing feature at Fighter
level one. The 2014 use refreshes on a short or long rest. The 2024 pool grows
with Fighter level and restores one use on a short rest or all on a long rest.
Exact predecessor fingerprints remain available for save upgrades.

An isolated terminal run restored the Fighter from 3/10 to 10/10 HP.
The resumed save retained one of two uses. Focused tests cover replay,
rejected repeated use, recovery, and both editions' level capacities.

## Murtlap Essence brewing — 2026-12-21

Phase 6 adds the W&W PDF page 92 formula and page 48 healing effect to the
Academy route. The reachable laboratory, required kit, learned recipe, and
ingredient stacks gate brewing. The quality matrix records the assessed grade
without rolling. The three output qualities retain the same source healing
value. Starting-kit grants now satisfy tool requirements.

A live terminal run brewed an Exceptional dose, used it, and restored 12 HP.
Focused tests cover location gating, starting tools, quality, ingredient
consumption, healing, save resume, exact predecessor fingerprints, and stock
migration without replenishing sold-out items. Ingredient harvesting, mixed
grades, and the unlisted Star Grass Salve formula remain open.

A second terminal run upgraded an exact .203 save, bought the supplies at
Lantern Row, traveled to the laboratory, and brewed a Standard dose. All 1,524
workspace tests, formatting, locked check, strict Clippy, strict Academy and
W&W validation, and Academy doctor pass. The current ruleset and campaign
fingerprints are 3dad0d41353e90d813302de1034f472fb024220c1793444e0b9144e495f5625e
and 6dda1285a526ea10da4c31ec2b3cd985f14eaca2abbe884f33346aa77028bffd.

## Investigation Foresight — 2026-12-21

Active investigation checks accept a stored result before rolling. Automatic
and passive investigations reject the selection. The replay validates the
recorded result and preserves the random stream. Older events default to no
Foresight selection, with save schema 11 unchanged.

The isolated Academy playtest selected 20 for Iren's gate-seal account.
Relaunching showed the remaining result of 1. Focused core and terminal tests
cover both outcomes, tampering, selection, and save resume. All 1,526 workspace
tests, formatting, locked checks, strict Clippy, both strict validations, and
Academy doctor passed.

Run `.\scripts\prepare-foresight-playtest.ps1 -Investigation` with a fresh
destination to repeat the check. Open Investigations with `V`, select Iren,
and press the displayed roll number.

## Keen Mind puzzle hints — 2026-12-21

The recall timeline includes each personally revealed puzzle hint within the
feature's 30-day window. The journal looks up the revealed hint in campaign
content and leaves other hints and solutions hidden. No save fields changed.

The live Academy playtest revealed the middle mark in Side Passage Runes,
then showed its text in Memories after relaunch. Tests cover the boundary,
feature gating, hidden hints, terminal rendering, and save restoration.
All 1,528 workspace tests, formatting, locked checks, strict Clippy, strict
content validation, and Academy doctor passed.

Run `.\scripts\prepare-keen-mind-hints-playtest.ps1` with a fresh destination
to repeat the playtest. Open Puzzles with `P`, select Side Passage Runes with
Left or Right, start it, and reveal the middle-mark hint. Open `l` and select
Memories.

## Exam Foresight — 2026-12-21

Active final exam checks can spend a stored Foresight roll. Preparation and
assistance still apply. The command records the selected index, preserves the
random stream, and leaves passive checks ineligible.

The live Academy terminal playtest selected the Charms exam, reviewed notes,
and spent the stored 20. The check succeeded at 22 against DC 12 and the
overall exam score remained below the pass threshold. Relaunch showed the
remaining stored 1. Focused tests cover both outcomes, invalid choices,
replay tampering, terminal selection, and save restoration. All 1,530
workspace tests, formatting, locked checks, strict Clippy, both strict
validations, and Academy doctor passed.

Run `.\scripts\prepare-foresight-playtest.ps1 -Exam` with a fresh destination.
Open Exams with `X`, select a preparation, and press the displayed roll number.

## Ordered Observatory ritual — 2026-12-21

A typed ritual objective requires distinct interactions in order. Both player
and helper actions check preceding steps. Existing interaction state records
progress without a new save field. The Observatory 0.1.3 uses the sequence for
its two mirrors. Exact 0.1.2 saves upgrade without changing an active encounter's
stored definition or progress.

At 80×24, the live route aligned the first mirror, displayed 1/2, and resumed
with that progress. Moving toward the second mirror and aligning it completed
the encounter. Focused tests cover invalid references, duplicate steps,
out-of-order player and helper actions, forged replay, and resume. Strict
Observatory validation and doctor passed. All 1,532 workspace tests,
formatting, locked checks, strict Clippy, both required strict validations,
and Academy doctor passed.

## Companion ritual participation — 2026-12-21

Companions can approach and use required battlefield interactions. Pursue
Objective selects the next required step and honors ritual ordering. Direct
control can use other reachable interactions. Inventory retrieval remains
with the player and temporary helpers until companion inventory awards have
an explicit implementation. The Observatory 0.1.4 enables the tactic and
accepts exact 0.1.3 and earlier published save fingerprints.

Focused tests cover movement, ordered steps, forged suggestions, replay, and
save restoration.

The 80x24 terminal migrated a 0.1.3 save to 0.1.4. Mira aligned the first
mirror autonomously, then moved and aligned the second under Suggested
control. Resuming between those actions preserved her position, tactic, and
the 1/2 ritual progress. The saved event history records victory.

Formatting, locked checks, strict Clippy, all 1,533 workspace tests, strict
Academy and Wands & Wizards validation, and Academy doctor passed. The
Observatory also passed strict validation and doctor.

## Companion inventory retrieval - 2026-12-21

A companion can approach a required cache and collect its stack into their
own inventory. The player retains their inventory. Authored companion slots
and item stack limits govern capacity until companions have ability scores.
A focused test covers rejection when full, suggested movement, replay,
forged events, and resume. The isolated Observatory drill provides a terminal
route for checking the carried item.

The 80x24 terminal route confirmed the first mirror, recovered the rations,
and showed the item on Mira's panel. After quitting and resuming, the panel
retained the item and the ritual progress. Mira then aligned the second
mirror and the saved event history recorded victory. The isolated fixture
passed strict validation and doctor. Formatting, locked checks, strict Clippy,
all 1,534 workspace tests, both required strict validations, and Academy doctor
passed.

## 2014 Fighter multiclass entry - 2026-12-21

The 2014 profile now offers Fighter entry with its multiclass proficiencies,
Second Wind, and Defense. Tests cover prerequisites, the selected feature,
equipped armor, and save restoration. The isolated 80x24 terminal playtest
confirmed AC 10 without armor, AC 12 with armor and Defense, and AC 12 after
resume. The save migrated from exact 0.1.23 to 0.1.24.

Other styles, 2024 mastery choices, and combined spellcasting remain open.

## Configured sheet inventory - 2026-12-21

The configured sheet now displays carried runtime stacks and unique items
alongside creation grants. Equipped and attuned instances are marked. A focused
test covers custom names, quantities, and unequipping. The terminal and
transcript use the same rendering data.

## Wallet on configured sheets - 2026-12-21

The dashboard and inventory field now read the game wallet in campaign base
units. The Academy purchase and sale test checks the transcript balance.
The 80x24 terminal route changed the balance from 12 to 8 after a purchase
and retained 8 after relaunch.

## Incompatible save protection - 2026-12-21

An incompatible save now opens recovery before gameplay or autosave. The
focused test covers a changed fingerprint, a matching backup, a damaged or
missing primary, a different campaign, and an unsupported schema. It checks
both files after exit.

## 2014 Dueling style - 2026-12-21

Fighter entry offers Dueling with a tagged one-handed melee profile.
The weapon damage bonus is checked during replay and leaves attack rolls and
critical dice unchanged. Version 0.1.25 accepts exact 0.1.24 saves. The
one-weapon equipment slot represents the style's wielding restriction.
An 80x24 run selected Dueling, equipped the Longsword, and recorded a
weapon damage modifier of 3 with Strength 13. Relaunch retained the style,
equipment, and duel round. All 1,541 workspace tests and strict gates pass.

## Companion spell-slot conservation - 2026-12-21

Guide 15's Conserve Spell Slots tactic scores legal strikes and approaches
before slot-based aid above half player hit points. Aid takes priority at or
below half. Capability validation requires a strike and slot-based aid.
An 80x24 Lantern Council drill showed Strike at 7/8 and 6/8 HP with 2/2 slots,
then Aid at 4/8. The slot count became 1/2 and survived relaunch. The focused
tests cover replay, unavailable slots, and an out-of-range approach.

## Cipher Foresight - 2026-12-21

The active decipher check accepts a stored roll. Replay verifies its value,
index, and result, and ordinary checks are regenerated from the random stream.
The 80x24 Academy drill spent 18 to decipher the sealed note and resumed with 6.
Focused tests cover success, failure, invalid selections, and forged results.

## Crafting Foresight - 2026-12-21

Checked recipes accept a stored result, and replay validates the index and
result before applying ingredients, outputs, and elapsed time. The optional
event field defaults to absent for older saves. Deterministic quality matrices
remain outside this check flow.

The 80x24 Academy playtest brewed Mending Tonic with 18. The save recorded the
selected index, one remaining set of ingredients, and the elapsed 30 minutes.
Relaunch continued at 08:30. Focused tests cover both outcomes, invalid indices,
forged replay, and visibility of the roll choices at 80x24.
All 1,547 workspace tests, formatting, locked checks, strict Clippy, strict
Academy and Wands & Wizards validation, and Academy doctor pass.

## Potion analysis Foresight - 2026-12-21

The analysis check records a selected Foresight index. Replay validates the
complete analysis and spell event batch before consuming the roll, potion, and
slot. Ordinary analysis retains the random stream.

The 80x24 Academy playtest used 18 with a -1 modifier, learned Mending Tonic,
and resumed with 6 and three of four first-level slots. Focused tests cover
success, failure, invalid selections, forged replay, and terminal visibility.
All 1,548 workspace tests and the formatting, locked check, strict Clippy,
strict pack validations, and Academy doctor gates pass.

## Heroic Inspiration scene checks - 2026-12-21

Phase 5.2 and Guide 05B cover one reroll on an active scene check. The terminal
playtest showed both a failed replacement and a successful chart reading.
Long rest restored the use. Resume preserved the recorded outcome.

Focused tests cover all roll modes, resource validation, invalid indices,
forged replay, and terminal rendering at 80x24. Ruleset 0.1.29 and campaign
0.1.2 retain exact predecessor save compatibility.

## Heroic Inspiration investigations - 2026-12-21

Phase 5.2 and Guide 05B extend the after-roll decision to active
investigations. The isolated Observatory fixture provides an inquiry with
Advantage. Focused tests cover invalid choices, forged and incomplete replay,
resource spending, terminal selection, and resume.

## Heroic Inspiration cipher checks - 2026-12-21

Phases 5.2 and 5.3 record the after-roll cipher decision. The isolated
Observatory terminal playtest displayed the preview and rerolled the die.
Focused tests cover both outcomes, invalid selections, altered replay, and
save resume.

## Heroic Inspiration final exams - 2026-12-21

Phases 5.2 and 5.3 cover the active final exam preview. The isolated
Observatory run rerolled a successful check into a failed assessment with
assistance. Resume retained the score. Focused tests cover both outcomes,
passive checks, invalid selections, altered replay, and save restoration.

## Heroic Inspiration checked crafting - 2026-12-21

Phases 5.2, 5.3, and 6 record the checked crafting preview. The isolated
Academy terminal route rerolled Mending Tonic into a flawed result. The saved
game retained the output, ingredient counts, elapsed time, and spent resource.
Focused tests cover all three outcome tiers and reject altered or incomplete
replay batches.

## Heroic Inspiration potion analysis - 2026-12-21

Phases 5.2, 5.3, and 6 cover the analysis preview. The isolated Academy terminal
run rerolled a successful preview into a failed check. Resume retained the
destroyed potion, spent slot, and spent resource. Focused tests cover both
outcomes and reject altered or incomplete replay batches.

## Keen Mind exam recall - 2026-12-21

Phases 5.3 and 7 include personally received final exam assessments in Memories.
The isolated Academy terminal run waited 30 minutes, completed the Charms
Assessment, and displayed the same failed score after resume. Tests cover the
recall window, feature gating, duplicate and stale events, and saved results.

## Keen Mind identified magic items - 2026-12-21

Phase 5.3 records the revealed item definition in identification events. The
isolated Academy terminal run identified Mending Tonic, sold it at Lantern Row,
and displayed its properties in Memories after resuming. Tests cover legacy
carried items, recall expiry, feature gating, and altered identification replay.
The optional event field preserves existing saves without a schema change.

## Extended Assistance - 2026-12-21

Phase 5.3 implements the Healing school feature described on source page 22.
Both Wands & Wizards catalogs declare the passive and identify the two modeled
touch spells. Core target checks and the terminal use the same effective range.
The isolated Academy fixture grants the feature early for a 55-foot practice
cast. Tests cover range boundaries, non-Healing spells, invalid touch metadata,
replay, and the exact Academy predecessor fingerprints. Standalone W&W accepts
the adjacent patch. Save schema 11 remains current.

## Defensive Arts - 2026-12-21

Phase 5.3 implements the Jinxes feature from source page 22. Source spell
tags are typed in both Wands & Wizards catalogs. Tests cover the effective
level cap, slot expenditure, upcast effects, free casts, rituals, duplicate
tags, replay, and exact predecessor fingerprints. The isolated Academy
fixture provides a short terminal playtest. Save schema 11 remains current.
The terminal fixture spent a first-level slot and saved Protego at effective
level three. Resume retained the condition and remaining slots. All 1,574 tests,
formatting, locked checks, strict Clippy, both validators, and doctor passed.

## Dark Duelist - 2026-12-21

Phase 5.3 implements the Jinxes feature from source page 22. The typed effects
increase Dark spell levels and grant Advantage on saves against those spells.
Immediate, repeated, and movement-triggered saves use the source classification.
The isolated Academy fixture supplies an Incendio opponent for terminal testing.
The terminal recorded Advantage and resumed in round two. All 1,577 tests and
the full verification suite passed.

## Beast Whisperer - 2026-12-21

Phase 5.3 adds the page-25 action to both W&W catalogs. A successful Wisdom
(Magical Creatures) check calms the visible hostile beast. The pack sets DC 15
because the source leaves it unspecified. Tests cover feature gating, Folio
Bruti, resource spending and recovery, harm, conditions, replay, and the exact
Academy predecessor fingerprints. Save schema 11 remains current.

The initial 2026-12-21 terminal run succeeded, spent the use, and resumed in
round two. All 1,582 workspace tests, formatting, locked checks, strict Clippy,
both validators, and Academy doctor passed.

The 2026-12-29 follow-up adds explicit stable-ID links for identical beasts.
Calm can target a living visible hostile additional beast; player damage or a
player-applied condition to any linked beast ends the calm. Content validation
rejects invalid links, replay retains the selected target, and the terminal
cycles through legal beasts. Serde defaults preserve saves without the new link
and older calm events without a target; save schema 11 remains current. Party
member damage and conditions remain open because those actions do not yet pass
through the shared combat command path. The isolated terminal run selected the
second beast with Tab, recorded Calmed, and resumed in round two with the
condition intact. Focused core compatibility and group-harm tests, content link
validation, and the TUI target-selection test pass. `cargo fmt --all`, locked
workspace check, strict all-target Clippy, all-feature workspace tests, strict
Academy and W&W validation, and Academy doctor pass.

## Monster Hunting track study - 2026-12-21

Phase 5.3 models the page-25 study action using authored creature tracks and a
typed feature capability. The optional Hunted record persists in schema 11.
The Academy route reveals a mooncalf's name, size, and speed and offers a choice
to mark it. The action advances ten minutes through the world clock.

Focused tests cover feature gating, replacement, replay, and save round-trip.
Content validation checks track facts, feature ownership, and Hunted references.
Direction and distance sensing during active tracking remain open.
The terminal study advanced to minute 10, then tracking and recall both
rolled with Advantage. The resumed route retained the Hunted choices. All
1,585 workspace tests and the full verification suite passed.

## Monster Hunting sensing - 2026-12-22

Source page 25 specifies sensing direction and distance within 30 feet during
active tracking. The typed feature range, matching Hunted identity, and
scene-relative observation are checked in core. Tests cover 30 and 31 feet,
invalid locations, feature gating, replay, save round-trip, content validation,
and exact Academy predecessor fingerprints. The optional field defaults to
empty in schema 11. Live moving positions remain outside this slice.

The isolated terminal route marked the mooncalf, reported northeast at 20 feet,
and retained the observation after resume. All 1,588 workspace tests,
formatting, locked checks, strict Clippy, both validators, and Academy doctor
passed.

## Survivalist Hit Dice - 2026-12-22

Source page 25 sets the threshold at the resting creature's proficiency bonus.
Both catalogs declare the reroll capability. Tests cover the strict threshold,
one replacement per die, higher-result selection, forged events, individual and
batch rests, save resume, and exact Academy migration. Group rest and watch
remain open.

The isolated terminal route showed a face of 1 rerolled to 4, with healing
totals of 4 and 7 after the modifier. The sheet resumed with Survivalist. All 1,592
workspace tests, formatting, locked checks, strict Clippy, both validators,
and Academy doctor passed.

## Survivalist difficult terrain - 2026-12-22

Source page 25 removes difficult-terrain delay for the group. The core
applies the route penalty before pace and regional modifiers, and removes
only that penalty when the active feature grants it. The map and journey
share the calculation. Tests cover feature gating, normal and fast travel,
regional modifiers, saved duration, and exact Academy migration.

The terminal route showed 120 minutes to Ash Grove with Survivalist.
The first segment took 60 minutes, and resume completed the journey.
The automated terminal comparison also verified 240 minutes without the
feature. All 1,595 workspace tests and the full verification suite passed.

## Keen Mind travel recall - 2026-12-22

The recall timeline includes only travel events that actually triggered.
Repeated events use their latest occurrence, and the feature window applies
to the saved world clock. Planned events remain hidden. The map retains the
last event after arrival.

A fresh Academy terminal run reached Lantern Row and showed the lost letter.
After relaunch the Memories journal showed its title and description.
Focused tests cover feature gating, expiry, deduplication, and save round-trip.
All 1,597 workspace tests, formatting, locked checks, strict Clippy, strict
Academy and Wands & Wizards validation, and Academy doctor passed.

## Detecting Traces - 2026-12-22

Source page 54 supplies the 30-foot range and material thresholds. Both
catalogs offer the feat. The Academy route demonstrates sensing, visible aura
inspection, and ending concentration. The transcript hides the names and
properties of uninspected sources. The saved scene-local sense resumes with
its inspected auras. Moving sources and cross-scene concentration remain open.

Tests cover boundaries, combined wood and dirt, feature gating, invalid
authorship, replay, exact save migration, and terminal resume. All 1,603
workspace tests, formatting, locked checks, strict Clippy, both strict
validators, and Academy doctor passed. The isolated terminal route passed.

## Vampirism vision and proficiency - 2026-12-22

Source page 55 supplies Persuasion proficiency and 120-foot darkvision. The
shared vision model resolves authored light and distance, uses grayscale
descriptions in darkness, and applies Disadvantage to sight-based Perception
in dim light and darkvision. Unseen checks consume no roll. The Academy route
compares ordinary sight with darkvision and preserves the observation on resume.

Sunlight, age, invitations, garlic, and blood sustenance remain open.
All 1,608 workspace tests, formatting, locked checks, strict Clippy, both strict
validators, Academy doctor, and the isolated terminal route passed.

## Vampirism provisions - 2026-12-22

Guide 07 records the blood requirement. Guide 13 exercises the tagged provision
during long-rest exhaustion recovery, including replay and the Academy
apothecary. The source gives no general sustenance interval. Other Vampirism
traits remain open.

## Vampirism sunlight checks - 2026-12-22

Guide 07 records the direct-sunlight rule. Guide 13 demonstrates observer and
subject exposure and a tactical court with sunlit and shaded zones. Guide 23
records the remaining turn-start damage and other source traits.

## Vampirism turn-start damage - 2026-12-22

Guide 07 records the damage rule. Guide 13 uses the Academy court to verify
turn timing and shade. Guide 23 records replay, concentration, defeat, and
save compatibility. Aging, invitations, and garlic remain open.

## Vampirism residence invitations - 2026-12-22

An occupant can invite a vampire into the residence. The Academy threshold
demonstrates entry before and after the invitation. Invitations persist by
residence, and content validation checks the feature, occupants, and direct
entrances. Aging and garlic remain open.

All 1,622 workspace tests, formatting, locked checks, strict Clippy, both
strict validators, and Academy doctor passed. The isolated transcript and
interactive terminal route verified invitation, entry, and resume.

## Vampirism garlic aversion - 2026-12-22

The Academy garlic study demonstrates the source's smell, touch, and eating
reactions. Core checks the active feature and prevents a repelled approach.
The source supplies no damage amount for pain. Aging remains open.

All 1,627 workspace tests, formatting, locked checks, strict Clippy, both
strict validators, and Academy doctor passed. The terminal transcript and
interactive run recorded repulsion and pain, and the save retained the events.

## Vampirism aging - 2026-12-22

Guide 07 supplies the optional age and Vampirism feature. Guide 13 exercises
the four Aging Potion doses in the Academy. Guide 23 records replay, expiry,
save compatibility, and the limits of the current age model. General old-age
mortality and penalties remain open.

All 1,636 workspace tests, formatting, locked checks, strict Clippy, both
strict validators, and Academy doctor passed. The terminal verified F2 age
entry, the four doses, immunity, the sheet, expiry after an hour, and resume.

## Keen Mind class recall - 2026-12-22

Guide 07 records the class attendance memory. Guide 14 exercises the Academy
school schedule and Guide 23 records the nested clock, recall boundary, and
save behavior. Further authored information remains open.

All 1,637 workspace tests, formatting, locked checks, strict Clippy, both
strict validators, and Academy doctor passed. The terminal transcript and
interactive journal showed Charms practice at 00:30 after attendance and
resume.

## Scene light and sight - 2026-12-22

Guide 13 records how Lumos and the blue flame affect authored scene sight.
Guide 12 explains the light boundaries. Guide 23 records the observation,
check, replay, and save limits.

All 1,640 workspace tests, formatting, locked checks, strict Clippy, strict
Academy and W&W validation, and Academy doctor passed. The terminal transcript
verified bright, dim, and unseen markers after casting and resuming Lumos.

## Survivalist rest watch - 2026-12-22

Guide 07 records the feature, Guide 12 describes authored rest interruptions,
and Guide 23 records replay and migration. The Academy route offers watched
and unwatched rests. The interruption advances time without granting recovery.

The watched Survivalist resumed at round 1. Unwatched and feature-free
controls resumed at round 2. All 1,644 workspace tests and the strict
verification gates passed.

## Crinus Muto appearance - 2026-12-22

Wands & Wizards page 69 describes a one-hour change to the caster's hair,
eyebrows, or facial hair. Both packs apply a timed condition. Players can
describe the change and see it on the configured character sheet. The optional
condition field defaults to absent in older saves. Refreshing or expiring the
condition clears its description.

Core tests cover source gating, invalid input, replay, and expiry. Content tests
cover both packs. The isolated terminal transcript cast the spell, saved
“Silver hair with violet tips,” and displayed it after resume. Recognition of a
drastic change through an observer's Investigation action remains open.

## Densaugeo and the next attack - 2026-12-22

Phase 6 now consumes the shared next-attack disadvantage condition after one
attack, including a miss. Multiattack and spell attack tests verify roll modes
and replay. A hostile application survives the round boundary until the
player's next turn. The exact Academy .223-to-.224 save upgrade preserves state.

The isolated terminal transcript cast Densaugeo for 7 psychic damage. The
Rain Wraith rolled with Disadvantage and missed. Resume showed round 2 with
9 enemy HP, the spent slot, and no active condition. All 1,653 workspace tests,
formatting, locked checks, strict Clippy, strict Academy and W&W validation,
and Academy doctor passed.

## Wands & Wizards ritual tags - 2026-12-22

The source identifies 18 spells already present in the catalogs as rituals.
Both packs now mark the 16 missing tags. Ritual eligibility checks the
implemented effects and supported player target before presenting the action.
Unsupported rituals leave time and resources unchanged.

An isolated terminal creation produced an Intellect character who cast Incendio
as a ritual. The clock advanced one minute, the spell slots remained at 2,
and resume preserved the resulting 5 hit points. The current runtime models
the initial save and damage. Other targets and persistent fire remain open.

All 1,657 workspace tests, formatting, locked checks, strict Clippy, strict
Academy and Wands & Wizards validation, and Academy doctor passed.

## Crinus Muto recognition - 2026-12-22

Phase 5.3 and Phase 6 now support an authored observer's Investigation action
for a described, drastic magical change. The Academy's Iren study uses the
caster's captured spell DC. Older active changes use the current spell DC.
The roll and outcome are checked during replay. Autonomous combatant actions
and persistent observer memory remain open.

The isolated terminal route recorded Iren's Investigation 21 against DC 10.
Resume retained the described appearance. All 1,661 workspace tests,
formatting, locked checks, strict Clippy, strict Academy and Wands & Wizards
validation, and Academy doctor passed.

## Riddikulus and boggart form - 2026-12-22

The Wands & Wizards source specifies a 30-foot range and only a boggart target.
It describes a comic transformation without a saving throw. Both catalogs now
use typed creature targeting and a persistent form condition in duels.

The terminal playtest and transcript test both show Comical form after the
cast and after resume. All 1,666 workspace tests and the required verification
commands passed. The source provides no separate banishment rule.

## 2014 Archery style - 2026-12-22

Fighter entry offers Archery. A tagged ranged weapon gains 2 on attack rolls.
The Shortbow uses an 80-foot normal range and a 320-foot maximum range.
Replay checks the bonus and the roll mode. Nearby hostile opponents impose
Disadvantage when able to act and see the attacker. Ranged attacks against
prone targets also have Disadvantage.

The isolated terminal run recorded a +5 attack at 30 feet and Disadvantage
at five feet. Resume retained Fighter and the equipped Shortbow. Ruleset
0.1.26 accepts exact 0.1.25 saves. Ammunition handling remains open.
All 1,671 workspace tests, formatting, locked checks, strict Clippy, strict
pack validations, and doctor passed.

## 2014 Great Weapon Fighting - 2026-12-22

Fighter entry offers Great Weapon Fighting with a tagged Greatsword.
The optional strike action rerolls each weapon damage die showing 1 or 2 once.
Replay checks the original and replacement rolls. Critical hits double the
weapon dice before rerolls.

The isolated terminal run recorded a 1 and a 6, then a replacement 1 that
stood. Resume retained Fighter and the equipped Greatsword. Ruleset 0.1.27
accepts exact 0.1.26 saves. Individual choices after the roll remain open.
All 1,676 workspace tests, formatting, locked checks, strict Clippy, strict
pack validations, and doctor passed.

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

The [SRD 5.1](https://media.wizards.com/2023/downloads/dnd/SRD_CC_v5.1.pdf)
describes a shield as occupying one hand and adding 2 Armor Class. Phase 5.2
now tracks the shield slot and conflicts with offhand weapons and two-handed
weapons. Dueling continues to work with a shield. Equipment events replay and
the optional slot defaults to empty in older saves.

The isolated terminal run showed Armor Class rising from 10 to 12, rejected
the Greatsword while the shield was equipped, and resumed with both items.
Ruleset 0.1.30 accepts exact 0.1.29 saves. The fixture requires proficiency to
equip a shield. Nonproficient penalties and Protection's ally reaction remain
open. All 1,685 workspace tests and the strict verification gates passed.

## 2014 nonproficient shields - 2026-12-22

The SRD 5.1 shield can be equipped without proficiency. Pack-authored armor
proficiency determines disadvantage on Strength and Dexterity checks, saves,
and attacks, and whether spellcasting is available. Other armor items need their
own proficiency metadata before these penalties apply to them.

The isolated terminal run showed Armor Class 12, a disadvantaged weapon strike,
blocked casting, and a successful cast after removing the shield. Ruleset
0.1.31 accepts exact 0.1.30 saves. All 1,687 workspace tests and the strict
verification gates passed. Protection's ally reaction remains open.

The [SRD 5.1](https://media.wizards.com/2023/downloads/dnd/SRD_CC_v5.1.pdf)
supplies the armor proficiency rule. The shield fixture records the required
proficiency in its item definition. Replay checks the disadvantaged strike.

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

The 2014 fixture supports a starting Fighter with class skills, Fighting Style,
armor and weapon proficiencies, saving throws, and Second Wind. The class level
is installed before class-level resource grants are evaluated.

Starting equipment can be claimed into runtime inventory and equipped. Tests
cover invalid and repeated claims, class changes, resource initialization,
equipment replay, and the prior ruleset's unfinished Wizard drafts.

The isolated terminal route creates a Defense Fighter, equips Chain Mail,
checks Armor Class 17, and resumes with the armor equipped. The starter loadout
uses one valid SRD combination. Full equipment choices and Protection remain
open. Ruleset 0.1.36 accepts exact 0.1.35 saves.

## 2014 Fighter armor and packs - 2026-12-22

Fighter creation now offers Chain Mail or Leather Armor with a Longbow and
20 Arrows, plus a choice of Dungeoneer's Pack or Explorer's Pack. Tests
verify the selected grants and the absence of the unselected grants.

Ruleset 0.1.37 accepts exact 0.1.36 saves. Draft migration preserves the
previous Fighter loadout for players who passed the new steps and keeps
older Wizard drafts at the corresponding step. The Fighter weapon
combination remains fixed.

The terminal playtest selected Leather Armor and a Dungeoneer's Pack.
Defense gave Armor Class 13 with the armor equipped, and resume preserved
it. All 1,699 workspace tests and strict verification gates passed.

## Keen Mind quest journal recall - 2026-12-22

The Memories journal now includes visible quest and objective updates from
the recorded quest transitions. It keeps the latest state for each entry and
does not expose locked objectives or reward effects. The trace checks that
the transitions produce the recorded progress.

Focused tests cover expired and forged updates, feature gating, and a
terminal journal render after restoring the saved state. Existing saves
need no new fields.

Run the isolated Keen Mind playtest with
`./scripts/prepare-keen-mind-hints-playtest.ps1 -Destination target/keen-quest-playtest`.
Play that pack, take the service stair, then open the journal with `l` and
press Left to reach Memories. The new side-passage quest and the updated
practice-ring objectives appear. Quit and resume to verify the entries.
All 1,701 workspace tests and strict verification gates passed.

## Keen Mind class training recall - 2026-12-22

Attended-class memories now show the training points earned at that class
and the feature learned when the threshold was reached. The trace checks
recorded progress and the character's learned feature. The journal resolves
the subject and feature through the campaign definitions.

The Academy training test covers the first class's 3/5 points and the second
class's Metamorph Magic unlock after resume. Existing saves need no new fields.

Run `./scripts/prepare-keen-mind-hints-playtest.ps1 -Destination target/keen-training-playtest`
and play that pack. From the map, press W and confirm a one-hour wait.
Open School with K, select Metamorphosis I, and attend. Open the journal
with l and press Left for Memories. It shows 3/5 training points.
Wait another 30 minutes, attend Metamorphosis II, and return to Memories.
It shows the learned feature after resume. All 1,701 workspace tests and
strict verification gates passed.

## Keen Mind class cohort points - 2026-12-22

Attended-class memories now include the cohort name, signed point change, and
original reason from the attributed ledger entry. The trace checks the
session, event sequence, and day. Focused tests cover missing and forged
entries and the terminal journal after save restoration. No save fields change.

For the isolated playtest, prepare a Keen Mind character using
`./scripts/prepare-keen-mind-hints-playtest.ps1 -Destination target/keen-points-playtest`.
Play the copy, open School with K, and attend Charms practice. Open Journal
with l and move to Memories to see Ember's +5 points and the reason. Quit and
resume to verify the entry.

The isolated terminal run attended Charms practice and resumed with Ember's
+5 points and original reason visible in Memories. All 1,701 workspace tests
and strict verification gates passed.

## True Alchemist natural aging - 2026-12-22

Wands & Wizards PDF page 19 gives True Alchemist a natural aging rate of one
year per decade. Both catalogs now grant the typed effect. The clock retains
tenths of an aging minute across saves and rate changes. Existing saves default
the new fraction to zero. Age immunity takes precedence.

The focused tests cover feature selection, fractional accumulation, replay,
old-save defaults, and exact Academy predecessor fingerprints. The unique Stone,
Elixir, and natural-cause mortality remain open.

All 1,707 workspace tests and strict verification gates passed. The isolated
terminal fixture starts one aging minute before the next birthday with the
feature active. Two five-minute waits, separated by a save and resume, moved
the sheet from age 20 to 21. The fixture activates the feature directly.
Use ./scripts/prepare-true-alchemist-playtest.ps1 with a fresh destination
to repeat the check. Open the map, choose a five-minute wait, and inspect the
character sheet. Quit and resume, then repeat the wait and inspect the sheet.


## 2024 Wizard Spell Mastery - 2026-12-22

Phase 5.2 now grants one level-one and one level-two action spell at Wizard
level 18. Both are always prepared and can be cast at their base levels without
a slot. Exact 0.1.29 saves migrate to ruleset 0.1.30 and can recover the
selections through Pending Choices. The terminal regression covers selection,
replay, repeated casts, preparation, and resume. A separate level-up regression
uses synthetic spells to cover selection of a newly learned spell. The
long-rest exchange and a larger spell catalog for natural level-18 progression
remain open.

## 2024 Wizard Spell Mastery exchanges - 2026-12-22

Phase 5.2 now exchanges one mastered spell for a known same-level action spell
at the end of a long rest. Cantrip exchanges can be staged in the same rest.
The terminal and transcript interfaces expose the choices. Replay validates the
whole batch, and a regression checks cancellation, combined exchanges, and
save resume. Ruleset 0.1.31 accepts exact 0.1.30 saves. Natural level-18
progression still needs a larger spell catalog.

## 2024 Wizard Signature Spells - 2026-12-22

Phase 5.2 now grants two level-three spells at Wizard level 20. Each remains
prepared and has one slot-free cast per short or long rest. The regression
covers selection from a level-up, recovery from exact predecessor saves,
casting, rest recovery, and resume. Ruleset 0.1.32 accepts exact 0.1.31 saves.

The isolated terminal fixture selected Fireball and Lightning Bolt and showed
both prepared after resume. Natural level-20 progression still needs more
spell content.

All 1,715 workspace tests and strict verification gates passed.
The terminal transcript selected both spells
and confirmed them after resume.

## 2024 Wizard Dispel Magic - 2026-12-22

Phase 5.2 now resolves each modeled ongoing spell on a creature within 120 feet.
Higher-level spells receive independent ability checks. Replay verifies the
complete ordered result, and Foresight can replace one check. Ruleset 0.1.33
accepts exact 0.1.32 saves.

The isolated terminal run cast Mage Armor and Blur, then removed both with
Dispel Magic. Object and independent magical-effect targets remain open.

## 2014 Wizard Dispel Magic - 2026-12-22

Phase 5.2 adds the 2014 spell to the standalone and embedded Wizard catalogs.
The shared effect checks each higher-level spell separately and validates
the ordered results on replay. Ruleset 0.1.38 accepts exact 0.1.37 saves.

The isolated terminal transcript removed Mage Armor and Blur and confirmed
the result after resume. Object and independent magical-effect targets remain
open for both editions.

All 1,721 workspace tests and strict verification gates passed.

## Wound-Cleaning Potion - 2026-12-22

Reviewed the Wands & Wizards source's potion description, brewing rules, and
formula table. The source gives ten doses and stabilization at zero hit points.
The Academy recipe uses Star Grass, Vervain Infusion, Staghorn Mushroom, and
Spirit of Myrrh. All three assessed qualities stabilize the target.

The isolated terminal playtest brewed the potion, applied one dose to a
prepared downed opponent, and resumed with nine doses. Core tests cover range,
rejection, identity, and replay. The save test checks the exact .228
fingerprints and preserves sold-out stock. The Star Grass Salve formula remains
open for source confirmation.

All 1,724 workspace tests, formatting, locked checks, strict Clippy,
strict pack validation, and doctor commands passed. Current Academy
ruleset and campaign fingerprints are
`062500d607b44266ece84e29a2eb4ac65a9762fa71b42a9bf7323fccafb06d02` /
`acc38020869d177596cccb657dbd5f6263542f78773299ad0d16f55ceb1c3f6c`.

## Wiggenweld Potion - 2026-12-22

Reviewed the Wands & Wizards potion description and Appendix A formula.
Wiggentree Bark, Honeywater, and Powdered Asphodel Root produce the potion.
The source identifies it as a remedy for magical sleep and gives no HP
restoration amount. The Academy uses the existing quality matrix.

A terminal playtest brewed the potion, cast Stupefy on the humanoid recovery
partner, and removed the condition with one dose. The core replay test covers
spell provenance, range, and altered events. The save test checks exact .229
fingerprints and preserves sold-out stock. The current target model covers
one nearby opponent. Other allies and spell-free sleep remain open.

All 1,728 workspace tests and strict verification gates passed. Current
Academy ruleset and campaign fingerprints are
`a2286bd647b94ae9d6dbbe21bad051d85c7ca82c9b57da7f515389f4194ef717` /
`6ed14853c4ee0a77afe377e4df3896794d7561ef5b6f75f9f1b4eb2a53d81088`.


## Fire Protection Potion - 2026-12-22

The Wands & Wizards description gives one hour of fire resistance. Appendix A
lists Bursting Mushroom, Powdered Wartcap, and Vial of Salamander Blood.
The Academy uses its existing instant brewing and quality rules.

The terminal playthrough brewed and used a dose and resumed with the effect
active. Core tests cover typed resistance, expiry, and altered replay events.
Content tests cover missing conditions and zero duration. The save test
checks the exact .230 fingerprints and preserves existing stock.

All 1,733 workspace tests and strict verification gates passed. Current
Academy ruleset and campaign fingerprints are
`e728c7cdbbbc5dc57c03a756975491f868c6ebb00f0bedc5d40cbd2fe053d238` /
`607472e3e5ce11f00c21cf6a84ebbb69359bba9fba88b225a7fc56b0b09c12d9`.


## Memory Potion - 2026-12-22

The Wands & Wizards description grants ten minutes of advantage on
Intelligence (Herbology), Intelligence (History of Magic), and Intelligence
(Muggle Studies) checks. Appendix A lists Galanthus Nivalis, Sneezewort,
and a Jobberknoll Feather.

The Academy uses its existing instant brewing and quality rules. The terminal
route brews, travels, drinks, and takes the Charms Assessment. The source also
restores lost memories. Reversible memory loss remains open.

All 1,737 workspace tests and strict verification gates passed. Current
Academy ruleset and campaign fingerprints are
`962ce3fd3e44543a257ecbf1ba45d30996987b5f369522c73003e7b9cc8cfed6` /
`e120360a2ed83266a4a0ea6482a911a829510106b20b7889f9d720ace3944513`.


## Draught of Peace - 2026-12-22

The Wands & Wizards description removes charm and fear and grants advantage on
saves against them for one hour. Appendix A lists a Porcupine Quill, Powdered
Moonstone, and Syrup of Hellebore.

The isolated terminal route brews and uses the potion with a prepared fear
condition. Core tests cover matching condition removal, save advantage, and
replay. Temporary indifference and the possible return of suppressed
conditions remain open.

All 1,741 workspace tests and strict verification gates passed. Current
Academy ruleset and campaign fingerprints are
`009ebed16abe850cfcc1f7f5776dfa0684f2c68e07fb64cff832088a4a127f51` /
`b84ba7996ef1550adcfb8e66f3afadb04f70b4755291fb1716160ff39e3dfb08`.

## Strengthening Solution - 2026-12-22

Wands & Wizards PDF page 48 sets Strength to 21 for one hour when the
current score is lower. Appendix A lists Re'em Blood, Fanged Geranium Fangs,
and Salamander Blood. The Academy formula follows the existing instant
brewing and quality rules.

Core tests cover the effective score, source preservation, world and duel
conditions, expiry, replay, and a dose with no effect. The terminal route
brews the potion, uses it, and resumes with Strength 21.

All 1,746 workspace tests and strict verification gates passed. Current
Academy ruleset and campaign fingerprints are
`41bacc54ff76870914d912bd3761c983dc2b0a962695ca19792c7987d5649cfa` /
`339a22ca2309e8e9d4360cf7ac76b14b86c2535e0ef03efd7ebd3cc2bf65f775`.

## Befuddlement Draught review - 2026-12-22

Wands & Wizards PDF page 44 gives one hour of disadvantage on Intelligence
and Wisdom checks and advantage on saves against fear except Dementor fear.
Appendix A, page 92, lists lovage, scurvy grass, and sneezewort.

The isolated terminal route brews, uses, resumes, and opens the Charms
Assessment. Tests cover condition targeting, expiry, fear-save exceptions,
and exact Academy .234 save migration. Specialized casting checks outside
the shared check paths remain open.

All 1,750 workspace tests and strict verification gates passed. Academy
ruleset and campaign fingerprints are
`a44d8b2c5490c4500168345cb089d64192f98043532bc352aac1ce3a83b81690` /
`9aa401bf19c52b4e233ede81365aa7b5b302880c570a519dc64c4f698a320d64`.

## Elixir to Induce Euphoria review - 2026-12-22

Wands & Wizards PDF page 44 grants psychic resistance and disadvantage on
Stealth, Intimidation, and Deception for one hour. Appendix A, page 91,
lists peppermint, shrivelfigs, wormwood infusion, and a porcupine quill.

The isolated terminal route brews and uses the elixir, resumes, and checks
Deception. Core tests cover the active target, matching ability and skill,
damage type, and expiry. The exact Academy .235 save upgrade preserves stock.

All 1,754 workspace tests and strict verification gates passed. Academy
ruleset and campaign fingerprints are
`48bbd2e9fa543b9621556c1832f79ceec67b80f71f3eb16503880aa187a11599` /
`caf589ebe0c644f0065b8598df9eae4a88e15831fac9507971485db1881df3be`.

## Befuddlement and dispel checks review - 2026-12-22

The Wands & Wizards draught disadvantages Intelligence and Wisdom checks.
Higher-level dispels now apply the caster's configured ability, active
conditions, armor impairment, and exhaustion. Replay validates the dice and
handles one stored Foresight roll across multiple dispels.

The isolated terminal route cast Finite Incantatem with disadvantage and
resumed the duel. All 1,757 workspace tests, formatting, locked checks, strict
Clippy, and the source-pack validation gates passed. No save fields changed.

## Keen Mind visual observations - 2026-12-22

Guide 07's Keen Mind recall now includes visible observations made through
authored scene choices. The journal retains the description and vision mode
recorded at the time. It omits unseen subjects and uses the latest observation
per scene and subject. The source lists Keen Mind on Wands & Wizards page 55;
the existing typed recall feature controls access. No save fields change.

The focused core test covers deduplication, hidden and mismatched observations,
the recall window, feature gating, and a save round-trip. The terminal regression
checks darkvision, ordinary sight, feature-free controls, and resume.

The isolated Lumos route displayed the nearby marker in Memories after quit
and resume. All 1,759 workspace tests, formatting, locked checks, strict
Clippy, and the source-pack validation gates passed.

## Keen Mind inspected auras - 2026-12-22

Guide 07's recall now includes the name and school of a visible aura personally
inspected while the sense was active. The journal uses the recorded sense and
inspection, excludes hidden or uninspected sources, and retains the latest
inspection per scene and source. No save fields change.

Focused tests cover feature gating, expiry, hidden sources, ended senses, and
save restoration. The Academy terminal route inspects the stair lantern and
ends the sense before checking Memories and resuming.

All 1,763 workspace tests, formatting, locked checks, strict Clippy, strict
pack validation, and campaign doctors passed.

## Character model modularization - 2026-12-22

Character grants, ability adjustments, formula evaluation, and derived sheets
now have separate modules. The existing public APIs and save schema remain
unchanged. The isolated Academy sheet and resume passed alongside all 1,765
workspace tests and the strict verification gates.

## State schema modularization - 2026-12-22

Session state, scene definitions, and the event schema have separate modules.
The event variants retain their existing serialization. All 1,765 workspace
tests and strict gates passed, including the isolated duel and save resume.

## Terminal rendering modularization - 2026-12-22

Character sheet and combat rendering now use focused modules. The interactive
terminal displayed the sheet and returned to the saved duel. All 1,765 workspace
tests and strict verification gates passed.

## Saving-throw modularization - 2026-12-22

Spell saves and shared check modifiers now have separate engine modules. The
isolated dispel route and resume passed alongside all 1,765 workspace tests and
the strict verification gates.
## Draught of Peace antidote review - 2026-12-23

Wands & Wizards identifies the Draught as an antidote to Elixir to Induce
Euphoria. The ruleset removes that condition and prevents its reapplication
for the duration of the Draught. Other conditions remain unchanged.

The isolated terminal route brewed both potions and confirmed the blocked
dose. Tests cover replay, expiry, and exact Academy .236 save migration.
Formatting, locked checks, strict Clippy, all 1,770 workspace tests, strict
content validation, and campaign doctors passed. The Academy ruleset and
campaign fingerprints are
`856b0fd379cff6d7f7826f218e8829b7cc1cc934fad0fed7e58cbc321d06fb31` /
`3e9318e150bda5c595d961115958acca5dc1b3bd37cf28b71f520ed8a13a421b`.

## Inventory and runtime modularization review - 2026-12-23

Reviewed the inventory, companion planning, combat, level-up, regional, rest,
spell-targeting, and terminal-routing boundaries. Public names, save schemas,
and the precedence of overlapping UI actions remain unchanged.

Formatting, locked checks, strict Clippy, all 1,770 workspace tests, strict
pack validation, and campaign doctors passed. An isolated interactive session
opened and closed the character sheet, crafting, inventory, and spellbook,
then exited cleanly. The production-file audit remains active.

## Wit-Sharpening Potion review - 2026-12-23

Reviewed the Wands & Wizards source on PDF pages 48 and 92. The potion
raises Intelligence and Wisdom to at least 20 for one hour and counters
Befuddlement Draught. The rules retain higher scores and remove active
Befuddlement even when both scores already meet the minimum.

Other source-listed antidote targets remain open until their effects are
modeled. The Academy route covers brewing, use, and resume. Exact .237 save
migration preserves existing stock and adds missing ingredients.

Formatting, locked checks, strict Clippy, all 1,774 workspace tests, strict
pack validation, and campaign doctors passed. The interactive terminal
brewed and used the potion, removed one condition, displayed the active
potion on the character sheet, and exited cleanly.

Academy .238 ruleset and campaign fingerprints are
`26e04ecf287c16e5653594d7e0b588ccef1aefed8cc775f17892bc5985f50c81` /
`c863a1e7ddafc1fa27546e02a1c5254ac2808d3dc856e08de75a644250640c70`.

## Spell resolution modularization review - 2026-12-23

Separated spell requirements, targeted and area resolution, crafting commands,
and scene checks. No content, save format, or public interface changed.
Formatting, locked checks, strict Clippy, all 1,774 workspace tests, strict
validation, and campaign doctors passed. The isolated Finite Incantatem
terminal route recorded disadvantage and resumed the duel successfully.

## Baruffio's Brain Elixir review - 2026-12-23

Wands & Wizards PDF page 43 supplies the Intelligence check advantage and
Befuddlement antidote. The recipe appendix supplies no formula for the elixir,
so the Academy offers a finished dose. Other antidote targets remain open.

The isolated terminal route purchased and used the elixir, removed Befuddlement,
rolled an Intelligence investigation with advantage, and resumed the character
sheet. Tests cover cancellation, expiry, invalid references, and the exact
Academy .238 save upgrade with sold-out stock preserved.

Academy .239 ruleset and campaign fingerprints are
`88f7c87111319bf21c33966e1ca948b2fa66a135c711a22e7f961e956701c9ec` /
`db5aaf2d8b6268d5eea40e243c5c072421601c23274420dcd04e40b7c113dd1a`.

Formatting, locked checks, strict Clippy, all 1,778 workspace tests, strict
pack validation, and campaign doctors passed.

## Combat and spell resolution modularization - 2026-12-23

Split combat actions and their immediate checks, spell damage and effect
planning, and scene, quest, school, class, and transformation workflows.
The action resolvers retain event order and the existing public and save
interfaces. The production-file review remains active.

Formatting, locked checks, strict Clippy, all 1,778 workspace tests, strict
pack validation, and campaign doctors passed. The isolated Finite Incantatem
terminal route recorded disadvantage and resumed the duel.

## Infirma Cerebra antidote review - 2026-12-23

Wands & Wizards PDF pages 43 and 48 list Infirma Cerebra as an antidote
target for Baruffio's Brain Elixir and Wit-Sharpening Potion. The drinker
removes the matching active condition while the original spell event
retains its provenance. The source gives no lasting immunity to the spell.

Formatting, locked checks, strict Clippy, all 1,781 workspace tests, strict
pack validation, and campaign doctors passed. Both isolated terminal routes
removed Infirma Cerebra and resumed with the potion active. The exact
Academy .239 save upgrade preserves existing stock.

Academy .240 ruleset and campaign fingerprints are
`671cf9c5e5e1889e61cbd762301d93b47cb6422d51244dec667eb67f282d16c8` /
`cd3176659ff7fa12d533959714a6e0328e12b616b57609d460ce0fd10c7e7670`.

## Engine workflow modularization - 2026-12-23

Separate the engine's casting, condition, inventory, journey, and tactical
workflows. Preserve event order, public interfaces, and saved representations.
The production-file review remains active.

Formatting, locked checks, strict Clippy, all 1,781 workspace tests, strict
pack validation, and campaign doctors passed. The isolated Finite Incantatem
terminal route recorded disadvantage and resumed the duel.

## Engine methods and command routing - 2026-12-23

Separate engine previews and shared rule workflows. Route commands through
focused handlers while preserving the original early-return behavior and
event postprocessing. Public interfaces and saves remain unchanged.

Formatting, locked checks, strict Clippy, all 1,781 workspace tests, strict
pack validation, and campaign doctors passed. The isolated Finite Incantatem
terminal route recorded disadvantage and resumed the duel.

## Beautification Potion review - 2026-12-23

Wands & Wizards PDF page 43 specifies a ten-minute appearance change and a d4
for Charisma checks using Deception, Performance, or Persuasion. Both catalogs
use typed condition bonuses. The source gives no brewing formula, so the
Academy sells a finished dose at a campaign-authored price.

Formatting, locked checks, strict Clippy, all 1,786 workspace tests, strict
pack validation, and campaign doctors passed. The isolated terminal route
rolled 18 + 2 + 2 for Deception and resumed with the potion active.
The exact Academy .240 upgrade preserves existing stock.

Academy .241 ruleset and campaign fingerprints are
`8db5fe6988f45d368a262ebf20da1e9e3878781bbe9687a8b9eacbbc18741868` /
`44f0acb4e6490a90238d9fad2ae10557ee5879a7d556a681bd734c0dc602536c`.

## Content effect validation split - 2026-12-23

The content validator now separates passive, check, spell, combat, travel,
and grant effects. The exhaustive router preserves the original diagnostic
checks and sibling-effect references.

Formatting, locked checks, strict Clippy, all 1,786 workspace tests, strict
pack validation, and campaign doctors passed. The isolated Beautification
Potion Deception and resume route passed after the split.

## 2024 Fighting Style feats - 2026-12-23

SRD 5.2.1 supplies four Fighting Style feats. Both 2024 catalogs record the
choices and use typed effects. Great Weapon Fighting preserves raw rolls and
applies a minimum to each qualifying weapon damage die. Replay checks the
adjusted total. The isolated terminal route rolled 2 and 2 and dealt 6 damage.
Fighter entry remains gated on weapon mastery and style replacement. Versatile
grips and additional damage dice still need coverage.

## Character creation UI split - 2026-12-23

The TUI separates creation options, events, confirmation, and ability controls.
The public methods and save representation remain unchanged. The production
file review continues across the workspace.

Formatting, locked checks, strict Clippy, all 1,791 workspace tests, strict
pack validation, and campaign doctors passed. The isolated creation route
resumed at Wizard Skills after four choices.

## Companion rules split - 2026-12-23

Separate companion definitions, conversations, planning, and event application
while preserving the public models and replay behavior. The production-file
review remains active.

## Combat model split - 2026-12-23

Move encounter setup and targeting, persistent combat areas, and active duel
state into focused core modules. Preserve the public combat facade, serialized
models, and replay behavior. The production-file review remains active.

Formatting, locked workspace checks, strict Clippy, 1,791 passing tests, strict
Academy and Wands & Wizards validation, and the Academy campaign doctor passed.
All 107 terminal transcript playthroughs passed.

## 2024 versatile weapon follow-up - 2026-12-23

Versatile weapon profiles now record separate one-hand and two-hand damage
dice. The attack event records the selected grip, rejects a shield or offhand
weapon in the second hand, and replay verifies the damage derived from that
grip. Great Weapon Fighting applies its minimum to the selected weapon dice,
including critical dice. Weapon-specific bonus damage dice remain open until
those weapon features are modeled. Ruleset 0.1.35 and Wizard campaign 0.1.4
accept the exact 0.1.34 / 0.1.3 predecessor; the save schema is unchanged.

Formatting, locked workspace check, strict Clippy, all 1,793 workspace tests,
strict Academy, Wands & Wizards, and 2024 ruleset/campaign validation, and both
campaign doctors passed. The isolated terminal playtest used the Longsword's
d10 two-hand and d8 one-hand profiles, then resumed the saved duel.

## Specialized casting check audit - 2026-12-28

The standalone and embedded Wands & Wizards catalogs define check advantage
for Intelligence under Baruffio's Brain Elixir and check disadvantage for
Intelligence and Wisdom under Befuddlement Draught. The higher-level dispel
resolver and Langlock's verbal interruption use the shared casting-check
parameters; replay validates the same ability, modifiers, roll mode, and
Foresight use. A source and call-site audit found no other current specialized
spell check affected by these catalog rules. Depulso uses a Strength
(Athletics) contest, and neither W&W profile defines a Strength check modifier
for these conditions.

Focused core casting-check regressions (5), multi-dispel Foresight/replay (1),
and the TUI Langlock regression passed. Strict standalone W&W validation
reported 0 warnings and 0 errors. The isolated 120x30 terminal route cast
Finite Incantatem twice while Befuddlement was active, then quit and resumed at
round 3 with both conditions and the reduced second-level slot count preserved.
No implementation, content, or save schema changed in this audit.

## 2014 Great Weapon Fighting choice flow - 2026-12-28

Phase 5.2 now previews the weapon strike against a cloned random stream and
lets the player choose each eligible low damage die before resolving the
strike. The selected die mask is recorded in the combat action; the core
rejects invalid selections and replay verifies each chosen replacement roll.
The transient chooser does not add persistent TUI state to saves. The legacy
automatic reroll action remains available for existing event streams.

The isolated terminal playthrough showed the seeded `[1, 6]` damage dice,
rerolled the selected die once, and resumed with the resolved damage and round
intact. Focused chooser and core replay regressions passed. Formatting, locked
workspace check, strict Clippy, the all-feature workspace test suite, strict
Academy and 2014/2024 SRD validation, and Academy doctor all passed. No save
migration was required.

## 2024 Fighter style replacement - 2026-12-23

SRD 5.2.1 allows a Fighter to replace its Fighting Style feat when gaining a
Fighter level. The 2024 progression exposes one optional replacement at levels
2–20. Core replacement removes only a style's uniquely sourced, reversible
runtime feature effects; content validation rejects replacement categories
with stored grants or shared feature ownership. The TUI lets the player keep
the current style or choose an alternative. Fighter entry remains gated on
weapon mastery.

The 0.1.35 / 0.1.4 published ruleset and campaign fingerprints are retained for
save migration to 0.1.36 / 0.1.5. The save schema is unchanged. Focused core,
content, migration, and terminal workflow tests cover replacement and replay.

The isolated terminal playtest prepared from the Wizard save fixture starts as
a level-one Fighter with Defense. Press `u`, choose Archery, press
Tab for Review, then Enter. The level-up succeeded, Defense was removed,
Archery was active, and the schema-11 save resumed under the `.36` / `.1.5`
fingerprints. `doctor` reported `ok`.

Formatting, locked workspace check, strict Clippy, and all 1,802 workspace
tests passed (3 ignored). Strict Academy, Wands & Wizards, 2014 SRD, 2024 SRD,
and Glass Observatory validation reported 0 warnings and 0 errors. Academy and
Glass Observatory doctors passed. The source rule is in the [SRD 5.2.1
Fighter section](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=47).

## 2024 weapon mastery choices, Graze, and Sap - 2026-12-28

The 2024 SRD catalogs now contain six typed Weapon Mastery choices and Fighter
progression of three choices at level 1, then one each at levels 4, 10, and 16.
Content validation requires each option to reference a unique item with a
mastery property. The long-rest flow exchanges one selected weapon and retains
the others. Core combat resolves Graze on a miss with only the nonnegative
attack ability modifier; replay checks the selected weapon and result. Sap
applies Disadvantage to the target's next attack after a hit; replay validates
the authored condition and the terminal enemy roll. Cleave, Nick, Push, Slow,
Topple, and Vex remain open, and 2024 Fighter entry stays gated. Source pages
are [47](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=47),
[90](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=90),
and [91](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=91).

Ruleset `0.1.38` and campaign `0.1.7` retain exact `0.1.37` / `0.1.6` migration
support without a save schema change. Focused core Sap replay, content
validation, TUI resume/action-list, and migration regressions pass. The
isolated terminal playtest selected Weapon Strike from the scrollable Actions
list, hit for 6, confirmed the Practice Echo's next attack used Disadvantage,
and resumed at round two. `doctor` reported `ok` with ruleset fingerprint
`26f7348e1d0f122fadd67db45413c04ef26cfe80a153d9c5f181ef1a89b985c3` and
campaign fingerprint
`ac8d4ad1b9cd25d828fe1137a89ebab70b42589c7c6930227d8fcbb521ba8a51`.
Formatting, locked workspace check, strict Clippy, the full all-features
workspace suite, strict 2014/2024 SRD and W&W ruleset validation, strict
Academy and 2024 Wizard campaign validation, and both campaign doctors pass.
See the [Phase 5.2 tasklist](tasklists/phase-05.2.md), the [weapon mastery
implementation](phase-05.2-ruleset-and-character-platform.md#2024-weapon-mastery-choices-graze-sap-and-slow),
and the [generic character Sap playtest](guide-05f-generic-character-playtest.md#2024-sap-weapon-mastery-combat-run).

## 2024 Slow weapon mastery - 2026-12-28

Both 2024 catalogs now provide the typed 10-foot Speed reduction condition for
Slow. Core applies it after positive damage from a selected, equipped Slow
weapon and replay verifies the attack, slot, target, damage, and condition.
The enemy movement test proves 30 feet to 10 feet with Slow and 30 feet to 5
feet without the selected mastery. Zero damage and defeated targets do not
receive the effect. The content regression rejects a missing Slow condition.

The ruleset is `0.1.39`, the Wizard campaign is `0.1.8`, and exact `0.1.38` /
`0.1.7` saves migrate without changing schema 11. `doctor` reports `ok` with
current ruleset fingerprint
`8100f74dd85d9974fe5390c8f427a70522b0f6a239e1deffa6d67ce566c5ac4d` and
campaign fingerprint
`da5722cb804c0dfb66a9c0bc98add6c126bff9a8697e500b24192555c059b959`.

The isolated playtest fixture passes strict validation and doctor. The TUI
resume regression offers Weapon Strike, dispatches the Longbow hit, verifies
the 30-to-10-foot movement, persists the save, and reloads at round two with
the Slow event intact. Formatting, locked workspace check, strict Clippy, the
full all-features workspace suite, strict 2014/2024 SRD and W&W ruleset
validation, strict Academy and 2024 Wizard campaign validation, and both
campaign doctors pass. The manual controls remain in the [Slow terminal
playtest](guide-05f-generic-character-playtest.md#2024-slow-weapon-mastery-combat-run).
Five mastery properties remain open; Fighter entry remains gated.

## 2024 Vex weapon mastery - 2026-12-28

Both 2024 catalogs now define the typed next-attack Advantage condition for
Vex. A selected, equipped Vex weapon applies it only after a hit deals positive
damage to a living opponent. The next attack consumes the condition on either
a hit or a miss, and a new qualifying hit refreshes it. Extra Attacks in the
same Attack action see the condition immediately. Replay checks the declared
weapon attack, selected weapon, equipment slot, damage, and authored condition.
The duel currently has one opponent, so its target scope is limited to that
opponent.

Ruleset `0.1.40` and campaign `0.1.9` accept exact `0.1.39` / `0.1.8` saves;
schema 11 is unchanged. Current fingerprints are
`a3947b9f98b9e45735af98ee0c856e9c1d00f0b341ccf624a7f305151cb5722b` and
`b4c2f8df8fe2c8b24b68ec19d9b66b7fa3a8c2f920adf5f04ea6580b9418bb18`.
Focused core tests cover positive damage, same-action Advantage, and condition
consumption on a miss. Content validation rejects a missing Vex condition. The
TUI test persists the condition across save/resume and verifies the next
attack uses Advantage. The isolated Rapier terminal path and commands are in
the [Vex playtest guide](guide-05f-generic-character-playtest.md#2024-vex-weapon-mastery-combat-run).
The source rule is in the [2024 SRD mastery section, page 90](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=90).

Formatting, locked workspace check, strict Clippy, the all-features workspace
suite, strict Academy/W&W/2014 SRD/2024 SRD validation, strict 2024 Wizard
campaign validation, and Academy/Wizard doctors pass. The earlier CI snapshot
failure is covered by `3d9f8cf`; the snapshot test passes in this suite. The
suite also caught an outdated predecessor-count assertion, which now expects
40 exact 2024 SRD predecessors and passes its focused regression. Cleave,
Nick, Push, and Topple remain open; 2024 Fighter entry remains gated.

## 2024 Topple weapon mastery - 2026-12-29

Both 2024 catalogs now include the typed Prone condition required by Topple.
The selected maul triggers a Constitution save at DC 8 + Strength modifier +
proficiency bonus, and a failed save projects Prone into follow-up attacks and
the opponent response. Core replay coverage checks DC, result, slot, condition,
same-action Advantage, enemy Disadvantage, and zero damage from immunity. A
content regression rejects a ruleset without a typed Prone condition. The TUI
regression verifies the terminal action list, persisted condition, and save
resume path.

Ruleset `0.1.41` and Wizard campaign `0.1.10` accept exact `0.1.40` / `0.1.9`
saves; schema 11 is unchanged. Current fingerprints are
`5e79a5d26304bf26aa9ee7628b7f442d34a9d96d5556799b83c0cf97d8292301` and
`c4d68cf68e27a65b97be281dfb1098390187166f662148240121c1563e1007f1`. The
isolated fixture passes strict validation and doctor. The SRD's Topple rule is
documented on [page 90](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=90);
the [Topple terminal run](guide-05f-generic-character-playtest.md#2024-topple-weapon-mastery-combat-run)
records the manual steps. Cleave, Nick, and Push remain open, so Fighter entry
stays gated. Formatting, locked check, strict Clippy, and the full all-features
workspace suite pass; `accessibility_layout_snapshots` passes in that suite.
Strict 2014/2024 SRD and W&W validation, strict Academy/Wizard campaign
validation, and Academy/Wizard doctors pass. The migration regression now
accepts 41 exact 2024 predecessor ruleset fingerprints.

## 2024 Push weapon mastery - 2026-12-29

Both 2024 catalogs now provide a Greatclub with typed Push mastery. A selected
Greatclub hit moves a known Large-or-smaller opponent 10 feet away. The event
still applies when damage is zero; unknown-size and Huge-or-larger targets are
not moved. Replay verifies the weapon, slot, selected mastery, hit, target size,
and authored distance change. The combat state projection updates follow-up
weapon reach and the opponent's response.

Ruleset `0.1.42` and Wizard campaign `0.1.11` accept exact `.41` / `.10` saves
without a schema change. Their current fingerprints are
`013d8536a716c914b0b94a47deb6f1272c3a5913b7394df2424fef9abd517ea3` and
`b3fc04f5366f481d8d0c2abd5894c5383b4fbb78b8255b25e2151abf113a1cdd`. Core
tests cover the movement and replay rules; content validation checks the
catalog; the TUI regression preserves distance through save and resume. The
isolated playtest pack passes strict validation and doctor. Manual controls are
in the [Push terminal run](guide-05f-generic-character-playtest.md#2024-push-weapon-mastery-combat-run).

Formatting, locked check, strict Clippy, and the full all-features workspace
suite pass, including all 107 terminal transcript playthroughs and the
accessibility snapshot regression. Strict 2014/2024 SRD and W&W ruleset
validation, strict Academy/Wizard campaign validation, and both doctors pass.
Cleave and Nick remain before the 2024 Fighter gate can open.

## 2024 Nick weapon mastery - 2026-12-28

The 2024 SRD 5.2.1 defines Nick on page 90: the Light property's extra attack
can occur as part of the Attack action, and the wielder cannot make that extra
attack more than once per turn. Both bundled 2024 catalogs now include a
Sickle with typed Light and Nick metadata. Validation requires Nick weapons to
be Light melee weapons.

The engine keeps the existing `CombatOffhandAttackStarted` event. Replay uses
the selected and equipped Nick offhand weapon to avoid spending a Bonus Action;
other Light offhand attacks continue to spend it. Core tests cover the two
attacks, replay, rejection of an unselected Nick weapon, and availability after
the Bonus Action is spent. A content regression checks invalid Nick profiles.
The terminal test confirms the action list, resolves both player attacks, and
saves/resumes the event log. The isolated playtest pack passes strict campaign
validation and doctor.

Ruleset `.43` / Wizard campaign `.12` accept exact `.42` / `.11` fingerprints
without changing save schema 11. The 2024 Fighter gate remains closed because
Cleave requires multi-opponent combat. Source: [2024 SRD 5.2.1, Nick mastery](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=90).

Formatting, locked workspace check, strict Clippy, and the full all-features
workspace suite pass. The suite reports 572 unit tests and 107 transcript
playthroughs passing, plus the accessibility snapshot test. Strict 2014/2024
SRD and W&W ruleset validation, strict Academy/Wizard campaign validation, and
both doctors pass. The isolated Nick campaign also passes strict validation
and doctor.

## 2014 Two-Weapon Fighting prompt follow-up - 2026-12-28

The optional offhand bonus attack now follows resolution of the main Light
weapon Attack. The player can take the attack or end the turn, and the pending
choice survives save/resume with schema 11 unchanged. Keyboard selection was
initially rejected by the pending-choice command gate; allowing previous/next
choice commands fixes the stale-selection path while unrelated actions remain
blocked. Core tests cover event replay, bonus-action use, decline, invalid
actions, navigation, and legacy snapshots. A TUI regression selects the main
attack and the resumed offhand choice through terminal choice navigation. The
isolated 2014 Wizard fixture passes strict validation and doctor. The guide
records the manual attack and decline routes. Thrown weapon selection and item
recovery remain open.

`cargo fmt --all`, locked workspace check, strict Clippy, and the complete
all-features test suite pass, including 107 transcript playthroughs. Strict
Academy and W&W validation and the Academy doctor pass. The accessible layout
snapshot regression is included in the passing suite.

## Phase 6 Veela Charm live Academy review - 2026-12-28

Verified the previously open target check in a disposable Academy `.225` /
embedded W&W `.241` copy. Strict validation reported 20 scenes and no warnings
or errors; doctor passed with save schema 11. In the interactive transcript
terminal, the visible, attracted hostile Humanoid at 30 feet rolled Wisdom
with Advantage: 18 kept, 6 discarded, modifier -20, total -2 against DC 10.
The synthetic modifier exists only in the disposable save and guarantees the
failed branch. The Charm use changed from 1 to 0 and the target received the
600-round condition. It moved to 5 feet without an attack; the round advanced.
After quit and resume, the condition remained at 599 rounds and the Charm
action was absent. The production pack and saves were untouched. The focused
core test `veela_charm_uses_hostile_save_advantage_ends_on_harm_and_replays`
passes. Social follow-up and the non-duel one-hour timer remain unsupported.

## 2014 thrown weapon choices and recovery — 2026-12-29

Added typed Javelin (30/120 feet) and Handaxe (20/60 feet) profiles to the
standalone 2014 SRD and Wizard campaign. Throw and recovery events replay-check
range, equipment, item identity, and pickup distance. A thrown weapon is dropped
on hit or miss, including lethal hits; a player-owned item can be recovered
within five feet while preserving its instance ID. Protected and attuned items
cannot be thrown.

Ruleset `.39` registers exact `.38` save migration; save schema 11 remains
unchanged. Its fingerprint is `b75edce7012467cf01d331025cde60609fa349f426acaa02a1e5f6fb2b3e51fd`;
the Wizard campaign fingerprint is `ef3cb8c1704f77662662494dc0348fa400e4d0dca560d69ff91509032e9ccc3f`.
Focused core/content/TUI tests cover normal and long range, invalid catalogs,
replay, exact-instance recovery, and save/resume. Strict ruleset and campaign
validation report no warnings or errors, and doctor reports `ok`.

The isolated transcript run threw the Javelin at 30 feet, dealt 4 damage, and
closed the Echo to 5 feet. After the Echo missed, pickup restored instance 1;
the action disappeared. Quit and resume showed the Javelin in the character
sheet inventory and no weapon equipped. Exact `.38` migration and the focused
TUI save/resume regression pass. `cargo fmt --all`, locked workspace check,
strict all-target/all-feature Clippy, and the locked all-features workspace
test suite pass. The suite includes the accessibility snapshot regression and
107 transcript playthroughs. Strict 2014 and 2024 SRD rulesets and Wizard
campaigns, Wands & Wizards, and Academy all validate with zero warnings or
errors; the 2014 Wizard, 2024 Wizard, and Academy doctors report `ok`.

## Multi-opponent Cleave design — 2026-12-29

The official 2024 SRD 5.2.1 page 90 states that Cleave is one extra melee
attack per turn after a hit, against a distinct creature within 5 feet of the
first target and within weapon reach. The extra hit omits a positive ability
modifier but retains a negative one. The current duel has one opponent, so
2024 Fighter remains gated.

The Phase 5.2 OpenSpec specifies an additional stable-ID opponent roster with
independent saved state, targeted replay, deterministic authored response
order, and per-opponent movement and attacks. Legacy primary-opponent fields
remain the compatibility path. This is a design decision only; runtime,
content validation, save/replay tests, and terminal playtest remain open.

## Additional-opponent state foundation — 2026-12-28

Implemented the first multi-opponent runtime slice for Phase 5.2. The
defaulted encounter roster has stable nonzero numeric IDs, individual combat
profiles, target facts, and authored response order. Setup and content
validation check IDs, attack data, starting positions, and saving-throw ability
references. `CombatState` initializes per-opponent HP/life state and stores
stable battlefield positions. Legacy no-roster saves decode with no additional
opponents, and new state round-trips through RON.

Focused `storyforge-core` opponent tests and the `storyforge-content`
duplicate-ID validation test pass. This does not yet implement opponent
targeting, attack/damage replay, independent response turns, a migrated content
fixture, or a playable TUI encounter. Those remain open before Cleave or 2024
Fighter can be enabled. Formatting, locked workspace check, strict Clippy, and
the all-features workspace suite pass. Strict validation passes for all three
rulesets and all bundled campaigns; the Academy and 2014/2024 Wizard doctors
report `ok`.

## Stable-ID attack and damage replay — 2026-12-29

Added optional target identity to resolved attack events. New attack events
record the target; older event logs infer the player as an enemy attack's
target and the primary opponent as a player attack's target. Damage replay
updates an added opponent by stable ID, including saved hit points and life
state, while preserving the primary opponent. Target-specific save modifiers,
armor class, creature kind, cover, and area positions use the authored
opponent definition or saved battlefield state. Exhaustion remains unsupported;
the replayable movement event awaits integration with independent response turns.

`cargo fmt --all`, locked workspace check, strict all-target/all-feature
Clippy, and `cargo test --workspace --all-features --locked` pass. The suite
includes 810 core, 342 content, and 575 TUI tests, 107 transcript playthroughs,
and the release audit. All three bundled rulesets and eleven campaigns pass
strict validation; Academy and both Wizard doctors report `ok`. The
accessibility snapshot regression passes after its existing CRLF normalization.
Response turns, a live multi-opponent fixture and fingerprint migration, and
the terminal target picker remain open; Cleave and 2024 Fighter stay gated.

## Stable-ID opponent movement replay - 2026-12-28

Added `CombatOpponentMoved` with an opponent ID and absolute prior/current
positions. Replay verifies the ID, conscious state, saved prior position, and
authored movement-speed ceiling before changing state. It then updates the
saved position and current target distance. Existing player and primary
opponent moves refresh every added opponent's distance from the player.
Four focused tests cover stable-ID selection in nonnumeric roster order, RON
round-trip, forged movement rejection, and distance refresh after legacy
movement. The updated combat state and move event survive a RON save/resume
round-trip. `cargo check --workspace --locked` passes.

No added-opponent movement action is exposed in the terminal yet. Independent
authored-order response turns, the live content fixture and fingerprint
migration, and terminal target selection remain open. Cleave and 2024 Fighter
remain gated.

## Authored-order opponent response turns - 2026-12-29

Phase 5.2 response resolution now follows the validated authored roster order
after the existing primary opponent response. Each living additional opponent
uses its stable ID for condition start/end, movement, movement saves, attack,
and damage. Speed restrictions cap movement; target-specific cover is used for
attack availability and player AC. Downed added opponents are skipped and do
not end the duel. Pending attacks persist the stable attacker ID, resolve once,
and resume at the next roster entry. `None` defaults preserve serialized
pending attacks from the primary-opponent flow. The TUI reaction prompt uses the
authored opponent name and its combat log entry records the numeric ID.

Six focused core tests cover order, movement and state replay, rejection of
damage from unknown or downed attackers, downed-member skipping, continuation
while the primary opponent is down, reaction continuation, and pending-attack
serialization. A focused TUI test checks the attack log text. Formatting,
locked workspace check, strict Clippy, and the all-features workspace suite
pass: 820 core, 342 content, 576 TUI (one ignored),
one terminal lifecycle, and 107 transcript tests, plus the release audit.
Strict Academy and Wands & Wizards validation and the Academy doctor pass. The
isolated content fixture, exact fingerprint migration, manual TUI response
playthrough, and player-facing target picker remain open; Cleave and 2024
Fighter stay gated.

## Phase 5.2 direct weapon and unarmed targeting — 2026-12-28

The Story Tab target cycle now includes direct unarmed strikes and supported
weapon strikes against living added opponents. Stable IDs follow the attack
roll and damage event; replay validates target reach, Armor Class, typed
defenses, and HP, and preserves the selected target through save/resume. A
focused TUI test covers unarmed target cycling and resume; a core test covers
weapon targeting, primary-target isolation, replay, and RON resume. Active
weapon mastery remains primary-target-only because its current event snapshots
do not carry opponent IDs. No content version or save schema changed.

All 821 core, 342 content, and 578 TUI tests pass (one TUI test ignored), along
with 107 transcript playthroughs, the terminal lifecycle check, formatting,
locked workspace check, strict Clippy, strict Academy and W&W validation, and
Academy `doctor`. A live multi-opponent content fixture, exact fingerprint
migration, manual terminal playthrough, and stable-ID mastery events remain
open; Fighter and Cleave remain gated.

## Phase 5.2 stable-ID weapon mastery targets — 2026-12-28

Sap, Slow, Vex, Topple, and Push now preserve the selected opponent ID in
their event or condition snapshot and replay that effect against the same
living target. Vex saves retain the target for Advantage; missing target data
in legacy saves and events defaults to the primary opponent. The focused core
suite verifies additional-target effects, replay equality, Vex target scoping
and consumption, plus save compatibility. Cleave and the live fixture,
fingerprint migration, and manual terminal review remain open.

All 25 focused core weapon-mastery tests pass, including the Cleave target
gate and Push after the player crosses an opponent. `cargo fmt --all
-- --check`, locked workspace check, strict all-target/all-feature workspace
Clippy, and `cargo test --workspace --all-features --locked` pass. The
workspace run includes the accessibility snapshot and 107
transcript playthroughs. Strict Academy and W&W validation and Academy doctor
also pass. The live content fixture, exact fingerprint migration, and manual
terminal encounter remain open.

## Phase 5.2 paired-echo campaign fixture — 2026-12-29

Added a separate Wizard campaign choice that starts the primary Practice Echo
and one stable-ID additional echo at signed positions +30 and -30 feet. The
content validates strictly. Campaign version 0.1.13 accepts the exact 0.1.12
fingerprint under the exact current 2024 SRD 0.1.43 ruleset and rejects unknown
predecessors; save schema 11 is unchanged. Published ruleset migration now
lands on campaign 0.1.13.

The isolated prep script and a real terminal startup show the pair choice. A
transcript playthrough starts the encounter, resolves both authored-order
responses, records the added echo's stable-ID movement and reaction, and saves
the migrated roster. Reopening the real TUI resumes on the saved reaction
prompt with Shield available. Two focused TUI tests cover authored content and
migration. Strict validation and doctor pass. The fixture/migration/response
gate is closed; Cleave and its separate extra-attack playtest remain open.

## Phase 5.2 Cleave weapon mastery — 2026-12-29

Cleave now saves the source target, selected weapon and slot, and pending
stable-ID target. Replay verifies a qualifying hit, distinct living target,
5-foot adjacency to the source target, weapon reach, and cover. The extra
attack is limited to one per round. Damage uses the ability modifier capped at
zero, preserving Strength penalties. Defaulted combat fields keep save schema
11 compatible.

The isolated Wizard playtest assigns Cleave and temporary 10-foot reach to a
copied Greatclub setup. Its strict validation and doctor pass. A transcript run
recorded the first hit and Cleave offer; resuming the saved choice resolved the
extra attack against stable ID 1. Bundled Greatclub content remains unchanged.

Formatting, locked workspace check, strict Clippy, and all-features workspace
tests pass: 829 core, 342 content, 582 TUI (one ignored), 107 transcript tests,
and the release audit. Strict Academy and all three ruleset validations pass;
Academy doctor reports `ok`. Focused core and terminal resume tests are listed
in Guide 05f. The OpenSpec and tasklist now mark this Phase 5.2 slice complete.

## Phase 5.2 Fighter creation and 2024 SRD save lineage — 2026-12-29

The standalone 2024 SRD is now `0.1.44` and records exact ruleset `0.1.43`
fingerprint `094c118ed4b7695a8b64673525cfad6eabdd29d342ad757051cd86d37dd7bbb4`
as a predecessor. The Wizard campaign stays at `0.1.13` with embedded ruleset
`0.1.43`; its older campaign fingerprint mapping is aligned with that exact
ruleset identity. Unknown campaign fingerprints are still rejected. Save
schema 11 remains current.

`cargo fmt --all -- --check`, locked workspace check, strict all-target and
all-feature Clippy, and `cargo test --workspace --all-features --locked` pass.
The suite includes 582 passing TUI unit tests, 107 transcript playthroughs,
and the accessibility snapshot. Strict Academy and Fighter campaign
validation, strict 2014, 2024, and Wands & Wizards ruleset validation, and
Academy doctor pass with no diagnostics. A line-oriented Fighter creation run
saved the package A wallet and resumed at the Observatory. The creation route
covers the modeled level-one subset; broader Fighter and SRD profile work
remains open.

## Phase 5.2 package A mastery choices — 2026-12-29

The 2024 Fighter creation category now exposes ten modeled masteries. Flail/Sap
and Javelin/Slow are selectable in both the standalone and embedded Fighter
catalogs; the Flail and Javelin are included in equipment package A. Content
tests verify each option's typed item reference matches the weapon profile's
mastery, and the terminal creation test chooses Greatsword, Flail, Javelin, and
package A.

Standalone/Fighter ruleset `.1.45` records the exact `.1.44` predecessor
fingerprint `ed805c99fee09e8a83aac15fc63c5e37268753da72161c2100e33b8bef73cf7c`.
The Wizard campaign's published predecessor map is bounds-safe for standalone
releases without a corresponding Wizard campaign release. Save schema 11
remains current. Source: [SRD 5.2.1 weapons table, page
90](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=90).

## Phase 9 encounter ally snapshot foundation — 2026-12-28

The tactical demo's final Courtyard choice starts an encounter-local partner
with stable ID, authored AC, 8 HP, and a position 5 feet from the player. Ally
HP and position persist in combat state and snapshots; allies remain separate
from social companions. The terminal combat panel displays the partner. Campaign
0.1.7 accepts the exact prior 0.1.6 content fingerprint and updates the saved
campaign version after migration. Save schema is unchanged.

Core tests cover duplicate ally IDs, positions, and save round trips. A focused
TUI render test covers the 120×36 panel. `cargo fmt --all -- --check`, locked
workspace check, strict Clippy, and the all-features workspace suite pass; all
107 terminal transcript playthroughs pass, as does the accessibility snapshot.
Strict tactical-demo validation reports zero warnings and errors. Strict
Academy and Wands & Wizards validation and Academy doctor pass. Tactical demo
doctor reports fingerprint
`e09ad6b128a2bdf91196bc9a585baef89152d5e5df6b6c42332d83155f8b5075`.

The manual Courtyard partner save/resume route remains to be played. Ally
attack targeting and the 2014 Protection reaction remain open Phase 5.2 work.

## Phase 13 accessibility snapshot newline handling — 2026-12-28

The accessibility snapshot assertion now normalizes CRLF reads to LF and drops
the snapshot file's final line terminator before comparing with Ratatui's
rendered buffer. This fixes the GitHub Actions failure where identical rows
compared unequal because the checked-out snapshot used CRLF. `cargo test
--locked -p storyforge-tui --bin storyforge-tui accessibility_layout_snapshots
-- --nocapture` passes. No runtime behavior or save content changed.

## Phase 5.2 / Phase 9 — 2014 Protection reaction — 2026-12-29

Protection is a typed atomic feature in the standalone and embedded 2014 SRD
catalogs. With a shield equipped, a reaction available, and the attacker
visible, the primary opponent pauses before attacking a conscious encounter
ally within 5 feet. Use imposes Disadvantage, spends the reaction once, and
records a replayable event. Declining preserves the original attack mode.
Pending state serializes and resumes. The d20 combination tests cover existing
Advantage, Normal, and Disadvantage.

The 2014 ruleset advances from `.1.39` to `.1.40`; the Wizard campaign advances
from `.1.0` to `.1.1` without a save schema change. Exact `.1.39` and committed
`.1.23` save fingerprints migrate, while altered fingerprints are rejected.
Published historical campaign fingerprints remain explicitly listed so the
current pack cannot synthesize a false historical predecessor.

Verification passed: focused core reaction tests (4), content validation test
(1), all 13 focused SRD migration tests, all-features workspace tests (1,902
passed, 0 failed, 3 ignored), `cargo check --workspace --locked`, and strict
Clippy. Academy campaign, Wands & Wizards ruleset, and 2014 campaign/ruleset
strict validation all report zero diagnostics; both campaign doctor checks
report `ok`.

Manual terminal route: prepare a save containing a Shield, level into Fighter,
choose Protection, equip the Shield, enter the Observatory practice circle,
cast a cantrip at Practice Echo, and use Protection when it targets the
partner. The event log records the offer and use, and the partner remains at
8 HP on the verified run. The tactical-demo Courtyard partner route still
needs its separate manual playthrough. Save/resume at the pending prompt is
covered by core tests; the exact pending-prompt manual resume was not played.
Source: [D&D Basic Rules (2014), Fighter](https://www.dndbeyond.com/sources/dnd/basic-rules-2014/classes).

## Phase 9 Courtyard partner manual save/resume — 2026-12-29

A fresh copy of tactical-demo `0.1.8` under `target/partner-route-manual-complete`
was played at 120x30. Eli Wren completed the configured Wizard creation flow
and entered the Courtyard partner drill. The terminal showed the partner at
8 HP and 5 feet; casting a cantrip advanced combat to round 2. After quitting
and reopening the same copy, the combat panel restored round 2 and the same
partner HP and position. The schema-11 save records the stable ally ID and
encounter state.

Strict campaign validation reported 0 warnings and 0 errors. Campaign doctor
passed with ruleset fingerprint
`4840c64310f9aa5f1d3c375856004096b8b301a6f2821575b7828828d01c5` and campaign
fingerprint `0afc2d558999140b440e3584754fd2e5babd72f6646dbfe07449f0a06f9f3b49`.
The isolated copy stayed under `target`; no production campaign or save was
used.

## Phase 6 Draught of Peace condition restoration — 2026-12-29

Draught of Peace now stores exact snapshots of the user's charm/fear conditions
when it suppresses them and restores each snapshot after the one-hour effect
expires. This preserves remaining rounds and source provenance, including when
the dose is used outside a duel. Suppression records serialize and replay;
legacy GameState data defaults to an empty list. Save schema 11 remains current.

The Academy campaign advances `.225` → `.226` and embedded W&W `.241` → `.242`;
standalone W&W advances `.226` → `.227`. Exact predecessor fingerprints are
registered, and altered predecessor fingerprints are rejected. Focused core
tests cover charm/fear restoration, duration, provenance, serialization, and
replay. Content validation rejects restoration metadata without removal tags.
The focused TUI migration regression verifies the published predecessor path.

Strict Academy validation reports 20 scenes with zero warnings and errors;
strict standalone W&W validation and Academy doctor pass. The isolated
terminal playthrough brewed and used the Draught, waited one hour, confirmed
Frightened returned with 60 minutes remaining, quit, and confirmed the
condition after resume. Formatting, locked workspace check, strict Clippy, and
the complete all-features workspace suite pass. Strict Academy and W&W
validation and Academy doctor report no diagnostics. The follow-up entry below
records the indifference overlay and its supported break triggers.

## Phase 6 Draught of Peace indifference — 2026-12-29

Reviewed the source-backed temporary indifference behavior and represented it
as a second timed condition beside the existing one-hour saving ward. An
incoming attack ends indifference even when it misses; positive spell damage
to the drinker and positive damage to an authored encounter ally also end it.
Tracked ally spell damage is covered. Replay validates the trigger and embeds
the exact cause event. Ending indifference does not remove the ward or its
pending restoration of suppressed charm/fear conditions. Save schema 11 stays
unchanged because both timed conditions use existing serialized gameplay
state.

The known-content gate rejects an unknown indifference condition. Core tests
cover attack, player spell damage, ally damage from attacks and spells, replay,
and preservation of the one-hour condition. The TUI reports the trigger in
the combat log. Exact Academy `.226` / embedded W&W `.242` fingerprints
`ff4c411c86f1c130e73552341377c58b5fa72afb5b84c7fdb91b93ac5f68cc86` and
`dd4637dab1547f24ef62b18da0f3da3ec79d8daf3836076e337c91ee3375732f` migrate
to Academy `.227` / embedded W&W `.243`; standalone W&W `.227` advances to
`.228`. Current doctor fingerprints are ruleset
`9bb737c86300e826a7b79edd619167f5f3da8b5602b3e52ef7ba8bf0397c5fba` and
campaign `96c77f1d6b9f804f990fcf27bd95367ea389aad9cc8c9c372d29828a294bbd16`.

The isolated transcript playthrough brewed and used the Draught, entered the
Rain Wraith practice ring, and confirmed an opponent miss ended indifference
while the ward remained at 599 rounds. Reopening the same fixture resumed at
round 2 with the ward intact and the overlay absent. Formatting, locked
workspace check, strict Clippy, and the all-features suite pass (1,924 passed,
0 failed, 3 ignored). Strict Academy validation reports 20 scenes with zero
diagnostics; W&W, D&D 2014, and D&D 2024 strict ruleset validation and Academy
doctor also pass. Doctor fingerprints are ruleset
`9bb737c86300e826a7b79edd619167f5f3da8b5602b3e52ef7ba8bf0397c5fba` and
campaign `96c77f1d6b9f804f990fcf27bd95367ea389aad9cc8c9c372d29828a294bbd16`.

## 2024 Fighter Tactical Mind — 2026-12-29

The standalone SRD and isolated Fighter ruleset are `0.1.46`. Fighter level 2
grants Tactical Mind; `T` adds a replayed d10 to the latest failed active check.
Second Wind is charged only when the adjusted check succeeds. The exact `.1.45`
ruleset predecessor is registered, and a Fighter campaign save migration test
confirms the ruleset fingerprint update with save schema 11 unchanged.

Verification passed: formatting check, locked workspace check, strict Clippy,
and the all-features workspace suite (852 core, 347 content, 588 TUI, 107
transcript tests; pre-existing ignored terminal budget tests remain ignored).
Strict Fighter campaign validation reports 5 scenes and
zero diagnostics; strict 2024 SRD validation reports 122 options and zero
diagnostics. Fighter doctor reports `ok`. Strict Academy validation reports 20
scenes with zero diagnostics, Wands & Wizards ruleset validation reports zero
diagnostics, and Academy doctor reports `ok`.

The manual level-two route used a disposable Fighter pack with a chart DC of
100. The failed active check totaled 18; Tactical Mind rolled 5 and raised it
to 23, still below the DC. Both Second Wind uses remained. After `:quit`, the
same pack resumed at the failed chart scene with the updated check and resource
count. Strict campaign validation reported zero diagnostics and Fighter doctor
reported `ok` with save schema 11. The repeatable steps are in the
[Fighter campaign README](../campaigns/srd-2024-fighter/README.md).

The old accessibility snapshot failure is already fixed by `bccf72b`; its
focused test passes on this Windows checkout.

## 2024 Fighter Action Surge — 2026-12-29

Reviewed the typed feature, class resource progression, event replay, command
gating, save defaults, TUI shortcut, and both 2024 catalog copies. Level 17
correctly adds the second resource use while command validation permits only
one use per turn. The additional-action gate rejects Magic actions before any
resource or RNG mutation. Main-action resolution defers the opponent turn;
resolving the extra action or End Turn clears the phase before continuing the
response. Exact `.1.46` ruleset migration passes and save schema 11 is unchanged.

Formatting, locked workspace check, strict Clippy, and all-features workspace
tests pass. Strict Academy/Fighter campaign checks, strict 2014/2024 SRD and
Wands & Wizards ruleset checks, and Academy/Fighter doctor checks pass. A
disposable terminal save was resumed between the main and extra action and
advanced to round 2 after one opponent response. Remaining source-defined
Fighter features and broader guide work stay open.

## Core engine command and API split - 2026-12-29

Moved shared spell request/resolution contexts to
`storyforge-core/src/engine/spell_contexts.rs`, runtime command adapters and
campaign/shop gates to `engine/command_dispatch.rs`, and the public
`GameEngine` construction and inspection API to `engine/api.rs`. `engine.rs`
now keeps the shared state facade and module wiring ahead of its grouped test
module. The move preserves public command re-exports, event order, replay
boundaries, and all saved representations; `pub(super)` limits new internal
cross-module visibility.

Verification passed after the final layout: `cargo fmt --all`, locked
workspace check, strict all-target/all-feature Clippy, and the all-feature
workspace tests (1,924 passed, 3 existing ignored). Strict Academy validation
reported 20 scenes with no diagnostics. Strict Wands & Wizards, D&D 2014, and
D&D 2024 ruleset validation reported no warnings or errors. Academy doctor
reported `ok`; all 107 transcript terminal playthroughs passed. No content,
save schema, or runtime behavior changed. Core rustdoc generation also passed
without warnings after correcting seven stale intra-doc links in replay,
spellcasting, and typed damage-rule documentation.

## Creation protocol modularization — 2026-12-29

Reviewed the creation command and event boundary. Their serializable enums now
live in `storyforge-core/src/creation/protocol.rs` with module documentation
for the replay/save protocol role. `creation.rs` re-exports both public types
at the former paths; enum variants, field names, serde representation, and
event ordering remain unchanged. Draft state, configured validation,
completion, and replay remain in their existing modules.

The focused creation tests pass (16/16). Formatting, locked workspace check,
strict all-target/all-feature Clippy, and all-feature workspace tests pass
(1,924 passed, 3 existing ignored). Strict Academy and Wands & Wizards, D&D
2014, and D&D 2024 validation report zero diagnostics; Academy doctor reports
`ok`. The full production-file audit remains open.

Core rustdoc also generated without warnings after updating the two moved
event documentation links.

The same audit reviewed the `magic.rs` and `rules.rs` roots: the magic
aggregate and dispatcher are surrounded by focused casting, profile,
validation, scaling, and replay children, while `rules.rs` is a short facade
over typed definition modules. Neither root needed another layer; their child
files remain in the wider audit.

## Campaign progress model/rule split — 2026-12-29

Moved campaign definitions, saved progress state, commands, changes, and event
payloads into `campaign_progress/models.rs`. `CampaignRules` validation and
runtime operations now live in `campaign_progress/rules.rs`; the parent keeps
the same public type re-exports and the crate-visible `condition_met` path.
Saved fields and serde/event behavior are unchanged. Focused tests verify
RON save/resume, event replay, and rejected transition no-ops.

The two focused campaign tests passed. Formatting, locked workspace check,
strict Clippy, and the all-feature suite passed (1,924 passed, 3 existing
ignored; 107 terminal transcripts). Strict Academy, Wands & Wizards, D&D 2014,
and D&D 2024 validation reported zero diagnostics, Academy doctor reported
`ok`, and core rustdoc generated without warnings.

## Shield versus Magic Missile — 2026-12-29

Shield now supports its Magic Missile reaction in both SRD profiles. A typed
incoming-spell ID constrains the trigger, while the applied condition blocks
force damage from that spell only and preserves the separate +5 AC effect.
Core eligibility and replay require a validated pending hostile spell, direct
player targeting, a ready reaction, known and prepared Shield, and a usable
slot. A mismatched spell reaction is rejected without gameplay mutation. Both
interactive and transcript reaction menus expose the choice.

Standalone/embedded 2014 rulesets are `.41`, 2024 rulesets are `.48` / `.44`,
and the Wizard campaigns are `.1.2` / `.1.14`. Exact predecessor migrations
accept the `.40` and `.43` releases while older published fingerprints remain
registered. Save schema 11 is unchanged. Focused tests cover eligibility,
spell-specific immunity, replay, rejection, content references, reaction
selection, and exact migrations.

Formatting, `cargo check --workspace --locked`, strict all-target/all-feature
Clippy, and `cargo test --workspace --all-features --locked` pass. The suite
includes the Windows accessibility snapshot and all 107 transcript
playthroughs. Both Wizard campaigns and both standalone SRD rulesets pass
strict validation with zero diagnostics; both campaign doctors report `ok`.
The reproducible 2014 terminal route selects Shield against Magic Missile,
records eight damage as immune with HP unchanged, spends a level-one slot, and
resumes in round two. Its preparation script and steps are listed in the
Phase 6 tasklist. The accessibility failure in the pasted GitHub log is
covered by the existing CRLF-normalizing snapshot implementation and its
passing regression test.

## SRD Acid Arrow attack outcomes — 2026-12-29

Implemented typed ranged-spell miss effects with optional half damage,
miss-branch upcasting, replay checks, legacy defaults, and authored opt-in
grouping for damage dice that must be rolled as one pool. Acid Arrow uses the
grouping in all standalone and embedded SRD Wizard catalogs, preserving one
roll for resistance and half-damage rounding while existing spells retain
their previous upcast ordering. The level-18 Wizard fixture excludes the new
spell from its intentionally synthetic known-spell total.

Content versions are standalone SRD `.42` / `.49`, embedded Wizard rulesets
`.42` / `.45`, and Wizard campaigns `.1.3` / `.1.15`; exact predecessor
fingerprints are retained and save schema 11 is unchanged. Seven focused core
tests cover hit/miss, odd-total half rounding, upcast scaling, delayed damage,
replay, invalid effect definitions, and compatibility defaults. Three TUI
migration tests cover exact standalone and embedded predecessors. Isolated
2014 and 2024 terminal routes both cast from the spellbook, resolve delayed
damage at the target's next turn end, and resume in round two.

Formatting, `cargo check --workspace --locked`, strict all-target/all-feature
Clippy, and `cargo test --workspace --all-features --locked` pass. The run
includes the Windows accessibility snapshot and all 107 terminal transcripts.
Strict 2014/2024 standalone and Wizard campaign validation reports zero
diagnostics; both Wizard doctor checks report `ok`. Current ruleset and
campaign fingerprints are recorded in the Phase 23 handoff.

## 2024 Wizard natural spellbook progression audit — 2026-12-29

At the time of the audit, the embedded 2024 Wizard catalog contained 24 leveled
spells plus four cantrips. Darkness and Longstrider later raised the catalog to
26 leveled spells. The class table requires 40 known leveled spells at level
18 and 44 at level 20. The existing Spell Mastery and Signature Spells
fixtures use reduced spellbooks, so they do not prove the authored catalog can
support a normal progression. Phase 5.2 requires a deterministic tier-eligible
path through both levels, capstone choices, and save/resume. The audit itself
changed only the guide and OpenSpec acceptance criteria.

## 2024 Wizard Darkness — 2026-12-30

The follow-up slice models the SRD's level-two-or-lower magical-light dispel
for authored light-emitting conditions whose affected combatant lies inside
Darkness. The application records removed conditions and replay recomputes the
snapshot. Standalone SRD `.66`, embedded Wizard ruleset `.62`, and campaign
`.32` accept exact `.65` / `.61` / `.31` predecessors. Save schema 12 is
unchanged. The source permits Darkness to dispel spell-created bright or dim
light from spells through level two when their areas overlap ([SRD 5.2.1,
Darkness, page 122](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=122)). The duel currently anchors an emitting condition to its
combatant and resolves the guaranteed-overlap case when that combatant is
inside Darkness. The deterministic core test covers in-area and outside light
sources, the level threshold, replay, and save restoration. Strict standalone
and campaign validation report zero diagnostics; campaign doctor reports
`ok`. Object-mounted light, opaque coverings, and overlap from an emitter
outside the area remain open. `cargo fmt --all`, locked workspace check, and
strict all-target/all-feature Clippy pass. The full all-feature workspace suite
passes, including 626 TUI unit tests (one ignored), all 107 terminal transcripts,
and the Windows accessibility snapshot. Strict Academy, Wands & Wizards, 2024
SRD, and Wizard campaign validation report zero warnings or errors; Academy and
Wizard doctor report `ok`.

## 2024 Wizard Longstrider — 2026-12-29

Added SRD 5.2.1 Longstrider to the standalone 2024 SRD and embedded Wizard
catalogs. Its touch-targeted condition adds 10 feet to speed for up to 600 duel
rounds. Both packs grant it to Wizard spellbooks and offer it for level-one
Spell Mastery. Exact `.1.50` standalone and `.1.46` embedded ruleset
predecessors, plus campaign `.1.16`, migrate to `.1.51`, `.1.47`, and `.1.17`;
save schema 11 is unchanged. Higher-slot extra targets remain outside the duel
model. Focused core and content tests, exact predecessor migration tests,
formatting, locked workspace check, strict Clippy, and all-feature workspace
tests passed. The Windows accessibility snapshot and all 107 terminal
transcripts passed. Strict standalone 2024 SRD and Wizard campaign validation
reported zero diagnostics; the bundled Wizard and isolated playtest doctor
checks reported `ok`. The terminal cast used one first-level slot and showed
`Longstrider (600 rounds)` before and after resume. Current fingerprints are
standalone ruleset
`54197c555b3e70488844450a7d8e6e0955f609f8032507c5446329f45e3aa421`, embedded
ruleset `60c8b1a55e819390f8ea552da23015d9d9f383581db78ee19d11684064c0228f`, and
campaign `a9bfa5b91bd41b9887e6ab5625315179ea40b69532692863d238f946e1b9968e`.

## 2024 Wizard Longstrider upcast targets — 2026-12-29

SRD 5.2.1 grants one extra creature for each slot level above 1st. The
spellbook uses Tab and Space to select legal distinct targets, and a single
second-level slot applies the timed condition to both. Replay validates each
target/effect pair before spending the slot. Save schema 12 stores extra target
IDs and defaults schema-11 cast events to one target. Standalone and embedded
rulesets advanced to `.1.52` and `.1.48`; campaign `.1.18` accepts exact `.1.17`
predecessor saves. The current standalone, embedded, and campaign fingerprints
are recorded in the Phase 23 handoff.

Focused core, content, migration, schema, and TUI save/resume tests pass. The
full all-feature suite passes, including the Windows accessibility snapshot
and all 107 transcript playthroughs. Strict 2024 SRD and Wizard campaign
validation report zero diagnostics; Academy doctor reports `ok`. In the
interactive terminal, the Practice Echo moved from 30 feet to 5, then the
second-level cast applied `Longstrider (600 rounds)` to both the Echo and Ada
while spending one slot. After quit and relaunch, both conditions and the
remaining slot count were visible. Free casts, Metamagic, ally targets, and
mixed effects remain outside this slice; natural level-20 spellbook
progression remains open.

## 2024 Wizard Grease — 2026-12-29

Added SRD 5.2.1 Grease to both 2024 catalogs and the Wizard spell grants. The
initial Dexterity save applies Prone on failure; a separate typed combat area
records one minute of difficult terrain. Condition-only area saves now pass
content validation, resolve for each tracked duel target, and replay without a
shared damage roll. The duel still does not repeat saves on entry or at turn
end. Initial spellbook and level-one Spell Mastery options include Grease.

Standalone and embedded rulesets advanced to `.1.53` and `.1.49`; the Wizard
campaign advanced to `.1.19`. Exact predecessor fingerprints are registered,
and save schema 12 is unchanged. Focused content tests validate both catalogs;
the TUI integration test forces a failed Dexterity save and checks Prone and
terrain, then saves and resumes the duel with the area active. Strict content
validation reports zero diagnostics. In the isolated terminal route the
Practice Echo succeeded on its Dexterity save; the first-level slot was spent
and the difficult-terrain area resumed with nine rounds remaining. Natural
spellbook progression still needs 13 leveled spells by level 18 and 17 by
level 20, with a tier-eligible path and capstone save/resume coverage.
Formatting, locked workspace check, strict Clippy, and all-feature workspace
tests pass, including the accessibility snapshot and 107 terminal transcripts.
Strict standalone SRD and Wizard campaign validation report zero diagnostics;
Wizard doctor reports `ok`.

## 2024 Wizard Freezing Sphere — 2026-12-29

Added SRD 5.2.1 Freezing Sphere to both 2024 catalogs and the Wizard grant.
The typed area effect places a 60-foot-radius burst within 300 feet. A
Constitution save resolves 10d6 cold damage, halved on success, with 1d6 added
for each slot level above 6. The duel models the immediate burst; the
held-globe and frozen-water options remain out of scope.

Standalone ruleset `.1.54` fingerprint:
`7f23f47118730ef90a7d9b9af6201af50aeba66243ef07c12fe648759ed7046b`.
Embedded ruleset `.1.50` fingerprint:
`381eb1952179efe1346cdbc5a89e3ec956419e7b176cecc32704c7abac1eef75`.
Campaign `.1.20` fingerprint:
`2b12aa19d5c490e9a0917afa27af5b77be61082a689b37e8562285182de9521f`.
Exact predecessor mapping tests cover standalone `.1.53`, embedded `.1.49`,
and campaign `.1.19`; save schema 12 is unchanged. Focused content, cast,
save/resume, and migration tests pass. The TUI route was played from the
isolated level-eleven fixture and resumed at the saved reaction with its sixth-
level slot spent. Strict validation and Wizard doctor pass. The natural
spellbook gate remains short 12 leveled spells at level 18 and 16 at level 20;
the missing seventh-level catalog also blocks level-twelve tier eligibility.
Formatting, locked workspace check, strict Clippy, and the all-feature
workspace suite pass, including the Windows accessibility snapshot and all 107
terminal transcripts.

## 2024 Wizard Greater Invisibility — 2026-12-29

Both 2024 SRD catalogs now grant Greater Invisibility to the Wizard. The duel
models the one-minute concentration, Advantage on the caster's attacks, and
Disadvantage on attacks against the caster. The current condition cannot model
sight-based detection or the other visibility interactions of the Invisible
condition. Content coverage validates both catalogs; a TUI integration test
checks casting, slot spending, save, and resume. The isolated terminal run
spent a fourth-level slot, retained 9 rounds after the Practice Echo response,
and resumed in round 2 with the condition active.

Standalone ruleset `.1.56`, embedded Wizard ruleset `.1.52`, and campaign
`.1.22` accept exact `.1.55`, `.1.51`, and `.1.21` predecessors. Save schema 12
is unchanged. The grant now has five cantrips and 33 leveled spells: 30 are
tier-eligible at level 12, 31 at level 13, and level 14 remains one short.
Natural level-18 and level-20 progression remains short by seven and eleven
spells. Formatting, the locked workspace check, strict Clippy, and the all-
feature workspace suite pass: 1,963 tests passed and 3 were ignored, including
the Windows accessibility snapshot and all 107 terminal transcripts. Strict
Academy, Wands & Wizards, D&D 2014/2024, and Wizard campaign validation report
zero diagnostics; Academy and Wizard doctor report `ok`.

## Phase 5.2 Blindness/Deafness — 2026-12-29

Both 2024 SRD catalogs grant the level-two spell to Wizards and include it in
level-two Spell Mastery choices. The duel supports the Blinded option, a
Constitution save, an end-of-turn repeat save, and one additional target per
slot level above 2. It does not model the Deafened option or noncombat
sight-check consequences. Save schema 12 is unchanged.

Standalone ruleset `.1.57` fingerprint:
`412dfdaf68a7f1373b749a440e11354ccb7feaa8a00b926508b4059815c78438`; exact
`.1.56` predecessor:
`6406566289ae6eefe2df5972c0430922086d028376817ce02131736d884e1f59`.
Embedded ruleset `.1.53` fingerprint:
`f41366ea36c0d16bf148a58a68c41197fe5011ea9ac392e29e2fef241b332e61`; exact
`.1.52` predecessor:
`62b516531da79f643d0d7de877def5200209415adee098e0acb3ba0bb81af800`.
Wizard campaign `.1.23` fingerprint:
`6b38f91185ab76ccac9840efb6615647f30fe236da4962712b8d2c111492a9cb`; exact
`.1.22` campaign predecessor:
`b2a5a7fc24854945315209217c89f66b5169479b55d8987d9d33bd0a894084ef`.

The grant has five cantrips and 34 leveled spells: 31 are eligible at level
12, 32 at level 13, and 33 at level 14. Levels 18 and 20 remain six and ten
choices short. Focused content and TUI cast/save-resume tests pass, as do
strict standalone and campaign validation and Wizard doctor. The isolated
terminal route failed the Echo's Constitution save, spent a second-level slot,
and resumed in round 2 with Blinded active for 9 rounds after the Echo's
end-of-turn repeat save also failed. Formatting, the locked workspace check,
strict Clippy, and the all-feature workspace suite pass with 1,965 tests
passed and 3 ignored. The run includes the Windows accessibility snapshot and
all 107 terminal transcripts. Strict Academy, Wands & Wizards, D&D 2014, D&D
2024, and Wizard campaign validation report zero diagnostics; Academy and
Wizard doctor report `ok`.

## TUI save-file recovery module — 2026-12-29

Moved save path selection, backup rotation, corrupt-save archiving,
compatibility recovery, migration-aware load coordination, and atomic writes
into `storyforge-tui/src/app/save_io.rs`. `app.rs` retains the save envelope,
migration model, and workflow composition. No serialized data, schema,
campaign fingerprint, or runtime behavior changed.

Formatting, `cargo check --workspace --locked`, strict all-target/all-feature
Clippy, and `cargo test --workspace --all-features --locked` passed. The suite
includes save migration and backup recovery coverage, the accessibility
snapshot, and all 107 terminal transcripts. Strict Academy, Wands & Wizards,
D&D 2014, D&D 2024, and 2024 Wizard validation reported zero diagnostics;
Academy and Wizard doctor reported `ok`.

## Phase 5.2 Hideous Laughter — 2026-12-29

Added the 2024 Wizard's level-one Hideous Laughter to both SRD catalogs, its
starting spellbook choices, the Wizard grant, and Spell Mastery. The duel
models its Wisdom save, Prone and Incapacitated effects, reaction prevention,
concentration, end-of-turn repeat save, and extra targets for higher slots.
Damage-triggered saves with Advantage and laughter behavior are documented
limits. Save schema 12 is unchanged.

Standalone ruleset `.1.58` fingerprint:
`53679eda1f8da3b794a91cb283bd5500816fdc78e7f31d2f8d1a8c2597e5093f`; exact
`.1.57` predecessor: `412dfdaf68a7f1373b749a440e11354ccb7feaa8a00b926508b4059815c78438`.
Embedded ruleset `.1.54` fingerprint:
`a1b873ae61ed1a267cbd886333110919689a22c1f3b6e7c862e29eb6098eedcd`; exact
`.1.53` predecessor: `f41366ea36c0d16bf148a58a68c41197fe5011ea9ac392e29e2fef241b332e61`.
Wizard campaign `.1.24` fingerprint:
`ff33a7e44da218e2d94c61c9f6af2293cfddd14dcd73205ced8cf3fdb86ddf39`; exact
`.1.23` predecessor: `6b38f91185ab76ccac9840efb6615647f30fe236da4962712b8d2c111492a9cb`.

Focused catalog, cast/save-resume, and exact migration tests pass. In the
isolated terminal route the Echo failed the initial Wisdom save and the
end-of-turn repeat save, spent a first-level slot, and resumed in round 2 at
15 feet with the condition active. Formatting, `cargo check --workspace
--locked`, strict all-target/all-feature Clippy, and the all-feature workspace
suite pass. The TUI has 607 passing unit tests; all 107 transcript playthroughs
pass, including the accessibility snapshot. Strict Academy, Wands & Wizards,
D&D 2014/2024, and Wizard validations report zero diagnostics; Academy and
Wizard doctor report `ok`.

## Phase 5.2 Power Word Stun — 2026-12-29

Added the 2024 Wizard's level-eight Power Word Stun to the standalone and
embedded SRD catalogs, grant, and spellbook. A typed conditional effect checks
target HP against 150 and records its HP snapshot and selected outcome in the
cast event. Replay validates that snapshot. At or below 150 HP, the target is
Stunned and repeats a Constitution save at the end of its turns; above 150 HP,
Speed 0 prevents movement through the target's response. The preview describes
both branches and suppresses the internal save-ended duration sentinel.

Standalone `.1.59`, embedded Wizard `.1.55`, and campaign `.1.25` register exact
`.1.58`, `.1.54`, and `.1.24` predecessors; schema 12 is unchanged. Focused
content tests reject invalid thresholds and branch effects. Core replay tests
accept the recorded application and reject a forged HP snapshot. TUI tests
cover both HP branches, exact migration, preview, and save/resume. Terminal
fixtures at 150 and 151 HP both validated and resumed in round 2 with the
level-eight slot spent.

Formatting, `cargo check --workspace --locked`, strict all-target/all-feature
Clippy, and `cargo test --workspace --all-features --locked` pass. The TUI suite
passes 612 unit tests and all 107 terminal transcripts, including the Windows
accessibility snapshot. Strict Academy, Wands & Wizards, D&D 2014/2024, and
Wizard campaign validation report zero warnings or errors; Academy and Wizard
doctor report `ok`.

## Phase 5.2 Power Word Kill — 2026-12-30

Added the 2024 Wizard's SRD 5.2.1 Power Word Kill to both 2024 SRD catalogs and
the Wizard grant. Replay-checked typed effects use the target's recorded HP to
kill the primary duel opponent at 100 HP or below, or apply 12d12 Psychic
damage above 100 HP. Unsupported player and additional-opponent kill targets
are rejected without spending a slot. Exact standalone `.1.61`, embedded
`.1.57`, and Wizard campaign `.1.27` predecessors migrate to `.1.62`, `.1.58`,
and `.1.28`; the campaign version migration gate was extended to advance saves
from `.1.27`.

Focused content, replay, terminal cast, both threshold branches, exact
migration, and save/resume tests pass. `cargo fmt --all`, locked workspace
check, strict all-target/all-feature Clippy, and the full all-feature workspace
suite pass. The TUI suite passes 618 tests with one ignored; all 107 terminal
transcripts pass, including the Windows accessibility snapshot. Strict
Academy, Wands & Wizards, D&D 2014/2024, and Wizard campaign validation report
zero warnings or errors; Academy and Wizard doctor report `ok`.

## 2024 Wizard Mind Blank — 2026-12-30

Added SRD 5.2.1 Mind Blank to the standalone and embedded 2024 catalogs and
Wizard grant. Its 14,400-round condition grants Psychic-damage immunity and a
typed `ImmuneToCharmed` condition tag. Planning and replay share an active
condition snapshot check so Charmed effects cannot apply while Mind Blank is
active. The core suite covers prevented and ordinary Charmed effects and
replays the no-op event. The TUI suite casts Mind Blank with a level-eight slot
and saves/resumes the timed condition. Mental detection, thought or emotion
reading, remote observation, and control effects remain outside the current
engine and are documented in the pack descriptions.

Standalone `.1.63`, embedded Wizard `.1.59`, and campaign `.1.29` register exact
`.1.62`, `.1.58`, and `.1.28` predecessors. Current fingerprints are standalone
`63780960f7835132d4b9a961766ea020d37a4ca9306c19875a87e8c46a990a86`, embedded
`621747b7be55f5e4cc2ce079340353e192f45b7f5b5755ca180f3d2faa3c2fbe`, and
campaign `a5b7c71f25231a25e79df9fbdd6651f9e0dce34d91d3a26016226bd75b1222ca`.
Save schema 12 is unchanged. Spellbook eligibility now reaches 40 choices at
level 18, matching 40 known spells; level 20 remains four choices short.

The isolated terminal playtest validated with zero diagnostics, spent slot 8,
and resumed in round 2 with the Mind Blank condition active. `cargo fmt --all`,
locked workspace check, strict all-target/all-feature Clippy, and the complete
all-feature workspace suite pass. The TUI suite passes 619 tests with one
ignored, and all 107 terminal transcripts pass. Every bundled campaign and
ruleset passes strict validation; Academy and Wizard doctor report `ok`.

Source: [SRD 5.2.1 Mind Blank (page 149)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=149)
and [Wizard spell list (page 81)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=81).

## 2024 Wizard Disguise Self — 2026-12-30

Added source-backed Disguise Self to both 2024 SRD catalogs, the Wizard spell
grant, level-one starting spell choices, and Spell Mastery options. The one-hour
self condition stores an editable appearance description. Authored scene
observers can investigate against the captured spell DC; touch and physical
inspection remain unsupported. Standalone `.1.64`, embedded `.1.60`, and
campaign `.1.30` register exact `.1.63`, `.1.59`, and `.1.29` predecessors.
Save schema 12 is unchanged.

Focused catalog and terminal cast/edit/save/resume tests pass. The isolated
terminal playthrough spent a first-level slot, advanced to round two with 599
rounds remaining, and resumed with “A silver-haired academy archivist”.
`cargo fmt --all`, `cargo check --workspace --locked`, strict all-target and
all-feature Clippy, and `cargo test --workspace --all-features --locked` pass.
The TUI suite has 621 passing tests and one ignored; all 107 terminal
transcripts pass, including the Windows accessibility snapshot. Strict
validation reports zero diagnostics for all 12 campaigns and all three
rulesets. Academy and Wizard doctor report `ok`.

Source: [SRD 5.2.1 Wizard spell list (page 80)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=80)
and [Disguise Self (page 124)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=124).

## 2024 Wizard Charm and Phantasmal Killer — 2026-12-30

Added Charm Person, Charm Monster, and Phantasmal Killer to the standalone and
embedded 2024 SRD catalogs and Wizard spell grant. Charm Person is also in
starting spellbook and Spell Mastery choices. Charm spells apply the typed
Charmed condition and gain save Advantage against a fighting target; the duel
suppresses the charmed opponent's hostile response. Phantasmal Killer resolves
its initial 4d10 Psychic damage, successful-save half damage, and a Frightened
condition with attack Disadvantage and repeated end-of-turn Wisdom saves.
Friendly charm behavior, recognition, repeat-save damage, ability-check
Disadvantage, and fear movement limits remain unsupported and are documented.

Standalone `.1.65`, embedded `.1.61`, and campaign `.1.31` accept the exact
`.1.64`, `.1.60`, and `.1.30` predecessors. Current fingerprints are standalone
`3e518060fe725bf5bb3e7ef5d8eae2ed9d90dede92422f4e04c37987036ef525`, embedded
`ee2e6bd62eb838f4d7f672a3949cf76e2fe2667eb0f071ec55bf452cf1eef0e5`, and
campaign `0a75f0352cbfbed69979c86f187492ad7c9b9584de34044688c325d2cf80fc3b`.
The exact predecessor fingerprints are standalone
`b1a4fdfe19f9c005370b3f978e27f49812e2937e02d7e164794ba0c82fd65ab1`, embedded
`3c1bdea518cc23a9bb4ef7baaff3c042917690b70b922a364babd456d77e6a57`, and
campaign `33d5a90b703b34540b2a9fd96317b96f0b0142669c46d075bee2404e361e1b60`.
Save schema 12 is unchanged. The grant has 44 leveled spells with 37, 38, 38,
41, 41, 44, 44, 44, and 44 tier-eligible spells at levels 12–20.

Focused content, core Advantage, TUI cast/save-resume, and exact migration
tests pass. The all-feature workspace suite passes; the TUI suite has 624
passing tests and one ignored test, and all 107 terminal transcripts pass,
including the Windows accessibility snapshot. Strict validation reports zero
diagnostics for all 12 campaigns and all three rulesets. Academy and Wizard
doctor report `ok`; each isolated spell fixture validates with zero diagnostics
and passes doctor. The manual three-spell route remained open at this milestone;
the natural sequential level-one-to-twenty acceptance was already complete.
The follow-up below records the manual route and damage-transition fix.

Source: [SRD 5.2.1 Charm Person and Charm Monster (page 114)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=114),
[Phantasmal Killer (page 152)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=152),
and [Wizard spell list (page 80)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=80).

## Phase 5.2 Charmed ends after positive player spell damage — 2026-12-30

The manual Charm Person route found that positive Fire Bolt damage left the
target Charmed. Spell damage sits inside `TargetedSpellCast`, so the top-level
`CombatConditionsEndedByDamage` transition did not see it. A harm-specific
helper now clears definitions marked `ends_when_harmed_by_player` after
positive spell damage; event replay recomputes the same transition. The generic
helper used by condition application and grapples retains its existing scope.

Core tests cover positive Fire Bolt damage, zero damage from fire immunity, and
replay of both casts. The TUI regression saves and reloads after Charm Person
then Fire Bolt. Manual terminal play confirmed 13 damage, Charmed ending, and a
round-3 resume without the condition. Charm Monster resumed at round 2 with
Charmed at 599 rounds; Phantasmal Killer resumed with its condition at 9 rounds.
The three isolated fixtures pass strict validation and doctor.

Current versions remain standalone SRD `.1.66`, embedded Wizard `.1.62`, and
campaign `.1.32`; save schema 12 is unchanged. `cargo fmt --all`, locked
workspace check, and strict all-target/all-feature Clippy pass. The full
all-feature suite passes 2,009 tests with three ignored, including 627 TUI
tests, the Windows accessibility snapshot, and all 107 terminal transcripts.
All 12 campaigns and three rulesets validate with zero diagnostics. Academy and
Wizard doctor report `ok`.

## Phase 5.2 Darkness unattended object sources — 2026-12-30

Darkness can now center on an authored unattended object in the duel. The
Practice Lantern is seeded at the Practice Echo's feet; `AtFeet` and
`AwayFromPlayer` project onto the current one-dimensional axis. Objects with a
covering or positions off that axis cannot be selected. Core validation also
checks stable object IDs and readable titles. The cast preflight verifies that
the selected object is still present, uncovered, in range, and at the chosen
center before slot spending. The event records the selected ID so deterministic
replay checks the same source.

The spellbook offers `[ / ]` to cycle between a point and uncovered object and
keeps `o` for point centers. A focused app test casts on the lantern, saves, and
resumes with the 30-foot area and slot spend intact. Core tests cover replay and
rejecting an opaque covering without spending the slot. Content tests validate
both checked-in 2024 catalogs and reject invalid authored unattended-object
setups. An isolated transcript playthrough entered the practice duel, selected
Darkness and the lantern, spent a second-level slot, and saved; resume reopened
the same duel. The app-level save/resume test confirms the area remains active.

Standalone SRD `.1.68`, embedded Wizard ruleset `.1.64`, and campaign `.1.34`
accept exact `.1.67` / `f161e7208b851a749ed25189403b0253fa24a79014ce93d196f097c9b03e206d`,
`.1.63` / `0b36225a798237b3c89853396f9551784cea1a1da2d243899fc5fa09b4c627cb`,
and `.1.33` / `672cc3a966128b8cfe1485768749f718228c8e968f2a8f0eaaff7bf8059795b7`
predecessors. Current fingerprints are standalone
`968c7734438442c61bac3cd1ec2367ea445d1ced9eb0b7837492b80e23f97147`,
embedded `b2a231a9c89c5e724840f80c1f47836c337c6c2b9b553e124638fca9b9f58af7`,
and campaign `990ffece0a1c296343caecbe59354020288dbf70de0afd57a390db76724bbd46`.
Save schema 12 is unchanged. Off-axis positions and post-cast object movement
remain unsupported. `cargo fmt --all --check`, `cargo check --workspace --locked`,
strict all-target/all-feature Clippy, and the full locked all-feature
workspace suite pass. The TUI suite has 632 passing tests and one ignored test;
all 107 terminal transcripts pass, including the accessibility snapshot. Strict
Academy, Wands & Wizards, 2014 SRD, 2024 SRD, and Wizard campaign validation
report zero diagnostics. Academy and Wizard doctor report `ok`.

Source: [SRD 5.2.1, Darkness (page
122)](https://media.dndbeyond.com/compendium-images/srd/5.2/SRD_CC_v5.2.1.pdf#page=122).

## Phase 5.3 Keen Mind potion deconstruction recall — 2026-12-30

Successful `PotionDeconstructed` events now contribute the learned recipe to
Keen Mind recall when that recipe remains in the character's known recipe set.
Missing, failed, and unverified recipe results are ignored. Existing
`RecipeLearned` events and deconstruction events deduplicate to one memory. The
core timeline was split into `memory/trace.rs` and `memory/trace/knowledge.rs`;
no serialized fields or save schema changed.

Focused core coverage verifies deduplication, unknown and absent results,
recall expiry, and state serialization. The TUI journal test verifies the
recipe title, learning-time entry, and authored ingredients in Memories.
`cargo fmt --all --check`, locked workspace check, strict all-target/all-feature
Clippy, and `cargo test --workspace --all-features --locked` pass: 2,034 passed
and three ignored, including 633 TUI unit tests and all 107 terminal
transcripts. Strict Academy validation reports zero warnings and errors. A
manual terminal route is documented in `tasklists/phase-05.3.md`; it has not
been run interactively in this review.

## Phase 5.3 Keen Mind Monster Hunting recall — 2026-12-30

Memories now reconstructs the latest validated track study and latest in-range
sensed location per creature. The study is timestamped at completion of its
ten-minute clock event; a location is recorded only when the tracking event
contains a valid sensed result for the active scene. Recall expiry and Keen
Mind gating use the existing event-derived timeline. No save fields or content
versions changed.

Focused core coverage checks latest-per-creature recall, study completion time,
out-of-range omission, expiry, feature gating, and serialization/resume. The
TUI test checks the entry text and TestBackend rendering. `cargo fmt --all
--check`, locked workspace check, strict all-target/all-feature Clippy, and the
locked all-feature workspace suite pass: 2,036 passed, three ignored, including
634 passing TUI unit tests and all 107 terminal transcripts. Strict Academy
validation reports zero warnings and errors. The interactive Monster Hunting
route is documented in `tasklists/phase-05.3.md`, but was not run for this
review. The parent recall requirement remains open for other recorded
information delivered outside scenes and conversations.

## Phase 5.3 Keen Mind residence invitation recall — 2026-12-30

`ResidenceInvitationGranted` events now contribute the latest accepted
invitation per residence to Memories when the inviter belongs to the residence
and the current invitation map still matches. The journal shows the resolved
occupant name, residence ID, and received time. No saved fields or content
versions changed.

Core coverage verifies latest invitation selection, outsider rejection,
feature gating, recall expiry, and state serialization/resume. The journal
test checks the entry text and TestBackend rendering. `cargo fmt --all --check`,
locked workspace check, strict all-target/all-feature Clippy, and the full
all-feature workspace suite pass: 2,038 passed and three ignored, including
635 TUI unit tests and all 107 terminal transcripts. Strict Academy validation
reports zero warnings and errors. The manual Vampirism route is documented in
`tasklists/phase-05.3.md` but was not run interactively for this slice.

## Phase 5.3 Keen Mind disguise inspection recall — 2026-12-30

`DisguiseInspected` events now contribute the newest result for each condition
and observer to Keen Mind Memories. The event's observer name, DC, exact
Investigation roll, result, and event-time clock value remain intact. Recall
uses the existing feature window; no persistent fields or save migration
changed. `memory/trace/inspections.rs` owns event reconstruction and
`memories/world.rs` formats the journal entry.

Core coverage checks latest-per-pair ordering, distinct observers and
conditions, serialization/resume, feature gating, and expiry. The TestBackend
journal test checks both recognition outcomes and timestamps. The Academy
transcript casts Crinus Muto, asks Iren to inspect the disguise, resumes the
save, and opens Memories. The isolated playtest helper now includes Keen Mind
and its prepared copy passes strict validation. `cargo fmt --all --check`,
locked workspace check, strict all-target/all-feature Clippy, and the full
all-feature workspace suite pass (2,040 passed, three ignored; 636 TUI unit
tests and all 107 terminal transcripts). Strict Academy and playtest-copy
validation report zero diagnostics, strict W&W ruleset validation passes, and
Academy doctor reports `ok`. The focused interactive 80x24 route recorded
Investigation 9 vs DC 10 with no recognition, then quit and resumed into the
same Memories entry. No external D&D rules material was used; edition-specific
work waits for the user's source material.

## Phase 5.3 Keen Mind active scene-check recall — 2026-12-30

Memories reconstructs the latest ordinary active check per authored scene
choice. The recorded ability, d20, modifier, DC, total, outcome, optional dice,
and event-time clock value remain available after resume. Passive checks,
unlinked events, and opposed stealth checks with their separate outcome event
are not shown as generic scene checks. Event history is authoritative; no save
field or schema migration changed.

Core coverage checks latest-per-choice selection, multiple choices, exclusion
cases, recall expiry, feature gating, and RON event-log recovery. A TestBackend
test checks the authored Arrival choice label and check details. The line-based
Academy transcript takes the active Arrival check, exits, resumes, and opens
Memories. `cargo fmt --all --check`, locked workspace check, strict
all-target/all-feature Clippy, and the full all-feature suite pass: 2,043
passed and three ignored, including 637 TUI unit tests and all 108 terminal
transcripts. Strict Academy `0.1.228` and standalone W&W `1.4-storyforge.229`
validation report zero warnings and errors; Academy doctor reports `ok`. The
interactive 80x24 route resolved the choice as Intelligence 18 +2 = 20 vs DC
12, then quit and resumed into the same Memories entry. No external D&D rules
material was used; edition-specific work waits for the sources the user will
provide.

## Shared-clock simulation modularization — 2026-12-30

Moved schedule, calendar, restock, living-world, boundary, and error
responsibilities from the simulation root into named modules. The root keeps
the existing public imports and grouped simulation tests. The 787-line rumor
file now has separate model, deterministic-planning, and replay modules, with
its `Rumor*` facade and tests retained.

No public path, event payload, serialized field, content version, or save
schema changed. `cargo fmt --all --check`, locked workspace check, strict
all-target/all-feature Clippy, and `cargo test --workspace --all-features
--locked` pass (2,043 passed, three ignored; 637 TUI unit tests and 108
terminal transcripts). Strict Academy, W&W, D&D 2014/2024 ruleset, and Wizard
campaign validation report zero warnings and errors. Academy doctor reports
`ok`; the living-world wait/resume transcript passes.

## Phase 5.3 Keen Mind companion return recall — 2026-12-30

The Memories journal now reconstructs a companion return summary only after
the player acknowledges it. The event must agree with the saved unread-to-read
transition and current completed or interrupted assignment, including the
assignment ID and companion. The entry keeps the authored activity ID, outcome,
optional roll, and read time within the existing Keen Mind window. Unread,
stale, mismatched, expired, and featureless cases are excluded. No save field
or migration changed.

Core tests verify event validation, expiry, feature gating, and RON
reconstruction. The journal TestBackend test checks the Iona / Survey the ward
entry. The Guide 27 transcript performs the actual acknowledge command and
confirms the cleared option after resume. A combined Keen Mind and Guide 27
interactive recall route remains pending because the current Guide 27 demo
does not expose Keen Mind. Edition-specific work remains deferred until the
user supplies the 2014 and 2024 rules material. `cargo fmt --all --check`,
locked workspace check, strict all-target/all-feature Clippy, and the full
all-feature test suite pass (2,047 passed, three ignored; 899 core tests, 638
TUI unit tests, and 108 terminal transcripts). Strict Academy and W&W
validation report zero diagnostics; Academy doctor reports `ok`.

## Phase 5.3 Beast Whisperer companion damage — 2026-12-30

Positive damage from a direct companion strike now ends Beast Whisperer calm
for the damaged beast and any explicitly linked identical beast. The
serializable event captures the companion, target, damage, and before/after
conditions; replay validates the companion action and transition. Companion
condition effects remain open because current companion duel actions do not
apply conditions. No saved fields or save migration changed.

Focused core coverage verifies the linked-beast transition, event replay,
RON save round-trip, and rejection of forged damage. The isolated Academy
fixture helper validates the direct-strike route without changing campaign
content. `cargo fmt --all --check`, locked workspace check, strict
all-target/all-feature Clippy, and `cargo test --workspace --all-features
--locked` pass. Strict Academy validation reports zero warnings and errors;
strict W&W validation reports zero warnings and errors; Academy doctor reports
`ok`. The documented 80x24 terminal route and resume check remain pending and
are tracked in `tasklists/phase-05.3.md`.

## Phase 8–9 checklist reconciliation — 2026-12-30

Reviewed the Phase 8 direct, suggested, and autonomous companion-control item
and the Phase 9 summary checkboxes against their dated implementation and
playtest checkpoints. Marked the scopes already covered by those later entries
complete. Kept the then-open Guide 15 conversation work and Guide 16/28 follow-
ups explicit. A subsequent Guide 15 review closed its conversation gates. A
further Guide 16 comparison identified reaction triggers beyond the existing
2014 Protection route, general actor/object protection beyond the
interactable-backed objective, and multi-enemy balance fixtures that remain
open. This was a documentation-only change; `git diff --check` passes.

## Guide 15 conversation coverage — 2026-12-30

Reconciled the remaining Phase 8 item with all five authored conversation
triggers: hub, safe short rest, major-scene entry, personal-quest update, and
before-arc-transition preview. Memory presence and count, discussion, emotion,
and derived attitude remain available as authored dialogue conditions. The
Lantern Council route covers the four social windows; the Three Watches route
covers the transition window. Focused tests and campaign validation cover
replay, expiry and cancellation, and invalid references. These behaviors were
already implemented and recorded in the dated Guide 15 ledger entries, so this
change only corrects the tasklist status; `git diff --check` passes.

## Guide 16 five-pass review — 2026-12-30

Pass 1 found 18 balanced code fences and the six stated checkpoints. Pass 2
found no naked implementation-list phrases. Pass 3 found that the sample API
and paths no longer match this workspace: the guide omits the `crates/` path
prefix and proposes `ActorId`, `EncounterId`, `CombatCommand`, and
`AdvancedCombatCommand` while the current implementation uses `GameCommand`,
`CombatAction`, `CombatTarget`, and `BattlefieldState`. Pass 4 confirmed this
could lead a new developer to build a parallel command model instead of
following the existing reducer. The guide needs either a current-API rewrite or
an explicit design-only label; the user-owned Obsidian guide was left
untouched. Pass 5 found no active mana, private-pack, or unfinished-marker
matches outside Guide 23. The vault-wide Markdown link scan found one broken
local repository link in `Prompt.md`; that Obsidian issue remains for the user
to fix. The focused Guide 16 fences and repository `git diff --check` pass.

## Guide 16 support and limited-resource simulation — 2026-12-30

Added `simulate combat --combat-only --limited-resources
--support-companion observatory.actor.keeper`. The fixture keeps the authored
duel attacks and disables objective, boss, threat, AI-goal, and hazard behavior.
Its JSON report includes player slots, companion actions, aid, and companion
slots. A seed-2 repeat test returns the same victory twice, spending one player
slot and recording three keeper aid actions per run. Seeds 1–2 produce two
victories in 9–12 rounds with three aid actions total. This covers simulation
plumbing for support and a one-slot policy; the level-five party-versus-three-
enemy fixture, general actor/object protection, and remaining source-dependent
reactions stay open. No save schema or D&D source rules changed.

## Phase 5.3 Beast Whisperer companion-damage playtest — 2026-12-30

Ran `prepare-beast-whisperer-companion-playtest.ps1` into a fresh isolated
Academy copy and played the documented route at 80×24. Iren was recruited at
the Rain Gate; Beast Whisperer then succeeded against `AdditionalOpponent(74)`
and the first save/resume showed that target Calmed in round 2. Iren's direct
strike dealt 3 damage to the linked primary target. The event log recorded
`CombatConditionsEndedByCompanionDamage` with the prior condition on opponent
74 and an empty current condition list. The second save/resume showed round 2,
Iren marked as acted, and no remaining conditions. The Phase 5.3 terminal
checkbox is closed; companion-applied condition effects remain open because
those actions are not modeled. Strict pack validation reports zero warnings
and errors, and `doctor` reports `ok`. No D&D source rules or save schema
changed.

## Keen Mind Monster Hunting recall playtest — 2026-12-30

Ran `prepare-monster-hunting-playtest.ps1` into a fresh isolated Academy pack.
At 80×24, studied the mooncalf tracks, selected the Hunted mark, and followed
the tracks. After quitting and resuming, Journal → Memories rendered the track
result at Day 1 00:20 as Beast, Medium, 30 feet, and the sensed location as
northeast at 20 feet in A Narrow Route. The successful Wisdom check (18 − 1 =
17 against DC 12) and its event time were visible. Strict validation reported
zero warnings and errors; `doctor` reported `ok`. The broader recorded-
information recall item remains open. No save schema or D&D rules changed.

## Keen Mind residence invitation recall playtest — 2026-12-30

Updated `prepare-vampirism-playtest.ps1` to grant Keen Mind in its isolated
save, since the journal hides Memories without that feature. Played the
residence threshold at 80×24 and accepted Iren's invitation. After quitting and
resuming, Journal → Memories showed `Residence invitation · Iren [Day 1 04:00]`
and `academy.residence.iren`; a second quit and resume preserved the entry.
The fresh helper copy passed strict Academy validation with zero warnings and
errors, and Academy doctor reported `ok`. No D&D source rules or save schema
changed.

## Phase 6 hostile Sagittario modifier playtest — 2026-12-30

Ran `prepare-hostile-sagittario-playtest.ps1` in a fresh Academy copy and
played the practice-ring encounter at 80×24. The Rain Wraith's attack total
was 25 against AC 16. Its damage roll was 7+4=11, reducing Mira from 49 to
38 HP. After quitting and relaunching, the duel resumed at round 3 with 38 HP.
The serialized event confirms the +4 casting-ability modifier reached the
damage roll. Strict validation reported zero warnings and errors; `doctor`
reported `ok`. This closes the manual Sagittario gate only. Other hostile
spell effects and duel gaps remain open.

## Phase 6 Spell Deflection playtest — 2026-12-30

Expanded `prepare-hostile-sagittario-playtest.ps1` to add Sagittario to the
known-spell lists in both disposable character copies. Spell Deflection checks
that the player knows the incoming spell. At 80×24, the no-save attack offered
`Deflect without redirection` for 2 Sorcery Points. The event recorded no
applications and the pool changed from 5/5 to 3/5; Mira stayed at 49 HP. After
quit and relaunch, the duel resumed at round 2 with 49 HP and the spent pool.
Strict validation reported zero warnings and errors; `doctor` reported `ok`.
Redirected spells and other hostile reaction types remain open.

## Phase 6 Expulso additional-opponent playtest — 2026-12-30

Prepared an isolated Academy copy with the ignored
`prepare_expulso_additional_opponent_terminal_fixture` test and played it at
80×24. Selected Expulso from the spellbook and cast with one 3rd-level slot.
The primary opponent at 30 feet and the added shade at 25 feet both failed
their Constitution saves; the center did not push itself, and the shade moved
to 15 feet. It moved to 10 feet during its response. After quitting and
relaunching, the duel resumed in round 2 with the slot spent. The serialized
save retains both the 25-to-15 push snapshot and the 15-to-10 response move.
The isolated copy passes strict validation and doctor.

## Phase 6 Confringo additional-opponent playtest — 2026-12-30

Prepared an isolated Academy copy with the ignored
`prepare_confringo_additional_opponent_terminal_fixture` test and played the
spell at 80x24. Selected Confringo from `p`, staged it with `z`, and confirmed
the cast. The primary opponent at 30 feet and added shade at 25 feet each
failed Dexterity saves: 13 - 20 = -7 against DC 11. Both took 29 fire damage
from the same shared 8d6 roll. The event log records separate target IDs and
damage applications. After quitting and relaunching, the duel resumed in
round 2 with the 3rd-level slot spent. The fixture passes strict validation
and doctor.

## Phase 6 W&W visible-opponent targeting — 2026-12-30

**Source and policy.** Local W&W PDF page 80 supports Melofors's visible
creature requirement. The duel expresses its implemented one-opponent scope as
`VisibleOpponentWithin`, excluding the caster and leaving higher-slot extra
targets unsupported. An active Blinded condition removes the opponent from
legal targets. Conjunctivia remains available; other spell policies,
including self-target effects, keep their configured behavior.

**Runtime and saves.** Spellbook availability, target selection, command
validation, and replay share the target query. Rejected direct and additional
targets leave slots, combat state, and RNG unchanged. Academy advances
`.1.229` / W&W `.245` to `.1.230` / `.246` using exact predecessor
fingerprints; standalone W&W advances `.230` to `.231`. Save schema 12 is
unchanged.

**Terminal.** At 80x24, the isolated fixture staged Conjunctivia under Obscuro
and did not stage Melofors. Removing Obscuro spent the action and advanced the
opponent to round 2. Melofors staged on the opponent; quit and resume retained
round 2, the cleared condition, and the level-3 slot, and the spell staged
again.

**Verification.** Formatting, locked workspace check, strict all-target
Clippy, and all-feature workspace tests pass (2,055 passed, six ignored; 902
core, 643 TUI, 108 transcripts). Strict Academy, standalone W&W, local D&D
2014/2024 rulesets, and both Wizard campaign validations report zero
diagnostics. Academy doctor reports `ok`; current fingerprints are
`4e2136767be383a4deacd54f17899121ea43594e9ec640cc99aead529c08d82b` /
`890cf782d70ecea89ae53bf6f6618120082b371d1691be652b20526bdbaf2303`.
No external D&D rules material was consulted.

## Phase 5.3 Foresight on an additional opponent's save - 2026-12-31

Local W&W PDF page 23 allows a stored result on a visible creature's saving
throw. A targeted spell can select a stable-ID additional opponent in the
spellbook and use one Foresight roll on that target's save. The normal spell
slot is spent, replay validates the target and saved face, and save/resume
preserves the unspent pool. Existing state fields cover the behavior; save
schema 12 and content fingerprints do not change.

Core and TUI integration tests pass. They verify target selection, a successful
save with the stored 20, removal of exactly one pool entry, rejection of a
forged event, and resumed state. The ignored fixture-preparation test passes
and the isolated app launches at 80x24. This session's shell PTY did not relay
the Tab and `1` keys after opening the spellbook, and no desktop terminal was
available through computer control. The documented manual keystrokes remain
for a direct terminal playtest; no manual cast result is claimed.

`cargo fmt --all --check`, `cargo check --workspace --locked`, strict
all-target/all-feature Clippy, and the all-feature workspace suite pass
(2,063 passed, 8 ignored; 907 core, 645 TUI, 108 terminal transcripts). Strict
Academy, W&W, local D&D 2014/2024 SRD, and both Wizard campaign validations
report zero diagnostics. Academy doctor reports `ok`. No external D&D source
material was consulted; the user will provide the 2014 and 2024 books later.


## Phase 6 Aguamenti flame-dousing cone — 2026-12-31

Local W&W PDF page 66 supports the authored one-minute, 30-foot forward
Aguamenti cone. Its runtime origin follows the caster. It removes and
suppresses exposed-flame conditions on tracked duel combatants within the
one-dimensional cone. Maintained upkeep also removes flames that enter the
area; skipped upkeep ends the dedicated area. Unattended scenery fires and
two-dimensional geometry remain unsupported.

Academy .1.230 / embedded W&W .246 advanced to .1.231 / .247;
standalone W&W .231 advanced to .232. Exact Academy predecessor
fingerprints and standalone adjacent migration are covered. Save schema 12
is unchanged. Core tests cover cast replay, cone coverage and movement,
upkeep expiry, and newly entering flames. Content tests check both W&W
catalogs. The spellbook integration test checks cast, preview, save, and
resume. Area spell resolution was split into effect, condition, push, and
targeting modules.

Formatting, locked check, strict Clippy, and the all-feature workspace suite
pass (2,061 passed, seven ignored; 906 core, 644 TUI, and 108 terminal
transcripts). Academy, W&W, local D&D 2014/2024 SRD packs, and both Wizard
campaigns pass strict validation with zero diagnostics. Doctor reports ok
on the isolated playtest copy. The 80x24 route doused both seeded flames and
resumed in round 2 with nine rounds remaining. This work used local W&W only;
the user will provide D&D 2014/2024 sources later.

## Phase 5.3 Foresight before an additional opponent's attack — 2026-12-31

Local W&W PDF page 23 supports Foresight on a visible creature's roll. Before
a visible additional opponent's basic attack, Storyforge offers a stored d20
or a normal roll. Visibility, blocked sight, range, and the one-use-per-round
gate are checked before pausing. A hit continues through the existing
post-roll reaction path. Other active rolls and condition saves during an
additional opponent's response remain open.

Replay validates the stable attacker, pending modifier and target AC, selected
pool index, stored die, and following attack resolution. Invalid indices do
not mutate combat, the Foresight pool, or RNG. The serialized prompt resumes
from save schema 13; schema 12 and schema 11 fixtures still upgrade. W&W pack
versions and fingerprints are unchanged.

Focused core and TUI tests pass. The core cases cover a visible prompt,
one-use-per-round, a second opponent, hidden-opponent fallback, replay, and
forged events. TUI cases cover stored and normal rolls and prompt/resolution
save-resume. At 80x24, an isolated fixture opened on the prompt; `j`, then `1`
used the stored 20, showed the ordinary reaction after a hit, and resumed at
round 2 after Esc, quit, and relaunch. The isolated fixture destination is
configurable through
`STORYFORGE_FORESIGHT_ADDITIONAL_OPPONENT_ATTACK_PLAYTEST_DESTINATION`.

Formatting, locked workspace check, strict Clippy, and all-feature workspace
tests pass (2,068 passed, 9 ignored; 909 core, 380 content, 648 TUI, 108
terminal transcripts). Strict Academy, standalone W&W, local D&D 2014/2024
SRD, and both Wizard campaign validation report zero warnings or errors.
Academy and the isolated playtest copy pass doctor. Only the local W&W page
23 was used; the user will provide the D&D 2014/2024 books later.

## Phase 6 Orbis manual upcast and save mode — 2026-12-31

Completed the two Orbis checks that remained pending in the Phase 6 tasklist.
The isolated 80x24 route entered the practice ring with `j` then Enter, cast
Orbis from a third-level slot, and showed the Rain Wraith Restrained in round
2 with one third-level slot spent. Its saved `SpellCastResolved` event records
`slot_level: Some(3)`, and the dice log records 4d6 initial damage.

A second isolated route cast Diffindo while the Rain Wraith was restrained.
The saved Dexterity save records Disadvantage, two d20 results, and the lower
result kept. Both routes use only disposable copies under ignored `target/`;
the campaign and source fixture were not changed. The repeat-save comparison
and upcast check are complete. The fresh route can be prepared with
`scripts/prepare-orbis-playtest.ps1`.

This was a manual terminal and save inspection of existing W&W content; no
edition-sourcebook rules were used. The user will provide the 2014 and 2024
D&D books later. Phase 6 / Guide 13 remains active for its other open spell,
combat, and source-backed clauses.

`cargo fmt --all --check`, `cargo check --workspace --locked`, strict
all-target/all-feature Clippy, and `cargo test --workspace --all-features
--locked` pass. Academy and the isolated fixture pass strict validation,
standalone W&W passes strict ruleset validation, and doctor reports `ok` for
the prepared fixture.

## Phase 6 social Veela Charm harm ending — 2026-12-31

`DuelSetup` can optionally link its primary opponent to a campaign-authored
Veela Charm target. Content validation rejects missing actors and actors that
are not eligible targets. Positive damage from the player or an active
companion ends the linked actor's active charm at the current world minute;
the evidence path includes direct combat damage and nested targeted, delayed,
or deflected spell damage. Replay validates the duel link, source, damage
evidence, and complete before/after charm records. The optional saved link
defaults absent for older duels, so save schema 13 is unchanged.

Focused core tests cover player damage, companion Strike damage, nested spell
damage, replay, and a forged timestamp. Content tests cover an unknown actor
and an existing but ineligible actor. At 80x24, the isolated route charmed
Iren from Relationships, entered the linked practice ring, and hit the Rain
Wraith with Diffindo. Iren then showed Neutral and `Remembers being charmed.`
After quit and relaunch, the duel and remembered status persisted. The route
uses `scripts/prepare-veela-charm-social-playtest.ps1` and changes only its
disposable copy.

Formatting, locked workspace check, strict all-target/all-feature Clippy,
all-feature workspace tests, strict Academy and W&W validation, local SRD and
Wizard campaign validation, and Academy doctor pass. Only local W&W content
was used; the user will provide the 2014 and 2024 D&D books later.

## Guide 23 TUI navigation-state split — 2026-12-31

Moved `Screen`, `JournalTab`, `IdentityField`, and `Focus` from the TUI
application root into `storyforge-tui/src/app/navigation.rs`. The app root
re-exports the types at their previous paths. The new module owns navigation
identifiers used across input routing and rendering and documents why they
remain UI-local instead of entering saved gameplay state. No save schema or
runtime behavior changed.

`cargo fmt --all -- --check`, `cargo check --workspace --locked`, strict
all-target/all-feature Clippy, and `cargo test --workspace --all-features
--locked` pass. The TUI suite reports 651 passed and 9 ignored; all 108
terminal transcripts pass. Academy and standalone W&W strict validation report
no diagnostics, and Academy doctor reports `ok`. No manual terminal route was
needed because the refactor does not change an interaction or rendered layout.

## Phase 5.3 Vampirism checklist correction — 2026-12-31

Reviewed the parent Vampirism checklist against the later implementation
sections. Sunlight checks and turn-start damage, aging, residence invitations,
and garlic aversion are complete; the parent and sunlight notes were stale.
Blood provisions cover exhaustion recovery during long rests. The separate
sustenance interval and quantity remain unspecified by the checked-in source,
and general old-age mortality remains gated on a profile-defined threshold.
Updated the Phase 5.3 checklist, Guide 07 status, and handoff record. No runtime,
save, content, or sourcebook rules changed.

## Guide 23 workflow-state split — 2026-12-31

Moved transient UI types for rest, inventory, shop, level-up, and Flexible
Casting into the modules that implement those workflows. `app.rs` keeps the
existing crate-visible paths through re-exports. No gameplay or save data
changed. Formatting, locked workspace check, strict Clippy, and the all-feature
workspace suite pass (2,084 passed, 11 ignored), including 651 TUI unit tests
and all 108 terminal transcripts. Strict Academy and standalone W&W validation
report zero diagnostics; Academy doctor reports `ok`. No manual playtest was
needed for the structural change.

## Guide 23 save-type split — 2026-12-31

Moved the save envelope and payload models, legacy envelope, load result,
compatibility inputs, previous-SRD fingerprint, and schema constants into
`app/save_types.rs`. Existing app module aliases keep decoder, migration,
fingerprint, save I/O, and test callers stable. The change preserves the RON
field names and defaults, schema 13, and all migration behavior. Formatting,
locked workspace check, strict Clippy, and all-feature tests pass (2,084 passed,
11 ignored), including 651 TUI unit tests and all 108 terminal transcripts.
Strict Academy and standalone W&W validation report zero diagnostics; Academy
doctor reports `ok`.

## Guide 23 rest workflow split — 2026-12-31

Moved short-rest selection and recovery behavior to `app/rest/short.rs` and
long-rest preparation and exchange behavior to `app/rest/long.rs`. The
`app/rest.rs` facade preserves the existing module paths. The split leaves
command dispatch, events, and saves unchanged. Formatting, the locked workspace
check, strict all-target/all-feature Clippy, and all-feature tests pass (2,084
passed, 11 ignored), including 651 TUI unit tests and all 108 terminal
transcripts. Strict Academy and standalone W&W validation report zero
diagnostics; Academy doctor reports `ok`. No manual playtest was needed for the
structural change.

## Guide 23 rendering layout split — 2026-12-31

Moved header/footer, dice-tray, and reusable pane rendering out of the mixed
`ui/layout.rs` module into `ui/layout/chrome.rs`, `dice_tray.rs`, and `panes.rs`.
The root keeps frame selection and body placement and re-exports the names used
by UI callers and snapshots. Formatting, locked workspace check, strict
all-target/all-feature Clippy, and all-feature tests pass (2,084 passed, 11
ignored), including 651 TUI unit tests and 108 transcripts. Strict Academy and
standalone W&W validation report zero diagnostics; Academy doctor reports `ok`.
No layout or input behavior changed.

## Guide 23 world screen rendering split — 2026-12-31

Moved the relationship, companion, region, investigation, campaign, and school
screen renderers from `ui/world.rs` into focused named children. The root keeps
screen dispatch and shared world text helpers, preserving existing call paths.
Formatting, locked workspace check, strict all-target/all-feature Clippy, and
all-feature workspace tests pass (2,084 passed, 11 ignored), including 651 TUI
unit tests and all 108 transcripts. Strict Academy and W&W validation report
zero diagnostics; Academy doctor reports `ok`. This structural split leaves
rendering and input behavior unchanged.

## Guide 23 campaign replay split — 2026-12-31

Moved Heroic Inspiration and Foresight validation and batch replay into
`engine/replay/campaign/inspiration.rs`. The parent keeps its ordered campaign
dispatcher; an explicit `Unhandled` / `Applied` / `Invalid` result preserves
whether a batch was unrelated, consumed, or rejected. No event serialization,
save field, or replay result changed. Formatting, locked workspace check,
strict all-target/all-feature Clippy, and the full all-feature suite pass
(2,084 passed, 11 ignored), including 921 core tests and all 108 terminal
transcripts. Strict Academy and W&W validation report zero diagnostics;
Academy doctor reports `ok`.

## Guide 23 campaign social replay split — 2026-12-31

Moved Companion, Relationship, CompanionWorld, Region, and Faction event
validation and application into `engine/replay/campaign/social.rs`. A shared
context carries validated rule catalogs and replay helpers. Three focused
handlers preserve the existing companion, relationship, then world-social
order; unhandled events continue, consumed batches advance by their original
count, and invalid events stop replay. Formatting, locked workspace check,
strict Clippy, and all-feature tests pass (2,084 passed, 11 ignored), including
921 core tests and all 108 terminal transcripts. Strict Academy and W&W
validation report zero diagnostics; Academy doctor reports `ok`.

## Guide 23 campaign combat and rest replay split — 2026-12-31

Moved delayed spell, reaction, short-rest, long-rest, combat-action, and
targeted-cast event handling into `engine/replay/campaign/combat.rs`. Six
focused handlers preserve the order and consumed batch lengths from the
campaign dispatcher. Formatting, locked workspace check, strict Clippy, and
the all-feature suite pass (2,084 passed, 11 ignored), including 921 core
tests and all 108 terminal transcripts. Strict Academy and W&W validation
report zero diagnostics; Academy doctor reports `ok`.

## Guide 23 campaign item and world replay split — 2026-12-31

Moved item-use, crafting, potion-deconstruction, and magic-item-identification
batch replay into `engine/replay/campaign/items.rs`. Moved scene-authorized
observations and tracking, aging and substance checks, residence invitations,
sunlight damage, and additional-opponent validation into `world.rs`. The
ordered dispatcher and generic replay path retain their prior behavior; no
gameplay rule, `GameEvent` shape, or save schema changed.

Formatting, locked workspace check, strict all-target/all-feature Clippy, and
the full all-feature suite pass (2,084 passed, 11 ignored), including 921 core
tests, 651 TUI unit tests, and all 108 terminal transcripts. Strict Academy
and standalone W&W validation report zero diagnostics; Academy doctor reports
`ok`.

## Guide 23 quest evaluation split — 2026-12-31

Moved deterministic quest start, deadline, objective, reward, and saved-progress
validation into `engine/quest/evaluation.rs`. Kept the public `evaluate_quest`
path through a parent re-export. Quest definitions, command/event models, and
save serialization did not change.

Formatting, locked workspace check, strict all-target/all-feature Clippy, and
the all-feature workspace suite pass (2,084 passed, 11 ignored), including 921
core tests, 651 TUI tests, and all 108 terminal transcripts. Strict Academy
and standalone W&W validation report zero diagnostics; Academy doctor reports
`ok`. The existing quest tests pass, including exact-deadline and one-time
reward cases.

## Guide 23 ruleset validation split — 2026-12-31

Moved ordered cross-catalog checks and travel-check modifier validation into
`ruleset/validation.rs`. The parent keeps pack loading and re-exports the
existing `validate_ruleset` call through a thin wrapper. Validation order and
diagnostic contents are unchanged; no pack, runtime, or save data changed.

Formatting, locked workspace check, strict all-target/all-feature Clippy, and
the full all-feature suite pass (2,084 passed, 11 ignored), including 381
content tests, 921 core tests, 651 TUI tests, and all 108 terminal transcripts.
Strict Academy and standalone W&W validation report zero diagnostics; Academy
doctor reports `ok`.

## Guide 23 economy module split — 2026-12-31

Moved `Money` and deterministic `PriceModifiers` into `economy/money.rs`, and
shop products, revisioned quotes, receipts, opening hours, and atomic purchase
and sale operations into `economy/shop.rs`. The parent facade preserves its
public `economy::*` paths and shared `EconomyError`. No behavior or serialized
shape changed.

Formatting, locked workspace check, strict all-target/all-feature Clippy, and
all-feature tests pass (2,084 passed, 11 ignored), including eight focused
economy tests and all 108 terminal transcripts. Strict Academy and W&W
validation report zero warnings or errors; Academy doctor reports `ok`.

## Guide 23 Heroic Inspiration module split — 2026-12-31

Moved the cipher, exam, and investigation preview, planning, and replay
handlers into focused `heroic_inspiration/` children. The parent keeps shared
resource eligibility and reroll helpers, scene-choice handling, and the
existing engine-facing paths. No event order or serialized shape changed.

Formatting, locked workspace check, strict all-target/all-feature Clippy, and
the all-feature workspace suite pass (2,084 passed, 11 ignored), including all
108 terminal transcripts. Strict Academy and W&W validation report zero
warnings or errors; Academy doctor reports `ok`.

## Guide 23 scene check modules — 2026-12-31

Moved check modifiers, exam handling, and authored ability check resolution
into focused `scene_checks/` children. The parent keeps the engine-facing
function paths; check and event behavior stay unchanged.

Formatting, locked workspace check, strict all-target/all-feature Clippy, and
all-feature tests pass (2,084 passed, 11 ignored), including all 108 terminal
transcripts. Strict Academy and W&W validation report zero warnings or errors;
Academy doctor reports `ok`.

## Save migration modules — 2026-12-31

Moved published compatibility gates and campaign-version updates to
`app/save_migrations/published.rs`, configured draft step migration to
`creation.rs`, and idempotent state backfills to `backfills.rs`. The facade
preserves application and test call paths, and the module boundary keeps exact
fingerprint acceptance ahead of all state mutation. Save schema, event order,
and migration behavior are unchanged.

Formatting, locked workspace check, strict all-target/all-feature Clippy, and
all-feature tests pass (2,084 passed, 11 ignored), including 651 TUI tests and
all 108 terminal transcripts. Strict Academy and standalone W&W validation
report zero diagnostics; Academy doctor reports `ok`. No manual terminal
interaction changed.

## Spellbook cast workflow modules — 2026-12-31

Split cast setup, target and effect choices, and cast confirmation into named
children under `app/spellbook/casting/`. Moved spell-list navigation and
preparation feedback into `spellbook/options.rs`. All 26 moved method bodies
match the prior source. The `App` fields, command dispatch order, key bindings,
save data, and core rule ownership are unchanged.

Formatting, locked workspace check, strict all-target/all-feature Clippy, and
all-feature tests pass (2,084 passed, 11 ignored), including 651 TUI unit tests
and all 108 terminal transcripts. Strict Academy and W&W validation report
zero diagnostics; Academy doctor reports `ok`.

## Guide 23 combat workflow modules — 2026-12-31

Moved legal combat-action and target selection into `app/combat_ui/actions.rs`;
pending Foresight, hostile-spell, resistance, and Protection reactions now live
in `app/combat_ui/reactions.rs`. The small facade keeps the prior app module
path. All method source lines are preserved, and only the target-name helper's
internal visibility changed to support both siblings. No gameplay state,
command ordering, key binding, event shape, or save representation changed.

`cargo fmt --all -- --check`, `cargo check --workspace --locked`, strict
all-target/all-feature Clippy, and all-feature workspace tests pass (2,084
passed, 11 ignored), including all 108 terminal transcripts. Strict Academy
and W&W validation report zero diagnostics; Academy doctor reports `ok`.

## Guide 23 creation rendering modules — 2026-12-31

Moved structured option detail rendering to `ui/creation/details.rs`, the
stage and final character summary to `story.rs`, and option rows plus ability
editors to `actions.rs`. `creation.rs` re-exports the parent-UI entry points.
Method bodies are preserved, and the facade maintains the existing parent-UI
visibility boundary. Draft eligibility, selection validation, and mutations
remain in App/core.

Formatting, locked check, strict all-target/all-feature Clippy, and the
all-feature workspace suite pass (2,084 passed, 11 ignored), including all 108
terminal transcripts. Strict Academy and W&W validation report zero
diagnostics; Academy doctor reports `ok`.

## Guide 23 combat renderer audit — 2026-12-31

Reviewed `ui/combat.rs` and its child modules. The facade delegates battle
panels, action rendering, pending reactions, combat updates, and status text to
focused files. Those children range from 144 to 454 lines and each owns one
clear rendering responsibility; no further split is justified by the current
boundaries.

## Guide 23 story rendering modules — 2026-12-31

Moved narrative panel text, scene art, and the detail grid into
`ui/story/panel.rs`; action-panel routing, map/story choices, and contextual
shortcuts now live in `ui/story/actions.rs`. The facade preserves parent-UI
entry points. Method bodies remain intact, and both children only render the
state supplied by App.

Formatting, `cargo check --workspace --locked`, strict all-target/all-feature
Clippy, and all-feature tests pass (2,084 passed, 11 ignored), including all
108 terminal transcripts. Strict Academy and W&W validation report zero
diagnostics; Academy doctor reports `ok`.

| 2026-12-31 | Phase 6 Incarcerous terminal/save-resume / Guide 13 | Transcript verified; interactive keyboard review open | Added `scripts/prepare-incarcerous-playtest.ps1` with a configurable Strength modifier. Strict validation and doctor pass. Failure transcript applies the 24-hour condition, demonstrates the opponent attack at Disadvantage, resumes with the condition present, then clears it with Diffindo after a Disadvantage Dexterity save. Success transcript spends the level-two slot without applying the condition. The interactive 80x24 keyboard route remains to be played. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23; npm/npx remains out of scope. |

| 2026-12-31 | Phase 6 Tarantallegra movement/action save/resume / Guide 13 | Transcript verified; interactive keyboard review open | Added `scripts/prepare-tarantallegra-playtest.ps1` for a deterministic hit and selectable Wisdom save. Strict Academy validation and doctor pass. Failure transcript spends 30 feet at unchanged separation, uses the opponent action for one failed Wisdom save, and retains the longer condition across resume after the one-round dance marker expires. Later responses have no movement-spend event. A successful action save ends the condition. Live 80x24 keyboard review remains open. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23; npm/npx remains out of scope. |

| 2026-12-31 | Phase 6 Impedimenta cast/end-save/resume / Guide 13 | Transcript verified; interactive keyboard review open | Added `scripts/prepare-impedimenta-playtest.ps1` with configurable Wisdom saves. Strict Academy validation and doctor pass. Failure transcript records the initial failed save and a failed end-of-turn save, retains the condition across resume and a later save, and shows target AC reduced from 12 to 10. A successful initial save spends the slot without applying the condition. Successful end-of-turn removal and live 80x24 keyboard review remain open. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23; npm/npx remains out of scope. |

| 2026-12-31 | Phase 6 Infirma Cerebra hit/miss/first-save penalty / Guide 13 | Transcript verified; scaling and interactive keyboard review open | Added `scripts/prepare-infirma-cerebra-playtest.ps1`, retaining Incarcerous as the follow-up save. Strict Academy validation and doctor pass. The level-five hit deals two d6, applies Infirma Cerebra, and survives resume; the next Incarcerous Strength save records and consumes a separate d4 penalty, while the following save has none. The AC-30 miss applies no condition. Level 11/17 scaling and live 80x24 keyboard play remain open. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23; npm/npx remains out of scope. |

| 2026-12-31 | Phase 6 Obscuro cast/save/opponent response / Guide 13 | Transcript verified; interactive keyboard review open | Added `scripts/prepare-obscuro-playtest.ps1` with configurable Dexterity saves. Strict Academy validation and doctor pass. Failure transcript applies Obscuro Blindfold, then records the opponent spending its response to remove the condition without attacking. A successful save applies no condition and the opponent attack resolves. The same action batch removes the failed-save blindfold before another attack can exercise its modifiers. Live 80x24 keyboard review remains open. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23; npm/npx remains out of scope. |

| 2026-12-31 | Phase 6 Colloshoo save/margin/escape/resume / Guide 13 | Transcript verified; interactive keyboard review open | Added `scripts/prepare-colloshoo-playtest.ps1` for a shoe-wearing target and configurable Dexterity and Strength-check outcomes. Strict validation and doctor pass for four variants. Dexterity total -2 vs DC 10 applies restraint and Prone; a failed Strength escape check spends the response without attacking, and both conditions survive quit/resume at 9 rounds of restraint. A successful Strength check and the no-check action-removal route each remove Colloshoo. A successful Dexterity save applies no condition and the opponent attack resolves. Live 80x24 keyboard review remains open. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23; npm/npx remains out of scope. |

| 2026-12-31 | Phase 6 Accelerated Recovery casts, cap, and resume / Guide 13 | Transcript verified; interactive keyboard review open | Added `scripts/prepare-accelerated-recovery-playtest.ps1`. Strict Academy validation and doctor pass. Level-up selects the Healing School feature at level 6. A 3rd-level Incendio wounds the partner from 40 to 24 HP; 1st-level Episkey records `2d4 + 3` and heals to 30, while 2nd-level Episkey records `3d4 + 4` and heals to 32. Full-HP healing remains capped at 40. Quit/resume restores round 2, partner HP, and Episkey in the spellbook. A focused transcript diagnostic test passes. Live 80x24 keyboard review remains open. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23; npm/npx remains out of scope. |

| 2026-12-31 | Phase 6 Monster Hunting follow-up / Guide 13 | Transcript reconfirmed; interactive route already recorded | A fresh isolated Academy copy marked the mooncalf Hunted and advanced the clock ten minutes. Tracking rolled with Advantage (18 kept over 6, modifier -1, total 17 vs DC 12) and recorded northeast at 20 feet. After quit/resume, recall also rolled with Advantage (19 kept over 5, modifier +2, total 21 vs DC 12). Strict validation reports zero warnings and errors; `doctor` reports `ok`. Prior interactive 80x24 study, tracking, Memories, and resume evidence remains in the Phase 5.3 tasklist. No D&D source material was added. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23; npm/npx remains out of scope. |

| 2026-12-31 | Phase 6 Target Practice spell attack and resume / Guide 13 | Transcript verified; live keyboard review open | Added `scripts/prepare-target-practice-playtest.ps1`. The no-feature baseline records Devicto's spell attack modifier as +2. The isolated Target Practice save with Dexterity 16 records +4, a +2 rounded-up bonus, and an 18 +4 = 22 hit against AC 12. After quit/resume, the character sheet still lists Target Practice and Dexterity +3. Strict validation reports zero warnings and errors; `doctor` reports `ok`. The feature is seeded directly, so normal level-up selection remains open; the live interactive keyboard route also remains open. No D&D source material was added. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23; npm/npx remains out of scope. |

| 2026-12-31 | Phase 6 Phoenix Song tagged Charisma checks and proficiency / Guide 13 | Transcript verified; live keyboard review open | Added `scripts/fixtures/phoenix-song-checks.ron` and `scripts/prepare-phoenix-song-playtest.ps1` with a no-feature baseline. Phoenix Song raises the Charisma (Persuasion) modifier from -1 to +2 and grants Advantage on `EasePain` and `MaintainComposure`; a tagged Disadvantage check resolves as Normal, and an untagged check remains Normal. The baseline has no tag Advantage and preserves the check's authored Disadvantage. Quit/resume retains the checks and the character sheet shows Phoenix Song and Persuasion +2. Focused core test passes. Strict validation reports zero warnings and errors; `doctor` reports `ok` for both fixtures. Level-up selection and live interactive keyboard review remain open. No D&D source material was added. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23; npm/npx remains out of scope. |

| 2026-12-31 | Phase 6 Folio Bruti proficiency checks and resume / Guide 13 | Transcript verified; live keyboard review open | Added `scripts/fixtures/folio-bruti-checks.ron` and `scripts/prepare-folio-bruti-playtest.ps1` with feature, no-feature, and untrained Magical Creatures variants. With Folio Bruti, proficient Intelligence and Wisdom (Magical Creatures) checks used modifiers +7 and +4; a proficient Investigation control stayed +5. The baseline used +5, +2, and +5; the untrained Magical Creatures variant used +2 and -1. The seeded d20 results were 18, 6, and 5 in each fixture. Quit/resume retained Folio Bruti and the sheet showed Magical Creatures +2 from its normal Wisdom proficiency. The focused core test passed. Strict validation reports zero warnings and errors and `doctor` reports `ok` for all three fixtures. Normal level-up selection and live interactive keyboard review remain open. No D&D source material was added. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23; npm/npx remains out of scope. |

| 2026-12-31 | Phase 6 Dark Traces skill/tag checks and resume / Guide 13 | Transcript verified; live keyboard review open | Added `scripts/fixtures/dark-traces-checks.ron` and `scripts/prepare-dark-traces-playtest.ps1` with feature and no-feature variants. Investigation with `DetectDarkMagic`, Insight with `DetectDarkWizard`, and Perception with `DetectDarkMagic` rolled with Advantage. Persuasion with a detection tag and Investigation with an unrelated tag stayed Normal. Without Dark Traces, all five checks stayed Normal. Quit/resume retained Dark Traces and showed it on the Character screen. The focused core test passed. Strict validation reports zero warnings and errors and `doctor` reports `ok` for both fixtures. Normal level-up selection and live interactive keyboard review remain open. No D&D source material was added. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23; npm/npx remains out of scope. |

| 2026-12-31 | Phase 6 Survivalist record reconciliation / Guide 13 | Records reconciled; level-up terminal playcheck open | Updated the Phase 5.3 and Phase 6 tasklists to account for later Survivalist work. Difficult-terrain travel, watched-rest surprise protection, and low-face Hit Die rerolls are implemented and transcript-tested in the dated Phase 5.3 entries. Shared group short-rest processing remains unsupported. The level-10 proficiency-then-Expertise sequence has focused TUI tests for its requirements and candidate filtering, but no terminal transcript through the normal level-up flow is documented. No gameplay code changed. | Continue Phase 6 / Guide 13 toward Phase 23 / Guide 23; npm/npx remains out of scope. |
