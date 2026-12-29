# Storyforge implementation plan

## Current checkpoint — 2026-12-29

The guide-driven goal is active. The Rust workspace is on branch
`dev-miguel-system`. Current content versions are Academy `0.1.227`, embedded
W&W `1.4-storyforge.243`, standalone W&W `1.4-storyforge.228`, D&D 2014 SRD
`0.1.42`, D&D 2024 SRD `0.1.49`, the 2014 Wizard campaign `0.1.3`, and the
2024 Wizard campaign `0.1.15`. Save schema 11 remains current. Acid Arrow now
has typed hit/miss handling, half damage on a miss, next-turn damage, upcasting,
exact migration coverage, and isolated terminal routes in both editions.

Phase 5.2 now has a playable 2024 Fighter level-one route and runtime/replay
coverage for all eight weapon mastery properties; broader class coverage
remains open. Phase 5.3 still has source-defined feat, school-progression, and
spell-data work. Phase 6 / Guide 13 continues beyond the Beautification Potion
milestone. Potioneer recipe choices, deferred choices, special stock, and
Murtlap Essence already have completed slices. Draught of Peace restores
suppressed charm/fear conditions on expiry and separately ends indifference
after supported attack and damage triggers. Broader actor, visibility, and
non-damaging harm rules remain open.

The latest all-features workspace run passed with zero failures and 3 existing
ignored checks. Formatting, locked check, and strict Clippy passed. Strict
Academy validation reported 20 scenes with no diagnostics; strict W&W and D&D
2014/2024 ruleset validation and Academy doctor also passed. The accessibility
snapshot line-ending failure is fixed and pushed in `bccf72b`. The
Shield/Magic Missile terminal regression and current strict 2014/2024 Wizard
campaign and SRD ruleset checks pass. Continue the dependency order in
[`guide-continuation-00-28.md`](guide-continuation-00-28.md); Guide 21
packaging remains out of scope.

The Draught records the exact conditions it suppresses and restores them when
the one-hour effect expires. Saved duration and provenance are retained across
event replay and save/resume. Temporary indifference is a separate condition;
attacks (including misses), positive spell damage to the drinker, and positive
damage to modeled encounter allies end that overlay while the ward remains.
Academy `.226` / embedded W&W `.242` migrate to `.227` / `.243`; standalone
W&W `.227` advances to `.228`. Focused tests and exact fingerprint migration
coverage are recorded in the [review ledger](review-ledger.md). Current doctor
fingerprints are ruleset `9bb737c86300e826a7b79edd619167f5f3da8b5602b3e52ef7ba8bf0397c5fba`
and campaign `96c77f1d6b9f804f990fcf27bd95367ea389aad9cc8c9c372d29828a294bbd16`.
The isolated transcript route confirmed a missed Rain Wraith attack ended only
indifference and that the ward remained active through save/resume. Broader
actor visibility and non-damaging harm remain outside the current model.

## Historical status snapshot — 2026-12-19

Current Academy content is 0.1.192 with embedded W&W
1.4-storyforge.204. Guide 14's bundled route connects quests, school sessions,
training, cohort standings, puzzles, and an exam. Exact prior-release save
migration and terminal resume are covered in the Phase 7 tasklist and review
ledger. The remaining Phase 5 and 6 items below stay open.

Status (2026-12-19): Phase 6 / Guide 13 is active, advancing sequentially
toward Phase 23 / Guide 23 / version `1.23.1`. Earlier phases and remaining
5.2.5/5.3 data-adapter work stay tracked at their recorded completion states.
Current content versions are Academy 0.1.192, embedded W&W 1.4-storyforge.204,
standalone W&W 1.4-storyforge.190, D&D 2014 SRD 0.1.23, and D&D 2024 SRD
0.1.28. Save schema 11 remains current. The 2024 Wizard supports a class
cantrip exchange at long rest and Arcane Recovery at short rest. The 2014
feature refreshes at the world-day boundary. Phase 5.3 implements Goblin Cunning's Gobbledegook and
magic-save effects plus Giant's Blood's capped Strength increase and
once-per-long-rest reaction against spell and authored magical hazard conditions.
Size and carrying limits now support these feats. Optional inventory weight
enforcement is available. Goblin Cunning can cross a larger opponent's space
in the current duel model. Companion traversal remains open. Metamorph
Magic supports appearance and aquatic adaptation. Ne Ustio
(W&W PDF page 81) waives concentration at slots 8–9. The Potioneer background
grants the page 34 kit and Tool proficiency in both packs; Academy migration
backfills saved Potioneer selections. Regular Customer now offers a common and an uncommon recipe choice at
creation. Academy special stock checks the selected background in core purchase
and replay, with a terminal visibility check. Older completed Potioneers can
choose missing recipes in the story view.
Natural Remedies now records its Star Grass Salve recipe as known when its
feature is acquired. Root crafting supports recipes with no check: it enforces
authored location, tool, and ingredient requirements, emits a standard result
without dice or RNG use, and replays the event. Zero duration means instant;
positive authored durations advance world time. W&W Appendix A's potion-quality
matrix is implemented with the HM-assessed Poor/Normal/Superior grade and
configured skill/tool proficiency IDs. Inventory harvesting and mixed-grade
stacks remain open. Murtlap Essence now uses the profile at the Academy
laboratory with a source-backed healing effect. Star Grass
Salve's ingredients remain unlisted; page 91's star-grass formula is for
Wound-Cleaning Potion.
Academy `.151` saves backfill the known recipe and event for characters who
already had the feature.
Novum Spirare (W&W PDF page 81) now applies a 24-hour self-targeted condition
for breathing underwater or in a vacuum, action dismissal, and immunity to
damage typed `ww.damage.inhaled-poison`. Environmental hazards and
willing-ally targets are not modeled. Ritual Casting now supports known,
leveled ritual spells on the player for Intellect characters: the command
advances one world minute, spends no slot, and blocks upcasting and cast
adjustments. Novum Spirare is the current ritual example.
Exhilaro (W&W PDF page 72) is also marked as a ritual and applies its typed
frightened-save ward for 10 minutes. Its concentration-based laughter and
incapacitation clause after one round remains unsupported.
Simple finite conditions for the player now persist outside a duel and age by
world time at ten six-second rounds per minute. Supported conditions transfer
into combat and back out when the duel ends; the configured sheet shows the
ruleset title and remaining duration. The Story actions menu also lists
supported `action_removable` conditions and routes dismissal through a
replay-checked core command. This action does not advance the minute-resolution
world clock. The first supported behavior set is Ferula's stabilization
benefit and breathing underwater or in a vacuum. Replay, RON save/resume,
minute/round expiry, duel transfer, legacy defaults, and dismissal tests pass.
Save schema 11 and content versions remain unchanged.
Save-ending effects, concentration, delayed damage, other duel-only behaviors,
and willing-ally targets remain open. Ritual casting has the scoped
player-target implementation described above.
Phase 6's Nebulus one-opponent area also passed a manual 80x24 boundary and
save-resume check: the Rain Wraith moved from 60 feet to 30 feet and entered a
20-foot-radius area centered 15 feet from the player. Full map geometry remains
open.
Spell conditions retain effective source levels for dispel checks and now keep
a defaulted actual-slot override when Fierce Spell or Resistant Spell would
otherwise cross that cutoff. Legacy snapshots use the previous fallback. The
combined TUI cast remains unverified. Nebulus (W&W PDF page 81) now has typed, replay-checked
persistent area casting in the supported one-opponent duel: range, upcast
radius, duration, concentration, movement membership, and modeled sight checks
are implemented. The area records the source's 10-mph wind threshold, but no
weather action disperses it; full map geometry and general heavy-obscurement
attack rules remain open. Melofors still lacks hearing-dependent checks and
extra targets from higher slots. Profile-defined exhaustion, Brackium Emendo,
rest recovery, and Ne Ustio's school bonus access remain covered by the current
implementation, with their manual checks listed below. Academy `.147` to
`.148` migration accepts only exact predecessor fingerprints
`f7b5c30b7a0abdaf9c00e88decd5cd4427eee499ac86bba9b482bc2344b9ad42` /
`d065671c152f705b003750561a1980f06f3b2ec7da21c639ca7e76f6a9dfe679`. The
initial implementation check passed 937 workspace tests (175 content, 390 core,
2 character math, 5 creation flow, 365 TUI), plus formatting, locked check,
strict Clippy, strict Academy/W&W/D&D 2014/D&D 2024 validation, and Academy
doctor. A later current-version check passed all 941 tests (175 content, 392
core, 2 character math, 5 creation flow, 367 TUI), formatting, locked check,
strict Clippy, strict validation, and doctor. Current doctor fingerprints are
ruleset `b87c850099bd1556952f31ba0054c7e24266e34da048551a94e5a4c0e89180df` and
campaign `27dca8986b5a0aebf29976df9e43a626d860d97b8aa4fc5982ed02e29d4f895a`.
The ritual and world-condition 80x24 reviews passed in a disposable Academy
`.137` / embedded W&W `.149` fixture migrated from `.136` / `.148`. Two ritual
casts advanced the world clock two minutes without spending slots, and the
14,400-round condition survived save/resume. The Conditions menu dismissed it
without advancing time, and the dismissal survived save/resume. The ritual
preview now appears above the long spell text. Other Phase 6 manual reviews
remain open; npm/npx packaging remains out of scope.
Veela Charm now resolves in the one-opponent duel for a visible, attracted
Humanoid. The typed action uses a Wisdom save against 8 + proficiency bonus +
Charisma modifier, grants Advantage to a hostile target, spends one long-rest
use, and applies a 600-round Charmed condition on a failed save. Positive
player damage ends that condition. Encounter authors must supply the target's
Humanoid, visibility, and attraction facts; social follow-up and the non-duel
one-hour timer remain open. Save schema 11 is unchanged because the added
opponent and condition facts default when older content is loaded. Current
doctor fingerprints are ruleset
`77128f381d7ebf95473c0e45e509bc3963ee9501946104845f36bc3150eb64d5` and
campaign `dc1defa7e0bff2feabca2c1b73ffb91a96b76ca2a532cda2dc118343ca125818`.
The duel now accepts an optional, serde-defaulted hostile spell action with a
ruleset spell ID, cast level, save DC, and separate direct/area target lists;
campaign validation checks those references and opponent save facts. Supported
hostile spells resolve once per duel, and eligible level-3 Willpower characters
can use the page-13 Spell Deflection reaction. Manual TUI review and effects
requiring unmodeled enemy caster statistics remain open.
Parseltongue remains a House feat in both W&W packs and appears by name in the
generic Languages sheet field. Protego and Protego Maxima now describe their
implemented `WhenHitByAttack` reaction: the duel saves the incoming roll,
offers a filtered spellbook or decline, and reassesses the same attack before
damage. Pending reaction state defaults absent in older saves. Academy `.116`
saves upgrade to `.117` only with exact predecessor fingerprints
`d9f84469354ee94b185acfaa54a7669f1b499aed016a9974dc8299515141a793` /
`b78875aa0dbfc1d3aefbccd5266cc8d6310d35ed963aa74c67695a2a15c63066`;
standalone `.110` saves accept the adjacent `.111` patch. The full workspace
suite, formatting, locked check, strict Clippy, strict Academy/W&W validation,
and Academy doctor pass. Current doctor fingerprints are ruleset
`1f877ddd92863788530ee3c1e91d84c5070434995c09d73bb6f12552b4fb7e13` and
campaign `26ce814342a7ea906ab031c72bb317b3b6dd205d60fda0248a6d2dcd4371c297`.
An isolated 80×24 playtest chose Protego against a saved 20-vs-AC-16 hit; the
same roll missed against AC 21 without HP loss. Decline and pending-save resume
remain open. Phase 6 / Guide 13 continues toward Guide 23 / Phase 23 / version
`1.23.1`; npm/npx remains out of scope.
The W&W duel now supports the 2014 Grapple contest when the opponent is within
five feet and the ruleset's Grappled condition opts into `GrappleContest`.
Initial and escape checks are opposed and replay-checked; the opponent spends
its turn trying to escape. Player size and free-hand state are not modeled, so
the duel assumes a Medium player and does not enforce hand availability.
Disarming remains unsupported, and the manual 80×24 Grapple playthrough is
open. Strict validation and the 791-test workspace suite pass. Current doctor
fingerprints are ruleset
`1f877ddd92863788530ee3c1e91d84c5070434995c09d73bb6f12552b4fb7e13` and
campaign `26ce814342a7ea906ab031c72bb317b3b6dd205d60fda0248a6d2dcd4371c297`.
Tagged Prone now persists until standing. The supported one-opponent duel
applies its distance-sensitive attack rules, double movement cost while
crawling, half-speed stand-up cost, and split movement. W&W Locomotor Wibbly
and Deprimo use this condition; Locomotor Mortis's existing Prone rider now
uses the same movement rules. Older movement events remain replay-compatible.
The W&W catalogs now describe the implemented Prone behavior and disclose the
one-opponent attack-type, close-range, terrain, and actor limits. All 722
workspace tests pass along with the current strict validation suite. Academy
doctor fingerprints are ruleset
`faf42e1cb7e7fac44f02b4dcb4c3c59e0b0801d908d385be22361befff3b0bed` and
campaign `40bd4735b758ee3a7d9cda64bddec988beb8a8cd4bff6ea35745ea5590f49dab`.
Omnifracto uses typed defensive-magic tags to dispel modeled Protego and
Protego Maxima conditions on a target within 90 feet. Area wards and
temporary-hit-point defenses still lack target-condition models. Point Me uses
a typed targetless effect to point the caster's wand north; the optional
Survival advantage remains a DM ruling. Prior Incantato reads the replay-checked
cast history, reveals the three most recent non-detection spells over up to
three consecutive casts, and rejects a fourth. Reparifarge ends active
Transfiguration spell conditions on the opponent using its 90-foot targeting,
spell-level check, and upcast rules; object targets and non-condition effects
remain outside the duel model. Tarantallegra applies a 60-foot ranged spell
attack; on a hit it imposes attack-roll disadvantage, grants advantage to
other attackers, and imposes Dexterity-save disadvantage. The opponent spends
its action attempting the Wisdom save and forfeits its attack; no free end-of-
turn retry occurs. A separate one-round condition makes the opponent spend its
movement once through the end of the caster's next turn when encounter
movement is configured; replay records the cost without changing separation.
Diffindo's typed
slot-based target size grows from Medium at slot 1 to Gargantuan at slot 4; the
cube-to-size mapping is an implementation convention, and additional targets
and objects remain unsupported. Diffindo now also removes the modeled
`ww.condition.incarcerous` marker in both packs; the source spell's full binding
behavior remains unmodeled. Academy .92-to-.93 checks exact prior fingerprints,
then .93-to-.94 checks `17ff4684fc9500ecf19d3725831e0a5415d96f9cc31b01c8195ad029fd2682d0`
and `79649f49dd89bebaddcff03799676ecbcd2a3adb55a2fc62723ed4ecc70f8874`;
standalone .86-to-.87 and .87-to-.88 compatibility pass. The spellbook
preview reports the maximum size for the selected slot, and its integration
test covers early rejection followed by a slot-2 cast. Core and TUI tests also
check the Incarcerous condition removal and event replay. Both W&W packs now
include Incarcerous as a level-2 Transfiguration spell for all Casting Styles.
Its failed Strength save applies the restrained condition for 24 hours
(14,400 duel rounds); attacks against the target have Advantage, its attacks
and Dexterity saves have Disadvantage, and its speed is 0. Diffindo ends the
condition. Ritual casting, anchoring against external movement, and noncombat
targets remain unsupported. Academy .94-to-.95 checks the exact prior ruleset
and campaign fingerprints; standalone .88-to-.89 patch compatibility passes.
No save schema change was needed. All 641 workspace tests and strict profile,
pack, and campaign validation pass.
Slugulus Eructo
uses a typed 60-foot ranged spell attack for 3d8 psychic damage and adds 1d8
per slot above 2nd. A hit records one opponent exhaustion level, capped at
five, and applies a one-round slug-vomiting condition that is named in the duel
log during the opponent's response. The count remains duel-scoped; exhaustion
penalties and carryover are open. The Constitution save that interrupts verbal
casting remains unsupported because duel opponents cannot yet cast spells.
Save schema 11 remains current. Academy .91-to-.92 migration checks exact prior
ruleset/campaign fingerprints; standalone .85-to-.86 compatibility passes.
Current versions are Academy 0.1.84 / embedded W&W 1.4-storyforge.92 and
standalone W&W 1.4-storyforge.86. All 631 workspace tests pass; current doctor
fingerprints are ruleset
`c37dc738b39f91ba158c2314e036b94e0b42c0a5c32a65bf3105345900a3b09f` and
campaign `bce99954a1533ed8b94d6f2553ad89bfed62f426e27ef1405551b27654dfca22`.
Stupefy now supports its optional beast target from slot 4. The beast duration
is 10 minutes at slot 4, one hour at slot 5, and eight hours at slot 6+; typed
target overrides replace the preceding slot's duration and event replay
revalidates the selected duration. Beings keep the original slot-3 and slot-4
duration progression. Save schema 11 remains current.
Manual Omnifracto TUI/save-resume playtesting remains pending. Point Me's
isolated 80x24 TUI check passed: Northfinder selected it after Wand, cast it,
and saw the north-direction message. Quit/resume preserved the known spell and
the serialized PointWandNorth cast event; terminal restoration worked on exit.
Prior Incantato's spellbook and save/resume playtest remains pending.
Reparifarge's school-filter, spell-level, upcast, and save/resume playtest also
remains pending. Tarantallegra's hit, action-cost save, skipped opponent attack, and Slugulus Eructo's attack, exhaustion display, upcast, and save/resume playtests remain pending. Stupefy's isolated 80x24 test confirmed slot-2 beast rejection, slot-4 cast, and save/resume; beings at slots 2/3/4, beasts at slots 3/5/6, and selected-target preview remain open.
Incendio's initial creature save, damage, and slot scaling are typed in both
W&W packs; its persistent bonfire and other area targets remain open. Orbis
requires known grounded status and size for the visible opponent, resolves the
initial Dexterity save and 3d6 bludgeoning damage with slot upcasting, and applies
restrained attack modifiers and Disadvantage on Dexterity saves. In a duel,
casting another concentration spell replaces Orbis and damage can break it
on a failed Constitution save. The player can spend a turn crushing the
restrained opponent or release concentration without spending a turn. The
opponent uses its action to make the Strength escape check when authored.
Authored one-opponent duels now track exact separation, one speed-limited
player move per round, opponent approach, configured basic ranges, and typed
condition speed restrictions. Map/grid movement, terrain, opportunity
attacks/reactions, and combat beyond one opponent remain open. Guide 13's live
TUI playtest is still pending.
Protego targets the caster and applies a typed +5 AC condition for up to 100
duel rounds. Protego Maxima is now a granted 2nd-level Charm with a typed +3 AC
condition and dedication upkeep. Petrificus Totalus uses the same upkeep path
for its prone and paralyzed conditions. Dedicated spells require an action at
the start of a turn; the replay-checked duel action maintains the effect, while
another main action ends it before the opponent responds. Casting any spell, a
failed Constitution save after damage, or incapacitation also ends supported
dedication effects. Legacy combat saves default upkeep to due, so schema 11
remains current. Protego Maxima's typed condition also applies its Strength and
Dexterity save damage outcomes: no damage on success and half damage on failure.
The adjustment covers immediate and save-attached delayed damage, is
declarative, and is replay-checked. Reaction casting,
sight-loss tracking, shield orientation/redirection, and the low-level
spell-attack ward remain open.
Gryffindor's Bravehearted feature now grants saving-throw Advantage against
conditions tagged Frightened unless that same condition is also tagged
DementorFear. This typed effect is configured in both W&W catalogs; actual
Dementor encounters and effects are not yet authored.
Ravenclaw's In-Depth Knowledge is also typed in both catalogs: scene checks
can identify a skill, actual proficiency adds the bonus, and proficient
Intelligence or Wisdom d20 results below 6 become 6 before Advantage or
Disadvantage selects a die. Academy `.75` to `.76` uses exact prior content
fingerprints; standalone W&W `.69` to `.70` is an adjacent compatible patch.
Phase 6 core checkpoints 1 (inventory), 2 (integer economy), 3 (magic), and
4 (crafting) pass. Root item commands now add and remove stacks and unique
items, and equip or unequip owned instances. Checkpoint 5 validates optional
item profiles and enforces minimum-level, option, and feature equipment
requirements during commands and event replay. Item definitions carry
namespaced tags and pack-configured attunement limits and requirements are
available through commands and replay. Save schema 11 is current; it migrates
earlier schemas with defaults for attunement, loot claims, recipe knowledge,
duel conditions, and quest progress. Equipped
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
Diffindo. Confringo and Expulso use replay-checked area saves and one shared
damage roll against the player and one duel opponent. Expulso also pushes the
non-center creature on a failed save. Free-space centers, additional actors,
unsecured-object effects, and general damage resistance remain unsupported.
Heightened Spell gives the selected target Disadvantage on its first save
against the spell; an area cast heightens its selected center, while other
targets and later saves remain normal. Save schema 11 reads its defaulted cast
and roll snapshots without migration.
Rictusempra now makes a ranged spell attack that incapacitates an
opponent through its next duel response; its source speed-halving clause is
not modeled. Flipendo now uses a Strength save for 1d10 bludgeoning damage on
failure and half on success, pushing 5 feet per spellcasting modifier on
failure or 5 feet on success; nonpositive modifiers push 0 feet. A failed save
also applies the typed Prone condition, which ends when the opponent stands.
Deprimo now uses
a Strength save for 5d8 bludgeoning damage against visible creatures within
120 feet, with half damage on success and one additional d8 per slot above 3rd.
Upcast dice join the selected save branch's base roll before damage is halved.
Ritual casting, prone, and flat-surface collapse remain open. Heightened Spell
uses a typed transformation to give the selected target disadvantage on its
first saving throw; area casts apply it to their selected center only. Its
defaulted cast and roll snapshots preserve schema-11 saves. Episkey is playable in both W&W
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
uses the W&W known-spell policy. Source-backed typed effects now include
Depulso's one-creature duel push, including its modifier-based distance and
slot-level increase. Object targets and the worn/carried Strength contest are
not modeled, and other W&W spell effects remain open.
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
Willpower's page-11 Resistant Spell now stages a defensive-only level increase
at one Sorcery Point per level, capped at the highest available slot. Condition
source levels carry the increase into Finite Incantatem checks; cast effects
still use their selected slot level. The spellbook uses `r` during a pending
cast, and the staged cost is spent only after a successful command.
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
damage from the attack roll. Other condition rules, individual feature
mechanics, remaining Metamagic transformations, broader spell targeting, and
multiclass progression remain open. Spell Deflection now handles authored
hostile spells in the one-opponent duel; save success, optional redirection,
and no-save spells use the PDF page 13 rules. Ranged hostile spell attacks and
effects that need unmodeled enemy caster statistics remain unsupported.
Reparifors compares its effective cure level with the condition's
recorded source level; the equal-or-higher threshold is an implementation
inference because the source does not state the comparison. Extended
Spell now doubles supported condition durations of at least one minute up to
24 hours; mapping that time to six-second combat rounds is an implementation
inference. Reparifors now heals 1d8 plus one additional d8 per slot level above
first in both W&W catalogs. Touch is represented as five feet, an implementation
mapping; targets are visible creatures without an undead or construct exclusion.
Ferula also supports its source-backed healing in both packs: twice the
spellcasting ability modifier to a visible target within 30 feet at or below
half HP. Bandaging and Medicine stabilization benefits remain open; additive
effect defaults keep save schema 10 unchanged.
Disease curing remains unsupported; the modeled named-condition cures use the
inferred source-level threshold described in Phase 6.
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
  require a confirmed long rest at a safe location to change a prepared list.
  The prepared list and rest effects replay together from the same batch.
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
  transformation to eligible typed condition effects after upcasting.
  Quickened Spell changes a one-action spell to a bonus action for 2 Sorcery
  Points; replay checks the cast and turn state, and the next action can cast
  only a cantrip unless the active Charms Lightning-Fast Wand feature grants
  its PDF page-16 exception and feature-granted Quickened Spell. The exception
  and grant are typed, validated in both W&W catalogs, and replay-checked;
  remaining transformations stay open. Spell-applied conditions record their
  source spell and effective level. W&W Finite Incantatem (PDF page 74) can end
  eligible modeled spell conditions, with explicit or random selection,
  automatic level comparison, and replay-checked spellcasting ability checks
  for higher-level effects. Jinxes' level-18 Unravelling Magic feature is a
  validated typed reference that guarantees success and is verified during
  replay. Transfiguration, legacy effects without source metadata, objects,
  non-condition effects, and targets outside the one-opponent duel remain open.
  Reparifors also requires its effective cast level to meet the recorded source
  level of the selected condition. This threshold is an implementation
  inference because the PDF names the Resistant Spell interaction but gives no
  comparison rule; conditions without source-level metadata remain eligible.
  Academy is 0.1.54 with embedded W&W 1.4-storyforge.62; standalone W&W is
  1.4-storyforge.56. Depulso's typed Knockback effect uses the source's
  60-foot range, base push formula, and 10-foot increase per slot level above
  3rd. Digitus Wibbly uses a ranged spell attack and a Dexterity save at the
  start of each target turn; the modeled opponent saves before its response
  and rolls with Disadvantage when the save fails. Replay checks save timing and
  outcome. Object targets, the worn/carried Strength contest, and additional
  actors remain unsupported. Resistant Spell records a defensive-only increase
  on condition source levels without changing ordinary cast effects. Defaulted
  condition, save-event, adjustment, and knockback fields keep save schema 11
  unchanged. Exhilaro grants Advantage only on saves that would apply a typed
  frightened condition; ritual casting and the concentration-based laughter
  effect remain unsupported. Unshakable Nerves reads its typed passive effect
  from the active character features and grants Advantage on the player's
  frightened saves. The current duel lacks hostile incoming save effects.
  All 492 workspace tests pass. Current doctor fingerprints are
  `025677c7c9e21ac406523a4da17cd9162567f90a18afd025f22b480ed824cdbf` /
  `0fe9fbe4af77ac2172216ee98df2a0376f6f7513616c78282271ae5537e833b5`.

Phase 6 snapshot (2026-12-01): Academy is 0.1.75 with embedded W&W
1.4-storyforge.83; standalone W&W is 1.4-storyforge.77. Point Me uses a
typed self-only targetless effect to point the caster's wand north; its
possible Survival advantage is a DM ruling. Omnifracto uses a
90-foot target and a typed condition tag to end all modeled defensive spell
effects on that target. Protego and Protego Maxima carry the tag. Protego
Totalum, Repello Inimicum, and temporary-HP defenses remain unmodeled as target
conditions. Locomotor Wibbly applies the typed one-round Prone condition on hit;
its one-opponent range rules and standing movement remain unsupported.
Locomotor Mortis uses its 90-foot Wisdom save and applies speed-halving and
Dexterity-save Disadvantage for ten rounds on failure. When the cursed opponent
moves, core resolves a replay-checked Dexterity save without the curse's own
save Disadvantage; failure applies Prone and 2d4 bludgeoning damage through
typed resistance. Genu Recurvatum uses a 60-foot ranged spell attack that
applies a ten-round half-speed condition on a hit. Academy .82-to-.83 checks
exact prior fingerprints; standalone .76-to-.77 patch compatibility is covered.
Prior Incantato reads saved spell-cast events and records the most recent
eligible spell for replay; it permits three consecutive casts, then rejects
until another spell resets the sequence. Save schema 11 remains current. All
588 workspace
tests pass; formatting, locked check, strict Clippy, strict Academy,
embedded/standalone W&W validation, strict D&D 2014/2024 validation, and Academy
doctor pass. Current fingerprints are ruleset
`a6cf164db8b88aa5716bd14396e10c2dfa2bcec908db818f004f04534beee47d` and
campaign `3fc0108b8bb7177c22f1d1f179e5ceb066fa20affc34cc3bf76f2c47a30f6f8e`.
Manual Locomotor Wibbly, Omnifracto, Locomotor Mortis, and Prior Incantato
TUI/save-resume checks remain pending. Phase 6 / Guide 13 remains active toward Phase 23 /
version `1.23.1`; npm/npx stays out of scope.

Phase 6 current status (2026-12-02): Academy is 0.1.89 with embedded W&W
1.4-storyforge.97; standalone W&W is 1.4-storyforge.91. Impedimenta from W&W
PDF page 77 now applies a failed-Wisdom-save condition for up to 1 minute,
with half speed, -2 AC, -2 Dexterity saves, and an end-of-turn Wisdom save.
Typed conditions now support signed AC and saving-throw modifiers. The duel
does not model reactions or the source's delayed one-action spell roll. Save
schema 11 is unchanged. The exact .96-to-.97 migration checks ruleset and
campaign fingerprints `6d675514596cf9574cf6b3537fa26e177507f790ceb5343d1a5e3dd39e90ed94`
and `7eece12703558520a852e6d29501a93e57e9114c9c36829129aed243c7ce67cd`;
standalone .90-to-.91 patch compatibility passes. All 649 workspace tests,
formatting, locked check, strict Clippy, Academy, standalone W&W, D&D 2014 and
2024 validation, and Academy doctor pass. Current doctor fingerprints are
ruleset `a73119ba0802691eab3ad876894298adfd28850c6d6d74a5ec5ed809eb1d6c28`
and campaign `cfd10b95841ad34724c580fe521c8a1d07d21a3b54c0f0a0b78a0166f3c95193`.
Manual Impedimenta TUI and save-resume checks remain pending. Phase 6 / Guide
13 remains active toward Phase 23 / version `1.23.1`; npm/npx remains out of
scope.

- [x] Implement Willpower's PDF page-11 Fierce Spell independently of its
  learned Metamagic options, with a class-level unlock, typed Sorcery Point
  costs, an effective-level cap against the highest available slot, direct and
  targeted command replay, and a staged `h` spellbook control. Save schema 11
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
  preserve prior saves without changing schema 11.
- [x] Implement Jinxes' Forceful Magic (W&W PDF page 18) as a typed damage-dice
  feature in both W&W catalogs. The first resolved roll receives the bonus;
  shared area damage applies it once, and replay validates the recorded dice.
  Academy .108-to-.109 exact-fingerprint and standalone .102-to-.103 adjacent
  patch save upgrades pass. Save schema 11 remains current.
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

- Guide 14 prework covers core quest evaluation, root event replay, schema-11
  persistence, optional campaign quest catalogs, cross-reference validation,
  and the six journal categories. An isolated Academy fixture plays a main
  quest and a side quest through rewards and resume. Phase 6 / Guide 13 remains
  active until its open runtime work is complete.
- [ ] Add quest deadlines, remaining journal details, classes, cohort points,
  puzzles, hints, bypasses, and exams.

## Phase 8: NPCs, factions, and companions

- [ ] Add memories, relationships, faction ledgers, party capacity, companion
  control, personal quests, and departure rules.

## Phase 9: deeper combat and AI

- [ ] Add companions in combat, cover, hazards, reactions, objectives, morale,
  surrender, boss phases, and explainable deterministic AI.
- [x] Support inventory-backed item retrieval through validated battlefield
  interactions. The courtyard playtest covers the award and resume.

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

Phase 6 update (2026-12-03): Obscuro now applies its failed-Dexterity-save
blindfold in both W&W packs. The opponent has Disadvantage on attacks,
attacks against it have Advantage, and its next response spends its action to
remove the blindfold instead of attacking. Replay validates the action event;
the separate `until_dispelled` condition tag preserves the blindfold across
round countdown. A finite condition with `action_removable` still expires on
time. Ritual casting and combat beyond one opponent remain unsupported.

Phase 6 update (2026-12-03): Colloshoo now targets a visible, explicitly
authored shod opponent within 90 feet. A failed Dexterity save applies
Restrained for one minute; a failure by 5 also applies Prone. The opponent
uses a configured Strength check against the caster's saved DC to remove its
shoes, or spends its action taking them off when no check modifier exists.
Unknown shoe status rejects before slot or random-stream changes. Old saves
read the new optional shoe field as unknown, so schema 11 remains current.
Academy is 0.1.92 / embedded W&W 1.4-storyforge.100 and standalone W&W is
1.4-storyforge.94. Academy .99-to-.100 checks exact prior ruleset/content
fingerprints `56f58aa6b1e9c62ad213b515254c39daf4901d70dfa80479bf75a77374f57301`
/ `4b1a64cc3eed6d82d4acdc552242eebcb0cd5e1ae8c8edbd69ccf53de7dd9ea7`;
standalone .93-to-.94 patch compatibility passes. Current doctor fingerprints
are `e5cec6d5c416683c43f3534b8985ee68cee0835ac81e946494b467569ee88339` /
`f14777b7c7d57784eeaa822066965c7e8d7b1d06a99fe1690021fa331f0e0040`.
All 665 workspace tests pass. Formatting, locked check, strict Clippy, strict
Academy and standalone W&W validation, D&D 2014/2024 validation, and Academy
doctor pass. Manual TUI testing remains pending. Phase 6 / Guide 13 continues
toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope.

Phase 6 update (2026-12-03): Healing School's Accelerated Recovery now uses a
typed `BonusSpellHealing` feature effect in both W&W packs. It adds 2 plus the
effective spell level to healing from leveled spells; event replay recomputes
the modifier for both ordinary and ability-based healing. Academy .100-to-.101
checks the exact prior fingerprints `e5cec6d5c416683c43f3534b8985ee68cee0835ac81e946494b467569ee88339`
/ `f14777b7c7d57784eeaa822066965c7e8d7b1d06a99fe1690021fa331f0e0040`, and
standalone W&W .94-to-.95 accepts adjacent patch saves. No persistent field
changed; save schema 11 remains current. Academy is 0.1.93 / embedded W&W
1.4-storyforge.101; standalone W&W is 1.4-storyforge.95. All 670 workspace
tests and required checks pass. Current doctor fingerprints are
`851362778b8c241aa12b1e00d893569cbce9e2e875ca69f3743109b2c9281e19` /
`d32edbc76df1b937d62d52b2312fa53934ea361630994bb40d7158dea0f26a0a`. Manual
TUI playtesting remains pending. Phase 6 / Guide 13 continues toward Guide 23
/ Phase 23 / version `1.23.1`; npm/npx remains out of scope.

Phase 6 update (2026-12-03): Charms' level-6 Target Practice now adds half the
Dexterity modifier, rounded up, to spell attack rolls in both W&W packs. The
typed `BonusHalfDexterityToSpellAttack` effect is recomputed during replay;
spell save DCs remain unchanged. No persistent field changed, so save schema
11 remains current. Academy `.101` to `.102` checks exact previous fingerprints
`851362778b8c241aa12b1e00d893569cbce9e2e875ca69f3743109b2c9281e19` /
`d32edbc76df1b937d62d52b2312fa53934ea361630994bb40d7158dea0f26a0a`; standalone
W&W `.95` to `.96` accepts adjacent patch saves. Academy is 0.1.94 / embedded
W&W 1.4-storyforge.102, and standalone W&W is 1.4-storyforge.96. All 674
workspace tests, formatting, locked check, strict Clippy, strict Academy/W&W,
D&D 2014/2024 validation, and Academy doctor pass. Current doctor fingerprints
are `99c7c3aa0e2770fc92b11268ff99dab37841458ddce738d0045c8999d5d7c7b9` /
`5ad6dc950d2427bd2e3c584341f5c9e00e031800674f5c3131fe8d189489e5b2`. Manual
TUI checks remain pending. Phase 6 / Guide 13 continues toward Guide 23 / Phase
23 / version `1.23.1`; npm/npx remains out of scope.

Phase 6 update (2026-12-03): Healing School's level-10 Phoenix Song grants
Persuasion proficiency and Advantage on Charisma checks tagged `EasePain` or
`MaintainComposure`. Typed ability-check tags default to empty when loading
older content. The passive combines with authored check mode using normal
Advantage/Disadvantage cancellation. Both W&W catalogs define the feature and
content validation restricts it to atomic features with unique, nonempty tags.
No persistent field changed; save schema 11 remains current. Academy `.102`
to `.103` checks exact prior fingerprints
`99c7c3aa0e2770fc92b11268ff99dab37841458ddce738d0045c8999d5d7c7b9` /
`5ad6dc950d2427bd2e3c584341f5c9e00e031800674f5c3131fe8d189489e5b2`;
standalone W&W `.96` to `.97` accepts adjacent patch saves. Academy is
0.1.95 / embedded W&W 1.4-storyforge.103; standalone W&W is 1.4-storyforge.97.
All 677 workspace tests, formatting, locked check, strict Clippy, strict
Academy and W&W, D&D 2014/2024 validation, and Academy doctor pass. Current
doctor fingerprints are
`c90a9ff5bb6f78435ee41cd0e87c20c56505cce80c37e2a387f29aeb31a225df` /
`dbe7acab5fa03f90102a869b4686c04fc579d835b3e9f42ad3d7db3ef6e79dda`.
Manual TUI playtesting remains open. Phase 6 / Guide 13 continues toward
Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope.

Phase 6 update (2026-12-03): Magizoology's Folio Bruti now adds Intelligence to
proficient Magical Creatures checks in both W&W packs. The typed
`AddAbilityModifierToProficientSkillCheck` effect leaves the normal check
ability modifier and proficiency bonus intact. Content validation checks its
skill reference and restricts it to atomic features. No persistent save field
changed; schema 11 remains current. Academy `.103` to `.104` requires exact
prior fingerprints `c90a9ff5bb6f78435ee41cd0e87c20c56505cce80c37e2a387f29aeb31a225df`
/ `dbe7acab5fa03f90102a869b4686c04fc579d835b3e9f42ad3d7db3ef6e79dda`;
standalone W&W `.97` to `.98` accepts adjacent patch saves. Academy is 0.1.96 /
embedded W&W 1.4-storyforge.104; standalone W&W is 1.4-storyforge.98. All 680
workspace tests, formatting, locked check, strict Clippy, strict Academy/W&W,
D&D 2014/2024 validation, and Academy doctor pass. Current doctor fingerprints
are `088e23a36e72984c6c505fa343327281da8fa084354def13bcb4a789fc2972cc` /
`f838b973e2d981b516bdce27aefe60e7700d548d6868db6a026f1f56980f4d44`. Manual
TUI playtesting remains open. Phase 6 / Guide 13 continues toward Guide 23 /
Phase 23 / version `1.23.1`; npm/npx remains out of scope.


Phase 6 update (2026-12-03): Magizoology's level-10 Monster Hunting now grants
Advantage to Wisdom checks tagged for tracking a Hunted creature and
Intelligence checks tagged for recalling information about it. Both W&W packs
use typed `TrackHuntedCreature` and `RecallHuntedCreature` scene-check tags; the
feature effects apply only to the matching ability and tag. Track study,
automatic identification, a persistent Hunted marker, and direction/distance
sensing remain open until creature facts are modeled. No persistent save field
changed; schema 11 remains current. Academy `.104` to `.105` requires exact
prior fingerprints `088e23a36e72984c6c505fa343327281da8fa084354def13bcb4a789fc2972cc`
/ `f838b973e2d981b516bdce27aefe60e7700d548d6868db6a026f1f56980f4d44`;
standalone W&W `.98` to `.99` accepts adjacent patch saves. Academy is 0.1.97 /
embedded W&W 1.4-storyforge.105; standalone W&W is 1.4-storyforge.99. All 683
workspace tests, formatting, locked check, strict Clippy, strict Academy/W&W,
D&D 2014/2024 validation, and Academy doctor pass. Current doctor fingerprints
are `9d33849686af1e4cb42b86299c83e57e0a50ddf405211ce7d5078a29b066d11a` /
`352871df58ff16cfdc02f8d1d6454e4f8f5feb21d35d0c1951e77b0cbb05ed44`. Manual
TUI test remains open. Phase 6 / Guide 13 continues toward Guide 23 / Phase 23 /
version `1.23.1`; npm/npx remains out of scope.

Phase 6 update (2026-12-03): Jinxes' Dark Traces now grants Advantage on
Investigation, Insight, or Perception checks tagged to detect Dark magic or a
Dark wizard. Both W&W packs declare `GrantSkillCheckAdvantage` with typed
`DetectDarkMagic` and `DetectDarkWizard` tags. Core applies the passive only
when both the skill and a situation tag match. Content validation rejects
missing, empty, or duplicate skill/tag declarations and disallows the passive
outside atomic features. Authored tags express the situation; validating their
narrative truth remains a content-author responsibility. No persistent save
field changed; schema 11 remains current. Academy `.105` to `.106` requires
exact prior fingerprints `9d33849686af1e4cb42b86299c83e57e0a50ddf405211ce7d5078a29b066d11a`
/ `352871df58ff16cfdc02f8d1d6454e4f8f5feb21d35d0c1951e77b0cbb05ed44`;
standalone W&W `.99` to `.100` accepts adjacent patch saves. Academy is 0.1.98 /
embedded W&W 1.4-storyforge.106; standalone W&W is 1.4-storyforge.100. All 686
workspace tests, formatting, locked check, strict Clippy, strict Academy/W&W,
D&D 2014/2024 validation, and Academy doctor pass. Current doctor fingerprints
are `8d054c5d6eca0a71a5c7def15a8c7c9a80dd0f352801a411c2dcacd86765b6c9` /
`da7ac2821bf1ebb02cc33217a9e62dc05a7009f75377ef53c0f8ead1d9401896`. Manual
TUI checks remain pending. Phase 6 / Guide 13 continues toward Guide 23 /
Phase 23 / version `1.23.1`; npm/npx remains out of scope.

Phase 6 update (2026-12-03): Magizoology's level-10 Survivalist now has source-backed Herbology-or-Survival proficiency and Expertise choices in both W&W packs. The level-up flow requires those dependent picks only when Survivalist is chosen, and the Expertise list is filtered to proficient skills. The implementation follows readable W&W PDF page 25. Travel terrain, resting watch, and Hit Dice benefits for the group remain open pending party and rest-group state. No persistent field changed; save schema 11 is current. Academy .106 to .107 checks predecessor ruleset/campaign fingerprints 8d054c5d6eca0a71a5c7def15a8c7c9a80dd0f352801a411c2dcacd86765b6c9 / da7ac2821bf1ebb02cc33217a9e62dc05a7009f75377ef53c0f8ead1d9401896; standalone W&W .100 to .101 accepts adjacent patch saves. Academy is 0.1.99, embedded W&W is 1.4-storyforge.107, and standalone W&W is 1.4-storyforge.101. The full suite passes (690 tests), along with fmt, locked check, strict Clippy, strict campaign and ruleset validation, and Academy doctor. Current doctor fingerprints are d33183a2f0f29573ec15c6867260b97d057b39e938c141fde87bc5751224926d / 5ac36ea272190f06c484ea376473c1efe11b9b699690a11bf44cabb8b695db5b. Manual TUI review remains open. Phase 6 / Guide 13 continues toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope.

Phase 6 update (2026-12-03): `VisibleBeingWithin` now excludes Beasts by default. Magizoology's level-one Caretaker adds the typed `AllowHealingSpellsOnBeasts` permission for known Healing spells using that target rule; core checks it during cast validation, and the spellbook uses the same query before offering the opponent. Rennervate targets a visible being within 10 feet in both packs. Anapneo's stabilization and range remain open because the current game state has no dying/stable model. No persistent field changed; save schema 11 remains current. Academy `.107` migration checks exact predecessor fingerprints d33183a2f0f29573ec15c6867260b97d057b39e938c141fde87bc5751224926d / 5ac36ea272190f06c484ea376473c1efe11b9b699690a11bf44cabb8b695db5b; standalone W&W `.101` to `.102` accepts adjacent patch saves. Current versions are Academy 0.1.100, embedded W&W 1.4-storyforge.108, and standalone W&W 1.4-storyforge.102. All 695 tests, `cargo fmt --all`, locked workspace check, strict Clippy, strict Academy/W&W validation, and Academy doctor pass. Doctor fingerprints are 5ca13e94cb8ca095b90c6e0b2757dca4784e4607c39a8aab8752aa43a5f43b97 / bb2bcd96aa7549116aff0e650f9d404ec3c1d669120380fac8bc09bcbf3d1041. The manual TUI check remains open. Phase 6 / Guide 13 continues toward Guide 23 / Phase 23 / version 1.23.1; npm/npx remains out of scope.

Phase 6 update (2026-12-03): Charms' Protective Enchantments now doubles the radius of modeled Charm spheres through the typed `DoubleCharmAreaSize` feature effect. Other schools and unsupported area shapes do not receive this effect. Resolution and event replay validate the same radius. No persistent field changed; schema 11 remains current. Academy `.109` to `.110` requires the exact prior ruleset/campaign fingerprints `3f53f4b0cd0e3aa64bae77bcb2a90c450a6dd6d56279043ddcbd7a88ff4fe31c` / `c4bb13169234097b6d3430a0d42bdc48eb936525f22a134c774b590165acc25b`; standalone W&W `.103` to `.104` accepts adjacent patch saves. All 704 workspace tests pass, along with formatting, locked check, strict Clippy, strict Academy/W&W validation, and Academy doctor. Current doctor fingerprints are `f1a81191d2ced9b080d0569815b383c57a3ed31965e14145a7ed8507c61417d9` / `82557a49a1bbc686bee37e6d4f5645afca547b0a076f6a6d44e5320e6de27e8d`. Manual TUI playtesting remains open. Phase 6 / Guide 13 continues toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope.

Phase 6 update (2026-12-03): Jinxes' Magical Adrenaline now spends one Hit Die
and one proficiency-bonus use as a replay-checked duel bonus action. It heals
by the rolled class die plus Constitution modifier, capped at maximum HP. The
Hit Dice resource maximum is total level and a long rest restores half the pool,
minimum one; long rests restore all Magical Adrenaline uses. Existing resource
storage keeps save schema 11 unchanged, and older saves derive new pools full.
Both W&W sheets show Hit Dice. Academy `.110` to `.111` requires exact previous
ruleset/campaign fingerprints `f1a81191d2ced9b080d0569815b383c57a3ed31965e14145a7ed8507c61417d9`
/ `82557a49a1bbc686bee37e6d4f5645afca547b0a076f6a6d44e5320e6de27e8d`;
standalone `.104` to `.105` accepts adjacent patch saves. Academy is 0.1.103,
embedded W&W is 1.4-storyforge.111, and standalone W&W is 1.4-storyforge.105.
All 709 workspace tests, formatting, locked check, strict Clippy, strict
Academy/W&W validation, and Academy doctor pass. Current doctor fingerprints
are ruleset `5c4b5b9b806f1a1240044dfc75ce79618052976ae8f3fc95e7606b66e6a29ce3` /
campaign `9dc19a419ebdc7f863c702603ccda7227de4c95cac57f997737988dc77ddf584`.
Manual TUI playtesting remains open. Phase 6 / Guide 13 continues toward Guide
23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope.

Phase 6 update (2026-12-04): Anapneo now targets a visible living duel opponent
within 30 feet after the opponent is Downed at 0 HP. A typed `Stabilize` effect
records the Stable transition; a newly downed opponent stays in the encounter
for a later action, and stabilizing the opponent ends the duel as Victory.
Replay validates both transitions. Optional serde-default life-state fields
fall back to HP for older saves, so schema 11 remains current. Player 0-HP
defeat still ends the duel immediately; player death saves and recovery remain
outside the one-opponent model. Academy `.112` to `.113` accepts the exact
previous fingerprints `6722c088c3ef33fff0338737712353dbc4d5bdd4549040fab504aa682500a5cb`
/ `57ccd0c6128140bcfaabbd23a64eb2410c259cbe51732a589fc6d278bf153c11`;
standalone W&W `.106` to `.107` accepts adjacent patch saves. All 716 workspace
tests pass, along with formatting, locked check, strict Clippy, strict Academy,
W&W, 2014 and 2024 validation, and Academy doctor. Current doctor fingerprints
are ruleset `ffa847a223c87c2577eda7dbac56f4808b58303ef97b4fe60ab72548d6d8c1ba`
/ campaign `3aee006aa8ed55e599bf91b7db24774598f30697857de778dfded35cd121b8c2`.
Manual Anapneo TUI playtesting remains pending. Phase 6 / Guide 13 continues
toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope.

Phase 5.3 content update (2026-12-04): The W&W PDF's page 54 Parseltongue
Innate Feat is selectable through the level-one House feat choice in both W&W
packs. Its feature text describes speaking with snakes and snake-like beasts,
and a typed `Language` proficiency stores the choice on the character. The
generic configured sheet now has a `Languages` field that resolves and shows
“Parseltongue”; the existing Features field continues to show the full feature
description. No pack-specific sheet layout or save field was added. Academy
`.114` to `.115` migration requires the exact predecessor ruleset/campaign
fingerprints `51b9db01e16458a1fb899d8cd5956d1f6f669ccef8e35ae8ab14fb15aeabbff6`
/ `6a12e397ef303d56c8d9676807bf3300e711e4c927dc61ab4992dbf60692461f`;
standalone `.108` to `.109` adjacent patch saves remain compatible. Save schema
11 is unchanged. All 722 workspace tests, formatting, locked check, strict
Clippy, strict Academy/embedded and standalone W&W, D&D 2014/2024 validation,
and Academy doctor pass. Current doctor fingerprints are ruleset
`faf42e1cb7e7fac44f02b4dcb4c3c59e0b0801d908d385be22361befff3b0bed` /
campaign `40bd4735b758ee3a7d9cda64bddec988beb8a8cd4bff6ea35745ea5590f49dab`.
Manual in-TUI inspection of the Parseltongue pick remains open, as do the other
W&W feat choices and language-aware dialogue. Phase 6 / Guide 13 remains
active toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx stays out of
scope.



Phase 6 update (2026-12-04): Updated Protego and Protego Maxima descriptions in both W&W packs to reflect the implemented reaction prompt and saved-roll reassessment. Academy `.116` / `0.1.108` saves upgrade to `.117` / `0.1.109` only with exact fingerprints `d9f84469354ee94b185acfaa54a7669f1b499aed016a9974dc8299515141a793` / `b78875aa0dbfc1d3aefbccd5266cc8d6310d35ed963aa74c67695a2a15c63066`; standalone `.110` to `.111` accepts adjacent patch saves. Save schema 11 remains current. The full workspace suite and strict validation pass; current doctor fingerprints are `4230b27ae94a232c092e39fd592d05114fd6c7fdcf94ed63ce0c6956258f88bd` / `5b371b5a60499bdebafcf45a859ab271185b3e18956e571281c448b21d2ae3da`. An 80×24 playtest selected Protego and confirmed the saved 20-vs-AC-16 hit missed against AC 21 without HP loss. Manual decline and pending-save resume remain open. Phase 6 / Guide 13 continues toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope.

Phase 6 update (2026-12-04): Added defaulted class-progression feature grants,
replay-checked Willpower level-up application, and the W&W Spell Deflection
feature at Willpower level 3 in both catalogs. Academy `.117` to `.118` accepts
only exact predecessor fingerprints `4230b27ae94a232c092e39fd592d05114fd6c7fdcf94ed63ce0c6956258f88bd` /
`5b371b5a60499bdebafcf45a859ab271185b3e18956e571281c448b21d2ae3da` and
backfills the feature for saved level-3 Willpower characters; standalone
`.111` to `.112` accepts the adjacent patch. Save schema 11 is unchanged.
Focused progression, content, and save-migration tests pass; strict standalone
W&W and Academy validation and Academy doctor pass. Current doctor fingerprints
are ruleset `c8efc6987cdd609c5d41a9b71e14eee1e8b3a5225594ee1ba5b6243827c2a8b1`
/ campaign `9124cdad1b2e55cd4dc8aca9be7c5b8a1858c36c81b005ddaf8407e01ba8d4a1`.
Spell Deflection still lacks hostile-spell targeting, reaction resource
spending, save resolution, redirection, and TUI support. Guide 13 / Phase 6
remains active toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains
out of scope.

Phase 6 update (2026-12-04): Added an optional, serde-defaulted hostile spell
action to the two-combatant duel setup. It records the ruleset spell ID, cast
level, save DC, directly targeted combatants, and area members. Campaign
validation checks the spell reference and level, unique target membership,
area membership facts, and opponent saving throw modifiers. Older encounter
and save data default the action to absent; save schema 11 remains current.
Focused core/content tests pass. Enemy-turn resolution, Spell Deflection
eligibility and spending, automatic save success, redirection, and TUI choice
remain open. Phase 6 / Guide 13 remains active toward Guide 23 / Phase 23 /
version `1.23.1`; npm/npx remains out of scope.

Phase 6 update (2026-12-04): Pending hostile spells now have optional,
serde-defaulted combat state and a replayable offer event. A focused core test
checks event application and save/resume; legacy combat payloads still load
without pending spell state. Save schema 11 is unchanged. This completes only
pending-state persistence: enemy-turn casting, eligibility, reaction costs,
save outcomes, redirection, and TUI choice remain open. Phase 6 / Guide 13
continues toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of
scope.

Phase 6 update (2026-12-04): Spell-effect resolution now accepts an optional,
validated caster save DC override, and event application checks the same value.
The focused test confirms that an explicit DC is used and a forged DC is
rejected; ordinary player casts continue using the character's derived DC.
This is resolver plumbing only and is not yet connected to enemy-turn casts.
No persistent field, save schema, or content version changed. Phase 6 / Guide 13
remains active toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains
out of scope.

Phase 6 update (2026-12-04): Added a serializable no-roll automatic-success
application for spell saving throws. The resolver selects the success branch
without rolling a save or consuming a one-use save penalty; replay checks the
explicit caster DC and internal designated target, and rejects altered or
unauthorized applications without mutation. Focused coverage verifies zero
save-roll RNG consumption, penalty preservation, RON round-trip, and replay
rejection. This capability is not connected to an enemy action or an active
Spell Deflection reaction yet; reaction eligibility and cost, redirection,
decline/use, and TUI support remain open. No persistent field or save schema
changed; schema 11 and content versions remain current. Full workspace
verification passes. Phase 6 / Guide 13 remains active toward Guide 23 / Phase
23 / version `1.23.1`; npm/npx remains out of scope.

Phase 6 update (2026-12-04): Core now exposes `spell_deflection_options` for a
pending hostile spell. It checks active feature ownership, whether the player
knows the spell, original player target/area membership, and available
Sorcery Points. The result includes cost, range, legal opponent redirect
choices, and whether the spell has a saving throw. W&W PDF page 13 confirms
that no-save spells are still deflectable; they have no effect on the player.
The query now classifies the actual cast effect plan after slot upcasting or
caster-level cantrip scaling, rather than checking only base effects. The
hostile action records caster level for this purpose, validates 1–20, and
defaults omitted legacy values to 1. A focused test covers upcast and scaled
cantrip saves, invalid levels, and the legacy default. All 744 workspace tests
pass with formatting, locked check, strict Clippy, strict Academy/W&W
validation, and Academy doctor. Save schema 11, content versions, and doctor
fingerprints remain unchanged. The query remains read-only; enemy-turn
scheduling, reaction execution and spending, spell outcome application, and
TUI choice remain open. Phase 6 / Guide 13 continues toward Guide 23 / Phase
23 / version `1.23.1`; npm/npx remains out of scope.

Phase 6 update (2026-12-04): Campaign validation now shares core's documented
`spell_effects_for_cast_level` helper for hostile actions. Area membership and
opponent saving throw modifiers are checked against effects active at the
authored slot and caster levels, rather than every possible scaling branch.
Focused coverage checks an upcast-only area/save at base and higher slots and a
cantrip save before and after its level threshold. The helper is public so
runtime and content validation use one deterministic expansion rule. No
campaign content/version, save field, or schema changed. All 745 workspace
tests, format check, locked check, strict Clippy, strict Academy/W&W validation,
and Academy doctor pass. Doctor fingerprints remain ruleset
c8efc6987cdd609c5d41a9b71e14eee1e8b3a5225594ee1ba5b6243827c2a8b1 / campaign
9124cdad1b2e55cd4dc8aca9be7c5b8a1858c36c81b005ddaf8407e01ba8d4a1.
Enemy-turn execution, reaction costs and choice, save outcomes, redirection,
and TUI support remain open. Phase 6 / Guide 13 continues toward Phase 23 /
Guide 23 / version 1.23.1; npm/npx remains out of scope.

Phase 6 update (2026-12-07): The enemy turn now resolves an encounter-authored
hostile spell once per duel when its supported effect plan is active. Runtime
and replay share the same cast-level spell expansion, encounter action checks,
and direct-target/area geometry validation. A replayable
`CombatHostileSpellCast` event records ordered effect applications; altered
cast facts are rejected without mutation. Supported effects include direct
damage, conditions, saving throws, and the existing shared-damage area-save
shape. Spell attacks and effects that require enemy spell-attack or casting
ability values remain unsupported. The spell currently resolves immediately;
reaction eligibility, point spending, automatic save success, redirection,
and the TUI choice are still open. It does not add or migrate save fields;
schema 11, Academy 0.1.110, embedded W&W 1.4-storyforge.118, and standalone
W&W 1.4-storyforge.112 remain current. All 748 workspace tests, formatting,
locked check, strict Clippy, strict Academy/W&W validation, and Academy doctor
pass. Doctor fingerprints remain ruleset
c8efc6987cdd609c5d41a9b71e14eee1e8b3a5225594ee1ba5b6243827c2a8b1 / campaign
9124cdad1b2e55cd4dc8aca9be7c5b8a1858c36c81b005ddaf8407e01ba8d4a1. Phase 6 /
Guide 13 remains active toward Phase 23 / Guide 23 / version 1.23.1; npm/npx
remains out of scope.

Phase 6 update (2026-12-07): Eligible hostile spells now pause for the
Willpower Spell Deflection reaction. The TUI offers no redirect, each legal
redirect target, or decline; decline resolves the spell normally. Deflection
charges twice the spell's cast level in Sorcery Points, automatically succeeds
on a save, and redirects the effect when a target is chosen. A spell without
a save has no effect unless redirected. Replay checks the target, application
list, and exact resource snapshots; forged resource data leaves state unchanged.
Campaign validation requires enemy save modifiers when a legal redirect can
reach the opponent. Save schema 11 and current content versions remain
unchanged. All 753 workspace tests pass, along with format check, locked check,
strict Clippy, strict Academy/W&W validation, and Academy doctor. Doctor
fingerprints remain ruleset
c8efc6987cdd609c5d41a9b71e14eee1e8b3a5225594ee1ba5b6243827c2a8b1 / campaign
9124cdad1b2e55cd4dc8aca9be7c5b8a1858c36c81b005ddaf8407e01ba8d4a1. Manual
80x24 playtesting remains open; Phase 6 / Guide 13 continues toward Phase 23 /
Guide 23 / version 1.23.1. npm/npx remains out of scope.

Phase 6 review follow-up (2026-12-07): The hostile spell reaction regression
test now renders at 80x24, verifies the initial deflection and legal redirect
choices, moves the selection to decline, and confirms the selected option is
scrolled into view. This covers terminal viewport visibility in automation;
manual testing of deflection, decline, redirection, point spending, and a save
resumed while the prompt is open remains outstanding. All 754 workspace tests,
format check, locked check, strict Clippy, strict Academy/W&W validation, and
Academy doctor pass. Content versions, schema 11, and the doctor fingerprints
remain unchanged. Phase 6 / Guide 13 remains active toward Phase 23 / Guide 23 /
version 1.23.1; npm/npx remains out of scope.

Phase 6 hostile ranged attack update (2026-12-07): Enemy hostile spell actions
can now author an optional ranged spell attack bonus. Cast-plan validation
requires it only when the selected slot/caster-level plan contains a ranged
attack. Runtime resolves the enemy's attack against the player or redirected
target using the enemy's condition-based roll mode; replay verifies the bonus,
roll mode, target AC, and on-hit effects. Spell Deflection can redirect a
no-save spell attack and pays its usual resource cost. The optional field
defaults absent in older actions, so save schema 11 and content versions stay
unchanged. Casting-ability-dependent enemy effects and remaining unsupported
duel geometry stay open. All 754 workspace tests, format check, locked check,
strict Clippy, strict Academy/W&W validation, and Academy doctor pass. Phase 6 /
Guide 13 remains active toward Phase 23 / Guide 23 / version 1.23.1; npm/npx
remains out of scope.

Phase 6 hostile casting modifier update (2026-12-07): Hostile spell actions
now accept an optional, range-checked enemy spellcasting ability modifier.
Cast-plan validation requires it when the active effects use it. Runtime and
replay apply it to `CastingAbilityDamage` and `Knockback`; tests verify
Sagittario-shaped damage and Depulso-shaped movement, including rejection of a
forged modifier. The optional field defaults absent in legacy encounter actions,
so save schema 11 and content versions remain unchanged. All 755 workspace
tests pass; formatting, locked check, strict Clippy, strict Academy/W&W
validation, and Academy doctor pass. Current doctor fingerprints are ruleset
`c8efc6987cdd609c5d41a9b71e14eee1e8b3a5225594ee1ba5b6243827c2a8b1` / campaign
`9124cdad1b2e55cd4dc8aca9be7c5b8a1858c36c81b005ddaf8407e01ba8d4a1`. Manual
80x24 Spell Deflection playtesting and the remaining Phase 6 spell/effect and
duel-geometry work remain open. Phase 6 / Guide 13 remains active toward Phase
23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope.

Phase 6 player-side typed resistance update (2026-12-07): The ruleset DSL now
supports feature-only `ResistDamageType`. Spell and movement-trigger damage to
the player halves after any save adjustment; runtime and replay read the same
active character features, and replay rejects a forged resistance marker.
Basic attacks remain untyped, and timed or condition-granted resistance is not
modeled. No campaign content, content version, or save field changed. The new
core replay test and ruleset feature-only validation test pass. All 757
workspace tests pass; formatting, locked check, strict Clippy, strict Academy
and W&W validation, and Academy doctor pass. Doctor fingerprints remain ruleset
`c8efc6987cdd609c5d41a9b71e14eee1e8b3a5225594ee1ba5b6243827c2a8b1` / campaign
`9124cdad1b2e55cd4dc8aca9be7c5b8a1858c36c81b005ddaf8407e01ba8d4a1`. Phase 6 /
Guide 13 remains active toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx
remains out of scope.

Phase 6 visible-target blindness update (2026-12-07): Added the typed
`ConditionTag::Blinded` and made policies that require a visible opponent
reject casts when that condition affects the player. The same eligibility
query drives spellbook availability, runtime casts, and replay validation.

Phase 6 player Obscuro removal (2026-12-07): The player can now spend a duel
action to remove one active `ActionRemovable` condition that has no configured
ability-check escape. The action menu uses the ruleset condition title. Core
replay checks the selected condition and its before/after snapshots, and the
opponent responds against the updated condition list. Focused core and TUI tests
pass. The level-5 TUI test keeps Conjunctivia available while Obscuro hides
Melofors, then confirms action removal restores it. All 762 workspace tests,
formatting, locked check, strict Clippy, strict Academy and W&W validation, and
Academy doctor pass. No persistent field, save schema, content version, or
doctor fingerprint changed. The 80x24 manual blindness and save/resume check
remains open.

Phase 6 hostile spell reaction manual review (2026-12-07): Completed the 80x24
manual review using isolated temporary campaign fixtures. Incendio confirmed
automatic save success and half damage (9 rolled, 4 applied); Rictusempra
deflection without a redirect recorded no effect applications, and redirection
at 10 feet recorded the enemy target. Both deflections spent 2 Sorcery Points.
Declining at 30 feet resolved normally (attack roll 9 vs. AC 15; miss) without
spending points. Quitting and resuming with the prompt pending restored the
reaction. The fixture temporarily exposed the level-3 feature at level 1; shipped
progression and production content were unchanged. Broader Phase 6 spell coverage
remains open; Protego's separate reaction manual review is complete. Guide 13
remains active toward Phase 23 / Guide 23 / version `1.23.1`, with npm/npx out of
scope.
Conjunctivia, Melofors, and Obscuro carry the tag in both W&W catalogs.
Melofors now uses `VisibleCreatureWithin`, matching PDF page 80's explicit
requirement to target a creature the caster can see. Other target policies,
including `OpponentWithin`, do not gain a new vision requirement. General
darkness, cover, obstacles, and line-of-sight geometry
remain open. No save field changed; schema 11 remains current. Academy
`.118` to `.119` requires exact predecessor ruleset/campaign fingerprints
`c8efc6987cdd609c5d41a9b71e14eee1e8b3a5225594ee1ba5b6243827c2a8b1` /
`9124cdad1b2e55cd4dc8aca9be7c5b8a1858c36c81b005ddaf8407e01ba8d4a1`;
standalone W&W `.112` to `.113` accepts adjacent patch saves. All 760 workspace
tests pass, along with formatting, locked check, strict Clippy, strict Academy,
embedded and standalone W&W, and D&D 2014/2024 validation. Academy doctor
passes with ruleset fingerprint
`5b468ccc494f08597f6ac895c2899ebe68bfcb479c99acacc091fb669287735e` and
campaign fingerprint
`54a3063b619085c7f82cd746c064aa7421f9080b7f2b193d9236ca69646d02d5`.

Manual 80x24 review remains open: use a W&W test duel/save with Melofors and Conjunctivia known and `ww.condition.obscuro` active on the player. Confirm Melofors is unavailable while Conjunctivia remains available. Save and reload while blinded to verify persistence, then remove blindness and confirm Melofors returns. Phase 6
/ Guide 13 remains active toward Phase 23 / Guide 23 / version `1.23.1`;
npm/npx remains out of scope.

Phase 6 Protego reaction manual review (2026-12-07): Completed the 80x24
playthrough in a fresh isolated character fixture. Protego was available for a
Rain Wraith attack roll of 21 against AC 14. Quitting with the reaction pending
and resuming restored the prompt. Pressing Esc declined; the hit resolved and
dealt 2 damage (HP 12 to 10), while the two first-level slots remained
unspent. The prior Protego acceptance run also confirmed AC rose from 16 to 21,
turning a saved 20 attack into a miss without HP loss. No production content
changed. The broader Phase 6 spell umbrella and the separate dedication break
and repeat-save checks remain open; Guide 13 stays active toward Phase 23 /
Guide 23 / version `1.23.1`, with npm/npx out of scope.

Phase 6 opponent basic-attack resistance update (2026-12-07): A duel may now
author an optional damage type for the opponent's basic attack. The player's
matching feature-only `ResistDamageType` halves the rolled damage after the hit,
rounding down. `CombatDamageApplied` records the type, pre-resistance roll, and
resistance result; both replay and direct event application validate those
facts against the encounter and active character feature. Missing setup and
event fields default absent, preserving older untyped encounters and schema 11.
The focused core test covers reduction, exact replay, and forged-marker
rejection. All 763 workspace tests pass; formatting, locked check, strict
Clippy, strict Academy/W&W validation, and Academy doctor pass. No content or
pack versions changed. Doctor fingerprints remain ruleset
`5b468ccc494f08597f6ac895c2899ebe68bfcb479c99acacc091fb669287735e` / campaign
`54a3063b619085c7f82cd746c064aa7421f9080b7f2b193d9236ca69646d02d5`. Player
weapon attacks, untyped attacks, timed/condition-granted resistance, and the
wider Phase 6 spell/target gaps remain open; Phase 6 / Guide 13 remains active
toward Phase 23 / Guide 23 / version `1.23.1`, and npm/npx stays out of scope.

Phase 6 condition-based typed resistance update (2026-12-07): Rulesets can
map an active combat condition to a damage type. The condition grants
resistance only while it has remaining rounds, whether it affects the player
or the duel opponent. Feature and condition resistance combine into one
half-damage adjustment. Content validation rejects unknown condition IDs and
duplicate condition/damage-type pairs; event replay recomputes the same result.
This covers the existing typed spell, movement-trigger, and optional opponent
basic-attack paths. No character save field, schema, or content version
changed. All 764 workspace tests pass with formatting, locked check, strict
Clippy, strict Academy and standalone W&W validation, and Academy doctor.
Doctor fingerprints remain ruleset
`5b468ccc494f08597f6ac895c2899ebe68bfcb479c99acacc091fb669287735e` / campaign
`54a3063b619085c7f82cd746c064aa7421f9080b7f2b193d9236ca69646d02d5`. Untyped
attacks, player weapon attacks, and broader Phase 6 gaps remain open; Phase 6 /
Guide 13 remains active toward Phase 23 / Guide 23 / version `1.23.1`, with
npm/npx out of scope.

Manual 80x24 review for condition-based resistance confirmed that save/resume
restored active Incarcerous and a typed fire hit reduced from 2 to 1; the event
records `resisted: true`. The condition expired after that round. A full-damage
hit after expiry remains unverified. The same character-creation run displayed
Wand before Familiar and Blood, then placed cantrip and spell selection near
the end, immediately before Review; Blood remained a separate choice.

Phase 6 untyped opponent damage boundary (2026-12-07): An opponent basic
attack without an authored damage type applies its full rolled damage even
when the character has a matching typed resistance feature. The damage event
has no typed adjustment, and replay rejects a forged resistance marker. This
keeps missing encounter types backward-compatible without inferring a type.
Player weapon attacks and the remaining broader spell/actor/area mechanics
remain open. No content version or save schema changed. All 765 workspace tests,
formatting, locked check, strict Clippy, strict Academy/W&W validation, and
Academy doctor pass. Doctor fingerprints remain ruleset
`5b468ccc494f08597f6ac895c2899ebe68bfcb479c99acacc091fb669287735e` / campaign
`54a3063b619085c7f82cd746c064aa7421f9080b7f2b193d9236ca69646d02d5`.

Phase 6 Protego spell-attack ward update (2026-12-07): The W&W page 84 ward is
now represented by the typed `LowLevelSpellAttackWard` condition tag on Protego
in both W&W catalogs; Protego Maxima does not carry it. An active tagged ward
stops an incoming hostile ranged spell attack when its effective cast level is
at most half the protected character's proficiency bonus, rounded down. The
replayable application records its condition, effective spell level, and
proficiency bonus, and replay checks these against the active condition and
character. It resolves before any attack or on-hit roll. Redirected casts do
not target the protected player and bypass this ward. The combat log identifies
the blocked spell. Academy/embedded/standalone packs advance to 0.1.112 /
1.4-storyforge.120 / 1.4-storyforge.114; exact Academy predecessor fingerprints
and adjacent standalone patches are compatible, with schema 11 unchanged. The
broader hostile-effect and duel geometry work remains open. Phase 6 / Guide 13
continues toward Phase 23 / Guide 23 / version 1.23.1; npm/npx remains out of
scope.

Phase 6 player unarmed-strike update (2026-12-07): The supported one-opponent
duel now offers an unarmed strike when encounter data gives an exact distance
of five feet or less. The attack adds Strength and proficiency, uses the
existing condition-based attack mode, and deals `1 + Strength modifier`
bludgeoning damage. The target's authored or condition-based resistance is
applied. Replay recomputes the attack roll from the saved RNG position and
checks the damage and resistance facts. The TUI only lists the action in
reach. Focused core tests cover range rejection, attack math, resistance,
replay, and a forged damage snapshot; the TUI movement test covers action
availability after moving into reach. No save schema or pack version changed.
Equipped weapon profiles, the W&W Duelist level-10 bonus, and Extra Attack
remain open, so Phase 6 / Guide 13 stays active toward Phase 23 / Guide 23 /
version `1.23.1`; npm/npx remains out of scope.

Phase 6 Muggle Dueling update (2026-12-07): The W&W Charms level-10 Muggle
Dueling option now declares a typed passive that adds proficiency bonus to
unarmed-strike damage in both catalogs. Core applies it after the baseline
damage minimum and rechecks the bonus during event replay; typed opponent
resistance still applies afterward. Grappling and disarming Strength checks
remain open because those actions are not modeled. Academy / embedded W&W /
standalone W&W advance to `0.1.113` / `1.4-storyforge.121` /
`1.4-storyforge.115`. Save schema 11 remains current. The Academy `.120`
predecessor migration requires ruleset fingerprint
`f1001d7afca80a4d1359791e539d495487f9c499ff9780ddefa975629d788255` and
campaign fingerprint
`afe03869f0edfedaeb0b2d4b1de94174d936955d56e6d5b5e867e6af77f44200`; the
standalone `.114` adjacent patch is supported. Core, content, migration, and
compatibility tests pass. All 768 workspace tests pass with formatting, locked
check, strict Clippy, strict Academy/W&W validation, and Academy doctor. Doctor
fingerprints are `9eee639b77f8133f0ca4a6f7ee89e2363a50c59b333949635e3911f9efce7f56`
/ `34f020aba091e00e52eecdcdaaf03be8c0e9b9b2ad3d5d7dc2be0fb1cf9ed96c`. The
unarmed-strike 80x24 manual playthrough, item-backed weapons, Extra Attack, and
broader Phase 6 spell and actor gaps remain open. Phase 6 / Guide 13 continues
toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope.

Phase 6 update (2026-12-18): Recipe definitions may now opt into the W&W
Appendix A potion-quality matrix using configured skill and tool proficiency
IDs. The Crafting preview cycles a DM-assessed Poor/Normal/Superior ingredient
grade; core resolves the result tier without dice, records the grade in the
craft event, and verifies it during replay. No recipe currently uses the
profile: Star Grass Salve's ingredients are not listed in the source. Ingredient
grade storage, harvesting, and mixed-grade handling remain open. No save schema
or content version changed. All 966 workspace tests pass; format, locked check,
strict Clippy, Academy and ruleset validation, and Academy doctor pass. Doctor
fingerprints remain `308d9457a93f36fb7ef7b1f42b92d0fa66b306e2416b8162692d6b1804b0076f` /
`ccd527d953bcdcdf0b79351e18c6b319a34c1ca0f795a74dede06401b4485e96`. Phase 6 /
Guide 13 remains active toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx
packaging remains out of scope.

Phase 6 unarmed-strike manual review (2026-12-07): In an isolated 80x24
Academy copy, the creation flow showed Wand before cantrip and known-spell
selection. The Practice Ring began at 30 feet with Unarmed strike absent. After
moving to five feet, the action appeared and hit at 21 vs. AC 12 for 1 damage.
Quit/resume restored Round 3 at five feet, player HP 8/10, opponent HP 10/16,
and the combat-log entry. The source Academy save was not changed. This closes
the baseline unarmed manual check only; Muggle Dueling's level-10 bonus still
needs a manual damage check. Item-backed weapons, Extra Attack, and broader
Phase 6 spell and actor gaps remain open. Academy is 0.1.113, embedded W&W is
1.4-storyforge.121, standalone W&W is 1.4-storyforge.115, and save schema 11
remains current. Guide 13 / Phase 6 continues toward Guide 23 / Phase 23 /
version `1.23.1`; npm/npx remains out of scope.

Phase 6 item-backed weapon strikes (2026-12-07): Ruleset items can declare a
validated weapon profile and occupy the dedicated Weapon equipment slot. The
one-opponent duel offers the strike only while the item is equipped and in
reach. Profiles control attack ability, proficiency ID, damage dice and type,
and reach. Proficiency applies only when the character has the named weapon
proficiency; critical hits double weapon dice; typed resistance is resolved and
verified on replay. The new Equipment field defaults empty when reading old
saves, so schema 11 remains current. Focused core/content tests cover profile
validation, equipment, legacy deserialization, range, proficiency, critical
damage, resistance, replay, and forged damage. All 780 workspace tests,
formatting, locked check, strict Clippy, strict Academy/W&W validation, and
Academy doctor pass. Academy remains 0.1.113, embedded W&W 1.4-storyforge.121,
standalone W&W 1.4-storyforge.115; no pack content or version changed. No W&W
weapon statistics were invented. Manual 80x24 playtesting with a pack-authored
weapon, Extra Attack, and broader Phase 6 spell/actor/area gaps remain open.
Guide 13 / Phase 6 continues toward Guide 23 / Phase 23 / version `1.23.1`;
npm/npx remains out of scope.

Phase 6 Muggle Dueling check update (2026-12-08): Muggle Dueling now declares
the source's proficiency-bonus increase for tagged Strength checks in both
W&W rulesets. The typed `AddProficiencyBonusToAbilityCheck` passive applies
only to checks tagged Grapple or Disarm, requires the feature, and does not
require named-skill proficiency. Content validation checks the ability and
situation tags; core resolves the bonus through the shared scene-check path.
The one-opponent duel still has no grapple/disarm combat actions. Academy /
embedded W&W / standalone W&W advance to `0.1.114` / `1.4-storyforge.122` /
`1.4-storyforge.116`; existing Academy `.121` saves use exact predecessor
fingerprints, standalone `.115` saves migrate to `.116`, and `.114` saves keep
the existing Spell Deflection backfill. Save schema 11 remains current. All
783 workspace tests, formatting, locked check, strict Clippy, strict Academy
and standalone W&W validation, and Academy doctor pass. Doctor fingerprints
are `01a341bb324510f13e21e186e1c119eefcd4b75e597cc3bd5629c4f0b9d2af58` /
`222c21d1d12a182f8da2ffb683e5e4b3ff9b1147346ac568f5108389fa7042e9`.
Phase 6 / Guide 13 remains active toward Guide 23 / Phase 23 / version
`1.23.1`; npm/npx remains out of scope.

Phase 6 Expelliarmus (2026-12-08): The page-73 W&W spell is now represented in
both catalogs as a typed ranged attack with an on-hit `DropHeldObject` effect.
The target drops one authored held object 10 feet in a random direction;
3rd-level and higher slots add 10 feet and allow the caster to choose the
direction. The spellbook handles object and direction selection and previews
the computed slot-specific distance; a TUI regression covers choosing the
second object, selecting North at slot 3, and previewing 20 feet. The combat
event records replay-checked held/dropped snapshots and the d8 when the
direction is random. New setup/runtime object lists default empty, so schema 11
remains current. Academy `.115` migration checks exact predecessor fingerprints
`1f877ddd92863788530ee3c1e91d84c5070434995c09d73bb6f12552b4fb7e13` /
`26ce814342a7ea906ab031c72bb317b3b6dd205d60fda0248a6d2dcd4371c297`;
standalone `.117` to `.118` and `.114` direct compatibility are tested. All
797 workspace tests, formatting, locked check, strict Clippy, strict Academy
and standalone W&W validation, and Academy doctor pass. Doctor fingerprints
are `1b5419d4e5da049facd985a4a70ea9b6ab704c4f462fd5e1546a85b08cca1a3e` /
`ffd89717111da3e55e685bd718354a920c7ce6c0bf432681e177de85ca1f3698`.
Manual 80x24 playtesting remains open. Phase 6 / Guide 13 continues toward
Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope.

Phase 6 Grapple manual TUI follow-up (2026-12-08): In the isolated 80x24
Academy copy, Grapple appeared at five feet but not 30 feet. A winning contest
of 20 vs. 7 applied Grappled to the authored Medium Rain Wraith. The opponent
spent its turn on a fresh escape check and lost 6 vs. 21; quit/relaunch retained
the active condition. After the player moved to 35 feet, the opponent's next
turn was still spent trying to escape, and successful escape left the distance
at 35 feet. Manual initial tie/loss and tied-escape outcomes remain open;
focused core tests cover those cases. The source campaign save was untouched.
Academy 0.1.116 / embedded W&W 1.4-storyforge.124 / standalone W&W
1.4-storyforge.118 and save schema 11 are unchanged. Continue Phase 6 / Guide 13
toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope.

Phase 6 Grapple replay edge tests (2026-12-08): Added deterministic core tests
for a losing initial contest and a tied escape. A loss leaves the opponent
ungrappled; an escape tie preserves Grappled. Both events replay to the same
combat state and RNG counter. The six focused Grapple core tests pass, and the
full 799-test workspace, formatting, locked check, strict Clippy, strict
Academy/W&W validation, and Academy doctor pass. Runtime behavior, pack
versions, fingerprints, and save schema 11 are unchanged. Phase 6 / Guide 13
continues toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of
scope.

Phase 6 area spell centers (2026-12-08): Confringo and Expulso can now center
on an empty 5-foot point between the player and the modeled opponent. The
spellbook `o` action cycles through legal points and back to actor-centered
casting. The replayable `CastSpellAtAreaPoint` command records the point on the
targeted-cast event; older events default to no point, so save schema 11 and
pack versions remain unchanged. Core coverage checks player-only,
opponent-only, both, no-target, and invalid-point geometry. The Confringo TUI
regression checks point selection, invalid-cast nonmutation, shared damage,
replay, and save/resume. All 801 workspace tests pass (153 content, 325 core,
2 character-math, 5 creation-flow, and 316 TUI), with formatting, locked
check, strict Clippy, strict Academy/W&W validation, and Academy doctor.
Doctor fingerprints remain `1b5419d4e5da049facd985a4a70ea9b6ab704c4f462fd5e1546a85b08cca1a3e` /
`ffd89717111da3e55e685bd718354a920c7ce6c0bf432681e177de85ca1f3698`. This
does not add general map coordinates, other creatures, or object effects;
manual 80x24 TUI review remains open. Phase 6 / Guide 13 continues toward
Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of scope.

Phase 6 area-center manual review and content descriptions (2026-12-08):
Both W&W catalogs now describe the legal empty 5-foot point between the player
and opponent for Confringo and Expulso. Academy .125 to .126 save migration
requires exact prior fingerprints
adb819aa40038754809c5d390d5594f383e7228f60c477b73e166e5d607c7a52 /
c498ef3632f0873f828d8d500ee401624e465258540a71e0fd39b4bcf81e80ac;
standalone .119 to .120 compatibility is covered. Save schema 11 is
unchanged. A disposable 80x24 Confringo cast verified an empty center, one
shared 8d6 roll, Dexterity saves for both represented combatants, slot use,
and save/resume. The full and half damage branches, 4th-level scaling, and
Expulso push/no-push behavior remain for manual review. All 805 workspace tests
pass; formatting, locked check, strict Clippy, strict Academy/W&W validation,
and Academy doctor pass. Current doctor fingerprints are
6e21e4f6505c0881fe1315e1f61a42e5d6cb8a4a278d470e446de87bba137e89 /
3032a643da425404f7a0411780ae082a516b0f65bf30b3df34f0c016fef38039. Phase 6
/ Guide 13 continues toward Guide 23 / Phase 23 / version 1.23.1; npm/npx
remains out of scope.

## 2026-12-09 — Depulso contest and push

The [page-indexed W&W source on PDF page 70](../World/Wizarding%20World/Wands%20%26%20Wizards%20-%20Harry%20Potter%205e%20-%20readable.md#pdf-page-70)
defines Depulso as a +8 Strength contest against the target creature's Strength
(Athletics) check, with Advantage when the target is Medium or smaller. A strict
win pushes a creature 10 feet or drops a selected carried object; a tie or loss
does not change position or ownership. Both W&W catalogs use the typed contest
effect. The event records the dice, result, and state snapshots; replay rebuilds
the contest and rejects forged outcomes. The Academy campaign validator now
requires the opponent's Athletics check data for the spell.

Academy `.120` to `.121` checks the exact previous ruleset and campaign
fingerprints `1dcf39c34544e0c4079387ec5d71e6aa547b78db89345eeeadcc8e971ba64024` /
`dd8d25dae2b3c746e8f00bdcba47129a6044c8bfbd437797f951630a5254f368`;
standalone W&W `.122` to `.123` patch compatibility is covered. Embedded W&W is
`.129`; save schema remains 11. All 830 workspace tests pass (158 content,
339 core, 2 character-math, 5 creation-flow, 326 TUI), along with formatting,
locked check, strict Clippy, strict Academy and W&W validation, and doctor.
Current doctor fingerprints are ruleset
`b8bcf68b78557b2e9f5822d4391254cc37e78bac1f1aacca3ea0a262c03e4ace` and
campaign `bd2f796a1a99478e3031309b333e0fea4fdcd86368fa6278f3946dc159641bee`.
Manual 80x24 Depulso target selection, cast outcome, and save/resume remain
pending. The duel represents one opponent and held objects; worn gear, general
map geometry, and broader actor targeting remain unsupported. Phase 6 / Guide
13 remains active toward Phase 23 / Guide 23 / version 1.23.1. npm/npx remains
out of scope.
## 2026-12-10 — D&D Fighter Extra Attack baseline

The bundled 2014 and 2024 SRD Fighter progressions now grant two attacks at
class level 5, three at 11, and four at 20 through typed atomic features.
Weapon and unarmed strikes repeat against the one modeled opponent; the sequence
stops on defeat and allows one opponent response. The maximum granted count
prevents multiclass Extra Attack features from stacking. Wands & Wizards remains
unchanged because its source does not define Extra Attack.

SRD pack versions are 0.1.3. Save compatibility recognizes exact 0.1.0, 0.1.1,
and 0.1.2 predecessor fingerprints for both profiles, and only when campaign
files match. No persistent field was added; save schema 11 remains current.
Fighter hit points use the class hit die and configured Constitution ability;
both SRD profiles yield 13/49/103/184 maximum HP at levels 1/5/11/20 with CON
16. The combat header now displays the active ruleset class title.

In disposable 80x24 fixtures, Fighters 5/11/20 resolved 2/3/4 attacks and one
opponent response per action. The level-5 save resumed at Round 2 with HP 49/49
and migrated from pack 0.1.2 to 0.1.3 with unchanged campaign files. The
level-11 battle header displayed `PLAYER // FIGHTER` and HP 99/103. All 853
workspace tests pass; formatting,
locked check, strict Clippy, strict Academy/W&W/2014/2024 validation, and
Academy doctor pass. Phase 6 / Guide 13 remains active toward Phase 23 / Guide
23 / version 1.23.1; npm/npx remains out of scope.

## 2026-12-10 — Ferula duel stabilization review

In an isolated 80x24 Academy fixture, Ferula was cast on a downed 0/1 living
Rain Wraith at five feet. The cast applied Ferula Bandaging; the available
Medicine action rolled 18 with Advantage (discarded 6) against DC 10 and
restored 1 HP. Quit/relaunch restored Round 3, HP 1/8, the level-1 slot at
1/2, and the condition at 98 rounds. The production campaign and save were
untouched. Automated coverage includes failed stabilization, rejection above
half HP without resource/state mutation, and outside-duel healing with an
explicitly untracked timed condition. Manual TUI checks for those branches
remain open, so this review is partial.

The supplied W&W source now has a page-indexed searchable Markdown edition.
Its reading notes flag the decorative cover and multi-column contents page as
poor text-layer extractions; for table alignment or visual styling, consult the
original PDF. Phase 6 / Guide 13 remains active toward Phase 23 / Guide 23 /
version 1.23.1; npm/npx remains out of scope.

## 2026-12-10 — Mimblewimble verbal interruption

W&W PDF page 80 defines Mimblewimble as a 1st-level Jinx with a 90-foot range,
one-round duration, and a visible-being target. Both W&W catalogs now apply a
typed Dexterity verbal-spell save condition. Before the target's next turn ends,
a failed save wastes an attempted verbal spell; nonverbal spells bypass the
check. Core reuses the replay-checked hostile-spell interruption path. No
persistent field changed, so save schema 11 remains current.

Academy embedded W&W `.134` to `.135` requires exact prior ruleset/campaign
fingerprints `b626a188e256c75f130bd909bb06dca53627a8c24ae5eb152d3ed740ab598514`
/ `ac9b75210ca628249465b63ed7d83fe87545666409f6f2cdfad36b909e43a682`;
standalone W&W `.128` to `.129` patch compatibility is covered. The full 867-test
workspace suite, formatting, locked check, strict Clippy, strict Academy/W&W/
D&D 2014/D&D 2024 validation, Academy doctor, and diff check pass. Current doctor
fingerprints are ruleset
`77128f381d7ebf95473c0e45e509bc3963ee9501946104845f36bc3150eb64d5` and
campaign `dc1defa7e0bff2feabca2c1b73ffb91a96b76ca2a532cda2dc118343ca125818`.
Manual 80x24 cast and save/resume review remains open. Phase 6 / Guide 13
continues toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of
scope.

## 2026-12-11 — Langlock hostile spell reaction

The page-78 W&W rule is now represented in both catalogs as a typed reaction.
Langlock interrupts verbal spells at or below the used slot automatically. A
higher-level verbal spell needs a spellcasting ability check against 10 plus
the incoming spell level; success interrupts it. A nonverbal spell resolves,
then its caster gains Langlock. A successful interruption also applies the
condition, which requires an Intelligence save against the captured caster DC
before a later verbal spell can proceed. Replay validates the check, slot,
pending spell, condition, and resulting event sequence. No persistent field was
added; save schema 11 remains current. The duplicate standalone spell
placeholder was removed.

Academy embedded W&W `.135` to `.136` accepts only prior fingerprints
`fa52bc21d2250da17912a9167af27f84dd1490cb64bb29697fb723a1d322c7e4` /
`ad52409f40a3c8209d061e7c4aaad4908163facdd3230b4d558caedb2cc62080`;
standalone W&W `.129` to `.130` patch compatibility is tested. All 871
workspace tests pass (164 content, 357 core, 2 character math, 5 creation
flow, and 343 TUI). Formatting, locked check, strict Clippy, strict Academy,
W&W and both SRD validations, and Academy doctor pass. Current doctor
fingerprints are ruleset
`bb3cca7580764bad3153ba5975ad69f0a3362cfbdec8693bde1d00ca8e8f9427` and
campaign `49e46a0606eccb5c53d1c5bc0a5d6caa917f405ced245fc86006c4b1c6631f51`.
Manual 80x24 cast, higher-level failed check, nonverbal resolution, and
save/resume review remains open. Phase 6 / Guide 13 continues toward Guide 23 /
Phase 23 / version `1.23.1`; npm/npx remains out of scope.

### Typed damage immunity (2026-12-11)

Typed immunity is available for the one-opponent duel's supported spell,
movement-trigger spell, weapon, unarmed, and typed opponent basic-attack damage
paths. Encounters can assign opponent immunities; player features can declare
the typed `ImmuneToDamageType` passive. Immunity produces zero damage and
overrides resistance and magical-resistance vulnerability. Event replay
recomputes the immunity state and rejects forged markers. Serde defaults
preserve older schema-11 saves; content versions remain Academy `.124`,
embedded W&W `.136`, and standalone W&W `.130`.

All 875 workspace tests pass (165 content, 359 core, 2 character-math, 5
creation-flow, and 344 TUI). Formatting, locked check, strict Clippy, strict
Academy/W&W/D&D 2014/D&D 2024 validation, and Academy doctor pass. Current
doctor fingerprints are ruleset
`bb3cca7580764bad3153ba5975ad69f0a3362cfbdec8693bde1d00ca8e8f9427` and
campaign `49e46a0606eccb5c53d1c5bc0a5d6caa917f405ced245fc86006c4b1c6631f51`.
The manual 80x24 immunity and save/resume check remains open. Phase 6 / Guide 13
continues toward Guide 23 / Phase 23 / version `1.23.1`; npm/npx remains out of
scope.

Phase 6 update (2026-12-11): General typed damage vulnerability now uses
encounter lists, atomic feature passives, and active-condition metadata in the
supported one-opponent duel paths. One vulnerability doubles once and one
resistance halves once after save adjustment; immunity remains dominant. Spell,
movement-trigger, weapon, unarmed, and typed enemy basic-attack events record
the facts, and replay recomputes them. Serde defaults keep save schema 11
current; no content versions changed. All 879 workspace tests pass (167
content, 361 core, 2 character-math, 5 creation-flow, 344 TUI), along with
formatting, locked check, strict Clippy, strict Academy/W&W/D&D 2014/D&D 2024
validation, Academy doctor, and `git diff --check`. Doctor fingerprints remain
ruleset `bb3cca7580764bad3153ba5975ad69f0a3362cfbdec8693bde1d00ca8e8f9427` /
campaign `49e46a0606eccb5c53d1c5bc0a5d6caa917f405ced245fc86006c4b1c6631f51`.
Manual vulnerability and immunity TUI checks remain open. Continue Phase 6 /
Guide 13 toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of
scope.

Phase 6 update (2026-12-17): Root crafting now supports recipes without a
check. It verifies the same known-recipe, character, location, tool, and
ingredient constraints; selects the standard result; emits a replayable
completion with no check result; and preserves the RNG stream. Zero duration
completes instantly; positive authored durations advance time. The preview
states that no roll is made, while check-based recipes keep their existing
outcomes. W&W's proficiency/ingredient-quality outcome matrix remains open,
because inventory does not yet express Poor/Normal/Superior grades. Star Grass
Salve's ingredients remain unknown; the star-grass formula on page 91 is for
Wound-Cleaning Potion. No save schema or content version changed. The workspace
passes all 958 tests, formatting, locked check, strict Clippy, strict
Academy/W&W/D&D 2014/D&D 2024 validation, doctor, and diff check. Current doctor fingerprints are
ruleset `413fb7b7c88852a0e62fe3ee703487ccfcc12f01a8fb413651743183bcdd93c0` /
campaign `0838e8730823c50c1d84dc9fa4d72d7b6edbd80132ac750baaa4a1f6554e661e`.
Phase 6 / Guide 13 remains active toward Phase 23 / Guide 23 / version `1.23.1`;
npm/npx packaging remains out of scope.

Phase 5.3 update (2026-12-18): The Potioneer background now matches the W&W
PDF page 34 grants in both packs: Herbology and Potion-making, Potioneer's Kit
Tool proficiency, the kit, the muggle notebook, and the Regular Customer name.
Academy `.152` saves migrate the kit and proficiency only when the saved
background selection is Potioneer; the migration accepts exact prior ruleset
and campaign fingerprints. Standalone W&W `.146` to `.147` is patch-compatible.
Regular Customer's shop access and recipe-choice mechanics remain open. Save
schema 11 is unchanged. Current content is Academy `.141`, embedded W&W `.153`,
standalone W&W `.147`; doctor fingerprints are `308d9457a93f36fb7ef7b1f42b92d0fa66b306e2416b8162692d6b1804b0076f` /
`ccd527d953bcdcdf0b79351e18c6b319a34c1ca0f795a74dede06401b4485e96`. All 961
workspace tests and strict pack checks pass. The generic character sheet displays the typed Potioneer Tool proficiency by catalog name; a TestBackend regression covers it. Phase 5.3 / Phase 6 remain active
toward Phase 23 / Guide 23 / version `1.23.1`; npm/npx remains out of scope.

## Wandless Magic — 2026-12-20

Phase 5.3 adds the source's seven-spell component exception in both W&W
catalogs. Core checks wand and somatic restrictions during casting and replay.
The exception cannot use a higher-level slot. Individual spell effects remain
subject to Phase 6 implementation.

## Held blue flame — 2026-12-20

Phase 6 now resolves Incendio Glacia and Pereo for a flame held by a
character. The flame lasts one hour, emits a 10-foot bright radius with
10 more feet of dim light, and can be dismissed as a bonus action.
Object placement and environmental fire remain open.

## Wound-Cleaning Potion - 2026-12-22

Phase 6 adds a ten-dose potion, its source-backed Academy recipe, and a typed
stabilization effect in both Wands & Wizards catalogs. A dose stabilizes a
downed living opponent within five feet. Replay checks the result and preserves
the bottle's remaining charges. Exact Academy .228 saves upgrade to .229
without resetting existing shop stock. The terminal playthrough covers brewing,
application, and resume. Star Grass Salve remains open until its formula is
available.

## Wiggenweld Potion - 2026-12-22

Phase 6 adds the source-backed Academy formula and a typed remedy for
spell-induced unconsciousness. The action removes the matching condition from
a visible opponent within five feet and validates the recorded result on
replay. Exact Academy .229 saves upgrade to .230 with existing stock intact.

A humanoid practice partner provides a terminal route for casting Stupefy and
using the potion. The source gives no numeric HP restoration, so the modeled
effect wakes the target. Other allies and spell-free sleep remain open.


## Fire Protection Potion - 2026-12-22

Phase 6 adds the source-backed Academy formula and a timed item condition.
A dose grants resistance to typed fire damage for one hour. The condition
travels with the player and expires on the existing clock. Repeated doses
refresh its duration without shortening an existing effect.

The terminal playthrough brews, uses, and resumes the potion. Exact Academy
.230 saves upgrade to .231 while preserving existing shop stock. Dragonfire
and other separately typed damage remain outside this potion's protection.


## Memory Potion - 2026-12-22

Phase 6 adds the source-backed Academy formula and a ten-minute skill
advantage condition. Intelligence checks for Herbology, History of Magic,
and Muggle Studies receive advantage. Other abilities and skills are
unaffected. Existing disadvantage cancels advantage as usual.

The terminal route brews the potion, travels to Academy Grounds, drinks it,
and takes the Charms Assessment. Exact Academy .231 saves upgrade to .232
with stock preserved. The source also restores lost memories. Reversible
memory loss remains open.


## Draught of Peace - 2026-12-22

Phase 6 adds source-backed brewing and a timed ward that removes the user's
charm and fear conditions. The ward grants advantage on saves against either
condition for one hour. Other conditions remain active.

The terminal playtest starts from an isolated fear condition and verifies
brewing, use, and resume. Exact Academy .232 saves upgrade to .233 with stock
preserved. Temporary indifference toward hostile targets and the possible
return of suppressed conditions remain open.

## Strengthening Solution - 2026-12-22

Phase 6 now supports the source's one-hour Strength 21 minimum. A dose has no
effect when the user's effective Strength already meets the minimum. The
source score stays unchanged as the condition begins and expires.

The Academy supplies the source ingredients and a Potions Laboratory
formula. The terminal route verifies brewing, use, the configured sheet,
and resume. See the [Phase 6 tasklist](tasklists/phase-06.md) for the playtest.

## Befuddlement Draught - 2026-12-22

Phase 6 adds the source's one-hour Intelligence and Wisdom check disadvantage
and advantage on saves against fear, with the Dementor exception. Both
Wands & Wizards catalogs contain the potion and its ingredients.

The Academy recipe and shop support brewing in the laboratory. The terminal
route checks the character sheet and the Charms Assessment. Specialized
casting checks outside the shared check paths remain open. See the
[Phase 6 tasklist](tasklists/phase-06.md) for the playtest.

## Elixir to Induce Euphoria - 2026-12-22

Phase 6 adds the source's one-hour psychic resistance and disadvantage on
Stealth, Intimidation, and Deception checks. Both Wands & Wizards catalogs
include the elixir and its ingredients.

The Academy recipe, shop, and isolated terminal route cover brewing, use,
the configured sheet, and a Deception check. See the
[Phase 6 tasklist](tasklists/phase-06.md) for the playtest.

## Befuddlement and dispel checks - 2026-12-22

Higher-level dispel checks now use the caster's configured ability and active
check penalties. The shared resolver covers Finite Incantatem, Reparifarge,
and Dispel Magic. Replay verifies the roll and uses a stored Foresight roll
once across multiple checks. The [Phase 6 tasklist](tasklists/phase-06.md)
includes the isolated terminal route.

## Wit-Sharpening Potion - 2026-12-23

Wands & Wizards PDF pages 48 and 92 supply the potion's effect and formula.
Phase 6 applies independent Intelligence and Wisdom minimums of 20 for one
hour and counters Befuddlement Draught. Source scores remain unchanged.
An active matching antidote target is removed even when both scores already
meet the minimum. Other source-listed antidote targets remain open until their
effects are modeled.

The Academy route brews and uses the potion and resumes its character sheet.
The [Phase 6 tasklist](tasklists/phase-06.md) records the playtest.

## Baruffio's Brain Elixir - 2026-12-23

Wands & Wizards PDF page 43 grants advantage on Intelligence checks for one
hour and identifies the elixir as an antidote to Befuddlement Draught and
other effects. The supported antidote removes and prevents Befuddlement.
Condition-based ability advantage applies to the shared check paths and
cancels disadvantage. Other antidote targets remain open.

The source's recipe appendix does not give an elixir formula. The Academy
offers a finished dose with campaign-authored price and stock. The
[Phase 6 tasklist](tasklists/phase-06.md) records the terminal route.

## Infirma Cerebra antidotes - 2026-12-23

Phase 6 now removes the active Infirma Cerebra condition when the drinker
uses Baruffio's Brain Elixir or Wit-Sharpening Potion. The original spell
event remains in the history. The source gives no lasting spell immunity.
The [Phase 6 tasklist](tasklists/phase-06.md) records both terminal routes.

## Beautification Potion - 2026-12-23

Phase 6 now applies the Wands & Wizards PDF page 43 d4 bonus to matching
Charisma skill checks for ten minutes. The Academy offers a finished dose
because the source gives no formula. The exact .240 save upgrade preserves
stock, and the [Phase 6 tasklist](tasklists/phase-06.md) records the terminal
route. Other potion and spell effects remain under review.
