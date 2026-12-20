# 0003: Require evidence for new engine machinery

## Context

Guide 22 asks for growth after the first playable release. The existing engine
already supports authored scenes, quests, rules, and tactical encounters.

## Decision

Extend content and typed primitives first. Keep scripting, an ECS, audio,
localization, and New Game Plus as candidates until player or author evidence
defines a concrete need. Keep npm/npx packaging outside the current scope.

## Consequences

Record the missing experience, examples, smallest proposed change, measurements,
and save impact before approving a candidate. Any optional audio adapter must
leave terminal play complete without sound.

## Revisit when

Three concrete authoring examples expose the same limitation, or profiling and
representative content show a measurable bottleneck. Review a bounded prototype
and its migration costs before adopting a new architecture.
