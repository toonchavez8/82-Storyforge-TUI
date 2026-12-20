# 0002: Use typed content and versioned saves

## Context

Campaigns can select their own ruleset and may contain private material. Saves
must retain character choices and enough history to verify changes.

## Decision

Load versioned RON and TOML packs through the content crate. Use typed effects,
stable IDs, and fingerprints. Record compatibility decisions for persistent
fields and content changes. Keep private source material in user-owned packs.

## Consequences

Strict validation catches broken references before play. Save migrations need
tests for the accepted predecessor and rejection of incompatible content.
The bundled examples use redistributable baseline material.

## Revisit when

An observed author workflow needs a format or migration capability that the
current schema cannot express. Test compatibility with existing packs first.
