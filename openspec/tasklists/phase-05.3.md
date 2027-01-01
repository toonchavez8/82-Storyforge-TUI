# Phase 05.3 tasklist: Wands & Wizards level-one creation

Current W&W content versions: Academy 0.1.231, embedded W&W
1.4-storyforge.247, and standalone W&W 1.4-storyforge.232. Save schema 13 is
current. Version numbers in completed checklist entries are historical values;
the unchecked feat, class/school, and spell-data work below remains open.

## Martial Artist unarmed damage

- [x] Add the source's d6 unarmed damage to both W&W packs. Roll damage
  on a hit, double the dice on a critical hit, and retain Strength and other
  unarmed damage bonuses. Replay checks the damage roll and its request.
- [x] Verify both catalogs, the exact Academy `.165` save migration, and the
  isolated terminal creation, strike, and resume path. Grapple follow-ups and the three maneuvers remain open.
- [x] Grant Advantage on attacks against an opponent held by the character.
  Verify cancellation with Disadvantage, replay, and terminal resume.
- [x] Offer a bonus-action grapple after an unarmed hit. Persist the choice
  until the player accepts or ends the turn. Pin, Takedown, and Disarm remain open.
- [x] Add Pin as an action while holding a target. A successful grapple contest
  restrains both participants until the grapple ends. Verify release, escape,
  failed contests, replay, save compatibility, and the terminal route.
- [x] Add Takedown as an action while holding a target. A successful contest
  makes one unarmed strike and knocks the target prone, even if the strike
  misses. Verify failed contests, replay, and the terminal route.
- [x] Add Martial Artist Disarm while holding a target. A successful contest
  drops the selected object or takes its linked inventory item and ends the
  grapple. Verify capacity, failed contests, replay, migration, and resume.

## Remarkable Aim

- [x] Add the typed ranged spell cover effect and three-quarters cover to both
  Wands & Wizards packs. Other attacks and saves retain normal cover.
- [x] Add the covered Academy practice lane, validate both packs, and verify
  event replay and the exact `.160` to `.161` save migration.
- [x] Exercise character creation, covered spell attacks, and resume through
  the terminal transcript with and without the feat.

## Regular Customer recipe choices

- [x] Offer a Potioneer one common and one uncommon recipe from the W&W
  page 42 lists. Both packs contain the choices and typed recipe grants.
  Academy places the two steps after Background and before Wand. Other
  backgrounds skip them. The final spell choices still precede Review.
- [x] Cover selection, backtracking, event replay, and the Academy `.153` to
  `.154` exact-fingerprint migration. A Potioneer draft already past Background
  returns to the recipe choices. Other drafts keep their current step.
  Completed characters retain their existing choices and receive no invented
  recipes. Missing choices can be made in play with `E`. The ruleset explicitly
  permits these recipe-only categories to be deferred. Save schema 11 remains
  current.

The isolated 80x24 run created Mira Wren with Potioneer, selected Antidote of
Common Poisons and Aging Potion, reached Review, and resumed in the Arrival
Hall. The saved character retained both recipe IDs. The source provides names
for these choices, and brewing still requires an authored formula and supplies.

## Flow platform

- [x] Add ordered ruleset-configured creation steps.
- [x] Store configured selections by category ID.
- [x] Validate option ownership, count limits, and prerequisites in core.
- [x] Add prerequisite-gated creation steps and cascade-remove choices that
  become invalid when an earlier choice changes.
- [x] Preserve fixed-stage save compatibility during the migration.
- [x] Build the generic aggregate and legacy gameplay projection at completion.

## Content and presentation

- [x] Align the Potioneer background with W&W PDF page 34: both packs grant
  Herbology and Potion-making, Potioneer's-kit Tool proficiency, the kit, and
  the muggle notebook. The source feature is named Regular Customer. Academy
  `.152` to `.153` migration backfills the kit and proficiency only for saved
  characters whose selected background is Potioneer; exact predecessor
  fingerprints are required. Standalone W&W `.146` to `.147` is an adjacent
  patch-compatible content update. Save schema 11 remains unchanged. The
  The recipe choices are recorded below. Academy special-stock access is covered in Phase 6.

- [x] Declare the Academy creation order in the campaign-owned ruleset pack.
- [x] Put Casting Style-specific cantrip and known-spell choices after wand,
  identity, ability scores, and ability adjustments, immediately before Review.
  Each step also requires its selected Casting Style and an already-selected
  Wand. Level-one spell choices stay in character creation because the W&W
  class tables define starting known-spell counts. A 2026-12-16 content review
  reconfirmed that the selected style's spell steps require the wand and form
  the final choice block before Review; the 2026-12-15 live creation run
  followed that order.
- [x] Manually complete a W&W level-one character at 80x24 in an isolated
  Academy copy. The 2026-12-15 repeat used Academy `0.1.130` with embedded W&W
  `1.4-storyforge.142` and a fresh save. Ari Wren completed the House,
  Casting Style, School, Wand, equipment, familiar, Blood, feat, skill,
  identity, and ability choices. The selected Pine/Unicorn wand preceded all
  four cantrips and three known spells; Review immediately followed the spell
  steps. After confirmation, quit, and relaunch, the configured sheet restored
  identity, House, Casting Style, AC 16, HP 11/11, and equipment. The spellbook
  restored all seven selections and displayed the spells-known policy. The
  isolated save records the selected wand and spell IDs; the production pack
  and save were untouched. Strict validation and doctor pass; schema 11 remains
  current. Other incomplete W&W features and effects remain open below.
- [x] Repeat the complete level-one creation and save/resume review against
  current content on 2026-12-17 in an isolated 80x24 Academy 0.1.138 /
  embedded W&W 1.4-storyforge.150 copy. Ari Wren selected Gryffindor,
  Intellect, Charms, Artist, a Pine/Unicorn wand, Standard Student's Pack,
  Owl, Muggle-born, Steady Caster, Acrobatics, and History of Magic. Wand and
  all other source choices preceded six cantrips and six level-one spells;
  Review followed the spell choices. The save contains Accio, Alohomora,
  Capto, Carpe Retractum, Cistem Aperio, and Colloportus, plus Arresto
  Momentum, Diffindo, Exhilaro, Glacius, Locomotor, and Mobilicorpus.
  Confirmation entered the Arrival Hall. After quit/relaunch, Storyforge
  resumed Ari there; the p Spellbook showed all twelve saved choices and the
  spells-known policy. The configured c sheet displayed identity, House,
  Casting Style, equipment, and features. The save retained the selections and
  two level-one slots. The fixture stayed under target; no production pack or
  save changed.
  Save schema 11 remains current. This review checks the creation flow and
  serialization, not the in-game behavior of all twelve spells.
- [x] Add typed prose, callout, and table detail blocks.
- [x] Validate detail-table shape and option references.
- [x] Add class-filtered wizarding skill options.
- [x] Grant level-one spell slots and replace fixed starter loadouts with
  Casting Style-based spell choices.
- [x] Replace the HP dashboard `Gauge` with `LineGauge`.

## Remaining adapter work

- [x] Review Blood against the supplied Wands & Wizards rulebook. It defines
  no separate Blood mechanic, so Blood remains a descriptive `Heritage` choice
  without invented ability bonuses or features.
- [x] Add the page-54 Parseltongue Innate Feat to the House feat choice in both
  W&W packs. Selecting it records `ww.language.parseltongue` through a typed
  Language proficiency. Both packs configure the generic `Languages` sheet
  field, which displays the resolved language name; the configured Features
  field retains the full description. Focused content and renderer tests pass.
  Academy `.114` to `.115` exact-fingerprint migration and standalone `.108` to
  `.109` patch compatibility preserve saves; schema 11 remains unchanged.
  The Academy's gate-snake encounter uses a generic language condition to make
  spoken communication playable. Core rejects the choice without the language,
  and content validation checks that the ruleset grants it. A fresh 80x24
  creation selected Parseltongue, answered the snake, and resumed at the service
  stair with the scene and flag saved. Academy `.155` to `.156` requires the
  exact prior fingerprints. Further snake interactions require authored scenes.
- [x] Add the page-54 Veela Charm Innate Feat to both W&W packs and require one
  untrained Charisma skill when the feat is selected during Academy creation.
  The choice grants a typed Skill proficiency and disappears for other feats.
  A 2026-12-10 core fix now evaluates that choice against other selections, so
  its own proficiency grant no longer invalidates it. Manual 80x24 creation
  selected Intimidation, completed Review, showed Intimidation at +6 on the
  configured sheet, and restored the completed character after relaunch. The
  TUI hides an already-granted skill and keeps a selected Veela skill visible
  when revisiting the step.
  Academy `.130` to `.131` exact-fingerprint migration and standalone `.124` to
  `.125` patch compatibility preserve saves; schema 11 remains unchanged. The
  once-per-long-rest action, Wisdom save, hostile-target Advantage, timed
  Charmed condition, and long-rest recharge are implemented in Phase 6. A
  disposable Academy terminal run later verified the failed hostile save,
  condition application, skipped hostile attack, and spent use after resume.
- [ ] Implement the other Innate Feats and remaining source-defined feat
  options and effects. Parseltongue and Veela Charm's skill choice are completed
  slices. Veela Charm's duel action and timed condition are implemented in
  Phase 6; its manual Academy target check passed in an isolated terminal run
  on 2026-12-28. Social follow-up and the non-duel one-hour timer remain outside
  the current one-opponent model.
  A 2026-12-16 source audit of W&W PDF pages 53–55 enumerated the remaining
  Wizarding Feats so this item does not hide an undefined scope. The Innate
  Feats are Giant's Blood, Goblin Cunning, Metamorph Magic, Parseltongue, and
  Veela Charm. Goblin Cunning now has typed language and magic-save effects,
  Small size, and occupied-space movement. Giant's Blood has its capped
  Strength increase, size-based carrying benefit, and condition resistance
  for modeled hostile spells and authored magical hazards. Other magical
  effect sources remain unsupported. Metamorph Magic supports descriptive
  appearance changes and aquatic adaptation in the authored flooded duel. The
  W&W Standard Feats are Aerial
  Combatant, Detecting Traces, Lycanthropy, Martial Artist, Occlumency Training,
  Remarkable Aim, Vampirism, and Wandless Magic. The source also
  makes Actor, Athlete, Dungeon Delver, Durable, Keen Mind, Linguist, Observant,
  and Skilled available as standard 5e feats. Do not count descriptive catalog
  placeholders as implemented effects; resolve the acquisition timing and
  complete typed effect coverage before closing this checklist item.
  - [x] Add Goblin Cunning to both W&W feat catalogs with typed Gobbledegook
    proficiency and Advantage on Intelligence and Wisdom saving throws against
    supported magical effects. Focused core tests verify the ability filter;
    content tests verify both packs and character round-trip. Academy `.145` to
    `.146` save migration checks the exact prior ruleset/campaign fingerprints;
    standalone W&W `.139` to `.140` remains patch-compatible. The source's
    Small size is used for grapple eligibility, and the feat grants movement
    through a larger opponent's occupied space; focused tests and terminal
    save/resume checks for both effects are recorded below.
  - [x] Add Giant's Blood to both W&W House-feat catalogs with the source's
    Strength +1, capped at 20. A focused content test confirms the effect
    applies in both packs and never raises Strength above 20. A fresh 80x24
    Academy creation selected the feat; after save/resume, the aggregate kept
    Strength 16, House and feat provenance, and the feature ID. Academy .146
    to .147 save migration requires exact predecessor fingerprints
    f7b5c30b7a0abdaf9c00e88decd5cd4427eee499ac86bba9b482bc2344b9ad42 /
    d065671c152f705b003750561a1980f06f3b2ec7da21c639ca7e76f6a9dfe679;
    standalone W&W .140 to .141 remains patch-compatible. Save schema 11 is
    unchanged. Size-based carrying capacity is implemented below. Phase 6
    covers the reaction for modeled hostile spells and authored magical
    hazards; other magical effect sources remain unsupported. A second fresh
    80x24 current-build creation on 2026-12-17 selected Giant's Blood on the
    Gryffindor/Intellect path. The Intellect path skipped the level-one School
    Feature step; Wand and remaining choices preceded the contiguous cantrip
    and spell selections, with Review immediately afterward. After confirmation
    and resume, the configured `c` sheet showed the character, and the saved
    aggregate retained Giant's Blood and the expected Strength 10 after House
    and feat adjustments. This supplements the earlier Strength-16 Slytherin
    run.
  - [x] Implement Giant's Blood's page-53, once-per-long-rest reaction as a
    typed condition-resistance feature in both W&W packs. In the current
    one-opponent duel, a hostile spell that applies one or more conditions opens
    a replay-checked choice to resist one; declining leaves the conditions and
    use intact. The resource defaults correctly when absent from older saves,
    persists after use, and recovers on a long rest. The player's one-reaction
    per round is shared with modeled hostile-spell deflection/interruption and
    hit reactions. Focused core tests verify choice, spend, decline, replay, and
    TUI tests verify the 80x24 choice flow. Academy `.148` to `.149` migration
    checks exact predecessor fingerprints; standalone W&W `.142` to `.143` is
    patch-compatible. Save schema 11 remains current. The size-based carrying
    benefit is implemented above, and Phase 6 covers authored magical hazards.
    Conditions from other unmodeled magical sources remain open.
    On 2026-12-17, a live 80x24 run resumed Ari Wren's in-progress creation
    draft in an isolated Academy `.137` / embedded W&W `.149` fixture. Its
    Willpower picks showed four cantrips and three known spells after Wand, with
    Review immediately afterward. The hostile Incarcerous condition opened the
    Giant's Blood prompt; choosing it recorded `CombatConditionResisted`,
    reduced the resource from 1 to 0, and left the saved condition list empty.
    The first run exposed a movement-enabled replay gap: the event log advanced
    to round 2 while the snapshot stayed at round 1. Core now replays the full
    resistance command batch; a focused regression checks round 2 and the
    refreshed reaction. A clean follow-up fixture showed Round 2 after quit and
    relaunch, with no condition and the resource still spent. Existing campaign
    saves were not used or changed.
  - [x] Implement Steady Caster from W&W PDF page 55 as a typed concentration
    saving-throw advantage effect in both W&W packs. The supported duel damage
    path applies Advantage while a spell is active; existing Disadvantage
    cancels it through the shared roll-mode rule. Focused core tests cover
    Advantage, cancellation, and event replay; content tests cover both packs.
    Academy `.144` to `.145` requires the exact
    prior campaign/ruleset fingerprints; standalone W&W `.138` to `.139` is
    patch-compatible. Save schema remains 11. Veela's manual target check is
    verified; other feat effects and complete acquisition timing remain open.
- [x] Add level-one School of Magic feature choices for Willpower and
  Technique, plus the related Auror Training and Natural Remedies skill
  choices. Intellect skips this step and receives both school features at
  level 3 according to the source rules.
  - [x] Natural Remedies now grants `ww.recipe.star-grass-salve` through a
    typed `LearnRecipe` effect. Character installation and level-up append the
    existing `RecipeLearned` event, which replays without a save-schema change.
    Academy `.151` migration backfills the ID and event for existing characters
    whose active features already contain Natural Remedies.
    The source is W&W PDF page 22. The recipe's ingredient list is not supplied;
    its no-roll brewing rules and playable recipe data remain open in Phase 6.
- [x] Add numeric W&W Casting Style magic progression for levels 1–20 to both
  ruleset packs. The tables cover proficiency, known cantrips and spells,
  spell slots, Sorcery Points, Metamagic counts, and the two-spell replacement
  allowance on level-up. Source rows are checked against the supplied PDF.
- [ ] Complete the remaining class and School of Magic progression and resolve
  school-feature effects during play. The sheet records feature text; some
  effects still need check, spell, or initiative support. School spell grants
  listed in the source tables are tracked separately below.
- [x] Implement Magizoology's level-10 Survivalist skill choices from W&W PDF
  page 25 in both ruleset packs. Choosing Survivalist grants Herbology or
  Survival proficiency, then requires Expertise in a proficient choice; other
  level-10 features do not require these dependent picks. The original
  implementation milestone left group travel, watch, and Hit Die benefits open;
  the dated Survivalist sections below record those later Phase 5.3 completions.
  Shared group short-rest processing remains unsupported.
- [x] Add typed item definitions and `GrantItem` effects, model all three
  Student's Packs and background gear in the Academy catalog, and show item
  names with grouped quantities in the generic Equipment sheet panel. Advance
  the Academy content version to `0.1.2` and its campaign-owned W&W ruleset to
  `1.4-storyforge.3` without changing save or pack schema versions. The
  standalone W&W base ruleset is `1.4-storyforge.4`, which adds filtered
  Casting Style skills, all six Schools of Magic, and level-one school feature
  data.
- [x] Preserve schema-2 saves whose campaign or ruleset fingerprints no longer
  match: report the incompatibility and leave the primary and backup in place.
  This policy rejects old content without attempting an automatic migration.
- [x] Verify typed inventory with strict Academy/W&W catalog validation,
  focused content/core/TUI tests, and an app save-envelope round-trip. The
  ignored Academy save remains at version `1.4-storyforge.1`; mismatch handling
  reports the changed fingerprints and leaves it and its backup untouched.
- [x] Add catalog entries for all 40 page-65 cantrips and 28 indexed
  first-level spells in both W&W packs. The Academy offers 39 manual cantrip
  picks because Anapneo is now an automatic Healing grant, plus 29 first-level
  options per Casting Style. Keep Calvorio as a documented source exception.
- [x] Add School of Magic spells and feature-granted spells from the W&W tables
  to both packs and learn each automatically when its source is active and its
  required slot level is available. Bonus spells retain source provenance,
  replay from typed events, do not count against class spells-known limits, and
  cannot be replaced. Compatible old saves keep previously known spells and
  receive only missing grants during the exact content upgrade.
- [ ] Complete full spell text and all source-backed higher-level class spell
  options. Several spell definitions still contain short summaries or omit
  source mechanics; spell behavior remains tracked in Phase 6.
  - [x] Verify that level-up spell picks and replacements must come from the
    selected Casting Style's class `spell_grants`. Core rejects a forged
    ungranted spell or replacement without changing character state or RNG;
    the focused regression is `root_level_up_rejects_spells_not_granted_to_the_class`.
    This verifies the eligibility boundary; remaining source spell entries
    and complete spell descriptions stay open.
- [x] Confirm the W&W profile uses known spells and level-up replacement, not
  prepared spells. Do not show rest-time preparation for this profile. Keep a
  generic rest-time spell-selection flow in Phase 6, and show it only for rules
  profiles whose class or feature grants preparation.
- [x] Replace fixed starter bundles with class-filtered, ruleset-driven
  cantrip and spell choices. Match the source counts (Willpower 4/3,
  Technique 4/4, Intellect 6/6), keep more options than each class requires,
  correct included spell levels, and version the Academy campaign as 0.1.4
  with its embedded W&W ruleset at 1.4-storyforge.6. Keep full spell text,
  higher-level choices, and school-granted spells open.
- [x] Run the 36-case House/Casting Style/Student's Pack creation fixture in
  `crates/storyforge-content/src/ruleset.rs`; creation-step state and the
  finished aggregate round-trip at each boundary.
- [x] Verify that each School of Magic exposes two level-one features for
  Willpower and Technique, while Intellect sees none before level 3.
- [x] Verify that switching an in-progress draft to Intellect removes the
  level-one school feature and its dependent Auror Training skill picks.
- [x] Run the configured-creation step-boundary and save-envelope round-trip
  tests. The former covers every creation step; the latter verifies the
  installed character's typed inventory.
- [x] Manually complete an Academy character at 80x24, inspect the `c` sheet
  and `p` spellbook, then quit and resume the isolated campaign copy. The
  playthrough confirms Wand precedes the final spell picks, Review follows the
  spell steps, and the selected identity, class spells, HP, and slots persist.

## Completed Potioneer recipe choices

A completed Potioneer from before the recipe picker can press `E` in the story
view to choose the missing common and uncommon recipes. Core checks the source
background, category, choice count, and recipe-only effect. The selection event
records the recipe and rechecks it during replay. A synthetic legacy save was
migrated and played at 80x24. Both choices survived in the saved aggregate.


## Metamorph Magic — 2026-12-19

- [x] Implement the W&W PDF page 54 feat in both packs. The typed feature
  opens the transformation controls, with a descriptive appearance and an
  aquatic adaptation that grants swimming speed equal to walking speed.
  Transformations leave size, basic shape, and statistics unchanged. The
  authored flooded duel charges extra movement without adaptation.
- [x] Verify selection, action expenditure, replay, saved appearance and
  adaptation, and the exact Academy .156 to .157 migration. The isolated
  80x24 playthrough reached the flooded lane, toggled adaptation in combat,
  moved 25 feet, and resumed with the transformation and movement saved.

Goblin Cunning's Small size and occupied-space movement and Giant's Blood's
size-based carrying benefit are completed in the sections below. Crossing
companions or multiple creatures and supporting additional magical condition
sources remain open.


## Innate feat size and carrying — 2026-12-19

- [x] Goblin Cunning sets Small size. Duel grappling uses the character's
  active size, so a Small character can grapple a Medium opponent and
  cannot grapple a Large opponent.
- [x] Giant's Blood sets Medium size and counts as one category larger
  for carrying, pushing, dragging, and lifting. Both W&W catalogs configure
  the fifth-edition limits. The generic sheet shows the derived values.
- [x] Verify both packs, size conflicts, exact save migration, and an isolated
  80x24 Giant's Blood creation and resume. The test character had Strength 16,
  carried up to 480 lb, and had a 960 lb push/drag/lift limit.

Occupied-space movement is covered below. Optional inventory weight enforcement
and the non-spell magical resistance follow-up are covered in Phase 6.

## Lycanthropy benefits

- [x] Add the source's capped Strength and Constitution increases and typed
  Advantage on smell-based Perception checks to both W&W catalogs. Check the
  benefits in an opt-in terminal fixture. Keep the feat out of default creation
  until full-moon transformation and its penalties are supported.
- [x] Add an optional campaign-authored lunar cycle and show the current or
  next full-moon night in the world planner. Verify sunset, sunrise, overflow,
  validation, save migration, and terminal resume. The Academy cycle is an
  example calendar. Transformation and recovery penalties remain open.
- [x] Apply the source's Constitution penalty, unremovable exhaustion, and
  Constitution save Disadvantage during lunar recovery. Verify the duration,
  source scores, rest behavior, save migration, and terminal resume. Full-moon
  transformation and Headmaster control remain open.
- [x] Add full-moon transformation, temporary Chaotic Evil alignment, and
  Headmaster-controlled actions. Verify sunset and sunrise, interrupted rests,
  action replay, save migration, and terminal resume. Enable the feat in both
  W&W creation catalogs.

## Goblin Cunning occupied-space movement — 2026-12-20

- [x] Add the typed feature to both W&W catalogs. In a duel, a character with
  Goblin Cunning can cross an explicitly larger opponent's space when enough
  movement remains. The occupied space costs extra movement. Ordinary movement
  stops at the creatures' space boundaries.
- [x] Verify crossing, movement costs, fixed areas, replay, rejection without
  the feature or a larger known target, and save/resume. Exact Academy `.175`
  saves upgrade to `.176`, and standalone W&W `.165` upgrades to `.166`.
  The save schema remains 11.

The duel uses a single opponent on a one-dimensional axis. Crossing companions
or multiple creatures remains open. The [Phase 5.3 guide](../phase-05.3-wands-wizards-level-one.md)
includes an isolated terminal playtest.

## Aerial Combatant — 2026-12-20

- [x] Add the source's broomstick tool proficiency and flight-specific attack
  benefit to both W&W catalogs. Authored broomstick-flight duels apply attack
  Disadvantage to the player. Aerial Combatant removes that source of
  Disadvantage while preserving other attack modifiers.
- [x] Verify ordinary and flying attacks, competing modifiers, replay, both
  catalogs, exact Academy `.176` save migration, and standalone `.167` patch
  compatibility. Save schema 11 remains current.

The encounter defines continuous broomstick flight. Mounting, landing, and
general flight remain open. The [Phase 5.3 guide](../phase-05.3-wands-wizards-level-one.md)
includes an isolated terminal playtest.

## Wandless Magic — 2026-12-20

- [x] Add the source's seven-spell allowlist to both W&W catalogs. A caster
  with the feat can cast a listed known spell without a wand or somatic
  components. Casting this way cannot use a higher-level slot.
- [x] Check the restrictions in exploration, targeted casting, rituals, and
  replay. Preserve resources and random state when rejecting a cast. Allow
  other rulesets to opt out of wand requirements.
- [x] Verify the catalog references and save compatibility. Exact Academy
  `.177` saves upgrade to `.178`. Standalone W&W advances to `.168` with
  save schema 11 unchanged.

The feat grants component exceptions. Individual spell effects still require
implementation before their casts can be resolved through the spellbook.

## Skilled — 2026-12-20

- [x] Offer Skilled in both W&W catalogs. The Academy flow requires three
  distinct proficiencies from the pack's skills and tools.
- [x] Exclude existing proficiencies from background, class, and feature
  choices. Remove the associated choices when the feat changes.
- [x] Show tool proficiencies on the configured character sheet and in
  transcript play. Validate tool references and test creation and save upgrades.
- [x] Play the Academy creation flow through review and resume a character
  with Skilled. Exact Academy `.179` saves upgrade to `.180`, and standalone
  W&W advances from `.169` to `.170`. Save schema 11 remains current.

The available tool choices come from the pack's defined tools. The other
standard feats still require their source-backed effects.

## Tough — 2026-12-20

- [x] Replace the Academy's descriptive Tough choice with a typed feature in
  both W&W catalogs. Maximum hit points increase by 2 per character level.
- [x] Verify level scaling, character serialization, terminal creation, and
  resume. Upgrade existing Academy characters who selected the placeholder,
  preserving damage and defeat without applying the feature twice.
- [x] Upgrade exact Academy `.180` saves to `.181` and standalone W&W
  `.170` to `.171`. Save schema 11 remains current.

## Actor — 2026-12-20

- [x] Add the source-listed Actor feat to both W&W catalogs. Charisma increases
  by 1 up to 20. Deception and Performance gain Advantage when impersonating
  another person.
- [x] Add feature-gated scene choices and an Academy rehearsal after a minute
  of listening. Validate the feature reference and test the ability, skill,
  and situation restrictions.
- [x] Verify terminal creation and resume, exact Academy `.181` to `.182`
  migration, and standalone W&W `.171` to `.172` compatibility.

The rehearsal supplies the listening prerequisite in its authored scene.
General tracking of heard voices and sounds remains open.

## Athlete — 2026-12-20

- [x] Offer Athlete in both W&W catalogs. The feat grants one Strength or
  Dexterity increase, capped at 20. Creation rejects other abilities and clears
  the choice when the feat is removed.
- [x] Apply the five-foot cost to stand from prone in a duel. Verify movement
  accounting, replay, catalog validation, and terminal creation and resume.
- [x] Upgrade exact Academy `.182` saves to `.183` and standalone W&W `.172`
  to `.173`. Save schema 11 remains current.

Climbing now uses the authored duel movement environment. Ordinary climbing
costs one extra foot per foot traveled. Athlete removes that extra cost, while
crawling still adds its own cost. Verify movement, replay, terminal resume, and
exact Academy `.197` to `.198` save migration. Standalone W&W advances from
`.183` to `.184`. Running jumps remain open until traversal supports them.

## Observant — 2026-12-20

- [x] Add the 2014 Observant feat to both W&W catalogs. Choose Intelligence or
  Wisdom for the capped increase. Add 5 to passive Wisdom (Perception) and
  Intelligence (Investigation) checks.
- [x] Resolve passive checks without rolling. Advantage and Disadvantage adjust
  the score by 5. Verify that active checks and unrelated skills stay unchanged.
- [x] Add an Academy scene where a visible speaker uses an understood language.
  Observant characters can read her lips. Verify creation, scene choices,
  replay, and exact Academy `.183` to `.184` save migration. Standalone W&W
  advances from `.173` to `.174`. Save schema 11 remains current.

The W&W source lists Observant on PDF page 55. The implementation follows the
2014 feat in the [D&D Beyond feat index](https://www.dndbeyond.com/feats).
Other scenes can offer lip-reading when their authors establish visibility and
language comprehension.

## Dungeon Delver — 2026-12-20

- [x] Offer Dungeon Delver in both W&W catalogs. Grant Advantage on Wisdom
  (Perception) and Intelligence (Investigation) checks to find secret doors.
- [x] Mark authored duel hazards as traps. Apply Advantage to trap saves and
  halve trap damage for a character with the feat. Verify other hazards remain
  unchanged and test replay and save compatibility.
- [x] Exercise secret-door searches and a practice trap in terminal play.
  Upgrade exact Academy `.184` saves to `.185` and standalone W&W `.174` to
  `.175`. Save schema 11 remains current.

Travel pace and its passive Perception penalty are covered below. The W&W source
lists Dungeon Delver on PDF page 55. The [2014 feat index](https://www.dndbeyond.com/feats)
identifies the corresponding edition.

## Dungeon Delver travel pace — 2026-12-20

- [x] Configure fast, normal, and slow journey durations in both W&W packs.
  Apply the fast-pace penalty to passive Wisdom (Perception) during travel.
- [x] Grant Dungeon Delver immunity to that penalty. Verify the selected pace,
  clock, replay, save restoration, and exact Academy `.184` migration.
- [x] Add an isolated terminal route that compares the passive check with and
  without Dungeon Delver. Standalone W&W advances to `.183`.

The isolated Academy route now offers a covered stealth approach at Slow pace
using `TravelPaceIs(Slow)`. Travel benefits from other features remain open. The
[2014 travel rules](https://www.dndbeyond.com/sources/dnd/basic-rules-2014/adventuring)
and [feat errata](https://www.dndbeyond.com/sources/dnd/sae/players-handbook-2014)
provide the travel and exemption rules. Save schema 11 remains current.

## Durable — 2026-12-20

- [x] Add the capped Constitution increase and per-die healing minimum to
  both W&W catalogs.
- [x] Verify short-rest healing and Magical Adrenaline use the feature floor.
  Upgrade exact Academy `.185` saves to `.186` and standalone W&W `.175` to
  `.176`. Save schema 11 remains current.

## Linguist language choices — 2026-12-20

Both W&W catalogs now offer Linguist with the 2014 feat's Intelligence
increase and three distinct language choices. The configured choices exclude
languages already granted by another selection. The bundled menu contains eight
languages and can be extended by a pack author. Written cipher creation and
deciphering remain open. The W&W feat list appears on PDF page 55. The feat
mechanics follow the 2014 Player's Handbook, page 167.

Run the Academy playtest in a fresh copy of the campaign. Choose Linguist as
the House Feat, select three languages, finish creation, and press `c` to
verify the Languages field. Quit and relaunch the copy to verify resume.

## Keen Mind direction knowledge — 2026-12-20

- [x] Offer Keen Mind with its capped Intelligence increase in both W&W packs.
- [x] Display north and the time until the next sunrise or sunset on the
  configured character sheet. Use the campaign clock and its authored solar
  boundaries. Report missing solar timing when the campaign has no schedule.
- [x] Verify boundary times, both catalogs, terminal creation and resume, and
  exact Academy `.187` to `.188` save migration. Standalone W&W advances from
  `.177` to `.178`. Save schema 11 remains current.

Accurate recall of things seen or heard during the preceding month remains open.

## Keen Mind scene recall — 2026-12-20

- [x] Add a typed 30-day scene recall feature to both W&W catalogs.
- [x] Show visited scene narratives in the Memories journal tab for characters
  with the feature. Order by most recent presence and deduplicate revisits.
- [x] Reconstruct visits from saved events and the world clock, including ritual
  time and scene transitions. Stop at inconsistent or replaced timelines.
- [x] Test the recall boundary, feature gating, replay history, terminal navigation,
  and exact Academy `.188` to `.189` save migration. Standalone W&W advances
  from `.178` to `.179`. Save schema 11 remains current.

Recall of information delivered outside scene narratives remains open.

## Keen Mind heard reports — 2026-12-20

- [x] Recall the version of a report personally heard within the feature's
  window. Record when the player heard it, and keep private NPC transmissions
  outside the journal.
- [x] Show heard reports alongside scene memories in time order. Add an Academy
  report and verify the terminal conversation, recall boundary, and resume.
- [x] Include personally deciphered or taught cipher messages in Memories.
  Use the time access was granted, deduplicate inscriptions, and keep unread
  messages private. Verify the recall boundary, terminal journal, and resume.
- [x] Include investigation testimony personally received, including fallback
  accounts after failed checks. Preserve confidence and the time learned.
- [x] Add the Academy gate-seal investigation and verify recall, expiry, save
  restoration, and exact Academy `.183` to `.184` migration. Standalone W&W
  advances to `.182`.
- [x] Recall recipes learned through authored events. Show the current recipe's
  ingredients and the time learned in Memories. Deduplicate recipes and verify
  expiry, feature gating, terminal navigation, and save restoration.
- [x] Recall puzzle hints the player revealed. Preserve the time learned,
  exclude unrevealed hints, and verify expiry, terminal display, and resume.
- [x] Recall travel events the player encountered, including their original
  title, description, and time. Exclude planned events that never fired.
- [x] Recall attended classes at their completion time. Traverse nested scene
  and clock events, and exclude skipped, missed, and excused sessions.
- [ ] Extend authored recall to other information delivered outside scenes and
  conversations where the game records that the player received it.
  - [x] Include visible observations with the original lighting and description.
    Keep unseen subjects out of the journal and retain the latest visible detail.
  - [x] Include the name and school of a personally inspected visible magic
    aura. Ended senses and hidden sources must not disclose new information.
  - [x] Include a recipe learned from successful potion deconstruction when the
    saved character still knows it. Deduplicate it against other recipe events;
    verify failed or unknown recipes, the recall boundary, serialization, and
    the Memories journal.
  - [x] Recall Monster Hunting track facts and in-range sensed locations in
    Memories. Preserve the exact revealed facts and learning times, prefer the
    latest result for each creature, and exclude out-of-range observations.
    Verify study completion timing, the recall boundary, serialization, and the
    journal's terminal rendering.
    - [x] Play the isolated 80×24 track-study route, mark the mooncalf Hunted,
      follow its tracks, save, and resume. Memories shows the Day 1 00:20 study
      facts and the northeast, 20-foot observation at A Narrow Route with the
      successful Wisdom check. Strict validation and doctor pass.
  - [x] Recall the latest accepted residence invitation per residence. Keep
    the authorized occupant and received time, and verify invalid inviters,
    feature gating, expiry, serialization, and the Memories rendering.
    - [x] Play the isolated invitation route at 80×24. After inviting Iren,
      resume and confirm Memories shows Iren, `academy.residence.iren`, and
      Day 1 04:00; save and resume once more to confirm it persists.
  - [x] Recall the latest authored disguise inspection per condition and
    observer. Preserve its DC, Investigation roll, outcome, and time without
    adding save fields; verify latest-per-pair ordering, expiry, gating,
    journal rendering, save resume, and the terminal route.
  - [x] Recall a companion's recorded return summary only after the player
    acknowledges it. Preserve the activity, result, optional roll, and read
    time from the event timeline; reject stale or mismatched transitions and
    verify the Keen Mind gate, expiry, save reconstruction, journal rendering,
    and the Guide 27 read/resume path.

Manual playtest: deconstruct a potion successfully with a Keen Mind character,
then open Journal → Memories and confirm the recipe and learning time appear.
Save and resume to confirm it remains available. A failed analysis should not
add a recipe.

Guide 27 report read/resume playtest: copy `campaigns/companion-world-demo` as
described in its README and launch the copy with
`cargo run -p storyforge-tui -- play --pack <isolated-copy>`. Assign a reserve
companion, advance until the companion returns, then open the planner and
choose `Read return summary`. Quit and resume; the report should remain
acknowledged and no longer appear as an available planner action. The current
Guide 27 demo does not include Keen Mind, so its Memories entry is verified by
the focused TestBackend test; interactive recall needs a combined Keen Mind
and Guide 27 campaign route.

For Monster Hunting, prepare a fresh pack with
`scripts/prepare-monster-hunting-playtest.ps1`, play the copy, take the service
stair, study and mark the mooncalf, then follow its tracks. Open `l` and switch
to Memories. Confirm the revealed facts use the study completion time and the
latest in-range location shows its scene, direction, distance, and time. Quit
and resume to confirm both memories remain after the live tracking hint clears.

For residence invitations, prepare a fresh copy with
`scripts/prepare-vampirism-playtest.ps1`, play at 80×24, visit Iren's residence,
and ask for an invitation at the threshold. The helper provisions Keen Mind so
the Memories tab is available in this route. Open `l`, move right seven times,
and confirm Iren, `academy.residence.iren`, and the invitation time. Quit and
resume to confirm the entry remains available. The 2026-12-30 run displayed
`Residence invitation · Iren [Day 1 04:00]` and the residence ID after both
resume checks.
Other recorded information delivered outside scenes and conversations remains
open.

## Linguist cipher writing — 2026-12-20

- [x] Grant cipher writing through the Linguist feature in both W&W catalogs.
- [x] Let the player write and review a titled message in the terminal. Save its
  encoded text, original text, and difficulty from the current Intelligence
  score and proficiency bonus. Rejected writes leave state unchanged.
- [x] Verify feature gating, invalid text, replay, save and resume, terminal
  creation, and exact Academy `.189` to `.190` migration. Standalone W&W
  advances from `.179` to `.180`. Save schema 11 remains current.

Deciphering another author's work, teaching a cipher, and magical deciphering
remain open.

## Linguist deciphering — 2026-12-20

- [x] Add authored ciphers with a recorded writer, message, ability, and difficulty.
- [x] Let any character attempt the Intelligence check in the cipher screen.
  Failed checks preserve the encoded text and advance the saved random stream.
- [x] Support authored teaching and magical access grants. Add the gate note and
  Iren's lesson to the Academy and verify discovery, failure, teaching, and resume.
- [x] Teach a written cipher to a present campaign character. Save the recipient,
  reject duplicate and unavailable lessons, and verify replay and terminal resume.
- [x] Connect a magically sealed Academy note to Revelio. Casting requires the
  authored spell, its normal components, and an available slot. The cast and
  reveal replay together. Validate spell references and reject direct magical
  scene grants. Verify unavailable spells, depleted slots, forged events, and
  terminal resume. Academy .181 to .182 accepts exact predecessor fingerprints.

The spell reveals this authored enchantment. Other inscriptions can name a
different supported spell. Reveal spells currently require standard casting
components and no separate effects, scaling, or ritual behavior.

## Sensing Danger initiative

- [x] Add half the proficiency bonus, rounded down, to initiative in both W&W packs.
- [x] Show the derived initiative on the configured character sheet and verify
  progression and exact save compatibility. Academy 0.1.187 accepts 0.1.186.
- [x] Support authored duel surprise and prevent it while a character with
  Sensing Danger is conscious. Verify the skipped opening turn and terminal resume.

The Divination feature appears on page 23 of the user-provided Wands & Wizards
guide. Standalone W&W advances to 1.4-storyforge.186. Academy 0.1.188 accepts
exact 0.1.187 saves. Save schema 11 remains current.

## Aura Reading

- [x] Reveal broad attitudes for present campaign actors with the Divination
  feature. Derive the result from current relationship bands and schedules.
- [x] Verify feature gating, changing attitudes, actor presence, both catalogs,
  terminal rendering, and exact Academy 0.1.188 save compatibility.
- [x] Reveal visible intelligent duel opponents with an authored aura or the
  hostility of a humanoid opponent. Verify sight restrictions and terminal rendering.

The source describes immediate sensing on Wands & Wizards page 24. The view
covers scheduled social actors and visible intelligent duel opponents. Authors
can specify `enemy_aura` for other intelligent opponents. Humanoids without an
explicit aura use their hostility. Blinding and blocked sight prevent sensing.
Standalone W&W advances to 1.4-storyforge.187. Save schema 11 remains current.

## Palmistry

- [x] Add the Divination feature to both W&W catalogs as a typed hit-point
  sensing effect requiring 30 seconds of observation.
- [x] Track five consecutive visible duel rounds, reset on lost sight, and
  spend an action to reveal current hit points. Verify replay and resume.
- [x] Show observation progress and the reading in the terminal. Keep exact
  opponent hit points out of the normal duel display and damage log.

Wands & Wizards page 23 supplies the feature. A duel round represents six
seconds. Academy 0.1.190 accepts exact 0.1.189 saves. Standalone W&W advances to
1.4-storyforge.188. Save schema 11 remains current.

## Foresight

- [x] Record two d20s after a long rest for the Divination feature in both
  W&W catalogs. Record three at casting-style level 10. Preserve the pool and
  random stream across replay and save resume.
- [x] Allow a stored roll to replace an active scene ability check before the
  roll. Show the pool in the terminal and provide numbered selection keys.
- [x] Replace the first weapon or unarmed attack roll in a duel. Require a
  pre-roll choice, track use once per round, and verify replay and terminal
  confirmation.
- [x] Replace the player's stealth approach roll while independently rolling
  detection. Verify the pool, random stream, and scene outcome during replay.
- [x] Allow stored results on the duel's cantrip and leveled attack actions.
  Verify confirmation, replay, and spell slot consumption.
- [x] Allow a stored result on the first attack of a named spell cast at a
  visible duel opponent. Verify casting resources, replay, and terminal use.
- [x] Preserve Metamagic, free casts, and other targeted spell adjustments
  when replacing an attack. Verify resource costs and replay.
- [x] Allow a stored result on a targeted spell saving throw by the visible
  duel opponent. Verify outcomes, roll modes, resource spending, replay, and
  terminal selection.
- [x] Allow a visible active companion's duel strike to use a stored result.
  Check sight, legal actions, the round limit, replay, and terminal selection.
- [x] Allow a player's grapple and disarm checks to use a stored result.
  Preserve the opponent's independent check and verify replay and terminal use.
- [x] Allow a visible opponent's grapple or disarm defense to use a stored
  result. Preserve the player's independent check and verify sight and replay.
- [x] Allow a visible opponent's sustained spell save to use a stored result.
  Verify the original spell DC, round advancement, movement, replay, and
  terminal selection.
- [x] Allow the player's duel escape check to use a stored result. Verify both
  escape outcomes, replay, and terminal resume.
- [x] Allow Medicine stabilization and authored combat intimidation checks to
  use a stored result. Verify both outcomes and reject altered replay events.
  The terminal exposes the same numbered selection for stabilization.
- [x] Allow a stored result on the caster's higher-level dispel check against
  a visible opponent or themselves. Automatic dispels leave the pool intact.
  Verify both outcomes, self-targeting without sight, replay, and the spellbook.
- [x] Allow a stored result on an active investigation check. Preserve the
  original random stream, replay the selected result, and reject passive or
  automatic investigations. Verify the terminal selection and save resume.
- [x] Allow a stored result on an active final exam check. Preserve the
  selected assistance and score, reject passive checks, and verify replay,
  terminal selection, and resume.
- [x] Allow a stored result on a discovered cipher's active check. Verify both
  outcomes, replay integrity, terminal selection, and resume.
- [x] Allow a stored result on a checked crafting recipe. Verify resource and
  time spending, replay integrity, terminal visibility, and resume. Recipes
  using an ingredient-quality matrix have no check to replace.
- [x] Allow a stored result on potion analysis. Verify the spell slot, destroyed
  potion, learned recipe, replay, terminal selection, and resume.
- [x] Replace a targeted spell saving throw for a visible, stable-ID additional
  opponent. Verify target selection, the selected pool result, replay, and save
  resume through the spellbook.
- [x] Offer a pre-roll Foresight choice for a visible additional opponent's
  basic attack. Verify visibility, one use per round, replay, and save resume.
- [x] Offer the pre-roll choice for visible additional opponents' start-of-turn,
  spend-action, and end-of-turn condition saves. Keep the save phase, target,
  cursor, modifier, and penalty roll across a pause; verify stored and normal
  rolls, replay, one-use-per-round, and save/resume.
- [x] Offer the pre-roll choice for movement-triggered condition saves during an
  additional opponent's movement. Persist the active-condition cursor, trigger,
  save inputs, and movement replay cursor; resolve stored and normal rolls,
  apply the authored failure condition and damage, then resume remaining
  movement triggers and the opponent's action without repeating its movement.
  Core replay and an 80x24 TUI regression cover success, failure, save/resume,
  two movement triggers, and the no-double-move invariant.
- [x] Review active d20 rolls in added-opponent responses. Basic attacks,
  start/action/end condition saves, and movement-triggered saves now have
  Foresight paths. Damage dice continue normally; passive checks have no die
  to replace.

Wands & Wizards page 23 describes Foresight. Academy 0.1.191 accepts exact
0.1.190 saves. Standalone W&W advances to 1.4-storyforge.189. The optional
saved pool defaults to empty for older saves.

The pending condition save retains its original timing enum, and the added
movement trigger snapshot and replay cursor use serde defaults. Save schema 13
and content pack versions remain unchanged. The ignored fixture builder ran
with `STORYFORGE_FORESIGHT_ADDITIONAL_OPPONENT_MOVEMENT_PLAYTEST_DESTINATION`
set to `target/foresight-add-opponent-movement-20261231-b`; the relative path
resolves from the workspace root. At 80x24 the terminal opened on the saved
Locomotor Mortis prompt. After `j`, then `1`, the stored 20 passed, the response
advanced to round 2, and the saved event history contained exactly one
`CombatOpponentMoved` plus `CombatAdditionalOpponentMovementEffectsCompleted`.

`cargo fmt --all --check`, locked workspace check, strict all-target/all-feature
Clippy, and the all-feature workspace suite pass. Strict Academy, standalone
W&W, local D&D 2014/2024 ruleset, and both Wizard campaign validation report no
diagnostics; Academy doctor reports `ok`. Only local W&W rules were used for
this slice; the user will provide D&D 2014/2024 sourcebooks later.

## Heroic Inspiration on cipher checks

- [x] Offer the shared Phase 5.2 preview for an active cipher check. Verify
  both outcomes, replay, terminal selection, and resume with an isolated pack.

## Heroic Inspiration on final exams

- [x] Offer the shared roll preview on active final exams. Verify scoring,
  assistance, replay, terminal selection, and resume.

## Heroic Inspiration on checked crafting

- [x] Verify the shared crafting preview and save resume with the isolated
  Academy Mending Tonic playtest.

## Heroic Inspiration on potion analysis

- [x] Verify the shared preview and save resume with the isolated Academy
  Specialis Revelio playtest.

## Keen Mind exam recall - 2026-12-21

- [x] Recall completed exam assessments within the feature's window, preserving
  the original score, check, preparation, and assistance. Exclude preparation
  and stale results. Verify expiry, feature gating, terminal display, and resume.

## Keen Mind identified magic items - 2026-12-21

- [x] Recall personally identified magic item properties within the feature's
  window after sale or consumption. Verify legacy carried items, replay,
  terminal display, and resume with an isolated Academy fixture.

## Extended Assistance - 2026-12-21

- [x] Apply the Healing school's range increase to measured and touch spells.
  Preserve target restrictions, validate touch metadata, and verify replay,
  both catalogs, exact Academy save migration, and the isolated terminal route.

## Defensive Arts - 2026-12-21

- [x] Classify source-tagged Defensive and Dark spells in both Wands & Wizards
  catalogs. Apply Defensive Arts to the effective cast level, capped at the
  highest available slot. Verify slot spending, upcast effects, replay, and
  exact save compatibility with the isolated terminal fixture.

## Dark Duelist - 2026-12-21

- [x] Apply the Jinxes feature's one-level bonus to Dark spells and grant
  Advantage on saves against their effects. Verify direct and repeated saves,
  source and feature gating, replay, both catalogs, and the isolated terminal route.

## Beast Whisperer - 2026-12-21

- [x] Add the Magizoology action, a Wisdom (Magical Creatures) check, and one
  short-or-long-rest use to both W&W packs. Use the pack's DC of 15 because the
  source leaves the difficulty unspecified. Apply proficiency and Folio Bruti.
- [x] Keep a successful calm active through rounds. End it when the player
  damages the beast or imposes a condition, and resume its hostile response.
  Verify replay, eligibility, resource recovery, exact Academy migration, and
  the isolated terminal success and resume.
- [x] Extend calm to authored stable-ID identical-beast groups. A successful
  action applies to its selected beast; player damage or a new player-applied
  condition on any linked beast ends the calm. Validate links, preserve old
  saves and event logs, verify replay, and let the terminal cycle to an
  additional beast.
- [ ] Route damage and conditions caused by other party members through the
  same calm-ending rule when party-controlled actions are modeled.
  - [x] End calm after positive damage from a direct companion strike to the
    same beast or an explicitly linked identical beast. Record and replay the
    condition transition; verify save round-trip and provide an isolated
    Academy terminal fixture.
  - [x] Run the isolated 80×24 route and confirm the linked beast remains
    uncalmed after save and resume. The companion-strike fixture calmed the
    stable-ID second beast, saved and resumed it in round 2, then Iren dealt
    3 damage to the linked primary beast. The replayed
    `CombatConditionsEndedByCompanionDamage` event removed the second beast's
    calm; the saved round-2 state resumed with an empty condition list and Iren
    marked as acted. Strict pack validation reported zero warnings and errors;
    the fixture doctor reported `ok`.
  - [ ] End calm when companion actions impose a condition after such actions
    are modeled. Current companion duel actions do not impose conditions.

## Monster Hunting track study - 2026-12-21

- [x] Study authored beast or dark-being tracks for ten minutes. Reveal the
  creature's name, size, and speed, with an optional Hunted mark. A new study
  replaces or clears the prior mark.
- [x] Bind tagged tracking and recall checks to the currently Hunted creature.
  Verify feature gating, time, save round-trip, replay, and the Academy route.
- [x] Sense direction and distance within 30 feet while actively tracking the
  Hunted creature. Scene-authored observations supply the current location.
  Verify the boundary, context, replay, save resume, and terminal route.

## Survivalist Hit Dice - 2026-12-22

- [x] Reroll a short-rest Hit Die whose face is below the resting character's
  proficiency bonus once, then use the higher result. Verify individual and
  batch spending, replay, save resume, and the Academy terminal route.
- [x] Ignore difficult-terrain travel time for the group when Survivalist is
  active. Verify regional and pace modifiers, preview, and journey resume.
- [x] Apply Survivalist's rest-watch benefit during an authored interruption
  when the character is keeping watch.

## Detecting Traces - 2026-12-22

- [x] Offer Detecting Traces in both Wands & Wizards catalogs. Sense authored
  magic within 30 feet while concentrating. Apply the source's stone, common
  metal, wood, and dirt thresholds.
- [x] Allow an action to inspect a visible sensed source and reveal its school
  when present. Keep hidden sources out of the terminal and transcript.
  Save and resume the sense and inspected auras.
- [ ] Extend the scene-local model to moving sources and concentration across
  scene transitions or duels when shared positions and concentration are modeled.

## Vampirism vision and proficiency - 2026-12-22

- [x] Offer Vampirism in both Wands & Wizards catalogs with Persuasion
  proficiency and 120-foot darkvision.
- [x] Resolve authored bright light, dim light, and darkness. Darkvision turns
  dim light into bright light and darkness into dim, grayscale vision.
  Apply Disadvantage to sight-based Perception in dim light or darkness seen
  through darkvision. Reject unseen checks before rolling.
- [x] Verify the Academy's dark alcove with and without the feat, including
  grayscale text, Perception, save resume, and exact migration.
- [ ] Finish the Vampirism needs that still lack a source-defined world rule.
  Sunlight, aging, residence invitations, and garlic aversion now have typed
  effects and Academy routes below. Blood-tagged provisions cover exhaustion
  recovery; the source gives no interval or quantity for other sustenance.

## Vampirism provisions - 2026-12-22

- [x] Replace food and drink with one blood-tagged provision for exhaustion
  recovery when the ruleset requires long-rest supplies. Validate the consumed
  item when replaying the rest event. Ordinary characters retain their existing
  food and drink requirements.
- [x] Offer an Animal Blood Flask at the Academy apothecary. Preserve existing
  stock and balances when upgrading an older save. Verify terminal rest and
  resume with blood and with ordinary supplies.
- [ ] Define a shared sustenance schedule for needs outside exhaustion recovery.
  The source gives no interval or quantity. Sunlight, aging, residence
  invitations, and garlic aversion are implemented in the sections below.

## Vampirism sunlight checks - 2026-12-22

- [x] Apply Disadvantage to attacks and sight-based Perception when the
  vampire or the target is in direct sunlight. Distinguish sunlight from
  ordinary bright light.
- [x] Author Academy checks and a tactical court with sunlit and shaded zones.
  Verify feature and ordinary characters, zone movement, validation, and resume.
- [x] Apply one damage at the start of the vampire's turn in direct sunlight.
  Aging, invitations, and garlic are recorded in their own completed sections.

## Vampirism turn-start damage - 2026-12-22

- [x] Apply the configured damage once per exposed combat turn. Record the
  round in the save, validate replay, and resolve concentration and defeat.
- [x] Verify the Academy court, movement into shade, resume, and the exact
  predecessor save upgrade. Shared sustenance and general old-age rules remain
  open where no source threshold or schedule is available.

## Vampirism residence invitations - 2026-12-22

- [x] Require an authorized occupant's invitation for a character with the
  configured feature. Allow ordinary characters to enter.
- [x] Save and replay invitations by residence. Validate occupants, feature
  references, conflicting definitions, and direct entry routes.
- [x] Verify the Academy threshold, invitation, entry, and resume. Upgrade
  exact 0.1.205 saves to 0.1.206 with no initial invitations.
- [x] Implement the source's aging and garlic traits through the Academy
  studies and typed feature effects.

## Vampirism garlic aversion - 2026-12-22

- [x] Add a typed substance aversion feature to both Wands & Wizards packs.
  Resolve smell, touch, and eating against active features.
- [x] Prevent a repelled approach and report intense pain on contact or
  consumption. Validate item references and replayed reactions.
- [x] Verify the Academy study and exact 0.1.206 save upgrade. Keep pain
  qualitative because the source gives no damage amount.
- [x] Implement the source's aging traits through the age and magical aging model.

## Vampirism aging - 2026-12-22

- [x] Record optional starting age and advance it using the ruleset's year
  length and the shared clock. Preserve unknown ages in older saves.
- [x] Add the typed Vampirism age immunity and temporary magical aging.
  Validate source references, dice, duration, and replayed rolls.
- [x] Add the Academy Aging Potion study and configured sheet field. Verify
  dose sizes, expiry, immunity, replay, resume, and the exact 0.1.207 upgrade.
- [ ] Define general old-age mortality and penalties if a rules profile
  supplies thresholds. The source gives no universal threshold.

## Survivalist rest watch - 2026-12-22

- [x] Add an opt-in long-rest interruption to encounter content. Record the
  elapsed minutes and whether the player kept watch. An interrupted rest
  grants no long-rest recovery.
- [x] Apply Survivalist's group surprise protection only during a watched
  rest. Keep other surprise-prevention features and ordinary rests unchanged.
- [x] Validate the interruption, replay the complete opening, and preserve
  existing saves. Verify both watch choices and the feature-free case.

The isolated terminal playtest resumed the watched Survivalist at round 1.
Unwatched and feature-free controls resumed at round 2. All 1,644 workspace
tests and the strict verification gates passed.

## Crinus Muto appearance - 2026-12-22

- [x] Apply the source's self-only hair, eyebrow, and facial-hair change
  for one hour in both Wands & Wizards packs.
- [x] Allow the player to describe the active change with the shared appearance
  command. Show it on the configured character sheet and expire it with the spell.
- [x] Cover rejected descriptions, event replay, expiry, save/resume, and
  compatibility with the preceding Academy release.
- [x] Resolve an authored scene observer's Investigation action against the
  caster's saved spell DC when the player identifies a drastic change.
- [x] Include the latest inspection for each disguise and observer in Keen
  Mind Memories. Keep the recorded DC, roll, recognition result, and time from
  the validated event log; add no save fields.
- [x] Run the focused isolated Academy route at 80x24 from the authored
  disguise-study checkpoint. Cast Crinus Muto, describe the change, and ask
  Iren to inspect it. The check resolved as Investigation 9 vs DC 10 with no
  recognition; after quit and resume, Memories retained the same result and
  event time.
- [ ] Extend recognition to autonomous combatants and persistent NPC knowledge.

Run `./scripts/prepare-crinus-muto-playtest.ps1` with a fresh destination.
In the copied pack, open the spellbook with `p`, select Crinus Muto, and cast
with `z` and Enter. Return to the story, press `L`, and enter a description.
Open `c` to inspect Appearance, then quit and resume to verify the change.

For the inspection recall route, run
`./scripts/prepare-crinus-muto-playtest.ps1 -Destination target/crinus-muto-keen-playtest`
and start `cargo run -p storyforge-tui -- play --pack target/crinus-muto-keen-playtest`.
Cast Crinus Muto, describe a drastic change with `L`, take the service stair,
visit Iren's disguise study, and ask Iren to inspect it. Quit and resume, open
the journal with `l`, then press `Left` to reach Memories. The inspection's
Investigation total, DC, outcome, and time should remain visible. The automated
Academy transcript covers the full route. To repeat the focused manual route,
prepare a fresh copy and set its saved `active_scene` to
`academy.scene.disguise-study` before launch. This checkpoint exercises the
spell, inspection, and save/resume interaction without selecting unrelated
practice choices.

## Keen Mind quest journal recall - 2026-12-22

- [x] Recall visible quest and objective updates within the feature's window.
  Keep the latest recorded state for each quest or objective, and omit locked
  objectives and reward effects. Verify transition consistency, expiry,
  feature gating, journal rendering, and save restoration.

The broader recall item remains open for other information the game records.

Run the isolated Keen Mind playtest with
`./scripts/prepare-keen-mind-hints-playtest.ps1 -Destination target/keen-quest-playtest`.
Play that pack, take the service stair, then open the journal with `l` and
press Left to reach Memories. The new side-passage quest and the updated
practice-ring objectives appear. Quit and resume to verify the entries.
All 1,701 workspace tests and strict verification gates passed.

## Keen Mind class training recall - 2026-12-22

- [x] Include the original training points and any learned feature in an
  attended-class memory. Preserve progress before later classes and omit
  unsupported training records. Verify the training threshold and resume.

Run `./scripts/prepare-keen-mind-hints-playtest.ps1 -Destination target/keen-training-playtest`
and play that pack. From the map, press W and confirm a one-hour wait.
Open School with K, select Metamorphosis I, and attend. Open the journal
with l and press Left for Memories. It shows 3/5 training points.
Wait another 30 minutes, attend Metamorphosis II, and return to Memories.
It shows the learned feature after resume. All 1,701 workspace tests and
strict verification gates passed.

## Keen Mind class cohort points - 2026-12-22

- [x] Include cohort point changes attributed to each attended class in its
  memory. Match the event, session, day, and saved ledger entry. Omit
  unsupported or duplicate entries and preserve the original reason.

## True Alchemist natural aging - 2026-12-22

- [x] Apply the source's one-year-per-decade natural aging rate when the
  level-18 Transfiguration feature is active. Preserve fractional minutes
  across saves and give age immunity precedence.
- [ ] Model the unique Philosopher's Stone and Elixir of Life when the
  shared unique-object and transformation rules are available. General
  natural-cause mortality also remains unmodeled.

## Keen Mind visual observations - 2026-12-22

The Memories journal includes the latest visible observation of each subject
in a scene. It preserves the text actually seen, including grayscale descriptions
from darkvision. Unseen subjects remain absent. The existing recall window and
feature requirement apply. The journal reconstructs observations from the
recorded timeline, so saves need no new fields.

Run `./scripts/prepare-keen-observation-playtest.ps1` with a fresh destination.
Play the copy, cast Lumos with `p`, and take the service stair to the route.
Look at the nearby alcove marker, then open the journal with `l` and press
Left to reach Memories. Quit and resume to check the same observation.

## Keen Mind inspected auras - 2026-12-22

The Memories journal retains the latest name and school shown when a visible
magic aura was inspected. Ending the sense or leaving the scene preserves the
recorded detail. Uninspected and hidden sources remain absent. The existing
event history supplies the information without adding save fields.

Run `./scripts/prepare-keen-aura-playtest.ps1` with a fresh destination.
Play the copy, take the service stair, concentrate to sense nearby magic, and
inspect the stair lantern's aura. End the sense and open Memories with `l`,
then Left. Quit and resume to check that the school remains visible.

## Keen Mind disguise inspection recall - 2026-12-30

- [x] Reconstruct the newest validated disguise inspection per condition and
  observer inside the existing recall window.
- [x] Keep the exact observer name, DC, Investigation roll, outcome, and
  event-time clock value; gate the entries on Keen Mind and expire them with
  other recalled knowledge.
- [x] Verify core serialization/resume, feature gating and expiry, the journal
  TestBackend rendering, and an Academy transcript that resumes into Memories.
- [x] Run the interactive Academy route from the command above. The recorded
  80x24 check inspected Crinus Muto at Investigation 9 vs DC 10, then resumed
  into Memories with the same result and event time.

Autonomous combatant inspections and persistent NPC knowledge remain open.
The event timeline adds no saved fields or schema migration.
Focused core and journal tests pass, and the Academy transcript resumes into
Memories with both the exact Investigation result and disguise outcome.
`cargo fmt --all --check`, locked workspace check, strict all-target/all-feature
Clippy, and the full all-feature suite pass: 2,040 passed, three ignored,
including 636 TUI unit tests and all 107 terminal transcripts. Strict Academy
and playtest-copy validation report zero diagnostics; W&W ruleset validation
and Academy doctor pass. The focused interactive inspection and Memories
save/resume check are complete, as recorded in the guide and review ledger.

## Keen Mind active scene-check recall - 2026-12-30

- [x] Reconstruct the newest active check result for each authored
  `(scene, choice)` pair from the saved event timeline. Preserve ability, d20,
  modifier, DC, total, success or failure, optional dice detail, and the
  event-time clock value. Passive checks, unlinked checks, and opposed stealth
  checks with a separate outcome event remain absent from this generic entry.
- [x] Apply the existing Keen Mind recall window and feature gate. No saved
  fields or schema migration are needed.
- [x] Verify repeated attempts, multiple choices, passive, unlinked, and
  opposed-stealth omission, expiry, feature gating, event-log
  serialization/resume, the Memories TestBackend display, and an Academy
  transcript that performs the active check and resumes into Memories.
- [x] Run the isolated Academy route interactively at 80x24. The active check
  resolved as Intelligence 18 +2 = 20 vs DC 12 (success). After quitting and
  relaunching the same isolated copy, Memories showed the saved Scene check
  entry with its result and time.

Run `./scripts/prepare-keen-mind-hints-playtest.ps1 -Destination
target/keen-active-check-playtest`, then
`cargo run -p storyforge-tui -- play --pack target/keen-active-check-playtest`.
From Arrival, choose “Search for another route.” Open the journal with `l` and
press Left to reach Memories. Verify the recorded Intelligence check shows its
d20, modifier, total, DC, outcome, and time. Quit and resume to verify the entry
is reconstructed from the saved event timeline.

`cargo fmt --all --check`, locked workspace check, strict all-target/all-feature
Clippy, and the all-feature workspace suite pass: 2,043 passed and three
ignored, including 637 TUI unit tests and all 108 terminal transcripts. Strict
Academy and W&W validation report zero diagnostics; Academy doctor reports
`ok`. The interactive route and save/resume check are complete. This slice
used only existing project rules and content; edition-specific work remains
deferred until the user provides the 2014 and 2024 source material.
