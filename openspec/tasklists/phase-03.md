# Phase 03 tasklist: scenes and checks

- Status: complete.
- [x] Add typed scene conditions and effects.
- [x] Add visible, disabled, and hidden choices.
- [x] Recheck hidden, disabled, and flag-condition gates in the root choice
  command. Older serialized selection payloads default `hidden` to false; the
  field is transient command data and does not change save schema.
- [x] Add scene execution and history.
- [x] Add deterministic checks and roll reveal state.
- [x] Migrate the demo scene schema.
- [x] Add success, failure, and rejection tests, including direct attempts to
  confirm hidden or disabled choices without gameplay mutation or RNG use.
