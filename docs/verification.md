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

Use release builds and record the pack, machine, toolchain, and profile alongside
results. The content example records 30 loads and validations. The opt-in
application test measures initialization, complete Ratatui frames, keyboard
handling through rendering, and save and load operations. The pseudo-terminal
test launches the real executable and measures startup and input at both
80×24 and 160×48. It also checks that the terminal stays quiet while idle.

```powershell
cargo run --release -p storyforge-content --example measure --locked -- campaigns/academy-demo
cargo test --release -p storyforge-tui --bin storyforge-tui measure_performance_budgets --locked -- --ignored --nocapture --test-threads=1
cargo test --release -p storyforge-tui --test terminal_performance --locked -- measure_interactive_terminal_budgets --ignored --nocapture --test-threads=1
```

The guide's initial targets are 50 ms for input to frame, 16 ms per frame,
500 ms for public demo validation and release startup, 100 ms for saving, and
250 ms for loading. Idle input blocks when no animation is scheduled. The
opt-in tests compare the 95th percentile against the applicable budgets.
The terminal probe timestamps the last output chunk before 20 ms of quiet.
The quiet interval is excluded from the reported time. Its input samples use
creation-screen navigation with reduced motion. The in-process frame test
also exercises the character sheet, with rendering through Ratatui's test
backend. Results depend on hardware, filesystem, terminal host, and load.
