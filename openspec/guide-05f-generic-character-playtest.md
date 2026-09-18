# Guide 05f: generic character playtest

This guide covers the ruleset-aware character paths added during Phase 5.2.
It assumes commands are run from the repository root.

## Validate Bundled Packs

Run standalone validation for all bundled profiles:

```text
cargo run -p storyforge-tui -- validate-ruleset --ruleset rulesets/dnd-5e-2014-srd --strict
cargo run -p storyforge-tui -- validate-ruleset --ruleset rulesets/dnd-5e-2024-srd --strict
cargo run -p storyforge-tui -- validate-ruleset --ruleset rulesets/wands-wizards --strict
```

Each command should report zero warnings and zero errors.

## Play The Campaign

1. Run `cargo run -p storyforge-tui -- play --pack campaigns/academy-demo`.
2. Complete the existing creation flow and confirm the character.
3. Press `c` to open the character view.
4. Confirm that the title and sections come from the active ruleset sheet.
5. Check that abilities, saving throws, skills, resources, spellcasting, and
   configured choices are rendered without a hard-coded Wands & Wizards sheet.
6. Close the sheet with `c`, resolve a story choice, and reopen it to confirm
   that gameplay and sheet navigation remain independent.
7. Quit and relaunch the same command to verify ruleset metadata and the
   generic aggregate survive save/resume.

## Character RON Import And Export

Use a serialized `CharacterAggregate` document as the input to the character
commands:

```text
cargo run -p storyforge-tui -- character validate --ruleset rulesets/wands-wizards --input character.ron --strict
cargo run -p storyforge-tui -- character import --ruleset rulesets/wands-wizards --input character.ron --output imported.ron
cargo run -p storyforge-tui -- character export --ruleset rulesets/wands-wizards --input imported.ron --output exported.ron
```

The validator should report all discoverable missing abilities, unknown options,
invalid resources, ruleset mismatches, and derivation failures in one run.
Import and export must refuse documents with errors and write canonical RON only
after validation succeeds.

## Expected Failure Checks

- Change `ruleset_id` in a character document and confirm validation reports a
  ruleset mismatch.
- Remove one configured ability and confirm validation reports the missing ID.
- Set a resource current value above its maximum and confirm validation rejects
  the document.
- Point two derived definitions at one another and confirm derivation reports a
  cycle instead of recursing indefinitely.
