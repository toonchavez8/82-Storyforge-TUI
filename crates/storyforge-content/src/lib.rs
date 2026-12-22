//! Campaign loading and validation for Storyforge.

mod art;
mod character;
mod error;
mod living_validation;
mod loader;
mod model;
mod mods;
mod pack_path;
mod region_validation;
mod residence_validation;
mod ruleset;
mod scaffold;
mod validation;

pub use art::{ArtAnimation, ArtAsset, ArtVariant};
pub use character::validate_character;
pub use error::{ContentError, Diagnostic, Severity};
pub use loader::{LoadedCampaign, load_campaign};
pub use model::{
    BuybackDefinition, CampaignManifest, ChoiceDefinition, CompanionCatalog, ContentTagDefinition,
    CreationCatalog, CreationMarketDefinition, CreationOptionDefinition, CreationShopDefinition,
    CreationShopKind, ExamCatalog, FactionCatalog, LocationDefinition, LootCatalog, PuzzleCatalog,
    QuestCatalog, RecipeCatalog, RelationshipCatalog, RouteDefinition, RuntimeShopError,
    SceneDefinition, SchoolCatalog, SecretCatalog, ShopCatalog, ShopDefinition,
    ShopProductDefinition, WorldDefinition, build_crafting_rules, build_shop_states,
};
pub use mods::{
    LocalMod, PackIdentity, load_campaign_with_mods, mod_id, read_local_mods, write_local_mods,
};
pub use ruleset::{
    LoadedRuleset, RULESET_SCHEMA_VERSION, RulesetFiles, RulesetManifest, load_ruleset,
    validate_ruleset,
};
pub use scaffold::create_pack;
pub use validation::validate_campaign;

/// Returns the current content schema version.
#[must_use]
pub const fn schema_version() -> u32 {
    1
}
