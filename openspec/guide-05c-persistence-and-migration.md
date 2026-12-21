# Guide 05c: persistence and scene migration

Status: accepted for save schema 1 and content schema 1.

## Save aggregate boundary

Storyforge currently has one campaign-local `autosave` slot. The envelope
contains the save schema, campaign ID, slot kind, campaign fingerprint, and the
payload.

| Category | Schema 1 fields |
| --- | --- |
| Authoritative | Character-creation state, `GameState`, player character, scene/history, flags, combat state, RNG seed and raw-draw cursor. |
| Player-facing history | Creation log and retained dice-roll log. |
| Derived on load | Campaign catalogs, visible choices, theme, layout, focus, scroll offsets, open sidebars, and animation state. |
| Reserved for later phases | World clock, travel, quests, social state, authoritative inventory, economy, and crafting. |

The content fingerprint hashes normalized relative source paths and normalized
UTF-8 source text in sorted order. CRLF and LF checkouts therefore produce the
same fingerprint. A missing fingerprint is migrated once; a non-empty mismatch
is rejected and recovery may use the backup. Unknown save schemas, campaign IDs,
and slot variants are rejected.

The RNG cursor counts raw `next_u32` draws, not roll events. This matters for
multi-die and advantage rolls and is covered by resume tests.

## Save replacement and recovery

1. Serialize the complete payload to a temporary file.
2. Flush and synchronize the temporary file.
3. Preserve the prior primary as a backup.
4. Replace the primary with the temporary file.
5. On load failure, try the backup and archive unreadable files.

The backup makes interrupted replacement recoverable on platforms that cannot
atomically overwrite an existing file with `rename`.

An incompatible primary or backup remains in place. Resume opens the recovery
screen when writing a new autosave could replace either file. If a matching
backup exists, preserve the primary before restoring that backup. Restoring the
matching campaign, ruleset, and Storyforge version permits a later resume.

## Scene migration for Guides 06-09

Content schema 1 replaces target-only assumptions with typed optional fields.

| Earlier choice shape | Typed schema 1 representation |
| --- | --- |
| Always-visible target | `target: Some(id)` with default visibility fields. |
| Hidden branch | `hidden: true` plus `condition`. |
| Visible locked branch | `disabled: true` plus optional `condition`. |
| Immediate state mutation | One or more typed `effects`. |
| Skill gate | `check` with ability, DC, mode, and success/failure targets. |
| Duel entry | `combat` with encounter statistics and three outcome routes. |

Migration rules:

1. Existing `target` remains valid and requires no wrapper object.
2. Omitted `hidden`, `disabled`, `effects`, `check`, and `combat` fields use
   backward-compatible defaults.
3. Every referenced scene and combat outcome route must exist.
4. Guide 06 content owns locations and markets; Guide 07 owns creation; Guide
   08 owns saves; Guide 09 owns scene outcomes and checks.
5. Content changes alter the fingerprint, so incompatible saves fail clearly
   instead of resuming against different authored rules.
