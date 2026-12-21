# Phase 10 tasklist: three-arc campaign foundation

- [x] Add arc progress and world phases.
- [x] Add pressure meters and decisions.
- [x] Add transition previews and protected saves.
- [x] Add location-pack compatibility.
- [x] Add ending evaluation and epilogues.
- [x] Add three-arc fixture save and resume coverage.

The [three-watch fixture](../../campaigns/arc-demo/README.md) uses shortened
level ranges. Its integration test covers three endings, faction continuity,
locked locations, and changed or missing pack fingerprints. The terminal run
reached the council ending at level 3. The existing save migrations cover the
new optional campaign state through its default representation. The fixture
does not contain the full private campaign or its long level ranges.

Transition previews can offer a companion conversation before an arc changes.
The isolated [playtest](../../campaigns/arc-demo/README.md#companion-conversation-playtest)
checks the conversation gate, cancellation, and resume.
