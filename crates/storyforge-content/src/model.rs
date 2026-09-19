use std::path::PathBuf;

use serde::Deserialize;
use storyforge_core::{
    AbilityCheckDefinition, ContentId, DuelSetup, OptionDetailBlock, SceneCondition, SceneEffect,
    ScheduleHookSetup, TravelEventSetup,
};

/// Basic information that describes a campaign.
///
/// This is loaded once when the game starts and tells the engine
/// where the adventure begins along with a few metadata fields.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct CampaignManifest {
    /// Unique identifier for the campaign.
    pub id: String,

    /// Display name shown to the player.
    pub name: String,

    /// Campaign version (useful for updates or compatibility checks).
    pub version: String,

    /// Version of the manifest format expected by the engine.
    pub schema_version: u32,

    /// Ruleset or gameplay profile this campaign uses.
    pub rules_profile: ContentId,

    /// Optional path to the selected ruleset pack, relative to the campaign.
    #[serde(default)]
    pub ruleset_path: Option<PathBuf>,

    /// Locale to use if the player has not selected one.
    pub default_locale: String,

    /// Scene where a new game begins.
    pub entry_scene: ContentId,

    /// Story arc that is active when the campaign starts.
    pub starting_arc: String,
}

/// Represents a single scene in the story.
///
/// A scene contains the narrative text, the choices available
/// to the player, and whether it marks the end of a path.
#[derive(Debug, Clone, Deserialize)]
pub struct SceneDefinition {
    /// Unique identifier for this scene.
    pub id: ContentId,

    /// Title displayed at the top of the scene.
    pub title: String,

    /// Narrative text split into paragraphs.
    pub body: Vec<String>,

    /// Choices the player can select from this scene.
    pub choices: Vec<ChoiceDefinition>,

    /// Indicates whether this scene has no further progression.
    pub terminal: bool,
}

/// A single option the player can choose.
///
/// Most choices lead to another scene, but some may intentionally
/// have no target (for example, actions handled by game logic).
#[derive(Debug, Clone, Deserialize)]
pub struct ChoiceDefinition {
    /// Internal identifier for the choice.
    pub id: String,

    /// Text shown to the player.
    pub label: String,

    /// Destination scene after selecting this choice.
    /// A value of `None` means the engine is expected to
    /// resolve the outcome through another mechanism.
    pub target: Option<ContentId>,

    /// Hides this choice when its condition is not met.
    #[serde(default)]
    pub hidden: bool,

    /// Keeps this choice visible while preventing activation.
    #[serde(default)]
    pub disabled: bool,

    /// Optional state condition required to show this choice.
    #[serde(default)]
    pub condition: Option<SceneCondition>,

    /// State changes applied when this choice resolves.
    #[serde(default)]
    pub effects: Vec<SceneEffect>,

    /// Optional deterministic ability check with success and failure branches.
    #[serde(default)]
    pub check: Option<AbilityCheckDefinition>,

    /// Optional duel started after this choice enters its target scene.
    #[serde(default)]
    pub combat: Option<DuelSetup>,
}

/// A creation market that groups the Lantern Row shopping sequence.
#[derive(Debug, Clone, Deserialize)]
pub struct CreationMarketDefinition {
    /// Unique market identifier.
    pub id: ContentId,

    /// Display title for the market.
    pub title: String,

    /// Scene entered when arriving at this market.
    pub arrival_scene: ContentId,

    /// Shops available in this market.
    pub shops: Vec<CreationShopDefinition>,
}

/// One shop within a creation market.
#[derive(Debug, Clone, Deserialize)]
pub struct CreationShopDefinition {
    /// Unique shop identifier.
    pub id: ContentId,

    /// Display title for the shop.
    pub title: String,

    /// Flavor text shown for this shop.
    pub description: String,

    /// Category of shop behavior.
    pub kind: CreationShopKind,

    /// Content IDs available from this shop.
    pub inventory: Vec<ContentId>,
}

/// Supported creation shop categories.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
pub enum CreationShopKind {
    /// Equipment package shop.
    Equipment,

    /// Companion selection shop.
    Companion,

    /// Wand trial shop.
    Wand,
}

/// Player-selectable content used by the character-creation flow.
#[derive(Debug, Clone, Deserialize)]
pub struct CreationOptionDefinition {
    /// Stable identifier stored in the creation draft.
    pub id: ContentId,
    /// Short label rendered in a selectable list.
    pub title: String,
    /// Detail text rendered in the optional information drawer.
    pub description: String,
    /// Optional long-form prose, callouts, and tables.
    #[serde(default)]
    pub details: Vec<OptionDetailBlock>,
}

/// Campaign-owned world map, routes, and clock hooks.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct WorldDefinition {
    /// Location used when a new game is created.
    pub starting_location: Option<ContentId>,
    /// Places the player can occupy.
    pub locations: Vec<LocationDefinition>,
    /// Directed routes between locations.
    pub routes: Vec<RouteDefinition>,
    /// Absolute-time story hooks.
    #[serde(default)]
    pub schedules: Vec<ScheduleHookSetup>,
}

/// A named place on the campaign map.
#[derive(Debug, Clone, Deserialize)]
pub struct LocationDefinition {
    /// Stable location identifier.
    pub id: ContentId,
    /// Display name.
    pub title: String,
    /// Description shown on the map.
    pub description: String,
    /// Whether the player may recover here.
    #[serde(default)]
    pub can_rest: bool,
}

/// A directed route with one-hour segments and optional event slots.
#[derive(Debug, Clone, Deserialize)]
pub struct RouteDefinition {
    /// Stable route identifier.
    pub id: ContentId,
    /// Route origin.
    pub from: ContentId,
    /// Route destination.
    pub to: ContentId,
    /// Number of one-hour segments.
    pub distance: u32,
    /// Candidate events grouped by segment.
    #[serde(default)]
    pub event_slots: Vec<Vec<TravelEventSetup>>,
}

/// Campaign-owned definitions for every data-driven creation choice.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct CreationCatalog {
    /// Origin choices shown alongside personality traits.
    pub backgrounds: Vec<CreationOptionDefinition>,
    /// Traits the player can toggle; creation rules allow exactly two.
    pub traits: Vec<CreationOptionDefinition>,
    /// Magic disciplines available to the character.
    pub casting_styles: Vec<CreationOptionDefinition>,
    /// Academic paths available to the character.
    pub study_interests: Vec<CreationOptionDefinition>,
    /// Affiliation preferences selected before the market visit.
    pub affiliations: Vec<CreationOptionDefinition>,
    /// Equipment packages sold in Lantern Row.
    pub equipment_packages: Vec<CreationOptionDefinition>,
    /// Companions available for inspection and adoption.
    pub companions: Vec<CreationOptionDefinition>,
    /// Wands that may be drawn during a trial.
    pub wands: Vec<CreationOptionDefinition>,
}
