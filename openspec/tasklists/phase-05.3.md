# Phase 05.3 tasklist: Wands & Wizards level-one creation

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
