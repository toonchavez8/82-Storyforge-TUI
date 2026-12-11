# Phase 05.3 tasklist: Wands & Wizards level-one creation

Current content versions: Academy 0.1.125, embedded W&W 1.4-storyforge.137,
standalone W&W 1.4-storyforge.131, and D&D 2014/2024 SRD 0.1.4. Save schema
11 remains current. The later
version numbers in completed checklist entries are historical milestone values;
the unchecked feat, class/school, and spell-data work below remains open.

## Flow platform

- [x] Add ordered ruleset-configured creation steps.
- [x] Store configured selections by category ID.
- [x] Validate option ownership, count limits, and prerequisites in core.
- [x] Add prerequisite-gated creation steps and cascade-remove choices that
  become invalid when an earlier choice changes.
- [x] Preserve fixed-stage save compatibility during the migration.
- [x] Build the generic aggregate and legacy gameplay projection at completion.

## Content and presentation

- [x] Declare the Academy creation order in the campaign-owned ruleset pack.
- [x] Put Casting Style-specific cantrip and known-spell choices after wand,
  identity, ability scores, and ability adjustments, immediately before Review.
  Each step also requires its selected Casting Style and an already-selected
  Wand. Level-one spell choices stay in character creation because the W&W
  class tables define starting known-spell counts.
- [x] Manually complete a W&W level-one character at 80x24 in an isolated
  Academy copy. The path reached Review only after Wand, required choices, four
  cantrips, and three known spells. After relaunch, the configured sheet showed
  the completed identity and equipment, and the spellbook retained all seven
  spell choices with the profile's spells-known policy. The production pack and
  save were untouched; schema 11 remains current.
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
  once-per-long-rest charm action, Wisdom save, timed Charmed condition, and
  recharge still need runtime support in Phase 6.
- [ ] Implement the other Innate Feats and remaining source-defined feat
  options and effects. Parseltongue and Veela Charm's skill choice are completed
  slices. Veela Charm's duel action and timed condition are implemented in
  Phase 6; its manual Academy target check remains open.
- [x] Add level-one School of Magic feature choices for Willpower and
  Technique, plus the related Auror Training and Natural Remedies skill
  choices. Intellect skips this step and receives both school features at
  level 3 according to the source rules.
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
  level-10 features do not require these dependent picks. The remaining group
  travel, watch, and Hit Dice benefits still need party/rest-group support.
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
