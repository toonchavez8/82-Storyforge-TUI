# Verification and diagnostics

Run the workspace gate from the repository root.

```powershell
cargo fmt --all --check
cargo check --workspace --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --all-features --locked
cargo doc --workspace --no-deps --locked
cargo run -p storyforge-tui -- validate --pack campaigns/academy-demo --strict
cargo run -p storyforge-tui -- validate-ruleset --ruleset rulesets/wands-wizards --strict
cargo run -p storyforge-tui -- doctor --pack campaigns/academy-demo
```

The transcript integration test plays the public three-arc route through the
actual binary. Layout snapshots cover compact, standard, and accessibility
settings. Run a manual terminal check after changing input, layout, or terminal
lifecycle behavior.

The terminal lifecycle integration test uses an isolated pseudo-terminal to
check normal and panic exits. It verifies raw mode is disabled, the alternate
screen is left before control returns, and panic diagnostics reach the local log.
Run it independently with the following command.

```powershell
cargo test -p storyforge-tui --test terminal_lifecycle --locked
```

## Local diagnostics

```powershell
cargo run -p storyforge-tui -- doctor
cargo run -p storyforge-tui -- doctor --pack campaigns/arc-demo --output diagnostic.txt
cargo run -p storyforge-tui -- doctor --save path/to/.storyforge-save.ron
```

The report includes platform, terminal, pack, validation, and save metadata.
It omits player names, narrative text, and filesystem paths. Review a report
before sharing it. The local log is stored under the user's Storyforge state
directory. Set `STORYFORGE_LOG` to choose a different file. Scene IDs, command
kinds, and rejection kinds can appear in the log. Panic backtraces can contain
local source paths, so review logs before sharing them.

## Measurements

The measurement example records 30 loads and validations and reports median
and 95th-percentile times. Use a release build and record the pack, machine,
toolchain, and profile alongside results.

```powershell
cargo run --release -p storyforge-content --example measure --locked -- campaigns/arc-demo
```

The guide's initial targets are 50 ms for input to frame, 16 ms per frame,
500 ms for public demo validation and release startup, 100 ms for saving, and
250 ms for loading. Idle input should block. Measure each path before treating
these targets as met.
