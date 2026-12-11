# Storyforge TUI

Storyforge TUI is a Rust terminal RPG engine for story-driven campaigns with deterministic rules, validated content packs, visible dice rolls, tactical choices, saves, and replayable consequences.

Current phase: Phase 6 / Guide 13. The level-one character flow and core
magic, inventory, economy, and crafting screens are in place; source-backed
W&W spell and combat rules continue to be implemented. The active goal is
Phase 23 / Guide 23 at version 1.23.1. npm/npx packaging is out of scope until
OpenSpec reopens it. Current content versions are Academy 0.1.127, embedded
W&W 1.4-storyforge.139, standalone W&W 1.4-storyforge.133, and D&D 2014/2024
SRD 0.1.4. Save schema 11 remains current. Melofors records Blinded and
Deafened as separate typed conditions in both W&W packs; hearing-dependent
checks and extra targets from higher slots remain unsupported.
Ruleset-configured exhaustion now applies the 2014/W&W penalties or 2024
per-level penalties, level-six death, and profile-specific long-rest recovery;
2014/W&W recovery consumes tagged food and drink. Brackium Emendo adds
exhaustion while preserving healing and upcasting, and replay verifies the
effect. The persistent level defaults to zero for older schema-11 saves. An
isolated 80x24 TUI review confirmed Intus Sunt's failed initial and end-of-turn
saves, two temporary exhaustion levels, and condition persistence after
relaunch. The general exhaustion, Brackium, and rest flow still needs a live
80x24 review. Ritual casting and poison removal remain unsupported. Automated
verification currently passes all 894 workspace tests, formatting, locked
checks, strict Clippy, strict Academy, W&W, D&D 2014/2024 validation, and
Academy doctor. Current doctor fingerprints are ruleset
`58482c8330a983749f4772de7f60739f959bd4c1f8e4d947409c76269017ba76` and
campaign `b5bb9dc51cc5d35f4c2efc497045c6c3ee5e67cdd0d2919ae31f4390e9ec298a`.
Ferula
now adds its Medicine stabilization benefit during duels; its timed condition
is recorded as untracked for casts outside a duel because no campaign-time
condition clock exists yet. Duel combat also offers a replay-checked Disarm
contest for each authored opponent-held object at five feet or less; a win
drops the selected object at the opponent's feet. In an isolated 80x24 TUI
run, Strength (Athletics) 21 beat the opponent's 7, dropping the Practice Wand
and leaving the Field Guide held. Quit and relaunch restored Round 2, the
dropped wand, and the Disarm Field Guide action. Tie/loss and 10-foot manual
cases remain open; encounter grip and two-handed use are not represented. In
an isolated 80x24 duel copy with no authored held objects, the five-foot action
list offered Unarmed strike, Grapple, and Move away, but no Disarm action.
An isolated 80x24 weapon test bought and equipped a disposable Practice Sword.
Weapon strike stayed hidden at 30 feet, appeared at five feet, hit AC 12 for 6
slashing damage (1d6+2), and remained available after resuming at Round 5. The
source campaign and save were untouched.
Capto protects one selected opponent-held object from
nonmagical Disarm with Advantage for 100 duel rounds. In a separate isolated
80x24 pack, the caster selected Capto after Wand, protected Practice Wand at
five feet, and set expiry to round 101. Quit/relaunch restored Round 2 and the
active protection; the Disarm menu displayed Advantage and its event rolled
19 and 13 (kept 19) for the opponent against the player's 8. The source
campaign and save were untouched.
Depulso follows W&W PDF page 70: its typed duel effect contests the caster's
Strength check at +8 against the target creature's authored Strength
(Athletics) check, with Advantage when the target is Medium or smaller. A
strict win pushes a creature or drops a selected opponent-held object; ties and
losses preserve position and ownership. Core replay validates the contest and
snapshots; automated checks cover both creature and held-object targets. In an
isolated 80x24 carried-object check, the spellbook selected Field Guide from
two held objects. The caster rolled 11 + 8 with Advantage (9 discarded) = 19
against the holder's 2 - 20 = -18. Field Guide dropped at the opponent's feet
(the -1 casting modifier computed a 0-foot throw), Practice Wand remained held,
and the level-3 slot fell from 2/2 to 1/2. Quit and relaunch restored Round 3
and the saved object/slot state. A separate 5th-level creature upcast check
rolled 26 with Advantage against -15, pushed the Medium opponent 40 feet from
30 to 70, spent the level-5 slot, and restored at Round 2 / 70 feet / 0 of 1
slots after relaunch. The fixtures seeded test spell access, slots, and target
modifiers; production campaign and save were untouched. Worn gear and targets
outside the represented opponent remain unsupported.

Jinxes' Magical Adrenaline now spends a Hit Die and one proficiency-bonus use
as a duel bonus action; long rests restore half the Hit Dice pool and all
feature uses. Hit Dice are visible on the ruleset-configured character sheet. Flipendo also knocks the target prone on a failed Strength save.
Anapneo now stabilizes a downed living duel opponent within 30 feet; the
player's 0-HP defeat and full death-save rules remain outside the current duel.
Parseltongue is available through the House feat choice in both W&W packs. Its
typed Language proficiency appears by name in the generic configured
Languages field; its feature description remains in the configured Features
field.
Veela Charm is a House feat in both W&W packs. Academy creation asks the player
to choose one Charisma skill the character does not already know. In a duel,
the feat adds a once-per-long-rest action against a visible, attracted Humanoid
within 30 feet. The target makes a Wisdom save against 8 + proficiency bonus +
Charisma modifier, with Advantage if hostile. A failure skips the target's
hostile response until the player harms it; a long rest restores the use.
Social follow-up and a non-duel one-hour timer are not modeled. The Academy
sample has no eligible target, so the manual TUI check remains open.
Protego and Protego Maxima declare the `WhenHitByAttack` reaction trigger in
both W&W packs. The content validator requires a caster-only target and a
condition effect. The duel now pauses a qualifying hit when the character has
an available reaction spell, lets the player cast it or take the hit, and
rechecks the saved attack before damage. The combat prompt survives save and
resume; save schema 11 remains current.
An isolated 80×24 playtest selected Protego against a saved 20-vs-AC-16 hit;
the same roll missed after AC rose to 21, with no HP loss. Manual decline and
pending-prompt save/resume checks remain open.
Willpower now receives the typed Spell Deflection feature at class level 3 in
both W&W packs. Duel content can author a hostile spell by ruleset spell ID,
cast level, save DC, and direct/area target membership; the validated enemy
turn resolver and Spell Deflection reaction are implemented. Langlock now adds
a second source-backed reaction for interrupting hostile spell casts. The
Phase 6 tasklist records the remaining effect and duel-model boundaries.
Typed damage resistance, vulnerability, and immunity now apply to supported
spell, movement-trigger, weapon, unarmed, and typed opponent basic-attack
damage. Encounters can author typed resistance, vulnerability, and immunity;
active conditions can grant resistance or vulnerability; player features can
grant all three. One resistance and one vulnerability cancel after save
adjustments; immunity prevents matching damage. Replay recomputes the recorded
markers. Manual 80x24 checks for immunity and vulnerability remain open.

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
- [x] Add inventory and shops.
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
