//! Loads optional campaign catalogs with typed errors for their source files.
//!
//! Missing catalogs keep their existing empty defaults; present but unreadable
//! or malformed files still fail the campaign load at the same ordered boundary.

use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::{
    CompanionCatalog, ContentError, ExamCatalog, FactionCatalog, LootCatalog, PuzzleCatalog,
    QuestCatalog, RecipeCatalog, RelationshipCatalog, SchoolCatalog, SecretCatalog, ShopCatalog,
};

pub(super) fn load_campaign_progression(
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

pub(super) fn load_secrets(path: &Path) -> Result<Option<SecretCatalog>, ContentError> {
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

pub(super) fn load_companions(path: &Path) -> Result<Option<CompanionCatalog>, ContentError> {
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

pub(super) fn load_factions(path: &Path) -> Result<Option<FactionCatalog>, ContentError> {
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

pub(super) fn load_relationships(path: &Path) -> Result<Option<RelationshipCatalog>, ContentError> {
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

pub(super) fn load_quests(path: &Path) -> Result<Option<QuestCatalog>, ContentError> {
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

pub(super) fn load_school(path: &Path) -> Result<Option<SchoolCatalog>, ContentError> {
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

pub(super) fn load_puzzles(path: &Path) -> Result<Option<PuzzleCatalog>, ContentError> {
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

pub(super) fn load_exams(path: &Path) -> Result<Option<ExamCatalog>, ContentError> {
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

pub(super) fn load_optional_runtime_catalogs(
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
