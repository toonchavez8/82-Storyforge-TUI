# Phase 5.2: ruleset and character platform

Status: active; milestones 5.2.1, 5.2.2, and 5.2.3 complete; 5.2.4 remains
active for configured creation steps. The first Wands & Wizards pack slice is
loaded by the academy campaign and is covered by strict validation.

## Intent

Move character rules out of fixed Rust enums and campaign-specific creation
code into versioned ruleset packs. A campaign selects one ruleset pack, and the
same engine can then build, validate, derive, save, and render characters for
2014 5e, 2024 5e, Wands & Wizards, or a user-authored compatible system.

This phase establishes a platform rather than copying rulebook prose into the
engine. Storyforge may bundle redistributable SRD-compatible data. Other
material remains in user-owned or imported packs.

## Accepted Decisions

- Rules live in independent ruleset packs selected by `rules-profile`.
- Ruleset files use RON and stable namespaced IDs.
- Both 2014 and 2024 5e editions are explicit, versioned profiles.
- Generic 5e characters support multiclass progression; individual rulesets
  may forbid multiclassing. Wands & Wizards forbids it.
- Features use a typed declarative effect DSL. Executable scripts are out of
  scope for this phase.
- Character-sheet sections, labels, fields, and visibility are ruleset data.
- The Wands & Wizards source markdown is a reference, not a runtime dependency.
- House replaces race/species for Wands & Wizards. Blood/heritage is a separate
  mechanical choice.
- Wand and narrative background are separate choices.
- `History of Magic` is the canonical Wands & Wizards skill name. Source names
  such as `Magical Theory` may be retained as aliases.
- The six ability rows on the supplied sheet are saving throws; the eighteen
  named rows are skills.
- House, blood, alignment, casting style, school of magic, wand components,
  familiar, corruption, schedule, and spellcasting are mechanical data.

## Pack Layout

```text
rulesets/<ruleset-id>/
  ruleset.ron       # identity, edition, capabilities, terminology, file map
  catalog.ron       # abilities, skills, resources, options, and atomic features
  sheet.ron         # dynamic character-sheet sections
```

Large packs may later split catalog collections into nested files without
changing the compiled runtime model. Paths are relative to the ruleset root.
Campaigns may also own a complete `ruleset/` directory and point to it with a
relative `ruleset-path`; this keeps campaign-specific character creation rules
isolated from other campaigns using the same executable.

## Runtime Boundaries

- `storyforge-content` reads, fingerprints, and validates ruleset packs.
- `storyforge-core` owns serializable ruleset vocabulary, formulas, effects,
  character selections, class levels, resources, and derived character data.
- `storyforge-tui` renders sheet definitions but does not calculate rules.
- Campaign loading fails when its selected ruleset is absent or invalid.
- The default TUI start menu discovers campaign directories, validates their
  selected rulesets, and loads only the campaign selected by the player.
- The start menu streams its embedded transparent GIF through the detected
  terminal image protocol, with a portable text fallback when none is usable.
- A save records the campaign/ruleset compatibility fingerprint, ruleset ID,
  schema version, and fingerprint before generic characters replace the current
  save payload; saves cannot be resumed under a different campaign content
  fingerprint.

## Declarative Effects

The initial DSL must represent ability adjustments and maximums; skill, saving
throw, language, tool, armor, weapon, and spell proficiency; resource grants;
feature grants; hit dice; casting abilities; configured choices; numeric
modifiers; prerequisites; conditions; and deterministic formulas.

Unknown effect variants or unresolved references are validation errors. The
engine must never execute arbitrary pack code.

## Character Model Target

A generic completed character contains identity fields, ability values,
ruleset-defined selections, one or more class-level entries, proficiencies,
features, resources, inventory references, spellcasting state, and extension
values. Derived values are rebuilt from source choices and effects rather than
stored as untraceable UI values.

The Wands & Wizards adapter maps:

| 5e concept | Wands & Wizards concept |
| --- | --- |
| Race/species | House |
| Heritage extension | Blood/heritage |
| Class | Casting style |
| Subclass/archetype | School of magic |
| Background | Narrative background |
| Arcane focus/background extension | Wand |

## Milestones

### 5.2.1 Pack foundation

- Add serializable ruleset schema types to core.
- Load `ruleset.ron`, `catalog.ron`, and `sheet.ron` deterministically.
- Validate IDs, references, formulas, skills, creation categories, and sheets.
- Resolve the campaign's `rules-profile` and include ruleset files in its
  compatibility fingerprint.
- Add initial 2014 SRD, 2024 SRD, and Wands & Wizards packs.

### 5.2.2 Generic character aggregate

- [x] Add ruleset ID/fingerprint and generic selections to character drafts.
- [x] Add class-level entries and multiclass prerequisite validation.
- [x] Add proficiencies, resources, features, extension values, and provenance.
- [x] Migrate current saves without silently changing completed characters.

### 5.2.3 Effect and derivation engine

- [x] Compile options and features into deterministic effects.
- [x] Evaluate formulas with cycle detection and explainable provenance.
- [x] Derive HP, armor class, initiative, speed, proficiency bonus, saves,
  skills, spell attack, spell save DC, slots, and ruleset resources.

### 5.2.4 Data-driven creation and sheets

- [ ] Replace the fixed creation-stage enum with configured creation steps.
- [x] Allow empty campaign choice sections to resolve from ruleset categories
  during the fixed-stage migration.
- [x] Render configured option details and validation problems.
- [x] Render dynamic character-sheet sections at compact and standard sizes,
  including a bordered at-a-glance dashboard for active characters.
- [x] Support RON character import/export with validation diagnostics.
- [x] Discover campaigns in the startup menu and load the selected campaign
  before character creation.

### 5.2.5 Complete baseline adapters

- Complete redistributable 2014 and 2024 SRD baseline packs.
- The first Wands & Wizards slice now includes four houses, four backgrounds,
  four wands, four familiars, four feat choices, four schools, three casting
  styles, core skills, resources, and four spell entries. It is intentionally
  not the complete adapter yet: blood selection, progression tables, and full
  end-to-end fixtures remain open.
- Complete Wands & Wizards houses, blood choices, casting styles, schools,
  backgrounds, wands, skills, familiar, corruption, schedule, and spell data.
- Add conversion and end-to-end creation fixtures for all three profiles.

## Acceptance Criteria

- A campaign cannot start with a missing, incompatible, or invalid ruleset.
- Pack validation reports all discoverable errors in one run.
- Two packs may use different labels and skill lists without Rust code changes.
- Multiclass support is enabled by the selected ruleset, not globally assumed.
- Wands & Wizards Herbology resolves from Intelligence and Potion-making from
  Wisdom through pack data.
- Saving throws and skills remain distinct proficiency domains.
- Sheet layout and labels come from `sheet.ron`.
- Ruleset selection and fingerprints survive save/resume before the generic
  character migration is declared complete.
- Focused tests cover loading, duplicate IDs, missing references, invalid
  formulas, edition capability differences, and campaign linkage.

## Non-Goals

- Parsing the Obsidian rulebook at runtime.
- Bundling non-redistributable 5e books or proprietary campaign data.
- Executing scripts supplied by ruleset packs.
- Implementing a graphical rules editor in this phase.
