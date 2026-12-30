# Phase 08 tasklist: NPCs, factions, and companions

- [x] Add relationship axes and memories.
  - Implemented the six axes, per-actor attitude profiles, authored scene
    interactions, clamping, timed repetition, and individual discussions.
  - The public Lantern Keeper fixture exercises one NPC before adding a
    second. Older saves start with an empty relationship history.
- [x] Add faction reputation and ranks.
  - Implemented the reputation ledger, full-range rank validation, subgroup
    leadership, public goals, allies, rivals, and faction quest conditions.
  - The Lantern Council fixture provides two factions and a leadership gate.
- [x] Add party capacity and companion reserve state.
  - Implemented a two-companion limit and reserve records that retain inventory,
    equipment, spellcasting, loyalty, and stress.
- [x] Add direct, suggested, and autonomous control for supported companion
  duel actions. Broader multi-actor actions are tracked in Phase 09 and Guide 28.
  - The companion screen supports legal strike and aid actions in the existing
    duel. Suggested actions show their reason. Autonomous actions resolve at
    round boundaries. Companions can move independently and spend authored aid
    slots. Protect Player can conserve the last slot. Broader multi-actor
    actions remain part of Phase 9.
- [x] Add companion quests and departure behavior.
  - Authored approval actions record memories and adjust loyalty and stress.
    Explicit boundary memories and thresholds govern warnings and departure.
  - The fixture starts a personal quest on recruitment and completes it through
    an approval memory. Hub, safe-rest, major-scene, and personal-quest offers
    open an authored conversation without revealing its subject.
- [x] Add relationship and faction screens.
  - `O`, `F`, `U`, and `V` expose relationships, factions, companions, and
    investigations. Test the [Lantern Council](../../campaigns/social-demo/README.md)
    route and save/resume behavior.
- [x] Complete the Guide 15 dialogue conditions and companion conversation
  opportunities.
  - Memory presence, counts, discussion, emotion, and derived attitude gate
    authored choices. Secret sources preserve authored knowledge and confidence;
    investigations retain separate accounts and validate their references.
  - Conversation offers cover hub entry, safe short rest, major-scene entry,
    personal-quest updates, and previews before an arc transition. Safe-rest
    offers expire with time; cancelled arc previews invalidate their offer, and
    a started conversation can satisfy the transition condition.
  - The Lantern Council route covers the four social windows, and the Three
    Watches route covers the before-transition offer. Focused tests and content
    validation cover offer replay, stale offers, conditions, and references;
    see the dated Guide 15 entries in `review-ledger.md`.

## Companion objective actions — 2026-12-21

- [x] Let direct, suggested, and autonomous companions move to required
  interactions and use reachable interactions. Pursue Objective prioritizes
  required steps in their authored order.
- [x] Preserve retrieval awards for the player or a temporary helper. Verify
  companion replay, rejected actions, and resume in the Observatory route.

## Companion inventory retrieval - 2026-12-21

- [x] Award a retrieved stack to the interacting companion. Check authored
  inventory capacity and stack limits before movement or interaction.
- [x] Preserve the companion award through event replay and save resume.
  Companion capacity uses authored slots until companion ability scores exist.

## Companion spell-slot conservation - 2026-12-21

- [x] Add the Guide 15 Conserve Spell Slots tactic for companions with a
  slot-based aid and a strike. Prefer a legal strike or approach above half
  player hit points and aid at or below half. Validate capabilities and test
  replay, save resume, and the absence of available slots.
- [x] Verify the suggested action and slot count in the isolated Lantern
  Council terminal drill.
