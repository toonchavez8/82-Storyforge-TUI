use std::{
    fs,
    path::{Path, PathBuf},
};

use sha2::{Digest, Sha256};

use crate::{
    CampaignManifest, ContentError, CreationCatalog, CreationMarketDefinition, LoadedRuleset,
    SceneDefinition, WorldDefinition, load_ruleset,
};

const HEX: &[u8; 16] = b"0123456789abcdef";

/// Represents a campaign after it has been loaded into memory.
///
/// Keeping the manifest and all parsed scenes together makes it easy
/// for the game engine to navigate the story without repeatedly
/// reading files from disk.
#[derive(Debug)]
pub struct LoadedCampaign {
    /// Root folder where the campaign was loaded from.
    pub root: PathBuf,

    /// Campaign metadata parsed from `campaign.toml`.
    pub manifest: CampaignManifest,

    /// Every scene discovered inside the campaign's `scenes` directory.
    pub scenes: Vec<SceneDefinition>,

    /// Data-driven choices used by the character-creation prologue.
    pub creation: CreationCatalog,

    /// Markets and shops used by the character-creation prologue.
    pub markets: Vec<CreationMarketDefinition>,

    /// World map and travel content.
    pub world: WorldDefinition,

    /// Versioned character and rules configuration selected by the campaign.
    pub ruleset: LoadedRuleset,

    /// SHA-256 fingerprint of every source file loaded for this campaign.
    pub fingerprint: String,
}

impl LoadedCampaign {
    /// Returns a scene matching the given content ID.
    ///
    /// This is the main lookup method used by the runtime whenever
    /// it needs to move the player to another scene.
    #[must_use]
    pub fn scene(&self, id: &storyforge_core::ContentId) -> Option<&SceneDefinition> {
        self.scenes.iter().find(|s| &s.id == id)
    }
}

/// Loads an entire campaign from disk.
///
/// The process is intentionally straightforward:
/// 1. Read the campaign manifest.
/// 2. Discover every `.ron` scene file.
/// 3. Sort the files to guarantee deterministic loading.
/// 4. Parse each scene into memory.
/// 5. Parse optional location files as creation markets.
///
/// Sorting the file list avoids subtle differences between
/// operating systems where directory iteration order is not guaranteed.
///
/// # Errors
///
/// Returns [`ContentError`] if any required file cannot be read
/// or if the manifest/scene data contains invalid syntax.
pub fn load_campaign(root: &Path) -> Result<LoadedCampaign, ContentError> {
    // Every campaign starts with its manifest.
    let manifest_path = root.join("campaign.toml");

    let manifest_text =
        fs::read_to_string(&manifest_path).map_err(|source| ContentError::Read {
            path: manifest_path.clone(),
            source,
        })?;

    // Parse the TOML manifest into a strongly typed structure.
    let manifest: CampaignManifest =
        toml::from_str(&manifest_text).map_err(|source| ContentError::Manifest {
            path: manifest_path.clone(),
            source,
        })?;

    let scene_dir = root.join("scenes");

    // Discover every scene file inside the campaign.
    // Nested folders are supported so campaigns can be organized
    // however their authors prefer.
    let mut paths = ron_paths(&scene_dir)?;

    // Keep loading deterministic regardless of filesystem ordering.
    paths.sort();

    // Parse every discovered scene.
    // If one scene fails, the entire load is aborted so the campaign
    // never starts in a partially loaded state.
    let scenes = paths
        .iter()
        .map(|path| load_scene(path))
        .collect::<Result<Vec<_>, _>>()?;

    let creation_path = root.join("creation.ron");
    let creation_text =
        fs::read_to_string(&creation_path).map_err(|source| ContentError::Read {
            path: creation_path.clone(),
            source,
        })?;
    let creation = ron::from_str(&creation_text).map_err(|source| ContentError::Scene {
        path: creation_path.clone(),
        source: Box::new(source),
    })?;

    let ruleset_root = manifest.ruleset_path.as_ref().map_or_else(
        || root.join("rulesets").join(manifest.rules_profile.as_str()),
        |path| root.join(path),
    );
    let ruleset = load_ruleset(&ruleset_root)?;

    let world_path = root.join("world.ron");
    let world = if world_path.is_file() {
        let world_text = fs::read_to_string(&world_path).map_err(|source| ContentError::Read {
            path: world_path.clone(),
            source,
        })?;
        ron::from_str(&world_text).map_err(|source| ContentError::Scene {
            path: world_path.clone(),
            source: Box::new(source),
        })?
    } else {
        WorldDefinition::default()
    };

    let locations_dir = root.join("locations");
    let market_paths = if locations_dir.is_dir() {
        ron_paths(&locations_dir)?
    } else {
        Vec::new()
    };
    let markets = if market_paths.is_empty() {
        Vec::new()
    } else {
        market_paths
            .iter()
            .map(|path| load_market(path))
            .collect::<Result<Vec<_>, _>>()?
    };
    let mut source_paths = vec![manifest_path, creation_path];
    if world_path.is_file() {
        source_paths.push(world_path);
    }
    source_paths.extend(paths);
    source_paths.extend(market_paths);
    source_paths.sort();
    let campaign_fingerprint = fingerprint_sources(root, &source_paths)?;
    let fingerprint = combine_fingerprints(&campaign_fingerprint, &ruleset.fingerprint);

    Ok(LoadedCampaign {
        root: root.to_path_buf(),
        manifest,
        scenes,
        creation,
        markets,
        world,
        ruleset,
        fingerprint,
    })
}

/// Combines campaign and ruleset compatibility hashes without path coupling.
fn combine_fingerprints(campaign: &str, ruleset: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(campaign.as_bytes());
    hasher.update([0]);
    hasher.update(ruleset.as_bytes());
    let digest = hasher.finalize();
    let mut fingerprint = String::with_capacity(digest.len() * 2);
    for byte in digest {
        fingerprint.push(char::from(HEX[usize::from(byte >> 4)]));
        fingerprint.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    fingerprint
}

/// Hashes normalized relative paths and bytes in deterministic order.
pub(crate) fn fingerprint_sources(root: &Path, paths: &[PathBuf]) -> Result<String, ContentError> {
    let mut hasher = Sha256::new();
    for path in paths {
        let text = fs::read_to_string(path).map_err(|source| ContentError::Read {
            path: path.clone(),
            source,
        })?;
        let relative = path.strip_prefix(root).unwrap_or(path);
        let normalized = relative.to_string_lossy().replace('\\', "/");
        hasher.update(normalized.as_bytes());
        hasher.update([0]);
        hasher.update(text.replace("\r\n", "\n").as_bytes());
        hasher.update([0xff]);
    }
    let digest = hasher.finalize();
    let mut fingerprint = String::with_capacity(digest.len() * 2);
    for byte in digest {
        fingerprint.push(char::from(HEX[usize::from(byte >> 4)]));
        fingerprint.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    Ok(fingerprint)
}

/// Discovers RON files without silently swallowing directory traversal errors.
fn ron_paths(dir: &Path) -> Result<Vec<PathBuf>, ContentError> {
    let mut paths = Vec::new();
    for entry in walkdir::WalkDir::new(dir).min_depth(1).max_depth(8) {
        let entry = entry.map_err(|source| ContentError::Walk {
            path: source
                .path()
                .map_or_else(|| dir.to_path_buf(), Path::to_path_buf),
            source,
        })?;
        if entry.file_type().is_file()
            && entry
                .path()
                .extension()
                .is_some_and(|extension| extension == "ron")
        {
            paths.push(entry.into_path());
        }
    }
    paths.sort();
    Ok(paths)
}

/// Reads and parses a single scene file.
///
/// Keeping scene loading isolated makes it easier to reuse this logic
/// later for validation tools or editors.
///
/// # Errors
///
/// Returns [`ContentError::Read`] when the file cannot be opened,
/// or [`ContentError::Scene`] when the RON data cannot be parsed.
fn load_scene(path: &Path) -> Result<SceneDefinition, ContentError> {
    // Load the raw scene text from disk.
    let text = fs::read_to_string(path).map_err(|source| ContentError::Read {
        path: path.to_path_buf(),
        source,
    })?;

    // Convert the RON document into its Rust representation.
    ron::from_str(&text).map_err(|source| ContentError::Scene {
        path: path.to_path_buf(),
        source: Box::new(source),
    })
}

/// Reads one location market definition.
fn load_market(path: &Path) -> Result<CreationMarketDefinition, ContentError> {
    let text = fs::read_to_string(path).map_err(|source| ContentError::Read {
        path: path.to_path_buf(),
        source,
    })?;

    ron::from_str(&text).map_err(|source| ContentError::Market {
        path: path.to_path_buf(),
        source: Box::new(source),
    })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::load_campaign;

    /// Basic integration test that verifies the demo campaign
    /// bundled with the repository can be loaded successfully.
    ///
    /// If this test fails, it usually means a manifest or scene
    /// file was edited incorrectly.
    #[test]
    fn academy_demo_campaign_should_load() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");

        let campaign = load_campaign(&root).expect("academy demo campaign should load");

        // The entry scene declared in the manifest should always exist.
        assert!(campaign.scene(&campaign.manifest.entry_scene).is_some());
        assert_eq!(campaign.markets.len(), 1);
        assert_eq!(campaign.markets[0].shops.len(), 3);
        assert_eq!(
            campaign.ruleset.manifest.id.as_str(),
            "storyforge.wands-wizards"
        );
        assert_eq!(campaign.ruleset.catalog.skills.len(), 18);
        assert_eq!(campaign.fingerprint.len(), 64);
    }
}
