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
    CampaignManifest, ChoiceDefinition, CreationCatalog, CreationMarketDefinition,
    CreationOptionDefinition, CreationShopDefinition, CreationShopKind, LocationDefinition,
    RouteDefinition, SceneDefinition, WorldDefinition,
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
