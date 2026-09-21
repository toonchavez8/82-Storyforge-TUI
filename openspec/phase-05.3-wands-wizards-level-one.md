# Phase 5.3: Wands & Wizards level-one creation

Status: implementation slice complete; full ruleset adapter remains active.

## Intent

Use the Wands & Wizards source PDF as the design reference for the Academy's
level-one character-creation flow. The runtime must keep the ruleset pack in
charge of vocabulary, ordering, option data, and mechanical effects. The TUI
may present the flow, but it must not encode House, Blood, Casting Style,
School, skill, or spell rules in Rust.

Source reference:

```text
Wands & Wizards - Harry Potter 5e.pdf
```

The PDF is a design and content reference only. It is not a runtime
dependency.

## Accepted decisions

- House maps to the shared `Species`/ancestry slot used by the generic model.
- Blood is a separate `Heritage` selection and is never folded into House.
- Casting Style maps to the generic `Class` slot.
- School of Magic maps to the generic `Subclass` slot.
- Wand, Background, Starting Equipment, Familiar, Feat, Skills, and Starting
  Magic are separate categories.
- `History of Magic` is the canonical skill label. `Magical Theory` remains an
  import alias only.
- Herbology uses Intelligence. Potion-making uses Wisdom.
- Saving throws and named skills use separate proficiency domains.
- Class-valid skill choices are represented as option prerequisites, not TUI
  conditionals.
- Starter magic is represented by typed spell options and declarative
  `LearnSpell` effects. Later spell preparation and replacement belongs to the
  long-rest spell menu.
- Source descriptions that need tables or callouts use typed detail blocks,
  not delimiter parsing in the renderer.
- Completed characters retain the generic aggregate as authoritative source
  state. The legacy `PlayerCharacter` remains a compatibility projection while
  gameplay migration finishes.

## Academy creation order

The campaign-owned ruleset currently declares this order:

1. House
2. Casting Style
3. School of Magic
4. Background
5. Wand
6. Starting Equipment
7. Familiar
8. Blood
9. House Feat
10. Wizarding Skills
11. Starting Magic
12. Identity
13. Ability Scores
14. Review

The order is data. Adding or removing a step must not require a Rust enum
variant or a new TUI branch.

## Runtime model

`RulesetCatalog.creation_steps` stores ordered steps. Each step is one of:

- `Category(category-id)` for a ruleset category.
- `Identity` for name and pronouns.
- `AbilityScores` for the existing deterministic roll/point-buy editor.
- `Review` for final validation and confirmation.

`CharacterDraft.selections` stores selected option IDs by category. The
configured reducer validates category ownership, count limits, option
prerequisites, and no-op removals before emitting serializable events.

`CharacterOptionDefinition.details` stores prose, callouts, and rectangular
tables. The TUI renders these blocks in the existing creation details drawer.

## Current implementation boundary

Implemented:

- Ordered configured creation steps.
- Campaign-owned Academy ruleset content.
- Category selection and multi-select support.
- Option prerequisite filtering and reducer validation.
- Generic aggregate construction from configured selections.
- Level-one starter magic and spell-slot effects.
- Typed option details and strict table validation.
- HP rendering through Ratatui `LineGauge` with thick symbols and themed
  filled/unfilled styles.

Still open:

- Complete progression features and level tables.
- Full spell text and all spell references from the source.
- Equipment as typed inventory definitions rather than descriptive values.
- Explicit blood effects once the source rules are finalized.
- Long-rest spell preparation, replacement, and attack selection UI.
- End-to-end fixtures that create one character for every House and Casting
  Style, then save and resume it.

## Verification requirements

Every change to this slice must pass:

```text
cargo fmt --all
cargo check --workspace --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --all-features --locked
cargo run -p storyforge-tui -- validate --pack campaigns/academy-demo --strict
cargo run -p storyforge-tui -- validate-ruleset --ruleset campaigns/academy-demo/ruleset --strict
cargo run -p storyforge-tui -- doctor --pack campaigns/academy-demo
```

Manual TUI checks:

- Start a new Academy campaign and confirm the declared step order.
- Verify a skill option from another Casting Style is hidden and rejected if
  submitted directly.
- Open `i` on House, Casting Style, and Wand options and verify the detail
  blocks remain readable.
- Confirm a selected House changes the palette without changing the ruleset
  data.
- Complete creation, open the character sheet with `c`, and verify HP, saves,
  skills, spells, and wand details.
- Quit and resume the campaign to verify the creation state and fingerprints.
