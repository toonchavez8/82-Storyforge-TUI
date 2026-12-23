# Storyforge Agent Instructions

## Project State

- This is a Rust workspace with three crates:
  - `storyforge-core`: deterministic rules, commands, events, state, and
    serializable gameplay models.
  - `storyforge-content`: RON/TOML loading, ruleset/campaign validation,
    fingerprints, and content diagnostics.
  - `storyforge-tui`: Ratatui application state, rendering, input, saves, and
    CLI commands.
- OpenSpec is the implementation authority. Update the relevant OpenSpec
  tasklist and guide when a milestone changes.
- npm/npx packaging is explicitly out of scope unless the user adds it back to
  OpenSpec.

## Required Skills

- Load `rust-best-practices` before writing, reviewing, or refactoring Rust.
- Load `ratatui-tui` before changing terminal layouts, widgets, keyboard
  navigation, TUI state, rendering, terminal events, or Ratatui integration.
- Load `human-writing` when editing substantial user-facing prose, guides, or
  README content.
- Use `find-skills` only when the user asks to discover or install a skill.
- Do not use frontend/web design skills for the Ratatui interface unless the
  task explicitly asks for a visual design exercise.

## Architecture Rules

- Keep gameplay rules in `storyforge-core`; do not calculate rules in the TUI.
- Keep filesystem parsing and validation in `storyforge-content`; core must not
  depend on filesystem behavior.
- Keep campaign-specific writing and option data in content packs.
- Ruleset packs are versioned, namespaced, deterministic, and loaded through
  the campaign's `rules-profile` and optional `ruleset-path`.
- Prefer typed declarative rules and effects over executable pack scripts.
- Preserve the distinction between source choices, derived character values,
  and UI-only presentation state.
- Any new persistent field requires a save compatibility/migration decision.
- Successful commands must emit serializable events; rejected commands must not
  mutate gameplay state or consume resources.
- New public Rust APIs require useful documentation. Comments should explain
  non-obvious design reasons, not restate code.
- Keep production files focused on a cohesive responsibility. Split large files
  into named modules when their responsibilities can be separated clearly.
  Apply this rule throughout the codebase as files change. Test files may remain
  large when grouping them improves readability.
- Add useful module documentation and comments for ownership, invariants,
  compatibility decisions, and subtle control flow. Keep comments accurate as
  code changes and avoid narrating obvious statements.

## Ruleset and Character Work

- Support versioned 2014 and 2024 5e profiles without hard-coding either
  profile into the TUI.
- Support user-owned/imported packs while bundling only redistributable
  SRD-compatible baseline content.
- Wands & Wizards maps House to race/species, Blood to a separate heritage
  choice, Casting Style to class, School of Magic to subclass, and keeps Wand
  and Background as separate selections.
- Use `History of Magic` as the W&W canonical display skill. Dont Keep source terms such as `Magical Theory`any more.
- Keep W&W saving throws separate from its eighteen named skills. Herbology is
  Intelligence-based and Potion-making is Wisdom-based.
- Ruleset-configured character sheets must should be visible in the Caracter Tab via 'c' do not add a new hard-coded sheet layout for each pack.
- All spells/attacks/ availble to be prepared or selected for the user to add can be added turing a long rest, when that section has been created if avasbile per their class, features or system. This new tab should be in a new menu to be later decided. 
- Atomic features use the typed declarative effect DSL. Do not add arbitrary
  scripting without an explicit OpenSpec decision.

## Change Workflow

1. Read the relevant OpenSpec, current code, tests, and content files first.
2. For work spanning three or more distinct actions, maintain a task list.
3. Before editing, state the implementation boundary and important tradeoffs.
4. Make the smallest coherent change that preserves crate boundaries.
5. Add focused tests for new invariants and content validation failures.
6. Run formatting, locked checks, strict Clippy, workspace tests, and relevant
   CLI validation before reporting completion.
7. If the task affects saves, run migration and resume tests explicitly.
8. Provide manual TUI playtest steps for user-visible changes.

## Git Rules

- The user authorizes continuous commits for this project. Commit each coherent
  OpenSpec change as it is completed, patched, fixed, or removed. Use
  Conventional Commit subjects and descriptive bodies naming the OpenSpec,
  the problem addressed, and the verification performed or still pending.
- Group shared files with the OpenSpecs they implement and avoid duplicate
  commits. Check history for work already committed. Include deletions only when
  they belong to the change. Inspect the staged diff before each commit.
- Stage only attributable project changes. Preserve unrelated user work and
  private content. Do not amend, push, or create a PR without an explicit request.
- Before any requested commit, inspect `git status`, `git diff`, and
  `git log --oneline -10`; stage only intended files.
- Never use destructive commands such as `git reset --hard` or
  `git checkout --` without explicit approval.
- Never revert or modify unrelated user changes.

## Verification Commands

```bash
cargo fmt --all
cargo check --workspace --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --all-features --locked
cargo run -p storyforge-tui -- validate --pack campaigns/academy-demo --strict
cargo run -p storyforge-tui -- validate-ruleset --ruleset rulesets/wands-wizards --strict
cargo run -p storyforge-tui -- doctor --pack campaigns/academy-demo
```
