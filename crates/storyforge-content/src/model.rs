use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use storyforge_core::{
    AbilityCheckDefinition, ContentId, CraftingError, CraftingRules, DuelSetup, EconomyError,
    LootContainer, LootTable, Money, OptionDetailBlock, PriceModifiers, QuestDefinition,
    RecipeDefinition, SceneCondition, SceneEffect, ScheduleHookSetup, Shop, TravelEventSetup,
};

/// Campaign-authored runtime shops and their purchasable products.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShopCatalog {
    /// Shops available to runtime commerce.
    #[serde(default)]
    pub shops: Vec<ShopDefinition>,
}

/// One campaign shop attached to a world location.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShopDefinition {
    /// Stable shop identifier.
    pub id: ContentId,
    /// Display name for the future shop panel.
    pub title: String,
    /// World location where the shop can be used.
    pub location: ContentId,
    /// Product stock, prices, and optional buyback policy.
    #[serde(default)]
    pub products: Vec<ShopProductDefinition>,
}

/// Price and stock data for one product in a runtime shop.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShopProductDefinition {
    /// Item definition sold by this shop.
    pub item: ContentId,
    /// Current stock when a new game is created.
    pub stock: u32,
    /// Price per item in the campaign's smallest currency unit.
    pub base_unit_price: Money,
    /// Ordered currency multipliers and minimum price.
    #[serde(default)]
    pub modifiers: PriceModifiers,
    /// Optional price this shop pays to buy the product back.
    #[serde(default)]
    pub buyback: Option<BuybackDefinition>,
    /// Source choice a character must have to purchase this product.
    #[serde(default)]
    pub required_option: Option<ContentId>,
}

/// Optional buyback price data for a shop product.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuybackDefinition {
    /// Buyback price per item in minor currency units.
    pub base_unit_price: Money,
    /// Ordered currency multipliers and minimum price.
    #[serde(default)]
    pub modifiers: PriceModifiers,
}

/// Converts loaded campaign shop records into persistent core shop state.
///
/// # Errors
///
/// Returns [`RuntimeShopError`] for duplicate shop IDs or invalid products.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RuntimeShopError {
    /// Two content records use the same shop identifier.
    #[error("shop ID `{0}` is defined more than once")]
    DuplicateShopId(ContentId),
    /// A product could not be installed into a core shop.
    #[error(transparent)]
    Economy(#[from] EconomyError),
}

/// Campaign-authored recipes available to the crafting runtime.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecipeCatalog {
    /// Recipes that can be learned or used by campaign systems.
    #[serde(default)]
    pub recipes: Vec<RecipeDefinition>,
}

/// Optional campaign quest definitions stored in `quests.ron`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestCatalog {
    /// Quests evaluated by the core engine and shown in the journal.
    #[serde(default)]
    pub quests: Vec<QuestDefinition>,
}

/// Optional campaign NPCs and relationship interactions stored in `relationships.ron`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelationshipCatalog {
    /// NPC definitions.
    #[serde(default)]
    pub actors: Vec<storyforge_core::ActorDefinition>,
    /// Reusable memory definitions.
    #[serde(default)]
    pub memories: Vec<storyforge_core::MemoryDefinition>,
    /// Scene-bound interactions.
    #[serde(default)]
    pub actions: Vec<storyforge_core::RelationshipAction>,
    /// Optional item-gifting preferences for actors.
    #[serde(default)]
    pub gifts: Vec<storyforge_core::GiftProfile>,
    /// Once-only relationship scenes.
    #[serde(default)]
    pub milestones: Vec<storyforge_core::RelationshipMilestone>,
    /// Actors explicitly eligible for non-duel Veela Charm and their save modifier.
    #[serde(default)]
    pub veela_charm_targets: Vec<storyforge_core::VeelaCharmTarget>,
}

/// Optional faction definitions and authored actions stored in `factions.ron`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactionCatalog {
    /// Optional regional influence and travel rules.
    #[serde(default)]
    pub regional: storyforge_core::RegionalCatalog,
    /// Public factions, their ranks, and internal groups.
    #[serde(default)]
    pub factions: Vec<storyforge_core::FactionDefinition>,
    /// One-time reputation or leadership changes.
    #[serde(default)]
    pub actions: Vec<storyforge_core::FactionAction>,
}

/// Optional companion definitions and approval actions stored in `companions.ron`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompanionCatalog {
    /// Optional goals, activities, and travel links.
    #[serde(default)]
    pub world: storyforge_core::CompanionWorldCatalog,
    /// Recruitable actors and their capabilities.
    #[serde(default)]
    pub definitions: Vec<storyforge_core::CompanionDefinition>,
    /// Relationship actions that change companion approval.
    #[serde(default)]
    pub approvals: Vec<storyforge_core::CompanionApproval>,
    /// Conversations offered at authored story moments.
    #[serde(default)]
    pub conversations: Vec<storyforge_core::CompanionConversation>,
}

/// Optional authored secrets and investigation sources stored in `secrets.ron`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SecretCatalog {
    /// Secret identifiers and journal titles.
    #[serde(default)]
    pub definitions: Vec<storyforge_core::SecretDefinition>,
    /// Scene-bound sources of testimony.
    #[serde(default)]
    pub sources: Vec<storyforge_core::SecretSource>,
}

/// Optional campaign class sessions stored in `school.ron`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchoolCatalog {
    /// Scheduled class meetings.
    #[serde(default)]
    pub classes: Vec<storyforge_core::ClassSessionDefinition>,
    /// Cohorts participating in the school competition.
    #[serde(default)]
    pub cohorts: Vec<storyforge_core::CohortDefinition>,
    /// Subjects learned through scheduled classes.
    #[serde(default)]
    pub training: Vec<storyforge_core::TrainingDefinition>,
}

/// Optional campaign sequence puzzles stored in `puzzles.ron`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PuzzleCatalog {
    /// Location-bound sequence puzzles.
    #[serde(default)]
    pub puzzles: Vec<storyforge_core::PuzzleDefinition>,
}

/// Optional campaign exams stored in `exams.ron`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExamCatalog {
    /// Authored exams.
    #[serde(default)]
    pub exams: Vec<storyforge_core::ExamDefinition>,
}

/// Builds the validated core recipe table from loaded campaign records.
///
/// # Errors
///
/// Returns [`CraftingError`] when a recipe is invalid or an ID is repeated.
pub fn build_crafting_rules(catalog: &RecipeCatalog) -> Result<CraftingRules, CraftingError> {
    let mut rules = CraftingRules::new();
    for recipe in &catalog.recipes {
        rules.add_recipe(recipe.clone())?;
    }
    Ok(rules)
}

/// Builds deterministic shop states from the campaign's shop catalog.
///
/// # Errors
///
/// Returns an error when a shop ID is repeated or the core shop rejects one
/// of its products.
pub fn build_shop_states(catalog: &ShopCatalog) -> Result<Vec<Shop>, RuntimeShopError> {
    let mut ids = std::collections::BTreeSet::new();
    let mut shops = Vec::with_capacity(catalog.shops.len());
    for definition in &catalog.shops {
        if !ids.insert(definition.id.clone()) {
            return Err(RuntimeShopError::DuplicateShopId(definition.id.clone()));
        }
        let mut shop = Shop::new(definition.id.clone());
        for product in &definition.products {
            shop.define_product(
                product.item.clone(),
                product.stock,
                product.base_unit_price,
                product.modifiers,
            )?;
            if let Some(option) = &product.required_option {
                shop.set_purchase_requirement(&product.item, option.clone())?;
            }
            if let Some(buyback) = product.buyback {
                shop.set_buyback_price(&product.item, buyback.base_unit_price, buyback.modifiers)?;
            }
        }
        shops.push(shop);
    }
    Ok(shops)
}

/// Optional campaign-authored weighted loot and collection sources.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LootCatalog {
    /// Weighted reward tables.
    #[serde(default)]
    pub tables: Vec<LootTable>,
    /// One-time sources placed in campaign scenes.
    #[serde(default)]
    pub containers: Vec<LootContainer>,
}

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

    /// New-game wallet balance in the campaign's smallest currency unit.
    #[serde(default)]
    pub starting_money: Money,

    /// Capacity for runtime inventory in a new game. Starting gear displayed
    /// on the character sheet is independent of this capacity.
    #[serde(default)]
    pub inventory_capacity: u16,

    /// Content notices available to player accessibility preferences.
    #[serde(default)]
    pub content_tags: Vec<ContentTagDefinition>,
}

/// A campaign's description of a potentially sensitive theme.
#[derive(Debug, Clone, Deserialize)]
pub struct ContentTagDefinition {
    /// Stable identifier used in player preferences.
    pub id: ContentId,
    /// Name shown before play.
    pub title: String,
    /// Description of the content covered by this tag.
    pub description: String,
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

    /// Optional hand-authored art from this campaign's art catalog.
    #[serde(default)]
    pub art: Option<ContentId>,

    /// Content notices applying to this scene.
    #[serde(default)]
    pub content_tags: Vec<ContentId>,

    /// Alternate prose with reduced detail, preserving the scene's choices.
    #[serde(default)]
    pub reduced_body: Option<Vec<String>>,

    /// Unconditional authored choice that leaves an optional scene.
    #[serde(default)]
    pub skip_choice: Option<String>,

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
    /// Optional campaign calendar for recurring full-moon nights.
    #[serde(default)]
    pub lunar_cycle: Option<storyforge_core::LunarCycle>,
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
    /// Difficult terrain doubles ordinary travel time unless a feature ignores it.
    #[serde(default)]
    pub difficult_terrain: bool,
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
