# Maintainability and modularization

## Scope

This rule applies across the Rust workspace from December 22, 2026 onward.
Keep production modules focused on a clear responsibility. Split large files
where the resulting names and boundaries make the code easier to navigate.
Tests may remain grouped when shared setup and scenarios make them readable.
Keep public interfaces, save compatibility, and runtime behavior stable during
structural changes.

Document module responsibilities and explain ownership, invariants, legacy
compatibility, and subtle control flow where the code alone leaves questions.
Maintain comments alongside the code they describe. Public APIs retain useful
documentation.

## Work list

- [x] Record the rule in the project instructions and continuation goal.
- [ ] Review production files across all crates and record their responsibilities.
- [x] Split `storyforge-tui/src/app.rs` into focused modules for application
  state, saves, spellbook, level-up, world interactions, and input as appropriate.
- [ ] Split `storyforge-core/src/engine.rs` around coherent command and rule
  responsibilities while preserving event replay boundaries.
- [x] Split `storyforge-tui/src/ui.rs` by rendering responsibility.
- [ ] Review and split `storyforge-content/src/ruleset.rs` and
  `storyforge-content/src/validation.rs`.
- [ ] Review `magic.rs`, `rules.rs`, `creation.rs`, and other production files
  identified by the audit. Split where responsibilities warrant it.
- [ ] Run formatting, locked checks, strict Clippy, workspace tests, and
  relevant terminal and save-resume checks after each structural migration.

## Initial inventory

The December 22 review found approximately 32,000 production lines before the
test module in `engine.rs`, 17,700 in `app.rs`, and 10,800 in `ui.rs`.
The corresponding counts for content `ruleset.rs` and `validation.rs` were
4,900 and 3,200. Core `rules.rs`, `magic.rs`, and `creation.rs` also merit a
responsibility review. These counts guide prioritization. Module boundaries
follow the code's responsibilities.

## Application split verification

The application workflows now live in focused modules under
`storyforge-tui/src/app/`. Save decoding, migrations, and published Academy
fingerprints are separated from input, routing, world interactions, creation,
level-up, spellbook, inventory, and terminal workflows. The application root
retains shared state and the existing test scenarios.

Formatting, locked workspace checks, strict Clippy, and all 1,757 workspace
tests passed. Strict Academy, Wands & Wizards, and 2014 and 2024 SRD validation
and the campaign doctors passed. An isolated Befuddlement and Finite Incantatem
terminal playtest and subsequent resume passed.

## Rendering split verification

The TUI rendering modules separate layout, transcript, character sheets,
combat, inventory, spellbook, journal, school, and world screens. The root
keeps the public rendering entry points and existing snapshot tests.

Formatting, locked checks, strict Clippy, all 1,757 workspace tests, strict
content validation, and campaign doctors passed. The isolated dispel terminal
route and its subsequent resume passed.
