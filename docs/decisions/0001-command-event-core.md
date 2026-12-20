# 0001: Keep rules in the command and event core

## Context

Terminal play, transcript play, and simulations need the same rules and replay
behavior. Rules also need to work without filesystem access.

## Decision

Keep deterministic command validation, rule resolution, and event application in
`storyforge-core`. Let `storyforge-content` load and validate authored data.
Let `storyforge-tui` present choices and submit commands. Simulations use the
same handler as terminal play.

## Consequences

Rejected commands preserve gameplay state and random values. New behavior needs
focused replay tests and a terminal path when it affects play. Content changes
can require a fingerprint migration.

## Revisit when

Measured workloads or repeated content-authoring failures show a specific limit
of the command model. Compare a small prototype against the current handler.
