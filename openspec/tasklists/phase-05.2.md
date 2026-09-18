# Phase 05.2 tasklist: ruleset and character platform

## 5.2.1 Pack foundation

- [x] Add serializable core ruleset schema types.
- [x] Add deterministic ruleset loading and fingerprinting.
- [x] Add ruleset validation and lookup APIs.
- [x] Link campaign manifests to ruleset packs.
- [x] Add initial 2014 SRD, 2024 SRD, and Wands & Wizards packs.
- [x] Add pack and campaign integration tests.

Milestone 5.2.1 evidence: all three bundled profiles pass strict standalone
validation; the academy campaign resolves and fingerprints its Wands & Wizards
profile; focused tests cover edition capabilities, aliases, ability mappings,
missing references, and campaign linkage.

## 5.2.2 Generic character aggregate

- [ ] Add generic draft selections and class-level entries.
- [ ] Add multiclass capability and prerequisite validation.
- [ ] Add generic proficiencies, resources, features, and extension values.
- [ ] Add save metadata and migration from the current character aggregate.

## 5.2.3 Effect and derivation engine

- [ ] Compile and apply declarative effects.
- [ ] Evaluate formulas with cycle detection and provenance.
- [ ] Derive common 5e and ruleset-specific statistics.

## 5.2.4 Data-driven creation and sheets

- [ ] Replace fixed creation stages with configured steps.
- [ ] Render dynamic character-sheet sections.
- [ ] Add validated RON character import/export.

## 5.2.5 Complete baseline adapters

- [ ] Complete the redistributable 2014 SRD profile.
- [ ] Complete the redistributable 2024 SRD profile.
- [ ] Complete the Wands & Wizards profile.
- [ ] Add end-to-end creation and sheet fixtures for all profiles.
