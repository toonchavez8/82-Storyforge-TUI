# Storyforge TUI

Storyforge TUI is a Rust terminal RPG engine for story-driven campaigns with deterministic rules, validated content packs, visible dice rolls, tactical choices, saves, and replayable consequences.

Current milestone: Phase 5.2 ruleset foundation. Character creation, typed
scenes, deterministic combat, world travel, recoverable saves, and versioned
ruleset-pack validation are available. Phases 0 through 5 are complete.

## Run locally

```bash
cargo run -p storyforge-tui -- play --pack campaigns/academy-demo
```

Running without a subcommand remains an alias for the bundled demo campaign.

## Dev loop

Rust TUIs do not have browser-style hot module replacement. The closest loop is
watch, rebuild, and rerun.

Install the watcher once:

```bash
cargo install cargo-watch
```

Then run one of these from the workspace root.

On Windows:

```powershell
.\scripts\dev.ps1
.\scripts\dev.ps1 check
.\scripts\dev.ps1 clippy
.\scripts\dev.ps1 test
```

On macOS/Linux/Git Bash/WSL:

```bash
./scripts/dev.sh
./scripts/dev.sh check
./scripts/dev.sh clippy
./scripts/dev.sh test
```

The default `run` mode restarts `storyforge-tui` after file changes. Because the
TUI process owns the terminal while it is running, some edits may not rerun until
you quit the app with `q` or `Esc`.

## Workspace layout

```text
storyforge-tui/
├── campaigns/
│   └── academy-demo/
├── crates/
│   ├── storyforge-core/
│   ├── storyforge-content/
│   └── storyforge-tui/
├── rulesets/
│   ├── dnd-5e-2014-srd/
│   ├── dnd-5e-2024-srd/
│   └── wands-wizards/
├── Cargo.toml
├── README.md
└── rust-toolchain.toml
```

## Crate boundaries

- `storyforge-core`: deterministic game rules and state transitions. It must not depend on terminal rendering or filesystem behavior.
- `storyforge-content`: campaign loading and validation. It depends on `storyforge-core`.
- `storyforge-tui`: executable boundary for terminal UI, command-line behavior, saves, logs, and user-facing errors.

## Content policy

- `campaigns/academy-demo` is the public original demo campaign.
- Bundled rulesets contain schemas, original adapter data, and
  redistributable SRD-compatible baselines, not complete commercial books.
- Private or licensed reference material must stay out of this repository.
- A private campaign pack such as `wizarding-world-private` should live as a sibling private Git repository, not inside this public workspace.
- Local private paths can be stored in ignored config such as `.storyforge.local.toml`.

## Simplified roadmap

Use these task lists as the live project checklist.

### M0: boot workspace

- [x] Create Rust workspace with three crates.
- [x] Add pinned Rust toolchain.
- [x] Add workspace lints.
- [x] Add generated/private file ignores.
- [x] Print engine and content schema diagnostic.
- [x] Commit the initial workspace.

### M1: terminal shell and character creation

- [x] Add terminal lifecycle setup and cleanup.
- [x] Add responsive dashboard shell.
- [x] Add input handling and app state loop.
- [x] Add player character data model.
- [x] Add character creation flow.
- [x] Validate character choices before confirmation.

### M2: first playable MVP

- [x] Load `academy-demo` content from disk.
- [x] Validate pack manifest and stable content IDs.
- [x] Add one branching scene.
- [x] Add visible d20 skill checks.
- [x] Add one short tactical duel.
- [x] Add one consequence or reward.
- [x] Add save, quit, relaunch, and continue.

### M3: explorable alpha

- [x] Add location graph and travel.
- [ ] Add inventory and shops.
- [x] Add world clock, schedule hooks, and rest.
- [ ] Add school classes and full schedule simulation.
- [ ] Add quests and objective tracking.
- [ ] Add NPC schedules.
- [ ] Add cantrips, spell slots, flexible casting, and metamagic.
- [x] Add content validation command.

### M4: campaign beta

- [ ] Add factions and reputation.
- [ ] Add companions and relationship memory.
- [ ] Add world phases and regional consequences.
- [ ] Add deeper enemy AI.
- [ ] Add arc gates.
- [ ] Add ending evaluation from accumulated state.

### M5: public release

- [x] Add `storyforge validate --pack <path>`.
- [x] Add `storyforge doctor --pack <path>`.
- [ ] Add release archives.
- npm/npx packaging is not planned and requires an explicit OpenSpec decision.
- [ ] Add checksum validation for bundled native binaries.
- [ ] Verify private content is absent from release artifacts.

### Later version candidates

- [ ] Living school schedules, restocking, and rumors.
- [ ] Relationship gifts, companion downtime, and loyalty missions.
- [ ] Faction-controlled regions and regional consequences.
- [ ] Reactions, terrain, nonlethal objectives, and expanded combat reports.
- [ ] Investigation, correspondence, crafting, spatial travel, and continuity systems.

## Three-arc campaign support

The engine should support a full three-arc campaign without hard-coding one plot.

- Arc I, Reconstruction, levels 1-10: school life, local mysteries, relationships, factions, and first irreversible decisions.
- Arc II, Fracture, levels 11-16: travel, unstable portals, institutional conflict, alliances, betrayals, and continuity from Arc I.
- Arc III, Convergence, levels 17-20: endgame locations, multi-stage plans, boss encounters, artifacts, alliances, and accumulated-state endings.

The detailed plot belongs in campaign data. The engine should model arcs, conditions, effects, world variables, and ending rules.

## Verification

Run these before milestone commits:

```bash
cargo fmt --all
cargo check --workspace --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --all-features --locked
cargo run -p storyforge-tui -- validate --pack campaigns/academy-demo --strict
cargo run -p storyforge-tui -- validate-ruleset --ruleset rulesets/wands-wizards --strict
cargo run -p storyforge-tui -- doctor --pack campaigns/academy-demo
cargo run -p storyforge-tui -- headless --pack campaigns/academy-demo --route victory
git status --short
```

## Manual World Playtest

Run `cargo run -p storyforge-tui -- play --pack campaigns/academy-demo`, finish
character creation, then press `m` to open the map. Select a route with
`Up/Down` and press `Enter`. Press `n` once to advance one travel hour, quit
with `q`, relaunch the same command, and press `m` again to verify the active
journey resumes. Press `n` until arrival, then press `r` to verify rest advances
the clock and restores HP at a rest-enabled location.

## License

This workspace currently declares `Apache-2.0` in `Cargo.toml`.
