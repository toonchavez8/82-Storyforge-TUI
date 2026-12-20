# Private campaigns and local mods

Keep private campaigns in a separate directory or repository outside the
Storyforge workspace. Select a pack with an explicit path. Storyforge does not
search home directories or read source notes, PDFs, spreadsheets, or vaults.

```powershell
cargo run -p storyforge-tui -- new-pack my-campaign --output ..\my-campaign
cargo run -p storyforge-tui -- validate --pack ..\my-campaign --strict
cargo run -p storyforge-tui -- play --pack ..\my-campaign
```

The destination must be new. Edit `scenes/start.ron` and `world.ron` for
runtime content. The `content` folders are available for organizing author
work. The loader currently reads scenes from `scenes` and other catalogs from
their documented runtime files. The included ruleset has SRD attribution in
`ruleset/ATTRIBUTION.md`.

For each adapted record, add its ID, source, permission or license, and
adaptation decision to `provenance/SOURCES.md`. Keep source notes with the
private campaign. Validate after each small change and play the affected route
before recording it as reviewed.

## Mods

A mod directory contains `mod.toml` and optional `items.ron` and
`scenes.ron` files. Both RON files contain lists of typed definitions.

```toml
schema-version = 1
id = "trail-balance"
version = "1.0.0"
dependencies = []

[[overrides]]
target = "core.item.rations"
reason = "Adjust the trail supplies for this campaign"
```

New records use the mod ID as their namespace. An override replaces a complete
record of the same kind and requires a reason. A mod overriding another mod's
record must declare that mod as a dependency. Missing dependencies, cycles,
duplicate IDs, unused overrides, and incompatible item kinds fail validation.

```powershell
cargo run -p storyforge-tui -- mods add ..\trail-balance --pack ..\my-campaign
cargo run -p storyforge-tui -- mods list --pack ..\my-campaign
cargo run -p storyforge-tui -- validate --pack ..\my-campaign --with-mods --strict
cargo run -p storyforge-tui -- play --pack ..\my-campaign --with-mods
cargo run -p storyforge-tui -- mods remove trail-balance --pack ..\my-campaign
```

Selections and paths are stored in the ignored `.storyforge.local.toml` inside
the campaign. Saves record IDs, versions, schemas, and fingerprints. If a
required mod is missing or changed, restore the matching selection and files.
The recovery screen leaves the save unchanged.

## Public staging

Build the release binary and choose a new staging directory. The script copies
only the listed public Three Watches files and the license notices, then runs
the audit.

```powershell
cargo build --release -p storyforge-tui --locked
.\scripts\stage-public.ps1 -Output dist\public-staging
cargo run -p release-audit --locked -- --root dist\public-staging
```

Review the staged file list and notices before distribution. The audit rejects
common private paths, source documents, symbolic links, and the reserved
private pack marker. Review is still needed for content with unfamiliar names.
