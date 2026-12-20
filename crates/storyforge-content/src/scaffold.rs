//! Creates a standalone, playable starter campaign.

use std::{fs, path::Path};

use crate::ContentError;

const RULESET_FILES: &[(&str, &str)] = &[
    (
        "ruleset.ron",
        include_str!("../../../campaigns/arc-demo/ruleset/ruleset.ron"),
    ),
    (
        "catalog.ron",
        include_str!("../../../campaigns/arc-demo/ruleset/catalog.ron"),
    ),
    (
        "sheet.ron",
        include_str!("../../../campaigns/arc-demo/ruleset/sheet.ron"),
    ),
    (
        "ATTRIBUTION.md",
        include_str!("../../../campaigns/arc-demo/ruleset/ATTRIBUTION.md"),
    ),
];

/// Creates a new campaign in a directory that does not already exist.
///
/// # Errors
/// Returns an error for an invalid ID or when any destination cannot be created.
pub fn create_pack(id: &str, output: &Path) -> Result<(), ContentError> {
    if id.is_empty()
        || !id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        || id.starts_with('-')
        || id.ends_with('-')
    {
        return Err(ContentError::InvalidMod {
            path: output.to_owned(),
            reason:
                "campaign ID must contain lowercase ASCII letters, digits, and internal hyphens"
                    .into(),
        });
    }
    let create_error = |path: &Path, source| ContentError::Create {
        path: path.to_owned(),
        source,
    };
    fs::create_dir(output).map_err(|source| create_error(output, source))?;
    for directory in [
        "scenes",
        "ruleset",
        "content/characters",
        "content/encounters",
        "content/factions",
        "content/items",
        "content/locations",
        "content/quests",
        "content/scenes",
        "content/spells",
        "provenance",
        "tests/playthroughs",
    ] {
        let path = output.join(directory);
        fs::create_dir_all(&path).map_err(|source| create_error(&path, source))?;
    }
    let manifest = format!(
        "id = \"{id}\"\nname = \"{id}\"\nversion = \"0.1.0\"\nschema-version = 1\n\
         rules-profile = \"storyforge.arc-demo-srd\"\nruleset-path = \"ruleset\"\n\
         default-locale = \"en\"\nentry-scene = \"{id}.scene.start\"\nstarting-arc = \"{id}\"\n"
    );
    let scene = format!(
        "(id: \"{id}.scene.start\", title: \"The Starting Room\", \
         body: [\"A lamp lights an empty room. Your story begins here.\"], choices: [], terminal: true)\n"
    );
    let world = format!(
        "(starting_location: Some(\"{id}.location.start\"), locations: [\
         (id: \"{id}.location.start\", title: \"Starting Room\", description: \"A quiet room.\", can_rest: true)\
         ], routes: [], schedules: [])\n"
    );
    let files = [
        ("campaign.toml", manifest.as_str()),
        ("scenes/start.ron", scene.as_str()),
        ("world.ron", world.as_str()),
        (
            "creation.ron",
            "(backgrounds: [], traits: [], casting_styles: [], study_interests: [], affiliations: [], equipment_packages: [], companions: [], wands: [])\n",
        ),
        (
            "README.md",
            "# Campaign starter\n\nEdit `scenes/start.ron` and `world.ron` to begin. Validate the pack, then play it with an explicit path. Record source permissions in `provenance/SOURCES.md`.\n",
        ),
        (
            "provenance/SOURCES.md",
            "# Content provenance\n\n| Content ID | Source | Permission or license | Adaptation note |\n| --- | --- | --- | --- |\n\nThe starter story is original. See `ruleset/ATTRIBUTION.md` for the bundled rules.\n",
        ),
        (
            "tests/playthroughs/README.md",
            "# Playthroughs\n\nRecord repeatable terminal routes here.\n",
        ),
    ];
    for (name, text) in files {
        let path = output.join(name);
        fs::write(&path, text).map_err(|source| create_error(&path, source))?;
    }
    for (name, text) in RULESET_FILES {
        let path = output.join("ruleset").join(name);
        fs::write(&path, text).map_err(|source| create_error(&path, source))?;
    }
    Ok(())
}
