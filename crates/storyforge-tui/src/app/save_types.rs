//! Versioned save documents and compatibility inputs shared by persistence modules.

use serde::{Deserialize, Serialize};
use storyforge_content::PackIdentity;
use storyforge_core::{CharacterCreationState, DiceRoll, GameState, RulesetCatalog};

/// Current on-disk save schema.
pub(super) const SAVE_SCHEMA_VERSION: u32 = 13;
// The decoder accepts only these predecessor versions before migrating them.
pub(super) const PREVIOUS_SAVE_SCHEMA_VERSION: u32 = 12;
pub(super) const SCHEMA_ELEVEN_SAVE_SCHEMA_VERSION: u32 = 11;
pub(super) const SCHEMA_NINE_SAVE_SCHEMA_VERSION: u32 = 9;
pub(super) const SCHEMA_EIGHT_SAVE_SCHEMA_VERSION: u32 = 8;
pub(super) const SCHEMA_SEVEN_SAVE_SCHEMA_VERSION: u32 = 7;
pub(super) const SCHEMA_SIX_SAVE_SCHEMA_VERSION: u32 = 6;
pub(super) const SCHEMA_FIVE_SAVE_SCHEMA_VERSION: u32 = 5;
pub(super) const SCHEMA_FOUR_SAVE_SCHEMA_VERSION: u32 = 4;
pub(super) const SCHEMA_THREE_SAVE_SCHEMA_VERSION: u32 = 3;
pub(super) const LEGACY_SAVE_SCHEMA_VERSION: u32 = 2;
pub(super) const LEGACY_VERSIONED_SAVE_SCHEMA_VERSION: u32 = 1;

/// Versioned metadata surrounding the serialized gameplay payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct SaveEnvelope {
    pub(super) schema_version: u32,
    pub(super) campaign_id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(super) campaign_version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) campaign_schema_version: Option<u32>,
    #[serde(default)]
    pub(super) ruleset_id: String,
    #[serde(default)]
    pub(super) ruleset_version: String,
    #[serde(default)]
    pub(super) ruleset_fingerprint: String,
    #[serde(default)]
    pub(super) slot: SaveSlot,
    #[serde(default)]
    pub(super) content_fingerprint: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) mods: Vec<PackIdentity>,
    pub(super) payload: SavePayload,
}

/// Valid save slots for the current single-slot vertical slice.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum SaveSlot {
    /// Campaign-local automatic save.
    #[default]
    Autosave,
}

/// Gameplay and creation data persisted by the current vertical slice.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct SavePayload {
    pub(super) creation: CharacterCreationState,
    pub(super) game: GameState,
    pub(super) creation_log: Vec<String>,
    #[serde(default)]
    pub(super) dice_log: Vec<DiceRoll>,
}

/// The unversioned envelope written by the previous Phase 1 implementation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct LegacySaveFile {
    pub(super) creation: CharacterCreationState,
    pub(super) game: GameState,
    pub(super) creation_log: Vec<String>,
    #[serde(default)]
    pub(super) dice_log: Vec<DiceRoll>,
}

/// Result of loading a save, including recovery and migration information.
#[derive(Debug)]
pub(super) struct LoadedSave {
    pub(super) envelope: Option<SaveEnvelope>,
    pub(super) notice: Option<String>,
    pub(super) needs_rewrite: bool,
    /// Existing files require recovery before the game can write another save.
    pub(super) protected: bool,
}

/// Borrowed identities used to decide whether a saved campaign can be loaded.
#[derive(Debug, Clone, Copy)]
pub(super) struct SaveCompatibility<'a> {
    /// Required campaign identity from the selected pack.
    pub(super) campaign_id: &'a str,
    /// Fingerprint of the current campaign files.
    pub(super) content_fingerprint: &'a str,
    /// Ruleset namespace selected by the campaign.
    pub(super) ruleset_id: &'a str,
    /// Current ruleset release.
    pub(super) ruleset_version: &'a str,
    /// Fingerprint of the current ruleset content.
    pub(super) ruleset_fingerprint: &'a str,
    /// Exact older SRD/campaign pairs that have a tested migration path.
    pub(super) previous_srd_fingerprints: Option<&'a [PreviousSrdFingerprint]>,
    /// Current catalog required for migrations that reconstruct typed data.
    pub(super) ruleset_catalog: Option<&'a RulesetCatalog>,
}

/// Exact earlier SRD release pair accepted by a migration.
#[derive(Debug)]
pub(super) struct PreviousSrdFingerprint {
    /// Exact saved ruleset release.
    pub(super) ruleset_version: &'static str,
    /// Exact saved ruleset fingerprint.
    pub(super) ruleset_fingerprint: &'static str,
    /// Exact saved campaign fingerprint paired with the ruleset release.
    pub(super) campaign_fingerprint: String,
}
