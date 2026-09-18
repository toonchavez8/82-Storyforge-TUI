# Phase 02 tasklist: save, load, and migrations

- Status: complete for authoritative Phase 0-4 state.
- [x] Add versioned save envelopes.
- [x] Add crash-recoverable temp-file writes and backups.
- [x] Add corrupt-save recovery.
- [x] Save creation drafts, characters, current game state, and RNG position.
- [x] Add the legacy-to-version-1 migration and fixtures.
- [x] Add isolated temporary-directory tests.
- [x] Validate the autosave slot and campaign content fingerprint.
- [x] Persist and resume authoritative combat state.

World, quest, social, and inventory aggregates remain explicitly deferred until
their systems become authoritative in later phases.
