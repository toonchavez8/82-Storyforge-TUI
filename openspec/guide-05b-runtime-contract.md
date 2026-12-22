# Guide 05b: runtime contract

Status: accepted for the Phase 0-4 vertical slice.

## Keyboard contract

- `j` and `k` move focus between dashboard panels.
- Arrow keys or `w/a/s/d` move within the focused panel.
- `Enter` confirms the selected action.
- `v` toggles the dice tray inside the Quest panel without stealing focus.
- `Esc` backs out of a secondary view or quits from the Story screen.

Screens may redraw after state changes, but redraws must not change focus or the
selected compact-layout tab. Idle frames are not redrawn.

## Terminal-size matrix

| Width | Height | Mode | Behavior |
| --- | --- | --- | --- |
| Below 80 | Any | Too small | Show the resize warning. |
| Any | Below 24 | Too small | Show the resize warning. |
| 80-99 | 24+ | Compact | Story plus one selected detail tab. |
| 100+ | 24-29 | Compact | Preserve the compact vertical layout. |
| 100+ | 30+ | Standard | Story plus the four-panel detail grid. |

The thresholds are defined in `crates/storyforge-tui/src/layout.rs` and covered
by boundary tests.

## Performance budgets

These are Phase 0-4 budgets, measured on a local debug build unless noted.
They are guardrails rather than release benchmarks; Phase 13 will automate
them.

| Operation | Budget | Current enforcement |
| --- | --- | --- |
| Input poll to next frame | 100 ms | 80 ms event poll; dirty frames only. |
| Idle redraw rate | 0 frames/sec | Main loop draws only when dirty. |
| Dice animation cadence | 80 ms | Tick-driven while the tray is visible. |
| Demo pack load and validation | 250 ms excluding process startup | `storyforge validate` smoke run. |
| Autosave write | 250 ms for the demo save | Temporary write, sync, backup, replace. |
| Standard-layout render | 16 ms target | Pure Ratatui render; benchmark deferred to Phase 13. |

## CLI contract

All pack-aware commands accept `--pack <path>` and return a non-zero status on
load or validation errors.

| Command | Contract |
| --- | --- |
| `storyforge play --pack <path>` | Validate, load/resume, and start the TUI. |
| `storyforge validate --pack <path> [--strict]` | Print diagnostics; strict mode also rejects warnings. |
| `storyforge validate-ruleset --ruleset <path> [--strict]` | Validate a standalone ruleset pack and its references. |
| `storyforge doctor --pack <path>` | Check loading, validation, fingerprinting, and save location. |
| `storyforge headless --pack <path> --route <route>` | Run a deterministic combat save/resume fixture. |
| No command | Alias for playing `campaigns/academy-demo`. |

`doctor` may gain platform and release diagnostics later, but it must retain
the same pack-loading and error semantics.

## Heroic Inspiration scene preview

An active scene check can preview its dice when the character has Heroic
Inspiration. Enter accepts the result, a numbered key rerolls one die, and Esc
cancels without advancing the random stream. The core records the chosen die
and replacement, then validates the complete event batch during replay.
The line-oriented interface lists acceptance, each die, and cancellation.

The Glass Observatory chart route exercises the preview at terminal size.

## Heroic Inspiration investigation preview

Opening an active investigation can show a pending roll. The player can
accept, reroll one die, or cancel. The line-oriented view lists the same
choices. An investigation records testimony only after the decision.

## Heroic Inspiration cipher preview

An eligible cipher check opens the same full-pane preview as an investigation.
Enter accepts the roll, the die number rerolls it, and Esc cancels. The
line-oriented view offers the same decisions.

## Heroic Inspiration exam preview

An active final exam opens the full-pane preview. Enter accepts, a die number
rerolls, and Esc cancels. The line-oriented view offers the same choices.
Preparation and passive checks retain their normal flow.

## Heroic Inspiration crafting preview

A checked recipe shows the original roll and offers acceptance, a die reroll,
or cancellation. The final result determines the output. The isolated Academy
playtest covers the terminal controls and save resume.

## Heroic Inspiration potion analysis preview

A valid potion analysis offers the shared roll preview. Enter accepts, a die
number rerolls, and Esc cancels. A selected Foresight result retains its own
flow. The line-oriented interface offers the same choices.
