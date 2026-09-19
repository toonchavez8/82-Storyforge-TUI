# Phase 05.2 tasklist: ruleset and character platform

## 5.2.1 Pack foundation

- [x] Add serializable core ruleset schema types.
- [x] Add deterministic ruleset loading and fingerprinting.
- [x] Add ruleset validation and lookup APIs.
- [x] Link campaign manifests to ruleset packs.
- [x] Add initial 2014 SRD, 2024 SRD, and Wands & Wizards packs.
- [x] Add pack and campaign integration tests.
- [x] Allow campaigns to own a complete relative ruleset directory.

Milestone 5.2.1 evidence: all three bundled profiles pass strict standalone
validation; the academy campaign resolves and fingerprints its Wands & Wizards
profile; focused tests cover edition capabilities, aliases, ability mappings,
missing references, and campaign linkage.

## 5.2.2 Generic character aggregate

- [x] Add generic draft selections and class-level entries.
- [x] Add multiclass capability and prerequisite validation.
- [x] Add generic proficiencies, resources, features, and extension values.
- [x] Add save metadata and migration from the current character aggregate.

Milestone 5.2.2 evidence: `CharacterAggregate` is serialized beside the legacy
projection, class additions enforce ruleset capabilities and prerequisites,
schema 1 saves migrate to schema 2 metadata, and legacy choices are preserved
under `legacy.*` categories with provenance.

## 5.2.3 Effect and derivation engine

- [x] Compile and apply declarative effects.
- [x] Evaluate formulas with cycle detection and provenance.
- [x] Derive common 5e and ruleset-specific statistics.

## 5.2.4 Data-driven creation and sheets

- [ ] Replace fixed creation stages with configured steps.
- [x] Let configured pack categories supply the bundled creation choices while
  the fixed-stage migration remains active.
- [x] Render dynamic character-sheet sections.
- [x] Add validated RON character import/export.
- [x] Add startup campaign discovery and selection before character creation.
- [x] Stream transparent animated start-menu artwork through the terminal image
  protocol.

## 5.2.5 Complete baseline adapters

- [ ] Complete the redistributable 2014 SRD profile.
- [ ] Complete the redistributable 2024 SRD profile.
- [x] Add the first Wands & Wizards vertical slice with four houses, four
  backgrounds, four wands, four familiars, four feat choices, four schools,
  three casting styles, core skills, resources, and spell entries.
- [ ] Complete the Wands & Wizards profile.
- [ ] Add end-to-end creation and sheet fixtures for all profiles.
