use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use sha2::{Digest, Sha256};

use crate::{
    ArtAsset, CampaignManifest, CompanionCatalog, ContentError, CreationCatalog,
    CreationMarketDefinition, ExamCatalog, FactionCatalog, LoadedRuleset, LootCatalog,
    PuzzleCatalog, QuestCatalog, RecipeCatalog, RelationshipCatalog, RuntimeShopError,
    SceneDefinition, SchoolCatalog, SecretCatalog, ShopCatalog, WorldDefinition,
    build_crafting_rules, build_shop_states, load_ruleset,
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

    /// Enabled mods in dependency order, without local filesystem paths.
    pub mods: Vec<crate::PackIdentity>,

    /// Every scene discovered inside the campaign's `scenes` directory.
    pub scenes: Vec<SceneDefinition>,

    /// Validated optional terminal art, indexed by its campaign-local ID.
    pub art: BTreeMap<storyforge_core::ContentId, ArtAsset>,

    /// Data-driven choices used by the character-creation prologue.
    pub creation: CreationCatalog,

    /// Markets and shops used by the character-creation prologue.
    pub markets: Vec<CreationMarketDefinition>,

    /// World map and travel content.
    pub world: WorldDefinition,

    /// Optional recurring schedules, calendar, and replenishment rules.
    pub living_world: storyforge_core::simulation::LivingWorldDefinition,

    /// Optional campaign-authored loot content.
    pub loot: LootCatalog,

    /// Optional runtime shop definitions and prices.
    pub shops: ShopCatalog,

    /// Optional recipes used by the crafting runtime.
    pub recipes: RecipeCatalog,

    /// Optional campaign quests and their authored objectives.
    pub quests: QuestCatalog,

    /// Optional scheduled school sessions.
    pub school: SchoolCatalog,

    /// Optional location-bound sequence puzzles.
    pub puzzles: PuzzleCatalog,
    /// Optional campaign exams.
    pub exams: ExamCatalog,

    /// Optional NPC relationship definitions.
    pub relationships: RelationshipCatalog,

    /// Optional campaign factions and their actions.
    pub factions: FactionCatalog,

    /// Optional recruitable companions and approval actions.
    pub companions: CompanionCatalog,

    /// Optional secret definitions and investigation sources.
    pub secrets: SecretCatalog,

    /// Optional three-arc progression definitions.
    pub progression: Option<storyforge_core::CampaignDefinition>,

    /// Versioned character and rules configuration selected by the campaign.
    pub ruleset: LoadedRuleset,

    /// SHA-256 fingerprint of every source file loaded for this campaign.
    pub fingerprint: String,
    source_fingerprint: String,
}

impl LoadedCampaign {
    /// Builds the optional, validated campaign progression rules.
    ///
    /// # Errors
    /// Returns a diagnostic for invalid progression definitions.
    pub fn campaign_rules(&self) -> Result<storyforge_core::CampaignRules, String> {
        self.progression.clone().map_or_else(
            || Ok(storyforge_core::CampaignRules::default()),
            storyforge_core::CampaignRules::new,
        )
    }
    /// Builds the validated NPC and faction rules used during play and replay.
    ///
    /// # Errors
    /// Returns a diagnostic for invalid social definitions.
    pub fn social_rules(&self) -> Result<storyforge_core::SocialRules, String> {
        let relationships = self.relationship_rules()?;
        let companions = storyforge_core::CompanionRules::new(
            self.companions.definitions.clone(),
            self.companions.approvals.clone(),
            &relationships,
        )?
        .with_conversations(self.companions.conversations.clone())?;
        let secrets = storyforge_core::SecretRules::new(
            self.secrets.definitions.clone(),
            self.secrets.sources.clone(),
            &relationships,
        )?;
        let factions = storyforge_core::FactionRules::new(
            self.factions.factions.clone(),
            self.factions.actions.clone(),
        )?;
        let regions = storyforge_core::RegionRules::new(self.factions.regional.clone(), &factions)?;
        let companion_world =
            storyforge_core::CompanionWorldRules::new(self.companions.world.clone(), &companions)?;
        Ok(storyforge_core::SocialRules {
            companion_world,
            regions,
            relationships,
            companions,
            secrets,
            factions,
        })
    }

    /// Builds the core relationship catalog.
    ///
    /// # Errors
    /// Returns a diagnostic when definitions or references are invalid.
    pub fn relationship_rules(&self) -> Result<storyforge_core::RelationshipRules, String> {
        storyforge_core::RelationshipRules::new(
            self.relationships.actors.clone(),
            self.relationships.memories.clone(),
            self.relationships.actions.clone(),
        )?
        .with_gifts(self.relationships.gifts.clone())
        .and_then(|rules| rules.with_milestones(self.relationships.milestones.clone()))
    }

    /// Calculates a combined fingerprint for unchanged campaign files and a specified ruleset revision.
    #[must_use]
    pub fn fingerprint_with_ruleset(&self, ruleset_fingerprint: &str) -> String {
        combine_fingerprints(&self.source_fingerprint, ruleset_fingerprint)
    }

    /// Returns a scene matching the given content ID.
    ///
    /// This is the main lookup method used by the runtime whenever
    /// it needs to move the player to another scene.
    #[must_use]
    pub fn scene(&self, id: &storyforge_core::ContentId) -> Option<&SceneDefinition> {
        self.scenes.iter().find(|s| &s.id == id)
    }

    /// Builds validated runtime lookups for the campaign's loot definitions.
    ///
    /// # Errors
    ///
    /// Returns a loot error when a table is invalid, IDs are duplicated, or a
    /// container refers to a missing table.
    pub fn loot_rules(&self) -> Result<storyforge_core::LootRules, storyforge_core::LootError> {
        storyforge_core::LootRules::new(self.loot.tables.clone(), self.loot.containers.clone())
    }

    /// Builds persistent shop states from the optional campaign shop catalog.
    ///
    /// # Errors
    ///
    /// Returns [`RuntimeShopError`] when IDs repeat or the core commerce rules
    /// reject a product definition.
    pub fn runtime_shops(&self) -> Result<Vec<storyforge_core::Shop>, RuntimeShopError> {
        Ok(build_shop_states(&self.shops)?
            .into_iter()
            .map(|shop| {
                let hours = self
                    .living_world
                    .shop_hours
                    .iter()
                    .find(|definition| &definition.shop == shop.id())
                    .map_or_else(Vec::new, |definition| definition.windows.clone());
                shop.with_opening_hours(hours)
            })
            .collect())
    }

    /// Builds core crafting rules from the optional campaign recipe catalog.
    ///
    /// # Errors
    ///
    /// Returns a crafting error when a recipe is invalid or an ID is repeated.
    pub fn crafting_rules(
        &self,
    ) -> Result<storyforge_core::CraftingRules, storyforge_core::CraftingError> {
        build_crafting_rules(&self.recipes)
    }

    /// Builds the core quest table from the campaign catalog.
    ///
    /// # Errors
    ///
    /// Returns a quest error for invalid definitions or duplicate quest IDs.
    pub fn quest_rules(&self) -> Result<storyforge_core::QuestRules, storyforge_core::QuestError> {
        storyforge_core::QuestRules::new(self.quests.quests.clone())?
            .with_school_catalog(
                self.school.classes.clone(),
                self.school.cohorts.clone(),
                self.school.training.clone(),
            )?
            .with_puzzles(self.puzzles.puzzles.clone())?
            .with_exams(self.exams.exams.clone())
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
/// 6. Parse optional loot, shop, recipe, and quest catalogs.
///
/// Sorting the file list avoids subtle differences between
/// operating systems where directory iteration order is not guaranteed.
///
/// # Errors
///
/// Returns [`ContentError`] if any required file cannot be read
/// or if the manifest/scene data contains invalid syntax.
#[expect(
    clippy::too_many_lines,
    reason = "campaign loading keeps source discovery and fingerprint inputs together"
)]
pub fn load_campaign(root: &Path) -> Result<LoadedCampaign, ContentError> {
    crate::pack_path::check_pack(root)?;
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
    let (art, art_sources) = crate::art::load_art(root)?;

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

    let ruleset_root = if let Some(path) = &manifest.ruleset_path {
        crate::pack_path::relative_path(root, path)?
    } else {
        crate::pack_path::relative_path(
            &root.join("rulesets"),
            Path::new(manifest.rules_profile.as_str()),
        )?
    };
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
    let living_path = root.join("living-world.ron");
    let living_world = if living_path.is_file() {
        let text = fs::read_to_string(&living_path).map_err(|source| ContentError::Read {
            path: living_path.clone(),
            source,
        })?;
        ron::from_str(&text).map_err(|source| ContentError::Scene {
            path: living_path.clone(),
            source: Box::new(source),
        })?
    } else {
        storyforge_core::simulation::LivingWorldDefinition::default()
    };

    let (loot, shops, recipes, catalog_paths) = load_optional_runtime_catalogs(root)?;
    let [
        quest_path,
        school_path,
        puzzle_path,
        exam_path,
        relationship_path,
        faction_path,
        companion_path,
        secret_path,
    ] = [
        "quests.ron",
        "school.ron",
        "puzzles.ron",
        "exams.ron",
        "relationships.ron",
        "factions.ron",
        "companions.ron",
        "secrets.ron",
    ]
    .map(|name| root.join(name));
    let quests = load_quests(&quest_path)?;
    let school = load_school(&school_path)?;
    let puzzles = load_puzzles(&puzzle_path)?;
    let exams = load_exams(&exam_path)?;
    let relationships = load_relationships(&relationship_path)?;
    let factions = load_factions(&faction_path)?;
    let companions = load_companions(&companion_path)?;
    let secrets = load_secrets(&secret_path)?;
    let progression_path = root.join("arcs.ron");
    let mut progression = load_campaign_progression(&progression_path)?;
    if let Some(definition) = &mut progression {
        for pack in &mut definition.location_packs {
            let mut pack_paths = vec![progression_path.clone()];
            if scenes
                .iter()
                .any(|scene| pack.scenes.contains(&scene.id) && scene.art.is_some())
            {
                pack_paths.extend(art_sources.iter().cloned());
            }
            pack_paths.extend(
                paths
                    .iter()
                    .zip(&scenes)
                    .filter(|(_, scene)| pack.scenes.contains(&scene.id))
                    .map(|(path, _)| path.clone()),
            );
            if !pack.locations.is_empty() && world_path.is_file() {
                pack_paths.push(world_path.clone());
            }
            pack_paths.sort();
            let sources = fingerprint_sources(root, &pack_paths)?;
            pack.fingerprint = combine_fingerprints(
                &combine_fingerprints(pack.id.as_str(), &sources),
                &ruleset.fingerprint,
            );
        }
    }

    let locations_dir = root.join("locations");
    let market_paths = if locations_dir.is_dir() {
        ron_paths(&locations_dir)?
    } else {
        Vec::new()
    };
    let markets = market_paths
        .iter()
        .map(|path| load_market(path))
        .collect::<Result<Vec<_>, _>>()?;
    let mut source_paths = vec![manifest_path, creation_path];
    source_paths.extend(catalog_paths);
    source_paths.extend(art_sources);
    source_paths.extend(
        [
            (world_path.is_file(), world_path),
            (living_path.is_file(), living_path),
            (quests.is_some(), quest_path),
            (school.is_some(), school_path),
            (puzzles.is_some(), puzzle_path),
            (exams.is_some(), exam_path),
            (relationships.is_some(), relationship_path),
            (factions.is_some(), faction_path),
            (companions.is_some(), companion_path),
            (secrets.is_some(), secret_path),
            (progression.is_some(), progression_path),
        ]
        .into_iter()
        .filter_map(|(present, path)| present.then_some(path)),
    );
    source_paths.extend(paths);
    source_paths.extend(market_paths);
    source_paths.sort();
    let campaign_fingerprint = fingerprint_sources(root, &source_paths)?;
    let fingerprint = combine_fingerprints(&campaign_fingerprint, &ruleset.fingerprint);

    Ok(LoadedCampaign {
        root: root.to_path_buf(),
        manifest,
        mods: Vec::new(),
        scenes,
        art,
        creation,
        markets,
        world,
        living_world,
        loot,
        shops,
        recipes,
        quests: quests.unwrap_or_default(),
        school: school.unwrap_or_default(),
        puzzles: puzzles.unwrap_or_default(),
        exams: exams.unwrap_or_default(),
        relationships: relationships.unwrap_or_default(),
        factions: factions.unwrap_or_default(),
        companions: companions.unwrap_or_default(),
        secrets: secrets.unwrap_or_default(),
        progression,
        ruleset,
        fingerprint,
        source_fingerprint: campaign_fingerprint,
    })
}

fn load_campaign_progression(
    path: &Path,
) -> Result<Option<storyforge_core::CampaignDefinition>, ContentError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(ContentError::Read {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    ron::from_str(&text)
        .map(Some)
        .map_err(|source| ContentError::CampaignData {
            path: path.to_path_buf(),
            source: Box::new(source),
        })
}

fn load_secrets(path: &Path) -> Result<Option<SecretCatalog>, ContentError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(ContentError::Read {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    ron::from_str(&text)
        .map(Some)
        .map_err(|source| ContentError::SecretData {
            path: path.to_path_buf(),
            source: Box::new(source),
        })
}

fn load_companions(path: &Path) -> Result<Option<CompanionCatalog>, ContentError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(ContentError::Read {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    ron::from_str(&text)
        .map(Some)
        .map_err(|source| ContentError::CompanionData {
            path: path.to_path_buf(),
            source: Box::new(source),
        })
}

fn load_factions(path: &Path) -> Result<Option<FactionCatalog>, ContentError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(ContentError::Read {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    ron::from_str(&text)
        .map(Some)
        .map_err(|source| ContentError::FactionData {
            path: path.to_path_buf(),
            source: Box::new(source),
        })
}

fn load_relationships(path: &Path) -> Result<Option<RelationshipCatalog>, ContentError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(ContentError::Read {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    ron::from_str(&text)
        .map(Some)
        .map_err(|source| ContentError::RelationshipData {
            path: path.to_path_buf(),
            source: Box::new(source),
        })
}

fn load_quests(path: &Path) -> Result<Option<QuestCatalog>, ContentError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(ContentError::Read {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    ron::from_str(&text)
        .map(Some)
        .map_err(|source| ContentError::QuestData {
            path: path.to_path_buf(),
            source: Box::new(source),
        })
}

fn load_school(path: &Path) -> Result<Option<SchoolCatalog>, ContentError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(ContentError::Read {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    ron::from_str(&text)
        .map(Some)
        .map_err(|source| ContentError::SchoolData {
            path: path.to_path_buf(),
            source: Box::new(source),
        })
}

fn load_puzzles(path: &Path) -> Result<Option<PuzzleCatalog>, ContentError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(ContentError::Read {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    ron::from_str(&text)
        .map(Some)
        .map_err(|source| ContentError::PuzzleData {
            path: path.to_path_buf(),
            source: Box::new(source),
        })
}

fn load_exams(path: &Path) -> Result<Option<ExamCatalog>, ContentError> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(ContentError::Read {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    ron::from_str(&text)
        .map(Some)
        .map_err(|source| ContentError::ExamData {
            path: path.to_path_buf(),
            source: Box::new(source),
        })
}

fn load_optional_runtime_catalogs(
    root: &Path,
) -> Result<(LootCatalog, ShopCatalog, RecipeCatalog, Vec<PathBuf>), ContentError> {
    let mut source_paths = Vec::new();

    let loot_path = root.join("loot.ron");
    let loot = if loot_path.is_file() {
        source_paths.push(loot_path.clone());
        let text = fs::read_to_string(&loot_path).map_err(|source| ContentError::Read {
            path: loot_path.clone(),
            source,
        })?;
        ron::from_str(&text).map_err(|source| ContentError::LootData {
            path: loot_path,
            source: Box::new(source),
        })?
    } else {
        LootCatalog::default()
    };

    let shops_path = root.join("shops.ron");
    let shops = if shops_path.is_file() {
        source_paths.push(shops_path.clone());
        let text = fs::read_to_string(&shops_path).map_err(|source| ContentError::Read {
            path: shops_path.clone(),
            source,
        })?;
        ron::from_str(&text).map_err(|source| ContentError::ShopData {
            path: shops_path,
            source: Box::new(source),
        })?
    } else {
        ShopCatalog::default()
    };

    let recipes_path = root.join("recipes.ron");
    let recipes = if recipes_path.is_file() {
        source_paths.push(recipes_path.clone());
        let text = fs::read_to_string(&recipes_path).map_err(|source| ContentError::Read {
            path: recipes_path.clone(),
            source,
        })?;
        ron::from_str(&text).map_err(|source| ContentError::RecipeData {
            path: recipes_path,
            source: Box::new(source),
        })?
    } else {
        RecipeCatalog::default()
    };

    Ok((loot, shops, recipes, source_paths))
}

/// Combines campaign and ruleset compatibility hashes without path coupling.
pub(crate) fn combine_fingerprints(campaign: &str, ruleset: &str) -> String {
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
    use std::{
        fs,
        path::Path,
        time::{SystemTime, UNIX_EPOCH},
    };

    use storyforge_core::{
        Ability, ContentId, CraftedItemDefinition, CraftingCheckDefinition, IngredientRequirement,
        ItemQuality, LootContainer, LootEntry, LootReward, LootTable, Money, PriceModifiers,
        RecipeDefinition, RollMode,
    };

    use crate::{
        BuybackDefinition, LootCatalog, RecipeCatalog, ShopCatalog, ShopDefinition,
        ShopProductDefinition,
    };

    use super::load_campaign;

    fn copy_tree(source: &Path, destination: &Path) {
        for entry in walkdir::WalkDir::new(source) {
            let entry = entry.expect("campaign fixture should be readable");
            let relative = entry
                .path()
                .strip_prefix(source)
                .expect("entry belongs to campaign fixture");
            let target = destination.join(relative);
            if entry.file_type().is_dir() {
                fs::create_dir_all(&target).expect("campaign directories should copy");
            } else if entry.file_type().is_file() {
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent).expect("campaign parent should exist");
                }
                fs::copy(entry.path(), target).expect("campaign file should copy");
            }
        }
    }

    #[test]
    fn optional_relationship_file_changes_fingerprint_and_reports_parse_errors() {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let original = load_campaign(&source).unwrap();
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let destination = std::env::temp_dir().join(format!(
            "storyforge-relationships-loader-{}-{timestamp}",
            std::process::id()
        ));
        copy_tree(&source, &destination);
        let path = destination.join("relationships.ron");
        fs::write(&path, "(actors: [], memories: [], actions: [])").unwrap();
        let loaded = load_campaign(&destination).unwrap();
        assert_ne!(loaded.fingerprint, original.fingerprint);
        assert!(
            loaded
                .relationship_rules()
                .unwrap()
                .actors()
                .next()
                .is_none()
        );
        fs::write(&path, "(actors: [").unwrap();
        assert!(matches!(
            load_campaign(&destination),
            Err(crate::ContentError::RelationshipData { .. })
        ));
        fs::remove_dir_all(destination).unwrap();
    }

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
        assert_eq!(campaign.manifest.starting_money.minor_units(), 12);
        assert_eq!(campaign.manifest.inventory_capacity, 12);
        assert_eq!(campaign.runtime_shops().unwrap().len(), 2);
        assert_eq!(campaign.quests.quests.len(), 2);
        assert_eq!(campaign.school.classes.len(), 3);
        assert_eq!(campaign.puzzles.puzzles.len(), 4);
        assert_eq!(campaign.exams.exams.len(), 1);
        assert_eq!(
            campaign.ruleset.manifest.id.as_str(),
            "storyforge.wands-wizards"
        );
        assert_eq!(campaign.ruleset.catalog.skills.len(), 18);
        assert_eq!(campaign.loot.tables.len(), 0);
        assert_eq!(campaign.loot.containers.len(), 0);
        assert_eq!(campaign.loot_rules().unwrap().tables().count(), 0);
        assert_eq!(campaign.recipes.recipes.len(), 11);
        let wound = &campaign.recipes.recipes[1];
        assert_eq!(wound.id.as_str(), "ww.recipe.wound-cleaning-potion");
        assert_eq!(wound.ingredients.len(), 4);
        assert!(
            wound
                .ingredients
                .iter()
                .all(|ingredient| ingredient.quantity == 1)
        );
        assert_eq!(wound.standard[0].charges, Some(10));
        assert_eq!(wound.duration_minutes, 0);
        assert!(wound.ingredient_quality.is_some());
        let murtlap = &campaign.recipes.recipes[2];
        assert_eq!(murtlap.id.as_str(), "ww.recipe.murtlap-essence");
        assert_eq!(murtlap.ingredients[0].quantity, 2);
        assert_eq!(murtlap.duration_minutes, 0);
        assert!(murtlap.ingredient_quality.is_some());
        let strengthening = &campaign.recipes.recipes[7];
        assert_eq!(
            strengthening.id.as_str(),
            "ww.recipe.strengthening-solution"
        );
        assert_eq!(strengthening.ingredients.len(), 3);
        let peace = &campaign.recipes.recipes[6];
        assert_eq!(peace.id.as_str(), "ww.recipe.draught-of-peace");
        assert_eq!(peace.ingredients.len(), 3);
        assert_eq!(peace.duration_minutes, 0);
        assert!(peace.ingredient_quality.is_some());
        let memory = &campaign.recipes.recipes[5];
        assert_eq!(memory.id.as_str(), "ww.recipe.memory-potion");
        assert_eq!(memory.ingredients.len(), 3);
        assert_eq!(memory.duration_minutes, 0);
        assert!(memory.ingredient_quality.is_some());
        let fire = &campaign.recipes.recipes[4];
        assert_eq!(fire.id.as_str(), "ww.recipe.fire-protection-potion");
        assert_eq!(fire.ingredients.len(), 3);
        assert_eq!(fire.duration_minutes, 0);
        assert!(fire.ingredient_quality.is_some());
        let wiggenweld = &campaign.recipes.recipes[3];
        assert_eq!(wiggenweld.id.as_str(), "ww.recipe.wiggenweld-potion");
        assert_eq!(wiggenweld.ingredients.len(), 3);
        assert!(
            wiggenweld
                .ingredients
                .iter()
                .all(|ingredient| ingredient.quantity == 1)
        );
        assert_eq!(wiggenweld.duration_minutes, 0);
        assert!(wiggenweld.ingredient_quality.is_some());
        assert_eq!(
            murtlap.required_location.as_ref().unwrap().as_str(),
            "academy.location.potions-laboratory"
        );
        let tonic = &campaign.recipes.recipes[0];
        assert_eq!(tonic.id.as_str(), "academy.recipe.mending-tonic");
        assert_eq!(tonic.ingredients.len(), 2);
        assert_eq!(tonic.duration_minutes, 30);
        assert_eq!(
            tonic.required_tool.as_ref().unwrap().as_str(),
            "academy.item.brewing-kit"
        );
        assert_eq!(tonic.flawed[0].quality, ItemQuality::Flawed);
        assert_eq!(tonic.standard[0].quality, ItemQuality::Standard);
        assert_eq!(tonic.exceptional.len(), 2);
        assert!(
            tonic
                .exceptional
                .iter()
                .all(|item| item.quality == ItemQuality::Exceptional)
        );
        assert!(
            campaign
                .crafting_rules()
                .unwrap()
                .recipe(&tonic.id)
                .is_some()
        );
        assert_eq!(campaign.fingerprint.len(), 64);
    }

    #[test]
    fn academy_wit_sharpening_recipe_uses_five_ingredients() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let campaign = load_campaign(&root).unwrap();
        let wit = &campaign.recipes.recipes[10];
        assert_eq!(wit.id.as_str(), "ww.recipe.wit-sharpening-potion");
        assert_eq!(wit.ingredients.len(), 5);
        assert!(wit.ingredient_quality.is_some());
    }

    #[test]
    fn manifest_rejects_a_negative_starting_wallet() {
        let manifest = include_str!("../../../campaigns/academy-demo/campaign.toml");
        let invalid = manifest.replace("starting-money = 12", "starting-money = -1");
        assert!(toml::from_str::<crate::CampaignManifest>(&invalid).is_err());
    }

    #[test]
    fn optional_school_file_loads_and_contributes_to_the_fingerprint() {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let original = load_campaign(&source).unwrap();
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let destination = std::env::temp_dir().join(format!(
            "storyforge-school-loader-{}-{timestamp}",
            std::process::id()
        ));
        copy_tree(&source, &destination);
        let path = destination.join("school.ron");
        fs::write(&path, include_str!("../tests/fixtures/academy-school.ron")).unwrap();
        let loaded = load_campaign(&destination).unwrap();
        assert_ne!(loaded.fingerprint, original.fingerprint);
        assert_eq!(loaded.ruleset.fingerprint, original.ruleset.fingerprint);
        assert_eq!(loaded.quest_rules().unwrap().school().iter().count(), 2);
        assert!(crate::validate_campaign(&loaded).is_empty());
        fs::write(&path, "(classes: [").unwrap();
        assert!(matches!(
            load_campaign(&destination),
            Err(crate::ContentError::SchoolData { .. })
        ));
        fs::remove_dir_all(destination).unwrap();
    }

    #[test]
    fn optional_quest_file_loads_and_contributes_to_the_fingerprint() {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let original = load_campaign(&source).unwrap();
        assert_eq!(original.quest_rules().unwrap().iter().count(), 2);
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let destination = std::env::temp_dir().join(format!(
            "storyforge-quest-loader-{}-{timestamp}",
            std::process::id()
        ));
        copy_tree(&source, &destination);
        let path = destination.join("quests.ron");
        fs::remove_file(&path).unwrap();
        let without_quests = load_campaign(&destination).unwrap();
        assert_eq!(without_quests.quest_rules().unwrap().iter().count(), 0);
        assert_ne!(without_quests.fingerprint, original.fingerprint);
        fs::write(&path, include_str!("../tests/fixtures/academy-quests.ron")).unwrap();

        let loaded = load_campaign(&destination).unwrap();
        assert_ne!(loaded.fingerprint, original.fingerprint);
        assert_ne!(loaded.fingerprint, without_quests.fingerprint);
        assert_eq!(loaded.ruleset.fingerprint, original.ruleset.fingerprint);
        assert_eq!(loaded.quest_rules().unwrap().iter().count(), 2);
        assert!(crate::validate_campaign(&loaded).is_empty());

        fs::write(&path, "(quests: [").unwrap();
        assert!(matches!(
            load_campaign(&destination),
            Err(crate::ContentError::QuestData { path: diagnostic_path, .. }) if diagnostic_path == path
        ));
        fs::remove_dir_all(destination).unwrap();
    }

    #[test]
    fn optional_loot_file_loads_and_changes_the_campaign_fingerprint() {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let original = load_campaign(&source).expect("academy campaign should load");
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after the epoch")
            .as_nanos();
        let destination = std::env::temp_dir().join(format!(
            "storyforge-loot-loader-{}-{timestamp}",
            std::process::id()
        ));
        fs::create_dir_all(&destination).expect("test campaign directory should be created");
        copy_tree(&source, &destination);

        let catalog = LootCatalog {
            tables: vec![
                LootTable::new(
                    ContentId::new("academy.loot.table.fixture").expect("valid table ID"),
                    vec![LootEntry {
                        id: ContentId::new("academy.loot.entry.fixture").expect("valid entry ID"),
                        weight: 1,
                        rewards: vec![LootReward::Currency {
                            amount: Money::new(5).expect("test money is nonnegative"),
                        }],
                    }],
                )
                .expect("test loot table should be valid"),
            ],
            containers: vec![LootContainer {
                id: ContentId::new("academy.loot.container.fixture").expect("valid container ID"),
                scene: original.manifest.entry_scene.clone(),
                table: ContentId::new("academy.loot.table.fixture").expect("valid table ID"),
            }],
        };
        let loot_text = ron::ser::to_string(&catalog).expect("loot catalog should serialize");
        fs::write(destination.join("loot.ron"), loot_text)
            .expect("test loot file should be written");

        let loaded = load_campaign(&destination).expect("campaign loot file should load");

        assert_eq!(loaded.loot.tables.len(), 1);
        assert_eq!(loaded.loot.containers.len(), 1);
        assert_ne!(loaded.fingerprint, original.fingerprint);
        assert_eq!(loaded.loot_rules().unwrap().containers().count(), 1);
        drop(loaded);
        drop(original);
        fs::remove_dir_all(destination).expect("test campaign directory should be removed");
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the integration fixture verifies the full shop and recipe loading path"
    )]
    fn optional_shop_and_recipe_files_load_build_and_change_the_fingerprint() {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let original = load_campaign(&source).expect("academy campaign should load");
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after the epoch")
            .as_nanos();
        let destination = std::env::temp_dir().join(format!(
            "storyforge-commerce-loader-{}-{timestamp}",
            std::process::id()
        ));
        fs::create_dir_all(&destination).expect("test campaign directory should be created");
        copy_tree(&source, &destination);

        let shop_id = ContentId::new("academy.shop.fixture").expect("valid shop ID");
        let item_id = ContentId::new("academy.item.fixture").expect("valid item ID");
        let shops = ShopCatalog {
            shops: vec![ShopDefinition {
                id: shop_id.clone(),
                title: "Fixture Apothecary".to_owned(),
                location: ContentId::new("academy.location.fixture").expect("valid location ID"),
                products: vec![ShopProductDefinition {
                    item: item_id.clone(),
                    required_option: None,
                    stock: 4,
                    base_unit_price: Money::new(5).expect("price is nonnegative"),
                    modifiers: PriceModifiers::default(),
                    buyback: Some(BuybackDefinition {
                        base_unit_price: Money::new(2).expect("buyback price is nonnegative"),
                        modifiers: PriceModifiers::default(),
                    }),
                }],
            }],
        };
        let recipe_id = ContentId::new("academy.recipe.fixture").expect("valid recipe ID");
        let result_id = ContentId::new("academy.item.tonic").expect("valid result definition ID");
        let recipes = RecipeCatalog {
            recipes: vec![RecipeDefinition {
                id: recipe_id,
                ingredients: vec![IngredientRequirement {
                    item: item_id.clone(),
                    quantity: 1,
                }],
                flawed: vec![CraftedItemDefinition {
                    definition: result_id.clone(),
                    charges: None,
                    quality: ItemQuality::Flawed,
                    custom_name: None,
                }],
                standard: vec![CraftedItemDefinition {
                    definition: result_id.clone(),
                    charges: None,
                    quality: ItemQuality::Standard,
                    custom_name: None,
                }],
                exceptional: vec![CraftedItemDefinition {
                    definition: result_id,
                    charges: None,
                    quality: ItemQuality::Exceptional,
                    custom_name: None,
                }],
                check: Some(CraftingCheckDefinition {
                    ability: Ability::Wisdom,
                    skill: None,
                    dc: 11,
                    exceptional_margin: 5,
                    mode: RollMode::Normal,
                    modifier: 0,
                }),
                duration_minutes: 30,
                required_location: None,
                required_tool: None,
                required_permission: None,
                deconstruction: None,
                ingredient_quality: None,
            }],
        };
        fs::write(
            destination.join("shops.ron"),
            ron::ser::to_string(&shops).expect("shop catalog should serialize"),
        )
        .expect("test shop file should be written");
        fs::write(
            destination.join("recipes.ron"),
            ron::ser::to_string(&recipes).expect("recipe catalog should serialize"),
        )
        .expect("test recipe file should be written");

        let loaded = load_campaign(&destination).expect("optional commerce files should load");
        assert_eq!(loaded.shops.shops.len(), 1);
        assert_eq!(loaded.recipes.recipes.len(), 1);
        assert_ne!(loaded.fingerprint, original.fingerprint);

        let runtime_shops = loaded.runtime_shops().expect("shop state should build");
        let runtime_shop = runtime_shops.first().expect("one shop should be built");
        assert_eq!(runtime_shop.id(), &shop_id);
        assert_eq!(runtime_shop.stock(&item_id), Some(4));
        assert_eq!(
            runtime_shop.quote_buy(&item_id, 1).unwrap().total(),
            Money::new(5).unwrap()
        );
        assert_eq!(
            runtime_shop.quote_sell(&item_id, 1).unwrap().total(),
            Money::new(2).unwrap()
        );
        assert!(loaded.crafting_rules().is_ok());

        drop(loaded);
        drop(original);
        fs::remove_dir_all(destination).expect("test campaign directory should be removed");
    }
}
