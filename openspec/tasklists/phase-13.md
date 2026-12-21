# Phase 13 tasklist: testing, observability, and performance

- [x] Add the complete test pyramid.
- [x] Add property tests for state invariants.
- [x] Add terminal snapshots and route fixtures.
- [x] Add save migration fixtures.
- [x] Add structured logs and `doctor`.
- [ ] Complete measured performance budgets across all hot paths.
- [x] Test terminal restoration on normal and panic exits in isolated
  pseudo-terminals. Verify raw mode, alternate-screen exit, and panic logging.

The [verification guide](../../docs/verification.md) records the local checks,
diagnostic privacy boundary, and measurement commands. The Windows and Linux
workflow runs the locked workspace checks and audits allowlisted staging inputs.
