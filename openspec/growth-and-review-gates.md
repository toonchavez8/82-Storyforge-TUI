# Growth and documentation gates

## Guide 22 decisions

The current growth work uses the existing command handler and authored packs.
The [architecture decisions](../docs/decisions/0003-growth-boundaries.md) record
the evidence required before introducing scripting or an ECS. Audio,
localization, New Game Plus, and later roadmap candidates remain gated. Guide 21
packaging remains outside scope.

The living-world fixtures address concrete gaps in schedules, stock, regional
access, and companion work. The observatory exercises a nonlethal tactical
objective under time pressure. Each fixture includes a manual route and strict
validation instructions.

## Guide 23 review procedure

1. Inventory the changed guide, its OpenSpec tasklist, source files, and tests.
2. Check that each implementation step names its file, inputs, failures, events,
   and wiring. Mark design-only work explicitly.
3. Check continuity with earlier commands, saves, content, and crate boundaries.
4. Follow the terminal instructions in an isolated campaign copy. Record the
   actual result and any remaining manual checks in the review ledger.
5. Run the [workspace gate](../docs/verification.md), fix failures, and update
   the relevant tasklist and ledger with the evidence.

Review one guide at a time. Preserve open items until their source, tests, and
playable route support completion. The [review ledger](review-ledger.md) records
the current evidence.
