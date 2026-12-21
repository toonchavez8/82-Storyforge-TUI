# Phase 12 tasklist: private content and modding

Decision gate: npm/npx packaging is excluded from this phase and every release
phase unless the product owner explicitly revises OpenSpec.

- [x] Add explicit pack selection.
- [x] Add pack dependencies and load order.
- [x] Add namespaced collision checks.
- [x] Reject unsafe paths and symlink escapes.
- [x] Add pack scaffold and provenance workflow.
- [x] Add public-release private-content audit.

The [pack guide](../../docs/private-packs.md) documents local selection,
overrides, recovery, and the public staging check. The [boundary tests](../../crates/storyforge-content/tests/pack_boundaries.rs)
exercise original fixtures. Save metadata retains the ordered mod identities
and fingerprints. Older saves without mod metadata load as unmodded saves.

- [x] Protect incompatible primary and backup saves through exit. Check
  campaign identity, ruleset fingerprints, and supported save versions before
  allowing another autosave.
