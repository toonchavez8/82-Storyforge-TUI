//! Explicit, ordered campaign modifications and local selection.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use storyforge_core::{ContentId, ItemDefinition};

use crate::{
    ContentError, LoadedCampaign, SceneDefinition,
    loader::{combine_fingerprints, fingerprint_sources, load_campaign},
    pack_path::check_pack,
};

const MAX_MODS: usize = 32;
const MAX_DEPENDENCY_DEPTH: usize = 16;
const MAX_MOD_RECORDS: usize = 4096;
const LOCAL_CONFIG: &str = ".storyforge.local.toml";

/// Identity recorded in saves. Local filesystem paths are never included.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackIdentity {
    /// Mod identifier.
    pub id: String,
    /// Author-declared content version.
    pub version: String,
    /// Manifest schema version.
    pub schema_version: u32,
    /// Fingerprint of the mod manifest and loaded records.
    pub fingerprint: String,
}

/// A locally selected mod and its explicit path.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalMod {
    /// ID verified against the mod manifest when loading.
    pub id: String,
    /// User-selected absolute path, kept in the ignored local configuration.
    pub path: PathBuf,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct ModManifest {
    schema_version: u32,
    id: String,
    version: String,
    #[serde(default)]
    dependencies: Vec<String>,
    #[serde(default)]
    overrides: Vec<Override>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Override {
    target: ContentId,
    reason: String,
}

struct LoadedMod {
    root: PathBuf,
    manifest: ModManifest,
    identity: PackIdentity,
    items: Vec<ItemDefinition>,
    scenes: Vec<SceneDefinition>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RecordKind {
    Item,
    Scene,
    Other,
}

fn invalid(path: &Path, reason: impl Into<String>) -> ContentError {
    ContentError::InvalidMod {
        path: path.to_owned(),
        reason: reason.into(),
    }
}

fn read(path: &Path) -> Result<String, ContentError> {
    fs::read_to_string(path).map_err(|source| ContentError::Read {
        path: path.to_owned(),
        source,
    })
}

fn valid_slug(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        && !id.starts_with('-')
        && !id.ends_with('-')
}

fn manifest(root: &Path) -> Result<ModManifest, ContentError> {
    check_pack(root)?;
    let path = root.join("mod.toml");
    let manifest: ModManifest =
        toml::from_str(&read(&path)?).map_err(|error| invalid(&path, error.to_string()))?;
    if manifest.schema_version != 1
        || !valid_slug(&manifest.id)
        || manifest.version.trim().is_empty()
    {
        return Err(invalid(
            &path,
            "expected schema 1, a lowercase hyphenated ID, and a version",
        ));
    }
    let mut dependencies = BTreeSet::new();
    if manifest
        .dependencies
        .iter()
        .any(|id| !valid_slug(id) || !dependencies.insert(id))
    {
        return Err(invalid(&path, "dependencies must be unique valid mod IDs"));
    }
    Ok(manifest)
}

/// Reads the ID of an explicitly selected mod directory.
///
/// # Errors
/// Returns an error for an invalid manifest or unsafe pack.
pub fn mod_id(root: &Path) -> Result<String, ContentError> {
    Ok(manifest(root)?.id)
}

fn optional_records<T: serde::de::DeserializeOwned>(path: &Path) -> Result<Vec<T>, ContentError> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let records: Vec<T> =
        ron::from_str(&read(path)?).map_err(|error| invalid(path, error.to_string()))?;
    if records.len() > MAX_MOD_RECORDS {
        return Err(invalid(path, "too many records"));
    }
    Ok(records)
}

fn load_mod(root: &Path) -> Result<LoadedMod, ContentError> {
    let manifest = manifest(root)?;
    let mut paths = vec![root.join("mod.toml")];
    for name in ["items.ron", "scenes.ron"] {
        let path = root.join(name);
        if path.is_file() {
            paths.push(path);
        }
    }
    paths.sort();
    let identity = PackIdentity {
        id: manifest.id.clone(),
        version: manifest.version.clone(),
        schema_version: manifest.schema_version,
        fingerprint: fingerprint_sources(root, &paths)?,
    };
    Ok(LoadedMod {
        root: root.to_owned(),
        manifest,
        identity,
        items: optional_records(&root.join("items.ron"))?,
        scenes: optional_records(&root.join("scenes.ron"))?,
    })
}

fn visit(
    id: &str,
    mods: &BTreeMap<String, LoadedMod>,
    visiting: &mut BTreeSet<String>,
    visited: &mut BTreeSet<String>,
    order: &mut Vec<String>,
    depth: usize,
) -> Result<(), ContentError> {
    if visited.contains(id) {
        return Ok(());
    }
    let Some(item) = mods.get(id) else {
        return Err(invalid(
            Path::new("mod.toml"),
            format!("missing dependency `{id}`"),
        ));
    };
    if depth > MAX_DEPENDENCY_DEPTH || !visiting.insert(id.to_owned()) {
        return Err(invalid(
            &item.root,
            "dependency cycle or depth greater than 16",
        ));
    }
    for dependency in &item.manifest.dependencies {
        visit(dependency, mods, visiting, visited, order, depth + 1)?;
    }
    visiting.remove(id);
    visited.insert(id.to_owned());
    order.push(id.to_owned());
    Ok(())
}

fn accept_record(
    item: &LoadedMod,
    id: &ContentId,
    kind: RecordKind,
    owners: &mut BTreeMap<ContentId, (RecordKind, String)>,
    overrides: &BTreeSet<ContentId>,
    used: &mut BTreeSet<ContentId>,
) -> Result<(), ContentError> {
    if let Some((existing_kind, owner)) = owners.get(id) {
        if *existing_kind != kind
            || !overrides.contains(id)
            || (!owner.is_empty() && !item.manifest.dependencies.contains(owner))
            || !used.insert(id.clone())
        {
            return Err(invalid(
                &item.root,
                format!("undeclared, duplicate, or incompatible override `{id}`"),
            ));
        }
    } else if !id.as_str().starts_with(&format!("{}.", item.manifest.id)) || overrides.contains(id)
    {
        return Err(invalid(
            &item.root,
            format!("new ID `{id}` must use the mod namespace and cannot be an override"),
        ));
    }
    owners.insert(id.clone(), (kind, item.manifest.id.clone()));
    Ok(())
}

/// Loads explicitly selected mods in dependency order and applies typed records.
///
/// # Errors
/// Returns an error for missing dependencies, unsafe input, collisions, or invalid overrides.
pub fn load_campaign_with_mods(
    root: &Path,
    selected: &[LocalMod],
) -> Result<LoadedCampaign, ContentError> {
    if selected.len() > MAX_MODS {
        return Err(invalid(root, "at most 32 mods may be enabled"));
    }
    let mut campaign = load_campaign(root)?;
    let mut mods = BTreeMap::new();
    let mut selection_order = Vec::new();
    for selection in selected {
        let item = load_mod(&selection.path)?;
        if selection.id != item.manifest.id
            || selection.id == campaign.manifest.id
            || mods.insert(selection.id.clone(), item).is_some()
        {
            return Err(invalid(&selection.path, "duplicate or mismatched mod ID"));
        }
        selection_order.push(selection.id.clone());
    }
    let mut order = Vec::new();
    let mut visited = BTreeSet::new();
    for id in &selection_order {
        visit(id, &mods, &mut BTreeSet::new(), &mut visited, &mut order, 0)?;
    }
    let mut owners = base_owners(&campaign);
    for id in order {
        let Some(item) = mods.remove(&id) else {
            return Err(invalid(root, "resolved mod is missing"));
        };
        apply_mod(&mut campaign, item, &mut owners)?;
    }
    Ok(campaign)
}

fn base_owners(campaign: &LoadedCampaign) -> BTreeMap<ContentId, (RecordKind, String)> {
    let mut owners = BTreeMap::new();
    let catalog = &campaign.ruleset.catalog;
    for id in catalog
        .abilities
        .iter()
        .map(|value| &value.id)
        .chain(catalog.skills.iter().map(|value| &value.id))
        .chain(catalog.spells.iter().map(|value| &value.id))
        .chain(catalog.features.iter().map(|value| &value.id))
        .chain(catalog.conditions.iter().map(|value| &value.id))
        .chain(catalog.classes.iter().map(|value| &value.id))
        .chain(catalog.resources.iter().map(|value| &value.id))
        .chain(catalog.derived.iter().map(|value| &value.id))
        .chain(catalog.creation_categories.iter().map(|value| &value.id))
        .chain(catalog.creation_steps.iter().map(|value| &value.id))
        .chain(catalog.options.iter().map(|value| &value.id))
        .chain(campaign.world.locations.iter().map(|value| &value.id))
        .chain(campaign.world.routes.iter().map(|value| &value.id))
        .chain(campaign.quests.quests.iter().map(|value| &value.id))
        .chain(campaign.factions.factions.iter().map(|value| &value.id))
        .chain(campaign.relationships.actors.iter().map(|value| &value.id))
    {
        owners.insert(id.clone(), (RecordKind::Other, String::new()));
    }
    for scene in &campaign.scenes {
        owners.insert(scene.id.clone(), (RecordKind::Scene, String::new()));
    }
    for item in &catalog.items {
        owners.insert(item.id.clone(), (RecordKind::Item, String::new()));
    }
    owners
}

fn apply_mod(
    campaign: &mut LoadedCampaign,
    item: LoadedMod,
    owners: &mut BTreeMap<ContentId, (RecordKind, String)>,
) -> Result<(), ContentError> {
    let mut overrides = BTreeSet::new();
    for entry in &item.manifest.overrides {
        if entry.reason.trim().is_empty() || !overrides.insert(entry.target.clone()) {
            return Err(invalid(
                &item.root,
                "overrides need unique targets and a reason",
            ));
        }
    }
    let mut used = BTreeSet::new();
    let mut seen = BTreeSet::new();
    for record in &item.items {
        if !seen.insert(record.id.clone()) {
            return Err(invalid(&item.root, "duplicate mod record"));
        }
        accept_record(
            &item,
            &record.id,
            RecordKind::Item,
            owners,
            &overrides,
            &mut used,
        )?;
        if let Some(existing) = campaign
            .ruleset
            .catalog
            .items
            .iter_mut()
            .find(|existing| existing.id == record.id)
        {
            if existing.kind != record.kind {
                return Err(invalid(
                    &item.root,
                    format!("item kind changes for `{}`", record.id),
                ));
            }
            existing.clone_from(record);
        } else {
            campaign.ruleset.catalog.items.push(record.clone());
        }
    }
    for record in &item.scenes {
        if !seen.insert(record.id.clone()) {
            return Err(invalid(&item.root, "duplicate mod record"));
        }
        accept_record(
            &item,
            &record.id,
            RecordKind::Scene,
            owners,
            &overrides,
            &mut used,
        )?;
        if let Some(existing) = campaign
            .scenes
            .iter_mut()
            .find(|existing| existing.id == record.id)
        {
            existing.clone_from(record);
        } else {
            campaign.scenes.push(record.clone());
        }
    }
    if used != overrides {
        return Err(invalid(&item.root, "an override has no matching record"));
    }
    campaign.fingerprint = combine_fingerprints(&campaign.fingerprint, &item.identity.fingerprint);
    if !item.items.is_empty() {
        campaign.ruleset.fingerprint =
            combine_fingerprints(&campaign.ruleset.fingerprint, &item.identity.fingerprint);
    }
    campaign.mods.push(item.identity);
    Ok(())
}

/// Reads the ignored local mod selection. No directories are searched.
///
/// # Errors
/// Returns an error if the local configuration cannot be read or parsed.
pub fn read_local_mods(root: &Path) -> Result<Vec<LocalMod>, ContentError> {
    let path = root.join(LOCAL_CONFIG);
    if let Ok(metadata) = fs::symlink_metadata(&path)
        && (metadata.file_type().is_symlink() || metadata.len() > 2 * 1024 * 1024)
    {
        return Err(invalid(
            &path,
            "local configuration must be a regular file under 2 MiB",
        ));
    }
    if !path.exists() {
        return Ok(Vec::new());
    }
    let table: toml::Table =
        toml::from_str(&read(&path)?).map_err(|error| invalid(&path, error.to_string()))?;
    table.get("mods").cloned().map_or_else(
        || Ok(Vec::new()),
        |value| {
            value
                .try_into()
                .map_err(|error: toml::de::Error| invalid(&path, error.to_string()))
        },
    )
}

/// Updates the local mod selection while preserving other configuration keys.
///
/// # Errors
/// Returns an error if the configuration cannot be read, serialized, or written.
pub fn write_local_mods(root: &Path, mods: &[LocalMod]) -> Result<(), ContentError> {
    let path = root.join(LOCAL_CONFIG);
    if fs::symlink_metadata(&path).is_ok_and(|metadata| metadata.file_type().is_symlink()) {
        return Err(invalid(
            &path,
            "local configuration must not be a symbolic link",
        ));
    }
    let mut table = if path.exists() {
        toml::from_str::<toml::Table>(&read(&path)?)
            .map_err(|error| invalid(&path, error.to_string()))?
    } else {
        toml::Table::new()
    };
    table.insert(
        "mods".into(),
        toml::Value::try_from(mods).map_err(|error| invalid(&path, error.to_string()))?,
    );
    let text = toml::to_string_pretty(&table).map_err(|error| invalid(&path, error.to_string()))?;
    fs::write(&path, text).map_err(|source| ContentError::Read { path, source })
}
