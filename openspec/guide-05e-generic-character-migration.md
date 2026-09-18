# Guide 05e: generic character migration

## Boundary

Milestone 5.2.2 adds a ruleset-aware source aggregate without replacing the
legacy `PlayerCharacter` projection used by the current creation and combat UI.
The two representations coexist until the configured creation flow and dynamic
sheet are ready.

`CharacterAggregate` owns source data:

- ruleset ID and ruleset fingerprint;
- identity, experience, and ability values;
- selections grouped by category;
- one or more class-level entries;
- proficiencies by domain;
- granted feature IDs;
- current and maximum resources;
- typed extension values;
- provenance for later explainable derivation.

The old `PlayerCharacter` remains in `GameState` for compatibility with the
existing UI and combat reducers. New code should use the aggregate when it
needs ruleset-aware source data.

## Multiclass contract

`CharacterAggregate::add_class_level` checks the selected ruleset capability,
the total-level cap, and class prerequisites. Adding another level to an
existing class does not re-run multiclass prerequisites. Adding a new class
requires `multiclass: true` and every configured multiclass predicate.

Wands & Wizards sets `multiclass: false`; generic 2014 and 2024 profiles set it
to `true`.

## Save migration

Save schema 2 records:

- campaign ID;
- combined campaign fingerprint;
- ruleset ID;
- ruleset version;
- ruleset fingerprint;
- the existing creation and gameplay payload.

Schema 1 envelopes are accepted once, enriched with the active ruleset
metadata, and rewritten. The old unversioned save fixture still migrates into
the same envelope. When a legacy game contains a `PlayerCharacter` but no
aggregate, the loader creates a `MigratedLegacy` aggregate and preserves old
choices under `legacy.*` categories. It does not guess new W&W mechanics from
old fields.

## Next boundary

Milestone 5.2.3 can compile atomic effects and derive values from this source
aggregate. Milestone 5.2.4 can then replace fixed creation stages and render
the ruleset-provided sheet without changing the save contract again.
