//! Campaign loading and validation for Storyforge.

mod character;
mod error;
mod loader;
mod model;
mod ruleset;
mod validation;

pub use character::validate_character;
pub use error::{ContentError, Diagnostic, Severity};
pub use loader::{LoadedCampaign, load_campaign};
pub use model::{
    BuybackDefinition, CampaignManifest, ChoiceDefinition, CreationCatalog,
    CreationMarketDefinition, CreationOptionDefinition, CreationShopDefinition, CreationShopKind,
    LocationDefinition, LootCatalog, QuestCatalog, RecipeCatalog, RouteDefinition,
    RuntimeShopError, SceneDefinition, ShopCatalog, ShopDefinition, ShopProductDefinition,
    WorldDefinition, build_crafting_rules, build_shop_states,
};
pub use ruleset::{
    LoadedRuleset, RULESET_SCHEMA_VERSION, RulesetFiles, RulesetManifest, load_ruleset,
    validate_ruleset,
};
pub use validation::validate_campaign;

/// Returns the current content schema version.
#[must_use]
pub const fn schema_version() -> u32 {
    1
}
