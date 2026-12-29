# Phase 13 tasklist: testing, observability, and performance

- [x] Add the complete test pyramid.
- [x] Add property tests for state invariants.
- [x] Add terminal snapshots and route fixtures.
- [x] Add save migration fixtures.
- [x] Add structured logs and `doctor`.
- [x] Measure initialization, validation, rendering, input, save, and load
  against the initial budgets. Verify idle terminal silence.
- [x] Test terminal restoration on normal and panic exits in isolated
  pseudo-terminals. Verify raw mode, alternate-screen exit, and panic logging.
- [x] Normalize snapshot input line endings so accessibility snapshots compare
  consistently across Windows and Linux checkouts.

The [verification guide](../../docs/verification.md) records the local checks,
diagnostic privacy boundary, and measurement commands. The Windows and Linux
workflow runs the locked workspace checks and audits allowlisted staging inputs.
The [review ledger](../review-ledger.md#performance-measurements--2026-12-20)
records the release measurements and their machine and terminal boundaries.
